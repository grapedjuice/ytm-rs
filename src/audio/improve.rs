//! A song that started from one place going on, in the middle of it, from a better one: the
//! file of one of the user's sources, which took longer to come than a play waits; or,
//! where the stream it plays from was refused partway, from another one that goes on.
//!
//! Everything that takes time is done on a thread of its own (`prepare`): the new decoder
//! is opened and placed a few seconds ahead of where the song is, and waits there until
//! enough of the file past that spot is in memory. The audio thread only swaps the two as
//! the song gets to the spot, with a crossfade too short to hear.
//!
//! The two may have been cut a little differently (a moment more silence before the music,
//! say): they're lined up by what they sound like first (`align`), or not gone over at all.
//! From the switch on, the position is the new file's, as everything after it (a seek, its
//! length, where it ends and the next song follows on) goes by that file: a song with half
//! a second more before the music shows half a second more played, in sound it goes on
//! where it was. Lyrics are timed to no one file, and stay within that much.

use super::*;
use crate::quality::{Origin, StreamInfo};

mod align;

/// A better stream of the song playing as `generation` (`AudioCmd::Improve`), handed back
/// (`declined`) if it's never gone over to.
pub struct Better {
    pub generation: u64,
    pub shared: Arc<Shared>,
    /// Whether it's still to be used: not once its source is switched off, say.
    pub wanted: Box<dyn Fn() -> bool + Send>,
    /// Told once the song plays from it, and what it played from before that.
    pub taken: Taken,
    /// Given it back if the song never goes over to it: for the play to be picked up from,
    /// should what plays stop, or for its download to be stopped.
    pub declined: Box<dyn FnOnce(Arc<Shared>) + Send>,
}

type Taken = Box<dyn FnOnce(&Arc<Shared>) + Send>;

/// The new decoder, ready for the mixer.
pub(super) type Song = Box<tempo::Tempo<crate::sing::Sing<TrackDecoder>>>;

/// How far ahead of the song the new decoder is placed: the time there is to fill the
/// memory past it. Doubled each time that wasn't enough.
const LEAD: Duration = Duration::from_secs(3);
/// How much past that spot has to be in memory (or all there is): enough to ride out a
/// source that stalls for a moment, which the stream it takes over from may not have had.
const IN_HAND: Duration = Duration::from_secs(10);
/// How much of the song has to be left at the switch, for it to be worth one, and to stay
/// clear of the next song's crossfade or gapless handoff.
const MIN_LEFT: Duration = Duration::from_secs(20);
/// How far apart the two lengths may be. The same recording off a record and off YouTube
/// differs by its silence, a second or two; further apart it may be another cut of the song,
/// where the same position is another place in it.
const LENGTHS: Duration = Duration::from_secs(3);
/// How much higher a compressed source's bitrate has to be: under that, with another codec,
/// it may well sound no better.
const HIGHER: f32 = 1.5;
/// Long enough to hide that the two don't line up to the sample, too short to hear.
pub(super) const FADE_MS: u32 = 30;
/// A song sought this many times while it's being prepared (an A-B loop of a few seconds,
/// say) is left as it is.
const TRIES: u32 = 20;
/// How many spots the two are tried to be lined up at (`align::Unsure::Here`), and how far
/// apart they are.
const ALIGN_TRIES: u32 = 4;
const ALIGN_NEXT: Duration = Duration::from_secs(4);
/// `Improving::offset` before it's known.
const UNKNOWN: i64 = i64::MIN;

/// `at` in the new file, `offset` µs later (`align::offset`).
fn shifted(at: Duration, offset: i64) -> Option<Duration> {
    let us = at.as_micros() as i64 + offset;
    (us >= 0).then(|| Duration::from_micros(us as u64))
}

/// Whether a song playing from `now` gains from going over to `new`.
fn gains(now: &Shared, new: &Shared) -> bool {
    let lossless = |i: &StreamInfo| i.codec.lossless();
    // A source's file is what was asked for, a downloaded one the listener's choice, and a
    // podcast's isn't a song.
    if now.own || now.feed || now.info().is_some_and(|i| matches!(i.origin, Origin::Downloaded { .. })) {
        return false;
    }
    // It stops where what came of it ends: any that goes on is better.
    if now.error().is_some() {
        return true;
    }
    let Some(new) = new.info() else { return false };
    match now.info() {
        Some(now) if lossless(now) => false,
        _ if lossless(new) => true,
        Some(now) => now.kbps.zip(new.kbps).is_some_and(|(now, new)| new as f32 >= now as f32 * HIGHER),
        None => false,
    }
}

/// What a `Preparing` ended with.
pub enum Prepared {
    /// Placed, with what comes next in memory.
    Ready { song: Song, at: Duration, song_ms: Arc<AtomicU64> },
    /// Called off by a seek; `song` is the decoder so far, to place again.
    Stopped(Option<(Song, Arc<AtomicU64>)>),
    /// It can't be had, or not in time.
    Failed(&'static str),
}

/// A `Better` stream being made ready for the playing song.
pub(super) struct Improving {
    better: Better,
    /// The decoder between two goes at placing it, or once it's placed (`at`).
    song: Option<(Song, Arc<AtomicU64>)>,
    at: Option<Duration>,
    /// The thread placing it now: told to stop by this.
    job: Option<Arc<AtomicBool>>,
    tries: u32,
    taken: bool,
    /// How much later (µs) the song is in it than in what plays, once that's known
    /// (`UNKNOWN` till then): `at` there is `at` + this.
    offset: Arc<std::sync::atomic::AtomicI64>,
}

impl Drop for Improving {
    fn drop(&mut self) {
        if let Some(stop) = &self.job {
            stop.store(true, Ordering::Release);
        }
        if !self.taken {
            // Its download stops as its decoder goes, here or on that thread: nothing could
            // play from it then, unless it's all here.
            if (self.song.is_some() || self.job.is_some()) && !self.better.shared.is_complete() {
                self.better.shared.cancel();
            }
            let declined = std::mem::replace(&mut self.better.declined, Box::new(|_| {}));
            declined(self.better.shared.clone());
        }
    }
}

/// The playing song, as `Improving` goes by it.
pub(super) struct Playing<'a> {
    pub generation: u64,
    pub shared: Option<&'a Arc<Shared>>,
    pub song_ms: &'a Arc<AtomicU64>,
    pub speed: &'a Arc<tempo::Speed>,
    pub length: Option<Duration>,
    /// No seek is still on its way.
    pub settled: bool,
    /// Heard, with nothing else going on: not paused, nor fading, nor about to end.
    pub steady: bool,
    pub status: &'a Arc<AudioStatus>,
}

impl Playing<'_> {
    fn pos(&self) -> Duration {
        Duration::from_millis(self.song_ms.load(Ordering::Relaxed))
    }
}

/// What to do about an `Improving` now.
pub(super) enum Step {
    /// Look again in this long at most.
    Wait(Duration),
    /// Not for this song, for the reason given.
    Drop(&'static str),
    /// Swap: the song's decoder, right where the playing one is.
    Switch(Song, Arc<AtomicU64>),
}

/// How much of the song has to come after the switch, at the speed it plays.
fn least_left(status: &AudioStatus, speed: &tempo::Speed) -> Duration {
    (MIN_LEFT + Duration::from_millis(status.crossfade_ms.load(Ordering::Relaxed) as u64)).mul_f32(speed.get().max(1.0))
}

impl Improving {
    /// `better` for the song that's playing, unless that one is as good, or it isn't the same.
    pub fn new(better: Better, playing: &Playing) -> Option<Self> {
        let i = Self { better, song: None, at: None, job: None, tries: 0, taken: false, offset: Arc::new(std::sync::atomic::AtomicI64::new(UNKNOWN)) };
        let new = Duration::from_millis(i.better.shared.length_ms());
        let why = match (playing.shared, playing.length) {
            _ if i.better.generation != playing.generation => "another song plays",
            (Some(now), _) if !gains(now, &i.better.shared) => "it's no better than what plays",
            (Some(_), Some(now)) if now.abs_diff(new) <= LENGTHS => return Some(i),
            _ => "it doesn't run as long as what plays",
        };
        log::info!("audio: a source's file came for generation {}, not used: {why}", i.better.generation);
        None
    }

    pub fn generation(&self) -> u64 {
        self.better.generation
    }

    /// It's a file of one of the user's sources.
    pub fn own(&self) -> bool {
        self.better.shared.own
    }

    /// The song was sought: wherever the decoder was placed isn't where it's needed.
    pub fn sought(&mut self) {
        self.at = None;
        if let Some(stop) = &self.job {
            stop.store(true, Ordering::Release);
        }
    }

    /// Its thread is done; or that of a stream this one pushed out (another `job`), which
    /// says nothing about this one.
    pub fn prepared(&mut self, job: &Arc<AtomicBool>, done: Prepared) -> Result<(), &'static str> {
        if self.job.take_if(|own| Arc::ptr_eq(own, job)).is_none() {
            return Ok(());
        }
        let stopped = job.load(Ordering::Acquire);
        match done {
            Prepared::Ready { song, at, song_ms } => {
                self.song = Some((song, song_ms));
                // Sought as it finished: placed again.
                self.at = (!stopped).then_some(at);
            }
            Prepared::Stopped(song) => self.song = song,
            Prepared::Failed(why) => return Err(why),
        }
        Ok(())
    }

    pub fn step(&mut self, playing: &Playing, tx: &Sender<AudioCmd>) -> Step {
        const SOON: Duration = Duration::from_millis(100);
        if !(self.better.wanted)() {
            return Step::Drop("its source isn't used any more");
        }
        if self.better.shared.error().is_some() || self.better.shared.cancelled() {
            return Step::Drop("its download stopped");
        }
        let (pos, Some(length)) = (playing.pos(), playing.length) else { return Step::Drop("nothing says how long the song is") };
        if pos + least_left(playing.status, playing.speed) > length {
            return Step::Drop("the song is nearly over");
        }
        if self.job.is_some() {
            return Step::Wait(SOON);
        }
        let Some(at) = self.at else {
            // With the vocals turned down, theirs would have to be made again from the new
            // file first, with the song held silent meanwhile: once they're back up.
            if !playing.settled || crate::sing::on() {
                return Step::Wait(SOON);
            }
            self.tries += 1;
            if self.tries > TRIES {
                return Step::Drop("it's being sought about");
            }
            let stop = Arc::new(AtomicBool::new(false));
            let Some(old) = playing.shared.cloned() else { return Step::Drop("nothing to line it up by") };
            let job = Job { generation: playing.generation, shared: self.better.shared.clone(), old, offset: self.offset.clone(), song: self.song.take(), clock: playing.song_ms.clone(), speed: playing.speed.clone(), length, status: playing.status.clone(), stop: stop.clone() };
            let tx = tx.clone();
            std::thread::spawn(move || {
                let stop = job.stop.clone();
                let _ = tx.send(AudioCmd::Improved { job: stop, song: prepare(job) });
            });
            self.job = Some(stop);
            return Step::Wait(SOON);
        };
        if !playing.steady || crate::sing::on() {
            // (Passed while it couldn't: placed again, below.)
            return Step::Wait(SOON);
        }
        if pos < at {
            return Step::Wait((at - pos).div_f32(playing.speed.get()).clamp(Duration::from_millis(1), SOON));
        }
        // A few ms past the spot, mostly: read on to where the song is. Further (the computer
        // slept, or it was paused right then), and that would keep this thread.
        if pos - at > Duration::from_secs(1) {
            self.at = None;
            return Step::Wait(Duration::ZERO);
        }
        let Some((mut song, song_ms)) = self.song.take() else { return Step::Drop("it's gone") };
        let channels = rodio::Source::channels(&*song).get() as usize;
        // Where the song is, in the new file.
        let Some(to) = shifted(playing.pos(), self.offset.load(Ordering::Acquire)) else { return Step::Drop("it's gone") };
        while Duration::from_millis(song_ms.load(Ordering::Relaxed)) < to {
            if song.by_ref().take(channels).count() < channels {
                return Step::Drop("it ended early");
            }
        }
        // Both clocks count whole ms: what plays is anywhere in the ms its says, this at its
        // start. Half a ms on, they're half a ms apart at most.
        let half = (rodio::Source::sample_rate(&*song).get() as f32 * playing.speed.get() / 2000.0).round() as usize;
        if song.by_ref().take(channels * half).count() < channels * half {
            return Step::Drop("it ended early");
        }
        Step::Switch(song, song_ms)
    }

    /// The song plays from it now; before that, from `old`.
    pub fn took_over(mut self, old: Option<&Arc<Shared>>) -> Arc<Shared> {
        self.taken = true;
        // Nothing says how loud a source's file is, and it's the same recording: it keeps the
        // level the song was brought to, or it would jump. So does a replay of it.
        if let Some(db) = old.and_then(|old| old.loudness()) {
            self.better.shared.carry_loudness(db);
        }
        let taken = std::mem::replace(&mut self.better.taken, Box::new(|_| {}));
        if let Some(old) = old {
            taken(old);
        }
        self.better.shared.clone()
    }
}

struct Job {
    generation: u64,
    shared: Arc<Shared>,
    /// What plays, to line it up with (`align`).
    old: Arc<Shared>,
    offset: Arc<std::sync::atomic::AtomicI64>,
    song: Option<(Song, Arc<AtomicU64>)>,
    /// Where the song is meanwhile.
    clock: Arc<AtomicU64>,
    speed: Arc<tempo::Speed>,
    length: Duration,
    status: Arc<AudioStatus>,
    stop: Arc<AtomicBool>,
}

/// Lines the two up (once: it holds wherever the song is) and places the decoder ahead of
/// the song, far enough that what comes after is in memory as the song gets there.
///
/// To line them up, it's placed first where the stretch to match the song with starts
/// (`align::SPAN` before the spot), for that much of the file to come; then matched from
/// memory alone, so neither file's download is ever waited on in there, and a seek still
/// stops it at once.
fn prepare(job: Job) -> Prepared {
    let Job { generation, shared, old, offset, mut song, clock, speed, length, status, stop } = job;
    let pos = || Duration::from_millis(clock.load(Ordering::Relaxed));
    let (mut lead, mut aligning) = (LEAD, 0);
    loop {
        if stop.load(Ordering::Acquire) {
            return Prepared::Stopped(song);
        }
        let at = pos() + lead.mul_f32(speed.get());
        if at + least_left(&status, &speed) > length {
            return Prepared::Failed("the song is nearly over");
        }
        let known = offset.load(Ordering::Acquire);
        let (there, need) = match known {
            UNKNOWN => (at.saturating_sub(align::SPAN), align::stretch(at)),
            known => match shifted(at, known) {
                Some(there) => (there, IN_HAND),
                None => {
                    lead *= 2;
                    continue;
                }
            },
        };
        let placed = match song.take() {
            Some((mut s, ms)) => rodio::Source::try_seek(&mut *s, there).map(|()| (s, ms)).map_err(|e| e.to_string()),
            None => stream::decoder(shared.clone(), true).map_err(|e| e.to_string()).and_then(|mut d| {
                rodio::Source::try_seek(&mut d, there).map_err(|e| e.to_string())?;
                let ms = Arc::new(AtomicU64::new(0));
                let sing = crate::sing::Sing::new(d, Some(shared.clone()), there, Duration::ZERO);
                Ok((Box::new(tempo::Tempo::new(sing, speed.clone(), there, ms.clone())), ms))
            }),
        };
        let (s, song_ms) = match placed {
            Ok(placed) => placed,
            Err(e) => {
                log::info!("audio: a source's file for generation {generation} can't be placed: {e}");
                return Prepared::Failed("it can't be placed");
            }
        };
        let left = Duration::from_millis(shared.length_ms()).saturating_sub(there);
        // Time for the audio thread to hear of it, and take its turn.
        let margin = Duration::from_millis(200).mul_f32(speed.get());
        let ready = loop {
            if stop.load(Ordering::Acquire) {
                return Prepared::Stopped(Some((s, song_ms)));
            }
            if shared.error().is_some() || shared.cancelled() {
                return Prepared::Failed("its download stopped");
            }
            if pos() + margin >= at {
                break false;
            }
            if shared.in_memory_from(there) >= need.min(left) {
                break true;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        song = Some((s, song_ms));
        if !ready {
            log::debug!("audio: a source's file wasn't ready at {at:?}, trying further on");
            lead *= 2;
            continue;
        }
        if known != UNKNOWN {
            let (song, song_ms) = song.unwrap();
            return Prepared::Ready { song, at, song_ms };
        }
        aligning += 1;
        match align::offset(&old, &shared, at) {
            Ok(secs) => {
                log::info!("audio: a source's file for generation {generation} lined up with what plays: {:+.2} ms", secs * 1000.0);
                offset.store((secs * 1e6).round() as i64, Ordering::Release);
            }
            Err(align::Unsure::Here(why)) if aligning < ALIGN_TRIES => {
                log::debug!("audio: a source's file for generation {generation} can't be lined up at {at:?} ({why}); trying further on");
                lead += ALIGN_NEXT;
            }
            // Not a try: looked at again in a while, for as long as the song lasts.
            Err(align::Unsure::Wait(why)) => {
                aligning -= 1;
                log::debug!("audio: a source's file for generation {generation} waits to be lined up: {why}");
                let until = Instant::now() + ALIGN_NEXT;
                while Instant::now() < until {
                    if stop.load(Ordering::Acquire) {
                        return Prepared::Stopped(song);
                    }
                    if shared.error().is_some() || shared.cancelled() {
                        return Prepared::Failed("its download stopped");
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            Err(align::Unsure::Here(why) | align::Unsure::Never(why)) => {
                log::info!("audio: a source's file for generation {generation} not gone over to, as it can't be lined up with what plays: {why}");
                return Prepared::Failed("it can't be lined up with what plays");
            }
        }
        // Placed again from where the song is by now.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::Codec;
    use std::num::NonZero;

    const RATE: usize = 48_000;
    const SECS: usize = 60;

    /// The song: a tune, not the same few bars over and over, which nothing could line up.
    static TUNE: LazyLock<align::tests::Tune> = LazyLock::new(|| align::tests::Tune::new(1, SECS as f64 + 5.0));

    /// `secs` of the song at `rate` (mono, 16-bit WAV), `late` seconds later in it.
    fn wav(secs: usize, rate: usize, late: f64) -> Vec<u8> {
        let mut data = b"RIFF".to_vec();
        let bytes = (secs * rate * 2) as u32;
        data.extend_from_slice(&(36 + bytes).to_le_bytes());
        data.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        data.extend_from_slice(&(rate as u32).to_le_bytes());
        data.extend_from_slice(&(rate as u32 * 2).to_le_bytes());
        data.extend_from_slice(b"\x02\0\x10\0data");
        data.extend_from_slice(&bytes.to_le_bytes());
        data.extend((0..secs * rate).flat_map(|i| ((TUNE.at(i as f64 / rate as f64 - late, None) * 32767.0) as i16).to_le_bytes()));
        data
    }

    /// A source's file of `secs` of the song, its blocks from `missing` on still to come:
    /// what's returned puts them there.
    fn own(secs: usize, missing: usize) -> (Arc<Shared>, impl FnOnce()) {
        own_as(secs, missing, RATE, 0.0)
    }

    fn own_as(secs: usize, missing: usize, rate: usize, late: f64) -> (Arc<Shared>, impl FnOnce()) {
        let data = wav(secs, rate, late);
        let shared = Shared::source(data.len() as u64, false, false);
        shared.set_length(secs as u64 * 1000);
        shared.set_info(StreamInfo::new(Codec::Wav, None, None, Origin::Source { name: "Mine".into() }));
        let blocks = shared.split_for_test(&data);
        let later = blocks.clone();
        blocks.into_iter().enumerate().take(missing).for_each(|(i, b)| shared.put_for_test(i, b));
        let s = shared.clone();
        (shared, move || later.into_iter().enumerate().skip(missing).for_each(|(i, b)| s.put_for_test(i, b)))
    }

    /// A stream of YouTube's that isn't read.
    fn youtube(codec: Codec, kbps: u32) -> Arc<Shared> {
        let shared = Shared::from_bytes(vec![0; 64], SECS as u64 * 1000, Some(-4.0));
        shared.set_info(StreamInfo::new(codec, None, Some(kbps), Origin::Stream));
        shared
    }

    fn better(shared: &Arc<Shared>) -> Better {
        Better { generation: 1, shared: shared.clone(), wanted: Box::new(|| true), taken: Box::new(|_| {}), declined: Box::new(|s| s.cancel()) }
    }

    /// The song that plays, from YouTube.
    struct Now {
        shared: Arc<Shared>,
        song_ms: Arc<AtomicU64>,
        speed: Arc<tempo::Speed>,
        status: Arc<AudioStatus>,
        settled: bool,
        steady: bool,
    }

    impl Now {
        fn new() -> Self {
            let shared = Shared::from_bytes(wav(SECS, RATE, 0.0), SECS as u64 * 1000, Some(-4.0));
            shared.set_info(StreamInfo::new(Codec::Opus, None, Some(130), Origin::Stream));
            Self { shared, song_ms: Arc::default(), speed: Arc::default(), status: Arc::default(), settled: true, steady: true }
        }

        fn playing(&self) -> Playing<'_> {
            Playing { generation: 1, shared: Some(&self.shared), song_ms: &self.song_ms, speed: &self.speed, length: Some(Duration::from_secs(SECS as u64)), settled: self.settled, steady: self.steady, status: &self.status }
        }

        fn at(&self, secs: u64) {
            self.song_ms.store(secs * 1000, Ordering::Relaxed);
        }
    }

    fn improved(rx: &Receiver<AudioCmd>) -> (Arc<AtomicBool>, Prepared) {
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(AudioCmd::Improved { job, song }) => (job, song),
            _ => panic!("it was never ready"),
        }
    }

    /// What `i` made of its thread being done.
    fn prepared(i: &mut Improving, rx: &Receiver<AudioCmd>) -> Result<(), &'static str> {
        let (job, done) = improved(rx);
        i.prepared(&job, done)
    }

    /// How many samples `heard` is behind (or ahead of, less than 0) the song at `from`, as
    /// near as can be told within 2 ms; and how alike they are there.
    fn behind(heard: &[f32], from: f64) -> (i64, f32) {
        let span = (RATE / 500) as i64;
        let song: Vec<f32> = (0..heard.len() as i64 + 2 * span).map(|i| TUNE.at(from + (i - span) as f64 / RATE as f64, None)).collect();
        (-span..=span).map(|d| (d, align::alike(heard, &song[(span - d) as usize..(span - d) as usize + heard.len()]))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
    }

    /// The song as it plays, going over to a file with more (or less) before the music: no
    /// gap, no click, no jump, not louder nor quieter, the sound within a millisecond of
    /// where it was; and the position the new file's.
    #[test]
    fn a_song_is_gone_over_where_it_is_without_a_gap_or_a_click() {
        for late in [0.0, 0.037, 0.4, 2.6, -0.25] {
            goes_over(late, false);
        }
    }

    /// So it is from a stream refused partway, while what came of it still plays.
    #[test]
    fn a_refused_stream_is_gone_over_from_without_a_gap() {
        goes_over(0.037, true);
    }

    /// The files, as read, lined up: at another rate too, and quieter.
    #[test]
    fn files_are_lined_up_as_they_read() {
        let now = Now::new();
        for (late, rate) in [(0.4, 44_100), (-1.3, 44_100), (0.037, RATE)] {
            let (file, _) = own_as(SECS, usize::MAX, rate, late);
            let found = align::offset(&now.shared, &file, Duration::from_secs(20)).unwrap();
            assert!((found - late).abs() < 0.001, "{late} at {rate} Hz: {found}");
        }
        // Nothing past what's in memory of either is read, nor waited for.
        let (file, _) = own(SECS, 3);
        let t0 = Instant::now();
        assert_eq!(align::offset(&now.shared, &file, Duration::from_secs(20)), Err(align::Unsure::Here("the new file isn't in memory there")));
        assert!(t0.elapsed() < Duration::from_secs(2));
        assert!(!now.shared.cancelled() && !file.cancelled());
    }

    /// What plays as an MP4 is read only once it's all come: waited for, without giving up
    /// on it; one too long to be kept whole isn't gone over from.
    #[test]
    fn an_mp4_that_plays_is_waited_for_or_not_gone_over_from() {
        let head = include_bytes!("../testdata/ramp-24-48.m4a");
        let mp4 = |total: u64| {
            let shared = Shared::new(total, SECS as u64 * 1000, Some(-4.0), false, false);
            shared.put_for_test(0, bytes::Bytes::from_static(head));
            shared.set_info(StreamInfo::new(Codec::Aac, None, Some(128), Origin::Stream));
            shared
        };
        let (coming, long) = (mp4(3 * 256 * 1024), mp4(stream::WINDOWED_FROM + 1));
        assert_eq!(Shared::from_bytes(head.to_vec(), 1000, None).in_memory_reads(), stream::InMemory::Now);
        assert_eq!(coming.in_memory_reads(), stream::InMemory::Whole);
        assert_eq!(long.in_memory_reads(), stream::InMemory::Never);
        // Stopped before it all came, it never will.
        let failed = mp4(3 * 256 * 1024);
        failed.fail_for_test("403", true, true);
        assert!(matches!(align::offset(&failed, &own(SECS, usize::MAX).0, Duration::from_secs(20)), Err(align::Unsure::Never(_))));
        let (tx, rx) = unbounded();
        let now = Now { shared: coming, ..Now::new() };
        let (file, _) = own(SECS, usize::MAX);
        let mut i = Improving::new(better(&file), &now.playing()).unwrap();
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
        // Spent as tries, they would all have been over long before this.
        assert!(rx.recv_timeout(ALIGN_NEXT * 2).is_err(), "it gave up");
        i.sought();
        assert!(matches!(improved(&rx).1, Prepared::Stopped(_)));
        let now = Now { shared: long, ..Now::new() };
        let (file, _) = own(SECS, usize::MAX);
        let mut i = Improving::new(better(&file), &now.playing()).unwrap();
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
        assert!(prepared(&mut i, &rx).is_err());
    }

    fn goes_over(late: f64, refused: bool) {
        let file_rate = RATE;
        let (mono, rate) = (NonZero::new(1).unwrap(), NonZero::new(RATE as u32).unwrap());
        let (mixer, mut source) = rodio::mixer::mixer(mono, rate);
        let mut now = Now::new();
        if refused {
            // Only its first 19 s or so came.
            let data = wav(SECS, RATE, 0.0);
            now.shared = Shared::new(data.len() as u64, SECS as u64 * 1000, Some(-4.0), false, false);
            now.shared.set_info(StreamInfo::new(Codec::Opus, None, Some(130), Origin::Stream));
            let blocks = now.shared.split_for_test(&data);
            blocks.into_iter().enumerate().take(8).for_each(|(i, b)| now.shared.put_for_test(i, b));
            now.shared.fail_for_test("403", true, true);
        }
        let gain = Arc::new(AtomicU32::new(0.5f32.to_bits()));
        let (mut fade_out, mut fading) = (Arc::new(AtomicU32::new(0)), Vec::new());
        let mut player = Player::connect_new(&mixer);
        let old = stream::decoder(now.shared.clone(), true).unwrap();
        player.append(Meter::new(tempo::Tempo::new(old, now.speed.clone(), Duration::ZERO, now.song_ms.clone()), now.status.clone(), 0, fade_out.clone()).with_norm(gain.clone()));
        player.play();

        let (tx, rx) = unbounded();
        let (file, _) = own_as(SECS, usize::MAX, file_rate, late);
        let told = Arc::new(AtomicBool::new(false));
        let better = Better { taken: Box::new({ let told = told.clone(); move |_| told.store(true, Ordering::Relaxed) }), ..better(&file) };
        let mut out: Vec<f32> = source.by_ref().take(RATE).collect();
        let mut improving = Improving::new(better, &now.playing());
        assert!(improving.is_some());
        let mut new_ms = None;
        // A device's callback at a time, for ten seconds.
        for _ in 0..1000 {
            if let Some(i) = &mut improving {
                if i.job.is_some() {
                    prepared(i, &rx).unwrap();
                }
                match i.step(&now.playing(), &tx) {
                    Step::Wait(_) => {}
                    Step::Drop(why) => panic!("{late}: {why}"),
                    Step::Switch(song, ms) => {
                        let new = improving.take().unwrap().took_over(Some(&now.shared));
                        // On the new file's clock.
                        let shown = now.song_ms.load(Ordering::Relaxed) as f64 / 1000.0 + late;
                        assert!((ms.load(Ordering::Relaxed) as f64 / 1000.0 - shown).abs() <= 0.0015, "{late}: {} for {shown}", ms.load(Ordering::Relaxed));
                        new_ms = Some((ms, out.len()));
                        put_in(&mut player, &mixer, &mut fading, &mut fade_out, &gain, &now.status, *song, Some(FADE_MS), Some(now.shared.clone()));
                        assert_eq!(new.loudness(), Some(-4.0));
                    }
                }
            }
            out.extend(source.by_ref().take(RATE / 100));
        }
        let (ms, switched) = new_ms.unwrap_or_else(|| panic!("{late}: it never went over"));
        // Once it was lined up and placed, a few seconds on from where it was.
        assert!((3.5..8.0).contains(&(switched as f32 / RATE as f32)), "{late}: at {switched}");
        assert!(told.load(Ordering::Relaxed) && !file.cancelled());
        fading.retain(|f| !f.player.empty());
        assert!(fading.is_empty() && now.shared.cancelled(), "the old one has faded out and stopped");
        // The song goes on, as it was, at the level it was, 40 ms at a time. (In the
        // crossfade, the two may be up to half a ms apart: not a match, nor quieter by much.)
        let level = (out.iter().map(|s| s * s).sum::<f32>() / (0..out.len()).map(|i| TUNE.at(i as f64 / RATE as f64, None).powi(2)).sum::<f32>()).sqrt();
        assert!((level - 0.5).abs() < 0.01, "{late}: {level}");
        for (i, w) in out.as_chunks::<{ RATE / 25 }>().0.iter().enumerate() {
            let from = (i * RATE / 25) as f64 / RATE as f64;
            let (off, like) = behind(w, from);
            let rms = (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt();
            let should = 0.5 * ((0..w.len()).map(|j| TUNE.at(from + j as f64 / RATE as f64, None).powi(2)).sum::<f32>() / w.len() as f32).sqrt();
            let fade = (i * RATE / 25..(i + 1) * RATE / 25).contains(&switched) || (i * RATE / 25..(i + 1) * RATE / 25).contains(&(switched + FADE_MS as usize * RATE / 1000));
            if fade {
                assert!(rms > should * 0.5, "{late}: {rms} for {should} in the crossfade");
                continue;
            }
            assert!(off.abs() <= (RATE / 1000) as i64 && like > 0.98, "{late}: {off} samples off, {like} alike, at {} ms", i * 40);
            assert!((rms - should).abs() < 0.01 + should * 0.05, "{late}: {rms} for {should} at {} ms", i * 40);
        }
        let heard = out.len() as f64 / RATE as f64 + late;
        assert!((ms.load(Ordering::Relaxed) as f64 / 1000.0 - heard).abs() <= 0.025, "{late}: {} after {heard} s", ms.load(Ordering::Relaxed));
        assert!(Improving::new(super::tests::better(&own(SECS, usize::MAX).0), &Playing { shared: Some(&file), ..now.playing() }).is_none(), "twice in one play");
    }

    #[test]
    fn only_a_better_stream_of_the_same_song_is_gone_over_to() {
        let info = |codec, kbps, origin| {
            let s = Shared::source(64, false, false);
            s.set_info(StreamInfo::new(codec, None, kbps, origin));
            s
        };
        let source = |codec, kbps| info(codec, kbps, Origin::Source { name: "Mine".into() });
        let (flac, aac256, mp3) = (source(Codec::Flac, None), source(Codec::Aac, Some(256)), source(Codec::Mp3, Some(320)));
        assert!(gains(&youtube(Codec::Opus, 130), &flac) && gains(&youtube(Codec::Aac, 256), &flac));
        assert!(gains(&youtube(Codec::Opus, 130), &aac256));
        assert!(!gains(&youtube(Codec::Aac, 256), &aac256) && !gains(&youtube(Codec::Opus, 256), &mp3));
        assert!(!gains(&youtube(Codec::Opus, 130), &source(Codec::Aac, None)), "nothing says how good it is");
        assert!(!gains(&mp3, &flac), "a source's already");
        let saved = Shared::from_bytes(vec![0; 64], 1000, None);
        saved.set_info(StreamInfo::new(Codec::Aac, None, Some(130), Origin::Downloaded { ext: "m4a".into() }));
        assert!(!gains(&saved, &flac));
        // Refused partway, what plays is gone over from to any other, but a source's file.
        let refused = youtube(Codec::Opus, 130);
        assert!(!gains(&refused, &youtube(Codec::Aac, 128)));
        refused.fail_for_test("403", true, true);
        assert!(gains(&refused, &youtube(Codec::Aac, 128)));
        mp3.fail_for_test("403", true, true);
        assert!(!gains(&mp3, &youtube(Codec::Aac, 128)));
        // Another length is another cut; and one that isn't used stops downloading.
        let now = Now::new();
        for (secs, fits) in [(SECS, true), (SECS + 3, true), (SECS - 3, true), (SECS + 4, false), (SECS - 5, false)] {
            let (file, _) = own(secs, 1);
            assert_eq!(Improving::new(better(&file), &now.playing()).is_some(), fits, "{secs}");
            assert!(file.cancelled());
        }
        let (file, _) = own(SECS, 1);
        assert!(Improving::new(better(&file), &Playing { generation: 2, ..now.playing() }).is_none() && file.cancelled());
    }

    #[test]
    fn its_put_off_or_called_off_as_the_song_goes() {
        let (tx, rx) = unbounded();
        let (file, _) = own(SECS, usize::MAX);
        let used = Arc::new(AtomicBool::new(true));
        let wanted = used.clone();
        let mut now = Now::new();
        let mut i = Improving::new(Better { wanted: Box::new(move || wanted.load(Ordering::Relaxed)), ..better(&file) }, &now.playing()).unwrap();
        // A seek that hasn't landed: there's nothing to place it by.
        now.settled = false;
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)) && i.job.is_none());
        now.settled = true;
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)) && i.job.is_some());
        prepared(&mut i, &rx).unwrap();
        assert_eq!(i.at, Some(Duration::from_secs(3)));
        // Paused (or fading, or with the next song lined up) as it gets there: not now.
        now.steady = false;
        now.song_ms.store(3010, Ordering::Relaxed);
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
        now.steady = true;
        // Sought: not where it was placed, but a little on from where the song is now.
        i.sought();
        now.at(25);
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
        prepared(&mut i, &rx).unwrap();
        assert_eq!(i.at, Some(Duration::from_secs(28)));
        now.song_ms.store(28_005, Ordering::Relaxed);
        let Step::Switch(_, ms) = i.step(&now.playing(), &tx) else { panic!("not switched") };
        assert!(ms.load(Ordering::Relaxed).abs_diff(28_005) <= 1);
        // Too near the end, with or without the next song's crossfade; switched off.
        now.at(41);
        assert!(matches!(i.step(&now.playing(), &tx), Step::Drop(_)));
        now.at(35);
        i.at = None;
        now.status.crossfade_ms.store(10_000, Ordering::Relaxed);
        assert!(matches!(i.step(&now.playing(), &tx), Step::Drop(_)));
        now.at(5);
        used.store(false, Ordering::Relaxed);
        assert!(matches!(i.step(&now.playing(), &tx), Step::Drop(_)));
        drop(i);
        assert!(file.cancelled());
    }

    /// A stream pushed out by a better one while it was being placed: what its thread ends
    /// with, however it does, isn't taken for the other's.
    #[test]
    fn whats_pushed_out_doesnt_answer_for_what_pushed_it_out() {
        let now = Now::new();
        for failed in [false, true] {
            let ((tx, rx), (tx2, rx2)) = (unbounded(), unbounded());
            let (first, _) = own(SECS, 3);
            let mut i = Improving::new(better(&first), &now.playing()).unwrap();
            assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
            // Done before it's pushed out, but not heard of yet; or stopped by that.
            let before = failed.then(|| {
                first.fail_for_test("gone", false, false);
                improved(&rx)
            });
            let (file, _) = own(SECS, usize::MAX);
            i = Improving::new(better(&file), &now.playing()).unwrap();
            assert!(matches!(i.step(&now.playing(), &tx2), Step::Wait(_)));
            let (job, done) = before.unwrap_or_else(|| improved(&rx));
            assert_eq!(matches!(done, Prepared::Failed(_)), failed);
            assert!(i.prepared(&job, done).is_ok() && i.song.is_none() && i.job.is_some());
            prepared(&mut i, &rx2).unwrap();
            assert!(i.at.is_some() && first.cancelled() && !file.cancelled());
        }
    }

    /// Handed back once its decoder was opened, a stream that hasn't all come is stopped
    /// already: it isn't kept to play from. Before that, or all here, it may be.
    #[test]
    fn whats_handed_back_is_stopped_if_it_was_opened() {
        let now = Now::new();
        // (Only looked for once opened: 10 s of it past the spot are there.)
        for (blocks, open, stopped) in [(8, true, true), (8, false, false), (usize::MAX, true, false)] {
            let (tx, rx) = unbounded();
            let (file, _) = own(SECS, blocks);
            let back = Arc::new(AtomicBool::new(false));
            let declined = Box::new({ let back = back.clone(); move |s: Arc<Shared>| back.store(s.cancelled(), Ordering::Relaxed) });
            let mut i = Improving::new(Better { declined, ..better(&file) }, &now.playing()).unwrap();
            if open {
                assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
                prepared(&mut i, &rx).unwrap();
                assert!(i.song.is_some());
            }
            drop(i);
            assert_eq!(back.load(Ordering::Relaxed), stopped, "{blocks} blocks, opened: {open}");
        }
    }

    /// A seek as it's being placed, or just as it's done: placed again, with the same decoder.
    #[test]
    fn a_seek_while_its_prepared_places_it_again() {
        let (tx, rx) = unbounded();
        let now = Now::new();
        let (file, rest) = own(SECS, 3);
        let mut i = Improving::new(better(&file), &now.playing()).unwrap();
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
        // Only the first moments are there: not ready.
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
        i.sought();
        let (job, done) = improved(&rx);
        assert!(matches!(done, Prepared::Stopped(Some(_))));
        i.prepared(&job, done).unwrap();
        now.at(20);
        rest();
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
        let (job, done) = improved(&rx);
        // (It had finished as the next seek came.)
        i.sought();
        i.prepared(&job, done).unwrap();
        assert!(i.at.is_none() && i.song.is_some() && !file.cancelled());
        now.at(10);
        assert!(matches!(i.step(&now.playing(), &tx), Step::Wait(_)));
        prepared(&mut i, &rx).unwrap();
        assert_eq!(i.at, Some(Duration::from_secs(13)));
        // Its download stops before it's used.
        file.fail_for_test("gone", false, false);
        assert!(matches!(i.step(&now.playing(), &tx), Step::Drop(_)));
    }
}
