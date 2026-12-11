//! Real-time DJ transition DSP: 12 dB/oct bass handoff crossover, resonant filter sweeps,
//! mid-band vocal carve, phrase-aware envelopes, and sample-locked tempo ease.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::planner::MixPlan;

const BASS_CROSSOVER_HZ: f32 = 165.0;
const FILTER_Q: f32 = 0.85;
/// Number of samples between filter coefficient / atomic speed updates to avoid per-sample trig.
const CTRL_INTERVAL_FRAMES: u64 = 64;
const MIN_SILENCE_DENORM: f32 = 1e-24;

#[inline]
fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
fn flush_denorm(x: f32) -> f32 {
    if x.abs() < MIN_SILENCE_DENORM {
        0.0
    } else {
        x
    }
}

/// 2nd-order Transposed Direct Form II biquad per channel.
#[derive(Clone, Debug)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn process(&mut self, x: f32, c: &BiquadCoeffs) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = flush_denorm(c.b1 * x - c.a1 * y + self.z2);
        self.z2 = flush_denorm(c.b2 * x - c.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn hpf_q(cutoff_hz: f32, sample_rate: f32, q: f32) -> Self {
        let fc = cutoff_hz.clamp(15.0, (sample_rate * 0.44).max(20.0));
        let w0 = std::f32::consts::TAU * fc / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.5));
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: ((1.0 + cos_w0) * 0.5) * inv_a0,
            b1: -(1.0 + cos_w0) * inv_a0,
            b2: ((1.0 + cos_w0) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn lpf_q(cutoff_hz: f32, sample_rate: f32, q: f32) -> Self {
        let fc = cutoff_hz.clamp(80.0, (sample_rate * 0.45).max(100.0));
        let w0 = std::f32::consts::TAU * fc / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.5));
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: ((1.0 - cos_w0) * 0.5) * inv_a0,
            b1: (1.0 - cos_w0) * inv_a0,
            b2: ((1.0 - cos_w0) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn peaking_eq(center_hz: f32, sample_rate: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 {
            return Self::bypass();
        }
        let fc = center_hz.clamp(200.0, (sample_rate * 0.40).max(400.0));
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = std::f32::consts::TAU * fc / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.4));
        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + alpha * a) * inv_a0,
            b1: (-2.0 * cos_w0) * inv_a0,
            b2: (1.0 - alpha * a) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha / a) * inv_a0,
        }
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Outgoing {
        hpf_end_hz: f32,
        hold_frac: f32,
        vocal_duck: f32,
    },
    Incoming {
        lpf_start_hz: f32,
        rise_frac: f32,
        b_start_speed: f32,
        tempo_ramp_delay_frames: u64,
        tempo_ramp_frames: u64,
    },
}

/// Real-time Automix stage running inside `Meter` during the transition overlap & tempo ease.
pub struct AutomixFx {
    direction: Direction,
    sample_rate: f32,
    channels: usize,
    dur_frames: u64,
    frame: u64,
    ctrl_countdown: u64,
    bass_handoff: f32,
    bass_alpha: f32,
    /// Two cascaded 1-pole stages per channel -> 12 dB/oct low split whose complement (`s - lp2`) sums cleanly to unity.
    bass_lp1: Vec<f32>,
    bass_lp2: Vec<f32>,
    biquad: Vec<BiquadState>,
    coeffs: BiquadCoeffs,
    vocal_bq: Vec<BiquadState>,
    vocal_coeffs: BiquadCoeffs,
    trim: Option<Arc<AtomicU32>>,
    done: bool,
}

impl AutomixFx {
    pub fn outgoing(plan: &MixPlan, sample_rate: u32, channels: u16) -> Self {
        Self::new(
            Direction::Outgoing {
                hpf_end_hz: plan.a_hpf_hz_end,
                hold_frac: plan.a_hold_frac.clamp(0.20, 0.60),
                vocal_duck: plan.vocal_duck_a.clamp(0.0, 0.50),
            },
            plan,
            None,
            sample_rate,
            channels,
        )
    }

    pub fn incoming(
        plan: &MixPlan,
        trim: Option<Arc<AtomicU32>>,
        sample_rate: u32,
        channels: u16,
    ) -> Self {
        let sr = sample_rate.max(1) as f64;
        let delay_frames = ((plan.tempo_ramp_delay_ms as f64 * sr) / 1000.0).round() as u64;
        let ramp_frames = ((plan.tempo_ramp_ms as f64 * sr) / 1000.0).round() as u64;
        Self::new(
            Direction::Incoming {
                lpf_start_hz: plan.b_lpf_hz_start,
                rise_frac: plan.b_rise_frac.clamp(0.15, 0.45),
                b_start_speed: plan.b_start_speed,
                tempo_ramp_delay_frames: delay_frames,
                tempo_ramp_frames: ramp_frames,
            },
            plan,
            trim,
            sample_rate,
            channels,
        )
    }

    fn new(
        direction: Direction,
        plan: &MixPlan,
        trim: Option<Arc<AtomicU32>>,
        sample_rate: u32,
        channels: u16,
    ) -> Self {
        let sr = sample_rate.max(1) as f32;
        let ch = channels.max(1) as usize;
        let dur_frames = ((plan.duration_ms.max(1) as u64 * sr as u64) / 1000).max(1);
        let bass_alpha = 1.0 - (-std::f32::consts::TAU * BASS_CROSSOVER_HZ / sr).exp();
        let mut fx = Self {
            direction,
            sample_rate: sr,
            channels: ch,
            dur_frames,
            frame: 0,
            ctrl_countdown: 0,
            bass_handoff: plan.bass_handoff_pos.clamp(0.28, 0.72),
            bass_alpha,
            bass_lp1: vec![0.0; ch],
            bass_lp2: vec![0.0; ch],
            biquad: (0..ch).map(|_| BiquadState::new()).collect(),
            coeffs: BiquadCoeffs::bypass(),
            vocal_bq: (0..ch).map(|_| BiquadState::new()).collect(),
            vocal_coeffs: BiquadCoeffs::bypass(),
            trim,
            done: false,
        };
        fx.update_controls();
        fx
    }

    /// True only once an incoming track's fade and tempo ramp have both finished and can bypass.
    pub fn can_bypass(&self) -> bool {
        self.done && matches!(self.direction, Direction::Incoming { .. })
    }

    /// Process one sample at `channel`. Returns `None` once an outgoing track has completely faded.
    pub fn process(&mut self, sample: f32, channel: usize) -> Option<f32> {
        if self.done {
            return match self.direction {
                Direction::Outgoing { .. } => None,
                Direction::Incoming { .. } => Some(sample),
            };
        }
        if channel == 0 {
            if self.ctrl_countdown == 0 {
                self.update_controls();
                self.ctrl_countdown = CTRL_INTERVAL_FRAMES;
            }
            self.ctrl_countdown -= 1;
        }

        let t = (self.frame as f32 / self.dur_frames as f32).clamp(0.0, 1.0);
        let out = match self.direction {
            Direction::Outgoing { hold_frac, .. } => {
                if self.frame >= self.dur_frames {
                    self.done = true;
                    return None;
                }
                let gains = self.outgoing_gains(t, hold_frac);
                self.apply_bands(sample, channel, gains)
            }
            Direction::Incoming { rise_frac, .. } => {
                if t < 1.0 {
                    let gains = self.incoming_gains(t, rise_frac);
                    self.apply_bands(sample, channel, gains)
                } else {
                    sample
                }
            }
        };

        if channel + 1 >= self.channels {
            self.frame += 1;
            self.check_completion();
        }
        Some(out)
    }

    #[inline]
    fn apply_bands(&mut self, s: f32, channel: usize, gains: (f32, f32)) -> f32 {
        let (bass_gain, high_gain) = gains;
        let low = if let (Some(lp1), Some(lp2)) =
            (self.bass_lp1.get_mut(channel), self.bass_lp2.get_mut(channel))
        {
            *lp1 = flush_denorm(*lp1 + self.bass_alpha * (s - *lp1));
            *lp2 = flush_denorm(*lp2 + self.bass_alpha * (*lp1 - *lp2));
            *lp2
        } else {
            0.0
        };
        let high = s - low;
        let swept = if let Some(bq) = self.biquad.get_mut(channel) {
            bq.process(high, &self.coeffs)
        } else {
            high
        };
        let shaped = if let Some(vbq) = self.vocal_bq.get_mut(channel) {
            vbq.process(swept, &self.vocal_coeffs)
        } else {
            swept
        };
        low * bass_gain + shaped * high_gain
    }

    #[inline]
    fn outgoing_gains(&self, t: f32, hold_frac: f32) -> (f32, f32) {
        // Hold rhythmic mids through the incoming bloom, then glide smoothly out.
        let highs = if t <= hold_frac {
            1.0 - 0.12 * smoothstep(t / hold_frac.max(0.05))
        } else {
            let u = ((t - hold_frac) / (1.0 - hold_frac).max(0.05)).clamp(0.0, 1.0);
            0.88 * (u * FRAC_PI_2).cos().max(0.0)
        };
        // Hold strong punchy bass up to `bass_handoff - 0.10`, then swap cleanly in ~2 beats.
        let swap = 1.0 - smoothstep((t - (self.bass_handoff - 0.10)) / 0.20);
        let tail_taper = 1.0 - smoothstep((t - 0.85) / 0.15);
        let bass = (0.94 * swap * tail_taper + 0.06 * highs).clamp(0.0, 1.0);
        (bass, highs)
    }

    #[inline]
    fn incoming_gains(&self, t: f32, rise_frac: f32) -> (f32, f32) {
        // Brisk musical bloom on Beat 1 so the incoming groove enters cleanly, then rise to unity.
        let highs = if t <= rise_frac {
            0.88 * (t / rise_frac.max(0.05) * FRAC_PI_2).sin()
        } else {
            let u = ((t - rise_frac) / (1.0 - rise_frac).max(0.05)).clamp(0.0, 1.0);
            0.88 + 0.12 * smoothstep(u)
        };
        // Tucked smoothly at sample #0 (zero click), then punches cleanly onto the drop beat.
        let entry_soft = smoothstep(t / 0.04);
        let swap = smoothstep((t - (self.bass_handoff - 0.10)) / 0.20);
        let bass = entry_soft * (0.08 + 0.92 * swap);
        (bass, highs)
    }

    fn update_controls(&mut self) {
        let t = (self.frame as f32 / self.dur_frames as f32).clamp(0.0, 1.0);
        match self.direction {
            Direction::Outgoing {
                hpf_end_hz,
                vocal_duck,
                ..
            } => {
                if t <= 0.12 {
                    self.coeffs = BiquadCoeffs::bypass();
                } else {
                    let s = ((t - 0.12) / 0.88).clamp(0.0, 1.0);
                    let fc = 28.0 * (hpf_end_hz / 28.0).powf(s);
                    self.coeffs = BiquadCoeffs::hpf_q(fc, self.sample_rate, FILTER_Q);
                }

                if vocal_duck > 0.01 && t >= 0.08 {
                    let duck_env = smoothstep((t - 0.08) / 0.22);
                    let db = -9.0 * vocal_duck * duck_env;
                    self.vocal_coeffs =
                        BiquadCoeffs::peaking_eq(1250.0, self.sample_rate, 0.80, db);
                } else {
                    self.vocal_coeffs = BiquadCoeffs::bypass();
                }
            }
            Direction::Incoming {
                lpf_start_hz,
                b_start_speed,
                tempo_ramp_delay_frames,
                tempo_ramp_frames,
                ..
            } => {
                if t < 0.60 {
                    let s = (t / 0.60).clamp(0.0, 1.0);
                    let top = (self.sample_rate * 0.44).max(lpf_start_hz);
                    let fc = lpf_start_hz * (top / lpf_start_hz).powf(s);
                    self.coeffs = BiquadCoeffs::lpf_q(fc, self.sample_rate, FILTER_Q);
                } else {
                    self.coeffs = BiquadCoeffs::bypass();
                }

                if let Some(trim) = &self.trim
                    && tempo_ramp_frames > 0
                    && (b_start_speed - 1.0).abs() > 1e-4
                {
                    let cur = if self.frame <= tempo_ramp_delay_frames {
                        b_start_speed
                    } else {
                        let u = ((self.frame - tempo_ramp_delay_frames) as f32
                            / tempo_ramp_frames as f32)
                            .clamp(0.0, 1.0);
                        let ease = 0.5 - 0.5 * (PI * u).cos();
                        b_start_speed + (1.0 - b_start_speed) * ease
                    };
                    trim.store(cur.to_bits(), Ordering::Relaxed);
                }
            }
        }
    }

    fn check_completion(&mut self) {
        match self.direction {
            Direction::Outgoing { .. } => {
                if self.frame >= self.dur_frames {
                    self.done = true;
                }
            }
            Direction::Incoming {
                tempo_ramp_delay_frames,
                tempo_ramp_frames,
                ..
            } => {
                let ramp_end = tempo_ramp_delay_frames.saturating_add(tempo_ramp_frames);
                if self.frame >= self.dur_frames && self.frame >= ramp_end {
                    if let Some(trim) = &self.trim {
                        trim.store(1.0f32.to_bits(), Ordering::Relaxed);
                    }
                    self.done = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan() -> MixPlan {
        MixPlan {
            out_ms: 100_000,
            in_ms: 1_000,
            duration_ms: 4_000,
            b_start_speed: 1.05,
            tempo_ramp_delay_ms: 4_000,
            tempo_ramp_ms: 2_000,
            bass_handoff_pos: 0.5,
            a_hpf_hz_end: 820.0,
            b_lpf_hz_start: 920.0,
            a_hold_frac: 0.45,
            b_rise_frac: 0.25,
            vocal_duck_a: 0.25,
            harm_match: 0.85,
            beat_matched: true,
        }
    }

    #[test]
    fn outgoing_fades_to_zero_and_completes() {
        let plan = sample_plan();
        let mut fx = AutomixFx::outgoing(&plan, 48_000, 2);
        let total = 48_000 * 4;
        let mut last = 1.0f32;
        for _ in 0..total {
            last = fx.process(1.0, 0).unwrap();
            let _ = fx.process(1.0, 1).unwrap();
        }
        assert!(last.abs() < 0.02);
        assert!(fx.process(1.0, 0).is_none());
    }

    #[test]
    fn incoming_ramps_tempo_back_to_unity_and_releases_overhead() {
        let plan = sample_plan();
        let trim = Arc::new(AtomicU32::new(plan.b_start_speed.to_bits()));
        let mut fx = AutomixFx::incoming(&plan, Some(trim.clone()), 48_000, 1);
        for _ in 0..(48_000 * 6) {
            let _ = fx.process(0.5, 0).unwrap();
        }
        assert!(fx.can_bypass());
        let final_trim = f32::from_bits(trim.load(Ordering::Relaxed));
        assert!((final_trim - 1.0).abs() < 1e-4);
    }

    #[test]
    fn bass_handoff_conserves_punch_across_swap() {
        let plan = sample_plan();
        let out_fx = AutomixFx::outgoing(&plan, 48_000, 2);
        let in_fx = AutomixFx::incoming(&plan, None, 48_000, 2);
        let (out_early_bass, _) = out_fx.outgoing_gains(0.25, plan.a_hold_frac);
        let (in_early_bass, _) = in_fx.incoming_gains(0.25, plan.b_rise_frac);
        assert!(out_early_bass > 0.80 && in_early_bass < 0.15);

        let (out_mid_bass, _) = out_fx.outgoing_gains(0.50, plan.a_hold_frac);
        let (in_mid_bass, _) = in_fx.incoming_gains(0.50, plan.b_rise_frac);
        assert!(
            out_mid_bass + in_mid_bass > 0.85,
            "bass energy dipped excessively: {} + {}",
            out_mid_bass,
            in_mid_bass
        );

        let (out_late_bass, _) = out_fx.outgoing_gains(0.75, plan.a_hold_frac);
        let (in_late_bass, _) = in_fx.incoming_gains(0.75, plan.b_rise_frac);
        assert!(in_late_bass > 0.95 && out_late_bass < 0.15);
    }
}
