//! The lyric clock every view shares: the device's latency, the smoothed song clock,
//! the listener's offsets, and the music video's intro and non-music pauses.

use super::{App, VideoTimeline};
use crate::lyrics::{Lyrics, Provider, Sync};
use crate::sponsorblock::{self, Block};

/// What the lyric time needs from the chosen source, without borrowing its lines.
#[derive(Clone, Copy)]
pub(super) struct LyricTiming {
    pub provider: Provider,
    pub sync: Sync,
    /// Its timestamps already belong to the video, so the mapping must not run.
    pub video_timed: bool,
}

impl LyricTiming {
    pub(super) fn of(lyrics: &Lyrics) -> Self {
        Self { provider: lyrics.provider, sync: lyrics.sync, video_timed: lyrics.provider.is_video_timed() }
    }
}

/// A video position as song time: the intro and the elapsed part of every later block
/// come off. Inside a watched break the song holds at its start; after a skipped one the
/// video jumped by exactly the time the mapping removes, so the lyric time is continuous.
fn song_time(video: f64, intro_end: f64, blocks: &[Block]) -> f64 {
    let mut song = video - intro_end;
    for b in blocks {
        if b.end > intro_end && video > b.start {
            song -= (video.min(b.end) - b.start).max(0.0);
        }
    }
    song
}

/// A song time as the video position to seek to. A target inside a mid-song block lands
/// where the music comes back; one inside the final block lands at its start, so a
/// trailing outro cannot skip the rest of the song to the video's end.
fn video_time(song: f64, intro_end: f64, blocks: &[Block], duration: f64) -> f64 {
    let mut video = song + intro_end;
    for b in blocks {
        if b.end <= intro_end {
            continue;
        }
        if video >= b.end {
            video += b.end - b.start;
        } else if video >= b.start {
            // A target inside a trailing block lands at its start; a mid-song break
            // lands where the music comes back.
            video = if duration > 0.0 && b.end >= duration { b.start } else { b.end + (video - b.start) };
        }
    }
    let video = video.max(0.0);
    if duration > 0.0 { video.min(duration) } else { video }
}

/// Where a Song/Video switch starts the other version: where the video's song begins.
/// The opening block's end when there is one, else the Premium pair's offset. Using
/// both would count an intro twice.
fn switch_start(blocks: &[Block], pair_offset_ms: i64) -> f64 {
    let intro = sponsorblock::intro_end(blocks);
    if intro > 0.0 { intro } else { pair_offset_ms as f64 / 1000.0 }
}

/// A video position as the song position to continue from: through the same timeline
/// as the lyric clock, never below the song's start.
pub(super) fn switch_video_to_song(video: f64, blocks: &[Block], pair_offset_ms: i64) -> f64 {
    song_time(video, switch_start(blocks, pair_offset_ms), blocks).max(0.0)
}

/// A song position as the video position to continue from. With no target timeline yet,
/// the pair offset stands in for the intro and the video's length is unknown.
pub(super) fn switch_song_to_video(song: f64, blocks: &[Block], duration: f64, pair_offset_ms: i64) -> f64 {
    video_time(song, switch_start(blocks, pair_offset_ms), blocks, duration)
}

/// Whether the chosen source cannot belong to this video: the video's song content
/// differs from the song's known length by more than 5 s. Video-timed and unsynced
/// sources are never gated, and an unknown length fails open.
pub(super) fn blocked(expected: f64, actual: Option<u32>, video_timed: bool, synced: bool) -> bool {
    if video_timed || !synced {
        return false;
    }
    actual.is_some_and(|a| (expected - f64::from(a)).abs() > 5.0)
}

/// What the lyric clock needs from the video `id`: its merged non-song timeline, while
/// the actual audio is that video and the source is song-timed.
struct VideoTiming<'a> {
    blocks: &'a [Block],
    duration: f64,
    intro_end: f64,
}

fn video_timing<'a>(app: &'a App, id: &str, timing: LyricTiming) -> Option<VideoTiming<'a>> {
    if !app.playing_track().is_some_and(|t| t.has_video()) {
        return None;
    }
    if app.playing_id() != Some(id) {
        return None;
    }
    timing_timeline(timing, app.video_timeline_for(id), app.video_offset())
}

/// The timeline the clock maps through, when the source is song-timed. A known timeline
/// with no blocks still maps: its pair offset says where the song starts.
fn timing_timeline<'a>(timing: LyricTiming, timeline: Option<&'a VideoTimeline>, pair_offset_ms: i64) -> Option<VideoTiming<'a>> {
    if timing.video_timed || timing.sync == Sync::None {
        return None;
    }
    let vt = timeline?;
    Some(VideoTiming { blocks: &vt.blocks, duration: vt.duration, intro_end: switch_start(&vt.blocks, pair_offset_ms) })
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
        Some(v) => song_time(video, v.intro_end, v.blocks),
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
        Some(v) => video_time(song, v.intro_end, v.blocks, v.duration),
        None => song,
    };
    video + app.audio.status.lyric_latency().as_secs_f64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Line, Lyrics, Provider, Sync};
    use crate::sponsorblock::Block;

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

    fn block(start: f64, end: f64) -> Block {
        Block { start, end }
    }

    fn intro_end_for(blocks: &[Block]) -> f64 {
        crate::sponsorblock::intro_end(blocks)
    }

    #[test]
    fn an_intro_of_any_category_opens_the_video() {
        let blocks = vec![block(0.0, 20.0), block(80.0, 95.0)];
        assert_eq!(intro_end_for(&blocks), 20.0);
        // Before the intro the song is negative; at its end it is zero.
        assert!((song_time(10.0, 20.0, &blocks) - -10.0).abs() < 1e-9);
        assert!((song_time(20.0, 20.0, &blocks) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn a_watched_break_holds_the_song_clock() {
        let blocks = vec![block(0.0, 20.0), block(80.0, 95.0)];
        for (video, song) in [(79.0, 59.0), (80.0, 60.0), (85.0, 60.0), (95.0, 60.0), (96.0, 61.0)] {
            assert!((song_time(video, 20.0, &blocks) - song).abs() < 1e-9, "video {video}");
        }
    }

    #[test]
    fn a_skipped_break_does_not_jump_the_lyrics() {
        let blocks = vec![block(0.0, 20.0), block(80.0, 95.0)];
        assert!((song_time(80.0, 20.0, &blocks) - 60.0).abs() < 1e-9);
        assert!((song_time(95.0, 20.0, &blocks) - 60.0).abs() < 1e-9);
        assert!((video_time(60.0, 20.0, &blocks, 200.0) - 95.0).abs() < 1e-9);
    }

    #[test]
    fn multiple_breaks_subtract_in_order() {
        let blocks = vec![block(0.0, 20.0), block(80.0, 95.0), block(120.0, 130.0)];
        for (video, song) in [(100.0, 65.0), (120.0, 85.0), (125.0, 85.0), (130.0, 85.0), (140.0, 95.0)] {
            assert!((song_time(video, 20.0, &blocks) - song).abs() < 1e-9, "video {video}");
        }
    }

    #[test]
    fn a_target_inside_the_last_block_seeks_to_its_start() {
        let blocks = vec![block(0.0, 20.0), block(180.0, 200.0)];
        // Song 160 maps to video 180, the start of the final block.
        assert!((video_time(160.0, 20.0, &blocks, 200.0) - 180.0).abs() < 1e-9);
        // Song 170 would fall inside the block; it must not seek to the video's end.
        assert!((video_time(170.0, 20.0, &blocks, 200.0) - 180.0).abs() < 1e-9);
    }

    #[test]
    fn the_switch_maps_a_video_position_to_the_equivalent_song_position() {
        // 15 s intro: 2:30 in the video is 2:15 in the song.
        let intro = vec![block(0.0, 15.0)];
        assert!((switch_video_to_song(150.0, &intro, 0) - 135.0).abs() < 1e-9);
        assert!((switch_song_to_video(135.0, &intro, 200.0, 0) - 150.0).abs() < 1e-9);
        // A mid-song break adds its length after 80 s. Five seconds into it, the song
        // holds at its break start: 65 s, not 70.
        let both = vec![block(0.0, 15.0), block(80.0, 95.0)];
        assert!((switch_video_to_song(100.0, &both, 0) - 70.0).abs() < 1e-9);
        assert!((switch_video_to_song(85.0, &both, 0) - 65.0).abs() < 1e-9);
        assert!((switch_song_to_video(70.0, &both, 200.0, 0) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_switch_start_prefers_an_opening_block_over_the_pair_offset() {
        assert!((switch_start(&[block(0.0, 20.0)], 927) - 20.0).abs() < 1e-9);
        assert!((switch_start(&[], 927) - 0.927).abs() < 1e-9);
        assert!((switch_start(&[block(5.0, 20.0)], 927) - 0.927).abs() < 1e-9);
    }

    #[test]
    fn a_switch_round_trips_and_clamps() {
        let blocks = vec![block(0.0, 15.0), block(80.0, 95.0)];
        for song in [0.0, 60.0, 70.0, 100.0, 150.0] {
            let video = switch_song_to_video(song, &blocks, 200.0, 0);
            assert!((switch_video_to_song(video, &blocks, 0) - song).abs() < 1e-9, "song {song}");
        }
        assert!((switch_video_to_song(5.0, &blocks, 0) - 0.0).abs() < 1e-9);
        assert!((switch_song_to_video(1_000.0, &blocks, 200.0, 0) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn a_missing_target_timeline_uses_the_pair_offset() {
        assert!((switch_song_to_video(100.0, &[], 0.0, 927) - 100.927).abs() < 1e-9);
    }

    #[test]
    fn exactly_five_seconds_passes() {
        assert!(!blocked(200.0, Some(205), false, true));
        assert!(!blocked(200.0, Some(195), false, true));
    }

    #[test]
    fn a_hair_over_five_seconds_blocks() {
        assert!(blocked(200.0, Some(206), false, true));
        assert!(blocked(200.0, Some(194), false, true));
    }

    #[test]
    fn an_unknown_length_never_blocks() {
        assert!(!blocked(200.0, None, false, true));
    }

    #[test]
    fn video_timed_and_unsynced_sources_never_gate() {
        assert!(!blocked(200.0, Some(240), true, true));
        assert!(!blocked(200.0, Some(240), false, false));
    }

    #[test]
    fn a_known_timeline_without_blocks_still_uses_the_pair_offset() {
        let timeline = crate::ui::VideoTimeline { id: "v".into(), duration: 200.0, blocks: Vec::new(), effective: 200.0 };
        let timing = LyricTiming { provider: Provider::LrclibSynced, sync: Sync::Word, video_timed: false };
        let mapped = timing_timeline(timing, Some(&timeline), 927).expect("a known timeline maps even with no blocks");
        assert!((mapped.intro_end - 0.927).abs() < 1e-9);
    }

    #[test]
    fn the_pair_offset_starts_the_clock_when_the_video_has_no_opening_block() {
        // No SponsorBlock intro, but the Premium pair says the song starts at 0.927 s.
        let blocks = vec![block(80.0, 95.0)];
        let start = switch_start(&blocks, 927);
        assert!((start - 0.927).abs() < 1e-9);
        assert!((song_time(70.0, start, &blocks) - 69.073).abs() < 1e-9);
        assert!((video_time(69.073, start, &blocks, 200.0) - 70.0).abs() < 1e-9);
    }

    #[test]
    fn a_unison_source_is_not_mapped_again() {
        let with_provider = |p| Lyrics { provider: p, ..lyrics(0) };
        assert!(LyricTiming::of(&with_provider(Provider::UnisonSynced)).video_timed);
        assert!(!LyricTiming::of(&with_provider(Provider::LrclibSynced)).video_timed);
    }

    #[test]
    fn seeking_round_trips_outside_a_break_and_lands_after_one() {
        let blocks = vec![block(0.0, 20.0), block(80.0, 95.0)];
        for song in [0.0, 59.9, 60.0, 60.1, 75.0, 84.0, 100.0] {
            let video = video_time(song, 20.0, &blocks, 200.0);
            assert!((song_time(video, 20.0, &blocks) - song).abs() < 1e-9, "song {song}");
        }
        assert!((video_time(60.1, 20.0, &blocks, 200.0) - 95.1).abs() < 1e-9);
    }

    #[test]
    fn seeking_round_trips_through_multiple_breaks() {
        let blocks = vec![block(0.0, 20.0), block(80.0, 95.0), block(120.0, 130.0)];
        for song in [0.0, 59.9, 60.0, 60.1, 65.0, 84.9, 85.0, 85.1, 95.0, 120.0] {
            let video = video_time(song, 20.0, &blocks, 200.0);
            assert!((song_time(video, 20.0, &blocks) - song).abs() < 1e-9, "song {song}");
        }
    }

    #[test]
    fn a_break_only_video_maps_from_the_video_start() {
        let blocks = vec![block(80.0, 95.0)];
        assert_eq!(intro_end_for(&blocks), 0.0);
        assert!((song_time(0.0, 0.0, &blocks) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn the_shift_is_after_the_clock_and_the_seek_is_its_inverse() {
        let blocks = vec![block(0.0, 21.6)];
        // Ticked position 100.0, a 1.5 s listener offset and a 21.6 s intro.
        let song = lyric_position(song_time(100.0, 21.6, &blocks), 1.5);
        assert!((song - 76.9).abs() < 1e-9);
        // Clicking a line at that song time seeks back to the video's clock, plus latency.
        let seek = video_time(song + 1.5, 21.6, &blocks, 200.0) + 0.12;
        assert!((seek - 100.12).abs() < 1e-9);
    }

    #[test]
    fn a_lyric_time_round_trips_through_a_seek() {
        for (ticked, offset, shift, latency) in [(0.0, 0.0, 21.6, 0.0), (42.25, -0.4, 13.2, 0.08), (300.0, 0.75, 0.0, 0.2)] {
            let blocks = if shift > 0.0 { vec![block(0.0, shift)] } else { Vec::new() };
            let song = lyric_position(song_time(ticked, shift, &blocks), offset);
            let seek = video_time(song + offset, shift, &blocks, 400.0);
            assert!((seek + latency - (ticked + latency)).abs() < 1e-9);
        }
    }
}
