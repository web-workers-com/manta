//! Mounted volumes (`getmntinfo`): which ones are network shares (SMB,
//! AFP, NFS, WebDAV mounted by Finder or Manta) or ejectable disks (disk
//! images, USB sticks, external drives), and ejecting them.

use std::path::{Path, PathBuf};

// Listing the volumes, telling which ones can be ejected and ejecting one
// is each system's own work: the same three functions in every module.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(windows)]
use windows as sys;

pub use sys::{eject, is_ejectable, mounted};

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
