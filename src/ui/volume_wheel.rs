//! The mouse wheel over the cover, in Now playing and the mini player, sets the volume, as
//! over the volume itself.
//!
//! As over a seek bar (`seek_wheel`), the cover takes the frame's wheel events before
//! smooth scrolling sees them: the volume moves by what the wheel turned, not by a glide or
//! a coast, and nothing scrolls under the cover. A scroll is the cover's only if it starts
//! there, and then all of it is, until the wheel rests: one that starts over the lyrics or a
//! seek bar never sets the volume, and one that starts on the cover never scrolls or seeks.
//! A touchpad flick sets the volume while the fingers move, not as it coasts on after.

use egui::{Event, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchPhase};

use super::App;
use super::wheel::{NOTCH_PX, PAUSE, TOUCHPAD_SCALE};

/// How far a notch of the wheel, or Volume up / down, can move the volume, in percent, for
/// Settings › Sound. 5 by default, so the wheel can set it finely.
pub(super) const STEPS: [u32; 5] = [1, 2, 3, 5, 10];
pub(super) const DEFAULT_STEP: u32 = 5;

/// How much a point of scroll moves the volume at `step` percent a notch, here and over every
/// volume control.
pub(super) const fn per_px(step: u32) -> f32 {
    step as f32 / 100.0 / NOTCH_PX
}

/// A cover pointed at: its rect, and for a round one its centre and radius.
#[derive(Clone, Copy)]
struct Cover {
    rect: Rect,
    disc: Option<(Pos2, f32)>,
}

impl Cover {
    fn contains(&self, p: Pos2) -> bool {
        self.rect.contains(p) && self.disc.is_none_or(|(c, r)| p.distance(c) <= r)
    }
}

pub(super) struct VolumeWheel {
    /// The cover pointed at, last frame (set while drawing them).
    over: Option<Cover>,
    /// Whether the scroll going on started on a cover.
    ours: bool,
    /// When the wheel last turned, and last turned a whole notch.
    last: f64,
    notched: f64,
    /// Invert touchpad (`MouseWheelUnit::Point`) scroll direction without affecting mouse wheels.
    pub(super) invert_touchpad: bool,
}

impl Default for VolumeWheel {
    fn default() -> Self {
        Self { over: None, ours: false, last: f64::NEG_INFINITY, notched: f64::NEG_INFINITY, invert_touchpad: false }
    }
}

impl VolumeWheel {
    /// A cover drawn at `rect` in `ui`, a disc if `round`: pointed at, the wheel over it
    /// sets the volume next frame. Not while it's disabled (fading in or out).
    pub(super) fn cover(&mut self, ui: &egui::Ui, rect: Rect, round: bool) {
        if ui.is_enabled() && ui.rect_contains_pointer(rect) {
            self.pointed(rect, round.then(|| (rect.center(), rect.width().min(rect.height()) / 2.0)));
        }
    }

    /// The same, for a cover whose hit area (`rect`) and disc are already known to be pointed at.
    pub(super) fn pointed(&mut self, rect: Rect, disc: Option<(Pos2, f32)>) {
        self.over = Some(Cover { rect, disc });
    }

    /// Takes the wheel events of a scroll that started on the cover pointed at last frame out
    /// of one frame's `events`, at `time`, the pointer starting at `pointer`; a scroll starting
    /// on one of `bars` (the seek bars drawn last frame) isn't the cover's. Ctrl+wheel zoom
    /// and Shift+wheel stay, but never start one, nor take one from the cover. A button
    /// pressed (a drag, or autoscroll) ends it. Returns how far to move the volume, at
    /// `per_px` a point.
    fn take(&mut self, events: &mut Vec<Event>, time: f64, mut pointer: Option<Pos2>, bars: &[Rect], per_px: f32) -> f32 {
        let mut over = self.over.take();
        // A notch anywhere in the frame makes it the wheel's, whatever order its events are in.
        if events.iter().any(|e| matches!(e, Event::MouseWheel { unit: MouseWheelUnit::Line | MouseWheelUnit::Page, modifiers, .. } if !(modifiers.command || modifiers.ctrl || modifiers.shift))) {
            self.notched = time;
        }
        let mut volume = 0.0;
        events.retain(|e| {
            match e {
                Event::PointerMoved(p) => pointer = Some(*p),
                Event::PointerGone => pointer = None,
                Event::PointerButton { pressed: true, .. } => {
                    over = None;
                    self.ours = false;
                }
                _ => {}
            }
            let Event::MouseWheel { unit, delta, phase, modifiers, source } = e else { return true };
            if modifiers.command || modifiers.ctrl || modifiers.shift {
                // Swallowed amid the cover's scroll, so it never goes on somewhere else; let go
                // of the key, and one started with it doesn't come to the cover either.
                if time - self.last > PAUSE {
                    self.ours = false;
                }
                self.last = time;
                return !self.ours;
            }
            let coast = *source == MouseWheelSource::Momentum;
            // A new scroll is the cover's if it starts on it. macOS's coast after a flick
            // belongs to the flick, and is never the cover's on its own.
            if time - self.last > PAUSE || (!coast && *phase == TouchPhase::Start) {
                self.ours = !coast && pointer.is_some_and(|p| over.is_some_and(|c| c.contains(p)) && !bars.iter().any(|b| b.contains(p)));
            }
            self.last = time;
            if !self.ours {
                return true;
            }
            let tp_sign = if self.invert_touchpad { -1.0 } else { 1.0 };
            volume += per_px
                * match unit {
                    _ if coast => 0.0,
                    MouseWheelUnit::Line | MouseWheelUnit::Page => delta.y * NOTCH_PX,
                    // A high-resolution wheel's part notches, between its whole ones (see
                    // `wheel::Glide`): the notches count already.
                    MouseWheelUnit::Point if time - self.notched <= PAUSE => 0.0,
                    // Scaled as smooth scrolling scales a touchpad's (not on macOS, which
                    // scales its own).
                    MouseWheelUnit::Point if cfg!(target_os = "macos") => delta.y * tp_sign,
                    MouseWheelUnit::Point => delta.y * TOUCHPAD_SCALE * tp_sign,
                };
            false
        });
        volume
    }
}

impl App {
    /// How much a point of scroll moves the volume, at the step chosen in Settings › Sound.
    pub(super) fn volume_per_px(&self) -> f32 {
        per_px(self.volume_step)
    }

    /// Before the frame, ahead of the seek bars: the wheel over a cover sets the volume.
    /// `bars`: the seek bars drawn last frame. While a button is held (a drag) it does nothing.
    pub(super) fn volume_by_wheel(&mut self, ctx: &egui::Context, events: &mut Vec<Event>, time: f64, bars: &[Rect]) {
        let (down, pointer) = ctx.input(|i| (i.pointer.any_down(), i.pointer.latest_pos()));
        if down {
            self.volume_wheel.over = None;
            self.volume_wheel.ours = false;
        }
        let before = events.len();
        self.volume_wheel.invert_touchpad = self.invert_touchpad_scroll;
        let turned = self.volume_wheel.take(events, time, pointer, bars, self.volume_per_px());
        if events.len() != before {
            // Nor does a page gliding or coasting under it scroll on.
            self.wheel.stop();
            // Full screen's cover player shows, its volume with it, as if the pointer moved.
            super::nowplaying::wake_cover_player(ctx);
        }
        let vol = self.audio.volume();
        let to = (vol + turned).clamp(0.0, 1.0);
        // Already at the end it's turned toward, there's nothing to send.
        if to != vol {
            self.audio.set_volume(to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, pos2, vec2};

    const COVER: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(100.0, 100.0) };
    const IN: Option<Pos2> = Some(pos2(50.0, 50.0));
    const OUT: Pos2 = pos2(300.0, 50.0);
    const PER_PX: f32 = per_px(DEFAULT_STEP);
    const NOTCH: f32 = NOTCH_PX * PER_PX;

    fn wheel(unit: MouseWheelUnit, phase: TouchPhase, source: MouseWheelSource, y: f32) -> Event {
        Event::MouseWheel { unit, delta: vec2(0.0, y), phase, modifiers: Modifiers::NONE, source }
    }

    fn notch(n: f32) -> Event {
        wheel(MouseWheelUnit::Line, TouchPhase::Move, MouseWheelSource::Wheel, n)
    }

    fn pad(phase: TouchPhase, y: f32) -> Event {
        wheel(MouseWheelUnit::Point, phase, MouseWheelSource::Trackpad, y)
    }

    /// One frame with the cover pointed at last frame, the pointer at `pointer`; returns how
    /// far the volume moves and the events left for smooth scrolling.
    fn frame(w: &mut VolumeWheel, events: Vec<Event>, time: f64, pointer: Option<Pos2>) -> (f32, Vec<Event>) {
        w.pointed(COVER, None);
        let mut events = events;
        let v = w.take(&mut events, time, pointer, &[], PER_PX);
        (v, events)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_notch_on_the_cover_moves_the_volume_5_percent_as_over_the_slider() {
        let mut w = VolumeWheel::default();
        let (v, left) = frame(&mut w, vec![notch(1.0), notch(1.0)], 1.0, IN);
        assert!(close(v, 0.10) && left.is_empty(), "{v} {left:?}");
        let (v, _) = frame(&mut w, vec![notch(-1.0)], 1.05, IN);
        assert!(close(v, -NOTCH), "{v}");
    }

    #[test]
    fn a_notch_moves_the_volume_by_the_step_chosen() {
        for step in STEPS {
            let mut w = VolumeWheel::default();
            w.pointed(COVER, None);
            let mut events = vec![notch(1.0)];
            let v = w.take(&mut events, 1.0, IN, &[], per_px(step));
            assert!(close(v, step as f32 / 100.0), "{step}: {v}");
        }
    }

    #[test]
    fn the_wheel_elsewhere_scrolls_on() {
        let mut w = VolumeWheel::default();
        let (v, left) = frame(&mut w, vec![notch(1.0)], 1.0, Some(OUT));
        assert_eq!((v, left.len()), (0.0, 1));
        // Nor with no cover pointed at last frame.
        let mut events = vec![notch(1.0)];
        assert_eq!(w.take(&mut events, 5.0, IN, &[], PER_PX), 0.0);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn a_seek_bar_on_the_cover_keeps_the_wheel() {
        // The pointer moved onto it this frame: the cover was pointed at last frame, the bar wasn't.
        let mut w = VolumeWheel::default();
        w.pointed(COVER, None);
        let bar = Rect::from_min_max(pos2(10.0, 80.0), pos2(90.0, 90.0));
        let mut events = vec![Event::PointerMoved(pos2(50.0, 85.0)), notch(1.0)];
        assert_eq!(w.take(&mut events, 1.0, IN, &[bar], PER_PX), 0.0);
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn a_scroll_started_elsewhere_never_sets_the_volume() {
        // Scrolling the lyrics, then onto the cover without a pause: still the lyrics'.
        let mut w = VolumeWheel::default();
        frame(&mut w, vec![pad(TouchPhase::Start, -10.0)], 1.0, Some(OUT));
        let (v, left) = frame(&mut w, vec![Event::PointerMoved(pos2(50.0, 50.0)), pad(TouchPhase::Move, -10.0)], 1.02, Some(OUT));
        assert_eq!((v, left.len()), (0.0, 2));
        // After a pause, a new one on the cover is the cover's.
        let (v, _) = frame(&mut w, vec![notch(1.0)], 1.02 + PAUSE + 0.01, IN);
        assert!(close(v, NOTCH), "{v}");
    }

    #[test]
    fn a_scroll_started_on_the_cover_stays_the_covers() {
        let mut w = VolumeWheel::default();
        frame(&mut w, vec![notch(1.0)], 1.0, IN);
        // Off the cover mid-spin: it neither scrolls nor seeks what's there.
        let mut events = vec![notch(1.0)];
        let v = w.take(&mut events, 1.05, Some(OUT), &[COVER], PER_PX);
        assert!(close(v, NOTCH) && events.is_empty(), "{v} {events:?}");
    }

    #[test]
    fn a_touchpad_moves_it_while_the_fingers_do_and_not_as_it_coasts() {
        let scale = if cfg!(target_os = "macos") { 1.0 } else { TOUCHPAD_SCALE };
        let mut w = VolumeWheel::default();
        let (v, left) = frame(&mut w, vec![pad(TouchPhase::Start, 4.0), pad(TouchPhase::Move, 6.0)], 1.0, IN);
        assert!(close(v, 10.0 * scale * PER_PX) && left.is_empty(), "{v}");
        // Lifting off: the End is taken too, so no coast starts from it.
        let (v, left) = frame(&mut w, vec![pad(TouchPhase::End, 0.0)], 1.02, IN);
        assert!(v == 0.0 && left.is_empty());
        // macOS's own coast: taken, and nothing set.
        let coast = wheel(MouseWheelUnit::Point, TouchPhase::Move, MouseWheelSource::Momentum, 30.0);
        let (v, left) = frame(&mut w, vec![coast.clone()], 1.04, IN);
        assert!(v == 0.0 && left.is_empty());
        // A coast from a flick elsewhere, reaching the cover after a pause, isn't the cover's.
        let (v, left) = frame(&mut w, vec![coast], 3.0, IN);
        assert_eq!((v, left.len()), (0.0, 1));
    }

    #[test]
    fn a_high_res_wheels_part_notches_dont_count_twice() {
        let mut w = VolumeWheel::default();
        let part = wheel(MouseWheelUnit::Point, TouchPhase::Move, MouseWheelSource::Wheel, 1.25);
        let (v, _) = frame(&mut w, vec![part.clone(), notch(1.0)], 1.0, IN);
        assert!(close(v, NOTCH), "{v}");
        let (v, left) = frame(&mut w, vec![part], 1.1, IN);
        assert!(v == 0.0 && left.is_empty());
    }

    #[test]
    fn a_round_cover_answers_on_the_disc_only() {
        let mut w = VolumeWheel::default();
        w.pointed(COVER, Some((COVER.center(), 50.0)));
        let mut events = vec![notch(1.0)];
        assert_eq!(w.take(&mut events, 1.0, Some(pos2(3.0, 3.0)), &[], PER_PX), 0.0);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn a_key_held_or_let_go_mid_scroll_never_hands_it_on() {
        let shift = |y: f32| Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, y), phase: TouchPhase::Move, modifiers: Modifiers::SHIFT, source: MouseWheelSource::Wheel };
        // Shift+wheel elsewhere, onto the cover, Shift let go: still not the cover's.
        let mut w = VolumeWheel::default();
        frame(&mut w, vec![shift(1.0)], 1.0, Some(OUT));
        let (v, left) = frame(&mut w, vec![shift(1.0), notch(1.0)], 1.05, IN);
        assert_eq!((v, left.len()), (0.0, 2));
        // The cover's scroll, then Shift held on: swallowed, nothing seeks or scrolls.
        let mut w = VolumeWheel::default();
        frame(&mut w, vec![notch(1.0)], 1.0, IN);
        let mut events = vec![shift(1.0)];
        assert_eq!(w.take(&mut events, 1.05, Some(OUT), &[], PER_PX), 0.0);
        assert!(events.is_empty());
    }

    #[test]
    fn a_button_pressed_ends_the_covers_scroll() {
        let mut w = VolumeWheel::default();
        frame(&mut w, vec![notch(1.0)], 1.0, IN);
        let press = Event::PointerButton { pos: pos2(50.0, 50.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };
        let (v, left) = frame(&mut w, vec![press, notch(1.0)], 1.05, IN);
        assert_eq!((v, left.len()), (0.0, 2));
    }

    #[test]
    fn zooming_and_shift_pass_through() {
        let mut w = VolumeWheel::default();
        for modifiers in [Modifiers::CTRL, Modifiers::SHIFT] {
            let e = Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, 1.0), phase: TouchPhase::Move, modifiers, source: MouseWheelSource::Wheel };
            let (v, left) = frame(&mut w, vec![e.clone()], 1.0, IN);
            assert_eq!((v, left), (0.0, vec![e]));
        }
    }

    #[test]
    fn invert_touchpad_flips_point_scroll_without_affecting_mouse_wheel() {
        let mut w = VolumeWheel { invert_touchpad: true, ..Default::default() };
        let tp = Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, 20.0), phase: TouchPhase::Start, modifiers: Modifiers::NONE, source: MouseWheelSource::Trackpad };
        let (v_tp, _) = frame(&mut w, vec![tp], 1.0, IN);
        assert!(v_tp < 0.0, "expected inverted touchpad delta, got {v_tp}");
        let (v_line, _) = frame(&mut w, vec![notch(1.0)], 5.0, IN);
        assert!(v_line > 0.0, "mouse wheel should remain uninverted, got {v_line}");
    }
}
