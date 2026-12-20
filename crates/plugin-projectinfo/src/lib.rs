//! Built-in Project Info plugin. PUBLIC API CONTRACT (used by the app):
//! `ProjectInfoPlugin::new()`.
//!
//! Detects the project the active pane is in (Laravel, Composer,
//! npm/pnpm/yarn/bun, Docker Compose, Cargo, Python, Make, just, Task; see
//! [`detect`]) and turns its scripts into one-click commands that run
//! visibly in Manta's terminal (`HostRequest::RunInTerminal`, `cd` to
//! the project root first). Path-bar chip, "Project" side panel, a script
//! picker sheet, a confirmation sheet for destructive scripts, recent runs
//! (`recent.json`) and ⌥⌘R to re-run the last one. A port of the former
//! Python plugin (`project-info`).
//!
//! Threads: trait methods only update the shared state and post messages.
//! A worker thread detects projects (file IO), sends the chips, saves
//! `recent.json` and polls the shown project's manifests once a second.

pub mod container;
pub mod detect;
pub mod i18n;
pub mod java;
mod panel;
pub mod parsers;
pub mod routes;
pub mod value;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use manta_core::VfsPath;
use manta_plugin::i18n::Lang;
use manta_plugin::protocol::Block;
use manta_plugin::{
    Chip, CommandContext, CommandSpec, HostRequest, PaneId, PaneState, PanelPlacement, PanelSpec,
    Plugin, PluginEvent, PluginHandle, PluginInfo, ToastLevel, Tone,
};
use serde::{Deserialize, Serialize};

use crate::detect::Project;
use crate::i18n::tr;

pub const PLUGIN_ID: &str = "manta.projectinfo";
/// The side panel.
pub const PANEL: &str = "project";
/// "Run Project Script…"
pub const PICKER: &str = "picker";
/// "Run Script" (destructive scripts ask first).
pub const CONFIRM: &str = "confirm";
/// "Address for Routes": the base URL of a project without `APP_URL`.
pub const URL_SHEET: &str = "url";
/// "Run Commands In": local, automatic or a container, per project.
pub const RUN_SHEET: &str = "runin";
/// The run-in choice "on this Mac" (in `Settings::run_in`).
pub const LOCAL: &str = "local";
/// How long a container status (`docker compose ps`) stays fresh.
const STATUS_TTL: Duration = Duration::from_secs(10);
pub const RECENT_FILE: &str = "recent.json";
/// The switched-off sections (Settings → Plugins → Project Info).
pub const SETTINGS_FILE: &str = "settings.json";
/// The settings: groups of what Project Info shows, each with its
/// options (section ids; `routes` stands for every route file,
/// `containers` for running commands in the project's container). A group
/// switched off hides all its options.
pub const GROUPS: &[(&str, &[&str])] = &[
    ("laravel", &["laravel", "artisan", "routes"]),
    ("composer", &["composer"]),
    ("javascript", &["node", "react-native", "devserver"]),
    ("java", &["maven", "gradle"]),
    ("python", &["python"]),
    ("rust", &["cargo"]),
    ("tasks", &["make", "just", "task"]),
    ("docker", &["compose", "containers"]),
];

/// The settings label of a group of [`GROUPS`].
fn group_label(id: &str) -> &'static str {
    match id {
        "laravel" => tr!("settings.group.laravel"),
        "composer" => tr!("settings.group.composer"),
        "javascript" => tr!("settings.group.javascript"),
        "java" => tr!("settings.group.java"),
        "python" => tr!("settings.group.python"),
        "rust" => tr!("settings.group.rust"),
        "tasks" => tr!("settings.group.tasks"),
        _ => tr!("settings.group.docker"),
    }
}

/// The settings label of an option of [`GROUPS`].
fn option_label(id: &str) -> &'static str {
    match id {
        "laravel" => tr!("settings.laravel"),
        "artisan" => tr!("settings.artisan"),
        "routes" => tr!("settings.routes"),
        "composer" => tr!("settings.composer"),
        "node" => tr!("settings.node"),
        "react-native" => tr!("settings.react_native"),
        "devserver" => tr!("settings.devserver"),
        "maven" => tr!("settings.maven"),
        "gradle" => tr!("settings.gradle"),
        "compose" => tr!("settings.compose"),
        "containers" => tr!("settings.containers"),
        "cargo" => tr!("settings.cargo"),
        "python" => tr!("settings.python"),
        "make" => tr!("settings.make"),
        "just" => tr!("settings.just"),
        _ => tr!("settings.task"),
    }
}

/// What `settings.json` holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Section ids not shown (see [`detect::is_hidden`]).
    #[serde(default)]
    pub hidden: Vec<String>,
    /// Groups of [`GROUPS`] switched off (their options keep their own
    /// choice for when the group is on again).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups_off: Vec<String>,
    /// Project root → the address its routes open below, for projects
    /// whose `.env` has no `APP_URL` (which wins when present).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub urls: BTreeMap<String, String>,
    /// Project root → where its commands run: "local" or a service name
    /// (no entry: automatic, see [`container::Containers::auto`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub run_in: BTreeMap<String, String>,
    /// Project root → where npm & Co. run: "local" or a service name (no
    /// entry: a Node container if there is one).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub node_in: BTreeMap<String, String>,
}

/// Where the commands of `p` run (its containers and the saved choice).
pub fn target_of(st: &Inner, p: &Project) -> container::Target {
    p.containers
        .as_ref()
        .map(|c| {
            c.target(
                st.settings.run_in.get(&p.root).map(String::as_str),
                st.settings.node_in.get(&p.root).map(String::as_str),
            )
        })
        .unwrap_or(container::Target::Local)
}

/// "container app", "Sail", "this Mac" — for the panel and the sheet.
pub fn target_label(t: &container::Target) -> String {
    match t {
        container::Target::Local => tr!("runin.local").into(),
        container::Target::Sail => "Laravel Sail".into(),
        container::Target::Compose {
            php: Some(p),
            node: Some(n),
        } if p.name != n.name => tr!("target.compose_node", service = p.name, node = n.name),
        container::Target::Compose { php, node } => tr!(
            "target.compose",
            service = php
                .as_ref()
                .or(node.as_ref())
                .map_or("", |s| s.name.as_str())
        ),
    }
}

/// The "Assign Main Container" sheet being edited.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunEdit {
    pub root: String,
    pub name: String,
    /// "", "local" or a service (see [`Settings::run_in`]).
    pub main: String,
    /// "", "local" or a service (see [`Settings::node_in`]).
    pub node: String,
}

/// What a container check found for a project.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// The running services.
    Running(Vec<String>),
    /// `docker` isn't installed or answered with an error (Docker Desktop
    /// not started …).
    NoDocker,
}

/// A route address as typed: `http(s)://host…` without a trailing slash,
/// `None` if it isn't one.
pub fn clean_url(text: &str) -> Option<String> {
    let t = text.trim().trim_end_matches('/');
    let rest = t
        .strip_prefix("http://")
        .or_else(|| t.strip_prefix("https://"))?;
    (!rest.is_empty() && !rest.contains(char::is_whitespace)).then(|| t.to_string())
}

impl Settings {
    /// Every option not shown: the ones switched off and those of groups
    /// switched off.
    pub fn effective_hidden(&self) -> Vec<String> {
        let mut out = self.hidden.clone();
        for (g, opts) in GROUPS {
            if self.groups_off.iter().any(|o| o == g) {
                out.extend(opts.iter().map(|o| o.to_string()));
            }
        }
        out
    }

    pub fn load(dir: &std::path::Path) -> Settings {
        std::fs::read_to_string(dir.join(SETTINGS_FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn save(&self, dir: &std::path::Path) {
        let Ok(json) = serde_json::to_string_pretty(self) else {
            return;
        };
        let tmp = dir.join("settings.json.tmp");
        let r = std::fs::create_dir_all(dir)
            .and_then(|_| std::fs::write(&tmp, json))
            .and_then(|_| std::fs::rename(&tmp, dir.join(SETTINGS_FILE)));
        if let Err(e) = r {
            log::warn!("can't save settings.json: {e}");
        }
    }
}
/// Recent runs kept per project.
pub const RECENT_MAX: usize = 5;
const POLL: Duration = Duration::from_secs(1);
/// Inside panel action strings (paths may contain ':').
pub const SEP: char = '\t';

/// One run of a script, as kept in `recent.json` (same format as the
/// Python plugin's).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub danger: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts: Option<f64>,
}

/// What was detected for a pane.
#[derive(Debug, Clone, Default)]
pub struct Det {
    pub folder: Option<String>,
    pub projects: Vec<Project>,
    pub watch: Vec<String>,
    pub sig: Vec<Option<(i128, u64)>>,
    /// A pane that isn't a local folder.
    pub remote: bool,
}

#[derive(Default)]
pub struct Inner {
    pub data_dir: PathBuf,
    pub home: String,
    pub panes: std::collections::BTreeMap<PaneId, PaneState>,
    pub active: Option<PaneId>,
    pub det: BTreeMap<PaneId, Det>,
    /// project root → runs, newest first.
    pub recent: BTreeMap<String, Vec<Run>>,
    /// A destructive run waiting for the confirm sheet.
    pub pending: Option<(Run, PaneId)>,
    /// Exactly one manifest is selected in the active pane.
    pub show_scripts: bool,
    pub settings: Settings,
    /// The address sheet: (project root, project name, text being typed).
    pub url_edit: Option<(String, String, String)>,
    /// The run-in sheet: (project root, project name, choice).
    pub run_edit: Option<RunEdit>,
    /// Project root → (checked at, container status).
    pub status: BTreeMap<String, (std::time::Instant, Status)>,
    /// Project roots whose container check is running.
    checking: std::collections::BTreeSet<String>,
    chip_sig: BTreeMap<PaneId, String>,
}

impl Inner {
    fn active_pane(&self) -> PaneId {
        self.active.unwrap_or(PaneId::Left)
    }

    pub fn projects_of(&self, pane: PaneId) -> &[Project] {
        self.det
            .get(&pane)
            .map(|d| d.projects.as_slice())
            .unwrap_or(&[])
    }

    /// The detected project with this root (any pane).
    pub fn find_project(&self, root: &str) -> Option<&Project> {
        self.det
            .values()
            .flat_map(|d| d.projects.iter())
            .find(|p| p.root == root)
    }
}

pub struct SharedState {
    inner: Mutex<Inner>,
    handle: Mutex<Option<PluginHandle>>,
    lang: AtomicU8,
}

/// Resets the thread's language when dropped.
struct LangGuard(Option<Lang>);

impl Drop for LangGuard {
    fn drop(&mut self) {
        manta_plugin::i18n::set_thread_lang(self.0);
    }
}

impl SharedState {
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set_lang(&self, l: Lang) {
        self.lang.store(l as u8, Ordering::Relaxed);
    }

    fn ui_lang(&self) -> LangGuard {
        let l = Lang::from_index(self.lang.load(Ordering::Relaxed));
        let prev = manta_plugin::i18n::thread_lang();
        manta_plugin::i18n::set_thread_lang(Some(l));
        LangGuard(prev)
    }

    fn send(&self, req: HostRequest) {
        if let Some(h) = self
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            h.send(req);
        }
    }

    fn toast(&self, level: ToastLevel, text: String) {
        self.send(HostRequest::Toast { level, text });
    }

    fn repaint(&self) {
        if let Some(h) = self
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            h.request_repaint();
        }
    }
}

enum Msg {
    LoadRecent,
    /// A pane changed; detect again if its folder changed (or `force`).
    Pane {
        state: PaneState,
        force: bool,
    },
    /// The active pane changed: detect it again.
    Active(PaneId),
    Selection,
    /// The language changed: detection holds translated texts.
    Locale,
    /// Sections were switched on or off: detect every pane again.
    Settings,
    SaveRecent,
}

pub struct ProjectInfoPlugin {
    shared: Arc<SharedState>,
    tx: Option<Sender<Msg>>,
    home: Option<String>,
}

impl Default for ProjectInfoPlugin {
    fn default() -> Self {
        Self::new()
    }
}

fn now_ts() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

impl ProjectInfoPlugin {
    pub fn new() -> Self {
        ProjectInfoPlugin {
            shared: Arc::new(SharedState {
                inner: Mutex::new(Inner::default()),
                handle: Mutex::new(None),
                lang: AtomicU8::new(0),
            }),
            tx: None,
            home: None,
        }
    }

    /// Treat `home` as the home folder (the walk up stops there).
    pub fn with_home(mut self, home: &str) -> Self {
        self.home = Some(home.to_string());
        self
    }

    /// The shared state (tests and renders).
    #[doc(hidden)]
    pub fn shared(&self) -> Arc<SharedState> {
        self.shared.clone()
    }

    fn post(&self, m: Msg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(m);
        }
    }

    fn remember(&self, state: &PaneState) -> Option<PaneState> {
        let mut st = self.shared.lock();
        let old = st.panes.insert(state.pane, state.clone());
        if state.active {
            st.active = Some(state.pane);
        }
        old
    }

    fn pane_changed(&self, state: &PaneState, force: bool) {
        let old = self.remember(state);
        let changed = old.is_none_or(|o| o.local_path != state.local_path || o.path != state.path);
        if force || changed {
            self.post(Msg::Pane {
                state: state.clone(),
                force: true,
            });
        } else {
            self.post(Msg::Selection);
        }
    }

    fn open(&self, panel: &str, open: bool) {
        self.shared.send(HostRequest::SetPanelOpen {
            panel: panel.into(),
            pane: None,
            open,
        });
    }

    /// Run now, or ask first in the confirm sheet if it is destructive.
    fn request_run(&self, run: Run, pane: PaneId) {
        if run.danger.is_none() {
            self.start(run, pane);
            return;
        }
        self.shared.lock().pending = Some((run, pane));
        self.open(CONFIRM, true);
    }

    fn start(&self, run: Run, pane: PaneId) {
        self.shared.send(HostRequest::RunInTerminal {
            pane: Some(pane),
            command: run.command.clone(),
            cwd: Some(VfsPath::new(&run.cwd)),
        });
        remember_run(&mut self.shared.lock(), run);
        self.post(Msg::SaveRecent);
        self.shared.repaint();
    }

    /// The "Assign Main Container" sheet: the main (PHP) and the Node
    /// container, each automatic, on this Mac or a service.
    fn run_sheet(&mut self, ui: &mut egui::Ui) {
        let Some(mut e) = self.shared.lock().run_edit.clone() else {
            self.open(RUN_SHEET, false);
            return;
        };
        let containers = self
            .shared
            .lock()
            .find_project(&e.root)
            .and_then(|p| p.containers.clone())
            .unwrap_or_default();
        let services: Vec<container::Service> = containers.runnable().cloned().collect();
        let auto_main = containers
            .php_service()
            .map(|s| s.name.clone())
            .filter(|_| !containers.sail)
            .unwrap_or_else(|| {
                if containers.sail {
                    "Laravel Sail".into()
                } else {
                    tr!("runin.local").into()
                }
            });
        let auto_node = containers
            .node_service()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| tr!("runin.local").into());
        let mut done: Option<bool> = None;
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // Buttons pinned to the bottom; the lists scroll above them.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(tr!("btn.save")).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
                            done = Some(true);
                        }
                        if ui.button(tr!("btn.cancel")).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            done = Some(false);
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(tr!("runin.intro", name = e.name));
                                ui.add_space(10.0);
                                let choices =
                                    |ui: &mut egui::Ui, value: &mut String, auto: &str| {
                                        ui.radio_value(
                                            value,
                                            String::new(),
                                            tr!("runin.auto", target = auto),
                                        );
                                        ui.radio_value(
                                            value,
                                            LOCAL.to_string(),
                                            tr!("runin.local"),
                                        );
                                        for svc in &services {
                                            ui.radio_value(
                                                value,
                                                svc.name.clone(),
                                                tr!(
                                                    "runin.service",
                                                    service = svc.name,
                                                    dir = svc.dir
                                                ),
                                            );
                                        }
                                    };
                                // Main and Node container side by side.
                                ui.columns(2, |cols| {
                                    cols[0].strong(tr!("runin.main"));
                                    cols[0]
                                        .label(egui::RichText::new(tr!("runin.main_note")).weak());
                                    cols[0].add_space(4.0);
                                    choices(&mut cols[0], &mut e.main, &auto_main);
                                    cols[1].strong(tr!("runin.node"));
                                    cols[1]
                                        .label(egui::RichText::new(tr!("runin.node_note")).weak());
                                    cols[1].add_space(4.0);
                                    choices(&mut cols[1], &mut e.node, &auto_node);
                                });
                                ui.add_space(12.0);
                                ui.label(egui::RichText::new(tr!("runin.note")).weak());
                            });
                    });
                });
            });
        match done {
            None => self.shared.lock().run_edit = Some(e),
            Some(save) => {
                let saved = {
                    let mut st = self.shared.lock();
                    st.run_edit = None;
                    if save {
                        let settings = &mut st.settings;
                        for (map, value) in [
                            (&mut settings.run_in, &e.main),
                            (&mut settings.node_in, &e.node),
                        ] {
                            if value.is_empty() {
                                map.remove(&e.root);
                            } else {
                                map.insert(e.root.clone(), value.clone());
                            }
                        }
                        st.status.remove(&e.root);
                        Some((st.data_dir.clone(), st.settings.clone()))
                    } else {
                        None
                    }
                };
                if let Some((dir, s)) = saved {
                    if !dir.as_os_str().is_empty() {
                        s.save(&dir);
                    }
                }
                self.open(RUN_SHEET, false);
                self.shared.repaint();
            }
        }
    }

    /// The "Address for Routes" sheet.
    fn url_sheet(&mut self, ui: &mut egui::Ui) {
        let Some((root, name, mut text)) = self.shared.lock().url_edit.clone() else {
            self.open(URL_SHEET, false);
            return;
        };
        ui.label(tr!("url.intro", name = name));
        ui.add_space(6.0);
        let edit = ui.add(
            egui::TextEdit::singleline(&mut text)
                .hint_text(tr!("url.hint"))
                .desired_width(f32::INFINITY),
        );
        if !edit.has_focus() && text.is_empty() {
            edit.request_focus();
        }
        let url = clean_url(&text);
        if !text.trim().is_empty() && url.is_none() {
            ui.colored_label(ui.visuals().warn_fg_color, tr!("url.invalid"));
        } else {
            ui.label(egui::RichText::new(tr!("url.note")).weak());
        }
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let saved = self.shared.lock().settings.urls.contains_key(&root);
        ui.add_space(8.0);
        let mut done: Option<Option<Option<String>>> = None;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(url.is_some(), egui::Button::new(tr!("btn.save")))
                .clicked()
                || (enter && url.is_some())
            {
                done = Some(Some(url.clone()));
            }
            if saved && ui.button(tr!("btn.remove")).clicked() {
                done = Some(Some(None));
            }
            if ui.button(tr!("btn.cancel")).clicked()
                || ui.input(|i| i.key_pressed(egui::Key::Escape))
            {
                done = Some(None);
            }
        });
        match done {
            None => {
                if let Some(e) = self.shared.lock().url_edit.as_mut() {
                    e.2 = text;
                }
            }
            Some(change) => {
                let dir = {
                    let mut st = self.shared.lock();
                    st.url_edit = None;
                    match &change {
                        Some(Some(u)) => {
                            st.settings.urls.insert(root.clone(), u.clone());
                        }
                        Some(None) => {
                            st.settings.urls.remove(&root);
                        }
                        None => {}
                    }
                    (change.is_some()).then(|| (st.data_dir.clone(), st.settings.clone()))
                };
                if let Some((dir, s)) = dir {
                    if !dir.as_os_str().is_empty() {
                        s.save(&dir);
                    }
                }
                self.open(URL_SHEET, false);
                self.shared.repaint();
            }
        }
    }

    fn run_key(&self, root: &str, key: &str, pane: PaneId) {
        let run = {
            let st = self.shared.lock();
            st.find_project(root).and_then(|p| {
                let target = target_of(&st, p);
                p.find_script(key).map(|sc| run_for(p, sc, &target))
            })
        };
        match run {
            Some(r) => self.request_run(r, pane),
            None => self
                .shared
                .toast(ToastLevel::Warning, tr!("toast.script_gone").into()),
        }
    }

    fn run_recent(&self, root: &str, index: usize, pane: PaneId) {
        let run = self
            .shared
            .lock()
            .recent
            .get(root)
            .and_then(|l| l.get(index))
            .cloned();
        if let Some(mut r) = run {
            r.ts = None;
            self.request_run(r, pane);
        }
    }

    /// The newest run of the pane's project (or a project it is in).
    fn rerun_last(&self, pane: PaneId) {
        let (best, first_name) = {
            let st = self.shared.lock();
            let projects = st.projects_of(pane);
            let mut best: Option<Run> = None;
            for p in projects {
                if let Some(r) = st.recent.get(&p.root).and_then(|l| l.first()) {
                    if best
                        .as_ref()
                        .is_none_or(|b| r.ts.unwrap_or(0.0) > b.ts.unwrap_or(0.0))
                    {
                        best = Some(r.clone());
                    }
                }
            }
            (best, projects.first().map(|p| p.name.clone()))
        };
        match (best, first_name) {
            (Some(mut r), _) => {
                r.ts = None;
                self.request_run(r, pane);
            }
            (None, Some(name)) => self
                .shared
                .toast(ToastLevel::Info, tr!("toast.nothing_run", name = name)),
            (None, None) => self
                .shared
                .toast(ToastLevel::Info, tr!("toast.no_project").into()),
        }
    }
}

fn run_for(p: &Project, sc: &detect::Script, target: &container::Target) -> Run {
    Run {
        title: sc.name.clone(),
        section: p
            .sections
            .iter()
            .find(|s| s.id == sc.section)
            .map(|s| s.title.clone())
            .unwrap_or_else(|| sc.section.clone()),
        command: container::wrap(&sc.command, target),
        cwd: p.root.clone(),
        danger: sc.danger.clone(),
        ts: None,
    }
}

fn remember_run(st: &mut Inner, run: Run) {
    let list = st.recent.entry(run.cwd.clone()).or_default();
    list.retain(|r| r.command != run.command);
    list.insert(
        0,
        Run {
            ts: Some(now_ts()),
            ..run
        },
    );
    list.truncate(RECENT_MAX);
    if st.recent.len() > 200 {
        // Forget the projects used longest ago.
        let mut all: Vec<(String, Vec<Run>)> = std::mem::take(&mut st.recent).into_iter().collect();
        let newest = |l: &Vec<Run>| l.iter().filter_map(|r| r.ts).fold(0.0, f64::max);
        all.sort_by(|a, b| newest(&b.1).total_cmp(&newest(&a.1)));
        all.truncate(200);
        st.recent = all.into_iter().collect();
    }
}

impl Plugin for ProjectInfoPlugin {
    fn info(&self) -> PluginInfo {
        PluginInfo {
            id: PLUGIN_ID.into(),
            name: tr!("plugin.name").into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: tr!("plugin.description").into(),
            author: "Manta".into(),
            builtin: true,
        }
    }

    fn enable(&mut self, handle: PluginHandle) {
        self.shared.set_lang(manta_plugin::i18n::lang());
        let home = self
            .home
            .clone()
            .or_else(|| {
                std::env::var("MANTA_PROJECT_INFO_HOME")
                    .ok()
                    .filter(|h| !h.is_empty())
            })
            .or_else(|| std::env::var("HOME").ok().filter(|h| !h.is_empty()))
            // Windows has no HOME: the profile folder, as panes name it.
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .filter(|h| !h.is_empty())
                    .map(|h| VfsPath::from_local(std::path::Path::new(&h)).to_string())
            })
            .unwrap_or_default();
        {
            let mut st = self.shared.lock();
            st.data_dir = handle.data_dir().clone();
            st.settings = Settings::load(&st.data_dir);
            st.home = home;
            st.chip_sig.clear();
        }
        *self.shared.handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
        let (tx, rx) = mpsc::channel();
        let shared = self.shared.clone();
        let _ = std::thread::Builder::new()
            .name("pi-worker".into())
            .spawn(move || worker(&shared, &rx));
        let _ = tx.send(Msg::LoadRecent);
        self.tx = Some(tx);
    }

    fn disable(&mut self) {
        self.tx = None;
        *self.shared.handle.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let mut st = self.shared.lock();
        st.det.clear();
        st.pending = None;
    }

    fn on_event(&mut self, event: &PluginEvent) {
        match event {
            PluginEvent::DirectoryChanged(s) => self.pane_changed(s, false),
            PluginEvent::ListingRefreshed(s) => self.pane_changed(s, true),
            PluginEvent::SelectionChanged(s) => {
                self.remember(s);
                self.post(Msg::Selection);
            }
            PluginEvent::ActivePaneChanged(p) => {
                {
                    let mut st = self.shared.lock();
                    st.active = Some(*p);
                    for s in st.panes.values_mut() {
                        s.active = s.pane == *p;
                    }
                }
                self.post(Msg::Active(*p));
            }
            PluginEvent::LocaleChanged(code) => {
                self.shared.set_lang(Lang::from_code(code));
                self.post(Msg::Locale);
            }
            PluginEvent::PaneClosed(p) => {
                let mut st = self.shared.lock();
                st.panes.remove(p);
                st.det.remove(p);
                st.chip_sig.remove(p);
            }
            _ => {}
        }
    }

    fn commands(&self) -> Vec<CommandSpec> {
        let mut v = vec![
            CommandSpec {
                id: "run".into(),
                title: tr!("cmd.run").into(),
                shortcut: None,
                context: CommandContext::Palette,
            },
            CommandSpec {
                id: "panel".into(),
                title: tr!("cmd.panel").into(),
                shortcut: None,
                context: CommandContext::Palette,
            },
            CommandSpec {
                id: "rerun".into(),
                title: tr!("cmd.rerun").into(),
                shortcut: Some("⌥⌘R".into()),
                context: CommandContext::Palette,
            },
        ];
        if self.shared.lock().show_scripts {
            v.push(CommandSpec {
                id: "show-scripts".into(),
                title: tr!("cmd.show_scripts").into(),
                shortcut: None,
                context: CommandContext::FileContextMenu,
            });
        }
        v
    }

    fn run_command(&mut self, id: &str, pane: &PaneState) {
        self.pane_changed(pane, false);
        match id {
            "run" => self.open(PICKER, true),
            "panel" | "show-scripts" => self.open(PANEL, true),
            "toggle" => self.shared.send(HostRequest::TogglePanel {
                panel: PANEL.into(),
                pane: None,
            }),
            "rerun" => self.rerun_last(pane.pane),
            _ => {}
        }
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![
            PanelSpec {
                id: PANEL.into(),
                title: tr!("panel.project").into(),
                placement: PanelPlacement::RightSidebar,
                default_open: false,
            },
            PanelSpec {
                id: PICKER.into(),
                title: tr!("panel.picker").into(),
                placement: PanelPlacement::Modal,
                default_open: false,
            },
            PanelSpec {
                id: CONFIRM.into(),
                title: tr!("panel.confirm").into(),
                placement: PanelPlacement::Modal,
                default_open: false,
            },
            PanelSpec {
                id: RUN_SHEET.into(),
                title: tr!("panel.runin").into(),
                placement: PanelPlacement::Modal,
                default_open: false,
            },
            PanelSpec {
                id: URL_SHEET.into(),
                title: tr!("panel.url").into(),
                placement: PanelPlacement::Modal,
                default_open: false,
            },
        ]
    }

    fn panel_size(&self, panel: &str) -> Option<[f32; 2]> {
        match panel {
            PICKER => Some([540.0, 620.0]),
            CONFIRM => Some([440.0, 200.0]),
            URL_SHEET => Some([460.0, 230.0]),
            // Two lists of every service: tall (the host fits it to the
            // window; the sheet scrolls when it still doesn't fit).
            RUN_SHEET => Some([600.0, 460.0]),
            _ => None,
        }
    }

    fn panel_blocks(&self, panel: &str, _pane: Option<PaneId>) -> Option<Arc<Vec<Block>>> {
        let st = self.shared.lock();
        let blocks = match panel {
            PANEL => panel::panel_blocks(&st),
            PICKER => panel::picker_blocks(&st),
            CONFIRM => panel::confirm_blocks(&st),
            _ => return None,
        };
        Some(Arc::new(blocks))
    }

    fn panel_action(&mut self, panel: &str, action: &str, state: &PaneState) {
        let pane = state.pane;
        if panel == CONFIRM {
            let pending = self.shared.lock().pending.take();
            self.open(CONFIRM, false);
            if let (Some((run, p)), "confirm") = (pending, action) {
                self.start(run, p);
            }
            return;
        }
        if panel == PICKER {
            self.open(PICKER, false);
            if action == "close" {
                return;
            }
        }
        let parts: Vec<&str> = action.split(SEP).collect();
        match parts.as_slice() {
            ["run", root, key] => self.run_key(root, key, pane),
            ["recent", root, i] => {
                if let Ok(i) = i.parse() {
                    self.run_recent(root, i, pane);
                }
            }
            ["open", kind, root] => open_thing(&self.shared, kind, root),
            ["url", url] => {
                spawn(&self.shared, open_argv(url), url.to_string());
            }
            ["edit", file, line] => edit_at(&self.shared, file, line),
            ["up", root] => {
                let run = {
                    let st = self.shared.lock();
                    st.find_project(root).and_then(|p| {
                        container::up_command(&target_of(&st, p)).map(|cmd| Run {
                            title: cmd.to_string(),
                            section: tr!("section.containers").into(),
                            command: cmd.into(),
                            cwd: p.root.clone(),
                            danger: None,
                            ts: None,
                        })
                    })
                };
                if let Some(r) = run {
                    self.shared.lock().status.remove(*root);
                    self.start(r, pane);
                }
            }
            ["runin", root] => {
                {
                    let mut st = self.shared.lock();
                    let name = st
                        .find_project(root)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| detect::basename(root).to_string());
                    st.run_edit = Some(RunEdit {
                        root: root.to_string(),
                        name,
                        main: st.settings.run_in.get(*root).cloned().unwrap_or_default(),
                        node: st.settings.node_in.get(*root).cloned().unwrap_or_default(),
                    });
                }
                self.open(RUN_SHEET, true);
            }
            ["seturl", root] => {
                {
                    let mut st = self.shared.lock();
                    let name = st
                        .find_project(root)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| detect::basename(root).to_string());
                    let text = st.settings.urls.get(*root).cloned().unwrap_or_default();
                    st.url_edit = Some((root.to_string(), name, text));
                }
                self.open(URL_SHEET, true);
            }
            ["goto", path] => self.shared.send(HostRequest::Navigate {
                pane,
                path: VfsPath::new(path),
            }),
            _ => {}
        }
    }

    fn panel_ui(&mut self, panel: &str, _pane: &PaneState, ui: &mut egui::Ui) {
        match panel {
            // The host clips a native sheet to its size: scroll instead.
            // The sheet scrolls its lists itself (its buttons stay put).
            RUN_SHEET => self.run_sheet(ui),
            URL_SHEET => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.url_sheet(ui);
                            });
                    });
            }
            _ => {}
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let before = self.shared.lock().settings.clone();
        let mut s = before.clone();
        ui.label(tr!("settings.intro"));
        ui.add_space(4.0);
        for (group, options) in GROUPS {
            let mut on = !s.groups_off.iter().any(|g| g == group);
            if ui
                .checkbox(&mut on, egui::RichText::new(group_label(group)).strong())
                .changed()
            {
                s.groups_off.retain(|g| g != group);
                if !on {
                    s.groups_off.push(group.to_string());
                }
            }
            // A group with one option is that option.
            if options.len() < 2 {
                continue;
            }
            ui.indent(*group, |ui| {
                ui.add_enabled_ui(on, |ui| {
                    for id in *options {
                        let mut shown = !s.hidden.iter().any(|h| h == id);
                        if ui.checkbox(&mut shown, option_label(id)).changed() {
                            s.hidden.retain(|h| h != id);
                            if !shown {
                                s.hidden.push(id.to_string());
                            }
                        }
                    }
                });
            });
        }
        if !s.urls.is_empty() {
            ui.add_space(4.0);
            ui.strong(tr!("settings.urls"));
            let home = self.shared.lock().home.clone();
            let mut gone = None;
            for (root, url) in &s.urls {
                ui.horizontal(|ui| {
                    ui.label(format!("{}  →  {url}", detect::short_path(root, &home, 50)));
                    if ui.small_button(tr!("btn.remove")).clicked() {
                        gone = Some(root.clone());
                    }
                });
            }
            if let Some(g) = gone {
                s.urls.remove(&g);
            }
        }
        if s != before {
            let dir = {
                let mut st = self.shared.lock();
                st.settings = s.clone();
                st.data_dir.clone()
            };
            if !dir.as_os_str().is_empty() {
                s.save(&dir);
            }
            self.post(Msg::Settings);
        }
        true
    }
}

// --------------------------------------------------------------- worker

fn worker(shared: &Arc<SharedState>, rx: &Receiver<Msg>) {
    loop {
        let msg = match rx.recv_timeout(POLL) {
            Ok(m) => Some(m),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let _lang = shared.ui_lang();
        let mut msgs: Vec<Msg> = msg.into_iter().collect();
        msgs.extend(rx.try_iter());
        if msgs.is_empty() {
            check_containers(shared);
            watch(shared);
            continue;
        }
        let mut detect_panes: BTreeMap<PaneId, bool> = BTreeMap::new();
        let mut selection = false;
        let mut save = false;
        for m in msgs {
            match m {
                Msg::LoadRecent => load_recent(shared),
                Msg::Pane { state, force } => *detect_panes.entry(state.pane).or_default() |= force,
                Msg::Active(p) => {
                    detect_panes.insert(p, true);
                }
                Msg::Selection => selection = true,
                Msg::Locale | Msg::Settings => {
                    let mut st = shared.lock();
                    st.chip_sig.clear();
                    detect_panes = st.panes.keys().map(|p| (*p, true)).collect();
                }
                Msg::SaveRecent => save = true,
            }
        }
        for (pane, _) in detect_panes.iter().filter(|(_, d)| **d) {
            detect(shared, *pane);
        }
        if selection || detect_panes.values().any(|d| *d) {
            update_show_scripts(shared);
        }
        if save {
            save_recent(shared);
        }
        shared.repaint();
    }
}

fn load_recent(shared: &SharedState) {
    let path = shared.lock().data_dir.join(RECENT_FILE);
    let mut recent = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(serde_json::Value::Object(m)) = serde_json::from_str::<serde_json::Value>(&text) {
            for (k, v) in m {
                if let serde_json::Value::Array(items) = v {
                    let runs: Vec<Run> = items
                        .into_iter()
                        .filter_map(|i| serde_json::from_value(i).ok())
                        .collect();
                    recent.insert(k, runs);
                }
            }
        }
    }
    shared.lock().recent = recent;
}

fn save_recent(shared: &SharedState) {
    let (dir, json) = {
        let st = shared.lock();
        (
            st.data_dir.clone(),
            serde_json::to_string_pretty(&st.recent),
        )
    };
    let Ok(json) = json else { return };
    let path = dir.join(RECENT_FILE);
    let tmp = dir.join("recent.json.tmp");
    let r = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&tmp, json))
        .and_then(|_| std::fs::rename(&tmp, &path));
    if let Err(e) = r {
        log::warn!("can't save recent.json: {e}");
    }
}

/// (Re)detect the projects of a pane's folder, then its chips.
fn detect(shared: &SharedState, pane: PaneId) {
    let (state, home, hidden) = {
        let st = shared.lock();
        (
            st.panes.get(&pane).cloned(),
            st.home.clone(),
            st.settings.effective_hidden(),
        )
    };
    let folder = state
        .as_ref()
        .and_then(|s| s.local_path.as_ref())
        // As panes name it (`/`-separated on every system), which is what
        // the detection works with.
        .map(|p| manta_core::VfsPath::from_local(p).to_string());
    let det = match &folder {
        None => Det {
            remote: state.is_some(),
            ..Det::default()
        },
        Some(f) => {
            let projects = detect::find_projects_with(f, None, &home, &hidden);
            let watch = detect::watch_list(f, &projects, None, &home);
            let sig = detect::signature(&watch);
            Det {
                folder: Some(f.clone()),
                projects,
                watch,
                sig,
                remote: false,
            }
        }
    };
    shared.lock().det.insert(pane, det);
    update_chips(shared, pane);
}

/// Detect again when a manifest of the shown project changed.
/// `docker`: from PATH or the usual places (Docker Desktop, OrbStack,
/// Homebrew; a GUI app has a short PATH).
fn find_docker() -> Option<String> {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let extra = [
        "/usr/local/bin".to_string(),
        "/opt/homebrew/bin".to_string(),
        format!("{home}/.docker/bin"),
        format!("{home}/.orbstack/bin"),
        "/Applications/Docker.app/Contents/Resources/bin".to_string(),
    ];
    let name = if cfg!(windows) {
        "docker.exe"
    } else {
        "docker"
    };
    std::env::split_paths(&path)
        .map(|d| d.to_string_lossy().into_owned())
        .chain(extra)
        .filter(|d| !d.is_empty())
        .map(|d| std::path::Path::new(&d).join(name))
        .find(|c| c.is_file() && is_executable(c))
        .map(|c| c.to_string_lossy().into_owned())
}

/// Check the containers of the shown project (at most every
/// [`STATUS_TTL`]): `docker compose ps`, which reads the compose file and
/// asks Docker; nothing of the project runs.
fn check_containers(shared: &Arc<SharedState>) {
    let root = {
        let mut st = shared.lock();
        let Some(p) = st
            .det
            .get(&st.active_pane())
            .and_then(|d| d.projects.first())
        else {
            return;
        };
        if target_of(&st, p) == container::Target::Local {
            return;
        }
        if st.checking.contains(&p.root)
            || st
                .status
                .get(&p.root)
                .is_some_and(|(at, _)| at.elapsed() < STATUS_TTL)
        {
            return;
        }
        let root = p.root.clone();
        st.checking.insert(root.clone());
        root
    };
    // Docker can take seconds to answer (or hang while it starts): on its
    // own thread, so watching the project's files never waits for it.
    let shared = shared.clone();
    let _ = std::thread::Builder::new()
        .name("pi-docker".into())
        .spawn(move || {
            let status = docker_status(&root);
            let changed = {
                let mut st = shared.lock();
                st.checking.remove(&root);
                let old = st
                    .status
                    .insert(root, (std::time::Instant::now(), status.clone()));
                old.map(|(_, s)| s) != Some(status)
            };
            if changed {
                shared.repaint();
            }
        });
}

/// What `docker compose ps` says about the project in `root`.
fn docker_status(root: &str) -> Status {
    match find_docker() {
        None => Status::NoDocker,
        Some(docker) => {
            let out = run_with_timeout(
                manta_core::process::NoWindow::no_window(&mut std::process::Command::new(docker))
                    .args(["compose", "ps", "--format", "json"])
                    .current_dir(detect::local(root)),
                Duration::from_secs(5),
            );
            match out {
                Some(o) if o.status.success() => Status::Running(container::running_services(
                    &String::from_utf8_lossy(&o.stdout),
                )),
                _ => Status::NoDocker,
            }
        }
    }
}

/// Run `cmd` and collect its output; `None` if it can't start or takes
/// longer than `limit` (then it is killed).
fn run_with_timeout(
    cmd: &mut std::process::Command,
    limit: Duration,
) -> Option<std::process::Output> {
    let mut child = cmd
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().ok(),
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn watch(shared: &SharedState) {
    let (pane, watch, sig) = {
        let st = shared.lock();
        let pane = st.active_pane();
        match st.det.get(&pane) {
            Some(d) if d.folder.is_some() => (pane, d.watch.clone(), d.sig.clone()),
            _ => return,
        }
    };
    if detect::signature(&watch) != sig {
        log::info!("project files changed, detecting again");
        detect(shared, pane);
        update_show_scripts(shared);
        shared.repaint();
    }
}

fn update_chips(shared: &SharedState, pane: PaneId) {
    let (state, chips) = {
        let st = shared.lock();
        let Some(state) = st.panes.get(&pane).cloned() else {
            return;
        };
        let mut chips = Vec::new();
        if let Some(p) = st.det.get(&pane).and_then(|d| d.projects.first()) {
            let projects = st.projects_of(pane);
            let kinds = p
                .tags
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            let mut tip = format!(
                "{}\n{}\n{kinds}",
                p.name,
                detect::short_path(&p.root, &st.home, 80)
            );
            if projects.len() > 1 {
                let names = projects[1..]
                    .iter()
                    .map(|o| o.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                tip.push('\n');
                tip.push_str(&tr!("chip.inside", names = names));
            }
            tip.push('\n');
            tip.push_str(tr!("chip.click"));
            chips.push(Chip {
                text: detect::chip_text(p),
                tone: Tone::Neutral,
                icon: Some(p.primary_icon.clone()),
                tooltip: Some(tip),
                command: Some("toggle".into()),
            });
        }
        (state, chips)
    };
    let sig = format!("{}\n{chips:?}", state.path);
    {
        let mut st = shared.lock();
        if st.chip_sig.get(&pane).map(String::as_str) == Some(sig.as_str()) {
            return;
        }
        st.chip_sig.insert(pane, sig);
    }
    shared.send(HostRequest::SetChips {
        pane,
        dir: state.path,
        chips,
    });
}

/// "Show Scripts" in the context menu when exactly one manifest is selected.
fn update_show_scripts(shared: &SharedState) {
    let sel = {
        let st = shared.lock();
        st.panes
            .get(&st.active_pane())
            .filter(|s| s.local_path.is_some() && s.selection.len() == 1)
            .map(|s| s.selection[0].as_str().to_string())
    };
    let show = sel.is_some_and(|p| {
        detect::manifests().any(|m| m == detect::basename(&p)) && detect::local(&p).is_file()
    });
    let changed = {
        let mut st = shared.lock();
        std::mem::replace(&mut st.show_scripts, show) != show
    };
    if changed {
        shared.send(HostRequest::ContributionsChanged);
    }
}

/// VS Code's `code` command, if installed.
fn find_code() -> Option<String> {
    // On Windows the command line launcher is the script `code.cmd`.
    let name = if cfg!(windows) { "code.cmd" } else { "code" };
    let mut dirs: Vec<std::path::PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if cfg!(windows) {
        // Where the installers put it (for the user, for everyone).
        for (var, rest) in [
            ("LOCALAPPDATA", r"Programs\Microsoft VS Code\bin"),
            ("ProgramFiles", r"Microsoft VS Code\bin"),
        ] {
            if let Some(base) = std::env::var_os(var) {
                dirs.push(std::path::Path::new(&base).join(rest));
            }
        }
    } else {
        dirs.extend(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
    }
    for d in dirs {
        if d.as_os_str().is_empty() {
            continue;
        }
        let c = d.join(name);
        if c.is_file() && is_executable(&c) {
            return Some(c.to_string_lossy().into_owned());
        }
    }
    let app = "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code";
    (cfg!(target_os = "macos") && std::path::Path::new(app).is_file()).then(|| app.to_string())
}

/// Program and arguments that open `target` (a path of the disk or an
/// address) with its default program.
fn open_argv(target: &str) -> Vec<String> {
    let (program, args) = manta_plugin::desktop::open_argv(std::ffi::OsStr::new(target));
    let mut argv = vec![program.to_string()];
    argv.extend(args.iter().map(|a| a.to_string_lossy().into_owned()));
    argv
}

/// A pane's path as other programs expect it (`C:\…` on Windows).
fn local_text(path: &str) -> String {
    detect::local(path).to_string_lossy().into_owned()
}

fn is_executable(p: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// Start a GUI helper on a thread; a toast if it fails.
fn spawn(shared: &Arc<SharedState>, argv: Vec<String>, what: String) {
    let shared = shared.clone();
    let _ = std::thread::Builder::new()
        .name("pi-open".into())
        .spawn(move || {
            let _lang = shared.ui_lang();
            let out =
                manta_core::process::NoWindow::no_window(&mut std::process::Command::new(&argv[0]))
                    .args(&argv[1..])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::piped())
                    .output();
            match out {
                Err(e) => shared.toast(
                    ToastLevel::Error,
                    tr!("toast.open_failed", what = what, error = e),
                ),
                Ok(o) if !o.status.success() => {
                    let err = String::from_utf8_lossy(&o.stderr);
                    let text = match err.trim().lines().last() {
                        Some(last) => tr!("toast.open_failed", what = what, error = last),
                        None => tr!("toast.open_failed_short", what = what),
                    };
                    shared.toast(ToastLevel::Error, text);
                }
                Ok(_) => {}
            }
        });
}

/// Open `file` at `line`: VS Code if installed, else the file's app.
fn edit_at(shared: &Arc<SharedState>, file: &str, line: &str) {
    let (shared2, file, line) = (shared.clone(), file.to_string(), line.to_string());
    let _ = std::thread::Builder::new()
        .name("pi-open".into())
        .spawn(move || {
            let _lang = shared2.ui_lang();
            let name = detect::basename(&file).to_string();
            match find_code() {
                Some(code) => spawn(
                    &shared2,
                    vec![code, "-g".into(), format!("{}:{line}", local_text(&file))],
                    name,
                ),
                None => spawn(&shared2, open_argv(&local_text(&file)), name),
            }
        });
}

fn open_thing(shared: &Arc<SharedState>, kind: &str, root: &str) {
    let mac = cfg!(target_os = "macos");
    let (shared2, kind, root) = (shared.clone(), kind.to_string(), root.to_string());
    // Finding `code` and checking .env read the disk: off the UI thread.
    let _ = std::thread::Builder::new()
        .name("pi-open".into())
        .spawn(move || {
            let _lang = shared2.ui_lang();
            match kind.as_str() {
                "code" => match find_code() {
                    Some(code) => spawn(&shared2, vec![code, local_text(&root)], "VS Code".into()),
                    None if mac => spawn(
                        &shared2,
                        vec![
                            "open".into(),
                            "-b".into(),
                            "com.microsoft.VSCode".into(),
                            root,
                        ],
                        tr!("what.vscode_missing").into(),
                    ),
                    None => shared2.toast(ToastLevel::Error, tr!("toast.no_code").into()),
                },
                "finder" => spawn(
                    &shared2,
                    open_argv(&local_text(&root)),
                    tr!("what.folder").into(),
                ),
                "env" => {
                    let env = detect::pj(&root, ".env");
                    if !detect::local(&env).is_file() {
                        let home = shared2.lock().home.clone();
                        shared2.toast(
                            ToastLevel::Warning,
                            tr!("toast.no_env", path = detect::short_path(&root, &home, 48)),
                        );
                        return;
                    }
                    let (program, args) = manta_plugin::desktop::edit_argv(&detect::local(&env));
                    let mut argv = vec![program.to_string()];
                    argv.extend(args.iter().map(|a| a.to_string_lossy().into_owned()));
                    spawn(&shared2, argv, ".env".into());
                }
                _ => {}
            }
        });
}
