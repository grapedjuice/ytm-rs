//! Two-finger swipes on a laptop's trackpad: back and forward through the pages, and Now
//! playing up and down, as a phone's fingers do.
//!
//! A touchpad's swipe comes in as the wheel's pixel deltas, or on Windows as part lines
//! (see `wheel::Glide`): none of the position a finger has, and on Windows no phases
//! either. It reaches this before smooth scrolling sees it, so a swipe that turns out to be
//! one of these takes its events with it and nothing scrolls under it. Only pixels and part
//! lines count: a whole notch is a mouse's. Neither is a scroll with a key held (Ctrl+wheel
//! zooms, Shift+wheel scrolls sideways) or macOS's coast after the fingers lift. A shelf
//! that scrolls sideways takes a sideways swipe the way a browser's scroller does, and the
//! cover and the seek bars keep the wheel the volume and the song's position.

use egui::{Event, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchPhase, Vec2};

use super::wheel::{NOTCH_PX, PAUSE, TOUCHPAD_SCALE};
use super::{Action, App};

/// How far a swipe goes sideways to go back or forward, points.
pub(super) const NAV: f32 = 48.0;
/// How far one goes up or down to open or close Now playing, points.
pub(super) const PANEL: f32 = 40.0;
/// How much more along one axis than the other a swipe goes, so a diagonal one is neither.
const STEEP: f32 = 1.5;

/// A two-finger swipe, and what it asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Swipe {
    /// Back a page, as the top bar's back button does.
    Back,
    /// Forward again.
    Forward,
    /// Now playing, up from the player bar.
    Open,
    /// Down again, onto the bar.
    Close,
}

/// What a swipe could do now, as the top bar's buttons would.
#[derive(Clone, Copy, Default)]
pub(super) struct Can {
    pub(super) back: bool,
    pub(super) forward: bool,
}

/// Where the player bar and Now playing were drawn last frame: what a swipe over them is.
#[derive(Default)]
pub(super) struct Zones {
    /// The player bar, in either window.
    pub(super) bar: Option<Rect>,
    /// Now playing's sheet, all the way up.
    pub(super) sheet: Option<Rect>,
    /// The panel in it (lyrics, up next…), which scrolls: a swipe over it is the panel's.
    pub(super) panel: Option<Rect>,
    /// The cover pointed at, which the wheel sets the volume with.
    pub(super) cover: Option<Rect>,
    /// Something that scrolls sideways (a shelf) held the pointer: a swipe across it is its
    /// own, as it is in a browser's scroller.
    pub(super) sideways: bool,
}

impl Zones {
    /// Forget last frame's, before this one draws its own.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The scroll going on, between frames.
#[derive(Default)]
pub(super) struct Trackpad {
    /// When the wheel last turned, seconds.
    last: f64,
    /// Where the pointer was when the scroll started, if it was on the window.
    from: Option<Pos2>,
    /// Whether something that scrolls sideways held the pointer when it started.
    sideways: bool,
    /// How far the scroll has gone, points.
    total: Vec2,
    /// The swipe has asked for what it asks for: the rest of the scroll is its own, and so
    /// scrolls nothing.
    spent: bool,
}

impl Trackpad {
    /// Takes a frame's `events`, at `time`, the pointer starting at `pointer`: the first
    /// two-finger swipe among them comes back as what it asks for, and its events are gone
    /// from `events`. `zones` are last frame's, `bars` the seek bars'.
    pub(super) fn filter(&mut self, events: &mut Vec<Event>, time: f64, mut pointer: Option<Pos2>, zones: &Zones, bars: &[Rect], can: Can) -> Option<Swipe> {
        let mut swiped = None;
        events.retain(|e| {
            match e {
                Event::PointerMoved(p) => pointer = Some(*p),
                Event::PointerGone => pointer = None,
                _ => {}
            }
            let Event::MouseWheel { unit, delta, phase, modifiers, source } = e else { return true };
            // Pixels, or a part line: a touchpad's. A whole notch is a mouse's, macOS's coast
            // after the fingers lift is the flick's, and a key held means a zoom or a sideways
            // scroll: none of them a swipe's, and none of them ends one.
            let px = match (source, unit) {
                _ if *source == MouseWheelSource::Momentum || !modifiers.is_none() => return true,
                (MouseWheelSource::Trackpad | MouseWheelSource::Unknown, MouseWheelUnit::Point) => {
                    if cfg!(target_os = "macos") { *delta } else { *delta * TOUCHPAD_SCALE }
                }
                // X11 and Windows precision touchpads report part lines without phases.
                (MouseWheelSource::Unknown, MouseWheelUnit::Line) if delta.x.fract() != 0.0 || delta.y.fract() != 0.0 => *delta * NOTCH_PX,
                _ => return true,
            };
            if *phase == TouchPhase::Start || time - self.last > PAUSE {
                self.from = pointer;
                self.sideways = zones.sideways;
                self.total = Vec2::ZERO;
                self.spent = false;
            }
            self.last = time;
            self.total += px;
            if self.spent {
                return false;
            }
            let Some(from) = self.from else { return true };
            let total = self.total;
            let along = total.x.abs() > STEEP * total.y.abs();
            let across = total.y.abs() > STEEP * total.x.abs();
            let swipe = if !self.sideways && along && total.x.abs() >= NAV {
                if total.x > 0.0 { can.back.then_some(Swipe::Back) } else { can.forward.then_some(Swipe::Forward) }
            } else if across && total.y.abs() >= PANEL {
                up_or_down(from, total.y, zones, bars)
            } else {
                None
            };
            match swipe {
                Some(swipe) => {
                    self.spent = true;
                    swiped.get_or_insert(swipe);
                    false
                }
                None => true,
            }
        });
        swiped
    }

    /// Forget the scroll going on: the mini player took the window, or the gesture was
    /// someone else's.
    pub(super) fn stop(&mut self) {
        *self = Self::default();
    }
}

/// The swipe up or down over `from`, by `dy` points: up over the bar opens Now playing,
/// down over the bar or a blank part of the sheet closes it. The cover sets the volume with
/// the wheel, and a seek bar seeks: a swipe over either is theirs.
fn up_or_down(from: Pos2, dy: f32, zones: &Zones, bars: &[Rect]) -> Option<Swipe> {
    let over = |r: &Option<Rect>| r.is_some_and(|r| r.contains(from));
    if over(&zones.cover) || bars.iter().any(|b| b.contains(from)) {
        return None;
    }
    if over(&zones.bar) {
        return Some(if dy < 0.0 { Swipe::Open } else { Swipe::Close });
    }
    // Now playing's own panel scrolls; the space around it, and the cover's, doesn't.
    if over(&zones.sheet) && !over(&zones.panel) && dy > 0.0 {
        return Some(Swipe::Close);
    }
    None
}

/// The pointer is over something that scrolls sideways (a shelf), which takes a two-finger
/// swipe across it rather than going back.
pub(super) fn sideways_here(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(sideways_id(), true));
}

fn sideways_id() -> egui::Id {
    egui::Id::unique("trackpad-sideways")
}

/// Whether the pointer was over one last frame, clearing it for this one.
fn sideways_taken(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(sideways_id())).unwrap_or(false)
}

impl App {
    /// Whether there's something the top bar's back button would go back to.
    pub(super) fn can_go_back(&self) -> bool {
        self.fullscreen || self.np_open || self.settings_open || self.search_all_shown().is_some() || !self.back.is_empty()
    }

    /// Before the frame, ahead of smooth scrolling: two-finger swipes on the trackpad.
    /// `bars` are the seek bars drawn last frame.
    pub(super) fn trackpad_by_swipe(&mut self, ctx: &egui::Context, events: &mut Vec<Event>, time: f64, bars: &[Rect]) {
        let sideways = sideways_taken(ctx);
        // The mini player is a window's whole content: no pages to go back through there.
        if self.mini.showing() {
            self.trackpad.stop();
            return;
        }
        self.zones.cover = self.volume_wheel.cover_rect();
        // Something that scrolls sideways takes a swipe across it, not the pages.
        self.zones.sideways = sideways;
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        let can = Can { back: self.can_go_back(), forward: !self.forward.is_empty() };
        let Some(swipe) = self.trackpad.filter(events, time, pointer, &self.zones, bars, can) else { return };
        match swipe {
            Swipe::Back => self.nav_back(ctx),
            Swipe::Forward => self.nav_forward(),
            Swipe::Open => self.actions.push(Action::OpenNowPlaying(true)),
            Swipe::Close => self.actions.push(Action::OpenNowPlaying(false)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, pos2, vec2};

    const BAR: Rect = Rect { min: pos2(0.0, 500.0), max: pos2(800.0, 580.0) };
    const SHEET: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 580.0) };
    const PANEL: Rect = Rect { min: pos2(400.0, 100.0), max: pos2(800.0, 550.0) };
    const COVER: Rect = Rect { min: pos2(10.0, 510.0), max: pos2(70.0, 570.0) };

    fn zones() -> Zones {
        Zones { bar: Some(BAR), sheet: None, panel: None, cover: Some(COVER), sideways: false }
    }

    fn open() -> Zones {
        Zones { bar: Some(BAR), sheet: Some(SHEET), panel: Some(PANEL), cover: Some(COVER), sideways: false }
    }

    fn can() -> Can {
        Can { back: true, forward: true }
    }

    fn pad(phase: TouchPhase, d: Vec2) -> Event {
        Event::MouseWheel { unit: MouseWheelUnit::Point, delta: d, phase, modifiers: Modifiers::NONE, source: MouseWheelSource::Trackpad }
    }

    fn notch(d: f32) -> Event {
        Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, d), phase: TouchPhase::Move, modifiers: Modifiers::NONE, source: MouseWheelSource::Unknown }
    }

    /// Runs one frame of `events` at `time`, the pointer at `at`: what it swiped, and what
    /// was left for everything else.
    fn frame(t: &mut Trackpad, events: Vec<Event>, time: f64, at: Pos2, zones: &Zones, can: Can) -> (Option<Swipe>, Vec<Event>) {
        let mut events = events;
        let swiped = t.filter(&mut events, time, Some(at), zones, &[], can);
        (swiped, events)
    }

    /// A two-finger swipe by `d` in all, over six frames, the pointer `at`.
    fn swipe(d: Vec2, at: Pos2, zones: &Zones) -> (Option<Swipe>, Vec<Event>) {
        let mut t = Trackpad::default();
        let steps = 6;
        let mut left = Vec::new();
        let mut swiped = None;
        for i in 0..steps {
            let (s, out) = frame(&mut t, vec![pad(TouchPhase::Move, d / steps as f32)], 1.0 + f64::from(i) / 60.0, at, zones, can());
            swiped = swiped.or(s);
            left.extend(out);
        }
        (swiped, left)
    }

    #[test]
    fn a_sideways_swipe_goes_back_and_forward() {
        assert_eq!(swipe(vec2(60.0, 4.0), pos2(300.0, 300.0), &zones()).0, Some(Swipe::Back));
        assert_eq!(swipe(vec2(-60.0, 4.0), pos2(300.0, 300.0), &zones()).0, Some(Swipe::Forward));
    }

    #[test]
    fn a_vertical_scroll_is_not_a_swipe() {
        let (swiped, left) = swipe(vec2(4.0, 60.0), pos2(300.0, 300.0), &zones());
        assert_eq!(swiped, None);
        assert_eq!(left.len(), 6);
    }

    #[test]
    fn a_diagonal_is_neither() {
        let (swiped, _) = swipe(vec2(60.0, 45.0), pos2(300.0, 300.0), &zones());
        assert_eq!(swiped, None);
    }

    #[test]
    fn a_swipe_takes_its_events_with_it() {
        // The event that went far enough, and every one after it, scroll nothing.
        let mut t = Trackpad::default();
        let at = pos2(300.0, 300.0);
        let (swiped, left) = frame(&mut t, vec![pad(TouchPhase::Move, vec2(60.0, 0.0))], 1.0, at, &zones(), can());
        assert_eq!(swiped, Some(Swipe::Back));
        assert!(left.is_empty(), "{} left", left.len());
        let (again, left) = frame(&mut t, vec![pad(TouchPhase::Move, vec2(60.0, 0.0))], 1.02, at, &zones(), can());
        assert_eq!(again, None);
        assert!(left.is_empty(), "{} left", left.len());
    }

    #[test]
    fn up_over_the_bar_opens_and_down_closes() {
        assert_eq!(swipe(vec2(1.0, -72.0), pos2(300.0, 540.0), &zones()).0, Some(Swipe::Open));
        assert_eq!(swipe(vec2(1.0, 72.0), pos2(300.0, 540.0), &zones()).0, Some(Swipe::Close));
    }

    #[test]
    fn down_on_a_blank_part_of_now_playing_closes_it() {
        assert_eq!(swipe(vec2(1.0, 72.0), pos2(200.0, 200.0), &open()).0, Some(Swipe::Close));
        // Up there opens nothing: it's already open.
        assert_eq!(swipe(vec2(1.0, -72.0), pos2(200.0, 200.0), &open()).0, None);
    }

    #[test]
    fn the_lyrics_scroll_rather_than_close_it() {
        let (swiped, left) = swipe(vec2(1.0, 72.0), pos2(600.0, 300.0), &open());
        assert_eq!(swiped, None);
        assert_eq!(left.len(), 6);
    }

    #[test]
    fn the_cover_sets_the_volume_and_a_seek_bar_seeks() {
        assert_eq!(swipe(vec2(1.0, 72.0), pos2(40.0, 540.0), &open()).0, None);
        let mut t = Trackpad::default();
        let mut events = vec![pad(TouchPhase::Move, vec2(0.0, 60.0))];
        let seek = Rect::from_min_max(pos2(200.0, 500.0), pos2(600.0, 508.0));
        assert_eq!(t.filter(&mut events, 1.0, Some(seek.center()), &zones(), &[seek], can()), None);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn one_swipe_a_scroll_and_another_after_a_pause() {
        let mut t = Trackpad::default();
        let at = pos2(300.0, 300.0);
        let mut swiped = Vec::new();
        for i in 0..12 {
            swiped.push(frame(&mut t, vec![pad(TouchPhase::Move, vec2(30.0, 0.0))], 1.0 + f64::from(i) / 60.0, at, &zones(), can()).0);
        }
        assert_eq!(swiped.iter().flatten().count(), 1, "{swiped:?}");
        // The wheel rests, then another swipe.
        let again = frame(&mut t, vec![pad(TouchPhase::Move, vec2(-60.0, 0.0))], 3.0, at, &zones(), can()).0;
        assert_eq!(again, Some(Swipe::Forward));
    }

    #[test]
    fn a_mouse_notch_or_a_key_held_is_never_a_swipe() {
        let mut t = Trackpad::default();
        let at = pos2(300.0, 540.0);
        let ctrl = Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -60.0), phase: TouchPhase::Move, modifiers: Modifiers::CTRL, source: MouseWheelSource::Trackpad };
        let momentum = Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -60.0), phase: TouchPhase::Move, modifiers: Modifiers::NONE, source: MouseWheelSource::Momentum };
        for e in [notch(-1.0), ctrl, momentum] {
            let (swiped, left) = frame(&mut t, vec![e.clone()], 1.0, at, &zones(), can());
            assert_eq!(swiped, None);
            assert_eq!(left, vec![e]);
        }
    }

    #[test]
    fn a_windows_precision_touchpad_swipes_in_part_lines() {
        // No phases, and nothing like a whole notch: a swipe up the bar.
        let mut t = Trackpad::default();
        let line = |x: f32, y: f32| Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(x, y), phase: TouchPhase::Move, modifiers: Modifiers::NONE, source: MouseWheelSource::Unknown };
        assert_eq!(frame(&mut t, vec![line(0.0, -0.8)], 1.0, pos2(300.0, 540.0), &zones(), can()).0, Some(Swipe::Open));
        // A whole line is a wheel's notch, not a swipe.
        let mut t = Trackpad::default();
        assert_eq!(frame(&mut t, vec![line(0.0, -1.0)], 1.0, pos2(300.0, 540.0), &zones(), can()).0, None);
        // Sideways, the same.
        let mut t = Trackpad::default();
        assert_eq!(frame(&mut t, vec![line(0.8, 0.0)], 1.0, pos2(300.0, 300.0), &zones(), can()).0, Some(Swipe::Back));
    }

    #[test]
    fn a_shelf_takes_a_sideways_swipe() {
        // A row of cards that scrolls sideways, as a browser's scroller does.
        let mut t = Trackpad::default();
        let mut shelf = zones();
        shelf.sideways = true;
        let (swiped, left) = frame(&mut t, vec![pad(TouchPhase::Move, vec2(60.0, 0.0))], 1.0, pos2(300.0, 300.0), &shelf, can());
        assert_eq!(swiped, None);
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn nothing_to_go_to_passes_through() {
        let mut t = Trackpad::default();
        let nothing = Can::default();
        let (swiped, left) = frame(&mut t, vec![pad(TouchPhase::Move, vec2(60.0, 0.0))], 1.0, pos2(300.0, 300.0), &zones(), nothing);
        assert_eq!(swiped, None);
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn the_pointer_decides_where_the_swipe_is_a_frame_late() {
        // The frame's own moves move it: a swipe that starts over the page and goes on
        // over the bar is the bar's.
        let mut t = Trackpad::default();
        let mut events = vec![Event::PointerMoved(pos2(300.0, 540.0)), pad(TouchPhase::Move, vec2(0.0, -60.0))];
        assert_eq!(t.filter(&mut events, 1.0, Some(pos2(300.0, 300.0)), &zones(), &[], can()), Some(Swipe::Open));
    }

    #[test]
    fn without_a_pointer_nothing_fires() {
        let mut t = Trackpad::default();
        let mut events = vec![pad(TouchPhase::Move, vec2(60.0, 0.0))];
        assert_eq!(t.filter(&mut events, 1.0, None, &zones(), &[], can()), None);
        assert_eq!(events.len(), 1);
    }
}
