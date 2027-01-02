//! What clicks and keys ask for: the actions pages queue up, and keyboard shortcuts.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::backend::{LinkUse, Req, UnlikeVersions};
use crate::link::Link;
use crate::model::{Target, Track};
use crate::ytm::SongRating;

use super::lists::{self, LIBRARY_SONGS, LIKED_MUSIC};
use super::queue::{Entry, QueueFill, QueueList};
use super::undo::Undo;
use super::{Action, App, Dialog, LibTab, NpTab, Page, SongCredits, Unlike, jam, palette, transfer};

impl App {
    pub(super) fn heard_like_action(&self, like: bool) -> Option<Action> {
        Some(Action::LikeHeard { like, video_id: self.playing_id()?.to_owned(), generation: self.generation })
    }

    /// The Add to playlist dialog: every playlist to tick, and for one song, which already
    /// have it. `has`: one known to, as the quick add just put it there or was told so;
    /// it's ticked at once, and YouTube Music's answer may not list it yet.
    pub(super) fn pick_playlist(&mut self, tracks: Vec<Track>, has: Option<String>) {
        let ticks = match &tracks[..] {
            [t] => {
                self.backend.request(Req::PlaylistsWith(t.id.clone()));
                super::dialogs::Ticks::asking(has)
            }
            _ => super::dialogs::Ticks::new(super::dialogs::Membership::AddOnly),
        };
        self.dialog = Some(Dialog::PickPlaylist { tracks, query: String::new(), ticks });
    }

    fn request_unlike(&mut self, unlike: Unlike) {
        if !self.logged_in {
            self.toast(crate::tr!("status-sign-in-like"));
            return;
        }
        match unlike {
            // Its music video, disliked since, keeps its dislike: the song goes on its own.
            Unlike::Track(track) if track.stands_for.as_deref().is_some_and(|id| self.ratings.get(id) == Some(SongRating::Dislike)) => {
                self.set_many_likes(vec![track], false);
            }
            Unlike::Track(track) => {
                if let Some(id) = track.stands_for.clone() {
                    let video = Track { id, video: true, stands_for: None, ..track.clone() };
                    self.unlike_versions(track, video);
                    return;
                }
                let send = Req::Like { video_id: track.id.clone(), like: false };
                self.unlike_soon(vec![track], send);
            }
            Unlike::Versions(song, video) => self.unlike_versions(song, *video),
            Unlike::Selection(tracks) => self.set_many_likes(tracks, false),
            Unlike::Rating(track) => {
                let send = Req::RemoveRating { video_id: track.id.clone(), was_disliked: false };
                self.unlike_soon(vec![track], send);
            }
        }
    }

    fn unlike_versions(&mut self, song: Track, video: Track) {
        let send = Req::UnlikeBoth { song: song.id.clone(), video: video.id.clone() };
        self.unlike_soon(vec![song, video], send);
    }

    fn set_many_likes(&mut self, tracks: Vec<Track>, like: bool) {
        if !self.logged_in {
            self.toast(crate::tr!("status-sign-in-like"));
            return;
        }
        // Liking songs whose unlike waits: those stay liked, so it doesn't go.
        if like && tracks.iter().any(|t| self.unliking_soon(&t.id)) {
            self.undo();
        }
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| self.ratings.is_liked(&t.id, &self.liked) != like).collect();
        if tracks.is_empty() { return; }
        let versions = if like { UnlikeVersions::default() } else { unlike_versions(&tracks, |id| self.ratings.get(id) == Some(SongRating::Dislike)) };
        let send = Req::LikeMany { video_ids: tracks.iter().map(|t| t.id.clone()).collect(), like, versions };
        if !like {
            return self.unlike_soon(tracks, send);
        }
        self.set_liked(&tracks, true);
        if tracks.len() > 10 {
            self.toast(crate::tr!("status-liking", count = tracks.len()));
        }
        self.backend.request(send);
    }

    pub(super) fn apply(&mut self, a: Action) {
        // In someone else's jam, playback changes become requests to the host.
        let a = if self.jam.guest() {
            match jam::guest_action(self, a) {
                Some(a) => a,
                None => return,
            }
        } else {
            a
        };
        // While a phone plays the music, they go to it.
        let a = if self.phone_plays() {
            match self.phone_action(a) {
                Some(a) => a,
                None => return,
            }
        } else {
            a
        };
        match a {
            // Clicking the song that's already playing pauses/resumes it, not restart it —
            // unless it's clicked in another list than the queue's, which plays it again from there.
            Action::Play(tracks, i) | Action::PlayFound(tracks, i) if tracks.get(i).is_some_and(|t| self.playing_song().is(&t.id)) && (self.resume_at.is_none() || self.phone_plays()) && !self.click_replays() => {
                self.queue.called_off = None;
                self.toggle()
            }
            Action::PlayFound(tracks, i) => {
                self.queue_source = self.page_source();
                self.queue_list = self.page_queue_list();
                self.played_search = match &self.page { Page::Search(q) if !self.np_open => Some(q.clone()), _ => None };
                self.played_radio = None;
                self.play_list(tracks, i);
            }
            Action::PlayOffline(tracks, i) => {
                self.queue_source = None;
                self.queue_list = self.page_queue_list();
                self.played_search = None;
                self.played_radio = None;
                self.play_offline_list(tracks, i);
            }
            Action::PlayAll(tracks) => {
                self.queue_source = None;
                self.queue_list = None;
                self.played_search = None;
                self.played_radio = None;
                // A radio still on its way was for the queue this replaces, even if its song is in it.
                self.radio_pending = None;
                self.play_list(tracks, 0);
            }
            Action::Play(tracks, i) => {
                self.queue_source = self.page_source();
                self.queue_list = self.page_queue_list();
                self.played_search = match &self.page { Page::Search(q) if !self.np_open => Some(q.clone()), _ => None };
                self.played_radio = None;
                self.play_page(tracks, |app, tracks, fill| app.play_list_filling(tracks, i, fill));
            }
            Action::Shuffle(tracks) => {
                self.queue_source = self.page_source();
                self.queue_list = self.page_queue_list();
                self.played_search = None;
                self.played_radio = None;
                self.play_page(tracks, Self::play_shuffled);
            }
            Action::ShuffleWithMode(tracks, smart) => {
                self.smart_shuffle = smart && self.smart_shuffle_enabled;
                self.queue_source = self.page_source();
                self.queue_list = self.page_queue_list();
                self.played_search = None;
                self.played_radio = None;
                self.play_page(tracks, Self::play_shuffled);
            }
            Action::SetShuffleMode(mode) => self.set_shuffle_mode(mode),
            Action::Reshuffle => {
                if self.jam.guest() {
                    self.toast(crate::tr!("jam-host-only-shuffle"));
                } else if !self.phone_plays() && self.queue.shuffled() {
                    self.queue.reshuffle();
                    self.prefetch_next();
                }
            }
            Action::TogglePlay => self.toggle(),
            Action::TransferPick(t) => transfer::use_pick(self, t),
            // Kept already: at once. A playlist that isn't starts with its first page.
            Action::PlayCollection(Target::Album(id) | Target::Playlist(id), shuffle) if self.opened(&id).is_some() => self.play_opened(id, shuffle),
            Action::PlayCollection(target, shuffle) => {
                // Its answer plays it, and doesn't also queue it for a request of before that failed.
                self.queue_pending.retain(|(p, _)| *p != target);
                self.toast(crate::tr!("status-starting-playback"));
                self.drop_pending_play();
                self.play_pending = Some((target.clone(), shuffle));
                match target {
                    Target::Playlist(id) => self.load_list(&id, false, false),
                    target => self.backend.request(Req::PlayCollection { target }),
                }
            }
            // All of it here already: at once. Otherwise its songs are fetched in full first.
            Action::QueueCollection(Target::Album(id) | Target::Playlist(id), next) if self.opened(&id).is_some_and(|o| o.complete) => {
                let tracks = self.opened(&id).map(|o| o.c.tracks.clone()).unwrap_or_default();
                self.queue_tracks(tracks, next, self.playlist_source(Some(&id)));
            }
            Action::QueueCollection(target, next) => {
                // One answer each: an ask whose answer never came (it failed) gives way.
                self.queue_pending.retain(|(p, _)| *p != target);
                self.queue_pending.push((target.clone(), next));
                self.backend.request(Req::PlayCollection { target });
            }
            Action::Open(Target::Song(t)) | Action::Radio(t) if self.explicit_hidden(&t) => {}
            // Hosting a jam, a song clicked plays now and what people queued stays after it.
            // Its Radio button and Start radio still put a radio in the queue's place.
            Action::Open(Target::Song(t)) if self.jam.is_host() => {
                if self.playing_song().is(&t.id) {
                    return;
                }
                let entry = super::jam::host_entry(self, t, false);
                self.queue.play_now(entry);
                super::jam::reorder(self);
                self.play_current();
            }
            // Autoplay off: a song clicked plays on its own, with no similar songs after it
            // (#648), or with related songs joining one by one (`top_up`; not on a phone, which
            // is given a whole queue). Its Radio button and Start radio still put a radio in
            // the queue's place.
            Action::Open(Target::Song(t)) if !self.autoplay || (self.autoplay_related && !self.phone_plays()) => {
                if self.playing_song().is(&t.id) {
                    return;
                }
                self.queue_source = None;
                self.queue_list = None;
                self.played_search = match &self.page { Page::Search(q) if !self.np_open => Some(q.clone()), _ => None };
                self.played_radio = None;
                // A radio still on its way was for the queue this replaces, even if its
                // song comes back.
                self.radio_pending = None;
                self.play_for_radio(t);
            }
            Action::Open(Target::Song(t)) => {
                let search = match &self.page { Page::Search(q) if !self.np_open => Some(q.clone()), _ => None };
                self.start_radio(t, None);
                self.played_search = search;
            }
            Action::Radio(t) => {
                self.played_search = None;
                self.start_radio(t, None);
            }
            Action::Mix(first, mix) => {
                self.played_search = None;
                self.start_radio(first, Some(mix));
            }
            Action::OpenPlayingFrom(origin) => {
                let song_id = self.current().map(|t| t.id.clone());
                match origin {
                    super::PlayingOrigin::Target(Target::Playlist(id)) if id == LIKED_MUSIC => self.go(Page::Library(LibTab::Songs)),
                    super::PlayingOrigin::Target(t) => self.apply(Action::Open(t)),
                    super::PlayingOrigin::Page(p) => {
                        if matches!(p, Page::Library(LibTab::Downloads)) {
                            self.offline_playlist = None;
                        }
                        self.go(p);
                    }
                    super::PlayingOrigin::OfflinePlaylist(id) => {
                        self.offline_playlist = Some(id);
                        self.go(Page::Library(LibTab::Downloads));
                    }
                }
                self.scroll_to_song = song_id.map(|id| (self.page.clone(), id));
            }
            Action::Open(Target::Album(id)) => self.go(Page::Album(id)),
            // Library › Songs is a tab, not a playlist page.
            Action::Open(Target::Playlist(id)) if id == LIBRARY_SONGS => self.go(Page::Library(LibTab::Saved)),
            Action::Open(Target::Playlist(id)) => self.go(Page::Playlist(id)),
            Action::Open(Target::Artist(id)) => self.go(Page::Artist(id)),
            Action::OpenLink(link, queue) => self.open_link(link, queue),
            Action::PlayNext(t, _) | Action::Enqueue(t, _) | Action::QueueInsert { track: t, .. } if self.explicit_hidden(&t) => {}
            Action::PlayNext(t, playlist) => {
                let entry = super::jam::host_entry(self, t, true).with_playlist(self.playlist_source(playlist.as_deref()));
                let start = self.queue.play_next(entry);
                super::jam::reorder(self);
                self.toast(crate::tr!("status-playing-next"));
                if start {
                    self.play_current();
                } else {
                    self.prefetch_next();
                }
            }
            Action::Enqueue(t, playlist) => {
                let entry = super::jam::host_entry(self, t, false).with_playlist(self.playlist_source(playlist.as_deref()));
                let next = self.queue.upcoming().map(|t| t.id.clone());
                let start = if self.queue_up_next { self.queue.enqueue_up_next(entry) } else { self.queue.enqueue(entry) };
                super::jam::reorder(self);
                self.toast(crate::tr!("status-added-queue"));
                if start {
                    self.play_current();
                } else if self.queue_up_next || self.queue.upcoming().map(|t| &t.id) != next.as_ref() {
                    self.prefetch_next();
                }
            }
            Action::Go(p) => self.go(p),
            Action::QueueJump(i) => {
                // Its row may be gone: the queue changed since it was clicked.
                if i >= self.queue.entries.len() {
                    return;
                }
                self.drop_pending_play();
                self.queue.index = Some(i);
                self.queue.drop_explicit();
                self.picked = true;
                self.play_current();
            }
            Action::QueueRemove(i) => {
                if let Some(saved) = self.queue.remove(i) {
                    self.toast_undo(crate::tr!("status-removed-queue"), Undo::Queue(saved));
                    self.prefetch_next();
                }
            }
            Action::QueueRemoveMany(rows) => {
                if let Some(saved) = self.queue.remove_many(&rows) {
                    self.toast_undo(crate::tr!("status-removed-queue"), Undo::Queue(saved));
                    self.prefetch_next();
                }
            }
            Action::QueueNext(i) => {
                if self.queue.move_next(i) {
                    // The host's own order, which By listener would undo.
                    self.jam.order = super::jam::Order::Added;
                    self.prefetch_next();
                }
                self.toast(crate::tr!("status-playing-next"));
            }
            Action::QueueClear => {
                // An album still loading would fill it again.
                self.queue_pending.clear();
                if let Some(saved) = self.queue.clear() {
                    self.toast_undo(crate::tr!("status-cleared-queue"), Undo::Queue(saved));
                }
            }
            Action::RadioChip(mix) => self.pick_radio_chip(mix),
            Action::Undo => self.undo(),
            Action::QueueInsert { gap, track, playlist } => {
                // Dropped where the host wants it: As added, so By listener doesn't move it.
                self.jam.order = super::jam::Order::Added;
                let entry = super::jam::host_entry(self, track, false).with_playlist(self.playlist_source(playlist.as_deref()));
                self.queue.insert_at(gap, entry);
                self.toast(crate::tr!("status-added-queue"));
                self.prefetch_next();
            }
            Action::QueueMove { from, gap, id, entry } => {
                let same_row = self.queue.entries.get(from).is_some_and(|e| e.track.id == id && e.jam_id() == entry.as_deref());
                if same_row && self.queue.move_track(from, gap) {
                    // The host's own order, which By listener would undo.
                    self.jam.order = super::jam::Order::Added;
                    self.prefetch_next();
                }
            }
            // Settings › Music videos › Show music videos: the default for new plays, not
            // the switch's choice for this one.
            Action::ToggleVideo => {
                self.show_video = !self.show_video;
                // Set here, it speaks for the queue too: the side picked for it goes first,
                // or what starts again below would go by that.
                self.video_pref = None;
                // Its song is playing: a video only stays in time with its own audio. A
                // song's music video goes with Video off; Video on leaves a song be.
                if self.show_video == self.current_has_video() {
                    self.play_listed_upload();
                } else if !self.show_video && self.current().is_some_and(|t| t.music_video) && self.play_songs && !self.jam.active() {
                    self.play_song_version();
                }
                // Set here, it speaks for this play too; an earlier switch choice gives way.
                self.video_choice = None;
            }
            // The Song/Video switch, on a song's music video or a music video itself. The
            // side picked carries on for the queue; the "Show music videos" setting stays
            // as it was.
            Action::SongVideo(video) => {
                self.video_pref = Some(video);
                let before = self.generation;
                if video == self.current_has_video() {
                    self.play_listed_upload();
                } else if video {
                    self.play_music_video();
                } else {
                    self.play_song_version();
                }
                // What plays goes on as it was: the next song may still change sides. (One
                // that started again fetches it once it plays.)
                if self.generation == before {
                    self.prefetch_next();
                }
            }
            Action::Seek(secs) => {
                self.seek_to(Duration::from_secs_f32(secs.max(0.0)));
                self.lyric_view.resume();
            }
            Action::LoopStart(_) | Action::LoopEnd(_) | Action::LoopClear => {
                match a {
                    Action::LoopStart(secs) => self.loop_start_at(secs),
                    Action::LoopEnd(secs) => self.loop_end_at(secs),
                    _ => self.ab_loop = None,
                }
                // A next song staged to follow on doesn't while it loops, and one held off
                // near the end is due once it doesn't: staged again (or not) from here.
                self.clear_staged();
                self.audio.send(crate::audio::AudioCmd::ClearNext);
            }
            Action::Like(t, false) => self.request_unlike(Unlike::Track(t)),
            Action::Like(t, true) => {
                if !self.logged_in {
                    self.toast(crate::tr!("status-sign-in-like"));
                    return;
                }
                // Liked again while its unlike waits: that unlike just doesn't go.
                if self.unliking_soon(&t.id) {
                    return self.undo();
                }
                // Optimistic: update the like state and the cached Liked songs list now.
                self.set_liked(std::slice::from_ref(&t), true);
                self.backend.request(Req::Like { video_id: t.id, like: true });
            }
            // The heart of what's playing stands for both a music video and the song version
            // standing in for it: taking it away takes both likes, whichever are there.
            Action::LikeHeard { like, video_id, generation } => {
                if generation != self.generation || self.playing_id() != Some(video_id.as_str()) {
                    return;
                }
                let Some(heard) = self.playing_track().cloned() else { return };
                // (An episode and its video are one upload, with one like.)
                let video = self.playing_as().and(self.current()).filter(|_| !self.shows_own_video()).cloned();
                // Liked again while its unlike waits: both come back as they were.
                if like && [Some(&heard), video.as_ref()].into_iter().flatten().any(|t| self.unliking_soon(&t.id)) {
                    return self.undo();
                }
                // Its music video, disliked, keeps its dislike: the song goes on its own.
                match video.filter(|v| !like && self.ratings.get(&v.id) != Some(SongRating::Dislike)) {
                    Some(video) => self.request_unlike(Unlike::Versions(heard, Box::new(video))),
                    _ => self.apply(Action::Like(heard, like)),
                }
            }
            Action::LikeMany(tracks, false) => self.request_unlike(Unlike::Selection(tracks)),
            Action::LikeMany(tracks, true) => self.set_many_likes(tracks, true),
            Action::Dislike(t) => {
                if !self.logged_in { self.toast(crate::tr!("status-sign-in-rate")); return; }
                let id = Some(t.id.as_str());
                let skip_generation = (!self.jam.guest() && (self.current_id() == id || self.playing_id() == id)).then_some(self.generation);
                self.rating(|id| id == t.id);
                self.ratings.confirm(&t.id, crate::ytm::SongRating::Dislike);
                self.set_liked(std::slice::from_ref(&t), false);
                self.backend.request(Req::Dislike { video_id: t.id, skip_generation });
            }
            Action::RemoveDislike(video_id) => {
                if !self.logged_in { self.toast(crate::tr!("status-sign-in-rate")); return; }
                self.rating(|id| id == video_id);
                self.ratings.confirm(&video_id, crate::ytm::SongRating::Indifferent);
                self.backend.request(Req::RemoveRating { video_id, was_disliked: true });
            }
            Action::RemoveLike(track) => self.request_unlike(Unlike::Rating(track)),
            // A hidden song staged to follow gapless is dropped (`sync_staged`).
            Action::Hide(t, hide) => self.change_hidden(|h| h.set_song(&t, hide)),
            Action::HideArtist { ids, name, hide } => {
                self.change_hidden(|h| h.set_artist(&ids, &name, hide));
                if hide {
                    self.toast(crate::tr!("status-artist-hidden", name = name.as_str()));
                }
            }
            Action::Share(target) => {
                self.share_pending = Some(share_url(&target, self.youtube_links));
                self.toast(crate::tr!("status-link-copied"));
            }
            Action::Pin(id, on) => {
                self.pinned.retain(|p| *p != id);
                if on {
                    self.pinned.insert(0, id);
                }
            }
            Action::HideInSidebar(id, on) => {
                self.hidden.retain(|p| *p != id);
                if on {
                    self.hidden.push(id);
                    self.toast(crate::tr!("status-hidden-from-sidebar"));
                }
            }
            Action::Download(track) => {
                self.toast(crate::tr!("status-downloading", title = track.title.as_str()));
                // The song version playing for a music video: that video plays the file too.
                let for_video = if self.playing_as().is_some_and(|s| s.id == track.id && !s.has_video()) { self.current_id().map(str::to_owned) } else { None };
                self.backend.request(Req::Download { track, for_video });
            }
            Action::DownloadMany(target, title, tracks) => {
                if self.keep_downloaded_playlists
                    && self.logged_in
                    && let Some(Target::Playlist(id)) = &target
                    && !self.wants_downloaded(id)
                {
                    self.keep_downloaded(id, true);
                } else {
                    self.backend.request(Req::DownloadMany { target, title, tracks, confirmed: false, kept: None });
                }
            }
            Action::ExportPlaylist { id, title, format } => self.backend.request(Req::ExportPlaylist { id, title, format }),
            Action::DeleteDownload(t) => self.backend.request(Req::Delete { track: t }),
            Action::CancelDownload(key) => {
                // Kept downloaded, it would start again at the next launch.
                if self.wants_downloaded(&key) {
                    self.keep_downloaded(&key, false);
                }
                self.backend.cancel_downloads(&key);
            }
            Action::KeepDownloaded(id, on) => self.keep_downloaded(&id, on),
            Action::AddToPlaylist(tracks) => {
                if !self.logged_in { return self.toast(crate::tr!("status-sign-in-edit")); }
                self.pick_playlist(tracks, None);
            }
            Action::QuickAddToPlaylist(track) => {
                if !self.logged_in { return self.toast(crate::tr!("status-sign-in-edit")); }
                self.quick_add(track);
            }
            Action::RemoveFromPlaylist(mut rows) => {
                let Some(c) = self.current_collection().filter(|c| c.owned && !c.is_album) else { return };
                rows.sort_unstable();
                rows.dedup();
                rows.retain(|&i| c.set_ids.get(i).is_some_and(Option::is_some));
                if rows.is_empty() {
                    self.toast(crate::tr!("status-playlist-reload"));
                    return;
                }
                let playlist = c.id.clone();
                self.remove_playlist_rows(playlist, &rows);
            }
            // The row a queued song was played from; one gone meanwhile stays gone.
            Action::RemoveQueuedFromPlaylist(row) => {
                if let Some(i) = self.own_row(&row) {
                    self.remove_playlist_rows(row.playlist.clone(), &[i]);
                }
            }
            Action::RemoveRecognized(ids) => {
                self.recognized.remove(&ids);
                // Picks are by row number.
                self.selection.clear();
            }
            Action::PlaylistMove { from, gap, id } => {
                // A load that started during the drag would answer with the old order.
                if self.page_list().is_some_and(|p| self.lists.loading(p)) {
                    return self.toast(crate::tr!("status-playlist-loading"));
                }
                if let Some(list) = self.page_list().map(str::to_owned) {
                    self.settle_removal(&list);
                }
                let Some(c) = self.current_collection().filter(|c| c.owned && !c.is_album && c.tracks.get(from).is_some_and(|t| t.id == id)) else { return };
                let playlist_id = c.id.clone();
                match c.move_row(from, gap) {
                    Some((set_id, before)) => {
                        // Picked rows go by number.
                        self.selection.clear();
                        let move_id = self.lists.move_sent(&playlist_id);
                        self.backend.request(Req::MoveInPlaylist { playlist_id, move_id, set_id, before });
                    }
                    None => self.toast(crate::tr!("status-playlist-reload")),
                }
            }
            Action::NewPlaylist(tracks) => {
                if self.logged_in { self.dialog = Some(Dialog::NewPlaylist { title: String::new(), tracks }); }
                else { self.toast(crate::tr!("status-sign-in-create")); }
            }
            Action::SortPlaylist(id, actions) => {
                self.sorting.insert(id.clone(), super::lists::SortWait::new(actions.clone()));
                self.backend.request(Req::SortPlaylist { id, actions });
            }
            Action::EditPlaylist => {
                // Not a picture picked for an Edit playlist that was closed since: a picker
                // still open from then writes to the old slot.
                self.picked_cover = Default::default();
                if let Some(c) = self.current_collection().filter(|c| !c.is_album) {
                    self.dialog = Some(Dialog::EditPlaylist {
                        id: c.id.clone(), title: c.title.clone(), description: c.description.clone().unwrap_or_default(), privacy: None,
                        thumbs: c.thumbs.clone(), cover: None,
                    });
                }
            }
            Action::Collaborate => {
                if let Some(id) = self.current_collection().filter(|c| !c.is_album && c.owned).map(|c| c.id.clone()) {
                    self.backend.request(Req::Collaboration(id.clone()));
                    self.dialog = Some(Dialog::Collaborate { id, info: None, busy: true, confirm_off: false });
                }
            }
            Action::SongInfo(mut t) => {
                // Some home feed songs have no length until they play: then the stream's.
                if t.duration.is_none() && self.playing_id() == Some(t.id.as_str()) {
                    t.duration = self.audio.status.stream_duration(self.generation).map(|d| d.as_secs() as u32);
                }
                // Uploads have none to ask for.
                let credits = if crate::ytm::upload_entity(&t.id).is_none() {
                    self.backend.request(Req::Credits(t.clone()));
                    if crate::jam::is_video_id(&t.id) {
                        self.backend.request(Req::UploadDate(t.id.clone()));
                    }
                    // Not every list gives a song's plays (album pages often don't).
                    if t.plays.is_none() {
                        self.backend.request(Req::SongPlays(t.clone()));
                    }
                    SongCredits::Loading
                } else {
                    SongCredits::None
                };
                self.dialog = Some(Dialog::SongInfo { plays: t.plays, track: t, uploaded: None, credits });
            }
            Action::Description(title, text) => self.dialog = Some(Dialog::Description { title, text }),
            Action::PreviewAlbumCover(thumbs) => self.dialog = Some(Dialog::AlbumCover(super::dialogs::AlbumCover::new(thumbs))),
            Action::DeleteUpload(t) => {
                if let Some(entity) = crate::ytm::upload_entity(&t.id) {
                    self.dialog = Some(Dialog::ConfirmDeleteUpload { entity, title: t.title });
                }
            }
            Action::DeletePlaylist => {
                if let Some(c) = self.current_collection().filter(|c| !c.is_album) {
                    self.dialog = Some(Dialog::ConfirmDelete { id: c.id.clone(), title: c.title.clone() });
                }
            }
            Action::SaveToLibrary(target, save) => {
                if !self.logged_in {
                    self.toast(crate::tr!("status-sign-in-save"));
                } else if !save {
                    self.remove_from_library_soon(target);
                } else if self.removing_from_library(&target) {
                    self.undo();
                } else if self.save_again_after_removal(&target) {
                    // Its removal is on its way: shown saved now, and saved once that's answered.
                } else {
                    // Not shown as being removed any more (a removal this app no longer keeps).
                    if let Target::Song(t) = &target {
                        super::saved::set_removing_song(&t.id, false);
                    }
                    self.backend.request(Req::SaveToLibrary { target, save: true });
                }
            }
            Action::SpeedDial(target, pin) => {
                if pin {
                    // Wanted on Home after all.
                    self.not_interested.gone.remove(&crate::ytm::target_key(&target));
                }
                self.backend.request(Req::SpeedDial { target, pin });
            }
            Action::NotInterested(target, token) => {
                if self.not_interested.start(&target) {
                    self.backend.request(Req::NotInterested { target, token });
                }
            }
            Action::Subscribe(on) => {
                if !self.logged_in {
                    self.toast(crate::tr!("status-sign-in-subscribe"));
                } else if let Some(a) = self.artist.as_mut().filter(|a| a.subscribed != on)
                    && let Some(channel_id) = a.channel_id.clone()
                    // One at a time, and not queued: the pill is greyed out while one runs.
                    && self.subscriptions.start(&channel_id, on)
                {
                    // Shown at once; put back if YouTube Music refuses it.
                    a.subscribed = on;
                    self.backend.request(Req::Subscribe { channel_id, on });
                }
            }
            Action::HomeChip(params) => {
                self.home_loading = true;
                if let Some(h) = &mut self.home {
                    h.shelves.clear();
                    for c in &mut h.chips {
                        c.selected = false;
                    }
                }
                self.home_mood = params.is_some();
                self.request_home(params);
            }
            Action::OpenNowPlaying(open) => {
                if self.current().is_some() {
                    self.set_np_open(open);
                }
            }
            Action::Mini(on) => {
                self.focus_mini_active = false;
                self.focus_mini_interacted = false;
                self.focus_mini_switch_at = None;
                self.mini.request(on);
            }
        }
    }

    /// Take `rows` (each with its `setVideoId`) out of kept playlist `playlist`.
    fn remove_playlist_rows(&mut self, playlist: String, rows: &[usize]) {
        let Some(c) = self.lists.collection_mut(&playlist) else { return };
        let items: Vec<(String, String)> = rows.iter().map(|&i| (c.tracks[i].id.clone(), c.set_ids[i].clone().unwrap_or_default())).collect();
        let taken = lists::taken(c, rows);
        // Optimistic: drop the rows now. YouTube Music is told once the Undo is gone,
        // and the playlist reloads when it confirms.
        c.remove_rows(rows);
        log::debug!("list {playlist}: removing {} entries", items.len());
        self.lists.edits.remove(&playlist, &items);
        self.sync_card_count(&playlist);
        // Picks are by row number.
        if self.page_list() == Some(playlist.as_str()) {
            self.selection.clear();
        }
        self.toast_undo(crate::tr!("status-removed-playlist"), Undo::Removal { id: playlist, rows: taken });
    }

    /// What a play from this page plays from: play buttons and rows live on the page they play from.
    pub(super) fn page_source(&self) -> Option<Target> {
        match &self.page {
            Page::Album(id) => Some(Target::Album(id.clone())),
            Page::Playlist(id) => Some(Target::Playlist(id.clone())),
            Page::Library(LibTab::Songs) => Some(Target::Playlist(LIKED_MUSIC.into())),
            Page::Library(LibTab::Saved) => Some(Target::Playlist(LIBRARY_SONGS.into())),
            Page::Artist(id) => Some(Target::Artist(id.clone())),
            _ => None,
        }
    }

    /// The song list this page shows, for a click on the song playing to pause it or play it
    /// again from here (see `queue::pauses_in`). `None`: not a list.
    pub(super) fn page_queue_list(&self) -> Option<QueueList> {
        match &self.page {
            Page::Library(LibTab::History) => Some(QueueList::History),
            Page::Library(LibTab::Uploads) => Some(QueueList::Uploads),
            Page::Library(LibTab::Cached) => Some(QueueList::Cached),
            Page::Library(LibTab::Downloads) => Some(match &self.offline_playlist {
                Some(id) => QueueList::Offline(id.clone()),
                None => QueueList::Downloads,
            }),
            Page::Library(LibTab::Recognized) => Some(QueueList::Recognized),
            _ => self.page_source().as_ref().and_then(QueueList::of),
        }
    }

    /// A click on the song playing, in this page's list, plays it again from here and the
    /// queue becomes this list, rather than pausing it: the queue plays from somewhere else.
    pub(super) fn click_replays(&self) -> bool {
        !super::queue::pauses_in(self.page_queue_list().as_ref(), self.queue_list.as_ref(), self.queue.plays_elsewhere())
    }

    /// `play` the page's `tracks`, with what's still to come of them.
    fn play_page(&mut self, tracks: Vec<Track>, play: impl FnOnce(&mut Self, Vec<Entry>, Option<QueueFill>)) {
        let was = self.history_queue.take();
        let fill = self.page_fill(&tracks);
        let tracks = self.listed(tracks);
        play(self, tracks, fill);
        // None of them could play: the queue there was goes on.
        let started = |(load, _): &(u64, _)| self.queue.fill.as_ref().is_some_and(|f| f.load == *load);
        if !self.history_queue.as_ref().is_some_and(started) {
            self.history_queue = was;
        }
    }

    /// `tracks` are all of the playlist on screen that's still coming in, or of the history so
    /// far: the rest follows.
    fn page_fill(&mut self, tracks: &[Track]) -> Option<QueueFill> {
        if self.page == Page::Library(LibTab::History) {
            let pages = self.history.as_ref().filter(|h| h.pages.more() && h.tracks.len() == tracks.len())?.pages.clone();
            let load = self.next_load();
            self.history_queue = Some((load, pages));
            return Some(QueueFill { id: super::HISTORY_LIST.to_owned(), load, ran_out: false });
        }
        let id = self.page_list().filter(|id| self.receiving(id))?;
        let o = self.opened(id).filter(|o| o.c.tracks.len() == tracks.len())?;
        Some(QueueFill { id: id.to_owned(), load: o.load, ran_out: false })
    }

    fn open_link(&mut self, link: Link, queue: bool) {
        let Some(link) = ask_song_artist(self.link_pending.as_ref(), link, &mut self.link_asks) else { return };
        let known = self.link_preview.take().filter(|(l, _)| *l == link).and_then(|(_, song)| song.ok());
        if crate::link::parse(&self.search_text).is_some() {
            self.reset_search();
        }
        // Songs for the queue each go there; otherwise the newest link is the one that's wanted.
        let queue = queue && matches!(link, Link::Song { .. });
        if !queue {
            self.link_pending = None;
        }
        match (&link, known) {
            (Link::Page(target), _) => return self.apply(Action::Open(target.clone())),
            (Link::Jam(code), _) => return jam::open_link(self, code.clone()),
            (Link::Theme(id), _) => return self.ask_theme_link(id.clone()),
            (Link::Song { .. }, Some(t)) if queue => return self.apply(Action::Enqueue(t, None)),
            (Link::Song { list: None, .. }, Some(t)) => return self.play_from_link(&link, |app| app.play_linked(t)),
            (Link::Song { .. }, _) if queue => return self.backend.request(Req::Link { link, to: LinkUse::Queue }),
            (Link::Song { list, .. }, _) => {
                // A whole playlist takes a moment.
                if list.is_some() {
                    self.toast(crate::tr!("status-starting-playback"));
                }
                self.drop_pending_play();
            }
            (Link::SpotifyPlaylist(id), _) => return transfer::open_playlist(self, id),
            // Reading the other service and searching takes a few seconds.
            (Link::Elsewhere(item), _) => {
                self.toast(if item.album() { crate::tr!("link-finding-album") } else { crate::tr!("link-finding-song") });
                self.drop_pending_play();
            }
            (Link::Resolve(_) | Link::SongArtist { .. }, _) => {}
        }
        self.link_pending = Some(link.clone());
        self.backend.request(Req::Link { link, to: LinkUse::Open });
    }

    /// Play what `link` led to with `play`, its song starting where the link says (#597).
    pub(super) fn play_from_link(&mut self, link: &Link, play: impl FnOnce(&mut Self)) {
        // Someone else's jam plays at the host's position.
        if let Link::Song { id, start: Some(s), .. } = link
            && !self.jam.guest()
        {
            self.link_start = Some((id.clone(), Duration::from_secs((*s).into())));
            // Last session's song, not loaded yet: it starts there, not where it was left
            // (a seek once it starts would come before there's anything to seek).
            if self.resume_at.is_some() {
                self.seek_to_link_start();
            }
        }
        play(self);
        // Not started over, as it was on already: it goes there instead.
        self.seek_to_link_start();
        self.link_start = None;
    }

    fn seek_to_link_start(&mut self) {
        if let Some((id, _)) = &self.link_start
            && self.playing_song().is(id)
        {
            let (id, length) = (id.clone(), self.playing_track().and_then(|t| t.duration));
            if let Some(at) = self.link_start(&id, length) {
                self.seek_to(at);
            }
        }
    }

    /// Where song `id` starts, if a link playing it says and that's within its `length`:
    /// past its end, or with no length known, it plays from the start.
    pub(super) fn link_start(&mut self, id: &str, length: Option<u32>) -> Option<Duration> {
        let (_, at) = self.link_start.take_if(|(linked, _)| linked == id)?;
        length.is_some_and(|d| at < Duration::from_secs(d.into())).then_some(at)
    }

    /// Hide or unhide songs and artists, in the lists' filter too.
    pub(super) fn change_hidden(&mut self, change: impl FnOnce(&mut super::hidden::Hidden)) {
        change(std::sync::Arc::make_mut(&mut self.hiding));
        self.find.hiding = std::sync::Arc::clone(&self.hiding);
    }

    /// An album's or playlist's songs after the current one (`next`), in their order, or at
    /// the end of the queue, ahead of autoplay's. Nothing playing, they start.
    pub(super) fn queue_tracks(&mut self, tracks: Vec<Track>, next: bool, source: Option<std::sync::Arc<super::queue::PlaylistSource>>) {
        let hidden = self.hide_explicit;
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| !(hidden && t.explicit)).collect();
        if tracks.is_empty() {
            return;
        }
        if self.queue_is_phones() && self.queue.index.is_some() {
            if !self.phone_is_gone() && self.phone_adds(tracks, next) {
                self.toast(if next { crate::tr!("status-playing-next") } else { crate::tr!("status-added-queue") });
            }
            return;
        }
        // In a jam, the first is the host's Play next, as a song's is: By listener keeps it next.
        let entries: Vec<_> = tracks.into_iter().enumerate().map(|(i, t)| jam::host_entry(self, t, next && i == 0).with_playlist(source.clone())).collect();
        let was_next = self.queue.upcoming().map(|t| t.id.clone());
        let start = if !next && self.queue_up_next {
            self.queue.add_many_up_next(entries)
        } else {
            self.queue.add_many(entries, next)
        };
        jam::reorder(self);
        self.toast(if next { crate::tr!("status-playing-next") } else { crate::tr!("status-added-queue") });
        if start {
            self.play_current();
        } else if next || self.queue_up_next || self.queue.upcoming().map(|t| &t.id) != was_next.as_ref() {
            self.prefetch_next();
        }
    }

    /// The song of a link: as from its card, but one that's on and paused goes on too.
    pub(super) fn play_linked(&mut self, t: Track) {
        let hidden = self.hide_explicit && t.explicit;
        let paused = !hidden && !self.playing() && !self.jam.guest() && self.playing_song().is(&t.id);
        self.drop_pending_play();
        self.apply(Action::Open(Target::Song(t)));
        if paused {
            self.queue.called_off = None;
            self.toggle();
        }
    }

    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        // Space or the arrows are being picked as a shortcut, not pressed.
        if self.hotkeys.capturing() {
            return;
        }
        let dialog_open = self.dialog.is_some() || !self.download_confirmations.is_empty();
        let backup_prompt_open = self.backup_prompt == super::BackupPrompt::Open && !dialog_open;
        let modal_open = dialog_open || egui::Popup::is_any_open(ctx) || ctx.memory(|m| m.top_modal_layer()).is_some();
        if !modal_open && !backup_prompt_open && !self.palette.is_open() && self.hotkeys.take_open_settings(ctx) {
            if self.mini.target() {
                self.mini.request(false);
            }
            if !self.settings_open || self.np_open {
                self.go(Page::Settings);
            }
            return;
        }
        palette::shortcut(self, ctx);
        let typing = ctx.egui_wants_keyboard_input();
        // A link pasted outside a text box opens, as one pasted in the search box does with Enter.
        if !typing
            && !modal_open
            && !backup_prompt_open
            && let Some(link) = ctx.input(|i| crate::link::pasted(&i.events))
        {
            self.actions.push(Action::OpenLink(link, false));
        }
        // In a text box, Ctrl/Cmd+arrows move the cursor by words or lines instead; on a
        // focused button or slider they still skip and change the volume.
        let editing = ctx.text_edit_focused();
        let i = ctx.input(|i| {
            // Once per press, and not with Ctrl/Cmd+F and the like, which mean something else.
            let k = |key: egui::Key| {
                !typing
                    && i.events.iter().any(|e| matches!(e, egui::Event::Key { key: which, pressed: true, repeat: false, modifiers, .. } if *which == key &&!modifiers.ctrl && !modifiers.alt && !modifiers.command))
            };
            let shift = |key| k(key) && i.modifiers.shift;
            let cmd = command_keys(&i.events, editing);
            let (alt_back, alt_fwd) = alt_nav_keys(&i.events, editing, backup_prompt_open, cfg!(target_os = "macos"));
            (
                k(egui::Key::Space),
                (!backup_prompt_open && i.pointer.button_pressed(egui::PointerButton::Extra1)) || alt_back,
                (!backup_prompt_open && i.pointer.button_pressed(egui::PointerButton::Extra2)) || alt_fwd,
                cmd.next || shift(egui::Key::N),
                cmd.prev || shift(egui::Key::P),
                k(egui::Key::L),
                k(egui::Key::Q),
                k(egui::Key::Plus),
                k(egui::Key::F) || k(egui::Key::F11),
                i.key_pressed(egui::Key::Escape),
                cmd.vol_up,
                cmd.vol_down,
                // Once per press: holding it doesn't flip back and forth. Stays Ctrl+M on
                // macOS too because Cmd+M minimizes the window in the Window menu (`macos.rs`).
                i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::M, pressed: true, repeat: false, modifiers, .. } if modifiers.ctrl)),
                cmd.refresh,
                // Quits for real, with Close to tray on too: GNOME has no tray to quit from (#143).
                i.modifiers.command && i.key_pressed(egui::Key::Q),
                // The toast's Undo. With Shift it would be redo, which there isn't.
                !editing && i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
            )
        });
        let (space, back, fwd, next, prev, lyr, queue, like, full, esc, vol_up, vol_down, mini, refresh, quit, undo) = i;
        // ← and → seek, unless something on screen has them: a focused widget moves the
        // focus with them (or its cursor, in a text box), and a menu, a dialog or the
        // palette is in front of the player. The backup-stream prompt counts from the frame
        // it opens, before egui has its modal layer.
        let covered = player_covered(self.palette.is_open(), modal_open, backup_prompt_open);
        if !typing && !covered {
            let seeks: Vec<(bool, bool)> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key { key: key @ (egui::Key::ArrowLeft | egui::Key::ArrowRight), pressed: true, repeat, modifiers, .. } if modifiers.is_none() => {
                            Some((*key == egui::Key::ArrowLeft, *repeat))
                        }
                        _ => None,
                    })
                    .collect()
            });
            for (back, repeat) in seeks {
                self.seek_by_key(ctx, back, repeat);
            }
        }
        let bare = ctx.input(|i| bare_keys(&i.events, typing, covered));
        if let Some(tenth) = bare.tenth {
            self.seek_to_tenth(ctx, tenth);
        }
        if bare.shuffle {
            self.cycle_shuffle();
        }
        if undo && self.undo.is_some() {
            self.actions.push(Action::Undo);
        }
        if quit {
            self.quit(ctx);
        }
        if mini {
            self.actions.push(Action::Mini(!self.mini.target()));
        }
        // The mini player has no pages or now playing to go to, nor does a window on
        // its way back until it's there.
        let (back, fwd, lyr, queue, full, esc, refresh) =
            if self.mini.busy() { (false, false, false, false, false, false, false) } else { (back, fwd, lyr, queue, full, esc, refresh) };
        if refresh {
            self.refresh();
        }
        if space {
            self.toggle();
        }
        if back {
            self.nav_back(ctx);
        }
        if fwd {
            self.nav_forward();
        }
        if next {
            self.next();
        }
        if prev {
            self.prev();
        }
        if lyr {
            self.toggle_lyrics();
        }
        if bare.now_playing && !self.mini.busy() {
            self.toggle_now_playing();
        }
        if queue {
            self.toggle_queue();
        }
        // A key is pressed on purpose, as the palette's Like is: no hold to unlike.
        if like && let Some(action) = self.heard_like_action(!self.heard_liked()) {
            self.actions.push(action);
        }
        if full && self.np_open {
            self.toggle_fullscreen(ctx);
        }
        // A menu or dialog that's open takes this Esc for itself.
        if esc && !egui::Popup::is_any_open(ctx) && ctx.memory(|m| m.top_modal_layer()).is_none() {
            if self.row_drag.take().is_some() {
                // Just the drag.
            } else if self.fullscreen {
                self.set_fullscreen(ctx, false);
            } else if self.settings_open && !self.np_open {
                // A search first, then Settings itself.
                if self.settings_query.is_empty() {
                    self.settings_open = false;
                } else {
                    self.settings_query.clear();
                }
            } else if self.queue.sel.on && self.queue_shown() {
                // Picking in the queue: its Esc, not the panel behind the picks.
                self.queue.sel.clear();
            } else {
                self.np_open = false;
            }
        }
        if vol_up || vol_down {
            self.nudge_volume(vol_up);
        }
    }

    /// Plays on `to` from now on, `name` saying which it is while it isn't found. Music that's
    /// on a phone comes back to it, also when it was the one picked already.
    pub(super) fn set_destination(&mut self, to: crate::destination::Destination, name: String) {
        self.audio.send(crate::audio::AudioCmd::SetDestination(to.clone()));
        self.destination = to;
        self.destination_name = name;
        self.back_from_phone();
    }

    /// The keyboard shortcut for it (Settings > Keyboard shortcuts): jump between the two
    /// pinned devices. The pin the app isn't playing through wins. A pinned card that isn't
    /// connected is still picked, as in Play on, and the system's default plays until it's
    /// back: the toast says so rather than that it's playing there.
    pub(super) fn toggle_pinned_device(&mut self) {
        use crate::destination::Destination;
        // On a phone it's playing through neither: the first one is next.
        let on_phone = self.phone_place().is_some();
        let playing = if on_phone { None } else { Some(&self.destination) };
        let Some((to, name)) = next_pin(playing, self.pinned_a.clone(), self.pinned_b.clone()) else {
            return;
        };
        let said = match &to {
            Destination::Local(Some(id)) => {
                // Listed as Play on lists them, around the device playing, so its label
                // finds this one too.
                self.output_devices = crate::audio::output_devices(Some(id));
                super::pages::card_label(id, &name, &self.output_devices)
            }
            _ => Ok(name.clone()),
        };
        self.set_destination(to, name);
        self.toast(match said {
            Ok(name) => crate::tr!("settings-playing-on", name = name.as_str()),
            Err(missing) => missing,
        });
    }

    /// Now playing on its lyrics, or, on them already, on its art (L and the lyrics button).
    /// It stays open, as for Q, so full screen stays too.
    pub(super) fn toggle_lyrics(&mut self) {
        if self.current().is_none() {
            return;
        }
        // Not on for a song without lyrics: now playing shows its artwork instead.
        if self.np_open && self.np_tab == NpTab::Lyrics && !self.no_lyrics() {
            // Up next stays when it's beside them.
            self.np_tab = if self.queue_shown() { NpTab::UpNext } else { NpTab::Art };
        } else {
            (self.np_open, self.np_tab) = (true, NpTab::Lyrics);
        }
    }

    /// Now playing is on the lyrics, and Up next can go beside them (Settings › Appearance,
    /// with a window wide enough). `queue_open` then says whether it's there.
    pub(super) fn queue_beside(&self) -> bool {
        self.np_queue_beside && self.np_beside_fits && self.np_tab == NpTab::Lyrics
    }

    /// The panel now playing shows: `np_tab`, but Up next on its own while it's beside the
    /// lyrics and the song has none. The next song's lyrics come back beside it.
    pub(super) fn np_panel(&self) -> NpTab {
        if self.queue_open && self.queue_beside() && self.no_lyrics() { NpTab::UpNext } else { self.np_tab }
    }

    /// Open or close now playing, carrying the queue drawer's open state into Up next (#1075).
    pub(super) fn set_np_open(&mut self, open: bool) {
        if open && !self.np_open && !self.queue_beside() {
            self.np_tab = np_tab_on_open(self.np_tab, self.queue_open);
        }
        self.np_open = open;
    }

    /// Now playing open or shut (N), on the panel it was on. Full screen goes with it.
    pub(super) fn toggle_now_playing(&mut self) {
        let (open, tab) = now_playing_toggled(self.np_open, self.np_tab, self.current().is_some());
        self.np_tab = if open && !self.np_open && !self.queue_beside() { np_tab_on_open(tab, self.queue_open) } else { tab };
        self.np_open = open;
    }

    /// Full screen in now playing, or out of it (F).
    pub(super) fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        // With a video on show, full screen is the video's, as F is on YouTube.
        if self.fullscreen {
            self.set_fullscreen(ctx, false);
        } else if self.shown_video().is_some() {
            self.set_video_fullscreen(ctx, true);
        } else {
            self.set_fullscreen(ctx, true);
        }
    }

    /// In now playing the queue is its Up next panel; elsewhere, the side panel.
    pub(super) fn queue_shown(&self) -> bool {
        if self.np_open { self.np_tab == NpTab::UpNext || (self.queue_open && self.queue_beside()) } else { self.queue_open }
    }

    pub(super) fn toggle_queue(&mut self) {
        // The lyrics stay when it's beside them.
        if self.np_open && self.queue_beside() {
            self.queue_open = !self.queue_open;
        } else {
            (self.np_tab, self.queue_open) = queue_toggled(self.np_open, self.np_tab, self.queue_open);
        }
    }

    pub(super) fn nudge_volume(&self, up: bool) {
        let step = self.volume_step as f32 / 100.0;
        let v = (self.audio.volume() + if up { step } else { -step }).clamp(0.0, 1.0);
        self.audio.set_volume(v);
    }

    /// Into the mini player or back. Full screen ends first, a frame ahead.
    pub(super) fn set_mini(&mut self, ctx: &egui::Context, on: bool, now: f64) {
        if on == self.mini.active() {
            return;
        }
        if on && self.fullscreen {
            self.set_fullscreen(ctx, false);
            self.mini.request(true);
            return;
        }
        if on && !self.pending_unlikes().is_empty() {
            self.toast = None;
            self.settle();
        }
        // With a video on show, the mini player is that video (picture in picture).
        let video = on && self.np_open && self.shown_video().is_some();
        self.mini.toggle(ctx, now, video);
    }

    /// Full screen with just the video, as on YouTube. Leaving it is leaving full screen.
    pub(super) fn set_video_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.set_fullscreen(ctx, on);
        self.video_full = on;
        super::nowplaying::wake_video_controls(ctx);
    }

    pub(super) fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        self.video_full = false;
        // A seek dragged when the view changed under it ends, and the cover player starts out shown.
        self.seek_drag = None;
        super::nowplaying::wake_cover_player(ctx);
        // Windows: in one step, without winit's unthemed-frame flash.
        if !crate::fullscreen::set(on) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        }
        ctx.request_repaint();
    }
}

/// The song a song row's click would play, for choosing a transfer match with it instead
/// (`Rows::play`). Only rows ask: a page's Play, Resume and Radio pills, a menu's Start
/// radio and the like still play while a match is being chosen.
pub(super) fn picked_track(a: &Action) -> Option<Track> {
    match a {
        Action::Play(tracks, i) | Action::PlayFound(tracks, i) => tracks.get(*i).cloned(),
        _ => None,
    }
}

/// The pinned device a switch goes to: the one the app isn't playing through. With one
/// pin or none, or the same device pinned twice, there is nowhere to go.
fn next_pin(current: Option<&crate::destination::Destination>, a: Option<super::Pin>, b: Option<super::Pin>) -> Option<super::Pin> {
    let (Some(a), Some(b)) = (a, b) else { return None };
    if a.0 == b.0 {
        return None;
    }
    if current == Some(&a.0) { Some(b) } else { Some(a) }
}

/// Whether a link to it opens for others: an uploaded album's or artist's page opens
/// only for the account that uploaded it, and an artist's songs in a library only for its.
pub(super) fn shareable(target: &Target) -> bool {
    match target {
        Target::Album(id) | Target::Artist(id) => !crate::ytm::uploaded(id),
        Target::Playlist(id) => !crate::ytm::library_artist(id),
        Target::Song(_) => true,
    }
}

fn share_url(target: &Target, plain: bool) -> String {
    let host = if plain { "www.youtube.com" } else { "music.youtube.com" };
    match target {
        Target::Song(t) => format!("https://{host}/watch?v={}", t.id),
        Target::Playlist(id) => format!("https://{host}/playlist?list={}", crate::ytm::list_id(id)),
        Target::Album(id) => {
            // An album's own page only exists on YouTube Music, but its playlist is the same
            // on youtube.com: a plain link uses it when a card or page has named it.
            let list = if plain { crate::ytm::album_playlist_id(id) } else { None };
            match list {
                Some(list) => format!("https://www.youtube.com/playlist?list={list}"),
                None => format!("https://music.youtube.com/browse/{id}"),
            }
        }
        Target::Artist(id) => format!("https://{host}/channel/{id}"),
    }
}

/// Subscribing and unsubscribing from artist pages: one at a time, and what each settled,
/// so an artist page asked for before a change can't undo it.
#[derive(Default)]
pub(super) struct Subscriptions {
    /// The one under way: its channel, and whether it subscribes.
    running: Option<(String, bool)>,
    /// Each channel's last change: where it stands, and when YouTube Music answered.
    settled: HashMap<String, (bool, Instant)>,
}

impl Subscriptions {
    pub(super) fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Starts one, unless another is under way.
    pub(super) fn start(&mut self, channel: &str, on: bool) -> bool {
        if self.busy() {
            return false;
        }
        self.running = Some((channel.to_owned(), on));
        true
    }

    /// Its answer, which lets the next one go: where the channel now stands.
    pub(super) fn finish(&mut self, channel: &str, on: bool, ok: bool) -> bool {
        self.running = None;
        let now = on == ok;
        self.settled.insert(channel.to_owned(), (now, Instant::now()));
        now
    }

    /// Whether an artist page asked for at `asked` shows the channel subscribed: as the
    /// page says, unless a change under way, or answered since, says otherwise.
    pub(super) fn shown(&self, channel: &str, says: bool, asked: Instant) -> bool {
        match (&self.running, self.settled.get(channel)) {
            (Some((c, on)), _) if c == channel => *on,
            (_, Some(&(on, at))) if asked < at => on,
            _ => says,
        }
    }
}

/// Home items marked Not interested this session, by `ytm::target_key`.
#[derive(Default)]
pub(super) struct NotInterested {
    /// Sent, and not answered yet.
    running: HashSet<String>,
    /// Taken: kept off Home should a later answer still have them.
    pub(super) gone: HashSet<String>,
}

impl NotInterested {
    /// Starts one, unless it's already on its way for the item.
    pub(super) fn start(&mut self, target: &Target) -> bool {
        self.running.insert(crate::ytm::target_key(target))
    }

    /// Its answer. One that failed can be started again.
    pub(super) fn finish(&mut self, target: &Target, ok: bool) {
        let key = crate::ytm::target_key(target);
        self.running.remove(&key);
        if ok {
            self.gone.insert(key);
        }
    }
}

#[cfg(test)]
mod not_interested_tests {
    use super::{NotInterested, Target};

    #[test]
    fn an_item_is_sent_once_until_its_answer() {
        let (mix, other) = (Target::Playlist("PL1".into()), Target::Playlist("PL2".into()));
        let mut n = NotInterested::default();
        assert!(n.start(&mix));
        assert!(!n.start(&mix), "a second click while it's on its way");
        assert!(n.start(&other), "another item meanwhile");
        // Failed: still on Home, and it can be tried again.
        n.finish(&mix, false);
        assert!(n.gone.is_empty());
        assert!(n.start(&mix));
        n.finish(&mix, true);
        assert!(n.gone.contains("p:PL1"));
        assert!(!n.start(&other), "still waiting for its own answer");
        // What another account's sign-in does.
        n = Default::default();
        assert!(n.gone.is_empty() && n.start(&other));
    }
}

/// What an unlike of `tracks` takes away with them: the music videos Liked Music lists as
/// them. One disliked since is left as it is, by the unlike and by its Undo.
fn unlike_versions(tracks: &[Track], disliked: impl Fn(&str) -> bool) -> UnlikeVersions {
    let mut versions = UnlikeVersions::default();
    for t in tracks {
        if let Some(video) = &t.stands_for {
            if disliked(video) {
                versions.keep.insert(video.clone());
            } else {
                versions.stand_ins.insert(t.id.clone(), video.clone());
            }
        }
    }
    versions
}

/// N, S, and 0 to 9, pressed on their own: now playing open or shut, shuffle on or off,
/// and a jump to that tenth of the song.
#[derive(Debug, Default, PartialEq)]
pub(super) struct BareKeys {
    pub now_playing: bool,
    pub shuffle: bool,
    pub tenth: Option<u8>,
}

/// Command-modified in-window shortcuts (`Cmd` on macOS, `Ctrl` elsewhere) plus `F5` for
/// Refresh. Arrows allow key repeat so holding volume up/down keeps nudging it; Refresh
/// fires once per press. Disabled while `editing` a text box.
#[derive(Debug, Default, PartialEq, Eq)]
struct CommandKeys {
    next: bool,
    prev: bool,
    vol_up: bool,
    vol_down: bool,
    refresh: bool,
}

fn command_keys(events: &[egui::Event], editing: bool) -> CommandKeys {
    use egui::Key;
    let mut out = CommandKeys::default();
    if editing {
        return out;
    }
    for e in events {
        let egui::Event::Key { key, pressed: true, repeat, modifiers, .. } = e else { continue };
        if *key == Key::F5 && !repeat && modifiers.is_none() {
            out.refresh = true;
        } else if modifiers.command && !modifiers.alt && !modifiers.shift && (!modifiers.ctrl || !modifiers.mac_cmd) {
            match key {
                Key::ArrowRight => out.next = true,
                Key::ArrowLeft => out.prev = true,
                Key::ArrowUp => out.vol_up = true,
                Key::ArrowDown => out.vol_down = true,
                Key::R if !repeat => out.refresh = true,
                _ => {}
            }
        }
    }
    out
}

/// Alt/Option + ← / → navigation, outside blocking prompts (and outside text boxes on
/// macOS, where Option+←/→ moves the cursor by words), with no other modifier held.
fn alt_nav_keys(events: &[egui::Event], editing: bool, blocked: bool, mac: bool) -> (bool, bool) {
    use egui::Key;
    if (mac && editing) || blocked {
        return (false, false);
    }
    let (mut back, mut fwd) = (false, false);
    for e in events {
        let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { continue };
        if modifiers.alt && !modifiers.shift && !modifiers.ctrl && !modifiers.command && !modifiers.mac_cmd {
            match key {
                Key::ArrowLeft => back = true,
                Key::ArrowRight => fwd = true,
                _ => {}
            }
        }
    }
    (back, fwd)
}

/// Whether something is in front of the player: the palette, a menu or dialog, or the
/// backup-stream prompt (counted from its first frame, before egui has its modal layer).
pub(super) fn player_covered(palette_open: bool, modal_open: bool, backup_prompt_open: bool) -> bool {
    palette_open || modal_open || backup_prompt_open
}

/// The bare N, S and digit presses in `events`: none with Ctrl, Alt, Shift or Cmd (Shift+N
/// is the next song, Ctrl+0 the zoom), none repeating from a key held down. None while
/// `typing` (a text box, or any widget with the keyboard focus, as for Space, L and Q) or
/// while something `covered` the player (a menu, a dialog or the palette, as for ← and →).
/// The top row and the number pad both come as `Num0` to `Num9`.
pub(super) fn bare_keys(events: &[egui::Event], typing: bool, covered: bool) -> BareKeys {
    use egui::Key;
    let mut keys = BareKeys::default();
    if typing || covered {
        return keys;
    }
    for e in events {
        let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = e else { continue };
        if !modifiers.is_none() {
            continue;
        }
        let tenth = match key {
            Key::N => {
                keys.now_playing = true;
                continue;
            }
            Key::S => {
                keys.shuffle = true;
                continue;
            }
            Key::Num0 => 0,
            Key::Num1 => 1,
            Key::Num2 => 2,
            Key::Num3 => 3,
            Key::Num4 => 4,
            Key::Num5 => 5,
            Key::Num6 => 6,
            Key::Num7 => 7,
            Key::Num8 => 8,
            Key::Num9 => 9,
            _ => continue,
        };
        // The last one pressed this frame.
        keys.tenth = Some(tenth);
    }
    keys
}

/// Where a jump to `tenth` (0 to 9) of a `total` seconds long song lands: none for a song
/// whose length isn't known.
pub(super) fn tenth_of(tenth: u8, total: f32) -> Option<f32> {
    (tenth <= 9 && total.is_finite() && total > 0.0).then(|| total * f32::from(tenth) / 10.0)
}

/// Now playing after N: shut if open, open if a song is on, on the same panel either way.
fn now_playing_toggled(open: bool, tab: NpTab, song: bool) -> (bool, NpTab) {
    (!open && song, tab)
}

/// The panel now playing opens on: `UpNext` when the queue drawer is open, `Art` when the
/// queue was closed while now playing was shut, and otherwise whatever panel was left open.
fn np_tab_on_open(tab: NpTab, queue_open: bool) -> NpTab {
    if queue_open {
        NpTab::UpNext
    } else if tab == NpTab::UpNext {
        NpTab::Art
    } else {
        tab
    }
}

/// Queue state after Q, the bar's queue button, or now playing's Up next chip: keeps
/// `queue_open` and now playing's `UpNext` tab in sync (#1075).
fn queue_toggled(np_open: bool, tab: NpTab, queue_open: bool) -> (NpTab, bool) {
    if np_open {
        let open = tab != NpTab::UpNext;
        (if open { NpTab::UpNext } else { NpTab::Art }, open)
    } else {
        (tab, !queue_open)
    }
}

#[cfg(test)]
mod bare_key_tests {
    use super::*;
    use egui::{Event, Key, Modifiers};

    fn press(key: Key, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    fn bare(key: Key) -> Event {
        press(key, Modifiers::NONE)
    }

    #[test]
    fn n_on_its_own_toggles_now_playing() {
        assert_eq!(bare_keys(&[bare(Key::N)], false, false), BareKeys { now_playing: true, shuffle: false, tenth: None });
        // Released, or held down: nothing more.
        let release = Event::Key { key: Key::N, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE };
        let held = Event::Key { key: Key::N, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE };
        assert_eq!(bare_keys(&[release, held], false, false), BareKeys::default());
    }

    #[test]
    fn s_on_its_own_toggles_shuffle() {
        assert_eq!(bare_keys(&[bare(Key::S)], false, false), BareKeys { now_playing: false, shuffle: true, tenth: None });
        let release = Event::Key { key: Key::S, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE };
        let held = Event::Key { key: Key::S, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE };
        assert_eq!(bare_keys(&[release, held], false, false), BareKeys::default());
        for m in [Modifiers::SHIFT, Modifiers::CTRL, Modifiers::ALT, Modifiers::COMMAND, Modifiers::MAC_CMD] {
            assert_eq!(bare_keys(&[press(Key::S, m)], false, false), BareKeys::default(), "{m:?}");
        }
        assert_eq!(bare_keys(&[bare(Key::S)], true, false), BareKeys::default());
        assert_eq!(bare_keys(&[bare(Key::S)], false, true), BareKeys::default());
    }

    #[test]
    fn command_shortcuts_use_command_modifier_and_respect_editing() {
        let held = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: true, modifiers };
        let mac_cmd = Modifiers::MAC_CMD | Modifiers::COMMAND;
        let win_ctrl = Modifiers::CTRL | Modifiers::COMMAND;

        for m in [mac_cmd, win_ctrl] {
            assert_eq!(command_keys(&[press(Key::ArrowRight, m)], false), CommandKeys { next: true, ..Default::default() }, "{m:?}");
            assert_eq!(command_keys(&[press(Key::ArrowLeft, m)], false), CommandKeys { prev: true, ..Default::default() }, "{m:?}");
            assert_eq!(command_keys(&[held(Key::ArrowUp, m)], false), CommandKeys { vol_up: true, ..Default::default() }, "{m:?}");
            assert_eq!(command_keys(&[held(Key::ArrowDown, m)], false), CommandKeys { vol_down: true, ..Default::default() }, "{m:?}");
            assert_eq!(command_keys(&[press(Key::R, m)], false), CommandKeys { refresh: true, ..Default::default() }, "{m:?}");
            assert_eq!(command_keys(&[held(Key::R, m)], false), CommandKeys::default(), "{m:?}");
        }
        assert_eq!(command_keys(&[press(Key::F5, Modifiers::NONE)], false), CommandKeys { refresh: true, ..Default::default() });
        assert_eq!(command_keys(&[held(Key::F5, Modifiers::NONE)], false), CommandKeys::default());

        // Modified F5 (e.g. Cmd+F5 VoiceOver, Alt+F5, Ctrl+F5) does not refresh.
        for m in [Modifiers::ALT, Modifiers::SHIFT, Modifiers::CTRL, mac_cmd, win_ctrl] {
            assert_eq!(command_keys(&[press(Key::F5, m)], false), CommandKeys::default(), "F5+{m:?}");
        }

        // Plain Ctrl without Command (macOS Ctrl key) and extra modifiers do not trigger command shortcuts.
        let rejected = [
            Modifiers::CTRL,
            Modifiers::COMMAND | Modifiers::ALT,
            Modifiers::COMMAND | Modifiers::SHIFT,
            mac_cmd | Modifiers::ALT,
            mac_cmd | Modifiers::SHIFT,
            win_ctrl | Modifiers::ALT,
            win_ctrl | Modifiers::SHIFT,
            Modifiers::COMMAND | Modifiers::MAC_CMD | Modifiers::CTRL,
        ];
        for m in rejected {
            for key in [Key::ArrowRight, Key::ArrowLeft, Key::ArrowUp, Key::ArrowDown, Key::R] {
                assert_eq!(command_keys(&[press(key, m)], false), CommandKeys::default(), "{key:?}+{m:?}");
            }
        }

        // Disabled while editing a text box.
        assert_eq!(
            command_keys(
                &[
                    press(Key::ArrowRight, mac_cmd),
                    press(Key::ArrowLeft, win_ctrl),
                    press(Key::ArrowUp, mac_cmd),
                    press(Key::ArrowDown, win_ctrl),
                    press(Key::R, mac_cmd),
                    press(Key::F5, Modifiers::NONE),
                ],
                true,
            ),
            CommandKeys::default()
        );
    }

    #[test]
    fn alt_navigation_respects_editing_blocking_and_exact_modifiers() {
        for mac in [false, true] {
            assert_eq!(alt_nav_keys(&[press(Key::ArrowLeft, Modifiers::ALT)], false, false, mac), (true, false));
            assert_eq!(alt_nav_keys(&[press(Key::ArrowRight, Modifiers::ALT)], false, false, mac), (false, true));
            assert_eq!(alt_nav_keys(&[press(Key::ArrowLeft, Modifiers::ALT), press(Key::ArrowRight, Modifiers::ALT)], false, true, mac), (false, false));
        }

        // On macOS, Option+←/→ in a text box moves the word cursor instead of navigating.
        assert_eq!(alt_nav_keys(&[press(Key::ArrowLeft, Modifiers::ALT), press(Key::ArrowRight, Modifiers::ALT)], true, false, true), (false, false));
        // On Windows and Linux, Alt+←/→ still navigates back/forward from a text box (e.g. search).
        assert_eq!(alt_nav_keys(&[press(Key::ArrowLeft, Modifiers::ALT)], true, false, false), (true, false));
        assert_eq!(alt_nav_keys(&[press(Key::ArrowRight, Modifiers::ALT)], true, false, false), (false, true));

        for m in [
            Modifiers::ALT | Modifiers::SHIFT,
            Modifiers::ALT | Modifiers::COMMAND,
            Modifiers::ALT | Modifiers::CTRL,
            Modifiers::ALT | Modifiers::MAC_CMD,
        ] {
            assert_eq!(alt_nav_keys(&[press(Key::ArrowLeft, m), press(Key::ArrowRight, m)], false, false, false), (false, false), "{m:?}");
            assert_eq!(alt_nav_keys(&[press(Key::ArrowLeft, m), press(Key::ArrowRight, m)], false, false, true), (false, false), "{m:?}");
        }
    }

    #[test]
    fn shift_n_stays_the_next_song() {
        for m in [Modifiers::SHIFT, Modifiers::CTRL, Modifiers::ALT, Modifiers::COMMAND, Modifiers::MAC_CMD] {
            assert_eq!(bare_keys(&[press(Key::N, m)], false, false), BareKeys::default(), "{m:?}");
        }
    }

    #[test]
    fn now_playing_keeps_its_panel() {
        for tab in [NpTab::Lyrics, NpTab::UpNext, NpTab::Related, NpTab::Comments, NpTab::Art] {
            let (open, kept) = now_playing_toggled(false, tab, true);
            assert!(open);
            assert!(kept == tab);
            let (open, kept) = now_playing_toggled(true, tab, true);
            assert!(!open);
            assert!(kept == tab);
        }
        // Nothing to show: it doesn't open, and shuts if it was left open.
        assert!(!now_playing_toggled(false, NpTab::Art, false).0);
        assert!(!now_playing_toggled(true, NpTab::Art, false).0);
    }

    #[test]
    fn queue_open_state_is_shared_between_drawer_and_now_playing() {
        // Opening now playing with the queue drawer open selects Up next regardless of prior tab.
        for tab in [NpTab::Lyrics, NpTab::UpNext, NpTab::Related, NpTab::Comments, NpTab::Art] {
            assert!(np_tab_on_open(tab, true) == NpTab::UpNext);
        }
        // Opening now playing with the queue drawer closed leaves Up next, but keeps other panels.
        assert!(np_tab_on_open(NpTab::UpNext, false) == NpTab::Art);
        for tab in [NpTab::Lyrics, NpTab::Related, NpTab::Comments, NpTab::Art] {
            assert!(np_tab_on_open(tab, false) == tab);
        }
        // Toggling the queue inside now playing updates `queue_open` too.
        assert!(queue_toggled(true, NpTab::Lyrics, false) == (NpTab::UpNext, true));
        assert!(queue_toggled(true, NpTab::UpNext, true) == (NpTab::Art, false));
        // Toggling the queue outside now playing flips `queue_open` without altering `np_tab`.
        assert!(queue_toggled(false, NpTab::Lyrics, false) == (NpTab::Lyrics, true));
        assert!(queue_toggled(false, NpTab::UpNext, true) == (NpTab::UpNext, false));
    }

    #[test]
    fn digits_jump_to_their_tenth() {
        let keys = [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        for (n, key) in keys.into_iter().enumerate() {
            let tenth = bare_keys(&[bare(key)], false, false).tenth;
            assert_eq!(tenth, Some(n as u8));
            assert_eq!(tenth_of(n as u8, 200.0), Some(20.0 * n as f32));
        }
        assert_eq!(tenth_of(0, 200.0), Some(0.0));
        assert_eq!(tenth_of(5, 245.0), Some(122.5));
        assert_eq!(tenth_of(9, 245.0), Some(220.5));
        // The last pressed this frame wins.
        assert_eq!(bare_keys(&[bare(Key::Num3), bare(Key::Num7)], false, false).tenth, Some(7));
    }

    #[test]
    fn digits_with_a_modifier_do_nothing() {
        // Ctrl+0 is the zoom's; Shift+1 is "!" on many layouts.
        for m in [Modifiers::SHIFT, Modifiers::CTRL, Modifiers::ALT, Modifiers::COMMAND] {
            assert_eq!(bare_keys(&[press(Key::Num0, m), press(Key::Num5, m)], false, false), BareKeys::default(), "{m:?}");
        }
    }

    #[test]
    fn no_jump_without_a_length() {
        assert_eq!(tenth_of(5, 0.0), None);
        assert_eq!(tenth_of(5, -1.0), None);
        assert_eq!(tenth_of(5, f32::NAN), None);
        assert_eq!(tenth_of(5, f32::INFINITY), None);
        assert_eq!(tenth_of(10, 200.0), None);
    }

    #[test]
    fn nothing_while_typing_or_covered() {
        let events = [bare(Key::N), bare(Key::Num5)];
        assert_eq!(bare_keys(&events, true, false), BareKeys::default());
        assert_eq!(bare_keys(&events, false, true), BareKeys::default());
        assert_eq!(bare_keys(&events, true, true), BareKeys::default());
    }

    /// The backup-stream prompt covers the player on its own, before egui has a modal layer.
    #[test]
    fn backup_prompt_covers_the_player() {
        let events = [bare(Key::N), bare(Key::Num0), bare(Key::Num9)];
        assert!(!player_covered(false, false, false));
        assert_ne!(bare_keys(&events, false, player_covered(false, false, false)), BareKeys::default());
        assert!(player_covered(false, false, true));
        assert_eq!(bare_keys(&events, false, player_covered(false, false, true)), BareKeys::default());
        assert!(player_covered(true, false, false));
        assert!(player_covered(false, true, false));
    }

    /// The guards as `shortcuts` takes them from egui: a focused text box is typing, and
    /// an open modal covers the player.
    #[test]
    fn egui_reports_the_guards() {
        let ctx = egui::Context::default();
        let typing = |ctx: &egui::Context| ctx.egui_wants_keyboard_input();
        let covered = |ctx: &egui::Context| egui::Popup::is_any_open(ctx) || ctx.memory(|m| m.top_modal_layer()).is_some();
        let mut text = String::new();
        let mut frame = |modal: bool| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let r = ui.text_edit_singleline(&mut text);
                if !modal {
                    r.request_focus();
                } else {
                    r.surrender_focus();
                    egui::Modal::new(egui::Id::unique("test-modal")).show(ui.ctx(), |ui| ui.label("modal"));
                }
            });
            out.textures_delta.clear();
        };
        frame(false);
        frame(false);
        assert!(typing(&ctx), "a focused text box");
        assert_eq!(bare_keys(&[bare(Key::N), bare(Key::Num1)], typing(&ctx), covered(&ctx)), BareKeys::default());
        frame(true);
        frame(true);
        assert!(covered(&ctx), "an open modal");
        assert_eq!(bare_keys(&[bare(Key::N), bare(Key::Num1)], typing(&ctx), covered(&ctx)), BareKeys::default());
    }
}

#[cfg(test)]
mod subscription_tests {
    use super::*;

    #[test]
    fn one_at_a_time() {
        let mut s = Subscriptions::default();
        assert!(s.start("UCa", true));
        assert!(s.busy());
        assert!(!s.start("UCa", false), "a click while one runs does nothing");
        assert!(!s.start("UCb", true));
        assert!(s.finish("UCa", true, true));
        assert!(!s.busy());
        assert!(s.start("UCb", true));
        // A failure lets the next one go too, and puts the old state back.
        assert!(!s.finish("UCb", true, false));
        assert!(!s.busy());
    }

    #[test]
    fn earlier_pages_dont_undo_a_change() {
        let mut s = Subscriptions::default();
        let before = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
        assert!(s.shown("UCa", true, before), "nothing changed here: the page says");
        s.start("UCa", true);
        // Under way: what was asked, whenever the page was fetched.
        assert!(s.shown("UCa", false, before));
        assert!(s.shown("UCa", false, Instant::now()));
        assert!(!s.shown("UCb", false, before), "another channel: the page says");
        s.finish("UCa", true, true);
        assert!(s.shown("UCa", false, before), "asked before the answer: the answer stands");
        let after = Instant::now() + Duration::from_secs(1);
        assert!(!s.shown("UCa", false, after), "asked after it: the page says");
        // A refused unsubscribe leaves it subscribed, over a page from before it.
        s.start("UCa", false);
        s.finish("UCa", false, false);
        assert!(s.shown("UCa", false, before));
    }
}

/// `link`, a click on an unlinked artist credit numbered as a new ask: an answer to an
/// earlier click on it (before going elsewhere and back) then isn't this one's. `None`:
/// that credit is being looked up already. Other links as they are.
fn ask_song_artist(pending: Option<&Link>, link: Link, asks: &mut u64) -> Option<Link> {
    let Link::SongArtist { video_id, name, .. } = link else { return Some(link) };
    if let Some(Link::SongArtist { video_id: v, name: n, .. }) = pending
        && (v, n) == (&video_id, &name)
    {
        return None;
    }
    *asks += 1;
    Some(Link::SongArtist { video_id, name, ask: *asks })
}

#[cfg(test)]
mod song_artist_ask_tests {
    use super::*;

    /// Gone elsewhere and back, a second click on the same credit isn't answered by the
    /// first one's lookup; a click while it's looked up asks nothing more.
    #[test]
    fn an_earlier_clicks_answer_is_not_taken_for_a_later_ones() {
        let credit = || Link::SongArtist { video_id: "v".into(), name: "21 Savage".into(), ask: 0 };
        let mut asks = 0;
        let first = ask_song_artist(None, credit(), &mut asks).unwrap();
        let mut pending = Some(first.clone());
        assert!(ask_song_artist(pending.as_ref(), credit(), &mut asks).is_none(), "the same click again waits for its answer");
        // Another page: the lookup is no longer wanted (`App::go`).
        pending.take_if(|l| matches!(l, Link::SongArtist { .. }));
        let second = ask_song_artist(pending.as_ref(), credit(), &mut asks).unwrap();
        pending = Some(second.clone());
        // The first lookup's answer arrives: not the one waited for (`Resp::Link`).
        assert!(pending.take_if(|l| *l == first).is_none());
        assert_eq!(pending.take_if(|l| *l == second), Some(second));
        let other = Link::Song { id: "x".into(), list: None, start: None };
        assert_eq!(ask_song_artist(None, other.clone(), &mut asks), Some(other));
    }
}

#[cfg(test)]
mod share_tests {
    use super::*;

    #[test]
    fn shares_youtube_music_urls() {
        let song = Track { id: "abc123".into(), title: String::new(), artists: vec![], ..Default::default() };
        assert_eq!(share_url(&Target::Song(song), false), "https://music.youtube.com/watch?v=abc123");
        assert_eq!(share_url(&Target::Playlist("PL123".into()), false), "https://music.youtube.com/playlist?list=PL123");
        // A podcast show is shared as its playlist.
        assert_eq!(share_url(&Target::Playlist("MPSPPL123".into()), false), "https://music.youtube.com/playlist?list=PL123");
        assert_eq!(share_url(&Target::Album("MPRE123".into()), false), "https://music.youtube.com/browse/MPRE123");
        assert_eq!(share_url(&Target::Artist("UC123".into()), false), "https://music.youtube.com/channel/UC123");
    }

    #[test]
    fn shares_plain_youtube_urls() {
        let song = Track { id: "abc123".into(), title: String::new(), artists: vec![], ..Default::default() };
        assert_eq!(share_url(&Target::Song(song), true), "https://www.youtube.com/watch?v=abc123");
        assert_eq!(share_url(&Target::Playlist("PL123".into()), true), "https://www.youtube.com/playlist?list=PL123");
        // A podcast show is shared as its playlist.
        assert_eq!(share_url(&Target::Playlist("MPSPPL123".into()), true), "https://www.youtube.com/playlist?list=PL123");
        assert_eq!(share_url(&Target::Artist("UC123".into()), true), "https://www.youtube.com/channel/UC123");
        // An album whose playlist no card or page has named stays on YouTube Music.
        assert_eq!(share_url(&Target::Album("MPREbNOTCACHED".into()), true), "https://music.youtube.com/browse/MPREbNOTCACHED");
    }

    #[test]
    fn plain_album_links_use_the_albums_youtube_playlist() {
        crate::ytm::remember_album_playlist("MPREbPLAINTEST", "OLAK5uy_test");
        assert_eq!(share_url(&Target::Album("MPREbPLAINTEST".into()), true), "https://www.youtube.com/playlist?list=OLAK5uy_test");
        // With the setting off, the album keeps its own YouTube Music page.
        assert_eq!(share_url(&Target::Album("MPREbPLAINTEST".into()), false), "https://music.youtube.com/browse/MPREbPLAINTEST");
    }

    #[test]
    fn uploaded_albums_and_artists_have_no_link_to_share() {
        assert!(!shareable(&Target::Artist("FEmusic_library_privately_owned_artist_detaila_po_CICr2crg7OWpchIIY29sZHBsYXk".into())));
        assert!(!shareable(&Target::Album("FEmusic_library_privately_owned_release_detailb_po_CICr2crg7OWpchIOZ2hvc3Qgc3Rvcmllcw".into())));
        assert!(!shareable(&Target::Playlist("MPLAUC123".into())));
        assert!(shareable(&Target::Artist("UC123".into())));
        assert!(shareable(&Target::Playlist("PL123".into())));
        assert!(shareable(&Target::Album("MPRE123".into())));
    }
}

#[cfg(test)]
mod unlike_tests {
    use super::*;

    #[test]
    fn an_unlike_leaves_a_disliked_stand_in_alone() {
        let track = |id: &str, video: Option<&str>| Track { id: id.into(), stands_for: video.map(Into::into), ..Track::default() };
        let tracks = [track("audio", Some("video")), track("other", Some("disliked")), track("plain", None)];
        let versions = unlike_versions(&tracks, |id| id == "disliked");
        assert_eq!(versions.stand_ins, HashMap::from([("audio".to_owned(), "video".to_owned())]));
        assert_eq!(versions.keep, std::collections::HashSet::from(["disliked".to_owned()]));
    }
}

#[cfg(test)]
mod transfer_pick_tests {
    use super::*;

    #[test]
    fn a_click_that_plays_a_song_names_it_for_the_match() {
        let track = |id: &str| Track { id: id.into(), ..Track::default() };
        let t = track("abc123");
        assert_eq!(picked_track(&Action::Play(vec![track("x"), t.clone()], 1)).unwrap().id, "abc123");
        assert_eq!(picked_track(&Action::PlayFound(vec![t.clone()], 0)).unwrap().id, "abc123");
        // No one song: a radio, Shuffle, a whole album, a card opened, a page, no song.
        assert_eq!(picked_track(&Action::Radio(t.clone())), None);
        assert_eq!(picked_track(&Action::Play(vec![], 0)), None);
        assert_eq!(picked_track(&Action::Shuffle(vec![t.clone()])), None);
        assert_eq!(picked_track(&Action::PlayCollection(Target::Album("MPRE123".into()), false)), None);
        assert_eq!(picked_track(&Action::Open(Target::Song(t))), None);
        assert_eq!(picked_track(&Action::Go(Page::Transfer)), None);
    }
}

#[cfg(test)]
mod pinned_device_tests {
    use super::*;

    #[test]
    fn the_switch_lands_on_the_pin_not_playing() {
        use crate::destination::Destination;
        let card = |id: &str| (Destination::Local(Some(id.to_owned())), id.to_owned());
        let (a, b) = (card("a"), card("b"));
        // Playing through A: to B. Playing through B, or the system's default: to A.
        assert_eq!(next_pin(Some(&Destination::Local(Some("a".into()))), Some(a.clone()), Some(b.clone())).map(|(d, _)| d), Some(Destination::Local(Some("b".into()))));
        assert_eq!(next_pin(Some(&Destination::Local(Some("b".into()))), Some(a.clone()), Some(b.clone())).map(|(d, _)| d), Some(Destination::Local(Some("a".into()))));
        assert_eq!(next_pin(Some(&Destination::Local(None)), Some(a.clone()), Some(b.clone())).map(|(d, _)| d), Some(Destination::Local(Some("a".into()))));
        // One pin or none: nowhere to go.
        assert_eq!(next_pin(None, Some(a.clone()), Some(b.clone())).map(|(d, _)| d), Some(Destination::Local(Some("a".into()))));
        assert_eq!(next_pin(Some(&Destination::Local(None)), Some(a.clone()), None), None);
        assert_eq!(next_pin(Some(&Destination::Local(None)), None, None), None);
        // The same card pinned twice, as saved by hand: nowhere to go either.
        assert_eq!(next_pin(Some(&Destination::Local(Some("a".into()))), Some(a.clone()), Some(a.clone())), None);
        assert_eq!(next_pin(Some(&Destination::Local(None)), Some(a.clone()), Some((a.0.clone(), "other name".into()))), None);
    }
}
