//! SMB shares on Linux, through GVfs: the share is mounted with
//! `gio mount` (the stack Nemo, Nautilus and Thunar use: SMB 2/3, the
//! desktop's own settings) without any UI, and then browsed like a local
//! folder under `$XDG_RUNTIME_DIR/gvfs`, where GVfs' FUSE bridge shows
//! every mount.
//!
//! - A share that is already mounted (by the file manager) is reused; a
//!   share Manta mounted is unmounted again on disconnect (the parent module).
//! - Shares of a server are listed with `gio list` on the server's root.
//! - The password goes to `gio` on its standard input, never on the
//!   command line.
//!
//! Needs the `gio` tool and GVfs with its SMB and FUSE parts (Debian /
//! Ubuntu / Mint: `libglib2.0-bin`, `gvfs-backends`, `gvfs-fuse`; a
//! desktop installation has them).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use manta_core::{VfsError, VfsResult};

use super::{MountRequest, Mounter, Share};

/// How long `gio` may take to mount or list before we give up on it.
const GIO_TIMEOUT: Duration = Duration::from_secs(45);

/// The Linux implementation of [`Mounter`].
pub struct GioMounter;

/// This system's mounter.
pub use GioMounter as SystemMounter;

/// The folder where GVfs shows its mounts: `$XDG_RUNTIME_DIR/gvfs`, on
/// old systems `~/.gvfs`.
fn gvfs_dir() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let candidates = [
        runtime.map(|r| r.join("gvfs")),
        // SAFETY: getuid has no preconditions.
        Some(PathBuf::from(format!("/run/user/{}/gvfs", unsafe {
            libc::getuid()
        }))),
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".gvfs")),
    ];
    candidates.into_iter().flatten().find(|p| p.is_dir())
}

/// `%41` → `A` (GVfs escapes some characters in the names of its mounts).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The parts of a GVfs mount name such as
/// `smb-share:port=4455,server=nas,share=team%20share,user=anna`.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct MountName {
    pub server: String,
    pub share: String,
    pub user: String,
    pub domain: String,
    pub port: u16,
}

impl MountName {
    pub(crate) fn parse(name: &str) -> Option<MountName> {
        let rest = name.strip_prefix("smb-share:")?;
        let mut m = MountName::default();
        for part in rest.split(',') {
            let (key, value) = part.split_once('=')?;
            let value = percent_decode(value);
            match key {
                "server" => m.server = value,
                "share" => m.share = value,
                "user" => m.user = value,
                "domain" => m.domain = value,
                "port" => m.port = value.parse().ok()?,
                _ => {}
            }
        }
        (!m.server.is_empty() && !m.share.is_empty()).then_some(m)
    }

    /// The address `gio` knows the mount by.
    pub(crate) fn uri(&self) -> String {
        share_uri(&MountRequest {
            server: self.server.clone(),
            port: self.port,
            share: self.share.clone(),
            user: if self.domain.is_empty() {
                self.user.clone()
            } else {
                format!("{}\\{}", self.domain, self.user)
            },
            password: None,
        })
    }
}

/// `DOMAIN\user` or `DOMAIN;user` → (domain, user).
fn split_user(user: &str) -> (&str, &str) {
    user.split_once('\\')
        .or_else(|| user.split_once(';'))
        .unwrap_or(("", user))
}

/// `smb://[domain;]user@server[:port]/` (no password).
fn server_uri(req: &MountRequest) -> String {
    let enc = crate::webdav::encode_segment;
    let (domain, user) = split_user(&req.user);
    let who = match (domain.is_empty(), user.is_empty()) {
        (_, true) => String::new(),
        (true, false) => format!("{}@", enc(user)),
        (false, false) => format!("{};{}@", enc(domain), enc(user)),
    };
    let host = if req.server.contains(':') && !req.server.starts_with('[') {
        format!("[{}]", req.server)
    } else {
        req.server.clone()
    };
    let port = if req.port == 0 || req.port == 445 {
        String::new()
    } else {
        format!(":{}", req.port)
    };
    format!("smb://{who}{host}{port}/")
}

/// `smb://[domain;]user@server[:port]/share` (no password).
fn share_uri(req: &MountRequest) -> String {
    format!(
        "{}{}",
        server_uri(req),
        crate::webdav::encode_path(&req.share)
    )
}

/// What `gio` printed and how it ended.
struct GioOutput {
    ok: bool,
    text: String,
}

/// Run `gio` with `args`, answering its questions with `answers` (one
/// line each), in English so its messages can be read.
fn gio(args: &[&str], answers: &str) -> VfsResult<GioOutput> {
    let mut child = Command::new("gio")
        .args(args)
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                VfsError::Unsupported(
                    "SMB needs GVfs: the gio tool was not found (packages libglib2.0-bin, \
                     gvfs-backends and gvfs-fuse)"
                        .into(),
                )
            } else {
                VfsError::Other(format!("gio: {e}"))
            }
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        // Closed afterwards: a second question (a refused password) gets
        // no answer and gio gives up.
        let _ = stdin.write_all(answers.as_bytes());
    }
    let read = |stream: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut s) = stream {
                let mut bytes = Vec::new();
                let _ = s.read_to_end(&mut bytes);
                text = String::from_utf8_lossy(&bytes).into_owned();
            }
            text
        })
    };
    let out = read(
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );
    let err = read(
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );
    let begun = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if begun.elapsed() > GIO_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(e) => return Err(VfsError::Other(format!("gio: {e}"))),
        }
    };
    let mut text = out.join().unwrap_or_default();
    text.push_str(&err.join().unwrap_or_default());
    match status {
        Some(status) => Ok(GioOutput {
            ok: status.success(),
            text,
        }),
        None => Err(VfsError::Connection(format!(
            "{}: timed out",
            args.last().copied().unwrap_or("gio")
        ))),
    }
}

/// The answers to gio's questions for `req`: the domain (empty: gio's
/// default), then the password. With a user in the address gio asks for
/// nothing else.
fn answers(req: &MountRequest) -> String {
    let (domain, _) = split_user(&req.user);
    format!("{domain}\n{}\n", req.password.as_deref().unwrap_or(""))
}

/// Mount `uri`, as a guest when `req` names no user.
fn gio_mount(uri: &str, req: &MountRequest) -> VfsResult<GioOutput> {
    if req.user.is_empty() {
        gio(&["mount", "-a", uri], "")
    } else {
        gio(&["mount", uri], &answers(req))
    }
}

/// What a failed `gio mount` means, from its messages.
pub(crate) fn mount_failure(text: &str, req: &MountRequest, what: &str) -> VfsError {
    let lower = text.to_ascii_lowercase();
    let has = |needle: &str| lower.contains(needle);
    // gio asks again when the server refused the password.
    let asked_twice = lower.matches("authentication required").count() > 1;
    if has("no such file or directory") || has("not found") {
        VfsError::NotFound(format!("{what}: no such share"))
    } else if has("connection refused") {
        VfsError::Connection(format!("{what}: connection refused"))
    } else if has("timed out") || has("timeout") {
        VfsError::Connection(format!("{what}: timed out"))
    } else if has("no route to host")
        || has("unreachable")
        || has("host is down")
        || has("name or service not known")
        || has("could not connect")
    {
        VfsError::Connection(format!("{what}: host is unreachable"))
    } else if asked_twice
        || has("permission denied")
        || has("access denied")
        || has("logon failure")
        || has("password dialog cancelled")
        || has("invalid argument")
    {
        if req.user.is_empty() {
            VfsError::Auth(format!("{what}: the server needs a user name and password"))
        } else {
            VfsError::Auth(format!(
                "{what}: authentication failed (user name or password refused)"
            ))
        }
    } else if has("not supported") || has("no such interface") || has("was not provided") {
        VfsError::Unsupported(
            "SMB needs GVfs with its SMB part (packages gvfs-backends and gvfs-fuse)".into(),
        )
    } else {
        // gio's own line, without the questions it asked.
        let line = text
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("gio:"))
            .unwrap_or("mount failed")
            .trim();
        VfsError::Other(format!("{what}: {line}"))
    }
}

/// The names in `gio list` output: one per line. Administrative shares
/// (`IPC$`, `ADMIN$`, `C$`, `print$`) are left out.
pub(crate) fn parse_gio_list(out: &str) -> Vec<Share> {
    let mut shares: Vec<Share> = out
        .lines()
        .map(|l| l.split('\t').next().unwrap_or("").trim())
        .filter(|name| !name.is_empty() && !name.ends_with('$') && !name.starts_with("gio:"))
        .map(|name| Share {
            name: name.to_string(),
            comment: String::new(),
        })
        .collect();
    shares.sort_by_key(|s| s.name.to_lowercase());
    shares.dedup();
    shares
}

impl Mounter for GioMounter {
    fn find_mount(&self, server: &str, share: &str) -> Option<PathBuf> {
        let dir = gvfs_dir()?;
        std::fs::read_dir(&dir)
            .ok()?
            .filter_map(Result::ok)
            .find(|e| {
                MountName::parse(&e.file_name().to_string_lossy()).is_some_and(|m| {
                    m.server.eq_ignore_ascii_case(server) && m.share.eq_ignore_ascii_case(share)
                })
            })
            .map(|e| e.path())
    }

    fn mount(&self, req: &MountRequest) -> VfsResult<PathBuf> {
        let uri = share_uri(req);
        let what = req.url();
        let out = gio_mount(&uri, req)?;
        // The mount shows up in the FUSE folder a moment after gio returns.
        let begun = Instant::now();
        loop {
            if let Some(p) = self.find_mount(&req.server, &req.share) {
                return Ok(p);
            }
            if !out.ok || begun.elapsed() > Duration::from_secs(3) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if out.ok && gvfs_dir().is_none() {
            return Err(VfsError::Unsupported(
                "SMB needs GVfs' FUSE bridge to show the share as a folder (package gvfs-fuse)"
                    .into(),
            ));
        }
        Err(mount_failure(&out.text, req, &what))
    }

    fn unmount(&self, mount_point: &Path) -> VfsResult<()> {
        let name = mount_point
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(mount) = MountName::parse(&name) else {
            return Err(VfsError::Other(format!(
                "{}: not a GVfs SMB mount",
                mount_point.display()
            )));
        };
        let out = gio(&["mount", "-u", &mount.uri()], "")?;
        if out.ok || !mount_point.exists() {
            Ok(())
        } else {
            Err(VfsError::Other(format!(
                "{}: {}",
                mount_point.display(),
                out.text.trim()
            )))
        }
    }

    fn list_shares(&self, req: &MountRequest) -> VfsResult<Vec<Share>> {
        let uri = server_uri(req);
        let mounted = gio_mount(&uri, req)?;
        let listed = gio(&["list", &uri], "")?;
        // Leave nothing behind: the server's root was only mounted to ask.
        if mounted.ok {
            let _ = gio(&["mount", "-u", &uri], "");
        }
        if listed.ok {
            return Ok(parse_gio_list(&listed.text));
        }
        let text = if mounted.ok {
            listed.text
        } else {
            mounted.text
        };
        Err(mount_failure(&text, req, &req.server))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(server: &str, port: u16, share: &str, user: &str) -> MountRequest {
        MountRequest {
            server: server.into(),
            port,
            share: share.into(),
            user: user.into(),
            password: Some("pw".into()),
        }
    }

    #[test]
    fn mount_names() {
        let m =
            MountName::parse("smb-share:port=4455,server=127.0.0.1,share=pub,user=manta").unwrap();
        assert_eq!(
            m,
            MountName {
                server: "127.0.0.1".into(),
                share: "pub".into(),
                user: "manta".into(),
                domain: String::new(),
                port: 4455,
            }
        );
        assert_eq!(m.uri(), "smb://manta@127.0.0.1:4455/pub");
        let m = MountName::parse("smb-share:domain=FIRMA,server=nas,share=team%20share,user=anna")
            .unwrap();
        assert_eq!(
            (m.share.as_str(), m.domain.as_str()),
            ("team share", "FIRMA")
        );
        assert_eq!(m.uri(), "smb://FIRMA;anna@nas/team%20share");
        assert_eq!(MountName::parse("sftp:host=nas"), None);
        assert_eq!(MountName::parse("smb-share:server=nas"), None);
    }

    #[test]
    fn addresses_carry_no_password() {
        assert_eq!(
            share_uri(&req("nas", 0, "Team Share", "")),
            "smb://nas/Team%20Share"
        );
        assert_eq!(
            share_uri(&req("nas", 445, "pub", "anna")),
            "smb://anna@nas/pub"
        );
        assert_eq!(
            share_uri(&req("nas", 4455, "pub", "FIRMA\\anna")),
            "smb://FIRMA;anna@nas:4455/pub"
        );
        assert_eq!(
            server_uri(&req("fe80::1", 0, "", "anna")),
            "smb://anna@[fe80::1]/"
        );
        assert_eq!(answers(&req("nas", 0, "pub", "FIRMA\\anna")), "FIRMA\npw\n");
        assert_eq!(answers(&req("nas", 0, "pub", "anna")), "\npw\n");
    }

    #[test]
    fn failures_are_told_apart() {
        let r = req("nas", 0, "pub", "anna");
        let what = r.url();
        let f = |text: &str| mount_failure(text, &r, &what);
        assert!(matches!(
            f("gio: smb://anna@nas/nope/: Failed to mount Windows share: No such file or directory"),
            VfsError::NotFound(_)
        ));
        let refused =
            f("gio: smb://anna@nas/pub/: Failed to mount Windows share: Connection refused");
        assert!(matches!(refused, VfsError::Connection(_)) && refused.is_transient());
        assert!(matches!(
            f("Authentication Required\nDomain [WORKGROUP]: Password: \nAuthentication Required\nDomain [WORKGROUP]: \n"),
            VfsError::Auth(_)
        ));
        assert!(matches!(
            f("gio: smb://anna@nas/pub/: Failed to mount Windows share: Permission denied"),
            VfsError::Auth(_)
        ));
        let guest = req("nas", 0, "pub", "");
        let e = mount_failure("gio: Password dialog cancelled", &guest, "smb://nas/pub");
        assert!(e.to_string().contains("needs a user name"), "{e}");
        assert!(matches!(
            f("gio: smb://anna@nas/pub/: Something new"),
            VfsError::Other(m) if m.contains("Something new")
        ));
    }

    #[test]
    fn share_lists() {
        let out = "pub\t0\t(mountable)\nTeam Share\t0\t(mountable)\nIPC$\t0\t(mountable)\nprint$\t0\t(mountable)\n";
        let names: Vec<String> = parse_gio_list(out).into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["pub", "Team Share"]);
        assert!(parse_gio_list("").is_empty());
    }
}
