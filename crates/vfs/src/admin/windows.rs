//! Administrator rights on Windows: User Account Control starts the helper
//! (`ShellExecuteExW` with the verb `runas`). A program started that way
//! has no standard input from its starter, so the helper connects to a
//! named pipe that only this user and administrators can open.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use manta_core::{VfsError, VfsResult};
use windows_sys::Win32::Foundation::{
    GetLastError, LocalFree, ERROR_CANCELLED, ERROR_PIPE_CONNECTED, HANDLE, HWND,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessId, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SW_HIDE,
};

use super::{expect_hello, Channel, Rights, HELPER_FLAG};

/// Every pipe of a helper has a name that starts like this.
const PIPE_PREFIX: &str = r"\\.\pipe\manta-admin-";
/// A started helper connects at once.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn failed(what: &str) -> VfsError {
    VfsError::Other(format!("the administrator helper did not start: {what}"))
}

pub(super) fn launch(program: &Path, _prompt: &str, rights: Rights) -> VfsResult<Channel> {
    let name = pipe_name()?;
    let pipe = create_pipe(&name)?;
    let process = start(program, &name, rights)?;
    wait_for_helper(&pipe, &process, &name)?;
    let file = File::from(pipe);
    let mut reader = file.try_clone().map_err(VfsError::Io)?;
    expect_hello(&mut reader).map_err(|e| failed(&e.to_string()))?;
    Ok(Channel {
        reader: Box::new(reader),
        writer: Box::new(file),
        session: None,
    })
}

/// A name nobody can guess, so nobody can be there first.
fn pipe_name() -> VfsResult<String> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|e| VfsError::Other(format!("no random numbers: {e}")))?;
    let hex: String = random.iter().map(|b| format!("{b:02x}")).collect();
    // SAFETY: no arguments, cannot fail.
    let pid = unsafe { GetCurrentProcessId() };
    Ok(format!("{PIPE_PREFIX}{pid}-{hex}"))
}

/// The pipe's end in Manta. Open to the system, to administrators (the
/// helper may run as another user who is one) and to this user; not from
/// other computers; and the only pipe of this name.
fn create_pipe(name: &str) -> VfsResult<OwnedHandle> {
    let sid = manta_core::recycle_bin::user_sid()
        .ok_or_else(|| failed("the signed-in user is not known"))?;
    let sddl = wide(OsStr::new(&format!(
        "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{sid})"
    )));
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: a NUL-terminated string; `descriptor` receives memory that
    // is freed with LocalFree below.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        )
    };
    if ok == 0 {
        return Err(VfsError::Io(io::Error::last_os_error()));
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let name = wide(OsStr::new(name));
    // SAFETY: a NUL-terminated name and attributes that live through the
    // call.
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            64 * 1024,
            64 * 1024,
            0,
            &attributes,
        )
    };
    let error = io::Error::last_os_error();
    // SAFETY: the memory the conversion above allocated.
    unsafe { LocalFree(descriptor) };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return Err(VfsError::Io(error));
    }
    // SAFETY: a handle this function just opened and nobody else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Manta's own window when it is the one in front: the question of User
/// Account Control then opens above it instead of blinking in the taskbar.
fn own_front_window() -> HWND {
    // SAFETY: plain calls; a window handle is only passed on.
    unsafe {
        let window = GetForegroundWindow();
        let mut pid = 0u32;
        if !window.is_null()
            && GetWindowThreadProcessId(window, &mut pid) != 0
            && pid == GetCurrentProcessId()
        {
            window
        } else {
            null_mut()
        }
    }
}

/// Start the helper; with [`Rights::Administrator`] the system asks first.
/// Returns the helper's process.
fn start(program: &Path, pipe: &str, rights: Rights) -> VfsResult<OwnedHandle> {
    let verb = wide(OsStr::new(match rights {
        Rights::Administrator => "runas",
        Rights::Same => "open",
    }));
    let file = wide(program.as_os_str());
    // The pipe's name has no spaces or quotes.
    let parameters = wide(OsStr::new(&format!("{HELPER_FLAG} {pipe}")));
    // SAFETY: all zero is a valid start for this plain structure.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.hwnd = own_front_window();
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_HIDE;
    // The shell may load extensions that need COM on this thread.
    // SAFETY: balanced with CoUninitialize below when it succeeded.
    let com = unsafe {
        CoInitializeEx(
            null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    } >= 0;
    // SAFETY: `info` and the strings it points to live through the call.
    let ok = unsafe { ShellExecuteExW(&mut info) } != 0;
    // SAFETY: read at once, before another call can replace it.
    let code = unsafe { GetLastError() };
    if com {
        // SAFETY: COM was initialized on this thread above.
        unsafe { CoUninitialize() };
    }
    if !ok {
        return Err(if code == ERROR_CANCELLED {
            VfsError::Cancelled
        } else {
            VfsError::Io(io::Error::from_raw_os_error(code as i32))
        });
    }
    if info.hProcess.is_null() {
        return Err(failed("no process"));
    }
    // SAFETY: SEE_MASK_NOCLOSEPROCESS hands this handle over to the caller.
    Ok(unsafe { OwnedHandle::from_raw_handle(info.hProcess) })
}

/// Wait until the started helper has opened the pipe. Fails if it ends
/// first, if it takes too long, or if another process got there.
fn wait_for_helper(pipe: &OwnedHandle, process: &OwnedHandle, name: &str) -> VfsResult<()> {
    let pipe_raw = pipe.as_raw_handle() as usize;
    let process_raw = process.as_raw_handle() as HANDLE;
    let (tx, rx) = mpsc::channel::<Result<(), u32>>();
    std::thread::scope(|scope| {
        // The wait for a client can't be given a time limit: it runs on a
        // thread of its own and is ended, if need be, by connecting.
        scope.spawn(move || {
            // SAFETY: the pipe outlives the scope; no OVERLAPPED is used.
            let connected = unsafe { ConnectNamedPipe(pipe_raw as HANDLE, null_mut()) } != 0;
            // SAFETY: read at once after the failed call.
            let code = unsafe { GetLastError() };
            let _ = tx.send(if connected || code == ERROR_PIPE_CONNECTED {
                Ok(())
            } else {
                Err(code)
            });
        });
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let outcome = loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(result) => {
                    break result
                        .map_err(|code| VfsError::Io(io::Error::from_raw_os_error(code as i32)))
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break Err(failed("no connection")),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            // SAFETY: a process handle this module owns.
            let ended = unsafe { WaitForSingleObject(process_raw, 0) } == WAIT_OBJECT_0;
            if !ended && Instant::now() < deadline {
                continue;
            }
            // It may have connected in this very moment.
            if let Ok(Ok(())) = rx.recv_timeout(Duration::from_millis(200)) {
                break Ok(());
            }
            // End the waiting thread: be the client ourselves.
            let _unblock = File::options().read(true).write(true).open(name);
            let _ = rx.recv_timeout(Duration::from_secs(5));
            break Err(failed(if ended {
                "it ended at once"
            } else {
                "it did not answer"
            }));
        };
        outcome
    })?;
    // The process on the other end is the one that was started.
    let mut client = 0u32;
    // SAFETY: a connected pipe handle, a place for the result and a
    // process handle this module owns.
    let ours = unsafe {
        GetNamedPipeClientProcessId(pipe.as_raw_handle() as HANDLE, &mut client) != 0
            && client == GetProcessId(process_raw)
    };
    if !ours {
        return Err(failed("another program answered"));
    }
    Ok(())
}

/// The helper's side: open the pipe and serve on it. Manta may learn who
/// the helper is, but can't act in its name (`SECURITY_IDENTIFICATION`).
pub(super) fn serve_on(channel: &OsStr) -> io::Result<()> {
    if !channel.to_string_lossy().starts_with(PIPE_PREFIX) {
        return Err(io::Error::other(format!(
            "unknown channel {}",
            channel.to_string_lossy()
        )));
    }
    let pipe = File::options()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(channel)?;
    super::serve(pipe.try_clone()?, pipe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_names_differ_and_are_the_helpers() {
        let (a, b) = (pipe_name().unwrap(), pipe_name().unwrap());
        assert_ne!(a, b);
        assert!(a.starts_with(PIPE_PREFIX), "{a}");
        assert!(!a.contains([' ', '"']), "{a}");
    }

    /// The pipe exists once: a second one of the same name is refused, so
    /// nobody can put a pipe of their own in front of Manta's.
    #[test]
    fn the_pipe_is_the_only_one_of_its_name() {
        let name = pipe_name().unwrap();
        let _first = create_pipe(&name).unwrap();
        assert!(create_pipe(&name).is_err());
    }
}
