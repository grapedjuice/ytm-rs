//! Albums, playlists and Liked Music for the pages and playback: loading them
//! (see `lists`), and what arrives.

use std::collections::HashSet;

use crate::backend::{Collection, Req};
use crate::model::{Card, ShelfKind, Target, Track};
use crate::ytm::Duplicates;

use super::lists::{Arrival, Done, LIBRARY_SONGS, LIKED_MUSIC, Opened, Start, Taken};
use super::pages::thousands;
use super::queue::{Entry, QueueFill, QueueList, Row};
use super::{App, Dialog};

/// The playlist the queue is playing from, as the OS media controls show it.
pub(super) struct PlayingPlaylist {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) icon: Option<String>,
}

/// "Playing from" for a playlist: a podcast's id says it's one, so this holds after a
/// restart too, before its page is opened again.
fn playlist_label(id: &str, opened_show: bool) -> &'static str {
    if opened_show || crate::ytm::is_show(id) {
        crate::tr!("player-playing-podcast")
    } else {
        crate::tr!("player-playing-playlist")
    }
}

impl App {
    /// What the queue was started from, while the song playing is one of it: what kind
    /// of thing it is, its name, and where it opens (if it has a page to open).
    pub(super) fn playing_from(&self) -> Option<(&'static str, String, Option<super::PlayingOrigin>)> {
        if self.queue.current_entry().is_some_and(|e| e.queued) {
            return Some((crate::tr!("player-playing-from"), crate::tr!("ui-queue").to_owned(), None));
        }
        if self.queue.current().is_some_and(|t| self.queue.is_mixed(&t.id)) {
            return Some((crate::tr!("player-playing-from"), crate::tr!("settings-smart-shuffle").to_owned(), None));
        }
        if !self.queue.plays_elsewhere() {
            if let Some(source) = self.queue_source.as_ref()
                && let Some((label, name)) = self.source_label_and_name(source)
            {
                return Some((label, name, Some(super::PlayingOrigin::Target(source.clone()))));
            }
            if let Some(list) = self.queue_list.as_ref() {
                match list {
                    QueueList::History => {
                        return Some((crate::tr!("player-playing-library"), crate::tr!("nav-history").to_owned(), Some(super::PlayingOrigin::Page(super::Page::Library(super::LibTab::History)))));
                    }
                    QueueList::Uploads => {
                        return Some((crate::tr!("player-playing-library"), crate::tr!("nav-uploads").to_owned(), Some(super::PlayingOrigin::Page(super::Page::Library(super::LibTab::Uploads)))));
                    }
                    QueueList::Downloads => {
                        return Some((crate::tr!("player-playing-library"), crate::tr!("settings-downloads").to_owned(), Some(super::PlayingOrigin::Page(super::Page::Library(super::LibTab::Downloads)))));
                    }
                    QueueList::Cached => {
                        return Some((crate::tr!("player-playing-library"), crate::tr!("nav-cached").to_owned(), Some(super::PlayingOrigin::Page(super::Page::Library(super::LibTab::Cached)))));
                    }
                    QueueList::Recognized => {
                        return Some((crate::tr!("player-playing-library"), crate::tr!("nav-recognized").to_owned(), Some(super::PlayingOrigin::Page(super::Page::Library(super::LibTab::Recognized)))));
                    }
                    QueueList::Offline(id) => {
                        let name = self
                            .source_label_and_name(&Target::Playlist(id.clone()))
                            .map(|(_, n)| n)
                            .unwrap_or_else(|| crate::tr!("settings-downloads").to_owned());
                        return Some((playlist_label(id, false), name, Some(super::PlayingOrigin::OfflinePlaylist(id.clone()))));
                    }
                    _ => {}
                }
            }
            if let Some(query) = self.played_search.as_ref().filter(|q| !q.trim().is_empty()) {
                return Some((crate::tr!("player-playing-search"), query.clone(), Some(super::PlayingOrigin::Page(super::Page::Search(query.clone())))));
            }
        }
        if let Some(name) = self.played_radio.as_ref().filter(|n| !n.trim().is_empty()) {
            return Some((crate::tr!("player-playing-radio"), name.clone(), None));
        }
        None
    }

    pub(super) fn playing_playlist(&self) -> Option<PlayingPlaylist> {
        let (_, playing_name, origin) = self.playing_from()?;
        let id = match origin? {
            super::PlayingOrigin::Target(Target::Playlist(id)) | super::PlayingOrigin::OfflinePlaylist(id) => id,
            super::PlayingOrigin::Page(super::Page::Playlist(id)) => id,
            _ => return None,
        };
        let card = self
            .library
            .as_ref()
            .map(|library| library.playlists.as_slice())
            .or(self.sidebar_cache.as_deref())
            .and_then(|playlists| {
                playlists
                    .iter()
                    .find(|card| matches!(&card.target, Target::Playlist(playlist) if playlist == &id))
            });
        let name = card.map_or(playing_name, |card| card.title.clone());
        let icon = card
            .and_then(|card| card.icon_url().map(str::to_owned))
            .or_else(|| self.lists.get(&id).and_then(|opened| crate::model::pick_thumb(&opened.c.thumbs, 120).map(|t| t.url.clone())));
        Some(PlayingPlaylist { id, name, icon })
    }

    pub(super) fn source_label_and_name(&self, source: &Target) -> Option<(&'static str, String)> {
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
                (playlist_label(id, opened.is_some_and(|o| o.c.is_show())), opened.map(|o| o.c.title.clone()).or_else(played).or_else(sidebar)?)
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
        (!name.trim().is_empty()).then_some((label, name))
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
    /// `done`: the Add to playlist dialog's Done adds them.
    pub(super) fn add_to_playlist(&mut self, playlist_id: String, tracks: &[Track], duplicates: Duplicates, done: bool) {
        self.last_add_playlist.picked(&playlist_id);
        self.lists.added(&playlist_id, tracks);
        self.sync_card_count(&playlist_id);
        // Kept downloaded: they're downloaded at once, as liked songs are. Turned on and not
        // checked yet, they join its first check, which a check of these alone would end.
        if self.kept_asking.contains(&playlist_id) && !self.kept_pending.contains_key(&playlist_id) {
            self.kept_followup.entry(playlist_id.clone()).or_default().extend_from_slice(tracks);
        } else {
            self.download_kept(&playlist_id, tracks);
        }
        self.backend.request(Req::AddToPlaylist { playlist_id, tracks: tracks.to_vec(), duplicates, done });
    }

    /// The playlist Ctrl+click on Add to playlist puts a song straight into, with its name:
    /// the one picked last, while the library (or last launch's sidebar) still lists it.
    pub(super) fn quick_add_target(&self) -> Option<(String, String)> {
        let id = self.last_add_playlist.id().filter(|_| self.logged_in)?;
        let cards = self.library.as_ref().map(|l| l.playlists.as_slice()).or(self.sidebar_cache.as_deref())?;
        remembered_playlist(cards, id)
    }

    /// Put `track` straight into the playlist picked last; none, and the dialog asks.
    pub(super) fn quick_add(&mut self, track: Track) {
        let Some((playlist, title)) = self.quick_add_target() else { return self.pick_playlist(vec![track], None) };
        // Just taken out of it, YouTube Music not told yet: that Undo puts it back.
        if self.undo_removal(&playlist, &track.id) {
            return self.quick_added(QuickAdd { playlist, title, track });
        }
        self.quick_adds.sent(QuickAdd { playlist: playlist.clone(), title, track: track.clone() });
        self.add_to_playlist(playlist, &[track], Duplicates::Ask, false);
    }

    /// The song is in: the toast names the playlist, and its Change opens the dialog.
    pub(super) fn quick_added(&mut self, add: QuickAdd) {
        let QuickAdd { playlist, title, track } = add;
        self.toast_undo(crate::tr!("status-saved-to", playlist = title), super::undo::Undo::Added { track, playlist });
    }

    /// Take `track` out of local playlist `id` and mark it removed until YouTube Music
    /// lists it gone. Returns the removed rows (or a synthetic row if not loaded whole).
    fn take_track_from_playlist(&mut self, id: &str, track: &Track) -> Vec<Taken> {
        let whole = self.lists.get(id).is_some_and(|o| o.complete);
        let taken = match self.lists.collection_mut(id).filter(|_| whole) {
            Some(c) => {
                let rows: Vec<usize> = (0..c.tracks.len()).filter(|&i| c.tracks[i].id == track.id).collect();
                let taken = super::lists::taken(c, &rows);
                c.remove_rows(&rows);
                taken
            }
            None => Vec::new(),
        };
        let taken = if taken.is_empty() { vec![Taken::song(track.clone())] } else { taken };
        if self.page_list() == Some(id) {
            self.selection.clear();
        }
        self.lists.edits.remove(id, &super::undo::items(&taken));
        self.sync_card_count(id);
        taken
    }

    /// A song unticked in the Add to playlist dialog: out of playlist `id` at once, and
    /// out of YouTube Music's once the Undo is gone, as rows taken out on its page are.
    /// The playlist not kept here whole, or the song not in what's kept, it goes by the song.
    pub(super) fn untick(&mut self, id: String, track: &Track) {
        let taken = self.take_track_from_playlist(&id, track);
        self.toast_undo(crate::tr!("status-removed-playlist"), super::undo::Undo::Removal { id, rows: taken });
    }

    /// Apply the Add to playlist dialog's changes once Done is clicked, with one summary toast.
    pub(super) fn commit_playlist_picks(&mut self, tracks: &[Track], added: Vec<String>, removed: Vec<String>) {
        if added.is_empty() && removed.is_empty() {
            return;
        }
        // Single removal with no additions keeps its Undo toast.
        if added.is_empty() && removed.len() == 1 {
            if let Some(id) = removed.into_iter().next() {
                self.untick(id, &tracks[0]);
            }
            return;
        }
        for id in &added {
            if tracks.len() != 1 || !self.undo_removal(id, &tracks[0].id) {
                self.done_adds.sent(id, tracks);
                self.add_to_playlist(id.clone(), tracks, Duplicates::Ask, true);
            }
        }
        for id in &removed {
            let taken = self.take_track_from_playlist(id, &tracks[0]);
            self.backend.request(Req::RemoveFromPlaylist { items: super::undo::items(&taken), playlist_id: id.clone() });
        }
        let msg = match (added.len(), removed.len()) {
            (a, 0) => crate::tr!("status-added-playlists", count = a),
            (0, r) => crate::tr!("status-removed-playlists", count = r),
            _ => crate::tr!("status-playlists-updated").to_owned(),
        };
        self.toast(msg);
    }

    /// YouTube Music added none of `tracks`, as some are in the playlist already: out of
    /// it here again, and the listener chooses. `from_done`: the Add to playlist dialog's
    /// Done sent it, maybe with adds to other playlists, whose questions come one by one.
    pub(super) fn already_in_playlist(&mut self, playlist_id: String, tracks: Vec<Track>, from_done: bool) {
        let video_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let quick = !from_done && self.quick_adds.answered(&playlist_id, &video_ids).is_some();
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
        // Another dialog opened meanwhile stays, and the mini player shows none: Done's
        // question waits for it to close (even the Add to playlist dialog opened again, with
        // picks not made yet), and any other answer is a toast. Otherwise the Add to playlist
        // dialog gives way to the question for several songs, which ones are there being the
        // question; for one, it's ticked, and that says it's there.
        match &self.dialog {
            // A quick add: the dialog, ticked, to pick another or untick this one.
            None if quick && !self.mini.busy() => self.pick_playlist(tracks, Some(playlist_id)),
            None if !self.mini.busy() => self.dialog = Some(Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates }),
            _ if from_done => {
                self.done_adds.ask_later(Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates });
            }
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
                self.ratings.confirm(&t.id, crate::ytm::SongRating::Like);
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
        let target = if o.c.is_album { Target::Album(id) } else { Target::Playlist(id) };
        self.queue_list = QueueList::of(&target);
        self.queue_source = Some(target);
        self.played_radio = None;
        let tracks = self.listed(tracks);
        if shuffled {
            self.play_shuffled(tracks, fill);
        } else {
            self.play_list_filling(tracks, 0, fill);
        }
    }

    /// `tracks` to play, from the playlist the queue now plays from: each knows its row
    /// when they're all of that playlist as kept here, in its order. Only for songs taken
    /// from the kept copy itself: a fresh fetch can have a song's copies in another order.
    pub(super) fn listed(&self, tracks: Vec<Track>) -> Vec<Entry> {
        let kept = match &self.queue_source {
            Some(Target::Playlist(id)) => self.opened(id).map(|o| &o.c).filter(|c| same_rows(c, &tracks)),
            _ => None,
        };
        match kept {
            Some(c) => tracks.into_iter().zip(&c.set_ids).map(|(t, s)| Entry::listed(t, &c.id, s.clone())).collect(),
            None => tracks.into_iter().map(Entry::from).collect(),
        }
    }

    /// Where `row` is in your own playlist, when Remove from playlist can take it out
    /// there: as on the playlist's page, and not in someone else's jam.
    pub(super) fn own_row(&self, row: &Row) -> Option<usize> {
        self.editing().then(|| own_row_in(&self.lists, self.deleting(), row))?
    }

    /// Signed in, and not in someone else's jam: your own playlists can be changed.
    pub(super) fn editing(&self) -> bool {
        self.logged_in && !self.jam.guest()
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
        if id == LIBRARY_SONGS {
            self.hide_removing_songs();
        }
        if self.page_list() == Some(id.as_str()) {
            self.loading = false;
        }
        if id == LIKED_MUSIC
            && let Some(o) = self.lists.get(LIKED_MUSIC)
        {
            self.liked = o.c.tracks.iter().flat_map(track_liked_ids).collect();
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
        if id == LIBRARY_SONGS {
            self.hide_removing_songs();
        }
        if id == LIKED_MUSIC {
            if page.kept {
                self.liked.extend(page.tracks.iter().flat_map(track_liked_ids));
            }
            log::debug!("hearts: {} liked", self.liked.len());
        }
        if failed {
            self.lists.load_failed(&id, load);
        }
        self.fill_queue(&id, load, page.tracks, page.set_ids, more);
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
                    self.play_failed = true;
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
            self.relist_kept();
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
                self.relist_kept();
                self.download_kept(id, &tracks);
            }
            None if id == LIKED_MUSIC => self.request_liked(false),
            None => self.load_list(id, false, false),
        }
    }

    /// Tell the downloads which playlists are kept downloaded and, once every one is loaded
    /// whole with no edit of it still on its way, the songs each lists: those downloaded
    /// for them alone go once none lists them (with Settings › Downloads › Delete songs
    /// that leave kept playlists on; see `downloads::relist`). One left out holds them all
    /// back, as a song may have moved to it.
    pub(super) fn relist_kept(&self) {
        let kept: Vec<String> = self.kept_downloaded.iter().chain(&self.kept_asking).cloned().chain(self.download_liked.then(|| LIKED_MUSIC.to_owned())).collect();
        let edits = &self.lists.edits;
        let settled = |id: &String| {
            let o = self.lists.get(id).filter(|o| o.complete && !self.receiving(id) && !edits.pending(id))?;
            (id != LIKED_MUSIC || !edits.likes_pending()).then(|| (id.clone(), o.c.tracks.iter().map(|t| t.id.clone()).collect()))
        };
        // A removal that can still be undone isn't one yet, and a song missing from a list may
        // only have gone unchecked.
        let settles = self.undo.is_none() && crate::downloads::cleanup() && !crate::downloads::cleanup_held();
        let lists: Option<Vec<(String, Vec<String>)>> = if settles { kept.iter().map(settled).collect() } else { None };
        self.backend.request(Req::KeptListed { kept, lists: lists.unwrap_or_default() });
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
    pub(super) fn download_kept(&mut self, id: &str, tracks: &[Track]) {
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
    fn fill_queue(&mut self, id: &str, load: u64, tracks: Vec<Track>, set_ids: Vec<Option<String>>, more: bool) {
        let tracks: Vec<Entry> = tracks.into_iter().zip(set_ids.into_iter().chain(std::iter::repeat(None))).map(|(t, s)| Entry::listed(t, id, s)).collect();
        let playing_it = self.queue_source == Some(Target::Playlist(id.to_owned()));
        self.fill_queue_with(id, load, tracks, more, playing_it);
    }

    /// As `Queue::fill_from`, going on to them if playback was waiting.
    pub(super) fn fill_queue_with(&mut self, id: &str, load: u64, tracks: Vec<Entry>, more: bool, playing_it: bool) {
        let saved = match &mut self.undo {
            Some(super::undo::Undo::Queue(saved)) => Some(saved),
            _ => None,
        };
        let Some(filled) = self.queue.fill_saved(saved, id, load, tracks, more, playing_it) else { return };
        if filled.ran_out {
            self.next();
        } else if filled.was_at_end && !self.buffering {
            self.prefetch_next();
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

/// Both the listed track id and any liked video id it stands in for.
fn track_liked_ids(track: &Track) -> impl Iterator<Item = String> + '_ {
    std::iter::once(track.id.clone()).chain(track.stands_for.clone())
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

/// The playlist last picked to add songs to, and the one before it, to go back to if this
/// one takes none.
#[derive(Default)]
pub(super) struct LastPicked {
    id: Option<String>,
    before: Option<String>,
}

impl LastPicked {
    pub fn new(id: Option<String>) -> Self {
        LastPicked { id: id.filter(|v| !v.is_empty()), before: None }
    }

    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub fn picked(&mut self, id: &str) {
        if self.id() != Some(id) {
            self.before = self.id.replace(id.to_owned());
        }
    }

    /// Adding to playlist `id` failed.
    pub fn refused(&mut self, id: &str) {
        if self.id() == Some(id) {
            self.id = self.before.take();
        } else if self.before.as_deref() == Some(id) {
            self.before = None;
        }
    }
}

/// A song sent straight into the playlist picked last, whose name was `title`.
pub(super) struct QuickAdd {
    pub playlist: String,
    pub title: String,
    pub track: Track,
}

/// Quick adds YouTube Music hasn't answered yet: several can be on their way at once, each
/// told apart by its playlist and song.
#[derive(Default)]
pub(super) struct QuickAdds(Vec<QuickAdd>);

impl QuickAdds {
    pub fn sent(&mut self, add: QuickAdd) {
        self.0.push(add);
    }

    /// YouTube Music answered an add of `video_ids` to `playlist`: the quick add it was, if
    /// it was one.
    pub fn answered(&mut self, playlist: &str, video_ids: &[String]) -> Option<QuickAdd> {
        let [video_id] = video_ids else { return None };
        let i = self.0.iter().position(|a| a.playlist == playlist && a.track.id == *video_id)?;
        Some(self.0.remove(i))
    }
}

/// Playlist `id` among `cards`, with its name, while it's still one of them.
pub(super) fn remembered_playlist(cards: &[Card], id: &str) -> Option<(String, String)> {
    cards.iter().find_map(|c| match &c.target {
        Target::Playlist(p) if p == id => Some((p.clone(), c.title.clone())),
        _ => None,
    })
}

/// Where `row` is in your own playlist as kept in `lists`, unless that one waits to be
/// deleted (`deleting`).
pub(super) fn own_row_in(lists: &super::lists::Lists, deleting: Option<&str>, row: &Row) -> Option<usize> {
    let c = &lists.get(&row.playlist).filter(|_| deleting != Some(row.playlist.as_str()))?.c;
    if !c.owned || c.is_album {
        return None;
    }
    c.set_ids.iter().position(|s| s.as_deref() == Some(row.set_id.as_str()))
}

/// `tracks` are `c`'s songs, all of them in its order, and each row of it has its id.
fn same_rows(c: &Collection, tracks: &[Track]) -> bool {
    c.tracks.len() == tracks.len() && c.set_ids.len() == tracks.len() && c.tracks.iter().zip(tracks).all(|(a, b)| a.id == b.id)
}

/// "1,234 tracks" -> (1234, "track").
fn count_of(part: &str) -> Option<(u64, &str)> {
    let (n, noun) = part.split_once(' ')?;
    let noun = noun.strip_suffix('s').unwrap_or(noun);
    matches!(noun, "track" | "song").then_some(())?;
    Some((n.replace(',', "").parse().ok()?, noun))
}

/// How long a playlist made here is kept in the library's list when YouTube Music's own
/// list doesn't have it.
const MADE_FOR: std::time::Duration = std::time::Duration::from_secs(120);

/// `listed` (the library's playlists) with the ones made here lately (`made`) that it
/// lacks, newest first, ahead of the listener's other playlists and after Liked Music
/// and the like. `made` forgets the ones `listed` has by itself, and the old ones.
pub(super) fn keep_made(listed: &mut Vec<Card>, made: &mut Vec<(Card, std::time::Instant)>) {
    let has = |cards: &[Card], card: &Card| cards.iter().any(|c| c.target == card.target);
    made.retain(|(card, at)| at.elapsed() < MADE_FOR && !has(listed, card));
    let at = listed.iter().position(|c| matches!(&c.target, Target::Playlist(id) if id.starts_with("PL"))).unwrap_or(listed.len());
    for (card, _) in made.iter() {
        listed.insert(at, card.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::super::lists::Lists;
    use super::super::queue::{Entry, Queue, Repeat};
    use super::{LastPicked, QuickAdd, QuickAdds, own_row_in, pinned_first, playlist_label, remembered_playlist, same_rows, with_count};
    use crate::backend::Collection;
    use crate::model::{Card, Target, Track};

    #[test]
    fn pinned_playlists_come_first() {
        let card = |id: &str| Card { title: String::new(), subtitle: String::new(), thumbs: Vec::new(), target: Target::Playlist(id.into()), round: false, links: Vec::new(), album: None, album_explicit: false };
        let cards = [card("a"), card("b"), card("c"), card("d")];
        let pinned = ["d".to_owned(), "b".to_owned(), "gone".to_owned()];
        assert_eq!(pinned_first(&pinned, &cards, 0..4), [3, 1, 0, 2]);
        // Sorted some other way, the rest keep that order.
        assert_eq!(pinned_first(&pinned, &cards, [2, 1, 0, 3]), [3, 1, 2, 0]);
        assert_eq!(pinned_first(&[], &cards, 0..4), [0, 1, 2, 3]);
    }

    #[test]
    fn the_playlist_picked_last_is_found_by_id_while_it_is_listed() {
        let card = |id: &str, title: &str| Card { title: title.into(), subtitle: String::new(), thumbs: Vec::new(), target: Target::Playlist(id.into()), round: false, links: Vec::new(), album: None, album_explicit: false };
        let cards = [card("PL1", "Chill"), card("PL2", "Late night")];
        assert_eq!(remembered_playlist(&cards, "PL2"), Some(("PL2".to_owned(), "Late night".to_owned())));
        assert_eq!(remembered_playlist(&cards, "PL1"), Some(("PL1".to_owned(), "Chill".to_owned())));
        // Deleted, or never listed here: the dialog again, not a name with nothing behind it.
        assert_eq!(remembered_playlist(&cards, "PL9"), None);
        assert_eq!(remembered_playlist(&[], "PL1"), None);
        // An album is not one, whatever its id.
        let mut album = card("PL3", "Album");
        album.target = Target::Album("PL3".into());
        assert_eq!(remembered_playlist(&[album], "PL3"), None);
    }

    #[test]
    fn the_playlist_picked_last_is_the_last_one_that_takes_songs() {
        let mut last = LastPicked::new(Some(String::new()));
        assert_eq!(last.id(), None);
        last.picked("A");
        last.picked("B");
        last.picked("B");
        assert_eq!(last.id(), Some("B"));
        // B takes none, told twice.
        last.refused("B");
        assert_eq!(last.id(), Some("A"));
        last.refused("B");
        assert_eq!(last.id(), Some("A"));
        // Two at once, neither taking any, in either order.
        for order in [["B", "C"], ["C", "B"]] {
            let mut last = LastPicked::new(Some("A".into()));
            last.picked("B");
            last.picked("C");
            order.iter().for_each(|id| last.refused(id));
            assert_eq!(last.id(), None, "{order:?}");
        }
    }

    #[test]
    fn quick_adds_on_their_way_together_are_each_answered() {
        let add = |playlist: &str, song: &str| QuickAdd { playlist: playlist.into(), title: "Chill".into(), track: Track { id: song.into(), ..Track::default() } };
        let mut adds = QuickAdds::default();
        for (playlist, song) in [("PL1", "a"), ("PL1", "b"), ("PL2", "a")] {
            adds.sent(add(playlist, song));
        }
        let mut answered = |playlist: &str, songs: &[&str]| {
            let ids: Vec<String> = songs.iter().map(|s| (*s).to_owned()).collect();
            adds.answered(playlist, &ids).map(|a| (a.playlist, a.track.id))
        };
        // Out of order, and with other adds to the same playlist answered in between.
        assert_eq!(answered("PL1", &["b"]), Some(("PL1".to_owned(), "b".to_owned())));
        assert_eq!(answered("PL1", &["c"]), None);
        assert_eq!(answered("PL1", &["a", "b"]), None);
        assert_eq!(answered("PL1", &["a"]), Some(("PL1".to_owned(), "a".to_owned())));
        assert_eq!(answered("PL1", &["a"]), None, "answered once");
        assert_eq!(answered("PL2", &["a"]), Some(("PL2".to_owned(), "a".to_owned())));
    }

    #[test]
    fn a_podcast_plays_from_a_podcast_before_its_page_opens() {
        // After a restart nothing is open: the saved id alone says it's a show.
        assert_eq!(playlist_label("MPSPPL123", false), crate::tr!("player-playing-podcast"));
        assert_eq!(playlist_label("PL123", false), crate::tr!("player-playing-playlist"));
        assert_eq!(playlist_label("PL123", true), crate::tr!("player-playing-podcast"));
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
        Track { id: id.into(), title: id.into(), ..Default::default() }
    }

    fn playlist(id: &str, rows: &[(&str, Option<&str>)], owned: bool) -> Collection {
        Collection {
            id: id.into(),
            is_album: false,
            album_explicit: false,
            save_id: None,
            mix: None,
            title: String::new(),
            subtitle: String::new(),
            artists: vec![],
            description: None,
            thumbs: vec![],
            tracks: rows.iter().map(|(v, _)| track(v)).collect(),
            album_credit_videos: Vec::new(),
            other_versions: Vec::new(),
            set_ids: rows.iter().map(|(_, s)| s.map(str::to_owned)).collect(),
            count: Some(rows.len() as u64),
            owned,
            sorts: Vec::new(),
            suggestions_token: None,
        }
    }

    fn kept(c: Collection) -> Lists {
        let mut lists = Lists::default();
        let load = lists.load(&c.id.clone(), false, false).unwrap().load;
        lists.arrived(load, c, false, &[]);
        lists
    }

    /// The queue playing `c` from row `start`, each entry knowing its row.
    fn playing(c: &Collection, start: usize) -> Queue {
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(c.tracks.iter().zip(&c.set_ids).map(|(t, s)| Entry::listed(t.clone(), &c.id, s.clone())).collect(), start, None));
        q
    }

    /// The playlist row the queue's song at `i` would take out.
    fn row_of(lists: &Lists, q: &Queue, i: usize) -> Option<usize> {
        own_row_in(lists, None, q.entries[i].row.as_ref()?)
    }

    #[test]
    fn a_queued_song_takes_out_its_own_row_after_the_queue_changes() {
        // [X, Y, X] played from Y.
        let pl = playlist("PL1", &[("x", Some("s1")), ("y", Some("s2")), ("x", Some("s3"))], true);
        let lists = kept(pl);
        let mut q = playing(&lists.get("PL1").unwrap().c, 1);
        // The first X taken out of the queue only: the X left is the playlist's last row.
        assert!(q.remove(0).is_some());
        assert_eq!(q.entries[1].track.id, "x");
        assert_eq!(row_of(&lists, &q, 1), Some(2));

        // Dragged around and shuffled, each X still knows its row.
        let mut q = playing(&lists.get("PL1").unwrap().c, 1);
        assert!(q.move_track(2, 0));
        assert!(q.move_track(1, 3));
        q.toggle_shuffle();
        q.toggle_shuffle();
        let mut rows: Vec<(String, Option<usize>)> = (0..q.entries.len()).map(|i| (q.entries[i].track.id.clone(), row_of(&lists, &q, i))).collect();
        rows.sort();
        assert_eq!(rows, [("x".into(), Some(0)), ("x".into(), Some(2)), ("y".into(), Some(1))]);
        for (i, e) in q.entries.iter().enumerate() {
            let set = e.row.as_ref().unwrap().set_id.as_str();
            assert_eq!(row_of(&lists, &q, i), ["s1", "s2", "s3"].iter().position(|s| *s == set));
        }
    }

    #[test]
    fn songs_added_to_the_queue_have_no_playlist_row() {
        let rows: Vec<(&str, Option<&str>)> = ["a", "b", "c", "d", "e", "f"].into_iter().zip(["s1", "s2", "s3", "s4", "s5", "s6"].map(Some)).collect();
        let lists = kept(playlist("PL1", &rows, true));
        let mut q = playing(&lists.get("PL1").unwrap().c, 0);
        // Smart shuffle mixes in while shuffled.
        q.toggle_shuffle();
        q.mix_in(vec![track("m")]);
        assert!(q.is_mixed("m") && q.entries.iter().any(|e| e.track.id == "m"));
        q.play_next(track("a"));
        q.enqueue(track("z"));
        q.add_radio("a", vec![track("r")]);
        let mut added: Vec<&str> = q.entries.iter().filter(|e| e.row.is_none()).map(|e| e.track.id.as_str()).collect();
        added.sort();
        assert_eq!(added, ["a", "m", "r", "z"]);
        assert_eq!(q.entries.iter().filter(|e| e.row.is_some()).count(), 6);
    }

    #[test]
    fn an_empty_row_id_is_no_row() {
        // Taken out by its video id, it would take every copy.
        assert!(Entry::listed(track("x"), "PL1", Some(String::new())).row.is_none());
        assert!(Entry::listed(track("x"), "PL1", None).row.is_none());
        assert_eq!(Entry::listed(track("x"), "PL1", Some("s1".into())).row.unwrap().set_id, "s1");
    }

    #[test]
    fn undo_in_the_queue_doesnt_bring_back_another_playlists_rows() {
        let a = playlist("PLA", &[("x", Some("a1")), ("y", Some("a2"))], true);
        let b = playlist("PLB", &[("x", Some("b1"))], true);
        let mut q = playing(&a, 0);
        let saved = q.remove(1).unwrap();
        // The same songs, but another playlist's rows: Undo leaves them be.
        let mut other = playing(&b, 0);
        assert_eq!(other.restore(playing(&a, 0).remove(1).unwrap(), |_| false), None);
        assert_eq!(other.entries[0].row.as_ref().unwrap().playlist, "PLB");
        // Its own queue it does bring back.
        assert_eq!(q.restore(saved, |_| false), Some(false));
        assert_eq!(q.entries.len(), 2);
    }

    #[test]
    fn only_a_row_of_your_own_playlist_still_there_can_come_out() {
        let rows = [("x", Some("s1")), ("y", None), ("x", Some("s3"))];
        let row = |set: &str| super::Row { playlist: "PL1".into(), set_id: set.into() };
        let lists = kept(playlist("PL1", &rows, true));
        assert_eq!(own_row_in(&lists, None, &row("s3")), Some(2));
        assert_eq!(own_row_in(&lists, None, &row("s9")), None);
        // Waiting to be deleted.
        assert_eq!(own_row_in(&lists, Some("PL1"), &row("s3")), None);
        // Someone else's playlist, an album, one not kept here.
        assert_eq!(own_row_in(&kept(playlist("PL1", &rows, false)), None, &row("s3")), None);
        let mut album = playlist("PL1", &rows, true);
        album.is_album = true;
        assert_eq!(own_row_in(&kept(album), None, &row("s3")), None);
        assert_eq!(own_row_in(&Lists::default(), None, &row("s3")), None);
        // Taken out on its page meanwhile: the other X stays where it is.
        let mut lists = kept(playlist("PL1", &rows, true));
        lists.collection_mut("PL1").unwrap().remove_rows(&[0]);
        assert_eq!(own_row_in(&lists, None, &row("s1")), None);
        assert_eq!(own_row_in(&lists, None, &row("s3")), Some(1));
    }

    #[test]
    fn rows_are_known_only_for_all_of_the_playlist_in_its_order() {
        let c = playlist("PL1", &[("x", Some("s1")), ("y", Some("s2")), ("x", Some("s3"))], true);
        assert!(same_rows(&c, &c.tracks));
        assert!(!same_rows(&c, &c.tracks[1..]));
        assert!(!same_rows(&c, &[track("y"), track("x"), track("x")]));
    }

    #[test]
    fn liked_ids_include_stand_in_video() {
        let mut t = track("song");
        t.stands_for = Some("video".into());
        let ids: Vec<_> = super::track_liked_ids(&t).collect();
        assert_eq!(ids, ["song", "video"]);
        assert_eq!(super::track_liked_ids(&track("plain")).collect::<Vec<_>>(), ["plain"]);
    }

    #[test]
    fn a_playlist_made_here_stays_listed_until_the_library_has_it() {
        use super::{MADE_FOR, keep_made};
        use std::time::{Duration, Instant};
        let card = |id: &str| Card { title: id.into(), subtitle: String::new(), thumbs: Vec::new(), target: Target::Playlist(id.into()), round: false, links: Vec::new(), album: None, album_explicit: false };
        let ids = |cards: &[Card]| cards.iter().map(|c| c.title.clone()).collect::<Vec<_>>();
        // A library loaded before YouTube Music lists them: both are put in, the newer
        // first, after Liked Music.
        let mut made = vec![(card("PLa"), Instant::now()), (card("PLb"), Instant::now())];
        let mut listed = vec![card("LM"), card("PLold")];
        keep_made(&mut listed, &mut made);
        assert_eq!(ids(&listed), ["LM", "PLb", "PLa", "PLold"]);
        assert_eq!(made.len(), 2);
        // Putting them in again doesn't double them.
        keep_made(&mut listed, &mut made);
        assert_eq!(ids(&listed), ["LM", "PLb", "PLa", "PLold"]);
        // Once the library lists one itself, its own card is the one shown.
        let mut made = vec![(card("PLa"), Instant::now())];
        let mut listed = vec![card("LM"), card("PLa"), card("PLold")];
        keep_made(&mut listed, &mut made);
        assert_eq!(ids(&listed), ["LM", "PLa", "PLold"]);
        assert!(made.is_empty());
        // One it never lists (deleted elsewhere, say) is let go after a while.
        let Some(long_ago) = Instant::now().checked_sub(MADE_FOR + Duration::from_secs(1)) else { return };
        let mut made = vec![(card("PLa"), long_ago)];
        let mut listed = vec![card("LM")];
        keep_made(&mut listed, &mut made);
        assert_eq!(ids(&listed), ["LM"]);
        assert!(made.is_empty());
    }
}
