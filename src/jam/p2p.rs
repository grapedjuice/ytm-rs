//! Listening together without the relay: the host's app runs the room itself and guests
//! reach it directly over iroh (QUIC with hole punching, iroh's public relays when no
//! direct path opens). The room speaks the relay's protocol (`server/src/lib.rs`), so
//! `Conn` talks to it exactly as it talks to the relay; only how frames travel changes.
//!
//! Guests join with a ticket: the host's key and its relay, about 50 characters, so no
//! lookup service is needed.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, SecretKey, TransportAddr,
    endpoint::{Connection, RecvStream, SendStream, default_relay_mode, presets},
};
use serde_json::{Map, Value, json};
use tokio::sync::{mpsc, oneshot};

use super::{Link, is_video_id, youtube_image};

/// Bumped when the frames change; peers with another one don't connect at all.
const ALPN: &[u8] = b"ytm-rs/jam/1";
/// Tells a ticket apart from a room code, and says what it is.
pub const TICKET_PREFIX: &str = "ytmrs.jam.";

// As the relay has them.
const MAX_MEMBERS: usize = 16;
const MAX_FRAME: usize = 256 * 1024;
const BURST: f64 = 20.0;
const RATE_PER_SEC: f64 = 5.0;

/// What a removed guest is told (their app says it in its own words).
const REMOVED: &str = "The host removed you from the jam";

/// How long a guest waits for the host before calling it a dropped connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// How long the host waits for a relay before handing out a ticket with IPs only.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------- tickets
//
// A ticket is bytes in base64url: a version, the host's 32-byte key, then where to reach
// it, each entry a kind and its bytes:
//   1, index           one of iroh's public relays (`N0_RELAYS`)
//   2, length, URL     another relay
//   4, IPv4, port  /  6, IPv6, port
// With a relay the IP addresses stay out: the guest reaches the host through the relay,
// and the two find a direct path from there. That keeps a ticket short, and nobody's IP
// address in it. Without one (no relay reached) the host's addresses go in instead.

const TICKET_VERSION: u8 = 1;
/// iroh's public relays (`iroh::defaults::prod`), numbered as tickets name them: only
/// ever add to the end.
const N0_RELAYS: [&str; 4] = ["use1-1", "usw1-1", "euc1-1", "aps1-1"];
const N0_RELAY_DOMAIN: &str = ".relay.n0.iroh.link";

fn n0_relay(url: &iroh::RelayUrl) -> Option<u8> {
    let name = url.host_str()?.trim_end_matches('.').strip_suffix(N0_RELAY_DOMAIN)?;
    N0_RELAYS.iter().position(|r| *r == name).and_then(|i| u8::try_from(i).ok())
}

pub fn make_ticket(addr: &EndpointAddr) -> String {
    let mut b = vec![TICKET_VERSION];
    b.extend_from_slice(addr.id.as_bytes());
    let mut relays = 0;
    for url in addr.relay_urls() {
        if let Some(i) = n0_relay(url) {
            b.extend([1, i]);
        } else if let Ok(n) = u8::try_from(url.as_str().len()) {
            b.extend([2, n]);
            b.extend_from_slice(url.as_str().as_bytes());
        } else {
            continue;
        }
        relays += 1;
    }
    if relays == 0 {
        for ip in addr.ip_addrs() {
            match ip {
                SocketAddr::V4(a) => {
                    b.push(4);
                    b.extend(a.ip().octets());
                }
                SocketAddr::V6(a) => {
                    b.push(6);
                    b.extend(a.ip().octets());
                }
            }
            b.extend(ip.port().to_be_bytes());
        }
    }
    format!("{TICKET_PREFIX}{}", data_encoding::BASE64URL_NOPAD.encode(&b))
}

pub fn read_ticket(ticket: &str) -> Option<EndpointAddr> {
    let body = ticket.trim().strip_prefix(TICKET_PREFIX)?;
    let bytes = data_encoding::BASE64URL_NOPAD.decode(body.as_bytes()).ok()?;
    let (&TICKET_VERSION, rest) = bytes.split_first()? else { return None };
    let key: &[u8; 32] = rest.get(..32)?.try_into().ok()?;
    let mut addr = EndpointAddr::new(EndpointId::from_bytes(key).ok()?);
    let mut rest = &rest[32..];
    while let Some((&kind, tail)) = rest.split_first() {
        let port = |at: usize| Some(u16::from_be_bytes(tail.get(at..at + 2)?.try_into().ok()?));
        let (entry, used) = match kind {
            1 => {
                let name = N0_RELAYS.get(usize::from(*tail.first()?))?;
                (TransportAddr::Relay(format!("https://{name}{N0_RELAY_DOMAIN}./").parse().ok()?), 1)
            }
            2 => {
                let n = usize::from(*tail.first()?);
                let url = std::str::from_utf8(tail.get(1..1 + n)?).ok()?;
                (TransportAddr::Relay(url.parse().ok()?), 1 + n)
            }
            4 => {
                let ip: [u8; 4] = tail.get(..4)?.try_into().ok()?;
                (TransportAddr::Ip(SocketAddr::from((ip, port(4)?))), 6)
            }
            6 => {
                let ip: [u8; 16] = tail.get(..16)?.try_into().ok()?;
                (TransportAddr::Ip(SocketAddr::from((ip, port(16)?))), 18)
            }
            _ => return None,
        };
        addr.addrs.insert(entry);
        rest = &tail[used..];
    }
    // A key alone leads nowhere without a lookup service.
    (!addr.addrs.is_empty()).then_some(addr)
}

pub fn is_ticket(code: &str) -> bool {
    read_ticket(code).is_some()
}

// ---------------------------------------------------------------- endpoints

/// No lookup service: guests have the host's addresses from the ticket.
async fn endpoint(key: SecretKey) -> Result<Endpoint> {
    Ok(Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .relay_mode(default_relay_mode())
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await?)
}

/// A guest keeps one key while the app runs, so a host that removed it knows it again.
fn guest_key() -> SecretKey {
    static KEY: OnceLock<SecretKey> = OnceLock::new();
    KEY.get_or_init(SecretKey::generate).clone()
}

/// A room running in this app, open to guests.
pub struct Hosted {
    ep: Endpoint,
    pub ticket: String,
    room: mpsc::UnboundedSender<RoomMsg>,
}

impl Hosted {
    /// Opens the room and starts taking guests.
    pub async fn open() -> Result<Hosted> {
        let ep = endpoint(SecretKey::generate()).await?;
        // A ticket with the relay in it reaches us from anywhere; without it, only by IP.
        if tokio::time::timeout(ONLINE_TIMEOUT, ep.online()).await.is_err() {
            log::warn!("jam: no relay reached, the ticket has IP addresses only");
        }
        let ticket = make_ticket(&ep.addr());
        let (room, inbox) = mpsc::unbounded_channel();
        tokio::spawn(Room::default().run(inbox));
        tokio::spawn(accept(ep.clone(), room.clone()));
        Ok(Hosted { ep, ticket, room })
    }

    /// The host's own way in, in-process.
    pub async fn join(&self, name: &str) -> Link {
        join_room(&self.room, name.to_owned(), None).await
    }

    pub async fn close(self) {
        // The room has just told everyone it ended: let that reach them before the
        // connections go, or guests would take it for a dropped connection and retry.
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.ep.close().await;
    }
}

/// A guest's side: one endpoint for every (re)connection to the host.
pub struct Guest {
    ep: Endpoint,
}

impl Guest {
    pub async fn new() -> Result<Guest> {
        Ok(Guest { ep: endpoint(guest_key()).await? })
    }

    pub async fn connect(&self, ticket: &str, name: &str) -> Result<Link> {
        let addr = read_ticket(ticket).context("not a ticket")?;
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.ep.connect(addr, ALPN))
            .await
            .context("timed out")??;
        let (mut send, recv) = conn.open_bi().await?;
        // The stream reaches the host with its first frame: say who we are.
        let hello = json!({ "t": "hello", "name": name, "v": 1 }).to_string();
        anyhow::ensure!(write_frame(&mut send, &hello).await, "the host closed the connection");
        Ok(bridge(conn, send, recv))
    }

    pub async fn close(self) {
        self.ep.close().await;
    }
}

// ---------------------------------------------------------------- frames over QUIC

/// A frame: its length (4 bytes, big endian), then that much UTF-8.
async fn read_frame(recv: &mut RecvStream) -> Option<String> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await.ok()?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        return None;
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await.ok()?;
    String::from_utf8(buf).ok()
}

async fn write_frame(send: &mut SendStream, text: &str) -> bool {
    let Ok(len) = u32::try_from(text.len()) else { return false };
    send.write_all(&len.to_be_bytes()).await.is_ok() && send.write_all(text.as_bytes()).await.is_ok()
}

/// A QUIC stream as a `Link`. The connection stays open while either half runs.
fn bridge(conn: Connection, mut send: SendStream, mut recv: RecvStream) -> Link {
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let (in_tx, in_rx) = mpsc::unbounded_channel();
    tokio::spawn(log_paths(conn.clone()));
    let writer_conn = conn.clone();
    tokio::spawn(async move {
        while let Some(text) = out_rx.recv().await {
            if !write_frame(&mut send, &text).await {
                break;
            }
        }
        // Our side is done: let the last frames arrive before the connection goes.
        let _ = send.finish();
        let _ = tokio::time::timeout(Duration::from_secs(2), writer_conn.closed()).await;
        writer_conn.close(0u32.into(), b"bye");
    });
    tokio::spawn(async move {
        while let Some(text) = read_frame(&mut recv).await {
            if in_tx.send(text).is_err() {
                break;
            }
        }
        drop(conn);
    });
    Link { tx: out_tx, rx: in_rx }
}

/// Says in the log whether a connection went direct or stays on a relay.
async fn log_paths(conn: Connection) {
    use futures_util::StreamExt;
    let mut paths = conn.paths_stream();
    let mut last = None;
    while let Some(list) = paths.next().await {
        let Some(p) = list.iter().find(|p| p.is_selected()) else { continue };
        let direct = p.is_ip();
        if last != Some(direct) {
            log::info!("jam: {} ({} ms)", if direct { "direct connection" } else { "through a relay" }, p.rtt().as_millis());
            last = Some(direct);
        }
    }
}

/// Takes guests until the endpoint closes.
async fn accept(ep: Endpoint, room: mpsc::UnboundedSender<RoomMsg>) {
    while let Some(incoming) = ep.accept().await {
        let room = room.clone();
        tokio::spawn(async move {
            if let Err(e) = serve(incoming, room).await {
                log::info!("jam: a guest couldn't join: {e:#}");
            }
        });
    }
}

/// One guest: read its hello, put it in the room, then pass frames both ways.
async fn serve(incoming: iroh::endpoint::Incoming, room: mpsc::UnboundedSender<RoomMsg>) -> Result<()> {
    let conn = incoming.await?;
    let (send, mut recv) = tokio::time::timeout(CONNECT_TIMEOUT, conn.accept_bi()).await??;
    let hello = tokio::time::timeout(CONNECT_TIMEOUT, read_frame(&mut recv)).await?.context("no hello")?;
    let hello: Value = serde_json::from_str(&hello)?;
    anyhow::ensure!(hello["t"] == "hello" && hello["v"] == 1, "expected hello v1");
    let name = hello["name"].as_str().unwrap_or_default().to_owned();

    let mut member = join_room(&room, name, Some(conn.remote_id())).await;
    let mut wire = bridge(conn, send, recv);
    loop {
        tokio::select! {
            m = member.rx.recv() => match m {
                Some(text) => if wire.tx.send(text).is_err() { break },
                None => break,
            },
            w = wire.rx.recv() => match w {
                Some(text) => if member.tx.send(text).is_err() { break },
                None => break,
            },
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the room

enum RoomMsg {
    Join { name: String, peer: Option<EndpointId>, tx: mpsc::UnboundedSender<String>, reply: oneshot::Sender<Option<u64>> },
    Frame { key: u64, text: String },
    Gone { key: u64 },
}

/// Joins the room as `name` (`peer`: the guest's key; none for the host). Refused, the
/// link gets the error frame and then ends.
async fn join_room(room: &mpsc::UnboundedSender<RoomMsg>, name: String, peer: Option<EndpointId>) -> Link {
    let (to_member, rx) = mpsc::unbounded_channel();
    let (tx, mut from_member) = mpsc::unbounded_channel::<String>();
    let (reply, admitted) = oneshot::channel();
    if room.send(RoomMsg::Join { name, peer, tx: to_member, reply }).is_ok()
        && let Ok(Some(key)) = admitted.await
    {
        let room = room.clone();
        tokio::spawn(async move {
            while let Some(text) = from_member.recv().await {
                if room.send(RoomMsg::Frame { key, text }).is_err() {
                    return;
                }
            }
            let _ = room.send(RoomMsg::Gone { key });
        });
    }
    Link { tx, rx }
}

struct Member {
    /// Internal handle.
    key: u64,
    /// What other members see.
    id: String,
    name: String,
    peer: Option<EndpointId>,
    tokens: f64,
    last: Instant,
    tx: mpsc::UnboundedSender<String>,
}

/// The relay's room, in memory. The first to join (the app that opened it) hosts for the
/// whole room's life: the room lives in its app, so when it leaves the room ends.
#[derive(Default)]
struct Room {
    members: Vec<Member>,
    next_key: u64,
    host: String,
    control: bool,
    no_queue: bool,
    state: Option<Map<String, Value>>,
    tick: Option<Value>,
    ended: bool,
    /// Guests the host removed, kept out until the room ends.
    removed: HashSet<EndpointId>,
}

impl Room {
    async fn run(mut self, mut inbox: mpsc::UnboundedReceiver<RoomMsg>) {
        while let Some(msg) = inbox.recv().await {
            match msg {
                RoomMsg::Join { name, peer, tx, reply } => {
                    let _ = reply.send(self.join(name, peer, tx));
                }
                RoomMsg::Frame { key, text } => self.frame(key, &text),
                RoomMsg::Gone { key } => self.leave(key),
            }
        }
    }

    fn join(&mut self, name: String, peer: Option<EndpointId>, tx: mpsc::UnboundedSender<String>) -> Option<u64> {
        let refuse = |code: &str, msg: &str| {
            let _ = tx.send(json!({ "t": "error", "code": code, "msg": msg }).to_string());
            None
        };
        if self.ended {
            return refuse("not_found", "no such room");
        }
        if peer.is_some_and(|p| self.removed.contains(&p)) {
            return refuse("removed", REMOVED);
        }
        if self.members.len() >= MAX_MEMBERS {
            return refuse("full", "the room is full");
        }
        self.next_key += 1;
        let me = Member {
            key: self.next_key,
            id: uuid::Uuid::new_v4().simple().to_string()[..8].to_owned(),
            name: clean_name(&name),
            peer,
            tokens: BURST,
            last: Instant::now(),
            tx,
        };
        if self.members.is_empty() {
            self.host = me.id.clone();
        }
        let key = me.key;
        let welcome = json!({
            "t": "welcome", "you": me.id, "host": self.host, "control": self.control, "queue": !self.no_queue,
            "members": self.list_with(Some(&me)), "now": crate::unix_ms(),
            "state": self.state, "tick": self.tick,
        });
        let _ = me.tx.send(welcome.to_string());
        let update = json!({ "t": "members", "host": self.host, "members": self.list_with(Some(&me)) });
        self.broadcast(&update, None);
        self.members.push(me);
        Some(key)
    }

    fn frame(&mut self, key: u64, text: &str) {
        let Some(me) = self.members.iter_mut().find(|m| m.key == key) else { return };
        let now = Instant::now();
        me.tokens = (me.tokens + now.duration_since(me.last).as_secs_f64() * RATE_PER_SEC).min(BURST);
        me.last = now;
        if me.tokens < 1.0 {
            return self.error(key, "rate", "slow down");
        }
        me.tokens -= 1.0;
        let (id, name) = (me.id.clone(), me.name.clone());

        // The relay's runtime answers these keepalives.
        if text == "ping" {
            return self.send(key, "pong".into());
        }
        if text.len() > MAX_FRAME {
            return self.error(key, "bad", "frame too large");
        }
        let Ok(Value::Object(mut m)) = serde_json::from_str::<Value>(text) else {
            return self.error(key, "bad", "expected a JSON object");
        };
        let t = m.remove("t").and_then(|t| t.as_str().map(String::from)).unwrap_or_default();
        let is_host = self.host == id;
        if matches!(t.as_str(), "state" | "tick" | "control" | "end" | "remove") && !is_host {
            return self.error(key, "denied", "only the host can do that");
        }
        let now_ms = crate::unix_ms();
        match t.as_str() {
            "ping" => self.send(key, json!({ "t": "pong", "c": m.get("c"), "s": now_ms }).to_string()),
            "state" => {
                if !valid_state(&mut m) {
                    return self.error(key, "bad", "malformed state");
                }
                m.insert("ts".into(), now_ms.into());
                // A full state also resets the playhead late joiners see.
                self.tick = Some(json!({ "vid": m["vid"], "pos": m["pos"], "playing": m["playing"], "ts": now_ms }));
                self.state = Some(m.clone());
                m.insert("t".into(), "state".into());
                self.broadcast(&Value::Object(m), Some(key));
            }
            "tick" => {
                if !valid_tick(&m) {
                    return self.error(key, "bad", "malformed tick");
                }
                m.insert("ts".into(), now_ms.into());
                self.tick = Some(json!({ "vid": m["vid"], "pos": m["pos"], "playing": m["playing"], "ts": now_ms }));
                m.insert("t".into(), "tick".into());
                self.broadcast(&Value::Object(m), Some(key));
            }
            "control" => {
                let Some(on) = m.get("on").and_then(Value::as_bool) else {
                    return self.error(key, "bad", "control needs on: bool");
                };
                self.control = on;
                if let Some(queue) = m.get("queue").and_then(Value::as_bool) {
                    self.no_queue = !queue;
                }
                self.broadcast(&json!({ "t": "control", "on": on, "queue": !self.no_queue }), None);
            }
            "end" => self.end(),
            "remove" => match m.get("id").and_then(Value::as_str) {
                Some(id) => self.remove(id),
                None => self.error(key, "bad", "remove needs id"),
            },
            "req" => {
                let mut cmd = m.remove("cmd").unwrap_or(Value::Null);
                let Some(kind) = valid_cmd(&mut cmd) else {
                    return self.error(key, "bad", "malformed req");
                };
                let gated = matches!(kind, "toggle" | "skip" | "prev" | "seek" | "jump");
                if gated && !self.control && !is_host {
                    return self.error(key, "denied", "Only the host can control playback");
                }
                if !gated && self.no_queue && !is_host {
                    return self.error(key, "denied", "The host turned off adding songs");
                }
                let fwd = json!({ "t": "req", "from": id, "name": name, "cmd": cmd }).to_string();
                if let Some(host) = self.members.iter().find(|x| x.id == self.host) {
                    let _ = host.tx.send(fwd);
                }
            }
            "bye" => self.leave(key),
            _ => self.error(key, "bad", "unknown message type"),
        }
    }

    fn leave(&mut self, key: u64) {
        let Some(i) = self.members.iter().position(|m| m.key == key) else { return };
        let me = self.members.remove(i);
        if me.id == self.host {
            // The room was in the host's app: it goes with it.
            return self.end();
        }
        let update = json!({ "t": "members", "host": self.host, "members": self.list_with(None) });
        self.broadcast(&update, None);
    }

    /// The host takes a guest out of the room; it isn't let back in while the room lasts.
    fn remove(&mut self, id: &str) {
        if id == self.host {
            return;
        }
        let Some(i) = self.members.iter().position(|m| m.id == id) else { return };
        let gone = self.members.remove(i);
        if let Some(peer) = gone.peer {
            self.removed.insert(peer);
        }
        // Their link ends after this.
        let _ = gone.tx.send(json!({ "t": "error", "code": "removed", "msg": REMOVED }).to_string());
        let update = json!({ "t": "members", "host": self.host, "members": self.list_with(None) });
        self.broadcast(&update, None);
    }

    /// Everyone is told and let go; their links end.
    fn end(&mut self) {
        self.broadcast(&json!({ "t": "ended" }), None);
        self.members.clear();
        self.state = None;
        self.tick = None;
        self.ended = true;
    }

    fn list_with(&self, extra: Option<&Member>) -> Vec<Value> {
        self.members.iter().chain(extra).map(|m| json!({ "id": m.id, "name": m.name })).collect()
    }

    fn broadcast(&self, msg: &Value, skip: Option<u64>) {
        let text = msg.to_string();
        for m in self.members.iter().filter(|m| Some(m.key) != skip) {
            let _ = m.tx.send(text.clone());
        }
    }

    fn send(&self, key: u64, text: String) {
        if let Some(m) = self.members.iter().find(|m| m.key == key) {
            let _ = m.tx.send(text);
        }
    }

    fn error(&self, key: u64, code: &str, msg: &str) {
        self.send(key, json!({ "t": "error", "code": code, "msg": msg }).to_string());
    }
}

// ---------------------------------------------------------------- checks, as the relay has them

/// Trimmed, control characters stripped, at most 32 chars, "Guest" if empty.
fn clean_name(raw: &str) -> String {
    let name: String = raw.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(32).collect();
    match name.trim_end() {
        "" => "Guest".into(),
        n => n.into(),
    }
}

fn is_num(v: Option<&Value>) -> bool {
    v.is_some_and(Value::is_number)
}

fn valid_tick(m: &Map<String, Value>) -> bool {
    m.get("vid").and_then(Value::as_str).is_some_and(|v| v.is_empty() || is_video_id(v))
        && m.get("pos").and_then(Value::as_f64).is_some_and(|p| p.abs() <= 9_007_199_254_740_991.0)
        && m.get("playing").is_some_and(Value::is_boolean)
}

/// Every song in the queue is checked (see `clean_track`).
fn valid_state(m: &mut Map<String, Value>) -> bool {
    valid_tick(m)
        && m.get_mut("queue").and_then(Value::as_array_mut).is_some_and(|q| q.iter_mut().all(clean_track))
        && is_num(m.get("index"))
        && m.get("by").is_some_and(Value::is_object)
}

/// The command's kind, if it's well formed.
fn valid_cmd(cmd: &mut Value) -> Option<&str> {
    let ok = match cmd.get("k")?.as_str()? {
        "add" | "next" => cmd.get_mut("track").is_some_and(clean_track),
        "seek" => is_num(cmd.get("pos")),
        "jump" => is_num(cmd.get("index")),
        "toggle" | "skip" | "prev" => true,
        _ => false,
    };
    if ok { cmd.get("k")?.as_str() } else { None }
}

/// A song as members may pass it on: YouTube video IDs only, pictures only from
/// YouTube's own hosts over https.
fn clean_track(t: &mut Value) -> bool {
    let Some(t) = t.as_object_mut() else { return false };
    let id_ok = |v: &Value| v.as_str().is_some_and(is_video_id);
    if !t.get("id").is_some_and(id_ok) || t.get("stands_for").is_some_and(|v| !v.is_null() && !id_ok(v)) {
        return false;
    }
    if let Some(Value::Array(thumbs)) = t.get_mut("thumbs") {
        thumbs.retain(|th| th.get("url").and_then(Value::as_str).is_some_and(youtube_image));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(rx: &mut mpsc::UnboundedReceiver<String>) -> Vec<Value> {
        std::iter::from_fn(|| rx.try_recv().ok()).map(|t| serde_json::from_str(&t).unwrap_or(Value::String(t))).collect()
    }

    fn member(room: &mut Room, name: &str) -> (u64, mpsc::UnboundedReceiver<String>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (room.join(name.into(), None, tx).expect("admitted"), rx)
    }

    #[test]
    fn ticket_round_trip() {
        let id = iroh::SecretKey::from_bytes(&[7; 32]).public();
        let relay: iroh::RelayUrl = "https://euc1-1.relay.n0.iroh.link./".parse().unwrap();
        let addr = EndpointAddr::new(id).with_relay_url(relay.clone()).with_ip_addr("192.168.1.5:64107".parse().unwrap());
        let ticket = make_ticket(&addr);
        // One short word to paste: no spaces or quotes, and with a relay no IP addresses.
        assert!(ticket.len() <= 60, "{} characters", ticket.len());
        assert!(ticket.starts_with("ytmrs.jam."));
        assert!(ticket.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
        assert_eq!(read_ticket(&format!(" {ticket} ")), Some(EndpointAddr::new(id).with_relay_url(relay)));
        assert!(is_ticket(&ticket));

        // Another relay, by its address.
        let own = EndpointAddr::new(id).with_relay_url("https://relay.example.com/".parse().unwrap());
        assert_eq!(read_ticket(&make_ticket(&own)), Some(own));

        // No relay reached: the addresses go in.
        let ips = EndpointAddr::new(id)
            .with_ip_addr("192.168.1.5:64107".parse().unwrap())
            .with_ip_addr("[fe80::1]:5000".parse().unwrap());
        assert_eq!(read_ticket(&make_ticket(&ips)), Some(ips));

        assert!(!is_ticket("ABC234"));
        assert!(!is_ticket("ytmrs.jam.broken!"));
        assert!(!is_ticket(&ticket[..ticket.len() - 2]), "cut short");
        // A key with nowhere to reach it.
        assert!(!is_ticket(&make_ticket(&EndpointAddr::new(id))));
    }

    #[test]
    fn first_member_hosts_and_others_are_told() {
        let mut room = Room::default();
        let (_, mut host) = member(&mut room, "Semih");
        let w = &frames(&mut host)[0];
        assert_eq!(w["t"], "welcome");
        assert_eq!(w["you"], w["host"]);
        assert_eq!(w["queue"], true);

        let (_, mut guest) = member(&mut room, "  Selim\u{7}  ");
        let w = &frames(&mut guest)[0];
        assert_eq!(w["t"], "welcome");
        assert_ne!(w["you"], w["host"]);
        assert_eq!(w["members"][1]["name"], "Selim");
        let m = &frames(&mut host)[0];
        assert_eq!(m["t"], "members");
        assert_eq!(m["members"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn host_state_reaches_guests_and_late_joiners() {
        let mut room = Room::default();
        let (h, mut host) = member(&mut room, "h");
        let (_, mut guest) = member(&mut room, "g");
        frames(&mut host);
        frames(&mut guest);
        let state = json!({ "t": "state", "queue": [{ "id": "dQw4w9WgXcQ", "thumbs": [{ "url": "https://evil.example/x.jpg" }, { "url": "https://i.ytimg.com/a.jpg" }] }],
                            "index": 0, "by": {}, "vid": "dQw4w9WgXcQ", "pos": 1000, "playing": true });
        room.frame(h, &state.to_string());
        let got = &frames(&mut guest)[0];
        assert_eq!(got["t"], "state");
        assert!(got["ts"].is_u64());
        // Pictures from elsewhere are taken out.
        assert_eq!(got["queue"][0]["thumbs"].as_array().unwrap().len(), 1);
        assert!(frames(&mut host).is_empty(), "the sender doesn't get its own state back");

        let (_, mut late) = member(&mut room, "late");
        let w = &frames(&mut late)[0];
        assert_eq!(w["state"]["vid"], "dQw4w9WgXcQ");
        assert_eq!(w["tick"]["pos"], 1000);
    }

    #[test]
    fn guests_are_held_to_the_hosts_rules() {
        let mut room = Room::default();
        let (h, mut host) = member(&mut room, "h");
        let (g, mut guest) = member(&mut room, "g");
        frames(&mut host);
        frames(&mut guest);

        room.frame(g, r#"{"t":"tick","vid":"","pos":0,"playing":false}"#);
        assert_eq!(frames(&mut guest)[0]["code"], "denied");

        room.frame(g, r#"{"t":"req","cmd":{"k":"skip"}}"#);
        assert_eq!(frames(&mut guest)[0]["msg"], "Only the host can control playback");

        let add = r#"{"t":"req","cmd":{"k":"add","track":{"id":"dQw4w9WgXcQ"}}}"#;
        room.frame(g, add);
        let fwd = &frames(&mut host)[0];
        assert_eq!((fwd["t"].as_str(), fwd["name"].as_str(), fwd["cmd"]["k"].as_str()), (Some("req"), Some("g"), Some("add")));

        room.frame(h, r#"{"t":"control","on":true,"queue":false}"#);
        assert_eq!(frames(&mut guest)[0]["t"], "control");
        frames(&mut host);
        room.frame(g, add);
        assert_eq!(frames(&mut guest)[0]["msg"], "The host turned off adding songs");
        room.frame(g, r#"{"t":"req","cmd":{"k":"skip"}}"#);
        assert_eq!(frames(&mut host)[0]["cmd"]["k"], "skip");

        // Not a YouTube video: refused.
        room.frame(g, r#"{"t":"req","cmd":{"k":"next","track":{"id":"../../etc"}}}"#);
        assert_eq!(frames(&mut guest)[0]["code"], "bad");
    }

    #[test]
    fn keepalive_ping_and_clock() {
        let mut room = Room::default();
        let (h, mut host) = member(&mut room, "h");
        frames(&mut host);
        room.frame(h, "ping");
        assert_eq!(frames(&mut host), vec![Value::String("pong".into())]);
        room.frame(h, r#"{"t":"ping","c":5}"#);
        let p = &frames(&mut host)[0];
        assert_eq!((p["t"].as_str(), p["c"].as_i64()), (Some("pong"), Some(5)));
    }

    #[test]
    fn floods_are_slowed_down() {
        let mut room = Room::default();
        let (h, mut host) = member(&mut room, "h");
        frames(&mut host);
        for _ in 0..25 {
            room.frame(h, "ping");
        }
        let got = frames(&mut host);
        assert!(got.iter().any(|f| f["code"] == "rate"));
    }

    #[test]
    fn host_leaving_ends_the_room() {
        let mut room = Room::default();
        let (h, mut host) = member(&mut room, "h");
        let (g, mut guest) = member(&mut room, "g");
        let (_, mut other) = member(&mut room, "o");
        frames(&mut host);
        frames(&mut guest);
        frames(&mut other);

        room.leave(g);
        assert_eq!(frames(&mut other)[0]["members"].as_array().unwrap().len(), 2);
        frames(&mut host);

        room.frame(h, r#"{"t":"bye"}"#);
        assert_eq!(frames(&mut other)[0]["t"], "ended");
        let (tx, mut late) = mpsc::unbounded_channel();
        assert_eq!(room.join("late".into(), None, tx), None);
        assert_eq!(frames(&mut late)[0]["code"], "not_found");
    }

    #[test]
    fn a_full_room_says_so() {
        let mut room = Room::default();
        let mut keep = Vec::new();
        for i in 0..MAX_MEMBERS {
            keep.push(member(&mut room, &i.to_string()));
        }
        let (tx, mut rx) = mpsc::unbounded_channel();
        assert_eq!(room.join("17th".into(), None, tx), None);
        assert_eq!(frames(&mut rx)[0]["code"], "full");
    }

    #[test]
    fn the_host_can_remove_a_guest_for_good() {
        let mut room = Room::default();
        let (h, mut host) = member(&mut room, "h");
        let peer = iroh::SecretKey::from_bytes(&[9; 32]).public();
        let (tx, mut guest) = mpsc::unbounded_channel();
        let g = room.join("g".into(), Some(peer), tx).unwrap();
        let (o, mut other) = member(&mut room, "o");
        let gid = frames(&mut guest)[0]["you"].as_str().unwrap().to_owned();
        frames(&mut host);
        frames(&mut other);

        // Only the host may, and not itself.
        room.frame(o, &json!({ "t": "remove", "id": gid }).to_string());
        assert_eq!(frames(&mut other)[0]["code"], "denied");
        let hid = room.host.clone();
        room.frame(h, &json!({ "t": "remove", "id": hid }).to_string());
        assert!(frames(&mut host).is_empty());

        room.frame(h, &json!({ "t": "remove", "id": gid }).to_string());
        assert_eq!(frames(&mut guest)[0]["code"], "removed");
        assert!(guest.try_recv().is_err(), "nothing more, and the link ends");
        assert_eq!(frames(&mut other)[0]["members"].as_array().unwrap().len(), 2);
        room.frame(g, r#"{"t":"req","cmd":{"k":"skip"}}"#);
        assert!(frames(&mut host).iter().all(|f| f["t"] == "members"));

        // The same app trying again is turned away; others still get in.
        let (tx, mut again) = mpsc::unbounded_channel();
        assert_eq!(room.join("g".into(), Some(peer), tx), None);
        assert_eq!(frames(&mut again)[0]["code"], "removed");
        let other_peer = iroh::SecretKey::from_bytes(&[10; 32]).public();
        let (tx, _new) = mpsc::unbounded_channel();
        assert!(room.join("n".into(), Some(other_peer), tx).is_some());
    }

    /// Host and guest on this machine, over real QUIC (loopback, no relay needed).
    #[tokio::test]
    async fn guest_joins_over_iroh() {
        let hosted = Hosted::open().await.unwrap();
        let mut host = hosted.join("Semih").await;
        assert_eq!(serde_json::from_str::<Value>(&host.rx.recv().await.unwrap()).unwrap()["t"], "welcome");

        let guest = Guest::new().await.unwrap();
        let mut link = guest.connect(&hosted.ticket, "Selim").await.unwrap();
        let w: Value = serde_json::from_str(&link.rx.recv().await.unwrap()).unwrap();
        assert_eq!(w["t"], "welcome");
        assert_eq!(w["members"][1]["name"], "Selim");

        // A big state crosses in one frame.
        let queue: Vec<Value> = (0..2000).map(|_| json!({ "id": "dQw4w9WgXcQ", "title": "x".repeat(40) })).collect();
        let state = json!({ "t": "state", "queue": queue, "index": 0, "by": {}, "vid": "dQw4w9WgXcQ", "pos": 0, "playing": true });
        let _members = host.rx.recv().await.unwrap();
        host.tx.send(state.to_string()).unwrap();
        let got: Value = serde_json::from_str(&link.rx.recv().await.unwrap()).unwrap();
        assert_eq!(got["queue"].as_array().unwrap().len(), 2000);

        // The host ends it: the guest hears so and its link closes.
        host.tx.send(r#"{"t":"end"}"#.into()).unwrap();
        let ended: Value = serde_json::from_str(&link.rx.recv().await.unwrap()).unwrap();
        assert_eq!(ended["t"], "ended");
        assert!(tokio::time::timeout(Duration::from_secs(5), link.rx.recv()).await.unwrap().is_none());

        guest.close().await;
        hosted.close().await;
    }
}
