//! SponsorBlock (sponsor.ajay.app): parts of music videos the community marked as not
//! music (talking, skits, a scene before the song starts) or as sponsor and
//! self-promotion breaks, to skip during playback. Album songs have none; music videos
//! often do.

use sha2::{Digest, Sha256};

const API: &str = "https://sponsor.ajay.app/api/skipSegments";
const CATEGORIES: &str = r#"["music_offtopic","sponsor","selfpromo","interaction","intro","outro","preview","hook","filler"]"#;

/// What SponsorBlock says a stretch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// Not music: talking, a skit, or a scene before the song.
    MusicOfftopic,
    Sponsor,
    SelfPromo,
    Interaction,
    Intro,
    Outro,
    Preview,
    Hook,
    Filler,
    Other,
}

impl Category {
    fn of(s: &str) -> Self {
        match s {
            "music_offtopic" => Self::MusicOfftopic,
            "sponsor" => Self::Sponsor,
            "selfpromo" => Self::SelfPromo,
            "interaction" => Self::Interaction,
            "intro" => Self::Intro,
            "outro" => Self::Outro,
            "preview" => Self::Preview,
            "hook" => Self::Hook,
            "filler" => Self::Filler,
            _ => Self::Other,
        }
    }

    /// Whether the skip engine may jump over it. The timing-only categories are fetched
    /// to align lyrics, not to move playback.
    pub fn skippable(self) -> bool {
        matches!(self, Self::MusicOfftopic | Self::Sponsor | Self::SelfPromo | Self::Interaction)
    }

    /// Whether it marks a stretch that is not the released song: every known music
    /// category but `Other`, which is kept for labels the app doesn't understand.
    pub fn separates_video_from_song(self) -> bool {
        self != Self::Other
    }
}

/// What the client does with a stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Skip,
    Mute,
    Full,
    Other,
}

impl Action {
    fn of(s: &str) -> Self {
        match s {
            "skip" => Self::Skip,
            "mute" => Self::Mute,
            "full" => Self::Full,
            _ => Self::Other,
        }
    }

    /// Whether it marks a stretch that is not the released song. `Skip` and `Mute` are
    /// stretches to leave out; `Full` describes the whole video and must not zero the
    /// timeline.
    pub fn separates_video_from_song(self) -> bool {
        matches!(self, Self::Skip | Self::Mute)
    }
}

/// Seconds into the video.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    /// Length of the cut it was marked on, in seconds; 0 when unknown.
    pub video_duration: f64,
    pub category: Category,
    pub action: Action,
}

impl Segment {
    /// Whether it was marked on a cut of this length (in seconds). One marked on a
    /// longer or shorter upload of the same video would skip the wrong part.
    pub fn fits(&self, duration: f64) -> bool {
        self.video_duration <= 0.0 || (self.video_duration - duration).abs() < 3.0
    }
}

/// A stretch of the video that is not the released song, in video time: the merged
/// view of every timing category the app fetches. The lyric clock and the lyric lookup
/// use these; the skip engine keeps working from the raw [`Segment`]s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub start: f64,
    pub end: f64,
}

#[derive(serde::Deserialize)]
struct Video {
    #[serde(rename = "videoID")]
    video_id: String,
    segments: Vec<Raw>,
}

#[derive(serde::Deserialize)]
struct Raw {
    segment: [f64; 2],
    #[serde(rename = "actionType")]
    action: String,
    #[serde(default)]
    category: String,
    /// Length of the video the segment was marked on; 0 when unknown.
    #[serde(rename = "videoDuration", default)]
    duration: f64,
}

/// The parts of a video to skip, in order. Asked for by the first four hex digits of
/// the ID's SHA-256, as the extension does, so the server never sees which song plays.
/// Each keeps the length of the cut it was marked on: check it with [`Segment::fits`]
/// against the stream's own length, not the song row's, which can be another cut's.
pub async fn segments(http: &reqwest::Client, video_id: &str) -> anyhow::Result<Vec<Segment>> {
    let hash = Sha256::digest(video_id.as_bytes());
    let url = url::Url::parse_with_params(&format!("{API}/{:02x}{:02x}", hash[0], hash[1]), [("categories", CATEGORIES), ("actionTypes", r#"["skip","mute","full"]"#)])?;
    let resp = http.get(url).send().await?;
    // No video with that prefix has any.
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let videos: Vec<Video> = resp.error_for_status()?.json().await?;
    let mut out: Vec<Segment> = videos
        .into_iter()
        .filter(|v| v.video_id == video_id)
        .flat_map(|v| v.segments)
        .filter(|s| s.segment[1] > s.segment[0] + 0.5)
        .map(|s| Segment {
            start: s.segment[0],
            end: s.segment[1],
            video_duration: s.duration,
            category: Category::of(&s.category),
            action: Action::of(&s.action),
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(out)
}

/// The parts of the video that are not the released song, merged and in order: every
/// `skip` or `mute` segment in a known music category that was marked on this cut.
/// Clamped to the upload, sorted, and with overlaps and near-contiguous markers counted
/// once. `segments` must be sorted by start, as [`segments`] returns them.
pub fn timeline(segments: &[Segment], duration: f64) -> Vec<Block> {
    let mut blocks: Vec<Block> = segments
        .iter()
        .filter(|s| s.category.separates_video_from_song() && s.action.separates_video_from_song())
        .filter(|s| duration <= 0.0 || s.fits(duration))
        .filter_map(|s| {
            let start = s.start.max(0.0);
            let end = if duration > 0.0 { s.end.min(duration) } else { s.end };
            (end > start).then_some(Block { start, end })
        })
        .collect();
    blocks.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut merged: Vec<Block> = Vec::with_capacity(blocks.len());
    for b in blocks {
        match merged.last_mut() {
            Some(cur) if b.start <= cur.end + 0.5 => cur.end = cur.end.max(b.end),
            _ => merged.push(b),
        }
    }
    merged
}

/// The end of an opening block, when the timeline starts within a second of zero; 0
/// otherwise. Any non-song category can open the video, not only `music_offtopic`.
pub fn intro_end(blocks: &[Block]) -> f64 {
    blocks.first().filter(|b| b.start <= 1.0).map_or(0.0, |b| b.end)
}

/// The released song's length the video contains: the upload minus the merged non-song
/// blocks, floored at the upload when the blocks claim more than all of it.
pub fn effective_duration(duration: f64, blocks: &[Block]) -> f64 {
    let removed: f64 = blocks.iter().map(|b| b.end - b.start).sum();
    if duration - removed > 0.0 { duration - removed } else { duration }
}

/// The length most of the segments say their upload is, in seconds; `None` when none
/// reports one. Bucketed to tenths so segments from the same upload agree, with the
/// shorter length winning a tie.
pub fn reported_duration(segments: &[Segment]) -> Option<f64> {
    let mut counts: Vec<(i64, usize)> = Vec::new();
    for s in segments {
        if s.video_duration > 0.0 {
            let bucket = (s.video_duration * 10.0).round() as i64;
            match counts.iter_mut().find(|(b, _)| *b == bucket) {
                Some((_, n)) => *n += 1,
                None => counts.push((bucket, 1)),
            }
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(bucket, _)| bucket as f64 / 10.0)
}

/// The upload's own length in seconds, in the order that keeps a song row out of it:
/// the stream's, then what the segments report, then the listed video's row only when
/// that row is the playing video. A video standing in for a song carries the song's
/// length, which would reject every segment marked on the video.
pub fn upload_duration(stream: Option<f64>, segments: &[Segment], listed: Option<f64>, listed_is_playing: bool) -> Option<f64> {
    stream
        .filter(|d| *d > 0.0)
        .or_else(|| reported_duration(segments))
        .or_else(|| listed.filter(|d| *d > 0.0).filter(|_| listed_is_playing))
}

/// Where the music starts in a video with a non-music intro, in seconds: the end of
/// the first contiguous `music_offtopic` block that begins at the start. Overlapping
/// and duplicate submissions extend it to the farthest end; a whole-video label and
/// another cut's markers are ignored. `segments` must be sorted by start, as
/// [`segments`] returns them.
pub fn music_start(segments: &[Segment], video_duration: f64) -> Option<f64> {
    let mut offtopic = segments.iter().filter(|s| {
        s.fits(video_duration) && s.category == Category::MusicOfftopic && s.action != Action::Full
    });
    let first = offtopic.find(|s| s.start <= 1.0)?;
    let mut end = first.end;
    for s in offtopic {
        if s.start > end + 0.5 {
            break;
        }
        end = end.max(s.end);
    }
    (end > 1.0).then_some(end)
}

/// Where to seek for `seg`: the merged intro's end when it is part of the intro, else
/// its own end.
pub fn seek_target(seg: &Segment, music_start: Option<f64>) -> f64 {
    if seg.category == Category::MusicOfftopic {
        music_start.filter(|end| seg.start < *end).unwrap_or(seg.end)
    } else {
        seg.end
    }
}

/// Whether the skip engine should jump over `seg`: only the four categories it has
/// always skipped, only a `skip` action, only a marker from this cut, and not one an
/// A-B loop starts in. The timing-only categories never move playback.
pub fn should_skip(seg: &Segment, duration: f64, ab_start: Option<f64>) -> bool {
    seg.action == Action::Skip
        && seg.category.skippable()
        && seg.fits(duration)
        && !ab_start.is_some_and(|a| a >= seg.start && a < seg.end)
}

/// How much of the video the app would skip, in seconds: `skip` segments merged so an
/// overlap counts once. `segments` must be sorted by start, as `segments` returns them.
/// Kept for the video pill's estimate, which is not wired on this branch yet.
#[allow(dead_code)]
pub fn skipped_duration(segments: &[Segment], video_duration: f64) -> f64 {
    let mut total = 0.0;
    let mut end = f64::NEG_INFINITY;
    for s in segments {
        if s.action != Action::Skip || !s.fits(video_duration) {
            continue;
        }
        let start = s.start.max(end);
        let stop = s.end.min(video_duration);
        if stop > start {
            total += stop - start;
            end = stop;
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: f64, end: f64, category: Category, action: Action) -> Segment {
        Segment { start, end, video_duration: 200.0, category, action }
    }

    #[test]
    fn music_start_is_the_end_of_the_intro_block() {
        let s = [seg(0.0, 21.6, Category::MusicOfftopic, Action::Skip)];
        assert_eq!(music_start(&s, 200.0), Some(21.6));
    }

    #[test]
    fn music_start_unions_contiguous_and_overlapping_segments() {
        let s = [
            seg(0.0, 10.0, Category::MusicOfftopic, Action::Skip),
            seg(9.5, 15.0, Category::MusicOfftopic, Action::Mute),
            seg(15.4, 20.0, Category::MusicOfftopic, Action::Skip),
        ];
        assert_eq!(music_start(&s, 200.0), Some(20.0));
    }

    #[test]
    fn music_start_takes_the_latest_end_of_a_duplicate() {
        let s = [
            seg(0.0, 10.0, Category::MusicOfftopic, Action::Skip),
            seg(0.0, 12.0, Category::MusicOfftopic, Action::Mute),
        ];
        assert_eq!(music_start(&s, 200.0), Some(12.0));
    }

    #[test]
    fn music_start_ignores_other_categories_and_full_labels() {
        let s = [
            seg(0.0, 10.0, Category::Sponsor, Action::Skip),
            seg(0.0, 0.0, Category::MusicOfftopic, Action::Full),
        ];
        assert_eq!(music_start(&s, 200.0), None);
    }

    #[test]
    fn music_start_needs_a_block_at_the_start() {
        let s = [seg(100.0, 110.0, Category::MusicOfftopic, Action::Skip)];
        assert_eq!(music_start(&s, 200.0), None);
    }

    #[test]
    fn music_start_ignores_an_outro_only() {
        let s = [seg(180.0, 200.0, Category::MusicOfftopic, Action::Skip)];
        assert_eq!(music_start(&s, 200.0), None);
    }

    #[test]
    fn music_start_ignores_another_cut() {
        let mut s = [seg(0.0, 21.6, Category::MusicOfftopic, Action::Skip)];
        s[0].video_duration = 100.0;
        assert_eq!(music_start(&s, 200.0), None);
    }

    fn at(start: f64, end: f64, category: Category) -> Segment {
        Segment { start, end, video_duration: 200.0, category, action: Action::Skip }
    }

    fn block(start: f64, end: f64) -> Block {
        Block { start, end }
    }

    #[test]
    fn effective_duration_removes_the_merged_timeline_once() {
        let blocks = vec![block(0.0, 20.0), block(80.0, 95.0)];
        assert!((effective_duration(200.0, &blocks) - 165.0).abs() < 1e-9);
        assert!((effective_duration(30.0, &[block(0.0, 40.0)]) - 30.0).abs() < 1e-9);
    }

    #[test]
    fn an_intro_segment_seeks_to_the_merged_end() {
        let s = at(0.0, 10.0, Category::MusicOfftopic);
        assert_eq!(seek_target(&s, Some(20.0)), 20.0);
        let mid = at(10.0, 15.0, Category::MusicOfftopic);
        assert_eq!(seek_target(&mid, Some(20.0)), 20.0);
        assert_eq!(seek_target(&s, None), 10.0);
        let sponsor = at(100.0, 110.0, Category::Sponsor);
        assert_eq!(seek_target(&sponsor, Some(20.0)), 110.0);
    }

    #[test]
    fn every_music_category_parses() {
        assert_eq!(Category::of("intro"), Category::Intro);
        assert_eq!(Category::of("outro"), Category::Outro);
        assert_eq!(Category::of("preview"), Category::Preview);
        assert_eq!(Category::of("hook"), Category::Hook);
        assert_eq!(Category::of("filler"), Category::Filler);
        assert_eq!(Category::of("music_offtopic"), Category::MusicOfftopic);
        assert_eq!(Category::of("sponsor"), Category::Sponsor);
        assert_eq!(Category::of("selfpromo"), Category::SelfPromo);
        assert_eq!(Category::of("interaction"), Category::Interaction);
    }

    #[test]
    fn only_the_existing_four_categories_are_skippable() {
        for c in [Category::MusicOfftopic, Category::Sponsor, Category::SelfPromo, Category::Interaction] {
            assert!(c.skippable(), "{c:?}");
        }
        for c in [Category::Intro, Category::Outro, Category::Preview, Category::Hook, Category::Filler, Category::Other] {
            assert!(!c.skippable(), "{c:?}");
        }
    }

    #[test]
    fn a_timing_only_category_is_never_skipped() {
        let s = seg(10.0, 20.0, Category::Hook, Action::Skip);
        assert!(!should_skip(&s, 200.0, None));
        let intro = seg(5.0, 9.0, Category::Intro, Action::Skip);
        assert!(!should_skip(&intro, 200.0, None));
        assert!(!should_skip(&seg(10.0, 20.0, Category::Sponsor, Action::Mute), 200.0, None));
        assert!(!should_skip(&seg(10.0, 20.0, Category::Sponsor, Action::Skip), 100.0, None));
        assert!(should_skip(&seg(10.0, 20.0, Category::Sponsor, Action::Skip), 200.0, None));
        assert!(!should_skip(&seg(10.0, 20.0, Category::Sponsor, Action::Skip), 200.0, Some(15.0)));
    }

    #[test]
    fn the_request_names_all_nine_categories() {
        for c in ["music_offtopic", "sponsor", "selfpromo", "interaction", "intro", "outro", "preview", "hook", "filler"] {
            assert!(CATEGORIES.contains(&format!("\"{c}\"")), "{c}");
        }
    }

    #[test]
    fn the_timeline_merges_every_timing_category_once() {
        let s = [
            seg(0.0, 10.0, Category::MusicOfftopic, Action::Skip),
            seg(5.0, 15.0, Category::Sponsor, Action::Skip),
            seg(30.0, 40.0, Category::Hook, Action::Mute),
            seg(50.0, 60.0, Category::MusicOfftopic, Action::Full),
            seg(70.0, 80.0, Category::Other, Action::Skip),
        ];
        let got = timeline(&s, 200.0);
        assert_eq!(got.len(), 2);
        assert!((got[0].start - 0.0).abs() < 1e-9 && (got[0].end - 15.0).abs() < 1e-9);
        assert!((got[1].start - 30.0).abs() < 1e-9 && (got[1].end - 40.0).abs() < 1e-9);
    }

    #[test]
    fn a_segment_from_another_cut_is_not_in_the_timeline() {
        let mut s = seg(10.0, 20.0, Category::Sponsor, Action::Skip);
        s.video_duration = 100.0;
        assert!(timeline(&[s], 200.0).is_empty());
    }

    #[test]
    fn upload_duration_prefers_the_stream_then_the_segments_then_the_listed_video() {
        let s = [seg(10.0, 20.0, Category::Sponsor, Action::Skip)];
        assert_eq!(upload_duration(Some(201.0), &s, Some(180.0), false), Some(201.0));
        assert_eq!(upload_duration(None, &s, Some(180.0), false), Some(200.0));
        let none = [Segment { video_duration: 0.0, ..s[0] }];
        assert_eq!(upload_duration(None, &none, Some(180.0), true), Some(180.0));
        assert_eq!(upload_duration(None, &none, Some(180.0), false), None);
    }

    #[test]
    fn upload_duration_ignores_a_song_row_for_a_video_switch() {
        let s = [Segment { video_duration: 0.0, ..seg(10.0, 20.0, Category::Sponsor, Action::Skip) }];
        assert_eq!(upload_duration(None, &s, Some(180.0), false), None);
    }

    #[test]
    fn intro_end_is_the_first_block_only_when_it_starts_the_video() {
        let blocks = vec![Block { start: 0.0, end: 20.0 }, Block { start: 80.0, end: 95.0 }];
        assert_eq!(intro_end(&blocks), 20.0);
        assert_eq!(intro_end(&[Block { start: 5.0, end: 20.0 }]), 0.0);
        assert_eq!(intro_end(&[]), 0.0);
    }

    #[test]
    fn skipped_time_merges_overlaps_and_counts_only_skips() {
        let mut s = vec![
            at(0.0, 10.0, Category::MusicOfftopic),
            at(5.0, 15.0, Category::Sponsor),
            at(30.0, 40.0, Category::SelfPromo),
            Segment { action: Action::Mute, ..at(20.0, 25.0, Category::MusicOfftopic) },
            Segment { action: Action::Full, ..at(50.0, 60.0, Category::MusicOfftopic) },
            at(80.0, 90.0, Category::Interaction),
        ];
        // 0–15 once, 30–40, and 80–90; the mute and full labels are not skipped.
        assert!((skipped_duration(&s, 200.0) - 35.0).abs() < 1e-9);
        // Another cut's markers are ignored: 0–10 drops out, 5–15 still counts.
        s[0].video_duration = 100.0;
        assert!((skipped_duration(&s, 200.0) - 30.0).abs() < 1e-9);
        // The end of the video clamps a marker running past it.
        assert!((skipped_duration(&[at(190.0, 210.0, Category::Sponsor)], 200.0) - 10.0).abs() < 1e-9);
    }
}
