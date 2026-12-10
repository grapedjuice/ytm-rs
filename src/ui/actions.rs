//! What clicks and keys ask for: the actions pages queue up, and keyboard shortcuts.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::backend::{LinkUse, Req, UnlikeVersions};
use crate::link::Link;
use crate::model::{Target, Track};

use super::lists::{self, LIBRARY_SONGS, LIKED_MUSIC};
use super::queue::{QueueFill, QueueList};
use super::undo::Undo;
use super::{Action, App, Dialog, LibTab, NpTab, Page, SongCredits, Unlike, jam, palette, transfer};

impl App {
    pub(super) fn heard_like_action(&self, like: bool) -> Option<Action> {
        Some(Action::LikeHeard { like, video_id: self.playing_id()?.to_owned(), generation: self.generation })
    }

    fn request_unlike(&mut self, unlike: Unlike) {
        if !self.logged_in {
            self.toast(crate::tr!("status-sign-in-like"));
            return;
        }
        match unlike {
            Unlike::Track(track) => {
                if let Some(id) = track.stands_for.clone() {
                    let video = Track { id, video: true, stands_for: None, ..track.clone() };
                    self.unlike_versions(track, video);
                    return;
                }
                let send = Req::Like { video_id: track.id.clone(), like: false };
                self.unlike_soon(vec![track], send);
            }
            Unlike::Versions(song, video) => self.unlike_versions(song, video),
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
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| self.liked.contains(&t.id) != like).collect();
        if tracks.is_empty() { return; }
        let stand_ins = tracks.iter().filter(|_| !like).filter_map(|t| Some((t.id.clone(), t.stands_for.clone()?))).collect();
        let versions = UnlikeVersions { stand_ins, ..Default::default() };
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
        match a {
            // Clicking the song that's already playing pauses/resumes it, not restart it —
            // unless it's clicked in another list than the queue's, which plays it again from there.
            Action::Play(tracks, i) | Action::PlayFound(tracks, i) if tracks.get(i).is_some_and(|t| self.playing_song().is(&t.id)) && self.resume_at.is_none() && !self.click_replays() => {
                self.toggle()
            }
            Action::PlayFound(tracks, i) => {
                self.queue_source = self.page_source();
                self.queue_list = self.page_queue_list();
                self.play_list(tracks, i);
            }
            Action::PlayOffline(tracks, i) => {
                self.queue_source = None;
                self.queue_list = self.page_queue_list();
                self.play_offline_list(tracks, i);
            }
            Action::Play(tracks, i) => {
                self.queue_source = self.page_source();
                self.queue_list = self.page_queue_list();
                let fill = self.page_fill(&tracks);
                self.play_list_filling(self.listed(tracks), i, fill);
            }
            Action::Shuffle(tracks) => {
                self.queue_source = self.page_source();
                self.queue_list = self.page_queue_list();
                let fill = self.page_fill(&tracks);
                self.play_shuffled(self.listed(tracks), fill);
            }
            Action::TogglePlay => self.toggle(),
            Action::TransferPick(t) => transfer::use_pick(self, t),
            // Kept already: at once. A playlist that isn't starts with its first page.
            Action::PlayCollection(Target::Playlist(id), shuffle) if id.starts_with("local:") => {
                if self.opened(&id).is_some() || self.hydrate_local_list(&id) {
                    self.play_opened(id, shuffle);
                }
            }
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
            Action::QueueCollection(Target::Playlist(id), next) if id.starts_with("local:") => {
                if self.opened(&id).is_some() || self.hydrate_local_list(&id) {
                    let tracks = self.opened(&id).map(|o| o.c.tracks.clone()).unwrap_or_default();
                    self.queue_tracks(tracks, next);
                }
            }
            Action::QueueCollection(Target::Album(id) | Target::Playlist(id), next) if self.opened(&id).is_some_and(|o| o.complete) => {
                let tracks = self.opened(&id).map(|o| o.c.tracks.clone()).unwrap_or_default();
                self.queue_tracks(tracks, next);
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
            // (#648). Its Radio button and Start radio still put a radio in the queue's place.
            Action::Open(Target::Song(t)) if !self.autoplay => {
                if self.playing_song().is(&t.id) {
                    return;
                }
                self.queue_source = None;
                self.queue_list = None;
                // A radio still on its way was for the queue this replaces, even if its
                // song comes back.
                self.radio_pending = None;
                self.play_for_radio(t);
            }
            Action::Open(Target::Song(t)) | Action::Radio(t) => self.start_radio(t, None),
            Action::Mix(first, mix) => self.start_radio(first, Some(mix)),
            Action::Open(Target::Album(id)) => self.go(Page::Album(id)),
            // Library › Songs is a tab, not a playlist page.
            Action::Open(Target::Playlist(id)) if id == LIBRARY_SONGS => self.go(Page::Library(LibTab::Saved)),
            Action::Open(Target::Playlist(id)) => self.go(Page::Playlist(id)),
            Action::Open(Target::Artist(id)) => self.go(Page::Artist(id)),
            Action::OpenLink(link, queue) => self.open_link(link, queue),
            Action::PlayNext(t) | Action::Enqueue(t) | Action::QueueInsert { track: t, .. } if self.explicit_hidden(&t) => {}
            Action::PlayNext(t) => {
                let entry = super::jam::host_entry(self, t, true);
                let start = self.queue.play_next(entry);
                super::jam::reorder(self);
                self.toast(crate::tr!("status-playing-next"));
                if start {
                    self.play_current();
                } else {
                    self.prefetch_next();
                }
            }
            Action::Enqueue(t) => {
                let entry = super::jam::host_entry(self, t, false);
                let start = self.queue.enqueue(entry);
                super::jam::reorder(self);
                self.toast(crate::tr!("status-added-queue"));
                if start {
                    self.play_current();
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
                if self.queue.move_track(i, self.queue.index.map_or(0, |c| c + 1)) {
                    // The host's own order, which By listener would undo.
                    self.jam.order = super::jam::Order::Added;
                    self.prefetch_next();
                }
                self.toast(crate::tr!("status-playing-next"));
            }
            Action::QueueClear => {
                if let Some(saved) = self.queue.clear() {
                    self.toast_undo(crate::tr!("status-cleared-queue"), Undo::Queue(saved));
                }
            }
            Action::Undo => self.undo(),
            Action::QueueInsert { gap, track } => {
                // Dropped where the host wants it: As added, so By listener doesn't move it.
                self.jam.order = super::jam::Order::Added;
                let entry = super::jam::host_entry(self, track, false);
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
                // Its song is playing: a video only stays in time with its own audio. A
                // song's music video goes with Video off; Video on leaves a song be.
                if self.show_video == self.current().is_some_and(Track::has_video) {
                    self.play_listed_upload();
                } else if !self.show_video && self.current().is_some_and(|t| t.music_video) && self.play_songs && !self.jam.active() {
                    self.play_song_version();
                }
                // Set here, it speaks for this play too; an earlier switch choice gives way.
                self.video_choice = None;
            }
            // The Song/Video switch, on a song's music video or a music video itself. The
            // choice is for this play only: the setting stays as it was.
            Action::SongVideo(video) => {
                if video == self.current().is_some_and(Track::has_video) {
                    self.play_listed_upload();
                } else if video {
                    self.play_music_video();
                } else {
                    self.play_song_version();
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
                let video = self.playing_as().and(self.current()).cloned();
                // Liked again while its unlike waits: both come back as they were.
                if like && [Some(&heard), video.as_ref()].into_iter().flatten().any(|t| self.unliking_soon(&t.id)) {
                    return self.undo();
                }
                match video.filter(|_| !like) {
                    Some(video) => self.request_unlike(Unlike::Versions(heard, video)),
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
                self.set_liked(std::slice::from_ref(&t), false);
                self.backend.request(Req::Dislike { video_id: t.id, skip_generation });
            }
            Action::RemoveDislike(video_id) => {
                if !self.logged_in { self.toast(crate::tr!("status-sign-in-rate")); return; }
                self.rating(|id| id == video_id);
                self.backend.request(Req::RemoveRating { video_id, was_disliked: true });
            }
            Action::RemoveLike(track) => self.request_unlike(Unlike::Rating(track)),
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
            Action::Download(track) => {
                self.toast(crate::tr!("status-downloading", title = track.title.as_str()));
                // The song version playing for a music video: that video plays the file too.
                let for_video = if self.playing_as().is_some_and(|s| s.id == track.id && !s.has_video()) { self.current_id().map(str::to_owned) } else { None };
                self.backend.request(Req::Download { track, for_video });
            }
            Action::DownloadMany(target, title, tracks) => {
                self.backend.request(Req::DownloadMany { target, title, tracks, confirmed: false, kept: None });
            }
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
                // One song: YouTube Music says which playlists have it, to tick them.
                let ticks = match &tracks[..] {
                    [t] => {
                        self.backend.request(Req::PlaylistsWith(t.id.clone()));
                        super::dialogs::Ticks::new(super::dialogs::Membership::Asking)
                    }
                    _ => super::dialogs::Ticks::new(super::dialogs::Membership::AddOnly),
                };
                self.dialog = Some(Dialog::PickPlaylist { tracks, query: String::new(), ticks });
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
            Action::OpenAddPlaylistByLink => {
                self.dialog = Some(Dialog::AddPlaylistByLink { input: String::new(), save_to_library: self.logged_in });
            }
            Action::OpenAddByLink { playlist_id, playlist_title } => {
                self.dialog = Some(Dialog::AddByLink { playlist_id, playlist_title, input: String::new() });
            }
            Action::ToggleLocalPlaylist(card) => {
                if self.is_local_playlist(&card.target) {
                    self.remove_local_playlist(&card.target);
                    self.toast(crate::tr!("dialog-removed-from-sidebar"));
                } else {
                    if let Target::Playlist(id) = &card.target
                        && id.starts_with("local:")
                        && !self.local_collections.contains_key(id)
                        && let Some(o) = self.opened(id)
                    {
                        let lp = super::LocalPlaylist {
                            id: id.clone(),
                            title: o.c.title.clone(),
                            subtitle: o.c.subtitle.clone(),
                            thumbs: o.c.thumbs.clone(),
                            tracks: o.c.tracks.clone(),
                        };
                        self.local_collections.insert(id.clone(), lp);
                        self.save_local_collections();
                    }
                    self.add_local_playlist(card);
                    self.toast(crate::tr!("dialog-added-to-sidebar"));
                }
            }
            Action::SaveTracksToLibrary { title, video_ids, local_id } => {
                if !self.logged_in {
                    self.save_account_prompt = Some(super::SaveAccountPrompt {
                        title: (!title.is_empty()).then_some(title),
                        shown_at: None,
                    });
                } else if !video_ids.is_empty() {
                    self.saving_local_id = local_id;
                    self.backend.request(Req::CreatePlaylist { title, video_ids });
                }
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
                    SongCredits::Loading
                } else {
                    SongCredits::None
                };
                self.dialog = Some(Dialog::SongInfo { track: t, credits });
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
            Action::DeletePlaylistById { id, title } => {
                self.dialog = Some(Dialog::ConfirmDelete { id, title });
            }
            Action::SaveToLibrary(target, save) => {
                if !self.logged_in {
                    self.toast(crate::tr!("status-sign-in-save"));
                } else {
                    if !save && matches!(&target, Target::Playlist(_)) {
                        self.remove_sidebar_library_card(&target);
                    }
                    self.backend.request(Req::SaveToLibrary { target, save });
                }
            }
            Action::SpeedDial(target, pin) => self.backend.request(Req::SpeedDial { target, pin }),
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
                    self.np_open = open;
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
    fn page_source(&self) -> Option<Target> {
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
            Page::Library(LibTab::Downloads) => Some(match &self.offline_playlist {
                Some(id) => QueueList::Offline(id.clone()),
                None => QueueList::Downloads,
            }),
            _ => self.page_source().as_ref().and_then(QueueList::of),
        }
    }

    /// A click on the song playing, in this page's list, plays it again from here and the
    /// queue becomes this list, rather than pausing it: the queue plays from somewhere else.
    pub(super) fn click_replays(&self) -> bool {
        !super::queue::pauses_in(self.page_queue_list().as_ref(), self.queue_list.as_ref(), self.queue.plays_elsewhere())
    }

    /// `tracks` are all of the playlist on screen that's still coming in: the rest follows.
    fn page_fill(&self, tracks: &[Track]) -> Option<QueueFill> {
        let id = self.page_list().filter(|id| self.receiving(id))?;
        let o = self.opened(id).filter(|o| o.c.tracks.len() == tracks.len())?;
        Some(QueueFill { id: id.to_owned(), load: o.load, ran_out: false })
    }

    fn open_link(&mut self, link: Link, queue: bool) {
        let known = self.link_preview.take().filter(|(l, _)| *l == link).and_then(|(_, song)| song.ok());
        if crate::link::parse(&self.search_text).is_some() {
            self.reset_search();
        }
        // Songs and external links can be queued with Shift+Enter; otherwise the newest link wins.
        let queue = queue && matches!(link, Link::Song { .. } | Link::External { .. });
        if !queue {
            self.link_pending = None;
        }
        match (&link, known) {
            (Link::Page(target), _) => return self.apply(Action::Open(target.clone())),
            (Link::Jam(code), _) => return jam::open_link(self, code.clone()),
            (Link::External { url, platform }, _) => {
                self.link_import = Some(super::LinkImport {
                    platform: platform.name().to_owned(),
                    title: None,
                    done: 0,
                    total: 0,
                    started_at: None,
                });
                self.backend.request(Req::ImportExternal {
                    url: url.clone(),
                    platform: *platform,
                    create_playlist: self.logged_in && !queue,
                    save_to_sidebar: false,
                    queue,
                });
                return;
            }
            (Link::Song { .. }, Some(t)) if queue => return self.apply(Action::Enqueue(t)),
            (Link::Song { list: None, .. }, Some(t)) => return self.play_from_link(&link, |app| app.play_linked(t)),
            (Link::Song { .. }, _) if queue => return self.backend.request(Req::Link { link, to: LinkUse::Queue }),
            (Link::Song { list, .. }, _) => {
                // A whole playlist takes a moment.
                if list.is_some() {
                    self.toast(crate::tr!("status-starting-playback"));
                }
                self.drop_pending_play();
            }
            (Link::Resolve(_), _) => {}
        }
        self.link_pending = Some(link.clone());
        self.backend.request(Req::Link { link, to: LinkUse::Open });
    }

    pub(super) fn is_local_playlist(&self, target: &Target) -> bool {
        self.local_playlists.iter().any(|c| c.target == *target)
    }

    pub(super) fn add_local_playlist(&mut self, card: crate::model::Card) {
        if let Some(existing) = self.local_playlists.iter_mut().find(|c| c.target == card.target) {
            if !card.title.is_empty() {
                existing.title = card.title;
            }
            if !card.subtitle.is_empty() {
                existing.subtitle = card.subtitle;
            }
            if !card.thumbs.is_empty() {
                existing.thumbs = card.thumbs;
            }
        } else {
            self.local_playlists.insert(0, card);
        }
    }

    pub(super) fn remove_local_playlist(&mut self, target: &Target) {
        self.local_playlists.retain(|c| c.target != *target);
        if let Target::Playlist(id) = target
            && id.starts_with("local:")
            && self.local_collections.remove(id).is_some()
        {
            self.save_local_collections();
        }
    }

    /// Optimistically add or update a playlist card at the top of the signed-in sidebar
    /// (right under Liked Music) so it appears immediately without waiting for YouTube's
    /// eventually-consistent library reload.
    pub(super) fn add_sidebar_library_card(&mut self, card: crate::model::Card) {
        self.pending_sidebar_removes.retain(|(t, _)| *t != card.target);
        if let Some((existing, at)) = self.pending_sidebar_adds.iter_mut().find(|(c, _)| c.target == card.target) {
            if !card.title.is_empty() {
                existing.title = card.title.clone();
            }
            if !card.subtitle.is_empty() {
                existing.subtitle = card.subtitle.clone();
            }
            if !card.thumbs.is_empty() {
                existing.thumbs = card.thumbs.clone();
            }
            *at = std::time::Instant::now();
        } else {
            self.pending_sidebar_adds.insert(0, (card.clone(), std::time::Instant::now()));
        }
        let insert_card = |list: &mut Vec<crate::model::Card>, card: &crate::model::Card| {
            if let Some(existing) = list.iter_mut().find(|c| c.target == card.target) {
                if !card.title.is_empty() {
                    existing.title = card.title.clone();
                }
                if !card.subtitle.is_empty() {
                    existing.subtitle = card.subtitle.clone();
                }
                if !card.thumbs.is_empty() {
                    existing.thumbs = card.thumbs.clone();
                }
            } else {
                let pos = usize::from(list.first().is_some_and(|c| matches!(&c.target, Target::Playlist(id) if id == "LM")));
                list.insert(pos, card.clone());
            }
        };
        if let Some(lib) = &mut self.library {
            insert_card(&mut lib.playlists, &card);
        }
        if let Some(cache) = &mut self.sidebar_cache {
            insert_card(cache, &card);
        }
    }

    /// Optimistically remove a playlist card from the signed-in sidebar so removal feels instant
    /// and stale library reloads don't bring it back while YouTube catches up.
    pub(super) fn remove_sidebar_library_card(&mut self, target: &Target) {
        self.pending_sidebar_adds.retain(|(c, _)| c.target != *target);
        self.pending_sidebar_removes.retain(|(t, _)| t != target);
        self.pending_sidebar_removes.push((target.clone(), std::time::Instant::now()));
        if let Some(lib) = &mut self.library {
            lib.playlists.retain(|c| c.target != *target);
        }
        if let Some(cache) = &mut self.sidebar_cache {
            cache.retain(|c| c.target != *target);
        }
    }

    /// Refresh a locally bookmarked or optimistically added playlist/album card with its real title, subtitle, and cover once loaded.
    pub(super) fn sync_local_playlist(&mut self, c: &crate::backend::Collection) {
        let target = if c.is_album { Target::Album(c.id.clone()) } else { Target::Playlist(c.id.clone()) };
        let sync = |card: &mut crate::model::Card| {
            if !c.title.is_empty() {
                card.title = c.title.clone();
            }
            if !c.subtitle.is_empty() {
                card.subtitle = c.subtitle.clone();
            }
            if !c.thumbs.is_empty() {
                card.thumbs = c.thumbs.clone();
            }
        };
        if let Some(card) = self.local_playlists.iter_mut().find(|card| card.target == target) {
            sync(card);
        }
        if let Some((card, _)) = self.pending_sidebar_adds.iter_mut().find(|(card, _)| card.target == target) {
            sync(card);
            let updated = card.clone();
            if let Some(lib) = &mut self.library
                && let Some(slot) = lib.playlists.iter_mut().find(|x| x.target == target)
            {
                *slot = updated.clone();
            }
            if let Some(cache) = &mut self.sidebar_cache
                && let Some(slot) = cache.iter_mut().find(|x| x.target == target)
            {
                *slot = updated;
            }
        }
    }

    /// Open a playlist/album target and save it to library (when signed in and requested) or bookmark it locally.
    pub(super) fn bookmark_collection_target(&mut self, target: Target, save_to_library: bool) {
        let fallback_title = match &target {
            Target::Album(_) => crate::tr!("ui-album").to_owned(),
            Target::Playlist(_) => crate::tr!("nav-playlists").to_owned(),
            _ => return,
        };
        let can_cloud_save = match &target {
            Target::Playlist(id) => !id.starts_with("RD") || id.starts_with("RDCLAK5uy_"),
            Target::Album(_) => true,
            _ => false,
        };
        if self.logged_in && save_to_library && can_cloud_save {
            match &target {
                Target::Playlist(id) => {
                    self.add_sidebar_library_card(crate::model::Card {
                        title: fallback_title,
                        subtitle: String::new(),
                        thumbs: Vec::new(),
                        target: target.clone(),
                        round: false,
                        links: Vec::new(),
                        album: None,
                    });
                    self.backend.request(Req::SaveToLibrary { target: Target::Playlist(id.clone()), save: true });
                }
                Target::Album(_) => {
                    // Albums carry their library save_id on the loaded collection.
                    self.pending_save_target = Some(target.clone());
                }
                _ => {}
            }
        } else {
            self.add_local_playlist(crate::model::Card {
                title: fallback_title,
                subtitle: String::new(),
                thumbs: Vec::new(),
                target: target.clone(),
                round: false,
                links: Vec::new(),
                album: None,
            });
            self.toast(crate::tr!("dialog-added-to-sidebar"));
            if !self.logged_in {
                self.save_account_prompt = Some(super::SaveAccountPrompt { title: None, shown_at: None });
            }
        }
        self.apply(Action::Open(target));
    }

    /// Submit a pasted link from the sidebar "Add playlist by link" dialog.
    pub(super) fn submit_playlist_link(&mut self, raw: &str, save_to_library: bool) -> Result<(), String> {
        let Some(link) = crate::link::playlist_from_url(raw) else {
            return Err(crate::tr!("link-not-addable").to_owned());
        };
        match link {
            Link::External { url, platform } => {
                self.link_import = Some(super::LinkImport {
                    platform: platform.name().to_owned(),
                    title: None,
                    done: 0,
                    total: 0,
                    started_at: None,
                });
                let create_playlist = self.logged_in && save_to_library;
                self.backend.request(Req::ImportExternal {
                    url,
                    platform,
                    create_playlist,
                    save_to_sidebar: true,
                    queue: false,
                });
                Ok(())
            }
            Link::Page(target @ (Target::Playlist(_) | Target::Album(_))) => {
                self.bookmark_collection_target(target, save_to_library);
                Ok(())
            }
            resolved @ Link::Resolve(_) => {
                self.pending_link_bookmark = Some((resolved.clone(), save_to_library));
                self.link_pending = Some(resolved.clone());
                self.backend.request(Req::Link { link: resolved, to: LinkUse::Open });
                Ok(())
            }
            _ => Err(crate::tr!("link-not-addable").to_owned()),
        }
    }

    /// Submit a pasted song, playlist, album, or external link from an owned playlist's "Add by link" dialog.
    pub(super) fn submit_add_by_link(&mut self, playlist_id: String, raw: &str) -> Result<(), String> {
        // If a watch URL carries a `list=` parameter (e.g. `watch?v=...&list=RD...` or `PL...`),
        // add the playlist/mix it names; otherwise parse the single song or external link.
        let link = match crate::link::parse(raw) {
            Some(Link::Song { .. }) if raw.contains("list=") => crate::link::playlist_from_url(raw),
            other => other,
        };
        let Some(link) = link else {
            return Err(crate::tr!("link-not-addable").to_owned());
        };
        match link {
            Link::Song { .. }
            | Link::Page(Target::Playlist(_) | Target::Album(_))
            | Link::Resolve(_)
            | Link::External { .. } => {
                let platform = match &link {
                    Link::External { platform, .. } => platform.name().to_owned(),
                    _ => "YouTube".to_owned(),
                };
                self.link_import = Some(super::LinkImport {
                    platform,
                    title: None,
                    done: 0,
                    total: 0,
                    started_at: None,
                });
                self.backend.request(Req::AddLinkToPlaylist { playlist_id, link });
                Ok(())
            }
            _ => Err(crate::tr!("link-not-addable").to_owned()),
        }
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

    /// An album's or playlist's songs after the current one (`next`), in their order, or at
    /// the end of the queue. Nothing playing, they start.
    pub(super) fn queue_tracks(&mut self, tracks: Vec<Track>, next: bool) {
        let hidden = self.hide_explicit;
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| !(hidden && t.explicit)).collect();
        if tracks.is_empty() {
            return;
        }
        // In a jam, the first is the host's Play next, as a song's is: By listener keeps it next.
        let entries: Vec<_> = tracks.into_iter().enumerate().map(|(i, t)| jam::host_entry(self, t, next && i == 0)).collect();
        let start = self.queue.add_many(entries, next);
        jam::reorder(self);
        self.toast(if next { crate::tr!("status-playing-next") } else { crate::tr!("status-added-queue") });
        if start {
            self.play_current();
        } else if next {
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
        // In a text box, Ctrl+arrows move the cursor by words (and lines) instead; on a
        // focused button or slider they still skip and change the volume.
        let editing = ctx.text_edit_focused();
        let i = ctx.input(|i| {
            // Once per press, and not with Ctrl+F and the like, which mean something else.
            let k = |key: egui::Key| {
                !typing
                    && i.events.iter().any(|e| matches!(e, egui::Event::Key { key: which, pressed: true, repeat: false, modifiers, .. } if *which == key &&!modifiers.ctrl && !modifiers.alt && !modifiers.command))
            };
            let ctrl = |key| !editing && i.modifiers.ctrl && i.key_pressed(key);
            let shift = |key| k(key) && i.modifiers.shift;
            (
                k(egui::Key::Space),
                (!backup_prompt_open && i.pointer.button_pressed(egui::PointerButton::Extra1))
                    || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft)),
                (!backup_prompt_open && i.pointer.button_pressed(egui::PointerButton::Extra2))
                    || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight)),
                ctrl(egui::Key::ArrowRight) || shift(egui::Key::N),
                ctrl(egui::Key::ArrowLeft) || shift(egui::Key::P),
                k(egui::Key::L),
                k(egui::Key::Q),
                k(egui::Key::Plus),
                k(egui::Key::F) || k(egui::Key::F11),
                i.key_pressed(egui::Key::Escape),
                ctrl(egui::Key::ArrowUp),
                ctrl(egui::Key::ArrowDown),
                // Once per press: holding it doesn't flip back and forth.
                i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::M, pressed: true, repeat: false, modifiers, .. } if modifiers.ctrl)),
                // Once per press too: holding it doesn't fire a request every repeat.
                i.events.iter().any(|e| {
                    matches!(e, egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. }
                        if !editing && (*key == egui::Key::F5 || (*key == egui::Key::R && modifiers.ctrl)))
                }),
                // Quits for real, with Close to tray on too: GNOME has no tray to quit from (#143).
                i.modifiers.command && i.key_pressed(egui::Key::Q),
                // The toast's Undo. With Shift it would be redo, which there isn't.
                !editing && i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
            )
        });
        let (space, back, fwd, next, prev, lyr, queue, like, full, esc, vol_up, vol_down, mini, refresh, quit, undo) = i;
        // ← and → seek, unless something on screen has them: a focused widget moves the
        // focus with them (or its cursor, in a text box), and a menu, a dialog or the
        // palette is in front of the player.
        let covered = self.palette.is_open() || modal_open;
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

    /// Now playing on its lyrics, or, on them already, on its art (L and the lyrics button).
    /// It stays open, as for Q, so full screen stays too.
    pub(super) fn toggle_lyrics(&mut self) {
        if self.current().is_none() {
            return;
        }
        // Not on for a song without lyrics: now playing shows its artwork instead.
        if self.np_open && self.np_tab == NpTab::Lyrics && !self.no_lyrics() {
            self.np_tab = NpTab::Art;
        } else {
            (self.np_open, self.np_tab) = (true, NpTab::Lyrics);
        }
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
        if self.np_open { self.np_tab == NpTab::UpNext } else { self.queue_open }
    }

    pub(super) fn toggle_queue(&mut self) {
        if self.np_open {
            self.np_tab = if self.queue_shown() { NpTab::Art } else { NpTab::UpNext };
        } else {
            self.queue_open = !self.queue_open;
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

/// Whether a link to it opens for others: an uploaded album's or artist's page opens
/// only for the account that uploaded it.
pub(super) fn shareable(target: &Target) -> bool {
    !matches!(target, Target::Album(id) | Target::Artist(id) if crate::ytm::uploaded(id))
        && !matches!(target, Target::Playlist(id) if id.starts_with("local:"))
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
        assert!(shareable(&Target::Artist("UC123".into())));
        assert!(shareable(&Target::Album("MPRE123".into())));
    }
}
