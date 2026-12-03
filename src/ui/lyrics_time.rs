//! The lyric clock every view shares: the device's latency, the smoothed song clock,
//! the listener's offsets, and the music video's intro shift.

use super::App;
use crate::lyrics::{Lyrics, Provider, Sync};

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

/// The shift for a song-timed source; 0 when its first line already starts at the music.
///
/// This is a heuristic. A song-timed source with a long instrumental lead-in puts its
/// first sung line after the intro too, exactly like a video-timed source, and a lyrics
/// file carries no metadata that separates them. Not shifting is the safer error: those
/// lyrics run a constant intro's length early, and the listener's manual offset fixes
/// it, while shifting video-timed lyrics would make them late by the same amount.
pub(super) fn song_timed_shift(timing: LyricTiming, music_start: f64) -> f64 {
    let Some(first) = timing.first_start else { return 0.0; };
    if first + 1.0 < music_start { music_start } else { 0.0 }
}

/// How far the video's intro puts the song ahead of the video's clock, in seconds.
pub(super) fn video_shift(app: &App, id: &str, timing: LyricTiming) -> f64 {
    let playing_is_video = app.playing_track().is_some_and(|t| t.has_video());
    if !shift_applies(app.show_video, app.show_video_lyrics, playing_is_video) {
        return 0.0;
    }
    if app.playing_id() != Some(id) {
        return 0.0;
    }
    let Some(duration) = app.audio.status.duration().map(|d| d.as_secs_f64()) else { return 0.0; };
    let Some((video_id, segments)) = &app.segments else { return 0.0; };
    if video_id != id {
        return 0.0;
    }
    let Some(music_start) = crate::sponsorblock::music_start(segments, duration) else { return 0.0; };
    song_timed_shift(timing, music_start)
}

/// The lyric time for `id`: what's audible, smoothed, less the listener's offsets and
/// the video's intro.
pub(super) fn lyric_time(app: &mut App, id: &str, timing: LyricTiming, now: f64) -> f64 {
    let playing = app.playing();
    let pos = app.audio.status.position_smooth().as_secs_f64() - app.audio.status.lyric_latency().as_secs_f64();
    let pos = app.lyric_clock.tick(pos, playing, now, app.audio.status.speed() as f64);
    let offset = app.lyric_prefs.offset(id, timing.provider, timing.sync == Sync::Word);
    lyric_position(pos, offset, video_shift(app, id, timing))
}

/// A ticked video position as song time: the listener's offset and the intro shift
/// both move the lyrics later, never the audio.
fn lyric_position(ticked: f64, offset: f64, shift: f64) -> f64 {
    ticked - offset - shift
}

/// The player time to seek to for the lyric time `t`: the lyric clock the other way round.
pub(super) fn seek_time(app: &App, id: &str, timing: LyricTiming, t: f64) -> f64 {
    let offset = app.lyric_prefs.offset(id, timing.provider, timing.sync == Sync::Word);
    seek_position(t, offset, video_shift(app, id, timing), app.audio.status.lyric_latency().as_secs_f64())
}

fn seek_position(t: f64, offset: f64, shift: f64, latency: f64) -> f64 {
    t + offset + shift + latency
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Line, Lyrics, Provider, Sync};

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

    #[test]
    fn a_song_timed_source_moves_by_the_intro() {
        assert_eq!(song_timed_shift(LyricTiming::of(&lyrics(0)), 21.6), 21.6);
    }

    #[test]
    fn a_video_timed_source_stays_put() {
        assert_eq!(song_timed_shift(LyricTiming::of(&lyrics(21_600)), 21.6), 0.0);
        assert_eq!(song_timed_shift(LyricTiming::of(&lyrics(30_000)), 21.6), 0.0);
    }

    #[test]
    fn an_instrumental_lead_in_is_not_shifted_twice() {
        // A song-timed source whose first sung line is after a 21.6 s intro is
        // indistinguishable from a video-timed one; leaving it alone is the safe rule.
        // A wrong shift here is a constant lead, which the manual offset can remove.
        assert_eq!(song_timed_shift(LyricTiming::of(&lyrics(30_000)), 21.6), 0.0);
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
        // Ticked position 100.0, a 1.5 s listener offset and a 21.6 s intro.
        let song = lyric_position(100.0, 1.5, 21.6);
        assert!((song - 76.9).abs() < 1e-9);
        // Clicking a line at that song time seeks back to the video's clock, plus latency.
        assert!((seek_position(song, 1.5, 21.6, 0.12) - 100.12).abs() < 1e-9);
    }

    #[test]
    fn a_lyric_time_round_trips_through_a_seek() {
        for (ticked, offset, shift, latency) in [(0.0, 0.0, 21.6, 0.0), (42.25, -0.4, 13.2, 0.08), (300.0, 0.75, 0.0, 0.2)] {
            let song = lyric_position(ticked, offset, shift);
            assert!((seek_position(song, offset, shift, latency) - (ticked + latency)).abs() < 1e-9);
        }
    }
}
