//! The Trash on macOS: `NSFileManager trashItemAtURL:…` records where an
//! item came from, so Finder's "Put Back" works. Where macOS keeps Manta
//! out (no Full Disk Access, iCloud Drive), Finder is asked to do it.

use std::path::{Path, PathBuf};

use super::{is_permission_error, refused, Trasher};

/// The user's Trash via `NSFileManager`.
pub struct SystemTrash;

impl Trasher for SystemTrash {
    fn trash(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let mut out = None;
        match NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, Some(&mut out))
        {
            Ok(()) => Ok(out
                .and_then(|u| u.path())
                .map(|s| PathBuf::from(s.to_string()))),
            // macOS refuses some places to Manta although Finder may
            // trash there (iCloud Drive, issue #11): ask Finder then.
            Err(e) if refused(&e.domain().to_string(), e.code()) => {
                trash_with_finder(path).map_err(|_| e.localizedDescription().to_string())
            }
            Err(e) => Err(e.localizedDescription().to_string()),
        }
    }

    fn dir(&self) -> Option<PathBuf> {
        dirs::home_dir().map(|h| h.join(".Trash"))
    }

    fn empty_with_finder(&self) -> Result<(), String> {
        // Finder empties the Trash of every volume, as its own menu
        // item does (the hardened runtime allows it: Apple Events
        // entitlement). macOS may ask once whether Manta may control
        // Finder.
        let out = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", "tell application \"Finder\" to empty trash"])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    fn put_back(&self, from: &Path, to: &Path) -> Result<(), String> {
        let err = match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => e.to_string(),
        };
        if !is_permission_error(&err) {
            return Err(err);
        }
        // Without Full Disk Access macOS keeps Manta out of `~/.Trash`;
        // Finder may move the item (Apple Events, as for emptying). The
        // paths go in as arguments, never into the script text. Finder
        // keeps the name the item has in the Trash, so it is set again.
        let (Some(dir), Some(name)) = (to.parent(), to.file_name()) else {
            return Err(err);
        };
        let out = std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "tell application \"Finder\"",
                "-e",
                "set m to move (POSIX file (item 1 of argv)) to (POSIX file (item 2 of argv))",
                "-e",
                "set name of m to (item 3 of argv)",
                "-e",
                "end tell",
                "-e",
                "end run",
            ])
            .arg(from)
            .arg(dir)
            .arg(name)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

/// Move `path` to the Trash through Finder (Apple Events, as for emptying).
/// The path goes in as an argument, never into the script text. Finder
/// answers with the item's place in the Trash, which Undo needs.
fn trash_with_finder(path: &Path) -> Result<Option<PathBuf>, String> {
    let out = std::process::Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "set f to (POSIX file (item 1 of argv)) as alias",
            "-e",
            "tell application \"Finder\" to set t to delete f",
            "-e",
            "return POSIX path of (t as alias)",
            "-e",
            "end run",
        ])
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let loc = String::from_utf8_lossy(&out.stdout);
    let loc = loc.trim().trim_end_matches('/');
    Ok((!loc.is_empty()).then(|| PathBuf::from(loc)))
}
