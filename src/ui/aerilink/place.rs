//! The music on a paired phone, shown and controlled here as if it played on this computer
//! (`there.rs` has whose turn it is). One queue and one player state stay what everything
//! asks: `App::queue` holds the phone's, and the player's answers come from what it says
//! (`AudioStatus::show_elsewhere`), while the player itself is stopped. What's done here goes
//! to the phone from the few places it all passes through.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::Value;
use souvlaki::MediaControlEvent;

use crate::aerilink::{Cmd, Give, cmd_message, probe_message, take_message, watch_message};
use crate::audio::{AudioCmd, Elsewhere};
use crate::jam::is_video_id;
use crate::model::{Target, Track};
use crate::remote::RepeatMode;
use crate::ui::queue::QueueList;
use crate::ui::{Action, App, Repeat, Sleep};

use super::repeat_from;
use super::there::{Away, GIVES_IN, Hand, Handing, Picked, Pulse, Reach, Songs, View, as_here, has_song, playable};

/// What's put in the app for the phone, to see what changed since: there, or here by hand.
#[derive(Default)]
pub(super) struct Put {
    volume: f32,
    repeat: Option<Repeat>,
    /// The song: its place there and its id.
    song: Option<(usize, String)>,
    /// Each queue entry's place in the phone's whole queue.
    places: Vec<usize>,
    /// What the queue here plays from, by name.
    from: (Option<Target>, Option<QueueList>),
    /// Track ids explicitly queued from this device while a phone was playing.
    queued: std::collections::HashSet<String>,
}

fn mode_of(repeat: Repeat) -> RepeatMode {
    match repeat {
        Repeat::Off => RepeatMode::Off,
        Repeat::All => RepeatMode::All,
        Repeat::One => RepeatMode::One,
    }
}

impl App {
    /// A phone plays the music, and that's what is shown and controlled here.
    pub(in crate::ui) fn phone_plays(&self) -> bool {
        self.phones.place.away.is_some()
    }

    /// Whether what's playing is disliked: by the phone's word while it plays there.
    pub(in crate::ui) fn heard_disliked(&self) -> bool {
        match &self.phones.place.away {
            Some(a) => a.view.shown.disliked,
            None => self.playing_track().is_some_and(|t| self.ratings.get(&t.id) == Some(crate::ytm::SongRating::Dislike)),
        }
    }

    /// The queue shown is the phone's own, rather than a new one made here for it.
    pub(in crate::ui) fn queue_is_phones(&self) -> bool {
        self.phones.place.away.as_ref().is_some_and(|a| a.giving.is_none())
    }

    /// Something can be asked of the phone that plays right now.
    pub(in crate::ui) fn phone_hears(&self) -> bool {
        self.phones.place.away.as_ref().is_some_and(|a| a.takes_commands().is_some())
    }

    /// The phone's connection is lost, so what was asked can't be done, which is said.
    pub(in crate::ui) fn phone_is_gone(&mut self) -> bool {
        let Some(away) = self.phones.place.away.as_ref().filter(|a| matches!(a.reach, Reach::Lost { .. })) else { return false };
        let name = away.name.clone();
        self.toast(crate::tr!("settings-link-reconnecting-to", name = name.as_str()));
        true
    }

    /// The songs hidden here are others now.
    pub(in crate::ui) fn phone_queue_anew(&mut self) {
        if let Some(away) = &mut self.phones.place.away {
            away.fresh = true;
        }
    }

    /// Whether the phone likes what it plays. `None`: no phone plays.
    pub(in crate::ui) fn phone_liked(&self) -> Option<bool> {
        self.phones.place.away.as_ref().map(|a| a.view.shown.liked)
    }

    /// Have the phone that plays do `cmd`. `false`: none does, so it's to be done here.
    pub(in crate::ui) fn ask_phone(&mut self, cmd: Cmd) -> bool {
        if !self.phone_plays() {
            return false;
        }
        self.phone_knobs();
        self.tell_phone(&cmd);
        self.show_phone();
        true
    }

    fn tell_phone(&mut self, cmd: &Cmd) {
        let phones = &mut self.phones;
        let Some(away) = &mut phones.place.away else { return };
        // Gone for a moment, or about to play something else: there's nobody to do it.
        let Some(serial) = away.takes_commands() else { return };
        let Some(n) = super::next_number(&mut phones.connected, serial) else { return };
        away.command(n, cmd, Instant::now());
        phones.link.send(serial, &cmd_message(n, cmd));
    }

    /// Play, or pause, whichever it isn't.
    pub(in crate::ui) fn toggle_phone(&mut self) -> bool {
        let Some(away) = &self.phones.place.away else { return false };
        let s = &away.view.shown;
        let cmd = if s.playing || s.loading { Cmd::Pause { moved: false } } else { Cmd::Play };
        self.ask_phone(cmd)
    }

    /// Play, pause or stop from outside the app (the OS's controls, a headset) while the phone
    /// plays. A pause goes on only once the phone has sounded a while (`Sounding::drops`).
    pub(in crate::ui) fn phone_from_outside(&mut self, ev: &MediaControlEvent) {
        let on = *ev == MediaControlEvent::Play;
        if !on && let Some(away) = &self.phones.place.away {
            let now = Instant::now();
            let sounding = self.phones.connected.iter().find(|p| Some(p.serial) == away.serial()).map(|p| p.sounding).unwrap_or_default();
            let dropped = sounding.drops(ev, now);
            let what = if *ev == MediaControlEvent::Stop { "stop" } else { "pause" };
            let done = if dropped { "dropped" } else { "passed on" };
            match sounding.lasted(now) {
                Some(t) => log::info!("link: a {what} from outside {done}, {} ms after the phone started to sound", t.as_millis()),
                None => log::info!("link: a {what} from outside {done}, the phone isn't sounding"),
            }
            if dropped {
                // The OS may take it that it paused.
                if let Some(m) = &mut self.media {
                    m.resend_playback();
                }
                return;
            }
        }
        self.set_playing(on);
    }

    /// What `a` asks for is the phone's to do: `None`, and it's asked to. Anything else comes
    /// back.
    pub(in crate::ui) fn phone_action(&mut self, a: Action) -> Option<Action> {
        let changes_queue = matches!(
            a,
            Action::QueueJump(_)
                | Action::QueueRemove(_)
                | Action::QueueRemoveMany(_)
                | Action::QueueClear
                | Action::QueueNext(_)
                | Action::QueueMove { .. }
                | Action::QueueInsert { .. }
                | Action::PlayNext(_, _)
                | Action::Enqueue(_, _)
        );
        // A new queue is still made here, and goes to the phone with this.
        if changes_queue && !self.queue_is_phones() {
            return Some(a);
        }
        if changes_queue && self.phone_is_gone() {
            return None;
        }
        // The song the row had is still what the phone has there.
        let song = |app: &App, i: usize| Some((*app.phones.put.places.get(i)?, app.queue.entries.get(i)?.track.id.clone()));
        match a {
            Action::QueueJump(i) => {
                if let Some((index, id)) = song(self, i) {
                    self.drop_pending_play();
                    self.ask_phone(Cmd::Jump { index, id });
                }
            }
            Action::QueueRemove(i) => self.phone_removes(vec![i], crate::tr!("status-removed-queue")),
            Action::QueueRemoveMany(rows) => self.phone_removes(rows, crate::tr!("status-removed-queue")),
            Action::QueueClear => {
                // An album still loading would fill it again.
                self.queue_pending.clear();
                self.phone_removes((0..self.queue.entries.len()).collect(), crate::tr!("status-cleared-queue"));
            }
            Action::QueueNext(i) => {
                self.phone_moves(i, self.queue.index.map_or(0, |c| c + 1));
                self.toast(crate::tr!("status-playing-next"));
            }
            Action::QueueMove { from, gap, id, .. } => {
                if self.queue.entries.get(from).is_some_and(|e| e.track.id == id) {
                    self.phone_moves(from, gap);
                }
            }
            Action::PlayNext(ref t, _) | Action::Enqueue(ref t, _) | Action::QueueInsert { track: ref t, .. } if self.hide_explicit && t.explicit => return Some(a),
            // With nothing there, it's what plays.
            Action::PlayNext(_, _) | Action::Enqueue(_, _) if self.queue.index.is_none() => return Some(a),
            Action::PlayNext(t, _) => {
                if self.phone_adds(vec![t], true) {
                    self.toast(crate::tr!("status-playing-next"));
                }
            }
            Action::Enqueue(t, _) => {
                if self.phone_adds(vec![t], false) {
                    self.toast(crate::tr!("status-added-queue"));
                }
            }
            Action::QueueInsert { gap, track, .. } => {
                let places = &self.phones.put.places;
                // It joins after the song playing, and goes from there to where it was dropped.
                let next = self.queue.index.and_then(|i| places.get(i)).map_or(0, |p| p + 1);
                let to = places.get(gap).copied().or(places.last().map(|p| p + 1)).unwrap_or(0);
                let id = track.id.clone();
                if self.phone_adds(vec![track], true) {
                    if to != next {
                        self.ask_phone(Cmd::Move { from: next, to, id });
                    }
                    self.toast(crate::tr!("status-added-queue"));
                }
            }
            Action::LikeHeard { like, video_id, generation } => {
                if generation == self.generation && self.playing_id() == Some(video_id.as_str()) {
                    self.ratings.invalidate(&video_id);
                    self.ask_phone(Cmd::Like(like));
                }
            }
            Action::Dislike(t) if self.playing_id() == Some(t.id.as_str()) => {
                self.ratings.invalidate(&t.id);
                self.ask_phone(Cmd::Dislike(true));
            }
            Action::RemoveDislike(id) if self.playing_id() == Some(id.as_str()) => {
                self.ratings.invalidate(&id);
                self.ask_phone(Cmd::Dislike(false));
            }
            // The setting is for what plays here next.
            Action::ToggleVideo => {
                self.show_video = !self.show_video;
                self.video_pref = None;
            }
            Action::SongVideo(_) | Action::LoopStart(_) | Action::LoopEnd(_) | Action::LoopClear => {}
            a => return Some(a),
        }
        None
    }

    /// Songs of the queue go, but for the one playing.
    fn phone_removes(&mut self, mut rows: Vec<usize>, said: &'static str) {
        rows.sort_unstable();
        rows.dedup();
        rows.retain(|i| Some(*i) != self.queue.index);
        // The last first: the others keep their places.
        let gone: Vec<(usize, String)> =
            rows.iter().rev().filter_map(|&i| Some((*self.phones.put.places.get(i)?, self.queue.entries.get(i)?.track.id.clone()))).collect();
        if gone.is_empty() {
            return;
        }
        self.phone_knobs();
        for (index, id) in gone {
            self.tell_phone(&Cmd::Remove { index, id });
        }
        self.show_phone();
        self.toast(said);
    }

    /// Song `from` of the queue goes to the gap `gap`, both as `Queue::move_track` has them.
    fn phone_moves(&mut self, from: usize, gap: usize) {
        let places = &self.phones.put.places;
        if gap == from || gap == from + 1 || gap > places.len() {
            return;
        }
        let (Some(&at), Some(&to)) = (places.get(from), places.get(if gap > from { gap - 1 } else { gap })) else { return };
        let id = self.queue.entries[from].track.id.clone();
        self.ask_phone(Cmd::Move { from: at, to, id });
    }

    /// The songs added by hand that are still to come: by what's known of the phone that
    /// plays, or of the queue here.
    pub(super) fn added_by_hand(&self) -> Vec<String> {
        match &self.phones.place.away {
            Some(a) if a.giving.is_none() => a.added_to_come(),
            _ => self.queue.added_to_come(),
        }
    }

    /// `tracks` join the phone's queue: after the song playing (`next`), or else at the end of
    /// it, or with "Add to queue plays next in order" at the end of the songs added by hand.
    /// `false`: there are none it can play, and that's been said.
    pub(in crate::ui) fn phone_adds(&mut self, mut tracks: Vec<Track>, next: bool) -> bool {
        tracks.retain(|t| is_video_id(&t.id));
        tracks.truncate(super::AFTER);
        if tracks.is_empty() {
            self.phone_cant_play();
            return false;
        }
        // Read once: a song the phone refuses doesn't count, and the others still have their place.
        let end = self.phones.place.away.as_ref().filter(|_| !next && !self.queue_up_next).and_then(Away::end_for_adds);
        if next || end.is_some() {
            // Each goes in right after the current song, or to the same place at the end, ahead
            // of the one before: so the last first.
            tracks.reverse();
        }
        self.phone_knobs();
        // Songs that go to the end aren't ones the next add waits behind.
        let marks = self.phones.place.away.as_ref().filter(|_| !next && !self.queue_up_next).map(Away::marks);
        for t in tracks {
            self.phones.put.queued.insert(t.id.clone());
            let cmds = match self.phones.place.away.as_ref().filter(|_| !next) {
                Some(away) if self.queue_up_next => away.adds_in_order(t),
                Some(away) if let Some(to) = end => away.adds_at_end(t, to),
                _ => vec![Cmd::Add { track: Box::new(t), next }],
            };
            for cmd in cmds {
                self.tell_phone(&cmd);
            }
        }
        if let (Some(marks), Some(away)) = (marks, &mut self.phones.place.away) {
            away.keep_marks(marks);
        }
        self.show_phone();
        true
    }

    fn phone_cant_play(&mut self) {
        let name = self.phones.place.away.as_ref().map(|a| a.name.clone()).or(self.phones.place.called.as_ref().map(|c| c.name.clone())).unwrap_or_default();
        self.phone_cant(&name);
    }

    pub(super) fn phone_cant(&mut self, name: &str) {
        self.toast(crate::tr!("settings-link-cant-play", name = name));
    }

    /// The queue here is another one, and its song is to play from `at`: on the phone.
    pub(in crate::ui) fn play_on_phone(&mut self, at: Duration) {
        let Some(track) = self.current().cloned() else { return };
        if !is_video_id(&track.id) {
            self.phone_cant_play();
            return self.phone_queue_back();
        }
        self.phone_knobs();
        let Some(away) = &mut self.phones.place.away else { return };
        away.give(track, at, Instant::now());
        self.new_song_shown();
        self.show_phone();
    }

    /// The queue made here isn't played: the phone's is shown again.
    fn phone_queue_back(&mut self) {
        self.queue.fill = None;
        self.radio_pending = None;
        (self.queue_source, self.queue_list) = self.phones.put.from.clone();
        self.phones.put.song = None;
        if let Some(away) = &mut self.phones.place.away {
            away.fresh = true;
        }
        self.show_phone();
    }

    /// Send the phone the queue made here, once the songs still coming in are there.
    fn give_queue(&mut self) {
        let (radio, rest) = (self.radio_pending.is_some(), self.queue.fill.is_some());
        let now = Instant::now();
        let Some(away) = &self.phones.place.away else { return };
        let (Some(giving), Some(serial)) = (&away.giving, away.serial()) else { return };
        if !giving.ready(radio, rest, now) {
            return;
        }
        let at = giving.at;
        // Whatever still comes isn't for the queue any more.
        self.radio_pending = None;
        self.queue.fill = None;
        let Some(n) = super::next_number(&mut self.phones.connected, serial) else { return };
        let given = self.queue_to_give("n", n, at, true);
        let Some(away) = &mut self.phones.place.away else { return };
        match given {
            Ok((message, songs, index)) => {
                log::info!("link: {} songs to play on the phone", songs.len());
                away.gave(n, songs, index, at, now);
                away.added_with_queue(self.queue.added_to_come());
                self.phones.put.from = (self.queue_source.clone(), self.queue_list.clone());
                self.phones.link.send(serial, &message);
            }
            Err(_) => {
                away.giving = None;
                self.phone_queue_back();
            }
        }
    }

    /// The phone at `serial` plays the music now, or is shown as it is with nothing here
    /// (`!moved`): it's the place from now on.
    pub(super) fn go_to_phone(&mut self, serial: u64, moved: bool) {
        let now = Instant::now();
        let Some(p) = self.phones.connected.iter_mut().find(|p| p.serial == serial) else { return };
        p.sounding.restart(now);
        let (id, name, last) = (p.id.clone(), p.name.clone(), p.last.clone());
        log::info!("link: the music is on a phone now");
        let added = self.added_by_hand();
        self.phone_gives_way(serial);
        let at = self.current_at();
        let songs: Vec<Track> = self.queue.around(super::BEFORE, super::AFTER + 1).map(|(_, part)| part.iter().map(|e| e.track.clone()).collect()).unwrap_or_default();
        let index = self.queue.index.map_or(0, |i| i.min(super::BEFORE));
        let (songs, index) = if moved { playable(songs, index).unwrap_or_default() } else { Default::default() };
        let said = last.unwrap_or_else(|| {
            let dur = self.audio.status.duration().unwrap_or_default();
            (as_here(songs.get(index).cloned(), (index, songs.len()), self.playing(), at, dur, 1.0), now)
        });
        self.note_where_left();
        self.left_from = None;
        // What it plays is in the phone's history, not in this computer's, which has what was
        // heard here. Going on there, the song wasn't skipped (`history::skipped`).
        self.listening.end(crate::history::End::Stopped);
        self.scrobble = None;
        self.clear_staged();
        self.drop_pending_play();
        (self.radio_pending, self.smart_seed, self.queue.fill) = (None, None, None);
        self.resume_as_song = false;
        self.ab_loop = None;
        if self.sleep == Some(Sleep::SongEnd) {
            self.set_sleep(None);
        }
        self.new_song_shown();
        self.audio.send(AudioCmd::StopAt(at));
        let songs = Songs { number: 0, items: songs.into_iter().enumerate().collect() };
        self.phones.put = Put { from: (self.queue_source.clone(), self.queue_list.clone()), ..Default::default() };
        self.phones.place.left = None;
        let mut away = Away::new(id, name, serial, View::new(said.0, said.1), songs, now);
        if moved {
            away.added_with_queue(added);
        }
        self.phones.place.away = Some(away);
        self.phones.link.send(serial, &watch_message(true));
        self.show_phone();
    }

    /// Another play is shown: nothing of the one before is taken for its own.
    fn new_song_shown(&mut self) {
        self.generation = self.alloc_generation();
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        self.playing_as = None;
        self.video_choice = None;
        self.seek_drag = None;
        self.segments = None;
        self.ended = false;
        self.buffering = false;
    }

    /// What was turned here since the phone was last shown goes to it: the volume and repeat,
    /// which are set right where they're kept, wherever that's done.
    pub(super) fn phone_knobs(&mut self) {
        let (Some(away), Some(shown)) = (&mut self.phones.place.away, self.audio.status.elsewhere()) else { return };
        if shown.volume != self.phones.put.volume {
            self.phones.put.volume = shown.volume;
            away.view.turn(shown.volume);
        }
        let reachable = away.takes_commands().is_some();
        let volume = if reachable { away.view.volume_due(Instant::now()) } else { None };
        let repeat = (self.phones.put.repeat != Some(self.queue.repeat)).then_some(self.queue.repeat);
        if let Some(v) = volume {
            self.tell_phone(&Cmd::Volume(v));
        }
        if let Some(repeat) = repeat {
            self.phones.put.repeat = Some(repeat);
            self.tell_phone(&Cmd::Repeat(mode_of(repeat)));
        }
    }

    /// Everything here shows what the phone plays, as it last said or was asked since.
    pub(super) fn show_phone(&mut self) {
        let now = Instant::now();
        let Some(away) = &mut self.phones.place.away else { return };
        away.view.settle(now);
        if away.giving.is_none() {
            self.show_phone_queue();
        }
        let Some(away) = &self.phones.place.away else { return };
        let s = &away.view.shown;
        let length = if s.dur.is_zero() { s.track.as_ref().and_then(|t| t.duration).map_or(Duration::ZERO, |d| Duration::from_secs(d.into())) } else { s.dur };
        let playing = s.playing && !s.loading;
        self.audio.status.show_elsewhere(Some(Elsewhere { playing, pos: s.pos, at: away.view.at, length, speed: s.speed as f32, volume: s.volume }));
        self.buffering = s.loading;
        self.queue.repeat = repeat_from(s.repeat);
        // Nothing is loaded here.
        self.resume_at = self.queue.index.map(|_| away.view.pos(now));
        self.resume_counts = false;
        (self.phones.put.volume, self.phones.put.repeat) = (s.volume, Some(self.queue.repeat));
    }

    fn show_phone_queue(&mut self) {
        let Some(away) = &mut self.phones.place.away else { return };
        let (s, put) = (&away.view.shown, &self.phones.put);
        let id = s.track.as_ref().map_or("", |t| t.id.as_str());
        if s.shuffle != self.queue.shuffled() {
            self.queue.show_shuffled(s.shuffle);
        }
        let same = has_song(s) && put.song.as_ref().is_some_and(|(place, was)| *place == s.index && was == id);
        if !away.fresh && (same || (!has_song(s) && self.queue.index.is_none())) {
            return;
        }
        away.fresh = false;
        let title = crate::tr!("settings-link-their-song", name = away.name.as_str());
        let Some((items, index)) = away.arranged(self.hide_explicit, || Track { title, ..Default::default() }) else {
            self.queue.show_nothing();
            self.phones.put.song = None;
            self.phones.put.places.clear();
            return;
        };
        let (place, id, shuffle) = (s.index, id.to_owned(), s.shuffle);
        // The same one at another place, as songs before it went: it's still that play.
        let another = self.phones.put.song.as_ref().is_none_or(|(_, was)| *was != id);
        self.phones.put.song = Some((place, id));
        self.phones.put.places = items.iter().map(|(p, _)| *p).collect();
        let entries = &self.queue.entries;
        if entries.len() == items.len() && entries.iter().zip(&items).all(|(e, (_, t))| e.track.id == t.id) {
            self.queue.index = Some(index);
            for e in &mut self.queue.entries {
                if self.phones.put.queued.contains(&e.track.id) {
                    e.queued = true;
                }
            }
        } else {
            // It's still the album or playlist it was, as long as most of it is.
            let before: std::collections::HashSet<&str> = entries.iter().map(|e| e.track.id.as_str()).collect();
            let kept = items.iter().filter(|(_, t)| before.contains(t.id.as_str())).count();
            let replaced = items.len() > 1 && kept * 2 < items.len();
            if replaced {
                self.queue_source = None;
                self.queue_list = None;
                self.played_search = None;
                self.played_radio = None;
                self.phones.put.from = (None, None);
                self.phones.put.queued.clear();
            }
            let rows: std::collections::HashMap<String, _> = entries.iter().filter_map(|e| Some((e.track.id.clone(), e.row.clone()?))).collect();
            let prev_queued: std::collections::HashSet<String> = if replaced {
                Default::default()
            } else {
                entries.iter().filter(|e| e.queued).map(|e| e.track.id.clone()).collect()
            };
            let order = shuffle.then(|| items.iter().map(|(_, t)| t.id.clone()).collect());
            self.queue.adopt(items.into_iter().map(|(_, t)| t).collect(), index, order);
            for e in &mut self.queue.entries {
                e.row = rows.get(&e.track.id).cloned();
                e.queued = prev_queued.contains(&e.track.id) || self.phones.put.queued.contains(&e.track.id);
            }
            let live: std::collections::HashSet<&str> = self.queue.entries.iter().skip(index + 1).map(|e| e.track.id.as_str()).collect();
            self.phones.put.queued.retain(|id| live.contains(id.as_str()));
        }
        if another {
            let Some(track) = self.current().cloned() else { return };
            self.new_song_shown();
            self.request_art();
            self.show_in_media(&track);
            if is_video_id(&track.id) {
                self.want_lyrics(track);
            } else {
                self.lyrics = Some((track.id, Default::default()));
            }
        }
    }

    /// Every frame: what the phone plays is shown, and what's due is done.
    pub(super) fn sync_place(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        // A jam plays here, and the music in one place.
        if self.jam.active()
            && let Some(away) = &self.phones.place.away
        {
            let (serial, on) = (away.serial(), away.view.shown.playing || away.view.shown.loading);
            if let Some(serial) = serial {
                self.pause_phone(serial);
            }
            self.phone_left();
            if on && self.jam.is_host() && self.resume_at.is_some() {
                self.toggle();
            }
        }
        self.feel_pulse(now);
        if self.phones.place.given_up(now) {
            self.phone_left_with_notice();
        }
        self.phone_knobs();
        self.give_queue();
        self.hand_over();
        if let Some(away) = &mut self.phones.place.away
            && away.wants_songs(now)
            && let Some(serial) = away.serial()
        {
            self.phones.link.send(serial, &serde_json::json!({ "t": "queue" }));
        }
        self.show_phone();
        self.swap_unmute(ctx);
        if let Some(at) = self.phones.place.wake() {
            ctx.request_repaint_after(at.saturating_duration_since(now).max(Duration::from_millis(30)));
        }
    }

    /// A phone that's gone without a word (out of the network's reach) is noticed soon while it's
    /// shown here. Its connection ends then, and a new one takes its place once it's back.
    fn feel_pulse(&mut self, now: Instant) {
        let phones = &mut self.phones;
        let Some(away) = &mut phones.place.away else { return };
        match away.pulse(now) {
            Pulse::Fine => {}
            Pulse::Ask(serial) => {
                let Some(n) = super::next_number(&mut phones.connected, serial) else { return };
                away.probed(n, now);
                phones.link.send(serial, &probe_message(n));
            }
            Pulse::Gone(serial) => {
                log::info!("link: the phone doesn't answer any more");
                phones.link.hang_up(serial);
                // Its end is told a moment later as well, which changes nothing then.
                self.on_closed(serial);
            }
        }
    }

    /// Mute keeps one volume to go back to: each place has its own, as the volume is its own.
    pub(super) fn swap_unmute(&mut self, ctx: &egui::Context) {
        /// What a phone that was muted there is unmuted to.
        const QUIET: f32 = 0.3;
        let there = self.phone_plays();
        if there == self.phones.unmute_kept.is_some() {
            return;
        }
        let id = crate::ui::shell::unmute_id();
        let kept = match self.phones.unmute_kept.take() {
            Some(kept) => kept,
            None => {
                self.phones.unmute_kept = Some(ctx.data(|d| d.get_temp::<f32>(id)));
                Some(Some(self.audio.volume()).filter(|v| *v > 0.0).unwrap_or(QUIET))
            }
        };
        ctx.data_mut(|d| match kept {
            Some(v) => {
                d.insert_temp(id, v);
            }
            None => {
                d.remove::<f32>(id);
            }
        });
    }

    /// A place on this computer, or a speaker, was picked: the music comes back to it.
    pub(in crate::ui) fn back_from_phone(&mut self) {
        let now = Instant::now();
        match self.phones.place.picked(now) {
            Picked::Here => {}
            Picked::CalledOff => log::info!("link: the phone isn't to take over any more"),
            Picked::Ask { .. } if self.phones.place.away.as_ref().is_some_and(|a| !has_song(&a.view.shown)) => self.phone_left(),
            Picked::Ask { serial } => {
                let Some(n) = super::next_number(&mut self.phones.connected, serial) else { return self.phone_left() };
                self.phone_knobs();
                if let Some(away) = &mut self.phones.place.away {
                    away.taking = Some((n, now + GIVES_IN));
                }
                self.phones.link.send(serial, &take_message(n));
            }
            Picked::Gone => self.phone_left(),
        }
    }

    /// Something else is to play while the phone's music is on its way back: it plays here, and
    /// what's there stops. `false`: it isn't on its way.
    pub(in crate::ui) fn phone_stays_behind(&mut self) -> bool {
        let Some(serial) = self.phones.place.away.as_ref().filter(|a| a.taking.is_some()).and_then(Away::serial) else { return false };
        self.pause_phone(serial);
        self.phone_let_go();
        true
    }

    /// The phone's music, as it was asked for: it plays on here, and there until it does.
    pub(super) fn on_given(&mut self, serial: u64, re: u64, give: Give) {
        let Some(away) = self.phones.place.away.as_ref().filter(|a| a.serial() == Some(serial) && a.taking.is_some_and(|(n, _)| n == re)) else { return };
        let (id, speed) = (away.id.clone(), away.view.shown.speed as f32);
        if self.hide_explicit && give.items.get(give.index).is_none_or(|t| t.explicit) {
            return self.phone_left_with_notice();
        }
        log::info!("link: the music comes back, {} songs", give.items.len());
        let from = (self.queue_source.clone(), self.queue_list.clone());
        let mixes = self.queue.mixes();
        let ids = |app: &App| app.queue.entries.iter().map(|e| e.track.id.clone()).collect::<Vec<_>>();
        let before = ids(self);
        let added = self.added_by_hand();
        let queued: Vec<String> = self
            .queue
            .queued_to_come()
            .into_iter()
            .map(|e| e.track.id)
            .chain(self.phones.put.queued.iter().cloned())
            .collect();
        self.phones.place.here();
        self.phone_shown_no_more();
        self.phones.place.handing = Some(Handing::new(id, serial, Instant::now()));
        self.audio.status.show_waiting_at(give.pos);
        self.joining = give.playing.then(|| (Instant::now(), speed));
        self.take_over(give);
        self.queue.mark_added(&added);
        self.queue.restore_queued(queued);
        self.joining = None;
        if ids(self) == before {
            (self.queue_source, self.queue_list) = from;
            self.queue.keep_mixes(mixes);
        }
        self.hand_over();
    }

    /// The music plays here again, or waits as it did there: the phone is to stop. It couldn't
    /// be played: the phone goes on.
    fn hand_over(&mut self) {
        if self.phones.place.handing.is_none() {
            return;
        }
        let waits = !self.buffering && self.resume_at.is_some();
        let started = !self.buffering && !waits && self.audio.status.started(self.generation);
        let Some(h) = &mut self.phones.place.handing else { return };
        match h.step(started, waits, Instant::now()) {
            Hand::Nothing => {}
            Hand::GoOn(serial) => self.phones.link.send(serial, &watch_message(false)),
            Hand::Stop(serial) => {
                self.phones.place.handing = None;
                self.pause_phone(serial);
                self.phones.link.send(serial, &watch_message(false));
            }
            Hand::Over => self.phones.place.handing = None,
        }
    }

    /// Tell the phone at `serial` that the music plays here now.
    pub(super) fn pause_phone(&mut self, serial: u64) {
        if let Some(n) = super::next_number(&mut self.phones.connected, serial) {
            self.phones.link.send(serial, &cmd_message(n, &Cmd::Pause { moved: true }));
        }
    }

    /// The song that came from a phone can't be played here.
    pub(in crate::ui) fn phones_song_failed(&mut self) {
        if let Some(h) = &mut self.phones.place.handing {
            h.failed = true;
        }
    }

    /// The music is to play at the phone at `serial`, or comes from it: another one that plays
    /// stops, and none is shown any more.
    pub(super) fn phone_gives_way(&mut self, serial: u64) {
        if let Some(other) = self.phones.place.away.as_ref().and_then(Away::serial).filter(|s| *s != serial) {
            self.pause_phone(other);
        }
        self.phone_let_go();
    }

    /// The phone isn't shown or controlled any more, whatever comes after it.
    pub(super) fn phone_let_go(&mut self) {
        if let Some(away) = self.phones.place.here() {
            if let Some(serial) = away.serial() {
                self.phones.link.send(serial, &watch_message(false));
            }
            self.phone_shown_no_more();
        }
    }

    fn phone_shown_no_more(&mut self) {
        self.audio.status.show_elsewhere(None);
        self.buffering = false;
        self.phones.put = Default::default();
        self.phones.due = true;
    }

    fn phone_left_with_notice(&mut self) {
        // One that's just gone is gone: there was a notice of that all along.
        let asked = self.phones.place.away.as_ref().filter(|a| a.taking.is_some()).map(|a| a.name.clone());
        self.phone_left();
        if let Some(name) = asked {
            self.toast(crate::tr!("settings-link-not-back", name = name.as_str()));
        }
    }

    /// The place is here again without the phone: its queue waits here, paused where it was.
    pub(super) fn phone_left(&mut self) {
        let Some(away) = &self.phones.place.away else { return };
        log::info!("link: the place is here again, without the phone's music");
        let (id, now) = (away.id.clone(), Instant::now());
        let (mut at, dur) = (away.view.pos(now), away.view.shown.dur);
        let added = self.added_by_hand();
        let queued: Vec<String> = self.phones.put.queued.iter().cloned().collect();
        self.phone_let_go();
        // The room's song comes in its place.
        if self.jam.guest() {
            return;
        }
        self.queue.mark_added(&added);
        self.queue.restore_queued(queued);
        if self.queue.drop_unnamed() {
            at = Duration::ZERO;
        } else {
            self.queue.note_length(dur);
        }
        let Some(track) = self.current().cloned() else {
            self.resume_at = None;
            return;
        };
        // It may have gone on to the next one since.
        if !dur.is_zero() && at + Duration::from_secs(1) >= dur {
            at = Duration::ZERO;
        }
        self.audio.status.show_waiting_at(at);
        self.hold_at(&track, at);
        self.phones.place.left = Some((id, self.generation));
    }

    /// A phone's answer that it won't do number `n`.
    pub(super) fn on_phone_refused(&mut self, serial: u64, n: u64, code: &str) {
        let Some(away) = self.phones.place.away.as_mut().filter(|a| a.serial() == Some(serial)) else { return };
        // Only a reason that's known here: anything else is the phone's own text.
        let why = ["bad", "empty", "jam", "moved"].into_iter().find(|known| *known == code).unwrap_or("no known reason");
        log::info!("link: the phone didn't do it ({why})");
        if away.taking.is_some_and(|(taken, _)| taken == n) {
            return self.phone_left_with_notice();
        }
        if away.refused(n) {
            let name = away.name.clone();
            self.toast(crate::tr!("settings-link-not-moved", name = name.as_str()));
        }
    }
}

/// `App::queue_to_give`'s answer: the message, and the songs in it with the one that plays.
pub(super) type Given = Result<(Value, Vec<Track>, usize), &'static str>;
