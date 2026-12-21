//! Handing things to the desktop: open a file, folder or address with its
//! default program, open a file in the text editor, show items in the
//! system's file manager. One place for what differs between the systems,
//! for the app and the plugins:
//!
//! | | macOS | Linux | Windows |
//! |---|---|---|---|
//! | open | `open X` | `xdg-open X` | the shell's default action for `X` |
//! | edit | `open -t X` | `xdg-open X` | Notepad |
//! | reveal | `open -R X…` | the file manager's `ShowItems` | `explorer /select,X` |

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::{Command, Stdio};

/// A command that neither reads from nor writes to Manta's own streams.
fn quiet(program: &str) -> Command {
    let mut c = Command::new(program);
    manta_core::process::NoWindow::no_window(&mut c);
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}

/// Open `target` (a file, a folder or a URL) with its default program.
pub fn open_command(target: &OsStr) -> Command {
    let (program, args) = open_argv(target);
    let mut c = quiet(program);
    c.args(args);
    c
}

/// Program and arguments of [`open_command`].
pub fn open_argv(target: &OsStr) -> (&'static str, Vec<OsString>) {
    if cfg!(target_os = "macos") {
        ("open", vec![target.to_os_string()])
    } else if cfg!(windows) {
        // What a double click in Explorer does, for paths and addresses
        // alike, without a command interpreter reading the name.
        (
            "rundll32.exe",
            vec!["url.dll,FileProtocolHandler".into(), target.to_os_string()],
        )
    } else {
        ("xdg-open", vec![target.to_os_string()])
    }
}

/// Open `file` in the system's text editor.
pub fn edit_command(file: &Path) -> Command {
    let (program, args) = edit_argv(file);
    let mut c = quiet(program);
    c.args(args);
    c
}

/// Program and arguments of [`edit_command`].
pub fn edit_argv(file: &Path) -> (&'static str, Vec<OsString>) {
    if cfg!(target_os = "macos") {
        ("open", vec!["-t".into(), file.into()])
    } else if cfg!(windows) {
        ("notepad.exe", vec![file.into()])
    } else {
        // The desktop's default program for the file's type; for text
        // that is its editor.
        ("xdg-open", vec![file.into()])
    }
}

/// `file:///…` for a local path, percent-encoded.
pub fn file_uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    if !text.starts_with('/') {
        out.push('/');
    }
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'.' | b'_' | b'~' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Show `paths` selected in the system's file manager (Finder, Explorer,
/// the desktop's file manager). `None` without paths.
///
/// Explorer selects one item per window, so on Windows the first one is
/// shown. On Linux the request goes to the file manager over D-Bus
/// (`org.freedesktop.FileManager1`, which Nautilus, Nemo, Dolphin, Thunar
/// and Caja answer); without `dbus-send` the first item's folder is opened.
pub fn reveal_command(paths: &[std::path::PathBuf]) -> Option<Command> {
    let first = paths.first()?;
    #[cfg(target_os = "macos")]
    {
        // Finder selects all of them; `first` only says there is one.
        let _ = first;
        let mut c = quiet("open");
        c.arg("-R").args(paths);
        Some(c)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let mut c = quiet("explorer.exe");
        // Explorer reads its own command line: the path in quotes right
        // after the comma. A name can't contain a quote on Windows.
        c.raw_arg(format!("/select,\"{}\"", first.display()));
        Some(c)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        if on_path("dbus-send") {
            let uris: Vec<String> = paths
                .iter()
                // The list is comma-separated: an encoded comma stays one.
                .map(|p| file_uri(p).replace(',', "%2C"))
                .collect();
            let mut c = quiet("dbus-send");
            c.args([
                "--session",
                "--type=method_call",
                "--dest=org.freedesktop.FileManager1",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
            ])
            .arg(format!("array:string:{}", uris.join(",")))
            .arg("string:");
            Some(c)
        } else {
            Some(open_command(first.parent().unwrap_or(first).as_os_str()))
        }
    }
}

/// `script` as the argument of PowerShell's `-EncodedCommand`: UTF-16 in
/// Base64, so no layer of command line quoting can change it.
pub fn powershell_encoded(script: &str) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(CHARS[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Is `program` in one of the folders of `PATH`?
pub fn on_path(program: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| {
        dir.join(program).is_file()
            || (cfg!(windows) && dir.join(format!("{program}.exe")).is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_its_opener() {
        let (program, args) = open_argv(OsStr::new("https://example.org/"));
        if cfg!(target_os = "macos") {
            assert_eq!((program, args.len()), ("open", 1));
        } else if cfg!(windows) {
            assert_eq!(program, "rundll32.exe");
            assert_eq!(args[0], "url.dll,FileProtocolHandler");
            assert_eq!(args[1], "https://example.org/");
        } else {
            assert_eq!(program, "xdg-open");
            assert_eq!(args, ["https://example.org/"]);
        }
        let (program, args) = edit_argv(Path::new("notes.txt"));
        assert_eq!(args.last().unwrap(), "notes.txt");
        assert_eq!(
            program,
            if cfg!(target_os = "macos") {
                "open"
            } else if cfg!(windows) {
                "notepad.exe"
            } else {
                "xdg-open"
            }
        );
    }

    #[test]
    fn powershell_scripts_are_encoded() {
        // "hi" as UTF-16LE: 68 00 69 00.
        assert_eq!(powershell_encoded("hi"), "aABpAA==");
        assert_eq!(powershell_encoded("a"), "YQA=");
        assert_eq!(powershell_encoded("abc"), "YQBiAGMA");
    }

    #[test]
    fn file_uris_are_encoded() {
        assert_eq!(
            file_uri(Path::new("/home/anna/a b,ü.txt")),
            "file:///home/anna/a%20b%2C%C3%BC.txt"
        );
        assert_eq!(
            file_uri(Path::new(r"C:\Users\anna\a b.txt")),
            "file:///C:/Users/anna/a%20b.txt"
        );
    }

    #[test]
    fn nothing_to_reveal_without_paths() {
        assert!(reveal_command(&[]).is_none());
        let c = reveal_command(&[std::path::PathBuf::from("/tmp/a.txt")]).unwrap();
        let program = c.get_program().to_string_lossy().into_owned();
        assert!(
            ["open", "explorer.exe", "dbus-send", "xdg-open"].contains(&program.as_str()),
            "{program}"
        );
    }
}
