//! Where the song is in the new file: the same recording may start a little later or
//! earlier in it (more or less silence before the music, a codec's priming), so the same
//! position is another spot in the music. The two are lined up by what they sound like
//! around the spot the song is to go over at.
//!
//! A few seconds of each are decoded (the playing stream's only from what's in memory, so
//! nothing waits on its download), first matched roughly by how loud they are from one
//! 10 ms to the next, then to well under a millisecond by their waveforms, made coarser to
//! keep that quick. Where that's unsure (quiet, the same few bars over and over, or not the
//! same music at all), they aren't lined up, and the song isn't gone over.

use std::sync::Arc;
use std::time::Duration;

use rodio::Source;

use crate::stream::{self, Shared};

/// How much of the playing stream is matched, from the spot on.
const OLD: Duration = Duration::from_secs(4);
/// How far apart the two may be, either way: past `LENGTHS`, which says how far their
/// lengths may differ.
pub(super) const SPAN: Duration = Duration::from_millis(3500);
/// How far apart they're looked for first. Silence before the music and a codec's start
/// put them less than this apart, nearly always; a bar of music is longer, so a match
/// in here is the spot, not the same bar again.
const NEAR: f64 = 0.5;
/// The rough match's steps: how loud each 10 ms is.
const STEP: f64 = 0.010;
/// The fine match: the waveforms, at this rate, within this much of the rough one.
const FINE_RATE: f64 = 4000.0;
const FINE_SPAN: f64 = 0.020;
/// How alike the two have to be, at the best match (1 is the same, but for the level).
const ALIKE: f32 = 0.7;
/// Another match this far from the best, nearly as good (this share of it), and the music
/// repeats: either could be the spot.
const APART: f64 = 0.050;
const AS_GOOD: f32 = 0.9;
/// Quieter than this (RMS, about -50 dBFS), there's nothing to match by.
const QUIET: f32 = 0.003;
/// Its loudness changes by less than this share of itself: a held note or a drone, which
/// match anywhere.
const STEADY: f32 = 0.05;

/// Why the two weren't lined up.
#[derive(Debug, PartialEq)]
pub(super) enum Unsure {
    /// Not at this spot: a later one may do.
    Here(&'static str),
    /// Not until what plays has all come (`stream::InMemory::Whole`).
    Wait(&'static str),
    /// Not at all.
    Never(&'static str),
}

/// A stretch of one of the two, mono.
pub(super) struct Clip {
    pub samples: Vec<f32>,
    pub rate: u32,
    /// Where it starts in its file (s).
    pub start: f64,
}

/// How much later the song is in `new` than in `old` (s; less than 0, earlier), going by
/// both at `at` in `old`. Only what's in memory of either is read (`stretch` of `new`
/// from `at` less `SPAN`), and nothing waits on their downloads.
pub(super) fn offset(old: &Arc<Shared>, new: &Arc<Shared>, at: Duration) -> Result<f64, Unsure> {
    match old.in_memory_reads() {
        stream::InMemory::Now => {}
        // Unless its download has failed: then it never will.
        stream::InMemory::Whole if old.error().is_some() || old.cancelled() => return Err(Unsure::Never("what plays is an MP4 whose download stopped before it all came")),
        stream::InMemory::Whole => return Err(Unsure::Wait("what plays is an MP4, read only once it has all come")),
        // Its decoder would have to read it from the start, which isn't kept.
        stream::InMemory::Never => return Err(Unsure::Never("what plays is an MP4 too long to be kept whole")),
    }
    let here = |shared: &Arc<Shared>, from, len| stream::decoder_in_memory(shared.clone()).ok().and_then(|d| clip(d, from, len));
    let old = here(old, at, OLD).ok_or(Unsure::Here("what plays isn't in memory there"))?;
    let from = at.saturating_sub(SPAN);
    let new = here(new, from, stretch(at)).ok_or(Unsure::Here("the new file isn't in memory there"))?;
    offset_of(&old, &new)
}

/// How much of the new file `offset` reads, from `SPAN` before `at`.
pub(super) fn stretch(at: Duration) -> Duration {
    (at - at.saturating_sub(SPAN)) + OLD + SPAN
}

/// `len` of what `d` decodes from `from`, mono; `None` if it can't be had, all of it.
fn clip(mut d: stream::TrackDecoder, from: Duration, len: Duration) -> Option<Clip> {
    if !from.is_zero() {
        d.try_seek(from).ok()?;
    }
    let (channels, rate) = (d.channels().get() as usize, d.sample_rate().get());
    let frames = (len.as_secs_f64() * rate as f64) as usize;
    let mut samples = Vec::with_capacity(frames);
    let mut frame = Vec::with_capacity(channels);
    for s in d.by_ref() {
        frame.push(s);
        if frame.len() == channels {
            samples.push(frame.iter().sum::<f32>() / channels as f32);
            frame.clear();
            if samples.len() == frames {
                break;
            }
        }
    }
    (samples.len() == frames).then_some(Clip { samples, rate, start: from.as_secs_f64() })
}

/// `offset`, of two stretches: `new` takes in `old` and as far as `SPAN` either side.
pub(super) fn offset_of(old: &Clip, new: &Clip) -> Result<f64, Unsure> {
    let rms = (old.samples.iter().map(|s| s * s).sum::<f32>() / old.samples.len().max(1) as f32).sqrt();
    if !rms.is_finite() {
        return Err(Unsure::Never("what plays doesn't decode to sound there"));
    }
    if rms < QUIET {
        log::info!("audio: lining up: it's quiet there (RMS {rms:.4})");
        return Err(Unsure::Here("it's quiet there"));
    }
    let (o, n) = (loudness(old), loudness(new));
    let mean = o.iter().sum::<f32>() / o.len() as f32;
    let spread = (o.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / o.len() as f32).sqrt();
    if spread < STEADY * mean {
        log::info!("audio: lining up: its loudness doesn't change there ({:.3} of itself)", spread / mean.max(f32::EPSILON));
        return Err(Unsure::Here("its loudness doesn't change there"));
    }
    if n.len() < o.len() {
        return Err(Unsure::Never("too little of the new file"));
    }
    // Rough: every step either way. (A step that can't be scored, a sample that isn't a
    // number, say, is no match.)
    let rough: Vec<f32> = (0..=n.len() - o.len()).map(|k| alike(&o, &n[k..k + o.len()])).collect();
    let offset_at = |k: usize| new.start + k as f64 * STEP - old.start;
    let apart = (APART / STEP).round() as usize;
    let peak = |k: usize| (k == 0 || rough[k - 1] <= rough[k]) && rough.get(k + 1).is_none_or(|&next| next <= rough[k]);
    // The best within `among`, if it's alike enough and no other peak there comes near it.
    let best_of = |among: &dyn Fn(usize) -> bool| -> Result<(usize, f32), &'static str> {
        let (best, r) = (0..rough.len()).filter(|&k| among(k)).map(|k| (k, rough[k])).max_by(|a, b| a.1.total_cmp(&b.1)).ok_or("too little of the new file")?;
        if r < ALIKE {
            return Err("it doesn't sound like what plays");
        }
        if (0..rough.len()).any(|k| among(k) && k.abs_diff(best) > apart && peak(k) && rough[k] >= AS_GOOD * r) {
            return Err("its music repeats there");
        }
        Ok((best, r))
    };
    let anywhere = best_of(&|_| true);
    // Near, first: there, a bar of music that comes round again further off is no matter,
    // unless that's a far better match (the near one is then another bit of the song).
    let near = best_of(&|k| offset_at(k).abs() <= NEAR).ok().filter(|&(_, r)| rough.iter().all(|&far| far < r / AS_GOOD));
    let top = rough.iter().copied().fold(0.0f32, f32::max);
    let best = match (near, anywhere) {
        (Some((best, _)), _) | (None, Ok((best, _))) => best,
        // Somewhere else, it could as well be a bar on: maybe not, a little further on.
        (None, Err(why)) => {
            log::info!("audio: lining up: {why} (best rough match {top:.3})");
            return Err(if why == "its music repeats there" { Unsure::Here(why) } else { Unsure::Never(why) });
        }
    };
    let rough_r = |k: usize| rough[k];
    let rough = offset_at(best);
    // Fine: the waveforms, about the rough match.
    let (o, n) = (coarser(old), coarser(new));
    let base = ((old.start + rough - new.start) * FINE_RATE).round() as i64;
    let span = (FINE_SPAN * FINE_RATE).round() as i64;
    let fine: Vec<(i64, f32)> = (base - span..=base + span).filter(|&d| d >= 0 && d as usize + o.len() <= n.len()).map(|d| (d, alike(&o, &n[d as usize..d as usize + o.len()]))).collect();
    let at = (0..fine.len()).max_by(|&a, &b| fine[a].1.total_cmp(&fine[b].1)).ok_or(Unsure::Never("too little of the new file"))?;
    let (d, r) = fine[at];
    if r < ALIKE {
        log::info!("audio: lining up: the waveforms don't match (rough {:.3} at {:+.1} ms, fine {r:.3})", rough_r(best), rough * 1000.0);
        return Err(Unsure::Never("its waveform doesn't match what plays"));
    }
    // Between two steps: where a parabola through the best and its neighbours peaks.
    let between = match (at.checked_sub(1).map(|i| fine[i].1), fine.get(at + 1).map(|f| f.1)) {
        (Some(before), Some(after)) if before + after - 2.0 * r < 0.0 => (0.5 * (before - after) / (before - 2.0 * r + after)).clamp(-0.5, 0.5) as f64,
        _ => 0.0,
    };
    let offset = new.start + (d as f64 + between) / FINE_RATE - old.start;
    log::info!("audio: lined up at {:+.2} ms (rough {:.3}, fine {r:.3})", offset * 1000.0, rough_r(best));
    Ok(offset)
}

/// How loud each `STEP` of `clip` is (RMS).
fn loudness(clip: &Clip) -> Vec<f32> {
    let step = (clip.rate as f64 * STEP).round().max(1.0) as usize;
    clip.samples.chunks_exact(step).map(|c| (c.iter().map(|s| s * s).sum::<f32>() / step as f32).sqrt()).collect()
}

/// `clip` at `FINE_RATE`: each of its samples averaged in with those in the same step.
fn coarser(clip: &Clip) -> Vec<f32> {
    let n = (clip.samples.len() as f64 * FINE_RATE / clip.rate as f64) as usize;
    let (mut sums, mut counts) = (vec![0.0f32; n], vec![0u32; n]);
    for (i, s) in clip.samples.iter().enumerate() {
        let bin = (i as f64 * FINE_RATE / clip.rate as f64) as usize;
        if bin < n {
            sums[bin] += s;
            counts[bin] += 1;
        }
    }
    sums.iter().zip(&counts).map(|(s, &c)| if c == 0 { 0.0 } else { s / c as f32 }).collect()
}

/// How alike `a` and `b` (as long) are, whatever their levels: their normalized
/// correlation, from -1 to 1.
pub(super) fn alike(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
    let (mut ab, mut aa, mut bb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x - ma, y - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    let r = ab / (aa * bb).sqrt();
    // Nothing to go by (silence), or what isn't a number: no match.
    if aa <= f32::EPSILON || bb <= f32::EPSILON || !r.is_finite() { 0.0 } else { r }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A tune: notes of a pseudo-random pitch, length (80-200 ms) and level, each faded
    /// in and out over 5 ms; silent before it starts.
    pub struct Tune(Vec<(f64, f64, f64, f64)>);

    impl Tune {
        pub fn new(seed: u64, secs: f64) -> Self {
            let mut rng = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut next = || {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (rng >> 33) as f64 / (1u64 << 31) as f64
            };
            let (mut notes, mut start) = (Vec::new(), 0.0);
            while start < secs {
                let (len, hz, level) = (0.08 + 0.12 * next(), 200.0 + 1300.0 * next(), 0.1 + 0.4 * next());
                notes.push((start, len, hz, level));
                start += len;
            }
            Self(notes)
        }

        /// At `t` (s); `period`: it goes back to its start every that many seconds.
        pub fn at(&self, t: f64, period: Option<f64>) -> f32 {
            let t = period.map_or(t, |p| t.rem_euclid(p));
            let i = self.0.partition_point(|n| n.0 <= t);
            let Some(&(start, len, hz, level)) = i.checked_sub(1).and_then(|i| self.0.get(i)).filter(|_| t >= 0.0) else { return 0.0 };
            let into = t - start;
            let fade = (into / 0.005).min((len - into) / 0.005).clamp(0.0, 1.0);
            ((std::f64::consts::TAU * hz * into).sin() * level * fade) as f32
        }
    }

    /// `secs` of `f` at `rate`, from `from` (s).
    pub fn clip_of(f: impl Fn(f64) -> f32, rate: u32, from: f64, secs: f64) -> Clip {
        let samples = (0..(secs * rate as f64) as usize).map(|i| f(from + i as f64 / rate as f64)).collect();
        Clip { samples, rate, start: from }
    }

    /// The tune as it plays, at `at`, and in a file of it `late` seconds later (with
    /// `level`), at `rate`.
    fn both(at: f64, late: f64, level: f32, rate: u32) -> (Clip, Clip) {
        let tune = Tune::new(1, 60.0);
        let old = clip_of(|t| tune.at(t, None), 48_000, at, OLD.as_secs_f64());
        let from = (at - SPAN.as_secs_f64()).max(0.0);
        let new = clip_of(|t| tune.at(t - late, None) * level, rate, from, at - from + OLD.as_secs_f64() + SPAN.as_secs_f64());
        (old, new)
    }

    #[test]
    fn a_file_with_more_or_less_before_the_music_is_lined_up_to_the_millisecond() {
        for (late, level, rate) in [(0.037, 1.0, 48_000), (0.4, 1.0, 48_000), (2.6, 1.0, 48_000), (-0.9, 1.0, 48_000), (0.0123, 0.3, 48_000), (0.4, 1.0, 44_100), (-1.7, 0.5, 44_100)] {
            let (old, new) = both(20.0, late, level, rate);
            let found = offset_of(&old, &new).unwrap();
            assert!((found - late).abs() < 0.001, "{late} at {rate} Hz, level {level}: {found}");
        }
    }

    /// Music that goes round in two-second bars: lined up where the two are a little apart,
    /// as nearly always; further apart, found or not, never a bar off.
    #[test]
    fn music_in_bars_is_lined_up_but_never_a_bar_off() {
        let bar = Tune::new(4, 2.0);
        let bars = |late: f64| { let bar = &bar; move |t: f64| bar.at(t - late, Some(2.0)) };
        let old = clip_of(bars(0.0), 48_000, 20.0, 4.0);
        let found = offset_of(&old, &clip_of(bars(0.04), 48_000, 16.5, 11.0)).unwrap();
        assert!((found - 0.04).abs() < 0.001, "{found}");
        match offset_of(&old, &clip_of(bars(1.2), 48_000, 16.5, 11.0)) {
            Ok(found) => assert!((found - 1.2).abs() < 0.001, "{found}"),
            Err(why) => assert_eq!(why, Unsure::Here("its music repeats there")),
        }
    }

    /// A sample that isn't a number makes a score that isn't one: no match there, and the
    /// rest still lines up.
    #[test]
    fn what_isnt_a_number_is_no_match() {
        let (old, mut new) = both(20.0, 0.4, 1.0, 48_000);
        new.samples[100] = f32::NAN;
        let found = offset_of(&old, &new).unwrap();
        assert!((found - 0.4).abs() < 0.001, "{found}");
        assert_eq!(alike(&[f32::NAN, 1.0, 2.0], &[1.0, 2.0, 3.0]), 0.0);
        let (mut old, new) = both(20.0, 0.4, 1.0, 48_000);
        old.samples[100] = f32::NAN;
        assert!(matches!(offset_of(&old, &new), Err(Unsure::Never(_))));
        old.samples.iter_mut().for_each(|s| *s = f32::NAN);
        assert!(matches!(offset_of(&old, &new), Err(Unsure::Never(_))));
    }

    /// What plays as Opus is read through a seek, which lands on the very sample playing
    /// from the start would: it lines up with what's heard, played from the start or
    /// sought, to the sample.
    #[test]
    fn opus_is_read_where_it_was_heard() {
        let webm = include_bytes!("../../testdata/opus-chirp.webm").to_vec();
        let decoder = || stream::decoder(Shared::from_bytes(webm.clone(), 2_010, None), true).unwrap();
        let mono = |d: stream::TrackDecoder| d.collect::<Vec<f32>>().as_chunks::<2>().0.iter().map(|f| (f[0] + f[1]) / 2.0).collect::<Vec<f32>>();
        let at = Duration::from_millis(1_000);
        let read = clip(decoder(), at, Duration::from_millis(500)).unwrap();
        // How many samples `heard` (from `from`) is off from what was read.
        let lag = |heard: &[f32], from: usize| {
            let err = |lag: i64| read.samples.iter().zip(&heard[(from as i64 + lag) as usize..]).map(|(a, b)| ((a - b) as f64).powi(2)).sum::<f64>();
            (-96i64..=96).min_by(|&a, &b| err(a).total_cmp(&err(b))).unwrap()
        };
        // Never sought.
        assert!(lag(&mono(decoder()), 48_000).abs() <= 48);
        // Sought earlier, and played on to there.
        let mut sought = decoder();
        sought.try_seek(Duration::from_millis(437)).unwrap();
        assert!(lag(&mono(sought), 48_000 - 437 * 48).abs() <= 48);
    }

    #[test]
    fn quiet_repeating_or_other_music_isnt_lined_up() {
        let (old, new) = both(20.0, 0.4, 1.0, 48_000);
        let quiet = Clip { samples: old.samples.iter().map(|s| s * 0.002).collect(), ..old };
        assert_eq!(offset_of(&quiet, &new), Err(Unsure::Here("it's quiet there")));
        let held = clip_of(|t| (std::f64::consts::TAU * 440.0 * t).sin() as f32 * 0.4, 48_000, 20.0, 4.0);
        let held_too = clip_of(|t| (std::f64::consts::TAU * 440.0 * t).sin() as f32 * 0.4, 48_000, 16.5, 11.0);
        assert_eq!(offset_of(&held, &held_too), Err(Unsure::Here("its loudness doesn't change there")));
        // A bar over and over: half a second, as far from the spot as from the next.
        let bar = Tune::new(3, 1.0);
        let bars = |late: f64| { let bar = &bar; move |t: f64| bar.at(t - late, Some(0.5)) };
        let (old, new) = (clip_of(bars(0.0), 48_000, 20.0, 4.0), clip_of(bars(0.3), 48_000, 16.5, 11.0));
        assert_eq!(offset_of(&old, &new), Err(Unsure::Here("its music repeats there")));
        // Another tune, and noise.
        let (one, two) = (Tune::new(1, 60.0), Tune::new(2, 60.0));
        let other = clip_of(|t| two.at(t, None), 48_000, 16.5, 11.0);
        let old = clip_of(|t| one.at(t, None), 48_000, 20.0, 4.0);
        assert!(matches!(offset_of(&old, &other), Err(Unsure::Never(_))));
        let mut rng = 7u64;
        let noise = Clip { samples: (0..11 * 48_000).map(|_| { rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1); ((rng >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 0.6 }).collect(), rate: 48_000, start: 16.5 };
        assert!(matches!(offset_of(&old, &noise), Err(Unsure::Never(_))));
    }
}
