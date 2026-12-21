//! "Open With" on Linux: the desktop's own answer to "which programs open
//! this file", from the freedesktop MIME database and the desktop entries
//! (`.desktop` files), asked through `gio` like the file manager does. An
//! [`App`] is a desktop entry here: its translated `Name`, and its file.

use crate::info::App;
use std::path::{Path, PathBuf};

fn gio(args: &[&std::ffi::OsStr]) -> Option<String> {
    let out = std::process::Command::new("gio")
        .args(args)
        // English, so the output can be read.
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The file's type (`image/png`), by its content and name.
fn content_type(path: &Path) -> Option<String> {
    let out = gio(&[
        "info".as_ref(),
        "-a".as_ref(),
        "standard::content-type".as_ref(),
        path.as_os_str(),
    ])?;
    out.lines()
        .find_map(|l| l.trim().strip_prefix("standard::content-type:"))
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

/// The desktop entries in `gio mime <type>` output: the default one
/// first (`None` if there is none), then every other one once.
pub fn parse_gio_mime(out: &str) -> (Option<String>, Vec<String>) {
    let mut default = None;
    let mut others: Vec<String> = Vec::new();
    for line in out.lines() {
        let entry = if line.starts_with(char::is_whitespace) {
            line.trim()
        } else if let Some((head, id)) = line.rsplit_once(": ") {
            if head.starts_with("Default application") {
                default = Some(id.trim().to_string());
            }
            continue;
        } else {
            continue;
        };
        if entry.ends_with(".desktop")
            && default.as_deref() != Some(entry)
            && !others.iter().any(|o| o == entry)
        {
            others.push(entry.to_string());
        }
    }
    (default, others)
}

/// The folders that hold desktop entries, the user's first.
fn application_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = dirs::data_dir().into_iter().collect();
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(system.split(':').map(PathBuf::from));
    dirs.into_iter().map(|d| d.join("applications")).collect()
}

/// The file of a desktop entry id (`org.gnome.eog.desktop`; a dash in
/// the id may stand for a subfolder).
fn entry_file(id: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter().find_map(|d| {
        let direct = d.join(id);
        if direct.is_file() {
            return Some(direct);
        }
        let nested = d.join(id.replacen('-', "/", 1));
        nested.is_file().then_some(nested)
    })
}

/// `Name` of a desktop entry in the given languages (`de_DE`, `de`),
/// else its plain `Name`. `None` for entries that are hidden.
pub fn entry_name(text: &str, languages: &[String]) -> Option<String> {
    let mut in_entry = false;
    let mut plain = None;
    let mut localized: Vec<Option<String>> = vec![None; languages.len()];
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            // A hidden entry counts as removed (the specification).
            "Hidden" if value == "true" => return None,
            "Name" => plain = Some(value.to_string()),
            _ => {
                if let Some(lang) = key.strip_prefix("Name[").and_then(|k| k.strip_suffix(']')) {
                    if let Some(i) = languages.iter().position(|l| l == lang) {
                        localized[i] = Some(value.to_string());
                    }
                }
            }
        }
    }
    localized.into_iter().flatten().next().or(plain)
}

/// `de_DE` and `de` for the UI language.
fn languages() -> Vec<String> {
    let code = crate::i18n::locale().code().to_string();
    let region = match code.as_str() {
        "de" => "de_DE",
        "zh" => "zh_CN",
        "es" => "es_ES",
        "fr" => "fr_FR",
        "it" => "it_IT",
        "ru" => "ru_RU",
        _ => "en_US",
    };
    vec![region.to_string(), code]
}

fn app_of(id: &str, dirs: &[PathBuf], languages: &[String]) -> Option<App> {
    let path = entry_file(id, dirs)?;
    let text = std::fs::read_to_string(&path).ok()?;
    let name = entry_name(&text, languages)?;
    Some(App { name, path })
}

fn lookup(path: &Path) -> (Option<App>, Vec<App>) {
    let Some(mime) = content_type(path) else {
        return (None, Vec::new());
    };
    let Some(out) = gio(&["mime".as_ref(), mime.as_ref()]) else {
        return (None, Vec::new());
    };
    let (default, others) = parse_gio_mime(&out);
    let (dirs, languages) = (application_dirs(), languages());
    let default = default.and_then(|id| app_of(&id, &dirs, &languages));
    let mut apps: Vec<App> = others
        .iter()
        .filter_map(|id| app_of(id, &dirs, &languages))
        .collect();
    apps.extend(default.clone());
    apps.sort_by(|a, b| crate::util::natural_cmp(&a.name, &b.name));
    apps.dedup_by(|a, b| a.path == b.path);
    (default, apps)
}

pub fn default_app(path: &Path) -> Option<App> {
    lookup(path).0
}

pub fn apps(path: &Path) -> Vec<App> {
    lookup(path).1
}
