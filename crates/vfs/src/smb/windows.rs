//! SMB shares on Windows: Manta doesn't connect them itself yet. A share
//! that Explorer connected as a network drive is a drive like any other
//! (`crate::volumes`); connecting by address reports "unsupported".

use std::path::{Path, PathBuf};

use manta_core::{VfsError, VfsResult};

use super::{MountRequest, Mounter, Share};

/// The Windows implementation of [`Mounter`]: nothing to mount with.
pub struct NoMounter;

/// This system's mounter.
pub use NoMounter as SystemMounter;

impl Mounter for NoMounter {
    fn find_mount(&self, _server: &str, _share: &str) -> Option<PathBuf> {
        None
    }

    fn mount(&self, req: &MountRequest) -> VfsResult<PathBuf> {
        Err(VfsError::Unsupported(format!("SMB: {}", req.url())))
    }

    fn unmount(&self, mount_point: &Path) -> VfsResult<()> {
        Err(VfsError::Unsupported(format!(
            "SMB: {}",
            mount_point.display()
        )))
    }

    fn list_shares(&self, req: &MountRequest) -> VfsResult<Vec<Share>> {
        Err(VfsError::Unsupported(format!("SMB: {}", req.server)))
    }
}
