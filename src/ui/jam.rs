//! Listen together: the page (start, join, the room), the host sending its playback
//! to the room, and guests following it. The connection itself is `crate::jam`.

use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use egui::{Align2, RichText, Sense, Ui, pos2, vec2};

use super::pages::{divider, page_title, section_label, setting_row, setting_row_wide, settings_card, slider_track, toggle};
use super::queue::{Entry, Queue};
use super::widgets::{icon_at, pill};
use super::{Action, App, Page};
use crate::audio::AudioCmd;
use crate::jam::{Cmd, Event, GuestCap, Jam, Member, QueueEntry, RoomState, Tick};
use crate::model::{Target, Track};
use crate::theme::{self, icon};

/// Guests further than this from the host jump to where the host is.
const MAX_DRIFT: Duration = Duration::from_millis(350);
/// With a manual offset set, the one-time settle after a song starts or a crossfade
/// ends seeks past this much drift so the offset holds for the whole song.
const OFFSET_SETTLE_DRIFT: Duration = Duration::from_millis(40);
/// A song with no more than this left was ending when the host moved on: the longest
/// crossfade a host can have, and some for a guest playing a little behind.
const ENDING: Duration = Duration::from_secs(super::CROSSFADE_MAX as u64 + 3);
/// How far from the host a guest may be while it crossfades, which a seek would end.
const FADE_DRIFT: Duration = Duration::from_secs(3);
/// How long a guest's song plays on for the host's next one to start before it stops
/// anyway: as long as a song waits for the next to load anywhere else.
const FADE_WAIT: Duration = Duration::from_secs(3);
/// The host re-sends its position this often while playing, so drift gets corrected.
const TICK_EVERY: Duration = Duration::from_secs(15);
/// Songs before / after the current one sent to guests (liked-songs queues are huge).
const BEFORE: usize = 20;
const AFTER: usize = 100;

/// How the host keeps the jam's queue in order (#510).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// As songs come in: people's after the current song, ahead of autoplay's.
    #[default]
    Added,
    /// People's songs take turns, and new ones join the turns as they come in.
    ByListener,
}

#[derive(Default)]
pub struct Session {
    conn: Option<Jam>,
    /// We started the room (until the server says who the host is).
    created: bool,
    welcomed: bool,
    reconnecting: bool,
    you: String,
    host: String,
    control: bool,
    /// Guests may add songs.
    queue: bool,
    /// Songs guests play start right away (the host's choice, sent with the state). Only
    /// while guests may add songs: see `plays_now`.
    play_now: bool,
    /// Songs one guest may have waiting: the host picks it, guests get it with the state.
    guest_waiting: GuestCap,
    members: Vec<Member>,
    /// Host: how the queue is kept in order.
    pub order: Order,
    /// Host: the latest Play next, which By listener leaves next.
    next: Option<String>,
    /// The code typed on the page.
    code_input: String,
    /// The name others see (saved); empty: the account's name.
    pub name: String,
    /// Guest: manual playback offset in ms (saved); positive plays ahead of the host.
    pub latency_ms: i32,
    /// Guest: offset shown while dragging the slider, before it is committed.
    latency_preview: Option<i32>,
    /// Guest: a forced latency sync was blocked by buffering or a crossfade.
    latency_sync_pending: bool,
    error: Option<String>,

    // host
    /// Fingerprint of the last state sent, and where playback was then.
    sent_sig: u64,
    sent: Option<(Tick, Instant)>,
    /// Index in our queue of the first song sent (guests' indexes are relative to it).
    sent_from: usize,

    // guest
    /// The host's latest position.
    last: Option<(Tick, Instant)>,
    /// The song we started for the room, and when we asked for it.
    loaded: Option<String>,
    /// Our copy of the loaded song played out. A guest playing ahead reaches the end
    /// before the host does, and a host repeating the song keeps its ID, so the loaded
    /// song never changes and nothing would start it again.
    pub finished: bool,
    /// The last song reported to YouTube as played, so pauses don't count it twice.
    reported: Option<String>,
    load_started: Option<Instant>,
    /// Since when our song has played on for the host's next one to start, to fade into it.
    fade_wait: Option<Instant>,
    /// When the crossfade into the song we started for the room is over.
    fading: Option<Instant>,
    /// How long songs take to start here, so they're opened that far ahead.
    load_ms: u64,
    /// Steps of the YTM_JAM_SCRIPT dev hook already run.
    script_done: usize,
}

impl Session {
    pub fn active(&self) -> bool {
        self.conn.is_some()
    }

    pub fn is_host(&self) -> bool {
        self.active() && if self.welcomed { self.you == self.host } else { self.created }
    }

    /// In a room someone else hosts: playback follows the host.
    pub fn guest(&self) -> bool {
        self.active() && !self.is_host()
    }

    /// Songs guests play start right away: the host allows it, and guests may add songs.
    fn plays_now(&self) -> bool {
        self.queue && self.play_now
    }

    /// The host lets guests control playback (`control`) and add songs (`queue`). Without
    /// adding, guests have no songs to play right away; turned back on, that starts off.
    fn allow(&mut self, control: bool, queue: bool) {
        self.control = control;
        self.queue = queue;
        if !queue {
            self.play_now = false;
        }
        if let Some(c) = &self.conn {
            c.set_control(control, queue);
        }
    }

    /// A guest the host hasn't let control playback.
    pub fn guest_without_control(&self) -> bool {
        self.guest() && !self.control
    }

    /// The room's code, once it has let you in.
    pub fn code(&self) -> Option<&str> {
        self.conn.as_ref().filter(|_| self.welcomed).map(|c| c.code.as_str())
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    fn leave(&mut self) {
        // is_host() depends on conn still being present.
        let host = self.is_host();
        if let Some(c) = self.conn.take() {
            if host {
                c.end();
            }
            c.leave();
        }
    }
}

fn my_name(app: &App) -> String {
    [Some(app.jam.name.clone()), app.account_name.clone()]
        .into_iter()
        .flatten()
        .map(|n| n.trim().to_owned())
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| crate::tr!("jam-guest").to_owned())
}

/// A new session, keeping what the page holds (the typed code, the name, the latency offset).
fn fresh(app: &mut App, created: bool) {
    let code_input = std::mem::take(&mut app.jam.code_input);
    let name = std::mem::take(&mut app.jam.name);
    let latency_ms = app.jam.latency_ms;
    app.jam = Session { created, code_input, name, latency_ms, queue: true, load_ms: 800, ..Default::default() };
}

pub fn start(app: &mut App) {
    start_with(app, crate::jam::new_code());
}

fn start_with(app: &mut App, code: String) {
    leave(app);
    fresh(app, true);
    app.jam.conn = Some(Jam::start(&app.backend, code, true, my_name(app)));
    // Guests get the host's exact upload: a song version standing in for a music video
    // goes back to the video, from the same point. And YouTube's, not a source's file.
    app.play_listed_upload();
    app.off_sources_for_jam();
}

pub fn join(app: &mut App, code: &str) {
    let Some(code) = crate::jam::normalize_code(code) else {
        app.jam.error = Some(crate::tr!("jam-code-length").into());
        return;
    };
    if app.jam.conn.as_ref().is_some_and(|c| c.code == code) {
        return;
    }
    leave(app);
    // A guest plays at the host's position: where the track playing here was left is noted now.
    app.note_where_left();
    app.left_from = None;
    fresh(app, false);
    app.jam.conn = Some(Jam::start(&app.backend, code, false, my_name(app)));
    app.play_listed_upload();
    app.off_sources_for_jam();
}

/// Leave the room (the host ends it for everyone). Playback carries on locally.
pub fn leave(app: &mut App) {
    let active = app.jam.active();
    app.jam.leave();
    fresh(app, false);
    if active {
        for entry in &mut app.queue.entries {
            entry.jam = None;
        }
        forget_queue_actions(app);
    }
    // A guest's queue was the host's: hidden explicit songs leave it.
    app.queue.drop_explicit();
}

/// Dev hooks: YTM_JAM_HOST=<code> starts a room with that code, YTM_JAM_JOIN=<code> joins one.
pub fn dev_hooks(app: &mut App) {
    if let Some(code) = super::dev_var("YTM_JAM_HOST").and_then(crate::jam::normalize_code) {
        app.go(Page::Jam);
        start_with(app, code);
    } else if let Some(code) = super::dev_var("YTM_JAM_JOIN") {
        app.go(Page::Jam);
        join(app, code);
    }
}

/// Dev hook: YTM_JAM_SCRIPT="<secs>:<action>,…" presses buttons at those app times, as
/// whoever this instance is (a guest's go to the host as requests). Actions: skip, prev,
/// toggle, seek=<secs>, add=<videoId> (titled with it), control=on|off, queue=on|off, and
/// the host's order=added|listener, shuffle and cap=<songs>|unlimited.
pub fn dev_script(app: &mut App, ctx: &egui::Context, now: f64) {
    let Some(script) = super::dev_var("YTM_JAM_SCRIPT") else { return };
    for (i, step) in script.split(',').enumerate() {
        let Some((t, act)) = step.split_once(':') else { continue };
        let Ok(t) = t.parse::<f64>() else { continue };
        if i < app.jam.script_done {
            continue;
        }
        if now < t {
            // A paused app doesn't redraw on its own.
            ctx.request_repaint_after(Duration::from_secs_f64(t - now));
            break;
        }
        app.jam.script_done = i + 1;
        log::info!("jam: script {act}");
        match act {
            "skip" => app.next(),
            "prev" => app.prev(),
            "toggle" => app.toggle(),
            "control=on" => set_control(app, true, app.jam.queue),
            "control=off" => set_control(app, false, app.jam.queue),
            "queue=on" => set_control(app, app.jam.control, true),
            "queue=off" => set_control(app, app.jam.control, false),
            "order=added" => set_order(app, Order::Added),
            "order=listener" => set_order(app, Order::ByListener),
            "shuffle" => shuffle_once(app),
            "cap=unlimited" => app.jam.guest_waiting = GuestCap::UNLIMITED,
            a if a.starts_with("cap=") => {
                if let Ok(n) = a[4..].parse() {
                    app.jam.guest_waiting = GuestCap::songs(n);
                }
            }
            a if a.starts_with("add=") => {
                let track = crate::model::Track { id: a[4..].to_owned(), title: a[4..].to_owned(), artists: vec![], ..Default::default() };
                app.apply(Action::Enqueue(track));
            }
            a if a.starts_with("seek=") => {
                if let Ok(s) = a[5..].parse() {
                    app.apply(Action::Seek(s));
                }
            }
            _ => {}
        }
    }
}

/// A link (or a code from another launch) asked to join a room: its code is filled in on
/// the page, and joining waits for Join, so a web page can't put anyone in a room.
pub fn open_link(app: &mut App, code: String) {
    app.go(Page::Jam);
    let normalized = crate::jam::normalize_code(&code);
    if normalized.is_some() && app.jam.conn.as_ref().map(|c| Some(&c.code)) == Some(normalized.as_ref()) {
        return;
    }
    app.jam.code_input = normalized.unwrap_or(code);
    app.jam.error = None;
    if app.jam.conn.is_some() {
        app.toast(crate::tr!("jam-leave-before-joining"));
    }
}

/// Every frame: handle what arrived, then (host) send changes or (guest) catch up.
pub fn tick(app: &mut App) {
    let Some(conn) = &app.jam.conn else { return };
    let mut events = Vec::new();
    while let Some(e) = conn.try_recv() {
        events.push(e);
    }
    for e in events {
        on_event(app, e);
    }
    if !app.jam.welcomed || app.jam.reconnecting {
        return;
    }
    if app.jam.is_host() {
        host_send(app);
    } else {
        guest_follow(app);
    }
}

fn on_event(app: &mut App, e: Event) {
    let s = &mut app.jam;
    match e {
        Event::Welcome { you, host, control, queue, members } => {
            let rejoin = s.welcomed;
            s.welcomed = true;
            s.reconnecting = false;
            s.error = None;
            s.you = you;
            s.host = host;
            s.control = control;
            s.queue = queue;
            s.members = members;
            // Send our state straight away when hosting.
            s.sent_sig = 0;
            if !rejoin && s.created {
                app.toast(crate::tr!("jam-started"));
            } else if !rejoin {
                app.toast(crate::tr!("jam-joined"));
            }
        }
        Event::Members { host, members } => {
            let promoted = s.you != s.host && host == s.you;
            s.host = host;
            s.members = members;
            if promoted {
                s.sent_sig = 0;
                // The queue is ours now: hidden explicit songs leave it.
                app.queue.drop_explicit();
                app.toast(crate::tr!("jam-became-host"));
            }
        }
        Event::Control { on, queue } => {
            s.control = on;
            s.queue = queue;
        }
        Event::State(state, at) => {
            if s.is_host() {
                return;
            }
            // Kept if we become host, so the room's cap stays as it was.
            s.guest_waiting = state.guest_waiting;
            apply_state(app, state, at);
        }
        Event::Tick(t, at) => {
            if s.is_host() {
                return;
            }
            app.jam.last = Some((t, at));
            sync(app);
        }
        Event::Req { from, name, cmd } => {
            log::info!("jam: a guest asks to {}", if cmd.is_control() { "control playback" } else { "add a song" });
            host_request(app, from, name, cmd);
        }
        Event::Notice(m) => {
            log::info!("jam: {m}");
            app.toast(m);
        }
        Event::Reconnecting => s.reconnecting = true,
        Event::Closed(msg) => {
            let first = !s.welcomed;
            leave(app);
            if first {
                app.jam.error = Some(msg);
            } else {
                app.toast(msg);
            }
        }
    }
}

// ------------------------------------------------------------------------ host

/// Whether the host should send periodic or drift position ticks while playing.
/// Live streams play at the broadcast's live edge, not a seekable offset.
fn sends_position_ticks(buffering: bool, live: bool) -> bool {
    !buffering && !live
}

/// Manual playback offset bounds for Listen together guests, in ms (#1465).
pub const LATENCY_MAX_MS: i32 = 500;
pub const LATENCY_STEP_MS: i32 = 10;

/// Clamp a manual Listen together latency offset to the supported range.
pub fn clamp_latency_ms(ms: i32) -> i32 {
    ms.clamp(-LATENCY_MAX_MS, LATENCY_MAX_MS)
}

/// Target playback position for a guest, shifted by the manual latency offset.
/// Positive values play ahead of the host to compensate for slower outputs.
fn guest_target(host_pos: Duration, latency_ms: i32) -> Duration {
    let ms = clamp_latency_ms(latency_ms);
    if ms >= 0 {
        host_pos.saturating_add(Duration::from_millis(ms as u64))
    } else {
        host_pos.saturating_sub(Duration::from_millis(ms.unsigned_abs() as u64))
    }
}

/// Whether a guest drifted far enough from the host to seek. Never for a live
/// stream, whose position is local listening time rather than a broadcast offset.
fn guest_needs_seek(live: bool, off_ms: i64, fading: bool) -> bool {
    if live {
        return false;
    }
    let most = if fading { FADE_DRIFT } else { MAX_DRIFT };
    off_ms.unsigned_abs() > most.as_millis() as u64
}

/// Whether a one-time settle seek is needed. With a manual offset set it uses the
/// tighter threshold so the offset holds when the next song starts; live streams
/// and crossfades keep their safeguards.
fn guest_needs_seek_with_offset(live: bool, off_ms: i64, fading: bool, has_offset: bool) -> bool {
    if live {
        return false;
    }
    let most = if fading {
        FADE_DRIFT
    } else if has_offset {
        OFFSET_SETTLE_DRIFT
    } else {
        MAX_DRIFT
    };
    off_ms.unsigned_abs() > most.as_millis() as u64
}

/// Whether a guest sync should seek now, and whether a forced sync stays pending.
fn resolve_sync_seek(mode: SyncMode, pending: bool, live: bool, off_ms: i64, fading: bool, has_offset: bool) -> (bool, bool) {
    if live {
        return (false, false);
    }
    let effective = if mode == SyncMode::Force || pending { SyncMode::Force } else { mode };
    if effective == SyncMode::Force && fading {
        let seek = guest_needs_seek(live, off_ms, true);
        return (seek, !seek);
    }
    let seek = match effective {
        SyncMode::Normal => guest_needs_seek(live, off_ms, fading),
        SyncMode::Settle => guest_needs_seek_with_offset(live, off_ms, fading, has_offset),
        SyncMode::Force => !fading,
    };
    (seek, false)
}

/// Whether a guest whose copy of the room's song played out starts it again: the host is
/// still playing that song, and the host's position (plus the open-ahead the guest
/// starts with) is before the end. At or past the end the host is finishing or repeating
/// the song, whose next tick brings the position to start from: starting it again then
/// would only loop at the very end.
fn guest_restart(finished: bool, tick_playing: bool, target: Duration, end: Duration, ahead: Duration) -> bool {
    finished && tick_playing && target.saturating_add(ahead) < end
}

/// The part of the queue the room sees, the playing song's position, and a signature
/// of what would be sent: it runs every frame, so the state itself is only built
/// (`host_state`) when the signature changed.
fn host_tick(app: &App) -> (std::ops::Range<usize>, Tick, u64) {
    let index = app.queue.index.unwrap_or(0);
    let from = index.saturating_sub(BEFORE);
    let to = (index + AFTER).min(app.queue.entries.len()).max(from);
    let vid = app.current().map(|t| t.id.clone()).unwrap_or_default();
    let (pos, playing) = match app.resume_at {
        Some(at) => (at, false),
        None if app.is_live() => (Duration::ZERO, app.playing()),
        None => (app.audio.status.position(), app.playing()),
    };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for entry in app.queue.entries.get(from..to).unwrap_or_default() {
        entry.track.id.hash(&mut h);
        entry.jam.hash(&mut h);
    }
    (index - from).hash(&mut h);
    app.jam.plays_now().hash(&mut h);
    vid.hash(&mut h);
    playing.hash(&mut h);
    app.generation.hash(&mut h);
    app.jam.guest_waiting.hash(&mut h);
    (from..to, Tick { vid, pos: pos.as_millis() as u64, playing }, h.finish() | 1)
}

fn host_state(rows: &[Entry], index: usize, tick: &Tick, guest_waiting: GuestCap, play_now: bool) -> RoomState {
    let queue = rows.iter().map(|e| e.track.clone()).collect();
    let by = rows.iter().filter_map(|e| Some((e.track.id.clone(), e.jam.as_ref()?.by.clone()?))).collect();
    let owner = rows.iter().filter_map(|e| Some((e.track.id.clone(), e.jam.as_ref()?.owner.clone()))).collect();
    let entries = if rows.iter().any(|e| e.jam.is_some()) {
        rows.iter().map(|e| e.jam.as_deref().cloned()).collect()
    } else {
        Vec::new()
    };
    RoomState { queue, index, by, owner, entries, vid: tick.vid.clone(), pos: tick.pos, playing: tick.playing, guest_waiting, play_now }
}

fn host_send(app: &mut App) {
    let (range, tick, sig) = host_tick(app);
    let now = Instant::now();
    if app.jam.conn.is_none() {
        return;
    }
    let state = (sig != app.jam.sent_sig).then(|| {
        let index = app.queue.index.unwrap_or(0) - range.start;
        host_state(app.queue.entries.get(range).unwrap_or_default(), index, &tick, app.jam.guest_waiting, app.jam.plays_now())
    });
    let live = app.is_live();
    let s = &mut app.jam;
    let Some(conn) = &s.conn else { return };
    if let Some(state) = state {
        log::info!(
            "jam: sending state ({} songs, {} KB, {} at {} ms, playing {})",
            state.queue.len(),
            serde_json::to_vec(&state).map_or(0, |v| v.len() / 1024),
            state.vid,
            state.pos,
            state.playing
        );
        conn.send_state(&state);
        s.sent_sig = sig;
        s.sent_from = app.queue.index.unwrap_or(0).saturating_sub(BEFORE);
        s.sent = Some((tick, now));
        return;
    }
    // A song still loading has no real position yet: send once it plays. Live streams
    // don't send position ticks either.
    if !sends_position_ticks(app.buffering, live) {
        return;
    }
    let Some((sent, at)) = &s.sent else { return };
    // A seek: the position moved away from where it should be.
    let expected = sent.position_at(*at).as_millis() as i64;
    let jumped = (expected - tick.pos as i64).abs() > 1500;
    if jumped || (tick.playing && at.elapsed() >= TICK_EVERY) {
        log::debug!("jam: sending tick at {} ms", tick.pos);
        conn.send_tick(&tick);
        s.sent = Some((tick, now));
    }
}

/// The songs after the current one.
fn upcoming(app: &App) -> &[Entry] {
    let start = app.queue.index.map_or(0, |i| i + 1);
    app.queue.entries.get(start..).unwrap_or_default()
}

/// The cap, when `member` already has that many songs in `upcoming`: they can't add more.
fn cap_reached(upcoming: &[Entry], member: &str, cap: GuestCap) -> Option<u32> {
    cap.limit().filter(|&n| owned_count(upcoming, member) >= n as usize)
}

/// Songs in `entries` that `member` added.
fn owned_count(entries: &[Entry], member: &str) -> usize {
    entries.iter().filter(|e| e.jam.as_ref().is_some_and(|j| j.owner == member)).count()
}

/// Whether the host takes the song a guest `from` sent with `cmd`, and if so whether it
/// plays right away (only while the host lets guests' songs do that) rather than wait in
/// the queue. Their app checks too, but a request can cross the host's latest state: none
/// while adding is off, and none past their cap of waiting songs, which a song that plays
/// right away doesn't wait among.
fn host_takes(jam: &Session, from: &str, cmd: &Cmd, upcoming: &[Entry]) -> Option<bool> {
    let now = matches!(cmd, Cmd::Next { now: true, .. }) && jam.plays_now();
    if from == jam.you {
        return Some(now);
    }
    let over_cap = !now && cap_reached(upcoming, from, jam.guest_waiting).is_some();
    (jam.queue && !over_cap).then_some(now)
}

/// A guest's song goes right after the one playing (Play next). Played `now`, it starts,
/// as any song played does: the one it cut off stays behind it, for Previous. Whether it
/// should start playing (also when nothing was).
fn place_next(queue: &mut Queue, entry: Entry, now: bool) -> bool {
    if queue.play_next(entry) {
        return true;
    }
    let Some(i) = queue.index.filter(|_| now) else { return false };
    queue.index = Some(i + 1);
    queue.drop_explicit();
    true
}

/// A guest's Play next is the latest, for By listener to keep in place. Playing at once, it
/// isn't one, and an earlier Play next stays next.
fn reserve_next(s: &mut Session, id: &str, now: bool) {
    if !now {
        s.next = Some(id.to_owned());
    }
}

fn host_request(app: &mut App, from: String, name: String, cmd: Cmd) {
    if !app.jam.is_host() {
        return;
    }
    let mut now = false;
    if let Cmd::Add { track } | Cmd::Next { track, .. } = &cmd {
        // The host's setting decides what the jam plays.
        if app.hide_explicit && track.explicit {
            app.toast(crate::tr!("jam-explicit-skipped", name = name.as_str()));
            return;
        }
        let Some(right_away) = host_takes(&app.jam, &from, &cmd, upcoming(app)) else {
            log::info!("jam: a guest's song not taken: adding is off or their songs waiting reached the cap");
            return;
        };
        now = right_away;
    }
    match cmd {
        Cmd::Add { track } | Cmd::Next { track, .. } if track.id.is_empty() => {}
        Cmd::Add { track } => {
            app.toast(crate::tr!("jam-guest-added", name = name.as_str(), title = track.title.as_str()));
            let entry = Entry::new(track, Some(QueueEntry::new(from, Some(name))));
            let Some(i) = app.queue.index else {
                app.queue.enqueue(entry);
                app.play_current();
                return;
            };
            // After the current song and the other songs people added, ahead of autoplay. In
            // By listener at the end, after their other songs, for the turns to place it.
            let mut at = if app.jam.order == Order::ByListener { app.queue.entries.len() } else { i + 1 };
            while app.queue.entries.get(at).is_some_and(|e| e.jam.is_some()) {
                at += 1;
            }
            app.queue.insert_at(at, entry);
            app.prefetch_next();
            reorder(app);
        }
        Cmd::Next { track, .. } => {
            if now {
                app.toast(crate::tr!("jam-guest-played", name = name.as_str(), title = track.title.as_str()));
            } else {
                app.toast(crate::tr!("jam-guest-queued-next", name = name.as_str(), title = track.title.as_str()));
            }
            let jam = QueueEntry::new(from, Some(name));
            reserve_next(&mut app.jam, &jam.id, now);
            if place_next(&mut app.queue, Entry::new(track, Some(jam)), now) {
                app.play_current();
            } else {
                app.prefetch_next();
            }
            reorder(app);
        }
        // The server only passes these on while guests may control playback.
        Cmd::Toggle => app.toggle(),
        Cmd::Skip => app.next(),
        Cmd::Prev => app.prev(),
        Cmd::Seek { pos } if !app.is_live() => app.apply(Action::Seek(pos as f32 / 1000.0)),
        Cmd::Seek { .. } => {}
        Cmd::Jump { index } => {
            if let Some(i) = jump_target(app.jam.sent_from, index, app.queue.entries.len()) {
                app.queue.index = Some(i);
                app.queue.drop_explicit();
                app.play_current();
            }
        }
    }
}

/// Songs the host adds have their own turn even if a guest queued the same song.
pub fn host_entry(app: &mut App, mut track: Track, next: bool) -> Entry {
    // Home's songs come without a length, which Up next would leave blank.
    if track.duration.is_none() {
        track.duration = crate::downloads::duration(&track.id).or_else(|| app.queue.duration(&track.id)).or_else(|| app.lists.duration(&track.id));
    }
    if !app.jam.is_host() || app.jam.you.is_empty() {
        return track.into();
    }
    let jam = QueueEntry::new(app.jam.you.clone(), None);
    if next {
        app.jam.next = Some(jam.id.clone());
    }
    Entry::new(track, Some(jam))
}

/// Host: the songs people queued, the host too, that haven't played yet, for `requeue`.
pub fn to_come(app: &App) -> Vec<Entry> {
    if app.jam.is_host() { app.queue.jam_to_come() } else { Vec::new() }
}

/// Host: a list played in the queue's place goes on after the songs people had queued,
/// which stay next, as they do for a song clicked (#774).
pub fn requeue(app: &mut App, queued: Vec<Entry>) {
    if queued.is_empty() {
        return;
    }
    app.queue.add_many(queued, true);
    reorder(app);
}

/// Host: keep the queue in `order` from now on. As added keeps the order it has. By
/// listener turns the player's Shuffle off (keeping the order), which would reshuffle
/// the playlist's next pages and, turned off, put back the order from before.
pub fn set_order(app: &mut App, order: Order) {
    app.jam.order = order;
    if order == Order::ByListener {
        app.queue.clear_shuffle();
    }
    reorder(app);
}

/// Host: the songs after the current one shuffled, once, the player's Shuffle off as for
/// By listener. New songs then go in as added (By listener would only put its turns back).
pub fn shuffle_once(app: &mut App) {
    let from = app.queue.index.map_or(0, |i| i + 1).min(app.queue.entries.len());
    // The songs to come come back in another order: nothing stays picked.
    app.queue.sel.clear();
    let (done, rest) = app.queue.entries.split_at_mut(from);
    super::shuffle_with_mode(rest, done, app.queue.shuffle_mode, |e| &e.track);
    app.queue.clear_shuffle();
    app.jam.order = Order::Added;
    app.jam.next = None;
    app.prefetch_next();
}

/// By listener: the songs after the current one, and after the latest Play next, put in
/// turns (`by_listener`) from the one after whoever added the song playing.
pub fn reorder(app: &mut App) {
    if app.jam.is_host() && reorder_queue(&mut app.jam, &mut app.queue) {
        app.prefetch_next();
    }
}

/// `reorder`'s work on the queue: whether the order changed.
fn reorder_queue(s: &mut Session, q: &mut Queue) -> bool {
    if s.order != Order::ByListener {
        return false;
    }
    let mut from = q.index.map_or(0, |i| i + 1);
    let after = q.current_entry().and_then(|e| e.jam.as_ref()).map(|j| j.owner.as_str());
    if s.next.is_some() && s.next.as_deref() == q.entries.get(from).and_then(Entry::jam_id) {
        from += 1;
    } else {
        s.next = None;
    }
    let Some(rest) = q.entries.get(from..) else { return false };
    let owners: Vec<Option<&str>> = rest.iter().map(|e| e.jam.as_ref().map(|j| j.owner.as_str())).collect();
    let listeners: Vec<&str> = s.members.iter().map(|m| m.id.as_str()).collect();
    let order = by_listener(&owners, &listeners, after);
    if order.iter().enumerate().all(|(i, &j)| i == j) {
        return false;
    }
    // The songs to come come back in turns: nothing stays picked.
    q.sel.clear();
    let mut rest: Vec<Option<_>> = q.entries.drain(from..).map(Some).collect();
    q.entries.extend(order.into_iter().filter_map(|j| rest[j].take()));
    true
}

/// Host: a new queue replaced all or part of the old one.
pub fn queue_replaced(app: &mut App) {
    if app.jam.is_host() {
        forget_queue_actions(app);
    }
}

fn forget_queue_actions(app: &mut App) {
    app.jam.next = None;
    // An undo of the queue from before would bring back songs no one added now.
    if matches!(app.undo, Some(super::undo::Undo::Queue(_))) {
        app.undo = None;
    }
}

/// Host: the queue came back shuffled or not (a playlist's Shuffle, an undo). The player's
/// Shuffle is an order of the host's own, which By listener would undo, so then the order
/// goes back to As added; otherwise By listener puts it in turns again.
pub fn queue_came_back(app: &mut App) {
    if app.queue.shuffled() {
        app.jam.order = Order::Added;
    }
    reorder(app);
}

/// By listener's order for songs added by `owners` (member IDs; None for the playlist's
/// and autoplay's): one song from each listener in turn, each one's in the order they
/// were, skipping anyone with none left, then the songs no one added, as they were. The
/// turns go in `listeners`' order, from the one after `after` (whose song plays now);
/// people who left keep a turn, after them (by ID, so in the same order each time),
/// `after` too if they left.
/// Indexes into `owners`.
fn by_listener(owners: &[Option<&str>], listeners: &[&str], after: Option<&str>) -> Vec<usize> {
    let mut left: Vec<&str> = owners.iter().flatten().copied().chain(after).filter(|o| !listeners.contains(o)).collect();
    left.sort_unstable();
    left.dedup();
    let mut turns: Vec<&str> = listeners.to_vec();
    turns.extend(left);
    if let Some(p) = after.and_then(|a| turns.iter().position(|t| *t == a)) {
        turns.rotate_left(p + 1);
    }
    let mut songs = vec![std::collections::VecDeque::new(); turns.len()];
    let mut unowned = Vec::new();
    for (i, o) in owners.iter().enumerate() {
        match o.and_then(|o| turns.iter().position(|t| *t == o)) {
            Some(t) => songs[t].push_back(i),
            None => unowned.push(i),
        }
    }
    let mut out = Vec::with_capacity(owners.len());
    while out.len() + unowned.len() < owners.len() {
        out.extend(songs.iter_mut().filter_map(|s| s.pop_front()));
    }
    out.extend(unowned);
    out
}

/// Guest: manual playback offset to compensate for slower audio outputs (#1465).
fn latency_row(app: &mut App, ui: &mut Ui) {
    let displayed = app.jam.latency_preview.unwrap_or(app.jam.latency_ms);
    let mut v = displayed as f32;
    let mut commit = false;
    setting_row_wide(ui, crate::tr!("jam-latency"), Some(crate::tr!("jam-latency-desc")), 340.0, |ui| {
        let ms = if displayed == 0 {
            "0".to_owned()
        } else {
            format!("{:+}", displayed)
        };
        let label = crate::tr!("jam-latency-ms", ms = ms);
        ui.add_sized([58.0, 20.0], egui::Label::new(RichText::new(label).font(theme::semibold(13.0)).color(theme::text_dim())));
        let resp = slider_track(
            ui,
            &mut v,
            (-LATENCY_MAX_MS as f32, LATENCY_MAX_MS as f32, LATENCY_STEP_MS as f32),
            Some(0.0),
            160.0,
            crate::tr!("jam-latency"),
        );
        if resp.dragged() && !resp.drag_stopped() {
            app.jam.latency_preview = Some(clamp_latency_ms(v.round() as i32));
        } else if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
            app.jam.latency_preview = None;
            app.jam.latency_ms = clamp_latency_ms(v.round() as i32);
            commit = true;
        }
        // Keep Reset after the slider so showing or hiding it never shifts the slider's ID.
        if displayed != 0 && pill(ui, crate::tr!("extra-reset"), None, false).clicked() {
            app.jam.latency_preview = None;
            app.jam.latency_ms = 0;
            commit = true;
        }
    });
    // Seek once the value is settled: on release, a single click or double-click,
    // or Reset, rather than on every drag step.
    if commit {
        sync_with(app, SyncMode::Force);
    }
}

/// Room for the cap's four chips; a longer "Unlimited" in some language widens the row itself.
const CAP_CHIPS_W: f32 = 300.0;

/// Host: how many songs each guest may have waiting (#775). The next state sent carries it.
fn guest_waiting_row(app: &mut App, ui: &mut Ui) {
    let unlimited = crate::tr!("jam-guest-waiting-unlimited");
    setting_row_wide(ui, crate::tr!("jam-guest-waiting"), Some(crate::tr!("jam-guest-waiting-desc")), CAP_CHIPS_W, |ui| {
        // Right to left: the row reads 5, 10, 20, Unlimited.
        for cap in [GuestCap::UNLIMITED, GuestCap::songs(20), GuestCap::songs(10), GuestCap::songs(5)] {
            let label = cap.limit().map_or_else(|| unlimited.to_owned(), |n| n.to_string());
            if super::widgets::chip(ui, &label, app.jam.guest_waiting == cap).clicked() {
                app.jam.guest_waiting = cap;
            }
        }
    });
}

/// Host, above the queue: how it's kept in order, and Shuffle once.
pub fn order_row(app: &mut App, ui: &mut Ui, pad: f32) {
    ui.horizontal(|ui| {
        ui.add_space(pad);
        let modes = [
            (Order::Added, crate::tr!("jam-order-added"), crate::tr!("jam-order-added-desc")),
            (Order::ByListener, crate::tr!("jam-order-by-listener"), crate::tr!("jam-order-by-listener-desc")),
        ];
        for (order, label, desc) in modes {
            if super::widgets::chip(ui, label, app.jam.order == order).on_hover_text(desc).clicked() {
                set_order(app, order);
            }
        }
        if super::widgets::icon_button(ui, icon::SHUFFLE, 14.0, crate::tr!("jam-shuffle-once"), false).clicked() {
            shuffle_once(app);
        }
    });
}

/// Where a guest's jump goes in the host's queue: `index` counts from the first song the
/// guests were sent (`sent_from`). None past the queue's end, including for an index too
/// large to add, which a guest's app can send as it likes.
fn jump_target(sent_from: usize, index: usize, len: usize) -> Option<usize> {
    sent_from.checked_add(index).filter(|&i| i < len)
}

/// Host: what guests may do (control playback, add songs).
fn set_control(app: &mut App, on: bool, queue: bool) {
    app.jam.allow(on, queue);
}

// ----------------------------------------------------------------------- guest

fn apply_state(app: &mut App, state: RoomState, at: Instant) {
    let tick = Tick { vid: state.vid.clone(), pos: state.pos, playing: state.playing };
    app.queue_source = None;
    app.queue_list = None;
    app.played_search = None;
    app.played_radio = None;
    app.queue.fill = None;
    // The host's queue, in the host's order.
    app.queue.clear_shuffle();
    // The host's rows replace the guest's: nothing of theirs stays picked.
    app.queue.sel.clear();
    app.queue.chips.clear();
    app.play_pending = None;
    app.queue_pending.clear();
    app.jam.play_now = state.play_now;
    if state.queue.is_empty() {
        app.queue.entries.clear();
        app.queue.index = None;
        app.jam.loaded = None;
        app.jam.finished = false;
        app.audio.send(AudioCmd::Stop);
        app.jam.last = None;
        return;
    }
    app.queue.index = Some(state.index.min(state.queue.len() - 1));
    app.queue.entries = room_entries(state);
    app.jam.last = Some((tick, at));
    sync(app);
}

fn room_entries(state: RoomState) -> Vec<Entry> {
    let RoomState { queue, entries, by, owner, .. } = state;
    if entries.len() == queue.len() {
        return queue.into_iter().zip(entries).map(|(track, jam)| Entry::new(track, jam)).collect();
    }
    // Older hosts only provided one attribution per song.
    queue.into_iter().map(|track| {
        let by = by.get(&track.id).cloned();
        let owner = owner.get(&track.id).cloned();
        let jam = (by.is_some() || owner.is_some()).then(|| QueueEntry::new(owner.unwrap_or_default(), by));
        Entry::new(track, jam)
    }).collect()
}

/// Whether a guest crossfades into the room's next song: from a song that was ending,
/// which a host that crossfades leaves early, or from one the host skipped when skips
/// crossfade here too. `left` is how much of the guest's song was still to play.
fn fades_in(left: Option<Duration>, skips: bool) -> bool {
    skips || left.is_some_and(|l| l <= ENDING)
}

/// How a guest sync follows the host: periodic, settling after a start/crossfade,
/// or forced by a user action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SyncMode {
    Normal,
    Settle,
    Force,
}

/// Get playback to where the host is.
fn sync(app: &mut App) {
    sync_with(app, SyncMode::Normal);
}

fn sync_with(app: &mut App, mode: SyncMode) {
    let effective_mode = if mode == SyncMode::Force || app.jam.latency_sync_pending { SyncMode::Force } else { mode };
    let Some((tick, at)) = app.jam.last.clone() else { return };
    if tick.vid.is_empty() {
        return;
    }
    // A tick can name a song before its state arrives: wait for the state then.
    if app.current_id() != Some(tick.vid.as_str()) {
        match app.queue.entries.iter().position(|e| e.track.id == tick.vid) {
            Some(i) => app.queue.index = Some(i),
            None => return,
        }
    }
    let target = guest_target(tick.position_at(at), app.jam.latency_ms);
    if app.jam.loaded.as_deref() != Some(tick.vid.as_str()) || app.resume_at.is_some() {
        app.jam.latency_sync_pending = false;
        // The room moved on while our song was still playing: crossfade into the next
        // one, as the host's app did. Joining or resuming cuts over.
        let ours = app.jam.loaded.is_some() && app.resume_at.is_none() && !app.buffering && app.playing();
        let left = app.audio.status.duration().map(|d| d.saturating_sub(app.audio.status.position()));
        let fade = app.crossfade && ours && fades_in(left, app.crossfade_skips);
        // Ours was ending when the room moved on: for the listening history, it played out.
        let ended = ours && fades_in(left, false);
        if tick.playing {
            if ended {
                app.listening.end(crate::history::End::Done);
            }
            app.jam.fade_wait = None;
            // Opened a little ahead: by the time it starts, the host is there.
            let ahead = Duration::from_millis(app.jam.load_ms);
            // Joining a song counts as a play; catching up on the same one doesn't.
            let report = app.jam.reported.as_deref() != Some(tick.vid.as_str());
            app.jam.reported = Some(tick.vid.clone());
            app.jam.loaded = Some(tick.vid.clone());
            app.jam.load_started = Some(Instant::now());
            app.jam.finished = false;
            app.jam.fading = fade.then(|| Instant::now() + Duration::from_secs(app.crossfade_secs as u64));
            let was = std::mem::replace(&mut app.handoff, fade);
            app.play_current_at(target + ahead, report);
            app.handoff = was;
        } else if fade && app.jam.fade_wait.get_or_insert_with(Instant::now).elapsed() < FADE_WAIT {
            // The host's next song is still loading: ours plays on until it starts, as
            // the host's does, to be faded out of then.
        } else if app.jam.loaded.as_deref() != Some(tick.vid.as_str()) || app.resume_at != Some(target) {
            if ended {
                app.listening.end(crate::history::End::Done);
            }
            app.jam.fade_wait = None;
            app.jam.fading = None;
            // Paused: show the song at the host's position without loading it.
            app.audio.send(AudioCmd::Stop);
            app.jam.loaded = None;
            app.jam.finished = false;
            app.resume_at = Some(target);
            app.audio.status.position_ms.store(target.as_millis() as u64, Ordering::Relaxed);
            app.audio.status.duration_ms.store(app.current().and_then(|t| t.duration).map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
            app.request_art();
            if let Some(t) = app.current().cloned() {
                app.show_in_media(&t);
            }
        }
        return;
    }
    // Our copy of the room's song played out while the host is still on it: a guest with
    // a positive latency offset plays ahead, so its copy ends first, and the host
    // repeating the song keeps the same ID, so nothing would reload it. Start it again
    // where the host is, as the room's next song starts.
    let end = app
        .audio
        .status
        .duration()
        .or_else(|| app.current().and_then(|t| t.duration).map(|d| Duration::from_secs(u64::from(d))));
    let ahead = Duration::from_millis(app.jam.load_ms);
    if let Some(end) = end
        && !app.is_live()
        && guest_restart(app.jam.finished, tick.playing, target, end, ahead)
    {
        app.jam.latency_sync_pending = false;
        app.jam.fade_wait = None;
        app.jam.fading = None;
        app.jam.loaded = Some(tick.vid.clone());
        app.jam.load_started = Some(Instant::now());
        app.jam.finished = false;
        // The same song again, not a new play: it doesn't count twice in the history.
        app.play_current_at(target + ahead, false);
        return;
    }
    app.jam.fade_wait = None;
    if app.buffering {
        if mode == SyncMode::Force && !app.is_live() {
            app.jam.latency_sync_pending = true;
        }
        return;
    }
    if tick.playing != app.playing() {
        app.audio.send(if tick.playing { AudioCmd::Resume } else { AudioCmd::Pause });
    }
    let live = app.is_live();
    let pos = app.audio.status.position_smooth();
    let off = pos.as_millis() as i64 - target.as_millis() as i64;
    if !live {
        log::debug!("jam: {off:+} ms from the host (at {} ms, host {} ms)", pos.as_millis(), target.as_millis());
    }
    // A seek ends a crossfade: until ours is over, only a host that went elsewhere in
    // the song is followed. `guest_follow` lines up once it's done.
    let fading = app.jam.fading.is_some_and(|until| Instant::now() < until);
    let (seek, next_pending) = resolve_sync_seek(effective_mode, app.jam.latency_sync_pending, live, off, fading, app.jam.latency_ms != 0);
    app.jam.latency_sync_pending = next_pending;
    if seek {
        log::info!("jam: {off:+} ms from the host, seeking");
        app.audio.send(if tick.playing { AudioCmd::SeekLive { pos: target, at: Instant::now() } } else { AudioCmd::Seek(target) });
    }
}

fn guest_follow(app: &mut App) {
    // The host's next song never started: stop waiting to fade into it.
    if app.jam.fade_wait.is_some_and(|t| t.elapsed() >= FADE_WAIT) {
        sync(app);
    }
    // Faded in: line up with the host, which a seek during the crossfade would have cut.
    if app.jam.fading.is_some_and(|until| Instant::now() >= until) {
        app.jam.fading = None;
        sync_with(app, SyncMode::Settle);
    }
    // A song we started for the room just began: learn how long that took, and
    // line up with the host.
    if let Some(t) = app.jam.load_started
        && !app.buffering
        && app.playing()
    {
        app.jam.load_started = None;
        let took = t.elapsed().as_millis() as u64;
        app.jam.load_ms = ((app.jam.load_ms + took.min(8000)) / 2).max(200);
        if !app.is_live()
            && let Some((tick, at)) = &app.jam.last
        {
            let target = guest_target(tick.position_at(*at), app.jam.latency_ms);
            let off = app.audio.status.position().as_millis() as i64 - target.as_millis() as i64;
            log::info!("jam: song started after {took} ms, {off:+} ms from the host");
        }
        sync_with(app, SyncMode::Settle);
    }
    if app.jam.latency_sync_pending
        && !app.buffering
        && app.jam.fading.is_none_or(|until| Instant::now() >= until)
    {
        sync_with(app, SyncMode::Force);
    }
}

/// Ask the host to do something (as a guest).
pub fn request(app: &mut App, cmd: Cmd) {
    if cmd.is_control() && !app.jam.control {
        app.toast(crate::tr!("jam-host-only-playback"));
        return;
    }
    if !cmd.is_control() && !app.jam.queue {
        app.toast(crate::tr!("jam-adding-off"));
        return;
    }
    if let Cmd::Add { track } | Cmd::Next { track, .. } = &cmd
        && app.explicit_hidden(track)
    {
        return;
    }
    // A song played right away doesn't wait: the cap is for songs waiting their turn.
    if !cmd.is_control()
        && !matches!(cmd, Cmd::Next { now: true, .. })
        && let Some(cap) = cap_reached(upcoming(app), &app.jam.you, app.jam.guest_waiting)
    {
        log::info!("jam: {cap} songs already waiting");
        app.toast(crate::tr!("jam-queue-limit", count = cap));
        return;
    }
    match &cmd {
        Cmd::Add { .. } => app.toast(crate::tr!("jam-added")),
        Cmd::Next { now: true, .. } => app.toast(crate::tr!("jam-playing-now")),
        Cmd::Next { .. } => app.toast(crate::tr!("jam-next")),
        _ => {}
    }
    if let Some(c) = &app.jam.conn {
        c.request(cmd);
    }
}

/// A guest's action: things that would change the room's playback go to the host
/// instead. Returns the action if it should run locally.
pub fn guest_action(app: &mut App, a: Action) -> Option<Action> {
    match a {
        Action::Play(tracks, i) | Action::PlayFound(tracks, i) | Action::PlayOffline(tracks, i) => {
            if let Some(t) = tracks.into_iter().nth(i) {
                let cmd = play_cmd(&app.jam, app.current_id(), t, false);
                request(app, cmd);
            }
        }
        Action::Open(Target::Song(t)) => {
            let cmd = play_cmd(&app.jam, app.current_id(), t, true);
            request(app, cmd);
        }
        Action::Radio(t) | Action::Mix(t, _) | Action::Enqueue(t) => request(app, Cmd::Add { track: t }),
        Action::PlayNext(t) => request(app, Cmd::Next { track: t, now: false }),
        Action::PlayCollection(..) | Action::QueueCollection(..) | Action::Shuffle(_) | Action::ShuffleWithMode(..) | Action::PlayAll(_) => app.toast(crate::tr!("jam-add-one")),
        Action::QueueJump(i) => request(app, Cmd::Jump { index: i }),
        Action::QueueRemove(_) | Action::QueueNext(_) => app.toast(crate::tr!("jam-host-only-queue")),
        Action::QueueClear => app.toast(crate::tr!("jam-host-only-queue")),
        Action::QueueMove { .. } => app.toast(crate::tr!("jam-host-only-queue")),
        Action::Seek(secs) if !app.is_live() => request(app, Cmd::Seek { pos: (secs.max(0.0) * 1000.0) as u64 }),
        Action::Seek(_) => {}
        Action::TogglePlay => request(app, Cmd::Toggle),
        a => return Some(a),
    }
    None
}

/// What a guest playing `t` asks the host for: the song playing (`current`) pauses or plays
/// on, another one starts right away if the host lets guests' songs do that, or else goes
/// in the queue. A song `card` (Home, Explore, search, Related) only ever adds, unless
/// songs play right away; then it plays as a list's row does.
fn play_cmd(jam: &Session, current: Option<&str>, t: Track, card: bool) -> Cmd {
    if card && !jam.plays_now() {
        Cmd::Add { track: t }
    } else if current == Some(t.id.as_str()) {
        Cmd::Toggle
    } else if jam.plays_now() {
        Cmd::Next { track: t, now: true }
    } else {
        Cmd::Add { track: t }
    }
}

// ------------------------------------------------------------------------ page

pub fn page(app: &mut App, ui: &mut Ui) {
    let avail = ui.available_width();
    let w = avail.min(720.0);
    ui.horizontal(|ui| {
        ui.add_space(((avail - w) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(w);
            page_title(ui, crate::tr!("nav-listen-together"));
            if app.jam.active() {
                room(app, ui);
            } else {
                lobby(app, ui);
            }
        });
    });
}

fn dim(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::regular(13.5)).color(theme::text_dim()));
}

fn lobby(app: &mut App, ui: &mut Ui) {
    dim(ui, crate::tr!("jam-intro"));
    section_label(ui, crate::tr!("jam-start"), None);
    settings_card(ui, |ui| {
        let hint = app.account_name.clone().unwrap_or_else(|| crate::tr!("jam-guest").to_owned());
        setting_row(ui, crate::tr!("jam-name"), Some(crate::tr!("jam-name-desc")), |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(200.0, 36.0), Sense::hover());
            ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08));
            let inner = rect.shrink2(vec2(12.0, 4.0));
            ui.put(
                inner,
                egui::TextEdit::singleline(&mut app.jam.name)
                    .hint_text(RichText::new(hint).color(theme::text_faint()))
                    .font(theme::regular(14.0))
                    .char_limit(32)
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(inner.width()),
            );
        });
        divider(ui);
        setting_row(ui, crate::tr!("jam-host-session"), Some(crate::tr!("jam-host-desc")), |ui| {
            if pill(ui, crate::tr!("jam-start-button"), Some(icon::USERS), true).clicked() {
                start(app);
            }
        });
    });
    section_label(ui, crate::tr!("jam-join-session"), None);
    settings_card(ui, |ui| {
        ui.add_space(12.0);
        dim(ui, crate::tr!("jam-join-desc"));
        ui.add_space(10.0);
        let mut join_now = false;
        // Button on the right edge, the field filling the rest, both one height.
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 42.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            join_now |= pill(ui, crate::tr!("jam-join-button"), None, true).clicked();
            ui.add_space(10.0);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08));
            let inner = rect.shrink2(vec2(14.0, 4.0));
            let edit = ui.put(
                inner,
                egui::TextEdit::singleline(&mut app.jam.code_input)
                    .hint_text(RichText::new("ABC234").color(theme::text_faint()))
                    .font(theme::semibold(16.0))
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(inner.width()),
            );
            if edit.changed() {
                app.jam.error = None;
            }
            join_now |= edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        });
        if join_now {
            let code = app.jam.code_input.clone();
            join(app, &code);
        }
        if let Some(e) = &app.jam.error {
            ui.add_space(8.0);
            ui.label(RichText::new(e).font(theme::regular(13.0)).color(theme::RED));
        }
        ui.add_space(14.0);
    });
}

fn room(app: &mut App, ui: &mut Ui) {
    let code = app.jam.conn.as_ref().map(|c| c.code.clone()).unwrap_or_default();
    let host = app.jam.is_host();
    let status = if !app.jam.welcomed {
        Some(crate::tr!("jam-connecting"))
    } else if app.jam.reconnecting {
        Some(crate::tr!("jam-reconnecting"))
    } else {
        None
    };
    settings_card(ui, |ui| {
        ui.add_space(16.0);
        dim(ui, if host { crate::tr!("jam-share-code") } else { crate::tr!("jam-you-joined") });
        ui.add_space(6.0);
        let spaced: String = code.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
        ui.label(RichText::new(spaced).font(theme::bold(40.0)).color(theme::text()));
        if let Some(s) = status {
            ui.horizontal(|ui| {
                super::widgets::loader(ui);
                dim(ui, s);
            });
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if pill(ui, crate::tr!("ui-copy-link"), Some(icon::LINK), true).clicked() {
                app.share_pending = Some(crate::jam::share_link(&code));
                app.toast(crate::tr!("status-link-copied"));
            }
            ui.add_space(8.0);
            if pill(ui, crate::tr!("jam-copy-code"), Some(icon::COPY), false).clicked() {
                app.share_pending = Some(code.clone());
                app.toast(crate::tr!("jam-code-copied"));
            }
        });
        ui.add_space(16.0);
    });

    section_label(ui, crate::tr!("settings-playback"), None);
    settings_card(ui, |ui| {
        if host {
            let (mut queue, mut on) = (app.jam.queue, app.jam.control);
            setting_row(ui, crate::tr!("jam-allow-add"), Some(crate::tr!("jam-allow-add-desc")), |ui| {
                if toggle(ui, &mut queue, crate::tr!("jam-allow-add")).changed() {
                    set_control(app, on, queue);
                }
            });
            if queue {
                divider(ui);
                let mut now = app.jam.play_now;
                setting_row(ui, crate::tr!("jam-allow-play-now"), Some(crate::tr!("jam-allow-play-now-desc")), |ui| {
                    if toggle(ui, &mut now, crate::tr!("jam-allow-play-now")).changed() {
                        // Goes out with the next state: the change is in its fingerprint.
                        app.jam.play_now = now;
                    }
                });
            }
            divider(ui);
            if app.jam.queue {
                guest_waiting_row(app, ui);
                divider(ui);
            }
            setting_row(ui, crate::tr!("jam-allow-control"), Some(crate::tr!("jam-allow-control-desc")), |ui| {
                if toggle(ui, &mut on, crate::tr!("jam-allow-control")).changed() {
                    set_control(app, on, queue);
                }
            });
        } else {
            let desc = match (app.jam.queue, app.jam.control) {
                (true, true) => crate::tr!("jam-guest-can-do-both"),
                (true, false) => crate::tr!("jam-guest-can-add"),
                (false, true) => crate::tr!("jam-guest-can-control"),
                (false, false) => crate::tr!("jam-host-controls"),
            };
            setting_row(ui, crate::tr!("jam-follow-host"), Some(desc), |_| {});
            divider(ui);
            latency_row(app, ui);
        }
        divider(ui);
        let (title, desc, label) = if host {
            (crate::tr!("jam-end"), crate::tr!("jam-end-desc"), crate::tr!("jam-end-button"))
        } else {
            (crate::tr!("jam-leave"), crate::tr!("jam-leave-desc"), crate::tr!("jam-leave-button"))
        };
        setting_row(ui, title, Some(desc), |ui| {
            if pill(ui, label, Some(icon::LOG_OUT), false).clicked() {
                leave(app);
            }
        });
    });

    let n = app.jam.members.len();
    section_label(ui, crate::tr!("jam-people"), Some(&crate::tr!("jam-listening-count", count = n)));
    settings_card(ui, |ui| {
        ui.add_space(6.0);
        for m in &app.jam.members {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            let is_host = m.id == app.jam.host;
            icon_at(ui, pos2(rect.left() + 12.0, rect.center().y), if is_host { icon::CROWN } else { icon::HEADPHONES }, 17.0, if is_host { app.accent } else { theme::text_dim() });
            let you = if m.id == app.jam.you { " (you)" } else { "" };
            ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, format!("{}{you}", m.name), theme::semibold(14.5), theme::text());
            if is_host {
                ui.painter().text(pos2(rect.right() - 4.0, rect.center().y), Align2::RIGHT_CENTER, crate::tr!("jam-host"), theme::regular(12.5), theme::text_dim());
            }
        }
        ui.add_space(6.0);
    });
}

#[cfg(test)]
mod order_tests {
    use super::{Entry, GuestCap, QueueEntry, RoomState, Tick, Track, by_listener, host_state, owned_count, room_entries};

    #[test]
    fn moving_and_playing_a_duplicate_only_changes_its_own_listener_count() {
        let mut queue = super::super::queue::Queue::new(super::super::queue::Repeat::Off);
        let song = Track { id: "same-song".into(), ..Default::default() };
        queue.enqueue(song.clone());
        for (owner, name) in [("a", "Alice"), ("b", "Bob")] {
            queue.enqueue(Entry::new(song.clone(), Some(QueueEntry::new(owner.into(), Some(name.into())))));
        }
        queue.enqueue(song);
        assert!(queue.move_track(2, 1));
        assert_eq!(owned_count(&queue.entries[1..], "a"), 1);
        assert_eq!(owned_count(&queue.entries[1..], "b"), 1);
        assert!(queue.advance());
        assert_eq!(queue.current_entry().and_then(|e| e.jam.as_ref()).unwrap().by.as_deref(), Some("Bob"));
        assert_eq!(queue.entries[2].jam.as_ref().unwrap().by.as_deref(), Some("Alice"));
        assert_eq!(owned_count(&queue.entries[2..], "a"), 1);
        assert_eq!(owned_count(&queue.entries[2..], "b"), 0);
        assert!(queue.entries[3].jam.is_none());
    }

    #[test]
    fn room_state_keeps_each_occurrence_and_reads_legacy_hosts() {
        let song = Track { id: "dQw4w9WgXcQ".into(), ..Default::default() };
        let a = QueueEntry::new("a".into(), Some("Alice".into()));
        let b = QueueEntry::new("b".into(), Some("Bob".into()));
        let entries = [
            Entry::new(song.clone(), Some(a.clone())),
            Entry::from(song.clone()),
            Entry::new(song.clone(), Some(b.clone())),
        ];
        let tick = Tick { vid: song.id.clone(), pos: 0, playing: true };
        let state = host_state(&entries, 0, &tick, GuestCap::default(), false);
        assert_eq!(state.queue, vec![song; 3]);
        let wire = serde_json::to_vec(&state).unwrap();
        let queue = room_entries(serde_json::from_slice(&wire).unwrap());
        assert_eq!(queue[0].jam.as_deref(), Some(&a));
        assert!(queue[1].jam.is_none());
        assert_eq!(queue[2].jam.as_deref(), Some(&b));
        assert_ne!(a.id, b.id);

        let legacy = RoomState { entries: vec![], ..state };
        let wire = serde_json::to_vec(&legacy).unwrap();
        let queue = room_entries(serde_json::from_slice(&wire).unwrap());
        assert!(queue.iter().all(|e| e.jam.as_ref().is_some_and(|j| j.owner == "b" && j.by.as_deref() == Some("Bob"))));
    }

    /// The owners in By listener's order.
    fn turns<'a>(owners: &[Option<&'a str>], listeners: &[&str], after: Option<&str>) -> Vec<Option<&'a str>> {
        by_listener(owners, listeners, after).into_iter().map(|i| owners[i]).collect()
    }

    #[test]
    fn listeners_take_turns_and_those_out_of_songs_are_skipped() {
        let (a, b, c) = (Some("a"), Some("b"), Some("c"));
        assert_eq!(turns(&[a, a, a, b, c, c], &["a", "b", "c"], None), [a, b, c, a, c, a]);
        // Each one's songs stay in their order.
        assert_eq!(by_listener(&[a, a, b, a], &["a", "b"], None), [0, 2, 1, 3]);
    }

    #[test]
    fn turns_start_after_whoever_added_the_song_playing() {
        let (a, b, c) = (Some("a"), Some("b"), Some("c"));
        assert_eq!(turns(&[a, b, c], &["a", "b", "c"], Some("a")), [b, c, a]);
        // Also when they have nothing waiting.
        assert_eq!(turns(&[a, c], &["a", "b", "c"], Some("b")), [c, a]);
        // Someone who left, with nothing waiting: from the one after them.
        assert_eq!(turns(&[b, a], &["a", "b"], Some("x")), [a, b]);
        let y = Some("y");
        assert_eq!(turns(&[y, a, b], &["a", "b"], Some("x")), [y, a, b]);
    }

    #[test]
    fn songs_no_one_added_go_after_in_their_order() {
        let (a, b) = (Some("a"), Some("b"));
        assert_eq!(by_listener(&[None, a, None, a, b, None], &["a", "b"], None), [1, 4, 3, 0, 2, 5]);
        assert_eq!(by_listener(&[None, None], &["a"], None), [0, 1]);
        assert!(by_listener(&[], &["a"], None).is_empty());
    }

    #[test]
    fn someone_who_left_keeps_a_turn_after_those_here() {
        let (a, b, gone) = (Some("a"), Some("b"), Some("gone"));
        assert_eq!(turns(&[gone, gone, a, b], &["a", "b"], None), [a, b, gone, gone]);
        // Those who left go by ID, however their songs are placed now.
        let (x, y) = (Some("x"), Some("y"));
        assert_eq!(turns(&[y, x, a], &["a", "b"], None), [a, x, y]);
        assert_eq!(turns(&[x, y, a], &["a", "b"], None), [a, x, y]);
        assert_eq!(turns(&[y, a, x], &["a", "b"], Some("x")), [y, a, x]);
    }
}

#[cfg(test)]
mod cap_tests {
    use super::{Entry, GuestCap, QueueEntry, RoomState, Tick, Track, cap_reached, host_state};

    fn read(extra: &str) -> RoomState {
        serde_json::from_str(&format!(r#"{{"queue":[],"index":0,"vid":"","pos":0,"playing":false{extra}}}"#)).unwrap()
    }

    #[test]
    fn the_cap_reads_as_five_from_older_hosts_and_null_as_unlimited() {
        assert_eq!(read("").guest_waiting, GuestCap::songs(5));
        assert_eq!(read(r#","guest_waiting":null"#).guest_waiting, GuestCap::UNLIMITED);
        assert_eq!(read(r#","guest_waiting":20"#).guest_waiting, GuestCap::songs(20));
    }

    #[test]
    fn the_hosts_cap_reaches_guests_including_unlimited() {
        let tick = Tick { vid: "dQw4w9WgXcQ".into(), pos: 0, playing: true };
        for cap in [GuestCap::songs(5), GuestCap::songs(20), GuestCap::UNLIMITED] {
            let wire = serde_json::to_string(&host_state(&[], 0, &tick, cap, false)).unwrap();
            assert_eq!(serde_json::from_str::<RoomState>(&wire).unwrap().guest_waiting, cap, "{wire}");
        }
    }

    /// Upcoming songs: `n` that `guest` added, one someone else added, one nobody added.
    fn queued(n: usize) -> Vec<Entry> {
        let song = Track { id: "dQw4w9WgXcQ".into(), ..Default::default() };
        let added = |owner: &str| Entry::new(song.clone(), Some(QueueEntry::new(owner.into(), None)));
        std::iter::repeat_with(|| added("guest")).take(n).chain([added("other"), Entry::from(song.clone())]).collect()
    }

    #[test]
    fn a_guest_adds_until_their_waiting_songs_reach_the_hosts_cap() {
        let five = GuestCap::songs(5);
        let ten = GuestCap::songs(10);
        assert_eq!(cap_reached(&queued(4), "guest", five), None);
        assert_eq!(cap_reached(&queued(5), "guest", five), Some(5));
        assert_eq!(cap_reached(&queued(5), "guest", ten), None);
        assert_eq!(cap_reached(&queued(9), "guest", ten), None);
        assert_eq!(cap_reached(&queued(10), "guest", ten), Some(10));
        // Only their own songs count.
        assert_eq!(cap_reached(&queued(5), "other", five), None);
    }

    #[test]
    fn unlimited_never_refuses_and_a_lower_cap_waits_for_songs_to_play() {
        assert_eq!(cap_reached(&queued(100), "guest", GuestCap::UNLIMITED), None);
        // The cap went from 20 to 5 with 12 waiting: no more until they're under 5.
        assert_eq!(cap_reached(&queued(12), "guest", GuestCap::songs(5)), Some(5));
    }
}

#[cfg(test)]
mod fade_tests {
    use std::time::Duration;

    #[test]
    fn a_guest_fades_out_of_an_ending_song_but_not_a_skipped_one() {
        let left = |s| Some(Duration::from_secs(s));
        assert!(super::fades_in(left(5), false));
        assert!(super::fades_in(left(12), false));
        assert!(!super::fades_in(left(90), false));
        assert!(!super::fades_in(None, false));
        assert!(super::fades_in(left(90), true));
    }
}

#[cfg(test)]
mod jump_tests {
    #[test]
    fn a_jump_lands_in_the_queue_or_nowhere() {
        assert_eq!(super::jump_target(3, 2, 10), Some(5));
        assert_eq!(super::jump_target(3, 7, 10), None);
        assert_eq!(super::jump_target(3, usize::MAX, 10), None);
    }
}

#[cfg(test)]
mod leave_tests {
    use super::*;
    use serde_json::{Value, json};

    fn connected(created: bool, welcomed: bool, host: &str) -> (Session, impl FnMut() -> Vec<Value>) {
        let (conn, commands) = Jam::test_connection();
        (Session { conn: Some(conn), created, welcomed, you: "me".into(), host: host.into(), ..Default::default() }, commands)
    }

    #[test]
    fn a_host_ends_the_room_before_leaving_including_after_promotion() {
        for created in [false, true] {
            let (mut session, mut commands) = connected(created, true, "me");
            session.leave();
            let commands = commands();
            assert!(!session.active());
            assert_eq!(commands.first(), Some(&json!({ "t": "end" })));
            assert!(commands.len() > 1);
            assert!(commands[1..].iter().all(|m| m == &json!({ "t": "bye" })));
        }
    }

    #[test]
    fn a_guest_only_leaves_even_if_they_originally_created_the_room() {
        for created in [false, true] {
            let (mut session, mut commands) = connected(created, true, "other");
            session.leave();
            let commands = commands();
            assert!(!session.active());
            assert!(!commands.is_empty());
            assert!(commands.iter().all(|m| m == &json!({ "t": "bye" })));
        }
    }

    #[test]
    fn leaving_before_welcome_uses_the_created_role() {
        for created in [false, true] {
            let (mut session, mut commands) = connected(created, false, "");
            session.leave();
            let commands = commands();
            assert_eq!(commands.iter().any(|m| m["t"] == "end"), created);
            assert_eq!(commands.last(), Some(&json!({ "t": "bye" })));
        }
    }

    #[test]
    fn leaving_an_inactive_session_does_not_send_more_commands() {
        let (mut session, mut commands) = connected(true, true, "me");
        session.leave();
        assert!(!commands().is_empty());
        session.leave();
        assert!(commands().is_empty());
        Session::default().leave();
    }

    #[test]
    fn dropping_a_connection_does_not_end_the_room() {
        let (session, mut commands) = connected(true, true, "me");
        drop(session);
        assert_eq!(commands(), vec![json!({ "t": "bye" })]);
    }
}

#[cfg(test)]
mod play_now_tests {
    use super::*;

    fn song(id: &str) -> Track {
        Track { id: id.into(), ..Default::default() }
    }

    /// The host ("host"), with guests let to add songs or not, and to play them right away or not.
    fn session(queue: bool, play_now: bool) -> Session {
        Session { you: "host".into(), queue, play_now, ..Default::default() }
    }

    fn plays_now(cmd: &Cmd, id: &str) -> bool {
        matches!(cmd, Cmd::Next { track, now: true } if track.id == id)
    }

    fn adds(cmd: &Cmd, id: &str) -> bool {
        matches!(cmd, Cmd::Add { track } if track.id == id)
    }

    #[test]
    fn a_guests_song_card_plays_right_away_only_while_the_host_lets_it() {
        let on = session(true, true);
        assert!(plays_now(&play_cmd(&on, Some("other"), song("new"), true), "new"));
        assert!(plays_now(&play_cmd(&on, None, song("new"), true), "new"));
        assert!(matches!(play_cmd(&on, Some("new"), song("new"), true), Cmd::Toggle));
        // Not allowed, or no adding at all (the host's app sends play_now then, but no guest
        // song plays right away): a card adds, as before, even the song playing.
        for off in [session(true, false), session(false, true)] {
            assert!(adds(&play_cmd(&off, Some("other"), song("new"), true), "new"));
            assert!(adds(&play_cmd(&off, Some("new"), song("new"), true), "new"));
        }
    }

    #[test]
    fn a_guest_playing_a_lists_song_starts_it_or_adds_it() {
        let on = session(true, true);
        assert!(plays_now(&play_cmd(&on, Some("other"), song("new"), false), "new"));
        assert!(matches!(play_cmd(&on, Some("new"), song("new"), false), Cmd::Toggle));
        for off in [session(true, false), session(false, true)] {
            assert!(adds(&play_cmd(&off, Some("other"), song("new"), false), "new"));
            assert!(matches!(play_cmd(&off, Some("new"), song("new"), false), Cmd::Toggle));
        }
    }

    /// `n` songs guest "g" has waiting.
    fn waiting(n: usize) -> Vec<Entry> {
        (0..n).map(|_| Entry::new(song("dQw4w9WgXcQ"), Some(QueueEntry::new("g".into(), None)))).collect()
    }

    #[test]
    fn the_host_plays_a_guests_song_right_away_only_while_it_lets_them() {
        let next = |now| Cmd::Next { track: song("new"), now };
        assert_eq!(host_takes(&session(true, true), "g", &next(true), &[]), Some(true));
        // Off: it waits next in line instead.
        assert_eq!(host_takes(&session(true, false), "g", &next(true), &[]), Some(false));
        // Play next stays Play next.
        assert_eq!(host_takes(&session(true, true), "g", &next(false), &[]), Some(false));
        // No adding: nothing a guest sends goes in, now or not.
        for now in [true, false] {
            assert_eq!(host_takes(&session(false, true), "g", &next(now), &[]), None);
            assert_eq!(host_takes(&session(false, false), "g", &next(now), &[]), None);
        }
        assert_eq!(host_takes(&session(false, true), "g", &Cmd::Add { track: song("new") }, &[]), None);
        // The host's own songs always go in.
        assert_eq!(host_takes(&session(false, false), "host", &next(false), &waiting(9)), Some(false));
    }

    #[test]
    fn a_song_played_right_away_is_not_held_by_the_waiting_cap() {
        let full = waiting(5);
        let mut on = session(true, true);
        on.guest_waiting = GuestCap::songs(5);
        assert_eq!(host_takes(&on, "g", &Cmd::Next { track: song("new"), now: true }, &full), Some(true));
        assert_eq!(host_takes(&on, "g", &Cmd::Next { track: song("new"), now: false }, &full), None);
        assert_eq!(host_takes(&on, "g", &Cmd::Add { track: song("new") }, &full), None);
        // Not allowed: it would wait, so the cap holds it.
        let mut off = session(true, false);
        off.guest_waiting = GuestCap::songs(5);
        assert_eq!(host_takes(&off, "g", &Cmd::Next { track: song("new"), now: true }, &full), None);
        assert_eq!(host_takes(&off, "g", &Cmd::Next { track: song("new"), now: true }, &waiting(4)), Some(false));
    }

    fn queue_of(ids: &[&str], index: Option<usize>) -> Queue {
        let mut q = Queue::new(super::super::queue::Repeat::Off);
        q.entries = ids.iter().map(|id| Entry::from(song(id))).collect();
        q.index = index;
        q
    }

    fn ids(q: &Queue) -> Vec<&str> {
        q.entries.iter().map(|e| e.track.id.as_str()).collect()
    }

    #[test]
    fn a_song_played_right_away_keeps_an_earlier_play_next_next_in_by_listener() {
        let mut s = Session { order: Order::ByListener, ..session(true, true) };
        s.members = ["a", "b"].map(|id| Member { id: id.into(), name: id.into() }).to_vec();
        let guest = |id: &str, owner: &str| Entry::new(song(id), Some(QueueEntry::new(owner.into(), None)));
        let mut q = queue_of(&["cur"], Some(0));
        // Guest a's Play next, then guest b's song after it.
        let reserved = guest("reserved", "a");
        reserve_next(&mut s, reserved.jam_id().unwrap(), false);
        q.entries.extend([reserved, guest("other", "b")]);
        // Guest a plays a song right away: By listener would give b the next turn.
        let now = guest("now", "a");
        reserve_next(&mut s, now.jam_id().unwrap(), true);
        assert!(place_next(&mut q, now, true));
        reorder_queue(&mut s, &mut q);
        assert_eq!(ids(&q), ["cur", "now", "reserved", "other"]);
        assert_eq!(q.index, Some(1));
    }

    #[test]
    fn a_song_played_right_away_starts_and_the_one_it_cut_off_is_behind_it() {
        let mut q = queue_of(&["a", "b", "c"], Some(1));
        assert!(place_next(&mut q, Entry::from(song("new")), true));
        assert_eq!(ids(&q), ["a", "b", "new", "c"]);
        assert_eq!(q.index, Some(2));
        // Play next: after the one playing, which plays on.
        let mut q = queue_of(&["a", "b", "c"], Some(1));
        assert!(!place_next(&mut q, Entry::from(song("new")), false));
        assert_eq!(ids(&q), ["a", "b", "new", "c"]);
        assert_eq!(q.index, Some(1));
        // Nothing playing: it starts either way.
        for now in [true, false] {
            let mut q = queue_of(&[], None);
            assert!(place_next(&mut q, Entry::from(song("new")), now));
            assert_eq!(q.index, Some(0));
        }
    }

    #[test]
    fn play_now_goes_out_with_the_room_state_and_older_hosts_read_as_off() {
        let tick = Tick { vid: "dQw4w9WgXcQ".into(), pos: 0, playing: true };
        let entries = [Entry::from(song("dQw4w9WgXcQ"))];
        for on in [true, false] {
            let wire = serde_json::to_string(&host_state(&entries, 0, &tick, GuestCap::default(), on)).unwrap();
            assert_eq!(wire.contains("play_now"), on, "{wire}");
            assert_eq!(serde_json::from_str::<RoomState>(&wire).unwrap().play_now, on, "{wire}");
        }
        let older = r#"{"queue":[],"index":0,"vid":"","pos":0,"playing":false}"#;
        assert!(!serde_json::from_str::<RoomState>(older).unwrap().play_now);
    }

    #[test]
    fn turning_adding_off_turns_playing_right_away_off_too() {
        let (conn, mut sent) = Jam::test_connection();
        let mut s = Session { conn: Some(conn), ..session(true, true) };
        assert!(s.plays_now());
        s.allow(true, false);
        assert!(!s.play_now && !s.plays_now());
        assert!(!sent().is_empty());
        // Adding back on: playing right away waits for the host to turn it on again.
        s.allow(true, true);
        assert!(!s.plays_now());
        // Control alone leaves it as it was.
        s.play_now = true;
        s.allow(false, true);
        assert!(s.plays_now());
    }

    #[test]
    fn a_guest_reads_play_now_only_while_adding_is_on() {
        let mut guest = session(false, false);
        guest.you = "g".into();
        // The state says on, but the host has since turned adding off.
        guest.play_now = true;
        assert!(!guest.plays_now());
        assert!(adds(&play_cmd(&guest, Some("other"), song("new"), false), "new"));
    }

    #[test]
    fn live_streams_skip_jam_position_ticks_and_drift_seeks() {
        assert!(!sends_position_ticks(true, false));
        assert!(!sends_position_ticks(false, true));
        assert!(!sends_position_ticks(true, true));
        assert!(sends_position_ticks(false, false));
        assert!(!guest_needs_seek(true, 60_000, false));
        assert!(!guest_needs_seek(true, -60_000, true));
        assert!(!guest_needs_seek(false, 200, false));
        assert!(guest_needs_seek(false, 500, false));
        assert!(!guest_needs_seek(false, 500, true));
        assert!(guest_needs_seek(false, 4_000, true));
    }

    #[test]
    fn offset_settle_seeks_at_forty_ms_while_normal_sync_keeps_350_ms() {
        use std::time::Duration;
        use super::{MAX_DRIFT, OFFSET_SETTLE_DRIFT, guest_needs_seek, guest_needs_seek_with_offset};

        assert_eq!(OFFSET_SETTLE_DRIFT, Duration::from_millis(40));
        assert_eq!(MAX_DRIFT, Duration::from_millis(350));
        // With an offset, settling after a song starts or crossfade ends lines up
        // within 40 ms instead of waiting for the normal 350 ms drift.
        assert!(guest_needs_seek_with_offset(false, 41, false, true));
        assert!(guest_needs_seek_with_offset(false, -41, false, true));
        assert!(!guest_needs_seek_with_offset(false, 40, false, true));
        assert!(!guest_needs_seek(false, 41, false));
        assert!(guest_needs_seek(false, 351, false));
        // Without an offset, settling keeps the normal threshold.
        assert!(!guest_needs_seek_with_offset(false, 41, false, false));
        assert!(guest_needs_seek_with_offset(false, 351, false, false));
        // Live streams and crossfades keep their safeguards.
        assert!(!guest_needs_seek_with_offset(true, 60_000, false, true));
        assert!(!guest_needs_seek_with_offset(false, 41, true, true));
        assert!(!guest_needs_seek_with_offset(false, 500, true, true));
        assert!(guest_needs_seek_with_offset(false, 3_001, true, true));
    }

    #[test]
    fn latency_offset_shifts_guest_target_and_clamps() {
        use std::time::Duration;
        use super::{LATENCY_MAX_MS, clamp_latency_ms, guest_target};

        let host = Duration::from_millis(10_000);
        assert_eq!(guest_target(host, 0), host);
        assert_eq!(guest_target(host, 150), Duration::from_millis(10_150));
        assert_eq!(guest_target(host, -200), Duration::from_millis(9_800));
        // Clamps to [-LATENCY_MAX_MS, LATENCY_MAX_MS].
        assert_eq!(clamp_latency_ms(999), LATENCY_MAX_MS);
        assert_eq!(clamp_latency_ms(-999), -LATENCY_MAX_MS);
        assert_eq!(guest_target(host, 999), Duration::from_millis(10_000 + LATENCY_MAX_MS as u64));
        // Never underflows at the start of a song.
        assert_eq!(guest_target(Duration::from_millis(50), -200), Duration::ZERO);
    }

    #[test]
    fn pending_force_sync_waits_out_crossfade_and_live_clears_it() {
        use super::{SyncMode, resolve_sync_seek};

        // Reset during a crossfade stays pending and does not seek until it ends,
        // unless the host jumped far enough to override the crossfade.
        assert_eq!(resolve_sync_seek(SyncMode::Force, false, false, 500, true, false), (false, true));
        assert_eq!(resolve_sync_seek(SyncMode::Normal, true, false, 4_000, true, true), (true, false));
        // Force on a live stream does not seek and clears pending.
        assert_eq!(resolve_sync_seek(SyncMode::Force, true, true, 60_000, false, true), (false, false));
        // Normal/Settle with pending promoted to a forced seek once not fading.
        assert_eq!(resolve_sync_seek(SyncMode::Normal, true, false, 0, false, false), (true, false));
        assert_eq!(resolve_sync_seek(SyncMode::Settle, true, false, 0, false, true), (true, false));
        // Normal/Settle without pending keep their existing thresholds.
        assert_eq!(resolve_sync_seek(SyncMode::Normal, false, false, 200, false, false), (false, false));
        assert_eq!(resolve_sync_seek(SyncMode::Normal, false, false, 500, false, false), (true, false));
        assert_eq!(resolve_sync_seek(SyncMode::Settle, false, false, 41, false, true), (true, false));
        assert_eq!(resolve_sync_seek(SyncMode::Settle, false, false, 40, false, true), (false, false));
        assert_eq!(resolve_sync_seek(SyncMode::Settle, false, false, 41, false, false), (false, false));
    }

    #[test]
    fn a_guest_starts_the_song_again_only_while_the_host_is_still_on_it() {
        use std::time::Duration;
        use super::guest_restart;

        let end = Duration::from_secs(200);
        let ahead = Duration::from_millis(800);
        // Our copy played out while the host is still on the song (repeating it keeps
        // the same ID): start it again where the host is.
        assert!(guest_restart(true, true, Duration::from_secs(150), end, ahead));
        assert!(guest_restart(true, true, Duration::from_secs(199), end, ahead));
        // At or past the end the host is finishing or repeating it: wait for its next
        // tick rather than start the song over and over.
        assert!(!guest_restart(true, true, Duration::from_secs(200), end, ahead));
        assert!(!guest_restart(true, true, Duration::from_secs(210), end, ahead));
        // Within the open-ahead of the end, the start would land past it.
        assert!(!guest_restart(true, true, Duration::from_millis(199_500), end, ahead));
        // Only a copy that finished, and only while the host plays.
        assert!(!guest_restart(false, true, Duration::from_secs(150), end, ahead));
        assert!(!guest_restart(true, false, Duration::from_secs(150), end, ahead));
    }
}
