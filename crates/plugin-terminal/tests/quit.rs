//! Quitting Manta with several terminals open: the wait is one for all of
//! them, not one per terminal, also when a program ignores the hangup.
//! Real shells in PTYs on macOS and Linux (Windows ends the process tree
//! at once: `manta_core::process::end_tree`).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use manta_plugin_terminal::palette::Theme;
use manta_plugin_terminal::session::{shutdown_all, GridSize, Session, SpawnOptions};

const COUNT: usize = 6;

fn spawn(shell: &str, dir: &Path) -> Session {
    Session::spawn(SpawnOptions {
        shell: PathBuf::from(shell),
        cwd: dir.to_path_buf(),
        size: GridSize { cols: 80, rows: 20 },
        cell_px: (8, 16),
        scrollback: 100,
        shim_root: dir.join("shim"),
        theme: Theme::dark(),
        waker: Arc::new(|| {}),
        spool: None,
        zdotdir: Some(dir.to_path_buf()),
        remote: None,
    })
    .expect("spawn")
}

/// Open the terminals, run `command` in each (it creates `$F` once it is
/// up), quit, and return how long that took.
fn quit_with(shell: &str, command: Option<&str>) -> Duration {
    let tmp = tempfile::tempdir().unwrap();
    let mut all: Vec<Session> = (0..COUNT).map(|_| spawn(shell, tmp.path())).collect();
    let wait = |what: &str, done: &mut dyn FnMut() -> bool| {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(20), "waiting: {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait("prompts", &mut || {
        all.iter_mut().for_each(|s| {
            s.tick(false);
        });
        all.iter().all(|s| s.is_idle())
    });
    if let Some(c) = command {
        for (i, s) in all.iter().enumerate() {
            let up = tmp.path().join(format!("up{i}"));
            s.write(format!("F='{}'; {c}\r", up.display()).as_bytes());
        }
        wait("commands", &mut || {
            (0..COUNT).all(|i| tmp.path().join(format!("up{i}")).exists())
        });
    }
    let start = Instant::now();
    shutdown_all(&mut all, Duration::from_millis(300));
    let took = start.elapsed();
    eprintln!("{shell}, {command:?}: {took:?}");
    assert!(all.iter().all(|s| s.has_exited()), "every shell is gone");
    took
}

fn shells() -> impl Iterator<Item = &'static str> {
    ["/bin/zsh", "/bin/bash"]
        .into_iter()
        .filter(|s| Path::new(s).exists())
}

#[test]
fn quitting_with_idle_and_busy_terminals_is_quick() {
    for shell in shells() {
        for command in [None, Some("touch $F; sleep 30")] {
            let took = quit_with(shell, command);
            assert!(took < Duration::from_millis(1500), "{shell}: {took:?}");
        }
    }
}

/// The program ignores the hangup and keeps the terminal open: the longest
/// way out (wait, kill, detach) is taken once, not once per terminal.
#[test]
fn programs_that_ignore_the_hangup_hold_quitting_up_once() {
    for shell in shells() {
        let took = quit_with(
            shell,
            Some("sh -c 'trap \"\" HUP; touch \"$1\"; sleep 5' x $F"),
        );
        assert!(took < Duration::from_millis(1500), "{shell}: {took:?}");
    }
}
