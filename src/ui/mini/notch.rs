//! The mini player on the notch, drawn the way native notch apps do it: the window is
//! laid once over the whole screen, see-through and letting clicks pass, and never
//! changes size again while the player is up. The black shape, the cover and the
//! waveform all move inside it, so opening on hover is just drawing: nothing waits on
//! AppKit to resize a window.
//!
//! AppKit's real notch is a hole in the panel, so nothing can be drawn over it: the
//! player fills the two areas beside it and the band under it, which reads as one shape
//! with the notch itself. The size of that hole is asked from `NSScreen`, never assumed,
//! and a Mac without one gets a floating pill in the middle of the menu bar's row.
//!
//! The window keeps AppKit's own borderless style while this is up, saved in full before
//! it is changed and put back on every way out.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSColor, NSEvent, NSMainMenuWindowLevel, NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSWindowTitleVisibility,
};

use super::super::widgets::{self, icon_at, named, paint_cover, paint_disc, text_at, title_at};
use crate::backend::Library;
use crate::model::{Card, Target};
use crate::theme::{self, icon};
use crate::ui::{Action, App, Dialog, Page};

/// The wing on the right of the notch, where the waveform sits (egui points).
const WING_R: f32 = 56.0;
/// The expanded card: a compact Dynamic Island shape.
const HOVER_W: f32 = 380.0;
const HOVER_H: f32 = 188.0;
/// Room below the hardware notch for the cover, seek bar and playback controls.
const TOOLS_Y: f32 = 66.0;
const SEEK_Y: f32 = 94.0;
const TRANSPORT_Y: f32 = 128.0;
const LYRICS_Y: f32 = 150.0;
const HARDWARE_GAP: f32 = 8.0;
const CONTENT_H: f32 = HARDWARE_GAP + LYRICS_Y + 4.0;
/// The card with Up next open.
const QUEUE_EXTRA_H: f32 = 130.0;
const LYRICS_H: f32 = 160.0;
const LYRIC_RESUME_SECS: f64 = 3.0;
const ROW_H: f32 = 40.0;
/// A Mac without a notch: a Dynamic Island-like pill under the middle of the menu bar.
const PILL_W: f32 = 220.0;
const PILL_H: f32 = 34.0;
/// How far past the open card the pointer may stray before it closes, so a click near
/// the edge doesn't close it (egui points).
const KEEP_OPEN: f32 = 28.0;
/// Opening into the card on hover, and closing (written seconds).
const HOVER_SECS: f64 = 0.34;
/// How long the volume's number stays up after its level changes (seconds).
const VOLUME_SECS: f64 = 1.5;

/// Where the player sits on screen this run, in egui points from the top left of the
/// virtual desktop (the coordinate space winit asks for positions in).
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    /// The whole screen with the notch: the window covers it while the player is up.
    pub screen: Rect,
    /// The idle strip: the notch's hole and its two wings.
    pub idle: Rect,
    /// The card it opens into while pointed at.
    pub hover: Rect,
    /// The hole itself, for laying the content out below it.
    pub notch_h: f32,
    pub has_notch: bool,
    /// AppKit points to egui points, for content inside the hardware-sized strip.
    native_to_ui: f32,
}

/// What the window was before the notch took it over, put back on the way out. AppKit
/// objects aren't `Send`, so this lives on the main thread with the window it describes.
struct Saved {
    level: isize,
    mask: NSWindowStyleMask,
    opaque: bool,
    background: Option<Retained<NSColor>>,
    movable: bool,
    shadow: bool,
    behavior: NSWindowCollectionBehavior,
    titlebar_transparent: bool,
    title_visibility: NSWindowTitleVisibility,
    min_size: objc2_foundation::NSSize,
    max_size: objc2_foundation::NSSize,
    content_min_size: objc2_foundation::NSSize,
    content_max_size: objc2_foundation::NSSize,
}

thread_local! {
    /// Bumped to start the hover animation over from closed.
    static HOVER_GEN: Cell<u32> = const { Cell::new(0) };
    static SAVED: RefCell<Option<Saved>> = const { RefCell::new(None) };
    /// Whether clicks pass through the window now, so AppKit is only told on a change.
    static THROUGH: Cell<Option<bool>> = const { Cell::new(None) };
    static DIALOG_PREVENTS_ACTIVATION: Cell<Option<bool>> = const { Cell::new(None) };
    /// The `constrainFrameRect:toScreen:` IMP the notch swizzled away, put back on the
    /// way out.
    static CONSTRAIN_IMP: Cell<Option<objc2::runtime::Imp>> = const { Cell::new(None) };
}

/// The screen with the notch (else the one holding the menu bar), as AppKit sees it.
fn notch_screen(mtm: MainThreadMarker) -> Option<(Retained<NSScreen>, f32)> {
    let screens = NSScreen::screens(mtm);
    let count = screens.count();
    let primary_h = if count > 0 { screens.objectAtIndex(0).frame().size.height as f32 } else { 0.0 };
    let mut first = None;
    for i in 0..count {
        let screen = screens.objectAtIndex(i);
        if first.is_none() {
            first = Some(screen.clone());
        }
        if screen.safeAreaInsets().top > 0.0 {
            return Some((screen, primary_h));
        }
    }
    NSScreen::mainScreen(mtm).or(first).map(|screen| (screen, primary_h))
}

/// Where the screen, the strip and its card are, in egui points. `ppp` is the window's
/// pixels per point, so the AppKit sizes (points, which the notch is measured in) come
/// out at the size the UI draws the rest at whatever the app's zoom.
pub fn geometry(ppp: f32) -> Option<Geometry> {
    let mtm = MainThreadMarker::new()?;
    let (screen, primary_h) = notch_screen(mtm)?;
    let scale = screen.backingScaleFactor() as f32;
    let frame = screen.frame();
    // AppKit counts up from the primary screen's bottom; winit counts down from its top.
    let top = primary_h - (frame.origin.y as f32 + frame.size.height as f32);
    let safe = screen.safeAreaInsets().top as f32;
    let left = screen.auxiliaryTopLeftArea();
    let right = screen.auxiliaryTopRightArea();
    let has_notch = safe > 0.0 && left.size.width > 0.0 && right.size.width > 0.0;
    let points = |v: f32| v * scale / ppp;

    let (notch_h, idle_w, idle_h, idle_x, center_x, y) = if has_notch {
        let x = left.origin.x as f32 + left.size.width as f32;
        let w = ((right.origin.x as f32) - x).max(80.0);
        let center = x + w / 2.0;
        // The wings are the width the shape wants on each side, so the strip is not
        // quite centred on the hole; the open card is.
        let left_wing = safe + 12.0;
        (safe, left_wing + w + WING_R, safe, center - w / 2.0 - left_wing, center, top)
    } else {
        let w = frame.size.width as f32;
        let center = frame.origin.x as f32 + w / 2.0;
        (PILL_H, PILL_W, PILL_H, center - PILL_W / 2.0, center, top + 4.0)
    };

    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(points(x), points(y)), vec2(points(w), points(h)));
    Some(Geometry {
        screen: at(frame.origin.x as f32, top, frame.size.width as f32, frame.size.height as f32),
        idle: at(idle_x, y, idle_w, idle_h),
        hover: hover_rect(pos2(points(center_x), points(y)), points(notch_h), has_notch),
        notch_h: points(notch_h),
        has_notch,
        native_to_ui: scale / ppp,
    })
}

/// Only the hardware strip follows AppKit's scale. The open card needs room for
/// controls laid out in egui points, including when the listener zooms the UI.
fn hover_rect(top_center: Pos2, notch_h: f32, has_notch: bool) -> Rect {
    let height = if has_notch { HOVER_H.max(notch_h + CONTENT_H) } else { HOVER_H };
    Rect::from_min_size(top_center - vec2(HOVER_W / 2.0, 0.0), vec2(HOVER_W, height))
}

/// The pointer, in the same egui points as [`geometry`]. Asked of the system rather than
/// egui: the window lets clicks through while the pointer is off the player, and gets
/// no events then.
fn mouse(ppp: f32) -> Option<Pos2> {
    let mtm = MainThreadMarker::new()?;
    let (screen, primary_h) = notch_screen(mtm)?;
    let scale = screen.backingScaleFactor() as f32;
    let p = NSEvent::mouseLocation();
    Some(pos2(p.x as f32 * scale / ppp, (primary_h - p.y as f32) * scale / ppp))
}

/// The painted shape, excluding its transparent corners and the hover grace area.
pub fn pointer_over(ctx: &egui::Context, g: &Geometry, h: f32) -> bool {
    if modal_open(ctx) {
        return true;
    }
    let shape = lerp_rect(g.idle, card_rect(g, list_t(ctx), lyrics_t(ctx)), h);
    mouse(ctx.pixels_per_point()).is_some_and(|p| {
        contains_shape(shape, radius(g, h), g.has_notch, p) || popup_over(ctx, p - g.screen.min.to_vec2())
    })
}

fn modal_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-modal"))).unwrap_or(false)
}

fn popup_over(ctx: &egui::Context, local: Pos2) -> bool {
    egui::Popup::is_any_open(ctx) && ctx.layer_id_at(local).is_some_and(|layer| layer.order == egui::Order::Foreground)
}

/// The union of the menus the player has up, as last drawn, in window points. A menu is
/// part of the player while it is open, even where it reaches out past the card.
fn menus_area(ctx: &egui::Context) -> Rect {
    ctx.memory(|m| {
        m.areas()
            .visible_layer_ids()
            .into_iter()
            .filter(|layer| layer.order == egui::Order::Foreground)
            .filter_map(|layer| m.area_rect(layer.id))
            .fold(Rect::NOTHING, |area, rect| area.union(rect))
    })
}

fn held(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-held"))).unwrap_or(false)
}

fn lyrics_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-lyrics"))).unwrap_or(false)
}

fn set_lyrics(ctx: &egui::Context, on: bool) {
    if on {
        set_list(ctx, false);
    }
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique("notch-lyrics"), on);
        if !on {
            d.remove::<(u64, f64)>(egui::Id::unique("notch-lyric-reader"));
        }
    });
    ctx.request_repaint();
}

fn lyrics_t(ctx: &egui::Context) -> f32 {
    smooth(ctx.animate_bool_with_time(egui::Id::unique("notch-lyrics-t"), lyrics_open(ctx), theme::secs(0.28) as f32))
}

fn radius(g: &Geometry, h: f32) -> f32 {
    let round = if g.has_notch { 10.0 } else { PILL_H / 2.0 } * g.native_to_ui;
    (round + (22.0 - round) * h).round()
}

fn contains_shape(rect: Rect, radius: f32, has_notch: bool, p: Pos2) -> bool {
    if !rect.contains(p) {
        return false;
    }
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let nearest = pos2(
        p.x.clamp(rect.left() + r, rect.right() - r),
        p.y.clamp(rect.top() + if has_notch { 0.0 } else { r }, rect.bottom() - r),
    );
    p.distance_sq(nearest) <= r * r
}

/// Whether the pointer is on the player, and how far the card has opened, 0 to 1. Once
/// open, the whole card keeps it open; closed, only the strip opens it.
pub fn hover(ctx: &egui::Context, g: &Geometry) -> (bool, f32) {
    let id = egui::Id::unique(("notch-hover", HOVER_GEN.get()));
    let was = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let area = if was { card_rect(g, list_t(ctx), lyrics_t(ctx)) } else { g.idle };
    let pointer = mouse(ctx.pixels_per_point());
    // A menu the player opened counts as part of it: a pick in one leaves the pointer
    // below the card, and must not close it. The last menu keeps counting until the
    // pointer leaves it, so the card holds still while the pick settles.
    let local = pointer.map(|p| p - g.screen.min.to_vec2());
    let menu_id = egui::Id::unique("notch-menu-area");
    let mut menus = ctx.data(|d| d.get_temp::<Rect>(menu_id)).unwrap_or(Rect::NOTHING);
    let drawn = menus_area(ctx);
    if drawn.is_positive() {
        menus = drawn;
    } else if local.is_some_and(|p| !menus.contains(p)) {
        menus = Rect::NOTHING;
    }
    ctx.data_mut(|d| d.insert_temp(menu_id, menus));
    let on_menu = local.is_some_and(|p| menus.contains(p));
    // Outside the card and its menu, clicks still pass to the app underneath.
    // AppKit sees that press even though egui receives no event for it.
    if egui::Popup::is_any_open(ctx) && NSEvent::pressedMouseButtons() & 1 != 0
        && pointer.is_some_and(|p| !area.contains(p) && !popup_over(ctx, p - g.screen.min.to_vec2()))
    {
        egui::Popup::close_all(ctx);
    }
    let mut over = pointer.is_some_and(|p| area.expand(if was { KEEP_OPEN } else { 2.0 }).contains(p));
    over |= on_menu;
    // A seek drag keeps its controls alive until release, including outside the card.
    over |= was && ctx.input(|i| i.pointer.any_down());
    over |= held(ctx) || modal_open(ctx) || egui::Popup::is_any_open(ctx);
    // A moment's grace after leaving, so the edge of the card doesn't open and close it
    // on a pointer that wavers across it.
    let seen_id = egui::Id::unique("notch-over-at");
    let time = ctx.input(|i| i.time);
    if over {
        ctx.data_mut(|d| d.insert_temp(seen_id, time));
    } else if was && time - ctx.data(|d| d.get_temp::<f64>(seen_id)).unwrap_or(0.0) < 0.15 {
        over = true;
    }
    if over != was {
        ctx.data_mut(|d| d.insert_temp(id, over));
    }
    let t = ctx.animate_bool_with_time(id.with("t"), over, theme::secs(HOVER_SECS) as f32);
    (over, smooth(t))
}

/// The card starts closed again: it must not still be as open as it was when the player
/// last left the screen.
pub fn reset_hover(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-modal"), false));
    egui::Popup::close_all(ctx);
    HOVER_GEN.set(HOVER_GEN.get().wrapping_add(1));
    set_list(ctx, false);
    set_lyrics(ctx, false);
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique("notch-held"), false);
        // The last menu's place must not keep the next visit open from where it was.
        d.insert_temp(egui::Id::unique("notch-menu-area"), Rect::NOTHING);
        d.insert_temp(egui::Id::unique("notch-volume-shown"), f64::NEG_INFINITY);
    });
    ctx.animate_bool_with_time(egui::Id::unique("notch-lyrics-t"), false, 0.0);
    ctx.animate_bool_with_time(egui::Id::unique("notch-list-t"), false, 0.0);
}

/// While set, the window's frame is its own: AppKit must not push it below the menu bar.
static NOTCH_FRAME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A borderless window as tall as the screen is moved down by AppKit to clear the menu
/// bar (`constrainFrameRect:toScreen:`, run again whenever the app is activated, a Space
/// changes or the menu bar shows or hides). That is the strip floating below the notch.
/// While the notch has the window, the window's class method is swizzled to hand the
/// frame back as it was asked for; otherwise it calls the saved original IMP directly.
fn keep_out_of_menu_bar(window: &objc2_app_kit::NSWindow) {
    use objc2::runtime::{AnyObject, Imp, Sel};
    use objc2_foundation::NSRect;
    use std::sync::atomic::Ordering;

    unsafe extern "C-unwind" fn constrain(this: *mut AnyObject, sel: Sel, frame: NSRect, screen: *mut AnyObject) -> NSRect {
        if NOTCH_FRAME.load(Ordering::Relaxed) {
            return frame;
        }
        let Some(original) = CONSTRAIN_IMP.with(Cell::get) else { return frame };
        let call: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, NSRect, *mut AnyObject) -> NSRect = unsafe { std::mem::transmute(original) };
        unsafe { call(this, sel, frame, screen) }
    }

    NOTCH_FRAME.store(true, Ordering::Relaxed);
    let Some(method) = constrain_method(window) else { return };
    CONSTRAIN_IMP.with(|slot| {
        if slot.get().is_some() {
            return;
        }
        let imp: Imp = unsafe { std::mem::transmute(constrain as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, NSRect, *mut AnyObject) -> NSRect) };
        let original = unsafe { method.set_implementation(imp) };
        slot.set(Some(original));
    });
}

/// The window's own `constrainFrameRect:toScreen:`, where the swizzled IMP goes.
fn constrain_method(window: &objc2_app_kit::NSWindow) -> Option<&'static objc2::runtime::Method> {
    use objc2::runtime::AnyObject;
    let object: &AnyObject = window.as_ref();
    let class = object.class();
    let method = unsafe { objc2::ffi::class_getInstanceMethod(class, objc2::sel!(constrainFrameRect:toScreen:)) };
    unsafe { method.as_ref() }
}

/// Put `constrainFrameRect:toScreen:` back the way it was, and let AppKit constrain the
/// window again.
fn release_menu_bar(window: &objc2_app_kit::NSWindow) {
    use std::sync::atomic::Ordering;

    NOTCH_FRAME.store(false, Ordering::Relaxed);
    let Some(original) = CONSTRAIN_IMP.with(|slot| slot.replace(None)) else { return };
    let Some(method) = constrain_method(window) else { return };
    unsafe {
        method.set_implementation(original);
    }
}

/// Whether the window is where the screen-covering frame says: AppKit's own frame, not
/// winit's report of it.
pub fn frame_is(ppp: f32, r: Rect) -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return true };
    let Some((screen, primary_h)) = notch_screen(mtm) else { return true };
    let Some(window) = crate::ui::titlebar::ns_window() else { return true };
    let k = ppp / screen.backingScaleFactor() as f32;
    let h = f64::from(r.height() * k);
    let (x, y) = (f64::from(r.min.x * k), f64::from(primary_h - r.min.y * k) - h);
    let f = window.frame();
    (f.origin.x - x).abs() < 1.0 && (f.origin.y - y).abs() < 1.0 && (f.size.width - f64::from(r.width() * k)).abs() < 1.0 && (f.size.height - h).abs() < 1.0
}

/// Put the window at `r` (egui points) now, rather than when winit gets to it.
pub fn set_frame(ppp: f32, r: Rect) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some((screen, primary_h)) = notch_screen(mtm) else { return };
    let Some(window) = crate::ui::titlebar::ns_window() else { return };
    let k = ppp / screen.backingScaleFactor() as f32;
    let (w, h) = (f64::from(r.width() * k), f64::from(r.height() * k));
    let (x, y) = (f64::from(r.min.x * k), f64::from(primary_h - r.min.y * k) - h);
    window.setFrame_display(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(x, y), objc2_foundation::NSSize::new(w, h)), false);
}

/// Put the window at `target` with `inner_size` (egui points) in one AppKit call, using
/// the window's current style mask to compute the outer frame size.
pub fn set_place_frame(ppp: f32, target: super::Place, inner_size: Vec2) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let screens = NSScreen::screens(mtm);
    if screens.count() == 0 {
        return;
    }
    let primary_h = screens.objectAtIndex(0).frame().size.height;
    let Some(window) = crate::ui::titlebar::ns_window() else { return };
    let scale = target.scale.max(0.01);
    let k = f64::from(ppp / scale);
    let content = objc2_foundation::NSSize::new(f64::from(inner_size.x) * k, f64::from(inner_size.y) * k);
    let outer = window.frameRectForContentRect(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::ZERO, content)).size;
    let x = f64::from(target.x / scale);
    let y = primary_h - f64::from(target.y / scale) - outer.height;
    window.setFrame_display(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(x, y), outer), false);
}

/// The card grows to fit the queue or lyrics.
fn card_rect(g: &Geometry, l: f32, lyrics: f32) -> Rect {
    Rect::from_min_size(g.hover.min, vec2(g.hover.width(), g.hover.height() + QUEUE_EXTRA_H * l + LYRICS_H * lyrics))
}

fn list_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-list"))).unwrap_or(false)
}

fn set_list(ctx: &egui::Context, on: bool) {
    if on {
        egui::Popup::close_all(ctx);
        set_lyrics(ctx, false);
    }
    // Reset on the opening edge. Closing frames still draw the list and must not
    // consume the next opening's scroll and row-animation reset.
    if on && !list_open(ctx) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-list-seen"), false));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-list"), on));
}

/// Closing frames retain their scroll and animation clock; only a new opening
/// starts at the playing song and restarts the row entrance animation.
fn list_frame(ctx: &egui::Context) -> (bool, f32) {
    let seen_id = egui::Id::unique("notch-list-seen");
    let opened_id = egui::Id::unique("notch-list-opened");
    let fresh = list_open(ctx) && !ctx.data(|d| d.get_temp::<bool>(seen_id)).unwrap_or(false);
    let time = ctx.input(|i| i.time);
    if fresh {
        ctx.data_mut(|d| {
            d.insert_temp(seen_id, true);
            d.insert_temp(opened_id, time);
        });
    }
    let since = (time - ctx.data(|d| d.get_temp::<f64>(opened_id)).unwrap_or(time)) as f32;
    (fresh, since)
}

/// How far the queue has opened, eased.
fn list_t(ctx: &egui::Context) -> f32 {
    smooth(ctx.animate_bool_with_time(egui::Id::unique("notch-list-t"), list_open(ctx), theme::secs(0.28) as f32))
}

/// Eased both ways, and continuous when the pointer turns back midway.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t))
}

/// Let clicks through to what's under the window, or take them.
pub fn set_click_through(on: bool) {
    if THROUGH.get() == Some(on) {
        return;
    }
    if let Some(window) = crate::ui::titlebar::ns_window() {
        window.setIgnoresMouseEvents(on);
        THROUGH.set(Some(on));
    }
}

/// Set the window's opacity (0 hides it, 1 shows it) without touching its size: the
/// moments it is moved or resized happen while hidden, so a stale frame is never seen.
/// Fades are made of these, one per frame, from the clock (`Mini::tick`).
pub fn set_alpha(alpha: f64) {
    if let Some(window) = crate::ui::titlebar::ns_window() {
        window.setAlphaValue(alpha.clamp(0.0, 1.0));
    }
}

/// How long the window takes to fade out and back in when switching mini player and
/// full window, in real seconds.
pub const FADE_OUT_SECS: f64 = 0.14;
pub const FADE_IN_SECS: f64 = 0.2;

/// Take the window over for the notch, saving what it was first. The geometry for the
/// place to move it to, when AppKit has a window to move.
pub fn enter(ppp: f32) -> Option<Geometry> {
    let geometry = geometry(ppp)?;
    let window = crate::ui::titlebar::ns_window()?;
    if SAVED.with(|saved| saved.borrow().is_some()) {
        set_alpha(0.0);
        return Some(geometry);
    }
    let saved = Saved {
        level: window.level(),
        mask: window.styleMask(),
        opaque: window.isOpaque(),
        background: Some(window.backgroundColor()),
        movable: window.isMovable(),
        shadow: window.hasShadow(),
        behavior: window.collectionBehavior(),
        titlebar_transparent: window.titlebarAppearsTransparent(),
        title_visibility: window.titleVisibility(),
        min_size: window.minSize(),
        max_size: window.maxSize(),
        content_min_size: window.contentMinSize(),
        content_max_size: window.contentMaxSize(),
    };
    SAVED.with(|slot| *slot.borrow_mut() = Some(saved));

    // Hide before changing style/size so no intermediate AppKit transition frame shows.
    set_alpha(0.0);
    keep_out_of_menu_bar(&window);
    let no_min = objc2_foundation::NSSize::new(0.0, 0.0);
    let no_max = objc2_foundation::NSSize::new(f64::from(f32::MAX), f64::from(f32::MAX));
    window.setMinSize(no_min);
    window.setContentMinSize(no_min);
    window.setMaxSize(no_max);
    window.setContentMaxSize(no_max);

    window.setLevel(NSMainMenuWindowLevel + 1);
    window.setStyleMask(NSWindowStyleMask::Borderless);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setMovable(false);
    window.setHasShadow(false);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.setTitlebarAppearsTransparent(true);
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    // Hidden, it covers the whole screen: it must not swallow a click meanwhile.
    set_click_through(true);
    Some(geometry)
}

/// While a playlist dialog is open its text field needs a key window.
fn dialog_keyboard(window: &NSWindow, editing: bool) -> bool {
    DIALOG_PREVENTS_ACTIVATION.with(|saved| {
        if saved.get().is_some() == editing {
            return false;
        }
        if !window.respondsToSelector(sel!(_preventsActivation)) || !window.respondsToSelector(sel!(_setPreventsActivation:)) {
            return false;
        }
        match (editing, saved.get()) {
            (true, None) => {
                // SAFETY: AppKit's BOOL getter and setter were checked on the UI thread.
                unsafe {
                    saved.set(Some(msg_send![window, _preventsActivation]));
                    let _: () = msg_send![window, _setPreventsActivation: false];
                }
                true
            }
            (false, Some(previous)) => {
                saved.set(None);
                // SAFETY: restore the value saved from this AppKit window.
                unsafe { let _: () = msg_send![window, _setPreventsActivation: previous]; }
                false
            }
            _ => false,
        }
    })
}

fn restore_with_alpha(alpha: f64) {
    let Some(window) = crate::ui::titlebar::ns_window() else { return };
    dialog_keyboard(&window, false);
    let Some(saved) = SAVED.with(|slot| slot.borrow_mut().take()) else {
        set_alpha(alpha);
        return;
    };
    THROUGH.set(None);
    release_menu_bar(&window);
    window.setIgnoresMouseEvents(false);
    set_alpha(alpha);
    window.setLevel(saved.level);
    window.setStyleMask(saved.mask);
    if let Some(view) = window.contentView() {
        let _ = window.makeFirstResponder(Some(&view));
    }
    window.setOpaque(saved.opaque);
    window.setBackgroundColor(saved.background.as_deref());
    window.setMovable(saved.movable);
    window.setHasShadow(saved.shadow);
    window.setCollectionBehavior(saved.behavior);
    window.setTitlebarAppearsTransparent(saved.titlebar_transparent);
    window.setTitleVisibility(saved.title_visibility);
    window.setMinSize(saved.min_size);
    window.setMaxSize(saved.max_size);
    window.setContentMinSize(saved.content_min_size);
    window.setContentMaxSize(saved.content_max_size);
}

/// Give the window back what it was before the notch, once. Safe to call when it never
/// was: nothing is saved then.
pub fn restore() {
    restore_with_alpha(1.0);
}

/// Give the window back what it was before the notch while keeping it hidden until the
/// resized target frame has been painted and swapped.
pub fn restore_hidden() {
    restore_with_alpha(0.0);
}

/// The colour a track's sleeve leads with, or the app's accent when it has no colour
/// vivid enough to stand for it.
fn gradient(app: &mut App) -> [Color32; 2] {
    let key = app.current().map_or_else(String::new, |t| t.id.clone());
    if let Some((cached, colors)) = &app.mini.notch_gradient
        && *cached == key
    {
        return *colors;
    }
    let colors = match app.track_art.as_ref().filter(|_| app.art_key.as_deref() == Some(key.as_str())).and_then(|art| dominant(&art.rgba)) {
        Some(color) => [color, theme::lerp_color(color, Color32::BLACK, 0.55)],
        None if key.is_empty() => {
            let grey = Color32::from_rgb(0xD0, 0xD0, 0xD0);
            [grey, theme::lerp_color(grey, Color32::BLACK, 0.55)]
        }
        None => {
            let accent = app.accent_color();
            [accent, theme::lerp_color(accent, Color32::BLACK, 0.55)]
        }
    };
    app.mini.notch_gradient = Some((key, colors));
    colors
}

/// The average of the sleeve's pixels vivid enough to read as a colour: dark or washed
/// out ones would only drag the wings toward grey.
fn dominant(rgba: &[u8]) -> Option<Color32> {
    let (mut n, mut r, mut g, mut b) = (0u32, 0u64, 0u64, 0u64);
    for p in rgba.as_chunks::<4>().0 {
        let (rf, gf, bf) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let saturation = if max > 0.0 { (max - min) / max } else { 0.0 };
        if saturation >= 0.35 && max >= 0.45 {
            n += 1;
            r += u64::from(p[0]);
            g += u64::from(p[1]);
            b += u64::from(p[2]);
        }
    }
    (n > 0).then(|| Color32::from_rgb((r / u64::from(n)) as u8, (g / u64::from(n)) as u8, (b / u64::from(n)) as u8))
}

/// Draw the notch player: the strip opening into its card. Everything is placed in
/// screen points, then shifted to the window's corner.
pub fn ui(app: &mut App, ui: &mut Ui, now: f64) {
    let ctx = ui.ctx().clone();
    if app.dialog.is_none() && app.done_adds.waiting() {
        app.dialog = app.done_adds.next_question();
    }
    if matches!(app.dialog, Some(Dialog::PickPlaylist { .. }))
        && !modal_open(&ctx)
        && app.library_requested.elapsed() >= Duration::from_secs(1)
    {
        app.request_library();
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-modal"), app.dialog.is_some()));
    let Some(g) = geometry(ctx.pixels_per_point()) else { return };
    // The window is laid over the screen, so its corner is the screen's: never read
    // back from the window, whose reports can lag a frame and make everything jump.
    let origin = g.screen.min.to_vec2();
    let local = |r: Rect| r.translate(-origin);

    let l = list_t(&ctx);
    let y = lyrics_t(&ctx);
    let pass = ctx.cumulative_pass_nr();
    let (over, h) = match app.mini.notch_hover {
        Some((p, over, h)) if p == pass => (over, h),
        _ => hover(&ctx, &g),
    };
    if !over {
        set_list(&ctx, false);
    }
    let colors = gradient(app);
    let idle = local(g.idle);
    let card = local(card_rect(&g, l, y));
    let shape = lerp_rect(idle, card, h);
    let below = if g.has_notch { g.notch_h } else { 0.0 };
    let live = over && h > 0.9 && !modal_open(&ctx);

    // Register the background first so controls and lyric rows can take their own clicks.
    if !modal_open(&ctx) && !egui::Popup::is_any_open(&ctx) && pointer_over(&ctx, &g, h) {
        let backdrop = named(
            ui.interact(shape, ui.scope_id().with("notch-expand"), Sense::click()),
            crate::tr!("player-full-window"),
        ).on_hover_cursor(egui::CursorIcon::PointingHand);
        if backdrop.clicked() {
            app.actions.push(Action::Mini(false));
        }
    }
    // Square top corners join the hardware notch at the screen edge.
    let radius = radius(&g, h) as u8;
    let top = if g.has_notch { 0 } else { radius };
    ui.painter().rect_filled(shape, CornerRadius { nw: top, ne: top, sw: radius, se: radius }, Color32::BLACK);
    tint(ui, shape, shape.top() + below, f32::from(radius), colors[0], h);

    let track = app.current().cloned();
    let pad = 16.0;
    let content_top = card.top() + if g.has_notch { g.notch_h + HARDWARE_GAP } else { 12.0 };

    // The cover is a record: one disc moving from the left wing to the card's corner,
    // turning while the music plays.
    let side = if g.has_notch { (g.notch_h - 8.0 * g.native_to_ui).max(10.0 * g.native_to_ui) } else { 26.0 * g.native_to_ui };
    let cover_idle = Rect::from_min_size(pos2(idle.left() + 6.0 * g.native_to_ui, idle.center().y - side / 2.0), Vec2::splat(side));
    let cover_card = Rect::from_min_size(pos2(card.left() + pad, content_top), Vec2::splat(64.0));
    let cover = lerp_rect(cover_idle, cover_card, h);
    let (center, r) = (cover.center(), cover.width() / 2.0);
    match &track {
        Some(t) => paint_disc(ui, center, r, &t.thumbs, disc_angle(&ctx, app.playing()), Color32::WHITE, 160),
        None => {
            ui.painter().circle_filled(center, r, Color32::from_white_alpha(22));
            icon_at(ui, center, icon::MUSIC, r * 0.8, Color32::from_white_alpha(140));
        }
    }

    // Wheel and keyboard changes briefly show their level. The speaker and the
    // visualizer keep their own spaces.
    let time = ctx.input(|i| i.time);
    let level_id = egui::Id::unique("notch-volume-level");
    let shown_id = egui::Id::unique("notch-volume-shown");
    let level = app.audio.volume();
    if ctx.data(|d| d.get_temp::<f32>(level_id)).is_some_and(|old| (old - level).abs() > f32::EPSILON) {
        ctx.data_mut(|d| d.insert_temp(shown_id, time));
    }

    // The waveform: from the right wing to the card's top right.
    let wing_idle = Rect::from_min_max(pos2(idle.right() - WING_R * g.native_to_ui, idle.top()), idle.right_bottom());
    let wing_card = Rect::from_min_size(pos2(card.right() - pad - 44.0, content_top), vec2(44.0, 26.0));
    waveform(app, ui, lerp_rect(wing_idle, wing_card, h), colors, 1.0);

    // Everything else rides the shape's bottom edge: closing, it is drawn up into the
    // notch and fades on the way, so it never lingers over the real one.
    let a = smooth(((h - 0.2) / 0.5).clamp(0.0, 1.0));
    if a > 0.01 {
        let ct = content_top + (shape.bottom() - card.bottom());
        ui.set_clip_rect(Rect::from_min_max(pos2(shape.left(), shape.top() + below), shape.max));
        let text_x = cover_card.right() + 14.0;
        let text_w = (wing_card.left() - 8.0 - text_x).max(20.0);
        let (title, artists) = match &track {
            Some(t) => (t.title.clone(), t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")),
            None => (crate::tr!("player-nothing-playing").to_owned(), String::new()),
        };
        let explicit = track.as_ref().is_some_and(|t| t.explicit);
        let (title_font, artist_font) = (theme::semibold(14.0), theme::regular(11.5));
        let white = Color32::WHITE.gamma_multiply(a);
        let grey = Color32::from_rgb(0xA0, 0xA0, 0xA0).gamma_multiply(a);
        let title_at_pos = pos2(text_x, ct + 2.0);
        if !scrolling(ui, title_at_pos, &title, title_font.clone(), white, text_w, now) {
            title_at(ui, title_at_pos, &title, explicit, title_font, white, text_w);
        }
        let artist_pos = pos2(text_x, ct + 25.0);
        if !scrolling(ui, artist_pos, &artists, artist_font.clone(), grey, text_w, now) {
            text_at(ui, artist_pos, &artists, artist_font, grey, text_w);
        }
        // The player's controls, which Up next takes the place of while it is open.
        let am = a * (1.0 - l);
        if am > 0.01 {
            let controls = live && l < 0.1;
            let (left, right) = (card.left() + pad, card.right() - pad);
            let accent = app.accent_color();

            let tool_y = ct + TOOLS_Y;
            volume(app, ui, pos2(right - 12.0, tool_y), am, controls);
            tools(app, ui, pos2(right - 56.0, tool_y), am, controls);
            if let Some(song) = app.playing_track().or(track.as_ref())
                && round_button(ui, pos2(right - 100.0, tool_y), icon::LIST_PLUS, crate::tr!("ui-add-playlist"), "add-current", am, Color32::WHITE, false)
                && controls
            {
                app.actions.push(Action::AddToPlaylist(vec![song.clone()]));
            }
            if controls && let Some(at) = ctx.data(|d| d.get_temp::<f64>(shown_id)).filter(|at| time - at < VOLUME_SECS) {
                volume_badge(ui, pos2(wing_card.center().x, ct + 36.0), app.audio.volume(), am);
                ctx.request_repaint_after(Duration::from_secs_f64((at + VOLUME_SECS - time).max(0.0)));
            }

            // The song's position, the whole width: time played, the line, time left to go.
            let total = super::song_length(app, track.as_ref());
            let played = app.seek_drag.unwrap_or(app.audio.status.position_smooth().as_secs_f32()).min(total.max(0.0));
            let dim = Color32::from_white_alpha(130).gamma_multiply(am);
            let font = theme::regular(10.5);
            let ty = ct + SEEK_Y;
            crossfade(ui, "notch-time-played", pos2(left, ty), egui::Align::LEFT, &crate::ui::fmt_time(played as u32), font.clone(), dim);
            crossfade(ui, "notch-time-total", pos2(right, ty), egui::Align::RIGHT, &crate::ui::fmt_time(total as u32), font, dim);
            let bar = Rect::from_min_max(pos2(left + 42.0, ty + 5.0), pos2(right - 42.0, ty + 8.0));
            seek(app, ui, bar, track.as_ref(), colors, am, controls);

            // Like, shuffle, previous, play, next, repeat, Up next: seven evenly spaced,
            // play in the middle.
            let slot = (right - left) / 7.0;
            let cy = ct + TRANSPORT_Y;
            let at = |i: usize| pos2(left + slot * (i as f32 + 0.5), cy);
            let enabled = controls && track.is_some();

            like_button(app, ui, at(0), am, enabled);
            let shuffled = app.queue.shuffled();
            if round_button(ui, at(1), icon::SHUFFLE, crate::tr!("ui-shuffle"), "shuffle", am, if shuffled { accent } else { Color32::WHITE }, shuffled) && controls {
                app.toggle_shuffle();
            }
            if round_button(ui, at(2), icon::SKIP_BACK, crate::tr!("ui-previous"), "prev", am, Color32::WHITE, false) && enabled {
                app.prev();
            }
            let playing = app.playing();
            let play = Rect::from_center_size(at(3), vec2(48.0, 44.0));
            let resp = named(ui.interact(play, ui.scope_id().with("notch-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") })
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let hov = theme::anim_bool(&ctx, resp.id.with("h"), resp.hovered(), 0.15);
            let look = &crate::preset::active().app.controls;
            let scale = if resp.is_pointer_button_down_on() { look.press_scale } else { 1.0 + (look.play_hover_scale - 1.0) * hov };
            ui.painter().circle_filled(at(3), 17.0 * scale, Color32::WHITE.gamma_multiply(am));
            super::play_glyph(app, ui, at(3), 1.2 * scale, Color32::BLACK.gamma_multiply(am), now);
            if resp.clicked() && enabled {
                app.toggle();
            }
            if round_button(ui, at(4), icon::SKIP_FORWARD, crate::tr!("ui-next"), "next", am, Color32::WHITE, false) && enabled {
                app.next();
            }
            let (repeat_icon, repeating) = match app.queue.repeat {
                super::super::Repeat::Off => (icon::REPEAT, false),
                super::super::Repeat::All => (icon::REPEAT, true),
                super::super::Repeat::One => (icon::REPEAT_1, true),
            };
            if round_button(ui, at(5), repeat_icon, crate::tr!("ui-repeat"), "repeat", am, if repeating { accent } else { Color32::WHITE }, repeating) && controls {
                app.queue.repeat = app.queue.repeat.next();
            }
            if round_button(ui, at(6), icon::LIST_MUSIC, crate::tr!("ui-up-next"), "lists", am, Color32::WHITE, false) && controls {
                set_list(&ctx, true);
            }
        }

        if y > 0.01 && l < 0.1 {
            let area = Rect::from_min_max(pos2(card.left() + pad, content_top + LYRICS_Y), pos2(card.right() - pad, shape.bottom() - 12.0));
            if area.height() > 12.0 {
                let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-lyrics").max_rect(area));
                child.set_clip_rect(area.intersect(ui.clip_rect()));
                child.multiply_opacity(a * y);
                if !live || y < 0.9 {
                    child.disable();
                }
                lyrics_panel(app, &mut child, area, now);
            }
        }

        let al = a * l;
        if al > 0.01 {
            up_next(app, ui, Rect::from_min_max(pos2(card.left() + pad, ct + 76.0), pos2(card.right() - pad, shape.bottom() - 10.0)), al, live && l > 0.9 && list_open(&ctx), shape.bottom() - f32::from(radius));
        }
    }
    ui.set_clip_rect(ctx.content_rect());
    toast(app, ui, shape, now);

    if let Some(window) = crate::ui::titlebar::ns_window() {
        let editing = matches!(app.dialog, Some(Dialog::PickPlaylist { .. } | Dialog::NewPlaylist { .. }));
        if dialog_keyboard(&window, editing) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }
    if app.dialog.is_some() {
        set_click_through(false);
        draw_dialog(app, &ctx);
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-modal"), app.dialog.is_some()));

    // Kept after the controls: a click on the speaker changes the level, and must not be
    // read as a wheel turn by the next frame (which is what shows the number).
    ctx.data_mut(|d| d.insert_temp(level_id, app.audio.volume()));

    if app.playing() {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

fn draw_dialog(app: &mut App, ctx: &egui::Context) {
    // A successful creation opens the playlist page. Its detail can arrive before
    // the library lists it, so let the notch picker use that confirmed playlist.
    if matches!(app.dialog, Some(Dialog::PickPlaylist { .. }))
        && app.logged_in
        && let Page::Playlist(id) = &app.page
        && id.starts_with("PL")
        && !app.deleting_soon(id)
        && let Some(list) = app.lists.get(id).filter(|list| list.c.owned && !list.c.is_album)
        && !app.library.as_ref().is_some_and(|library| library.playlists.iter().any(|card| matches!(&card.target, Target::Playlist(p) if p == id)))
    {
        let target = Target::Playlist(id.clone());
        let card = Card {
            title: list.c.title.clone(),
            subtitle: list.c.subtitle.clone(),
            thumbs: list.c.thumbs.clone(),
            target: target.clone(),
            round: false,
            links: Vec::new(),
            album: None,
        };
        let had_library = app.library.is_some();
        let library = app.library.get_or_insert_with(|| Library {
            playlists: app.sidebar_cache.clone().unwrap_or_default(),
            albums: Vec::new(),
            podcasts: Vec::new(),
            artists: Vec::new(),
            playlists_failed: false,
            albums_failed: false,
            artists_failed: false,
        });
        library.playlists.retain(|c| c.target != target);
        library.playlists.insert(0, card);
        app.draw_dialog(ctx);
        // Keep the temporary row out of the shared library and sidebar cache.
        if !had_library {
            app.library = None;
        } else if let Some(library) = &mut app.library {
            library.playlists.retain(|c| c.target != target);
        }
    } else {
        app.draw_dialog(ctx);
    }
}

fn lyrics_panel(app: &mut App, ui: &mut Ui, area: Rect, now: f64) {
    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
    let before = app.actions.len();
    super::card_lyrics(app, ui, area, 1.0, now, true);

    let id = egui::Id::unique("notch-lyric-reader");
    let synced = app.lyrics.as_ref()
        .and_then(|(id, set)| app.lyric_prefs.choose(id, set).and_then(|provider| set.get(provider)))
        .is_some_and(|lyrics| lyrics.sync != crate::lyrics::Sync::None);
    if !synced || app.current().is_none() || app.actions[before..].iter().any(|a| matches!(a, Action::Seek(_))) {
        ui.data_mut(|d| d.remove::<(u64, f64)>(id));
        return;
    }

    let key = app.mini.lyric_key;
    // Only refresh the deadline when the lyrics renderer consumed a scroll.
    if ui.is_enabled() && scroll != 0.0 && ui.input(|i| i.smooth_scroll_delta.y == 0.0)
        && !super::super::autoscroll::probing(ui.ctx())
    {
        ui.data_mut(|d| d.insert_temp(id, (key, now + LYRIC_RESUME_SECS)));
    }
    if let Some((reader, until)) = ui.data(|d| d.get_temp::<(u64, f64)>(id)) {
        if reader != key {
            ui.data_mut(|d| d.remove::<(u64, f64)>(id));
        } else if now >= until {
            ui.data_mut(|d| d.remove::<(u64, f64)>(id));
            app.mini.lyric_view.resume();
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(until - now));
        }
    }
}

/// The card's colour deepens below the hardware notch, whose band stays black.
fn tint(ui: &Ui, shape: Rect, top: f32, radius: f32, color: Color32, k: f32) {
    let bottom = shape.bottom();
    if k < 0.01 || bottom - top < 8.0 {
        return;
    }
    let r = radius.min((bottom - top) / 2.0);
    let mut rows = vec![top, bottom - r];
    rows.extend((1..=8).map(|i| bottom - r + r * (i as f32 / 8.0 * std::f32::consts::FRAC_PI_2).sin()));
    let mut mesh = egui::Mesh::default();
    for (n, &y) in rows.iter().enumerate() {
        let inset = if y > bottom - r { r - (r * r - (y - (bottom - r)).powi(2)).max(0.0).sqrt() } else { 0.0 };
        let c = color.gamma_multiply(0.32 * ((y - top) / (bottom - top)).clamp(0.0, 1.0) * k);
        mesh.colored_vertex(pos2(shape.left() + inset, y), c);
        mesh.colored_vertex(pos2(shape.right() - inset, y), c);
        if n > 0 {
            let i = 2 * (n as u32 - 1);
            mesh.add_triangle(i, i + 1, i + 3);
            mesh.add_triangle(i, i + 3, i + 2);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Up next: the queue, one song per row, opened scrolled to the one playing and moved by
/// the wheel; a click plays that song and the list stays open. `a`: how visible;
/// `live`: whether it takes clicks yet; `safe_bottom`: the y the shape stops being a full
/// width (where its bottom corner's curve begins), so the scrollbar can stop there.
fn up_next(app: &mut App, ui: &mut Ui, area: Rect, a: f32, live: bool, safe_bottom: f32) {
    let ctx = ui.ctx().clone();
    let heading = Rect::from_min_size(area.min, vec2(area.width(), 32.0));
    text_at(ui, heading.min + vec2(2.0, 3.0), crate::tr!("ui-up-next"), theme::semibold(12.0), Color32::from_rgb(0xA0, 0xA0, 0xA0).gamma_multiply(a), heading.width() - 32.0);
    if round_button(ui, pos2(heading.right() - 12.0, heading.center().y), icon::CHEVRON_DOWN, crate::tr!("ui-close"), "list-back", a, Color32::WHITE, false) && live {
        set_list(&ctx, false);
    }

    let list = Rect::from_min_max(pos2(area.left(), heading.bottom() + 4.0), area.max);
    let entries = &app.queue.entries;
    if entries.is_empty() {
        text_at(ui, list.min + vec2(2.0, 8.0), crate::tr!("ui-empty-queue"), theme::regular(12.0), Color32::from_white_alpha(120).gamma_multiply(a), list.width());
        return;
    }
    let current = app.queue.index;
    let accent = app.accent_color();
    // Starts at the song playing each time the list is opened.
    let (fresh, since) = list_frame(&ctx);
    // The same scroll as the big lists, bounce past the end included: one `ScrollArea`,
    // so the wheel, the momentum and the rubber band are exactly the ones the full
    // screen queue gets, instead of a hand-rolled copy of them that stutters.
    let mut area = egui::ScrollArea::vertical()
        .id_salt("notch-list")
        .auto_shrink(false)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    if fresh {
        area = area.vertical_scroll_offset(current.map_or(0.0, |i| i as f32 * ROW_H));
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    // The rows sit at a fixed pitch, so the layout's own spacing is out of the way.
    child.style_mut().spacing.item_spacing.y = 0.0;
    let mut picked = None;
    let mut menu_buttons = Vec::new();
    let out = area.show(&mut child, |ui| {
        for (i, entry) in entries.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
            let row = Rect::from_min_size(rect.min, vec2(rect.width(), ROW_H - 4.0));
            if row.intersect(ui.clip_rect()).height() < 1.0 {
                continue;
            }
            // Each row rises a little and fades in, a beat after the one above it.
            let rank = ((row.top() - list.top()) / ROW_H).max(0.0);
            let p = theme::ease_out((since - 0.06 - rank * 0.05) / theme::secs(0.28) as f32);
            if p < 1.0 {
                ctx.request_repaint();
            }
            let a = a * p;
            let row = row.translate(vec2(0.0, 10.0 * (1.0 - p)));
            let track = &entry.track;
            let add = Rect::from_min_max(pos2(row.right() - 36.0, row.top()), row.max);
            let play = Rect::from_min_max(row.min, pos2(add.left(), row.bottom()));
            let sense = if live { Sense::click() } else { Sense::hover() };
            let resp = ui.interact(play, ui.scope_id().with(("notch-queue-row", i, &track.id)), sense);
            let resp = named(resp, &track.title).on_hover_cursor(egui::CursorIcon::PointingHand);
            let now_playing = current == Some(i);
            let hov = theme::anim_bool(&ctx, resp.id.with("h"), resp.hovered() && live, 0.12);
            let fill = if now_playing { 30.0 } else { 26.0 * hov };
            ui.painter().rect_filled(row, 8.0, Color32::from_white_alpha((fill * a) as u8));
            let cover = Rect::from_min_size(pos2(row.left() + 4.0, row.center().y - 14.0), Vec2::splat(28.0));
            paint_cover(ui, cover, &track.thumbs, 5.0, 1.0);
            // The cover can't fade itself: black goes over it, as the card is black.
            ui.painter().rect_filled(cover, 5.0, Color32::BLACK.gamma_multiply(1.0 - p));
            let right = add.left() - 6.0;
            let time = track.duration.map(crate::ui::fmt_time).unwrap_or_default();
            let time_w = text_at(ui, pos2(right - 34.0, row.center().y - 7.0), &time, theme::regular(10.5), Color32::from_white_alpha(120).gamma_multiply(a), 34.0).width();
            let text_x = cover.right() + 10.0;
            let text_w = (right - time_w - 10.0 - text_x).max(20.0);
            let name_color = if now_playing { accent } else { Color32::WHITE };
            text_at(ui, pos2(text_x, row.top() + 3.0), &track.title, theme::semibold(12.0), name_color.gamma_multiply(a), text_w);
            let artists = track.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
            text_at(ui, pos2(text_x, row.top() + 18.0), &artists, theme::regular(10.5), Color32::from_rgb(0xA0, 0xA0, 0xA0).gamma_multiply(a), text_w);
            let button = named(ui.interact(add, ui.scope_id().with(("notch-queue-menu", i, &track.id)), sense), crate::tr!("ui-song-options"))
                .on_hover_text(crate::tr!("ui-song-options"))
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let h = theme::anim_bool(&ctx, button.id.with("h"), button.hovered(), 0.12);
            ui.painter().circle_filled(add.center(), 14.0, Color32::from_white_alpha((25.5 * h * a) as u8));
            icon_at(ui, add.center(), icon::ELLIPSIS_VERTICAL, 16.0, Color32::WHITE.gamma_multiply(a * (0.7 + 0.3 * h)));
            menu_buttons.push((button, i, track.clone(), entry.row.clone()));
            if live && resp.clicked() {
                picked = Some(i);
            }
        }
    });
    // The bar rides the notch's inner edge, past the list's own right inset, so it is
    // clipped to the shape there rather than to the list.
    let edge = ui.clip_rect().right();
    ui.set_clip_rect(Rect::from_min_max(pos2(list.left(), list.top()), pos2(edge, list.bottom())));
    scrollbar(ui, list, edge, safe_bottom, out.content_size.y, out.state.clamped_offset().y);
    // Use the main queue's menu and actions for the row that owns this button.
    for (button, index, track, row) in menu_buttons {
        let liked = app.ratings.is_liked(super::super::ratings::rating_id(&track), &app.liked);
        let remove = row.filter(|r| app.own_row(r).is_some()).map(widgets::PlaylistRemove::Queued);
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
    if let Some(i) = picked {
        app.actions.push(Action::QueueJump(i));
        // The list stays open: it closes only via the chevron or when the pointer
        // leaves the card (`hover` calls `set_list(false)` then).
    }
}

fn sleep_label(app: &App) -> String {
    match app.sleep {
        None => crate::tr!("player-sleep-off").to_owned(),
        Some(super::super::Sleep::SongEnd) => crate::tr!("player-sleep-song-end").to_owned(),
        Some(super::super::Sleep::At(at)) => crate::tr!("player-sleep-minutes", minutes = at.saturating_duration_since(std::time::Instant::now()).as_secs().div_ceil(60)),
    }
}

/// Shared by Now playing and the notch; the audio engine owns the actual deadline.
fn sleep_choices(app: &mut App, ui: &mut Ui) {
    let mut pick = None;
    if widgets::menu_choice(ui, crate::tr!("player-sleep-off"), app.sleep.is_none()) {
        pick = Some(None);
    }
    for m in [15, 30, 45, 60] {
        if widgets::menu_choice(ui, &crate::tr!("player-sleep-minutes", minutes = m), false) {
            pick = Some(Some(super::super::Sleep::At(std::time::Instant::now() + Duration::from_secs(m * 60))));
        }
    }
    if widgets::menu_choice(ui, crate::tr!("player-sleep-song-end"), app.sleep == Some(super::super::Sleep::SongEnd)) {
        pick = Some(Some(super::super::Sleep::SongEnd));
    }
    if let Some(sleep) = pick {
        app.set_sleep(sleep);
    }
}


/// The list's own bar: thin, hard against the notch's inner right edge (`edge`, past the
/// list's inset), fading in while pointed at, and gone with Hide scrollbars. Its track
/// stops at `safe_bottom` — where the shape's bottom corner begins to curve — so the
/// handle never rides out past the rounded edge.
fn scrollbar(ui: &Ui, list: Rect, edge: f32, safe_bottom: f32, total: f32, offset: f32) {
    let style = ui.style();
    let bar = &style.spacing.scroll;
    let max = (total - list.height()).max(0.0);
    if max <= 0.5 || list.height() < 24.0 {
        return;
    }
    let over = ui.ctx().input(|i| i.pointer.hover_pos()).is_some_and(|p| list.contains(p));
    let t = theme::anim_bool_soft(ui.ctx(), "notch-list-bar", over, 0.18);
    let opacity = egui::lerp(bar.dormant_handle_opacity..=bar.active_handle_opacity, t);
    if opacity <= 0.01 {
        return;
    }
    // Thin, and flush against the notch's inner right edge.
    let width = 3.0;
    let x = edge - width;
    let height = (list.height() * (list.height() / total)).clamp(bar.handle_min_length.max(18.0), list.height());
    // The track ends where the bottom corner's curve begins, so the handle stays on the
    // black; it can't be shorter than the handle itself.
    let track = (safe_bottom - list.top()).max(height);
    let y = list.top() + (track - height) * (offset / max).clamp(0.0, 1.0);
    let handle = Rect::from_min_size(pos2(x, y), vec2(width, height));
    let color = if bar.foreground_color { style.visuals.widgets.noninteractive.fg_stroke.color } else { style.visuals.widgets.inactive.bg_fill };
    ui.painter().rect_filled(handle, width / 2.0, color.gamma_multiply(opacity));
}

/// A short text such as `1:23` that changes by cross-fading, the way the Flutter player's
/// `AnimatedDigitsText` does: only the characters that changed fade, the old one out while
/// the new one comes in at the same place, slowly. Every digit has a slot as wide as the
/// widest digit, so the colon and the rest don't shift as the numbers change. `anchor` is
/// the left edge, the right edge or the middle of the run, as `align` says.
fn crossfade(ui: &Ui, id: &str, anchor: Pos2, align: egui::Align, text: &str, font: egui::FontId, color: Color32) {
    let now = ui.input(|i| i.time);
    let key = egui::Id::unique(id);
    // The text before, the text now, and when it changed.
    let (mut old, mut cur, mut since): (String, String, f64) = ui.ctx().data(|d| d.get_temp(key)).unwrap_or((text.to_owned(), text.to_owned(), now - 10.0));
    if cur != text {
        // A different length (a minute turning over to ten) just changes, with no fade.
        old = std::mem::replace(&mut cur, text.to_owned());
        since = if old.chars().count() == cur.chars().count() { now } else { now - 10.0 };
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, (old.clone(), cur.clone(), since)));
    // Animation off: it's there from its first frame, not faded in.
    let t = if theme::anim_off() {
        1.0
    } else {
        theme::ease_out(((now - since) / theme::secs(0.7)) as f32)
    };
    let size = |c: char| ui.painter().layout_no_wrap(c.to_string(), font.clone(), color).size().x;
    let slot = ('0'..='9').map(size).fold(0.0, f32::max);
    let width = |c: char| if c.is_ascii_digit() { slot } else { size(c) };
    let total: f32 = cur.chars().map(width).sum();
    let mut x = match align {
        egui::Align::Center => anchor.x - total / 2.0,
        egui::Align::Max => anchor.x - total,
        _ => anchor.x,
    };
    let old_chars: Vec<char> = old.chars().collect();
    for (i, c) in cur.chars().enumerate() {
        let w = width(c);
        let put = |c: char, k: f32| {
            let galley = ui.painter().layout_no_wrap(c.to_string(), font.clone(), color);
            let at = pos2(x + (w - galley.size().x) / 2.0, anchor.y);
            // The override, not the fallback: the galley was laid out with `color`, and
            // `Painter::galley` would let that color win, drawing both digits at full
            // strength over each other instead of fading one into the other.
            ui.painter().galley_with_override_text_color(at, galley, color.gamma_multiply(k));
        };
        match old_chars.get(i) {
            Some(&was) if was != c && t < 1.0 => {
                put(was, 1.0 - t);
                put(c, t);
            }
            _ => put(c, 1.0),
        }
        x += w;
    }
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
}

/// The record's turn so far (radians): it keeps turning while the music plays.
fn disc_angle(ctx: &egui::Context, playing: bool) -> f32 {
    let id = egui::Id::unique("notch-disc");
    let mut angle = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    if playing {
        angle = (angle + ctx.input(|i| i.stable_dt) * 1.6) % std::f32::consts::TAU;
        ctx.data_mut(|d| d.insert_temp(id, angle));
    }
    angle
}

/// Text too long for `width`, run past it and around again, fading out at both ends.
/// False when it fits: the caller draws it as usual.
fn scrolling(ui: &Ui, pos: Pos2, text: &str, font: egui::FontId, color: Color32, width: f32, now: f64) -> bool {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    if galley.size().x <= width {
        return false;
    }
    const GAP: f32 = 36.0;
    const SPEED: f32 = 28.0;
    const PAUSE: f64 = 1.4;
    const FADE: f32 = 14.0;
    let travel = galley.size().x + GAP;
    let cycle = f64::from(travel / SPEED) + PAUSE;
    let t = now % cycle;
    let off = if t < PAUSE { 0.0 } else { (t - PAUSE) as f32 * SPEED };
    let clip = Rect::from_min_size(pos, vec2(width, galley.size().y)).intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(clip);
    painter.galley(pos - vec2(off, 0.0), galley.clone(), color);
    painter.galley(pos + vec2(travel - off, 0.0), galley.clone(), color);

    // Black over the ends, since the card is black: the text dims into them. The start
    // is clear while it rests there, and dims as it sets off.
    let edge = Rect::from_min_size(pos, vec2(width, galley.size().y));
    // Dims as it sets off and clears again as the second copy arrives, so the
    // lap's end looks like its start: a jump there shows as a blink every lap.
    let left = (off / FADE).min((travel - off) / FADE).clamp(0.0, 1.0);
    let mut mesh = egui::Mesh::default();
    let mut fade = |x0: f32, x1: f32, a0: f32, a1: f32| {
        let c = |a: f32| Color32::from_black_alpha((255.0 * a) as u8);
        let i = mesh.vertices.len() as u32;
        for (x, y, a) in [(x0, edge.top(), a0), (x1, edge.top(), a1), (x1, edge.bottom(), a1), (x0, edge.bottom(), a0)] {
            mesh.colored_vertex(pos2(x, y), c(a));
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    };
    fade(edge.left(), edge.left() + FADE, left, 0.0);
    fade(edge.right() - FADE, edge.right(), 0.0, 1.0);
    painter.add(egui::Shape::mesh(mesh));
    ui.ctx().request_repaint_after(Duration::from_millis(16));
    true
}

/// A message under the card, the way the main window shows one: it comes up, waits,
/// and goes (the app times it; `App::toast` starts it).
fn toast(app: &App, ui: &Ui, shape: Rect, now: f64) {
    let Some((msg, shown)) = &app.toast else { return };
    if *shown < 0.0 {
        return;
    }
    let age = (now - shown) as f32;
    let hold = app.toast_hold();
    let t = theme::ease_out(age / theme::secs(0.25) as f32) * (1.0 - ((age - hold) / theme::secs(0.4) as f32).clamp(0.0, 1.0));
    let galley = ui.painter().layout_no_wrap(msg.clone(), theme::regular(12.0), Color32::WHITE.gamma_multiply(t));
    let size = galley.size() + vec2(28.0, 18.0);
    let top = shape.bottom() + 10.0 + 8.0 * (1.0 - t);
    let rect = Rect::from_center_size(pos2(shape.center().x, top + size.y / 2.0), size);
    ui.painter().rect_filled(rect, size.y / 2.0, Color32::BLACK.gamma_multiply(t));
    ui.painter().galley(rect.min + vec2(14.0, 9.0), galley, Color32::WHITE);
    ui.ctx().request_repaint();
}

fn volume(app: &mut App, ui: &mut Ui, center: Pos2, opacity: f32, enabled: bool) {
    let level = app.audio.volume();
    let glyph = if level == 0.0 { icon::VOLUME_X } else if level < 0.5 { icon::VOLUME_1 } else { icon::VOLUME_2 };
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-volume").max_rect(Rect::from_center_size(center, vec2(40.0, 40.0))));
    if !enabled {
        child.disable();
    }
    let resp = round_control(&mut child, center, glyph, crate::tr!("ui-mute"), "mute", opacity, Color32::WHITE, false);
    let level_text = crate::tr!("player-notch-volume-hint");
    let resp = resp.on_hover_text(level_text);
    app.volume_wheel.cover(&child, resp.rect, false);
    if resp.clicked() {
        super::toggle_mute(app, &child);
        // The speaker's own icon now says silent or not: a click shows no number, and
        // above all no 0%, even if the wheel's was still up.
        child.data_mut(|d| d.insert_temp(egui::Id::unique("notch-volume-shown"), f64::NEG_INFINITY));
    }
}

fn volume_badge(ui: &Ui, center: Pos2, level: f32, opacity: f32) {
    let text = crate::tr!("player-notch-volume", percent = (level * 100.0).round());
    let galley = widgets::galley(ui, &text, theme::regular(10.0), Color32::WHITE.gamma_multiply(opacity), f32::INFINITY);
    let badge = Rect::from_center_size(center, galley.size() + vec2(12.0, 4.0));
    ui.painter().rect_filled(badge, 9.0, Color32::from_white_alpha((32.0 * opacity) as u8));
    ui.painter().galley(center - galley.size() / 2.0, galley, Color32::WHITE);
}

/// Secondary actions share one menu, leaving the card to the song and transport.
fn tools(app: &mut App, ui: &mut Ui, center: Pos2, opacity: f32, enabled: bool) {
    let ctx = ui.ctx().clone();
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-tools").max_rect(Rect::from_center_size(center, vec2(40.0, 40.0))));
    if !enabled {
        child.disable();
    }
    let resp = round_control(&mut child, center, icon::ELLIPSIS_VERTICAL, crate::tr!("ui-options"), "options", opacity, Color32::WHITE, false)
        .on_hover_text(crate::tr!("ui-options"));
    let devices = resp.id.with("devices");
    let mut open_devices = false;
    widgets::menu_popup(&resp).align(egui::RectAlign::BOTTOM_END).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        widgets::menu_body(ui, 280.0);
        let lyrics = lyrics_open(&ctx);
        if widgets::menu_choice(ui, crate::tr!("settings-lyrics"), lyrics) {
            set_lyrics(&ctx, !lyrics);
            app.mini.lyric_view.resume();
        }
        let keep = held(&ctx);
        if widgets::menu_choice(ui, crate::tr!("player-notch-keep-open"), keep) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-held"), !keep));
        }
        widgets::menu_divider(ui);
        if widgets::menu_action(ui, Some(icon::MONITOR_SPEAKER), crate::tr!("settings-output-device")) {
            open_devices = true;
        }
        if !app.jam.active() {
            let label = format!("{} · {}", crate::tr!("player-sleep-timer"), sleep_label(app));
            widgets::menu_submenu(ui, Some(icon::HISTORY), &label, |ui| {
                widgets::menu_body(ui, 220.0);
                sleep_choices(app, ui);
            });
            if app.sleep.is_some() {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
    });
    if open_devices {
        egui::Popup::open_id(&ctx, devices);
    }
    let popup = egui::Popup::new(devices, ctx.clone(), resp.rect, resp.layer_id)
        .open_memory(None).align(egui::RectAlign::BOTTOM_END).frame(theme::menu_frame(&ctx.global_style()));
    super::super::pages::play_on_menu(app, open_devices, popup, 320.0);
}

/// Share the player's filled heart and hold-to-unlike gesture, including its target
/// identity so a track change cannot finish a hold started on the previous song.
fn like_button(app: &mut App, ui: &mut Ui, center: Pos2, opacity: f32, enabled: bool) {
    let rect = Rect::from_center_size(center, vec2(40.0, 40.0));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-like").max_rect(rect));
    if !enabled {
        child.disable();
    }
    let ui = &child;
    let track = app.playing_track().or_else(|| app.current());
    let track_id = track.map(|t| t.id.as_str()).unwrap_or_default();
    let liked = app.heard_liked();
    let name = if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") };
    let resp = named(ui.interact(rect, ui.scope_id().with((track_id, app.generation)), Sense::click()), name)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let gesture = super::super::ratings::like_gesture(ui, &resp, (), liked, None);
    let resp = if gesture.hint { resp } else { resp.on_hover_text(name) };
    let hover = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let pop = theme::anim_bool(ui.ctx(), ("liked", track_id), liked, 0.3);
    ui.painter().circle_filled(center, 18.0, Color32::from_white_alpha((25.5 * hover * opacity) as u8));
    let size = 19.0 * (1.0 + (app.look().chrome.like_hover_scale - 1.0) * hover)
        * (1.0 + 0.25 * (pop * std::f32::consts::PI).sin());
    // The notch stays black even when the main window uses a light theme.
    let idle = theme::lerp_color(Color32::from_gray(160), Color32::WHITE, hover);
    let outline = theme::lerp_color(idle, theme::RED, pop).gamma_multiply(opacity);
    super::super::ratings::unlike_heart(ui, center, size, pop, outline, theme::RED.gamma_multiply(opacity), gesture.progress);
    if gesture.hint {
        super::super::ratings::unlike_hint(ui, &resp);
    }
    if gesture.activate {
        if !app.logged_in {
            app.toast(crate::tr!("status-sign-in-like"));
        } else if let Some(action) = app.heard_like_action(!liked) {
            app.actions.push(action);
        }
    }
}

/// One round control on the open card. `active` draws the accent dot under the icon,
/// the way the main player's control bar marks a lit button.
#[allow(clippy::too_many_arguments)]
fn round_button(ui: &mut Ui, center: egui::Pos2, glyph: char, name: &str, id: &str, opacity: f32, color: Color32, active: bool) -> bool {
    round_control(ui, center, glyph, name, id, opacity, color, active).on_hover_text(name).clicked()
}

#[allow(clippy::too_many_arguments)]
fn round_control(ui: &mut Ui, center: Pos2, glyph: char, name: &str, id: &str, opacity: f32, color: Color32, active: bool) -> egui::Response {
    let rect = Rect::from_center_size(center, vec2(40.0, 40.0));
    let resp = ui.interact(rect, ui.scope_id().with(("notch-btn", id)), Sense::click());
    let resp = named(resp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let look = &crate::preset::active().app.controls;
    let down = resp.is_pointer_button_down_on();
    let scale = if down { look.press_scale } else { 1.0 + (look.hover_scale - 1.0) * h };
    let fill = (24.0 / 255.0 * h).max(if down { look.press_fill } else { 0.0 });
    ui.painter().circle_filled(center, 12.0 * scale, Color32::from_white_alpha((255.0 * fill * opacity) as u8));
    let ink = color.gamma_multiply(opacity * (0.82 + 0.18 * h));
    if id == "sleep" {
        let stroke = egui::Stroke::new(1.5 * scale, ink);
        ui.painter().circle_stroke(center, 7.0 * scale, stroke);
        ui.painter().line_segment([center, center - vec2(0.0, 4.0 * scale)], stroke);
        ui.painter().line_segment([center, center + vec2(3.0 * scale, 0.0)], stroke);
    } else {
        icon_at(ui, center, glyph, 16.0 * scale, ink);
    }
    // The dot rides below the icon, never moving it: same place and size as the main
    // player's, two points under the button's bottom edge.
    if active {
        ui.painter().circle_filled(pos2(center.x, center.y + 16.0), 2.0, color.gamma_multiply(opacity));
    }
    resp
}

/// The visualizer: bars that jump from the middle outward. The middle bar follows the
/// bass and the ones beside it the higher bands, each a little slower than the one
/// inside it, so a beat spreads sideways. Never empty, even while the music rests.
fn waveform(app: &App, ui: &Ui, wing: Rect, colors: [Color32; 2], opacity: f32) {
    if opacity <= 0.01 || wing.width() < 10.0 || wing.height() < 6.0 {
        return;
    }
    const N: usize = 7;
    const MID: usize = N / 2;
    // The closed wing follows the hardware strip at every zoom; keep all seven
    // bands inside it rather than painting into the notch's hole.
    let fit = (wing.width() / 44.0).min(1.0);
    let w = 3.0 * fit;
    let gap = 3.0 * fit;
    // Which bands each distance from the middle listens to.
    const BAND: [usize; MID + 1] = [2, 5, 9, 13];
    // The middle is the tallest, the sides lower and lower.
    const SHAPE: [f32; MID + 1] = [1.0, 0.78, 0.58, 0.42];
    let bars = app.audio.status.spectrum();
    let playing = app.playing();
    let id = egui::Id::unique("notch-wave");
    // What each bar has been doing lately: its level on screen, its average and its peak.
    // The bars are judged against the song's own range, so a quiet song and a loud one
    // both use the whole height, and a beat stands out of whatever the song's level is.
    let mut st: [[f32; MID + 1]; 3] = ui.ctx().data(|d| d.get_temp(id)).unwrap_or([[0.0; MID + 1]; 3]);
    let [level, avg, peak] = &mut st;
    for d in 0..=MID {
        // The middle takes the loudest of the bass bands.
        let v = match (playing, d) {
            (false, _) => 0.0,
            (_, 0) => bars[..6].iter().copied().fold(0.0, f32::max),
            _ => (bars[BAND[d]] + bars[BAND[d] + 1]) / 2.0,
        };
        if playing {
            avg[d] += (v - avg[d]) * 0.015;
            // The peak follows the music up at once and settles back toward the average.
            peak[d] = if v > peak[d] { v } else { peak[d] + (avg[d] - peak[d]) * 0.004 };
            let range = (peak[d] - avg[d]).max(0.06);
            let x = (v - avg[d]) / range;
            let target = (0.4 + 0.6 * x).clamp(0.0, 1.0) * SHAPE[d];
            let up = 0.7 - 0.1 * d as f32;
            let k = if target > level[d] { up } else { 0.22 };
            level[d] += (target - level[d]) * k;
        } else {
            level[d] *= 0.85;
        }
    }
    let level = *level;
    ui.ctx().data_mut(|data| data.insert_temp(id, st));
    let max_h = (wing.height() - 4.0).clamp(8.0, 24.0);
    let total = N as f32 * w + (N as f32 - 1.0) * gap;
    let x = wing.center().x - total / 2.0;
    for i in 0..N {
        let d = i.abs_diff(MID);
        let t = i as f32 / (N - 1) as f32;
        let h = 3.0 + (max_h - 3.0) * level[d];
        let bar = Rect::from_center_size(pos2(x + i as f32 * (w + gap) + w / 2.0, wing.center().y), vec2(w, h));
        let color = theme::lerp_color(theme::lerp_color(colors[0], Color32::WHITE, 0.12), colors[1], t);
        ui.painter().rect_filled(bar, 1.5, color.gamma_multiply(opacity));
    }
}

/// The song's position, a thin gradient line below the title.
fn seek(app: &mut App, ui: &mut Ui, bar: Rect, track: Option<&crate::model::Track>, colors: [Color32; 2], opacity: f32, live: bool) {
    let total = super::song_length(app, track);
    let status = app.audio.status.clone();
    let pos = app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0));
    let frac = if total > 0.0 { (pos / total).clamp(0.0, 1.0) } else { 0.0 };
    ui.painter().rect_filled(bar, 1.5, Color32::from_white_alpha((40.0 * opacity) as u8));
    let right = bar.left() + bar.width() * frac;
    if right - bar.left() > 0.5 {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(pos2(bar.left(), bar.top()), colors[0].gamma_multiply(opacity));
        mesh.colored_vertex(pos2(right, bar.top()), colors[1].gamma_multiply(opacity));
        mesh.colored_vertex(pos2(right, bar.bottom()), colors[1].gamma_multiply(opacity));
        mesh.colored_vertex(pos2(bar.left(), bar.bottom()), colors[0].gamma_multiply(opacity));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    }
    if !live || total <= 0.0 {
        return;
    }
    // Keep the seek hit area between the two rows of controls.
    let hit = Rect::from_min_max(bar.min - vec2(0.0, 8.0), bar.max + vec2(0.0, 3.0));
    let resp = ui.interact(hit, ui.scope_id().with("notch-seek"), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(p) = resp.interact_pointer_pos() {
        let at = ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0) * total;
        if resp.dragged_by(egui::PointerButton::Primary) {
            app.seek_drag = Some(at);
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) || resp.clicked() {
            app.seek_drag = None;
            app.actions.push(Action::Seek(at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_controls_and_queue_inside_the_card() {
        for zoom in [0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
            for has_notch in [false, true] {
                let k = 1.0 / zoom;
                let notch_h = 34.0 * k;
                let top_center = pos2(-400.0 * k, 20.0 * k);
                let hover = hover_rect(top_center, notch_h, has_notch);
                let g = Geometry {
                    screen: Rect::from_min_size(pos2(-1512.0 * k, 0.0), vec2(1512.0, 982.0) * k),
                    idle: Rect::from_min_size(top_center - vec2(100.0 * k, 0.0), vec2(200.0, 34.0) * k),
                    hover,
                    notch_h,
                    has_notch,
                    native_to_ui: k,
                };
                let content_top = hover.top() + if has_notch { notch_h + HARDWARE_GAP } else { 12.0 };
                let controls = Rect::from_min_max(
                    pos2(hover.left() + 16.0, content_top),
                    pos2(hover.right() - 16.0, content_top + TRANSPORT_Y + 22.0),
                );
                assert!(hover.contains_rect(controls), "clipped controls at zoom {zoom}");
                assert_eq!(hover.center().x, top_center.x);
                assert_eq!(hover.width(), HOVER_W);
                assert_eq!(card_rect(&g, 0.0, 0.0), hover);
                let open = card_rect(&g, 1.0, 0.0);
                let list_top = content_top + 76.0 + 32.0 + 4.0;
                assert!(open.bottom() - 10.0 - list_top >= 3.0 * ROW_H);
                let lyrics = card_rect(&g, 0.0, 1.0);
                assert!(lyrics.bottom() - 12.0 - (content_top + LYRICS_Y) >= 120.0, "clipped lyrics at zoom {zoom}");
            }
        }
    }

    #[test]
    fn lyrics_and_queue_are_exclusive_and_reentering_releases_the_card() {
        let ctx = egui::Context::default();
        set_lyrics(&ctx, true);
        assert!(lyrics_open(&ctx));
        assert!(!list_open(&ctx));
        set_list(&ctx, true);
        assert!(list_open(&ctx));
        assert!(!lyrics_open(&ctx));
        set_lyrics(&ctx, true);
        assert!(!list_open(&ctx));
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-held"), true));
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-menu-area"), Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0))));
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-volume-shown"), 3.0));
        assert!(held(&ctx));
        reset_hover(&ctx);
        assert!(!held(&ctx));
        assert!(!lyrics_open(&ctx));
        assert!(!list_open(&ctx));
        assert_eq!(lyrics_t(&ctx), 0.0);
        // The last menu's place and number must not greet the next visit.
        assert_eq!(ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique("notch-menu-area"))), Some(Rect::NOTHING));
        assert_eq!(ctx.data(|d| d.get_temp::<f64>(egui::Id::unique("notch-volume-shown"))), Some(f64::NEG_INFINITY));
    }

    #[test]
    fn transparent_corners_and_hover_grace_do_not_take_clicks() {
        let rect = Rect::from_min_size(pos2(100.0, 0.0), vec2(380.0, 170.0));
        for has_notch in [false, true] {
            assert!(contains_shape(rect, 22.0, has_notch, rect.center()));
            assert!(!contains_shape(rect, 22.0, has_notch, rect.left_bottom()));
            assert!(!contains_shape(rect, 22.0, has_notch, rect.right_bottom()));
            let outside = rect.right_center() + vec2(10.0, 0.0);
            assert!(rect.expand(KEEP_OPEN).contains(outside));
            assert!(!contains_shape(rect, 22.0, has_notch, outside));
        }
        assert!(contains_shape(rect, 22.0, true, rect.left_top()));
        assert!(!contains_shape(rect, 22.0, false, rect.left_top()));
    }

    #[test]
    fn closing_frames_do_not_consume_the_next_list_opening() {
        let ctx = egui::Context::default();
        set_list(&ctx, true);
        assert!(list_frame(&ctx).0);
        assert!(!list_frame(&ctx).0);
        // Chevron closes while still hovered; fading frames keep drawing the list.
        set_list(&ctx, false);
        for _ in 0..3 {
            assert!(!list_frame(&ctx).0);
        }
        set_list(&ctx, true);
        assert!(list_frame(&ctx).0);
        // Repeated open requests during one opening must not reset scrolling.
        set_list(&ctx, true);
        assert!(!list_frame(&ctx).0);
        reset_hover(&ctx);
        assert!(!list_open(&ctx));
        assert_eq!(list_t(&ctx), 0.0);
        assert!(!list_frame(&ctx).0);
        set_list(&ctx, true);
        assert!(list_frame(&ctx).0);
    }
}

