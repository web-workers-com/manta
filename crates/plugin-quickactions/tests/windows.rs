//! The Windows side of Quick Actions: placeholders quoted for PowerShell,
//! and the shipped actions really run through Windows PowerShell on files
//! with hostile names.
#![cfg(windows)]

use std::collections::HashMap;
use std::path::Path;

use manta_plugin_quickactions::core::{self, Shell, Val};
use manta_plugin_quickactions::jobs;

/// Names PowerShell could misread: quotes (plain and typographic),
/// variables, sub-expressions, backticks, wildcards, operators, braces.
const NASTY: [&str; 9] = [
    "it's.txt",
    "a b.txt",
    "$HOME $(Get-Date).txt",
    "back`tick.txt",
    "semi;colon & pipe.txt",
    "curly’quote „x“.txt",
    "[brackets] (1).txt",
    "ünïcødé ✓.txt",
    "{file}.txt",
];

fn run(command: &str, cwd: &Path) -> (bool, String, String) {
    let out = jobs::shell_command(command)
        .current_dir(cwd)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn action(id: &str) -> core::Action {
    let (actions, errors) = core::parse_actions(core::DEFAULT_ACTIONS).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    actions.into_iter().find(|a| a.id == id).expect(id)
}

/// The pane's form of a path: `/C:/Users/…`.
fn pane_path(p: &Path) -> String {
    format!("/{}", p.to_string_lossy().replace('\\', "/"))
}

fn plan_and_run(id: &str, dir: &Path, names: &[&str], dest: Option<&Path>) -> String {
    let items: Vec<(String, bool)> = names
        .iter()
        .map(|n| (pane_path(&dir.join(n)), dir.join(n).is_dir()))
        .collect();
    let a = action(id);
    core::applies(&a, &items, None).unwrap_or_else(|why| panic!("{id}: {why}"));
    let dest = dest.map(pane_path);
    let commands = core::plan(&a, &items, &dir.to_string_lossy(), dest.as_deref()).unwrap();
    let mut all = String::new();
    for (command, cwd) in commands {
        let (ok, out, err) = run(&command, Path::new(&cwd));
        assert!(ok, "{id}: {command}\n{err}");
        all.push_str(&out);
    }
    all
}

#[test]
fn values_are_quoted_for_powershell() {
    let mut v: HashMap<&str, Val> = HashMap::new();
    v.insert("file", Val::One(r"C:\it's $x.txt".into()));
    v.insert("files", Val::Many(vec![r"C:\a b".into(), "c".into()]));
    v.insert("count", Val::Count(2));
    let e = |t: &str| core::expand_in(t, &v, Shell::PowerShell).unwrap();
    assert_eq!(e("x {file}"), r"x 'C:\it''s $x.txt'");
    assert_eq!(e("x {files} {count}"), r"x 'C:\a b', 'c' 2");
    assert_eq!(e(r#""{file}""#), "\"C:\\it's `$x.txt\"");
    assert_eq!(e("'{file}'"), r"'C:\it''s $x.txt'");
    // The backtick escapes, the backslash does not.
    assert_eq!(e(r"a\{count}"), r"a\2");
    assert_eq!(e("`{count} {count}"), "`{count} 2");
    // Braces that are no placeholder stay.
    assert_eq!(e("if ($x) { 1 } '{0,8}'"), "if ($x) { 1 } '{0,8}'");
    assert_eq!(core::powershell_quote("a’b"), "'a’’b'");
    assert_eq!(core::native_path("/C:/Users/a b"), r"C:\Users\a b");
}

#[test]
fn nasty_names_reach_the_command_unchanged() {
    let tmp = tempfile::tempdir().unwrap();
    for n in NASTY {
        std::fs::write(tmp.path().join(n), n).unwrap();
    }
    let mut v: HashMap<&str, Val> = HashMap::new();
    v.insert(
        "names",
        Val::Many(NASTY.iter().map(|s| s.to_string()).collect()),
    );
    let bare = core::expand_in(
        "foreach ($f in {names}) { [IO.File]::ReadAllText((Join-Path (Get-Location) $f)) }",
        &v,
        Shell::PowerShell,
    )
    .unwrap();
    let (ok, out, err) = run(&bare, tmp.path());
    assert!(ok, "{err}");
    let got: Vec<&str> = out.lines().collect();
    assert_eq!(got, NASTY, "{bare}");
    // Inside double quotes: the plain text, nothing expanded.
    for n in NASTY {
        let mut v: HashMap<&str, Val> = HashMap::new();
        v.insert("name", Val::One(n.to_string()));
        let cmd = core::expand_in("\"<{name}>\"", &v, Shell::PowerShell).unwrap();
        let (ok, out, err) = run(&cmd, tmp.path());
        assert!(ok, "{cmd}: {err}");
        assert_eq!(out.trim_end(), format!("<{n}>"), "{cmd}");
    }
}

#[test]
fn a_failing_command_fails_the_run_with_a_readable_error() {
    let tmp = tempfile::tempdir().unwrap();
    let (ok, _, err) = run("Get-Item -LiteralPath 'no such file'", tmp.path());
    assert!(!ok);
    assert!(err.contains("no such file"), "{err}");
    assert!(!err.contains("CLIXML"), "{err}");
    let (ok, out, _) = run("'ü ✓'", tmp.path());
    assert!(ok);
    assert_eq!(out.trim_end(), "ü ✓");
}

#[test]
fn the_shipped_actions_work() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("it's a.txt"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(dir.join("b $x.txt"), "x").unwrap();

    let out = plan_and_run("count-lines", dir, &["it's a.txt", "b $x.txt"], None);
    assert!(out.contains("3 it's a.txt"), "{out}");
    assert!(out.contains("1 b $x.txt"), "{out}");

    let out = plan_and_run("sha256", dir, &["b $x.txt"], None);
    assert!(
        out.starts_with(
            "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881  b $x.txt"
        ),
        "{out}"
    );

    let out = plan_and_run("zip", dir, &["it's a.txt"], None);
    assert!(out.contains("Created it's a.txt.zip"), "{out}");
    assert!(dir.join("it's a.txt.zip").is_file());

    let out = plan_and_run("zip-many", dir, &["it's a.txt", "b $x.txt"], None);
    assert!(out.contains("Created Archive.zip"), "{out}");
    let out = plan_and_run("zip-many", dir, &["it's a.txt", "b $x.txt"], None);
    assert!(out.contains("Created Archive 2.zip"), "{out}");

    // Extracting brings the files back.
    let sub = dir.join("out dir");
    std::fs::create_dir(&sub).unwrap();
    std::fs::rename(dir.join("Archive.zip"), sub.join("Archive.zip")).unwrap();
    plan_and_run("extract", &sub, &["Archive.zip"], None);
    assert_eq!(
        std::fs::read_to_string(sub.join("it's a.txt")).unwrap(),
        "one\ntwo\nthree\n"
    );
    assert!(sub.join("b $x.txt").is_file());
}

/// A 4×2 pixel, 24 bit BMP.
fn bmp() -> Vec<u8> {
    let (w, h) = (4u32, 2u32);
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * h;
    let mut b = Vec::new();
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&size.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&h.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&[0u8; 24]);
    b.resize(size as usize, 0x80);
    b
}

#[test]
fn the_image_actions_work() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("pic 'a'.bmp"), bmp()).unwrap();
    plan_and_run("to-png", dir, &["pic 'a'.bmp"], None);
    let png = std::fs::read(dir.join("pic 'a'.png")).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    // Width and height stand in the PNG's first chunk.
    assert_eq!(&png[16..24], &[0, 0, 0, 4, 0, 0, 0, 2]);

    plan_and_run("to-jpeg", dir, &["pic 'a'.png"], None);
    let jpg = std::fs::read(dir.join("pic 'a'.jpg")).unwrap();
    assert_eq!(&jpg[..3], &[0xFF, 0xD8, 0xFF]);

    plan_and_run("resize-50", dir, &["pic 'a'.png"], None);
    let half = std::fs::read(dir.join("pic 'a'-50%.png")).unwrap();
    assert_eq!(&half[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
}

#[test]
fn every_shipped_action_is_valid() {
    let (actions, errors) = core::parse_actions(core::DEFAULT_ACTIONS).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(actions.len(), 13);
    // Nothing of the Unix shell in the Windows defaults.
    for a in &actions {
        for word in ["/bin/", "xdg-open", " && ", "2>&1", "chmod"] {
            assert!(!a.command.contains(word), "{}: {word}", a.id);
        }
    }
}
