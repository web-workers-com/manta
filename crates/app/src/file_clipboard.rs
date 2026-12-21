//! Files on the macOS pasteboard, for ⌘C / ⌘X / ⌘V in the file list:
//! items copied in Manta can be pasted in Finder and the other way round.
//! On Windows the same with Explorer (`file_clipboard/windows.rs`), where the
//! clipboard also says whether the files were cut. On Linux the files
//! travel as text: Manta puts their paths on the clipboard, and text that
//! names existing files (paths or `file://` URLs, as the file managers
//! put them next to their own formats) is pasted as those files.
//!
//! Only local files go on the pasteboard (as `public.file-url`); items on
//! a server stay in Manta's own clipboard (see `App::clip`). The
//! pasteboard's change count tells whether something else was copied
//! since. Tests use an in-memory pasteboard, never the user's.

use std::path::PathBuf;

/// Put `paths` on the general pasteboard (replacing what was there), as
/// copied or as cut (Windows tells them apart); returns its change count
/// afterwards.
pub fn write_files(paths: &[PathBuf], cut: bool) -> isize {
    #[cfg(all(target_os = "linux", not(test)))]
    {
        let text = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("\n");
        let mut t = linux_text();
        t.to_copy = Some(text.clone());
        t.ours = text;
    }
    imp::write(paths, cut)
}

/// Linux: the text the app puts on the system clipboard after a copy
/// (the files' paths). Without text there the window toolkit reports no
/// paste, and other programs get the paths.
pub fn take_text_to_copy() -> Option<String> {
    #[cfg(all(target_os = "linux", not(test)))]
    {
        linux_text().to_copy.take()
    }
    #[cfg(not(all(target_os = "linux", not(test))))]
    {
        None
    }
}

/// Linux: a paste arrived with `text`. Anything but what Manta put there
/// means something else was copied since; when it names files, those are
/// what is pasted.
pub fn pasted_text(text: &str) {
    #[cfg(all(target_os = "linux", not(test)))]
    {
        let mut t = linux_text();
        if t.ours != text {
            t.ours = text.to_string();
            drop(t);
            imp::write(&files_in_text(text), false);
        }
    }
    #[cfg(not(all(target_os = "linux", not(test))))]
    {
        let _ = text;
    }
}

#[cfg(all(target_os = "linux", not(test)))]
#[derive(Default)]
struct LinuxText {
    /// Waiting to go on the system clipboard.
    to_copy: Option<String>,
    /// What the clipboard holds as far as Manta knows.
    ours: String,
}

#[cfg(all(target_os = "linux", not(test)))]
fn linux_text() -> std::sync::MutexGuard<'static, LinuxText> {
    static TEXT: std::sync::Mutex<LinuxText> = std::sync::Mutex::new(LinuxText {
        to_copy: None,
        ours: String::new(),
    });
    TEXT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The files `text` names: every line an absolute path or a `file://`
/// URL of something that exists. Empty when any line is something else
/// (then it is just text).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn files_in_text(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let path = match line.strip_prefix("file://") {
            // `file:///path` or `file://host/path`.
            Some(rest) => match rest.find('/') {
                Some(i) => PathBuf::from(percent_decoded(&rest[i..])),
                None => return Vec::new(),
            },
            None => PathBuf::from(line),
        };
        if !path.is_absolute() || path.symlink_metadata().is_err() {
            return Vec::new();
        }
        out.push(path);
    }
    out
}

/// `%41` -> `A` (bytes, then UTF-8).
fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The files on the pasteboard were cut in another program (Explorer):
/// pasting moves them.
pub fn is_cut() -> bool {
    imp::is_cut()
}

/// A paste keystroke that the window toolkit didn't report: on Windows
/// it only does when the clipboard holds text, and files copied in
/// Explorer come without.
pub fn paste_pressed_without_text() -> bool {
    #[cfg(all(windows, not(test)))]
    {
        windows::paste_pressed_without_text()
    }
    #[cfg(any(not(windows), test))]
    {
        false
    }
}

/// The local files on the general pasteboard (copied in Finder or Manta).
pub fn read_files() -> Vec<PathBuf> {
    imp::read()
}

/// Changes with every copy, in any app.
pub fn change_count() -> isize {
    imp::change_count()
}

/// Explorer's clipboard formats (`CF_HDROP`), also what a drop from Explorer carries.
#[cfg(windows)]
pub(crate) mod windows;

#[cfg(all(target_os = "macos", not(test)))]
mod imp {
    use std::path::PathBuf;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};

    pub fn is_cut() -> bool {
        false
    }

    pub fn write(paths: &[PathBuf], _cut: bool) -> isize {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        let urls: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = paths
            .iter()
            .map(|p| {
                ProtocolObject::from_retained(NSURL::fileURLWithPath(&NSString::from_str(
                    &p.to_string_lossy(),
                )))
            })
            .collect();
        // The paths as text too (Finder puts the names there): text fields
        // can paste them, and ⌘V reaches Manta (egui sends no paste event
        // for a pasteboard without text).
        let mut urls = urls;
        let text: Vec<String> = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        urls.push(ProtocolObject::from_retained(NSString::from_str(
            &text.join("\n"),
        )));
        pb.writeObjects(&NSArray::from_retained_slice(&urls));
        pb.changeCount()
    }

    pub fn read() -> Vec<PathBuf> {
        let pb = NSPasteboard::generalPasteboard();
        let Some(items) = pb.pasteboardItems() else {
            return Vec::new();
        };
        // SAFETY: a constant NSString exported by AppKit.
        let file_url = unsafe { NSPasteboardTypeFileURL };
        items
            .iter()
            .filter_map(|item| {
                let s = item.stringForType(file_url)?;
                // Only real file URLs (no reference or other URLs), as
                // plain absolute paths.
                let url = NSURL::URLWithString(&s)?;
                if !url.isFileURL() || url.isFileReferenceURL() {
                    return None;
                }
                let path = PathBuf::from(url.path()?.to_string());
                path.is_absolute().then_some(path)
            })
            .collect()
    }

    pub fn change_count() -> isize {
        NSPasteboard::generalPasteboard().changeCount()
    }
}

#[cfg(all(windows, not(test)))]
mod imp {
    pub use super::windows::{change_count, is_cut, read, write};
}

#[cfg(any(not(any(target_os = "macos", windows)), test))]
mod imp {
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// (change count, files): the pasteboard of tests (and other systems).
    static BOARD: Mutex<(isize, Vec<PathBuf>)> = Mutex::new((0, Vec::new()));

    fn board() -> std::sync::MutexGuard<'static, (isize, Vec<PathBuf>)> {
        BOARD.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_cut() -> bool {
        false
    }

    pub fn write(paths: &[PathBuf], _cut: bool) -> isize {
        let mut b = board();
        b.0 += 1;
        b.1 = paths.to_vec();
        b.0
    }

    pub fn read() -> Vec<PathBuf> {
        board().1.clone()
    }

    pub fn change_count() -> isize {
        board().0
    }
}

/// Tests: something else (another app) copied `paths`.
#[cfg(test)]
pub fn copied_elsewhere(paths: &[PathBuf]) {
    imp::write(paths, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_that_names_files() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a b.txt");
        let b = tmp.path().join("ü.txt");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        let (sa, sb) = (a.to_string_lossy(), b.to_string_lossy());
        assert_eq!(
            files_in_text(&format!("{sa}\n{sb}\n")),
            vec![a.clone(), b.clone()]
        );
        // URLs as file managers write them (only where paths start with /).
        #[cfg(unix)]
        {
            let url = format!("file://{}", sa.replace(' ', "%20"));
            let url_b = format!("file://localhost{}", sb.replace('ü', "%C3%BC"));
            assert_eq!(
                files_in_text(&format!("{url}\r\n{url_b}")),
                vec![a.clone(), b]
            );
        }
        // Just text: a line that is no file, a file that doesn't exist.
        assert!(files_in_text(&format!("{sa}\nhello")).is_empty());
        assert!(files_in_text(&format!("{sa}.missing")).is_empty());
        assert!(files_in_text("relative/path.txt").is_empty());
        assert!(files_in_text("").is_empty());
        assert_eq!(percent_decoded("a%20b%2"), "a b%2");
    }
}
