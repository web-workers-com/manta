//! Mounted volumes (`getmntinfo`): which ones are network shares (SMB,
//! AFP, NFS, WebDAV mounted by Finder or Manta) or ejectable disks (disk
//! images, USB sticks, external drives), and ejecting them.

use std::path::{Path, PathBuf};

#[cfg(not(windows))]
use manta_core::VfsError;
use manta_core::VfsResult;

/// One mounted file system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    /// Where it is mounted (`/Volumes/Share`).
    pub path: PathBuf,
    /// File system type (`apfs`, `smbfs`, `afpfs`, `nfs`, `webdav`, ...).
    pub fs_type: String,
    /// What is mounted (`//alice@nas.local/Share`, `/dev/disk3s1`, ...).
    pub from: String,
}

impl Volume {
    /// A network share (SMB, AFP, NFS, WebDAV, FTP mounted by Finder).
    pub fn is_network(&self) -> bool {
        is_network_type(&self.fs_type)
    }

    /// For SMB / AFP: `(server, share)` from `//[domain;][user@]server/share`.
    pub fn server_share(&self) -> Option<(String, String)> {
        parse_from(&self.from)
    }
}

/// Network file system types.
pub fn is_network_type(t: &str) -> bool {
    matches!(
        t,
        "smbfs"
            | "afpfs"
            | "nfs"
            | "webdav"
            | "ftp"
            | "cifs"
            | "smb"
            // Linux names: NFS 4, SMB 3, sshfs and davfs2 mounts.
            | "nfs4"
            | "smb3"
            | "fuse.sshfs"
            | "davfs"
    )
}

/// `(server, share)` of an SMB / AFP mount source such as
/// `//WORKGROUP;alice@nas.local/My%20Share`.
pub fn parse_from(from: &str) -> Option<(String, String)> {
    let rest = from.strip_prefix("//").or_else(|| {
        // afp://user@server/share style.
        from.find("://").map(|i| &from[i + 3..])
    })?;
    let (auth_host, share) = rest.split_once('/')?;
    let host = auth_host.rsplit('@').next().unwrap_or(auth_host);
    let host = host.split(':').next().unwrap_or(host);
    if host.is_empty() || share.is_empty() {
        return None;
    }
    Some((
        crate::webdav::decode(host),
        crate::webdav::decode(share.trim_end_matches('/')),
    ))
}

/// All mounted file systems.
#[cfg(target_os = "macos")]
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

/// The drives of this PC (see [`crate::volumes_win`]).
#[cfg(windows)]
pub fn mounted() -> Vec<Volume> {
    crate::volumes_win::mounted()
}

/// All mounted file systems (`/proc/self/mountinfo`).
#[cfg(not(any(target_os = "macos", windows)))]
pub fn mounted() -> Vec<Volume> {
    std::fs::read_to_string("/proc/self/mountinfo")
        .map(|text| parse_mountinfo(&text))
        .unwrap_or_default()
}

/// The mounts in the text of `/proc/self/mountinfo`: per line the mount
/// point (field 5), and after the ` - ` separator the file system type and
/// what is mounted. Spaces and the like are written `\040`.
pub fn parse_mountinfo(text: &str) -> Vec<Volume> {
    fn unescape(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            let octal = (b[i] == b'\\')
                .then(|| b.get(i + 1..i + 4))
                .flatten()
                .and_then(|o| std::str::from_utf8(o).ok())
                .and_then(|o| u8::from_str_radix(o, 8).ok());
            match octal {
                Some(v) => {
                    out.push(v);
                    i += 4;
                }
                None => {
                    out.push(b[i]);
                    i += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    text.lines()
        .filter_map(|line| {
            let (before, after) = line.split_once(" - ")?;
            let path = before.split(' ').nth(4)?;
            let mut rest = after.split(' ');
            let fs_type = rest.next()?;
            let from = rest.next()?;
            Some(Volume {
                path: PathBuf::from(unescape(path)),
                fs_type: fs_type.to_string(),
                from: unescape(from),
            })
        })
        .collect()
}

/// The mounts a user thinks of as drives, out of all of [`mounted`]:
/// network shares, whatever is mounted under `/media`, `/run/media` and
/// `/mnt`, and other partitions of real disks (`/dev/…`) outside the
/// system's own folders. Not the system volume `/` itself.
pub fn user_volumes(all: &[Volume]) -> Vec<Volume> {
    // Windows: every drive letter is one, the system drive included.
    if cfg!(windows) {
        return all.to_vec();
    }
    const PSEUDO: &[&str] = &[
        "tmpfs",
        "devtmpfs",
        "proc",
        "sysfs",
        "squashfs",
        "overlay",
        "autofs",
        "ramfs",
        "efivarfs",
        "debugfs",
        "tracefs",
        "securityfs",
        "pstore",
        "bpf",
        "cgroup",
        "cgroup2",
        "configfs",
        "fusectl",
        "mqueue",
        "hugetlbfs",
        "devpts",
        "binfmt_misc",
        "nsfs",
        "fuse.gvfsd-fuse",
        "fuse.portal",
        "fuse.snapfuse",
        "rpc_pipefs",
    ];
    const SYSTEM: &[&str] = &[
        "/boot",
        "/efi",
        "/snap",
        "/var",
        "/usr",
        "/etc",
        "/proc",
        "/sys",
        "/dev",
        "/run",
        "/tmp",
        "/home",
        "/root",
        "/nix",
        "/recovery",
        "/opt",
        "/srv",
    ];
    let under = |p: &Path, roots: &[&str]| roots.iter().any(|r| p.starts_with(r));
    let mut seen = std::collections::HashSet::new();
    all.iter()
        .filter(|v| !PSEUDO.contains(&v.fs_type.as_str()))
        .filter(|v| v.path != Path::new("/"))
        .filter(|v| {
            let removable_place = under(&v.path, &["/media", "/run/media", "/mnt"])
                // The folders themselves are not volumes.
                && !["/media", "/run/media", "/mnt"]
                    .iter()
                    .any(|r| v.path == Path::new(r));
            removable_place
                || v.is_network()
                || (v.from.starts_with("/dev/") && !under(&v.path, SYSTEM))
        })
        // The same mount point listed twice (bind mounts): once.
        .filter(|v| seen.insert(v.path.clone()))
        .cloned()
        .collect()
}

/// The mounted network volumes.
pub fn network_volumes() -> Vec<Volume> {
    mounted().into_iter().filter(Volume::is_network).collect()
}

/// A local volume Finder shows an eject button for: a disk image, a USB
/// stick, an external drive (not the Mac's internal volumes). Network
/// shares are not checked here (see [`Volume::is_network`]): asking a share
/// whose server is gone can hang.
#[cfg(target_os = "macos")]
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

/// A drive the user plugged in: mounted by the desktop for them (under
/// `/media/<user>` or `/run/media/<user>`), or on a device the kernel
/// calls removable. Network shares are not checked here.
#[cfg(windows)]
pub fn is_ejectable(path: &Path) -> bool {
    crate::volumes_win::is_ejectable(path)
}

/// A drive the user plugged in: mounted by the desktop for them (under
/// `/media/<user>` or `/run/media/<user>`), or on a device the kernel
/// calls removable. Network shares are not checked here.
#[cfg(not(any(target_os = "macos", windows)))]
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
#[cfg(not(any(target_os = "macos", windows)))]
fn device_is_removable(device: &str) -> bool {
    let Some(name) = device.strip_prefix("/dev/") else {
        return false;
    };
    let block = Path::new("/sys/class/block").join(name);
    [block.join("removable"), block.join("../removable")]
        .iter()
        .any(|p| std::fs::read_to_string(p).is_ok_and(|s| s.trim() == "1"))
}

/// The volume's own icon, like Finder shows it: its custom icon
/// (`.VolumeIcon.icns`, set by most app installer disk images), else the
/// one app at its top level. `None`: the generic drive icon.
pub fn custom_icon(volume: &Path) -> Option<PathBuf> {
    let icns = volume.join(".VolumeIcon.icns");
    if icns.is_file() {
        return Some(icns);
    }
    let mut apps = std::fs::read_dir(volume)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "app") && p.is_dir());
    let app = apps.next()?;
    apps.next().is_none().then_some(app)
}

/// The disk image file mounted at `mount` (`None`: not a disk image).
/// Runs `hdiutil info`; blocking, call off the UI thread.
pub fn disk_image_of(mount: &Path) -> Option<PathBuf> {
    let out = std::process::Command::new("/usr/bin/hdiutil")
        .arg("info")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    image_in_info(&String::from_utf8_lossy(&out.stdout), mount)
}

/// The `image-path` of the block in `hdiutil info`'s output that mounts a
/// volume at `mount` (the last tab-separated field of a `/dev/disk` line).
pub fn image_in_info(info: &str, mount: &Path) -> Option<PathBuf> {
    let mut image: Option<&str> = None;
    for line in info.lines() {
        if line.starts_with("=====") {
            image = None;
        } else if let Some(rest) = line.strip_prefix("image-path") {
            image = rest.split_once(':').map(|(_, p)| p.trim());
        } else if line.starts_with("/dev/disk")
            && line.rsplit('\t').next().map(str::trim) == Some(&*mount.to_string_lossy())
        {
            return image.map(PathBuf::from);
        }
    }
    None
}

/// How [`eject`] takes `path` off the Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EjectVerb {
    /// `diskutil unmount`: a network share.
    Unmount,
    /// `diskutil eject`: the whole disk (a disk image is detached).
    Eject,
}

impl EjectVerb {
    /// A disk (`/dev/disk…`) is ejected, anything else (network shares,
    /// unknown mounts) only unmounted.
    pub fn for_path(volumes: &[Volume], path: &Path) -> Self {
        match volumes.iter().find(|v| v.path == path) {
            Some(v) if !v.is_network() && v.from.starts_with("/dev/disk") => EjectVerb::Eject,
            _ => EjectVerb::Unmount,
        }
    }

    // `diskutil`'s word; only the macOS `eject` uses it.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn arg(self) -> &'static str {
        match self {
            EjectVerb::Unmount => "unmount",
            EjectVerb::Eject => "eject",
        }
    }
}

/// Eject the volume at `path` like Finder's eject button: a network share
/// is unmounted, a disk image, USB stick or external drive is ejected
/// (`diskutil eject`, with all volumes of that disk). Blocking; call off
/// the UI thread.
#[cfg(target_os = "macos")]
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

/// Take the volume at `path` off the computer, the way the desktop's file
/// manager does: a drive through UDisks (`udisksctl unmount`, then
/// `power-off` for a removable one, so it can be pulled), anything else
/// through GVfs (`gio mount -u`) or, last, `umount`. Blocking; call off
/// the UI thread.
#[cfg(windows)]
pub fn eject(path: &Path) -> VfsResult<()> {
    crate::volumes_win::eject(path)
}

/// See the Linux description above.
#[cfg(not(any(target_os = "macos", windows)))]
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

/// `/dev/sdb1` → `/dev/sdb`, `/dev/nvme0n1p2` → `/dev/nvme0n1`,
/// `/dev/mmcblk0p1` → `/dev/mmcblk0`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn whole_disk(device: &str) -> String {
    let digits = device.trim_end_matches(|c: char| c.is_ascii_digit());
    let name = device.rsplit('/').next().unwrap_or(device);
    // These disks end in a digit themselves; "p" sets the partition off.
    if ["nvme", "mmcblk", "loop"]
        .iter()
        .any(|p| name.starts_with(p))
    {
        return match digits.strip_suffix('p') {
            Some(disk)
                if digits.len() < device.len() && disk.ends_with(|c: char| c.is_ascii_digit()) =>
            {
                disk.to_string()
            }
            _ => device.to_string(),
        };
    }
    digits.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The choice among Linux mounts; on Windows every drive is one.
    #[cfg(not(windows))]
    #[test]
    fn mountinfo_and_the_volumes_a_user_sees() {
        let text = "\
25 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
26 25 0:5 / /dev rw,nosuid shared:2 - devtmpfs udev rw
30 25 259:1 / /boot/efi rw shared:9 - vfat /dev/nvme0n1p1 rw
31 25 253:1 / /data rw,relatime shared:10 - ext4 /dev/mapper/vg-data rw
40 25 8:17 / /media/anna/USB\\040STICK rw,nosuid shared:20 - vfat /dev/sdb1 rw
41 25 0:60 / /mnt/nas rw shared:21 - cifs //nas.local/Fotos\\040Alt rw
42 25 0:61 / /home/anna/server rw shared:22 - fuse.sshfs anna@host:/srv rw
43 25 7:3 / /snap/core/1 ro shared:23 - squashfs /dev/loop3 ro
44 25 0:62 / /run/user/1000/gvfs rw shared:24 - fuse.gvfsd-fuse gvfsd-fuse rw
45 25 8:17 / /media/anna/USB\\040STICK rw shared:25 - vfat /dev/sdb1 rw
";
        let all = parse_mountinfo(text);
        assert_eq!(all.len(), 10);
        assert_eq!(all[4].path, PathBuf::from("/media/anna/USB STICK"));
        assert_eq!(all[5].from, "//nas.local/Fotos Alt");
        assert_eq!(
            all[5].server_share(),
            Some(("nas.local".into(), "Fotos Alt".into()))
        );
        let shown: Vec<String> = user_volumes(&all)
            .iter()
            .map(|v| v.path.to_string_lossy().into_owned())
            .collect();
        // Not /, /dev, /boot/efi, the snap or GVfs' own mount; the stick once.
        assert_eq!(
            shown,
            [
                "/data",
                "/media/anna/USB STICK",
                "/mnt/nas",
                "/home/anna/server"
            ]
        );
        assert!(all[5].is_network() && all[6].is_network() && !all[4].is_network());
        assert_eq!(whole_disk("/dev/sdb1"), "/dev/sdb");
        assert_eq!(whole_disk("/dev/sdb"), "/dev/sdb");
        assert_eq!(whole_disk("/dev/nvme0n1p2"), "/dev/nvme0n1");
        assert_eq!(whole_disk("/dev/nvme0n1"), "/dev/nvme0n1");
        assert_eq!(whole_disk("/dev/mmcblk0p1"), "/dev/mmcblk0");
    }

    #[test]
    fn mount_sources() {
        assert_eq!(
            parse_from("//alice@nas.local/Share"),
            Some(("nas.local".into(), "Share".into()))
        );
        assert_eq!(
            parse_from("//WORKGROUP;bob@10.0.0.5/My%20Files"),
            Some(("10.0.0.5".into(), "My Files".into()))
        );
        assert_eq!(
            parse_from("//GUEST:@server/pub"),
            Some(("server".into(), "pub".into()))
        );
        assert_eq!(
            parse_from("afp://me@mac.local/Data"),
            Some(("mac.local".into(), "Data".into()))
        );
        assert_eq!(parse_from("/dev/disk3s1"), None);
        assert!(is_network_type("smbfs") && !is_network_type("apfs"));
    }

    #[test]
    fn eject_verb() {
        let vol = |path: &str, fs_type: &str, from: &str| Volume {
            path: PathBuf::from(path),
            fs_type: fs_type.into(),
            from: from.into(),
        };
        let vols = [
            vol("/Volumes/Installer", "apfs", "/dev/disk25s1"),
            vol("/Volumes/Share", "smbfs", "//alice@nas.local/Share"),
        ];
        let verb = |p: &str| EjectVerb::for_path(&vols, Path::new(p));
        assert_eq!(verb("/Volumes/Installer"), EjectVerb::Eject);
        assert_eq!(verb("/Volumes/Share"), EjectVerb::Unmount);
        // Gone already or never mounted: only `unmount` (never a whole disk).
        assert_eq!(verb("/Volumes/Elsewhere"), EjectVerb::Unmount);
    }

    #[test]
    fn disk_image_of_a_mount() {
        let info = "framework       : 703.0.1
================================================
image-path      : /Users/anna/Downloads/Other.dmg
/dev/disk22\tGUID_partition_scheme\t
/dev/disk22s1\t48465300-0000-11AA-AA11-00306543ECAC\t/Volumes/Other
================================================
image-path      : /Users/anna/Downloads/RustLift 0.1.0.dmg
image-alias     : /Users/anna/Downloads/RustLift 0.1.0.dmg
/dev/disk24\tGUID_partition_scheme\t
/dev/disk24s1\t48465300-0000-11AA-AA11-00306543ECAC\t/Volumes/RustLift
";
        assert_eq!(
            image_in_info(info, Path::new("/Volumes/RustLift")),
            Some(PathBuf::from("/Users/anna/Downloads/RustLift 0.1.0.dmg"))
        );
        assert_eq!(
            image_in_info(info, Path::new("/Volumes/Other")),
            Some(PathBuf::from("/Users/anna/Downloads/Other.dmg"))
        );
        assert_eq!(image_in_info(info, Path::new("/Volumes/USB")), None);
    }

    #[test]
    fn custom_volume_icon() {
        let dir = tempfile::tempdir().unwrap();
        let vol = dir.path();
        assert_eq!(custom_icon(vol), None);
        std::fs::create_dir(vol.join("RustLift.app")).unwrap();
        assert_eq!(custom_icon(vol), Some(vol.join("RustLift.app")));
        // Two apps: which one? The generic icon.
        std::fs::create_dir(vol.join("Uninstall.app")).unwrap();
        assert_eq!(custom_icon(vol), None);
        std::fs::write(vol.join(".VolumeIcon.icns"), b"icns").unwrap();
        assert_eq!(custom_icon(vol), Some(vol.join(".VolumeIcon.icns")));
    }

    #[test]
    fn root_is_mounted() {
        if cfg!(target_os = "macos") {
            let all = mounted();
            assert!(all.iter().any(|v| v.path == Path::new("/")), "{all:?}");
            assert!(!is_ejectable(Path::new("/")));
        }
    }
}
