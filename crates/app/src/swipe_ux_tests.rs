//! A two-finger swipe on the trackpad goes back and forward in the pane
//! under the pointer (#12); the gesture rules are tested in `swipe.rs`.

use super::*;
use crate::app::Action;
use crate::views::ViewMode;
use egui::{Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};

fn local_path(fx: &Fixture, name: &str) -> VfsPath {
    VfsPath::new(&fx.root.join(name).to_string_lossy())
}

fn path(h: &mut H, side: Side) -> VfsPath {
    app(h).pane(side).tab().loc.path.clone()
}

fn center(h: &mut H, side: Side) -> egui::Pos2 {
    app(h)
        .pane_rects
        .iter()
        .find(|(s, _)| *s == side)
        .map(|(_, r)| r.center())
        .expect("the pane was drawn")
}

fn wheel(h: &mut H, phase: TouchPhase, dx: f32, source: MouseWheelSource) {
    h.event(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: egui::vec2(dx, 0.0),
        modifiers: Modifiers::NONE,
        phase,
        source,
    });
    h.step();
}

/// Fingers on, `dx` points sideways in steps, fingers off, over `side`.
fn swipe_with(h: &mut H, side: Side, dx: f32, source: MouseWheelSource) {
    let pos = center(h, side);
    h.hover_at(pos);
    h.step();
    wheel(h, TouchPhase::Start, 0.0, source);
    for _ in 0..10 {
        wheel(h, TouchPhase::Move, dx / 10.0, source);
    }
    wheel(h, TouchPhase::End, 0.0, source);
    settle(h);
}

fn swipe(h: &mut H, side: Side, dx: f32) {
    swipe_with(h, side, dx, MouseWheelSource::Trackpad);
}

#[test]
fn swipe_goes_back_and_forward_in_the_pane_under_the_pointer() {
    let fx = fixture();
    let mut h = harness_with(&fx, WIDE, Theme::Light, false);
    settle(&mut h);
    let (left, right) = (Side::Left, Side::Right);
    app(&mut h).navigate_path(left, local_path(&fx, "src"));
    app(&mut h).navigate_path(right, local_path(&fx, "photos"));
    settle(&mut h);
    app(&mut h).activate(left);
    h.run_steps(2);

    // Fingers to the right over the right pane: it goes back, alone.
    swipe(&mut h, right, 150.0);
    assert_eq!(path(&mut h, right), local_path(&fx, "Design"));
    assert_eq!(path(&mut h, left), local_path(&fx, "src"));
    assert_eq!(app(&mut h).active, right);
    // To the left: forward again.
    swipe(&mut h, right, -150.0);
    assert_eq!(path(&mut h, right), local_path(&fx, "photos"));

    // A short swipe, or a mouse's sideways scroll: nothing.
    swipe(&mut h, right, 40.0);
    swipe_with(&mut h, right, 150.0, MouseWheelSource::Wheel);
    assert_eq!(path(&mut h, right), local_path(&fx, "photos"));
}

#[test]
fn swipe_leaves_the_panes_alone_while_the_palette_is_open() {
    let fx = fixture();
    let mut h = harness_with(&fx, WIDE, Theme::Light, false);
    settle(&mut h);
    app(&mut h).navigate_path(Side::Left, local_path(&fx, "src"));
    settle(&mut h);
    app(&mut h).palette.open = true;
    h.run_steps(2);
    swipe(&mut h, Side::Left, 150.0);
    assert_eq!(path(&mut h, Side::Left), local_path(&fx, "src"));
}

#[test]
fn columns_report_their_sideways_scroll_and_the_list_does_not() {
    let fx = fixture();
    let mut h = harness_with(&fx, WIDE, Theme::Light, false);
    settle(&mut h);
    app(&mut h).navigate_path(Side::Left, local_path(&fx, "src"));
    settle(&mut h);
    assert!(app(&mut h)
        .pane(Side::Left)
        .tab()
        .view_state
        .hscroll
        .is_none());
    let ctx = h.ctx.clone();
    app(&mut h).handle_action(&ctx, Action::SetView(Side::Left, ViewMode::Columns));
    settle(&mut h);
    let hs = app(&mut h).pane(Side::Left).tab().view_state.hscroll;
    let hs = hs.expect("columns scroll sideways");
    assert!(hs.rect.width() > 0.0);
    // The columns fit here, so a swipe still goes back.
    if hs.max < 1.0 {
        swipe(&mut h, Side::Left, 150.0);
        assert_eq!(path(&mut h, Side::Left), local_path(&fx, ""));
    }
}
