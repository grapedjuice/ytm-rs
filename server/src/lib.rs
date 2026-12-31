//! ytm-rs Jam relay. One Durable Object per room relays small JSON control
//! messages between a host and its guests; audio never passes through here.
//! See README.md for the protocol.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::cell::{Cell, RefCell};
use worker::*;

const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const MAX_MEMBERS: usize = 16;
const MAX_FRAME: usize = 256 * 1024;
const GRACE_MS: i64 = 5 * 60 * 1000;
const BURST: f64 = 20.0;
const RATE_PER_SEC: f64 = 5.0;
/// How often a room with people in it reports to Stats, so a room whose
/// object died without saying so drops out of the live counts.
const BEAT_MS: i64 = 10 * 60 * 1000;

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    if url.path() == "/" {
        return Response::ok("Aeri jam server");
    }
    if url.path() == "/stats" {
        return stats_stub(&env)?.fetch_with_str("https://stats/stats").await;
    }
    let Some(raw) = url.path().strip_prefix("/jam/") else {
        return Response::error("not found", 404);
    };
    let code = raw.to_ascii_uppercase();
    if code.len() != 6 || !code.bytes().all(|b| ALPHABET.contains(&b)) {
        return Response::error("bad room code", 400);
    }
    let upgrade = req.headers().get("Upgrade")?.unwrap_or_default();
    if !upgrade.eq_ignore_ascii_case("websocket") {
        return Response::error("expected a websocket upgrade", 426);
    }
    let stub = env.durable_object("ROOMS")?.id_from_name(&code)?.get_stub()?;
    stub.fetch_with_request(req).await
}

/// Room-wide settings, kept in storage under "meta".
#[derive(Serialize, Deserialize, Default)]
struct Meta {
    host: String,
    control: bool,
    /// Guests may not add songs (they may by default).
    #[serde(default)]
    no_queue: bool,
    /// Join counter, so "earliest joined" is unambiguous.
    seq: u32,
    #[serde(default)]
    empty_since: Option<f64>,
}

/// Per-socket data, kept in the socket attachment so it survives hibernation.
#[derive(Serialize, Deserialize)]
struct Member {
    id: String,
    name: String,
    joined: u32,
    // token bucket for rate limiting
    tokens: f64,
    last: f64,
    /// Set once we've processed this socket's departure.
    #[serde(default)]
    gone: bool,
    /// The host's latest playhead. Ticks arrive every few seconds, so they live
    /// here (attachments survive hibernation) instead of costing a storage write each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tick: Option<Value>,
    /// Video ID of the room's song this member couldn't find in their app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<String>,
}

#[durable_object]
pub struct Room {
    state: State,
    env: Env,
}

impl DurableObject for Room {
    fn new(state: State, env: Env) -> Self {
        // Keepalives are answered by the runtime without waking us up.
        if let Ok(pair) = WebSocketRequestResponsePair::new("ping", "pong") {
            state.set_websocket_auto_response(&pair);
        }
        Self { state, env }
    }

    async fn fetch(&self, req: Request) -> Result<Response> {
        let url = req.url()?;
        let param = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
        let create = param("create");
        let pair = WebSocketPair::new()?;
        if !matches!(create.as_deref(), Some("0" | "1")) || param("v").is_some_and(|v| v != "1") {
            return self.reject(pair, "bad", "expected create=0|1 and v=1");
        }

        let storage = self.state.storage();
        let now = now();
        let members = self.members(None);
        let mut meta = match storage.get::<Meta>("meta").await? {
            _ if create.as_deref() == Some("1") => {
                if !members.is_empty() {
                    return self.reject(pair, "taken", "that room code is in use");
                }
                // Nobody is here, so whatever an abandoned room left behind can go.
                storage.delete_all().await?;
                Meta::default()
            }
            Some(m) => {
                let expired = members.is_empty()
                    && m.empty_since.is_some_and(|t| now - t >= GRACE_MS as f64);
                if expired {
                    return self.reject(pair, "not_found", "no such room");
                }
                if members.len() >= MAX_MEMBERS {
                    return self.reject(pair, "full", "the room is full");
                }
                m
            }
            None => return self.reject(pair, "not_found", "no such room"),
        };

        meta.seq += 1;
        let me = Member {
            id: random_id(),
            name: clean_name(&param("name").unwrap_or_default()),
            joined: meta.seq,
            tokens: BURST,
            last: now,
            gone: false,
            tick: None,
            missing: None,
        };
        // First one in (or back into an emptied room) hosts.
        if members.is_empty() {
            meta.host = me.id.clone();
        }
        meta.empty_since = None;
        storage.put("meta", &meta).await?;
        storage.set_alarm(BEAT_MS).await?;

        let ws = pair.server;
        self.state.accept_web_socket(&ws);
        ws.serialize_attachment(&me)?;

        let mut list = member_list(&members);
        list.push(json!({ "id": me.id, "name": me.name }));
        let stored = |s: Option<String>| s.and_then(|s| serde_json::from_str::<Value>(&s).ok());
        // The newest tick any member holds; the one saved with the last state if none does.
        let latest = |m: &&(WebSocket, Member)| m.1.tick.as_ref().and_then(|t| t["ts"].as_u64());
        let tick = members.iter().max_by_key(latest).and_then(|(_, m)| m.tick.clone());
        send(&ws, &json!({
            "t": "welcome", "you": me.id, "host": meta.host, "control": meta.control, "queue": !meta.no_queue,
            "members": list, "now": now as u64,
            "state": stored(storage.get("state").await?),
            "tick": match tick {
                Some(t) => Some(t),
                None => stored(storage.get("tick").await?),
            },
        }));
        // The newcomer already has the list in its welcome.
        let update = json!({ "t": "members", "host": meta.host, "members": list });
        for (other, _) in &members {
            send(other, &update);
        }
        let ev = if create.as_deref() == Some("1") { "create" } else { "join" };
        self.report(ev, list.len()).await;
        Response::from_websocket(pair.client)
    }

    async fn websocket_message(&self, ws: WebSocket, msg: WebSocketIncomingMessage) -> Result<()> {
        let Some(mut me) = ws.deserialize_attachment::<Member>()? else { return Ok(()) };
        if me.gone {
            return Ok(());
        }
        let now = now();
        me.tokens = (me.tokens + (now - me.last) / 1000.0 * RATE_PER_SEC).min(BURST);
        me.last = now;
        let limited = me.tokens < 1.0;
        if !limited {
            me.tokens -= 1.0;
        }
        ws.serialize_attachment(&me)?;
        if limited {
            return error(&ws, "rate", "slow down");
        }

        let WebSocketIncomingMessage::String(text) = msg else {
            return error(&ws, "bad", "binary frames are not supported");
        };
        if text.len() > MAX_FRAME {
            return error(&ws, "bad", "frame too large");
        }
        let Ok(Value::Object(mut m)) = serde_json::from_str::<Value>(&text) else {
            return error(&ws, "bad", "expected a JSON object");
        };
        let t = m.remove("t").and_then(|t| t.as_str().map(String::from)).unwrap_or_default();

        let storage = self.state.storage();
        let Some(mut meta) = storage.get::<Meta>("meta").await? else { return Ok(()) };
        let is_host = meta.host == me.id;
        if matches!(t.as_str(), "state" | "tick" | "control" | "end") && !is_host {
            return error(&ws, "denied", "only the host can do that");
        }

        match t.as_str() {
            "ping" => send(&ws, &json!({ "t": "pong", "c": m.get("c"), "s": now as u64 })),
            "state" => {
                if !valid_state(&mut m) {
                    return error(&ws, "bad", "malformed state");
                }
                m.insert("ts".into(), (now as u64).into());
                // A full state also resets the playhead late joiners see.
                let tick = json!({ "vid": m["vid"], "pos": m["pos"], "playing": m["playing"], "ts": now as u64 });
                storage.put("state", serde_json::to_string(&m)?).await?;
                storage.put("tick", tick.to_string()).await?;
                me.tick = Some(tick);
                ws.serialize_attachment(&me)?;
                m.insert("t".into(), "state".into());
                self.broadcast(&Value::Object(m), Some(&ws));
            }
            "tick" => {
                if !valid_tick(&m) {
                    return error(&ws, "bad", "malformed tick");
                }
                m.insert("ts".into(), (now as u64).into());
                me.tick = Some(json!({ "vid": m["vid"], "pos": m["pos"], "playing": m["playing"], "ts": now as u64 }));
                ws.serialize_attachment(&me)?;
                m.insert("t".into(), "tick".into());
                self.broadcast(&Value::Object(m), Some(&ws));
            }
            "control" => {
                let Some(on) = m.get("on").and_then(Value::as_bool) else {
                    return error(&ws, "bad", "control needs on: bool");
                };
                meta.control = on;
                // Optional: older clients only send `on`.
                if let Some(queue) = m.get("queue").and_then(Value::as_bool) {
                    meta.no_queue = !queue;
                }
                storage.put("meta", &meta).await?;
                self.broadcast(&json!({ "t": "control", "on": on, "queue": !meta.no_queue }), None);
            }
            "end" => {
                storage.delete_alarm().await?;
                storage.delete_all().await?;
                for (other, mut member) in self.members(None) {
                    member.gone = true;
                    let _ = other.serialize_attachment(&member);
                    send(&other, &json!({ "t": "ended" }));
                    let _ = other.close(Some(1000), Some("ended"));
                }
                self.report("end", 0).await;
            }
            "req" => {
                let mut cmd = m.remove("cmd").unwrap_or(Value::Null);
                let Some(kind) = valid_cmd(&mut cmd) else {
                    return error(&ws, "bad", "malformed req");
                };
                let gated = matches!(kind, "toggle" | "skip" | "prev" | "seek" | "jump");
                if gated && !meta.control && !is_host {
                    return error(&ws, "denied", "Only the host can control playback");
                }
                if !gated && meta.no_queue && !is_host {
                    return error(&ws, "denied", "The host turned off adding songs");
                }
                let fwd = json!({ "t": "req", "from": me.id, "name": me.name, "cmd": cmd });
                if let Some((host, _)) = self.members(None).iter().find(|(_, x)| x.id == meta.host) {
                    send(host, &fwd);
                }
            }
            "status" => {
                let Some(missing) = parse_missing(m.get("missing")) else {
                    return error(&ws, "bad", "malformed status");
                };
                if me.missing != missing {
                    me.missing = missing;
                    ws.serialize_attachment(&me)?;
                    let list = member_list(&self.members(None));
                    self.broadcast(&json!({ "t": "members", "host": meta.host, "members": list }), None);
                }
            }
            "bye" => {
                self.leave(&ws).await?;
                let _ = ws.close(Some(1000), Some("bye"));
            }
            _ => return error(&ws, "bad", "unknown message type"),
        }
        Ok(())
    }

    async fn websocket_close(&self, ws: WebSocket, _code: usize, _reason: String, _clean: bool) -> Result<()> {
        self.leave(&ws).await?;
        // Complete the close handshake; harmless if the runtime already did.
        let _ = ws.close(Some(1000), Some("bye"));
        Ok(())
    }

    async fn websocket_error(&self, ws: WebSocket, _error: Error) -> Result<()> {
        self.leave(&ws).await
    }

    async fn alarm(&self) -> Result<Response> {
        let members = self.members(None).len();
        if members > 0 {
            // Still going: the alarm is the heartbeat.
            self.report("beat", members).await;
            self.state.storage().set_alarm(BEAT_MS).await?;
        } else {
            // Nobody came back during the grace period: forget the room.
            self.state.storage().delete_all().await?;
        }
        Response::ok("ok")
    }
}

impl Room {
    /// Refuse a connection: accept it just long enough to say why, then close.
    /// Hibernation-accepted with no attachment, so it never counts as a member
    /// and the runtime cleans up quietly if the client drops mid-close.
    fn reject(&self, pair: WebSocketPair, code: &str, msg: &str) -> Result<Response> {
        let close_code = match code {
            "not_found" => 4004,
            "taken" => 4009,
            "full" => 4029,
            _ => 4000,
        };
        self.state.accept_web_socket(&pair.server);
        send(&pair.server, &json!({ "t": "error", "code": code, "msg": msg }));
        pair.server.close(Some(close_code), Some(code))?;
        Response::from_websocket(pair.client)
    }

    /// Live members in join order, optionally leaving one socket out.
    fn members(&self, skip: Option<&WebSocket>) -> Vec<(WebSocket, Member)> {
        let mut out: Vec<_> = self
            .state
            .get_websockets()
            .into_iter()
            .filter(|w| Some(w) != skip)
            .filter_map(|w| {
                let m = w.deserialize_attachment::<Member>().ok().flatten()?;
                (!m.gone).then_some((w, m))
            })
            .collect();
        out.sort_by_key(|(_, m)| m.joined);
        out
    }

    /// Tells Stats how many people this room has now, and logs the event for
    /// Workers Logs. Metrics are best effort: a failure never breaks the room.
    async fn report(&self, ev: &str, members: usize) {
        let Some(code) = self.state.id().name() else { return };
        console_log!("{}", json!({ "jam": ev, "room": code, "members": members }));
        let body = json!({ "code": code, "ev": ev, "members": members }).to_string();
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_body(Some(body.into()));
        let sent = async {
            let req = Request::new_with_init("https://stats/report", &init)?;
            stats_stub(&self.env)?.fetch_with_request(req).await
        };
        if let Err(e) = sent.await {
            console_error!("stats report failed: {e}");
        }
    }

    fn broadcast(&self, msg: &Value, skip: Option<&WebSocket>) {
        for (ws, _) in self.members(skip) {
            send(&ws, msg);
        }
    }

    /// Runs once per socket, whether it said bye, closed, or errored.
    async fn leave(&self, ws: &WebSocket) -> Result<()> {
        let Some(mut me) = ws.deserialize_attachment::<Member>()? else { return Ok(()) };
        if me.gone {
            return Ok(());
        }
        me.gone = true;
        let _ = ws.serialize_attachment(&me);

        let storage = self.state.storage();
        let Some(mut meta) = storage.get::<Meta>("meta").await? else { return Ok(()) };
        if let Some(tick) = &me.tick {
            // The playhead lives on the socket, so save it for whoever joins next.
            storage.put("tick", tick.to_string()).await?;
        }
        let rest = self.members(Some(ws));
        self.report("leave", rest.len()).await;
        if rest.is_empty() {
            meta.empty_since = Some(now());
            storage.put("meta", &meta).await?;
            storage.set_alarm(GRACE_MS).await?;
            return Ok(());
        }
        if meta.host == me.id {
            meta.host = rest[0].1.id.clone();
            storage.put("meta", &meta).await?;
        }
        let update = json!({ "t": "members", "host": meta.host, "members": member_list(&rest) });
        for (other, _) in &rest {
            send(other, &update);
        }
        Ok(())
    }
}

fn now() -> f64 {
    Date::now().as_millis() as f64
}

fn send(ws: &WebSocket, msg: &Value) {
    // A socket that's mid-close can refuse sends; that's fine.
    let _ = ws.send_with_str(msg.to_string());
}

fn error(ws: &WebSocket, code: &str, msg: &str) -> Result<()> {
    send(ws, &json!({ "t": "error", "code": code, "msg": msg }));
    Ok(())
}

fn member_list(members: &[(WebSocket, Member)]) -> Vec<Value> {
    members
        .iter()
        .map(|(_, m)| match &m.missing {
            Some(vid) => json!({ "id": m.id, "name": m.name, "missing": vid }),
            None => json!({ "id": m.id, "name": m.name }),
        })
        .collect()
}

fn random_id() -> String {
    (0..8)
        .map(|_| ALPHABET[(js_sys::Math::random() * ALPHABET.len() as f64) as usize] as char)
        .collect()
}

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
        // Within what a WebSocket attachment can hold (JS safe integers).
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

/// Returns the command kind if the command is well formed.
fn valid_cmd(cmd: &mut Value) -> Option<&str> {
    let ok = match cmd.get("k")?.as_str()? {
        "add" | "next" => cmd.get_mut("track").is_some_and(clean_track),
        "find" => clean_find(cmd),
        "seek" => is_num(cmd.get("pos")),
        "jump" => is_num(cmd.get("index")),
        "toggle" | "skip" | "prev" => true,
        _ => false,
    };
    if ok { cmd.get("k")?.as_str() } else { None }
}

fn clean_text(raw: &str, max: usize) -> String {
    raw.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(max).collect::<String>().trim_end().into()
}

/// A song request without a YouTube video ID: title, optional artists, optional duration (s),
/// and optional `next` / `now` flags.
fn clean_find(cmd: &mut Value) -> bool {
    let Some(obj) = cmd.as_object_mut() else { return false };
    let Some(title) = obj.get("title").and_then(Value::as_str).map(|s| clean_text(s, 200)).filter(|s| !s.is_empty()) else {
        return false;
    };
    obj.insert("title".into(), title.into());
    if let Some(v) = obj.get("artists").filter(|v| !v.is_null()) {
        let Some(arr) = v.as_array() else { return false };
        if !arr.iter().all(Value::is_string) {
            return false;
        }
        let cleaned: Vec<Value> = arr
            .iter()
            .filter_map(Value::as_str)
            .map(|s| clean_text(s, 200))
            .filter(|s| !s.is_empty())
            .take(20)
            .map(Value::from)
            .collect();
        obj.insert("artists".into(), Value::Array(cleaned));
    }
    if let Some(v) = obj.get("duration").filter(|v| !v.is_null()) {
        let Some(d) = v.as_u64() else { return false };
        obj.insert("duration".into(), d.min(86_400).into());
    }
    for flag in ["next", "now"] {
        if obj.get(flag).is_some_and(|v| !v.is_null() && !v.is_boolean()) {
            return false;
        }
    }
    true
}

/// `missing` in a `status` frame: absent or null clears it, a video ID sets it, anything else is bad.
fn parse_missing(v: Option<&Value>) -> Option<Option<String>> {
    match v {
        None | Some(Value::Null) => Some(None),
        Some(Value::String(s)) if is_video_id(s) => Some(Some(s.clone())),
        _ => None,
    }
}

/// A song as members may pass it on: its ID (and the one it stands for, if any) a YouTube
/// video ID, since clients put it in file names. Pictures from anywhere but YouTube's own
/// image hosts over https are taken out, as clients fetch them.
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

/// 11 letters, digits, `-` or `_`.
fn is_video_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// An https link to one of the hosts YouTube's pictures come from.
fn youtube_image(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let ours = |domain: &str| host == domain || host.strip_suffix(domain).is_some_and(|sub| sub.ends_with('.'));
    host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') && (ours("ytimg.com") || ours("googleusercontent.com") || ours("ggpht.com"))
}

fn stats_stub(env: &Env) -> Result<Stub> {
    env.durable_object("STATS")?.id_from_name("global")?.get_stub()
}

/// A room that hasn't reported in this long is presumed gone (rooms with
/// people in them report every BEAT_MS).
const STALE_MS: i64 = 25 * 60 * 1000;
/// How often Stats looks for stale rooms. A room can therefore linger in the
/// live counts for up to STALE_MS + SWEEP_MS (30 minutes) after it vanished.
const SWEEP_MS: i64 = 5 * 60 * 1000;
/// How long a `/stats` answer is reused, so polling dashboards cost nothing.
const STATS_CACHE_MS: i64 = 20 * 1000;

/// The live-room figures, kept as running values so no request has to scan
/// the `live` table. `largest` is `None` when it must be re-read from the table
/// (the biggest room just shrank or left).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Live {
    rooms: i64,
    listeners: i64,
    largest: Option<i64>,
}

impl Live {
    /// One room's row went from `prev` members (None: no row) to `new`.
    fn change(&mut self, prev: Option<i64>, new: Option<i64>) {
        self.rooms += new.is_some() as i64 - prev.is_some() as i64;
        self.listeners += new.unwrap_or(0) - prev.unwrap_or(0);
        if let Some(l) = self.largest {
            let shrank = prev == Some(l) && new.unwrap_or(0) < l;
            self.largest = if shrank { None } else { Some(l.max(new.unwrap_or(0))) };
        }
    }

    /// `rooms` stale rows holding `listeners` people in all were deleted.
    fn swept(&mut self, rooms: i64, listeners: i64) {
        if rooms > 0 {
            self.rooms -= rooms;
            self.listeners -= listeners;
            self.largest = None;
        }
    }
}

/// One object for the whole service: rooms report joins and leaves here, and
/// `GET /stats` reads it. Holds counts only, never room codes or names.
#[durable_object]
pub struct Stats {
    sql: SqlStorage,
    /// Rebuilt from the table with one scan when the object wakes up.
    live: RefCell<Option<Live>>,
    last_sweep: Cell<i64>,
    /// The last `/stats` answer and when it was made.
    cache: RefCell<Option<(i64, Value)>>,
}

#[derive(Deserialize)]
struct Report {
    code: String,
    ev: String,
    members: u32,
}

#[derive(Deserialize)]
struct Num {
    v: Option<f64>,
}

#[derive(Deserialize)]
struct Counts {
    rooms: f64,
    listeners: f64,
    largest: f64,
}

#[derive(Deserialize)]
struct Prev {
    started: f64,
    members: f64,
}

#[derive(Deserialize)]
struct Day {
    day: String,
    rooms: f64,
    joins: f64,
    peak_listeners: f64,
}

impl DurableObject for Stats {
    fn new(state: State, _env: Env) -> Self {
        let sql = state.storage().sql();
        for q in [
            "CREATE TABLE IF NOT EXISTS live (code TEXT PRIMARY KEY, members INTEGER NOT NULL, started INTEGER NOT NULL, seen INTEGER NOT NULL)",
            // Lets the stale sweep read only the stale rows. Safe to run on the existing table.
            "CREATE INDEX IF NOT EXISTS live_seen ON live (seen)",
            "CREATE TABLE IF NOT EXISTS counters (k TEXT PRIMARY KEY, v INTEGER NOT NULL)",
            "CREATE TABLE IF NOT EXISTS daily (day TEXT PRIMARY KEY, rooms INTEGER NOT NULL DEFAULT 0, joins INTEGER NOT NULL DEFAULT 0, peak_listeners INTEGER NOT NULL DEFAULT 0)",
        ] {
            if let Err(e) = sql.exec(q, None) {
                console_error!("stats schema: {e}");
            }
        }
        Self { sql, live: RefCell::new(None), last_sweep: Cell::new(0), cache: RefCell::new(None) }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let now = now() as i64;
        self.sweep(now)?;
        match req.path().as_str() {
            "/report" => {
                let r: Report = req.json().await?;
                self.record(&r, now)?;
                Response::ok("ok")
            }
            "/stats" => {
                let cached = self.cache.borrow().as_ref().filter(|(at, _)| now - at < STATS_CACHE_MS).map(|(_, v)| v.clone());
                let body = match cached {
                    Some(v) => v,
                    None => {
                        let v = self.snapshot(now)?;
                        *self.cache.borrow_mut() = Some((now, v.clone()));
                        v
                    }
                };
                let mut res = Response::from_json(&body)?;
                res.headers_mut().set("Cache-Control", "no-store")?;
                res.headers_mut().set("Access-Control-Allow-Origin", "*")?;
                Ok(res)
            }
            _ => Response::error("not found", 404),
        }
    }
}

impl Stats {
    fn record(&self, r: &Report, now: i64) -> Result<()> {
        let day = day_of(now);
        let code = r.code.as_str();
        let mut live = self.load()?;
        let prev: Option<Prev> = self.sql.exec("SELECT started, members FROM live WHERE code = ?", vec![code.into()])?.to_array()?.into_iter().next();
        let prev_members = prev.as_ref().map(|p| p.members as i64);
        let new_members = (r.members > 0).then_some(r.members as i64);
        live.change(prev_members, new_members);
        if r.members == 0 {
            // A stretch with people in it just ended.
            if let Some(prev) = prev {
                self.sql.exec("DELETE FROM live WHERE code = ?", vec![code.into()])?;
                self.bump("sessions", 1)?;
                self.bump("session_ms", now - prev.started as i64)?;
            }
        } else {
            self.sql.exec(
                "INSERT INTO live (code, members, started, seen) VALUES (?, ?, ?, ?)
                 ON CONFLICT(code) DO UPDATE SET members = excluded.members, seen = excluded.seen",
                vec![code.into(), (r.members as i64).into(), now.into(), now.into()],
            )?;
        }
        self.sql.exec("INSERT OR IGNORE INTO daily (day) VALUES (?)", vec![day.as_str().into()])?;
        self.sql.exec("INSERT OR IGNORE INTO counters (k, v) VALUES ('since', ?)", vec![now.into()])?;
        match r.ev.as_str() {
            "create" => {
                self.bump("rooms_created", 1)?;
                self.bump("joins", 1)?;
                self.sql.exec("UPDATE daily SET rooms = rooms + 1, joins = joins + 1 WHERE day = ?", vec![day.as_str().into()])?;
            }
            "join" => {
                self.bump("joins", 1)?;
                self.bump("guest_joins", 1)?;
                self.sql.exec("UPDATE daily SET joins = joins + 1 WHERE day = ?", vec![day.as_str().into()])?;
            }
            "end" => self.bump("rooms_ended", 1)?,
            _ => {}
        }
        self.store(live);
        self.peak("peak_rooms", live.rooms)?;
        self.peak("peak_listeners", live.listeners)?;
        self.sql.exec(
            "UPDATE daily SET peak_listeners = max(peak_listeners, ?) WHERE day = ?",
            vec![live.listeners.into(), day.as_str().into()],
        )?;
        Ok(())
    }

    /// The running live figures, counted from the table if this object just woke up.
    fn load(&self) -> Result<Live> {
        if let Some(l) = *self.live.borrow() {
            return Ok(l);
        }
        let c: Counts = self
            .sql
            .exec("SELECT count(*) AS rooms, coalesce(sum(members), 0) AS listeners, coalesce(max(members), 0) AS largest FROM live", None)?
            .to_array()?
            .into_iter()
            .next()
            .ok_or_else(|| Error::RustError("live count".into()))?;
        let l = Live { rooms: c.rooms as i64, listeners: c.listeners as i64, largest: Some(c.largest as i64) };
        self.store(l);
        Ok(l)
    }

    fn store(&self, l: Live) {
        *self.live.borrow_mut() = Some(l);
    }

    /// Drops rooms that stopped reporting, at most once per SWEEP_MS. Reads only the
    /// stale rows (through the `seen` index) and takes exactly those out of the totals.
    fn sweep(&self, now: i64) -> Result<()> {
        if self.last_sweep.get() != 0 && now - self.last_sweep.get() < SWEEP_MS {
            return Ok(());
        }
        let mut live = self.load()?;
        let cutoff = now - STALE_MS;
        let c: Counts = self
            .sql
            .exec("SELECT count(*) AS rooms, coalesce(sum(members), 0) AS listeners, 0 AS largest FROM live WHERE seen < ?", vec![cutoff.into()])?
            .to_array()?
            .into_iter()
            .next()
            .ok_or_else(|| Error::RustError("stale count".into()))?;
        if c.rooms > 0.0 {
            self.sql.exec("DELETE FROM live WHERE seen < ?", vec![cutoff.into()])?;
            live.swept(c.rooms as i64, c.listeners as i64);
            self.store(live);
            *self.cache.borrow_mut() = None;
        }
        self.last_sweep.set(now);
        Ok(())
    }

    fn snapshot(&self, now: i64) -> Result<Value> {
        let c = |k: &str| self.num("SELECT v FROM counters WHERE k = ?", vec![k.into()]).map(|v| v.unwrap_or(0.0) as i64);
        let mut live = self.load()?;
        let (rooms, listeners) = (live.rooms, live.listeners);
        // Only re-read when the biggest room shrank or left since the last look.
        let largest = match live.largest {
            Some(l) => l,
            None => {
                let l = self.num("SELECT max(members) AS v FROM live", None)?.unwrap_or(0.0) as i64;
                live.largest = Some(l);
                self.store(live);
                l
            }
        };
        let (sessions, session_ms) = (c("sessions")?, c("session_ms")?);
        let avg_min = if sessions > 0 { (session_ms as f64 / sessions as f64 / 60_000.0 * 10.0).round() / 10.0 } else { 0.0 };
        let daily: Vec<Day> = self
            .sql
            .exec("SELECT day, rooms, joins, peak_listeners FROM daily ORDER BY day DESC LIMIT 30", None)?
            .to_array()?;
        let since = c("since")?;
        Ok(json!({
            "live": { "rooms": rooms, "listeners": listeners, "largest_room": largest },
            "totals": {
                "rooms_created": c("rooms_created")?,
                "joins": c("joins")?,
                "guest_joins": c("guest_joins")?,
                "rooms_ended": c("rooms_ended")?,
                "sessions": sessions,
                "avg_session_min": avg_min,
            },
            "peaks": { "rooms": c("peak_rooms")?, "listeners": c("peak_listeners")? },
            "daily": daily.iter().map(|d| json!({
                "day": d.day, "rooms": d.rooms as i64, "joins": d.joins as i64, "peak_listeners": d.peak_listeners as i64,
            })).collect::<Vec<_>>(),
            "since": (since > 0).then_some(since),
            "now": now,
        }))
    }

    fn num(&self, q: &str, binds: impl Into<Option<Vec<SqlStorageValue>>>) -> Result<Option<f64>> {
        Ok(self.sql.exec(q, binds)?.to_array::<Num>()?.into_iter().next().and_then(|n| n.v))
    }

    fn bump(&self, k: &str, by: i64) -> Result<()> {
        self.sql.exec(
            "INSERT INTO counters (k, v) VALUES (?, ?) ON CONFLICT(k) DO UPDATE SET v = v + excluded.v",
            vec![k.into(), by.into()],
        )?;
        Ok(())
    }

    fn peak(&self, k: &str, val: i64) -> Result<()> {
        self.sql.exec(
            "INSERT INTO counters (k, v) VALUES (?, ?) ON CONFLICT(k) DO UPDATE SET v = max(v, excluded.v)",
            vec![k.into(), val.into()],
        )?;
        Ok(())
    }
}

/// "YYYY-MM-DD" in UTC.
fn day_of(ms: i64) -> String {
    let iso: String = js_sys::Date::new(&(ms as f64).into()).to_iso_string().into();
    iso[..10].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Live {
        Live { rooms: 0, listeners: 0, largest: Some(0) }
    }

    #[test]
    fn join_update_and_leave() {
        let mut l = empty();
        l.change(None, Some(1)); // create
        assert_eq!(l, Live { rooms: 1, listeners: 1, largest: Some(1) });
        l.change(Some(1), Some(2)); // join
        assert_eq!(l, Live { rooms: 1, listeners: 2, largest: Some(2) });
        l.change(Some(2), Some(2)); // beat, same count
        assert_eq!(l, Live { rooms: 1, listeners: 2, largest: Some(2) });
        l.change(Some(2), None); // 2 -> 0
        assert_eq!(l.rooms, 0);
        assert_eq!(l.listeners, 0);
        assert_eq!(l.largest, None);
    }

    #[test]
    fn report_for_unknown_room_with_zero_members_changes_nothing() {
        let mut l = Live { rooms: 2, listeners: 5, largest: Some(3) };
        l.change(None, None);
        assert_eq!(l, Live { rooms: 2, listeners: 5, largest: Some(3) });
    }

    #[test]
    fn largest_only_goes_dirty_when_the_biggest_shrinks() {
        let mut l = Live { rooms: 2, listeners: 7, largest: Some(4) };
        l.change(Some(3), Some(2)); // not the biggest
        assert_eq!(l.largest, Some(4));
        l.change(Some(3), Some(5)); // grows past it (the 3 was the other room's)
        assert_eq!(l.largest, Some(5));
        l.change(Some(5), Some(5));
        assert_eq!(l.largest, Some(5));
        l.change(Some(5), Some(4));
        assert_eq!(l.largest, None);
        l.change(Some(4), Some(9)); // unknown stays unknown
        assert_eq!(l.largest, None);
    }

    #[test]
    fn sweep_removes_exactly_the_stale_rows() {
        let mut l = Live { rooms: 3, listeners: 9, largest: Some(5) };
        l.swept(0, 0); // nothing stale: nothing changes, largest stays known
        assert_eq!(l, Live { rooms: 3, listeners: 9, largest: Some(5) });
        l.swept(2, 7);
        assert_eq!(l, Live { rooms: 1, listeners: 2, largest: None });
    }

    #[test]
    fn peaks_follow_the_running_totals() {
        let mut l = empty();
        let mut peak = (0, 0);
        for (prev, new) in [(None, Some(1)), (None, Some(2)), (Some(1), Some(3)), (Some(3), None), (Some(2), None)] {
            l.change(prev, new);
            peak = (peak.0.max(l.rooms), peak.1.max(l.listeners));
        }
        assert_eq!(peak, (2, 5));
        assert_eq!((l.rooms, l.listeners), (0, 0));
    }

    #[test]
    fn find_cmd_and_missing_status_validation() {
        let mut ok = json!({ "k": "find", "title": "  Song\x07 ", "artists": [" Artist ", ""], "duration": 213 });
        assert_eq!(valid_cmd(&mut ok), Some("find"));
        assert_eq!(ok["title"], "Song");
        assert_eq!(ok["artists"], json!(["Artist"]));
        assert_eq!(ok["duration"], 213);

        let mut capped = json!({ "k": "find", "title": "x", "duration": 999_999 });
        assert_eq!(valid_cmd(&mut capped), Some("find"));
        assert_eq!(capped["duration"], 86_400);

        for mut bad in [
            json!({ "k": "find" }),
            json!({ "k": "find", "title": "   " }),
            json!({ "k": "find", "title": "x", "artists": "not-array" }),
            json!({ "k": "find", "title": "x", "duration": -5 }),
            json!({ "k": "find", "title": "x", "next": "yes" }),
        ] {
            let desc = bad.to_string();
            assert_eq!(valid_cmd(&mut bad), None, "{desc}");
        }

        assert_eq!(parse_missing(None), Some(None));
        assert_eq!(parse_missing(Some(&Value::Null)), Some(None));
        assert_eq!(parse_missing(Some(&json!("dQw4w9WgXcQ"))), Some(Some("dQw4w9WgXcQ".into())));
        assert_eq!(parse_missing(Some(&json!("short"))), None);
        assert_eq!(parse_missing(Some(&json!(123))), None);
    }
}
