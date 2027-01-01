//! A bass boost on everything the app plays, between the equalizer and the reverb: one low
//! shelf, from the Audio EQ Cookbook (Robert Bristow-Johnson), on top of the equalizer's
//! own bands.
//!
//! The UI sets `BassParams` (one atomic); `Bass` runs on the device's thread over each
//! frame. It glides to a new amount, and at 0% frames pass as they are.

use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// The middle of the shelf's slope.
const HZ: f64 = 100.0;
/// The boost at 100%. The limiter catches what it lifts past full scale.
const MAX_DB: f64 = 10.0;
/// How long a change takes, unless it's told to take longer.
const RAMP_MS: u32 = 150;
/// The filter moves this often, in frames: often enough to go unheard.
const BLOCK: u32 = 32;
/// Keeps the filter's delays out of denormals, which are slow: far below hearing.
const NOT_DENORMAL: f64 = 1e-20;

/// What the UI wants, read by the device's thread: the amount, 0 to 100, and over it how
/// long to take getting there (ms). `ANEW` flips to have the same amount taken again. The
/// default is off.
#[derive(Default)]
pub struct BassParams(AtomicU32);

const ANEW: u32 = 0x80;

impl BassParams {
    /// Set every frame: the same again leaves a glide under way alone, unless it's `anew`,
    /// for another song.
    pub fn set_over(&self, amount: u8, over: u32, anew: bool) {
        let amount = amount.min(100) as u32;
        let now = self.0.load(Ordering::Relaxed);
        if anew || now & 0x7f != amount {
            self.0.store(amount | !now & ANEW | over.min(0xffff) << 16, Ordering::Relaxed);
        }
    }
}

/// The boost itself, owned by the device's stream.
pub struct Bass {
    params: Arc<BassParams>,
    rate: f64,
    seen: u32,
    /// A change glides from `from` to `target` (dB), `step` of `steps` blocks along.
    from: f64,
    target: f64,
    step: u32,
    steps: u32,
    db: f64,
    /// The next frame's place in its block.
    at: u32,
    /// b0, b1, b2, a1, a2, with a0 = 1.
    coefs: [f64; 5],
    /// Per channel: the filter's two delays.
    state: Vec<[f64; 2]>,
    /// False at 0 dB once the filter has rung out: frames pass as they are.
    active: bool,
}

impl Bass {
    pub fn new(params: Arc<BassParams>, rate: u32, channels: u16) -> Self {
        let state = vec![[0.0; 2]; channels.max(1) as usize];
        let mut bass = Self { params, rate: rate.max(1) as f64, seen: 0, from: 0.0, target: 0.0, step: 0, steps: 0, db: 0.0, at: 0, coefs: [1.0, 0.0, 0.0, 0.0, 0.0], state, active: false };
        // A device opened mid-song starts at the setting, not gliding up to it.
        bass.read(bass.params.0.load(Ordering::Relaxed));
        bass.step = bass.steps;
        bass.db = bass.target;
        bass.design();
        bass
    }

    /// Takes the setting, and starts gliding to it from wherever it is now.
    fn read(&mut self, params: u32) {
        self.seen = params;
        self.from = self.db;
        self.target = (params & 0x7f) as f64 / 100.0 * MAX_DB;
        self.step = 0;
        let ms = (params >> 16).max(RAMP_MS) as f64;
        self.steps = if self.target == self.from { 0 } else { (ms / 1000.0 * self.rate / BLOCK as f64).ceil() as u32 };
        self.active |= self.target != 0.0;
    }

    fn design(&mut self) {
        let a = 10f64.powf(self.db / 40.0);
        let (sin, cos) = (TAU * HZ / self.rate).sin_cos();
        // 2 √A α, with the steepest slope that doesn't overshoot.
        let slope = 2.0 * a.sqrt() * sin * FRAC_1_SQRT_2;
        let (up, down) = (a + 1.0, a - 1.0);
        let a0 = up + down * cos + slope;
        self.coefs = [a * (up - down * cos + slope), 2.0 * a * (down - up * cos), a * (up - down * cos - slope), -2.0 * (down + up * cos), up + down * cos - slope].map(|c| c / a0);
    }

    /// False while it's off: the frame is as it came.
    pub fn process(&mut self, frame: &mut [f32]) -> bool {
        let params = self.params.0.load(Ordering::Relaxed);
        if params != self.seen {
            self.read(params);
        }
        if !self.active {
            return false;
        }
        if self.at == 0 {
            if self.step < self.steps {
                self.step += 1;
                self.db = self.from + (self.target - self.from) * (self.step as f64 / self.steps as f64);
                self.design();
            } else if self.db == 0.0 && self.state.iter().flatten().all(|d| d.abs() < 1e-7) {
                // Flat, it lets its delays die away on their own.
                self.state.fill([0.0; 2]);
                self.active = false;
                return false;
            }
        }
        self.at = (self.at + 1) % BLOCK;
        let [b0, b1, b2, a1, a2] = self.coefs;
        for (s, d) in frame.iter_mut().zip(&mut self.state) {
            let x = *s as f64 + NOT_DENORMAL;
            let y = b0 * x + d[0];
            *d = [b1 * x - a1 * y + d[1], b2 * x - a2 * y];
            *s = y as f32;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn at(amount: u8) -> (Arc<BassParams>, Bass) {
        let params = Arc::new(BassParams::default());
        params.set_over(amount, 0, false);
        (params.clone(), Bass::new(params, RATE, 2))
    }

    fn tone(n: u32, hz: f32) -> f32 {
        (n as f32 * std::f32::consts::TAU * hz / RATE as f32).sin() * 0.25
    }

    #[test]
    fn lifts_the_lows_only() {
        let level = |hz: f32| {
            let (_, mut bass) = at(100);
            let peak = (0..RATE).map(|n| {
                let mut frame = [tone(n, hz); 2];
                assert!(bass.process(&mut frame));
                assert_eq!(frame[0], frame[1]);
                if n > RATE / 2 { frame[0].abs() } else { 0.0 }
            });
            20.0 * (peak.fold(0.0, f32::max) / 0.25).log10()
        };
        assert!((level(20.0) - MAX_DB as f32).abs() < 0.3, "{}", level(20.0));
        assert!((level(100.0) - MAX_DB as f32 / 2.0).abs() < 0.3, "{}", level(100.0));
        assert!(level(2_000.0).abs() < 0.1, "{}", level(2_000.0));
    }

    /// Turned up and back off mid-song, it glides both ways, then leaves the frames alone.
    #[test]
    fn glides_and_leaves_no_trace_once_off() {
        let (params, mut bass) = at(0);
        let mut frame = [0.3, -0.2];
        assert!(!bass.process(&mut frame));
        assert_eq!(frame, [0.3, -0.2]);
        let mut last = tone(0, 50.0);
        for n in 0..3 * RATE {
            match n {
                0 => params.set_over(100, 0, false),
                RATE => params.set_over(0, 0, false),
                _ => {}
            }
            let mut frame = [tone(n, 50.0); 2];
            let on = bass.process(&mut frame);
            assert_eq!(on, bass.active);
            // At its loudest, the tone itself moves 0.0052 a frame.
            assert!((frame[0] - last).abs() < 0.006, "a click at {n}");
            last = frame[0];
            if n == RATE - 1 {
                assert_eq!(bass.db, MAX_DB);
            }
        }
        assert!(!bass.active);
        assert_eq!(last, tone(3 * RATE - 1, 50.0));
    }

    #[test]
    fn takes_as_long_as_the_crossfade() {
        let (params, mut bass) = at(0);
        params.set_over(100, 2_000, true);
        for _ in 0..RATE {
            // Set again every frame of the app's: the glide goes on.
            params.set_over(100, 0, false);
            bass.process(&mut [0.1; 2]);
        }
        assert!((bass.db - MAX_DB / 2.0).abs() < 0.1, "{}", bass.db);
        // Skipped to mid-crossfade: now it's quick.
        params.set_over(100, 0, true);
        for _ in 0..RATE / 4 {
            bass.process(&mut [0.1; 2]);
        }
        assert_eq!(bass.db, MAX_DB);
    }
}
