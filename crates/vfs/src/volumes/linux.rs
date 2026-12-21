//! Volumes on Linux: `/proc/self/mountinfo` lists them, `/sys` says which
//! devices are removable, and UDisks, GVfs or `umount` take one off.

use std::path::Path;

use manta_core::{VfsError, VfsResult};

use super::{parse_mountinfo, whole_disk, Volume};

/// All mounted file systems (`/proc/self/mountinfo`).
pub fn mounted() -> Vec<Volume> {
    std::fs::read_to_string("/proc/self/mountinfo")
        .map(|text| parse_mountinfo(&text))
        .unwrap_or_default()
}

/// A drive the user plugged in: mounted by the desktop for them (under
/// `/media/<user>` or `/run/media/<user>`), or on a device the kernel
/// calls removable. Network shares are not checked here.
pub fn is_ejectable(path: &Path) -> bool {
    if path.starts_with("/run/media") || path.starts_with("/media") {
        return true;
    }
    mounted()
        .iter()
        .find(|v| v.path == path)
        .is_some_and(|v| device_is_removable(&v.from))
}

/// `/sys/class/block/<partition>/../removable` (or the disk's own) is 1.
fn device_is_removable(device: &str) -> bool {
    let Some(name) = device.strip_prefix("/dev/") else {
        return false;
    };
    let block = Path::new("/sys/class/block").join(name);
    [block.join("removable"), block.join("../removable")]
        .iter()
        .any(|p| std::fs::read_to_string(p).is_ok_and(|s| s.trim() == "1"))
}

/// Take the volume at `path` off the computer, the way the desktop's file
/// manager does: a drive through UDisks (`udisksctl unmount`, then
/// `power-off` for a removable one, so it can be pulled), anything else
/// through GVfs (`gio mount -u`) or, last, `umount`. Blocking; call off
/// the UI thread.
/// See the Linux description above.
pub fn eject(path: &Path) -> VfsResult<()> {
    use std::process::Command;
    let volume = mounted().into_iter().find(|v| v.path == path);
    let run = |program: &str, args: &[&std::ffi::OsStr]| -> Option<Result<(), String>> {
        let out = Command::new(program)
            .args(args)
            .env("LC_ALL", "C")
            .stdin(std::process::Stdio::null())
            .output()
            .ok()?;
        if out.status.success() {
            return Some(Ok(()));
        }
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Some(Err(if err.is_empty() {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        } else {
            err
        }))
    };
    let mut errors: Vec<String> = Vec::new();
    let device = volume
        .as_ref()
        .filter(|v| !v.is_network() && v.from.starts_with("/dev/"))
        .map(|v| v.from.clone());
    let mut tries: Vec<(&str, Vec<std::ffi::OsString>)> = Vec::new();
    if let Some(dev) = &device {
        tries.push(("udisksctl", vec!["unmount".into(), "-b".into(), dev.into()]));
    }
    tries.push(("gio", vec!["mount".into(), "-u".into(), path.into()]));
    tries.push(("umount", vec![path.into()]));
    let mut done = false;
    for (program, args) in &tries {
        let args: Vec<&std::ffi::OsStr> = args.iter().map(|a| a.as_os_str()).collect();
        match run(program, &args) {
            Some(Ok(())) => {
                done = true;
                break;
            }
            Some(Err(e)) => errors.push(e),
            None => {}
        }
    }
    if done {
        // Spin a removable drive down, like "Safely remove": best effort.
        if let Some(dev) = device.filter(|d| device_is_removable(d)) {
            let disk = whole_disk(&dev);
            let _ = run(
                "udisksctl",
                &["power-off".as_ref(), "-b".as_ref(), disk.as_ref()],
            );
        }
        return Ok(());
    }
    let msg = errors
        .into_iter()
        .find(|e| !e.is_empty())
        .unwrap_or_else(|| "no tool to unmount it (udisksctl, gio, umount)".into());
    let lower = msg.to_ascii_lowercase();
    if lower.contains("busy") || lower.contains("in use") {
        Err(VfsError::Other(format!(
            "{}: the volume is in use: {msg}",
            path.display()
        )))
    } else {
        Err(VfsError::Other(format!("{}: {msg}", path.display())))
    }
}
