//! The last complete copies of playlists kept downloaded, grouped by sign-in and channel.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crossbeam_channel::{Receiver, TryRecvError};
use serde::{Deserialize, Serialize};

use crate::downloads::lists::List;
use crate::model::{Thumb, Track};

use super::{Action, App, Page};

const FILE: &str = "offline-playlists.json";

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Snapshots {
    login: String,
    channels: BTreeMap<String, BTreeMap<String, Playlist>>,
    #[serde(skip)]
    pub(super) changes: u64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Playlist {
    title: String,
    /// Who made it, and its cover: shown offline too (the cover from the thumbnail cache).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    author: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    thumbs: Vec<Thumb>,
    tracks: Vec<Track>,
}

pub(super) struct PendingPlay {
    /// Where it was asked for: leaving drops it.
    page: Page,
    generation: u64,
    allow_song: bool,
    clean: bool,
    guest: bool,
    ready: Receiver<crate::downloads::CheckedPlaylist>,
}

impl Snapshots {
    pub(super) fn load(dir: &Path, scope: Option<&(String, String)>) -> Self {
        let Some((login, _)) = scope else { return Self::default() };
        std::fs::read(dir.join(FILE)).ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .filter(|snapshots| &snapshots.login == login)
            .unwrap_or_else(|| Self { login: login.clone(), ..Self::default() })
    }

    /// As with the Home cache, serialize and replace the whole file off the UI thread.
    /// A write started later always wins, including a sign-out clearing the file.
    fn store(&mut self, dir: &Path) {
        self.changes += 1;
        static STARTED: AtomicU64 = AtomicU64::new(0);
        static WRITTEN: Mutex<u64> = Mutex::new(0);
        let path = dir.join(FILE);
        let copy = self.clone();
        let serial = STARTED.fetch_add(1, Ordering::Relaxed) + 1;
        std::thread::spawn(move || {
            let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
            if *written > serial {
                return;
            }
            *written = serial;
            if copy.channels.is_empty() {
                if let Err(e) = std::fs::remove_file(&path)
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    log::warn!("couldn't remove offline playlist snapshots: {e}");
                }
                return;
            }
            let tmp = path.with_extension("json.tmp");
            let result = serde_json::to_vec(&copy).map_err(std::io::Error::other)
                .and_then(|bytes| std::fs::write(&tmp, bytes))
                .and_then(|()| std::fs::rename(&tmp, &path));
            if let Err(e) = result {
                log::warn!("couldn't save offline playlist snapshots: {e}");
            }
        });
    }

    fn for_scope(&self, scope: &(String, String)) -> Option<&BTreeMap<String, Playlist>> {
        (self.login == scope.0).then(|| self.channels.get(&scope.1)).flatten()
    }

    /// The songs of every kept playlist but `id`, on any channel.
    pub(super) fn songs_of_others(&self, id: &str) -> impl Iterator<Item = &str> {
        self.channels.values().flatten().filter(move |(p, _)| *p != id).flat_map(|(_, p)| p.tracks.iter().map(|t| t.id.as_str()))
    }

    /// As downloaded lists, for Library › Downloads.
    pub(super) fn kept(&self, scope: Option<&(String, String)>) -> Vec<List> {
        let Some(scope) = scope else { return Vec::new() };
        self.for_scope(scope).into_iter().flatten().map(|(id, p)| List {
            id: id.clone(),
            album: false,
            title: p.title.clone(),
            byline: p.author.clone(),
            thumbs: p.thumbs.clone(),
            tracks: p.tracks.clone(),
            owner: Some(scope.clone()),
            added: 0,
        }).collect()
    }
}

impl App {
    pub(super) fn switch_offline_playlists(&mut self) {
        self.offline_play_pending = None;
        let scope = self.backend.playlist_cache_scope();
        let login = scope.as_ref().map_or("", |(login, _)| login.as_str());
        if self.offline_playlists.login != login {
            self.offline_playlists = Snapshots { login: login.to_owned(), changes: self.offline_playlists.changes, ..Snapshots::default() };
            self.offline_playlists.store(self.backend.data_dir());
        }
        self.offline_playlist_scope = scope;
    }

    /// Saves list `id` as it's loaded. Its owner is the people its header names, or else
    /// its header's line.
    pub(super) fn remember_offline_playlist(&mut self, id: &str) {
        let Some(scope) = self.offline_playlist_scope.as_ref().filter(|scope| Some(*scope) == self.backend.playlist_cache_scope().as_ref()) else { return };
        let Some(c) = self.lists.get(id).map(|o| &o.c) else { return };
        let names: Vec<&str> = c.artists.iter().map(|a| a.name.as_str()).collect();
        let author = if names.is_empty() { c.subtitle.clone() } else { names.join(", ") };
        let playlist = Playlist { title: c.title.clone(), author, thumbs: c.thumbs.clone(), tracks: c.tracks.clone() };
        let playlists = self.offline_playlists.channels.entry(scope.1.clone()).or_default();
        if playlists.get(id) == Some(&playlist) {
            return;
        }
        playlists.insert(id.to_owned(), playlist);
        self.offline_playlists.store(self.backend.data_dir());
    }

    pub(super) fn forget_offline_playlist(&mut self, id: &str) {
        if let Some(scope) = &self.offline_playlist_scope
            && let Some(playlists) = self.offline_playlists.channels.get_mut(&scope.1)
            && playlists.remove(id).is_some()
        {
            if playlists.is_empty() {
                self.offline_playlists.channels.remove(&scope.1);
            }
            self.offline_playlists.store(self.backend.data_dir());
        }
    }

    pub(super) fn poll_offline_play(&mut self) {
        let Some(pending) = &self.offline_play_pending else { return };
        if self.page != pending.page
            || self.offline_playlist_scope != self.backend.playlist_cache_scope()
            || pending.generation != self.generation
            || pending.allow_song != self.allows_song_versions()
            || pending.clean != self.hide_explicit
            || pending.guest != self.jam.guest()
        {
            self.offline_play_pending = None;
            return;
        }
        let checked = match pending.ready.try_recv() {
            Ok(checked) => checked,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Default::default(),
        };
        self.offline_play_pending = None;
        if !checked.missing.is_empty() && let Some(downloads) = &mut self.downloads {
            downloads.retain(|t| !checked.missing.contains(&t.id) || crate::downloads::can_play(t, false, false));
        }
        if let Some((queue, start)) = checked.queue {
            self.apply(Action::PlayOffline(queue, start));
        } else {
            self.toast(crate::tr!("nav-offline-track-missing"));
        }
    }

    /// Play the rows whose files are still here, in order, from `picked` (else the first).
    pub(super) fn play_offline(&mut self, tracks: Vec<Track>, picked: Option<usize>) {
        let (allow_song, clean) = (self.allows_song_versions(), self.hide_explicit);
        self.drop_pending_play();
        let ready = self.backend.check_offline_playlist(tracks, picked, allow_song, clean);
        self.offline_play_pending = Some(PendingPlay { page: self.page.clone(), generation: self.generation, allow_song, clean, guest: self.jam.guest(), ready });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_snapshots_are_scoped_to_the_sign_in_and_channel() {
        let snapshots = Snapshots {
            login: "login-1".into(),
            channels: BTreeMap::from([("channel-1".into(), BTreeMap::from([
                ("playlist-1".into(), Playlist { title: "Private".into(), author: String::new(), thumbs: Vec::new(), tracks: Vec::new() }),
            ]))]),
            ..Snapshots::default()
        };
        let bytes = serde_json::to_vec(&snapshots).unwrap();
        let snapshots: Snapshots = serde_json::from_slice(&bytes).unwrap();
        let scope = |login: &str, channel: &str| (login.to_owned(), channel.to_owned());
        assert!(snapshots.for_scope(&scope("login-1", "channel-1")).unwrap().contains_key("playlist-1"));
        assert!(snapshots.for_scope(&scope("login-2", "channel-1")).is_none());
        assert!(snapshots.for_scope(&scope("login-1", "channel-2")).is_none());
    }

    /// Snapshots saved before rows had an owner and a cover still load.
    #[test]
    fn older_snapshots_load_without_an_owner_or_a_cover() {
        let json = r#"{"login":"login-1","channels":{"channel-1":{"playlist-1":{"title":"Private","tracks":[]}}}}"#;
        let snapshots: Snapshots = serde_json::from_str(json).unwrap();
        let playlist = &snapshots.channels["channel-1"]["playlist-1"];
        assert_eq!(playlist.title, "Private");
        assert!(playlist.author.is_empty() && playlist.thumbs.is_empty());
    }
}
