//! What the signed-in account's library holds, for song and album menus to offer Save to
//! library or Remove from library. Kept here, as the downloads index is for Download or
//! Show in folder: those menus are drawn from every list and shelf.

use std::collections::HashSet;
use std::sync::RwLock;

#[derive(Default)]
struct Saved {
    /// Library › Songs, as far as it has loaded (it loads when visited).
    songs: HashSet<String>,
    /// Library › Albums.
    albums: HashSet<String>,
}

/// `None` signed out: nothing is saved, nor offered to be.
static SAVED: RwLock<Option<Saved>> = RwLock::new(None);

fn read<T>(f: impl FnOnce(&Saved) -> T) -> Option<T> {
    SAVED.read().unwrap_or_else(|e| e.into_inner()).as_ref().map(f)
}

fn write(f: impl FnOnce(&mut Saved)) {
    if let Some(s) = SAVED.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        f(s);
    }
}

/// Signed in (with nothing known saved yet) or out.
pub fn reset(signed_in: bool) {
    *SAVED.write().unwrap_or_else(|e| e.into_inner()) = signed_in.then(Saved::default);
}

/// Whether the song is in the library; `None` signed out.
pub fn song(id: &str) -> Option<bool> {
    read(|s| s.songs.contains(id))
}

/// Whether the album is in the library; `None` signed out.
pub fn album(id: &str) -> Option<bool> {
    read(|s| s.albums.contains(id))
}

/// Songs of Library › Songs as they load: `first` starts it over.
pub fn songs_in<'a>(ids: impl Iterator<Item = &'a str>, first: bool) {
    write(|s| {
        if first {
            s.songs.clear();
        }
        s.songs.extend(ids.map(str::to_owned));
    });
}

pub fn set_song(id: &str, saved: bool) {
    write(|s| {
        if saved {
            s.songs.insert(id.to_owned());
        } else {
            s.songs.remove(id);
        }
    });
}

pub fn albums_in<'a>(ids: impl Iterator<Item = &'a str>) {
    write(|s| s.albums = ids.map(str::to_owned).collect());
}
