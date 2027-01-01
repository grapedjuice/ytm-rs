//! The mini player: the same window, shrunk to a strip with the song, the transport and a
//! seek line, kept above other windows unless unpinned. Ctrl+M or the player bar's
//! button switches; the strip's expand button (or a double-click on it) switches back.
//!
//! Each mode keeps its own place: the full window goes back to exactly where it was
//! (maximized again if it was), and the strip reopens where it was last moved. Places
//! are kept in physical pixels with the monitor's scale, so they survive moving between
//! monitors with different scaling. Launching always opens the full window: closed in
//! the mini player, the app saves the full window's place for next time.
//!
//! The strip has its own close button on macOS and wherever the app draws the title bar.
//! With a system frame, the strip uses the system's close button.
//! Keeping on top is up to the window manager (Wayland has no way to ask).
//!
//! The card's top row has a lyrics button: its body then shows only the line being sung,
//! with the same word-by-word look as Now playing. The cover is the card's play/pause.

mod swipe;

#[cfg(target_os = "macos")]
pub(super) mod notch;

use std::time::Duration;

use egui::{Color32, Pos2, Rect, Sense, Ui, Vec2, ViewportCommand, WindowLevel, pos2, vec2};
use serde::{Deserialize, Serialize};

use super::widgets::{self, icon_at, named, paint_cover, text_at};
use super::{Action, App, fmt_time, titlebar};
use crate::theme::{self, icon};

// Decisions that are easy to change.

/// The strip when first opened. It's as tall as its contents; the width goes from
/// `MIN_W` to `MAX_W` by its sides.
pub const SIZE: Vec2 = vec2(400.0, 112.0);
const MIN_W: f32 = 330.0;
const MAX_W: f32 = 720.0;
/// Rows of the strip's Up next list in sight; the rest scrolls.
const UP_NEXT_ROWS: usize = 5;
const UP_NEXT_ROW: f32 = 40.0;
/// The list's height, with its 6 px margin above and below.
const UP_NEXT_H: f32 = UP_NEXT_ROWS as f32 * UP_NEXT_ROW + 12.0;
/// Kept above other windows until unpinned.
const PINNED_BY_DEFAULT: bool = true;
/// What the strip's × does.
const CLOSE: CloseButton = CloseButton::LikeFullWindow;
/// From the work area's corner, the first time.
const MARGIN: f32 = 16.0;
const RATING_ICON_SIZE: f32 = 17.0;
/// Unison's credit shows at least this long before a song's end (or its crossfade), even
/// when the last line is timed to the very end.
const CREDIT_SECS: f64 = 6.0;
/// The open pill's button that grows it into a card with more of the song: on Windows
/// (via `SetWindowRgn`) and Wayland (via dynamic pill/card sizing + `wl_surface.set_input_region`).
/// X11 is left out until work-area / compositorless behavior is handled.
pub(super) fn card_available() -> bool {
    cfg!(windows) || crate::wayland_window()
}

const CARD: bool = cfg!(windows);
const PILL_REST: f32 = 216.0;
#[cfg(test)]
const PILL_OPEN: f32 = 368.0 + if CARD { 26.0 } else { 0.0 };
const PILL_HEIGHT: f32 = 56.0;
/// Fixed width for the expanded card so widening the hover pill doesn't bloat it,
/// wide enough for song title and artist in the bottom capsule.
const CARD_SIZE: Vec2 = vec2(356.0, 252.0);
const CARD_RADIUS: f32 = 22.0;
/// The card header's height: where its lyrics begin while the top bar shows, and how far
/// the bar slides to leave the card.
const HEADER_H: f32 = 46.0;
/// How much taller than the pill its card is.
const CARD_TRAVEL: f32 = CARD_SIZE.y - PILL_HEIGHT;
/// The room above and below the pill in its window, for the card to open into either way.
/// The window never moves or changes size for the card: Windows moves a window at once but
/// can show what's drawn in it a few frames late, and the pill jumped or flashed meanwhile.
const PILL_PAD: f32 = if CARD { CARD_TRAVEL } else { 0.0 };
/// The pill's window: always big enough for the open pill and its card, which are only
/// painted (and the window clipped) as far as they have grown, so neither hovering nor the
/// card ever has to resize a window.
#[cfg(test)]
const PILL_WINDOW: Vec2 = vec2(PILL_OPEN + 2.0, PILL_HEIGHT + 2.0 + 2.0 * PILL_PAD);

fn pill_open() -> f32 {
    368.0 + if card_available() { 26.0 } else { 0.0 }
}
/// Picture in picture: the mini player for a video, when first opened, and as small and
/// as big as it goes. In between it takes the video's shape (#104).
const VIDEO_SIZE: Vec2 = vec2(480.0, 270.0);
const VIDEO_MIN: Vec2 = vec2(240.0, 135.0);
const VIDEO_MAX: Vec2 = vec2(1280.0, 720.0);

/// How long the window keeps one size before it's put in the video's shape: a resize
/// the app can't follow (Wayland's, done by the desktop) is over by then. Windows keeps
/// the shape as it's dragged instead, as mpv does.
const SNAP_AFTER: f64 = 0.3;

/// The size in the video's shape (`ratio`, width over height) and within `min` and `max`,
/// keeping the width, or with `by_height` the height.
fn in_shape(ratio: f32, size: Vec2, by_height: bool, min: Vec2, max: Vec2) -> Vec2 {
    let lo = min.x.max(min.y * ratio);
    let hi = max.x.min(max.y * ratio).max(lo);
    let w = if by_height { size.y * ratio } else { size.x }.clamp(lo, hi);
    vec2(w, w / ratio)
}

/// Whether a resize from `from` to `to` was mostly of the height, so that's the side to keep.
fn height_led(from: Vec2, to: Vec2) -> bool {
    (to.y - from.y).abs() / from.y.max(1.0) > (to.x - from.x).abs() / from.x.max(1.0)
}

/// The window is being dragged or resized (Windows' own loop for it): not the moment
/// to change its size. Only Windows says.
static MOVING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn moving() -> bool {
    MOVING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Picture in picture's shape for Windows, which keeps it while the edges are dragged:
/// the video's width over height, and the size limits, in physical pixels.
#[cfg(windows)]
static SHAPE: std::sync::Mutex<Option<(f32, Vec2, Vec2)>> = std::sync::Mutex::new(None);

/// The mini player is up and kept on top. Windows' Show desktop minimizes even windows
/// kept on top, so the window takes itself back then; only the user's own minimize counts.
static ON_TOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keep the window above others or not, and say so to the window's own handling.
fn set_level(ctx: &egui::Context, on_top: bool) {
    ON_TOP.store(on_top, std::sync::atomic::Ordering::Relaxed);
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }));
}

#[cfg(windows)]
const TOOL_WINDOW: i32 = windows::Win32::UI::WindowsAndMessaging::WS_EX_TOOLWINDOW.0 as i32;
#[cfg(windows)]
const APP_WINDOW: i32 = windows::Win32::UI::WindowsAndMessaging::WS_EX_APPWINDOW.0 as i32;

/// The extended style to set for the mini player to be on every desktop (`on`) or back on
/// its own, given the window's `current` one; `None` when it already is. `saved` keeps the
/// window's own taskbar bits meanwhile.
#[cfg(windows)]
fn spaces_ex_style(on: bool, current: i32, saved: &mut Option<i32>) -> Option<i32> {
    let tool = current & TOOL_WINDOW != 0;
    if on {
        saved.get_or_insert(current & (APP_WINDOW | TOOL_WINDOW));
        (!tool).then_some((current & !APP_WINDOW) | TOOL_WINDOW)
    } else {
        let own = saved.take()?;
        // A style winit set again since is the window's own already.
        tool.then_some((current & !(APP_WINDOW | TOOL_WINDOW)) | own)
    }
}

/// Keeps picture in picture in the video's shape while it's resized (Windows; elsewhere it
/// takes the shape once the resize is over), and a kept-on-top mini player on top.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn set_hwnd(hwnd: *mut std::ffi::c_void) {
    #[cfg(windows)]
    shape::init(hwnd);
}

#[cfg(windows)]
mod shape {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetClientRect, GetWindowLongW, GetWindowRect, HWND_TOPMOST, IsIconic, PostMessageW, RegisterWindowMessageW, SC_MINIMIZE, SIZE_MINIMIZED, SW_SHOWNOACTIVATE,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_SIZE, WM_SIZING, WM_SYSCOMMAND, WM_WINDOWPOSCHANGED, WMSZ_BOTTOMLEFT,
        WMSZ_BOTTOM, WMSZ_LEFT, WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT, WS_EX_TOPMOST,
    };
    use windows::core::w;

    /// The user minimized the window (its taskbar button, Win+Down, the window menu), which
    /// Windows asks for first. Show desktop doesn't.
    static ASKED: AtomicBool = AtomicBool::new(false);

    /// Posted to bring the window back (after Show desktop, or onto the top again) once
    /// Windows is done with what it's doing to it.
    fn restore_msg() -> u32 {
        static MSG: OnceLock<u32> = OnceLock::new();
        // SAFETY: a constant, NUL-terminated name.
        *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w!("ytm-rs mini player restore")) })
    }

    pub fn init(hwnd: *mut std::ffi::c_void) {
        restore_msg();
        // SAFETY: the app's own window, on the thread that made it; the subclass lives as
        // long as the window.
        if !unsafe { SetWindowSubclass(HWND(hwnd), Some(proc), 3, 0) }.as_bool() {
            log::warn!("picture in picture: couldn't subclass the window");
        }
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
        let on_top = super::ON_TOP.load(Ordering::Relaxed);
        match msg {
            WM_ENTERSIZEMOVE => super::MOVING.store(true, Ordering::Relaxed),
            WM_EXITSIZEMOVE => super::MOVING.store(false, Ordering::Relaxed),
            WM_SYSCOMMAND if wparam.0 as u32 & 0xFFF0 == SC_MINIMIZE => ASKED.store(true, Ordering::Relaxed),
            // Minimized without being asked: Show desktop (or minimize all). Back, without
            // taking the keyboard from what the user went to.
            WM_SIZE if wparam.0 as u32 == SIZE_MINIMIZED => {
                if !ASKED.swap(false, Ordering::Relaxed) && on_top {
                    log::info!("mini player: minimized by the system while kept on top, showing it again");
                    // SAFETY: the app's own window.
                    let _ = unsafe { PostMessageW(Some(hwnd), restore_msg(), WPARAM(0), LPARAM(0)) };
                }
            }
            WM_SIZE => ASKED.store(false, Ordering::Relaxed),
            // Taken off the top by something else (the app's own unpin clears `ON_TOP` first):
            // back on top once Windows is done with this change.
            WM_WINDOWPOSCHANGED if on_top && !topmost(hwnd) => {
                log::info!("mini player: taken off the top while kept there, putting it back");
                // SAFETY: the app's own window.
                let _ = unsafe { PostMessageW(Some(hwnd), restore_msg(), WPARAM(0), LPARAM(0)) };
            }
            _ if msg == restore_msg() => {
                if on_top {
                    // SAFETY: the app's own window, on its thread.
                    unsafe {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        if !topmost(hwnd) {
                            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                        }
                    }
                }
                return LRESULT(0);
            }
            _ => {}
        }
        // SAFETY: the window's own message, passed on as it came.
        let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
        let shape = *super::SHAPE.lock().unwrap();
        let Some((ratio, min, max)) = shape.filter(|_| msg == WM_SIZING) else { return result };
        let (mut outer, mut inner) = (RECT::default(), RECT::default());
        // SAFETY: the app's own window; the rectangles are ours.
        if unsafe { GetWindowRect(hwnd, &mut outer).is_err() || GetClientRect(hwnd, &mut inner).is_err() } {
            return result;
        }
        // The frame around the inside, which the dragged rectangle includes.
        let fx = (outer.right - outer.left) - (inner.right - inner.left);
        let fy = (outer.bottom - outer.top) - (inner.bottom - inner.top);
        // SAFETY: for WM_SIZING, lparam points at the window's proposed rectangle.
        let r = unsafe { &mut *(lparam.0 as *mut RECT) };
        let edge = wparam.0 as u32;
        let size = egui::vec2((r.right - r.left - fx) as f32, (r.bottom - r.top - fy) as f32);
        // Like mpv: the top or bottom edge sets the height, any other the width.
        let fit = super::in_shape(ratio, size, edge == WMSZ_TOP || edge == WMSZ_BOTTOM, min, max);
        let (w, h) = (fit.x.round() as i32 + fx, fit.y.round() as i32 + fy);
        // The edges across from the one dragged stay put.
        if matches!(edge, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT) {
            r.left = r.right - w;
        } else {
            r.right = r.left + w;
        }
        if matches!(edge, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT) {
            r.top = r.bottom - h;
        } else {
            r.bottom = r.top + h;
        }
        LRESULT(1)
    }

    fn topmost(hwnd: HWND) -> bool {
        // SAFETY: a plain query on the app's own window.
        let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
        ex as u32 & WS_EX_TOPMOST.0 != 0
    }
}

/// The mini player is the video (picture in picture): a video was on show when it opened.
#[cfg(not(test))]
static VIDEO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static VIDEO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn set_video_active(on: bool) {
    #[cfg(not(test))]
    VIDEO.store(on, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    VIDEO.with(|v| v.set(on));
}

/// The mini player up, or last up, is the video.
pub fn video_active() -> bool {
    #[cfg(not(test))]
    {
        VIDEO.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        VIDEO.with(|v| v.get())
    }
}

/// The pill is this mini player: not when it's the video.
fn pill_now() -> bool {
    pill_active() && !video_active()
}

static PILL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The experimental pill was asked for, instead of the strip. Saved beside the settings:
/// it's needed before the window opens. Without a saved choice the strip is used, so the
/// pill stays opt-in for existing and fresh profiles alike.
pub fn pill_saved(data_dir: &std::path::Path) -> bool {
    std::fs::read_to_string(data_dir.join("mini_style")).is_ok_and(|s| s.trim() == "pill")
}

pub fn save_pill(data_dir: &std::path::Path, on: bool) -> std::io::Result<()> {
    std::fs::write(data_dir.join("mini_style"), if on { "pill" } else { "strip" })
}

/// Settle this run's style, before the window opens. Returns whether the window has to be
/// see-through, which only OpenGL's can be.
pub fn init_pill(data_dir: &std::path::Path, renderer: crate::renderer::Renderer) -> bool {
    let on = renderer == crate::renderer::Renderer::OpenGl && pill_saved(data_dir);
    let _ = PILL.set(on);
    on
}

/// This run's mini player is the pill.
pub fn pill_active() -> bool {
    *PILL.get_or_init(|| false)
}

static NOTCH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Whether this run's root window needs transparency for the macOS notch player.
pub fn init_notch(data_dir: &std::path::Path, renderer: crate::renderer::Renderer) -> bool {
    let on = cfg!(target_os = "macos")
        && renderer == crate::renderer::Renderer::OpenGl
        && std::fs::read_to_string(data_dir.join("app.ron")).is_ok_and(|s| crate::saved_on(&s, "mini_notch"));
    let _ = NOTCH.set(on);
    on
}

/// Turning the setting on needs a restart to create a transparent window.
#[cfg(target_os = "macos")]
pub fn notch_this_run() -> bool {
    *NOTCH.get_or_init(|| false)
}

/// The notch player's window stays hidden through style and geometry changes, then
/// reveals after the first clean frame at the target layout.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotchReveal {
    /// Wait for geometry and a clean frame while the native window is hidden.
    WaitGeometry,
    /// A clean frame was painted and the next `logic` can reveal it after the swap.
    ReadyToShow,
}

/// Vertical room above and below the pill inside its window (Windows only; Wayland
/// resizes dynamically between pill and card, and X11/macOS have no card).
fn pill_pad() -> f32 {
    PILL_PAD
}

/// The pill window's inner size (points). On Wayland it matches the collapsed pill or the
/// expanded card directly; elsewhere it uses the static pill window size.
fn pill_window(card: bool) -> Vec2 {
    if crate::wayland_window() && card {
        vec2(CARD_SIZE.x + 2.0, CARD_SIZE.y + 2.0)
    } else {
        vec2(pill_open() + 2.0, PILL_HEIGHT + 2.0 + 2.0 * pill_pad())
    }
}

/// At either screen edge, the pill opens toward the middle of the screen.
fn pill_rect(r: Rect, width: f32, alignment: f32) -> Rect {
    let left = egui::lerp(r.left() + 1.0..=r.right() - 1.0 - width, alignment);
    Rect::from_min_size(pos2(left, r.top() + 1.0 + pill_pad()), vec2(width, PILL_HEIGHT))
}

/// The card in the pill's window `r`: from the pill `up` to the window's top, or down to
/// its bottom, anchored to the same screen edge as the pill.
fn card_rect(r: Rect, up: bool, alignment: f32) -> Rect {
    let mut cs = CARD_SIZE;
    if crate::wayland_window() {
        cs = cs.min((r.size() - Vec2::splat(2.0)).max(Vec2::splat(1.0)));
    }
    let left = egui::lerp(r.left() + 1.0..=r.right() - 1.0 - cs.x, alignment);
    let top = r.top() + 1.0 + if up { 0.0 } else { pill_pad() };
    Rect::from_min_size(pos2(left, top), cs)
}

/// The room above and below this mini player in its window, in points: the pill's.
fn pad() -> f32 {
    if pill_now() { pill_pad() } else { 0.0 }
}

/// The window's shape around `rect` (points from the window's corner) with corners of
/// `radius`: left, top, right, bottom and corner diameter in pixels. A point past the
/// edge keeps it smooth.
fn region(rect: Rect, radius: f32, ppp: f32) -> (i32, i32, i32, i32, i32) {
    let r = rect.expand(1.0);
    let d = ((radius + 1.0) * 2.0 * ppp).ceil() as i32;
    ((r.left() * ppp).floor() as i32, (r.top() * ppp).floor() as i32, (r.right() * ppp).ceil() as i32, (r.bottom() * ppp).ceil() as i32, d)
}

/// Where the mini player's place is saved: each style its own, as their sizes differ.
fn place_key() -> &'static str {
    if video_active() {
        VIDEO_KEY
    } else if pill_active() {
        "mini_pill_window"
    } else {
        "mini_window"
    }
}

const VIDEO_KEY: &str = "mini_video_window";

/// The mini player's size when first opened.
fn mini_size() -> Vec2 {
    if video_active() {
        VIDEO_SIZE
    } else if pill_active() {
        pill_window(false)
    } else {
        SIZE
    }
}

fn width_limits() -> (f32, f32) {
    if video_active() {
        (VIDEO_MIN.x, VIDEO_MAX.x)
    } else if pill_active() {
        let w = pill_window(false).x;
        (w, w)
    } else {
        (MIN_W, MAX_W)
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
enum CloseButton {
    /// What the full window's × does: quit, or hide to the tray with "Close to tray".
    LikeFullWindow,
    /// Back to the full window (the expand button's job too).
    Expand,
}

/// Where a window was: its outer corner in physical pixels, its inner size in points,
/// and the monitor's scale and the app's zoom then (points are that big).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    #[serde(default = "unzoomed")]
    pub zoom: f32,
}

fn unzoomed() -> f32 {
    1.0
}

/// When the platform hasn't reported `outer_rect` yet (e.g. X11 mid-switch),
/// `Place::current` falls back to `0,0`. Keep the previous position so a
/// transient missing rect never clobbers the pill's saved corner.
fn keep_reported_pos(mut current: Place, has_outer_rect: bool, previous: Option<Place>) -> Place {
    if !has_outer_rect
        && let Some(prev) = previous
    {
        current.x = prev.x;
        current.y = prev.y;
    }
    current
}

impl Place {
    /// The window's place now, once the platform has said. Wayland never tells apps
    /// where their windows are (nor lets them move them): there only the size counts.
    fn current(ctx: &egui::Context) -> Option<Place> {
        let ppp = ctx.pixels_per_point();
        let size = ctx.content_rect().size();
        let zoom = ctx.zoom_factor();
        ctx.input(|i| {
            let vp = i.viewport();
            let pos = vp.outer_rect.map_or(Pos2::ZERO, |r| r.min * ppp);
            Some(Place { x: pos.x, y: pos.y, w: size.x, h: size.y, scale: vp.native_pixels_per_point?, zoom })
        })
    }

    fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }

    /// Its size in points at the app's zoom now (it may have changed since).
    fn size_at(&self, zoom: f32) -> Vec2 {
        self.size() * (self.zoom / zoom)
    }

    /// The outer rectangle in physical pixels, given the frame around the inside (points).
    fn rect_px(&self, frame: Vec2) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), (self.size() + frame) * self.scale * self.zoom)
    }

    /// eframe's saved-window format, so a launch after closing in the mini player opens
    /// the full window where it was.
    fn eframe_window(&self, maximized: bool) -> String {
        format!(
            "(normal_geometry:(outer_position_pixels:Some((x:{:?},y:{:?})),scale_factor:{:?},inner_size_points:(x:{:?},y:{:?})),fullscreen:false,maximized:{maximized})",
            self.x, self.y, self.scale, self.w, self.h
        )
    }
}

/// The strip's first place: the bottom right of `area` (physical pixels), clear of its
/// edges, for a window with `frame` (points) around its inside. A point is `scale`
/// times `zoom` pixels.
fn corner_place(area: Rect, frame: Vec2, scale: f32, zoom: f32) -> Place {
    let size = mini_size();
    // The pill itself in the corner, not the room around it in its window.
    let pad = pad() * scale * zoom;
    let outer = (size + frame) * scale * zoom - vec2(0.0, 2.0 * pad);
    let p = area.max - outer - Vec2::splat(MARGIN * scale);
    let p = p.max(area.min);
    Place { x: p.x.round(), y: (p.y - pad).round(), w: size.x, h: size.y, scale, zoom }
}

/// A window `size` (points) in the middle of `area` (physical pixels), kept inside it.
fn centered(area: Rect, size: Vec2, frame: Vec2, scale: f32, zoom: f32) -> Place {
    let outer = (size + frame) * scale * zoom;
    let p = (area.center() - outer / 2.0).max(area.min);
    Place { x: p.x.round(), y: p.y.round(), w: size.x, h: size.y, scale, zoom }
}

/// Below the full window's minimum size (points), with a little slack for rounding.
fn too_small(size: Vec2) -> bool {
    size.x < crate::MIN_SIZE[0] - 1.0 || size.y < crate::MIN_SIZE[1] - 1.0
}

/// The frame around the window's inside (points).
fn frame(ctx: &egui::Context) -> Vec2 {
    ctx.input(|i| {
        let vp = i.viewport();
        vp.outer_rect.zip(vp.inner_rect).map_or(Vec2::ZERO, |(o, i)| o.size() - i.size())
    })
}

/// What the app can ask about the monitors (the system's; made up in tests).
#[derive(Clone, Copy)]
struct Screens {
    /// Whether some of a rectangle (physical pixels) is on a connected monitor.
    on_a_monitor: fn(Rect) -> bool,
    /// The window's monitor less the taskbar, in physical pixels.
    work_area: fn() -> Option<Rect>,
    /// Bounds (work area on Windows, monitor rect on macOS/X11) of the monitor containing
    /// a rectangle (physical pixels at `scale`), in physical pixels.
    work_area_for: fn(Rect, f32) -> Option<Rect>,
}

const SYSTEM: Screens = Screens {
    on_a_monitor: crate::fullscreen::on_a_monitor,
    work_area: crate::fullscreen::work_area,
    work_area_for: crate::fullscreen::work_area_for,
};

/// A remembered strip size, within the limits (they may have changed since).
fn clamp_size(p: Place) -> Place {
    let (min, max) = width_limits();
    // The video's is any height in its limits; the others have one.
    let h = if video_active() { p.h.clamp(VIDEO_MIN.y, VIDEO_MAX.y) } else { mini_size().y };
    Place { w: p.w.clamp(min, max), h, ..p }
}

/// Adjust a saved pill's horizontal origin when `PILL_WINDOW.x` changes across updates:
/// keep the left edge on the left side of the monitor, the right edge on the right side,
/// and the center in the middle, clamped to `area` when the pill is on that monitor.
fn adjust_pill_x(x: f32, old_w_px: f32, new_w_px: f32, scale: f32, area: Option<Rect>) -> f32 {
    let delta = old_w_px - new_w_px;
    if let Some(area) = area {
        let space = (area.width() - old_w_px).max(1.0);
        let align = ((x - area.left()) / space).clamp(0.0, 1.0);
        let shifted = x + align * delta;
        let max_x = (area.right() - new_w_px).max(area.left());
        shifted.clamp(area.left(), max_x)
    } else if delta < 0.0 && x >= 0.0 && x < -delta + MARGIN * scale {
        // Without work_area (e.g. X11 or another monitor), avoid shifting a primary left-edge pill off-screen.
        x
    } else {
        x + delta
    }
}

/// Reposition a single axis when a mini player's physical extent changes (e.g. zoom change),
/// anchoring to the nearest screen edge and clamping inside `bounds`.
fn anchor_axis(pos: f32, old_len: f32, new_len: f32, bounds: Option<(f32, f32)>) -> f32 {
    let delta = old_len - new_len;
    if let Some((min, max)) = bounds {
        let space = (max - min - old_len).max(1.0);
        let align = ((pos - min) / space).clamp(0.0, 1.0);
        let shifted = pos + align * delta;
        let hi = (max - new_len).max(min);
        shifted.clamp(min, hi)
    } else {
        pos
    }
}

/// The visible outer rectangle (excluding transparent `pad_top` / `pad_bottom`) in physical pixels.
fn visible_rect_px_pads(p: Place, frame: Vec2, pad_top: f32, pad_bottom: f32) -> Rect {
    let ppp = p.scale * p.zoom;
    Rect::from_min_size(pos2(p.x, p.y + pad_top * ppp), vec2((p.w + frame.x) * ppp, (p.h + frame.y - pad_top - pad_bottom) * ppp))
}

/// The visible outer rectangle (excluding symmetric transparent vertical `pad`) in physical pixels.
fn visible_rect_px(p: Place, frame: Vec2, pad: f32) -> Rect {
    visible_rect_px_pads(p, frame, pad, pad)
}

/// Re-anchor a mini player's `Place` when opening or resizing at `new_zoom`, keeping the
/// visible region (excluding `pad_top` / `pad_bottom`) pinned to its nearest screen edge.
fn reanchor_for_zoom_pads(p: Place, new_zoom: f32, frame: Vec2, pad_top: f32, pad_bottom: f32, area: Option<Rect>) -> Place {
    if (p.zoom - new_zoom).abs() < 0.001 {
        return p;
    }
    let old_ppp = p.scale * p.zoom;
    let new_ppp = p.scale * new_zoom;
    let old_top_px = pad_top * old_ppp;
    let new_top_px = pad_top * new_ppp;
    let old_w = (p.w + frame.x) * old_ppp;
    let new_w = (p.w + frame.x) * new_ppp;
    let old_y = p.y + old_top_px;
    let old_h = (p.h + frame.y - pad_top - pad_bottom) * old_ppp;
    let new_h = (p.h + frame.y - pad_top - pad_bottom) * new_ppp;
    let new_x = anchor_axis(p.x, old_w, new_w, area.map(|a| (a.left(), a.right())));
    let new_y = anchor_axis(old_y, old_h, new_h, area.map(|a| (a.top(), a.bottom())));
    Place { x: new_x.round(), y: (new_y - new_top_px).round(), zoom: new_zoom, ..p }
}

/// Re-anchor a mini player's `Place` when opening or resizing at `new_zoom`, keeping the
/// visible pill or strip pinned to whichever screen edge it is nearest to.
fn reanchor_for_zoom(p: Place, new_zoom: f32, frame: Vec2, pad: f32, area: Option<Rect>) -> Place {
    reanchor_for_zoom_pads(p, new_zoom, frame, pad, pad, area)
}

/// The inner size (points) for a window going to `target` at the app's zoom now. The full
/// window keeps its size in pixels; the mini player keeps its size in points, in its limits,
/// as its height is set in points. Kept in pixels, a strip saved at 100% came out short at
/// 125%, with the controls on the artists: Windows doesn't hold a window asked for a size
/// to its limits.
fn go_size(target: Place, zoom: f32, mini: bool) -> Vec2 {
    if mini { clamp_size(target).size() } else { target.size_at(zoom) }
}

/// Where `go` moves the window: the place's corner in points. macOS places it in the
/// target monitor's points; Windows and X11 scale it by the window's current scale
/// before winit takes it as physical pixels.
fn place_pos(target: Place, zoom: f32, current_ppp: f32) -> Pos2 {
    let ppp = if cfg!(target_os = "macos") { target.scale * zoom } else { current_ppp };
    pos2(target.x, target.y) / ppp
}

/// How far up (points) a window at `outer` moves to stay above `area`'s bottom once it's
/// `grow` taller: no further than the area's top.
fn lift_for(outer: Rect, grow: f32, area: Rect) -> f32 {
    (outer.max.y + grow - area.max.y).min(outer.min.y - area.min.y).max(0.0)
}

/// The window's corner is no longer where the app put it: the user moved it.
fn moved_since(at: Pos2, now: Pos2) -> bool {
    (now - at).length() > 2.0
}

/// What the Up next list shows, to start it at the top when that changes: the song
/// playing, the queue's length and every song after it. Any reorder or replacement of
/// the songs to come changes it.
fn up_next_key(index: Option<usize>, len: usize, id: impl Fn(usize) -> Option<u64>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let start = index.map_or(0, |i| i + 1);
    (index, len, index.and_then(&id)).hash(&mut h);
    for i in start..len {
        id(i).hash(&mut h);
    }
    h.finish()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct UpNextLift {
    /// How far up (points) opening Up next moved the window.
    lift: f32,
    /// Where that left its outer corner (points).
    at: Pos2,
    /// Whether the window has been seen at `at` yet: X11 moves go through the WM, so
    /// frames before it arrives still report the old position and aren't a user drag.
    seen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The window fades out (macOS), so what follows happens unseen.
    #[cfg(target_os = "macos")]
    FadeOut,
    /// Waiting for a maximized full window to come down, so its normal place is known.
    Unmaximize,
    /// Waiting a frame for a new zoom factor to take effect before resizing the window.
    Zoom(f32),
    /// Move and resize now.
    Resize,
    /// Moved onto a monitor with another scale: size it once the window has that scale.
    Rescale(Place),
    /// Waiting for the window to reach its new size (None: to be maximized) before the
    /// new layout shows.
    Settle(Option<Vec2>),
    /// macOS: the pill's decorations are back; size the full window once its title bar is
    /// under the content again.
    #[cfg(target_os = "macos")]
    Restore,
}

struct Switch {
    to_mini: bool,
    step: Step,
    since: f64,
    /// The window's size when it began.
    from: Vec2,
}

/// What to draw this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    Full,
    Mini,
    /// Just the background: mid-switch, the window no longer fits the old layout and
    /// doesn't have the new one's size yet.
    Blank,
}

/// What scrolling over the mini player does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ScrollAction {
    #[default]
    Volume,
    Seek,
    Swipe,
}

impl ScrollAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Volume => "volume",
            Self::Seek => "seek",
            Self::Swipe => "swipe",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "volume" => Some(Self::Volume),
            "seek" => Some(Self::Seek),
            "swipe" => Some(Self::Swipe),
            _ => None,
        }
    }

    /// Effective action on this platform: Wayland windows can't move themselves to a corner.
    pub fn effective(self) -> Self {
        if self == Self::Swipe && crate::wayland_window() { Self::Volume } else { self }
    }
}

pub struct Mini {
    /// Activation behavior of the full macOS window, saved while showing the mini player.
    #[cfg(target_os = "macos")]
    full_prevents_activation: Option<bool>,
    /// Hears the pointer over the mini player while another app is in front.
    #[cfg(target_os = "macos")]
    hover_area: Option<objc2::rc::Retained<objc2_app_kit::NSTrackingArea>>,
    swipe: swipe::Swipe,
    snap: swipe::Snap,
    /// The strip is showing.
    on: bool,
    pub pinned: bool,
    /// The full window was last put above others (`sync_full_level`).
    full_on_top: bool,
    /// A pinned mini player is on every desktop (macOS Space).
    #[cfg(any(target_os = "macos", windows))]
    pub all_spaces: bool,
    /// The window's own desktop assignment, saved while the pinned mini player is on every Space.
    #[cfg(target_os = "macos")]
    full_spaces: Option<objc2_app_kit::NSWindowCollectionBehavior>,
    /// The window's own taskbar style bits, saved while the pinned mini player is a tool
    /// window, which Windows shows on every desktop.
    #[cfg(windows)]
    full_ex_style: Option<i32>,
    /// The card's lyrics button is on: its body is the lyrics.
    lyrics: bool,
    /// Use Now playing's translations in the pill and card.
    pub translation: bool,
    pub next_line: bool,
    /// In lyrics mode, the card's top bar and player controls hide until it's pointed at.
    pub lyrics_autohide: bool,
    /// What scrolling over the mini player does: adjust volume, seek, or swipe to a corner.
    pub scroll_action: ScrollAction,
    /// The card shows the song's cover art, dimmed, as its background.
    pub cover_bg: bool,
    /// The collapsed pill keeps its hover width while lyrics are showing.
    pub pill_extended: bool,
    /// A pill dropped near a corner or the middle of the top or bottom edge slides into it.
    pub pill_snap: bool,
    /// Use the macOS notch player instead of the floating card or strip.
    #[cfg(target_os = "macos")]
    pub notch: bool,
    /// The window has been taken over for the notch and its original state saved.
    #[cfg(target_os = "macos")]
    notch_entered: bool,
    /// Screen rect last applied to the notch window, so `set_frame` only runs on display/scale changes.
    #[cfg(target_os = "macos")]
    notch_screen: Option<Rect>,
    /// Hover state computed once per frame in `keep_notch` and reused by `notch::ui`.
    #[cfg(target_os = "macos")]
    notch_hover: Option<(u64, bool, f32)>,
    /// Whether the window is hidden in the tray or minimized, so notch polling pauses.
    #[cfg(target_os = "macos")]
    notch_hidden: bool,
    /// Two-step hidden reveal state when entering or leaving the notch window.
    #[cfg(target_os = "macos")]
    notch_reveal: Option<NotchReveal>,
    /// The window was faded out for a switch and has not been shown again yet.
    #[cfg(target_os = "macos")]
    faded: bool,
    /// When the window began fading in (alpha follows the clock from there).
    #[cfg(target_os = "macos")]
    fade_in: Option<f64>,
    /// The sleeve colors the notch's wings glow with, and the song they came from.
    #[cfg(target_os = "macos")]
    notch_gradient: Option<(String, [Color32; 2])>,
    /// How blurred the card's cover background is, 0–10 (0: sharp).
    pub cover_blur: f32,
    /// How visible the card's cover background is, in percent.
    pub cover_opacity: f32,
    /// How solid the pill's and the card's background is, in percent: lower, what's
    /// behind the window shows through it.
    pub pill_opacity: f32,
    /// Independent zoom factor while in mini mode (0.75..=2.0).
    pub scale: f32,
    /// Whether the user has saved an explicit mini player scale (otherwise follows main zoom).
    scale_saved: bool,
    /// Main window zoom saved while in mini mode, restored on exit.
    full_zoom: f32,
    /// Reused when more than one artist needs to be joined for display.
    artist_buf: String,
    /// The blurred cover texture currently made for the card's background.
    cover_tex: Option<(String, egui::TextureHandle)>,
    /// The collapsed pill's lyric view: Lucid's look, at the pill's small size.
    pill_lyric_view: super::karaoke::View,
    /// The frame key that pill view was laid out for.
    pill_lyric_key: u64,
    /// How much of the line being sung the pill shows: all of it when it fits, else a row.
    pill_lyric_h: f32,
    /// The pill has the line being sung to show right now.
    pill_lyric_live: bool,
    /// The card's lyrics view, kept apart from Now playing's.
    lyric_view: super::karaoke::View,
    /// The frame key that view was laid out for, so another song starts afresh.
    lyric_key: u64,
    /// The line being sung's block height, for the card's one-line window.
    lyric_h: f32,
    /// Last resolved card layout (lyrics vs controls), kept while a new song's lyrics load
    /// so consecutive songs without synced lyrics don't bounce through "Loading lyrics".
    card_lyrics_shown: bool,
    /// When the right-edge volume hint last showed (app time, s).
    volume_at: f64,
    /// When the card last had the pointer: its chrome shows while it does, and a moment
    /// after it leaves (app time, s).
    chrome_at: f64,
    /// The strip's (or the pill's) last place.
    place: Option<Place>,
    /// Saved pill width from an older build whose `PILL_WINDOW.x` differed, resolved once
    /// `work_area` is known on first open so left-corner pills don't shift off-screen.
    saved_pill_w: Option<f32>,
    /// Picture in picture's.
    video_place: Option<Place>,
    /// The full window's, from before it shrank, and whether it was maximized.
    full: Option<(Place, bool)>,
    was_maximized: bool,
    switch: Option<Switch>,
    /// A switch asked for, started once the window is ready.
    wanted: Option<bool>,
    /// When the current layout appeared, for its fade-in.
    shown_at: f64,
    /// The window is hidden while the pill turns back into the full window, so the frame
    /// Windows gives it again never shows at the pill's size. Shown when the switch ends.
    cloaked: bool,
    /// The scale the size limits were last sent at: winit keeps them in pixels.
    limits_scale: Option<f32>,
    /// Zoom factor seen on the previous frame; when it changes (including a clamp-back
    /// frame after hitting the 75%/200% limits), `outer_rect` is still in the previous
    /// frame's points.
    last_zoom: Option<f32>,
    /// Whether `ctx.zoom_factor()` differed from `last_zoom` on this frame.
    zoom_changed: bool,
    screens: Screens,
    /// The full window's normal place after coming back maximized, until it's restored down.
    restored_max: Option<Place>,
    /// The shape the window was last clipped to, for the pill.
    shape: Option<(i32, i32, i32, i32, i32)>,
    /// The pill has grown into its card.
    card: bool,
    /// The card opens upwards from the pill; else downwards. Chosen as it opens.
    up: bool,
    /// The strip shows its Up next list below, the window grown for it.
    up_next: bool,
    /// The monitor's work area as last seen while the strip showed, in points like the
    /// window's outer rectangle, and the `pixels_per_point` it was measured at.
    work_area: Option<Rect>,
    work_area_ppp: f32,
    /// How far opening Up next moved the window up (points) to keep the list above the
    /// work area's bottom, where that left its outer corner, and whether the window has
    /// been seen there yet. It moves back down as the list closes, unless dragged after
    /// arriving.
    up_next_lift: Option<UpNextLift>,
    /// When the card was last asked for, so the second click of a double-click on More
    /// can't land on what has grown under the pointer.
    card_at: f64,
    /// The shown video's width over height, while picture in picture has one.
    pub video_shape: Option<f32>,
    /// Picture in picture's last size in the video's shape, to tell which side a resize changed.
    shaped: Option<Vec2>,
    /// The card's ⋮ as last drawn, so a right-click anywhere on the card can open its menu.
    menu_button: Option<egui::Id>,
    /// While the card's menu lists playlists to add a song to: that song (the one playing
    /// as it opened, not whichever plays by the click), and what's searched for.
    picking: Option<(crate::model::Track, Box<PlaylistPicker>)>,
    /// The window's size, and since when it's had it.
    sized: Option<(Vec2, f64)>,
    /// A size the video's shape was asked for from, so a desktop that says no isn't asked again.
    asked_from: Option<Vec2>,
    /// A full window size below the minimum, since when it's had it, and whether it's been
    /// asked to grow from it (once).
    small: Option<(Vec2, f64, bool)>,
    /// The full window's place to save once it's been below the minimum (and whether it's
    /// maximized): eframe only notes the normal place when it saves, and keeps its last one
    /// while maximized, which would be the small one.
    repaired: Option<(Place, bool)>,
}

impl Mini {
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Self {
        let mut saved_pill_w = None;
        let place = get(place_key()).and_then(|v| serde_json::from_str::<Place>(&v).ok()).map(|p| {
            if pill_active() && (p.w - pill_window(false).x).abs() > 0.5 {
                saved_pill_w = Some(p.w);
            }
            // Saved as the pill's own corner, whatever room its window has around it.
            let y = if pill_active() { p.y - (PILL_PAD * p.scale * p.zoom).round() } else { p.y };
            clamp_size(Place { y, ..p })
        });
        Mini {
            #[cfg(target_os = "macos")]
            full_prevents_activation: None,
            #[cfg(target_os = "macos")]
            hover_area: None,
            swipe: Default::default(),
            snap: Default::default(),
            on: false,
            #[cfg(target_os = "macos")]
            full_spaces: None,
            #[cfg(windows)]
            full_ex_style: None,
            #[cfg(any(target_os = "macos", windows))]
            all_spaces: get("mini_all_spaces").is_none_or(|v| v == "1"),
            full_on_top: false,
            pinned: get("mini_pinned").map_or(PINNED_BY_DEFAULT, |v| v == "1"),
            lyrics: get("mini_lyrics").is_some_and(|v| v == "1"),
            translation: get("mini_translation").is_some_and(|v| v == "1"),
            next_line: get("mini_next_line").is_some_and(|v| v == "1"),
            lyrics_autohide: get("mini_lyrics_autohide").is_none_or(|v| v == "1"),
            scroll_action: get("mini_scroll_action")
                .and_then(|v| ScrollAction::parse(&v))
                .unwrap_or_else(|| if get("mini_swipe_to_corner").is_some_and(|v| v == "1") { ScrollAction::Swipe } else { ScrollAction::Volume }),
            cover_bg: get("mini_cover_bg").is_none_or(|v| v == "1"),
            pill_extended: get("mini_pill_extended").is_some_and(|v| v == "1"),
            pill_snap: get("mini_pill_snap").is_some_and(|v| v == "1"),
            #[cfg(target_os = "macos")]
            notch: get("mini_notch").is_some_and(|v| v == "1"),
            #[cfg(target_os = "macos")]
            notch_entered: false,
            #[cfg(target_os = "macos")]
            notch_screen: None,
            #[cfg(target_os = "macos")]
            notch_hover: None,
            #[cfg(target_os = "macos")]
            notch_hidden: false,
            #[cfg(target_os = "macos")]
            notch_reveal: None,
            #[cfg(target_os = "macos")]
            faded: false,
            #[cfg(target_os = "macos")]
            fade_in: None,
            #[cfg(target_os = "macos")]
            notch_gradient: None,
            cover_blur: get("mini_cover_blur").and_then(|v| v.parse::<f32>().ok()).unwrap_or(3.0).clamp(0.0, 10.0),
            cover_opacity: get("mini_cover_opacity").and_then(|v| v.parse::<f32>().ok()).unwrap_or(69.0).clamp(0.0, 100.0),
            pill_opacity: get("mini_pill_opacity").and_then(|v| v.parse::<f32>().ok()).filter(|v| !v.is_nan()).unwrap_or(100.0).clamp(10.0, 100.0),
            scale: get("mini_scale").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.75, 2.0),
            scale_saved: get("mini_scale").and_then(|v| v.parse::<f32>().ok()).is_some_and(f32::is_finite),
            full_zoom: 1.0,
            artist_buf: String::new(),
            cover_tex: None,
            pill_lyric_view: Default::default(),
            pill_lyric_key: 0,
            pill_lyric_h: 0.0,
            pill_lyric_live: false,
            lyric_view: Default::default(),
            lyric_key: 0,
            lyric_h: 0.0,
            card_lyrics_shown: true,
            volume_at: f64::NEG_INFINITY,
            chrome_at: f64::NEG_INFINITY,
            place,
            saved_pill_w,
            video_place: get(VIDEO_KEY).and_then(|v| serde_json::from_str::<Place>(&v).ok()),
            full: None,
            was_maximized: false,
            switch: None,
            wanted: None,
            shown_at: f64::NEG_INFINITY,
            cloaked: false,
            limits_scale: None,
            last_zoom: None,
            zoom_changed: false,
            screens: SYSTEM,
            restored_max: None,
            shape: None,
            card: false,
            up: true,
            up_next: false,
            work_area: None,
            work_area_ppp: 0.0,
            up_next_lift: None,
            card_at: f64::NEG_INFINITY,
            video_shape: None,
            shaped: None,
            menu_button: None,
            picking: None,
            sized: None,
            asked_from: None,
            small: None,
            repaired: None,
        }
    }

    pub(super) fn cover_changed(&mut self) {
        self.cover_tex = None;
        #[cfg(target_os = "macos")]
        {
            self.notch_gradient = None;
        }
    }

    /// Picture in picture takes the video's shape: Windows keeps it while an edge is
    /// dragged, and any other resize gets it once it's over (keeping the side changed),
    /// as does a video of another shape coming on.
    fn keep_shape(&mut self, ctx: &egui::Context, now: f64, still: bool) {
        let ratio = self.video_shape.filter(|_| still && self.showing() && video_active() && self.switch.is_none());
        #[cfg(windows)]
        {
            let px = ctx.pixels_per_point();
            *SHAPE.lock().unwrap() = ratio.map(|r| (r, VIDEO_MIN * px, VIDEO_MAX * px));
        }
        let Some(ratio) = ratio else {
            if !self.showing() {
                self.video_shape = None;
            }
            (self.shaped, self.sized, self.asked_from) = (None, None, None);
            return;
        };
        let size = ctx.content_rect().size();
        if (size.x / ratio - size.y).abs() < 1.5 {
            (self.shaped, self.asked_from) = (Some(size), None);
            return;
        }
        let since = match self.sized {
            Some((s, since)) if (s - size).length() < 0.5 => since,
            _ => {
                self.sized = Some((size, now));
                now
            }
        };
        if self.asked_from.is_some_and(|a| (a - size).length() < 0.5) {
            return;
        }
        // Still being dragged: not yet. (The app may not see the button let go after a
        // resize the system did, so the pointer can't say.)
        if MOVING.load(std::sync::atomic::Ordering::Relaxed) {
            self.sized = Some((size, now));
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        let wait = SNAP_AFTER - (now - since);
        if wait > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(wait.max(0.05)));
            return;
        }
        let by_height = self.shaped.is_some_and(|from| height_led(from, size));
        let target = in_shape(ratio, size, by_height, VIDEO_MIN, VIDEO_MAX);
        log::debug!("picture in picture: {size:?} to the video's shape, {target:?}");
        self.asked_from = Some(size);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(target));
    }

    /// Clip the window to the pill (or its card) at `rect`.
    fn shape_to(&mut self, ctx: &egui::Context, rect: Rect, radius: f32) {
        // On the way back, the pill still draws until the window starts changing size.
        if self.switch.is_some() {
            return;
        }
        let shape = Some(region(rect.translate(-ctx.content_rect().min.to_vec2()), radius, ctx.pixels_per_point()));
        // Applied again if the window lost its region, and not counted as applied before the
        // window handle is known.
        if self.shape != shape || !crate::fullscreen::window_shaped() {
            self.shape = None;
            if crate::fullscreen::set_window_shape(shape) {
                self.shape = shape;
            }
        }
    }

    /// Grow the pill into its card, or back. It opens upwards unless only below has room.
    fn set_card(&mut self, ctx: &egui::Context, on: bool) {
        self.card = on;
        if on {
            self.card_at = ctx.input(|i| i.time);
            self.up = self.opens_up(ctx);
        }
        if crate::wayland_window() && pill_now() && self.on {
            self.shape = None;
            self.limits(ctx, true);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(pill_window(on)));
            ctx.request_repaint();
        }
    }

    /// Whether the card would open upwards from where the pill is now: unless only below
    /// has room.
    fn opens_up(&self, ctx: &egui::Context) -> bool {
        let outer = ctx.input(|i| i.viewport().outer_rect);
        let (Some(outer), Some(area)) = (outer, (self.screens.work_area)()) else { return self.up };
        let ppp = ctx.pixels_per_point();
        let pill_top = (outer.min.y + 1.0 + PILL_PAD) * ppp;
        let fits_up = pill_top - CARD_TRAVEL * ppp >= area.top();
        let fits_down = pill_top + CARD_SIZE.y * ppp <= area.bottom();
        fits_up || !fits_down
    }

    /// The strip's height now: with its Up next list while that's open. Every size asked
    /// for the strip goes by it; its saved place keeps the strip's own height.
    fn strip_h(&self) -> f32 {
        mini_size().y + if self.up_next && !pill_active() && !video_active() { UP_NEXT_H } else { 0.0 }
    }

    /// Show or hide the strip's Up next list, growing or shrinking the window for it. Near
    /// the work area's bottom (the taskbar), the window moves up as far as the list needs,
    /// and back down as it closes unless it's been moved meanwhile.
    fn set_up_next(&mut self, ctx: &egui::Context, on: bool) {
        let was = self.up_next;
        self.up_next = on;
        let outer = ctx.input(|i| i.viewport().outer_rect);
        // Moved up before growing, and shrunk before moving down: never below the bottom.
        if on && !was {
            self.up_next_lift = None;
            if let (Some(outer), Some(area)) = (outer, self.work_area) {
                let lift = lift_for(outer, UP_NEXT_H, area);
                if lift > 0.0 {
                    let to = outer.min - vec2(0.0, lift);
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(to));
                    self.up_next_lift = Some(UpNextLift { lift, at: to, seen: false });
                }
            }
        }
        self.limits(ctx, true);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(ctx.content_rect().width(), self.strip_h())));
        if !on
            && let Some(lift) = self.up_next_lift.take()
            && let Some(outer) = outer
            && !moved_since(lift.at, outer.min)
        {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(outer.min + vec2(0.0, lift.lift)));
        }
    }

    /// The strip's place without the move Up next made for its list, while the window is
    /// still where that left it: the place to reopen at, and to save.
    fn unlifted(&self, ctx: &egui::Context, p: Place) -> Place {
        match (self.up_next_lift, ctx.input(|i| i.viewport().outer_rect)) {
            (Some(lift), Some(outer)) if !moved_since(lift.at, outer.min) => Place { y: p.y + (lift.lift * ctx.pixels_per_point()).round(), ..p },
            _ => p,
        }
    }

    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        storage.set_string("mini_pinned", if self.pinned { "1" } else { "0" }.into());
        #[cfg(any(target_os = "macos", windows))]
        storage.set_string("mini_all_spaces", if self.all_spaces { "1" } else { "0" }.into());
        storage.set_string("mini_lyrics", if self.lyrics { "1" } else { "0" }.into());
        storage.set_string("mini_translation", if self.translation { "1" } else { "0" }.into());
        storage.set_string("mini_next_line", if self.next_line { "1" } else { "0" }.into());
        storage.set_string("mini_lyrics_autohide", if self.lyrics_autohide { "1" } else { "0" }.into());
        storage.set_string("mini_scroll_action", self.scroll_action.as_str().into());
        storage.set_string("mini_cover_bg", if self.cover_bg { "1" } else { "0" }.into());
        storage.set_string("mini_pill_extended", if self.pill_extended { "1" } else { "0" }.into());
        storage.set_string("mini_pill_snap", if self.pill_snap { "1" } else { "0" }.into());
        #[cfg(target_os = "macos")]
        storage.set_string("mini_notch", if self.notch { "1" } else { "0" }.into());
        storage.set_string("mini_cover_blur", self.cover_blur.to_string());
        storage.set_string("mini_cover_opacity", self.cover_opacity.to_string());
        storage.set_string("mini_pill_opacity", self.pill_opacity.to_string());
        if self.scale_saved {
            storage.set_string("mini_scale", self.scale.to_string());
        }
        let strip_key = if pill_active() { "mini_pill_window" } else { "mini_window" };
        // The pill's own corner: the room around it in its window isn't part of its place.
        let strip = self.place.map(|p| {
            if pill_active() {
                Place { y: p.y + (PILL_PAD * p.scale * p.zoom).round(), w: self.saved_pill_w.unwrap_or(p.w), ..p }
            } else {
                p
            }
        });
        for (key, place) in [(strip_key, &strip), (VIDEO_KEY, &self.video_place)] {
            if let Some(p) = place {
                storage.set_string(key, serde_json::to_string(p).unwrap_or_default());
            }
        }
    }

    /// Ask for the strip (true) or the full window; started by [`Mini::take_request`].
    pub fn request(&mut self, on: bool) {
        self.wanted = Some(on);
    }

    /// The switch to start now, if any (not while one runs).
    pub fn take_request(&mut self) -> Option<bool> {
        if self.switch.is_some() {
            return None;
        }
        self.wanted.take()
    }

    /// Where it's headed once queued switches are done: what Ctrl+M flips.
    pub fn target(&self) -> bool {
        self.wanted.unwrap_or_else(|| self.active())
    }

    /// The strip is showing or on its way.
    pub fn active(&self) -> bool {
        self.switch.as_ref().map_or(self.on, |s| s.to_mini)
    }

    /// The strip is showing, or the window is switching either way: the full window's
    /// pages and now playing aren't up.
    pub fn busy(&self) -> bool {
        self.on || self.switch.is_some()
    }

    /// Its lyrics button is on: the card's body, or the pill's line, is the lyrics.
    pub fn lyrics_on(&self) -> bool {
        self.lyrics
    }

    /// Called every frame, as the full window's lyrics are: the card's and the pill's lyric
    /// glows go once they aren't drawn (the full window is back, or the lyrics are off).
    pub fn release_hidden(&mut self, pass: u64) {
        self.lyric_view.release_hidden(pass);
        self.pill_lyric_view.release_hidden(pass);
    }

    /// The strip is showing (not mid-switch).
    pub fn showing(&self) -> bool {
        self.on && self.switch.is_none()
    }

    /// Two-finger swipe to a corner is active (disabled on Wayland, where windows can't move themselves).
    pub(super) fn swipe_active(&self) -> bool {
        self.scroll_action.effective() == ScrollAction::Swipe
    }

    /// Set an explicit mini player scale (marks it saved so it stays independent of main zoom).
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale.clamp(0.75, 2.0);
        self.scale_saved = true;
    }

    /// Before the user saves a mini player scale of their own, follow the main window's zoom.
    pub fn seed_scale_from_main(&mut self, main_zoom: f32) {
        if !self.scale_saved && main_zoom.is_finite() {
            self.scale = main_zoom.clamp(0.75, 2.0);
        }
    }

    /// Currently transitioning between the full window and mini player.
    pub fn switching(&self) -> bool {
        self.switch.is_some()
    }

    /// The pill is up, on the way back included (it's drawn until the window starts
    /// changing size): the window around it is see-through.
    pub fn pill_showing(&self) -> bool {
        pill_now() && self.on && !self.notch_showing()
    }

    pub fn notch_active(&self) -> bool {
        #[cfg(target_os = "macos")]
        { self.notch }
        #[cfg(not(target_os = "macos"))]
        { false }
    }

    #[cfg(target_os = "macos")]
    fn notch_wanted(&self) -> bool {
        self.notch_in_use() && !video_active()
    }

    /// Whether the notch player owns the window's placement.
    fn notch_style(&self) -> bool {
        #[cfg(target_os = "macos")]
        { self.notch_entered || self.notch_wanted() }
        #[cfg(not(target_os = "macos"))]
        { false }
    }

    pub fn notch_showing(&self) -> bool {
        #[cfg(target_os = "macos")]
        { self.notch_entered || (self.notch_wanted() && self.showing()) }
        #[cfg(not(target_os = "macos"))]
        { false }
    }

    pub fn notch_in_use(&self) -> bool {
        #[cfg(target_os = "macos")]
        { self.notch_active() && notch_this_run() }
        #[cfg(not(target_os = "macos"))]
        { false }
    }

    /// This mini player's last place.
    fn place(&self) -> Option<Place> {
        if video_active() { self.video_place } else { self.place }
    }

    fn set_place(&mut self, p: Place) {
        if video_active() {
            self.video_place = Some(clamp_size(p));
        } else {
            self.place = Some(p);
        }
    }

    /// Work area (physical pixels) of the monitor `vis_rect` (at `scale`) is on. Uses
    /// `work_area_for` (which resolves any monitor on Windows, macOS, and X11), falling
    /// back to the cached logical `self.work_area` (scaled by the `work_area_ppp` it was
    /// measured at) or the window's `work_area()` when it contains `vis_rect`.
    fn monitor_area(&self, vis_rect: Rect, scale: f32) -> Option<Rect> {
        let cached = || {
            let ppp = self.work_area_ppp;
            (ppp > 0.0)
                .then_some(self.work_area)
                .flatten()
                .map(|a| Rect::from_min_max(a.min * ppp, a.max * ppp))
                .filter(|a| a.contains(vis_rect.center()))
        };
        if cfg!(target_os = "macos") {
            cached()
                .or_else(|| (self.screens.work_area_for)(vis_rect, scale))
                .or_else(|| (self.screens.work_area)().filter(|a| a.contains(vis_rect.center())))
        } else {
            (self.screens.work_area_for)(vis_rect, scale)
                .or_else(cached)
                .or_else(|| (self.screens.work_area)().filter(|a| a.contains(vis_rect.center())))
        }
    }

    /// The old layout stays until the window starts changing size.
    pub fn layout(&self, ctx: &egui::Context) -> Layout {
        #[cfg(target_os = "macos")]
        if self.notch_entered {
            return Layout::Mini;
        }
        #[cfg(target_os = "macos")]
        if self.notch_reveal.is_some() && self.switch.is_some() {
            return Layout::Blank;
        }
        match &self.switch {
            Some(sw) if matches!(sw.step, Step::Zoom(_)) => {
                if self.on {
                    Layout::Mini
                } else {
                    Layout::Full
                }
            }
            Some(sw) if (ctx.content_rect().size() - sw.from).length() > 1.0 => Layout::Blank,
            _ if self.on => Layout::Mini,
            _ => Layout::Full,
        }
    }

    /// The full window's place in eframe's format, while eframe's own would be wrong: with
    /// the strip up or on its way back (eframe's is the strip's), and while the full window
    /// is still maximized after it (eframe took the strip's as its normal size).
    pub fn full_window(&self) -> Option<String> {
        if self.active() || self.switch.is_some() {
            return self.full.map(|(p, max)| p.eframe_window(max));
        }
        self.restored_max.map(|p| p.eframe_window(true)).or_else(|| self.repaired.map(|(p, max)| p.eframe_window(max)))
    }

    /// The new layout fades in from `base` (the background's own colour): drawn over
    /// everything, since pages and popups paint on layers of their own.
    pub fn fade_in(&self, ctx: &egui::Context, now: f64, base: Color32) {
        if theme::anim_off() {
            return;
        }
        let t = ((now - self.shown_at) / theme::secs(0.18)).clamp(0.0, 1.0) as f32;
        if t >= 1.0 {
            return;
        }
        ctx.request_repaint();
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("mini-fade"));
        ctx.layer_painter(layer).rect_filled(ctx.content_rect(), 0.0, base.gamma_multiply(1.0 - theme::ease_out(t)));
    }

    /// While macOS leaves the other app in front, a click can't be the reason
    /// focus came back. It shouldn't keep the window small on the next Cmd+Tab.
    pub(super) fn clicks_activate(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.full_prevents_activation.is_none();
        #[cfg(not(target_os = "macos"))]
        true
    }

    #[cfg(target_os = "macos")]
    pub(super) fn sync_click_activation(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use objc2::runtime::NSObjectProtocol;
        use objc2::{AllocAnyThread, msg_send, sel};
        use objc2_app_kit::{NSTrackingArea, NSTrackingAreaOptions as Track, NSView};
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        let non_activating = self.showing() || self.notch_entered || self.notch_reveal.is_some();
        if non_activating == self.full_prevents_activation.is_some() {
            return;
        }
        let Ok(handle) = frame.window_handle() else { return };
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
        // SAFETY: eframe lends its root view on the UI thread.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        let Some(window) = view.window() else { return };

        // The root NSWindow already exists. AppKit applies the nonactivating NSPanel
        // style at creation, so preserve and restore the window's click behavior directly.
        if window.respondsToSelector(sel!(_preventsActivation)) && window.respondsToSelector(sel!(_setPreventsActivation:)) {
            // SAFETY: checked the BOOL getter and setter on this main-thread window.
            unsafe {
                let value = self.full_prevents_activation.take().unwrap_or_else(|| {
                    let original: bool = msg_send![&*window, _preventsActivation];
                    self.full_prevents_activation = Some(original);
                    true
                });
                let _: () = msg_send![&*window, _setPreventsActivation: value];
            }
            // The pointer's moves only reach the key window, which a mini player whose
            // clicks don't activate the app never becomes: with another app in front,
            // pointing at it wouldn't bring out its buttons. Tracked whichever app is active.
            match self.hover_area.take() {
                Some(area) => view.removeTrackingArea(&area),
                None => {
                    let options = Track::MouseEnteredAndExited | Track::MouseMoved | Track::ActiveAlways | Track::InVisibleRect;
                    // SAFETY: the view takes its own area's events, and no user info is passed.
                    let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), objc2_foundation::NSRect::ZERO, options, Some(view.as_ref()), None) };
                    view.addTrackingArea(&area);
                    self.hover_area = Some(area);
                }
            }
            // A click on the mini player didn't make this the active app, so the full
            // window would come back behind the one in front.
            if !non_activating {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
    }

    /// Switch to the strip or back. The full window leaves full screen first (the caller's).
    /// `video`: going to the mini player with a video on show, which it then plays.
    pub fn toggle(&mut self, ctx: &egui::Context, now: f64, video: bool) {
        if self.switch.is_some() {
            return;
        }
        let to_mini = !self.on;
        if to_mini {
            set_video_active(video);
        }
        // The switch keeps the full window's place from here.
        self.repaired = None;
        // The window's title follows (`App::sync_title`).
        #[cfg(target_os = "macos")]
        let notch_fade = self.notch_style();
        #[cfg(not(target_os = "macos"))]
        let notch_fade = false;
        let mut step = if notch_fade {
            #[cfg(target_os = "macos")]
            {
                Step::FadeOut
            }
            #[cfg(not(target_os = "macos"))]
            {
                Step::Resize
            }
        } else {
            Step::Resize
        };
        self.card = false;
        // The strip opens without its Up next list, at its usual height.
        self.up_next = false;
        if to_mini {
            // Snapshot whether Hyprland had this window tiled before `limits()` sends a
            // fixed Min/MaxInnerSize (which auto-floats the window at mini size) without
            // floating the full-sized window prematurely.
            #[cfg(all(target_os = "linux", not(test)))]
            hypr_record_pre_mini();
            self.full_zoom = ctx.zoom_factor();
            self.was_maximized = ctx.input(|i| i.viewport().maximized == Some(true));
            if self.was_maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                step = Step::Unmaximize;
            } else {
                // Note the full window's place at its own zoom before switching zoom.
                self.full = Place::current(ctx).map(|p| (self.full_place(p, frame(ctx)), false));
                if !notch_fade && (self.scale - self.full_zoom).abs() > 0.001 {
                    ctx.set_zoom_factor(self.scale);
                    step = Step::Zoom(self.scale);
                }
            }
        } else {
            // Note the mini player's place at its own zoom before restoring main zoom.
            if !self.notch_style()
                && let Some(p) = Place::current(ctx)
            {
                let p = self.unlifted(ctx, clamp_size(p));
                self.set_place(p);
            }
            self.up_next_lift = None;
            if !notch_fade && (self.full_zoom - ctx.zoom_factor()).abs() > 0.001 {
                ctx.set_zoom_factor(self.full_zoom);
                step = Step::Zoom(self.full_zoom);
            }
        }
        self.switch = Some(Switch { to_mini, step, since: now, from: ctx.content_rect().size() });
        ctx.request_repaint();
    }

    /// Settings › Window › Keep the window on top, for the full window: the mini player has
    /// its own pin. `ON_TOP` stays off, so Show desktop still minimizes the full window.
    pub(super) fn sync_full_level(&mut self, ctx: &egui::Context, on_top: bool, in_tray: bool) {
        // `resize` sets the level both ways, and leaves the full window at the normal one.
        if self.active() || self.switch.is_some() {
            self.full_on_top = false;
            return;
        }
        // X11 window managers forget it for a hidden window: put there again once it's back.
        if in_tray {
            self.full_on_top &= !on_top;
            return;
        }
        if self.full_on_top != on_top {
            self.full_on_top = on_top;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }));
        }
    }

    pub fn set_pinned(&mut self, ctx: &egui::Context, on: bool) {
        self.pinned = on;
        if self.active() && !self.notch_style() {
            set_level(ctx, on);
            #[cfg(all(target_os = "linux", not(test)))]
            hypr_sync_request(true, on);
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn sync_spaces(&mut self, frame: &eframe::Frame) {
        use objc2_app_kit::{NSView, NSWindowCollectionBehavior as Behavior};
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        // Only a mini player kept on top follows every Space; unpinned, it stays on its own.
        let all_spaces = self.showing() && self.pinned && self.all_spaces && !self.notch_style();
        if all_spaces == self.full_spaces.is_some() {
            return;
        }
        let Ok(handle) = frame.window_handle() else { return };
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else { return };
        // SAFETY: the frame lends the main window's view on its UI thread.
        let view = unsafe { appkit.ns_view.cast::<NSView>().as_ref() };
        let Some(window) = view.window() else { return };

        let current = window.collectionBehavior();
        let assignment = Behavior::CanJoinAllSpaces | Behavior::MoveToActiveSpace;
        let spaces = if let Some(saved) = self.full_spaces.take() {
            saved
        } else {
            self.full_spaces = Some(current & assignment);
            Behavior::CanJoinAllSpaces
        };
        let next = (current - assignment) | spaces;
        if next != current {
            window.setCollectionBehavior(next);
        }
    }

    /// While "Show on all desktops" is on, a pinned mini player is a tool window: Windows
    /// keeps one on every desktop, without a taskbar button.
    #[cfg(windows)]
    pub(super) fn sync_spaces(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetForegroundWindow, GetWindowLongW, HWND_TOPMOST, IsIconic,
            IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
            SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow,
            SetWindowLongW, SetWindowPos, ShowWindow,
        };

        let entering = self.on && self.switch.is_none() && self.pinned && self.all_spaces;
        if !entering && self.full_ex_style.is_none() {
            return;
        }
        let Ok(handle) = frame.window_handle() else { return };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
        let hwnd = HWND(win32.hwnd.get() as *mut std::ffi::c_void);

        unsafe {
            if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
                return;
            }
            // The style the window has now, not the one set last: winit sets all of it again
            // when it changes the window (shown from the tray, kept on top or not).
            let current = GetWindowLongW(hwnd, GWL_EXSTYLE);
            if entering && current & TOOL_WINDOW == 0 {
                // A window on another desktop is hidden by the shell (it turned into the mini
                // player as the desktops switched). Made a tool window then, the shell never
                // shows it again: wait until it's on the desktop in view.
                let mut cloaked = 0u32;
                // SAFETY: the app's own window; the attribute is a u32, the size passed.
                let read = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
                if read.is_ok() && cloaked != 0 {
                    ctx.request_repaint_after(Duration::from_millis(500));
                    return;
                }
            }
            let Some(next) = spaces_ex_style(entering, current, &mut self.full_ex_style) else { return };

            // The taskbar and desktops take in the new style when the window is shown again.
            // Hiding it takes the focus away, so a window that had it gets it back.
            let focused = GetForegroundWindow() == hwnd;
            let _ = ShowWindow(hwnd, SW_HIDE);
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
            if entering {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
            } else {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOZORDER
                        | SWP_NOACTIVATE
                        | SWP_FRAMECHANGED
                        | SWP_SHOWWINDOW,
                );
            }
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            if focused {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    /// Take the window over for the notch: hidden, laid over the whole screen once, then
    /// shown at the strip.
    #[cfg(target_os = "macos")]
    fn enter_notch(&mut self, ctx: &egui::Context) -> Option<Vec2> {
        let ppp = ctx.pixels_per_point();
        let geometry = notch::enter(ppp)?;
        notch::reset_hover(ctx);
        self.notch_entered = true;
        self.notch_screen = Some(geometry.screen);
        self.notch_hover = None;
        self.notch_reveal = Some(NotchReveal::WaitGeometry);
        self.shape = None;
        crate::fullscreen::set_window_shape(None);
        notch::set_frame(ppp, geometry.screen);
        Some(geometry.screen.size())
    }

    /// Reveal the window at the start of `logic()` once the clean frame painted in `ui()`
    /// has been swapped to screen by `eframe`.
    #[cfg(target_os = "macos")]
    pub fn reveal_notch_if_ready(&mut self, now: f64, hidden: bool) {
        self.notch_hidden = hidden;
        match self.notch_reveal {
            Some(NotchReveal::ReadyToShow) => {
                self.faded = false;
                self.fade_in = Some(now);
                self.notch_reveal = None;
            }
            Some(NotchReveal::WaitGeometry) if hidden && !self.notch_entered && self.switch.is_none() => {
                self.faded = false;
                notch::set_alpha(1.0);
                self.notch_reveal = None;
            }
            _ => {}
        }
    }

    /// Called at the end of `App::ui()` after the target layout has been painted.
    #[cfg(target_os = "macos")]
    pub fn mark_notch_painted(&mut self, ctx: &egui::Context) {
        if self.notch_reveal != Some(NotchReveal::WaitGeometry) {
            return;
        }
        if self.notch_entered || self.switch.is_none() {
            self.notch_reveal = Some(NotchReveal::ReadyToShow);
            ctx.request_repaint();
        }
    }

    /// The settled notch player: keep the window over the screen and take clicks only
    /// while the pointer is on the painted shape.
    #[cfg(target_os = "macos")]
    fn keep_notch(&mut self, ctx: &egui::Context) {
        if self.notch_hidden || ctx.input(|i| i.viewport().minimized == Some(true)) {
            return;
        }
        let Some(geometry) = notch::geometry(ctx.pixels_per_point()) else { return };
        let changed = self.notch_screen.is_none_or(|prev| {
            (prev.min - geometry.screen.min).length() > 0.5 || (prev.size() - geometry.screen.size()).length() > 0.5
        });
        if changed || !notch::frame_is(ctx.pixels_per_point(), geometry.screen) {
            self.notch_screen = Some(geometry.screen);
            notch::set_frame(ctx.pixels_per_point(), geometry.screen);
        }
        let (over, h) = notch::hover(ctx, &geometry);
        self.notch_hover = Some((ctx.cumulative_pass_nr(), over, h));
        let dragging = ctx.input(|i| i.pointer.any_down());
        notch::set_click_through(!notch::pointer_over(ctx, &geometry, h) && !dragging);
        let moving = h > 0.001 && h < 0.999;
        ctx.request_repaint_after(Duration::from_millis(if moving { 8 } else { 33 }));
    }

    /// Handle toggling the notch setting while already in mini player mode.
    #[cfg(target_os = "macos")]
    fn notch_when_idle(&mut self, ctx: &egui::Context, now: f64) {
        if self.notch_wanted() && self.on {
            if self.notch_entered {
                self.keep_notch(ctx);
            } else {
                let _ = self.enter_notch(ctx);
            }
        } else if self.notch_entered {
            self.leave_notch(ctx, now);
        }
    }

    /// Give the window back and put the strip where it was.
    #[cfg(target_os = "macos")]
    fn leave_notch(&mut self, ctx: &egui::Context, now: f64) {
        if !self.notch_entered {
            return;
        }
        self.notch_entered = false;
        self.notch_screen = None;
        self.notch_hover = None;
        self.notch_reveal = Some(NotchReveal::WaitGeometry);
        notch::restore_hidden();
        self.limits(ctx, true);
        let here = Place::current(ctx);
        let full_frame = frame(ctx);
        let target = match self.place().filter(|p| self.visible(*p, full_frame, pad())) {
            Some(p) => p,
            None => {
                let scale = here.map_or(1.0, |h| h.scale);
                let area = (self.screens.work_area)()
                    .or_else(|| here.map(|h| h.rect_px(full_frame)))
                    .unwrap_or(Rect::from_min_size(Pos2::ZERO, mini_size() * scale));
                corner_place(area, full_frame, scale, ctx.zoom_factor())
            }
        };
        let scale = ctx.input(|i| i.viewport().native_pixels_per_point);
        let step = if scale.is_none_or(|s| (s - target.scale).abs() < 0.01) {
            let size = go_size(target, ctx.zoom_factor(), true);
            notch::set_place_frame(ctx.pixels_per_point(), target, size);
            Step::Settle(Some(size))
        } else {
            self.go(ctx, target, false, true)
        };
        self.switch = Some(Switch { to_mini: true, step, since: now, from: ctx.content_rect().size() });
        ctx.request_repaint();
    }

    /// Once a frame: drive a switch, note the strip's place, keep the size limits right.
    /// `fullscreen`: the app's own full screen, which winit doesn't know of.
    pub fn tick(&mut self, ctx: &egui::Context, now: f64, fullscreen: bool) {
        let scale = ctx.input(|i| i.viewport().native_pixels_per_point);
        let zoom_now = ctx.zoom_factor();
        let zoom_changed = self.last_zoom.is_some_and(|prev| (prev - zoom_now).abs() >= 0.001);
        self.last_zoom = Some(zoom_now);
        self.zoom_changed = zoom_changed;
        // Skip limits/re-anchoring/place-saving while `egui` has overshot the mini scale
        // limits (e.g. holding Ctrl+ at 200% or Ctrl- at 75%) until the clamped zoom takes
        // effect on the next frame.
        let zoom_mismatch = self.on && self.switch.is_none() && (zoom_now - self.scale).abs() >= 0.001;
        let zoomed = !zoom_mismatch && self.limits_scale.is_some_and(|s| s != ctx.pixels_per_point()) && self.switch.is_none() && !self.notch_style();
        // winit keeps the limits in pixels: again after a move to another scale or a zoom.
        if zoomed {
            let new_ppp = ctx.pixels_per_point();
            let new_zoom = zoom_now;
            self.limits(ctx, self.on);
            // Anchor to the nearest screen edge before resizing on a live zoom change.
            if self.on
                && let Some(p) = self.place()
                && (p.zoom - new_zoom).abs() >= 0.001
            {
                let f = if cfg!(target_os = "macos") || pill_now() { Vec2::ZERO } else { frame(ctx) };
                let old_ppp = p.scale * p.zoom;
                let up_next_open = self.up_next && !pill_active() && !video_active();
                if up_next_open {
                    let old_lift_px = self.up_next_lift.map_or(0.0, |l| l.lift * old_ppp);
                    let open_place = Place { y: p.y - old_lift_px, h: self.strip_h(), ..p };
                    let area = self.monitor_area(visible_rect_px(open_place, f, 0.0), open_place.scale);
                    let anchored_open = reanchor_for_zoom(open_place, new_zoom, f, 0.0, area);
                    let anchored_closed = reanchor_for_zoom(p, new_zoom, f, 0.0, area);
                    self.set_place(anchored_closed);
                    let to = place_pos(anchored_open, new_zoom, new_ppp);
                    let new_lift = (anchored_closed.y - anchored_open.y).max(0.0) / new_ppp;
                    self.up_next_lift = (new_lift > 0.5).then_some(UpNextLift { lift: new_lift, at: to, seen: false });
                    if !crate::wayland_window() {
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(to));
                    }
                } else {
                    let (pad_top, pad_bottom) = if self.card && pill_now() {
                        if self.up { (0.0, pad()) } else { (pad(), 0.0) }
                    } else {
                        (pad(), pad())
                    };
                    let area = self.monitor_area(visible_rect_px_pads(p, f, pad_top, pad_bottom), p.scale);
                    let anchored = reanchor_for_zoom_pads(p, new_zoom, f, pad_top, pad_bottom, area);
                    self.set_place(anchored);
                    if !crate::wayland_window() {
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(place_pos(anchored, new_zoom, new_ppp)));
                    }
                }
            }
            // Nor through a zoom: the mini player is asked for its own size again.
            if self.on && pill_now() {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(pill_window(self.card)));
            } else if self.on && video_active() && let Some(p) = self.video_place {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(clamp_size(p).size()));
            } else if self.on && !video_active() && !pill_active() && let Some(p) = self.place {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(clamp_size(p).w, self.strip_h())));
            }
        }
        if self.restored_max.is_some() && self.switch.is_none() && ctx.input(|i| i.viewport().maximized == Some(false)) {
            self.restored_max = None;
        }
        let (minimized, maximized) = ctx.input(|i| (i.viewport().minimized == Some(true), i.viewport().maximized == Some(true)));
        // Win+Up or a drag onto the screen's top edge: the strip has one height.
        if self.showing() && maximized && !minimized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        }
        // Minimized, the platform says no place (and the strip's isn't one maximized).
        // Skip saving and lift checks on any frame where zoom differs from the previous
        // frame's (including clamp-back frames after hitting the limits), since
        // `outer_rect` is still in the previous zoom's points.
        if self.showing() && !zoomed && !zoom_mismatch && !zoom_changed && !minimized && !maximized && !self.notch_style() {
            if let Some(lift) = &mut self.up_next_lift
                && let Some(o) = ctx.input(|i| i.viewport().outer_rect)
            {
                if !moved_since(lift.at, o.min) {
                    lift.seen = true;
                } else if lift.seen {
                    self.up_next_lift = None;
                }
            }
            if let Some(p) = Place::current(ctx).filter(|p| p.w >= width_limits().0 - 1.0) {
                let has_outer_rect = ctx.input(|i| i.viewport().outer_rect.is_some());
                let p = keep_reported_pos(self.unlifted(ctx, clamp_size(p)), has_outer_rect, self.place());
                self.set_place(p);
            }
        }
        // Full screen fills the monitor whatever the zoom: no minimum then.
        let fullscreen = fullscreen || ctx.input(|i| i.viewport().fullscreen == Some(true));
        if !self.on && self.switch.is_none() && !minimized && !fullscreen {
            self.keep_full_place(ctx, maximized);
            if !maximized {
                self.grow_full(ctx, now);
            }
        }
        self.keep_shape(ctx, now, !minimized && !maximized);
        // Whichever way a switch ended, or if none is left, the window is shown again.
        if self.cloaked && self.switch.is_none() {
            self.cloaked = false;
            crate::fullscreen::set_cloaked(false);
        }
        #[cfg(target_os = "macos")]
        if let Some(since) = self.fade_in {
            let t = if theme::anim_off() { 1.0 } else { ((now - since) / notch::FADE_IN_SECS).clamp(0.0, 1.0) };
            notch::set_alpha(f64::from(theme::ease_in_out(t as f32)));
            if t >= 1.0 {
                self.fade_in = None;
            } else {
                ctx.request_repaint();
            }
        }
        #[cfg(target_os = "macos")]
        if self.faded && self.switch.is_none() && self.notch_reveal.is_none() {
            self.faded = false;
            notch::set_alpha(1.0);
        }
        let Some(sw) = &mut self.switch else {
            #[cfg(target_os = "macos")]
            self.notch_when_idle(ctx, now);
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(16));
        let waited = now - sw.since;
        let to_mini = sw.to_mini;
        let next = match sw.step {
            Step::Unmaximize => {
                let down = ctx.input(|i| i.viewport().maximized != Some(true));
                // Its normal place, at once (still at the full window's zoom): closing before
                // the next step still saves it.
                if down {
                    self.full = Place::current(ctx).map(|p| (self.full_place(p, frame(ctx)), true));
                }
                (down || waited > 0.5).then(|| {
                    #[cfg(target_os = "macos")]
                    if self.notch_style() {
                        return Step::FadeOut;
                    }
                    if (self.scale - self.full_zoom).abs() > 0.001 {
                        ctx.set_zoom_factor(self.scale);
                        Step::Zoom(self.scale)
                    } else {
                        Step::Resize
                    }
                })
            }
            #[cfg(target_os = "macos")]
            Step::FadeOut => {
                self.faded = true;
                self.fade_in = None;
                if self.notch_entered {
                    notch::set_click_through(true);
                }
                let t = if theme::anim_off() { 1.0 } else { (waited / notch::FADE_OUT_SECS).clamp(0.0, 1.0) };
                notch::set_alpha(1.0 - f64::from(theme::ease_in_out(t as f32)));
                (t >= 1.0).then(|| {
                    let target_zoom = if to_mini { self.scale } else { self.full_zoom };
                    if (target_zoom - ctx.zoom_factor()).abs() > 0.001 {
                        ctx.set_zoom_factor(target_zoom);
                        Step::Zoom(target_zoom)
                    } else {
                        Step::Resize
                    }
                })
            }
            Step::Zoom(target) => {
                if (ctx.zoom_factor() - target).abs() < 0.001 || waited > 0.2 {
                    sw.from = ctx.content_rect().size();
                    Some(self.resize(ctx, to_mini))
                } else {
                    None
                }
            }
            Step::Resize => Some(self.resize(ctx, to_mini)),
            #[cfg(target_os = "macos")]
            Step::Restore => {
                titlebar::set_mini(false);
                let now_place = Place::current(ctx);
                Some(self.restore_full(ctx, now_place, frame(ctx)))
            }
            Step::Rescale(target) => (scale.is_some_and(|s| (s - target.scale).abs() < 0.01) || waited > 0.6).then(|| {
                self.limits(ctx, to_mini);
                let size = go_size(target, ctx.zoom_factor(), to_mini);
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                Step::Settle(Some(size))
            }),
            Step::Settle(size) => {
                let done = match size {
                    Some(size) => (ctx.content_rect().size() - size).length() < 2.0,
                    None => ctx.input(|i| i.viewport().maximized == Some(true)),
                };
                if done || waited > 0.4 {
                    log::info!("{}: {:?}{}", if to_mini { "mini player" } else { "full window" }, Place::current(ctx), if done { "" } else { " (timed out)" });
                    self.on = to_mini;
                    if !to_mini {
                        self.restored_max = self.full.take().filter(|(_, max)| *max).map(|(p, _)| p);
                    }
                    self.switch = None;
                    self.shown_at = now;
                    // Shown again with the fade-in's first frame; the pill a frame later (the
                    // check above), drawn and clipped by then.
                    if to_mini && pill_now() {
                        ctx.request_repaint();
                    } else if self.cloaked {
                        self.cloaked = false;
                        crate::fullscreen::set_cloaked(false);
                    }
                    return;
                }
                None
            }
        };
        if let (Some(step), Some(sw)) = (next, &mut self.switch) {
            sw.step = step;
            sw.since = now;
        }
    }

    /// Whether a place is (at least partly) on a connected monitor. Test runs live off-screen.
    /// `pad`: the room (points) above what shows in the window, as the pill has.
    fn visible(&self, p: Place, frame: Vec2, pad: f32) -> bool {
        // Its top middle, where it can be grabbed: a sliver on screen isn't enough.
        let r = p.rect_px(frame);
        let grip = Rect::from_center_size(pos2(r.center().x, r.top() + pad * p.scale * p.zoom + 12.0 * p.scale), vec2(r.width().min(120.0 * p.scale), 16.0 * p.scale));
        std::env::var_os("YTM_BACKGROUND").is_some() || (self.screens.on_a_monitor)(grip)
    }

    /// The full window's place to go back to. One below its minimum size (the strip's
    /// own, when a window maximized from the strip is restored down) is never kept: the
    /// default size, fitted to the monitor and centered on it, instead.
    fn full_place(&self, p: Place, frame: Vec2) -> Place {
        if !too_small(p.size()) {
            return p;
        }
        let min = Vec2::from(crate::MIN_SIZE);
        // Test runs stay off-screen, where they are.
        match (self.screens.work_area)().filter(|_| std::env::var_os("YTM_BACKGROUND").is_none()) {
            Some(area) => {
                let room = area.size() / (p.scale * p.zoom) - frame;
                let size = Vec2::from(crate::DEFAULT_SIZE).min(room * 0.9).max(min);
                centered(area, size, frame, p.scale, p.zoom)
            }
            None => Place { w: p.w.max(min.x), h: p.h.max(min.y), ..p },
        }
    }

    /// Once the full window has been below its minimum size, the place to save for it: a
    /// fitted one while it's that small, then wherever it goes.
    fn keep_full_place(&mut self, ctx: &egui::Context, maximized: bool) {
        if maximized {
            if let Some((_, max)) = &mut self.repaired {
                *max = true;
            }
            return;
        }
        if self.repaired.is_none() && !too_small(ctx.content_rect().size()) {
            return;
        }
        self.repaired = Place::current(ctx).map(|p| (self.full_place(p, frame(ctx)), false));
    }

    /// A full window below its minimum size grows to it, kept on its monitor. Windows
    /// doesn't hold a window restored down from maximized to its minimum, so one whose
    /// normal size is the strip's shows the full layout squeezed into it. It waits for the
    /// size to hold a moment: at launch, a saved one too small is already being reset.
    fn grow_full(&mut self, ctx: &egui::Context, now: f64) {
        let size = ctx.content_rect().size();
        if !too_small(size) {
            self.small = None;
            return;
        }
        // Not while Windows moves it (a drag right after restoring down): once let go.
        if moving() {
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        match self.small {
            Some((s, _, true)) if s == size => return,
            Some((s, since, false)) if s == size && now - since >= 0.2 => {}
            held => {
                if held.is_none_or(|(s, ..)| s != size) {
                    self.small = Some((size, now, false));
                }
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
        }
        self.small = Some((size, now, true));
        let target = size.max(Vec2::from(crate::MIN_SIZE));
        log::info!("full window {size:?} is below the minimum size; growing to {target:?}");
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(target));
        // Test runs stay off-screen, where they are.
        if std::env::var_os("YTM_BACKGROUND").is_some() {
            return;
        }
        if let (Some(here), Some(area)) = (Place::current(ctx), (self.screens.work_area)()) {
            let outer = (target + frame(ctx)) * here.scale * here.zoom;
            let at = pos2(here.x, here.y);
            let to = at.min(area.max - outer).max(area.min);
            if to != at {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(to / ctx.pixels_per_point()));
            }
        }
    }

    /// Move and size the window for the new mode; the step to wait in after.
    fn resize(&mut self, ctx: &egui::Context, to_mini: bool) -> Step {
        let now_place = Place::current(ctx);
        let full_frame = frame(ctx);
        let hide_frame = cfg!(target_os = "macos") || pill_now();
        let frame = if to_mini && hide_frame { Vec2::ZERO } else { full_frame };
        #[cfg(target_os = "macos")]
        if self.notch_style() {
            self.notch_reveal = Some(NotchReveal::WaitGeometry);
        }
        #[cfg(target_os = "macos")]
        let notch_left = !to_mini && self.notch_entered;
        #[cfg(target_os = "macos")]
        if notch_left {
            self.notch_entered = false;
            self.notch_screen = None;
            self.notch_hover = None;
            notch::restore_hidden();
        }
        #[cfg(target_os = "macos")]
        if !pill_now() && !self.notch_wanted() {
            titlebar::set_mini(to_mini);
        }
        if pill_now() {
            ctx.send_viewport_cmd(ViewportCommand::Decorations(!to_mini && !titlebar::custom()));
            // Hidden first: the frame comes back at once, the size a frame or two later; and
            // on the way in, the window has the pill's size before it's clipped to the pill.
            self.cloaked = true;
            crate::fullscreen::set_cloaked(true);
            self.shape = None;
            crate::fullscreen::set_window_shape(None);
        }
        if to_mini {
            self.up_next_lift = None;
            if self.full.is_none() {
                self.full = now_place.map(|p| (self.full_place(p, full_frame), self.was_maximized));
            }
            #[cfg(target_os = "macos")]
            if self.notch_wanted()
                && let Some(size) = self.enter_notch(ctx)
            {
                return Step::Settle(Some(size));
            }
            if pill_now()
                && let Some(old_w) = self.saved_pill_w.take()
                && let Some(p) = self.place.as_mut()
            {
                let ppp = p.scale * p.zoom;
                let old_w_px = old_w * ppp;
                let pill_center = pos2(p.x + old_w_px * 0.5, p.y + (PILL_PAD + PILL_HEIGHT * 0.5) * ppp);
                // `work_area` belongs to the full window's monitor: ignore it if the pill was
                // saved on another monitor so it isn't pulled onto the main one.
                let area = (self.screens.work_area)().filter(|a| a.contains(pill_center));
                p.x = adjust_pill_x(p.x, old_w_px, pill_window(false).x * ppp, p.scale, area);
            }
            // If mini scale changed since this place was saved, re-anchor to the nearest edge
            // on the monitor the saved place is on (strip, pill, and picture in picture alike).
            if let Some(p) = self.place()
                && (p.zoom - ctx.zoom_factor()).abs() >= 0.001
            {
                let area = self.monitor_area(visible_rect_px(p, frame, pad()), p.scale);
                let anchored = reanchor_for_zoom(p, ctx.zoom_factor(), frame, pad(), area);
                self.set_place(anchored);
            }
            let target = match (self.place(), now_place) {
                // Test runs stay off-screen, where they are; YTM_MINI_W tries other widths.
                (_, Some(here)) if std::env::var_os("YTM_BACKGROUND").is_some() => {
                    let w = std::env::var("YTM_MINI_W").ok().and_then(|w| w.parse().ok()).unwrap_or(mini_size().x);
                    clamp_size(Place { w, h: mini_size().y, ..here })
                }
                (Some(p), _) if self.visible(p, frame, pad()) => p,
                (_, here) => {
                    let fallback = self.full.map(|(p, _)| p).or(here);
                    let scale = fallback.map_or(1.0, |h| h.scale);
                    // Not Windows: the bottom right of the full window, where the player bar was.
                    // Use `self.full` (recorded before the zoom changed) rather than `now_place`,
                    // which still pairs the full window's old points with the new zoom.
                    let area = (self.screens.work_area)()
                        .or_else(|| fallback.map(|h| h.rect_px(frame)))
                        .unwrap_or(Rect::from_min_size(Pos2::ZERO, SIZE * scale));
                    corner_place(area, frame, scale, ctx.zoom_factor())
                }
            };
            set_level(ctx, self.pinned);
            self.go(ctx, target, false, true)
        } else {
            // `self.place` was already recorded in `toggle` before restoring `full_zoom`.
            self.up_next_lift = None;
            set_level(ctx, false);
            #[cfg(target_os = "macos")]
            if pill_now() {
                // Wait a frame: the decorations the pill took off have to be back, with the
                // title bar under the content, before the window is sized and maximized.
                return Step::Restore;
            }
            #[cfg(target_os = "macos")]
            if notch_left
                && let Some((p, false)) = self.full
                && self.visible(p, frame, 0.0)
                && ctx.input(|i| i.viewport().native_pixels_per_point).is_none_or(|s| (s - p.scale).abs() < 0.01)
            {
                let size = go_size(p, ctx.zoom_factor(), false);
                self.limits(ctx, false);
                notch::set_place_frame(ctx.pixels_per_point(), p, size);
                return Step::Settle(Some(size));
            }
            self.restore_full(ctx, now_place, frame)
        }
    }

    /// The full window's place to go back to, after the strip (or pill) has gone.
    fn restore_full(&mut self, ctx: &egui::Context, now_place: Option<Place>, frame: Vec2) -> Step {
        // Kept until the window has settled: a save meanwhile still writes it.
        match self.full {
            Some((p, max)) if self.visible(p, frame, 0.0) => self.go(ctx, p, max, false),
            // Its monitor is gone: its size, in the middle of the strip's monitor.
            full => {
                let zoom = ctx.zoom_factor();
                let size = full.map_or(Vec2::from(crate::DEFAULT_SIZE), |(p, _)| p.size_at(zoom));
                let max = full.is_some_and(|(_, max)| max);
                match ((self.screens.work_area)(), now_place) {
                    (Some(area), Some(here)) => {
                        // Its new place is the one to save (and restore down to).
                        let target = centered(area, size, frame, here.scale, zoom);
                        self.full = Some((target, max));
                        self.go(ctx, target, max, false)
                    }
                    _ => {
                        self.limits(ctx, false);
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                        Step::Settle(Some(size))
                    }
                }
            }
        }
    }

    /// Move and size the window for `target`. On Windows, move first, then the limits
    /// (changing them can resize the window at once, which could carry it onto another
    /// monitor before the move), then the size. On macOS size first: a full window's old
    /// size at the target's corner can span two displays, and the system then keeps the
    /// small one on the wrong display.
    fn go(&mut self, ctx: &egui::Context, target: Place, maximize: bool, mini: bool) -> Step {
        let zoom = ctx.zoom_factor();
        let pos = place_pos(target, zoom, ctx.pixels_per_point());
        let size = if mini && pill_now() && crate::wayland_window() {
            pill_window(self.card)
        } else {
            go_size(target, zoom, mini)
        };
        let scale = ctx.input(|i| i.viewport().native_pixels_per_point);
        #[cfg(target_os = "macos")]
        {
            self.limits(ctx, mini);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            if scale.is_some_and(|s| (s - target.scale).abs() >= 0.01) && !maximize {
                // Points mean another size there: wait for the move to land.
                return Step::Rescale(target);
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            self.limits(ctx, mini);
            if scale.is_some_and(|s| (s - target.scale).abs() >= 0.01) && !maximize {
                // Points mean another size there: wait for the move to land.
                return Step::Rescale(target);
            }
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            // A window manager that keeps windows on screen places the full window, which
            // has no room to move, before it shrinks: the pill lands near the top left.
            // Asking for its corner again once it is pill-sized puts it back (#1202).
            #[cfg(target_os = "linux")]
            if mini {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            }
        }
        if maximize {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            return Step::Settle(None);
        }
        Step::Settle(Some(size))
    }

    /// The window's size limits for a mode. Shrinking sets them first, so the full
    /// window's minimum doesn't hold the strip up.
    fn limits(&mut self, ctx: &egui::Context, mini: bool) {
        if mini && video_active() {
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(VIDEO_MIN));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(VIDEO_MAX));
        } else if mini && pill_active() {
            let size = pill_window(self.card);
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(size));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(size));
        } else if mini {
            let ((min, max), h) = (width_limits(), self.strip_h());
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(min, h)));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(vec2(max, h)));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(Vec2::INFINITY));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::from(crate::MIN_SIZE)));
        }
        #[cfg(all(target_os = "linux", not(test)))]
        hypr_sync_request(mini, mini && self.pinned);
        self.limits_scale = Some(ctx.pixels_per_point());
    }
}

/// Route wheel scrolling over the mini player to volume, seek, or cover-only volume (while
/// swipe owns two-finger gestures). `exclude` keeps dedicated volume controls (strip speaker,
/// card volume slider) out of the seek hover area so scrolling on them still changes volume.
fn mini_scroll_target(app: &mut App, ui: &Ui, area: Rect, art: Rect, round: bool, exclude: Option<Rect>) {
    if egui::Popup::is_any_open(ui.ctx()) {
        app.volume_wheel.cover(ui, art, round);
        return;
    }
    match app.mini.scroll_action.effective() {
        ScrollAction::Volume => app.volume_wheel.cover(ui, area, false),
        ScrollAction::Seek => {
            let over_excluded = exclude.is_some_and(|ex| ui.ctx().input(|i| i.pointer.hover_pos()).is_some_and(|p| ex.contains(p)));
            if !over_excluded {
                app.seek_wheel.hover_rect(ui, area);
            }
        }
        ScrollAction::Swipe => app.volume_wheel.cover(ui, art, round),
    }
}

/// The same song can get better metadata without a new playback generation.
fn display_text<'a>(track: Option<&'a crate::model::Track>, buf: &'a mut String) -> (&'a str, &'a str) {
    let Some(track) = track else { return (crate::tr!("player-nothing-playing"), "") };
    let artists = match track.artists.as_slice() {
        [] => "",
        [only] => &only.name,
        [first, rest @ ..] => {
            buf.clear();
            buf.push_str(&first.name);
            for artist in rest {
                buf.push_str(", ");
                buf.push_str(&artist.name);
            }
            buf.as_str()
        }
    };
    (&track.title, artists)
}

/// The strip: cover, title and artists, rating and playback controls, a seek
/// line along the bottom, and Up next / pin / full window / close at the top right.
pub fn strip(app: &mut App, ui: &mut Ui, now: f64) {
    let ctx = ui.ctx().clone();
    let full = ctx.content_rect();
    // The strip keeps its height; an open Up next list sits below it.
    let r = Rect::from_min_size(full.min, vec2(full.width(), full.height().min(SIZE.y)));
    // Its background moves the window; a double-click goes back to the full window.
    if titlebar::drag_strip(ui, r, "mini").double_clicked() {
        app.actions.push(Action::Mini(false));
    }
    ui.painter().rect_filled(full, 0.0, theme::panel(0.18));

    let track = app.current().cloned();
    let pad = 12.0;
    let art = Rect::from_min_size(r.min + Vec2::splat(pad), Vec2::splat(r.height() - 2.0 * pad - 4.0));
    match &track {
        Some(t) => cover(ui, "mini-bar", art, t, theme::thumb_radius() + 1.0),
        None => {
            ui.painter().rect_filled(art, theme::thumb_radius() + 1.0, theme::glass_panel(0.08));
            icon_at(ui, art.center(), icon::MUSIC, 28.0, theme::text_faint());
        }
    }
    // The wheel over the mini player follows the configured scroll action (registered below
    // once the speaker button rect is known so scrolling on it still adjusts volume).

    // Leave the title the full row until the window controls appear.
    let scope = ui.scope_id();
    // By a key, not the label: the pin's changes, and its focus has to stay.
    let btn_id = move |key: &str| scope.with(("mini-btn", key));
    let focused = ctx.memory(|m| m.focused()).is_some_and(|f| ["close", "full", "pin", "up-next"].iter().any(|k| btn_id(k) == f));
    let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p));
    let reveal = theme::anim_bool(&ctx, "mini-btns", over || focused, 0.15);
    let count = if own_close_button() { 4.0 } else { 3.0 };

    // Title and artists.
    let x0 = art.right() + 12.0;
    let x1 = r.right() - 10.0;
    let text_w = (x1 - x0).max(20.0);
    let title_w = if cfg!(target_os = "macos") && reveal > 0.0 { text_w - 30.0 * count } else { text_w };
    // The quality pill beside the name comes out of its width (Settings › Appearance).
    let pill_w = track.as_ref().and_then(|t| super::nowplaying::quality_badge_width(app, ui, t)).map_or(0.0, |w| w + 6.0);
    let (title, artists) = display_text(track.as_ref(), &mut app.mini.artist_buf);
    let explicit = track.as_ref().is_some_and(|t| t.explicit);
    let tr = super::widgets::title_at(ui, pos2(x0, art.top() + 1.0), title, explicit, theme::semibold(14.5), theme::text(), (title_w - pill_w).max(10.0));
    if let Some(t) = &track {
        named(ui.interact(tr, ui.scope_id().with("mini-title"), Sense::hover()), &super::widgets::song_name(&t.title, t.explicit)).on_hover_text(&t.title);
    }
    text_at(ui, pos2(x0, art.top() + 22.0), artists, theme::regular(12.5), theme::text_dim(), text_w);
    if pill_w > 0.0 && let Some(t) = &track {
        super::nowplaying::quality_badge_at(app, ui, pos2(tr.right() + 6.0, tr.center().y - 12.0), t, false);
    }

    if !cfg!(target_os = "macos") {
        let backdrop = Rect::from_min_max(pos2(r.right() - 6.0 - 30.0 * count - 2.0, r.top() + 2.0), pos2(r.right() - 2.0, r.top() + 38.0));
        // Opaque, so the title under it fades out instead of showing through.
        let pill = theme::lerp_color(super::shell::base_color(app), if theme::light() { Color32::WHITE } else { Color32::BLACK }, 0.55);
        ui.painter().rect_filled(backdrop, 9.0, pill.gamma_multiply(reveal));
    }
    let mut bx = r.right() - 6.0;
    let mut top_btn = |ui: &mut Ui, glyph: char, key: &str, name: &str, close: bool, on: bool| -> bool {
        let b = Rect::from_min_size(pos2(bx - 28.0, r.top() + 6.0), Vec2::splat(28.0));
        bx -= 30.0;
        let resp = ui.interact(b, btn_id(key), Sense::click());
        let resp = named(resp, name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let down = resp.is_pointer_button_down_on();
        let fg = if cfg!(target_os = "macos") {
            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || resp.has_focus(), 0.12);
            theme::text().gamma_multiply(0.84 + 0.16 * h)
        } else {
            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
            if h > 0.0 {
                let fill = if close { Color32::from_rgb(0xC4, 0x2B, 0x1C).gamma_multiply(h) } else { theme::glass(if down { 0.16 } else { 0.10 } * h) };
                ui.painter().rect_filled(b, 6.0, fill.gamma_multiply(reveal));
            }
            let idle = if on { theme::text() } else { theme::text_dim() };
            theme::lerp_color(idle, if close { Color32::WHITE } else { theme::text() }, h)
        };
        icon_at(ui, b.center(), glyph, if down { 13.0 } else { 14.0 }, fg.gamma_multiply(reveal));
        if resp.has_focus() {
            ui.painter().rect_stroke(b.shrink(1.0), 6.0, egui::Stroke::new(1.5, theme::text()), egui::StrokeKind::Inside);
        }
        // Not while still hidden: a quick click there was meant for the strip.
        resp.clicked() && (reveal > 0.5 || resp.has_focus())
    };
    // The system's frame has its own close button.
    if own_close_button() && top_btn(ui, icon::X, "close", crate::tr!("ui-close"), true, false) {
        close_window(app, &ctx);
    }
    if top_btn(ui, icon::MAXIMIZE_2, "full", &crate::tr!("player-with-shortcut", action = crate::tr!("player-full-window"), key = "Ctrl+M"), false, false) {
        app.actions.push(Action::Mini(false));
    }
    let pinned = app.mini.pinned;
    if top_btn(ui, if pinned { icon::PIN } else { icon::PIN_OFF }, "pin", if pinned { crate::tr!("ui-unpin-window") } else { crate::tr!("settings-keep-on-top") }, false, pinned) {
        app.mini.set_pinned(&ctx, !pinned);
    }
    let up_next = app.mini.up_next;
    if top_btn(ui, icon::LIST_MUSIC, "up-next", crate::tr!("ui-up-next"), false, up_next) {
        app.mini.set_up_next(&ctx, !up_next);
    }

    // One group, centred under the text: like, dislike, previous, play, next, volume.
    let cy = art.bottom() - 17.0;
    let show_dislike = app.rating_settings.player_button;
    let gap = if show_dislike { 36.0 } else { 44.0 };
    let cx = (x0 + x1) / 2.0 + if show_dislike { gap / 2.0 } else { 0.0 };
    let enabled = track.is_some();
    let small = |ui: &mut Ui, c: Pos2, glyph: char, name: &str| -> bool {
        let b = Rect::from_center_size(c, Vec2::splat(34.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(b));
        widgets::icon_button(&mut child, glyph, 18.0, name, false).clicked()
    };
    if small(ui, pos2(cx - gap, cy), icon::SKIP_BACK, crate::tr!("ui-previous")) && enabled {
        app.prev();
    }
    if small(ui, pos2(cx + gap, cy), icon::SKIP_FORWARD, crate::tr!("ui-next")) && enabled {
        app.next();
    }
    let playing = app.playing();
    let pr = Rect::from_center_size(pos2(cx, cy), Vec2::splat(36.0));
    let presp = named(ui.interact(pr, ui.scope_id().with("mini-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") }).on_hover_cursor(egui::CursorIcon::PointingHand);
    let ph = theme::anim_bool(&ctx, presp.id.with("h"), presp.hovered(), 0.15);
    let scale = if presp.is_pointer_button_down_on() { 0.92 } else { 1.0 + 0.05 * ph };
    let c = pr.center();
    ui.painter().circle_filled(c, 18.0 * scale, if theme::light() { theme::text() } else { Color32::WHITE });
    play_glyph(app, ui, c, 1.0, theme::on_text(), now);
    if presp.clicked() && enabled {
        app.toggle();
    }

    if let Some(t) = &track {
        // What's heard, like Now playing's menu: a song version standing in for the music video.
        let t = &app.playing_track().cloned().unwrap_or_else(|| t.clone());
        let liked = app.heard_liked();
        let lpos = pos2(cx - gap * if show_dislike { 3.0 } else { 2.0 }, cy);
        let lresp = ui.interact(Rect::from_center_size(lpos, Vec2::splat(32.0)), ui.scope_id().with(("mini-like", &t.id, app.generation)), Sense::click());
        let name = if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") };
        let lresp = named(lresp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let gesture = super::ratings::like_gesture(ui, &lresp, (), liked, None);
        super::ratings::likes_tip(&lresp, &t.id, None, gesture.hint);
        let lh = theme::anim_bool(&ctx, lresp.id.with("h"), lresp.hovered(), 0.15);
        let pop = theme::anim_bool(&ctx, ("liked", &t.id), liked, 0.3);
        ui.painter().circle_filled(lpos, 16.0, theme::glass(0.1 * lh));
        let size = RATING_ICON_SIZE * (1.0 + 0.25 * (pop * std::f32::consts::PI).sin());
        let outline = theme::lerp_color(theme::lerp_color(theme::text_dim(), theme::text(), lh), theme::RED, pop);
        super::ratings::unlike_heart(ui, lpos, size, pop, outline, theme::RED, gesture.progress);
        if gesture.hint {
            super::ratings::unlike_hint(ui, &lresp);
        }
        if gesture.activate && let Some(action) = app.heard_like_action(!liked) {
            app.actions.push(action);
        }
        if show_dislike {
            let rect = Rect::from_center_size(pos2(cx - 2.0 * gap, cy), Vec2::splat(34.0));
            super::ratings::player_button(app, ui, rect, t, RATING_ICON_SIZE, true);
        }
    }

    // Volume: click to mute, scroll to change.
    let vol = app.audio.volume();
    let vpos = pos2(cx + 2.0 * gap, cy);
    let vresp = ui.interact(Rect::from_center_size(vpos, Vec2::splat(32.0)), ui.scope_id().with("mini-vol"), Sense::click());
    let pct = crate::tr!("player-volume-level", percent = (vol * 100.0).round());
    let vresp = named(vresp, crate::tr!("ui-mute")).on_hover_text(pct).on_hover_cursor(egui::CursorIcon::PointingHand);
    let vh = theme::anim_bool(&ctx, vresp.id.with("h"), vresp.hovered(), 0.15);
    ui.painter().circle_filled(vpos, 16.0, theme::glass(0.1 * vh));
    let vglyph = if vol == 0.0 { icon::VOLUME_X } else if vol < 0.5 { icon::VOLUME_1 } else { icon::VOLUME_2 };
    icon_at(ui, vpos, vglyph, 17.0, theme::lerp_color(theme::text_dim(), theme::text(), vh));
    if vresp.hovered() {
        let scroll = super::autoscroll::wheel_y(ui);
        if scroll != 0.0 {
            app.audio.set_volume((vol + scroll * app.volume_per_px()).clamp(0.0, 1.0));
        }
    }
    if vresp.clicked() {
        toggle_mute(app, ui);
    }
    mini_scroll_target(app, ui, r, art, false, Some(vresp.rect));

    seek_line(app, ui, r, track.as_ref());
    if app.mini.up_next && full.height() > r.height() {
        up_next_list(app, ui, Rect::from_min_max(pos2(full.left(), r.bottom()), full.max), false);
    }
}

/// The strip's Up next: the songs after the current one, or the queue from its start when
/// none is current. A click plays that song.
fn up_next_list(app: &mut App, ui: &mut Ui, area: Rect, notch: bool) {
    let start = app.queue.index.map_or(0, |i| i + 1);
    let len = app.queue.entries.len();
    // Another song, or a queue replaced or reshuffled: back to the top, where the next
    // song shows. Noted while the list is empty too, so what follows starts at the top.
    let entries = &app.queue.entries;
    let key = up_next_key(app.queue.index, len, |i| entries.get(i).map(|e| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        e.track.id.hash(&mut h);
        h.finish()
    }));
    let key_id = ui.scope_id().with("mini-up-next-key");
    let moved = ui.ctx().data_mut(|d| {
        let was = d.get_temp::<u64>(key_id);
        d.insert_temp(key_id, key);
        was.is_some_and(|was| was != key)
    });
    let ink = if notch { Color32::WHITE } else { theme::text() };
    let dim = if notch { Color32::from_rgb(0xA0, 0xA0, 0xA0) } else { theme::text_dim() };
    let hover_bg = if notch { Color32::from_white_alpha(26) } else { theme::glass(0.08) };
    if start >= len {
        text_at(ui, area.min + vec2(14.0, 12.0), crate::tr!("ui-empty-queue"), theme::regular(12.5), dim, area.width() - 28.0);
        return;
    }
    let mut list = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(if notch { 0.0 } else { 6.0 })));
    list.spacing_mut().item_spacing.y = 0.0;
    let mut jump = None;
    // The notch's rows each carry a song menu: collected while drawing, shown after.
    let mut menus = Vec::new();
    let mut scroll = egui::ScrollArea::vertical().id_salt(if notch { "notch-up-next" } else { "mini-up-next" }).auto_shrink(false);
    if moved {
        scroll = scroll.vertical_scroll_offset(0.0);
    }
    // Only the rows in sight are drawn, however long the queue.
    scroll.show_rows(&mut list, UP_NEXT_ROW, len - start, |ui, rows| {
        for i in rows.map(|r| r + start) {
            let t = &app.queue.entries[i].track;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), UP_NEXT_ROW), Sense::click());
            let resp = named(resp, &super::widgets::song_name(&t.title, t.explicit)).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, hover_bg);
            }
            let art = Rect::from_min_size(rect.min + Vec2::splat(4.0), Vec2::splat(UP_NEXT_ROW - 8.0));
            widgets::paint_song_cover(ui, art, t, theme::thumb_radius());
            let button_room = if notch { 36.0 } else { 0.0 };
            let (x, w) = (art.right() + 10.0, rect.right() - art.right() - 16.0 - button_room);
            let artists = t.artist_line();
            text_at(ui, pos2(x, rect.top() + 4.0), &t.title, theme::semibold(12.5), ink, w);
            text_at(ui, pos2(x, rect.top() + 21.0), &artists, theme::regular(11.5), dim, w);
            if notch {
                let hit = Rect::from_min_max(pos2(rect.right() - 36.0, rect.top()), rect.max);
                let button = named(ui.interact(hit, ui.scope_id().with(("notch-queue-menu", i, &t.id)), Sense::click()), crate::tr!("ui-song-options"))
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let h = theme::anim_bool(ui.ctx(), button.id.with("h"), button.hovered(), 0.12);
                ui.painter().circle_filled(hit.center(), 14.0, Color32::from_white_alpha((26.0 * h) as u8));
                icon_at(ui, hit.center(), icon::ELLIPSIS_VERTICAL, 16.0, Color32::WHITE.gamma_multiply(0.7 + 0.3 * h));
                menus.push((button, i, t.clone(), app.queue.entries[i].row.clone()));
            }
            if resp.clicked() && !menus.last().is_some_and(|(b, ..)| b.clicked()) {
                jump = Some(i);
            }
        }
    });
    // The same menu and actions as the queue in the full window.
    for (button, index, track, row) in menus {
        let liked = app.ratings.is_liked(super::ratings::rating_id(&track), &app.liked);
        let remove = row.filter(|r| app.own_row(r).is_some()).map(widgets::RemoveFrom::Queued);
        let mut actions = Vec::new();
        widgets::menu_popup(&button).align(egui::RectAlign::BOTTOM_END).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            widgets::song_menu(ui, &track, None, liked, remove.as_ref(), Some(index), &mut actions);
        });
        for action in actions {
            if matches!(action, Action::Open(_)) {
                app.actions.push(Action::Mini(false));
            }
            app.actions.push(action);
        }
    }
    if let Some(i) = jump {
        app.actions.push(Action::QueueJump(i));
    }
}

/// What's on the play button, `k` times the strip's size: play, pause or a spinner.
fn play_glyph(app: &App, ui: &Ui, c: Pos2, k: f32, glyph: Color32, now: f64) {
    let morph = theme::anim_bool(ui.ctx(), "mini-play-morph", app.playing() || app.buffering, 0.18);
    if app.buffering {
        let a = now as f32 * 6.0;
        let pts = (0..20).map(|i| c + vec2((a + i as f32 * 0.22).cos(), (a + i as f32 * 0.22).sin()) * 7.0 * k).collect();
        ui.painter().add(egui::Shape::Path(egui::epaint::PathShape::line(pts, egui::epaint::PathStroke::new(2.0, glyph))));
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    } else if morph > 0.5 {
        widgets::pause_bars(ui, c, 6.5 * k * (2.0 * morph - 1.0).max(0.4), glyph);
    } else {
        widgets::play_triangle(ui, c, 7.0 * k * (1.0 - 2.0 * morph).max(0.4), glyph);
    }
}

/// The pill: cover in a progress ring, title and artists; pointing at it slides out
/// previous, play, next, the card's button and close. Drag to move, double-click for the
/// full window. The card grows out of it with more of the song and its controls.
pub fn pill(app: &mut App, ui: &mut Ui, frame: &eframe::Frame, now: f64) {
    let ctx = ui.ctx().clone();
    let r = ctx.content_rect();
    // Escape with the card's menu open closes just the menu.
    if app.mini.card && ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(&ctx) {
        app.mini.set_card(&ctx, false);
    }
    let card_on = app.mini.card;
    // A seek dragged in the card ends with it; the arrow keys' (`seek_wheel`) goes on.
    if !card_on && !app.seek_wheel.seeking() {
        app.seek_drag = None;
    }
    // Back from the full window: no card half-shrunk from when it was left.
    if app.mini.shape.is_none() {
        ctx.animate_bool_with_time(egui::Id::unique("pill-card"), card_on, 0.0);
    }
    let grow = if crate::wayland_window() {
        if card_on && r.height() > PILL_HEIGHT + 20.0 { 1.0 } else { 0.0 }
    } else {
        theme::anim_bool(&ctx, "pill-card", card_on, 0.3).clamp(0.0, 1.0)
    };
    let alignment = swipe::pill_alignment(&ctx, frame);
    let width_id = egui::Id::unique("pill-width");
    let was = ctx.data(|d| d.get_temp::<f32>(width_id)).unwrap_or(PILL_REST);
    let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| pill_rect(r, was, alignment).contains(p));
    // The keyboard opens it too, or Tab would land on buttons nobody can see.
    let focused = ctx.memory(|m| m.focused()).is_some_and(|f| ["prev", "play", "next", "lyrics", "card", "close"].iter().any(|k| pill_btn(k) == f));
    let active = over || focused || card_on;
    // A toast takes the text's place, with the pill opened for the room, until it's pointed at.
    let toast = app.toast.as_ref().filter(|_| !active).map(|(msg, _)| msg.clone());
    if app.toast.is_some() {
        ctx.request_repaint_after(Duration::from_millis(500));
    }
    // Lyrics mode can keep the pill at its open width even while the pointer is away; the
    // controls still only slide out on hover.
    let extended = app.mini.lyrics && app.mini.pill_extended;
    // Unison's credit opens it too, so the submitter's name fits.
    let credit = app.mini.lyrics && pill_credit(app).is_some();
    let open = theme::anim_bool(&ctx, "pill-open", active || toast.is_some() || extended || credit, 0.18);
    let reveal = theme::anim_bool(&ctx, "pill-buttons", active, 0.18);
    let width = egui::lerp(PILL_REST..=pill_open(), open);
    ctx.data_mut(|d| d.insert_temp(width_id, width));
    let (small, card) = (pill_rect(r, width, alignment), card_rect(r, app.mini.up, alignment));
    let rect = Rect::from_min_max(small.min.lerp(card.min, grow), small.max.lerp(card.max, grow));
    let radius = egui::lerp(PILL_HEIGHT / 2.0..=CARD_RADIUS, grow);
    app.mini.shape_to(&ctx, rect, radius);

    // Only once it has settled: a quick second click on More or Less mustn't land on what's
    // fading in under the pointer, nor count as a double-click on the background. Opening
    // upwards, the volume slider grows under where More was: it waits out a slow
    // double-click (Windows allows half a second) too.
    let wait = app.mini.card_at + 0.5 - ctx.input(|i| i.time);
    if app.mini.card && wait > 0.0 {
        ctx.request_repaint_after(Duration::from_secs_f64(wait));
    }
    let settled = if grow < 0.5 { grow <= 0.0 } else { app.mini.card && grow >= 0.99 && wait <= 0.0 };
    let mut back = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if !settled {
        back.disable();
    }
    let drag = titlebar::drag_strip(&back, rect, "mini");
    let name = app.current().map_or_else(|| crate::tr!("player-nothing-playing").to_owned(), |t| widgets::song_name(&t.title, t.explicit).into_owned());
    if named(drag, &name).double_clicked() {
        app.actions.push(Action::Mini(false));
    }
    // See-through as far as the pill's opacity has it; the text, covers and buttons stay
    // solid. A card with its cover behind is solid, turning so in the first half of its
    // opening, before the cover comes in: the cover's layers made see-through one by one
    // would add up to more than that opacity, and while a new song's cover loads there's
    // nothing in it.
    let see_through = app.mini.pill_opacity / 100.0;
    let solid = if app.mini.cover_bg && app.mini.cover_opacity > 0.0 && app.current().is_some() { egui::lerp(see_through..=1.0, (grow * 2.0).min(1.0)) } else { see_through };
    ui.painter().rect_filled(rect, radius, super::shell::base_color(app).gamma_multiply(solid));
    // The cover, full-bleed under everything the card draws: cropped to fill, dimmed the
    // theme's way so the normal lyrics and controls keep their colours over it. The blur
    // index blends the sharp cover with the app's blurred cover art.
    if app.mini.cover_bg && grow > 0.5 {
        // Use the still cover behind the card. The blur slider blends two layers at
        // paint time, so all its positions share the same blurred texture.
        let covered = app.art_key.as_deref().filter(|id| Some(*id) == app.current_id()).zip(app.track_art.as_ref());
        match covered {
            Some((id, art)) if app.mini.cover_tex.as_ref().is_none_or(|(key, _)| key != id) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([crate::art::SIZE as usize; 2], &art.rgba);
                let tex = ui.ctx().load_texture("mini-cover-blur", image, egui::TextureOptions::LINEAR);
                app.mini.cover_tex = Some((id.to_owned(), tex));
            }
            None => app.mini.cover_changed(),
            _ => {}
        };
        if let Some(t) = app.current() {
            let fade = ((grow - 0.5) * 2.0).clamp(0.0, 1.0);
            let alpha = (app.mini.cover_opacity / 100.0).clamp(0.0, 1.0) * fade;
            let blur = (app.mini.cover_blur / 10.0).clamp(0.0, 1.0);
            if alpha > 0.001 {
                let mut art = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                art.set_clip_rect(rect.intersect(ui.clip_rect()));
                let tint = if theme::light() { Color32::from_gray(224) } else { Color32::from_gray(140) };
                if let Some((_, tex)) = &app.mini.cover_tex {
                    // The 64×64 backdrop art, cropped to the card's shape like the cover.
                    let aspect = rect.width() / rect.height().max(1.0);
                    let size = if aspect >= 1.0 { vec2(1.0, 1.0 / aspect) } else { vec2(aspect, 1.0) };
                    let uv = Rect::from_center_size(pos2(0.5, 0.5), size);
                    egui::Image::from_texture(tex).uv(uv).corner_radius(radius).tint(tint).paint_at(&art, rect);
                }
                // The sharp cover over it: at blur 0 it covers the blurred layer whole;
                // higher indices let more of the blur through.
                let sharp = if app.mini.cover_tex.is_some() { 1.0 - blur } else { 1.0 };
                if sharp > 0.001 {
                    widgets::paint_song_cover_fill_rounded(&art, rect, radius, t, tint.gamma_multiply(sharp));
                }
                let scrim = if theme::light() { theme::with_alpha(Color32::WHITE, 0.5) } else { theme::shade(0.3) };
                ui.painter().rect_filled(rect, radius, scrim);
                // Fade the whole backdrop (art and scrim) into the card's own colour, so
                // the opacity is the share of the art in the final background.
                ui.painter().rect_filled(rect, radius, super::shell::base_color(app).gamma_multiply(1.0 - alpha));
            }
        }
    }
    let px = 1.0 / ctx.pixels_per_point();
    ui.painter().rect_stroke(rect, radius, egui::Stroke::new(px, theme::glass(0.18)), egui::StrokeKind::Inside);

    // One fades out before the other fades in, inside the shape as it grows.
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    inside.set_clip_rect(rect.intersect(ui.clip_rect()));
    // Disabled without dimming: the fade is enough.
    if !settled {
        inside.visuals_mut().disabled_alpha = 1.0;
        inside.disable();
    }
    if grow < 0.5 {
        inside.multiply_opacity(1.0 - grow * 2.0);
        pill_row(app, &mut inside, small, reveal, toast, now, false, active);
    } else {
        inside.multiply_opacity(grow * 2.0 - 1.0);
        card_body(app, &mut inside, card, now);
        card_right_click(app, &inside, card);
    }
}

/// A pill button's id, the same wherever it's asked for (the pill's focus check, its row).
fn pill_btn(key: &str) -> egui::Id {
    egui::Id::unique(("pill-btn", key))
}

/// What's in the pill: the cover in a progress ring, title and artists or a toast, and the
/// buttons that slide out. `in_card`: the same row sits at the bottom of the card's lyrics.
#[allow(clippy::too_many_arguments)]
fn pill_row(app: &mut App, ui: &mut Ui, rect: Rect, reveal: f32, toast: Option<String>, now: f64, in_card: bool, active: bool) {
    let ctx = ui.ctx().clone();
    // The cover, with how far the song has got around it.
    let track = app.current();
    let enabled = track.is_some();
    let c = pos2(rect.left() + 27.0, rect.center().y);
    let status = app.audio.status.clone();
    let live_stream = app.is_live();
    let total = song_length(app, track);
    let pos = if live_stream {
        status.position_smooth().as_secs_f32()
    } else {
        app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0))
    };
    let frac = if total > 0.0 { (pos / total).clamp(0.0, 1.0) } else { 0.0 };
    ui.painter().circle_stroke(c, 18.5, egui::Stroke::new(2.0, theme::glass(0.2)));
    if frac > 0.0 {
        let steps = ((frac * 64.0).ceil() as usize).max(2);
        let pts = (0..=steps).map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac * i as f32 / steps as f32;
            c + vec2(a.cos(), a.sin()) * 18.5
        });
        ui.painter().add(egui::Shape::Path(egui::epaint::PathShape::line(pts.collect(), egui::epaint::PathStroke::new(2.0, app.accent_color()))));
    }
    let art = Rect::from_center_size(c, Vec2::splat(32.0));
    match track {
        Some(t) => cover(ui, "mini-round", art, t, 16.0),
        None => {
            ui.painter().rect_filled(art, 16.0, theme::glass_panel(0.08));
            icon_at(ui, c, icon::MUSIC, 15.0, theme::text_faint());
        }
    }
    mini_scroll_target(app, ui, rect, art, true, None);

    // Title and artists, making room for the buttons as they slide out. The collapsed
    // pill's mic takes one more button's room there; the card's bottom capsule only keeps
    // prev / play / next (collapse and close live in the card header) so titles have room.
    let shift = if card_available() { 26.0 } else { 0.0 };
    let extra = if in_card { 0.0 } else { 26.0 };
    let controls_w = if in_card { 112.0 } else { 126.0 + shift + extra };
    let x0 = c.x + 30.0;
    let text_w = (rect.right() - 14.0 - controls_w * reveal - x0).max(10.0);
    let cy = rect.center().y;
    // While wheel-seeking, show the live target timestamp in place of lyrics/title.
    let seek_readout = (!live_stream && total > 0.0 && app.seek_wheel.seeking())
        .then(|| format!("{} / {}", fmt_time(pos as u32), fmt_time(total as u32)));
    let toast = seek_readout.or(toast);
    // The pill's lyric line: Lucid's look whatever theme the app uses, opening when the
    // lyrics are on and the pointer is away while the title and artists slide up out of it.
    let lyrics_on = app.mini.lyrics && !in_card;
    // Unison's credit takes the title's place once the lyrics are sung, pointer or not.
    let credit = if lyrics_on { pill_credit(app) } else { None };
    let lyrics_show = lyrics_on && !active && toast.is_none() && app.mini.pill_lyric_live && credit.is_none();
    let lyrics_k = theme::anim_bool(&ctx, "pill-lyrics", lyrics_show, 0.22).clamp(0.0, 1.0);
    // With the wide lyrics pill the line gets the extended text area even at rest.
    let lyric_rest = if lyrics_on && app.mini.pill_extended { pill_open() } else { PILL_REST };
    let lyric_area = Rect::from_min_max(pos2(rect.right() - lyric_rest + 57.0, rect.top() + 1.0), pos2(rect.right() - 14.0, rect.bottom() - 1.0));
    // Fade lyrics out before the hover controls appear, and clip them clear of the
    // controls zone so lyrics text never overlaps the buttons during hover transitions.
    let lyrics_alpha = (lyrics_k * (1.0 - reveal).powi(2)).clamp(0.0, 1.0);
    let lyric_clip = Rect::from_min_max(
        lyric_area.min,
        pos2((rect.right() - 14.0 - (126.0 + shift + extra) * reveal).max(lyric_area.left()), lyric_area.max.y),
    );
    if lyrics_on && toast.is_none() && credit.is_none() && (lyrics_alpha > 0.001 || !active) {
        let shifted = lyric_area.translate(vec2(0.0, (1.0 - lyrics_k) * 18.0));
        let mut lyric_ui = ui.new_child(egui::UiBuilder::new().max_rect(lyric_area));
        lyric_ui.set_clip_rect(lyric_clip);
        lyric_ui.multiply_opacity(lyrics_alpha);
        pill_lyrics(app, &mut lyric_ui, shifted, lyric_clip, now);
    }
    let controls_alpha = if lyrics_on { ((reveal - 0.25) / 0.75).clamp(0.0, 1.0) } else { reveal };
    let details_k = 1.0 - lyrics_k;
    if let Some(msg) = toast {
        let g = ui.painter().layout(msg, theme::semibold(13.0), theme::text(), text_w);
        ui.painter().galley(pos2(x0, cy - g.size().y / 2.0), g, theme::text());
    } else if details_k > 0.001 {
        let mut detail_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        detail_ui.multiply_opacity(details_k);
        let dy = -lyrics_k * 18.0;
        if let Some(c) = &credit {
            let links = super::karaoke::unison_parts(c).into_iter().filter_map(|(text, url)| Some((text, url?)));
            for ((text, url), (y, font, color)) in links.zip([(cy - 17.0, theme::semibold(13.0), theme::text()), (cy + 2.0, theme::regular(11.5), theme::text_dim())]) {
                credit_link(&detail_ui, pos2(x0, y + dy), &text, &url, font, color, text_w);
            }
        } else {
            let track = app.queue.current();
            let (title, artists) = display_text(track, &mut app.mini.artist_buf);
            let explicit = track.is_some_and(|t| t.explicit);
            widgets::title_at(&detail_ui, pos2(x0, cy - 17.0 + dy), title, explicit, theme::semibold(13.0), theme::text(), text_w);
            text_at(&detail_ui, pos2(x0, cy + 2.0 + dy), artists, theme::regular(11.5), theme::text_dim(), text_w);
        }
    }

    // Clickable once most of the way out: a quick pass over the pill shouldn't press
    // anything. Until then Tab can still get to them, which opens the pill. In the card's
    // lyrics the row is already out and its buttons are live.
    let live = reveal > 0.5 && (!app.mini.card || in_card);
    let button = |ui: &mut Ui, center: Pos2, key: &str, name: &str| -> egui::Response {
        let sense = if live { Sense::click() } else { Sense::focusable_noninteractive() };
        // The collapsed pill's mic fits in the gap before the card button with a
        // slightly smaller hit target; the card's capsule keeps the roomier one.
        let hit = if in_card { 28.0 } else { 24.0 };
        let resp = named(ui.interact(Rect::from_center_size(center, Vec2::splat(hit)), pill_btn(key), sense), name);
        if resp.has_focus() {
            ui.painter().circle_stroke(center, 14.0, egui::Stroke::new(1.5, theme::text()));
        }
        if live { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
    };
    let right = rect.right();
    // Which way it'll open from here, while the window is the pill's.
    let up = if app.mini.card { app.mini.up } else { app.mini.opens_up(&ctx) };
    let mut buttons = if in_card {
        vec![(92.0, icon::SKIP_BACK, "prev", crate::tr!("ui-previous")), (26.0, icon::SKIP_FORWARD, "next", crate::tr!("ui-next"))]
    } else {
        vec![(113.0 + shift + extra, icon::SKIP_BACK, "prev", crate::tr!("ui-previous")), (47.0 + shift + extra, icon::SKIP_FORWARD, "next", crate::tr!("ui-next")), (21.0, icon::X, "close", crate::tr!("ui-close"))]
    };
    if card_available() && !in_card {
        let (glyph, name) = if up {
            (icon::CHEVRON_UP, crate::tr!("player-more"))
        } else {
            (icon::CHEVRON_DOWN, crate::tr!("player-more"))
        };
        buttons.push((47.0, glyph, "card", name));
    }
    let lyrics_unavail = enabled.then(|| mini_lyrics_unavailable(app)).flatten();
    if !in_card {
        // Left of the expand chevron: prev, play, next, lyrics, more, close. The mic
        // takes the card button's slot where there is no card button (Linux/macOS).
        let (glyph, name) = match lyrics_unavail {
            Some(reason) => (icon::MIC_VOCAL_OFF, reason),
            None => (icon::MIC_VOCAL, crate::tr!("settings-lyrics")),
        };
        buttons.push((47.0 + shift, glyph, "lyrics", name));
    }
    for (dx, glyph, key, name) in buttons {
        let center = pos2(right - dx, cy);
        let disabled_lyrics = key == "lyrics" && lyrics_unavail.is_some();
        let resp = button(ui, center, key, name);
        let resp = if disabled_lyrics { resp.on_hover_text(name) } else { resp };
        let hot = live && !disabled_lyrics && resp.hovered();
        if hot {
            ui.painter().circle_filled(center, 13.0, theme::glass(0.12));
        }
        let active_lyrics = key == "lyrics" && app.mini.lyrics && !disabled_lyrics;
        let color = if disabled_lyrics {
            theme::text_faint()
        } else if active_lyrics {
            app.accent_color()
        } else if hot {
            theme::text()
        } else {
            theme::text_dim()
        };
        icon_at(ui, center, glyph, if key == "close" { 13.0 } else { 16.0 }, color.gamma_multiply(controls_alpha));
        if active_lyrics {
            ui.painter().circle_filled(center + vec2(0.0, 12.5), 2.0, color.gamma_multiply(controls_alpha));
        }
        if resp.clicked() {
            match key {
                "prev" if enabled => app.prev(),
                "next" if enabled => app.next(),
                "lyrics" if !disabled_lyrics => app.mini.lyrics = !app.mini.lyrics,
                "card" => app.mini.set_card(&ctx, !in_card),
                "close" => close_window(app, &ctx),
                _ => {}
            }
        }
    }
    let play_dx = if in_card { 59.0 } else { 80.0 + shift + extra };
    let center = pos2(right - play_dx, cy);
    let resp = button(ui, center, "play", if app.playing() { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
    ui.painter().circle_filled(center, 15.0, if theme::light() { theme::text() } else { Color32::WHITE }.gamma_multiply(controls_alpha));
    play_glyph(app, ui, center, 0.82, theme::on_text().gamma_multiply(controls_alpha), now);
    if resp.clicked() && enabled {
        app.toggle();
    }
}

/// Unison's credit, when it's the pill's turn to show it.
fn pill_credit(app: &App) -> Option<crate::lyrics::UnisonCredit> {
    let (id, set) = app.lyrics.as_ref()?;
    let lyrics = app.lyric_prefs.choose(id, set).and_then(|p| set.get(p))?;
    if lyrics.sync == crate::lyrics::Sync::None {
        return None;
    }
    let pos = app.audio.status.position_smooth().as_secs_f64() - app.audio.status.lyric_latency().as_secs_f64();
    let off = app.lyric_prefs.offset(id, lyrics.provider, lyrics.sync == crate::lyrics::Sync::Word);
    credit_due(app, lyrics, pos - off, off).and(lyrics.unison.clone())
}

/// Unison asks for its credit under the last line. The mini views show one line at a time,
/// so it gets its own turn: after the last sung line, or [`CREDIT_SECS`] before the song
/// ends or crossfades away if that comes first. Some: it's due, with the last line's end.
/// `t` is lyric time: the position less the lyrics' offset `off`.
fn credit_due(app: &App, lyrics: &crate::lyrics::Lyrics, t: f64, off: f64) -> Option<f64> {
    lyrics.unison.as_ref().filter(|_| lyrics.provider.is_unison())?;
    // The renderer's last sung line, so the card's credits block is the one in focus.
    let last = lyrics.lines.iter().rev().find(|l| !l.instrumental)?;
    let (start, end) = (f64::from(last.start) / 1000.0, f64::from(last.end()) / 1000.0);
    let len = f64::from(song_length(app, app.current()));
    // As the audio engine crossfades: in real time (more of the song when faster), and
    // only for songs longer than twice the fade.
    let speed = f64::from(app.audio.status.speed());
    let fade = if app.crossfade { f64::from(app.crossfade_secs) * speed } else { 0.0 };
    let fade = if len > 2.0 * fade { fade } else { 0.0 };
    let due = if len > 0.0 { end.min(len - fade - CREDIT_SECS * speed - off).max(start) } else { end };
    (t >= due).then_some(end)
}

/// One part of Unison's credit in the pill: a link, underlined on hover.
fn credit_link(ui: &Ui, pos: Pos2, text: &str, url: &str, font: egui::FontId, color: Color32, width: f32) {
    let g = widgets::galley(ui, text, font, color, width);
    let r = Rect::from_min_size(pos, g.size());
    let resp = ui.interact(r, ui.scope_id().with(("pill-unison", url)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, text));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().hline(r.x_range(), r.bottom() - 1.0, egui::Stroke::new(1.0, color));
    }
    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
    ui.painter().galley(pos, g.clone(), color);
    // The buttons squeeze it while the pointer is on the pill: the whole credit as a tip.
    widgets::tip_if_elided(ui, r, &g, text);
}

/// The pill has room for one line. Keep its usual romanization or original wherever
/// the source has no translation. Translated words have no timing of their own.
fn pill_lines<'a>(roman: &mut [Option<super::karaoke::Roman<'a>>], trans: &[Option<&'a str>]) {
    for (line, translation) in roman.iter_mut().zip(trans) {
        if let Some(text) = translation.filter(|t| !t.trim().is_empty()) {
            *line = Some(super::karaoke::Roman::Text(text));
        }
    }
}

fn mini_translates(app: &App, id: &str, lyrics: &crate::lyrics::Lyrics) -> bool {
    app.mini.translation && app.show_trans && !super::nowplaying::left_untranslated(&app.lyric_prefs, app.lyrics_extras.as_ref(), id, lyrics)
}

/// The pill's lyric line: Lucid's look and word sweep, always, whatever theme the rest of
/// the app uses. It gets the whole lyrics set so its normal scroll rolls the next line in.
fn pill_lyrics(app: &mut App, ui: &mut Ui, area: Rect, clip: Rect, now: f64) {
    let Some((id, set)) = app.lyrics.as_ref() else {
        app.mini.pill_lyric_live = false;
        return;
    };
    let Some(lyrics) = app.lyric_prefs.choose(id, set).and_then(|p| set.get(p)) else {
        app.mini.pill_lyric_live = false;
        return;
    };
    if lyrics.sync == crate::lyrics::Sync::None {
        app.mini.pill_lyric_live = false;
        return;
    }
    let playing = app.playing();
    let pos = app.audio.status.position_smooth().as_secs_f64() - app.audio.status.lyric_latency().as_secs_f64();
    let pos = app.lyric_clock.tick(pos, playing, now, app.audio.status.speed() as f64);
    let t = pos - app.lyric_prefs.offset(id, lyrics.provider, lyrics.sync == crate::lyrics::Sync::Word);
    let t_ms = (t * 1000.0) as i32;
    let has_line = lyrics.lines.iter().any(|l| !l.instrumental && !l.text.trim().is_empty() && l.start <= t_ms);
    if !has_line {
        app.mini.pill_lyric_live = false;
        return;
    }
    let translate = mini_translates(app, id, lyrics);
    let (mut roman, trans) = super::nowplaying::decorations(app.romanize_lyrics(lyrics), translate, app.lyric_prefs.target_for(lyrics.language.as_deref()), app.lyrics_extras.as_ref(), id, lyrics);
    if translate {
        pill_lines(&mut roman, &trans);
    }
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut h);
        lyrics.provider.key().hash(&mut h);
        13.0_f32.to_bits().hash(&mut h);
        super::nowplaying::hash_roman(&roman, &mut h);
        h.finish()
    };
    if app.mini.pill_lyric_key != key {
        app.mini.pill_lyric_key = key;
        app.mini.pill_lyric_view.reset();
        app.mini.pill_lyric_h = 0.0;
    }
    let target_h = if app.mini.pill_lyric_h > 0.0 { app.mini.pill_lyric_h.min(area.height()) } else { area.height() };
    let band_h = ui.ctx().animate_value_with_time(egui::Id::unique(("pill-lyric-band", key)), target_h, 0.2);
    let band = Rect::from_center_size(area.center(), vec2(area.width(), band_h));
    let mut line_ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
    line_ui.set_clip_rect(band.intersect(area).intersect(clip));
    let frame = super::karaoke::Frame {
        lyrics,
        key,
        roman,
        trans: Vec::new(),
        roman_only: true,
        t,
        playing,
        now,
        rect: area,
        style: crate::preset::pill_lyrics(),
        accent: Color32::WHITE,
        centered: false,
        own: super::karaoke::Own {
            scale: 1.0,
            weight: None,
            deco_scale: 1.0,
            size: Some(13.0),
            anchor: Some(0.5),
            padding: Some(if app.mini.next_line { 0.0 } else { 6.0 }),
            // Light mode gets black ink instead of a dark backdrop behind the style's white.
            ink: theme::light().then_some(Color32::BLACK),
            follow: true,
            active_row: true,
            next_line: app.mini.next_line,
            room: [0.0; 2],
        },
        fullscreen: false,
        glass_chip: None,
        quick_scroll: false,
        soft: false,
        copy_menu: false,
    };
    let mut view = std::mem::take(&mut app.mini.pill_lyric_view);
    let out = view.show(&mut line_ui, frame);
    app.mini.pill_lyric_view = view;
    if out.active_h > 0.0 {
        app.mini.pill_lyric_h = out.active_h;
    }
    if out.animating {
        super::pace::repaint_after(ui.ctx(), Duration::from_millis(16));
    }
    app.mini.pill_lyric_live = true;
}

/// The card's lyrics: the line being sung (and, with the chrome hidden, the lines around
/// it), drawn by the same renderer Now playing uses so its word-by-word sweep is kept.
fn card_lyrics(app: &mut App, ui: &mut Ui, area: Rect, open: f32, now: f64, notch: bool) {
    let message = |ui: &Ui, msg: &str| {
        let color = if notch { Color32::from_gray(160) } else { theme::text_dim() };
        let g = widgets::galley(ui, msg, theme::regular(13.0), color, area.width() - 24.0);
        ui.painter().galley(area.center() - g.size() / 2.0, g, color);
    };
    if notch && app.current().is_none() {
        return message(ui, crate::tr!("player-nothing-playing"));
    }
    let Some((id, set)) = app.lyrics.as_ref() else {
        app.mini.lyric_h = 0.0;
        return message(ui, crate::tr!("player-loading-lyrics"));
    };
    let Some(lyrics) = app.lyric_prefs.choose(id, set).and_then(|p| set.get(p)) else {
        app.mini.lyric_h = 0.0;
        return message(ui, crate::tr!("player-no-lyrics"));
    };
    if lyrics.sync == crate::lyrics::Sync::None {
        app.mini.lyric_h = 0.0;
        return message(ui, crate::tr!("player-lyrics-unsynced"));
    }
    let translate = mini_translates(app, id, lyrics);
    let (roman, trans) = super::nowplaying::decorations(app.romanize_lyrics(lyrics), translate, app.lyric_prefs.target_for(lyrics.language.as_deref()), app.lyrics_extras.as_ref(), id, lyrics);
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut h);
        lyrics.provider.key().hash(&mut h);
        // A download's submitter arrives after its lyrics.
        lyrics.unison.hash(&mut h);
        app.theme_id.hash(&mut h);
        app.lyric_prefs.look.hash(&mut h);
        // An installed theme replaced by a newer version keeps its id, not its place.
        std::ptr::from_ref(app.lyric_prefs.style(app.look())).hash(&mut h);
        app.roman_only.hash(&mut h);
        notch.hash(&mut h);
        super::nowplaying::hash_roman(&roman, &mut h);
        trans.hash(&mut h);
        h.finish()
    };
    if app.mini.lyric_key != key {
        app.mini.lyric_key = key;
        app.mini.lyric_view.reset();
    }
    let playing = app.playing();
    let pos = app.audio.status.position_smooth().as_secs_f64() - app.audio.status.lyric_latency().as_secs_f64();
    let pos = app.lyric_clock.tick(pos, playing, now, app.audio.status.speed() as f64);
    let off = app.lyric_prefs.offset(id, lyrics.provider, lyrics.sync == crate::lyrics::Sync::Word);
    let t = pos - off;
    // Unison's credit gets its turn before a crossfade can take the song away.
    let t = credit_due(app, lyrics, t, off).map_or(t, |end| t.max(end + 0.05));
    // The whole lyrics are fed to the renderer, so its normal scroll runs between lines.
    // Keep the band around the pair in preview mode. Otherwise hiding the controls
    // opens it to the whole card, including the surrounding lyrics.
    let target_h = if app.mini.lyric_h > 0.0 { app.mini.lyric_h.min(area.height()) } else { 96.0_f32.min(area.height()) };
    let one_h = ui.ctx().animate_value_with_time(egui::Id::unique(("mini-lyric-band", key)), target_h, 0.2);
    let band_h = if !notch && app.mini.next_line { one_h } else { egui::lerp(one_h..=area.height(), open.clamp(0.0, 1.0)) };
    let band = Rect::from_center_size(area.center(), vec2(area.width(), band_h));
    let mut line_ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
    line_ui.set_clip_rect(band.intersect(area).intersect(ui.clip_rect()));
    let frame = super::karaoke::Frame {
        lyrics,
        key,
        roman,
        trans,
        roman_only: app.roman_only,
        t,
        playing,
        now,
        rect: area,
        style: app.lyric_prefs.style(app.look()),
        accent: app.accent_color(),
        centered: true,
        own: super::karaoke::Own {
            scale: app.lyric_prefs.text_scale * if notch { 1.0 } else { 0.9 },
            weight: app.lyric_prefs.weight,
            deco_scale: app.lyric_prefs.deco_scale,
            size: notch.then_some(20.0),
            anchor: notch.then_some(0.5),
            padding: Some(if notch { 8.0 } else { 4.0 }),
            // The card goes light in light mode: its lyrics go black to stay readable.
            // The notch stays black even in light mode.
            ink: theme::light().then_some(if notch { Color32::WHITE } else { Color32::BLACK }),
            follow: false,
            active_row: false,
            next_line: !notch && app.mini.next_line,
            room: [0.0; 2],
        },
        fullscreen: false,
        glass_chip: app.look().app.glass.instrumental,
        quick_scroll: app.quick_lyric_scroll,
        soft: !notch,
        // A right-click on the card opens its own menu.
        copy_menu: false,
    };
    let mut view = std::mem::take(&mut app.mini.lyric_view);
    let out = view.show(&mut line_ui, frame);
    app.mini.lyric_view = view;
    if out.active_h > 0.0 {
        app.mini.lyric_h = out.active_h;
    }
    if let Some(s) = out.seek {
        // A line clicked in the card seeks like one in Now playing: leave any reader
        // scrolling behind, and put the line's time on the player's clock.
        let at = s + off + app.audio.status.lyric_latency().as_secs_f64();
        app.mini.lyric_view.resume();
        app.actions.push(Action::Seek(at.max(0.0) as f32));
    }
    if out.user_scrolling {
        let font = theme::semibold(11.5);
        let label = crate::tr!("player-resume-autoscroll");
        let g = widgets::galley(ui, label, font, theme::text(), area.width() - 24.0);
        let size = g.size() + vec2(18.0, 8.0);
        let pill = Rect::from_min_size(pos2(area.center().x - size.x / 2.0, area.top() + 4.0), size);
        let resp = named(ui.interact(pill, ui.scope_id().with("card-resume-scroll"), Sense::click()), label).on_hover_cursor(egui::CursorIcon::PointingHand);
        let bg = if resp.hovered() { theme::panel(0.75) } else { theme::panel(0.6) };
        ui.painter().rect_filled(pill, size.y / 2.0, bg);
        ui.painter().rect_stroke(pill, size.y / 2.0, egui::Stroke::new(1.0, theme::glass(0.22)), egui::StrokeKind::Inside);
        ui.painter().galley(pill.center() - g.size() / 2.0, g, theme::text());
        if resp.clicked() {
            app.mini.lyric_view.resume();
        }
    }
    if out.animating || out.user_scrolling {
        super::pace::repaint_after(ui.ctx(), Duration::from_millis(16));
    }
}

/// Reason synced lyrics can't be shown for the current track, once lyrics have finished
/// loading (`None` while loading or when synced lyrics are available).
fn mini_lyrics_unavailable(app: &App) -> Option<&'static str> {
    let (id, set) = app.lyrics.as_ref()?;
    match app.lyric_prefs.choose(id, set).and_then(|p| set.get(p)) {
        None => Some(crate::tr!("player-no-lyrics")),
        Some(lyrics) if lyrics.sync == crate::lyrics::Sync::None => Some(crate::tr!("player-lyrics-unsynced")),
        Some(_) => None,
    }
}

/// The pill's card: where it's playing from, the cover, song details and rating controls,
/// a seek bar with the times, shuffle / previous / play / next / repeat, and volume.
fn card_body(app: &mut App, ui: &mut Ui, cr: Rect, now: f64) {
    let ctx = ui.ctx().clone();
    let (l, rt, top) = (cr.left() + 18.0, cr.right() - 18.0, cr.top());
    let track = app.current().cloned();
    let enabled = track.is_some();
    let button = |ui: &mut Ui, c: Pos2, glyph: char, size: f32, name: &str, active: bool| -> bool {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(c, Vec2::splat(size + 16.0))));
        widgets::icon_button(&mut child, glyph, size, name, active).clicked()
    };

    // In lyrics mode the card can be just the lyrics: its top bar and player controls
    // slide away until the pointer comes back, and a moment after it leaves. If the current
    // song has no synced lyrics, fall back to the player controls while keeping `mini.lyrics`
    // enabled so the next synced song returns to lyrics automatically. Keep the last layout
    // while a new song's lyrics are still loading so consecutive unsynced songs don't flash
    // "Loading lyrics" and shift the Next button.
    let playing_id = app.playing_id();
    let lyrics_loaded = app.lyrics.as_ref().is_some_and(|(id, _)| Some(id.as_str()) == playing_id);
    let lyrics_unavail = (enabled && lyrics_loaded).then(|| mini_lyrics_unavailable(app)).flatten();
    if !app.mini.lyrics || !enabled {
        app.mini.card_lyrics_shown = false;
    } else if lyrics_loaded {
        app.mini.card_lyrics_shown = lyrics_unavail.is_none();
    }
    let lyrics_mode = app.mini.lyrics && enabled && app.mini.card_lyrics_shown;
    let touch = ctx.input(|i| i.has_touch_screen());
    let wants_autohide = lyrics_mode && app.mini.lyrics_autohide && !touch;
    // Only while a line is there to keep the card's company: messages and the lead-in
    // before the first line keep the bars. A song change keeps the old answer for its
    // first frame, so the chrome doesn't flash back in.
    let autohide = wants_autohide && app.mini.lyric_h > 0.0;
    let hovered = ctx.pointer_hover_pos().is_some_and(|p| cr.contains(p));
    if hovered {
        app.mini.chrome_at = now;
    }
    let lingering = now - app.mini.chrome_at < 0.35;
    // The menu stays with the ⋮ it opened from, pointer or not.
    let menu_open = menu_open(app, &ctx);
    let target = !autohide || hovered || lingering || app.toast.is_some() || menu_open;
    // One value drives both bars and the lyric area, so they leave and the line recentres
    // as a single motion. Not auto-hiding, it's held fully out.
    let chrome = theme::anim_bool(&ctx, "mini-chrome", target, if wants_autohide { 0.32 } else { 0.0 }).clamp(0.0, 1.0);
    // With the chrome out of the way, the lyrics open from the active line to the whole
    // card; hovering closes them again as the bars come back.
    let open = if wants_autohide { 1.0 - chrome } else { 0.0 };
    if autohide && !hovered && lingering {
        ctx.request_repaint_after(Duration::from_secs_f64(0.35 - (now - app.mini.chrome_at)));
    }

    if chrome > 0.001 {
        let mut header_ui = ui.new_child(egui::UiBuilder::new().max_rect(cr));
        header_ui.set_clip_rect(cr.intersect(ui.clip_rect()));
        header_ui.multiply_opacity(chrome);
        // Faded out, its buttons mustn't take clicks meant for the lyrics.
        if chrome < 0.5 {
            header_ui.visuals_mut().disabled_alpha = 1.0;
            header_ui.disable();
        }
        let ui = &mut header_ui;
        // Where it's playing from (its name opens it in the full window); collapse, full
        // window, and close stay visible at top-right, while pin, lyrics (fixed slot so
        // toggling never shifts it), auto-hide, and menu reveal on hover (or menu open).
        let head = top + 30.0 - (1.0 - chrome) * HEADER_H;
        let pinned = app.mini.pinned;
        if button(ui, pos2(rt - 8.0, head), icon::X, 13.0, crate::tr!("ui-close"), false) {
            close_window(app, &ctx);
        }
        if button(ui, pos2(rt - 38.0, head), icon::MAXIMIZE_2, 14.0, &crate::tr!("player-with-shortcut", action = crate::tr!("player-full-window"), key = "Ctrl+M"), false) {
            app.actions.push(Action::Mini(false));
        }
        if button(ui, pos2(rt - 68.0, head), if app.mini.up { icon::CHEVRON_DOWN } else { icon::CHEVRON_UP }, 15.0, crate::tr!("player-less"), false) {
            app.mini.set_card(&ctx, false);
        }
        let tools_shown = hovered || menu_open || touch || ctx.memory(|m| m.focused()).is_some();
        let tools_k = theme::anim_bool(&ctx, "mini-card-tools", tools_shown, 0.16).clamp(0.0, 1.0);
        {
            let mut tools_ui = ui.new_child(egui::UiBuilder::new().max_rect(cr));
            tools_ui.set_clip_rect(cr.intersect(ui.clip_rect()));
            tools_ui.multiply_opacity(tools_k);
            let tui = &mut tools_ui;
            if button(tui, pos2(rt - 98.0, head), if pinned { icon::PIN } else { icon::PIN_OFF }, 14.0, if pinned { crate::tr!("ui-unpin-window") } else { crate::tr!("settings-keep-on-top") }, pinned) {
                app.mini.set_pinned(&ctx, !pinned);
            }
            let mic = pos2(rt - 128.0, head);
            if let Some(reason) = lyrics_unavail {
                let child = tui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(mic, Vec2::splat(30.0))));
                let r = child.max_rect();
                let resp = named(child.interact(r, child.scope_id().with("card-mic-off"), Sense::hover()), reason).on_hover_text(reason);
                let _ = resp;
                icon_at(&child, r.center(), icon::MIC_VOCAL_OFF, 14.0, theme::text_faint());
            } else {
                let lyrics = app.mini.lyrics;
                if button(tui, mic, icon::MIC_VOCAL, 14.0, crate::tr!("settings-lyrics"), lyrics) && enabled {
                    app.mini.lyrics = !lyrics;
                    if app.mini.lyrics {
                        app.mini.card_lyrics_shown = true;
                    }
                }
                if lyrics {
                    tui.painter().circle_filled(mic + vec2(0.0, 12.0), 2.0, app.accent_color());
                }
            }
            let menu_x = if lyrics_mode {
                let auto = app.mini.lyrics_autohide;
                if button(tui, pos2(rt - 158.0, head), if auto { icon::EYE_OFF } else { icon::EYE }, 14.0, crate::tr!("settings-mini-autohide"), !auto) {
                    app.mini.lyrics_autohide = !auto;
                }
                rt - 188.0
            } else {
                rt - 158.0
            };
            match &track {
                Some(t) => card_menu(app, tui, pos2(menu_x, head), t, tools_shown),
                None => app.mini.menu_button = None,
            }
        }
        let tools_w = if lyrics_mode { 206.0 } else { 176.0 };
        let head_w = (rt - egui::lerp(86.0..=tools_w, tools_k) - l).max(20.0);
        // A toast ("Only the host can shuffle the jam", "Sign in to like songs") takes the header's place while
        // it lasts, kept through its fade-out.
        let toast_id = egui::Id::unique("card-toast");
        if let Some((msg, _)) = &app.toast {
            ctx.data_mut(|d| d.insert_temp(toast_id, msg.clone()));
        }
        // Still opening: whatever the toast is now, without fading out an old one.
        if !ui.is_enabled() {
            ctx.animate_bool_with_time(egui::Id::unique(toast_id), app.toast.is_some(), 0.0);
        }
        let tt = theme::anim_bool(&ctx, toast_id, app.toast.is_some(), 0.2).clamp(0.0, 1.0);
        if let Some(msg) = ctx.data(|d| d.get_temp::<String>(toast_id)).filter(|_| tt > 0.0) {
            let g = ui.painter().layout(msg, theme::semibold(13.0), theme::text().gamma_multiply(tt), head_w);
            ui.painter().galley(pos2(l, head - g.size().y / 2.0 + 4.0 * (1.0 - tt)), g, theme::text());
        }
        // Faded under the toast, and not clickable once it has mostly taken over.
        let live = tt < 0.5;
        {
            let mut from_ui = ui.new_child(egui::UiBuilder::new().max_rect(cr));
            from_ui.multiply_opacity(1.0 - tt);
            let ui = &mut from_ui;
            match app.playing_from() {
                Some((label, name, origin)) => {
                    text_at(ui, pos2(l, head - 16.0), label, theme::regular(11.0), theme::text_faint(), head_w);
                    let (nr, elided) = widgets::text_at_elided(ui, pos2(l, head - 1.0), &name, theme::semibold(13.0), theme::text(), head_w);
                    let clickable = live && origin.is_some();
                    let sense = if clickable { Sense::click() } else { Sense::hover() };
                    let resp = named(ui.interact(nr, ui.scope_id().with("card-from"), sense), &name);
                    let resp = if clickable { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
                    let resp = if elided { resp.on_hover_text(&name) } else { resp };
                    if let Some(origin) = origin {
                        if resp.hovered() && live {
                            ui.painter().hline(nr.x_range(), nr.bottom(), egui::Stroke::new(1.0, theme::text()));
                        }
                        if resp.clicked() {
                            app.actions.push(Action::Mini(false));
                            app.actions.push(Action::OpenPlayingFrom(origin));
                        }
                    }
                }
                None => {
                    text_at(ui, pos2(l, head - 8.0), crate::tr!("ui-now-playing"), theme::semibold(13.0), theme::text_dim(), head_w);
                }
            }
        }
    }

    if lyrics_mode {
        let bar = Rect::from_min_max(pos2(cr.left() + 7.0, cr.bottom() - 12.0 - 56.0), pos2(cr.right() - 7.0, cr.bottom() - 12.0));
        // The lyrics take the room the chrome leaves. With it out, equal insets top and
        // bottom put the line being sung at the card's own centre.
        let area_top = egui::lerp(top + HEADER_H..=top + 12.0, 1.0 - chrome);
        let area_bottom = egui::lerp(bar.top() - 8.0..=cr.bottom() - 12.0, 1.0 - chrome);
        // Symmetric 38px horizontal inset keeps lyrics centered and clear of the right-edge
        // volume scroll strip (`cr.right() - 36.0`).
        let area = Rect::from_min_max(pos2(cr.left() + 38.0, area_top), pos2(cr.right() - 38.0, area_bottom));
        card_lyrics(app, ui, area, open, now, false);
        // The same capsule as the collapsed pill, sliding out the bottom of the card.
        if chrome > 0.001 {
            let bar = bar.translate(vec2(0.0, (1.0 - chrome) * (bar.height() + 16.0)));
            ui.painter().rect_filled(bar, bar.height() / 2.0, theme::panel(0.4).gamma_multiply(chrome));
            ui.painter().rect_stroke(bar, bar.height() / 2.0, egui::Stroke::new(1.0, theme::glass(0.16).gamma_multiply(chrome)), egui::StrokeKind::Inside);
            let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar));
            bar_ui.set_clip_rect(bar.intersect(ui.clip_rect()));
            bar_ui.multiply_opacity(chrome);
            // Faded out, its buttons mustn't take clicks meant for the lyrics.
            if chrome < 0.5 {
                bar_ui.visuals_mut().disabled_alpha = 1.0;
                bar_ui.disable();
            }
            pill_row(app, &mut bar_ui, bar, 1.0, None, now, true, true);
        }
        // The right edge sets the volume: no slider in the card's lyrics.
        let zone = Rect::from_min_max(pos2(cr.right() - 36.0, area_top), pos2(cr.right() - 6.0, area_bottom));
        let zresp = ui.interact(zone, ui.scope_id().with("card-vol"), Sense::hover());
        let scroll = if zresp.hovered() { super::autoscroll::wheel_y(ui) } else { 0.0 };
        if scroll != 0.0 {
            let vol = (app.audio.volume() + scroll * app.volume_per_px()).clamp(0.0, 1.0);
            app.audio.set_volume(vol);
            app.mini.volume_at = now + theme::secs(1.2);
        }
        let show = zresp.hovered() || now < app.mini.volume_at;
        if show {
            let vol = app.audio.volume();
            let alpha = if zresp.hovered() { 1.0 } else { ((app.mini.volume_at - now) / theme::secs(1.2)).clamp(0.0, 1.0) as f32 };
            // A small percentage at the top of the strip, then the level itself.
            let pct = format!("{}%", (vol * 100.0).round() as u32);
            let g = widgets::galley(ui, &pct, theme::regular(10.0), theme::text().gamma_multiply(alpha), zone.width());
            let tag = Rect::from_center_size(pos2(zone.center().x, zone.top() + g.size().y / 2.0 + 3.0), g.size() + vec2(6.0, 3.0));
            ui.painter().rect_filled(tag, 3.0, theme::shade(0.75).gamma_multiply(alpha));
            ui.painter().galley(pos2(tag.center().x - g.size().x / 2.0, tag.center().y - g.size().y / 2.0), g, theme::text().gamma_multiply(alpha));
            let track = Rect::from_min_max(pos2(zone.center().x - 1.5, tag.bottom() + 6.0), pos2(zone.center().x + 1.5, zone.bottom() - 8.0));
            ui.painter().rect_filled(track, 1.5, theme::glass(0.25 * alpha));
            let fill = Rect::from_min_max(pos2(track.left(), track.bottom() - track.height() * vol), track.max);
            ui.painter().rect_filled(fill, 1.5, theme::with_alpha(app.accent_color(), alpha));
            if !zresp.hovered() {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
        }
        return;
    }

    // The cover, title, artists, album and rating controls.
    let art = Rect::from_min_size(pos2(l, top + 60.0), Vec2::splat(68.0));
    match &track {
        Some(t) => cover(ui, "mini", art, t, theme::thumb_radius() + 4.0),
        None => {
            ui.painter().rect_filled(art, theme::thumb_radius() + 4.0, theme::glass_panel(0.08));
            icon_at(ui, art.center(), icon::MUSIC, 26.0, theme::text_faint());
        }
    }
    let vol_row = Rect::from_min_max(pos2(cr.left(), top + 216.0), cr.max);
    mini_scroll_target(app, ui, cr, art, false, Some(vol_row));
    // The cover is the card's play/pause: a click there, and again to carry on.
    let art_hit = ui.interact(art, ui.scope_id().with("card-art"), Sense::click());
    let art_hit = named(art_hit, if app.playing() { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
    let art_hit = if enabled { art_hit.on_hover_cursor(egui::CursorIcon::PointingHand) } else { art_hit };
    if art_hit.clicked() && enabled {
        app.toggle();
    }
    let x0 = art.right() + 14.0;
    let show_dislike = app.rating_settings.player_button;
    let text_w = (rt - if show_dislike { 68.0 } else { 34.0 } - x0).max(20.0);
    match &track {
        Some(t) => {
            let (title, artists) = display_text(Some(t), &mut app.mini.artist_buf);
            let tr = widgets::title_at(ui, pos2(x0, art.top() + 6.0), title, t.explicit, theme::semibold(15.0), theme::text(), text_w);
            named(ui.interact(tr, ui.scope_id().with("card-title"), Sense::hover()), &widgets::song_name(&t.title, t.explicit)).on_hover_text(&t.title);
            text_at(ui, pos2(x0, art.top() + 27.0), artists, theme::regular(12.5), theme::text_dim(), text_w);
            if let Some(album) = &t.album {
                text_at(ui, pos2(x0, art.top() + 45.0), &album.name, theme::regular(12.0), theme::text_faint(), text_w);
            }
        }
        None => {
            text_at(ui, pos2(x0, art.center().y - 9.0), crate::tr!("player-nothing-playing"), theme::semibold(15.0), theme::text_dim(), text_w);
        }
    }
    if let Some(t) = &track {
        // What's heard, like Now playing's menu: a song version standing in for the music video.
        let t = &app.playing_track().cloned().unwrap_or_else(|| t.clone());
        let liked = app.heard_liked();
        let lpos = pos2(rt - if show_dislike { 44.0 } else { 8.0 }, art.center().y);
        let lresp = ui.interact(Rect::from_center_size(lpos, Vec2::splat(32.0)), ui.scope_id().with(("card-like", &t.id, app.generation)), Sense::click());
        let name = if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") };
        let lresp = named(lresp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let gesture = super::ratings::like_gesture(ui, &lresp, (), liked, None);
        super::ratings::likes_tip(&lresp, &t.id, None, gesture.hint);
        let lh = theme::anim_bool(&ctx, lresp.id.with("h"), lresp.hovered(), 0.15);
        let pop = theme::anim_bool(&ctx, ("liked", &t.id), liked, 0.3);
        ui.painter().circle_filled(lpos, 16.0, theme::glass(0.1 * lh));
        let size = RATING_ICON_SIZE * (1.0 + 0.25 * (pop * std::f32::consts::PI).sin());
        let outline = theme::lerp_color(theme::lerp_color(theme::text_dim(), theme::text(), lh), theme::RED, pop);
        super::ratings::unlike_heart(ui, lpos, size, pop, outline, theme::RED, gesture.progress);
        if gesture.hint {
            super::ratings::unlike_hint(ui, &lresp);
        }
        if gesture.activate && let Some(action) = app.heard_like_action(!liked) {
            app.actions.push(action);
        }
        if show_dislike {
            let rect = Rect::from_center_size(pos2(rt - 8.0, art.center().y), Vec2::splat(34.0));
            super::ratings::player_button(app, ui, rect, t, RATING_ICON_SIZE, true);
        }
    }

    card_seek(app, ui, Rect::from_min_max(pos2(l, top + 146.0), pos2(rt, top + 146.0)), track.as_ref());

    // Shuffle (Off -> Shuffle -> Smart shuffle when enabled), previous, play, next, repeat.
    let cy = top + 192.0;
    let cx = cr.center().x;
    let spos = pos2(cx - 104.0, cy);
    let smart_ok = app.smart_shuffle_enabled && !app.phone_plays();
    let shuffle_mode = if app.queue.shuffled() {
        if smart_ok && app.smart_shuffle { super::ShuffleState::Smart } else { super::ShuffleState::On }
    } else {
        super::ShuffleState::Off
    };
    let shuffle_active = shuffle_mode != super::ShuffleState::Off;
    let shuffle_tip = match (shuffle_mode, smart_ok) {
        (super::ShuffleState::Off, _) => crate::tr!("settings-shuffle-tip-off"),
        (super::ShuffleState::On, true) => crate::tr!("settings-shuffle-tip-on-smart"),
        (super::ShuffleState::On, false) => crate::tr!("settings-shuffle-tip-on"),
        (super::ShuffleState::Smart, _) => crate::tr!("settings-shuffle-tip-smart"),
    };
    let srect = Rect::from_center_size(spos, Vec2::splat(32.0));
    let mut schild = ui.new_child(egui::UiBuilder::new().max_rect(srect));
    let sresp = if shuffle_mode == super::ShuffleState::Smart {
        let resp = schild.interact(srect, ui.scope_id().with("card-smart-shuffle"), Sense::click());
        let resp = named(resp, shuffle_tip).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(shuffle_tip);
        let h = theme::anim_bool(&ctx, resp.id.with("h"), resp.hovered(), 0.12);
        let fg = app.accent_color().lerp_to_gamma(theme::text(), h * 0.25);
        super::vector::lucide(&schild, super::vector::SMART_SHUFFLE, srect.center(), 16.0, fg);
        resp
    } else {
        widgets::icon_button(&mut schild, icon::SHUFFLE, 16.0, shuffle_tip, shuffle_active)
    };
    if shuffle_active {
        ui.painter().circle_filled(spos + vec2(0.0, 15.0), 2.0, app.accent_color());
    }
    if sresp.clicked() {
        let next = match (shuffle_mode, smart_ok) {
            (super::ShuffleState::Off, _) => super::ShuffleState::On,
            (super::ShuffleState::On, true) => super::ShuffleState::Smart,
            (super::ShuffleState::On, false) | (super::ShuffleState::Smart, _) => super::ShuffleState::Off,
        };
        app.actions.push(Action::SetShuffleMode(next));
    }
    if button(ui, pos2(cx - 54.0, cy), icon::SKIP_BACK, 20.0, crate::tr!("ui-previous"), false) && enabled {
        app.prev();
    }
    if button(ui, pos2(cx + 54.0, cy), icon::SKIP_FORWARD, 20.0, crate::tr!("ui-next"), false) && enabled {
        app.next();
    }
    use super::Repeat;
    let (rep_icon, rep_on) = match app.queue.repeat {
        Repeat::Off => (icon::REPEAT, false),
        Repeat::All => (icon::REPEAT, true),
        Repeat::One => (icon::REPEAT_1, true),
    };
    let rpos = pos2(cx + 104.0, cy);
    if button(ui, rpos, rep_icon, 16.0, crate::tr!("ui-repeat"), rep_on) {
        app.queue.repeat = app.queue.repeat.next();
    }
    if rep_on {
        ui.painter().circle_filled(rpos + vec2(0.0, 15.0), 2.0, app.accent_color());
    }
    let playing = app.playing();
    let pr = Rect::from_center_size(pos2(cx, cy), Vec2::splat(44.0));
    let presp = named(ui.interact(pr, ui.scope_id().with("card-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") }).on_hover_cursor(egui::CursorIcon::PointingHand);
    let ph = theme::anim_bool(&ctx, presp.id.with("h"), presp.hovered(), 0.15);
    let scale = if presp.is_pointer_button_down_on() { 0.92 } else { 1.0 + 0.05 * ph };
    ui.painter().circle_filled(pr.center(), 22.0 * scale, if theme::light() { theme::text() } else { Color32::WHITE });
    play_glyph(app, ui, pr.center(), 1.15, theme::on_text(), now);
    widgets::focus_ring(ui, &presp, pr, 22.0);
    if presp.clicked() && enabled {
        app.toggle();
    }

    // Volume: the speaker mutes, the slider sets it.
    let vy = top + 232.0;
    let vol = app.audio.volume();
    let vglyph = if vol == 0.0 { icon::VOLUME_X } else if vol < 0.5 { icon::VOLUME_1 } else { icon::VOLUME_2 };
    if button(ui, pos2(l + 6.0, vy), vglyph, 16.0, if vol == 0.0 { crate::tr!("ui-unmute") } else { crate::tr!("ui-mute") }, false) {
        toggle_mute(app, ui);
    }
    super::shell::volume_slider(app, ui, Rect::from_min_max(pos2(l + 30.0, vy - 10.0), pos2(rt, vy + 10.0)), "card-vol");
}

/// The card's menu, narrow enough to sit inside the card with room on both sides.
const MENU_W: f32 = 232.0;

fn menu_open(app: &App, ctx: &egui::Context) -> bool {
    app.mini.menu_button.is_some_and(|id| egui::Popup::is_id_open(ctx, id.with("popup")))
}

/// The card's ⋮, beside the lyrics button: only while the card is pointed at (`shown`),
/// like the lyrics' bars, or while it has the keyboard's focus. Its menu is what's heard,
/// kept short for the small window: the first actions as icons, then the album and
/// artist, which open in the full window. Add to playlist lists the playlists in it.
fn card_menu(app: &mut App, ui: &mut Ui, c: Pos2, t: &crate::model::Track, shown: bool) {
    let ctx = ui.ctx().clone();
    let focused = app.mini.menu_button.is_some_and(|id| ctx.memory(|m| m.has_focus(id)));
    let k = theme::anim_bool(&ctx, "card-menu-shown", shown || focused, 0.15);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(c, Vec2::splat(30.0))));
    child.multiply_opacity(k);
    let resp = widgets::icon_button(&mut child, icon::ELLIPSIS_VERTICAL, 14.0, crate::tr!("ui-options"), false);
    app.mini.menu_button = Some(resp.id);
    if !menu_open(app, &ctx) {
        app.mini.picking = None;
    }
    let mut pick = None;
    // Centered under the ⋮, the one place the whole menu fits inside the card.
    widgets::menu_popup(&resp).align(egui::RectAlign::BOTTOM).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        widgets::menu_body(ui, MENU_W);
        if let Some((song, picker)) = app.mini.picking.take() {
            app.mini.picking = pick_playlist(app, ui, &song, picker).map(|picker| (song, picker));
            return;
        }
        // What's heard, as the card's like button has it: a song version standing in for the video.
        let t = app.playing_track().unwrap_or(t).clone();
        let asked = app.actions.len();
        super::nowplaying::heard_action_icons(app, ui, &t);
        // The full window's dialog doesn't show here: the menu lists the playlists instead.
        // Signed out, the action stays to say why it can't.
        if app.logged_in
            && let Some(i) = app.actions[asked..].iter().position(|a| matches!(a, Action::AddToPlaylist(_)))
        {
            app.actions.remove(asked + i);
            pick = Some(t.clone());
        }
        let album = t.album.as_ref().and_then(|a| a.id.clone());
        let artist = t.first_artist_id().map(str::to_owned);
        if album.is_some() || artist.is_some() {
            widgets::menu_divider(ui);
        }
        if let Some(id) = album
            && widgets::menu_action(ui, Some(icon::DISC_3), crate::tr!("player-go-to-album"))
        {
            app.actions.push(Action::Mini(false));
            app.actions.push(Action::Open(crate::model::Target::Album(id)));
        }
        if let Some(id) = artist
            && widgets::menu_action(ui, Some(icon::USER), crate::tr!("player-go-to-artist"))
        {
            app.actions.push(Action::Mini(false));
            app.actions.push(Action::Open(crate::model::Target::Artist(id)));
        }
    });
    // Its icons close the menu as they're clicked: open again, as the list.
    if let Some(song) = pick {
        app.mini.picking = Some((song, Box::default()));
        egui::Popup::open_id(&ctx, resp.id.with("popup"));
    }
}

/// Kept only while the menu is open. The library can change between a press and
/// its release, so check the live IDs before reusing any indices.
#[derive(Default)]
struct PlaylistPicker {
    query: String,
    pinned: Vec<String>,
    ids: Vec<Option<String>>,
    order: Vec<usize>,
    previous: String,
    titles: Vec<PickerTitle>,
    matches: Vec<usize>,
}

#[derive(Default)]
struct PickerTitle {
    raw: String,
    folded: String,
}

fn picker_id(card: &crate::model::Card) -> Option<&str> {
    match &card.target {
        crate::model::Target::Playlist(id) if id.starts_with("PL") => Some(id),
        _ => None,
    }
}

impl PlaylistPicker {
    fn rows(&mut self, cards: &[crate::model::Card], pinned: &[String]) -> &[usize] {
        use super::find::fold;

        let reordered = self.pinned != pinned || !self.ids.iter().map(Option::as_deref).eq(cards.iter().map(picker_id));
        if reordered {
            pinned.clone_into(&mut self.pinned);
            self.ids = cards.iter().map(|card| picker_id(card).map(str::to_owned)).collect();
            let playlists = (0..cards.len()).filter(|&i| self.ids[i].is_some());
            self.order = super::collections::pinned_first(pinned, cards, playlists);
            self.previous.clear();
        }

        let query = self.query.trim();
        if query.is_empty() {
            return &self.order;
        }
        if query != self.previous || !self.titles.iter().map(|t| &t.raw).eq(cards.iter().map(|c| &c.title)) {
            let folded = fold(query);
            let words: Vec<_> = folded.split_whitespace().collect();
            self.titles.resize_with(cards.len(), PickerTitle::default);
            for (title, card) in self.titles.iter_mut().zip(cards) {
                if title.raw != card.title {
                    title.raw.clone_from(&card.title);
                    title.folded = fold(&card.title);
                }
            }
            self.matches.clear();
            self.matches.extend(self.order.iter().copied().filter(|&i| words.iter().all(|word| self.titles[i].folded.contains(word))));
            query.clone_into(&mut self.previous);
        }
        &self.matches
    }
}

/// The card menu's playlists. A click adds the song that was playing when it opened.
fn pick_playlist(app: &mut App, ui: &mut Ui, t: &crate::model::Track, mut picker: Box<PlaylistPicker>) -> Option<Box<PlaylistPicker>> {
    if pick_row(ui, None, Some(icon::CHEVRON_LEFT), crate::tr!("ui-add-playlist")) {
        return None;
    }
    ui.add_space(4.0);
    let changed = super::dialogs::search_field(ui, &mut picker.query, 30.0);
    ui.add_space(4.0);
    let cards = app.library.as_ref().map_or(&[][..], |l| &l.playlists[..]);
    let rows = picker.rows(cards, &app.pinned);
    if rows.is_empty() {
        ui.add_space(6.0);
        if !picker.query.trim().is_empty() {
            ui.label(egui::RichText::new(crate::tr!("nav-no-results")).font(theme::regular(13.0)).color(theme::text_dim()));
        }
        ui.add_space(6.0);
        return Some(picker);
    }
    // Down to the card's foot, less the menu's margin and the card's rounded corners.
    let room = ui.ctx().content_rect().bottom() - ui.cursor().top() - 22.0;
    let mut list = egui::ScrollArea::vertical().max_height(room.max(64.0)).auto_shrink([false, true]);
    if changed {
        list = list.vertical_scroll_offset(0.0);
    }
    if let Some(id) = pick_rows(ui, list, cards, rows) {
        app.add_to_playlist(id, std::slice::from_ref(t), crate::ytm::Duplicates::Ask, false);
        ui.close();
        return None;
    }
    Some(picker)
}

fn pick_rows(ui: &mut Ui, list: egui::ScrollArea, cards: &[crate::model::Card], rows: &[usize]) -> Option<String> {
    list.show_rows(ui, pick_row_height(), rows.len(), |ui, visible| {
        for &index in &rows[visible] {
            let card = &cards[index];
            let crate::model::Target::Playlist(id) = &card.target else { continue };
            // Keyed by playlist, so a row the list shifts under a press isn't clicked in its place.
            if ui.push_id(id, |ui| pick_row(ui, Some(&card.thumbs), None, &card.title)).inner {
                return Some(id.clone());
            }
        }
        None
    }).inner
}

fn pick_row_height() -> f32 {
    crate::preset::active().app.menu_look.row_px.max(30.0)
}

/// A row of the card's playlist list, the menu's rows' height with a small cover.
fn pick_row(ui: &mut Ui, thumbs: Option<&[crate::model::Thumb]>, glyph: Option<char>, label: &str) -> bool {
    let m = crate::preset::active().app.menu_look;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), pick_row_height()), Sense::click());
    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(rect, theme::menu_row_radius(), theme::glass(m.hover));
    }
    let art = Rect::from_center_size(pos2(rect.left() + 19.0, rect.center().y), Vec2::splat(22.0));
    match (thumbs, glyph) {
        (Some(thumbs), _) => paint_cover(ui, art, thumbs, 4.0, 1.0),
        (None, Some(glyph)) => icon_at(ui, art.center(), glyph, 16.0, if resp.hovered() { theme::text() } else { theme::text_dim() }),
        _ => {}
    }
    let x = rect.left() + 40.0;
    text_at(ui, pos2(x, rect.center().y - 9.0), label, theme::regular(14.0), theme::text(), rect.right() - x - 8.0);
    resp.clicked()
}

/// A right-click anywhere on the card opens the ⋮'s menu, under the ⋮, where it fits.
/// Not over the seek bar, whose own menu sets a loop.
fn card_right_click(app: &App, ui: &Ui, card: Rect) {
    let Some(id) = app.mini.menu_button.filter(|_| ui.is_enabled()) else { return };
    let resp = ui.interact(card, ui.scope_id().with("card-right-click"), Sense::hover());
    let popup = id.with("popup");
    if resp.container_secondary_clicked() && (!egui::Popup::is_any_open(ui.ctx()) || egui::Popup::is_id_open(ui.ctx(), popup)) {
        egui::Popup::open_id(ui.ctx(), popup);
    }
}

/// Mute, keeping the volume to go back to, or go back to it.
pub(super) fn toggle_mute(app: &mut App, ui: &Ui) {
    let vol = app.audio.volume();
    let stash = super::shell::unmute_id();
    if vol > 0.0 {
        ui.data_mut(|d| d.insert_temp(stash, vol));
        app.audio.set_volume(0.0);
    } else {
        app.audio.set_volume(ui.data(|d| d.get_temp::<f32>(stash)).unwrap_or(0.6));
    }
}

/// The card's seek bar along `line`, with the time so far and the song's length under it.
fn card_seek(app: &mut App, ui: &mut Ui, line: Rect, track: Option<&crate::model::Track>) {
    let live = app.is_live();
    let total = song_length(app, track);
    let pos = if live { app.audio.status.position_smooth().as_secs_f32() } else { app.seek_drag.unwrap_or(app.audio.status.position_smooth().as_secs_f32()).min(total.max(0.0)) };
    let resp = ui.interact(line.expand2(vec2(4.0, 9.0)), ui.scope_id().with("card-seek"), Sense::click_and_drag());
    let resp = if total > 0.0 { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    resp.widget_info(|| egui::WidgetInfo::slider(total > 0.0, pos as f64, crate::tr!("ui-seek")));
    if !live {
        app.seek_wheel.hover(&resp);
    }
    let h = theme::anim_bool(ui.ctx(), "card-seek-h", total > 0.0 && (resp.hovered() || resp.dragged()), 0.15);
    let thick = 4.0 + 2.0 * h;
    let bar = Rect::from_center_size(line.center(), vec2(line.width(), thick));
    ui.painter().rect_filled(bar, thick / 2.0, theme::glass(0.18));
    let frac = if live { 1.0 } else if total > 0.0 { pos / total } else { 0.0 };
    let fill = Rect::from_min_size(bar.min, vec2(bar.width() * frac, thick));
    ui.painter().rect_filled(fill, thick / 2.0, if live { theme::RED } else { app.accent_color() });
    if !live {
        super::ab_loop::paint_loop(app, ui, bar, total, pos, thick / 2.0, theme::text());
        super::ab_loop::loop_menu(app, ui, &resp, bar, total, pos);
    }
    if h > 0.0 {
        ui.painter().circle_filled(pos2(fill.right(), bar.center().y), 6.0 * h, theme::text());
    }
    let font = theme::regular(11.0);
    widgets::time_at(ui, pos2(bar.left(), bar.bottom() + 7.0), egui::Align2::LEFT_TOP, &fmt_time(pos as u32), font.clone(), theme::text_faint());
    if live {
        widgets::live_badge_at(ui, pos2(bar.right(), bar.bottom() + 7.0), egui::Align2::RIGHT_TOP, theme::semibold(11.0), theme::text_faint());
        return;
    }
    let g = widgets::time_galley(ui, &super::fmt_end(pos, total, app.time_left), font.clone(), theme::text_faint());
    let r = Rect::from_min_size(pos2(bar.right() - g.size().x, bar.bottom() + 7.0), g.size());
    // With no length yet there's no time left to show: just the 0:00.
    if total > 0.0 {
        // As wide as it gets (all the time left), so a second click doesn't land on the card
        // (a double click there opens the main window).
        let w = widgets::time_galley(ui, &super::fmt_end(0.0, total, true), font, theme::text_faint()).size().x;
        // Below the seek line's own hit, so a click just under its end still seeks.
        let hit = Rect::from_min_max(pos2(bar.right() - w, r.top().max(resp.rect.bottom())), r.max);
        widgets::time_toggle(ui, hit, r.min, g, [theme::text_faint(), theme::text()], &mut app.time_left);
    } else {
        ui.painter().galley(r.min, g, theme::text_faint());
    }
    let at = |p: Pos2| ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0) * total;
    if total > 0.0
        && let Some(p) = resp.interact_pointer_pos()
    {
        if resp.dragged_by(egui::PointerButton::Primary) {
            app.seek_drag = Some(at(p));
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) || resp.clicked() {
            app.seek_drag = None;
            app.actions.push(Action::Seek(at(p)));
        }
    }
}

/// Picture in picture: the video filling the window (its cover for a song that plays
/// after it). Pointed at, previous / play / next over it, pin, the full window and close
/// at the top right, and a seek line. Drag to move, double-click for the full window.
pub fn video_pip(app: &mut App, ui: &mut Ui, now: f64) {
    let ctx = ui.ctx().clone();
    let r = ctx.content_rect();
    if titlebar::drag_strip(ui, r, "pip").double_clicked() {
        app.actions.push(Action::Mini(false));
    }
    ui.painter().rect_filled(r, 0.0, Color32::BLACK);
    let track = app.current().cloned();
    let video = app.shown_video().cloned();
    let frame = video.as_ref().and_then(|t| super::nowplaying::video_frame(app, &ctx, t));
    // The window takes its shape (see `keep_shape`); a song without a video leaves it be.
    app.mini.video_shape = frame.as_ref().map(|tex| tex.size_vec2()).filter(|s| s.x > 0.0 && s.y > 0.0).map(|s| s.x / s.y);
    match (&frame, &video, &track) {
        (Some(tex), _, _) => {
            let size = tex.size_vec2();
            let fit = size * (r.width() / size.x).min(r.height() / size.y);
            egui::Image::from_texture((tex.id(), fit)).paint_at(ui, Rect::from_center_size(r.center(), fit));
        }
        (None, Some(v), _) => {
            let size = super::nowplaying::video_size(app, None, v);
            let fit = size * (r.width() / size.x).min(r.height() / size.y);
            super::nowplaying::video_placeholder(ui, Rect::from_center_size(r.center(), fit), v, 0.0);
        }
        (None, None, Some(t)) => cover(ui, "pip", Rect::from_center_size(r.center(), Vec2::splat(r.height() - 24.0)), t, theme::thumb_radius() + 2.0),
        (None, None, None) => icon_at(ui, r.center(), icon::MUSIC, 32.0, theme::text_faint()),
    }

    // The controls, while pointed at (or one has the keyboard).
    let keys = ["prev", "play", "next", "pin", "full", "close"];
    let btn_id = |key: &str| egui::Id::unique(("pip-btn", key));
    let focused = ctx.memory(|m| m.focused()).is_some_and(|f| keys.iter().any(|k| btn_id(k) == f));
    let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p));
    let reveal = theme::anim_bool(&ctx, "pip-controls", over || focused, 0.15);
    if reveal <= 0.0 {
        return;
    }
    ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha((110.0 * reveal) as u8));
    let enabled = track.is_some();
    let btn = |ui: &mut Ui, c: Pos2, side: f32, key: &str, name: &str| -> egui::Response {
        let b = Rect::from_center_size(c, Vec2::splat(side));
        let resp = named(ui.interact(b, btn_id(key), Sense::click()), name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        if h > 0.0 {
            ui.painter().circle_filled(c, side / 2.0, Color32::WHITE.gamma_multiply(0.16 * h * reveal));
        }
        if resp.has_focus() {
            ui.painter().circle_stroke(c, side / 2.0 - 1.0, egui::Stroke::new(1.5, Color32::WHITE));
        }
        resp
    };
    // Not while still fading in: a quick click there was meant for the window.
    let live = |resp: &egui::Response| resp.clicked() && (reveal > 0.5 || resp.has_focus());
    let white = Color32::WHITE.gamma_multiply(reveal);

    // Previous, play, next, in the middle.
    let c = r.center();
    let gap = (r.width() * 0.16).clamp(48.0, 84.0);
    let prev = btn(ui, c - vec2(gap, 0.0), 44.0, "prev", crate::tr!("ui-previous"));
    icon_at(ui, c - vec2(gap, 0.0), icon::SKIP_BACK, 22.0, white);
    if live(&prev) && enabled {
        app.prev();
    }
    let next = btn(ui, c + vec2(gap, 0.0), 44.0, "next", crate::tr!("ui-next"));
    icon_at(ui, c + vec2(gap, 0.0), icon::SKIP_FORWARD, 22.0, white);
    if live(&next) && enabled {
        app.next();
    }
    let play = btn(ui, c, 56.0, "play", if app.playing() { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
    ui.painter().circle_filled(c, 26.0, white);
    play_glyph(app, ui, c, 1.3, Color32::BLACK.gamma_multiply(reveal), now);
    if live(&play) && enabled {
        app.toggle();
    }

    // Top right: close (with no system frame to have one), the full window, pin.
    let mut x = r.right() - 22.0;
    let mut corner = |ui: &mut Ui, glyph: char, key: &str, name: &str| -> bool {
        let resp = btn(ui, pos2(x, r.top() + 22.0), 32.0, key, name);
        icon_at(ui, pos2(x, r.top() + 22.0), glyph, 16.0, white);
        x -= 36.0;
        live(&resp)
    };
    if own_close_button() && corner(ui, icon::X, "close", crate::tr!("ui-close")) {
        close_window(app, &ctx);
    }
    if corner(ui, icon::MAXIMIZE_2, "full", &crate::tr!("player-with-shortcut", action = crate::tr!("player-full-window"), key = "Ctrl+M")) {
        app.actions.push(Action::Mini(false));
    }
    let pinned = app.mini.pinned;
    if corner(ui, if pinned { icon::PIN } else { icon::PIN_OFF }, "pin", if pinned { crate::tr!("ui-unpin-window") } else { crate::tr!("settings-keep-on-top") }) {
        app.mini.set_pinned(&ctx, !pinned);
    }

    let mut faded = ui.new_child(egui::UiBuilder::new().max_rect(r));
    faded.multiply_opacity(reveal);
    seek_line(app, &mut faded, r, track.as_ref());
}

fn own_close_button() -> bool {
    cfg!(target_os = "macos") || titlebar::custom()
}

/// What the mini player's × does.
fn close_window(app: &mut App, ctx: &egui::Context) {
    match CLOSE {
        CloseButton::LikeFullWindow => ctx.send_viewport_cmd(ViewportCommand::Close),
        CloseButton::Expand => app.actions.push(Action::Mini(false)),
    }
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct HyprState {
    floated_by_us: bool,
    pinned_by_us: bool,
}

#[cfg(target_os = "linux")]
#[derive(Debug, PartialEq, Eq)]
struct HyprPlan {
    set_floating: Option<bool>,
    toggle_pin: bool,
}

#[cfg(target_os = "linux")]
impl HyprState {
    /// Decide what Hyprland float/pin actions to dispatch given the window's current
    /// `(floating, pinned)` state and whether mini mode / pinning is desired.
    /// Tracks whether we were the ones who floated or pinned the window so pre-existing
    /// floating or pinned windows are left untouched on exit.
    fn plan(&mut self, floating: bool, pinned: bool, mini: bool, want_pin: bool) -> HyprPlan {
        let mut set_floating = None;
        let mut toggle_pin = false;
        if mini {
            if !floating {
                set_floating = Some(true);
                self.floated_by_us = true;
            }
            if want_pin {
                if !pinned {
                    toggle_pin = true;
                    self.pinned_by_us = true;
                }
            } else if pinned && self.pinned_by_us {
                toggle_pin = true;
                self.pinned_by_us = false;
            }
        } else {
            if self.pinned_by_us {
                self.pinned_by_us = false;
                if pinned {
                    toggle_pin = true;
                }
            }
            if self.floated_by_us {
                self.floated_by_us = false;
                if floating {
                    set_floating = Some(false);
                }
            }
        }
        HyprPlan { set_floating, toggle_pin }
    }
}

#[cfg(all(target_os = "linux", not(test)))]
static LAST_HYPR_TARGET: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(all(target_os = "linux", not(test)))]
static PRE_MINI_TILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(all(target_os = "linux", not(test)))]
fn hypr_record_pre_mini() {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return;
    }
    let tiled = hypr_client_flags().is_some_and(|(floating, _)| !floating);
    PRE_MINI_TILED.store(tiled, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(all(target_os = "linux", not(test)))]
fn hypr_sync_request(mini: bool, pin: bool) {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return;
    }
    let want = if !mini {
        0u8
    } else if pin {
        2
    } else {
        1
    };
    if LAST_HYPR_TARGET.swap(want, std::sync::atomic::Ordering::Relaxed) != want {
        std::thread::spawn(hypr_apply_latest);
    }
}

#[cfg(all(target_os = "linux", not(test)))]
fn hypr_client_flags() -> Option<(bool, bool)> {
    let out = std::process::Command::new("hyprctl")
        .args(["clients", "-j"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let clients: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let c = clients.as_array()?.iter().find(|c| c.get("class").and_then(|v| v.as_str()) == Some("ytm-rs"))?;
    let floating = c.get("floating").and_then(|v| v.as_bool()).unwrap_or(false);
    let pinned = c.get("pinned").and_then(|v| v.as_bool()).unwrap_or(false);
    Some((floating, pinned))
}

#[cfg(all(target_os = "linux", not(test)))]
fn hypr_dispatch(cmd: &str, arg: Option<&str>) -> bool {
    let mut c = std::process::Command::new("hyprctl");
    c.arg("dispatch").arg(cmd);
    if let Some(arg) = arg {
        c.arg(arg);
    }
    c.stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .is_ok_and(|o| o.status.success() && o.stdout.trim_ascii() == b"ok")
}

#[cfg(all(target_os = "linux", not(test)))]
fn hypr_set_floating(floating: bool) {
    let (classic, lua) = if floating {
        ("setfloating", "hl.dsp.window.float({ action = \"set\", window = \"class:ytm-rs\" })")
    } else {
        ("settiled", "hl.dsp.window.float({ action = \"unset\", window = \"class:ytm-rs\" })")
    };
    if !hypr_dispatch(classic, Some("class:ytm-rs")) {
        hypr_dispatch(lua, None);
    }
}

#[cfg(all(target_os = "linux", not(test)))]
fn hypr_toggle_pin() {
    if !hypr_dispatch("pin", Some("class:ytm-rs")) {
        hypr_dispatch("hl.dsp.window.pin({ window = \"class:ytm-rs\" })", None);
    }
}

#[cfg(all(target_os = "linux", not(test)))]
fn hypr_apply_latest() {
    // Serialize transitions so rapid mini-player/pin toggles cannot leave the window half-updated.
    static HYPR_LOCK: std::sync::Mutex<HyprState> = std::sync::Mutex::new(HyprState {
        floated_by_us: false,
        pinned_by_us: false,
    });
    let mut state = HYPR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let target = LAST_HYPR_TARGET.load(std::sync::atomic::Ordering::Relaxed);
    let (mini, want_pin) = (target != 0, target == 2);
    let Some((floating, pinned)) = hypr_client_flags() else { return };
    let was_tiled = mini && PRE_MINI_TILED.swap(false, std::sync::atomic::Ordering::Relaxed);
    let plan = state.plan(if was_tiled { false } else { floating }, pinned, mini, want_pin);
    if mini {
        let mut now_floating = floating;
        if let Some(f) = plan.set_floating && f != floating {
            hypr_set_floating(f);
            now_floating = hypr_client_flags().is_some_and(|(fl, _)| fl);
        }
        if plan.toggle_pin {
            if now_floating {
                hypr_toggle_pin();
            } else {
                state.pinned_by_us = false;
            }
        }
    } else {
        if plan.toggle_pin {
            hypr_toggle_pin();
        }
        if let Some(f) = plan.set_floating {
            hypr_set_floating(f);
        }
    }
}

/// The song's length in seconds: its stream's, else what it's listed with, else 0.
/// The song's cover at `art`, dissolving from the last song's (see [`super::cover_fade`]).
fn cover(ui: &mut Ui, place: &str, art: Rect, t: &crate::model::Track, radius: f32) {
    let px = (art.width() * ui.ctx().pixels_per_point()) as u32;
    super::cover_fade::show(ui, place, t, |ui, t| widgets::paint_song_cover_shown(ui, art, t, radius, px));
}

fn song_length(app: &App, track: Option<&crate::model::Track>) -> f32 {
    if app.is_live() {
        return 0.0;
    }
    app.audio.status.duration().map(|d| d.as_secs_f32()).or(track.and_then(|t| t.duration).map(|d| d as f32)).unwrap_or(0.0)
}

/// A line along the bottom; thicker on hover, with the time under the pointer.
fn seek_line(app: &mut App, ui: &mut Ui, r: Rect, track: Option<&crate::model::Track>) {
    let status = app.audio.status.clone();
    let live = app.is_live();
    let total = song_length(app, track);
    let pos = app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0));
    let hit = Rect::from_min_max(pos2(r.left(), r.bottom() - 10.0), r.max);
    let resp = ui.interact(hit, ui.scope_id().with("mini-seek"), Sense::click_and_drag());
    let resp = if total > 0.0 { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    resp.widget_info(|| egui::WidgetInfo::slider(total > 0.0, pos as f64, crate::tr!("ui-seek")));
    if !live {
        app.seek_wheel.hover(&resp);
    }
    let h = theme::anim_bool(ui.ctx(), "mini-seek-h", (live || total > 0.0) && (resp.hovered() || resp.dragged()), 0.15);
    let thick = 4.0 + 2.0 * h;
    let line = Rect::from_min_max(pos2(r.left(), r.bottom() - thick), r.max);
    ui.painter().rect_filled(line, 0.0, theme::glass(0.2));
    if live {
        ui.painter().rect_filled(line, 0.0, theme::RED);
        if h > 0.0 {
            let size = widgets::live_badge_size(ui, theme::semibold(11.5)) + vec2(12.0, 5.0);
            let bg = Rect::from_center_size(pos2(r.center().x, line.top() - 13.0), size);
            ui.painter().rect_filled(bg, theme::menu_radius() as f32, theme::shade(0.8).gamma_multiply(h));
            widgets::live_badge_at(ui, bg.center(), egui::Align2::CENTER_CENTER, theme::semibold(11.5), Color32::WHITE.gamma_multiply(h));
        }
        return;
    }
    let frac = if total > 0.0 { pos / total } else { 0.0 };
    ui.painter().rect_filled(Rect::from_min_size(line.min, vec2(line.width() * frac, thick)), 0.0, app.accent_color());
    super::ab_loop::paint_loop(app, ui, line, total, pos, 0.0, theme::text());
    super::ab_loop::loop_menu(app, ui, &resp, line, total, pos);
    let at = |p: Pos2| ((p.x - r.left()) / r.width()).clamp(0.0, 1.0) * total;
    if h > 0.0
        && let Some(p) = resp.hover_pos().or(resp.interact_pointer_pos())
    {
        // With the time left on, what would be left from there.
        let txt = super::fmt_running(at(p), total, app.time_left);
        let g = widgets::time_galley(ui, &txt, theme::semibold(11.5), Color32::WHITE);
        let half = g.size().x / 2.0 + 6.0;
        let x = p.x.clamp(r.left() + half + 2.0, r.right() - half - 2.0);
        let bg = Rect::from_center_size(pos2(x, line.top() - 13.0), g.size() + vec2(12.0, 5.0));
        ui.painter().rect_filled(bg, theme::menu_radius() as f32, theme::shade(0.8).gamma_multiply(h));
        ui.painter().galley(bg.min + vec2(6.0, 2.5), g, Color32::WHITE.gamma_multiply(h));
    }
    if total > 0.0
        && let Some(p) = resp.interact_pointer_pos()
    {
        if resp.dragged_by(egui::PointerButton::Primary) {
            app.seek_drag = Some(at(p));
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) || resp.clicked() {
            app.seek_drag = None;
            app.actions.push(Action::Seek(at(p)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_falls_back_to_romanization_or_original_per_line() {
        use super::super::karaoke::Roman;
        let mut lines = [Some(Roman::Text("asa")), Some(Roman::Text("yoru")), None, None];
        pill_lines(&mut lines, &[Some("morning"), None, Some(" "), Some("wind")]);
        assert_eq!(lines.map(|line| line.map(Roman::text)), [Some("morning"), Some("yoru"), None, Some("wind")]);
    }

    fn playlist_card(id: &str, title: &str) -> crate::model::Card {
        crate::model::Card {
            title: title.into(), subtitle: String::new(), thumbs: vec![], target: crate::model::Target::Playlist(id.into()),
            round: false, links: vec![], album: None, album_explicit: false,
        }
    }

    #[test]
    fn picker_follows_edits_deletion_undo_and_pins_during_search() {
        use crate::model::Target;
        let mut picker = PlaylistPicker::default();
        let mut cards = vec![playlist_card("PL1", "Été Mix"), playlist_card("PL2", "夜"), playlist_card("PL3", "Mix été")];
        let pinned = ["PL3".into(), "PL1".into()];
        assert_eq!(picker.rows(&cards, &pinned), [2, 0, 1]);
        picker.query = "  mix  ETE ".into();
        assert_eq!(picker.rows(&cards, &pinned), [2, 0]);
        assert_eq!(picker.rows(&cards, &[]), [0, 2]);
        cards[0].title = "夕方".into();
        assert_eq!(picker.rows(&cards, &pinned), [2]);
        let deleted = cards.remove(2);
        assert!(picker.rows(&cards, &pinned).is_empty());
        cards.insert(0, deleted);
        assert_eq!(picker.rows(&cards, &pinned), [0]);
        cards[0].target = Target::Artist("PL3".into());
        assert!(picker.rows(&cards, &pinned).is_empty());
        cards[0].target = Target::Playlist("LM".into());
        picker.query = "  ".into();
        assert_eq!(picker.rows(&cards, &pinned), [1, 2]);
        cards.swap(1, 2);
        picker.query = "夜".into();
        assert_eq!(picker.rows(&cards, &pinned), [1]);
        assert!(picker.rows(&[], &pinned).is_empty());
        assert_eq!(picker.rows(&cards, &pinned), [1]);
    }

    #[test]
    fn picker_agrees_with_the_full_window_during_typing_and_reload() {
        let mut picker = PlaylistPicker::default();
        let mut cards = vec![playlist_card("PL1", "Chill Été"), playlist_card("PL2", "Morning"), playlist_card("PL3", "夜の歌")];
        let pinned = ["PL3".into(), "PL1".into()];
        for (n, query) in ["", "ch", "chill ete", "ETE", "", "ETE", "夜", "歌", "none", " ", "chill"].iter().enumerate() {
            if n == 5 { cards[0].title = "Evening".into(); }
            if n == 7 { cards.rotate_left(1); }
            picker.query = query.to_string();
            let expected: Vec<_> = super::super::collections::pinned_first(&pinned, &cards, 0..cards.len()).into_iter()
                .filter(|&i| super::super::find::has_words(&cards[i].title, query))
                .collect();
            assert_eq!(picker.rows(&cards, &pinned), expected, "{query}");
            assert_eq!(picker.rows(&cards, &pinned), expected, "redraw {query}");
        }
    }

    #[test]
    fn playlist_click_tracks_the_id_after_scrolling_and_reordering() {
        use egui::{Event, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, "Inter", &[]);
        let mut cards: Vec<_> = (0..500).map(|i| playlist_card(&format!("PL{i}"), &format!("Music {i}"))).collect();
        let mut picker = PlaylistPicker::default();
        let mut frame = |cards: &[crate::model::Card], row: usize, button: Option<bool>| {
            let pos = pos2(50.0, 18.0);
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(256.0, 180.0))), ..Default::default() };
            input.events.push(Event::PointerMoved(pos));
            if let Some(pressed) = button {
                input.events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            }
            let mut picked = None;
            ctx.run_ui(input, |ui| {
                widgets::menu_body(ui, MENU_W);
                let offset = row as f32 * (pick_row_height() + ui.spacing().item_spacing.y);
                let list = egui::ScrollArea::vertical().max_height(144.0).vertical_scroll_offset(offset);
                picked = pick_rows(ui, list, cards, picker.rows(cards, &[]));
            }).textures_delta.clear();
            picked
        };
        frame(&cards, 0, None);
        frame(&cards, 250, None);
        frame(&cards, 250, Some(true));
        assert_eq!(frame(&cards, 250, Some(false)).as_deref(), Some("PL250"));
        frame(&cards, 250, Some(true));
        cards.swap(250, 251);
        assert_eq!(frame(&cards, 250, Some(false)), None);
        frame(&cards, 0, None);
        frame(&cards, 0, Some(true));
        assert_eq!(frame(&cards, 0, Some(false)).as_deref(), Some("PL0"));
    }

    #[test]
    fn mini_labels_follow_in_place_edits_and_the_empty_state() {
        use crate::model::{Link, Track};
        let mut buf = String::new();
        let artist = |name: &str| Link { name: name.into(), id: None };
        let mut track = Track { id: "song".into(), title: "First".into(), artists: vec![artist("A")], ..Default::default() };
        assert_eq!(display_text(Some(&track), &mut buf), ("First", "A"));
        track.title = "Updated".into();
        track.artists = vec![artist("B"), artist("C")];
        assert_eq!(display_text(Some(&track), &mut buf), ("Updated", "B, C"));
        track.artists.reverse();
        assert_eq!(display_text(Some(&track), &mut buf), ("Updated", "C, B"));
        track.artists.clear();
        assert_eq!(display_text(Some(&track), &mut buf), ("Updated", ""));
        track.id.clear();
        assert_eq!(display_text(None, &mut buf), (crate::tr!("player-nothing-playing"), ""));
        assert_eq!(display_text(Some(&track), &mut buf), ("Updated", ""));
    }

    #[test]
    fn picture_in_picture_takes_the_videos_shape_within_its_limits() {
        let wide = 16.0 / 9.0;
        // A 4:3 video in the first 16:9 window: the width stays.
        assert_eq!(in_shape(4.0 / 3.0, vec2(480.0, 270.0), false, VIDEO_MIN, VIDEO_MAX), vec2(480.0, 360.0));
        // Made taller: the height stays.
        assert_eq!(in_shape(wide, vec2(480.0, 360.0), true, VIDEO_MIN, VIDEO_MAX), vec2(640.0, 360.0));
        // Never past the limits, in either direction, and still the video's shape.
        assert_eq!(in_shape(wide, vec2(2000.0, 100.0), false, VIDEO_MIN, VIDEO_MAX), vec2(1280.0, 720.0));
        assert_eq!(in_shape(wide, vec2(100.0, 100.0), false, VIDEO_MIN, VIDEO_MAX), vec2(240.0, 135.0));
        // A tall video can't be wider than the tallest window allows.
        let tall = in_shape(9.0 / 16.0, vec2(480.0, 270.0), false, VIDEO_MIN, VIDEO_MAX);
        assert!(tall.y <= VIDEO_MAX.y + 0.01 && (tall.x / tall.y - 9.0 / 16.0).abs() < 0.001);
    }

    #[test]
    fn the_side_a_resize_changed_more_is_the_one_kept() {
        assert!(height_led(vec2(480.0, 270.0), vec2(490.0, 400.0)));
        assert!(!height_led(vec2(480.0, 270.0), vec2(700.0, 280.0)));
        // Both by the same share: the width.
        assert!(!height_led(vec2(400.0, 200.0), vec2(800.0, 400.0)));
    }

    #[test]
    fn first_place_is_the_work_areas_corner() {
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(2560.0, 1400.0));
        let p = corner_place(area, Vec2::ZERO, 1.0, 1.0);
        assert_eq!((p.x, p.y, p.w, p.h), (2560.0 - 400.0 - 16.0, 1400.0 - 112.0 - 16.0, SIZE.x, SIZE.y));
        // Scaled: pixels grow with the scale, points don't.
        let p = corner_place(area, vec2(0.0, 0.0), 1.5, 1.0);
        assert_eq!((p.x, p.y, p.w), (2560.0 - 600.0 - 24.0, 1400.0 - 168.0 - 24.0, SIZE.x));
        // A second monitor left of the main one has negative coordinates.
        let left = Rect::from_min_max(pos2(-1920.0, 100.0), pos2(0.0, 1140.0));
        let p = corner_place(left, vec2(2.0, 2.0), 1.0, 1.0);
        assert_eq!((p.x, p.y), (-402.0 - 16.0, 1140.0 - 114.0 - 16.0));
        // Never past the area's top left, however small it is.
        let tiny = Rect::from_min_max(pos2(10.0, 20.0), pos2(200.0, 50.0));
        let p = corner_place(tiny, Vec2::ZERO, 1.0, 1.0);
        assert_eq!((p.x, p.y), (10.0, 20.0));
        // Zoomed in, a point is bigger: the strip still ends at the margin.
        let p = corner_place(area, Vec2::ZERO, 1.0, 2.0);
        assert_eq!((p.x, p.y, p.zoom), (2560.0 - 800.0 - 16.0, 1400.0 - 224.0 - 16.0, 2.0));
    }

    #[test]
    fn the_pill_keeps_its_screen_edge_through_hover_expansion() {
        let (win, ppp) = (Rect::from_min_size(Pos2::ZERO, PILL_WINDOW), 1.5);
        let shape = |width, alignment| region(pill_rect(win, width, alignment), PILL_HEIGHT / 2.0, ppp);
        let open = shape(PILL_OPEN, 0.0);
        assert_eq!(shape(PILL_OPEN, 1.0), open);
        for width in [PILL_REST, (PILL_REST + PILL_OPEN) / 2.0] {
            let left = shape(width, 0.0);
            let right = shape(width, 1.0);
            assert_eq!(left.0, open.0);
            assert!(left.2 < open.2);
            assert_eq!(right.2, open.2);
            assert!(right.0 > open.0);
        }
        assert_eq!(open, (0, (PILL_PAD * ppp).floor() as i32, (PILL_WINDOW.x * ppp).ceil() as i32, ((PILL_PAD + PILL_HEIGHT + 2.0) * ppp).ceil() as i32, 87));
        // The pill is in the middle of its window, and the card reaches from it to either
        // end: the window is the same for both.
        let pill = pill_rect(win, PILL_OPEN, 1.0);
        assert_eq!(pill.top() - win.top(), win.bottom() - pill.bottom());
        let (up, down) = (card_rect(win, true, 1.0), card_rect(win, false, 1.0));
        assert_eq!((up.top(), down.top()), (win.top() + 1.0, pill.top()));
        assert_eq!(up.right(), win.right() - 1.0);
        assert_eq!(card_rect(win, true, 0.0).left(), win.left() + 1.0);
        if card_available() {
            assert_eq!((up.bottom(), down.top(), down.bottom()), (pill.bottom(), pill.top(), win.bottom() - 1.0));
        }
    }

    #[test]
    fn saved_narrower_pill_stays_on_screen_at_either_edge() {
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0));
        let (old_w, new_w) = (292.0, 370.0);
        // Left corner: stays near the left edge instead of shifting 60 px off-screen.
        let left_x = adjust_pill_x(18.0, old_w, new_w, 1.0, Some(area));
        assert!(left_x >= 0.0 && (left_x - 18.0).abs() < 2.0, "left_x={left_x}");
        // Right corner: shifts left so the right edge stays flush with the screen.
        let right_old = 1920.0 - 18.0 - old_w;
        let right_x = adjust_pill_x(right_old, old_w, new_w, 1.0, Some(area));
        assert!(((right_x + new_w) - (right_old + old_w)).abs() < 2.0, "right_x={right_x}");
        // Middle of the edge: stays centered.
        let mid_old = (1920.0 - old_w) / 2.0;
        let mid_x = adjust_pill_x(mid_old, old_w, new_w, 1.0, Some(area));
        assert!(((mid_x + new_w / 2.0) - 960.0).abs() < 1.0, "mid_x={mid_x}");
        // Without work_area (X11 fallback): left-edge pill doesn't shift off-screen, right-edge still shifts.
        assert_eq!(adjust_pill_x(18.0, old_w, new_w, 1.0, None), 18.0);
        assert_eq!(adjust_pill_x(right_old, old_w, new_w, 1.0, None), right_old + (old_w - new_w));
        // Second monitor (outside main `area`): stays on its own monitor instead of clamping into `area`.
        let second_x = 1920.0 + 1600.0;
        let second_area = Some(area).filter(|a| a.contains(pos2(second_x + old_w * 0.5, 500.0)));
        assert!(second_area.is_none());
        assert_eq!(adjust_pill_x(second_x, old_w, new_w, 1.0, second_area), second_x + (old_w - new_w));
    }

    #[test]
    fn a_lost_full_window_is_centred() {
        let area = Rect::from_min_max(pos2(1920.0, 0.0), pos2(3840.0, 1040.0));
        let p = centered(area, vec2(1200.0, 780.0), Vec2::ZERO, 1.0, 1.0);
        assert_eq!((p.x, p.y, p.w, p.h), (1920.0 + 360.0, 130.0, 1200.0, 780.0));
        // Bigger than the area: its top left stays on it.
        let p = centered(area, vec2(1000.0, 800.0), Vec2::ZERO, 2.0, 1.0);
        assert_eq!((p.x, p.y), (1920.0, 0.0));
    }

    #[test]
    fn a_full_window_below_its_minimum_is_never_kept() {
        let mut m = Mini::load(|_| None);
        m.screens = Screens {
            on_a_monitor: |_| true,
            work_area: || Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0))),
            work_area_for: |_, _| Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0))),
        };
        let ok = Place { x: 10.0, y: 20.0, w: 900.0, h: 600.0, scale: 1.0, zoom: 1.0 };
        assert_eq!(m.full_place(ok, Vec2::ZERO), ok);
        // The strip's size: the default size, centered on the monitor.
        let strip = Place { w: SIZE.x, h: SIZE.y, ..ok };
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0));
        assert_eq!(m.full_place(strip, Vec2::ZERO), centered(area, vec2(1200.0, 780.0), Vec2::ZERO, 1.0, 1.0));
        // A small monitor: what fits, never below the minimum.
        m.screens.work_area = || Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0)));
        let p = m.full_place(strip, Vec2::ZERO);
        assert_eq!((p.w, p.h), (900.0, 630.0));
        m.screens.work_area = || Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(700.0, 500.0)));
        assert_eq!(m.full_place(strip, Vec2::ZERO).size(), Vec2::from(crate::MIN_SIZE));
        // No monitor to go by: its place, at least the minimum size.
        m.screens.work_area = || None;
        assert_eq!(m.full_place(strip, Vec2::ZERO), Place { w: 640.0, h: 480.0, ..strip });
        // Once repaired, that place is what's saved, maximized or not; a switch takes over.
        assert_eq!(m.full_window(), None);
        m.repaired = Some((ok, true));
        assert_eq!(m.full_window(), Some(ok.eframe_window(true)));
        m.restored_max = Some(strip);
        assert_eq!(m.full_window(), Some(strip.eframe_window(true)));
    }

    #[test]
    fn remembered_sizes_stay_in_limits() {
        let p = Place { x: 5.0, y: 6.0, w: 2000.0, h: 300.0, scale: 1.25, zoom: 1.0 };
        assert_eq!(clamp_size(p), Place { w: MAX_W, h: SIZE.y, ..p });
        assert_eq!(clamp_size(Place { w: 10.0, ..p }).w, MIN_W);
    }

    /// The Up next list grows the strip's window and its limits, and switching modes
    /// closes it, so the strip opens at its usual height next time.
    #[test]
    fn up_next_grows_the_strip_and_switching_modes_closes_it() {
        let ctx = egui::Context::default();
        let mut mini = Mini::load(|_: &str| None);
        let heights = |mini: &mut Mini, on: bool| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| mini.set_up_next(ui.ctx(), on));
            out.textures_delta.clear();
            out.viewport_output
                .values()
                .flat_map(|v| &v.commands)
                .filter_map(|c| match c {
                    ViewportCommand::MinInnerSize(s) | ViewportCommand::MaxInnerSize(s) | ViewportCommand::InnerSize(s) => Some(s.y),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(heights(&mut mini, true), [SIZE.y + UP_NEXT_H; 3]);
        assert_eq!(heights(&mut mini, false), [SIZE.y; 3]);
        mini.set_up_next(&ctx, true);
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| mini.toggle(ui.ctx(), 0.0, false));
        assert!(!mini.up_next);
    }

    /// A frame's input with the window at `outer` (points, the scale 1) and its inside
    /// `inner` big.
    fn at(outer: Rect, inner: Vec2) -> egui::RawInput {
        let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, inner)), ..Default::default() };
        let info = egui::ViewportInfo {
            outer_rect: Some(outer),
            inner_rect: Some(Rect::from_min_size(outer.min, inner)),
            native_pixels_per_point: Some(1.0),
            ..Default::default()
        };
        raw.viewports.insert(egui::ViewportId::ROOT, info);
        raw
    }

    fn moves(out: &egui::FullOutput) -> Vec<Pos2> {
        out.viewport_output
            .values()
            .flat_map(|v| &v.commands)
            .filter_map(|c| match c {
                ViewportCommand::OuterPosition(p) => Some(*p),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn up_next_moves_up_only_as_far_as_the_list_needs() {
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0));
        // In the corner, 16 above the taskbar: up by the list's height less those 16.
        let corner = Rect::from_min_size(pos2(1504.0, 912.0), SIZE);
        assert_eq!(lift_for(corner, UP_NEXT_H, area), UP_NEXT_H - 16.0);
        // With room below: not at all.
        assert_eq!(lift_for(corner.translate(vec2(0.0, -500.0)), UP_NEXT_H, area), 0.0);
        // On a short screen: never past its top.
        let short = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 300.0));
        assert_eq!(lift_for(Rect::from_min_size(pos2(0.0, 150.0), SIZE), UP_NEXT_H, short), 150.0);
        // Already partly under the taskbar (moved there by hand): back above it.
        assert_eq!(lift_for(corner.translate(vec2(0.0, 40.0)), UP_NEXT_H, area), UP_NEXT_H + 24.0);
    }

    /// Opened by the taskbar, the list moves the window up; closing it moves it back down,
    /// unless it was moved meanwhile, and the place kept is the one from before.
    #[test]
    fn up_next_by_the_taskbar_moves_back_unless_dragged() {
        let ctx = egui::Context::default();
        let corner = Rect::from_min_size(pos2(1504.0, 912.0), SIZE);
        let lift = UP_NEXT_H - 16.0;
        let lifted = corner.translate(vec2(0.0, -lift));
        let open = |mini: &mut Mini, outer: Rect, on: bool| {
            let inner = outer.size();
            let mut out = ctx.run_ui(at(outer, inner), |ui| mini.set_up_next(ui.ctx(), on));
            out.textures_delta.clear();
            moves(&out)
        };
        let mut mini = Mini::load(|_: &str| None);
        mini.on = true;
        mini.work_area = Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0)));
        assert_eq!(open(&mut mini, corner, true), [lifted.min]);
        assert_eq!(mini.up_next_lift, Some(UpNextLift { lift, at: lifted.min, seen: false }));
        // On X11, the next frame can still report the old pre-lift position before the WM
        // moves the window: `tick` must not mistake that for a user drag.
        let mut out = ctx.run_ui(at(corner, corner.size()), |ui| mini.tick(ui.ctx(), 0.0, false));
        out.textures_delta.clear();
        assert_eq!(mini.up_next_lift, Some(UpNextLift { lift, at: lifted.min, seen: false }));
        // Once seen at the lifted position, `seen` flips true and saved place stays unlifted.
        let grown = Rect::from_min_size(lifted.min, SIZE + vec2(0.0, UP_NEXT_H));
        let mut out = ctx.run_ui(at(grown, grown.size()), |ui| {
            mini.tick(ui.ctx(), 0.016, false);
            let p = Place { x: lifted.min.x, y: lifted.min.y, w: SIZE.x, h: SIZE.y, scale: 1.0, zoom: 1.0 };
            assert_eq!(mini.unlifted(ui.ctx(), p).y, corner.min.y);
        });
        out.textures_delta.clear();
        assert_eq!(mini.up_next_lift, Some(UpNextLift { lift, at: lifted.min, seen: true }));
        assert_eq!(open(&mut mini, grown, false), [corner.min]);
        assert_eq!(mini.up_next_lift, None);

        // Dragged while open (after reaching the lifted position): stays where put.
        assert_eq!(open(&mut mini, corner, true), [lifted.min]);
        let mut out = ctx.run_ui(at(grown, grown.size()), |ui| mini.tick(ui.ctx(), 0.032, false));
        out.textures_delta.clear();
        assert_eq!(mini.up_next_lift, Some(UpNextLift { lift, at: lifted.min, seen: true }));
        let dragged = Rect::from_min_size(pos2(800.0, 400.0), grown.size());
        let mut out = ctx.run_ui(at(dragged, dragged.size()), |ui| {
            mini.tick(ui.ctx(), 0.048, false);
            let p = Place { x: 800.0, y: 400.0, w: SIZE.x, h: SIZE.y, scale: 1.0, zoom: 1.0 };
            assert_eq!(mini.unlifted(ui.ctx(), p), p);
        });
        out.textures_delta.clear();
        assert_eq!(mini.up_next_lift, None);
        assert_eq!(open(&mut mini, dragged, false), []);
        assert_eq!(mini.up_next_lift, None);

        // With room below, it never moves.
        let high = corner.translate(vec2(0.0, -500.0));
        assert_eq!(open(&mut mini, high, true), []);
        assert_eq!(open(&mut mini, Rect::from_min_size(high.min, grown.size()), false), []);
    }

    /// A zoom (or another monitor's scale) asks for the strip's size again: with the list
    /// while it's open. Its saved place keeps the strip's own height all the same.
    #[test]
    fn a_zoom_keeps_the_open_list_and_its_height_is_never_saved() {
        struct Store(std::collections::HashMap<String, String>);
        impl eframe::Storage for Store {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.to_owned(), value);
            }
            fn remove_string(&mut self, key: &str) {
                self.0.remove(key);
            }
            fn flush(&mut self) {}
        }
        let ctx = egui::Context::default();
        let mut mini = Mini::load(|_: &str| None);
        let tall = SIZE.y + UP_NEXT_H;
        (mini.on, mini.up_next) = (true, true);
        mini.place = Some(Place { x: 100.0, y: 100.0, w: SIZE.x, h: SIZE.y, scale: 1.0, zoom: 1.0 });
        // Its limits were last sent at another scale.
        mini.limits_scale = Some(2.0);
        let outer = Rect::from_min_size(pos2(100.0, 100.0), vec2(SIZE.x, tall));
        let mut out = ctx.run_ui(at(outer, outer.size()), |ui| mini.tick(ui.ctx(), 0.0, false));
        out.textures_delta.clear();
        let heights: Vec<f32> = out
            .viewport_output
            .values()
            .flat_map(|v| &v.commands)
            .filter_map(|c| match c {
                ViewportCommand::MinInnerSize(s) | ViewportCommand::MaxInnerSize(s) | ViewportCommand::InnerSize(s) => Some(s.y),
                _ => None,
            })
            .collect();
        assert_eq!(heights, [tall; 3]);
        assert_eq!(mini.place.map(|p| p.h), Some(SIZE.y));
        let mut store = Store(Default::default());
        mini.save(&mut store);
        let saved: Place = serde_json::from_str(&store.0["mini_window"]).unwrap();
        assert_eq!(saved.h, SIZE.y);
        // Closed, the strip's own height again.
        assert_eq!(mini.strip_h(), tall);
        mini.up_next = false;
        assert_eq!(mini.strip_h(), SIZE.y);
    }

    /// The list starts at the top again for another song, and for a queue replaced or
    /// reshuffled with the same song playing, the empty list's state included.
    #[test]
    fn up_next_scrolls_back_up_when_the_queue_changes() {
        let key = |index: Option<usize>, ids: &[u64]| up_next_key(index, ids.len(), |i| ids.get(i).copied());
        let queue = [1, 2, 3, 4, 5];
        assert_eq!(key(Some(1), &queue), key(Some(1), &queue));
        // The next song.
        assert_ne!(key(Some(1), &queue), key(Some(2), &queue));
        // Reshuffled, the same song playing at the same place.
        assert_ne!(key(Some(1), &queue), key(Some(1), &[1, 2, 5, 3, 4]));
        // Replaced by another queue as long, the same song at the same place.
        assert_ne!(key(Some(1), &queue), key(Some(1), &[9, 2, 8, 7, 6]));
        // Songs added at the end.
        assert_ne!(key(Some(1), &queue), key(Some(1), &[1, 2, 3, 4, 5, 6]));
        // On the last song the list is empty, and a song joining after it still counts.
        assert_ne!(key(Some(4), &queue), key(Some(4), &[1, 2, 3, 4, 5, 6]));
        // Two songs in the middle swapped: first, next and last stay the same.
        assert_ne!(key(Some(0), &[1, 2, 3, 4, 5, 6]), key(Some(0), &[1, 2, 4, 3, 5, 6]));
        // One song in the middle replaced by another.
        assert_ne!(key(Some(0), &[1, 2, 3, 4, 5, 6]), key(Some(0), &[1, 2, 3, 9, 5, 6]));
        // Songs already played don't count.
        assert_eq!(key(Some(2), &[1, 2, 3, 4, 5]), key(Some(2), &[2, 1, 3, 4, 5]));
        assert_ne!(key(None, &[]), key(None, &[1]));
    }

    /// A saved place moves using the scale the platform takes the position in: its own
    /// monitor's on macOS, the current window's elsewhere.
    #[test]
    fn a_place_moves_in_the_scale_the_platform_uses() {
        let on_2x = Place { x: 3000.0, y: 900.0, w: 292.0, h: 58.0, scale: 2.0, zoom: 1.0 };
        #[cfg(target_os = "macos")]
        {
            assert_eq!(place_pos(on_2x, 1.0, 1.5), pos2(1500.0, 450.0));
            assert_eq!(place_pos(on_2x, 2.0, 1.5), pos2(750.0, 225.0));
        }
        #[cfg(not(target_os = "macos"))]
        {
            assert_eq!(place_pos(on_2x, 1.0, 1.5), pos2(2000.0, 600.0));
            assert_eq!(place_pos(on_2x, 2.0, 3.0), pos2(1000.0, 300.0));
        }
    }

    #[test]
    fn a_strip_saved_at_another_zoom_keeps_its_height() {
        // Saved at 100% (with a short height, as one could be), opened at 125%: the same
        // size in points, so it doesn't creep over zoom round trips, and its own height.
        let p = Place { x: 0.0, y: 0.0, w: 500.0, h: 89.6, scale: 1.0, zoom: 1.0 };
        assert_eq!(go_size(p, 1.25, true), vec2(500.0, SIZE.y));
        assert_eq!(go_size(Place { zoom: 1.25, ..p }, 1.0, true), vec2(500.0, SIZE.y));
        // And in its width limits.
        assert_eq!(go_size(Place { w: 10.0, ..p }, 1.25, true), vec2(MIN_W, SIZE.y));
        // The full window keeps its size in pixels.
        assert_eq!(go_size(Place { w: 1250.0, h: 1000.0, ..p }, 1.25, false), vec2(1000.0, 800.0));
    }

    #[test]
    fn full_window_is_saved_in_eframes_format() {
        let p = Place { x: 814.0, y: -183.0, w: 1200.0, h: 812.0, scale: 1.0, zoom: 1.0 };
        assert_eq!(
            p.eframe_window(false),
            "(normal_geometry:(outer_position_pixels:Some((x:814.0,y:-183.0)),scale_factor:1.0,inner_size_points:(x:1200.0,y:812.0)),fullscreen:false,maximized:false)"
        );
        let s = p.eframe_window(true);
        assert!(s.ends_with("maximized:true)"));
    }

    #[test]
    fn places_round_trip_through_settings() {
        let p = Place { x: -1500.0, y: 900.0, w: 420.0, h: SIZE.y, scale: 1.5, zoom: 1.25 };
        let back: Place = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
        // Saved before places had a zoom: unzoomed.
        let old: Place = serde_json::from_str(r#"{"x":1.0,"y":2.0,"w":400.0,"h":112.0,"scale":1.0}"#).unwrap();
        assert_eq!(old.zoom, 1.0);
        // A full window kept at 100% comes back the same size in pixels at 125%.
        assert_eq!(Place { w: 1250.0, h: 1000.0, zoom: 1.0, ..p }.size_at(1.25), vec2(1000.0, 800.0));
        let m = Mini::load(|k| (k == "mini_window").then(|| serde_json::to_string(&p).unwrap()));
        assert_eq!(m.place, Some(p));
        assert_eq!(m.pinned, PINNED_BY_DEFAULT);
        let m = Mini::load(|k| (k == "mini_pinned").then(|| "0".to_owned()));
        assert!(!m.pinned && m.place.is_none() && !m.active());
        // The lyrics' auto-hide and cover background are on unless turned off; the
        // background starts slightly blurred and mostly visible.
        let m = Mini::load(|_| None);
        assert!(m.lyrics_autohide && m.cover_bg && !m.pill_extended);
        assert!(!m.translation);
        assert!(!m.next_line);
        assert!(Mini::load(|k| (k == "mini_next_line").then(|| "1".to_owned())).next_line);
        assert!(Mini::load(|k| (k == "mini_translation").then(|| "1".to_owned())).translation);
        #[cfg(any(target_os = "macos", windows))]
        {
            assert!(m.all_spaces);
            assert!(!Mini::load(|k| (k == "mini_all_spaces").then(|| "0".to_owned())).all_spaces);
        }
        // Scrolling over the mini player changes volume by default, migrates legacy
        // `mini_swipe_to_corner=1` to Swipe, and supports Volume / Seek / Swipe.
        assert_eq!(m.scroll_action, ScrollAction::Volume);
        assert_eq!(Mini::load(|k| (k == "mini_swipe_to_corner").then(|| "1".to_owned())).scroll_action, ScrollAction::Swipe);
        assert_eq!(Mini::load(|k| (k == "mini_scroll_action").then(|| "seek".to_owned())).scroll_action, ScrollAction::Seek);
        // The pill stays where it's put unless snapping is turned on.
        assert!(!m.pill_snap);
        assert!(Mini::load(|k| (k == "mini_pill_snap").then(|| "1".to_owned())).pill_snap);
        assert_eq!((m.cover_blur, m.cover_opacity), (3.0, 69.0));
        // The pill is solid unless made see-through, and never so far that it's gone.
        assert_eq!(m.pill_opacity, 100.0);
        assert_eq!(Mini::load(|k| (k == "mini_pill_opacity").then(|| "2".to_owned())).pill_opacity, 10.0);
        assert_eq!(Mini::load(|k| (k == "mini_pill_opacity").then(|| "NaN".to_owned())).pill_opacity, 100.0);
        let m = Mini::load(|k| {
            (k == "mini_lyrics_autohide" || k == "mini_cover_bg" || k == "mini_pill_extended").then(|| "1".to_owned()).or_else(|| match k {
                "mini_cover_blur" => Some("6".to_owned()),
                "mini_cover_opacity" => Some("45".to_owned()),
                "mini_pill_opacity" => Some("60".to_owned()),
                _ => None,
            })
        });
        assert!(m.lyrics_autohide && m.cover_bg && m.pill_extended);
        assert_eq!((m.cover_blur, m.cover_opacity, m.pill_opacity), (6.0, 45.0, 60.0));
    }

    #[cfg(windows)]
    #[test]
    fn on_every_desktop_the_window_stays_a_tool_window_until_turned_back() {
        const TOPMOST: i32 = 0x8;
        let own = APP_WINDOW | TOPMOST;
        let tool = TOOL_WINDOW | TOPMOST;
        let mut saved = None;
        assert_eq!(spaces_ex_style(true, own, &mut saved), Some(tool));
        assert_eq!(spaces_ex_style(true, tool, &mut saved), None);
        // winit set its own style again (shown from the tray): it's a tool window again,
        // and the bits kept are still the window's own.
        assert_eq!(spaces_ex_style(true, own, &mut saved), Some(tool));
        assert_eq!(saved, Some(APP_WINDOW));
        assert_eq!(spaces_ex_style(false, tool, &mut saved), Some(own));
        assert_eq!((saved, spaces_ex_style(false, own, &mut saved)), (None, None));
        // Turned off after winit already set its own style: nothing to put back.
        spaces_ex_style(true, own, &mut saved);
        assert_eq!(spaces_ex_style(false, own, &mut saved), None);
        assert_eq!(saved, None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn hyprland_preserves_preexisting_float_and_respects_pin() {
        // Tiled window entering mini with pin on: floats and pins, then restores both on exit.
        let mut st = HyprState::default();
        assert_eq!(st.plan(false, false, true, true), HyprPlan { set_floating: Some(true), toggle_pin: true });
        assert_eq!(st.plan(true, true, false, false), HyprPlan { set_floating: Some(false), toggle_pin: true });

        // Already-floating window: does not get tiled on exit.
        let mut st = HyprState::default();
        assert_eq!(st.plan(true, false, true, true), HyprPlan { set_floating: None, toggle_pin: true });
        assert_eq!(st.plan(true, true, false, false), HyprPlan { set_floating: None, toggle_pin: true });

        // Entering mini with pin off: floats without pinning; toggling pin in mini works; exit untiles.
        let mut st = HyprState::default();
        assert_eq!(st.plan(false, false, true, false), HyprPlan { set_floating: Some(true), toggle_pin: false });
        assert_eq!(st.plan(true, false, true, true), HyprPlan { set_floating: None, toggle_pin: true });
        assert_eq!(st.plan(true, true, true, false), HyprPlan { set_floating: None, toggle_pin: true });
        assert_eq!(st.plan(true, false, false, false), HyprPlan { set_floating: Some(false), toggle_pin: false });
    }

    #[test]
    fn a_profile_without_a_saved_style_uses_the_strip() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-pill-default-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!pill_saved(&dir));
        save_pill(&dir, true).unwrap();
        assert!(pill_saved(&dir));
        save_pill(&dir, false).unwrap();
        assert!(!pill_saved(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mini_scale_anchors_to_nearest_edge_and_seeds_from_main_zoom() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1040.0));

        // Strip in the bottom-right corner at 100%, scaled up to 150%: stays inside the
        // work area anchored near the bottom-right edge instead of running past the right edge.
        let strip_br = corner_place(area, Vec2::ZERO, 1.0, 1.0);
        let scaled = reanchor_for_zoom(strip_br, 1.5, Vec2::ZERO, 0.0, Some(area));
        assert_eq!(scaled.zoom, 1.5);
        assert!(scaled.x + scaled.w * 1.5 <= area.right());
        assert!(scaled.y + scaled.h * 1.5 <= area.bottom());
        assert!(scaled.x < strip_br.x);
        assert!(scaled.y < strip_br.y);

        // Pill with vertical padding in the bottom-right corner at 100%, scaled to 150%:
        // visible pill stays inside the bottom-right corner with room for the scaled padding.
        let pad = CARD_TRAVEL;
        let pill_h = PILL_HEIGHT + 2.0 + 2.0 * pad;
        let pill_w = PILL_OPEN + 2.0;
        let pill_br = Place {
            x: area.right() - pill_w - MARGIN,
            y: area.bottom() - (PILL_HEIGHT + 2.0) - MARGIN - pad,
            w: pill_w,
            h: pill_h,
            scale: 1.0,
            zoom: 1.0,
        };
        let pill_150 = reanchor_for_zoom(pill_br, 1.5, Vec2::ZERO, pad, Some(area));
        let vis_top = pill_150.y + pad * 1.5;
        let vis_bottom = vis_top + (PILL_HEIGHT + 2.0) * 1.5;
        assert!(pill_150.x + pill_w * 1.5 <= area.right());
        assert!(vis_bottom <= area.bottom());
        assert!(vis_bottom >= area.bottom() - MARGIN - 2.0);

        // Top-left corner stays pinned to top-left when scaling up to 150%.
        let strip_tl = Place { x: MARGIN, y: MARGIN, w: SIZE.x, h: SIZE.y, scale: 1.0, zoom: 1.0 };
        let scaled_tl = reanchor_for_zoom(strip_tl, 1.5, Vec2::ZERO, 0.0, Some(area));
        assert!(scaled_tl.x >= area.left() && scaled_tl.x <= MARGIN + 1.0);
        assert!(scaled_tl.y >= area.top() && scaled_tl.y <= MARGIN + 1.0);

        // Unsaved `mini_scale` starts from the main window's zoom; explicit scale stays independent.
        let mut mini = Mini::load(|_: &str| None);
        mini.seed_scale_from_main(1.25);
        assert_eq!(mini.scale, 1.25);
        mini.set_scale(1.5);
        mini.seed_scale_from_main(1.0);
        assert_eq!(mini.scale, 1.5);

        // Switching to mini at 150% from a 100% full window saves `self.full` at 100% first,
        // waits a frame in `Step::Zoom(1.5)` without flashing `Layout::Blank`, then resizes.
        let ctx = egui::Context::default();
        let full_outer = Rect::from_min_size(pos2(100.0, 80.0), vec2(1200.0, 800.0));
        let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
            mini.toggle(ui.ctx(), 0.0, false);
            assert_eq!(mini.full.map(|(p, _)| p.zoom), Some(1.0));
            assert!(mini.layout(ui.ctx()) == Layout::Full);
            mini.tick(ui.ctx(), 0.0, false);
            // Zoom hasn't taken effect yet on this frame, so it stays in `Step::Zoom`.
            assert!(matches!(mini.switch.as_ref().map(|s| s.step), Some(Step::Zoom(z)) if (z - 1.5).abs() < 0.001));
            assert!(mini.layout(ui.ctx()) == Layout::Full);
        });
        out.textures_delta.clear();
        let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
            assert!((ui.ctx().zoom_factor() - 1.5).abs() < 0.001);
            mini.tick(ui.ctx(), 0.02, false);
            // Now at 150%, `Step::Zoom` has transitioned into `Step::Settle`.
            assert!(matches!(mini.switch.as_ref().map(|s| s.step), Some(Step::Settle(_))));
        });
        out.textures_delta.clear();
    }

    #[test]
    fn zoom_at_limits_does_not_move_or_drift_saved_place() {
        for (limit, overshoot) in [(2.0_f32, 2.2_f32), (0.75_f32, 0.68_f32)] {
            let ctx = egui::Context::default();
            let mut mini = Mini::load(|_: &str| None);
            mini.set_scale(limit);
            mini.on = true;
            mini.up_next = true;
            let orig = Place { x: 1200.0, y: 900.0, w: SIZE.x, h: SIZE.y, scale: 1.0, zoom: limit };
            let lift = UP_NEXT_H - MARGIN;
            let lifted_pos = pos2(orig.x / limit, orig.y / limit - lift);
            let open_size = vec2(orig.w, mini.strip_h());
            mini.place = Some(orig);
            mini.up_next_lift = Some(UpNextLift { lift, at: lifted_pos, seen: true });
            mini.limits_scale = Some(limit);
            mini.last_zoom = Some(limit);

            // Frame 1: egui overshoots the limit before `raw_input_hook` clamps it back.
            ctx.set_zoom_factor(overshoot);
            let outer_overshoot = Rect::from_min_size(pos2(lifted_pos.x * limit / overshoot, lifted_pos.y * limit / overshoot), open_size);
            let mut out = ctx.run_ui(at(outer_overshoot, open_size), |ui| {
                assert!((ui.ctx().zoom_factor() - overshoot).abs() < 0.001);
                mini.tick(ui.ctx(), 0.0, false);
            });
            out.textures_delta.clear();
            let cmds: Vec<_> = out
                .viewport_output
                .values()
                .flat_map(|v| &v.commands)
                .filter(|c| matches!(c, ViewportCommand::OuterPosition(_) | ViewportCommand::InnerSize(_)))
                .collect();
            assert!(cmds.is_empty(), "overshoot {overshoot} at limit {limit} should not move or resize");
            assert_eq!(mini.place, Some(orig), "overshoot {overshoot} at limit {limit} must not drift place");
            assert_eq!(mini.up_next_lift, Some(UpNextLift { lift, at: lifted_pos, seen: true }));

            // Frame 2 (clamp-back frame): `raw_input_hook` clamped zoom back to `limit` in
            // the same frame, so `zoom_factor()` matches `mini.scale` while `outer_rect` is
            // still in the overshoot frame's points. `tick` must skip saving and lift checks.
            ctx.set_zoom_factor(limit);
            let mut out = ctx.run_ui(at(outer_overshoot, open_size), |ui| {
                assert!((ui.ctx().zoom_factor() - limit).abs() < 0.001);
                mini.tick(ui.ctx(), 0.016, false);
            });
            out.textures_delta.clear();
            let cmds: Vec<_> = out
                .viewport_output
                .values()
                .flat_map(|v| &v.commands)
                .filter(|c| matches!(c, ViewportCommand::OuterPosition(_) | ViewportCommand::InnerSize(_)))
                .collect();
            assert!(cmds.is_empty(), "clamp-back at limit {limit} should not move or resize");
            assert_eq!(mini.place, Some(orig), "clamp-back at limit {limit} must not drift place");
            assert_eq!(mini.up_next_lift, Some(UpNextLift { lift, at: lifted_pos, seen: true }));

            // Frame 3: steady at `limit`; closing Up next returns the strip to its closed corner.
            let outer_lifted = Rect::from_min_size(lifted_pos, open_size);
            let mut out = ctx.run_ui(at(outer_lifted, open_size), |ui| {
                mini.tick(ui.ctx(), 0.032, false);
                mini.set_up_next(ui.ctx(), false);
            });
            out.textures_delta.clear();
            let closed_pos = pos2(orig.x / limit, orig.y / limit);
            let moved = moves(&out).into_iter().last().expect("closing Up next should move strip back down");
            assert!((moved - closed_pos).length() < 0.5, "moved to {moved:?}, expected {closed_pos:?}");
            assert_eq!(mini.up_next_lift, None);
            assert_eq!(mini.place, Some(orig));
        }
    }

    #[test]
    fn up_next_near_bottom_stays_on_screen_when_zooming_in() {
        const AREA: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0));
        let ctx = egui::Context::default();
        let mut mini = Mini::load(|_: &str| None);
        mini.screens = Screens { on_a_monitor: |_| true, work_area: || Some(AREA), work_area_for: |_, _| Some(AREA) };
        mini.on = true;
        mini.up_next = true;
        let closed = corner_place(AREA, Vec2::ZERO, 1.0, 1.0);
        let initial_lift = UP_NEXT_H - MARGIN;
        mini.place = Some(closed);
        mini.up_next_lift = Some(UpNextLift { lift: initial_lift, at: pos2(closed.x, closed.y - initial_lift), seen: true });
        mini.limits_scale = Some(1.0);
        mini.set_scale(1.5);
        ctx.set_zoom_factor(1.5);
        let open_h = mini.strip_h();
        let outer = Rect::from_min_size(pos2(closed.x / 1.5, (closed.y - initial_lift) / 1.5), vec2(closed.w, open_h));
        let mut out = ctx.run_ui(at(outer, outer.size()), |ui| mini.tick(ui.ctx(), 0.0, false));
        out.textures_delta.clear();
        let pos = moves(&out).into_iter().last().expect("zooming with Up next open should re-anchor");
        // In physical pixels at 150%, the open window's bottom stays inside the work area.
        assert!(pos.y * 1.5 + open_h * 1.5 <= AREA.bottom() + 1.0);
        assert!(pos.x * 1.5 + closed.w * 1.5 <= AREA.right() + 1.0);
        // `up_next_lift` matches the new lift so closing Up next returns cleanly to `mini.place`.
        let lift = mini.up_next_lift.expect("up_next_lift should remain set");
        assert_eq!(lift.at, pos);
        let saved = mini.place.unwrap();
        assert_eq!(saved.zoom, 1.5);
        assert_eq!(saved.h, SIZE.y);
        assert!(((pos.y + lift.lift) * 1.5 - saved.y).abs() <= 2.0);
    }

    #[test]
    fn second_monitor_reanchors_strip_and_pip_to_that_monitor() {
        const PRIMARY: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1040.0));
        const SECOND: Rect = Rect::from_min_max(pos2(1920.0, 0.0), pos2(3840.0, 1040.0));
        let screens = Screens {
            on_a_monitor: |_| true,
            // Full window is on primary, while the saved mini place lives on the second monitor.
            work_area: || Some(PRIMARY),
            work_area_for: |r, _| Some(if r.center().x >= 1920.0 { SECOND } else { PRIMARY }),
        };
        let full_outer = Rect::from_min_size(pos2(100.0, 80.0), vec2(1200.0, 800.0));

        // 1. Strip saved on the right corner of the second monitor at 100%, opened at 150%
        // through `toggle` + `tick`, then live-zoomed to 175% through `tick`.
        let ctx = egui::Context::default();
        let mut mini = Mini::load(|_: &str| None);
        mini.screens = screens;
        mini.place = Some(corner_place(SECOND, Vec2::ZERO, 1.0, 1.0));
        mini.set_scale(1.5);
        let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
            mini.toggle(ui.ctx(), 0.0, false);
            mini.tick(ui.ctx(), 0.0, false);
        });
        out.textures_delta.clear();
        let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
            assert!((ui.ctx().zoom_factor() - 1.5).abs() < 0.001);
            mini.tick(ui.ctx(), 0.02, false);
        });
        out.textures_delta.clear();
        let pos = moves(&out).into_iter().last().expect("opening strip on second monitor should send OuterPosition");
        assert!(pos.x * 1.5 >= SECOND.left() - 1.0);
        assert!(pos.x * 1.5 + SIZE.x * 1.5 <= SECOND.right() + 1.0);
        assert!(pos.y * 1.5 >= SECOND.top() - 1.0);
        assert!(pos.y * 1.5 + SIZE.y * 1.5 <= SECOND.bottom() + 1.0);
        // Settle the switch, then live-zoom to 175% via `tick`.
        let settled_outer = Rect::from_min_size(pos, SIZE);
        let mut out = ctx.run_ui(at(settled_outer, SIZE), |ui| mini.tick(ui.ctx(), 0.04, false));
        out.textures_delta.clear();
        assert!(mini.showing());
        mini.set_scale(1.75);
        ctx.set_zoom_factor(1.75);
        let mut out = ctx.run_ui(at(settled_outer, SIZE), |ui| mini.tick(ui.ctx(), 0.06, false));
        out.textures_delta.clear();
        let pos_175 = moves(&out).into_iter().last().expect("live zoom on second monitor should re-anchor");
        assert!(pos_175.x * 1.75 >= SECOND.left() - 1.0);
        assert!(pos_175.x * 1.75 + SIZE.x * 1.75 <= SECOND.right() + 1.0);
        assert!(pos_175.y * 1.75 + SIZE.y * 1.75 <= SECOND.bottom() + 1.0);

        // 2. Picture in picture saved on the right corner of the second monitor at 100%,
        // opened with `video = true` at 150% through `toggle` + `tick`, then live-zoomed.
        let ctx = egui::Context::default();
        let mut mini = Mini::load(|_: &str| None);
        mini.screens = screens;
        mini.video_place = Some(Place {
            x: SECOND.right() - VIDEO_SIZE.x - MARGIN,
            y: SECOND.bottom() - VIDEO_SIZE.y - MARGIN,
            w: VIDEO_SIZE.x,
            h: VIDEO_SIZE.y,
            scale: 1.0,
            zoom: 1.0,
        });
        mini.set_scale(1.5);
        let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
            mini.toggle(ui.ctx(), 0.0, true);
            assert!(video_active());
            mini.tick(ui.ctx(), 0.0, false);
        });
        out.textures_delta.clear();
        let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
            assert!((ui.ctx().zoom_factor() - 1.5).abs() < 0.001);
            mini.tick(ui.ctx(), 0.02, false);
        });
        out.textures_delta.clear();
        let pip_pos = moves(&out).into_iter().last().expect("opening PiP on second monitor should send OuterPosition");
        assert!(pip_pos.x * 1.5 >= SECOND.left() - 1.0);
        assert!(pip_pos.x * 1.5 + VIDEO_SIZE.x * 1.5 <= SECOND.right() + 1.0);
        assert!(pip_pos.y * 1.5 >= SECOND.top() - 1.0);
        assert!(pip_pos.y * 1.5 + VIDEO_SIZE.y * 1.5 <= SECOND.bottom() + 1.0);
        // Settle PiP switch, then live-zoom to 175% via `tick`.
        let pip_outer = Rect::from_min_size(pip_pos, VIDEO_SIZE);
        let mut out = ctx.run_ui(at(pip_outer, VIDEO_SIZE), |ui| mini.tick(ui.ctx(), 0.04, false));
        out.textures_delta.clear();
        assert!(mini.showing());
        mini.set_scale(1.75);
        ctx.set_zoom_factor(1.75);
        let mut out = ctx.run_ui(at(pip_outer, VIDEO_SIZE), |ui| mini.tick(ui.ctx(), 0.06, false));
        out.textures_delta.clear();
        let pip_175 = moves(&out).into_iter().last().expect("live zoom of PiP on second monitor should re-anchor");
        assert!(pip_175.x * 1.75 >= SECOND.left() - 1.0);
        assert!(pip_175.x * 1.75 + VIDEO_SIZE.x * 1.75 <= SECOND.right() + 1.0);
        assert!(pip_175.y * 1.75 + VIDEO_SIZE.y * 1.75 <= SECOND.bottom() + 1.0);
        set_video_active(false);
    }

    #[test]
    fn first_open_without_work_area_uses_full_window_pre_zoom_bounds() {
        let screens = Screens { on_a_monitor: |_| true, work_area: || None, work_area_for: |_, _| None };
        let full_outer = Rect::from_min_size(pos2(700.0, 100.0), vec2(1200.0, 800.0));

        for (video, size) in [(false, SIZE), (true, VIDEO_SIZE)] {
            let ctx = egui::Context::default();
            let mut mini = Mini::load(|_: &str| None);
            mini.screens = screens;
            mini.set_scale(1.5);
            assert!(mini.place.is_none() && mini.video_place.is_none());

            // Frame 1: `toggle` records `self.full` at zoom 1.0 and queues zoom 1.5.
            let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
                mini.toggle(ui.ctx(), 0.0, video);
                mini.tick(ui.ctx(), 0.0, false);
            });
            out.textures_delta.clear();

            // Frame 2: `zoom_factor` is now 1.5 while `outer_rect` is still in the old 1.0
            // points. Without a saved place or `work_area`, `resize` must place the mini
            // player inside the full window's true pre-zoom bounds (700..1900, 100..900).
            let mut out = ctx.run_ui(at(full_outer, full_outer.size()), |ui| {
                assert!((ui.ctx().zoom_factor() - 1.5).abs() < 0.001);
                mini.tick(ui.ctx(), 0.02, false);
            });
            out.textures_delta.clear();
            let pos = moves(&out).into_iter().last().expect("first open should send OuterPosition");
            let right_px = (pos.x + size.x) * 1.5;
            let bottom_px = (pos.y + size.y) * 1.5;
            assert!(pos.x * 1.5 >= full_outer.left() - 1.0);
            assert!((right_px - (full_outer.right() - MARGIN)).abs() <= 2.0, "right_px={right_px}, expected {}", full_outer.right() - MARGIN);
            assert!(pos.y * 1.5 >= full_outer.top() - 1.0);
            assert!((bottom_px - (full_outer.bottom() - MARGIN)).abs() <= 2.0, "bottom_px={bottom_px}, expected {}", full_outer.bottom() - MARGIN);
        }
        set_video_active(false);
    }

    #[test]
    fn a_pill_with_no_reported_position_keeps_its_last_place() {
        let saved = Place { x: 1600.0, y: 900.0, w: 320.0, h: 64.0, scale: 1.0, zoom: 1.0 };
        let zeroed = Place { x: 0.0, y: 0.0, w: 320.0, h: 64.0, scale: 1.0, zoom: 1.0 };

        // Missing outer_rect: keep the saved corner, never overwrite with 0,0.
        let kept = keep_reported_pos(zeroed, false, Some(saved));
        assert_eq!((kept.x, kept.y), (1600.0, 900.0));

        // Reported outer_rect: accept the new position (even if it really is 0,0).
        let moved = keep_reported_pos(zeroed, true, Some(saved));
        assert_eq!((moved.x, moved.y), (0.0, 0.0));

        // No previous place (e.g. first frame on Wayland): keep size and 0,0.
        let first = keep_reported_pos(zeroed, false, None);
        assert_eq!((first.x, first.y, first.w, first.h), (0.0, 0.0, 320.0, 64.0));
    }

    /// On X11 a window manager that keeps windows on screen places the full window
    /// before it shrinks, so the move to the pill is sent again once it is pill-sized.
    #[cfg(target_os = "linux")]
    #[test]
    fn going_to_the_pill_asks_for_its_corner_again_after_the_shrink() {
        let ctx = egui::Context::default();
        let mut mini = Mini::load(|_: &str| None);
        let target = Place { x: 772.0, y: 600.0, w: SIZE.x, h: SIZE.y, scale: 1.0, zoom: 1.0 };
        let pos = place_pos(target, 1.0, 1.0);
        let mut commands = |mini_target: bool| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                mini.go(ui.ctx(), target, false, mini_target);
            });
            out.textures_delta.clear();
            let (mut kinds, mut at) = (Vec::new(), Vec::new());
            for c in out.viewport_output.values().flat_map(|v| &v.commands) {
                match c {
                    ViewportCommand::OuterPosition(p) => {
                        kinds.push("move");
                        at.push(*p);
                    }
                    ViewportCommand::InnerSize(_) => kinds.push("size"),
                    _ => {}
                }
            }
            (kinds, at)
        };
        // To the pill: moved, shrunk, and moved again to its corner.
        let (kinds, at) = commands(true);
        assert_eq!(kinds, ["move", "size", "move"]);
        assert_eq!(at, [pos, pos]);
        // To the full window: moved once, before the size.
        assert_eq!(commands(false).0, ["move", "size"]);
    }
}
