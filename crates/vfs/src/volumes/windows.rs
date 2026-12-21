//! Drives on Windows: the letters of this PC with their kind (fixed,
//! removable, CD, network), their label and file system, and taking one
//! off the computer.
//!
//! - A network drive is disconnected (`WNetCancelConnection2W`), like
//!   "Disconnect" in Explorer.
//! - A removable drive or a disc is locked, dismounted and ejected through
//!   its volume handle, like "Eject" in Explorer: Windows refuses while a
//!   program still has a file open on it.

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use manta_core::{VfsError, VfsResult};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::NetworkManagement::WNet::{WNetCancelConnection2W, WNetGetConnectionW};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

use crate::volumes::Volume;

// `GetDriveTypeW`.
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_REMOTE: u32 = 4;
const DRIVE_CDROM: u32 = 5;

// Control codes of a volume handle (winioctl.h).
const FSCTL_LOCK_VOLUME: u32 = 0x0009_0018;
const FSCTL_DISMOUNT_VOLUME: u32 = 0x0009_0020;
const IOCTL_STORAGE_MEDIA_REMOVAL: u32 = 0x002D_4804;
const IOCTL_STORAGE_EJECT_MEDIA: u32 = 0x002D_4808;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn text(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// `C:` for `C:\` or anything on that drive; `None` for other paths.
pub fn drive_letter(path: &Path) -> Option<String> {
    let s = path.to_string_lossy();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let b = s.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
        .then(|| format!("{}:", (b[0] as char).to_ascii_uppercase()))
}

fn drive_type(drive: &str) -> u32 {
    let root = wide(&format!("{drive}\\"));
    // SAFETY: a NUL-terminated root path.
    unsafe { GetDriveTypeW(root.as_ptr()) }
}

/// Label and file system of a drive (`("Data", "NTFS")`); `None` when it
/// can't be read (no disc in the drive, a share whose server is gone).
pub fn label_and_fs(drive: &str) -> Option<(String, String)> {
    let root = wide(&format!("{drive}\\"));
    let mut label = [0u16; 261];
    let mut fs = [0u16; 261];
    // SAFETY: a NUL-terminated root path and two buffers of the given
    // lengths; the serial number, name length and flags are not asked for.
    let ok = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    };
    (ok != 0).then(|| (text(&label), text(&fs)))
}

/// `//server/share` a network drive letter is connected to.
fn remote_name(drive: &str) -> Option<String> {
    let local = wide(drive);
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: a NUL-terminated drive name and a buffer of `len` characters.
    let rc = unsafe { WNetGetConnectionW(local.as_ptr(), buf.as_mut_ptr(), &mut len) };
    (rc == 0).then(|| text(&buf).replace('\\', "/"))
}

/// The roots of the drives that exist right now (`C:\`, `D:\`), without
/// asking any of them for anything.
pub fn drive_roots() -> Vec<PathBuf> {
    // SAFETY: no arguments; a bit per drive letter.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char)))
        .collect()
}

/// The drives of this PC. A network drive has the type `smb` and its
/// share as source; the others their file system (`NTFS`, `exFAT`, …) and
/// their label.
pub fn mounted() -> Vec<Volume> {
    // SAFETY: no arguments; a bit per drive letter.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| {
            let drive = format!("{}:", (b'A' + i) as char);
            let path = PathBuf::from(format!("{drive}\\"));
            if drive_type(&drive) == DRIVE_REMOTE {
                // Not asked for its label: a share whose server is gone
                // would hang for the network timeout.
                return Volume {
                    path,
                    fs_type: "smb".into(),
                    from: remote_name(&drive).unwrap_or_default(),
                };
            }
            let (label, fs) = label_and_fs(&drive).unwrap_or_default();
            Volume {
                path,
                fs_type: fs,
                from: label,
            }
        })
        .collect()
}

/// What the sidebar calls a drive, like Explorer: `Data (D:)`, for a
/// share `Share (\\server) (Z:)`, without a label `Local Disk`-less
/// `(C:)` → `C:`.
pub fn display_name(volume: &Volume) -> String {
    let drive = drive_letter(&volume.path).unwrap_or_default();
    if volume.is_network() {
        return match volume.server_share() {
            Some((server, share)) => format!("{share} ({server}) ({drive})"),
            None => drive,
        };
    }
    if volume.from.is_empty() {
        drive
    } else {
        format!("{} ({drive})", volume.from)
    }
}

/// A drive with an eject button: a USB stick, a card, a disc.
pub fn is_ejectable(path: &Path) -> bool {
    drive_letter(path).is_some_and(|d| matches!(drive_type(&d), DRIVE_REMOVABLE | DRIVE_CDROM))
}

fn last_error(what: &str) -> VfsError {
    // SAFETY: reads the calling thread's last error code.
    let code = unsafe { GetLastError() };
    VfsError::Other(format!(
        "{what}: {}",
        std::io::Error::from_raw_os_error(code as i32)
    ))
}

/// Take the drive at `path` off the computer. Blocking; call off the UI
/// thread.
pub fn eject(path: &Path) -> VfsResult<()> {
    let drive = drive_letter(path)
        .ok_or_else(|| VfsError::Other(format!("{} is not a drive", path.display())))?;
    match drive_type(&drive) {
        DRIVE_REMOTE => {
            let name = wide(&drive);
            // SAFETY: a NUL-terminated drive name; the connection is not
            // forced while files are open (last argument 0).
            let rc = unsafe { WNetCancelConnection2W(name.as_ptr(), 0, 0) };
            if rc != 0 {
                return Err(VfsError::Other(format!(
                    "{drive}: {}",
                    std::io::Error::from_raw_os_error(rc as i32)
                )));
            }
            Ok(())
        }
        DRIVE_REMOVABLE | DRIVE_CDROM => eject_media(&drive),
        _ => Err(VfsError::Unsupported(format!(
            "{drive} is not a removable drive"
        ))),
    }
}

/// Lock, dismount and eject the volume `drive` (`E:`).
fn eject_media(drive: &str) -> VfsResult<()> {
    let device = wide(&format!(r"\\.\{drive}"));
    // SAFETY: a NUL-terminated device path; no security attributes, no
    // template.
    let handle = unsafe {
        CreateFileW(
            device.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(last_error(drive));
    }
    let control = |code: u32, input: Option<&[u8]>| -> bool {
        let mut returned = 0u32;
        let (ptr, len) = match input {
            Some(i) => (i.as_ptr() as *const c_void, i.len() as u32),
            None => (std::ptr::null(), 0),
        };
        // SAFETY: an open volume handle; the input buffer (if any) is
        // `len` bytes; no output buffer, no overlapped I/O.
        unsafe {
            DeviceIoControl(
                handle,
                code,
                ptr,
                len,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            ) != 0
        }
    };
    // Windows grants the lock only when no program has a file open there;
    // a just-closed file may need a moment.
    let mut locked = false;
    for _ in 0..10 {
        if control(FSCTL_LOCK_VOLUME, None) {
            locked = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let result = if !locked {
        Err(VfsError::Other(format!(
            "{drive} is in use by another program"
        )))
    } else if !control(FSCTL_DISMOUNT_VOLUME, None) {
        Err(last_error(drive))
    } else {
        // PREVENT_MEDIA_REMOVAL { PreventMediaRemoval: FALSE }.
        let _ = control(IOCTL_STORAGE_MEDIA_REMOVAL, Some(&[0u8]));
        if control(IOCTL_STORAGE_EJECT_MEDIA, None) {
            Ok(())
        } else {
            Err(last_error(drive))
        }
    };
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(handle) };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_drive_is_listed_and_not_ejectable() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let all = mounted();
        let v = all
            .iter()
            .find(|v| drive_letter(&v.path).as_deref() == Some(&system.to_uppercase()))
            .expect("the system drive");
        assert!(!v.fs_type.is_empty(), "{v:?}");
        assert!(!v.is_network());
        assert!(!is_ejectable(&v.path));
        assert!(
            display_name(v).ends_with(&system.to_uppercase().to_string())
                || display_name(v).ends_with(&format!("({})", system.to_uppercase()))
        );
        assert!(eject(&v.path).is_err(), "a fixed drive is not ejected");
    }

    #[test]
    fn names_like_explorer() {
        let v = |from: &str, fs: &str| Volume {
            path: PathBuf::from(r"D:\"),
            fs_type: fs.into(),
            from: from.into(),
        };
        assert_eq!(display_name(&v("Data", "NTFS")), "Data (D:)");
        assert_eq!(display_name(&v("", "NTFS")), "D:");
        assert_eq!(display_name(&v("//nas/Media", "smb")), "Media (nas) (D:)");
        assert_eq!(drive_letter(Path::new(r"c:\Users")), Some("C:".into()));
        assert_eq!(drive_letter(Path::new(r"\\nas\share")), None);
    }
}
