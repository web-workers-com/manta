//! The Secret Service client against a real password store: GNOME Keyring
//! in a private D-Bus session, with a throwaway keyring folder. Store,
//! read, replace, delete; the same item through `secret-tool`; and what
//! happens without any service.
//!
//! Skips cleanly when `dbus-daemon` or `gnome-keyring-daemon` are missing
//! (they are in the Linux build container).

#![cfg(target_os = "linux")]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use manta_vfs::password_store::linux::{self as secret_service, Error};

const SERVICE: &str = "com.manta-filemanager.manta.test";

fn find(program: &str) -> Option<PathBuf> {
    ["/usr/bin", "/bin", "/usr/local/bin"]
        .iter()
        .map(|d| Path::new(d).join(program))
        .find(|p| p.exists())
}

/// A private session bus; returns its pid.
fn private_bus(runtime: &Path) -> Option<u32> {
    let out = Command::new(find("dbus-daemon")?)
        .args(["--session", "--fork", "--print-address=1", "--print-pid=1"])
        .env("XDG_RUNTIME_DIR", runtime)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    let address = lines.next()?.trim().to_string();
    let pid = lines.next()?.trim().parse().ok()?;
    // SAFETY: the one test of this binary sets these before any other
    // thread exists.
    unsafe {
        std::env::set_var("XDG_RUNTIME_DIR", runtime);
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", address);
    }
    Some(pid)
}

/// Ends the bus (by pid: it forked itself) and the keyring at the end.
struct Cleanup {
    bus: u32,
    keyring: Option<std::process::Child>,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        if let Some(mut keyring) = self.keyring.take() {
            let _ = keyring.kill();
            let _ = keyring.wait();
        }
        let _ = Command::new("kill").arg(self.bus.to_string()).status();
    }
}

#[test]
fn secrets_round_trip_through_gnome_keyring() {
    let (Some(_), Some(keyring)) = (find("dbus-daemon"), find("gnome-keyring-daemon")) else {
        eprintln!("skipping: dbus-daemon or gnome-keyring-daemon not found");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path().join("runtime");
    let data = dir.path().join("data");
    std::fs::create_dir_all(&runtime).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    // SAFETY: as above; the keyrings go into the temp folder.
    unsafe { std::env::set_var("XDG_DATA_HOME", &data) };

    // No bus at all: nothing is available, and that is told apart.
    // SAFETY: as above.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/bus") };
    assert!(!secret_service::available());
    assert!(matches!(
        secret_service::get(SERVICE, "anna"),
        Err(Error::Unavailable(_))
    ));

    let Some(bus) = private_bus(&runtime) else {
        eprintln!("skipping: no private D-Bus session");
        return;
    };
    let mut cleanup = Cleanup { bus, keyring: None };

    // The keyring, unlocked with a password on standard input (which also
    // creates the login keyring on first use).
    let mut daemon = Command::new(keyring)
        .args(["--unlock", "--components=secrets", "--foreground"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    daemon
        .stdin
        .take()
        .unwrap()
        .write_all(b"test-keyring-password\n")
        .unwrap();
    cleanup.keyring = Some(daemon);
    // Not before the daemon is up: asking the bus earlier makes it start
    // a second keyring daemon of its own (service activation), one that
    // never got the password and has no login keyring.
    let begun = std::time::Instant::now();
    let control = runtime.join("keyring/control");
    while !control.exists() && begun.elapsed() < std::time::Duration::from_secs(10) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    while !secret_service::available() {
        if begun.elapsed() > std::time::Duration::from_secs(10) {
            eprintln!("skipping: gnome-keyring did not come up");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    let account = "sftp://anna@files.example.org:22";
    assert_eq!(secret_service::get(SERVICE, account), Ok(None));
    secret_service::set(SERVICE, account, "Manta: test", "s3cret päss wörd").unwrap();
    assert_eq!(
        secret_service::get(SERVICE, account),
        Ok(Some("s3cret päss wörd".to_string()))
    );
    // Another account of the same service is its own item.
    secret_service::set(
        SERVICE,
        "ftp://bob@example.org:21",
        "Manta: test 2",
        "other",
    )
    .unwrap();
    assert_eq!(
        secret_service::get(SERVICE, account),
        Ok(Some("s3cret päss wörd".to_string()))
    );
    // Replacing keeps one item.
    secret_service::set(SERVICE, account, "Manta: test", "new").unwrap();
    assert_eq!(
        secret_service::get(SERVICE, account),
        Ok(Some("new".to_string()))
    );

    // The desktop's own tool finds the same item by the same attributes.
    if let Some(tool) = find("secret-tool") {
        let out = Command::new(tool)
            .args(["lookup", "service", SERVICE, "account", account])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "new");
    }

    // Google Drive's refresh tokens go the same way (`gdrive::store`).
    {
        use manta_vfs::gdrive::{KeychainStore, TokenStore, KEYCHAIN_SERVICE};
        let email = "anna.test@example.org";
        assert_eq!(KeychainStore.load(email).unwrap(), None);
        KeychainStore.save(email, "refresh-token-1").unwrap();
        assert_eq!(
            KeychainStore.load(email).unwrap().as_deref(),
            Some("refresh-token-1")
        );
        assert_eq!(
            secret_service::get(KEYCHAIN_SERVICE, email),
            Ok(Some("refresh-token-1".to_string()))
        );
        KeychainStore.delete(email).unwrap();
        assert_eq!(KeychainStore.load(email).unwrap(), None);
    }

    secret_service::delete(SERVICE, account).unwrap();
    assert_eq!(secret_service::get(SERVICE, account), Ok(None));
    // Deleting what isn't there is fine; the other item is untouched.
    secret_service::delete(SERVICE, account).unwrap();
    assert_eq!(
        secret_service::get(SERVICE, "ftp://bob@example.org:21"),
        Ok(Some("other".to_string()))
    );
}
