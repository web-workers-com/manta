//! Project detection, ported from the Python plugin's `pi_core.py`.
//!
//! [`find_projects`]`(folder, stop, home)` → projects, nearest first. A
//! project is a folder with at least one manifest (package.json,
//! composer.json, artisan, Cargo.toml, pyproject.toml, Makefile, justfile,
//! Taskfile.yml, docker-compose.yml …). Its sections hold the runnable
//! scripts, grouped by tool. Detection only walks *up* from the folder (and
//! one level into declared workspace folders), never into node_modules or
//! vendor, and caches parsed files by (mtime, size), so it stays fast in
//! monorepos. It reads files: call it on a background thread.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use manta_plugin::Tone;
use regex::Regex;

use crate::container;
use crate::i18n::tr;
use crate::parsers;
use crate::routes::{self, Scope};
use crate::value::{self, V};

pub const NODE_LOCKS: &[(&str, &str)] = &[
    ("pnpm-lock.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("bun.lockb", "bun"),
    ("bun.lock", "bun"),
    ("package-lock.json", "npm"),
    ("npm-shrinkwrap.json", "npm"),
];
pub const MAKEFILES: &[&str] = &["GNUmakefile", "makefile", "Makefile"];
pub const JUSTFILES: &[&str] = &["justfile", "Justfile", ".justfile"];
pub const TASKFILES: &[&str] = &[
    "Taskfile.yml",
    "Taskfile.yaml",
    "taskfile.yml",
    "taskfile.yaml",
];
pub const COMPOSE_FILES: &[&str] = &[
    "compose.yaml",
    "compose.yml",
    "docker-compose.yaml",
    "docker-compose.yml",
];
const OTHER_MANIFESTS: &[&str] = &[
    "package.json",
    "composer.json",
    "artisan",
    "Cargo.toml",
    "pyproject.toml",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "requirements.txt",
];
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "vendor",
    ".git",
    "target",
    ".venv",
    "venv",
    "__pycache__",
];
const VENV_DIRS: &[&str] = &[".venv", "venv", "env"];

/// Every file name that makes a folder a project.
pub fn manifests() -> impl Iterator<Item = &'static str> {
    OTHER_MANIFESTS
        .iter()
        .chain(MAKEFILES)
        .chain(JUSTFILES)
        .chain(TASKFILES)
        .chain(COMPOSE_FILES)
        .copied()
}

/// Composer runs these itself on events; they aren't meant to be run by hand.
const COMPOSER_EVENTS: &[&str] = &[
    "pre-install-cmd",
    "post-install-cmd",
    "pre-update-cmd",
    "post-update-cmd",
    "pre-status-cmd",
    "post-status-cmd",
    "pre-archive-cmd",
    "post-archive-cmd",
    "pre-autoload-dump",
    "post-autoload-dump",
    "post-root-package-install",
    "post-create-project-cmd",
    "pre-operations-exec",
    "pre-pool-create",
    "pre-dependencies-solving",
    "post-dependencies-solving",
    "pre-package-install",
    "post-package-install",
    "pre-package-update",
    "post-package-update",
    "pre-package-uninstall",
    "post-package-uninstall",
    "init",
    "command",
    "pre-file-download",
    "post-file-download",
    "pre-command-run",
];

/// kind → (label, icon, tone) for tags and the chip.
pub fn kind_style(kind: &str) -> (&'static str, &'static str, Tone) {
    match kind {
        "laravel" => ("Laravel", "rocket", Tone::Danger),
        "composer" => ("Composer", "package", Tone::Info),
        "node" => ("npm", "cube", Tone::Success),
        "compose" => ("Compose", "stack", Tone::Accent),
        "cargo" => ("Cargo", "wrench", Tone::Warning),
        "react" => ("React", "cube", Tone::Info),
        "react-native" => ("React Native", "cube", Tone::Info),
        "maven" => ("Maven", "package", Tone::Danger),
        "gradle" => ("Gradle", "hammer", Tone::Success),
        "python" => ("Python", "flask", Tone::Info),
        "make" => ("Make", "hammer", Tone::Neutral),
        "just" => ("just", "hammer", Tone::Neutral),
        "task" => ("Task", "hammer", Tone::Neutral),
        _ => ("", "folder", Tone::Neutral),
    }
}

/// Which kind names the project in the chip (first match wins).
const PRIMARY_ORDER: &[&str] = &[
    "laravel",
    "react-native",
    "react",
    "node",
    "composer",
    "maven",
    "gradle",
    "cargo",
    "python",
    "compose",
    "make",
    "just",
    "task",
];

// ---------------------------------------------------------------- model

#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    /// "section/name", unique within the project.
    pub key: String,
    pub section: String,
    pub name: String,
    /// Shell text typed into the terminal.
    pub command: String,
    /// Short preview shown in the row.
    pub detail: String,
    pub desc: Option<String>,
    pub icon: String,
    /// Why it asks first (translated), if it is destructive.
    pub danger: Option<String>,
    pub needs_args: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub name: String,
    pub path: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub detail: Option<String>,
    pub scripts: Vec<Script>,
    pub links: Vec<Link>,
    /// Laravel routes (a `routes-…` section).
    pub routes: Vec<routes::Route>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub root: String,
    /// The folder name: what people call the project.
    pub name: String,
    pub names: Vec<Option<String>>,
    pub kinds: Vec<String>,
    pub sections: Vec<Section>,
    /// (kind, text)
    pub tags: Vec<(String, String)>,
    /// (label, value)
    pub info: Vec<(String, String)>,
    /// Files whose changes mean detecting again.
    pub watch: Vec<String>,
    pub problems: Vec<String>,
    pub env_file: Option<String>,
    /// Containers that mount the project (commands run there).
    pub containers: Option<container::Containers>,
    /// The web dev server (React with Vite, Next.js …): `http://localhost:5173`.
    pub dev_url: Option<String>,
    /// Laravel's `APP_URL` (routes open below it).
    pub app_url: Option<String>,
    /// The root has a `.env` (the panel offers to open it).
    pub has_env: bool,
    pub pm: Option<String>,
    pub count: usize,
    pub primary: Option<String>,
    pub primary_label: String,
    pub primary_icon: String,
    pub primary_tone: Tone,
    pub git_branch: Option<String>,
    pub git_root: Option<String>,
}

impl Project {
    fn new(root: &str) -> Project {
        Project {
            root: root.to_string(),
            name: String::new(),
            names: Vec::new(),
            kinds: Vec::new(),
            sections: Vec::new(),
            tags: Vec::new(),
            info: Vec::new(),
            watch: Vec::new(),
            problems: Vec::new(),
            env_file: None,
            app_url: None,
            dev_url: None,
            containers: None,
            has_env: false,
            pm: None,
            count: 0,
            primary: None,
            primary_label: String::new(),
            primary_icon: String::new(),
            primary_tone: Tone::Neutral,
            git_branch: None,
            git_root: None,
        }
    }

    pub fn all_scripts(&self) -> impl Iterator<Item = (&Section, &Script)> {
        self.sections
            .iter()
            .flat_map(|s| s.scripts.iter().map(move |sc| (s, sc)))
    }

    pub fn find_script(&self, key: &str) -> Option<&Script> {
        self.all_scripts().map(|(_, s)| s).find(|s| s.key == key)
    }

    pub fn section(&self, id: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.id == id)
    }
}

fn new_section(id: &str, title: &str, kind: &str, detail: Option<String>) -> Section {
    Section {
        id: id.into(),
        title: title.into(),
        kind: kind.into(),
        detail,
        scripts: Vec::new(),
        links: Vec::new(),
        routes: Vec::new(),
    }
}

fn script(
    section: &str,
    name: &str,
    command: String,
    detail: Option<String>,
    desc: Option<String>,
    icon: &str,
) -> Script {
    script_args(section, name, command, detail, desc, icon, false)
}

fn script_args(
    section: &str,
    name: &str,
    command: String,
    detail: Option<String>,
    desc: Option<String>,
    icon: &str,
    needs_args: bool,
) -> Script {
    let danger = destructive(
        name,
        &format!("{command} {}", detail.as_deref().unwrap_or("")),
    );
    Script {
        key: format!("{section}/{name}"),
        section: section.into(),
        name: name.into(),
        detail: detail.unwrap_or_else(|| command.clone()),
        command,
        desc,
        icon: icon.into(),
        danger,
        needs_args,
    }
}

// ---------------------------------------------------------------- paths

/// Python's `os.path.join(a, b)` for a relative `b`.
pub fn pj(a: &str, b: &str) -> String {
    if a.is_empty() || a.ends_with('/') {
        format!("{a}{b}")
    } else {
        format!("{a}/{b}")
    }
}

/// Python's `os.path.dirname`.
pub fn dirname(p: &str) -> String {
    let head = match p.rfind('/') {
        Some(i) => &p[..=i],
        None => "",
    };
    if !head.is_empty() && head.bytes().any(|b| b != b'/') {
        head.trim_end_matches('/').to_string()
    } else {
        head.to_string()
    }
}

/// Python's `os.path.basename`.
pub fn basename(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// Python's `os.path.normpath` (POSIX).
pub fn normpath(p: &str) -> String {
    if p.is_empty() {
        return ".".into();
    }
    let abs = p.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for c in p.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|l| *l != "..") {
                    parts.pop();
                } else if !abs {
                    parts.push("..");
                }
            }
            c => parts.push(c),
        }
    }
    let body = parts.join("/");
    match (abs, body.is_empty()) {
        (true, _) => format!("/{body}"),
        (false, true) => ".".into(),
        (false, false) => body,
    }
}

/// Python's `os.path.relpath(path, start)` for absolute paths.
pub fn relpath(path: &str, start: &str) -> String {
    let p = normpath(path);
    let s = normpath(start);
    let pv: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
    let sv: Vec<&str> = s.split('/').filter(|x| !x.is_empty()).collect();
    let common = pv.iter().zip(&sv).take_while(|(a, b)| a == b).count();
    let mut out: Vec<&str> = vec![".."; sv.len() - common];
    out.extend(&pv[common..]);
    if out.is_empty() {
        ".".into()
    } else {
        out.join("/")
    }
}

/// The path of the disk for `p`. Panes name folders with `/` on every
/// system; on Windows a drive is `/C:/Users/me` there and `C:/Users/me`
/// for the system.
pub fn local(p: &str) -> std::path::PathBuf {
    let b = p.as_bytes();
    if cfg!(windows) && b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
        return Path::new(&p[1..]).to_path_buf();
    }
    Path::new(p).to_path_buf()
}

fn is_file(p: &str) -> bool {
    local(p).is_file()
}

fn is_dir(p: &str) -> bool {
    local(p).is_dir()
}

fn exists(p: &str) -> bool {
    local(p).exists()
}

/// Python's `shlex.quote`.
pub fn q(s: &str) -> String {
    // Control characters (Ctrl-U, CR, ESC …) would act on the terminal's
    // line editor: never type them.
    if s.chars().any(char::is_control) {
        let clean: String = s
            .chars()
            .map(|c| if c.is_control() { '?' } else { c })
            .collect();
        return q(&clean);
    }
    if s.is_empty() {
        return "''".into();
    }
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c))
    {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

/// Inside node_modules or vendor (a dependency, not a project)?
pub fn is_skipped(path: &str) -> bool {
    path.split('/')
        .any(|p| p == "node_modules" || p == "vendor")
}

/// The first of `names` that exists in `folder`, with its real spelling
/// (macOS file systems ignore case, so a plain check for "makefile" would
/// find "Makefile").
pub fn has_any(folder: &str, names: &[&str]) -> Option<String> {
    let entries: HashSet<String> = std::fs::read_dir(local(folder))
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names
        .iter()
        .map(|n| pj(folder, n))
        .zip(names)
        .find(|(p, n)| entries.contains(**n) && is_file(p))
        .map(|(p, _)| p)
}

/// `~` for the home folder; long paths keep their last two folders.
pub fn short_path(p: &str, home: &str, limit: usize) -> String {
    let mut p = p.to_string();
    if p == home {
        return "~".into();
    }
    let h = home.trim_end_matches('/');
    if !home.is_empty() {
        if let Some(rest) = p.strip_prefix(&format!("{h}/")) {
            p = format!("~/{rest}");
        }
    }
    if p.chars().count() > limit {
        let parts: Vec<&str> = p.trim_end_matches('/').split('/').collect();
        p = format!("…/{}", parts[parts.len().saturating_sub(2)..].join("/"));
    }
    // Windows: a drive as the system writes it (`C:\Users\me`), not as
    // panes name it (`/C:/Users/me`).
    let b = p.as_bytes();
    if cfg!(windows) && b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
        p = p[1..].replace('/', "\\");
    }
    p
}

/// Python's `fnmatch.fnmatch` (case-sensitive): `*`, `?`, `[seq]`, `[!seq]`.
pub fn fnmatch(name: &str, pat: &str) -> bool {
    fn m(n: &[char], p: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| m(&n[i..], &p[1..])),
            Some('?') => !n.is_empty() && m(&n[1..], &p[1..]),
            Some('[') => {
                let mut j = 1;
                let neg = p.get(1) == Some(&'!');
                if neg {
                    j += 1;
                }
                if p.get(j) == Some(&']') {
                    j += 1;
                }
                while j < p.len() && p[j] != ']' {
                    j += 1;
                }
                if j >= p.len() {
                    // No closing bracket: a literal "[".
                    return n.first() == Some(&'[') && m(&n[1..], &p[1..]);
                }
                let Some(&c) = n.first() else { return false };
                let set = &p[if neg { 2 } else { 1 }..j];
                let mut hit = false;
                let mut k = 0;
                while k < set.len() {
                    if k + 2 < set.len() && set[k + 1] == '-' {
                        hit |= set[k] <= c && c <= set[k + 2];
                        k += 3;
                    } else {
                        hit |= set[k] == c;
                        k += 1;
                    }
                }
                hit != neg && m(&n[1..], &p[j + 1..])
            }
            Some(&c) => n.first() == Some(&c) && m(&n[1..], &p[1..]),
        }
    }
    let n: Vec<char> = name.chars().collect();
    let p: Vec<char> = pat.chars().collect();
    m(&n, &p)
}

// ---------------------------------------------------------------- caching

type Sig = (i128, u64);

fn stat(path: &str) -> Option<Sig> {
    let md = std::fs::metadata(local(path)).ok()?;
    let mtime = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i128)
        .unwrap_or(0);
    Some((mtime, md.len()))
}

type Entry = (Sig, Arc<dyn Any + Send + Sync>);

fn cache() -> &'static Mutex<HashMap<(String, &'static str), Entry>> {
    static C: OnceLock<Mutex<HashMap<(String, &'static str), Entry>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Why a file couldn't be used: missing (or too large), or its parse error.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadErr {
    Missing,
    Bad(String),
}

impl ReadErr {
    fn problem(&self) -> String {
        match self {
            ReadErr::Bad(e) => e.clone(),
            ReadErr::Missing => tr!("problem.unreadable").to_string(),
        }
    }
}

/// `parse(text)` of a file, cached by (mtime, size).
fn read_cached<T: Send + Sync + 'static>(
    path: &str,
    kind: &'static str,
    limit: u64,
    parse: fn(&str) -> Result<T, String>,
) -> Result<Arc<T>, ReadErr> {
    let Some(sig) = stat(path) else {
        return Err(ReadErr::Missing);
    };
    let key = (path.to_string(), kind);
    if let Some((s, v)) = cache().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        if *s == sig {
            if let Ok(r) = v.clone().downcast::<Result<Arc<T>, ReadErr>>() {
                return (*r).clone();
            }
        }
    }
    // Only regular files (a symlink to /dev/zero or a FIFO in a cloned repo
    // would never end or block), and never more than `limit` bytes.
    let regular = std::fs::metadata(local(path)).is_ok_and(|m| m.is_file());
    let value: Result<Arc<T>, ReadErr> = if sig.1 > limit || !regular {
        Err(ReadErr::Missing)
    } else {
        match read_at_most(path, limit) {
            Ok(bytes) => parse(&String::from_utf8_lossy(&bytes))
                .map(Arc::new)
                .map_err(ReadErr::Bad),
            Err(e) => Err(ReadErr::Bad(e.to_string())),
        }
    };
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    if c.len() > 500 {
        c.clear();
    }
    c.insert(key, (sig, Arc::new(value.clone())));
    value
}

const MB: u64 = 1024 * 1024;

/// The first `limit` bytes of a file (a file growing meanwhile is cut).
fn read_at_most(path: &str, limit: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(local(path))?
        .take(limit)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn read_json(path: &str) -> Result<Arc<V>, ReadErr> {
    // A JSON file that isn't an object counts as `{}`.
    read_cached(path, "json", 4 * MB, |t| {
        value::json(t).map(|v| if v.is_map() { v } else { V::Map(Vec::new()) })
    })
}

fn read_text(path: &str) -> Option<Arc<String>> {
    read_cached(path, "text", 4 * MB, |t| Ok(t.to_string())).ok()
}

fn read_toml(path: &str) -> Result<Arc<V>, ReadErr> {
    read_cached(path, "toml", 4 * MB, value::toml)
}

fn read_yaml(path: &str) -> Result<Arc<V>, ReadErr> {
    read_cached(path, "yaml", 4 * MB, parsers::parse_yaml)
}

/// {package: version} from composer.lock (only what is shown).
fn composer_lock_versions(text: &str) -> Result<Vec<(String, String)>, String> {
    let data = value::json(text)?;
    let mut out = Vec::new();
    for p in data.get("packages").and_then(V::list).unwrap_or(&[]) {
        if let Some(name) = p
            .get_str("name")
            .filter(|n| ["laravel/framework", "laravel/sail", "laravel/octane"].contains(n))
        {
            let v = p.get("version").map(V::text).unwrap_or_default();
            out.push((name.to_string(), v.trim_start_matches('v').to_string()));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- destructive

const DANGER_WORDS: &[&str] = &[
    "clean",
    "clobber",
    "reset",
    "wipe",
    "purge",
    "destroy",
    "drop",
    "nuke",
    "prune",
    "fresh",
    "deploy",
    "publish",
    "release",
    "erase",
    "uninstall",
];

fn danger_commands() -> &'static [(Regex, &'static str)] {
    static R: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    R.get_or_init(|| {
        [
            (r"\bmigrate:(fresh|reset|refresh)\b", "danger.tables"),
            (r"\bdb:wipe\b", "danger.wipe"),
            (r"\bdown\b[^&|;]*(\s-v\b|--volumes|--rmi)", "danger.volumes"),
            (r"\brm\s+-[A-Za-z]*(r[A-Za-z]*f|f[A-Za-z]*r)", "danger.rm"),
            (
                r"\bgit\s+(clean\b|reset\s+--hard|push\s+[^&|;]*(--force|-f\b))",
                "danger.git",
            ),
            (
                r"\b(system|volume|image|container)\s+prune\b|\bvolume\s+rm\b",
                "danger.docker",
            ),
            (r"\b(dropdb|dropuser)\b", "danger.dropdb"),
            (
                r"\b(npm|pnpm|yarn|cargo|twine|poetry)\s+publish\b",
                "danger.publish",
            ),
        ]
        .into_iter()
        .map(|(p, k)| (Regex::new(p).expect("valid regex"), k))
        .collect()
    })
}

/// The translated reason for a danger key.
fn danger_text(key: &str) -> String {
    match key {
        "danger.tables" => tr!("danger.tables"),
        "danger.wipe" => tr!("danger.wipe"),
        "danger.volumes" => tr!("danger.volumes"),
        "danger.rm" => tr!("danger.rm"),
        "danger.git" => tr!("danger.git"),
        "danger.docker" => tr!("danger.docker"),
        "danger.dropdb" => tr!("danger.dropdb"),
        _ => tr!("danger.publish"),
    }
    .to_string()
}

/// Why `name` / `command` should be confirmed first, or `None`.
pub fn destructive(name: &str, command: &str) -> Option<String> {
    for (rx, why) in danger_commands() {
        if rx.is_match(command) {
            return Some(danger_text(why));
        }
    }
    let lower = name.to_lowercase();
    let mut hit: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|w| !w.is_empty() && DANGER_WORDS.contains(w))
        .collect();
    hit.sort();
    let w = *hit.first()?;
    Some(match w {
        "deploy" => tr!("danger.deploy").to_string(),
        "publish" | "release" => tr!("danger.publish").to_string(),
        _ => tr!("danger.word", name = name),
    })
}

// ---------------------------------------------------------------- detectors

mod cargo;
mod compose;
mod java;
mod node;
mod php;
mod python;
mod react;
mod tasks;

use cargo::detect_cargo;
use compose::detect_compose;
use java::detect_java;
use node::detect_node;
pub use node::expand_globs;
use php::detect_php;
use python::detect_python;
use tasks::{detect_just, detect_make, detect_task};

type Detector = fn(&mut Project, &[String]);
const DETECTORS: &[Detector] = &[
    detect_php,
    detect_node,
    detect_compose,
    detect_java,
    detect_cargo,
    detect_python,
    detect_make,
    detect_just,
    detect_task,
];

/// (repo root, branch, HEAD file) of the Git repository containing
/// `folder`. Reads `.git/HEAD` only.
pub fn git_info(folder: &str, stop: &str) -> Option<(String, Option<String>, String)> {
    let mut d = folder.to_string();
    loop {
        let dot = pj(&d, ".git");
        if exists(&dot) {
            let mut gitdir = dot.clone();
            if is_file(&dot) {
                let text = read_text(&dot).map(|t| (*t).clone()).unwrap_or_default();
                if let Some(rest) = text.trim().strip_prefix("gitdir:") {
                    gitdir = normpath(&pj(&d, rest.trim()));
                }
            }
            let head_path = pj(&gitdir, "HEAD");
            let head = read_text(&head_path)
                .map(|t| t.trim().to_string())
                .unwrap_or_default();
            let branch = if let Some(r) = head.strip_prefix("ref:") {
                Some(match head.strip_prefix("ref: refs/heads/") {
                    Some(b) => b.to_string(),
                    None => r.trim().to_string(),
                })
            } else if head.is_empty() {
                None
            } else {
                Some(tr!(
                    "header.detached",
                    commit = head.chars().take(7).collect::<String>()
                ))
            };
            return Some((d, branch, head_path));
        }
        if d == stop || d == "/" || d.is_empty() || dirname(&d) == d {
            return None;
        }
        d = dirname(&d);
    }
}

/// Everything about one project folder (`chain`: the folders from root up
/// to where the walk stops, for lockfiles and .nvmrc further up).
pub fn detect_project(root: &str, chain: &[String]) -> Project {
    detect_project_with(root, chain, &[])
}

/// Whether a section is switched off in the settings: `hidden` holds
/// section ids, and `routes` stands for every `routes-…` section.
pub fn is_hidden(section: &str, hidden: &[String]) -> bool {
    hidden.iter().any(|h| {
        section == h
            || section
                .strip_prefix(h.as_str())
                .is_some_and(|rest| rest.starts_with('-'))
    })
}

/// [`detect_project`] without the sections in `hidden` (see [`is_hidden`]).
pub fn detect_project_with(root: &str, chain: &[String], hidden: &[String]) -> Project {
    let mut p = Project::new(root);
    for det in DETECTORS {
        det(&mut p, chain);
    }
    p.sections.retain(|s| !is_hidden(&s.id, hidden));
    if is_hidden("containers", hidden) {
        p.containers = None;
    }
    let trimmed = root.trim_end_matches('/');
    p.name = match basename(trimmed) {
        "" => root.to_string(),
        n => n.to_string(),
    };
    p.count = p.sections.iter().map(|s| s.scripts.len()).sum();
    p.has_env = p.env_file.is_some() || is_file(&pj(root, ".env"));
    p.primary = PRIMARY_ORDER
        .iter()
        .find(|k| p.kinds.iter().any(|x| x == *k))
        .map(|k| k.to_string());
    match &p.primary {
        Some(kind) => {
            let (label, icon, tone) = kind_style(kind);
            p.primary_label = if kind == "node" {
                p.pm.clone().unwrap_or_else(|| "npm".into())
            } else {
                label.into()
            };
            p.primary_icon = icon.into();
            p.primary_tone = tone;
        }
        None => {
            p.primary_label = tr!("kind.project").into();
            p.primary_icon = "folder".into();
            p.primary_tone = Tone::Neutral;
        }
    }
    p
}

pub fn is_project_dir(d: &str) -> bool {
    manifests().any(|n| is_file(&pj(d, n)))
}

/// Projects containing `folder`, nearest first (at most 4). Walks up to
/// (not including) `home` or `/`, stops after the Git repository root and
/// at `stop`, and skips folders inside node_modules or vendor.
pub fn find_projects(folder: &str, stop: Option<&str>, home: &str) -> Vec<Project> {
    find_projects_with(folder, stop, home, &[])
}

/// [`find_projects`] without the sections in `hidden` (see [`is_hidden`]).
pub fn find_projects_with(
    folder: &str,
    stop: Option<&str>,
    home: &str,
    hidden: &[String],
) -> Vec<Project> {
    let home = normpath(home);
    let folder = normpath(folder);
    let stop = stop.map(normpath);
    let mut dirs: Vec<String> = Vec::new();
    let mut d = folder.clone();
    for _ in 0..64 {
        if d == home || dirname(&d) == d {
            break;
        }
        dirs.push(d.clone());
        if stop.as_deref() == Some(d.as_str()) || exists(&pj(&d, ".git")) {
            break;
        }
        d = dirname(&d);
    }
    let mut projects = Vec::new();
    for (i, d) in dirs.iter().enumerate() {
        if is_skipped(d) || !is_project_dir(d) {
            continue;
        }
        projects.push(detect_project_with(d, &dirs[i..], hidden));
        if projects.len() >= 4 {
            break;
        }
    }
    let git = git_info(&folder, stop.as_deref().unwrap_or(&home));
    for p in &mut projects {
        match &git {
            Some((repo, branch, head))
                if format!("{}/", p.root)
                    .starts_with(&format!("{}/", repo.trim_end_matches('/'))) =>
            {
                p.git_branch = branch.clone();
                p.git_root = Some(repo.clone());
                p.watch.push(head.clone());
            }
            _ => {
                p.git_branch = None;
                p.git_root = None;
            }
        }
    }
    projects
}

/// Files whose changes mean the detection must run again: every possible
/// manifest in the folders walked plus what detection read.
pub fn watch_list(
    folder: &str,
    projects: &[Project],
    stop: Option<&str>,
    home: &str,
) -> Vec<String> {
    let home = normpath(home);
    let stop = stop.map(normpath);
    let mut out: Vec<String> = Vec::new();
    let mut d = normpath(folder);
    for _ in 0..64 {
        if d == home || dirname(&d) == d {
            break;
        }
        out.extend(manifests().map(|n| pj(&d, n)));
        if stop.as_deref() == Some(d.as_str()) || exists(&pj(&d, ".git")) {
            break;
        }
        d = dirname(&d);
    }
    for p in projects {
        out.extend(p.watch.iter().cloned());
    }
    let mut seen = HashSet::new();
    out.retain(|x| seen.insert(x.clone()));
    out
}

/// (mtime, size) of each watched file (`None` = missing).
pub fn signature(paths: &[String]) -> Vec<Option<(i128, u64)>> {
    paths.iter().map(|p| stat(p)).collect()
}

pub fn chip_text(p: &Project) -> String {
    tr!("chip.scripts", count = p.count, label = p.primary_label)
}
