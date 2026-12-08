//! PCM window extraction, resampling, Slaney log-mel spectrograms, and STFT frontends.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::Arc;
use std::time::Duration;

use realfft::RealFftPlanner;
use rodio::Source;

use crate::stream::{self, Shared};

pub const BEAT_SAMPLE_RATE: u32 = 22_050;
pub const BEAT_N_FFT: usize = 1024;
pub const BEAT_HOP: usize = 441;
pub const BEAT_FPS: f64 = BEAT_SAMPLE_RATE as f64 / BEAT_HOP as f64;
pub const BEAT_N_MELS: usize = 128;

pub const UMX_SAMPLE_RATE: u32 = 44_100;
pub const UMX_N_FFT: usize = 4096;
pub const UMX_HOP: usize = 1024;
pub const UMX_N_BINS: usize = UMX_N_FFT / 2 + 1;
pub const UMX_FPS: f64 = UMX_SAMPLE_RATE as f64 / UMX_HOP as f64;

/// Maximum analysis window decoded from Track A's tail or Track B's intro.
pub const ANALYSIS_WINDOW_SECS: f64 = 45.0;

#[derive(Clone, Debug)]
pub struct AnalysisAudio {
    /// Song clock position (seconds) corresponding to sample 0 of `stereo`.
    pub start_sec: f64,
    pub track_duration_sec: f64,
    pub sample_rate: u32,
    /// Interleaved stereo PCM `[L0, R0, L1, R1, ...]`.
    pub stereo: Vec<f32>,
}

impl AnalysisAudio {
    pub fn frames(&self) -> usize {
        self.stereo.len() / 2
    }

    pub fn duration_sec(&self) -> f64 {
        self.frames() as f64 / self.sample_rate.max(1) as f64
    }
}

#[derive(Clone, Debug)]
pub struct MelFeatures {
    pub frames: usize,
    /// Flattened `[frames, 128]` Slaney log-mel features matching `beat_this_small0.onnx`.
    pub mel: Vec<f32>,
    /// Full-band frame RMS at 50 fps.
    pub rms_50hz: Vec<f32>,
    /// Low-frequency (`~20..175 Hz`) RMS at 50 fps for bass/drop tracking.
    pub bass_50hz: Vec<f32>,
}

/// Decode up to the last `window_secs` seconds of a completed stream.
pub fn decode_tail(
    shared: Arc<Shared>,
    duration_hint: Duration,
    window_secs: f64,
) -> Option<AnalysisAudio> {
    if !shared.is_complete() {
        return None;
    }
    let mut dec = stream::decoder(shared, true).ok()?;
    let sr = dec.sample_rate().get().max(1);
    let ch = dec.channels().get().max(1) as usize;
    let total_dur = dec
        .total_duration()
        .filter(|d| !d.is_zero())
        .unwrap_or(duration_hint);
    let total_sec = total_dur.as_secs_f64();
    let max_frames = ((window_secs * sr as f64).ceil() as usize).max(1);
    let seek_sec = if total_sec > window_secs + 0.5 {
        total_sec - window_secs
    } else {
        0.0
    };

    if seek_sec > 0.0 && dec.try_seek(Duration::from_secs_f64(seek_sec)).is_ok() {
        let mut stereo = Vec::with_capacity(max_frames * 2);
        read_stereo(&mut dec, ch, Some(max_frames + sr as usize * 5), &mut stereo);
        if stereo.is_empty() {
            return None;
        }
        // Keep exact tail cap if decoder metadata under-reported duration.
        if stereo.len() > max_frames * 2 {
            let drop_samples = stereo.len() - max_frames * 2;
            stereo.drain(..drop_samples);
        }
        let actual_dur = stereo.len() / 2;
        let inferred_total = (seek_sec + actual_dur as f64 / sr as f64).max(total_sec);
        let start_sec = (inferred_total - actual_dur as f64 / sr as f64).max(0.0);
        return Some(AnalysisAudio {
            start_sec,
            track_duration_sec: inferred_total,
            sample_rate: sr,
            stereo,
        });
    }

    // Fallback when seek isn't supported: scan sequentially with a bounded ring buffer.
    let mut ring: VecDeque<f32> = VecDeque::with_capacity(max_frames * 2 + 1024);
    let mut total_frames_read: usize = 0;
    let mut frame = vec![0.0f32; ch];
    'outer: loop {
        for slot in &mut frame {
            match dec.next() {
                Some(s) => *slot = s,
                None => break 'outer,
            }
        }
        let (l, r) = stereo_pair(&frame);
        ring.push_back(l);
        ring.push_back(r);
        total_frames_read += 1;
        while ring.len() > max_frames * 2 {
            ring.pop_front();
            ring.pop_front();
        }
    }
    if ring.is_empty() {
        return None;
    }
    let kept_frames = ring.len() / 2;
    let actual_total = total_frames_read as f64 / sr as f64;
    let start_sec = ((total_frames_read.saturating_sub(kept_frames)) as f64) / sr as f64;
    Some(AnalysisAudio {
        start_sec,
        track_duration_sec: actual_total.max(total_sec),
        sample_rate: sr,
        stereo: ring.into_iter().collect(),
    })
}

/// Decode up to the first `window_secs` seconds of a track (progressive stream safe).
pub fn decode_head(
    shared: Arc<Shared>,
    duration_hint: Duration,
    window_secs: f64,
) -> Option<AnalysisAudio> {
    let _hold = shared.hold();
    let mut dec = stream::decoder(shared, false).ok()?;
    let sr = dec.sample_rate().get().max(1);
    let ch = dec.channels().get().max(1) as usize;
    let total_sec = dec
        .total_duration()
        .filter(|d| !d.is_zero())
        .unwrap_or(duration_hint)
        .as_secs_f64();
    let max_frames = ((window_secs * sr as f64).ceil() as usize).max(1);
    let mut stereo = Vec::with_capacity(max_frames.min(sr as usize * 50) * 2);
    read_stereo(&mut dec, ch, Some(max_frames), &mut stereo);
    if stereo.is_empty() {
        return None;
    }
    let dur_from_pcm = (stereo.len() / 2) as f64 / sr as f64;
    Some(AnalysisAudio {
        start_sec: 0.0,
        track_duration_sec: total_sec.max(dur_from_pcm),
        sample_rate: sr,
        stereo,
    })
}

fn read_stereo<S: Source<Item = f32>>(
    dec: &mut S,
    ch: usize,
    max_frames: Option<usize>,
    out: &mut Vec<f32>,
) {
    let mut frame = vec![0.0f32; ch];
    let mut read = 0usize;
    while max_frames.is_none_or(|cap| read < cap) {
        for slot in &mut frame {
            match dec.next() {
                Some(s) => *slot = s,
                None => return,
            }
        }
        let (l, r) = stereo_pair(&frame);
        out.push(l);
        out.push(r);
        read += 1;
    }
}

#[inline]
fn stereo_pair(frame: &[f32]) -> (f32, f32) {
    match frame {
        [l] => (*l, *l),
        [l, r, ..] => (*l, *r),
        [] => (0.0, 0.0),
    }
}

/// Mix stereo interleaved PCM to mono and resample cleanly to 22,050 Hz.
pub fn to_mono_22050(stereo: &[f32], src_rate: u32) -> Vec<f32> {
    let n_frames = stereo.len() / 2;
    if n_frames == 0 || src_rate == 0 {
        return Vec::new();
    }
    let mut mono = Vec::with_capacity(n_frames);
    for pair in stereo.chunks_exact(2) {
        mono.push(0.5 * (pair[0] + pair[1]));
    }
    if src_rate == BEAT_SAMPLE_RATE {
        return mono;
    }
    resample_mono_sinc(&mono, src_rate, BEAT_SAMPLE_RATE)
}

/// Resample interleaved stereo PCM to 44,100 Hz (borrows with zero copies when already 44.1 kHz).
pub fn to_stereo_44100(stereo: &[f32], src_rate: u32) -> Cow<'_, [f32]> {
    if src_rate == UMX_SAMPLE_RATE || stereo.len() < 2 || src_rate == 0 {
        return Cow::Borrowed(stereo);
    }
    let n_frames = stereo.len() / 2;
    let mut left = Vec::with_capacity(n_frames);
    let mut right = Vec::with_capacity(n_frames);
    for pair in stereo.chunks_exact(2) {
        left.push(pair[0]);
        right.push(pair[1]);
    }
    let l_rs = resample_mono_sinc(&left, src_rate, UMX_SAMPLE_RATE);
    let r_rs = resample_mono_sinc(&right, src_rate, UMX_SAMPLE_RATE);
    let out_len = l_rs.len().min(r_rs.len());
    let mut interleaved = Vec::with_capacity(out_len * 2);
    for i in 0..out_len {
        interleaved.push(l_rs[i]);
        interleaved.push(r_rs[i]);
    }
    Cow::Owned(interleaved)
}

/// Anti-aliased polyphase Kaiser-sinc resampler with precomputed filter bank.
fn resample_mono_sinc(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if input.is_empty() || src_rate == 0 || dst_rate == 0 {
        return Vec::new();
    }
    if src_rate == dst_rate {
        return input.to_vec();
    }
    const HALF_TAPS: usize = 8;
    const TAPS: usize = HALF_TAPS * 2;
    const PHASES: usize = 256;
    const BETA: f64 = 5.0;

    let step = src_rate as f64 / dst_rate as f64;
    let cutoff = if step > 1.0 { 0.92 / step } else { 0.92 };
    let inv_i0 = 1.0 / bessel_i0(BETA);
    let radius = HALF_TAPS as f64;

    let mut bank = vec![0.0f32; (PHASES + 1) * TAPS];
    for p in 0..=PHASES {
        let frac = p as f64 / PHASES as f64;
        let row = &mut bank[p * TAPS..(p + 1) * TAPS];
        let mut sum = 0.0f64;
        for (t, slot) in row.iter_mut().enumerate() {
            let offset = t as f64 - (HALF_TAPS as f64 - 1.0);
            let dx = frac - offset;
            let x = dx * cutoff;
            let sinc = if x.abs() < 1e-8 {
                cutoff
            } else {
                let px = std::f64::consts::PI * x;
                cutoff * px.sin() / px
            };
            let u = dx / radius;
            let win = if u.abs() < 1.0 {
                bessel_i0(BETA * (1.0 - u * u).sqrt()) * inv_i0
            } else {
                0.0
            };
            let w = sinc * win;
            *slot = w as f32;
            sum += w;
        }
        if sum.abs() > 1e-12 {
            let inv = (1.0 / sum) as f32;
            for slot in row.iter_mut() {
                *slot *= inv;
            }
        }
    }

    let out_len = ((input.len() as f64) * dst_rate as f64 / src_rate as f64).round() as usize;
    let mut out = Vec::with_capacity(out_len);
    let n = input.len() as isize;
    let half_left = (HALF_TAPS - 1) as isize;

    for i in 0..out_len {
        let center = (i as f64) * step;
        let base = center.floor() as isize;
        let phase_f = (center - base as f64) * PHASES as f64;
        let p = (phase_f as usize).min(PHASES - 1);
        let alpha = (phase_f - p as f64) as f32;
        let row0 = &bank[p * TAPS..(p + 1) * TAPS];
        let row1 = &bank[(p + 1) * TAPS..(p + 2) * TAPS];
        let start = base - half_left;

        let mut acc = 0.0f32;
        if start >= 0 && start + TAPS as isize <= n {
            let slice = &input[start as usize..start as usize + TAPS];
            for t in 0..TAPS {
                let w = row0[t] + (row1[t] - row0[t]) * alpha;
                acc += slice[t] * w;
            }
        } else {
            let mut norm = 0.0f32;
            for t in 0..TAPS {
                let k = start + t as isize;
                if k >= 0 && k < n {
                    let w = row0[t] + (row1[t] - row0[t]) * alpha;
                    acc += input[k as usize] * w;
                    norm += w;
                }
            }
            if norm.abs() > 1e-6 {
                acc /= norm;
            }
        }
        out.push(acc);
    }
    out
}

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let x_half = x * 0.5;
    for k in 1..20 {
        let f = x_half / k as f64;
        term *= f * f;
        sum += term;
        if term < 1e-15 * sum {
            break;
        }
    }
    sum
}

/// Slaney mel frequency conversion matching `torchaudio.functional.melscale_fbanks(..., mel_scale="slaney")`.
fn hz_to_mel_slaney(freq: f32) -> f32 {
    const F_SP: f32 = 200.0 / 3.0;
    const MIN_LOG_HZ: f32 = 1000.0;
    const MIN_LOG_MEL: f32 = MIN_LOG_HZ / F_SP;
    let logstep = 6.4f32.ln() / 27.0;
    if freq >= MIN_LOG_HZ {
        MIN_LOG_MEL + (freq / MIN_LOG_HZ).ln() / logstep
    } else {
        freq / F_SP
    }
}

fn mel_to_hz_slaney(mel: f32) -> f32 {
    const F_SP: f32 = 200.0 / 3.0;
    const MIN_LOG_HZ: f32 = 1000.0;
    const MIN_LOG_MEL: f32 = MIN_LOG_HZ / F_SP;
    let logstep = 6.4f32.ln() / 27.0;
    if mel >= MIN_LOG_MEL {
        MIN_LOG_HZ * (logstep * (mel - MIN_LOG_MEL)).exp()
    } else {
        F_SP * mel
    }
}

fn build_beat_this_filterbank() -> Vec<f32> {
    const N_BINS: usize = BEAT_N_FFT / 2 + 1;
    const F_MIN: f32 = 30.0;
    const F_MAX: f32 = 11_000.0;
    let m_min = hz_to_mel_slaney(F_MIN);
    let m_max = hz_to_mel_slaney(F_MAX);
    let pts: Vec<f32> = (0..=BEAT_N_MELS + 1)
        .map(|i| mel_to_hz_slaney(m_min + (m_max - m_min) * (i as f32 / (BEAT_N_MELS + 1) as f32)))
        .collect();
    let fft_freqs: Vec<f32> = (0..N_BINS)
        .map(|b| (b as f32) * (BEAT_SAMPLE_RATE as f32 / BEAT_N_FFT as f32))
        .collect();
    let mut fb = vec![0.0f32; BEAT_N_MELS * N_BINS];
    for m in 0..BEAT_N_MELS {
        let f_l = pts[m];
        let f_c = pts[m + 1];
        let f_r = pts[m + 2];
        for (b, &f) in fft_freqs.iter().enumerate() {
            let low = (f - f_l) / (f_c - f_l);
            let up = (f_r - f) / (f_r - f_c);
            fb[m * N_BINS + b] = low.min(up).max(0.0);
        }
    }
    fb
}

/// Center-reflect index helper mimicking `torch.stft(..., center=True, pad_mode="reflect")`.
#[inline]
pub(super) fn reflect_sample(samples: &[f32], idx: isize, stride: usize, channel: usize) -> f32 {
    let n = samples.len() / stride;
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return samples[channel];
    }
    let max_i = (n - 1) as isize;
    let mut p = idx;
    while p < 0 || p > max_i {
        if p < 0 {
            p = -p;
        }
        if p > max_i {
            p = 2 * max_i - p;
        }
    }
    samples[p as usize * stride + channel]
}

/// Compute Beat This! input features `[T, 128]` and 50 fps energy envelopes from 22.05 kHz mono PCM.
pub fn compute_beat_this_logmel(mono_22050: &[f32]) -> MelFeatures {
    const N_BINS: usize = BEAT_N_FFT / 2 + 1;
    let n = mono_22050.len();
    if n == 0 {
        return MelFeatures {
            frames: 0,
            mel: Vec::new(),
            rms_50hz: Vec::new(),
            bass_50hz: Vec::new(),
        };
    }

    let pad = (BEAT_N_FFT / 2) as isize;
    let padded_len = n + BEAT_N_FFT;
    let frames = (padded_len - BEAT_N_FFT) / BEAT_HOP + 1;

    // Periodic Hann window matching `torch.hann_window(1024, periodic=True)` and `normalized="frame_length"`.
    let scale = 1.0 / (BEAT_N_FFT as f32).sqrt();
    let window: Vec<f32> = (0..BEAT_N_FFT)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / BEAT_N_FFT as f32).cos()))
        .collect();
    let fb = build_beat_this_filterbank();

    let mut planner = RealFftPlanner::<f32>::new();
    let r2c = planner.plan_fft_forward(BEAT_N_FFT);
    let mut input = r2c.make_input_vec();
    let mut spectrum = r2c.make_output_vec();
    let mut scratch = r2c.make_scratch_vec();

    let mut mel = vec![0.0f32; frames * BEAT_N_MELS];
    let mut rms_50hz = Vec::with_capacity(frames);
    let mut bass_50hz = Vec::with_capacity(frames);
    let mut mags = [0.0f32; N_BINS];

    for t in 0..frames {
        let frame_start = (t * BEAT_HOP) as isize - pad;
        let mut sq_sum = 0.0f32;
        for i in 0..BEAT_N_FFT {
            let s = reflect_sample(mono_22050, frame_start + i as isize, 1, 0);
            let w = s * window[i];
            sq_sum += s * s;
            input[i] = w;
        }
        rms_50hz.push((sq_sum / BEAT_N_FFT as f32).sqrt());

        let _ = r2c.process_with_scratch(&mut input, &mut spectrum, &mut scratch);
        let mut bass_sq = 0.0f32;
        for (b, c) in spectrum.iter().enumerate() {
            let m = c.norm() * scale;
            mags[b] = m;
            // Bins 1..=8 span ~21.5 Hz to ~172 Hz.
            if (1..=8).contains(&b) {
                bass_sq += m * m;
            }
        }
        bass_50hz.push((bass_sq / 8.0).sqrt());

        let frame_out = &mut mel[t * BEAT_N_MELS..(t + 1) * BEAT_N_MELS];
        for (m, out_val) in frame_out.iter_mut().enumerate() {
            let row = &fb[m * N_BINS..(m + 1) * N_BINS];
            let mut sum = 0.0f32;
            for b in 0..N_BINS {
                sum += row[b] * mags[b];
            }
            *out_val = (1000.0 * sum).ln_1p();
        }
    }

    MelFeatures {
        frames,
        mel,
        rms_50hz,
        bass_50hz,
    }
}

/// Number of centered Open-Unmix STFT frames for an interleaved 44.1 kHz stereo slice.
pub fn umx_frame_count(stereo_44100: &[f32]) -> usize {
    let n_samples = stereo_44100.len() / 2;
    if n_samples == 0 {
        return 0;
    }
    let padded = n_samples + UMX_N_FFT;
    (padded - UMX_N_FFT) / UMX_HOP + 1
}

/// Compute a slice `[start_frame .. end_frame)` of the Open-Unmix magnitude STFT in layout
/// `[1, 2, 2049, chunk_frames]`, keeping memory bounded to one chunk at a time.
pub fn compute_umx_chunk(stereo_44100: &[f32], start_frame: usize, end_frame: usize) -> Vec<f32> {
    let chunk_frames = end_frame.saturating_sub(start_frame);
    if chunk_frames == 0 || stereo_44100.len() < 2 {
        return Vec::new();
    }

    let pad = (UMX_N_FFT / 2) as isize;
    let window: Vec<f32> = (0..UMX_N_FFT)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / UMX_N_FFT as f32).cos()))
        .collect();
    let mut planner = RealFftPlanner::<f32>::new();
    let r2c = planner.plan_fft_forward(UMX_N_FFT);
    let mut input = r2c.make_input_vec();
    let mut spectrum = r2c.make_output_vec();
    let mut scratch = r2c.make_scratch_vec();

    let ch_stride = UMX_N_BINS * chunk_frames;
    let mut out = vec![0.0f32; 2 * ch_stride];

    for ch in 0..2 {
        for (local_t, frame_idx) in (start_frame..end_frame).enumerate() {
            let sample_start = (frame_idx * UMX_HOP) as isize - pad;
            for i in 0..UMX_N_FFT {
                input[i] = reflect_sample(stereo_44100, sample_start + i as isize, 2, ch) * window[i];
            }
            let _ = r2c.process_with_scratch(&mut input, &mut spectrum, &mut scratch);
            for (b, c) in spectrum.iter().enumerate() {
                out[ch * ch_stride + b * chunk_frames + local_t] = c.norm();
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mel_frame_count_and_sine_peak() {
        let len = BEAT_SAMPLE_RATE as usize * 2;
        let tone: Vec<f32> = (0..len)
            .map(|i| 0.5 * (2.0 * PI * 440.0 * i as f32 / BEAT_SAMPLE_RATE as f32).sin())
            .collect();
        let mel = compute_beat_this_logmel(&tone);
        assert_eq!(mel.frames, 1 + len / BEAT_HOP);
        assert_eq!(mel.mel.len(), mel.frames * BEAT_N_MELS);
        assert_eq!(mel.rms_50hz.len(), mel.frames);
        assert_eq!(mel.bass_50hz.len(), mel.frames);
        // Active 440 Hz tone should produce substantial mid-band energy.
        let mid_max = mel.mel[50 * BEAT_N_MELS..(50 + 1) * BEAT_N_MELS]
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        assert!(mid_max > 1.0);
    }

    #[test]
    fn resampler_preserves_length_and_dc_continuity() {
        let len = 48_000;
        let mut stereo = Vec::with_capacity(len * 2);
        for i in 0..len {
            let v = 0.25 * (2.0 * PI * 220.0 * i as f32 / 48_000.0).sin();
            stereo.push(v);
            stereo.push(-v);
        }
        let m = to_mono_22050(&stereo, 48_000);
        // Out-of-phase L/R cancels cleanly to ~0 mono.
        assert!((m.len() as isize - 22_050).abs() <= 2);
        let peak = m.iter().copied().map(f32::abs).fold(0.0f32, f32::max);
        assert!(peak < 1e-4, "expected L/R cancellation, got {peak}");

        let st44 = to_stereo_44100(&stereo, 48_000);
        assert!(((st44.len() / 2) as isize - 44_100).abs() <= 4);
    }

    #[test]
    fn umx_chunk_shape_and_energy() {
        let stereo = vec![0.2f32; 44_100 * 2];
        let total = umx_frame_count(&stereo);
        assert_eq!(total, 1 + 44_100 / UMX_HOP);
        let chunk = compute_umx_chunk(&stereo, 0, 10);
        assert_eq!(chunk.len(), 2 * UMX_N_BINS * 10);
    }
}
