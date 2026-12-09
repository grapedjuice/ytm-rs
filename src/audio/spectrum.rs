//! The visualizer's bars: how loud the playing song is in each of `BARS` bands, from a
//! band-pass filter per band (log-spaced, 40 Hz up), measured over ~21 ms windows and
//! sent to the UI to smooth and display. Runs only while the visualizer
//! is on (see `Meter`).

use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, Ordering};

pub const BARS: usize = 24;
const LOW_HZ: f32 = 40.0;
const HIGH_HZ: f32 = 16_000.0;
/// Frames per measurement: about 21 ms at 48 kHz.
const WINDOW: u32 = 1024;
/// The quietest band shown, in dB below full scale: anything under it is an empty bar.
const FLOOR_DB: f32 = 60.0;

/// The bars, 0..1 each (f32 bits), for the UI to read.
pub type Bars = [[AtomicU32; BARS]; 2];

/// A band-pass biquad (Audio EQ Cookbook, 0 dB peak gain).
#[derive(Clone, Copy, Default)]
struct BandPass {
    b0: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BandPass {
    fn new(hz: f32, q: f32, rate: f32) -> Self {
        let w = 2.0 * PI * hz / rate;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self { b0: alpha / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - alpha) / a0, ..Default::default() }
    }

    /// b1 is 0 and b2 is -b0 for this filter.
    fn run(&mut self, x: f32) -> f32 {
        let mut y = self.b0 * (x - self.x2) - self.a1 * self.y1 - self.a2 * self.y2;
        // Silence (pause) would otherwise ring it down into denormals, which are slow on x86.
        if y.abs() < 1e-20 {
            y = 0.0;
        }
        (self.x2, self.x1, self.y2, self.y1) = (self.x1, x, self.y1, y);
        y
    }
}

struct Channel {
    bands: [BandPass; BARS],
    power: [f32; BARS],
}

impl Channel {
    fn new(rate: f32) -> Self {
        // Kept under 0.45 of the rate, where the filters stay stable (a 22.05 kHz device).
        let high = HIGH_HZ.min(rate * 0.45);
        let step = (high / LOW_HZ).powf(1.0 / (BARS - 1) as f32);
        let q = step.sqrt() / (step - 1.0);
        let bands = std::array::from_fn(|i| BandPass::new(LOW_HZ * step.powi(i as i32), q, rate));
        Self { bands, power: [0.0; BARS] }
    }

    fn run(&mut self, x: f32) {
        for (band, p) in self.bands.iter_mut().zip(&mut self.power) {
            let y = band.run(x);
            *p += y * y;
        }
    }

    fn publish(&mut self, bars: &[AtomicU32; BARS]) {
        for (p, out) in self.power.iter_mut().zip(bars) {
            let db = 10.0 * (*p / WINDOW as f32 * 2.0).max(1e-12).log10();
            out.store(((db + FLOOR_DB) / FLOOR_DB).clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
            *p = 0.0;
        }
    }
}

pub struct Spectrum {
    mono: Channel,
    sides: Option<[Channel; 2]>,
    channels: usize,
    channel: usize,
    sum: f32,
    pair: [f32; 2],
    frames: u32,
}

impl Spectrum {
    pub fn new(rate: u32, channels: u16, stereo: bool) -> Self {
        Self {
            mono: Channel::new(rate as f32),
            sides: stereo.then(|| std::array::from_fn(|_| Channel::new(rate as f32))),
            channels: channels.max(1) as usize,
            channel: 0,
            sum: 0.0,
            pair: [0.0; 2],
            frames: 0,
        }
    }

    pub fn matches(&self, channels: u16, stereo: bool) -> bool {
        self.channels == channels.max(1) as usize && self.sides.is_some() == stereo
    }

    /// Collect a whole interleaved frame before filtering the average or the stereo pair.
    pub fn push(&mut self, sample: f32, out: &Bars) {
        if self.sides.is_some() {
            if self.channel < 2 {
                self.pair[self.channel] = sample;
            }
        } else {
            self.sum += sample;
        }
        self.channel += 1;
        if self.channel < self.channels {
            return;
        }
        self.channel = 0;
        self.frames += 1;
        let publish = self.frames == WINDOW;
        if let Some(sides) = &mut self.sides {
            if self.channels == 1 {
                self.pair[1] = self.pair[0];
            }
            for ((side, sample), out) in sides.iter_mut().zip(self.pair).zip(out) {
                side.run(sample);
                if publish {
                    side.publish(out);
                }
            }
        } else {
            self.mono.run(self.sum / self.channels as f32);
            self.sum = 0.0;
            if publish {
                self.mono.publish(&out[0]);
            }
        }
        if publish {
            self.frames = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars_for(hz: f32) -> [f32; BARS] {
        let out: Bars = Bars::default();
        let mut s = Spectrum::new(48_000, 2, false);
        for n in 0..48_000 {
            let x = (2.0 * PI * hz * n as f32 / 48_000.0).sin() * 0.5;
            s.push(x, &out);
            s.push(x, &out);
        }
        std::array::from_fn(|i| f32::from_bits(out[0][i].load(Ordering::Relaxed)))
    }

    #[test]
    fn a_tone_lights_its_own_band_most() {
        for hz in [60.0, 1000.0, 8000.0] {
            let bars = bars_for(hz);
            let top = (0..BARS).max_by(|&a, &b| bars[a].total_cmp(&bars[b])).unwrap();
            let centre = LOW_HZ * (HIGH_HZ / LOW_HZ).powf(top as f32 / (BARS - 1) as f32);
            assert!((centre / hz).log2().abs() < 0.5, "{hz} Hz lit the {centre:.0} Hz band: {bars:?}");
            // Far-off bands stay well down.
            assert!(bars[0].min(bars[BARS - 1]) < bars[top] - 0.2, "{hz} Hz: {bars:?}");
        }
    }

    #[test]
    fn stereo_keeps_a_tone_on_its_own_channel() {
        let out = Bars::default();
        let mut meter = Spectrum::new(48_000, 2, true);
        for frame in 0..4096 {
            meter.push((frame as f32 * 0.1).sin(), &out);
            meter.push(0.0, &out);
        }
        assert!(out[0].iter().any(|bar| f32::from_bits(bar.load(Ordering::Relaxed)) > 0.7));
        assert!(out[1].iter().all(|bar| bar.load(Ordering::Relaxed) == 0));
    }

    #[test]
    fn mono_averages_every_channel_before_measuring() {
        let out = Bars::default();
        let mut meter = Spectrum::new(48_000, 6, false);
        for frame in 0..(2 * WINDOW) {
            let tone = (frame as f32 * 0.1).sin();
            // The front pair cancels out. A tone solely in the sixth channel must still register.
            for sample in [tone, -tone, 0.0, 0.0, 0.0, if frame < WINDOW { 0.0 } else { tone }] {
                meter.push(sample, &out);
            }
            if frame == WINDOW - 1 {
                assert!(out[0].iter().all(|bar| bar.load(Ordering::Relaxed) == 0));
            }
        }
        assert!(out[0].iter().any(|bar| f32::from_bits(bar.load(Ordering::Relaxed)) > 0.5));
    }

    #[test]
    fn silence_is_empty_bars() {
        assert!(bars_for(0.0).iter().all(|&v| v == 0.0));
    }

    #[test]
    fn silence_after_a_sound_doesnt_ring_down_into_denormals() {
        let out: Bars = Bars::default();
        let mut s = Spectrum::new(48_000, 1, false);
        s.push(1.0, &out);
        (0..48_000).for_each(|_| s.push(0.0, &out));
        assert!(s.mono.bands.iter().all(|b| [b.y1, b.y2].iter().all(|v| *v == 0.0 || v.is_normal())));
    }
}
