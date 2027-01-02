//! Playing the queue: starting songs, Next and Back, pausing and seeking, picking up
//! after a dropped download, SponsorBlock, the art and lyrics that follow a song, and
//! the session kept across launches and devices.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::audio::AudioCmd;
use crate::backend::{self, Req};
use crate::link::Link;
use crate::lyrics::Lyrics;
use crate::model::Track;

use super::queue::{Entry, QueueFill};
use super::{App, PlayingAs, Repeat, Session, Sleep, StagedNext, VideoChoice, jam, lyric_prefs, widgets};

/// How long a SponsorBlock skip takes to show in the position: no second one meanwhile.
const SKIP_SETTLE: Duration = Duration::from_millis(1500);

/// How long to wait before asking again for the plays the Most played sort goes by, after a
/// read failed (the history file may still be locked by another writer).
const PLAY_COUNTS_RETRY: Duration = Duration::from_secs(5);

/// The plays the Most played sort goes by, read off the UI thread: a history with many
/// plays takes a moment to count, and the frame loop must not wait for it.
#[derive(Default)]
pub(super) struct PlayCounts {
    /// What came back, if anything yet.
    ready: Option<Arc<HashMap<String, u32>>>,
    /// Which change of the history the read going on (or the last one) was for.
    asked: Option<u64>,
    rx: Option<crossbeam_channel::Receiver<anyhow::Result<HashMap<String, u32>>>>,
    /// When a failed read may be tried again.
    retry_at: Option<std::time::Instant>,
}

enum Start {
    Usual,
    Swap,
    Kept,
    /// The song the hook preview plays goes on as the player's, from about here.
    Carry(Duration),
}

/// Whether a play shows video: the Song/Video switch's choice for it, or the "Show music
/// videos" setting.
fn video_on(setting: bool, choice: Option<bool>) -> bool {
    choice.unwrap_or(setting)
}

/// Whether a queued song starts as Video because the listener picked Video by hand:
/// not in a jam, on a song rather than a video upload, and before any stand-in plays.
fn auto_song_video(pref: Option<bool>, jam: bool, has_video: bool, playing_as: bool) -> bool {
    pref == Some(true) && !jam && !has_video && !playing_as
}

/// The Song/Video default for the queue: a side picked by hand, else the setting.
fn video_default(pref: Option<bool>, setting: bool) -> bool {
    pref.unwrap_or(setting)
}

/// Whether a music video `offset_ms` from its song can follow gaplessly, which starts it at
/// 0:00: not one whose song starts later in it.
fn video_follows_gapless(offset_ms: i64) -> bool {
    shifted(Duration::ZERO, offset_ms).is_zero()
}

/// Whether playing the listed upload has something to put back: the other version was
/// `playing_as`, or a music video's song version is on show before `playing_as` caught up.
fn has_stand_in(playing_as: bool, song_on_show: bool) -> bool {
    playing_as || song_on_show
}

/// Whether toggling back to the listed upload must restart the audio stream. A live stream
/// has no song stand-in, so switching Song/Video should only start or hide live video.
fn restarts_for_listed_upload(live: bool, playing_as: bool, song_lookup: bool) -> bool {
    !live || playing_as || song_lookup
}

/// Whether a track has a video stream: listed as a video, or currently playing as a live
/// broadcast (tracks from Recap, History, or shared links do not carry the video flag).
fn track_has_video(track: &Track, live: bool) -> bool {
    track.has_video() || live
}

fn restarts_live_on_resume(live: bool, playing: bool, buffering: bool) -> bool {
    live && !playing && !buffering
}

/// Whether a track has a song version to play in its place: "Songs not videos" allows one,
/// it's a music video, and not in a jam, which plays the host's exact upload.
fn has_song_version(play_songs: bool, music_video: bool, jam: bool) -> bool {
    play_songs && !jam && music_video
}

/// Whether the listening history may read what plays now as another song: only once what
/// was picked is playing. A switch still held paused (`resume_at`), or a stream not started
/// yet, has played nothing as that upload.
fn may_retag(resume_pending: bool, started: bool) -> bool {
    !resume_pending && started
}

/// Whether a track plays as its song version: the switch chose Song, or the setting asks
/// for songs, and it has one.
fn as_song_version(play_songs: bool, setting: bool, choice: Option<bool>, music_video: bool, jam: bool) -> bool {
    has_song_version(play_songs, music_video, jam) && !video_on(setting, choice)
}

/// `t` as the user's own audio sources are asked for it (`sources::song`). Not in a jam,
/// host's or guest's: everyone there hears the same recording, which is YouTube's.
fn asked_of_sources(t: &Track, jam: bool) -> Option<crate::sources::Song> {
    if jam { None } else { crate::sources::song(t) }
}

/// The fetch ahead of `track`, paused at `at` with nothing loaded (a restored session),
/// for Play to start it at once: asked for as `start_current` will ask, as the song
/// version that was playing (`playing_as`) when it goes on partway in. `None` in a jam,
/// which plays at the room's position, or for a download, which opens at once anyway.
fn restored_prefetch(track: &Track, at: Duration, playing_as: Option<&Track>, song_of: Option<Track>, jam: bool, downloaded: bool) -> Option<Req> {
    if jam || downloaded {
        return None;
    }
    let (video_id, song_of, ask) = match playing_as.filter(|_| !at.is_zero()) {
        Some(song) => (song.id.clone(), None, asked_of_sources(song, false)),
        None => (track.id.clone(), song_of, asked_of_sources(track, false)),
    };
    Some(Req::Prefetch { video_id, song_of, ask, restored: Some(at) })
}

/// Whether a jam's host opens what plays again from YouTube: a source's file, or a
/// play still opening, which says where it's from only once it plays.
fn reopens_for_jam(buffering: bool, info: Option<&crate::quality::StreamInfo>) -> bool {
    buffering || from_source(info)
}

/// The video a track is known to have without looking one up: the liked one it's listed for,
/// or a podcast episode's own, as YouTube has an episode's sound and picture in one upload.
fn own_video(t: &Track) -> Option<Track> {
    let id = t.stands_for.as_ref().or_else(|| crate::ytm::is_episode(t).then_some(&t.id))?;
    Some(Track { id: id.clone(), video: true, stands_for: None, ..t.clone() })
}

/// Whether what plays is a file of one of the user's sources.
fn from_source(info: Option<&crate::quality::StreamInfo>) -> bool {
    info.is_some_and(|i| matches!(i.origin, crate::quality::Origin::Source { .. }))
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

/// The id to ask SponsorBlock about and skip in: what plays (a song version's segments
/// are its own), only while that's a video. Album audio has nothing to skip, and a
/// segment marked on its id cuts into the song (#1016): a music video played as its song
/// version is album audio too. While a music video's song version is still being looked
/// up (`song_lookup`), what plays isn't known yet: nothing until it is.
fn segments_for(sponsorblock: bool, song_lookup: bool, playing: Option<&Track>) -> Option<&str> {
    playing.filter(|t| sponsorblock && !song_lookup && t.has_video()).map(|t| t.id.as_str())
}

/// The audio's details where they're this app's: not while a speaker of its own plays it
/// (Cast, AirPlay) or a phone does, nor for a Jam guest, who hears the host's song.
fn shown_stream_info(info: Option<crate::quality::StreamInfo>, destination: &crate::destination::Destination, elsewhere: bool) -> Option<crate::quality::StreamInfo> {
    info.filter(|_| !destination.is_remote() && !elsewhere)
}

pub(super) fn needs_extras(lyrics: &Lyrics, target: &str, romanize: bool, translate: bool) -> bool {
    lyrics.lines.iter().any(|x| {
        !x.instrumental
            && !x.text.trim().is_empty()
            && ((romanize && x.romanization.is_none() && crate::translate::non_latin(&x.text))
                || (translate && lyric_prefs::shipped_translation(x, target).is_none()))
    })
}

/// What's in hand, or not needed, for the shown lyrics' romanization and translation, so
/// each is asked for once.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ExtrasAsked {
    /// Video ID, source key, requested target language, and optional fallback language.
    lyrics: (String, String, String, Option<String>),
    roman: bool,
    translate: bool,
}

/// One check of the extras for `lyrics`, with romanization and translation shown or not.
/// `None`: what's settled already covers them. Otherwise what's settled after this check,
/// and whether to send a request; `needs` says whether any line is missing one. An answer
/// replaces the extras in hand. One for a translation doesn't ask for romanization,
/// so showing that asks again: only then is the Japanese dictionary fetched.
fn plan_extras(asked: Option<&ExtrasAsked>, lyrics: (String, String, String, Option<String>), roman: bool, translate: bool, needs: impl FnOnce() -> bool) -> Option<(ExtrasAsked, bool)> {
    let kept = asked.filter(|a| a.lyrics == lyrics);
    // Translations in hand while they're off are just not shown.
    if kept.is_some_and(|a| (a.roman || !roman) && (a.translate || !translate)) {
        return None;
    }
    let send = needs();
    let settled = ExtrasAsked {
        roman: roman || (!send && kept.is_some_and(|a| a.roman)),
        translate: translate || (!send && kept.is_some_and(|a| a.translate)),
        lyrics,
    };
    Some((settled, send))
}

fn effective_roman_language<'a>(lyrics: &'a Lyrics, detected: Option<&'a str>) -> Option<&'a str> {
    lyrics
        .language
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .or_else(|| detected.map(str::trim).filter(|l| !l.is_empty()))
        .or_else(|| crate::translate::dominant_script_language(lyrics.lines.iter().filter(|l| !l.instrumental).map(|l| l.text.as_str())))
}

impl App {
    pub fn current(&self) -> Option<&Track> {
        self.queue.current()
    }

    pub(super) fn romanize_lyrics(&self, lyrics: &Lyrics) -> bool {
        if !self.show_roman {
            return false;
        }
        if self.lyric_prefs.skip_romanization.is_empty() {
            return true;
        }
        let detected = self
            .lyrics_extras
            .as_ref()
            .filter(|e| self.lyrics.as_ref().is_some_and(|(id, _)| e.video_id == *id) && e.source == lyrics.provider.key())
            .and_then(|e| e.extras.detected_lang.as_deref());
        !self.lyric_prefs.skips_romanization(effective_roman_language(lyrics, detected))
    }

    /// The answer to the last request for `lyrics`' romanization, once it's in.
    pub(super) fn romanization_in(&self, id: &str, lyrics: &Lyrics) -> Option<&super::LyricsExtras> {
        let asked = self.extras_asked.as_ref().is_some_and(|a| a.roman && a.lyrics.0 == id && a.lyrics.1 == lyrics.provider.key());
        self.lyrics_extras.as_ref().filter(|e| asked && e.generation == self.lyrics_extras_gen && e.video_id == id && e.source == lyrics.provider.key())
    }

    /// The lyrics shown for the current song: the song's pick, then the listener's order.
    pub(super) fn lyric_choice(&self) -> Option<&Lyrics> {
        let (id, set) = self.lyrics.as_ref()?;
        self.lyric_prefs
            .choose(id, set)
            .and_then(|p| set.get(p))
            .or_else(|| self.lyrics_custom.then(|| set.sources.first()).flatten())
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
        let target = self.lyric_prefs.target_for(l.language.as_deref()).to_owned();
        let fallback_target = self.lyric_prefs.fallback_for(l.language.as_deref()).map(str::to_owned);
        let romanize = self.romanize_lyrics(l);
        let translate = self.show_trans && !self.lyric_prefs.skips_translation(l.language.as_deref());
        let lyrics = (id.clone(), l.provider.key().to_owned(), target.clone(), fallback_target.clone());
        let detect = !self.lyric_prefs.skip_translation.is_empty();
        // Lyrics that ship a translation can still be in a language to leave as it is.
        let needs = || needs_extras(l, &target, romanize, translate) || (translate && detect && l.language.is_none());
        let Some((asked, send)) = plan_extras(self.extras_asked.as_ref(), lyrics, romanize, translate, needs) else {
            return;
        };
        let generation = self.lyrics_extras_gen + 1;
        let req = send.then(|| Req::LyricsExtras {
            video_id: id.clone(),
            source: l.provider.key().to_owned(),
            lines: l.lines.iter().map(|x| if x.instrumental { String::new() } else { x.text.clone() }).collect(),
            lang: l.language.clone(),
            target,
            fallback_target,
            roman: romanize,
            translate,
            detect,
            generation,
        });
        self.extras_asked = Some(asked);
        if let Some(r) = req {
            // An answer still on its way was asked for with other choices; this one replaces it.
            self.lyrics_extras_gen = generation;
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
    /// the track as listed. An episode showing its video is as listed here too: it's the same
    /// upload, and liked or queued from here as a video, it would start as one later.
    pub(super) fn playing_track(&self) -> Option<&Track> {
        self.playing_as().filter(|_| !self.shows_own_video()).or(self.current())
    }

    /// Whether an episode shows its own video: the same upload stands in for it.
    pub(super) fn shows_own_video(&self) -> bool {
        self.playing_as().is_some_and(|v| self.current_id() == Some(v.id.as_str()))
    }

    /// An episode whose video won't load goes back to Song, and the sound plays on.
    pub(super) fn drop_own_video(&mut self) {
        if self.shows_own_video() {
            self.playing_as = None;
            self.video_choice = None;
        }
    }

    /// The heart for what's playing. YouTube Music keeps a music video's like and its
    /// song's apart, so a liked music video keeps its heart while its song version plays.
    pub(super) fn heard_liked(&self) -> bool {
        if let Some(liked) = self.phone_liked() {
            return liked;
        }
        [self.playing_as(), self.current()].into_iter().flatten().any(|t| self.ratings.is_liked(&t.id, &self.liked))
    }

    pub(super) fn playing_id(&self) -> Option<&str> {
        self.playing_track().map(|t| t.id.as_str())
    }

    /// Whether the current play is a live stream, once it has started (paused too). Not
    /// while a phone plays, whose song this computer's player knows nothing of.
    pub(super) fn is_live(&self) -> bool {
        !self.phone_plays() && self.audio.status.is_live(self.generation)
    }

    /// Broadcast badge kind for the currently playing live stream, preserving `Station`
    /// when YouTube Music labeled it as an artist station.
    pub(super) fn live_kind(&self) -> Option<crate::model::LiveKind> {
        self.is_live().then(|| {
            [self.current(), self.playing_as()]
                .into_iter()
                .flatten()
                .find_map(|t| t.live)
                .unwrap_or(crate::model::LiveKind::Live)
        })
    }

    pub(super) fn current_has_video(&self) -> bool {
        self.current().is_some_and(|t| track_has_video(t, self.is_live()))
    }

    /// What the audio playing here is (codec, bitrate, where it came from), once the song
    /// has started; for `id` only when that's the song playing (as listed, or standing in).
    pub(super) fn stream_info_for(&self, id: &str) -> Option<crate::quality::StreamInfo> {
        let playing = [self.current_id(), self.playing_id()].contains(&Some(id));
        playing.then(|| shown_stream_info(self.audio.status.stream_info(self.generation), &self.destination, self.jam.guest() || self.phone_plays())).flatten()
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

    /// A jam starts here or is joined: everyone in it hears YouTube's recording, so none
    /// of the user's sources is played from (`asked_of_sources`). What was fetched or
    /// staged ahead from one goes, and the playing song, if it's a source's file, opens
    /// again from YouTube where it is. (After `play_listed_upload`, which may have opened
    /// it again already: then what plays isn't a source's.) Only for the host: a guest's
    /// song gives way to the room's once it's heard from, and opened again here it could
    /// start after the room said to stop.
    pub(super) fn off_sources_for_jam(&mut self) {
        self.clear_staged();
        self.backend.sources_changed();
        if !self.jam.is_host() {
            return;
        }
        self.prefetch_next();
        if !reopens_for_jam(self.buffering, self.audio.status.stream_info(self.generation).as_ref()) {
            return;
        }
        let at = self.current_at();
        if self.playing() || self.buffering {
            self.play_current_at(at, false);
        } else {
            self.resume_at = Some(at);
        }
    }

    /// Play the current track as itself again, from where its stand-in is now: a music
    /// video rather than its song (a jam plays everyone the host's exact upload), or a
    /// song rather than its music video.
    pub(super) fn play_listed_upload(&mut self) {
        let video = self.current_has_video();
        // A video track whose song version is on show has a stand-in even if `playing_as`
        // hasn't caught up with the selection yet (it is set when the play starts).
        // Nor is it known what plays while the song version is looked up: found, it would play.
        let song_on_show = !self.jam.active() && video && (self.shown_video().is_none() || self.song_lookup());
        if !has_stand_in(self.playing_as().is_some(), song_on_show) {
            return;
        }
        // The switch did something: its choice is for this play, the setting for the next.
        self.choose_video(video);
        if !restarts_for_listed_upload(self.is_live(), self.playing_as().is_some(), self.song_lookup()) {
            return;
        }
        let at = shifted(self.current_at(), -self.video_offset());
        // An episode's video is the same upload: only the picture goes, and the sound plays on.
        let same_upload = self.shows_own_video();
        self.playing_as = None;
        self.resume_as_song = false;
        if same_upload {
            return;
        }
        if self.playing() || self.buffering {
            self.play_current_at(at, false);
        } else {
            self.resume_at = Some(at);
        }
    }

    /// The setting as the default for a new play: songs rather than their music videos.
    pub(super) fn allows_song_versions(&self) -> bool {
        self.play_songs && !self.video_default() && !self.jam.active()
    }

    /// The same for a queue still to start, which leaves the side picked for this one behind.
    pub(super) fn new_queue_allows_song_versions(&self) -> bool {
        self.play_songs && !self.show_video && !self.jam.active()
    }

    /// The Song/Video default for the queue: a side picked by hand, else the "Show music
    /// videos" setting.
    pub(super) fn video_default(&self) -> bool {
        video_default(self.video_pref, self.show_video)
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
        as_song_version(self.play_songs, self.video_default(), self.video_choice(), t.music_video, self.jam.active()).then(|| t.clone())
    }

    /// The Song/Video switch's choice for the current track, if one was picked this play.
    pub(super) fn video_choice(&self) -> Option<bool> {
        self.video_choice.as_ref().filter(|c| self.current_id() == Some(c.listed.as_str())).map(|c| c.video)
    }

    fn choose_video(&mut self, video: bool) {
        self.video_choice = self.current_id().map(|id| VideoChoice { listed: id.to_owned(), video });
    }

    /// Whether the current play shows video rather than its song: the switch's choice for
    /// it, or the default for the queue.
    fn video_on(&self) -> bool {
        video_on(self.video_default(), self.video_choice())
    }

    pub(super) fn playing(&self) -> bool {
        self.audio.status.is_playing()
    }

    /// Ask for the album of the song starting when its listing named none: a card's text
    /// doesn't (Home's Listen again), and the media controls, Discord, scrobbles and the
    /// animated cover all go by it. Takes the release year too if it comes along. Once a
    /// play; not a video, which has no album.
    pub(super) fn ask_album(&mut self) {
        let Some(t) = self.current().filter(|t| t.album.is_none() && !t.has_video()) else { return };
        if self.album_asked.as_deref() == Some(t.id.as_str()) {
            return;
        }
        let id = t.id.clone();
        self.album_asked = Some(id.clone());
        self.backend.request(Req::SongAlbum(id));
    }

    /// Fetch the current song's art for the background and accent.
    pub(super) fn request_art(&mut self) {
        let Some(track) = self.current() else { return };
        if self.art_key.as_deref() == Some(track.id.as_str()) && !self.art_uncovered {
            return;
        }
        // Asked for without a cover too: the answer takes the song before's colours away.
        // With covers hidden it's asked for without a URL, which answers at once with none,
        // so the backdrop and accent fall back to the theme's own colours.
        let url = if crate::covers::hidden() { None } else { backend::art_url(track) };
        let key = track.id.clone();
        self.backend.request(Req::Art { key, url });
    }

    /// Hide cover art was switched: what's playing follows at once. Its animated cover, the
    /// background and accent, and the system's media controls all lose the cover, or get it
    /// back.
    pub(super) fn covers_switched(&mut self) {
        crate::covers::set_hidden(self.hide_covers);
        self.cover_clip = None;
        self.art_key = None;
        self.request_art();
        if let Some(shown) = self.playing_track().cloned() {
            self.show_in_media(&shown);
        }
    }

    pub(super) fn play_list(&mut self, tracks: Vec<Track>, start: usize) {
        let source = self.playing_playlist();
        let entries: Vec<_> = tracks.into_iter().map(|t| Entry::from(t).with_playlist(source.clone())).collect();
        self.play_list_filling(entries, start, None);
    }

    /// `tracks`, whose first song the hook preview is playing, at `at`: it goes on without a break.
    pub(super) fn play_list_carrying(&mut self, tracks: Vec<Track>, at: Duration) {
        self.play_list_as(tracks, 0, None, Start::Carry(at));
    }

    /// `fill`: the queue is a playlist still coming in, and its other songs follow.
    pub(super) fn play_list_filling(&mut self, tracks: Vec<impl Into<Entry>>, start: usize, fill: Option<QueueFill>) {
        self.play_list_as(tracks, start, fill, Start::Usual);
    }

    fn queued_to_keep(&self) -> Vec<Entry> {
        if self.keep_queued_on_play && !self.jam.active() {
            self.queue.queued_to_come()
        } else {
            Vec::new()
        }
    }

    fn requeue_kept(&mut self, mut queued: Vec<Entry>) {
        if let Some(cur) = self.queue.current() {
            let cur_id = cur.id.clone();
            queued.retain(|e| e.track.id != cur_id);
        }
        if !queued.is_empty() {
            self.queue.add_many(queued, true);
        }
    }

    fn play_list_as(&mut self, tracks: Vec<impl Into<Entry>>, start: usize, fill: Option<QueueFill>, how: Start) {
        let tracks: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
        // A song opened from a link, say: the next one that isn't explicit plays, if any.
        let hidden = tracks.get(start).is_some_and(|e| self.hide_explicit && e.track.explicit);
        let queued = super::jam::to_come(self);
        let kept = self.queued_to_keep();
        // Shuffle stays on for the next list (#376), but not in someone else's jam, whose
        // shuffle is the host's.
        let played = if self.jam.guest() { self.queue.replace(tracks, start, fill) } else { self.queue.replace_keeping_shuffle(tracks, start, fill) };
        if played {
            self.note_hidden_asked();
        }
        // Play on a list whose first song is by a hidden artist, which the list leaves out.
        if played && !self.jam.guest() && !self.queue.hidden_asked && self.current().is_some_and(|t| self.hiding.by_artist(t)) {
            self.advance_skipping_hidden();
        }
        if played {
            super::jam::requeue(self, queued);
            self.requeue_kept(kept);
        }
        if hidden {
            self.toast(if played { crate::tr!("status-explicit-skipped") } else { crate::tr!("status-no-clean-tracks") });
        }
        self.start_queue(played, how);
        if played {
            self.smart_mix();
        }
    }

    /// A kept playlist starts in its saved order even if shuffle was on.
    pub(super) fn play_offline_list(&mut self, tracks: Vec<Track>, start: usize) {
        let queued = super::jam::to_come(self);
        let kept = self.queued_to_keep();
        let played = self.queue.replace(tracks, start, None);
        if played {
            self.note_hidden_asked();
            super::jam::requeue(self, queued);
            self.requeue_kept(kept);
        }
        self.start_queue(played, Start::Kept);
    }

    /// Just `t`, for its radio to follow: the radio's order is its own, so shuffle goes off.
    pub(super) fn play_for_radio(&mut self, t: Track) {
        let kept = self.queued_to_keep();
        let played = self.queue.replace(vec![t], 0, None);
        if played {
            self.requeue_kept(kept);
        }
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
        // (Not on a phone, which is given a whole queue, or one song at a time.)
        let seed = if self.playing_song().is(&t.id) && !self.phone_plays() {
            let kept = self.queued_to_keep();
            let Some(cur) = self.queue.keep_current() else { return };
            self.requeue_kept(kept);
            super::jam::queue_replaced(self);
            self.queue_source = None;
            self.queue_list = None;
            self.played_search = None;
            cur
        } else {
            self.queue_source = None;
            self.queue_list = None;
            self.played_search = None;
            // Marked before the song starts, so its autoplay top-up doesn't ask for the
            // song's own radio in place of a list's mix.
            self.radio_pending = Some(self.radio_asks + 1);
            self.play_for_radio(t.clone());
            t
        };
        let radio_name = mix
            .as_ref()
            .and_then(|_| self.page_source().and_then(|s| self.source_label_and_name(&s)).map(|(_, n)| n))
            .or_else(|| (!seed.title.trim().is_empty()).then(|| seed.title.clone()))
            .unwrap_or_else(|| crate::tr!("ui-radio").to_owned());
        self.played_radio = Some(radio_name);
        // Asked for even with a top-up still on its way, whose answer is then dropped: it
        // was for the queue this one replaces, and may be the song's radio, not the mix.
        self.ask_radio(seed, mix, false);
    }

    /// Ask for `seed`'s radio (or `mix`'s, or its `related` songs) for the queue, as the
    /// one now awaited.
    fn ask_radio(&mut self, seed: Track, mix: Option<String>, related: bool) {
        self.radio_asks += 1;
        self.radio_pending = Some(self.radio_asks);
        self.backend.request(Req::Radio { song_of: self.song_of(&seed), seed: seed.id, smart: false, mix, related, ask: self.radio_asks });
    }

    /// A chip over Up next: its mix takes the place of the radio songs to come once it's
    /// here (`Queue::take_mix`), so they stay when it can't be fetched.
    pub(super) fn pick_radio_chip(&mut self, mix: String) {
        // Clicked just as the music went to a phone.
        if self.phone_plays() {
            return;
        }
        let Some(seed) = self.current().cloned() else { return };
        self.ask_radio(seed, Some(mix.clone()), false);
        self.radio_chip = Some((self.radio_asks, mix));
    }

    /// The mix of the chip picked last, while it's on its way.
    pub(super) fn radio_chip_pending(&self) -> Option<&str> {
        self.radio_chip.as_ref().filter(|(ask, _)| self.radio_pending == Some(*ask)).map(|(_, mix)| mix.as_str())
    }

    /// Play `tracks` shuffled, with shuffle on; `fill` as for `play_list_filling`.
    pub(super) fn play_shuffled(&mut self, tracks: Vec<impl Into<Entry>>, fill: Option<QueueFill>) {
        let tracks: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
        let hidden = self.hide_explicit && !tracks.is_empty() && tracks.iter().all(|e| e.track.explicit);
        let queued = super::jam::to_come(self);
        let kept = self.queued_to_keep();
        let played = self.queue.replace_shuffled(tracks, fill);
        if played {
            self.note_hidden_asked();
        }
        if played && self.current().is_some_and(|t| self.queue.skips(&self.hiding, t)) {
            self.advance_skipping_hidden();
        }
        if played {
            super::jam::requeue(self, queued);
            self.requeue_kept(kept);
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
        if !self.smart_shuffle || !self.queue.shuffled() || self.jam.guest() || self.phone_plays() {
            return;
        }
        let Some(t) = self.current().cloned() else { return };
        self.smart_seed = Some(t.id.clone());
        self.backend.request(Req::Radio { song_of: self.song_of(&t), seed: t.id, smart: true, mix: None, related: false, ask: 0 });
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
        self.video_pref = None;
        let at = match start {
            Start::Carry(at) => {
                // What the queue before played as another version of itself doesn't matter now.
                self.playing_as = None;
                at
            }
            _ => Duration::ZERO,
        };
        self.start_current(at, true, start);
    }

    /// Something the listener asked for is still being looked up, and plays once it's found.
    pub(super) fn play_on_its_way(&self) -> bool {
        self.play_pending.is_some() || self.offline_play_pending.is_some() || self.link_pending.as_ref().is_some_and(plays)
    }

    /// Whatever was about to play doesn't: something else does.
    pub(super) fn drop_pending_play(&mut self) {
        self.play_pending = None;
        self.offline_play_pending = None;
        self.link_pending.take_if(|l| plays(l));
    }

    /// Put last session's queue back, paused at the saved position, without loading audio.
    pub(super) fn restore_session(&mut self, json: &str) {
        let Ok(s) = serde_json::from_str::<Session>(json) else { return };
        let Some(track) = s.queue.get(s.index).cloned() else { return };
        // It stopped on a song that's hidden now: nothing to pick up.
        if self.hide_explicit && track.explicit {
            return;
        }
        self.queue.adopt(super::queue::restored(s.queue, &s.radio, s.playlists, &s.unshuffled_rows), s.index, s.unshuffled);
        self.queue_list = s.list;
        self.queue_source = self.queue_list.as_ref().and_then(super::queue::QueueList::target);
        self.played_title = self.queue_source.clone().zip(s.source_title);
        self.queue.restore_mixed(s.mixed);
        self.queue.restore_queued(s.queued);
        self.queue.restore_joined(s.joined);
        self.queue.hidden_asked = s.hidden_asked;
        let shown = s.playing_as.clone().unwrap_or_else(|| track.clone());
        self.playing_as = s.playing_as.map(|song| PlayingAs { generation: self.generation, listed: track.id.clone(), song });
        let dur = shown.duration.map_or(s.duration_ms, |d| d as u64 * 1000);
        self.audio.status.duration_ms.store(dur, Ordering::Relaxed);
        self.audio.status.position_ms.store(s.position_ms, Ordering::Relaxed);
        self.resume_at = Some(Duration::from_millis(s.position_ms));
        self.listened_at = s.listened_at;
        self.request_art();
        self.show_in_media(&shown);
        self.want_lyrics(shown);
        self.request_heatmap();
    }

    /// The current track waits paused where it was left, nothing of it loaded: its start
    /// (and that place's part) is fetched ahead, so Play doesn't wait on YouTube. Only so
    /// much (`stream::HEAD_BLOCKS`): the rest comes once it plays.
    pub(super) fn prefetch_restored(&self) {
        let (Some(at), Some(track)) = (self.resume_at, self.current()) else { return };
        let req = restored_prefetch(track, at, self.playing_as(), self.song_of_current(track), self.jam.active(), crate::downloads::indexed(&track.id));
        if let Some(req) = req {
            self.backend.request(req);
        }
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
        let idle = !self.playing() && !self.buffering && !self.jam.active() && !self.phone_plays() && self.smoke.is_none();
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
        let idle = !self.playing() && !self.buffering && !self.jam.active() && !self.phone_plays();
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
        self.video_pref = None;
        self.queue_source = None;
        self.queue_list = None;
        self.played_search = None;
        self.played_radio = None;
        self.listened_at = q.watched_at;
        self.audio.send(AudioCmd::Stop);
        self.hold_at_start(&track);
        self.prefetch_restored();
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
        self.want_lyrics(track.clone());
        self.request_heatmap();
    }

    /// Nothing plays on from the current song (the queue ran out, only hidden songs are
    /// left, or it wouldn't play) and the player has let go of it: it waits at its start.
    /// Play or its row starts it again as a new play; the seek bar moves where it starts.
    pub(super) fn park_at_start(&mut self) {
        self.audio.status.position_ms.store(0, Ordering::Relaxed);
        self.resume_at = Some(Duration::ZERO);
        self.resume_counts = true;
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
            // The song ends there, and the next one starts.
            Some(Sleep::SongEnd) if self.phone_plays() => self.set_sleep(None),
            // Not told yet, a phone would play on: once it can be, or the music is here.
            Some(Sleep::At(_)) if self.phone_plays() && !self.phone_hears() => {}
            Some(Sleep::At(at)) if at <= std::time::Instant::now() => {
                self.sleep = None;
                if self.ask_phone(crate::aerilink::Cmd::Pause { moved: false }) {
                    return;
                }
                // Nor does the queue play on when its next songs arrive.
                self.stop_waiting();
                // The audio thread's pause doesn't hold back a song still loading: it would
                // start once it came. Call it off, to wait where it was for Play.
                if self.buffering {
                    self.call_off_loading(self.audio.status.position());
                }
            }
            _ => {}
        }
    }

    /// The song still loading doesn't start: it waits at `at`, for Play.
    fn call_off_loading(&mut self, at: Duration) {
        self.generation = self.alloc_generation();
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        self.audio.send(AudioCmd::StopAt(at));
        self.seek_drag = None;
        self.resume_counts = at.is_zero();
        self.hold_interrupted_track(at);
    }

    /// Playing, or paused, whichever it is now: a paired phone's Play and Pause, which may come
    /// late or twice, and the media controls' while one plays.
    pub(super) fn set_playing(&mut self, on: bool) {
        use crate::aerilink::Cmd;
        if self.ask_phone(if on { Cmd::Play } else { Cmd::Pause { moved: false } }) {
            return;
        }
        if self.queue.index.is_none() || self.jam.guest() {
            // The host's to do, and its answer takes a moment: asked for only if it's a change.
            if self.playing() != on {
                self.toggle();
            }
        } else if on {
            if self.resume_at.is_some() {
                self.toggle();
            } else if !self.buffering && !self.wait_again() {
                self.resume_play();
            }
        } else {
            self.pause();
        }
    }

    /// Pause, also what would only start later: a song still loading, or the ones awaited at
    /// the queue's end. The audio thread's pause holds back neither.
    pub(super) fn pause(&mut self) {
        if self.buffering {
            self.call_off_loading(self.starting_at);
        } else {
            self.stop_waiting();
            self.audio.send(AudioCmd::Pause);
        }
    }

    /// Resume a paused play, or restart a paused live broadcast close to the live edge so
    /// audio and video start together instead of audio continuing from stale buffered segments.
    pub(super) fn resume_play(&mut self) {
        if restarts_live_on_resume(self.is_live(), self.playing(), self.buffering) {
            self.play_current_at(Duration::ZERO, false);
        } else if !self.is_live() || self.playing() {
            self.audio.send(AudioCmd::Resume);
        }
    }

    /// Take over the queue a paired phone was playing, from where it was there. The phone has
    /// counted the play for the account already.
    pub(super) fn take_over(&mut self, g: crate::aerilink::Give) {
        self.note_where_left();
        self.left_from = None;
        self.drop_pending_play();
        self.queue.adopt(g.items, g.index, g.order);
        self.queue.repeat = super::aerilink::repeat_from(g.repeat);
        self.ended = false;
        self.recoveries = 0;
        // Another song than the one before, though not a new play: nothing of that one's goes on.
        self.listening.end(crate::history::End::Changed);
        self.scrobble = None;
        self.playing_as = None;
        self.resume_as_song = false;
        self.video_choice = None;
        self.video_pref = None;
        self.queue_source = None;
        self.queue_list = None;
        self.played_search = None;
        self.played_radio = None;
        if g.playing {
            return self.play_current_at(g.pos, false);
        }
        let Some(track) = self.current().cloned() else { return };
        self.clear_staged();
        self.hold_at(&track, g.pos);
    }

    /// `track` (the current one), which plays on another device or did, waits at `at`, paused.
    pub(super) fn hold_at(&mut self, track: &Track, at: Duration) {
        self.call_off_loading(at);
        self.hold_at_start(track);
        self.resume_counts = at.is_zero();
        self.seek_to(at);
        self.prefetch_restored();
    }

    /// The song ran out with the sleep timer set to its end: the next song waits at its
    /// start, paused (on Repeat one, or at the end of the queue, this one does).
    pub(super) fn sleep_at_song_end(&mut self) {
        self.set_sleep(None);
        // At the end of what has come of a playlist still loading, `advance` marks the queue
        // to play on when the rest arrives: not while asleep, so this song waits instead.
        if !self.repeats_one() && !self.advance_skipping_hidden() {
            self.queue.started();
        }
        self.playing_as = None;
        let Some(track) = self.current().cloned() else { return };
        self.hold_at_start(&track);
    }

    pub(super) fn session_json(&self) -> Option<String> {
        // A song that's only on the phone it plays on.
        if self.current_id() == Some("") {
            return None;
        }
        let (queue, index) = self.queue.saved()?;
        serde_json::to_string(&Session {
            queue,
            index,
            unshuffled: self.queue.saved_order(),
            unshuffled_rows: self.queue.saved_unshuffled_rows(),
            mixed: self.queue.saved_mixed(),
            queued: self.queue.saved_queued(),
            radio: self.queue.saved_radio(),
            playlists: self.queue.saved_playlists(),
            joined: self.queue.saved_joined(),
            hidden_asked: self.queue.hidden_asked,
            position_ms: self.audio.status.position().as_millis() as u64,
            duration_ms: self.audio.status.duration().map_or(0, |d| d.as_millis() as u64),
            listened_at: if self.playing() { crate::unix_secs() } else { self.listened_at },
            playing_as: self.playing_as().cloned(),
            list: self.queue_list.clone(),
            source_title: self.queue_source.as_ref().and_then(|s| self.source_label_and_name(s)).map(|(_, name)| name),
        })
        .ok()
    }

    /// The song's download failed partway: pick it up where it stopped from a fresh
    /// stream, rather than letting it end early and skip to the next one. If that keeps
    /// failing, or the song is paused, stay on it, ready to resume from there.
    pub(super) fn recover(&mut self, at: Duration, failure: crate::stream::DownloadFailure) {
        const MAX_RECOVERIES: u32 = 3;
        let reason = failure.reason;
        if failure.offer_backup && self.offer_backup_stream(at) {
            log::warn!("playback interrupted at {at:?} ({reason}); offering the backup stream");
            return;
        }
        // A seek while paused ran into it: the song waits there, and Play opens a fresh stream.
        if self.audio.status.left_paused() {
            log::warn!("playback interrupted at {at:?} ({reason}) while paused; waiting for Play");
            self.audio.send(AudioCmd::StopAt(at));
            self.hold_interrupted_track(at);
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
        self.audio.status.show_waiting_at(at);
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
        let live = self.is_live();
        let t = self.playing_track().filter(|t| track_has_video(t, live) && !self.jam.active() && !self.phone_plays())?;
        (self.video_on() || self.playing_as().is_some()).then_some(t)
    }

    /// What the Song/Video switch shows picked: on a song, whether its music video plays
    /// in its place; on a video, this play's Video choice (or the setting).
    pub(super) fn video_picked(&self) -> bool {
        let live = self.is_live();
        match self.current() {
            Some(t) if !track_has_video(t, live) => self.playing_as().is_some(),
            Some(_) => self.video_choice().unwrap_or(self.video_default() && self.playing_as().is_none()),
            None => self.video_default(),
        }
    }

    /// The current song's music video, for its Song/Video switch. Asked for the first
    /// time it's wanted, once per song.
    pub(super) fn song_video(&mut self) -> Option<crate::ytm::MusicVideo> {
        if self.is_live() {
            return None;
        }
        let t = self.current().filter(|t| !t.has_video() && !self.jam.active())?.clone();
        // An episode of a podcast added by its RSS feed plays from the feed's own file:
        // YouTube has no video of it.
        if self.audio.status.stream_info(self.generation).is_some_and(|i| i.origin == crate::quality::Origin::Podcast) {
            return None;
        }
        self.song_video_of(&t)
    }

    /// `t`'s music video, looked up and cached once. `None` while it's looked up, when it
    /// has none, or when it's hidden here.
    fn song_video_of(&mut self, t: &Track) -> Option<crate::ytm::MusicVideo> {
        if t.has_video() || self.jam.active() {
            return None;
        }
        if !self.music_videos.contains_key(&t.id) {
            let t = t.clone();
            if self.music_videos.len() >= 1000 {
                self.music_videos.clear();
            }
            if let Some(video) = own_video(&t) {
                self.music_videos.insert(t.id, Some(crate::ytm::MusicVideo { video, offset_ms: 0 }));
            } else {
                self.music_videos.insert(t.id.clone(), None);
                self.backend.request(Req::MusicVideo(t));
                return None;
            }
        }
        self.known_video(t).cloned()
    }

    /// `t`'s music video, if it has been looked up and isn't hidden here.
    fn known_video(&self, t: &Track) -> Option<&crate::ytm::MusicVideo> {
        self.music_videos.get(&t.id)?.as_ref().filter(|found| !(self.hide_explicit && found.video.explicit))
    }

    /// The music video `t` will start as when it comes on, after a remembered Video pick.
    pub(super) fn video_ahead(&self, t: &Track) -> Option<&crate::ytm::MusicVideo> {
        auto_song_video(self.video_pref, self.jam.active(), t.has_video(), false).then(|| self.known_video(t)).flatten()
    }

    /// `video_ahead`, asking for it first if it hasn't been: known by the time `t` comes on,
    /// `t` doesn't start as its song and then again as the video.
    fn look_up_video_ahead(&mut self, t: &Track) -> Option<crate::ytm::MusicVideo> {
        if auto_song_video(self.video_pref, self.jam.active(), t.has_video(), false) { self.song_video_of(t) } else { None }
    }

    /// A remembered Video pick: start the current song's music video when it's known, or
    /// ask for it first and let the answer swap it in. Nothing for a video or with none.
    pub(super) fn play_remembered_video(&mut self) {
        let Some(t) = self.current().cloned() else { return };
        if !auto_song_video(self.video_pref, self.jam.active(), track_has_video(&t, self.is_live()), self.playing_as().is_some()) {
            return;
        }
        if self.song_video_of(&t).is_some() {
            self.play_music_video();
        }
    }

    /// Where the current track is: where it's to start from when it's waiting to (a
    /// switch made while paused) or still loading, or the player's position.
    pub(super) fn current_at(&self) -> Duration {
        if self.phone_plays() {
            return self.audio.status.position();
        }
        self.resume_at.unwrap_or_else(|| if self.buffering { self.starting_at } else { self.audio.status.position() })
    }

    /// How far the music video playing for the current song runs ahead of the song.
    pub(super) fn video_offset(&self) -> i64 {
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
        let at = self.current_at();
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
        let Some(found) = self.song_video() else { return };
        let Some(listed) = self.current_id().map(str::to_owned) else { return };
        self.choose_video(true);
        let at = shifted(self.current_at(), found.offset_ms);
        let same_upload = found.video.id == listed;
        self.playing_as = Some(PlayingAs { generation: self.generation, listed, song: found.video });
        // An episode's video is the same upload: the picture joins the sound playing already.
        if same_upload {
            self.request_segments();
            return;
        }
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
        if !self.phone_plays() {
            self.note_list_place(&track.id);
        }
        // A link's time goes before where it was left (#597).
        let linked = if at.is_zero() && !swap && !kept { self.link_start(&track.id, track.duration) } else { None };
        // A long track picked again picks up where it was left (not in a jam, which plays
        // at the host's position). Come to by Next, the queue or radio, it starts over.
        let resumed = (linked.is_none() && picked && at.is_zero() && report && !swap && !self.jam.active()).then(|| self.resume.at(&track.id)).flatten();
        let at = resumed.unwrap_or(at);
        if self.phone_plays() && !self.phone_stays_behind() {
            return self.play_on_phone(linked.unwrap_or(at));
        }
        // Picking up mid-song (a resume, a download that broke off): the position is the
        // song version's when one was playing, so that goes on; a music video stays one.
        // Likewise a song's music video.
        let mut carried = if kept || (at.is_zero() && !swap) || self.jam.active() { None } else { self.playing_as().cloned() };
        // A remembered Video pick starts the next song as its music video when one is
        // known, from the song's place in it; an unknown one is looked up and swapped in.
        let mut video_offset = None;
        let same_live = !report && self.is_live();
        if !swap
            && auto_song_video(self.video_pref, self.jam.active(), track_has_video(&track, same_live), carried.is_some())
            && let Some(found) = self.song_video_of(&track)
        {
            carried = Some(found.video);
            video_offset = Some(found.offset_ms);
        }
        // A link's time is a new play starting partway in: no picking up, as from 0:00.
        let from = linked.unwrap_or(at);
        let from_start = from.is_zero();
        // `listed_at`: the same place in the track as listed, which plays if its video won't.
        let (from, listed_at) = match video_offset {
            Some(ms) => (shifted(from, ms), from),
            None if carried.is_some() => (from, shifted(from, -self.video_offset())),
            None => (from, from),
        };
        self.queue.started();
        self.clear_staged();
        // Live HLS video follows the audio clock from 0:00, so drop any live player from the
        // previous generation (e.g. resume or recovery after Interrupted).
        if self.is_live() || self.video.as_ref().and_then(|(_, p, _)| p.as_ref()).is_some_and(crate::video::Player::is_live) {
            self.video = None;
            self.resting_video = None;
        }
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        let before = self.generation;
        self.generation = self.alloc_generation();
        self.queue.expect_playback(self.generation);
        let joining = self.joining.take();
        if let Some((at, speed)) = joining {
            self.audio.status.join(crate::audio::Joining { generation: self.generation, at, speed });
        }
        // The same play going on (a download that broke off, a video swapped for its song):
        // Last.fm and ListenBrainz have heard of it, and it may have been scrobbled.
        if !report
            && let Some((g, _)) = &mut self.scrobble
            && *g == before
        {
            *g = self.generation;
        }
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        self.audio.status.play_asked();
        let shown = carried.clone().unwrap_or_else(|| track.clone());
        self.audio.status.duration_ms.store(shown.duration.map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
        // A song running into the next crossfades (so does Next, when that's switched
        // on); going back or picking a song cuts over. A jam's guest starts the next
        // song where the host is in it, a little past its start, and a song's music video
        // starts where the song does in it.
        let handoff = self.handoff && joining.is_none() && (from_start || self.jam.guest());
        // `Stop` would end the preview, which is to play on till its song has loaded.
        let carry = matches!(start, Start::Carry(_));
        let carried_before = self.audio.status.carry_gen.swap(if carry { self.generation } else { 0 }, Ordering::AcqRel) != 0;
        if carried_before && !carry {
            // Skipped before it took over: nothing else would end the preview if this one fails.
            self.audio.send(AudioCmd::EndPreview);
        }
        self.audio.send(match joining {
            Some(_) => AudioCmd::StopAt(from),
            None if handoff || carry => AudioCmd::Handoff,
            None => AudioCmd::Stop,
        });
        self.song_sound.crossfading_into = (handoff && self.crossfade).then_some(self.generation);
        self.audio.send(AudioCmd::Warm);
        self.buffering = true;
        self.starting_at = from;
        self.seek_drag = None;
        // A carried song version goes with its music video, which plays if the song won't.
        // A kept row uses the current preference even when its play starts partway in.
        let song_of = if carried.is_none() && (at.is_zero() || swap || kept) { self.song_of_current(&track) } else { None };
        self.playing_as = carried.clone().map(|song| PlayingAs { generation: self.generation, listed: track.id.clone(), song });
        self.song_lookup = song_of.is_some().then_some(self.generation);
        self.start_sound(Arc::default());
        self.backend.request(Req::Play { video_id: track.id.clone(), generation: self.generation, at: from, listed_at, report, song_of, song: carried.map(Box::new), ask: asked_of_sources(&track, self.jam.active()) });
        self.note_play(report);
        self.show_in_media(&shown);
        if let Some(m) = &mut self.media {
            m.start(from);
        }
        // Background art follows the track; lyrics and segments, what plays.
        self.request_art();
        self.ask_album();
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
        self.listening.end(crate::history::End::Done);
        if let Some(id) = self.left_from.take() {
            self.resume.forget(&id);
        }
    }

    /// The track playing is as good as over: on to the next, or to it again on Repeat one.
    /// With nothing to go on to, it plays on.
    pub(super) fn go_on_from_end(&mut self) {
        let before = self.generation;
        self.listening.played_out();
        if self.repeats_one() {
            self.play_current();
        } else {
            self.go_on();
        }
        if self.generation == before {
            self.listening.plays_on();
        }
    }

    /// The playing track's title, artist and length for the system's media controls,
    /// with the listed track's art (what the app shows too).
    pub(super) fn show_in_media(&mut self, shown: &Track) {
        let Some(track) = self.current().cloned() else { return };
        let live = self.is_live();
        let Some(m) = &mut self.media else { return };
        // Windows fetches a cover URL on its own, using its own proxy and DNS settings only.
        let by_url = matches!(crate::proxy::active(), crate::proxy::Setting::System) && !crate::proxy::dns_active();
        let art = if crate::covers::hidden() { None } else { backend::art_url(&track) };
        m.set_track(&shown.title, &shown.artist_line(), shown.album.as_ref().map(|a| a.name.as_str()), art.as_deref().filter(|_| by_url), shown.duration.filter(|&d| d > 0 && !live));
        if !by_url && let Some(url) = art {
            self.fetch_media_cover(track.id.clone(), url);
        }
    }

    /// Lyrics, SponsorBlock segments and the "Most replayed" graph for `playing`, which
    /// timing is its own.
    pub(super) fn refresh_lyrics(&mut self, playing: Track) {
        self.want_lyrics(playing);
        self.segments = None;
        self.request_segments();
        self.request_heatmap();
    }

    /// Ask YouTube for what plays' "Most replayed" graph, once a run. Not while a music
    /// video's song version is being looked up: what plays isn't known yet.
    fn request_heatmap(&mut self) {
        if self.song_lookup() {
            return;
        }
        let Some(id) = self.playing_id().filter(|id| crate::jam::is_video_id(id) && !self.heatmaps.contains_key(*id)).map(str::to_owned) else { return };
        self.request_watch_info(id);
    }

    /// Ask for the "Most replayed" graph and like count of the video `id`, which aren't known.
    pub(super) fn request_watch_info(&mut self, id: String) {
        let playing = self.playing_id().map(str::to_owned);
        make_room(&mut self.heatmaps, playing.as_deref());
        make_room(&mut self.likes, playing.as_deref());
        self.heatmaps.insert(id.clone(), None);
        self.likes.insert(id.clone(), None);
        self.backend.request(Req::Heatmap { video_id: id });
    }

    /// What plays' "Most replayed" graph, when YouTube has one made for `secs` of it.
    pub(super) fn heatmap(&self, secs: f32) -> Option<&crate::heatmap::Heatmap> {
        self.heatmaps.get(self.playing_id()?)?.as_ref().filter(|h| h.fits(secs))
    }

    /// Have what plays measured for its seek bars, once a run, if they show that.
    pub(super) fn request_waveform(&mut self) {
        if !self.waveform_seek_bar || self.waveform_asked == Some(self.generation) || self.song_lookup() || !self.audio.status.started(self.generation) {
            return;
        }
        let Some(id) = self.playing_id().filter(|id| !self.waveforms.contains_key(*id)).map(str::to_owned) else { return };
        // A few kB each.
        if self.waveforms.len() >= 500 {
            self.waveforms.clear();
        }
        self.waveform_asked = Some(self.generation);
        self.backend.request(Req::Waveform { video_id: id });
    }

    /// The shape of what plays, when it's been measured for `secs` of it.
    pub(super) fn waveform(&self, secs: f32) -> Option<&crate::waveform::Waveform> {
        self.waveforms.get(self.playing_id()?)?.as_ref().filter(|w| self.waveform_seek_bar && w.fits(secs))
    }

    /// How many people like what plays on YouTube, once known and when not hidden.
    pub(crate) fn playing_likes(&self) -> Option<u64> {
        *self.likes.get(self.playing_id()?)?
    }

    /// `playing`'s lyrics are the ones to show, asked for when `ask_lyrics` says. The same
    /// song again keeps what it has, loaded or on its way; an empty answer (no lyrics, or
    /// a lookup that failed offline) is asked for again.
    pub(super) fn want_lyrics(&mut self, playing: Track) {
        use super::lyrics_ask::Held;
        self.lyric_view.reset();
        let held = match &self.lyrics {
            Some((id, set)) if *id == playing.id => {
                if set.sources.is_empty() { Held::Empty } else { Held::Lyrics }
            }
            _ => Held::Nothing,
        };
        if self.lyrics_ask.want(playing, held, std::time::Instant::now()) {
            self.lyrics = None;
            self.lyrics_custom = false;
            self.lyrics_extras = None;
            self.extras_asked = None;
        }
    }

    /// Lyrics are on screen: now playing on them (or on a video, with its line), or the
    /// mini player in its lyrics mode. The mini player is the window itself, so neither
    /// shows while it's minimized or in the tray.
    pub(super) fn lyrics_on_screen(&self) -> bool {
        if self.window_hidden || self.current().is_none() {
            return false;
        }
        if self.mini.busy() {
            self.mini.lyrics_on()
        } else {
            self.np_open && (self.np_tab == super::NpTab::Lyrics || self.shown_video().is_some())
        }
    }

    /// Every frame: ask for the playing song's lyrics once they're due (see `lyrics_ask`).
    pub(super) fn ask_lyrics(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        let playing = self.playing() && !self.buffering;
        // Stalled midway (the download fell behind): not heard, and looked at again soon.
        let heard = self.lyrics_ask.moving(playing, self.audio.status.position(), now);
        if playing && !heard && self.lyrics_ask.waiting() {
            ctx.request_repaint_after(super::lyrics_ask::STALLED);
        }
        // A remote control client shows them with this window covered or in the tray too.
        let elsewhere = self.remote.wants_lyrics();
        let seen = super::lyrics_ask::Seen {
            on_screen: self.lyrics_on_screen() || (elsewhere && heard),
            hidden: self.window_hidden && !elsewhere,
            playing: heard,
        };
        match self.lyrics_ask.poll(now, seen) {
            super::lyrics_ask::Due::Now(track) => {
                log::debug!("lyrics: asking for {} (on screen: {}, playing: {})", track.id, seen.on_screen, seen.playing);
                let edit = self.lyric_edits.of(&track.id);
                self.backend.request(Req::Lyrics { track, edit });
            }
            super::lyrics_ask::Due::After(wait) => ctx.request_repaint_after(wait),
            super::lyrics_ask::Due::Wait => {}
        }
    }

    /// Ask for `track`'s lyrics now, outside the usual wait (Settings, as a source is
    /// switched on): it isn't asked for a second time when it's due or wanted again.
    pub(super) fn ask_lyrics_now(&mut self, track: Track) {
        // Nobody has any for a song that's only on a phone.
        if !super::integrations::can_be_named(&track) {
            return;
        }
        self.lyrics_ask.asked_elsewhere(&track.id, std::time::Instant::now());
        let edit = self.lyric_edits.of(&track.id);
        self.backend.request(Req::Lyrics { track, edit });
    }

    /// Keep the queue topped up so autoplay never stalls at the end; a playlist still
    /// coming in goes first.
    pub(super) fn top_up(&mut self) {
        if self.autoplay && self.radio_pending.is_none() && !self.jam.guest() && !self.phone_plays() && self.queue.fill.is_none() && self.queue.at_end_past(&self.hiding) && self.queue.repeat != Repeat::All
            && let Some(t) = self.current().cloned()
        {
            self.ask_top_up(t, self.autoplay_related);
        }
    }

    /// Autoplay's songs after `t`: its `related` ones or its radio.
    pub(super) fn ask_top_up(&mut self, t: Track, related: bool) {
        self.ask_radio(t, None, related);
        self.radio_top_up = Some(self.radio_asks);
    }

    pub(crate) fn set_eq(&self) {
        self.audio.set_eq(self.eq_on, &self.eq_gains, self.eq_no_clip, 0);
    }

    /// The song now current plays at `speed`, its own: set before it can start, not with the
    /// next frame, and out of the way of the one before, which may still be fading out.
    fn start_sound(&mut self, speed: Arc<crate::audio::tempo::Speed>) {
        self.audio.use_speed(speed);
        self.song_sound.starting = true;
        self.sync_song_sound();
        self.sync_tempo();
    }

    /// Every frame: a jam starting or ending changes it too. Normal in a jam, where
    /// everyone hears the same song at the same moment (and no reverb or bass, which are only
    /// for here: downloads don't get them either). What's shown is what's heard, so a
    /// transpose that can't go as low is held where it can (`Tempo::heard`).
    pub(super) fn sync_tempo(&mut self) {
        // Sing stays on in a jam: it's only what this computer hears.
        crate::sing::set_level(self.sing_level as f32 / 100.0);
        let in_use = self.tempo_in_use();
        let tempo = self.sound().tempo.heard(in_use);
        if in_use {
            self.transpose = tempo.transpose;
        }
        // With all of it back to normal by hand, "Keep the pitch" holds again.
        if !self.tempo_changed() {
            self.pitch_follows = false;
        }
        tempo.put_in(&self.audio.status.speed_arc());
        if self.sound_waits() {
            return;
        }
        // Crossfaded into, they come in along with the song.
        let over = self.song_sound.crossfading_into.take().map_or(0, |generation| self.audio.status.fades_in(generation));
        // Told again even when they're the same: skipped to in the middle of a crossfade, its
        // glide would go on without the song it was for.
        let anew = std::mem::take(&mut self.song_sound.starting);
        if std::mem::take(&mut self.song_sound.eq_due) || anew {
            self.audio.set_eq(self.eq_on, &self.eq_gains, self.eq_no_clip, over);
        }
        self.audio.set_bass(tempo.bass, over, anew);
        self.audio.set_reverb(tempo.reverb, tempo.room, over, anew);
    }

    /// Speed, transpose, reverb or bass moved off normal.
    pub(super) fn tempo_changed(&self) -> bool {
        (self.speed - 1.0).abs() > 0.001 || self.transpose != 0 || self.reverb > 0 || self.bass > 0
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

    pub(super) fn alloc_generation(&mut self) -> u64 {
        self.gen_counter += 1;
        self.gen_counter
    }

    /// What track gapless handoff should stage after the current song (`Queue::gapless_next`).
    fn gapless_next(&self, repeat_one: bool) -> Option<&Track> {
        self.queue.gapless_next(repeat_one, &self.hiding)
    }

    /// Stage the next track's decoder ahead of the current song's end for gapless handoff.
    pub(super) fn stage_next(&mut self, after: u64) {
        if after != self.generation || !self.gapless || self.crossfade || self.jam.guest() || self.is_live() || !self.audio.status.started(after) {
            return;
        }
        // A-B repeat goes back before the end: no next song to fetch on every pass.
        if self.ab_stretch().is_some() {
            return;
        }
        let repeat_one = self.repeats_one();
        let Some(track) = self.gapless_next(repeat_one).cloned() else { return };
        // To play as its music video: that's what is staged. One to start partway in opens
        // there when this song ends.
        let video = self.look_up_video_ahead(&track);
        if video.as_ref().is_some_and(|v| !video_follows_gapless(v.offset_ms)) {
            return;
        }
        let video = video.map(|v| v.video);
        // The song playing may have changed since the last frame.
        self.sync_song_sound();
        let speed = Arc::<crate::audio::tempo::Speed>::default();
        self.staged_tempo(&track, video.as_ref()).put_in(&speed);
        let song_of = self.song_of(&track);
        let generation = self.alloc_generation();
        let plays = video.as_ref().unwrap_or(&track).clone();
        let fallback_duration_ms = plays.duration.map_or(0, |d| d as u64 * 1000);
        self.audio.status.staged_gen.store(generation, Ordering::Release);
        self.staged = Some(StagedNext { after, generation, repeat_one, want_song: song_of.is_some(), want_video: video.is_some(), track, song: video, speed: speed.clone() });
        let ask = asked_of_sources(&plays, self.jam.active());
        self.backend.request(Req::StageNext { video_id: plays.id, after, generation, song_of, fallback_duration_ms, ask, speed });
    }

    /// Drop any staged gapless next track (when the queue, repeat/shuffle, or settings change).
    pub(super) fn clear_staged(&mut self) {
        if self.staged.take().is_some() {
            self.audio.status.staged_gen.store(0, Ordering::Release);
            self.audio.send(AudioCmd::ClearNext);
        }
    }

    /// Every frame: if what plays next no longer matches the staged gapless track, drop it so
    /// the audio engine won't play the wrong one. One that does is kept at its speed, which
    /// may change until then.
    pub(super) fn sync_staged(&mut self) {
        let Some(staged) = &self.staged else { return };
        let repeat_one = self.repeats_one();
        let expected = self.gapless_next(repeat_one);
        let matches = self.gapless
            && !self.crossfade
            && !self.jam.guest()
            && !self.is_live()
            && staged.after == self.generation
            && staged.repeat_one == repeat_one
            && expected.is_some_and(|t| t.id == staged.track.id && self.wants_song_version(t) == staged.want_song && self.video_ahead(t).is_some() == staged.want_video);
        if matches {
            self.staged_tempo(&staged.track, staged.song.as_ref()).put_in(&staged.speed);
        } else {
            self.clear_staged();
        }
    }

    /// Stop an already-started gapless track that has no queue slot to advance into.
    fn stop_untracked_gapless(&mut self) {
        self.generation = self.alloc_generation();
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        self.audio.send(AudioCmd::Stop);
        if !self.jam.guest() {
            self.park_at_start();
            self.ended = self.queue.at_end_past(&self.hiding);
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
                        self.go_on();
                    }
                }
                if self.generation == before {
                    self.stop_untracked_gapless();
                }
            }
            return;
        };
        // The staged song is never a hidden one (`gapless_next`, `sync_staged`): the queue
        // steps onto what the audio now plays.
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
        // The next song starts from the setting, not the switch's choice of the one before.
        self.video_choice = None;
        self.recoveries = 0;
        self.skip_streak = 0;
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        self.buffering = false;
        self.seek_drag = None;
        let track = self.current().cloned().unwrap_or(staged.track);
        if !self.audio.status.is_live(generation) {
            self.queue.clear_live(&track.id);
        }
        // Gapless is on by default: most songs of a playlist played through start here.
        self.note_list_place(&track.id);
        let shown = match staged.song {
            Some(song) => {
                let song = Track { album: song.album.or(track.album.clone()), year: song.year.or(track.year), thumbs: if song.thumbs.is_empty() { track.thumbs.clone() } else { song.thumbs }, ..song };
                self.playing_as = Some(PlayingAs { generation, listed: track.id.clone(), song: song.clone() });
                song
            }
            None => {
                self.playing_as = None;
                track
            }
        };
        self.start_sound(staged.speed);
        self.backend.request(Req::GaplessStarted { video_id: shown.id.clone(), generation });
        self.note_play(true);
        self.show_in_media(&shown);
        if let Some(m) = &mut self.media {
            m.start(Duration::ZERO);
        }
        self.request_art();
        self.ask_album();
        self.refresh_lyrics(shown);
        self.top_up();
        self.play_remembered_video();
        self.prefetch_next();
    }

    /// The listening history: a new play starts as `self.generation` (`!report`: the same
    /// one goes on, unless none is).
    fn note_play(&mut self, report: bool) {
        if !report && self.listening.carry_on(self.generation) {
            return;
        }
        let Some(mut song) = self.heard_song().map(crate::history::Song::of) else { return };
        // A music video played as its song version: lists hold it under the video's ID.
        if let Some(listed) = self.playing_as.as_ref().filter(|p| p.generation == self.generation && p.listed != song.id) {
            song.listed = Some(listed.listed.clone());
        }
        let context = self.play_context();
        let account = self.backend.history_account();
        self.listening.begin(self.generation, song, account, context);
    }

    /// Where the playing song came from, for the listening history.
    fn play_context(&self) -> Option<crate::history::Context> {
        use super::queue::QueueList as L;
        let (kind, id) = if self.queue.plays_elsewhere() {
            // Autoplay, radio, or added to the queue.
            ("queue", None)
        } else {
            match self.queue_list.as_ref()? {
                L::Album(id) => ("album", Some(id)),
                L::Playlist(id) | L::Offline(id) => ("playlist", Some(id)),
                L::Artist(id) => ("artist", Some(id)),
                L::History => ("history", None),
                L::Uploads => ("uploads", None),
                L::Downloads => ("downloads", None),
                L::Cached => ("cached", None),
                L::Recognized => ("recognized", None),
            }
        };
        Some(crate::history::Context { kind, id: id.cloned() })
    }

    /// With played songs kept on disk, the one playing is noted by name for Library › Cached:
    /// once a play, and again when its name comes in or a music video turns out to play as
    /// its song version.
    fn name_kept_song(&mut self) {
        if !self.audio_cache || self.phone_plays() || !self.audio.status.started(self.generation) {
            return;
        }
        let Some(track) = self.playing_track() else { return };
        if self.kept_named.as_ref().is_some_and(|(generation, id, title)| *generation == self.generation && *id == track.id && *title == track.title) {
            return;
        }
        let track = track.clone();
        self.kept_named = Some((self.generation, track.id.clone(), track.title.clone()));
        self.backend.name_kept_song(track);
    }

    /// Every frame: the listening history notes a stop and the song version a music
    /// video turned out to play as, and what it has to say is shown.
    pub(super) fn sync_history(&mut self, ctx: &egui::Context) {
        self.name_kept_song();
        let note = self.listening.frame(self.generation);
        // What actually plays: the song version standing in for a music video, or the video
        // itself again after the switch back (its own length goes with it). Only once what
        // was picked is playing: a switch still paused (`resume_at`), or loading, has played
        // nothing as that upload yet.
        let song = may_retag(self.resume_at.is_some(), self.audio.status.started(self.generation)).then(|| self.heard_song()).flatten();
        if self.listening.wants_song(self.current_id(), song)
            && let Some(song) = song.map(crate::history::Song::of)
        {
            self.listening.retag(song);
        }
        match note {
            Some(crate::history::Note::Cleared) => {
                self.recap.forget();
                self.toast(crate::tr!("settings-history-cleared"));
            }
            Some(crate::history::Note::Exported(n)) => self.toast(crate::tr!("settings-history-exported", count = n)),
            Some(crate::history::Note::Failed(e)) => self.toast(e),
            None => {}
        }
        self.sync_play_counts(ctx);
    }

    /// The plays the Most played sort goes by, read again whenever the history changes.
    /// The read runs on its own thread; what comes back is taken on a later frame.
    fn sync_play_counts(&mut self, ctx: &egui::Context) {
        let changes = self.listening.changes();
        if let Some(rx) = &self.play_counts.rx {
            match rx.try_recv() {
                Ok(Ok(plays)) => {
                    self.play_counts.ready = Some(Arc::new(plays));
                    self.play_counts.rx = None;
                    // The revision this read was asked for; a newer change is read again below.
                    self.play_counts_at = self.play_counts.asked;
                }
                Ok(Err(e)) => {
                    log::warn!("history: couldn't count plays: {e:#}");
                    self.play_counts.rx = None;
                    // The last counts stay; try again in a while, not on every frame.
                    self.play_counts.retry_at = Some(std::time::Instant::now() + PLAY_COUNTS_RETRY);
                }
                Err(crossbeam_channel::TryRecvError::Empty) => {}
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    self.play_counts.rx = None;
                    self.play_counts.retry_at = Some(std::time::Instant::now() + PLAY_COUNTS_RETRY);
                }
            }
        }
        if let Some(ready) = &self.play_counts.ready {
            self.find.plays = Arc::clone(ready);
        }
        if self.play_counts.rx.is_some() || self.play_counts_at == Some(changes) {
            return;
        }
        // Only count when a list is sorted by Most played; the counts are read when one is picked.
        if !self.find.uses_most_played() {
            return;
        }
        if let Some(at) = self.play_counts.retry_at {
            let now = std::time::Instant::now();
            if now < at {
                // Paused, nothing else may ask for a frame: one is asked for when the retry is due.
                ctx.request_repaint_after(at - now);
                return;
            }
        }
        self.play_counts.retry_at = None;
        let (tx, rx) = crossbeam_channel::bounded(1);
        let (dir, backend) = (self.backend.data_dir().to_owned(), self.backend.clone());
        let spawned = std::thread::Builder::new().name("play-counts".into()).spawn(move || {
            let _ = tx.send(crate::history::play_counts(&dir));
            backend.wake();
        });
        match spawned {
            Ok(_) => {
                self.play_counts.asked = Some(changes);
                self.play_counts.rx = Some(rx);
            }
            Err(e) => {
                log::warn!("history: couldn't start the play counts thread: {e}");
                self.play_counts.retry_at = Some(std::time::Instant::now() + PLAY_COUNTS_RETRY);
                ctx.request_repaint_after(PLAY_COUNTS_RETRY);
            }
        }
    }

    /// `t` is explicit while those are hidden: it won't play, and the toast says why.
    pub(super) fn explicit_hidden(&mut self, t: &Track) -> bool {
        let hidden = self.hide_explicit && t.explicit;
        if hidden {
            self.toast(crate::tr!("status-explicit-skipped"));
        }
        hidden
    }

    /// Repeat One replays the song, unless it's hidden, or an explicit one left to finish
    /// when those were hidden.
    pub(super) fn repeats_one(&self) -> bool {
        self.queue.repeats_one(&self.hiding)
    }

    /// Speakers are looked for while they may be wanted: the music plays on them (or
    /// reconnects to them), or the "Play on" menu was up a moment ago. Otherwise the mDNS
    /// listener stops: it wakes for every device announcing itself on the network, all day.
    pub(super) fn sync_speaker_search(&mut self, ctx: &egui::Context) {
        // Long enough that the menu opened again soon still has its speakers listed.
        const KEEP: Duration = Duration::from_secs(30);
        // Played on, they're kept looked for (the audio thread started it), and a while
        // after the music comes back here.
        if self.destination.is_remote() {
            self.speakers_wanted = Some(std::time::Instant::now());
            return;
        }
        let Some(at) = self.speakers_wanted else { return };
        let left = KEEP.saturating_sub(at.elapsed());
        if left.is_zero() {
            crate::destination::stop_looking();
            self.speakers_wanted = None;
        } else {
            ctx.request_repaint_after(left);
        }
    }

    /// Applies Settings › Playback › Find speakers on your network: on, speakers are looked
    /// for; off, they're forgotten, and ones playing hand the music back to Windows' default
    /// device.
    pub(super) fn set_local_network(&mut self) {
        use crate::destination::{self, Destination};
        destination::set_allowed(self.local_network);
        if self.local_network {
            destination::discover();
            self.speakers_wanted = Some(std::time::Instant::now());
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

    /// Settings › Content › Personalized search results: the search shown is asked for again
    /// in the order picked, and one gone back to is too. Always, even signed out or on its
    /// Library tab: an answer still on its way in the other order is dropped
    /// (`Resp::Search`), so one in this order has to follow. Not by `refresh`, which would
    /// clear what's typed in the settings' search.
    pub(super) fn set_personal_search(&mut self) {
        let super::Page::Search(q) = &self.page else {
            self.search = None;
            return;
        };
        let req = self.search_req(q);
        let waits = self.scope_for(q) == crate::ytm::Scope::Everywhere && self.search.as_ref().is_none_or(|s| &s.query != q);
        // A load of its own: the one before, should it fail, doesn't end this one's wait.
        let load = self.next_load();
        // Nothing to show meanwhile: the page waits for this one, as on Try again.
        if waits {
            self.page_load = load;
            self.loading = true;
            self.load_failed = false;
        }
        self.backend.request_load(req, load);
    }

    /// Settings › Music videos › Show music videos on Home: re-fetch Home with or without
    /// music videos, and strip any already shown when turned off.
    pub(super) fn set_home_videos(&mut self) {
        // Its next page would be the old feed's: the new Home brings its own.
        if let Some(h) = &mut self.home {
            h.continuation = None;
        }
        if !self.home_videos
            && let Some(h) = &mut self.home
        {
            strip_home_videos(&mut h.shelves);
        }
        super::HomeCache::store(self.backend.data_dir(), None);
        self.home_mood = false;
        self.request_home(None);
    }

    /// Settings › Song info: what's on screen is asked for again in the new language.
    pub(super) fn set_locale(&mut self) {
        self.backend.set_locale(self.locale);
        self.charts_country = None;
        // Under Settings, it's asked for again now; elsewhere, on the next visit.
        self.explore = None;
        if matches!(self.page, super::Page::Explore | super::Page::NewReleases) {
            self.loading = true;
            self.load_failed = false;
            self.backend.request_load(Req::Explore(self.preferred_artist_ids(), None), self.page_load);
        }
        self.search = None;
        self.scoped.clear();
        self.mood = None;
        self.listen_again = None;
        self.lists.outdate();
        self.home_mood = false;
        self.request_home(None);
        if self.logged_in {
            self.backend.request(Req::Library);
        }
        if matches!(self.page, super::Page::ListenAgain(_)) {
            self.refresh();
        }
    }

    pub(super) fn set_hide_explicit(&mut self) {
        self.queue.hide_explicit = self.hide_explicit;
        self.find.hide_explicit = self.hide_explicit;
        if !self.jam.guest() {
            self.queue.drop_explicit();
            self.phone_queue_anew();
            // What was fetched ahead may have gone.
            self.prefetch_next();
        }
        self.backend.set_hide_explicit(self.hide_explicit, self.restricted_mode);
        // Restricted Mode changes what Home is sent: the next visit asks for it again.
        self.home_stale = true;
    }

    /// This play's music video is still being looked up as a song.
    fn song_lookup(&self) -> bool {
        self.song_lookup == Some(self.generation)
    }

    /// Ask SponsorBlock about the playing video, when that's switched on.
    pub(super) fn request_segments(&mut self) {
        if !self.sponsorblock || self.segments.is_some() {
            return;
        }
        let Some(video_id) = segments_for(self.sponsorblock, self.song_lookup(), self.playing_as().or(self.current())).map(str::to_owned) else { return };
        self.backend.request(Req::Segments { video_id });
    }

    /// Jump over a SponsorBlock segment once playback is inside it; one that runs to the
    /// end finishes the song. A guest in a jam follows the host, who does the skipping.
    pub(super) fn skip_segments(&mut self, ctx: &egui::Context) {
        if !self.sponsorblock || self.jam.guest() || self.resume_at.is_some() || self.buffering || !self.playing() {
            return;
        }
        let Some((id, segs)) = &self.segments else { return };
        if segments_for(self.sponsorblock, self.song_lookup(), self.playing_as().or(self.current())) != Some(id.as_str()) {
            return;
        }
        // A seek takes a moment to show in the position: don't send it twice, but look again
        // once it has (nothing else may wake it, hidden).
        if let Some(left) = super::ab_loop::wait_left(self.segment_skipped, SKIP_SETTLE, std::time::Instant::now()) {
            ctx.request_repaint_after(left);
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
            // Wake up for the next one even when nothing else repaints. The position moves
            // at the song's speed, the clock in real time.
            if let Some(next) = segs.find(|s| s.start > pos) {
                let speed = (self.audio.status.speed() as f64).max(0.1);
                ctx.request_repaint_after(Duration::from_secs_f64((next.start - pos) / speed + 0.05));
            }
            return;
        };
        self.segment_skipped = Some(std::time::Instant::now());
        log::info!("sponsorblock: skipping {:.1}–{:.1} s", seg.start, seg.end);
        match self.ab_stretch() {
            // With A-B repeat, a skip to its end or past goes back to its start, as reaching
            // the end would; any other stays in the song, which doesn't finish while it loops.
            Some((start, end)) if pos >= end || seg.end >= end => self.loop_back(start),
            None if seg.end >= duration - 1.0 => self.go_on_from_end(),
            _ => self.audio.send(AudioCmd::Seek(Duration::from_secs_f64(seg.end))),
        }
    }

    /// Fetch whatever plays after the current track so skipping is instant.
    pub(super) fn prefetch_next(&mut self) {
        // Paused with nothing loaded, the current track's own fetch ahead (`prefetch_restored`)
        // is what's wanted; this one would take its place. Once it plays, the next is fetched.
        if self.resume_at.is_some() {
            return;
        }
        let Some(t) = self.queue.upcoming().filter(|t| self.staged.as_ref().is_none_or(|s| s.track.id != t.id)).cloned() else { return };
        // As the music video it will start as, once that's known (`Resp::MusicVideo`).
        let video = self.look_up_video_ahead(&t).map(|v| v.video);
        let song_of = self.song_of(&t);
        let plays = video.unwrap_or(t);
        let ask = asked_of_sources(&plays, self.jam.active());
        self.backend.request(Req::Prefetch { video_id: plays.id, song_of, ask, restored: None });
    }

    /// The queue was just replaced: whether what it plays from is a hidden artist's own page
    /// or album, whose songs then aren't skipped.
    fn note_hidden_asked(&mut self) {
        let by = match &self.queue_source {
            Some(crate::model::Target::Artist(id)) => vec![crate::model::Link { name: String::new(), id: Some(id.clone()) }],
            Some(crate::model::Target::Album(id)) => self.opened(id).map(|o| o.c.artists.clone()).unwrap_or_default(),
            _ => Vec::new(),
        };
        self.queue.hidden_asked = self.hiding.owns(&by, self.queue.entries.iter().map(|e| &e.track));
    }

    /// Advance the queue past hidden songs (`Queue::advance_past`).
    fn advance_skipping_hidden(&mut self) -> bool {
        self.queue.advance_past(&self.hiding)
    }

    /// Next, as asked for. At the queue's end with autoplay's next song taken out or still on
    /// its way, playback waits for one.
    pub(super) fn next(&mut self) {
        if self.go_on() {
            return;
        }
        self.top_up();
        // Autoplay's own is dropped when it comes, once Autoplay is off.
        if self.radio_pending.is_some() && (self.autoplay || self.radio_pending != self.radio_top_up) {
            self.wait_for_autoplay();
        }
    }

    /// On to the next song, if there's one: false at the queue's end, where the song playing
    /// plays on.
    pub(super) fn go_on(&mut self) -> bool {
        if self.jam.guest() {
            jam::request(self, crate::jam::Cmd::Skip);
            return true;
        }
        if self.ask_phone(crate::aerilink::Cmd::Next) {
            return true;
        }
        if !self.advance_skipping_hidden() {
            return false;
        }
        let ending = self.handoff;
        self.handoff = ending || self.crossfade_skips;
        self.play_current();
        self.handoff = ending;
        true
    }

    /// Nothing to advance to yet: the song stops (a buffered play too), and playback goes on
    /// if more of the playlist or an autoplay queue arrives.
    fn wait_for_autoplay(&mut self) {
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

    /// Whether playback goes on by itself once more songs join the queue.
    pub(super) fn waiting(&self) -> bool {
        self.ended || self.queue.fill.as_ref().is_some_and(|f| f.ran_out)
    }

    /// Paused at the queue's end: more songs still join it, but don't start by themselves.
    pub(super) fn stop_waiting(&mut self) {
        if self.waiting() {
            self.queue.call_off(self.generation);
        }
        self.queue.started();
        self.ended = false;
    }

    /// Play after a pause that called off the wait for more songs: on to them, or waiting
    /// again. False when there's nothing to go on to, so the song here plays.
    pub(super) fn wait_again(&mut self) -> bool {
        if !self.queue.take_called_off(self.generation) {
            return false;
        }
        let before = self.generation;
        self.next();
        self.generation != before || (self.resume_at.is_some() && self.waiting())
    }

    pub(super) fn skip_disliked(&mut self) {
        if self.jam.guest() || self.phone_plays() {
            return;
        }
        let generation = self.generation;
        // With just this track in the queue, Repeat all would play it again.
        if self.queue.repeat != Repeat::All || self.queue.entries.len() > 1 || self.queue.fill.is_some() {
            self.go_on();
        }
        if self.generation == generation {
            self.wait_for_autoplay();
        }
    }

    pub(super) fn prev(&mut self) {
        if self.jam.guest() {
            return jam::request(self, crate::jam::Cmd::Prev);
        }
        if self.ask_phone(crate::aerilink::Cmd::Prev) {
            return;
        }
        if !self.is_live() && self.audio.status.position() > Duration::from_secs(3) {
            self.seek_to(Duration::ZERO);
            return;
        }
        if self.queue.back_past(&self.hiding) {
            self.play_current();
        }
    }

    pub(super) fn seek_to(&mut self, at: Duration) {
        if self.is_live() {
            return;
        }
        self.seek_wheel_seeked(at.as_secs_f32());
        if self.ask_phone(crate::aerilink::Cmd::Seek(at)) {
            return;
        }
        // Play is for this song now.
        self.queue.called_off = None;
        if self.resume_at.is_some() {
            // Restored but not loaded yet (nothing for the player to seek): move the start point instead.
            self.resume_at = Some(at);
            self.audio.status.show_waiting_at(at);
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
        if self.toggle_phone() {
            return;
        }
        let playing = self.playing();
        if (!playing || self.resume_at.is_some()) && self.wait_again() {
            return;
        }
        if let Some(at) = self.resume_at {
            // Last session's song, already counted when it started then (unless it was
            // another device's).
            let report = std::mem::take(&mut self.resume_counts);
            self.play_current_at(at, report);
            return;
        }
        // The media controls catch up in `logic` once the player has switched.
        if playing {
            self.pause();
        } else {
            self.resume_play();
        }
    }

    /// The Shuffle button: on, or off putting the queue back in order (see `Queue::toggle_shuffle`).
    pub(super) fn toggle_shuffle(&mut self) {
        if self.jam.guest() {
            return self.toast(crate::tr!("jam-host-only-shuffle"));
        }
        if self.ask_phone(crate::aerilink::Cmd::Shuffle) {
            return;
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

    /// Current shuffle mode for the active queue (`Smart` collapses to `On` when
    /// Smart shuffle is disabled or playback is on a connected phone).
    pub(super) fn shuffle_state(&self) -> super::ShuffleState {
        if self.queue.shuffled() {
            if self.smart_shuffle_enabled && !self.phone_plays() && self.smart_shuffle {
                super::ShuffleState::Smart
            } else {
                super::ShuffleState::On
            }
        } else {
            super::ShuffleState::Off
        }
    }

    /// Next shuffle mode in the 3-state (`Off -> On -> Smart -> Off`) or 2-state
    /// (`Off -> On -> Off`) cycle.
    pub(super) fn next_shuffle_state(&self) -> super::ShuffleState {
        next_shuffle_state(self.shuffle_state(), self.smart_shuffle_enabled && !self.phone_plays())
    }

    /// Advance the active queue to the next shuffle mode (`Off -> On -> Smart -> Off`,
    /// or `Off -> On -> Off` when Smart shuffle is disabled or playing on a phone).
    pub(super) fn cycle_shuffle(&mut self) {
        self.set_shuffle_mode(self.next_shuffle_state());
    }

    /// Set the active queue's 3-state shuffle mode (Off / On / Smart), preserving jam,
    /// connected phone, album-unplayed, ran-out, top-up, and prefetch behavior from `toggle_shuffle`.
    pub(super) fn set_shuffle_mode(&mut self, mode: super::ShuffleState) {
        if self.jam.guest() {
            return self.toast(crate::tr!("jam-host-only-shuffle"));
        }
        let want_shuffled = mode != super::ShuffleState::Off;
        if self.phone_plays() {
            if want_shuffled != self.queue.shuffled() {
                self.ask_phone(crate::aerilink::Cmd::Shuffle);
            }
            return;
        }
        // An order of the host's own, which By listener would undo.
        self.jam.order = super::jam::Order::Added;
        let unplayed_only = self.shuffle_unplayed_albums && matches!(&self.queue_source, Some(crate::model::Target::Album(_)));
        let mode = if mode == super::ShuffleState::Smart && !self.smart_shuffle_enabled {
            super::ShuffleState::On
        } else {
            mode
        };
        match mode {
            super::ShuffleState::Off => {
                if self.queue.shuffled() {
                    self.queue.toggle_shuffle_with_history(unplayed_only);
                } else {
                    self.queue.drop_mixed();
                }
            }
            super::ShuffleState::On => {
                self.smart_shuffle = false;
                self.queue.drop_mixed();
                if !self.queue.shuffled() {
                    self.queue.toggle_shuffle_with_history(unplayed_only);
                }
            }
            super::ShuffleState::Smart => {
                if self.smart_shuffle && self.queue.shuffled() {
                    return;
                }
                self.smart_shuffle = true;
                if !self.queue.shuffled() {
                    self.queue.toggle_shuffle_with_history(unplayed_only);
                }
                self.smart_mix();
            }
        }
        // Waiting at the end for a playlist's next page, with songs after this one now.
        if !self.queue.at_end() && self.queue.fill.as_mut().is_some_and(|f| std::mem::take(&mut f.ran_out)) {
            return self.next();
        }
        // Off can leave the song playing last, so autoplay's songs are wanted now.
        self.top_up();
        self.prefetch_next();
    }
}

fn next_shuffle_state(mode: super::ShuffleState, smart_ok: bool) -> super::ShuffleState {
    match (mode, smart_ok) {
        (super::ShuffleState::Off, _) => super::ShuffleState::On,
        (super::ShuffleState::On, true) => super::ShuffleState::Smart,
        (super::ShuffleState::On, false) | (super::ShuffleState::Smart, _) => super::ShuffleState::Off,
    }
}

/// Drops music videos from the loaded Home feed when "Show music videos on Home" is
/// turned off, keeping Listen again's videos only when nothing else is left (matching
/// `ytm::shelf_with`).
fn strip_home_videos(shelves: &mut Vec<crate::model::Shelf>) {
    for s in shelves.iter_mut() {
        let keep_if_empty = s.speed_dial || s.own;
        match &mut s.kind {
            crate::model::ShelfKind::Cards(cards) => {
                if !keep_if_empty || cards.iter().any(|c| !matches!(&c.target, crate::model::Target::Song(t) if t.has_video())) {
                    cards.retain(|c| !matches!(&c.target, crate::model::Target::Song(t) if t.has_video()));
                }
            }
            crate::model::ShelfKind::Songs { tracks, .. } => {
                if !keep_if_empty || tracks.iter().any(|t| !t.has_video()) {
                    tracks.retain(|t| !t.has_video());
                }
            }
        }
    }
    shelves.retain(|s| match &s.kind {
        crate::model::ShelfKind::Cards(cards) => !cards.is_empty(),
        crate::model::ShelfKind::Songs { tracks, .. } => !tracks.is_empty(),
    });
}

/// Takes the items marked Not interested (`ytm::target_key`s) out of every Home shelf, and
/// drops the shelves that leaves empty.
pub(super) fn strip_not_interested(shelves: &mut Vec<crate::model::Shelf>, gone: &std::collections::HashSet<String>) {
    use crate::model::{ShelfKind, Target};
    if gone.is_empty() {
        return;
    }
    shelves.retain_mut(|s| match &mut s.kind {
        ShelfKind::Cards(cards) => {
            cards.retain(|c| !gone.contains(&crate::ytm::target_key(&c.target)));
            !cards.is_empty()
        }
        ShelfKind::Songs { tracks, .. } => {
            tracks.retain(|t| !gone.contains(&crate::ytm::target_key(&Target::Song(t.clone()))));
            !tracks.is_empty()
        }
    });
}

/// `at` moved by `ms`, not before the start.
pub(super) fn shifted(at: Duration, ms: i64) -> Duration {
    Duration::from_millis((at.as_millis() as i64).saturating_add(ms).max(0) as u64)
}

/// A few hundred bytes an entry: a long run's worth is let go at once, all but `playing`'s,
/// which is on screen.
fn make_room<T>(map: &mut HashMap<String, T>, playing: Option<&str>) {
    if map.len() >= 500 {
        map.retain(|id, _| Some(id.as_str()) == playing);
    }
}

#[cfg(test)]
mod tests {
    use super::{HashMap, as_song_version, asked_of_sources, auto_song_video, from_source, has_song_version, has_stand_in, make_room, may_retag, own_video, reopens_for_jam, restored_prefetch, segments_for, shown_stream_info, shows_video_switch, strip_home_videos, strip_not_interested, video_default, video_follows_gapless, video_on};
    use crate::model::{Card, Shelf, ShelfKind, Target, Track};

    /// The play's song is only retagged once what was picked is playing: a switch held paused,
    /// or a stream not started yet, leaves the history as it was recorded.
    #[test]
    fn a_switch_is_retagged_only_once_it_plays() {
        assert!(may_retag(false, true));
        assert!(!may_retag(true, false));
        assert!(!may_retag(true, true), "paused: the previous upload was the last to play");
        assert!(!may_retag(false, false), "not started yet");
    }

    #[test]
    fn a_full_map_is_let_go_but_for_what_plays() {
        let mut map: HashMap<String, u32> = (0..499).map(|i| (i.to_string(), i)).collect();
        make_room(&mut map, Some("7"));
        assert_eq!(map.len(), 499);
        map.insert("499".into(), 499);
        make_room(&mut map, Some("7"));
        assert_eq!(map.into_iter().collect::<Vec<_>>(), [("7".to_owned(), 7)]);
    }

    /// Last session's song, paused: fetched ahead as Play will ask for it. As the song version
    /// that was playing, when it goes on partway in; from the top, looked up as ever.
    #[test]
    fn a_restored_song_is_fetched_ahead_as_play_asks_for_it() {
        use crate::backend::Req;
        use std::time::Duration;
        let video = Track { id: "mv".into(), title: "Blue Monday".into(), artists: vec![crate::model::Link { name: "New Order".into(), id: None }], music_video: true, ..Default::default() };
        let song = Track { id: "song".into(), ..video.clone() };
        let song = Track { music_video: false, ..song };
        let at = Duration::from_secs(105);
        let Some(Req::Prefetch { video_id, song_of, ask, restored }) = restored_prefetch(&video, at, Some(&song), Some(video.clone()), false, false) else { panic!("not fetched ahead") };
        assert_eq!((video_id.as_str(), song_of, ask, restored), ("song", None, crate::sources::song(&song), Some(at)));
        // From 0:00 it's a new play: the song version is looked up again.
        let Some(Req::Prefetch { video_id, song_of, restored, .. }) = restored_prefetch(&video, Duration::ZERO, Some(&song), Some(video.clone()), false, false) else { panic!("not fetched ahead") };
        assert_eq!((video_id.as_str(), song_of.map(|t| t.id), restored), ("mv", Some("mv".to_owned()), Some(Duration::ZERO)));
        // Not in a jam, which plays where the room is, nor for a download, there already.
        assert!(restored_prefetch(&video, at, None, None, true, false).is_none());
        assert!(restored_prefetch(&video, at, None, None, false, true).is_none());
    }

    #[test]
    fn sources_arent_asked_in_a_jam() {
        let song = Track { id: "v".into(), title: "Blue Monday".into(), artists: vec![crate::model::Link { name: "New Order".into(), id: None }], duration: Some(447), ..Default::default() };
        assert_eq!(asked_of_sources(&song, false), crate::sources::song(&song));
        assert!(asked_of_sources(&song, false).is_some());
        // Host or guest: everyone hears the same recording.
        assert_eq!(asked_of_sources(&song, true), None);
        // What they're never asked for stays so.
        assert_eq!(asked_of_sources(&Track { video: true, ..song }, false), None);
    }

    /// Joining or starting a jam opens the playing song again from YouTube only when
    /// it's a source's file (`off_sources_for_jam`).
    #[test]
    fn a_jam_reopens_only_a_sources_file() {
        use crate::quality::{Codec, Origin, StreamInfo};
        let info = |origin| StreamInfo { codec: Codec::Flac, itag: None, kbps: None, bit_depth: Some(16), sample_rate: Some(44_100), origin };
        assert!(from_source(Some(&info(Origin::Source { name: "My server".into() }))));
        assert!(!from_source(Some(&info(Origin::Stream))));
        assert!(!from_source(Some(&info(Origin::Downloaded { ext: "flac".into() }))));
        assert!(!from_source(None), "nothing playing, or a play not started yet");
        // A play still opening may be a source's, and isn't let through to the room.
        assert!(reopens_for_jam(true, None) && reopens_for_jam(false, Some(&info(Origin::Source { name: "My server".into() }))));
        assert!(!reopens_for_jam(false, Some(&info(Origin::Stream))) && !reopens_for_jam(false, None));
    }

    #[test]
    fn stream_details_hide_on_cast_airplay_and_for_a_jam_guest() {
        use crate::destination::{Destination, Kind};
        use crate::quality::{Codec, Origin, StreamInfo};
        let info = || Some(StreamInfo::new(Codec::Opus, Some(251), Some(130), Origin::Stream));
        let here = Destination::Local(None);
        assert_eq!(shown_stream_info(info(), &here, false), info());
        assert_eq!(shown_stream_info(info(), &Destination::Local(Some("usb".into())), false), info());
        for kind in Kind::ALL {
            assert_eq!(shown_stream_info(info(), &Destination::Remote { kind, members: vec!["tv".into()] }, false), None);
        }
        assert_eq!(shown_stream_info(info(), &here, true), None);
        assert_eq!(shown_stream_info(None, &here, false), None);
    }

    fn track(id: &str, music_video: bool, video: bool) -> Track {
        Track { id: id.to_owned(), music_video, video, ..Track::default() }
    }

    #[test]
    fn sponsorblock_skips_only_in_a_video() {
        // An album song: its audio, nothing to skip (#1016's "RPG", a song from "Tree").
        let album_song = track("album-song", false, false);
        assert_eq!(segments_for(true, false, Some(&album_song)), None);
        // A song listed for a liked video plays the song's audio too.
        let liked = Track { stands_for: Some("liked-video".into()), ..album_song.clone() };
        assert_eq!(segments_for(true, false, Some(&liked)), None);
        // A music video with "Play songs, not music videos": its song version plays, which
        // is album audio.
        let video = track("music-video", true, true);
        let song_version = track("song-version", false, false);
        assert_eq!(segments_for(true, false, Some(&song_version)), None);
        // The music video itself, as a video.
        assert_eq!(segments_for(true, false, Some(&video)), Some("music-video"));
        // Saved before `video` was, a music video only says `music_video`.
        assert_eq!(segments_for(true, false, Some(&track("old-music-video", true, false))), Some("old-music-video"));
        // A song switched to Video: its music video plays in its place.
        let switched = track("song-music-video", true, true);
        assert_eq!(segments_for(true, false, Some(&switched)), Some("song-music-video"));
        // Any other video (a live performance, a channel's own upload).
        assert_eq!(segments_for(true, false, Some(&track("live", false, true))), Some("live"));
        // Switched off, or nothing playing: none.
        assert_eq!(segments_for(false, false, Some(&video)), None);
        assert_eq!(segments_for(true, false, None), None);
    }

    #[test]
    fn sponsorblock_waits_for_the_song_lookup() {
        // "Play songs, not music videos": while the music video's song version is looked
        // up, it isn't known what plays, so SponsorBlock isn't asked yet (#1016).
        let video = track("music-video", true, true);
        assert_eq!(segments_for(true, true, Some(&video)), None);
        // No song version found: the video plays, and is asked about.
        assert_eq!(segments_for(true, false, Some(&video)), Some("music-video"));
        // Found: album audio plays, with nothing to ask about.
        assert_eq!(segments_for(true, false, Some(&track("song-version", false, false))), None);
    }

    /// Frame by frame, which checks ask for extras: `None` is no check at all, `Some(sent)`
    /// a check that sent a request or found nothing missing.
    #[test]
    fn extras_are_asked_for_once_per_choice_that_needs_them() {
        use super::{ExtrasAsked, needs_extras, plan_extras};
        use crate::lyrics::{Line, Lyrics, Provider, Sync};
        // Japanese, so romanizable, with no translation shipped.
        let lyrics = Lyrics {
            lines: vec![Line { text: "朝".into(), ..Default::default() }],
            sync: Sync::Line, provider: Provider::BLyricsSynced, language: Some("ja".into()), songwriters: vec![], unison: None,
        };
        let key = |id: &str| (id.to_owned(), "blyrics".to_owned(), "en".to_owned(), None);
        let frame = |asked: &mut Option<ExtrasAsked>, id: &str, roman: bool, translate: bool| {
            let (settled, sent) = plan_extras(asked.as_ref(), key(id), roman, translate, || needs_extras(&lyrics, "en", roman, translate))?;
            *asked = Some(settled);
            Some(sent)
        };

        // Translation skipped for this language, romanization off: nothing to ask for.
        let mut asked = None;
        assert_eq!(frame(&mut asked, "a", false, false), Some(false));
        assert_eq!(frame(&mut asked, "a", false, false), None);
        // Romanization switched on later still gets asked for, once.
        assert_eq!(frame(&mut asked, "a", true, false), Some(true));
        assert_eq!(frame(&mut asked, "a", true, false), None);
        // Off and on again: it's in hand, nothing more is asked.
        assert_eq!(frame(&mut asked, "a", false, false), None);
        assert_eq!(frame(&mut asked, "a", true, false), None);
        // Translation on: that's new, so asked for, and the answer has both.
        assert_eq!(frame(&mut asked, "a", true, true), Some(true));
        assert_eq!(frame(&mut asked, "a", false, true), None);
        assert_eq!(frame(&mut asked, "a", true, true), None);
        // Translation off keeps what's in hand rather than asking again.
        assert_eq!(frame(&mut asked, "a", true, false), None);

        // After a translation, romanization switched on is asked for: the Japanese
        // dictionary is fetched only while it's showing.
        let mut asked = None;
        assert_eq!(frame(&mut asked, "a", false, true), Some(true));
        assert_eq!(frame(&mut asked, "a", true, true), Some(true));
        assert_eq!(frame(&mut asked, "a", true, true), None);

        // Romanization, then only translation: that answer replaces the first, so
        // romanization is asked for again when it's back.
        let mut asked = None;
        assert_eq!(frame(&mut asked, "a", true, false), Some(true));
        assert_eq!(frame(&mut asked, "a", false, true), Some(true));
        assert_eq!(frame(&mut asked, "a", true, true), Some(true));

        // Other lyrics are checked afresh.
        assert_eq!(frame(&mut asked, "b", true, true), Some(true));

        // Changing the fallback language asks again even for the same lyrics and target.
        let with_fb = ("b".to_owned(), "blyrics".to_owned(), "en".to_owned(), Some("de".to_owned()));
        let (settled, sent) = plan_extras(asked.as_ref(), with_fb.clone(), true, true, || true).unwrap();
        assert!(sent);
        assert!(plan_extras(Some(&settled), with_fb, true, true, || true).is_none());

        // With nothing missing (romanization shipped), romanization on asks nothing either.
        let mut shipped = lyrics.clone();
        shipped.lines[0].romanization = Some("asa".into());
        let mut asked = None;
        let check = |asked: &mut Option<ExtrasAsked>, roman: bool| {
            let (settled, sent) = plan_extras(asked.as_ref(), key("a"), roman, false, || needs_extras(&shipped, "en", roman, false))?;
            *asked = Some(settled);
            Some(sent)
        };
        assert_eq!(check(&mut asked, true), Some(false));
        assert_eq!(check(&mut asked, false), None);
        assert_eq!(check(&mut asked, true), None);
    }

    #[test]
    fn skipping_translation_only_requests_missing_romanization() {
        use crate::lyrics::{Line, Lyrics, Provider, Sync};
        let mut lyrics = Lyrics {
            lines: vec![Line { text: "Bună dimineața".into(), ..Default::default() }],
            sync: Sync::Line, provider: Provider::BLyricsSynced, language: Some("ro".into()), songwriters: vec![], unison: None,
        };
        assert!(super::needs_extras(&lyrics, "en", true, true));
        assert!(!super::needs_extras(&lyrics, "en", true, false));
        lyrics.language = Some("ja".into());
        lyrics.lines[0].text = "朝".into();
        assert!(super::needs_extras(&lyrics, "en", true, false));
        lyrics.lines[0].romanization = Some("asa".into());
        assert!(!super::needs_extras(&lyrics, "en", true, false));
    }

    #[test]
    fn effective_roman_language_uses_metadata_then_detected_then_script() {
        use crate::lyrics::{Line, Lyrics, Provider, Sync};
        let mut lyrics = Lyrics {
            lines: vec![
                Line { text: "আমি বাংলায় গান গাই".into(), ..Default::default() },
                Line { text: "नमस्ते".into(), instrumental: true, ..Default::default() },
            ],
            sync: Sync::Line,
            provider: Provider::LrclibSynced,
            language: None,
            songwriters: vec![],
            unison: None,
        };
        // No source metadata and no translation detected: falls back to script (ignoring instrumental lines).
        assert_eq!(super::effective_roman_language(&lyrics, None), Some("bn"));
        // Detected language overrides script (e.g. shared-script languages like Ukrainian vs Russian or Assamese vs Bengali).
        assert_eq!(super::effective_roman_language(&lyrics, Some("as")), Some("as"));
        // Blank source metadata falls through to detected language, then script.
        lyrics.language = Some("  ".into());
        assert_eq!(super::effective_roman_language(&lyrics, Some("uk")), Some("uk"));
        assert_eq!(super::effective_roman_language(&lyrics, None), Some("bn"));
        // Source metadata takes priority when present.
        lyrics.language = Some("bn-BD".into());
        assert_eq!(super::effective_roman_language(&lyrics, Some("en")), Some("bn-BD"));
    }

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

    /// An episode's video is its own upload, a liked video's the one it's listed for, and any
    /// other song's has to be looked up.
    #[test]
    fn an_episodes_video_is_the_episode_itself() {
        let by = |id: &str| vec![crate::model::Link { name: "Radiolab".into(), id: Some(id.into()) }];
        let episode = Track { artists: by("MPSPPL1"), duration: Some(3780), ..track("episode", false, false) };
        let video = own_video(&episode).unwrap();
        assert!(video.has_video() && !episode.has_video());
        assert_eq!(video, Track { video: true, ..episode });

        let liked = Track { stands_for: Some("liked-video".into()), ..track("song", false, false) };
        let video = own_video(&liked).unwrap();
        assert_eq!((video.id.as_str(), video.has_video(), video.stands_for), ("liked-video", true, None));

        assert_eq!(own_video(&Track { artists: by("UC1"), ..track("song", false, false) }), None);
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

    /// A side picked by hand for the queue outlives the track's own switch choice. With
    /// Video remembered, a song starts as its music video; a music video with Song
    /// remembered starts as its song; no manual pick falls back to the setting.
    #[test]
    fn a_remembered_side_carries_the_queue() {
        assert!(video_default(Some(true), false));
        assert!(!video_default(Some(false), true));
        assert!(video_default(None, true));
        assert!(!video_default(None, false));

        assert!(auto_song_video(Some(true), false, false, false));
        assert!(!auto_song_video(Some(true), true, false, false), "a jam plays the host's upload");
        assert!(!auto_song_video(Some(true), false, true, false), "a video upload is already a video");
        assert!(!auto_song_video(Some(true), false, false, true), "a stand-in is already playing");
        assert!(!auto_song_video(Some(false), false, false, false));
        assert!(!auto_song_video(None, false, false, false));

        // A music video follows a remembered Song side into its song version.
        assert!(as_song_version(true, video_default(Some(false), true), None, true, false));
        // And a remembered Video side keeps it as the video.
        assert!(!as_song_version(true, video_default(Some(true), false), None, true, false));
    }

    /// Gapless starts the next song's music video at 0:00: only right for one its song
    /// starts with, or before.
    #[test]
    fn a_video_follows_gapless_only_from_its_start() {
        assert!(video_follows_gapless(0));
        assert!(video_follows_gapless(-1200));
        assert!(!video_follows_gapless(927));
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
    fn turning_off_home_videos_keeps_listen_again_videos() {
        let card = |id: &str, video: bool| Card {
            title: id.to_owned(),
            subtitle: "Artist".into(),
            thumbs: vec![],
            target: Target::Song(track(id, false, video)),
            round: false,
            links: vec![],
            album: None,
            album_explicit: false,
        };
        let shelf = |title: &str, own: bool, speed_dial: bool, cards: Vec<Card>| Shelf {
            title: title.into(),
            strapline: None,
            strap_thumb: None,
            own,
            speed_dial,
            more: None,
            not_interested: Default::default(),
            kind: ShelfKind::Cards(cards),
        };
        let mut shelves = vec![
            shelf("Listen again", true, true, vec![card("v1", true), card("v2", true)]),
            shelf("Listen again (mixed)", true, true, vec![card("s0", false), card("v0", true)]),
            shelf("Music videos for you", false, false, vec![card("v3", true)]),
            shelf("Mixed", false, false, vec![card("s1", false), card("v4", true)]),
        ];
        strip_home_videos(&mut shelves);
        assert_eq!(shelves.len(), 3);
        assert_eq!(shelves[0].title, "Listen again");
        assert!(matches!(&shelves[0].kind, ShelfKind::Cards(c) if c.len() == 2));
        assert_eq!(shelves[1].title, "Listen again (mixed)");
        assert!(matches!(&shelves[1].kind, ShelfKind::Cards(c) if c.len() == 1 && c[0].title == "s0"));
        assert_eq!(shelves[2].title, "Mixed");
        assert!(matches!(&shelves[2].kind, ShelfKind::Cards(c) if c.len() == 1 && c[0].title == "s1"));
    }

    #[test]
    fn not_interested_goes_from_every_home_shelf() {
        let card = |target: Target| Card { title: String::new(), subtitle: String::new(), thumbs: vec![], target, round: false, links: vec![], album: None, album_explicit: false };
        let song = |id: &str| Target::Song(track(id, false, false));
        let shelf = |title: &str, kind: ShelfKind| Shelf { title: title.into(), strapline: None, strap_thumb: None, own: false, speed_dial: false, more: None, not_interested: Default::default(), kind };
        let playlist = |id: &str| Target::Playlist(id.into());
        let songs = |ids: &[&str]| ShelfKind::Songs { tracks: ids.iter().map(|id| track(id, false, false)).collect(), rows: 4, episodes: false };
        let mut shelves = vec![
            shelf("Mixed for you", ShelfKind::Cards(vec![card(playlist("x")), card(Target::Album("x".into())), card(playlist("y"))])),
            shelf("Only it", ShelfKind::Cards(vec![card(playlist("x"))])),
            shelf("Quick picks", songs(&["a", "b"])),
            shelf("Covers", songs(&["a"])),
            shelf("Listen again", ShelfKind::Cards(vec![card(song("a")), card(song("b")), card(song("a"))])),
        ];
        let before = shelves.clone();
        strip_not_interested(&mut shelves, &Default::default());
        assert_eq!(shelves, before);

        strip_not_interested(&mut shelves, &["p:x".to_owned(), "v:a".to_owned()].into());
        let titles: Vec<&str> = shelves.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Mixed for you", "Quick picks", "Listen again"]);
        // The album by the same id is another item.
        assert_eq!(shelves[0].kind, ShelfKind::Cards(vec![card(Target::Album("x".into())), card(playlist("y"))]));
        assert_eq!(shelves[1].kind, songs(&["b"]));
        assert_eq!(shelves[2].kind, ShelfKind::Cards(vec![card(song("b"))]));
    }
}

/// Whether the link's answer can start a song, so that a song played meanwhile drops it.
/// An album from another service only opens its page, which a new page drops (`App::go`).
fn plays(link: &Link) -> bool {
    match link {
        Link::Song { .. } => true,
        Link::Elsewhere(item) => !item.album(),
        _ => false,
    }
}

#[cfg(test)]
mod pending_link_tests {
    use super::*;
    use crate::elsewhere::Item;

    /// A Spotify song still being found doesn't replace a song played by hand meanwhile.
    #[test]
    fn a_late_music_link_answer_does_not_replace_a_song_played_meanwhile() {
        let song = Link::Elsewhere(Item::SpotifyTrack("4PTG3Z6ehGkBFwjybzWkR8".into()));
        let mut pending = Some(song.clone());
        // Played by hand (`drop_pending_play`).
        pending.take_if(|l| plays(l));
        // The answer comes: only taken while it's still the pending link (`Resp::Link`).
        assert!(pending.take_if(|l| *l == song).is_none());

        for link in [Link::Elsewhere(Item::Short("https://spotify.link/ZcVGq9dB2Mb".into())), Link::Elsewhere(Item::Shazam("5933917".into()))] {
            assert!(plays(&link), "{link:?}");
        }
        // An album only opens its page.
        assert!(!plays(&Link::Elsewhere(Item::SpotifyAlbum("6eUW0wxWtzkFdaEFsTJto6".into()))));
        assert!(!plays(&Link::SpotifyPlaylist("37i9dQZF1DXcBWIGoYBM5M".into())));
    }

    #[test]
    fn shuffle_cycle_follows_three_or_two_state_order() {
        use super::super::ShuffleState::{Off, On, Smart};

        // 3-state cycle when Smart shuffle is available.
        let mut s = Off;
        let mut seen = Vec::new();
        for _ in 0..4 {
            s = next_shuffle_state(s, true);
            seen.push(s);
        }
        assert_eq!(seen, [On, Smart, Off, On]);

        // 2-state cycle when Smart shuffle is disabled or playing on a phone.
        let mut s = Off;
        let mut seen = Vec::new();
        for _ in 0..3 {
            s = next_shuffle_state(s, false);
            seen.push(s);
        }
        assert_eq!(seen, [On, Off, On]);
        assert_eq!(next_shuffle_state(Smart, false), Off);
    }

    #[test]
    fn toggling_video_on_a_live_stream_keeps_audio_running() {
        assert!(!restarts_for_listed_upload(true, false, false));
        assert!(restarts_for_listed_upload(true, true, false));
        assert!(restarts_for_listed_upload(true, false, true));
        assert!(restarts_for_listed_upload(false, false, false));
    }

    #[test]
    fn live_tracks_without_video_flag_still_allow_video_switch() {
        let recap_track = Track { id: "rFZHOHl-L8A".into(), ..Track::default() };
        assert!(!track_has_video(&recap_track, false));
        assert!(track_has_video(&recap_track, true));
        assert!(shows_video_switch(true, None, track_has_video(&recap_track, true), false, false, false));
        assert!(!shows_video_switch(true, None, track_has_video(&recap_track, false), false, false, false));
    }

    #[test]
    fn live_resume_restarts_only_when_paused() {
        assert!(restarts_live_on_resume(true, false, false));
        assert!(!restarts_live_on_resume(true, true, false));
        assert!(!restarts_live_on_resume(true, false, true));
        assert!(!restarts_live_on_resume(false, false, false));
    }
}
