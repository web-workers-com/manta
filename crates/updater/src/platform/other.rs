//! Any other system: there is no feed and nothing to install.

use std::sync::Mutex;

use crate::download::VerifiedDownload;
use crate::error::{Result, UpdateError};
use crate::install::LocationProblem;
use crate::manifest::Channel;
use crate::prepare::PreparedApp;
use crate::updater::UpdaterConfig;

fn unsupported<T>() -> Result<T> {
    Err(UpdateError::Disabled(
        "updates are not available on this system yet".into(),
    ))
}

/// No updates on other systems: there is no feed.
pub(crate) fn feed_url() -> Option<String> {
    None
}

pub(crate) fn config_for_running_app(
    _channel: Channel,
    _fallback_version: &str,
) -> Result<UpdaterConfig> {
    unsupported()
}

pub(crate) fn prepare(_cfg: &UpdaterConfig, _dl: &VerifiedDownload) -> Result<PreparedApp> {
    unsupported()
}

pub(crate) fn install(
    _cfg: &UpdaterConfig,
    _prepared: PreparedApp,
    _download: &Mutex<Option<VerifiedDownload>>,
) -> Result<()> {
    unsupported()
}

pub(crate) fn location_problem(_cfg: &UpdaterConfig) -> Option<LocationProblem> {
    None
}

pub(crate) fn install_blocker(_cfg: &UpdaterConfig) -> Option<String> {
    None
}
