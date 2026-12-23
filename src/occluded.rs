//! Whether the full window is out of sight behind other windows, or on another virtual
//! desktop, so nothing needs drawing. Unfocused but visible doesn't count: a window that
//! shows even a sliver keeps drawing.
//!
//! macOS and X11 say so themselves (winit's `Occluded`). Windows never does, so there
//! the windows above this one are looked at about once a second, and winit is told
//! through a message of its own (vendor/winit, `ytm-rs::Occluded`). eframe then skips
//! drawing as it does for a minimized window, and the app treats the window as hidden.
//! Wayland says nothing either; there the window stays as it is.
// The geometry is only for Windows' own look (and its tests).
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
use std::time::{Duration, Instant};

/// A screen rectangle in pixels, right and bottom exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    fn intersect(&self, o: &Area) -> Area {
        Area {
            left: self.left.max(o.left),
            top: self.top.max(o.top),
            right: self.right.min(o.right),
            bottom: self.bottom.min(o.bottom),
        }
    }
}

/// Past this many windows above, or pieces of the window left showing, it's taken as seen:
/// drawing for nothing is the safe mistake.
const MAX_WINDOWS: usize = 1024;
const MAX_PARTS: usize = 2048;
/// The most windows looked at going up the z-order, hidden ones and the app's own
/// included: past it, the window is taken as seen.
#[cfg(windows)]
const MAX_STEPS: usize = 512;

/// What of `parts` is left showing with `cover` over them: each part that `cover` reaches
/// splits into the bands above, below, left and right of it.
fn subtract(parts: Vec<Area>, cover: &Area) -> Vec<Area> {
    let mut left = Vec::with_capacity(parts.len());
    for p in parts {
        let i = p.intersect(cover);
        if i.is_empty() {
            left.push(p);
            continue;
        }
        let bands = [
            Area { bottom: i.top, ..p },
            Area { top: i.bottom, ..p },
            Area { top: i.top, right: i.left, bottom: i.bottom, ..p },
            Area { left: i.right, top: i.top, bottom: i.bottom, ..p },
        ];
        left.extend(bands.into_iter().filter(|b| !b.is_empty()));
    }
    left
}

/// Whether `covers` (the windows above, top first) hide all of `window` that's on one of
/// the `screens`. A window with nothing on any screen, or no size, counts as seen: it's
/// somewhere this can't tell about (and moving it back must find it drawing).
pub fn covered(window: Area, screens: &[Area], covers: impl IntoIterator<Item = Area>) -> bool {
    if window.is_empty() {
        return false;
    }
    let mut parts: Vec<Area> = screens.iter().map(|s| window.intersect(s)).filter(|a| !a.is_empty()).collect();
    if parts.is_empty() {
        return false;
    }
    for (n, cover) in covers.into_iter().enumerate() {
        if n >= MAX_WINDOWS {
            return false;
        }
        if cover.is_empty() {
            continue;
        }
        parts = subtract(parts, &cover);
        if parts.is_empty() {
            return true;
        }
        if parts.len() > MAX_PARTS {
            return false;
        }
    }
    false
}

/// How often a shown window is looked at again, and how soon uncovering is noticed.
#[cfg(windows)]
const EVERY: Duration = Duration::from_secs(1);
/// How soon telling winit is tried again when posting the message failed.
#[cfg(windows)]
const RETRY: Duration = Duration::from_millis(100);

/// Looks at the window now and then and tells winit when that changes. Windows only;
/// elsewhere it does nothing.
pub struct Watch {
    #[cfg(windows)]
    next: Option<Instant>,
    /// What winit was last told.
    #[cfg(windows)]
    reported: bool,
    /// Never for screenshots and scripted runs (`YTM_SCREENSHOT`, `YTM_SCRIPT`): they draw a
    /// window that may well be behind others. `YTM_BACKGROUND`'s off-screen window needs
    /// nothing of its own: what's on no screen is never taken as covered.
    #[cfg(windows)]
    off: bool,
}

impl Watch {
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            next: None,
            #[cfg(windows)]
            reported: false,
            #[cfg(windows)]
            off: ["YTM_SCREENSHOT", "YTM_SCRIPT"].iter().any(|v| std::env::var_os(v).is_some()),
        }
    }

    /// Look again at the next frame: the window was brought back or to the front.
    pub fn recheck(&mut self) {
        #[cfg(windows)]
        {
            self.next = None;
        }
    }

    /// Every frame. `shown`: the full window is up (not in the tray, minimized or the mini
    /// player), the only time it can be covered. While covered, wakes about once a second
    /// to look again; while seen, looks only on frames drawn anyway.
    #[cfg_attr(not(windows), allow(unused_variables))]
    pub fn poll(&mut self, ctx: &egui::Context, frame: &eframe::Frame, shown: bool) {
        #[cfg(windows)]
        {
            if self.off {
                return;
            }
            let Some(hwnd) = win::hwnd(frame) else { return };
            let now = Instant::now();
            if !shown {
                self.next = None;
                // Not told, winit would go on taking the window as covered: try again soon.
                if self.reported && win::report(hwnd, false) {
                    self.reported = false;
                }
                if self.reported {
                    ctx.request_repaint_after(RETRY);
                }
                return;
            }
            let next = match self.next {
                Some(at) if now < at => at,
                _ => {
                    let covered = win::covered(hwnd);
                    // What winit was told stands until telling it the change worked.
                    if covered != self.reported && win::report(hwnd, covered) {
                        self.reported = covered;
                    }
                    let wait = if covered == self.reported { EVERY } else { RETRY };
                    *self.next.insert(now + wait)
                }
            };
            if self.reported || next - now < EVERY {
                ctx.request_repaint_after(next - now);
            }
        }
    }
}

#[cfg(windows)]
mod win {
    use super::Area;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWM_CLOAKED_SHELL, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetWindowRgnBox, HDC, HMONITOR};
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_HWNDPREV, GWL_EXSTYLE, GetLayeredWindowAttributes, GetWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, LWA_COLORKEY,
        PostMessageW, RegisterWindowMessageW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };
    use windows::core::{BOOL, w};

    pub fn hwnd(frame: &eframe::Frame) -> Option<HWND> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let handle = frame.window_handle().ok()?;
        let RawWindowHandle::Win32(win32) = handle.as_raw() else { return None };
        Some(HWND(win32.hwnd.get() as *mut std::ffi::c_void))
    }

    /// Tell winit (see vendor/winit's `OCCLUDED_MSG_ID`), which passes it on as `Occluded`.
    /// Whether the message went.
    pub fn report(hwnd: HWND, covered: bool) -> bool {
        // SAFETY: a registered message's id, posted to the app's own window.
        unsafe {
            let id = RegisterWindowMessageW(w!("ytm-rs::Occluded"));
            id != 0 && PostMessageW(Some(hwnd), id, WPARAM(usize::from(covered)), LPARAM(0)).is_ok()
        }
    }

    fn cloaked(hwnd: HWND) -> u32 {
        let mut cloaked = 0u32;
        // SAFETY: the attribute is a u32, the size passed.
        let read = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4) };
        if read.is_ok() { cloaked } else { 0 }
    }

    fn area(r: RECT) -> Area {
        Area { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }

    /// Where the window shows: its frame without the invisible resize borders, as DWM
    /// says. Its whole rectangle would take those borders for part of it.
    fn frame(hwnd: HWND) -> Option<Area> {
        let mut r = RECT::default();
        // SAFETY: the attribute is a RECT, the size passed.
        let dwm = unsafe {
            DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut _, size_of::<RECT>() as u32)
        };
        dwm.is_ok().then(|| area(r))
    }

    /// The app's own window: its frame, else its whole rectangle (more of it to find
    /// showing, the safe side).
    fn own_bounds(hwnd: HWND) -> Option<Area> {
        frame(hwnd).or_else(|| {
            let mut r = RECT::default();
            // SAFETY: a RECT to fill.
            unsafe { GetWindowRect(hwnd, &mut r) }.ok().map(|()| area(r))
        })
    }

    /// The monitors' rectangles; `None` if they couldn't all be listed.
    fn screens() -> Option<Vec<Area>> {
        unsafe extern "system" fn each(_: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> BOOL {
            // SAFETY: `data` is the Vec below, alive for the call; `rect` is the monitor's.
            unsafe {
                let screens = &mut *(data.0 as *mut Vec<Area>);
                if let Some(r) = rect.as_ref() {
                    screens.push(area(*r));
                }
            }
            BOOL(1)
        }
        let mut screens: Vec<Area> = Vec::new();
        // SAFETY: the callback only runs within the call, while `screens` lives.
        let listed = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut screens as *mut Vec<Area> as isize)) };
        listed.as_bool().then_some(screens)
    }

    /// Whether `hwnd`, a window above ours, hides what's under it: shown, not one of the
    /// app's own, not see-through or click-through, and a plain rectangle.
    fn hides(hwnd: HWND) -> bool {
        // SAFETY: plain reads of another window's state; a window gone meanwhile reads as
        // nothing (zero, an error).
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || cloaked(hwnd) != 0 {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() {
                return false;
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if ex & (WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0) != 0 {
                return false;
            }
            if ex & WS_EX_LAYERED.0 != 0 {
                let (mut alpha, mut flags) = (0u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
                // Fails for one drawn with UpdateLayeredWindow, whose pixels may be see-through.
                if GetLayeredWindowAttributes(hwnd, None, Some(&mut alpha), Some(&mut flags)).is_err() {
                    return false;
                }
                if flags.0 & LWA_COLORKEY.0 != 0 || (flags.0 & LWA_ALPHA.0 != 0 && alpha != 255) {
                    return false;
                }
            }
            // A shaped window (a region) covers less than its rectangle.
            let mut r = RECT::default();
            GetWindowRgnBox(hwnd, &mut r).0 == 0
        }
    }

    /// Whether `ours` is out of sight: on another virtual desktop, or under other windows
    /// on every screen it's on.
    pub fn covered(ours: HWND) -> bool {
        // SAFETY: reads of the app's own window.
        unsafe {
            if !IsWindowVisible(ours).as_bool() || IsIconic(ours).as_bool() {
                return false;
            }
        }
        // The shell cloaks windows of the other virtual desktops. The app cloaks its own
        // for a moment while switching to and from the mini player; that one isn't hidden.
        if cloaked(ours) & DWM_CLOAKED_SHELL != 0 {
            return true;
        }
        let Some(window) = own_bounds(ours) else { return false };
        // Some monitors missing, a window on them would be taken as covered there.
        let Some(screens) = screens() else { return false };
        let mut at = ours;
        let mut steps = 0;
        // Ending the walk early leaves part of the window uncovered: taken as seen.
        let above = std::iter::from_fn(|| {
            loop {
                steps += 1;
                if steps > super::MAX_STEPS {
                    return None;
                }
                // SAFETY: walking up the z-order; it ends with the top window (an error).
                at = unsafe { GetWindow(at, GW_HWNDPREV) }.ok()?;
                // One whose frame DWM won't give is skipped: its rectangle has invisible
                // borders that hide nothing.
                if hides(at)
                    && let Some(cover) = frame(at)
                {
                    return Some(cover);
                }
            }
        });
        super::covered(window, &screens, above)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    const SCREEN: Area = Area { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn nothing_above_leaves_it_seen() {
        assert!(!covered(a(100, 100, 900, 700), &[SCREEN], []));
    }

    #[test]
    fn a_window_over_all_of_it_covers_it() {
        assert!(covered(a(100, 100, 900, 700), &[SCREEN], [a(0, 0, 1920, 1040)]));
        // Edge to edge counts.
        assert!(covered(a(100, 100, 900, 700), &[SCREEN], [a(100, 100, 900, 700)]));
    }

    #[test]
    fn partly_covered_is_seen() {
        assert!(!covered(a(100, 100, 900, 700), &[SCREEN], [a(0, 0, 800, 1080)]));
        // One pixel showing is enough.
        assert!(!covered(a(100, 100, 900, 700), &[SCREEN], [a(100, 100, 900, 699)]));
    }

    #[test]
    fn two_windows_together_cover_it() {
        let window = a(100, 100, 900, 700);
        assert!(covered(window, &[SCREEN], [a(0, 0, 500, 1080), a(500, 0, 1920, 1080)]));
        // Overlapping each other, in either order.
        assert!(covered(window, &[SCREEN], [a(450, 0, 1920, 1080), a(0, 0, 600, 1080)]));
        // A gap between them shows it.
        assert!(!covered(window, &[SCREEN], [a(0, 0, 500, 1080), a(501, 0, 1920, 1080)]));
    }

    #[test]
    fn a_window_across_two_screens_needs_both_covered() {
        let left = SCREEN;
        let right = a(1920, 0, 3840, 1080);
        let window = a(1500, 200, 2500, 800);
        // Only the left screen's part covered (a full-screen game there).
        assert!(!covered(window, &[left, right], [left]));
        assert!(covered(window, &[left, right], [left, right]));
    }

    #[test]
    fn only_what_is_on_a_screen_counts() {
        // The screens don't touch: the window's middle is on neither and can't be seen.
        let left = SCREEN;
        let right = a(2000, 0, 3920, 1080);
        let window = a(1800, 100, 2200, 500);
        assert!(covered(window, &[left, right], [a(1700, 0, 1920, 1080), a(2000, 0, 2300, 1080)]));
        // A window on a monitor of its own isn't covered by one full-screen on another.
        assert!(!covered(a(2100, 100, 2900, 700), &[left, right], [left]));
    }

    #[test]
    fn off_every_screen_or_empty_counts_as_seen() {
        assert!(!covered(a(-5000, -5000, -4000, -4000), &[SCREEN], [a(-9000, -9000, 9000, 9000)]));
        assert!(!covered(a(100, 100, 100, 700), &[SCREEN], [SCREEN]));
        assert!(!covered(a(900, 700, 100, 100), &[SCREEN], [SCREEN]));
        assert!(!covered(a(100, 100, 900, 700), &[], [SCREEN]));
    }

    #[test]
    fn an_off_screen_window_is_never_covered() {
        // Where `YTM_BACKGROUND` opens it: left of every monitor, whatever is above it.
        let window = a(-4000, 0, -2080, 1057);
        let right = a(1920, 0, 3840, 1080);
        assert!(!covered(window, &[SCREEN, right], [a(-9000, -9000, 9000, 9000)]));
        assert!(!covered(window, &[SCREEN, right], [window, SCREEN, right]));
    }

    #[test]
    fn empty_or_inside_out_covers_are_skipped() {
        let window = a(100, 100, 900, 700);
        assert!(!covered(window, &[SCREEN], [a(0, 0, 0, 0), a(1920, 1080, 0, 0)]));
        assert!(covered(window, &[SCREEN], [a(1920, 1080, 0, 0), SCREEN]));
    }

    #[test]
    fn too_many_windows_count_as_seen() {
        // Slivers a pixel wide: they'd cover it all, but only past the limit.
        let window = a(0, 0, MAX_WINDOWS as i32 + 6, 1080);
        let slivers = (0..MAX_WINDOWS as i32 + 10).map(|i| a(i, 0, i + 1, 1080));
        assert!(!covered(window, &[SCREEN], slivers));
    }

    #[test]
    fn subtracting_keeps_the_area_outside() {
        let p = a(0, 0, 10, 10);
        let left = subtract(vec![p], &a(3, 3, 6, 6));
        assert_eq!(left.iter().map(|b| (b.right - b.left) * (b.bottom - b.top)).sum::<i32>(), 100 - 9);
        for (i, x) in left.iter().enumerate() {
            assert!(x.intersect(&a(3, 3, 6, 6)).is_empty());
            for y in &left[i + 1..] {
                assert!(x.intersect(y).is_empty(), "{x:?} overlaps {y:?}");
            }
        }
        assert_eq!(subtract(vec![p], &a(20, 20, 30, 30)), vec![p]);
    }
}
