//! Linux: a release is the AppImage, and installing swaps the file
//! (see [`crate::linux`]).

use std::sync::Mutex;

use super::in_place::{delete_download, relaunch_error};
use crate::check;
use crate::download::VerifiedDownload;
use crate::error::{Result, UpdateError};
use crate::install::{BackupDisposal, LocationProblem};
use crate::linux;
use crate::manifest::Channel;
use crate::prepare::PreparedApp;
use crate::updater::{current_version, default_download_dir, UpdaterConfig};

/// The user's feed, else the Linux feed built in. Never the Mac feed.
pub(crate) fn feed_url() -> Option<String> {
    linux::feed_settings().map(|s| s.feed_url)
}

/// The user's feed and key, else the ones built in.
pub(crate) fn config_for_running_app(
    channel: Channel,
    fallback_version: &str,
) -> Result<UpdaterConfig> {
    if linux::runs_from_package() {
        return Err(UpdateError::Disabled(
            "installed as a package, the package manager updates it".into(),
        ));
    }
    // A feed and its key belong together; without both updates are
    // off (the Mac feed is not for this system).
    let settings = linux::feed_settings().ok_or_else(|| {
        UpdateError::Disabled(format!("no update feed configured ({})", linux::FEED_FILE))
    })?;
    let public_key = linux::public_key(&settings)?;
    check::validate_url(&settings.feed_url).map_err(|e| UpdateError::Disabled(e.to_string()))?;
    Ok(UpdaterConfig {
        feed_url: settings.feed_url,
        app_id: linux::APP_ID.to_string(),
        current_version: current_version(fallback_version),
        channel,
        public_key,
        download_dir: default_download_dir(),
        bundle_path: None,
        backup: BackupDisposal::Trash,
        relaunch: true,
        os_version: None,
    })
}

/// The download is the app: one AppImage file.
pub(crate) fn prepare(cfg: &UpdaterConfig, dl: &VerifiedDownload) -> Result<PreparedApp> {
    let (path, version) = linux::checked_appimage(dl)?;
    PreparedApp::appimage(path, version, &cfg.app_id)
}

/// Swaps the AppImage file, deletes the download and, if configured,
/// starts the relaunch helper.
pub(crate) fn install(
    cfg: &UpdaterConfig,
    prepared: PreparedApp,
    download: &Mutex<Option<VerifiedDownload>>,
) -> Result<()> {
    let target = match &cfg.bundle_path {
        Some(p) => p.clone(),
        None => {
            linux::running_appimage().map_err(|p| UpdateError::Location(linux::problem_text(&p)))?
        }
    };
    let outcome = linux::replace(&prepared.app_path, &target, cfg.backup)?;
    delete_download(download);
    if cfg.relaunch {
        linux::relaunch_after_exit(std::process::id(), &outcome.installed)
            .map_err(relaunch_error)?;
    }
    Ok(())
}

/// What stands in the way of installing: the AppImage file and its folder.
pub(crate) fn location_problem(cfg: &UpdaterConfig) -> Option<LocationProblem> {
    match &cfg.bundle_path {
        Some(p) => linux::check_target(p).err(),
        None => linux::running_appimage().err(),
    }
}

/// [`location_problem`] in words.
pub(crate) fn install_blocker(cfg: &UpdaterConfig) -> Option<String> {
    location_problem(cfg).map(|p| linux::problem_text(&p))
}
