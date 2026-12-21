//! Volumes on macOS: `getmntinfo` lists them, Foundation says which ones
//! Finder would offer to eject, `diskutil` ejects.

use std::path::{Path, PathBuf};

use manta_core::{VfsError, VfsResult};

use super::{EjectVerb, Volume};

/// All mounted file systems.
pub fn mounted() -> Vec<Volume> {
    use std::ffi::CStr;
    let mut buf: *mut libc::statfs = std::ptr::null_mut();
    // SAFETY: getmntinfo fills `buf` with a pointer to `n` statfs records
    // in a buffer it owns (valid until the next call on this thread).
    let n = unsafe { libc::getmntinfo(&mut buf, libc::MNT_NOWAIT) };
    if n <= 0 || buf.is_null() {
        return Vec::new();
    }
    // SAFETY: see above; `n` records are valid.
    let records = unsafe { std::slice::from_raw_parts(buf, n as usize) };
    let text = |c: &[libc::c_char]| {
        // SAFETY: the fields are NUL-terminated C strings.
        unsafe { CStr::from_ptr(c.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    };
    records
        .iter()
        .map(|r| Volume {
            path: PathBuf::from(text(&r.f_mntonname)),
            fs_type: text(&r.f_fstypename),
            from: text(&r.f_mntfromname),
        })
        .collect()
}

/// A local volume Finder shows an eject button for: a disk image, a USB
/// stick, an external drive (not the Mac's internal volumes). Network
/// shares are not checked here (see [`Volume::is_network`]): asking a share
/// whose server is gone can hang.
pub fn is_ejectable(path: &Path) -> bool {
    use objc2::rc::autoreleasepool;
    use objc2_foundation::{
        NSArray, NSNumber, NSString, NSURLVolumeIsEjectableKey, NSURLVolumeIsInternalKey,
        NSURLVolumeIsRemovableKey, NSURL,
    };
    autoreleasepool(|_| {
        let Some(url) = NSURL::from_file_path(path) else {
            return false;
        };
        // SAFETY: Foundation's constant keys, valid for the process lifetime.
        let (k_eject, k_remove, k_internal) = unsafe {
            (
                NSURLVolumeIsEjectableKey,
                NSURLVolumeIsRemovableKey,
                NSURLVolumeIsInternalKey,
            )
        };
        let keys = NSArray::from_slice(&[k_eject, k_remove, k_internal]);
        let Ok(dict) = url.resourceValuesForKeys_error(&keys) else {
            return false;
        };
        let flag = |k: &NSString| {
            dict.objectForKey(k)
                .and_then(|o| o.downcast::<NSNumber>().ok())
                .map(|n| n.boolValue())
        };
        // Disk images report ejectable and removable but no "internal".
        flag(k_eject) == Some(true)
            || flag(k_remove) == Some(true)
            || flag(k_internal) == Some(false)
    })
}

/// Eject the volume at `path` like Finder's eject button: a network share
/// is unmounted, a disk image, USB stick or external drive is ejected
/// (`diskutil eject`, with all volumes of that disk). Blocking; call off
/// the UI thread.
pub fn eject(path: &Path) -> VfsResult<()> {
    let verb = EjectVerb::for_path(&mounted(), path);
    let out = std::process::Command::new("/usr/sbin/diskutil")
        .arg(verb.arg())
        .arg(path)
        .output()
        .map_err(|e| VfsError::Other(format!("diskutil: {e}")))?;
    if out.status.success() {
        return Ok(());
    }
    let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let msg = if msg.is_empty() {
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    } else {
        msg
    };
    if msg.to_ascii_lowercase().contains("in use") || msg.contains("dissent") {
        Err(VfsError::Other(format!(
            "{}: the volume is in use: {msg}",
            path.display()
        )))
    } else {
        Err(VfsError::Other(format!("{}: {msg}", path.display())))
    }
}
