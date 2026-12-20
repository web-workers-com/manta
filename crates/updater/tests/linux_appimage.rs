//! End-to-end tests of the updater outside macOS, against a local HTTP
//! server on 127.0.0.1 with a test key: a new AppImage is published in a
//! signed feed, found, downloaded, verified and swapped in for the
//! "running" one. And what must not happen: a release from the Mac feed,
//! a file that is no AppImage, a tampered download change nothing.

#![cfg(target_os = "linux")]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use ed25519_dalek::SigningKey;
use manta_updater::download::sha256_file;
use manta_updater::linux::{self, APP_ID};
use manta_updater::*;

// ---------------------------------------------------------------- tiny HTTP server

struct Server {
    port: u16,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl Server {
    fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let shared = files.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let files = shared.clone();
                std::thread::spawn(move || {
                    let _ = handle(stream, &files);
                });
            }
        });
        Server { port, files }
    }
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/{path}", self.port)
    }
    fn put(&self, path: &str, data: Vec<u8>) {
        self.files.lock().unwrap().insert(path.to_string(), data);
    }
}

fn handle(stream: TcpStream, files: &Mutex<HashMap<String, Vec<u8>>>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let path = line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .trim_start_matches('/')
        .to_string();
    let mut start = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h == "\r\n" {
            break;
        }
        if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
            start = v.trim().trim_end_matches('-').parse().unwrap_or(0);
        }
    }
    let data = files.lock().unwrap().get(&path).cloned();
    let mut out = stream;
    let Some(data) = data else {
        return out.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    };
    let (status, body) = if start > 0 && start < data.len() {
        (
            format!(
                "206 Partial Content\r\nContent-Range: bytes {start}-{}/{}",
                data.len() - 1,
                data.len()
            ),
            &data[start..],
        )
    } else {
        ("200 OK".to_string(), &data[..])
    };
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    out.write_all(body)?;
    out.flush()
}

// ---------------------------------------------------------------- fixtures

/// The test feed's key (never a real one).
fn key() -> SigningKey {
    SigningKey::from_bytes(&[7u8; 32])
}

/// Bytes with an AppImage's header and `body` after it.
fn appimage(body: &str) -> Vec<u8> {
    let mut bytes = vec![
        0x7f, b'E', b'L', b'F', 2, 1, 1, 0, b'A', b'I', 2, 0, 0, 0, 0, 0,
    ];
    bytes.extend_from_slice(body.as_bytes());
    // Big enough to be more than one read.
    bytes.extend(std::iter::repeat_n(b'.', 200_000));
    bytes
}

/// A release entry for `bytes`, signed with `key` for `app_id`.
fn release_for(version: &str, bytes: &[u8], url: &str, key: &SigningKey, app_id: &str) -> Release {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f");
    std::fs::write(&p, bytes).unwrap();
    let (sha256, size) = sha256_file(&p).unwrap();
    let mut r = Release {
        version: Version::parse(version).unwrap(),
        channel: None,
        published: Utc::now().fixed_offset(),
        // Part of the format; ignored outside macOS.
        min_macos: "99.0".into(),
        notes: Notes {
            en: "New things".into(),
            de: Some("Neues".into()),
        },
        url: url.into(),
        size,
        sha256,
        signature: String::new(),
    };
    keys::sign_release(key, app_id, &mut r).unwrap();
    r
}

fn publish(server: &Server, releases: Vec<Release>, key: &SigningKey, app_id: &str) -> String {
    let m = Manifest {
        schema: SCHEMA,
        app_id: app_id.into(),
        channel: Channel::Stable,
        generated: None,
        releases,
    };
    let json = m.to_json();
    server.put("feed/update.json", json.clone().into_bytes());
    server.put(
        "feed/update.json.sig",
        keys::sign_manifest(key, json.as_bytes()).into_bytes(),
    );
    server.url("feed/update.json")
}

struct Fixture {
    _tmp: tempfile::TempDir,
    server: Server,
    /// The "installed" AppImage (version 0.4.16).
    installed: PathBuf,
    downloads: PathBuf,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let apps = tmp.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    let installed = apps.join("Manta-x86_64.AppImage");
    std::fs::write(&installed, appimage("version 0.4.16")).unwrap();
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&installed, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    Fixture {
        downloads: tmp.path().join("downloads"),
        server: Server::start(),
        installed,
        _tmp: tmp,
    }
}

fn updater(fx: &Fixture, feed: &str) -> Updater {
    Updater::new(UpdaterConfig {
        feed_url: feed.to_string(),
        app_id: APP_ID.to_string(),
        current_version: Version::parse("0.4.16").unwrap(),
        channel: Channel::Stable,
        public_key: key().verifying_key(),
        download_dir: fx.downloads.clone(),
        bundle_path: Some(fx.installed.clone()),
        backup: BackupDisposal::Delete,
        relaunch: false,
        os_version: None,
    })
}

/// Wait until the updater is idle again; its status then.
fn settle(u: &Updater) -> UpdateStatus {
    let begun = Instant::now();
    while u.is_busy() {
        assert!(
            begun.elapsed() < Duration::from_secs(30),
            "the updater hangs"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    u.status()
}

fn installed_text(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    String::from_utf8_lossy(&bytes[16..])
        .trim_end_matches('.')
        .to_string()
}

// ---------------------------------------------------------------- tests

#[test]
fn an_appimage_update_is_found_verified_and_swapped_in() {
    let fx = fixture();
    let new = appimage("version 0.5.0");
    fx.server
        .put("feed/Manta-0.5.0-x86_64.AppImage", new.clone());
    let release = release_for("0.5.0", &new, "Manta-0.5.0-x86_64.AppImage", &key(), APP_ID);
    let feed = publish(&fx.server, vec![release], &key(), APP_ID);
    let u = updater(&fx, &feed);
    assert_eq!(u.install_blocker(), None);

    assert!(u.check(None));
    let UpdateStatus::Available(found) = settle(&u) else {
        panic!("no update found: {:?} {:?}", u.status(), u.last_error());
    };
    assert_eq!(found.version.to_string(), "0.5.0");

    assert!(u.download());
    assert!(
        matches!(settle(&u), UpdateStatus::ReadyToInstall(_)),
        "{:?} {:?}",
        u.status(),
        u.last_error()
    );
    // Nothing is replaced before the user says so.
    assert_eq!(installed_text(&fx.installed), "version 0.4.16");

    assert!(u.install_and_relaunch());
    assert_eq!(
        settle(&u),
        UpdateStatus::Installed { relaunch: false },
        "{:?}",
        u.last_error()
    );
    assert_eq!(installed_text(&fx.installed), "version 0.5.0");
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&fx.installed)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "the new AppImage is executable");
    }
    // Only the AppImage is left in its folder.
    let left: Vec<String> = std::fs::read_dir(fx.installed.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["Manta-x86_64.AppImage"]);

    // The same version again: nothing to do.
    let again = Updater::new(UpdaterConfig {
        current_version: Version::parse("0.5.0").unwrap(),
        ..u.config()
    });
    assert!(again.check(None));
    assert_eq!(settle(&again), UpdateStatus::UpToDate);
}

/// The Mac feed (its app id, here even signed with the same key) is
/// refused at the check: nothing is offered, nothing downloaded.
#[test]
fn the_mac_feed_is_never_taken() {
    let fx = fixture();
    let zip = b"PK\x03\x04 Manta.app for macOS, zipped".to_vec();
    fx.server.put("feed/Manta-0.5.0.zip", zip.clone());
    let release = release_for("0.5.0", &zip, "Manta-0.5.0.zip", &key(), DEFAULT_APP_ID);
    let feed = publish(&fx.server, vec![release], &key(), DEFAULT_APP_ID);
    let u = updater(&fx, &feed);
    assert!(u.check(None));
    let status = settle(&u);
    assert!(
        matches!(status, UpdateStatus::Failed(_)),
        "a feed for another app must fail: {status:?}"
    );
    assert!(!fx.downloads.join("Manta-0.5.0.zip").exists());
    assert_eq!(installed_text(&fx.installed), "version 0.4.16");
}

/// A correctly signed release whose file is not an AppImage (a feed set
/// up with the wrong artifact) is downloaded but never installed.
#[test]
fn a_file_that_is_no_appimage_is_not_installed() {
    let fx = fixture();
    let zip = b"PK\x03\x04 not an AppImage".to_vec();
    fx.server.put("feed/Manta-0.5.0.zip", zip.clone());
    let release = release_for("0.5.0", &zip, "Manta-0.5.0.zip", &key(), APP_ID);
    let feed = publish(&fx.server, vec![release], &key(), APP_ID);
    let u = updater(&fx, &feed);
    assert!(u.check(None));
    assert!(matches!(settle(&u), UpdateStatus::Available(_)));
    assert!(u.download());
    let status = settle(&u);
    assert!(matches!(status, UpdateStatus::Failed(_)), "{status:?}");
    assert!(!u.install_and_relaunch(), "nothing is ready to install");
    assert_eq!(installed_text(&fx.installed), "version 0.4.16");
}

/// A download that doesn't match the signed size and hash is refused; so
/// is a feed signed with another key.
#[test]
fn tampered_downloads_and_foreign_keys_are_refused() {
    let fx = fixture();
    let new = appimage("version 0.5.0");
    let release = release_for("0.5.0", &new, "Manta-0.5.0-x86_64.AppImage", &key(), APP_ID);
    // What the server hands out is something else of the same size.
    let mut evil = appimage("version 6.6.6");
    evil.truncate(new.len());
    fx.server.put("feed/Manta-0.5.0-x86_64.AppImage", evil);
    let feed = publish(&fx.server, vec![release], &key(), APP_ID);
    let u = updater(&fx, &feed);
    assert!(u.check(None));
    assert!(matches!(settle(&u), UpdateStatus::Available(_)));
    assert!(u.download());
    assert!(matches!(settle(&u), UpdateStatus::Failed(_)));
    assert_eq!(installed_text(&fx.installed), "version 0.4.16");

    // A feed someone else signed.
    let other = SigningKey::from_bytes(&[9u8; 32]);
    let release = release_for("0.5.0", &new, "Manta-0.5.0-x86_64.AppImage", &other, APP_ID);
    let feed = publish(&fx.server, vec![release], &other, APP_ID);
    let u = updater(&fx, &feed);
    assert!(u.check(None));
    assert!(matches!(settle(&u), UpdateStatus::Failed(_)));
    assert_eq!(installed_text(&fx.installed), "version 0.4.16");
}

/// The user's feed wins over the built-in one; a build without a key has
/// no feed at all.
#[test]
fn no_configured_feed_means_no_updates() {
    // The settings file's folder is redirected to an empty temp folder.
    let tmp = tempfile::tempdir().unwrap();
    // SAFETY: the only test that reads these; the others build their
    // configuration by hand.
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", tmp.path());
        std::env::remove_var("MANTA_UPDATE_URL");
        std::env::remove_var("MANTA_UPDATE_PUBKEY");
    }
    assert_eq!(linux::user_feed_settings(), None);
    match linux::built_in_feed() {
        // An official build: the Linux feed, never the Mac one.
        Some(f) => {
            assert!(f.feed_url.ends_with("/linux/update.json"), "{f:?}");
            assert_eq!(configured_feed_url(), Some(f.feed_url.clone()));
            let cfg = UpdaterConfig::for_running_app(Channel::Stable, "0.4.16").unwrap();
            assert_eq!((cfg.feed_url, cfg.app_id.as_str()), (f.feed_url, APP_ID));
        }
        None => {
            assert_eq!(configured_feed_url(), None);
            let e = UpdaterConfig::for_running_app(Channel::Stable, "0.4.16").unwrap_err();
            assert!(matches!(e, UpdateError::Disabled(_)), "{e:?}");
        }
    }

    // With the file: on, with that feed, that key and the Linux app id.
    std::fs::create_dir_all(tmp.path().join("Manta")).unwrap();
    std::fs::write(
        tmp.path().join("Manta").join(linux::FEED_FILE),
        format!(
            r#"{{"feed_url": "https://updates.example.org/manta-linux/update.json", "public_key": "{}"}}"#,
            keys::public_key_b64(&key().verifying_key())
        ),
    )
    .unwrap();
    let cfg = UpdaterConfig::for_running_app(Channel::Stable, "0.4.16").unwrap();
    assert_eq!(
        cfg.feed_url,
        "https://updates.example.org/manta-linux/update.json"
    );
    assert_eq!(cfg.app_id, APP_ID);
    assert_eq!(cfg.public_key, key().verifying_key());
    assert_eq!(cfg.current_version.to_string(), "0.4.16");
}
