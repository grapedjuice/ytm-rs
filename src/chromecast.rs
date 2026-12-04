//! Chromecast (Google Cast) speakers as an output device: Nest and Google Home speakers,
//! Chromecast Audio, TVs and speakers with Cast built in, and the groups and stereo pairs
//! made of them in Google Home, each of which shows up as one speaker.
//!
//! A Cast speaker pulls its audio: told a URL, it fetches it. So the speaker's own media
//! player (the Default Media Receiver) is pointed at a stream served here, of the same
//! mixed, equalized samples a sound card gets, as an endless WAV. The first `BURST` of it
//! goes out at once, which the speaker wants buffered before it plays smoothly; the rest at
//! the pace it plays. A seek or pause starts the stream over under a new URL to drop
//! buffered audio. A hard track change stops playback and loads a new URL once the
//! next track is ready.
//!
//! Its controls go over Cast's own channel: TLS to the speaker, carrying length-prefixed
//! protobuf `CastMessage`s whose payloads are JSON.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use crossbeam_channel::{Receiver, Sender, unbounded};
use serde_json::{Value, json};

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
/// Waiting on the speaker's answers, and on connecting to it.
const TIMEOUT: Duration = Duration::from_secs(5);
/// How long the speaker may take to fetch the stream once told to: past this, it can't
/// reach this computer (most likely a firewall).
const FETCH_WAIT: Duration = Duration::from_secs(8);
/// The port the stream is served on, if it's free: a fixed one, so a firewall can be told
/// to let it through once. Any free port otherwise.
const STREAM_PORT: u16 = 8770;
/// How long a restarted stream waits for sound before sending silence. A seek may
/// still be finishing, and filling the burst with silence would delay its audio.
const HOLD: Duration = Duration::from_secs(5);
/// Cast's channel sends a PING every 5 s and hangs up on a sender that doesn't.
const HEARTBEAT: Duration = Duration::from_secs(5);
/// The most a message from the speaker may be: its statuses are a few KB.
const MAX_MESSAGE: usize = 1 << 20;

/// Google's media player on every Cast device, which plays a URL it's given.
const MEDIA_RECEIVER: &str = "CC1AD845";
const NS_CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const NS_HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const NS_RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const NS_MEDIA: &str = "urn:x-cast:com.google.cast.media";
const SENDER: &str = "sender-0";
const RECEIVER: &str = "receiver-0";

const SERVICE: &str = "_googlecast._tcp.local.";

/// A speaker (or group of them) found on the network.
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    /// Its Cast id: a group's or pair's is its own, not a member's.
    pub id: String,
    pub name: String,
    addr: SocketAddr,
}

static SPEAKERS: LazyLock<Mutex<HashMap<String, Speaker>>> = LazyLock::new(Default::default);
/// Speakers asked whether they'd play, and when: one announcing itself again (its status
/// in the announcement changes as it plays) isn't asked again straight away.
static CHECKED: LazyLock<Mutex<HashMap<String, (Speaker, Instant)>>> = LazyLock::new(Default::default);
const RECHECK: Duration = Duration::from_secs(60);
static BROWSING: AtomicBool = AtomicBool::new(false);
/// Settings › Find speakers on your network, as for AirPlay.
static ALLOWED: AtomicBool = AtomicBool::new(false);
static DAEMON: Mutex<Option<mdns_sd::ServiceDaemon>> = Mutex::new(None);

/// A lock that a thread which panicked holding it doesn't make unusable.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Allows looking for speakers, or stops looking and forgets the ones found.
pub fn set_allowed(on: bool) {
    ALLOWED.store(on, Ordering::Relaxed);
    if !on {
        if let Some(d) = lock(&DAEMON).take() {
            let _ = d.shutdown();
        }
        lock(&SPEAKERS).clear();
        lock(&CHECKED).clear();
        BROWSING.store(false, Ordering::Relaxed);
    }
}

/// Starts looking for speakers, once, if that's allowed.
pub fn discover() {
    if !ALLOWED.load(Ordering::Relaxed) || BROWSING.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new().name("cast-mdns".into()).spawn(|| {
        let daemon = match mdns_sd::ServiceDaemon::new() {
            Ok(d) => d,
            Err(e) => {
                log::warn!("cast: can't look for speakers: {e}");
                BROWSING.store(false, Ordering::Relaxed);
                return;
            }
        };
        {
            let mut slot = lock(&DAEMON);
            // Turned off while it started: `set_allowed` had no daemon to stop, and the
            // next turn on starts afresh.
            if !ALLOWED.load(Ordering::Relaxed) {
                let _ = daemon.shutdown();
                BROWSING.store(false, Ordering::Relaxed);
                return;
            }
            // Turned off and on while it started: the later one already looks.
            if slot.is_some() {
                let _ = daemon.shutdown();
                return;
            }
            *slot = Some(daemon.clone());
        }
        let events = match daemon.browse(SERVICE) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("cast: can't look for speakers: {e}");
                return;
            }
        };
        while let Ok(event) = events.recv() {
            match event {
                mdns_sd::ServiceEvent::ServiceResolved(s) => {
                    let props = &s.txt_properties;
                    let txt = |k| props.get_property_val_str(k);
                    let Some(ip) = s.get_addresses_v4().into_iter().min() else { continue };
                    let Some(id) = txt("id").map(|id| id.replace('-', "").to_lowercase()) else { continue };
                    let name = txt("fn").unwrap_or("Chromecast").to_owned();
                    let sp = Speaker { id, name, addr: SocketAddr::new(IpAddr::V4(ip), s.port) };
                    let fullname = s.fullname.clone();
                    if lock(&SPEAKERS).get(&fullname) == Some(&sp) {
                        continue;
                    }
                    let asked = Instant::now();
                    {
                        let mut checked = lock(&CHECKED);
                        if checked.get(&fullname).is_some_and(|(c, at)| *c == sp && at.elapsed() < RECHECK) {
                            continue;
                        }
                        checked.insert(fullname.clone(), (sp.clone(), asked));
                    }
                    // Asked aside: a speaker slow to answer doesn't hold up the others.
                    let _ = std::thread::Builder::new().name("cast-check".into()).spawn(move || admit(fullname, sp, asked));
                }
                mdns_sd::ServiceEvent::ServiceRemoved(_, fullname) => {
                    // In this order, so a check finishing meanwhile doesn't list it again.
                    lock(&CHECKED).remove(&fullname);
                    lock(&SPEAKERS).remove(&fullname);
                }
                _ => {}
            }
        }
        let _ = daemon.shutdown();
    });
    if let Err(e) = spawned {
        log::warn!("cast: can't look for speakers: {e}");
        BROWSING.store(false, Ordering::Relaxed);
    }
}

/// Lists `sp` if it would play: a speaker in a stereo pair (or one that can't play audio
/// it's sent) says the media player isn't available, and only its pair can be played on.
fn admit(fullname: String, sp: Speaker, asked: Instant) {
    match plays_media(sp.addr) {
        Ok(true) => {
            let mut all = lock(&SPEAKERS);
            // Not if it went (or looking was turned off, or it was asked again) meanwhile.
            let current = lock(&CHECKED).get(&fullname).is_some_and(|(c, at)| *c == sp && *at == asked);
            if ALLOWED.load(Ordering::Relaxed) && current {
                log::info!("cast: found {:?} at {}", sp.name, sp.addr);
                all.insert(fullname, sp);
            }
        }
        Ok(false) => log::info!("cast: {:?} at {} won't play on its own (in a pair or group?)", sp.name, sp.addr),
        Err(e) => log::info!("cast: {:?} at {} didn't answer: {e:#}", sp.name, sp.addr),
    }
}

fn plays_media(addr: SocketAddr) -> anyhow::Result<bool> {
    let mut ch = Channel::open(addr)?;
    let id = ch.request(NS_RECEIVER, json!({ "type": "GET_APP_AVAILABILITY", "appId": [MEDIA_RECEIVER] }))?;
    let answer = ch.wait(|_, p| p["requestId"] == id)?;
    Ok(answer["availability"][MEDIA_RECEIVER] == "APP_AVAILABLE")
}

/// The speakers on the network, by name.
pub fn speakers() -> Vec<Speaker> {
    let mut all: Vec<Speaker> = lock(&SPEAKERS).values().cloned().collect();
    all.sort_by_key(|s| s.name.to_lowercase());
    all.dedup_by(|a, b| a.id == b.id);
    all
}

/// Why a speaker couldn't be played on, for people.
#[derive(Debug)]
pub enum Failure {
    /// It wouldn't start the media player: busy with something it won't leave, or part of
    /// a pair (which is played on instead).
    Refused,
    /// It never fetched the stream: it can't reach this computer.
    Unreachable,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Refused => "the speaker refused to play",
            Self::Unreachable => "the speaker didn't fetch the stream",
        })
    }
}

impl std::error::Error for Failure {}

pub fn describe(e: &anyhow::Error) -> String {
    match e.downcast_ref::<Failure>() {
        Some(Failure::Refused) => tr!("cast-refused").to_owned(),
        Some(Failure::Unreachable) => tr!("cast-unreachable").to_owned(),
        None => tr!("airplay-failed").to_owned(),
    }
}

#[cfg(not(target_os = "android"))]
type Tls = native_tls::TlsStream<TcpStream>;
#[cfg(target_os = "android")]
type Tls = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

#[cfg(not(target_os = "android"))]
fn tls_connect(tcp: TcpStream) -> anyhow::Result<Tls> {
    let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build()?;
    tls.connect("cast", tcp).map_err(|e| anyhow!("TLS: {e}"))
}

/// Android has no OpenSSL: rustls, taking whatever certificate the speaker shows, as
/// native-tls is told to above.
#[cfg(target_os = "android")]
fn tls_connect(mut tcp: TcpStream) -> anyhow::Result<Tls> {
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{DigitallySignedStruct, SignatureScheme};

    #[derive(Debug)]
    struct AnyCert(Arc<rustls::crypto::CryptoProvider>);
    impl ServerCertVerifier for AnyCert {
        fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
        }
        fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            self.0.signature_verification_algorithms.supported_schemes()
        }
    }

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCert(provider)))
        .with_no_client_auth();
    let mut conn = rustls::ClientConnection::new(Arc::new(config), ServerName::try_from("cast")?.to_owned())?;
    while conn.is_handshaking() {
        conn.complete_io(&mut tcp).map_err(|e| anyhow!("TLS: {e}"))?;
    }
    Ok(rustls::StreamOwned::new(conn, tcp))
}

/// Cast's control channel to a speaker.
struct Channel {
    tls: Tls,
    /// Bytes read but not yet a whole message.
    pending: Vec<u8>,
    next_id: u64,
    pinged: Instant,
}

impl Channel {
    fn open(addr: SocketAddr) -> anyhow::Result<Self> {
        let tcp = TcpStream::connect_timeout(&addr, TIMEOUT).context("connecting")?;
        tcp.set_read_timeout(Some(TIMEOUT))?;
        tcp.set_write_timeout(Some(TIMEOUT))?;
        tcp.set_nodelay(true)?;
        // Cast devices present certificates of their own, signed by Google's device CA
        // rather than a web one: there's no name to check them against.
        let tls = tls_connect(tcp)?;
        let mut ch = Self { tls, pending: Vec::new(), next_id: 0, pinged: Instant::now() };
        ch.connect(RECEIVER)?;
        Ok(ch)
    }

    /// Opens a virtual connection to `to` (the device, or an app on it).
    fn connect(&mut self, to: &str) -> anyhow::Result<()> {
        self.send(to, NS_CONNECTION, &json!({ "type": "CONNECT", "origin": {}, "userAgent": "ytm-rs" }))
    }

    fn send(&mut self, to: &str, namespace: &str, payload: &Value) -> anyhow::Result<()> {
        let frame = encode(SENDER, to, namespace, &payload.to_string());
        self.tls.write_all(&frame).context("sending to the speaker")?;
        Ok(())
    }

    /// Sends a request to the device, numbered: the number its answer carries.
    fn request(&mut self, namespace: &str, mut payload: Value) -> anyhow::Result<u64> {
        self.request_to(RECEIVER, namespace, &mut payload)
    }

    fn request_to(&mut self, to: &str, namespace: &str, payload: &mut Value) -> anyhow::Result<u64> {
        self.next_id += 1;
        payload["requestId"] = self.next_id.into();
        self.send(to, namespace, payload)?;
        Ok(self.next_id)
    }

    /// The next message, if one comes within the read timeout. Answers the speaker's
    /// PINGs, and sends ours, on the way: as nothing, so a speaker that keeps sending
    /// them doesn't keep the caller from stopping.
    fn poll(&mut self) -> anyhow::Result<Option<(String, Value)>> {
        if self.pinged.elapsed() >= HEARTBEAT {
            self.pinged = Instant::now();
            self.send(RECEIVER, NS_HEARTBEAT, &json!({ "type": "PING" }))?;
        }
        loop {
            if let Some((namespace, payload)) = self.take_message()? {
                if payload["type"] == "PING" {
                    self.send(RECEIVER, NS_HEARTBEAT, &json!({ "type": "PONG" }))?;
                    return Ok(None);
                }
                if namespace == NS_HEARTBEAT {
                    return Ok(None);
                }
                return Ok(Some((namespace, payload)));
            }
            let mut buf = [0u8; 4096];
            match self.tls.read(&mut buf) {
                Ok(0) => bail!("the speaker hung up"),
                Ok(n) => self.pending.extend_from_slice(&buf[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(e).context("reading from the speaker"),
            }
        }
    }

    fn take_message(&mut self) -> anyhow::Result<Option<(String, Value)>> {
        if self.pending.len() < 4 {
            return Ok(None);
        }
        let len = u32::from_be_bytes(self.pending[..4].try_into().unwrap()) as usize;
        if len > MAX_MESSAGE {
            bail!("a {len}-byte message from the speaker");
        }
        if self.pending.len() < 4 + len {
            return Ok(None);
        }
        let body: Vec<u8> = self.pending.drain(..4 + len).skip(4).collect();
        let (namespace, payload) = decode(&body)?;
        // Binary payloads (device auth) aren't asked for, so come as nothing.
        let payload = serde_json::from_str(&payload).unwrap_or(Value::Null);
        Ok(Some((namespace, payload)))
    }

    /// Waits up to `TIMEOUT` for a message `want` takes.
    fn wait(&mut self, want: impl Fn(&str, &Value) -> bool) -> anyhow::Result<Value> {
        let until = Instant::now() + TIMEOUT;
        while Instant::now() < until {
            if let Some((ns, p)) = self.poll()?
                && want(&ns, &p)
            {
                return Ok(p);
            }
        }
        bail!("the speaker didn't answer")
    }

    fn set_read_timeout(&self, t: Duration) {
        let _ = self.tls.get_ref().set_read_timeout(Some(t));
    }
}

/// A `CastMessage` (protocol 0, string payload), framed with its length.
fn encode(source: &str, destination: &str, namespace: &str, payload: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(64 + payload.len());
    // protocol_version = CASTV2_1_0
    body.extend([0x08, 0x00]);
    for (field, s) in [(2u8, source), (3, destination), (4, namespace)] {
        put_bytes(&mut body, field, s.as_bytes());
    }
    // payload_type = STRING
    body.extend([0x28, 0x00]);
    put_bytes(&mut body, 6, payload.as_bytes());
    let mut frame = (body.len() as u32).to_be_bytes().to_vec();
    frame.extend(body);
    frame
}

fn put_bytes(out: &mut Vec<u8>, field: u8, bytes: &[u8]) {
    out.push(field << 3 | 2);
    put_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn put_varint(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// A `CastMessage`'s namespace and string payload.
fn decode(body: &[u8]) -> anyhow::Result<(String, String)> {
    let (mut namespace, mut payload) = (String::new(), String::new());
    let mut at = 0;
    while at < body.len() {
        let key = varint(body, &mut at)?;
        match key & 7 {
            0 => {
                varint(body, &mut at)?;
            }
            2 => {
                let len = usize::try_from(varint(body, &mut at)?)?;
                let end = at.checked_add(len).filter(|&e| e <= body.len()).ok_or_else(|| anyhow!("a message cut short"))?;
                let bytes = &body[at..end];
                at = end;
                match key >> 3 {
                    4 => namespace = String::from_utf8_lossy(bytes).into_owned(),
                    6 => payload = String::from_utf8_lossy(bytes).into_owned(),
                    _ => {}
                }
            }
            wire => bail!("a field of wire type {wire}"),
        }
    }
    Ok((namespace, payload))
}

fn varint(body: &[u8], at: &mut usize) -> anyhow::Result<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *body.get(*at).ok_or_else(|| anyhow!("a message cut short"))?;
        *at += 1;
        n |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Ok(n);
        }
    }
    bail!("a varint too long")
}

/// A speaker connected to, its media player started and fetching the stream.
pub struct Session {
    ch: Channel,
    /// The media player's session on the speaker, and its channel address.
    app_session: String,
    transport: String,
    /// The stream's server, and the speaker's request waiting for its audio.
    server: Server,
    client: Option<TcpStream>,
    load_request: u64,
    volume: Option<f32>,
}

impl Session {
    /// Starts the speaker's media player and points it at the stream: blocks for as long as
    /// it takes the speaker to fetch it (`FETCH_WAIT` at most).
    pub fn connect(speaker: &Speaker) -> anyhow::Result<Self> {
        let mut ch = Channel::open(speaker.addr)?;
        let id = ch.request(NS_RECEIVER, json!({ "type": "GET_STATUS" }))?;
        let status = ch.wait(|_, p| p["requestId"] == id)?;
        let volume = status["status"]["volume"]["level"].as_f64().map(|v| v as f32);

        let id = ch.request(NS_RECEIVER, json!({ "type": "LAUNCH", "appId": MEDIA_RECEIVER }))?;
        let launched = ch.wait(|_, p| p["requestId"] == id && (p["type"] == "RECEIVER_STATUS" || p["type"] == "LAUNCH_ERROR"))?;
        if launched["type"] == "LAUNCH_ERROR" {
            log::warn!("cast: {:?} wouldn't start its media player: {}", speaker.name, launched["reason"]);
            return Err(Failure::Refused.into());
        }
        let app = launched["status"]["applications"]
            .as_array()
            .and_then(|apps| apps.iter().find(|a| a["appId"] == MEDIA_RECEIVER))
            .ok_or_else(|| anyhow!("the media player didn't start"))?;
        let transport = app["transportId"].as_str().ok_or_else(|| anyhow!("no transportId"))?.to_owned();
        let app_session = app["sessionId"].as_str().unwrap_or_default().to_owned();
        ch.connect(&transport)?;

        let local = ch.tls.get_ref().local_addr()?.ip();
        let server = Server::start(local, speaker.addr.ip())?;
        let mut session = Self { ch, app_session, transport, server, client: None, load_request: 0, volume };
        session.client = Some(session.load(0, &AtomicBool::new(false))?);
        Ok(session)
    }

    pub fn volume(&self) -> Option<f32> {
        self.volume
    }

    /// Tells the speaker to play stream number `n` (each flush has its own URL, so it drops
    /// what it had) and waits for it to fetch it, or for `stop`.
    fn load(&mut self, n: u64, stop: &AtomicBool) -> anyhow::Result<TcpStream> {
        let url = self.server.url(n);
        let mut load = json!({
            "type": "LOAD",
            "autoplay": true,
            "media": {
                "contentId": url,
                "contentType": "audio/wav",
                "streamType": "LIVE",
                "metadata": { "metadataType": 0, "title": "ytm-rs" },
            },
        });
        let transport = self.transport.clone();
        self.load_request = self.ch.request_to(&transport, NS_MEDIA, &mut load)?;
        self.server.accept(n, FETCH_WAIT, stop)
    }

    pub fn play<S>(self, source: S, has_track: bool, lost: impl Fn() + Send + 'static) -> anyhow::Result<Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        let (ctl, ctls) = unbounded();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new().name("cast".into()).spawn({
            let stop = stop.clone();
            move || self.run(pcm(source), has_track, &stop, &ctls, lost)
        })?;
        Ok(Stream { ctl, stop, thread: Some(thread) })
    }

    fn run(mut self, mut pcm: impl Iterator<Item = [u8; 4]>, has_track: bool, stop: &AtomicBool, ctls: &Receiver<Ctl>, lost: impl Fn()) {
        self.ch.set_read_timeout(Duration::from_millis(1));
        let mut n = 0;
        let mut client = self.client.take();
        let mut playback = if has_track { Playback::Streaming } else { Playback::WaitingForTrack };
        let mut media_session = None;
        let mut started = Instant::now();
        let mut sent: u64 = 0;
        let mut waiting_for_sound = true;
        let mut chunk = Vec::with_capacity(4 * CHUNK as usize);
        let gone = 'stream: loop {
            if stop.load(Ordering::Relaxed) {
                break false;
            }
            if let Some(v) = playback.update(ctls.try_iter()) {
                let _ = self.ch.request(NS_RECEIVER, json!({ "type": "SET_VOLUME", "volume": { "level": v.clamp(0.0, 1.0) } }));
            }
            if playback == Playback::WaitingForTrack {
                drop(client.take());
                if let Some(id) = media_session.take() {
                    let mut stop_media = json!({ "type": "STOP", "mediaSessionId": id });
                    if let Err(e) = self.ch.request_to(&self.transport, NS_MEDIA, &mut stop_media) {
                        log::warn!("cast: stopping playback: {e:#}");
                        break true;
                    }
                }
            }
            if playback == Playback::Reload {
                n += 1;
                // The old fetch ends first, so the speaker isn't left reading it.
                drop(client.take());
                self.ch.set_read_timeout(TIMEOUT);
                match self.load(n, stop) {
                    Ok(c) => client = Some(c),
                    Err(_) if stop.load(Ordering::Relaxed) => break false,
                    Err(e) => {
                        log::warn!("cast: restarting the stream: {e:#}");
                        break true;
                    }
                }
                self.ch.set_read_timeout(Duration::from_millis(1));
                started = Instant::now();
                sent = 0;
                waiting_for_sound = true;
                playback = Playback::Streaming;
            }
            match self.ch.poll() {
                Ok(Some((ns, p))) => {
                    if ns == NS_CONNECTION && p["type"] == "CLOSE" {
                        log::info!("cast: the speaker closed the media player");
                        break true;
                    }
                    if ns == NS_RECEIVER && p["type"] == "RECEIVER_STATUS" {
                        let ours = p["status"]["applications"].as_array().is_some_and(|a| a.iter().any(|a| a["sessionId"] == self.app_session.as_str()));
                        if !ours {
                            log::info!("cast: something else is playing on the speaker now");
                            break true;
                        }
                    }
                    if ns == NS_MEDIA && p["type"] == "MEDIA_STATUS" {
                        let status = &p["status"][0];
                        media_session = status["mediaSessionId"].as_u64().filter(|_| status["playerState"] != "IDLE");
                    }
                    if ns == NS_MEDIA && p["type"] == "LOAD_FAILED" && playback == Playback::Streaming
                        && p["requestId"].as_u64().is_none_or(|id| id == 0 || id == self.load_request)
                    {
                        log::warn!("cast: the speaker couldn't play the stream");
                        break true;
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    log::warn!("cast: {e:#}");
                    break true;
                }
            }
            // Drop silence at real-time pace before the burst so a seek that is
            // still finishing doesn't fill the speaker's buffer with silence.
            if let Some(c) = &mut client
                && waiting_for_sound
                && started.elapsed() < HOLD
            {
                let due = (started.elapsed().as_secs_f64() * RATE as f64) as u64;
                while sent < due && ctls.is_empty() && !stop.load(Ordering::Relaxed) {
                    let frame = pcm.next().unwrap_or([0; 4]);
                    sent += 1;
                    if frame != [0; 4] {
                        waiting_for_sound = false;
                        started = Instant::now();
                        sent = 1;
                        if let Err(e) = c.write_all(&frame) {
                            log::info!("cast: the speaker stopped fetching: {e}");
                            break 'stream true;
                        }
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            // Up to `BURST` ahead of what's played: the speaker reads it as it plays.
            if let Some(c) = &mut client {
                let due = ((started.elapsed() + BURST).as_secs_f64() * RATE as f64) as u64;
                while sent < due && ctls.is_empty() && !stop.load(Ordering::Relaxed) {
                    chunk.clear();
                    for _ in 0..(due - sent).min(CHUNK) {
                        chunk.extend(pcm.next().unwrap_or([0; 4]));
                        sent += 1;
                    }
                    if let Err(e) = c.write_all(&chunk) {
                        log::info!("cast: the speaker stopped fetching: {e}");
                        break 'stream true;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        // Hands the mixer back (its bridge is in `pcm`) and ends the fetch before the
        // goodbye, which the engine doesn't wait for.
        drop(pcm);
        drop(client);
        drop(self.server);
        // Lets the speaker go back to idle, rather than play on what it has.
        let stop_app = json!({ "type": "STOP", "sessionId": self.app_session });
        let _ = self.ch.request(NS_RECEIVER, stop_app);
        if gone {
            lost();
        }
    }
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
    listener: TcpListener,
    speaker: IpAddr,
    base: String,
}

impl Server {
    fn start(local: IpAddr, speaker: IpAddr) -> anyhow::Result<Self> {
        let listener = TcpListener::bind((local, STREAM_PORT)).or_else(|_| TcpListener::bind((local, 0))).context("serving the stream")?;
        let port = listener.local_addr()?.port();
        let mut token = [0u8; 12];
        getrandom::fill(&mut token).map_err(|e| anyhow!("{e}"))?;
        let token: String = token.iter().map(|b| format!("{b:02x}")).collect();
        log::info!("cast: serving the stream on port {port}");
        Ok(Self { listener, speaker, base: format!("http://{}/{token}/", SocketAddr::new(local, port)) })
    }

    fn url(&self, n: u64) -> String {
        format!("{}{n}.wav", self.base)
    }

    /// Waits for the speaker to ask for stream `n` (until `stop`), and answers with its
    /// header.
    fn accept(&self, n: u64, wait: Duration, stop: &AtomicBool) -> anyhow::Result<TcpStream> {
        let path = self.url(n).split_once("//").and_then(|(_, rest)| rest.split_once('/')).map(|(_, p)| format!("/{p}")).unwrap_or_default();
        self.listener.set_nonblocking(true)?;
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if stop.load(Ordering::Relaxed) {
                bail!("stopped");
            }
            match self.listener.accept() {
                // Anyone else is hung up on before a byte is read.
                Ok((_, from)) if from.ip() != self.speaker => log::info!("cast: turned away {from}, not the speaker ({})", self.speaker),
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
                    let asked = line.split_whitespace().nth(1).unwrap_or_default();
                    if asked != path {
                        log::debug!("cast: {from} asked for something else");
                        let _ = s.write_all(b"HTTP/1.0 404 Not Found\r\n\r\n");
                        continue;
                    }
                    let mut head = b"HTTP/1.0 200 OK\r\nContent-Type: audio/wav\r\n\r\n".to_vec();
                    head.extend(wav_header());
                    s.write_all(&head)?;
                    let _ = s.set_nodelay(true);
                    return Ok(s);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => return Err(e).context("serving the stream"),
            }
        }
        Err(Failure::Unreachable.into())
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

    /// Stops the old track now. The next LOAD needs a decoder feeding the mixer.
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

    #[test]
    fn a_message_reads_back() {
        let frame = encode(SENDER, RECEIVER, NS_RECEIVER, r#"{"type":"GET_STATUS","requestId":1}"#);
        let len = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
        assert_eq!(len, frame.len() - 4);
        let (ns, payload) = decode(&frame[4..]).unwrap();
        assert_eq!(ns, NS_RECEIVER);
        assert_eq!(payload, r#"{"type":"GET_STATUS","requestId":1}"#);
    }

    #[test]
    fn a_long_payload_has_a_long_length() {
        let long = "x".repeat(300);
        let frame = encode(SENDER, RECEIVER, NS_MEDIA, &long);
        assert_eq!(decode(&frame[4..]).unwrap().1, long);
    }

    #[test]
    fn a_field_longer_than_the_message_is_an_error() {
        let mut body = vec![0x32];
        put_varint(&mut body, u64::MAX);
        assert!(decode(&body).is_err());
    }

    #[test]
    fn the_stream_goes_only_to_the_speaker() {
        let local = IpAddr::from([127, 0, 0, 1]);
        let fetch = |server: &Server| {
            let path = server.url(0).split_once("127.0.0.1").unwrap().1.split_once('/').unwrap().1.to_owned();
            let mut s = TcpStream::connect(server.listener.local_addr().unwrap()).unwrap();
            s.write_all(format!("GET /{path} HTTP/1.1\r\n\r\n").as_bytes()).unwrap();
            server.accept(0, Duration::from_millis(500), &AtomicBool::new(false))
        };
        let elsewhere = Server::start(local, IpAddr::from([192, 0, 2, 1])).unwrap();
        assert!(matches!(fetch(&elsewhere).unwrap_err().downcast_ref(), Some(Failure::Unreachable)));
        drop(elsewhere);
        assert!(fetch(&Server::start(local, local).unwrap()).is_ok());
        let stopped = Server::start(local, local).unwrap();
        assert!(stopped.accept(0, Duration::from_secs(5), &AtomicBool::new(true)).is_err());
    }

    #[test]
    fn the_wav_header_is_44_bytes() {
        let h = wav_header();
        assert_eq!(h.len(), 44);
        assert_eq!(&h[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(h[24..28].try_into().unwrap()), RATE);
    }
}
