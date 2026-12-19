//! A song's side of Sing: [`Sing`] wraps its decoder on the audio thread, and [`feed`]
//! makes its vocals on a thread of its own.
//!
//! The feeder opens a second decoder over the song's buffer (no second download), decodes
//! up to ~20 s ahead of playback, cuts the audio into the model's segments (25% overlap),
//! has the worker separate each one and overlap-adds the vocals. It hands them on in small
//! blocks, each with the song's own samples alongside, numbered by frame.
//!
//! `Sing` counts the frames it plays, takes the block for where it is, and checks that the
//! block's samples are the ones it's playing before it turns anything down (a seek that
//! didn't land on the same sample would subtract the vocal out of step). It never waits:
//! without the vocal for where it is, it glides back to the song as it is. Off, or at 100%,
//! it passes every sample through untouched.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, bounded};

use crate::stream::Shared;

/// Frames per block handed from the feeder to `Sing`.
pub const BLOCK: usize = 2048;
/// How far ahead of playback the feeder may get.
const AHEAD_SECS: usize = 20;
/// Overlap between segments, as a share of one.
const OVERLAP: f64 = 0.25;
/// The glide when the vocal comes in or out (as `stereo.rs`'s).
const RAMP_MS: f32 = 20.0;
/// Frames between looks at the settings.
const CONTROL_EVERY: u32 = 256;
/// After a jump with the vocal turned down, the song is held silent this long at most while
/// its vocal from there is made, then fades in: the singer doesn't come and go.
const HOLD_SECS: f32 = 0.8;
const FADE_IN_MS: f32 = 60.0;

/// What the user set, and what `Sing` tells the UI and the limiter.
pub struct Ctl {
    on: AtomicBool,
    /// The vocal kept, 0-1, f32 bits.
    level: AtomicU32,
    track_ok: AtomicBool,
    engaged: AtomicBool,
    /// The playing song's vocals didn't line up with it: it's left as it is.
    mismatch: AtomicBool,
    /// How far off the song the vocals were, f32 bits (NaN: nothing new): for the log, which
    /// the audio thread doesn't write to itself.
    lined_up: AtomicU32,
    out_of_step: AtomicU32,
    /// How long a jump waited for its vocal, in ms (negative: it gave up).
    waited: AtomicU32,
    /// The model chosen, by its place in `MODELS`.
    model: AtomicU8,
    /// Counts each turn on or off and each model chosen: a job from before is done with.
    era: AtomicU32,
}

impl Ctl {
    pub const fn new() -> Self {
        const NONE: u32 = 0x7fc0_0000;
        Self {
            on: AtomicBool::new(false),
            level: AtomicU32::new(0x3e99_999a),
            track_ok: AtomicBool::new(true),
            engaged: AtomicBool::new(false),
            mismatch: AtomicBool::new(false),
            lined_up: AtomicU32::new(NONE),
            out_of_step: AtomicU32::new(NONE),
            waited: AtomicU32::new(NONE),
            model: AtomicU8::new(super::DEFAULT_MODEL),
            era: AtomicU32::new(0),
        }
    }
    /// Log what the audio thread noted since the last call (from another thread).
    pub fn log_notes(&self) {
        let take = |a: &AtomicU32| Some(f32::from_bits(a.swap(f32::NAN.to_bits(), Ordering::Relaxed))).filter(|v| !v.is_nan());
        if let Some(off) = take(&self.lined_up) {
            log::debug!("sing: the vocals line up (off by {off:.3}%)");
        }
        if let Some(off) = take(&self.out_of_step) {
            log::warn!("sing: the vocals don't line up with the song (off by {off:.1}%), leaving it as it is");
        }
        if let Some(ms) = take(&self.waited) {
            if ms >= 0.0 {
                log::debug!("sing: after the jump, the vocals were ready in {ms:.0} ms");
            } else {
                log::debug!("sing: after the jump, no vocals within {:.0} ms: the song as it is", -ms);
            }
        }
    }
    pub fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }
    pub fn set_on(&self, on: bool) {
        if self.on.swap(on, Ordering::Relaxed) != on {
            self.era.fetch_add(1, Ordering::Relaxed);
        }
        if !on {
            self.engaged.store(false, Ordering::Relaxed);
            self.mismatch.store(false, Ordering::Relaxed);
        }
    }
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
    pub fn set_level(&self, v: f32) {
        self.level.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
    pub fn model(&self) -> u8 {
        self.model.load(Ordering::Relaxed)
    }
    /// Whether it changed.
    pub fn set_model(&self, i: u8) -> bool {
        let changed = self.model.swap(i, Ordering::Relaxed) != i;
        if changed {
            self.era.fetch_add(1, Ordering::Relaxed);
        }
        changed
    }
    /// Songs drop the jobs they have and start new ones (Sing's files were damaged, or
    /// repaired).
    pub fn renew(&self) {
        self.era.fetch_add(1, Ordering::Relaxed);
    }
    fn era(&self) -> u32 {
        self.era.load(Ordering::Relaxed)
    }
    pub fn track_ok(&self) -> bool {
        self.track_ok.load(Ordering::Relaxed)
    }
    pub fn engaged(&self) -> bool {
        self.engaged.load(Ordering::Relaxed)
    }
    pub fn mismatch(&self) -> bool {
        self.mismatch.load(Ordering::Relaxed)
    }
    /// On, below 100%, but the vocal isn't turned down yet (still being made).
    pub fn preparing(&self) -> bool {
        self.on() && self.level() < 1.0 && self.track_ok() && !self.engaged() && !self.mismatch()
    }
}

/// A run of finished frames: the song's samples and their vocal, interleaved.
pub struct Block {
    /// Its first frame, counted from where the song's decoder was opened.
    pub start: u64,
    pub frames: usize,
    pub mix: Vec<f32>,
    pub voc: Vec<f32>,
}

impl Block {
    fn end(&self) -> u64 {
        self.start + self.frames as u64
    }
}

/// A song's vocals to make, from `start` frames after `base` on.
pub struct Job {
    pub shared: Option<Arc<Shared>>,
    /// Where the song's decoder was opened (and sought to).
    pub base: Duration,
    /// Seek the feeder's decoder to `base`, even to 0 (as the song's was).
    pub seek: bool,
    pub start: u64,
    /// The model to make them with, by its place in `MODELS`.
    pub model: u8,
    /// `Ctl`'s count as it started: once that moves on, this job is done with.
    pub era: u32,
    pub tx: Sender<Block>,
    /// The other end of `tx`: once cancelled, the feeder empties it so the blocks still in
    /// it are freed on its thread, not the audio thread.
    pub drain: Receiver<Block>,
    /// Blocks `Sing` is done with, to fill again.
    pub recycle: Receiver<Block>,
    pub cancel: Arc<AtomicBool>,
    /// The song has started playing: until then, only its first segment is made (a song
    /// queued to follow mustn't take the worker from the one playing).
    pub started: Arc<AtomicBool>,
    pub ctl: &'static Ctl,
}

/// `Sing`'s end of a job.
struct JobEnd {
    rx: Receiver<Block>,
    recycle: Sender<Block>,
    cancel: Arc<AtomicBool>,
    started: Arc<AtomicBool>,
}

impl Drop for JobEnd {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

type Starter = Arc<dyn Fn(Job) + Send + Sync>;

/// Played this long after it opens or seeks, a song is the one playing (not one queued to
/// follow, read a little ahead): only then does it start its vocals' work or tell the UI.
const SETTLE_SECS: f32 = 0.25;

/// A song's decoder with its lead vocal turned down to the Sing level.
pub struct Sing<S> {
    inner: S,
    ctl: &'static Ctl,
    start_job: Starter,
    shared: Option<Arc<Shared>>,
    /// A song Sing can work on (not a podcast or a live stream, a usual layout).
    fits: bool,
    /// Sing is installed (looked at as it plays: it may be installed during the song).
    ready: fn() -> bool,
    /// Not a podcast or live: for the UI.
    content_ok: bool,
    told_ui: bool,
    /// Frames played since it opened or sought, up to `settle`.
    heard: u64,
    settle: u64,
    /// Sought (even to 0): the feeder has to seek the same way.
    sought: bool,
    ch: usize,
    rate: u32,
    /// Where the decoder was opened, and the frame being played since.
    base: Duration,
    pos: u64,
    /// The channel within the frame being played.
    sub: usize,
    job: Option<JobEnd>,
    /// The model the job (or the one that ended) makes its vocals with.
    job_era: u32,
    /// The job ended (the song's end, or the worker failed): no restart before a seek.
    done: bool,
    /// The block covering `pos`, and the one after it.
    cur: Option<Block>,
    ahead: Option<Block>,
    /// The vocal turned down so far (0 = untouched), where it's going, and the step a frame.
    gain: f32,
    want: f32,
    step: f32,
    ramp_frames: u64,
    countdown: u32,
    /// The song's samples vs. the current block's: their difference and size so far.
    err: f32,
    mag: f32,
    /// A block of this job matched what's playing; or one didn't.
    verified: bool,
    misaligned: bool,
    /// The job was dropped for that: no other before a jump, turning it off and on, or
    /// another model.
    gave_up: bool,
    /// After a jump: frames left to hold the song silent for its vocal, frames held so far,
    /// and the song's level coming back (1 = untouched) and its step a frame.
    hold: u64,
    held: u64,
    out: f32,
    out_step: f32,
}

impl<S: rodio::Source> Sing<S> {
    /// `opened_at`: where `inner` was opened (and sought to); `skipped`: how much of it was
    /// already read past before playing (a crossfade's skipped silence).
    pub fn new(inner: S, shared: Option<Arc<Shared>>, opened_at: Duration, skipped: Duration) -> Self {
        Self::with(inner, shared, opened_at, skipped, &super::CTL, Arc::new(super::start_job), super::install::ready)
    }

    fn with(inner: S, shared: Option<Arc<Shared>>, base: Duration, skipped: Duration, ctl: &'static Ctl, start_job: Starter, ready: fn() -> bool) -> Self {
        let (ch, rate) = (inner.channels().get() as usize, inner.sample_rate().get());
        let content_ok = shared.as_ref().is_none_or(|s| !s.feed && s.duration_ms > 0);
        let fits = content_ok && (1..=2).contains(&ch) && rate >= 8000;
        let ramp_frames = (rate as f32 * RAMP_MS / 1000.0).max(1.0);
        let mut s = Self {
            inner,
            ctl,
            start_job,
            shared,
            fits,
            ready,
            content_ok,
            told_ui: false,
            heard: 0,
            settle: (rate as f32 * SETTLE_SECS) as u64,
            sought: false,
            ch,
            rate,
            base,
            pos: (skipped.as_secs_f64() * rate as f64).round() as u64,
            sub: 0,
            job: None,
            job_era: ctl.era(),
            done: false,
            cur: None,
            ahead: None,
            gain: 0.0,
            want: 0.0,
            step: 1.0 / ramp_frames,
            ramp_frames: ramp_frames.ceil() as u64 + 1,
            countdown: 1,
            err: 0.0,
            mag: 0.0,
            verified: false,
            misaligned: false,
            gave_up: false,
            hold: 0,
            held: 0,
            out: 1.0,
            out_step: 1.0 / (rate as f32 * FADE_IN_MS / 1000.0).max(1.0),
        };
        // Sing on: start on its vocals now, so a song queued to follow has them ready.
        if s.fits && ready() && ctl.on() {
            s.begin();
        }
        // Opened mid-song (a jump that needed a new decoder, say), not where a song begins.
        if !base.is_zero() {
            s.hold_for_vocal();
        }
        s
    }

    /// The vocal is to be turned down: a jump waits for it.
    fn wanted(&self) -> bool {
        self.fits && self.ctl.on() && (self.ready)() && self.ctl.level() < 1.0 && !self.misaligned && !self.done
    }

    /// From a new spot: silent until its vocal is in (or `HOLD_SECS`), then fade in.
    fn hold_for_vocal(&mut self) {
        if self.wanted() {
            self.hold = (self.rate as f32 * HOLD_SECS) as u64;
            self.held = 0;
            self.out = 0.0;
        }
    }

    fn begin(&mut self) {
        let cap = (AHEAD_SECS * self.rate as usize).div_ceil(BLOCK);
        let (tx, rx) = bounded(cap);
        let (rtx, rrx) = bounded(cap + 2);
        let cancel = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicBool::new(self.heard >= self.settle));
        let seek = self.sought || !self.base.is_zero();
        self.job_era = self.ctl.era();
        (self.start_job)(Job { shared: self.shared.clone(), base: self.base, seek, start: self.pos, model: self.ctl.model(), era: self.job_era, tx, drain: rx.clone(), recycle: rrx, cancel: cancel.clone(), started: started.clone(), ctl: self.ctl });
        self.job = Some(JobEnd { rx, recycle: rtx, cancel, started });
    }

    /// Drop the job and its blocks: the song as it is until another. The blocks go back to the
    /// feeder, which frees them (and what's left in its channel) on its own thread.
    fn reset(&mut self) {
        for b in [self.cur.take(), self.ahead.take()].into_iter().flatten() {
            self.recycle(b);
        }
        self.job = None;
        self.gain = 0.0;
        self.verified = false;
        self.misaligned = false;
        self.err = 0.0;
        self.mag = 0.0;
    }

    fn recycle(&mut self, b: Block) {
        if let Some(j) = &self.job {
            let _ = j.recycle.try_send(b);
        }
    }

    /// The next block from the feeder, if it's in.
    fn fetch(&mut self) -> Option<Block> {
        if let Some(b) = self.ahead.take() {
            return Some(b);
        }
        let j = self.job.as_ref()?;
        match j.rx.try_recv() {
            Ok(b) => Some(b),
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                self.done = true;
                None
            }
            Err(_) => None,
        }
    }

    /// The block covering `pos`, dropping those behind it.
    fn advance(&mut self) {
        while let Some(b) = self.fetch() {
            if b.end() <= self.pos {
                self.recycle(b);
            } else if b.start > self.pos {
                self.ahead = Some(b);
                return;
            } else {
                self.cur = Some(b);
                return;
            }
        }
    }

    /// The block just played: did its samples match?
    fn finish_block(&mut self) {
        // Loud enough to tell (an average above about -78 dBFS).
        let samples = self.cur.as_ref().map_or(0, |b| b.frames * self.ch) as f32;
        if self.mag > samples * 1.25e-4 {
            if self.err <= self.mag * 0.01 {
                if !self.verified {
                    self.ctl.lined_up.store((100.0 * self.err / self.mag).to_bits(), Ordering::Relaxed);
                }
                self.verified = true;
            } else {
                if !self.misaligned {
                    self.ctl.out_of_step.store((100.0 * self.err / self.mag).to_bits(), Ordering::Relaxed);
                }
                self.misaligned = true;
            }
        }
        self.err = 0.0;
        self.mag = 0.0;
        if let Some(b) = self.cur.take() {
            self.recycle(b);
        }
    }

    /// Follow the settings (on, off, the level).
    fn control(&mut self) {
        // A song queued to follow is read a little ahead: it isn't the one playing yet.
        let playing = self.heard >= self.settle;
        if playing && !self.told_ui {
            self.told_ui = true;
            self.ctl.track_ok.store(self.content_ok, Ordering::Relaxed);
        }
        let on = self.fits && self.ctl.on() && (self.ready)();
        // Turned off and on again, or another model chosen: this job's vocal glides out,
        // then a new one's comes in. (Its feeder may have stopped already, in a pause.)
        let stale = |s: &Self| (s.job.is_some() || s.done) && s.job_era != s.ctl.era();
        // Left at 100%, its feeder waits: once what it had made is played, let the job go,
        // so turning the vocal down starts from here, not from where that feeder stopped.
        let full = self.ctl.level() >= 1.0;
        let used_up = full && self.job.is_some() && self.cur.is_none() && self.ahead.is_none();
        // Its vocals don't line up with the song (it won't get better): once the vocal is all
        // back, the job stops, and the song plays as it is.
        if self.misaligned && self.job.is_some() && self.gain == 0.0 {
            self.reset();
            self.done = true;
            self.gave_up = true;
        }
        // Off: once the vocal is all back, let the job go, so turning it on again starts anew.
        if (!on || stale(self) || used_up) && self.gain == 0.0 && (self.job.is_some() || self.done) {
            self.reset();
            self.done = false;
            self.gave_up = false;
        }
        if on && self.job.is_none() && !self.done && !full {
            self.begin();
        }
        if playing && let Some(j) = &self.job {
            j.started.store(true, Ordering::Relaxed);
        }
        self.want = if on && !self.misaligned && !stale(self) { 1.0 - self.ctl.level() } else { 0.0 };
        if playing {
            self.ctl.engaged.store(self.gain > 0.0 || (self.want > 0.0 && self.verified && self.cur.is_some()), Ordering::Relaxed);
            self.ctl.mismatch.store(on && self.gave_up, Ordering::Relaxed);
        }
    }

    /// At the start of each frame: the block, the settings, the glide's target.
    fn frame(&mut self) {
        if self.cur.as_ref().is_some_and(|b| self.pos >= b.end()) {
            self.finish_block();
        }
        if self.cur.is_none() && self.job.is_some() {
            self.advance();
        }
        self.countdown -= 1;
        if self.countdown == 0 {
            self.countdown = CONTROL_EVERY;
            self.control();
        }
        let target = match &self.cur {
            Some(b) if self.verified && !self.misaligned => {
                // Out before the block ends unless the next one is in.
                let near_end = b.end() - self.pos <= self.ramp_frames;
                if near_end && self.ahead.is_none() {
                    self.ahead = self.job.as_ref().and_then(|j| j.rx.try_recv().ok());
                }
                if near_end && self.ahead.as_ref().is_none_or(|a| a.start != b.end()) { 0.0 } else { self.want }
            }
            _ => 0.0,
        };
        if self.hold > 0 {
            self.hold -= 1;
            self.held += 1;
            let lined_up = self.verified && self.cur.is_some();
            if lined_up {
                // Turned down while still silent: the song comes in without the singer.
                self.gain = target;
            }
            if lined_up || self.hold == 0 || !self.wanted() {
                let ms = self.held as f32 * 1000.0 / self.rate as f32;
                self.ctl.waited.store((if lined_up { ms } else { -ms }).to_bits(), Ordering::Relaxed);
                self.hold = 0;
            }
        } else if self.out < 1.0 {
            self.out = (self.out + self.out_step).min(1.0);
        }
        if self.cur.is_none() {
            // Nothing to subtract: never reached with the glide still up (it ends with the
            // block), but the song is never left with a vocal it doesn't have.
            self.gain = 0.0;
        } else if self.gain < target {
            self.gain = (self.gain + self.step).min(target);
        } else if self.gain > target {
            self.gain = (self.gain - self.step).max(target);
        }
    }
}

impl<S: rodio::Source> Iterator for Sing<S> {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        let x = self.inner.next()?;
        if self.sub == 0 {
            self.frame();
        }
        let out = match &self.cur {
            Some(b) => {
                let k = (self.pos - b.start) as usize * self.ch + self.sub;
                self.err += (x - b.mix[k]).abs();
                self.mag += x.abs();
                if self.gain > 0.0 { x - self.gain * b.voc[k] } else { x }
            }
            None => x,
        };
        let out = if self.out < 1.0 { out * self.out } else { out };
        self.sub += 1;
        if self.sub == self.ch {
            self.sub = 0;
            self.pos += 1;
            if self.heard < self.settle {
                self.heard += 1;
            }
        }
        Some(out)
    }
}

impl<S: rodio::Source> rodio::Source for Sing<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)?;
        // A new spot: vocals from there, by a feeder seeking the same way.
        self.reset();
        self.done = false;
        self.gave_up = false;
        self.base = pos;
        self.sought = true;
        self.pos = 0;
        self.sub = 0;
        self.heard = 0;
        self.countdown = 1;
        self.hold_for_vocal();
        Ok(())
    }
}

/// Raised-cosine fades over `ov` samples at both ends, flat between. Adjacent segments
/// (step = len - ov) fade into each other; the sum is normalized by the weights anyway.
fn ola_window(len: usize, ov: usize) -> Vec<f32> {
    let mut w = vec![1f32; len];
    for i in 0..ov.min(len / 2) {
        let v = (0.5 - 0.5 * (std::f32::consts::PI * (i as f32 + 0.5) / ov as f32).cos()).max(1e-4);
        w[i] = v;
        w[len - 1 - i] = v;
    }
    w
}

/// A segment and its overlap, in frames at `rate`.
pub fn segment(model: &super::Model, rate: u32) -> (usize, usize) {
    let seg = (model.seg_len() as f64 * rate as f64 / super::MODEL_RATE as f64).round() as usize;
    (seg, (seg as f64 * OVERLAP).round() as usize)
}

/// Make a song's vocals (on a `sing-feed` thread).
pub fn feed(job: Job) {
    if let Err(e) = feed_song(&job) {
        log::warn!("sing: {e:#}");
    }
    // No more blocks (`Sing` sees the end), but hold the channels until it lets the job go,
    // freeing the blocks it's done with, then what's left, here.
    drop(job.tx);
    while !job.cancel.load(Ordering::Relaxed) {
        while job.recycle.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(250));
    }
    while job.drain.try_recv().is_ok() || job.recycle.try_recv().is_ok() {}
}

fn feed_song(job: &Job) -> anyhow::Result<()> {
    use rodio::Source;
    let Some(shared) = job.shared.clone() else { return Ok(()) };
    let mut dec = crate::stream::decoder(shared, job.seek)?;
    if job.seek {
        dec.try_seek(job.base).map_err(|e| anyhow::anyhow!("sing: seek: {e}"))?;
    }
    let (ch, rate) = (dec.channels().get() as usize, dec.sample_rate().get());
    // Up to where the song is now, read as it was played: the same samples.
    for i in 0..job.start * ch as u64 {
        if i % 65_536 == 0 && job.cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        if dec.next().is_none() {
            return Ok(());
        }
    }
    let (seg, ov) = segment(&super::MODELS[job.model as usize], rate);
    let gone = || job.cancel.load(Ordering::Relaxed) || !job.ctl.on() || job.ctl.era() != job.era;
    let mut first = true;
    let separate = |l: &[f32], r: &[f32]| {
        // Left at 100%: no work, so the worker goes idle and is stopped. And a song not
        // playing yet waits after its first segment.
        let wait = |first: bool| !gone() && (job.ctl.level() >= 1.0 || (!first && !job.started.load(Ordering::Relaxed)));
        while wait(first) {
            std::thread::sleep(Duration::from_millis(200));
        }
        first = false;
        if gone() {
            anyhow::bail!("cancelled");
        }
        super::separate(rate, l, r, &|| !gone())
    };
    let res = run(&mut dec, ch, seg, ov, job.start, &job.cancel, separate, |b| send(job, b));
    match res {
        Err(e) if gone() => {
            log::debug!("sing: feeder stopped: {e:#}");
            Ok(())
        }
        r => r,
    }
}

/// Hand a block on, waiting while 20 s are queued. `false` once `Sing` has gone.
fn send(job: &Job, b: Block) -> bool {
    // Blocks played: freed here rather than on the audio thread.
    while job.recycle.try_recv().is_ok() {}
    let mut b = b;
    loop {
        if job.cancel.load(Ordering::Relaxed) {
            return false;
        }
        match job.tx.send_timeout(b, Duration::from_millis(250)) {
            Ok(()) => return true,
            Err(crossbeam_channel::SendTimeoutError::Timeout(back)) => b = back,
            Err(_) => return false,
        }
    }
}

/// Separate `src` (interleaved, `ch` channels) segment by segment and hand on the vocals
/// in blocks numbered from `start`. Returns at the song's end, or once `emit` says stop.
#[allow(clippy::too_many_arguments)]
pub fn run(
    src: &mut impl Iterator<Item = f32>,
    ch: usize,
    seg: usize,
    ov: usize,
    start: u64,
    cancel: &AtomicBool,
    mut separate: impl FnMut(&[f32], &[f32]) -> anyhow::Result<(Vec<f32>, Vec<f32>)>,
    mut emit: impl FnMut(Block) -> bool,
) -> anyhow::Result<()> {
    // Whole blocks per step (a little more overlap): a short block mid-song would leave the
    // glide too little room and click.
    let step = if seg - ov >= BLOCK { (seg - ov) / BLOCK * BLOCK } else { seg - ov };
    let win = ola_window(seg, ov);
    let mut mix: Vec<f32> = Vec::with_capacity(seg * ch);
    let (mut acc_l, mut acc_r, mut wsum) = (vec![0f32; seg], vec![0f32; seg], vec![0f32; seg]);
    let (mut l, mut r) = (Vec::with_capacity(seg), Vec::with_capacity(seg));
    let mut at = start;
    let mut eof = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        while !eof && mix.len() < seg * ch {
            match src.next() {
                Some(v) => mix.push(v),
                None => eof = true,
            }
        }
        mix.truncate(mix.len() / ch * ch);
        let n = mix.len() / ch;
        if n == 0 {
            return Ok(());
        }
        l.clear();
        r.clear();
        for f in mix.chunks_exact(ch) {
            l.push(f[0]);
            r.push(f[ch - 1]);
        }
        let (vl, vr) = separate(&l, &r)?;
        anyhow::ensure!(vl.len() == n && vr.len() == n, "sing: a vocal of the wrong length");
        for i in 0..n {
            acc_l[i] += vl[i] * win[i];
            acc_r[i] += vr[i] * win[i];
            wsum[i] += win[i];
        }
        // Final: up to where the next segment starts (all of it at the end).
        let fin = if eof { n } else { step };
        let mut i = 0;
        while i < fin {
            let frames = BLOCK.min(fin - i);
            let mut voc = Vec::with_capacity(frames * ch);
            for k in i..i + frames {
                let (a, b) = (acc_l[k] / wsum[k], acc_r[k] / wsum[k]);
                if ch == 1 {
                    voc.push((a + b) * 0.5);
                } else {
                    voc.extend([a, b]);
                }
            }
            let block = Block { start: at + i as u64, frames, mix: mix[i * ch..(i + frames) * ch].to_vec(), voc };
            if !emit(block) {
                return Ok(());
            }
            i += frames;
        }
        if eof {
            return Ok(());
        }
        mix.drain(..fin * ch);
        for a in [&mut acc_l, &mut acc_r, &mut wsum] {
            a.copy_within(fin.., 0);
            a[seg - fin..].fill(0.0);
        }
        at += fin as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;
    use std::num::NonZero;
    use std::sync::Mutex;

    const RATE: u32 = 8000;

    fn signal(frames: usize, ch: usize) -> Vec<f32> {
        // A tone and some deterministic noise, never silent.
        let mut seed = 12345u32;
        (0..frames * ch)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
                ((i / ch) as f32 * 0.07).sin() * 0.4 + noise * 0.2
            })
            .collect()
    }

    fn ctl() -> &'static Ctl {
        Box::leak(Box::new(Ctl::new()))
    }

    fn buffer(s: &[f32], ch: usize) -> SamplesBuffer {
        SamplesBuffer::new(NonZero::new(ch as u16).unwrap(), NonZero::new(RATE).unwrap(), s.to_vec())
    }

    /// A feeder that, when Sing starts a job, makes all of the song's vocals at once:
    /// `vocal(x)` of each sample, shifted by `shift` frames (a seek that didn't line up).
    fn starter(song: Vec<f32>, ch: usize, vocal: fn(f32) -> f32, shift: usize, jobs: Arc<Mutex<Vec<(Duration, u64)>>>) -> Starter {
        Arc::new(move |job: Job| {
            jobs.lock().unwrap().push((job.base, job.start));
            let base = (job.base.as_secs_f64() * RATE as f64).round() as usize;
            let from = (base + job.start as usize + shift) * ch;
            let mut src = song[from.min(song.len())..].iter().copied();
            let sep = |l: &[f32], r: &[f32]| Ok((l.iter().map(|v| vocal(*v)).collect(), r.iter().map(|v| vocal(*v)).collect()));
            run(&mut src, ch, 5000, 1250, job.start, &job.cancel, sep, |b| job.tx.try_send(b).is_ok()).unwrap();
        })
    }

    type Started = Arc<Mutex<Vec<(Duration, u64)>>>;

    fn sing(song: &[f32], ch: usize, ctl: &'static Ctl, vocal: fn(f32) -> f32, shift: usize) -> (Sing<SamplesBuffer>, Started) {
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let s = Sing::with(buffer(song, ch), None, Duration::ZERO, Duration::ZERO, ctl, starter(song.to_vec(), ch, vocal, shift, jobs.clone()), || true);
        (s, jobs)
    }

    #[test]
    fn off_or_at_100_percent_it_is_the_song_bit_for_bit() {
        let song = signal(RATE as usize * 2, 2);
        for (on, level) in [(false, 0.3), (true, 1.0)] {
            let c = ctl();
            c.set_on(on);
            c.set_level(level);
            let (s, _) = sing(&song, 2, c, |v| v, 0);
            let out: Vec<f32> = s.collect();
            assert_eq!(out.len(), song.len());
            assert!(out.iter().zip(&song).all(|(a, b)| a.to_bits() == b.to_bits()), "on {on}, level {level}");
            assert!(!c.engaged());
        }
        // Not installed, a podcast: never a job.
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let s = Sing::with(buffer(&song, 2), None, Duration::ZERO, Duration::ZERO, c, starter(song.clone(), 2, |v| v, 0, jobs.clone()), || false);
        assert!(s.zip(&song).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(jobs.lock().unwrap().is_empty());
    }

    #[test]
    fn the_vocal_is_turned_down_to_the_level_in_step() {
        // The "vocal" is the whole song: at 30% the song comes out at 30%.
        for ch in [1, 2] {
            let song = signal(RATE as usize * 3, ch);
            let c = ctl();
            c.set_on(true);
            c.set_level(0.3);
            let (s, jobs) = sing(&song, ch, c, |v| v, 0);
            let out: Vec<f32> = s.collect();
            assert_eq!(*jobs.lock().unwrap(), [(Duration::ZERO, 0)]);
            // The first block is checked against the song before anything changes.
            assert!(out[..BLOCK * ch].iter().zip(&song).all(|(a, b)| a == b));
            // Then a 20 ms glide (160 frames at 8 kHz) to 30%, which holds.
            let ramp = (RATE as f32 * RAMP_MS / 1000.0) as usize;
            let from = (BLOCK + ramp + 2) * ch;
            for (i, (o, x)) in out.iter().zip(&song).enumerate().skip(from).take(song.len() - from - BLOCK * ch) {
                assert!((o - 0.3 * x).abs() < 1e-4, "ch {ch} sample {i}: {o} vs {}", 0.3 * x);
            }
            // The glide: the share kept never jumps by more than a step a frame.
            let kept: Vec<f32> = out.iter().zip(&song).step_by(ch).filter(|(_, x)| x.abs() > 0.05).map(|(o, x)| o / x).collect();
            assert!(kept.windows(2).all(|w| (w[1] - w[0]).abs() < 0.1), "ch {ch}");
            assert!(c.engaged());
        }
    }

    #[test]
    fn vocals_out_of_step_with_the_song_are_left_out() {
        let song = signal(RATE as usize * 3, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        // Three frames off.
        let (s, jobs) = sing(&song, 2, c, |v| v, 3);
        assert!(s.zip(&song).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(!c.engaged());
        // It gives up on this song rather than make vocals that won't fit, and says so.
        assert_eq!(jobs.lock().unwrap().len(), 1);
        assert!(c.mismatch() && !c.preparing());
        c.set_on(false);
        assert!(!c.mismatch());
    }

    #[test]
    fn every_block_but_the_last_is_whole_at_any_rate() {
        // A short block mid-song leaves the glide no room: steps are whole blocks.
        let m = &super::super::MODELS[super::super::DEFAULT_MODEL as usize];
        for rate in [44_100, 48_000, 96_000] {
            let (seg, ov) = segment(m, rate);
            let frames = seg * 3 + 1234;
            let mut src = std::iter::repeat_n(0.25f32, frames);
            let mut blocks = Vec::new();
            let sep = |l: &[f32], r: &[f32]| Ok((l.to_vec(), r.to_vec()));
            run(&mut src, 1, seg, ov, 0, &AtomicBool::new(false), sep, |b| {
                blocks.push((b.start, b.frames, b.voc.iter().all(|v| (v - 0.25).abs() < 1e-5)));
                true
            })
            .unwrap();
            let (last, rest) = blocks.split_last().unwrap();
            assert!(rest.iter().all(|b| b.1 == BLOCK), "{rate} Hz");
            assert!(last.1 <= BLOCK && blocks.iter().all(|b| b.2), "{rate} Hz");
            // In order, none missing, up to the end.
            assert!(blocks.windows(2).all(|w| w[0].0 + w[0].1 as u64 == w[1].0), "{rate} Hz");
            assert_eq!(last.0 + last.1 as u64, frames as u64, "{rate} Hz");
        }
    }

    #[test]
    fn without_its_vocal_yet_the_song_plays_as_it_is() {
        // A feeder that never delivers (a slow worker): nothing waits, nothing changes.
        let song = signal(RATE as usize, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        let held = Arc::new(Mutex::new(Vec::new()));
        let h = held.clone();
        let s = Sing::with(buffer(&song, 2), None, Duration::ZERO, Duration::ZERO, c, Arc::new(move |j: Job| h.lock().unwrap().push(j)), || true);
        assert!(s.zip(&song).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(held.lock().unwrap().len(), 1);
        assert!(c.preparing());
    }

    #[test]
    fn a_seek_starts_the_vocals_again_from_there() {
        let song = signal(RATE as usize * 4, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.5);
        let (mut s, jobs) = sing(&song, 2, c, |v| v, 0);
        for _ in 0..RATE {
            s.next();
        }
        rodio::Source::try_seek(&mut s, Duration::from_secs(2)).unwrap();
        let out: Vec<f32> = s.collect();
        assert_eq!(*jobs.lock().unwrap(), [(Duration::ZERO, 0), (Duration::from_secs(2), 0)]);
        let rest = &song[RATE as usize * 2 * 2..];
        assert_eq!(out.len(), rest.len());
        // Silent while its first block is checked, then in at 50%, never with more vocal.
        assert!(out[..BLOCK * 2].iter().all(|v| *v == 0.0));
        let fade = (RATE as f32 * FADE_IN_MS / 1000.0) as usize;
        // (Bar the song's last block: the vocal glides back at its end, as always.)
        let till = out.len() - BLOCK * 2;
        assert!(out[..till].iter().zip(rest).all(|(o, x)| o.abs() <= 0.5 * x.abs() + 1e-4));
        let i = (BLOCK + fade + 10) * 2;
        assert!((out[i] - 0.5 * rest[i]).abs() < 1e-4);
    }

    #[test]
    fn a_jump_waits_a_moment_for_its_vocal_then_plays_on() {
        let song = signal(RATE as usize * 4, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        // Opened mid-song, a feeder that never delivers: silent for `HOLD_SECS`, then the
        // song as it is, faded in.
        let held = Arc::new(Mutex::new(Vec::new()));
        let h = held.clone();
        let s = Sing::with(buffer(&song[RATE as usize * 2..], 2), None, Duration::from_secs(2), Duration::ZERO, c, Arc::new(move |j: Job| h.lock().unwrap().push(j)), || true);
        let out: Vec<f32> = s.collect();
        let hold = (RATE as f32 * HOLD_SECS) as usize;
        let fade = (RATE as f32 * FADE_IN_MS / 1000.0) as usize;
        assert!(out[..(hold - 1) * 2].iter().all(|v| *v == 0.0));
        let from = (hold + fade + 2) * 2;
        assert!(out[from..].iter().zip(&song[RATE as usize * 2 + from..]).all(|(a, b)| a.to_bits() == b.to_bits()));
        // Off, or at 100%: a jump is the song from there at once.
        for (on, level) in [(false, 0.0), (true, 1.0)] {
            c.set_on(on);
            c.set_level(level);
            let (mut s, _) = sing(&song, 2, c, |v| v, 0);
            rodio::Source::try_seek(&mut s, Duration::from_secs(2)).unwrap();
            assert!(s.zip(&song[RATE as usize * 2 * 2..]).all(|(a, b)| a.to_bits() == b.to_bits()), "on {on}, level {level}");
        }
    }

    #[test]
    fn another_model_chosen_mid_song_takes_over_without_a_jump() {
        let song = signal(RATE as usize * 4, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.3);
        let models = Arc::new(Mutex::new(Vec::new()));
        let (m, jobs) = (models.clone(), Arc::new(Mutex::new(Vec::new())));
        let inner = starter(song.clone(), 2, |v| v, 0, jobs.clone());
        let start: Starter = Arc::new(move |j: Job| {
            m.lock().unwrap().push(j.model);
            inner(j)
        });
        let mut s = Sing::with(buffer(&song, 2), None, Duration::ZERO, Duration::ZERO, c, start, || true);
        let mut out: Vec<f32> = s.by_ref().take(RATE as usize * 2 * 2).collect();
        let first = c.model();
        assert!(c.set_model(1 - first));
        out.extend(s.by_ref());
        // The new model's job starts where the song is, once the old vocal has glided out.
        assert_eq!(*models.lock().unwrap(), [first, 1 - first]);
        assert!(jobs.lock().unwrap()[1].1 > RATE as u64 * 2);
        // No jump on the way: the share kept moves a glide step a frame at most.
        let kept: Vec<f32> = out.iter().zip(&song).step_by(2).filter(|(_, x)| x.abs() > 0.05).map(|(o, x)| o / x).collect();
        assert!(kept.windows(2).all(|w| (w[1] - w[0]).abs() < 0.1));
        // And it's down to the level again with the new one.
        let i = out.len() - (BLOCK + 10) * 2;
        assert!((out[i] - 0.3 * song[i]).abs() < 1e-4);
    }

    /// Like `starter`, but the first job makes only `first_secs` of vocals: its feeder
    /// then waits for good (`hang`, as at 100%) or stops (as when Sing was turned off).
    fn cut_starter(song: Vec<f32>, first_secs: usize, hang: bool, jobs: Started) -> Starter {
        let kept = Arc::new(Mutex::new(Vec::new()));
        Arc::new(move |job: Job| {
            let n = jobs.lock().unwrap().len();
            jobs.lock().unwrap().push((job.base, job.start));
            let from = job.start as usize * 2;
            let to = if n == 0 { (from + first_secs * RATE as usize * 2).min(song.len()) } else { song.len() };
            let mut src = song[from.min(to)..to].iter().copied();
            let sep = |l: &[f32], r: &[f32]| Ok((l.to_vec(), r.to_vec()));
            run(&mut src, 2, 5000, 1250, job.start, &job.cancel, sep, |b| job.tx.try_send(b).is_ok()).unwrap();
            if n == 0 && hang {
                kept.lock().unwrap().push(job.tx.clone());
            }
        })
    }

    #[test]
    fn turned_down_after_a_while_at_100_percent_it_starts_from_where_the_song_is() {
        let song = signal(RATE as usize * 8, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        let jobs: Started = Arc::new(Mutex::new(Vec::new()));
        let start = cut_starter(song.clone(), 2, true, jobs.clone());
        let mut s = Sing::with(buffer(&song, 2), None, Duration::ZERO, Duration::ZERO, c, start, || true);
        let mut out: Vec<f32> = s.by_ref().take(RATE as usize * 2).collect();
        c.set_level(1.0);
        out.extend(s.by_ref().take(RATE as usize * 2 * 3));
        // Its feeder stopped at 2 s; the song is at 4 s now.
        c.set_level(0.0);
        out.extend(s.by_ref());
        let jobs = jobs.lock().unwrap();
        assert_eq!(jobs.len(), 2, "{jobs:?}");
        assert!(jobs[1].1 >= RATE as u64 * 4 && jobs[1].1 < RATE as u64 * 4 + CONTROL_EVERY as u64, "{jobs:?}");
        // And the vocal is out again soon after, not left in for the rest of the song.
        let i = (RATE as usize * 4 + BLOCK * 2 + 400) * 2;
        assert!(out[i].abs() < 1e-4, "{}", out[i]);
    }

    #[test]
    fn off_and_on_again_while_paused_starts_a_new_job() {
        let song = signal(RATE as usize * 6, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        let jobs: Started = Arc::new(Mutex::new(Vec::new()));
        // The first feeder saw Sing off and stopped after what it had made.
        let start = cut_starter(song.clone(), 2, false, jobs.clone());
        let mut s = Sing::with(buffer(&song, 2), None, Duration::ZERO, Duration::ZERO, c, start, || true);
        let mut out: Vec<f32> = s.by_ref().take(RATE as usize * 2).collect();
        // Paused (nothing played): off, then on again.
        c.set_on(false);
        c.set_on(true);
        out.extend(s.by_ref());
        assert_eq!(jobs.lock().unwrap().len(), 2);
        let i = out.len() - (BLOCK + 10) * 2;
        assert!(out[i].abs() < 1e-4, "the vocal is out to the end: {}", out[i]);
    }

    #[test]
    fn turned_on_mid_song_it_starts_where_the_song_is() {
        let song = signal(RATE as usize * 3, 2);
        let c = ctl();
        c.set_level(0.0);
        let (mut s, jobs) = sing(&song, 2, c, |v| v, 0);
        let mut out = Vec::new();
        for _ in 0..RATE as usize * 2 {
            out.push(s.next().unwrap());
        }
        c.set_on(true);
        out.extend(s.by_ref());
        let (base, start) = jobs.lock().unwrap()[0];
        assert_eq!(base, Duration::ZERO);
        // Picked up at the next look at the settings.
        assert!(start >= RATE as u64 && start < RATE as u64 + CONTROL_EVERY as u64);
        // And the vocal (all of it, at 0%) is out after the check and the glide.
        let i = (start as usize + BLOCK + 400) * 2;
        assert!(out[i].abs() < 1e-4, "{}", out[i]);
        assert!(out[..RATE as usize * 2].iter().zip(&song).all(|(a, b)| a == b));
    }

    #[test]
    fn off_and_on_again_starts_anew_from_where_the_song_is() {
        let song = signal(RATE as usize * 4, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        let (mut s, jobs) = sing(&song, 2, c, |v| v, 0);
        let mut out = Vec::new();
        for _ in 0..RATE as usize * 2 {
            out.push(s.next().unwrap());
        }
        c.set_on(false);
        for _ in 0..RATE as usize * 2 {
            out.push(s.next().unwrap());
        }
        c.set_on(true);
        out.extend(s.by_ref());
        let jobs = jobs.lock().unwrap();
        assert_eq!(jobs.len(), 2);
        let start = jobs[1].1;
        assert!(start >= 2 * RATE as u64 && start < 2 * RATE as u64 + CONTROL_EVERY as u64, "{start}");
        // Off, the song as it is (after the glide back); on again, the vocal out again.
        let off = (RATE as usize + 400) * 2..RATE as usize * 4;
        assert!(out[off.clone()].iter().zip(&song[off]).all(|(a, b)| a == b));
        let i = (start as usize + BLOCK + 400) * 2;
        assert!(out[i].abs() < 1e-4, "{}", out[i]);
    }

    #[test]
    fn installed_while_a_song_plays_it_starts_on_it() {
        static READY: AtomicBool = AtomicBool::new(false);
        let song = signal(RATE as usize * 2, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let mut s = Sing::with(buffer(&song, 2), None, Duration::ZERO, Duration::ZERO, c, starter(song.clone(), 2, |v| v, 0, jobs.clone()), || READY.load(Ordering::Relaxed));
        for _ in 0..RATE {
            s.next();
        }
        assert!(jobs.lock().unwrap().is_empty());
        READY.store(true, Ordering::Relaxed);
        s.by_ref().for_each(drop);
        assert_eq!(jobs.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_song_queued_to_follow_leaves_the_playing_one_be() {
        // Read a little ahead (as the tempo stage does), it neither starts its work past the
        // first segment nor tells the UI or the limiter anything.
        let song = signal(RATE as usize * 2, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        c.track_ok.store(false, Ordering::Relaxed);
        c.engaged.store(true, Ordering::Relaxed);
        let held = Arc::new(Mutex::new(Vec::new()));
        let h = held.clone();
        let mut s = Sing::with(buffer(&song, 2), None, Duration::ZERO, Duration::ZERO, c, Arc::new(move |j: Job| h.lock().unwrap().push(j)), || true);
        for _ in 0..1024 * 2 {
            s.next();
        }
        let started = held.lock().unwrap()[0].started.clone();
        assert!(!started.load(Ordering::Relaxed));
        assert!(!c.track_ok() && c.engaged());
        // Then it plays.
        for _ in 0..RATE as usize {
            s.next();
        }
        assert!(started.load(Ordering::Relaxed));
        assert!(c.track_ok() && !c.engaged());
    }

    #[test]
    fn a_song_sing_cant_have_tells_the_ui_and_the_limiter() {
        let song = signal(RATE as usize, 2);
        let c = ctl();
        c.set_on(true);
        c.set_level(0.0);
        c.engaged.store(true, Ordering::Relaxed);
        // A live stream (no length).
        let live = crate::stream::Shared::new(0, 0, None, crate::stream::Format::from_opus(false), None, false);
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let s = Sing::with(buffer(&song, 2), Some(live), Duration::ZERO, Duration::ZERO, c, starter(song.clone(), 2, |v| v, 0, jobs.clone()), || true);
        assert!(s.zip(&song).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(jobs.lock().unwrap().is_empty());
        assert!(!c.track_ok() && !c.engaged() && !c.preparing());
    }

    #[test]
    fn overlap_add_hands_on_every_frame_once_in_order() {
        for (ch, frames, start) in [(2, 10_000, 0), (1, 3_333, 7), (2, 999, 0), (2, 1000, 0)] {
            let song = signal(frames, ch);
            let mut src = song.iter().copied();
            let mut blocks = Vec::new();
            let sep = |l: &[f32], r: &[f32]| Ok((l.iter().map(|v| v * 0.5).collect(), r.iter().map(|v| v * 0.25).collect()));
            run(&mut src, ch, 1000, 250, start, &AtomicBool::new(false), sep, |b| {
                blocks.push(b);
                true
            })
            .unwrap();
            let mut next = start;
            let mut mix = Vec::new();
            let mut voc = Vec::new();
            for b in &blocks {
                assert_eq!(b.start, next);
                assert!(b.frames <= BLOCK);
                next += b.frames as u64;
                mix.extend_from_slice(&b.mix);
                voc.extend_from_slice(&b.voc);
            }
            assert_eq!(next - start, frames as u64);
            assert_eq!(mix, song);
            for (i, (v, x)) in voc.iter().zip(&song).enumerate() {
                let want = match ch {
                    1 => x * 0.375,
                    _ if i % 2 == 0 => x * 0.5,
                    _ => x * 0.25,
                };
                assert!((v - want).abs() < 1e-5, "ch {ch} frames {frames} at {i}: {v} vs {want}");
            }
        }
    }
}
