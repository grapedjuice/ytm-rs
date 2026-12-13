//! A fixed-size native window with a shape that follows the painted mini player.
use std::cell::RefCell;
use std::time::{Duration, Instant};

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Ui, ViewportCommand, pos2, vec2};

use super::{Geometry, HOVER_W, LYRICS_H, PILL_H, PILL_W, QUEUE_EXTRA_H, hover_rect, menus_area, modal_open};

#[path = "windows_glass.rs"]
mod glass;

struct State {
    window: platform::Window,
    monitor: Option<(Option<String>, Rect)>,
    area: Option<Rect>,
    monitors: Vec<Rect>,
    next_monitor_check: Option<Instant>,
    pointer: Option<(Pos2, bool)>,
    hidden: bool,
    editing: bool,
    regions: Vec<Region>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

pub(in crate::ui::mini) fn sync(frame: &eframe::Frame, entering: bool, floating: bool) {
    STATE.with_borrow_mut(|state| {
        if state.is_none() && entering {
            let Some(window) = platform::Window::new(frame) else { return };
            *state = Some(State {
                window,
                monitor: None,
                area: None,
                monitors: Vec::new(),
                next_monitor_check: None,
                pointer: None,
                hidden: false,
                editing: false,
                regions: Vec::new(),
            });
        }
        let Some(state) = state.as_mut() else { return };
        if !floating {
            state.monitor = None;
            state.next_monitor_check = None;
        } else {
            state.pointer = state.window.pointer();
        }
        if !(entering || floating) {
            state.area = None;
            return;
        }
        let now = Instant::now();
        if state.next_monitor_check.is_some_and(|next| now < next) {
            return;
        }
        let Some(window) = frame.winit_window() else { return };
        let current = window.current_monitor();
        let primary = window.primary_monitor();
        let mut fallback = None;
        let mut selected = None;
        state.monitors.clear();
        for monitor in window.available_monitors() {
            let (p, size) = (monitor.position(), monitor.size());
            let rect = Rect::from_min_size(pos2(p.x as f32, p.y as f32), vec2(size.width as f32, size.height as f32));
            state.monitors.push(rect);
            let name = monitor.name();
            let wanted = match &state.monitor {
                Some((previous, bounds)) => previous.as_ref().map_or(rect == *bounds, |n| name.as_ref() == Some(n)),
                None => current.as_ref() == Some(&monitor),
            };
            if wanted {
                selected = Some((name, rect));
            } else if fallback.is_none() || primary.as_ref() == Some(&monitor) {
                fallback = Some((name, rect));
            }
        }
        let screen = selected.or(fallback);
        state.area = screen.as_ref().map(|(_, area)| state.window.work_area(*area));
        state.monitor = screen;
        state.next_monitor_check = Some(now + Duration::from_millis(400));
    });
}

fn layout(area: Rect, ppp: f32) -> Option<Geometry> {
    let work = area / ppp;
    let margin = 12.0;
    let width = work.width().min(560.0);
    let height = (work.height() - margin).min(560.0);
    let top = pos2(work.center().x, work.top() + margin);
    let hover = hover_rect(top, PILL_H, false);
    if width < HOVER_W + 16.0 || height < hover.height() + QUEUE_EXTRA_H.max(LYRICS_H) + 56.0 {
        return None;
    }
    let screen = Rect::from_min_size(top - vec2(width / 2.0, 0.0), vec2(width, height));
    let idle = Rect::from_min_size(top - vec2(PILL_W / 2.0, 0.0), vec2(PILL_W, PILL_H));
    Some(Geometry {
        screen,
        idle,
        hover,
        notch_h: PILL_H,
        has_notch: false,
        native_to_ui: 1.0,
    })
}

pub(in crate::ui::mini) fn geometry(ppp: f32) -> Option<Geometry> {
    STATE.with_borrow(|state| layout(state.as_ref()?.area?, ppp))
}

pub(in crate::ui::mini) fn work_area() -> Option<Rect> {
    STATE.with_borrow(|state| state.as_ref()?.area)
}

pub(in crate::ui::mini) fn on_a_monitor(rect: Rect) -> bool {
    STATE.with_borrow(|state| state.as_ref().is_none_or(|s| s.monitors.iter().any(|area| area.intersects(rect))))
}

pub(in crate::ui::mini) fn place(ctx: &egui::Context, geometry: Geometry) {
    let size = geometry.screen.size();
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(size));
    ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(size));
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(geometry.screen.min));
}

pub(in crate::ui::mini) fn settle_position(ctx: &egui::Context, screen: Rect) {
    // Some window managers clamp the first move using the dimensions of the full
    // window. With the new size applied, send the corrected client position.
    let offset = ctx.input(|i| {
        let viewport = i.viewport();
        let (outer, inner) = (viewport.outer_rect?, viewport.inner_rect?);
        ((inner.size() - screen.size()).length() <= 2.0 && (inner.min - screen.min).length() > 3.0).then_some(inner.min - outer.min)
    });
    if let Some(offset) = offset {
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(screen.min - offset));
    }
}

pub(in crate::ui::mini) fn ready(ctx: &egui::Context, screen: Rect) -> bool {
    ctx.input(|i| i.viewport().inner_rect)
        .is_some_and(|inner| (inner.size() - screen.size()).length() <= 2.0 && (inner.min - screen.min).length() <= 3.0)
}

pub(in crate::ui::mini) fn hide(floating: bool) -> bool {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state.as_mut() else { return false };
        if !state.window.hide() {
            return false;
        }
        state.hidden = true;
        state.regions.clear();
        state.editing = false;
        platform::set_floating(floating);
        platform::set_non_activating(floating);
        true
    })
}

pub(in crate::ui::mini) fn show(floating: bool) -> bool {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state.as_mut() else { return false };
        if floating && (state.regions.is_empty() || !state.window.clip(&state.regions)) {
            return false;
        }
        if !state.window.show(floating) {
            return false;
        }
        state.hidden = false;
        true
    })
}

pub(in crate::ui::mini) fn restore() {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state.as_mut() {
            state.window.show(false);
            state.hidden = false;
            state.regions.clear();
            state.editing = false;
        }
        platform::set_floating(false);
        platform::set_non_activating(false);
    });
}

pub(in crate::ui::mini) use platform::non_activating;
pub(in crate::ui::mini) use platform::frame_message;

pub(super) fn mouse(ppp: f32) -> Option<Pos2> {
    STATE.with_borrow(|state| Some(state.as_ref()?.pointer?.0 / ppp))
}

pub(super) fn primary_down() -> bool {
    STATE.with_borrow(|state| state.as_ref().and_then(|s| s.pointer).is_some_and(|(_, down)| down))
}

pub(super) fn focus_dialog(ctx: &egui::Context, editing: bool) {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state.as_mut() else { return };
        if editing != state.editing {
            state.editing = editing;
            platform::set_non_activating(!editing);
            if editing {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    radius: i32,
}

impl Region {
    fn new(rect: Rect, radius: f32, ppp: f32) -> Option<Self> {
        rect.is_positive().then(|| Self {
            left: (rect.left() * ppp).floor() as i32,
            top: (rect.top() * ppp).floor() as i32,
            right: (rect.right() * ppp).ceil() as i32,
            bottom: (rect.bottom() * ppp).ceil() as i32,
            radius: (radius * ppp).round() as i32,
        })
    }
}

pub(super) fn painted(ctx: &egui::Context, shape: Rect, radius: f32, toast: Option<Rect>) {
    let bounds = ctx.content_rect();
    let ppp = ctx.pixels_per_point();
    STATE.with_borrow_mut(|state| {
        let Some(state) = state.as_mut() else { return };
        let mut regions = Vec::with_capacity(3);
        let mut include = |r: Rect, radius| regions.extend(Region::new(r.intersect(bounds), radius, ppp));
        if modal_open(ctx) {
            include(bounds, 0.0);
        } else {
            include(shape, radius);
            if egui::Popup::is_any_open(ctx) {
                include(menus_area(ctx), 0.0);
            }
            if let Some(toast) = toast {
                include(toast, toast.height() / 2.0);
            }
        }
        if regions != state.regions && (state.hidden || state.window.clip(&regions)) {
            state.regions = regions;
        }
        state.window.material(state.regions.first().copied());
    });
}

pub(super) fn paint_surface(ui: &Ui, shape: Rect, corners: CornerRadius, colors: [Color32; 2]) {
    // Keep the controls translucent over native glass. Without a GPU, skip the native
    // backdrop and let the desktop show through the same painted surface.
    let glass = crate::backdrop::floating_glass() || !crate::backdrop::hardware_gpu_available();
    let opacity = if glass { 28 } else { 168 };
    let accent = colors[0];
    let color = |base, channel| base + channel / 8;
    ui.painter().rect_filled(
        shape,
        corners,
        Color32::from_rgba_unmultiplied(color(16, accent.r()), color(20, accent.g()), color(29, accent.b()), opacity),
    );
    // Keep the song's two theme colors over the live backdrop. The gradient is
    // clipped to the rounded surface so glass stays colored even while collapsed.
    let radius = f32::from(corners.nw).min(shape.height() / 2.0).min(shape.width() / 2.0);
    let mut gradient = egui::Mesh::default();
    const ROWS: usize = 24;
    for row in 0..=ROWS {
        let t = row as f32 / ROWS as f32;
        let y = egui::lerp(shape.top()..=shape.bottom(), t);
        let edge = (y - shape.top()).min(shape.bottom() - y);
        let inset = if edge < radius { radius - (radius * radius - (radius - edge).powi(2)).max(0.0).sqrt() } else { 0.0 };
        let tint = crate::theme::lerp_color(colors[0], colors[1], t);
        let tint = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), if glass { 48 } else { 58 });
        gradient.colored_vertex(pos2(shape.left() + inset, y), tint);
        gradient.colored_vertex(pos2(shape.right() - inset, y), tint);
        if row > 0 {
            let i = (row as u32 - 1) * 2;
            gradient.add_triangle(i, i + 1, i + 3);
            gradient.add_triangle(i, i + 3, i + 2);
        }
    }
    ui.painter().add(egui::Shape::mesh(gradient));
    ui.painter().rect_stroke(
        shape.shrink(0.5),
        corners,
        Stroke::new(1.0, Color32::from_white_alpha(65)),
        StrokeKind::Inside,
    );
    if glass {
        // A narrow upper reflection gives the blurred surface an edge without
        // covering the desktop with the opaque tint used by the regular card.
        let radius = f32::from(corners.nw).min(shape.height() / 2.0);
        ui.painter().line_segment(
            [shape.left_top() + vec2(radius, 1.0), shape.right_top() + vec2(-radius, 1.0)],
            Stroke::new(0.7, Color32::from_white_alpha(96)),
        );
        ui.painter().rect_stroke(
            shape.shrink(1.5),
            corners,
            Stroke::new(0.5, Color32::from_white_alpha(24)),
            StrokeKind::Inside,
        );
    }
}

mod platform {
    use std::cell::{Cell, RefCell};
    use std::sync::atomic::{AtomicBool, Ordering};

    use egui::{Pos2, Rect, pos2};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWMNCRP_DISABLED, DWMNCRP_USEWINDOWSTYLE, DWMWA_CLOAK, DWMWA_NCRENDERING_POLICY, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromPoint, RGN_OR, SetWindowRgn,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetCursorPos, GetWindowLongW, SetWindowLongW, WM_NCACTIVATE, WM_NCPAINT, WM_SETTEXT, WS_VISIBLE,
    };

    use super::{Region, glass};

    static NON_ACTIVATING: AtomicBool = AtomicBool::new(false);
    // Dialogs may take focus while the floating player still owns the window frame.
    static FLOATING: AtomicBool = AtomicBool::new(false);

    pub(super) fn set_floating(on: bool) {
        FLOATING.store(on, Ordering::Relaxed);
    }

    /// Keep native caption painting out of the floating player's transparent surface.
    pub(in crate::ui::mini) unsafe fn frame_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        if !FLOATING.load(Ordering::Relaxed) {
            return None;
        }
        match msg {
            WM_SETTEXT => {
                // WM_SETTEXT can paint the caption directly, without WM_NCPAINT.
                // Clear only its visibility flag during default processing so the
                // taskbar/Alt+Tab title updates without a native caption flashing.
                // No ShowWindow or frame change is needed, and the canvas stays put.
                // SAFETY: the HWND and message belong to this UI thread. Restore only
                // the visibility bit so other subclasses' style changes survive.
                Some(unsafe {
                    let style = GetWindowLongW(hwnd, GWL_STYLE);
                    let visible = style & WS_VISIBLE.0 as i32;
                    if visible != 0 {
                        SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_VISIBLE.0 as i32));
                    }
                    let result = DefSubclassProc(hwnd, msg, wparam, lparam);
                    if visible != 0 {
                        SetWindowLongW(hwnd, GWL_STYLE, GetWindowLongW(hwnd, GWL_STYLE) | visible);
                    }
                    result
                })
            }
            WM_NCACTIVATE => {
                // -1 lets winit observe activation without repainting the caption.
                // SAFETY: forwards the window's message with the documented no-paint flag.
                unsafe { DefSubclassProc(hwnd, msg, wparam, LPARAM(-1)); }
                Some(LRESULT(1))
            }
            WM_NCPAINT => Some(LRESULT(0)),
            _ => None,
        }
    }

    pub(in crate::ui::mini) fn non_activating() -> bool {
        NON_ACTIVATING.load(Ordering::Relaxed)
    }

    pub(super) fn set_non_activating(on: bool) {
        NON_ACTIVATING.store(on, Ordering::Relaxed);
    }

    pub(super) struct Window {
        hwnd: HWND,
        hidden: Cell<bool>,
        glass: RefCell<glass::Glass>,
    }

    impl Window {
        pub(super) fn new(frame: &eframe::Frame) -> Option<Self> {
            let RawWindowHandle::Win32(handle) = frame.window_handle().ok()?.as_raw() else {
                return None;
            };
            Some(Self {
                hwnd: HWND(handle.hwnd.get() as _),
                hidden: Cell::new(false),
                glass: RefCell::new(glass::Glass::default()),
            })
        }

        pub(super) fn work_area(&self, area: Rect) -> Rect {
            let center = area.center();
            let center = POINT {
                x: center.x as i32,
                y: center.y as i32,
            };
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            // SAFETY: the monitor is selected by a point on it, and the output is correctly sized.
            if !unsafe { GetMonitorInfoW(MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST), &mut info) }.as_bool() {
                return area;
            }
            let r = info.rcWork;
            Rect::from_min_max(pos2(r.left as f32, r.top as f32), pos2(r.right as f32, r.bottom as f32))
        }

        pub(super) fn pointer(&self) -> Option<(Pos2, bool)> {
            let mut p = POINT::default();
            // SAFETY: the output is a live POINT. A negative key state means it is currently down.
            unsafe {
                GetCursorPos(&mut p).ok()?;
                Some((pos2(p.x as f32, p.y as f32), GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0))
            }
        }

        fn cloak(&self, on: bool) -> bool {
            let on = i32::from(on);
            // SAFETY: the window belongs to this UI thread and the attribute takes a BOOL.
            unsafe { DwmSetWindowAttribute(self.hwnd, DWMWA_CLOAK, (&raw const on).cast(), size_of_val(&on) as u32) }.is_ok()
        }

        pub(super) fn hide(&self) -> bool {
            self.glass.borrow_mut().hide();
            let hidden = self.cloak(true);
            self.hidden.set(hidden);
            hidden
        }

        pub(super) fn show(&self, floating: bool) -> bool {
            // SAFETY: this is the live window, on its UI thread.
            let restored = if floating {
                true
            } else {
                self.glass.borrow_mut().hide();
                let policy = DWMNCRP_USEWINDOWSTYLE;
                // SAFETY: the original window policy is restored with the full window.
                unsafe {
                    let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_NCRENDERING_POLICY, (&raw const policy).cast(), size_of_val(&policy) as u32);
                    SetWindowRgn(self.hwnd, None, true) != 0
                }
            };
            let shown = self.cloak(false) && restored;
            if shown {
                self.hidden.set(false);
            }
            shown
        }

        pub(super) fn material(&self, region: Option<Region>) {
            if let Some(region) = region.filter(|_| !self.hidden.get()) {
                self.glass.borrow_mut().sync(self.hwnd, region);
            } else {
                self.glass.borrow_mut().hide();
            }
        }

        pub(super) fn clip(&self, regions: &[Region]) -> bool {
            // SAFETY: the HWND belongs to this UI thread. Each temporary GDI region is freed
            // here, except the final region that SetWindowRgn takes ownership of on success.
            unsafe {
                let merged = CreateRectRgn(0, 0, 0, 0);
                if merged.is_invalid() {
                    return false;
                }
                for &Region {
                    left,
                    top,
                    right,
                    bottom,
                    radius,
                } in regions
                {
                    let part = if radius > 0 {
                        CreateRoundRectRgn(left, top, right, bottom, radius * 2, radius * 2)
                    } else {
                        CreateRectRgn(left, top, right, bottom)
                    };
                    let combined = !part.is_invalid() && CombineRgn(Some(merged), Some(merged), Some(part), RGN_OR).0 != 0;
                    let _ = DeleteObject(part.into());
                    if !combined {
                        let _ = DeleteObject(merged.into());
                        return false;
                    }
                }
                // The OpenGL canvas is only the controls. Acrylic is in a separate window
                // behind it, so its non-client surface cannot fill the unclipped canvas.
                let policy = DWMNCRP_DISABLED;
                let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_NCRENDERING_POLICY, (&raw const policy).cast(), size_of_val(&policy) as u32);
                if SetWindowRgn(self.hwnd, Some(merged), true) == 0 {
                    let _ = DeleteObject(merged.into());
                    return false;
                }
            }
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_on_the_work_area_including_negative_monitor_positions() {
        let area = Rect::from_min_max(pos2(-1920.0, 48.0), pos2(0.0, 1080.0));
        let g = layout(area, 2.0).unwrap();
        assert_eq!(g.idle.center().x, -480.0);
        assert_eq!(g.idle.top(), 36.0);
        assert_eq!(g.hover.min.y, g.idle.min.y);
        assert!(!g.has_notch);
        assert!(layout(area, 3.0).is_none());
    }
}
