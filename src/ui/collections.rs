//! Albums, playlists and Liked Music for the pages and playback: loading them
//! (see `lists`), and what arrives.

use std::collections::HashSet;

use crate::backend::{Collection, Req};
use crate::model::{Card, ShelfKind, Target, Track};
use crate::ytm::Duplicates;

use super::lists::{Arrival, Done, LIBRARY_SONGS, LIKED_MUSIC, Opened, Start, Taken};
use super::pages::thousands;
use super::queue::{QueueFill, RemovedTrack};
use super::{App, Dialog};

impl App {
    /// What the queue was started from, while the song playing is one of it: what kind
    /// of thing it is, its name, and where it opens.
    pub(super) fn playing_from(&self) -> Option<(&'static str, String, Target)> {
        let source = self.queue_source.as_ref().filter(|_| !self.queue.plays_elsewhere())?;
        let current = self.current();
        // Played straight from its card: the name came with its songs.
        let played = || self.played_title.as_ref().filter(|(t, _)| t == source).map(|(_, n)| n.clone());
        let (label, name) = match source {
            Target::Playlist(id) if id == LIKED_MUSIC => (
                crate::tr!("player-playing-playlist"),
                crate::tr!("nav-liked-songs").to_owned(),
            ),
            Target::Playlist(id) if id == LIBRARY_SONGS => (crate::tr!("player-playing-playlist"), crate::tr!("nav-songs").to_owned()),
            Target::Playlist(id) => {
                // Kept while it plays; the sidebar's list has the name if it went anyway.
                let sidebar = || {
                    let list = self.library.as_ref().map(|l| l.playlists.as_slice()).or(self.sidebar_cache.as_deref()).unwrap_or_default();
                    list.iter().find(|c| matches!(&c.target, Target::Playlist(p) if p == id)).map(|c| c.title.clone())
                };
                let opened = self.opened(id);
                let label = if opened.is_some_and(|o| o.c.is_show()) {
                    crate::tr!("player-playing-podcast")
                } else {
                    crate::tr!("player-playing-playlist")
                };
                (label, opened.map(|o| o.c.title.clone()).or_else(played).or_else(sidebar)?)
            }
            Target::Album(id) => {
                let from_song = || current?.album.as_ref().filter(|a| a.id.as_deref() == Some(id.as_str())).map(|a| a.name.clone());
                (crate::tr!("player-playing-album"), self.opened(id).map(|o| o.c.title.clone()).or_else(played).or_else(from_song)?)
            }
            Target::Artist(id) => {
                let from_song = || current?.artists.iter().find(|a| a.id.as_deref() == Some(id.as_str())).map(|a| a.name.clone());
                (crate::tr!("player-playing-artist"), self.artist.as_ref().filter(|a| &a.id == id).map(|a| a.name.clone()).or_else(played).or_else(from_song)?)
            }
            Target::Song(_) => return None,
        };
        (!name.trim().is_empty()).then(|| (label, name, source.clone()))
    }

    /// Load an album or playlist, unless a load of it is under way. `changed`: if one is,
    /// it's loaded once more afterwards.
    pub(super) fn load_list(&mut self, id: &str, album: bool, changed: bool) {
        if let Some(s) = self.lists.load(id, album, changed) {
            self.start_load(s);
        }
    }

    /// Opening an album or playlist page: loaded unless a copy from the last few minutes is kept.
    pub(super) fn visit_list(&mut self, id: &str, album: bool) {
        if let Some(s) = self.lists.visit(id, album, std::time::Instant::now()) {
            self.start_load(s);
        }
    }

    /// Add songs to one of the account's playlists. They show in it at once, even while
    /// YouTube Music goes on listing it without them. With [`Duplicates::Ask`], YouTube
    /// Music adds none if it has some already, and the listener is asked (issue #339).
    pub(super) fn add_to_playlist(&mut self, playlist_id: String, tracks: &[Track], duplicates: Duplicates) {
        self.lists.added(&playlist_id, tracks);
        self.sync_card_count(&playlist_id);
        // Kept downloaded: they're downloaded at once, as liked songs are. Turned on and not
        // checked yet, they join its first check, which a check of these alone would end.
        if self.kept_asking.contains(&playlist_id) && !self.kept_pending.contains_key(&playlist_id) {
            self.kept_followup.entry(playlist_id.clone()).or_default().extend_from_slice(tracks);
        } else {
            self.download_kept(&playlist_id, tracks);
        }
        self.backend.request(Req::AddToPlaylist { playlist_id, tracks: tracks.to_vec(), duplicates });
    }

    /// A song unticked in the Add to playlist dialog: out of playlist `id` at once, and
    /// out of YouTube Music's once the Undo is gone, as rows taken out on its page are.
    /// The playlist not kept here whole, or the song not in what's kept, it goes by the song.
    pub(super) fn untick(&mut self, id: String, track: &Track) {
        let whole = self.lists.get(&id).is_some_and(|o| o.complete);
        let taken = match self.lists.collection_mut(&id).filter(|_| whole) {
            Some(c) => {
                let rows: Vec<usize> = (0..c.tracks.len()).filter(|&i| c.tracks[i].id == track.id).collect();
                let taken = super::lists::taken(c, &rows);
                c.remove_rows(&rows);
                taken
            }
            None => Vec::new(),
        };
        let taken = if taken.is_empty() { vec![Taken::song(track.clone())] } else { taken };
        if self.page_list() == Some(id.as_str()) {
            self.selection.clear();
        }
        self.lists.edits.remove(&id, &super::undo::items(&taken));
        self.sync_card_count(&id);
        self.toast_undo(crate::tr!("status-removed-playlist"), super::undo::Undo::Removal { id, rows: taken, queue: None });
    }

    /// The user's own playlist the queue was started from, when its songs can be removed
    /// from the player bar or queue.
    pub(super) fn playing_owned_playlist(&self) -> Option<&str> {
        owned_playlist_id(self.logged_in, self.jam.guest(), self.queue_source.as_ref(), |id| {
            !self.deleting_soon(id) && self.opened(id).is_some_and(|o| o.c.owned && !o.c.is_album)
        })
    }

    /// Queue position `index` when it belongs to the user's playing playlist and can be
    /// taken out from the player bar or queue.
    pub(super) fn removable_queue_entry(&self, index: Option<usize>) -> Option<usize> {
        let playlist = playing_playlist_collection(self.logged_in, self.jam.guest(), self.queue_source.as_ref(), |id| self.deleting_soon(id), &self.lists);
        index.filter(|&i| queue_entry_removable(&self.queue, playlist, i))
    }

    /// Take queue entry `i` out of both the playing playlist and the queue, with one Undo
    /// for both, if `expected_id` is still at `i` and still in the kept playlist.
    pub(super) fn remove_queue_from_playlist(&mut self, i: usize, expected_id: &str) {
        let Some(playlist_id) = self.playing_owned_playlist().map(str::to_owned) else { return };
        let playlist = self.opened(&playlist_id).map(|o| &o.c);
        if !matches_removable_entry(&self.queue, playlist, i, expected_id) {
            return;
        }
        let occurrence = source_occurrence(&self.queue, i, expected_id);
        self.settle();
        let Some(c) = self.lists.collection_mut(&playlist_id) else { return };
        let taken = take_one_row(c, expected_id, occurrence);
        if taken.is_empty() {
            return;
        }
        let prev_source = self.queue_source.clone();
        let Some((saved, outcome)) = self.queue.remove_at(i) else {
            self.lists.put_back(&playlist_id, taken);
            return;
        };
        if self.page_list() == Some(playlist_id.as_str()) {
            self.selection.clear();
        }
        self.lists.edits.remove(&playlist_id, &super::undo::items(&taken));
        self.sync_card_count(&playlist_id);
        if outcome == RemovedTrack::Emptied && self.queue.fill.is_none() {
            self.queue_source = None;
        }
        self.toast_undo(
            crate::tr!("status-removed-playlist"),
            super::undo::Undo::Removal {
                id: playlist_id,
                rows: taken,
                queue: Some(super::undo::QueueUndo { saved, was_current: outcome != RemovedTrack::Other, source: prev_source }),
            },
        );
        match outcome {
            RemovedTrack::Other => self.prefetch_next(),
            RemovedTrack::Advanced => {
                let ending = self.handoff;
                self.handoff = ending || self.crossfade_skips;
                self.play_current();
                self.handoff = ending;
            }
            RemovedTrack::Ended | RemovedTrack::Emptied => self.stop_removed_current(),
        }
    }

    /// YouTube Music added none of `tracks`, as some are in the playlist already: out of
    /// it here again, and the listener chooses.
    pub(super) fn already_in_playlist(&mut self, playlist_id: String, tracks: Vec<Track>) {
        let video_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        self.lists.add_failed(&playlist_id, &video_ids);
        self.sync_card_count(&playlist_id);
        // Which ones: one song is that song; of more, the ones a playlist kept whole here
        // lists (it may be out of date, so none found names none).
        let duplicates: Vec<String> = match (&tracks[..], self.lists.get(&playlist_id).filter(|o| o.complete)) {
            ([t], _) => vec![t.title.clone()],
            (_, Some(o)) => tracks.iter().filter(|t| o.c.tracks.iter().any(|s| s.id == t.id)).map(|t| t.title.clone()).collect(),
            (_, None) => Vec::new(),
        };
        let cards = self.library.as_ref().map(|l| l.playlists.as_slice()).or(self.sidebar_cache.as_deref()).unwrap_or_default();
        let playlist_title = cards
            .iter()
            .find(|c| matches!(&c.target, Target::Playlist(p) if *p == playlist_id))
            .map(|c| c.title.clone())
            .or_else(|| self.lists.get(&playlist_id).map(|o| o.c.title.clone()))
            .unwrap_or_default();
        // Another dialog opened meanwhile stays, and the mini player shows none: the answer
        // is a toast instead. The Add to playlist dialog gives way to the question for
        // several songs, which ones are there being the question; for one, it's ticked,
        // and that says it's there.
        match &self.dialog {
            None if !self.mini.busy() => self.dialog = Some(Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates }),
            Some(Dialog::PickPlaylist { tracks: picked, .. })
                if picked.len() > 1 && picked.len() == tracks.len() && picked.iter().all(|p| tracks.iter().any(|t| t.id == p.id)) =>
            {
                self.dialog = Some(Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates });
            }
            _ => self.toast(crate::tr!("status-not-added-duplicates", title = playlist_title.as_str(), count = tracks.len())),
        }
    }

    /// The listener's playlists songs can be added to, pinned ones first, that `query` matches.
    pub(super) fn playlists_to_add_to(&self, query: &str) -> Vec<Card> {
        let cards = self.library.as_ref().map_or(&[][..], |l| &l.playlists[..]);
        pinned_first(&self.pinned, cards, 0..cards.len())
            .into_iter()
            .map(|i| &cards[i])
            .filter(|c| matches!(&c.target, Target::Playlist(id) if id.starts_with("PL")))
            .filter(|c| query.trim().is_empty() || super::find::has_words(&c.title, query))
            .cloned()
            .collect()
    }

    /// The sidebar's and Library's playlist cards ("Suko • 4 tracks") count what YouTube
    /// Music last listed, which lags behind edits. Once a playlist is in whole here, or
    /// edited here, its cards count what it has, as its page does.
    pub(super) fn sync_card_count(&mut self, id: &str) {
        let Some(n) = self.lists.get(id).filter(|o| o.complete).and_then(|o| o.c.count) else { return };
        let cards = self.library.as_mut().map(|l| &mut l.playlists).into_iter().chain(self.sidebar_cache.as_mut());
        for c in cards.flatten().filter(|c| matches!(&c.target, Target::Playlist(p) if p == id)) {
            if let Some(s) = with_count(&c.subtitle, n) {
                c.subtitle = s;
            }
        }
    }

    pub(super) fn start_load(&self, s: Start) {
        self.backend.request(match s.album {
            true => Req::Album { id: s.id, load: s.load },
            false => Req::Playlist { id: s.id, load: s.load, stream: s.stream },
        });
    }

    pub(super) fn opened(&self, id: &str) -> Option<&Opened> {
        self.lists.get(id)
    }

    /// More of the kept copy is still coming in, page by page.
    pub(super) fn receiving(&self, id: &str) -> bool {
        self.lists.receiving(id)
    }

    /// Liked Music: kept like any playlist, and also the Library's liked songs and the
    /// hearts everywhere. `changed`: load it again even if a load is under way.
    pub(super) fn request_liked(&mut self, changed: bool) {
        if self.logged_in {
            self.load_list(LIKED_MUSIC, false, changed);
        }
    }

    /// Likes made here show at once, in the hearts and in Liked Music as kept. (A whole
    /// reload asked for just before can still come back without them.)
    pub(super) fn set_liked(&mut self, tracks: &[Track], like: bool) {
        log::debug!("like={like}: {} songs, e.g. {:?}", tracks.len(), tracks.iter().take(3).map(|t| &t.id).collect::<Vec<_>>());
        if like {
            self.download_kept(LIKED_MUSIC, tracks);
        }
        for t in tracks {
            if like {
                self.liked.insert(t.id.clone());
            } else {
                self.liked.remove(&t.id);
            }
        }
        self.lists.set_liked(tracks, like);
        // The rows moved: picks are by row number.
        if self.page_list() == Some(LIKED_MUSIC) {
            self.selection.clear();
        }
    }

    /// Play a kept album or playlist from the start; one still coming in fills the queue
    /// as the rest arrives.
    pub(super) fn play_opened(&mut self, id: String, shuffled: bool) {
        let Some(o) = self.opened(&id).filter(|o| !o.c.tracks.is_empty()) else { return };
        let tracks = o.c.tracks.clone();
        let fill = self.receiving(&id).then(|| QueueFill { id: id.clone(), load: o.load, ran_out: false });
        self.queue_source = Some(if o.c.is_album { Target::Album(id) } else { Target::Playlist(id) });
        if shuffled {
            self.play_shuffled(tracks, fill);
        } else {
            self.play_list_filling(tracks, 0, fill);
        }
    }

    /// The album or playlist on screen.
    pub(super) fn current_collection(&mut self) -> Option<&mut Collection> {
        let id = self.page_list()?.to_owned();
        self.lists.collection_mut(&id)
    }

    /// An album or playlist (or a playlist's first page) came in. Only the load under way
    /// counts: one from before a sign-in change or a deletion is dropped.
    pub(super) fn collection_in(&mut self, load: u64, c: Collection, more: bool) {
        let id = c.id.clone();
        let mut keep = self.keep_lists();
        if self.wants_downloaded(&id) {
            keep.push(id.clone());
        }
        let keep: Vec<&str> = keep.iter().map(String::as_str).collect();
        let Some(arrival) = self.lists.arrived(load, c, more, &keep) else { return };
        if self.page_list() == Some(id.as_str()) {
            self.loading = false;
        }
        if id == LIKED_MUSIC
            && let Some(o) = self.lists.get(LIKED_MUSIC)
        {
            self.liked = o.c.tracks.iter().map(|t| t.id.clone()).collect();
            log::debug!("hearts: {} liked (from Liked Music's first page or whole copy)", self.liked.len());
        }
        if let Arrival::Done(done) = arrival {
            self.load_done(&id, done);
        }
        self.sync_card_count(&id);
        // Its card's play button was pressed before it was here (in someone else's jam the host plays).
        if let Some((Target::Playlist(p), shuffled)) = &self.play_pending
            && *p == id
        {
            let shuffled = *shuffled;
            self.play_pending = None;
            if !self.jam.guest() {
                self.play_opened(id, shuffled);
            }
        }
    }

    /// A playlist's next page: onto the kept copy, and onto the queue when that was played
    /// before all of it was in. An empty last one also ends a load that failed.
    pub(super) fn collection_more(&mut self, id: String, load: u64, tracks: Vec<Track>, set_ids: Vec<Option<String>>, more: bool, failed: bool) {
        let mut keep = self.keep_lists();
        if self.wants_downloaded(&id) {
            keep.push(id.clone());
        }
        let keep: Vec<&str> = keep.iter().map(String::as_str).collect();
        let Some(page) = self.lists.page(&id, load, tracks, set_ids, more, &keep) else { return };
        if id == LIKED_MUSIC {
            if page.kept {
                self.liked.extend(page.tracks.iter().map(|t| t.id.clone()));
            }
            log::debug!("hearts: {} liked", self.liked.len());
        }
        if failed {
            self.lists.load_failed(&id, load);
        }
        self.fill_queue(&id, load, page.tracks, more);
        if let Some(done) = page.done {
            self.load_done(&id, done);
        }
        self.sync_card_count(&id);
    }

    /// An album or playlist load ended. One that changed meanwhile loads again; one that
    /// failed before anything came leaves its page with the retry.
    fn load_done(&mut self, id: &str, done: Done) {
        match done {
            Done::Kept if self.wants_downloaded(id) && self.lists.get(id).is_some_and(|o| o.complete) => self.download_all_kept(id),
            Done::Kept => {}
            Done::Reload(s) => self.start_load(s),
            Done::NotKept => {
                if matches!(&self.play_pending, Some((Target::Playlist(p), _)) if p == id) {
                    self.play_pending = None;
                }
                if self.page_list() == Some(id) {
                    self.loading = false;
                    self.load_failed = true;
                }
            }
        }
    }

    /// Whether playlist `id` is kept downloaded: Liked Music by Settings › Downloads ›
    /// Download liked songs, any other by its page's More › Keep downloaded.
    pub(super) fn keeps_downloaded(&self, id: &str) -> bool {
        self.logged_in && if id == LIKED_MUSIC { self.download_liked } else { self.kept_downloaded.iter().any(|k| k == id) }
    }

    /// Kept downloaded, or turned on and waiting for its first download to be checked.
    pub(super) fn wants_downloaded(&self, id: &str) -> bool {
        self.keeps_downloaded(id) || (self.logged_in && self.kept_asking.contains(id))
    }

    /// Keep playlist `id` downloaded, or stop: its songs not downloaded yet go now, and
    /// each time it loads (at launch, and when it's opened or changed), those that joined
    /// it since. Stopping keeps what's downloaded. Another playlist is kept once its first
    /// download is checked: more than 100 songs to go ask first, and Cancel leaves it not
    /// kept, as it does when its later downloads ask.
    pub(super) fn keep_downloaded(&mut self, id: &str, on: bool) {
        let was = self.keeps_downloaded(id);
        self.cancel_kept_request(id);
        self.kept_asking.remove(id);
        if id == LIKED_MUSIC {
            self.download_liked = on;
        } else {
            self.kept_downloaded.retain(|k| k != id);
            if on {
                self.kept_asking.insert(id.to_owned());
            }
        }
        if on {
            if id == LIKED_MUSIC {
                self.toast(crate::tr!("status-kept-downloaded"));
            }
            self.download_all_kept(id);
        } else {
            self.forget_offline_playlist(id);
            if was {
                self.toast(crate::tr!("status-not-kept-downloaded"));
            }
        }
    }

    /// A playlist turned on whose first download was checked (and confirmed) is kept now.
    fn kept_now(&mut self, id: &str) {
        if !self.kept_asking.remove(id) {
            return;
        }
        self.kept_downloaded.push(id.to_owned());
        if self.lists.get(id).is_some_and(|o| o.complete) {
            self.remember_offline_playlist(id);
        }
        self.toast(crate::tr!("status-kept-downloaded"));
    }

    /// The playlists kept downloaded other than Liked Music (which loads anyway), loaded at
    /// launch for the songs that joined them elsewhere. Signed out, none.
    pub(super) fn load_kept_downloaded(&mut self) {
        if !self.logged_in {
            return;
        }
        for id in self.kept_downloaded.clone() {
            self.load_list(&id, false, false);
        }
    }

    /// A list kept downloaded: its songs not downloaded yet, once all of it is in (asked
    /// for when it isn't).
    pub(super) fn download_all_kept(&mut self, id: &str) {
        if !self.wants_downloaded(id) {
            return;
        }
        match self.lists.get(id).filter(|o| o.complete && !self.receiving(id)) {
            Some(o) => {
                let tracks = o.c.tracks.clone();
                if self.keeps_downloaded(id) {
                    self.remember_offline_playlist(id);
                }
                self.download_kept(id, &tracks);
            }
            None if id == LIKED_MUSIC => self.request_liked(false),
            None => self.load_list(id, false, false),
        }
    }

    pub(super) fn cancel_kept_request(&mut self, id: &str) {
        if let Some(pending) = self.kept_pending.remove(id) {
            pending.cancel();
        }
        self.download_confirmations.cancel_kept(id);
        self.kept_followup.remove(id);
    }

    pub(super) fn kept_download_checked(&mut self, kept: crate::backend::KeptDownload) {
        let id = &kept.id;
        if self.kept_pending.get(id).is_some_and(|p| p.same(&kept))
            && !self.download_confirmations.contains_kept(id)
        {
            self.kept_pending.remove(id);
            self.kept_now(id);
            if let Some(tracks) = self.kept_followup.remove(id) {
                self.download_kept(id, &tracks);
            }
        }
    }

    /// The backend checks its queue and the files before deciding what still needs to go.
    fn download_kept(&mut self, id: &str, tracks: &[Track]) {
        if !self.wants_downloaded(id) {
            return;
        }
        if tracks.is_empty() {
            self.kept_now(id);
            return;
        }
        if self.kept_pending.contains_key(id) {
            self.kept_followup.entry(id.to_owned()).or_default().extend_from_slice(tracks);
            return;
        }
        let mut check = self.kept_followup.remove(id).unwrap_or_default();
        check.extend_from_slice(tracks);
        // A song added while it waited can be in the list as well.
        let mut seen = std::collections::HashSet::new();
        check.retain(|t| seen.insert(t.id.clone()));
        // Its own title, as when it's downloaded from its page: the same folder, with that setting on.
        let title = match self.lists.get(id) {
            Some(o) => o.c.title.clone(),
            None if id == LIKED_MUSIC => crate::tr!("nav-liked-songs").to_owned(),
            None => String::new(),
        };
        log::debug!("download {id}, kept downloaded: checking {} tracks", tracks.len());
        // Another playlist asks first when it's a large download, as from its page; the few
        // songs that join it later don't. Liked Music's setting is the asking.
        let confirmed = id == LIKED_MUSIC;
        self.request_kept_download(id, title, check, confirmed);
    }

    pub(super) fn request_kept_download(&mut self, id: &str, title: String, tracks: Vec<Track>, confirmed: bool) {
        let kept = crate::backend::KeptDownload::new(id);
        self.kept_pending.insert(id.to_owned(), kept.clone());
        self.backend.request(Req::DownloadMany { target: Some(Target::Playlist(id.to_owned())), title, tracks: Some(tracks), confirmed, kept: Some(kept) });
    }

    /// The kept albums and playlists not to drop for room: the page on screen and what's playing.
    fn keep_lists(&self) -> Vec<String> {
        let playing = match &self.queue_source {
            Some(Target::Album(id) | Target::Playlist(id)) => Some(id.clone()),
            _ => None,
        };
        self.page_list().map(str::to_owned).into_iter().chain(playing).collect()
    }

    /// The next songs of a playlist played before all of it was in join the queue.
    fn fill_queue(&mut self, id: &str, load: u64, tracks: Vec<Track>, more: bool) {
        let playing_it = self.queue_source == Some(Target::Playlist(id.to_owned()));
        let saved = match &mut self.undo {
            Some(super::undo::Undo::Queue(saved)) => Some(saved),
            Some(super::undo::Undo::Removal { queue: Some(q), .. }) => Some(&mut q.saved),
            _ => None,
        };
        let Some(filled) = self.queue.fill_saved(saved, id, load, tracks, more, playing_it) else { return };
        if filled.play_current {
            self.play_current();
        } else if filled.ran_out {
            self.next();
        } else if filled.was_at_end && !self.buffering {
            self.prefetch_next();
        } else if self.queue.entries.is_empty() && self.queue.fill.is_none() {
            self.queue_source = None;
        }
        self.top_up();
    }

    pub(super) fn request_library(&mut self) {
        self.library_requested = std::time::Instant::now();
        self.backend.request(Req::Library);
    }

    pub(super) fn preferred_artist_ids(&self) -> Vec<String> {
        let mut ids = HashSet::new();
        if let Some(home) = &self.home {
            let picks = crate::model::quick_picks(&home.shelves, self.locale.hl);
            for (i, shelf) in home.shelves.iter().enumerate() {
                if !shelf.own && picks != Some(i) { continue; }
                match &shelf.kind {
                    ShelfKind::Cards(cards) => {
                        for card in cards {
                            ids.extend(card.links.iter().filter_map(|link| link.id.clone()));
                            if let Target::Song(track) = &card.target {
                                ids.extend(track.artists.iter().filter_map(|artist| artist.id.clone()));
                            }
                        }
                    }
                    ShelfKind::Songs { tracks, .. } => {
                        for track in tracks {
                            ids.extend(track.artists.iter().filter_map(|artist| artist.id.clone()));
                        }
                    }
                }
            }
        }
        ids.into_iter().collect()
    }
}

/// A card's subtitle ("Suko • 4 tracks") counting `n` instead, when it has a count and
/// that's another one.
fn with_count(subtitle: &str, n: u64) -> Option<String> {
    let mut parts: Vec<&str> = subtitle.split(" • ").collect();
    // The last one: an owner could be called "2 songs".
    let (i, (old, noun)) = parts.iter().enumerate().rev().find_map(|(i, p)| Some((i, count_of(p)?)))?;
    if old == n {
        return None;
    }
    let count = format!("{} {noun}{}", thousands(n), if n == 1 { "" } else { "s" });
    parts[i] = &count;
    Some(parts.join(" • "))
}

/// The playlist cards `order`ed (indices into `cards`), the `pinned` ones first in the
/// order they're pinned in.
pub(super) fn pinned_first(pinned: &[String], cards: &[Card], order: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let rank = |i: usize| match &cards[i].target {
        Target::Playlist(id) => pinned.iter().position(|p| p == id),
        _ => None,
    };
    let mut order: Vec<usize> = order.into_iter().collect();
    // Stable: the rest keep their order.
    order.sort_by_key(|&i| rank(i).unwrap_or(usize::MAX));
    order
}

/// "1,234 tracks" -> (1234, "track").
fn count_of(part: &str) -> Option<(u64, &str)> {
    let (n, noun) = part.split_once(' ')?;
    let noun = noun.strip_suffix('s').unwrap_or(noun);
    matches!(noun, "track" | "song").then_some(())?;
    Some((n.replace(',', "").parse().ok()?, noun))
}

/// The playlist id when the queue plays an editable playlist of the signed-in listener.
fn owned_playlist_id(logged_in: bool, jam_guest: bool, source: Option<&Target>, owned_playlist: impl FnOnce(&str) -> bool) -> Option<&str> {
    if !logged_in || jam_guest {
        return None;
    }
    let Target::Playlist(id) = source? else { return None };
    if matches!(id.as_str(), LIKED_MUSIC | "SE" | LIBRARY_SONGS) || !owned_playlist(id) {
        return None;
    }
    Some(id.as_str())
}

/// The kept collection for the playing editable playlist, shared by the player bar and queue list.
pub(super) fn playing_playlist_collection<'a>(
    logged_in: bool,
    jam_guest: bool,
    source: Option<&Target>,
    deleting: impl FnOnce(&str) -> bool,
    lists: &'a super::lists::Lists,
) -> Option<&'a Collection> {
    let id = owned_playlist_id(logged_in, jam_guest, source, |id| {
        !deleting(id) && lists.get(id).is_some_and(|o| o.c.owned && !o.c.is_album)
    })?;
    lists.get(id).map(|o| &o.c)
}

/// Whether queue entry `i` came from `playlist` and is still present in it.
pub(super) fn queue_entry_removable(queue: &super::queue::Queue, playlist: Option<&Collection>, i: usize) -> bool {
    let Some(c) = playlist else { return false };
    queue.is_from_source(i) && queue.entries.get(i).is_some_and(|e| c.tracks.iter().any(|t| t.id == e.track.id))
}

/// Whether queue entry `i` is still the expected song `expected_id` and removable from `playlist`.
fn matches_removable_entry(queue: &super::queue::Queue, playlist: Option<&Collection>, i: usize, expected_id: &str) -> bool {
    queue.entries.get(i).is_some_and(|e| e.track.id == expected_id) && queue_entry_removable(queue, playlist, i)
}

/// 0-based occurrence of `expected_id` among playlist-sourced queue entries before `i`,
/// or `0` when shuffled (queue order no longer matches playlist order).
fn source_occurrence(queue: &super::queue::Queue, i: usize, expected_id: &str) -> usize {
    if queue.shuffled() {
        return 0;
    }
    (0..i.min(queue.entries.len()))
        .filter(|&j| queue.is_from_source(j) && queue.entries[j].track.id == expected_id)
        .count()
}

/// Take the `occurrence`-th matching row out of `c`, preferring a row with a `setVideoId`
/// so YouTube Music removes only that entry when the song appears more than once.
/// Falls back to the first matching row with a `setVideoId` (or the first matching row)
/// when `occurrence` is out of bounds or lacks a `setVideoId`.
fn take_one_row(c: &mut Collection, video_id: &str, occurrence: usize) -> Vec<Taken> {
    let has_set_id = |i: usize| c.set_ids.get(i).is_some_and(Option::is_some);
    let nth = (0..c.tracks.len()).filter(|&i| c.tracks[i].id == video_id).nth(occurrence);
    let row = nth
        .filter(|&i| has_set_id(i))
        .or_else(|| (0..c.tracks.len()).find(|&i| c.tracks[i].id == video_id && has_set_id(i)))
        .or(nth)
        .or_else(|| c.tracks.iter().position(|t| t.id == video_id));
    let Some(row) = row else { return Vec::new() };
    let taken = super::lists::taken(c, &[row]);
    c.remove_rows(&[row]);
    taken
}

#[cfg(test)]
mod tests {
    use super::{LIBRARY_SONGS, LIKED_MUSIC, matches_removable_entry, owned_playlist_id, pinned_first, playing_playlist_collection, queue_entry_removable, source_occurrence, take_one_row, with_count};
    use super::super::Repeat;
    use super::super::lists::Lists;
    use super::super::queue::Queue;
    use super::super::undo;
    use crate::backend::Collection;
    use crate::model::{Card, Target, Track};

    #[test]
    fn pinned_playlists_come_first() {
        let card = |id: &str| Card { title: String::new(), subtitle: String::new(), thumbs: Vec::new(), target: Target::Playlist(id.into()), round: false, links: Vec::new(), album: None };
        let cards = [card("a"), card("b"), card("c"), card("d")];
        let pinned = ["d".to_owned(), "b".to_owned(), "gone".to_owned()];
        assert_eq!(pinned_first(&pinned, &cards, 0..4), [3, 1, 0, 2]);
        // Sorted some other way, the rest keep that order.
        assert_eq!(pinned_first(&pinned, &cards, [2, 1, 0, 3]), [3, 1, 2, 0]);
        assert_eq!(pinned_first(&[], &cards, 0..4), [0, 1, 2, 3]);
    }

    #[test]
    fn a_card_counts_what_its_playlist_has() {
        assert_eq!(with_count("Suko • 4 tracks", 5).as_deref(), Some("Suko • 5 tracks"));
        assert_eq!(with_count("Playlist • Suko • 2 songs", 1).as_deref(), Some("Playlist • Suko • 1 song"));
        assert_eq!(with_count("Suko • 1 track", 2).as_deref(), Some("Suko • 2 tracks"));
        assert_eq!(with_count("Suko • 999 tracks", 1000).as_deref(), Some("Suko • 1,000 tracks"));
        assert_eq!(with_count("2 songs • 4 tracks", 5).as_deref(), Some("2 songs • 5 tracks"));
        // Already right, or nothing to count in it.
        assert_eq!(with_count("Suko • 4 tracks", 4), None);
        assert_eq!(with_count("Auto playlist", 4), None);
        assert_eq!(with_count("Suko • 4 views", 5), None);
    }

    fn track(id: &str) -> Track {
        Track { id: id.into(), title: id.into(), artists: vec![], ..Default::default() }
    }

    fn playlist(id: &str, rows: &[(&str, Option<&str>)]) -> Collection {
        Collection {
            id: id.into(),
            is_album: false,
            save_id: None,
            mix: None,
            title: String::new(),
            subtitle: String::new(),
            artists: vec![],
            description: None,
            thumbs: vec![],
            tracks: rows.iter().map(|(v, _)| track(v)).collect(),
            set_ids: rows.iter().map(|(_, s)| s.map(str::to_owned)).collect(),
            count: Some(rows.len() as u64),
            owned: true,
            sorts: Vec::new(),
        }
    }

    #[test]
    fn owned_playlist_eligibility_checks() {
        let pl = Target::Playlist("PL1".into());
        assert_eq!(owned_playlist_id(true, false, Some(&pl), |id| id == "PL1"), Some("PL1"));
        assert_eq!(owned_playlist_id(false, false, Some(&pl), |_| true), None);
        assert_eq!(owned_playlist_id(true, true, Some(&pl), |_| true), None);
        assert_eq!(owned_playlist_id(true, false, None, |_| true), None);
        assert_eq!(owned_playlist_id(true, false, Some(&Target::Album("MPRE1".into())), |_| true), None);
        assert_eq!(owned_playlist_id(true, false, Some(&Target::Playlist(LIKED_MUSIC.into())), |_| true), None);
        assert_eq!(owned_playlist_id(true, false, Some(&Target::Playlist("SE".into())), |_| true), None);
        assert_eq!(owned_playlist_id(true, false, Some(&Target::Playlist(LIBRARY_SONGS.into())), |_| true), None);
        assert_eq!(owned_playlist_id(true, false, Some(&pl), |_| false), None);

        // A playlist pending deletion is excluded even while still cached in Lists.
        let mut lists = Lists::default();
        let load = lists.load("PL1", false, false).unwrap().load;
        lists.arrived(load, playlist("PL1", &[("a", Some("set1"))]), false, &[]);
        assert!(playing_playlist_collection(true, false, Some(&pl), |_| false, &lists).is_some());
        assert!(playing_playlist_collection(true, false, Some(&pl), |id| id == "PL1", &lists).is_none());
    }

    #[test]
    fn removing_one_of_duplicate_rows_keeps_other_copy_and_restores_on_undo() {
        let mut lists = Lists::default();
        let load = lists.load("PL1", false, false).unwrap().load;
        lists.arrived(load, playlist("PL1", &[("a", Some("set1")), ("b", Some("set2")), ("a", Some("set3"))]), false, &[]);

        // Removing the 1st occurrence (occurrence = 0) removes the 1st copy and keeps the 2nd.
        let taken = take_one_row(lists.collection_mut("PL1").unwrap(), "a", 0);
        assert_eq!(undo::items(&taken), [("a".to_owned(), "set1".to_owned())]);
        lists.edits.remove("PL1", &undo::items(&taken));
        let c = &lists.get("PL1").unwrap().c;
        assert_eq!(c.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(c.set_ids, [Some("set2".into()), Some("set3".into())]);
        assert_eq!(c.count, Some(2));

        lists.put_back("PL1", taken);
        let c = &lists.get("PL1").unwrap().c;
        assert_eq!(c.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b", "a"]);
        assert_eq!(c.set_ids, [Some("set1".into()), Some("set2".into()), Some("set3".into())]);
        assert_eq!(c.count, Some(3));

        // Removing the 2nd occurrence (occurrence = 1) removes the 2nd copy and keeps the 1st.
        let taken = take_one_row(lists.collection_mut("PL1").unwrap(), "a", 1);
        assert_eq!(undo::items(&taken), [("a".to_owned(), "set3".to_owned())]);
        let c = &lists.get("PL1").unwrap().c;
        assert_eq!(c.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(c.set_ids, [Some("set1".into()), Some("set2".into())]);
        assert_eq!(c.count, Some(2));

        lists.put_back("PL1", taken);
        let c = &lists.get("PL1").unwrap().c;
        assert_eq!(c.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b", "a"]);
        assert_eq!(c.set_ids, [Some("set1".into()), Some("set2".into()), Some("set3".into())]);
        assert_eq!(c.count, Some(3));

        // Out-of-bounds occurrence falls back to the first matching row with a setVideoId.
        let mut oob = playlist("PL3", &[("a", None), ("a", Some("set1")), ("a", Some("set3"))]);
        let taken = take_one_row(&mut oob, "a", 5);
        assert_eq!(undo::items(&taken), [("a".to_owned(), "set1".to_owned())]);
        assert_eq!(oob.set_ids, [None, Some("set3".into())]);

        // When one copy lacks a setVideoId, prefer the copy that has one.
        let mut mixed = playlist("PL2", &[("a", None), ("a", Some("set3"))]);
        let taken = take_one_row(&mut mixed, "a", 0);
        assert_eq!(undo::items(&taken), [("a".to_owned(), "set3".to_owned())]);
        assert_eq!(mixed.set_ids, [None]);
    }

    #[test]
    fn source_occurrence_counts_earlier_source_duplicates_unless_shuffled() {
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![track("a"), track("b"), track("a")], 0, None));
        q.play_next(track("a"));
        // Entries: [a(source), a(play_next), b(source), a(source)]
        assert_eq!(source_occurrence(&q, 0, "a"), 0);
        assert_eq!(source_occurrence(&q, 3, "a"), 1);

        q.toggle_shuffle();
        assert!(q.shuffled());
        let second_a = q.entries.iter().rposition(|e| e.track.id == "a").unwrap();
        assert_eq!(source_occurrence(&q, second_a, "a"), 0);
    }

    #[test]
    fn queue_entry_removability_checks_membership_source_and_expected_id() {
        let mut c = playlist("PL1", &[("a", Some("set1")), ("b", Some("set2"))]);
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![track("a"), track("b")], 0, None));
        // Duplicate of playlist song added via Play next is not removable.
        q.play_next(track("a"));
        // Entries: [a(source), a(play_next), b(source)]
        assert!(queue_entry_removable(&q, Some(&c), 0));
        assert!(!queue_entry_removable(&q, Some(&c), 1));
        assert!(queue_entry_removable(&q, Some(&c), 2));

        // Stale index/id mismatch rejects before removing the wrong song.
        assert!(matches_removable_entry(&q, Some(&c), 0, "a"));
        assert!(!matches_removable_entry(&q, Some(&c), 0, "b"));

        // Once "a" is already removed from the playlist, its source queue entry is no longer removable.
        let taken = take_one_row(&mut c, "a", 0);
        assert_eq!(taken.len(), 1);
        assert!(!queue_entry_removable(&q, Some(&c), 0));
        assert!(!matches_removable_entry(&q, Some(&c), 0, "a"));
        assert!(queue_entry_removable(&q, Some(&c), 2));
    }
}
