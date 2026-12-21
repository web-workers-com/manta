//! What differs between the systems, in one place: where the feed comes
//! from, what a download is turned into, and how it is installed.
//!
//! Every system has a module with the same functions, and exactly one of
//! them is compiled in:
//!
//! | | a release is | installing |
//! |---|---|---|
//! | `macos` | a ZIP with the app bundle | swaps the bundle ([`crate::install`]) |
//! | `linux` | the AppImage | swaps the file ([`crate::linux`]) |
//! | `windows` | the installer | runs it once Manta has quit ([`crate::windows`]) |
//! | `other` | – | updates are off |
//!
//! [`crate::updater`] calls these and knows no system itself.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod other;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub(crate) use linux::*;
#[cfg(target_os = "macos")]
pub(crate) use macos::*;
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
pub(crate) use other::*;
#[cfg(windows)]
pub(crate) use windows::*;

/// Where the app is replaced in place (macOS, Linux): what follows the swap.
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod in_place {
    use std::sync::Mutex;

    use crate::download::VerifiedDownload;
    use crate::error::UpdateError;

    /// The download has done its work: delete it.
    pub(super) fn delete_download(download: &Mutex<Option<VerifiedDownload>>) {
        if let Some(d) = download.lock().unwrap().take() {
            let _ = std::fs::remove_file(d.path());
        }
    }

    /// The new version is in place, but nothing will start it.
    pub(super) fn relaunch_error(e: std::io::Error) -> UpdateError {
        UpdateError::Install(format!(
            "installed, but could not schedule the relaunch: {e}"
        ))
    }
}
