//! Updates outside macOS: the app is one AppImage file, and an update
//! replaces that file.
//!
//! The feed has the same format and the same checks as on macOS (signed
//! `update.json`, per-release size, SHA-256 and Ed25519 signature), but it
//! is **another feed with another key**: the macOS feed's releases are app
//! bundles for a Mac and must never be installed here.
//!
//! - The official builds look at the Linux feed on manta-filemanager.com
//!   (`updates/linux/update.json`, compiled in with the update key, see
//!   `build.rs`). A build without a key has no feed.
//! - `~/.config/Manta/update-feed.json` names another feed, for builds of
//!   your own; feed and key belong together, so it names both:
//!
//!   ```json
//!   { "feed_url": "https://example.org/manta-linux/update.json",
//!     "public_key": "<base64 Ed25519 public key>" }
//!   ```
//!
//!   (`MANTA_UPDATE_URL` and `MANTA_UPDATE_PUBKEY` in the environment
//!   override both, for testing.)
//! - The feed's `app_id` is [`APP_ID`], not the Mac app's: a release signed
//!   for the Mac feed doesn't verify here, even with the same key.
//! - A release's `url` is the new AppImage itself. After the usual checks
//!   it must also be an AppImage by its header ([`is_appimage`]).
//! - Installing swaps the file `$APPIMAGE` points to (the running
//!   AppImage) for the new one, in its folder, atomically; the old one goes
//!   to the Trash (`gio trash`) or is deleted. No administrator prompt: an
//!   AppImage in a folder the user can't write to is not updated.
//! - A copy installed as a package (deb, rpm, Arch) never updates itself:
//!   that is the package manager's job ([`runs_from_package`]).
//! - `min_macos` in the feed is ignored.

use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ed25519_dalek::VerifyingKey;
use semver::Version;
use serde::Deserialize;

use crate::download::VerifiedDownload;
use crate::error::{Result, UpdateError};
use crate::install::{BackupDisposal, InstallOutcome, LocationProblem};
use crate::keys;

/// The `app_id` of the Linux feed.
pub const APP_ID: &str = "com.manta-filemanager.manta.linux";

/// The settings file's name in Manta's config folder.
pub const FEED_FILE: &str = "update-feed.json";

/// Where updates come from and whose signature they carry.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FeedSettings {
    pub feed_url: String,
    pub public_key: String,
}

/// `~/.config/Manta/update-feed.json`.
pub fn feed_settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Manta").join(FEED_FILE))
}

/// The feed settings from `text` (the file's contents); `None` if a part
/// is missing or empty.
pub fn parse_feed_settings(text: &str) -> Option<FeedSettings> {
    let s: FeedSettings = serde_json::from_str(text).ok()?;
    let s = FeedSettings {
        feed_url: s.feed_url.trim().to_string(),
        public_key: s.public_key.trim().to_string(),
    };
    (!s.feed_url.is_empty() && !s.public_key.is_empty()).then_some(s)
}

/// The feed and the key compiled into this build (the official Linux feed,
/// see `build.rs`); `None` in a build without a key or without a feed.
pub fn built_in_feed() -> Option<FeedSettings> {
    let s = FeedSettings {
        feed_url: env!("MANTA_UPDATE_URL_EMBEDDED").trim().to_string(),
        public_key: env!("MANTA_UPDATE_PUBKEY_EMBEDDED").trim().to_string(),
    };
    (!s.feed_url.is_empty() && !s.public_key.is_empty()).then_some(s)
}

/// Where updates come from: the user's feed ([`user_feed_settings`]), else
/// the one built in. `None`: updates are off.
pub fn feed_settings() -> Option<FeedSettings> {
    user_feed_settings().or_else(built_in_feed)
}

/// The feed the user set up: the environment (both variables), else the
/// settings file.
pub fn user_feed_settings() -> Option<FeedSettings> {
    let env = |name: &str| {
        std::env::var(name)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    if let (Some(feed_url), Some(public_key)) =
        (env("MANTA_UPDATE_URL"), env("MANTA_UPDATE_PUBKEY"))
    {
        return Some(FeedSettings {
            feed_url,
            public_key,
        });
    }
    let text = std::fs::read_to_string(feed_settings_path()?).ok()?;
    parse_feed_settings(&text)
}

/// The key of the configured feed.
pub fn public_key(settings: &FeedSettings) -> Result<VerifyingKey> {
    keys::parse_public_key(&settings.public_key).map_err(|e| {
        UpdateError::Disabled(format!("the update feed's public key is invalid ({e})"))
    })
}

/// The file next to the program that says "a package manager installed
/// this copy" (scripts/linux-packages.sh, packaging/linux/aur).
pub const PACKAGE_MARKER: &str = "installed-as-package";

/// Whether `exe` (all links resolved) belongs to a package of the system
/// (deb, rpm, Arch): [`PACKAGE_MARKER`] lies next to it.
pub fn is_packaged(exe: &Path) -> bool {
    exe.parent()
        .is_some_and(|dir| dir.join(PACKAGE_MARKER).is_file())
}

/// Whether the running copy was installed as a package. The package manager
/// updates it then, and Manta itself must not.
pub fn runs_from_package() -> bool {
    std::env::current_exe()
        .and_then(|e| e.canonicalize())
        .is_ok_and(|e| is_packaged(&e))
}

/// An AppImage by its header: an ELF file with the AppImage magic bytes
/// `AI` and the type (1 or 2) at offset 8.
pub fn is_appimage(path: &Path) -> bool {
    use std::io::Read as _;
    let mut head = [0u8; 11];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && head[..4] == [0x7f, b'E', b'L', b'F']
        && head[8..10] == *b"AI"
        && matches!(head[10], 1 | 2)
}

/// The running AppImage (`$APPIMAGE`, set by the AppImage runtime), if
/// Manta runs as one and the file can be replaced.
pub fn running_appimage() -> std::result::Result<PathBuf, LocationProblem> {
    let path = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .ok_or(LocationProblem::NotBundled)?;
    check_target(&path)?;
    Ok(path)
}

/// `target` (an AppImage file) can be replaced by this user.
pub fn check_target(target: &Path) -> std::result::Result<(), LocationProblem> {
    if !target.is_file() {
        return Err(LocationProblem::NotBundled);
    }
    let dir = target.parent().ok_or(LocationProblem::NotBundled)?;
    let writable = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(dir.as_os_str()))
        // SAFETY: a valid C string.
        .is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 });
    if !writable || crate::install::is_read_only(dir) {
        return Err(LocationProblem::ReadOnlyVolume);
    }
    Ok(())
}

/// Why updates can't be installed, in words (the Linux wording of
/// [`LocationProblem`]'s cases).
pub fn problem_text(problem: &LocationProblem) -> String {
    match problem {
        LocationProblem::NotBundled => {
            "it is not running as an AppImage (a development build or an unpacked copy). \
             Updates replace the AppImage file."
        }
        LocationProblem::ReadOnlyVolume | LocationProblem::Translocated => {
            "the AppImage is in a folder that can't be written to. Move it to a folder of \
             yours, such as ~/Applications, and start it from there."
        }
    }
    .to_string()
}

/// The verified download as the new AppImage: checked to be one, made
/// executable. `version` is the release's (the file itself doesn't say).
pub fn checked_appimage(download: &VerifiedDownload) -> Result<(PathBuf, Version)> {
    let path = download.path().to_path_buf();
    if !is_appimage(&path) {
        return Err(UpdateError::Install(
            "the download is not an AppImage (is this a feed for another system?)".into(),
        ));
    }
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| UpdateError::io("make the AppImage executable", e))?;
    Ok((path, download.release().version.clone()))
}

/// Replace `target` with the AppImage at `new`: copy it next to the
/// target, then exchange the two atomically (or with two renames and a
/// rollback), and dispose of the old one as `backup` says.
pub fn replace(new: &Path, target: &Path, backup: BackupDisposal) -> Result<InstallOutcome> {
    check_target(target).map_err(|p| UpdateError::Location(problem_text(&p)))?;
    if !is_appimage(new) {
        return Err(UpdateError::Install(
            "the new file is not an AppImage".into(),
        ));
    }
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Manta.AppImage".into());
    let dir = target.parent().unwrap_or(Path::new("."));
    let stage = dir.join(format!(".{name}.update-{}", std::process::id()));
    let old = dir.join(format!(".{name}.old-{}", std::process::id()));
    let _ = std::fs::remove_file(&stage);
    // Always a copy: the download stays where the cache expects it until
    // the swap is done, and the copy lands on the target's volume.
    std::fs::copy(new, &stage).map_err(|e| UpdateError::io("copy the new AppImage", e))?;
    // The mode of the old file (it may be shared with a group).
    let mode = std::fs::metadata(target).map_or(0o755, |m| m.permissions().mode() | 0o111);
    if let Err(e) = std::fs::set_permissions(&stage, std::fs::Permissions::from_mode(mode)) {
        let _ = std::fs::remove_file(&stage);
        return Err(UpdateError::io("make the new AppImage executable", e));
    }
    if let Err(e) = std::fs::rename(target, &old) {
        let _ = std::fs::remove_file(&stage);
        return Err(UpdateError::Install(format!(
            "could not move the current AppImage aside: {e}"
        )));
    }
    if let Err(e) = std::fs::rename(&stage, target) {
        let _ = std::fs::rename(&old, target);
        let _ = std::fs::remove_file(&stage);
        return Err(UpdateError::Install(format!(
            "could not move the new AppImage into place: {e}"
        )));
    }
    if !is_appimage(target) {
        let _ = std::fs::remove_file(target);
        let _ = std::fs::rename(&old, target);
        return Err(UpdateError::Install(
            "the new AppImage could not be verified after the swap; the old version was restored"
                .into(),
        ));
    }
    let backup = match backup {
        BackupDisposal::Keep => Some(old),
        BackupDisposal::Delete => {
            let _ = std::fs::remove_file(&old);
            None
        }
        BackupDisposal::Trash => {
            // A name a person recognises in the Trash.
            let visible = dir.join(format!("{name} (previous version)"));
            let old = if !visible.exists() && std::fs::rename(&old, &visible).is_ok() {
                visible
            } else {
                old
            };
            let trashed = Command::new("gio")
                .arg("trash")
                .arg("--")
                .arg(&old)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if !trashed {
                log::warn!("could not move the old AppImage to the Trash; deleting it");
                let _ = std::fs::remove_file(&old);
            }
            None
        }
    };
    Ok(InstallOutcome {
        installed: target.to_path_buf(),
        backup,
    })
}

/// Starts a detached helper that waits until process `pid` has exited (at
/// most ~60 s), then starts the AppImage at `app`. The environment of the
/// old AppImage (its mount point, library paths) is not passed on.
pub fn relaunch_after_exit(pid: u32, app: &Path) -> std::io::Result<()> {
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(r#"i=0; while kill -0 "$1" 2>/dev/null && [ $i -lt 300 ]; do sleep 0.2; i=$((i+1)); done; exec "$2""#)
        .arg("manta-relaunch")
        .arg(pid.to_string())
        .arg(app)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    for var in [
        "APPIMAGE",
        "APPDIR",
        "ARGV0",
        "OWD",
        "LD_LIBRARY_PATH",
        "LD_PRELOAD",
    ] {
        cmd.env_remove(var);
    }
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with an AppImage's header and `body` after it.
    pub fn fake_appimage(path: &Path, body: &str) {
        let mut bytes = vec![
            0x7f, b'E', b'L', b'F', 2, 1, 1, 0, b'A', b'I', 2, 0, 0, 0, 0, 0,
        ];
        bytes.extend_from_slice(body.as_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_marker_next_to_the_program_means_a_package() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("manta");
        std::fs::write(&exe, "x").unwrap();
        assert!(!is_packaged(&exe));
        std::fs::write(dir.path().join(PACKAGE_MARKER), "").unwrap();
        assert!(is_packaged(&exe));
        assert!(!runs_from_package(), "the test program is no package");
    }

    #[test]
    fn feed_settings_need_both_parts() {
        assert_eq!(
            parse_feed_settings(
                r#"{"feed_url": " https://x.example/u.json ", "public_key": "abc="}"#
            ),
            Some(FeedSettings {
                feed_url: "https://x.example/u.json".into(),
                public_key: "abc=".into()
            })
        );
        assert_eq!(
            parse_feed_settings(r#"{"feed_url": "https://x.example/u.json"}"#),
            None
        );
        assert_eq!(
            parse_feed_settings(r#"{"feed_url": "", "public_key": "abc="}"#),
            None
        );
        assert_eq!(parse_feed_settings("not json"), None);
    }

    #[test]
    fn appimages_are_known_by_their_header() {
        let tmp = tempfile::tempdir().unwrap();
        let good = tmp.path().join("Manta.AppImage");
        fake_appimage(&good, "v1");
        assert!(is_appimage(&good));
        let zip = tmp.path().join("Manta.zip");
        std::fs::write(&zip, b"PK\x03\x04 a macOS app bundle, zipped").unwrap();
        assert!(!is_appimage(&zip));
        let elf = tmp.path().join("plain-elf");
        std::fs::write(&elf, [0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0]).unwrap();
        assert!(!is_appimage(&elf));
        assert!(!is_appimage(&tmp.path().join("missing")));
    }

    #[test]
    fn replacing_swaps_the_file_and_keeps_it_executable() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("Applications");
        std::fs::create_dir_all(&apps).unwrap();
        let target = apps.join("Manta.AppImage");
        fake_appimage(&target, "old");
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o750)).unwrap();
        let new = tmp.path().join("download.bin");
        fake_appimage(&new, "new");

        let out = replace(&new, &target, BackupDisposal::Keep).unwrap();
        assert_eq!(out.installed, target);
        assert!(std::fs::read(&target).unwrap().ends_with(b"new"));
        assert_eq!(
            std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o751
        );
        let kept = out.backup.unwrap();
        assert!(std::fs::read(&kept).unwrap().ends_with(b"old"));
        assert!(new.exists(), "the download is copied, not moved");

        // Delete: nothing but the AppImage stays in the folder.
        fake_appimage(&new, "newer");
        std::fs::remove_file(&kept).unwrap();
        let out = replace(&new, &target, BackupDisposal::Delete).unwrap();
        assert_eq!(out.backup, None);
        let names: Vec<String> = std::fs::read_dir(&apps)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["Manta.AppImage"]);
        assert!(std::fs::read(&target).unwrap().ends_with(b"newer"));
    }

    #[test]
    fn what_is_not_an_appimage_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("Manta.AppImage");
        fake_appimage(&target, "old");
        let mac = tmp.path().join("Manta-0.5.0.zip");
        std::fs::write(&mac, b"PK\x03\x04 Manta.app").unwrap();
        let e = replace(&mac, &target, BackupDisposal::Delete).unwrap_err();
        assert!(matches!(e, UpdateError::Install(_)), "{e:?}");
        assert!(std::fs::read(&target).unwrap().ends_with(b"old"));
        // No target, or a folder that can't be written to.
        let e = replace(
            &target,
            &tmp.path().join("missing.AppImage"),
            BackupDisposal::Delete,
        )
        .unwrap_err();
        assert!(matches!(e, UpdateError::Location(_)), "{e:?}");
        assert_eq!(
            check_target(&tmp.path().join("missing.AppImage")),
            Err(LocationProblem::NotBundled)
        );
    }
}
