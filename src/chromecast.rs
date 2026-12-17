//! Chromecast (Google Cast) speakers as an output device: Nest and Google Home speakers,
//! Chromecast Audio, TVs and speakers with Cast built in, and the groups and stereo pairs
//! made of them in Google Home, each of which shows up as one speaker.
//!
//! A Cast speaker pulls its audio (see `pull`): its own media player (the Default Media
//! Receiver) is pointed at the stream served here.
//!
//! Its controls go over Cast's own channel: TLS to the speaker, carrying length-prefixed
//! protobuf `CastMessage`s whose payloads are JSON.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use serde_json::{Value, json};

use crate::pull;

/// Waiting on the speaker's answers, and on connecting to it.
const TIMEOUT: Duration = Duration::from_secs(5);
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
        stop();
    }
}

/// Stops looking and forgets the speakers found, until `discover` again, as for AirPlay.
pub fn stop() {
    if let Some(d) = lock(&DAEMON).take() {
        let _ = d.shutdown();
    }
    lock(&SPEAKERS).clear();
    lock(&CHECKED).clear();
    BROWSING.store(false, Ordering::Relaxed);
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
            if !ALLOWED.load(Ordering::Relaxed) || !BROWSING.load(Ordering::Relaxed) {
                let _ = daemon.shutdown();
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
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the speaker refused to play")
    }
}

impl std::error::Error for Failure {}

pub fn describe(e: &anyhow::Error) -> String {
    if e.downcast_ref::<pull::Unreachable>().is_some() {
        return tr!("cast-unreachable").to_owned();
    }
    match e.downcast_ref::<Failure>() {
        Some(Failure::Refused) => tr!("cast-refused").to_owned(),
        None => tr!("airplay-failed").to_owned(),
    }
}

/// Cast's control channel to a speaker.
struct Channel {
    tls: native_tls::TlsStream<TcpStream>,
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
        let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build()?;
        let tls = tls.connect("cast", tcp).map_err(|e| anyhow!("TLS: {e}"))?;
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
    pulled: pull::Pulled<Cast>,
    volume: Option<f32>,
}

impl Session {
    /// Starts the speaker's media player and points it at the stream: blocks for as long as
    /// it takes the speaker to fetch it.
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
        // From here the channel is only looked in on between writes to the stream.
        ch.set_read_timeout(Duration::from_millis(1));
        let cast = Cast { ch, app_session, transport, load_request: 0, media_session: None };
        let pulled = pull::Pulled::start(cast, local, speaker.addr.ip())?;
        Ok(Self { pulled, volume })
    }

    pub fn volume(&self) -> Option<f32> {
        self.volume
    }

    pub fn play<S>(self, source: S, has_track: bool, lost: impl Fn() + Send + 'static) -> anyhow::Result<pull::Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        self.pulled.play(source, has_track, lost)
    }
}

/// The media player on a speaker, told what to play over Cast's channel.
struct Cast {
    ch: Channel,
    /// The media player's session on the speaker, and its channel address.
    app_session: String,
    transport: String,
    load_request: u64,
    /// What it plays, while it does.
    media_session: Option<u64>,
}

impl pull::Control for Cast {
    const LABEL: &'static str = "cast";

    fn load(&mut self, url: &str) -> anyhow::Result<()> {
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
        Ok(())
    }

    fn stop(&mut self) -> anyhow::Result<()> {
        if let Some(id) = self.media_session.take() {
            let mut stop_media = json!({ "type": "STOP", "mediaSessionId": id });
            let transport = self.transport.clone();
            self.ch.request_to(&transport, NS_MEDIA, &mut stop_media)?;
        }
        Ok(())
    }

    fn set_volume(&mut self, v: f32) {
        let _ = self.ch.request(NS_RECEIVER, json!({ "type": "SET_VOLUME", "volume": { "level": v } }));
    }

    fn poll(&mut self, streaming: bool) -> anyhow::Result<()> {
        let Some((ns, p)) = self.ch.poll()? else { return Ok(()) };
        if ns == NS_CONNECTION && p["type"] == "CLOSE" {
            bail!("the speaker closed the media player");
        }
        if ns == NS_RECEIVER && p["type"] == "RECEIVER_STATUS" {
            let ours = p["status"]["applications"].as_array().is_some_and(|a| a.iter().any(|a| a["sessionId"] == self.app_session.as_str()));
            if !ours {
                bail!("something else is playing on the speaker now");
            }
        }
        if ns == NS_MEDIA && p["type"] == "MEDIA_STATUS" {
            let status = &p["status"][0];
            self.media_session = status["mediaSessionId"].as_u64().filter(|_| status["playerState"] != "IDLE");
        }
        if ns == NS_MEDIA && p["type"] == "LOAD_FAILED" && streaming && p["requestId"].as_u64().is_none_or(|id| id == 0 || id == self.load_request) {
            bail!("the speaker couldn't play the stream");
        }
        Ok(())
    }

    fn goodbye(&mut self) {
        let stop_app = json!({ "type": "STOP", "sessionId": self.app_session });
        let _ = self.ch.request(NS_RECEIVER, stop_app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
