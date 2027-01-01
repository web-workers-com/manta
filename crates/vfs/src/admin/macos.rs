//! Administrator rights on macOS: the system's password dialog starts the
//! helper (`osascript`: `do shell script … with administrator privileges`,
//! as the updater does for an app folder it can't write to). Such a script
//! has no standard input, so the helper connects to a Unix socket in a
//! folder that only this user can enter.

use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use manta_core::{VfsError, VfsResult};

use super::{expect_hello, Channel, Rights, HELPER_FLAG};

/// The user may take a while to type the password; then it is over.
const ASK_TIMEOUT: Duration = Duration::from_secs(300);
/// A started helper connects at once.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

pub(super) fn launch(program: &Path, prompt: &str, rights: Rights) -> VfsResult<Channel> {
    // The socket's folder is this user's alone, so only this user and an
    // administrator get to the socket. It goes when this function ends:
    // the connection made by then stays.
    let dir = tempfile::Builder::new()
        .prefix("manta-admin-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(VfsError::Io)?;
    let socket = dir.path().join("s");
    let listener = UnixListener::bind(&socket).map_err(VfsError::Io)?;
    match rights {
        Rights::Administrator => ask(program, &socket, prompt)?,
        Rights::Same => {
            let mut child = Command::new(program)
                .arg(HELPER_FLAG)
                .arg(&socket)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(VfsError::Io)?;
            let _ = std::thread::Builder::new()
                .name("admin-helper-exit".into())
                .spawn(move || {
                    let _ = child.wait();
                });
        }
    }
    let stream = accept_within(&listener, CONNECT_TIMEOUT)?;
    if rights == Rights::Administrator && peer_uid(&stream) != Some(0) {
        return Err(VfsError::Other(
            "the administrator helper did not start: another program answered".into(),
        ));
    }
    stream
        .set_read_timeout(Some(CONNECT_TIMEOUT))
        .map_err(VfsError::Io)?;
    let mut reader = stream.try_clone().map_err(VfsError::Io)?;
    expect_hello(&mut reader)
        .map_err(|e| VfsError::Other(format!("the administrator helper did not start: {e}")))?;
    stream.set_read_timeout(None).map_err(VfsError::Io)?;
    Ok(Channel {
        reader: Box::new(reader),
        writer: Box::new(stream),
        session: None,
    })
}

/// Single-quotes `s` for `/bin/sh`.
fn shell_quote(s: &OsStr) -> String {
    format!("'{}'", s.to_string_lossy().replace('\'', r"'\''"))
}

fn applescript_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The AppleScript that starts the helper as administrator, in the
/// background: the script ends as soon as the password is accepted.
fn script(program: &Path, socket: &Path, prompt: &str) -> VfsResult<String> {
    for p in [program, socket] {
        let bytes = p.as_os_str().as_bytes();
        if !p.is_absolute()
            || std::str::from_utf8(bytes).is_err()
            || bytes.iter().any(|b| matches!(b, b'\n' | b'\r' | 0))
        {
            return Err(VfsError::Other(format!(
                "refusing unusual path {:?}",
                p.display()
            )));
        }
    }
    let command = format!(
        "{} {HELPER_FLAG} {} >/dev/null 2>&1 &",
        shell_quote(program.as_os_str()),
        shell_quote(socket.as_os_str()),
    );
    let prompt: String = prompt
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    Ok(format!(
        "do shell script \"{}\" with prompt \"{}\" with administrator privileges",
        applescript_escape(&command),
        applescript_escape(&prompt)
    ))
}

/// Show the password dialog and start the helper.
fn ask(program: &Path, socket: &Path, prompt: &str) -> VfsResult<()> {
    let mut child = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script(program, socket, prompt)?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(VfsError::Io)?;
    let deadline = Instant::now() + ASK_TIMEOUT;
    let status = loop {
        if let Some(s) = child.try_wait().map_err(VfsError::Io)? {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(VfsError::Cancelled);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if status.success() {
        return Ok(());
    }
    let mut said = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = io::Read::read_to_string(&mut e, &mut said);
    }
    Err(refusal(&said))
}

/// Why osascript failed: the user pressed Cancel (error -128), or
/// something else it said.
fn refusal(said: &str) -> VfsError {
    let said = said.trim();
    if said.contains("(-128)") {
        VfsError::Cancelled
    } else if said.is_empty() {
        VfsError::Auth("macOS did not grant administrator rights".into())
    } else {
        VfsError::Auth(said.to_string())
    }
}

fn accept_within(listener: &UnixListener, within: Duration) -> VfsResult<UnixStream> {
    listener.set_nonblocking(true).map_err(VfsError::Io)?;
    let deadline = Instant::now() + within;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).map_err(VfsError::Io)?;
                return Ok(stream);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() > deadline {
                    return Err(VfsError::Other(
                        "the administrator helper did not start".into(),
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(VfsError::Io(e)),
        }
    }
}

/// The user the other end of `stream` runs as.
fn peer_uid(stream: &UnixStream) -> Option<u32> {
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: a valid socket and two places for the results.
    let ok = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } == 0;
    ok.then_some(uid)
}

/// The helper's side: connect to the socket and serve on it.
pub(super) fn serve_on(channel: &OsStr) -> io::Result<()> {
    let stream = UnixStream::connect(Path::new(channel))?;
    super::serve(stream.try_clone()?, stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_quotes_paths_and_the_prompt() {
        let s = script(
            Path::new("/Applications/Manta \"2\".app/Contents/MacOS/it's"),
            Path::new("/var/folders/x/T/manta-admin-1/s"),
            "Manta möchte \"Ordner\" öffnen.\n",
        )
        .unwrap();
        assert_eq!(
            s,
            "do shell script \"'/Applications/Manta \\\"2\\\".app/Contents/MacOS/it'\\\\''s' \
             --admin-helper '/var/folders/x/T/manta-admin-1/s' >/dev/null 2>&1 &\" \
             with prompt \"Manta möchte \\\"Ordner\\\" öffnen. \" with administrator privileges"
        );
        assert!(script(Path::new("relative"), Path::new("/s"), "").is_err());
        assert!(script(Path::new("/a\nb"), Path::new("/s"), "").is_err());
    }

    #[test]
    fn cancel_is_told_from_a_refusal() {
        assert!(matches!(
            refusal("0:76: execution error: User canceled. (-128)\n"),
            VfsError::Cancelled
        ));
        assert!(matches!(refusal("something else"), VfsError::Auth(_)));
        assert!(matches!(refusal(""), VfsError::Auth(_)));
    }
}
