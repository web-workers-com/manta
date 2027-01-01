//! "Open as Administrator": the page of a folder the user may not open
//! offers it, the folder then shows in the same pane through the helper,
//! and "Disconnect" ends the helper.
//!
//! No test asks the system for rights. The helper here is the real loop
//! (`manta_vfs::admin::serve`) on a thread of the test, reached over
//! pipes, with the rights of the test itself. `render_admin_pages` writes
//! German light/dark PNGs to `$MANTA_RENDER_DIR/admin`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui::Theme;
use egui_kittest::kittest::Queryable;
use manta_core::{Protocol, SharedVfs, VfsError, VfsPath, VfsResult};
use manta_vfs::AdminFs;

use super::*;
use crate::app::admin::{self, Launcher, Offer};
use crate::app::Action;
use crate::commands::Cmd;
use crate::i18n::tr;

/// What the fake of the system's question answers.
#[derive(Clone, Copy)]
enum Answer {
    Yes,
    Cancel,
    NoPolkit,
}

/// The system's question, answered by the test; how often it was asked.
struct Asked {
    answer: Mutex<Answer>,
    times: AtomicUsize,
}

fn launcher(answer: Answer) -> (Arc<Asked>, Launcher) {
    let asked = Arc::new(Asked {
        answer: Mutex::new(answer),
        times: AtomicUsize::new(0),
    });
    let a = asked.clone();
    let launch: Launcher = Arc::new(move |_prompt: &str| -> VfsResult<SharedVfs> {
        a.times.fetch_add(1, Ordering::SeqCst);
        match *a.answer.lock().unwrap() {
            Answer::Cancel => Err(VfsError::Cancelled),
            Answer::NoPolkit => Err(VfsError::Unsupported(
                "administrator rights need polkit (the program pkexec), which is not installed"
                    .into(),
            )),
            Answer::Yes => {
                let (to_helper_r, to_helper_w) = std::io::pipe()?;
                let (from_helper_r, from_helper_w) = std::io::pipe()?;
                std::thread::spawn(move || manta_vfs::admin::serve(to_helper_r, from_helper_w));
                Ok(Arc::new(AdminFs::over(from_helper_r, to_helper_w)?))
            }
        }
    });
    (asked, launch)
}

fn harness_admin(
    fx: &Fixture,
    size: [f32; 2],
    theme: Theme,
    gpu: bool,
    answer: Answer,
) -> (H, Arc<Asked>) {
    let (asked, launch) = launcher(answer);
    let h = harness_init(
        fx,
        size,
        theme,
        gpu,
        Box::new(|ctx: &egui::Context| PluginHost::new(ctx.clone(), Vec::new(), None)),
        move |init| init.admin = Some(launch),
    );
    (h, asked)
}

fn act(h: &mut H, action: Action) {
    let ctx = h.ctx.clone();
    app(h).handle_action(&ctx, action);
    settle(h);
}

/// `side` shows `dir`, which the system refused to list (as
/// `C:\Windows\Temp` or `/root` do for a normal user).
fn refuse(h: &mut H, side: Side, dir: &Path) {
    let path = VfsPath::from_local(dir);
    app(h).navigate_path(side, path.clone());
    settle(h);
    let tab = app(h).pane_mut(side).tab_mut();
    tab.entries.clear();
    tab.view.clear();
    tab.error = Some(VfsError::PermissionDenied(path.to_string()).to_string());
    h.run_steps(3);
}

fn protocol(h: &mut H, side: Side) -> Protocol {
    app(h).pane(side).tab().loc.fs.protocol()
}

fn names(h: &mut H, side: Side) -> Vec<String> {
    let mut names: Vec<String> = app(h)
        .pane(side)
        .tab()
        .entries
        .iter()
        .map(|e| e.name.clone())
        .collect();
    names.sort();
    names
}

/// Wait for the answer to the system's question to arrive in the app.
fn answered(h: &mut H, what: &str, toast: &str) {
    let toast = toast.to_string();
    wait_until(h, what, |h| app(h).toasts.titles().contains(&toast));
    settle(h);
}

fn admin_connections(h: &mut H) -> usize {
    app(h)
        .connections
        .iter()
        .filter(|c| c.config.protocol == Protocol::Admin)
        .count()
}

fn has(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).count() > 0
}

#[test]
fn the_page_of_a_refused_folder_opens_it_as_administrator() {
    let fx = fixture();
    let (mut h, asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    refuse(&mut h, Side::Left, &fx.root.join("Design"));

    assert!(has(&h, tr("pane.err.permission")));
    assert!(has(&h, tr("pane.err.permission.admin_offer")));
    assert!(has(&h, tr("pane.try_again")));
    assert!(has(&h, tr("pane.go_back")));
    h.get_by_label(tr("pane.open_as_admin")).click();
    h.run_steps(2);
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );

    // The same folder in the same pane, now through the helper.
    assert_eq!(asked.times.load(Ordering::SeqCst), 1);
    assert_eq!(protocol(&mut h, Side::Left), Protocol::Admin);
    assert_eq!(
        app(&mut h).pane(Side::Left).tab().loc.path,
        VfsPath::from_local(&fx.root.join("Design"))
    );
    assert_eq!(app(&mut h).pane(Side::Left).tab().error, None);
    assert_eq!(
        names(&mut h, Side::Left),
        ["Brand Guide.pdf", "app-icon.svg", "hero-banner.png"]
    );
    // The chip says where the pane is; the other pane is as it was.
    assert!(has(&h, tr("place.admin")));
    assert!(!has(&h, tr("pane.open_as_admin")));
    assert_eq!(protocol(&mut h, Side::Right), Protocol::Local);
    // Back leads to the page it came from.
    assert!(!app(&mut h).pane(Side::Left).tab().back.is_empty());
}

#[test]
fn one_session_serves_every_pane() {
    let fx = fixture();
    let (mut h, asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    refuse(&mut h, Side::Left, &fx.root.join("Design"));
    act(&mut h, Action::OpenAsAdmin(Side::Left));
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );

    // The other pane: no second question, the same session.
    refuse(&mut h, Side::Right, &fx.root.join("src"));
    act(&mut h, Action::OpenAsAdmin(Side::Right));
    assert_eq!(asked.times.load(Ordering::SeqCst), 1);
    assert_eq!(protocol(&mut h, Side::Right), Protocol::Admin);
    assert_eq!(names(&mut h, Side::Right), ["lib.rs", "main.rs"]);
    assert_eq!(admin_connections(&mut h), 1);
    let (l, r) = (
        app(&mut h).pane(Side::Left).tab().loc.conn,
        app(&mut h).pane(Side::Right).tab().loc.conn,
    );
    assert!(l.is_some() && l == r);
}

#[test]
fn saying_no_leaves_everything_as_it_was() {
    let fx = fixture();
    let (mut h, asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Cancel);
    refuse(&mut h, Side::Left, &fx.root.join("Design"));
    act(&mut h, Action::OpenAsAdmin(Side::Left));
    answered(&mut h, "the refusal", tr("status.admin.cancelled"));

    assert_eq!(asked.times.load(Ordering::SeqCst), 1);
    assert_eq!(protocol(&mut h, Side::Left), Protocol::Local);
    assert_eq!(admin_connections(&mut h), 0);
    // No form to fill in: there is no server.
    assert!(app(&mut h).dialog.is_none());
    assert!(has(&h, tr("pane.open_as_admin")), "still offered");
}

#[test]
fn missing_polkit_is_said_in_the_users_language() {
    let fx = fixture();
    let (mut h, _asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::NoPolkit);
    crate::i18n::set_locale(crate::i18n::Locale::De);
    refuse(&mut h, Side::Left, &fx.root.join("Design"));
    act(&mut h, Action::OpenAsAdmin(Side::Left));
    answered(&mut h, "the refusal", tr("error.admin.failed"));

    let toast = app(&mut h).toasts.detail_of(tr("error.admin.failed"));
    assert_eq!(toast.as_deref(), Some(tr("error.admin.no_polkit")));
    assert!(toast
        .unwrap()
        .starts_with("Für Administratorrechte wird polkit"));
    assert!(app(&mut h).dialog.is_none());
    assert_eq!(protocol(&mut h, Side::Left), Protocol::Local);
}

#[test]
fn disconnect_ends_the_helper_and_keeps_the_folder() {
    let fx = fixture();
    let (mut h, _asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    refuse(&mut h, Side::Left, &fx.root.join("Design"));
    act(&mut h, Action::OpenAsAdmin(Side::Left));
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );
    let (id, fs) = {
        let c = &app(&mut h).connections[0];
        (c.id, c.fs.clone())
    };
    assert!(admin::session(&fs).unwrap().is_alive());
    // In the sidebar like a server, under its own name.
    assert_eq!(app(&mut h).connections[0].label, tr("place.admin"));

    act(&mut h, Action::Disconnect(id));
    assert!(!admin::session(&fs).unwrap().is_alive(), "helper ended");
    assert_eq!(admin_connections(&mut h), 0);
    assert!(app(&mut h)
        .toasts
        .titles()
        .contains(&tr("status.admin.closed").to_string()));
    // The folder is on this computer: the tab stays in it, without the
    // rights.
    assert_eq!(protocol(&mut h, Side::Left), Protocol::Local);
    assert_eq!(
        app(&mut h).pane(Side::Left).tab().loc.path,
        VfsPath::from_local(&fx.root.join("Design"))
    );
}

#[test]
fn an_ended_session_offers_to_open_the_folder_again() {
    let fx = fixture();
    let (mut h, asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    refuse(&mut h, Side::Left, &fx.root.join("Design"));
    act(&mut h, Action::OpenAsAdmin(Side::Left));
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );
    // The other pane works in the same session.
    app(&mut h).navigate_path(Side::Right, VfsPath::from_local(&fx.root.join("src")));
    settle(&mut h);
    act(&mut h, Action::OpenAsAdmin(Side::Right));
    assert_eq!(protocol(&mut h, Side::Right), Protocol::Admin);
    assert_eq!(asked.times.load(Ordering::SeqCst), 1);
    app(&mut h).toasts.clear();
    let history = app(&mut h).pane(Side::Left).tab().back.len();

    // The helper is gone (ended in Task Manager, say).
    let fs = app(&mut h).connections[0].fs.clone();
    admin::session(&fs).unwrap().close();
    act(&mut h, Action::Refresh(Side::Left));
    let err = app(&mut h)
        .pane(Side::Left)
        .tab()
        .error
        .clone()
        .expect("error");
    assert_eq!(
        admin::offer(&app(&mut h).pane(Side::Left).tab().loc.clone(), &err),
        Some(Offer::Reopen)
    );
    h.run_steps(3);
    assert!(has(&h, tr("pane.err.admin_ended")));
    assert!(has(&h, tr("pane.err.admin_ended.body")));
    // No longer a session in the sidebar (only the chip of the tab says
    // where it was).
    assert_eq!(app(&mut h).live_connections().count(), 0);
    // Trying again can't help: the page doesn't offer it.
    assert!(!has(&h, tr("pane.try_again")));
    assert!(app(&mut h).cmd_enabled(Cmd::OpenAsAdmin));

    h.get_by_label(tr("pane.open_as_admin")).click();
    h.run_steps(2);
    answered(&mut h, "the new session", tr("status.admin.opened"));
    assert_eq!(asked.times.load(Ordering::SeqCst), 2, "asked again");
    assert_eq!(
        admin_connections(&mut h),
        1,
        "the dead session is forgotten"
    );
    assert_eq!(app(&mut h).pane(Side::Left).tab().error, None);
    assert_eq!(
        names(&mut h, Side::Left),
        ["Brand Guide.pdf", "app-icon.svg", "hero-banner.png"]
    );
    // The same folder, not a second step in the history.
    assert_eq!(app(&mut h).pane(Side::Left).tab().back.len(), history);
    // The other pane goes on through the new session without being asked.
    let (l, r) = (
        app(&mut h).pane(Side::Left).tab().loc.clone(),
        app(&mut h).pane(Side::Right).tab().loc.clone(),
    );
    assert!(l.conn.is_some() && l.conn == r.conn);
    assert!(admin::session(&r.fs).unwrap().is_alive());
    act(&mut h, Action::Refresh(Side::Right));
    assert_eq!(app(&mut h).pane(Side::Right).tab().error, None);
    assert_eq!(names(&mut h, Side::Right), ["lib.rs", "main.rs"]);
    assert_eq!(app(&mut h).live_connections().count(), 1);
}

/// A folder not even an administrator may open says so and offers nothing
/// (the helper of the tests has the rights of the test: a folder without
/// any rights stays closed to it).
#[cfg(unix)]
#[test]
fn rights_that_are_not_enough_are_said_so() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture();
    let locked = fx.root.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&locked).is_ok() {
        return; // run as root: nothing is closed
    }
    let (mut h, _asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    // The real refusal of the system, not a made-up one.
    app(&mut h).navigate_path(Side::Left, VfsPath::from_local(&locked));
    settle(&mut h);
    let err = app(&mut h)
        .pane(Side::Left)
        .tab()
        .error
        .clone()
        .expect("refused");
    assert_eq!(
        admin::offer(&app(&mut h).pane(Side::Left).tab().loc.clone(), &err),
        Some(Offer::Open)
    );
    h.run_steps(3);
    h.get_by_label(tr("pane.open_as_admin")).click();
    h.run_steps(2);
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );

    assert_eq!(protocol(&mut h, Side::Left), Protocol::Admin);
    h.run_steps(3);
    assert!(has(&h, tr("pane.err.permission.admin_body")));
    assert!(!has(&h, tr("pane.open_as_admin")));
    assert!(has(&h, tr("pane.try_again")));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn the_command_is_for_folders_of_this_computer() {
    let fx = fixture();
    let (mut h, asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    // Any folder of this computer, readable or not (to change a file the
    // user may only read).
    assert!(app(&mut h).cmd_enabled(Cmd::OpenAsAdmin));
    assert!(crate::commands::ALL.contains(&Cmd::OpenAsAdmin));

    // Run from the palette or the menu: the active pane.
    let actions = app(&mut h).cmd_actions(Cmd::OpenAsAdmin);
    for a in actions {
        act(&mut h, a);
    }
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );
    assert_eq!(asked.times.load(Ordering::SeqCst), 1);
    let active = app(&mut h).active;
    assert_eq!(protocol(&mut h, active), Protocol::Admin);
    // Already open that way: nothing to do.
    assert!(!app(&mut h).cmd_enabled(Cmd::OpenAsAdmin));

    // The other pane is still a plain folder of this computer.
    let other = if active == Side::Left {
        Side::Right
    } else {
        Side::Left
    };
    app(&mut h).active = other;
    assert!(app(&mut h).cmd_enabled(Cmd::OpenAsAdmin));
    // Not inside an archive.
    let zip = fx.root.join("inside.zip");
    {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        w.start_file("a.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"a").unwrap();
        w.finish().unwrap();
    }
    app(&mut h).navigate_path(other, VfsPath::from_local(&fx.root));
    settle(&mut h);
    select(&mut h, other, &["inside.zip"]);
    act(&mut h, Action::OpenSelected(other));
    wait_until(&mut h, "the archive", |h| {
        app(h).pane(other).tab().loc.archive.is_some()
    });
    settle(&mut h);
    assert!(!app(&mut h).cmd_enabled(Cmd::OpenAsAdmin));
}

#[test]
fn a_favorite_of_such_a_folder_is_a_folder_of_this_computer() {
    let fx = fixture();
    let (mut h, _asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    refuse(&mut h, Side::Left, &fx.root.join("Archive 2025"));
    act(&mut h, Action::OpenAsAdmin(Side::Left));
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );

    app(&mut h).active = Side::Left;
    act(&mut h, Action::AddCurrentToFavorites);
    let want = VfsPath::from_local(&fx.root.join("Archive 2025")).to_string();
    let found = app(&mut h).favorites.items.iter().any(|f| match f {
        Favorite::Local { path, .. } => *path == want,
        _ => false,
    });
    assert!(found, "{:?}", app(&mut h).favorites.items);
    assert!(!app(&mut h).favorites.items.iter().any(
        |f| matches!(f, Favorite::Connection { config, .. } if config.protocol == Protocol::Admin)
    ));
}

#[test]
fn only_refused_folders_of_this_computer_get_the_offer() {
    let fx = fixture();
    let (mut h, _asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    let denied = VfsError::PermissionDenied("/x".into()).to_string();
    let missing = VfsError::NotFound("/x".into()).to_string();
    let local = app(&mut h).pane(Side::Left).tab().loc.clone();
    assert_eq!(admin::offer(&local, &denied), Some(Offer::Open));
    assert_eq!(admin::offer(&local, &missing), None);
    // Closed by macOS itself (privacy protection): an administrator gets
    // no further, so none is asked for.
    let blocked =
        VfsError::PermissionDenied("/Users/anna/Library/Mail (Operation not permitted)".into())
            .to_string();
    assert!(manta_vfs::local::is_blocked_by_system(&blocked));
    assert!(!manta_vfs::local::is_blocked_by_system(&denied));
    assert_eq!(admin::offer(&local, &blocked), None);
    assert_eq!(
        crate::pane::friendly_listing_error(&blocked).0,
        tr("pane.err.permission")
    );
    // A server's folder: its owner decides, not this computer.
    let mut remote = local.clone();
    remote.conn = Some(7);
    assert_eq!(admin::offer(&remote, &denied), None);
}

/// A transfer restored after a restart that needs administrator rights:
/// nothing asks by itself; the Reconnect button asks, without a form, and
/// the session then stands in the sidebar.
#[test]
fn a_waiting_transfer_asks_only_when_told_to() {
    let fx = fixture();
    let (mut h, asked) = harness_admin(&fx, WIDE, Theme::Light, false, Answer::Yes);
    let ep = manta_ops::Endpoint::remote(&manta_core::ConnectionConfig::admin(None));
    assert_eq!(crate::i18n::fs_label(&ep.label()), tr("place.admin"));
    let ctx = h.ctx.clone();

    // In the background (at launch): never.
    app(&mut h).reconnect_endpoint(&ep, false, &ctx);
    h.run_steps(5);
    assert_eq!(asked.times.load(Ordering::SeqCst), 0);
    assert_eq!(admin_connections(&mut h), 0);

    // The button.
    app(&mut h).reconnect_endpoint(&ep, true, &ctx);
    answered(
        &mut h,
        "the administrator session",
        tr("status.admin.opened"),
    );
    assert_eq!(asked.times.load(Ordering::SeqCst), 1);
    assert!(app(&mut h).dialog.is_none(), "no form: there is no server");
    assert_eq!(app(&mut h).live_connections().count(), 1);
    assert_eq!(admin_connections(&mut h), 1);
    // The panes stay where they were.
    assert_eq!(protocol(&mut h, Side::Left), Protocol::Local);
    assert_eq!(protocol(&mut h, Side::Right), Protocol::Local);

    // Asked again for the same transfer: the open session serves it.
    app(&mut h).reconnect_endpoint(&ep, true, &ctx);
    h.run_steps(5);
    assert_eq!(asked.times.load(Ordering::SeqCst), 1);
}

/// The pages as the user sees them, in German: the offer in a wide and in
/// a narrow pane (the three buttons wrap), the ended session, the folder
/// opened as administrator with its chip and its row in the sidebar.
#[test]
fn render_admin_pages() {
    require_gpu!();
    let dir = render_dir("admin");
    let fx = fixture_at("Windows");
    for (theme, tname) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        for (size, sname) in [
            (WIDE, "wide"),
            (NARROW, "narrow"),
            ([720.0, 560.0], "small"),
        ] {
            let (mut h, _asked) = harness_admin(&fx, size, theme, true, Answer::Yes);
            crate::i18n::set_locale(crate::i18n::Locale::De);
            refuse(&mut h, Side::Left, &fx.root.join("Design"));
            save_to(&mut h, &dir, &format!("offer-{sname}-{tname}-de"));
            if size != WIDE {
                continue;
            }
            act(&mut h, Action::OpenAsAdmin(Side::Left));
            answered(
                &mut h,
                "the administrator session",
                tr("status.admin.opened"),
            );
            save_to(&mut h, &dir, &format!("opened-{tname}-de"));

            let fs = app(&mut h).connections[0].fs.clone();
            admin::session(&fs).unwrap().close();
            app(&mut h).toasts.clear();
            act(&mut h, Action::Refresh(Side::Left));
            save_to(&mut h, &dir, &format!("ended-{tname}-de"));
        }
    }
    crate::i18n::set_locale(crate::i18n::Locale::En);
}
