//! Playing the queue: starting songs, Next and Back, pausing and seeking, picking up
//! after a dropped download, SponsorBlock, the art and lyrics that follow a song, and
//! the session kept across launches and devices.

use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::audio::AudioCmd;
use crate::backend::{self, Req};
use crate::link::Link;
use crate::lyrics::{Lyrics, Sync};
use crate::model::Track;

use super::lyrics_time::{blocked, switch_song_to_video, switch_video_to_song};
use super::queue::QueueFill;
use super::{App, PendingSwitchSeek, PlayingAs, Repeat, Session, Sleep, SongLength, StagedNext, VideoTimeline, jam, lyric_prefs, widgets};

/// A later effective length this close to the one already corrected is not asked again:
/// stream durations jitter, and a correction is a full lyrics request. Matches the 3 s
/// change the correction itself treats as material.
const CORRECTION_SETTLED: f64 = 3.0;

/// The one-shot corrected lyrics request a video's non-song timeline can prompt. It is
/// serialized: a request is sent only after the previous lyrics answer arrived, and a
/// source already synced is never asked again.
#[derive(Default)]
pub(super) struct Correction {
    /// The content duration the current (or last) request asked with.
    request_content: Option<u32>,
    in_flight: bool,
    /// The content of the last correction sent.
    used: Option<u32>,
    /// Identifies the request whose answer is still wanted; earlier answers are stale.
    round: u64,
}

impl Correction {
    /// A lyrics request went out with `content` (the video's effective length, if known).
    /// The returned round goes with it and is the only answer `answered` accepts.
    pub(super) fn sent(&mut self, content: Option<u32>) -> u64 {
        self.round += 1;
        self.request_content = content;
        self.in_flight = true;
        self.used = None;
        self.round
    }

    /// Its answer arrived. `false` for an answer to a request a later one superseded.
    pub(super) fn answered(&mut self, round: u64) -> bool {
        if round != self.round {
            return false;
        }
        self.in_flight = false;
        true
    }

    /// The content duration to correct to, when the answer brought no synced source and
    /// the effective length is materially different from what was asked.
    pub(super) fn wanted(&self, effective: f64, raw: Option<u32>, has_synced: bool) -> Option<u32> {
        if self.in_flight || has_synced {
            return None;
        }
        if self.used.is_some_and(|used| (effective - f64::from(used)).abs() <= CORRECTION_SETTLED) {
            return None;
        }
        let requested = self.request_content.or(raw)?;
        ((effective - f64::from(requested)).abs() > 3.0).then(|| effective.round().max(0.0) as u32)
    }

    /// A correction with `content` was sent; returns its round.
    pub(super) fn corrected(&mut self, content: u32) -> u64 {
        self.round += 1;
        self.used = Some(content);
        self.request_content = Some(content);
        self.in_flight = true;
        self.round
    }
}

enum Start {
    Usual,
    Swap,
    Kept,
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
        if self.playing_as().is_none() {
            return;
        }
        let song_pos = self.current_at().as_secs_f64();
        let from_video = self.playing_track().is_some_and(|t| t.has_video());
        let to_video = self.current().is_some_and(|t| t.has_video());
        let offset_ms = self.video_offset();
        let (at, pending, video_id) = if from_video {
            (self.video_to_song_at(self.current_at()), false, None)
        } else if to_video {
            let Some(video) = self.current().cloned() else { return };
            let (at, pending) = self.song_to_video_at(self.current_at(), &video, offset_ms);
            (at, pending, Some(video.id))
        } else {
            (shifted(self.current_at(), -offset_ms), false, None)
        };
        self.playing_as = None;
        self.video_mode = !from_video && to_video;
        if self.playing() || self.buffering {
            self.play_current_at(at, false);
        } else {
            self.resume_at = Some(at);
        }
        let pending = pending && self.segments_for_video();
        self.pending_switch_seek = video_id.filter(|_| pending).map(|video_id| PendingSwitchSeek { video_id, song_pos, pair_offset_ms: offset_ms });
    }

    pub(super) fn allows_song_versions(&self) -> bool {
        self.play_songs && !self.show_video && !self.jam.active()
    }

    /// Whether queue playback should prefer video versions: the picture is on, or the
    /// last play was a video and the listener keeps video versions going.
    pub(super) fn in_video_mode(&self) -> bool {
        queue_video_mode(self.video_mode_carry, self.show_video, self.video_mode, self.jam.active())
    }

    fn wants_song_version(&self, t: &Track, force: bool) -> bool {
        song_version_wanted(self.play_songs, self.show_video, self.jam.active(), t.music_video, force)
    }

    /// `t`, when it's a music video to play as its song version. Not in a jam: everyone
    /// there plays the host's exact upload at the host's position.
    pub(super) fn song_of(&self, t: &Track) -> Option<Track> {
        self.wants_song_version(t, false).then(|| t.clone())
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
    pub(super) fn play_list_filling(&mut self, tracks: Vec<Track>, start: usize, fill: Option<QueueFill>) {
        // A song opened from a link, say: the next one that isn't explicit plays, if any.
        let hidden = tracks.get(start).is_some_and(|t| self.hide_explicit && t.explicit);
        // Shuffle stays on for the next list (#376), but not in someone else's jam, whose
        // shuffle is the host's.
        let played = if self.jam.guest() { self.queue.replace(tracks, start, fill) } else { self.queue.replace_keeping_shuffle(tracks, start, fill) };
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
        let played = self.queue.replace(tracks, start, None);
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
            cur
        } else {
            self.queue_source = None;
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
    pub(super) fn play_shuffled(&mut self, tracks: Vec<Track>, fill: Option<QueueFill>) {
        let hidden = self.hide_explicit && !tracks.is_empty() && tracks.iter().all(|t| t.explicit);
        let played = self.queue.replace_shuffled(tracks, fill);
        if played {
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
        self.prepare_timeline(&shown);
        self.request_lyrics(shown);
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
        self.queue_source = None;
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
        self.prepare_timeline(track);
        self.request_lyrics(track.clone());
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
        self.play_current_at(Duration::ZERO, true);
    }

    /// Start the current track, opened directly at `at` so nothing plays from 0:00 first.
    /// `report`: a new play for the account's history (not picking up last session's song).
    pub(super) fn play_current_at(&mut self, at: Duration, report: bool) {
        self.start_current(at, report, Start::Usual);
    }

    /// The video on show, when one is: the music video playing, or the one picked on a
    /// song's switch. Its lyrics follow the video's non-song timeline when the segments
    /// are known; otherwise they stay timed to the song.
    pub(super) fn shown_video(&self) -> Option<&Track> {
        let t = self.playing_track().filter(|t| t.has_video() && !self.jam.active())?;
        (self.show_video || self.playing_as().is_some()).then_some(t)
    }

    /// What the Song/Video switch shows picked: on a song, whether its music video plays
    /// in its place; on a video, the Video preference.
    pub(super) fn video_picked(&self) -> bool {
        match self.current() {
            Some(t) if !t.has_video() => self.playing_as().is_some(),
            _ => self.show_video,
        }
    }

    /// The current song's music video, for its Song/Video switch. Asked for the first
    /// time it's wanted, once per song.
    pub(super) fn song_video(&mut self) -> Option<&crate::ytm::MusicVideo> {
        let t = self.current().filter(|t| !t.has_video() && !self.jam.active())?;
        // Artist "Top songs" rows have no length column. The search needs one, so wait
        // for the stream's rather than caching "no video" for a lookup that never ran.
        let t = video_lookup_track(t, self.audio.status.stream_duration(self.generation))?;
        self.request_music_video(t.clone());
        let found = self.music_videos.get(&t.id)?.as_ref()?;
        (!(self.hide_explicit && found.video.explicit)).then_some(found)
    }

    /// In video mode, find the current song's video even when now playing is closed, so
    /// it can take over as soon as its length is known.
    pub(super) fn ensure_current_video(&mut self) {
        if !self.in_video_mode() || self.playing_track().is_some_and(|t| t.has_video()) {
            return;
        }
        let Some(track) = self.current().cloned() else { return };
        if self.music_videos.contains_key(&track.id) {
            return;
        }
        if let Some(track) = video_lookup_track(&track, self.audio.status.stream_duration(self.generation)) {
            self.request_music_video(track);
        }
    }

    /// Ask for (or reuse) a song's music video. A video liked on YouTube and listed as
    /// its matched song needs no lookup.
    fn request_music_video(&mut self, track: Track) {
        if self.music_videos.contains_key(&track.id) {
            return;
        }
        if self.music_videos.len() >= 1000 {
            self.music_videos.clear();
        }
        if let Some(id) = &track.stands_for {
            let video = Track { id: id.clone(), video: true, stands_for: None, ..track.clone() };
            self.music_videos.insert(track.id, Some(crate::ytm::MusicVideo { video, offset_ms: 0 }));
        } else {
            self.music_videos.insert(track.id.clone(), None);
            self.backend.request(Req::MusicVideo(track));
        }
    }

    /// Where the current track is: where it's to start from when it's waiting to (a
    /// switch made while paused), or the player's position.
    fn current_at(&self) -> Duration {
        self.resume_at.unwrap_or_else(|| self.audio.status.position())
    }

    /// How far the music video playing for the current song runs ahead of the song.
    pub(super) fn video_offset(&self) -> i64 {
        let (Some(song), Some(video)) = (self.current(), self.playing_as()) else { return 0 };
        self.music_videos.get(&song.id).and_then(Option::as_ref).filter(|m| m.video.id == video.id).map_or(0, |m| m.offset_ms)
    }

    /// The target video's non-song timeline from its cached segments, when they are known.
    fn version_timeline(&self, video: &Track) -> Option<VideoTimeline> {
        let segments = self.segment_cache.get(&video.id)?;
        // A video liked on YouTube and listed as its matched song carries the song's row
        // length; that must not become the upload's length.
        let listed_is_playing = !self.current().is_some_and(|t| t.stands_for.as_deref() == Some(video.id.as_str()));
        super::build_video_timeline(&video.id, Some(segments), None, video.duration.map(f64::from), listed_is_playing)
    }

    /// A video position as the song position to continue from, through the playing
    /// video's timeline when it is known, else the Premium pair's offset.
    fn video_to_song_at(&self, pos: Duration) -> Duration {
        if let Some(id) = self.playing_id()
            && let Some(vt) = self.video_timeline_for(id)
        {
            return Duration::from_secs_f64(switch_video_to_song(pos.as_secs_f64(), &vt.blocks, self.video_offset()));
        }
        shifted(pos, -self.video_offset())
    }

    /// A song position as the target video's position. `true` when the target's timeline
    /// is not cached and the caller should correct once its segments arrive.
    fn song_to_video_at(&self, pos: Duration, video: &Track, offset_ms: i64) -> (Duration, bool) {
        match self.version_timeline(video) {
            Some(vt) => (Duration::from_secs_f64(switch_song_to_video(pos.as_secs_f64(), &vt.blocks, vt.duration, offset_ms)), false),
            None => (shifted(pos, offset_ms), true),
        }
    }

    /// From its video to its song version, at about the same place.
    pub(super) fn play_song_version(&mut self) {
        let at = self.video_to_song_at(self.current_at());
        self.video_mode = false;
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
        let song_pos = self.current_at().as_secs_f64();
        let (at, pending) = self.song_to_video_at(self.current_at(), &found.video, found.offset_ms);
        let video_id = found.video.id.clone();
        let offset_ms = found.offset_ms;
        self.playing_as = Some(PlayingAs { generation: self.generation, listed, song: found.video });
        self.video_mode = true;
        if self.playing() || self.buffering {
            self.start_current(at, false, Start::Swap);
        } else {
            self.resume_at = Some(at);
        }
        let pending = pending && self.segments_for_video();
        self.pending_switch_seek = pending.then_some(PendingSwitchSeek { video_id, song_pos, pair_offset_ms: offset_ms });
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
        // A link's time goes before where it was left (#597).
        let linked = if at.is_zero() && !swap && !kept { self.link_start(&track.id, track.duration) } else { None };
        // A long track picked again picks up where it was left (not in a jam, which plays
        // at the host's position). Come to by Next, the queue or radio, it starts over.
        let resumed = (linked.is_none() && picked && at.is_zero() && report && !swap && !self.jam.active()).then(|| self.resume.at(&track.id)).flatten();
        let at = resumed.unwrap_or(at);
        // Picking up mid-song (a resume, a download that broke off): the position is the
        // song version's when one was playing, so that goes on; a music video stays one.
        // Likewise a song's music video.
        let mut carried = carry_stand_in(kept, at.is_zero(), swap, self.resume_at.is_some(), self.jam.active()).then(|| self.playing_as().cloned()).flatten();
        // A link's time is a new play starting partway in: no picking up, as from 0:00.
        let mut from = linked.unwrap_or(at);
        // Video mode carries to the queue: a song with a known video starts as that video.
        if carried.is_none() && !swap && !kept && !track.has_video() && self.in_video_mode()
            && let Some(mv) = self.music_videos.get(&track.id).cloned().flatten().filter(|m| !(self.hide_explicit && m.video.explicit))
        {
            let song_pos = from.as_secs_f64();
            let (video_at, pending) = self.song_to_video_at(from, &mv.video, mv.offset_ms);
            from = video_at;
            if pending && self.segments_for_video() {
                self.pending_switch_seek = Some(PendingSwitchSeek { video_id: mv.video.id.clone(), song_pos, pair_offset_ms: mv.offset_ms });
            }
            carried = Some(mv.video);
        }
        self.queue.started();
        self.clear_staged();
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        let before = self.generation;
        self.generation = self.alloc_generation();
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
        self.video_mode = shown.has_video();
        self.audio.status.duration_ms.store(shown.duration.map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
        // A song running into the next crossfades (so does Next, when that's switched
        // on); going back or picking a song cuts over.
        self.audio.send(if self.handoff && from.is_zero() { AudioCmd::Handoff } else { AudioCmd::Stop });
        self.audio.send(AudioCmd::Warm);
        self.buffering = true;
        self.seek_drag = None;
        // A carried song version goes with its music video, which plays if the song won't.
        // A kept row uses the current preference even when its play starts partway in.
        let song_of = if carried.is_none() && (at.is_zero() || swap || kept) { self.wants_song_version(&track, swap).then(|| track.clone()) } else { None };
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
        if self.pending_switch_seek.as_ref().is_none_or(|p| p.video_id != playing.id) {
            self.pending_switch_seek = None;
        }
        self.lyrics = None;
        self.lyrics_extras = None;
        self.extras_asked = None;
        self.lyric_view.reset();
        self.prepare_timeline(&playing);
        self.request_lyrics(playing);
        self.request_segments();
    }

    /// Put the cached segments and the playing video's timeline back before its lyrics
    /// are asked for, so a cached effective length goes with the request at once.
    pub(super) fn prepare_timeline(&mut self, track: &Track) {
        self.video_timeline = None;
        self.segments = self.segment_cache.get(&track.id).map(|s| (track.id.clone(), s.clone()));
        self.ensure_video_timeline();
    }

    /// Ask for `track`'s lyrics, with the video's content duration when its timeline is
    /// known.
    pub(super) fn request_lyrics(&mut self, track: Track) {
        let content = self.video_timeline.as_ref().filter(|v| v.id == track.id).map(|v| v.effective.round().max(0.0) as u32);
        let round = self.lyrics_correction.sent(content);
        self.backend.request(Req::Lyrics { track, content_duration: content, round });
    }

    /// Whether the lyrics held for the playing song include a synced source.
    fn has_synced_lyrics(&self) -> bool {
        let Some((id, set)) = self.lyrics.as_ref() else { return false };
        self.playing_id() == Some(id.as_str()) && set.sources.iter().any(|l| l.sync != Sync::None)
    }

    /// One corrected lyrics request, after the first answer, when a playing video's
    /// timeline says its song is materially shorter than the length the lookup used.
    pub(super) fn maybe_correct_lyrics(&mut self) {
        let Some(track) = self.playing_track().cloned() else { return };
        if !track.has_video() {
            return;
        }
        let Some(id) = self.playing_id().map(str::to_owned) else { return };
        let Some(effective) = self.video_timeline_for(&id).map(|v| v.effective) else { return };
        let has_synced = self.has_synced_lyrics();
        let raw = correction_baseline(track.duration, self.audio.status.stream_duration(self.generation));
        let Some(content) = self.lyrics_correction.wanted(effective, raw, has_synced) else { return };
        let round = self.lyrics_correction.corrected(content);
        log::info!("lyrics: asking again for {id} at {content} s of song (video has {effective:.1} s)");
        self.backend.request(Req::Lyrics { track, content_duration: Some(content), round });
    }

    /// The paired song already in state, when the playing music video stands in for it.
    fn paired_song_length(&self, video_id: &str) -> Option<u32> {
        self.playing_as()
            .filter(|t| t.id == video_id)
            .and_then(|_| self.current())
            .filter(|t| !t.has_video())
            .and_then(|t| t.duration)
    }

    /// Whether the shown lyrics cannot belong to the playing video: the video's song
    /// content and the released song's known length differ by more than 5 s. A failed
    /// segment request, an unknown length, and video-timed or unsynced sources all fail
    /// open. Alignment is decoupled from the pill setting: segments fetched for skipping
    /// also time the panel, so the gate runs there too.
    pub(super) fn lyrics_blocked(&self) -> bool {
        if !self.playing_track().is_some_and(|t| t.has_video()) {
            return false;
        }
        let Some((id, set)) = self.lyrics.as_ref() else { return false };
        if self.playing_id() != Some(id.as_str()) {
            return false;
        }
        let Some(lyrics) = self.lyric_prefs.choose(id, set).and_then(|p| set.get(p)) else { return false };
        let Some(vt) = self.video_timeline_for(id) else { return false };
        let looked_up = match self.song_lengths.get(id) {
            Some(SongLength::Found(d)) => Some(*d),
            _ => None,
        };
        let actual = self.paired_song_length(id).or(looked_up);
        blocked(vt.effective, actual, lyrics.provider.is_video_timed(), lyrics.sync != Sync::None)
    }

    /// Apply a Song→Video switch's one corrective seek once its timeline and stream are
    /// ready. The pending state stays until then, so a buffering start or a late segment
    /// answer cannot silently drop it.
    pub(super) fn apply_pending_switch_seek(&mut self) {
        let Some(pending) = self.pending_switch_seek.as_ref() else { return };
        // Nothing will fetch the timeline: the switch already started on the pair offset.
        if !self.segments_for_video() {
            self.pending_switch_seek = None;
            return;
        }
        let (id, song_pos, pair_offset_ms) = (pending.video_id.clone(), pending.song_pos, pending.pair_offset_ms);
        let target = self.video_timeline_for(&id).map(|vt| switch_song_to_video(song_pos, &vt.blocks, vt.duration, pair_offset_ms));
        let has_timeline = target.is_some();
        let target = target.unwrap_or(0.0);
        let resume = self.resume_at.map(|d| d.as_secs_f64());
        let started = self.audio.status.started(self.generation);
        let current = self.audio.status.position().as_secs_f64();
        match switch_seek(target, current, resume, started, has_timeline) {
            SwitchSeek::Wait => {}
            SwitchSeek::Done => self.pending_switch_seek = None,
            SwitchSeek::Resume(at) => {
                let at = Duration::from_secs_f64(at);
                self.resume_at = Some(at);
                self.audio.status.position_ms.store(at.as_millis() as u64, Ordering::Relaxed);
                self.pending_switch_seek = None;
            }
            SwitchSeek::Seek(at) => {
                self.audio.send(AudioCmd::Seek(Duration::from_secs_f64(at)));
                self.pending_switch_seek = None;
            }
        }
    }

    /// Keep the queue topped up so autoplay never stalls at the end; a playlist still
    /// coming in goes first.
    pub(super) fn top_up(&mut self) {
        if self.autoplay && self.radio_pending.is_none() && !self.jam.guest() && self.queue.fill.is_none() && self.queue.at_end() && self.queue.repeat != Repeat::All
            && let Some(t) = self.current().cloned()
        {
            self.ask_radio(t, None);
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
        if after != self.generation || !self.gapless || self.crossfade || self.jam.guest() || !self.audio.status.started(after) {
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

    /// Every frame: if what plays next no longer matches the staged gapless track, drop it so
    /// the audio engine won't play the wrong one.
    pub(super) fn sync_staged(&mut self) {
        let Some(staged) = &self.staged else { return };
        let repeat_one = self.repeats_one();
        let expected = self.gapless_next(repeat_one);
        let matches = self.gapless
            && !self.crossfade
            && !self.jam.guest()
            && staged.after == self.generation
            && staged.repeat_one == repeat_one
            && expected.is_some_and(|t| t.id == staged.track.id && self.wants_song_version(t, false) == staged.want_song);
        if !matches {
            self.clear_staged();
        }
    }

    /// Stop an already-started gapless track that has no queue slot to advance into.
    fn stop_untracked_gapless(&mut self) {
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
        let Some(staged) = self.staged.take().filter(|s| s.generation == generation) else {
            // `clear_staged` raced with the audio thread's gate: the engine already switched
            // to `generation` by itself (`wanted_gen == generation`). Catch up as if the
            // previous song had finished so UI and engine stay on the same generation.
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
        self.left_at_end();
        self.left_from = self.current().map(|t| t.id.clone());
        self.generation = generation;
        self.recoveries = 0;
        self.skip_streak = 0;
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        self.buffering = false;
        self.seek_drag = None;
        let track = self.current().cloned().unwrap_or(staged.track);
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
        self.backend.request(Req::GaplessStarted { video_id: shown.id.clone(), generation });
        self.show_in_media(&shown);
        if let Some(m) = &mut self.media {
            m.start(Duration::ZERO);
        }
        self.request_art();
        self.refresh_lyrics(shown);
        self.top_up();
        self.prefetch_next();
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
        self.backend.request(Req::Home(None));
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
        self.backend.request(Req::Home(None));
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

    /// Ask SponsorBlock about the playing song, when that's switched on or the video
    /// lyrics need its intro marker.
    pub(super) fn request_segments(&mut self) {
        let wanted = segments_wanted(self.sponsorblock, self.show_video_lyrics, self.playing_track().is_some_and(|t| t.has_video()));
        if !wanted {
            return;
        }
        // Sought alongside the segments; a cached list still needs the song's length.
        self.request_song_length();
        if self.segments.is_some() {
            return;
        }
        // What plays: a song version's segments are its own.
        let Some(video_id) = self.playing_id().map(str::to_owned) else { return };
        self.backend.request(Req::Segments { video_id });
    }

    /// Ask for the released song's length behind a playing music video, once, so the
    /// lyric gate can compare it with the video's content length, even when only the
    /// panel (not the pill) shows the lyrics. Other tracks need none.
    fn request_song_length(&mut self) {
        let Some(track) = self.playing_track().cloned() else { return };
        if !track.has_video() || !track.music_video || self.song_lengths.contains_key(&track.id) {
            return;
        }
        // Like the segment cache: a long session does not keep every video's answer.
        if self.song_lengths.len() >= 1000 {
            self.song_lengths.clear();
        }
        self.song_lengths.insert(track.id.clone(), SongLength::Pending);
        self.backend.request(Req::SongLength { video: track });
    }

    /// Whether a video that is about to play will have its segments fetched, so a
    /// switch's corrective seek is worth keeping.
    fn segments_for_video(&self) -> bool {
        self.sponsorblock || self.show_video_lyrics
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
        let intro = crate::sponsorblock::music_start(segs, duration);
        let mut segs = segs.iter().filter(|s| crate::sponsorblock::should_skip(s, duration, from));
        let Some(seg) = segs.clone().find(|s| pos >= s.start && pos < s.end - 0.3).copied() else {
            // Wake up for the next one even when nothing else repaints.
            if let Some(next) = segs.find(|s| s.start > pos) {
                ctx.request_repaint_after(Duration::from_secs_f64(next.start - pos + 0.05));
            }
            return;
        };
        self.segment_skipped = now;
        let target = crate::sponsorblock::seek_target(&seg, intro);
        log::info!("sponsorblock: skipping {:.1}–{:.1} s", seg.start, target);
        match self.ab_stretch() {
            // With A-B repeat, a skip to its end or past goes back to its start, as reaching
            // the end would; any other stays in the song, which doesn't finish while it loops.
            Some((start, end)) if pos >= end || target >= end => self.loop_back(start),
            None if target >= duration - 1.0 => {
                if self.repeats_one() {
                    self.play_current();
                } else {
                    self.next();
                }
            }
            _ => self.audio.send(AudioCmd::Seek(Duration::from_secs_f64(target))),
        }
    }

    /// Fetch whatever plays after the current track so skipping is instant.
    pub(super) fn prefetch_next(&mut self) {
        let Some(t) = self.queue.upcoming().cloned() else { return };
        if self.staged.as_ref().is_none_or(|s| s.track.id != t.id) {
            self.backend.request(Req::Prefetch { video_id: t.id.clone(), song_of: self.song_of(&t) });
        }
        // In video mode the next song's video is looked up now, so it can start as the
        // video without a song-version flash.
        if self.in_video_mode() && !t.has_video() && t.duration.is_some() {
            self.request_music_video(t.clone());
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
        self.pending_switch_seek = None;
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
        self.queue.toggle_shuffle();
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

/// The track to find a music video for: a row with no length gets the stream's once it is
/// known. `None` while neither is known, so the caller can wait instead of caching a
/// failed lookup.
fn video_lookup_track(track: &Track, stream: Option<Duration>) -> Option<Track> {
    let duration = track.duration.or_else(|| stream.map(|d| d.as_secs() as u32))?;
    Some(Track { duration: Some(duration), ..track.clone() })
}

/// Whether a music video's song version is wanted: automatically with "Play songs, not
/// music videos" and no picture, or when the listener picks Song on the switch (`force`).
fn song_version_wanted(play_songs: bool, show_video: bool, jam: bool, music_video: bool, force: bool) -> bool {
    !jam && music_video && (force || (play_songs && !show_video))
}

/// Whether a queued song should also play as its video: only with the setting on, while
/// the picture is on, or after a video played. Off by default, so queue behavior is
/// unchanged until the listener turns it on.
fn queue_video_mode(enabled: bool, show_video: bool, video_mode: bool, jam: bool) -> bool {
    enabled && !jam && (show_video || video_mode)
}

/// Whether the stand-in for the current track carries into this play. A fresh play from
/// 0:00 drops it; a resume keeps it, even at 0:00 (a paused Song/Video switch).
fn carry_stand_in(kept: bool, at_zero: bool, swap: bool, paused: bool, jam: bool) -> bool {
    !kept && !(at_zero && !swap && !paused) && !jam
}

/// Whether the header can offer Song/Video: a video, a song version standing in for one,
/// or a song whose music video was found.
pub(super) fn video_switch_available(has_video: bool, playing_as: bool, song_video: bool, jam: bool) -> bool {
    !jam && (has_video || playing_as || song_video)
}

/// The length the initial lyrics search actually used, for the correction's baseline:
/// the row's, else the stream's once it is known.
fn correction_baseline(row: Option<u32>, stream: Option<Duration>) -> Option<u32> {
    row.or_else(|| stream.map(|d| d.as_secs() as u32))
}

/// What a Song→Video switch's one corrective seek should do now.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SwitchSeek {
    /// The timeline or the stream is not ready; keep the pending seek.
    Wait,
    /// It is already at the target, or has been applied.
    Done,
    /// A paused switch: move where Play will start.
    Resume(f64),
    /// A playing stream: seek now.
    Seek(f64),
}

fn switch_seek(target: f64, current: f64, resume: Option<f64>, started: bool, has_timeline: bool) -> SwitchSeek {
    if !has_timeline {
        return SwitchSeek::Wait;
    }
    let here = resume.unwrap_or(current);
    if (target - here).abs() <= 0.5 {
        return SwitchSeek::Done;
    }
    if resume.is_some() {
        return SwitchSeek::Resume(target);
    }
    if !started {
        return SwitchSeek::Wait;
    }
    SwitchSeek::Seek(target)
}

/// `at` moved by `ms`, not before the start.
fn shifted(at: Duration, ms: i64) -> Duration {
    Duration::from_millis((at.as_millis() as i64).saturating_add(ms).max(0) as u64)
}

/// Whether segments are wanted for what is playing: skipping asks for every track, as it
/// always has; alignment only needs a playing video. A video's cached answer is reused
/// when switching back to it.
fn segments_wanted(sponsorblock: bool, show_video_lyrics: bool, playing_is_video: bool) -> bool {
    sponsorblock || (show_video_lyrics && playing_is_video)
}

#[cfg(test)]
mod tests {
    use super::{Correction, SwitchSeek, carry_stand_in, correction_baseline, queue_video_mode, segments_wanted, song_version_wanted, switch_seek, video_lookup_track, video_switch_available};
    use std::time::Duration;

    #[test]
    fn video_mode_carries_across_the_queue() {
        // The queue setting is off unless explicitly turned on.
        assert!(!queue_video_mode(false, true, true, false));
        // Show music videos on, or a video was the last thing played.
        assert!(queue_video_mode(true, true, false, false));
        assert!(queue_video_mode(true, false, true, false));
        assert!(!queue_video_mode(true, false, false, false));
        // A jam plays the host's exact upload.
        assert!(!queue_video_mode(true, true, true, true));
    }

    #[test]
    fn a_paused_video_switch_keeps_its_stand_in_at_zero() {
        // A fresh play from 0:00 does not carry the previous stand-in.
        assert!(!carry_stand_in(false, true, false, false, false));
        // A resume does, even at 0:00.
        assert!(carry_stand_in(false, true, false, true, false));
        assert!(carry_stand_in(false, false, false, false, false));
        // A swap carries the new version its caller just put in place.
        assert!(carry_stand_in(false, false, true, false, false));
        assert!(!carry_stand_in(true, false, false, false, false));
        assert!(!carry_stand_in(false, false, false, false, true));
    }

    #[test]
    fn a_song_without_a_row_length_uses_the_stream_for_video_lookup() {
        let track = crate::model::Track { id: "s".into(), ..Default::default() };
        // Nothing known yet: don't cache a "no video" answer, ask again next frame.
        assert!(video_lookup_track(&track, None).is_none());
        let stream = Some(Duration::from_secs(176));
        assert_eq!(video_lookup_track(&track, stream).and_then(|t| t.duration), Some(176));
        // A row's own length still wins.
        let with_row = crate::model::Track { duration: Some(200), ..track };
        assert_eq!(video_lookup_track(&with_row, stream).and_then(|t| t.duration), Some(200));
    }

    #[test]
    fn a_manual_song_switch_ignores_the_play_songs_preference() {
        // Picking Song on a video must fetch the song even with "Play songs" off.
        assert!(song_version_wanted(false, false, false, true, true));
        assert!(!song_version_wanted(false, false, false, true, false));
        assert!(song_version_wanted(true, false, false, true, false));
        assert!(!song_version_wanted(true, true, false, true, false));
        assert!(!song_version_wanted(true, false, true, true, true));
        assert!(!song_version_wanted(true, false, false, false, true));
    }

    #[test]
    fn a_song_with_a_found_video_gets_the_switch() {
        assert!(video_switch_available(false, false, true, false));
        assert!(video_switch_available(true, false, false, false));
        assert!(video_switch_available(false, true, false, false));
        assert!(!video_switch_available(false, false, false, false));
        assert!(!video_switch_available(true, false, false, true));
    }

    #[test]
    fn a_stream_length_can_be_the_correction_baseline() {
        let mut c = Correction::default();
        let round = c.sent(None);
        c.answered(round);
        assert_eq!(c.wanted(200.0, correction_baseline(None, Some(Duration::from_secs(240))), false), Some(200));
        assert_eq!(correction_baseline(Some(180), Some(Duration::from_secs(240))), Some(180));
        assert_eq!(correction_baseline(None, None), None);
    }

    #[test]
    fn a_pending_switch_seek_waits_for_the_timeline_and_the_stream() {
        // The segments have not arrived yet: never drop the correction.
        assert_eq!(switch_seek(100.0, 0.0, None, true, false), SwitchSeek::Wait);
        // The stream is still opening: an audio Seek would be ignored.
        assert_eq!(switch_seek(100.0, 0.0, None, false, true), SwitchSeek::Wait);
        assert_eq!(switch_seek(100.0, 0.0, None, true, true), SwitchSeek::Seek(100.0));
        // A paused switch updates where Play will start, not the audio.
        assert_eq!(switch_seek(100.0, 0.0, Some(0.0), false, true), SwitchSeek::Resume(100.0));
        // Already there.
        assert_eq!(switch_seek(100.0, 100.2, None, true, true), SwitchSeek::Done);
    }

    #[test]
    fn the_correction_is_never_sent_while_a_request_is_in_flight() {
        let mut c = Correction::default();
        c.sent(None);
        assert_eq!(c.wanted(200.0, Some(240), false), None);
    }

    #[test]
    fn a_stale_lyrics_answer_does_not_clear_the_newer_request() {
        let mut c = Correction::default();
        let first = c.sent(None);
        let second = c.sent(Some(200));
        assert!(!c.answered(first), "an old answer must not be accepted");
        assert_eq!(c.wanted(200.0, Some(240), false), None, "still waiting on the new request");
        assert!(c.answered(second));
    }

    #[test]
    fn the_correction_waits_for_synced_lyrics_and_fires_again_only_after_a_material_change() {
        let mut c = Correction::default();
        let round = c.sent(None);
        c.answered(round);
        assert_eq!(c.wanted(200.0, Some(240), true), None);
        assert_eq!(c.wanted(200.0, Some(240), false), Some(200));
        let round = c.corrected(200);
        assert_eq!(c.wanted(201.0, Some(240), false), None);
        assert_eq!(c.wanted(210.0, Some(240), false), None);
        c.answered(round);
        assert_eq!(c.wanted(202.0, Some(240), false), None, "jitter is not a correction");
        assert_eq!(c.wanted(204.0, Some(240), false), Some(204), "a 4 s change is material");
        let round = c.corrected(204);
        assert_eq!(c.wanted(205.0, Some(240), false), None);
        c.answered(round);
        assert_eq!(c.wanted(220.0, Some(240), false), Some(220));
    }

    #[test]
    fn a_content_duration_close_to_the_request_is_not_corrected() {
        let mut c = Correction::default();
        let round = c.sent(None);
        c.answered(round);
        assert_eq!(c.wanted(242.5, Some(240), false), None);
        assert_eq!(c.wanted(243.1, Some(240), false), Some(243));
    }

    #[test]
    fn skipping_fetches_segments_for_songs_and_alignment_only_for_videos() {
        // Alignment needs the video that is playing; a song has nothing to align.
        assert!(!segments_wanted(false, true, false));
        // Skipping keeps its old behavior for every track, including song versions.
        assert!(segments_wanted(true, false, false));
        assert!(segments_wanted(true, true, false));
        assert!(segments_wanted(false, true, true));
        assert!(segments_wanted(true, false, true));
        assert!(segments_wanted(true, true, true));
        assert!(!segments_wanted(false, false, false));
        assert!(!segments_wanted(false, false, true));
    }
}
