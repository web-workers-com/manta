//! The SMB backend on Linux against a real server: Samba's `smbd`, started
//! unprivileged on 127.0.0.1 with a throwaway config, user and folder.
//! Manta mounts the share through GVfs (`gio mount`) in a private D-Bus
//! session and works in it: list, upload, download, rename, delete, the
//! share list, a wrong password, a missing share, and unmounting.
//!
//! Skips cleanly when something is missing: `smbd` / `pdbedit` (package
//! samba), `gio` and GVfs with its SMB and FUSE parts, `dbus-daemon`, or
//! `/dev/fuse` (in the Linux build container: `LINUX_FUSE=1
//! scripts/linux-docker.sh …`).

#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use manta_core::{Auth, ConnectionConfig, Protocol, SmbOptions, Vfs, VfsError, VfsPath};
use manta_vfs::SmbFs;

const PASS: &str = "s3cret pass";

struct Server {
    smbd: Child,
    dbus_pid: Option<u32>,
    port: u16,
    user: String,
    /// The shared folder on disk.
    share_dir: PathBuf,
    _dir: tempfile::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.smbd.kill();
        let _ = self.smbd.wait();
        // Ends gvfsd and its FUSE bridge with it.
        if let Some(pid) = self.dbus_pid {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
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
    ["/usr/sbin", "/usr/bin", "/usr/local/bin", "/sbin", "/bin"]
        .iter()
        .map(|d| Path::new(d).join(program))
        .find(|p| p.exists())
}

/// A private D-Bus session with its own runtime folder, so GVfs and its
/// mounts stay inside this test. Returns the bus daemon's pid.
fn private_session(d: &Path) -> Option<u32> {
    let runtime = d.join("runtime");
    std::fs::create_dir_all(&runtime).ok()?;
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).ok()?;
    }
    let out = Command::new(find("dbus-daemon")?)
        .args(["--session", "--fork", "--print-address=1", "--print-pid=1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    let address = lines.next()?.trim().to_string();
    let pid = lines.next()?.trim().parse().ok()?;
    // SAFETY: the one test of this binary sets these before any other
    // thread exists.
    unsafe {
        std::env::set_var("XDG_RUNTIME_DIR", &runtime);
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", address);
    }
    Some(pid)
}

fn start() -> Option<Server> {
    let need = |name: &str| {
        let p = find(name);
        if p.is_none() {
            eprintln!("skipping: {name} not found");
        }
        p
    };
    let smbd = need("smbd")?;
    let pdbedit = need("pdbedit")?;
    need("gio")?;
    need("dbus-daemon")?;
    if std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/fuse")
        .is_err()
    {
        eprintln!("skipping: /dev/fuse is not available (GVfs shows mounts through FUSE)");
        return None;
    }
    let dir = tempfile::tempdir().ok()?;
    let d = dir.path().to_path_buf();
    let share_dir = d.join("share");
    for sub in [
        "share", "private", "lock", "state", "cache", "pid", "ncalrpc",
    ] {
        std::fs::create_dir_all(d.join(sub)).ok()?;
    }
    let user = Command::new("id").arg("-un").output().ok()?;
    let user = String::from_utf8_lossy(&user.stdout).trim().to_string();
    let port = free_port();
    let conf = d.join("smb.conf");
    std::fs::write(
        &conf,
        format!(
            "[global]\n  smb ports = {port}\n  bind interfaces only = yes\n  interfaces = 127.0.0.1\n\
             \x20 private dir = {d}/private\n  lock directory = {d}/lock\n  state directory = {d}/state\n\
             \x20 cache directory = {d}/cache\n  pid directory = {d}/pid\n  ncalrpc dir = {d}/ncalrpc\n\
             \x20 log file = {d}/log.%m\n  passdb backend = tdbsam:{d}/private/passdb.tdb\n\
             \x20 security = user\n  map to guest = Never\n  guest account = {user}\n\
             \x20 server role = standalone server\n  disable spoolss = yes\n  load printers = no\n\
             \x20 server min protocol = SMB2\n\
             [pub]\n  path = {d}/share\n  read only = no\n\
             [Team Share]\n  path = {d}/share\n  read only = no\n",
            d = d.display()
        ),
    )
    .ok()?;
    // The SMB user with its password (twice, on standard input).
    let mut add = Command::new(pdbedit)
        .arg("-s")
        .arg(&conf)
        .args(["-a", "-u", &user, "-t"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    add.stdin
        .take()?
        .write_all(format!("{PASS}\n{PASS}\n").as_bytes())
        .ok()?;
    if !add.wait().ok()?.success() {
        eprintln!("skipping: pdbedit could not add the test user");
        return None;
    }
    let child = Command::new(smbd)
        .args(["-F", "--no-process-group", "-s"])
        .arg(&conf)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut server = Server {
        smbd: child,
        dbus_pid: None,
        port,
        user,
        share_dir,
        _dir: dir,
    };
    let begun = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        if matches!(server.smbd.try_wait(), Ok(Some(_))) || begun.elapsed() > Duration::from_secs(8)
        {
            eprintln!("skipping: smbd did not come up");
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let Some(pid) = private_session(&d) else {
        eprintln!("skipping: no private D-Bus session");
        return None;
    };
    server.dbus_pid = Some(pid);
    Some(server)
}

fn config(server: &Server, share: &str, password: &str) -> ConnectionConfig {
    ConnectionConfig {
        name: String::new(),
        protocol: Protocol::Smb,
        host: "127.0.0.1".into(),
        port: server.port,
        username: server.user.clone(),
        auth: Auth::Password(password.into()),
        initial_path: None,
        s3: None,
        container: None,
        ftp: None,
        webdav: None,
        smb: Some(Box::new(SmbOptions {
            share: share.into(),
        })),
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

#[test]
fn smb_against_samba_through_gvfs() {
    let Some(server) = start() else {
        return;
    };
    let disk = &server.share_dir;
    std::fs::write(disk.join("seed.txt"), "from the server").unwrap();

    // The share list of the server (administrative shares left out).
    let shares: Vec<String> = manta_vfs::smb::list_shares(&config(&server, "", PASS))
        .expect("share list")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(shares, ["pub", "Team Share"]);

    // Mount, and work in the share.
    let fs = SmbFs::connect(&config(&server, "pub", PASS)).expect("connect");
    assert_eq!(names(&fs, "/"), [("seed.txt".to_string(), false)]);
    assert_eq!(read(&fs, "/seed.txt"), b"from the server");

    let mut w = fs.open_write(&VfsPath::new("/Hello Wörld.txt")).unwrap();
    w.write_all(b"hello").unwrap();
    w.flush().unwrap();
    drop(w);
    let big = body(3_000_000);
    let mut w = fs.open_write(&VfsPath::new("/big.bin")).unwrap();
    for c in big.chunks(1 << 18) {
        w.write_all(c).unwrap();
    }
    w.flush().unwrap();
    drop(w);
    assert_eq!(
        std::fs::read(disk.join("Hello Wörld.txt")).unwrap(),
        b"hello"
    );
    assert_eq!(std::fs::read(disk.join("big.bin")).unwrap(), big);
    assert_eq!(read(&fs, "/big.bin"), big);
    assert_eq!(
        fs.stat(&VfsPath::new("/big.bin")).unwrap().size,
        big.len() as u64
    );

    fs.create_dir(&VfsPath::new("/A & B")).unwrap();
    fs.rename(
        &VfsPath::new("/Hello Wörld.txt"),
        &VfsPath::new("/A & B/moved.txt"),
    )
    .unwrap();
    assert_eq!(read(&fs, "/A & B/moved.txt"), b"hello");
    fs.rename(&VfsPath::new("/A & B"), &VfsPath::new("/Renamed"))
        .unwrap();
    assert!(disk.join("Renamed/moved.txt").exists());
    assert_eq!(
        names(&fs, "/"),
        [
            ("Renamed".to_string(), true),
            ("big.bin".to_string(), false),
            ("seed.txt".to_string(), false)
        ]
    );
    fs.remove_file(&VfsPath::new("/Renamed/moved.txt")).unwrap();
    fs.remove_dir(&VfsPath::new("/Renamed")).unwrap();
    fs.remove_file(&VfsPath::new("/big.bin")).unwrap();
    assert_eq!(names(&fs, "/"), [("seed.txt".to_string(), false)]);
    assert!(!disk.join("big.bin").exists());

    // A second connection to the same share reuses the mount; a share
    // whose name has a space mounts too.
    let again = SmbFs::connect(&config(&server, "pub", PASS)).expect("second connection");
    assert_eq!(read(&again, "/seed.txt"), b"from the server");
    drop(again);
    let spaced = SmbFs::connect(&config(&server, "Team Share", PASS)).expect("share with a space");
    assert_eq!(read(&spaced, "/seed.txt"), b"from the server");
    spaced.unmount_now().expect("unmount");

    // Disconnecting unmounts what Manta mounted.
    fs.unmount_now().expect("unmount");
    let gvfs = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap()).join("gvfs");
    let left: Vec<String> = std::fs::read_dir(&gvfs)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(left.is_empty(), "still mounted: {left:?}");

    // Refused and missing.
    let e = SmbFs::connect(&config(&server, "pub", "wrong"))
        .err()
        .unwrap();
    assert!(matches!(e, VfsError::Auth(_)), "{e:?}");
    let e = SmbFs::connect(&config(&server, "missing", PASS))
        .err()
        .unwrap();
    assert!(matches!(e, VfsError::NotFound(_)), "{e:?}");
    let mut gone = config(&server, "pub", PASS);
    gone.port = free_port();
    let e = SmbFs::connect(&gone).err().unwrap();
    assert!(matches!(e, VfsError::Connection(_)), "{e:?}");
}
