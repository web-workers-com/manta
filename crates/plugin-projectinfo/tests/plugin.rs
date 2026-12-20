//! The built-in Project Info plugin driven through the real plugin host,
//! pointed at the Laravel fixture. A fake built-in Terminal records what
//! would be typed. Chips, panel, picker, the confirm sheet, recent runs,
//! ⌥⌘R, manifest polling, the language switch and the migration of the
//! Python plugin's recent.json.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use manta_core::{Protocol, VfsPath};
use manta_plugin::host::{HostEvent, HostPaths, PanelContent, PluginHost, TERMINAL_PLUGIN};
use manta_plugin::{
    PaneId, PaneState, PanelPlacement, PanelSpec, Plugin, PluginEvent, PluginHandle, PluginInfo,
    ToastLevel,
};
use manta_plugin_projectinfo::{ProjectInfoPlugin, PLUGIN_ID as ID};

/// A folder as panes name it: `/`-separated on every system (on Windows
/// `/C:/Users/me`), which is what the plugin gets from the app.
trait PanePath {
    fn pane(&self) -> String;
}

impl PanePath for std::path::Path {
    fn pane(&self) -> String {
        manta_core::VfsPath::from_local(self).to_string()
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            std::fs::copy(e.path(), &target).unwrap();
        }
    }
}

fn local(pane: PaneId, dir: &Path, active: bool, selection: &[&str]) -> PaneState {
    PaneState {
        remote: None,
        pane,
        path: VfsPath::from_local(dir),
        local_path: Some(dir.to_path_buf()),
        protocol: Protocol::Local,
        backend_label: "Local".into(),
        selection: selection
            .iter()
            .map(|n| VfsPath::from_local(&dir.join(n)))
            .collect(),
        active,
    }
}

type Typed = Arc<Mutex<Vec<(PaneId, String, Option<String>)>>>;

/// Stands in for the built-in Terminal: records `RunInTerminal`.
struct FakeTerminal(Typed);

impl Plugin for FakeTerminal {
    fn info(&self) -> PluginInfo {
        PluginInfo {
            id: TERMINAL_PLUGIN.into(),
            name: "Terminal".into(),
            version: "1.0.0".into(),
            description: String::new(),
            author: String::new(),
            builtin: true,
        }
    }
    fn enable(&mut self, _h: PluginHandle) {}
    fn disable(&mut self) {}
    fn panels(&self) -> Vec<PanelSpec> {
        vec![PanelSpec {
            id: "terminal".into(),
            title: "Terminal".into(),
            placement: PanelPlacement::PaneBottom,
            default_open: false,
        }]
    }
    fn on_event(&mut self, ev: &PluginEvent) {
        if let PluginEvent::RunInTerminal { pane, command, cwd } = ev {
            self.0.lock().unwrap().push((
                *pane,
                command.clone(),
                cwd.as_ref().map(|c| c.as_str().to_string()),
            ));
        }
    }
}

fn until(
    host: &mut PluginHost,
    what: &str,
    mut done: impl FnMut(&mut PluginHost, &[HostEvent]) -> bool,
) -> Vec<HostEvent> {
    let start = Instant::now();
    let mut events = Vec::new();
    loop {
        events.extend(host.poll());
        if done(host, &events) {
            return events;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out waiting for {what}; events {events:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn panel(h: &PluginHost, panel: &str) -> String {
    match h.panel_content(ID, panel, None) {
        PanelContent::Blocks(b) => serde_json::to_string(&*b).unwrap(),
        _ => String::new(),
    }
}

struct Setup {
    _tmp: tempfile::TempDir,
    paths: HostPaths,
    shop: PathBuf,
    ui: PathBuf,
    typed: Typed,
    host: PluginHost,
}

fn setup(prepare: impl FnOnce(&HostPaths, &Path)) -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let sites = tmp.path().join("Sites");
    let shop = sites.join("acme-shop");
    let ui = sites.join("storefront-ui");
    copy_dir(&fixtures.join("acme-shop"), &shop);
    copy_dir(&fixtures.join("storefront-ui"), &ui);
    std::fs::create_dir_all(shop.join(".git")).unwrap();
    std::fs::write(shop.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let paths = HostPaths::under(&tmp.path().join("config"));
    prepare(&paths, &shop);
    let typed: Typed = Arc::default();
    let builtins: Vec<Box<dyn Plugin>> = vec![
        Box::new(FakeTerminal(typed.clone())),
        Box::new(ProjectInfoPlugin::new().with_home(&tmp.path().pane())),
    ];
    let mut host = PluginHost::new(egui::Context::default(), builtins, Some(paths.clone()));
    host.set_pane(local(PaneId::Left, &shop, true, &[]), 1);
    host.set_pane(local(PaneId::Right, &ui, false, &[]), 1);
    Setup {
        _tmp: tmp,
        paths,
        shop,
        ui,
        typed,
        host,
    }
}

fn chip(h: &PluginHost, pane: PaneId) -> Option<manta_plugin::Chip> {
    h.chips(pane)
        .into_iter()
        .find(|(id, _)| id == ID)
        .map(|(_, c)| c)
}

#[test]
fn chips_panel_runs_and_recent() {
    let mut s = setup(|_, _| {});
    let (shop, ui) = (s.shop.clone(), s.ui.clone());
    let host = &mut s.host;
    until(host, "chips", |h, _| {
        chip(h, PaneId::Left).is_some() && chip(h, PaneId::Right).is_some()
    });
    let c = chip(host, PaneId::Left).unwrap();
    assert_eq!(c.text, "Laravel · 28 scripts");
    assert_eq!(c.icon.as_deref(), Some("rocket"));
    assert_eq!(c.command.as_deref(), Some("toggle"));
    assert!(
        c.tooltip.as_deref().unwrap().contains("~/Sites/acme-shop"),
        "{c:?}"
    );
    assert_eq!(chip(host, PaneId::Right).unwrap().text, "pnpm · 11 scripts");

    // The chip toggles the panel.
    let active = local(PaneId::Left, &shop, true, &[]);
    host.run_command(&format!("{ID}:toggle"), &active);
    host.poll();
    assert!(host.is_panel_open(ID, "project", None));
    let p = panel(host, "project");
    for want in [
        "\"acme-shop\"",
        "on main",
        "Laravel 11",
        "Open in VS Code",
        ".env",
        "php artisan serve",
        "Docker Compose",
    ] {
        assert!(p.contains(want), "{want} in {p}");
    }
    assert!(!p.contains("Go to Root"), "the pane is at the root");

    // A safe script runs right away in the terminal, cd'd to the root.
    let action = format!("run\t{}\tlaravel/migrate", shop.pane());
    host.panel_action(ID, "project", &action, &active);
    host.poll();
    let typed = s.typed.lock().unwrap().clone();
    assert_eq!(
        typed,
        vec![(
            PaneId::Left,
            // acme-shop uses Sail: commands run in its container.
            "./vendor/bin/sail artisan migrate".to_string(),
            Some(shop.pane())
        )]
    );
    let host = &mut s.host;
    assert!(
        host.is_panel_open(TERMINAL_PLUGIN, "terminal", Some(PaneId::Left)),
        "the terminal opened"
    );
    // It shows up under Recent and is saved.
    until(host, "recent", |h, _| {
        panel(h, "project").contains("\"Recent\"")
    });
    let recent = s.paths.data_root.join(ID).join("recent.json");
    let host = &mut s.host;
    until(host, "recent.json", |_, _| {
        std::fs::read_to_string(&recent).is_ok_and(|t| t.contains("sail artisan migrate"))
    });

    // A destructive one asks first; Cancel runs nothing.
    let fresh = format!("run\t{}\tlaravel/migrate:fresh --seed", shop.pane());
    host.panel_action(ID, "project", &fresh, &active);
    host.poll();
    assert!(host.is_panel_open(ID, "confirm", None));
    let c = panel(host, "confirm");
    assert!(
        c.contains("Run “migrate:fresh --seed”?") && c.contains("drops database tables"),
        "{c}"
    );
    host.panel_action(ID, "confirm", "cancel", &active);
    host.poll();
    assert!(!host.is_panel_open(ID, "confirm", None));
    assert_eq!(s.typed.lock().unwrap().len(), 1);
    // … and Run runs it.
    let host = &mut s.host;
    host.panel_action(ID, "project", &fresh, &active);
    host.panel_action(ID, "confirm", "confirm", &active);
    host.poll();
    assert_eq!(
        s.typed.lock().unwrap().last().unwrap().1,
        "./vendor/bin/sail artisan migrate:fresh --seed"
    );

    // ⌥⌘R re-runs the newest (destructive: asks again).
    let host = &mut s.host;
    let rerun = host
        .commands()
        .iter()
        .find(|c| c.full_id == format!("{ID}:rerun"))
        .unwrap()
        .clone();
    assert_eq!(rerun.spec.shortcut.as_deref(), Some("⌥⌘R"));
    host.run_command(&rerun.full_id, &active);
    host.poll();
    assert!(host.is_panel_open(ID, "confirm", None));
    host.panel_action(ID, "confirm", "confirm", &active);
    host.poll();
    assert_eq!(s.typed.lock().unwrap().len(), 3);

    // The picker lists every script; a click closes it and runs.
    let host = &mut s.host;
    host.run_command(&format!("{ID}:run"), &active);
    host.poll();
    assert!(host.is_panel_open(ID, "picker", None));
    let pk = panel(host, "picker");
    assert!(
        pk.contains("Run a script in acme-shop") && pk.contains("composer run-script lint"),
        "{pk}"
    );
    host.panel_action(
        ID,
        "picker",
        &format!("recent\t{}\t1", shop.pane()),
        &active,
    );
    host.poll();
    assert!(!host.is_panel_open(ID, "picker", None));
    assert_eq!(
        s.typed.lock().unwrap().last().unwrap().1,
        "./vendor/bin/sail artisan migrate"
    );

    // The other pane (Node project) when it becomes active; a gone script.
    let host = &mut s.host;
    host.set_pane(local(PaneId::Left, &shop, false, &[]), 1);
    host.set_pane(local(PaneId::Right, &ui, true, &[]), 1);
    until(host, "node panel", |h, _| {
        panel(h, "project").contains("\"storefront-ui\"")
    });
    host.panel_action(
        ID,
        "project",
        &format!("run\t{}\tnode/nope", ui.pane()),
        &local(PaneId::Right, &ui, true, &[]),
    );
    until(host, "gone toast", |_, ev| {
        ev.iter().any(|e| matches!(e, HostEvent::Toast { level: ToastLevel::Warning, text } if text.contains("script is gone")))
    });
    // Rerun with nothing run there yet.
    host.run_command(
        &format!("{ID}:rerun"),
        &local(PaneId::Right, &ui, true, &[]),
    );
    until(host, "nothing run toast", |_, ev| {
        ev.iter().any(|e| matches!(e, HostEvent::Toast { text, .. } if text.contains("Nothing run in storefront-ui yet")))
    });
    host.shutdown(Duration::from_secs(1));
}

#[test]
fn subfolders_manifest_polling_and_show_scripts() {
    let mut s = setup(|_, _| {});
    let shop = s.shop.clone();
    let host = &mut s.host;
    let sub = shop.join("app/Http");
    host.set_pane(local(PaneId::Left, &sub, true, &[]), 2);
    until(host, "subfolder chip", |h, _| {
        chip(h, PaneId::Left).is_some_and(|c| c.text.starts_with("Laravel"))
    });
    // The panel re-renders right after the chip; wait for it under load too.
    until(host, "go to root button", |h, _| {
        panel(h, "project").contains("Go to Root")
    });
    host.panel_action(
        ID,
        "project",
        &format!("goto\t{}", shop.pane()),
        &local(PaneId::Left, &sub, true, &[]),
    );
    // The click is handled off the UI thread: wait for the navigation.
    until(host, "navigate to root", |_, ev| {
        ev.iter().any(|e| matches!(e, HostEvent::Navigate { pane: PaneId::Left, path } if path.as_str() == shop.pane()))
    });

    // A new composer script appears within a second or two.
    host.set_pane(local(PaneId::Left, &shop, true, &["composer.json"]), 3);
    until(host, "show scripts", |h, _| {
        h.context_menu_commands()
            .any(|c| c.full_id == format!("{ID}:show-scripts"))
    });
    let text = std::fs::read_to_string(shop.join("composer.json")).unwrap();
    std::fs::write(
        shop.join("composer.json"),
        text.replacen(
            "\"scripts\": {",
            "\"scripts\": {\n        \"stan\": \"phpstan analyse\",",
            1,
        ),
    )
    .unwrap();
    until(host, "new script", |h, _| {
        panel(h, "project").contains("phpstan analyse")
    });
    // The chip is updated on its own, maybe a moment after the panel.
    until(host, "chip counts the new script", |h, _| {
        chip(h, PaneId::Left).is_some_and(|c| c.text == "Laravel · 29 scripts")
    });
    host.set_pane(local(PaneId::Left, &shop, true, &["README.md"]), 3);
    until(host, "no show scripts", |h, _| {
        !h.context_menu_commands()
            .any(|c| c.full_id.ends_with(":show-scripts"))
    });
    host.shutdown(Duration::from_secs(1));
}

#[test]
fn remote_and_empty_folders() {
    let mut s = setup(|_, _| {});
    let host = &mut s.host;
    let mut remote = local(PaneId::Left, Path::new("/srv/www"), true, &[]);
    remote.local_path = None;
    remote.protocol = Protocol::Sftp;
    remote.backend_label = "anna@example.org (SFTP)".into();
    host.set_pane(remote, 2);
    until(host, "remote", |h, _| {
        panel(h, "project").contains("Remote folder")
    });
    assert!(chip(host, PaneId::Left).is_none());
    let empty = s._tmp.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let host = &mut s.host;
    host.set_pane(local(PaneId::Left, &empty, true, &[]), 3);
    until(host, "no project", |h, _| {
        panel(h, "project").contains("No project here")
    });
    host.run_command(
        &format!("{ID}:rerun"),
        &local(PaneId::Left, &empty, true, &[]),
    );
    until(host, "no project toast", |_, ev| {
        ev.iter().any(
            |e| matches!(e, HostEvent::Toast { text, .. } if text.contains("There is no project")),
        )
    });
    host.shutdown(Duration::from_secs(1));
}

/// recent.json of the Python plugin is taken over; German texts follow
/// the language switch.
#[test]
fn migrated_recent_and_german() {
    let mut s = setup(|paths, shop| {
        let old = paths.data_root.join("project-info");
        std::fs::create_dir_all(&old).unwrap();
        let shop = shop.pane();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let recent = serde_json::json!({ shop.clone(): [
            {"title": "dev", "section": "pnpm", "command": "pnpm run dev", "cwd": shop, "danger": null, "ts": now - 240.0},
        ]});
        std::fs::write(old.join("recent.json"), recent.to_string()).unwrap();
        std::fs::write(old.join("plugin.log"), "old log").unwrap();
    });
    let shop = s.shop.clone();
    let host = &mut s.host;
    until(host, "migrated recent", |h, _| {
        panel(h, "project").contains("pnpm run dev") && panel(h, "project").contains("4 min ago")
    });
    assert!(!s.paths.data_root.join(ID).join("plugin.log").exists());
    let host = &mut s.host;
    host.run_command(
        &format!("{ID}:rerun"),
        &local(PaneId::Left, &shop, true, &[]),
    );
    host.poll();
    assert_eq!(s.typed.lock().unwrap().last().unwrap().1, "pnpm run dev");

    let host = &mut s.host;
    manta_plugin::i18n::set_thread_lang(Some(manta_plugin::i18n::Lang::De));
    host.deliver(ID, PluginEvent::LocaleChanged("de".into()));
    host.deliver(TERMINAL_PLUGIN, PluginEvent::LocaleChanged("de".into()));
    until(host, "German chip", |h, _| {
        chip(h, PaneId::Left).is_some_and(|c| c.text == "Laravel · 28 Skripte")
    });
    let p = panel(host, "project");
    assert!(
        p.contains("Zuletzt ausgeführt")
            && p.contains("Tests ausführen")
            && p.contains("gerade eben"),
        "{p}"
    );
    manta_plugin::i18n::set_thread_lang(None);
    host.shutdown(Duration::from_secs(1));
}

/// Routes are listed in the panel (GET routes open below APP_URL, others
/// in the editor); sections switched off in settings.json are left out.
#[test]
fn routes_in_the_panel_and_switched_off_sections() {
    let mut s = setup(|_, shop| {
        std::fs::write(
            shop.join("routes/web.php"),
            "<?php\nRoute::get('/', fn () => view('welcome'))->name('home');\nRoute::delete('/orders/{order}', [OrderController::class, 'destroy']);\n",
        )
        .unwrap();
    });
    let shop = s.shop.clone();
    let host = &mut s.host;
    until(host, "routes in the panel", |h, _| {
        panel(h, "project").contains("Routes · web")
    });
    let p = panel(host, "project");
    assert!(p.contains("\"text\":\"GET /\""), "{p}");
    assert!(p.contains("url\\thttp://localhost"), "{p}");
    assert!(p.contains("\"text\":\"DELETE /orders/{order}\""), "{p}");
    let edit = format!("edit\\t{}\\t3", shop.join("routes/web.php").pane());
    assert!(p.contains(&edit), "{p}");
    assert!(p.contains("2 routes"), "{p}");
    host.shutdown(Duration::from_secs(1));

    let mut s = setup(|paths, _| {
        let dir = paths.data_root.join(ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("settings.json"),
            r#"{"hidden": ["routes", "node"]}"#,
        )
        .unwrap();
    });
    let host = &mut s.host;
    until(host, "panel without routes and npm", |h, _| {
        let p = panel(h, "project");
        p.contains("php artisan serve") && p.contains("Composer")
    });
    let p = panel(host, "project");
    assert!(!p.contains("Routes ·"), "{p}");
    assert!(!p.contains("pnpm run"), "{p}");
    host.shutdown(Duration::from_secs(1));
}

/// Without APP_URL the panel says so and offers to set an address; a set
/// address (settings.json) opens GET routes below it.
#[test]
fn route_address_without_app_url() {
    use manta_plugin_projectinfo::clean_url;
    assert_eq!(
        clean_url(" https://shop.test/ ").as_deref(),
        Some("https://shop.test")
    );
    assert_eq!(clean_url("shop.test"), None);
    assert_eq!(clean_url("https://"), None);

    let mut s = setup(|_, shop| {
        std::fs::remove_file(shop.join(".env")).unwrap();
    });
    let shop = s.shop.clone();
    let host = &mut s.host;
    until(host, "no address", |h, _| {
        panel(h, "project").contains("There is no APP_URL")
    });
    let p = panel(host, "project");
    assert!(p.contains(&format!("seturl\\t{}", shop.pane())), "{p}");
    assert!(!p.contains("url\\thttp"), "{p}");
    host.panel_action(
        ID,
        "project",
        &format!("seturl\t{}", shop.pane()),
        &local(PaneId::Left, &shop, true, &[]),
    );
    until(host, "address sheet opens", |h, _| {
        h.is_panel_open(ID, "url", None)
    });
    host.shutdown(Duration::from_secs(1));

    let mut s = setup(|paths, shop| {
        std::fs::remove_file(shop.join(".env")).unwrap();
        let dir = paths.data_root.join(ID);
        std::fs::create_dir_all(&dir).unwrap();
        let settings = serde_json::json!({ "urls": { shop.pane(): "https://reisebuero.test" } });
        std::fs::write(dir.join("settings.json"), settings.to_string()).unwrap();
    });
    let host = &mut s.host;
    until(host, "address from settings", |h, _| {
        panel(h, "project").contains("url\\thttps://reisebuero.test")
    });
    assert!(panel(host, "project").contains("Routes open below https://reisebuero.test"));
    host.shutdown(Duration::from_secs(1));
}

/// Sail projects run their commands through Sail; "on this Mac" in the
/// settings runs them as written.
#[test]
fn commands_run_in_the_container_or_on_this_mac() {
    let mut s = setup(|_, _| {});
    let shop = s.shop.clone();
    let active = local(PaneId::Left, &shop, true, &[]);
    let host = &mut s.host;
    until(host, "containers", |h, _| {
        let p = panel(h, "project");
        p.contains("\"Containers\"") && p.contains("Laravel Sail")
    });
    assert!(panel(host, "project").contains(&format!("runin\\t{}", shop.pane())));
    host.panel_action(ID, "project", &format!("runin\t{}", shop.pane()), &active);
    until(host, "run-in sheet", |h, _| {
        h.is_panel_open(ID, "runin", None)
    });
    host.shutdown(Duration::from_secs(1));

    let mut s = setup(|paths, shop| {
        let dir = paths.data_root.join(ID);
        std::fs::create_dir_all(&dir).unwrap();
        let settings = serde_json::json!({ "run_in": { shop.pane(): "local" } });
        std::fs::write(dir.join("settings.json"), settings.to_string()).unwrap();
    });
    let shop = s.shop.clone();
    let active = local(PaneId::Left, &shop, true, &[]);
    let host = &mut s.host;
    until(host, "runs on this Mac", |h, _| {
        panel(h, "project").contains("Commands run on this Mac.")
    });
    host.panel_action(
        ID,
        "project",
        &format!("run\t{}\tlaravel/migrate", shop.pane()),
        &active,
    );
    host.poll();
    assert_eq!(
        s.typed.lock().unwrap().last().unwrap().1,
        "php artisan migrate"
    );
    s.host.shutdown(Duration::from_secs(1));
}

/// A group switched off hides all its options; the others stay.
#[test]
fn switched_off_groups() {
    use manta_plugin_projectinfo::Settings;
    let s = Settings {
        hidden: vec!["node".into()],
        groups_off: vec!["laravel".into()],
        ..Settings::default()
    };
    let h = s.effective_hidden();
    for id in ["node", "laravel", "artisan", "routes"] {
        assert!(h.iter().any(|x| x == id), "{id} in {h:?}");
    }
    assert!(!h.iter().any(|x| x == "composer"));

    let mut s = setup(|paths, _| {
        let dir = paths.data_root.join(ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("settings.json"),
            r#"{"groups_off": ["laravel", "docker"]}"#,
        )
        .unwrap();
    });
    let shop = s.shop.clone();
    let active = local(PaneId::Left, &shop, true, &[]);
    let host = &mut s.host;
    until(host, "panel without Laravel and Docker", |h, _| {
        panel(h, "project").contains("composer run-script lint")
    });
    let p = panel(host, "project");
    assert!(!p.contains("laravel/serve"), "{p}");
    assert!(!p.contains("Routes ·"), "{p}");
    assert!(!p.contains("\"Containers\""), "{p}");
    assert!(!p.contains("Docker Compose"), "{p}");
    // Without the Docker group, commands run on this Mac.
    host.panel_action(
        ID,
        "project",
        &format!("run\t{}\tcomposer/lint", shop.pane()),
        &active,
    );
    host.poll();
    assert_eq!(
        s.typed.lock().unwrap().last().unwrap().1,
        "composer run-script lint"
    );
    s.host.shutdown(Duration::from_secs(1));
}
