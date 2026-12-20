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
}
