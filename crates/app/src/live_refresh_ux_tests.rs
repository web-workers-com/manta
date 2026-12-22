//! Live folder refresh: files created, removed or renamed in the shown
//! folder by another program appear / disappear without any user action,
//! and the selection, cursor and type-ahead stay. Real FSEvents; the test
//! only waits (bounded) for the result, it doesn't time anything.

use super::*;
use crate::app::Action;

fn live(fx: &Fixture) -> H {
    harness_init(
        fx,
        WIDE,
        Theme::Light,
        false,
        Box::new(|ctx: &egui::Context| PluginHost::new(ctx.clone(), Vec::new(), None)),
        |init| init.live_refresh = Some(true),
    )
}

/// Step until `cond` holds (the watcher, debounce and listing thread run
/// in the background); fails after a generous bound.
fn wait_until(h: &mut H, what: &str, cond: impl Fn(&MantaApp) -> bool) {
    let start = Instant::now();
    while !cond(h.state()) {
        assert!(
            start.elapsed() < crate::test_support::wait(),
            "timed out waiting for {what}"
        );
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    h.run_steps(2);
}

fn names(a: &MantaApp, side: Side) -> Vec<String> {
    a.pane(side)
        .tab()
        .entries
        .iter()
        .map(|e| e.name.clone())
        .collect()
}

#[test]
fn outside_changes_show_up_and_the_selection_stays() {
    let fx = fixture();
    let mut h = live(&fx);
    assert!(app(&mut h).live.enabled(), "FSEvents watcher available");
    select(&mut h, Side::Left, &["README.md", "notes.txt"]);
    {
        let tab = app(&mut h).pane_mut(Side::Left).tab_mut();
        tab.type_ahead = "rea".into();
    }
    let listings = app(&mut h).pane(Side::Left).tab().listing_gen;

    // Another program creates a file.
    std::fs::write(fx.root.join("from-outside.txt"), "hello").unwrap();
    wait_until(&mut h, "the new file", |a| {
        names(a, Side::Left).iter().any(|n| n == "from-outside.txt")
    });
    let tab = app(&mut h).pane(Side::Left).tab();
    assert!(tab.listing_gen > listings, "reloaded by itself");
    assert!(!tab.loading, "quiet reload");
    assert_eq!(
        tab.selected.iter().cloned().collect::<Vec<_>>(),
        vec!["README.md".to_string(), "notes.txt".to_string()]
    );
    assert_eq!(
        tab.cursor_entry().map(|e| e.name.as_str()),
        Some("notes.txt"),
        "cursor stays on its file"
    );
    assert_eq!(tab.type_ahead, "rea");

    // ... removes one of the selected files and renames another file.
    std::fs::remove_file(fx.root.join("notes.txt")).unwrap();
    std::fs::rename(fx.root.join("data.json"), fx.root.join("data-renamed.json")).unwrap();
    wait_until(&mut h, "the removal and rename", |a| {
        let n = names(a, Side::Left);
        !n.iter().any(|x| x == "notes.txt") && n.iter().any(|x| x == "data-renamed.json")
    });
    assert!(!names(app(&mut h), Side::Left)
        .iter()
        .any(|n| n == "data.json"));
    let tab = app(&mut h).pane(Side::Left).tab();
    let tab_sel: Vec<String> = tab.selected.iter().cloned().collect();
    assert_eq!(
        tab_sel,
        vec!["README.md".to_string()],
        "the removed file leaves the selection, the rest stays"
    );

    // The right pane shows Design/: a change there updates only it.
    let right = app(&mut h).pane(Side::Right).tab().listing_gen;
    std::fs::write(fx.root.join("Design/new-mockup.png"), "x").unwrap();
    wait_until(&mut h, "the right pane", |a| {
        names(a, Side::Right).iter().any(|n| n == "new-mockup.png")
    });
    assert!(app(&mut h).pane(Side::Right).tab().listing_gen > right);
}

#[test]
fn no_reload_while_a_name_is_typed() {
    let fx = fixture();
    let mut h = live(&fx);
    // A listing that is still on its way (the fixture was written a moment
    // ago, and its events can come late) must be in before the dialog
    // opens: only what happens after that is this test's subject.
    let (mut last, mut quiet) = (0, 0);
    let start = Instant::now();
    while quiet < 60 {
        assert!(
            start.elapsed() < crate::test_support::wait(),
            "timed out waiting for the listing to rest"
        );
        h.step();
        std::thread::sleep(Duration::from_millis(10));
        let a = app(&mut h);
        let gen = a.pane(Side::Left).tab().listing_gen;
        quiet = if gen == last && !a.live.has_pending() {
            quiet + 1
        } else {
            0
        };
        last = gen;
    }
    // Rename dialog open for the left tab.
    let a = app(&mut h);
    let tab = a.pane(Side::Left).tab();
    let form = crate::dialogs::NameForm::new(
        tab.id,
        tab.loc.fs.clone(),
        tab.loc.path.clone(),
        Some("README.md".into()),
        Vec::new(),
    );
    a.dialog = Some(Dialog::Name(form));
    let gen = a.pane(Side::Left).tab().listing_gen;
    std::fs::write(fx.root.join("while-renaming.txt"), "x").unwrap();
    // The change is noticed (deferred), but the listing stays as it was.
    wait_until(&mut h, "the event", |a| a.live.has_pending());
    for _ in 0..20 {
        h.step();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(
            app(&mut h).pane(Side::Left).tab().listing_gen,
            gen,
            "reloaded under the rename"
        );
    }
    // Done typing: the folder catches up.
    app(&mut h).dialog = None;
    wait_until(&mut h, "the deferred reload", |a| {
        names(a, Side::Left)
            .iter()
            .any(|n| n == "while-renaming.txt")
    });
}

fn act(h: &mut H, a: Action) {
    let ctx = h.ctx.clone();
    app(h).handle_action(&ctx, a);
    settle(h);
}

/// A tab in the background is watched too: it isn't reloaded while hidden
/// (it only notes the change), and shows the new contents as soon as it is
/// switched to, without ⌘R.
#[test]
fn background_tabs_catch_up_when_shown() {
    let fx = fixture();
    let mut h = live(&fx);
    // Left pane: tab 0 shows the root, tab 1 shows Design/ ...
    act(&mut h, Action::NewTab(Side::Left));
    app(&mut h).navigate_path(Side::Left, VfsPath::from_local(&fx.root.join("Design")));
    settle(&mut h);
    // ... and tab 0 is the one shown.
    act(&mut h, Action::SwitchTab(Side::Left, 0));
    assert_eq!(app(&mut h).pane(Side::Left).active, 0);
    let bg_gen = app(&mut h).pane(Side::Left).tabs[1].listing_gen;

    std::fs::write(fx.root.join("Design/in-the-background.png"), "x").unwrap();
    wait_until(&mut h, "the background tab to notice", |a| {
        a.pane(Side::Left).tabs[1].stale.is_some()
    });
    for _ in 0..10 {
        h.step();
    }
    let bg = &app(&mut h).pane(Side::Left).tabs[1];
    assert_eq!(bg.listing_gen, bg_gen, "not reloaded while hidden");
    assert!(!bg.entries.iter().any(|e| e.name == "in-the-background.png"));

    // Shown again: fresh at once.
    act(&mut h, Action::SwitchTab(Side::Left, 1));
    wait_until(&mut h, "the switched-to tab", |a| {
        a.pane(Side::Left)
            .tab()
            .entries
            .iter()
            .any(|e| e.name == "in-the-background.png")
    });
    let tab = app(&mut h).pane(Side::Left).tab();
    assert!(tab.stale.is_none());
    assert!(!tab.loading, "quiet reload");
    // The tab now in the background (the root) is watched as well.
    std::fs::write(fx.root.join("root-change.txt"), "x").unwrap();
    wait_until(&mut h, "the root tab to notice", |a| {
        a.pane(Side::Left).tabs[0].stale.is_some()
    });
}

/// Columns view: a change in a folder left of the active column (a parent)
/// updates that column too.
#[test]
fn columns_parents_are_refreshed() {
    let fx = fixture();
    let mut h = live(&fx);
    app(&mut h).activate(Side::Left);
    act(
        &mut h,
        Action::SetView(Side::Left, crate::views::ViewMode::Columns),
    );
    h.run_steps(3);
    let root = VfsPath::from_local(&fx.root);
    assert_eq!(
        app(&mut h).pane(Side::Left).tab().view_state.cols.root,
        Some(root.clone())
    );
    // Into Design/: the root is now the column left of the active one.
    app(&mut h).navigate_path(Side::Left, root.join("Design"));
    settle(&mut h);
    h.run_steps(3);
    let parent_has = |a: &MantaApp, name: &str| {
        a.pane(Side::Left)
            .tab()
            .view_state
            .cols
            .listings
            .get(&root)
            .is_some_and(|l| l.entries.iter().any(|e| e.name == name))
    };
    assert!(parent_has(app(&mut h), "README.md"), "the root column");
    std::fs::write(fx.root.join("parent-change.txt"), "x").unwrap();
    wait_until(&mut h, "the parent column", |a| {
        parent_has(a, "parent-change.txt")
    });
    assert!(app(&mut h)
        .pane(Side::Left)
        .tab()
        .loc
        .path
        .as_str()
        .ends_with("/Design"));
}

/// A context menu that is open stays open, and keeps its item, while the
/// folder changes on disk; the changes show once it is closed. In the
/// Icons, List and Gallery views alike.
#[test]
fn an_open_context_menu_survives_outside_changes() {
    use egui_kittest::kittest::Queryable;
    for mode in [
        crate::views::ViewMode::List,
        crate::views::ViewMode::Icons,
        crate::views::ViewMode::Gallery,
    ] {
        let fx = fixture();
        let mut h = live(&fx);
        act(&mut h, Action::SetView(Side::Left, mode));
        h.run_steps(5);
        select(&mut h, Side::Left, &["src"]);
        app(&mut h).pane_mut(Side::Left).tab_mut().scroll_to_cursor = true;
        h.run_steps(5);
        // The item itself: its row or cell, or the Gallery's strip.
        let rect = h
            .query_all_by_label_contains("src, Folder")
            .next_back()
            .unwrap_or_else(|| panic!("{mode:?}: src is shown"))
            .rect();
        h.hover_at(rect.center());
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: rect.center(),
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: Default::default(),
            });
        }
        h.run_steps(3);
        let item = "New Folder in “src”";
        assert!(
            h.query_by_label_contains(item).is_some(),
            "{mode:?}: the menu opened"
        );

        // Everything else goes, and a new file comes: no row keeps its place.
        for e in std::fs::read_dir(&fx.root).unwrap().flatten() {
            if e.file_name() == "src" {
                continue;
            }
            if e.path().is_dir() {
                std::fs::remove_dir_all(e.path()).unwrap();
            } else {
                std::fs::remove_file(e.path()).unwrap();
            }
        }
        std::fs::write(fx.root.join("from-outside.txt"), "x").unwrap();
        // Long enough for the change to be noticed and read; the menu has
        // to be there in every frame of it.
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(2500) {
            h.step();
            assert!(
                h.query_by_label_contains(item).is_some(),
                "{mode:?}: the menu closed after {:?}",
                start.elapsed()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        h.get_by_label_contains(item).click();
        h.run_steps(2);
        match &app(&mut h).dialog {
            Some(Dialog::Name(f)) => assert!(f.dir.as_str().ends_with("/src"), "{mode:?}"),
            _ => panic!("{mode:?}: the menu's command ran"),
        }
        app(&mut h).dialog = None;
        wait_until(&mut h, "the change, once the menu is closed", |a| {
            let n = names(a, Side::Left);
            n.len() <= 3 && n.iter().any(|n| n == "from-outside.txt")
        });
    }
}
