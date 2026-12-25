//! Reverb on everything the app plays, after the equalizer: Dattorro's plate (J. Dattorro,
//! "Effect Design, Part 1", 1997). A short pre-delay, four all-passes that smear the song
//! into a wash, then a loop of two halves feeding each other, each with a delay whose
//! length drifts slowly, so the tail shimmers instead of ringing at fixed pitches, a
//! damping low-pass and a decay. The two sides are read from different places in the
//! loop, so the room is wide. What it adds loses its lows: a reverb's lows are mud.
//!
//! The UI sets `ReverbParams` (one atomic); `Reverb` runs on the device's thread over each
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

    fn shape(self, rate: f32) -> Shape {
        let (decay, damping, pre_ms, gain) = match self {
            Self::Room => (0.2, 0.45, 8.0, 0.57),
            Self::Hall => (0.44, 0.32, 22.0, 0.6),
            Self::BigHall => (0.64, 0.26, MAX_PRE_MS, 0.62),
        };
        Shape { decay, damping, pre: (pre_ms / 1000.0 * rate) as usize, gain }
    }
}

/// What makes a room sound its size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    /// What the loop keeps, taken twice in each half: how long it rings.
    decay: f32,
    /// How soon the highs die out: sooner in a small room.
    damping: f32,
    /// How long before the room answers, in frames.
    pre: usize,
    /// Its level: as loud as the reverb before the plate was in that room.
    gain: f32,
}

/// What the UI wants, read by the device's thread: the amount, 0 to 100, the room, and how
/// long to take getting there (ms; 0 is `RAMP_MS`, for all the way). `ANEW` flips to have the
/// same amount taken again. The default is off.
#[derive(Default)]
pub struct ReverbParams(AtomicU32);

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
        let now = self.0.load(Ordering::Relaxed);
        if anew || now & 0xffff & !ANEW != bits {
            self.0.store(bits | !now & ANEW | over.min(0xffff) << 16, Ordering::Relaxed);
        }
    }
}

/// The plate's lengths at the rate Dattorro gave them for, in samples.
const PLATE_RATE: f64 = 29_761.0;
const DIFFUSERS: [(usize, f32); 4] = [(142, 0.75), (107, 0.75), (379, 0.625), (277, 0.625)];
/// Each half: its drifting all-pass, delay, second all-pass and delay.
const HALVES: [[usize; 4]; 2] = [[672, 4453, 1800, 3720], [908, 4217, 2656, 3163]];
/// How far the drifting all-passes swing (samples at `PLATE_RATE`), and how fast (Hz):
/// the two halves differ, so they don't drift together.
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
/// The longest pre-delay, a big hall's.
const MAX_PRE_MS: f32 = 38.0;
/// Keeps a dying tail out of denormals, which are slow: far below hearing.
const NOT_DENORMAL: f32 = 1e-20;
/// The reverb's level at 100%, and how far the song itself comes down there. The
/// limiter catches what they add up to past full scale.
const MAX_WET: f32 = 0.6;
const DRY_DIP: f32 = 0.25;
/// How long turning it up or down takes, or changing the room: long enough to let a tail
/// go without a click.
const RAMP_MS: f32 = 50.0;

/// A delay line: what went in `n` samples ago comes out. Its buffer is a power of two, so
/// going round it is a mask.
struct Line {
    buf: Vec<f32>,
    at: usize,
    len: usize,
}

impl Line {
    /// `spare`: how much further back than `len` it's ever read.
    fn new(len: usize, spare: usize) -> Self {
        Self { buf: vec![0.0; (len + spare + 1).next_power_of_two()], at: 0, len }
    }

    fn push(&mut self, v: f32) {
        self.at = self.at.wrapping_sub(1) & (self.buf.len() - 1);
        self.buf[self.at] = v;
    }

    /// `n` samples back, 0 being the last pushed.
    fn get(&self, n: usize) -> f32 {
        debug_assert!(n < self.buf.len());
        self.buf[(self.at + n) & (self.buf.len() - 1)]
    }

    /// Between two samples, for a length that drifts.
    fn get_frac(&self, n: f32) -> f32 {
        let i = n as usize;
        lerp(self.get(i), self.get(i + 1), n - i as f32)
    }

    /// A delay as long as the line.
    fn last(&self) -> f32 {
        self.get(self.len - 1)
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smears what goes through without coloring it: Schroeder's all-pass.
struct Diffuser {
    line: Line,
    g: f32,
}

impl Diffuser {
    fn new(len: usize, spare: usize, g: f32) -> Self {
        Self { line: Line::new(len, spare), g }
    }

    fn run(&mut self, x: f32) -> f32 {
        self.smear(x, self.line.last())
    }

    /// `swing`: how much longer it is now, in samples.
    fn run_drifting(&mut self, x: f32, swing: f32) -> f32 {
        self.smear(x, self.line.get_frac((self.line.len - 1) as f32 + swing))
    }

    fn smear(&mut self, x: f32, delayed: f32) -> f32 {
        let w = x - self.g * delayed;
        self.line.push(w);
        delayed + self.g * w
    }
}

/// One of the loop's two halves.
struct Half {
    drift: Diffuser,
    first: Line,
    second: Diffuser,
    last: Line,
    damped: f32,
    phase: f32,
    phase_step: f32,
}

struct Plate {
    pre: Line,
    /// The room it's in, and the one it's changing to, the same once it's there.
    room: Shape,
    next: Shape,
    /// How far along the change is, 0 to 1, and how far it goes per frame.
    fade: f32,
    fade_step: f32,
    band: f32,
    diffusers: [Diffuser; 4],
    halves: [Half; 2],
    /// How far the drifting all-passes swing, in frames.
    drift: f32,
    /// `TAPS`, in frames.
    taps: [[usize; 7]; 2],
    /// Each side's low cut: its last input and output.
    cut: [(f32, f32); 2],
    cut_a: f32,
}

impl Plate {
    fn new(rate: f32, room: Shape) -> Self {
        let scale = rate as f64 / PLATE_RATE;
        let len = |n: usize| ((n as f64 * scale).round() as usize).max(1);
        let drift = DRIFT * scale as f32;
        let half = |i: usize| {
            let [a, b, c, d] = HALVES[i];
            Half {
                // It swings to twice `drift`, read between two samples.
                drift: Diffuser::new(len(a), (drift * 2.0) as usize + 2, -0.7),
                first: Line::new(len(b), 0),
                second: Diffuser::new(len(c), 0, 0.5),
                last: Line::new(len(d), 0),
                damped: 0.0,
                phase: i as f32 * 0.25,
                phase_step: DRIFT_HZ[i] / rate,
            }
        };
        Self {
            pre: Line::new((MAX_PRE_MS / 1000.0 * rate) as usize + 1, 0),
            room,
            next: room,
            fade: 0.0,
            fade_step: 1.0 / (rate * RAMP_MS / 1000.0).max(1.0),
            band: 0.0,
            diffusers: DIFFUSERS.map(|(n, g)| Diffuser::new(len(n), 0, g)),
            halves: [half(0), half(1)],
            drift,
            taps: TAPS.map(|side| side.map(|(_, _, back, _)| (back as f64 * scale) as usize)),
            cut: [(0.0, 0.0); 2],
            cut_a: (-std::f32::consts::TAU * WET_LOW_CUT / rate).exp(),
        }
    }

    /// Another room fades in over `RAMP_MS`, pre-delay and all; one asked for meanwhile
    /// waits its turn, so nothing ever jumps.
    fn run(&mut self, input: f32, want: Shape) -> [f32; 2] {
        if self.room != self.next {
            self.fade += self.fade_step;
            if self.fade >= 1.0 {
                (self.room, self.fade) = (self.next, 0.0);
            }
        } else if self.room != want {
            self.next = want;
        }
        let (a, b, t) = (self.room, self.next, self.fade);
        let (decay, damping, gain) = (lerp(a.decay, b.decay, t), lerp(a.damping, b.damping, t), lerp(a.gain, b.gain, t));

        self.pre.push(input);
        let x = lerp(self.pre.get(a.pre), self.pre.get(b.pre), t);
        self.band += BANDWIDTH * (x - self.band);
        let x = self.diffusers.iter_mut().fold(self.band, |x, d| d.run(x));
        // Each half takes the song and what the other half sent round last time.
        let back = [self.halves[1].last.last() * decay, self.halves[0].last.last() * decay];
        for (h, from) in self.halves.iter_mut().zip(back) {
            h.phase += h.phase_step;
            if h.phase >= 1.0 {
                h.phase -= 1.0;
            }
            let swing = self.drift * (1.0 + (h.phase * std::f32::consts::TAU).sin());
            // Read before it's pushed to, as `last` is.
            let delayed = h.first.last();
            h.first.push(h.drift.run_drifting(x + from, swing));
            h.damped += (1.0 - damping) * (delayed - h.damped);
            h.last.push(h.second.run(h.damped * decay));
        }
        let mut out = [0.0f32; 2];
        for (side, o) in out.iter_mut().enumerate() {
            for (&(half, stage, _, sign), &back) in TAPS[side].iter().zip(&self.taps[side]) {
                let h = &self.halves[half];
                let line = match stage {
                    1 => &h.first,
                    2 => &h.second.line,
                    _ => &h.last,
                };
                *o += sign * line.get(back);
            }
            let (last_in, last_out) = &mut self.cut[side];
            // The cut would let the tail down into denormals again.
            *last_out = self.cut_a * (*last_out + *o - *last_in) + NOT_DENORMAL;
            *last_in = *o;
            *o = *last_out * gain;
        }
        out
    }
}

pub struct Reverb {
    params: Arc<ReverbParams>,
    bits: u32,
    rate: f32,
    /// How far the mix glides per frame. Too little for an f32 to add up, over a long
    /// crossfade.
    step: f64,
    /// The mix it's gliding to, 0 to `MAX_WET`, and where it is.
    want: f64,
    mix: f64,
    room: Shape,
    /// The plate's delay lines, only while it's on.
    plate: Option<Box<Plate>>,
}

impl Reverb {
    pub fn new(params: Arc<ReverbParams>, rate: u32) -> Self {
        let rate = rate.max(1);
        let mut r = Self {
            params,
            bits: u32::MAX,
            rate: rate as f32,
            step: 0.0,
            want: 0.0,
            mix: 0.0,
            room: RoomSize::default().shape(rate as f32),
            plate: None,
        };
        r.read(r.params.0.load(Ordering::Relaxed));
        // A device opened mid-song starts at the setting, not gliding to it.
        r.mix = r.want;
        r
    }

    fn read(&mut self, bits: u32) {
        self.bits = bits;
        self.want = ((bits & 0xff & !ANEW).min(100) as f32 / 100.0 * MAX_WET) as f64;
        let room = RoomSize::ALL.get((bits >> 8 & 0xff) as usize).copied().unwrap_or_default();
        // Going off, what still rings does so in the room it was in.
        if self.want > 0.0 {
            self.room = room.shape(self.rate);
        }
        let frames = |ms: f32| (self.rate * ms / 1000.0).max(1.0) as f64;
        self.step = match bits >> 16 {
            0 => MAX_WET as f64 / frames(RAMP_MS),
            over => (self.want - self.mix).abs() / frames(over as f32),
        };
    }

    /// Adds the room to a frame. False when it's off and done: the frame is as it came.
    pub fn process(&mut self, frame: &mut [f32]) -> bool {
        let bits = self.params.0.load(Ordering::Relaxed);
        if bits != self.bits {
            self.read(bits);
        }
        if self.mix != self.want {
            self.mix = if self.mix < self.want { (self.mix + self.step).min(self.want) } else { (self.mix - self.step).max(self.want) };
        }
        if self.mix == 0.0 {
            self.plate = None;
            return false;
        }
        let (l, r) = match *frame {
            [m] => (m, m),
            [l, r, ..] => (l, r),
            [] => return false,
        };
        let input = (l + r) * 0.5 + NOT_DENORMAL;
        let (rate, room) = (self.rate, self.room);
        let wet = self.plate.get_or_insert_with(|| Box::new(Plate::new(rate, room))).run(input, room);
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
            for _ in 0..4_800 {
                let mut frame = [0.0, 0.0];
                r.process(&mut frame);
                assert!(frame[0].abs() < 1e-3 && frame[1].abs() < 1e-3, "{room:?}: {frame:?}");
            }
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

    /// Another room picked while it plays is that room, pre-delay and all, not only once it's
    /// been off, and picked again before the last change is done, the last one wins.
    #[test]
    fn another_room_mid_song_brings_its_pre_delay() {
        let answers_after = |r: &mut Reverb| {
            (0..10_000)
                .position(|n| {
                    let mut frame = [if n == 0 { 1.0 } else { 0.0 }; 2];
                    r.process(&mut frame);
                    n > 0 && frame[0].abs() + frame[1].abs() > 1e-6
                })
                .unwrap()
        };
        let fresh = RoomSize::ALL.map(|room| answers_after(&mut reverb(100, room).1));
        assert!(fresh[0] < fresh[1] && fresh[1] < fresh[2], "{fresh:?}");
        for (from, to) in [(0, 2), (2, 0), (1, 2)] {
            let (params, mut r) = reverb(100, RoomSize::ALL[from]);
            r.process(&mut [0.0, 0.0]);
            params.set(100, RoomSize::ALL[3 - from - to]);
            (0..100).for_each(|_| _ = r.process(&mut [0.0, 0.0]));
            params.set(100, RoomSize::ALL[to]);
            (0..5_000).for_each(|_| _ = r.process(&mut [0.0, 0.0]));
            assert_eq!(answers_after(&mut r), fresh[to], "{from} to {to}");
        }
    }

    /// Changing the room under a steady tone never clicks. At 350 Hz the two pre-delays are half
    /// a cycle apart, where a jump from one to the other would be at its worst.
    #[test]
    fn another_room_mid_song_never_clicks() {
        let (params, mut r) = reverb(100, RoomSize::Room);
        let turn = std::f32::consts::TAU * 350.0 / 48_000.0;
        // A tone's next frame follows from its last two, however loud it is: what doesn't is a click.
        let (mut last, mut click) = ([0.0f32; 2], 0.0f32);
        for n in 0..96_000 {
            if n >= 48_000 && n % 6_000 == 0 {
                params.set(100, RoomSize::ALL[(n / 6_000 % 2) * 2]);
            }
            let s = (n as f32 * turn).sin() * 0.5;
            let mut frame = [s, s];
            r.process(&mut frame);
            if n >= 24_000 {
                click = click.max((frame[0] - 2.0 * turn.cos() * last[0] + last[1]).abs());
            }
            last = [frame[0], last[0]];
        }
        assert!(click < 0.002, "{click}");
    }

    /// Its lines are long enough for every tap and the whole drift, whatever the device's rate.
    #[test]
    fn it_runs_at_any_rate() {
        for rate in [1, 8_000, 44_100, 192_000, 384_000] {
            let params = Arc::new(ReverbParams::default());
            params.set(100, RoomSize::BigHall);
            let mut r = Reverb::new(params, rate);
            for n in 0..rate.max(1_000) {
                let mut frame = [(n as f32 * 0.37).sin() * 0.5; 2];
                r.process(&mut frame);
                assert!(frame[0].abs() < 4.0, "{rate}: {frame:?}");
            }
        }
    }

    /// Freeverb (Jezar's, public domain), the reverb before the plate, as it was here: what a
    /// listener's saved amount was set by. Gives what the room adds, before `MAX_WET`.
    struct Freeverb {
        combs: [Vec<(Vec<f32>, f32)>; 2],
        allpasses: [Vec<Vec<f32>>; 2],
        n: usize,
        feedback: f32,
        damp: f32,
    }

    impl Freeverb {
        fn new(room: RoomSize) -> Self {
            let (feedback, damp) = match room {
                RoomSize::Room => (0.80, 0.35),
                RoomSize::Hall => (0.88, 0.25),
                RoomSize::BigHall => (0.93, 0.2),
            };
            let line = |len: usize, spread: usize| vec![0.0; ((len + spread) as f64 * 48_000.0 / 44_100.0).round() as usize];
            let combs = [0, 23].map(|spread| [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617].map(|len| (line(len, spread), 0.0)).to_vec());
            let allpasses = [0, 23].map(|spread| [556, 441, 341, 225].map(|len| line(len, spread)).to_vec());
            Self { combs, allpasses, n: 0, feedback, damp }
        }

        fn run(&mut self, l: f32, r: f32) -> [f32; 2] {
            let (n, input) = (self.n, (l + r) * 0.015);
            self.n += 1;
            [0, 1].map(|side| {
                let mut wet = 0.0;
                for (line, store) in &mut self.combs[side] {
                    let at = n % line.len();
                    wet += line[at];
                    *store = line[at] + (*store - line[at]) * self.damp;
                    line[at] = input + *store * self.feedback;
                }
                for line in &mut self.allpasses[side] {
                    let at = n % line.len();
                    let delayed = line[at];
                    line[at] = wet + delayed * 0.5;
                    wet = delayed - wet;
                }
                wet
            })
        }
    }

    /// A click takes as long to die away by 60 dB as it did in Freeverb, in every room, within
    /// a tenth.
    #[test]
    fn it_rings_as_long_as_the_reverb_before_it() {
        let rings = |run: &mut dyn FnMut(f32) -> [f32; 2]| {
            run(1.0);
            let mut left: Vec<f64> = (0..288_000).map(|_| run(0.0).iter().map(|s| (s * s) as f64).sum()).collect();
            // What's still to come, from each frame on.
            for n in (1..left.len()).rev() {
                left[n - 1] += left[n];
            }
            left.iter().position(|e| *e < left[0] * 1e-6).unwrap() as f64 / 48_000.0
        };
        for room in RoomSize::ALL {
            let (_, mut plate) = reverb(100, room);
            let mut before = Freeverb::new(room);
            let now = rings(&mut |s| {
                let mut frame = [s, s];
                plate.process(&mut frame);
                frame
            });
            let was = rings(&mut |s| before.run(s, s));
            println!("{room:?}: {now:.2} s, was {was:.2} s");
            assert!((now / was - 1.0).abs() < 0.1, "{room:?}: {now} {was}");
        }
    }

    /// The plate is as loud as Freeverb was, in every room, for bright and dark songs, so a
    /// saved amount neither jumps nor fades: what comes out within half a dB, and the room
    /// alone within 1.5 dB. At 100%, where they'd differ the most.
    #[test]
    fn it_is_as_loud_as_the_reverb_before_it() {
        const RATE: usize = 48_000;
        // White noise, or pink (Paul Kellet's filter), the same each time.
        fn noise(mut seed: u32, pink: bool) -> impl FnMut() -> f32 {
            let mut lows = [0.0f32; 3];
            move || {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let white = (seed as f32 / u32::MAX as f32 * 2.0 - 1.0) * 0.2;
                if !pink {
                    return white;
                }
                for (low, (keep, add)) in lows.iter_mut().zip([(0.99765, 0.099_046), (0.963, 0.296_516_4), (0.57, 1.052_691_3)]) {
                    *low = *low * keep + white * add;
                }
                (lows.iter().sum::<f32>() + white * 0.1848) * 0.3
            }
        }
        let db = |a: f64, b: f64| 10.0 * (a / b).log10();
        for room in RoomSize::ALL {
            for pink in [false, true] {
                let (_, mut plate) = reverb(100, room);
                let mut before = Freeverb::new(room);
                let (mut left, mut right) = (noise(1, pink), noise(77, pink));
                let dry = 1.0 - DRY_DIP;
                // Of everything, then of the room alone: the plate's, then Freeverb's.
                let mut energy = [[0.0f64; 2]; 2];
                for n in 0..RATE * 7 {
                    let song = [left(), right()];
                    let mut now = song;
                    plate.process(&mut now);
                    let wet = before.run(song[0], song[1]);
                    if n < RATE * 3 {
                        continue;
                    }
                    for side in 0..2 {
                        let song = song[side] * dry;
                        let was = song + wet[side] * MAX_WET;
                        for (e, v) in energy.as_flattened_mut().iter_mut().zip([now[side], was, now[side] - song, was - song]) {
                            *e += (v * v) as f64;
                        }
                    }
                }
                let [all, wet] = energy.map(|[now, was]| db(now, was));
                println!("{room:?} {}: all {all:+.2} dB, room alone {wet:+.2} dB", if pink { "pink" } else { "white" });
                assert!(all.abs() < 0.5 && wet.abs() < 1.5, "{room:?} pink {pink}: {all} {wet}");
            }
        }
    }

    #[test]
    fn rooms_are_saved_by_key() {
        for room in RoomSize::ALL {
            assert_eq!(RoomSize::from_key(room.key()), room);
        }
        assert_eq!(RoomSize::from_key("cathedral"), RoomSize::Room);
    }
}
