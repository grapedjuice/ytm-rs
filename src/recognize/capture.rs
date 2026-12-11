//! Mono samples from the default microphone or from what the computer plays.
//! Output capture uses WASAPI loopback on Windows, a Core Audio tap on macOS 14.6
//! and later, and the default output's monitor through `parec` on Linux.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::Problem;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Output,
    Microphone,
}

impl Source {
    fn open_error(self) -> Problem {
        match self {
            Self::Output => Problem::Unsupported,
            Self::Microphone => Problem::MicrophoneUnavailable,
        }
    }
}

pub enum Event {
    #[cfg(target_os = "macos")]
    PermissionPending,
    /// The open stream's sample rate and channel count before folding to mono.
    Rate(u32, usize),
    Audio(Vec<f32>),
    Failed(Problem),
}

pub type Rx = tokio::sync::mpsc::UnboundedReceiver<(Source, Event)>;

#[derive(Clone)]
struct Tx {
    source: Source,
    channel: tokio::sync::mpsc::UnboundedSender<(Source, Event)>,
}

impl Tx {
    fn send(&self, event: Event) {
        let _ = self.channel.send((self.source, event));
    }
}

/// Open both devices independently so a permission prompt or a missing device can't
/// prevent the other stream from starting.
pub fn start(stop: &std::sync::Arc<AtomicBool>) -> Rx {
    let (channel, rx) = tokio::sync::mpsc::unbounded_channel();
    for source in [Source::Output, Source::Microphone] {
        let tx = Tx { source, channel: channel.clone() };
        let stop = stop.clone();
        if let Err(e) = std::thread::Builder::new().name(format!("recognize-{source:?}")).spawn(move || record(&stop, &tx)) {
            log::warn!("recognize: {source:?}: {e}");
            let _ = channel.send((source, Event::Failed(source.open_error())));
        }
    }
    rx
}

/// Records until `stop`. Blocks: run it on a thread of its own.
fn record(stop: &AtomicBool, tx: &Tx) {
    let result = run(tx.source, stop, tx);
    // Opening a Bluetooth headset's microphone can change its output format. Reopen
    // the tap on the new format without interrupting the microphone.
    #[cfg(target_os = "macos")]
    let result = if tx.source == Source::Output && result == Err(Problem::DeviceChanged) {
        let mut result = result;
        for _ in 0..3 {
            std::thread::sleep(Duration::from_millis(250));
            if stop.load(Ordering::Relaxed) {
                return;
            }
            result = run(tx.source, stop, tx);
            if result.is_ok() {
                break;
            }
        }
        result
    } else {
        result
    };
    if let Err(p) = result {
        log::warn!("recognize: {:?}: {p:?}", tx.source);
        tx.send(Event::Failed(p));
    }
}

/// How often it looks at `stop`.
const TICK: Duration = Duration::from_millis(50);

#[cfg(any(windows, target_os = "macos"))]
fn run(source: Source, stop: &AtomicBool, tx: &Tx) -> Result<(), Problem> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};

    let host = cpal::default_host();
    let (device, config) = match source {
        Source::Microphone => {
            #[cfg(target_os = "macos")]
            if !microphone_allowed(stop, tx) || stop.load(Ordering::Relaxed) {
                return Err(Problem::MicrophoneUnavailable);
            }
            let device = host.default_input_device().ok_or(Problem::MicrophoneUnavailable)?;
            let config = device.default_input_config().map_err(|e| failed(e, Problem::MicrophoneUnavailable))?;
            (device, config)
        }
        Source::Output => {
            // cpal only taps an output if it has no input of its own. Opening a headset's
            // input here would silently use its microphone.
            #[cfg(target_os = "macos")]
            if !macos_at_least(14, 6) {
                return Err(Problem::Unsupported);
            }
            let device = host.default_output_device().ok_or(Problem::NoDevice)?;
            #[cfg(target_os = "macos")]
            if device.supports_input() {
                return Err(Problem::HeadsetOutput);
            }
            let config = device.default_output_config().map_err(|e| failed(e, Problem::NoDevice))?;
            (device, config)
        }
    };
    // Canceled while the device took its time to answer.
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let channels = config.channels() as usize;
    fn build<T: SizedSample>(device: &cpal::Device, config: cpal::StreamConfig, channels: usize, tx: &Tx, lost: std::sync::Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error>
    where
        f32: FromSample<T>,
    {
        let tx = tx.clone();
        let audio = move |data: &[T], _: &_| {
            tx.send(Event::Audio(mono(data, channels)));
        };
        // The device went away or changed format: this recording is over. Not a glitch, nor
        // the stream following a new default output.
        let err = move |e: cpal::Error| {
            use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            if !matches!(e.kind(), Xrun | RealtimeDenied | DeviceChanged) {
                log::warn!("recognize: capture: {e}");
                lost.store(true, Ordering::Relaxed);
            }
        };
        device.build_input_stream(config, audio, err, None)
    }
    let c = config.config();
    let lost = std::sync::Arc::new(AtomicBool::new(false));
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, c, channels, tx, lost.clone()),
        SampleFormat::I16 => build::<i16>(&device, c, channels, tx, lost.clone()),
        SampleFormat::I32 => build::<i32>(&device, c, channels, tx, lost.clone()),
        f => {
            log::warn!("recognize: can't record {f}");
            return Err(source.open_error());
        }
    }
    .map_err(|e| failed(e, source.open_error()))?;
    stream.play().map_err(|e| failed(e, source.open_error()))?;
    log::info!("recognize: capturing {source:?} at {} Hz, {channels} channels, {}", config.sample_rate(), config.sample_format());
    tx.send(Event::Rate(config.sample_rate(), channels));
    while !stop.load(Ordering::Relaxed) {
        if lost.load(Ordering::Relaxed) {
            return Err(Problem::DeviceChanged);
        }
        std::thread::sleep(TICK);
    }
    Ok(())
}

/// Without permission Core Audio can deliver silence as if the microphone worked.
#[cfg(target_os = "macos")]
fn microphone_allowed(stop: &AtomicBool, events: &Tx) -> bool {
    use objc2_av_foundation::{AVAuthorizationStatus as Status, AVCaptureDevice, AVMediaTypeAudio};
    // AVMediaTypeAudio is a valid capture media type on every supported macOS version.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else { return false };
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        Status::Authorized => true,
        Status::NotDetermined => {
            events.send(Event::PermissionPending);
            let (tx, rx) = std::sync::mpsc::channel();
            let reply = block2::RcBlock::new(move |granted: objc2::runtime::Bool| {
                let _ = tx.send(granted.as_bool());
            });
            unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &reply) };
            while !stop.load(Ordering::Relaxed) {
                match rx.recv_timeout(TICK) {
                    Ok(granted) => return granted,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
            false
        }
        _ => false,
    }
}

/// The macOS version is `major.minor` or later.
#[cfg(target_os = "macos")]
fn macos_at_least(major: u32, minor: u32) -> bool {
    let out = std::process::Command::new("sw_vers").arg("-productVersion").output().ok();
    let v = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    let mut parts = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (major, minor)
}

/// `parec`, PulseAudio's, which PipeWire's Pulse server answers too: no library linked,
/// so the app starts without either. It mixes down and resamples: the audio comes as the
/// fingerprint wants it.
#[cfg(target_os = "linux")]
fn run(source: Source, stop: &AtomicBool, tx: &Tx) -> Result<(), Problem> {
    use std::io::Read;
    use std::process::{Command, Stdio};

    let rate = super::signature::SAMPLE_RATE;
    // Not installed (pulseaudio-utils; libpulse on Arch).
    let mut child = Command::new("parec")
        .arg(match source {
            Source::Output => "--device=@DEFAULT_MONITOR@",
            Source::Microphone => "--device=@DEFAULT_SOURCE@",
        })
        .args(["--raw", "--format=float32le", "--channels=1", "--latency-msec=50", "--client-name=ytm-rs"])
        .arg(format!("--rate={rate}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| failed(format!("parec: {e}"), source.open_error()))?;
    let mut out = child.stdout.take().ok_or(Problem::Unsupported)?;
    log::info!("recognize: capturing {source:?} at {rate} Hz, 1 channel, f32");
    tx.send(Event::Rate(rate, 1));
    let audio = tx.clone();
    // Reads until parec is gone: 50 ms at a time.
    let reader = std::thread::spawn(move || {
        let mut buf = vec![0u8; rate as usize / 20 * 4];
        while out.read_exact(&mut buf).is_ok() {
            audio.send(Event::Audio(buf.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()));
        }
    });
    let done = loop {
        if stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        // No sound server, or no output to listen to.
        if let Ok(Some(status)) = child.try_wait() {
            let mut why = String::new();
            let _ = child.stderr.take().map(|mut e| e.read_to_string(&mut why));
            let problem = match source {
                Source::Output => Problem::NoDevice,
                Source::Microphone => Problem::MicrophoneUnavailable,
            };
            break Err(failed(format!("parec {status}: {}", why.trim()), problem));
        }
        std::thread::sleep(TICK);
    };
    let _ = child.kill();
    let _ = child.wait();
    let _ = reader.join();
    done
}
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn run(_source: Source, _stop: &AtomicBool, _tx: &Tx) -> Result<(), Problem> {
    Err(Problem::Unsupported)
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn failed(e: impl std::fmt::Display, p: Problem) -> Problem {
    log::warn!("recognize: capture: {e}");
    p
}

/// Interleaved frames as mono: the front left and right, which is where stereo music plays
/// on a surround output too (rodio's mono would keep the left alone).
#[cfg(any(windows, target_os = "macos"))]
fn mono<T: Copy>(data: &[T], channels: usize) -> Vec<f32>
where
    f32: cpal::FromSample<T>,
{
    use cpal::FromSample;
    match channels {
        0 => Vec::new(),
        1 => data.iter().map(|&s| f32::from_sample_(s)).collect(),
        n => data.chunks_exact(n).map(|f| (f32::from_sample_(f[0]) + f32::from_sample_(f[1])) / 2.0).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records a second of what plays (silence will do, but not on Windows, where WASAPI
    /// sends nothing for it), and stops when asked. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored recognize::capture::tests::records --nocapture`
    #[test]
    #[ignore]
    fn records() {
        records_from(Source::Output);
    }

    /// Local hardware check. Play sound on the computer and near the microphone.
    /// This only counts frames and measures peaks. It never saves or submits audio.
    #[tokio::test]
    #[ignore = "requires simultaneous output and microphone capture"]
    async fn records_both_inputs() {
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let mut rx = start(&stop);
        let mut samples = [0; 2];
        let mut peaks = [0.0_f32; 2];
        let mut rates = [0; 2];
        let _ = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some((source, event)) = rx.recv().await {
                let i = source as usize;
                match event {
                    #[cfg(target_os = "macos")]
                    Event::PermissionPending => {}
                    Event::Rate(rate, _) => rates[i] = rate,
                    Event::Audio(a) => {
                        samples[i] += a.len();
                        peaks[i] = a.iter().fold(peaks[i], |peak, s| peak.max(s.abs()));
                    }
                    Event::Failed(p) => println!("{source:?}: {p:?}"),
                }
            }
        }).await;
        stop.store(true, Ordering::Relaxed);
        for source in [Source::Output, Source::Microphone] {
            let i = source as usize;
            println!("{source:?}: {} samples at {} Hz, peak {:.5}", samples[i], rates[i], peaks[i]);
        }
        assert!(samples.iter().all(|&n| n > 0));
        assert!(peaks.iter().all(|&p| p > 1e-4));
    }

    fn records_from(source: Source) {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let recording = stop.clone();
        let t = std::thread::spawn(move || record(&recording, &Tx { source, channel: tx }));
        std::thread::sleep(Duration::from_secs(1));
        stop.store(true, Ordering::Relaxed);
        t.join().unwrap();
        let (mut rate, mut channels, mut samples) = (0, 0, 0);
        while let Ok((_, e)) = rx.try_recv() {
            match e {
                #[cfg(target_os = "macos")]
                Event::PermissionPending => {}
                Event::Rate(r, c) => (rate, channels) = (r, c),
                Event::Audio(a) => samples += a.len(),
                Event::Failed(p) => panic!("{p:?}"),
            }
        }
        println!("{samples} samples at {rate} Hz from {channels} channels");
        assert!(rate > 0 && samples as u32 > rate / 2, "{samples} samples at {rate} Hz");
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn mono_is_the_front_pair() {
        // 5.1: front left, front right, center, LFE, back left, back right.
        let frames = [0.2f32, 0.4, 0.9, 0.9, 0.9, 0.9, -0.2, 0.0, 0.0, 0.0, 0.0, 0.0];
        let m = mono(&frames, 6);
        assert_eq!(m.len(), 2);
        assert!((m[0] - 0.3).abs() < 1e-6 && (m[1] + 0.1).abs() < 1e-6);
        assert_eq!(mono(&[0.5f32, -0.5], 1), vec![0.5, -0.5]);
        assert!((mono(&[i16::MIN, i16::MIN], 2)[0] + 1.0).abs() < 1e-6);
    }
}
