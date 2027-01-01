//! The Trash on Windows: the Recycle Bin, in the format Explorer uses
//! since Windows 10, so what Manta trashes shows up in Explorer's Recycle
//! Bin and can be restored there, and the other way round.
//!
//! - Every drive has its own bin, `X:\$Recycle.Bin\<the user's SID>`, so
//!   trashing never copies across drives.
//! - An item becomes two files there: `$R<id><ext>` is the item itself,
//!   `$I<id><ext>` records where it was, its size and when it was deleted
//!   ([`info_bytes`], [`parse_info`]).
//! - The sidebar shows the bin of the system drive; emptying it also
//!   removes the `$I` files. Other drives' bins are emptied in Explorer.
//! - Network shares have no Recycle Bin: trashing there is refused, and
//!   Manta offers to delete instead, as on a server.
//!
//! [`RecycleBin::original_path`] is what makes "Put Back" possible. The
//! app's sidebar Trash and the plugins that trash files share this code.

use std::ffi::c_void;
use std::path::{Component, Path, PathBuf, Prefix};

use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::Storage::FileSystem::{
    SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// The format version Windows 10 and later write.
const INFO_VERSION: i64 = 2;

/// 100-nanosecond steps between 1601 (Windows' epoch) and 1970.
const EPOCH_GAP: i64 = 116_444_736_000_000_000;

/// Move `path` into the Recycle Bin (for callers that trash now and then;
/// the user's SID is looked up each time).
pub fn trash(path: &Path) -> Result<(), String> {
    RecycleBin::system()
        .ok_or("the user's Recycle Bin can't be found")?
        .trash(path)
        .map(|_| ())
}

/// The Recycle Bin of the signed-in user.
pub struct RecycleBin {
    /// The user's security identifier (`S-1-5-21-…`), the folder's name.
    sid: String,
    /// The drive whose bin the sidebar shows (`C:`).
    system_drive: String,
}

/// The signed-in user's SID as text.
pub fn user_sid() -> Option<String> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of this process; `token` receives a handle
    // that is closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let mut buf = vec![0u8; 256];
    let mut len = 0u32;
    // SAFETY: `buf` is `buf.len()` bytes; `len` receives the size used.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            buf.len() as u32,
            &mut len,
        )
    };
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return None;
    }
    // SAFETY: the call succeeded, so the buffer starts with a TOKEN_USER
    // whose SID pointer points into the same buffer.
    let sid = unsafe { (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid };
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: a valid SID; `text` receives a string freed with LocalFree.
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 || text.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated wide string from the call above.
    let out = unsafe {
        let mut n = 0;
        while *text.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(text, n))
    };
    // SAFETY: the string ConvertSidToStringSidW allocated.
    unsafe { LocalFree(text as *mut c_void) };
    Some(out)
}

/// `C:` for `C:\Users\me\file`; `None` for network shares and other paths
/// without a drive letter.
fn drive_of(path: &Path) -> Option<String> {
    match path.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => {
                Some(format!("{}:", (d as char).to_ascii_uppercase()))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The contents of a `$I` file: version, size, deletion time, and the
/// original path as UTF-16 with its length in front.
pub fn info_bytes(original: &Path, size: u64, deleted: std::time::SystemTime) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt as _;
    let since_1970 = deleted
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_nanos() / 100) as i64)
        .unwrap_or(0);
    let path: Vec<u16> = original.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut out = Vec::with_capacity(28 + path.len() * 2);
    out.extend_from_slice(&INFO_VERSION.to_le_bytes());
    out.extend_from_slice(&(size as i64).to_le_bytes());
    out.extend_from_slice(&(since_1970 + EPOCH_GAP).to_le_bytes());
    out.extend_from_slice(&(path.len() as u32).to_le_bytes());
    for unit in path {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// The original path in a `$I` file: version 2 (Windows 10 and later, the
/// length in front) or version 1 (Vista to 8.1, a fixed 260 characters).
pub fn parse_info(bytes: &[u8]) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt as _;
    let version = i64::from_le_bytes(bytes.get(..8)?.try_into().ok()?);
    let text = match version {
        2 => {
            let len = u32::from_le_bytes(bytes.get(24..28)?.try_into().ok()?) as usize;
            bytes.get(28..28 + len.checked_mul(2)?)?
        }
        1 => bytes.get(24..)?,
        _ => return None,
    };
    let units: Vec<u16> = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|u| *u != 0)
        .collect();
    (!units.is_empty()).then(|| PathBuf::from(std::ffi::OsString::from_wide(&units)))
}

/// The `$I` file that belongs to the item `$R…` (same folder, same rest of
/// the name); `None` if `item` is not one.
pub fn info_file_of(item: &Path) -> Option<PathBuf> {
    let name = item.file_name()?.to_str()?;
    let rest = name.strip_prefix("$R")?;
    Some(item.with_file_name(format!("$I{rest}")))
}

/// Size of a file, or of everything in a folder (symlinks not followed).
fn size_of(path: &Path) -> u64 {
    let Ok(m) = path.symlink_metadata() else {
        return 0;
    };
    if m.is_dir() {
        std::fs::read_dir(path)
            .map(|rd| rd.filter_map(Result::ok).map(|e| size_of(&e.path())).sum())
            .unwrap_or(0)
    } else {
        m.len()
    }
}

/// Six characters out of A–Z and 0–9, like Explorer's names.
fn random_id() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    // A randomly keyed hasher: no extra dependency for six characters.
    let mut n = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (0..6)
        .map(|_| {
            let c = CHARS[(n % CHARS.len() as u64) as usize] as char;
            n /= CHARS.len() as u64;
            c
        })
        .collect()
}

impl RecycleBin {
    /// The user's Recycle Bin; `None` if the user's SID can't be read.
    pub fn system() -> Option<RecycleBin> {
        let system_drive = std::env::var("SystemDrive")
            .ok()
            .filter(|d| d.len() == 2 && d.ends_with(':'))
            .unwrap_or_else(|| "C:".into());
        Some(RecycleBin {
            sid: user_sid()?,
            system_drive: system_drive.to_ascii_uppercase(),
        })
    }

    /// The user's bin on `drive` (`C:`), created like Explorer does when it
    /// is used for the first time: hidden and marked as a system folder.
    fn bin_on(&self, drive: &str) -> Result<PathBuf, String> {
        let dir = PathBuf::from(format!("{drive}\\$Recycle.Bin\\{}", self.sid));
        if !dir.is_dir() {
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("There is no Recycle Bin on {drive} ({e})"))?;
            use std::os::windows::ffi::OsStrExt as _;
            let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
            // SAFETY: a NUL-terminated path.
            unsafe {
                SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)
            };
        }
        Ok(dir)
    }
}

impl RecycleBin {
    /// Move `path` into the Recycle Bin of its drive; its new location.
    pub fn trash(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        let drive = drive_of(&path).ok_or("There is no Recycle Bin on a network share")?;
        let bin = self.bin_on(&drive)?;
        if path.starts_with(&bin) {
            return Err("The item is already in the Recycle Bin".into());
        }
        // The plain `C:\…` spelling is what Explorer shows and restores to.
        let original = PathBuf::from(
            path.to_string_lossy()
                .trim_start_matches(r"\\?\")
                .to_string(),
        );
        let ext = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let info = info_bytes(&original, size_of(&path), std::time::SystemTime::now());
        for _ in 0..100 {
            let id = random_id();
            let info_file = bin.join(format!("$I{id}{ext}"));
            let target = bin.join(format!("$R{id}{ext}"));
            if target.symlink_metadata().is_ok() {
                continue;
            }
            // The info file comes first and reserves the name.
            let mut f = match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&info_file)
            {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("{}: {e}", info_file.display())),
            };
            use std::io::Write as _;
            if let Err(e) = f.write_all(&info) {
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
        Err("no free name in the Recycle Bin".into())
    }

    /// The bin of the system drive (what the sidebar shows).
    pub fn dir(&self) -> Option<PathBuf> {
        self.bin_on(&self.system_drive).ok()
    }

    /// Move `from` (an item in the bin) back to `to`; its info file goes.
    pub fn put_back(&self, from: &Path, to: &Path) -> Result<(), String> {
        std::fs::rename(from, to).map_err(|e| e.to_string())?;
        if let Some(info) = info_file_of(from) {
            let _ = std::fs::remove_file(info);
        }
        Ok(())
    }

    /// Where `item` (in the bin) was before.
    pub fn original_path(&self, item: &Path) -> Option<PathBuf> {
        parse_info(&std::fs::read(info_file_of(item)?).ok()?)
    }

    /// `$I` files whose item is gone (emptied, deleted one by one).
    pub fn tidy(&self) {
        let Some(dir) = self.dir() else { return };
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return;
        };
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(rest) = name.strip_prefix("$I") {
                if dir.join(format!("$R{rest}")).symlink_metadata().is_err() {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_files_round_trip_in_explorers_format() {
        let original = Path::new(r"C:\Users\anna\Documents\Bericht ü.txt");
        let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let bytes = info_bytes(original, 4096, when);
        // Version 2, the size, the time since 1601 in 100 ns steps, the
        // length in characters with the closing NUL.
        assert_eq!(&bytes[..8], &2i64.to_le_bytes());
        assert_eq!(&bytes[8..16], &4096i64.to_le_bytes());
        assert_eq!(
            i64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            1_700_000_000 * 10_000_000 + EPOCH_GAP
        );
        let chars = original.to_string_lossy().encode_utf16().count() as u32 + 1;
        assert_eq!(&bytes[24..28], &chars.to_le_bytes());
        assert_eq!(bytes.len(), 28 + chars as usize * 2);
        assert_eq!(parse_info(&bytes).as_deref(), Some(original));
        // Version 1: a fixed field after the header.
        let mut v1 = Vec::new();
        v1.extend_from_slice(&1i64.to_le_bytes());
        v1.extend_from_slice(&[0u8; 16]);
        for u in r"D:\a.txt".encode_utf16().chain(Some(0)) {
            v1.extend_from_slice(&u.to_le_bytes());
        }
        v1.resize(24 + 520, 0);
        assert_eq!(parse_info(&v1).as_deref(), Some(Path::new(r"D:\a.txt")));
        assert_eq!(parse_info(b"junk"), None);
    }

    #[test]
    fn names_and_drives() {
        assert_eq!(
            info_file_of(Path::new(r"C:\$Recycle.Bin\S-1\$RAB12CD.txt")),
            Some(PathBuf::from(r"C:\$Recycle.Bin\S-1\$IAB12CD.txt"))
        );
        assert_eq!(
            info_file_of(Path::new(r"C:\$Recycle.Bin\S-1\desktop.ini")),
            None
        );
        assert_eq!(drive_of(Path::new(r"c:\Users\anna")), Some("C:".into()));
        assert_eq!(drive_of(Path::new(r"\\?\D:\x")), Some("D:".into()));
        assert_eq!(drive_of(Path::new(r"\\nas\share\x")), None);
        let id = random_id();
        assert_eq!(id.len(), 6);
        assert!(id
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    }

    /// Against the real Recycle Bin of the drive the temp folder is on: a
    /// file goes in, is found with its original path, and comes back.
    #[test]
    fn trash_and_put_back_through_the_real_bin() {
        let bin = RecycleBin::system().expect("the user's SID");
        assert!(bin.sid.starts_with("S-1-"), "{}", bin.sid);
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("manta trash test.txt");
        std::fs::write(&file, b"hello").unwrap();
        let item = bin.trash(&file).unwrap().expect("the new location");
        assert!(!file.exists());
        assert!(item
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("$R"));
        assert_eq!(std::fs::read(&item).unwrap(), b"hello");
        let original = bin.original_path(&item).expect("recorded");
        assert_eq!(
            original.to_string_lossy().to_lowercase(),
            file.to_string_lossy().to_lowercase()
        );
        bin.put_back(&item, &file).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"hello");
        assert!(
            !info_file_of(&item).unwrap().exists(),
            "the info file is gone"
        );
    }
}
