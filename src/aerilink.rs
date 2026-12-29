//! Aeri Link: a direct, encrypted connection with Aeri on a phone on the same network, for
//! controlling either from the other, moving the music between the two, and keeping a few
//! things the same on both (`ledger.rs`). Opt-in: off, nothing here listens, is advertised
//! or runs.
//!
//! This computer listens and is found by mDNS; the phone connects. From then on both can ask
//! the same of each other, in the same messages: what plays (`state`, `tick`, `queue`), a
//! command (`cmd`), and to hand the music over (`give`) or have it (`take`). Each counts what
//! it asks for itself, and is answered by that number. A phone from before that only asks
//! (`Caps::control`). The app's side of it, what a command does and what's sent, is in
//! `ui/aerilink.rs`.
//!
//! What anyone on the network gets to see: that Aeri runs here, and the computer's name
//! and local addresses.
//! - Pairing is SRP-6a with a 6-digit code shown here, the phone in the server's place. Who
//!   listens in learns nothing to try codes against, and who guesses has one guess a try,
//!   five tries a code, for two minutes, while the dialog is open.
//! - A session's keys come from the pairing's and a fresh Diffie-Hellman exchange, so a key
//!   that leaks later opens nothing recorded before. Everything after is sealed in blocks,
//!   each way counted, so nothing can be read, changed, repeated or left out.
//! - Only addresses on this computer or its own network are answered, a few at a time, and
//!   what they may send is kept short until they've proven to be a paired phone.
//! - A paired phone can do what's below and no more. It names no files, and no address but a
//!   source's, which `sources.rs` holds to the same as one typed in. What it says it plays is
//!   held to the same as what it asks for.
//!
//! The log has ids, kinds and counts, never a title, an address, a code or a key.

mod ledger;
mod relay;
#[cfg(test)]
mod tests;

pub use relay::{RelayStatus, format_desktop_id, normalize_relay_url};

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use crossbeam_channel::{Receiver, Sender, unbounded};
use num_bigint::BigUint;
use serde_json::{Map, Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot, watch};
use tokio::time::{Instant, sleep, sleep_until, timeout, timeout_at};
use std::pin::Pin;
use std::task::{Context, Poll};

use crate::airplay::pair::{self, Cipher};
use crate::audio::tempo::{MAX_SPEED, MIN_SPEED};
use crate::model::Track;
use crate::remote::RepeatMode;

pub use ledger::{IMPORTED, Kind, Ledger, Marks, STAMP, When, drop_saved_sources, hash, saved_sources};

/// Where it listens, unless something else does: phones go by the port that's advertised.
const PORT: u16 = 26541;
const SERVICE: &str = "_aeri._tcp.local.";
const VAULT: &str = "link";
/// The user name of the pairing's SRP.
const USER: &[u8] = b"aeri-link";
/// What each side sends first: the name, and the version of the handshake and the framing.
const PREAMBLE: [u8; 5] = *b"AERI\x01";

/// The most bytes in a message, before the other side has proven itself and after.
const SMALL: usize = 4096;
pub const LARGE: usize = 1 << 20;
/// How long a connection has to prove itself, or to pair.
const HANDSHAKE: Duration = Duration::from_secs(10);
/// How many connections there may be, and how many of them that haven't proven themselves.
const CONNECTIONS: usize = 8;
const UNPROVEN: usize = 4;
/// How long one that's too many has to hear so.
const AWAY: Duration = Duration::from_secs(1);
/// After this long without sending anything, a word that it's still here.
const QUIET: Duration = Duration::from_secs(20);
/// After this long without hearing anything, the phone is gone.
const GONE: Duration = Duration::from_secs(45);
/// How long the phone may take to take what's sent to it.
const SENDING: Duration = Duration::from_secs(30);
/// How long the network may take to be told that this computer is gone.
const GOODBYE: Duration = Duration::from_millis(500);
/// How often this computer's addresses are looked at, and how many of them phones are told.
const LOOK: Duration = Duration::from_secs(5);
const ADDRESSES: usize = 8;
/// How many lines a minute the log has at most about connections that were turned away:
/// anyone on the network can cause them, as often as they like.
const LINES: u32 = 6;
/// How often the position goes out while a song plays. The phone counts on in between.
const TICK: Duration = Duration::from_secs(5);
/// The state goes out this often at most, however fast it changes (a dragged volume).
const STATE_EVERY: Duration = Duration::from_millis(100);
/// How many messages of one phone may wait for the app, what it plays among them: that's a few
/// seconds of a state as busy as this computer's may be. What comes after isn't read until then.
const WAITING: usize = 32;
/// How much may wait to go out to a phone (bytes). One that takes this long to take what it
/// asked for is cut off; it asks again for what didn't come.
pub const BACKLOG: usize = 32 << 20;
/// How many tries a code has, and how long it's good for.
const TRIES: u8 = 5;
const CODE_FOR: Duration = Duration::from_secs(120);
/// The most songs taken in one go. A phone sends 551 at most.
const SONGS: usize = 1000;
/// The most songs a phone's whole queue is taken to have.
const QUEUE: usize = 100_000;
/// The most items named in one message.
pub const NAMED: usize = 5000;
/// The settings of the `Sound` kind, by the names they're saved under.
pub const SOUND: [&str; 4] = ["eq", "eq_gains", "eq_no_clip", "normalize"];
/// The settings of the `Settings` kind, by the names they're saved under: those a phone has too,
/// with the same meaning. One added later would count as changed on whichever side has it first,
/// and overwrite the other's: it needs a kind of its own.
pub const SETTINGS: [&str; 13] = [
    "autoplay", "crossfade", "crossfade_secs", "crossfade_skips", "gapless", "hide_explicit", "pause_fade", "play_songs",
    "ratings_dim_disliked", "ratings_skip_disliked", "shuffle_unplayed_albums", "skip_silence", "sponsorblock",
];
/// The item of the `Sources` kind that has their order.
pub const ORDER: &str = "order";

/// Ids are 16 lowercase hex digits: a phone's, this computer's, and a source's here.
pub fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A paired phone, as it's kept in the credential store.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Phone {
    id: String,
    name: String,
    /// What pairing came to (base64). Never leaves this computer.
    key: String,
    /// When it paired, by this computer's clock (ms since 1970).
    added: u64,
    /// Seconds since 1970.
    last_seen: u64,
    #[serde(default)]
    share_sources: bool,
    /// Since when both sides share their sources (ms since 1970). 0: they don't.
    #[serde(default)]
    sources_since: u64,
    #[serde(default)]
    share_plays: bool,
    /// Since when both sides share their listening history (ms since 1970). 0: they don't.
    #[serde(default)]
    plays_since: u64,
}

/// Since when things are kept the same with a phone (ms since 1970, by this computer's clock).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Since {
    paired: u64,
    sources: u64,
    plays: u64,
}

impl Since {
    pub fn of(self, kind: Kind) -> u64 {
        match kind {
            Kind::Sources => self.paired.max(self.sources),
            Kind::Plays => self.paired.max(self.plays),
            _ => self.paired,
        }
    }
}

/// A phone as this app knows it while it proves itself: the key of its pairing, and what's
/// shared with it.
#[derive(Clone, PartialEq)]
struct Known {
    key: Vec<u8>,
    share_sources: bool,
    share_plays: bool,
}

/// A paired phone, for the list in Settings.
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneInfo {
    pub id: String,
    pub name: String,
    pub last_seen: u64,
    pub share_sources: bool,
    pub share_plays: bool,
    /// The connection it has now.
    pub here: Option<u64>,
}

/// The code on show.
struct Code {
    digits: String,
    /// `None`: until it's used (the dev hook's).
    until: Option<Instant>,
    /// Tries made: counted as our proof goes out, since that's what tells a phone whether
    /// its guess was right. One that was wrong just hangs up.
    tries: u8,
    serial: u64,
}

/// What the pairing dialog shows.
#[derive(Clone, Debug, PartialEq)]
pub enum CodeNow {
    Good { digits: String, left: Duration },
    /// Its time or its tries are up.
    Out,
}

/// A connected phone, as the link's thread and the app reach it.
struct Session {
    phone: String,
    serial: u64,
    out: mpsc::UnboundedSender<String>,
    /// The bytes in it.
    waiting: Arc<AtomicUsize>,
    /// Dropped with this, which ends the connection.
    _open: oneshot::Sender<()>,
}

impl Session {
    /// False if the phone takes nothing any more.
    fn send(&self, text: String) -> bool {
        self.waiting.fetch_add(text.len(), Ordering::Relaxed) + text.len() <= BACKLOG && self.out.send(text).is_ok()
    }
}

/// A session's own end of that.
struct Begun {
    serial: u64,
    since: Since,
    to_send: mpsc::UnboundedReceiver<String>,
    waiting: Arc<AtomicUsize>,
    closed: oneshot::Receiver<()>,
}

/// What's playing here, for the phones connected.
#[derive(Clone, Default)]
pub struct State {
    /// The `state` message, all but `cmd`.
    pub body: Arc<Map<String, Value>>,
    /// The connections it's for, each with the number of its last command that's in it.
    pub handled: Vec<(u64, u64)>,
}

impl State {
    fn text(&self, serial: u64) -> Option<String> {
        let (_, n) = self.handled.iter().find(|(s, _)| *s == serial)?;
        let mut body = Map::clone(&self.body);
        body.insert("t".into(), "state".into());
        body.insert("cmd".into(), (*n).into());
        Some(Value::Object(body).to_string())
    }
}

/// A command, a phone's to this computer or this computer's to a phone (`cmd_message`).
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Play,
    /// `moved`: the music plays on at the one that says so, which is to be shown as the place.
    Pause { moved: bool },
    Next,
    Prev,
    Shuffle,
    Seek(Duration),
    Volume(f32),
    Like(bool),
    Dislike(bool),
    Repeat(RepeatMode),
    /// Only while the song `id` is still at `index`, as for the next two.
    Jump { index: usize, id: String },
    Remove { index: usize, id: String },
    /// So it ends up at `to`.
    Move { from: usize, to: usize, id: String },
    Add { track: Box<Track>, next: bool },
}

/// A queue handed over, to play on from where it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Give {
    pub items: Vec<Track>,
    pub index: usize,
    pub pos: Duration,
    pub playing: bool,
    pub repeat: RepeatMode,
    /// Shuffled: the ids in the order to go back to.
    pub order: Option<Vec<String>>,
}

/// What a phone plays, as this computer's `State` is for the phones.
#[derive(Clone, Debug, PartialEq)]
pub struct There {
    /// `None`: nothing.
    pub track: Option<Track>,
    /// The song's place in the phone's whole queue, and how many songs that has.
    pub index: usize,
    pub count: usize,
    pub playing: bool,
    pub loading: bool,
    /// Where it was as this was sent.
    pub pos: Duration,
    /// Zero: not known.
    pub dur: Duration,
    pub liked: bool,
    pub disliked: bool,
    pub repeat: RepeatMode,
    pub shuffle: bool,
    /// The phone's own, 0 to 1.
    pub volume: f32,
    /// It's a guest in a jam, where the queue is the host's.
    pub jam: bool,
    /// Another number whenever the queue is another.
    pub queue: u64,
    /// What `pos` is counted on by.
    pub speed: f64,
    /// The last command of this computer's that's in it.
    pub cmd: u64,
}

/// Something kept the same on both, as a phone sent it.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub at: When,
    /// `None`: deleted.
    pub data: Option<Value>,
}

/// What a phone asks for, and with `Caps::control` what it plays and answers. `n` is its own
/// number for what it asks, which the answer names; in an answer, this computer's.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Cmd { n: u64, cmd: Cmd },
    Give { n: u64, give: Box<Give> },
    Take { n: u64 },
    /// It was asked to come and take over what plays, and won't.
    Stay,
    /// One of these with something wrong in it.
    Bad { n: u64 },
    /// To be told this computer's queue.
    Queue,
    /// What it plays, whenever that changes.
    There(Box<There>),
    /// Where the song it plays is, now and then in between.
    At(Duration),
    /// Its queue, or the part around what plays, as it was asked for: each song with its place
    /// in the whole of it. `number`: the one the state had for it.
    Songs { number: u64, items: Vec<(usize, Track)> },
    /// It did what it was asked.
    Done { n: u64 },
    /// It didn't, and why.
    Refused { n: Option<u64>, code: String },
    /// What it played, as `take` number `re` asked.
    Given { re: u64, give: Box<Give> },
    List { kind: Kind, times: BTreeMap<String, i64> },
    Get { kind: Kind, ids: Vec<String> },
    Put { kind: Kind, items: Vec<Item> },
}

impl Ask {
    /// The kind of thing it's about, of those kept the same on both.
    pub fn kind(&self) -> Option<Kind> {
        match self {
            Ask::List { kind, .. } | Ask::Get { kind, .. } | Ask::Put { kind, .. } => Some(*kind),
            _ => None,
        }
    }
}

pub enum Event {
    /// A phone typed the right code and is kept from now on.
    Paired { name: String },
    /// A phone is forgotten, but that couldn't be saved: it's back at the next start.
    NotForgotten { name: String },
    /// A phone connected, `id` being its own. `kinds`: what both sides keep the same, and since
    /// when. `speed`: it counts by the speed it's told. `comes`: it can be asked to take over
    /// what plays. `control`: it says what it plays, and can be asked all that it asks for.
    Open { serial: u64, id: String, name: String, kinds: Vec<Kind>, since: Since, speed: bool, comes: bool, control: bool },
    Closed { serial: u64 },
    /// `room`: until it's dropped, this counts as one of the messages that wait for the app.
    Asked { serial: u64, ask: Ask, room: OwnedSemaphorePermit },
}

/// What the link's thread and the app share.
struct Shared {
    /// Where the phones are kept. `None`: nowhere (tests).
    data_dir: Option<PathBuf>,
    id: String,
    name: String,
    phones: Mutex<Vec<Phone>>,
    /// One save at a time, each of the list as it is by then.
    saving: Mutex<()>,
    code: Mutex<Option<Code>>,
    sessions: Mutex<Vec<Session>>,
    /// Where this computer is reached, as it's typed on a phone that doesn't list it.
    reached_at: Mutex<Vec<String>>,
    /// Whether the app keeps the listening history: off, it's shared with no phone.
    keeps_plays: AtomicBool,
    /// One long sum at a time (`compute`).
    sums: Arc<Semaphore>,
    state: watch::Sender<State>,
    events: Sender<Event>,
    wake: Box<dyn Fn() + Send + Sync>,
    /// Where the song playing is (ms), while one plays.
    position: Box<dyn Fn() -> Option<u64> + Send + Sync>,
    relay_status: Arc<Mutex<RelayStatus>>,
}

/// What a click changes in the credential store is written by a thread of its own, one after
/// the other: the store can take its time, and the window doesn't wait for it.
mod saves {
    use std::sync::LazyLock;
    use std::time::Duration;

    use crossbeam_channel::{Sender, bounded, unbounded};

    type Save = Box<dyn FnOnce() + Send>;

    /// `None`: there's no such thread to be had.
    static WAITING: LazyLock<Option<Sender<Save>>> = LazyLock::new(|| {
        let (tx, saves) = unbounded::<Save>();
        let thread = std::thread::Builder::new().name("link-saves".into()).spawn(move || saves.iter().for_each(|save| save()));
        thread.inspect_err(|e| log::warn!("link: {e}")).is_ok().then_some(tx)
    });

    pub fn later(save: impl FnOnce() + Send + 'static) {
        match &*WAITING {
            Some(saves) => {
                let _ = saves.send(Box::new(save));
            }
            None => save(),
        }
    }

    /// Wait until all that was to be saved is, for this long at most. Not from a save itself.
    pub fn done(within: Duration) {
        let (tx, done) = bounded(1);
        later(move || {
            let _ = tx.send(());
        });
        let _ = done.recv_timeout(within);
    }
}

/// Wait a little for what's still to be saved, as the app closes.
pub fn saved(within: Duration) {
    saves::done(within);
}

/// Numbers for connections and codes, never used twice in a run.
fn serial() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
        (self.wake)();
    }

    fn load_phones(&self) {
        // Switched off and on again, it may not all be there yet.
        saves::done(Duration::MAX);
        let Some(bytes) = self.data_dir.as_ref().and_then(|dir| crate::vault::get(VAULT, dir)) else { return };
        match serde_json::from_slice::<Vec<Phone>>(&bytes) {
            Ok(mut list) => {
                // One paired later than now did so before this computer's clock was put right:
                // what changes until then would count as from before that.
                let now = crate::unix_ms();
                for p in &mut list {
                    (p.added, p.sources_since, p.plays_since) = (p.added.min(now), p.sources_since.min(now), p.plays_since.min(now));
                }
                *lock(&self.phones) = list;
            }
            Err(_) => log::warn!("link: the saved phones can't be read, starting with none"),
        }
    }

    fn save_phones(&self) -> anyhow::Result<()> {
        let Some(dir) = &self.data_dir else { return Ok(()) };
        let _one = lock(&self.saving);
        let bytes = serde_json::to_vec(&*lock(&self.phones))?;
        crate::vault::set(VAULT, dir, &bytes)
    }

    /// The code to pair with, and its number; or what to answer when there's none.
    fn code(&self) -> Result<(u64, String), &'static str> {
        match &*lock(&self.code) {
            Some(c) if c.tries >= TRIES => Err("tries"),
            Some(c) if c.until.is_none_or(|t| Instant::now() < t) => Ok((c.serial, c.digits.clone())),
            _ => Err("closed"),
        }
    }

    /// Count a try at code `serial`, just before our proof goes out. All of a code's tries
    /// may be under way at once, and there are still only five.
    fn count_try(&self, serial: u64) -> Result<(), &'static str> {
        match &mut *lock(&self.code) {
            Some(c) if c.serial != serial => Err("closed"),
            Some(c) if c.tries >= TRIES => Err("tries"),
            Some(c) => {
                c.tries += 1;
                Ok(())
            }
            None => Err("closed"),
        }
    }

    /// The phone proved it has the code: it's used up. False if it's gone meanwhile (the
    /// dialog closed, or another phone was quicker).
    fn use_code(&self, serial: u64) -> bool {
        lock(&self.code).take_if(|c| c.serial == serial).is_some()
    }

    /// Keep a phone that paired, in place of one with its id. Not saved, it's as it was: the
    /// phone isn't told that it paired, and goes on with the key it had.
    fn add_phone(&self, phone: Phone) -> anyhow::Result<()> {
        let id = phone.id.clone();
        // One connected with the key from before isn't it any more.
        lock(&self.sessions).retain(|s| s.phone != id);
        let before = {
            let mut phones = lock(&self.phones);
            let before = phones.iter().position(|p| p.id == id).map(|at| phones.remove(at));
            phones.push(phone);
            before
        };
        self.save_phones().inspect_err(|_| {
            let mut phones = lock(&self.phones);
            phones.retain(|p| p.id != id);
            phones.extend(before);
        })
    }

    /// The key a phone paired with, and what's shared with it.
    fn known(&self, id: &str) -> Option<Known> {
        let phones = lock(&self.phones);
        let phone = phones.iter().find(|p| p.id == id)?;
        Some(Known {
            key: BASE64.decode(&phone.key).ok().filter(|k| k.len() == 32)?,
            share_sources: phone.share_sources,
            share_plays: phone.share_plays && self.keeps_plays.load(Ordering::Acquire),
        })
    }

    /// The listening history is switched on or off. The connections of the phones it's shared
    /// with end, and the next ones say so from the start.
    fn keep_plays(&self, on: bool) {
        let mut sessions = lock(&self.sessions);
        if self.keeps_plays.swap(on, Ordering::AcqRel) == on {
            return;
        }
        let phones = lock(&self.phones);
        sessions.retain(|s| !phones.iter().any(|p| p.id == s.phone && p.share_plays));
    }

    /// A phone proved itself: its connection takes the place of any it had. `sources` and `plays`:
    /// both sides share theirs in it. They start anew if they weren't in the one before. `None` if
    /// it was forgotten, or sharing either with it changed, while it did.
    fn begin(&self, id: &str, name: &str, known: &Known, sources: bool, plays: bool) -> Option<Begun> {
        let (out, to_send) = mpsc::unbounded_channel();
        let (open, closed) = oneshot::channel();
        let serial = serial();
        let mut sessions = lock(&self.sessions);
        if self.known(id).as_ref() != Some(known) {
            return None;
        }
        self.seen(id, Some(name));
        let since = {
            let mut phones = lock(&self.phones);
            let phone = phones.iter_mut().find(|p| p.id == id)?;
            phone.sources_since = match (sources, phone.sources_since) {
                (false, _) => 0,
                (true, 0) => crate::unix_ms(),
                (true, since) => since,
            };
            // With the history switched off here, it's left as it was for when it's on again.
            if self.keeps_plays.load(Ordering::Acquire) {
                phone.plays_since = match (plays, phone.plays_since) {
                    (false, _) => 0,
                    (true, 0) => crate::unix_ms(),
                    (true, since) => since,
                };
            }
            Since { paired: phone.added, sources: phone.sources_since, plays: phone.plays_since }
        };
        sessions.retain(|s| s.phone != id);
        let waiting = Arc::<AtomicUsize>::default();
        sessions.push(Session { phone: id.to_owned(), serial, out, waiting: waiting.clone(), _open: open });
        Some(Begun { serial, since, to_send, waiting, closed })
    }

    fn hang_up(&self, serial: u64) {
        lock(&self.sessions).retain(|s| s.serial != serial);
    }

    /// Note that a phone is, or just was, here.
    fn seen(&self, id: &str, name: Option<&str>) {
        if let Some(p) = lock(&self.phones).iter_mut().find(|p| p.id == id) {
            p.last_seen = crate::unix_secs();
            if let Some(name) = name {
                name.clone_into(&mut p.name);
            }
        }
    }
}

/// The app's hold on it.
pub struct Link {
    running: Option<(Arc<Shared>, oneshot::Sender<()>, std::thread::JoinHandle<()>)>,
    events: Receiver<Event>,
    event_tx: Sender<Event>,
    /// What `keep_plays` was last told, to start with.
    keeps_plays: bool,
    relay_url: Mutex<Option<String>>,
    relay_tx: watch::Sender<Option<String>>,
    relay_status: Arc<Mutex<RelayStatus>>,
}

impl Default for Link {
    fn default() -> Self {
        let (event_tx, events) = unbounded();
        let (relay_tx, _) = watch::channel(None);
        Self { running: None, events, event_tx, keeps_plays: false, relay_url: Mutex::new(None), relay_tx, relay_status: Arc::new(Mutex::new(RelayStatus::Off)) }
    }
}

impl Link {
    pub fn set_relay(&self, url: Option<String>) {
        *lock(&self.relay_url) = url.clone();
        self.relay_tx.send_replace(url);
    }

    pub fn relay_status(&self) -> RelayStatus {
        lock(&self.relay_status).clone()
    }

    pub fn desktop_id(&self) -> Option<String> {
        self.shared().map(|s| s.id.clone())
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Listen until [`Self::stop`], as the computer `id`. `position`: where the song playing
    /// is (ms), while one plays.
    pub fn start(&mut self, data_dir: PathBuf, id: String, wake: impl Fn() + Send + Sync + 'static, position: impl Fn() -> Option<u64> + Send + Sync + 'static) {
        if self.running.is_some() {
            return;
        }
        let shared = Arc::new(Shared {
            data_dir: Some(data_dir),
            id,
            name: computer_name(),
            phones: Mutex::default(),
            saving: Mutex::default(),
            code: Mutex::default(),
            sessions: Mutex::default(),
            reached_at: Mutex::default(),
            keeps_plays: AtomicBool::new(self.keeps_plays),
            sums: Arc::new(Semaphore::new(1)),
            state: watch::Sender::default(),
            events: self.event_tx.clone(),
            wake: Box::new(wake),
            position: Box::new(position),
            relay_status: self.relay_status.clone(),
        });
        let (stop, stopped) = oneshot::channel();
        self.relay_tx.send_replace(lock(&self.relay_url).clone());
        let relay_rx = self.relay_tx.subscribe();
        let theirs = shared.clone();
        let spawned = std::thread::Builder::new().name("link".into()).spawn(move || match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt.block_on(run(theirs, stopped, relay_rx)),
            Err(e) => log::warn!("link: {e}"),
        });
        match spawned {
            Ok(thread) => self.running = Some((shared, stop, thread)),
            Err(e) => log::warn!("link: {e}"),
        }
    }

    /// Every connection ends, nothing listens and nothing is advertised any more.
    pub fn stop(&mut self) {
        let _ = self.end();
    }

    /// The same as the app closes: it waits a little for the thread, which has the network told
    /// that this computer is gone, and saves when the phones were last here.
    pub fn quit(&mut self) {
        let Some(thread) = self.end() else { return };
        let until = Instant::now() + GOODBYE * 2;
        while !thread.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn end(&mut self) -> Option<std::thread::JoinHandle<()>> {
        let (shared, _stop, thread) = self.running.take()?;
        lock(&shared.code).take();
        for session in std::mem::take(&mut *lock(&shared.sessions)) {
            shared.seen(&session.phone, None);
        }
        Some(thread)
    }

    fn shared(&self) -> Option<&Shared> {
        self.running.as_ref().map(|(shared, ..)| &**shared)
    }

    pub fn drain(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// Whether connection `serial` still is: what one that ended asked for isn't done.
    pub fn is_open(&self, serial: u64) -> bool {
        self.shared().is_some_and(|s| lock(&s.sessions).iter().any(|s| s.serial == serial))
    }

    /// What's playing here now, to the phones it's for.
    pub fn publish(&self, state: State) {
        if let Some(shared) = self.shared() {
            shared.state.send_replace(state);
        }
    }

    /// Send a message to the phone at `serial`. One that takes nothing any more is cut off.
    pub fn send(&self, serial: u64, message: &Value) {
        let Some(shared) = self.shared() else { return };
        let text = message.to_string();
        if text.len() > LARGE {
            log::warn!("link: a message of {} bytes not sent, too long", text.len());
            return;
        }
        lock(&shared.sessions).retain(|s| s.serial != serial || s.send(text.clone()));
    }

    /// End the connection `serial`, as its phone is gone though the network didn't say so.
    pub fn hang_up(&self, serial: u64) {
        if let Some(shared) = self.shared() {
            shared.hang_up(serial);
        }
    }

    /// The paired phones, the one added first in front.
    pub fn phones(&self) -> Vec<PhoneInfo> {
        let Some(shared) = self.shared() else { return Vec::new() };
        let here: HashMap<String, u64> = lock(&shared.sessions).iter().map(|s| (s.phone.clone(), s.serial)).collect();
        lock(&shared.phones)
            .iter()
            .map(|p| PhoneInfo { id: p.id.clone(), name: p.name.clone(), last_seen: p.last_seen, share_sources: p.share_sources, share_plays: p.share_plays, here: here.get(&p.id).copied() })
            .collect()
    }

    /// Where this computer is reached, to type on a phone that doesn't list it.
    pub fn reached_at(&self) -> Vec<String> {
        self.shared().map(|s| lock(&s.reached_at).clone()).unwrap_or_default()
    }

    /// Whether any phone is paired.
    pub fn has_phones(&self) -> bool {
        self.shared().is_some_and(|s| !lock(&s.phones).is_empty())
    }

    /// Whether there's a phone the sources are shared with.
    pub fn shares_sources(&self) -> bool {
        self.shared().is_some_and(|s| lock(&s.phones).iter().any(|p| p.share_sources))
    }

    /// Whether there's a phone the listening history is shared with.
    pub fn shares_plays(&self) -> bool {
        self.shared().is_some_and(|s| lock(&s.phones).iter().any(|p| p.share_plays))
    }

    /// Forget a phone: its key goes, and its connection at once.
    pub fn forget(&self, id: &str) {
        let Some((shared, ..)) = &self.running else { return };
        let gone = {
            let mut phones = lock(&shared.phones);
            phones.iter().position(|p| p.id == id).map(|at| phones.remove(at))
        };
        let Some(phone) = gone else { return };
        lock(&shared.sessions).retain(|s| s.phone != id);
        log::info!("link: forgot phone {id}");
        let shared = shared.clone();
        saves::later(move || {
            if let Err(e) = shared.save_phones() {
                log::warn!("link: phones not saved: {e:#}");
                shared.emit(Event::NotForgotten { name: phone.name });
            }
        });
    }

    /// Share the sources with a phone or stop to. Its connection ends, and the next one says
    /// so from the start.
    pub fn share_sources(&self, id: &str, on: bool) {
        let Some((shared, ..)) = &self.running else { return };
        if let Some(p) = lock(&shared.phones).iter_mut().find(|p| p.id == id) {
            (p.share_sources, p.sources_since) = (on, 0);
        }
        lock(&shared.sessions).retain(|s| s.phone != id);
        let shared = shared.clone();
        saves::later(move || {
            if let Err(e) = shared.save_phones() {
                log::warn!("link: phones not saved: {e:#}");
            }
        });
    }

    /// Share the listening history with a phone or stop to. Its connection ends, and the next
    /// one says so from the start.
    pub fn share_plays(&self, id: &str, on: bool) {
        let Some((shared, ..)) = &self.running else { return };
        if let Some(p) = lock(&shared.phones).iter_mut().find(|p| p.id == id) {
            (p.share_plays, p.plays_since) = (on, 0);
        }
        lock(&shared.sessions).retain(|s| s.phone != id);
        let shared = shared.clone();
        saves::later(move || {
            if let Err(e) = shared.save_phones() {
                log::warn!("link: phones not saved: {e:#}");
            }
        });
    }

    /// Whether the app keeps the listening history, before it starts and whenever that changes.
    pub fn keep_plays(&mut self, on: bool) {
        self.keeps_plays = on;
        if let Some(shared) = self.shared() {
            shared.keep_plays(on);
        }
    }

    /// A new code to pair a phone with, in place of any before.
    pub fn new_code(&self) {
        let Some(shared) = self.shared() else { return };
        let code = digits().map(|digits| Code { digits, until: Some(Instant::now() + CODE_FOR), tries: 0, serial: serial() });
        *lock(&shared.code) = code;
    }

    /// The dev hook's code: this one, for as long as it takes, in place of a random one.
    #[cfg(debug_assertions)]
    pub fn fixed_code(&self, digits: &str) {
        let Some(shared) = self.shared() else { return };
        let mut code = lock(&shared.code);
        if code.as_ref().is_none_or(|c| c.until.is_some()) {
            *code = Some(Code { digits: digits.to_owned(), until: None, tries: 0, serial: serial() });
        }
    }

    /// The code isn't on show any more, so it's no good any more either.
    pub fn drop_code(&self) {
        if let Some(shared) = self.shared() {
            lock(&shared.code).take();
        }
    }

    /// The code on show: `None` when there's none (it was used).
    pub fn code(&self) -> Option<CodeNow> {
        let code = lock(&self.shared()?.code);
        let c = code.as_ref()?;
        let left = c.until.map_or(CODE_FOR, |t| t.saturating_duration_since(Instant::now()));
        Some(if c.tries >= TRIES || left.is_zero() { CodeNow::Out } else { CodeNow::Good { digits: c.digits.clone(), left } })
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Six random digits, each code as likely as the next.
fn digits() -> Option<String> {
    const CODES: u32 = 1_000_000;
    loop {
        let n = getrandom::u32().inspect_err(|e| log::warn!("link: no randomness for a code: {e}")).ok()?;
        if n < u32::MAX - u32::MAX % CODES {
            return Some(format!("{:06}", n % CODES));
        }
    }
}

/// What this computer is called, for the phone's list.
fn computer_name() -> String {
    #[cfg(windows)]
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    #[cfg(unix)]
    let name = {
        let mut buf = [0u8; 256];
        // SAFETY: it writes at most the length it's given.
        let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
        let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
        let name = if ok { String::from_utf8_lossy(&buf[..len]).into_owned() } else { std::fs::read_to_string("/etc/hostname").unwrap_or_default() };
        name.trim().trim_end_matches(".local").to_owned()
    };
    Some(shown_name(&name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Computer".to_owned())
}

/// A device's name, fit to show.
fn shown_name(name: &str) -> String {
    crate::sources::shown(name, 40)
}

// ---- the thread ----

async fn run(shared: Arc<Shared>, stop: oneshot::Receiver<()>, relay_rx: watch::Receiver<Option<String>>) {
    // The credential store can take its time, or ask something first.
    shared.load_phones();
    // They're in the list from now on, and what's kept the same with them is looked at.
    (shared.wake)();
    let (all, unproven) = (Arc::new(Semaphore::new(CONNECTIONS)), Arc::new(Semaphore::new(UNPROVEN)));
    let listen = async {
        let Some(listener) = bind().await else { return };
        let port = listener.local_addr().map_or(PORT, |a| a.port());
        log::info!("link: listening on port {port}");
        // Neither ends by itself. Gone with this, and with it the advertising.
        tokio::join!(accept(listener, shared.clone(), all.clone(), unproven.clone()), advertise(&shared, port));
    };
    let relay_shared = shared.clone();
    let relay = relay::run_relay(relay_shared, all.clone(), unproven.clone(), relay_rx);
    tokio::select! {
        // Stopped, or the app's side of it dropped.
        _ = stop => {}
        _ = async { tokio::join!(listen, relay); } => {}
    }
    *lock(&shared.relay_status) = RelayStatus::Off;
    (shared.wake)();
    // When the ones still connected were last here.
    if !lock(&shared.phones).is_empty()
        && let Err(e) = shared.save_phones()
    {
        log::warn!("link: phones not saved: {e:#}");
    }
    log::info!("link: stopped");
}

/// The usual port, or any free one. Not at the first refusal: the thread before this one may
/// still be letting go of it.
async fn bind() -> Option<TcpListener> {
    for _ in 0..4 {
        match TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).await {
            Ok(l) => return Some(l),
            Err(_) => sleep(Duration::from_millis(250)).await,
        }
    }
    TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await.inspect_err(|e| log::warn!("link: can't listen: {e}")).ok()
}

/// This computer's addresses that a phone may reach it at. `None`: they can't be told.
fn addresses() -> Option<Vec<Ipv4Addr>> {
    let found = if_addrs::get_if_addrs().inspect_err(|e| log::debug!("link: {e}")).ok()?;
    let up = found.iter().filter(|i| i.is_oper_up() && !i.is_p2p());
    let v4 = up.filter_map(|i| match i.ip() {
        IpAddr::V4(ip) => Some((i.name.as_str(), ip)),
        IpAddr::V6(_) => None,
    });
    Some(reachable(v4, way_out()))
}

/// The address this computer goes to the internet by. Nothing is sent to find out.
fn way_out() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Set aside for documentation (RFC 5737): it's nobody's.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    }
}

/// Of the addresses `found`, each with its adapter's name, the ones a phone on the same
/// network may reach, the likeliest (`main`) first. Only from home networks is anyone let in
/// (`sources::nearby`), and a virtual machine's network has no phones on it, unless it's how
/// this computer itself gets out.
fn reachable<'a>(found: impl Iterator<Item = (&'a str, Ipv4Addr)>, main: Option<Ipv4Addr>) -> Vec<Ipv4Addr> {
    const VIRTUAL: [&str; 10] = ["vethernet", "virtualbox", "vboxnet", "vmware", "vmnet", "virbr", "docker", "podman", "br-", "veth"];
    let mut all: Vec<Ipv4Addr> = Vec::new();
    for (name, ip) in found {
        let name = name.to_ascii_lowercase();
        let real = Some(ip) == main || !VIRTUAL.iter().any(|v| name.starts_with(v));
        if (ip.is_private() || cgnat(ip)) && real && !all.contains(&ip) {
            all.push(ip);
        }
    }
    all.sort_by_key(|ip| Some(*ip) != main);
    all.truncate(ADDRESSES);
    all
}

fn cgnat(ip: Ipv4Addr) -> bool {
    ip.octets()[0] == 100 && (64..=127).contains(&ip.octets()[1])
}

fn allowed_peer(ip: IpAddr) -> bool {
    crate::sources::nearby(ip) || matches!(ip, IpAddr::V4(v4) if cgnat(v4))
}

/// Has this computer in the phones' lists, with the addresses it has. When those change it's
/// a new advert, on a socket of its own: an adapter that just came up has a stand-in address
/// (169.254.x.x) until its network gives it one, and the old socket can then neither leave
/// that network nor join it again (Windows), so nobody on it would find this computer.
async fn advertise(shared: &Shared, port: u16) {
    let mut told: Option<(Vec<Ipv4Addr>, Option<Advert>)> = None;
    loop {
        let now = addresses().or_else(|| told.is_none().then(Vec::new));
        if let Some(now) = now.filter(|now| told.as_ref().is_none_or(|(then, _)| then != now)) {
            // The old one's goodbye comes first. The connections don't wait for it.
            let old = told.take();
            let _ = tokio::task::spawn_blocking(move || drop(old)).await;
            log::info!("link: phones are told {} addresses", now.len());
            *lock(&shared.reached_at) = now.iter().map(|ip| if port == PORT { ip.to_string() } else { format!("{ip}:{port}") }).collect();
            told = Some((now.clone(), Advert::new(shared, port, &now)));
        }
        sleep(LOOK).await;
    }
}

/// What the advert says besides the name and the port: this computer's id, and all its
/// addresses, as a phone may be given only one of them, and not the one it can reach.
fn advert_says(id: &str, addresses: &[Ipv4Addr]) -> Vec<(&'static str, String)> {
    let mut says = vec![("v", "1".to_owned()), ("id", id.to_owned())];
    if !addresses.is_empty() {
        says.push(("a", addresses.iter().map(Ipv4Addr::to_string).collect::<Vec<_>>().join(",")));
    }
    says
}

/// This computer in the phones' lists, for as long as it's held.
struct Advert(mdns_sd::ServiceDaemon);

impl Advert {
    fn new(shared: &Shared, port: u16, addresses: &[Ipv4Addr]) -> Option<Self> {
        let warn = |e: &mdns_sd::Error| log::warn!("link: phones won't find this computer by themselves: {e}");
        let advert = Self(mdns_sd::ServiceDaemon::new().inspect_err(warn).ok()?);
        // It's IPv4 that's listened on, and nothing on this computer is looking.
        let _ = advert.0.disable_interface(vec![mdns_sd::IfKind::IPv6, mdns_sd::IfKind::LoopbackV4]);
        // A label is 63 bytes at most.
        let mut name = shared.name.clone();
        while name.len() > 60 {
            name.pop();
        }
        let txt = advert_says(&shared.id, addresses);
        let info = mdns_sd::ServiceInfo::new(SERVICE, &name, &format!("aeri-{}.local.", shared.id), "", port, &txt[..]).inspect_err(warn).ok()?;
        advert.0.register(info.enable_addr_auto()).inspect_err(warn).ok()?;
        Some(advert)
    }
}

impl Drop for Advert {
    fn drop(&mut self) {
        // Without its goodbye, which goes out before the answer, phones would list this computer
        // for more than an hour.
        if let Ok(gone) = self.0.shutdown() {
            let _ = gone.recv_timeout(GOODBYE);
        }
    }
}

/// How many lines the log has this minute.
struct Lines {
    said: u32,
    since: Instant,
}

impl Lines {
    /// Whether there may be another.
    fn another(&mut self, now: Instant) -> bool {
        if now.duration_since(self.since) >= Duration::from_secs(60) {
            *self = Self { said: 0, since: now };
        }
        self.said += 1;
        self.said <= LINES
    }

    /// Notes that a connection came in and was turned away. What's too much for the log is
    /// only in one made more talkative.
    fn turned_away(lines: &Mutex<Self>, why: impl std::fmt::Display) {
        let level = if lock(lines).another(Instant::now()) { log::Level::Info } else { log::Level::Debug };
        log::log!(level, "link: a connection came in and was turned away: {why}");
    }
}

async fn accept(listener: TcpListener, shared: Arc<Shared>, all: Arc<Semaphore>, unproven: Arc<Semaphore>) {
    let lines = Arc::new(Mutex::new(Lines { said: 0, since: Instant::now() }));
    // Dropped with this, and every connection with it.
    let mut open = tokio::task::JoinSet::new();
    loop {
        let (stream, peer) = tokio::select! {
            got = listener.accept() => match got {
                Ok(got) => got,
                // One that was gone again by now, or no room for more: not to be asked in a loop.
                Err(e) => {
                    log::debug!("link: {e}");
                    sleep(Duration::from_millis(200)).await;
                    continue;
                }
            },
            Some(_) = open.join_next() => continue,
        };
        if !allowed_peer(peer.ip()) {
            Lines::turned_away(&lines, "from outside the network");
            continue;
        }
        let Some((place, trial)) = all.clone().try_acquire_owned().ok().zip(unproven.clone().try_acquire_owned().ok()) else {
            Lines::turned_away(&lines, "too many already");
            // Only so many are told: the rest find it closed.
            if open.len() < 2 * CONNECTIONS {
                open.spawn(turn_away(stream));
            }
            continue;
        };
        let (shared, lines) = (shared.clone(), lines.clone());
        open.spawn(async move {
            if let Err(e) = serve(stream, shared, trial).await {
                Lines::turned_away(&lines, e);
            }
            drop(place);
        });
    }
}

/// Tells one that's too many so. What it says is read until it hangs up: closing with some of
/// it unread would take back the answer.
async fn turn_away<S>(mut stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut busy = PREAMBLE.to_vec();
    busy.extend_from_slice(&frame(&json!({ "t": "no", "code": "busy" }).to_string()));
    let told = async {
        stream.write_all(&busy).await?;
        stream.shutdown().await?;
        let mut said = [0u8; 1024];
        while stream.read(&mut said).await? > 0 {}
        Ok::<(), std::io::Error>(())
    };
    let _ = timeout(AWAY, told).await;
}

/// Why a connection ended.
#[derive(Debug, PartialEq)]
enum End {
    /// Not Aeri, or not saying what it should.
    NotAeri,
    /// A message of a size it may not have, or not a JSON object.
    Garbled,
    /// A block that doesn't open.
    Unsealed,
    /// It took too long, or said nothing any more.
    Silent,
    /// It hung up.
    Gone,
    /// Sent away, for this reason.
    Refused(&'static str),
    /// From here: forgotten, replaced, or Link switched off.
    Closed,
    Io(std::io::ErrorKind),
    Failed(&'static str),
}

impl std::fmt::Display for End {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            End::NotAeri => f.write_str("not a phone with Aeri"),
            End::Garbled => f.write_str("a message that can't be read"),
            End::Unsealed => f.write_str("a block that doesn't open"),
            End::Silent => f.write_str("no word from the other side"),
            End::Gone => f.write_str("the other side hung up"),
            End::Refused(code) => write!(f, "refused ({code})"),
            End::Closed => f.write_str("closed here"),
            End::Io(kind) => write!(f, "{kind}"),
            End::Failed(what) => f.write_str(what),
        }
    }
}

impl From<std::io::Error> for End {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::BrokenPipe => End::Gone,
            kind => End::Io(kind),
        }
    }
}

impl From<tokio::time::error::Elapsed> for End {
    fn from(_: tokio::time::error::Elapsed) -> Self {
        End::Silent
    }
}

type Said = Map<String, Value>;

/// A connection, until it ends. `Err`: it didn't get to pair or to prove itself, for this
/// reason.
async fn serve(stream: TcpStream, shared: Arc<Shared>, trial: OwnedSemaphorePermit) -> Result<(), End> {
    let _ = stream.set_nodelay(true);
    let (read, write) = stream.into_split();
    serve_parts(LinkRead::Tcp(read), LinkWrite::Tcp(write), shared, trial).await
}

enum LinkRead {
    Tcp(OwnedReadHalf),
    Relay(tokio::io::ReadHalf<tokio::io::DuplexStream>),
}

impl AsyncRead for LinkRead {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        match &mut *self {
            Self::Tcp(read) => Pin::new(read).poll_read(cx, buf),
            Self::Relay(read) => Pin::new(read).poll_read(cx, buf),
        }
    }
}

enum LinkWrite {
    Tcp(OwnedWriteHalf),
    Relay(tokio::io::WriteHalf<tokio::io::DuplexStream>),
}

impl AsyncWrite for LinkWrite {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        match &mut *self {
            Self::Tcp(write) => Pin::new(write).poll_write(cx, buf),
            Self::Relay(write) => Pin::new(write).poll_write(cx, buf),
        }
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match &mut *self {
            Self::Tcp(write) => Pin::new(write).poll_flush(cx),
            Self::Relay(write) => Pin::new(write).poll_flush(cx),
        }
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match &mut *self {
            Self::Tcp(write) => Pin::new(write).poll_shutdown(cx),
            Self::Relay(write) => Pin::new(write).poll_shutdown(cx),
        }
    }
}

async fn serve_parts(mut read: LinkRead, mut write: LinkWrite, shared: Arc<Shared>, trial: OwnedSemaphorePermit) -> Result<(), End> {
    let until = Instant::now() + HANDSHAKE;
    let first = timeout_at(until, async {
        write.write_all(&PREAMBLE).await?;
        let mut theirs = [0u8; PREAMBLE.len()];
        read.read_exact(&mut theirs).await?;
        if theirs != PREAMBLE {
            return Err(End::NotAeri);
        }
        hear_plain(&mut read).await
    })
    .await??;
    match first.get("t").and_then(Value::as_str) {
        Some("pair") => timeout_at(until, pair_phone(&first, &mut read, &mut write, &shared)).await?,
        Some("open") => {
            let link = timeout_at(until, open(&first, read, write, &shared)).await??;
            drop(trial);
            talk(link, &shared).await
        }
        _ => Err(End::NotAeri),
    }
}

/// `text` with its length in front, as it goes over the wire.
fn frame(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + text.len());
    out.extend_from_slice(&(text.len() as u32).to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

fn object(bytes: &[u8]) -> Result<Said, End> {
    match serde_json::from_slice(bytes) {
        Ok(Value::Object(said)) => Ok(said),
        _ => Err(End::Garbled),
    }
}

/// A message before there are keys.
async fn hear_plain(read: &mut LinkRead) -> Result<Said, End> {
    let len = read.read_u32().await? as usize;
    if len == 0 || len > SMALL {
        return Err(End::Garbled);
    }
    let mut bytes = vec![0; len];
    read.read_exact(&mut bytes).await?;
    object(&bytes)
}

async fn say_plain(write: &mut LinkWrite, message: Value) -> Result<(), End> {
    Ok(write.write_all(&frame(&message.to_string())).await?)
}

/// Sends a connection away, saying why. Nothing else is told: no name, no version.
async fn refuse(write: &mut LinkWrite, code: &'static str) -> End {
    let _ = say_plain(write, json!({ "t": "no", "code": code })).await;
    let _ = write.shutdown().await;
    End::Refused(code)
}

/// The bytes in field `key`, if there are as many as there should be.
fn bytes(said: &Said, key: &str, len: std::ops::RangeInclusive<usize>) -> Result<Vec<u8>, End> {
    said.get(key).and_then(Value::as_str).and_then(|s| BASE64.decode(s).ok()).filter(|b| len.contains(&b.len())).ok_or(End::Garbled)
}

/// Whether a handshake is of the version that's spoken here. Another may mean something else
/// by the same fields.
fn same_version(said: &Said) -> Result<(), End> {
    if said.get("v").and_then(Value::as_u64) == Some(1) { Ok(()) } else { Err(End::NotAeri) }
}

fn phone_id(said: &Said) -> Result<String, End> {
    said.get("id").and_then(Value::as_str).filter(|id| valid_id(id)).map(str::to_owned).ok_or(End::Garbled)
}

fn phone_name(said: &Said) -> String {
    let name = shown_name(said.get("name").and_then(Value::as_str).unwrap_or_default());
    if name.is_empty() { "Phone".to_owned() } else { name }
}

/// Whether two secrets are the same, in a time that doesn't tell how much of them is.
fn same(a: &[u8], b: &[u8]) -> bool {
    use sha2::{Digest, Sha512};
    // Of the hashes, which a guess can't be steered towards byte by byte.
    let (a, b) = (Sha512::digest(a), Sha512::digest(b));
    std::hint::black_box(a.iter().zip(&b).fold(0, |d, (x, y)| d | (x ^ y))) == 0
}

/// 32 random bytes. Not in an array: moved, that would leave a copy behind that isn't wiped.
fn random() -> Result<Vec<u8>, End> {
    let mut out = vec![0; 32];
    getrandom::fill(&mut out).map_err(|_| End::Failed("no randomness"))?;
    Ok(out)
}

/// Overwrites a secret that's done with, as far as that goes.
fn wipe(secret: &mut [u8]) {
    secret.fill(0);
    std::hint::black_box(secret);
}

/// The long sums, off the thread the other connections are served on. One at a time: who has
/// seen a phone's id go by can have them done over and over, and that shouldn't take more
/// than one processor.
async fn compute<T: Send + 'static>(shared: &Shared, sum: impl FnOnce() -> T + Send + 'static) -> Result<T, End> {
    let turn = shared.sums.clone().acquire_owned().await.map_err(|_| End::Closed)?;
    let done = tokio::task::spawn_blocking(move || {
        // Over when the sum is, even if nobody waits for it any more.
        let _turn = turn;
        sum()
    });
    done.await.map_err(|_| End::Failed("a computation failed"))
}

/// The key two devices keep: `srp_key` is what the pairing came to.
fn pair_key(srp_key: &[u8], phone: &str, desktop: &str) -> [u8; 32] {
    pair::derive(srp_key, format!("{phone}{desktop}").as_bytes(), b"aeri-link pair")
}

async fn pair_phone(first: &Said, read: &mut LinkRead, write: &mut LinkWrite, shared: &Shared) -> Result<(), End> {
    same_version(first)?;
    let (id, name) = (phone_id(first)?, phone_name(first));
    let (salt, b_pub) = (bytes(first, "salt", 16..=16)?, bytes(first, "B", 1..=384)?);
    let (code, digits) = match shared.code() {
        Ok(code) => code,
        Err(why) => return Err(refuse(write, why).await),
    };
    let mut secret = random()?;
    let proofs = compute(shared, move || {
        let proofs = pair::srp_client(USER, digits.as_bytes(), &salt, &b_pub, &secret);
        wipe(&mut secret);
        proofs
    })
    .await?;
    let mut proofs = proofs.ok_or(End::Garbled)?;
    if let Err(why) = shared.count_try(code) {
        return Err(refuse(write, why).await);
    }
    log::info!("link: phone {id} tries the code");
    say_plain(write, json!({ "t": "pair", "v": 1, "id": shared.id, "name": shared.name, "A": BASE64.encode(&proofs.a_pub), "M1": BASE64.encode(&proofs.m1) })).await?;
    let theirs = hear_plain(read).await?;
    if theirs.get("t").and_then(Value::as_str) != Some("pair") || !same(&bytes(&theirs, "M2", 64..=64)?, &proofs.m2) {
        return Err(End::Failed("a wrong proof"));
    }
    let mut key = pair_key(&proofs.key, &id, &shared.id);
    wipe(&mut proofs.key);
    if !shared.use_code(code) {
        return Err(refuse(write, "closed").await);
    }
    let phone = Phone { id: id.clone(), name: name.clone(), key: BASE64.encode(key), added: crate::unix_ms(), last_seen: crate::unix_secs(), share_sources: false, sources_since: 0, share_plays: false, plays_since: 0 };
    wipe(&mut key);
    if let Err(e) = shared.add_phone(phone) {
        log::warn!("link: phone {id} not saved: {e:#}");
        return Err(End::Failed("the phone couldn't be saved"));
    }
    log::info!("link: paired with phone {id}");
    shared.emit(Event::Paired { name });
    say_plain(write, json!({ "t": "pair", "ok": true })).await?;
    let _ = write.shutdown().await;
    Ok(())
}

// ---- a session ----

/// Our half of the fresh exchange: g^r.
fn half(r: &[u8]) -> Vec<u8> {
    let (n, g) = pair::group();
    pair::pad(&g.modpow(&BigUint::from_bytes_be(r), n), 384)
}

/// What the two halves come to, `theirs` being the phone's. `None` for one that would make
/// it come to the same whatever ours is.
fn meet(r: &[u8], theirs: &[u8]) -> Option<Vec<u8>> {
    let (n, _) = pair::group();
    let one = BigUint::from(1u32);
    let e = BigUint::from_bytes_be(theirs) % n;
    if e == BigUint::ZERO || e == one || e == n - &one {
        return None;
    }
    Some(pair::pad(&e.modpow(&BigUint::from_bytes_be(r), n), 384))
}

/// One side of a session's start: its random number and its half of the exchange.
struct Start {
    n: Vec<u8>,
    e: Vec<u8>,
}

/// The two keys: what the phone writes with, and what this computer does.
fn session_keys(pair_key: &[u8], dh: &[u8], phone: &Start, desktop: &Start) -> ([u8; 32], [u8; 32]) {
    let mut ikm = [pair_key, dh].concat();
    let salt = [&phone.n[..], &desktop.n].concat();
    let key = |way: &[u8]| pair::derive(&ikm, &salt, &[way, &phone.e, &desktop.e].concat());
    let keys = (key(b"aeri-link p2d"), key(b"aeri-link d2p"));
    wipe(&mut ikm);
    keys
}

/// What's heard from a phone, once there are keys.
struct Ear {
    read: LinkRead,
    cipher: Cipher,
    raw: Vec<u8>,
    plain: Vec<u8>,
}

impl Ear {
    async fn hear(&mut self) -> Result<Said, End> {
        loop {
            if let Some(said) = self.next()? {
                return Ok(said);
            }
            self.raw.reserve(8192);
            if self.read.read_buf(&mut self.raw).await? == 0 {
                return Err(End::Gone);
            }
            self.cipher.open(&mut self.raw, &mut self.plain).map_err(|()| End::Unsealed)?;
        }
    }

    /// The first whole message that has come.
    fn next(&mut self) -> Result<Option<Said>, End> {
        let Some(len) = self.plain.first_chunk::<4>() else { return Ok(None) };
        let len = u32::from_be_bytes(*len) as usize;
        if len == 0 || len > LARGE {
            return Err(End::Garbled);
        }
        if self.plain.len() < 4 + len {
            return Ok(None);
        }
        let said = object(&self.plain[4..4 + len])?;
        self.plain.drain(..4 + len);
        // Not a megabyte held on to for one long message.
        self.plain.shrink_to(64 * 1024);
        Ok(Some(said))
    }
}

/// What's said to a phone, once there are keys.
struct Mouth {
    write: LinkWrite,
    cipher: Cipher,
    last: Instant,
}

impl Mouth {
    async fn say(&mut self, text: &str) -> Result<(), End> {
        let sealed = self.cipher.seal(&frame(text));
        timeout(SENDING, self.write.write_all(&sealed)).await??;
        self.last = Instant::now();
        Ok(())
    }
}

/// What both sides of a session said they do.
#[derive(Clone, Debug, Default, PartialEq)]
struct Caps {
    remote: bool,
    play: bool,
    /// The phone counts by the speed the state has. Without it, always as at 1x.
    speed: bool,
    /// The phone takes over what plays when it's asked to.
    come: bool,
    /// Each controls the other, not only the phone this computer. Only with `remote` and `play`.
    control: bool,
    kinds: Vec<Kind>,
    /// How far the phone's clock is ahead of this computer's (ms).
    ahead: i64,
}

/// A phone that has proven itself.
struct Proven {
    ear: Ear,
    mouth: Mouth,
    id: String,
    name: String,
    known: Known,
    caps: Caps,
}

async fn open(first: &Said, read: LinkRead, mut write: LinkWrite, shared: &Shared) -> Result<Proven, End> {
    same_version(first)?;
    let id = phone_id(first)?;
    let theirs = Start { n: bytes(first, "n", 32..=32)?, e: bytes(first, "e", 384..=384)? };
    let Some(known) = shared.known(&id) else { return Err(refuse(&mut write, "unpaired").await) };
    let (mut r, n) = (random()?, random()?);
    let mut key = known.key.clone();
    let (ours, keys) = compute(shared, move || {
        let ours = Start { n, e: half(&r) };
        let keys = meet(&r, &theirs.e).map(|mut dh| {
            let keys = session_keys(&key, &dh, &theirs, &ours);
            wipe(&mut dh);
            keys
        });
        wipe(&mut r);
        wipe(&mut key);
        (ours, keys)
    })
    .await?;
    let (p2d, d2p) = keys.ok_or(End::Garbled)?;
    say_plain(&mut write, json!({ "t": "open", "v": 1, "id": shared.id, "n": BASE64.encode(&ours.n), "e": BASE64.encode(&ours.e) })).await?;
    // Each way has a count of its own, so two of them, each used one way, are one.
    let mut mouth = Mouth { write, cipher: Cipher::with(d2p, p2d), last: Instant::now() };
    let mut ear = Ear { read, cipher: Cipher::with(d2p, p2d), raw: Vec::new(), plain: Vec::new() };
    let mut caps = vec!["remote", "play", "speed", "come", "control"];
    caps.extend(Kind::ALL.into_iter().filter(|k| match k {
        Kind::Sources => known.share_sources,
        Kind::Plays => known.share_plays,
        _ => true,
    }).map(Kind::key));
    let hello = json!({ "t": "hello", "app": "desktop", "ver": env!("CARGO_PKG_VERSION"), "name": shared.name, "now": crate::unix_ms(), "caps": caps });
    mouth.say(&hello.to_string()).await?;
    // Nothing counts until the phone's own hello has opened: only then is it who it says.
    let hello = loop {
        let said = ear.hear().await?;
        if said.get("t").and_then(Value::as_str) == Some("hello") {
            break said;
        }
    };
    let theirs: Vec<&str> = hello.get("caps").and_then(Value::as_array).map(|c| c.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let both = |cap: &str| caps.contains(&cap) && theirs.contains(&cap);
    let clock = hello.get("now").and_then(Value::as_i64).unwrap_or_default();
    let ahead = clock.saturating_sub_unsigned(crate::unix_ms());
    let (remote, play) = (both("remote"), both("play"));
    let caps = Caps { remote, play, speed: both("speed"), come: play && both("come"), control: remote && play && both("control"), kinds: Kind::ALL.into_iter().filter(|k| both(k.key())).collect(), ahead };
    let name = phone_name(&hello);
    Ok(Proven { ear, mouth, id, name, known, caps })
}

/// A session, until it ends.
async fn talk(link: Proven, shared: &Arc<Shared>) -> Result<(), End> {
    let Proven { mut ear, mut mouth, id, name, known, caps } = link;
    let mut state = shared.state.subscribe();
    let Begun { serial, since, mut to_send, waiting, closed } = shared.begin(&id, &name, &known, caps.kinds.contains(&Kind::Sources), caps.kinds.contains(&Kind::Plays)).ok_or(End::Closed)?;
    drop(known);
    log::info!("link: phone {id} connected ({} kinds shared)", caps.kinds.len());
    keep_phones(shared);
    shared.emit(Event::Open { serial, id: id.clone(), name, kinds: caps.kinds.clone(), since, speed: caps.speed, comes: caps.come, control: caps.control });
    let end = tokio::select! {
        end = listen(&mut ear, &caps, serial, shared) => end,
        end = speak(&mut mouth, (&mut to_send, &waiting), &mut state, &caps, serial, shared) => end,
        _ = closed => End::Closed,
    };
    log::info!("link: phone {id} left: {end}");
    lock(&shared.sessions).retain(|s| s.serial != serial);
    shared.seen(&id, None);
    keep_phones(shared);
    shared.emit(Event::Closed { serial });
    Ok(())
}

/// Saves when a phone was here, without holding anything up.
fn keep_phones(shared: &Arc<Shared>) {
    let shared = shared.clone();
    tokio::task::spawn_blocking(move || {
        if let Err(e) = shared.save_phones() {
            log::warn!("link: phones not saved: {e:#}");
        }
    });
}

/// Passes on what the phone says. It waits while the app has enough of it to do already.
async fn listen(ear: &mut Ear, caps: &Caps, serial: u64, shared: &Shared) -> End {
    let room = Arc::new(Semaphore::new(WAITING));
    loop {
        let said = match timeout(GONE, ear.hear()).await {
            Ok(Ok(said)) => said,
            Ok(Err(end)) => return end,
            Err(_) => return End::Silent,
        };
        let Some(ask) = ask(said, caps) else { continue };
        let Ok(room) = room.clone().acquire_owned().await else { return End::Closed };
        shared.emit(Event::Asked { serial, ask, room });
    }
}

/// Sends the phone its answers, what's playing, and a word now and then.
async fn speak(mouth: &mut Mouth, (to_send, waiting): (&mut mpsc::UnboundedReceiver<String>, &AtomicUsize), state: &mut watch::Receiver<State>, caps: &Caps, serial: u64, shared: &Shared) -> End {
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // When the state changed and isn't sent yet, when it's due.
    let mut due = Some(Instant::now());
    let mut stated: Option<Instant> = None;
    loop {
        let text = tokio::select! {
            text = to_send.recv() => match text {
                Some(text) => {
                    waiting.fetch_sub(text.len(), Ordering::Relaxed);
                    text
                }
                None => return End::Closed,
            },
            changed = state.changed(), if caps.remote && due.is_none() => {
                if changed.is_err() {
                    return End::Closed;
                }
                due = Some(stated.map_or_else(Instant::now, |t| t + STATE_EVERY));
                continue;
            }
            () = sleep_until(due.unwrap_or_else(Instant::now)), if caps.remote && due.is_some() => {
                due = None;
                let Some(text) = state.borrow_and_update().text(serial) else { continue };
                stated = Some(Instant::now());
                tick.reset();
                text
            }
            _ = tick.tick(), if stated.is_some() => match (shared.position)() {
                Some(pos) => json!({ "t": "tick", "pos": pos }).to_string(),
                None => continue,
            },
            () = sleep_until(mouth.last + QUIET) => json!({ "t": "ping" }).to_string(),
        };
        if let Err(end) = mouth.say(&text).await {
            return end;
        }
    }
}

// ---- what this computer asks of a phone ----

/// A command to a phone, as `cmd` reads one of a phone's. `n`: this computer's number for it.
pub fn cmd_message(n: u64, cmd: &Cmd) -> Value {
    let mut message = match cmd {
        Cmd::Play => json!({ "k": "play" }),
        Cmd::Pause { moved: false } => json!({ "k": "pause" }),
        Cmd::Pause { moved: true } => json!({ "k": "pause", "moved": true }),
        Cmd::Next => json!({ "k": "next" }),
        Cmd::Prev => json!({ "k": "prev" }),
        Cmd::Shuffle => json!({ "k": "shuffle" }),
        Cmd::Seek(at) => json!({ "k": "seek", "pos": at.as_millis() as u64 }),
        // To a hundredth: the digits of an `f32` would go on past it.
        Cmd::Volume(v) => json!({ "k": "volume", "value": (f64::from(*v).clamp(0.0, 1.0) * 100.0).round() / 100.0 }),
        Cmd::Like(on) => json!({ "k": "like", "value": on }),
        Cmd::Dislike(on) => json!({ "k": "dislike", "value": on }),
        Cmd::Repeat(mode) => json!({ "k": "repeat", "value": mode }),
        Cmd::Jump { index, id } => json!({ "k": "jump", "index": index, "id": id }),
        Cmd::Remove { index, id } => json!({ "k": "remove", "index": index, "id": id }),
        Cmd::Move { from, to, id } => json!({ "k": "move", "from": from, "to": to, "id": id }),
        Cmd::Add { track, next } => json!({ "k": "add", "track": track, "next": next }),
    };
    message["t"] = "cmd".into();
    message["n"] = n.into();
    message
}

/// Asks a phone whether it's still there: a command it doesn't know, which it says with a `no`,
/// as it answers every one at once, whatever it's doing.
pub fn probe_message(n: u64) -> Value {
    json!({ "t": "cmd", "n": n, "k": "here" })
}

/// Tells a phone whether this computer shows and controls what it plays: while it does, the
/// phone stays connected and says where the song is.
pub fn watch_message(on: bool) -> Value {
    json!({ "t": "watch", "on": on })
}

/// Asks a phone for what it plays, to play on here. It answers with a `give`, or a `no`.
pub fn take_message(n: u64) -> Value {
    json!({ "t": "take", "n": n })
}

// ---- what a phone may ask and say ----

/// Whether an item of `kind` can have this id.
fn valid_item(kind: Kind, id: &str) -> bool {
    match kind {
        Kind::Sound => SOUND.contains(&id),
        Kind::Hidden => match id.split_once(':') {
            Some(("s", song)) => crate::jam::is_video_id(song),
            Some(("a", artist)) => valid_artist(artist),
            _ => false,
        },
        Kind::Sources => id == ORDER || valid_id(id),
        Kind::Plays => play_of(id).is_some(),
        Kind::Settings => SETTINGS.contains(&id),
    }
}

/// A play's id as it goes across: `p:` + when it started (ms since 1970) + `:` + the song's
/// video id. `None`: the song isn't one on YouTube, so the play stays on the device it was
/// heard on.
pub fn play_id(at: u64, video: &str) -> Option<String> {
    crate::jam::is_video_id(video).then(|| format!("p:{at}:{video}"))
}

/// The play an id names: when it started (ms since 1970) and the song's video id.
fn play_of(id: &str) -> Option<(u64, &str)> {
    let (at, video) = id.strip_prefix("p:")?.split_once(':')?;
    let at = at.parse().ok()?;
    crate::jam::is_video_id(video).then_some((at, video))
}

/// Whether this can be an artist's channel id.
pub fn valid_artist(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Whether something kept the same has an id a phone can be told: what it would be refused by.
pub fn can_share(kind: Kind, id: &str) -> bool {
    valid_item(kind, id)
}

/// What a message asks for or says. `None`: nothing (a ping), something this version doesn't
/// know, something the two haven't agreed on, or something wrong that has no number to answer by.
fn ask(mut said: Said, caps: &Caps) -> Option<Ask> {
    let t = said.remove("t")?;
    let n = said.get("n").and_then(Value::as_u64);
    match t.as_str()? {
        "cmd" if caps.remote => {
            let n = n?;
            Some(cmd(said, caps.control).map_or(Ask::Bad { n }, |cmd| Ask::Cmd { n, cmd }))
        }
        // An answer. One that can't be read is as good as none, and whoever waits is told so.
        "give" if caps.control && n.is_none() => {
            let re = number(&said, "re")?;
            Some(match give(said) {
                Some(give) => Ask::Given { re, give: Box::new(give) },
                None => Ask::Refused { n: Some(re), code: "bad".to_owned() },
            })
        }
        "give" if caps.play => {
            let n = n?;
            Some(give(said).map_or(Ask::Bad { n }, |give| Ask::Give { n, give: Box::new(give) }))
        }
        "take" if caps.play => Some(Ask::Take { n: n? }),
        "stay" if caps.come => Some(Ask::Stay),
        "queue" if caps.control && said.contains_key("items") => songs(said),
        "queue" if caps.remote => Some(Ask::Queue),
        "state" if caps.control => Some(Ask::There(Box::new(there(said)?))),
        "tick" if caps.control => Some(Ask::At(position(&said, "pos")?)),
        "ok" if caps.control => Some(Ask::Done { n: n? }),
        "no" if caps.control => Some(Ask::Refused { n, code: crate::sources::shown(said.get("code").and_then(Value::as_str).unwrap_or_default(), 40) }),
        t @ ("list" | "get" | "put") => {
            let kind = said.get("kind").and_then(Value::as_str).and_then(Kind::from_key).filter(|k| caps.kinds.contains(k))?;
            match (t, said.remove("items"), said.remove("ids")) {
                ("list", Some(Value::Object(times)), _) => {
                    let times = times.into_iter().take(NAMED).filter(|(id, _)| valid_item(kind, id)).filter_map(|(id, at)| Some((id, at.as_i64()?))).collect();
                    Some(Ask::List { kind, times })
                }
                ("get", _, Some(Value::Array(ids))) => {
                    let ids = ids.into_iter().take(NAMED).filter_map(|id| match id {
                        Value::String(id) if valid_item(kind, &id) => Some(id),
                        _ => None,
                    });
                    Some(Ask::Get { kind, ids: ids.collect() })
                }
                ("put", Some(Value::Array(items)), _) => {
                    let now = crate::unix_ms();
                    let items = items.into_iter().take(NAMED).filter_map(|item| {
                        let Value::Object(mut item) = item else { return None };
                        let id = item.get("id")?.as_str().filter(|id| valid_item(kind, id))?.to_owned();
                        let deleted = item.get("del").and_then(Value::as_bool) == Some(true);
                        let data = item.remove("data").filter(|d| !d.is_null() && !deleted);
                        (deleted || data.is_some()).then_some(())?;
                        Some(Item { id, at: When::told(item.get("at")?.as_u64()?, caps.ahead, now), data })
                    });
                    Some(Ask::Put { kind, items: items.collect() })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn index(said: &Said, key: &str) -> Option<usize> {
    said.get(key)?.as_u64()?.try_into().ok()
}

fn number(said: &Said, key: &str) -> Option<u64> {
    said.get(key)?.as_u64()
}

fn flag(said: &Said, key: &str) -> Option<bool> {
    said.get(key)?.as_bool()
}

/// A place in a song. The longest there is ends well within a week.
fn position(said: &Said, key: &str) -> Option<Duration> {
    let ms = said.get(key)?.as_f64().filter(|ms| *ms >= 0.0)?;
    Some(Duration::from_millis(ms.min(7.0 * 24.0 * 3600.0 * 1000.0) as u64))
}

fn volume(said: &Said, key: &str) -> Option<f32> {
    said.get(key)?.as_f64().filter(|v| (0.0..=1.0).contains(v)).map(|v| v as f32)
}

fn speed(said: &Said, key: &str) -> Option<f64> {
    said.get(key)?.as_f64().filter(|v| (f64::from(MIN_SPEED)..=f64::from(MAX_SPEED)).contains(v))
}

fn repeat(said: &Said, key: &str) -> Option<RepeatMode> {
    match said.get(key)?.as_str()? {
        "off" => Some(RepeatMode::Off),
        "all" => Some(RepeatMode::All),
        "one" => Some(RepeatMode::One),
        _ => None,
    }
}

/// A song a phone sent, held to what a jam's are.
fn track(v: Value) -> Option<Track> {
    crate::jam::peer_track(serde_json::from_value(v).ok()?)
}

/// Field `key` as `read` has it, or `none` if it isn't there. `None`: there's something wrong in it.
fn or<T>(said: &Said, key: &str, none: T, read: impl Fn(&Said, &str) -> Option<T>) -> Option<T> {
    if said.get(key).is_none_or(Value::is_null) { Some(none) } else { read(said, key) }
}

/// What a phone plays. With anything wrong in it there's no telling what it does.
fn there(mut said: Said) -> Option<There> {
    let track = match said.remove("track") {
        None | Some(Value::Null) => None,
        Some(v) => Some(track(v)?),
    };
    let (index, count) = (or(&said, "index", 0, index)?, or(&said, "count", 0, index)?);
    if count > QUEUE || (index >= count && (index > 0 || track.is_some())) {
        return None;
    }
    Some(There {
        track,
        index,
        count,
        playing: flag(&said, "playing")?,
        loading: or(&said, "loading", false, flag)?,
        pos: or(&said, "pos", Duration::ZERO, position)?,
        dur: or(&said, "dur", Duration::ZERO, position)?,
        liked: or(&said, "liked", false, flag)?,
        disliked: or(&said, "disliked", false, flag)?,
        repeat: or(&said, "repeat", RepeatMode::Off, repeat)?,
        shuffle: or(&said, "shuffle", false, flag)?,
        volume: or(&said, "volume", 1.0, volume)?,
        jam: or(&said, "jam", false, |said, key| Some(said.get(key)?.as_str()? == "guest"))?,
        queue: or(&said, "queue", 0, number)?,
        speed: or(&said, "speed", 1.0, speed)?,
        cmd: or(&said, "cmd", 0, number)?,
    })
}

/// A phone's queue, or a part of it. Something that isn't a song here is left out, and the
/// others keep their places: a command names those.
fn songs(mut said: Said) -> Option<Ask> {
    let (number, first) = (number(&said, "queue")?, index(&said, "first")?);
    let Value::Array(all) = said.remove("items")? else { return None };
    if all.len() > SONGS || first > QUEUE {
        return None;
    }
    let items = all.into_iter().enumerate().filter_map(|(i, v)| Some((first + i, track(v)?))).collect();
    Some(Ask::Songs { number, items })
}

/// `control`: the two control each other, and the music can be said to have moved.
fn cmd(mut said: Said, control: bool) -> Option<Cmd> {
    let id = |said: &Said| said.get("id")?.as_str().map(str::to_owned);
    Some(match said.get("k")?.as_str()? {
        "play" => Cmd::Play,
        "pause" => Cmd::Pause { moved: control && flag(&said, "moved").unwrap_or(false) },
        "next" => Cmd::Next,
        "prev" => Cmd::Prev,
        "shuffle" => Cmd::Shuffle,
        "seek" => Cmd::Seek(position(&said, "pos")?),
        "volume" => Cmd::Volume(volume(&said, "value")?),
        "like" => Cmd::Like(flag(&said, "value")?),
        "dislike" => Cmd::Dislike(flag(&said, "value")?),
        "repeat" => Cmd::Repeat(repeat(&said, "value")?),
        "jump" => Cmd::Jump { index: index(&said, "index")?, id: id(&said)? },
        "remove" => Cmd::Remove { index: index(&said, "index")?, id: id(&said)? },
        "move" => Cmd::Move { from: index(&said, "from")?, to: index(&said, "to")?, id: id(&said)? },
        "add" => Cmd::Add { next: said.get("next").and_then(Value::as_bool).unwrap_or(false), track: Box::new(track(said.remove("track")?)?) },
        _ => return None,
    })
}

fn give(mut said: Said) -> Option<Give> {
    let (index, pos, playing, repeat) = (index(&said, "index")?, position(&said, "pos")?, flag(&said, "playing")?, repeat(&said, "repeat")?);
    let Value::Array(all) = said.remove("items")? else { return None };
    if all.len() > SONGS || index >= all.len() {
        return None;
    }
    // Something that isn't a song here (a file on the phone, say) is left out, unless it's
    // the one to play.
    let (mut items, mut at) = (Vec::with_capacity(all.len()), None);
    for (i, v) in all.into_iter().enumerate() {
        let Some(track) = track(v) else { continue };
        if i == index {
            at = Some(items.len());
        }
        items.push(track);
    }
    let order = match said.remove("order") {
        Some(Value::Array(ids)) => {
            let here: HashSet<&str> = items.iter().map(|t| t.id.as_str()).collect();
            Some(ids.iter().filter_map(Value::as_str).filter(|id| here.contains(id)).take(SONGS).map(str::to_owned).collect())
        }
        None | Some(Value::Null) => None,
        Some(_) => return None,
    };
    Some(Give { index: at?, items, pos, playing, repeat, order })
}
