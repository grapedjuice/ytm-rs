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

use realfft::RealFftPlanner;

/// The slowest and fastest tempos looked for, in beats a minute. A song at half or double
/// one of them is found at the other.
const MIN_BPM: f64 = 70.0;
const MAX_BPM: f64 = 180.0;
/// The analysis frame, and how far apart its frames start (so about 86 a second at 44.1 kHz).
const FRAME: usize = 1024;
const HOP: usize = 512;
/// Only what's below this (Hz) is looked at: drums and bass say where the beat is, cymbals
/// and hiss say little more.
const TOP_HZ: f64 = 6000.0;
/// How long the envelope's running average is, in seconds: what rises above it is an onset.
const TREND_SECS: f64 = 0.4;
/// An onset shows up in the envelope a little after it happens: its frame is centered
/// later, and the log-compressed flux peaks once the sound fills the window. In seconds.
const ONSET_LAG: f64 = 0.010;
/// The least stretch of a song worth looking at, in seconds: a dozen beats or so.
pub const MIN_SECS: f64 = 6.0;
/// The comb's best phase must score this many times the average phase for the song to count
/// as keeping time. Measured on synthetic audio: noise alone gets up to about 2.3 (the best
/// of thousands of tempos and phases always beats the average), a drum pattern 25 to 30,
/// and one under a noise bed half its own loudness still about 9.
pub const MIN_STRENGTH: f32 = 4.0;
/// A beat this strong is trusted too, if it agrees with the other song's clear one (its
/// tempo within `MAX_NUDGE` of it). On synthetic audio the tempo and beats stay right down
/// to about 2.8 and go wrong below about 2.1, where noise alone reaches 2.3; a wrong
/// guess that is also weak and also lands within a few percent of the other song's tempo
/// is rare.
pub const AGREEING_STRENGTH: f32 = 2.8;
/// How far from one song's tempo the other's can be brought, as a ratio: further than this
/// the stretch is heard.
pub const MAX_NUDGE: f64 = 0.08;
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
        self.clear() || (self.strength >= AGREEING_STRENGTH && other.clear() && (self.period / other.period - 1.0).abs() <= MAX_NUDGE)
    }

    /// The song keeps time clearly enough to line up with.
    pub fn clear(&self) -> bool {
        self.strength >= MIN_STRENGTH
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
    let env = onset_envelope(mono, rate)?;
    let fps = rate as f64 / HOP as f64;
    let (lo, hi) = ((fps * 60.0 / MAX_BPM).floor() as usize, (fps * 60.0 / MIN_BPM).ceil() as usize);
    if env.len() < hi * 3 {
        return None;
    }
    let energy: f32 = env.iter().map(|e| e * e).sum();
    if energy <= 1e-9 {
        return None;
    }
    let repeats = |lag: usize| env.iter().zip(&env[lag..]).map(|(a, b)| a * b).sum::<f32>() / energy;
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
/// spectral flux over log-compressed bands), less its running average. Frame `i` is
/// centered `i × HOP + FRAME / 2` samples in.
fn onset_envelope(mono: &[f32], rate: u32) -> Option<Vec<f32>> {
    if mono.len() < FRAME * 8 {
        return None;
    }
    let bins = ((TOP_HZ * FRAME as f64 / rate as f64) as usize).clamp(8, FRAME / 2);
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FRAME);
    let mut input = fft.make_input_vec();
    let mut spectrum = fft.make_output_vec();
    let window: Vec<f32> = (0..FRAME).map(|i| (0.5 - 0.5 * (TAU * i as f64 / FRAME as f64).cos()) as f32).collect();
    let mut before = vec![0.0f32; bins];
    let mut flux = Vec::with_capacity(mono.len() / HOP);
    for (n, start) in (0..=mono.len() - FRAME).step_by(HOP).enumerate() {
        for ((x, w), s) in input.iter_mut().zip(&window).zip(&mono[start..start + FRAME]) {
            *x = s * w;
        }
        fft.process(&mut input, &mut spectrum).ok()?;
        let mut sum = 0.0;
        for (b, c) in before.iter_mut().zip(&spectrum[..bins]) {
            let level = (1.0 + 1000.0 * c.norm() / FRAME as f32).ln();
            sum += (level - *b).max(0.0);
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

/// How to bring the next song in under the playing one: `skip` seconds of its start dropped,
/// so its beat lands on one of the playing song's, and played at `nudge` times the listener's
/// speed to keep it there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub skip: f64,
    pub nudge: f32,
    /// How long a beat is, in real time at the speed it's playing: what the fade is cut to.
    pub beat: f64,
}

/// The incoming song `next`, read up to `next_pos` seconds in, under `out` (playing at
/// `out_pos`, at `speed`). None unless both keep time clearly and their tempos are close
/// enough to match without the stretch showing.
pub fn plan(out: &Grid, out_pos: f64, speed: f32, next: &Grid, next_pos: f64) -> Option<Plan> {
    if !out.trusted(next) || !next.trusted(out) {
        return None;
    }
    let nudge = next.period / out.period;
    if (nudge - 1.0).abs() > MAX_NUDGE {
        return None;
    }
    let speed = speed as f64;
    // Real seconds until the playing song's next beat.
    let until = (out.next_beat(out_pos + MIN_LEAD * speed) - out_pos) / speed;
    // The incoming song plays `speed × nudge` times faster than it was recorded: its first
    // beat after the skip must come `until` from now, which it does when what's between
    // where it starts and its beat is `until` of its time, a beat of it more or less.
    let rate = speed * nudge;
    let skip = (next.anchor - next_pos - until * rate).rem_euclid(next.period);
    Some(Plan { skip, nudge: nudge as f32, beat: out.period / speed })
}

/// A crossfade of `len_ms` cut down to whole bars (four beats of `beat_ms`), or beats where it
/// is shorter than a bar, so it ends where a beat does. Left as it is if that's under a beat.
pub fn snap(len_ms: u32, beat_ms: f64) -> u32 {
    let len = len_ms as f64;
    let bar = beat_ms * 4.0;
    let unit = if len >= bar { bar } else { beat_ms };
    let n = (len / unit).floor();
    if n < 1.0 { len_ms } else { (n * unit).round() as u32 }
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

    #[test]
    fn steady_noise_has_no_beat() {
        for seed in [7, 99, 1000, 1077, 1154, 1231, 1308, 1385] {
            assert_eq!(analyze(&noise(seed, RATE as usize * 12, 0.3), RATE), None, "seed {seed}");
        }
        assert_eq!(analyze(&noise(1, 1000, 0.3), RATE), None);
        assert_eq!(analyze(&vec![0.0; RATE as usize * 12], RATE), None);
    }

    #[test]
    fn a_beat_under_a_noisy_mix_is_still_found() {
        // Noise half as loud as the drum's own peaks.
        let mut mix = clicks(120.0, 0.13, 12.0);
        for (s, n) in mix.iter_mut().zip(noise(7, RATE as usize * 12, 0.4)) {
            *s += n;
        }
        let grid = analyze(&mix, RATE).expect("the beat is lost under the noise");
        assert!((grid.bpm() - 120.0).abs() < 1.2, "found {} BPM", grid.bpm());
        assert!(apart(grid.anchor, 0.13, grid.period) < 0.02);
    }

    fn grid(anchor: f64, period: f64) -> Grid {
        Grid { anchor, period, strength: 5.0 }
    }

    /// Real seconds from the start until the incoming song's first beat, once `plan` has
    /// skipped into it.
    fn first_beat(plan: &Plan, next: &Grid, next_pos: f64, speed: f32) -> f64 {
        let at = next_pos + plan.skip;
        (next.next_beat(at) - at) / (speed as f64 * plan.nudge as f64)
    }

    #[test]
    fn the_next_song_lands_on_the_playing_songs_beat() {
        for speed in [1.0f32, 1.25, 0.8] {
            let (out, next) = (grid(0.2, 0.5), grid(0.13, 0.52));
            let out_pos = 31.337;
            let plan = plan(&out, out_pos, speed, &next, 0.4).unwrap();
            assert!((plan.nudge - 1.04).abs() < 1e-6);
            assert!(plan.skip >= 0.0 && plan.skip < next.period);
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
        assert!(plan(&out, 10.0, 1.0, &grid(0.0, 0.5 * 0.9), 0.0).is_none());
        assert!(plan(&out, 10.0, 1.0, &grid(0.0, 0.5 * 1.05), 0.0).is_some());
        let weak = Grid { strength: 1.2, ..grid(0.0, 0.5) };
        assert!(plan(&out, 10.0, 1.0, &weak, 0.0).is_none());
        assert!(plan(&weak, 10.0, 1.0, &out, 0.0).is_none());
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
        // Drums under noise 0.65 as loud as their peaks: strength about 3.2, between what
        // `clear` asks and what noise reaches, and the tempo and beats are still right.
        let mut mix = clicks(125.0, 0.05, 12.0);
        for (s, n) in mix.iter_mut().zip(noise(7, RATE as usize * 12, 0.65)) {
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
        let overlap = snap(12_000, plan.beat * 1000.0);
        assert!((11_500..=12_000).contains(&overlap), "{overlap}");
        let bars = overlap as f64 / (plan.beat * 4000.0);
        assert!((bars - 6.0).abs() < 0.01, "{bars} bars");
    }

    #[test]
    fn a_fade_ends_on_a_bar_or_a_beat() {
        // 120 BPM: 500 ms beats, 2000 ms bars.
        assert_eq!(snap(5000, 500.0), 4000);
        assert_eq!(snap(12_000, 500.0), 12_000);
        assert_eq!(snap(1700, 500.0), 1500);
        // Under a beat: as it was.
        assert_eq!(snap(300, 500.0), 300);
    }
}
