//! "Recognize song": listen to the computer and its microphone, ask Shazam what it is, and
//! find it on YouTube Music. Experimental: Shazam's endpoint is unofficial.
//!
//! It records for up to 12 s and asks at 4, 8 and 12 (each time about all it has heard),
//! stopping at the first answer, as Shazam's own apps do.

mod capture;
mod meter;
mod shazam;
mod signature;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::model::Track;
use capture::{Event, Source};
pub use meter::BARS;
pub use shazam::Heard;
use signature::{SAMPLE_RATE, Signature};

/// When it asks Shazam, from the start.
const ASK_AT: [Duration; 3] = [Duration::from_secs(4), Duration::from_secs(8), Duration::from_secs(12)];
/// With nothing to hear this long, nothing is playing.
const QUIET: Duration = Duration::from_secs(10);
/// What's worth asking about.
const ENOUGH: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Inputs {
    Opening,
    MicrophonePermission,
    Output,
    Microphone,
    Both,
}

#[derive(Clone)]
pub enum Phase {
    /// Recording, and asking about what it has so far. `hearing`: something plays (else,
    /// silence so far).
    Listening { hearing: bool, inputs: Inputs },
    /// Done recording: asking about all of it, or looking the answer up on YouTube Music.
    Identifying,
    Found(Box<Track>),
    /// Shazam knew it, YouTube Music had no sure match: worth a search. Shown as what Shazam
    /// named: a search hit that failed the match could be any other song.
    Unsure(Heard),
    NoMatch,
    Failed(Problem),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// This system can't record what it plays.
    Unsupported,
    /// macOS: the output is a headset, with a microphone of its own, and only an output
    /// without one can be recorded.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    HeadsetOutput,
    NoDevice,
    MicrophoneUnavailable,
    NothingPlaying,
    DeviceChanged,
    Offline,
    NoAnswer,
    /// Shazam asks to wait until then.
    RateLimited(Instant),
}

#[derive(Default)]
struct State {
    /// `None` when there's nothing to show.
    phase: Option<Phase>,
    /// Counts runs: a closed one's answer is dropped.
    run: u64,
    stop: Arc<AtomicBool>,
    cool_down: Option<Instant>,
    /// What it hears, and when.
    bars: [([f32; BARS], Option<Instant>); 2],
}

#[derive(Default)]
pub struct Recognizer {
    state: Mutex<State>,
}

impl Recognizer {
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn phase(&self) -> Option<Phase> {
        self.state.lock().unwrap().phase.clone()
    }

    /// What it hears now, 0 to 1 from low to high: flat once nothing comes.
    pub fn bars(&self) -> [f32; BARS] {
        let mut combined = [0.0_f32; BARS];
        for (bars, at) in self.state.lock().unwrap().bars {
            if at.is_some_and(|t| t.elapsed() < Duration::from_millis(200)) {
                for (level, new) in combined.iter_mut().zip(bars) {
                    *level = level.max(new);
                }
            }
        }
        combined
    }

    pub fn busy(&self) -> bool {
        matches!(self.phase(), Some(Phase::Listening { .. } | Phase::Identifying))
    }

    /// Cancels a run, or puts away its answer.
    pub fn close(&self) {
        let mut s = self.state.lock().unwrap();
        s.stop.store(true, Ordering::Relaxed);
        s.run += 1;
        s.phase = None;
    }

    /// Records what plays from `skip` on (our own pause fading out before then). False when
    /// it doesn't listen: busy already, or Shazam asked to wait.
    pub fn start(self: &Arc<Self>, rt: &crate::backend::Backend, skip: Duration) -> bool {
        let mut s = self.state.lock().unwrap();
        if matches!(s.phase, Some(Phase::Listening { .. } | Phase::Identifying)) {
            return false;
        }
        if let Some(until) = s.cool_down.filter(|u| *u > Instant::now()) {
            s.phase = Some(Phase::Failed(Problem::RateLimited(until)));
            return false;
        }
        s.run += 1;
        s.stop = Arc::new(AtomicBool::new(false));
        s.phase = Some(Phase::Listening { hearing: false, inputs: Inputs::Opening });
        let (run, stop) = (s.run, s.stop.clone());
        drop(s);

        let rx = capture::start(&stop);
        let (this, api, http, backend) = (self.clone(), rt.api(), rt.http(), rt.clone());
        rt.spawn(async move {
            // The recording ends with this, however it ends.
            let _stop = StopOnDrop(stop.clone());
            let phase = this.listen(run, rx, skip, &stop, &api, &http).await;
            this.finish(run, phase);
            backend.wake();
        });
        true
    }

    fn closed(&self, run: u64) -> bool {
        self.state.lock().unwrap().run != run
    }

    /// Done once the run is closed (it looks every 100 ms).
    async fn closing(&self, run: u64) {
        while !self.closed(run) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    fn finish(&self, run: u64, phase: Phase) {
        let mut s = self.state.lock().unwrap();
        if s.run != run {
            return;
        }
        if let Phase::Failed(Problem::RateLimited(until)) = phase {
            s.cool_down = Some(until);
        }
        s.phase = Some(phase);
    }

    fn set_bars(&self, run: u64, source: Source, bars: [f32; BARS]) {
        let mut s = self.state.lock().unwrap();
        if s.run == run {
            s.bars[source as usize] = (bars, Some(Instant::now()));
        }
    }

    fn set(&self, run: u64, phase: Phase) {
        let mut s = self.state.lock().unwrap();
        if s.run == run {
            s.phase = Some(phase);
        }
    }

    /// Records, and asks at each of `ASK_AT` about what's new since the last ask, while it
    /// keeps recording (one ask at a time: a slow one makes the next wait). Closing the run
    /// drops this, and so any ask under way.
    async fn listen(&self, run: u64, mut rx: capture::Rx, skip: Duration, stop: &AtomicBool, api: &crate::ytmapi::Api, http: &reqwest::Client) -> Phase {
        let start = tokio::time::Instant::now();
        let mut window = start;
        let mut permission_pending = false;
        let mut ears = [Ear::default(), Ear::default()];
        // The next scheduled attempt, and whether one is due.
        let (mut next, mut due) = (0, false);
        let mut asking = None;
        loop {
            if self.closed(run) {
                return Phase::NoMatch; // nobody sees it
            }
            let recording = next < ASK_AT.len();
            if due && asking.is_none() {
                due = false;
                // Fingerprint each device at its own sample rate. A room conversation
                // shouldn't mask a clean song in loopback, or vice versa.
                let clips: Vec<_> = ears.iter_mut().filter_map(Ear::clip).collect();
                if !clips.is_empty() {
                    asking = Some(Box::pin(async move {
                        for (audio, rate, channels) in clips {
                            if let Some(h) = ask(http, audio, rate, channels, || self.closed(run)).await? {
                                return Ok(Some(h));
                            }
                            if self.closed(run) {
                                break;
                            }
                        }
                        Ok(None)
                    }));
                }
            }
            if !recording && !due && asking.is_none() {
                return Phase::NoMatch;
            }
            // A first-use prompt may stay open. An audible output still gets its normal
            // recognition window while the microphone waits for a decision.
            let waiting = permission_pending && !ears.iter().any(|e| e.heard);
            let at = window + ASK_AT[next.min(ASK_AT.len() - 1)];
            tokio::select! {
                h = async { asking.as_mut().unwrap().await }, if asking.is_some() => {
                    asking = None;
                    match h {
                        Ok(Some(h)) => {
                            stop.store(true, Ordering::Relaxed);
                            self.set(run, Phase::Identifying);
                            let found = tokio::select! {
                                found = crate::ytm::recognized_song(api, &h.title, &h.artist) => found,
                                _ = self.closing(run) => return Phase::NoMatch,
                            };
                            return match found {
                                Ok(Ok(t)) => Phase::Found(Box::new(t)),
                                Ok(Err(_)) => Phase::Unsure(h),
                                Err(e) => {
                                    log::warn!("recognize: YouTube Music search: {e:#}");
                                    Phase::Unsure(h)
                                }
                            };
                        }
                        Ok(None) => {}
                        Err(p) => return Phase::Failed(p),
                    }
                }
                e = rx.recv(), if recording => {
                    let Some((source, event)) = e else { return Phase::Failed(Problem::DeviceChanged) };
                    let ear = &mut ears[source as usize];
                    let changed = match event {
                        #[cfg(target_os = "macos")]
                        Event::PermissionPending => {
                            permission_pending = true;
                            true
                        }
                        Event::Rate(r, c) => {
                            if source == Source::Microphone {
                                permission_pending = false;
                            }
                            if ear.rate != 0 {
                                // A reopened tap can deliver a different sample rate.
                                *ear = Ear::default();
                            }
                            (ear.rate, ear.channels) = (r, c);
                            true
                        }
                        Event::Audio(a) if start.elapsed() >= skip && ear.failed.is_none() => {
                            let first = ear.hear(a);
                            if waiting && !first {
                                // Don't accumulate silence while the permission dialog is up.
                                ear.audio.clear();
                                ear.metered = 0;
                            }
                            if first {
                                log::info!("recognize: received sound from {source:?}");
                            }
                            if let Some(bars) = ear.bars() {
                                self.set_bars(run, source, bars);
                            }
                            first
                        }
                        Event::Audio(_) => false,
                        Event::Failed(p) => {
                            if source == Source::Microphone {
                                permission_pending = false;
                            }
                            ear.failed = Some(p);
                            true
                        }
                    };
                    if changed {
                        if ears.iter().all(|e| e.failed.is_some()) {
                            return Phase::Failed(ears[Source::Microphone as usize].failed.clone().unwrap());
                        }
                        let [output, microphone] = &ears;
                        let hearing = ears.iter().any(|e| e.heard && e.active());
                        if waiting && (!permission_pending || hearing) {
                            window = tokio::time::Instant::now();
                        }
                        let inputs = match (output.active(), microphone.active(), permission_pending) {
                            (_, _, true) => Inputs::MicrophonePermission,
                            (true, true, _) => Inputs::Both,
                            (true, false, _) => Inputs::Output,
                            (false, true, _) => Inputs::Microphone,
                            _ => Inputs::Opening,
                        };
                        self.set(run, Phase::Listening { hearing, inputs });
                    }
                },
                _ = tokio::time::sleep_until(at), if recording && !waiting => {
                    (next, due) = (next + 1, true);
                    if next == ASK_AT.len() {
                        stop.store(true, Ordering::Relaxed);
                        self.set(run, Phase::Identifying);
                    }
                }
                // To see it closed.
                _ = tokio::time::sleep(Duration::from_millis(100)) => {}
            }
            // WASAPI sends nothing at all while nothing plays; the others, silence.
            if !permission_pending && !ears.iter().any(|e| e.heard) && window.elapsed() >= skip + QUIET {
                let problem = ears.iter().rev().find_map(|e| e.failed.clone()).unwrap_or(Problem::NothingPlaying);
                return Phase::Failed(problem);
            }
        }
    }
}

/// What Shazam makes of `audio`. Not sent should the run be closed while it's fingerprinted.
async fn ask(http: &reqwest::Client, audio: Vec<f32>, rate: u32, channels: usize, closed: impl Fn() -> bool) -> Result<Option<Heard>, Problem> {
    let samples = audio.len();
    let sig = tokio::task::spawn_blocking(move || Signature::from_samples(&to_16k(audio, rate))).await.map_err(|_| Problem::NoAnswer)?;
    if closed() {
        return Ok(None);
    }
    let answer = shazam::identify(http, &sig).await;
    let said = match &answer {
        Ok(Some(h)) => format!("{} – {}", h.title, h.artist),
        Ok(None) => "no match".into(),
        Err(p) => format!("{p:?}"),
    };
    let secs = samples as f64 / rate.max(1) as f64;
    log::info!("recognize: asked about {samples} samples at {rate} Hz from {channels} channels ({secs:.1} s), {} peaks: {said}", sig.peaks());
    answer
}

/// What it has recorded.
#[derive(Default)]
struct Ear {
    rate: u32,
    /// Of the device it was folded to mono from.
    channels: usize,
    audio: Vec<f32>,
    asked: usize,
    failed: Option<Problem>,
    /// Anything but silence.
    heard: bool,
    meter: meter::Meter,
    /// How much audio the meter last saw.
    metered: usize,
}

impl Ear {
    fn active(&self) -> bool {
        self.rate > 0 && self.failed.is_none()
    }

    /// New, audible material, at this device's own rate.
    fn clip(&mut self) -> Option<(Vec<f32>, u32, usize)> {
        if !self.heard || self.rate == 0 || self.audio.len() <= self.asked || (self.audio.len() as u64) < self.rate as u64 * ENOUGH.as_secs() {
            return None;
        }
        self.asked = self.audio.len();
        Some((self.audio.clone(), self.rate, self.channels))
    }

    /// Adds `a`: true when it's the first that isn't silence.
    fn hear(&mut self, a: Vec<f32>) -> bool {
        let first = !self.heard && a.iter().any(|s| s.abs() > 1e-4);
        self.heard |= first;
        self.audio.extend(a);
        first
    }

    /// The meter's bars, about 30 times a second.
    fn bars(&mut self) -> Option<[f32; BARS]> {
        if self.audio.len() < self.metered + self.rate as usize / 30 {
            return None;
        }
        self.metered = self.audio.len();
        self.meter.bars(&self.audio, self.rate)
    }
}

struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Mono samples at any rate, at 16 kHz. Band-limited first: the fingerprint's bands stop at
/// 5.5 kHz, and anything above 8 kHz left in would fold down into them.
fn to_16k(samples: Vec<f32>, rate: u32) -> Vec<f32> {
    use rubato::Resampler;
    if rate == 0 || rate == SAMPLE_RATE || samples.is_empty() {
        return samples;
    }
    let resampled = rubato::Fft::<f32>::new(rate as usize, SAMPLE_RATE as usize, 1024, 1, rubato::FixedSync::Both).map_err(|e| e.to_string()).and_then(|mut fft| {
        let input = rubato::audioadapter_buffers::direct::InterleavedSlice::new(&samples, 1, samples.len()).map_err(|e| e.to_string())?;
        fft.process_all(&input, samples.len(), None).map(|out| out.take_data()).map_err(|e| e.to_string())
    });
    resampled.unwrap_or_else(|e| {
        log::warn!("recognize: resampling {rate} Hz: {e}");
        let r = std::num::NonZero::new(rate).unwrap();
        let src = rodio::buffer::SamplesBuffer::new(std::num::NonZero::<u16>::MIN, r, samples);
        rodio::source::UniformSourceIterator::new(src, std::num::NonZero::<u16>::MIN, std::num::NonZero::new(SAMPLE_RATE).unwrap()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fingerprints 12 s of a downloaded song, resampled as the app does, and asks Shazam. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored recognize::tests::shazam_live --exact --nocapture`
    /// (`YTM_RECOGNIZE_FILE` picks the file; else the first song in downloads.json).
    #[tokio::test]
    #[ignore]
    async fn shazam_live() {
        let path = std::env::var("YTM_RECOGNIZE_FILE").unwrap_or_else(|_| {
            let list = std::env::var("APPDATA").unwrap() + r"\ytm-rs\data\downloads.json";
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(list).unwrap()).unwrap();
            v.as_object().unwrap().values().next().unwrap()["path"].as_str().unwrap().to_owned()
        });
        use rodio::Source;
        // As the app gets it from capture: mono at the file's own rate.
        let decoder = rodio::Decoder::try_from(std::fs::File::open(&path).unwrap()).unwrap();
        let rate = decoder.sample_rate().get();
        let mono: Vec<f32> = rodio::source::UniformSourceIterator::new(decoder, std::num::NonZero::<u16>::MIN, std::num::NonZero::new(rate).unwrap()).collect();
        // 12 s from 30 s in, as the app hears a song mid-play (the middle, for a short one).
        let from = if mono.len() > 50 * rate as usize { 30 * rate as usize } else { (mono.len() / 2).saturating_sub(6 * rate as usize) };
        let clip = &mono[from..(from + 12 * rate as usize).min(mono.len())];
        let http = crate::proxy::http();
        let sig = Signature::from_samples(&to_16k(clip.to_vec(), rate));
        println!("{path}: {rate} Hz, {} samples, {} peaks", clip.len(), sig.peaks());
        let heard = shazam::identify(&http, &sig).await.unwrap();
        println!("Shazam heard: {heard:?}");
        let h = heard.unwrap();
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-recognize-test"));
        let song = crate::ytm::recognized_song(&api, &h.title, &h.artist).await.unwrap();
        // Ok: a sure match; Err: the top hit, if any.
        println!("YouTube Music: {:?}", song.map(|t| (t.id, t.title)).map_err(|top| top.map(|t| (t.id, t.title))));
    }

    /// Recognizes what plays the way the app does, off the recording: `YTM_RECOGNIZE_FILE`
    /// played out loud (quietly, from its middle), or else whatever is playing. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored recognize::tests::listen_live --exact --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn listen_live() {
        use rodio::Source;
        let sink = std::env::var("YTM_RECOGNIZE_FILE").ok().map(|path| {
            let sink = rodio::DeviceSinkBuilder::open_default_sink().unwrap();
            let song = rodio::Decoder::try_from(std::fs::File::open(&path).unwrap()).unwrap();
            let half = song.total_duration().unwrap_or_default() / 2;
            sink.mixer().add(song.skip_duration(half).amplify(0.3));
            sink
        });
        let r = Recognizer::default();
        let stop = Arc::new(AtomicBool::new(false));
        let rx = capture::start(&stop);
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-recognize-test"));
        let t = Instant::now();
        let phase = r.listen(0, rx, Duration::ZERO, &stop, &api, &crate::proxy::http()).await;
        stop.store(true, Ordering::Relaxed);
        drop(sink);
        match phase {
            Phase::Found(t2) => println!("after {:?}: YouTube Music {} {} by {}", t.elapsed(), t2.id, t2.title, t2.artist_line()),
            Phase::Unsure(h) => println!("after {:?}: Shazam heard {h:?}; no sure YouTube Music song", t.elapsed()),
            Phase::Failed(p) => panic!("{p:?}"),
            _ => panic!("no match"),
        }
    }

    #[test]
    fn each_input_supplies_its_own_fingerprint_audio() {
        let mut output = Ear { rate: 48_000, channels: 2, ..Ear::default() };
        let mut microphone = Ear { rate: 16_000, channels: 1, ..Ear::default() };
        output.hear(vec![0.0; 96_000]);
        microphone.hear(vec![0.25; 32_000]);
        assert!(output.clip().is_none());
        assert_eq!(microphone.clip(), Some((vec![0.25; 32_000], 16_000, 1)));
        assert!(microphone.clip().is_none());

        output.hear(vec![0.75; 48_000]);
        microphone.hear(vec![0.5; 16_000]);
        let (system, rate, channels) = output.clip().unwrap();
        assert_eq!((system.len(), rate, channels), (144_000, 48_000, 2));
        assert_eq!(system[96_000], 0.75);
        let (mic, rate, channels) = microphone.clip().unwrap();
        assert_eq!((mic.len(), rate, channels), (48_000, 16_000, 1));
        assert_eq!(mic[32_000], 0.5);
    }

    #[cfg(target_os = "macos")]
    #[tokio::test(start_paused = true)]
    async fn a_permission_prompt_does_not_use_up_the_listening_window() {
        let r = Recognizer::default();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let stop = AtomicBool::new(false);
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-recognize-test"));
        let http = crate::proxy::http();
        tx.send((Source::Microphone, Event::PermissionPending)).unwrap();
        let mut listen = std::pin::pin!(r.listen(0, rx, Duration::ZERO, &stop, &api, &http));
        tokio::select! {
            _ = &mut listen => panic!("timed out while waiting for permission"),
            _ = tokio::time::sleep(Duration::from_secs(20)) => {}
        }
        assert!(matches!(r.phase(), Some(Phase::Listening { inputs: Inputs::MicrophonePermission, .. })));
        tx.send((Source::Microphone, Event::Rate(16_000, 1))).unwrap();
        tx.send((Source::Microphone, Event::Audio(vec![0.5; 1024]))).unwrap();
        tokio::select! {
            _ = &mut listen => panic!("no listening window left after permission was granted"),
            _ = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
        assert!(matches!(r.phase(), Some(Phase::Listening { hearing: true, inputs: Inputs::Microphone })));
    }

    #[tokio::test]
    async fn one_failed_input_leaves_the_other_listening() {
        for (working, missing) in [(Source::Output, Source::Microphone), (Source::Microphone, Source::Output)] {
            let r = Recognizer::default();
            let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-recognize-test"));
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            tx.send((missing, Event::Failed(Problem::NoDevice))).unwrap();
            tx.send((working, Event::Rate(16_000, 1))).unwrap();
            tx.send((working, Event::Audio(vec![0.25; 2048]))).unwrap();
            let stop = AtomicBool::new(false);
            let http = crate::proxy::http();
            let listen = r.listen(0, rx, Duration::ZERO, &stop, &api, &http);
            let check = async {
                loop {
                    if let Some(Phase::Listening { hearing: true, inputs }) = r.phase() {
                        assert!(inputs == if working == Source::Microphone { Inputs::Microphone } else { Inputs::Output });
                        r.close();
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            };
            tokio::time::timeout(Duration::from_secs(2), async { tokio::join!(listen, check) }).await.unwrap();
        }
    }

    #[test]
    fn resamples_to_16k() {
        let out = to_16k(vec![0.25; 48_000], 48_000);
        assert!((out.len() as i64 - 16_000).abs() < 10, "{}", out.len());
        assert_eq!(to_16k(vec![0.5; 100], 16_000).len(), 100);
    }

    #[test]
    fn resampling_leaves_no_alias() {
        let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        // The middle, without the filter's start and end.
        let mid = |s: &[f32]| s[s.len() / 4..s.len() * 3 / 4].to_vec();
        for rate in [22_050u32, 44_100, 44_101, 48_000, 96_000] {
            let tone = |hz: f32| -> Vec<f32> { (0..3 * rate).map(|i| 0.5 * (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin()).collect() };
            let low = tone(1000.0);
            let out = to_16k(low.clone(), rate);
            assert!((out.len() as i64 - 48_000).abs() <= 20, "{rate} Hz: {} samples", out.len());
            let (a, b) = (rms(&mid(&low)), rms(&mid(&out)));
            assert!((b / a - 1.0).abs() < 0.1, "{rate} Hz: 1 kHz kept {b} of {a}");
            // Above what 16 kHz can hold, and still below the input's Nyquist.
            if rate > 24_000 {
                let high = tone(12_000.0);
                let out = to_16k(high.clone(), rate);
                let (a, b) = (rms(&mid(&high)), rms(&mid(&out)));
                assert!(b < a * 0.05, "{rate} Hz: 12 kHz left {b} of {a}");
            }
        }
    }
}
