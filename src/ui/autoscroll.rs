//! Middle-click autoscroll, as in a browser (#478): a middle click over something that
//! scrolls puts a marker there, and the further the pointer goes above or below it, the
//! faster that scrolls. Another click or Esc ends it; so does letting go of the middle
//! button after dragging with it held.
//!
//! It works on the window's input, before egui sees it, so every scrolling list and page
//! gets it the same way the wheel does: the clicks and moves meanwhile stay out of egui,
//! whose pointer stays on the marker, and the scroll goes in as wheel moves there. Whether
//! anything there scrolls is asked the same way: a nudge too small to see, down and then
//! up, and whether something took it.

use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, vec2};

use crate::theme;

/// Within this many points of the marker, nothing scrolls.
const DEAD_ZONE: f32 = 14.0;
/// The nudge that asks whether anything under the click scrolls (points).
const PROBE: f32 = 0.05;
/// Points a second, a point past the dead zone; it gains a little more per point after.
const SPEED: f32 = 5.0;
const ACCEL: f32 = 0.04;
const MAX_SPEED: f32 = 6000.0;
/// With smooth scrolling on, the speed eases into a change over about this long (s).
const EASE: f32 = 0.08;

#[derive(Default)]
pub(super) struct Autoscroll {
    state: State,
    /// Where the pointer really is. egui's stays on the marker meanwhile.
    pointer: Pos2,
    /// The release of the click that ended it, kept out of egui like its press.
    swallow_release: Option<PointerButton>,
    /// egui hears where the pointer went, once it's over.
    restore: bool,
    /// The pointer left the window meanwhile.
    gone: bool,
    speed: f32,
    /// When the last frame's input came, for how long each step lasts.
    last: Option<f64>,
    /// This frame's scroll, to see at its end whether anything took it.
    sent: f32,
    pub(super) smooth: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum State {
    #[default]
    Off,
    /// Asking whether anything under `at` scrolls: down first, then `up`.
    Probe { at: Pos2, up: bool, held: bool },
    On { at: Pos2, held: bool, moved: bool },
}

/// How fast (points a second, down positive) the page scrolls with the pointer `dy`
/// below the marker.
fn speed(dy: f32) -> f32 {
    let past = (dy.abs() - DEAD_ZONE).max(0.0);
    ((SPEED * past + ACCEL * past * past).min(MAX_SPEED)).copysign(dy)
}

impl Autoscroll {
    pub(super) fn active(&self) -> bool {
        self.state != State::Off
    }

    fn end(&mut self) {
        self.state = State::Off;
        self.speed = 0.0;
        self.restore = true;
    }

    /// Takes the frame's clicks and moves while it's on, and adds its scroll. True while
    /// it needs the next frame. `now` is the input's time; without it each step is `predicted`.
    pub(super) fn filter(&mut self, events: &mut Vec<Event>, now: Option<f64>, predicted: f32) -> bool {
        let dt = match (now, self.last) {
            (Some(now), Some(last)) if now > last => (now - last) as f32,
            _ => predicted,
        }
        .clamp(0.001, 0.05);
        self.last = now;
        self.sent = 0.0;
        let mut out = Vec::with_capacity(events.len());
        self.restore_pointer(&mut out);
        for e in std::mem::take(events) {
            match e {
                // Dragging with the button held can go past the window's edge, and goes on.
                Event::PointerGone if self.active() => self.gone = true,
                Event::PointerMoved(p) => {
                    self.pointer = p;
                    self.gone = false;
                    match &mut self.state {
                        State::Off => out.push(e),
                        State::On { at, held: true, moved } if p.distance(*at) > DEAD_ZONE => *moved = true,
                        _ => {}
                    }
                }
                Event::PointerButton { pos, button, pressed: true, .. } => {
                    if self.active() {
                        // Any click ends it, and does nothing else.
                        self.end();
                        self.swallow_release = Some(button);
                    } else if button == PointerButton::Middle {
                        self.pointer = pos;
                        self.state = State::Probe { at: pos, up: false, held: true };
                    } else {
                        out.push(e);
                    }
                }
                Event::PointerButton { button, pressed: false, .. } => {
                    if self.swallow_release == Some(button) {
                        self.swallow_release = None;
                        continue;
                    }
                    match &mut self.state {
                        State::Probe { held, .. } if button == PointerButton::Middle => *held = false,
                        // Dragged with the button held: letting go ends it. A plain click
                        // leaves it on.
                        State::On { held: true, moved: true, .. } if button == PointerButton::Middle => self.end(),
                        State::On { held, .. } if button == PointerButton::Middle => *held = false,
                        State::Off => out.push(e),
                        _ => {}
                    }
                }
                Event::Key { key: Key::Escape, pressed: true, .. } if self.active() => self.end(),
                Event::WindowFocused(false) if self.active() => {
                    self.end();
                    out.push(e);
                }
                Event::PointerGone => {
                    self.gone = true;
                    out.push(e);
                }
                _ => out.push(e),
            }
        }
        self.restore_pointer(&mut out);
        match self.state {
            State::Off => {}
            State::Probe { up, .. } => self.sent = if up { PROBE } else { -PROBE },
            State::On { at, .. } => {
                let target = speed(self.pointer.y - at.y);
                self.speed = if self.smooth { self.speed + (target - self.speed) * (1.0 - (-dt / EASE).exp()) } else { target };
                // Wheel moves are the other way round: positive scrolls up.
                self.sent = -self.speed * dt;
            }
        }
        // egui smooths a wheel move of 8 points or more, so this goes in smaller steps.
        let n = (self.sent.abs() / 7.5).ceil();
        for _ in 0..n as usize {
            out.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, self.sent / n),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
                source: MouseWheelSource::Wheel,
            });
        }
        *events = out;
        match self.state {
            State::Off => false,
            State::Probe { .. } => true,
            State::On { .. } => self.speed.abs() > 0.5,
        }
    }

    /// Once it's over, egui hears where the pointer went.
    fn restore_pointer(&mut self, out: &mut Vec<Event>) {
        if std::mem::take(&mut self.restore) {
            out.push(if self.gone { Event::PointerGone } else { Event::PointerMoved(self.pointer) });
        }
    }

    /// After the frame: whether anything took the nudge, and the marker.
    pub(super) fn after_frame(&mut self, ctx: &egui::Context) {
        // Whatever scrolled took its move: egui hands what's left to the next one out.
        let taken = self.sent != 0.0 && ctx.input(|i| (i.smooth_scroll_delta.y - self.sent).abs() > PROBE * 0.5);
        if let State::Probe { at, up, held } = self.state {
            self.state = match (taken, up) {
                (true, _) => State::On { at, held, moved: false },
                (false, false) => State::Probe { at, up: true, held },
                // Nothing here scrolls. A middle button still down lets go unseen.
                (false, true) => {
                    self.restore = true;
                    if held {
                        self.swallow_release = Some(PointerButton::Middle);
                    }
                    State::Off
                }
            };
            ctx.request_repaint();
        }
        let State::On { at, .. } = self.state else {
            if self.restore {
                ctx.request_repaint();
            }
            return;
        };
        let dy = self.pointer.y - at.y;
        ctx.set_cursor_icon(if dy.abs() <= DEAD_ZONE {
            egui::CursorIcon::ResizeVertical
        } else if dy < 0.0 {
            egui::CursorIcon::ResizeNorth
        } else {
            egui::CursorIcon::ResizeSouth
        });
        paint_marker(ctx, at, dy);
    }

    #[cfg(test)]
    fn anchor(&self) -> Option<Pos2> {
        match self.state {
            State::Off => None,
            State::Probe { at, .. } | State::On { at, .. } => Some(at),
        }
    }
}

/// A round marker with an arrow up and one down, the way it's going brighter.
fn paint_marker(ctx: &egui::Context, at: Pos2, dy: f32) {
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("autoscroll")));
    let fg = theme::text();
    painter.circle(at, 15.0, theme::panel(0.92), egui::Stroke::new(1.0, theme::with_alpha(fg, 0.35)));
    painter.circle_filled(at, 2.0, theme::with_alpha(fg, 0.8));
    for dir in [-1.0f32, 1.0] {
        let lit = dy * dir > DEAD_ZONE;
        let tip = at + vec2(0.0, 10.0 * dir);
        let base = at.y + 5.0 * dir;
        let arrow = vec![tip, egui::pos2(at.x - 4.5, base), egui::pos2(at.x + 4.5, base)];
        painter.add(egui::Shape::convex_polygon(arrow, theme::with_alpha(fg, if lit { 1.0 } else { 0.55 }), egui::Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(button: PointerButton, pressed: bool, pos: Pos2) -> Event {
        Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }
    }

    fn wheel_sum(events: &[Event]) -> f32 {
        events.iter().map(|e| if let Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum()
    }

    /// Runs a frame through egui as a page that scrolls (or doesn't) would: its residual
    /// wheel move is what nothing took.
    fn frame(a: &mut Autoscroll, ctx: &egui::Context, events: Vec<Event>, scrolls: bool) -> Vec<Event> {
        let mut events = events;
        a.filter(&mut events, None, 1.0 / 60.0);
        let raw = egui::RawInput { events: events.clone(), ..Default::default() };
        ctx.run_pass(raw, |ctx| {
            if scrolls {
                ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
            }
            a.after_frame(ctx);
        })
        .textures_delta
        .clear();
        events
    }

    const AT: Pos2 = egui::pos2(300.0, 300.0);

    #[test]
    fn a_middle_click_over_a_page_that_scrolls_starts_it_out_of_egui_sight() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let seen = frame(&mut a, &ctx, vec![Event::PointerMoved(AT), press(PointerButton::Middle, true, AT)], true);
        assert!(!seen.iter().any(|e| matches!(e, Event::PointerButton { .. })));
        assert_eq!(a.anchor(), Some(AT));
        assert!(matches!(a.state, State::On { .. }));
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Middle, false, AT)], true);
        assert!(!seen.iter().any(|e| matches!(e, Event::PointerButton { .. })));
        // A plain click leaves it on.
        assert!(a.active());
    }

    #[test]
    fn over_something_that_doesnt_scroll_it_asks_both_ways_then_lets_go() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], false);
        assert!(matches!(a.state, State::Probe { up: true, .. }));
        frame(&mut a, &ctx, vec![], false);
        assert!(!a.active());
        // The button's release stays out of egui, as its press did, and egui hears
        // where the pointer is.
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Middle, false, AT)], false);
        assert!(!seen.iter().any(|e| matches!(e, Event::PointerButton { .. })));
        assert!(seen.iter().any(|e| matches!(e, Event::PointerMoved(_))));
    }

    #[test]
    fn it_scrolls_faster_the_further_the_pointer_goes_and_not_near_the_marker() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        let near = wheel_sum(&frame(&mut a, &ctx, vec![Event::PointerMoved(AT + vec2(0.0, DEAD_ZONE - 1.0))], true));
        let some = wheel_sum(&frame(&mut a, &ctx, vec![Event::PointerMoved(AT + vec2(0.0, 60.0))], true));
        let more = wheel_sum(&frame(&mut a, &ctx, vec![Event::PointerMoved(AT + vec2(0.0, 200.0))], true));
        let up = wheel_sum(&frame(&mut a, &ctx, vec![Event::PointerMoved(AT - vec2(0.0, 200.0))], true));
        assert_eq!(near, 0.0);
        // Below the marker scrolls down, which is a negative wheel move.
        assert!(some < 0.0 && more < some, "{some} {more}");
        assert!(up > 0.0);
    }

    #[test]
    fn egui_keeps_the_pointer_on_the_marker_meanwhile() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        let seen = frame(&mut a, &ctx, vec![Event::PointerMoved(AT + vec2(0.0, 100.0))], true);
        assert!(!seen.iter().any(|e| matches!(e, Event::PointerMoved(_))));
    }

    #[test]
    fn any_click_or_esc_ends_it_and_does_nothing_else() {
        let esc = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        // With each, how many of the three buttons' releases egui then hears.
        for (end, heard) in [(press(PointerButton::Primary, true, AT), 2), (press(PointerButton::Secondary, true, AT), 2), (press(PointerButton::Middle, true, AT), 2), (esc, 3)] {
            let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
            frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
            let seen = frame(&mut a, &ctx, vec![end], true);
            assert!(!a.active());
            assert!(!seen.iter().any(|e| matches!(e, Event::PointerButton { .. } | Event::Key { .. })));
            // The click's release stays out too; the rest go on.
            let seen = frame(&mut a, &ctx, vec![press(PointerButton::Primary, false, AT), press(PointerButton::Secondary, false, AT), press(PointerButton::Middle, false, AT)], true);
            assert_eq!(seen.iter().filter(|e| matches!(e, Event::PointerButton { .. })).count(), heard);
        }
    }

    #[test]
    fn letting_go_after_dragging_with_the_button_held_ends_it() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        frame(&mut a, &ctx, vec![Event::PointerMoved(AT + vec2(0.0, 80.0))], true);
        assert!(a.active());
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Middle, false, AT + vec2(0.0, 80.0))], true);
        assert!(!a.active());
        assert!(!seen.iter().any(|e| matches!(e, Event::PointerButton { .. })));
    }

    #[test]
    fn smooth_scrolling_eases_into_the_speed_and_off_jumps_to_it() {
        let run = |smooth: bool| {
            let (mut a, ctx) = (Autoscroll { smooth, ..Default::default() }, egui::Context::default());
            frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
            wheel_sum(&frame(&mut a, &ctx, vec![Event::PointerMoved(AT + vec2(0.0, 100.0))], true))
        };
        assert!(run(true).abs() < run(false).abs());
        assert!((run(false) + speed(100.0) / 60.0).abs() < 0.01);
    }
}
