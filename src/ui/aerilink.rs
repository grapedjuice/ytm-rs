//! Aeri Link's side of the app (`crate::aerilink` has the connection): what a paired phone is
//! told, what its commands do, moving the music between the two (`there.rs` and `place.rs` have
//! what's on the phone), what's kept the same on both, and its part of Settings › Connections.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, TryRecvError, bounded};
use egui::Ui;
use serde_json::{Map, Value, json};

use crate::aerilink::{Ask, BACKLOG, Cmd, CodeNow, Effects, Event, Give, Item, Kind, LARGE, Ledger, Link, Marks, NAMED, ORDER, Since, State, There, When, can_share, hash, play_id, saved_sources, thousandths, valid_artist};
use crate::audio::Normalize;
use crate::model::Track;
use crate::remote::RepeatMode;
use crate::sources::{AddError, UserSource, shown};

use super::hidden::Hidden;
use super::lyrics_ask::STALLED;
use super::pages::{divider, setting_row, setting_row_buttons, settings_section, toggle};
use super::queue::Entry;
use super::responses::remote_move;
use super::song_sound::{Eq, Tempo};
use super::widgets::pill;
use super::{Action, App, Dialog, Repeat};

mod place;
mod there;

/// How long a change made here rests before it's looked at: a slider may still be moving.
const REST: Duration = Duration::from_millis(1500);
/// How often all that's kept the same is looked at, whether or not `Seen` told of a change.
/// The first look is as soon as there's a phone.
const LOOK_EVERY: Duration = Duration::from_secs(5 * 60);
/// How long the app waits as it closes for its settings to be on the disk.
const SAVED_IN: Duration = Duration::from_secs(1);
/// And for what still goes to the credential store.
const STORED_IN: Duration = Duration::from_secs(5);
/// How much of the queue a phone is told: this many songs before the current one, and after.
const BEFORE: usize = 50;
const AFTER: usize = 500;
/// How long a command has to show in the player before a phone is told how things are.
const SETTLE: Duration = Duration::from_millis(400);
/// This far (ms) from where playing on would have brought it, the position was moved.
const MOVED: u64 = 1000;
/// The most sources there can be with a phone's among them.
const SOURCES: usize = 50;
/// How much of a message the items in it may take (bytes): the rest is for what's around them.
const ITEMS: usize = LARGE - 64 * 1024;

/// A connected phone.
struct Phone {
    serial: u64,
    /// The phone's own, the same at each connection.
    id: String,
    name: String,
    /// What's kept the same with it, and what of that it hasn't been told of yet.
    kinds: Vec<Kind>,
    untold: Vec<Kind>,
    since: Since,
    /// The number of its last command.
    done: u64,
    /// It counts by the speed it's told: an older one always counts as at 1x.
    speed: bool,
    /// It can be asked to take over what plays.
    comes: bool,
    /// It says what it plays, and is controlled from here while the music is there.
    control: bool,
    /// What it last said it plays, and when.
    last: Option<(There, Instant)>,
    /// Since when it has been sounding, by that.
    sounding: there::Sounding,
    /// The number of the last thing asked of it.
    asked: u64,
}

/// The number for the next thing asked of the phone at `serial`, if it's connected.
fn next_number(connected: &mut [Phone], serial: u64) -> Option<u64> {
    let p = connected.iter_mut().find(|p| p.serial == serial)?;
    p.asked += 1;
    Some(p.asked)
}

/// Whether a phone is where the music plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PhoneIs {
    NotIt,
    /// It was asked to take over, and doesn't play yet.
    Coming,
    Place,
    /// It's the place, but its connection is lost for the moment.
    Reconnecting,
}

/// A paired phone, for "Play on".
pub(super) struct PhonePlace {
    pub(super) name: String,
    pub(super) here: bool,
    /// Its connection, if it can be picked now: what plays moves there, or with nothing here,
    /// what it plays is shown.
    pub(super) to: Option<u64>,
    pub(super) is: PhoneIs,
}

/// What the phones were told is playing, but for the position, and where it was when.
struct Told {
    body: Map<String, Value>,
    pos: u64,
    at: Instant,
}

impl Told {
    /// Whether it still holds, with the song now at `pos`, which it got to at `since`
    /// (`None`: it stands still), as the phones count on from what they were told, at `speed`.
    fn holds(&self, body: &Map<String, Value>, pos: u64, since: Option<Instant>, speed: f64) -> bool {
        let on = since.map_or(0.0, |since| since.saturating_duration_since(self.at).as_secs_f64() * 1000.0 * speed);
        self.body == *body && (self.pos + on as u64).abs_diff(pos) < MOVED
    }
}

/// Where the playing song got to last, and when.
#[derive(Default)]
struct Got(Option<(u64, Instant)>);

impl Got {
    /// Since when it's at `pos`. `None`: it isn't heard, as it isn't `playing`, or its
    /// download fell behind.
    fn to(&mut self, pos: u64, playing: bool, now: Instant) -> Option<Instant> {
        let since = self.0.filter(|(was, _)| *was == pos).map_or(now, |(_, since)| since);
        self.0 = playing.then_some((pos, since));
        (playing && now.duration_since(since) < STALLED).then_some(since)
    }
}

/// A command's effect that the player may not show yet: whether it plays, or where.
struct Settling {
    playing: Option<bool>,
    pos: Option<Duration>,
    until: Instant,
}

/// Sources a phone sent, once they've been asked.
struct Answered {
    /// The phone's name, and since when they're shared with it.
    from: String,
    since: u64,
    /// Each with its id, when it changed, and how asking it went.
    sources: Vec<(String, When, Result<UserSource, AddError>)>,
    order: Option<Order>,
}

/// The order of a phone's sources, by their ids, and when it changed.
struct Order {
    ids: Vec<String>,
    at: When,
}

/// When the sources here changed, as saved: read once there's a phone they're shared with.
#[derive(Default)]
enum SourceTimes {
    #[default]
    Unread,
    Reading(Receiver<Option<Marks>>),
    Read,
}

/// The plays in the history, each as it goes to a phone, with its hash: what there is to keep
/// the same. Reading a long history takes a moment, so it's kept between looks, and read on a
/// thread of its own when it's out of date.
struct PlaysHere {
    items: Arc<BTreeMap<String, Value>>,
    hashes: BTreeMap<String, String>,
    /// Which change of the history they're as of.
    changes: u64,
}

/// How long to wait before reading the history again while it is still being updated to the
/// current schema by its writer.
const PLAYS_RETRY: Duration = Duration::from_millis(500);

#[derive(Default)]
enum PlaysRead {
    #[default]
    Unread,
    Reading(Receiver<Result<PlaysHere, ReadFailed>>),
    /// The history is still being updated to the current schema: read again after a moment.
    Pending(Instant),
    Ready(PlaysHere),
    /// The history can't be read, so its plays are left out of it all until the next start.
    Lost,
}

/// What's kept the same as it was a frame ago, as far as a change of it is seen at no cost.
#[derive(Clone)]
struct Seen {
    sound: (Eq, bool, Normalize),
    /// Held on to, so whoever changes it makes a new one.
    hidden: Arc<Hidden>,
    sources: u64,
    /// Which change of the history's plays it is.
    plays: u64,
    settings: Settings,
}

/// The settings that are kept the same: the switches by the names they're saved under, and how
/// many seconds a crossfade takes.
type Settings = ([(&'static str, bool); 12], u32);

impl Seen {
    /// The kinds that may have changed since `before`.
    fn changed(&self, before: &Seen) -> impl Iterator<Item = Kind> {
        let changed = [
            (Kind::Sound, self.sound != before.sound),
            (Kind::Hidden, !Arc::ptr_eq(&self.hidden, &before.hidden)),
            (Kind::Sources, self.sources != before.sources),
            (Kind::Plays, self.plays != before.plays),
            (Kind::Settings, self.settings != before.settings),
        ];
        changed.into_iter().filter_map(|(kind, changed)| changed.then_some(kind))
    }
}

#[derive(Default)]
pub(super) struct Phones {
    link: Link,
    ledger: Option<Ledger>,
    connected: Vec<Phone>,
    told: Option<Told>,
    got: Got,
    /// A command was done since: they're told again, even if nothing changed.
    due: bool,
    settling: Option<Settling>,
    place: there::Where,
    /// What was last put in the app for the phone that plays.
    put: place::Put,
    /// The volume Mute goes back to on this computer, while a phone plays.
    unmute_kept: Option<Option<f32>>,
    looked: Option<Instant>,
    seen: Option<Seen>,
    /// The kinds that changed here and weren't looked at yet: when (ms since 1970), and since then.
    changed: BTreeMap<Kind, (u64, Instant)>,
    /// The number the settings hold of the last `link.json` (see `Ledger::hold`).
    stamp: u64,
    answered: Arc<Mutex<Vec<Answered>>>,
    source_times: SourceTimes,
    /// The plays in the history, as they're kept the same with a phone.
    plays: PlaysRead,
    /// What phones said about their sources before this computer's own were read.
    held: Vec<Event>,
    /// This computer's own couldn't be read, so they're left out of it all for now.
    sources_lost: bool,
}

impl Phones {
    /// `stamp`: the number in the saved settings.
    pub(super) fn new(stamp: u64) -> Self {
        Self { stamp, ..Self::default() }
    }

    /// The app closes, and its settings are being saved. It's gone from the network, and when
    /// each thing here last changed is kept, once those are on the disk.
    pub(super) fn quit(&mut self, data_dir: &Path) {
        self.link.quit();
        let Some(ledger) = &mut self.ledger else { return };
        let until = Instant::now() + SAVED_IN;
        while let Some(wait) = ledger.settle(data_dir).filter(|_| Instant::now() < until) {
            std::thread::sleep(wait.min(Duration::from_millis(50)));
        }
        crate::aerilink::saved(STORED_IN);
    }

    /// One of them plays the music (`App::phone_plays`).
    pub(super) fn on(&self) -> bool {
        self.place.away.is_some()
    }

    /// Number `n` of the phone at `serial` was done, or it was said why not: the next state says so.
    fn answered(&mut self, serial: u64, n: u64) {
        if let Some(p) = self.connected.iter_mut().find(|p| p.serial == serial) {
            p.done = p.done.max(n);
        }
        self.due = true;
    }

    /// What's to go to the phones: `body` with the song at `pos` (see `Told::holds`), unless
    /// they know.
    fn news(&mut self, body: Map<String, Value>, pos: u64, since: Option<Instant>, counted: f64) -> Option<State> {
        if !self.due && self.told.as_ref().is_some_and(|t| t.holds(&body, pos, since, counted)) {
            return None;
        }
        let mut whole = body.clone();
        whole.insert("pos".into(), pos.into());
        let handled = self.connected.iter().map(|p| (p.serial, p.done)).collect();
        self.told = Some(Told { body, pos, at: Instant::now() });
        self.due = false;
        Some(State { body: Arc::new(whole), handled })
    }

    /// The code on show in the pairing dialog; `None` once a phone has used it.
    pub(super) fn code(&self) -> Option<CodeNow> {
        self.link.code()
    }

    /// Where this computer is reached, to type on a phone that doesn't list it.
    pub(super) fn reached_at(&self) -> Vec<String> {
        self.link.reached_at()
    }

    /// The port it's reached on, for a firewall to let through.
    pub(super) fn port(&self) -> Option<u16> {
        self.link.port()
    }

    pub(super) fn new_code(&self) {
        self.link.new_code();
    }

    fn settle(&mut self, playing: Option<bool>, pos: Option<Duration>) {
        self.settling = Some(Settling { playing, pos, until: Instant::now() + SETTLE });
    }

    /// Tell the phone at `serial` when things of `kind` changed.
    fn send_times(&self, serial: u64, kind: Kind, times: &[(String, i64)]) {
        for part in times.chunks(NAMED) {
            let items: Map<String, Value> = part.iter().map(|(id, at)| (id.clone(), (*at).into())).collect();
            self.link.send(serial, &json!({ "t": "list", "kind": kind.key(), "items": items }));
        }
    }

    /// Tell the phones that `ids` changed, all but the one it came from.
    fn tell_times(&self, kind: Kind, ids: &[String], from: Option<u64>) {
        let Some(ledger) = &self.ledger else { return };
        for p in self.connected.iter().filter(|p| Some(p.serial) != from && p.kinds.contains(&kind) && !p.untold.contains(&kind)) {
            self.send_times(p.serial, kind, &ledger.times(kind, Some(ids), p.since.of(kind)));
        }
    }

    /// Since when `kind` is kept the same with the phone at `serial`.
    fn since(&self, serial: u64, kind: Kind) -> u64 {
        self.connected.iter().find(|p| p.serial == serial).map_or(0, |p| p.since.of(kind))
    }

    /// When things here changed is only kept for as long as there's a phone they're the same with.
    fn forget_times(&mut self, data_dir: &Path) {
        let Some(ledger) = &mut self.ledger else { return };
        if !self.link.has_phones() {
            ledger.forget(data_dir);
            self.looked = None;
            self.changed.clear();
            // Its connection ended with it. Nothing more is looked at for it.
            self.connected.clear();
            // Nothing's left to read, and what's being read now is of no use either.
            self.source_times = SourceTimes::Read;
        } else {
            if !self.link.shares_sources() {
                ledger.forget_sources(data_dir);
                // Nothing's left to read, and what's being read now is of no use either.
                self.source_times = SourceTimes::Read;
            }
            if !self.link.shares_plays() {
                ledger.forget_plays(data_dir);
            }
        }
    }
}

/// Whether the sources here aren't what was saved: that couldn't be read (`lost`), or there's
/// nothing saved where there were some at the last look (`had`).
fn sources_lost(lost: bool, as_saved: bool, had: bool) -> bool {
    lost || (!as_saved && had)
}

/// Dev hook: YTM_LINK_CODE=<6 digits> has Aeri Link on for this run, and pairs a phone that
/// types that code without a click here, again and again. Only in debug builds.
#[cfg(debug_assertions)]
fn fixed_code() -> Option<&'static str> {
    super::dev::dev_var("YTM_LINK_CODE").filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(not(debug_assertions))]
fn fixed_code() -> Option<&'static str> {
    None
}

/// The queue's repeat mode, as a phone names it.
pub(super) fn repeat_from(mode: RepeatMode) -> Repeat {
    match mode {
        RepeatMode::Off => Repeat::Off,
        RepeatMode::All => Repeat::All,
        RepeatMode::One => Repeat::One,
    }
}

fn repeat_name(repeat: Repeat) -> &'static str {
    match repeat {
        Repeat::Off => "off",
        Repeat::All => "all",
        Repeat::One => "one",
    }
}

fn millis(d: Duration) -> u64 {
    d.as_millis() as u64
}

/// A number that's another one whenever the queue is. A long queue's also changes now and
/// then as it plays on, since a phone only has the part around the current song.
fn queue_number(entries: &[Entry], index: Option<usize>) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    for e in entries {
        e.track.id.hash(&mut h);
    }
    if entries.len() > BEFORE + AFTER {
        (index.unwrap_or(0) / 100).hash(&mut h);
    }
    // As many bits as any JSON reader keeps.
    h.finish() >> 11
}

/// The speed and effects set here, as the phones are told. The pitch is only said to go with
/// the speed or not: how low a transpose can go hangs on that.
fn effects_body(tempo: Tempo) -> Value {
    json!({
        "speed": thousandths(tempo.speed),
        "keep_pitch": tempo.keeps_pitch(),
        "transpose": tempo.transpose,
        "bass": tempo.bass,
        "reverb": tempo.reverb,
        "room": tempo.room.key(),
    })
}

/// `now` with what a phone set.
fn with_effects(now: Tempo, set: Effects) -> Tempo {
    Tempo {
        speed: set.speed.unwrap_or(now.speed),
        transpose: set.transpose.unwrap_or(now.transpose),
        bass: set.bass.unwrap_or(now.bass),
        reverb: set.reverb.unwrap_or(now.reverb),
        room: set.room.unwrap_or(now.room),
        ..now
    }
}

/// What the phones are told while the music is on one of them.
fn nothing_plays(volume: f32) -> Map<String, Value> {
    let body = json!({
        "track": null,
        "index": 0,
        "count": 0,
        "playing": false,
        "loading": false,
        "dur": 0,
        "liked": false,
        "disliked": false,
        "repeat": "off",
        "shuffle": false,
        "volume": (f64::from(volume) * 100.0).round() / 100.0,
        "jam": null,
        "queue": 0,
    });
    if let Value::Object(body) = body { body } else { Map::new() }
}

/// The songs of `part` as a phone is sent them, up to where they'd be too much for a message.
fn songs<'a>(part: impl Iterator<Item = &'a Track>) -> Vec<Value> {
    let mut room = ITEMS;
    part.map_while(|t| {
        let song = serde_json::to_value(t).ok()?;
        room = room.checked_sub(song.to_string().len() + 1)?;
        Some(song)
    })
    .collect()
}

impl App {
    /// Every frame: Aeri Link runs while it's switched on, a code is good while it's on show,
    /// and the phones hear of what changed.
    pub(super) fn sync_phones(&mut self, ctx: &egui::Context) {
        let fixed = fixed_code();
        if !self.link_enabled && fixed.is_none() {
            if self.phones.link.is_running() {
                self.phone_left();
                self.swap_unmute(ctx);
                // Switched on again, they're still what couldn't be read. When things changed may
                // not be saved yet.
                let ledger = self.phones.ledger.take();
                self.phones = Phones { ledger, stamp: self.phones.stamp, sources_lost: self.phones.sources_lost, ..Phones::default() };
            }
            return;
        }
        // Before it starts, and at every change: with the history off, none of it is shared.
        self.phones.link.keep_plays(self.listening.on());
        if !self.phones.link.is_running() {
            let dir = self.backend.data_dir().to_owned();
            let stamp = self.phones.stamp;
            let ledger = self.phones.ledger.get_or_insert_with(|| {
                let mut ledger = Ledger::load(&dir);
                // A new one's id is kept from the start: phones know this computer by it.
                ledger.save(&dir);
                ledger.settings_had(stamp);
                ledger
            });
            let id = ledger.id.clone();
            let (wake, status) = (ctx.clone(), self.audio.status.clone());
            let position = move || status.playing.load(Ordering::Relaxed).then(|| millis(status.position()));
            self.phones.link.start(dir, id, move || wake.request_repaint(), position);
        }
        match fixed {
            #[cfg(debug_assertions)]
            Some(code) => self.phones.link.fixed_code(code),
            // The dialog was closed, or something else took its place.
            _ if !matches!(self.dialog, Some(Dialog::PairPhone)) => self.phones.link.drop_code(),
            _ => {}
        }
        self.sources_answered();
        // Without a phone there's nobody to keep things the same with: the first one starts
        // from what there is by then.
        if self.phones.link.has_phones() {
            if self.phones.looked.is_none_or(|t| t.elapsed() >= LOOK_EVERY) {
                self.phones.looked = Some(Instant::now());
                for kind in Kind::ALL {
                    self.look_for_changes(kind);
                }
            }
            // For the next look: nothing else may draw a frame until then.
            ctx.request_repaint_after(LOOK_EVERY);
            self.notice_changes();
            let rested: Vec<Kind> = self.phones.changed.iter().filter(|(_, (_, since))| since.elapsed() >= REST).map(|(kind, _)| *kind).collect();
            for kind in rested {
                self.look_for_changes(kind);
            }
            if let Some(since) = self.phones.changed.values().map(|(_, since)| *since).min() {
                ctx.request_repaint_after(REST.saturating_sub(since.elapsed()));
            }
        }
        self.tell_new_phones();
        // Nor does anything draw one when the sources or the plays have been read, which is in a moment.
        let waiting = !self.phones.held.is_empty() || self.phones.connected.iter().any(|p| p.untold.contains(&Kind::Sources) || p.untold.contains(&Kind::Plays));
        let pending = matches!(&self.phones.plays, PlaysRead::Pending(at) if Instant::now() < *at);
        if waiting && !crate::sources::loaded() {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if pending {
            // The history is still being updated: look at it again when the wait is over.
            ctx.request_repaint_after(PLAYS_RETRY);
        }
        if let Some(name) = self.phones.place.late(Instant::now()) {
            self.didnt_come(&name);
        }
        self.sync_place(ctx);
        self.tell_state(ctx);
    }

    /// The paired phones, for "Play on". None while Aeri Link is off.
    pub(super) fn phone_places(&self) -> Vec<PhonePlace> {
        // As for a phone that takes over by itself (`give_to_phone`).
        let plays = self.queue.index.is_some() && !self.jam.active();
        let place = &self.phones.place;
        let to = |serial: &u64| {
            let Some(p) = self.phones.connected.iter().find(|p| p.serial == *serial) else { return false };
            match &place.away {
                // Another one's music has to come back first.
                Some(a) => a.id == p.id,
                None => (plays && p.comes) || (!self.jam.active() && self.shows_as_it_is(p)),
            }
        };
        let is = |id: &str, here: Option<u64>| match (&place.away, &place.called) {
            (Some(a), _) if a.id == id => self.away_is(a),
            (None, Some(c)) if c.shown && here.is_some_and(|s| c.is(s)) => PhoneIs::Coming,
            _ => PhoneIs::NotIt,
        };
        let phones = self.phones.link.phones().into_iter();
        phones.map(|p| PhonePlace { is: is(&p.id, p.here), name: p.name, here: p.here.is_some(), to: p.here.filter(to) }).collect()
    }

    /// The phone the music plays on, or is on its way to. The same as `phone_places` says.
    pub(super) fn phone_place(&self) -> Option<PhonePlace> {
        // Asked for by everything that's drawn: without a look at the paired ones, mostly.
        let place = &self.phones.place;
        if place.away.is_none() && place.called.is_none() {
            return None;
        }
        self.phone_places().into_iter().find(|p| p.is != PhoneIs::NotIt)
    }

    fn away_is(&self, away: &there::Away) -> PhoneIs {
        match away.reach {
            // The music is on its way back, to the place that was picked.
            _ if away.taking.is_some() => PhoneIs::NotIt,
            there::Reach::On(_) => PhoneIs::Place,
            there::Reach::Lost { .. } => PhoneIs::Reconnecting,
        }
    }

    /// Picked, `p` is shown with what it plays, rather than given what's here (`there::as_it_is`).
    fn shows_as_it_is(&self, p: &Phone) -> bool {
        let here = if self.queue.index.is_none() {
            there::Waits::Nothing
        } else if self.resume_at.is_none() {
            there::Waits::Own
        } else if self.phones.place.left.as_ref().is_some_and(|(id, play)| *id == p.id && *play == self.generation) {
            there::Waits::Theirs
        } else if self.generation == 0 && !self.queue.has_added() && !self.play_on_its_way() {
            // No play has been numbered yet.
            there::Waits::Restored
        } else {
            there::Waits::Own
        };
        p.control && p.last.as_ref().is_some_and(|(there, _)| there::as_it_is(there, here))
    }

    /// Have the phone at `serial` take over what plays, as if it was tapped there. It plays
    /// on here until it does.
    pub(super) fn move_to_phone(&mut self, serial: u64, name: &str) {
        let Some(p) = self.phones.connected.iter().find(|p| p.serial == serial) else { return };
        let (id, control) = (p.id.clone(), p.control);
        if let Some(away) = &mut self.phones.place.away {
            // It was to come back here, and isn't after all.
            if away.id == id {
                away.taking = None;
            }
            return;
        }
        if self.shows_as_it_is(p) {
            return self.go_to_phone(serial, false);
        }
        if control && self.current().is_some_and(|t| !crate::jam::is_video_id(&t.id)) {
            return self.phone_cant(name);
        }
        if self.phones.place.call(serial, &id, name, control, Instant::now()) {
            log::info!("link: asking a phone to take over");
            self.phones.link.send(serial, &json!({ "t": "come" }));
        }
    }

    fn didnt_come(&mut self, name: &str) {
        log::info!("link: the phone didn't take over");
        self.toast(tr!("settings-link-not-moved", name = name));
    }

    /// Every frame: note what was changed here since the last one, and when.
    fn notice_changes(&mut self) {
        let now = Seen {
            sound: (self.usual_sound().eq, self.eq_no_clip, self.normalize),
            hidden: Arc::clone(&self.hiding),
            sources: crate::sources::changes(),
            plays: self.listening.changes(),
            settings: self.shared_settings(),
        };
        if let Some(before) = &self.phones.seen {
            for kind in now.changed(before) {
                self.phones.changed.insert(kind, (crate::unix_ms(), Instant::now()));
            }
        }
        self.phones.seen = Some(now);
    }

    /// The settings are about to be saved. Returns the number they're to hold, for `link.json`,
    /// which is saved after them (`save_phones`).
    pub(super) fn phones_stamp(&mut self) -> u64 {
        // The app may be closing: what was changed a moment ago can't rest first.
        if self.phones.link.is_running() && self.phones.link.has_phones() {
            self.notice_changes();
            for kind in self.phones.changed.keys().copied().collect::<Vec<_>>() {
                self.look_for_changes(kind);
            }
        }
        // Imported settings take the place of these, with a number of their own.
        if let Some(ledger) = self.phones.ledger.as_mut().filter(|_| self.imported.is_none()) {
            self.phones.stamp = ledger.hold();
        }
        self.phones.stamp
    }

    /// Every frame: when things here changed is saved, the settings with what a phone sent first.
    pub(super) fn save_phones(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.phones.ledger.as_ref().is_some_and(Ledger::unsaved)
            && self.imported.is_none()
            && let Some(storage) = frame.storage_mut()
        {
            eframe::App::save(self, storage);
            storage.flush();
        }
        if let Some(wait) = self.phones.ledger.as_mut().and_then(|l| l.settle(self.backend.data_dir())) {
            ctx.request_repaint_after(wait);
        }
    }

    /// Forget a phone. With the last one goes when each thing here changed.
    fn forget_phone(&mut self, id: &str) {
        self.phones.link.forget(id);
        self.phones.forget_times(self.backend.data_dir());
    }

    /// What the phones did and asked for since the last frame.
    pub(super) fn on_phones(&mut self) {
        // First what had to wait, so each phone's are done in the order they came.
        let mut events = std::mem::take(&mut self.phones.held);
        events.extend(self.phones.link.drain());
        for event in events {
            match event {
                Event::Paired { name } => {
                    if matches!(self.dialog, Some(Dialog::PairPhone)) {
                        self.dialog = None;
                    }
                    // Paired again, it doesn't share the sources any more until that's switched on.
                    self.phones.forget_times(self.backend.data_dir());
                    self.toast(tr!("settings-link-paired", name = name.as_str()));
                }
                Event::NotForgotten { name } => self.toast(tr!("settings-link-not-forgotten", name = name.as_str())),
                Event::Closed { serial } => self.on_closed(serial),
                // Not of one that was forgotten or replaced by now.
                Event::Open { serial, .. } | Event::Asked { serial, .. } if !self.phones.link.is_open(serial) => {}
                Event::Open { serial, id, name, kinds, since, speed, comes, control } => {
                    let place = self.phones.place.opened(&id, serial, Instant::now());
                    self.phones.connected.push(Phone { serial, id, name, untold: kinds.clone(), kinds, since, done: 0, speed, comes, control, last: None, sounding: Default::default(), asked: 0 });
                    self.phones.due = true;
                    match place {
                        true if control => self.phones.link.send(serial, &crate::aerilink::watch_message(true)),
                        // It's an older version of itself.
                        true => self.phone_left(),
                        false => {}
                    }
                }
                // The plays are read in a moment, on a thread of their own: until then what
                // says anything of them waits, so nothing looks all deleted.
                Event::Asked { serial, ask, room } if ask.kind() == Some(Kind::Plays) => match self.plays_known() {
                    Some(true) => self.on_phone(serial, ask),
                    Some(false) => {}
                    None => self.phones.held.push(Event::Asked { serial, ask, room }),
                },
                Event::Asked { serial, ask, room } if ask.kind() == Some(Kind::Sources) => match self.sources_known() {
                    Some(true) => self.on_phone(serial, ask),
                    Some(false) => {}
                    None => self.phones.held.push(Event::Asked { serial, ask, room }),
                },
                // `_room`: another may come once this one's done.
                Event::Asked { serial, ask, room: _room } => self.on_phone(serial, ask),
            }
        }
    }

    fn on_closed(&mut self, serial: u64) {
        self.phones.connected.retain(|p| p.serial != serial);
        let forgotten = self.phones.place.away.as_ref().is_some_and(|a| self.phones.link.phones().iter().all(|p| p.id != a.id));
        if self.phones.place.closed(serial, forgotten, Instant::now()) {
            self.phone_left();
        }
    }

    /// The phone at `serial`, if it's where the music plays.
    fn away_at(&mut self, serial: u64) -> Option<&mut there::Away> {
        self.phones.place.away.as_mut().filter(|a| a.serial() == Some(serial))
    }

    fn on_phone(&mut self, serial: u64, ask: Ask) {
        let now = Instant::now();
        if let Some(away) = self.away_at(serial) {
            away.heard(now);
            // That it answers is all that was asked.
            if matches!(ask, Ask::Refused { n: Some(n), .. } if away.is_probe(n)) {
                return;
            }
        }
        let (n, done) = match ask {
            Ask::There(there) => {
                if let Some(p) = self.phones.connected.iter_mut().find(|p| p.serial == serial) {
                    p.last = Some(((*there).clone(), now));
                    p.sounding.hear(&there, now);
                }
                // What was turned here a moment ago isn't in it yet.
                self.phone_knobs();
                if let Some(away) = self.away_at(serial) {
                    away.hear(*there, now);
                    self.show_phone();
                }
                return;
            }
            Ask::At(pos) => {
                if let Some((there, at)) = self.phones.connected.iter_mut().find(|p| p.serial == serial).and_then(|p| p.last.as_mut()) {
                    (there.pos, *at) = (pos, now);
                }
                if let Some(away) = self.away_at(serial) {
                    away.view.tick(pos, now);
                }
                return;
            }
            Ask::Songs { number, items } => {
                if let Some(away) = self.away_at(serial) {
                    away.songs(number, items);
                }
                return;
            }
            // Its state says what came of it.
            Ask::Done { .. } => return,
            Ask::Refused { n: Some(n), code } => return self.on_phone_refused(serial, n, &code),
            Ask::Refused { n: None, .. } => return,
            Ask::Given { re, give } => return self.on_given(serial, re, *give),
            Ask::Cmd { n, cmd: Cmd::Pause { moved: true } } => (n, self.on_moved(serial).map(|()| None)),
            // There's nothing here for it to control.
            Ask::Cmd { n, cmd } if self.phone_plays() => (n, if matches!(cmd, Cmd::Pause { .. }) { Ok(None) } else { Err("empty") }),
            Ask::Cmd { n, cmd } => (n, self.on_phone_cmd(cmd).map(|()| None)),
            Ask::Give { n, give } => (n, self.take_from_phone(serial, *give).map(|()| None)),
            Ask::Take { n } if !self.phones.place.may_take(serial, now) => (n, Err("empty")),
            Ask::Take { n } => {
                let give = self.give_to_phone(n);
                if give.is_ok() {
                    self.phones.place.took();
                }
                (n, give.map(Some))
            }
            Ask::Stay => {
                if let Some(name) = self.phones.place.stays(serial) {
                    self.didnt_come(&name);
                }
                return;
            }
            Ask::Bad { n } => (n, Err("bad")),
            Ask::Queue => return self.phones.link.send(serial, &self.queue_for_phones()),
            Ask::List { kind, times } => return self.on_times(serial, kind, &times),
            Ask::Get { kind, ids } => return self.put_to_phone(serial, kind, &ids),
            Ask::Put { kind, items } => return self.on_put(serial, kind, items),
        };
        let answer = match done {
            Ok(Some(give)) => give,
            Ok(None) => json!({ "t": "ok", "n": n }),
            Err(code) => json!({ "t": "no", "n": n, "code": code }),
        };
        self.phones.link.send(serial, &answer);
        self.phones.answered(serial, n);
    }

    /// The phone at `serial` plays the music now, as it says: it's shown here as the place, and
    /// the player here stops.
    fn on_moved(&mut self, serial: u64) -> Result<(), &'static str> {
        if self.jam.active() {
            return Err("jam");
        }
        if self.away_at(serial).is_some() {
            return Ok(());
        }
        if self.phones.place.moved(serial, Instant::now()) {
            self.go_to_phone(serial, true);
        } else {
            // A place here was picked while it loaded: it plays on here.
            self.pause_phone(serial);
        }
        Ok(())
    }

    /// Most of it is what a remote client's do (`on_remote`), but that a phone is told when
    /// it can't be done, and why.
    fn on_phone_cmd(&mut self, cmd: Cmd) -> Result<(), &'static str> {
        let guest = self.jam.guest();
        let there = |app: &App, index: usize, id: &str| app.queue.entries.get(index).is_some_and(|e| e.track.id == id);
        match cmd {
            Cmd::Play | Cmd::Pause { .. } => {
                let on = cmd == Cmd::Play;
                self.set_playing(on);
                if !guest && self.queue.index.is_some() {
                    self.phones.settle(Some(on), None);
                }
            }
            Cmd::Next => self.next(),
            Cmd::Prev => {
                self.prev();
                // It went back to the start of the song.
                if !guest && !self.buffering && self.queue.index.is_some() {
                    self.phones.settle(None, Some(Duration::ZERO));
                }
            }
            // The host's to say.
            Cmd::Shuffle | Cmd::Repeat(_) | Cmd::Jump { .. } | Cmd::Remove { .. } | Cmd::Move { .. } if guest => return Err("jam"),
            Cmd::Shuffle => self.toggle_shuffle(),
            Cmd::Repeat(mode) => self.queue.repeat = repeat_from(mode),
            Cmd::Volume(v) => self.audio.set_volume(v),
            // Out of use, they'd be set unheard, and unseen on the phone.
            Cmd::Effects(_) if self.jam.active() => return Err("jam"),
            Cmd::Effects(_) if !self.tempo_on => return Err("off"),
            Cmd::Effects(set) => {
                self.set_tempo(with_effects(self.sound().tempo, set));
                // Now, as the phone is told what came of it in this frame: a transpose may not
                // go as low as it was asked to.
                self.sync_tempo();
            }
            Cmd::Seek(at) => {
                let len = self.seek_length();
                if self.current().is_none() || len <= 0.0 {
                    return Err("empty");
                }
                let at = at.min(Duration::from_secs_f32(len));
                self.apply(Action::Seek(at.as_secs_f32()));
                if !guest {
                    self.phones.settle(None, Some(at));
                }
            }
            Cmd::Like(on) => {
                let action = self.heard_like_action(on).ok_or("empty")?;
                if self.heard_liked() != on {
                    self.apply(action);
                }
            }
            Cmd::Dislike(on) => {
                let track = self.playing_track().cloned().ok_or("empty")?;
                if self.heard_disliked() != on {
                    self.apply(if on { Action::Dislike(track) } else { Action::RemoveDislike(track.id) });
                }
            }
            Cmd::Jump { index, id } => {
                if !there(self, index, &id) {
                    return Err("moved");
                }
                if self.queue.index != Some(index) {
                    self.apply(Action::QueueJump(index));
                }
            }
            Cmd::Remove { index, id } => {
                if !there(self, index, &id) || self.queue.index == Some(index) {
                    return Err("moved");
                }
                self.apply(Action::QueueRemove(index));
            }
            Cmd::Move { from, to, id } => {
                if !there(self, from, &id) || to >= self.queue.entries.len() {
                    return Err("moved");
                }
                if remote_move(&mut self.queue, from, to, Some(&id), false) {
                    // The host's own order, which By listener would undo.
                    self.jam.order = super::jam::Order::Added;
                    self.prefetch_next();
                }
            }
            Cmd::Add { track, next } => self.apply(if next { Action::PlayNext(*track, None) } else { Action::Enqueue(*track, None) }),
        }
        Ok(())
    }

    /// Play here what the phone at `serial` was playing, from where it was.
    fn take_from_phone(&mut self, serial: u64, give: Give) -> Result<(), &'static str> {
        if self.jam.active() {
            return Err("jam");
        }
        // Explicit songs are hidden here. The others of the queue are left out as it comes in.
        if self.hide_explicit && give.items.get(give.index).is_none_or(|t| t.explicit) {
            return Err("empty");
        }
        log::info!("link: taking over a queue of {} songs", give.items.len());
        let added = self.added_by_hand();
        self.phone_gives_way(serial);
        self.phones.settle(Some(give.playing), None);
        self.take_over(give);
        self.queue.mark_added(&added);
        Ok(())
    }

    /// What plays here, for a phone to play on. It goes on here until the phone does.
    fn give_to_phone(&self, n: u64) -> Result<Value, &'static str> {
        let pos = super::playback::shifted(self.current_at(), -self.video_offset());
        self.queue_to_give("re", n, pos, self.playing() || self.buffering).map(|(message, ..)| message)
    }

    /// The queue for a phone to play from `pos`, in answer to its number `n` (`key`: "re"), or
    /// as this computer's own.
    fn queue_to_give(&self, key: &str, n: u64, pos: Duration, playing: bool) -> place::Given {
        if self.jam.active() {
            return Err("jam");
        }
        let (first, part) = self.queue.around(BEFORE, AFTER + 1).ok_or("empty")?;
        let tracks = part.iter().map(|e| e.track.clone()).collect();
        let (mut tracks, index) = there::playable(tracks, self.queue.index.map_or(0, |i| i - first)).ok_or("empty")?;
        let items = songs(tracks.iter());
        tracks.truncate(items.len());
        if index >= items.len() {
            return Err("empty");
        }
        let mut give = json!({
            "t": "give",
            "index": index,
            "pos": millis(pos),
            "playing": playing,
            "repeat": repeat_name(self.queue.repeat),
        });
        give[key] = n.into();
        if let Some(order) = self.queue.order_of(tracks.iter()) {
            give["order"] = order.into();
        }
        if let Some((_, name)) = self.queue_source.as_ref().and_then(|s| self.source_label_and_name(s)) {
            give["title"] = shown(&name, 200).into();
        }
        give["items"] = items.into();
        Ok((give, tracks, index))
    }

    fn queue_for_phones(&self) -> Value {
        if self.phone_plays() {
            return json!({ "t": "queue", "queue": 0, "first": 0, "items": [] });
        }
        let (first, part) = self.queue.around(BEFORE, AFTER + 1).unwrap_or((0, &[]));
        json!({ "t": "queue", "queue": queue_number(&self.queue.entries, self.queue.index), "first": first, "items": songs(part.iter().map(|e| &e.track)) })
    }

    /// Tell the phones what's playing, when that changed, or a command of theirs was done.
    fn tell_state(&mut self, ctx: &egui::Context) {
        if self.phones.connected.is_empty() {
            self.phones.told = None;
            self.phones.got = Got::default();
            self.phones.settling = None;
            return;
        }
        if self.phone_plays() {
            return self.tell_nothing_plays();
        }
        let playing = self.playing() && !self.buffering;
        let at = self.current_at();
        let since = self.phones.got.to(millis(at), playing, Instant::now());
        let stalled = playing && since.is_none();
        if stalled {
            // Nothing else may draw a frame as it goes on.
            ctx.request_repaint_after(STALLED);
        }
        if let Some(s) = &self.phones.settling {
            // The player has it a moment after it's told to. Until then, a phone that shows
            // its tap already would see it taken back.
            let shown = s.playing.is_none_or(|p| p == playing || self.buffering) && s.pos.is_none_or(|p| millis(p.abs_diff(at)) < MOVED);
            if !shown && Instant::now() < s.until {
                ctx.request_repaint_after(Duration::from_millis(20));
                return;
            }
            self.phones.settling = None;
        }
        let track = self.current();
        let Value::Object(mut body) = json!({
            "track": track,
            "index": self.queue.index.unwrap_or(0),
            "count": self.queue.entries.len(),
            "playing": playing,
            "loading": self.buffering || stalled,
            "dur": self.audio.status.duration().map(millis).or(track.and_then(|t| t.duration).map(|s| u64::from(s) * 1000)).unwrap_or(0),
            "liked": self.heard_liked(),
            "disliked": self.heard_disliked(),
            "repeat": repeat_name(self.queue.repeat),
            "shuffle": self.queue.shuffled(),
            "volume": (f64::from(self.audio.volume()) * 100.0).round() / 100.0,
            "jam": if self.jam.guest() { Some("guest") } else { self.jam.active().then_some("host") },
            "queue": queue_number(&self.queue.entries, self.queue.index),
        }) else {
            return;
        };
        if self.tempo_on {
            body.insert("effects".into(), effects_body(self.sound().tempo));
        }
        let speed = thousandths(self.audio.status.speed());
        if speed != 1.0 {
            body.insert("speed".into(), speed.into());
        }
        let counted = if self.phones.connected.iter().all(|p| p.speed) { speed } else { 1.0 };
        if let Some(news) = self.phones.news(body, millis(at), since, counted) {
            self.phones.link.publish(news);
        }
    }

    /// The music is on a phone: there's nothing here.
    fn tell_nothing_plays(&mut self) {
        self.phones.settling = None;
        if let Some(news) = self.phones.news(nothing_plays(self.audio.own_volume()), 0, None, 1.0) {
            self.phones.link.publish(news);
        }
    }

    // ---- kept the same on both ----

    /// Whether this computer's own sources are known, so that a phone's can be kept the same
    /// with them. `None`: not yet, they're still being read. Taken for none until then, or when
    /// they can't be read, they would go from the phone too, or be saved over with its own.
    fn sources_known(&mut self) -> Option<bool> {
        if !crate::sources::loaded() || !self.source_times_read() {
            return None;
        }
        if !self.phones.sources_lost
            && let Some(ledger) = &mut self.phones.ledger
            && sources_lost(crate::sources::lost(), crate::sources::as_saved(), ledger.has_sources())
        {
            log::warn!("link: the saved sources couldn't be read, so they aren't kept the same with a phone until the next start");
            // By then it's not known what became of them: that starts anew, so nothing that's
            // missing counts as removed.
            ledger.forget_sources(self.backend.data_dir());
            self.phones.sources_lost = true;
        }
        Some(!self.phones.sources_lost)
    }

    /// Whether what was saved of when the sources changed is in the ledger. It's read off this
    /// thread, as the sources are: macOS may ask first whether the app may, and the window
    /// doesn't wait for that.
    fn source_times_read(&mut self) -> bool {
        let Some(ledger) = &mut self.phones.ledger else { return false };
        match &self.phones.source_times {
            SourceTimes::Read => return true,
            SourceTimes::Reading(saved) => match saved.try_recv() {
                Ok(saved) => ledger.put_sources(saved),
                Err(TryRecvError::Empty) => return false,
                // As if there was nothing saved.
                Err(TryRecvError::Disconnected) => {}
            },
            SourceTimes::Unread => {
                let (tx, saved) = bounded(1);
                let b = self.backend.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(saved_sources(b.data_dir()));
                    b.wake();
                });
                self.phones.source_times = SourceTimes::Reading(saved);
                return false;
            }
        }
        self.phones.source_times = SourceTimes::Read;
        true
    }

    /// Whether the plays in the history are known, so that they can be kept the same with a
    /// phone. `None`: not yet, they're still being read. `Some(false)`: the history is switched
    /// off, so nothing of it is told, sent or taken in, and nothing noted of it. Or it can't be
    /// read, so its plays are left out of it all until the next start, rather than all look
    /// deleted.
    fn plays_known(&mut self) -> Option<bool> {
        if !self.listening.on() {
            return Some(false);
        }
        let changes = self.listening.changes();
        let read = match &mut self.phones.plays {
            PlaysRead::Reading(read) => match read.try_recv() {
                Ok(Ok(here)) => Some(Ok(here)),
                Ok(Err(ReadFailed::Migrating)) => Some(Err(ReadFailed::Migrating)),
                Ok(Err(ReadFailed::Unreadable)) => {
                    log::warn!("link: the history can't be read, so its plays aren't kept the same with a phone until the next start");
                    Some(Err(ReadFailed::Unreadable))
                }
                Err(TryRecvError::Empty) => return None,
                // As if it couldn't be read.
                Err(TryRecvError::Disconnected) => Some(Err(ReadFailed::Unreadable)),
            },
            PlaysRead::Pending(at) if Instant::now() < *at => return None,
            _ => None,
        };
        match read {
            Some(Ok(here)) => self.phones.plays = PlaysRead::Ready(here),
            Some(Err(ReadFailed::Migrating)) => {
                self.phones.plays = PlaysRead::Pending(Instant::now() + PLAYS_RETRY);
                return None;
            }
            Some(Err(ReadFailed::Unreadable)) => self.phones.plays = PlaysRead::Lost,
            None => {}
        }
        let fresh = matches!(&self.phones.plays, PlaysRead::Ready(here) if here.changes == changes);
        if !matches!(self.phones.plays, PlaysRead::Lost) && !fresh {
            let (tx, read) = bounded(1);
            let b = self.backend.clone();
            std::thread::spawn(move || {
                let _ = tx.send(read_plays(b.data_dir(), changes));
                b.wake();
            });
            self.phones.plays = PlaysRead::Reading(read);
            return None;
        }
        Some(fresh)
    }

    /// Look at `kind` for what changed here since the last time, and tell the phones.
    fn look_for_changes(&mut self, kind: Kind) {
        let changed = self.phones.changed.remove(&kind).map_or_else(crate::unix_ms, |(at, _)| at);
        // The sources, only once there's a phone they're shared with.
        if kind == Kind::Sources && !(self.phones.link.shares_sources() && self.sources_known() == Some(true)) {
            return;
        }
        // The plays likewise, and only once they've been read: without them everything would
        // look deleted.
        if kind == Kind::Plays && !(self.phones.link.shares_plays() && self.plays_known() == Some(true)) {
            return;
        }
        let here = self.hashes(kind);
        let dir = self.backend.data_dir();
        let Some(ledger) = &mut self.phones.ledger else { return };
        let changed = ledger.walk(kind, &here, changed);
        ledger.save_sources(dir);
        if !changed.is_empty() {
            self.phones.tell_times(kind, &changed, None);
        }
    }

    /// A phone that just connected is told when each thing last changed.
    fn tell_new_phones(&mut self) {
        for i in 0..self.phones.connected.len() {
            // The sources once they've been read, and the plays likewise.
            let sources = self.phones.connected[i].untold.contains(&Kind::Sources) && self.sources_known() == Some(true);
            let plays = self.phones.connected[i].untold.contains(&Kind::Plays) && self.plays_known() == Some(true);
            let ready: Vec<Kind> = self.phones.connected[i].untold.iter().copied().filter(|k| *k != Kind::Sources || sources).filter(|k| *k != Kind::Plays || plays).collect();
            for kind in ready {
                self.look_for_changes(kind);
                let phones = &mut self.phones;
                phones.connected[i].untold.retain(|k| *k != kind);
                let Phone { serial, since, .. } = phones.connected[i];
                let times = phones.ledger.as_ref().map(|l| l.times(kind, None, since.of(kind))).unwrap_or_default();
                if times.is_empty() {
                    phones.link.send(serial, &json!({ "t": "list", "kind": kind.key(), "items": {} }));
                }
                phones.send_times(serial, kind, &times);
            }
        }
    }

    /// When a phone's things changed: what's later there is asked for.
    fn on_times(&mut self, serial: u64, kind: Kind, times: &BTreeMap<String, i64>) {
        self.look_for_changes(kind);
        let since = self.phones.since(serial, kind);
        let wanted = self.phones.ledger.as_ref().map(|l| l.wanted(kind, times, since)).unwrap_or_default();
        for ids in wanted.chunks(NAMED) {
            self.phones.link.send(serial, &json!({ "t": "get", "kind": kind.key(), "ids": ids }));
        }
    }

    /// Send a phone the things it asked for.
    fn put_to_phone(&mut self, serial: u64, kind: Kind, ids: &[String]) {
        self.look_for_changes(kind);
        let values = self.values(kind);
        let since = self.phones.since(serial, kind);
        let Some(ledger) = &self.phones.ledger else { return };
        let send = |items: Vec<Value>| self.phones.link.send(serial, &json!({ "t": "put", "kind": kind.key(), "items": items }));
        let (mut items, mut size, mut sent) = (Vec::new(), 0, 0);
        for id in ids {
            let value = values.get(id).cloned();
            let item = match (value, ledger.at(kind, id, since), ledger.deleted(kind, id, since)) {
                (Some(data), Some(at), _) => json!({ "id": id, "at": at, "data": data }),
                (None, _, Some(at)) => json!({ "id": id, "at": at, "del": true }),
                _ => continue,
            };
            let len = item.to_string().len() + 1;
            if len > ITEMS {
                // Without its id: a source's is a hash of its address.
                log::warn!("link: one of the {} not sent, {len} bytes are too long", kind.key());
                continue;
            }
            // Not more than it could take at once: the rest it asks for the next time.
            sent += len;
            if sent > BACKLOG / 2 {
                break;
            }
            if size + len > ITEMS {
                send(std::mem::take(&mut items));
                size = 0;
            }
            size += len;
            items.push(item);
        }
        if !items.is_empty() {
            send(items);
        }
    }

    /// Things a phone sent: each is taken if it changed there after it did here.
    fn on_put(&mut self, serial: u64, kind: Kind, mut items: Vec<Item>) {
        self.look_for_changes(kind);
        let (now, since) = (crate::unix_ms(), self.phones.since(serial, kind));
        let Some(ledger) = &self.phones.ledger else { return };
        // Counted once for the whole message: one item of it is not the time to go over them all.
        let (held, mut coming) = (ledger.held(kind), 0);
        items.retain_mut(|item| match ledger.accepts(kind, &item.id, item.at, item.data.is_none(), now, held, coming, since) {
            Some(at) => {
                item.at = at;
                coming += 1;
                true
            }
            None => false,
        });
        if items.is_empty() {
            return;
        }
        log::info!("link: {} {} from the phone", items.len(), kind.key());
        match kind {
            Kind::Sound => self.take_sound(&items),
            Kind::Hidden => self.change_hidden(|h| take_hidden(h, &items)),
            Kind::Sources => return self.take_sources(serial, items),
            Kind::Plays => return self.take_plays(serial, items),
            Kind::Settings => self.take_settings(&items),
        }
        let items: Vec<(String, When, bool)> = items.into_iter().map(|i| (i.id, i.at, i.data.is_some())).collect();
        self.note_taken(kind, &items, Some(serial));
    }

    /// Note that `items` (id, when it changed, and whether it was sent rather than deleted)
    /// came from a phone, as they are here now, and tell the other phones, and that one what
    /// has another time than it said.
    fn note_taken(&mut self, kind: Kind, items: &[(String, When, bool)], from: Option<u64>) {
        let here = self.hashes(kind);
        let dir = self.backend.data_dir();
        let Some(ledger) = &mut self.phones.ledger else { return };
        for (id, at, sent) in items {
            ledger.taken(kind, id, here.get(id).map(String::as_str), *at, *sent);
        }
        // The order goes along with any source that came or went.
        if let Some(order) = here.get(ORDER).filter(|_| kind == Kind::Sources) {
            ledger.follow(kind, ORDER, order);
        }
        ledger.save_sources(dir);
        let ids: Vec<String> = items.iter().map(|(id, ..)| id.clone()).collect();
        self.phones.tell_times(kind, &ids, from);
        let anew: Vec<String> = items.iter().filter(|(_, when, _)| when.anew).map(|(id, ..)| id.clone()).collect();
        if let (Some(serial), Some(ledger)) = (from.filter(|_| !anew.is_empty()), &self.phones.ledger) {
            self.phones.send_times(serial, kind, &ledger.times(kind, Some(&anew), self.phones.since(serial, kind)));
        }
    }

    /// What there is here of `kind` that's kept the same, each with its hash.
    fn hashes(&self, kind: Kind) -> BTreeMap<String, String> {
        match kind {
            // Kept beside the items: hashing a long history all over again is a lot of work.
            Kind::Plays => match &self.phones.plays {
                PlaysRead::Ready(here) => here.hashes.clone(),
                _ => BTreeMap::new(),
            },
            _ => self.values(kind).iter().map(|(id, value)| (id.clone(), hash(&value.to_string()))).collect(),
        }
    }

    /// The same, each with its value.
    fn values(&self, kind: Kind) -> Arc<BTreeMap<String, Value>> {
        match kind {
            Kind::Sound => Arc::new(sound_values(self.usual_sound().eq, self.eq_no_clip, self.normalize)),
            Kind::Hidden => Arc::new(hidden_values(&self.hiding)),
            Kind::Sources => Arc::new(source_values(&crate::sources::current())),
            Kind::Settings => Arc::new(setting_values(self.shared_settings())),
            // Nothing while they're being read: they're only asked for once they're there.
            Kind::Plays => match &self.phones.plays {
                PlaysRead::Ready(here) => here.items.clone(),
                _ => Arc::default(),
            },
        }
    }

    /// Plays a phone sent: each that isn't here already goes in, and what came is noted as it
    /// was sent, so nothing is read again for it and nothing takes it for a change made here.
    /// One that can't be read is no use here: it isn't asked for again.
    fn take_plays(&mut self, serial: u64, items: Vec<Item>) {
        let (mut taken, mut plays, mut fresh) = (Vec::new(), Vec::new(), Vec::new());
        for item in items {
            // The play has to be the one its id names, or it's no use here.
            let play = item.data.as_ref().and_then(crate::history::Play::of);
            let id = play.as_ref().and_then(|p| play_id(p.started_ms, &p.song.id));
            if id.as_deref() != Some(item.id.as_str()) {
                taken.push((item.id, item.at, true));
                continue;
            }
            let play = play.unwrap();
            taken.push((item.id.clone(), item.at, true));
            fresh.push((item.id, play.value()));
            plays.push(play);
        }
        if !plays.is_empty() {
            self.listening.merge(plays);
        }
        // They're as good as in: the writer has them a moment later, and the next look at the
        // history finds them there and the same.
        if let PlaysRead::Ready(here) = &mut self.phones.plays {
            for (id, value) in fresh {
                here.hashes.insert(id.clone(), play_hash(&id));
                Arc::make_mut(&mut here.items).insert(id, value);
            }
        }
        self.note_taken(Kind::Plays, &taken, Some(serial));
    }

    /// The usual sound: a song's own, playing now, stays.
    fn take_sound(&mut self, items: &[Item]) {
        let mut eq = self.usual_sound().eq;
        for item in items {
            let Some(value) = item.data.as_ref().and_then(Value::as_str) else { continue };
            let on = match value {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            };
            match item.id.as_str() {
                "eq" => eq.on = on.unwrap_or(eq.on),
                "eq_gains" => eq.gains = super::parse_gains(value).unwrap_or(eq.gains),
                "eq_no_clip" => self.eq_no_clip = on.unwrap_or(self.eq_no_clip),
                "normalize" => {
                    if let Some(level) = Normalize::ALL.into_iter().find(|l| l.key() == value) {
                        self.normalize = level;
                        self.audio.set_normalize(level);
                    }
                }
                _ => {}
            }
        }
        self.set_usual_eq(eq);
        self.set_eq();
    }

    fn shared_settings(&self) -> Settings {
        let switches = [
            ("autoplay", self.autoplay),
            ("crossfade", self.crossfade),
            ("crossfade_skips", self.crossfade_skips),
            ("gapless", self.gapless),
            ("hide_explicit", self.hide_explicit),
            ("pause_fade", self.pause_fade),
            ("play_songs", self.play_songs),
            ("ratings_dim_disliked", self.rating_settings.dim_disliked),
            ("ratings_skip_disliked", self.rating_settings.skip_disliked),
            ("shuffle_unplayed_albums", self.shuffle_unplayed_albums),
            ("skip_silence", self.skip_silence),
            ("sponsorblock", self.sponsorblock),
        ];
        (switches, self.crossfade_secs)
    }

    /// Settings a phone sent, each as if it was changed on its page here.
    fn take_settings(&mut self, items: &[Item]) {
        for item in items {
            let Some(value) = item.data.as_ref().and_then(Value::as_str) else { continue };
            if item.id == "crossfade_secs" {
                let secs = value.parse().ok().filter(|s| (1..=super::CROSSFADE_MAX).contains(s) && *s != self.crossfade_secs);
                if let Some(secs) = secs {
                    self.crossfade_secs = secs;
                    self.set_crossfade();
                }
                continue;
            }
            let on = match value {
                "1" => true,
                "0" => false,
                _ => continue,
            };
            let switch = match item.id.as_str() {
                "autoplay" => &mut self.autoplay,
                "crossfade" => &mut self.crossfade,
                "crossfade_skips" => &mut self.crossfade_skips,
                "gapless" => &mut self.gapless,
                "hide_explicit" => &mut self.hide_explicit,
                "pause_fade" => &mut self.pause_fade,
                "play_songs" => &mut self.play_songs,
                "ratings_dim_disliked" => &mut self.rating_settings.dim_disliked,
                "ratings_skip_disliked" => &mut self.rating_settings.skip_disliked,
                "shuffle_unplayed_albums" => &mut self.shuffle_unplayed_albums,
                "skip_silence" => &mut self.skip_silence,
                "sponsorblock" => &mut self.sponsorblock,
                _ => continue,
            };
            // What follows a change isn't for nothing: a song made ready is let go of, for one.
            if std::mem::replace(switch, on) == on {
                continue;
            }
            match item.id.as_str() {
                "crossfade" => self.set_crossfade(),
                "gapless" => self.set_gapless(),
                "hide_explicit" => self.set_hide_explicit(),
                "pause_fade" => self.audio.set_pause_fade(on),
                "skip_silence" => self.audio.set_skip_silence(on),
                "sponsorblock" => self.request_segments(),
                _ => {}
            }
        }
    }

    /// Sources a phone sent. A new one is asked first, off this thread, as one typed in is;
    /// the rest is done at once.
    fn take_sources(&mut self, serial: u64, items: Vec<Item>) {
        let here = crate::sources::current();
        let (mut order, mut ask, mut taken, mut gone) = (None, Vec::new(), Vec::new(), Vec::new());
        for Item { id, at, data } in items {
            let Some(data) = data else {
                gone.push(id.clone());
                taken.push((id, at, false));
                continue;
            };
            if id == ORDER {
                let ids = data.get("ids").and_then(Value::as_array).map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_owned).take(SOURCES).collect());
                order = ids.map(|ids| Order { ids, at });
                continue;
            }
            let url = data.get("url").and_then(Value::as_str).unwrap_or_default();
            if hash(url) != id || !crate::sources::may_sync(url) || here.iter().any(|s| s.url == url) {
                // No use here, or here already.
                taken.push((id, at, true));
            } else {
                ask.push((id, at, url.to_owned()));
            }
        }
        let left: Vec<UserSource> = here.iter().filter(|s| !gone.contains(&hash(&s.url))).cloned().collect();
        if left.len() != here.len() && !super::pages::save_sources(self, &left) {
            return;
        }
        self.note_taken(Kind::Sources, &taken, Some(serial));
        let from = self.phones.connected.iter().find(|p| p.serial == serial).map(|p| p.name.clone()).unwrap_or_default();
        let since = self.phones.since(serial, Kind::Sources);
        if ask.is_empty() {
            return self.add_sources(Answered { from, since, sources: Vec::new(), order });
        }
        let (slot, b) = (self.phones.answered.clone(), self.backend.clone());
        self.backend.spawn(async move {
            let mut sources = Vec::new();
            for (id, at, url) in ask.into_iter().take(SOURCES) {
                let answer = crate::sources::check(&url).await;
                sources.push((id, at, answer));
            }
            slot.lock().unwrap_or_else(|e| e.into_inner()).push(Answered { from, since, sources, order });
            b.wake();
        });
    }

    fn sources_answered(&mut self) {
        let answered = std::mem::take(&mut *self.phones.answered.lock().unwrap_or_else(|e| e.into_inner()));
        for a in answered {
            self.add_sources(a);
        }
    }

    /// Sources of a phone's that were asked: those that answered join the list, switched on
    /// but not allowed for downloads, and it's put in the phone's order.
    fn add_sources(&mut self, answered: Answered) {
        // Switched off for the last phone meanwhile.
        if !self.phones.link.shares_sources() || self.sources_known() != Some(true) {
            return;
        }
        self.look_for_changes(Kind::Sources);
        let now = crate::unix_ms();
        let mut list = crate::sources::current().to_vec();
        let before = list.clone();
        let (mut taken, mut added, mut away) = (Vec::new(), 0_u32, false);
        let Some(ledger) = &self.phones.ledger else { return };
        let held = ledger.held(Kind::Sources);
        for (id, at, answer) in answered.sources {
            match answer {
                // It changed here while it was asked.
                _ if ledger.accepts(Kind::Sources, &id, at, false, now, held, 0, answered.since).is_none() => continue,
                // Not marked: asked for again the next time the phone connects.
                Err(AddError::Unreachable) => {
                    away = true;
                    continue;
                }
                Ok(_) if list.len() >= SOURCES => log::info!("link: a source not added, there are {SOURCES} already"),
                Ok(source) if hash(&source.url) == id && list.iter().all(|s| s.url != source.url) => {
                    list.push(UserSource { enabled: true, allow_downloads: false, ..source });
                    added += 1;
                }
                Ok(_) => {}
                // Without its id: that's a hash of an address that may hold a token.
                Err(e) => log::info!("link: a source not added: {e:?}"),
            }
            taken.push((id, at, true));
        }
        if let Some(Order { ids, at }) = answered.order.filter(|o| ledger.accepts(Kind::Sources, ORDER, o.at, false, now, held, 0, answered.since).is_some()) {
            put_in_order(&mut list, &ids);
            // With one still to come it's asked for again as well: it has that one's place.
            if !away {
                taken.push((ORDER.to_owned(), at, true));
            }
        }
        if list != before && !super::pages::save_sources(self, &list) {
            return;
        }
        if !taken.is_empty() || list != before {
            self.note_taken(Kind::Sources, &taken, None);
        }
        if added > 0 {
            self.toast(tr!("settings-link-sources-added", count = added, name = answered.from.as_str()));
        }
    }

    /// Everything kept the same with the phones is looked at now, and each of them told all
    /// there is of it, so that it asks for whatever it hasn't got. False with no phone
    /// connected: then none was told.
    fn sync_now(&mut self) -> bool {
        for kind in Kind::ALL {
            self.look_for_changes(kind);
        }
        let Some(ledger) = self.phones.ledger.as_ref() else { return false };
        for p in &self.phones.connected {
            for kind in Kind::ALL {
                if !p.kinds.contains(&kind) || p.untold.contains(&kind) {
                    continue;
                }
                let since = p.since.of(kind);
                let times = ledger.times(kind, None, since);
                if times.is_empty() {
                    self.phones.link.send(p.serial, &json!({ "t": "list", "kind": kind.key(), "items": {} }));
                }
                self.phones.send_times(p.serial, kind, &times);
            }
        }
        // One that just connected may be skipped above: `tell_new_phones` tells it.
        !self.phones.connected.is_empty()
    }
}

/// Each as the settings save it.
fn sound_values(eq: Eq, no_clip: bool, normalize: Normalize) -> BTreeMap<String, Value> {
    let b = |on: bool| if on { "1" } else { "0" };
    BTreeMap::from([
        ("eq".to_owned(), b(eq.on).into()),
        ("eq_gains".to_owned(), eq.gains.map(|g| g.to_string()).join(",").into()),
        ("eq_no_clip".to_owned(), b(no_clip).into()),
        ("normalize".to_owned(), normalize.key().into()),
    ])
}

/// Each as the settings save it.
fn setting_values((switches, secs): Settings) -> BTreeMap<String, Value> {
    let mut values: BTreeMap<String, Value> = switches.into_iter().map(|(id, on)| (id.to_owned(), if on { "1" } else { "0" }.into())).collect();
    values.insert("crossfade_secs".to_owned(), secs.to_string().into());
    debug_assert!(values.keys().eq(crate::aerilink::SETTINGS.iter()), "one that's here can't go over, or the other way round");
    values
}

/// The history's plays as they're kept the same with a phone, or why they can't be read. For a
/// thread of its own: reading a long history takes a moment. `changes` is which change of them
/// they're as of, so that what changed while they were being read is looked at again.
/// Why the history's plays couldn't be read.
enum ReadFailed {
    /// Still being updated to the current schema: try again shortly.
    Migrating,
    /// Can't be read: left out until the next start.
    Unreadable,
}

fn read_plays(dir: &Path, changes: u64) -> Result<PlaysHere, ReadFailed> {
    let plays = crate::history::plays(dir).map_err(|e| {
        if e.downcast_ref::<crate::history::Migrating>().is_some() {
            return ReadFailed::Migrating;
        }
        log::warn!("link: the history can't be read: {e:#}");
        ReadFailed::Unreadable
    })?;
    Ok(play_items(plays.unwrap_or_default(), changes))
}

/// A play's hash, of its id alone: a song's details can be put differently here than on the
/// phone, which is no change to the play.
fn play_hash(id: &str) -> String {
    hash(id)
}

/// The plays, each by the id it's told apart by, with its hash.
fn play_items(list: Vec<crate::history::Play>, changes: u64) -> PlaysHere {
    let mut items = BTreeMap::new();
    for p in list {
        // A song that isn't one on YouTube stays on this computer: a phone can't play it.
        let Some(id) = play_id(p.started_ms, &p.song.id) else { continue };
        items.insert(id, p.value());
    }
    let hashes = items.keys().map(|id| (id.clone(), play_hash(id))).collect();
    PlaysHere { items: Arc::new(items), hashes, changes }
}

fn hidden_values(h: &Hidden) -> BTreeMap<String, Value> {
    let songs = h.songs.iter().map(|id| (format!("s:{id}"), json!({ "title": h.titles.get(id).map(String::as_str).unwrap_or_default() })));
    let artists = h.artists.iter().map(|(id, (name, main))| (format!("a:{id}"), json!({ "name": name, "main": main })));
    songs.chain(artists).filter(|(id, _)| can_share(Kind::Hidden, id)).collect()
}

fn take_hidden(h: &mut Hidden, items: &[Item]) {
    for item in items {
        let text = |key: &str| shown(item.data.as_ref().and_then(|d| d.get(key)).and_then(Value::as_str).unwrap_or_default(), 200);
        match (item.id.split_once(':'), item.data.is_some()) {
            (Some(("s", id)), true) => {
                h.songs.insert(id.to_owned());
                let title = text("title");
                if !title.is_empty() {
                    h.titles.insert(id.to_owned(), title);
                }
            }
            (Some(("s", id)), false) => h.unhide_song(id),
            (Some(("a", id)), true) => {
                let main = Some(text("main")).filter(|m| valid_artist(m)).unwrap_or_else(|| id.to_owned());
                h.artists.insert(id.to_owned(), (text("name"), main));
            }
            // Only this id: any others of the same artist come as items of their own.
            (Some(("a", id)), false) => {
                h.artists.remove(id);
            }
            _ => {}
        }
    }
}

/// The sources a phone can use, and their order. Not those on this computer itself, whose
/// address would mean the phone there.
fn source_values(list: &[UserSource]) -> BTreeMap<String, Value> {
    let shared: Vec<(String, &UserSource)> = list.iter().filter(|s| crate::sources::may_sync(&s.url)).map(|s| (hash(&s.url), s)).collect();
    let ids: Vec<&str> = shared.iter().map(|(id, _)| id.as_str()).collect();
    let order = (ORDER.to_owned(), json!({ "ids": ids }));
    shared.iter().map(|(id, s)| (id.clone(), json!({ "url": s.url, "name": s.name }))).chain([order]).collect()
}

/// Puts the sources named in `ids` in that order, in the places they have now: the others
/// (on this computer itself, or new here) stay where they are.
fn put_in_order(list: &mut [UserSource], ids: &[String]) {
    let place = |s: &UserSource| {
        let id = hash(&s.url);
        ids.iter().position(|i| *i == id)
    };
    let (places, mut named): (Vec<usize>, Vec<(usize, UserSource)>) = list.iter().enumerate().filter_map(|(i, s)| Some((i, (place(s)?, s.clone())))).unzip();
    named.sort_by_key(|(place, _)| *place);
    for (i, (_, source)) in places.into_iter().zip(named) {
        list[i] = source;
    }
}

/// When a phone was last connected, both in seconds since 1970.
fn last_here(seen: u64, now: u64) -> String {
    let mins = now.saturating_sub(seen) / 60;
    match mins {
        0 => tr!("settings-link-here-moment").to_owned(),
        1..60 => tr!("settings-link-here-minutes", count = mins),
        60..1440 => tr!("settings-link-here-hours", count = mins / 60),
        _ => tr!("settings-link-here-days", count = mins / 1440),
    }
}

/// Settings › Connections › Aeri on your phone.
pub(super) fn settings(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-link-phone"), None, None, |ui| {
        let mut on = app.link_enabled || fixed_code().is_some();
        setting_row(ui, tr!("settings-link"), Some(tr!("settings-link-desc")), |ui| {
            if toggle(ui, &mut on, tr!("settings-link")).changed() {
                app.link_enabled = on;
            }
        });
        if !app.phones.link.is_running() {
            return;
        }
        divider(ui);
        let mut pair = false;
        setting_row_buttons(ui, tr!("settings-link-pair"), Some(tr!("settings-link-pair-desc")), &[tr!("settings-link-show-code")], |ui| {
            pair = pill(ui, tr!("settings-link-show-code"), None, false).clicked();
        });
        if pair {
            app.phones.new_code();
            app.dialog = Some(Dialog::PairPhone);
        }
        let left_out = crate::sources::current().iter().filter(|s| crate::sources::on_this_computer(&s.url)).count();
        for phone in app.phones.link.phones() {
            ui.push_id(&phone.id, |ui| {
                divider(ui);
                let here = if phone.here.is_some() { tr!("settings-link-here-now").to_owned() } else { last_here(phone.last_seen, crate::unix_secs()) };
                let mut forget = false;
                setting_row(ui, &phone.name, Some(&here), |ui| {
                    forget = pill(ui, tr!("settings-link-forget"), None, false).clicked();
                });
                divider(ui);
                let title = tr!("settings-link-share-sources", name = phone.name.as_str());
                let mut desc = tr!("settings-link-share-sources-desc", name = phone.name.as_str());
                if left_out > 0 {
                    desc = format!("{desc} {}", tr!("settings-link-share-sources-left-out", count = left_out));
                }
                let mut share = phone.share_sources;
                setting_row(ui, &title, Some(&desc), |ui| {
                    if toggle(ui, &mut share, &title).changed() {
                        app.phones.link.share_sources(&phone.id, share);
                        app.phones.forget_times(app.backend.data_dir());
                    }
                });
                divider(ui);
                let title = tr!("settings-link-share-plays", name = phone.name.as_str());
                let desc = tr!("settings-link-share-plays-desc", name = phone.name.as_str());
                let mut share = phone.share_plays;
                setting_row(ui, &title, Some(&desc), |ui| {
                    if toggle(ui, &mut share, &title).changed() {
                        app.phones.link.share_plays(&phone.id, share);
                        app.phones.forget_times(app.backend.data_dir());
                    }
                });
                if forget {
                    app.forget_phone(&phone.id);
                }
            });
        }
        if app.phones.link.has_phones() {
            divider(ui);
            let mut sync = false;
            setting_row(ui, tr!("settings-link-sync"), Some(tr!("settings-link-sync-desc")), |ui| {
                sync = pill(ui, tr!("settings-link-sync"), None, false).clicked();
            });
            if sync {
                let done = if app.sync_now() { tr!("settings-link-sync-done") } else { tr!("settings-link-sync-none") };
                app.toast(done);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Track;

    fn entries(n: usize) -> Vec<Entry> {
        (0..n).map(|i| Entry::new(Track { id: format!("{i:011}"), title: "Song".into(), ..Default::default() }, None)).collect()
    }

    fn source(url: &str) -> UserSource {
        UserSource { url: url.into(), name: url.into(), id: "id".into(), enabled: true, allow_downloads: false }
    }

    fn urls(list: &[UserSource]) -> Vec<&str> {
        list.iter().map(|s| s.url.as_str()).collect()
    }

    fn sent(id: &str, data: Value) -> Item {
        Item { id: id.into(), at: 1.into(), data: Some(data) }
    }

    fn deleted(id: &str) -> Item {
        Item { id: id.into(), at: 1.into(), data: None }
    }

    /// Every switch `on`, and a crossfade of `secs` seconds.
    fn settings(on: bool, secs: u32) -> Settings {
        let mut switches = crate::aerilink::SETTINGS.into_iter().filter(|id| *id != "crossfade_secs").map(|id| (id, on));
        (std::array::from_fn(|_| switches.next().unwrap()), secs)
    }

    #[test]
    fn a_change_here_is_seen_at_the_next_frame() {
        let changed = |a: &Seen, b: &Seen| b.changed(a).collect::<Vec<_>>();
        let before = Seen { sound: (Eq::default(), true, Normalize::default()), hidden: Arc::default(), sources: 1, plays: 1, settings: settings(true, 5) };
        let mut now = before.clone();
        assert!(changed(&before, &now).is_empty());
        // As `App::change_hidden` does it: with this one held, it can't be changed in place.
        Arc::make_mut(&mut now.hidden).songs.insert("dQw4w9WgXcQ".into());
        assert_eq!(changed(&before, &now), [Kind::Hidden]);
        now.sound.0.gains[3] = 2.0;
        assert_eq!(changed(&before, &now), [Kind::Sound, Kind::Hidden]);
        assert_eq!(changed(&now, &Seen { settings: settings(true, 6), ..now.clone() }), [Kind::Settings]);
        let all = Seen { sources: 2, plays: 2, settings: settings(false, 5), ..now };
        assert_eq!(changed(&before, &all), Kind::ALL);
    }

    fn phone(serial: u64) -> Phone {
        Phone { serial, id: "aa".into(), name: "Pocket".into(), kinds: Vec::new(), untold: Vec::new(), since: Since::default(), done: 0, speed: true, comes: true, control: true, last: None, sounding: Default::default(), asked: 0 }
    }

    /// A phone that says the music plays there now hears that it stopped here, with that
    /// number: until then it doesn't know that it did.
    #[test]
    fn a_phone_that_took_the_music_is_told_it_stopped_here() {
        let mut phones = Phones { connected: vec![phone(3)], ..Phones::default() };
        assert!(phones.news(nothing_plays(0.5), 0, None, 1.0).is_some());
        assert!(phones.news(nothing_plays(0.5), 0, None, 1.0).is_none());
        // Even if it was told the same before.
        phones.answered(3, 7);
        let news = phones.news(nothing_plays(0.5), 0, None, 1.0).unwrap();
        assert_eq!((&news.body["track"], &news.body["playing"], &news.body["loading"]), (&Value::Null, &json!(false), &json!(false)));
        assert_eq!(news.handled.iter().map(|(serial, n)| (*serial, *n)).collect::<Vec<_>>(), [(3, 7)]);
        assert!(phones.news(nothing_plays(0.5), 0, None, 1.0).is_none());
    }

    /// 0 is no number to a phone, and each connection has its own.
    #[test]
    fn what_a_phone_is_asked_is_numbered_from_one() {
        let mut connected = vec![phone(3), phone(4)];
        assert_eq!([3, 3, 4, 5].map(|serial| next_number(&mut connected, serial)), [Some(1), Some(2), Some(1), None]);
    }

    #[test]
    fn a_phone_sets_only_the_effects_it_names() {
        use crate::audio::reverb::RoomSize;
        let now = Tempo { speed: 0.85, transpose: 2, reverb: 55, room: RoomSize::Hall, bass: 30, pitch_follows: true, ..Tempo::default() };
        assert_eq!(with_effects(now, Effects::default()), now);
        assert_eq!(with_effects(now, Effects { bass: Some(0), ..Effects::default() }), Tempo { bass: 0, ..now });
        // The phone's Back to normal leaves the room, which is a taste.
        let normal = Effects { speed: Some(1.0), transpose: Some(0), bass: Some(0), reverb: Some(0), room: None };
        assert_eq!(with_effects(now, normal), Tempo { pitch_follows: true, ..now.normal() });
        // As the phone's own tests read it.
        let told = json!({ "speed": 0.85, "keep_pitch": false, "transpose": 2, "bass": 30, "reverb": 55, "room": "hall" });
        assert_eq!(effects_body(now), told);
    }

    /// How many times a phone that counts at `counted` is told of a song, with a look every
    /// 100 ms at where it is, in ms: `at(looks)`.
    fn times_told(counted: f64, looks: u64, at: impl Fn(u64) -> u64) -> usize {
        let (start, mut got, mut told, mut times) = (Instant::now(), Got::default(), None::<Told>, 0);
        for n in 0..looks {
            let (now, pos) = (start + Duration::from_millis(n * 100), at(n));
            let since = got.to(pos, true, now);
            let body = Map::from_iter([("loading".to_owned(), since.is_none().into())]);
            if !told.as_ref().is_some_and(|t| t.holds(&body, pos, since, counted)) {
                told = Some(Told { body, pos, at: now });
                times += 1;
            }
        }
        times
    }

    #[test]
    fn a_song_at_any_speed_is_told_once() {
        for tenths in [5, 10, 15, 20] {
            assert_eq!(times_told(tenths as f64 / 10.0, 3000, |n| n * 10 * tenths), 1, "{tenths}");
        }
        // An older phone counts as at 1x, and is put right as it goes wrong.
        assert!(times_told(1.0, 600, |n| n * 150) >= 25);
        // Moved by someone.
        assert_eq!(times_told(1.0, 600, |n| n * 100 + if n < 300 { 0 } else { 30_000 }), 2);
    }

    #[test]
    fn a_stall_is_told_as_it_begins_and_as_it_ends() {
        for tenths in [10, 20] {
            // Nothing comes for 20 s, five seconds in.
            let at = |n: u64| (n.min(50) + n.saturating_sub(250)) * 10 * tenths;
            assert_eq!(times_told(tenths as f64 / 10.0, 600, at), 3, "{tenths}");
        }
        // Nor is a song that's paused heard.
        let (mut got, now) = (Got::default(), Instant::now());
        assert!(got.to(5000, false, now).is_none());
        assert_eq!(got.to(5000, true, now + STALLED * 2), Some(now + STALLED * 2));
    }

    #[test]
    fn the_queues_number_goes_with_its_songs() {
        let short = entries(10);
        assert_eq!(queue_number(&short, Some(1)), queue_number(&short, Some(9)));
        assert_ne!(queue_number(&short, Some(1)), queue_number(&short[1..], Some(1)));
        // A phone has only a part of a long one.
        let long = entries(2000);
        assert_eq!(queue_number(&long, Some(1)), queue_number(&long, Some(99)));
        assert_ne!(queue_number(&long, Some(1)), queue_number(&long, Some(100)));
        // What a double holds, for a reader that has numbers as those.
        assert!(queue_number(&long, None) < 1 << 53);
    }

    #[test]
    fn the_songs_sent_fit_in_a_message() {
        let songs = |of: &[Entry]| songs(of.iter().map(|e| &e.track));
        assert_eq!(songs(&entries(551)).len(), 551);
        let mut long = entries(20);
        for e in &mut long {
            e.track.title = "a".repeat(100_000);
        }
        let sent = songs(&long);
        assert!((5..20).contains(&sent.len()));
        assert!(Value::Array(sent.clone()).to_string().len() <= ITEMS);
        // From the front, so the current song's place among them holds.
        assert_eq!(sent[0]["id"], "00000000000");
    }

    #[test]
    fn a_song_sent_is_one_a_phone_could_send_back() {
        let song = Track { id: "dQw4w9WgXcQ".into(), title: "Song".into(), duration: Some(200), ..Default::default() };
        let back: Track = serde_json::from_value(songs([&song].into_iter()).remove(0)).unwrap();
        assert_eq!((back.id, back.title, back.duration), (song.id, song.title, song.duration));
    }

    #[test]
    fn whats_hidden_goes_over_and_comes_back() {
        let mut here = Hidden::default();
        here.songs.insert("dQw4w9WgXcQ".into());
        here.titles.insert("dQw4w9WgXcQ".into(), "Song".into());
        here.songs.insert("aaaaaaaaaaa".into());
        here.set_artist(&["UCofficial".into(), "UCmusic".into()], "Artist", true);
        let values = hidden_values(&here);
        assert_eq!(values["s:dQw4w9WgXcQ"], json!({ "title": "Song" }));
        assert_eq!(values["s:aaaaaaaaaaa"], json!({ "title": "" }));
        assert_eq!(values["a:UCmusic"], json!({ "name": "Artist", "main": "UCofficial" }));
        let mut there = Hidden::default();
        let items: Vec<Item> = values.into_iter().map(|(id, data)| sent(&id, data)).collect();
        take_hidden(&mut there, &items);
        assert_eq!(there, here);
        // And taken back, one by one.
        take_hidden(&mut there, &[deleted("s:dQw4w9WgXcQ"), deleted("s:aaaaaaaaaaa"), deleted("a:UCofficial")]);
        assert!(there.songs.is_empty() && there.titles.is_empty());
        // The artist's other id is still hidden, so they're still in the list.
        assert_eq!(there.artist_list(), [(&"UCmusic".to_owned(), "Artist")]);
        take_hidden(&mut there, &[deleted("a:UCmusic")]);
        assert_eq!(there, Hidden::default());
    }

    #[test]
    fn whats_hidden_elsewhere_is_made_fit_to_show() {
        let mut h = Hidden::default();
        take_hidden(&mut h, &[sent("s:dQw4w9WgXcQ", json!({ "title": 5 })), sent("a:UC1", json!({ "name": "A\u{202e}rtist\n", "main": "not an id" })), sent("a:UC2", json!([]))]);
        assert!(h.songs.contains("dQw4w9WgXcQ") && h.titles.is_empty());
        assert_eq!(h.artists["UC1"], ("Artist".to_owned(), "UC1".to_owned()));
        assert_eq!(h.artists["UC2"], (String::new(), "UC2".to_owned()));
    }

    #[test]
    fn the_sound_goes_over_as_its_saved() {
        let mut gains = [0.0; 10];
        gains[0] = 3.5;
        let values = sound_values(Eq { on: true, gains }, false, Normalize::Quiet);
        assert_eq!(values.keys().map(String::as_str).collect::<Vec<_>>(), crate::aerilink::SOUND);
        assert_eq!((&values["eq"], &values["eq_no_clip"], &values["normalize"]), (&json!("1"), &json!("0"), &json!("quiet")));
        assert_eq!(values["eq_gains"], "3.5,0,0,0,0,0,0,0,0,0");
        assert_eq!(super::super::parse_gains(values["eq_gains"].as_str().unwrap()), Some(gains));
    }

    #[test]
    fn the_settings_go_over_as_theyre_saved() {
        let values = setting_values(settings(true, 12));
        assert_eq!(values.keys().map(String::as_str).collect::<Vec<_>>(), crate::aerilink::SETTINGS);
        assert_eq!((&values["gapless"], &values["crossfade_secs"]), (&json!("1"), &json!("12")));
        assert_eq!(setting_values(settings(false, 12))["gapless"], "0");
        // What a settings file may hold is what may go over.
        for (id, value) in &values {
            assert!(super::super::settings_file::fits(id, value.as_str().unwrap()), "{id}");
        }
    }

    #[test]
    fn the_plays_go_over_by_their_id_and_their_hash() {
        let play = |id: &str, at: u64| crate::history::Play {
            song: crate::history::Song { id: id.into(), listed: None, title: format!("Song {id}"), artists: Vec::new(), album: None, length_ms: Some(200_000), art: None },
            started_ms: at,
            utc_offset_min: 0,
            heard_ms: 100_000,
            ended: "done".into(),
            ended_ms: None,
            context: None,
            account: None,
        };
        // One of a song that isn't on YouTube stays here.
        let here = play_items(vec![play("dQw4w9WgXcQ", 5), play("not a video id", 6)], 1);
        assert_eq!(here.items.keys().collect::<Vec<_>>(), [&"p:5:dQw4w9WgXcQ".to_owned()]);
        assert_eq!(here.hashes["p:5:dQw4w9WgXcQ"], play_hash("p:5:dQw4w9WgXcQ"));
        assert_eq!(here.changes, 1);
        // The same play of a song that's put differently hasn't changed.
        let mut other = play("dQw4w9WgXcQ", 5);
        other.song.title = "Another title".into();
        other.song.artists = vec![(None, "Someone".into())];
        assert_eq!(play_items(vec![other], 2).hashes, here.hashes);
        // What goes over is one of a phone's own: it reads the same play back.
        let play = play("dQw4w9WgXcQ", 5);
        assert_eq!(crate::history::Play::of(&here.items["p:5:dQw4w9WgXcQ"]), Some(play));
    }

    #[test]
    fn sources_that_couldnt_be_read_arent_taken_for_none() {
        // Whatever is known of them from before, which may be nothing yet.
        assert!(sources_lost(true, false, false) && sources_lost(true, false, true));
        assert!(sources_lost(false, false, true), "there were some");
        assert!(!sources_lost(false, false, false) && !sources_lost(false, true, true));
    }

    #[test]
    fn a_source_on_this_computer_stays_here() {
        let list = [source("https://a.example.com/x"), source("http://localhost:8080/"), source("http://192.168.1.20:8080/")];
        let values = source_values(&list);
        let ids = [hash("https://a.example.com/x"), hash("http://192.168.1.20:8080/")];
        assert_eq!(values.len(), 3);
        assert_eq!(values[ORDER], json!({ "ids": ids }));
        assert_eq!(values[&ids[0]], json!({ "url": "https://a.example.com/x", "name": "https://a.example.com/x" }));
        assert!(!values.values().any(|v| v.to_string().contains("localhost")));
        // None left is still an order, so nothing reads as deleted.
        assert_eq!(source_values(&[])[ORDER], json!({ "ids": [] }));
    }

    #[test]
    fn a_phones_order_leaves_the_others_in_their_places() {
        let [a, b, c, local] = ["https://a.example.com/", "https://b.example.com/", "https://c.example.com/", "http://localhost:1/"];
        let mut list: Vec<_> = [a, local, b, c].map(source).into();
        put_in_order(&mut list, &[hash(c), hash("https://unknown.example.com/"), hash(a), hash(b)]);
        assert_eq!(urls(&list), [c, local, a, b]);
        put_in_order(&mut list, &[]);
        assert_eq!(urls(&list), [c, local, a, b]);
        put_in_order(&mut list, &[hash(b), hash(c)]);
        assert_eq!(urls(&list), [b, local, a, c]);
    }

    #[test]
    fn last_here_is_said_in_the_largest_unit() {
        let now = 1_766_500_000;
        let said: Vec<String> = [0, 59, 60, 3599, 3600, 86_399, 86_400, 10 * 86_400].map(|ago| last_here(now - ago, now)).into();
        assert_eq!(said[0], said[1]);
        assert!(said[2].contains('1') && said[3].contains("59") && said[4].contains('1') && said[5].contains("23") && said[6].contains('1') && said[7].contains("10"), "{said:?}");
        // A clock that went back meanwhile.
        assert_eq!(last_here(now + 500, now), said[0]);
    }
}
