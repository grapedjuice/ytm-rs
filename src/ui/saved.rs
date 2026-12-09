//! What the signed-in account's library holds, for album menus to offer Save to library or
//! Remove from library. Kept here, as the downloads index is for Download or Show in
//! folder: those menus are drawn from every list and shelf. A song's own row says whether
//! it's saved (`ytm::in_library`).

use std::collections::HashSet;
use std::sync::RwLock;

/// Library › Albums; `None` signed out: nothing is saved, nor offered to be.
static ALBUMS: RwLock<Option<HashSet<String>>> = RwLock::new(None);

/// Signed in (with nothing known saved yet) or out, or another channel.
pub fn reset(signed_in: bool) {
    *ALBUMS.write().unwrap_or_else(|e| e.into_inner()) = signed_in.then(HashSet::new);
    crate::ytm::forget_library_toggles();
    crate::ytm::forget_speed_dial();
}

/// Whether the album is in the library; `None` signed out.
pub fn album(id: &str) -> Option<bool> {
    ALBUMS.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|a| a.contains(id))
}

pub fn albums_in<'a>(ids: impl Iterator<Item = &'a str>) {
    if let Some(a) = ALBUMS.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        *a = ids.map(str::to_owned).collect();
    }
}
