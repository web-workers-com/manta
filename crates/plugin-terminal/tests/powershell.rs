//! Windows: a real Windows PowerShell through the session code. The shell
//! reports its folder and its prompt, follows the pane, runs a command
//! Manta types, and tells when a program is running.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use manta_plugin_terminal::palette::Theme;
use manta_plugin_terminal::session::{self, GridSize, Session, SpawnOptions};
use manta_plugin_terminal::shim::Integration;

const WAIT: Duration = Duration::from_secs(60);

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

fn wait_until(
    s: &mut Session,
    limit: Duration,
    mut cond: impl FnMut(&mut Session) -> bool,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        s.tick(true);
        if cond(s) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn shell_cwd(s: &Session) -> Option<PathBuf> {
    s.follow.shell_cwd.as_ref().map(|d| d.canon.clone())
}

#[test]
fn the_default_shell_is_a_powershell() {
    let shell = session::default_shell();
    assert!(shell.is_file(), "{}", shell.display());
    let name = shell.file_name().unwrap().to_string_lossy().to_lowercase();
    assert!(name == "pwsh.exe" || name == "powershell.exe", "{name}");
}

#[test]
fn powershell_reports_follows_and_runs() {
    let a = tempfile::tempdir().unwrap();
    let b_root = tempfile::tempdir().unwrap();
    let b = b_root.path().join("it's a dir ü $x");
    std::fs::create_dir(&b).unwrap();
    let data = tempfile::tempdir().unwrap();
    let mut s = Session::spawn(SpawnOptions {
        shell: session::default_shell(),
        cwd: a.path().to_path_buf(),
        size: GridSize {
            cols: 120,
            rows: 30,
        },
        cell_px: (8, 16),
        scrollback: 1000,
        shim_root: data.path().to_path_buf(),
        theme: Theme::dark(),
        waker: Arc::new(|| {}),
        spool: None,
        zdotdir: None,
        remote: None,
    })
    .expect("spawn");

    // The first prompt reports the folder and that the shell is ready.
    let a_canon = canon(a.path());
    assert!(
        wait_until(&mut s, WAIT, |s| shell_cwd(s).as_ref() == Some(&a_canon)
            && s.is_idle()),
        "no first prompt with the folder. Screen:\n{}",
        s.lock().screen_text()
    );
    assert_eq!(s.integration(), Some(Integration::Basic));

    // The pane goes elsewhere: the shell follows, half-typed text is gone
    // (PowerShell has no way to park it), nothing of it runs.
    s.write(b"Write-Output half");
    assert!(wait_until(&mut s, WAIT, |s| s
        .lock()
        .screen_text()
        .contains("Write-Output half")));
    s.pane_changed(Some(&b));
    let b_canon = canon(&b);
    assert!(
        wait_until(&mut s, WAIT, |s| shell_cwd(s).as_ref() == Some(&b_canon)
            && s.is_idle()),
        "the shell did not follow. Screen:\n{}",
        s.lock().screen_text()
    );
    assert_eq!(s.tick(true), None, "our own cd does not move the pane");

    // A command Manta types runs in the shell.
    s.push_run("Write-Output ('man' + 'ta-ran')", None);
    assert!(
        wait_until(&mut s, WAIT, |s| s
            .lock()
            .screen_text()
            .lines()
            .any(|l| l.trim() == "manta-ran")),
        "the command did not run. Screen:\n{}",
        s.lock().screen_text()
    );
    assert!(wait_until(&mut s, WAIT, |s| s.is_idle()));

    // A cd the user types moves the pane.
    let line = format!(
        "Set-Location -LiteralPath '{}'\r",
        a.path().display().to_string().replace('\'', "''")
    );
    s.write(line.as_bytes());
    let mut moved = None;
    let start = Instant::now();
    while moved.is_none() && start.elapsed() < WAIT {
        moved = s.tick(true);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        moved.is_some(),
        "the user's cd was not reported. Screen:\n{}",
        s.lock().screen_text()
    );
    assert_eq!(moved.map(|p| canon(&p)), Some(a_canon));

    // While a program runs the shell is not idle.
    assert!(wait_until(&mut s, WAIT, |s| s.is_idle()));
    s.write(b"Start-Sleep -Seconds 3\r");
    assert!(
        wait_until(&mut s, Duration::from_secs(2), |s| !s.is_idle()),
        "a running command was not noticed"
    );
    assert!(wait_until(&mut s, WAIT, |s| s.is_idle()));

    assert_eq!(s.shutdown(Duration::from_secs(5)), 0);
}
