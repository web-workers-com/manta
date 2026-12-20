//! The Trash on Windows is the Recycle Bin, in Explorer's own format
//! (`manta_core::recycle_bin`): what Manta trashes shows up in Explorer's
//! Recycle Bin and can be restored there, and the other way round.

use std::path::{Path, PathBuf};

use crate::trash::Trasher;

/// The Recycle Bin of the signed-in user as the app's Trash.
pub struct RecycleBin(manta_core::recycle_bin::RecycleBin);

impl RecycleBin {
    /// The user's Recycle Bin; `None` if the user's SID can't be read.
    pub fn system() -> Option<RecycleBin> {
        manta_core::recycle_bin::RecycleBin::system().map(RecycleBin)
    }
}

impl Trasher for RecycleBin {
    fn trash(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        self.0.trash(path)
    }

    fn dir(&self) -> Option<PathBuf> {
        self.0.dir()
    }

    fn empty_with_finder(&self) -> Result<(), String> {
        Err("The Recycle Bin can't be read".into())
    }

    fn put_back(&self, from: &Path, to: &Path) -> Result<(), String> {
        self.0.put_back(from, to)
    }

    fn original_path(&self, item: &Path) -> Option<PathBuf> {
        self.0.original_path(item)
    }

    fn tidy(&self) {
        self.0.tidy()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Through the app's Trash interface, against the real Recycle Bin.
    #[test]
    fn trash_and_put_back_through_the_real_bin() {
        let bin = RecycleBin::system().expect("the user's SID");
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("manta app trash test.txt");
        std::fs::write(&file, b"hello").unwrap();
        let item = bin.trash(&file).unwrap().expect("the new location");
        assert!(!file.exists());
        assert!(bin.original_path(&item).is_some());
        bin.put_back(&item, &file).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"hello");
    }
}
