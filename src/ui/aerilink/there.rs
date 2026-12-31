//! Where the music plays when that may be a paired phone: whose turn it is, and what's shown
//! of the phone meanwhile. Only the deciding: what comes of it for the player, the queue and
//! the connection is in `place.rs`.

use std::time::{Duration, Instant};

use souvlaki::MediaControlEvent;

use crate::aerilink::{Cmd, There};
use crate::jam::is_video_id;
use crate::model::Track;
use crate::remote::RepeatMode;
use crate::ui::queue::added_block;

/// How long a phone has to take over what plays, once it was asked to.
pub(super) const COMES_IN: Duration = Duration::from_secs(15);
/// How long a phone that's gone stays the place: it may be back in a moment.
pub(super) const BACK_IN: Duration = Duration::from_secs(15);
/// How long it has to hand the music back.
pub(super) const GIVES_IN: Duration = Duration::from_secs(5);
/// How long it may be until the phone can be told to stop, once the music is back.
const STOPS_IN: Duration = Duration::from_secs(5 * 60);
/// How long something asked of it is shown before it says that it's so.
const PATIENCE: Duration = Duration::from_secs(4);
/// A new queue may take it longer: the message is a large one.
const NEW_QUEUE: Duration = Duration::from_secs(10);
/// How long a queue waits for a radio's songs, or a playlist's, before it goes without them.
const RADIO_IN: Duration = Duration::from_secs(3);
const REST_IN: Duration = Duration::from_millis(1200);
/// A volume being dragged is sent this often.
const VOLUME_EVERY: Duration = Duration::from_millis(100);
/// How long the phone may take to answer: longer, and its connection is as good as gone, which
/// the network itself may not say for most of a minute. A new queue is a large message.
const ANSWERS_IN: Duration = Duration::from_secs(3);
const QUEUE_ANSWERED_IN: Duration = Duration::from_secs(5);
/// While it plays it says where the song is every ten seconds. Quiet for this long, it's asked
/// whether it's there, so that takes ten at most to be noticed.
const QUIET: Duration = Duration::from_secs(7);
/// How long before its queue is asked for again, when what came doesn't have the song in it.
const ASK_AGAIN: Duration = Duration::from_secs(5);
/// How long a phone has to have sounded before a pause or stop from outside the app goes on to
/// it. A headset on both may pause this computer as the phone starts to sound, which would stop
/// it there at once.
const SOUNDS_FIRST: Duration = Duration::from_secs(3);

/// The phone that was asked to take over what plays.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Call {
    serial: u64,
    id: String,
    pub(super) name: String,
    until: Instant,
    /// It says when it plays, and is shown as the place from the click on.
    pub(super) shown: bool,
}

/// What a phone plays, as it's shown here.
pub(super) struct View {
    /// What it last said, and when.
    said: There,
    said_at: Instant,
    /// What's shown: that, or what was asked for since would make of it. `pos` was so at `at`.
    pub(super) shown: There,
    pub(super) at: Instant,
    /// The last command that isn't in what it said yet, and how long it's waited for.
    waiting: u64,
    until: Instant,
    /// A volume that isn't sent yet.
    turning: Option<f32>,
    turned: Option<Instant>,
}

impl Call {
    pub(super) fn is(&self, serial: u64) -> bool {
        self.serial == serial
    }
}

impl View {
    pub(super) fn new(said: There, at: Instant) -> Self {
        Self { shown: said.clone(), said, said_at: at, at, waiting: 0, until: at, turning: None, turned: None }
    }

    /// Where the song is by `now`.
    pub(super) fn pos(&self, now: Instant) -> Duration {
        counted(&self.shown, self.at, now)
    }

    /// What it plays now, as it says. What was asked of it after that stays as it's shown.
    pub(super) fn hear(&mut self, said: There, now: Instant) {
        let news = said.cmd >= self.waiting || now >= self.until;
        (self.said, self.said_at) = (said, now);
        if news {
            self.take_word();
        }
    }

    /// Its song is at `pos`.
    pub(super) fn tick(&mut self, pos: Duration, now: Instant) {
        (self.said.pos, self.said_at) = (pos, now);
        if self.waiting == 0 {
            (self.shown.pos, self.at) = (pos, now);
        }
    }

    fn take_word(&mut self) {
        self.waiting = 0;
        (self.shown, self.at) = (self.said.clone(), self.said_at);
        if let Some(v) = self.turning {
            self.shown.volume = v;
        }
    }

    /// `cmd` was asked of it as number `n`: it's shown as done.
    fn ask(&mut self, n: u64, cmd: &Cmd, now: Instant) {
        let (pos, s) = (self.pos(now), &mut self.shown);
        s.pos = pos;
        match cmd {
            Cmd::Play => s.playing = true,
            Cmd::Pause { .. } => (s.playing, s.loading) = (false, false),
            Cmd::Seek(at) => s.pos = *at,
            Cmd::Volume(v) => s.volume = *v,
            Cmd::Like(on) => (s.liked, s.disliked) = (*on, s.disliked && !on),
            Cmd::Dislike(on) => (s.disliked, s.liked) = (*on, s.liked && !on),
            Cmd::Repeat(mode) => s.repeat = *mode,
            Cmd::Shuffle => s.shuffle = !s.shuffle,
            // Which song that is, it knows best. The queue's own are `Away::command`'s.
            Cmd::Next | Cmd::Prev | Cmd::Jump { .. } | Cmd::Remove { .. } | Cmd::Move { .. } | Cmd::Add { .. } => {}
            // No phone is asked for these.
            Cmd::Effects(_) => {}
        }
        self.at = now;
        self.wait(n, now + PATIENCE);
    }

    fn wait(&mut self, n: u64, until: Instant) {
        self.waiting = n;
        self.until = until;
    }

    /// Another song is asked for: it loads there.
    fn load(&mut self, track: Option<Track>, index: usize, pos: Duration, now: Instant) {
        let s = &mut self.shown;
        s.dur = track.as_ref().and_then(|t| t.duration).map_or(Duration::ZERO, |d| Duration::from_secs(d.into()));
        (s.track, s.index, s.pos, s.playing, s.loading) = (track, index, pos, false, true);
        (s.liked, s.disliked) = (false, false);
        self.at = now;
    }

    /// It won't do number `n`: what it said last is so again.
    fn refused(&mut self, n: u64) {
        if self.waiting == n {
            self.take_word();
        }
    }

    /// What it never said to be so isn't shown any longer.
    pub(super) fn settle(&mut self, now: Instant) {
        if self.waiting > 0 && now >= self.until {
            self.take_word();
        }
    }

    /// The volume was turned here.
    pub(super) fn turn(&mut self, v: f32) {
        self.shown.volume = v;
        self.turning = Some(v);
    }

    /// The volume to send now, if one is due.
    pub(super) fn volume_due(&mut self, now: Instant) -> Option<f32> {
        if self.turned.is_some_and(|t| now < t + VOLUME_EVERY) {
            return None;
        }
        let v = self.turning.take()?;
        self.turned = Some(now);
        Some(v)
    }
}

fn counted(there: &There, at: Instant, now: Instant) -> Duration {
    let on = if there.playing && !there.loading { now.saturating_duration_since(at).mul_f64(there.speed.max(0.0)) } else { Duration::ZERO };
    let pos = there.pos + on;
    if there.dur.is_zero() { pos } else { pos.min(there.dur) }
}

/// Since when a phone has been sounding without a break, by its own word. A new connection
/// starts with none.
#[derive(Clone, Copy, Default)]
pub(super) struct Sounding(Option<Instant>);

impl Sounding {
    /// It said what it plays, heard at `now`.
    pub(super) fn hear(&mut self, said: &There, now: Instant) {
        self.0 = (said.playing && !said.loading).then(|| self.0.unwrap_or(now));
    }

    /// It says nothing while it isn't the place, so a start heard before counts from `now`.
    pub(super) fn restart(&mut self, now: Instant) {
        self.0 = self.0.map(|_| now);
    }

    /// How long it has by `now`. `None`: it doesn't.
    pub(super) fn lasted(&self, now: Instant) -> Option<Duration> {
        self.0.map(|since| now.saturating_duration_since(since))
    }

    /// Whether `ev`, from outside the app, isn't to reach it. A pause is of no use to one that
    /// seems paused either: it may have just started there, a headset being quicker than its word.
    pub(super) fn drops(&self, ev: &MediaControlEvent, now: Instant) -> bool {
        matches!(ev, MediaControlEvent::Pause | MediaControlEvent::Stop) && self.lasted(now).is_none_or(|t| t < SOUNDS_FIRST)
    }
}

/// Whether there's a song at all. One that only exists on the phone comes without its name.
pub(super) fn has_song(there: &There) -> bool {
    there.track.is_some() || there.playing || there.loading || there.count > 0
}

/// What's here as a phone is picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Waits {
    Nothing,
    /// What that phone played as its connection was lost, paused.
    Theirs,
    /// Last session's queue, paused: nothing was played or added here since the app started.
    Restored,
    /// What was played here.
    Own,
}

/// Whether a phone that's picked is shown with what it has, rather than given what's here.
/// Last session's queue doesn't stop what it plays, but goes to one that plays nothing.
pub(super) fn as_it_is(there: &There, here: Waits) -> bool {
    has_song(there)
        && match here {
            Waits::Nothing | Waits::Theirs => true,
            Waits::Restored => there.playing || there.loading,
            Waits::Own => false,
        }
}

/// A phone's queue as far as it's known here: each song with its place in the whole of it.
#[derive(Clone, Default)]
pub(super) struct Songs {
    /// The queue's number there. 0: it isn't known, as it was changed here since.
    pub(super) number: u64,
    pub(super) items: Vec<(usize, Track)>,
}

impl Songs {
    fn at(&self, place: usize) -> Option<&Track> {
        self.items.iter().find(|(p, _)| *p == place).map(|(_, t)| t)
    }

    /// The song at `from` goes, and those after it move up.
    fn remove(&mut self, from: usize) -> Option<Track> {
        let i = self.items.iter().position(|(p, _)| *p == from)?;
        let (_, track) = self.items.remove(i);
        for (p, _) in &mut self.items {
            *p -= usize::from(*p > from);
        }
        Some(track)
    }

    fn insert(&mut self, to: usize, track: Track) {
        for (p, _) in &mut self.items {
            *p += usize::from(*p >= to);
        }
        let i = self.items.partition_point(|(p, _)| *p < to);
        self.items.insert(i, (to, track));
    }
}

/// A queue to be played on the phone, not sent yet.
pub(super) struct Giving {
    pub(super) at: Duration,
    since: Instant,
}

impl Giving {
    /// Whether it goes out now, while a radio's or a playlist's songs may still be coming.
    pub(super) fn ready(&self, radio: bool, rest: bool, now: Instant) -> bool {
        let wait = if radio { RADIO_IN } else if rest { REST_IN } else { Duration::ZERO };
        now >= self.since + wait
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Reach {
    On(u64),
    Lost { until: Instant },
}

/// The phone the music plays on: it's shown and controlled here.
pub(super) struct Away {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) reach: Reach,
    pub(super) view: View,
    pub(super) songs: Songs,
    /// `songs` changed since they were last put in the queue here.
    pub(super) fresh: bool,
    /// The queue's number it was last asked for by, and when. None: no answer is awaited, or
    /// what was asked is of no use any more.
    asked: Option<(u64, Instant)>,
    answered: bool,
    /// The last command that changes the queue there.
    changed: u64,
    /// The music is wanted back: the number it was asked for by, and how long that may take.
    pub(super) taking: Option<(u64, Instant)>,
    pub(super) giving: Option<Giving>,
    /// What was there before the queue sent as this number, in case it isn't taken.
    before: Option<(u64, Songs)>,
    /// When it last said anything.
    heard: Instant,
    /// Something was asked of it since, and is to be answered by then.
    answer_by: Option<Instant>,
    /// The number it was last asked by whether it's there.
    probe: u64,
    /// The songs added by hand that are still to come there, in their order, as far as it's
    /// known here. `true`: it doesn't know that one was, which went to it with a queue.
    added: Vec<(String, bool)>,
}

/// Whether the phone that's shown is still there.
#[derive(Debug, PartialEq)]
pub(super) enum Pulse {
    Fine,
    /// It's to be asked, at this connection.
    Ask(u64),
    /// It isn't: this connection is dead.
    Gone(u64),
}

impl Away {
    pub(super) fn new(id: String, name: String, serial: u64, view: View, songs: Songs, now: Instant) -> Self {
        Self { id, name, reach: Reach::On(serial), view, songs, fresh: true, asked: None, answered: false, changed: 0, taking: None, giving: None, before: None, heard: now, answer_by: None, probe: 0, added: Vec::new() }
    }

    /// It said something, whatever it was.
    pub(super) fn heard(&mut self, now: Instant) {
        (self.heard, self.answer_by) = (now, None);
    }

    fn expect(&mut self, by: Instant) {
        self.answer_by = Some(self.answer_by.map_or(by, |t| t.min(by)));
    }

    /// It's asked whether it's there, as number `n`.
    pub(super) fn probed(&mut self, n: u64, now: Instant) {
        self.probe = n;
        self.expect(now + ANSWERS_IN);
    }

    pub(super) fn is_probe(&self, n: u64) -> bool {
        self.probe == n
    }

    /// When it's to be asked whether it's there. Only while it plays: paused, it may sleep, and
    /// it's woken by what is asked of it only.
    fn ask_at(&self) -> Option<Instant> {
        let s = &self.view.shown;
        (self.answer_by.is_none() && (s.playing || s.loading)).then(|| self.heard + QUIET)
    }

    pub(super) fn pulse(&self, now: Instant) -> Pulse {
        // The music that's wanted back has a limit of its own.
        let Some(serial) = self.serial().filter(|_| self.taking.is_none()) else { return Pulse::Fine };
        if self.answer_by.is_some_and(|t| now >= t) {
            Pulse::Gone(serial)
        } else if self.ask_at().is_some_and(|t| now >= t) {
            Pulse::Ask(serial)
        } else {
            Pulse::Fine
        }
    }

    pub(super) fn serial(&self) -> Option<u64> {
        match self.reach {
            Reach::On(serial) => Some(serial),
            Reach::Lost { .. } => None,
        }
    }

    /// Where `cmd`, about to be sent as number `n`, can be: not while the phone is gone, nor
    /// while a new queue is on its way to it.
    pub(super) fn takes_commands(&self) -> Option<u64> {
        self.serial().filter(|_| self.giving.is_none())
    }

    /// The songs added by hand that are still to come, by id.
    pub(super) fn added_to_come(&self) -> Vec<String> {
        self.added.iter().map(|(id, _)| id.clone()).collect()
    }

    /// A queue goes to it with `ids` added by hand next: it's only told of the songs.
    pub(super) fn added_with_queue(&mut self, ids: Vec<String>) {
        self.added = ids.into_iter().map(|id| (id, true)).collect();
    }

    /// The marks as they are, to put back after adds that aren't ones to wait behind.
    pub(super) fn marks(&self) -> Vec<(String, bool)> {
        self.added.clone()
    }

    pub(super) fn keep_marks(&mut self, marks: Vec<(String, bool)>) {
        self.added = marks;
    }

    /// The place songs added at the end of the queue go to: how many there are now, which is
    /// the last place once one more is in. `None`: a jam's guest only asks its host, and
    /// can't move songs.
    pub(super) fn end_for_adds(&self) -> Option<usize> {
        (!self.view.shown.jam).then_some(self.view.shown.count)
    }

    /// What adds `track` at the place `to`. The phone's own `add` puts it near the front, so
    /// it goes in next and then moves there.
    pub(super) fn adds_at_end(&self, track: Track, to: usize) -> Vec<Cmd> {
        let from = self.view.shown.index + 1;
        let id = track.id.clone();
        vec![Cmd::Add { track: Box::new(track), next: true }, Cmd::Move { from, to, id }]
    }

    /// Whether the song playing is where it belongs in the songs known here.
    fn knows_its_songs(&self) -> bool {
        let s = &self.view.shown;
        self.songs.at(s.index).is_some_and(|t| s.track.as_ref().is_none_or(|c| c.id == t.id))
    }

    /// Where the songs added by hand end among those after the current one, leaving out the
    /// one at `but`: how many places past the current one. See `added_block`.
    fn added_end(&self, but: Option<usize>) -> usize {
        let index = self.view.shown.index;
        let to_come = self.songs.items.iter().filter(|(p, _)| *p > index && Some(*p) != but).map(|(_, t)| t.id.as_str());
        let added: Vec<&str> = self.added.iter().map(|(id, _)| id.as_str()).collect();
        added_block(to_come, &added).1
    }

    /// What adds `track` after the songs added by hand before it. The phone does that by
    /// itself, except for those it doesn't know were: then it goes in next, and moves down.
    pub(super) fn adds_in_order(&self, track: Track) -> Vec<Cmd> {
        // A jam's guest only asks its host, and can't move songs.
        if self.view.shown.jam || !self.added.iter().any(|(_, unknown)| *unknown) {
            return vec![Cmd::Add { track: Box::new(track), next: false }];
        }
        let end = if self.knows_its_songs() { self.added_end(None) } else { self.added.len() };
        self.adds_at_end(track, self.view.shown.index + 1 + end)
    }

    /// Songs added by hand that have played, or are gone, aren't waiting any more. Looked at
    /// only when the queue here is the one the phone has.
    fn prune_added(&mut self) {
        if self.songs.number == 0 || self.songs.number != self.view.shown.queue {
            return;
        }
        let index = self.view.shown.index;
        let to_come = || self.songs.items.iter().filter(move |(p, _)| *p > index).map(|(_, t)| t.id.as_str());
        // The first of them plays now, so it isn't waiting, though the same song may be further
        // down. Not if it's also next: then that's the one added.
        if let Some(playing) = &self.view.shown.track
            && self.added.first().is_some_and(|(id, _)| *id == playing.id)
            && to_come().next() != Some(playing.id.as_str())
        {
            self.added.remove(0);
        }
        let added: Vec<&str> = self.added.iter().map(|(id, _)| id.as_str()).collect();
        let mut found = added_block(to_come(), &added).0.into_iter();
        self.added.retain(|_| found.next() == Some(true));
    }

    /// `cmd` is sent as number `n`: it shows here at once.
    pub(super) fn command(&mut self, n: u64, cmd: &Cmd, now: Instant) {
        self.view.ask(n, cmd, now);
        self.expect(now + ANSWERS_IN);
        match cmd {
            Cmd::Jump { index, .. } => {
                let track = self.songs.at(*index).cloned();
                self.view.load(track, *index, Duration::ZERO, now);
                return;
            }
            Cmd::Remove { index, id } => {
                // Not for the same song further down.
                let cur = self.view.shown.index;
                if *index > cur
                    && (!self.knows_its_songs() || *index <= cur + self.added_end(None))
                    && let Some(i) = self.added.iter().position(|(a, _)| a == id)
                {
                    self.added.remove(i);
                }
                self.songs.remove(*index);
                let s = &mut self.view.shown;
                s.index -= usize::from(s.index > *index);
                s.count = s.count.saturating_sub(1);
            }
            Cmd::Move { from, to, id } => {
                if let Some(track) = self.songs.remove(*from) {
                    self.songs.insert(*to, track);
                }
                let index = &mut self.view.shown.index;
                *index = match *index {
                    i if i == *from => *to,
                    i if *from < i && *to >= i => i - 1,
                    i if *from > i && *to <= i => i + 1,
                    i => i,
                };
                let next = *index + 1;
                // It stays one added by hand if it's still with those, and is one if it's moved
                // to play next.
                let was = self.added.iter().position(|(a, _)| a == id).map(|i| (i, self.added.remove(i).1));
                if *to == next {
                    self.added.insert(0, (id.clone(), was.is_some_and(|(_, unknown)| unknown)));
                } else if let Some((i, unknown)) = was
                    && *to > next
                {
                    let end = self.added_end(Some(*to));
                    if !self.knows_its_songs() || *to <= next + end {
                        let at = if *to == next + end { self.added.len() } else { i.min(self.added.len()) };
                        self.added.insert(at, (id.clone(), unknown));
                    }
                }
            }
            // A jam's guest asks its host, who says where it goes.
            Cmd::Add { .. } if self.view.shown.jam => {}
            Cmd::Add { track, next: true } => {
                let s = &mut self.view.shown;
                self.songs.insert(s.index + 1, (**track).clone());
                s.count += 1;
                self.added.insert(0, (track.id.clone(), false));
            }
            // Where it goes, the phone knows.
            Cmd::Add { track, next: false } => self.added.push((track.id.clone(), false)),
            // The order is another one, which only the phone knows.
            Cmd::Shuffle => self.added.clear(),
            _ => return,
        }
        self.changed = n;
        self.songs.number = 0;
        self.fresh = true;
    }

    /// A new queue, `songs`, was sent as number `n`, to start with the one at `index`.
    pub(super) fn gave(&mut self, n: u64, songs: Vec<Track>, index: usize, pos: Duration, now: Instant) {
        self.giving = None;
        self.added.clear();
        let count = songs.len();
        let songs = Songs { number: 0, items: songs.into_iter().enumerate().collect() };
        let track = songs.at(index).cloned();
        let old = std::mem::replace(&mut self.songs, songs);
        // The first one that was, if that wasn't taken either.
        self.before = Some((n, self.before.take().map_or(old, |(_, first)| first)));
        self.view.load(track, index, pos, now);
        self.view.shown.count = count;
        self.view.wait(n, now + NEW_QUEUE);
        self.expect(now + QUEUE_ANSWERED_IN);
        self.changed = n;
        self.fresh = true;
    }

    /// Something else is to play there, from `at`, once it's known what comes after it.
    pub(super) fn give(&mut self, track: Track, at: Duration, now: Instant) {
        self.giving = Some(Giving { at, since: now });
        self.view.load(Some(track), 0, at, now);
        // Nothing it says until then is about this.
        self.view.wait(u64::MAX, now + RADIO_IN + NEW_QUEUE);
    }

    pub(super) fn hear(&mut self, said: There, now: Instant) {
        if self.before.as_ref().is_some_and(|(n, _)| said.cmd >= *n) {
            self.before = None;
        }
        self.view.hear(said, now);
        self.prune_added();
    }

    /// Its queue came. Not taken if it was changed from here since: it's asked for again.
    pub(super) fn songs(&mut self, number: u64, items: Vec<(usize, Track)>) {
        self.answered = true;
        if self.view.said.cmd < self.changed || self.giving.is_some() {
            self.asked = None;
            return;
        }
        self.songs = Songs { number, items };
        self.fresh = true;
        self.prune_added();
    }

    /// Whether its queue is to be asked for now.
    pub(super) fn wants_songs(&mut self, now: Instant) -> bool {
        if self.serial().is_none() || self.giving.is_some() || self.view.said.cmd < self.changed || self.view.waiting > 0 {
            return false;
        }
        let said = &self.view.said;
        let here = self.songs.number == said.queue && said.track.as_ref().is_none_or(|t| self.songs.at(said.index).is_some_and(|s| s.id == t.id));
        // Another question once there's an answer, and one that didn't help isn't asked over and over.
        let wait = match self.asked {
            Some((number, at)) if number == said.queue || !self.answered => now < at + ASK_AGAIN,
            _ => false,
        };
        if here || wait || !has_song(said) {
            return false;
        }
        self.asked = Some((said.queue, now));
        self.answered = false;
        true
    }

    /// It did number `n`, or not (`refused`). True if that was a whole queue it didn't take.
    pub(super) fn refused(&mut self, n: u64) -> bool {
        if n == self.changed {
            // Whatever it has now is asked for.
            self.changed = 0;
            self.songs.number = 0;
            self.asked = None;
        }
        let queue = self.before.take_if(|(sent, _)| *sent == n).map(|(_, songs)| songs);
        let lost = queue.is_some();
        if let Some(songs) = queue {
            self.songs = songs;
            self.fresh = true;
        }
        self.view.refused(n);
        lost
    }

    /// The songs to show, each with its place there, and which of them plays. The one playing
    /// is always among them, as `unnamed` if it only exists on the phone, and it's the only one
    /// while the rest aren't known. `None`: nothing plays there.
    pub(super) fn arranged(&self, hide_explicit: bool, unnamed: impl FnOnce() -> Track) -> Option<(Vec<(usize, Track)>, usize)> {
        let s = &self.view.shown;
        if !has_song(s) {
            return None;
        }
        let current = s.track.clone().unwrap_or_else(unnamed);
        let known = self.songs.at(s.index).map_or(self.songs.number != 0 && self.songs.number == s.queue, |t| t.id == current.id);
        let mut items: Vec<(usize, Track)> = if known {
            self.songs.items.iter().filter(|(p, t)| *p != s.index && !(hide_explicit && t.explicit)).cloned().collect()
        } else {
            Vec::new()
        };
        let i = items.partition_point(|(p, _)| *p < s.index);
        items.insert(i, (s.index, current));
        Some((items, i))
    }

    /// When something here is due by itself.
    pub(super) fn wake(&self) -> Option<Instant> {
        let v = &self.view;
        [
            match self.reach {
                Reach::Lost { until } => Some(until),
                Reach::On(_) => None,
            },
            self.taking.map(|(_, until)| until),
            self.answer_by.or_else(|| self.ask_at()).filter(|_| self.serial().is_some() && self.taking.is_none()),
            (v.waiting > 0).then_some(v.until),
            v.turning.and(v.turned).map(|t| t + VOLUME_EVERY),
            // Looked at again and again while it waits for its songs.
            self.giving.as_ref().map(|g| g.since),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

/// The music came back, and still plays on the phone until it does here: then it's told to
/// stop, also if that's after its connection was lost for a while.
#[derive(Debug)]
pub(super) struct Handing {
    id: String,
    serial: Option<u64>,
    until: Instant,
    /// It couldn't be played here: the phone goes on, until something does play here.
    pub(super) failed: bool,
    /// It isn't shown here any more, and knows.
    unwatched: bool,
    /// It's to stop: that's for its next connection, if it has none.
    here: bool,
}

/// What a phone that handed the music back is to be told.
#[derive(Debug, PartialEq)]
pub(super) enum Hand {
    Nothing,
    /// The phone at that connection plays on, unwatched.
    GoOn(u64),
    /// It's to stop, the music being here.
    Stop(u64),
    /// It's been too long: that's its own by now.
    Over,
}

impl Handing {
    pub(super) fn new(id: String, serial: u64, now: Instant) -> Self {
        Self { id, serial: Some(serial), until: now + STOPS_IN, failed: false, unwatched: false, here: false }
    }

    /// `started`: something plays here. `waits`: a song does, for Play.
    pub(super) fn step(&mut self, started: bool, waits: bool, now: Instant) -> Hand {
        self.here |= started || (waits && !self.failed);
        match self.serial {
            _ if now >= self.until => Hand::Over,
            Some(serial) if self.here => Hand::Stop(serial),
            Some(serial) if self.failed && !self.unwatched => {
                self.unwatched = true;
                Hand::GoOn(serial)
            }
            _ => Hand::Nothing,
        }
    }
}

/// What becomes of the place when one on this computer, or a speaker, is picked.
#[derive(Debug, PartialEq)]
pub(super) enum Picked {
    /// It is already.
    Here,
    /// A phone was asked to take over: it isn't to any more.
    CalledOff,
    /// The phone at `serial` is to be asked for the music.
    Ask { serial: u64 },
    /// There's no phone to ask.
    Gone,
}

/// Where the music plays. Only one is ever the place: here, unless there's an `away`.
#[derive(Default)]
pub(super) struct Where {
    pub(super) called: Option<Call>,
    /// It was called off: until then, that phone doesn't get the music by having been called.
    off: Option<(u64, Instant)>,
    pub(super) away: Option<Away>,
    pub(super) handing: Option<Handing>,
    /// The phone whose music waits here since its connection was lost, and the play that is.
    pub(super) left: Option<(String, u64)>,
}

impl Where {
    /// Whether the phone at `serial` is to be asked, which it isn't again while it's on its way.
    pub(super) fn call(&mut self, serial: u64, id: &str, name: &str, shown: bool, now: Instant) -> bool {
        let new = self.called.as_ref().is_none_or(|c| c.serial != serial);
        if new {
            self.called = Some(Call { serial, id: id.to_owned(), name: name.to_owned(), until: now + COMES_IN, shown });
            self.off = None;
        }
        new
    }

    /// It won't come: its name.
    pub(super) fn stays(&mut self, serial: u64) -> Option<String> {
        self.called.take_if(|c| c.serial == serial).map(|c| c.name)
    }

    /// It didn't come in time: its name.
    pub(super) fn late(&mut self, now: Instant) -> Option<String> {
        self.called.take_if(|c| now >= c.until).map(|c| c.name)
    }

    /// A phone asks for the music. `false`: it doesn't get it.
    pub(super) fn may_take(&self, serial: u64, now: Instant) -> bool {
        self.away.is_none() && !self.is_off(serial, now)
    }

    /// It got it. One that says when it plays is still on its way until then.
    pub(super) fn took(&mut self) {
        self.called.take_if(|c| !c.shown);
    }

    fn is_off(&self, serial: u64, now: Instant) -> bool {
        self.off.is_some_and(|(s, until)| s == serial && now < until)
    }

    /// The phone at `serial` says the music plays there now. `false`: it's not to, as a place
    /// here was picked meanwhile, and is told so.
    pub(super) fn moved(&mut self, serial: u64, now: Instant) -> bool {
        if self.is_off(serial, now) {
            self.off = None;
            return false;
        }
        self.called = None;
        self.handing = None;
        true
    }

    /// What `serial`'s phone does isn't shown any more, and the place is here: the one it was.
    pub(super) fn here(&mut self) -> Option<Away> {
        self.called = None;
        self.away.take()
    }

    /// A place on this computer, or a speaker, was picked.
    pub(super) fn picked(&mut self, now: Instant) -> Picked {
        if let Some(c) = self.called.take() {
            if c.shown {
                self.off = Some((c.serial, now + COMES_IN));
                return Picked::CalledOff;
            }
            // It comes all the same, as it always did.
            self.called = Some(c);
        }
        match &self.away {
            None => Picked::Here,
            Some(a) if a.taking.is_some() => Picked::Here,
            Some(a) => match a.reach {
                // A queue that hasn't gone out yet doesn't need to come back.
                Reach::On(serial) if a.giving.is_none() => Picked::Ask { serial },
                _ => Picked::Gone,
            },
        }
    }

    /// The connection `serial` ended. `forgotten`: the phone isn't paired any more. Whether
    /// it's to be the place no longer.
    pub(super) fn closed(&mut self, serial: u64, forgotten: bool, now: Instant) -> bool {
        if let Some(h) = self.handing.as_mut().filter(|h| h.serial == Some(serial)) {
            h.serial = None;
        }
        let Some(away) = self.away.as_mut().filter(|a| a.reach == Reach::On(serial)) else { return false };
        away.reach = Reach::Lost { until: now + BACK_IN };
        // It may never have been asked.
        forgotten || away.taking.take().is_some()
    }

    /// The phone `id` connected as `serial`. Whether it's the place, and is to be told so.
    pub(super) fn opened(&mut self, id: &str, serial: u64, now: Instant) -> bool {
        if let Some(c) = self.called.as_mut().filter(|c| c.id == id) {
            c.serial = serial;
        }
        if let Some(h) = self.handing.as_mut().filter(|h| h.id == id) {
            h.serial = Some(serial);
        }
        let Some(away) = self.away.as_mut().filter(|a| a.id == id) else { return false };
        away.reach = Reach::On(serial);
        away.heard(now);
        (away.probe, away.answer_by) = (0, None);
        // What was asked of it before is numbered apart from what will be.
        (away.taking, away.asked, away.answered, away.changed, away.before) = (None, None, false, 0, None);
        away.songs.number = 0;
        if away.giving.is_none() {
            away.view.take_word();
        }
        true
    }

    /// The phone has been gone, or silent about handing the music back, for too long: whether
    /// the place is here again without it.
    pub(super) fn given_up(&self, now: Instant) -> bool {
        self.away.as_ref().is_some_and(|a| {
            let lost = matches!(a.reach, Reach::Lost { until } if now >= until);
            lost || a.taking.is_some_and(|(_, until)| now >= until)
        })
    }

    /// When something here is due by itself.
    pub(super) fn wake(&self) -> Option<Instant> {
        [self.called.as_ref().map(|c| c.until), self.away.as_ref().and_then(Away::wake)].into_iter().flatten().min()
    }
}

/// `songs` as a phone can play them, and the place of the one at `index` among those.
/// `None`: that one it can't, as it's a file on this computer.
pub(super) fn playable(songs: Vec<Track>, index: usize) -> Option<(Vec<Track>, usize)> {
    if !songs.get(index).is_some_and(|t| is_video_id(&t.id)) {
        return None;
    }
    let before = songs[..index].iter().filter(|t| is_video_id(&t.id)).count();
    Some((songs.into_iter().filter(|t| is_video_id(&t.id)).collect(), before))
}

/// What's shown of a phone that just took over a song from here, until it says so itself.
pub(super) fn as_here(track: Option<Track>, (index, count): (usize, usize), playing: bool, pos: Duration, dur: Duration, volume: f32) -> There {
    There {
        track,
        index,
        count,
        playing,
        loading: false,
        pos,
        dur,
        liked: false,
        disliked: false,
        repeat: RepeatMode::Off,
        shuffle: false,
        volume,
        jam: false,
        queue: 0,
        speed: 1.0,
        cmd: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    fn song(n: usize) -> Track {
        Track { id: format!("{n:011}"), title: format!("Song {n}"), duration: Some(200), ..Default::default() }
    }

    /// A phone playing song `index` of 10, at 0:30, its queue being number 7.
    fn state(index: usize, cmd: u64) -> There {
        There { queue: 7, cmd, ..as_here(Some(song(index)), (index, 10), true, S * 30, S * 200, 0.5) }
    }

    fn away(now: Instant) -> Away {
        let songs = Songs { number: 7, items: (0..10).map(|i| (i, song(i))).collect() };
        Away::new("aa".into(), "Pocket".into(), 1, View::new(state(3, 0), now), songs, now)
    }

    fn at(now: Instant) -> Where {
        Where { away: Some(away(now)), ..Where::default() }
    }

    fn unnamed() -> Track {
        Track { title: "A song".into(), ..Default::default() }
    }

    /// The numbers of the songs shown, and which plays.
    fn shown(a: &Away) -> (Vec<usize>, usize) {
        let (items, i) = a.arranged(false, unnamed).unwrap();
        (items.iter().map(|(_, t)| t.id.parse().unwrap()).collect(), i)
    }

    const MS: Duration = Duration::from_millis(1);

    /// Whether a pause from outside is dropped at `now`.
    fn drops(s: &Sounding, now: Instant) -> bool {
        s.drops(&MediaControlEvent::Pause, now)
    }

    fn heard(said: &There, now: Instant) -> Sounding {
        let mut s = Sounding::default();
        s.hear(said, now);
        s
    }

    #[test]
    fn an_outside_pause_waits_until_the_phone_has_sounded_a_while() {
        let now = Instant::now();
        // The first it says already has it playing.
        let s = heard(&state(3, 0), now);
        assert!(drops(&s, now));
        assert!(drops(&s, now + SOUNDS_FIRST - MS));
        assert!(!drops(&s, now + SOUNDS_FIRST));
        assert_eq!(SOUNDS_FIRST, S * 3);
    }

    #[test]
    fn an_outside_pause_is_dropped_while_the_phone_isnt_sounding() {
        let now = Instant::now();
        let paused = There { playing: false, ..state(3, 0) };
        let loading = There { loading: true, ..state(3, 0) };
        // Loading, paused with nothing asked of it, or nothing heard of it yet.
        for s in [heard(&loading, now), heard(&paused, now), Sounding::default()] {
            assert!(drops(&s, now + S * 60));
            assert!(s.drops(&MediaControlEvent::Stop, now + S * 60));
        }
    }

    #[test]
    fn a_pause_quicker_than_the_phones_word_is_dropped() {
        let now = Instant::now();
        let mut s = heard(&There { playing: false, ..state(3, 0) }, now);
        // Play was pressed on the phone, and the pause is here first.
        assert!(drops(&s, now + S * 10));
        s.hear(&state(3, 0), now + S * 10);
        assert!(drops(&s, now + S * 13 - MS));
        assert!(!drops(&s, now + S * 13));
    }

    #[test]
    fn each_start_is_waited_for_but_not_the_next_song() {
        let (now, plays) = (Instant::now(), state(3, 0));
        let mut s = heard(&plays, now);
        // The next song, without a gap.
        s.hear(&state(4, 0), now + S * 10);
        assert!(!drops(&s, now + S * 10));
        for gap in [There { playing: false, ..plays.clone() }, There { loading: true, ..plays.clone() }] {
            s.hear(&gap, now + S * 20);
            s.hear(&plays, now + S * 30);
            // Said once more, the start stays where it was.
            s.hear(&plays, now + S * 32);
            assert!(drops(&s, now + S * 33 - MS));
            assert!(!drops(&s, now + S * 33));
        }
    }

    #[test]
    fn a_phone_thats_the_place_anew_is_waited_for_again() {
        let (now, plays) = (Instant::now(), state(3, 0));
        // It said it plays a minute ago, then the music was here, and now it's there again.
        let mut s = heard(&plays, now);
        s.restart(now + S * 60);
        s.hear(&plays, now + S * 61);
        assert!(drops(&s, now + S * 63 - MS));
        assert!(!drops(&s, now + S * 63));
        // One that wasn't sounding isn't taken to be.
        let mut s = Sounding::default();
        s.restart(now);
        assert_eq!(s.lasted(now + S * 60), None);
    }

    #[test]
    fn only_pause_and_stop_from_outside_are_dropped() {
        let now = Instant::now();
        let s = heard(&state(3, 0), now);
        assert!(s.drops(&MediaControlEvent::Stop, now));
        assert!(!s.drops(&MediaControlEvent::Stop, now + SOUNDS_FIRST));
        for ev in [MediaControlEvent::Play, MediaControlEvent::Toggle, MediaControlEvent::Next, MediaControlEvent::Previous] {
            assert!(!s.drops(&ev, now) && !Sounding::default().drops(&ev, now), "{ev:?}");
        }
    }

    #[test]
    fn a_phone_that_plays_isnt_stopped_by_last_sessions_queue() {
        let plays = state(3, 0);
        assert!(as_it_is(&plays, Waits::Restored));
        assert!(as_it_is(&There { playing: false, loading: true, ..plays.clone() }, Waits::Restored));
        assert!(!as_it_is(&plays, Waits::Own), "what was played here goes to it");
        // Paused there, it's given what's here, unless that's its own or nothing.
        let paused = There { playing: false, ..plays };
        assert!(!as_it_is(&paused, Waits::Restored) && !as_it_is(&paused, Waits::Own));
        assert!(as_it_is(&paused, Waits::Theirs) && as_it_is(&paused, Waits::Nothing));
        let empty = as_here(None, (0, 0), false, Duration::ZERO, Duration::ZERO, 0.5);
        assert!(!as_it_is(&empty, Waits::Restored) && !as_it_is(&empty, Waits::Nothing));
    }

    #[test]
    fn a_phone_thats_called_comes_or_doesnt() {
        let (mut w, now) = (Where::default(), Instant::now());
        assert!(w.call(1, "aa", "Pocket", true, now));
        // Clicked again, it's on its way already.
        assert!(!w.call(1, "aa", "Pocket", true, now + COMES_IN / 2));
        // Another's answer isn't its own.
        assert_eq!(w.stays(2), None);
        assert_eq!(w.late(now + COMES_IN / 2), None);
        assert_eq!(w.late(now + COMES_IN), Some("Pocket".to_owned()));
        assert_eq!(w.late(now + COMES_IN * 2), None);
        assert!(w.call(1, "aa", "Pocket", true, now));
        assert_eq!(w.stays(1), Some("Pocket".to_owned()));
        assert_eq!(w.late(now + COMES_IN), None);
        // Another phone, after all.
        assert!(w.call(1, "aa", "Pocket", true, now) && w.call(2, "bb", "Purse", true, now));
        assert_eq!(w.late(now + COMES_IN), Some("Purse".to_owned()));
        // One from before takes the music, and that's all that's heard of it.
        assert!(w.call(1, "aa", "Pocket", false, now) && w.may_take(1, now));
        w.took();
        assert_eq!(w.called, None);
    }

    #[test]
    fn a_phone_is_on_its_way_until_it_plays() {
        let (mut w, now) = (Where::default(), Instant::now());
        w.call(1, "aa", "Pocket", true, now);
        assert!(w.may_take(1, now));
        w.took();
        assert!(w.called.is_some());
        assert!(w.moved(1, now) && w.called.is_none());
        // It connected anew in between.
        w.call(1, "aa", "Pocket", true, now);
        assert!(!w.opened("aa", 2, now));
        assert_eq!(w.stays(2), Some("Pocket".to_owned()));
    }

    #[test]
    fn a_place_here_picked_meanwhile_calls_it_off() {
        let (mut w, now) = (Where::default(), Instant::now());
        // Before it asked for the music, and after it got it.
        for got in [false, true] {
            w.call(1, "aa", "Pocket", true, now);
            if got {
                assert!(w.may_take(1, now));
                w.took();
            }
            assert_eq!(w.picked(now), Picked::CalledOff);
            assert!(!w.may_take(1, now) && w.may_take(2, now));
            assert!(!w.moved(1, now));
            // Taken over on the phone later, it's as ever.
            assert!(w.may_take(1, now) && w.moved(1, now));
        }
        w.call(1, "aa", "Pocket", true, now);
        w.picked(now);
        assert!(w.may_take(1, now + COMES_IN));
        // Clicked again, it's to come.
        w.call(1, "aa", "Pocket", true, now);
        assert!(w.may_take(1, now) && w.moved(1, now));
        assert_eq!(w.picked(now), Picked::Here);
    }

    #[test]
    fn the_music_is_asked_back_once() {
        let now = Instant::now();
        let mut w = at(now);
        // Nobody gets it from here while it isn't.
        assert!(!w.may_take(1, now) && !w.may_take(2, now));
        assert_eq!(w.picked(now), Picked::Ask { serial: 1 });
        w.away.as_mut().unwrap().taking = Some((4, now + GIVES_IN));
        assert_eq!(w.picked(now), Picked::Here);
        assert!(!w.given_up(now) && w.given_up(now + GIVES_IN));
        assert!(w.here().is_some() && w.away.is_none() && !w.given_up(now + GIVES_IN));
    }

    #[test]
    fn a_phone_stops_once_the_music_is_here() {
        let now = Instant::now();
        let handing = || Where { handing: Some(Handing::new("aa".into(), 1, now)), ..Where::default() };
        let step = |w: &mut Where, started, waits| w.handing.as_mut().unwrap().step(started, waits, now);
        let mut w = handing();
        assert_eq!(step(&mut w, false, false), Hand::Nothing);
        assert_eq!(step(&mut w, true, false), Hand::Stop(1));
        // Paused before it had loaded, or paused there already.
        assert_eq!(step(&mut handing(), false, true), Hand::Stop(1));
        // It wouldn't play, and waits: the phone goes on, until something does.
        let mut w = handing();
        w.handing.as_mut().unwrap().failed = true;
        assert_eq!(step(&mut w, false, true), Hand::GoOn(1));
        assert_eq!(step(&mut w, false, true), Hand::Nothing);
        assert_eq!(step(&mut w, true, false), Hand::Stop(1));
        // Gone as the music was loading here: it's told when it's back.
        let mut w = handing();
        assert!(!w.closed(1, false, now));
        assert_eq!(step(&mut w, true, false), Hand::Nothing);
        assert!(!w.opened("bb", 2, now));
        assert_eq!(step(&mut w, false, false), Hand::Nothing);
        assert!(!w.opened("aa", 3, now));
        assert_eq!(step(&mut w, false, false), Hand::Stop(3));
        assert_eq!(w.handing.as_mut().unwrap().step(true, false, now + STOPS_IN), Hand::Over);
        // It took it over again itself.
        assert!(w.moved(3, now) && w.handing.is_none());
    }

    #[test]
    fn a_phone_that_went_without_a_word_is_noticed() {
        let now = Instant::now();
        // It plays, and is asked after a while, not over and over.
        let mut a = away(now);
        assert_eq!((a.pulse(now + S * 6), a.wake()), (Pulse::Fine, Some(now + S * 7)));
        assert_eq!(a.pulse(now + S * 7), Pulse::Ask(1));
        a.probed(4, now + S * 7);
        assert!(a.is_probe(4) && !a.is_probe(3));
        assert_eq!((a.pulse(now + S * 9), a.wake()), (Pulse::Fine, Some(now + S * 10)));
        assert_eq!(a.pulse(now + S * 10), Pulse::Gone(1));
        // Any word from it will do.
        a.heard(now + S * 9);
        assert_eq!((a.pulse(now + S * 15), a.pulse(now + S * 16)), (Pulse::Fine, Pulse::Ask(1)));
        // Paused, it's left alone, until something is asked of it.
        let mut a = away(now);
        a.command(1, &Cmd::Pause { moved: false }, now);
        a.heard(now);
        assert_eq!((a.pulse(now + S * 40), a.ask_at()), (Pulse::Fine, None));
        a.command(2, &Cmd::Like(true), now + S * 40);
        a.command(3, &Cmd::Like(false), now + S * 42);
        assert_eq!((a.pulse(now + S * 42), a.pulse(now + S * 43)), (Pulse::Fine, Pulse::Gone(1)));
        // A whole queue takes it longer.
        let mut a = away(now);
        a.gave(1, vec![song(1)], 0, S, now);
        assert_eq!((a.pulse(now + S * 4), a.pulse(now + S * 5)), (Pulse::Fine, Pulse::Gone(1)));
        // The music wanted back has its own limit, and one that's gone can't be asked.
        let mut a = away(now);
        a.taking = Some((1, now + GIVES_IN));
        assert_eq!((a.pulse(now + S * 60), a.wake()), (Pulse::Fine, Some(now + GIVES_IN)));
        let mut w = at(now);
        w.away.as_mut().unwrap().command(1, &Cmd::Next, now);
        assert!(!w.closed(1, false, now + S * 3));
        assert_eq!(w.away.as_ref().unwrap().pulse(now + S * 10), Pulse::Fine);
        // It has all of its time to come back, and starts afresh then.
        assert!(!w.given_up(now + S * 17) && w.given_up(now + S * 18));
        assert!(w.opened("aa", 2, now + S * 17));
        assert_eq!(w.away.as_ref().unwrap().pulse(now + S * 23), Pulse::Fine);
    }

    #[test]
    fn a_lost_phone_is_the_place_for_a_while() {
        let now = Instant::now();
        let mut w = at(now);
        // Not its connection.
        assert!(!w.closed(9, false, now));
        assert_eq!(w.away.as_ref().unwrap().serial(), Some(1));
        assert!(!w.closed(1, false, now));
        assert_eq!(w.away.as_ref().unwrap().takes_commands(), None);
        assert!(!w.given_up(now + BACK_IN / 2));
        // Another phone isn't it, and it's back.
        assert!(!w.opened("bb", 2, now) && w.opened("aa", 3, now));
        assert!(!w.given_up(now + BACK_IN) && w.away.as_ref().unwrap().serial() == Some(3));
        // The new connection may come before the end of the old one.
        assert!(w.opened("aa", 4, now) && !w.closed(3, false, now));
        assert_eq!(w.away.as_ref().unwrap().serial(), Some(4));
        assert!(!w.closed(4, false, now) && w.given_up(now + BACK_IN));
        // With nobody to ask, it's here at once.
        assert_eq!(w.picked(now), Picked::Gone);
        // Forgotten, or lost as the music was to come back.
        assert!(at(now).closed(1, true, now));
        let mut w = at(now);
        w.away.as_mut().unwrap().taking = Some((4, now + GIVES_IN));
        assert!(w.closed(1, false, now));
    }

    #[test]
    fn a_tap_isnt_taken_back() {
        let now = Instant::now();
        let mut v = View::new(state(3, 0), now);
        assert_eq!(v.pos(now + S * 10), S * 40);
        v.ask(1, &Cmd::Pause { moved: false }, now + S);
        assert!(!v.shown.playing && v.pos(now + S * 5) == S * 31);
        // From before it, and a place that is too.
        v.hear(state(3, 0), now + S);
        v.tick(S * 32, now + S);
        assert!(!v.shown.playing && v.pos(now + S * 5) == S * 31);
        // Two at once: the first one's isn't the word on both.
        v.ask(2, &Cmd::Like(true), now + S);
        v.hear(There { playing: false, ..state(3, 1) }, now + S);
        assert!(v.shown.liked && !v.shown.playing);
        v.hear(There { playing: false, liked: true, ..state(3, 2) }, now + S);
        assert!(v.shown.liked && v.waiting == 0);
        // Said no to, or never answered, it's as the phone says.
        v.ask(3, &Cmd::Seek(S * 100), now + S);
        assert_eq!(v.pos(now + S), S * 100);
        v.refused(2);
        assert_eq!(v.pos(now + S), S * 100);
        v.refused(3);
        assert_eq!(v.pos(now + S), S * 30);
        v.ask(4, &Cmd::Dislike(true), now + S);
        assert!(v.shown.disliked && !v.shown.liked);
        v.settle(now + S + PATIENCE / 2);
        assert!(v.shown.disliked);
        v.settle(now + S + PATIENCE);
        assert!(!v.shown.disliked && v.shown.liked);
    }

    #[test]
    fn a_songs_place_is_counted_at_its_speed_to_its_end() {
        let now = Instant::now();
        let fast = View::new(There { speed: 1.5, ..state(3, 0) }, now);
        assert_eq!((fast.pos(now + S * 10), fast.pos(now + S * 1000)), (S * 45, S * 200));
        let loading = View::new(There { loading: true, ..state(3, 0) }, now);
        assert_eq!(loading.pos(now + S * 10), S * 30);
        let no_length = View::new(There { dur: Duration::ZERO, ..state(3, 0) }, now);
        assert_eq!(no_length.pos(now + S * 1000), S * 1030);
    }

    #[test]
    fn a_dragged_volume_goes_out_now_and_then_and_the_last_always() {
        let now = Instant::now();
        let mut v = View::new(state(3, 0), now);
        v.turn(0.6);
        assert_eq!(v.volume_due(now), Some(0.6));
        v.turn(0.7);
        v.turn(0.8);
        assert_eq!(v.volume_due(now + VOLUME_EVERY / 2), None);
        // One on its way out isn't taken back either.
        v.hear(state(3, 0), now);
        assert_eq!(v.shown.volume, 0.8);
        assert_eq!(v.volume_due(now + VOLUME_EVERY), Some(0.8));
        assert_eq!(v.volume_due(now + S), None);
    }

    #[test]
    fn the_queue_changes_here_as_it_will_there() {
        let now = Instant::now();
        let mut a = away(now);
        assert_eq!(shown(&a), ((0..10).collect(), 3));
        a.command(1, &Cmd::Remove { index: 1, id: song(1).id }, now);
        assert_eq!(shown(&a), (vec![0, 2, 3, 4, 5, 6, 7, 8, 9], 2));
        a.command(2, &Cmd::Move { from: 8, to: 3, id: song(9).id }, now);
        assert_eq!(shown(&a), (vec![0, 2, 3, 9, 4, 5, 6, 7, 8], 2));
        a.command(3, &Cmd::Move { from: 0, to: 4, id: song(0).id }, now);
        assert_eq!(shown(&a), (vec![2, 3, 9, 4, 0, 5, 6, 7, 8], 1));
        a.command(4, &Cmd::Jump { index: 4, id: song(0).id }, now);
        assert_eq!(shown(&a), (vec![2, 3, 9, 4, 0, 5, 6, 7, 8], 4));
        assert!(a.view.shown.loading && a.view.pos(now + S * 5).is_zero());
        // Its queue as it was asked for before that isn't taken, and it's asked for once it's done.
        a.songs(7, vec![(0, song(0))]);
        assert_eq!(shown(&a).0.len(), 9);
        assert!(!a.wants_songs(now));
        a.hear(There { queue: 8, ..state(4, 4) }, now);
        assert!(a.wants_songs(now) && !a.wants_songs(now));
    }

    #[test]
    fn songs_added_in_order_come_after_those_added_before() {
        let now = Instant::now();
        let mut a = away(now);
        let id = |n| song(n).id;
        // The phone knows what was added through here, and puts the next one after it.
        assert_eq!(a.adds_in_order(song(20)), [Cmd::Add { track: Box::new(song(20)), next: false }]);
        // Songs that went to it with the queue, it doesn't know were added.
        a.added_with_queue(vec![id(4), id(5)]);
        for n in [20, 21] {
            for cmd in a.adds_in_order(song(n)) {
                a.command(1, &cmd, now);
            }
        }
        assert_eq!(shown(&a), (vec![0, 1, 2, 3, 4, 5, 20, 21, 6, 7, 8, 9], 3));
        assert_eq!(a.added_to_come(), [id(4), id(5), id(20), id(21)]);
        a.command(2, &Cmd::Remove { index: 4, id: id(4) }, now);
        assert_eq!(a.added_to_come(), [id(5), id(20), id(21)]);
        // Those that have played aren't waited behind any more.
        a.hear(There { track: Some(song(20)), queue: 8, ..state(4, 2) }, now);
        a.songs(8, vec![(3, song(5)), (4, song(20)), (5, song(21))]);
        assert_eq!(a.added_to_come(), [id(21)]);
        assert_eq!(a.adds_in_order(song(22)), [Cmd::Add { track: Box::new(song(22)), next: false }]);
    }

    /// Its queue here, as the songs' numbers, after `cmds` were sent.
    fn after(a: &mut Away, cmds: Vec<Cmd>, now: Instant) -> Vec<usize> {
        for cmd in cmds {
            a.command(1, &cmd, now);
        }
        shown(a).0
    }

    /// Without "Add to queue plays next in order", a song added from here goes to the end.
    #[test]
    fn songs_added_to_the_end_go_after_the_last() {
        let now = Instant::now();
        let mut a = away(now);
        let add = |a: &mut Away, n| {
            let cmds = a.adds_at_end(song(n), a.end_for_adds().unwrap());
            after(a, cmds, now)
        };
        let cmds = a.adds_at_end(song(20), a.end_for_adds().unwrap());
        assert_eq!(cmds, [Cmd::Add { track: Box::new(song(20)), next: true }, Cmd::Move { from: 4, to: 10, id: song(20).id }]);
        assert_eq!(after(&mut a, cmds, now), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 20]);
        // One after another, each after the one before.
        for n in 21..61 {
            add(&mut a, n);
        }
        assert_eq!(shown(&a).0, (0..10).chain(20..61).collect::<Vec<_>>());
        // Places are those in play order, shuffled or not, also past what's known of it.
        let mut a = away(now);
        a.hear(There { shuffle: true, count: 800, ..state(3, 0) }, now);
        assert_eq!(a.adds_at_end(song(20), a.end_for_adds().unwrap())[1], Cmd::Move { from: 4, to: 800, id: song(20).id });
        // A jam's guest can only ask.
        a.hear(There { jam: true, ..state(3, 0) }, now);
        assert_eq!(a.end_for_adds(), None);
    }

    /// An album goes to the end last song first, each to the same place, so a song the phone
    /// refuses leaves the others where they belong.
    #[test]
    fn an_album_with_a_refused_song_lands_at_the_end_in_order() {
        let now = Instant::now();
        let mut a = away(now);
        let to = a.end_for_adds().unwrap();
        // As the phone does it: it doesn't take 20, and moves only the song that's there.
        let mut there: Vec<String> = (0..10).map(|n| song(n).id).collect();
        for n in [22, 21, 20] {
            let cmds = a.adds_at_end(song(n), to);
            for cmd in &cmds {
                match cmd {
                    Cmd::Add { track, .. } if track.id != song(20).id => there.insert(4, track.id.clone()),
                    Cmd::Move { from, to, id } if there.get(*from) == Some(id) => {
                        let moved = there.remove(*from);
                        there.insert(*to, moved);
                    }
                    _ => {}
                }
            }
            after(&mut a, cmds, now);
        }
        assert_eq!(there, (0..10).chain([21, 22]).map(|n| song(n).id).collect::<Vec<_>>());
        // Here they're all shown in order until the phone's queue says otherwise.
        assert_eq!(shown(&a).0, (0..10).chain(20..23).collect::<Vec<_>>());
    }

    #[test]
    fn an_add_in_order_goes_after_one_added_on_the_phone() {
        let now = Instant::now();
        let mut a = away(now);
        // C was added on the phone, ahead of the two that went to it with the queue.
        a.songs(7, [0, 1, 2, 3, 30, 4, 5, 6].into_iter().enumerate().map(|(p, n)| (p, song(n))).collect());
        a.added_with_queue(vec![song(4).id, song(5).id]);
        let cmds = a.adds_in_order(song(20));
        assert_eq!(cmds[1], Cmd::Move { from: 4, to: 7, id: song(20).id });
        assert_eq!(after(&mut a, cmds, now), [0, 1, 2, 3, 30, 4, 5, 20, 6]);
        assert_eq!(a.added_to_come(), [song(4).id, song(5).id, song(20).id]);
    }

    #[test]
    fn the_same_song_far_down_isnt_one_waiting() {
        let now = Instant::now();
        let mut a = away(now);
        a.added_with_queue(vec![song(4).id, song(5).id]);
        // 4 plays, and the list has it once more further on.
        a.hear(There { track: Some(song(4)), queue: 8, ..state(4, 0) }, now);
        a.songs(8, [0, 1, 2, 3, 4, 5, 6, 7, 4].into_iter().enumerate().map(|(p, n)| (p, song(n))).collect());
        assert_eq!(a.added_to_come(), [song(5).id]);
        // 5 has played too: the one far down doesn't stand in for it.
        a.added_with_queue(vec![song(5).id]);
        a.hear(There { track: Some(song(5)), queue: 9, ..state(5, 0) }, now);
        a.songs(9, [0, 1, 2, 3, 4, 5, 6, 7, 5].into_iter().enumerate().map(|(p, n)| (p, song(n))).collect());
        assert!(a.added_to_come().is_empty());
        // Nor one that's there twice, with other songs between.
        a.added_with_queue(vec![song(6).id, song(7).id]);
        a.songs(9, [0, 1, 2, 3, 4, 5, 6, 8, 9, 7].into_iter().enumerate().map(|(p, n)| (p, song(n))).collect());
        assert_eq!(a.added_to_come(), [song(6).id]);
    }

    #[test]
    fn its_queue_is_asked_for_when_its_another() {
        let now = Instant::now();
        let mut a = away(now);
        assert!(!a.wants_songs(now));
        a.hear(There { queue: 8, ..state(4, 0) }, now);
        assert!(a.wants_songs(now) && !a.wants_songs(now + S));
        // One at a time, but not for ever.
        a.hear(There { queue: 9, ..state(4, 0) }, now);
        assert!(!a.wants_songs(now + S));
        a.songs(8, vec![(4, song(4))]);
        assert!(a.wants_songs(now + S));
        a.songs(9, vec![(3, song(3))]);
        // The song isn't in it: that's asked again, though not at once.
        assert!(!a.wants_songs(now + S * 2) && a.wants_songs(now + S + ASK_AGAIN));
        a.hear(as_here(None, (0, 0), false, Duration::ZERO, Duration::ZERO, 1.0), now);
        assert!(!a.wants_songs(now + S * 60) && a.arranged(false, unnamed).is_none());
    }

    #[test]
    fn the_song_playing_is_always_shown() {
        let now = Instant::now();
        let mut a = away(now);
        // Another than its queue has there: just that one, until the queue comes.
        a.hear(There { track: Some(song(42)), queue: 8, ..state(5, 0) }, now);
        assert_eq!(shown(&a), (vec![42], 0));
        // One that's only on the phone, in a queue that leaves it out.
        a.hear(There { track: None, queue: 9, ..state(1, 0) }, now);
        a.songs(9, vec![(0, song(0)), (2, song(2))]);
        let (items, i) = a.arranged(false, unnamed).unwrap();
        assert_eq!((i, items.len(), items[1].0, items[1].1.title.as_str()), (1, 3, 1, "A song"));
        // Explicit ones hidden here aren't shown, but for the one playing.
        let explicit = |n| Track { explicit: true, ..song(n) };
        a.hear(There { track: Some(explicit(1)), queue: 9, ..state(1, 0) }, now);
        a.songs(9, vec![(0, explicit(0)), (1, explicit(1)), (2, song(2))]);
        let (items, i) = a.arranged(true, unnamed).unwrap();
        assert_eq!((i, items.iter().map(|(p, _)| *p).collect::<Vec<_>>()), (0, vec![1, 2]));
    }

    #[test]
    fn a_new_queue_plays_there_or_the_old_one_is_back() {
        let now = Instant::now();
        let mut a = away(now);
        a.give(song(20), Duration::ZERO, now);
        assert!(a.takes_commands().is_none() && a.view.shown.loading);
        let g = a.giving.as_ref().unwrap();
        assert!(g.ready(false, false, now) && !g.ready(true, false, now) && g.ready(true, true, now + RADIO_IN));
        assert!(!g.ready(false, true, now) && g.ready(false, true, now + REST_IN));
        a.hear(state(3, 0), now);
        assert_eq!(a.view.shown.track, Some(song(20)));
        a.gave(1, vec![song(20), song(21)], 0, Duration::ZERO, now);
        assert_eq!(shown(&a), (vec![20, 21], 0));
        // Said before it was there.
        a.hear(state(4, 0), now);
        assert_eq!(shown(&a), (vec![20, 21], 0));
        assert!(a.refused(1));
        assert_eq!(shown(&a), ((0..10).collect(), 4));
        // Taken, a no to something later leaves it be.
        a.gave(2, vec![song(20), song(21)], 1, Duration::ZERO, now);
        a.hear(There { track: Some(song(21)), queue: 8, count: 2, ..state(1, 2) }, now);
        assert!(!a.refused(3));
        assert_eq!(shown(&a), (vec![20, 21], 1));
    }

    #[test]
    fn a_file_here_isnt_for_a_phone() {
        let file = || Track { id: "file:C:/a.flac".into(), ..Default::default() };
        let queue = || vec![file(), song(1), file(), song(2)];
        assert_eq!(playable(queue(), 3), Some((vec![song(1), song(2)], 1)));
        assert_eq!(playable(queue(), 1), Some((vec![song(1), song(2)], 0)));
        assert_eq!(playable(queue(), 0), None);
        assert_eq!(playable(queue(), 9), None);
    }
}
