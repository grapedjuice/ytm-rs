//! What the signed-in account's library holds, for album menus to offer Save to library or
//! Remove from library. Kept here, as the downloads index is for Download or Show in
//! folder: those menus are drawn from every list and shelf. A song's own row says whether
//! it's saved (`ytm::in_library`).

use std::collections::HashSet;
use std::sync::RwLock;

/// Library › Albums; `None` signed out: nothing is saved, nor offered to be.
static ALBUMS: RwLock<Option<HashSet<String>>> = RwLock::new(None);
/// A song removed from the library whose Undo toast is still showing.
static PENDING_SONG: RwLock<Option<String>> = RwLock::new(None);

/// Signed in (with nothing known saved yet) or out, or another channel.
pub fn reset(signed_in: bool) {
    *ALBUMS.write().unwrap_or_else(|e| e.into_inner()) = signed_in.then(HashSet::new);
    *PENDING_SONG.write().unwrap_or_else(|e| e.into_inner()) = None;
    crate::ytm::forget_library_toggles();
    crate::ytm::forget_speed_dial();
}

/// Whether the album is in the library; `None` signed out.
pub fn album(id: &str) -> Option<bool> {
    ALBUMS.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|a| a.contains(id))
}

pub fn set_album(id: &str, saved: bool) {
    if let Some(a) = ALBUMS.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        if saved {
            a.insert(id.to_owned());
        } else {
            a.remove(id);
        }
    }
}

/// Whether the song is in the library, hiding one waiting on its Remove-from-library Undo.
pub fn song(video_id: &str) -> Option<bool> {
    if PENDING_SONG.read().unwrap_or_else(|e| e.into_inner()).as_deref() == Some(video_id) {
        return Some(false);
    }
    crate::ytm::in_library(video_id)
}

pub fn set_pending_song(video_id: Option<String>) {
    *PENDING_SONG.write().unwrap_or_else(|e| e.into_inner()) = video_id;
}

pub fn albums_in<'a>(ids: impl Iterator<Item = &'a str>) {
    if let Some(a) = ALBUMS.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        *a = ids.map(str::to_owned).collect();
    }
}
