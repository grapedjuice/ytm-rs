//! The lyric clock every view shares: the device's latency, the smoothed song clock,
//! the listener's offsets, and the music video's intro and non-music pauses.

use super::App;
use crate::lyrics::{Lyrics, Provider, Sync};
use crate::sponsorblock::{self, Action, Category, Segment};

/// What the lyric time needs from the chosen source, without borrowing its lines.
#[derive(Clone, Copy)]
pub(super) struct LyricTiming {
    pub provider: Provider,
    pub sync: Sync,
    pub first_start: Option<f64>,
}

impl LyricTiming {
    pub(super) fn of(lyrics: &Lyrics) -> Self {
        let first_start = lyrics
            .lines
            .iter()
            .find(|l| !l.instrumental && !l.text.trim().is_empty())
            .map(|l| l.start as f64 / 1000.0);
        Self { provider: lyrics.provider, sync: lyrics.sync, first_start }
    }
}

/// The intro shift applies only with both settings on and a video's own audio playing.
pub(super) fn shift_applies(show_video: bool, show_video_lyrics: bool, playing_is_video: bool) -> bool {
    show_video && show_video_lyrics && playing_is_video
}

/// Calls `each` for each merged non-music pause after the intro, in video time. A
/// `music_offtopic` skip or mute marker pauses the song's clock; a `full` label and the
/// other categories don't. Overlapping and contiguous markers are one pause, as the
/// intro's are, so their time is subtracted once. `segments` must be sorted by start,
/// as `sponsorblock::segments` returns them.
fn pauses(segments: &[Segment], duration: f64, intro_end: f64, mut each: impl FnMut(f64, f64)) {
    let mut open: Option<(f64, f64)> = None;
    for s in segments {
        if s.category != Category::MusicOfftopic || !matches!(s.action, Action::Skip | Action::Mute) || !s.fits(duration) {
            continue;
        }
        let start = s.start.max(intro_end);
        let end = s.end.min(duration);
        if end <= start {
            continue;
        }
        match open {
            Some((a, b)) if start <= b + 0.5 => open = Some((a, b.max(end))),
            Some((a, b)) => {
                each(a, b);
                open = Some((start, end));
            }
            None => open = Some((start, end)),
        }
    }
    if let Some((a, b)) = open {
        each(a, b);
    }
}

/// The point a song-timed source's first line must start before: the intro's end, or
/// the first pause's start when the video opens straight into the song. This is only
/// the first-line guard; the mapping itself starts where the intro ends (0 with none).
fn guard_start(segments: &[Segment], duration: f64) -> Option<f64> {
    if let Some(intro) = sponsorblock::music_start(segments, duration) {
        return Some(intro);
    }
    let mut first = None;
    pauses(segments, duration, 0.0, |start, _| first = first.or(Some(start)));
    first
}

/// Whether the lyrics are timed to the song, and so need the video clock mapped. This
/// is the v1 first-line heuristic: a source whose first sung line starts before the
/// music (or before a break-only video's first break) is song-timed. A song-timed
/// source with an instrumental lead-in longer than that looks like a video-timed one;
/// not mapping it is the safer error, and the manual offset can remove the constant lead.
fn song_timed(timing: LyricTiming, segments: &[Segment], duration: f64) -> bool {
    let Some(first) = timing.first_start else { return false; };
    let Some(start) = guard_start(segments, duration) else { return false; };
    first + 1.0 < start
}

/// The video position where song time 0 is: the intro's end, or the video's start when
/// it opens with music. A break-only video maps from 0; its first pause only guards
/// whether the lyrics are song-timed.
fn mapping_intro(segments: &[Segment], duration: f64) -> f64 {
    sponsorblock::music_start(segments, duration).unwrap_or(0.0)
}

/// A video position as song time: the intro and the elapsed part of every mid-song
/// pause come off. A watched pause holds the song still; a skipped one jumps the video
/// by exactly the time the mapping removes, so the lyric time is continuous.
fn song_time(video: f64, intro_end: f64, segments: &[Segment], duration: f64) -> f64 {
    let mut song = video - intro_end;
    pauses(segments, duration, intro_end, |start, end| {
        if video > start {
            song -= (video.min(end) - start).max(0.0);
        }
    });
    song
}

/// A song time as the video position to seek to. A target inside a pause lands where
/// the music comes back, so clicking a line doesn't drop the listener into the break.
fn video_time(song: f64, intro_end: f64, segments: &[Segment], duration: f64) -> f64 {
    let mut video = song + intro_end;
    pauses(segments, duration, intro_end, |start, end| {
        if video >= end {
            video += end - start;
        } else if video >= start {
            // The song time sits inside the pause on the un-paused timeline; the same
            // offset past the pause's end is where that lyric is actually sung.
            video = end + (video - start);
        }
    });
    video.clamp(0.0, duration)
}

/// What the lyric clock needs from SponsorBlock for the video `id`: the mapped time is
/// used only while the parent and child settings are on, the actual audio is that
/// video, and the source looks song-timed.
struct VideoTiming<'a> {
    segments: &'a [Segment],
    duration: f64,
    intro_end: f64,
}

fn video_timing<'a>(app: &'a App, id: &str, timing: LyricTiming) -> Option<VideoTiming<'a>> {
    let playing_is_video = app.playing_track().is_some_and(|t| t.has_video());
    if !shift_applies(app.show_video, app.show_video_lyrics, playing_is_video) {
        return None;
    }
    if app.playing_id() != Some(id) {
        return None;
    }
    let duration = app.audio.status.duration().map(|d| d.as_secs_f64())?;
    let Some((video_id, segments)) = &app.segments else { return None; };
    if video_id != id {
        return None;
    }
    if !song_timed(timing, segments, duration) {
        return None;
    }
    let intro_end = mapping_intro(segments, duration);
    Some(VideoTiming { segments, duration, intro_end })
}

/// The lyric time for `id`: what's audible, smoothed and mapped from the video's clock
/// to the song's, less the listener's offset.
pub(super) fn lyric_time(app: &mut App, id: &str, timing: LyricTiming, now: f64) -> f64 {
    let playing = app.playing();
    let pos = app.audio.status.position_smooth().as_secs_f64() - app.audio.status.lyric_latency().as_secs_f64();
    let pos = app.lyric_clock.tick(pos, playing, now, app.audio.status.speed() as f64);
    lyric_at(app, id, timing, pos)
}

/// The lyric time at a video position, with the same mapping and offset as `lyric_time`.
pub(super) fn lyric_at(app: &App, id: &str, timing: LyricTiming, video: f64) -> f64 {
    let song = match video_timing(app, id, timing) {
        Some(v) => song_time(video, v.intro_end, v.segments, v.duration),
        None => video,
    };
    lyric_position(song, app.lyric_prefs.offset(id, timing.provider, timing.sync == Sync::Word))
}

/// A ticked position as lyric time: the listener's offset moves the lyrics later,
/// never the audio.
fn lyric_position(ticked: f64, offset: f64) -> f64 {
    ticked - offset
}

/// The player time to seek to for the lyric time `t`: the lyric clock the other way round.
pub(super) fn seek_time(app: &App, id: &str, timing: LyricTiming, t: f64) -> f64 {
    let offset = app.lyric_prefs.offset(id, timing.provider, timing.sync == Sync::Word);
    let song = t + offset;
    let video = match video_timing(app, id, timing) {
        Some(v) => video_time(song, v.intro_end, v.segments, v.duration),
        None => song,
    };
    video + app.audio.status.lyric_latency().as_secs_f64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Line, Lyrics, Provider, Sync};
    use crate::sponsorblock::{Action, Category, Segment};

    fn lyrics(first_ms: i32) -> Lyrics {
        Lyrics {
            lines: vec![Line { start: first_ms, dur: 3_000, text: "line".into(), ..Default::default() }],
            sync: Sync::Word,
            provider: Provider::LrclibSynced,
            language: None,
            songwriters: vec![],
            unison: None,
        }
    }

    fn seg(start: f64, end: f64, category: Category, action: Action) -> Segment {
        Segment { start, end, video_duration: 200.0, category, action }
    }

    fn offtopic(start: f64, end: f64) -> Segment {
        seg(start, end, Category::MusicOfftopic, Action::Skip)
    }

    fn with_intro() -> Vec<Segment> {
        vec![offtopic(0.0, 20.0)]
    }

    fn with_break() -> Vec<Segment> {
        vec![offtopic(0.0, 20.0), offtopic(80.0, 95.0)]
    }

    #[test]
    fn a_song_timed_source_moves_by_the_intro() {
        assert!(song_timed(LyricTiming::of(&lyrics(0)), &with_intro(), 200.0));
    }

    #[test]
    fn a_video_timed_source_stays_put() {
        assert!(!song_timed(LyricTiming::of(&lyrics(21_600)), &with_break(), 200.0));
        assert!(!song_timed(LyricTiming::of(&lyrics(30_000)), &with_break(), 200.0));
    }

    #[test]
    fn an_instrumental_lead_in_is_not_shifted_twice() {
        // A song-timed source whose first sung line is after a 20 s intro is
        // indistinguishable from a video-timed one; leaving it alone is the safe rule.
        // A wrong shift here is a constant lead, which the manual offset can remove.
        assert!(!song_timed(LyricTiming::of(&lyrics(30_000)), &with_intro(), 200.0));
    }

    #[test]
    fn a_break_only_video_maps_from_the_video_start() {
        let segs = vec![offtopic(80.0, 95.0)];
        assert_eq!(mapping_intro(&segs, 200.0), 0.0);
        assert!((song_time(0.0, mapping_intro(&segs, 200.0), &segs, 200.0) - 0.0).abs() < 1e-9);
        assert_eq!(mapping_intro(&with_intro(), 200.0), 20.0);
        // There is no intro here, so there is nothing to shift the clock by.
        assert_eq!(mapping_intro(&[], 200.0), 0.0);
    }

    #[test]
    fn a_watched_break_freezes_the_song_clock() {
        let segs = with_break();
        // Intro 0–20, a skit at 80–95: the song is at 60 s for the whole skit.
        for (video, song) in [(79.0, 59.0), (80.0, 60.0), (85.0, 60.0), (95.0, 60.0), (96.0, 61.0)] {
            assert!((song_time(video, 20.0, &segs, 200.0) - song).abs() < 1e-9, "video {video}");
        }
    }

    #[test]
    fn a_skipped_break_does_not_jump_the_lyrics() {
        let segs = with_break();
        // A skip moves the video from 80 to 95; the song stays at 60 s across it.
        assert!((song_time(80.0, 20.0, &segs, 200.0) - 60.0).abs() < 1e-9);
        assert!((song_time(95.0, 20.0, &segs, 200.0) - 60.0).abs() < 1e-9);
        // Seeking that lyric goes to the music's return, not the skit's start.
        assert!((video_time(60.0, 20.0, &segs, 200.0) - 95.0).abs() < 1e-9);
    }

    #[test]
    fn multiple_breaks_subtract_in_order() {
        let segs = vec![offtopic(0.0, 20.0), offtopic(80.0, 95.0), offtopic(120.0, 130.0)];
        for (video, song) in [(100.0, 65.0), (120.0, 85.0), (125.0, 85.0), (130.0, 85.0), (140.0, 95.0)] {
            assert!((song_time(video, 20.0, &segs, 200.0) - song).abs() < 1e-9, "video {video}");
        }
    }

    #[test]
    fn overlapping_breaks_are_one_pause() {
        let segs = vec![offtopic(0.0, 20.0), offtopic(80.0, 90.0), offtopic(85.0, 95.0)];
        // Overlap is subtracted once: at 92 s the song is at 60 s, not 57 s.
        assert!((song_time(92.0, 20.0, &segs, 200.0) - 60.0).abs() < 1e-9);
    }

    #[test]
    fn seeking_round_trips_outside_a_break_and_lands_after_one() {
        let segs = with_break();
        for song in [0.0, 59.9, 60.0, 60.1, 75.0, 84.0, 100.0] {
            let video = video_time(song, 20.0, &segs, 200.0);
            assert!((song_time(video, 20.0, &segs, 200.0) - song).abs() < 1e-9, "song {song}");
        }
        assert!((video_time(59.9, 20.0, &segs, 200.0) - 79.9).abs() < 1e-9);
        assert!((video_time(60.1, 20.0, &segs, 200.0) - 95.1).abs() < 1e-9);
        // A target past the stream never seeks beyond its end.
        assert!((video_time(1_000.0, 20.0, &segs, 200.0) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn seeking_round_trips_through_multiple_breaks() {
        let segs = vec![offtopic(0.0, 20.0), offtopic(80.0, 95.0), offtopic(120.0, 130.0)];
        for song in [0.0, 59.9, 60.0, 60.1, 65.0, 84.9, 85.0, 85.1, 95.0, 120.0] {
            let video = video_time(song, 20.0, &segs, 200.0);
            assert!((song_time(video, 20.0, &segs, 200.0) - song).abs() < 1e-9, "song {song}");
        }
    }

    #[test]
    fn a_break_only_video_needs_lyrics_before_the_break() {
        let segs = vec![offtopic(80.0, 95.0)];
        assert!(song_timed(LyricTiming::of(&lyrics(0)), &segs, 200.0));
        assert!(!song_timed(LyricTiming::of(&lyrics(85_000)), &segs, 200.0));
    }

    #[test]
    fn only_non_music_skip_or_mute_breaks_pause_the_clock() {
        let sponsor = vec![seg(80.0, 95.0, Category::Sponsor, Action::Skip)];
        assert!((song_time(90.0, 0.0, &sponsor, 200.0) - 90.0).abs() < 1e-9);
        let full = vec![seg(80.0, 95.0, Category::MusicOfftopic, Action::Full)];
        assert!((song_time(90.0, 0.0, &full, 200.0) - 90.0).abs() < 1e-9);
        let mute = vec![seg(80.0, 95.0, Category::MusicOfftopic, Action::Mute)];
        assert!((song_time(90.0, 0.0, &mute, 200.0) - 80.0).abs() < 1e-9);
    }

    #[test]
    fn an_album_or_song_version_never_shifts() {
        assert!(shift_applies(true, true, true));
        assert!(!shift_applies(true, true, false));
        assert!(!shift_applies(false, true, true));
        assert!(!shift_applies(true, false, true));
    }

    #[test]
    fn the_shift_is_after_the_clock_and_the_seek_is_its_inverse() {
        let segs = vec![offtopic(0.0, 21.6)];
        // Ticked position 100.0, a 1.5 s listener offset and a 21.6 s intro.
        let song = lyric_position(song_time(100.0, 21.6, &segs, 200.0), 1.5);
        assert!((song - 76.9).abs() < 1e-9);
        // Clicking a line at that song time seeks back to the video's clock, plus latency.
        let seek = video_time(song + 1.5, 21.6, &segs, 200.0) + 0.12;
        assert!((seek - 100.12).abs() < 1e-9);
    }

    #[test]
    fn a_lyric_time_round_trips_through_a_seek() {
        for (ticked, offset, shift, latency) in [(0.0, 0.0, 21.6, 0.0), (42.25, -0.4, 13.2, 0.08), (300.0, 0.75, 0.0, 0.2)] {
            let segs = if shift > 0.0 { vec![offtopic(0.0, shift)] } else { Vec::new() };
            let song = lyric_position(song_time(ticked, shift, &segs, 400.0), offset);
            let seek = video_time(song + offset, shift, &segs, 400.0);
            assert!((seek + latency - (ticked + latency)).abs() < 1e-9);
        }
    }
}
