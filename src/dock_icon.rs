//! macOS: the Dock icon. winit's `set_window_icon` does nothing there, so a new app icon
//! chosen in Settings is set on the application itself, as eframe does once at startup.
//! That only lasts while the app runs: once it quits, the Dock shows the icon of the
//! `.app` bundle, so the choice also goes on the bundle as a custom icon.

use std::path::Path;

use objc2::rc::Retained;
use objc2::{AnyThread as _, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage, NSWorkspace, NSWorkspaceIconCreationOptions};
use objc2_foundation::{NSSize, NSString};

/// Make `icon` (RGBA pixels) the application's icon, in the Dock and the app switcher.
pub fn set(icon: &egui::IconData) {
    let Some(mtm) = MainThreadMarker::new() else {
        log::warn!("Dock icon: not on the main thread");
        return;
    };
    if let Some(image) = image(icon) {
        // NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image));
        // SAFETY: `mtm` proves we are on the main thread and `image` is a valid NSImage.
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    }
}

/// Give the `.app` bundle at `bundle` `icon` as its custom icon, which the Dock and Finder
/// show while the app isn't running; `None` takes the custom icon away again. False if
/// macOS refused, as for a bundle the user can't write to.
pub fn set_bundle(icon: Option<&egui::IconData>, bundle: &Path) -> bool {
    let image = match icon {
        Some(icon) => match image(icon) {
            Some(image) => Some(image),
            None => return false,
        },
        None => None,
    };
    let path = NSString::from_str(&bundle.to_string_lossy());
    NSWorkspace::sharedWorkspace().setIcon_forFile_options(image.as_deref(), &path, NSWorkspaceIconCreationOptions(0))
}

/// Raw pixels, not a PNG: creating an `NSImage` from PNG data can load a mismatched libpng.
fn image(icon: &egui::IconData) -> Option<Retained<NSImage>> {
    let (w, h) = (icon.width as usize, icon.height as usize);
    if w == 0 || h == 0 || icon.rgba.len() != w * h * 4 {
        log::warn!("Dock icon: unexpected pixel data");
        return None;
    }
    // SAFETY: null planes make the representation allocate its own pixels, which are then
    // filled with exactly `w * h * 4` bytes (8 bits x 4 samples, not planar, rows packed).
    unsafe {
        let Some(rep) = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            w as isize,
            h as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            (w * 4) as isize,
            32,
        ) else {
            log::warn!("Dock icon: could not make the bitmap");
            return None;
        };
        let dst = rep.bitmapData();
        if dst.is_null() {
            log::warn!("Dock icon: the bitmap has no pixels");
            return None;
        }
        std::ptr::copy_nonoverlapping(icon.rgba.as_ptr(), dst, icon.rgba.len());
        let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(w as f64, h as f64));
        image.addRepresentation(&rep);
        Some(image)
    }
}
