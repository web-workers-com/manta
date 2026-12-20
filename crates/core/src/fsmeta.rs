//! What the walkers (Folder Sizes, Duplicates, Image Tools) read from a
//! local file's metadata, the same call on every system.
//!
//! Unix has all of it in `stat`. On Windows the standard library gives the
//! size and the times; the volume, the file id and the link count would
//! need the file opened, so they are "unknown" there: hard links count
//! once per name, and a walk does not notice another volume (folders
//! mounted into a tree are junctions there, which are never followed).

use std::fs::Metadata;

/// Modification time in nanoseconds (compared, never shown).
pub fn mtime_ns(m: &Metadata) -> i128 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        m.mtime() as i128 * 1_000_000_000 + m.mtime_nsec() as i128
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.last_write_time() as i128 * 100
    }
}

/// The second time that changes with a folder's content: the status change
/// time on Unix, the creation time on Windows (compared, never shown).
pub fn ctime_ns(m: &Metadata) -> i128 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        m.ctime() as i128 * 1_000_000_000 + m.ctime_nsec() as i128
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.creation_time() as i128 * 100
    }
}

/// Bytes the item takes on disk. Windows: the file's length (compressed
/// and sparse files take less than this says).
pub fn on_disk(m: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        m.blocks() * 512
    }
    #[cfg(windows)]
    {
        if m.is_dir() {
            0
        } else {
            m.len()
        }
    }
}

/// The volume the item is on; `0` where that is unknown (Windows).
pub fn device(m: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        m.dev()
    }
    #[cfg(windows)]
    {
        let _ = m;
        0
    }
}

/// The file's number on its volume; `0` where that is unknown (Windows).
pub fn inode(m: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        m.ino()
    }
    #[cfg(windows)]
    {
        let _ = m;
        0
    }
}

/// How many names the file has; `1` where that is unknown (Windows).
pub fn link_count(m: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        m.nlink()
    }
    #[cfg(windows)]
    {
        let _ = m;
        1
    }
}

/// A file that can be started: with an executable bit on Unix, any file on
/// Windows (which goes by the name's suffix).
pub fn is_executable(m: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    }
    #[cfg(windows)]
    {
        m.is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_times_and_a_size_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        std::fs::write(&file, vec![b'x'; 10_000]).unwrap();
        let m = std::fs::metadata(&file).unwrap();
        assert!(mtime_ns(&m) > 0);
        assert!(ctime_ns(&m) > 0);
        assert!(on_disk(&m) >= 4096, "{}", on_disk(&m));
        assert!(link_count(&m) >= 1);
        assert_eq!(device(&m), device(&std::fs::metadata(dir.path()).unwrap()));
    }
}
