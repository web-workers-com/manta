//! The helper's loop and the backend that talks to it, over pipes inside
//! the test process: what [`serve`] answers is what the local file system
//! gives. Starting the helper as a program of its own (and each system's
//! channel to it) is tested with the real `manta` in
//! `crates/app/tests/admin_helper.rs`.

use std::io::{Read, Write};

use manta_core::{EntryKind, Vfs, VfsError, VfsPath};

use super::*;

/// A backend whose helper runs [`serve`] on a thread; the temp folder it
/// works in, as a Manta path.
fn session() -> (tempfile::TempDir, VfsPath, AdminFs) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = VfsPath::from_local(&std::fs::canonicalize(dir.path()).expect("canonicalize"));
    let (to_helper_r, to_helper_w) = std::io::pipe().expect("pipe");
    let (from_helper_r, from_helper_w) = std::io::pipe().expect("pipe");
    std::thread::spawn(move || serve(to_helper_r, from_helper_w));
    let fs = AdminFs::over(from_helper_r, to_helper_w).expect("hello");
    (dir, root, fs)
}

fn write(fs: &dyn Vfs, path: &VfsPath, data: &[u8]) {
    let mut w = fs.open_write(path).expect("open_write");
    w.write_all(data).expect("write");
    w.flush().expect("flush");
}

fn read(fs: &dyn Vfs, path: &VfsPath) -> Vec<u8> {
    let mut out = Vec::new();
    fs.open_read(path)
        .expect("open_read")
        .read_to_end(&mut out)
        .expect("read");
    out
}

#[test]
fn it_is_a_backend_of_its_own_without_local_paths() {
    let (_dir, root, fs) = session();
    assert_eq!(fs.protocol(), Protocol::Admin);
    // Nothing in the app may reach these files with the user's rights.
    assert_eq!(fs.local_path(&root), None);
    assert!(!fs.is_read_only());
    // The user's home, not the administrator's.
    assert_eq!(fs.home().unwrap(), LocalFs::new().home().unwrap());
    assert!(fs.is_alive());
}

#[test]
fn folders_and_files_like_the_local_file_system() {
    let (_dir, root, fs) = session();
    let local = LocalFs::new();
    fs.create_dir(&root.join("sub")).unwrap();
    write(&fs, &root.join("sub/a.txt"), b"hello");
    write(&fs, &root.join("ünï cødé.md"), b"");

    // The same entries, whoever lists them.
    let mut mine = fs.list(&root).unwrap();
    let mut theirs = local.list(&root).unwrap();
    mine.sort_by(|a, b| a.name.cmp(&b.name));
    theirs.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(mine, theirs);
    assert_eq!(mine.len(), 2);
    assert_eq!(
        fs.stat(&root.join("sub")).unwrap().kind,
        EntryKind::Directory
    );
    assert_eq!(
        fs.stat(&root.join("sub/a.txt")).unwrap(),
        local.stat(&root.join("sub/a.txt")).unwrap()
    );
    assert_eq!(read(&fs, &root.join("sub/a.txt")), b"hello");

    fs.rename(&root.join("sub/a.txt"), &root.join("b.txt"))
        .unwrap();
    assert_eq!(read(&local, &root.join("b.txt")), b"hello");
    fs.remove_file(&root.join("b.txt")).unwrap();
    fs.remove_dir(&root.join("sub")).unwrap();
    assert_eq!(fs.list(&root).unwrap().len(), 1);
    assert!(fs.space(&root).unwrap().is_some());
}

#[test]
fn errors_keep_their_kind() {
    let (_dir, root, fs) = session();
    let missing = root.join("missing");
    assert!(matches!(fs.list(&missing), Err(VfsError::NotFound(_))));
    assert!(matches!(fs.stat(&missing), Err(VfsError::NotFound(_))));
    assert!(matches!(
        fs.open_read(&missing).map(|_| ()),
        Err(VfsError::NotFound(_))
    ));
    fs.create_dir(&root.join("d")).unwrap();
    assert!(matches!(
        fs.create_dir(&root.join("d")),
        Err(VfsError::AlreadyExists(_))
    ));
    write(&fs, &root.join("d/f"), b"x");
    assert!(matches!(
        fs.remove_dir(&root.join("d")),
        Err(VfsError::DirectoryNotEmpty(_))
    ));
    assert!(matches!(
        fs.remove_dir(&root.join("d/f")),
        Err(VfsError::NotADirectory(_))
    ));
    // The text is the one the local file system gives.
    assert_eq!(
        fs.list(&missing).unwrap_err().to_string(),
        LocalFs::new().list(&missing).unwrap_err().to_string()
    );
    // The session goes on after an error.
    assert!(fs.is_alive());
    assert_eq!(fs.list(&root).unwrap().len(), 1);
}

#[test]
fn large_files_travel_in_parts_and_can_be_continued() {
    let (_dir, root, fs) = session();
    // More than a few parts, and not a multiple of one.
    let data: Vec<u8> = (0..3 * CHUNK + 12_345).map(|i| (i % 251) as u8).collect();
    let path = root.join("big.bin");
    {
        // Small writes, as a copy does them.
        let mut w = fs.open_write(&path).unwrap();
        for piece in data.chunks(7_000) {
            w.write_all(piece).unwrap();
        }
        // Dropped without flush: what was written still arrives.
    }
    assert_eq!(read(&LocalFs::new(), &path), data);
    assert_eq!(read(&fs, &path), data);

    // Read from an offset (a download that is continued) …
    let mut tail = Vec::new();
    fs.open_read_at(&path, 2 * CHUNK as u64 + 5)
        .unwrap()
        .read_to_end(&mut tail)
        .unwrap();
    assert_eq!(tail, &data[2 * CHUNK + 5..]);
    assert!(fs.open_read_at(&path, data.len() as u64 + 1).is_err());
    // … and append (an upload that is continued).
    let mut w = fs.open_append(&path).unwrap();
    w.write_all(b"more").unwrap();
    w.flush().unwrap();
    drop(w);
    assert_eq!(read(&fs, &path).len(), data.len() + 4);
    assert!(fs.supports_resume().read_at && fs.supports_resume().append);
}

#[test]
fn a_large_folder_arrives_in_parts() {
    let (_dir, root, fs) = session();
    let local = LocalFs::new();
    for i in 0..3_000 {
        write(&local, &root.join(&format!("file {i}")), b"");
    }
    let mut parts = 0;
    let mut names = std::collections::HashSet::new();
    fs.list_parts(&root, &mut |part| {
        parts += 1;
        names.extend(part.into_iter().map(|e| e.name));
    })
    .unwrap();
    assert_eq!(names.len(), 3_000);
    assert!(parts >= 1);
}

#[test]
fn two_threads_share_the_channel() {
    let (_dir, root, fs) = session();
    let fs = std::sync::Arc::new(fs);
    let data = vec![7u8; CHUNK + 1];
    write(&*fs, &root.join("a"), &data);
    std::thread::scope(|s| {
        // A copy runs while the folder is listed again and again.
        let copy = s.spawn(|| {
            let mut r = fs.open_read(&root.join("a")).unwrap();
            let mut w = fs.open_write(&root.join("b")).unwrap();
            std::io::copy(&mut r, &mut w).unwrap();
            w.flush().unwrap();
        });
        for _ in 0..50 {
            assert!(!fs.list(&root).unwrap().is_empty());
        }
        copy.join().unwrap();
    });
    assert_eq!(read(&*fs, &root.join("b")), data);
}

#[cfg(unix)]
#[test]
fn permissions_and_times_are_set_by_the_helper() {
    let (_dir, root, fs) = session();
    let path = root.join("f");
    write(&fs, &path, b"x");
    fs.set_permissions(&path, 0o640).unwrap();
    assert_eq!(fs.stat(&path).unwrap().permissions, Some(0o640));
    let at = chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap();
    fs.set_modified(&path, at).unwrap();
    assert_eq!(fs.stat(&path).unwrap().modified, Some(at));
}

#[test]
fn closing_ends_the_session_for_good() {
    let (_dir, root, fs) = session();
    let path = root.join("f");
    write(&fs, &path, b"x");
    let mut open = fs.open_read(&path).unwrap();
    fs.close();
    assert!(!fs.is_alive());
    let err = fs.list(&root).unwrap_err().to_string();
    assert!(is_session_ended(&err), "{err}");
    // A file that was open fails the same way; nothing hangs.
    let err = open.read(&mut [0u8; 8]).unwrap_err().to_string();
    assert!(is_session_ended(&err), "{err}");
    // Not an error a transfer waits on and tries again.
    assert!(!fs.list(&root).unwrap_err().is_transient());
}

#[test]
fn a_helper_that_is_gone_ends_the_session() {
    let (to_helper_r, to_helper_w) = std::io::pipe().unwrap();
    let (from_helper_r, mut from_helper_w) = std::io::pipe().unwrap();
    // A helper that says hello and leaves.
    from_helper_w.write_all(HELLO).unwrap();
    drop(from_helper_w);
    drop(to_helper_r);
    let fs = AdminFs::over(from_helper_r, to_helper_w).unwrap();
    assert!(fs.is_alive());
    let err = fs.list(&VfsPath::root()).unwrap_err().to_string();
    assert!(is_session_ended(&err), "{err}");
    assert!(!fs.is_alive());
}

#[test]
fn hello_is_found_after_a_launchers_own_words() {
    let mut ok = Vec::from(&b"some launcher said this first\n\0not it\n"[..]);
    ok.extend_from_slice(HELLO);
    ok.extend_from_slice(b"rest");
    let mut r = &ok[..];
    expect_hello(&mut r).unwrap();
    assert_eq!(r, b"rest");

    // Another version of the protocol is refused with words for the user.
    let other = b"\0MANTA-ADMIN-HELPER 2\n";
    let err = expect_hello(&mut &other[..]).unwrap_err().to_string();
    assert!(err.contains("another version"), "{err}");
    // No helper at all.
    assert!(expect_hello(&mut &b"Not authorized\n"[..]).is_err());
    assert!(expect_hello(&mut &b""[..]).is_err());
}

#[test]
fn frames_have_limits() {
    let mut buf = Vec::new();
    assert!(write_frame(&mut buf, &Reply::Data, &vec![0u8; MAX_DATA + 1]).is_err());
    // A length that can't be true is refused before anything is read.
    let mut lie = Vec::new();
    lie.extend_from_slice(&u32::MAX.to_le_bytes());
    lie.extend_from_slice(&0u32.to_le_bytes());
    assert!(read_frame::<_, Reply>(&mut &lie[..]).is_err());
    // The end between two frames is not an error; inside one it is.
    assert!(read_frame::<_, Reply>(&mut &b""[..]).unwrap().is_none());
    assert!(read_frame::<_, Reply>(&mut &[1u8, 0, 0][..]).is_err());
}

#[test]
fn only_the_helper_flag_makes_a_helper() {
    let args = |a: &[&str]| a.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
    assert_eq!(run_if_helper(args(&["manta"])), None);
    assert_eq!(run_if_helper(args(&["manta", "/home/me/Downloads"])), None);
    assert_eq!(
        run_if_helper(args(&["manta", "/tmp", "--admin-helper", "stdio"])),
        None
    );
    // The flag without a channel is an error, not a window.
    assert_eq!(run_if_helper(args(&["manta", "--admin-helper"])), Some(2));
    // A channel this system doesn't know.
    assert_eq!(
        run_if_helper(args(&["manta", "--admin-helper", "no such channel"])),
        Some(1)
    );
}

/// "Disconnect" is pressed in the window: it must not wait for a helper
/// that is busy (or hangs on a dead network drive). The request in flight
/// ends with the helper; nothing new starts.
#[test]
fn closing_does_not_wait_for_a_busy_helper() {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    let (to_helper_r, to_helper_w) = std::io::pipe().expect("pipe");
    let (from_helper_r, mut from_helper_w) = std::io::pipe().expect("pipe");
    // A helper that says hello, takes a request and never answers it.
    let (got_request, request_seen) = mpsc::channel::<()>();
    let (let_go, released) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        from_helper_w.write_all(HELLO).unwrap();
        from_helper_w.flush().unwrap();
        let mut r = std::io::BufReader::new(to_helper_r);
        let _ = read_frame::<_, Request>(&mut r);
        got_request.send(()).unwrap();
        let _ = released.recv();
        // Gone without an answer: both ends close here.
    });
    let fs = Arc::new(AdminFs::over(from_helper_r, to_helper_w).expect("hello"));

    let busy = {
        let fs = fs.clone();
        std::thread::spawn(move || fs.list(&VfsPath::new("/")))
    };
    request_seen
        .recv_timeout(Duration::from_secs(30))
        .expect("the helper got the request");

    let start = Instant::now();
    assert!(fs.is_alive());
    fs.close();
    assert!(!fs.is_alive());
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "close waited for the helper"
    );

    let_go.send(()).unwrap();
    let err = busy.join().unwrap().unwrap_err().to_string();
    assert!(is_session_ended(&err), "{err}");
    let err = fs.stat(&VfsPath::new("/")).unwrap_err().to_string();
    assert!(is_session_ended(&err), "{err}");
}

/// A request that was under way when the session was closed still gets
/// its answer; the channel closes right after it.
#[test]
fn a_request_in_flight_is_answered_before_the_channel_closes() {
    use std::sync::mpsc;
    use std::time::Duration;

    let (to_helper_r, to_helper_w) = std::io::pipe().expect("pipe");
    let (from_helper_r, mut from_helper_w) = std::io::pipe().expect("pipe");
    let (got_request, request_seen) = mpsc::channel::<()>();
    let (let_go, released) = mpsc::channel::<()>();
    let (helper_done, helper_gone) = mpsc::channel::<bool>();
    std::thread::spawn(move || {
        from_helper_w.write_all(HELLO).unwrap();
        from_helper_w.flush().unwrap();
        let mut r = std::io::BufReader::new(to_helper_r);
        let _ = read_frame::<_, Request>(&mut r);
        got_request.send(()).unwrap();
        let _ = released.recv();
        write_frame(&mut from_helper_w, &Reply::Done, &[]).unwrap();
        // The next read sees the end of the channel: the helper exits.
        let ended = matches!(read_frame::<_, Request>(&mut r), Ok(None));
        helper_done.send(ended).unwrap();
    });
    let fs = Arc::new(AdminFs::over(from_helper_r, to_helper_w).expect("hello"));
    let busy = {
        let fs = fs.clone();
        std::thread::spawn(move || fs.create_dir(&VfsPath::new("/x")))
    };
    request_seen
        .recv_timeout(Duration::from_secs(30))
        .expect("the helper got the request");
    fs.close();
    let_go.send(()).unwrap();
    assert!(busy.join().unwrap().is_ok(), "the answer still counts");
    assert!(
        helper_gone
            .recv_timeout(Duration::from_secs(30))
            .expect("the helper saw the end"),
        "the channel closed after the turn"
    );
}
