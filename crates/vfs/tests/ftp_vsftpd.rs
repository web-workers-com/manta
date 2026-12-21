//! The FTP and FTPS backends against a real server: `vsftpd`, started
//! unprivileged on 127.0.0.1 with a throwaway config and folder, and
//! stopped afterwards. List, upload, download, ranged read, rename,
//! delete; FTPS with explicit TLS (`AUTH TLS`), encrypted data
//! connections and a certificate from a throwaway CA.
//!
//! Skips cleanly when `vsftpd` or `openssl` are missing (they are in the
//! Linux build container, `packaging/linux/Dockerfile`).
//!
//! Unprivileged, vsftpd can't check passwords, so the login is its
//! anonymous one, and it can't confine the login to its folder either:
//! the tests work in the `pub` folder by its path on disk.

// The servers and file modes this needs are Unix ones.
#![cfg(unix)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use manta_core::{
    Auth, ConnectionConfig, FtpDataChannel, FtpOptions, Protocol, Vfs, VfsError, VfsPath,
};

struct Vsftpd {
    child: Child,
    port: u16,
    /// The writable folder on disk (`/pub` on the server).
    pub_dir: PathBuf,
    _dir: tempfile::TempDir,
}

impl Drop for Vsftpd {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn find(program: &str) -> Option<PathBuf> {
    [
        "/usr/sbin",
        "/usr/bin",
        "/usr/local/sbin",
        "/usr/local/bin",
        "/sbin",
        "/bin",
    ]
    .iter()
    .map(|d| Path::new(d).join(program))
    .find(|p| p.exists())
}

fn run(cmd: &mut Command) -> bool {
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A CA and a server certificate for `localhost` signed by it; returns
/// (CA certificate, server certificate, server key).
fn certificates(openssl: &Path, d: &Path) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let (ca_key, ca) = (d.join("ca.key"), d.join("ca.pem"));
    let (key, csr, cert) = (
        d.join("server.key"),
        d.join("server.csr"),
        d.join("server.pem"),
    );
    let ext = d.join("ext.cnf");
    std::fs::write(
        &ext,
        "subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=CA:FALSE\n\
         keyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n",
    )
    .ok()?;
    let ok = run(Command::new(openssl)
        .args([
            "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
        ])
        .args(["-subj", "/CN=Manta test CA"])
        .args(["-addext", "basicConstraints=critical,CA:TRUE"])
        .args(["-addext", "keyUsage=critical,keyCertSign,cRLSign"])
        .arg("-keyout")
        .arg(&ca_key)
        .arg("-out")
        .arg(&ca))
        && run(Command::new(openssl)
            .args([
                "req",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-subj",
                "/CN=localhost",
            ])
            .arg("-keyout")
            .arg(&key)
            .arg("-out")
            .arg(&csr))
        && run(Command::new(openssl)
            .args(["x509", "-req", "-days", "2", "-CAcreateserial"])
            .arg("-in")
            .arg(&csr)
            .arg("-CA")
            .arg(&ca)
            .arg("-CAkey")
            .arg(&ca_key)
            .arg("-extfile")
            .arg(&ext)
            .arg("-out")
            .arg(&cert));
    ok.then_some((ca, cert, key))
}

/// How the server speaks TLS.
#[derive(Clone, Copy, PartialEq)]
enum Tls {
    Off,
    /// TLS 1.2 at most; data connections must reuse the control
    /// connection's session (`require_ssl_reuse`), as many servers ask.
    V12Reuse,
    /// Whatever the server's OpenSSL offers (TLS 1.3). Without
    /// `require_ssl_reuse`: vsftpd 3.0.3 can't recognise a TLS 1.3
    /// resumption and would refuse every data connection.
    // The TLS test doesn't run on macOS.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Newest,
}

/// Start vsftpd; with TLS, also its certificate's CA.
fn start(tls: Tls) -> Option<(Vsftpd, Option<PathBuf>)> {
    let Some(vsftpd) = find("vsftpd") else {
        eprintln!("skipping: vsftpd not found");
        return None;
    };
    let dir = tempfile::tempdir().ok()?;
    let d = dir.path().to_path_buf();
    let root = d.join("root");
    let pub_dir = root.join("pub");
    std::fs::create_dir_all(&pub_dir).ok()?;
    std::fs::create_dir_all(d.join("empty")).ok()?;
    // vsftpd refuses a writable login folder.
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).ok()?;
    }
    // The anonymous login runs as the user who started the server.
    let user = Command::new("id").arg("-un").output().ok()?;
    let user = String::from_utf8_lossy(&user.stdout).trim().to_string();
    let port = free_port();
    let (pasv_min, pasv_max) = (free_port(), free_port());
    let (pasv_min, pasv_max) = (pasv_min.min(pasv_max), pasv_min.max(pasv_max));
    let mut conf = format!(
        "listen=YES\nlisten_address=127.0.0.1\nlisten_port={port}\nbackground=NO\n\
         run_as_launching_user=YES\nseccomp_sandbox=NO\nftp_username={user}\n\
         anonymous_enable=YES\nno_anon_password=YES\nlocal_enable=NO\n\
         anon_root={root}\nsecure_chroot_dir={empty}\n\
         write_enable=YES\nanon_upload_enable=YES\nanon_mkdir_write_enable=YES\n\
         anon_other_write_enable=YES\nanon_umask=022\n\
         pasv_enable=YES\npasv_address=127.0.0.1\npasv_min_port={pasv_min}\npasv_max_port={pasv_max}\n\
         xferlog_enable=NO\nvsftpd_log_file={log}\n",
        root = root.display(),
        empty = d.join("empty").display(),
        log = d.join("vsftpd.log").display(),
        user = user,
    );
    let mut ca = None;
    let mut openssl_conf = None;
    if tls != Tls::Off {
        let Some(openssl) = find("openssl") else {
            eprintln!("skipping: openssl not found");
            return None;
        };
        let Some((ca_cert, cert, key)) = certificates(&openssl, &d) else {
            eprintln!("skipping: openssl could not make the test certificates");
            return None;
        };
        conf.push_str(&format!(
            "ssl_enable=YES\nallow_anon_ssl=YES\nforce_anon_logins_ssl=YES\nforce_anon_data_ssl=YES\n\
             ssl_sslv2=NO\nssl_sslv3=NO\nrequire_ssl_reuse={}\nssl_ciphers=HIGH\n\
             rsa_cert_file={}\nrsa_private_key_file={}\n",
            if tls == Tls::V12Reuse { "YES" } else { "NO" },
            cert.display(),
            key.display()
        ));
        ca = Some(ca_cert);
        if tls == Tls::V12Reuse {
            // vsftpd has no setting for the newest TLS version; its
            // OpenSSL takes one from this file.
            let path = d.join("openssl.cnf");
            std::fs::write(
                &path,
                "openssl_conf = conf\n[conf]\nssl_conf = ssl\n[ssl]\nsystem_default = sys\n\
                 [sys]\nMaxProtocol = TLSv1.2\n",
            )
            .ok()?;
            openssl_conf = Some(path);
        }
    }
    let conf_path = d.join("vsftpd.conf");
    std::fs::write(&conf_path, conf).ok()?;
    let mut cmd = Command::new(vsftpd);
    if let Some(path) = &openssl_conf {
        cmd.env("OPENSSL_CONF", path);
    }
    let child = cmd
        .arg(&conf_path)
        // vsftpd reports config errors ("500 OOPS: …") on stdout.
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut server = Vsftpd {
        child,
        port,
        pub_dir,
        _dir: dir,
    };
    let begun = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        if let Ok(Some(status)) = server.child.try_wait() {
            let mut err = String::new();
            if let Some(mut e) = server.child.stdout.take() {
                let _ = e.read_to_string(&mut err);
            }
            eprintln!("skipping: vsftpd exited ({status}): {}", err.trim());
            return None;
        }
        if begun.elapsed() > Duration::from_secs(5) {
            eprintln!("skipping: vsftpd did not come up");
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Some((server, ca))
}

fn config(server: &Vsftpd, protocol: Protocol) -> ConnectionConfig {
    ConnectionConfig {
        name: String::new(),
        protocol,
        // The certificate is for "localhost".
        host: "localhost".into(),
        port: server.port,
        username: "anonymous".into(),
        auth: Auth::Password("manta@example.org".into()),
        initial_path: None,
        s3: None,
        container: None,
        ftp: Some(Box::new(FtpOptions {
            data_channel: FtpDataChannel::Require,
        })),
        webdav: None,
        smb: None,
    }
}

fn body(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i % 251) as u8 ^ (i / 251) as u8)
        .collect()
}

fn read(fs: &dyn Vfs, p: &str) -> Vec<u8> {
    let mut out = Vec::new();
    fs.open_read(&VfsPath::new(p))
        .unwrap()
        .read_to_end(&mut out)
        .unwrap();
    out
}

fn names(fs: &dyn Vfs, dir: &str) -> Vec<(String, bool)> {
    let mut names: Vec<(String, bool)> = fs
        .list(&VfsPath::new(dir))
        .unwrap()
        .into_iter()
        .map(|e| (e.name.clone(), e.is_dir()))
        .collect();
    names.sort();
    names
}

/// List, upload, download, ranged read, rename and delete in the
/// writable folder. Unprivileged, vsftpd can't confine the login to its
/// folder, so server paths are the paths on disk.
fn exercise(fs: &dyn Vfs, disk: &Path) {
    let base = disk.to_string_lossy().into_owned();
    let at = |rel: &str| VfsPath::new(&format!("{base}/{rel}"));
    let parent = disk.parent().unwrap().to_string_lossy().into_owned();
    assert_eq!(names(fs, &parent), [("pub".to_string(), true)]);
    assert!(names(fs, &base).is_empty());

    // Upload: small and large, with a name that needs UTF-8.
    let mut w = fs.open_write(&at("Hello Wörld.txt")).unwrap();
    w.write_all(b"hello").unwrap();
    w.flush().unwrap();
    drop(w);
    assert_eq!(
        std::fs::read(disk.join("Hello Wörld.txt")).unwrap(),
        b"hello"
    );
    let big = body(3_000_000);
    let mut w = fs.open_write(&at("big.bin")).unwrap();
    for c in big.chunks(1 << 18) {
        w.write_all(c).unwrap();
    }
    w.flush().unwrap();
    drop(w);
    assert_eq!(std::fs::read(disk.join("big.bin")).unwrap(), big);

    // Folders, listing, stat.
    fs.create_dir(&at("A & B")).unwrap();
    assert_eq!(
        names(fs, &base),
        [
            ("A & B".to_string(), true),
            ("Hello Wörld.txt".to_string(), false),
            ("big.bin".to_string(), false)
        ]
    );
    let st = fs.stat(&at("big.bin")).unwrap();
    assert_eq!(st.size, big.len() as u64);
    assert!(st.modified.is_some());

    // Download: whole and from an offset (resume).
    assert_eq!(read(fs, at("Hello Wörld.txt").as_str()), b"hello");
    assert_eq!(read(fs, at("big.bin").as_str()), big);
    let mut tail = Vec::new();
    fs.open_read_at(&at("big.bin"), 2_000_000)
        .unwrap()
        .read_to_end(&mut tail)
        .unwrap();
    assert_eq!(tail, big[2_000_000..]);

    // Rename a file into a folder, then the folder.
    fs.rename(&at("Hello Wörld.txt"), &at("A & B/moved.txt"))
        .unwrap();
    assert_eq!(read(fs, at("A & B/moved.txt").as_str()), b"hello");
    fs.rename(&at("A & B"), &at("Renamed")).unwrap();
    assert!(disk.join("Renamed/moved.txt").exists());

    // Delete files and the folder; a missing file is NotFound.
    fs.remove_file(&at("Renamed/moved.txt")).unwrap();
    fs.remove_dir(&at("Renamed")).unwrap();
    fs.remove_file(&at("big.bin")).unwrap();
    assert!(names(fs, &base).is_empty());
    assert!(std::fs::read_dir(disk).unwrap().next().is_none());
    assert!(matches!(
        fs.open_read(&at("missing.txt")).map(|_| ()),
        Err(VfsError::NotFound(_))
    ));
}

#[test]
fn ftp_against_vsftpd() {
    let Some((server, _)) = start(Tls::Off) else {
        return;
    };
    let fs = manta_vfs::connect(&config(&server, Protocol::Ftp)).expect("connect");
    exercise(fs.as_ref(), &server.pub_dir);
}

/// Explicit TLS (`AUTH TLS`) with encrypted data connections, verified
/// against the system's certificate store, here extended by the test CA
/// through `SSL_CERT_FILE` (how OpenSSL-style systems add a CA). Once with
/// TLS 1.2 and required session reuse, once with the newest TLS.
#[cfg(not(target_os = "macos"))]
#[test]
fn ftps_against_vsftpd() {
    // One CA file for both rounds: each round adds its CA before it
    // connects.
    let ca_file = std::env::temp_dir().join(format!("manta-ftps-ca-{}.pem", std::process::id()));
    std::fs::write(&ca_file, "").unwrap();
    // SAFETY: no other thread of this test binary reads the environment
    // here (`ftp_against_vsftpd` uses no TLS).
    unsafe { std::env::set_var("SSL_CERT_FILE", &ca_file) };
    for tls in [Tls::V12Reuse, Tls::Newest] {
        let Some((server, ca)) = start(tls) else {
            break;
        };
        let mut all = std::fs::read(&ca_file).unwrap();
        all.extend(std::fs::read(ca.expect("the CA")).unwrap());
        std::fs::write(&ca_file, all).unwrap();
        let fs = manta_vfs::connect(&config(&server, Protocol::Ftps)).expect("connect");
        exercise(fs.as_ref(), &server.pub_dir);
    }
    let _ = std::fs::remove_file(&ca_file);
}
