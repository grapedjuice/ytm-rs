//! Reverb on everything the app plays, after the equalizer: Freeverb (Jezar's, public
//! domain), eight damped combs per side into four all-passes, the right side's a little
//! longer than the left's so the two sides differ.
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

    /// The combs' feedback (how long it rings) and damping (how soon the highs die out:
    /// sooner in a small room).
    fn feedback_damp(self) -> (f32, f32) {
        match self {
            Self::Room => (0.80, 0.35),
            Self::Hall => (0.88, 0.25),
            Self::BigHall => (0.93, 0.2),
        }
    }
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

/// The combs' and all-passes' lengths at 44.1 kHz, in samples: Freeverb's, which share
/// no factors, so their echoes don't pile up on the same moments.
const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
/// How much longer the right side's are.
const SPREAD: usize = 23;
/// What goes into the combs: eight of them add up, each ringing, so it's small.
const INPUT_GAIN: f32 = 0.015;
/// Keeps a dying tail out of denormals, which are slow: far below hearing.
const NOT_DENORMAL: f32 = 1e-20;
/// The reverb's level at 100%, and how far the song itself comes down there. The
/// limiter catches what they add up to past full scale.
const MAX_WET: f32 = 0.6;
const DRY_DIP: f32 = 0.25;
/// How long turning it up or down takes: long enough to let a tail go without a click.
const RAMP_MS: f32 = 50.0;

/// A delay whose output goes back in through a low-pass: one of the room's echoes,
/// losing its highs each time round.
struct Comb {
    line: Vec<f32>,
    at: usize,
    store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self { line: vec![0.0; len], at: 0, store: 0.0 }
    }

    fn run(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.line[self.at];
        self.store = out + (self.store - out) * damp;
        self.line[self.at] = input + self.store * feedback;
        self.at = if self.at + 1 == self.line.len() { 0 } else { self.at + 1 };
        out
    }
}

/// Smears the combs' echoes into a wash without coloring them.
struct Allpass {
    line: Vec<f32>,
    at: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self { line: vec![0.0; len], at: 0 }
    }

    fn run(&mut self, input: f32) -> f32 {
        let delayed = self.line[self.at];
        self.line[self.at] = input + delayed * 0.5;
        self.at = if self.at + 1 == self.line.len() { 0 } else { self.at + 1 };
        delayed - input
    }
}

struct Side {
    combs: [Comb; 8],
    allpasses: [Allpass; 4],
}

impl Side {
    /// `scale` is the rate over 44.1 kHz.
    fn new(scale: f64, spread: usize) -> Self {
        let len = |n: usize| (((n + spread) as f64 * scale).round() as usize).max(1);
        Self { combs: COMBS.map(|n| Comb::new(len(n))), allpasses: ALLPASSES.map(|n| Allpass::new(len(n))) }
    }

    fn run(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let wet = self.combs.iter_mut().map(|c| c.run(input, feedback, damp)).sum();
        self.allpasses.iter_mut().fold(wet, |s, a| a.run(s))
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
    feedback: f32,
    damp: f32,
    /// Both sides' delay lines, only while it's on.
    sides: Option<Box<[Side; 2]>>,
}

impl Reverb {
    pub fn new(params: Arc<ReverbParams>, rate: u32) -> Self {
        let rate = rate.max(1);
        let mut r = Self {
            params,
            bits: u32::MAX,
            scale: rate as f64 / 44_100.0,
            rate: rate as f32,
            step: 0.0,
            want: 0.0,
            mix: 0.0,
            feedback: 0.0,
            damp: 0.0,
            sides: None,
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
            (self.feedback, self.damp) = room.feedback_damp();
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
            self.sides = None;
            return false;
        }
        let (l, r) = match *frame {
            [m] => (m, m),
            [l, r, ..] => (l, r),
            [] => return false,
        };
        let input = (l + r) * INPUT_GAIN + NOT_DENORMAL;
        let (scale, feedback, damp) = (self.scale, self.feedback, self.damp);
        let sides = self.sides.get_or_insert_with(|| Box::new([Side::new(scale, 0), Side::new(scale, SPREAD)]));
        let wet = [sides[0].run(input, feedback, damp), sides[1].run(input, feedback, damp)];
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
        assert!(r.sides.is_none());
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
        assert!(r.sides.is_none());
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

    #[test]
    fn rooms_are_saved_by_key() {
        for room in RoomSize::ALL {
            assert_eq!(RoomSize::from_key(room.key()), room);
        }
        assert_eq!(RoomSize::from_key("cathedral"), RoomSize::Room);
    }
}
