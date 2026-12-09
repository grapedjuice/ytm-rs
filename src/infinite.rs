//! Endless remixing ("infinite jukebox"): the song keeps playing by jumping between
//! beat-aligned phrases that sound alike, instead of ending.
//!
//! The analysis is beat tracking over a spectral-flux onset envelope, then a chroma and a
//! timbre fingerprint for every beat. Beats at the same place in the bar with close
//! fingerprints are branches to each other. Playback follows the song and takes a branch
//! at a beat boundary with an equal-power crossfade, so a jump sounds like the song went
//! on rather than cut. The source never ends.
//!
//! It is self-contained DSP on the dependencies the app already has (`realfft`, `rubato`,
//! `rodio`), and the analysis is cached by video id. Long tracks (mixes, podcasts) are
//! left alone: their whole PCM would be too big to keep in memory.

use std::num::NonZero;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use realfft::RealFftPlanner;
use realfft::num_complex::Complex;
use serde::{Deserialize, Serialize};

use crate::stream::Shared;

/// Tracks longer than this keep playing normally: their PCM in memory would be too big.
pub const MAX_MS: u64 = 12 * 60 * 1000;

/// What the analysis reads at: fine enough for beats and chroma, small enough to hold.
const ANALYSIS_RATE: u32 = 22_050;
/// The STFT window and hop for the onset envelope and the beat fingerprints.
const N: usize = 2048;
const HOP: usize = 512;
/// Bumped when what an analysis holds changes, so old cache entries read as misses.
const VERSION: u32 = 1;
/// A branch goes to a beat at least this far away, so a jump isn't a stutter.
const MIN_BEATS: usize = 8;
/// How much of a branch sounds like the one it leaves to take it.
const MIN_SIM: f32 = 0.45;
/// How often a beat with a branch takes one, out of 100.
const JUMP_CHANCE: u64 = 35;
/// The crossfade at a jump.
const FADE_MS: u32 = 80;
/// The most beats an analysis keeps, so a long song stays bounded.
const MAX_BEATS: usize = 4000;

/// A song's analysis: its tempo, and every beat's place and fingerprint.
#[derive(Clone, Serialize, Deserialize)]
pub struct Analysis {
    version: u32,
    duration_ms: u64,
    bpm: f32,
    beats: Vec<Beat>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Beat {
    ms: u64,
    /// 0 is the downbeat.
    bar: u8,
    chroma: [f32; 12],
    timbre: [f32; 13],
}

/// A song decoded for remixing: mono PCM at `rate`, what the analysis found, and where
/// each beat may jump. The table is built with the analysis, off the UI thread.
pub struct RemixData {
    pub analysis: Arc<Analysis>,
    /// Mono samples, at `rate`.
    pub pcm: Arc<[i16]>,
    pub rate: u32,
    jumps: Arc<[Option<u32>]>,
}

/// The analysis kept between runs, one JSON file per song in `remix_cache/`.
#[derive(Clone)]
pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn file(&self, video_id: &str) -> Option<PathBuf> {
        // A video id is letters, digits, `-` and `_`: anything else never names a file.
        let safe = !video_id.is_empty() && video_id.len() <= 32 && video_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        safe.then(|| self.dir.join(format!("{video_id}.json")))
    }

    /// The kept analysis, unless there is none or it's from another version. Blocking IO:
    /// call from `spawn_blocking`.
    fn load(&self, video_id: &str) -> Option<Analysis> {
        let path = self.file(video_id)?;
        let bytes = std::fs::read(&path).ok()?;
        let analysis: Analysis = serde_json::from_slice(&bytes).ok()?;
        if analysis.version != VERSION {
            log::debug!("remix cache: {video_id} is version {}, dropped", analysis.version);
            let _ = std::fs::remove_file(&path);
            return None;
        }
        Some(analysis)
    }

    /// Keep `analysis`. Blocking IO: call from `spawn_blocking`.
    fn store(&self, video_id: &str, analysis: &Analysis) {
        let Some(path) = self.file(video_id) else { return };
        let Ok(bytes) = serde_json::to_vec(analysis) else { return };
        let result = std::fs::create_dir_all(&self.dir).and_then(|_| {
            // Written whole beside it and moved in, so a crash leaves no half an entry.
            let tmp = path.with_extension(format!("{}.{}.tmp", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
            std::fs::write(&tmp, &bytes)?;
            std::fs::rename(&tmp, &path).inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })
        });
        match result {
            Ok(()) => log::debug!("remix cache: wrote {video_id} ({} beats, {} bytes)", analysis.beats.len(), bytes.len()),
            Err(e) => log::warn!("remix cache: couldn't write {video_id}: {e}"),
        }
    }
}

/// Decode `shared` and analyze it, or use the kept analysis. Blocking: call from
/// `spawn_blocking`.
pub fn build(shared: Arc<Shared>, cache: &Cache, video_id: &str) -> Result<RemixData> {
    if shared.duration_ms > MAX_MS {
        bail!("too long");
    }
    let (pcm, rate) = decode(&shared)?;
    let duration_ms = if shared.duration_ms > 0 { shared.duration_ms } else { pcm.len() as u64 * 1000 / rate.max(1) as u64 };
    if duration_ms > MAX_MS {
        bail!("too long");
    }
    let analysis = match cache.load(video_id) {
        Some(a) if a.duration_ms.abs_diff(duration_ms) <= 1000 => a,
        _ => {
            let a = analyze(&pcm, rate, duration_ms)?;
            cache.store(video_id, &a);
            a
        }
    };
    let jumps = jump_table(&analysis.beats);
    Ok(RemixData { analysis: Arc::new(analysis), pcm: Arc::from(pcm), rate, jumps: Arc::from(jumps) })
}

/// The song as mono PCM, at the stream's own rate.
fn decode(shared: &Arc<Shared>) -> Result<(Vec<i16>, u32)> {
    let decoder = crate::stream::decoder(shared.clone(), true)?;
    let channels = rodio::Source::channels(&decoder).get() as usize;
    let rate = rodio::Source::sample_rate(&decoder).get();
    let expect = (shared.duration_ms as usize).saturating_mul(rate as usize) / 1000;
    let max_samples = (MAX_MS as usize).saturating_mul(rate as usize) / 1000;
    let capacity = if expect < 1 { 1 } else { expect.min(max_samples) };
    let mut out = Vec::with_capacity(capacity);
    let mut acc = 0.0f32;
    let mut n = 0usize;
    for sample in decoder {
        acc += sample;
        n += 1;
        if n == channels.max(1) {
            out.push(((acc / channels.max(1) as f32).clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
            acc = 0.0;
            n = 0;
            if out.len() > max_samples {
                bail!("too long");
            }
        }
    }
    Ok((out, rate))
}

/// Mono at the analysis rate, for the DSP.
fn to_analysis(pcm: &[i16], rate: u32) -> Vec<f32> {
    let mono: Vec<f32> = pcm.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
    if rate == ANALYSIS_RATE || mono.is_empty() {
        return mono;
    }
    resample(&mono, rate, ANALYSIS_RATE)
}

/// Band-limited resampling with `rubato`, with a plain resampler if that fails.
fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    use rubato::Resampler;
    let resampled = rubato::Fft::<f32>::new(from as usize, to as usize, 1024, 1, rubato::FixedSync::Both)
        .map_err(|e| e.to_string())
        .and_then(|mut fft| {
            let input = rubato::audioadapter_buffers::direct::InterleavedSlice::new(samples, 1, samples.len()).map_err(|e| e.to_string())?;
            fft.process_all(&input, samples.len(), None).map(|out| out.take_data()).map_err(|e| e.to_string())
        });
    match resampled {
        Ok(v) => v,
        Err(e) => {
            log::warn!("remix: resampling {from} Hz to {to} Hz: {e}");
            let src = rodio::buffer::SamplesBuffer::new(NonZero::<u16>::MIN, NonZero::new(from.max(1)).expect("a sample rate is nonzero"), samples.to_vec());
            rodio::source::UniformSourceIterator::new(src, NonZero::<u16>::MIN, NonZero::new(to.max(1)).expect("a sample rate is nonzero")).collect()
        }
    }
}

/// An STFT with the window and buffers the plan made once.
struct Analyzer {
    fft: Arc<dyn realfft::RealToComplex<f32>>,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    window: Vec<f32>,
}

impl Analyzer {
    fn new() -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(N);
        let window: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N - 1) as f32).cos()).collect();
        Self { fft: fft.clone(), input: vec![0.0; N], output: vec![Complex::new(0.0, 0.0); N / 2 + 1], scratch: fft.make_scratch_vec(), window }
    }

    fn bins(&self) -> usize {
        N / 2 + 1
    }

    /// Add this frame's magnitudes to `out`.
    fn mag_add(&mut self, samples: &[f32], start: usize, out: &mut [f32]) {
        for (i, w) in self.window.iter().enumerate() {
            let s = start + i;
            self.input[i] = if s < samples.len() { samples[s] * w } else { 0.0 };
        }
        self.fft.process_with_scratch(&mut self.input, &mut self.output, &mut self.scratch).expect("the buffers are the plan's own");
        for (o, c) in out.iter_mut().zip(&self.output) {
            *o += (c.re * c.re + c.im * c.im).sqrt();
        }
    }
}

/// A spectral-flux onset envelope, standardized so peaks stand out from the rest.
fn onset_envelope(mono: &[f32]) -> Vec<f32> {
    let mut a = Analyzer::new();
    let bins = a.bins();
    let mut prev = vec![0.0; bins];
    let mut cur = vec![0.0; bins];
    let mut env = Vec::with_capacity(mono.len() / HOP + 1);
    for start in (0..mono.len()).step_by(HOP) {
        cur.fill(0.0);
        a.mag_add(mono, start, &mut cur);
        let flux: f32 = cur.iter().zip(&prev).map(|(c, p)| (c - p).max(0.0)).sum();
        env.push(flux);
        std::mem::swap(&mut prev, &mut cur);
    }
    standardize(&mut env);
    env
}

fn standardize(v: &mut [f32]) {
    if v.is_empty() {
        return;
    }
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / v.len() as f32;
    let std = var.sqrt();
    if std <= 1e-6 {
        v.fill(0.0);
        return;
    }
    for x in v {
        *x = ((*x - mean) / std).max(0.0);
    }
}

/// The tempo the onset envelope repeats at, from 70 to 180 BPM.
fn tempo(env: &[f32], hop_sec: f32) -> Option<f32> {
    let min_lag = ((60.0 / 180.0) / hop_sec).round().max(1.0) as usize;
    let max_lag = ((60.0 / 70.0) / hop_sec).round().max(min_lag as f32) as usize;
    if env.len() <= max_lag + 1 {
        return None;
    }
    let mut best = (f32::NEG_INFINITY, 0usize);
    for lag in min_lag..=max_lag {
        let mut dot = 0.0f32;
        let mut e1 = 0.0f32;
        let mut e2 = 0.0f32;
        for i in lag..env.len() {
            dot += env[i] * env[i - lag];
            e1 += env[i] * env[i];
            e2 += env[i - lag] * env[i - lag];
        }
        let score = dot / (e1.sqrt() * e2.sqrt()).max(1e-6);
        if score > best.0 {
            best = (score, lag);
        }
    }
    // Noise, or a song with no pulse: the envelope doesn't repeat.
    if best.0 < 0.2 {
        return None;
    }
    let mut bpm = 60.0 / (best.1 as f32 * hop_sec);
    while bpm < 70.0 {
        bpm *= 2.0;
    }
    while bpm > 180.0 {
        bpm /= 2.0;
    }
    Some(bpm)
}

/// Track beats at `bpm` with a dynamic program that rewards strong onsets on the grid and
/// penalizes drifting from the tempo.
fn track_beats(env: &[f32], bpm: f32, hop_sec: f32) -> Vec<usize> {
    let period = ((60.0 / bpm) / hop_sec).round().max(1.0) as isize;
    let tol = (period as f32 * 0.12).round().max(1.0) as isize;
    let n = env.len();
    let mut score = vec![0.0f32; n];
    let mut prev = vec![None; n];
    for t in 0..n {
        let mut best = 0.0f32;
        let mut best_p = None;
        let lo = (t as isize - period - tol).max(0) as usize;
        let hi = (t as isize - period + tol).clamp(0, t.saturating_sub(1) as isize) as usize;
        for (p, &sp) in score.iter().enumerate().take(hi + 1).skip(lo) {
            let dev = (t as isize - p as isize - period).abs() as f32 / period as f32;
            let s = sp - 8.0 * dev * dev;
            if s > best {
                best = s;
                best_p = Some(p);
            }
        }
        // What the beats so far are worth, plus this frame's onset: a chain beats a fresh
        // start, which is how the backtrack gets a run of beats rather than one.
        score[t] = env[t] + best;
        prev[t] = best_p;
    }
    let mut end = 0;
    for (i, &s) in score.iter().enumerate() {
        if s > score[end] {
            end = i;
        }
    }
    let mut beats = Vec::new();
    let mut at = Some(end);
    while let Some(i) = at {
        beats.push(i);
        at = prev[i];
    }
    beats.reverse();
    beats.truncate(MAX_BEATS);
    beats
}

/// The chroma, the timbre and the low-frequency energy around a beat.
fn features(a: &mut Analyzer, mono: &[f32], frame: usize) -> ([f32; 12], [f32; 13], f32) {
    let mut spec = vec![0.0; a.bins()];
    let mut count = 0u32;
    for off in [-1isize, 0, 1, 2] {
        let f = frame as isize + off;
        if f < 0 {
            continue;
        }
        let start = f as usize * HOP;
        if start + N > mono.len() {
            continue;
        }
        a.mag_add(mono, start, &mut spec);
        count += 1;
    }
    if count == 0 {
        return ([0.0; 12], [0.0; 13], 0.0);
    }
    let inv = 1.0 / count as f32;
    for v in &mut spec {
        *v *= inv;
    }
    let mut chroma = [0.0f32; 12];
    let mut low = 0.0f32;
    for (k, &m) in spec.iter().enumerate() {
        let hz = k as f32 * ANALYSIS_RATE as f32 / N as f32;
        if hz < 200.0 {
            low += m;
        }
        if !(55.0..=2000.0).contains(&hz) {
            continue;
        }
        let midi = 69.0 + 12.0 * (hz / 440.0).log2();
        chroma[(midi.round() as i32).rem_euclid(12) as usize] += m;
    }
    normalize(&mut chroma);
    let mut bands = [0.0f32; 13];
    for (band, &(lo, hi)) in mel_edges().iter().enumerate() {
        let from = (lo * N as f32 / ANALYSIS_RATE as f32).floor() as usize;
        let to = (hi * N as f32 / ANALYSIS_RATE as f32).ceil() as usize;
        let e: f32 = spec[from..=to.min(spec.len().saturating_sub(1))].iter().sum();
        bands[band] = (1.0 + e).ln();
    }
    let mean = bands.iter().sum::<f32>() / bands.len() as f32;
    for b in &mut bands {
        *b -= mean;
    }
    let mut timbre = [0.0f32; 13];
    for (k, t) in timbre.iter_mut().enumerate() {
        let mut v = 0.0f32;
        for (n, &b) in bands.iter().enumerate() {
            v += b * (std::f32::consts::PI * k as f32 * (n as f32 + 0.5) / bands.len() as f32).cos();
        }
        *t = v;
    }
    normalize(&mut timbre);
    (chroma, timbre, low)
}

/// 13 mel bands from 100 Hz to 8 kHz.
fn mel_edges() -> &'static [(f32, f32); 13] {
    use std::sync::LazyLock;
    static EDGES: LazyLock<[(f32, f32); 13]> = LazyLock::new(|| {
        let mel = |hz: f32| 2595.0 * (1.0 + hz / 700.0).log10();
        let hz = |m: f32| 700.0 * (10f32.powf(m / 2595.0) - 1.0);
        let (from, to) = (mel(100.0), mel(8000.0));
        std::array::from_fn(|i| {
            let a = from + (to - from) * i as f32 / 13.0;
            let b = from + (to - from) * (i + 1) as f32 / 13.0;
            (hz(a), hz(b))
        })
    });
    &EDGES
}

fn normalize(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-6 {
        for x in v {
            *x /= norm;
        }
    }
}

fn cos(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na <= 1e-6 || nb <= 1e-6 {
        return 0.0;
    }
    (dot / (na * nb)).clamp(-1.0, 1.0)
}

fn similarity(a: &Beat, b: &Beat) -> f32 {
    0.65 * cos(&a.chroma, &b.chroma) + 0.35 * cos(&a.timbre, &b.timbre)
}

/// Analyze `pcm` (mono, at `rate`). Fails when there is no clear pulse or too few beats.
fn analyze(pcm: &[i16], rate: u32, duration_ms: u64) -> Result<Analysis> {
    let mono = to_analysis(pcm, rate);
    let env = onset_envelope(&mono);
    let hop_sec = HOP as f32 / ANALYSIS_RATE as f32;
    let bpm = tempo(&env, hop_sec).context("no clear tempo")?;
    let frames = track_beats(&env, bpm, hop_sec);
    if frames.len() < MIN_BEATS {
        bail!("too few beats");
    }
    let mut analyzer = Analyzer::new();
    let mut beats = Vec::with_capacity(frames.len());
    let mut lows = Vec::with_capacity(frames.len());
    for &frame in &frames {
        let (chroma, timbre, low) = features(&mut analyzer, &mono, frame);
        beats.push(Beat { ms: (frame * HOP) as u64 * 1000 / ANALYSIS_RATE as u64, bar: 0, chroma, timbre });
        lows.push(low);
    }
    // The bar's downbeat is the one where the bass hits hardest.
    let mut sums = [0.0f32; 4];
    for (i, low) in lows.iter().enumerate() {
        sums[i % 4] += *low;
    }
    let phase = (0..4).max_by(|&a, &b| sums[a].total_cmp(&sums[b])).unwrap_or(0);
    for (i, beat) in beats.iter_mut().enumerate() {
        beat.bar = ((i + 4 - phase) % 4) as u8;
    }
    Ok(Analysis { version: VERSION, duration_ms, bpm, beats })
}

/// Where each beat may jump: the same bar position, far enough away, sounding closest.
fn jump_table(beats: &[Beat]) -> Vec<Option<u32>> {
    let half = beats.len() / 2;
    let min_dist = if half < 1 { 1 } else { MIN_BEATS.min(half) };
    let mut out = vec![None; beats.len()];
    for (i, a) in beats.iter().enumerate() {
        let mut best = None;
        let mut best_sim = MIN_SIM;
        for (j, b) in beats.iter().enumerate() {
            if b.bar != a.bar || i.abs_diff(j) < min_dist {
                continue;
            }
            let sim = similarity(a, b);
            if sim > best_sim {
                best_sim = sim;
                best = Some(j as u32);
            }
        }
        // A song with no close match still needs somewhere to go.
        if best.is_none() {
            let mut weak = f32::NEG_INFINITY;
            for (j, b) in beats.iter().enumerate() {
                if b.bar != a.bar || i.abs_diff(j) < min_dist {
                    continue;
                }
                let sim = similarity(a, b);
                if sim > weak {
                    weak = sim;
                    best = Some(j as u32);
                }
            }
        }
        out[i] = best;
    }
    out
}

#[derive(Clone, Copy)]
struct BeatPoint {
    sample: usize,
    ms: u64,
}

struct Fade {
    from: f64,
    to: f64,
    at: usize,
    len: usize,
}

/// The endless source: the song's PCM, jumping between its similar beats.
pub struct RemixSource {
    pcm: Arc<[i16]>,
    rate: u32,
    beats: Vec<BeatPoint>,
    jumps: Vec<Option<u32>>,
    pos: f64,
    beat: usize,
    fade: Option<Fade>,
    /// The song position, for the UI: the branch taken, not the sample played.
    position: Arc<AtomicU64>,
    rng: u64,
    phase: u8,
    pending: f32,
    duration: Duration,
}

impl RemixSource {
    /// Start at `at` (the listener's place), and carry on from there.
    pub fn new(data: Arc<RemixData>, at: Duration) -> Self {
        let rate = data.rate.max(1);
        let duration = Duration::from_millis(data.analysis.duration_ms);
        let mut beats: Vec<BeatPoint> = data.analysis.beats.iter().map(|b| BeatPoint { sample: (b.ms as usize).saturating_mul(rate as usize) / 1000, ms: b.ms }).collect();
        let mut jumps: Vec<Option<u32>> = data.jumps.to_vec();
        // A song with no beats still has to play and loop.
        if beats.is_empty() {
            beats.push(BeatPoint { sample: 0, ms: 0 });
            jumps.push(None);
        } else if jumps.len() != beats.len() {
            jumps = jump_table(&data.analysis.beats);
        }
        let at_ms = at.as_millis() as u64;
        let beat = beats.partition_point(|b| b.ms <= at_ms).saturating_sub(1).min(beats.len() - 1);
        let pos = at.as_secs_f64() * rate as f64;
        Self {
            pcm: data.pcm.clone(),
            rate,
            beats,
            jumps,
            pos,
            beat,
            fade: None,
            position: Arc::new(AtomicU64::new(at_ms)),
            rng: 0x9e37_79b9_7f4a_7c15 ^ at_ms.max(1),
            phase: 0,
            pending: 0.0,
            duration,
        }
    }

    /// The song position as it plays, for the progress bar.
    pub fn position(&self) -> Arc<AtomicU64> {
        self.position.clone()
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng % 100 < percent
    }

    fn start_fade(&mut self, target: usize) {
        log::debug!("remix: beat {} jumps to {}", self.beat, target);
        let len = (FADE_MS as usize * self.rate as usize / 1000).max(1);
        let to = self.beats[target].sample as f64;
        self.fade = Some(Fade { from: self.pos, to, at: 0, len });
        self.beat = target;
        self.position.store(self.beats[target].ms, Ordering::Relaxed);
    }

    fn boundary(&mut self) {
        while self.beat + 1 < self.beats.len() && self.pos >= self.beats[self.beat + 1].sample as f64 {
            self.beat += 1;
            if let Some(target) = self.jumps[self.beat]
                && self.chance(JUMP_CHANCE)
            {
                self.start_fade(target as usize);
                return;
            }
        }
        if self.pos >= self.pcm.len() as f64 {
            // The song ran out: go back to a beat and carry on, rather than end.
            log::debug!("remix: the song ran out");
            let target = if self.beats.len() > 1 { (self.rng % self.beats.len() as u64) as usize } else { 0 };
            self.start_fade(target);
        }
    }

    fn advance(&mut self) -> f32 {
        if self.fade.is_none() {
            self.boundary();
        }
        if let Some(fade) = &mut self.fade {
            // Equal power, so the jump holds its level instead of dipping.
            let theta = (fade.at as f32 / fade.len as f32) * std::f32::consts::FRAC_PI_2;
            let out = sample(&self.pcm, fade.from) * theta.cos() + sample(&self.pcm, fade.to) * theta.sin();
            fade.from += 1.0;
            fade.to += 1.0;
            fade.at += 1;
            let done = fade.at >= fade.len;
            let to = fade.to;
            if done {
                self.fade = None;
                self.pos = to;
            }
            let beat = self.beats.get(self.beat).copied().unwrap_or(BeatPoint { sample: 0, ms: 0 });
            let ms = beat.ms as f64 + (to - beat.sample as f64) * 1000.0 / self.rate as f64;
            self.position.store(ms.max(0.0) as u64, Ordering::Relaxed);
            return out;
        }
        let out = sample(&self.pcm, self.pos);
        self.pos += 1.0;
        let beat = self.beats.get(self.beat).copied().unwrap_or(BeatPoint { sample: 0, ms: 0 });
        let ms = beat.ms as f64 + (self.pos - beat.sample as f64) * 1000.0 / self.rate as f64;
        self.position.store(ms.max(0.0) as u64, Ordering::Relaxed);
        out
    }

    fn seek(&mut self, pos: Duration) {
        let at_ms = pos.as_millis() as u64;
        self.beat = self.beats.partition_point(|b| b.ms <= at_ms).saturating_sub(1).min(self.beats.len().saturating_sub(1));
        self.pos = pos.as_secs_f64() * self.rate as f64;
        self.fade = None;
        self.position.store(at_ms, Ordering::Relaxed);
    }
}

fn sample(pcm: &[i16], at: f64) -> f32 {
    if at < 0.0 {
        return 0.0;
    }
    pcm.get(at as usize).map_or(0.0, |&s| s as f32 / i16::MAX as f32)
}

impl Iterator for RemixSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.phase == 0 {
            self.pending = self.advance();
            self.phase = 1;
            Some(self.pending)
        } else {
            self.phase = 0;
            Some(self.pending)
        }
    }
}

impl rodio::Source for RemixSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(2).expect("stereo is nonzero")
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(self.rate).expect("a sample rate is nonzero")
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(self.duration)
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.seek(pos);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source as _;

    fn clicks(seconds: u32, bpm: u32) -> Vec<i16> {
        let rate = ANALYSIS_RATE as usize;
        let mut pcm = vec![0i16; seconds as usize * rate];
        let step = (rate * 60) / bpm as usize;
        for at in (0..pcm.len()).step_by(step) {
            for j in 0..(rate / 100).min(pcm.len() - at) {
                let v = (std::f32::consts::TAU * 1000.0 * j as f32 / rate as f32).sin() * 20_000.0;
                pcm[at + j] = v as i16;
            }
        }
        pcm
    }

    #[test]
    fn a_click_track_has_a_tempo_and_beats() {
        let pcm = clicks(30, 120);
        let a = analyze(&pcm, ANALYSIS_RATE, 30_000).unwrap();
        assert!((100.0..=140.0).contains(&a.bpm), "bpm {}", a.bpm);
        assert!(a.beats.len() >= 20, "{} beats", a.beats.len());
        assert!(a.beats.iter().any(|b| b.bar == 0));
    }

    #[test]
    fn a_beat_is_most_like_itself() {
        let mut a = Beat { ms: 0, bar: 0, chroma: [0.0; 12], timbre: [0.0; 13] };
        a.chroma[0] = 1.0;
        a.timbre[0] = 1.0;
        assert!((similarity(&a, &a) - 1.0).abs() < 1e-6);
        let mut b = Beat { ms: 0, bar: 0, chroma: [0.0; 12], timbre: [0.0; 13] };
        b.chroma[1] = 1.0;
        b.timbre[1] = 1.0;
        assert!(similarity(&a, &b) < 0.1);
        let mut c = b.clone();
        c.chroma[1] = -1.0;
        c.timbre[1] = -1.0;
        assert!(similarity(&b, &c) < -0.9);
    }

    fn sample_data() -> Arc<RemixData> {
        let rate = 44_100u32;
        let pcm: Vec<i16> = (0..rate as usize * 10).map(|i| ((i as f32 * 0.01).sin() * 10_000.0) as i16).collect();
        let beats: Vec<Beat> = (0..20)
            .map(|i| Beat { ms: i as u64 * 500, bar: (i % 4) as u8, chroma: std::array::from_fn(|k| if k == i % 12 { 1.0 } else { 0.0 }), timbre: std::array::from_fn(|k| if k == i % 13 { 1.0 } else { 0.0 }) })
            .collect();
        let jumps = jump_table(&beats);
        Arc::new(RemixData {
            analysis: Arc::new(Analysis { version: VERSION, duration_ms: 10_000, bpm: 120.0, beats }),
            pcm: Arc::from(pcm),
            rate,
            jumps: Arc::from(jumps),
        })
    }

    #[test]
    fn the_remix_never_ends() {
        let mut src = RemixSource::new(sample_data(), Duration::ZERO);
        for _ in 0..(44_100 * 25) {
            let s = src.next().unwrap();
            assert!(s.is_finite());
        }
        let ms = src.position().load(Ordering::Relaxed);
        assert!(ms <= 10_000, "{ms}");
    }

    #[test]
    fn seeking_starts_there() {
        let mut src = RemixSource::new(sample_data(), Duration::ZERO);
        src.try_seek(Duration::from_secs(3)).unwrap();
        assert!((src.pos - 3.0 * 44_100.0).abs() < 1.0);
        assert_eq!(src.position().load(Ordering::Relaxed), 3000);
    }

    #[test]
    fn a_long_track_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("ytm-remix-long-{}", std::process::id()));
        let cache = Cache::new(dir);
        let shared = Shared::new(0, MAX_MS + 1, None, false, false);
        let Err(err) = build(shared, &cache, "abcdefghijk") else {
            panic!("a long track was analyzed");
        };
        assert_eq!(err.to_string(), "too long");
    }

    #[test]
    fn a_cache_ignores_another_version() {
        let dir = std::env::temp_dir().join(format!("ytm-remix-test-{}", std::process::id()));
        let cache = Cache::new(dir.clone());
        let analysis = Analysis {
            version: VERSION,
            duration_ms: 10_000,
            bpm: 120.0,
            beats: vec![Beat { ms: 0, bar: 0, chroma: [0.0; 12], timbre: [0.0; 13] }],
        };
        cache.store("abcdefghijk", &analysis);
        assert!(cache.load("abcdefghijk").is_some());
        let old = Analysis { version: VERSION + 1, ..analysis.clone() };
        cache.store("abcdefghijk", &old);
        assert!(cache.load("abcdefghijk").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
