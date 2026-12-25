//! Sonos speakers as an output device, the way every Sonos speaker plays: its own UPnP
//! control. Most current ones play AirPlay too, which is preferred (it's quicker to
//! answer); this is for the ones that don't, and a speaker with both is one `Receiver`.
//!
//! Speakers are found by SSDP: a search on each network the computer is on, which each
//! speaker answers with where it is. One speaker of a household then says what rooms there
//! are (ZoneGroupTopology), so a stereo pair, or a soundbar with its sub and surrounds, is
//! one room and listed once.
//!
//! A Sonos speaker pulls its audio (see `pull`): AVTransport's `SetAVTransportURI` points
//! it at the stream served here, and `Play` starts it.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};

use crate::pull;

/// Waiting on a speaker's answer, and on connecting to it.
const TIMEOUT: Duration = Duration::from_secs(3);
/// Waiting on the speaker's answer to `Play`, which it gives once it has heard sound in
/// the stream (up to 10 s of silence, else), and to the calls around it, which it can be
/// seconds answering.
const PLAY_TIMEOUT: Duration = Duration::from_secs(15);
/// How often the speakers are searched for, while looking is allowed.
const ROUND: Duration = Duration::from_secs(20);
/// How long a search waits for answers.
const LISTEN: Duration = Duration::from_secs(2);
/// A speaker that hasn't answered for this long is gone: a few searches, so one lost to a
/// busy network doesn't take it off the list.
const EXPIRE: Duration = Duration::from_secs(65);
/// How often a playing speaker is asked what it plays, to notice something else took over.
const CHECK: Duration = Duration::from_secs(5);
/// Sonos's control port.
const PORT: u16 = 1400;

const SSDP: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900);
const ZONE_PLAYER: &str = "urn:schemas-upnp-org:device:ZonePlayer:1";

const AV_TRANSPORT: (&str, &str) = ("/MediaRenderer/AVTransport/Control", "urn:schemas-upnp-org:service:AVTransport:1");
const RENDERING: (&str, &str) = ("/MediaRenderer/RenderingControl/Control", "urn:schemas-upnp-org:service:RenderingControl:1");
const TOPOLOGY: (&str, &str) = ("/ZoneGroupTopology/Control", "urn:schemas-upnp-org:service:ZoneGroupTopology:1");
const GROUP_RENDERING: (&str, &str) = ("/MediaRenderer/GroupRenderingControl/Control", "urn:schemas-upnp-org:service:GroupRenderingControl:1");

/// A speaker (a room: a stereo pair or a home theater set is one) found on the network.
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    /// Its MAC address, as AirPlay gives it (see `airplay::device_id`).
    pub id: String,
    pub name: String,
    /// Its Sonos id, "RINCON_…": what a speaker joining it is pointed at.
    uuid: String,
    addr: SocketAddr,
    /// In a group led by another speaker: playing here takes it out of the group first.
    grouped: bool,
}

/// The speakers found, by their Sonos id ("RINCON_…"), and when each last answered.
static SPEAKERS: LazyLock<Mutex<HashMap<String, (Speaker, Instant)>>> = LazyLock::new(Default::default);
/// Which search may list speakers: each turn on starts one, and turning off ends it.
static SEARCH: AtomicU64 = AtomicU64::new(0);
/// The search going on, if one is (`SEARCH`'s number then).
static SEARCHING: Mutex<Option<u64>> = Mutex::new(None);
/// The speakers joined to a group, and the session that holds each: a session lets go of
/// only the ones still its own, as the next session may already have joined them. Joining
/// and letting go happen with it locked, so they reach a speaker in the order decided.
static FOLLOWING: LazyLock<Mutex<HashMap<SocketAddr, u64>>> = LazyLock::new(Default::default);
/// Numbers sessions, for `FOLLOWING`.
static SESSIONS: AtomicU64 = AtomicU64::new(0);

/// Settings › Find speakers on your network, as for AirPlay.
static ALLOWED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
    let mut searching = lock(&SEARCHING);
    SEARCH.fetch_add(1, Ordering::Relaxed);
    *searching = None;
    lock(&SPEAKERS).clear();
}

/// Starts looking for speakers, once, if that's allowed.
pub fn discover() {
    if !ALLOWED.load(Ordering::Relaxed) {
        return;
    }
    let mut searching = lock(&SEARCHING);
    if searching.is_some() {
        return;
    }
    let search = SEARCH.fetch_add(1, Ordering::Relaxed) + 1;
    *searching = Some(search);
    let spawned = std::thread::Builder::new().name("sonos-ssdp".into()).spawn(move || look(search));
    if let Err(e) = spawned {
        log::warn!("sonos: can't look for speakers: {e}");
        *searching = None;
    }
}

/// Whether search number `search` is still the one wanted.
fn current(search: u64) -> bool {
    ALLOWED.load(Ordering::Relaxed) && SEARCH.load(Ordering::Relaxed) == search
}

/// Searches every `ROUND` till looking stops.
fn look(search: u64) {
    while current(search) {
        let answered = ssdp_search();
        let mut seen = HashSet::new();
        let mut households = HashSet::new();
        let mut rooms = Vec::new();
        for (ip, household) in &answered {
            seen.insert(*ip);
            // One speaker of a household knows its rooms; another is asked if it can't say.
            let household = household.clone().unwrap_or_else(|| ip.to_string());
            if households.contains(&household) {
                continue;
            }
            match topology(SocketAddr::new(*ip, PORT)) {
                Ok(found) => {
                    households.insert(household);
                    rooms.extend(found);
                }
                Err(e) => log::info!("sonos: {ip} didn't say what rooms there are: {e:#}"),
            }
        }
        {
            let mut all = lock(&SPEAKERS);
            if !current(search) {
                break;
            }
            let now = Instant::now();
            for (uuid, sp) in rooms {
                if !seen.contains(&sp.addr.ip()) {
                    continue;
                }
                if all.get(&uuid).is_none_or(|(known, _)| *known != sp) {
                    log::info!("sonos: found {:?} at {}", sp.name, sp.addr);
                }
                all.insert(uuid, (sp, now));
            }
            all.retain(|_, (sp, at)| {
                let fresh = at.elapsed() < EXPIRE;
                if !fresh {
                    log::info!("sonos: {:?} is gone", sp.name);
                }
                fresh
            });
        }
        let until = Instant::now() + ROUND;
        while Instant::now() < until && current(search) {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    let mut searching = lock(&SEARCHING);
    if *searching == Some(search) {
        *searching = None;
    }
}

/// Asks every Sonos speaker on the computer's networks where it is: the address of each
/// that answers, and its household (a Sonos system), if it said.
fn ssdp_search() -> Vec<(IpAddr, Option<String>)> {
    let request = format!("M-SEARCH * HTTP/1.1\r\nHOST: {SSDP}\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {ZONE_PLAYER}\r\n\r\n");
    // From each network the computer is on: the multicast would go out on one alone.
    let mut locals: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .map(|all| all.into_iter().filter(|i| !i.is_loopback()).filter_map(|i| match i.ip() { IpAddr::V4(v4) if !v4.is_link_local() => Some(v4), _ => None }).collect())
        .unwrap_or_default();
    if locals.is_empty() {
        locals.push(Ipv4Addr::UNSPECIFIED);
    }
    let sockets: Vec<UdpSocket> = locals
        .into_iter()
        .filter_map(|ip| {
            let s = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, Some(socket2::Protocol::UDP)).ok()?;
            if !ip.is_unspecified() {
                let _ = s.set_multicast_if_v4(&ip);
            }
            let _ = s.set_multicast_ttl_v4(2);
            s.bind(&SocketAddr::from((ip, 0)).into()).ok()?;
            s.set_nonblocking(true).ok()?;
            let s = UdpSocket::from(s);
            // Twice: a search is one UDP packet, which a busy network may lose.
            for _ in 0..2 {
                if let Err(e) = s.send_to(request.as_bytes(), SSDP) {
                    log::debug!("sonos: searching from {ip}: {e}");
                }
            }
            Some(s)
        })
        .collect();
    let mut found: Vec<(IpAddr, Option<String>)> = Vec::new();
    let until = Instant::now() + LISTEN;
    let mut buf = [0u8; 2048];
    while Instant::now() < until {
        let mut any = false;
        for s in &sockets {
            while let Ok((n, from)) = s.recv_from(&mut buf) {
                any = true;
                let Some(household) = ssdp_answer(&String::from_utf8_lossy(&buf[..n])) else { continue };
                if !found.iter().any(|(ip, _)| *ip == from.ip()) {
                    found.push((from.ip(), household));
                }
            }
        }
        if !any {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    found
}

/// From an answer to the search: whether it's a Sonos speaker's, and then its household,
/// if it said.
fn ssdp_answer(text: &str) -> Option<Option<String>> {
    let header = |name: &str| text.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_owned()));
    let usn = header("USN")?;
    if !usn.contains("RINCON_") || !header("ST").is_some_and(|st| st == ZONE_PLAYER) {
        return None;
    }
    Some(header("X-RINCON-HOUSEHOLD").filter(|h| !h.is_empty()))
}

/// The rooms of the household `addr` is in, by Sonos id.
fn topology(addr: SocketAddr) -> anyhow::Result<Vec<(String, Speaker)>> {
    let answer = soap(addr, TOPOLOGY, "GetZoneGroupState", "")?;
    let state = text_of(&answer, "ZoneGroupState").ok_or_else(|| anyhow!("no ZoneGroupState"))?;
    rooms(&state)
}

/// The rooms in a household's ZoneGroupState: each group's members that play on their own,
/// not the hidden half of a stereo pair, a home theater's sub or surrounds, or a Boost.
fn rooms(state: &str) -> anyhow::Result<Vec<(String, Speaker)>> {
    let doc = roxmltree::Document::parse(state).context("reading ZoneGroupState")?;
    let mut all = Vec::new();
    for group in doc.descendants().filter(|n| n.has_tag_name("ZoneGroup")) {
        let coordinator = group.attribute("Coordinator").unwrap_or_default();
        let members = group.children().filter(|n| n.has_tag_name("ZoneGroupMember"));
        let count = members.clone().count();
        for m in members {
            let flag = |name| m.attribute(name) == Some("1");
            if flag("Invisible") || flag("IsZoneBridge") {
                continue;
            }
            let (Some(uuid), Some(name), Some(location)) = (m.attribute("UUID"), m.attribute("ZoneName"), m.attribute("Location")) else { continue };
            let Some(id) = device_id(uuid) else { continue };
            let Some(ip) = location.strip_prefix("http://").and_then(|l| l.split(['/', ':']).next()).and_then(|h| h.parse::<IpAddr>().ok()) else { continue };
            let grouped = count > 1 && uuid != coordinator;
            all.push((uuid.to_owned(), Speaker { id, name: name.to_owned(), uuid: uuid.to_owned(), addr: SocketAddr::new(ip, PORT), grouped }));
        }
    }
    Ok(all)
}

/// A speaker found at `ip`, for tests elsewhere.
#[cfg(test)]
pub fn test_speaker(id: &str, ip: [u8; 4]) -> Speaker {
    Speaker { id: id.into(), name: id.into(), uuid: format!("RINCON_{}01400", id.to_ascii_uppercase()), addr: SocketAddr::from((ip, PORT)), grouped: false }
}

/// A speaker's MAC address, in lowercase hex, from its Sonos id: "RINCON_5CAAFD0A1B2C01400".
fn device_id(uuid: &str) -> Option<String> {
    let mac = uuid.strip_prefix("RINCON_")?.get(..12)?;
    mac.chars().all(|c| c.is_ascii_hexdigit()).then(|| mac.to_ascii_lowercase())
}

/// The speakers on the network, by name.
pub fn speakers() -> Vec<Speaker> {
    let mut all: Vec<Speaker> = lock(&SPEAKERS).values().map(|(s, _)| s.clone()).collect();
    all.sort_by_key(|s| s.name.to_lowercase());
    all.dedup_by(|a, b| a.id == b.id);
    all
}

/// Why a speaker wouldn't play, for people.
#[derive(Debug)]
pub enum Failure {
    /// It answered with a UPnP error: it won't play what it's sent.
    Refused(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(code) => write!(f, "the speaker refused (UPnP error {code})"),
        }
    }
}

impl std::error::Error for Failure {}

pub fn describe(e: &anyhow::Error) -> String {
    if e.downcast_ref::<pull::Unreachable>().is_some() {
        return tr!("sonos-unreachable").to_owned();
    }
    match e.downcast_ref::<Failure>() {
        Some(Failure::Refused(_)) => tr!("sonos-refused").to_owned(),
        None if e.chain().any(|c| c.downcast_ref::<std::io::Error>().is_some()) => tr!("airplay-unreachable").to_owned(),
        None => tr!("airplay-failed").to_owned(),
    }
}

/// Calls `action` on one of a speaker's UPnP services (`(control path, service type)`),
/// with `args` (XML, escaped): its answer's body.
fn soap(addr: SocketAddr, service: (&str, &str), action: &str, args: &str) -> anyhow::Result<String> {
    soap_waiting(addr, service, action, args, TIMEOUT)
}

/// `soap`, waiting up to `wait` for the answer.
fn soap_waiting(addr: SocketAddr, service: (&str, &str), action: &str, args: &str, wait: Duration) -> anyhow::Result<String> {
    let sent = soap_send(addr, service, action, args)?;
    soap_answer(sent, action, wait)
}

/// Sends a call (see `soap`) without waiting for its answer: calls sent one after another
/// reach the speaker in that order, whenever each is answered.
fn soap_send(addr: SocketAddr, (path, service): (&str, &str), action: &str, args: &str) -> anyhow::Result<TcpStream> {
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:{action} xmlns:u="{service}">{args}</u:{action}></s:Body></s:Envelope>"#
    );
    let request = format!(
        "POST {path} HTTP/1.1\r\nHOST: {addr}\r\nCONTENT-TYPE: text/xml; charset=\"utf-8\"\r\nSOAPACTION: \"{service}#{action}\"\r\nCONTENT-LENGTH: {}\r\nCONNECTION: close\r\n\r\n{body}",
        body.len()
    );
    log::debug!("sonos: {action} to {addr}");
    let mut s = TcpStream::connect_timeout(&addr, TIMEOUT).context("connecting")?;
    s.set_write_timeout(Some(TIMEOUT))?;
    s.write_all(request.as_bytes()).context("sending to the speaker")?;
    Ok(s)
}

/// The answer to a call `soap_send` sent, waiting up to `wait` for it.
fn soap_answer(s: TcpStream, action: &str, wait: Duration) -> anyhow::Result<String> {
    let asked = Instant::now();
    s.set_read_timeout(Some(wait))?;
    let mut answer = Vec::new();
    // Its answers are a few KB; a big household's ZoneGroupState some tens.
    s.take(4 << 20).read_to_end(&mut answer).context("reading from the speaker")?;
    let answer = String::from_utf8_lossy(&answer);
    log::debug!("sonos: {action} answered in {:?}", asked.elapsed());
    let (head, body) = answer.split_once("\r\n\r\n").ok_or_else(|| anyhow!("an answer cut short"))?;
    let status = head.split_whitespace().nth(1).unwrap_or_default();
    if status != "200" {
        if let Some(code) = text_of(body, "errorCode") {
            return Err(Failure::Refused(code).into());
        }
        bail!("{action}: HTTP {status}");
    }
    Ok(body.to_owned())
}

/// The text of the first element named `name` (whatever its namespace) in `xml`.
fn text_of(xml: &str, name: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    doc.descendants().find(|n| n.tag_name().name() == name).map(|n| n.text().unwrap_or_default().to_owned())
}

/// `s` made fit for XML text or an attribute.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// What the speaker shows for the stream: the app's name, as a song.
fn metadata(url: &str) -> String {
    format!(
        r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/"><item id="aeri" parentID="-1" restricted="true"><dc:title>Aeri</dc:title><upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo="http-get:*:audio/wav:*">{}</res></item></DIDL-Lite>"#,
        escape(url)
    )
}

/// Where a speaker joining `leader`'s group is pointed: it then plays what the leader does.
fn join_uri(leader: &Speaker) -> String {
    format!("x-rincon:{}", leader.uuid)
}

/// A speaker connected to and fetching the stream, with the speakers that joined it.
pub struct Session {
    pulled: pull::Pulled<Sonos>,
    volume: Option<f32>,
}

impl Session {
    /// Points the speaker at the stream and starts it, with `others` joining its group and
    /// so playing it too: blocks for as long as it takes the speaker to fetch it.
    pub fn connect(speaker: &Speaker, others: &[Speaker]) -> anyhow::Result<Self> {
        let addr = speaker.addr;
        // A grouped speaker plays what its group's leader does: picked to lead, it leaves.
        if speaker.grouped {
            log::info!("sonos: taking {:?} out of its group", speaker.name);
            soap(addr, AV_TRANSPORT, "BecomeCoordinatorOfStandaloneGroup", "<InstanceID>0</InstanceID>")?;
        }
        let session = SESSIONS.fetch_add(1, Ordering::Relaxed);
        // Each joins as it can: one that doesn't answer leaves the rest playing.
        let followers: Vec<SocketAddr> = others
            .iter()
            .filter_map(|o| {
                let args = format!("<InstanceID>0</InstanceID><CurrentURI>{}</CurrentURI><CurrentURIMetaData></CurrentURIMetaData>", escape(&join_uri(speaker)));
                let mut following = lock(&FOLLOWING);
                match soap(o.addr, AV_TRANSPORT, "SetAVTransportURI", &args) {
                    Ok(_) => {
                        log::info!("sonos: {:?} joined {:?}", o.name, speaker.name);
                        following.insert(o.addr, session);
                        Some(o.addr)
                    }
                    Err(e) => {
                        log::info!("sonos: {:?} didn't join {:?}: {e:#}", o.name, speaker.name);
                        None
                    }
                }
            })
            .collect();
        let started = Self::start(addr, session, followers);
        if let Err((_, followers)) = &started {
            release(session, followers);
        }
        started.map_err(|(e, _)| e)
    }

    /// The rest of `connect`, once `followers` joined: on failure, them to let go of.
    fn start(addr: SocketAddr, session: u64, followers: Vec<SocketAddr>) -> Result<Self, (anyhow::Error, Vec<SocketAddr>)> {
        let group = !followers.is_empty();
        // A group's volume is all of its speakers', each kept as loud as it is next to the others.
        let volume = if group {
            let _ = soap(addr, GROUP_RENDERING, "SnapshotGroupVolume", "<InstanceID>0</InstanceID>");
            soap(addr, GROUP_RENDERING, "GetGroupVolume", "<InstanceID>0</InstanceID>").ok().and_then(|a| text_of(&a, "CurrentVolume"))
        } else {
            soap(addr, RENDERING, "GetVolume", "<InstanceID>0</InstanceID><Channel>Master</Channel>").ok().and_then(|a| text_of(&a, "CurrentVolume"))
        };
        let volume = volume.and_then(|v| v.parse::<f32>().ok()).map(|v| (v / 100.0).clamp(0.0, 1.0));
        // The address the speaker reaches this computer at: the one it's reached from.
        let local = (|| -> anyhow::Result<IpAddr> {
            let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
            probe.connect(addr)?;
            Ok(probe.local_addr()?.ip())
        })();
        let local = match local {
            Ok(local) => local,
            Err(e) => return Err((e, followers)),
        };
        let sonos = Sonos { addr, session, followers: followers.clone(), url: String::new(), playing: false, checked: Instant::now(), refused: Default::default() };
        match pull::Pulled::start(sonos, local, addr.ip()) {
            Ok(pulled) => Ok(Self { pulled, volume }),
            Err(e) => Err((e, followers)),
        }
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

/// Takes each of `followers` that `session` still holds out of its group.
fn release(session: u64, followers: &[SocketAddr]) {
    for &addr in followers {
        let mut following = lock(&FOLLOWING);
        if following.get(&addr) != Some(&session) {
            continue;
        }
        following.remove(&addr);
        if let Err(e) = soap(addr, AV_TRANSPORT, "BecomeCoordinatorOfStandaloneGroup", "<InstanceID>0</InstanceID>") {
            log::info!("sonos: {addr} didn't leave the group: {e:#}");
        }
    }
}

/// A speaker told what to play over its UPnP control.
struct Sonos {
    addr: SocketAddr,
    /// Its number, in `FOLLOWING`.
    session: u64,
    /// The speakers that joined it, which leave its group when it's let go of.
    followers: Vec<SocketAddr>,
    /// The stream it was last told to play.
    url: String,
    playing: bool,
    checked: Instant,
    /// Why it wouldn't play a stream (by its URL), if it said so.
    refused: std::sync::Arc<Mutex<Option<(String, anyhow::Error)>>>,
}

impl pull::Control for Sonos {
    const LABEL: &'static str = "sonos";
    // It may look at the stream before it plays it, and fetch it anew after.
    const REFETCHES: bool = true;

    fn load(&mut self, url: &str) -> anyhow::Result<()> {
        let args = format!("<InstanceID>0</InstanceID><CurrentURI>{}</CurrentURI><CurrentURIMetaData>{}</CurrentURIMetaData>", escape(url), escape(&metadata(url)));
        soap_waiting(self.addr, AV_TRANSPORT, "SetAVTransportURI", &args, PLAY_TIMEOUT)?;
        // Sent now, so it reaches the speaker before anything sent after it (a Stop), but
        // not waited for: the speaker answers once it hears sound in the stream, which
        // comes only once it's fetching it. A refusal is told by `poll`.
        let sent = soap_send(self.addr, AV_TRANSPORT, "Play", "<InstanceID>0</InstanceID><Speed>1</Speed>")?;
        let (refused, for_url) = (self.refused.clone(), url.to_owned());
        std::thread::Builder::new().name("sonos-play".into()).spawn(move || match soap_answer(sent, "Play", PLAY_TIMEOUT) {
            Ok(_) => {}
            Err(e) if e.downcast_ref::<Failure>().is_some() => *lock(&refused) = Some((for_url, e)),
            Err(e) => log::info!("sonos: no answer to Play: {e:#}"),
        })?;
        url.clone_into(&mut self.url);
        self.playing = true;
        self.checked = Instant::now();
        Ok(())
    }

    fn stop(&mut self) -> anyhow::Result<()> {
        if std::mem::take(&mut self.playing) {
            // Sent now, so it can't reach the speaker after the next stream's calls (and
            // goes out before the app quits); its answer isn't waited for: the speaker can be
            // seconds answering, and the next stream replaces what it plays anyway.
            let sent = match soap_send(self.addr, AV_TRANSPORT, "Stop", "<InstanceID>0</InstanceID>") {
                Ok(sent) => sent,
                Err(e) => {
                    log::info!("sonos: sending Stop: {e:#}");
                    return Ok(());
                }
            };
            std::thread::Builder::new().name("sonos-stop".into()).spawn(move || {
                if let Err(e) = soap_answer(sent, "Stop", PLAY_TIMEOUT) {
                    log::info!("sonos: no answer to Stop: {e:#}");
                }
            })?;
        }
        Ok(())
    }

    fn set_volume(&mut self, v: f32) {
        let v = (v * 100.0).round() as u32;
        let set = if self.followers.is_empty() {
            soap(self.addr, RENDERING, "SetVolume", &format!("<InstanceID>0</InstanceID><Channel>Master</Channel><DesiredVolume>{v}</DesiredVolume>"))
        } else {
            soap(self.addr, GROUP_RENDERING, "SetGroupVolume", &format!("<InstanceID>0</InstanceID><DesiredVolume>{v}</DesiredVolume>"))
        };
        if let Err(e) = set {
            log::info!("sonos: setting the volume: {e:#}");
        }
    }

    fn poll(&mut self, streaming: bool) -> anyhow::Result<()> {
        // Only for the stream it's playing now: an older one's answer can come late.
        if let Some((url, e)) = lock(&self.refused).take()
            && url == self.url
        {
            return Err(e.context("it wouldn't play the stream"));
        }
        if !streaming || !self.playing || self.checked.elapsed() < CHECK {
            return Ok(());
        }
        self.checked = Instant::now();
        let info = match soap(self.addr, AV_TRANSPORT, "GetMediaInfo", "<InstanceID>0</InstanceID>") {
            Ok(info) => info,
            // Not answering once isn't gone: the stream ending says that.
            Err(e) => {
                log::info!("sonos: asking what it plays: {e:#}");
                return Ok(());
            }
        };
        // By its path: the speaker may give the address back written another way.
        let ours = self.url.split_once("//").and_then(|(_, rest)| rest.split_once('/')).map_or(self.url.as_str(), |(_, path)| path);
        if text_of(&info, "CurrentURI").is_some_and(|uri| !uri.contains(ours)) {
            bail!("something else is playing on the speaker now");
        }
        Ok(())
    }

    fn goodbye(&mut self) {
        let _ = self.stop();
        // The group was for playing here: each speaker that joined it is on its own again,
        // unless the next session already has it.
        release(self.session, &std::mem::take(&mut self.followers));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sonos_id_is_its_mac_address() {
        assert_eq!(device_id("RINCON_5CAAFD0A1B2C01400").as_deref(), Some("5caafd0a1b2c"));
        // The same as AirPlay's id for it, so a speaker playing both is listed once.
        assert_eq!(device_id("RINCON_5CAAFD0A1B2C01400"), Some(crate::airplay::device_id("5CAAFD0A1B2C@Living Room._raop._tcp.local.")));
        assert_eq!(device_id("RINCON_5CAAFD"), None);
        assert_eq!(device_id("uuid:something-else"), None);
    }

    #[test]
    fn only_sonos_answers_are_taken() {
        let answer = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age = 1800\r\nLOCATION: http://192.168.1.20:1400/xml/device_description.xml\r\n\
            ST: urn:schemas-upnp-org:device:ZonePlayer:1\r\nUSN: uuid:RINCON_5CAAFD0A1B2C01400::urn:schemas-upnp-org:device:ZonePlayer:1\r\n\
            X-RINCON-HOUSEHOLD: Sonos_abc123\r\n\r\n";
        assert_eq!(ssdp_answer(answer), Some(Some("Sonos_abc123".into())));
        let no_household = answer.replace("X-RINCON-HOUSEHOLD: Sonos_abc123\r\n", "");
        assert_eq!(ssdp_answer(&no_household), Some(None));
        let router = "HTTP/1.1 200 OK\r\nST: upnp:rootdevice\r\nUSN: uuid:1234::upnp:rootdevice\r\n\r\n";
        assert_eq!(ssdp_answer(router), None);
    }

    #[test]
    fn a_pair_and_a_home_theater_are_one_room_each() {
        let state = r#"<ZoneGroupState><ZoneGroups>
            <ZoneGroup Coordinator="RINCON_000000000A0101400" ID="RINCON_000000000A0101400:1">
                <ZoneGroupMember UUID="RINCON_000000000A0101400" Location="http://192.168.1.10:1400/xml/device_description.xml" ZoneName="Living Room">
                    <Satellite UUID="RINCON_000000000A0201400" Location="http://192.168.1.11:1400/xml/device_description.xml" ZoneName="Living Room" Invisible="1"/>
                </ZoneGroupMember>
            </ZoneGroup>
            <ZoneGroup Coordinator="RINCON_000000000B0101400" ID="RINCON_000000000B0101400:2">
                <ZoneGroupMember UUID="RINCON_000000000B0101400" Location="http://192.168.1.20:1400/xml/device_description.xml" ZoneName="Kitchen"/>
                <ZoneGroupMember UUID="RINCON_000000000B0201400" Location="http://192.168.1.21:1400/xml/device_description.xml" ZoneName="Kitchen" Invisible="1"/>
                <ZoneGroupMember UUID="RINCON_000000000C0101400" Location="http://192.168.1.30:1400/xml/device_description.xml" ZoneName="Office"/>
            </ZoneGroup>
            <ZoneGroup Coordinator="RINCON_000000000D0101400" ID="RINCON_000000000D0101400:3">
                <ZoneGroupMember UUID="RINCON_000000000D0101400" Location="http://192.168.1.40:1400/xml/device_description.xml" ZoneName="BOOST" IsZoneBridge="1"/>
            </ZoneGroup>
        </ZoneGroups></ZoneGroupState>"#;
        let rooms = rooms(state).unwrap();
        let names: Vec<_> = rooms.iter().map(|(_, s)| (s.name.as_str(), s.addr.ip().to_string(), s.grouped)).collect();
        assert_eq!(
            names,
            [("Living Room", "192.168.1.10".into(), false), ("Kitchen", "192.168.1.20".into(), false), ("Office", "192.168.1.30".into(), true)]
        );
        assert_eq!(rooms[0].1.id, "000000000a01");
    }

    #[test]
    fn the_topology_comes_escaped_in_its_answer() {
        let answer = r#"<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:GetZoneGroupStateResponse xmlns:u="urn:schemas-upnp-org:service:ZoneGroupTopology:1"><ZoneGroupState>&lt;ZoneGroupState&gt;&lt;ZoneGroups&gt;&lt;ZoneGroup Coordinator="RINCON_000000000A0101400"&gt;&lt;ZoneGroupMember UUID="RINCON_000000000A0101400" Location="http://10.0.0.5:1400/xml/device_description.xml" ZoneName="Den &amp;amp; Bar"/&gt;&lt;/ZoneGroup&gt;&lt;/ZoneGroups&gt;&lt;/ZoneGroupState&gt;</ZoneGroupState></u:GetZoneGroupStateResponse></s:Body></s:Envelope>"#;
        let state = text_of(answer, "ZoneGroupState").unwrap();
        let rooms = rooms(&state).unwrap();
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].1.name, "Den & Bar");
    }

    #[test]
    fn the_stream_is_escaped_into_its_metadata() {
        let url = "http://192.168.1.2:8770/abc/0.wav";
        let meta = metadata(url);
        assert!(roxmltree::Document::parse(&meta).is_ok());
        assert_eq!(text_of(&meta, "res").as_deref(), Some(url));
        // And the metadata into the request, as text.
        let args = format!("<CurrentURIMetaData>{}</CurrentURIMetaData>", escape(&meta));
        assert_eq!(text_of(&args, "CurrentURIMetaData").as_deref(), Some(meta.as_str()));
    }

    /// Plays a tone on a real speaker, through a seek and a skip: `YTM_SONOS_IP=192.168.1.20
    /// cargo test --release beep_on_a_real_speaker -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a Sonos speaker on the network"]
    fn beep_on_a_real_speaker() {
        use rodio::Source;
        let _ = env_logger::builder().is_test(true).filter_level(log::LevelFilter::Debug).try_init();
        let ip: IpAddr = std::env::var("YTM_SONOS_IP").expect("YTM_SONOS_IP").parse().unwrap();
        let speaker = Speaker { id: String::new(), name: "test".into(), uuid: String::new(), addr: SocketAddr::new(ip, PORT), grouped: false };
        let connected = Instant::now();
        let session = Session::connect(&speaker, &[]).expect("connecting");
        eprintln!("connected in {:?}, volume {:?}", connected.elapsed(), session.volume());
        let lost = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        // After a moment of silence, as a song still loading has.
        let tone = rodio::source::SineWave::new(440.0).amplify(0.15).delay(Duration::from_millis(1500));
        let stream = session.play(tone, true, {
            let lost = lost.clone();
            move || lost.store(true, Ordering::Relaxed)
        });
        let stream = stream.expect("playing");
        let step = |what: &str, secs| {
            eprintln!("{what}");
            std::thread::sleep(Duration::from_secs(secs));
            assert!(!lost.load(Ordering::Relaxed), "lost the speaker during: {what}");
        };
        step("playing: the tone should start within a few seconds", 18);
        stream.flush();
        step("flushed, as a seek does: a short gap, then the tone again", 15);
        stream.wait_for_track();
        step("cut, as a skip does: silence", 4);
        stream.track_ready();
        step("next track: the tone again", 15);
        drop(stream);
        std::thread::sleep(Duration::from_secs(1));
    }

    #[test]
    fn a_upnp_error_says_its_code() {
        let fault = r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns="urn:schemas-upnp-org:control-1-0"><errorCode>714</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>"#;
        assert_eq!(text_of(fault, "errorCode").as_deref(), Some("714"));
    }
}
