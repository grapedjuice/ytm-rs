//! SponsorBlock (sponsor.ajay.app): parts of music videos the community marked as not
//! music (talking, skits, a scene before the song starts) or as sponsor and
//! self-promotion breaks, to skip during playback. Album songs have none; music videos
//! often do.

use sha2::{Digest, Sha256};

const API: &str = "https://sponsor.ajay.app/api/skipSegments";
const CATEGORIES: &str = r#"["music_offtopic","sponsor","selfpromo","interaction"]"#;

/// What SponsorBlock says a stretch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// Not music: talking, a skit, or a scene before the song.
    MusicOfftopic,
    Sponsor,
    SelfPromo,
    Interaction,
    Other,
}

impl Category {
    fn of(s: &str) -> Self {
        match s {
            "music_offtopic" => Self::MusicOfftopic,
            "sponsor" => Self::Sponsor,
            "selfpromo" => Self::SelfPromo,
            "interaction" => Self::Interaction,
            _ => Self::Other,
        }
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
}
