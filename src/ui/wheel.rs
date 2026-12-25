//! Smooth scrolling, between the window's wheel events and egui.
//!
//! Mouse-wheel notches (line units) are collected and replayed as small pixel steps with
//! an exponential ease-out, like browsers do. Touchpads report smooth pixel deltas, which
//! scroll as they come, scaled up like GTK 4 does; when the fingers lift mid-swipe the
//! content coasts on at the swipe's speed and slows to a stop, as in GTK, Firefox and
//! Chromium. Wayland leaves both to the app (#124: without them, the touchpad scrolled
//! slowly and a flick barely moved the page); macOS scales its deltas and sends its own
//! momentum events, so they pass untouched. Ctrl+wheel zoom passes untouched. With
//! Smooth scrolling off (#447), a mouse wheel's whole notch scrolls its whole way at once;
//! part notches and touchpads stay as they are.

use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2};

/// How far one wheel notch scrolls, in points.
pub(super) const NOTCH_PX: f32 = 70.0;
/// A wheel glide's time constant, seconds (settles in ~0.18 s).
const GLIDE: f32 = 0.06;
/// A touchpad coast's time constant, seconds: it goes the lift-off speed × this far.
/// GTK 4's kinetic scrolling slows the same way (friction 4/s).
const COAST: f32 = 0.25;
/// How much of a swipe's end sets its lift-off speed, seconds (GTK 4 uses 150 ms too).
const SPEED_WINDOW: f64 = 0.15;

/// How far a touchpad's pixel delta scrolls, in points. Wayland sends libinput's scroll
/// units, which scroll slowly 1:1; GTK 4 scrolls 2.5× them (its `MAGIC_SCROLL_FACTOR`,
/// coast included), Firefox 4× and Chromium 12× (#124).
pub(super) const TOUCHPAD_SCALE: f32 = 2.5;
/// The fastest a lift-off can coast at, points per second: a hard flick, 6000 touchpad
/// units a second.
const MAX_SPEED: f32 = 6000.0 * TOUCHPAD_SCALE;
/// How long a pause ends a scroll, seconds, as egui's own timeout does.
pub(super) const PAUSE: f64 = 0.15;
/// Travel before locking a macOS trackpad gesture to its dominant axis, points.
const AXIS_LOCK_PX: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
}

/// Locks macOS trackpad and momentum deltas onto the gesture's dominant axis so small
/// lateral drift during a vertical scroll doesn't move horizontal shelves underneath.
struct AxisLock {
    accum: Vec2,
    locked: Option<Axis>,
    last_event: f64,
    /// The last event was the fingers lifting (a `Trackpad` `End`).
    lifted: bool,
    /// The last event was a `Trackpad` `Start` straight after lifting, which may really be
    /// the momentum tail's first event; the next event's source tells which.
    maybe_tail: bool,
}

impl Default for AxisLock {
    fn default() -> Self {
        Self { accum: Vec2::ZERO, locked: None, last_event: f64::NEG_INFINITY, lifted: false, maybe_tail: false }
    }
}

impl AxisLock {
    fn reset(&mut self) {
        self.accum = Vec2::ZERO;
        self.locked = None;
        self.lifted = false;
        self.maybe_tail = false;
    }

    fn apply(&mut self, delta: Vec2, phase: TouchPhase, source: MouseWheelSource, time: f64) -> Vec2 {
        match source {
            MouseWheelSource::Trackpad | MouseWheelSource::Momentum => {
                if time - self.last_event > PAUSE {
                    self.reset();
                }
                self.last_event = time;
                if phase == TouchPhase::Cancel {
                    self.reset();
                    return delta;
                }
                let lifted = std::mem::take(&mut self.lifted);
                let maybe_tail = std::mem::take(&mut self.maybe_tail);
                if source == MouseWheelSource::Trackpad {
                    if phase == TouchPhase::Start && lifted && self.locked.is_some() {
                        // egui-winit can tag the momentum tail's first event as `Trackpad`,
                        // so keep the lock, but count this event towards a fresh one too.
                        self.maybe_tail = true;
                        self.accum = delta.abs();
                    } else if phase == TouchPhase::Start {
                        self.reset();
                    } else if maybe_tail {
                        // The fingers really are down again: a new gesture, locked afresh.
                        self.locked = None;
                    }
                    self.lifted = phase == TouchPhase::End;
                }
                if self.locked.is_none() {
                    self.accum += delta.abs();
                    if self.accum.x.max(self.accum.y) >= AXIS_LOCK_PX {
                        self.locked = Some(if self.accum.y >= self.accum.x { Axis::Y } else { Axis::X });
                    }
                }
                let out = project(delta, self.locked, self.accum);
                if source == MouseWheelSource::Momentum && phase == TouchPhase::End {
                    self.reset();
                }
                out
            }
            _ => delta,
        }
    }
}

fn project(delta: Vec2, locked: Option<Axis>, accum: Vec2) -> Vec2 {
    match locked {
        Some(Axis::Y) => Vec2::new(0.0, delta.y),
        Some(Axis::X) => Vec2::new(delta.x, 0.0),
        None if accum.y >= accum.x => Vec2::new(0.0, delta.y),
        None => Vec2::new(delta.x, 0.0),
    }
}

pub(super) struct Glide {
    /// Points still to scroll, handed out a frame's share at a time.
    pending: Vec2,
    /// The current glide's time constant, seconds.
    tau: f32,
    mods: Modifiers,
    /// Whether `pending` is a touchpad coast, rather than a wheel glide.
    coasting: bool,
    /// The touchpad swipe's last moves (frame time, time since the frame before, points),
    /// for its lift-off speed.
    swipe: Vec<(f64, f32, Vec2)>,
    /// The last frame's time.
    last_time: f64,
    /// Whether the scroll going on is a mouse wheel's. On Wayland a high-resolution wheel
    /// sends its part notches as pixel deltas between its whole ones, and winit doesn't say
    /// which device sent them. A touchpad never sends a notch, so a scroll is the wheel's
    /// from its first notch until a pause or a touch; its pixels pass unscaled.
    wheel_spin: bool,
    /// The last scroll event's frame time.
    last_scroll: f64,
    /// Whether a touchpad swipe scales up and coasts on after the fingers lift.
    kinetic: bool,
    /// The last part line's frame time: a touchpad's (or a high-res wheel's), so whole
    /// lines glide too until a pause, whatever the setting.
    last_part: f64,
    /// Whether a mouse wheel's notches glide (Settings › Appearance › Smooth scrolling).
    pub(super) smooth: bool,
    axis_lock: AxisLock,
}

impl Default for Glide {
    fn default() -> Self {
        Self {
            pending: Vec2::ZERO,
            tau: GLIDE,
            mods: Modifiers::NONE,
            coasting: false,
            swipe: Vec::new(),
            last_time: f64::NEG_INFINITY,
            wheel_spin: false,
            last_scroll: f64::NEG_INFINITY,
            kinetic: !cfg!(target_os = "macos"),
            last_part: f64::NEG_INFINITY,
            smooth: true,
            axis_lock: AxisLock::default(),
        }
    }
}

impl Glide {
    #[cfg(test)]
    pub(super) fn macos() -> Self {
        Self { kinetic: false, ..Self::default() }
    }

    /// Rewrites one frame's `events`, at frame time `time` (seconds). `predicted_dt` paces
    /// a wheel glide, as it always has. Returns whether a glide is still going, which
    /// needs another frame.
    pub(super) fn filter(&mut self, events: &mut Vec<Event>, time: f64, predicted_dt: f32, viewport_h: f32) -> bool {
        // How long this frame's events took to come in. A swipe's first frame is woken by
        // its first event, so however long the window sat idle before, it counts one frame.
        let gap = ((time - self.last_time) as f32).clamp(0.001, SPEED_WINDOW as f32);
        let first_gap = gap.min(predicted_dt.max(0.001));
        self.last_time = time;
        // A notch anywhere in the frame makes it the wheel's, whatever order its events are in.
        let notched = events.iter().any(|e| {
            matches!(e, Event::MouseWheel { unit: MouseWheelUnit::Line | MouseWheelUnit::Page, modifiers, .. }
                if !(modifiers.command || modifiers.ctrl))
        });
        // A part line anywhere in the frame makes its whole lines a touchpad's too, and the
        // ones after it until a pause.
        if !cfg!(target_os = "macos")
            && events.iter().any(|e| {
                matches!(e, Event::MouseWheel { unit: MouseWheelUnit::Line, delta, modifiers, .. }
                    if !(modifiers.command || modifiers.ctrl) && (delta.x.fract() != 0.0 || delta.y.fract() != 0.0))
            })
        {
            self.last_part = time;
        }
        // With smoothing off, the wheel's scroll this frame, all of it, by the modifiers
        // held for it.
        let mut at_once: Vec<(Vec2, Modifiers)> = Vec::new();
        for e in std::mem::take(events) {
            let Event::MouseWheel { unit, delta, phase, modifiers, source } = e else {
                // A click or a key press stops a coast. On Wayland, fingers resting on the
                // touchpad send nothing, so that's the other way to stop one.
                if matches!(e, Event::PointerButton { pressed: true, .. } | Event::Key { pressed: true, .. }) {
                    self.stop_coast();
                    self.axis_lock.reset();
                }
                events.push(e);
                continue;
            };
            if modifiers.command || modifiers.ctrl {
                // Zooming stops a coast, which would otherwise pick up the Ctrl and zoom on.
                self.stop_coast();
                self.axis_lock.reset();
                events.push(e);
                continue;
            }
            let new_scroll = time - self.last_scroll > PAUSE || phase == TouchPhase::Start;
            self.wheel_spin = notched || (self.wheel_spin && !new_scroll);
            self.last_scroll = time;
            let px = match unit {
                MouseWheelUnit::Line => delta * NOTCH_PX,
                MouseWheelUnit::Page => delta * viewport_h * 0.8,
                MouseWheelUnit::Point if !self.kinetic => {
                    let delta = if modifiers.shift {
                        delta
                    } else {
                        self.axis_lock.apply(delta, phase, source, time)
                    };
                    events.push(Event::MouseWheel { unit, delta, phase, modifiers, source });
                    continue;
                }
                // A wheel's part notch. egui ignores a Start's delta, so it goes on as a move
                // too. An End can't be the wheel's; egui would drop this frame's moves with it.
                MouseWheelUnit::Point if self.wheel_spin => {
                    match phase {
                        TouchPhase::End => {}
                        TouchPhase::Start => {
                            events.push(e);
                            events.push(Event::MouseWheel { unit, delta, phase: TouchPhase::Move, modifiers, source });
                        }
                        _ => events.push(e),
                    }
                    continue;
                }
                MouseWheelUnit::Point => {
                    let delta = delta * TOUCHPAD_SCALE;
                    let e = Event::MouseWheel { unit, delta, phase, modifiers, source };
                    match phase {
                        TouchPhase::Start => {
                            // Fingers on the touchpad stop a coast (a wheel glide plays
                            // out). egui ignores a Start's delta, so it goes on as a move
                            // of its own.
                            self.stop_coast();
                            self.swipe.clear();
                            self.swipe.push((time, first_gap, delta));
                            events.push(e);
                            events.push(Event::MouseWheel { unit, delta, phase: TouchPhase::Move, modifiers, source });
                        }
                        TouchPhase::Move => {
                            // A swipe after a mouse-wheel notch comes without a Start, and
                            // egui ends a touch that pauses. Either way it stops a coast, and
                            // starts the touch for egui, which would otherwise smooth its
                            // bigger moves like a wheel's and lag.
                            self.swipe.retain(|(t, ..)| *t > time - SPEED_WINDOW);
                            let gap = if self.swipe.is_empty() {
                                self.stop_coast();
                                events.push(Event::MouseWheel { unit, delta: Vec2::ZERO, phase: TouchPhase::Start, modifiers, source });
                                first_gap
                            } else {
                                gap
                            };
                            self.swipe.push((time, gap, delta));
                            events.push(e);
                        }
                        // The fingers lifted: coast. The End itself stays out of egui, which
                        // would drop this frame's moves with it and smooth the coast. What's
                        // left of a wheel glide goes on with it.
                        TouchPhase::End => {
                            let coast = delta + lift_off_speed(&self.swipe, time) * COAST;
                            if coast.length() >= 0.5 {
                                self.pending += coast;
                                self.tau = COAST;
                                self.coasting = true;
                                self.mods = modifiers;
                            }
                            self.swipe.clear();
                        }
                        TouchPhase::Cancel => {
                            self.swipe.clear();
                            events.push(e);
                        }
                    }
                    continue;
                }
            };
            // A notch stops a coast rather than speeding up the rest of it. Reversing
            // direction cancels the remaining glide instead of fighting it.
            self.stop_coast();
            self.swipe.clear();
            // A touchpad sends part lines on X11, and on Windows (a precision touchpad's
            // small wheel moves), as a high-res wheel does: they glide on whatever the
            // setting, and so does a whole line while they do. Only a mouse wheel's whole
            // notches scroll at once. macOS sends a mouse's lines in parts too.
            let part_line = unit == MouseWheelUnit::Line && time - self.last_part <= PAUSE;
            if self.pending.y * px.y < 0.0 || self.pending.x * px.x < 0.0 {
                self.pending = Vec2::ZERO;
            }
            if !self.smooth && !part_line {
                add(&mut at_once, px, modifiers);
                continue;
            }
            self.pending += px;
            self.tau = GLIDE;
            self.coasting = false;
            self.mods = modifiers;
        }
        // egui smooths a move of 8 points or more, Shift folding x and y into one, so this
        // goes in steps under that, after the frame's other events: an End among them
        // would drop it.
        for (delta, modifiers) in at_once {
            let n = ((delta.x.abs() + delta.y.abs()) / 7.5).ceil();
            for _ in 0..n as usize {
                events.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: delta / n,
                    phase: TouchPhase::Move,
                    modifiers,
                    source: MouseWheelSource::Wheel,
                });
            }
        }
        if self.pending.length() < 0.5 {
            self.coasting = false;
            self.pending = Vec2::ZERO;
            return false;
        }
        // A coast slows down in real time, however fast the frames come.
        let dt = if self.coasting { gap.min(0.05) } else { predicted_dt.clamp(0.001, 0.05) };
        let step = self.pending * (1.0 - (-dt / self.tau).exp());
        self.pending -= step;
        events.push(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: step,
            phase: TouchPhase::Move,
            modifiers: self.mods,
            source: MouseWheelSource::Wheel,
        });
        true
    }

    /// Drops whatever is still to glide, the wheel's or a coast, and a swipe's coast to come.
    pub(super) fn stop(&mut self) {
        self.pending = Vec2::ZERO;
        self.coasting = false;
        self.swipe.clear();
    }

    pub(super) fn stop_coast(&mut self) {
        if self.coasting {
            self.pending = Vec2::ZERO;
            self.coasting = false;
        }
    }
}

/// Adds `delta` to the scroll held with `mods`, after any held with others.
fn add(at_once: &mut Vec<(Vec2, Modifiers)>, delta: Vec2, mods: Modifiers) {
    match at_once.last_mut() {
        Some((d, m)) if *m == mods => *d += delta,
        _ if delta != Vec2::ZERO => at_once.push((delta, mods)),
        _ => {}
    }
}

/// A swipe's speed at lift-off at `time`, points per second: its moves over the last
/// [`SPEED_WINDOW`], so fingers that stopped before lifting don't coast, over the time
/// they took to come in (the oldest one over the frame gap before it). `swipe` is in time
/// order.
fn lift_off_speed(swipe: &[(f64, f32, Vec2)], time: f64) -> Vec2 {
    let Some(i) = swipe.iter().position(|(t, ..)| *t > time - SPEED_WINDOW) else { return Vec2::ZERO };
    let (first, gap, _) = swipe[i];
    let speed = swipe[i..].iter().fold(Vec2::ZERO, |sum, (.., d)| sum + *d) / ((time - first) as f32 + gap);
    if speed.length() > MAX_SPEED { speed * (MAX_SPEED / speed.length()) } else { speed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    const FRAME: f32 = 1.0 / 60.0;

    fn wheel(unit: MouseWheelUnit, phase: TouchPhase, y: f32) -> Event {
        Event::MouseWheel { unit, delta: vec2(0.0, y), phase, modifiers: Modifiers::NONE, source: MouseWheelSource::Unknown }
    }

    fn pad(phase: TouchPhase, y: f32) -> Event {
        wheel(MouseWheelUnit::Point, phase, y)
    }

    /// A glide that coasts, with a frame already drawn at time 0.
    fn glide() -> Glide {
        let mut g = Glide { kinetic: true, ..Glide::default() };
        g.filter(&mut Vec::new(), 0.0, FRAME, 800.0);
        g
    }

    /// Runs one frame of `events` and returns how far egui is told to scroll, counting
    /// the delta a Start carries as egui does (not at all).
    fn frame(g: &mut Glide, mut events: Vec<Event>, time: f64) -> f32 {
        g.filter(&mut events, time, FRAME, 800.0);
        events.iter().map(|e| match e {
            Event::MouseWheel { delta, phase: TouchPhase::Move, .. } => delta.y,
            _ => 0.0,
        }).sum()
    }

    /// Runs frames until the glide stops (at most 10 s of them); returns the distance.
    fn settle(g: &mut Glide, mut time: f64) -> f32 {
        let mut total = 0.0;
        for _ in 0..600 {
            time += f64::from(FRAME);
            let mut events = Vec::new();
            if !g.filter(&mut events, time, FRAME, 800.0) {
                break;
            }
            total += events.iter().map(|e| if let Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum::<f32>();
        }
        total
    }

    #[test]
    fn a_wheel_notch_glides_its_whole_distance() {
        let mut g = glide();
        let first = frame(&mut g, vec![wheel(MouseWheelUnit::Line, TouchPhase::Move, -1.0)], 1.0);
        // The first step is a frame's share, as before: predicted_dt paces a wheel glide.
        let share = NOTCH_PX * (1.0 - (-FRAME / GLIDE).exp());
        assert!((first + share).abs() < 0.01, "{first}");
        let total = first + settle(&mut g, 1.0);
        assert!((total + NOTCH_PX).abs() < 0.5, "{total}");
    }

    /// A quick flick on a window idle for a second: 1200 px/s, 20 px a frame for six
    /// frames, with the fingers lifting at `lift` (s) after the last move. Returns
    /// (distance while touching, coast after).
    fn swipe(lift: f64) -> (f32, f32) {
        let mut g = glide();
        let mut t = 1.0;
        let mut touching = frame(&mut g, vec![pad(TouchPhase::Start, -20.0)], t);
        for _ in 0..5 {
            t += f64::from(FRAME);
            touching += frame(&mut g, vec![pad(TouchPhase::Move, -20.0)], t);
        }
        // Wayland's stop carries no distance; the coast starts in its frame.
        t += lift;
        let coast = frame(&mut g, vec![pad(TouchPhase::End, 0.0)], t);
        (touching, coast + settle(&mut g, t))
    }

    #[test]
    fn a_touchpad_swipe_scrolls_every_move_then_coasts() {
        let (touching, coast) = swipe(0.0);
        // Every move counts, scaled up, the Start's too: egui would drop that one.
        assert!((touching + 120.0 * TOUCHPAD_SCALE).abs() < 0.5, "{touching}");
        // Then the swipe's speed × COAST more, in the same direction: the idle second
        // before the swipe doesn't slow it.
        assert!((coast + 1200.0 * TOUCHPAD_SCALE * COAST).abs() < 50.0, "{coast}");
    }

    #[test]
    fn fingers_that_stop_before_lifting_dont_coast() {
        let (touching, coast) = swipe(0.5);
        assert!((touching + 120.0 * TOUCHPAD_SCALE).abs() < 0.5, "{touching}");
        assert_eq!(coast, 0.0);
    }

    #[test]
    fn a_swipe_held_up_by_a_slow_frame_coasts_at_its_real_speed() {
        // 25 px in the first frame, then 125 px that piled up over a 120 ms frame:
        // 150 px over 120 ms and a frame, not 125 px per 1/60 s.
        let mut g = glide();
        let mut moved = frame(&mut g, vec![pad(TouchPhase::Start, -25.0)], 1.0);
        let rest = (0..5).map(|_| pad(TouchPhase::Move, -25.0)).chain([pad(TouchPhase::End, 0.0)]).collect();
        moved += frame(&mut g, rest, 1.12);
        // Past the fingers' 150 px, the coast (which starts in the slow frame).
        let coast = moved + settle(&mut g, 1.12) + 150.0 * TOUCHPAD_SCALE;
        let speed = 150.0 * TOUCHPAD_SCALE / (0.12 + FRAME);
        assert!((coast + speed * COAST).abs() < 50.0, "{coast}");
    }

    #[test]
    fn a_whole_swipe_in_one_frame_coasts_no_faster_than_a_hard_flick() {
        // It can't tell how long the swipe took, so it counts a frame: the cap holds it.
        let mut g = glide();
        let swipe = [pad(TouchPhase::Start, -25.0)].into_iter().chain((0..5).map(|_| pad(TouchPhase::Move, -25.0))).chain([pad(TouchPhase::End, 0.0)]).collect();
        let coast = frame(&mut g, swipe, 1.0) + 150.0 * TOUCHPAD_SCALE + settle(&mut g, 1.0);
        assert!((coast + MAX_SPEED * COAST).abs() < 50.0, "{coast}");
    }

    /// A touchpad coasting downwards at time 0.1: 40 px in a frame and 25 ms, so a few
    /// hundred points to go.
    fn coasting() -> Glide {
        let mut g = glide();
        frame(&mut g, vec![pad(TouchPhase::Start, -20.0)], 0.05);
        frame(&mut g, vec![pad(TouchPhase::Move, -20.0)], 0.075);
        frame(&mut g, vec![pad(TouchPhase::End, 0.0)], 0.1);
        assert!(g.coasting && g.pending.y < -100.0, "{:?}", g.pending);
        g
    }

    #[test]
    fn touching_the_touchpad_stops_a_coast() {
        let mut g = coasting();
        assert_eq!(frame(&mut g, vec![pad(TouchPhase::Start, 0.0)], 0.15), 0.0);
        assert_eq!(settle(&mut g, 0.15), 0.0);
        // Or a swipe without a Start, as after a mouse-wheel notch.
        let mut g = coasting();
        assert_eq!(frame(&mut g, vec![pad(TouchPhase::Move, 0.0)], 0.15), 0.0);
        assert_eq!(settle(&mut g, 0.15), 0.0);
    }

    #[test]
    fn a_click_or_a_key_press_stops_a_coast() {
        let click = Event::PointerButton { pos: egui::pos2(10.0, 10.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };
        let key = Event::Key { key: egui::Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        for e in [click, key] {
            let mut g = coasting();
            let mut out = vec![e.clone()];
            assert!(!g.filter(&mut out, 0.15, FRAME, 800.0));
            assert_eq!(out, vec![e]);
            assert_eq!(settle(&mut g, 0.15), 0.0);
        }
        // Letting go of a button doesn't: the press already did, or there was no coast.
        let mut g = coasting();
        let release = Event::PointerButton { pos: egui::pos2(10.0, 10.0), button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE };
        assert!(g.filter(&mut vec![release], 0.15, FRAME, 800.0));
    }

    #[test]
    fn a_click_or_a_key_press_leaves_a_wheel_glide_alone() {
        let mut g = glide();
        let first = frame(&mut g, vec![wheel(MouseWheelUnit::Line, TouchPhase::Move, -1.0)], 1.0);
        let key = Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let total = first + frame(&mut g, vec![key], 1.0 + f64::from(FRAME)) + settle(&mut g, 1.0 + f64::from(FRAME));
        assert!((total + NOTCH_PX).abs() < 0.5, "{total}");
    }

    #[test]
    fn touching_the_touchpad_leaves_a_wheel_glide_alone() {
        // A notch, then a swipe starting while it glides: both scroll their whole way, the
        // swipe scaled as a touchpad's (it starts, so it isn't the wheel's).
        let mut g = glide();
        let mut total = frame(&mut g, vec![wheel(MouseWheelUnit::Line, TouchPhase::Move, -1.0)], 1.0);
        let t = 1.0 + f64::from(FRAME);
        total += frame(&mut g, vec![pad(TouchPhase::Start, -10.0)], t);
        // The fingers stop a while before lifting, so the swipe itself doesn't coast.
        total += frame(&mut g, vec![pad(TouchPhase::End, 0.0)], t + 0.5);
        total += settle(&mut g, t + 0.5);
        assert!((total + NOTCH_PX + 10.0 * TOUCHPAD_SCALE).abs() < 0.5, "{total}");
    }

    #[test]
    fn a_swipe_without_a_start_starts_the_touch_for_egui() {
        let mut g = glide();
        let mut events = vec![pad(TouchPhase::Move, -5.0)];
        g.filter(&mut events, 1.0, FRAME, 800.0);
        let phases: Vec<_> = events.iter().map(|e| if let Event::MouseWheel { phase, .. } = e { *phase } else { unreachable!() }).collect();
        assert_eq!(phases, [TouchPhase::Start, TouchPhase::Move]);
        // Once it's going, a move is just a move.
        let mut events = vec![pad(TouchPhase::Move, -5.0)];
        g.filter(&mut events, 1.0 + f64::from(FRAME), FRAME, 800.0);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn a_wheel_notch_stops_a_coast_and_glides_alone() {
        let mut g = coasting();
        let total = frame(&mut g, vec![wheel(MouseWheelUnit::Line, TouchPhase::Move, -1.0)], 0.15) + settle(&mut g, 0.15);
        assert!((total + NOTCH_PX).abs() < 0.5, "{total}");
    }

    #[test]
    fn a_high_res_wheels_part_notches_scroll_unscaled() {
        let mut g = glide();
        // A part notch ahead of the notch in its frame, then one later in the spin.
        let spin = vec![pad(TouchPhase::Move, -1.25), wheel(MouseWheelUnit::Line, TouchPhase::Move, -1.0)];
        let mut out = spin.clone();
        g.filter(&mut out, 1.0, FRAME, 800.0);
        assert_eq!(out[0], spin[0]);
        let part = vec![pad(TouchPhase::Move, -1.25)];
        let mut out = part.clone();
        g.filter(&mut out, 1.1, FRAME, 800.0);
        assert_eq!(out[0], part[0]);
        // A touchpad after a pause scales up again, with or without a Start.
        settle(&mut g, 1.1);
        assert!((frame(&mut g, vec![pad(TouchPhase::Move, -4.0)], 3.0) + 4.0 * TOUCHPAD_SCALE).abs() < 0.01);
    }

    #[test]
    fn a_high_res_wheels_first_part_notch_scrolls_too() {
        // A wheel's first event comes as a Start, here with its first notch in one frame.
        let mut g = glide();
        let spin = vec![pad(TouchPhase::Start, -1.25), wheel(MouseWheelUnit::Line, TouchPhase::Move, -1.0)];
        let total = frame(&mut g, spin, 1.0) + settle(&mut g, 1.0);
        assert!((total + 1.25 + NOTCH_PX).abs() < 0.5, "{total}");
    }

    /// Runs frames of events through the glide and into egui; returns how far egui
    /// scrolls in each.
    fn egui_scroll(g: &mut Glide, frames: Vec<(f64, Vec<Event>)>) -> Vec<f32> {
        let ctx = egui::Context::default();
        frames.into_iter().map(|(time, mut events)| {
            g.filter(&mut events, time, FRAME, 800.0);
            let raw = egui::RawInput { time: Some(time), predicted_dt: FRAME, events, ..Default::default() };
            let mut scrolled = 0.0;
            ctx.run_pass(raw, |ctx| scrolled = ctx.input(|i| i.smooth_scroll_delta.y)).textures_delta.clear();
            scrolled
        }).collect()
    }

    #[test]
    fn a_swipe_that_pauses_scrolls_without_lag_when_it_goes_on() {
        // egui ends the touch while the fingers rest; the next move starts it again, so
        // egui doesn't smooth it like a wheel's.
        let mut g = glide();
        let f = f64::from(FRAME);
        let s = egui_scroll(&mut g, vec![(1.0, vec![pad(TouchPhase::Start, -10.0)]), (1.0 + f, vec![pad(TouchPhase::Move, -10.0)]), (1.3, vec![pad(TouchPhase::Move, -10.0)])]);
        assert!((s[2] + 10.0 * TOUCHPAD_SCALE).abs() < 0.01, "{s:?}");
    }

    #[test]
    fn without_smoothing_a_notch_scrolls_its_whole_way_at_once() {
        let mut g = Glide { smooth: false, ..glide() };
        let notch = |y| wheel(MouseWheelUnit::Line, TouchPhase::Move, y);
        let s = egui_scroll(&mut g, vec![(1.0, vec![notch(-1.0)]), (1.0 + f64::from(FRAME), vec![]), (1.5, vec![notch(1.0), notch(1.0)])]);
        assert!(s.iter().zip([-NOTCH_PX, 0.0, 2.0 * NOTCH_PX]).all(|(s, want)| (s - want).abs() < 0.01), "{s:?}");
        assert!(!g.filter(&mut Vec::new(), 1.6, FRAME, 800.0));
        // A high-res wheel's part notch passes as it does with smoothing on.
        let part = vec![pad(TouchPhase::Move, -4.0), notch(-1.0)];
        let mut on = part.clone();
        glide().filter(&mut on, 3.0, FRAME, 800.0);
        let mut out = part;
        g.filter(&mut out, 3.0, FRAME, 800.0);
        assert_eq!(out[0], on[0]);
        // A touchpad's End in the frame, passed on untouched (macOS), doesn't drop it.
        let mut mac = Glide { kinetic: false, smooth: false, ..Glide::default() };
        let s = egui_scroll(&mut mac, vec![(1.0, vec![notch(-1.0), pad(TouchPhase::End, 0.0)])]);
        assert!((s[0] + NOTCH_PX).abs() < 0.01, "{s:?}");
        // Each scroll keeps the modifiers held for it, and with Shift, which folds x and y
        // into one, a step is still under what egui smooths.
        let shifted = |unit, x, y| Event::MouseWheel { unit, delta: vec2(x, y), phase: TouchPhase::Move, modifiers: Modifiers::SHIFT, source: MouseWheelSource::Unknown };
        let mut out = vec![shifted(MouseWheelUnit::Point, 0.0, -5.0), notch(-1.0), shifted(MouseWheelUnit::Line, -1.0, -1.0)];
        g.filter(&mut out, 4.0, FRAME, 800.0);
        let sum = |shift: bool| out.iter().fold(Vec2::ZERO, |sum, e| match e {
            Event::MouseWheel { delta, modifiers, .. } if modifiers.shift == shift => sum + *delta,
            _ => sum,
        });
        assert!((sum(true) - vec2(-NOTCH_PX, -5.0 - NOTCH_PX)).length() < 0.01 && (sum(false) - vec2(0.0, -NOTCH_PX)).length() < 0.01, "{out:?}");
        assert!(out.iter().all(|e| matches!(e, Event::MouseWheel { delta, .. } if delta.x.abs() + delta.y.abs() < 8.0)), "{out:?}");
        // A touchpad swipe still scales up and coasts.
        let mut g = Glide { smooth: false, ..glide() };
        assert!((frame(&mut g, vec![pad(TouchPhase::Start, -20.0)], 1.0) + 20.0 * TOUCHPAD_SCALE).abs() < 0.01);
        frame(&mut g, vec![pad(TouchPhase::End, 0.0)], 1.0 + f64::from(FRAME));
        assert!(g.coasting);
        // A touchpad's part lines (X11, a Windows precision touchpad) glide on, as they did,
        // and so does a whole line among them, either way. macOS sends a mouse's in parts.
        let lines = !cfg!(target_os = "macos");
        let mut g = Glide { smooth: false, ..glide() };
        assert_eq!(g.filter(&mut vec![notch(-0.3)], 1.0, FRAME, 800.0), lines);
        assert_eq!(g.filter(&mut vec![notch(-1.0)], 1.0 + f64::from(FRAME), FRAME, 800.0), lines);
        assert_eq!(g.filter(&mut vec![notch(1.0)], 1.0 + 2.0 * f64::from(FRAME), FRAME, 800.0), lines);
        // The way back takes over the glide.
        assert!(!lines || g.pending.y > 0.0, "{:?}", g.pending);
        // What egui scrolls, frame by frame, is the same either way for a whole line first
        // in a frame with a part line, and for a whole line after a part line's glide ran out.
        if lines {
            let frames = |first: &[Event]| -> Vec<(f64, Vec<Event>)> {
                (0..30).map(|i| (1.0 + f64::from(i) * f64::from(FRAME), match i { 0 => first.to_vec(), 3 => vec![notch(1.0)], _ => vec![] })).collect()
            };
            for first in [vec![notch(1.0), notch(0.3)], vec![notch(1.0 / 120.0)]] {
                let on = egui_scroll(&mut glide(), frames(&first));
                let off = egui_scroll(&mut Glide { smooth: false, ..glide() }, frames(&first));
                assert!(on.iter().zip(&off).all(|(a, b)| (a - b).abs() < 0.01), "{on:?}\n{off:?}");
            }
        }
        // A mouse wheel's notch during the glide of one from before the setting went off
        // scrolls its whole way in its own frame, and nothing after.
        let run = |second: bool| {
            let mut g = glide();
            g.filter(&mut vec![notch(-1.0)], 1.0, FRAME, 800.0);
            g.smooth = false;
            let frames = (1..30).map(|i| (1.0 + f64::from(i) * f64::from(FRAME), if i == 1 && second { vec![notch(-1.0)] } else { vec![] })).collect();
            egui_scroll(&mut g, frames)
        };
        let (with, without) = (run(true), run(false));
        let added: Vec<f32> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
        assert!((added[0] + NOTCH_PX).abs() < 0.01 && added[1..].iter().all(|d| d.abs() < 0.01), "{added:?}");
    }

    #[test]
    fn a_swipe_taken_for_the_wheels_keeps_its_last_moves() {
        // A touchpad right after a notch: its moves pass as the wheel's, and its End
        // stays out of egui, which would drop the moves in its frame.
        let notch = (1.0, vec![wheel(MouseWheelUnit::Line, TouchPhase::Move, -1.0)]);
        let glide_alone = egui_scroll(&mut glide(), vec![notch.clone(), (1.05, vec![])]);
        let with_swipe = egui_scroll(&mut glide(), vec![notch, (1.05, vec![pad(TouchPhase::Move, -4.0), pad(TouchPhase::End, 0.0)])]);
        assert!((with_swipe[1] - glide_alone[1] + 4.0).abs() < 0.01, "{with_swipe:?} vs {glide_alone:?}");
    }

    #[test]
    fn zooming_stops_a_coast_and_passes_untouched() {
        let mut g = coasting();
        let zoom = vec![Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, 1.0), phase: TouchPhase::Move, modifiers: Modifiers::CTRL, source: MouseWheelSource::Wheel }];
        let mut out = zoom.clone();
        assert!(!g.filter(&mut out, 0.15, FRAME, 800.0));
        assert_eq!(out, zoom);
    }

    #[test]
    fn without_kinetic_touchpad_events_pass_untouched() {
        let mut g = Glide::macos();
        let events = vec![pad(TouchPhase::Start, -5.0), pad(TouchPhase::Move, -5.0), pad(TouchPhase::End, 0.0)];
        let mut out = events.clone();
        assert!(!g.filter(&mut out, 0.0, FRAME, 800.0));
        assert_eq!(out, events);
    }

    #[test]
    fn macos_vertical_trackpad_locks_out_incidental_horizontal_momentum() {
        let mut g = Glide::macos();
        let ev = |x, y, phase, source| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(x, y),
            phase,
            modifiers: Modifiers::NONE,
            source,
        };
        let steps = [
            (0.00, ev(-1.0, -10.0, TouchPhase::Start, MouseWheelSource::Trackpad)),
            (0.02, ev(-3.0, -25.0, TouchPhase::Move, MouseWheelSource::Trackpad)),
            (0.04, ev(0.0, 0.0, TouchPhase::End, MouseWheelSource::Trackpad)),
            // Momentum tail turns X-dominant, but must remain locked to Y from the gesture.
            (0.06, ev(-5.0, -4.0, TouchPhase::Start, MouseWheelSource::Momentum)),
            (0.08, ev(-6.0, -2.0, TouchPhase::Move, MouseWheelSource::Momentum)),
            (0.10, ev(-2.0, 0.0, TouchPhase::End, MouseWheelSource::Momentum)),
        ];
        for (t, e) in steps {
            let mut out = vec![e];
            g.filter(&mut out, t, FRAME, 800.0);
            match out[0] {
                Event::MouseWheel { delta, .. } => assert_eq!(delta.x, 0.0, "unexpected X leak at t={t}: {delta:?}"),
                _ => panic!("expected MouseWheel"),
            }
        }
    }

    /// egui-winit reads the momentum flag from the latest raw scroll event, so the first
    /// event of a momentum tail can come through tagged `Trackpad`. Its `Start` mustn't
    /// throw away the gesture's lock and let the drifting tail pick a new axis.
    #[test]
    fn macos_momentum_start_tagged_as_trackpad_keeps_the_lock() {
        let mut g = Glide::macos();
        let ev = |x, y, phase, source| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(x, y),
            phase,
            modifiers: Modifiers::NONE,
            source,
        };
        let steps = [
            (0.00, ev(-1.0, -10.0, TouchPhase::Start, MouseWheelSource::Trackpad)),
            (0.02, ev(-3.0, -25.0, TouchPhase::Move, MouseWheelSource::Trackpad)),
            (0.04, ev(0.0, 0.0, TouchPhase::End, MouseWheelSource::Trackpad)),
            (0.06, ev(-5.0, -1.0, TouchPhase::Start, MouseWheelSource::Trackpad)),
            (0.08, ev(-6.0, -2.0, TouchPhase::Move, MouseWheelSource::Momentum)),
            (0.10, ev(-2.0, -1.0, TouchPhase::Move, MouseWheelSource::Momentum)),
            (0.12, ev(0.0, 0.0, TouchPhase::End, MouseWheelSource::Momentum)),
        ];
        for (t, e) in steps {
            let mut out = vec![e];
            g.filter(&mut out, t, FRAME, 800.0);
            match out[0] {
                Event::MouseWheel { delta, .. } => assert_eq!(delta.x, 0.0, "unexpected X leak at t={t}: {delta:?}"),
                _ => panic!("expected MouseWheel"),
            }
        }
    }

    /// Putting the fingers straight back down for a sideways swipe is a new gesture: once
    /// its `Move`s come in as `Trackpad`, it gets its own lock.
    #[test]
    fn macos_new_swipe_right_after_lifting_locks_afresh() {
        let mut g = Glide::macos();
        let ev = |x, y, phase| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(x, y),
            phase,
            modifiers: Modifiers::NONE,
            source: MouseWheelSource::Trackpad,
        };
        let steps = [
            (0.00, ev(-1.0, -10.0, TouchPhase::Start)),
            (0.02, ev(0.0, 0.0, TouchPhase::End)),
            (0.04, ev(-6.0, -1.0, TouchPhase::Start)),
        ];
        for (t, e) in steps {
            g.filter(&mut vec![e], t, FRAME, 800.0);
        }
        let mut out = vec![ev(-12.0, -1.0, TouchPhase::Move)];
        g.filter(&mut out, 0.06, FRAME, 800.0);
        assert!(matches!(out[0], Event::MouseWheel { delta, .. } if delta == vec2(-12.0, 0.0)), "{out:?}");
    }

    #[test]
    fn macos_horizontal_trackpad_locks_x_and_new_vertical_start_resets_it() {
        let mut g = Glide::macos();
        let ev = |x, y, phase, source| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(x, y),
            phase,
            modifiers: Modifiers::NONE,
            source,
        };
        let mut out = vec![ev(-12.0, -2.0, TouchPhase::Start, MouseWheelSource::Trackpad)];
        g.filter(&mut out, 0.0, FRAME, 800.0);
        assert!(matches!(out[0], Event::MouseWheel { delta, .. } if delta == vec2(-12.0, 0.0)));

        let mut out = vec![ev(0.0, 0.0, TouchPhase::End, MouseWheelSource::Trackpad)];
        g.filter(&mut out, 0.02, FRAME, 800.0);

        let mut out = vec![ev(-2.0, -5.0, TouchPhase::Start, MouseWheelSource::Momentum)];
        g.filter(&mut out, 0.04, FRAME, 800.0);
        assert!(matches!(out[0], Event::MouseWheel { delta, .. } if delta == vec2(-2.0, 0.0)));

        // A new vertical Trackpad Start overrides the prior horizontal momentum lock.
        let mut out = vec![ev(-1.0, -14.0, TouchPhase::Start, MouseWheelSource::Trackpad)];
        g.filter(&mut out, 0.06, FRAME, 800.0);
        assert!(matches!(out[0], Event::MouseWheel { delta, .. } if delta == vec2(0.0, -14.0)));
    }

    #[test]
    fn macos_shift_and_zoom_pass_untouched() {
        let mut g = Glide::macos();
        let shifted = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(-2.0, -10.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::SHIFT,
            source: MouseWheelSource::Trackpad,
        };
        let zoom = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(1.0, 4.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::COMMAND,
            source: MouseWheelSource::Trackpad,
        };
        let mut out = vec![shifted.clone(), zoom.clone()];
        g.filter(&mut out, 0.0, FRAME, 800.0);
        assert_eq!(out, vec![shifted, zoom]);
    }
}
