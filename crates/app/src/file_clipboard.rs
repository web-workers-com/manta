//! Files on the macOS pasteboard, for ⌘C / ⌘X / ⌘V in the file list:
//! items copied in Manta can be pasted in Finder and the other way round.
//!
//! Only local files go on the pasteboard (as `public.file-url`); items on
//! a server stay in Manta's own clipboard (see `App::clip`). The
//! pasteboard's change count tells whether something else was copied
//! since. Tests use an in-memory pasteboard, never the user's.

use std::path::PathBuf;

/// Put `paths` on the general pasteboard (replacing what was there);
/// returns its change count afterwards.
pub fn write_files(paths: &[PathBuf]) -> isize {
    imp::write(paths)
}

/// The local files on the general pasteboard (copied in Finder or Manta).
pub fn read_files() -> Vec<PathBuf> {
    imp::read()
}

/// Changes with every copy, in any app.
pub fn change_count() -> isize {
    imp::change_count()
}

#[cfg(all(target_os = "macos", not(test)))]
mod imp {
    use std::path::PathBuf;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};

    pub fn write(paths: &[PathBuf]) -> isize {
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

#[cfg(any(not(target_os = "macos"), test))]
mod imp {
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// (change count, files): the pasteboard of tests (and other systems).
    static BOARD: Mutex<(isize, Vec<PathBuf>)> = Mutex::new((0, Vec::new()));

    fn board() -> std::sync::MutexGuard<'static, (isize, Vec<PathBuf>)> {
        BOARD.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn write(paths: &[PathBuf]) -> isize {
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
    imp::write(paths);
}
