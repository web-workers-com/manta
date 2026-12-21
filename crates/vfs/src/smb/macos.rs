//! SMB shares on macOS: NetFS mounts the share (`NetFSMountURLSync`, the
//! stack Finder uses), `diskutil` takes it off again, `smbutil view` lists
//! a server's shares.

use std::path::{Path, PathBuf};

use manta_core::{VfsError, VfsResult};

use super::{mount_error, parse_smbutil_view, MountRequest, Mounter, Share};
use crate::volumes;

/// The macOS implementation of [`Mounter`].
pub struct NetFsMounter;

/// This system's mounter.
pub use NetFsMounter as SystemMounter;

mod netfs {
    use std::ffi::c_void;

    #[link(name = "NetFS", kind = "framework")]
    extern "C" {
        pub fn NetFSMountURLSync(
            url: *const c_void,
            mountpath: *const c_void,
            user: *const c_void,
            passwd: *const c_void,
            open_options: *const c_void,
            mount_options: *const c_void,
            mountpoints: *mut *const c_void,
        ) -> i32;
    }
}

impl Mounter for NetFsMounter {
    fn find_mount(&self, server: &str, share: &str) -> Option<PathBuf> {
        volumes::mounted()
            .into_iter()
            .filter(|v| v.fs_type == "smbfs")
            .find(|v| {
                v.server_share().is_some_and(|(h, s)| {
                    h.eq_ignore_ascii_case(server) && s.eq_ignore_ascii_case(share)
                })
            })
            .map(|v| v.path)
    }

    fn mount(&self, req: &MountRequest) -> VfsResult<PathBuf> {
        use objc2::rc::Retained;
        use objc2_foundation::{ns_string, NSArray, NSMutableDictionary, NSString, NSURL};
        use std::ffi::c_void;

        let url = NSURL::URLWithString(&NSString::from_str(&req.url()))
            .ok_or_else(|| VfsError::Other(format!("invalid SMB address {}", req.url())))?;
        let user = (!req.user.is_empty()).then(|| NSString::from_str(&req.user));
        let password = req.password.as_deref().map(NSString::from_str);
        // No authentication dialog, no "connect as" UI: errors come back.
        let open = NSMutableDictionary::<NSString, NSString>::from_slices(
            &[ns_string!("UIOption")],
            &[ns_string!("NoUI")],
        );
        let ptr = |s: &Option<Retained<NSString>>| {
            s.as_ref()
                .map_or(std::ptr::null(), |s| Retained::as_ptr(s) as *const c_void)
        };
        let mut points: *const c_void = std::ptr::null();
        // SAFETY: all arguments are valid CF/NS objects (toll-free bridged)
        // or NULL as the API allows; `points` receives a +1 CFArray.
        let rc = unsafe {
            netfs::NetFSMountURLSync(
                Retained::as_ptr(&url) as *const c_void,
                std::ptr::null(),
                ptr(&user),
                ptr(&password),
                Retained::as_ptr(&open) as *const c_void,
                std::ptr::null(),
                &mut points,
            )
        };
        // SAFETY: NetFS returns a retained (+1) CFArrayRef of CFStringRef,
        // or leaves it NULL.
        let arr: Option<Retained<NSArray<NSString>>> =
            unsafe { Retained::from_raw(points as *mut NSArray<NSString>) };
        let mounted = arr
            .and_then(|a| a.firstObject())
            .map(|s| PathBuf::from(s.to_string()));
        match rc {
            0 => mounted.ok_or_else(|| {
                VfsError::Other(format!("{}: mounted, but no mount point", req.url()))
            }),
            // Already mounted (by Finder): use that mount.
            17 => self
                .find_mount(&req.server, &req.share)
                .or(mounted)
                .ok_or_else(|| VfsError::AlreadyExists(req.url())),
            code => Err(mount_error(code, req)),
        }
    }

    fn unmount(&self, mount_point: &Path) -> VfsResult<()> {
        volumes::eject(mount_point)
    }

    fn list_shares(&self, req: &MountRequest) -> VfsResult<Vec<Share>> {
        let run = |target: String| {
            std::process::Command::new("/usr/bin/smbutil")
                .args(["view", "-N", &target])
                .stdin(std::process::Stdio::null())
                .output()
                .map_err(|e| VfsError::Other(format!("smbutil: {e}")))
        };
        let enc = crate::webdav::encode_segment;
        let user = if req.user.is_empty() {
            String::new()
        } else {
            format!("{}@", enc(&req.user))
        };
        // Without a password only (guest, Kerberos, the Keychain): smbutil
        // would take a password in the address, where it shows up in `ps`.
        // If the server refuses, the share name is typed in by hand.
        let out = run(format!("//{user}{}", req.server))?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            return Ok(parse_smbutil_view(&stdout));
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if stderr.is_empty() {
            stdout.trim().to_string()
        } else {
            stderr
        };
        let l = msg.to_ascii_lowercase();
        Err(if l.contains("authentication") || l.contains("auth") {
            VfsError::Auth(format!("{}: {msg}", req.server))
        } else if l.contains("broken pipe")
            || l.contains("timed out")
            || l.contains("refused")
            || l.contains("unreachable")
            || l.contains("unable to connect")
        {
            VfsError::Connection(format!("{}: {msg}", req.server))
        } else {
            VfsError::Other(format!("{}: {msg}", req.server))
        })
    }
}
