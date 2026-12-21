//! Updates on Windows: a release is Manta's installer, and an update runs
//! it.
//!
//! The feed has the same format and the same checks as on macOS (signed
//! `update.json`, per-release size, SHA-256 and Ed25519 signature), but it
//! is **another feed**: `updates/windows/update.json`, compiled in by
//! `build.rs`.
//!
//! - The feed's `app_id` is [`APP_ID`], not the Mac app's: a release signed
//!   for the Mac or the Linux feed doesn't verify here, even though the key
//!   is the same.
//! - A release's `url` is the installer (`Manta-<version>-x64-setup.exe`,
//!   `packaging/windows/manta.iss`). After the usual checks it must also be
//!   a Windows program by its header ([`is_program`]).
//! - Installing starts a hidden helper that waits until Manta has quit and
//!   then runs the installer without its windows
//!   (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS`, with
//!   `/RELAUNCH=1` to start Manta again). The installer replaces the files
//!   in the folder Manta was installed to; it is deleted afterwards. If
//!   the installer fails and Manta was to start again, the helper starts
//!   the copy that is still installed: the user is not left without Manta.
//! - Manta is installed per user, so no administrator is asked. A copy that
//!   was not installed (a development build, a copied folder) has no
//!   uninstaller next to it and is not updated.
//! - `min_macos` in the feed is ignored.

use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use semver::Version;

use crate::download::VerifiedDownload;
use crate::error::{Result, UpdateError};
use crate::install::LocationProblem;

/// The `app_id` of the Windows feed.
pub const APP_ID: &str = "com.manta-filemanager.manta.windows";

/// The uninstaller Inno Setup puts next to `manta.exe`: its presence tells
/// an installed copy from any other.
const UNINSTALLER: &str = "unins000.exe";

/// `CREATE_NO_WINDOW`: no console window for the helper.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// `CREATE_NEW_PROCESS_GROUP`: the helper outlives Manta.
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// The feed compiled into this build (see `build.rs`); `None` in a build
/// without one.
pub fn built_in_feed_url() -> Option<String> {
    Some(env!("MANTA_UPDATE_URL_EMBEDDED").trim().to_string()).filter(|u| !u.is_empty())
}

/// A Windows program by its header (`MZ`).
pub fn is_program(path: &Path) -> bool {
    use std::io::Read as _;
    let mut head = [0u8; 2];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && head == *b"MZ"
}

/// The folder Manta was installed to, if `exe` is an installed copy.
pub fn installed_folder(exe: &Path) -> std::result::Result<PathBuf, LocationProblem> {
    let dir = exe.parent().ok_or(LocationProblem::NotBundled)?;
    if dir.join(UNINSTALLER).is_file() {
        Ok(dir.to_path_buf())
    } else {
        Err(LocationProblem::NotBundled)
    }
}

/// The running program, if it is an installed copy.
pub fn running_installation() -> std::result::Result<PathBuf, LocationProblem> {
    let exe = std::env::current_exe().map_err(|_| LocationProblem::NotBundled)?;
    installed_folder(&exe).map(|_| exe)
}

/// Why updates can't be installed, in words.
pub fn problem_text(_problem: &LocationProblem) -> String {
    "it was not installed with Manta's installer (a development build or a copied folder). \
     Updates run the installer."
        .to_string()
}

/// The verified download as the installer: checked to be a program, with
/// the `.exe` ending Windows needs to start it. `version` is the release's.
pub fn checked_installer(download: &VerifiedDownload) -> Result<(PathBuf, Version)> {
    let path = download.path().to_path_buf();
    if !is_program(&path) {
        return Err(UpdateError::Install(
            "the download is not a Windows installer (is this a feed for another system?)".into(),
        ));
    }
    let is_exe = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    let path = if is_exe {
        path
    } else {
        let named = path.with_extension("exe");
        std::fs::rename(&path, &named).map_err(|e| UpdateError::io(named.display(), e))?;
        named
    };
    Ok((path, download.release().version.clone()))
}

/// `text` inside single quotes for PowerShell.
fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The helper's script: wait for process `pid` (at most a minute), run the
/// installer without its windows, wait for it and delete it. With
/// `relaunch` the installer starts the new Manta; if it fails, the script
/// starts `exe`, the copy that was running.
pub fn helper_script(pid: u32, installer: &Path, relaunch: bool, exe: &Path) -> String {
    let mut args = vec![
        "/VERYSILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/CLOSEAPPLICATIONS",
    ];
    if relaunch {
        args.push("/RELAUNCH=1");
    }
    let args = args
        .iter()
        .map(|a| ps_quote(a))
        .collect::<Vec<_>>()
        .join(",");
    let installer = ps_quote(&installer.to_string_lossy());
    let fallback = if relaunch {
        format!(
            "if (-not $p -or $p.ExitCode -ne 0) {{ Start-Process -FilePath {} }}; ",
            ps_quote(&exe.to_string_lossy())
        )
    } else {
        String::new()
    };
    format!(
        "Wait-Process -Id {pid} -Timeout 60 -ErrorAction SilentlyContinue; \
         $p = Start-Process -FilePath {installer} -ArgumentList {args} -Wait -PassThru; \
         {fallback}\
         Remove-Item -LiteralPath {installer} -ErrorAction SilentlyContinue"
    )
}

/// Starts the detached helper (see [`helper_script`]). Manta has to quit
/// right after: the installer replaces the running program `exe`.
pub fn install_after_exit(
    pid: u32,
    installer: &Path,
    relaunch: bool,
    exe: &Path,
) -> std::io::Result<()> {
    if !is_program(installer) {
        return Err(std::io::Error::other("the installer is missing"));
    }
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden"])
        .arg("-Command")
        .arg(helper_script(pid, installer, relaunch, exe))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_told_by_their_header() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("setup.exe");
        std::fs::write(&exe, b"MZ\x90\x00rest").unwrap();
        assert!(is_program(&exe));
        let zip = tmp.path().join("Manta.zip");
        std::fs::write(&zip, b"PK\x03\x04").unwrap();
        assert!(!is_program(&zip));
        assert!(!is_program(&tmp.path().join("missing.exe")));
    }

    #[test]
    fn only_an_installed_copy_is_updated() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("manta.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        assert_eq!(installed_folder(&exe), Err(LocationProblem::NotBundled));
        std::fs::write(tmp.path().join(UNINSTALLER), b"MZ").unwrap();
        assert_eq!(installed_folder(&exe), Ok(tmp.path().to_path_buf()));
    }

    #[test]
    fn the_helper_waits_runs_silently_and_cleans_up() {
        let s = helper_script(
            4711,
            Path::new(r"C:\Users\it's me\Manta-0.5.0-x64-setup.exe"),
            true,
            Path::new(r"C:\Programs\Manta\manta.exe"),
        );
        assert_eq!(
            s,
            "Wait-Process -Id 4711 -Timeout 60 -ErrorAction SilentlyContinue; \
             $p = Start-Process -FilePath 'C:\\Users\\it''s me\\Manta-0.5.0-x64-setup.exe' \
             -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CLOSEAPPLICATIONS','/RELAUNCH=1' -Wait -PassThru; \
             if (-not $p -or $p.ExitCode -ne 0) { Start-Process -FilePath 'C:\\Programs\\Manta\\manta.exe' }; \
             Remove-Item -LiteralPath 'C:\\Users\\it''s me\\Manta-0.5.0-x64-setup.exe' \
             -ErrorAction SilentlyContinue"
        );
        let quiet = helper_script(1, Path::new(r"C:\s.exe"), false, Path::new(r"C:\m.exe"));
        assert!(!quiet.contains("RELAUNCH"), "{quiet}");
        assert!(!quiet.contains("m.exe"), "{quiet}");
    }
}
