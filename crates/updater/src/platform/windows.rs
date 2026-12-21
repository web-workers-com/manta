//! Windows: a release is Manta's installer, and installing runs it once
//! Manta has quit (see [`crate::windows`]).

use std::sync::Mutex;

use crate::check;
use crate::download::VerifiedDownload;
use crate::error::{Result, UpdateError};
use crate::install::{BackupDisposal, LocationProblem};
use crate::keys;
use crate::manifest::Channel;
use crate::prepare::PreparedApp;
use crate::updater::{current_version, default_download_dir, UpdaterConfig};
use crate::windows;

/// `MANTA_UPDATE_URL` at run time (testing), else the Windows feed built in.
pub(crate) fn feed_url() -> Option<String> {
    std::env::var("MANTA_UPDATE_URL")
        .ok()
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
        .or_else(windows::built_in_feed_url)
}

/// The built-in key and the Windows feed.
pub(crate) fn config_for_running_app(
    channel: Channel,
    fallback_version: &str,
) -> Result<UpdaterConfig> {
    let public_key = keys::embedded_public_key()?;
    let feed_url = feed_url().ok_or_else(|| {
        UpdateError::Disabled(
            "no update feed URL configured (MANTA_UPDATE_URL at build time)".into(),
        )
    })?;
    check::validate_url(&feed_url).map_err(|e| UpdateError::Disabled(e.to_string()))?;
    Ok(UpdaterConfig {
        feed_url,
        app_id: windows::APP_ID.to_string(),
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

/// The download is the installer.
pub(crate) fn prepare(cfg: &UpdaterConfig, dl: &VerifiedDownload) -> Result<PreparedApp> {
    let (path, version) = windows::checked_installer(dl)?;
    PreparedApp::appimage(path, version, &cfg.app_id)
}

/// Starts the helper that runs the installer once Manta has quit. The
/// installer starts Manta again if asked to, and the helper deletes it
/// afterwards: the download stays until then.
pub(crate) fn install(
    cfg: &UpdaterConfig,
    prepared: PreparedApp,
    download: &Mutex<Option<VerifiedDownload>>,
) -> Result<()> {
    let target = match &cfg.bundle_path {
        Some(p) => p.clone(),
        None => windows::running_installation()
            .map_err(|p| UpdateError::Location(windows::problem_text(&p)))?,
    };
    windows::installed_folder(&target)
        .map_err(|p| UpdateError::Location(windows::problem_text(&p)))?;
    windows::install_after_exit(
        std::process::id(),
        &prepared.app_path,
        cfg.relaunch,
        &target,
    )
    .map_err(|e| UpdateError::Install(format!("could not start the installer: {e}")))?;
    download.lock().unwrap().take();
    Ok(())
}

/// What stands in the way of installing: only a copy that was installed
/// can be updated.
pub(crate) fn location_problem(cfg: &UpdaterConfig) -> Option<LocationProblem> {
    match &cfg.bundle_path {
        Some(p) => windows::installed_folder(p).err(),
        None => windows::running_installation().err(),
    }
}

/// [`location_problem`] in words.
pub(crate) fn install_blocker(cfg: &UpdaterConfig) -> Option<String> {
    location_problem(cfg).map(|p| windows::problem_text(&p))
}
