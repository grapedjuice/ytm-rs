//! The last complete copies of playlists kept downloaded, grouped by sign-in and channel.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crossbeam_channel::{Receiver, TryRecvError};
use egui::Ui;
use serde::{Deserialize, Serialize};

use crate::model::Track;
use crate::theme::icon;

use super::pages::Rows;
use super::widgets::{self, chip, pill};
use super::{Action, App, LibTab, Page};

const FILE: &str = "offline-playlists.json";

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Snapshots {
    login: String,
    channels: BTreeMap<String, BTreeMap<String, Playlist>>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Playlist {
    title: String,
    tracks: Vec<Track>,
}

pub(super) struct PendingPlay {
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
    fn store(&self, dir: &Path) {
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
}

impl App {
    pub(super) fn switch_offline_playlists(&mut self) {
        self.offline_playlist = None;
        self.offline_play_pending = None;
        let scope = self.backend.playlist_cache_scope();
        let login = scope.as_ref().map_or("", |(login, _)| login.as_str());
        if self.offline_playlists.login != login {
            self.offline_playlists = Snapshots { login: login.to_owned(), ..Snapshots::default() };
            self.offline_playlists.store(self.backend.data_dir());
        }
        self.offline_playlist_scope = scope;
    }

    pub(super) fn remember_offline_playlist(&mut self, id: &str, title: String, tracks: &[Track]) {
        let Some(scope) = self.offline_playlist_scope.as_ref().filter(|scope| Some(*scope) == self.backend.playlist_cache_scope().as_ref()) else { return };
        let playlists = self.offline_playlists.channels.entry(scope.1.clone()).or_default();
        if playlists.get(id).is_some_and(|saved| saved.title == title && saved.tracks == tracks) {
            return;
        }
        playlists.insert(id.to_owned(), Playlist { title, tracks: tracks.to_vec() });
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
            if self.offline_playlist.as_deref() == Some(id) {
                self.offline_playlist = None;
                self.offline_play_pending = None;
            }
            self.offline_playlists.store(self.backend.data_dir());
        }
    }

    pub(super) fn poll_offline_play(&mut self) {
        let Some(pending) = &self.offline_play_pending else { return };
        if self.page != Page::Library(LibTab::Downloads)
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
}

/// Returns true when a kept playlist is open in the Downloads tab.
pub(super) fn draw(app: &mut App, ui: &mut Ui, rows: &Rows) -> bool {
    let Some(scope) = app.backend.playlist_cache_scope() else { return false };
    let Some(playlists) = app.offline_playlists.for_scope(&scope) else { return false };
    let mut selected = app.offline_playlist.clone();
    ui.label(crate::tr!("nav-kept-playlists"));
    ui.horizontal_wrapped(|ui| {
        if chip(ui, crate::tr!("nav-all-downloads"), selected.is_none()).clicked() {
            selected = None;
        }
        for (id, playlist) in playlists {
            ui.push_id(id, |ui| {
                if chip(ui, &playlist.title, selected.as_ref() == Some(id)).clicked() {
                    selected = Some(id.clone());
                }
            });
        }
    });
    ui.add_space(12.0);
    if app.offline_playlist != selected {
        app.offline_playlist = selected;
        app.offline_play_pending = None;
        app.selection.clear();
    }
    let Some(playlist) = app.offline_playlist.as_ref()
        .and_then(|id| app.offline_playlists.for_scope(&scope)?.get(id)) else { return false };
    let tracks: Vec<&Track> = playlist.tracks.iter().filter(|t| rows.shows(t)).collect();
    let allow_song = app.allows_song_versions();
    let clean = app.hide_explicit;
    let is_available = |t: &Track| crate::downloads::can_play(t, allow_song, clean);
    let checking = app.offline_play_pending.is_some();
    let can_play = !checking && tracks.iter().any(|t| is_available(t));
    let play_label = if checking { crate::tr!("ui-loading") } else { crate::tr!("ui-play") };
    let play_all = ui.add_enabled_ui(can_play, |ui| pill(ui, play_label, Some(icon::PLAY), true).clicked()).inner;
    let mut picked = None;
    ui.add_space(12.0);
    if tracks.is_empty() {
        ui.label(crate::tr!("nav-empty"));
    }
    widgets::visible_rows(ui, tracks.len(), |ui, i| {
        let track = tracks[i];
        let available = is_available(track);
        let mut opts = rows.opts(&app.liked, track, Some(i + 1), false);
        if !available {
            opts.added = Some(crate::tr!("nav-offline-track-missing").to_owned());
        }
        if ui.add_enabled_ui(available, |ui| widgets::track_row(ui, track, &opts, &mut app.actions)).inner.clicked() {
            picked = Some(i);
        }
    });
    if play_all || picked.is_some() {
        let tracks = tracks.into_iter().cloned().collect();
        app.drop_pending_play();
        let ready = app.backend.check_offline_playlist(tracks, picked, allow_song, clean);
        app.offline_play_pending = Some(PendingPlay { generation: app.generation, allow_song, clean, guest: app.jam.guest(), ready });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_snapshots_are_scoped_to_the_sign_in_and_channel() {
        let snapshots = Snapshots {
            login: "login-1".into(),
            channels: BTreeMap::from([("channel-1".into(), BTreeMap::from([
                ("playlist-1".into(), Playlist { title: "Private".into(), tracks: Vec::new() }),
            ]))]),
        };
        let bytes = serde_json::to_vec(&snapshots).unwrap();
        let snapshots: Snapshots = serde_json::from_slice(&bytes).unwrap();
        let scope = |login: &str, channel: &str| (login.to_owned(), channel.to_owned());
        assert!(snapshots.for_scope(&scope("login-1", "channel-1")).unwrap().contains_key("playlist-1"));
        assert!(snapshots.for_scope(&scope("login-2", "channel-1")).is_none());
        assert!(snapshots.for_scope(&scope("login-1", "channel-2")).is_none());
    }
}
