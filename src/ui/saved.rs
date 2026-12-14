//! What the signed-in account's library holds, for album menus to offer Save to library or
//! Remove from library. Kept here, as the downloads index is for Download or Show in
//! folder: those menus are drawn from every list and shelf. A song's own row says whether
//! it's saved (`ytm::in_library`).

use std::collections::{BTreeSet, HashSet};
use std::sync::RwLock;

/// Library › Albums; `None` signed out: nothing is saved, nor offered to be.
static ALBUMS: RwLock<Option<HashSet<String>>> = RwLock::new(None);
/// Songs removed from the library here that YouTube Music hasn't answered for yet: their
/// Undo toast still shows, or the removal is on its way. They show as not saved.
static REMOVING_SONGS: RwLock<BTreeSet<String>> = RwLock::new(BTreeSet::new());

/// Signed in (with nothing known saved yet) or out, or another channel.
pub fn reset(signed_in: bool) {
    *ALBUMS.write().unwrap_or_else(|e| e.into_inner()) = signed_in.then(HashSet::new);
    REMOVING_SONGS.write().unwrap_or_else(|e| e.into_inner()).clear();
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

/// Whether the song is in the library: one being removed here isn't, though its row's
/// toggle says so until YouTube Music answers.
pub fn song(video_id: &str) -> Option<bool> {
    if removing_song(video_id) {
        return Some(false);
    }
    crate::ytm::in_library(video_id)
}

/// The song is being removed from the library here, and YouTube Music hasn't answered yet.
pub fn removing_song(video_id: &str) -> bool {
    REMOVING_SONGS.read().unwrap_or_else(|e| e.into_inner()).contains(video_id)
}

/// The song's removal from the library starts (`true`), or is undone or answered (`false`).
pub fn set_removing_song(video_id: &str, removing: bool) {
    let mut songs = REMOVING_SONGS.write().unwrap_or_else(|e| e.into_inner());
    if removing {
        songs.insert(video_id.to_owned());
    } else {
        songs.remove(video_id);
    }
}

pub fn albums_in<'a>(ids: impl Iterator<Item = &'a str>) {
    if let Some(a) = ALBUMS.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        *a = ids.map(str::to_owned).collect();
    }
}
