//! "Open as Administrator" with the real program: `manta --admin-helper`
//! started as a process of its own and reached over this system's channel
//! (standard input and output on Linux, a Unix socket on macOS, a named
//! pipe on Windows).
//!
//! The helper is started with the rights of the test (`Rights::Same`), so
//! nothing asks for a password. What only the system's question adds (the
//! rights themselves) can't be tested without a person.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use manta_core::{EntryKind, Protocol, Vfs, VfsPath};
use manta_vfs::admin::{is_session_ended, Rights, HELPER_FLAG};
use manta_vfs::AdminFs;

fn manta() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_manta"))
}

fn session() -> AdminFs {
    AdminFs::connect_with(manta(), "", Rights::Same).expect("start the helper")
}

fn folder() -> (tempfile::TempDir, VfsPath) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = VfsPath::from_local(&std::fs::canonicalize(dir.path()).expect("canonicalize"));
    (dir, root)
}

fn names(fs: &dyn Vfs, dir: &VfsPath) -> Vec<String> {
    let mut names: Vec<String> = fs
        .list(dir)
        .expect("list")
        .into_iter()
        .map(|e| e.name)
        .collect();
    names.sort();
    names
}

#[test]
fn the_helper_reads_and_writes_what_it_is_asked_to() {
    let (dir, root) = folder();
    std::fs::write(dir.path().join("hosts"), b"127.0.0.1 localhost\n").unwrap();
    std::fs::create_dir(dir.path().join("drivers")).unwrap();

    let fs = session();
    assert_eq!(fs.protocol(), Protocol::Admin);
    assert_eq!(names(&fs, &root), ["drivers", "hosts"]);
    assert_eq!(
        fs.stat(&root.join("drivers")).unwrap().kind,
        EntryKind::Directory
    );

    // Read.
    let mut text = String::new();
    fs.open_read(&root.join("hosts"))
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "127.0.0.1 localhost\n");

    // Write: more than one part of the channel, and every byte arrives.
    let big: Vec<u8> = (0..900_000u32).map(|i| (i % 251) as u8).collect();
    let mut w = fs.open_write(&root.join("drivers/big.bin")).unwrap();
    w.write_all(&big).unwrap();
    w.flush().unwrap();
    drop(w);
    assert_eq!(
        std::fs::read(dir.path().join("drivers/big.bin")).unwrap(),
        big
    );

    // Rename, new folder, delete.
    fs.rename(&root.join("hosts"), &root.join("hosts.bak"))
        .unwrap();
    fs.create_dir(&root.join("new")).unwrap();
    fs.remove_file(&root.join("drivers/big.bin")).unwrap();
    fs.remove_dir(&root.join("drivers")).unwrap();
    assert_eq!(names(&fs, &root), ["hosts.bak", "new"]);
    assert!(dir.path().join("hosts.bak").is_file());
    assert!(!dir.path().join("drivers").exists());
}

#[test]
fn closing_the_session_ends_the_helper() {
    let (_dir, root) = folder();
    let fs = session();
    assert!(fs.is_alive());
    assert!(fs.list(&root).is_ok());

    fs.close();
    assert!(!fs.is_alive());
    let err = fs.list(&root).unwrap_err().to_string();
    assert!(is_session_ended(&err), "{err}");
}

#[test]
fn two_sessions_do_not_get_in_each_others_way() {
    let (dir, root) = folder();
    let (a, b) = (session(), session());
    let mut w = a.open_write(&root.join("a.txt")).unwrap();
    w.write_all(b"from a").unwrap();
    w.flush().unwrap();
    drop(w);
    assert_eq!(names(&b, &root), ["a.txt"]);
    a.close();
    // The other one goes on.
    assert_eq!(names(&b, &root), ["a.txt"]);
    assert_eq!(std::fs::read(dir.path().join("a.txt")).unwrap(), b"from a");
}

/// Started by hand, the helper does nothing: no window, no files, and it
/// says so with its exit code.
#[test]
fn the_helper_without_a_channel_does_nothing() {
    let run = |args: &[&str]| {
        Command::new(manta())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("run manta")
    };
    let none = run(&[HELPER_FLAG]);
    assert_eq!(none.status.code(), Some(2), "{none:?}");
    // A channel nobody listens on.
    #[cfg(windows)]
    let nobody = r"\\.\pipe\manta-admin-0-00000000000000000000000000000000";
    #[cfg(not(windows))]
    let nobody = "/nonexistent/manta-admin.sock";
    let gone = run(&[HELPER_FLAG, nobody]);
    assert_eq!(gone.status.code(), Some(1), "{gone:?}");
}
