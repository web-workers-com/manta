//! This computer with administrator rights ([`Protocol::Admin`]).
//!
//! A folder the user may not open (`C:\Windows\Temp`, `/root`, another
//! user's home) is read and written by a second Manta process, the
//! *helper*, which the system starts with administrator rights after asking
//! in its own dialog:
//!
//! | System | Who asks | Channel to the helper |
//! |---|---|---|
//! | Windows | User Account Control (`ShellExecuteExW`, verb `runas`) | a named pipe that only this user and administrators can open |
//! | macOS | the password dialog (`osascript`, "with administrator privileges") | a Unix socket in a folder only this user can enter |
//! | Linux | polkit (`pkexec`) | the helper's standard input and output |
//!
//! The helper is this program, started as `manta --admin-helper <channel>`
//! ([`run_if_helper`]). It runs [`serve`]: a loop that answers the requests
//! of [`AdminFs`] with a [`LocalFs`], one at a time, and ends when the
//! channel closes (Manta quits, or the connection is closed in the
//! sidebar). The window, the plugins and everything else of Manta keep the
//! user's own rights.
//!
//! [`AdminFs`] is a backend like a server: it has no [`Vfs::local_path`],
//! so nothing in the app touches these files with the user's rights behind
//! its back (opening a file works on a copy, deleting is permanent).
//!
//! What goes over the channel is [`Request`] and [`Reply`] as JSON, each
//! with the bytes of a file part after it ([`write_frame`]).

use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use manta_core::{Entry, Protocol, ResumeCaps, Space, Vfs, VfsError, VfsPath, VfsResult};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::LocalFs;

// Starting a program with administrator rights and the channel to it are
// each system's own work: the same functions in every module.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(windows)]
use windows as sys;

/// The argument that makes the program a helper: `manta --admin-helper
/// <channel>`.
pub const HELPER_FLAG: &str = "--admin-helper";

/// The channel name for standard input and output (Linux; tests anywhere).
const STDIO: &str = "stdio";

/// What the helper writes first. The number is the version of the
/// protocol: after an update that replaced the program while Manta runs,
/// an old window and a new helper must not talk past each other.
const HELLO: &[u8] = b"\0MANTA-ADMIN-HELPER 1\n";

/// The error of every call once the helper is gone
/// ([`is_session_ended`]).
pub const SESSION_ENDED: &str = "the administrator session has ended";

/// File contents travel in parts of at most this size.
const CHUNK: usize = 256 * 1024;
/// Limits of one frame: a listing part or an error text, and file bytes.
const MAX_HEAD: usize = 64 * 1024 * 1024;
const MAX_DATA: usize = 4 * 1024 * 1024;
/// At most this many files are open in the helper at once.
const MAX_OPEN: usize = 1024;

/// How the helper is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rights {
    /// With administrator rights: the system asks the user first.
    Administrator,
    /// With the rights of this process and without a question: the same
    /// channel, for tests.
    Same,
}

/// `err` (an error's text) says that the helper is gone.
pub fn is_session_ended(err: &str) -> bool {
    err.contains(SESSION_ENDED)
}

fn session_ended() -> VfsError {
    VfsError::Other(SESSION_ENDED.into())
}

// ------------------------------------------------------------------ wire

#[derive(Debug, Serialize, Deserialize)]
enum Request {
    /// Answered with any number of [`Reply::Entries`], then [`Reply::Done`].
    List(VfsPath),
    Stat(VfsPath),
    CreateDir(VfsPath),
    RemoveFile(VfsPath),
    RemoveDir(VfsPath),
    Rename(VfsPath, VfsPath),
    SetPermissions(VfsPath, u32),
    SetModified(VfsPath, DateTime<Utc>),
    Space(VfsPath),
    /// Open for reading from a byte offset: [`Reply::Handle`].
    OpenRead(VfsPath, u64),
    /// Create or truncate: [`Reply::Handle`].
    OpenWrite(VfsPath),
    /// Open for appending, created if missing: [`Reply::Handle`].
    OpenAppend(VfsPath),
    /// Up to this many bytes of an open file: [`Reply::Data`].
    Read(u64, u32),
    /// The frame's bytes go to an open file.
    Write(u64),
    Flush(u64),
    Close(u64),
}

#[derive(Debug, Serialize, Deserialize)]
enum Reply {
    Done,
    Entries(Vec<Entry>),
    Entry(Box<Entry>),
    /// Available bytes and the capacity, when the disk tells.
    Space(Option<(u64, Option<u64>)>),
    Handle(u64),
    /// The frame's bytes; none at the end of the file.
    Data,
    Failed(Failure),
}

/// A [`VfsError`] on its way from the helper.
#[derive(Debug, Serialize, Deserialize)]
struct Failure {
    kind: FailureKind,
    text: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
enum FailureKind {
    NotFound,
    AlreadyExists,
    PermissionDenied,
    NotADirectory,
    DirectoryNotEmpty,
    Unsupported,
    /// An `io::Error` with the system's error number: the helper runs on
    /// the same system, so the number means the same on both sides.
    Os(i32),
    Other,
}

impl Failure {
    fn of(err: VfsError) -> Failure {
        let (kind, text) = match err {
            VfsError::NotFound(t) => (FailureKind::NotFound, t),
            VfsError::AlreadyExists(t) => (FailureKind::AlreadyExists, t),
            VfsError::PermissionDenied(t) => (FailureKind::PermissionDenied, t),
            VfsError::NotADirectory(t) => (FailureKind::NotADirectory, t),
            VfsError::DirectoryNotEmpty(t) => (FailureKind::DirectoryNotEmpty, t),
            VfsError::Unsupported(t) => (FailureKind::Unsupported, t),
            VfsError::Io(e) => return Failure::of_io(&e),
            VfsError::Other(t) => (FailureKind::Other, t),
            other => (FailureKind::Other, other.to_string()),
        };
        Failure { kind, text }
    }

    fn of_io(err: &io::Error) -> Failure {
        match err.raw_os_error() {
            Some(code) => Failure {
                kind: FailureKind::Os(code),
                text: String::new(),
            },
            None => Failure {
                kind: FailureKind::Other,
                text: err.to_string(),
            },
        }
    }

    fn into_vfs(self) -> VfsError {
        match self.kind {
            FailureKind::NotFound => VfsError::NotFound(self.text),
            FailureKind::AlreadyExists => VfsError::AlreadyExists(self.text),
            FailureKind::PermissionDenied => VfsError::PermissionDenied(self.text),
            FailureKind::NotADirectory => VfsError::NotADirectory(self.text),
            FailureKind::DirectoryNotEmpty => VfsError::DirectoryNotEmpty(self.text),
            FailureKind::Unsupported => VfsError::Unsupported(self.text),
            FailureKind::Os(code) => VfsError::Io(io::Error::from_raw_os_error(code)),
            FailureKind::Other => VfsError::Other(self.text),
        }
    }
}

/// A [`VfsError`] as the `io::Error` a reader or writer returns.
fn vfs_to_io(err: VfsError) -> io::Error {
    match err {
        VfsError::Io(e) => e,
        other => io::Error::other(other),
    }
}

/// One frame: the lengths of `head` (as JSON) and `data` as two
/// little-endian `u32`, then both. Written in one piece.
fn write_frame<W: Write, T: Serialize>(w: &mut W, head: &T, data: &[u8]) -> io::Result<()> {
    let head = serde_json::to_vec(head).map_err(io::Error::other)?;
    if head.len() > MAX_HEAD || data.len() > MAX_DATA {
        return Err(io::Error::other("administrator helper: frame too large"));
    }
    let mut frame = Vec::with_capacity(8 + head.len() + data.len());
    frame.extend_from_slice(&(head.len() as u32).to_le_bytes());
    frame.extend_from_slice(&(data.len() as u32).to_le_bytes());
    frame.extend_from_slice(&head);
    frame.extend_from_slice(data);
    w.write_all(&frame)?;
    w.flush()
}

/// The next frame; `None` when the channel was closed between two frames.
fn read_frame<R: Read, T: DeserializeOwned>(r: &mut R) -> io::Result<Option<(T, Vec<u8>)>> {
    let mut lengths = [0u8; 8];
    let mut got = 0;
    while got < lengths.len() {
        match r.read(&mut lengths[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let head_len = u32::from_le_bytes([lengths[0], lengths[1], lengths[2], lengths[3]]) as usize;
    let data_len = u32::from_le_bytes([lengths[4], lengths[5], lengths[6], lengths[7]]) as usize;
    if head_len > MAX_HEAD || data_len > MAX_DATA {
        return Err(io::Error::other("administrator helper: frame too large"));
    }
    let mut head = vec![0u8; head_len];
    r.read_exact(&mut head)?;
    let mut data = vec![0u8; data_len];
    r.read_exact(&mut data)?;
    let head = serde_json::from_slice(&head).map_err(io::Error::other)?;
    Ok(Some((head, data)))
}

/// Read up to and including the helper's [`HELLO`]. Whatever a launcher
/// printed before it is skipped; a helper with another version of the
/// protocol is refused.
fn expect_hello<R: Read>(r: &mut R) -> io::Result<()> {
    // Everything but the version number, which follows the space.
    let stem = HELLO
        .iter()
        .rposition(|&b| b == b' ')
        .map_or(HELLO.len(), |i| i + 1);
    let mut matched = 0;
    let mut byte = [0u8; 1];
    // A launcher has no reason to print more than a line or two.
    for _ in 0..64 * 1024 {
        match r.read(&mut byte) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
        if byte[0] == HELLO[matched] {
            matched += 1;
            if matched == HELLO.len() {
                return Ok(());
            }
        } else if matched >= stem {
            return Err(io::Error::other(
                "the administrator helper is from another version of Manta: restart Manta",
            ));
        } else {
            matched = usize::from(byte[0] == HELLO[0]);
        }
    }
    Err(io::Error::other(
        "the administrator helper did not answer as expected",
    ))
}

// ---------------------------------------------------------------- helper

/// If `args` (the program's arguments, its own name first) ask for the
/// helper, be it and return the exit code. Call this before anything else
/// in `main`: the helper must not write logs or settings as administrator.
pub fn run_if_helper(args: impl IntoIterator<Item = std::ffi::OsString>) -> Option<i32> {
    let mut args = args.into_iter().skip(1);
    if args.next()? != HELPER_FLAG {
        return None;
    }
    let Some(channel) = args.next() else {
        eprintln!("manta {HELPER_FLAG}: no channel given");
        return Some(2);
    };
    let result = if channel == STDIO {
        serve(io::stdin().lock(), io::stdout().lock())
    } else {
        sys::serve_on(&channel)
    };
    Some(match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("manta {HELPER_FLAG}: {e}");
            1
        }
    })
}

/// A file the helper has open.
enum Open {
    Read(Box<dyn Read + Send>),
    Write(Box<dyn Write + Send>),
}

/// The helper's loop: greet, then answer every request on `r` with the
/// local file system until the channel closes.
pub fn serve<R: Read, W: Write>(r: R, mut w: W) -> io::Result<()> {
    w.write_all(HELLO)?;
    w.flush()?;
    let mut r = BufReader::new(r);
    let fs = LocalFs::new();
    let mut open: std::collections::HashMap<u64, Open> = Default::default();
    let mut next_handle = 1u64;
    while let Some((request, data)) = read_frame::<_, Request>(&mut r)? {
        let mut keep = |o: Open, open: &mut std::collections::HashMap<u64, Open>| {
            if open.len() >= MAX_OPEN {
                return Err(VfsError::Other("too many open files".into()));
            }
            let handle = next_handle;
            next_handle += 1;
            open.insert(handle, o);
            Ok(Reply::Handle(handle))
        };
        let unknown = || VfsError::Other("administrator helper: unknown file handle".into());
        let mut out = Vec::new();
        let reply: VfsResult<Reply> = match request {
            Request::List(dir) => {
                // The parts go out as they are read; a broken channel
                // stops the listing's replies, the loop then ends on it.
                let mut sent = Ok(());
                let listed = fs.list_parts(&dir, &mut |part| {
                    if sent.is_ok() {
                        sent = write_frame(&mut w, &Reply::Entries(part), &[]);
                    }
                });
                sent?;
                listed.map(|()| Reply::Done)
            }
            Request::Stat(p) => fs.stat(&p).map(|e| Reply::Entry(Box::new(e))),
            Request::CreateDir(p) => fs.create_dir(&p).map(|()| Reply::Done),
            Request::RemoveFile(p) => fs.remove_file(&p).map(|()| Reply::Done),
            Request::RemoveDir(p) => fs.remove_dir(&p).map(|()| Reply::Done),
            Request::Rename(from, to) => fs.rename(&from, &to).map(|()| Reply::Done),
            Request::SetPermissions(p, mode) => fs.set_permissions(&p, mode).map(|()| Reply::Done),
            Request::SetModified(p, at) => fs.set_modified(&p, at).map(|()| Reply::Done),
            Request::Space(p) => fs
                .space(&p)
                .map(|s| Reply::Space(s.map(|s| (s.available, s.total)))),
            Request::OpenRead(p, offset) => fs
                .open_read_at(&p, offset)
                .and_then(|f| keep(Open::Read(f), &mut open)),
            Request::OpenWrite(p) => fs
                .open_write(&p)
                .and_then(|f| keep(Open::Write(f), &mut open)),
            Request::OpenAppend(p) => fs
                .open_append(&p)
                .and_then(|f| keep(Open::Write(f), &mut open)),
            Request::Read(handle, max) => match open.get_mut(&handle) {
                Some(Open::Read(f)) => {
                    out.resize((max as usize).min(CHUNK), 0);
                    read_full(f, &mut out).map(|n| {
                        out.truncate(n);
                        Reply::Data
                    })
                }
                _ => Err(unknown()),
            },
            Request::Write(handle) => match open.get_mut(&handle) {
                Some(Open::Write(f)) => f
                    .write_all(&data)
                    .map(|()| Reply::Done)
                    .map_err(VfsError::Io),
                _ => Err(unknown()),
            },
            Request::Flush(handle) => match open.get_mut(&handle) {
                Some(Open::Write(f)) => f.flush().map(|()| Reply::Done).map_err(VfsError::Io),
                _ => Err(unknown()),
            },
            Request::Close(handle) => {
                open.remove(&handle);
                Ok(Reply::Done)
            }
        };
        match reply {
            Ok(reply) => write_frame(&mut w, &reply, &out)?,
            Err(e) => write_frame(&mut w, &Reply::Failed(Failure::of(e)), &[])?,
        }
    }
    Ok(())
}

/// Fill `buf` unless the file ends first; how many bytes were read.
fn read_full(f: &mut dyn Read, buf: &mut [u8]) -> VfsResult<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(VfsError::Io(e)),
        }
    }
    Ok(n)
}

// ---------------------------------------------------------------- client

/// Both directions of the channel to a helper that has said [`HELLO`].
pub(crate) struct Channel {
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    /// What belongs to the session and goes after the channel is closed
    /// (the started process, to be waited for).
    pub session: Option<Box<dyn Send>>,
}

struct Wire {
    reader: BufReader<Box<dyn Read + Send>>,
    writer: Box<dyn Write + Send>,
    // Declared last: dropped after both directions are closed.
    _session: Option<Box<dyn Send>>,
}

/// The channel, shared by the backend and the files it has open.
struct Link {
    /// `None` once the helper is gone or the session was closed. One
    /// request at a time: a request and its reply are one turn.
    wire: Mutex<Option<Wire>>,
    /// The session is over. Set before the channel closes, and readable
    /// without waiting for a turn in flight (the window asks every frame).
    ended: AtomicBool,
}

impl Link {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Wire>> {
        self.wire.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// End the session without waiting: no new turn starts, and the
    /// channel closes now, or as soon as the turn in flight is over.
    fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
        match self.wire.try_lock() {
            Ok(mut wire) => *wire = None,
            Err(std::sync::TryLockError::Poisoned(e)) => *e.into_inner() = None,
            // A turn is in flight: it closes the channel when it is over.
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
    }

    /// Send `request` (with `data`) and return the reply with its bytes.
    /// Listing parts on the way go to `part`.
    fn call_parts(
        &self,
        request: &Request,
        data: &[u8],
        part: &mut dyn FnMut(Vec<Entry>),
    ) -> VfsResult<(Reply, Vec<u8>)> {
        let mut guard = self.lock();
        if self.ended.load(Ordering::SeqCst) {
            *guard = None;
        }
        let Some(wire) = guard.as_mut() else {
            return Err(session_ended());
        };
        let turn = (|| -> io::Result<(Reply, Vec<u8>)> {
            write_frame(&mut wire.writer, request, data)?;
            loop {
                match read_frame::<_, Reply>(&mut wire.reader)? {
                    None => return Err(io::ErrorKind::UnexpectedEof.into()),
                    Some((Reply::Entries(entries), _)) => part(entries),
                    Some(reply) => return Ok(reply),
                }
            }
        })();
        if self.ended.load(Ordering::SeqCst) {
            // Closed while this turn was in flight: its answer still
            // counts, the channel goes now.
            *guard = None;
        }
        match turn {
            Ok((Reply::Failed(failure), _)) => Err(failure.into_vfs()),
            Ok(reply) => Ok(reply),
            Err(e) => {
                // The helper is gone (or out of step): the session is over.
                log::warn!("administrator helper: {e}");
                self.ended.store(true, Ordering::SeqCst);
                *guard = None;
                Err(session_ended())
            }
        }
    }

    fn call(&self, request: &Request, data: &[u8]) -> VfsResult<(Reply, Vec<u8>)> {
        self.call_parts(request, data, &mut |_| {})
    }

    /// A request answered with [`Reply::Done`].
    fn done(&self, request: &Request) -> VfsResult<()> {
        match self.call(request, &[])? {
            (Reply::Done, _) => Ok(()),
            other => Err(unexpected(&other.0)),
        }
    }

    fn handle(&self, request: &Request) -> VfsResult<u64> {
        match self.call(request, &[])? {
            (Reply::Handle(h), _) => Ok(h),
            other => Err(unexpected(&other.0)),
        }
    }
}

fn unexpected(reply: &Reply) -> VfsError {
    VfsError::Other(format!("administrator helper: unexpected reply {reply:?}"))
}

/// This computer with administrator rights. See the module.
pub struct AdminFs {
    link: Arc<Link>,
}

impl AdminFs {
    /// Start the helper with administrator rights. Blocks while the system
    /// asks the user; [`VfsError::Cancelled`] if the user says no.
    /// `prompt` is the sentence the macOS password dialog shows (the other
    /// systems have their own text).
    pub fn connect(prompt: &str) -> VfsResult<AdminFs> {
        Self::connect_with(&helper_program()?, prompt, Rights::Administrator)
    }

    /// [`AdminFs::connect`] with another program as the helper, or
    /// without administrator rights ([`Rights::Same`], for tests).
    pub fn connect_with(program: &Path, prompt: &str, rights: Rights) -> VfsResult<AdminFs> {
        Ok(Self::on(sys::launch(program, prompt, rights)?))
    }

    /// Over a channel whose other end runs [`serve`] (tests).
    pub fn over(
        mut reader: impl Read + Send + 'static,
        writer: impl Write + Send + 'static,
    ) -> VfsResult<AdminFs> {
        expect_hello(&mut reader).map_err(VfsError::Io)?;
        Ok(Self::on(Channel {
            reader: Box::new(reader),
            writer: Box::new(writer),
            session: None,
        }))
    }

    fn on(channel: Channel) -> AdminFs {
        AdminFs {
            link: Arc::new(Link {
                wire: Mutex::new(Some(Wire {
                    reader: BufReader::new(channel.reader),
                    writer: channel.writer,
                    _session: channel.session,
                })),
                ended: AtomicBool::new(false),
            }),
        }
    }

    /// The helper still answers (as far as known without asking it).
    /// Never waits, whatever the channel is busy with.
    pub fn is_alive(&self) -> bool {
        !self.link.ended.load(Ordering::SeqCst)
    }

    /// End the session: the channel closes and the helper exits, even
    /// while transfers still hold this backend (they fail with
    /// [`SESSION_ENDED`]). Doesn't wait: a request in flight is answered
    /// first, and the channel closes right after it.
    pub fn close(&self) {
        self.link.end();
    }
}

/// The program to start as the helper: this one. From an AppImage it is
/// the AppImage file, because nobody else, not even an administrator, can
/// read the folder its contents are mounted in.
fn helper_program() -> VfsResult<PathBuf> {
    if cfg!(target_os = "linux") {
        if let Some(image) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
            if image.is_absolute() && image.is_file() {
                return Ok(image);
            }
        }
    }
    std::env::current_exe().map_err(VfsError::Io)
}

impl Vfs for AdminFs {
    fn label(&self) -> String {
        "Administrator".into()
    }

    fn protocol(&self) -> Protocol {
        Protocol::Admin
    }

    /// The user's home folder, not the administrator's.
    fn home(&self) -> VfsResult<VfsPath> {
        LocalFs::new().home()
    }

    fn list(&self, dir: &VfsPath) -> VfsResult<Vec<Entry>> {
        let mut out = Vec::new();
        self.list_parts(dir, &mut |part| out.extend(part))?;
        Ok(out)
    }

    fn list_parts(&self, dir: &VfsPath, part: &mut dyn FnMut(Vec<Entry>)) -> VfsResult<()> {
        match self
            .link
            .call_parts(&Request::List(dir.clone()), &[], part)?
        {
            (Reply::Done, _) => Ok(()),
            other => Err(unexpected(&other.0)),
        }
    }

    fn stat(&self, path: &VfsPath) -> VfsResult<Entry> {
        match self.link.call(&Request::Stat(path.clone()), &[])? {
            (Reply::Entry(e), _) => Ok(*e),
            other => Err(unexpected(&other.0)),
        }
    }

    fn create_dir(&self, path: &VfsPath) -> VfsResult<()> {
        self.link.done(&Request::CreateDir(path.clone()))
    }

    fn remove_file(&self, path: &VfsPath) -> VfsResult<()> {
        self.link.done(&Request::RemoveFile(path.clone()))
    }

    fn remove_dir(&self, path: &VfsPath) -> VfsResult<()> {
        self.link.done(&Request::RemoveDir(path.clone()))
    }

    fn rename(&self, from: &VfsPath, to: &VfsPath) -> VfsResult<()> {
        self.link.done(&Request::Rename(from.clone(), to.clone()))
    }

    fn open_read(&self, path: &VfsPath) -> VfsResult<Box<dyn Read + Send>> {
        self.open_read_at(path, 0)
    }

    fn open_read_at(&self, path: &VfsPath, offset: u64) -> VfsResult<Box<dyn Read + Send>> {
        let handle = self.link.handle(&Request::OpenRead(path.clone(), offset))?;
        Ok(Box::new(RemoteReader {
            link: self.link.clone(),
            handle,
            buf: Vec::new(),
            pos: 0,
            ended: false,
        }))
    }

    fn open_write(&self, path: &VfsPath) -> VfsResult<Box<dyn Write + Send>> {
        let handle = self.link.handle(&Request::OpenWrite(path.clone()))?;
        Ok(Box::new(RemoteWriter::new(self.link.clone(), handle)))
    }

    fn open_append(&self, path: &VfsPath) -> VfsResult<Box<dyn Write + Send>> {
        let handle = self.link.handle(&Request::OpenAppend(path.clone()))?;
        Ok(Box::new(RemoteWriter::new(self.link.clone(), handle)))
    }

    fn supports_resume(&self) -> ResumeCaps {
        ResumeCaps {
            read_at: true,
            append: true,
            upload_session: false,
        }
    }

    fn set_permissions(&self, path: &VfsPath, mode: u32) -> VfsResult<()> {
        self.link.done(&Request::SetPermissions(path.clone(), mode))
    }

    fn set_modified(&self, path: &VfsPath, mtime: DateTime<Utc>) -> VfsResult<()> {
        self.link.done(&Request::SetModified(path.clone(), mtime))
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn space(&self, path: &VfsPath) -> VfsResult<Option<Space>> {
        match self.link.call(&Request::Space(path.clone()), &[])? {
            (Reply::Space(s), _) => Ok(s.map(|(available, total)| Space { available, total })),
            other => Err(unexpected(&other.0)),
        }
    }
}

/// A file open for reading in the helper; closed there when dropped.
struct RemoteReader {
    link: Arc<Link>,
    handle: u64,
    buf: Vec<u8>,
    pos: usize,
    ended: bool,
}

impl Read for RemoteReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if self.pos == self.buf.len() {
            if self.ended {
                return Ok(0);
            }
            let want = out.len().clamp(64 * 1024, CHUNK) as u32;
            match self.link.call(&Request::Read(self.handle, want), &[]) {
                Ok((Reply::Data, data)) => {
                    self.ended = data.is_empty();
                    self.buf = data;
                    self.pos = 0;
                }
                Ok((other, _)) => return Err(vfs_to_io(unexpected(&other))),
                Err(e) => return Err(vfs_to_io(e)),
            }
        }
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Drop for RemoteReader {
    fn drop(&mut self) {
        let _ = self.link.done(&Request::Close(self.handle));
    }
}

/// A file open for writing in the helper. Bytes are collected into parts
/// of [`CHUNK`]; `flush` sends what is left and reports errors, dropping
/// sends it too and closes the file.
struct RemoteWriter {
    link: Arc<Link>,
    handle: u64,
    buf: Vec<u8>,
}

impl RemoteWriter {
    fn new(link: Arc<Link>, handle: u64) -> RemoteWriter {
        RemoteWriter {
            link,
            handle,
            buf: Vec::new(),
        }
    }

    fn send(&mut self) -> io::Result<()> {
        let buf = std::mem::take(&mut self.buf);
        for part in buf.chunks(CHUNK) {
            match self.link.call(&Request::Write(self.handle), part) {
                Ok((Reply::Done, _)) => {}
                Ok((other, _)) => return Err(vfs_to_io(unexpected(&other))),
                Err(e) => return Err(vfs_to_io(e)),
            }
        }
        Ok(())
    }
}

impl Write for RemoteWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(data);
        if self.buf.len() >= CHUNK {
            self.send()?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.send()?;
        self.link
            .done(&Request::Flush(self.handle))
            .map_err(vfs_to_io)
    }
}

impl Drop for RemoteWriter {
    fn drop(&mut self) {
        let _ = self.send();
        let _ = self.link.done(&Request::Close(self.handle));
    }
}

#[cfg(test)]
mod tests;
