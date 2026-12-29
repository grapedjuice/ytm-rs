//! Where a song's hook starts, for the preview Alt over a song row plays. Best first: the
//! chorus its lyrics label, then the lyrics' repeated block, then YouTube's most replayed
//! part, then most of the way in (late in a song is more often the hook than early).

use crate::heatmap::Heatmap;
use crate::lyrics::{Line, LyricsSet, Sync};

/// How long a preview plays.
pub const PREVIEW_SECS: u32 = 15;
/// How much of the song is left to play at least where the Recap's story starts it.
const STORY_SECS: u32 = 60;
/// Started this long before the line, so its first word isn't clipped.
const LEAD_MS: i32 = 800;

/// A part of a song to play instead of its hook, in ms, with a stretch of it silent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub from: u32,
    pub to: u32,
    pub gap: Option<(u32, u32)>,
}

/// What the start was found from, for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Chorus,
    Repeated,
    MostReplayed,
    Guess,
}

/// Where to start a preview of a song `secs` long titled `title`, in ms. `lyrics` and
/// `heat` are what came back in time.
pub fn start(lyrics: Option<&LyricsSet>, heat: Option<&Heatmap>, title: &str, secs: u32) -> (u32, Found) {
    let song_ms = secs as i32 * 1000;
    let peak = heat.filter(|h| h.fits(secs as f32)).and_then(|h| h.peak).map(|p| (p * song_ms as f32) as i32);
    let timed = || lyrics.into_iter().flat_map(|l| &l.sources).filter(|l| l.sync != Sync::None);
    let (at, found) = if let Some(at) = timed().find_map(|l| chorus(&l.lines)) {
        (at, Found::Chorus)
    } else if let Some(at) = timed().find_map(|l| repeated(&l.lines, title, song_ms, peak)) {
        (at, Found::Repeated)
    } else if let Some(at) = peak {
        (at, Found::MostReplayed)
    } else {
        (song_ms * 4 / 5, Found::Guess)
    };
    (fit(at - LEAD_MS, secs), found)
}

/// `at` moved back so a whole preview plays before the song ends.
fn fit(at: i32, secs: u32) -> u32 {
    let last = secs.saturating_sub(PREVIEW_SECS) as i32 * 1000;
    at.min(last).max(0) as u32
}

/// A preview's start `at` moved back for the Recap's story, which plays on from it.
pub fn for_story(at: u32, secs: u32) -> u32 {
    at.min(secs.saturating_sub(STORY_SECS) * 1000)
}

/// The first line labeled the chorus. A file that labels nothing so (some call every part
/// a verse) has none.
fn chorus(lines: &[Line]) -> Option<i32> {
    lines.iter().find(|l| l.section.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("chorus")) && l.start > 0).map(|l| l.start)
}

/// A line's words, lowercased, for lines sung alike to match.
fn words(text: &str) -> String {
    let lower = text.to_lowercase();
    let kept: String = lower.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The start of the block of lines the song sings again: the chorus, most likely. Among
/// several, the one with the title in it, then the one sung most, then the one nearest a
/// quarter of the way in (the first chorus), then the one near the most replayed part.
fn repeated(lines: &[Line], title: &str, song_ms: i32, peak: Option<i32>) -> Option<i32> {
    let sung: Vec<(i32, String)> = lines.iter().filter(|l| !l.instrumental && l.start > 0).map(|l| (l.start, words(&l.text))).collect();
    // "oh", "yeah": too short to tell the chorus by.
    let counts = |w: &str| if w.len() < 6 { 0 } else { sung.iter().filter(|(_, o)| o == w).count() };
    let reps: Vec<usize> = sung.iter().map(|(_, w)| counts(w)).collect();
    let title = words(title.split(['(', '[']).next().unwrap_or(title));
    let mut best: Option<(f32, i32)> = None;
    let mut i = 0;
    while i < sung.len() {
        if reps[i] < 2 {
            i += 1;
            continue;
        }
        let from = i;
        while i < sung.len() && reps[i] >= 2 {
            i += 1;
        }
        // One line again is a hook line, two or more a block.
        if i - from < 2 {
            continue;
        }
        let at = sung[from].0;
        let sung_most = reps[from..i].iter().map(|&n| n.min(4)).sum::<usize>() as f32 / (i - from) as f32;
        let has_title = title.len() >= 3 && sung[from..i].iter().any(|(_, w)| w.contains(&title));
        let quarter = (at as f32 / song_ms.max(1) as f32 - 0.25).abs();
        let near_peak = peak.is_some_and(|p| (at - 5_000..at + 20_000).contains(&p));
        let score = if has_title { 4.0 } else { 0.0 } + sung_most - 2.0 * quarter + if near_peak { 0.5 } else { 0.0 };
        if best.is_none_or(|(b, _)| score > b) {
            best = Some((score, at));
        }
    }
    best.map(|(_, at)| at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Lyrics, Provider};

    fn line(start: i32, text: &str) -> Line {
        Line { start, dur: 2000, text: text.into(), ..Default::default() }
    }

    fn song(lines: Vec<Line>) -> LyricsSet {
        let l = Lyrics { lines, sync: Sync::Line, provider: Provider::LrclibSynced, language: None, songwriters: vec![], unison: None };
        LyricsSet { sources: vec![l], incomplete: false }
    }

    #[test]
    fn a_labeled_chorus_comes_first() {
        let mut lines = vec![line(10_000, "First verse line"), line(50_000, "Here comes the chorus"), line(90_000, "Here comes the chorus")];
        lines[1].section = Some("Chorus".into());
        lines[0].section = Some("Verse".into());
        assert_eq!(start(Some(&song(lines)), None, "Song", 200), (49_200, Found::Chorus));
    }

    #[test]
    fn verses_alone_are_no_chorus() {
        let mut lines = vec![line(10_000, "One"), line(20_000, "Two")];
        lines.iter_mut().for_each(|l| l.section = Some("Verse".into()));
        assert_eq!(chorus(&lines), None);
    }

    #[test]
    fn the_block_sung_again_with_the_title_in_it_wins() {
        let lines = vec![
            line(10_000, "Walking down the road"),
            line(30_000, "We sing it loud tonight"),
            line(33_000, "Every single night"),
            line(45_000, "Another verse is here"),
            line(60_000, "Take me to the river"),
            line(63_000, "Wash me in the water"),
            line(80_000, "The second verse goes on"),
            line(100_000, "We sing it loud tonight"),
            line(103_000, "Every single night"),
            line(115_000, "A bridge before the end"),
            line(130_000, "Take me to the river"),
            line(133_000, "Wash me in the water"),
        ];
        assert_eq!(start(Some(&song(lines.clone())), None, "Every Single Night (Live)", 200).0, 29_200);
        // No title in either: the one nearer a quarter of the way in.
        assert_eq!(start(Some(&song(lines)), None, "Untitled", 200), (59_200, Found::Repeated));
    }

    #[test]
    fn a_single_repeated_short_line_is_no_block() {
        let lines = vec![line(10_000, "Oh"), line(12_000, "Oh"), line(40_000, "A line sung once")];
        assert_eq!(repeated(&lines, "x", 200_000, None), None);
    }

    #[test]
    fn without_lyrics_the_most_replayed_part_then_most_of_the_way_in() {
        let heat = Heatmap { points: vec![0.0; 100], secs: 200.0, peak: Some(0.6) };
        assert_eq!(start(None, Some(&heat), "x", 200), (119_200, Found::MostReplayed));
        // Another cut's graph isn't believed.
        assert_eq!(start(None, Some(&heat), "x", 300).1, Found::Guess);
        assert_eq!(start(None, None, "x", 200), (159_200, Found::Guess));
    }

    #[test]
    fn a_whole_preview_fits_before_the_end() {
        assert_eq!(fit(195_000, 200), 185_000);
        assert_eq!(fit(5_000, 10), 0);
        assert_eq!(fit(-300, 200), 0);
    }

    #[test]
    fn the_story_has_a_minute_of_the_song_to_play() {
        assert_eq!(for_story(49_200, 200), 49_200);
        assert_eq!(for_story(159_200, 200), 140_000);
        assert_eq!(for_story(9_000, 40), 0);
    }
}
