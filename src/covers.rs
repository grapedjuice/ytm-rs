//! Whether covers are drawn and fetched at all (Settings › Appearance › Hide cover art).
//!
//! A cover is drawn through `model::pick_thumb`, and nothing else asks for a thumbnail: egui
//! only fetches a texture when something asks for it. So one flag there covers every page,
//! and the neutral tile each cover already sits on is what stays behind.

use std::sync::atomic::{AtomicBool, Ordering};

static HIDDEN: AtomicBool = AtomicBool::new(false);

/// Whether every cover is left as the neutral tile, and nothing is fetched for one.
pub fn hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

/// Set from the setting, at start and when it's switched.
pub fn set_hidden(hidden: bool) {
    HIDDEN.store(hidden, Ordering::Relaxed);
}
