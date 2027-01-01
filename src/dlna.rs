//! DLNA speakers as an output device: TVs, smart monitors and network speakers that play what
//! another device on the network points them at (UPnP's MediaRenderer, which DLNA builds on).
//!
//! As on Chromecast, the speaker pulls its audio: told a URL, it fetches the endless WAV
//! served here, and a new URL drops what it has buffered. One that can pause holds that
//! instead, and plays on from there. It's found by multicast (SSDP) and told what to do in
//! XML over HTTP (SOAP).

use std::cmp::Reverse;
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use roxmltree::{Document, Node};
use url::{Host, Position, Url};

use crate::chromecast::{self, BURST, CHUNK, HOLD, Server, TIMEOUT, lock, pcm, wav_header};
use crate::dash;
use crate::notify::xml_escape;

pub const RATE: u32 = chromecast::RATE;
/// It's sent the music as far ahead as Chromecast.
pub const LATENCY: Duration = chromecast::LATENCY;

/// Where speakers hear a search, and what's searched for.
const SSDP: (Ipv4Addr, u16) = (Ipv4Addr::new(239, 255, 255, 250), 1900);
const PLAYER: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
/// How often they're searched for, and how long each time their answers are listened for
/// (they're given 2 s).
const SEARCH_EVERY: Duration = Duration::from_secs(10);
const LISTEN: Duration = Duration::from_secs(3);
/// How long a speaker stays listed without an answer: a few of those can get lost.
const GONE: Duration = Duration::from_secs(35);
/// More than a network has of them, should something on it answer over and over.
const MOST_FOUND: usize = 100;

/// What the stream is, as speakers are told.
const MIME: &str = "audio/x-wav";
/// The same in DLNA's terms: it can't be sought in, and comes as it plays.
const FEATURES: &str = "DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000";
/// How long the speaker may take to come for the stream once told to: past this, it can't
/// reach this computer (most likely a firewall). A Samsung monitor says so itself, after 10 s.
const FETCH_WAIT: Duration = Duration::from_secs(12);
/// How long it's asked again to play while it says it's busy, and how often.
const BUSY: Duration = Duration::from_secs(3);
const ASK_AGAIN: Duration = Duration::from_millis(300);
/// How often it's asked whether it still plays.
const CHECK: Duration = Duration::from_secs(2);
/// How long it may take none of what it's sent: longer than that lasts, so it isn't playing.
const STALLED: Duration = Duration::from_secs(10);
/// How long quitting waits for the speaker to be let go of.
const QUIT_WAIT: Duration = Duration::from_secs(1);
/// How much of a stream's start is kept, in bytes: 12 s.
const KEPT: usize = 12 * 4 * RATE as usize;
/// The most an answer may be: descriptions are tens of KB.
const MAX_ANSWER: usize = 1 << 20;

/// A speaker found on the network.
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    /// Its UPnP id (UDN), only the letters and digits of it.
    pub id: String,
    pub name: String,
    transport: Service,
    /// Its volume control, if it has one, and the most that goes to.
    volume: Option<(Service, u32)>,
    /// Whether it can pause.
    pauses: bool,
}

/// Something a speaker does (plays, changes its volume), and where to ask it to.
#[derive(Clone, Debug, PartialEq)]
struct Service {
    urn: String,
    addr: SocketAddr,
    path: String,
}

impl Speaker {
    pub fn ip(&self) -> IpAddr {
        self.transport.addr.ip()
    }

    #[cfg(test)]
    pub fn fake(id: &str, name: &str, ip: [u8; 4]) -> Self {
        let transport = Service { urn: String::new(), addr: (ip, 9197).into(), path: "/".into() };
        Self { id: id.into(), name: name.into(), transport, volume: None, pauses: true }
    }
}

/// Something that answered the search.
struct Found {
    /// None till it has said what it is, and for something that isn't a speaker.
    speaker: Option<Speaker>,
    heard: Instant,
}

/// What answered, by where it describes itself.
static FOUND: LazyLock<Mutex<HashMap<Url, Found>>> = LazyLock::new(Default::default);
static BROWSING: AtomicBool = AtomicBool::new(false);
/// Settings › Find speakers on your network, as for AirPlay.
static ALLOWED: AtomicBool = AtomicBool::new(false);
/// How many times looking was stopped: a search still going on from before that ends.
static STOPS: AtomicU64 = AtomicU64::new(0);

/// Allows looking for speakers, or stops looking and forgets the ones found.
pub fn set_allowed(on: bool) {
    ALLOWED.store(on, Ordering::Relaxed);
    if !on {
        stop();
    }
}

/// Stops looking and forgets the speakers found, until `discover` again, as for AirPlay.
pub fn stop() {
    STOPS.fetch_add(1, Ordering::SeqCst);
    lock(&FOUND).clear();
    BROWSING.store(false, Ordering::Relaxed);
}

/// Starts looking for speakers, once, if that's allowed.
pub fn discover() {
    if !ALLOWED.load(Ordering::Relaxed) || BROWSING.swap(true, Ordering::Relaxed) {
        return;
    }
    let search = STOPS.load(Ordering::SeqCst);
    let spawned = std::thread::Builder::new().name("dlna-ssdp".into()).spawn(move || {
        while STOPS.load(Ordering::SeqCst) == search {
            look_around(search);
        }
    });
    if let Err(e) = spawned {
        log::warn!("dlna: can't look for speakers: {e}");
        BROWSING.store(false, Ordering::Relaxed);
    }
}

/// Searches every network this computer is on once, and takes in what answers.
fn look_around(search: u64) {
    let began = Instant::now();
    let on = |since: Duration| began.elapsed() < since && STOPS.load(Ordering::SeqCst) == search;
    let interfaces = if_addrs::get_if_addrs().inspect_err(|e| log::warn!("dlna: can't look for speakers: {e}")).unwrap_or_default();
    // From each of its addresses: the system would pick one network (a VPN's, say) otherwise.
    let sockets: Vec<UdpSocket> = interfaces
        .iter()
        .filter(|i| i.ip().is_ipv4() && !i.is_loopback())
        .filter_map(|i| ask_around(i.ip()).inspect_err(|e| log::debug!("dlna: can't search from {}: {e}", i.ip())).ok())
        .collect();
    let mut packet = [0u8; 2048];
    while on(LISTEN) {
        for socket in &sockets {
            while let Ok((n, from)) = socket.recv_from(&mut packet) {
                if let Some(at) = located(&packet[..n], from.ip()) {
                    heard_from(at, search);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(sockets);
    if STOPS.load(Ordering::SeqCst) == search {
        lock(&FOUND).retain(|_, f| f.heard.elapsed() < GONE);
    }
    while on(SEARCH_EVERY) {
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn ask_around(from: IpAddr) -> std::io::Result<UdpSocket> {
    let socket = UdpSocket::bind((from, 0))?;
    socket.set_nonblocking(true)?;
    let search = format!("M-SEARCH * HTTP/1.1\r\nHOST: {}:{}\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {PLAYER}\r\n\r\n", SSDP.0, SSDP.1);
    // Twice, as nothing says whether it got there.
    for _ in 0..2 {
        socket.send_to(search.as_bytes(), SSDP)?;
    }
    Ok(socket)
}

/// Where the player that answered the search with `packet` describes itself.
fn located(packet: &[u8], from: IpAddr) -> Option<Url> {
    let head = String::from_utf8_lossy(packet);
    if status(&head) != Some(200) || !header(&head, "st")?.starts_with(PLAYER.trim_end_matches('1')) {
        return None;
    }
    let at = Url::parse(header(&head, "location")?).ok()?;
    // Only itself: it could have this computer ask anything on the network otherwise.
    (at.scheme() == "http" && address(&at)?.ip() == from).then_some(at)
}

fn heard_from(at: Url, search: u64) {
    let mut found = lock(&FOUND);
    if STOPS.load(Ordering::SeqCst) != search {
        return;
    }
    if let Some(f) = found.get_mut(&at) {
        f.heard = Instant::now();
    } else if found.len() < MOST_FOUND {
        found.insert(at.clone(), Found { speaker: None, heard: Instant::now() });
        // Asked aside: a speaker slow to answer doesn't hold up the others.
        let _ = std::thread::Builder::new().name("dlna-look".into()).spawn(move || admit(&at, search));
    }
}

/// Lists what's at `at` if it's a speaker.
fn admit(at: &Url, search: u64) {
    let looked = look_at(at);
    let mut found = lock(&FOUND);
    // Forgotten meanwhile, with the others.
    if STOPS.load(Ordering::SeqCst) != search {
        return;
    }
    match looked {
        Ok(Some(speaker)) => {
            log::info!("dlna: found {:?} at {}", speaker.name, speaker.ip());
            if let Some(f) = found.get_mut(at) {
                f.speaker = Some(speaker);
            }
        }
        Ok(None) => log::info!("dlna: {at} isn't a speaker"),
        // Looked at again when it answers next.
        Err(e) => {
            log::info!("dlna: {at} didn't say what it is: {e:#}");
            found.remove(at);
        }
    }
}

/// The speakers on the network, by name.
pub fn speakers() -> Vec<Speaker> {
    let mut all: Vec<(Speaker, Instant)> = lock(&FOUND).values().filter_map(|f| Some((f.speaker.clone()?, f.heard))).collect();
    // One that started afresh may describe itself elsewhere since: the latest counts.
    all.sort_by_key(|(s, heard)| (s.name.to_lowercase(), Reverse(*heard)));
    all.dedup_by(|(a, _), (b, _)| a.id == b.id);
    all.into_iter().map(|(s, _)| s).collect()
}

/// The speaker that describes itself at `at`, if that's what is there.
fn look_at(at: &Url) -> anyhow::Result<Option<Speaker>> {
    let Some(d) = described(&get(at)?, at) else { return Ok(None) };
    // What each service can do is described apart. One that can't be read has the least.
    let about = |at: Option<Url>| at.and_then(|at| get(&at).ok()).unwrap_or_default();
    let (transport, its) = d.transport;
    let pauses = can(&about(its), "Pause");
    let volume = d.volume.map(|(service, its)| (service, most(&about(its), "Volume").unwrap_or(100)));
    Ok(Some(Speaker { id: d.id, name: d.name, transport, volume, pauses }))
}

/// What a speaker says of itself, each service with where that's described.
struct Described {
    id: String,
    name: String,
    transport: (Service, Option<Url>),
    volume: Option<(Service, Option<Url>)>,
}

/// The player in `xml`, read from `at`: the device itself, or one inside it.
fn described(xml: &str, at: &Url) -> Option<Described> {
    let doc = parse(xml)?;
    // Sonos speakers answer the search too, but take a stream in a way of their own: that's
    // for a `Kind` of theirs.
    if doc.descendants().any(|n| is(&n, "deviceType") && n.text().is_some_and(|t| t.contains(":ZonePlayer:"))) {
        return None;
    }
    let base = text(doc.root_element(), "URLBase").and_then(|b| Url::parse(b).ok()).unwrap_or_else(|| at.clone());
    let own = address(at)?.ip();
    doc.descendants().filter(|n| is(n, "device")).find_map(|device| {
        let service = |kind: &str| {
            let list = device.children().find(|n| is(n, "serviceList"))?;
            list.children().find_map(|s| {
                let urn = text(s, "serviceType").filter(|t| t.starts_with(&format!("urn:schemas-upnp-org:service:{kind}:")))?;
                let control = base.join(text(s, "controlURL")?).ok()?;
                let addr = address(&control).filter(|a| a.ip() == own)?;
                let about = text(s, "SCPDURL").and_then(|u| base.join(u).ok()).filter(|u| address(u).is_some_and(|a| a.ip() == own));
                Some((Service { urn: urn.to_owned(), addr, path: path(&control) }, about))
            })
        };
        let transport = service("AVTransport")?;
        let id: String = text(device, "UDN")?.trim_start_matches("uuid:").chars().filter(char::is_ascii_alphanumeric).collect();
        let name = text(device, "friendlyName").unwrap_or("DLNA").to_owned();
        Some(Described { id: id.to_lowercase(), name, transport, volume: service("RenderingControl") })
    })
}

/// Whether the service that `xml` describes can do `action`.
fn can(xml: &str, action: &str) -> bool {
    parse(xml).is_some_and(|doc| doc.descendants().any(|n| is(&n, "action") && text(n, "name") == Some(action)))
}

/// The most that `variable` of the service that `xml` describes goes to.
fn most(xml: &str, variable: &str) -> Option<u32> {
    let doc = parse(xml)?;
    let variable = doc.descendants().find(|n| is(n, "stateVariable") && text(*n, "name") == Some(variable))?;
    let range = variable.children().find(|n| is(n, "allowedValueRange"))?;
    text(range, "maximum")?.parse().ok().filter(|&most| most > 0)
}

/// `xml`, without what some speakers leave around it. Anything on the network can send it, so
/// what could end the app isn't read (`dash::plain`).
fn parse(xml: &str) -> Option<Document<'_>> {
    let xml = xml.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\0' | '\u{feff}'));
    dash::plain(xml)?;
    Document::parse(xml).ok()
}

/// Whether `n` is a `name`, by that alone: speakers don't agree on the namespaces.
fn is(n: &Node, name: &str) -> bool {
    n.tag_name().name() == name
}

/// What the `name` right inside `of` says.
fn text<'a>(of: Node<'a, '_>, name: &str) -> Option<&'a str> {
    of.children().find(|n| is(n, name))?.text().map(str::trim).filter(|t| !t.is_empty())
}

/// What the first `name` in an answer says.
fn value(xml: &str, name: &str) -> Option<String> {
    let doc = parse(xml)?;
    doc.descendants().find(|n| is(n, name))?.text().map(|t| t.trim().to_owned())
}

/// Where `url` is, given as an address: a name could be made to lead anywhere.
fn address(url: &Url) -> Option<SocketAddr> {
    let Host::Ipv4(ip) = url.host()? else { return None };
    Some(SocketAddr::new(ip.into(), url.port_or_known_default()?))
}

fn path(url: &Url) -> String {
    url[Position::BeforePath..Position::AfterQuery].to_owned()
}

/// Why a speaker couldn't be played on, for people.
#[derive(Debug)]
pub enum Failure {
    /// It can't be connected to: it's off, or gone from the network.
    Silent,
    /// It said no, with this UPnP error (or HTTP status).
    Refused(u32),
    /// It never came for the stream: it can't reach this computer.
    Unreachable,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Silent => f.write_str("the speaker can't be reached"),
            Self::Refused(code) => write!(f, "the speaker refused, with error {code}"),
            Self::Unreachable => f.write_str("the speaker didn't fetch the stream"),
        }
    }
}

impl std::error::Error for Failure {}

pub fn describe(e: &anyhow::Error) -> String {
    match e.downcast_ref::<Failure>() {
        Some(Failure::Silent) => tr!("airplay-unreachable"),
        // 716: there's nothing at the address it was given, as far as it can tell.
        Some(Failure::Unreachable | Failure::Refused(716)) => tr!("cast-unreachable"),
        Some(Failure::Refused(_)) => tr!("dlna-refused"),
        None => tr!("airplay-failed"),
    }
    .to_owned()
}

/// Whether it can't do what it's asked just now: changing over from what it was doing (701),
/// or held by something else (705).
fn busy(e: &anyhow::Error) -> bool {
    matches!(e.downcast_ref(), Some(Failure::Refused(701 | 705)))
}

impl Service {
    /// Asks it to do `action`: what it answers, within `wait`. `meanwhile` is called while it
    /// takes its time; it's given up on once that says no.
    fn call(&self, action: &str, args: &[(&str, &str)], wait: Duration, meanwhile: &mut dyn FnMut() -> bool) -> anyhow::Result<String> {
        let Self { urn, addr, path } = self;
        let args: String = args.iter().map(|(name, value)| format!("<{name}>{}</{name}>", xml_escape(value))).collect();
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n\
             <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
             <s:Body><u:{action} xmlns:u=\"{urn}\"><InstanceID>0</InstanceID>{args}</u:{action}></s:Body></s:Envelope>"
        );
        // Written by hand, in capitals: a Samsung monitor doesn't know "Soapaction", which is
        // how HTTP clients write it.
        let request = format!(
            "POST {path} HTTP/1.1\r\nHOST: {addr}\r\nCONTENT-TYPE: text/xml; charset=\"utf-8\"\r\nCONTENT-LENGTH: {}\r\nSOAPACTION: \"{urn}#{action}\"\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let (status, said) = ask(*addr, &request, wait, meanwhile).with_context(|| action.to_owned())?;
        if status != 200 {
            let code = value(&said, "errorCode").and_then(|c| c.parse().ok()).unwrap_or(u32::from(status));
            return Err(anyhow::Error::new(Failure::Refused(code)).context(action.to_owned()));
        }
        Ok(said)
    }
}

fn get(at: &Url) -> anyhow::Result<String> {
    let addr = address(at).context("not an address")?;
    let request = format!("GET {} HTTP/1.1\r\nHOST: {addr}\r\nConnection: close\r\n\r\n", path(at));
    match ask(addr, &request, TIMEOUT, &mut || true)? {
        (200, said) => Ok(said),
        (status, _) => bail!("{at} answered {status}"),
    }
}

fn ask(to: SocketAddr, request: &str, wait: Duration, meanwhile: &mut dyn FnMut() -> bool) -> anyhow::Result<(u16, String)> {
    let until = Instant::now() + wait;
    let mut tcp = TcpStream::connect_timeout(&to, TIMEOUT).context(Failure::Silent)?;
    tcp.set_nodelay(true)?;
    tcp.set_write_timeout(Some(TIMEOUT))?;
    tcp.write_all(request.as_bytes())?;
    tcp.set_nonblocking(true)?;
    let (mut got, mut buf) = (Vec::new(), [0u8; 16 * 1024]);
    loop {
        let ended = match tcp.read(&mut buf) {
            Ok(n) => {
                got.extend_from_slice(&buf[..n]);
                n == 0
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {
                if !meanwhile() {
                    bail!("given up on");
                }
                if Instant::now() > until {
                    bail!("no answer");
                }
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        if let Some(answer) = answer(&got, ended) {
            return Ok(answer);
        }
        if ended || got.len() > MAX_ANSWER {
            bail!("an answer cut short");
        }
    }
}

/// The status and body of the HTTP answer `got`, once all of it is here (`ended`: nothing
/// more comes).
fn answer(got: &[u8], ended: bool) -> Option<(u16, String)> {
    let end = got.windows(4).position(|w| w == b"\r\n\r\n")?;
    let (head, body) = (String::from_utf8_lossy(&got[..end]), &got[end + 4..]);
    let status = status(&head)?;
    let body = if header(&head, "transfer-encoding").is_some_and(|t| t.eq_ignore_ascii_case("chunked")) {
        unchunked(body)?
    } else if let Some(length) = header(&head, "content-length") {
        body.get(..length.parse().ok()?)?.to_vec()
    } else {
        ended.then(|| body.to_vec())?
    };
    Some((status, String::from_utf8_lossy(&body).into_owned()))
}

fn unchunked(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let line = rest.windows(2).position(|w| w == b"\r\n")?;
        let size = std::str::from_utf8(&rest[..line]).ok()?.split(';').next()?;
        let size = usize::from_str_radix(size.trim(), 16).ok()?;
        if size == 0 {
            return Some(body);
        }
        rest = &rest[line + 2..];
        body.extend_from_slice(rest.get(..size)?);
        rest = rest.get(size + 2..)?;
    }
}

/// The status an HTTP answer starts with.
fn status(head: &str) -> Option<u16> {
    head.strip_prefix("HTTP/1.")?.split_whitespace().nth(1)?.parse().ok()
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim())
}

/// The stream, as the speaker fetches it.
struct Fetch {
    server: Server,
    /// Which one: each has its own URL, so that the speaker drops what it had.
    n: u64,
    /// The speaker's connection, once it has come for it.
    client: Option<TcpStream>,
    /// It has just come, for the first time or again.
    came: bool,
}

impl Fetch {
    /// Answers the speaker, if it's asking for the stream now.
    fn serve(&mut self) -> anyhow::Result<()> {
        let Some((how, mut tcp)) = self.server.request(self.n)? else { return Ok(()) };
        let mut head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {MIME}\r\nAccept-Ranges: none\r\nConnection: close\r\ntransferMode.dlna.org: Streaming\r\ncontentFeatures.dlna.org: {FEATURES}\r\n\r\n"
        )
        .into_bytes();
        // Some ask only what it is first.
        let all = how != "HEAD";
        if all {
            head.extend(wav_header());
        }
        // Gone again already, it comes back if it wants it.
        if tcp.write_all(&head).is_ok() && all {
            let _ = tcp.set_nodelay(true);
            tcp.set_nonblocking(true)?;
            (self.client, self.came) = (Some(tcp), true);
        }
        Ok(())
    }
}

/// A speaker told to play the stream, and fetching it. Dropping it lets the speaker go.
pub struct Session {
    speaker: Speaker,
    fetch: Fetch,
    volume: Option<f32>,
}

impl Session {
    /// Points the speaker at the stream: blocks for as long as it takes to come for it.
    pub fn connect(speaker: &Speaker) -> anyhow::Result<Self> {
        let mut volume = None;
        if let Some((service, most)) = &speaker.volume {
            match service.call("GetVolume", &[("Channel", "Master")], TIMEOUT, &mut || true) {
                Ok(said) => volume = value(&said, "CurrentVolume").and_then(|v| v.parse::<f32>().ok()).map(|v| (v / *most as f32).clamp(0.0, 1.0)),
                Err(e) if matches!(e.downcast_ref(), Some(Failure::Silent)) => return Err(e),
                Err(e) => log::info!("dlna: {:?} didn't say its volume: {e:#}", speaker.name),
            }
        }
        // The address this computer has on the speaker's network. This sends nothing.
        let route = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        route.connect(speaker.transport.addr).context(Failure::Silent)?;
        let server = Server::start(route.local_addr()?.ip(), speaker.ip())?;
        let mut session = Self { speaker: speaker.clone(), fetch: Fetch { server, n: 0, client: None, came: false }, volume };
        lock(&HELD).push(session.held());
        session.load(&AtomicBool::new(false))?;
        Ok(session)
    }

    fn held(&self) -> Held {
        Held { transport: self.speaker.transport.clone(), at: self.fetch.server.base.clone() }
    }

    pub fn volume(&self) -> Option<f32> {
        self.volume
    }

    /// Tells the speaker to do something, answering it if it asks for the stream meanwhile:
    /// some look at it before they answer.
    fn tell(&mut self, action: &str, args: &[(&str, &str)], wait: Duration, stop: &AtomicBool) -> anyhow::Result<()> {
        let fetch = &mut self.fetch;
        self.speaker.transport.call(action, args, wait, &mut || fetch.serve().is_ok() && !stop.load(Ordering::Relaxed)).map(drop)
    }

    fn tell_to_play(&mut self, stop: &AtomicBool) -> anyhow::Result<()> {
        self.tell("Play", &[("Speed", "1")], TIMEOUT, stop)
    }

    /// Has the speaker play a new stream, which drops what it had: done once it comes for it.
    fn load(&mut self, stop: &AtomicBool) -> anyhow::Result<()> {
        // The old fetch ends first, so the speaker isn't left reading it.
        (self.fetch.client, self.fetch.came) = (None, false);
        self.fetch.n += 1;
        let url = self.fetch.server.url(self.fetch.n);
        let about = format!(
            "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\">\
             <item id=\"0\" parentID=\"-1\" restricted=\"1\"><dc:title>Aeri</dc:title><upnp:class>object.item.audioItem.musicTrack</upnp:class>\
             <res protocolInfo=\"http-get:*:{MIME}:{FEATURES}\">{url}</res></item></DIDL-Lite>"
        );
        let began = Instant::now();
        loop {
            let asked = Instant::now();
            match self.tell("SetAVTransportURI", &[("CurrentURI", &url), ("CurrentURIMetaData", &about)], FETCH_WAIT, stop) {
                Ok(()) => break,
                // It may want what it plays stopped first.
                Err(e) if busy(&e) && began.elapsed() < BUSY => {
                    let _ = self.tell("Stop", &[], TIMEOUT, stop);
                    std::thread::sleep(ASK_AGAIN);
                }
                // Still trying to get a look at the stream.
                Err(e) if asked.elapsed() >= FETCH_WAIT => return Err(e.context(Failure::Unreachable)),
                Err(e) => return Err(e),
            }
        }
        let until = Instant::now() + FETCH_WAIT;
        let mut played = self.tell_to_play(stop);
        let mut asked = Instant::now();
        // Some start as soon as they have the stream, and refuse to be told to: if it comes
        // for it, it plays. One that doesn't answer may be busy coming.
        while !std::mem::take(&mut self.fetch.came) {
            if stop.load(Ordering::Relaxed) {
                bail!("stopped");
            }
            let refused = played.as_ref().err().filter(|e| e.is::<Failure>());
            let (no, not_yet) = (refused.is_some_and(|e| !busy(e)), refused.is_some_and(busy));
            if no || Instant::now() > until {
                return Err(played.err().filter(|_| no || not_yet).unwrap_or_else(|| Failure::Unreachable.into()));
            }
            if not_yet && asked.elapsed() > ASK_AGAIN {
                played = self.tell_to_play(stop);
                asked = Instant::now();
            }
            self.fetch.serve()?;
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// Plays `source` till the `Stream` is dropped; `lost` is called once if the speaker goes.
    pub fn play<S>(self, source: S, has_track: bool, lost: impl Fn() + Send + 'static) -> anyhow::Result<Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        let (ctl, ctls) = unbounded();
        let stream = Stream { ctl, stop: Arc::default(), pauses: Arc::new(AtomicBool::new(self.speaker.pauses)) };
        let (stop, pauses) = (stream.stop.clone(), stream.pauses.clone());
        std::thread::Builder::new().name("dlna".into()).spawn(move || self.run(pcm(source), has_track, &pauses, &stop, &ctls, lost))?;
        Ok(stream)
    }

    fn run(mut self, mut pcm: impl Iterator<Item = [u8; 4]>, has_track: bool, pauses: &AtomicBool, stop: &AtomicBool, ctls: &Receiver<Ctl>, lost: impl Fn()) {
        let gone = self.stream(&mut pcm, has_track, pauses, stop, ctls).err();
        // Hands the mixer back: its bridge is in `pcm`.
        drop(pcm);
        // Let go of meanwhile, another speaker may be playing, which isn't the one lost.
        if let Some(e) = gone.filter(|_| !stop.load(Ordering::Relaxed)) {
            log::info!("dlna: lost {:?}: {e:#}", self.speaker.name);
            lost();
        }
    }

    /// Plays until `stop`, or until the speaker's gone (an error).
    fn stream(&mut self, pcm: &mut impl Iterator<Item = [u8; 4]>, has_track: bool, pauses: &AtomicBool, stop: &AtomicBool, ctls: &Receiver<Ctl>) -> anyhow::Result<()> {
        let (volumes, states) = aside(self.speaker.clone())?;
        let mut want = Want { mode: if has_track { Mode::Playing } else { Mode::Waiting }, stale: false };
        let (mut feed, mut loaded) = (Feed::new(), Instant::now());
        // Since when it's been silent, and since when it has hung up.
        let (mut silent, mut hung_up) = (None::<Instant>, None::<Instant>);
        // Whether it said it played since it was told to, and how many times it then didn't.
        let (mut plays, mut idle) = (false, 0);
        while !stop.load(Ordering::Relaxed) {
            if let Some(v) = want.update(ctls.try_iter()) {
                let _ = volumes.send(v);
            }
            match (want.mode, silent) {
                (Mode::Playing, _) if want.stale => {
                    self.load(stop)?;
                    want.stale = false;
                    (feed, loaded) = (Feed::new(), Instant::now());
                    (silent, hung_up, plays, idle) = (None, None, false, 0);
                }
                (Mode::Playing, Some(since)) => {
                    if let Err(e) = self.tell_to_play(stop) {
                        log::info!("dlna: starting over, it won't play on: {e:#}");
                        want.stale = true;
                        continue;
                    }
                    feed.put_off(since.elapsed());
                    hung_up = hung_up.map(|_| Instant::now());
                    (silent, plays, idle) = (None, false, 0);
                }
                // On a stream nothing was sent on yet: a song may be about to start.
                (Mode::Waiting, None) if !want.stale && loaded.elapsed() < HOLD => feed = Feed::new(),
                (Mode::Paused | Mode::Waiting, None) => {
                    let held = feed.begun && pauses.load(Ordering::Relaxed) && self.pause(stop);
                    if !held && feed.begun && want.mode == Mode::Paused {
                        // As a speaker that can't: it's played silence, and the engine goes
                        // back to what was last heard once it plays on.
                        pauses.store(false, Ordering::Relaxed);
                        if let Some(v) = want.update(ctls.try_iter()) {
                            let _ = volumes.send(v);
                        }
                        // Played on before it said no, it never stopped, and has it all still.
                        if want.mode == Mode::Paused {
                            want = Want { mode: Mode::Playing, stale: true };
                        }
                        continue;
                    }
                    if !held {
                        let _ = self.tell("Stop", &[], TIMEOUT, stop);
                        self.fetch.client = None;
                        want.stale = true;
                    }
                    silent = Some(Instant::now());
                }
                _ => {}
            }
            self.fetch.serve()?;
            if std::mem::take(&mut self.fetch.came) {
                feed.again();
                silent = silent.map(|_| Instant::now());
                hung_up = None;
            }
            for playing in states.try_iter() {
                (plays, idle) = (plays || playing, if playing { 0 } else { idle + 1 });
            }
            if want.mode == Mode::Playing {
                if let Some(client) = &mut self.fetch.client
                    && let Err(e) = feed.send(client, pcm, || ctls.is_empty() && !stop.load(Ordering::Relaxed))
                {
                    // It may only have looked at the stream, and come back for all of it.
                    log::info!("dlna: the speaker hung up: {e}");
                    self.fetch.client = None;
                    hung_up = Some(Instant::now());
                }
                if hung_up.is_some_and(|at| at.elapsed() > TIMEOUT) {
                    bail!("it stopped fetching the stream");
                }
                // Twice in a row, as it can say so in between things too.
                if plays && idle >= 2 {
                    bail!("it stopped playing by itself");
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    fn pause(&mut self, stop: &AtomicBool) -> bool {
        self.tell("Pause", &[], TIMEOUT, stop).inspect_err(|e| log::info!("dlna: it won't pause: {e:#}")).is_ok()
    }
}

impl Drop for Session {
    /// Nothing waits on the speaker's answers.
    fn drop(&mut self) {
        let held = self.held();
        let _ = std::thread::Builder::new().name("dlna-goodbye".into()).spawn(move || held.let_go());
    }
}

/// A speaker given a stream.
#[derive(Clone, PartialEq)]
struct Held {
    transport: Service,
    /// What its streams' URLs start with.
    at: String,
}

/// The ones not let go of yet.
static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());

impl Held {
    /// Has the speaker go back to what it showed, rather than play on what it has.
    fn let_go(&self) {
        // Another app may have it play something else by now, which goes on.
        let has = self.transport.call("GetMediaInfo", &[], TIMEOUT, &mut || true).ok().and_then(|said| value(&said, "CurrentURI"));
        if has.is_none_or(|has| has.is_empty() || has.starts_with(&self.at))
            && let Err(e) = self.transport.call("Stop", &[], TIMEOUT, &mut || true)
        {
            log::info!("dlna: it wasn't stopped: {e:#}");
        }
        lock(&HELD).retain(|h| h != self);
    }
}

/// The app quits: lets go of the speaker playing, which would play on for as long as what it
/// has lasts.
pub fn quit() {
    let_go(|_| true);
}

/// Lets go of the speakers held that are `which`, and waits for them a little: the app is gone
/// next, and one that's there answers at once.
fn let_go(which: impl Fn(&Held) -> bool) {
    let held: Vec<Held> = lock(&HELD).iter().filter(|h| which(h)).cloned().collect();
    let going: Vec<_> = held.into_iter().filter_map(|h| std::thread::Builder::new().name("dlna-goodbye".into()).spawn(move || h.let_go()).ok()).collect();
    let until = Instant::now() + QUIT_WAIT;
    while Instant::now() < until && !going.iter().all(|t| t.is_finished()) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What the music doesn't wait for, as a speaker can take a while to answer: setting its
/// volume, and hearing whether it still plays (by its own account).
fn aside(speaker: Speaker) -> std::io::Result<(Sender<f32>, Receiver<bool>)> {
    let (volumes, wanted) = unbounded::<f32>();
    let (tell, states) = unbounded();
    std::thread::Builder::new().name("dlna-aside".into()).spawn(move || {
        loop {
            match wanted.recv_timeout(CHECK) {
                Ok(v) => {
                    // Only the last: a slider moves on faster than it's followed.
                    let v = wanted.try_iter().last().unwrap_or(v);
                    let Some((service, most)) = &speaker.volume else { continue };
                    let level = (v.clamp(0.0, 1.0) * *most as f32).round().to_string();
                    if let Err(e) = service.call("SetVolume", &[("Channel", "Master"), ("DesiredVolume", &level)], TIMEOUT, &mut || true) {
                        log::warn!("dlna: setting the volume: {e:#}");
                    }
                }
                // No answer says nothing: gone, it stops taking the stream too.
                Err(RecvTimeoutError::Timeout) => {
                    if let Ok(said) = speaker.transport.call("GetTransportInfo", &[], TIMEOUT, &mut || true) {
                        let state = value(&said, "CurrentTransportState");
                        let _ = tell.send(matches!(state.as_deref(), Some("PLAYING" | "TRANSITIONING")));
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    })?;
    Ok((volumes, states))
}

/// The sound of a stream, on its way to the speaker.
struct Feed {
    /// When the first of it went out, put off by the pauses since.
    started: Instant,
    /// Whether it has.
    begun: bool,
    /// How many frames of it have been taken up, the last of them in `chunk`.
    sent: u64,
    chunk: Vec<u8>,
    /// How much of that the speaker has taken, and when it last took any.
    taken: usize,
    took: Instant,
    /// All of it so far, until that's `KEPT`: a speaker that only looked at the stream and
    /// comes back for it hears it from the start.
    start: Vec<u8>,
}

impl Feed {
    fn new() -> Self {
        Self { started: Instant::now(), begun: false, sent: 0, chunk: Vec::new(), taken: 0, took: Instant::now(), start: Vec::new() }
    }

    /// Whether there's been any sound yet. The silence before it isn't sent, though it goes by
    /// as if it played: a seek may still be finishing, and the speaker would fill up on it
    /// and play the sound later. For `HOLD` at most.
    fn begin(&mut self, pcm: &mut impl Iterator<Item = [u8; 4]>) -> bool {
        if self.begun {
            return true;
        }
        let waited = self.started.elapsed();
        let due = (waited.as_secs_f64() * f64::from(RATE)) as u64;
        let first = pcm.take((due - self.sent) as usize).find(|frame| *frame != [0; 4]);
        self.sent = due;
        if first.is_none() && waited < HOLD {
            return false;
        }
        let first = first.unwrap_or_default().to_vec();
        *self = Self { begun: true, sent: 1, chunk: first.clone(), start: first, ..Self::new() };
        true
    }

    /// Sends what's due, `BURST` ahead of what's played, while it's `going`. An error means
    /// the speaker hung up, or takes no more.
    fn send(&mut self, to: &mut TcpStream, pcm: &mut impl Iterator<Item = [u8; 4]>, going: impl Fn() -> bool) -> std::io::Result<()> {
        if !self.begin(pcm) {
            return Ok(());
        }
        while going() {
            if self.taken < self.chunk.len() {
                match to.write(&self.chunk[self.taken..]) {
                    Ok(0) => return Err(ErrorKind::WriteZero.into()),
                    Ok(n) => (self.taken, self.took) = (self.taken + n, Instant::now()),
                    // It has all it can hold, and takes more as it plays.
                    Err(e) if e.kind() == ErrorKind::WouldBlock && self.took.elapsed() < STALLED => return Ok(()),
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(e) => return Err(e),
                }
                continue;
            }
            let due = ((self.started.elapsed() + BURST).as_secs_f64() * f64::from(RATE)) as u64;
            if due < self.sent + CHUNK {
                return Ok(());
            }
            let (from, size) = (4 * self.sent as usize, 4 * CHUNK as usize);
            self.chunk.clear();
            if from < self.start.len() {
                self.chunk.extend_from_slice(&self.start[from..self.start.len().min(from + size)]);
            } else {
                self.chunk.extend(pcm.take(CHUNK as usize).flatten());
                if from + size <= KEPT {
                    self.start.extend_from_slice(&self.chunk);
                } else {
                    self.start = Vec::new();
                }
            }
            self.sent += self.chunk.len() as u64 / 4;
            (self.taken, self.took) = (0, Instant::now());
        }
        Ok(())
    }

    /// The speaker came for the stream once more: it gets it from the start while that's
    /// kept, and from here on otherwise.
    fn again(&mut self) {
        if self.start.len() < 4 * self.sent as usize {
            self.start = Vec::new();
        }
        *self = Self { begun: self.begun, start: std::mem::take(&mut self.start), ..Self::new() };
    }

    /// Playing on after being paused for `paused`: what's ahead of it is as far ahead still.
    fn put_off(&mut self, paused: Duration) {
        self.started += paused;
        self.took = Instant::now();
    }
}

enum Ctl {
    Flush,
    WaitForTrack,
    TrackReady,
    Pause,
    Resume,
    Volume(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Playing,
    Paused,
    /// Silent till the next song's ready.
    Waiting,
}

/// What the speaker's to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Want {
    mode: Mode,
    /// What it has isn't to be heard any more: it starts over once it plays.
    stale: bool,
}

impl Want {
    /// Takes in `controls`; the last volume among them comes back.
    fn update(&mut self, controls: impl IntoIterator<Item = Ctl>) -> Option<f32> {
        let mut volume = None;
        for control in controls {
            match (control, self.mode) {
                (Ctl::Volume(v), _) => volume = Some(v),
                (Ctl::WaitForTrack, _) => *self = Self { mode: Mode::Waiting, stale: true },
                (Ctl::TrackReady, Mode::Waiting) | (Ctl::Resume, Mode::Paused) => self.mode = Mode::Playing,
                (Ctl::Pause, Mode::Playing) => self.mode = Mode::Paused,
                (Ctl::Flush, Mode::Playing | Mode::Paused) => self.stale = true,
                // Waiting, those are of the song that's gone.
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
    pauses: Arc<AtomicBool>,
}

impl Stream {
    /// Whether it pauses itself, keeping what it has.
    pub fn pauses(&self) -> bool {
        self.pauses.load(Ordering::Relaxed)
    }

    /// Starts the stream over, so what the speaker has buffered is dropped.
    pub fn flush(&self) {
        let _ = self.ctl.send(Ctl::Flush);
    }

    /// Silences the old track now. The next one starts a stream of its own.
    pub fn wait_for_track(&self) {
        let _ = self.ctl.send(Ctl::WaitForTrack);
    }

    pub fn track_ready(&self) {
        let _ = self.ctl.send(Ctl::TrackReady);
    }

    pub fn pause(&self) {
        let _ = self.ctl.send(Ctl::Pause);
    }

    pub fn resume(&self) {
        let _ = self.ctl.send(Ctl::Resume);
    }

    /// Sets the speaker's own volume, 0 to 1.
    pub fn set_volume(&self, v: f32) {
        let _ = self.ctl.send(Ctl::Volume(v));
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{self, AudioCmd, AudioHandle};
    use crate::destination::{Destination, Kind};
    use crate::stream::{self, Shared};
    use std::io::{Read, Write};
    use std::net::{Shutdown, TcpListener};

    /// How a made-up speaker behaves, where that isn't as it should.
    #[derive(Default)]
    struct Manners {
        /// Turns down being given a stream with these UPnP errors first.
        turns_down: Vec<u32>,
        /// Looks at the start of a stream and hangs up, then comes back for all of it.
        looks_first: bool,
        /// Doesn't know how to pause.
        only_stops: bool,
        /// Says it can pause, and then won't, which it says after so long.
        wont_pause: Option<Duration>,
        /// Takes the stream a little at a time.
        sips: bool,
    }

    /// A speaker good enough to be found and played on. As a Samsung monitor does, it knows
    /// SOAPACTION only in capitals, and asks about a stream before it answers being given it.
    struct Fake {
        at: Url,
        told: Receiver<String>,
        /// What it got each time it came for a stream, the WAV header included.
        heard: Arc<Mutex<Vec<Vec<u8>>>>,
        state: Arc<Mutex<&'static str>>,
        /// The URL it was last given.
        has: Arc<Mutex<String>>,
        /// Its connection to the stream, to hang up on.
        fetching: Arc<Mutex<Option<TcpStream>>>,
    }

    const DESCRIPTION: &str = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0"><device>
  <deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>
  <friendlyName>32&quot; TV &amp; Speakers</friendlyName>
  <UDN>uuid:0123ABCD-0000-1000-8000-0123456789AB</UDN>
  <serviceList>
    <service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>/control/volume</controlURL><SCPDURL>/volume.xml</SCPDURL></service>
    <service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>/control/play?of=1</controlURL><SCPDURL>/play.xml</SCPDURL></service>
  </serviceList>
</device></root>"#;
    const CAN_PAUSE: &str = r#"<scpd xmlns="urn:schemas-upnp-org:service-1-0"><actionList><action><name>Play</name></action><action><name>Pause</name></action></actionList></scpd>"#;
    const VOLUME: &str = r#"<scpd xmlns="urn:schemas-upnp-org:service-1-0"><serviceStateTable>
  <stateVariable><name>Brightness</name><allowedValueRange><maximum>7</maximum></allowedValueRange></stateVariable>
  <stateVariable><name>Volume</name><allowedValueRange><minimum>0</minimum><maximum>50</maximum></allowedValueRange></stateVariable>
</serviceStateTable></scpd>"#;

    /// A whole request read off `tcp`: its head and body.
    fn request(tcp: &mut TcpStream) -> (String, String) {
        let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
        loop {
            let text = String::from_utf8_lossy(&got).into_owned();
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let length = head.lines().find_map(|l| l.strip_prefix("CONTENT-LENGTH: ")).map_or(0, |n| n.parse().unwrap());
                if body.len() >= length {
                    return (head.to_owned(), body.to_owned());
                }
            }
            let n = tcp.read(&mut buf).unwrap();
            assert!(n > 0, "hung up mid-request: {text}");
            got.extend_from_slice(&buf[..n]);
        }
    }

    fn ask_for(how: &str, url: &Url) -> TcpStream {
        let mut tcp = TcpStream::connect(url.socket_addrs(|| None).unwrap()[0]).unwrap();
        tcp.write_all(format!("{how} {} HTTP/1.1\r\nHost: speaker\r\nConnection: close\r\n\r\n", url.path()).as_bytes()).unwrap();
        tcp
    }

    impl Fake {
        fn new(mut manners: Manners) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let at = Url::parse(&format!("http://{}/about.xml", listener.local_addr().unwrap())).unwrap();
            let (tell, told) = unbounded();
            let fake = Self { at, told, heard: Arc::default(), state: Arc::new(Mutex::new("NO_MEDIA_PRESENT")), has: Arc::default(), fetching: Arc::default() };
            let (heard, state, has, fetching) = (fake.heard.clone(), fake.state.clone(), fake.has.clone(), fake.fetching.clone());
            std::thread::spawn(move || {
                let mut given = None::<Url>;
                for tcp in listener.incoming() {
                    let mut tcp = tcp.unwrap();
                    let (head, body) = request(&mut tcp);
                    let mut reply = |status: &str, said: &str| {
                        let _ = tcp.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{said}", said.len()).as_bytes());
                    };
                    match head.split_whitespace().nth(1).unwrap() {
                        "/about.xml" => reply("200 OK", DESCRIPTION),
                        "/play.xml" => reply("200 OK", if manners.only_stops { "<scpd/>" } else { CAN_PAUSE }),
                        "/volume.xml" => reply("200 OK", VOLUME),
                        "/control/volume" | "/control/play?of=1" => {
                            let Some(action) = head.split("\r\nSOAPACTION: \"").nth(1).and_then(|r| r.split(['#', '"']).nth(1)) else {
                                reply("400 Bad Request", "");
                                continue;
                            };
                            let arg = |name: &str| body.split(&format!("<{name}>")).nth(1).and_then(|r| r.split("</").next()).unwrap_or_default().to_owned();
                            assert_eq!(arg("InstanceID"), "0");
                            let refuse = |code: u32| format!(r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><detail><UPnPError xmlns="urn:schemas-upnp-org:control-1-0"><errorCode>{code}</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>"#);
                            let mut out = String::new();
                            match action {
                                "GetTransportInfo" => out = format!("<CurrentTransportState>{}</CurrentTransportState>", state.lock().unwrap()),
                                "GetMediaInfo" => out = format!("<CurrentURI>{}</CurrentURI>", has.lock().unwrap()),
                                "GetVolume" => out = "<CurrentVolume>7</CurrentVolume>".into(),
                                "SetVolume" => _ = tell.send(format!("SetVolume {}", arg("DesiredVolume"))),
                                "SetAVTransportURI" if !manners.turns_down.is_empty() => {
                                    reply("500 Internal Server Error", &refuse(manners.turns_down.remove(0)));
                                    continue;
                                }
                                "SetAVTransportURI" => {
                                    let url = Url::parse(&arg("CurrentURI")).unwrap();
                                    // What it's told of the stream is XML in XML.
                                    assert!(arg("CurrentURIMetaData").starts_with("&lt;DIDL-Lite "), "{body}");
                                    let mut said = String::new();
                                    ask_for("HEAD", &url).read_to_string(&mut said).unwrap();
                                    assert!(said.starts_with("HTTP/1.1 200 OK\r\n"), "{said}");
                                    *has.lock().unwrap() = url.to_string();
                                    given = Some(url);
                                    *state.lock().unwrap() = "STOPPED";
                                    let _ = tell.send("Set".into());
                                }
                                "Play" => {
                                    *state.lock().unwrap() = "PLAYING";
                                    let _ = tell.send("Play".into());
                                    if let Some(url) = given.take() {
                                        let looks = if manners.looks_first { vec![true, false] } else { vec![false] };
                                        let (heard, fetching) = (heard.clone(), fetching.clone());
                                        std::thread::spawn(move || {
                                            for only_looks in looks {
                                                let mut tcp = ask_for("GET", &url);
                                                *fetching.lock().unwrap() = Some(tcp.try_clone().unwrap());
                                                let (mut got, mut buf) = (Vec::new(), vec![0u8; 65536]);
                                                let mut at = None;
                                                while let Ok(n @ 1..) = tcp.read(&mut buf) {
                                                    if manners.sips {
                                                        std::thread::sleep(Duration::from_millis(20));
                                                    }
                                                    got.extend_from_slice(&buf[..n]);
                                                    let Some(start) = got.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                                                    let mut heard = heard.lock().unwrap();
                                                    let at = *at.get_or_insert_with(|| {
                                                        heard.push(Vec::new());
                                                        heard.len() - 1
                                                    });
                                                    heard[at].extend_from_slice(&got.split_off(start + 4));
                                                    got = b"\r\n\r\n".to_vec();
                                                    if only_looks && heard[at].len() > 20_000 {
                                                        break;
                                                    }
                                                }
                                            }
                                        });
                                    }
                                }
                                "Pause" if let Some(after) = manners.wont_pause => {
                                    std::thread::sleep(after);
                                    reply("500 Internal Server Error", &refuse(701));
                                    continue;
                                }
                                "Pause" if !manners.only_stops => {
                                    *state.lock().unwrap() = "PAUSED_PLAYBACK";
                                    let _ = tell.send("Pause".into());
                                }
                                "Stop" => {
                                    *state.lock().unwrap() = "STOPPED";
                                    let _ = tell.send("Stop".into());
                                }
                                other => panic!("asked for {other}"),
                            }
                            reply("200 OK", &format!(r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:{action}Response xmlns:u="x">{out}</u:{action}Response></s:Body></s:Envelope>"#));
                        }
                        other => panic!("asked for {other}"),
                    }
                }
            });
            fake
        }

        fn found(&self) -> Speaker {
            look_at(&self.at).unwrap().unwrap()
        }

        /// It's told to do `all` of these next, and nothing else.
        fn expect(&self, all: &[&str]) {
            let said: Vec<String> = all.iter().map_while(|_| self.told.recv_timeout(Duration::from_secs(8)).ok()).collect();
            assert_eq!(said, all);
        }

        fn told_nothing_for(&self, ms: u64) {
            assert_eq!(self.told.recv_timeout(Duration::from_millis(ms)).ok(), None);
        }

        /// Waits till it has got `most` bytes, coming for a stream for the time `at` (from 0).
        fn hears(&self, at: usize, most: usize) -> Vec<u8> {
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                let heard = self.heard.lock().unwrap().get(at).cloned().unwrap_or_default();
                if heard.len() >= most {
                    return heard;
                }
                assert!(Instant::now() < until, "got {} bytes of {most}", heard.len());
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// Sound that counts its frames, from 1 to 30,000 over and over: how loud one is on the left
    /// says which it is, and on the right, in steps of 100, how many times it has started over.
    struct Counting(u32);

    impl Iterator for Counting {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            self.0 += 1;
            let (frame, right) = ((self.0 - 1) / 2, self.0.is_multiple_of(2));
            let level = if right { frame / 30_000 * 100 } else { frame % 30_000 + 1 };
            Some(level as f32 / f32::from(i16::MAX))
        }
    }

    impl rodio::Source for Counting {
        fn current_span_len(&self) -> Option<usize> {
            None
        }
        fn channels(&self) -> rodio::ChannelCount {
            std::num::NonZero::new(2).unwrap()
        }
        fn sample_rate(&self) -> rodio::SampleRate {
            std::num::NonZero::new(RATE).unwrap()
        }
        fn total_duration(&self) -> Option<Duration> {
            None
        }
    }

    /// The frames of a stream, by their number (one out at most, for rounding).
    fn frames(heard: &[u8]) -> Vec<i32> {
        heard[44..].as_chunks::<4>().0.iter().map(|f| i32::from(i16::from_le_bytes([f[0], f[1]]))).collect()
    }

    /// How many frames of the sound came before a stream's first (one out at most, for rounding).
    fn before(heard: &[u8]) -> i32 {
        let level = |at: usize| i32::from(i16::from_le_bytes([heard[at], heard[at + 1]]));
        (level(46) + 50) / 100 * 30_000 + level(44) - 1
    }

    /// The bytes of the header and of all that goes ahead at once.
    const AHEAD: usize = 44 + BURST.as_secs() as usize * RATE as usize * 4;

    fn playing(manners: Manners) -> (Fake, Stream) {
        let whole = usize::from(manners.looks_first);
        let fake = Fake::new(manners);
        let session = Session::connect(&fake.found()).unwrap();
        let stream = session.play(Counting(0), true, || panic!("lost")).unwrap();
        fake.expect(&["Set", "Play"]);
        fake.hears(whole, AHEAD);
        (fake, stream)
    }

    #[test]
    fn plays_on_a_speaker_and_lets_it_go() {
        let fake = Fake::new(Manners::default());
        let session = Session::connect(&fake.found()).unwrap();
        assert_eq!(session.volume(), Some(7.0 / 50.0));
        fake.expect(&["Set", "Play"]);
        let stream = session.play(Counting(0), true, || panic!("lost")).unwrap();
        // The next seconds at once, from the first sound on.
        let heard = fake.hears(0, AHEAD);
        assert_eq!(heard[..44], wav_header());
        assert!(frames(&heard).iter().zip(1..=30_000).all(|(f, n)| (f - n).abs() <= 1));

        stream.set_volume(0.3);
        fake.expect(&["SetVolume 15"]);

        // What it has is dropped for a new stream, which goes on from there. So is a chunk
        // that was taken up and hadn't gone out yet.
        stream.flush();
        fake.expect(&["Set", "Play"]);
        let old = fake.hears(0, AHEAD).len();
        let new = fake.hears(1, 10_000);
        let sent = (old - 44) as i32 / 4;
        let lost = before(&new) - sent;
        assert!((-1..=CHUNK as i32 + 1).contains(&lost), "{lost} lost after {sent}");

        drop(stream);
        fake.expect(&["Stop"]);
    }

    #[test]
    fn a_pause_holds_what_the_speaker_has() {
        let (fake, stream) = playing(Manners::default());
        assert!(stream.pauses());
        stream.pause();
        fake.expect(&["Pause"]);
        // What was on its way still arrives, and then nothing.
        std::thread::sleep(Duration::from_millis(200));
        let held = fake.hears(0, 0).len();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(fake.hears(0, 0).len(), held);
        stream.resume();
        fake.expect(&["Play"]);
        let more = fake.hears(0, held + 40_000);
        assert!(frames(&more).windows(2).all(|w| (1..=2).contains(&(w[1] - w[0])) || w[1] < 3), "nothing is missing");
        // It doesn't catch up on the time it was paused.
        std::thread::sleep(Duration::from_millis(100));
        let since = (fake.hears(0, 0).len() - held) as f32 / (RATE * 4) as f32;
        assert!(since < 0.7, "{since} s sent since");
        assert_eq!(fake.heard.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_seek_while_paused_starts_over_once_it_plays() {
        let (fake, stream) = playing(Manners::default());
        stream.pause();
        fake.expect(&["Pause"]);
        stream.flush();
        fake.told_nothing_for(300);
        stream.resume();
        fake.expect(&["Set", "Play"]);
        fake.hears(1, AHEAD);
    }

    #[test]
    fn one_that_wont_pause_plays_silence_instead() {
        let (fake, stream) = playing(Manners { wont_pause: Some(Duration::ZERO), ..Default::default() });
        assert!(stream.pauses());
        stream.pause();
        // What it held is dropped for a new stream, and the engine told it doesn't pause: it
        // goes back to what was last heard, as on any speaker that can't.
        fake.expect(&["Set", "Play"]);
        assert!(!stream.pauses());
    }

    #[test]
    fn one_that_wont_pause_goes_on_if_its_played_on_by_then() {
        let (fake, stream) = playing(Manners { wont_pause: Some(Duration::from_millis(400)), ..Default::default() });
        stream.pause();
        std::thread::sleep(Duration::from_millis(100));
        stream.resume();
        // It never stopped: a new stream would skip what it has.
        fake.told_nothing_for(1_000);
        assert!(!stream.pauses());
        let all = fake.hears(0, AHEAD + 40_000);
        assert!(frames(&all).windows(2).all(|w| (1..=2).contains(&(w[1] - w[0])) || w[1] < 3), "nothing is missing");
    }

    /// A song of a minute (16-bit mono WAV) that says how far in it is: it's louder by a
    /// hundredth of the most there is with every second.
    fn rising() -> Vec<u8> {
        let frames = 60 * RATE;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + 2 * frames).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(RATE.to_le_bytes());
        wav.extend((2 * RATE).to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend((2 * frames).to_le_bytes());
        wav.extend((0..frames).flat_map(|n| ((n as f32 / RATE as f32 * 327.67) as i16).to_le_bytes()));
        wav
    }

    impl Fake {
        /// Where in `rising` the last stream it came for starts, once there's a second of it
        /// (its first moments fade in).
        fn plays_from(&self) -> Option<f32> {
            let heard = self.heard.lock().unwrap().last()?.clone();
            let frame = *frames(heard.get(..44 + 4 * RATE as usize)?).last()?;
            Some(frame as f32 / 327.67 - 1.0)
        }
    }

    /// The engine playing `song` on `fake`, found on the network as `id`.
    fn engine_on(fake: &Fake, id: &str, song: Arc<Shared>) -> AudioHandle {
        let speaker = Speaker { id: id.into(), ..fake.found() };
        lock(&FOUND).insert(fake.at.clone(), Found { speaker: Some(speaker), heard: Instant::now() });
        let engine = audio::spawn(1.0, false, Destination::Remote { kind: Kind::Dlna, members: vec![id.into()] }, unbounded().0, || {});
        let decoder = stream::decoder(song.clone(), false).unwrap();
        engine.status.wanted_gen.store(1, Ordering::Relaxed);
        engine.send(AudioCmd::Start { generation: 1, decoder, shared: song, at: Duration::ZERO });
        fake.expect(&["Set", "Play"]);
        engine
    }

    /// Waits till the engine says it's `at` in the song, or past it.
    fn reaches(engine: &AudioHandle, at: Duration) {
        let until = Instant::now() + Duration::from_secs(20);
        while engine.status.position() < at {
            assert!(Instant::now() < until, "it's at {:?}, not {at:?}", engine.status.position());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Played on, the speaker gets the song from `from` on.
    fn plays_on_from(engine: &AudioHandle, fake: &Fake, from: Duration) {
        engine.send(AudioCmd::Resume);
        let until = Instant::now() + Duration::from_secs(10);
        while !fake.plays_from().is_some_and(|at| (at - from.as_secs_f32()).abs() < 0.2) {
            assert!(Instant::now() < until, "it plays on from {:?} s, not {from:?}", fake.plays_from());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The engine sends the music ahead. Paused, and played on once the speaker did what's in
    /// `meanwhile`, the song goes on from where it was heard, not from what was sent by then.
    fn plays_on_from_what_was_heard(manners: Manners, id: &str, meanwhile: &[&str]) {
        let fake = Fake::new(manners);
        let engine = engine_on(&fake, id, Shared::from_bytes(rising(), 60_000, None));
        reaches(&engine, Duration::from_secs(2));
        assert!(fake.plays_from().is_some_and(|at| at.abs() < 0.1), "{:?}", fake.plays_from());
        engine.send(AudioCmd::Pause);
        fake.expect(meanwhile);
        plays_on_from(&engine, &fake, engine.status.position());
    }

    #[test]
    fn a_song_paused_on_a_speaker_let_go_of_since_misses_nothing() {
        plays_on_from_what_was_heard(Manners::default(), "letgo", &["Pause", "Stop"]);
    }

    #[test]
    fn a_song_paused_on_a_speaker_that_wont_pause_misses_nothing() {
        plays_on_from_what_was_heard(Manners { wont_pause: Some(Duration::ZERO), ..Default::default() }, "wontpause", &["Set", "Play"]);
    }

    /// Sought in while paused, to where the download isn't yet: it goes on from there, also if
    /// the speaker loses what it held (before that, or while it's still to come).
    fn plays_on_from_where_its_sought_to(manners: Manners, id: &str, before: &[&str], meanwhile: &[&str]) {
        let (fake, wav, to) = (Fake::new(manners), rising(), Duration::from_secs(50));
        let song = Shared::new(wav.len() as u64, 60_000, None, false, false);
        let mut blocks: Vec<_> = song.split_for_test(&wav).into_iter().enumerate().collect();
        let to_come = blocks.split_off(blocks.len() / 2);
        blocks.into_iter().for_each(|(i, b)| song.put_for_test(i, b));
        let engine = engine_on(&fake, id, song.clone());
        reaches(&engine, Duration::from_secs(1));
        engine.send(AudioCmd::Pause);
        fake.expect(before);
        engine.send(AudioCmd::Seek(to));
        fake.expect(meanwhile);
        to_come.into_iter().for_each(|(i, b)| song.put_for_test(i, b));
        reaches(&engine, to);
        plays_on_from(&engine, &fake, to);
    }

    #[test]
    fn a_seek_while_paused_counts_on_a_speaker_let_go_of_since() {
        plays_on_from_where_its_sought_to(Manners::default(), "soughtletgo", &["Pause"], &["Stop"]);
    }

    #[test]
    fn a_seek_while_paused_counts_on_a_speaker_that_wont_pause() {
        plays_on_from_where_its_sought_to(Manners { wont_pause: Some(Duration::ZERO), ..Default::default() }, "soughtwontpause", &["Set", "Play"], &[]);
    }

    #[test]
    fn a_skip_is_silent_till_the_next_song_is_ready() {
        for (manners, silenced) in [(Manners::default(), "Pause"), (Manners { only_stops: true, ..Default::default() }, "Stop")] {
            let (fake, stream) = playing(manners);
            assert_eq!(stream.pauses(), silenced == "Pause");
            stream.wait_for_track();
            fake.expect(&[silenced]);
            // A seek or a pause meanwhile is of a song that's gone.
            stream.flush();
            stream.pause();
            stream.resume();
            fake.told_nothing_for(300);
            stream.track_ready();
            fake.expect(&["Set", "Play"]);
            fake.hears(1, AHEAD);
        }
    }

    #[test]
    fn picked_with_nothing_playing_it_waits_for_a_song() {
        let fake = Fake::new(Manners::default());
        let stream = Session::connect(&fake.found()).unwrap().play(Counting(0), false, || panic!("lost")).unwrap();
        fake.expect(&["Set", "Play"]);
        fake.told_nothing_for(500);
        assert_eq!(fake.hears(0, 44).len(), 44, "sound was sent with no song playing");
        // One soon after plays on the stream it already came for.
        stream.track_ready();
        assert_eq!(frames(&fake.hears(0, AHEAD))[0], 1);
        fake.told_nothing_for(100);
    }

    #[test]
    fn a_speaker_isnt_left_waiting_for_long() {
        let fake = Fake::new(Manners::default());
        let stream = Session::connect(&fake.found()).unwrap().play(Counting(0), false, || panic!("lost")).unwrap();
        fake.expect(&["Set", "Play"]);
        fake.told_nothing_for(HOLD.as_millis() as u64 - 500);
        fake.expect(&["Stop"]);
        stream.track_ready();
        fake.expect(&["Set", "Play"]);
        fake.hears(1, AHEAD);
    }

    #[test]
    fn a_speaker_that_looks_first_hears_it_from_the_start() {
        let (fake, _stream) = playing(Manners { looks_first: true, ..Default::default() });
        let all = fake.hears(1, AHEAD);
        assert_eq!(frames(&all)[0], 1);
        assert!(all.starts_with(&fake.hears(0, 20_000)[..20_000]));
        assert!(frames(&all).windows(2).all(|w| (1..=2).contains(&(w[1] - w[0])) || w[1] < 3), "nothing is missing");
    }

    #[test]
    fn a_speaker_that_takes_its_time_misses_nothing() {
        let (fake, _stream) = playing(Manners { sips: true, ..Default::default() });
        assert!(frames(&fake.hears(0, AHEAD)).windows(2).all(|w| (1..=2).contains(&(w[1] - w[0])) || w[1] < 3), "nothing is missing");
    }

    #[test]
    fn a_speaker_that_stops_by_itself_is_lost() {
        let go = |leaves: fn(&Fake)| {
            let fake = Fake::new(Manners::default());
            let (tell, lost) = unbounded();
            let _stream = Session::connect(&fake.found()).unwrap().play(Counting(0), true, move || tell.send(()).unwrap()).unwrap();
            fake.hears(0, AHEAD);
            // Long enough to have been asked whether it plays.
            std::thread::sleep(CHECK + Duration::from_millis(500));
            leaves(&fake);
            lost.recv_timeout(Duration::from_secs(10)).expect("not noticed");
            // Said once.
            assert!(lost.recv_timeout(Duration::from_millis(200)).is_err());
        };
        // From its own remote, or for something else to play.
        go(|fake| *fake.state.lock().unwrap() = "PAUSED_PLAYBACK");
        go(|fake| fake.fetching.lock().unwrap().take().unwrap().shutdown(Shutdown::Both).unwrap());
    }

    #[test]
    fn what_another_app_plays_there_goes_on() {
        let (fake, stream) = playing(Manners::default());
        *fake.has.lock().unwrap() = "http://10.0.0.7/film.mp4".into();
        drop(stream);
        fake.told_nothing_for(500);
    }

    #[test]
    fn a_speaker_still_playing_is_stopped_as_the_app_quits() {
        let ((fake, _stream), (other, old)) = (playing(Manners::default()), playing(Manners::default()));
        let is = |h: &Held, f: &Fake| Some(h.transport.addr) == address(&f.at);
        // One it was let go of before may play for something else by now.
        assert!(lock(&HELD).iter().any(|h| is(h, &other)));
        drop(old);
        other.expect(&["Stop"]);
        let until = Instant::now() + Duration::from_secs(5);
        while lock(&HELD).iter().any(|h| is(h, &other)) {
            assert!(Instant::now() < until, "still held");
            std::thread::sleep(Duration::from_millis(10));
        }
        let_go(|h| is(h, &fake) || is(h, &other));
        // Told by the time that's back: the app is gone next.
        assert_eq!(fake.told.try_recv(), Ok("Stop".to_owned()));
        other.told_nothing_for(200);
    }

    #[test]
    fn quitting_isnt_held_up_by_a_speaker_that_doesnt_answer() {
        let mute = TcpListener::bind("127.0.0.1:0").unwrap();
        let held = Held { transport: Service { urn: String::new(), addr: mute.local_addr().unwrap(), path: "/".into() }, at: String::new() };
        lock(&HELD).push(held.clone());
        let began = Instant::now();
        let_go(|h| *h == held);
        assert!((500..2_000).contains(&began.elapsed().as_millis()), "{:?}", began.elapsed());
    }

    #[test]
    fn why_it_couldnt_play_is_told_apart() {
        let why = |turns_down: Vec<u32>| Session::connect(&Fake::new(Manners { turns_down, ..Default::default() }).found()).err().map(|e| describe(&e));
        // Busy with what it was doing: it's asked again.
        assert_eq!(why(vec![701, 701]), None);
        // It couldn't get the stream from this computer.
        assert_eq!(why(vec![716]).as_deref(), Some(tr!("cast-unreachable")));
        assert_eq!(why(vec![718]).as_deref(), Some(tr!("dlna-refused")));
        // Off, or gone from the network.
        let mut gone = Fake::new(Manners::default()).found();
        gone.transport.addr = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        gone.volume = None;
        assert_eq!(Session::connect(&gone).err().map(|e| describe(&e)).as_deref(), Some(tr!("airplay-unreachable")));
    }

    #[test]
    fn the_last_thing_wanted_counts() {
        let from = |mode, stale, all: Vec<Ctl>| {
            let mut want = Want { mode, stale };
            let volume = want.update(all);
            (want.mode, want.stale, volume)
        };
        use Ctl::*;
        assert_eq!(from(Mode::Playing, false, vec![Volume(0.1), Pause, Resume, Volume(0.2)]), (Mode::Playing, false, Some(0.2)));
        assert_eq!(from(Mode::Playing, false, vec![Pause, Flush]), (Mode::Paused, true, None));
        assert_eq!(from(Mode::Playing, false, vec![Flush, Pause, Resume]), (Mode::Playing, true, None));
        assert_eq!(from(Mode::Paused, false, vec![WaitForTrack, Resume]), (Mode::Waiting, true, None));
        assert_eq!(from(Mode::Playing, false, vec![WaitForTrack, TrackReady]), (Mode::Playing, true, None));
        // A song that goes on from the one before needs nothing.
        assert_eq!(from(Mode::Playing, false, vec![TrackReady]), (Mode::Playing, false, None));
        // The stream it's waiting on hasn't been played on yet.
        assert_eq!(from(Mode::Waiting, false, vec![Flush, TrackReady]), (Mode::Playing, false, None));
    }

    #[test]
    fn a_speaker_is_read_from_what_it_says_of_itself() {
        let fake = Fake::new(Manners::default());
        let s = fake.found();
        assert_eq!((s.id.as_str(), s.name.as_str()), ("0123abcd0000100080000123456789ab", "32\" TV & Speakers"));
        let addr = fake.at.socket_addrs(|| None).unwrap()[0];
        assert_eq!(s.transport, Service { urn: "urn:schemas-upnp-org:service:AVTransport:1".into(), addr, path: "/control/play?of=1".into() });
        assert_eq!(s.volume, Some((Service { urn: "urn:schemas-upnp-org:service:RenderingControl:1".into(), addr, path: "/control/volume".into() }, 50)));
        assert!(s.pauses);
        assert!(!Fake::new(Manners { only_stops: true, ..Default::default() }).found().pauses);
    }

    #[test]
    fn a_player_inside_another_device_is_found_and_one_elsewhere_isnt() {
        let at = Url::parse("http://10.0.0.5:1400/xml/device.xml").unwrap();
        let player = |control: &str| {
            format!(
                "\u{feff}<root><device><friendlyName>Hub</friendlyName><UDN>uuid:HUB</UDN><serviceList><service><serviceType>urn:schemas-upnp-org:service:ContentDirectory:1</serviceType><controlURL>/c</controlURL></service></serviceList>\
                 <deviceList><device><friendlyName> Kitchen </friendlyName><UDN>uuid:PLAYER_1</UDN><serviceList><service><serviceType>urn:schemas-upnp-org:service:AVTransport:2</serviceType><controlURL>{control}</controlURL></service></serviceList></device></deviceList></device></root>\0"
            )
        };
        let found = |control: &str| described(&player(control), &at).map(|d| (d.id, d.name, d.transport.0.addr.to_string(), d.transport.0.path));
        let kitchen = |addr: &str, path: &str| Some(("player1".to_owned(), "Kitchen".to_owned(), addr.to_owned(), path.to_owned()));
        assert_eq!(found("play/control"), kitchen("10.0.0.5:1400", "/xml/play/control"));
        assert_eq!(found("http://10.0.0.5:9000/control"), kitchen("10.0.0.5:9000", "/control"));
        // Told to ask somewhere else, it's left alone.
        assert_eq!(found("http://10.0.0.9:1400/control"), None);
        assert_eq!(found("http://example.com/control"), None);
        assert!(described("<root><device><serviceList/></device></root>", &at).is_none());
        // Sonos answers the search as well, and wants handling of its own.
        let sonos = player("play/control").replacen("<device>", "<device><deviceType>urn:schemas-upnp-org:device:ZonePlayer:1</deviceType>", 1);
        assert!(described(&sonos, &at).is_none());
        assert!(described("not XML", &at).is_none());
    }

    /// Anything on the network can answer the search. What would take the XML reader's stack,
    /// which ends the app, is refused before it sees it.
    #[test]
    fn an_answer_made_to_choke_on_is_refused() {
        let at = Url::parse("http://10.0.0.5/about.xml").unwrap();
        let deep = format!("{}{}", "<a>".repeat(60_000), "</a>".repeat(60_000));
        assert!(deep.len() < MAX_ANSWER, "it's read");
        let read = move || {
            assert!(described(&deep, &at).is_none());
            assert!(!can(&deep, "Pause"));
            assert_eq!(most(&deep, "Volume"), None);
            assert_eq!(value(&deep, "CurrentVolume"), None);
        };
        std::thread::Builder::new().stack_size(256 * 1024).spawn(read).unwrap().join().unwrap();
    }

    #[test]
    fn a_search_is_answered_from_the_speakers_own_address() {
        let said = |st: &str, location: &str| format!("HTTP/1.1 200 OK\r\nCache-Control: max-age=1800\r\nlocation: {location}\r\nSt: {st}\r\nUSN: uuid:1\r\n\r\n").into_bytes();
        let tv = IpAddr::from([10, 0, 0, 5]);
        let player = "urn:schemas-upnp-org:device:MediaRenderer:1";
        assert_eq!(located(&said(player, "http://10.0.0.5:9197/dmr"), tv).unwrap().as_str(), "http://10.0.0.5:9197/dmr");
        assert_eq!(located(&said(player, "http://10.0.0.6:9197/dmr"), tv), None);
        assert_eq!(located(&said(player, "http://example.com/dmr"), tv), None);
        assert_eq!(located(&said(player, "https://10.0.0.5/dmr"), tv), None);
        assert_eq!(located(&said("urn:schemas-upnp-org:device:MediaServer:1", "http://10.0.0.5:9197/dmr"), tv), None);
        // Another device looking, not one answering.
        assert_eq!(located(b"M-SEARCH * HTTP/1.1\r\nST: ssdp:all\r\n\r\n", tv), None);
        assert_eq!(located(&[0xff, 0xfe, 0], tv), None);
    }

    #[test]
    fn an_answer_is_read_once_all_of_it_is_here() {
        let whole = b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello";
        assert_eq!(answer(whole, false), Some((200, "hello".into())));
        for cut in 0..whole.len() {
            assert_eq!(answer(&whole[..cut], false), None, "{cut}");
        }
        let chunked = b"HTTP/1.1 500 Internal Server Error\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nhell\r\n1;x=y\r\no\r\n0\r\n\r\n";
        assert_eq!(answer(chunked, false), Some((500, "hello".into())));
        assert_eq!(answer(&chunked[..chunked.len() - 9], false), None);
        // With no length given, it ends as the speaker hangs up.
        let open = b"HTTP/1.0 200 OK\r\n\r\nhello";
        assert_eq!(answer(open, false), None);
        assert_eq!(answer(open, true), Some((200, "hello".into())));
        // Lengths past what's there, or past reason.
        assert_eq!(answer(b"HTTP/1.1 200 OK\r\nContent-Length: 18446744073709551615\r\n\r\nhello", true), None);
        assert_eq!(answer(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nhello", true), None);
        assert_eq!(answer(b"nonsense\r\n\r\n", true), None);
    }

    /// Dev check against a real speaker: YTM_DLNA=<name> cargo test dlna_tone -- --ignored
    /// plays a quiet 440 Hz tone there, through a pause, a seek and a skip. An address it
    /// describes itself at does too, for one that isn't found.
    #[test]
    #[ignore]
    fn dlna_tone() {
        let _ = env_logger::builder().is_test(true).filter_module("ytm_rs", log::LevelFilter::Trace).try_init();
        let want = std::env::var("YTM_DLNA").expect("YTM_DLNA=<speaker name>");
        let speaker = if let Ok(at) = Url::parse(&want) {
            look_at(&at).unwrap().expect("not a speaker")
        } else {
            set_allowed(true);
            discover();
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                if let Some(s) = speakers().into_iter().find(|s| s.name.eq_ignore_ascii_case(&want)) {
                    break s;
                }
                assert!(Instant::now() < deadline, "no speaker named {want:?}; found {:?}", speakers());
                std::thread::sleep(Duration::from_millis(200));
            }
        };
        let began = Instant::now();
        let transport = speaker.transport.clone();
        // What it says it does, which it's to come to within a few seconds.
        let says = |state: &str, why: &str| {
            let asked = Instant::now();
            loop {
                let said = transport.call("GetTransportInfo", &[], TIMEOUT, &mut || true).unwrap();
                let now = value(&said, "CurrentTransportState").unwrap();
                if now == state {
                    return println!("{:6.2} s: {state} {:.2} s after {why}", began.elapsed().as_secs_f32(), asked.elapsed().as_secs_f32());
                }
                assert!(asked.elapsed() < Duration::from_secs(8), "{now}, not {state}, after {why}");
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        let session = Session::connect(&speaker).unwrap_or_else(|e| panic!("{e:#}"));
        println!("{:6.2} s: connected to {:?}, volume {:?}, pauses: {}", began.elapsed().as_secs_f32(), speaker.name, session.volume(), speaker.pauses);
        let tone = rodio::source::SineWave::new(440.0);
        let stream = session.play(rodio::Source::amplify(tone, 0.05), true, || panic!("speaker lost")).unwrap();
        says("PLAYING", "the start");
        std::thread::sleep(Duration::from_secs(5));
        if stream.pauses() {
            stream.pause();
            says("PAUSED_PLAYBACK", "a pause");
            std::thread::sleep(Duration::from_secs(2));
            assert!(stream.pauses(), "it wouldn't pause");
            stream.resume();
            says("PLAYING", "playing on");
            std::thread::sleep(Duration::from_secs(4));
        }
        stream.flush();
        std::thread::sleep(Duration::from_secs(1));
        says("PLAYING", "a seek (and 1 s)");
        std::thread::sleep(Duration::from_secs(4));
        stream.wait_for_track();
        std::thread::sleep(Duration::from_secs(1));
        stream.track_ready();
        says("PLAYING", "a skip");
        std::thread::sleep(Duration::from_secs(4));
        drop(stream);
        // The goodbye goes on after the drop.
        says("STOPPED", "being let go");
    }
}
