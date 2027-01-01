//! The listening history kept on this computer: every play, how much of it was heard,
//! and how it ended, for stats to be worked out from later. It stays on the computer unless
//! it's shared with a phone (Aeri Link).
//!
//! A play is a row in `history.db` (SQLite, in the data folder), written on its own
//! thread: the UI only sends messages. A row goes in as `open` when the song starts and
//! its heard time is brought up to date every half minute and at its end, so a crash
//! loses at most that much; rows still `open` at the next launch become `crash`.
//!
//! Whether a play counts is worked out when reading, not stored: see [`counts`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::audio::AudioStatus;

const FILE: &str = "history.db";
const BACKUP: &str = "history-backup.db";
/// How the files of a damaged history, moved aside, are named.
const DAMAGED: &str = "history-damaged-";
/// How often the playing song's heard time is saved.
const TICK: Duration = Duration::from_secs(30);
/// How often a fresh backup is made.
const BACKUP_EVERY: Duration = Duration::from_secs(7 * 24 * 3600);
const SCHEMA: i32 = 2;

/// How a play ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Played to its end (or into the next song's crossfade).
    Done,
    /// Another song was started before it ended: Next, Previous, a picked song.
    Changed,
    /// Playback stopped with nothing after it.
    Stopped,
    /// The app closed while it played.
    Quit,
}

impl End {
    fn word(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Changed => "changed",
            Self::Stopped => "stopped",
            Self::Quit => "quit",
        }
    }
}

/// Whether a play counts as one, the way scrobbles do: a song of at least 30 seconds,
/// heard for half its length or four minutes, whichever is less. One of unknown length
/// counts after four minutes.
pub fn counts(heard_ms: u64, length_ms: Option<u64>) -> bool {
    const MIN_LEN: u64 = 30_000;
    const ENOUGH: u64 = 240_000;
    match length_ms.filter(|&l| l > 0) {
        Some(len) => len >= MIN_LEN && heard_ms >= (len / 2).min(ENOUGH),
        None => heard_ms >= ENOUGH,
    }
}

/// A skip: moved on from it within 30 seconds of hearing it.
pub fn skipped(heard_ms: u64, end: &str) -> bool {
    end == End::Changed.word() && heard_ms < 30_000
}

/// What's kept of a song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub id: String,
    /// The ID a list listed the song by, when that's not its own: a music video played as its
    /// song version, which lists hold under the video's ID. Counts go by both.
    pub listed: Option<String>,
    pub title: String,
    /// `(browse id, name)` each, in order.
    pub artists: Vec<(Option<String>, String)>,
    pub album: Option<(Option<String>, String)>,
    pub length_ms: Option<u64>,
    pub art: Option<String>,
}

impl Song {
    pub fn of(t: &crate::model::Track) -> Self {
        Self {
            id: t.id.clone(),
            listed: None,
            title: t.title.clone(),
            artists: t.artists.iter().map(|a| (a.id.clone(), a.name.clone())).collect(),
            album: t.album.as_ref().map(|a| (a.id.clone(), a.name.clone())),
            length_ms: t.duration.map(|d| d as u64 * 1000),
            art: crate::backend::art_url(t),
        }
    }
}

/// Where a play came from: an album, a playlist, an artist's songs…
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub kind: &'static str,
    pub id: Option<String>,
}

/// One play as it goes across Aeri Link, under the names a phone's own log keeps too: what
/// played, when, how much of it was heard, and how it ended. A play is told apart by when it
/// started and its song, so each goes in once whatever device it was heard on.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub song: Song,
    /// When it started, by the clock where it was heard (ms since 1970).
    pub started_ms: u64,
    /// How far ahead of UTC that clock was, in minutes.
    pub utc_offset_min: i64,
    pub heard_ms: u64,
    /// How it ended, by the word the log keeps: [End]'s, or `crash`.
    pub ended: String,
    pub ended_ms: Option<u64>,
    /// Where it came from: the context's kind and id.
    pub context: Option<(String, Option<String>)>,
    pub account: Option<String>,
}

/// How a play ended, by the word it goes under. A crash is one of ours too, though [End]
/// doesn't say it; anything else is a play that was stopped.
fn end_word(word: &str) -> String {
    match word {
        "done" | "changed" | "stopped" | "quit" | "crash" => word.to_owned(),
        _ => End::Stopped.word().to_owned(),
    }
}

impl Play {
    /// As one line of the history's export, with what a phone's log keeps too: the artists'
    /// and album's ids, and the cover.
    pub fn value(&self) -> Value {
        let mut v = json!({
            "started_ms": self.started_ms,
            "utc_offset_min": self.utc_offset_min,
            "video_id": self.song.id,
            "title": self.song.title,
            "artists": self.song.artists.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(),
            "heard_ms": self.heard_ms,
            "ended": self.ended.as_str(),
        });
        let o = v.as_object_mut().unwrap();
        if self.song.artists.iter().any(|(id, _)| id.is_some()) {
            o.insert("artist_ids".into(), json!(self.song.artists.iter().map(|(id, _)| id.as_deref()).collect::<Vec<_>>()));
        }
        if let Some((id, name)) = &self.song.album {
            o.insert("album".into(), name.as_str().into());
            if let Some(id) = id {
                o.insert("album_id".into(), id.as_str().into());
            }
        }
        if let Some(art) = &self.song.art {
            o.insert("art".into(), art.as_str().into());
        }
        if let Some(len) = self.song.length_ms {
            o.insert("length_ms".into(), len.into());
        }
        if let Some(listed) = &self.song.listed {
            o.insert("listed_id".into(), listed.as_str().into());
        }
        if let Some(at) = self.ended_ms {
            o.insert("ended_ms".into(), at.into());
        }
        if let Some((kind, id)) = &self.context {
            o.insert("context".into(), kind.as_str().into());
            if let Some(id) = id {
                o.insert("context_id".into(), id.as_str().into());
            }
        }
        if let Some(account) = &self.account {
            o.insert("account".into(), account.as_str().into());
        }
        v
    }

    /// The play such a line holds, or `None` when it isn't one: what a phone sends is held to
    /// what it may be, as what it types into the app is.
    pub fn of(v: &Value) -> Option<Self> {
        /// How long a name or an id may be.
        const MOST: usize = 200;
        /// How far a clock may be off UTC, in minutes: as far as the zones go.
        const OFFSET: i64 = 18 * 60;
        /// No play is heard for longer than a week.
        const WEEK: u64 = 7 * 24 * 3600 * 1000;
        let id = v.get("video_id")?.as_str()?;
        if !crate::jam::is_video_id(id) {
            return None;
        }
        let names: Vec<&str> = v.get("artists")?.as_array()?.iter().filter_map(Value::as_str).collect();
        let ids = v.get("artist_ids").and_then(Value::as_array);
        let artists: Vec<(Option<String>, String)> = names.iter().enumerate().map(|(i, name)| {
            let id = ids.and_then(|a| a.get(i)).and_then(Value::as_str).map(|id| crate::sources::shown(id, MOST));
            (id, crate::sources::shown(name, MOST))
        }).collect();
        let album = v.get("album").and_then(Value::as_str).map(|name| {
            (v.get("album_id").and_then(Value::as_str).map(|id| crate::sources::shown(id, MOST)), crate::sources::shown(name, MOST))
        });
        let listed = v.get("listed_id").and_then(Value::as_str).filter(|l| *l != id && crate::jam::is_video_id(l)).map(str::to_owned);
        let song = Song {
            id: id.to_owned(),
            listed,
            title: crate::sources::shown(v.get("title").and_then(Value::as_str).unwrap_or_default(), MOST),
            artists,
            album,
            length_ms: v.get("length_ms").and_then(Value::as_u64).filter(|l| *l > 0 && *l <= WEEK),
            art: v.get("art").and_then(Value::as_str).and_then(|url| crate::jam::youtube_image(url).then(|| url.to_owned())),
        };
        Some(Self {
            song,
            started_ms: v.get("started_ms")?.as_u64()?,
            utc_offset_min: v.get("utc_offset_min").and_then(Value::as_i64).unwrap_or_default().clamp(-OFFSET, OFFSET),
            heard_ms: v.get("heard_ms").and_then(Value::as_u64).unwrap_or_default().min(WEEK),
            ended: v.get("ended").and_then(Value::as_str).map_or_else(|| End::Stopped.word().to_owned(), end_word),
            ended_ms: v.get("ended_ms").and_then(Value::as_u64),
            context: v.get("context").and_then(Value::as_str).map(|kind| {
                (crate::sources::shown(kind, MOST), v.get("context_id").and_then(Value::as_str).map(|id| crate::sources::shown(id, MOST)))
            }).filter(|(kind, _)| !kind.is_empty()),
            account: v.get("account").and_then(Value::as_str).map(|a| crate::sources::shown(a, MOST)),
        })
    }
}

enum Msg {
    /// A play starts: its song, the account it's under, where it came from, when it
    /// started (unix ms), and `listened_us` as it did.
    Begin { song: Song, account: Option<String>, context: Option<Context>, started_ms: u64, since: u64 },
    /// `listened_us` as the play's song actually started playing.
    Since(u64),
    /// The play turned out to be another song (its song version for a music video).
    Retag(Song),
    End(End),
    /// Forget the play going on, unsaved (it never started, or history was turned off or
    /// cleared).
    Drop,
    /// Plays from another device (Aeri Link), to go in unless they're here already.
    Merge(Vec<Play>),
    Clear,
    Export(PathBuf),
    Quit,
}

/// What the writer reports back, for the UI to show.
pub enum Note {
    Cleared,
    Exported(usize),
    Failed(String),
}

/// The play going on, as the UI tracks it.
struct Open {
    generation: u64,
    song: String,
    /// The ID the play started with as listed (a music video's ID for its song version):
    /// the queue must still be on it to relabel the play.
    listed: String,
    /// The engine's mark for its start has been taken (`Msg::Since`).
    marked: bool,
    /// It played to its end: whatever comes next, it ended `Done`.
    played_out: bool,
}

/// The UI's handle on the history.
pub struct History {
    tx: Sender<Msg>,
    notes: Receiver<Note>,
    status: Arc<AudioStatus>,
    open: Option<Open>,
    /// Plays are recorded (the setting, and not a test instance).
    on: bool,
    /// Counts up whenever the plays in the history change: Aeri Link looks for what did.
    changes: Arc<AtomicU64>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl History {
    pub fn start(data_dir: &Path, status: Arc<AudioStatus>, on: bool, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let (note_tx, notes) = crossbeam_channel::unbounded();
        let dir = data_dir.to_owned();
        let writer_status = status.clone();
        let changes = Arc::new(AtomicU64::new(0));
        let writer_changes = changes.clone();
        let thread = std::thread::Builder::new()
            .name("history".into())
            .spawn(move || run(&dir, &writer_status, &rx, &note_tx, &writer_changes, &wake))
            .inspect_err(|e| log::warn!("history: couldn't start its thread: {e}"))
            .ok();
        Self { tx, notes, status, open: None, on, changes, thread }
    }

    /// Which change of the plays in the history this is: another one whenever they change.
    pub fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }

    /// Plays from another device (Aeri Link), to go in unless they're here already. Turned
    /// off, none are taken in.
    pub fn merge(&self, plays: Vec<Play>) {
        if self.on {
            let _ = self.tx.send(Msg::Merge(plays));
        }
    }

    /// Whether plays are recorded.
    pub fn on(&self) -> bool {
        self.on
    }

    /// Turned off, the play going on isn't kept either.
    pub fn set_on(&mut self, on: bool) {
        if !on && self.open.take().is_some() {
            let _ = self.tx.send(Msg::Drop);
        }
        self.on = on;
    }

    /// A new play of `song` starts, as `generation`: the one before ends.
    pub fn begin(&mut self, generation: u64, song: Song, account: Option<String>, context: Option<Context>) {
        self.end(End::Changed);
        if !self.on {
            return;
        }
        let listed = song.listed.clone().unwrap_or_else(|| song.id.clone());
        self.open = Some(Open { generation, song: song.id.clone(), listed, marked: false, played_out: false });
        let _ = self.tx.send(Msg::Begin { song, account, context, started_ms: crate::unix_ms(), since: self.status.listened_us() });
    }

    /// The same play goes on as `generation` (a jump back in an A-B loop, a download that
    /// broke off opening again, a music video swapped for its song). False when there's
    /// none going on.
    pub fn carry_on(&mut self, generation: u64) -> bool {
        self.mark();
        let Some(o) = &mut self.open else { return false };
        o.generation = generation;
        true
    }

    /// The play going on reached its end.
    pub fn played_out(&mut self) {
        if let Some(o) = &mut self.open {
            o.played_out = true;
        }
    }

    /// Nothing came after the play that was as good as over: it goes on, and can still
    /// end another way.
    pub fn plays_on(&mut self) {
        if let Some(o) = &mut self.open {
            o.played_out = false;
        }
    }

    /// The play going on is over. One whose song never started playing isn't kept.
    pub fn end(&mut self, end: End) {
        self.mark();
        if let Some(o) = self.open.take() {
            let _ = self.tx.send(match (o.marked, o.played_out) {
                (false, _) => Msg::Drop,
                (true, true) => Msg::End(End::Done),
                (true, false) => Msg::End(end),
            });
        }
    }

    /// Take the engine's mark for the play's start, once its song has started playing.
    fn mark(&mut self) {
        if let Some(o) = &mut self.open
            && !o.marked
            && let Some(at) = self.status.listened_since(o.generation)
        {
            o.marked = true;
            let _ = self.tx.send(Msg::Since(at));
        }
    }

    /// The play going on is heard as another song than it was noted as: its song version
    /// for a music video, found once it started (see `retag`). Only while the queue is
    /// still on the song the play started with (`listed`): a jam's guest can move on to the
    /// next song before the old one stops, and that play mustn't be relabelled to it.
    pub fn wants_song(&self, listed: Option<&str>, song: Option<&crate::model::Track>) -> bool {
        self.open.as_ref().is_some_and(|o| listed == Some(o.listed.as_str()) && song.is_some_and(|t| o.song != t.id))
    }

    /// The play going on is heard as another song than it was noted as: its song version
    /// for a music video, found once it started (see `retag`). The ID it was noted under is
    /// kept as the listed ID, since lists hold the music video under that one.
    pub fn retag(&mut self, mut song: Song) {
        if let Some(o) = &mut self.open {
            if song.listed.is_none() && o.song != song.id {
                song.listed = Some(o.listed.clone());
            }
            // Back to the ID the play started under (a song version that wouldn't play): no
            // separate listed ID.
            if song.listed.as_deref() == Some(song.id.as_str()) {
                song.listed = None;
            }
            o.song = song.id.clone();
            let _ = self.tx.send(Msg::Retag(song));
        }
    }

    /// Every frame: notes when the play's song started playing, and whether it was
    /// stopped. `generation` is what the app plays now. Returns what the writer has to say.
    pub fn frame(&mut self, generation: u64) -> Option<Note> {
        if self.open.as_ref().is_some_and(|o| o.generation != generation) {
            self.end(End::Stopped);
        }
        self.mark();
        self.notes.try_recv().ok()
    }

    /// Forget every play kept (the one going on too).
    pub fn clear(&mut self) {
        self.open = None;
        let _ = self.tx.send(Msg::Drop);
        let _ = self.tx.send(Msg::Clear);
    }

    /// Writes every play kept to a file, asked from any thread (a file picker's).
    pub fn exporter(&self) -> impl FnOnce(PathBuf) + Send + 'static {
        let tx = self.tx.clone();
        move |path| {
            let _ = tx.send(Msg::Export(path));
        }
    }

    /// The app closes: the play going on ends `Quit`, and the writer finishes (waited for
    /// a little, as everything it wrote is already safe).
    pub fn quit(&mut self) {
        self.end(End::Quit);
        let _ = self.tx.send(Msg::Quit);
        if let Some(t) = self.thread.take() {
            let until = std::time::Instant::now() + Duration::from_secs(2);
            while !t.is_finished() && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// The writer's play going on.
struct Row {
    id: i64,
    since: u64,
    /// The heard time its row has.
    saved_ms: u64,
}

fn run(dir: &Path, status: &AudioStatus, rx: &Receiver<Msg>, notes: &Sender<Note>, changes: &AtomicU64, wake: &Arc<dyn Fn() + Send + Sync>) {
    let mut db = match open(dir) {
        Ok(db) => db,
        Err(e) => {
            log::warn!("history: couldn't open {}: {e:#}", dir.join(FILE).display());
            // Nothing is kept this run; say so if asked for anything.
            while let Ok(m) = rx.recv() {
                match m {
                    Msg::Clear | Msg::Export(_) => {
                        let _ = notes.send(Note::Failed(format!("{e:#}")));
                    }
                    Msg::Quit => return,
                    _ => {}
                }
            }
            return;
        }
    };
    // Plays still going on when the app last stopped were closed as crashed by open: they
    // count now, so readers of the history hear of it.
    let changed = || {
        changes.fetch_add(1, Ordering::Release);
        wake();
    };
    if db.total_changes() > 0 {
        changed();
    }
    backup_if_due(&db, dir);
    let mut row: Option<Row> = None;
    let heard = |r: &Row| status.listened_us().saturating_sub(r.since) / 1000;
    loop {
        let msg = match rx.recv_timeout(TICK) {
            Ok(m) => m,
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                if let Some(r) = &mut row {
                    let heard_ms = heard(r);
                    log_err(save_progress(&db, r, heard_ms));
                }
                continue;
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        };
        match msg {
            Msg::Begin { song, account, context, started_ms, since } => {
                let learned = learned_length(&db, &song);
                if let Some(r) = row.take() {
                    log_err(finish(&db, r.id, heard(&r), End::Changed));
                    changed();
                }
                match begin(&mut db, &song, account.as_deref(), context.as_ref(), started_ms) {
                    Ok(id) => {
                        row = Some(Row { id, since, saved_ms: 0 });
                        if learned {
                            changed();
                        }
                    }
                    Err(e) => log::warn!("history: couldn't note a play: {e:#}"),
                }
            }
            Msg::Since(at) => {
                if let Some(r) = &mut row {
                    r.since = at;
                }
            }
            Msg::Retag(song) => {
                if let Some(r) = &row {
                    let learned = learned_length(&db, &song);
                    if let Err(e) = retag(&mut db, r.id, &song) {
                        log::warn!("history: {e:#}");
                    } else if learned {
                        changed();
                    }
                }
            }
            Msg::End(end) => {
                if let Some(r) = row.take() {
                    log_err(finish(&db, r.id, heard(&r), end));
                    changed();
                }
            }
            Msg::Drop => {
                if let Some(r) = row.take() {
                    log_err(db.execute("DELETE FROM plays WHERE id = ?1", [r.id]).map(drop).map_err(Into::into));
                }
            }
            Msg::Merge(list) => {
                if let Some(r) = &mut row {
                    let heard_ms = heard(r);
                    log_err(save_progress(&db, r, heard_ms));
                }
                match merge(&mut db, &list) {
                    Ok(0) => {}
                    Ok(n) => {
                        changed();
                        log::info!("history: {n} plays came from another device");
                    }
                    Err(e) => log::warn!("history: couldn't take in plays from another device: {e:#}"),
                }
            }
            Msg::Clear => {
                row = None;
                let _ = notes.send(match clear(&db, dir) {
                    Ok(()) => Note::Cleared,
                    Err(e) => Note::Failed(format!("{e:#}")),
                });
                changed();
            }
            Msg::Export(path) => {
                if let Some(r) = &mut row {
                    let heard_ms = heard(r);
                    log_err(save_progress(&db, r, heard_ms));
                }
                let _ = notes.send(match export(&db, &path) {
                    Ok(n) => Note::Exported(n),
                    Err(e) => Note::Failed(format!("{e:#}")),
                });
            }
            Msg::Quit => {
                if let Some(r) = row.take() {
                    log_err(finish(&db, r.id, heard(&r), End::Quit));
                    changed();
                }
                break;
            }
        }
    }
}

fn log_err(r: anyhow::Result<()>) {
    if let Err(e) = r {
        log::warn!("history: {e:#}");
    }
}

/// The history's integrity check found this wrong with it.
#[derive(Debug)]
struct Damaged(String);

impl std::fmt::Display for Damaged {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "integrity check: {}", self.0)
    }
}

impl std::error::Error for Damaged {}

/// The history is still being made over to the current schema by the writer: a reader that
/// finds it so should try again shortly, not take it for a history it can't read.
#[derive(Debug)]
pub struct Migrating;

impl std::fmt::Display for Migrating {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "the history is being updated to the current schema")
    }
}

impl std::error::Error for Migrating {}

/// Whether `e` says the file itself is damaged, not that it can't be used for now (in use,
/// a full disk) or here (made by a newer version).
fn is_damage(e: &anyhow::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    e.is::<Damaged>() || e.downcast_ref::<rusqlite::Error>().is_some_and(|e| matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)))
}

/// Open the history, putting the backup in place of one that's damaged. One that won't open
/// for any other reason is left as it is.
fn open(dir: &Path) -> anyhow::Result<Connection> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    match open_at(&path) {
        Ok(db) => Ok(db),
        Err(e) if is_damage(&e) && path.exists() => {
            log::warn!("history: {} is damaged ({e:#}), putting the backup in its place", path.display());
            let aside = dir.join(format!("{DAMAGED}{}.db", crate::unix_secs()));
            for ext in ["", "-wal", "-shm"] {
                let from = PathBuf::from(format!("{}{ext}", path.display()));
                if from.exists() {
                    std::fs::rename(&from, PathBuf::from(format!("{}{ext}", aside.display())))?;
                }
            }
            let backup = dir.join(BACKUP);
            if backup.exists() {
                std::fs::copy(&backup, &path)?;
            }
            open_at(&path)
        }
        Err(e) => Err(e),
    }
}

fn open_at(path: &Path) -> anyhow::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(2))?;
    let ok: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if ok != "ok" {
        return Err(Damaged(ok).into());
    }
    // Before anything is written to it.
    let version = schema(&db)?;
    anyhow::ensure!(version <= SCHEMA, "made by a newer version of the app (schema {version})");
    db.pragma_update(None, "journal_mode", "WAL")?;
    // Every write is a play's start, end or half-minute: rare enough to make each safe on disk.
    db.pragma_update(None, "synchronous", "FULL")?;
    db.pragma_update(None, "foreign_keys", true)?;
    migrate(&db)?;
    // Plays still going on when the app last stopped: it crashed (or lost power).
    db.execute("UPDATE plays SET ended = 'crash' WHERE ended = 'open'", [])?;
    Ok(db)
}

/// The history on a connection of its own, for reading stats while the writer goes on
/// (it's in WAL mode, so neither waits for the other). None while there's no history yet.
pub fn open_read(dir: &Path) -> anyhow::Result<Option<Connection>> {
    let path = dir.join(FILE);
    if !path.exists() {
        return Ok(None);
    }
    // Not opened read-only: a reader of a WAL file may need to make its shared-memory index.
    // Nothing is written all the same.
    let db = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.pragma_update(None, "query_only", true)?;
    match schema(&db)? {
        // The writer hasn't made its tables yet.
        0 => Ok(None),
        SCHEMA => Ok(Some(db)),
        // The writer is still updating it to this version: try again shortly.
        v if v > 0 && v < SCHEMA => Err(Migrating.into()),
        v => anyhow::bail!("made by another version of the app (schema {v})"),
    }
}

/// A history file with its tables, for other modules' tests to fill.
#[cfg(test)]
pub(crate) fn open_for_tests(dir: &Path) -> Connection {
    open(dir).unwrap()
}

fn schema(db: &Connection) -> rusqlite::Result<i32> {
    db.pragma_query_value(None, "user_version", |r| r.get(0))
}

fn migrate(db: &Connection) -> anyhow::Result<()> {
    if schema(db)? < 1 {
        db.execute_batch(
            "BEGIN;
            CREATE TABLE songs (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                album_id TEXT,
                album TEXT,
                length_ms INTEGER,
                art TEXT
            );
            CREATE TABLE song_artists (
                song_id TEXT NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
                pos INTEGER NOT NULL,
                artist_id TEXT,
                name TEXT NOT NULL,
                PRIMARY KEY (song_id, pos)
            );
            CREATE TABLE plays (
                id INTEGER PRIMARY KEY,
                song_id TEXT NOT NULL REFERENCES songs(id),
                account TEXT,
                started_ms INTEGER NOT NULL,
                utc_offset_min INTEGER NOT NULL,
                heard_ms INTEGER NOT NULL DEFAULT 0,
                length_ms INTEGER,
                ended TEXT NOT NULL DEFAULT 'open',
                ended_ms INTEGER,
                context TEXT,
                context_id TEXT
            );
            CREATE INDEX plays_started ON plays(started_ms);
            CREATE INDEX plays_song ON plays(song_id);
            PRAGMA user_version = 1;
            COMMIT;",
        )?;
    }
    if schema(db)? < 2 {
        db.execute_batch(
            "BEGIN;
            ALTER TABLE plays ADD COLUMN listed_id TEXT;
            PRAGMA user_version = 2;
            COMMIT;",
        )?;
    }
    Ok(())
}

fn length(song: &Song) -> Option<i64> {
    song.length_ms.map(|l| l as i64)
}

/// Whether `song` brings a length the history didn't have for a song it already knows
/// (unknown before, or a different figure now): earlier plays without a length of their own
/// count by it, so the counts may change.
fn learned_length(db: &Connection, song: &Song) -> bool {
    let Some(length) = song.length_ms.and_then(|l| i64::try_from(l).ok()) else { return false };
    let stored: Option<Option<i64>> = db
        .query_row("SELECT length_ms FROM songs WHERE id = ?1", [&song.id], |r| r.get(0))
        .optional()
        .ok()
        .flatten();
    matches!(stored, Some(old) if old != Some(length))
}

/// Keep the song's latest name, album and artists.
fn upsert_song(db: &Connection, song: &Song) -> anyhow::Result<()> {
    db.execute(
        "INSERT INTO songs (id, title, album_id, album, length_ms, art) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(id) DO UPDATE SET title = excluded.title,
            album_id = coalesce(excluded.album_id, album_id), album = coalesce(excluded.album, album),
            length_ms = coalesce(excluded.length_ms, length_ms), art = coalesce(excluded.art, art)",
        params![song.id, song.title, song.album.as_ref().and_then(|a| a.0.as_deref()), song.album.as_ref().map(|a| &a.1), length(song), song.art],
    )?;
    if !song.artists.is_empty() {
        db.execute("DELETE FROM song_artists WHERE song_id = ?1", [&song.id])?;
        let mut add = db.prepare("INSERT INTO song_artists (song_id, pos, artist_id, name) VALUES (?1, ?2, ?3, ?4)")?;
        for (pos, (id, name)) in song.artists.iter().enumerate() {
            add.execute(params![song.id, pos as i64, id, name])?;
        }
    }
    Ok(())
}

fn begin(db: &mut Connection, song: &Song, account: Option<&str>, context: Option<&Context>, started_ms: u64) -> anyhow::Result<i64> {
    let tx = db.transaction()?;
    upsert_song(&tx, song)?;
    tx.execute(
        "INSERT INTO plays (song_id, listed_id, account, started_ms, utc_offset_min, length_ms, context, context_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![song.id, song.listed.as_deref(), account, started_ms as i64, crate::ytmapi::utc_offset_minutes(), length(song), context.map(|c| c.kind), context.and_then(|c| c.id.as_deref())],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

fn retag(db: &mut Connection, id: i64, song: &Song) -> anyhow::Result<()> {
    let tx = db.transaction()?;
    upsert_song(&tx, song)?;
    // The play takes the new song's length when the song has one (the video's was longer, say),
    // else its own as it was.
    tx.execute(
        "UPDATE plays SET song_id = ?1, listed_id = coalesce(listed_id, ?2), length_ms = coalesce(?3, (SELECT length_ms FROM songs WHERE id = ?1), length_ms) WHERE id = ?4",
        params![song.id, song.listed.as_deref(), length(song), id],
    )?;
    tx.commit()?;
    Ok(())
}

fn save_heard(db: &Connection, id: i64, heard_ms: u64) -> anyhow::Result<()> {
    db.execute("UPDATE plays SET heard_ms = ?1 WHERE id = ?2", params![heard_ms as i64, id])?;
    Ok(())
}

/// Save the playing song's heard time, unless its row has it already (paused).
fn save_progress(db: &Connection, row: &mut Row, heard_ms: u64) -> anyhow::Result<()> {
    if heard_ms != row.saved_ms {
        save_heard(db, row.id, heard_ms)?;
        row.saved_ms = heard_ms;
    }
    Ok(())
}

fn finish(db: &Connection, id: i64, heard_ms: u64, end: End) -> anyhow::Result<()> {
    db.execute("UPDATE plays SET heard_ms = ?1, ended = ?2, ended_ms = ?3 WHERE id = ?4", params![heard_ms as i64, end.word(), crate::unix_ms() as i64, id])?;
    Ok(())
}

/// Plays from another device: those that aren't here already go in, each once. How many went in.
fn merge(db: &mut Connection, plays: &[Play]) -> anyhow::Result<usize> {
    let tx = db.transaction()?;
    let mut came = 0;
    for p in plays {
        let here = tx.query_row("SELECT 1 FROM plays WHERE song_id = ?1 AND started_ms = ?2", params![p.song.id, p.started_ms as i64], |_| Ok(())).optional()?;
        if here.is_some() {
            continue;
        }
        // A song that's here keeps what it has: the other device may know less of it.
        let known = tx.query_row("SELECT 1 FROM songs WHERE id = ?1", [&p.song.id], |_| Ok(())).optional()?;
        if known.is_none() {
            upsert_song(&tx, &p.song)?;
        }
        tx.execute(
            "INSERT INTO plays (song_id, listed_id, account, started_ms, utc_offset_min, length_ms, heard_ms, ended, ended_ms, context, context_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![p.song.id, p.song.listed.as_deref(), p.account, p.started_ms as i64, p.utc_offset_min, length(&p.song), p.heard_ms as i64, p.ended, p.ended_ms.map(|at| at as i64), p.context.as_ref().map(|(kind, _)| kind.as_str()), p.context.as_ref().and_then(|(_, id)| id.as_deref())],
        )?;
        came += 1;
    }
    tx.commit()?;
    Ok(came)
}

/// The songs with these ids that the history knows. None of them if there's no history.
pub fn songs(dir: &Path, ids: &[&str]) -> anyhow::Result<Vec<crate::model::Track>> {
    use crate::model::{Link, Thumb, Track};
    let Some(db) = open_read(dir)? else { return Ok(Vec::new()) };
    let mut song = db.prepare("SELECT title, album_id, album, length_ms, art FROM songs WHERE id = ?1")?;
    let mut artists = db.prepare("SELECT artist_id, name FROM song_artists WHERE song_id = ?1 ORDER BY pos")?;
    let mut out = Vec::new();
    for id in ids {
        let mut rows = song.query([id])?;
        let Some(r) = rows.next()? else { continue };
        let (album_id, album): (Option<String>, Option<String>) = (r.get(1)?, r.get(2)?);
        out.push(Track {
            id: (*id).to_owned(),
            title: r.get(0)?,
            artists: artists.query_map([id], |a| Ok(Link { id: a.get(0)?, name: a.get(1)? }))?.collect::<Result<_, _>>()?,
            album: album.map(|name| Link { id: album_id, name }),
            duration: r.get::<_, Option<i64>>(3)?.filter(|l| *l > 0).map(|l| (l / 1000) as u32),
            thumbs: r.get::<_, Option<String>>(4)?.map(|url| Thumb { url, width: 544, height: 544 }).into_iter().collect(),
            ..Track::default()
        });
    }
    Ok(out)
}

/// Every play in the history, oldest first, as it goes across Aeri Link: the one going on
/// isn't one yet. `Ok(None)`: there's no history here.
pub fn plays(dir: &Path) -> anyhow::Result<Option<Vec<Play>>> {
    let Some(db) = open_read(dir)? else { return Ok(None) };
    let mut q = db.prepare(
        "SELECT p.song_id, s.title, s.album_id, s.album, coalesce(p.length_ms, s.length_ms), s.art, p.account,
                p.started_ms, p.utc_offset_min, p.heard_ms, p.ended, p.ended_ms, p.context, p.context_id, p.listed_id
         FROM plays p JOIN songs s ON s.id = p.song_id
         WHERE p.ended != 'open'
         ORDER BY p.started_ms",
    )?;
    let mut artists = db.prepare("SELECT artist_id, name FROM song_artists WHERE song_id = ?1 ORDER BY pos")?;
    let mut rows = q.query([])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let (album_id, album): (Option<String>, Option<String>) = (r.get(2)?, r.get(3)?);
        let length: Option<i64> = r.get(4)?;
        let mut song_artists = Vec::new();
        for a in artists.query_map([&id], |a| Ok((a.get::<_, Option<String>>(0)?, a.get::<_, String>(1)?)))? {
            song_artists.push(a?);
        }
        let (context, context_id): (Option<String>, Option<String>) = (r.get(12)?, r.get(13)?);
        out.push(Play {
            song: Song {
                id,
                listed: r.get::<_, Option<String>>(14)?,
                title: r.get(1)?,
                artists: song_artists,
                album: album.map(|name| (album_id, name)),
                length_ms: length.filter(|l| *l > 0).map(|l| l as u64),
                art: r.get(5)?,
            },
            started_ms: r.get::<_, i64>(7)?.max(0) as u64,
            utc_offset_min: r.get(8)?,
            heard_ms: r.get::<_, i64>(9)?.max(0) as u64,
            ended: r.get(10)?,
            ended_ms: r.get::<_, Option<i64>>(11)?.map(|at| at.max(0) as u64),
            context: context.map(|kind| (kind, context_id)),
            account: r.get(6)?,
        });
    }
    Ok(Some(out))
}

/// How many plays of each song count, by song id, over the whole history. Songs never
/// played aren't in it. A count-only read: no song details or artists are loaded.
pub fn play_counts(dir: &Path) -> anyhow::Result<HashMap<String, u32>> {
    let mut by_song = HashMap::new();
    let Some(db) = open_read(dir)? else { return Ok(by_song) };
    let mut q = db.prepare(
        "SELECT p.song_id, p.listed_id, p.heard_ms, coalesce(p.length_ms, s.length_ms)
         FROM plays p LEFT JOIN songs s ON s.id = p.song_id
         WHERE p.ended != 'open'",
    )?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let listed: Option<String> = r.get(1)?;
        let heard = r.get::<_, i64>(2)?.max(0) as u64;
        let length: Option<i64> = r.get(3)?;
        if counts(heard, length.filter(|l| *l > 0).map(|l| l as u64)) {
            *by_song.entry(id.clone()).or_default() += 1;
            // A music video played as its song version counts for the video's ID too (once:
            // a play retagged back to the video's own ID mustn't count it twice).
            if let Some(listed) = listed.filter(|l| !l.is_empty() && *l != id) {
                *by_song.entry(listed).or_default() += 1;
            }
        }
    }
    Ok(by_song)
}

fn clear(db: &Connection, dir: &Path) -> anyhow::Result<()> {
    db.execute_batch("BEGIN; DELETE FROM plays; DELETE FROM song_artists; DELETE FROM songs; COMMIT;")?;
    // Nothing of it stays behind in free pages, the journal, the backup, or damaged files
    // moved aside.
    db.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
    let mut files = vec![dir.join(BACKUP)];
    let mut result = std::fs::read_dir(dir).and_then(|entries| {
        for entry in entries {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with(DAMAGED) {
                files.push(entry.path());
            }
        }
        Ok(())
    });
    // One that can't be deleted doesn't keep the others.
    for file in files {
        if let Err(e) = std::fs::remove_file(file)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            result = result.and(Err(e));
        }
    }
    result.map_err(Into::into)
}

/// Every play as a line of JSON, oldest first. Returns how many.
fn export(db: &Connection, path: &Path) -> anyhow::Result<usize> {
    use std::io::Write;
    let temp = path.with_file_name(format!(".ytm-history-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut out = std::io::BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?);
        let mut artists = db.prepare("SELECT name FROM song_artists WHERE song_id = ?1 ORDER BY pos")?;
        let mut plays = db.prepare(
            "SELECT p.started_ms, p.utc_offset_min, p.song_id, s.title, s.album, p.heard_ms, p.length_ms, p.ended, p.context, p.context_id, p.account, p.listed_id
             FROM plays p JOIN songs s ON s.id = p.song_id ORDER BY p.started_ms, p.id",
        )?;
        let mut rows = plays.query([])?;
        let mut n = 0;
        while let Some(r) = rows.next()? {
            let song: String = r.get(2)?;
            let names: Vec<String> = artists.query_map([&song], |a| a.get(0))?.collect::<Result<_, _>>()?;
            let heard: i64 = r.get(5)?;
            let length: Option<i64> = r.get(6)?;
            let ended: String = r.get(7)?;
            let line = serde_json::json!({
                "started_ms": r.get::<_, i64>(0)?,
                "utc_offset_min": r.get::<_, i64>(1)?,
                "video_id": song,
                "title": r.get::<_, String>(3)?,
                "artists": names,
                "album": r.get::<_, Option<String>>(4)?,
                "heard_ms": heard,
                "length_ms": length,
                "ended": ended,
                "counted": counts(heard as u64, length.map(|l| l as u64)),
                "skipped": skipped(heard as u64, &ended),
                "context": r.get::<_, Option<String>>(8)?,
                "context_id": r.get::<_, Option<String>>(9)?,
                "account": r.get::<_, Option<String>>(10)?,
                "listed_id": r.get::<_, Option<String>>(11)?,
            });
            serde_json::to_writer(&mut out, &line)?;
            out.write_all(b"\n")?;
            n += 1;
        }
        out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        std::fs::rename(&temp, path)?;
        anyhow::Ok(n)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// A fresh copy of the history once a week, for a damaged one to be put back from.
fn backup_if_due(db: &Connection, dir: &Path) {
    let backup = dir.join(BACKUP);
    let age = std::fs::metadata(&backup).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if age.is_some_and(|a| a < BACKUP_EVERY) {
        return;
    }
    let any: Option<i64> = db.query_row("SELECT id FROM plays LIMIT 1", [], |r| r.get(0)).optional().ok().flatten();
    if any.is_none() {
        return;
    }
    let temp = dir.join(format!(".history-backup-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        db.execute("VACUUM INTO ?1", [temp.to_string_lossy()])?;
        // (Windows flushes a file only through a handle that may write it.)
        std::fs::OpenOptions::new().write(true).open(&temp)?.sync_all()?;
        std::fs::rename(&temp, &backup)?;
        anyhow::Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temp);
        log::warn!("history: couldn't back up: {e:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> Song {
        Song { id: id.into(), listed: None, title: format!("Song {id}"), artists: vec![(Some("UC1".into()), "Artist".into())], album: None, length_ms: Some(200_000), art: None }
    }

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ytm-history-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Quits and waits for the writer to finish, however long it takes: `History::quit` gives
    /// up after a while, and a slow one could still be making the file the test opens next.
    fn quit(h: &mut History) {
        let writer = h.thread.take().unwrap();
        h.quit();
        writer.join().unwrap();
    }

    fn plays(db: &Connection) -> Vec<(String, i64, String)> {
        let mut q = db.prepare("SELECT song_id, heard_ms, ended FROM plays ORDER BY id").unwrap();
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().collect::<Result<_, _>>().unwrap()
    }

    #[test]
    fn counted_and_skipped() {
        assert!(counts(100_000, Some(200_000)));
        assert!(!counts(99_999, Some(200_000)));
        // Long songs: four minutes is enough.
        assert!(counts(240_000, Some(3_600_000)));
        // Too short to count at all.
        assert!(!counts(29_000, Some(29_000)));
        assert!(!counts(239_000, None) && counts(240_000, None));
        assert!(skipped(10_000, "changed") && !skipped(10_000, "done") && !skipped(31_000, "changed"));
        assert!(!skipped(10_000, End::Stopped.word()), "it went on to a phone, or nothing came after it");
    }

    /// The play of `song`, heard for `heard`, ended `done`, as one from another device.
    fn play(song: &Song, started_ms: u64, heard_ms: u64) -> Play {
        Play {
            song: song.clone(),
            started_ms,
            utc_offset_min: 60,
            heard_ms,
            ended: End::Done.word().to_owned(),
            ended_ms: Some(started_ms + heard_ms),
            context: Some(("album".to_owned(), Some("MPRE1".to_owned()))),
            account: Some("0123456789abcdef".to_owned()),
        }
    }

    #[test]
    fn a_play_goes_across_and_comes_back() {
        let whole = Play {
            song: Song { id: "dQw4w9WgXcQ".into(), listed: None, title: "Song".into(), artists: vec![(Some("UC1".into()), "Artist".into()), (None, "Other".into())], album: Some((Some("MPRE2".into()), "Album".into())), length_ms: Some(200_000), art: Some("https://i.ytimg.com/vi/a/w.jpg".into()) },
            started_ms: 5,
            utc_offset_min: 60,
            heard_ms: 100_000,
            ended: "crash".into(),
            ended_ms: Some(6),
            context: Some(("album".to_owned(), Some("MPRE1".to_owned()))),
            account: Some("0123456789abcdef".to_owned()),
        };
        assert_eq!(Play::of(&whole.value()).unwrap(), whole);
        // What a line leaves out is read as it can be: no ids, no album, nothing heard.
        let short = Play::of(&serde_json::json!({ "started_ms": 7, "video_id": "dQw4w9WgXcQ", "title": "Song", "artists": ["Artist"], "heard_ms": 0, "ended": "changed" })).unwrap();
        assert_eq!(short, Play { song: Song { id: "dQw4w9WgXcQ".into(), listed: None, title: "Song".into(), artists: vec![(None, "Artist".into())], album: None, length_ms: None, art: None }, started_ms: 7, utc_offset_min: 0, heard_ms: 0, ended: "changed".into(), ended_ms: None, context: None, account: None });
        // What isn't a play, or can't be one here.
        for line in [
            serde_json::json!({}),
            serde_json::json!({ "started_ms": 1, "video_id": "short", "artists": [] }),
            serde_json::json!({ "started_ms": 1, "video_id": "dQw4w9WgXcQ", "artists": "x" }),
            serde_json::json!({ "started_ms": -1, "video_id": "dQw4w9WgXcQ", "artists": [] }),
        ] {
            assert!(Play::of(&line).is_none(), "{}", line);
        }
        // Held to what it may be: no end of the world, no cover from elsewhere.
        let held = Play::of(&serde_json::json!({ "started_ms": 1, "video_id": "dQw4w9WgXcQ", "title": "\u{202e}Song\u{7}", "artists": ["Artist"], "utc_offset_min": 99_999, "heard_ms": 9_000_000_000u64, "ended": "whatever", "art": "http://not.ours/x.jpg" })).unwrap();
        assert_eq!((held.song.title.as_str(), held.utc_offset_min, held.heard_ms, held.ended.as_str(), held.song.art.as_deref()), ("Song", 1080, 604_800_000, "stopped", None));
    }

    #[test]
    fn play_counts_add_up_the_plays_that_count() {
        let empty = temp_dir();
        assert!(super::play_counts(&empty).unwrap().is_empty());
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            // a: two plays that count and a skip; b: one that counts; c: still playing.
            for (id, heard, end) in [("a", 100_000, End::Done), ("a", 10_000, End::Changed), ("a", 150_000, End::Changed), ("b", 120_000, End::Done)] {
                let row = begin(&mut db, &song(id), None, None, 1).unwrap();
                finish(&db, row, heard, end).unwrap();
            }
            begin(&mut db, &song("c"), None, None, 1).unwrap();
        }
        let counts = super::play_counts(&dir).unwrap();
        assert_eq!(counts.get("a"), Some(&2));
        assert_eq!(counts.get("b"), Some(&1));
        assert_eq!(counts.get("c"), None);
    }

    #[test]
    fn a_music_video_played_as_its_song_counts_for_both_ids() {
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            // A list holds the music video: the play starts under its ID, then turns out to be the song version.
            let row = begin(&mut db, &song("videoId0001"), None, None, 1).unwrap();
            let mut song_version = song("songId00001");
            song_version.listed = Some("videoId0001".into());
            retag(&mut db, row, &song_version).unwrap();
            finish(&db, row, 150_000, End::Done).unwrap();
            // A play of the song itself (not from a video listing) counts for its own ID only.
            let row = begin(&mut db, &song("songId00001"), None, None, 2).unwrap();
            finish(&db, row, 150_000, End::Done).unwrap();
        }
        let counts = super::play_counts(&dir).unwrap();
        assert_eq!(counts.get("videoId0001"), Some(&1));
        assert_eq!(counts.get("songId00001"), Some(&2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retag_after_playback_began_keeps_the_listed_video_id() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        // A list holds the music video; its song version is found only after playback began.
        h.begin(1, song("videoId0001"), None, None);
        status.mark_listen(1);
        h.frame(1);
        // Song::of gives a song version no listed ID: the history fills it in from the play.
        h.retag(song("songId00001"));
        h.end(End::Done);
        quit(&mut h);
        let all = super::plays(&dir).unwrap().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].song.id.as_str(), all[0].song.listed.as_deref()), ("songId00001", Some("videoId0001")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A jam's guest can move the queue on to the next song while the old one still plays
    /// (crossfade): the open play is only relabelled while the queue is still on the song it
    /// started with, so it isn't saved as the next song.
    #[test]
    fn a_play_is_not_retagged_once_the_queue_moved_on() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        h.begin(1, song("videoId0001"), None, None);
        status.mark_listen(1);
        h.frame(1);
        let next = crate::model::Track { id: "nextSong001".into(), title: "Next".into(), ..Default::default() };
        // The queue is still on the song the play started with: its song version relabels it.
        assert!(h.wants_song(Some("videoId0001"), Some(&next)));
        // The queue moved on (jam guest, crossfade): the open play must not be relabelled.
        assert!(!h.wants_song(Some("nextSong001"), Some(&next)));
        assert!(!h.wants_song(None, Some(&next)));
        // A song version of the play's own song is wanted too.
        let same = crate::model::Track { id: "songId00001".into(), title: "Song".into(), ..Default::default() };
        assert!(h.wants_song(Some("videoId0001"), Some(&same)));
        quit(&mut h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_play_turned_back_to_its_own_id_counts_once() {
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            // Started as a video's song version, then fell back to the video's own ID: the row
            // keeps listed_id = the video, now the same as its song_id.
            let mut song_version = song("songId00001");
            song_version.listed = Some("videoId0001".into());
            let row = begin(&mut db, &song_version, None, None, 1).unwrap();
            let mut back = song("videoId0001");
            back.listed = Some("videoId0001".into());
            retag(&mut db, row, &back).unwrap();
            finish(&db, row, 150_000, End::Done).unwrap();
        }
        let counts = super::play_counts(&dir).unwrap();
        assert_eq!(counts.get("videoId0001"), Some(&1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plays_from_elsewhere_go_in_once_each() {
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            let id = begin(&mut db, &song("a"), None, None, 5).unwrap();
            finish(&db, id, 30_000, End::Done).unwrap();
            let same = play(&song("a"), 5, 30_000);
            let other = play(&song("b"), 6, 100_000);
            assert_eq!(merge(&mut db, &[same, other]).unwrap(), 1);
        }
        {
            let db = open(&dir).unwrap();
            let mut q = db.prepare("SELECT song_id, started_ms, heard_ms, ended, context FROM plays ORDER BY started_ms").unwrap();
            let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?))).unwrap().collect::<Result<Vec<_>, _>>().unwrap();
            assert_eq!(rows, [("a".into(), 5, 30_000, "done".into(), None), ("b".into(), 6, 100_000, "done".into(), Some("album".into()))]);
        }
        // What's here already, as one from another device: nothing new comes of it.
        assert_eq!(merge(&mut open(&dir).unwrap(), &[play(&song("b"), 6, 100_000)]).unwrap(), 0);
        // The whole of it reads back as it went in.
        let all = super::plays(&dir).unwrap().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!((all[1].song.id.as_str(), all[1].started_ms, all[1].heard_ms, all[1].ended.as_str(), all[1].context.as_ref().map(|(kind, _)| kind.as_str())), ("b", 6, 100_000, "done", Some("album")));
        // Nothing is read where there's no history.
        assert_eq!(super::plays(&dir.join("nowhere")).unwrap(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_play_from_elsewhere_leaves_a_song_thats_here_as_it_is() {
        let dir = temp_dir();
        let here = Song { id: "a".into(), listed: None, title: "Song".into(), artists: vec![(Some("UC1".into()), "Artist".into())], album: Some((Some("MPRE1".into()), "Album".into())), length_ms: Some(200_000), art: None };
        let less = Song { title: String::new(), artists: vec![(None, "Someone".into())], album: None, ..here.clone() };
        let new = Song { id: "b".into(), ..here.clone() };
        let mut db = open(&dir).unwrap();
        let id = begin(&mut db, &here, None, None, 5).unwrap();
        finish(&db, id, 30_000, End::Done).unwrap();
        assert_eq!(merge(&mut db, &[play(&less, 6, 100_000), play(&new, 7, 100_000)]).unwrap(), 2);
        drop(db);
        let all = super::plays(&dir).unwrap().unwrap();
        assert_eq!(all.iter().map(|p| &p.song).collect::<Vec<_>>(), [&here, &here, &new]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plays_that_come_in_are_noted_as_a_change() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status, true, Arc::new(|| {}));
        let before = h.changes();
        h.merge(vec![play(&song("b"), 6, 100_000)]);
        quit(&mut h);
        assert!(h.changes() > before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turned_off_no_plays_come_in() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status, false, Arc::new(|| {}));
        let before = h.changes();
        h.merge(vec![play(&song("b"), 6, 100_000)]);
        quit(&mut h);
        assert_eq!(h.changes(), before);
        assert!(plays(&open(&dir).unwrap()).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_crash_leaves_the_play_ended_crash() {
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            let id = begin(&mut db, &song("a"), None, None, 1).unwrap();
            save_heard(&db, id, 42_000).unwrap();
            // Dropped without finishing: the app died.
        }
        let db = open(&dir).unwrap();
        assert_eq!(plays(&db), vec![("a".into(), 42_000, "crash".into())]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovered_crashed_plays_are_a_change_to_the_history() {
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            begin(&mut db, &song("a"), None, None, 1).unwrap();
        }
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        quit(&mut h);
        assert_eq!(h.changes(), 1);
        // A history that closed cleanly has nothing recovered to tell of.
        let clean = temp_dir();
        let mut h = History::start(&clean, status, true, Arc::new(|| {}));
        quit(&mut h);
        assert_eq!(h.changes(), 0);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&clean);
    }

    #[test]
    fn learning_a_songs_length_is_a_change_to_the_history() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        // A play of a song whose length isn't known: its earlier plays can't count yet.
        let mut unknown = song("a");
        unknown.length_ms = None;
        h.begin(1, unknown, None, None);
        status.mark_listen(1);
        h.end(End::Done);
        // Let the writer take in the end of that play.
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while h.changes() == 0 && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let before = h.changes();
        assert!(before > 0);
        // The same song later, with a length: earlier plays count by it now.
        h.begin(2, song("a"), None, None);
        // Wait for the writer to take in that play, then a corrected length for the song.
        let until = std::time::Instant::now() + Duration::from_secs(5);
        let mut after = h.changes();
        while after == before && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
            after = h.changes();
        }
        assert!(after > before);
        let mut corrected = song("a");
        corrected.length_ms = Some(300_000);
        h.begin(3, corrected, None, None);
        quit(&mut h);
        assert!(h.changes() > after);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writer_keeps_plays_and_heard_time() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        h.begin(1, song("a"), Some("acct".into()), Some(Context { kind: "album", id: Some("MPRE1".into()) }));
        // An A-B jump back: still one play.
        assert!(h.carry_on(2));
        status.mark_listen(2);
        h.frame(2);
        h.played_out();
        // Repeat one: a new play of the same song.
        h.begin(3, song("a"), None, None);
        status.mark_listen(3);
        h.begin(4, song("b"), None, None);
        status.mark_listen(4);
        h.frame(4);
        // Stopped: the app moved to a generation with no play.
        h.frame(5);
        quit(&mut h);
        let db = open(&dir).unwrap();
        let rows = plays(&db);
        assert_eq!(rows.iter().map(|r| (r.0.as_str(), r.2.as_str())).collect::<Vec<_>>(), vec![("a", "done"), ("a", "changed"), ("b", "stopped")]);
        let account: Option<String> = db.query_row("SELECT account FROM plays ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
        assert_eq!(account.as_deref(), Some("acct"));
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turning_off_keeps_nothing_and_clear_forgets_all() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        h.begin(1, song("a"), None, None);
        h.set_on(false);
        h.begin(2, song("b"), None, None);
        h.set_on(true);
        h.begin(3, song("c"), None, None);
        status.mark_listen(3);
        h.end(End::Changed);
        quit(&mut h);
        let db = open(&dir).unwrap();
        assert_eq!(plays(&db).into_iter().map(|r| r.0).collect::<Vec<_>>(), vec!["c".to_owned()]);
        drop(db);

        let mut h = History::start(&dir, status, true, Arc::new(|| {}));
        h.clear();
        while !matches!(h.notes.recv_timeout(Duration::from_secs(5)), Ok(Note::Cleared)) {}
        quit(&mut h);
        let db = open(&dir).unwrap();
        assert!(plays(&db).is_empty());
        let songs: i64 = db.query_row("SELECT count(*) FROM songs", [], |r| r.get(0)).unwrap();
        assert_eq!(songs, 0);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_play_that_never_started_isnt_kept() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        // Wouldn't play, and was skipped.
        h.begin(1, song("a"), None, None);
        h.frame(1);
        h.begin(2, song("b"), None, None);
        // Started since the last frame.
        status.mark_listen(2);
        h.begin(3, song("c"), None, None);
        // Stopped, and closed, while still loading.
        h.end(End::Stopped);
        h.begin(4, song("d"), None, None);
        quit(&mut h);
        let db = open(&dir).unwrap();
        assert_eq!(plays(&db), vec![("b".into(), 0, "changed".into())]);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_play_nothing_came_after_can_end_another_way() {
        let dir = temp_dir();
        let status = Arc::new(AudioStatus::default());
        let mut h = History::start(&dir, status.clone(), true, Arc::new(|| {}));
        h.begin(1, song("a"), None, None);
        status.mark_listen(1);
        h.played_out();
        h.plays_on();
        h.begin(2, song("b"), None, None);
        status.mark_listen(2);
        h.played_out();
        quit(&mut h);
        let db = open(&dir).unwrap();
        assert_eq!(plays(&db).into_iter().map(|r| r.2).collect::<Vec<_>>(), vec!["changed".to_owned(), "done".to_owned()]);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progress_is_written_only_when_theres_more() {
        let dir = temp_dir();
        let mut db = open(&dir).unwrap();
        let id = begin(&mut db, &song("a"), None, None, 1).unwrap();
        let mut row = Row { id, since: 0, saved_ms: 0 };
        save_progress(&db, &mut row, 30_000).unwrap();
        assert_eq!(plays(&db)[0].1, 30_000);
        let writes = db.total_changes();
        // Paused: the same again.
        save_progress(&db, &mut row, 30_000).unwrap();
        assert_eq!(db.total_changes(), writes);
        save_progress(&db, &mut row, 60_000).unwrap();
        assert_eq!(plays(&db)[0].1, 60_000);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_takes_the_backup_and_damaged_files_too() {
        let dir = temp_dir();
        let db = open(&dir).unwrap();
        let gone = [BACKUP, "history-damaged-1.db", "history-damaged-1.db-wal", "history-damaged-1.db-shm", "history-damaged-2.db"];
        for name in gone {
            std::fs::write(dir.join(name), b"plays").unwrap();
        }
        // One that can't be deleted as a file is told of, and the others still go.
        let stuck = dir.join("history-damaged-0.db");
        std::fs::create_dir(&stuck).unwrap();
        assert!(clear(&db, &dir).is_err());
        assert!(gone.iter().all(|name| !dir.join(name).exists()));
        std::fs::remove_dir(&stuck).unwrap();
        clear(&db, &dir).unwrap();
        assert!(dir.join(FILE).exists());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reader_waits_for_the_migration_instead_of_giving_up() {
        let dir = temp_dir();
        {
            // A schema-1 file, as the writer left it before this version: no listed_id yet.
            let db = open(&dir).unwrap();
            db.execute_batch("ALTER TABLE plays DROP COLUMN listed_id; PRAGMA user_version = 1;").unwrap();
        }
        // A reader that comes before the writer's migration says it's still updating, not that
        // the history is unreadable.
        let e = super::plays(&dir).unwrap_err();
        assert!(e.downcast_ref::<Migrating>().is_some(), "{e:#}");
        // The writer updates it, and then it reads as ever.
        drop(open(&dir).unwrap());
        assert!(super::plays(&dir).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_versions_file_is_left_alone() {
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            begin(&mut db, &song("a"), None, None, 5).unwrap();
            db.pragma_update(None, "user_version", 99).unwrap();
        }
        std::fs::write(dir.join(BACKUP), b"the backup").unwrap();
        let before = std::fs::read(dir.join(FILE)).unwrap();
        for _ in 0..2 {
            let e = open(&dir).unwrap_err();
            assert!(e.to_string().contains("newer version"), "{e:#}");
            assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), before);
            assert_eq!(std::fs::read(dir.join(BACKUP)).unwrap(), b"the backup");
            assert!(std::fs::read_dir(&dir).unwrap().all(|f| !f.unwrap().file_name().to_string_lossy().starts_with(DAMAGED)));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_writes_a_line_per_play() {
        let dir = temp_dir();
        let mut db = open(&dir).unwrap();
        let id = begin(&mut db, &song("a"), None, None, 5).unwrap();
        finish(&db, id, 150_000, End::Done).unwrap();
        let path = dir.join("out.jsonl");
        assert_eq!(export(&db, &path).unwrap(), 1);
        let line: serde_json::Value = serde_json::from_str(std::fs::read_to_string(&path).unwrap().trim()).unwrap();
        assert_eq!(line["video_id"], "a");
        assert_eq!(line["artists"][0], "Artist");
        assert_eq!(line["counted"], true);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_file_is_put_back_from_the_backup() {
        let dir = temp_dir();
        {
            let mut db = open(&dir).unwrap();
            let id = begin(&mut db, &song("a"), None, None, 5).unwrap();
            finish(&db, id, 1, End::Done).unwrap();
            backup_if_due(&db, &dir);
        }
        assert!(dir.join(BACKUP).exists());
        for ext in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(PathBuf::from(format!("{}{ext}", dir.join(FILE).display())));
        }
        std::fs::write(dir.join(FILE), b"not a database, not at all, garbage garbage garbage garbage").unwrap();
        let db = open(&dir).unwrap();
        assert_eq!(plays(&db).len(), 1);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
