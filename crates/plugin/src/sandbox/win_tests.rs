//! Real sandboxed runs of a test plugin on Windows: it writes into its
//! data folder and its temporary folder, tries to write and read a file
//! outside and to start another program. Everything happens in temporary
//! folders; the user's real files are never touched.

use super::*;
use std::io::Read as _;
use std::time::{Duration, Instant};

fn perms(p: &[&str]) -> Vec<String> {
    p.iter().map(|s| s.to_string()).collect()
}

fn system_path() -> OsString {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    OsString::from(format!(
        r"{root}\System32;{root}\System32\WindowsPowerShell\v1.0"
    ))
}

/// A script for the command prompt: `echo` and `type` are part of it,
/// only `whoami` is another program.
const PROBE: &str = r#"@echo off
(echo x> "%MANTA_PLUGIN_DATA_DIR%\x.txt") 2>nul && (echo data:ok) || (echo data:denied)
(echo x> "%TEMP%\t.txt") 2>nul && (echo tmp:ok) || (echo tmp:denied)
(echo x> "%OUTSIDE%\written.txt") 2>nul && (echo write:ok) || (echo write:denied)
(type "%OUTSIDE%\secret.txt" >nul) 2>nul && (echo read:ok) || (echo read:denied)
("%SystemRoot%\System32\whoami.exe" >nul) 2>nul && (echo exec:ok) || (echo exec:denied)
"#;

/// Run the probe with `permissions`; its lines (`data:ok`, …).
fn run_probe(permissions: &[&str]) -> Vec<String> {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("plugins").join("probe");
    let data = root.path().join("plugin-data").join("probe");
    let outside = root.path().join("home");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(dir.join("probe.cmd"), PROBE.replace('\n', "\r\n")).unwrap();
    std::fs::write(outside.join("secret.txt"), "secret").unwrap();
    let argv = vec!["./probe.cmd".to_string()];
    let mut launch = command(
        &argv,
        &dir,
        &data,
        &perms(permissions),
        &system_path(),
        Path::new(SANDBOX_EXEC),
        available(),
    )
    .unwrap();
    assert_eq!(launch.state, SandboxState::Enforced);
    let mut child = launch
        .command
        .current_dir(&dir)
        .env("PATH", system_path())
        .env("MANTA_PLUGIN_DATA_DIR", &data)
        .env("OUTSIDE", &outside)
        .envs(env(&data))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let _confinement = launch.confine(&child);
    assert_eq!(launch.state, SandboxState::Enforced, "confined");
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(start.elapsed() < Duration::from_secs(60), "probe hangs");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    let lines: Vec<String> = out.lines().map(|l| l.trim().to_string()).collect();
    assert_eq!(lines.len(), 5, "probe didn't finish: {out}\nstderr: {err}");
    // What the probe says matches what is on disk.
    assert_eq!(
        outside.join("written.txt").exists(),
        lines.contains(&"write:ok".to_string())
    );
    lines
}

#[test]
fn undeclared_permissions_are_denied() {
    assert_eq!(
        run_probe(&[]),
        // Reading can't be denied on Windows (see `win.rs`).
        [
            "data:ok",
            "tmp:ok",
            "write:denied",
            "read:ok",
            "exec:denied"
        ]
    );
}

#[test]
fn each_permission_grants_only_itself() {
    assert_eq!(
        run_probe(&["write_files"]),
        ["data:ok", "tmp:ok", "write:ok", "read:ok", "exec:denied"]
    );
    assert_eq!(
        run_probe(&["run_programs"]),
        ["data:ok", "tmp:ok", "write:denied", "read:ok", "exec:ok"]
    );
    assert_eq!(
        run_probe(&["read_files", "network", "terminal"]),
        [
            "data:ok",
            "tmp:ok",
            "write:denied",
            "read:ok",
            "exec:denied"
        ]
    );
}

#[test]
fn the_log_says_what_is_enforced() {
    let none = win::describe(Policy::default());
    assert!(none.contains("integrity: low"), "{none}");
    assert!(none.contains("one process"), "{none}");
    assert!(none.contains("can't keep a plugin from reading"), "{none}");
    assert!(
        none.contains("can't keep a plugin from the network"),
        "{none}"
    );
    let all = win::describe(Policy::from_permissions(&perms(&[
        "read_files",
        "write_files",
        "network",
        "run_programs",
    ])));
    assert!(
        !all.contains("integrity: low") && !all.contains("can't keep"),
        "{all}"
    );
}

#[test]
fn programs_and_scripts_are_found() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path_var = system_path();
    // A bare name is the program with one of the system's extensions.
    let found = resolve_program("powershell", dir, &path_var).expect("powershell");
    assert!(
        found
            .to_string_lossy()
            .to_lowercase()
            .ends_with("powershell.exe"),
        "{found:?}"
    );
    assert_eq!(resolve_program("no-such-program", dir, &path_var), None);
    // A file in the plugin folder, with either separator.
    std::fs::write(dir.join("tool.cmd"), "@echo hi\r\n").unwrap();
    assert_eq!(
        resolve_program("./tool", dir, &path_var),
        Some(dir.join("./tool.cmd"))
    );
    assert_eq!(
        resolve_program(r".\tool.cmd", dir, &path_var),
        Some(dir.join(r".\tool.cmd"))
    );
    // A script is started through the interpreter its first line names.
    let script = dir.join("main.ps");
    std::fs::write(&script, "#!/usr/bin/env powershell\n'hi'\n").unwrap();
    let (interpreter, args) = script_interpreter(&script, &path_var).expect("an interpreter");
    assert_eq!(interpreter, found);
    assert!(args.is_empty());
    std::fs::write(&script, "#!/bin/powershell -NoProfile\n'hi'\n").unwrap();
    let (interpreter, args) = script_interpreter(&script, &path_var).expect("an interpreter");
    assert_eq!(interpreter, found);
    assert_eq!(args, ["-NoProfile"]);
    assert!(script_interpreter(&dir.join("tool.cmd"), &path_var).is_none());
    std::fs::write(dir.join("plain.txt"), "no first line\n").unwrap();
    assert!(script_interpreter(&dir.join("plain.txt"), &path_var).is_none());
}
