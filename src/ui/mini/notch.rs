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
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSColor, NSEvent, NSMainMenuWindowLevel, NSScreen, NSWindowCollectionBehavior, NSWindowStyleMask, NSWindowTitleVisibility,
};

use super::super::widgets::{icon_at, named, paint_cover, paint_disc, text_at, title_at};
use crate::theme::{self, icon};
use crate::ui::{Action, App};

/// The wing on the right of the notch, where the waveform sits (egui points).
const WING_R: f32 = 56.0;
/// The expanded card: a compact Dynamic Island shape.
const HOVER_W: f32 = 380.0;
const HOVER_H: f32 = 170.0;
/// The card with Up next open.
const LIST_H: f32 = 300.0;
const ROW_H: f32 = 40.0;
/// A Mac without a notch: a Dynamic Island-like pill under the middle of the menu bar.
const PILL_W: f32 = 220.0;
const PILL_H: f32 = 34.0;
/// How far past the open card the pointer may stray before it closes, so a click near
/// the edge doesn't close it (egui points).
const KEEP_OPEN: f32 = 28.0;
/// How far past its end the Up next list may be pulled before it springs back (egui points).
const PULL_MAX: f32 = 64.0;
/// Opening into the card on hover, and closing (written seconds).
const HOVER_SECS: f64 = 0.34;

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

    let (notch_h, idle_w, idle_h, idle_x, hover_x, y) = if has_notch {
        let x = left.origin.x as f32 + left.size.width as f32;
        let w = ((right.origin.x as f32) - x).max(80.0);
        let center = x + w / 2.0;
        // The wings are the width the shape wants on each side, so the strip is not
        // quite centred on the hole; the open card is.
        let left_wing = safe + 12.0;
        (safe, left_wing + w + WING_R, safe, center - w / 2.0 - left_wing, center - HOVER_W / 2.0, top)
    } else {
        let w = frame.size.width as f32;
        let center = frame.origin.x as f32 + w / 2.0;
        (PILL_H, PILL_W, PILL_H, center - PILL_W / 2.0, center - HOVER_W / 2.0, top + 4.0)
    };

    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(points(x), points(y)), vec2(points(w), points(h)));
    Some(Geometry {
        screen: at(frame.origin.x as f32, top, frame.size.width as f32, frame.size.height as f32),
        idle: at(idle_x, y, idle_w, idle_h),
        hover: at(hover_x, y, HOVER_W, HOVER_H),
        notch_h: points(notch_h),
        has_notch,
    })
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

/// Whether the pointer is on the collapsed strip, the handle that opens the card.
pub fn over_strip(ppp: f32, g: &Geometry) -> bool {
    mouse(ppp).is_some_and(|p| g.idle.expand(2.0).contains(p))
}

/// Whether the pointer is on the player, and how far the card has opened, 0 to 1. Once
/// open, the whole card keeps it open; closed, only the strip opens it.
pub fn hover(ctx: &egui::Context, g: &Geometry) -> (bool, f32) {
    let id = egui::Id::unique(("notch-hover", HOVER_GEN.get()));
    let was = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let area = if was { card_rect(g, list_t(ctx)) } else { g.idle };
    let pointer = mouse(ctx.pixels_per_point());
    let mut over = pointer.is_some_and(|p| area.expand(if was { KEEP_OPEN } else { 2.0 }).contains(p));
    // A moment's grace after leaving, so the edge of the card doesn't open and close it
    // on a pointer that wavers across it.
    let seen_id = egui::Id::unique("notch-over-at");
    let time = ctx.input(|i| i.time);
    if over {
        ctx.data_mut(|d| d.insert_temp(seen_id, time));
    } else if was && time - ctx.data(|d| d.get_temp::<f64>(seen_id)).unwrap_or(0.0) < 0.15 {
        over = true;
    }
    // Closed by a pick: it stays closed until the pointer has left the card.
    let dismissed_id = egui::Id::unique("notch-dismissed");
    if ctx.data(|d| d.get_temp::<bool>(dismissed_id)).unwrap_or(false) {
        if !pointer.is_some_and(|p| card_rect(g, 0.0).expand(KEEP_OPEN).contains(p)) {
            ctx.data_mut(|d| d.insert_temp(dismissed_id, false));
        }
        over = false;
    }
    if over != was {
        ctx.data_mut(|d| d.insert_temp(id, over));
    }
    let t = ctx.animate_bool_with_time(id.with("t"), over, theme::secs(HOVER_SECS) as f32);
    (over, smooth(t))
}

/// Close the card now, though the pointer is still over it.
fn dismiss(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-dismissed"), true));
}

/// The card starts closed again: it must not still be as open as it was when the player
/// last left the screen.
pub fn reset_hover() {
    HOVER_GEN.set(HOVER_GEN.get().wrapping_add(1));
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

/// The card, taller while the playlists are open (`l`, 0 to 1).
fn card_rect(g: &Geometry, l: f32) -> Rect {
    let k = g.hover.height() / HOVER_H;
    Rect::from_min_size(g.hover.min, vec2(g.hover.width(), g.hover.height() + (LIST_H - HOVER_H) * k * l))
}

fn list_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-list"))).unwrap_or(false)
}

fn set_list(ctx: &egui::Context, on: bool) {
    if !on {
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-list-seen"), false));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-list"), on));
}

/// How far the playlists have opened, eased.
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

fn restore_with_alpha(alpha: f64) {
    let Some(window) = crate::ui::titlebar::ns_window() else { return };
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
    let Some(g) = geometry(ctx.pixels_per_point()) else { return };
    // The window is laid over the screen, so its corner is the screen's: never read
    // back from the window, whose reports can lag a frame and make everything jump.
    let origin = g.screen.min.to_vec2();
    let local = |r: Rect| r.translate(-origin);

    let l = list_t(&ctx);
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
    let card = local(card_rect(&g, l));
    let shape = lerp_rect(idle, card, h);
    let below = if g.has_notch { g.notch_h } else { 0.0 };

    // Solid black, joined to the hardware notch at the screen's edge: square top
    // corners (a pill without a notch rounds them too), the bottom ones rounder as it opens.
    let round = if g.has_notch { 10.0 } else { PILL_H / 2.0 };
    let radius = (round + (22.0 - round) * h).round() as u8;
    let top = if g.has_notch { 0 } else { radius };
    ui.painter().rect_filled(shape, CornerRadius { nw: top, ne: top, sw: radius, se: radius }, Color32::BLACK);
    tint(ui, shape, shape.top() + below, f32::from(radius), colors[0], h);

    let track = app.current().cloned();
    let pad = 16.0;
    let content_top = card.top() + if g.has_notch { g.notch_h + 8.0 } else { 12.0 };

    // The cover is a record: one disc moving from the left wing to the card's corner,
    // turning while the music plays.
    let side = if g.has_notch { (g.notch_h - 8.0).max(10.0) } else { 26.0 };
    let cover_idle = Rect::from_min_size(pos2(idle.left() + 6.0, idle.center().y - side / 2.0), Vec2::splat(side));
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
    let live = h > 0.9;
    let cover_hit = ui.interact(cover, ui.scope_id().with("notch-cover"), Sense::click());
    if live && cover_hit.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        app.actions.push(Action::Mini(false));
    }

    // The waveform: from the right wing to the card's top right.
    let wing_idle = Rect::from_min_max(pos2(idle.right() - WING_R, idle.top()), idle.right_bottom());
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
        let title_hit = ui.interact(Rect::from_min_size(pos2(text_x, ct), vec2(text_w, 46.0)), ui.scope_id().with("notch-title"), Sense::click());
        if live && title_hit.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            app.actions.push(Action::Mini(false));
        }

        // The player's controls, which Up next takes the place of while it is open.
        let am = a * (1.0 - l);
        if am > 0.01 {
            let controls = live && l < 0.1;
            let (left, right) = (card.left() + pad, card.right() - pad);
            let accent = app.accent_color();

            // Mute, under the waveform.
            let level = app.audio.volume();
            let glyph = if level == 0.0 { icon::VOLUME_X } else if level < 0.5 { icon::VOLUME_1 } else { icon::VOLUME_2 };
            if round_button(ui, pos2(wing_card.right() - 12.0, ct + 46.0), glyph, crate::tr!("ui-mute"), "mute", am, Color32::WHITE) && controls {
                let kept = egui::Id::unique("notch-volume-kept");
                if level > 0.0 {
                    ctx.data_mut(|d| d.insert_temp(kept, level));
                    app.audio.set_volume(0.0);
                } else {
                    let back = ctx.data(|d| d.get_temp::<f32>(kept)).unwrap_or(0.7);
                    app.audio.set_volume(back);
                }
            }

            // The song's position, the whole width: time played, the line, time left to go.
            let total = super::song_length(app, track.as_ref());
            let played = app.seek_drag.unwrap_or(app.audio.status.position_smooth().as_secs_f32()).min(total.max(0.0));
            let dim = Color32::from_white_alpha(130).gamma_multiply(am);
            let font = theme::regular(10.5);
            let ty = ct + 72.0;
            crossfade(ui, "notch-time-played", pos2(left, ty), false, &crate::ui::fmt_time(played as u32), font.clone(), dim);
            crossfade(ui, "notch-time-total", pos2(right, ty), true, &crate::ui::fmt_time(total as u32), font, dim);
            let bar = Rect::from_min_max(pos2(left + 42.0, ty + 5.0), pos2(right - 42.0, ty + 8.0));
            seek(app, ui, bar, track.as_ref(), colors, am);

            // Like, shuffle, previous, play, next, repeat, Up next: seven evenly spaced,
            // play in the middle.
            let slot = (right - left) / 7.0;
            let cy = ct + 106.0;
            let at = |i: usize| pos2(left + slot * (i as f32 + 0.5), cy);
            let enabled = controls && track.is_some();

            let liked = app.heard_liked();
            let name = if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") };
            if round_button(ui, at(0), icon::HEART, name, "like", am, if liked { theme::RED } else { Color32::WHITE }) && controls {
                if !app.logged_in {
                    // The same answer as the main window's heart.
                    app.toast(crate::tr!("status-sign-in-like"));
                } else if let Some(action) = app.heard_like_action(!liked) {
                    app.actions.push(action);
                }
            }
            let shuffled = app.queue.shuffled();
            if round_button(ui, at(1), icon::SHUFFLE, crate::tr!("ui-shuffle"), "shuffle", am, if shuffled { accent } else { Color32::WHITE }) && controls {
                app.toggle_shuffle();
            }
            if round_button(ui, at(2), icon::SKIP_BACK, crate::tr!("ui-previous"), "prev", am, Color32::WHITE) && enabled {
                app.prev();
            }
            let playing = app.playing();
            let play = Rect::from_center_size(at(3), vec2(42.0, 38.0));
            let resp = named(ui.interact(play, ui.scope_id().with("notch-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") })
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let hov = theme::anim_bool(&ctx, resp.id.with("h"), resp.hovered(), 0.15);
            ui.painter().circle_filled(at(3), 17.0 + hov, Color32::WHITE.gamma_multiply(am));
            super::play_glyph(app, ui, at(3), 1.2, Color32::BLACK.gamma_multiply(am), now);
            if resp.clicked() && enabled {
                app.toggle();
            }
            if round_button(ui, at(4), icon::SKIP_FORWARD, crate::tr!("ui-next"), "next", am, Color32::WHITE) && enabled {
                app.next();
            }
            let (repeat_icon, repeating) = match app.queue.repeat {
                super::super::Repeat::Off => (icon::REPEAT, false),
                super::super::Repeat::All => (icon::REPEAT, true),
                super::super::Repeat::One => (icon::REPEAT_1, true),
            };
            if round_button(ui, at(5), repeat_icon, crate::tr!("ui-repeat"), "repeat", am, if repeating { accent } else { Color32::WHITE }) && controls {
                app.queue.repeat = app.queue.repeat.next();
            }
            if round_button(ui, at(6), icon::LIST_MUSIC, crate::tr!("ui-up-next"), "lists", am, Color32::WHITE) && controls {
                set_list(&ctx, true);
            }
        }

        let al = a * l;
        if al > 0.01 {
            up_next(app, ui, Rect::from_min_max(pos2(card.left() + pad, ct + 76.0), pos2(card.right() - pad, shape.bottom() - 10.0)), al, live && l > 0.9);
        }
    }
    ui.set_clip_rect(ctx.content_rect());
    toast(app, ui, shape, now);

    if app.playing() {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

/// The card's colour, laid over the black from under the notch down, stronger toward the
/// bottom. The notch's own band stays black, so it still joins the real one.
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
/// the wheel; a click plays that song and goes back to the player. `a`: how visible;
/// `live`: whether it takes clicks yet.
fn up_next(app: &mut App, ui: &mut Ui, area: Rect, a: f32, live: bool) {
    let ctx = ui.ctx().clone();
    let heading = Rect::from_min_size(area.min, vec2(area.width(), 22.0));
    text_at(ui, heading.min + vec2(2.0, 3.0), crate::tr!("ui-up-next"), theme::semibold(12.0), Color32::from_rgb(0xA0, 0xA0, 0xA0).gamma_multiply(a), heading.width() - 32.0);
    if round_button(ui, pos2(heading.right() - 12.0, heading.center().y), icon::CHEVRON_DOWN, crate::tr!("ui-close"), "list-back", a, Color32::WHITE) && live {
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
    let max = (entries.len() as f32 * ROW_H - list.height()).max(0.0);
    let scroll_id = egui::Id::unique("notch-list-scroll");
    // Starts at the song playing each time the list is opened.
    let fresh = !ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-list-seen"))).unwrap_or(false);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-list-seen"), true));
    // The rows come in one after another from when the list was opened.
    let opened_id = egui::Id::unique("notch-list-opened");
    let time = ctx.input(|i| i.time);
    if fresh {
        ctx.data_mut(|d| d.insert_temp(opened_id, time));
    }
    let since = (time - ctx.data(|d| d.get_temp::<f64>(opened_id)).unwrap_or(time)) as f32;
    let mut offset = if fresh { current.map_or(0.0, |i| i as f32 * ROW_H) } else { ctx.data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0) };
    if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| list.contains(p)) {
        offset -= ctx.input(|i| i.smooth_scroll_delta.y);
    }
    // Pulled past either end, it gives and springs back, as the big lists do; the bar
    // stays at the end it is held against.
    let pull = bounce(&ctx, offset, max, fresh);
    offset = offset.clamp(0.0, max);
    let settled = offset;
    ctx.data_mut(|d| d.insert_temp(scroll_id, offset));
    offset += pull;

    let mut picked = None;
    let saved = ui.clip_rect();
    ui.set_clip_rect(list.intersect(saved));
    for (i, entry) in entries.iter().enumerate() {
        let row = Rect::from_min_size(pos2(list.left(), list.top() + i as f32 * ROW_H - offset), vec2(list.width(), ROW_H - 4.0));
        let visible = row.intersect(list);
        if visible.height() < 1.0 {
            continue;
        }
        // Each row rises a little and fades in, a beat after the one above it.
        let rank = (i as f32 - offset / ROW_H).max(0.0);
        let p = theme::ease_out((since - 0.06 - rank * 0.05) / theme::secs(0.28) as f32);
        if p < 1.0 {
            ctx.request_repaint();
        }
        let a = a * p;
        let row = row.translate(vec2(0.0, 10.0 * (1.0 - p)));
        let track = &entry.track;
        let resp = ui.interact(visible, ui.scope_id().with(("notch-list-row", i)), Sense::click());
        let resp = named(resp, &track.title).on_hover_cursor(egui::CursorIcon::PointingHand);
        let now_playing = current == Some(i);
        let hov = theme::anim_bool(&ctx, resp.id.with("h"), resp.hovered() && live, 0.12);
        let fill = if now_playing { 30.0 } else { 26.0 * hov };
        ui.painter().rect_filled(row, 8.0, Color32::from_white_alpha((fill * a) as u8));
        let cover = Rect::from_min_size(pos2(row.left() + 4.0, row.center().y - 14.0), Vec2::splat(28.0));
        paint_cover(ui, cover, &track.thumbs, 5.0, 1.0);
        // The cover can't fade itself: black goes over it, as the card is black.
        ui.painter().rect_filled(cover, 5.0, Color32::BLACK.gamma_multiply(1.0 - p));
        let right = row.right() - 8.0;
        let time = track.duration.map(crate::ui::fmt_time).unwrap_or_default();
        let time_w = text_at(ui, pos2(right - 34.0, row.center().y - 7.0), &time, theme::regular(10.5), Color32::from_white_alpha(120).gamma_multiply(a), 34.0).width();
        let text_x = cover.right() + 10.0;
        let text_w = (right - time_w - 10.0 - text_x).max(20.0);
        let name_color = if now_playing { accent } else { Color32::WHITE };
        text_at(ui, pos2(text_x, row.top() + 3.0), &track.title, theme::semibold(12.0), name_color.gamma_multiply(a), text_w);
        let artists = track.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
        text_at(ui, pos2(text_x, row.top() + 18.0), &artists, theme::regular(10.5), Color32::from_rgb(0xA0, 0xA0, 0xA0).gamma_multiply(a), text_w);
        if live && resp.clicked() {
            picked = Some(i);
        }
    }
    scrollbar(ui, list, entries.len() as f32 * ROW_H, settled);
    ui.set_clip_rect(saved);
    if let Some(i) = picked {
        app.actions.push(Action::QueueJump(i));
        set_list(&ctx, false);
        dismiss(&ctx);
    }
}

/// How far the list gives past its end this frame: `offset` asks for more than `0..=max`
/// has. The spring's place and speed are kept between frames; with no pull (or no rubber
/// band) it is 0.
fn bounce(ctx: &egui::Context, offset: f32, max: f32, reset: bool) -> f32 {
    let id = egui::Id::unique("notch-list-pull");
    let speed_id = egui::Id::unique("notch-list-pull-speed");
    let (mut pull, mut speed) = if reset {
        (0.0, 0.0)
    } else {
        (ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0), ctx.data(|d| d.get_temp::<f32>(speed_id)).unwrap_or(0.0))
    };
    let excess = if offset < 0.0 { offset } else if offset > max { offset - max } else { 0.0 };
    // Only where the big lists bounce too: macOS, with its setting on.
    if ctx.global_style().spacing.scroll.kinetic.rubber_band {
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        (pull, speed) = stretch(pull, speed, excess, dt);
    } else {
        (pull, speed) = (0.0, 0.0);
    }
    if pull != 0.0 || speed != 0.0 {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| {
        d.insert_temp(id, pull);
        d.insert_temp(speed_id, speed);
    });
    pull
}

/// One frame of the rubber band: `excess` is how far past the end the wheel asked to go,
/// `pull` how far the list has given so far and `speed` how fast it is going. Further out
/// it stretches less and less; let go (`excess` 0), it springs back.
fn stretch(pull: f32, speed: f32, excess: f32, dt: f32) -> (f32, f32) {
    if excess != 0.0 {
        let k = 0.5 * (1.0 - (pull.abs() / PULL_MAX).min(1.0));
        ((pull + excess * k).clamp(-PULL_MAX, PULL_MAX), (excess * 0.6).clamp(-600.0, 600.0))
    } else if pull != 0.0 || speed != 0.0 {
        let speed = speed + (-pull * 220.0 - speed * 24.0) * dt;
        let pull = (pull + speed * dt).clamp(-PULL_MAX * 1.5, PULL_MAX * 1.5);
        if pull.abs() < 0.3 && speed.abs() < 6.0 { (0.0, 0.0) } else { (pull, speed) }
    } else {
        (0.0, 0.0)
    }
}

/// The list's own bar, at its right: as thin as the big lists', fading in while pointed
/// at, and gone with Hide scrollbars.
fn scrollbar(ui: &Ui, list: Rect, total: f32, offset: f32) {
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
    let width = egui::lerp(bar.floating_width..=bar.bar_width, t);
    let x = list.right() - bar.bar_outer_margin - width;
    let height = (list.height() * (list.height() / total)).clamp(bar.handle_min_length.max(18.0), list.height());
    let y = list.top() + (list.height() - height) * (offset / max).clamp(0.0, 1.0);
    let handle = Rect::from_min_size(pos2(x + bar.bar_inner_margin, y), vec2((width - 2.0 * bar.bar_inner_margin).max(2.0), height));
    let color = if bar.foreground_color { style.visuals.widgets.noninteractive.fg_stroke.color } else { style.visuals.widgets.inactive.bg_fill };
    ui.painter().rect_filled(handle, handle.width() / 2.0, color.gamma_multiply(opacity));
}

/// A short text such as `1:23` that changes by cross-fading, the way the Flutter player's
/// `AnimatedDigitsText` does: only the characters that changed fade, the old one out while
/// the new one comes in at the same place, slowly. Every digit has a slot as wide as the
/// widest digit, so the colon and the rest don't shift as the numbers change. `anchor` is
/// its left edge, or its right edge when `right`.
fn crossfade(ui: &Ui, id: &str, anchor: Pos2, right: bool, text: &str, font: egui::FontId, color: Color32) {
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
    let mut x = if right { anchor.x - total } else { anchor.x };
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

/// One round control on the open card.
fn round_button(ui: &mut Ui, center: egui::Pos2, glyph: char, name: &str, id: &str, opacity: f32, color: Color32) -> bool {
    let rect = Rect::from_center_size(center, vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.scope_id().with(("notch-btn", id)), Sense::click());
    let resp = named(resp, name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().circle_filled(center, 12.0, Color32::from_white_alpha((24.0 * h * opacity) as u8));
    icon_at(ui, center, glyph, 16.0, color.gamma_multiply(opacity * (0.82 + 0.18 * h)));
    resp.clicked()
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
    const W: f32 = 3.0;
    const GAP: f32 = 3.0;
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
    let total = N as f32 * W + (N as f32 - 1.0) * GAP;
    let x = wing.center().x - total / 2.0;
    for i in 0..N {
        let d = i.abs_diff(MID);
        let t = i as f32 / (N - 1) as f32;
        let h = 3.0 + (max_h - 3.0) * level[d];
        let bar = Rect::from_center_size(pos2(x + i as f32 * (W + GAP) + W / 2.0, wing.center().y), vec2(W, h));
        let color = theme::lerp_color(theme::lerp_color(colors[0], Color32::WHITE, 0.12), colors[1], t);
        ui.painter().rect_filled(bar, 1.5, color.gamma_multiply(opacity));
    }
}

/// The song's position, a thin gradient line below the title.
fn seek(app: &mut App, ui: &mut Ui, bar: Rect, track: Option<&crate::model::Track>, colors: [Color32; 2], opacity: f32) {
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
    let resp = ui.interact(bar.expand2(vec2(0.0, 5.0)), ui.scope_id().with("notch-seek"), Sense::click_and_drag());
    let resp = if total > 0.0 { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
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
    fn a_pulled_list_springs_back_to_its_end() {
        // Let go past the top: it gives, then comes back to 0 without ringing.
        let (mut pull, mut speed) = stretch(0.0, 0.0, -40.0, 1.0 / 60.0);
        assert!(pull < 0.0 && pull > -40.0);
        let mut last = pull;
        for _ in 0..240 {
            (pull, speed) = stretch(pull, speed, 0.0, 1.0 / 60.0);
            assert!(pull.abs() <= last.abs());
            last = pull;
        }
        assert_eq!((pull, speed), (0.0, 0.0));
        // Never past the pull's own limit, and still at rest stays at rest.
        let (pull, _) = stretch(0.0, 0.0, -10_000.0, 1.0 / 60.0);
        assert_eq!(pull, -PULL_MAX);
        assert_eq!(stretch(0.0, 0.0, 0.0, 1.0 / 60.0), (0.0, 0.0));
    }

    #[test]
    fn card_rect_scales_list_height_with_hover_geometry() {
        // Simulates zoom = 2.0 on a 2x display (scale/ppp = 0.5).
        let scale_over_ppp = 0.5;
        let g = Geometry {
            screen: Rect::from_min_size(Pos2::ZERO, vec2(1512.0, 982.0) * scale_over_ppp),
            idle: Rect::from_min_size(pos2(100.0, 0.0), vec2(200.0, 34.0) * scale_over_ppp),
            hover: Rect::from_min_size(pos2(200.0, 0.0), vec2(HOVER_W, HOVER_H) * scale_over_ppp),
            notch_h: 34.0 * scale_over_ppp,
            has_notch: true,
        };
        assert_eq!(card_rect(&g, 0.0), g.hover);
        let open = card_rect(&g, 1.0);
        assert_eq!(open.min, g.hover.min);
        assert_eq!(open.width(), HOVER_W * scale_over_ppp);
        assert!((open.height() - LIST_H * scale_over_ppp).abs() < 0.01);
    }
}

