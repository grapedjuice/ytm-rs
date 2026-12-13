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

struct CornerSlide {
    pos: Pos2,
    to: Pos2,
    velocity: Vec2,
    updated: f64,
}

impl CornerSlide {
    fn new(pos: Pos2, to: Pos2, flick: Vec2, rate: f32, now: f64) -> Self {
        let travel = to - pos;
        let axis = travel.normalized();
        // Only the flick toward the corner launches the window. A short trip needs
        // less launch speed to brake before the edge, even with an accelerated trackpad.
        let speed = flick.dot(axis).clamp(0.0, (rate * travel.length()).min(3000.0));
        Self { pos, to, velocity: axis * speed, updated: now }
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
        if !self.swipe_to_corner || !self.showing() || self.notch_showing() || raw.viewport().outer_rect.is_none() || egui::Popup::is_any_open(ctx) || ctx.input(|i| i.pointer.any_down()) {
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
            let (to, bottom) = corner(area, Rect::from_min_max(outer.min + pad, outer.max - pad), flick, super::MARGIN / ctx.zoom_factor());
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
        let Some(slide) = &self.swipe.slide else { return };
        let half_pixel = 0.5 / ctx.pixels_per_point();
        let settled = slide.pos.distance(slide.to) <= half_pixel && slide.velocity.length() <= rate * half_pixel;
        let pos = if settled || theme::anim_off() {
            let to = slide.to;
            self.swipe.slide = None;
            to
        } else {
            ctx.request_repaint();
            slide.pos
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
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
