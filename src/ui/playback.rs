//! Playing the queue: starting songs, Next and Back, pausing and seeking, picking up
//! after a dropped download, SponsorBlock, the art and lyrics that follow a song, and
//! the session kept across launches and devices.

use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::audio::AudioCmd;
use crate::backend::{self, Req};
use crate::link::Link;
use crate::lyrics::Lyrics;
use crate::model::Track;

use super::queue::{Entry, QueueFill};
use super::{App, PlayingAs, Repeat, Session, Sleep, StagedNext, VideoChoice, jam, lyric_prefs, widgets};

enum Start {
    Usual,
    Swap,
    Kept,
}

/// Whether a play shows video: the Song/Video switch's choice for it, or the "Show music
/// videos" setting.
fn video_on(setting: bool, choice: Option<bool>) -> bool {
    choice.unwrap_or(setting)
}

/// Whether playing the listed upload has something to put back: the other version was
/// `playing_as`, or a music video's song version is on show before `playing_as` caught up.
fn has_stand_in(playing_as: bool, song_on_show: bool) -> bool {
    playing_as || song_on_show
}

/// Whether a track has a song version to play in its place: "Songs not videos" allows one,
/// it's a music video, and not in a jam, which plays the host's exact upload.
fn has_song_version(play_songs: bool, music_video: bool, jam: bool) -> bool {
    play_songs && !jam && music_video
}

/// Whether a track plays as its song version: the switch chose Song, or the setting asks
/// for songs, and it has one.
fn as_song_version(play_songs: bool, setting: bool, choice: Option<bool>, music_video: bool, jam: bool) -> bool {
    has_song_version(play_songs, music_video, jam) && !video_on(setting, choice)
}

/// Whether Now playing shows the Song/Video switch: a music video keeps its own; a song
/// gets one while its music video plays or is known, or when this play chose a side;
/// songs-only leaves a song without one unless that happened.
pub(super) fn shows_video_switch(songs_only: bool, choice: Option<bool>, has_video: bool, playing_as: bool, song_video_found: bool, jam: bool) -> bool {
    if jam {
        return false;
    }
    has_video || choice.is_some() || playing_as || (!songs_only && song_video_found)
}

impl App {
    pub fn current(&self) -> Option<&Track> {
        self.queue.current()
    }

    /// The lyrics shown for the current song: the song's pick, then the listener's order.
    fn lyric_choice(&self) -> Option<&Lyrics> {
        let (id, set) = self.lyrics.as_ref()?;
        set.get(self.lyric_prefs.choose(id, set)?)
    }

    /// Lyrics have loaded, and no enabled source has any.
    pub(super) fn no_lyrics(&self) -> bool {
        self.lyrics.is_some() && self.lyric_choice().is_none()
    }

    /// Ask for romanization/translation of the shown source once, when they're switched on
    /// and some line needs one the lyrics don't ship.
    pub(super) fn request_lyric_extras(&mut self) {
        if !(self.show_roman || self.show_trans) {
            return;
        }
        let Some(l) = self.lyric_choice() else { return };
        let Some((id, _)) = &self.lyrics else { return };
        let target = self.lyric_prefs.target.clone();
        let want = (id.clone(), l.provider.key().to_owned(), target.clone());
        if self.extras_asked.as_ref() == Some(&want) {
            return;
        }
        let needs = l.lines.iter().any(|x| {
            !x.instrumental
                && !x.text.trim().is_empty()
                && ((self.show_roman && x.romanization.is_none() && crate::translate::non_latin(&x.text))
                    || (self.show_trans && lyric_prefs::shipped_translation(x, &target).is_none()))
        });
        let req = needs.then(|| Req::LyricsExtras {
            video_id: id.clone(),
            source: l.provider.key().to_owned(),
            lines: l.lines.iter().map(|x| if x.instrumental { String::new() } else { x.text.clone() }).collect(),
            lang: l.language.clone(),
            target,
        });
        self.extras_asked = Some(want);
        if let Some(r) = req {
            self.backend.request(r);
        }
    }

    pub(super) fn current_id(&self) -> Option<&str> {
        self.current().map(|t| t.id.as_str())
    }

    /// The song version standing in for the current music video, or the music video
    /// standing in for the current song. Only for the play it came with: a new play, or a
    /// queue that changed under it, leaves it behind.
    pub(super) fn playing_as(&self) -> Option<&Track> {
        self.playing_as.as_ref().filter(|p| p.generation == self.generation && self.current_id() == Some(p.listed.as_str())).map(|p| &p.song)
    }

    /// What actually plays: the current track, or the song version standing in for it.
    /// Lyrics, SponsorBlock, Last.fm, Discord, media controls and Now playing's actions go
    /// by this (timing, length and title are the upload's own); lists and the queue keep
    /// the track as listed.
    pub(super) fn playing_track(&self) -> Option<&Track> {
        self.playing_as().or(self.current())
    }

    /// The heart for what's playing. YouTube Music keeps a music video's like and its
    /// song's apart, so a liked music video keeps its heart while its song version plays.
    pub(super) fn heard_liked(&self) -> bool {
        [self.playing_as(), self.current()].into_iter().flatten().any(|t| self.liked.contains(&t.id))
    }

    pub(super) fn playing_id(&self) -> Option<&str> {
        self.playing_track().map(|t| t.id.as_str())
    }

    /// The ids a song's row or card lights up for, and a click on it pauses rather than
    /// restarts: the track as listed and the one standing in for it.
    pub(super) fn playing_song(&self) -> widgets::PlayingSong {
        let id = |t: Option<&Track>| t.map(|t| t.id.clone());
        widgets::PlayingSong([id(self.current()), id(self.playing_as())])
    }

    /// The song of what's playing, for scrobbles: the song version standing in for a
    /// music video, or the song a music video stands in for.
    pub(super) fn heard_song(&self) -> Option<&Track> {
        self.playing_as().filter(|t| !t.has_video()).or(self.current())
    }

    /// Play the current track as itself again, from where its stand-in is now: a music
    /// video rather than its song (a jam plays everyone the host's exact upload), or a
    /// song rather than its music video.
    pub(super) fn play_listed_upload(&mut self) {
        let video = self.current().is_some_and(Track::has_video);
        // A video track whose song version is on show has a stand-in even if `playing_as`
        // hasn't caught up with the selection yet (it is set when the play starts).
        let song_on_show = !self.jam.active() && video && self.shown_video().is_none();
        if !has_stand_in(self.playing_as().is_some(), song_on_show) {
            return;
        }
        // The switch did something: its choice is for this play, the setting for the next.
        self.choose_video(video);
        let at = shifted(self.current_at(), -self.video_offset());
        self.playing_as = None;
        self.resume_as_song = false;
        if self.playing() || self.buffering {
            self.play_current_at(at, false);
        } else {
            self.resume_at = Some(at);
        }
    }

    /// The setting as the default for a new play: songs rather than their music videos.
    pub(super) fn allows_song_versions(&self) -> bool {
        self.play_songs && !self.show_video && !self.jam.active()
    }

    fn wants_song_version(&self, t: &Track) -> bool {
        self.allows_song_versions() && t.music_video
    }

    /// `t`, when it's a music video to play as its song version. Not in a jam: everyone
    /// there plays the host's exact upload at the host's position.
    pub(super) fn song_of(&self, t: &Track) -> Option<Track> {
        self.wants_song_version(t).then(|| t.clone())
    }

    /// The current track as its song version, following the switch's choice for this play
    /// before the setting.
    fn song_of_current(&self, t: &Track) -> Option<Track> {
        as_song_version(self.play_songs, self.show_video, self.video_choice(), t.music_video, self.jam.active()).then(|| t.clone())
    }

    /// The Song/Video switch's choice for the current track, if one was picked this play.
    pub(super) fn video_choice(&self) -> Option<bool> {
        self.video_choice.as_ref().filter(|c| self.current_id() == Some(c.listed.as_str())).map(|c| c.video)
    }

    fn choose_video(&mut self, video: bool) {
        self.video_choice = self.current_id().map(|id| VideoChoice { listed: id.to_owned(), video });
    }

    /// Whether the current play shows video rather than its song: the switch's choice for
    /// it, or the setting.
    fn video_on(&self) -> bool {
        video_on(self.show_video, self.video_choice())
    }

    pub(super) fn playing(&self) -> bool {
        self.audio.status.playing.load(Ordering::Relaxed)
    }

    /// Fetch the current song's art for the background and accent.
    pub(super) fn request_art(&mut self) {
        let Some(track) = self.current() else { return };
        if self.art_key.as_deref() == Some(track.id.as_str()) && !self.art_uncovered {
            return;
        }
        // Asked for without a cover too: the answer takes the song before's colours away.
        let (key, url) = (track.id.clone(), backend::art_url(track));
        self.backend.request(Req::Art { key, url });
    }

    pub(super) fn play_list(&mut self, tracks: Vec<Track>, start: usize) {
        self.play_list_filling(tracks, start, None);
    }

    /// `fill`: the queue is a playlist still coming in, and its other songs follow.
    pub(super) fn play_list_filling(&mut self, tracks: Vec<impl Into<Entry>>, start: usize, fill: Option<QueueFill>) {
        let tracks: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
        // A song opened from a link, say: the next one that isn't explicit plays, if any.
        let hidden = tracks.get(start).is_some_and(|e| self.hide_explicit && e.track.explicit);
        let queued = super::jam::to_come(self);
        // Shuffle stays on for the next list (#376), but not in someone else's jam, whose
        // shuffle is the host's.
        let played = if self.jam.guest() { self.queue.replace(tracks, start, fill) } else { self.queue.replace_keeping_shuffle(tracks, start, fill) };
        if played {
            super::jam::requeue(self, queued);
        }
        if hidden {
            self.toast(if played { crate::tr!("status-explicit-skipped") } else { crate::tr!("status-no-clean-tracks") });
        }
        self.start_queue(played, Start::Usual);
        if played {
            self.smart_mix();
        }
    }

    /// A kept playlist starts in its saved order even if shuffle was on.
    pub(super) fn play_offline_list(&mut self, tracks: Vec<Track>, start: usize) {
        let queued = super::jam::to_come(self);
        let played = self.queue.replace(tracks, start, None);
        if played {
            super::jam::requeue(self, queued);
        }
        self.start_queue(played, Start::Kept);
    }

    /// Just `t`, for its radio to follow: the radio's order is its own, so shuffle goes off.
    pub(super) fn play_for_radio(&mut self, t: Track) {
        let played = self.queue.replace(vec![t], 0, None);
        self.start_queue(played, Start::Usual);
    }

    /// A radio after `t`, which plays first; `mix`: a list's own mix (`Action::Mix`) rather
    /// than `t`'s radio.
    pub(super) fn start_radio(&mut self, t: Track, mix: Option<String>) {
        if self.explicit_hidden(&t) {
            return;
        }
        // Radio from the song playing: it goes on playing, and the radio replaces what
        // was to come, as YouTube Music's Start radio does. Clicking its card (which
        // starts a song's radio) does the same rather than starting it over.
        let seed = if self.playing_song().is(&t.id) {
            let Some(cur) = self.queue.keep_current() else { return };
            super::jam::queue_replaced(self);
            self.queue_source = None;
            self.queue_list = None;
            cur
        } else {
            self.queue_source = None;
            self.queue_list = None;
            // Marked before the song starts, so its autoplay top-up doesn't ask for the
            // song's own radio in place of a list's mix.
            self.radio_pending = Some(self.radio_asks + 1);
            self.play_for_radio(t.clone());
            t
        };
        // Asked for even with a top-up still on its way, whose answer is then dropped: it
        // was for the queue this one replaces, and may be the song's radio, not the mix.
        self.ask_radio(seed, mix);
    }

    /// Ask for `seed`'s radio (or `mix`'s) for the queue, as the one now awaited.
    fn ask_radio(&mut self, seed: Track, mix: Option<String>) {
        self.radio_asks += 1;
        self.radio_pending = Some(self.radio_asks);
        self.backend.request(Req::Radio { song_of: self.song_of(&seed), seed: seed.id, smart: false, mix, ask: self.radio_asks });
    }

    /// Play `tracks` shuffled, with shuffle on; `fill` as for `play_list_filling`.
    pub(super) fn play_shuffled(&mut self, tracks: Vec<impl Into<Entry>>, fill: Option<QueueFill>) {
        let tracks: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
        let hidden = self.hide_explicit && !tracks.is_empty() && tracks.iter().all(|e| e.track.explicit);
        let queued = super::jam::to_come(self);
        let played = self.queue.replace_shuffled(tracks, fill);
        if played {
            super::jam::requeue(self, queued);
            super::jam::queue_came_back(self);
        }
        if hidden {
            self.toast(crate::tr!("status-no-clean-tracks"));
        }
        self.start_queue(played, Start::Usual);
        self.smart_mix();
    }

    /// Smart shuffle: with shuffle on, a radio from the song playing, to mix into the
    /// queue (see `Queue::mix_in`) when it comes.
    pub(super) fn smart_mix(&mut self) {
        if !self.smart_shuffle || !self.queue.shuffled() || self.jam.guest() {
            return;
        }
        let Some(t) = self.current().cloned() else { return };
        self.smart_seed = Some(t.id.clone());
        self.backend.request(Req::Radio { song_of: self.song_of(&t), seed: t.id, smart: true, mix: None, ask: 0 });
    }

    /// The queue was replaced (`played`): its song starts.
    fn start_queue(&mut self, played: bool, start: Start) {
        if !played {
            return;
        }
        super::jam::queue_replaced(self);
        self.drop_pending_play();
        self.picked = true;
        self.recoveries = 0;
        // Its first song starts from the setting, not the switch's choice of before.
        self.video_choice = None;
        self.start_current(Duration::ZERO, true, start);
    }

    /// Whatever was about to play doesn't: something else does.
    pub(super) fn drop_pending_play(&mut self) {
        self.play_pending = None;
        self.offline_play_pending = None;
        self.link_pending.take_if(|l| matches!(l, Link::Song { .. }));
    }

    /// Put last session's queue back, paused at the saved position, without loading audio.
    pub(super) fn restore_session(&mut self, json: &str) {
        let Ok(s) = serde_json::from_str::<Session>(json) else { return };
        let Some(track) = s.queue.get(s.index).cloned() else { return };
        // It stopped on a song that's hidden now: nothing to pick up.
        if self.hide_explicit && track.explicit {
            return;
        }
        self.queue.adopt(s.queue, s.index, s.unshuffled);
        self.queue_list = s.list;
        self.queue.restore_mixed(s.mixed);
        let shown = s.playing_as.clone().unwrap_or_else(|| track.clone());
        self.playing_as = s.playing_as.map(|song| PlayingAs { generation: self.generation, listed: track.id.clone(), song });
        let dur = shown.duration.map_or(s.duration_ms, |d| d as u64 * 1000);
        self.audio.status.duration_ms.store(dur, Ordering::Relaxed);
        self.audio.status.position_ms.store(s.position_ms, Ordering::Relaxed);
        self.resume_at = Some(Duration::from_millis(s.position_ms));
        self.listened_at = s.listened_at;
        self.request_art();
        self.show_in_media(&shown);
        self.backend.request(Req::Lyrics(shown));
    }

    /// Settings › Resume playback when the app opens: last session's song plays on, once,
    /// unless the app was opened with a link (see `logic`) or is in a Jam. A song that
    /// can't play takes the usual error path.
    pub(super) fn resume_on_open(&mut self) {
        if self.resume_at.is_none() || self.queue.index.is_none() || self.jam.active() {
            return;
        }
        log::info!("resuming last session's song on open");
        self.toggle();
    }

    /// Ask for the queue YouTube Music keeps across devices when the app starts and
    /// whenever its window comes back into focus with nothing playing, so a song
    /// started on the phone is here to carry on with.
    pub(super) fn sync_server_queue(&mut self, refocused: bool, now: f64) {
        if self.playing() {
            self.listened_at = crate::unix_secs();
        }
        let idle = !self.playing() && !self.buffering && !self.jam.active() && self.smoke.is_none();
        let due = self.queue_checked.is_none_or(|t| refocused && now - t > 60.0);
        if self.pick_up_queue && self.logged_in && idle && due && std::env::var_os("YTM_SMOKE").is_none() {
            self.queue_checked = Some(now);
            self.backend.request(Req::ServerQueue);
        }
    }

    /// Take up what another device was playing, paused at its start like a restored
    /// session, when it played there after anything played here.
    pub(super) fn adopt_server_queue(&mut self, q: crate::ytm::ServerQueue) {
        let Some(track) = q.tracks.get(q.index).cloned() else { return };
        let idle = !self.playing() && !self.buffering && !self.jam.active();
        // A minute's slack: this app's own plays reach that queue too.
        let hidden = self.hide_explicit && track.explicit;
        if !self.pick_up_queue || !idle || hidden ||q.watched_at <= self.listened_at + 60 || self.current_id() == Some(track.id.as_str()) {
            return;
        }
        log::info!("picking up {} from another device ({} in its queue)", track.id, q.tracks.len());
        self.note_where_left();
        self.left_from = None;
        self.queue.adopt(q.tracks, q.index, None);
        self.ended = false;
        // Not a new play: an old song version mustn't come back with its video.
        self.playing_as = None;
        self.video_choice = None;
        self.queue_source = None;
        self.queue_list = None;
        self.listened_at = q.watched_at;
        self.audio.send(AudioCmd::Stop);
        self.hold_at_start(&track);
        self.toast(crate::tr!("status-track-from-device", title = track.title.as_str()));
    }

    /// `track` (the current one) waits at its start, paused, without loading audio: Play
    /// starts it as a new play.
    fn hold_at_start(&mut self, track: &Track) {
        self.audio.status.duration_ms.store(track.duration.map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
        self.audio.status.position_ms.store(0, Ordering::Relaxed);
        self.resume_at = Some(Duration::ZERO);
        self.resume_counts = true;
        self.request_art();
        self.show_in_media(track);
        self.backend.request(Req::Lyrics(track.clone()));
    }

    /// Set the sleep timer, or call it off with `None`.
    pub(super) fn set_sleep(&mut self, sleep: Option<Sleep>) {
        self.sleep = sleep;
        self.audio.status.stop_at_end.store(sleep == Some(Sleep::SongEnd), Ordering::Relaxed);
        self.audio.send(AudioCmd::SleepAt(match sleep {
            Some(Sleep::At(at)) => Some(at),
            _ => None,
        }));
    }

    /// Every frame: a timer that has gone off is over (the audio thread paused), and a jam
    /// calls it off, since pausing would pause everyone in it.
    pub(super) fn sync_sleep(&mut self) {
        match self.sleep {
            Some(_) if self.jam.active() => self.set_sleep(None),
            Some(Sleep::At(at)) if at <= std::time::Instant::now() => {
                self.sleep = None;
                // The audio thread's pause doesn't hold back a song still loading: it would
                // start once it came. Call it off, to wait where it was for Play.
                if self.buffering {
                    let at = self.audio.status.position();
                    self.generation += 1;
                    self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
                    self.audio.send(AudioCmd::Stop);
                    self.seek_drag = None;
                    self.resume_counts = at.is_zero();
                    self.hold_interrupted_track(at);
                }
            }
            _ => {}
        }
    }

    /// The song ran out with the sleep timer set to its end: the next song waits at its
    /// start, paused (on Repeat one, or at the end of the queue, this one does).
    pub(super) fn sleep_at_song_end(&mut self) {
        self.set_sleep(None);
        // At the end of what has come of a playlist still loading, `advance` marks the queue
        // to play on when the rest arrives: not while asleep, so this song waits instead.
        if !self.repeats_one() && !self.queue.advance() {
            self.queue.started();
        }
        self.playing_as = None;
        let Some(track) = self.current().cloned() else { return };
        self.hold_at_start(&track);
    }

    pub(super) fn session_json(&self) -> Option<String> {
        let (queue, index) = self.queue.saved()?;
        serde_json::to_string(&Session {
            queue,
            index,
            unshuffled: self.queue.saved_order(),
            mixed: self.queue.saved_mixed(),
            position_ms: self.audio.status.position().as_millis() as u64,
            duration_ms: self.audio.status.duration_ms.load(Ordering::Relaxed),
            listened_at: if self.playing() { crate::unix_secs() } else { self.listened_at },
            playing_as: self.playing_as().cloned(),
            list: self.queue_list.clone(),
        })
        .ok()
    }

    /// The song's download failed partway: pick it up where it stopped from a fresh
    /// stream, rather than letting it end early and skip to the next one. If that keeps
    /// failing, stay on the song, ready to resume from there.
    pub(super) fn recover(&mut self, at: Duration, failure: crate::stream::DownloadFailure) {
        const MAX_RECOVERIES: u32 = 3;
        let reason = failure.reason;
        if failure.offer_backup && self.offer_backup_stream(at) {
            log::warn!("playback interrupted at {at:?} ({reason}); offering the backup stream");
            return;
        }
        if self.recoveries < MAX_RECOVERIES {
            self.recoveries += 1;
            log::warn!("playback interrupted at {at:?} ({reason}); reopening (try {})", self.recoveries);
            self.play_current_at(at, false);
            return;
        }
        log::warn!("playback interrupted at {at:?} ({reason}); giving up");
        self.hold_interrupted_track(at);
        let title = self.current().map(|t| t.title.clone()).unwrap_or_default();
        self.toast(crate::tr!("status-track-disconnected", title = title.as_str()));
    }

    pub(super) fn offer_backup_stream(&mut self, at: Duration) -> bool {
        use super::BackupPrompt;
        if self.backup_stream || self.backup_prompt == BackupPrompt::Dismissed || self.jam.guest() || self.current().is_none() {
            return false;
        }
        self.backup_prompt = BackupPrompt::Open;
        self.skip_streak = 0;
        self.recoveries = 0;
        self.audio.send(AudioCmd::Pause);
        self.hold_interrupted_track(at);
        true
    }

    fn hold_interrupted_track(&mut self, at: Duration) {
        // Stop would also reset the position to 0:00.
        self.audio.status.position_ms.store(at.as_millis() as u64, Ordering::Relaxed);
        self.resume_at = Some(at);
        self.buffering = false;
    }

    pub(super) fn play_current(&mut self) {
        self.recoveries = 0;
        // A new play starts from the setting, not the switch's choice of before.
        self.video_choice = None;
        self.play_current_at(Duration::ZERO, true);
    }

    /// Start the current track, opened directly at `at` so nothing plays from 0:00 first.
    /// `report`: a new play for the account's history (not picking up last session's song).
    pub(super) fn play_current_at(&mut self, at: Duration, report: bool) {
        self.start_current(at, report, Start::Usual);
    }

    /// The video on show, when one is: the music video playing, or the one picked on a
    /// song's switch. Lyrics are timed to the song, so they don't go with it.
    pub(super) fn shown_video(&self) -> Option<&Track> {
        let t = self.playing_track().filter(|t| t.has_video() && !self.jam.active())?;
        (self.video_on() || self.playing_as().is_some()).then_some(t)
    }

    /// What the Song/Video switch shows picked: on a song, whether its music video plays
    /// in its place; on a video, this play's Video choice (or the setting).
    pub(super) fn video_picked(&self) -> bool {
        match self.current() {
            Some(t) if !t.has_video() => self.playing_as().is_some(),
            Some(_) => self.video_choice().unwrap_or(self.show_video && self.playing_as().is_none()),
            None => self.show_video,
        }
    }

    /// The current song's music video, for its Song/Video switch. Asked for the first
    /// time it's wanted, once per song.
    pub(super) fn song_video(&mut self) -> Option<&crate::ytm::MusicVideo> {
        let t = self.current().filter(|t| !t.has_video() && !self.jam.active())?;
        if !self.music_videos.contains_key(&t.id) {
            let t = t.clone();
            if self.music_videos.len() >= 1000 {
                self.music_videos.clear();
            }
            if let Some(id) = &t.stands_for {
                // A video liked on YouTube, listed as its matched song: that video is its own.
                let video = Track { id: id.clone(), video: true, stands_for: None, ..t.clone() };
                self.music_videos.insert(t.id, Some(crate::ytm::MusicVideo { video, offset_ms: 0 }));
            } else {
                self.music_videos.insert(t.id.clone(), None);
                self.backend.request(Req::MusicVideo(t));
                return None;
            }
        }
        let found = self.current().and_then(|t| self.music_videos.get(&t.id))?.as_ref()?;
        (!(self.hide_explicit && found.video.explicit)).then_some(found)
    }

    /// Where the current track is: where it's to start from when it's waiting to (a
    /// switch made while paused), or the player's position.
    fn current_at(&self) -> Duration {
        self.resume_at.unwrap_or_else(|| self.audio.status.position())
    }

    /// How far the music video playing for the current song runs ahead of the song.
    fn video_offset(&self) -> i64 {
        let (Some(song), Some(video)) = (self.current(), self.playing_as()) else { return 0 };
        self.music_videos.get(&song.id).and_then(Option::as_ref).filter(|m| m.video.id == video.id).map_or(0, |m| m.offset_ms)
    }

    /// From its video to its song version, at about the same place.
    pub(super) fn play_song_version(&mut self) {
        self.choose_video(false);
        // No song version to play (a liked video, "Songs not videos" off, a jam): Song just
        // hides the video, and the audio goes on.
        if !has_song_version(self.play_songs, self.current().is_some_and(|t| t.music_video), self.jam.active()) {
            return;
        }
        let at = self.audio.status.position();
        if self.playing() || self.buffering {
            self.start_current(at, false, Start::Swap);
        } else {
            self.resume_at = Some(at);
            self.resume_as_song = true;
        }
    }

    /// From a song to its music video, at the same place in the song: the video stands
    /// in for it as a song version does for a video, so it's the same play.
    pub(super) fn play_music_video(&mut self) {
        if self.playing_as().is_some() {
            return;
        }
        let Some(found) = self.song_video().cloned() else { return };
        let Some(listed) = self.current_id().map(str::to_owned) else { return };
        self.choose_video(true);
        let at = shifted(self.current_at(), found.offset_ms);
        self.playing_as = Some(PlayingAs { generation: self.generation, listed, song: found.video });
        if self.playing() || self.buffering {
            self.start_current(at, false, Start::Swap);
        } else {
            self.resume_at = Some(at);
        }
    }

    /// How far the playlist playing has got, for its Resume: not with a song that joined the
    /// queue after it (autoplay's, or one played next), nor shuffled, nor in a jam's shared
    /// queue.
    fn note_list_place(&mut self, id: &str) {
        if let Some(crate::model::Target::Playlist(list)) = &self.queue_source
            && !self.queue.plays_elsewhere()
            && !self.queue.shuffled()
            && !self.jam.active()
        {
            self.left_lists.note(list, id);
        }
    }

    /// `Swap`: the same play going on as its song version or its music video, from `at`.
    fn start_current(&mut self, at: Duration, report: bool, start: Start) {
        let kept = matches!(start, Start::Kept);
        let swap = (std::mem::take(&mut self.resume_as_song) && !kept) || matches!(start, Start::Swap);
        let picked = std::mem::take(&mut self.picked) && std::env::var_os("YTM_SMOKE").is_none();
        self.note_where_left();
        // Noted again once it's playing: one that fails to start has got nowhere.
        self.left_from = None;
        let Some(track) = self.current().cloned() else { return };
        self.note_list_place(&track.id);
        // A link's time goes before where it was left (#597).
        let linked = if at.is_zero() && !swap && !kept { self.link_start(&track.id, track.duration) } else { None };
        // A long track picked again picks up where it was left (not in a jam, which plays
        // at the host's position). Come to by Next, the queue or radio, it starts over.
        let resumed = (linked.is_none() && picked && at.is_zero() && report && !swap && !self.jam.active()).then(|| self.resume.at(&track.id)).flatten();
        let at = resumed.unwrap_or(at);
        // Picking up mid-song (a resume, a download that broke off): the position is the
        // song version's when one was playing, so that goes on; a music video stays one.
        // Likewise a song's music video.
        let carried = if kept || (at.is_zero() && !swap) || self.jam.active() { None } else { self.playing_as().cloned() };
        // A link's time is a new play starting partway in: no picking up, as from 0:00.
        let from = linked.unwrap_or(at);
        self.queue.started();
        self.clear_staged();
        self.clear_automix();
        self.art_transition = None;
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        let before = self.generation;
        self.generation = self.alloc_generation();
        self.queue.expect_playback(self.generation);
        // The same play going on (a download that broke off, a video swapped for its song):
        // Last.fm and ListenBrainz have heard of it, and it may have been scrobbled.
        if !report
            && let Some((g, _)) = &mut self.scrobble
            && *g == before
        {
            *g = self.generation;
        }
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        let shown = carried.clone().unwrap_or_else(|| track.clone());
        self.audio.status.duration_ms.store(shown.duration.map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
        // A song running into the next crossfades (so does Next, when that's switched
        // on); going back or picking a song cuts over.
        self.audio.send(if self.handoff && from.is_zero() { AudioCmd::Handoff } else { AudioCmd::Stop });
        self.audio.send(AudioCmd::Warm);
        self.buffering = true;
        self.seek_drag = None;
        // A carried song version goes with its music video, which plays if the song won't.
        // A kept row uses the current preference even when its play starts partway in.
        let song_of = if carried.is_none() && (at.is_zero() || swap || kept) { self.song_of_current(&track) } else { None };
        self.playing_as = carried.clone().map(|song| PlayingAs { generation: self.generation, listed: track.id.clone(), song });
        self.backend.request(Req::Play { video_id: track.id.clone(), generation: self.generation, at: from, report, song_of, song: carried.map(Box::new) });
        self.show_in_media(&shown);
        if let Some(m) = &mut self.media {
            m.start(from);
        }
        // Background art follows the track; lyrics and segments, what plays.
        self.request_art();
        self.refresh_lyrics(shown);
        self.top_up();
        if let Some(at) = resumed {
            self.toast(crate::tr!("status-resumed-at", time = super::fmt_time(at.as_secs() as u32)));
        }
    }

    /// Where the track playing was left, for a long one to pick up from there next time.
    /// Not while it's still loading, which hasn't got anywhere yet, nor in a jam's guest,
    /// which plays at the host's position.
    pub(super) fn note_where_left(&mut self) {
        let Some(id) = self.left_from.clone() else { return };
        let at = self.current_at().as_secs() as u32;
        let duration = (self.audio.status.duration_ms.load(Ordering::Relaxed) / 1000) as u32;
        if self.buffering || duration == 0 || self.jam.guest() {
            return;
        }
        self.resume.note(&id, at, duration);
    }

    /// The track playing played to its end: it starts from the top next time.
    pub(super) fn left_at_end(&mut self) {
        if let Some(id) = self.left_from.take() {
            self.resume.forget(&id);
        }
    }

    /// The playing track's title, artist and length for the system's media controls,
    /// with the listed track's art (what the app shows too).
    pub(super) fn show_in_media(&mut self, shown: &Track) {
        let Some(track) = self.current().cloned() else { return };
        let Some(m) = &mut self.media else { return };
        // Windows fetches a cover URL on its own, through its own proxy setting only.
        let by_url = matches!(crate::proxy::active(), crate::proxy::Setting::System);
        let art = backend::art_url(&track);
        m.set_track(&shown.title, &shown.artist_line(), shown.album.as_ref().map(|a| a.name.as_str()), art.as_deref().filter(|_| by_url), shown.duration);
        if !by_url && let Some(url) = art {
            self.fetch_media_cover(track.id.clone(), url);
        }
    }

    /// Lyrics and SponsorBlock segments for `playing`, which timing is its own.
    pub(super) fn refresh_lyrics(&mut self, playing: Track) {
        self.lyrics = None;
        self.lyrics_extras = None;
        self.extras_asked = None;
        self.lyric_view.reset();
        self.backend.request(Req::Lyrics(playing));
        self.segments = None;
        self.request_segments();
    }

    /// Keep the queue topped up so autoplay never stalls at the end; a playlist still
    /// coming in goes first.
    pub(super) fn top_up(&mut self) {
        if self.autoplay && self.radio_pending.is_none() && !self.jam.guest() && self.queue.fill.is_none() && self.queue.at_end() && self.queue.repeat != Repeat::All
            && let Some(t) = self.current().cloned()
        {
            self.ask_radio(t, None);
            self.radio_top_up = Some(self.radio_asks);
        }
    }

    pub(crate) fn set_eq(&self) {
        self.audio.set_eq(self.eq_on, &self.eq_gains, self.eq_no_clip);
    }

    /// Every frame: a jam starting or ending changes it too. Normal in a jam, where
    /// everyone hears the same song at the same moment (and no reverb, which is only
    /// for here: downloads don't get it either). Fast with the pitch kept, the
    /// transpose can only go so low; it's held there, so what's shown is what's heard.
    pub(super) fn sync_tempo(&mut self) {
        let normal = self.jam.active() || !self.tempo_on;
        if !normal {
            self.transpose = self.transpose.max(crate::audio::tempo::lowest_semitones(self.speed, self.keep_pitch));
        }
        self.audio.set_speed(if normal { 1.0 } else { self.speed });
        self.audio.set_keep_pitch(self.keep_pitch);
        self.audio.set_pitch(if normal { 0 } else { self.transpose });
        self.audio.set_reverb(if normal { 0 } else { self.reverb }, self.reverb_room);
    }

    /// Speed, transpose or reverb moved off normal.
    pub(super) fn tempo_changed(&self) -> bool {
        (self.speed - 1.0).abs() > 0.001 || self.transpose != 0 || self.reverb > 0
    }

    pub(crate) fn set_crossfade(&mut self) {
        if self.crossfade {
            self.clear_staged();
        }
        self.audio.set_crossfade(if self.crossfade { self.crossfade_secs } else { 0 });
    }

    pub(crate) fn set_gapless(&mut self) {
        if !self.gapless {
            self.clear_staged();
        }
        self.audio.set_gapless(self.gapless);
    }

    pub(super) fn pipeline_config(&self) -> crate::audio::automix::models::PipelineConfig {
        crate::audio::automix::models::PipelineConfig {
            mix_mode: self.automix_mode,
            pipeline_mode: self.automix_pipeline,
            threads: self.automix_threads,
            hw_accel: self.automix_hw_accel,
        }
    }

    pub(crate) fn sync_automix_pipeline(&mut self, mode_changed: bool) {
        self.backend.set_automix_config(self.pipeline_config(), mode_changed);
        if mode_changed && self.automix_active() {
            self.clear_automix();
            self.sync_automix();
        }
    }

    pub(super) fn automix_active(&self) -> bool {
        self.automix && matches!(self.automix_model_state, crate::audio::automix::models::ModelState::Ready)
    }

    pub(crate) fn set_automix(&mut self) {
        let active = self.automix_active();
        if active {
            self.clear_staged();
        } else {
            self.clear_automix();
        }
        self.audio.set_automix(active);
        if active {
            self.sync_automix();
        }
    }

    fn alloc_generation(&mut self) -> u64 {
        self.gen_counter += 1;
        self.gen_counter
    }

    /// What track gapless handoff should stage after the current song. Returns `None` at
    /// the end of a playlist still loading (`queue.fill.is_some()`), where `Queue::advance`
    /// waits for more tracks instead of wrapping on Repeat All.
    fn gapless_next(&self, repeat_one: bool) -> Option<&Track> {
        let track = if repeat_one {
            self.current()
        } else if self.queue.fill.is_some() && self.queue.at_end() {
            None
        } else {
            self.queue.upcoming()
        }?;
        (!(self.hide_explicit && track.explicit)).then_some(track)
    }

    /// Stage the next track's decoder ahead of the current song's end for gapless handoff.
    pub(super) fn stage_next(&mut self, after: u64) {
        if after != self.generation || !self.gapless || self.crossfade || self.automix_active() || self.jam.guest() || !self.audio.status.started(after) {
            return;
        }
        // A-B repeat goes back before the end: no next song to fetch on every pass.
        if self.ab_stretch().is_some() {
            return;
        }
        let repeat_one = self.repeats_one();
        let Some(track) = self.gapless_next(repeat_one).cloned() else { return };
        let song_of = self.song_of(&track);
        let generation = self.alloc_generation();
        let fallback_duration_ms = track.duration.map_or(0, |d| d as u64 * 1000);
        self.audio.status.staged_gen.store(generation, Ordering::Release);
        self.staged = Some(StagedNext { after, generation, repeat_one, want_song: song_of.is_some(), track: track.clone(), song: None });
        self.backend.request(Req::StageNext { video_id: track.id, after, generation, song_of, fallback_duration_ms });
    }

    /// Drop any staged gapless next track (when the queue, repeat/shuffle, or settings change).
    pub(super) fn clear_staged(&mut self) {
        if self.staged.take().is_some() {
            self.audio.status.staged_gen.store(0, Ordering::Release);
            self.audio.send(AudioCmd::ClearNext);
        }
    }

    /// Every frame: keep gapless staging aligned with what plays next.
    pub(super) fn sync_staged(&mut self) {
        let Some(staged) = &self.staged else { return };
        let repeat_one = self.repeats_one();
        let expected = self.gapless_next(repeat_one);
        let matches = self.gapless
            && !self.crossfade
            && !self.automix_active()
            && !self.jam.guest()
            && staged.after == self.generation
            && staged.repeat_one == repeat_one
            && expected.is_some_and(|t| t.id == staged.track.id && self.wants_song_version(t) == staged.want_song);
        if !matches {
            self.clear_staged();
        }
    }

    /// Clear any pending Automix plan, schedule, or pre-staged track.
    pub(super) fn clear_automix(&mut self) {
        self.automix_plan_requested = None;
        self.automix_plan = None;
        self.art_transition = None;
        if self.automix_staged.take().is_some() {
            self.audio.status.automix_staged_gen.store(0, Ordering::Release);
        }
        self.audio.send(AudioCmd::ClearAutomix);
    }

    /// Active calculated Automix transition plan for the currently playing track.
    pub(super) fn automix_window(&self) -> Option<&crate::audio::automix::planner::MixPlan> {
        self.automix_active()
            .then_some(&self.automix_plan)
            .and_then(|slot| slot.as_ref())
            .filter(|(g, _)| *g == self.generation)
            .map(|(_, plan)| plan)
    }

    /// Frame-by-frame artwork dissolve progress (`0.0..1.0`) synchronized with the live audio clock.
    pub(super) fn art_transition_progress(&self) -> Option<f32> {
        if !self.automix_art_transition {
            return None;
        }
        let tr = self.art_transition.as_ref()?;
        if tr.generation != self.generation || self.current_id() != Some(tr.to_id.as_str()) {
            return None;
        }
        let pos_ms = self.audio.status.position_smooth().as_secs_f64() * 1000.0;
        art_dissolve_alpha(pos_ms, tr.in_ms, tr.duration_ms)
    }

    /// Pre-fetch and decode the upcoming track's cover into the texture cache ahead of a transition.
    pub(super) fn prepare_automix_art(&self, ctx: &egui::Context) {
        if !self.automix_art_transition || !self.automix_active() {
            return;
        }
        let thumbs = self
            .automix_staged
            .as_ref()
            .map(|s| s.track.thumbs.as_slice())
            .or_else(|| {
                self.automix_window()
                    .and_then(|_| self.gapless_next(self.repeats_one()))
                    .map(|t| t.thumbs.as_slice())
            });
        if let Some(thumbs) = thumbs.filter(|t| !t.is_empty()) {
            super::widgets::warm_cover(ctx, thumbs);
        }
    }

    /// Keep local Automix planning and staging synchronized with queue/playback state.
    pub(super) fn sync_automix(&mut self) {
        let can_automix = self.automix_active()
            && !self.jam.guest()
            && self.sleep != Some(super::Sleep::SongEnd)
            && self.ab_stretch().is_none();
        if !can_automix {
            if self.automix_plan_requested.is_some() || self.automix_staged.is_some() {
                self.clear_automix();
            }
            return;
        }
        if let Some(st) = &self.automix_staged {
            let expected = self.gapless_next(st.repeat_one);
            let matches = st.after == self.generation
                && st.repeat_one == self.repeats_one()
                && expected.is_some_and(|t| t.id == st.track.id && self.wants_song_version(t) == st.want_song);
            if !matches {
                self.clear_automix();
            }
        }
        if self.generation == 0 || !self.audio.status.started(self.generation) {
            return;
        }
        let repeat_one = self.repeats_one();
        let (Some(cur), Some(next)) = (self.current().cloned(), self.gapless_next(repeat_one).cloned()) else {
            if self.automix_plan_requested.is_some() || self.automix_staged.is_some() {
                self.clear_automix();
            }
            return;
        };
        let key = (self.generation, cur.id.clone(), next.id.clone(), self.automix_mode);
        if self.automix_plan_requested.as_ref() != Some(&key) {
            if self.automix_plan_requested.is_some() || self.automix_staged.is_some() {
                self.clear_automix();
            }
            let pos_ms = self.audio.status.position().as_millis() as u64;
            let dur_a_ms = self.audio.status.duration().map_or_else(
                || cur.duration.map_or(0, |d| d as u64 * 1000),
                |d| d.as_millis() as u64,
            );
            if !automix_ready_to_plan(self.automix_mode, pos_ms, dur_a_ms) {
                return;
            }
            self.automix_plan_requested = Some(key);
            let dur_b_ms = next.duration.map_or(0, |d| d as u64 * 1000);
            let song_of_a = self.song_of(&cur);
            let song_of_b = self.song_of(&next);
            let pipeline = self.pipeline_config();
            log::debug!(
                "automix: requesting PlanAutomix for gen {} ({} -> {}) at pos={}ms/{}ms [{:?}]",
                self.generation,
                cur.id,
                next.id,
                pos_ms,
                dur_a_ms,
                pipeline.mix_mode
            );
            self.backend.request(Req::PlanAutomix {
                gen_a: self.generation,
                id_a: cur.id,
                song_of_a,
                dur_a_ms,
                next_id: next.id,
                song_of_b,
                dur_b_ms,
                pipeline,
            });
        }
    }

    pub(super) fn on_automix_plan(&mut self, gen_a: u64, next_id: String, plan: Option<crate::audio::automix::planner::MixPlan>) {
        if gen_a != self.generation
            || !self.automix_active()
            || self.jam.guest()
            || self.sleep == Some(super::Sleep::SongEnd)
            || self.ab_stretch().is_some()
        {
            return;
        }
        let Some(expected) = self.gapless_next(self.repeats_one()) else { return };
        if expected.id != next_id {
            return;
        }
        if let Some(plan) = plan {
            self.automix_plan = Some((gen_a, plan.clone()));
            self.audio.send(AudioCmd::ScheduleAutomix { generation: gen_a, plan });
        } else {
            self.automix_plan = None;
        }
    }

    pub(super) fn stage_automix(&mut self, after: u64, plan: crate::audio::automix::planner::MixPlan) {
        if after != self.generation
            || !self.automix_active()
            || self.jam.guest()
            || self.sleep == Some(super::Sleep::SongEnd)
            || self.ab_stretch().is_some()
            || !self.audio.status.started(after)
        {
            return;
        }
        let repeat_one = self.repeats_one();
        let Some(track) = self.gapless_next(repeat_one).cloned() else { return };
        let song_of = self.song_of(&track);
        let generation = self.alloc_generation();
        let fallback_duration_ms = track.duration.map_or(0, |d| d as u64 * 1000);
        self.audio.status.automix_staged_gen.store(generation, Ordering::Release);
        self.automix_staged = Some(StagedNext {
            after,
            generation,
            repeat_one,
            want_song: song_of.is_some(),
            track: track.clone(),
            song: None,
        });
        self.backend.request(Req::StageAutomix {
            video_id: track.id,
            after,
            generation,
            song_of,
            fallback_duration_ms,
            plan,
        });
    }

    /// Stop an already-started gapless track that has no queue slot to advance into.
    fn stop_untracked_gapless(&mut self) {
        self.art_transition = None;
        self.generation = self.alloc_generation();
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        self.audio.send(AudioCmd::Stop);
        if !self.jam.guest() {
            self.ended = self.queue.at_end();
            if self.ended {
                self.top_up();
            }
        }
    }

    /// The staged gapless track `generation` began playing seamlessly after the previous song:
    /// advance the queue and refresh UI/media/lyrics without touching the audio player.
    pub(super) fn on_gapless_advanced(&mut self, generation: u64) {
        self.sync_staged();
        let staged = self.staged.take().filter(|s| s.generation == generation);
        self.finish_staged_advance(staged, generation, 0, false);
    }

    /// The pre-staged Automix track `generation` transitioned seamlessly at `in_ms`.
    pub(super) fn on_automix_advanced(&mut self, generation: u64, in_ms: u64) {
        let from_thumbs = self.current().map(|t| t.thumbs.clone()).unwrap_or_default();
        let duration_ms = self
            .automix_plan
            .as_ref()
            .filter(|(g, _)| *g == self.generation)
            .map_or(0, |(_, p)| p.duration_ms);
        self.automix_plan_requested = None;
        self.automix_plan = None;
        let staged = self.automix_staged.take().filter(|s| s.generation == generation);
        self.finish_staged_advance(staged, generation, in_ms, true);
        if self.automix_art_transition
            && !from_thumbs.is_empty()
            && duration_ms > 0
            && self.generation == generation
            && let Some(to_id) = self.current_id().map(str::to_owned)
        {
            self.art_transition = Some(super::ArtTransition {
                from_thumbs,
                to_id,
                generation,
                in_ms,
                duration_ms,
            });
        }
    }

    fn finish_staged_advance(&mut self, staged: Option<StagedNext>, generation: u64, in_ms: u64, is_automix: bool) {
        let Some(staged) = staged else {
            // `clear_staged` / `clear_automix` raced with the audio thread's switch: catch up
            // if the engine already advanced to `generation`.
            if self.audio.status.wanted_gen.load(Ordering::Relaxed) == generation {
                self.left_at_end();
                let before = self.generation;
                if !self.jam.guest() {
                    if self.repeats_one() {
                        self.play_current();
                    } else {
                        self.next();
                    }
                }
                if self.generation == before {
                    self.stop_untracked_gapless();
                }
            }
            return;
        };
        if !staged.repeat_one && !self.queue.advance() {
            self.stop_untracked_gapless();
            return;
        }
        self.queue.started();
        self.queue.expect_playback(generation);
        self.queue.confirm_playback(generation);
        self.left_at_end();
        self.left_from = self.current().map(|t| t.id.clone());
        self.generation = generation;
        self.video_choice = None;
        self.recoveries = 0;
        self.skip_streak = 0;
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        self.buffering = false;
        self.seek_drag = None;
        let track = self.current().cloned().unwrap_or(staged.track);
        self.note_list_place(&track.id);
        let shown = match staged.song {
            Some(song) => {
                let song = Track { album: song.album.or(track.album.clone()), thumbs: if song.thumbs.is_empty() { track.thumbs.clone() } else { song.thumbs }, ..song };
                self.playing_as = Some(PlayingAs { generation, listed: track.id.clone(), song: song.clone() });
                song
            }
            None => {
                self.playing_as = None;
                track
            }
        };
        if is_automix {
            self.backend.request(Req::AutomixStarted { video_id: shown.id.clone(), generation });
        } else {
            self.backend.request(Req::GaplessStarted { video_id: shown.id.clone(), generation });
        }
        self.show_in_media(&shown);
        if let Some(m) = &mut self.media {
            m.start(Duration::from_millis(in_ms));
        }
        self.request_art();
        self.refresh_lyrics(shown);
        self.top_up();
        self.prefetch_next();
        self.sync_automix();
    }

    /// `t` is explicit while those are hidden: it won't play, and the toast says why.
    pub(super) fn explicit_hidden(&mut self, t: &Track) -> bool {
        let hidden = self.hide_explicit && t.explicit;
        if hidden {
            self.toast(crate::tr!("status-explicit-skipped"));
        }
        hidden
    }

    /// Repeat One replays the song, unless it's an explicit one left to finish when those
    /// were hidden.
    pub(super) fn repeats_one(&self) -> bool {
        self.queue.repeat == Repeat::One && !self.current().is_some_and(|t| self.hide_explicit && t.explicit)
    }

    /// Applies Settings › Playback › Find speakers on your network: on, speakers are looked
    /// for; off, they're forgotten, and ones playing hand the music back to Windows' default
    /// device.
    pub(super) fn set_local_network(&mut self) {
        use crate::destination::{self, Destination};
        destination::set_allowed(self.local_network);
        if self.local_network {
            destination::discover();
        } else if self.destination.is_remote() {
            self.destination = Destination::default();
            self.destination_name.clear();
            self.audio.send(crate::audio::AudioCmd::SetDestination(Destination::default()));
        }
    }

    /// Explicit songs hidden or shown again: queued ones go (all but the one playing; a
    /// jam guest's queue is the host's), and YouTube's Restricted Mode applies to what
    /// loads from now on.
    /// Settings › Playback › Show podcasts: Home and the library are asked for again, with
    /// or without them.
    pub(super) fn set_show_podcasts(&mut self) {
        crate::ytm::set_podcasts(self.show_podcasts);
        if !self.show_podcasts && self.page == super::Page::Library(super::LibTab::Podcasts) {
            self.page = super::Page::Library(super::LibTab::Playlists);
        }
        self.search = None;
        self.home_mood = false;
        self.request_home(None);
        if self.logged_in {
            self.backend.request(Req::Library);
        }
    }

    /// Settings › Song info: what's on screen is asked for again in the new language.
    pub(super) fn set_locale(&mut self) {
        self.backend.set_locale(self.locale);
        self.search = None;
        self.scoped.clear();
        self.mood = None;
        self.lists.outdate();
        self.home_mood = false;
        self.request_home(None);
        if self.logged_in {
            self.backend.request(Req::Library);
        }
    }

    pub(super) fn set_hide_explicit(&mut self) {
        self.queue.hide_explicit = self.hide_explicit;
        self.find.hide_explicit = self.hide_explicit;
        if !self.jam.guest() {
            self.queue.drop_explicit();
            // What was fetched ahead may have gone.
            self.prefetch_next();
        }
        self.backend.set_hide_explicit(self.hide_explicit, self.restricted_mode);
    }

    /// Ask SponsorBlock about the playing song, when that's switched on.
    pub(super) fn request_segments(&mut self) {
        if !self.sponsorblock || self.segments.is_some() {
            return;
        }
        // What plays: a song version's segments are its own.
        let Some(video_id) = self.playing_id().map(str::to_owned) else { return };
        self.backend.request(Req::Segments { video_id });
    }

    /// Jump over a SponsorBlock segment once playback is inside it; one that runs to the
    /// end finishes the song. A guest in a jam follows the host, who does the skipping.
    pub(super) fn skip_segments(&mut self, ctx: &egui::Context, now: f64) {
        if !self.sponsorblock || self.jam.guest() || self.resume_at.is_some() || self.buffering || !self.playing() {
            return;
        }
        let Some((id, segs)) = &self.segments else { return };
        // A seek takes a moment to show in the position: don't send it twice.
        if self.playing_id() != Some(id.as_str()) || now - self.segment_skipped < 1.5 {
            return;
        }
        // The stream's own length: the song row's can be another cut's (the song's,
        // where the video plays), and a segment marked on another cut skips wrong.
        let Some(duration) = self.audio.status.duration().map(|d| d.as_secs_f64()) else { return };
        let pos = self.audio.status.position().as_secs_f64();
        // Not one an A-B loop starts in: picked to be heard, and skipped it'd only go back there.
        let from = self.ab_stretch().map(|(start, _)| start);
        let mut segs = segs.iter().filter(|s| s.fits(duration) && !from.is_some_and(|a| a >= s.start && a < s.end));
        let Some(seg) = segs.clone().find(|s| pos >= s.start && pos < s.end - 0.3).copied() else {
            // Wake up for the next one even when nothing else repaints.
            if let Some(next) = segs.find(|s| s.start > pos) {
                ctx.request_repaint_after(Duration::from_secs_f64(next.start - pos + 0.05));
            }
            return;
        };
        self.segment_skipped = now;
        log::info!("sponsorblock: skipping {:.1}–{:.1} s", seg.start, seg.end);
        match self.ab_stretch() {
            // With A-B repeat, a skip to its end or past goes back to its start, as reaching
            // the end would; any other stays in the song, which doesn't finish while it loops.
            Some((start, end)) if pos >= end || seg.end >= end => self.loop_back(start),
            None if seg.end >= duration - 1.0 => {
                if self.repeats_one() {
                    self.play_current();
                } else {
                    self.next();
                }
            }
            _ => self.audio.send(AudioCmd::Seek(Duration::from_secs_f64(seg.end))),
        }
    }

    /// Fetch whatever plays after the current track so skipping is instant.
    pub(super) fn prefetch_next(&self) {
        if let Some(t) = self.queue.upcoming()
            && self.staged.as_ref().is_none_or(|s| s.track.id != t.id)
        {
            self.backend.request(Req::Prefetch { video_id: t.id.clone(), song_of: self.song_of(t) });
        }
    }

    pub(super) fn next(&mut self) {
        if self.jam.guest() {
            return jam::request(self, crate::jam::Cmd::Skip);
        }
        if !self.queue.advance() {
            return;
        }
        let ending = self.handoff;
        self.handoff = ending || self.crossfade_skips;
        self.play_current();
        self.handoff = ending;
    }

    pub(super) fn skip_disliked(&mut self) {
        if self.jam.guest() {
            return;
        }
        let generation = self.generation;
        // With just this track in the queue, Repeat all would play it again.
        if self.queue.repeat != Repeat::All || self.queue.entries.len() > 1 || self.queue.fill.is_some() {
            self.next();
        }
        if self.generation == generation {
            // Nothing to advance to yet. Cancel a buffered play too, and carry on
            // if more of the playlist or an autoplay queue arrives.
            self.note_where_left();
            self.left_from = None;
            self.clear_staged();
            self.clear_automix();
            self.generation = self.alloc_generation();
            self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
            self.audio.send(AudioCmd::Stop);
            self.buffering = false;
            self.seek_drag = None;
            self.resume_at = Some(Duration::ZERO);
            self.resume_counts = true;
            self.ended = true;
            self.top_up();
        }
    }

    pub(super) fn prev(&mut self) {
        if self.jam.guest() {
            return jam::request(self, crate::jam::Cmd::Prev);
        }
        if self.audio.status.position() > Duration::from_secs(3) {
            self.seek_to(Duration::ZERO);
            return;
        }
        if self.queue.back() {
            self.play_current();
        }
    }

    pub(super) fn seek_to(&mut self, at: Duration) {
        self.seek_wheel_seeked(at.as_secs_f32());
        if self.resume_at.is_some() {
            // Restored but not loaded yet (nothing for the player to seek): move the start point instead.
            self.resume_at = Some(at);
            self.audio.status.position_ms.store(at.as_millis() as u64, Ordering::Relaxed);
        } else {
            self.audio.send(AudioCmd::Seek(at));
        }
    }

    pub(super) fn toggle(&mut self) {
        self.offline_play_pending = None;
        if self.queue.index.is_none() {
            return;
        }
        if self.jam.guest() {
            return jam::request(self, crate::jam::Cmd::Toggle);
        }
        if let Some(at) = self.resume_at {
            // Last session's song, already counted when it started then (unless it was
            // another device's).
            let report = std::mem::take(&mut self.resume_counts);
            self.play_current_at(at, report);
            return;
        }
        let playing = self.playing();
        // The media controls catch up in `logic` once the player has switched.
        self.audio.send(if playing { AudioCmd::Pause } else { AudioCmd::Resume });
    }

    /// The Shuffle button: on, or off putting the queue back in order (see `Queue::toggle_shuffle`).
    pub(super) fn toggle_shuffle(&mut self) {
        if self.jam.guest() {
            return self.toast(crate::tr!("jam-host-only-shuffle"));
        }
        // An order of the host's own, which By listener would undo.
        self.jam.order = super::jam::Order::Added;
        let unplayed_only = self.shuffle_unplayed_albums && matches!(&self.queue_source, Some(crate::model::Target::Album(_)));
        self.queue.toggle_shuffle_with_history(unplayed_only);
        self.smart_mix();
        // Waiting at the end for a playlist's next page, with songs after this one now.
        if !self.queue.at_end() && self.queue.fill.as_mut().is_some_and(|f| std::mem::take(&mut f.ran_out)) {
            return self.next();
        }
        // Off can leave the song playing last, so autoplay's songs are wanted now.
        self.top_up();
        self.prefetch_next();
    }
}

/// `at` moved by `ms`, not before the start.
fn shifted(at: Duration, ms: i64) -> Duration {
    Duration::from_millis((at.as_millis() as i64).saturating_add(ms).max(0) as u64)
}

/// Defer Automix analysis past Track A's startup decoding/buffering so playback start has
/// zero extra CPU spike, while starting plenty early before each `MixMode`'s search window.
fn automix_ready_to_plan(
    mode: crate::audio::automix::models::MixMode,
    pos_ms: u64,
    dur_a_ms: u64,
) -> bool {
    use crate::audio::automix::models::MixMode;
    if dur_a_ms == 0 || dur_a_ms <= 30_000 {
        return pos_ms >= 3_000;
    }
    let gate_ms = match mode {
        MixMode::FullDj => (dur_a_ms * 8 / 100).clamp(8_000, 14_000),
        MixMode::MidWay => (dur_a_ms * 30 / 100).clamp(10_000, 70_000),
        MixMode::SongContext => dur_a_ms.saturating_sub(80_000).max(8_000),
    };
    pos_ms >= gate_ms
}

/// Synchronize artwork dissolve alpha (`0.0..1.0`) with the live audio playback clock.
/// Returns `None` once the timed reveal finishes (`raw >= 1.0`) or if `duration_ms == 0`.
pub(super) fn art_dissolve_alpha(pos_ms: f64, in_ms: u64, duration_ms: u32) -> Option<f32> {
    if duration_ms == 0 {
        return None;
    }
    let raw = ((pos_ms - in_ms as f64) / f64::from(duration_ms)).clamp(0.0, 1.0) as f32;
    if raw >= 1.0 {
        return None;
    }
    Some(raw * raw * (3.0 - 2.0 * raw))
}

#[cfg(test)]
mod tests {
    use super::{
        art_dissolve_alpha, as_song_version, automix_ready_to_plan, has_song_version,
        has_stand_in, shows_video_switch, video_on,
    };

    /// "Songs only", as Now playing works it out: songs, not videos, with no liked video
    /// behind.
    fn songs_only(play_songs: bool, setting: bool, stands_for: bool) -> bool {
        play_songs && !setting && !stands_for
    }

    #[test]
    fn the_switch_choice_is_apart_from_the_setting() {
        // Show music videos on, Song picked on a music video: the video still plays as its
        // song, but the setting stays on and the switch stays to pick Video again (#675).
        assert!(!video_on(true, Some(false)));
        assert!(as_song_version(true, true, Some(false), true, false));
        // A plain upload has no song version to switch to.
        assert!(!as_song_version(true, true, Some(false), false, false));
        assert!(shows_video_switch(false, Some(false), true, true, false, false));
        // A song whose music video was playing, then Song: the switch stays too.
        assert!(shows_video_switch(false, Some(false), false, false, true, false));

        // Show music videos off, Video picked for this play: it plays its video, and a new
        // play goes back to its song.
        assert!(video_on(false, Some(true)));
        assert!(!as_song_version(true, false, Some(true), true, false));
        assert!(shows_video_switch(songs_only(true, false, false), Some(true), true, false, false, false));
    }

    #[test]
    fn song_on_a_video_with_no_song_version_hides_the_video() {
        // A plain video upload, a music video with "Songs not videos" off, and one in a jam
        // have nothing to swap to: Song only records the choice (the setting stays on), the
        // video is hidden and the switch shows Song.
        for (play_songs, music_video, jam) in [(true, false, false), (false, true, false), (true, true, true)] {
            assert!(!has_song_version(play_songs, music_video, jam));
            assert!(!video_on(true, Some(false)));
            assert!(!as_song_version(play_songs, true, Some(false), music_video, jam));
        }
        // A music video with a song version does swap.
        assert!(has_song_version(true, true, false));
        // Video again shows it.
        assert!(video_on(true, Some(true)));
    }

    #[test]
    fn without_a_choice_a_new_play_follows_the_setting() {
        assert!(video_on(true, None));
        assert!(!as_song_version(true, true, None, true, false));
        assert!(!video_on(false, None));
        assert!(as_song_version(true, false, None, true, false));
        // Off: an ordinary song keeps no switch, but a music video keeps its own, and a
        // song standing in for a liked video is that video's too.
        assert!(!shows_video_switch(songs_only(true, false, false), None, false, false, true, false));
        assert!(shows_video_switch(songs_only(true, false, false), None, true, false, false, false));
        assert!(shows_video_switch(songs_only(true, false, true), None, false, false, true, false));
        // A video playing as a stand-in keeps the switch, and so does a side chosen this
        // play after Song.
        assert!(shows_video_switch(songs_only(true, false, false), None, false, true, false, false));
        assert!(shows_video_switch(songs_only(true, false, false), Some(false), false, false, false, false));
        // "Songs not videos" off: no song version, though the switch can still show.
        assert!(!as_song_version(false, false, Some(false), true, false));
        // A jam has neither side.
        assert!(!shows_video_switch(songs_only(true, true, false), Some(false), true, true, true, true));
    }

    #[test]
    fn a_video_whose_song_is_on_show_has_a_listed_upload_to_return_to() {
        // Choosing Video again right after Song must restart the video, not early-return
        // because `playing_as` hasn't been set by the response yet (#675).
        assert!(has_stand_in(false, true));
        assert!(has_stand_in(true, false));
        // Already playing the listed upload: nothing to restart.
        assert!(!has_stand_in(false, false));
    }

    #[test]
    fn automix_planning_defers_past_track_startup() {
        use crate::audio::automix::models::MixMode;
        let dur = 200_000;
        // At t = 2s, no mode fires immediately on startup.
        for mode in MixMode::ALL {
            assert!(!automix_ready_to_plan(mode, 2_000, dur), "{mode:?} fired too early");
        }
        // Full DJ fires past startup settle (~14s on 200s track).
        assert!(!automix_ready_to_plan(MixMode::FullDj, 8_000, dur));
        assert!(automix_ready_to_plan(MixMode::FullDj, 15_000, dur));
        // Mid way waits until ~30% (60s) before the final 33% zone.
        assert!(!automix_ready_to_plan(MixMode::MidWay, 30_000, dur));
        assert!(automix_ready_to_plan(MixMode::MidWay, 62_000, dur));
        // Song context waits until ~80s before the end (120s on a 200s track).
        assert!(!automix_ready_to_plan(MixMode::SongContext, 90_000, dur));
        assert!(automix_ready_to_plan(MixMode::SongContext, 122_000, dur));
    }

    #[test]
    fn art_dissolve_alpha_tracks_audio_clock() {
        assert_eq!(art_dissolve_alpha(10_000.0, 10_000, 0), None);
        assert_eq!(art_dissolve_alpha(9_000.0, 10_000, 8_000), Some(0.0));
        let mid = art_dissolve_alpha(14_000.0, 10_000, 8_000).unwrap();
        assert!((mid - 0.5).abs() < 1e-6);
        let q = art_dissolve_alpha(12_000.0, 10_000, 8_000).unwrap();
        assert!(q > 0.0 && q < 0.5);
        assert_eq!(art_dissolve_alpha(18_000.0, 10_000, 8_000), None);
        assert_eq!(art_dissolve_alpha(20_000.0, 10_000, 8_000), None);
    }
}
