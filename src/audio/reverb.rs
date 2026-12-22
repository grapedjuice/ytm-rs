//! Reverb on everything the app plays, after the equalizer: Dattorro's plate (J. Dattorro,
//! "Effect Design, Part 1", 1997). A short pre-delay, four all-passes that smear the song
//! into a wash, then a loop of two halves feeding each other, each with a delay whose
//! length drifts slowly, so the tail shimmers instead of ringing at fixed pitches, a
//! damping low-pass and a decay. The two sides are read from different places in the
//! loop, so the room is wide. What it adds loses its lows: a reverb's lows are mud.
//!
//! The bass boost is here too, before the room: a low shelf under 100 Hz, up to +10 dB,
//! on every channel of the song itself. It glides to what's asked, so moving it never
//! clicks, and costs nothing once it's back at 0.
//!
//! The UI sets `ReverbParams` (an atomic each); `Reverb` runs on the device's thread over each
//! frame. After the mixer, both songs of a crossfade are in the same room, and a seek or
//! a new song lets the last one ring out, as a room would. Turning it up or down glides
//! over `RAMP_MS`. At 0% it costs nothing: once its mix is down, frames pass as they are
//! and its delay lines are let go. Only the front pair of a surround device gets it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// How long it rings: about a second, two and three.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoomSize {
    #[default]
    Room,
    Hall,
    BigHall,
}

impl RoomSize {
    pub const ALL: [Self; 3] = [Self::Room, Self::Hall, Self::BigHall];

    pub fn label(self) -> &'static str {
        match self {
            Self::Room => crate::tr!("settings-reverb-room"),
            Self::Hall => crate::tr!("settings-reverb-hall"),
            Self::BigHall => crate::tr!("settings-reverb-big-hall"),
        }
    }

    /// As saved.
    pub fn key(self) -> &'static str {
        match self {
            Self::Room => "room",
            Self::Hall => "hall",
            Self::BigHall => "big_hall",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL.into_iter().find(|r| r.key() == key).unwrap_or_default()
    }

    /// The loop's decay (how long it rings), its damping (how soon the highs die out:
    /// sooner in a small room) and the pre-delay, in ms, before the room answers.
    fn shape(self) -> (f32, f32, f32) {
        match self {
            Self::Room => (0.55, 0.45, 8.0),
            Self::Hall => (0.74, 0.32, 22.0),
            Self::BigHall => (0.86, 0.26, 38.0),
        }
    }
}

/// What the UI wants, read by the device's thread: the amount, 0 to 100, the room, and how
/// long to take getting there (ms; 0 is `RAMP_MS`, for all the way). `ANEW` flips to have the
/// same amount taken again. And the bass boost, 0 to 100. The default is off.
#[derive(Default)]
pub struct ReverbParams {
    bits: AtomicU32,
    bass: AtomicU32,
}

/// Over the amount's bits.
const ANEW: u32 = 0x80;

impl ReverbParams {
    #[cfg(test)]
    pub fn set(&self, amount: u8, room: RoomSize) {
        self.set_over(amount, room, 0, false);
    }

    /// Set every frame: the same again leaves a glide under way alone, unless it's `anew`,
    /// for another song.
    pub fn set_over(&self, amount: u8, room: RoomSize, over: u32, anew: bool) {
        let bits = amount.min(100) as u32 | (room as u32) << 8;
        let now = self.bits.load(Ordering::Relaxed);
        if anew || now & 0xffff & !ANEW != bits {
            self.bits.store(bits | !now & ANEW | over.min(0xffff) << 16, Ordering::Relaxed);
        }
    }

    pub fn set_bass(&self, amount: u8) {
        self.bass.store(amount.min(100) as u32, Ordering::Relaxed);
    }

    fn bass_db(&self) -> f32 {
        self.bass.load(Ordering::Relaxed).min(100) as f32 / 100.0 * MAX_BASS_DB
    }
}

/// The plate's lengths at the rate Dattorro gave them for, in samples.
const PLATE_RATE: f64 = 29_761.0;
const DIFFUSERS: [(usize, f32); 4] = [(142, 0.75), (107, 0.75), (379, 0.625), (277, 0.625)];
/// Each half: its drifting all-pass, delay, second all-pass and delay.
const HALVES: [[usize; 4]; 2] = [[672, 4453, 1800, 3720], [908, 4217, 2656, 3163]];
/// How far the drifting all-passes swing (samples at `PLATE_RATE`), and how fast (Hz):
/// the two halves differ, so their drifts never line up.
const DRIFT: f32 = 12.0;
const DRIFT_HZ: [f32; 2] = [0.53, 0.71];
/// Where each side is read from, Dattorro's: (half, stage, samples back, sign). Stages 1
/// and 3 are the delays, 2 the second all-pass.
const TAPS: [[(usize, usize, usize, f32); 7]; 2] = [
    [(1, 1, 266, 1.0), (1, 1, 2974, 1.0), (1, 2, 1913, -1.0), (1, 3, 1996, 1.0), (0, 1, 1990, -1.0), (0, 2, 187, -1.0), (0, 3, 1066, -1.0)],
    [(0, 1, 353, 1.0), (0, 1, 3627, 1.0), (0, 2, 1228, -1.0), (0, 3, 2673, 1.0), (1, 1, 2111, -1.0), (1, 2, 335, -1.0), (1, 3, 121, -1.0)],
];
/// A one-pole low-pass on what goes in: bright, but the harshest highs stay out.
const BANDWIDTH: f32 = 0.72;
/// What the room adds loses what's below this, in Hz.
const WET_LOW_CUT: f32 = 180.0;
/// The plate's own level, to sit where the song is.
const WET_GAIN: f32 = 0.9;
/// Keeps a dying tail out of denormals, which are slow: far below hearing.
const NOT_DENORMAL: f32 = 1e-20;
/// The reverb's level at 100%, and how far the song itself comes down there. The
/// limiter catches what they add up to past full scale.
const MAX_WET: f32 = 0.6;
const DRY_DIP: f32 = 0.3;
/// How long turning it up or down takes: long enough to let a tail go without a click.
const RAMP_MS: f32 = 50.0;
/// The bass boost at 100%, in dB, and where its shelf is.
const MAX_BASS_DB: f32 = 10.0;
const BASS_HZ: f32 = 100.0;
/// How often (frames) the shelf follows a change, and how far each time (dB): from 0 to
/// full in about 45 ms.
const BASS_EVERY: u32 = 32;
const BASS_STEP_DB: f32 = 0.15;

/// A delay line: what went in `n` samples ago comes out.
struct Line {
    buf: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1) + 1], at: 0 }
    }

    fn push(&mut self, v: f32) {
        self.at = if self.at == 0 { self.buf.len() - 1 } else { self.at - 1 };
        self.buf[self.at] = v;
    }

    /// `n` samples back, 0 being the last pushed.
    fn get(&self, n: usize) -> f32 {
        let n = n.min(self.buf.len() - 1);
        self.buf[(self.at + n) % self.buf.len()]
    }

    /// Between two samples, for a length that drifts.
    fn get_frac(&self, n: f32) -> f32 {
        let i = n.floor();
        let f = n - i;
        let i = i as usize;
        self.get(i) * (1.0 - f) + self.get(i + 1) * f
    }

    /// A delay as long as the line.
    fn last(&self) -> f32 {
        self.get(self.buf.len() - 2)
    }
}

/// Smears what goes through without coloring it: Schroeder's all-pass.
struct Diffuser {
    line: Line,
    len: f32,
    g: f32,
}

impl Diffuser {
    fn new(len: usize, g: f32) -> Self {
        // Room for the drift at any rate up to 192 kHz.
        Self { line: Line::new(len + 200), len: len as f32, g }
    }

    /// `swing`: how much longer it is now, in samples.
    fn run(&mut self, x: f32, swing: f32) -> f32 {
        let d = self.line.get_frac((self.len + swing - 1.0).max(0.0));
        let w = x - self.g * d;
        self.line.push(w);
        d + self.g * w
    }
}

/// One of the loop's two halves.
struct Half {
    drift: Diffuser,
    first: Line,
    first_len: usize,
    second: Diffuser,
    last: Line,
    damped: f32,
    phase: f32,
    phase_step: f32,
}

struct Plate {
    pre: Line,
    pre_len: usize,
    band: f32,
    diffusers: [Diffuser; 4],
    halves: [Half; 2],
    /// Each side's low cut: its last input and output.
    cut: [(f32, f32); 2],
    cut_a: f32,
}

impl Plate {
    fn new(scale: f64, rate: f32, pre_ms: f32) -> Self {
        let len = |n: usize| ((n as f64 * scale).round() as usize).max(1);
        let half = |i: usize| {
            let [a, b, c, d] = HALVES[i];
            Half {
                drift: Diffuser::new(len(a), -0.7),
                first: Line::new(len(b)),
                first_len: len(b),
                second: Diffuser::new(len(c), 0.5),
                last: Line::new(len(d)),
                damped: 0.0,
                phase: i as f32 * 0.25,
                phase_step: DRIFT_HZ[i] / rate,
            }
        };
        let pre_len = ((pre_ms / 1000.0 * rate) as usize).max(1);
        Self {
            pre: Line::new(pre_len),
            pre_len,
            band: 0.0,
            diffusers: DIFFUSERS.map(|(n, g)| Diffuser::new(len(n), g)),
            halves: [half(0), half(1)],
            cut: [(0.0, 0.0); 2],
            cut_a: (-std::f32::consts::TAU * WET_LOW_CUT / rate).exp(),
        }
    }

    /// `scale` is the rate over `PLATE_RATE`.
    fn run(&mut self, input: f32, decay: f32, damping: f32, scale: f32) -> [f32; 2] {
        self.pre.push(input);
        let x = self.pre.get(self.pre_len - 1);
        self.band += BANDWIDTH * (x - self.band);
        let x = self.diffusers.iter_mut().fold(self.band, |x, d| d.run(x, 0.0));
        // Each half takes the song and what the other half sent round last time.
        let back = [self.halves[1].last.last() * decay, self.halves[0].last.last() * decay];
        for (h, from) in self.halves.iter_mut().zip(back) {
            h.phase = (h.phase + h.phase_step) % 1.0;
            let swing = DRIFT * scale * (1.0 + (h.phase * std::f32::consts::TAU).sin());
            let a = h.drift.run(x + from, swing);
            h.first.push(a);
            let delayed = h.first.get(h.first_len - 1);
            h.damped += (1.0 - damping) * (delayed - h.damped);
            let b = h.second.run(h.damped * decay, 0.0);
            h.last.push(b);
        }
        let tap = |half: usize, stage: usize, at: usize| {
            let at = (at as f32 * scale) as usize;
            let h = &self.halves[half];
            match stage {
                1 => h.first.get(at),
                2 => h.second.line.get(at),
                _ => h.last.get(at),
            }
        };
        let mut out = [0.0f32; 2];
        for (side, taps) in TAPS.iter().enumerate() {
            out[side] = taps.iter().map(|&(h, s, at, sign)| sign * tap(h, s, at)).sum::<f32>() * 0.6;
        }
        for (o, (last_in, last_out)) in out.iter_mut().zip(self.cut.iter_mut()) {
            let y = self.cut_a * (*last_out + *o - *last_in);
            *last_in = *o;
            *last_out = y;
            *o = y;
        }
        out
    }
}

/// The bass boost: a low shelf (from R. Bristow-Johnson's cookbook), one per channel,
/// gliding to what's asked.
struct Bass {
    rate: f32,
    want_db: f32,
    db: f32,
    count: u32,
    coef: [f32; 5],
    /// Each channel's last two inputs and outputs.
    state: Vec<[f32; 4]>,
}

impl Bass {
    fn new(rate: f32) -> Self {
        Self { rate, want_db: 0.0, db: 0.0, count: 0, coef: [1.0, 0.0, 0.0, 0.0, 0.0], state: Vec::new() }
    }

    fn shelf(&mut self) {
        let a = 10f32.powf(self.db / 40.0);
        let w = std::f32::consts::TAU * BASS_HZ / self.rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / 2.0 * std::f32::consts::SQRT_2;
        let sq = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos + sq);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos - sq);
        let a0 = (a + 1.0) + (a - 1.0) * cos + sq;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos);
        let a2 = (a + 1.0) + (a - 1.0) * cos - sq;
        self.coef = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
    }

    /// False while it's off: the frame is as it came.
    fn process(&mut self, frame: &mut [f32]) -> bool {
        if self.db == 0.0 && self.want_db == 0.0 {
            self.state.clear();
            return false;
        }
        if self.count == 0 && self.db != self.want_db {
            self.db = if self.db < self.want_db { (self.db + BASS_STEP_DB).min(self.want_db) } else { (self.db - BASS_STEP_DB).max(self.want_db) };
            self.shelf();
        }
        self.count = (self.count + 1) % BASS_EVERY;
        if self.state.len() != frame.len() {
            self.state = vec![[0.0; 4]; frame.len()];
        }
        let [b0, b1, b2, a1, a2] = self.coef;
        for (s, st) in frame.iter_mut().zip(self.state.iter_mut()) {
            let [x1, x2, y1, y2] = *st;
            let y = b0 * *s + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2 + NOT_DENORMAL;
            *st = [*s, x1, y, y1];
            *s = y;
        }
        true
    }
}

pub struct Reverb {
    params: Arc<ReverbParams>,
    bits: u32,
    scale: f64,
    rate: f32,
    /// How far the mix glides per frame. Too little for an f32 to add up, over a long
    /// crossfade.
    step: f64,
    /// The mix it's gliding to, 0 to `MAX_WET`, and where it is.
    want: f64,
    mix: f64,
    decay: f32,
    damping: f32,
    pre_ms: f32,
    /// The plate's delay lines, only while it's on.
    plate: Option<Box<Plate>>,
    bass: Bass,
}

impl Reverb {
    pub fn new(params: Arc<ReverbParams>, rate: u32) -> Self {
        let rate = rate.max(1);
        let mut r = Self {
            params,
            bits: u32::MAX,
            scale: rate as f64 / PLATE_RATE,
            rate: rate as f32,
            step: 0.0,
            want: 0.0,
            mix: 0.0,
            decay: 0.0,
            damping: 0.0,
            pre_ms: 0.0,
            plate: None,
            bass: Bass::new(rate as f32),
        };
        r.read(r.params.bits.load(Ordering::Relaxed));
        // A device opened mid-song starts at the setting, not gliding to it.
        r.mix = r.want;
        r.bass.want_db = r.params.bass_db();
        r.bass.db = r.bass.want_db;
        if r.bass.db != 0.0 {
            r.bass.shelf();
        }
        r
    }

    fn read(&mut self, bits: u32) {
        self.bits = bits;
        self.want = ((bits & 0xff & !ANEW).min(100) as f32 / 100.0 * MAX_WET) as f64;
        let room = RoomSize::ALL.get((bits >> 8 & 0xff) as usize).copied().unwrap_or_default();
        // Going off, what still rings does so in the room it was in.
        if self.want > 0.0 {
            let pre = self.pre_ms;
            (self.decay, self.damping, self.pre_ms) = room.shape();
            // Its pre-delay is built in: a new room's starts over once it's quiet.
            if pre != self.pre_ms && self.mix == 0.0 {
                self.plate = None;
            }
        }
        let frames = |ms: f32| (self.rate * ms / 1000.0).max(1.0) as f64;
        self.step = match bits >> 16 {
            0 => MAX_WET as f64 / frames(RAMP_MS),
            over => (self.want - self.mix).abs() / frames(over as f32),
        };
    }

    /// Adds the bass and the room to a frame. False when both are off and done: the frame
    /// is as it came.
    pub fn process(&mut self, frame: &mut [f32]) -> bool {
        let bits = self.params.bits.load(Ordering::Relaxed);
        if bits != self.bits {
            self.read(bits);
        }
        self.bass.want_db = self.params.bass_db();
        let bassed = self.bass.process(frame);
        if self.mix != self.want {
            self.mix = if self.mix < self.want { (self.mix + self.step).min(self.want) } else { (self.mix - self.step).max(self.want) };
        }
        if self.mix == 0.0 {
            self.plate = None;
            return bassed;
        }
        let (l, r) = match *frame {
            [m] => (m, m),
            [l, r, ..] => (l, r),
            [] => return bassed,
        };
        let input = (l + r) * 0.5 + NOT_DENORMAL;
        let (scale, rate, pre_ms) = (self.scale, self.rate, self.pre_ms);
        let plate = self.plate.get_or_insert_with(|| Box::new(Plate::new(scale, rate, pre_ms)));
        let wet = plate.run(input, self.decay, self.damping, scale as f32).map(|w| w * WET_GAIN);
        let mix = self.mix as f32;
        let dry = 1.0 - DRY_DIP * mix / MAX_WET;
        match frame {
            [m] => *m = *m * dry + mix * (wet[0] + wet[1]) * 0.5,
            [l, r, ..] => {
                *l = *l * dry + mix * wet[0];
                *r = *r * dry + mix * wet[1];
            }
            [] => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reverb(amount: u8, room: RoomSize) -> (Arc<ReverbParams>, Reverb) {
        let params = Arc::new(ReverbParams::default());
        params.set(amount, room);
        (params.clone(), Reverb::new(params, 48_000))
    }

    #[test]
    fn off_leaves_frames_alone_and_keeps_nothing() {
        let (_, mut r) = reverb(0, RoomSize::Hall);
        let mut frame = [0.3, -0.7];
        assert!(!r.process(&mut frame));
        assert_eq!(frame, [0.3, -0.7]);
        assert!(r.plate.is_none());
    }

    /// A click rings on after it, longer in a bigger room.
    #[test]
    fn a_click_rings_on_longer_in_a_bigger_room() {
        let tail = |room| {
            let (_, mut r) = reverb(100, room);
            let mut energy = 0.0;
            for n in 0..96_000 {
                let mut frame = [if n == 0 { 1.0 } else { 0.0 }; 2];
                r.process(&mut frame);
                if n >= 48_000 {
                    energy += frame[0] * frame[0] + frame[1] * frame[1];
                }
            }
            energy
        };
        let (room, hall, big) = (tail(RoomSize::Room), tail(RoomSize::Hall), tail(RoomSize::BigHall));
        assert!(room > 0.0 && room < hall && hall < big, "{room} {hall} {big}");
    }

    /// Turned off, it glides out over `RAMP_MS`, then lets its delay lines go and
    /// leaves frames alone again.
    #[test]
    fn turned_off_it_glides_out_then_lets_go() {
        let (params, mut r) = reverb(50, RoomSize::Hall);
        let music = |n: usize| (n as f32 * 0.37).sin() * 0.5;
        for n in 0..4_800 {
            r.process(&mut [music(n), music(n + 1)]);
        }
        params.set(0, RoomSize::Hall);
        let mut frames = 0;
        while r.process(&mut [0.0, 0.0]) {
            frames += 1;
            assert!(frames < 4_800);
        }
        // Half the way at 50%: 25 ms at 48 kHz.
        assert!((1_150..=1_250).contains(&frames), "{frames}");
        assert!(r.plate.is_none());
        let mut frame = [0.25, 0.5];
        assert!(!r.process(&mut frame));
        assert_eq!(frame, [0.25, 0.5]);
    }

    /// Into a song with another reverb, it takes the crossfade's length.
    #[test]
    fn over_a_crossfade_it_glides_the_whole_way() {
        let (params, mut r) = reverb(50, RoomSize::Hall);
        params.set_over(0, RoomSize::Room, 2000, false);
        for _ in 0..48_000 {
            r.process(&mut [0.1, 0.1]);
            // As the UI does, every frame.
            params.set_over(0, RoomSize::Room, 0, false);
        }
        assert!((r.mix as f32 - 0.25 * MAX_WET).abs() < 0.01, "{}", r.mix);
        for _ in 0..48_100 {
            r.process(&mut [0.1, 0.1]);
        }
        assert_eq!(r.mix, 0.0);
    }

    /// The crossfade cut off by another song, what's left of its glide goes quickly.
    #[test]
    fn another_song_cuts_a_glide_short() {
        let (params, mut r) = reverb(50, RoomSize::Hall);
        params.set_over(0, RoomSize::Room, 12_000, true);
        (0..4800).for_each(|_| _ = r.process(&mut [0.1, 0.1]));
        assert!(r.mix > 0.28);
        params.set_over(0, RoomSize::Room, 0, true);
        (0..4800).for_each(|_| _ = r.process(&mut [0.1, 0.1]));
        assert_eq!(r.mix, 0.0);
    }

    #[test]
    fn a_small_change_over_a_long_crossfade_gets_there() {
        let params = Arc::new(ReverbParams::default());
        params.set(100, RoomSize::Hall);
        let mut r = Reverb::new(params.clone(), 96_000);
        params.set_over(95, RoomSize::Hall, 12_000, false);
        (0..12 * 96_000 + 100).for_each(|_| _ = r.process(&mut [0.1, 0.1]));
        assert_eq!(r.mix, r.want);
        assert!((r.mix - 0.57).abs() < 0.001, "{}", r.mix);
    }

    /// Turned on, it starts at nothing: the first frame is the song as it was.
    #[test]
    fn turned_on_it_fades_in() {
        let (params, mut r) = reverb(0, RoomSize::Room);
        params.set(100, RoomSize::BigHall);
        let mut frame = [0.5, 0.5];
        assert!(r.process(&mut frame));
        assert!((frame[0] - 0.5).abs() < 0.001, "{frame:?}");
    }

    /// A loud song, then silence, in every room: nothing blows up or hums, and the room
    /// has died away ten seconds after.
    #[test]
    fn it_stays_bounded_and_dies_away() {
        for room in RoomSize::ALL {
            let (_, mut r) = reverb(100, room);
            let mut most = 0.0f32;
            for n in 0..720_000 {
                let s = if n < 240_000 { (n as f32 * 0.05).sin() * 0.9 } else { 0.0 };
                let mut frame = [s, s];
                r.process(&mut frame);
                assert!(frame[0].is_finite() && frame[1].is_finite());
                most = most.max(frame[0].abs()).max(frame[1].abs());
            }
            assert!(most < 4.0, "{room:?}: {most}");
            let mut frame = [0.0, 0.0];
            r.process(&mut frame);
            assert!(frame[0].abs() < 1e-3, "{room:?}: {frame:?}");
        }
    }

    /// The two sides differ: the room is wide, even for a song in mono.
    #[test]
    fn the_sides_differ() {
        let (_, mut r) = reverb(100, RoomSize::Hall);
        let mut apart = 0.0;
        for n in 0..48_000 {
            let mut frame = [if n % 4_800 == 0 { 1.0 } else { 0.0 }; 2];
            r.process(&mut frame);
            apart += (frame[0] - frame[1]).abs();
        }
        assert!(apart > 1.0, "{apart}");
    }

    /// The room's lows are cut: a deep hum gets far less of it than a voice does.
    #[test]
    fn the_room_has_no_mud() {
        let wet = |hz: f32| {
            let (_, mut r) = reverb(100, RoomSize::Hall);
            let mut energy = 0.0;
            for n in 0..96_000 {
                let s = if n < 48_000 { (n as f32 * std::f32::consts::TAU * hz / 48_000.0).sin() * 0.5 } else { 0.0 };
                let mut frame = [s, s];
                r.process(&mut frame);
                if n >= 48_000 {
                    energy += frame[0] * frame[0];
                }
            }
            energy
        };
        let (low, mid) = (wet(40.0), wet(800.0));
        assert!(low < mid * 0.25, "{low} {mid}");
    }

    /// The bass boost raises a low tone and leaves a high one nearly alone; off, the
    /// frames pass as they are.
    #[test]
    fn bass_boost_lifts_the_lows_only() {
        let level = |bass: u8, hz: f32| {
            let params = Arc::new(ReverbParams::default());
            params.set_bass(bass);
            let mut r = Reverb::new(params, 48_000);
            let mut peak = 0.0f32;
            for n in 0..48_000 {
                let s = (n as f32 * std::f32::consts::TAU * hz / 48_000.0).sin() * 0.25;
                let mut frame = [s, s];
                r.process(&mut frame);
                if n > 24_000 {
                    peak = peak.max(frame[0].abs());
                }
            }
            peak
        };
        let (low, low_boosted) = (level(0, 50.0), level(100, 50.0));
        let (high, high_boosted) = (level(0, 5_000.0), level(100, 5_000.0));
        assert!(low_boosted > low * 2.5, "{low} {low_boosted}");
        assert!((high_boosted / high - 1.0).abs() < 0.05, "{high} {high_boosted}");
        let mut r = Reverb::new(Arc::new(ReverbParams::default()), 48_000);
        let mut frame = [0.3, -0.2];
        assert!(!r.process(&mut frame));
        assert_eq!(frame, [0.3, -0.2]);
    }

    /// Turned up, the bass comes in over a few ms rather than at once: no click.
    #[test]
    fn bass_boost_glides_in() {
        let params = Arc::new(ReverbParams::default());
        let mut r = Reverb::new(params.clone(), 48_000);
        params.set_bass(100);
        let mut frame = [0.1, 0.1];
        r.process(&mut frame);
        assert!(r.bass.db > 0.0 && r.bass.db < 1.0, "{}", r.bass.db);
        for _ in 0..48_000 {
            let mut frame = [0.1, 0.1];
            r.process(&mut frame);
        }
        assert_eq!(r.bass.db, MAX_BASS_DB);
    }

    #[test]
    fn rooms_are_saved_by_key() {
        for room in RoomSize::ALL {
            assert_eq!(RoomSize::from_key(room.key()), room);
        }
        assert_eq!(RoomSize::from_key("cathedral"), RoomSize::Room);
    }
}
