//! Whether covers are drawn and fetched at all (Settings › Appearance › Hide cover art).
//!
//! Covers are drawn through `model::pick_thumb`, and egui only fetches a texture when
//! something asks for it. So one flag there covers every page, and the neutral tile each
//! cover already sits on is what stays behind. The few places that draw or fetch a picture
//! another way ask [`hidden`] themselves. What's only written down or passed on (a
//! download's own cover, the play history, Discord, the remote) goes by `model::pick`,
//! which keeps its cover: hiding them here mustn't lose them there.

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
