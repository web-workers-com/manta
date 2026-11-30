//! Two-finger swipe on the trackpad (or one finger on a Magic Mouse) goes
//! back and forward in the pane under the pointer, like "Swipe between
//! pages" in Safari: the fingers move right for back, left for forward, and
//! the step happens when they lift. Only precise (trackpad) scrolling
//! counts; a mouse's tilt wheel and the momentum after lifting don't. Over
//! a view that scrolls sideways itself (columns, the gallery's filmstrip)
//! it only acts once that content is at its edge when the swipe starts.

use eframe::egui::{self, Event, MouseWheelSource, TouchPhase};

use crate::prefs::NavStep;

/// Horizontal travel (points) a swipe needs to go back or forward.
pub const THRESHOLD: f32 = 90.0;
/// Travel before the direction is decided (sideways or a normal scroll).
const DECIDE: f32 = 10.0;

/// A view that scrolls sideways, as drawn in the last frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HScroll {
    pub rect: egui::Rect,
    pub offset: f32,
    pub max: f32,
}

impl HScroll {
    pub fn of(out: &egui::scroll_area::ScrollAreaOutput<impl Sized>) -> Self {
        HScroll {
            rect: out.inner_rect,
            offset: out.state.clamped_offset().x,
            max: (out.content_size.x - out.inner_rect.width()).max(0.0),
        }
    }

    /// May a swipe starting at `pos` take `step`? Outside the view, or
    /// when its content fits, always; else only from the matching edge.
    fn allows(&self, pos: egui::Pos2, step: NavStep) -> bool {
        if !self.rect.contains(pos) || self.max < 1.0 {
            return true;
        }
        match step {
            NavStep::Back => self.offset <= 0.5,
            NavStep::Forward => self.offset >= self.max - 0.5,
        }
    }
}

/// Where a swipe started: the pane, and the steps it may take there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start<S> {
    pub side: S,
    pub back: bool,
    pub forward: bool,
}

impl<S> Start<S> {
    pub fn at(side: S, pos: egui::Pos2, hscroll: Option<&HScroll>) -> Self {
        let ok = |step| hscroll.is_none_or(|h| h.allows(pos, step));
        Start {
            side,
            back: ok(NavStep::Back),
            forward: ok(NavStep::Forward),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Lock {
    Undecided,
    Sideways,
    /// A normal scroll (or not over a pane): ignored to its end.
    Ignored,
}

#[derive(Debug, Clone, Copy)]
struct Gesture<S> {
    start: Option<Start<S>>,
    dx: f32,
    dy: f32,
    lock: Lock,
}

#[derive(Debug, Default)]
pub struct Swipe<S> {
    gesture: Option<Gesture<S>>,
}

impl<S: Copy> Swipe<S> {
    /// Feed this frame's events. `start` names the pane under the pointer
    /// when a swipe begins (`None`: not over a pane, or swiping is off).
    /// Returns the step to take once the fingers lift.
    pub fn feed(
        &mut self,
        events: &[Event],
        mut start: impl FnMut() -> Option<Start<S>>,
    ) -> Option<(S, NavStep)> {
        let mut out = None;
        for ev in events {
            let Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta,
                phase,
                source: MouseWheelSource::Trackpad,
                ..
            } = ev
            else {
                continue;
            };
            match phase {
                TouchPhase::Start => {
                    self.gesture = Some(Gesture {
                        start: start(),
                        dx: delta.x,
                        dy: delta.y,
                        lock: Lock::Undecided,
                    });
                }
                TouchPhase::Move => {
                    if let Some(g) = &mut self.gesture {
                        g.dx += delta.x;
                        g.dy += delta.y;
                    }
                }
                TouchPhase::End | TouchPhase::Cancel => {
                    if let Some(g) = self.gesture.take() {
                        if *phase == TouchPhase::End {
                            out = g.step().or(out);
                        }
                    }
                }
            }
            if let Some(g) = &mut self.gesture {
                g.decide();
            }
        }
        out
    }

    /// The swipe in progress: its pane, step and how far along (0..=1).
    pub fn hint(&self) -> Option<(S, NavStep, f32)> {
        let g = self.gesture.as_ref()?;
        let (start, step) = g.target()?;
        Some((start.side, step, (g.dx.abs() / THRESHOLD).min(1.0)))
    }
}

impl<S: Copy> Gesture<S> {
    fn decide(&mut self) {
        if self.lock != Lock::Undecided || self.dx.abs() + self.dy.abs() < DECIDE {
            return;
        }
        self.lock = if self.start.is_some() && self.dx.abs() > 2.0 * self.dy.abs() {
            Lock::Sideways
        } else {
            Lock::Ignored
        };
    }

    /// The pane and step this sideways swipe aims at, if it may take it.
    /// Fingers to the right move the content right: back.
    fn target(&self) -> Option<(Start<S>, NavStep)> {
        if self.lock != Lock::Sideways || self.dx == 0.0 {
            return None;
        }
        let start = self.start?;
        let step = if self.dx > 0.0 {
            NavStep::Back
        } else {
            NavStep::Forward
        };
        let ok = match step {
            NavStep::Back => start.back,
            NavStep::Forward => start.forward,
        };
        ok.then_some((start, step))
    }

    fn step(&self) -> Option<(S, NavStep)> {
        let (start, step) = self.target()?;
        (self.dx.abs() >= THRESHOLD).then_some((start.side, step))
    }
}

/// System Settings → Trackpad → More Gestures → "Swipe between pages".
#[cfg(all(target_os = "macos", not(test)))]
pub fn system_enabled() -> bool {
    objc2_app_kit::NSEvent::isSwipeTrackingFromScrollEventsEnabled()
}

#[cfg(any(not(target_os = "macos"), test))]
pub fn system_enabled() -> bool {
    true
}

/// A round arrow at the pane's edge while swiping, growing with the swipe;
/// solid once letting go would take the step.
pub fn paint_hint(ctx: &egui::Context, pane: egui::Rect, step: NavStep, progress: f32) {
    if progress <= 0.0 {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("swipe-hint"),
    ));
    let visuals = ctx.global_style().visuals.clone();
    let r = 22.0;
    let travel = (r * 2.0 + 8.0) * progress;
    let x = match step {
        NavStep::Back => pane.left() - r + travel,
        NavStep::Forward => pane.right() + r - travel,
    };
    let center = egui::pos2(x, pane.center().y);
    let done = progress >= 1.0;
    let (fill, text) = if done {
        (visuals.selection.bg_fill, egui::Color32::WHITE)
    } else {
        (
            visuals.widgets.inactive.weak_bg_fill,
            visuals.widgets.inactive.fg_stroke.color,
        )
    };
    painter.circle_filled(center, r, fill);
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        match step {
            NavStep::Back => crate::icons::ARROW_LEFT,
            NavStep::Forward => crate::icons::ARROW_RIGHT,
        },
        egui::FontId::proportional(20.0),
        text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{vec2, Modifiers, MouseWheelUnit, Vec2};

    fn wheel(phase: TouchPhase, delta: Vec2, source: MouseWheelSource) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta,
            phase,
            source,
            modifiers: Modifiers::NONE,
        }
    }

    /// A whole trackpad gesture: start, `moves` steps of `d`, lift.
    fn gesture(d: Vec2, moves: usize) -> Vec<Event> {
        let t = MouseWheelSource::Trackpad;
        let mut v = vec![wheel(TouchPhase::Start, Vec2::ZERO, t)];
        v.extend((0..moves).map(|_| wheel(TouchPhase::Move, d, t)));
        v.push(wheel(TouchPhase::End, Vec2::ZERO, t));
        v
    }

    fn here() -> Option<Start<u8>> {
        Some(Start {
            side: 1,
            back: true,
            forward: true,
        })
    }

    #[test]
    fn right_is_back_left_is_forward() {
        let mut s = Swipe::default();
        assert_eq!(
            s.feed(&gesture(vec2(10.0, 0.0), 12), here),
            Some((1, NavStep::Back))
        );
        assert_eq!(
            s.feed(&gesture(vec2(-10.0, 1.0), 12), here),
            Some((1, NavStep::Forward))
        );
    }

    #[test]
    fn too_short_or_mostly_vertical_does_nothing() {
        let mut s = Swipe::default();
        assert_eq!(s.feed(&gesture(vec2(10.0, 0.0), 5), here), None);
        // A vertical scroll that drifts sideways later stays a scroll.
        let mut ev = gesture(vec2(0.0, 10.0), 3);
        ev.splice(4..4, gesture(vec2(20.0, 0.0), 10)[1..11].to_vec());
        assert_eq!(s.feed(&ev, here), None);
        assert_eq!(s.feed(&gesture(vec2(10.0, 8.0), 20), here), None);
    }

    #[test]
    fn swiping_back_before_lifting_cancels() {
        let mut s = Swipe::default();
        let mut ev = gesture(vec2(10.0, 0.0), 12);
        let end = ev.pop().unwrap();
        s.feed(&ev, here);
        assert_eq!(
            s.hint().map(|(_, st, p)| (st, p)),
            Some((NavStep::Back, 1.0))
        );
        let back: Vec<_> = (0..8)
            .map(|_| {
                wheel(
                    TouchPhase::Move,
                    vec2(-10.0, 0.0),
                    MouseWheelSource::Trackpad,
                )
            })
            .chain([end])
            .collect();
        assert_eq!(s.feed(&back, here), None);
        assert_eq!(s.hint(), None);
    }

    #[test]
    fn mouse_wheel_momentum_and_off_do_nothing() {
        let mut s = Swipe::default();
        let as_source = |src| {
            gesture(vec2(10.0, 0.0), 12)
                .into_iter()
                .map(|e| match e {
                    Event::MouseWheel { phase, delta, .. } => wheel(phase, delta, src),
                    e => e,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(s.feed(&as_source(MouseWheelSource::Wheel), here), None);
        assert_eq!(s.feed(&as_source(MouseWheelSource::Momentum), here), None);
        // Not over a pane, or "Swipe between pages" off.
        assert_eq!(
            s.feed(&gesture(vec2(10.0, 0.0), 12), || None::<Start<u8>>),
            None
        );
        // Momentum after the lift doesn't add a second step.
        let mut ev = gesture(vec2(10.0, 0.0), 12);
        ev.extend((0..20).map(|_| {
            wheel(
                TouchPhase::Move,
                vec2(10.0, 0.0),
                MouseWheelSource::Momentum,
            )
        }));
        assert_eq!(s.feed(&ev, here), Some((1, NavStep::Back)));
    }

    #[test]
    fn sideways_content_only_from_its_edge() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let inside = egui::pos2(100.0, 100.0);
        let h = |offset| HScroll {
            rect,
            offset,
            max: 200.0,
        };
        let s = |offset| Start::at(0u8, inside, Some(&h(offset)));
        assert_eq!((s(0.0).back, s(0.0).forward), (true, false));
        assert_eq!((s(200.0).back, s(200.0).forward), (false, true));
        assert_eq!((s(80.0).back, s(80.0).forward), (false, false));
        // Outside it, or content that fits: both.
        let out = Start::at(0u8, egui::pos2(100.0, 350.0), Some(&h(80.0)));
        assert!(out.back && out.forward);
        let fits = HScroll { max: 0.0, ..h(0.0) };
        let f = Start::at(0u8, inside, Some(&fits));
        assert!(f.back && f.forward);

        let mut sw = Swipe::default();
        let from_middle = || Some(s(80.0));
        assert_eq!(sw.feed(&gesture(vec2(10.0, 0.0), 12), from_middle), None);
        assert_eq!(sw.hint(), None);
    }
}
