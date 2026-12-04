//! Speakers that pull their audio: told a URL, they fetch it (Chromecast and Sonos). The
//! stream served here is the same mixed, equalized samples a sound card gets, as an endless
//! WAV. The first `BURST` of it goes out at once, which a speaker wants buffered before it
//! plays smoothly; the rest at the pace it plays. A seek or pause starts the stream over
//! under a new URL to drop buffered audio. A hard track change stops playback and loads a
//! new URL once the next track is ready.
//!
//! How a speaker is told what to play is its own (`Control`); the rest is here.

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use crossbeam_channel::{Receiver, Sender, unbounded};

pub const RATE: u32 = 44_100;
/// How far ahead of what's playing the stream runs, the first of it going out at once: a
/// speaker with less buffered stops half a second in to buffer for six (a Nest Audio pair
/// did with 3 s). It doesn't slow a pause, seek or skip, which start the stream over.
const BURST: Duration = Duration::from_secs(8);
/// How long after it's sent the speaker plays a sample: the burst it holds, and the
/// moment it takes to start.
pub const LATENCY: Duration = Duration::from_millis(8_400);
/// Frames written at a time: 100 ms.
const CHUNK: u64 = RATE as u64 / 10;
/// Waiting on the speaker's request, and on writing to it.
const TIMEOUT: Duration = Duration::from_secs(5);
/// How long the speaker may take to fetch the stream once told to: past this, it can't
/// reach this computer (most likely a firewall).
const FETCH_WAIT: Duration = Duration::from_secs(8);
/// How long a speaker that hung up the stream may take to fetch it again: a Sonos speaker
/// that heard no sound in its first look waits 10 s before it plays.
const REFETCH_WAIT: Duration = Duration::from_secs(15);
/// The port the stream is served on, if it's free: a fixed one, so a firewall can be told
/// to let it through once. Any free port otherwise.
const STREAM_PORT: u16 = 8770;
/// How long a restarted stream waits for sound before sending silence. A seek may
/// still be finishing, and filling the burst with silence would delay its audio.
const HOLD: Duration = Duration::from_secs(5);

/// The speaker never fetched the stream: it can't reach this computer.
#[derive(Debug)]
pub struct Unreachable;

impl std::fmt::Display for Unreachable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the speaker didn't fetch the stream")
    }
}

impl std::error::Error for Unreachable {}

/// How a kind of speaker is told what to play.
pub trait Control: Send + 'static {
    /// For the log and the thread's name.
    const LABEL: &'static str;
    /// Whether the speaker may hang up the stream and fetch it again (a first look at it,
    /// say), rather than that meaning it's gone. Such a speaker (Sonos) is told to play
    /// only once there's sound to send: what it looks at first has to have some, or it
    /// waits seconds before it plays.
    const REFETCHES: bool = false;

    /// Tells the speaker to play `url`, which it then comes to fetch.
    fn load(&mut self, url: &str) -> anyhow::Result<()>;
    /// Stops what the speaker plays, till the next track is ready. Asked again and again
    /// while waiting: once stopped, it does nothing.
    fn stop(&mut self) -> anyhow::Result<()>;
    /// Sets the speaker's own volume, 0 to 1.
    fn set_volume(&mut self, v: f32);
    /// Looks in on the speaker, quickly: an error if it's gone, or playing something else
    /// now. `streaming`, whether it should be playing the stream.
    fn poll(&mut self, streaming: bool) -> anyhow::Result<()>;
    /// Lets the speaker go back to idle, rather than play on what it has.
    fn goodbye(&mut self);
}

/// A speaker told to play the stream, fetching it.
pub struct Pulled<C: Control> {
    control: C,
    server: Server,
    /// The speaker's fetch; none yet for one told to play once there's sound.
    client: Option<TcpStream>,
}

impl<C: Control> Pulled<C> {
    /// Serves the stream on `local` (the address the speaker reaches this computer at) and
    /// has the speaker fetch it: blocks for as long as that takes (`FETCH_WAIT` at most).
    /// One told to play only once there's sound (`Control::REFETCHES`) isn't told yet, so
    /// whether it can reach this computer shows only once it plays.
    pub fn start(mut control: C, local: IpAddr, speaker: IpAddr) -> anyhow::Result<Self> {
        let server = Server::start(C::LABEL, local, speaker)?;
        let client = if C::REFETCHES { None } else { Some(fetch(&mut control, &server, 0, &AtomicBool::new(false))?) };
        Ok(Self { control, server, client })
    }

    /// Plays `source` until the returned `Stream` is dropped; `lost` is called once if the
    /// speaker goes away.
    pub fn play<S>(self, source: S, has_track: bool, lost: impl Fn() + Send + 'static) -> anyhow::Result<Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        let (ctl, ctls) = unbounded();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new().name(C::LABEL.into()).spawn({
            let stop = stop.clone();
            move || self.run(pcm(source), has_track, &stop, &ctls, lost)
        })?;
        Ok(Stream { ctl, stop, thread: Some(thread) })
    }

    fn run(mut self, mut pcm: impl Iterator<Item = [u8; 4]>, has_track: bool, stop: &AtomicBool, ctls: &Receiver<Ctl>, lost: impl Fn()) {
        let label = C::LABEL;
        let mut n = 0;
        let mut client = self.client;
        // Stream `n` still to be played on the speaker (see `Control::REFETCHES`).
        let mut unloaded = client.is_none();
        let mut playback = if has_track { Playback::Streaming } else { Playback::WaitingForTrack };
        let mut started = Instant::now();
        let mut sent: u64 = 0;
        let mut waiting_for_sound = true;
        let mut chunk = Vec::with_capacity(4 * CHUNK as usize);
        let mut kept = Kept::default();
        // When a speaker that hung up the stream has to have fetched it again by.
        let mut refetch_by: Option<Instant> = None;
        // When the speaker's current fetch began.
        let mut fetched_at = Instant::now();
        let gone = 'stream: loop {
            if stop.load(Ordering::Relaxed) {
                break false;
            }
            if let Some(v) = playback.update(ctls.try_iter()) {
                self.control.set_volume(v.clamp(0.0, 1.0));
            }
            if playback != Playback::Streaming {
                refetch_by = None;
            }
            if playback == Playback::WaitingForTrack {
                drop(client.take());
                if let Err(e) = self.control.stop() {
                    log::warn!("{label}: stopping playback: {e:#}");
                    break true;
                }
            }
            if playback == Playback::Reload {
                n += 1;
                // The old fetch ends first, so the speaker isn't left reading it.
                drop(client.take());
                if C::REFETCHES {
                    // Stopped now, not when there's sound again (resuming, after a pause):
                    // it would play on what it holds till then.
                    if let Err(e) = self.control.stop() {
                        log::warn!("{label}: stopping playback: {e:#}");
                        break true;
                    }
                    unloaded = true;
                } else {
                    match fetch(&mut self.control, &self.server, n, stop) {
                        Ok(c) => client = Some(c),
                        Err(_) if stop.load(Ordering::Relaxed) => break false,
                        Err(e) => {
                            log::warn!("{label}: restarting the stream: {e:#}");
                            break true;
                        }
                    }
                }
                started = Instant::now();
                sent = 0;
                waiting_for_sound = true;
                kept = Kept::default();
                playback = Playback::Streaming;
            }
            if let Err(e) = self.control.poll(playback == Playback::Streaming) {
                log::warn!("{label}: {e:#}");
                break true;
            }
            if let Some(by) = refetch_by {
                match self.server.accept(n, Duration::ZERO, &|| false) {
                    Ok(mut c) => {
                        if kept.replay(&mut c).is_ok() {
                            client = Some(c);
                            refetch_by = None;
                            fetched_at = Instant::now();
                        }
                    }
                    Err(e) if Instant::now() >= by => {
                        log::info!("{label}: the speaker didn't come back: {e:#}");
                        break true;
                    }
                    Err(_) => {}
                }
            }
            let mut hung_up = None;
            let mut sound = None;
            // Drop silence at real-time pace before the burst so a seek that is
            // still finishing doesn't fill the speaker's buffer with silence.
            // One told to play only once there's sound waits for it however long that is: a
            // pause, say.
            if (client.is_some() || unloaded) && playback == Playback::Streaming && waiting_for_sound && (started.elapsed() < HOLD || unloaded) {
                let due = (started.elapsed().as_secs_f64() * RATE as f64) as u64;
                while sent < due && ctls.is_empty() && !stop.load(Ordering::Relaxed) {
                    let frame = pcm.next().unwrap_or([0; 4]);
                    sent += 1;
                    if frame != [0; 4] {
                        sound = Some(frame);
                        break;
                    }
                }
                if sound.is_none() {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
            }
            // Sound now: the speaker is told to play, if it waited for it.
            if unloaded && playback == Playback::Streaming {
                match fetch(&mut self.control, &self.server, n, stop) {
                    Ok(c) => {
                        client = Some(c);
                        fetched_at = Instant::now();
                    }
                    Err(_) if stop.load(Ordering::Relaxed) => break false,
                    Err(e) => {
                        log::warn!("{label}: starting the stream: {e:#}");
                        break true;
                    }
                }
                unloaded = false;
            }
            if let Some(frame) = sound {
                waiting_for_sound = false;
                started = Instant::now();
                sent = 1;
                kept.add::<C>(&frame);
                if let Some(c) = &mut client
                    && let Err(e) = c.write_all(&frame)
                {
                    hung_up = Some(e);
                }
            } else if client.is_some() || refetch_by.is_some() {
                // A fetch that has gone on past the speaker's looks is the one it plays:
                // fetched again after that, it carries on from where it is.
                if client.is_some() && fetched_at.elapsed() > LOOKS {
                    kept.close();
                }
                // Up to `BURST` ahead of what's played: the speaker reads it as it plays.
                // Waiting for it to fetch again, the music goes on all the same (kept for
                // it while it's still looking), rather than hold up the song.
                let due = ((started.elapsed() + BURST).as_secs_f64() * RATE as f64) as u64;
                while sent < due && ctls.is_empty() && !stop.load(Ordering::Relaxed) {
                    chunk.clear();
                    for _ in 0..(due - sent).min(CHUNK) {
                        chunk.extend(pcm.next().unwrap_or([0; 4]));
                        sent += 1;
                    }
                    kept.add::<C>(&chunk);
                    if let Some(c) = &mut client
                        && let Err(e) = c.write_all(&chunk)
                    {
                        hung_up = Some(e);
                        break;
                    }
                }
            }
            if let Some(e) = hung_up {
                if !C::REFETCHES {
                    log::info!("{label}: the speaker stopped fetching: {e}");
                    break 'stream true;
                }
                // It may be back for the same stream (a Sonos speaker looks at the start
                // and the end of it before it plays it): it gets what it missed.
                log::info!("{label}: the speaker hung up the stream ({e}), waiting for it to fetch it again");
                drop(client.take());
                refetch_by = Some(Instant::now() + REFETCH_WAIT);
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        // Hands the mixer back (its bridge is in `pcm`) and ends the fetch before the
        // goodbye, which the engine doesn't wait for.
        drop(pcm);
        drop(client);
        drop(self.server);
        self.control.goodbye();
        if gone {
            lost();
        }
    }
}

/// The start of a stream, for a speaker that fetches it again (`Control::REFETCHES`): it
/// asks for it from the start, and its first look shouldn't cost the start of the song.
#[derive(Default)]
struct Kept {
    bytes: Vec<u8>,
    /// Past `REPLAY`: a fetch later than that gets the stream from where it is.
    full: bool,
}

/// How much of a stream's start is kept for a fetch again: its looks come in its first
/// moments, and a burst's worth goes out at once.
const REPLAY: Duration = Duration::from_secs(20);
/// How long a speaker's looks at a stream last at most: a fetch longer than this is
/// the one it plays, and nothing is replayed after it.
const LOOKS: Duration = Duration::from_secs(2);

impl Kept {
    fn add<C: Control>(&mut self, bytes: &[u8]) {
        if !C::REFETCHES || self.full {
            return;
        }
        if self.bytes.len() as f64 >= REPLAY.as_secs_f64() * RATE as f64 * 4.0 {
            self.close();
            return;
        }
        self.bytes.extend_from_slice(bytes);
    }

    /// Nothing more is kept, nor replayed.
    fn close(&mut self) {
        self.full = true;
        self.bytes = Vec::new();
    }

    fn replay(&self, c: &mut TcpStream) -> std::io::Result<()> {
        c.write_all(&self.bytes)
    }
}

/// Tells the speaker to play stream `n` and waits for it to fetch it (or for `stop`). The
/// fetch is waited for meanwhile: a speaker may fetch the stream before it answers.
fn fetch<C: Control>(control: &mut C, server: &Server, n: u64, stop: &AtomicBool) -> anyhow::Result<TcpStream> {
    let failed = AtomicBool::new(false);
    std::thread::scope(|s| {
        let fetched = s.spawn(|| server.accept(n, FETCH_WAIT, &|| stop.load(Ordering::Relaxed) || failed.load(Ordering::Relaxed)));
        let loaded = control.load(&server.url(n));
        if loaded.is_err() {
            failed.store(true, Ordering::Relaxed);
        }
        let fetched = fetched.join().map_err(|_| anyhow!("waiting for the fetch panicked"))?;
        loaded.and(fetched)
    })
}

/// `source` made 44.1 kHz stereo 16-bit, a frame at a time.
fn pcm<S: rodio::Source>(source: S) -> impl Iterator<Item = [u8; 4]> {
    let mut source = rodio::source::UniformSourceIterator::new(source, std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(RATE).unwrap());
    std::iter::repeat_with(move || {
        let mut frame = [0u8; 4];
        for side in 0..2 {
            let s = (source.next().unwrap_or(0.0).clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            frame[side * 2..side * 2 + 2].copy_from_slice(&s.to_le_bytes());
        }
        frame
    })
}

/// Serves the stream to the speaker, and nothing else on the network: only to its address,
/// and under a random path. It listens while the speaker plays, and stops with it.
struct Server {
    label: &'static str,
    listener: TcpListener,
    speaker: IpAddr,
    base: String,
}

impl Server {
    fn start(label: &'static str, local: IpAddr, speaker: IpAddr) -> anyhow::Result<Self> {
        let listener = TcpListener::bind((local, STREAM_PORT)).or_else(|_| TcpListener::bind((local, 0))).context("serving the stream")?;
        let port = listener.local_addr()?.port();
        let mut token = [0u8; 12];
        getrandom::fill(&mut token).map_err(|e| anyhow!("{e}"))?;
        let token: String = token.iter().map(|b| format!("{b:02x}")).collect();
        log::info!("{label}: serving the stream on port {port}");
        Ok(Self { label, listener, speaker, base: format!("http://{}/{token}/", SocketAddr::new(local, port)) })
    }

    fn url(&self, n: u64) -> String {
        format!("{}{n}.wav", self.base)
    }

    /// Waits for the speaker to ask for stream `n` (until `stop`), and answers with its
    /// header.
    fn accept(&self, n: u64, wait: Duration, stop: &dyn Fn() -> bool) -> anyhow::Result<TcpStream> {
        let label = self.label;
        let path = self.url(n).split_once("//").and_then(|(_, rest)| rest.split_once('/')).map(|(_, p)| format!("/{p}")).unwrap_or_default();
        self.listener.set_nonblocking(true)?;
        let until = Instant::now() + wait;
        // Tried once at least: with no `wait`, whether it's there now.
        let mut first = true;
        while std::mem::take(&mut first) || Instant::now() < until {
            if stop() {
                bail!("stopped");
            }
            match self.listener.accept() {
                // Anyone else is hung up on before a byte is read.
                Ok((_, from)) if from.ip() != self.speaker => log::info!("{label}: turned away {from}, not the speaker ({})", self.speaker),
                Ok((mut s, from)) => {
                    s.set_nonblocking(false)?;
                    s.set_read_timeout(Some(TIMEOUT))?;
                    s.set_write_timeout(Some(TIMEOUT))?;
                    let mut head = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 16 * 1024 {
                        match s.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(k) => head.extend_from_slice(&buf[..k]),
                        }
                    }
                    let line = String::from_utf8_lossy(&head);
                    log::debug!("{label}: {from} asked: {}", line.lines().next().unwrap_or_default());
                    let mut words = line.split_whitespace();
                    let (method, asked) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
                    if asked != path {
                        log::debug!("{label}: {from} asked for something else");
                        let _ = s.write_all(b"HTTP/1.0 404 Not Found\r\n\r\n");
                        continue;
                    }
                    // A look before the fetch: the headers, and no stream.
                    if method == "HEAD" {
                        let _ = s.write_all(b"HTTP/1.0 200 OK\r\nContent-Type: audio/wav\r\n\r\n");
                        continue;
                    }
                    let mut head = b"HTTP/1.0 200 OK\r\nContent-Type: audio/wav\r\n\r\n".to_vec();
                    head.extend(wav_header());
                    s.write_all(&head)?;
                    let _ = s.set_nodelay(true);
                    return Ok(s);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    if Instant::now() < until {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                Err(e) => return Err(e).context("serving the stream"),
            }
        }
        Err(Unreachable.into())
    }
}

/// A WAV header for 44.1 kHz stereo 16-bit of no set length.
fn wav_header() -> Vec<u8> {
    let mut h = Vec::with_capacity(44);
    h.extend(b"RIFF");
    h.extend(u32::MAX.to_le_bytes());
    h.extend(b"WAVEfmt ");
    h.extend(16u32.to_le_bytes());
    h.extend(1u16.to_le_bytes());
    h.extend(2u16.to_le_bytes());
    h.extend(RATE.to_le_bytes());
    h.extend((RATE * 4).to_le_bytes());
    h.extend(4u16.to_le_bytes());
    h.extend(16u16.to_le_bytes());
    h.extend(b"data");
    h.extend(u32::MAX.to_le_bytes());
    h
}

enum Ctl {
    Flush,
    WaitForTrack,
    TrackReady,
    Volume(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Playback {
    Streaming,
    WaitingForTrack,
    Reload,
}

impl Playback {
    fn update(&mut self, controls: impl IntoIterator<Item = Ctl>) -> Option<f32> {
        let mut volume = None;
        for control in controls {
            match control {
                Ctl::WaitForTrack => *self = Self::WaitingForTrack,
                Ctl::TrackReady if *self == Self::WaitingForTrack => *self = Self::Reload,
                Ctl::Flush if *self == Self::Streaming => *self = Self::Reload,
                Ctl::Volume(v) => volume = Some(v),
                _ => {}
            }
        }
        volume
    }
}

/// A speaker playing. Dropping it stops the music there.
pub struct Stream {
    ctl: Sender<Ctl>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Stream {
    /// Starts the stream over, so what the speaker has buffered is dropped.
    pub fn flush(&self) {
        let _ = self.ctl.send(Ctl::Flush);
    }

    /// Stops the old track now. The next load needs a decoder feeding the mixer.
    pub fn wait_for_track(&self) {
        let _ = self.ctl.send(Ctl::WaitForTrack);
    }

    pub fn track_ready(&self) {
        let _ = self.ctl.send(Ctl::TrackReady);
    }

    /// Sets the speaker's own volume, 0 to 1.
    pub fn set_volume(&self, v: f32) {
        let _ = self.ctl.send(Ctl::Volume(v));
    }
}

impl Drop for Stream {
    /// Stops the music without waiting on the speaker's goodbye.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hard_cut_reloads_only_when_the_latest_track_is_ready() {
        let mut playback = Playback::Streaming;
        playback.update([Ctl::TrackReady]);
        assert_eq!(playback, Playback::Streaming);

        playback.update([Ctl::WaitForTrack, Ctl::TrackReady, Ctl::WaitForTrack]);
        assert_eq!(playback, Playback::WaitingForTrack);
        assert_eq!(playback.update([Ctl::Flush, Ctl::Volume(0.5)]), Some(0.5));
        assert_eq!(playback, Playback::WaitingForTrack);

        playback.update([Ctl::TrackReady, Ctl::TrackReady]);
        assert_eq!(playback, Playback::Reload);
    }

    fn fetch(server: &Server, method: &str) -> anyhow::Result<TcpStream> {
        let path = server.url(0).split_once("127.0.0.1").unwrap().1.split_once('/').unwrap().1.to_owned();
        let mut s = TcpStream::connect(server.listener.local_addr().unwrap()).unwrap();
        s.write_all(format!("{method} /{path} HTTP/1.1\r\n\r\n").as_bytes()).unwrap();
        server.accept(0, Duration::from_millis(500), &|| false)
    }

    #[test]
    fn the_stream_goes_only_to_the_speaker() {
        let local = IpAddr::from([127, 0, 0, 1]);
        let elsewhere = Server::start("test", local, IpAddr::from([192, 0, 2, 1])).unwrap();
        assert!(fetch(&elsewhere, "GET").unwrap_err().downcast_ref::<Unreachable>().is_some());
        drop(elsewhere);
        assert!(fetch(&Server::start("test", local, local).unwrap(), "GET").is_ok());
        let stopped = Server::start("test", local, local).unwrap();
        assert!(stopped.accept(0, Duration::from_secs(5), &|| true).is_err());
    }

    #[test]
    fn a_look_at_the_stream_isnt_the_fetch() {
        let local = IpAddr::from([127, 0, 0, 1]);
        let server = Server::start("test", local, local).unwrap();
        // Answered, and still waiting for the real fetch, which doesn't come.
        assert!(fetch(&server, "HEAD").unwrap_err().downcast_ref::<Unreachable>().is_some());
    }

    struct Refetching;
    impl Control for Refetching {
        const LABEL: &'static str = "test";
        const REFETCHES: bool = true;
        fn load(&mut self, _: &str) -> anyhow::Result<()> {
            Ok(())
        }
        fn stop(&mut self) -> anyhow::Result<()> {
            Ok(())
        }
        fn set_volume(&mut self, _: f32) {}
        fn poll(&mut self, _: bool) -> anyhow::Result<()> {
            Ok(())
        }
        fn goodbye(&mut self) {}
    }

    #[test]
    fn only_the_start_of_a_stream_is_replayed() {
        let mut kept = Kept::default();
        kept.add::<Refetching>(&[1, 2, 3, 4]);
        kept.add::<Refetching>(&[5, 6, 7, 8]);
        assert_eq!(kept.bytes, [1, 2, 3, 4, 5, 6, 7, 8]);
        // Once the speaker plays a fetch, a later one carries on from where it is.
        kept.close();
        kept.add::<Refetching>(&[9, 9, 9, 9]);
        assert!(kept.bytes.is_empty());
        // Past `REPLAY`, the same.
        let mut long = Kept::default();
        let second = vec![0u8; RATE as usize * 4];
        for _ in 0..=REPLAY.as_secs() {
            long.add::<Refetching>(&second);
        }
        long.add::<Refetching>(&second);
        assert!(long.full && long.bytes.is_empty());
    }

    #[test]
    fn the_wav_header_is_44_bytes() {
        let h = wav_header();
        assert_eq!(h.len(), 44);
        assert_eq!(&h[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(h[24..28].try_into().unwrap()), RATE);
    }
}
