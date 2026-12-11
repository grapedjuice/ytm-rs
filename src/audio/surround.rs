//! Optional 5.1 surround upmixer (stereo to 6 channels in Windows/SMPTE order:
//! FL, FR, C, LFE, SL, SR) and 5.1-to-stereo downmix fallback.
//!
//! Discrete 6-channel sources pass through untouched when 5.1 output is active.
//! When 5.1 output is off (2-channel mixer), stereo sources pass through bit-for-bit
//! unchanged. Switching upmix modes mid-song glides smoothly over `RAMP_MS`.

use std::collections::HashMap;
use std::f32::consts::FRAC_1_SQRT_2;
use std::f64::consts::{PI, SQRT_2};
use std::num::NonZero;
use std::sync::{Arc, LazyLock, RwLock};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

/// Whether the user has 5.1 surround enabled (controls showing 5.1 badges in lists/search).
static BADGES_ON: AtomicBool = AtomicBool::new(false);
/// Per-session cache of whether a video ID offers a true discrete 5.1 stream (itag 258).
static TRUE_51_CACHE: LazyLock<RwLock<HashMap<String, bool>>> = LazyLock::new(Default::default);

pub fn set_badges_enabled(on: bool) {
    BADGES_ON.store(on, Ordering::Relaxed);
}

pub fn badges_enabled() -> bool {
    BADGES_ON.load(Ordering::Relaxed)
}

pub fn mark_true_51(video_id: &str, has_51: bool) {
    if let Ok(mut map) = TRUE_51_CACHE.write() {
        // Never downgrade a confirmed true 5.1 track to false (e.g. after a stereo fallback).
        if !has_51 && map.get(video_id) == Some(&true) {
            return;
        }
        map.insert(video_id.to_owned(), has_51);
    }
}

pub fn known_true_51(video_id: &str) -> Option<bool> {
    TRUE_51_CACHE.read().ok().and_then(|map| map.get(video_id).copied())
}

/// True when 5.1 is enabled and `video_id` is known to offer a discrete 5.1 stream.
pub fn is_true_51_badged(video_id: &str) -> bool {
    badges_enabled() && known_true_51(video_id) == Some(true)
}

/// Standard Windows / WASAPI / SMPTE 5.1 channel positions.
pub const CH_FL: usize = 0;
pub const CH_FR: usize = 1;
pub const CH_C: usize = 2;
pub const CH_LFE: usize = 3;
pub const CH_SL: usize = 4;
pub const CH_SR: usize = 5;

/// How stereo sources are spread across a 5.1 output device.
/// True discrete 5.1 sources always pass through untouched on all 6 channels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpmixMode {
    /// Front L/R mirrored to Surround L/R, summed Center, and low-pass LFE.
    #[default]
    AllChannelStereo,
    /// Front L/R, center extracted from mid/vocals, low-pass LFE subwoofer crossover,
    /// and ambient/side surrounds with high-pass and Haas delay.
    SurroundMatrix,
}

impl UpmixMode {
    pub const ALL: [Self; 2] = [Self::AllChannelStereo, Self::SurroundMatrix];

    pub fn label(self) -> &'static str {
        match self {
            Self::SurroundMatrix => crate::tr!("settings-surround-mode-matrix"),
            Self::AllChannelStereo => crate::tr!("settings-surround-mode-all-channel"),
        }
    }

    /// As saved in persistent settings.
    pub fn key(self) -> &'static str {
        match self {
            Self::SurroundMatrix => "matrix",
            Self::AllChannelStereo => "all_channel",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL.into_iter().find(|m| m.key() == key).unwrap_or_default()
    }

    fn from_u8(v: u8) -> Self {
        Self::ALL.get(v as usize).copied().unwrap_or_default()
    }
}

/// What the UI wants, read lock-free by the audio thread and active upmixers.
#[derive(Default)]
pub struct SurroundParams(AtomicU32);

impl SurroundParams {
    pub fn set(&self, enabled: bool, mode: UpmixMode) {
        self.0.store((enabled as u32) | ((mode as u32) << 8), Ordering::Relaxed);
    }

    pub fn enabled(&self) -> bool {
        (self.0.load(Ordering::Relaxed) & 1) != 0
    }

    pub fn mode(&self) -> UpmixMode {
        UpmixMode::from_u8(((self.0.load(Ordering::Relaxed) >> 8) & 0xff) as u8)
    }
}

/// Subwoofer crossover frequency in Hz (within standard 80–100 Hz home-theater range).
const LFE_CUTOFF_HZ: f64 = 90.0;
/// High-pass for the extracted center channel so sub-bass stays in LFE and mains.
const CENTER_HPF_HZ: f64 = 90.0;
/// High-pass for matrix surround channels so directional bass stays in front.
const SURROUND_HPF_HZ: f64 = 120.0;
/// Gentle low-pass on matrix surrounds (classic surround bandwidth shaping).
const SURROUND_LPF_HZ: f64 = 7_000.0;
/// Haas-effect delay on matrix surrounds so imaging anchors to the front stage.
const SURROUND_DELAY_MS: f64 = 12.0;

/// Gain factors chosen so bounded [-1, 1] stereo inputs never clip on any channel,
/// even through biquad transient overshoot.
const MATRIX_FRONT_GAIN: f32 = 0.80;
const MATRIX_CENTER_GAIN: f32 = 0.60;
const MATRIX_SURROUND_GAIN: f32 = 0.65;
const LFE_GAIN: f32 = 0.75;

/// Smooth crossfade time when switching upmix modes mid-song.
const RAMP_MS: f32 = 20.0;
/// Flush tiny filter states to zero so pauses never trigger x86 denormals.
const DENORMAL_FLOOR: f64 = 1e-20;

/// Normalized 2nd-order biquad filter (Transposed Direct Form II, f64 state).
#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    /// 2nd-order Butterworth low-pass (Q = 1/sqrt(2), maximally flat passband).
    fn butterworth_lowpass(cutoff_hz: f64, rate: f64) -> Self {
        let f = cutoff_hz.clamp(10.0, rate * 0.45);
        let w0 = 2.0 * PI * f / rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / SQRT_2;
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 - cos) * 0.5 / a0,
            b1: (1.0 - cos) / a0,
            b2: (1.0 - cos) * 0.5 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// 2nd-order Butterworth high-pass (Q = 1/sqrt(2)).
    fn butterworth_highpass(cutoff_hz: f64, rate: f64) -> Self {
        let f = cutoff_hz.clamp(10.0, rate * 0.45);
        let w0 = 2.0 * PI * f / rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / SQRT_2;
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 + cos) * 0.5 / a0,
            b1: -(1.0 + cos) / a0,
            b2: (1.0 + cos) * 0.5 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        let mut z1 = self.b1 * x - self.a1 * y + self.z2;
        let mut z2 = self.b2 * x - self.a2 * y;
        if z1.abs() < DENORMAL_FLOOR {
            z1 = 0.0;
        }
        if z2.abs() < DENORMAL_FLOOR {
            z2 = 0.0;
        }
        if !y.is_finite() || !z1.is_finite() || !z2.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
            return 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }
}

/// First-order one-pole low-pass filter for gentle surround treble rolloff.
#[derive(Clone, Copy)]
struct OnePoleLowpass {
    alpha: f64,
    y: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, rate: f64) -> Self {
        let f = cutoff_hz.clamp(10.0, rate * 0.45);
        let alpha = 1.0 - (-2.0 * PI * f / rate).exp();
        Self { alpha, y: 0.0 }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = self.y + self.alpha * (x - self.y);
        if y.abs() < DENORMAL_FLOOR {
            y = 0.0;
        }
        if !y.is_finite() {
            self.y = 0.0;
            return 0.0;
        }
        self.y = y;
        y
    }
}

/// Stereo-to-5.1 frame processor with live mode crossfading.
pub struct UpmixProcessor {
    params: Arc<SurroundParams>,
    /// 4th-order Linkwitz-Riley LFE crossover (two cascaded 2nd-order Butterworth LPFs).
    lfe_stage1: Biquad,
    lfe_stage2: Biquad,
    /// Center high-pass filter (for SurroundMatrix).
    center_hpf: Biquad,
    /// Surround ambient shaping filters (for SurroundMatrix).
    surround_hpf: Biquad,
    surround_lpf: OnePoleLowpass,
    /// Circular delay line for Haas ambient separation on matrix surrounds.
    delay: Vec<f32>,
    delay_pos: usize,
    /// Mode blend: 0.0 = SurroundMatrix, 1.0 = AllChannelStereo.
    blend: f32,
    blend_step: f32,
}

impl UpmixProcessor {
    pub fn new(params: Arc<SurroundParams>, sample_rate: u32) -> Self {
        let rate = sample_rate.max(1) as f64;
        let delay_len = ((rate * SURROUND_DELAY_MS / 1000.0).round() as usize).max(1);
        let blend = match params.mode() {
            UpmixMode::SurroundMatrix => 0.0,
            UpmixMode::AllChannelStereo => 1.0,
        };
        let blend_step = 1.0 / (rate as f32 * RAMP_MS / 1000.0).max(1.0);
        Self {
            params,
            lfe_stage1: Biquad::butterworth_lowpass(LFE_CUTOFF_HZ, rate),
            lfe_stage2: Biquad::butterworth_lowpass(LFE_CUTOFF_HZ, rate),
            center_hpf: Biquad::butterworth_highpass(CENTER_HPF_HZ, rate),
            surround_hpf: Biquad::butterworth_highpass(SURROUND_HPF_HZ, rate),
            surround_lpf: OnePoleLowpass::new(SURROUND_LPF_HZ, rate),
            delay: vec![0.0; delay_len],
            delay_pos: 0,
            blend,
            blend_step,
        }
    }

    /// Upmix one stereo frame `[L, R]` into Windows 5.1 order `[FL, FR, C, LFE, SL, SR]`.
    pub fn process(&mut self, stereo: [f32; 2]) -> [f32; 6] {
        let l = if stereo[0].is_finite() { stereo[0] } else { 0.0 };
        let r = if stereo[1].is_finite() { stereo[1] } else { 0.0 };

        let target = match self.params.mode() {
            UpmixMode::SurroundMatrix => 0.0,
            UpmixMode::AllChannelStereo => 1.0,
        };
        if self.blend != target {
            if (target - self.blend).abs() <= self.blend_step {
                self.blend = target;
            } else {
                self.blend += self.blend_step.copysign(target - self.blend);
            }
        }

        let mid = 0.5 * (l as f64 + r as f64);
        let side = 0.5 * (l as f64 - r as f64);

        // Shared 4th-order Linkwitz-Riley subwoofer low-pass (~90 Hz).
        let lfe_low = self.lfe_stage2.process(self.lfe_stage1.process(mid)) as f32;
        let lfe = lfe_low * LFE_GAIN;

        // Keep matrix filters and delay warm even in All-Channel Stereo so switching modes is click-free.
        let center_hp = self.center_hpf.process(mid) as f32;
        let sur_shaped = self.surround_lpf.process(self.surround_hpf.process(side)) as f32;
        let delayed = self.delay[self.delay_pos];
        self.delay[self.delay_pos] = sur_shaped;
        self.delay_pos += 1;
        if self.delay_pos == self.delay.len() {
            self.delay_pos = 0;
        }

        let mut matrix = [0.0; 6];
        matrix[CH_FL] = l * MATRIX_FRONT_GAIN;
        matrix[CH_FR] = r * MATRIX_FRONT_GAIN;
        matrix[CH_C] = center_hp * MATRIX_CENTER_GAIN;
        matrix[CH_LFE] = lfe;
        matrix[CH_SL] = delayed * MATRIX_SURROUND_GAIN;
        matrix[CH_SR] = -delayed * MATRIX_SURROUND_GAIN;

        let mut all_ch = [0.0; 6];
        all_ch[CH_FL] = l;
        all_ch[CH_FR] = r;
        all_ch[CH_C] = (mid as f32) * FRAC_1_SQRT_2;
        all_ch[CH_LFE] = lfe;
        all_ch[CH_SL] = l;
        all_ch[CH_SR] = r;

        if self.blend <= 0.0 {
            matrix
        } else if self.blend >= 1.0 {
            all_ch
        } else {
            let b = self.blend;
            std::array::from_fn(|i| matrix[i] + (all_ch[i] - matrix[i]) * b)
        }
    }
}

/// ITU-R BS.775 5.1-to-stereo downmix (normalized so bounded [-1, 1] inputs never clip).
#[inline]
fn downmix_51_to_stereo(ch: [f32; 6]) -> [f32; 2] {
    const NORM: f32 = 1.0 / (1.0 + FRAC_1_SQRT_2 + FRAC_1_SQRT_2);
    let fl = ch[CH_FL];
    let fr = ch[CH_FR];
    let c = ch[CH_C] * FRAC_1_SQRT_2;
    let sl = ch[CH_SL] * FRAC_1_SQRT_2;
    let sr = ch[CH_SR] * FRAC_1_SQRT_2;
    [(fl + c + sl) * NORM, (fr + c + sr) * NORM]
}

enum Mode {
    /// Source channels already match the output (e.g. stereo -> stereo, discrete 5.1 -> 5.1).
    Passthrough,
    /// Mono or stereo upmixed to 6-channel 5.1.
    Upmix(Box<UpmixProcessor>),
    /// Discrete 5.1 source downmixed to stereo (e.g. headphones or AirPlay while 5.1 stream buffered).
    Downmix51To2,
}

/// Source adapter that upmixes mono/stereo to 5.1 when the mixer is 6-channel,
/// passes discrete 5.1 straight through, downmixes 5.1 to stereo when the mixer is 2-channel,
/// and passes stereo through untouched when 5.1 is off.
pub struct Upmixer<S> {
    inner: S,
    in_channels: u16,
    out_channels: NonZero<u16>,
    mode: Mode,
    frame: [f32; 6],
    at: usize,
}

impl<S: rodio::Source> Upmixer<S> {
    pub fn new(inner: S, params: Arc<SurroundParams>, target_channels: u16) -> Self {
        let in_ch = inner.channels().get();
        let rate = inner.sample_rate().get();
        let (mode, out_ch) = if target_channels == 6 && (in_ch == 1 || in_ch == 2) {
            (Mode::Upmix(Box::new(UpmixProcessor::new(params, rate))), 6)
        } else if target_channels == 2 && in_ch == 6 {
            (Mode::Downmix51To2, 2)
        } else {
            (Mode::Passthrough, in_ch)
        };
        Self {
            inner,
            in_channels: in_ch,
            out_channels: NonZero::new(out_ch.max(1)).unwrap(),
            mode,
            frame: [0.0; 6],
            at: 0,
        }
    }
}

impl<S: rodio::Source> Iterator for Upmixer<S> {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.mode {
            Mode::Passthrough => self.inner.next(),
            Mode::Upmix(proc) => {
                if self.at == 0 {
                    let stereo = if self.in_channels == 1 {
                        let m = self.inner.next()?;
                        [m, m]
                    } else {
                        let l = self.inner.next()?;
                        let r = self.inner.next().unwrap_or(l);
                        [l, r]
                    };
                    self.frame = proc.process(stereo);
                }
                let s = self.frame[self.at];
                self.at = (self.at + 1) % 6;
                Some(s)
            }
            Mode::Downmix51To2 => {
                if self.at == 0 {
                    let fl = self.inner.next()?;
                    let fr = self.inner.next().unwrap_or(0.0);
                    let c = self.inner.next().unwrap_or(0.0);
                    let lfe = self.inner.next().unwrap_or(0.0);
                    let sl = self.inner.next().unwrap_or(0.0);
                    let sr = self.inner.next().unwrap_or(0.0);
                    let [l, r] = downmix_51_to_stereo([fl, fr, c, lfe, sl, sr]);
                    self.frame[0] = l;
                    self.frame[1] = r;
                }
                let s = self.frame[self.at];
                self.at = (self.at + 1) % 2;
                Some(s)
            }
        }
    }
}

impl<S: rodio::Source> rodio::Source for Upmixer<S> {
    fn current_span_len(&self) -> Option<usize> {
        match self.mode {
            Mode::Passthrough => self.inner.current_span_len(),
            Mode::Upmix(_) | Mode::Downmix51To2 => {
                let rem = self.inner.current_span_len()?;
                let out_ch = self.out_channels.get() as usize;
                let in_ch = self.in_channels.max(1) as usize;
                let tail = if self.at > 0 { out_ch - self.at } else { 0 };
                Some(tail + (rem / in_ch) * out_ch)
            }
        }
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.out_channels
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        // `inner` is always on a frame boundary because we pull whole frames at `self.at == 0`.
        // If `self.at > 0`, the remaining samples of `self.frame` finish the current output frame
        // so output channels never rotate across a seek.
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;

    const RATE: u32 = 48_000;

    fn params(enabled: bool, mode: UpmixMode) -> Arc<SurroundParams> {
        let p = Arc::new(SurroundParams::default());
        p.set(enabled, mode);
        p
    }

    fn sine_peak(proc: &mut UpmixProcessor, hz: f64, amp: [f32; 2]) -> [f32; 6] {
        let mut peak = [0.0f32; 6];
        for k in 0..RATE as usize {
            let s = (2.0 * PI * hz * k as f64 / RATE as f64).sin() as f32;
            let y = proc.process([s * amp[0], s * amp[1]]);
            if k > RATE as usize / 2 {
                for c in 0..6 {
                    peak[c] = peak[c].max(y[c].abs());
                }
            }
        }
        peak
    }

    #[test]
    fn mode_keys_and_params_round_trip() {
        for mode in UpmixMode::ALL {
            assert_eq!(UpmixMode::from_key(mode.key()), mode);
            for enabled in [false, true] {
                let p = params(enabled, mode);
                assert_eq!((p.enabled(), p.mode()), (enabled, mode));
            }
        }
        assert_eq!(UpmixMode::from_key("unknown"), UpmixMode::AllChannelStereo);
        let default = SurroundParams::default();
        assert!(!default.enabled());
        assert_eq!(default.mode(), UpmixMode::AllChannelStereo);
    }

    #[test]
    fn stereo_passthrough_when_off() {
        let samples: Vec<f32> = (0..4_800).map(|i| (i as f32 * 0.13).sin() * 0.75).collect();
        let src = rodio::buffer::SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(RATE).unwrap(), samples.clone());
        let up = Upmixer::new(src, params(false, UpmixMode::SurroundMatrix), 2);
        assert_eq!(up.channels().get(), 2);
        let out: Vec<f32> = up.collect();
        assert!(out.iter().map(|s| s.to_bits()).eq(samples.iter().map(|s| s.to_bits())));
    }

    #[test]
    fn discrete_51_passes_through_without_reupmixing() {
        // Distinct values per channel: [FL, FR, C, LFE, SL, SR].
        let frame = [0.11f32, -0.22, 0.33, -0.44, 0.55, -0.66];
        let samples: Vec<f32> = frame.into_iter().cycle().take(6 * 1_000).collect();
        let src = rodio::buffer::SamplesBuffer::new(NonZero::new(6).unwrap(), NonZero::new(RATE).unwrap(), samples.clone());
        let up = Upmixer::new(src, params(true, UpmixMode::SurroundMatrix), 6);
        assert_eq!(up.channels().get(), 6);
        let out: Vec<f32> = up.collect();
        assert!(out.iter().map(|s| s.to_bits()).eq(samples.iter().map(|s| s.to_bits())));
    }

    #[test]
    fn surround_matrix_channel_mapping() {
        // 1. Center / mono vocal at 1 kHz: strong FL, FR, and Center; silent SL/SR; negligible LFE.
        let mut proc = UpmixProcessor::new(params(true, UpmixMode::SurroundMatrix), RATE);
        let mono = sine_peak(&mut proc, 1_000.0, [0.8, 0.8]);
        assert!((mono[CH_FL] - 0.8 * MATRIX_FRONT_GAIN).abs() < 0.01, "{mono:?}");
        assert!((mono[CH_FR] - 0.8 * MATRIX_FRONT_GAIN).abs() < 0.01, "{mono:?}");
        assert!((mono[CH_C] - 0.8 * MATRIX_CENTER_GAIN).abs() < 0.02, "{mono:?}");
        assert!(mono[CH_LFE] < 0.01, "1 kHz should not leak into LFE: {mono:?}");
        assert!(mono[CH_SL] < 1e-6 && mono[CH_SR] < 1e-6, "mono should not leak into surrounds: {mono:?}");

        // 2. Hard-panned Left at 1 kHz: strong FL, zero FR, active Center and Surrounds.
        let mut proc = UpmixProcessor::new(params(true, UpmixMode::SurroundMatrix), RATE);
        let left_only = sine_peak(&mut proc, 1_000.0, [0.8, 0.0]);
        assert!((left_only[CH_FL] - 0.8 * MATRIX_FRONT_GAIN).abs() < 0.01, "{left_only:?}");
        assert!(left_only[CH_FR] < 1e-6, "hard-left should not bleed into FR: {left_only:?}");
        assert!(left_only[CH_C] > 0.2, "{left_only:?}");
        assert!(left_only[CH_SL] > 0.2 && left_only[CH_SR] > 0.2, "{left_only:?}");

        // 3. Out-of-phase ambient signal [s, -s] at 1 kHz: zero Center & LFE, strong opposite-polarity surrounds.
        let mut proc = UpmixProcessor::new(params(true, UpmixMode::SurroundMatrix), RATE);
        let side_only = sine_peak(&mut proc, 1_000.0, [0.8, -0.8]);
        assert!(side_only[CH_C] < 1e-6 && side_only[CH_LFE] < 1e-6, "{side_only:?}");
        assert!(side_only[CH_SL] > 0.45 && side_only[CH_SR] > 0.45, "{side_only:?}");

        // 4. Verify surround delay (~12 ms = 576 samples at 48 kHz) on an impulse.
        let mut proc = UpmixProcessor::new(params(true, UpmixMode::SurroundMatrix), RATE);
        let expected_delay = (RATE as f64 * SURROUND_DELAY_MS / 1000.0).round() as usize;
        let mut first_sl_nonzero = None;
        for k in 0..expected_delay + 50 {
            let y = proc.process(if k == 0 { [1.0, -1.0] } else { [0.0, 0.0] });
            if first_sl_nonzero.is_none() && y[CH_SL].abs() > 1e-4 {
                first_sl_nonzero = Some(k);
                assert!((y[CH_SL] + y[CH_SR]).abs() < 1e-6, "SL and SR should have opposite polarity");
            }
        }
        assert_eq!(first_sl_nonzero, Some(expected_delay));
    }

    #[test]
    fn all_channel_stereo_channel_mapping() {
        let mut proc = UpmixProcessor::new(params(true, UpmixMode::AllChannelStereo), RATE);
        let y = proc.process([0.8, -0.2]);
        assert_eq!(y[CH_FL], 0.8);
        assert_eq!(y[CH_FR], -0.2);
        assert_eq!(y[CH_SL], 0.8);
        assert_eq!(y[CH_SR], -0.2);
        assert!((y[CH_C] - 0.3 * FRAC_1_SQRT_2).abs() < 1e-6);

        // Steady-state 1 kHz stereo signal: SL/SR mirror FL/FR and LFE rejects 1 kHz.
        let peaks = sine_peak(&mut proc, 1_000.0, [0.8, 0.4]);
        assert!((peaks[CH_FL] - 0.8).abs() < 0.01);
        assert!((peaks[CH_FR] - 0.4).abs() < 0.01);
        assert!((peaks[CH_SL] - 0.8).abs() < 0.01);
        assert!((peaks[CH_SR] - 0.4).abs() < 0.01);
        assert!((peaks[CH_C] - 0.6 * FRAC_1_SQRT_2).abs() < 0.01);
        assert!(peaks[CH_LFE] < 0.01, "1 kHz should be strongly attenuated in LFE: {peaks:?}");
    }

    #[test]
    fn lfe_low_pass_crossover_behavior() {
        for mode in UpmixMode::ALL {
            let mut proc = UpmixProcessor::new(params(true, mode), RATE);
            let sub_40 = sine_peak(&mut proc, 40.0, [1.0, 1.0])[CH_LFE];
            let cross_90 = sine_peak(&mut proc, 90.0, [1.0, 1.0])[CH_LFE];
            let mid_500 = sine_peak(&mut proc, 500.0, [1.0, 1.0])[CH_LFE];
            let vocal_1k = sine_peak(&mut proc, 1_000.0, [1.0, 1.0])[CH_LFE];

            // 40 Hz passes near full LFE_GAIN.
            assert!(sub_40 > LFE_GAIN * 0.90 && sub_40 <= LFE_GAIN * 1.02, "{mode:?}: 40 Hz = {sub_40}");
            // 90 Hz is ~ -6 dB (0.5x) for 4th-order Linkwitz-Riley.
            assert!((cross_90 / sub_40 - 0.5).abs() < 0.08, "{mode:?}: 90 Hz / 40 Hz = {}", cross_90 / sub_40);
            // 500 Hz and 1 kHz are strongly rejected (> 35 dB down at 1 kHz).
            assert!(mid_500 < sub_40 * 0.05, "{mode:?}: 500 Hz = {mid_500}");
            let db_1k = 20.0 * (vocal_1k / sub_40).log10();
            assert!(db_1k < -35.0, "{mode:?}: 1 kHz LFE rejection was only {db_1k:.1} dB");
        }
    }

    #[test]
    fn gain_safety_and_no_clipping() {
        for mode in UpmixMode::ALL {
            let mut proc = UpmixProcessor::new(params(true, mode), RATE);
            let mut max_peak = 0.0f32;

            // Sines at multiple frequencies and phase relationships.
            for (hz, amp) in [
                (30.0, [1.0, 1.0]),
                (60.0, [1.0, 1.0]),
                (90.0, [1.0, 1.0]),
                (120.0, [1.0, -1.0]),
                (1_000.0, [1.0, 1.0]),
                (1_000.0, [1.0, -1.0]),
                (1_000.0, [1.0, 0.0]),
                (8_000.0, [1.0, -1.0]),
            ] {
                let p = sine_peak(&mut proc, hz, amp);
                for s in p {
                    assert!(s.is_finite());
                    max_peak = max_peak.max(s);
                }
            }

            // Full-scale step, impulse, and pseudo-random white noise.
            let mut seed = 42u32;
            for k in 0..48_000 {
                let stereo = if k < 1_000 {
                    [1.0, 1.0]
                } else if k < 2_000 {
                    [-1.0, 1.0]
                } else {
                    let mut next = || {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
                    };
                    [next(), next()]
                };
                for s in proc.process(stereo) {
                    assert!(s.is_finite());
                    max_peak = max_peak.max(s.abs());
                }
            }
            assert!(max_peak <= 1.0, "{mode:?} clipped with peak {max_peak}");
        }
    }

    #[test]
    fn switching_modes_glides_without_clicking() {
        let p = params(true, UpmixMode::SurroundMatrix);
        let mut proc = UpmixProcessor::new(p.clone(), RATE);
        let w = 2.0 * PI * 200.0 / RATE as f64;
        let tone = |k: usize| [(w * k as f64).sin() as f32 * 0.6, (w * k as f64).cos() as f32 * 0.6];
        for k in 0..4_800 {
            proc.process(tone(k));
        }
        p.set(true, UpmixMode::AllChannelStereo);
        let mut prev = proc.process(tone(4_800));
        for k in 4_801..9_600 {
            let cur = proc.process(tone(k));
            for c in 0..6 {
                assert!((cur[c] - prev[c]).abs() < 0.04, "click on ch {c} at {k}: {} -> {}", prev[c], cur[c]);
            }
            prev = cur;
        }
        assert_eq!(proc.blend, 1.0);
    }

    #[test]
    fn discrete_51_downmix_preserves_center_and_surrounds_without_clipping() {
        // Center-only signal in 6 channels should appear equally on L and R when downmixed to stereo.
        let samples = vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
        let src = rodio::buffer::SamplesBuffer::new(NonZero::new(6).unwrap(), NonZero::new(RATE).unwrap(), samples);
        let up = Upmixer::new(src, params(false, UpmixMode::SurroundMatrix), 2);
        assert_eq!(up.channels().get(), 2);
        let out: Vec<f32> = up.collect();
        assert_eq!(out.len(), 4);
        assert!(out[0] > 0.25 && (out[0] - out[1]).abs() < 1e-6, "center lost: {out:?}");
        assert!(out.iter().all(|s| s.abs() <= 1.0001), "downmix clipped: {out:?}");
    }

    #[test]
    fn nan_recovers_and_silence_avoids_denormals() {
        let mut proc = UpmixProcessor::new(params(true, UpmixMode::SurroundMatrix), RATE);
        let y = proc.process([f32::NAN, 0.5]);
        assert!(y.iter().all(|s| s.is_finite()));
        proc.process([1.0, -1.0]);
        for _ in 0..RATE {
            let out = proc.process([0.0, 0.0]);
            assert!(out.iter().all(|s| s.is_finite()));
        }
        for v in [
            proc.lfe_stage1.z1,
            proc.lfe_stage1.z2,
            proc.lfe_stage2.z1,
            proc.lfe_stage2.z2,
            proc.center_hpf.z1,
            proc.center_hpf.z2,
            proc.surround_hpf.z1,
            proc.surround_hpf.z2,
            proc.surround_lpf.y,
        ] {
            assert!(v == 0.0 || v.is_normal(), "denormal filter state: {v}");
        }
    }

    #[test]
    fn true_51_cache_remembers_known_tracks() {
        let id_yes = "test-51-cache-yes";
        let id_no = "test-51-cache-no";
        assert_eq!(known_true_51(id_yes), None);
        mark_true_51(id_yes, true);
        mark_true_51(id_no, false);
        assert_eq!(known_true_51(id_yes), Some(true));
        assert_eq!(known_true_51(id_no), Some(false));
        // A later stereo fallback must never erase a confirmed 5.1 entry.
        mark_true_51(id_yes, false);
        assert_eq!(known_true_51(id_yes), Some(true));
    }
}
