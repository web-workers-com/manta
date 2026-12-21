//! The Trash on Linux, after the freedesktop.org Trash specification
//! (version 1.0), the one Nemo, Nautilus, Dolphin and Thunar share: what
//! Manta trashes shows up in their Trash and can be restored there, and
//! the other way round.
//!
//! - The home Trash is `$XDG_DATA_HOME/Trash` (`~/.local/share/Trash`):
//!   items in `files/`, one `info/<name>.trashinfo` per item with its
//!   original path and the deletion date.
//! - Items on another volume go to that volume's own Trash
//!   (`<mount point>/.Trash/<uid>` if an administrator set one up, else
//!   `<mount point>/.Trash-<uid>`), so trashing never copies across
//!   volumes.
//! - The sidebar shows the home Trash; emptying it also removes the info
//!   files. Other volumes' Trashes are emptied by the desktop's file
//!   manager.
//!
//! [`XdgTrash::original_path`] is what makes "Put Back" possible.

use std::io::Write as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Component, Path, PathBuf};

use crate::trash::Trasher;

/// The freedesktop Trash of the user.
pub struct XdgTrash {
    /// `$XDG_DATA_HOME/Trash`.
    home_trash: PathBuf,
}

impl XdgTrash {
    /// The user's Trash; `None` without a data folder.
    pub fn system() -> Option<XdgTrash> {
        dirs::data_dir().map(|d| XdgTrash::at(d.join("Trash")))
    }

    /// A Trash in `home_trash` (tests).
    pub fn at(home_trash: PathBuf) -> XdgTrash {
        XdgTrash { home_trash }
    }

    fn device(path: &Path) -> Option<u64> {
        std::fs::symlink_metadata(path).ok().map(|m| m.dev())
    }

    /// The mount point of the volume `path` is on: the highest folder
    /// above it that is still on the same device.
    fn top_dir(path: &Path) -> Option<PathBuf> {
        let dev = Self::device(path)?;
        let mut top = path.parent()?.to_path_buf();
        while let Some(up) = top.parent() {
            if Self::device(up) != Some(dev) {
                break;
            }
            top = up.to_path_buf();
        }
        Some(top)
    }

    /// The Trash of a volume other than home's, made if need be: the
    /// shared `.Trash/<uid>` when it is set up as the specification asks
    /// (a real folder with the sticky bit), else `.Trash-<uid>`.
    fn volume_trash(top: &Path) -> Result<PathBuf, String> {
        // SAFETY: getuid has no preconditions.
        let uid = unsafe { libc::getuid() };
        let shared = top.join(".Trash");
        if let Ok(m) = std::fs::symlink_metadata(&shared) {
            if m.is_dir() && m.mode() & 0o1000 != 0 {
                let mine = shared.join(uid.to_string());
                if std::fs::create_dir_all(&mine).is_ok() {
                    return Ok(mine);
                }
            }
        }
        let own = top.join(format!(".Trash-{uid}"));
        std::fs::create_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
        Ok(own)
    }

    /// The Trash for `path` and how `Path=` is written there: absolute in
    /// the home Trash, relative to the volume's top in a volume Trash.
    fn trash_for(&self, path: &Path) -> Result<(PathBuf, PathBuf), String> {
        std::fs::create_dir_all(&self.home_trash)
            .map_err(|e| format!("{}: {e}", self.home_trash.display()))?;
        if Self::device(path) == Self::device(&self.home_trash) {
            return Ok((self.home_trash.clone(), path.to_path_buf()));
        }
        let top = Self::top_dir(path).ok_or("no volume found for the item")?;
        let trash = Self::volume_trash(&top)?;
        let rel = path.strip_prefix(&top).unwrap_or(path).to_path_buf();
        Ok((trash, rel))
    }

    /// The info file of an item in a Trash's `files` folder.
    fn info_of(item: &Path) -> Option<PathBuf> {
        let files = item.parent()?;
        if files.file_name()? != "files" {
            return None;
        }
        let mut name = item.file_name()?.to_os_string();
        name.push(".trashinfo");
        Some(files.parent()?.join("info").join(name))
    }

    /// Where an item in the Trash came from, from its info file.
    pub fn original_path(item: &Path) -> Option<PathBuf> {
        let info = Self::info_of(item)?;
        let text = std::fs::read_to_string(&info).ok()?;
        let raw = text.lines().find_map(|l| l.strip_prefix("Path="))?;
        let path = PathBuf::from(std::ffi::OsStr::from_bytes(&percent_decode(raw.trim())));
        if path.is_absolute() {
            return Some(path);
        }
        // Relative: to the top of the volume the Trash is on
        // (`<top>/.Trash-<uid>/files/…` or `<top>/.Trash/<uid>/files/…`).
        let trash = info.parent()?.parent()?;
        let above = trash.parent()?;
        let top = if above.file_name().is_some_and(|n| n == ".Trash") {
            above.parent()?
        } else {
            above
        };
        Some(top.join(path))
    }
}

/// Bytes of a path as the specification wants them in `Path=`: URL-escaped
/// except for unreserved characters and `/`.
fn percent_encode(path: &Path) -> String {
    let mut out = String::new();
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> Vec<u8> {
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
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    out
}

/// `path` without `.` and `..`, absolute (not resolving symlinks: the
/// link itself is what goes to the Trash).
fn absolute(path: &Path) -> PathBuf {
    let base = if path.is_absolute() {
        PathBuf::new()
    } else {
        std::env::current_dir().unwrap_or_default()
    };
    let mut out = base;
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

impl Trasher for XdgTrash {
    fn trash(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        let path = absolute(path);
        std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if path.starts_with(&self.home_trash) {
            return Err("The item is already in the Trash".into());
        }
        let (trash, recorded) = self.trash_for(&path)?;
        let (files, info) = (trash.join("files"), trash.join("info"));
        for d in [&files, &info] {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let name = path
            .file_name()
            .ok_or("the item has no name")?
            .to_string_lossy()
            .into_owned();
        let date = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
        let text = format!(
            "[Trash Info]\nPath={}\nDeletionDate={date}\n",
            percent_encode(&recorded)
        );
        // The info file comes first and reserves the name (the
        // specification's order): created only if it doesn't exist yet.
        for n in 1..10_000 {
            let candidate = if n == 1 {
                name.clone()
            } else {
                match name.rsplit_once('.') {
                    Some((stem, ext)) if !stem.is_empty() => format!("{stem} {n}.{ext}"),
                    _ => format!("{name} {n}"),
                }
            };
            let info_file = info.join(format!("{candidate}.trashinfo"));
            let target = files.join(&candidate);
            if target.symlink_metadata().is_ok() {
                continue;
            }
            let mut f = match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&info_file)
            {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("{}: {e}", info_file.display())),
            };
            if let Err(e) = f.write_all(text.as_bytes()) {
                let _ = std::fs::remove_file(&info_file);
                return Err(e.to_string());
            }
            drop(f);
            return match std::fs::rename(&path, &target) {
                Ok(()) => Ok(Some(target)),
                Err(e) => {
                    let _ = std::fs::remove_file(&info_file);
                    Err(e.to_string())
                }
            };
        }
        Err("no free name in the Trash".into())
    }

    fn dir(&self) -> Option<PathBuf> {
        let files = self.home_trash.join("files");
        // The sidebar shows it even before the first item was trashed.
        let _ = std::fs::create_dir_all(&files);
        files.is_dir().then_some(files)
    }

    fn empty_with_finder(&self) -> Result<(), String> {
        Err("The Trash folder can't be read".into())
    }

    fn put_back(&self, from: &Path, to: &Path) -> Result<(), String> {
        std::fs::rename(from, to).map_err(|e| e.to_string())?;
        if let Some(info) = Self::info_of(from) {
            let _ = std::fs::remove_file(info);
        }
        Ok(())
    }

    fn original_path(&self, item: &Path) -> Option<PathBuf> {
        XdgTrash::original_path(item)
    }

    /// Info files whose item is gone (emptied, or deleted from the Trash
    /// one by one) go too, and the cache of folder sizes with them.
    fn tidy(&self) {
        let (files, info) = (self.home_trash.join("files"), self.home_trash.join("info"));
        let Ok(rd) = std::fs::read_dir(&info) else {
            return;
        };
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(item) = name.strip_suffix(".trashinfo") else {
                continue;
            };
            if files.join(item).symlink_metadata().is_err() {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let empty = std::fs::read_dir(&files).is_ok_and(|mut rd| rd.next().is_none());
        if empty {
            let _ = std::fs::remove_file(self.home_trash.join("directorysizes"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, XdgTrash, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let work = root.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let trash = XdgTrash::at(root.join("data/Trash"));
        (tmp, trash, work)
    }

    #[test]
    fn trashing_writes_the_info_file_first_and_moves_the_item() {
        let (_tmp, trash, work) = setup();
        let file = work.join("Bericht äöü & 100%.txt");
        std::fs::write(&file, "x").unwrap();
        let at = trash.trash(&file).unwrap().unwrap();
        assert!(!file.exists());
        assert_eq!(at, trash.home_trash.join("files/Bericht äöü & 100%.txt"));
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "x");
        let info = std::fs::read_to_string(
            trash
                .home_trash
                .join("info/Bericht äöü & 100%.txt.trashinfo"),
        )
        .unwrap();
        let mut lines = info.lines();
        assert_eq!(lines.next(), Some("[Trash Info]"));
        let path = lines.next().unwrap();
        // Escaped as the specification asks: no raw spaces, umlauts, & or %.
        assert!(path.starts_with("Path=/") && path.is_ascii(), "{path}");
        assert!(
            path.contains("Bericht%20%C3%A4%C3%B6%C3%BC%20%26%20100%25.txt"),
            "{path}"
        );
        let date = lines.next().unwrap().strip_prefix("DeletionDate=").unwrap();
        assert!(
            chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%dT%H:%M:%S").is_ok(),
            "{date}"
        );
        assert_eq!(XdgTrash::original_path(&at), Some(file));
    }

    #[test]
    fn same_names_get_numbers_and_folders_go_whole() {
        let (_tmp, trash, work) = setup();
        for _ in 0..3 {
            std::fs::write(work.join("a.txt"), "x").unwrap();
            trash.trash(&work.join("a.txt")).unwrap();
        }
        let dir = work.join("Ordner");
        std::fs::create_dir_all(dir.join("tief")).unwrap();
        std::fs::write(dir.join("tief/b.txt"), "y").unwrap();
        let at = trash.trash(&dir).unwrap().unwrap();
        assert!(at.join("tief/b.txt").exists());
        let mut names: Vec<String> = std::fs::read_dir(trash.dir().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["Ordner", "a 2.txt", "a 3.txt", "a.txt"]);
        for n in &names {
            assert!(
                trash
                    .home_trash
                    .join(format!("info/{n}.trashinfo"))
                    .exists(),
                "{n}"
            );
        }
    }

    #[test]
    fn put_back_and_tidy_keep_info_and_items_in_step() {
        let (_tmp, trash, work) = setup();
        let (a, b) = (work.join("a.txt"), work.join("b.txt"));
        std::fs::write(&a, "a").unwrap();
        std::fs::write(&b, "b").unwrap();
        let ta = trash.trash(&a).unwrap().unwrap();
        let tb = trash.trash(&b).unwrap().unwrap();
        // Put back: the item returns and its info file goes.
        let home = trash.original_path(&ta).unwrap();
        trash.put_back(&ta, &home).unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a");
        assert!(!trash.home_trash.join("info/a.txt.trashinfo").exists());
        // Emptying deletes the items; tidy removes what described them.
        let out = crate::trash::empty(&trash).unwrap();
        assert_eq!((out.removed, out.failed.len()), (1, 0));
        assert!(!tb.exists());
        assert!(!trash.home_trash.join("info/b.txt.trashinfo").exists());
        assert!(trash.dir().unwrap().is_dir(), "the empty Trash stays");
    }

    #[test]
    fn refuses_what_is_missing_or_already_trashed() {
        let (_tmp, trash, work) = setup();
        assert!(trash.trash(&work.join("missing")).is_err());
        std::fs::write(work.join("a.txt"), "a").unwrap();
        let at = trash.trash(&work.join("a.txt")).unwrap().unwrap();
        assert!(trash.trash(&at).is_err());
        assert!(at.exists());
        // A dangling symlink is an item like any other.
        std::os::unix::fs::symlink("nowhere", work.join("link")).unwrap();
        let link = trash.trash(&work.join("link")).unwrap().unwrap();
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    }

    #[test]
    fn volume_trash_paths_are_relative_to_its_top() {
        let tmp = tempfile::tempdir().unwrap();
        let top = tmp.path().canonicalize().unwrap();
        // SAFETY: getuid has no preconditions.
        let uid = unsafe { libc::getuid() };
        let trash = top.join(format!(".Trash-{uid}"));
        std::fs::create_dir_all(trash.join("files")).unwrap();
        std::fs::create_dir_all(trash.join("info")).unwrap();
        std::fs::write(trash.join("files/x.txt"), "x").unwrap();
        std::fs::write(
            trash.join("info/x.txt.trashinfo"),
            "[Trash Info]\nPath=Fotos/2026/x.txt\nDeletionDate=2026-12-13T10:00:00\n",
        )
        .unwrap();
        assert_eq!(
            XdgTrash::original_path(&trash.join("files/x.txt")),
            Some(top.join("Fotos/2026/x.txt"))
        );
        assert_eq!(XdgTrash::volume_trash(&top).unwrap(), trash);
        assert_eq!(XdgTrash::original_path(&top.join("elsewhere/x.txt")), None);
    }
}
