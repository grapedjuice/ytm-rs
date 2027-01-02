//! Opt-in remote control for a Stream Deck plugin or another controller on this
//! computer: a WebSocket on `127.0.0.1` only.
//!
//! Browser pages send an `Origin` header and are refused, so a site the user has open
//! can't drive the player. Any other program on this machine can. There is no auth.
//!
//! A client that sends `{"cmd":"lyrics"}` also gets the playing song's lyrics, now and
//! whenever they change, as `{"event":"lyrics","id":…,"title":…,"artist":…,"lyrics":…}`:
//! LRC with a `<mm:ss.xx>` before each word that has its own time, only the words when
//! they aren't timed, or nothing when the song has none. They're the lyrics as the app
//! shows them: with Settings › Lyrics › Romanized lyrics only, the romanization comes in
//! place of each line that has one. `"value":false` ends it.
//!
//! Position is whole seconds. Finer than that isn't shown on a key, and the UI would
//! push an update every frame while a song plays. A seek may include a fraction of a second.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::{oneshot, watch};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

/// `ws://127.0.0.1:26540`. Not `localhost`: that can resolve to IPv6, which isn't bound.
pub const PORT: u16 = 26540;

const MAX_MESSAGE: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

/// What a client is told, as one JSON text frame, on connect and whenever it changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Snapshot {
    /// The playing song's video id.
    pub id: Option<String>,
    /// Where the playing song sits in the queue.
    pub index: Option<usize>,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub playing: bool,
    pub liked: bool,
    pub disliked: bool,
    pub repeat: RepeatMode,
    pub shuffle: bool,
    /// 0.0–1.0.
    pub volume: f32,
    pub position: u64,
    pub duration: u64,
    /// For a client's Up next list: see [`Remote::up_next`]. Shared, so the snapshot made
    /// every frame doesn't copy the rows, and comparing it with the last one is cheap.
    #[serde(serialize_with = "serialize_items")]
    pub up_next: Arc<Vec<QueueItem>>,
}

fn serialize_items<S: serde::Serializer>(items: &Arc<Vec<QueueItem>>, s: S) -> Result<S::Ok, S::Error> {
    items.as_slice().serialize(s)
}

/// The playing song's lyrics, for the clients that asked for them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lyrics {
    /// The song's video id, as in the snapshot.
    pub id: String,
    pub title: String,
    pub artist: String,
    pub lyrics: String,
}

/// The lyrics, which a client that wants them subscribes to.
#[derive(Default)]
struct Feeds {
    made: watch::Sender<Option<Lyrics>>,
    /// How often a client has asked, so the UI sends them again for a new one.
    asked: AtomicUsize,
}

/// How many upcoming songs a snapshot carries.
pub const UP_NEXT_SENT: usize = 50;

/// An upcoming song. `index` is its place in the queue when sent, which moves when the
/// queue changes: `{"cmd":"jump","value":index,"id":id}` plays it only while it's still there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QueueItem {
    pub index: usize,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover_url: Option<String>,
    /// Seconds, when known.
    pub duration: Option<u32>,
}

/// The rows for `tracks`, the first of which sits at `first` in the queue.
fn items(tracks: &[crate::model::Track], first: usize) -> Vec<QueueItem> {
    tracks
        .iter()
        .enumerate()
        .map(|(i, t)| QueueItem {
            index: first + i,
            id: t.id.clone(),
            title: t.title.clone(),
            artist: t.artist_line(),
            cover_url: crate::backend::art_url(t),
            duration: t.duration,
        })
        .collect()
}

/// The Up next rows last made, and the songs they were made from.
#[derive(Default)]
struct UpNext {
    /// Where the first of `tracks` sits in the queue.
    first: usize,
    tracks: Vec<crate::model::Track>,
    items: Arc<Vec<QueueItem>>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            id: None,
            index: None,
            title: String::new(),
            artist: String::new(),
            album: None,
            cover_url: None,
            playing: false,
            liked: false,
            disliked: false,
            repeat: RepeatMode::Off,
            shuffle: false,
            volume: 1.0,
            position: 0,
            duration: 0,
            up_next: Arc::default(),
        }
    }
}

/// Sends one JSON frame back only to the client that sent the command.
#[derive(Clone)]
pub struct Reply(tokio::sync::mpsc::UnboundedSender<String>);

impl Reply {
    pub fn send(&self, text: String) {
        let _ = self.0.send(text);
    }
}

/// An editable playlist returned to a remote client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlaylistItem {
    pub id: String,
    pub title: String,
}

/// Outcome of a remote `add_to_playlist` command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistStatus {
    Success,
    AlreadyExists,
    Error,
}

/// Wire reply for `{"cmd":"get_playlists"}`.
pub fn playlists_json(playlists: &[PlaylistItem], error: Option<&str>) -> String {
    #[derive(Serialize)]
    struct Reply<'a> {
        event: &'static str,
        playlists: &'a [PlaylistItem],
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
    }
    serde_json::to_string(&Reply { event: "playlists", playlists, error }).unwrap_or_else(|_| "{}".into())
}

/// Wire reply for `{"cmd":"add_to_playlist",...}`.
pub fn playlist_result_json(status: PlaylistStatus, playlist_id: &str, video_id: &str, error: Option<&str>) -> String {
    #[derive(Serialize)]
    struct Reply<'a> {
        event: &'static str,
        status: PlaylistStatus,
        playlist_id: &'a str,
        video_id: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
    }
    serde_json::to_string(&Reply { event: "playlist_result", status, playlist_id, video_id, error }).unwrap_or_else(|_| "{}".into())
}

#[derive(Debug, PartialEq)]
pub enum Cmd {
    Toggle,
    Next,
    Prev,
    VolumeUp,
    VolumeDown,
    SetVolume(f32),
    /// `None` toggles the heart of what's playing.
    Like(Option<bool>),
    /// `None` toggles the thumbs-down of what's playing.
    Dislike(Option<bool>),
    /// Toggles shuffle.
    Shuffle,
    /// `None` cycles off, then all, then one.
    Repeat(Option<RepeatMode>),
    /// Play the queue's song at `index`; with `id`, only if that song is still there.
    Jump { index: usize, id: Option<String> },
    /// Seek the playing song to this far in.
    Seek(Duration),
    /// Look up the song with this video id and add it to the queue: after the one
    /// playing with `next`, else at the end.
    Enqueue { id: String, next: bool },
    /// Take the queue's song at `index` out (not the one playing); with `id`, only if
    /// that song is still there.
    Remove { index: usize, id: Option<String> },
    /// Move the queue's song at `from` so it ends up at `to`; with `id`, only if that
    /// song is still at `from`.
    Move { from: usize, to: usize, id: Option<String> },
    /// List the user's editable playlists (pinned first).
    GetPlaylists,
    /// Add `video_id` (or the playing song when `None`) to editable playlist `playlist_id`.
    AddToPlaylist { playlist_id: String, video_id: Option<String> },
    /// Send this client the lyrics, or no more of them. Settled by its own connection.
    Lyrics(bool),
}

pub struct Remote {
    cmds: Receiver<(Cmd, Reply)>,
    cmd_tx: Sender<(Cmd, Reply)>,
    state: watch::Sender<Snapshot>,
    feeds: Arc<Feeds>,
    /// Dropping it (or `stop`) ends the server thread.
    stop: Option<oneshot::Sender<()>>,
    up_next: UpNext,
    /// Clients connected now.
    clients: Arc<AtomicUsize>,
}

impl Remote {
    pub fn new() -> Self {
        let (cmd_tx, cmds) = unbounded();
        let (state, rx) = watch::channel(Snapshot::default());
        drop(rx);
        Self {
            cmds,
            cmd_tx,
            state,
            feeds: Arc::default(),
            stop: None,
            up_next: UpNext::default(),
            clients: Arc::default(),
        }
    }

    pub fn is_running(&self) -> bool {
        self.stop.is_some()
    }

    /// Whether a client is connected, which the position is sent to as it moves.
    pub fn has_clients(&self) -> bool {
        self.is_running() && self.clients.load(Ordering::Relaxed) > 0
    }

    /// Whether a client asked for the lyrics.
    pub fn wants_lyrics(&self) -> bool {
        self.is_running() && self.feeds.made.receiver_count() > 0
    }

    /// Changes whenever a client asks for the lyrics: it has none until they're sent again.
    pub fn lyrics_asked(&self) -> usize {
        self.feeds.asked.load(Ordering::Relaxed)
    }

    /// Send `lyrics` to the clients that asked for them.
    pub fn publish_lyrics(&self, lyrics: Lyrics) {
        self.feeds.made.send_replace(Some(lyrics));
    }

    /// Listen until [`Self::stop`]. A port already taken is retried; the previous
    /// thread may still be letting go of it.
    pub fn start(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        if self.stop.is_some() {
            return;
        }
        let (stop_tx, stop_rx) = oneshot::channel();
        let cmd_tx = self.cmd_tx.clone();
        let state = self.state.subscribe();
        let feeds = self.feeds.clone();
        let clients = self.clients.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let spawned = std::thread::Builder::new()
            .name("remote".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        log::warn!("remote control: {e}");
                        return;
                    }
                };
                rt.block_on(run(cmd_tx, state, feeds, wake, stop_rx, clients));
            });
        if let Err(e) = spawned {
            log::warn!("remote control: {e}");
            return;
        }
        self.stop = Some(stop_tx);
    }

    pub fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }

    /// Send `snap` to every client, if it differs from the last one.
    pub fn publish(&self, snap: Snapshot) {
        self.state.send_if_modified(|cur| {
            if *cur == snap {
                false
            } else {
                *cur = snap;
                true
            }
        });
    }

    /// The songs after `current` (from the start when nothing is current), up to
    /// [`UP_NEXT_SENT`]. It doesn't wrap around when repeat is on. `index` is each song's
    /// place in the whole queue, which a jump sends back.
    ///
    /// The UI asks every frame, so the rows are made again only when those songs, or where
    /// they sit, change; otherwise it's the same `Arc`.
    pub fn up_next<'a, I>(&mut self, tracks: I, current: Option<usize>) -> Arc<Vec<QueueItem>>
    where
        I: IntoIterator<Item = &'a crate::model::Track>,
        I::IntoIter: Clone,
    {
        let first = current.map_or(0, |i| i + 1);
        let listed = tracks.into_iter().skip(first).take(UP_NEXT_SENT);
        let c = &mut self.up_next;
        if c.first != first || !listed.clone().eq(c.tracks.iter()) {
            c.tracks = listed.cloned().collect();
            c.first = first;
            // A change the rows don't show (a length, say) keeps the shared ones.
            let fresh = items(&c.tracks, first);
            if *c.items != fresh {
                c.items = Arc::new(fresh);
            }
        }
        c.items.clone()
    }

    pub fn drain(&self) -> Vec<(Cmd, Reply)> {
        self.cmds.try_iter().collect()
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn run(
    cmds: Sender<(Cmd, Reply)>,
    state: watch::Receiver<Snapshot>,
    feeds: Arc<Feeds>,
    wake: Arc<dyn Fn() + Send + Sync>,
    mut stop: oneshot::Receiver<()>,
    clients: Arc<AtomicUsize>,
) {
    let mut logged = false;
    loop {
        tokio::select! {
            _ = &mut stop => return,
            bound = TcpListener::bind(("127.0.0.1", PORT)) => {
                match bound {
                    Ok(listener) => {
                        log::info!("remote control on ws://127.0.0.1:{PORT}");
                        logged = false;
                        tokio::select! {
                            _ = &mut stop => return,
                            _ = accept_loop(listener, state.clone(), feeds.clone(), cmds.clone(), wake.clone(), clients.clone()) => {}
                        }
                    }
                    Err(e) => {
                        if !logged {
                            log::warn!("remote control on 127.0.0.1:{PORT}: {e}");
                            logged = true;
                        }
                        tokio::select! {
                            _ = &mut stop => return,
                            _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                        }
                    }
                }
            }
        }
    }
}

fn socket_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE))
}

/// `Err` when the request comes from a browser (`Origin` set). The socket then answers 403.
// tungstenite's handshake callback fixes this signature, so the error can't be boxed.
#[allow(clippy::result_large_err)]
fn reject_browser_origin(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    if request.headers().contains_key(http::header::ORIGIN) {
        return Err(http::Response::builder()
            .status(http::StatusCode::FORBIDDEN)
            .body(Some("browser origins are not allowed".into()))
            .expect("403 response"));
    }
    Ok(response)
}

async fn accept_loop(
    listener: TcpListener,
    state: watch::Receiver<Snapshot>,
    feeds: Arc<Feeds>,
    cmds: Sender<(Cmd, Reply)>,
    wake: Arc<dyn Fn() + Send + Sync>,
    clients: Arc<AtomicUsize>,
) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        let state = state.clone();
        let feeds = feeds.clone();
        let cmds = cmds.clone();
        let wake = wake.clone();
        let client = Client::new(clients.clone());
        tokio::spawn(async move {
            // The UI moves the position on for the client: wake it to start doing so.
            wake();
            if let Err(e) = handle(stream, state, feeds, cmds, wake).await {
                log::debug!("remote client: {e}");
            }
            drop(client);
        });
    }
}

/// Counts a connection for as long as it's held, ended or dropped with its server.
struct Client(Arc<AtomicUsize>);

impl Client {
    fn new(count: Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::Relaxed);
        Self(count)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn handle(
    stream: tokio::net::TcpStream,
    mut state: watch::Receiver<Snapshot>,
    feeds: Arc<Feeds>,
    cmds: Sender<(Cmd, Reply)>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> Result<(), tokio_tungstenite::tungstenite::Error> {
    let ws = tokio_tungstenite::accept_hdr_async_with_config(
        stream,
        reject_browser_origin,
        Some(socket_config()),
    )
    .await?;
    let (mut write, mut read) = ws.split();
    let (reply_tx, mut reply_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let reply = Reply(reply_tx);
    let snap = state.borrow_and_update().clone();
    write.send(Message::text(snapshot_json(&snap))).await?;
    // The lyrics this client asked for, and the last it was sent.
    let mut lyrics: Option<watch::Receiver<Option<Lyrics>>> = None;
    let mut told = None;
    loop {
        tokio::select! {
            changed = async { lyrics.as_mut()?.changed().await.ok() }, if lyrics.is_some() => {
                if changed.is_none() {
                    return Ok(());
                }
                let made = lyrics.as_mut().and_then(|l| l.borrow_and_update().clone());
                // The same ones again are for a client that has just asked.
                if let Some(made) = made.filter(|l| told.as_ref() != Some(l)) {
                    write.send(Message::text(lyrics_json(&made))).await?;
                    told = Some(made);
                }
            }
            changed = state.changed() => {
                if changed.is_err() {
                    return Ok(());
                }
                let snap = state.borrow_and_update().clone();
                write.send(Message::text(snapshot_json(&snap))).await?;
            }
            Some(text) = reply_rx.recv() => {
                write.send(Message::text(text)).await?;
            }
            msg = read.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        match parse_cmd(&text) {
                            Some(Cmd::Lyrics(on)) => {
                                told = None;
                                lyrics = on.then(|| feeds.made.subscribe());
                                if lyrics.is_some() {
                                    // The UI makes them only while they're wanted, and anew
                                    // for this client: what's there may be of a song before.
                                    feeds.asked.fetch_add(1, Ordering::Relaxed);
                                    wake();
                                }
                            }
                            Some(cmd) => {
                                let _ = cmds.send((cmd, reply.clone()));
                                wake();
                            }
                            None => log::debug!("remote: ignored {}", preview(&text)),
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => return Ok(()),
                    Some(Ok(_)) => {}
                    Some(Err(e)) => return Err(e),
                }
            }
        }
    }
}

fn snapshot_json(snap: &Snapshot) -> String {
    serde_json::to_string(snap).unwrap_or_else(|_| "{}".into())
}

fn lyrics_json(lyrics: &Lyrics) -> String {
    #[derive(Serialize)]
    struct Event<'a> {
        event: &'static str,
        #[serde(flatten)]
        lyrics: &'a Lyrics,
    }
    serde_json::to_string(&Event { event: "lyrics", lyrics }).unwrap_or_else(|_| "{}".into())
}

fn preview(text: &str) -> String {
    let mut s: String = text.chars().take(80).collect();
    if text.chars().nth(80).is_some() {
        s.push('…');
    }
    s
}

/// A YouTube video id: 11 of `A-Z a-z 0-9 - _`.
fn video_id(v: &Value) -> Option<String> {
    let id = v.as_str()?;
    (id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| id.to_owned())
}

/// An editable YouTube playlist id: `PL` followed by `A-Z a-z 0-9 - _`.
fn playlist_id(v: &Value) -> Option<String> {
    let id = v.as_str()?;
    let rest = id.strip_prefix("PL")?;
    (!rest.is_empty() && id.len() <= 128 && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| id.to_owned())
}

/// `None` for a frame that isn't a command. The connection stays up.
fn parse_cmd(text: &str) -> Option<Cmd> {
    let v: Value = serde_json::from_str(text).ok()?;
    let cmd = v.get("cmd")?.as_str()?;
    let value = v.get("value");
    Some(match cmd {
        "toggle" => Cmd::Toggle,
        "next" => Cmd::Next,
        "prev" => Cmd::Prev,
        "volume_up" => Cmd::VolumeUp,
        "volume_down" => Cmd::VolumeDown,
        "set_volume" => {
            let n = value?.as_f64()?;
            if !n.is_finite() {
                return None;
            }
            Cmd::SetVolume(n as f32)
        }
        "like" => Cmd::Like(match value {
            None => None,
            Some(v) => Some(v.as_bool()?),
        }),
        "dislike" => Cmd::Dislike(match value {
            None => None,
            Some(v) => Some(v.as_bool()?),
        }),
        "shuffle" => Cmd::Shuffle,
        "repeat" => Cmd::Repeat(match value {
            None => None,
            Some(v) => Some(match v.as_str()? {
                "off" => RepeatMode::Off,
                "all" => RepeatMode::All,
                "one" => RepeatMode::One,
                _ => return None,
            }),
        }),
        "jump" => Cmd::Jump {
            index: usize::try_from(value?.as_u64()?).ok()?,
            id: match v.get("id") {
                None => None,
                Some(id) => Some(id.as_str()?.to_owned()),
            },
        },
        // Not `from_secs_f64`: it panics on a negative, endless or too large number.
        "seek" => Cmd::Seek(Duration::try_from_secs_f64(value?.as_f64()?).ok()?),
        "enqueue" => Cmd::Enqueue {
            id: video_id(value?)?,
            next: match v.get("next") {
                None => false,
                Some(n) => n.as_bool()?,
            },
        },
        "remove" => Cmd::Remove {
            index: usize::try_from(value?.as_u64()?).ok()?,
            id: match v.get("id") {
                None => None,
                Some(id) => Some(id.as_str()?.to_owned()),
            },
        },
        "move" => Cmd::Move {
            from: usize::try_from(value?.as_u64()?).ok()?,
            to: usize::try_from(v.get("to")?.as_u64()?).ok()?,
            id: match v.get("id") {
                None => None,
                Some(id) => Some(id.as_str()?.to_owned()),
            },
        },
        "get_playlists" => Cmd::GetPlaylists,
        "add_to_playlist" => Cmd::AddToPlaylist {
            playlist_id: playlist_id(v.get("playlist_id")?)?,
            video_id: match v.get("video_id") {
                None => None,
                Some(id) => Some(video_id(id)?),
            },
        },
        "lyrics" => Cmd::Lyrics(match value {
            None => true,
            Some(v) => v.as_bool()?,
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_parse() {
        assert_eq!(parse_cmd(r#"{"cmd":"toggle"}"#), Some(Cmd::Toggle));
        assert_eq!(parse_cmd(r#"{"cmd":"next"}"#), Some(Cmd::Next));
        assert_eq!(parse_cmd(r#"{"cmd":"prev"}"#), Some(Cmd::Prev));
        assert_eq!(parse_cmd(r#"{"cmd":"jump","value":7}"#), Some(Cmd::Jump { index: 7, id: None }));
        assert_eq!(
            parse_cmd(r#"{"cmd":"jump","value":7,"id":"abc"}"#),
            Some(Cmd::Jump { index: 7, id: Some("abc".into()) })
        );
        assert_eq!(parse_cmd(r#"{"cmd":"seek","value":42.5}"#), Some(Cmd::Seek(Duration::from_millis(42_500))));
        assert_eq!(
            parse_cmd(r#"{"cmd":"enqueue","value":"dQw4w9WgXcQ"}"#),
            Some(Cmd::Enqueue { id: "dQw4w9WgXcQ".into(), next: false })
        );
        assert_eq!(
            parse_cmd(r#"{"cmd":"enqueue","value":"dQw4w9WgXcQ","next":true}"#),
            Some(Cmd::Enqueue { id: "dQw4w9WgXcQ".into(), next: true })
        );
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue","value":"not an id!"}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue"}"#), None);
        assert_eq!(
            parse_cmd(r#"{"cmd":"remove","value":4,"id":"abc"}"#),
            Some(Cmd::Remove { index: 4, id: Some("abc".into()) })
        );
        assert_eq!(
            parse_cmd(r#"{"cmd":"move","value":5,"to":2}"#),
            Some(Cmd::Move { from: 5, to: 2, id: None })
        );
        assert_eq!(parse_cmd(r#"{"cmd":"move","value":5}"#), None);
        // Not a place in the queue, an id that isn't text, or Next that isn't true or false.
        assert_eq!(parse_cmd(r#"{"cmd":"remove","value":-1}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"remove","value":1.5}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"remove","value":"3"}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"remove","value":4,"id":7}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"move","value":1,"to":-2}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"move","value":1,"to":2,"id":null}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue","value":"dQw4w9WgXcQ","next":"yes"}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue","value":"dQw4w9WgXcQQ"}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue","value":"dQw4w9WgXc/"}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue","value":42}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"volume_up"}"#), Some(Cmd::VolumeUp));
        assert_eq!(parse_cmd(r#"{"cmd":"volume_down"}"#), Some(Cmd::VolumeDown));
        assert_eq!(
            parse_cmd(r#"{"cmd":"set_volume","value":0.5}"#),
            Some(Cmd::SetVolume(0.5))
        );
        assert_eq!(parse_cmd(r#"{"cmd":"like"}"#), Some(Cmd::Like(None)));
        assert_eq!(
            parse_cmd(r#"{"cmd":"like","value":false}"#),
            Some(Cmd::Like(Some(false)))
        );
        assert_eq!(parse_cmd(r#"{"cmd":"dislike"}"#), Some(Cmd::Dislike(None)));
        assert_eq!(
            parse_cmd(r#"{"cmd":"dislike","value":false}"#),
            Some(Cmd::Dislike(Some(false)))
        );
        assert_eq!(parse_cmd(r#"{"cmd":"shuffle"}"#), Some(Cmd::Shuffle));
        assert_eq!(parse_cmd(r#"{"cmd":"repeat"}"#), Some(Cmd::Repeat(None)));
        assert_eq!(parse_cmd(r#"{"cmd":"repeat","value":"one"}"#), Some(Cmd::Repeat(Some(RepeatMode::One))));
        assert_eq!(parse_cmd(r#"{"cmd":"get_playlists"}"#), Some(Cmd::GetPlaylists));
        assert_eq!(
            parse_cmd(r#"{"cmd":"add_to_playlist","playlist_id":"PL_example-1","video_id":"dQw4w9WgXcQ"}"#),
            Some(Cmd::AddToPlaylist { playlist_id: "PL_example-1".into(), video_id: Some("dQw4w9WgXcQ".into()) })
        );
        assert_eq!(
            parse_cmd(r#"{"cmd":"add_to_playlist","playlist_id":"PL_example-1"}"#),
            Some(Cmd::AddToPlaylist { playlist_id: "PL_example-1".into(), video_id: None })
        );
    }

    #[test]
    fn junk_is_not_a_command() {
        for bad in [
            "",
            "nope",
            "{}",
            r#"{"cmd":"fly"}"#,
            r#"{"cmd":"like","value":"yes"}"#,
            r#"{"cmd":"dislike","value":"no"}"#,
            r#"{"cmd":"set_volume"}"#,
            r#"{"cmd":"repeat","value":"two"}"#,
            r#"{"cmd":"jump"}"#,
            r#"{"cmd":"jump","value":-1}"#,
            r#"{"cmd":"jump","value":1,"id":5}"#,
            r#"{"cmd":"seek"}"#,
            r#"{"cmd":"seek","value":-3}"#,
            r#"{"cmd":"seek","value":1e300}"#,
            r#"{"cmd":"add_to_playlist"}"#,
            r#"{"cmd":"add_to_playlist","playlist_id":"LM"}"#,
            r#"{"cmd":"add_to_playlist","playlist_id":"PL"}"#,
            r#"{"cmd":"add_to_playlist","playlist_id":"PLbad/id"}"#,
            r#"{"cmd":"add_to_playlist","playlist_id":"PLok","video_id":"short"}"#,
            r#"{"cmd":"add_to_playlist","playlist_id":"PLok","video_id":null}"#,
            r#"{"cmd":"lyrics","value":"yes"}"#,
        ] {
            assert_eq!(parse_cmd(bad), None, "{bad}");
        }
    }

    #[test]
    fn playlist_replies_use_the_wire_names() {
        let list: Value = serde_json::from_str(&playlists_json(&[PlaylistItem { id: "PL1".into(), title: "Rock".into() }], None)).unwrap();
        assert_eq!(list["event"], "playlists");
        assert_eq!(list["playlists"][0]["id"], "PL1");
        assert_eq!(list["playlists"][0]["title"], "Rock");
        assert!(list.get("error").is_none());

        let denied: Value = serde_json::from_str(&playlists_json(&[], Some("playlist access is disabled"))).unwrap();
        assert_eq!(denied["event"], "playlists");
        assert_eq!(denied["playlists"], serde_json::json!([]));
        assert_eq!(denied["error"], "playlist access is disabled");

        let ok: Value = serde_json::from_str(&playlist_result_json(PlaylistStatus::Success, "PL1", "dQw4w9WgXcQ", None)).unwrap();
        assert_eq!(ok["event"], "playlist_result");
        assert_eq!(ok["status"], "success");
        assert_eq!(ok["playlist_id"], "PL1");
        assert_eq!(ok["video_id"], "dQw4w9WgXcQ");
        assert!(ok.get("error").is_none());

        let dup: Value = serde_json::from_str(&playlist_result_json(PlaylistStatus::AlreadyExists, "PL1", "dQw4w9WgXcQ", None)).unwrap();
        assert_eq!(dup["status"], "already_exists");

        let err: Value = serde_json::from_str(&playlist_result_json(PlaylistStatus::Error, "PL1", "dQw4w9WgXcQ", Some("boom"))).unwrap();
        assert_eq!(err["status"], "error");
        assert_eq!(err["error"], "boom");
    }

    #[test]
    fn a_browser_origin_is_refused_and_a_plain_client_is_not() {
        let browser = http::Request::builder()
            .uri("/")
            .header(http::header::ORIGIN, "https://evil.test")
            .body(())
            .unwrap();
        let plain = http::Request::builder().uri("/").body(()).unwrap();
        let response = || http::Response::builder().status(101).body(()).unwrap();
        let refused = reject_browser_origin(&browser, response()).unwrap_err();
        assert_eq!(refused.status(), http::StatusCode::FORBIDDEN);
        assert!(reject_browser_origin(&plain, response()).is_ok());
    }

    fn tracks(n: usize) -> Vec<crate::model::Track> {
        (0..n).map(|i| crate::model::Track { id: format!("t{i}"), title: format!("Song {i}"), ..Default::default() }).collect()
    }

    #[test]
    fn up_next_starts_after_the_current_song_with_queue_indexes() {
        let tracks = tracks(60);
        let mut remote = Remote::new();
        let ids = |items: Arc<Vec<QueueItem>>| items.iter().map(|q| (q.index, q.id.clone())).collect::<Vec<_>>();
        assert_eq!(ids(remote.up_next(&tracks[..5], Some(2))), [(3, "t3".to_owned()), (4, "t4".to_owned())]);
        assert_eq!(ids(remote.up_next(&tracks[..2], None)), [(0, "t0".to_owned()), (1, "t1".to_owned())]);
        assert!(remote.up_next(&tracks[..5], Some(4)).is_empty());
        let long = remote.up_next(&tracks, Some(0));
        assert_eq!(long.len(), UP_NEXT_SENT);
        assert_eq!((long[0].index, long[UP_NEXT_SENT - 1].index), (1, UP_NEXT_SENT));
    }

    #[test]
    fn up_next_is_made_again_only_when_its_songs_change() {
        let mut tracks = tracks(80);
        let mut remote = Remote::new();
        let first = remote.up_next(&tracks, Some(3));
        // Asked again with nothing changed: the same rows, not new ones.
        assert!(Arc::ptr_eq(&first, &remote.up_next(&tracks, Some(3))));
        // Nor does a change past the listed songs make new ones.
        tracks[70].title = "Changed far away".into();
        assert!(Arc::ptr_eq(&first, &remote.up_next(&tracks, Some(3))));
        // Nor a change to a listed song the rows don't show.
        tracks[10].plays = Some(200);
        assert!(Arc::ptr_eq(&first, &remote.up_next(&tracks, Some(3))));
        // A listed song's title, the next song playing, or songs moving do.
        tracks[10].title = "Renamed".into();
        let renamed = remote.up_next(&tracks, Some(3));
        assert!(!Arc::ptr_eq(&first, &renamed));
        assert_eq!(renamed[6].title, "Renamed");
        assert_eq!(remote.up_next(&tracks, Some(4))[0].index, 5);
        tracks.swap(5, 6);
        let swapped = remote.up_next(&tracks, Some(4));
        assert_eq!((swapped[0].id.as_str(), swapped[0].index), ("t6", 5));
        // A snapshot holding the same rows compares equal, so nothing is sent again.
        let snap = |up_next| Snapshot { up_next, ..Snapshot::default() };
        assert_eq!(snap(swapped.clone()), snap(remote.up_next(&tracks, Some(4))));
    }

    #[test]
    fn snapshot_json_uses_the_wire_names() {
        let snap = Snapshot {
            title: "Song".into(),
            artist: "Artist".into(),
            playing: true,
            up_next: Arc::new(vec![QueueItem { index: 3, id: "abc".into(), title: "Next".into(), artist: "B".into(), cover_url: None, duration: None }]),
            ..Snapshot::default()
        };
        let v: Value = serde_json::from_str(&snapshot_json(&snap)).unwrap();
        assert_eq!(v["up_next"][0]["index"], 3);
        assert_eq!(v["up_next"][0]["id"], "abc");
        assert_eq!(v["up_next"][0]["title"], "Next");
        assert!(v["up_next"][0]["cover_url"].is_null());
        assert_eq!(v["title"], "Song");
        assert_eq!(v["playing"], true);
        assert_eq!(v["liked"], false);
        assert_eq!(v["disliked"], false);
        assert_eq!(v["repeat"], "off");
        assert_eq!(v["shuffle"], false);
        assert!(v["album"].is_null());
    }

    #[tokio::test]
    async fn a_browser_handshake_is_refused_on_the_socket() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (_tx, rx) = watch::channel(Snapshot::default());
        let (cmd_tx, _cmd_rx) = unbounded();
        tokio::spawn(accept_loop(listener, rx, Arc::default(), cmd_tx, Arc::new(|| {}), Arc::default()));

        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        stream
            .write_all(
                b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\nOrigin: https://evil.test\r\n\r\n",
            )
            .await
            .unwrap();
        let mut buf = [0u8; 128];
        let n = stream.read(&mut buf).await.unwrap();
        let head = String::from_utf8_lossy(&buf[..n]);
        assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    }

    #[tokio::test]
    async fn a_client_gets_the_state_and_its_command_is_queued() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = watch::channel(Snapshot {
            title: "Song".into(),
            ..Snapshot::default()
        });
        let (cmd_tx, cmd_rx) = unbounded();
        tokio::spawn(accept_loop(listener, rx, Arc::default(), cmd_tx, Arc::new(|| {}), Arc::default()));

        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}"))
            .await
            .unwrap();
        let msg = ws.next().await.unwrap().unwrap();
        let Message::Text(text) = msg else {
            panic!("expected text, got {msg:?}")
        };
        assert!(text.contains("\"title\":\"Song\""), "{text}");
        ws.send(Message::text(r#"{"cmd":"next"}"#)).await.unwrap();
        let (cmd, _) = tokio::task::spawn_blocking(move || cmd_rx.recv_timeout(Duration::from_secs(2)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(cmd, Cmd::Next);
        drop(tx);
    }

    #[tokio::test]
    async fn a_reply_goes_only_to_the_client_that_asked() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = watch::channel(Snapshot::default());
        let (cmd_tx, cmd_rx) = unbounded();
        tokio::spawn(accept_loop(listener, rx, Arc::default(), cmd_tx, Arc::new(|| {}), Arc::default()));

        let (mut asking, _) = tokio_tungstenite::connect_async(format!("ws://{addr}")).await.unwrap();
        let (mut bystander, _) = tokio_tungstenite::connect_async(format!("ws://{addr}")).await.unwrap();
        // Initial snapshots.
        let _ = asking.next().await.unwrap().unwrap();
        let _ = bystander.next().await.unwrap().unwrap();

        asking.send(Message::text(r#"{"cmd":"get_playlists"}"#)).await.unwrap();
        let (cmd, reply) = tokio::task::spawn_blocking(move || cmd_rx.recv_timeout(Duration::from_secs(2)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(cmd, Cmd::GetPlaylists);
        reply.send(playlists_json(&[PlaylistItem { id: "PL1".into(), title: "Rock".into() }], None));

        let msg = asking.next().await.unwrap().unwrap();
        let Message::Text(text) = msg else { panic!("expected text, got {msg:?}") };
        assert!(text.contains(r#""event":"playlists""#), "{text}");
        assert!(text.contains(r#""title":"Rock""#), "{text}");

        // Bystander receives nothing.
        let other = tokio::time::timeout(Duration::from_millis(150), bystander.next()).await;
        assert!(other.is_err(), "bystander should not receive reply: {other:?}");
        drop(tx);
    }

    #[test]
    fn lyrics_are_asked_for_and_ended() {
        assert_eq!(parse_cmd(r#"{"cmd":"lyrics"}"#), Some(Cmd::Lyrics(true)));
        assert_eq!(parse_cmd(r#"{"cmd":"lyrics","value":true}"#), Some(Cmd::Lyrics(true)));
        assert_eq!(parse_cmd(r#"{"cmd":"lyrics","value":false}"#), Some(Cmd::Lyrics(false)));
    }

    #[tokio::test]
    async fn only_clients_that_ask_get_lyrics() {
        let mut remote = Remote::new();
        // Counted as running, though the server below is this test's.
        remote.stop = Some(oneshot::channel().0);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = format!("ws://{}", listener.local_addr().unwrap());
        tokio::spawn(accept_loop(listener, remote.state.subscribe(), remote.feeds.clone(), remote.cmd_tx.clone(), Arc::new(|| {}), Arc::default()));
        let mut clients = Vec::new();
        for ask in ["{}", r#"{"cmd":"lyrics"}"#] {
            let (mut ws, _) = tokio_tungstenite::connect_async(&addr).await.unwrap();
            assert!(ws.next().await.unwrap().unwrap().to_text().unwrap().contains("up_next"));
            ws.send(Message::text(ask)).await.unwrap();
            clients.push(ws);
        }
        let until = async |ready: &dyn Fn() -> bool| {
            tokio::time::timeout(Duration::from_secs(5), async { while !ready() { tokio::time::sleep(Duration::from_millis(5)).await } }).await.unwrap()
        };
        until(&|| remote.lyrics_asked() == 1 && remote.wants_lyrics()).await;
        let made = |lyrics: &str| Lyrics { id: "v".into(), title: "Song".into(), artist: "Artist".into(), lyrics: lyrics.into() };
        remote.publish_lyrics(made("[00:01.00]La"));
        let got: Value = serde_json::from_str(clients[1].next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(got, serde_json::json!({ "event": "lyrics", "id": "v", "title": "Song", "artist": "Artist", "lyrics": "[00:01.00]La" }));
        // Made again for another client, they don't go out twice to this one, and the
        // client that didn't ask gets none: the next thing either hears is the state.
        remote.publish_lyrics(made("[00:01.00]La"));
        tokio::time::sleep(Duration::from_millis(50)).await;
        remote.publish(Snapshot { title: "Next".into(), ..Snapshot::default() });
        for ws in &mut clients {
            assert!(ws.next().await.unwrap().unwrap().to_text().unwrap().contains(r#""title":"Next""#));
        }
        // Once none wants them any more, the app needn't look for any.
        clients[1].send(Message::text(r#"{"cmd":"lyrics","value":false}"#)).await.unwrap();
        until(&|| !remote.wants_lyrics()).await;
    }
}
