//! The AppKit window covers the screen while the player is up. The real notch is a
//! hole in the panel, so the UI fills its wings and the band below it.

use std::cell::{Cell, RefCell};

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSColor, NSEvent, NSMainMenuWindowLevel, NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSWindowTitleVisibility,
};

use super::{Geometry, PILL_H, PILL_W, WING_R, hover_rect};
use crate::ui::mini::Place;

pub(super) fn primary_down() -> bool {
    NSEvent::pressedMouseButtons() & 1 != 0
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

/// The pointer, in the same egui points as [`geometry`]. Asked of the system rather than
/// egui: the window lets clicks through while the pointer is off the player, and gets
/// no events then.
pub(super) fn mouse(ppp: f32) -> Option<Pos2> {
    let mtm = MainThreadMarker::new()?;
    let (screen, primary_h) = notch_screen(mtm)?;
    let scale = screen.backingScaleFactor() as f32;
    let p = NSEvent::mouseLocation();
    Some(pos2(p.x as f32 * scale / ppp, (primary_h - p.y as f32) * scale / ppp))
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
pub fn set_place_frame(ppp: f32, target: Place, inner_size: Vec2) {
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
pub(super) fn focus_dialog(ctx: &egui::Context, editing: bool) {
    if let Some(window) = crate::ui::titlebar::ns_window()
        && dialog_keyboard(&window, editing)
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}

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
