//! Two-finger swipes move the mini player once per gesture.

use egui::{Event, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchPhase, Vec2, vec2};

use crate::theme;
use crate::ui::wheel::{NOTCH_PX, PAUSE};

#[derive(Default)]
pub(super) struct Swipe {
    last: Option<f64>,
    phased: bool,
    claimed: bool,
    /// Cleared after snapping, so the remaining motion belongs to the same swipe.
    distance: Option<Vec2>,
    started: f64,
    flick: Option<Vec2>,
    slide: Option<CornerSlide>,
}

/// The centered or snapping pill's wait to stand still. Apart from `Swipe`, whose gesture
/// state is cleared while swiping is off.
#[derive(Default)]
pub(super) struct Centering {
    /// Where the window last stood still, and since when (app time, s).
    still: Option<(Rect, f64)>,
    /// A centering or snapping slide has just reached its end.
    landed_now: bool,
    /// Where the window was left after the last such slide, and where it was sent:
    /// a system that keeps it elsewhere isn't asked again until it moves or the place does.
    landed: Option<(Pos2, Pos2)>,
}

struct CornerSlide {
    pos: Pos2,
    to: Pos2,
    velocity: Vec2,
    updated: f64,
    /// Started by `place_when_still`, not by a swipe.
    centering: bool,
}

impl CornerSlide {
    fn new(pos: Pos2, to: Pos2, flick: Vec2, rate: f32, now: f64) -> Self {
        let travel = to - pos;
        let axis = travel.normalized();
        // Only the flick toward the corner launches the window. A short trip needs
        // less launch speed to brake before the edge, even with an accelerated trackpad.
        let speed = flick.dot(axis).clamp(0.0, (rate * travel.length()).min(3000.0));
        Self { pos, to, velocity: axis * speed, updated: now, centering: false }
    }

    fn advance(&mut self, now: f64, rate: f32) {
        let dt = (now - self.updated).max(0.0) as f32;
        let offset = self.pos - self.to;
        // Exact critically damped spring solution, including the incoming velocity.
        // Sampling it by elapsed time gives the same path at different refresh rates.
        let drift = (self.velocity + rate * offset) * dt;
        let decay = (-rate * dt).exp();
        self.pos = self.to + (offset + drift) * decay;
        self.velocity = (self.velocity - rate * drift) * decay;
        self.updated = now;
    }
}

impl Swipe {
    fn filter(&mut self, events: &mut Vec<Event>, time: f64, mut pointer: Option<Pos2>, bounds: Rect) {
        events.retain(|event| {
            match event {
                Event::PointerMoved(pos) => pointer = Some(*pos),
                Event::PointerGone => pointer = None,
                Event::PointerButton { pressed: true, .. } => {
                    pointer = None;
                    self.distance = None;
                    self.flick = None;
                    self.slide = None;
                }
                _ => {}
            }
            let Event::MouseWheel { unit, delta, phase, modifiers, source } = event else { return true };
            if *source == MouseWheelSource::Momentum {
                return !self.claimed;
            }
            let fresh = *phase == TouchPhase::Start || self.last.is_none_or(|last| !self.phased && time - last > PAUSE);
            let motion = match (source, unit) {
                (MouseWheelSource::Trackpad | MouseWheelSource::Unknown, MouseWheelUnit::Point) => *delta,
                // X11 and Windows precision touchpads report fractional lines without phases.
                (MouseWheelSource::Unknown, MouseWheelUnit::Line) if delta.x.fract() != 0.0 || delta.y.fract() != 0.0 || (!fresh && self.claimed) => *delta * NOTCH_PX,
                _ => return true,
            };
            if fresh {
                self.started = time;
                self.phased = *phase == TouchPhase::Start;
                self.claimed = modifiers.is_none() && pointer.is_some_and(|p| bounds.contains(p));
                self.distance = self.claimed.then_some(Vec2::ZERO);
            }
            self.last = Some(time);
            if !modifiers.is_none() {
                self.distance = None;
            }
            if *phase != TouchPhase::Cancel
                && let Some(total) = &mut self.distance
            {
                *total += motion;
                if total.length() >= 36.0 {
                    // An entire flick can arrive in one frame.
                    let elapsed = (time - self.started).max(1.0 / 60.0) as f32;
                    self.flick = Some(*total / elapsed);
                    self.distance = None;
                }
            }
            if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                self.last = None;
                self.distance = None;
            }
            !self.claimed
        });
    }
}

/// The range of window origins between the four snap positions, in viewport points.
fn corner_origins(area: Rect, size: Vec2, margin: f32) -> Rect {
    let space = (area.size() - size).max(Vec2::ZERO);
    let inset = Vec2::splat(margin).min(space / 2.0);
    Rect::from_min_max(area.min + inset, area.min + (space - inset))
}

pub(super) fn pill_alignment(ctx: &egui::Context, frame: &eframe::Frame) -> f32 {
    let Some(outer) = ctx.input(|i| i.viewport().outer_rect) else { return 1.0 };
    let Some(area) = work_area(ctx, frame) else { return 1.0 };
    let origins = corner_origins(area, outer.size(), super::MARGIN / ctx.zoom_factor());
    // Follow the window between edges so a collapsed pill also slides smoothly across.
    egui::remap_clamp(outer.left(), origins.x_range(), 0.0..=1.0)
}

/// The centered pill's place: the middle of the top or bottom edge of `area`, whichever
/// half the pill `outer` is in, and whether that's the bottom.
fn edge_middle(area: Rect, outer: Rect, margin: f32) -> (Pos2, bool) {
    let bottom = outer.center().y >= area.center().y;
    let origins = corner_origins(area, outer.size(), margin);
    (egui::pos2(origins.center().x, if bottom { origins.bottom() } else { origins.top() }), bottom)
}

/// How close (in points) a dropped pill has to come to one of its places for
/// `mini_pill_snap` to slide it there.
const SNAP_REACH: f32 = 24.0;

/// The snapping pill's place: of the four corners and the middles of the top and bottom
/// edges, the one nearest to the pill `outer` if it's within `reach`, and whether that's
/// at the bottom.
fn nearest_place(area: Rect, outer: Rect, margin: f32, reach: f32) -> Option<(Pos2, bool)> {
    let origins = corner_origins(area, outer.size(), margin);
    [origins.left(), origins.center().x, origins.right()]
        .into_iter()
        .flat_map(|x| [egui::pos2(x, origins.top()), egui::pos2(x, origins.bottom())])
        .filter(|place| place.distance(outer.min) <= reach)
        .min_by(|a, b| a.distance(outer.min).total_cmp(&b.distance(outer.min)))
        .map(|place| (place, outer.center().y >= area.center().y))
}

/// A nearly straight swipe keeps the nearer edge on the other axis. A diagonal
/// chooses both edges, even if the player starts in the opposite corner.
fn corner(area: Rect, outer: Rect, delta: Vec2, margin: f32) -> (Pos2, bool) {
    let edge = |along: f32, across: f32, near_high: bool| {
        if along.abs() < across.abs() * 0.4 { near_high } else { along > 0.0 }
    };
    let right = edge(delta.x, delta.y, outer.center().x >= area.center().x);
    let bottom = edge(delta.y, delta.x, outer.center().y >= area.center().y);
    let origins = corner_origins(area, outer.size(), margin);
    (egui::pos2(if right { origins.right() } else { origins.left() }, if bottom { origins.bottom() } else { origins.top() }), bottom)
}

impl super::Mini {
    pub(in crate::ui) fn swipe_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.swipe_to_corner {
            // The centered or snapping pill's slide (`place_when_still`) goes on without swiping,
            // unless the pointer takes the window.
            let slide = self.swipe.slide.take().filter(|_| !ctx.input(|i| i.pointer.any_down()));
            self.swipe = Swipe { slide, ..Swipe::default() };
            return;
        }
        if !self.showing() || raw.viewport().outer_rect.is_none() || egui::Popup::is_any_open(ctx) || ctx.input(|i| i.pointer.any_down()) {
            self.swipe = Swipe::default();
            return;
        }
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let bounds = self.swipe_bounds(raw.screen_rect.unwrap_or_else(|| ctx.content_rect()));
        self.swipe.filter(&mut raw.events, raw.time.unwrap_or_default(), pointer, bounds);
    }

    /// Where a swipe can start: the strip, not its Up next list, which scrolls instead
    /// (the whole gesture, its momentum too).
    pub(super) fn swipe_bounds(&self, window: Rect) -> Rect {
        if self.up_next && !super::pill_now() && !super::video_active() {
            Rect::from_min_size(window.min, vec2(window.width(), window.height().min(super::SIZE.y)))
        } else {
            window
        }
    }

    pub(in crate::ui) fn snap_after_swipe(&mut self, ctx: &egui::Context, frame: &eframe::Frame, now: f64) {
        // For the strip's Up next list, which keeps above the taskbar.
        self.work_area = (self.showing() && !super::pill_now() && !super::video_active()).then(|| work_area(ctx, frame)).flatten();
        if !self.showing() || super::moving() {
            self.swipe.slide = None;
            self.swipe.flick = None;
            self.centering.still = None;
            return;
        }
        let rate = 1.0 / theme::secs(0.025) as f32;
        if let Some(slide) = &mut self.swipe.slide {
            slide.advance(now, rate);
        }
        if let Some(flick) = self.swipe.flick.take()
            && let Some(outer) = ctx.input(|i| i.viewport().outer_rect)
            && let Some(area) = work_area(ctx, frame)
        {
            let flick = finger_direction(flick);
            // The pill goes to the corner, not the room around it in its window.
            let pad = vec2(0.0, super::pad());
            let pill = Rect::from_min_max(outer.min + pad, outer.max - pad);
            let margin = super::MARGIN / ctx.zoom_factor();
            let (mut to, bottom) = corner(area, pill, flick, margin);
            if self.pill_centered && super::pill_now() {
                // Only up or down: the pill keeps to the middle.
                to.x = edge_middle(area, pill, margin).0.x;
            }
            let to = to - pad;
            if self.card {
                // The card stays on the screen: away from the edge the pill goes to.
                self.up = bottom;
            }
            if let Some(slide) = &mut self.swipe.slide {
                slide.to = to;
            } else if outer.min != to {
                self.swipe.slide = Some(CornerSlide::new(outer.min, to, flick, rate, now));
            }
        }
        let half_pixel = 0.5 / ctx.pixels_per_point();
        if self.swipe.slide.is_none() && (self.pill_centered || self.pill_snap) && super::pill_now() {
            self.place_when_still(ctx, frame, now, rate, half_pixel);
        }
        let Some(slide) = &self.swipe.slide else { return };
        let settled = slide.pos.distance(slide.to) <= half_pixel && slide.velocity.length() <= rate * half_pixel;
        let pos = if settled || theme::anim_off() {
            let to = slide.to;
            self.centering.landed_now = slide.centering;
            self.swipe.slide = None;
            to
        } else {
            ctx.request_repaint();
            slide.pos
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
    }
}

impl super::Mini {
    /// Once the pill has stood still for a moment (dragged, swiped, shown, or its screen
    /// changed), it slides to the middle of the top or bottom edge, whichever is nearer,
    /// or with `mini_pill_snap` alone to a corner or edge middle it was dropped near.
    fn place_when_still(&mut self, ctx: &egui::Context, frame: &eframe::Frame, now: f64, rate: f32, half_pixel: f32) {
        let landed_now = std::mem::take(&mut self.centering.landed_now);
        if ctx.input(|i| i.pointer.any_down()) {
            self.centering.still = None;
            return;
        }
        let Some(outer) = ctx.input(|i| i.viewport().outer_rect) else { return };
        let Some(area) = work_area(ctx, frame) else { return };
        let since = match self.centering.still {
            Some((at, since)) if at.min.distance(outer.min) < half_pixel && (at.size() - outer.size()).length() < half_pixel => since,
            _ => {
                self.centering.still = Some((outer, now));
                now
            }
        };
        let pad = vec2(0.0, super::pad());
        let pill = Rect::from_min_max(outer.min + pad, outer.max - pad);
        let margin = super::MARGIN / ctx.zoom_factor();
        let place = if self.pill_centered {
            Some(edge_middle(area, pill, margin))
        } else {
            nearest_place(area, pill, margin, SNAP_REACH / ctx.zoom_factor())
        };
        // Dropped away from every place: it stays where it was put.
        let Some((to, bottom)) = place else { return };
        let to = to - pad;
        if landed_now {
            self.centering.landed = Some((outer.min, to));
        }
        let near = |a: Pos2, b: Pos2| a.distance(b) <= half_pixel;
        if near(outer.min, to) || self.centering.landed.is_some_and(|(at, sent)| near(at, outer.min) && near(sent, to)) {
            return;
        }
        let wait = super::SNAP_AFTER - (now - since);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.05)));
            return;
        }
        if self.card {
            self.up = bottom;
        }
        self.swipe.slide = Some(CornerSlide { centering: true, ..CornerSlide::new(outer.min, to, Vec2::ZERO, rate, now) });
    }
}

#[cfg(target_os = "macos")]
fn work_area(ctx: &egui::Context, frame: &eframe::Frame) -> Option<Rect> {
    use objc2_app_kit::NSView;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::AppKit(handle) = frame.window_handle().ok()?.as_raw() else { return None };
    // SAFETY: eframe lends the root window's view on the UI thread for this frame.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let window = view.window()?;
    let visible = window.screen()?.visibleFrame();
    let win = window.frame();
    // Express AppKit's bottom-up coordinates relative to the known window corner.
    let offset = vec2((visible.origin.x - win.origin.x) as f32, (win.origin.y + win.size.height - visible.origin.y - visible.size.height) as f32);
    let zoom = ctx.zoom_factor();
    let origin = ctx.input(|i| i.viewport().outer_rect)?.min + offset / zoom;
    Some(Rect::from_min_size(origin, vec2(visible.size.width as f32, visible.size.height as f32) / zoom))
}

#[cfg(not(target_os = "macos"))]
fn work_area(ctx: &egui::Context, frame: &eframe::Frame) -> Option<Rect> {
    let area = crate::fullscreen::work_area().or_else(|| {
        let monitor = frame.winit_window()?.current_monitor()?;
        let pos = monitor.position();
        let size = monitor.size();
        Some(Rect::from_min_size(egui::pos2(pos.x as f32, pos.y as f32), vec2(size.width as f32, size.height as f32)))
    })?;
    Some(area / ctx.pixels_per_point())
}

fn finger_direction(delta: Vec2) -> Vec2 {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSString, NSUserDefaults};
        let defaults = NSUserDefaults::standardUserDefaults();
        let natural = NSString::from_str("com.apple.swipescrolldirection");
        if defaults.objectForKey(&natural).is_some() && !defaults.boolForKey(&natural) {
            return -delta;
        }
    }
    delta
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, pos2};

    #[test]
    fn a_flick_sets_the_launch_speed_and_brakes_at_a_near_corner() {
        let mut slide = CornerSlide::new(pos2(0.0, 0.0), pos2(10.0, 0.0), vec2(5000.0, 10.0), 40.0, 0.0);
        assert_eq!(slide.velocity, vec2(400.0, 0.0));
        let mut previous = slide.pos;
        for frame in 1..=30 {
            slide.advance(frame as f64 / 120.0, 40.0);
            assert!((previous.x..=10.0).contains(&slide.pos.x));
            previous = slide.pos;
        }
        assert!(slide.pos.distance(slide.to) < 0.01);
    }

    #[test]
    fn redirecting_carries_velocity_across_frames() {
        let motion = || CornerSlide::new(pos2(800.0, 600.0), pos2(16.0, 16.0), vec2(-400.0, -200.0), 40.0, 0.0);
        let mut slide = motion();
        slide.advance(0.04, 40.0);
        let mut finer = motion();
        for i in 1..=4 {
            finer.advance(f64::from(i) / 100.0, 40.0);
        }
        assert!(finer.pos.distance(slide.pos) < 0.001);
        assert!((finer.velocity - slide.velocity).length() < 0.01);

        let turn = slide.pos;
        slide.to = pos2(800.0, 600.0);
        slide.advance(0.041, 40.0);
        assert!(slide.pos.x < turn.x && slide.pos.y < turn.y);
        slide.advance(0.12, 40.0);
        assert!(slide.pos.x > turn.x && slide.pos.y > turn.y);
    }

    #[test]
    fn swipes_choose_corners_on_the_current_display() {
        let area = Rect::from_min_max(pos2(-1200.0, 50.0), pos2(-200.0, 850.0));
        let size = vec2(300.0, 120.0);
        let snap = |from, dx, dy| corner(area, Rect::from_min_size(from, size), vec2(dx, dy), 16.0).0;
        let (tl, tr) = (pos2(-1184.0, 66.0), pos2(-516.0, 66.0));
        let (bl, br) = (pos2(tl.x, 714.0), pos2(tr.x, 714.0));
        let free = pos2(-900.0, 300.0);
        assert_eq!(snap(free, 40.0, 2.0), tr);
        assert_eq!(snap(pos2(-900.0, 550.0), -40.0, 0.0), bl);
        for (dx, dy, target) in [(-40.0, -30.0, tl), (40.0, -30.0, tr), (-40.0, 30.0, bl), (40.0, 30.0, br)] {
            assert_eq!(snap(free, dx, dy), target);
        }
        for (top, bottom) in [(tl, bl), (tr, br)] {
            assert_eq!(snap(bottom, 3.0, -40.0), top);
            assert_eq!(snap(top, -3.0, 40.0), bottom);
            assert_eq!(snap(bottom, 0.0, 40.0), bottom);
        }
        assert_eq!(corner(area, Rect::from_min_size(free, area.size() * 2.0), vec2(40.0, 30.0), 16.0).0, area.min);
    }

    #[test]
    fn the_centered_pill_takes_the_middle_of_the_nearer_edge() {
        let area = Rect::from_min_max(pos2(-1200.0, 50.0), pos2(-200.0, 850.0));
        let size = vec2(300.0, 120.0);
        let place = |from| edge_middle(area, Rect::from_min_size(from, size), 16.0);
        // Halfway between the corners a swipe reaches, with the same margin.
        let (top, bottom) = (pos2(-850.0, 66.0), pos2(-850.0, 714.0));
        assert_eq!(place(pos2(-1184.0, 66.0)), (top, false));
        assert_eq!(place(pos2(-516.0, 714.0)), (bottom, true));
        assert_eq!(place(pos2(-900.0, 300.0)), (top, false));
        assert_eq!(place(pos2(-900.0, 400.0)), (bottom, true));
        // Its own place stays put.
        assert_eq!(place(bottom), (bottom, true));
    }

    #[test]
    fn a_dropped_pill_snaps_only_near_a_corner_or_edge_middle() {
        let area = Rect::from_min_max(pos2(-1200.0, 50.0), pos2(-200.0, 850.0));
        let size = vec2(300.0, 120.0);
        let place = |from| nearest_place(area, Rect::from_min_size(from, size), 16.0, 24.0);
        let (top_left, bottom_middle, bottom_right) = (pos2(-1184.0, 66.0), pos2(-850.0, 714.0), pos2(-516.0, 714.0));
        assert_eq!(place(pos2(-1170.0, 75.0)), Some((top_left, false)));
        assert_eq!(place(pos2(-860.0, 700.0)), Some((bottom_middle, true)));
        assert_eq!(place(pos2(-500.0, 730.0)), Some((bottom_right, true)), "also from past the place");
        assert_eq!(place(bottom_right), Some((bottom_right, true)), "its own place stays put");
        // Further away than the reach, or between places: left where it was dropped.
        assert_eq!(place(pos2(-1150.0, 66.0)), None);
        assert_eq!(place(pos2(-900.0, 400.0)), None);
    }

    fn pad(phase: TouchPhase, delta: Vec2) -> Event {
        Event::MouseWheel { unit: MouseWheelUnit::Point, source: MouseWheelSource::Trackpad, phase, delta, modifiers: Modifiers::NONE }
    }

    #[test]
    fn one_move_per_gesture_even_after_a_pause_or_momentum() {
        use TouchPhase::*;
        let mut swipe = Swipe::default();
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 112.0));
        let mut feed = |time, events: Vec<Event>| {
            let mut events = events;
            swipe.filter(&mut events, time, Some(bounds.center()), bounds);
            assert!(events.is_empty());
            swipe.flick.take()
        };
        assert_eq!(feed(0.0, vec![pad(Start, vec2(10.0, 1.0))]), None);
        assert_eq!(feed(0.02, vec![pad(Move, vec2(30.0, 4.0))]), Some(vec2(40.0, 5.0) / 0.02));
        assert_eq!(feed(1.0, vec![pad(Move, vec2(-80.0, 2.0)), pad(End, Vec2::ZERO)]), None);
        let coast = Event::MouseWheel { unit: MouseWheelUnit::Point, source: MouseWheelSource::Momentum, phase: Start, delta: vec2(-60.0, 0.0), modifiers: Modifiers::NONE };
        assert_eq!(feed(1.01, vec![coast]), None);
        assert_eq!(feed(1.03, vec![pad(Start, vec2(0.0, -60.0))]), Some(vec2(0.0, -60.0) / (1.0 / 60.0)));
    }

    /// A swipe begun over the open Up next list scrolls it, its momentum too; one begun
    /// over the strip above still moves the window.
    #[test]
    fn swipes_over_the_up_next_list_scroll_it() {
        use TouchPhase::*;
        let mut mini = super::super::Mini::load(|_: &str| None);
        let window = Rect::from_min_size(Pos2::ZERO, vec2(400.0, super::super::SIZE.y + super::super::UP_NEXT_H));
        assert_eq!(mini.swipe_bounds(window), window);
        mini.up_next = true;
        let bounds = mini.swipe_bounds(window);
        assert_eq!(bounds, Rect::from_min_size(Pos2::ZERO, vec2(400.0, super::super::SIZE.y)));
        let mut swipe = Swipe::default();
        let over_list = pos2(200.0, 250.0);
        let coast = Event::MouseWheel { unit: MouseWheelUnit::Point, source: MouseWheelSource::Momentum, phase: Move, delta: vec2(0.0, -30.0), modifiers: Modifiers::NONE };
        let mut events = vec![pad(Start, vec2(0.0, -20.0)), pad(Move, vec2(0.0, -40.0)), pad(End, Vec2::ZERO), coast.clone()];
        let original = events.clone();
        swipe.filter(&mut events, 0.0, Some(over_list), bounds);
        assert_eq!(events, original);
        assert!(swipe.flick.is_none());
        // Over the strip: the gesture is the swipe's, momentum and all.
        let mut events = vec![pad(Start, vec2(0.0, -20.0)), pad(Move, vec2(0.0, -40.0)), pad(End, Vec2::ZERO), coast];
        swipe.filter(&mut events, 1.0, Some(pos2(200.0, 50.0)), bounds);
        assert!(events.is_empty());
        assert!(swipe.flick.is_some());
    }

    #[test]
    fn wheel_modifiers_and_gestures_started_outside_pass_through() {
        let mut swipe = Swipe::default();
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 112.0));
        let wheel = |unit, source, modifiers| Event::MouseWheel { unit, source, modifiers, delta: vec2(1.0, 0.0), phase: TouchPhase::Start };
        let mut events = vec![
            wheel(MouseWheelUnit::Line, MouseWheelSource::Wheel, Modifiers::NONE),
            wheel(MouseWheelUnit::Point, MouseWheelSource::Trackpad, Modifiers::CTRL),
            Event::PointerGone,
            pad(TouchPhase::Start, vec2(2.0, 2.0)),
            Event::PointerMoved(bounds.center()),
            pad(TouchPhase::Move, vec2(0.0, 60.0)),
        ];
        let original = events.clone();
        swipe.filter(&mut events, 1.0, Some(bounds.center()), bounds);
        assert_eq!(events, original);
        assert!(swipe.flick.is_none());
    }
}
