//! macOS: a release is a ZIP with the app bundle, and installing swaps the
//! bundle.

use std::sync::Mutex;

use super::in_place::{delete_download, relaunch_error};
use crate::bundle;
use crate::check;
use crate::download::VerifiedDownload;
use crate::error::{Result, UpdateError};
use crate::install::{self, BackupDisposal, LocationProblem};
use crate::keys;
use crate::manifest::{Channel, DEFAULT_APP_ID};
use crate::prepare::{self, PrepareOptions, PreparedApp};
use crate::updater::{current_version, default_download_dir, UpdaterConfig};

/// The feed URL for the running app. Precedence:
/// 1. env `MANTA_UPDATE_URL` at run time (testing),
/// 2. `MantaUpdateFeedURL` in the running bundle's Info.plist,
/// 3. `MANTA_UPDATE_URL` at compile time, else `https://manta-filemanager.com/updates/update.json`.
pub(crate) fn feed_url() -> Option<String> {
    let nonempty = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(u) = std::env::var("MANTA_UPDATE_URL").ok().and_then(nonempty) {
        return Some(u);
    }
    let exe = std::env::current_exe().ok()?;
    if let Some(b) = install::bundle_of_executable(&exe.canonicalize().unwrap_or(exe)) {
        if let Some(u) = bundle::read_bundle_info(&b).ok().and_then(|i| i.feed_url) {
            return Some(u);
        }
    }
    nonempty(env!("MANTA_UPDATE_URL_EMBEDDED").to_string())
}

/// The built-in key, the configured feed and the version from the bundle.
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
        app_id: DEFAULT_APP_ID.to_string(),
        current_version: current_version(fallback_version),
        channel,
        public_key,
        download_dir: default_download_dir(),
        bundle_path: None,
        backup: BackupDisposal::Trash,
        relaunch: true,
        os_version: check::macos_version(),
    })
}

/// Unpacks the ZIP and checks the bundle in it against the installed one.
pub(crate) fn prepare(cfg: &UpdaterConfig, dl: &VerifiedDownload) -> Result<PreparedApp> {
    let current = match &cfg.bundle_path {
        Some(p) => Some(p.clone()),
        None => install::running_bundle().ok(),
    };
    let opts = PrepareOptions {
        expected_bundle_id: cfg.app_id.clone(),
        current_bundle: current,
        work_dir: None,
    };
    prepare::prepare_with(dl, &opts)
}

/// Swaps the bundle (one admin prompt if its folder isn't writable),
/// deletes the ZIP and, if configured, starts the relaunch helper.
pub(crate) fn install(
    cfg: &UpdaterConfig,
    prepared: PreparedApp,
    download: &Mutex<Option<VerifiedDownload>>,
) -> Result<()> {
    let target = match &cfg.bundle_path {
        Some(p) => p.clone(),
        None => install::running_bundle()?,
    };
    let mut plan = install::install(prepared, &target)?;
    plan.backup = cfg.backup;
    let outcome = plan.apply()?;
    delete_download(download);
    if cfg.relaunch {
        install::relaunch_after_exit(std::process::id(), &outcome.installed)
            .map_err(relaunch_error)?;
    }
    Ok(())
}

/// What stands in the way of installing, as a value.
pub(crate) fn location_problem(cfg: &UpdaterConfig) -> Option<LocationProblem> {
    let bundle = match &cfg.bundle_path {
        Some(p) => Some(p.clone()),
        None => std::env::current_exe()
            .ok()
            .and_then(|e| install::bundle_of_executable(&e.canonicalize().unwrap_or(e))),
    };
    let ro = bundle.as_deref().is_some_and(install::is_read_only);
    install::check_location(bundle.as_deref(), ro).err()
}

/// What stands in the way of installing, in words.
pub(crate) fn install_blocker(cfg: &UpdaterConfig) -> Option<String> {
    match &cfg.bundle_path {
        Some(p) => install::check_location(Some(p), install::is_read_only(p))
            .err()
            .map(|e| e.to_string()),
        None => install::running_bundle().err().map(|e| e.to_string()),
    }
}
