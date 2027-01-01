//! Administrator rights on Linux: polkit's `pkexec` starts the helper after
//! the desktop's authentication dialog. The channel is the helper's
//! standard input and output, which nobody but Manta holds.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use manta_core::{VfsError, VfsResult};

use super::{expect_hello, Channel, Rights, HELPER_FLAG, STDIO};

/// `pkexec` exits with this when the user closed the dialog …
const DISMISSED: i32 = 126;
/// … and with this when the user is not allowed, or nobody could ask.
const NOT_AUTHORIZED: i32 = 127;

/// Where `pkexec` is, if polkit is installed: the usual places first, then
/// the `PATH` (NixOS keeps it in `/run/wrappers/bin`).
fn pkexec() -> Option<PathBuf> {
    let usual = ["/usr/bin", "/bin", "/usr/local/bin", "/run/wrappers/bin"]
        .into_iter()
        .map(PathBuf::from);
    let path = std::env::var_os("PATH").unwrap_or_default();
    usual
        .chain(std::env::split_paths(&path))
        .map(|dir| dir.join("pkexec"))
        .find(|p| p.is_file())
}

/// The started `pkexec`: waited for once the channel is closed (the helper
/// then ends), off the thread that closes it.
struct Reap(Option<Child>);

impl Drop for Reap {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = std::thread::Builder::new()
                .name("admin-helper-exit".into())
                .spawn(move || {
                    let _ = child.wait();
                });
        }
    }
}

pub(super) fn launch(program: &Path, _prompt: &str, rights: Rights) -> VfsResult<Channel> {
    let mut command = match rights {
        Rights::Administrator => {
            let pkexec = pkexec().ok_or_else(|| {
                VfsError::Unsupported(
                    "administrator rights need polkit (the program pkexec), which is not installed"
                        .into(),
                )
            })?;
            let mut c = Command::new(pkexec);
            c.arg(program);
            c
        }
        Rights::Same => Command::new(program),
    };
    let mut child = command
        .arg(HELPER_FLAG)
        .arg(STDIO)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(VfsError::Io)?;
    let (Some(stdin), Some(mut stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return Err(VfsError::Other(
            "the administrator helper has no channel".into(),
        ));
    };
    // What pkexec says when it refuses. The pipe is read to its end so
    // that the helper can never block on it.
    let said = std::thread::Builder::new()
        .name("admin-helper-stderr".into())
        .spawn(move || first_lines(stderr))
        .map_err(VfsError::Io)?;

    // Blocks while the authentication dialog is open.
    match expect_hello(&mut stdout) {
        Ok(()) => Ok(Channel {
            reader: Box::new(stdout),
            writer: Box::new(stdin),
            session: Some(Box::new(Reap(Some(child)))),
        }),
        Err(e) => {
            // Closing the channel ends a helper that did start.
            drop(stdin);
            drop(stdout);
            let code = child.wait().ok().and_then(|s| s.code());
            let said = said.join().unwrap_or_default();
            Err(refusal(rights, code, &said, &e))
        }
    }
}

/// Why there is no helper, from pkexec's exit code and words.
fn refusal(rights: Rights, code: Option<i32>, said: &str, hello: &io::Error) -> VfsError {
    let said = said.trim();
    match (rights, code) {
        (Rights::Administrator, Some(DISMISSED)) => VfsError::Cancelled,
        (Rights::Administrator, Some(NOT_AUTHORIZED)) => VfsError::Auth(if said.is_empty() {
            "polkit did not grant administrator rights".into()
        } else {
            said.to_string()
        }),
        _ if said.is_empty() => {
            VfsError::Other(format!("the administrator helper did not start: {hello}"))
        }
        _ => VfsError::Other(format!("the administrator helper did not start: {said}")),
    }
}

/// The first 4 KiB of `from` as text; the rest is read and dropped.
fn first_lines(mut from: impl Read) -> String {
    let mut kept = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        match from.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let room = 4096usize.saturating_sub(kept.len());
                kept.extend_from_slice(&buf[..n.min(room)]);
            }
        }
    }
    String::from_utf8_lossy(&kept).into_owned()
}

/// The helper's side of a channel other than standard input and output:
/// there is none on Linux.
pub(super) fn serve_on(channel: &OsStr) -> io::Result<()> {
    Err(io::Error::other(format!(
        "unknown channel {}",
        channel.to_string_lossy()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkexec_exit_codes_become_the_right_errors() {
        let eof: io::Error = io::ErrorKind::UnexpectedEof.into();
        assert!(matches!(
            refusal(Rights::Administrator, Some(126), "", &eof),
            VfsError::Cancelled
        ));
        match refusal(
            Rights::Administrator,
            Some(127),
            "Error executing command as another user: Not authorized\n",
            &eof,
        ) {
            VfsError::Auth(text) => assert!(text.ends_with("Not authorized"), "{text}"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            refusal(Rights::Administrator, Some(127), "", &eof),
            VfsError::Auth(_)
        ));
        // Any other end is an error with what is known about it.
        match refusal(Rights::Administrator, Some(1), "boom", &eof) {
            VfsError::Other(text) => assert!(text.ends_with("boom"), "{text}"),
            other => panic!("{other:?}"),
        }
        // Without a question nobody can have said no.
        assert!(matches!(
            refusal(Rights::Same, Some(126), "", &eof),
            VfsError::Other(_)
        ));
    }

    #[test]
    fn only_the_start_of_what_was_said_is_kept() {
        let long = vec![b'x'; 10_000];
        assert_eq!(first_lines(&long[..]).len(), 4096);
        assert_eq!(first_lines(&b"no agent\n"[..]), "no agent\n");
    }
}
