//! Full screen on Windows, in one step. winit takes the title bar off first and
//! resizes the window afterwards; in between Windows paints the frame unthemed (the
//! old Windows 7 look) and the new area black until the app draws a frame at the new
//! size. Here the style and size change together with painting held off.
//!
//! The window is also made one pixel taller than the monitor: graphics drivers treat
//! an OpenGL window that exactly covers it as exclusive full screen, and blank the
//! whole screen for a frame each time they switch in or out of that mode.

/// The main window, from `main`.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn set_hwnd(hwnd: *mut std::ffi::c_void) {
    #[cfg(windows)]
    imp::init(hwnd as usize);
}

/// Enter or leave full screen. False when this platform (or a missing window handle)
/// leaves it to winit.
pub fn set(on: bool) -> bool {
    #[cfg(windows)]
    return imp::set(on);
    #[cfg(not(windows))]
    {
        let _ = on;
        false
    }
}

/// Whether the window is in this module's full screen mode right now.
#[cfg(windows)]
pub fn active() -> bool {
    imp::active()
}

/// The work area (the monitor less the taskbar) of the monitor the window is on, in
/// physical pixels. None where the app can't ask (not Windows, no window handle yet).
pub fn work_area() -> Option<egui::Rect> {
    #[cfg(windows)]
    return imp::work_area();
    #[cfg(not(windows))]
    None
}

#[cfg(not(windows))]
type MonitorsFn = Box<dyn Fn() -> Vec<(egui::Rect, f32)> + Send + Sync>;

/// Register the non-Windows monitor-list hook, from `main`.
#[cfg(not(windows))]
pub fn set_monitors(list: impl Fn() -> Vec<(egui::Rect, f32)> + Send + Sync + 'static) {
    let _ = MONITORS.set(Box::new(list));
}

#[cfg(not(windows))]
static MONITORS: std::sync::OnceLock<MonitorsFn> = std::sync::OnceLock::new();

#[cfg(any(not(windows), test))]
fn pick_monitor(monitors: &[(egui::Rect, f32)], rect: egui::Rect, scale: f32, in_points: bool) -> Option<egui::Rect> {
    if monitors.is_empty() {
        return None;
    }
    let to_cmp = |r: egui::Rect, s: f32| {
        if in_points {
            let s = s.max(0.01);
            egui::Rect::from_min_max(r.min / s, r.max / s)
        } else {
            r
        }
    };
    let q = to_cmp(rect, scale);
    let center = q.center();
    if let Some(&(m, _)) = monitors.iter().find(|&&(m, s)| to_cmp(m, s).contains(center)) {
        return Some(m);
    }
    monitors
        .iter()
        .copied()
        .max_by(|&(a, sa), &(b, sb)| {
            let ca = to_cmp(a, sa);
            let cb = to_cmp(b, sb);
            let oa = ca.intersect(q);
            let ob = cb.intersect(q);
            let area = |r: egui::Rect| if r.is_positive() { r.width() * r.height() } else { 0.0 };
            area(oa)
                .total_cmp(&area(ob))
                .then_with(|| cb.center().distance_sq(center).total_cmp(&ca.center().distance_sq(center)))
        })
        .map(|(m, _)| m)
}

/// Bounds (work area on Windows, monitor rect on macOS/X11) of the monitor containing
/// `rect` (in physical pixels at `scale`), in physical pixels. None on Wayland or when
/// no monitor info is available.
pub fn work_area_for(rect: egui::Rect, scale: f32) -> Option<egui::Rect> {
    #[cfg(windows)]
    {
        let _ = scale;
        return imp::work_area_for(rect);
    }
    #[cfg(not(windows))]
    {
        if crate::wayland_window() {
            return None;
        }
        let monitors = MONITORS.get()?();
        // On macOS, winit multiplies each monitor's logical position by its own scale,
        // so a Retina and a non-Retina monitor overlap in physical pixels: compare in points.
        pick_monitor(&monitors, rect, scale, cfg!(target_os = "macos"))
    }
}

/// The work area of the monitor most of `rect` (physical pixels) is on. None where it's on
/// none, or the app can't ask.
pub fn work_area_at(rect: egui::Rect) -> Option<egui::Rect> {
    #[cfg(windows)]
    return imp::work_area_at(rect);
    #[cfg(not(windows))]
    {
        let _ = rect;
        None
    }
}

/// Put the window, not shown yet, at `place` (physical pixels) on another monitor, the one
/// with the work `area`. It's `points` big at that monitor's scale, or as big as fits.
pub fn move_to_monitor(area: egui::Rect, place: egui::Rect, points: egui::Vec2, maximized: bool) {
    #[cfg(windows)]
    imp::move_to_monitor(area, place, points, maximized);
    #[cfg(not(windows))]
    let _ = (area, place, points, maximized);
}

/// A window of `size` near `at`, all inside `area`: made smaller if it's too big.
#[cfg(any(windows, test))]
fn kept_in(area: egui::Rect, at: egui::Pos2, size: egui::Vec2) -> egui::Rect {
    let size = size.min(area.size());
    egui::Rect::from_min_size(at.min(area.max - size).max(area.min), size)
}
/// The refresh rate (Hz) of the monitor the window is on. None where the app can't ask.
pub fn refresh_rate() -> Option<f64> {
    #[cfg(windows)]
    return imp::refresh_rate();
    #[cfg(not(windows))]
    None
}

#[cfg(target_os = "linux")]
type LinuxShapeFn = Box<dyn Fn(Option<(i32, i32, i32, i32)>) -> bool + Send + Sync>;

/// Register the Linux input-region hook, from `main`.
#[cfg(target_os = "linux")]
pub fn set_linux_shape(apply: impl Fn(Option<(i32, i32, i32, i32)>) -> bool + Send + Sync + 'static) {
    let _ = LINUX_SHAPE.set(Box::new(apply));
}

#[cfg(target_os = "linux")]
static LINUX_SHAPE: std::sync::OnceLock<LinuxShapeFn> = std::sync::OnceLock::new();

/// Clip the window to a rounded rectangle (left, top, right and bottom edges and corner
/// diameter, in pixels from the window's corner), or back to all of it. Outside the
/// shape Windows neither draws its frame nor gives the window the mouse; on Wayland the
/// input region is clipped so clicks outside pass through while keeping smooth alpha
/// corners. False when it couldn't be applied yet (no window handle).
pub fn set_window_shape(shape: Option<(i32, i32, i32, i32, i32)>) -> bool {
    #[cfg(windows)]
    return imp::set_window_shape(shape);
    #[cfg(target_os = "linux")]
    {
        let Some(apply) = LINUX_SHAPE.get() else { return false };
        apply(shape.map(|(l, t, r, b, _)| (l, t, r, b)))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = shape;
        true
    }
}

/// Hide the window from the screen without hiding it from Windows (no taskbar blink, no
/// lost focus), or show it again. Nothing where windows can't be cloaked.
pub fn set_cloaked(on: bool) {
    #[cfg(windows)]
    imp::set_cloaked(on);
    #[cfg(not(windows))]
    let _ = on;
}

/// Whether the window still has the shape it was given. True where windows have none.
pub fn window_shaped() -> bool {
    #[cfg(windows)]
    return imp::window_shaped();
    #[cfg(not(windows))]
    true
}

/// How the window starts the system's move (winit's, which also lets go of the button
/// afterwards), from `main`.
pub fn set_drag(start: impl Fn() -> bool + Send + Sync + 'static) {
    #[cfg(windows)]
    imp::set_drag(Box::new(start));
    #[cfg(not(windows))]
    let _ = start;
}

/// Hand the window to the system to move, pressed at `from` (pixels from the window's
/// drawing area's corner). The move is only recognized once the pointer has gone some way,
/// a long way on a quick flick, and the system's move keeps whatever gap there is then: the
/// window first catches up. False where the app can't (it's then up to eframe).
pub fn start_drag(from: (i32, i32)) -> bool {
    #[cfg(windows)]
    return imp::start_drag(from);
    #[cfg(not(windows))]
    {
        let _ = from;
        false
    }
}

/// Whether some of `rect` (physical pixels) is on a connected monitor. True where the
/// app can't ask.
pub fn on_a_monitor(rect: egui::Rect) -> bool {
    #[cfg(windows)]
    return imp::on_a_monitor(rect);
    #[cfg(not(windows))]
    {
        let _ = rect;
        true
    }
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};

    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MONITORINFOEXW, MonitorFromRect,
        MonitorFromWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow,
    };
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, GetWindowPlacement, IsWindowVisible, IsZoomed, SW_HIDE, SW_MAXIMIZE, SW_RESTORE, ShowWindow, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        SendMessageW, SetWindowLongW, SetWindowPlacement, SetWindowPos, WINDOWPLACEMENT, WM_SETREDRAW, WS_CAPTION, WS_EX_CLIENTEDGE,
        WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE, WS_EX_WINDOWEDGE, WS_MAXIMIZE, WS_THICKFRAME,
    };

    static WINDOW: OnceLock<usize> = OnceLock::new();

    /// The window's style and placement from before full screen.
    struct Saved {
        style: i32,
        ex_style: i32,
        placement: WINDOWPLACEMENT,
    }

    // SAFETY: plain data; only touched on the UI thread, under the mutex.
    unsafe impl Send for Saved {}

    static SAVED: Mutex<Option<Saved>> = Mutex::new(None);
    /// Read from the window subclass on the UI thread, including re-entrantly during `set`,
    /// where locking `SAVED` would deadlock.
    static ACTIVE: AtomicBool = AtomicBool::new(false);

    pub fn active() -> bool {
        ACTIVE.load(Ordering::Acquire)
    }

    /// The window keeps winit's class without a background brush. With one, Windows
    /// erased the whole window to it at every repaint, over the OpenGL frame the app had
    /// just shown and until the next: it flashed while resized (#100). Vulkan's frames
    /// don't go through that window surface, so they never did.
    pub fn init(hwnd: usize) {
        let _ = WINDOW.set(hwnd);
    }

    pub fn work_area() -> Option<egui::Rect> {
        let &h = WINDOW.get()?;
        // SAFETY: the app's own window.
        area_of(unsafe { MonitorFromWindow(HWND(h as *mut _), MONITOR_DEFAULTTONEAREST) })
    }

    pub fn work_area_at(rect: egui::Rect) -> Option<egui::Rect> {
        area_of(monitor_at(rect))
    }

    pub fn move_to_monitor(area: egui::Rect, place: egui::Rect, points: egui::Vec2, maximized: bool) {
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        let Some(&h) = WINDOW.get() else { return };
        let hwnd = HWND(h as *mut _);
        let put = |size: egui::Vec2| {
            let r = super::kept_in(area, place.min, size);
            // SAFETY: the app's own window, on its own thread.
            if let Err(e) = unsafe { SetWindowPos(hwnd, None, r.min.x as i32, r.min.y as i32, r.width() as i32, r.height() as i32, SWP_NOZORDER | SWP_NOACTIVATE) } {
                log::warn!("couldn't move the window to its monitor: {e}");
            }
        };
        // Restoring and maximizing also show it: unseen, and hidden again after.
        set_cloaked(true);
        // SAFETY: the app's own window, on its own thread.
        unsafe {
            let hidden = !IsWindowVisible(hwnd).as_bool();
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            // All of it on that monitor: it's still as big as on the other one, and Windows
            // gives it the scale of the monitor most of it is on.
            put(place.size());
            // That monitor's scale now, which the window was resized for.
            put(points * GetDpiForWindow(hwnd) as f32 / 96.0);
            if maximized {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
            if hidden {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        set_cloaked(false);
    }

    fn area_of(monitor: HMONITOR) -> Option<egui::Rect> {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: `info` is ours and sized; a monitor that's gone (or none) is refused.
        unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool().then(|| {
            let r = info.rcWork;
            egui::Rect::from_min_max(egui::pos2(r.left as f32, r.top as f32), egui::pos2(r.right as f32, r.bottom as f32))
        })
    }

    pub fn work_area_for(rect: egui::Rect) -> Option<egui::Rect> {
        let q = RECT { left: rect.left() as i32, top: rect.top() as i32, right: rect.right() as i32, bottom: rect.bottom() as i32 };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: plain query; `q` and `info` are ours and sized.
        unsafe { GetMonitorInfoW(MonitorFromRect(&q, MONITOR_DEFAULTTONEAREST), &mut info) }.as_bool().then(|| {
            let r = info.rcWork;
            egui::Rect::from_min_max(egui::pos2(r.left as f32, r.top as f32), egui::pos2(r.right as f32, r.bottom as f32))
        })
    }

    pub fn set_window_shape(shape: Option<(i32, i32, i32, i32, i32)>) -> bool {
        use windows::Win32::Graphics::Dwm::{
            DWM_WINDOW_CORNER_PREFERENCE, DWMNCRENDERINGPOLICY, DWMNCRP_DISABLED, DWMNCRP_USEWINDOWSTYLE, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_NCRENDERING_POLICY,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND, DwmSetWindowAttribute,
        };
        use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
        let Some(&h) = WINDOW.get() else { return false };
        let hwnd = HWND(h as *mut _);
        let (policy, border, corners): (DWMNCRENDERINGPOLICY, u32, DWM_WINDOW_CORNER_PREFERENCE) = match shape {
            Some(_) => (DWMNCRP_DISABLED, DWMWA_COLOR_NONE, DWMWCP_DONOTROUND),
            None => (DWMNCRP_USEWINDOWSTYLE, DWMWA_COLOR_DEFAULT, DWMWCP_DEFAULT),
        };
        // SAFETY: the app's own window; once set, the system owns the region. The border color
        // and corners are Windows 11's: older Windows says no, which is fine.
        unsafe {
            let region = shape.map(|(left, top, right, bottom, d)| CreateRoundRectRgn(left, top, right + 1, bottom + 1, d, d));
            SetWindowRgn(hwnd, region, true);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_NCRENDERING_POLICY, &policy as *const _ as *const _, size_of_val(&policy) as u32);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as *const _, size_of_val(&border) as u32);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as *const _, size_of_val(&corners) as u32);
        }
        true
    }

    pub fn set_cloaked(on: bool) {
        use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
        let Some(&h) = WINDOW.get() else { return };
        let v = i32::from(on);
        // SAFETY: the app's own window; `v` is ours.
        unsafe {
            let _ = DwmSetWindowAttribute(HWND(h as *mut _), DWMWA_CLOAK, &v as *const _ as *const _, size_of_val(&v) as u32);
        }
    }

    pub fn window_shaped() -> bool {
        use windows::Win32::Graphics::Gdi::GetWindowRgnBox;
        let Some(&h) = WINDOW.get() else { return true };
        let mut r = RECT::default();
        // SAFETY: the app's own window; `r` is ours. Zero is an error: no region.
        unsafe { GetWindowRgnBox(HWND(h as *mut _), &mut r) }.0 != 0
    }

    static DRAG: OnceLock<Box<dyn Fn() -> bool + Send + Sync>> = OnceLock::new();

    pub fn set_drag(start: Box<dyn Fn() -> bool + Send + Sync>) {
        let _ = DRAG.set(start);
    }

    pub fn start_drag((x, y): (i32, i32)) -> bool {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
        let (Some(&h), Some(start)) = (WINDOW.get(), DRAG.get()) else { return false };
        let hwnd = HWND(h as *mut _);
        let (mut pressed, mut cursor, mut r) = (POINT { x, y }, POINT::default(), RECT::default());
        // SAFETY: the app's own window, on its UI thread; every struct passed is ours.
        unsafe {
            if !ClientToScreen(hwnd, &mut pressed).as_bool() || GetCursorPos(&mut cursor).is_err() || GetWindowRect(hwnd, &mut r).is_err() {
                return false;
            }
            // winit only posts the system's move, so this still comes first. Maximized, the
            // system puts the window back to its size under the pointer itself.
            if !start() {
                return false;
            }
            if !IsZoomed(hwnd).as_bool() {
                let _ = SetWindowPos(hwnd, None, r.left + cursor.x - pressed.x, r.top + cursor.y - pressed.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        true
    }

    pub fn refresh_rate() -> Option<f64> {
        let &h = WINDOW.get()?;
        let mut info = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        // SAFETY: the app's own window; `info` and `mode` are ours and sized, and
        // `szDevice` is a NUL-terminated name.
        unsafe {
            GetMonitorInfoW(MonitorFromWindow(HWND(h as *mut _), MONITOR_DEFAULTTONEAREST), (&raw mut info).cast()).ok().ok()?;
            EnumDisplaySettingsW(PCWSTR(info.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).ok().ok()?;
        }
        // 0 and 1 mean the hardware's default rate, which says nothing.
        (mode.dmDisplayFrequency > 1).then_some(mode.dmDisplayFrequency as f64)
    }

    pub fn on_a_monitor(rect: egui::Rect) -> bool {
        !monitor_at(rect).is_invalid()
    }

    fn monitor_at(rect: egui::Rect) -> HMONITOR {
        let r = RECT { left: rect.left() as i32, top: rect.top() as i32, right: rect.right() as i32, bottom: rect.bottom() as i32 };
        // SAFETY: plain query.
        unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }
    }

    pub fn set(on: bool) -> bool {
        let Some(&h) = WINDOW.get() else { return false };
        let hwnd = HWND(h as *mut _);
        let mut saved = SAVED.lock().unwrap();
        if on == saved.is_some() {
            return true;
        }
        // SAFETY: the app's own window, on its UI thread; every struct passed is ours.
        unsafe {
            SendMessageW(hwnd, WM_SETREDRAW, Some(WPARAM(0)), None);
            if on {
                let style = GetWindowLongW(hwnd, GWL_STYLE);
                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(hwnd, &mut placement);
                let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
                let r = info.rcMonitor;
                // winit keeps a maximized window without the system frame (the app's own
                // title bar) to the work area, which would leave the taskbar's strip out:
                // restore it first. The saved placement maximizes it again on the way out.
                if IsZoomed(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                ACTIVE.store(true, Ordering::Release);
                SetWindowLongW(hwnd, GWL_STYLE, style & !((WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE).0 as i32));
                let edges = WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE;
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style & !(edges.0 as i32));
                // No copying the old picture to its old spot: the app draws a frame at
                // the new size.
                let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOCOPYBITS;
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top + 1, flags);
                *saved = Some(Saved { style, ex_style, placement });
            } else if let Some(s) = saved.take() {
                ACTIVE.store(false, Ordering::Release);
                SetWindowLongW(hwnd, GWL_STYLE, s.style);
                SetWindowLongW(hwnd, GWL_EXSTYLE, s.ex_style);
                let _ = SetWindowPlacement(hwnd, &s.placement);
                let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            }
            SendMessageW(hwnd, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
            let _ = RedrawWindow(Some(hwnd), None, None, RDW_ERASE | RDW_FRAME | RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{kept_in, pick_monitor};
    use egui::{Rect, pos2, vec2};

    #[test]
    fn pick_monitor_compares_in_points_for_mixed_dpi_macos() {
        // Retina primary (logical 0..1440 x 0..900 -> physical 0..2880 x 0..1800 at 2x)
        // beside a non-Retina secondary (logical & physical 1440..3360 x 0..1080 at 1x).
        let retina = Rect::from_min_max(pos2(0.0, 0.0), pos2(2880.0, 1800.0));
        let non_retina = Rect::from_min_max(pos2(1440.0, 0.0), pos2(3360.0, 1080.0));
        let monitors = [(retina, 2.0), (non_retina, 1.0)];

        // Window on non-Retina at x=1600 (1x): overlaps Retina's physical rect (0..2880)
        // but in logical points (1600) lies strictly on the non-Retina screen.
        let on_non_retina = Rect::from_min_size(pos2(1600.0, 200.0), vec2(400.0, 112.0));
        assert_eq!(pick_monitor(&monitors, on_non_retina, 1.0, true), Some(non_retina));

        // Window on Retina at physical x=2000 (2x -> logical 1000): lies on Retina.
        let on_retina = Rect::from_min_size(pos2(2000.0, 1400.0), vec2(800.0, 224.0));
        assert_eq!(pick_monitor(&monitors, on_retina, 2.0, true), Some(retina));
    }

    #[test]
    fn a_window_moved_to_its_monitor_is_all_on_it() {
        // A main monitor at 100% with a TV at 300% right beside it (#1580).
        let main = Rect::from_min_max(pos2(0.0, 0.0), pos2(3440.0, 1392.0));
        let left = Rect::from_min_max(pos2(-1080.0, -272.0), pos2(0.0, 1600.0));
        let kept = |area: Rect, x: f32, y: f32, w: f32, h: f32| {
            let r = kept_in(area, pos2(x, y), vec2(w, h));
            assert!(area.contains_rect(r), "{r:?}");
            (r.min.x, r.min.y, r.width(), r.height())
        };
        assert_eq!(kept(main, 1560.0, 306.0, 1200.0, 780.0), (1560.0, 306.0, 1200.0, 780.0));
        // By the edge the TV is on, and hanging over it.
        assert_eq!(kept(main, 2240.0, 306.0, 1200.0, 780.0), (2240.0, 306.0, 1200.0, 780.0));
        assert_eq!(kept(main, 2600.0, 900.0, 1200.0, 780.0), (2240.0, 612.0, 1200.0, 780.0));
        assert_eq!(kept(left, -1000.0, 100.0, 1000.0, 780.0), (-1000.0, 100.0, 1000.0, 780.0));
        // The issue's, taller than the work area, and one too big both ways.
        assert_eq!(kept(main, -19.0, 36.0, 2280.0, 1440.0), (0.0, 0.0, 2280.0, 1392.0));
        assert_eq!(kept(left, -1000.0, 100.0, 2280.0, 2340.0), (-1080.0, -272.0, 1080.0, 1872.0));
    }
}
