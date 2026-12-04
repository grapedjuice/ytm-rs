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
    /// Buttons whose release stays out of egui, as their press did (a bit each).
    swallow: u8,
    /// Of those, the ones held when the window lost focus: their release may have gone
    /// elsewhere, so they don't keep it from starting, though one that comes is still kept.
    lost: u8,
    /// Buttons egui heard go down and not yet up. None of these or of `swallow` may be
    /// down, for it to start.
    down: u8,
    /// The Esc that ended it: it stays out of egui till it's let go, repeats and all.
    swallow_esc: bool,
    /// The paste that came with the middle press, for egui if nothing there scrolls.
    paste: Option<Event>,
    /// The same for the click: where, and whether it's been let go yet.
    click: Option<(Pos2, bool)>,
    /// The frame ran to its end and asked whether anything took the scroll. A frame that
    /// returns early (the mini player) doesn't, and then it ends.
    checked: bool,
    /// egui hears where the pointer went, once it's over.
    restore: bool,
    /// The same, a frame late: the paste's frame keeps egui's pointer where it clicked.
    restore_next: bool,
    /// A wheel went through to egui this frame, so the scroll isn't only the nudge.
    wheeled: bool,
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
    Probe { at: Pos2, up: bool, held: bool, moved: bool },
    On { at: Pos2, held: bool, moved: bool },
}

fn bit(button: PointerButton) -> u8 {
    1 << button as u8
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

    /// Ends it, if it's on: the page it scrolls went (back from the keyboard, say).
    pub(super) fn cancel(&mut self) {
        if self.active() {
            self.end();
        }
    }

    fn end(&mut self) {
        // The middle button still down lets go unseen, as its press went.
        if matches!(self.state, State::Probe { held: true, .. } | State::On { held: true, .. }) {
            self.swallow |= bit(PointerButton::Middle);
        }
        self.state = State::Off;
        self.paste = None;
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
        let mut took_middle = false;
        self.wheeled = false;
        self.restore |= std::mem::take(&mut self.restore_next);
        if self.active() && !std::mem::take(&mut self.checked) {
            self.end();
        }
        self.restore_pointer(&mut out, false);
        for e in std::mem::take(events) {
            match e {
                // Held since it ended it, so the same Esc: never one that ends the next.
                Event::Key { key: Key::Escape, pressed, .. } if self.swallow_esc => self.swallow_esc = pressed,
                // The scroll is the marker's meanwhile; a wheel's (or its glide's) would
                // also cloud whether anything took the nudge.
                Event::MouseWheel { .. } if self.active() => {}
                // Dragging with the button held can go past the window's edge, and goes on;
                // otherwise leaving the window ends it.
                Event::PointerGone if self.active() => {
                    self.gone = true;
                    if matches!(self.state, State::Probe { held: false, .. } | State::On { held: false, .. }) {
                        self.end();
                    }
                }
                Event::PointerMoved(p) => {
                    self.pointer = p;
                    self.gone = false;
                    match &mut self.state {
                        State::Off => out.push(e),
                        State::Probe { at, held: true, moved, .. } | State::On { at, held: true, moved } if p.distance(*at) > DEAD_ZONE => *moved = true,
                        _ => {}
                    }
                }
                Event::PointerButton { pos, button, pressed: true, .. } => {
                    // Pressed again, so a release kept for it went elsewhere.
                    self.lost &= !bit(button);
                    if !self.active() {
                        self.swallow &= !bit(button);
                    }
                    if self.active() {
                        // Any click ends it, and does nothing else.
                        self.end();
                        self.swallow |= bit(button);
                        took_middle |= button == PointerButton::Middle;
                    } else if button == PointerButton::Middle && self.down | (self.swallow & !self.lost) == 0 {
                        // egui asks there, wherever the pointer ended up after an earlier one.
                        self.restore = false;
                        self.restore_next = false;
                        self.paste = None;
                        self.click = None;
                        // Only this frame's own end says whether anything took the nudge.
                        self.checked = false;
                        out.push(Event::PointerMoved(pos));
                        self.pointer = pos;
                        self.state = State::Probe { at: pos, up: false, held: true, moved: false };
                        took_middle = true;
                    } else {
                        self.down |= bit(button);
                        out.push(e);
                    }
                }
                Event::PointerButton { button, pressed: false, .. } => {
                    if self.swallow & bit(button) != 0 {
                        self.swallow &= !bit(button);
                        continue;
                    }
                    match &mut self.state {
                        State::Probe { held, .. } if button == PointerButton::Middle => *held = false,
                        // Dragged with the button held: letting go ends it. A plain click
                        // leaves it on.
                        State::On { held, moved: true, .. } if *held && button == PointerButton::Middle => {
                            *held = false;
                            self.end();
                        }
                        State::On { held, .. } if button == PointerButton::Middle => *held = false,
                        State::Off => {
                            self.down &= !bit(button);
                            out.push(e);
                        }
                        _ => {}
                    }
                }
                // On Linux a middle press also pastes the selection: kept back till it's
                // known nothing there scrolls, and dropped with a press that ends it.
                Event::MiddleClickPaste { .. } if took_middle || self.active() => {
                    if matches!(self.state, State::Probe { up: false, .. }) {
                        self.paste = Some(e);
                    }
                }
                // egui-winit marks no repeats, so every Esc till the release is that one.
                Event::Key { key: Key::Escape, pressed: true, .. } if self.active() => {
                    self.end();
                    self.swallow_esc = true;
                }
                // A release that went elsewhere doesn't keep a button down here.
                Event::WindowFocused(false) => {
                    self.down = 0;
                    self.swallow_esc = false;
                    if self.active() {
                        self.end();
                    }
                    // Nor keeps one it took from starting it.
                    self.lost = self.swallow;
                    out.push(e);
                }
                Event::MouseWheel { .. } => {
                    self.wheeled = true;
                    out.push(e);
                }
                Event::PointerGone => {
                    self.gone = true;
                    out.push(e);
                }
                _ => out.push(e),
            }
        }
        self.restore_pointer(&mut out, true);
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

    /// Once it's over, egui hears where the pointer went. A paste kept back goes first,
    /// where it clicked, after the frame's own moves (`last`): a text field takes one only
    /// under egui's pointer.
    fn restore_pointer(&mut self, out: &mut Vec<Event>, last: bool) {
        if !self.restore {
            return;
        }
        // The click before anything of this frame's, its release too.
        if let Some((at, released)) = self.click.take() {
            let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Middle, pressed, modifiers: Modifiers::NONE };
            out.extend([Event::PointerMoved(at), button(true)]);
            if released {
                out.push(button(false));
            } else {
                self.down |= bit(PointerButton::Middle);
            }
        }
        if self.paste.is_some() && !last {
            return;
        }
        self.restore = false;
        if let Some(paste) = self.paste.take() {
            if let Event::MiddleClickPaste { pos, .. } = paste {
                out.push(Event::PointerMoved(pos));
            }
            out.push(paste);
            self.restore_next = true;
            return;
        }
        out.push(if self.gone { Event::PointerGone } else { Event::PointerMoved(self.pointer) });
    }

    /// Tells the frame whether its scroll is only the nudge, for [`probing`], and whether
    /// it's all this one's, for [`wheel_y`].
    pub(super) fn tell(&self, ctx: &egui::Context) {
        // A wheel turned meanwhile never reaches egui, so all of it is this one's.
        let ours = self.active();
        let probing = matches!(self.state, State::Probe { .. }) && !self.wheeled;
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::unique("autoscroll-probing"), probing);
            d.insert_temp(egui::Id::unique("autoscroll-ours"), ours);
        });
    }

    /// After the frame: whether anything took the nudge, and the marker.
    pub(super) fn after_frame(&mut self, ctx: &egui::Context) {
        self.checked = true;
        // The window manager takes a window's drag or resize, and the release with it.
        let os = |c: &egui::ViewportCommand| matches!(c, egui::ViewportCommand::StartDrag | egui::ViewportCommand::BeginResize(_));
        if ctx.viewport(|v| v.commands.iter().any(os)) {
            self.down &= !bit(PointerButton::Primary);
        }
        // Whatever scrolled took its move and left none for the next one out. A glide
        // still going from the wheel is no sign: it stays, as nothing took it either.
        let taken = self.sent != 0.0 && ctx.input(|i| i.smooth_scroll_delta.y.abs() < PROBE * 0.5);
        if let State::Probe { at, up, held, moved } = self.state {
            self.state = match (taken, up) {
                // Pressed, dragged and let go before it knew: that was the whole of it.
                (true, _) if !held && moved => {
                    self.restore = true;
                    self.paste = None;
                    State::Off
                }
                (true, _) => {
                    self.paste = None;
                    State::On { at, held, moved }
                }
                (false, false) => State::Probe { at, up: true, held, moved },
                // Nothing here scrolls: egui hears the click after all (a menu open
                // elsewhere closes), and its release when it comes.
                (false, true) => {
                    self.restore = true;
                    self.click = Some((at, !held));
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

/// Whether this frame's scroll is only the nudge asking whether anything scrolls: a list
/// that stops following along once it's scrolled (the lyrics) goes on following.
pub(super) fn probing(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::unique("autoscroll-probing"))).unwrap_or(false)
}

/// The wheel's scroll, for a control that turns it into something else (the volume): none
/// of this one's, the nudge or what a page under it left over.
pub(super) fn wheel_y(ui: &egui::Ui) -> f32 {
    let ours = ui.ctx().data(|d| d.get_temp(egui::Id::unique("autoscroll-ours"))).unwrap_or(false);
    if ours { 0.0 } else { ui.input(|i| i.smooth_scroll_delta.y) }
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
        // egui hears the click after all, then its release, and where the pointer is.
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Middle, false, AT)], false);
        let buttons: Vec<bool> = seen.iter().filter_map(|e| if let Event::PointerButton { pressed, .. } = e { Some(*pressed) } else { None }).collect();
        assert_eq!(buttons, [true, false], "{seen:?}");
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
    fn pressed_dragged_and_let_go_before_it_knew_ends_it() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        // Over something that only takes the nudge up, so it knows on the second frame.
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), Event::PointerMoved(AT + vec2(0.0, 80.0)), press(PointerButton::Middle, false, AT + vec2(0.0, 80.0))], false);
        frame(&mut a, &ctx, vec![], true);
        assert!(!a.active());
    }

    #[test]
    fn leaving_the_window_ends_it_unless_the_button_is_held() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        frame(&mut a, &ctx, vec![Event::PointerGone], true);
        assert!(a.active());
        frame(&mut a, &ctx, vec![Event::PointerMoved(AT), press(PointerButton::Middle, false, AT)], true);
        assert!(a.active());
        let seen = frame(&mut a, &ctx, vec![Event::PointerGone], true);
        assert!(!a.active());
        assert!(seen.iter().any(|e| matches!(e, Event::PointerGone)));
    }

    #[test]
    fn the_click_that_ended_it_still_down_keeps_it_from_starting_and_lets_go_unseen() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        frame(&mut a, &ctx, vec![press(PointerButton::Primary, true, AT)], true);
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        assert!(!a.active());
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Primary, false, AT), press(PointerButton::Middle, false, AT)], true);
        assert!(matches!(seen[..], [Event::PointerButton { button: PointerButton::Middle, pressed: false, .. }]), "{seen:?}");
    }

    #[test]
    fn it_doesnt_start_while_another_button_is_down() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Primary, true, AT), press(PointerButton::Middle, true, AT)], true);
        assert!(!a.active());
        assert_eq!(seen.iter().filter(|e| matches!(e, Event::PointerButton { .. })).count(), 2);
        frame(&mut a, &ctx, vec![press(PointerButton::Primary, false, AT), press(PointerButton::Middle, false, AT)], true);
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        assert!(a.active());
    }

    #[test]
    fn the_middle_press_it_takes_pastes_nothing() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let paste = Event::MiddleClickPaste { pos: AT, text: "x".into() };
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), paste.clone()], true);
        assert!(!seen.iter().any(|e| matches!(e, Event::MiddleClickPaste { .. })));
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Middle, false, AT), press(PointerButton::Middle, true, AT), paste], true);
        assert!(!a.active());
        assert!(!seen.iter().any(|e| matches!(e, Event::MiddleClickPaste { .. })));
    }

    #[test]
    fn the_esc_that_ends_it_repeats_and_lets_go_unseen() {
        let key = |pressed, repeat| Event::Key { key: Key::Escape, physical_key: None, pressed, repeat, modifiers: Modifiers::NONE };
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        frame(&mut a, &ctx, vec![key(true, false)], true);
        let seen = frame(&mut a, &ctx, vec![key(true, false), key(true, false), key(false, false)], true);
        assert!(!seen.iter().any(|e| matches!(e, Event::Key { .. })));
        // The next Esc is egui's again.
        let seen = frame(&mut a, &ctx, vec![key(true, false)], true);
        assert!(seen.iter().any(|e| matches!(e, Event::Key { .. })));
    }

    #[test]
    fn a_wheel_glide_still_going_doesnt_pass_for_something_that_scrolls() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let mut ev = vec![press(PointerButton::Middle, true, AT)];
        a.filter(&mut ev, None, 1.0 / 60.0);
        for _ in 0..2 {
            ctx.run_pass(egui::RawInput::default(), |ctx| {
                // What's left of an earlier wheel spin, that nothing here takes.
                ctx.input_mut(|i| i.smooth_scroll_delta.y += 3.0);
                a.after_frame(ctx);
            })
            .textures_delta
            .clear();
            a.filter(&mut Vec::new(), None, 1.0 / 60.0);
        }
        assert!(!a.active());
    }

    #[test]
    fn a_frame_that_never_checks_ends_it() {
        let mut a = Autoscroll::default();
        let mut ev = vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)];
        a.filter(&mut ev, None, 1.0 / 60.0);
        // The mini player returned before the check: nothing more goes out after this.
        let mut ev = Vec::new();
        assert!(!a.filter(&mut ev, None, 1.0 / 60.0));
        assert!(!a.active());
        assert_eq!(wheel_sum(&ev), 0.0);
    }

    #[test]
    fn esc_while_the_middle_button_is_held_keeps_its_release_too() {
        let esc = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        frame(&mut a, &ctx, vec![esc], true);
        assert!(!a.active());
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Primary, true, AT), press(PointerButton::Middle, false, AT)], true);
        assert!(matches!(seen[..], [Event::PointerButton { button: PointerButton::Primary, pressed: true, .. }]), "{seen:?}");
    }

    #[test]
    fn a_release_that_never_came_doesnt_take_the_next_click() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        frame(&mut a, &ctx, vec![press(PointerButton::Primary, true, AT)], true);
        // Its release went to another window; the next click is egui's, both ways.
        let seen = frame(&mut a, &ctx, vec![press(PointerButton::Primary, true, AT), press(PointerButton::Primary, false, AT)], true);
        assert_eq!(seen.iter().filter(|e| matches!(e, Event::PointerButton { .. })).count(), 2);
    }

    #[test]
    fn where_nothing_scrolls_the_paste_goes_on_where_it_clicked() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let paste = Event::MiddleClickPaste { pos: AT, text: "x".into() };
        let away = AT + vec2(80.0, 0.0);
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), paste], false);
        frame(&mut a, &ctx, vec![Event::PointerMoved(away)], false);
        assert!(!a.active());
        // Moved again meanwhile: the paste still goes where it clicked.
        let seen = frame(&mut a, &ctx, vec![Event::PointerMoved(away)], false);
        assert!(matches!(seen[..], [Event::PointerMoved(_), Event::PointerButton { pressed: true, .. }, Event::PointerMoved(_), Event::PointerMoved(p), Event::MiddleClickPaste { .. }] if p == AT), "{seen:?}");
        let seen = frame(&mut a, &ctx, vec![], false);
        assert!(matches!(seen[..], [Event::PointerMoved(p)] if p == away), "{seen:?}");
    }

    #[test]
    fn a_release_lost_to_another_window_doesnt_keep_it_from_starting() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        frame(&mut a, &ctx, vec![press(PointerButton::Primary, true, AT), Event::WindowFocused(false)], true);
        frame(&mut a, &ctx, vec![Event::WindowFocused(true), press(PointerButton::Middle, true, AT)], true);
        assert!(a.active());
    }

    #[test]
    fn a_window_drag_doesnt_keep_the_left_button_down() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let mut ev = vec![press(PointerButton::Primary, true, AT)];
        a.filter(&mut ev, None, 1.0 / 60.0);
        ctx.run_pass(egui::RawInput { events: ev, ..Default::default() }, |ctx| {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            a.after_frame(ctx);
        })
        .textures_delta
        .clear();
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        assert!(a.active());
    }

    #[test]
    fn a_release_that_comes_back_after_focus_still_stays_out() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT)], true);
        frame(&mut a, &ctx, vec![Event::WindowFocused(false)], true);
        assert!(!a.active());
        let seen = frame(&mut a, &ctx, vec![Event::WindowFocused(true), press(PointerButton::Primary, true, AT), press(PointerButton::Middle, false, AT)], true);
        assert!(!seen.iter().any(|e| matches!(e, Event::PointerButton { button: PointerButton::Middle, .. })), "{seen:?}");
    }

    #[test]
    fn the_esc_held_since_it_ended_doesnt_end_the_next() {
        let esc = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        frame(&mut a, &ctx, vec![esc.clone()], true);
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        frame(&mut a, &ctx, vec![esc], true);
        assert!(a.active());
    }

    #[test]
    fn a_wheel_with_the_press_is_more_than_the_nudge() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let wheel = Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, 40.0), phase: TouchPhase::Move, modifiers: Modifiers::NONE, source: MouseWheelSource::Wheel };
        let mut ev = vec![wheel, press(PointerButton::Middle, true, AT)];
        a.filter(&mut ev, None, 1.0 / 60.0);
        a.tell(&ctx);
        assert!(!probing(&ctx));
        let mut ev = Vec::new();
        a.checked = true;
        a.filter(&mut ev, None, 1.0 / 60.0);
        a.tell(&ctx);
        assert!(probing(&ctx));
    }

    #[test]
    fn another_page_ends_it() {
        let mut a = Autoscroll { state: State::On { at: AT, held: true, moved: false }, ..Autoscroll::default() };
        a.cancel();
        assert!(!a.active());
        // The middle button still held lets go unseen.
        let mut ev = vec![press(PointerButton::Middle, false, AT)];
        a.filter(&mut ev, None, 1.0 / 60.0);
        assert!(!ev.iter().any(|e| matches!(e, Event::PointerButton { .. })));
    }

    #[test]
    fn the_volume_hears_none_of_its_scroll() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        let ours = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("autoscroll-ours"))).unwrap_or(false);
        let mut ev = vec![press(PointerButton::Middle, true, AT)];
        a.filter(&mut ev, None, 1.0 / 60.0);
        a.tell(&ctx);
        assert!(ours(&ctx));
        a.state = State::On { at: AT, held: true, moved: false };
        a.checked = true;
        a.filter(&mut Vec::new(), None, 1.0 / 60.0);
        a.tell(&ctx);
        assert!(ours(&ctx) && !probing(&ctx));
        a.state = State::Off;
        a.filter(&mut Vec::new(), None, 1.0 / 60.0);
        a.tell(&ctx);
        assert!(!ours(&ctx));
    }

    #[test]
    fn the_wheel_waits_while_it_is_on() {
        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(&mut a, &ctx, vec![press(PointerButton::Middle, true, AT), press(PointerButton::Middle, false, AT)], true);
        let wheel = Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, 40.0), phase: TouchPhase::Move, modifiers: Modifiers::NONE, source: MouseWheelSource::Wheel };
        let seen = frame(&mut a, &ctx, vec![wheel], true);
        assert_eq!(wheel_sum(&seen), 0.0);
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
