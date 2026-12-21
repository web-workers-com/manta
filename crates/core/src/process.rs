//! Starting helper programs (git, docker, curl, PowerShell …) from a
//! program that has a window and no console.

use std::process::Command;

/// Start a program without a console window of its own.
///
/// On Windows a console program started by a windowed program gets a new
/// console window, which flashes up for as long as the helper runs. On
/// macOS and Linux there is no such thing and this does nothing.
pub trait NoWindow {
    fn no_window(&mut self) -> &mut Self;
}

impl NoWindow for Command {
    fn no_window(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            /// `CREATE_NO_WINDOW`.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            self.creation_flags(CREATE_NO_WINDOW);
        }
        self
    }
}

/// Windows: end a process and everything it started, at once.
///
/// Windows has no process groups to signal. This walks the process table
/// itself instead of starting `taskkill /T /F` and waiting for it, which
/// costs a few hundred milliseconds each time and made closing a terminal
/// (and Manta with terminals open) slow.
#[cfg(windows)]
pub fn end_tree(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_TERMINATE,
    };

    if pid <= 4 {
        // 0 and 4 are the system's own.
        return;
    }
    /// When the process was started, with a handle that can end it.
    /// SAFETY (all calls): plain Win32 calls with pointers to locals; the
    /// handle is closed by the caller.
    fn open(pid: u32) -> Option<(windows_sys::Win32::Foundation::HANDLE, u64)> {
        unsafe {
            let h = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            );
            if h.is_null() {
                return None;
            }
            let zero = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let (mut made, mut b, mut c, mut d) = (zero, zero, zero, zero);
            if GetProcessTimes(h, &mut made, &mut b, &mut c, &mut d) == 0 {
                CloseHandle(h);
                return None;
            }
            Some((
                h,
                (u64::from(made.dwHighDateTime) << 32) | u64::from(made.dwLowDateTime),
            ))
        }
    }

    // Every process with its parent, as of now.
    let mut table: Vec<(u32, u32)> = Vec::new();
    // SAFETY: the snapshot handle is checked and closed; `entry` has its
    // size set as the API asks.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap != INVALID_HANDLE_VALUE {
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snap, &mut entry);
            while more != 0 {
                table.push((entry.th32ProcessID, entry.th32ParentProcessID));
                more = Process32NextW(snap, &mut entry);
            }
            CloseHandle(snap);
        }
    }

    // The root first, then what it started, level by level. A parent id
    // is only a number and Windows uses numbers again: a process counts
    // as a child only if it was started after its parent.
    let Some(root) = open(pid) else {
        return;
    };
    let mut found = vec![(pid, root.0, root.1)];
    let mut i = 0;
    while i < found.len() {
        let (parent, _, parent_made) = found[i];
        for &(child, of) in &table {
            if of == parent && child != parent && !found.iter().any(|f| f.0 == child) {
                if let Some((h, made)) = open(child) {
                    if made >= parent_made {
                        found.push((child, h, made));
                    } else {
                        // SAFETY: a handle this function opened.
                        unsafe { CloseHandle(h) };
                    }
                }
            }
        }
        i += 1;
    }
    for (_, h, _) in found {
        // SAFETY: handles this function opened, each closed once.
        unsafe {
            TerminateProcess(h, 1);
            CloseHandle(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The helper still runs and its output is still read.
    #[test]
    fn a_hidden_helper_runs_and_answers() {
        let mut c = if cfg!(windows) {
            let mut c = Command::new("cmd.exe");
            c.args(["/C", "echo hidden"]);
            c
        } else {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", "echo hidden"]);
            c
        };
        let out = c.no_window().output().unwrap();
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "hidden");
    }

    /// A shell and the program it started are both gone right away.
    #[cfg(windows)]
    #[test]
    fn end_tree_ends_the_process_and_what_it_started() {
        let mut shell = Command::new("cmd.exe")
            .args(["/C", "ping -n 60 127.0.0.1 >NUL"])
            .no_window()
            .spawn()
            .unwrap();
        // Give cmd the moment it needs to start ping.
        std::thread::sleep(std::time::Duration::from_millis(500));
        let start = std::time::Instant::now();
        end_tree(shell.id());
        let status = shell.wait().unwrap();
        assert!(!status.success());
        assert!(
            start.elapsed() < std::time::Duration::from_secs(2),
            "took {:?}",
            start.elapsed()
        );
        // Nothing is left that names the shell as its parent.
        let left = Command::new("wmic")
            .args([
                "process",
                "where",
                &format!("ParentProcessId={}", shell.id()),
                "get",
                "ProcessId",
            ])
            .no_window()
            .output();
        if let Ok(out) = left {
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(
                !text
                    .lines()
                    .skip(1)
                    .any(|l| l.trim().parse::<u32>().is_ok()),
                "{text}"
            );
        }
    }
}
