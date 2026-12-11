//! Beats, for Automix: how fast a song keeps time and where its beats fall, worked out from
//! a stretch of its audio, and how to bring one song in under another on the beat.
//!
//! The audio becomes an onset envelope (how much each short slice of it has more sound,
//! band by band, than the one before), whose rhythm shows in its autocorrelation: the lag
//! at which it best repeats is the beat. That is then refined by laying a comb of beats
//! over the envelope at nearby tempos and phases and keeping the one that lands on the most
//! onsets. How much better that comb does than the average phase says how clearly the song
//! keeps time (`Grid::strength`): music without a pulse, or with a pulse too weak to hear
//! through everything else, is left alone.

use std::f64::consts::TAU;
use std::sync::atomic::Ordering;

use realfft::RealFftPlanner;

/// The slowest and fastest tempos looked for, in beats a minute. A song at half or double
/// one of them is found at the other.
const MIN_BPM: f64 = 70.0;
const MAX_BPM: f64 = 180.0;
/// The analysis frame, and how far apart its frames start (so about 86 a second at 44.1 kHz).
const FRAME: usize = 1024;
const HOP: usize = 512;
/// The bands (Hz) the onsets are found in, and what each counts for. Summed bin by bin, the
/// hundred-odd bins of voice, hi-hats and guitar would outvote the three or so of the kick
/// drum that keeps the beat; as bands, each has a say, the kick's twice. Above 6 kHz, cymbals
/// and hiss say little more. (Bin 0, the DC, is left out.)
const BANDS: [(f64, f64, f32); 4] = [(40.0, 130.0, 2.0), (130.0, 350.0, 1.0), (350.0, 1200.0, 1.0), (1200.0, 6000.0, 1.0)];
/// How long the envelope's running average is, in seconds: what rises above it is an onset.
const TREND_SECS: f64 = 0.4;
/// An onset shows up in the envelope a little after it happens: its frame is centered
/// later, and the log-compressed flux peaks once the sound fills the window. In seconds.
const ONSET_LAG: f64 = 0.010;
/// The least stretch of a song worth looking at, in seconds: a dozen beats or so.
pub const MIN_SECS: f64 = 6.0;
/// The comb's best phase must score this many times the average phase for the song to count
/// as keeping time. Measured on synthetic audio: noise alone gets up to about 1.9 (the best
/// of thousands of tempos and phases always beats the average), a pop groove (kick, hi-hats,
/// off-beat synth) 9 to 22, and one deep under noise still 4 or so.
pub const MIN_STRENGTH: f32 = 4.0;
/// A beat this strong is trusted too, if it agrees with the other song's clear one (its
/// tempo within `MAX_NUDGE` of it, or half or twice that). On synthetic audio the tempo and
/// beats stayed right down to about 2.6 and went wrong at about 2.0, where noise alone
/// reaches 1.9; a wrong guess that is also weak and also lands within a few percent of the
/// other song's tempo is rare.
pub const AGREEING_STRENGTH: f32 = 2.8;
/// How far from one song's tempo the other's can be brought, as a ratio: further than this
/// the stretch is heard.
pub const MAX_NUDGE: f64 = 0.08;

/// How strict Automix is about one thing, as the listener chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Strict,
    Balanced,
    Loose,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Strict, Level::Balanced, Level::Loose];

    pub fn from_index(i: u8) -> Self {
        Self::ALL.get(i as usize).copied().unwrap_or(Level::Balanced)
    }

    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|l| *l == self).unwrap_or(1) as u8
    }

    /// The tempo gap this allows between two songs.
    pub fn gap(self) -> f64 {
        match self {
            Level::Strict => MAX_NUDGE,
            Level::Balanced => 0.15,
            Level::Loose => 0.25,
        }
    }

    /// What the beat strengths needed are multiplied by.
    fn clarity(self) -> f32 {
        match self {
            Level::Strict => 1.25,
            Level::Balanced => 1.0,
            Level::Loose => 0.75,
        }
    }
}

static GAP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
static CLARITY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

pub fn set_gap(l: Level) {
    GAP.store(l.index(), Ordering::Relaxed);
}

pub fn set_clarity(l: Level) {
    CLARITY.store(l.index(), Ordering::Relaxed);
}

/// How far apart two songs' tempos may be: `MAX_NUDGE` unless the listener chose looser.
/// Always mix (the listener's choice): no song is too far apart in tempo or too unclear in
/// its beat to mix, and a mix by the lyrics with no clean hand-over is made anyway.
static ALWAYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_always(on: bool) {
    ALWAYS.store(on, Ordering::Relaxed);
}

pub fn always() -> bool {
    ALWAYS.load(Ordering::Relaxed)
}

pub fn max_nudge() -> f64 {
    // Folded to within an octave, songs are at most √2 apart: any gap is mixed.
    if always() { 0.5 } else { Level::from_index(GAP.load(Ordering::Relaxed)).gap() }
}

/// `MIN_STRENGTH` and `AGREEING_STRENGTH`, as strict or loose as the listener chose.
pub fn min_strength() -> f32 {
    if always() { 0.0 } else { MIN_STRENGTH * Level::from_index(CLARITY.load(Ordering::Relaxed)).clarity() }
}

pub fn agreeing_strength() -> f32 {
    if always() { 0.0 } else { AGREEING_STRENGTH * Level::from_index(CLARITY.load(Ordering::Relaxed)).clarity() }
}
/// The incoming song's first samples take this long to be heard, in seconds: the beat it
/// lands on is no sooner than that.
const MIN_LEAD: f64 = 0.02;

/// Where a song's beats fall: one at `anchor + k × period` for every whole `k`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// Seconds into the song.
    pub anchor: f64,
    /// Seconds from one beat to the next, in the song's own time.
    pub period: f64,
    /// How clearly the song keeps time: 1 is as much as noise, music with a pulse is well past 2.
    pub strength: f32,
}

impl Grid {
    pub fn bpm(&self) -> f64 {
        60.0 / self.period
    }

    /// The first beat at or after `t` (seconds into the song).
    pub fn next_beat(&self, t: f64) -> f64 {
        self.anchor + ((t - self.anchor) / self.period).ceil() * self.period
    }

    /// The song keeps time clearly enough to line up with, or fairly clearly and in step
    /// with `other`, which keeps time clearly: two songs agreeing is evidence a weak beat
    /// is the real one.
    pub fn trusted(&self, other: &Grid) -> bool {
        self.clear() || (self.strength >= agreeing_strength() && other.clear() && (fold(self.period / other.period) - 1.0).abs() <= max_nudge())
    }

    /// The song keeps time clearly enough to line up with.
    pub fn clear(&self) -> bool {
        self.strength >= min_strength()
    }
}

/// Finds the beats in `mono`, a song's samples from some point on (`rate` Hz), with the
/// grid's anchor counted from that point. None where there's too little of it, or no beat
/// stands out.
#[cfg(test)]
fn analyze(mono: &[f32], rate: u32) -> Option<Grid> {
    measure(mono, rate).filter(Grid::clear)
}

/// The best fit for beats in `mono`, however weak: `Grid::clear` says whether to trust it.
/// None where there's too little of it to say anything.
pub fn measure(mono: &[f32], rate: u32) -> Option<Grid> {
    grid_of(soften(&onset_envelope(mono, rate)?), rate)
}

/// The best fit for beats in an onset envelope (frames `HOP` apart at `rate`).
fn grid_of(env: Vec<f32>, rate: u32) -> Option<Grid> {
    let fps = rate as f64 / HOP as f64;
    let (lo, hi) = ((fps * 60.0 / MAX_BPM).floor() as usize, (fps * 60.0 / MIN_BPM).ceil() as usize);
    if env.len() < hi * 3 {
        return None;
    }
    let energy: f32 = env.iter().map(|e| e * e).sum();
    if energy <= 1e-9 {
        return None;
    }
    // Per pair of frames it was taken over: a longer lag has fewer, which would favor fast
    // tempos (short lags) by as much as one part in ten.
    let n = env.len() as f32;
    let repeats = |lag: usize| env.iter().zip(&env[lag..]).map(|(a, b)| a * b).sum::<f32>() / energy * n / (n - lag as f32);
    // Between two tempos that repeat about as well (a beat and its double), the usual one.
    let prior = |lag: usize| {
        let bpm = 60.0 * fps / lag as f64;
        (-0.5 * ((bpm / 120.0).log2() / 0.7).powi(2)).exp() as f32
    };
    let lag = (lo..=hi).max_by(|&a, &b| (repeats(a) * prior(a)).total_cmp(&(repeats(b) * prior(b))))?;

    let mut best: Option<(f32, f64, f64, f32)> = None;
    for step in -15..=15 {
        let period = lag as f64 * (1.0 + step as f64 * 0.002);
        let (score, phase, average) = comb(&env, period);
        if average > 0.0 && best.is_none_or(|b| score > b.0) {
            best = Some((score, period, phase, score / average));
        }
    }
    let (_, period, phase, strength) = best?;
    let centered = (phase * HOP as f64 + FRAME as f64 / 2.0) / rate as f64;
    let period = period * HOP as f64 / rate as f64;
    Some(Grid { anchor: (centered - ONSET_LAG).rem_euclid(period), period, strength })
}

/// How much each frame of `mono` has more sound than the one before (half-wave rectified
/// flux of the log-compressed `BANDS`), less its running average. Frame `i` is centered
/// `i × HOP + FRAME / 2` samples in.
fn onset_envelope(mono: &[f32], rate: u32) -> Option<Vec<f32>> {
    if mono.len() < FRAME * 8 {
        return None;
    }
    let bin = |hz: f64| ((hz * FRAME as f64 / rate as f64).round() as usize).clamp(1, FRAME / 2);
    let bands: Vec<(usize, usize, f32)> = BANDS.iter().map(|&(lo, hi, weight)| (bin(lo), bin(hi).max(bin(lo) + 1), weight)).collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FRAME);
    let mut input = fft.make_input_vec();
    let mut spectrum = fft.make_output_vec();
    let window: Vec<f32> = (0..FRAME).map(|i| (0.5 - 0.5 * (TAU * i as f64 / FRAME as f64).cos()) as f32).collect();
    let mut before = vec![0.0f32; bands.len()];
    let mut flux = Vec::with_capacity(mono.len() / HOP);
    for (n, start) in (0..=mono.len() - FRAME).step_by(HOP).enumerate() {
        for ((x, w), s) in input.iter_mut().zip(&window).zip(&mono[start..start + FRAME]) {
            *x = s * w;
        }
        fft.process(&mut input, &mut spectrum).ok()?;
        let mut sum = 0.0;
        for (b, &(lo, hi, weight)) in before.iter_mut().zip(&bands) {
            let mean = spectrum[lo..hi].iter().map(|c| c.norm()).sum::<f32>() / (hi - lo) as f32;
            let level = (1.0 + 1000.0 * mean / FRAME as f32).ln();
            sum += weight * (level - *b).max(0.0);
            *b = level;
        }
        // The first frame has nothing before it: all of its sound would count as an onset.
        flux.push(if n == 0 { 0.0 } else { sum });
    }
    // Less the running average (prefix sums), so only what stands out of it is left.
    let half = ((rate as f64 / HOP as f64 * TREND_SECS) as usize).max(1);
    let mut sums = vec![0.0f64];
    sums.extend(flux.iter().scan(0.0f64, |acc, &f| {
        *acc += f as f64;
        Some(*acc)
    }));
    Some(
        flux.iter()
            .enumerate()
            .map(|(i, &f)| {
                let (from, to) = (i.saturating_sub(half), (i + half + 1).min(flux.len()));
                let mean = (sums[to] - sums[from]) / (to - from) as f64;
                (f as f64 - mean).max(0.0) as f32
            })
            .collect(),
    )
}

/// `env` spread a frame either way (`[¼, ½, ¼]`): a drummer a few milliseconds early or late,
/// as in music played live, still lands under the comb's teeth. Even, so it moves no peak.
fn soften(env: &[f32]) -> Vec<f32> {
    let at = |i: usize| env[i.min(env.len() - 1)];
    (0..env.len()).map(|i| 0.25 * at(i.saturating_sub(1)) + 0.5 * env[i] + 0.25 * at(i + 1)).collect()
}

/// How well beats every `period` frames (fractional) fit `env`, at the best of the phases
/// tried: that best (the mean of the envelope under its beats), the phase in frames, and the
/// mean over every phase tried.
fn comb(env: &[f32], period: f64) -> (f32, f64, f32) {
    let at = |x: f64| {
        let (i, frac) = (x as usize, x.fract() as f32);
        env[i] * (1.0 - frac) + env.get(i + 1).copied().unwrap_or(0.0) * frac
    };
    let steps = (period * 4.0) as usize;
    let (mut best, mut best_phase, mut total) = (f32::MIN, 0.0, 0.0);
    for s in 0..steps {
        let phase = s as f64 / 4.0;
        let beats = ((env.len() as f64 - 1.0 - phase) / period).floor() as usize + 1;
        let score = (0..beats).map(|k| at(phase + k as f64 * period)).sum::<f32>() / beats as f32;
        total += score;
        if score > best {
            (best, best_phase) = (score, phase);
        }
    }
    (best, best_phase, total / steps as f32)
}

/// A ratio of two songs' beats taken half or twice where that's nearer 1: a song found at
/// double time (its hi-hats counted) or half time still lines up, beat for every other beat.
pub fn fold(ratio: f64) -> f64 {
    [0.5, 1.0, 2.0].into_iter().map(|m| ratio * m).min_by(|a, b| (a - 1.0).abs().total_cmp(&(b - 1.0).abs())).unwrap_or(ratio)
}

/// How to bring the next song in under the playing one: held back `delay` seconds before it
/// starts, so its beat lands on one of the playing song's without any of its start cut, and
/// played at `nudge` times the listener's speed to keep it there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub delay: f64,
    pub nudge: f32,
    /// How long a beat is, in real time at the speed it's playing: what the fade is cut to.
    pub beat: f64,
    /// Real seconds from now until the beat the next song's lands on: where the fade's bars
    /// are counted from, so it ends on a beat.
    pub until: f64,
}

/// The incoming song `next`, to start `next_pos` seconds in, under `out` (playing at
/// `out_pos`, at `speed`). None unless both keep time clearly and their tempos are close
/// enough (or half or twice that) to match without the stretch showing.
pub fn plan(out: &Grid, out_pos: f64, speed: f32, next: &Grid, next_pos: f64) -> Option<Plan> {
    if !out.trusted(next) || !next.trusted(out) {
        return None;
    }
    let nudge = fold(next.period / out.period);
    if (nudge - 1.0).abs() > max_nudge() {
        return None;
    }
    let speed = speed as f64;
    let beat = out.period / speed;
    // Real seconds until the playing song's next beat.
    let until = (out.next_beat(out_pos + MIN_LEAD * speed) - out_pos) / speed;
    // The incoming song plays `speed × nudge` times faster than it was recorded, so its
    // first beat comes this long after it starts; held back by `delay`, that lands on one of
    // the playing song's beats. (Its beats come every beat of the playing song's, or every
    // other, or twice in one: any of them lines up.)
    let lead = (next.next_beat(next_pos) - next_pos) / (speed * nudge);
    let delay = (until - lead).rem_euclid(beat);
    Some(Plan { delay, nudge: nudge as f32, beat, until })
}

/// A crossfade of at most `len_ms` that ends on a beat: the first beat comes `first_ms` in,
/// then whole bars (four beats of `beat_ms`) after it, or beats where not even a bar fits.
/// Left as it is if not even a beat after the first one fits.
pub fn snap(len_ms: u32, beat_ms: f64, first_ms: f64) -> u32 {
    let len = len_ms as f64 - first_ms;
    if len < beat_ms {
        return len_ms;
    }
    let bar = beat_ms * 4.0;
    let unit = if len >= bar { bar } else { beat_ms };
    ((len / unit).floor() * unit + first_ms).round() as u32
}

/// Where in a fade of `len_ms` (its first shared beat `first_ms` in, beats `beat_ms` apart) a
/// DJ would trade the songs' basses: on the first bar, counted from that beat, past the
/// fade's middle, or the first beat where fewer than two bars fit. At least a bar or a beat
/// before its end, for the playing song to fade out over. None where not even two beats fit.
pub fn swap(len_ms: u32, beat_ms: f64, first_ms: f64) -> Option<u32> {
    let room = len_ms as f64 - first_ms;
    let bar = beat_ms * 4.0;
    let unit = if room >= 2.0 * bar { bar } else { beat_ms };
    // (A fade cut to whole bars is rounded to the ms: five bars may come to 4.9999.)
    let units = (room / unit + 0.01).floor();
    (units >= 2.0).then(|| (first_ms + (units / 2.0).ceil() * unit).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;

    /// A drum machine: a burst of noise, dying away in 40 ms, every beat from `offset`, with
    /// a quiet pad under it.
    fn clicks(bpm: f64, offset: f64, secs: f64) -> Vec<f32> {
        let n = (secs * RATE as f64) as usize;
        let mut seed = 12345u32;
        let mut noise = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        };
        let beat = 60.0 / bpm;
        (0..n)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                let since = (t - offset).rem_euclid(beat);
                let hit = if t >= offset { (-since * 120.0).exp() as f32 } else { 0.0 };
                0.8 * hit * noise() + 0.02 * (t * 220.0 * TAU).sin() as f32
            })
            .collect()
    }

    /// Distance between two times on a circle of `period`.
    fn apart(a: f64, b: f64, period: f64) -> f64 {
        let d = (a - b).rem_euclid(period);
        d.min(period - d)
    }

    #[test]
    fn finds_the_tempo_and_where_the_beats_fall() {
        for (bpm, offset) in [(120.0, 0.13), (100.0, 0.31), (87.0, 0.05), (140.0, 0.2)] {
            let grid = analyze(&clicks(bpm, offset, 12.0), RATE).unwrap_or_else(|| panic!("no beat found at {bpm}"));
            assert!((grid.bpm() - bpm).abs() < bpm * 0.01, "{bpm} BPM found as {}", grid.bpm());
            let off = apart(grid.anchor, offset, grid.period);
            assert!(off < 0.02, "{bpm} BPM: beats {off:.3} s off");
            assert!(grid.strength > MIN_STRENGTH);
        }
    }

    fn noise(seed: u32, n: usize, level: f32) -> Vec<f32> {
        let mut seed = seed;
        (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 8) as f32 / (1u32 << 23) as f32 - 1.0) * level
            })
            .collect()
    }

    /// A pop groove: a kick (a falling 55 Hz thump) on every beat from `offset`, hi-hats on
    /// every half beat, and a synth stab (a bright 880 Hz chord) on every off-beat, `stab`
    /// loud: the busy middle and top that would pull a beat finder off the kick.
    fn groove(bpm: f64, offset: f64, secs: f64, stab: f32) -> Vec<f32> {
        let n = (secs * RATE as f64) as usize;
        let hiss = noise(4242, n, 1.0);
        let beat = 60.0 / bpm;
        (0..n)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                if t < offset {
                    return 0.0;
                }
                let since = (t - offset).rem_euclid(beat);
                let half = (t - offset).rem_euclid(beat / 2.0);
                let off = (t - offset - beat / 2.0).rem_euclid(beat);
                let kick = (-since * 30.0).exp() * (TAU * 55.0 * since * (1.0 + 2.0 * (-since * 40.0).exp())).sin();
                let hat = (-half * 300.0).exp() * (hiss[i] as f64 - hiss[i.saturating_sub(1)] as f64);
                let chord = (-off * 18.0).exp() * ((TAU * 880.0 * t).sin() + (TAU * 1108.7 * t).sin() + (TAU * 1318.5 * t).sin()) / 3.0;
                (0.7 * kick + 0.25 * hat + stab as f64 * chord) as f32
            })
            .collect()
    }

    #[test]
    fn steady_noise_has_no_beat() {
        for seed in [7, 99, 1000, 1077, 1154, 1231, 1308, 1385] {
            assert_eq!(analyze(&noise(seed, RATE as usize * 12, 0.3), RATE), None, "seed {seed}");
        }
        assert_eq!(analyze(&noise(1, 1000, 0.3), RATE), None);
        assert_eq!(analyze(&vec![0.0; RATE as usize * 12], RATE), None);
    }

    #[test]
    fn a_busy_groove_is_found_on_its_kick_not_its_off_beats() {
        // Hi-hats on every half beat and a synth stab three times as loud on every off-beat,
        // under a bed of noise: the beat is the kick's, not half a beat off it. (Every bin
        // summed alike found these songs' tempos but put their beats on the off-beats.)
        for (bpm, offset) in [(128.0, 0.21), (96.0, 0.05), (140.0, 0.33)] {
            let mut mix = groove(bpm, offset, 12.0, 3.0);
            for (s, n) in mix.iter_mut().zip(noise(7, RATE as usize * 12, 0.3)) {
                *s += n;
            }
            let grid = analyze(&mix, RATE).unwrap_or_else(|| panic!("no beat found at {bpm}"));
            assert!((grid.bpm() - bpm).abs() < bpm * 0.01, "{bpm} BPM found as {}", grid.bpm());
            let off = apart(grid.anchor, offset, grid.period);
            assert!(off < 0.02, "{bpm} BPM: beats {off:.3} s off");
        }
    }

    fn grid(anchor: f64, period: f64) -> Grid {
        Grid { anchor, period, strength: 5.0 }
    }

    /// Real seconds from now until the incoming song's first beat, held back as `plan` says.
    fn first_beat(plan: &Plan, next: &Grid, next_pos: f64, speed: f32) -> f64 {
        plan.delay + (next.next_beat(next_pos) - next_pos) / (speed as f64 * plan.nudge as f64)
    }

    #[test]
    fn the_next_song_lands_on_the_playing_songs_beat() {
        for speed in [1.0f32, 1.25, 0.8] {
            let (out, next) = (grid(0.2, 0.5), grid(0.13, 0.52));
            let out_pos = 31.337;
            let plan = plan(&out, out_pos, speed, &next, 0.4).unwrap();
            assert!((plan.nudge - 1.04).abs() < 1e-6);
            // Held back less than a beat, and nothing of its start cut.
            assert!(plan.delay >= 0.0 && plan.delay < out.period / speed as f64, "{}", plan.delay);
            // The playing song's beat, in real seconds from now.
            let until = (out.next_beat(out_pos + MIN_LEAD * speed as f64) - out_pos) / speed as f64;
            let got = first_beat(&plan, &next, 0.4, speed);
            // On the beat, or a whole beat of it later.
            assert!(apart(got, until, out.period / speed as f64) < 1e-6, "speed {speed}: {got} vs {until}");
        }
    }

    #[test]
    fn songs_too_far_apart_in_tempo_or_unclear_are_left_alone() {
        let out = grid(0.0, 0.5);
        assert!(plan(&out, 10.0, 1.0, &grid(0.0, 0.5 * 1.2), 0.0).is_none());
        assert!(plan(&out, 10.0, 1.0, &grid(0.0, 0.5 * 0.8), 0.0).is_none());
        assert!(plan(&out, 10.0, 1.0, &grid(0.0, 0.5 * 1.05), 0.0).is_some());
        let weak = Grid { strength: 1.2, ..grid(0.0, 0.5) };
        assert!(plan(&out, 10.0, 1.0, &weak, 0.0).is_none());
        assert!(plan(&weak, 10.0, 1.0, &out, 0.0).is_none());
    }

    #[test]
    fn songs_found_at_half_or_double_time_still_line_up() {
        assert_eq!(fold(1.03), 1.03);
        assert!((fold(0.515) - 1.03).abs() < 1e-12);
        assert!((fold(1.94) - 0.97).abs() < 1e-12);
        // 71 BPM into 69 BPM found at 138 (its hi-hats counted): 2.9% apart, not 49%.
        let slow = grid(0.25, 60.0 / 71.0);
        let doubled = grid(0.1, 60.0 / 138.0);
        let plan = plan(&slow, 200.0, 1.0, &doubled, 0.0).expect("half time should line up");
        assert!((plan.nudge - (2.0 * 71.0 / 138.0) as f32).abs() < 1e-4, "{}", plan.nudge);
        let until = slow.next_beat(200.0 + MIN_LEAD) - 200.0;
        let got = first_beat(&plan, &doubled, 0.0, 1.0);
        assert!(apart(got, until, slow.period) < 1e-6, "{got} vs {until}");
        // And the other way round, with a weak beat beside a clear one.
        let weak = Grid { strength: 3.0, ..grid(0.1, 60.0 / 71.0) };
        assert!(weak.trusted(&grid(0.0, 60.0 / 140.0)));
        assert!(plan_ok(&grid(0.0, 60.0 / 140.0), &weak));
    }

    fn plan_ok(out: &Grid, next: &Grid) -> bool {
        plan(out, 100.0, 1.0, next, 0.0).is_some()
    }

    #[test]
    fn a_fairly_weak_beat_is_trusted_only_beside_a_clear_one_in_step_with_it() {
        let clear = grid(0.2, 60.0 / 125.0);
        // 130 BPM at 3.2 (a real song's first seconds): beside a clear 125 BPM, yes.
        let weak = Grid { strength: 3.2, ..grid(0.1, 60.0 / 130.0) };
        assert!(plan(&clear, 100.0, 1.0, &weak, 0.0).is_some());
        assert!(plan(&weak, 100.0, 1.0, &clear, 0.0).is_some());
        // Not beside another weak one, nor one too far off in tempo, nor if it's weaker still.
        let weak_too = Grid { strength: 3.0, ..grid(0.2, 60.0 / 125.0) };
        assert!(plan(&weak_too, 100.0, 1.0, &weak, 0.0).is_none());
        let far = Grid { strength: 3.2, ..grid(0.1, 60.0 / 100.0) };
        assert!(!far.trusted(&clear));
        let weaker = Grid { strength: 2.5, ..weak };
        assert!(plan(&clear, 100.0, 1.0, &weaker, 0.0).is_none());
    }

    #[test]
    fn a_beat_just_above_the_noise_is_still_placed_right() {
        // A groove deep under noise: strength about 3.4, between what `clear` asks and what
        // noise reaches, and the tempo and beats are still right.
        let mut mix = groove(125.0, 0.05, 12.0, 1.0);
        for (s, n) in mix.iter_mut().zip(noise(7, RATE as usize * 12, 2.2)) {
            *s += n;
        }
        let grid = measure(&mix, RATE).unwrap();
        assert!((AGREEING_STRENGTH..MIN_STRENGTH).contains(&grid.strength), "{}", grid.strength);
        assert!((grid.bpm() - 125.0).abs() < 1.25, "{} BPM", grid.bpm());
        assert!(apart(grid.anchor, 0.05, grid.period) < 0.02);
    }

    #[test]
    fn a_house_track_into_a_pop_track_a_few_percent_faster() {
        // About 124 BPM into about 130: within what the stretch can hide, so the second
        // song slows by under 5% for the overlap, and 12 s of overlap is six bars.
        let (out, next) = (grid(0.3, 60.0 / 124.0), grid(0.1, 60.0 / 130.0));
        let plan = plan(&out, 252.0, 1.0, &next, 0.0).expect("124 into 130 BPM should line up");
        assert!((plan.nudge - 124.0 / 130.0).abs() < 1e-4, "{}", plan.nudge);
        assert!((plan.beat - 60.0 / 124.0).abs() < 1e-9);
        let overlap = snap(12_000, plan.beat * 1000.0, plan.until * 1000.0);
        assert!(overlap <= 12_000, "{overlap}");
        // Whole bars after the first beat: it ends on a beat.
        let bars = (overlap as f64 - plan.until * 1000.0) / (plan.beat * 4000.0);
        assert!((bars - bars.round()).abs() < 0.01 && bars.round() >= 5.0, "{bars} bars");
    }

    #[test]
    fn the_basses_trade_on_a_bar_past_the_middle() {
        // 123 BPM (488 ms beats, 1951 ms bars), the first shared beat 464 ms in, five bars
        // after it: the third bar's start, 6.3 s in, leaving two bars to fade out over.
        let (beat, first) = (60_000.0f64 / 123.0, 464.0f64);
        let len = (first + 5.0 * 4.0 * beat).round() as u32;
        assert_eq!(swap(len, beat, first), Some((first + 3.0 * 4.0 * beat).round() as u32));
        // Four bars: on the third.
        assert_eq!(swap(8000, 500.0, 0.0), Some(4000));
        // Under two bars: on a beat past the middle.
        assert_eq!(swap(3000, 500.0, 0.0), Some(1500));
        assert_eq!(swap(2300, 500.0, 300.0), Some(1300));
        // Not two beats: none.
        assert_eq!(swap(900, 500.0, 0.0), None);
        assert_eq!(swap(1200, 500.0, 300.0), None);
    }

    #[test]
    fn a_fade_ends_on_a_bar_or_a_beat() {
        // 120 BPM: 500 ms beats, 2000 ms bars, the first beat right away.
        assert_eq!(snap(5000, 500.0, 0.0), 4000);
        assert_eq!(snap(12_000, 500.0, 0.0), 12_000);
        assert_eq!(snap(1700, 500.0, 0.0), 1500);
        // Under a beat: as it was.
        assert_eq!(snap(300, 500.0, 0.0), 300);
        // The first beat 300 ms in: bars counted from there, so it ends on a beat too.
        assert_eq!(snap(5000, 500.0, 300.0), 4300);
        assert_eq!(snap(2000, 500.0, 300.0), 1800);
        // Not a beat after the first one fits: as it was.
        assert_eq!(snap(700, 500.0, 300.0), 700);
    }
}
