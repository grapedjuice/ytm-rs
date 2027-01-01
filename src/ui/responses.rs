//! What the backend answers, applied to the app.

use std::collections::HashSet;
use std::time::Duration;

use souvlaki::MediaControlEvent;

use crate::audio::{AudioCmd, AudioEvent};
use crate::backend::{LinkTo, LinkUse, PlaylistChange, Req, Resp, SearchSection};
use crate::link::Link;
use crate::media::ForWindow;
use crate::model::{ShelfKind, Target, Track};
use crate::ytm::{HomePage, Scope};

use crate::remote::{Cmd, RepeatMode};

use super::dialogs::DownloadConfirmation;
use super::history_pages::HistoryPages;
use super::playback::strip_not_interested;
use super::{Action, App, Dialog, HISTORY_LIST, HistoryState, HomeState, LibTab, ListenAgainState, Page, PlayingAs, Repeat, Sleep, SongCredits, dev_var};

fn complete_lyrics_request(ask: &mut super::lyrics_ask::LyricsAsk, response: &Resp) {
    if let Resp::Lyrics { video_id, .. } = response {
        ask.got(video_id);
    }
}

fn lyric_response_is_current(playing_id: Option<&str>, video_id: &str, edit_is_current: bool) -> bool {
    playing_id == Some(video_id) && edit_is_current
}

impl App {
    pub(super) fn pump(&mut self, ctx: &egui::Context, now: f64) {
        let cover = self.media_cover.lock().unwrap().take();
        // The listed track's art.
        if let Some((id, file)) = cover
            && !crate::covers::hidden()
            && self.current().is_some_and(|t| t.id == id)
            && let Some(m) = &mut self.media
        {
            m.set_cover(&file);
        }
        while let Ok(r) = self.ch.resp_rx.try_recv() {
            self.on_resp(r, now);
        }
        while let Ok(ev) = self.ch.audio_rx.try_recv() {
            match ev {
                AudioEvent::Started { generation } => self.queue.confirm_playback(generation),
                AudioEvent::Finished { generation } if generation == self.generation && self.jam.guest() => self.listening.end(crate::history::End::Done),
                AudioEvent::Finished { generation } if generation == self.generation && self.sleep == Some(Sleep::SongEnd) => {
                    self.left_at_end();
                    self.sleep_at_song_end();
                }
                // A-B repeat comes before the next song: a song that ran out (or began
                // fading out) inside its loop goes back to the loop's start.
                AudioEvent::Finished { generation } if generation == self.generation && self.ab_stretch().is_some() => {
                    if let Some((start, _)) = self.ab_stretch() {
                        self.loop_sought = Some(std::time::Instant::now());
                        self.play_current_at(Duration::from_secs_f64(start), false);
                    }
                }
                AudioEvent::Finished { generation } if generation == self.generation => {
                    self.left_at_end();
                    if self.repeats_one() {
                        self.play_current();
                    } else {
                        let before = self.generation;
                        self.go_on();
                        // Nothing started (the last song, or only hidden ones after it).
                        if self.generation == before {
                            self.park_at_start();
                        }
                        // The last song ran out: radio's next songs carry on when they come.
                        self.ended = self.queue.at_end_past(&self.hiding) && !self.buffering;
                        if self.ended {
                            self.top_up();
                        }
                    }
                }
                AudioEvent::Finished { .. } => {}
                // Crossfade into the next song, or into the song again on Repeat one; the
                // end of the queue waits for the end.
                // With the sleep timer set to the song's end, it plays out instead (`Finished`).
                // Looping a stretch, `keep_looping` goes back at its end: a song whose music
                // ends before its length asks for the next one before that end (and asks
                // again after the seek back). Missed, `Finished` goes back.
                AudioEvent::Ending { generation } if generation == self.generation && !self.jam.guest() && self.sleep != Some(Sleep::SongEnd) && self.ab_stretch().is_some() => {}
                AudioEvent::Ending { generation } if generation == self.generation && !self.jam.guest() && self.sleep != Some(Sleep::SongEnd) => {
                    self.handoff = true;
                    self.go_on_from_end();
                    self.handoff = false;
                }
                AudioEvent::Ending { .. } => {}
                AudioEvent::PrepareNext { generation } => self.stage_next(generation),
                AudioEvent::GaplessAdvanced { generation } => self.on_gapless_advanced(generation),
                // Once it waits for Play (`resume_at`), a seek that fails late doesn't move it.
                AudioEvent::Interrupted { generation, at, seek, failure } if generation == self.generation && self.resume_at.is_none() => {
                    self.recover(self.audio.status.sought_since(seek).unwrap_or(at), failure)
                }
                AudioEvent::Interrupted { .. } => {}
                AudioEvent::Error(e) => self.toast(e),
            }
        }
        while let Ok(ev) = self.ch.media_rx.try_recv() {
            let ev = match ev {
                ForWindow::Event(ev) => ev,
                ForWindow::Paused => {
                    // The player holds back only what it had (`App::pause`).
                    if self.buffering {
                        self.pause();
                    } else {
                        self.stop_waiting();
                    }
                    continue;
                }
                ForWindow::Resumed => {
                    if !self.wait_again() && self.resume_at.is_some() && !self.waiting() {
                        self.toggle();
                    }
                    continue;
                }
            };
            match ev {
                MediaControlEvent::Play | MediaControlEvent::Pause if self.jam.guest() => self.toggle(),
                MediaControlEvent::Play | MediaControlEvent::Pause | MediaControlEvent::Stop if self.phone_plays() => self.phone_from_outside(&ev),
                MediaControlEvent::Play if self.resume_at.is_some() => self.toggle(),
                MediaControlEvent::Play => {
                    if !self.wait_again() {
                        self.audio.send(AudioCmd::Resume);
                    }
                }
                MediaControlEvent::Pause | MediaControlEvent::Stop => self.pause(),
                MediaControlEvent::Toggle => self.toggle(),
                MediaControlEvent::Next => self.next(),
                MediaControlEvent::Previous => self.prev(),
                // The window from the OS's media controls (KDE's, say; GNOME's use the .desktop file).
                MediaControlEvent::Raise => self.show_window(ctx),
                MediaControlEvent::Quit => self.quit(ctx),
                // As the Shuffle and Repeat buttons do (a jam guest can't shuffle); either
                // way the widget hears back what the app has now.
                MediaControlEvent::SetShuffle(on) => {
                    if on != self.queue.shuffled() {
                        self.toggle_shuffle();
                    }
                    if let Some(m) = &mut self.media {
                        m.resend_shuffle();
                    }
                }
                MediaControlEvent::SetLoopStatus(status) => {
                    self.queue.repeat = crate::media::repeat_from_os(status);
                    if let Some(m) = &mut self.media {
                        m.resend_repeat();
                    }
                }
                // Seeks go the way the seek bar's do: to the host in a jam, to the start
                // point of a song not loaded yet, and none without a length to keep them in.
                ev => {
                    if self.is_live() {
                        continue;
                    }
                    let len = self.audio.status.duration().or(self.current().and_then(|t| t.duration).filter(|&d| d > 0).map(|d| Duration::from_secs(d as u64)));
                    if let Some(len) = len
                        && let Some(at) = crate::media::seek_target(&ev, self.audio.status.position(), len)
                    {
                        self.apply(Action::Seek(at.as_secs_f32()));
                    }
                }
            }
        }
        for (cmd, reply) in self.remote.drain() {
            self.on_remote(cmd, reply);
        }
        self.on_phones();
        // Playing here (not at a jam host's position): where it's left is noted.
        if self.left_from.is_none() && !self.jam.guest() && !self.phone_plays() && self.audio.status.started(self.generation) {
            self.left_from = self.current().map(|t| t.id.clone());
        }
        if self.buffering && !self.phone_plays() && self.audio.status.started(self.generation) {
            self.buffering = false;
            self.skip_streak = 0;
            self.prefetch_next();
            // Dev hook: YTM_SEEK=<secs> jumps into the first track once it starts.
            if self.generation == 1 {
                if let Some(s) = std::env::var("YTM_SEEK").ok().and_then(|v| v.parse::<f32>().ok()) {
                    self.audio.send(AudioCmd::Seek(Duration::from_secs_f32(s)));
                }
                // YTM_SEEK_LATER=<secs>@<delay> seeks again that many seconds later.
                if let Some((s, d)) = dev_var("YTM_SEEK_LATER").and_then(|v| v.split_once('@')).and_then(|(s, d)| Some((s.parse::<f32>().ok()?, d.parse::<f32>().ok()?))) {
                    let audio = self.audio.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs_f32(d));
                        audio.send(AudioCmd::Seek(Duration::from_secs_f32(s)));
                    });
                }
            }
        }
        // Sorted playlists load again when it's time, for their new order. One whose load
        // ended without its first page (it failed) stops waiting, so Sort comes back.
        let mut due = Vec::new();
        let lists = &self.lists;
        self.sorting.retain(|id, w| {
            if w.take_due(now) {
                due.push(id.clone());
                return true;
            }
            !w.awaiting() || lists.loading(id) || lists.moving(id)
        });
        for id in due {
            self.load_list(&id, false, true);
        }
        if self.suggest_due.is_some_and(|d| now >= d) {
            self.suggest_due = None;
            let q = self.search_text.trim().to_owned();
            match crate::link::parse(&q) {
                // A link isn't searched for: its song shows instead.
                Some(link) => {
                    if matches!(link, Link::Song { .. }) && self.link_preview.as_ref().is_none_or(|(l, song)| *l != link || song.is_err()) {
                        self.backend.request(Req::Link { link, to: LinkUse::Preview });
                    }
                }
                // An empty box shows the recent searches: the account's, or signed out those
                // kept on this computer.
                None if !q.is_empty() || self.logged_in => self.backend.request(Req::Suggest { query: q, round: self.suggest_round }),
                None => {
                    let recent = self.recent_searches.iter().map(|q| crate::ytm::Suggestion { text: q.clone(), forget: Some(q.clone()) });
                    self.suggestions = (q, recent.collect(), Vec::new());
                    // One removed, then searched again, is back to stay.
                    self.forgetting = None;
                    self.suggest_sel = None;
                }
            }
        }
    }

    fn on_remote(&mut self, cmd: Cmd, reply: crate::remote::Reply) {
        match cmd {
            Cmd::Toggle => self.toggle(),
            Cmd::Next => self.next(),
            Cmd::Prev => self.prev(),
            Cmd::VolumeUp => self.nudge_volume(true),
            Cmd::VolumeDown => self.nudge_volume(false),
            Cmd::SetVolume(v) => self.audio.set_volume(v.clamp(0.0, 1.0)),
            Cmd::Like(v) => {
                // Asked for outright: holding the heart is for clicks that might slip.
                if let Some(action) = self.heard_like_action(v.unwrap_or(!self.heard_liked())) {
                    self.apply(action);
                }
            }
            Cmd::Dislike(v) => {
                let Some(track) = self.playing_track().cloned() else { return };
                let disliked = self.heard_disliked();
                let want = v.unwrap_or(!disliked);
                if want && !disliked {
                    self.apply(Action::Dislike(track));
                } else if !want && disliked {
                    self.apply(Action::RemoveDislike(track.id));
                }
            }
            Cmd::Shuffle => self.toggle_shuffle(),
            Cmd::Repeat(mode) => {
                self.queue.repeat = match mode {
                    Some(RepeatMode::Off) => Repeat::Off,
                    Some(RepeatMode::All) => Repeat::All,
                    Some(RepeatMode::One) => Repeat::One,
                    None => self.queue.repeat.next(),
                };
            }
            Cmd::Jump { index, id } => {
                let guest = self.jam.guest();
                match remote_jump(&self.queue.entries, self.queue.index, index, id.as_deref(), guest) {
                    Some(i) => self.apply(Action::QueueJump(i)),
                    None if guest => log::info!("remote: jump ignored, a jam guest can't jump from a remote"),
                    None => {}
                }
            }
            Cmd::Seek(at) => {
                // As the seek bar's: to the host in a jam, kept within the song (its listed
                // length while it loads), and dropped while no length is known.
                let len = self.seek_length();
                if len > 0.0 {
                    self.apply(Action::Seek(at.as_secs_f32().min(len)));
                }
            }
            Cmd::Enqueue { id, next } => {
                let link = Link::Song { id, list: None, start: None };
                let to = if next { LinkUse::PlayNext } else { LinkUse::Queue };
                self.backend.request(Req::Link { link, to });
            }
            Cmd::Remove { index, id } => {
                if remote_jump(&self.queue.entries, self.queue.index, index, id.as_deref(), self.jam.guest()).is_some() {
                    self.apply(Action::QueueRemove(index));
                }
            }
            Cmd::Move { from, to, id } => {
                if self.phone_plays() {
                    if let Some(e) = self.queue.entries.get(from).filter(|e| to < self.queue.entries.len() && id.as_deref().is_none_or(|id| id == e.track.id)) {
                        let id = e.track.id.clone();
                        self.apply(Action::QueueMove { from, gap: remote_move_gap(from, to), id, entry: None });
                    }
                } else if remote_move(&mut self.queue, from, to, id.as_deref(), self.jam.guest()) {
                    // The host's own order, which By listener would undo.
                    self.jam.order = super::jam::Order::Added;
                    self.prefetch_next();
                }
            }
            Cmd::GetPlaylists => {
                let (playlists, error) = if !self.remote_playlists_enabled {
                    (Vec::new(), Some("playlist access is disabled"))
                } else if !self.logged_in {
                    (Vec::new(), Some("not signed in"))
                } else if self.library.is_none() {
                    (Vec::new(), Some("playlists not loaded yet"))
                } else {
                    let list = self
                        .playlists_to_add_to("")
                        .into_iter()
                        .filter_map(|c| match c.target {
                            Target::Playlist(id) => Some(crate::remote::PlaylistItem { id, title: c.title }),
                            _ => None,
                        })
                        .collect();
                    (list, None)
                };
                reply.send(crate::remote::playlists_json(&playlists, error));
            }
            Cmd::AddToPlaylist { playlist_id, video_id } => {
                // (A song that only exists on a paired phone has no id.)
                let resolved_video = video_id.or_else(|| self.playing_track().map(|t| t.id.clone()).filter(|id| !id.is_empty()));
                let video_for_err = resolved_video.as_deref().unwrap_or("");
                if !self.remote_playlists_enabled {
                    reply.send(crate::remote::playlist_result_json(crate::remote::PlaylistStatus::Error, &playlist_id, video_for_err, Some("playlist access is disabled")));
                    return;
                }
                if !self.logged_in {
                    reply.send(crate::remote::playlist_result_json(crate::remote::PlaylistStatus::Error, &playlist_id, video_for_err, Some("not signed in")));
                    return;
                }
                let Some(video_id) = resolved_video else {
                    reply.send(crate::remote::playlist_result_json(crate::remote::PlaylistStatus::Error, &playlist_id, "", Some("nothing playing")));
                    return;
                };
                if self.library.is_none() {
                    reply.send(crate::remote::playlist_result_json(crate::remote::PlaylistStatus::Error, &playlist_id, &video_id, Some("playlists not loaded yet")));
                    return;
                }
                if !self.playlists_to_add_to("").iter().any(|c| matches!(&c.target, Target::Playlist(p) if p == &playlist_id)) {
                    reply.send(crate::remote::playlist_result_json(crate::remote::PlaylistStatus::Error, &playlist_id, &video_id, Some("playlist not found")));
                    return;
                }
                self.backend.request(Req::RemoteAddToPlaylist { playlist_id, video_id, reply });
            }
            // `sync_remote` sends them while a client wants them.
            Cmd::Lyrics(_) => {}
        }
    }

    fn on_resp(&mut self, r: Resp, now: f64) {
        complete_lyrics_request(&mut self.lyrics_ask, &r);
        match r {
            // Parsed before Show music videos on Home changed: it would bring back what the
            // switch took away (or the other way round), and be cached under the new setting.
            Resp::Home(page) if home_is_stale(&page, self.home_videos) => {}
            Resp::HomeMore(page) if home_is_stale(&page, self.home_videos) => {
                if let Some(h) = &mut self.home {
                    h.loading_more = None;
                }
            }
            Resp::Home(page) => self.on_home(page),
            Resp::HomeMore(page) => {
                if let Some(h) = &mut self.home {
                    h.shelves.extend(page.shelves);
                    strip_not_interested(&mut h.shelves, &self.not_interested.gone);
                    h.continuation = page.continuation;
                    h.loading_more = None;
                }
            }
            // Not one asked for before another country was picked.
            Resp::Explore(e) if e.asked != self.charts_country => {}
            Resp::Explore(e) => {
                self.explore = Some(e);
                self.loading = false;
            }
            Resp::Mood(m) => {
                if self.page == Page::Mood(m.params.clone()) {
                    self.loading = false;
                }
                self.mood = Some(m);
            }
            Resp::VideoStream { video_id, max_height, stream } => {
                // Not one asked for before the quality changed.
                if let Some((id, player, _)) = &mut self.video
                    && *id == video_id
                    && max_height == self.video_quality
                {
                    let none = stream.is_none();
                    if let Some(s) = stream.as_ref().filter(|s| s.width > 0 && s.height > 0) {
                        self.video_size = Some((video_id.clone(), egui::vec2(s.width as f32, s.height as f32)));
                    }
                    *player = stream.map(|s| {
                        let refresh = self.backend.video_refresher(video_id, max_height, s.made_for.clone());
                        crate::video::Player::start(s, self.audio.status.clone(), refresh, self.backend.visionos_hls_flag())
                    });
                    if none {
                        // Not the picture from before a change of quality, frozen.
                        self.video_frame = None;
                        self.toast(crate::tr!("status-video-unavailable"));
                    }
                }
            }
            Resp::Canvas { video_id, clip } => {
                if let Some(c) = self.cover_clip.as_mut().filter(|c| c.id == video_id) {
                    c.player = clip.clone().map(|url| crate::video::Loop::start(url, self.backend.http(), c.px));
                    c.url = clip;
                }
            }
            Resp::SongAlbum { video_id, album } => {
                if self.queue.name_album(&video_id, &album) && self.current_id() == Some(video_id.as_str()) {
                    // What shows the song follows: the media controls here, Discord at its
                    // next sync, and the animated cover, not looked for without an album.
                    if let Some(shown) = self.playing_track().cloned() {
                        self.show_in_media(&shown);
                    }
                    self.cover_clip.take_if(|c| c.id == video_id && c.url.is_none());
                }
            }
            // Asked for before Personalized search results was switched: the one asked for
            // since then is the one to show (`set_personal_search`).
            Resp::Search(r) if other_order(r.personal, self.logged_in.then_some(self.personal_search)) => {}
            Resp::Search(r) => {
                if self.smoke.as_ref() == Some(&r.query) {
                    self.smoke = None;
                    if !r.tracks.is_empty() {
                        log::info!("smoke: playing {}", r.tracks[0].title);
                        self.play_list(r.tracks.clone(), 0);
                    }
                }
                self.search = Some(r);
                // The Library or Uploads tab shown may still wait for its own answer.
                let tab_waits = matches!(&self.page, Page::Search(q) if self.scope_for(q) != Scope::Everywhere
                    && super::pages::shown_results(&self.search, &self.scoped, q, self.scope_for(q)).is_none());
                if !tab_waits {
                    self.loading = false;
                }
            }
            // Kept while its search is the page shown.
            Resp::SearchIn(r) if self.page == Page::Search(r.query.clone()) => {
                if self.scope_for(&r.query) == r.scope {
                    self.loading = false;
                }
                self.scoped.retain(|s| s.scope != r.scope);
                self.scoped.push(r);
            }
            Resp::SearchIn(_) => {}
            Resp::SearchMore { query, scope, section, token, tracks, continuation } => {
                self.more_search(query, scope, section, token, tracks, continuation);
            }
            Resp::SearchForgotten => {
                // Replies dropped meanwhile left the list behind what's typed: ask again.
                self.forgets_pending = self.forgets_pending.saturating_sub(1);
                if self.forgets_pending == 0 {
                    self.suggest_due = Some(now);
                }
            }
            Resp::SpeedDialChanged { pinned } => {
                self.toast(if pinned { crate::tr!("status-speed-dial-pinned") } else { crate::tr!("status-speed-dial-unpinned") });
                // The shelf is YouTube Music's to fill: ask for it again so a pinned item
                // shows where it now belongs, and one unpinned that isn't played anymore goes.
                if self.page == Page::Home && !self.home_mood {
                    self.request_home(None);
                } else {
                    // Picked up by the next visit to Home.
                    self.home_stale = true;
                }
            }
            // Its error shows by itself.
            Resp::NotInterested { target, ok: false } => self.not_interested.finish(&target, false),
            Resp::NotInterested { target, ok: true } => {
                self.not_interested.finish(&target, true);
                // Taken out here: asking for Home again would shuffle the page.
                if let Some(h) = &mut self.home {
                    strip_not_interested(&mut h.shelves, &self.not_interested.gone);
                }
                super::HomeCache::take_out(self.backend.data_dir(), &target);
                self.toast(crate::tr!("status-not-interested"));
            }
            Resp::Suggest { query, round, terms, mut hits } => {
                if round == self.suggest_round && self.search_text.trim() == query {
                    // Explicit songs stay out while those are hidden. (Episodes come only
                    // with podcasts shown: see `ytm::suggestions`.)
                    hits.retain(|c| !matches!(&c.target, Target::Song(t) if (self.hide_explicit && t.explicit) || self.hiding.by_artist(t)));
                    self.suggestions = (query, terms, hits);
                    self.suggest_sel = None;
                }
            }
            Resp::Collection { load, c, more } => {
                // Picked rows go by number: they only stand while the rows stay where they are.
                let id = c.id.clone();
                let rows = |app: &Self| app.opened(&id).map(|o| o.c.tracks.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
                let before = rows(&*self);
                self.collection_in(load, c, more);
                // A sort waiting for its order, from this load (an older one isn't kept).
                let sorted = self.lists.get(&id).filter(|o| o.load == load).zip(self.sorting.get_mut(&id)).is_some_and(|(o, w)| w.arrived(&o.c.sorts, now));
                if sorted {
                    self.sorting.remove(&id);
                }
                if self.page_list() == Some(id.as_str()) && rows(&*self) != before {
                    self.selection.clear();
                }
            }
            Resp::CollectionMore { id, load, tracks, set_ids, more, failed } => {
                self.collection_more(id, load, tracks, set_ids, more, failed);
            }
            Resp::Artist(mut a) => {
                // A slow answer for an artist left meanwhile doesn't replace the one on screen.
                if matches!(&self.page, Page::Artist(id) if *id != a.id) {
                    return;
                }
                if self.page == Page::Artist(a.id.clone()) {
                    self.loading = false;
                }
                // Asked for before a subscribe here was answered, it can be from before that.
                if let Some(channel) = &a.channel_id {
                    a.subscribed = self.subscriptions.shown(channel, a.subscribed, a.asked);
                }
                self.artist = Some(a);
            }
            Resp::ArtistReleases { id, asked, shelf, page } => {
                let Some(artist) = self.artist.as_mut().filter(|a| a.id == id && a.asked == asked) else { return };
                if let Some(shelf) = artist.releases.get_mut(shelf) {
                    let link = crate::model::Link { name: artist.name.clone(), id: Some(id) };
                    shelf.finish(page, &link);
                }
            }
            Resp::Library(mut l) => {
                // A half that didn't load keeps what was shown (or last launch's sidebar),
                // rather than emptying it.
                if l.playlists_failed {
                    l.playlists = self.library.as_ref().map(|o| o.playlists.clone()).or_else(|| self.sidebar_cache.clone()).unwrap_or_default();
                }
                if l.albums_failed {
                    l.albums = self.library.as_ref().map(|o| o.albums.clone()).unwrap_or_default();
                }
                if l.artists_failed {
                    l.artists = self.library.as_ref().map(|o| o.artists.clone()).unwrap_or_default();
                }
                // What it says of a playlist edited here lately can be from before that.
                let edited: Vec<String> = l.playlists.iter().filter_map(|c| match &c.target {
                    Target::Playlist(id) if self.lists.edits.pending(id) => Some(id.clone()),
                    _ => None,
                }).collect();
                // One made here that it doesn't list yet stays in.
                super::collections::keep_made(&mut l.playlists, &mut self.made_playlists);
                // One deleted or removed from library here, waiting on its Undo, stays out.
                l.playlists.retain(|c| !matches!(&c.target, Target::Playlist(p) if self.deleting_soon(p) || self.removing_playlist_from_library(p)));
                l.albums.retain(|c| !matches!(&c.target, Target::Album(a) if self.removing_album_from_library(a)));
                super::saved::albums_in(l.albums.iter().filter_map(|c| match &c.target {
                    Target::Album(id) => Some(id.as_str()),
                    _ => None,
                }));
                self.library = Some(l);
                for id in edited {
                    self.sync_card_count(&id);
                }
                self.loading = false;
            }
            Resp::History(page) => {
                let pages = HistoryPages::new(&page.tracks, page.continuation);
                self.history = Some(HistoryState { tracks: page.tracks, pages });
                self.loading = false;
            }
            Resp::HistoryMore { token, tracks, continuation } => {
                self.history_asked.remove(&token);
                let next = continuation.as_deref();
                if let Some(h) = &mut self.history
                    && let Some(new) = h.pages.answer(&token, &tracks, next)
                {
                    h.tracks.extend(new);
                }
                if let Some((load, pages)) = &mut self.history_queue
                    && let Some(new) = pages.answer(&token, &tracks, next)
                {
                    let (load, more) = (*load, pages.more());
                    // Its fill has this load only while the queue is the one started then, whatever
                    // a Shuffle that found nothing to play has put in `queue_list` since.
                    self.fill_queue_with(HISTORY_LIST, load, new.into_iter().map(Into::into).collect(), more, true);
                }
            }
            Resp::ListenAgain { asked, .. } if asked != self.listen_again_asked => {}
            Resp::ListenAgain { params, page, .. } => {
                if self.page == Page::ListenAgain(params.clone()) {
                    self.loading = false;
                }
                self.listen_again = Some(ListenAgainState { params, cards: page.cards, continuation: page.continuation, used: Default::default(), loading_more: false });
            }
            Resp::ListenAgainMore { token, cards, continuation } => {
                let Some(l) = self.listen_again.as_mut() else { return };
                // An answer for a page since refreshed or left isn't this list's.
                if l.continuation.as_deref() != Some(token.as_str()) {
                    return;
                }
                l.loading_more = false;
                l.continuation = continuation.filter(|next| !l.used.contains(next));
                l.cards.extend(cards);
            }
            Resp::UploadDeleted(t) => {
                self.set_uploads(t);
                self.toast(crate::tr!("status-upload-deleted"));
            }
            Resp::Uploads(t) => {
                self.set_uploads(t);
                if self.page == Page::Library(LibTab::Uploads) {
                    self.loading = false;
                }
            }
            Resp::KeptSongs(t) => {
                // The picked rows are by place: not other songs' now.
                if self.selection.page == Some(Page::Library(LibTab::Cached)) && self.cached.as_ref() != Some(&t) {
                    self.selection.clear();
                }
                self.cached = Some(t);
            }
            Resp::PlaylistExported { title, path } => {
                log::info!("exported to {}", path.display());
                let msg = crate::tr!("status-playlist-exported", title = title.as_str());
                match path.parent() {
                    Some(dir) => self.toast_folder(msg, dir.to_owned()),
                    None => self.toast(msg),
                }
            }
            Resp::Downloaded { title, path } => {
                log::info!("downloaded to {}", path.display());
                self.toast(crate::tr!("status-downloaded", title = title.as_str()));
                self.all_downloaded.clear();
                if self.page == Page::Library(LibTab::Downloads) {
                    self.reload_downloads();
                }
            }
            Resp::Deleted { id, title, path } => {
                if let Some(path) = &path {
                    log::info!("deleted {}", path.display());
                    self.toast(crate::tr!("status-deleted", title = title.as_str()));
                }
                self.all_downloaded.clear();
                self.drop_download_row(&id);
            }
            Resp::KeptDeleted(ids) => {
                self.toast(crate::tr!("status-kept-cleaned-up", count = ids.len()));
                self.all_downloaded.clear();
                for id in &ids {
                    self.drop_download_row(id);
                }
            }
            Resp::Downloads(runs) => self.on_download_runs(runs),
            Resp::KeptDownloadChecked(kept) => self.kept_download_checked(kept),
            Resp::ConfirmDownload { target, title, tracks, count, kept } => {
                if kept.as_ref().is_some_and(|k| !self.kept_pending.get(&k.id).is_some_and(|p| p.same(k))) {
                    return;
                }
                self.download_confirmations.push(DownloadConfirmation { target, title, tracks, count, kept: kept.is_some(), manual: kept.is_none() });
            }
            Resp::Uploaded { done, failed } => {
                self.toast(match (done, failed.len()) {
                    (_, 0) => crate::tr!("status-upload-complete", count = done),
                    (0, _) => crate::tr!("status-upload-failed", details = failed.join(", ")),
                    _ => crate::tr!("status-upload-partial", count = done, details = failed.join(", ")),
                });
            }
            Resp::Lyrics { video_id, lyrics, custom, edit } => {
                // A look already on its way when custom lyrics were saved or reset comes
                // back from before: it must not replace what the user picked or reset.
                if lyric_response_is_current(self.playing_id(), &video_id, self.lyric_edits.current(&video_id, edit)) {
                    let available = self.lyric_prefs.available(&lyrics);
                    let shown = self.lyric_prefs.choose(&video_id, &lyrics);
                    let missing: Vec<&str> = self.lyric_prefs.order.iter().filter(|(p, on)| *on && !available.contains(p)).map(|(p, _)| p.key()).collect();
                    log::info!(
                        "lyrics: showing {} ({}/{}); available: {}; no lyrics from: {}",
                        shown.map_or("nothing", |p| p.key()),
                        shown.and_then(|p| available.iter().position(|x| *x == p)).map_or(0, |i| i + 1),
                        available.len(),
                        available.iter().map(|p| p.key()).collect::<Vec<_>>().join(", "),
                        missing.join(", ")
                    );
                    self.lyrics = Some((video_id, lyrics));
                    self.lyrics_custom = custom;
                    self.remote_lyrics = Default::default();
                }
            }
            Resp::LyricsRefresh { video_id, lyrics, edit } => {
                if lyric_response_is_current(self.playing_id(), &video_id, self.lyric_edits.current(&video_id, edit)) {
                    self.lyrics = Some((video_id, lyrics));
                    self.lyrics_custom = false;
                }
            }
            Resp::ManualLyricsSearch { video_id, generation, results } => {
                if let Some(Dialog::ManualLyrics(d)) = &mut self.dialog
                    && d.video_id == video_id
                    && d.generation == generation
                {
                    d.searching = false;
                    d.results = Some(results);
                }
            }
            Resp::CustomLyricsSaved { video_id, lyrics, edit } => {
                // A reset or save made after this one stands.
                if !self.lyric_edits.current(&video_id, edit) {
                    return;
                }
                if self.playing_id() == Some(video_id.as_str()) {
                    self.lyrics = Some((video_id, lyrics));
                    self.lyrics_custom = true;
                    // The old ones may have gone out under this edit while it was being saved.
                    self.remote_lyrics = Default::default();
                    self.lyrics_extras = None;
                    // The picked lyrics may share a source key with what was shown before,
                    // so the ask has to be forgotten for them to be asked for again, and an
                    // answer still on its way for the old ones must not land on these.
                    self.extras_asked = None;
                    self.lyrics_extras_gen += 1;
                    self.lyric_view.reset();
                }
                self.toast(crate::tr!("toast-lyrics-saved"));
            }
            Resp::UnisonCredit { video_id, credits } => {
                if let Some((id, set)) = &mut self.lyrics
                    && *id == video_id
                {
                    for (provider, credit) in credits {
                        if let Some(l) = set.sources.iter_mut().find(|l| l.provider == provider && l.unison.as_ref().is_some_and(|c| c.submitter.is_none())) {
                            l.unison = Some(credit);
                        }
                    }
                }
            }
            Resp::CommentsPage { token, page } => super::comments::on_page(&token, page),
            Resp::Related { generation, epoch, shelves } => {
                self.related.on_page(generation, epoch, self.backend.api().epoch(), shelves);
            }
            Resp::Suggestions { id, generation, epoch, batch } => {
                self.suggested.on_resp(&id, generation, epoch, self.backend.api().epoch(), batch, now);
            }
            Resp::ArtistPicture { id, pic } => {
                self.artist_pics.insert(id, pic);
            }
            Resp::Segments { video_id, segments } => {
                if self.playing_id() == Some(video_id.as_str()) {
                    log::info!("sponsorblock: {} segment(s) for {video_id}", segments.len());
                    self.segments = Some((video_id, segments));
                }
            }
            Resp::Heatmap { video_id, info } => {
                match info {
                    Ok(crate::heatmap::WatchInfo { heatmap, likes }) => {
                        match &heatmap {
                            Some(h) => log::info!("most replayed {video_id}: {:.0} s, peak {:?}", h.secs, h.peak.map(|p| (p * h.secs).round())),
                            None => log::info!("most replayed {video_id}: none"),
                        }
                        self.likes.insert(video_id.clone(), likes);
                        self.heatmaps.insert(video_id, heatmap);
                    }
                    // Asked again the next time it plays.
                    Err(e) => {
                        log::warn!("most replayed {video_id}: {e}");
                        self.heatmaps.remove(&video_id);
                        self.likes.remove(&video_id);
                    }
                }
            }
            Resp::Waveform { video_id, wave } => match wave {
                Ok(wave) => {
                    self.waveforms.insert(video_id, wave);
                }
                Err(e) => log::debug!("waveform {video_id}: {e}"),
            },
            Resp::LyricsExtras { video_id, source, asked_target, target, extras, generation } => {
                // The lyrics may have been picked anew (or reset) while this was on its
                // way, so an answer about the ones shown before is dropped.
                if self.playing_id() == Some(video_id.as_str()) && generation == self.lyrics_extras_gen {
                    self.lyrics_extras = Some(super::LyricsExtras { video_id, source, asked_target, target, extras, generation });
                }
            }
            Resp::Art { key, art } => {
                // Asked for before covers were hidden.
                let art = art.filter(|_| !crate::covers::hidden());
                // An older request's failure doesn't take away a cover already showing.
                let covered = self.art_key.as_deref() == Some(key.as_str()) && !self.art_uncovered;
                if self.current_id() == Some(key.as_str()) && (art.is_some() || !covered) {
                    self.art_uncovered = art.is_none();
                    // No cover: the idle backdrop's colours, not the song before's (#356).
                    let mut art = art.unwrap_or_else(crate::art::idle);
                    crate::art::soften(&mut art, self.look().background.blur_passes.saturating_sub(6));
                    self.mini.cover_changed();
                    self.track_art = Some(art);
                    self.art_key = Some(key);
                    // An animated cover on screen keeps its own colours.
                    self.show_cover_colours(now);
                }
            }
            // Smart shuffle's: only the latest one asked for, while the queue is still
            // shuffled with that song playing. Never autoplay's, which adds to the end.
            Resp::Radio { seed, mut tracks, smart: true, .. } => {
                if self.smart_seed.as_ref() == Some(&seed) {
                    self.smart_seed = None;
                    if self.smart_shuffle && self.current_id() == Some(seed.as_str()) {
                        tracks.retain(|t| !self.hiding.hides(t));
                        self.queue.mix_in_every(tracks, self.smart_shuffle_every as usize);
                    }
                }
            }
            Resp::Radio { seed, mut tracks, chips, mix, related, smart: false, ask } => {
                // A radio asked for since (`start_radio`) replaced this one.
                if self.radio_pending != Some(ask) {
                    return;
                }
                self.radio_pending = None;
                // Autoplay's, and it was turned off meanwhile (#648).
                if !self.autoplay && self.radio_top_up == Some(ask) {
                    return;
                }
                let picked = self.radio_chip.take_if(|(chip, _)| *chip == ask).is_some();
                // For a queue since replaced: the one playing now gets its own.
                if !self.queue.entries.iter().any(|e| e.track.id == seed) || (picked && self.queue.chips.is_empty()) {
                    self.top_up();
                    return;
                }
                tracks.retain(|t| !self.hiding.hides(t));
                // One at a time, a radio's too when it stands in for them: the next song
                // has related songs of its own.
                if self.autoplay_related && self.radio_top_up == Some(ask) {
                    tracks = self.queue.pick_related(tracks).into_iter().collect();
                    // All of them queued or hidden: its radio.
                    if related && tracks.is_empty() {
                        if let Some(t) = self.queue.entries.iter().find(|e| e.track.id == seed).map(|e| e.track.clone()) {
                            self.ask_top_up(t, false);
                        }
                        return;
                    }
                }
                if picked {
                    // Its answer's own chips have All selected, whichever it was.
                    self.queue.take_mix(mix.as_deref(), &seed, &tracks);
                } else {
                    self.queue.chips = chips;
                }
                let had = self.queue.entries.len();
                self.queue.add_radio(&seed, tracks);
                let grew = self.queue.entries.len() > had;
                if std::mem::take(&mut self.ended) && grew {
                    // The track ended while radio was loading: continue now.
                    self.next();
                } else if !self.buffering {
                    self.prefetch_next();
                }
            }
            // Its error is shown already.
            Resp::RadioFailed { ask } => {
                self.radio_pending.take_if(|p| *p == ask);
            }
            Resp::Link { link, to: LinkUse::Preview, found } => {
                if crate::link::parse(&self.search_text).as_ref() == Some(&link) {
                    self.link_preview = match found {
                        Ok(LinkTo::Song(t)) => Some((link, Ok(t))),
                        Ok(_) => None,
                        // Drawn as it is under the search box, not through `toast`.
                        Err(e) => Some((link, Err(super::without_urls(e)))),
                    };
                }
            }
            Resp::Link { found: Ok(LinkTo::Song(t)), to: LinkUse::Queue, .. } => self.apply(Action::Enqueue(t)),
            Resp::Link { found: Ok(LinkTo::Song(t)), to: LinkUse::PlayNext, .. } => self.apply(Action::PlayNext(t)),
            Resp::Link { found: Err(e), to: LinkUse::Queue | LinkUse::PlayNext, .. } => self.toast(e),
            Resp::Link { link, found, .. } => {
                // Unless something else was asked for meanwhile.
                if self.link_pending.take_if(|l| *l == link).is_none() {
                    return;
                }
                match found {
                    Err(e) => self.toast(e),
                    Ok(LinkTo::Page(target)) => self.apply(Action::Open(target)),
                    Ok(LinkTo::Song(t)) => self.play_from_link(&link, |app| app.play_linked(t)),
                    // Someone else's jam takes just the song.
                    Ok(LinkTo::InList(_, mut tracks, i)) if self.jam.guest() => self.play_linked(tracks.swap_remove(i)),
                    Ok(LinkTo::InList(source, tracks, i)) => self.play_from_link(&link, |app| {
                        app.queue_list = super::queue::QueueList::of(&source);
                        app.queue_source = Some(source);
                        app.played_radio = None;
                        app.play_list(tracks, i);
                    }),
                    Ok(LinkTo::Search(q)) => {
                        self.toast(crate::tr!("link-search-instead"));
                        self.apply(Action::Go(Page::Search(q)));
                    }
                    Ok(LinkTo::Transfer(id)) => super::transfer::open_playlist(self, &id),
                }
            }
            // Unless something else was asked to play meanwhile; shuffled as last asked. A Play
            // asked first takes the first answer, and a queue ask after it the next.
            Resp::PlayQueue { target, title, tracks } => {
                if let Some((p, shuffled)) = &self.play_pending
                    && *p == target
                {
                    let shuffled = *shuffled;
                    self.played_title = Some((target.clone(), title));
                    self.queue_list = super::queue::QueueList::of(&target);
                    self.queue_source = Some(target);
                    self.played_radio = None;
                    if shuffled {
                        self.play_shuffled(tracks, None);
                    } else {
                        self.play_list(tracks, 0);
                    }
                } else if let Some(i) = self.queue_pending.iter().position(|(p, _)| *p == target) {
                    let (_, next) = self.queue_pending.remove(i);
                    self.queue_tracks(tracks, next);
                }
            }
            Resp::Liked { video_id, like, other } => {
                self.ratings.invalidate(&video_id);
                if !self.unliking_soon(&video_id) {
                    self.lists.edits.confirm_likes(std::slice::from_ref(&video_id), &[]);
                    if like {
                        self.liked.insert(video_id);
                    }
                }
                self.other_half_unliked(other);
            }
            Resp::Disliked { video_id, skip_generation, ok } => {
                let id = std::slice::from_ref(&video_id);
                if ok {
                    self.ratings.confirm(&video_id, crate::ytm::SongRating::Dislike);
                    self.lists.edits.confirm_likes(id, &[]);
                    if self.rating_settings.dislike_notices {
                        self.toast(crate::tr!("status-disliked"));
                    }
                    let rated = Some(video_id.as_str());
                    if self.rating_settings.skip_disliked
                        && skip_generation == Some(self.generation)
                        && (self.current_id() == rated || self.playing_id() == rated)
                    {
                        self.skip_disliked();
                    }
                } else {
                    // Shown as disliked when asked for: read again.
                    self.ratings.invalidate(&video_id);
                    self.lists.edits.confirm_likes(&[], id);
                    self.request_liked(true);
                    self.toast(crate::tr!("status-dislike-failed"));
                }
            }
            Resp::RatingRemoved { video_id, was_disliked, ok } => {
                if ok {
                    self.ratings.confirm(&video_id, crate::ytm::SongRating::Indifferent);
                    if was_disliked {
                        if self.rating_settings.dislike_notices {
                            self.toast(crate::tr!("status-undisliked"));
                        }
                    } else {
                        self.liked.remove(&video_id);
                        self.lists.edits.forget_like_edit(&video_id);
                        // YouTube Music may list a video like under its matched audio track.
                        self.request_liked(true);
                    }
                } else {
                    // Shown as unrated when asked for: read again.
                    self.ratings.invalidate(&video_id);
                    if !was_disliked {
                        self.lists.edits.confirm_likes(&[], std::slice::from_ref(&video_id));
                        self.request_liked(true);
                    }
                    self.toast(if was_disliked { crate::tr!("status-undislike-failed") } else { crate::tr!("status-unlike-failed") });
                }
            }
            Resp::SongRating { video_id, round, rating } => self.ratings.finish(video_id, round, rating, now),
            Resp::RatingRead { video_id, rating } => self.ratings.read_back(&video_id, rating),
            Resp::QuickPicksMore { seed, tracks } => {
                if let Some(h) = &mut self.home {
                    h.picks_loading = false;
                    if let Some(shelf) = crate::model::quick_picks(&h.shelves, self.locale.hl).map(|i| &mut h.shelves[i])
                        && let ShelfKind::Songs { tracks: picks, .. } = &mut shelf.kind
                        && picks.iter().any(|t| t.id == seed)
                    {
                        h.picks_expanded = true;
                        let mut seen: HashSet<String> = picks.iter().map(|t| t.id.clone()).collect();
                        picks.extend(tracks.into_iter().filter(|t| seen.insert(t.id.clone())).take(24));
                    }
                    strip_not_interested(&mut h.shelves, &self.not_interested.gone);
                }
            }
            Resp::LikeProgress { taken, done, total, like } => {
                for id in &taken {
                    self.ratings.invalidate(id);
                }
                if done == 0 {
                    // A Spotify transfer is adding to Liked Music (maybe paused): this waits for it.
                    self.toast(crate::tr!("status-waiting-transfer"));
                } else if total > 1 && done < total && (like || self.rating_settings.unlike_notices) {
                    let mut note = if like {
                        crate::tr!("status-liking-progress", done = done, total = total)
                    } else {
                        crate::tr!("status-unliking-progress", done = done, total = total)
                    };
                    if self.backend.api().limited() {
                        note.push(' ');
                        note.push_str(crate::tr!("transfer-rate-limited"));
                    }
                    self.toast(note);
                }
            }
            Resp::LikedMany { video_ids, failed, like, others } => {
                for id in &video_ids {
                    self.ratings.invalidate(id);
                }
                self.on_liked_many(video_ids, failed, like);
                self.other_half_unliked(others);
            }
            Resp::PlaylistCreated { id, title, songs } => {
                // In the sidebar and Add to playlist at once: the library asked for below
                // can come back without it.
                let card = crate::model::Card { title, subtitle: String::new(), thumbs: Vec::new(), target: Target::Playlist(id.clone()), round: false, links: Vec::new(), album: None, album_explicit: false };
                self.made_playlists.push((card, std::time::Instant::now()));
                let mut made = std::mem::take(&mut self.made_playlists);
                if let Some(cards) = self.playlist_cards() {
                    super::collections::keep_made(cards, &mut made);
                }
                self.made_playlists = made;
                self.request_library();
                self.toast(match songs {
                    0 => crate::tr!("status-playlist-created").to_owned(),
                    n => crate::tr!("status-new-playlist-tracks", count = n),
                });
                self.go(Page::Playlist(id));
            }
            Resp::PlaylistChanged { id, change } => self.on_playlist_changed(id, change, true),
            Resp::Subscribed { channel_id, on, ok } => {
                // As it now stands, over a reload fetched before the change.
                let now = self.subscriptions.finish(&channel_id, on, ok);
                if let Some(a) = self.artist.as_mut().filter(|a| a.channel_id.as_deref() == Some(&channel_id)) {
                    a.subscribed = now;
                }
                // Library › Artists lists it now (or no longer).
                if ok {
                    self.request_library();
                }
                self.toast(match (ok, on) {
                    (true, true) => crate::tr!("ui-subscribed"),
                    (true, false) => crate::tr!("status-unsubscribed"),
                    (false, true) => crate::tr!("status-subscribe-failed"),
                    (false, false) => crate::tr!("status-unsubscribe-failed"),
                });
            }
            Resp::RemovedFromLibrary { target, result } => {
                if let Target::Song(t) = &target {
                    super::saved::set_removing_song(&t.id, false);
                }
                match result {
                    Ok(id) => match self.library_removal_done(&target) {
                        // Saved again meanwhile: its answer reloads the library.
                        Some(save) => self.backend.request(save),
                        None => self.on_playlist_changed(id, PlaylistChange::RemovedFromLibrary, true),
                    },
                    Err(error) => self.library_removal_failed(&target, error),
                }
            }
            Resp::DeleteFailed { error } => {
                // It's still there: the library lists it again.
                self.request_library();
                self.toast(error);
            }
            Resp::RemoveFailed { id, video_ids, error } => {
                // Its songs are still there: they come back with a reload, and the song's
                // tick in the Add to playlist dialog with them.
                if let Some(Dialog::PickPlaylist { tracks, ticks, .. }) = &mut self.dialog
                    && tracks.first().is_some_and(|t| video_ids.contains(&t.id))
                {
                    ticks.put_back(&id);
                }
                self.removal_failed(&id);
                if self.lists.known(&id) {
                    self.load_list(&id, false, true);
                }
                self.toast(error);
            }
            Resp::AddedToPlaylist { id, video_ids, error: None, done } => {
                self.lists.edits.confirm_add(&id, &video_ids);
                // Done's toast told of it already, and a quick add's names its playlist.
                let quiet = done && self.done_adds.answered(&id, &video_ids);
                let quick = if done { None } else { self.quick_adds.answered(&id, &video_ids) };
                self.on_playlist_changed(id, PlaylistChange::Added, !quiet && quick.is_none());
                if let Some(add) = quick {
                    self.quick_added(add);
                }
            }
            Resp::RemoteAddResult { playlist_id, video_id, status, error, reply } => {
                reply.send(crate::remote::playlist_result_json(status, &playlist_id, &video_id, error.as_deref()));
                if status == crate::remote::PlaylistStatus::Success {
                    if let Some(track) = self
                        .playing_track()
                        .filter(|t| t.id == video_id)
                        .or_else(|| self.queue.entries.iter().find(|e| e.track.id == video_id).map(|e| &e.track))
                        .cloned()
                    {
                        self.lists.added(&playlist_id, std::slice::from_ref(&track));
                        self.sync_card_count(&playlist_id);
                        if self.kept_asking.contains(&playlist_id) && !self.kept_pending.contains_key(&playlist_id) {
                            self.kept_followup.entry(playlist_id.clone()).or_default().push(track);
                        } else {
                            self.download_kept(&playlist_id, std::slice::from_ref(&track));
                        }
                    }
                    self.lists.edits.confirm_add(&playlist_id, std::slice::from_ref(&video_id));
                    self.on_playlist_changed(playlist_id, PlaylistChange::Added, false);
                }
            }
            Resp::AlreadyInPlaylist { id, tracks, done } => {
                let video_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
                let from_done = done && self.done_adds.answered(&id, &video_ids);
                self.already_in_playlist(id, tracks, from_done);
            }
            Resp::PlaylistsWith { video_id, ids } => {
                let ids = ids.map(|mut ids| {
                    self.lists.correct_playlists_with(&video_id, &mut ids);
                    ids.retain(|id| !self.removal_pending(id, &video_id));
                    ids
                });
                if let Some(Dialog::PickPlaylist { tracks, ticks, .. }) = &mut self.dialog
                    && matches!(&tracks[..], [t] if t.id == video_id)
                {
                    ticks.answered(ids);
                }
            }
            Resp::AddedToPlaylist { id, video_ids, error: Some(e), done } => {
                let quick = !done && self.quick_adds.answered(&id, &video_ids).is_some();
                if done {
                    self.done_adds.answered(&id, &video_ids);
                }
                // A playlist saved from someone else takes no songs: not the one to add to.
                // A quick add's took some before, so it stays, whatever went wrong this time.
                if !quick {
                    self.last_add_playlist.refused(&id);
                }
                // Ticked in the Add to playlist dialog: not after all.
                if let Some(Dialog::PickPlaylist { tracks, ticks, .. }) = &mut self.dialog
                    && tracks.iter().any(|t| video_ids.contains(&t.id))
                {
                    ticks.take_out(&id);
                }
                // Shown as added: out again, and a reload makes sure of the rest.
                self.lists.add_failed(&id, &video_ids);
                self.sync_card_count(&id);
                if self.lists.get(&id).is_some() {
                    self.load_list(&id, false, true);
                }
                self.on_error(e, None);
            }
            Resp::PlaylistMoved { id, move_id, ok } => {
                // Not for moves of an account or channel left since.
                if !ok && self.lists.awaiting_move(&id, move_id) {
                    self.toast(crate::tr!("status-playlist-move-failed"));
                }
                if let Some(s) = self.lists.move_answered(&id, move_id, ok) {
                    self.start_load(s);
                }
            }
            Resp::Credits { video_id, credits: found } => {
                if let Some(Dialog::SongInfo { track, credits, .. }) = &mut self.dialog
                    && track.id == video_id
                {
                    *credits = found.map_or(SongCredits::Failed, SongCredits::Loaded);
                }
            }
            Resp::UploadDate { video_id, day } => {
                if let Some(Dialog::SongInfo { track, uploaded, .. }) = &mut self.dialog
                    && track.id == video_id
                {
                    *uploaded = day;
                }
            }
            Resp::SongPlays { video_id, plays } => {
                if let Some(Dialog::SongInfo { track, plays: slot, .. }) = &mut self.dialog
                    && track.id == video_id
                {
                    *slot = plays;
                }
            }
            Resp::Collaboration(c) => {
                if let Some(Dialog::Collaborate { id, info, busy, .. }) = &mut self.dialog
                    && *id == c.playlist_id
                {
                    *info = Some(c);
                    *busy = false;
                }
            }
            Resp::PlayingAs { generation, listed, song } => {
                // For the track it was looked up for: joining a jam swaps the queue without a new play.
                if generation == self.generation
                    && self.current_id() == Some(listed.as_str())
                    && let Some(track) = self.current().cloned()
                {
                    // What plays is known now: SponsorBlock may be asked about it.
                    self.song_lookup = None;
                    let shown = match song {
                        // The song keeps the listed track's album and art when it has none.
                        Some(song) => {
                            let song = Track { album: song.album.or(track.album.clone()), thumbs: if song.thumbs.is_empty() { track.thumbs.clone() } else { song.thumbs }, ..song };
                            self.playing_as = Some(PlayingAs { generation, listed: track.id.clone(), song: song.clone() });
                            song
                        }
                        None => {
                            // Still loading, it starts at the same place in the listed track.
                            self.starting_at = super::playback::shifted(self.starting_at, -self.video_offset());
                            self.playing_as = None;
                            track
                        }
                    };
                    self.show_in_media(&shown);
                    self.refresh_lyrics(shown);
                    // A jam began while it was being looked up: everyone plays the host's upload.
                    if self.jam.active() {
                        self.play_listed_upload();
                    }
                }
            }
            Resp::StagedSong { generation, listed, song } => {
                if let Some(staged) = &mut self.staged
                    && staged.generation == generation
                    && staged.track.id == listed
                {
                    staged.song = Some(song);
                }
            }
            Resp::MusicVideo { song, video } => {
                let found = video.is_some();
                self.music_videos.insert(song.clone(), video);
                // A remembered Video pick may have been waiting for this song's music video:
                // it's swapped in, or fetched ahead in the next song's place.
                if self.current_id() == Some(song.as_str()) {
                    self.play_remembered_video();
                } else if found && self.queue.upcoming().is_some_and(|t| t.id == song && self.video_ahead(t).is_some()) {
                    self.sync_staged();
                    self.prefetch_next();
                }
            }
            Resp::PlayError { generation, msg, offer_backup_at, without_premium } => self.on_play_error(generation, msg, offer_backup_at, without_premium),
            Resp::ServerQueue(q) => self.adopt_server_queue(q),
            Resp::Account { name, photo } => {
                self.account_name = name.or(self.account_name.take());
                self.account_avatar = photo.or(self.account_avatar.take());
            }
            Resp::Channels(c) => self.channels = Some(c),
            Resp::SwitchedChannel { page_id, epoch, error } => {
                let name = self.switching_to.take().unwrap_or_else(|| crate::tr!("status-another-channel").to_owned());
                match error {
                    Some(e) => self.toast(e),
                    None => {
                        // Everything reloads as after signing in, but it's the same sign-in
                        // with the same channels: only which one is used changed.
                        let channels = self.channels.take().map(|c| crate::backend::Channels { current: page_id, epoch, ..c });
                        let asked = self.channels_asked;
                        self.on_resp(Resp::LoggedIn(true), now);
                        (self.channels, self.channels_asked) = (channels, asked);
                        self.toast(crate::tr!("status-switched-channel", name = name.as_str()));
                    }
                }
            }
            Resp::LoggedIn(v) => self.on_logged_in(v, now),
            Resp::Error(e) => self.on_error(e, None),
            Resp::LoadFailed { load, failed } => match *failed {
                Resp::Offline { browsing } => self.on_offline(Some(load), browsing),
                Resp::Error(e) => self.on_error(e, Some(load)),
                other => self.on_resp(other, now),
            },
            // Back: the page that couldn't load loads, as Try again would. Should it still
            // fail, the checks go on as far apart as they'd got.
            Resp::Reachable(true) if self.offline && self.load_failed => {
                let wait = self.online_wait;
                self.refresh();
                self.online_wait = wait;
            }
            Resp::Reachable(_) => {}
            Resp::Offline { browsing } => self.on_offline(None, browsing),
        }
    }

    /// A new Uploads list. Picks are row numbers, so they go when the rows change.
    fn set_uploads(&mut self, t: Vec<Track>) {
        let ids = |t: &[Track]| t.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        if self.selection.page == Some(Page::Library(LibTab::Uploads)) && self.uploads.as_deref().map(ids) != Some(ids(&t)) {
            self.selection.clear();
        }
        self.uploads = Some(t);
    }

    fn on_offline(&mut self, load: Option<u64>, browsing: bool) {
        let on_downloads = self.page == Page::Library(LibTab::Downloads);
        self.end_waits(load, true);
        let played = std::mem::take(&mut self.play_failed);
        if let Some(msg) = super::offline_toast(on_downloads, browsing && !played) {
            self.toast(msg);
        }
    }

    /// A search's next page: only into the results it was asked for, and only if that
    /// section still waits on the same token (a refresh or another query since, it's stale).
    fn more_search(&mut self, query: String, scope: Scope, section: SearchSection, token: String, tracks: Vec<Track>, continuation: Option<String>) {
        let found = match scope {
            Scope::Everywhere => self.search.as_mut().filter(|r| r.query == query),
            _ => self.scoped.iter_mut().find(|r| r.query == query && r.scope == scope),
        };
        let Some(r) = found else { return };
        let (listed, loading, more) = match section {
            SearchSection::Songs => (&mut r.tracks, &mut r.tracks_more_loading, &mut r.tracks_more),
            SearchSection::Videos => (&mut r.videos, &mut r.videos_more_loading, &mut r.videos_more),
            // These arrive whole.
            SearchSection::Artists | SearchSection::Albums | SearchSection::Playlists => return,
        };
        if more.as_deref() != Some(token.as_str()) {
            return;
        }
        *loading = false;
        // A page that points back at itself would be asked for again and again.
        *more = continuation.filter(|next| *next != token);
        // YouTube Music can repeat a row across pages; the list shows each song once.
        let mut seen: HashSet<String> = listed.iter().map(|t| t.id.clone()).collect();
        listed.extend(tracks.into_iter().filter(|t| seen.insert(t.id.clone())));
    }

    /// The home feed, replacing the one shown.
    fn on_home(&mut self, mut page: HomePage) {
        // Until the account menu answers (Req::Account).
        if self.account_avatar.is_none() {
            self.account_avatar = page.shelves.iter().find(|s| s.own).and_then(|s| s.strap_thumb.clone());
        }
        // One asked for before an item was turned down, or that has it all the same.
        strip_not_interested(&mut page.shelves, &self.not_interested.gone);
        let mut chips = page.chips;
        // The feed marks the active mood itself; keep the bar when it doesn't send chips.
        if chips.is_empty() {
            chips = self.home.as_ref().map(|h| h.chips.clone()).unwrap_or_default();
        }
        self.home = Some(HomeState {
            chips,
            shelves: page.shelves,
            continuation: page.continuation,
            loading_more: None,
            picks_loading: false,
            picks_expanded: false,
        });
        self.home_loading = false;
        self.home_stale = false;
        if self.page == Page::Home {
            self.loading = false;
        }
        // Kept for the next launch, unless a mood filters it.
        if let Some(h) = self.home.as_ref().filter(|h| !self.home_mood && !h.shelves.is_empty() && !h.chips.iter().any(|c| c.selected)) {
            let cache = super::HomeCache { logged_in: self.logged_in, hl: self.locale.hl.to_owned(), gl: self.locale.gl.to_owned(), videos: self.home_videos, chips: h.chips.clone(), shelves: h.shelves.clone() };
            super::HomeCache::store(self.backend.data_dir(), Some(cache));
        }
    }

    /// Songs whose likes went along with their other versions': not liked here either.
    fn other_half_unliked(&mut self, ids: impl IntoIterator<Item = String>) {
        for id in ids {
            self.ratings.invalidate(&id);
            self.liked.remove(&id);
            let listed = self.opened(super::LIKED_MUSIC).and_then(|o| o.c.tracks.iter().find(|t| t.id == id).cloned());
            if let Some(t) = listed {
                self.set_liked(&[t], false);
                self.lists.edits.confirm_likes(std::slice::from_ref(&id), &[]);
            }
        }
    }

    /// A deleted song's row goes from Library › Downloads.
    fn drop_download_row(&mut self, id: &str) {
        let Some(list) = &mut self.downloads else { return };
        let Some(i) = list.iter().position(|t| t.id == id) else { return };
        list.remove(i);
        if self.selection.page == Some(Page::Library(LibTab::Downloads)) {
            // Its row goes, so the picks below it move up a row with their songs.
            let shift = |r: usize| match r {
                r if r == i => None,
                r if r > i => Some(r - 1),
                r => Some(r),
            };
            self.selection.rows = self.selection.rows.iter().filter_map(|&r| shift(r)).collect();
            self.selection.anchor = self.selection.anchor.and_then(shift);
            self.selection.focused = self.selection.focused.and_then(shift);
        }
    }

    /// Library › Downloads read whole: every file looked at (disk work, so on a visit,
    /// not as each song lands).
    pub(super) fn read_downloads(&mut self) {
        // Counted first: a song saved meanwhile is taken on again next time, not missed.
        self.downloads_seen = crate::downloads::saves();
        self.downloads = Some(crate::downloads::all());
    }

    /// Library › Downloads takes on the songs saved since it was read, at the top, from
    /// the index (no look at the other files). New files come first, so the picked rows
    /// move: the same songs stay picked.
    fn reload_downloads(&mut self) {
        let Some(old) = self.downloads.take() else { return self.read_downloads() };
        let (seen, mut new) = crate::downloads::saved_since(self.downloads_seen);
        self.downloads_seen = seen;
        if new.is_empty() {
            self.downloads = Some(old);
            return;
        }
        let fresh: HashSet<String> = new.iter().map(|t| t.id.clone()).collect();
        new.extend(old.iter().filter(|t| !fresh.contains(&t.id)).cloned());
        if self.selection.page == Some(Page::Library(LibTab::Downloads)) {
            let id = |i: usize| old.get(i).map(|t| t.id.as_str());
            let at = |id: &str| new.iter().position(|t| t.id == id);
            let picked: HashSet<&str> = self.selection.rows.iter().filter_map(|&i| id(i)).collect();
            self.selection.rows = new.iter().enumerate().filter(|(_, t)| picked.contains(t.id.as_str())).map(|(i, _)| i).collect();
            self.selection.anchor = self.selection.anchor.and_then(id).and_then(at);
            self.selection.focused = self.selection.focused.and_then(id).and_then(at);
        }
        self.downloads = Some(new);
    }

    /// Downloads of albums, playlists and selections moved on. One toast as each starts
    /// and one as it ends, not one per song: their pages and Library › Downloads show
    /// how far they are.
    fn on_download_runs(&mut self, runs: Vec<crate::backend::DownloadRun>) {
        let mut notes = Vec::new();
        for r in &runs {
            if r.finished() {
                // A playlist kept downloaded catching up says so when it saved songs or one
                // failed for the first time, not each time it tries the same few again.
                if r.quiet {
                    let mut news = r.saved > 0;
                    for id in &r.failed_ids {
                        news |= self.kept_failed.insert(id.clone());
                    }
                    if !news {
                        continue;
                    }
                }
                notes.push(download_summary(r, &r.title));
            } else if !r.quiet && !self.download_runs.iter().any(|o| o.key == r.key) {
                let count = r.total - r.done;
                notes.push(if r.title.is_empty() {
                    crate::tr!("status-download-batch", count = count)
                } else {
                    crate::tr!("status-download-collection", title = r.title.as_str(), count = count)
                });
            }
        }
        // Lists that finished are looked at again for their "Downloaded".
        if runs.iter().any(|r| r.finished()) {
            self.all_downloaded.clear();
        }
        let saved = |rs: &[crate::backend::DownloadRun], key: &str| rs.iter().find(|r| r.key == key).map_or(0, |r| r.saved);
        let more = runs.iter().any(|r| r.saved > saved(&self.download_runs, &r.key));
        self.download_runs = runs.into_iter().filter(|r| !r.finished()).collect();
        if !notes.is_empty() {
            self.toast(notes.join(" \u{b7} "));
        }
        if more && self.page == Page::Library(LibTab::Downloads) {
            self.reload_downloads();
        }
    }

    /// Liking or unliking many songs at once has finished: `failed` are the ones YouTube
    /// Music refused.
    fn on_liked_many(&mut self, video_ids: Vec<String>, failed: Vec<String>, like: bool) {
        for id in &failed {
            self.ratings.invalidate(id);
        }
        log::debug!("like={like} answered: {} taken, {} refused {:?}", video_ids.len(), failed.len(), failed.iter().take(5).collect::<Vec<_>>());
        self.lists.edits.confirm_likes(&video_ids, &failed);
        // The refused ones come back as they were with a reload.
        if !failed.is_empty() {
            self.request_liked(true);
        }
        if !like && (!self.rating_settings.unlike_notices || video_ids.len() <= 1) && failed.is_empty() {
            return;
        }
        let count = video_ids.len();
        if count == 0 {
            let note = crate::tr!("status-like-refused");
            return self.toast(if failed.len() > 1 {
                format!("{}. {note}", crate::tr!("status-refused-count", count = failed.len()))
            } else {
                note.to_owned()
            });
        }
        let mut msg = if like { crate::tr!("status-like-success", count = count) } else { crate::tr!("likes-removed", count = count) };
        if !failed.is_empty() {
            msg += &format!(" · {}", crate::tr!("status-refused-count", count = failed.len()));
        }
        self.toast(msg);
    }

    /// Apply an acknowledged playlist change.
    fn on_playlist_changed(&mut self, id: String, change: PlaylistChange, show_toast: bool) {
        self.request_library();
        // A sort taken waits on, for the reload in its order; anything else ends it.
        match self.sorting.get_mut(&id) {
            Some(w) if change == PlaylistChange::Sorted => w.taken(),
            _ => {
                self.sorting.remove(&id);
            }
        }
        if change == PlaylistChange::Deleted {
            // Its load is dropped too, and the queue stops waiting for it.
            self.lists.forget(&id);
            // Kept downloaded, it would be loaded at every launch, and fail each time.
            self.cancel_kept_request(&id);
            self.kept_downloaded.retain(|k| *k != id);
            self.kept_asking.remove(&id);
            if self.queue.fill.as_ref().is_some_and(|f| f.id == id) {
                self.queue.fill = None;
            }
            self.leave_playlist(&id);
            self.forget_offline_playlist(&id);
        } else {
            if change == PlaylistChange::Removed {
                self.lists.edits.confirm_removal(&id);
            }
            // Kept for going back (or playing): reload it. What YouTube Music still
            // lists after a removal is dropped as it arrives.
            if self.lists.known(&id) {
                self.load_list(&id, false, true);
            }
        }
        if !show_toast {
            return;
        }
        let message = match change {
            // Their earlier toasts offer Undo.
            PlaylistChange::Removed | PlaylistChange::Deleted | PlaylistChange::RemovedFromLibrary => return,
            PlaylistChange::Added => crate::tr!("status-playlist-added"),
            PlaylistChange::Updated => crate::tr!("status-playlist-updated"),
            PlaylistChange::Sorted => crate::tr!("status-playlist-sorted"),
            PlaylistChange::SortFailed => crate::tr!("status-playlist-sort-failed"),
            PlaylistChange::SavedToLibrary => crate::tr!("status-library-saved"),
        };
        self.toast(message);
    }

    /// A song couldn't play: skip it, or stop when skipping can't help.
    fn on_play_error(&mut self, generation: u64, msg: String, offer_backup_at: Option<Duration>, without_premium: bool) {
        if generation == self.generation {
            self.phones_song_failed();
            // A preview it was to take over doesn't play on without it.
            if self.audio.status.carried_at(generation).is_some() {
                self.audio.send(crate::audio::AudioCmd::EndPreview);
            }
            if offer_backup_at.is_some_and(|at| self.offer_backup_stream(at)) {
                return;
            }
            // Broken off, not moved on from, when it's skipped below.
            self.listening.end(crate::history::End::Stopped);
            self.buffering = false;
            let title = self.current().map(|t| t.title.clone()).unwrap_or_default();
            let has_next = !self.queue.at_end() && self.queue.index.is_some();
            // Skipping can't help when the account or the connection is the problem: the
            // rest of an album like this needs it too. Stop on the song instead.
            if let Some(block) = account_block(&msg, self.logged_in) {
                self.skip_streak = 0;
                self.toast(match block {
                    AccountBlock::Connection => crate::tr!("status-track-failed", title = title.as_str(), reason = msg.as_str()),
                    AccountBlock::Premium => crate::tr!("status-play-premium", title = title.as_str()),
                    AccountBlock::SignIn => crate::tr!("status-play-sign-in", title = title.as_str()),
                });
                return;
            }
            let upload = self.current().is_some_and(crate::ytm::is_upload);
            let reason = failure_reason(&msg, upload, without_premium && self.logged_in);
            let (then, streak) = after_failure(has_next && !self.jam.guest(), self.radio_pending.is_some(), self.skip_streak);
            self.skip_streak = streak;
            if then == AfterFailure::Skip {
                // Don't stall the queue on one unplayable song.
                self.toast(crate::tr!("status-skipped-track", title = title.as_str(), reason = reason));
                self.next();
            } else {
                // The last song: radio's next songs, when they come, go on from it.
                self.ended = !has_next && then == AfterFailure::Wait;
                // A guest's song is the room's to start again (`jam::sync`).
                if !has_next && !self.jam.guest() {
                    self.park_at_start();
                    // Or the next page's, of a list still coming in.
                    self.queue.wait_for_more();
                }
                self.toast(crate::tr!("status-track-failed", title = title.as_str(), reason = reason));
            }
        }
    }

    /// Signed in or out: what belonged to the last account goes, and the new one's home,
    /// library and likes load.
    fn on_logged_in(&mut self, v: bool, now: f64) {
        // An Undo made meanwhile was the last account's: it isn't sent as this one.
        self.undo = None;
        // So are picks of its playlists, and questions about adding to them.
        super::dialogs::forget_account(&mut self.dialog, &mut self.done_adds);
        self.quick_adds = Default::default();
        self.last_add_playlist = Default::default();
        self.toast_after_unlike = None;
        self.ratings.reset();
        self.related.sync_account(self.backend.api().epoch());
        self.suggested.sync_account(self.backend.api().epoch());
        self.logged_in = v;
        super::saved::reset(v);
        self.library_removals = Default::default();
        self.not_interested = Default::default();
        self.switch_offline_playlists();
        self.channels = None;
        self.channels_asked = None;
        // Recent searches belong to the account.
        self.suggestions = Default::default();
        self.suggest_sel = None;
        self.forgetting = None;
        self.suggest_round += 1;
        self.forgets_pending = 0;
        self.suggest_due = Some(now);
        self.account_name = None;
        self.account_avatar = None;
        self.sidebar_cache = None;
        self.library = None;
        self.history = None;
        self.history_queue = None;
        self.history_asked.clear();
        self.listen_again = None;
        self.uploads = None;
        self.scoped.clear();
        // Whether it's subscribed is this account's (or channel's) to say.
        self.artist = None;
        self.subscriptions = Default::default();
        // Your own playlists show differently (and private ones not at all) to another
        // account, and its likes aren't this one's.
        self.lists.clear();
        self.lists.edits = Default::default();
        self.liked.clear();
        // The playlists kept downloaded are the last account's (or channel's), maybe its
        // private ones: they aren't loaded for this one. What's downloaded stays.
        self.kept_downloaded.clear();
        for (_, pending) in self.kept_pending.drain() {
            pending.cancel();
        }
        self.kept_asking.clear();
        self.kept_followup.clear();
        self.download_confirmations.clear_kept();
        self.queue.fill = None;
        // What the queue was started from was the last account's: its Liked Music isn't
        // this one's, which has the same id.
        self.queue_source = None;
        self.queue_list = None;
        self.played_search = None;
        self.played_radio = None;
        self.play_pending = None;
        self.queue_pending.clear();
        (self.link_pending, self.link_preview) = (None, None);
        // History, Uploads and a search's Library or Uploads tab went above: asked for again
        // with a new load, so the page waits for this account's and its failure shows.
        let scoped = matches!(&self.page, Page::Search(q) if self.scope_for(q) != Scope::Everywhere);
        // Signed out on that tab, its answer is dropped and the search itself shows: if it's
        // here, nothing is waited for.
        if !scoped && matches!(&self.page, Page::Search(q) if self.search.as_ref().is_some_and(|s| &s.query == q)) {
            self.loading = false;
        }
        if self.page_list().is_some() || scoped || matches!(self.page, Page::Artist(_) | Page::Library(LibTab::History | LibTab::Uploads) | Page::ListenAgain(_)) {
            self.refresh();
        }
        self.home = None;
        self.home_loading = true;
        self.home_mood = false;
        // The last account's: the next launch waits for this one's.
        super::HomeCache::store(self.backend.data_dir(), None);
        self.request_home(None);
        if v {
            self.request_library();
            self.request_liked(false);
            self.backend.request(Req::Account);
        }
        self.toast(if v { crate::tr!("status-signed-in") } else { crate::tr!("status-signed-out") });
    }

    /// Whether the page is still waiting for its first data.
    fn page_waiting(&self) -> bool {
        self.loading || (self.page == Page::Home && self.home_loading)
    }

    /// A request failed: what waited for it stops waiting, and the error shows.
    fn on_error(&mut self, e: String, load: Option<u64>) {
        self.end_waits(load, false);
        self.play_failed = false;
        self.toast(e);
    }

    /// What waited for a failed request stops waiting. `load`: the load it was for
    /// (`Backend::request_load`), if a page's: a slow one for a page left meanwhile doesn't
    /// fail the page shown.
    fn end_waits(&mut self, load: Option<u64>, offline: bool) {
        if let Some(Dialog::Collaborate { info, busy, .. }) = &mut self.dialog {
            *busy = false;
            // Nothing to show if it never loaded.
            if info.is_none() {
                self.dialog = None;
            }
        }
        let (page, home) = ends_waits(load, self.page_load, self.home_load, self.page == Page::Home);
        // A page still waiting for its first data shows a retry instead of loading forever.
        if page && self.page_waiting() {
            self.load_failed = true;
            self.offline = offline;
        }
        if page {
            self.loading = false;
        }
        if home {
            self.home_loading = false;
        }
        if let Some(h) = &mut self.home {
            h.loading_more = None;
            h.picks_loading = false;
        }
    }
}

/// Whether a search was `asked` for in another order than the one picked `now` (`true`: the
/// account's own). `None`, signed out: there's none to pick, so it's never another.
fn other_order(asked: Option<bool>, now: Option<bool>) -> bool {
    asked.zip(now).is_some_and(|(asked, now)| asked != now)
}

/// Which waits a failed request ends: the page shown's, and Home's. `load` is the page
/// load it was asked for, `page` the page shown's load, `home` the last Home request's;
/// that one is the page's too while Home is shown. One asked for without a load (a page
/// asked for again on a sign-in or a setting, an action) ends both, as any error did.
fn ends_waits(load: Option<u64>, page: u64, home: u64, on_home: bool) -> (bool, bool) {
    let Some(load) = load else { return (true, true) };
    let home = load == home;
    (load == page || (home && on_home), home)
}

#[cfg(test)]
mod other_order_tests {
    use super::other_order;

    #[test]
    fn only_a_search_in_the_order_switched_from_is_dropped() {
        for on in [true, false] {
            assert!(other_order(Some(!on), Some(on)));
            assert!(!other_order(Some(on), Some(on)));
            // Sent signed out (the Spotify import's), or signed out since.
            assert!(!other_order(None, Some(on)));
            assert!(!other_order(Some(on), None));
        }
        assert!(!other_order(None, None));
    }
}

#[cfg(test)]
mod ends_waits_tests {
    use super::ends_waits;

    #[test]
    fn only_the_page_own_load_fails_it() {
        // The page shown is load 5; Home was last asked for as load 3.
        assert_eq!(ends_waits(Some(5), 5, 3, false), (true, false));
        // A slow load for a page left meanwhile: the page shown keeps waiting for its own.
        assert_eq!(ends_waits(Some(4), 5, 3, false), (false, false));
        // Without a load (asked for again on a sign-in, say): it may be the page's own.
        assert_eq!(ends_waits(None, 5, 3, false), (true, true));
        // Home's own request stops Home's wait wherever you are, and fails Home if shown.
        assert_eq!(ends_waits(Some(3), 5, 3, false), (false, true));
        assert_eq!(ends_waits(Some(3), 5, 3, true), (true, true));
        // An older Home request, since asked again (a mood chip): the newer one counts.
        assert_eq!(ends_waits(Some(2), 5, 3, true), (false, false));
    }
}

/// Unplayable songs skipped in a row before playback stops.
const MAX_SKIPS: u32 = 3;

#[derive(Debug, PartialEq)]
enum AfterFailure {
    Skip,
    /// For more songs, to go on with them.
    Wait,
    Stop,
}

/// What follows a song that couldn't play, and the songs failed in a row by then. `coming`:
/// autoplay's songs are on their way, and count on from here: each may fail as fast.
fn after_failure(has_next: bool, coming: bool, streak: u32) -> (AfterFailure, u32) {
    match (has_next, coming) {
        (true, _) | (_, true) if streak >= MAX_SKIPS => (AfterFailure::Stop, 0),
        (true, _) => (AfterFailure::Skip, streak + 1),
        (false, true) => (AfterFailure::Wait, streak + 1),
        (false, false) => (AfterFailure::Wait, 0),
    }
}

#[cfg(test)]
mod after_failure_tests {
    use super::{AfterFailure, MAX_SKIPS, after_failure};

    #[test]
    fn songs_that_fail_stop_at_the_limit_even_when_each_is_the_last_until_the_next_comes() {
        for (has_next, coming) in [(true, false), (false, true)] {
            let mut streak = 0;
            for _ in 0..MAX_SKIPS {
                let after = after_failure(has_next, coming, streak);
                assert_eq!(after, (if has_next { AfterFailure::Skip } else { AfterFailure::Wait }, streak + 1));
                streak = after.1;
            }
            assert_eq!(after_failure(has_next, coming, streak), (AfterFailure::Stop, 0));
        }
        // A mix of both counts as one row.
        assert_eq!(after_failure(false, true, MAX_SKIPS - 1), (AfterFailure::Wait, MAX_SKIPS));
        assert_eq!(after_failure(true, false, MAX_SKIPS), (AfterFailure::Stop, 0));
        // The last song with nothing on its way ends the row.
        assert_eq!(after_failure(false, false, MAX_SKIPS), (AfterFailure::Wait, 0));
    }
}

/// What a finished download of many songs did. A selection has an empty title.
fn download_summary(r: &crate::backend::DownloadRun, title: &str) -> String {
    let name = if title.is_empty() {
        String::new()
    } else {
        format!(" {}", crate::tr!("status-download-quoted-title", title = title))
    };
    let songs = crate::tr!("status-songs", count = r.saved);
    let mut msg = if r.cancelled {
        crate::tr!("status-download-stopped", name = name.as_str(), songs = songs.as_str())
    } else if r.saved == 0 && r.failed.is_empty() {
        return if title.is_empty() { crate::tr!("status-download-already").to_owned() } else { crate::tr!("status-download-name-already", title = title) };
    } else {
        crate::tr!("status-download-done", name = name.as_str(), songs = songs.as_str())
    };
    if r.skipped > 0 && !r.cancelled {
        msg += &format!(", {}", crate::tr!("status-download-already-count", count = r.skipped));
    }
    if !r.failed.is_empty() {
        let few: Vec<&str> = r.failed.iter().take(3).map(String::as_str).collect();
        let more = if r.failed.len() > 3 { ", …" } else { "" };
        let details = format!("{}{more}", few.join(", "));
        msg += &format!("; {}", crate::tr!("status-download-fail-count", count = r.failed.len(), details = details));
    }
    msg
}

#[cfg(test)]
mod download_summary_tests {
    use super::download_summary;
    use crate::backend::DownloadRun;

    fn run(saved: usize, skipped: usize, failed: &[&str], cancelled: bool) -> DownloadRun {
        let failed: Vec<String> = failed.iter().map(|s| s.to_string()).collect();
        DownloadRun { key: "PL1".into(), title: "Mix".into(), total: saved + failed.len(), done: saved + failed.len(), saved, skipped, failed, cancelled, ..Default::default() }
    }

    #[test]
    fn says_what_a_run_did() {
        let name = "Mix";
        assert_eq!(download_summary(&run(37, 3, &[], false), name), "Downloaded \u{201c}Mix\u{201d}: 37 songs, 3 already there");
        assert_eq!(download_summary(&run(0, 12, &[], false), name), "\u{201c}Mix\u{201d} is downloaded already");
        assert_eq!(download_summary(&run(0, 2, &[], false), ""), "Downloaded already");
        assert_eq!(download_summary(&run(5, 0, &[], true), name), "Stopped downloading \u{201c}Mix\u{201d}: 5 songs saved");
        assert_eq!(
            download_summary(&run(1, 0, &["A", "B", "C", "D"], false), ""),
            "Downloaded: 1 song; 4 couldn't be downloaded (A, B, C, …)"
        );
    }
}

/// When a song failed because of the account (Premium-only, or needs signing in) or the
/// connection (YouTube refuses it), the message to show instead of skipping: the rest of
/// an album like that fails the same way.
enum AccountBlock {
    Connection,
    Premium,
    SignIn,
}

/// Why a song didn't play, as its toast says it. Without Premium, YouTube answers for the
/// account's own uploads as it does for a video that's gone ("Video unavailable"), so
/// that's said as what it is: only for an upload, as a video that is gone says the same.
/// `without_premium` is set only for that answer; an age restriction still says so.
fn failure_reason(msg: &str, upload: bool, without_premium: bool) -> &str {
    if msg.contains("age-restricted") || msg.contains("confirm your age") {
        crate::tr!("status-age-restricted")
    } else if upload && without_premium {
        crate::tr!("status-upload-premium")
    } else {
        msg
    }
}

fn account_block(msg: &str, logged_in: bool) -> Option<AccountBlock> {
    let m = msg.to_ascii_lowercase();
    if msg == crate::tr!("backend-connection-refused") || msg == crate::tr!("backend-connection-refused-signed-out") {
        Some(AccountBlock::Connection)
    } else if m.contains("premium") {
        Some(AccountBlock::Premium)
    } else if !logged_in && (m.contains("sign in") || m.contains("age-restricted") || m.contains("confirm your age")) {
        Some(AccountBlock::SignIn)
    } else {
        None
    }
}

/// A Home page (or more of it) parsed under the other Show music videos on Home setting:
/// asked for before it was switched, and answered after.
fn home_is_stale(page: &HomePage, home_videos: bool) -> bool {
    page.videos != home_videos
}

#[cfg(test)]
mod home_videos_tests {
    use super::home_is_stale;
    use crate::ytm::HomePage;

    fn page(videos: bool) -> HomePage {
        HomePage { chips: vec![], shelves: vec![], continuation: None, videos }
    }

    #[test]
    fn a_home_page_from_before_the_switch_is_dropped() {
        // Asked for with videos shown, answered after they were hidden: dropped.
        assert!(home_is_stale(&page(true), false));
        // And the other way round.
        assert!(home_is_stale(&page(false), true));
        // Answered under the setting it was asked for with: kept.
        assert!(!home_is_stale(&page(true), true));
        assert!(!home_is_stale(&page(false), false));
    }
}

#[cfg(test)]
mod account_block_tests {
    use super::{AccountBlock, account_block, failure_reason};

    #[test]
    fn an_upload_without_premium_says_it_needs_premium() {
        let gone = "[youtube] cy5_wOUTsfU: Video unavailable. This video is not available";
        // An upload the account can't play without Premium: not "unavailable", nor a stop.
        assert_eq!(failure_reason(gone, true, true), crate::tr!("status-upload-premium"));
        assert!(account_block(gone, true).is_none());
        // A song that's gone, or blocked here, keeps YouTube's words, Premium or not.
        assert_eq!(failure_reason(gone, false, true), gone);
        assert_eq!(failure_reason(gone, false, false), gone);
        // An upload with Premium (or not known to be without it) failed for another reason.
        assert_eq!(failure_reason(gone, true, false), gone);
        assert_eq!(failure_reason("Sign in to confirm your age", false, false), crate::tr!("status-age-restricted"));
    }

    #[test]
    fn an_upload_without_premium_keeps_other_reasons() {
        // An age restriction says so, upload or not.
        assert_eq!(failure_reason("LOGIN_REQUIRED: Sign in to confirm your age", true, true), crate::tr!("status-age-restricted"));
        assert_eq!(failure_reason("This video is age-restricted", true, true), crate::tr!("status-age-restricted"));
        // Rate limits, timeouts and network errors never set `without_premium` (backend `gone`),
        // so they keep their own words.
        for msg in ["HTTP status client error (429 Too Many Requests)", "operation timed out", "error sending request: connection reset"] {
            assert_eq!(failure_reason(msg, true, false), msg);
        }
    }

    #[test]
    fn account_errors_stop_instead_of_skipping() {
        assert!(account_block("sign in to play this song", false).is_some());
        assert!(account_block("sign in to play this song", true).is_none());
        assert!(account_block("This video is only available to Music Premium members", true).is_some());
        assert!(account_block("decode: end of stream", false).is_none());
    }

    #[test]
    fn a_refused_connection_stops_with_its_own_message() {
        // Signed in or not, and never "Sign in to play": that's for what an account opens.
        for signed_out in [true, false] {
            let msg = format!("{:#}", anyhow::Error::from(crate::proxy::ConnectionRefused { signed_out }));
            assert!(msg.contains("VPN"), "{msg}");
            assert_eq!(msg.contains("Signing in"), signed_out);
            assert!(matches!(account_block(&msg, !signed_out), Some(AccountBlock::Connection)));
            assert_eq!(failure_reason(&msg, false, false), msg);
        }
        assert!(matches!(account_block("sign in to play this song", false), Some(AccountBlock::SignIn)));
    }
}

/// Where a remote client's jump to `index` goes, if anywhere. The client's list may be
/// from before the queue changed: with `id`, a different song there now is left alone.
/// Nor is the playing song restarted when the list was a moment behind.
///
/// A jam guest's queue is a copy of the host's, and the host is sent only the place, so a
/// song the host moves meanwhile would play instead: a guest's remote doesn't jump.
fn remote_jump(
    entries: &[super::queue::Entry],
    playing: Option<usize>,
    index: usize,
    id: Option<&str>,
    jam_guest: bool,
) -> Option<usize> {
    let there = entries.get(index)?;
    let moved = id.is_some_and(|id| there.track.id != id);
    (!jam_guest && !moved && Some(index) != playing).then_some(index)
}

/// The gap `move_track` takes for a remote's move, which names where the song ends up:
/// before the song at `to`, or after it when moving down, as that song shifts up.
fn remote_move_gap(from: usize, to: usize) -> usize {
    if to > from { to + 1 } else { to }
}

/// A remote client's move of the song at `from` to `to`: only to a place in the queue,
/// with `id` only while that song is still at `from`, and never for a jam guest (the
/// host's queue is the host's to order). Whether the queue changed.
pub(super) fn remote_move(queue: &mut super::queue::Queue, from: usize, to: usize, id: Option<&str>, jam_guest: bool) -> bool {
    to < queue.entries.len()
        && remote_jump(&queue.entries, None, from, id, jam_guest).is_some()
        && queue.move_track(from, remote_move_gap(from, to))
}

#[cfg(test)]
mod tests {
    use super::super::queue::Entry;
    use super::super::lyrics_ask::{Held, LyricsAsk};
    use super::*;

    fn queue(ids: &[&str]) -> Vec<Entry> {
        ids.iter().map(|id| Entry::new(Track { id: (*id).into(), ..Default::default() }, None)).collect()
    }

    #[test]
    fn a_remote_jump_plays_the_song_only_while_it_is_still_there() {
        let q = queue(&["a", "b", "c"]);
        assert_eq!(remote_jump(&q, Some(0), 2, Some("c"), false), Some(2));
        assert_eq!(remote_jump(&q, Some(0), 2, None, false), Some(2));
        // The song moved, or the queue got shorter, since the client's list.
        assert_eq!(remote_jump(&q, Some(0), 2, Some("b"), false), None);
        assert_eq!(remote_jump(&q, Some(0), 3, Some("d"), false), None);
        assert_eq!(remote_jump(&q, Some(0), 3, None, false), None);
        // The playing song isn't started over.
        assert_eq!(remote_jump(&q, Some(2), 2, Some("c"), false), None);
    }

    #[test]
    fn a_remote_move_puts_the_song_where_it_asked() {
        for (from, to, order) in [(1, 3, ["a", "c", "d", "b"]), (3, 1, ["a", "d", "b", "c"]), (0, 1, ["b", "a", "c", "d"])] {
            let mut q = super::super::queue::Queue::new(Repeat::Off);
            q.entries = queue(&["a", "b", "c", "d"]);
            assert!(q.move_track(from, remote_move_gap(from, to)));
            assert_eq!(q.entries.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), order);
        }
    }

    #[test]
    fn a_remote_move_out_of_place_or_stale_changes_nothing() {
        let ids = |q: &super::super::queue::Queue| q.entries.iter().map(|e| e.track.id.clone()).collect::<Vec<_>>();
        let mut q = super::super::queue::Queue::new(Repeat::Off);
        q.entries = queue(&["a", "b", "c", "d"]);
        q.index = Some(1);
        // Past the end, from or to; onto itself; a song that moved since; a jam guest.
        assert!(!remote_move(&mut q, 4, 0, None, false));
        assert!(!remote_move(&mut q, 0, 4, None, false));
        assert!(!remote_move(&mut q, usize::MAX, usize::MAX, None, false));
        assert!(!remote_move(&mut q, 2, 2, None, false));
        assert!(!remote_move(&mut q, 2, 0, Some("b"), false));
        assert!(!remote_move(&mut q, 2, 0, Some("c"), true));
        assert_eq!(ids(&q), ["a", "b", "c", "d"]);
        assert_eq!(q.index, Some(1));
        // A song moved past the one playing: that one goes on playing.
        assert!(remote_move(&mut q, 3, 0, Some("d"), false));
        assert_eq!(ids(&q), ["d", "a", "b", "c"]);
        assert_eq!(q.index, Some(2));
        // The playing song itself, to the end: it's still the one playing.
        assert!(remote_move(&mut q, 2, 3, Some("b"), false));
        assert_eq!(ids(&q), ["d", "a", "c", "b"]);
        assert_eq!(q.index, Some(3));
        // Empty queue.
        let mut empty = super::super::queue::Queue::new(Repeat::Off);
        assert!(!remote_move(&mut empty, 0, 0, None, false));
    }

    #[test]
    fn a_remote_remove_spares_the_playing_song_and_stale_rows() {
        let q = queue(&["a", "b", "c"]);
        // What `Cmd::Remove` checks before it takes a song out, as a jump does.
        assert_eq!(remote_jump(&q, Some(1), 1, None, false), None);
        assert_eq!(remote_jump(&q, Some(1), 3, None, false), None);
        assert_eq!(remote_jump(&q, Some(1), 2, Some("b"), false), None);
        assert_eq!(remote_jump(&q, Some(1), 2, Some("c"), true), None);
        assert_eq!(remote_jump(&q, Some(1), 2, Some("c"), false), Some(2));
        assert_eq!(remote_jump(&[], None, 0, None, false), None);
    }

    #[test]
    fn a_jam_guests_remote_does_not_jump() {
        // Its index is the guest's copy of the queue, and the host may have moved songs.
        let q = queue(&["a", "b", "c"]);
        assert_eq!(remote_jump(&q, Some(0), 2, Some("c"), true), None);
        assert_eq!(remote_jump(&q, Some(0), 1, None, true), None);
    }

    #[test]
    fn background_lyrics_refresh_does_not_complete_a_normal_request() {
        let now = std::time::Instant::now();
        let mut ask = LyricsAsk::default();
        ask.asked_elsewhere("song", now);
        let refresh = Resp::LyricsRefresh { video_id: "song".into(), lyrics: Default::default(), edit: 0 };
        complete_lyrics_request(&mut ask, &refresh);
        assert!(!ask.want(Track { id: "song".into(), ..Default::default() }, Held::Empty, now + Duration::from_secs(1)));
    }

    #[test]
    fn overlapping_normal_lyrics_requests_each_complete_once() {
        let now = std::time::Instant::now();
        let mut ask = LyricsAsk::default();
        ask.asked_elsewhere("song", now);
        ask.asked_elsewhere("song", now + Duration::from_millis(1));
        let response = || Resp::Lyrics { video_id: "song".into(), lyrics: Default::default(), custom: false, edit: 0 };
        complete_lyrics_request(&mut ask, &response());
        assert!(!ask.want(Track { id: "song".into(), ..Default::default() }, Held::Empty, now + Duration::from_secs(1)));
        complete_lyrics_request(&mut ask, &response());
        assert!(ask.want(Track { id: "song".into(), ..Default::default() }, Held::Empty, now + Duration::from_secs(2)));
    }

    #[test]
    fn lyrics_response_keeps_song_and_edit_checks() {
        assert!(lyric_response_is_current(Some("song"), "song", true));
        assert!(!lyric_response_is_current(Some("other"), "song", true));
        assert!(!lyric_response_is_current(Some("song"), "song", false));
    }
}
