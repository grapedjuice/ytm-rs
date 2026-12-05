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
    direction: Option<Vec2>,
    slide: Option<CornerSlide>,
}

struct CornerSlide {
    from: Pos2,
    to: Pos2,
    started: f64,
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
                    self.direction = None;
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
                    self.direction = Some(*total);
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

/// A nearly straight swipe keeps the nearer edge on the other axis. A diagonal
/// chooses both edges, even if the player starts in the opposite corner.
fn corner(area: Rect, outer: Rect, delta: Vec2, margin: f32) -> (Pos2, bool) {
    let edge = |along: f32, across: f32, near_high: bool| {
        if along.abs() < across.abs() * 0.4 { near_high } else { along > 0.0 }
    };
    let right = edge(delta.x, delta.y, outer.center().x >= area.center().x);
    let bottom = edge(delta.y, delta.x, outer.center().y >= area.center().y);
    let space = (area.size() - outer.size()).max(Vec2::ZERO);
    let inset = Vec2::splat(margin).min(space / 2.0);
    let far = space - inset;
    (area.min + vec2(if right { far.x } else { inset.x }, if bottom { far.y } else { inset.y }), bottom)
}

impl super::Mini {
    pub(in crate::ui) fn swipe_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.showing() || raw.viewport().outer_rect.is_none() || egui::Popup::is_any_open(ctx) || ctx.input(|i| i.pointer.any_down()) {
            self.swipe = Swipe::default();
            return;
        }
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        self.swipe.filter(&mut raw.events, raw.time.unwrap_or_default(), pointer, raw.screen_rect.unwrap_or_else(|| ctx.content_rect()));
    }

    pub(in crate::ui) fn snap_after_swipe(&mut self, ctx: &egui::Context, frame: &eframe::Frame, now: f64) {
        if !self.showing() || super::moving() {
            self.swipe.slide = None;
            self.swipe.direction = None;
            return;
        }
        if let Some(delta) = self.swipe.direction.take()
            && let Some(outer) = ctx.input(|i| i.viewport().outer_rect)
            && let Some(area) = work_area(ctx, frame)
        {
            let (to, bottom) = corner(area, outer, finger_direction(delta), super::MARGIN / ctx.zoom_factor());
            if self.card && self.grown {
                // When the card closes, the pill stays against the same screen edge.
                self.up = bottom;
                self.lifted = bottom;
            }
            // A new swipe can redirect the window from wherever it has reached.
            if self.swipe.slide.as_ref().is_none_or(|slide| slide.to != to) {
                self.swipe.slide = (outer.min != to).then_some(CornerSlide { from: outer.min, to, started: now });
            }
        }
        let Some(slide) = &self.swipe.slide else { return };
        let progress = ((now - slide.started) / theme::secs(0.32)) as f32;
        let pos = if progress >= 1.0 || theme::anim_off() {
            let to = slide.to;
            self.swipe.slide = None;
            to
        } else {
            ctx.request_repaint();
            slide.from.lerp(slide.to, theme::ease_in_out(progress))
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
            swipe.direction.take()
        };
        assert_eq!(feed(0.0, vec![pad(Start, vec2(10.0, 1.0))]), None);
        assert_eq!(feed(0.02, vec![pad(Move, vec2(30.0, 4.0))]), Some(vec2(40.0, 5.0)));
        assert_eq!(feed(1.0, vec![pad(Move, vec2(-80.0, 2.0)), pad(End, Vec2::ZERO)]), None);
        let coast = Event::MouseWheel { unit: MouseWheelUnit::Point, source: MouseWheelSource::Momentum, phase: Start, delta: vec2(-60.0, 0.0), modifiers: Modifiers::NONE };
        assert_eq!(feed(1.01, vec![coast]), None);
        assert_eq!(feed(1.03, vec![pad(Start, vec2(0.0, -60.0))]), Some(vec2(0.0, -60.0)));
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
        assert!(swipe.direction.is_none());
    }
}
