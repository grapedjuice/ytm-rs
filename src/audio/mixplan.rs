//! Automix by lyrics: where in the ending song A the next song B comes in, so the two never
//! sing at once. Bars are 4 beats, counted from a downbeat (bar 1). Pure functions; nothing
//! here touches audio.

use std::collections::BTreeSet;

use crate::lyrics;

/// A sung line, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Sung {
    pub begin: f64,
    pub end: f64,
    pub text: String,
}

/// How long a line is sung at most: this, and `SECS_A_LETTER` for each of its letters.
const SUNG_SECS: f64 = 1.5;
const SECS_A_LETTER: f64 = 0.13;

/// The lines people sing in `lines`, shifted by `shift_ms`: no gaps marked instrumental, no
/// empty lines, no background vocals.
pub fn sung(lines: &[lyrics::Line], shift_ms: i32) -> Vec<Sung> {
    let mut out: Vec<Sung> = lines
        .iter()
        .filter(|l| !l.instrumental)
        .filter_map(|l| {
            let text = if l.parts.is_empty() {
                l.text.clone()
            } else {
                l.parts.iter().filter(|p| !p.bg).map(|p| p.text.as_str()).collect()
            };
            let text = text.trim().to_owned();
            let begin = f64::from(l.start + shift_ms) / 1000.0;
            // Line-timed lyrics say when a line starts, not when it ends: it's taken to run to
            // the next one, the last to the song's end. Sung, a line is about as long as its
            // letters take (a held note may run a little over: the empty bar is for that).
            let letters = text.chars().filter(|c| !c.is_whitespace()).count() as f64;
            let end = (f64::from(l.start + l.dur + shift_ms) / 1000.0).min(begin + SUNG_SECS + SECS_A_LETTER * letters);
            (!text.is_empty() && begin >= 0.0 && end > begin).then_some(Sung { begin, end, text })
        })
        .collect();
    out.sort_by(|a, b| a.begin.total_cmp(&b.begin));
    out
}

/// A song as the planner sees it: a steady 4/4 grid (`offset` = its first downbeat).
#[derive(Clone, Debug)]
pub struct Song {
    pub bpm: f64,
    pub offset: f64,
    pub duration: f64,
    pub lines: Vec<Sung>,
}

impl Song {
    fn bar_len(&self) -> f64 {
        240.0 / self.bpm
    }

    pub fn full_bars(&self) -> i64 {
        ((self.duration - self.offset) / self.bar_len() + 1e-6).floor() as i64
    }

    /// The bar a line starting at `t` belongs to: a pickup counts as the next bar.
    fn bar_of_start(&self, t: f64) -> i64 {
        ((t + 60.0 / self.bpm - self.offset) / self.bar_len()).floor() as i64 + 1
    }
}

/// Bars with singing in them. A line claims the bars from one beat after it starts to one beat
/// before it ends, so a pickup or a held last note doesn't claim a whole bar.
fn vocal_bars(song: &Song, lines: &[Sung]) -> BTreeSet<i64> {
    let beat = 60.0 / song.bpm;
    let bar = |t: f64| ((t - song.offset) / (4.0 * beat)).floor() as i64 + 1;
    let mut out = BTreeSet::new();
    for l in lines {
        let mid = (l.begin + l.end) / 2.0;
        out.extend(bar((l.begin + beat).min(mid))..=bar((l.end - beat).max(mid)));
    }
    out
}

fn words(s: &str) -> BTreeSet<String> {
    let mut plain = String::new();
    let mut depth = 0;
    for c in s.to_lowercase().chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            c if c.is_alphanumeric() || c == '\'' => plain.push(c),
            _ => plain.push(' '),
        }
    }
    plain.split_whitespace().map(str::to_owned).collect()
}

/// The same line give or take an ad-lib: at least 60% of the words shared.
fn similar(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    let common = a.intersection(b).count();
    common > 0 && common as f64 / (a.len() + b.len() - common) as f64 >= 0.6
}

/// How many times a line says it is repeated: "Super shy (x4)" is 4.
fn times(text: &str) -> usize {
    let t = text.trim_end().trim_end_matches(')').trim_end();
    let digits = t.len() - t.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let Ok(n) = t[t.len() - digits..].parse::<usize>() else { return 1 };
    let head = t[..t.len() - digits].trim_end_matches(' ');
    let Some(head) = head.strip_suffix(['x', 'X', '×']) else { return 1 };
    let ok = head.chars().next_back().is_none_or(|c| c.is_whitespace() || c == '(');
    if ok { n.clamp(1, 64) } else { 1 }
}

/// Where a song ends on a vamp ("super shy, super shy…").
#[derive(Debug, PartialEq)]
pub struct Tail {
    /// Where it starts, in seconds.
    pub start: f64,
    /// Where its second time through starts.
    pub again: f64,
}

/// The fewest lines a vamp runs to: a last line sung twice is the song's ending, not an
/// outro that may play under the next song; three times, it's a vamp.
const MIN_VAMP_LINES: usize = 3;

/// The longest run of lines at the very end that repeats every 1 to 8 lines (one odd line
/// allowed), sung at least twice. Lyrics only: a looping instrumental outro isn't found.
pub fn repeated_tail(lines: &[Sung]) -> Option<Tail> {
    let ls: Vec<(f64, BTreeSet<String>)> = lines
        .iter()
        .flat_map(|l| {
            let n = times(&l.text);
            (0..n).map(move |k| (l.begin + k as f64 * (l.end - l.begin) / n as f64, words(&l.text)))
        })
        .collect();
    let n = ls.len();
    let mut best: Option<(usize, Tail)> = None;
    for p in 1..=8usize {
        let (mut first, mut misses) = (n, 0);
        let mut i = n;
        while i > p {
            i -= 1;
            if similar(&ls[i].1, &ls[i - p].1) {
                first = i;
            } else {
                misses += 1;
                if misses > 1 {
                    break;
                }
            }
        }
        let len = n - first + p;
        if first >= p && n - first >= p && len >= MIN_VAMP_LINES && len > best.as_ref().map_or(0, |b| b.0) {
            best = Some((len, Tail { start: ls[first - p].0, again: ls[first].0 }));
        }
    }
    best.map(|b| b.1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Volume {
    Fade,
    Cut,
}

/// A's bar `a_bar` and B's bar `b_bar` play together at the start of a transition `bars` long;
/// B's singing comes in `swap` bars into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub a_bar: i64,
    pub b_bar: i64,
    pub bars: i64,
    pub swap: i64,
    pub volume: Volume,
}

/// Picks the transition so B's first line comes in one empty bar after A's last (right after
/// it where there's no room). A vamp at A's end counts as done after one time through, so its
/// repeats may play under B. Tries 16, 8, then 4 bars, centered on the swap; else a cut at
/// A's end. A song without lyrics counts as instrumental.
pub fn auto_pick(a: &Song, b: &Song) -> Pick {
    let tail = repeated_tail(&a.lines);
    let done = tail.as_ref().map(|t| {
        let start = a.bar_of_start(t.start);
        start + 4 * (((a.bar_of_start(t.again) - start) as f64 / 4.0).ceil() as i64).max(1)
    });
    let singing: Vec<Sung> = a.lines.iter().filter(|l| done.is_none_or(|d| a.bar_of_start(l.begin) < d)).cloned().collect();
    let va = vocal_bars(a, &singing);
    let vb = vocal_bars(b, &b.lines);
    let e = va.last().map(|m| m + 1);
    let v = vb.first().copied();
    // Where B's singing may come in: where it first does, and where it comes back after a
    // stretch nobody sings in its first `LATE_ENTRY_BARS` (it then starts in that stretch,
    // under A's last lines, the bars before cut). The first is tried first: B from its start.
    let entries: Vec<Option<i64>> = match v {
        None => vec![None],
        Some(v) => std::iter::once(v).chain(vb.iter().copied().filter(|&x| x > v && x - 1 <= LATE_ENTRY_BARS && !vb.contains(&(x - 1)))).map(Some).collect(),
    };
    let (fa, fb) = (a.full_bars(), b.full_bars());
    for gap in [1i64, 0] {
        for &v in &entries {
            for n in [16i64, 8, 4] {
                let mut ks: Vec<i64> = (0..n).collect();
                ks.sort_by_key(|k| (2 * k - n).abs());
                for k in ks {
                    let a_bar = e.map_or(fa - n + 1, |e| e + gap - k);
                    let b_bar = v.map_or(1, |v| v - k);
                    if a_bar < 1 || b_bar < 1 || a_bar + n - 1 > fa || b_bar + n - 1 > fb {
                        continue;
                    }
                    // B's part before its singing comes in is one nobody sings in.
                    if v.is_some_and(|v| (b_bar..v).any(|x| vb.contains(&x))) {
                        continue;
                    }
                    // B never sings within `gap` bars of A singing; A is heard before the window too.
                    let near_a = |j: i64| (j - gap..=j + gap).any(|i| i < n && va.contains(&(a_bar + i)));
                    if (0..n).any(|j| vb.contains(&(b_bar + j)) && near_a(j)) {
                        continue;
                    }
                    return Pick { a_bar, b_bar, bars: n, swap: k, volume: Volume::Fade };
                }
            }
        }
    }
    Pick { a_bar: (fa - 3).max(1), b_bar: (v.unwrap_or(1) - 2).max(1), bars: 4, swap: 2, volume: Volume::Cut }
}

/// How far into B a stretch nobody sings in may be, in bars, for B to start there instead of
/// at its beginning (when that leaves no room to hand over).
pub const LATE_ENTRY_BARS: i64 = 32;

/// Real seconds `n` bars take while the tempo glides linearly from `bpm_a` to `bpm_b`: at
/// their average.
pub fn ramp_seconds(n: i64, bpm_a: f64, bpm_b: f64) -> f64 {
    480.0 * n as f64 / (bpm_a + bpm_b)
}

/// Real seconds into a glide of `n` bars (taking `secs`) when its first `k` are done. The tempo
/// moves linearly in time, so the bars done after a share `u` of the time are
/// (2au + (b - a)u^2) / (a + b) of them.
pub fn bars_secs(k: i64, n: i64, bpm_a: f64, bpm_b: f64, secs: f64) -> f64 {
    let p = k as f64 / n as f64;
    let d = bpm_b - bpm_a;
    let u = if d.abs() < 1e-9 { p * (bpm_a + bpm_b) / (2.0 * bpm_a) } else { (-bpm_a + (bpm_a * bpm_a + d * p * (bpm_a + bpm_b)).sqrt()) / d };
    u * secs
}

/// A mix placed on the songs' own clocks: A at `a_at` and B at `b_at` (seconds into each) play
/// together at the start of a transition that takes `secs` of real time, glided.
#[derive(Clone, Debug, PartialEq)]
pub struct Mix {
    pub pick: Pick,
    pub a_at: f64,
    pub b_at: f64,
    pub secs: f64,
    /// The songs' tempos, A's and B's.
    pub bpms: (f64, f64),
}

impl Song {
    /// A song from a grid whose `downbeat` is any one of its downbeats: bar 1 is the first
    /// one at or after the start (a steady tempo carries the grid back).
    pub fn new(bpm: f64, downbeat: f64, duration: f64, lines: Vec<Sung>) -> Self {
        Self { bpm, offset: downbeat.rem_euclid(240.0 / bpm), duration, lines }
    }

    fn bar_start(&self, bar: i64) -> f64 {
        self.offset + (bar - 1) as f64 * self.bar_len()
    }
}

/// `a` and `b` on one count: one twice as fast as the other (or found so: a hi-hat counted) is
/// taken at half its tempo, its bars two of its own long. So every bar line still falls on a
/// downbeat of both (its own downbeat stays one), and the glide is between like tempos.
fn fold(a: &Song, b: &Song) -> (Song, Song) {
    let (mut a, mut b) = (a.clone(), b.clone());
    while b.bpm > a.bpm * std::f64::consts::SQRT_2 {
        b.bpm /= 2.0;
    }
    while a.bpm > b.bpm * std::f64::consts::SQRT_2 {
        a.bpm /= 2.0;
    }
    (a, b)
}

/// Where to mix `a` into `b` by their lyrics, or why it isn't one clean hand-over: their
/// tempos too far apart to glide between (half or double time included), or no room (the
/// pick is a cut).
pub fn plan(a: &Song, b: &Song, max_apart: f64, always: bool) -> Result<Mix, String> {
    let (a, b) = &fold(a, b);
    let apart = (b.bpm / a.bpm - 1.0).abs();
    if apart > max_apart {
        return Err(format!("tempos {:.1}% apart ({:.1} and {:.1} BPM)", apart * 100.0, a.bpm, b.bpm));
    }
    let pick = auto_pick(a, b);
    // Always mixing: the fallback pick (A's last bars over B's first lines) is faded too.
    if pick.volume != Volume::Fade && !always {
        let lines = |s: &Song| s.lines.first().zip(s.lines.last()).map_or("no lines".to_owned(), |(f, l)| format!("{} lines, {:.0}-{:.0} s of {:.0}", s.lines.len(), f.begin, l.end, s.duration));
        return Err(format!("no room to hand over (A: {}; B: {}; {} and {} bars)", lines(a), lines(b), a.full_bars(), b.full_bars()));
    }
    let pick = Pick { volume: Volume::Fade, ..pick };
    Ok(Mix { a_at: a.bar_start(pick.a_bar), b_at: b.bar_start(pick.b_bar), secs: ramp_seconds(pick.bars, a.bpm, b.bpm), bpms: (a.bpm, b.bpm), pick })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One line per bar, starting half a beat early like a pickup. `text(bar)` is its words.
    fn song(bpm: f64, offset: f64, bars: i64, sing: &[(i64, i64)], text: impl Fn(i64) -> String) -> Song {
        let (bl, beat) = (240.0 / bpm, 60.0 / bpm);
        let lines = sing
            .iter()
            .flat_map(|&(from, to)| from..=to)
            .map(|k| {
                let begin = offset + (k - 1) as f64 * bl - beat / 2.0;
                Sung { begin, end: begin + bl, text: text(k) }
            })
            .collect();
        Song { bpm, offset, duration: offset + bars as f64 * bl + 1.0, lines }
    }

    fn unique(k: i64) -> String {
        format!("line number{k}word{k}")
    }

    fn a(sing: &[(i64, i64)]) -> Song {
        song(120.0, 0.3, 100, sing, unique)
    }

    fn b(sing: &[(i64, i64)]) -> Song {
        song(128.0, 0.5, 90, sing, unique)
    }

    fn pick(a: &Song, b: &Song) -> (i64, i64, i64, i64, Volume) {
        let p = auto_pick(a, b);
        (p.a_bar, p.b_bar, p.bars, p.swap, p.volume)
    }

    #[test]
    fn b_sings_from_bar_17() {
        assert_eq!(pick(&a(&[(1, 87)]), &b(&[(17, 80)])), (81, 9, 16, 8, Volume::Fade));
    }

    #[test]
    fn b_sings_from_bar_1() {
        assert_eq!(pick(&a(&[(1, 87)]), &b(&[(1, 80)])), (89, 1, 8, 0, Volume::Fade));
    }

    #[test]
    fn a_sings_late() {
        assert_eq!(pick(&a(&[(90, 98)]), &b(&[(17, 80)])), (85, 2, 16, 15, Volume::Fade));
    }

    #[test]
    fn no_room_for_the_empty_bar() {
        assert_eq!(pick(&a(&[(1, 96)]), &b(&[(1, 80)])), (97, 1, 4, 0, Volume::Fade));
    }

    #[test]
    fn a_sings_to_the_end_so_it_cuts() {
        assert_eq!(pick(&a(&[(1, 100)]), &b(&[(1, 80)])), (97, 1, 4, 2, Volume::Cut));
    }

    #[test]
    fn no_lyrics_either_side() {
        assert_eq!(pick(&a(&[]), &b(&[])), (85, 1, 16, 8, Volume::Fade));
    }

    #[test]
    fn a_sings_to_95() {
        assert_eq!(pick(&a(&[(1, 95)]), &b(&[(17, 80)])), (85, 5, 16, 12, Volume::Fade));
    }

    #[test]
    fn a_vamp_counts_as_done_after_one_time_through() {
        let vamp = song(120.0, 0.3, 100, &[(1, 95)], |k| if k >= 80 { "Super shy, super shy".into() } else { unique(k) });
        assert_eq!(pick(&vamp, &b(&[(17, 80)])), (77, 9, 16, 8, Volume::Fade));
    }

    #[test]
    fn finds_a_vamp_with_an_ad_lib_and_a_repeat_marker() {
        let line = |i: f64, t: &str| Sung { begin: i * 2.0, end: i * 2.0 + 2.0, text: t.into() };
        let ls = [line(0.0, "one verse"), line(1.0, "Super shy"), line(2.0, "Ooh, super shy (yeah)"), line(3.0, "super shy")];
        assert_eq!(repeated_tail(&ls), Some(Tail { start: 2.0, again: 4.0 }));
        assert_eq!(repeated_tail(&ls[..1]), None);
        let x4 = [line(0.0, "la la"), line(1.0, "Super shy (x4)")];
        assert_eq!(repeated_tail(&x4), Some(Tail { start: 2.0, again: 2.5 }));
    }

    #[test]
    fn sung_skips_gaps_empty_and_background() {
        let mut l = lyrics::Line { start: 1000, dur: 2000, text: "hi".into(), ..Default::default() };
        let gap = lyrics::Line { instrumental: true, ..l.clone() };
        let empty = lyrics::Line { text: " ".into(), ..l.clone() };
        l.parts = vec![
            lyrics::Part { start: 1000, dur: 500, text: "hi ".into(), bg: false },
            lyrics::Part { start: 1500, dur: 500, text: "(oh)".into(), bg: true },
        ];
        // (Its two seconds are more than "hi" takes to sing: cut to that.)
        assert_eq!(sung(&[gap, empty, l], 500), vec![Sung { begin: 1.5, end: 1.5 + SUNG_SECS + SECS_A_LETTER * 2.0, text: "hi".into() }]);
    }

    #[test]
    fn a_mix_is_placed_on_each_songs_clock() {
        let (a, b) = (a(&[(1, 87)]), b(&[(17, 80)]));
        let m = plan(&a, &b, 0.15, false).unwrap();
        // The pick is A's bar 81 over B's bar 9, 16 bars: 120 BPM bars are 2 s, 128's 1.875 s.
        assert!((m.a_at - (0.3 + 80.0 * 2.0)).abs() < 1e-9 && (m.b_at - (0.5 + 8.0 * 1.875)).abs() < 1e-9);
        assert!((m.secs - 480.0 * 16.0 / 248.0).abs() < 1e-9);
        // Too far apart in tempo to glide, or a cut: no mix.
        assert!(plan(&a, &song(160.0, 0.5, 90, &[(17, 80)], unique), 0.15, false).unwrap_err().contains("apart"));
        assert!(plan(&super::tests::a(&[(1, 100)]), &b, 0.15, false).unwrap_err().contains("no room"));
    }

    #[test]
    fn a_grid_found_part_way_in_counts_bars_from_the_start() {
        let s = Song::new(120.0, 300.3, 400.0, vec![]);
        assert!((s.offset - 0.3).abs() < 1e-6, "{}", s.offset);
    }

    #[test]
    fn the_tempo_gap_is_what_was_asked() {
        let a = song(102.0, 0.3, 100, &[(1, 87)], unique);
        let near = song(111.0, 0.5, 90, &[(17, 80)], unique); // 8.8% apart
        let far = song(136.0, 0.5, 90, &[(17, 80)], unique); // 33%
        assert!(plan(&a, &near, 0.08, false).unwrap_err().contains("apart"));
        assert!(plan(&a, &near, 0.15, false).is_ok());
        assert!(plan(&a, &far, 0.25, false).unwrap_err().contains("apart"));
    }

    #[test]
    fn bars_done_along_a_glide_add_up() {
        let (a, b, n) = (120.0, 128.0, 16);
        let secs = ramp_seconds(n, a, b);
        assert!((bars_secs(n, n, a, b, secs) - secs).abs() < 1e-9);
        assert_eq!(bars_secs(0, n, a, b, secs), 0.0);
        // Slower first, so half the bars take a bit more than half the time.
        let half = bars_secs(8, n, a, b, secs);
        assert!(half > secs / 2.0 && half < secs * 0.52, "{half} of {secs}");
        // No change of tempo: even.
        assert!((bars_secs(4, 16, 100.0, 100.0, 10.0) - 2.5).abs() < 1e-9);
    }

    #[test]
    fn songs_at_half_and_double_time_mix_on_the_slower_count() {
        // A at 180 BPM, B at 90: A is counted at 90, its bars two of its own (2.67 s), so every
        // bar line is one of its downbeats; no glide is needed.
        let a = song(180.0, 0.3, 200, &[(1, 170)], unique);
        let b = song(90.0, 0.5, 90, &[(9, 80)], unique);
        let m = plan(&a, &b, 0.08, false).unwrap();
        assert_eq!(m.bpms, (90.0, 90.0));
        let own_bar = 240.0 / 180.0;
        let off = ((m.a_at - 0.3) / own_bar).rem_euclid(1.0);
        assert!(off.min(1.0 - off) < 1e-6, "A comes in off its downbeat: {}", m.a_at);
        // The other way round too.
        assert_eq!(plan(&b, &a, 0.08, false).unwrap().bpms, (90.0, 90.0));
        // And folding doesn't make a third of a tempo apart fit.
        assert!(plan(&a, &song(120.0, 0.5, 90, &[(9, 80)], unique), 0.08, false).unwrap_err().contains("apart"));
    }

    #[test]
    fn a_line_runs_only_as_long_as_its_words_take() {
        // Line timed: the first line runs to the next (30 s on), the last to the song's end.
        let line = |start: i32, dur: i32, text: &str| lyrics::Line { start, dur, text: text.into(), ..Default::default() };
        let got = sung(&[line(10_000, 30_000, "Feeling so high"), line(40_000, 123_000, "Super shy, super shy"), line(60_000, 2_000, "a long line that is really sung for only two seconds")], 0);
        // 13 letters: 1.5 + 1.69 s. 17: 3.71 s. A real length shorter than that stays.
        assert!((got[0].end - (10.0 + 1.5 + 0.13 * 13.0)).abs() < 1e-9, "{}", got[0].end);
        assert!((got[1].end - (40.0 + 1.5 + 0.13 * 17.0)).abs() < 1e-9, "{}", got[1].end);
        assert_eq!(got[2].end, 62.0);
    }

    #[test]
    fn a_song_whose_last_line_was_run_to_its_end_has_room_to_hand_over() {
        // A sings to bar 87, its last line stretched to the end of the song (bar 100); B from 1.
        let mut a = a(&[(1, 87)]);
        a.lines.last_mut().unwrap().end = a.duration;
        assert_eq!(auto_pick(&a, &b(&[(1, 80)])).volume, Volume::Cut);
        let raw: Vec<lyrics::Line> = a.lines.iter().map(|l| lyrics::Line { start: (l.begin * 1000.0) as i32, dur: ((l.end - l.begin) * 1000.0) as i32, text: l.text.clone(), ..Default::default() }).collect();
        a.lines = sung(&raw, 0);
        assert_eq!(auto_pick(&a, &b(&[(1, 80)])).volume, Volume::Fade);
    }

    #[test]
    fn b_starts_in_a_stretch_nobody_sings_when_its_start_leaves_no_room() {
        // A sings to bar 97 of 100; B from bar 1 to 16, then not till 25. From its start B
        // would have to come in after A's last line, with three bars left: no room.
        let a = a(&[(1, 97)]);
        let b = b(&[(1, 16), (25, 80)]);
        // So B starts in its empty bars (19 to 24), under A's last lines, singing again at 25.
        assert_eq!(pick(&a, &b), (93, 19, 8, 6, Volume::Fade));
        // Not past its first 32 bars: B empty only from bar 33 on is no help.
        assert_eq!(pick(&a, &super::tests::b(&[(1, 34), (41, 80)])).4, Volume::Cut);
        // And B's start is still the first choice when it fits.
        assert_eq!(pick(&super::tests::a(&[(1, 87)]), &b), (89, 1, 8, 0, Volume::Fade));
    }

    #[test]
    fn always_mixing_fades_even_without_a_clean_hand_over() {
        // A sings to its last bar, B from its first: no room, unless always mixing.
        let (a, b) = (a(&[(1, 100)]), b(&[(1, 80)]));
        assert!(plan(&a, &b, 0.15, false).unwrap_err().contains("no room"));
        let m = plan(&a, &b, 0.15, true).unwrap();
        assert_eq!((m.pick.a_bar, m.pick.bars, m.pick.volume), (97, 4, Volume::Fade));
    }

    #[test]
    fn a_last_line_sung_twice_is_an_ending_not_a_vamp() {
        // As a song ends: a four-line part twice, then its last line twice. The last line
        // isn't a vamp to mix under the next song: the song finishes it.
        let words = ["watch me dont touch me", "love me dont hurt me", "watch me dont touch me", "spell it accendio"];
        let mut ls: Vec<Sung> = words.iter().chain(&words).enumerate().map(|(i, t)| Sung { begin: i as f64 * 2.0, end: i as f64 * 2.0 + 1.5, text: (*t).into() }).collect();
        ls.extend([16.0, 23.0].map(|b| Sung { begin: b, end: b + 2.2, text: "at my fingertips accendio".into() }));
        assert_eq!(repeated_tail(&ls), None);
    }
}
