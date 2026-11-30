//! The context menu's "Open With ▸" submenu in the real app: the default
//! app first, the others below, "Other…" picks one. The app lookups are a
//! fake (`FakeInfo`); `open -a` is recorded (`launched`), not run.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Theme};
use egui_kittest::kittest::Queryable;
use manta_plugin::host::PluginHost;

use super::{app, fixture, harness_init, row_y, select, Fixture, H, WIDE};
use crate::app::{Action, Side};
use crate::info::{App, FakeInfo, InfoWindows};

fn apps(names: &[&str]) -> Vec<App> {
    names
        .iter()
        .map(|n| App::at(PathBuf::from(format!("/Applications/{n}.app"))))
        .collect()
}

fn harness_apps(fx: &Fixture) -> H {
    harness_init(
        fx,
        WIDE,
        Theme::Light,
        false,
        Box::new(|ctx: &egui::Context| PluginHost::new(ctx.clone(), Vec::new(), None)),
        |init| {
            let fake = FakeInfo {
                default: apps(&["TextEdit"]).pop(),
                apps: apps(&["BBEdit", "TextEdit", "Xcode"]),
                ..Default::default()
            };
            init.info = Some(InfoWindows::new(Arc::new(fake), true));
        },
    )
}

fn right_click(h: &mut H, name: &str) {
    let pos = egui::pos2(330.0, row_y(h, name));
    h.hover_at(pos);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        });
    }
    h.run_steps(3);
}

fn open_submenu(h: &mut H) {
    let at = h.get_by_label_contains("Open With").rect().center();
    h.hover_at(at);
    h.run_steps(4);
}

fn open_args(app_name: &str, files: &[PathBuf]) -> Vec<String> {
    let mut v = vec!["-a".to_string(), format!("/Applications/{app_name}.app")];
    v.extend(files.iter().map(|f| f.to_string_lossy().into_owned()));
    v
}

/// Right-click a file → Open With ▸ lists the default app first (marked),
/// then the others; choosing one opens the file in it.
#[test]
fn open_with_lists_apps_and_opens_the_file() {
    let fx = fixture();
    let mut h = harness_apps(&fx);
    select(&mut h, Side::Left, &["notes.txt"]);
    h.run_steps(2);
    right_click(&mut h, "notes.txt");
    open_submenu(&mut h);
    h.get_by_label("TextEdit (default)");
    h.get_by_label("Other…");
    let bb = h.get_by_label("BBEdit").rect().top();
    let xc = h.get_by_label("Xcode").rect().top();
    let te = h.get_by_label("TextEdit (default)").rect().top();
    assert!(te < bb && bb < xc, "default first, then by name");
    assert_eq!(
        h.query_all_by_label("TextEdit").count(),
        0,
        "the default app is listed once"
    );
    h.get_by_label("BBEdit").click();
    h.run_steps(3);
    assert_eq!(
        app(&mut h).launched.last().cloned(),
        Some(open_args("BBEdit", &[fx.root.join("notes.txt")]))
    );
}

/// Several files selected: all of them open in the chosen app; folders in
/// the selection are left out.
#[test]
fn open_with_opens_every_selected_file() {
    let fx = fixture();
    let mut h = harness_apps(&fx);
    select(&mut h, Side::Left, &["notes.txt", "README.md", "Design"]);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    app(&mut h).handle_action(
        &ctx,
        Action::OpenWith(Side::Left, PathBuf::from("/Applications/Xcode.app")),
    );
    let launched = app(&mut h).launched.last().cloned().unwrap();
    assert_eq!(&launched[..2], &["-a", "/Applications/Xcode.app"]);
    let mut files = launched[2..].to_vec();
    files.sort();
    let mut want = vec![
        fx.root.join("README.md").to_string_lossy().into_owned(),
        fx.root.join("notes.txt").to_string_lossy().into_owned(),
    ];
    want.sort();
    assert_eq!(files, want);
}

/// Open With ▸ Other… asks for an app; the files open in the one chosen,
/// nothing happens when the picker is cancelled.
#[test]
fn open_with_other_asks_for_the_app() {
    let fx = fixture();
    let mut h = harness_apps(&fx);
    select(&mut h, Side::Left, &["notes.txt"]);
    h.run_steps(2);
    right_click(&mut h, "notes.txt");
    open_submenu(&mut h);
    h.get_by_label("Other…").click();
    h.run_steps(2);
    let before = app(&mut h).launched.len();
    let tx = app(&mut h)
        .open_with_answer
        .take()
        .expect("the picker is up");
    tx.send(None).unwrap();
    h.run_steps(2);
    assert_eq!(
        app(&mut h).launched.len(),
        before,
        "cancelled: nothing opens"
    );
    assert!(app(&mut h).open_with_pick.is_none());

    let ctx = h.ctx.clone();
    app(&mut h).handle_action(&ctx, Action::OpenWithOther(Side::Left));
    let tx = app(&mut h)
        .open_with_answer
        .take()
        .expect("the picker is up");
    tx.send(Some(PathBuf::from("/Applications/Nova.app")))
        .unwrap();
    h.run_steps(2);
    assert_eq!(
        app(&mut h).launched.last().cloned(),
        Some(open_args("Nova", &[fx.root.join("notes.txt")]))
    );
}

/// Folders have no Open With (they open in the pane).
#[test]
fn folders_have_no_open_with() {
    let fx = fixture();
    let mut h = harness_apps(&fx);
    select(&mut h, Side::Left, &["Design"]);
    h.run_steps(2);
    right_click(&mut h, "Design");
    assert_eq!(h.query_all_by_label_contains("Open With").count(), 0);
}
