//! The play queue: its songs, the one playing, repeat, shuffle, and the songs of a
//! playlist still coming in. Only the state: the app starts the songs these pick, prefetches,
//! and asks for radio.

use std::sync::Arc;

use crate::jam::QueueEntry as JamEntry;
use crate::model::Track;

/// A song at one place in the playback queue.
#[derive(Clone, Default)]
pub struct Entry {
    pub track: Track,
    pub jam: Option<Arc<JamEntry>>,
    /// Part of the list the queue was started from (not added via Play next / Add to queue,
    /// Smart shuffle, autoplay, or a jam).
    from_source: bool,
}

impl Entry {
    pub fn new(track: Track, jam: Option<JamEntry>) -> Self {
        Self { track, jam: jam.map(Arc::new), from_source: false }
    }

    fn source(track: Track) -> Self {
        Self { track, jam: None, from_source: true }
    }

    pub fn jam_id(&self) -> Option<&str> {
        self.jam.as_ref().map(|e| e.id.as_str())
    }
}

impl From<Track> for Entry {
    fn from(track: Track) -> Self {
        Self::new(track, None)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Repeat {
    Off,
    All,
    One,
}

impl Repeat {
    /// Where a Repeat button goes next: off, all, one, off.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// A playlist's load whose next pages also go to the queue (mixed into what's still to
/// come while shuffle is on). `ran_out`: playback reached the end of what had come, and
/// carries on when more does (or the load ends).
#[derive(Clone)]
pub struct QueueFill {
    pub id: String,
    pub load: u64,
    pub ran_out: bool,
}

/// What taking a song out of the queue left playback with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemovedTrack {
    /// Another song than the one playing went; playback carries on.
    Other,
    /// The song playing went and `index` now sits on the next song to play.
    Advanced,
    /// The song playing was the last one (and Repeat all isn't on); nothing follows yet.
    Ended,
    /// The song playing was the only one; the queue is now empty.
    Emptied,
}

/// More of a playlist joined the queue.
pub struct Filled {
    /// Playback was waiting for it: go on to the next song.
    pub ran_out: bool,
    /// Playback had no current song while waiting; `index` now sits on the first new song.
    pub play_current: bool,
    /// The song playing was the last one before.
    pub was_at_end: bool,
}

pub struct Queue {
    pub entries: Vec<Entry>,
    /// Songs that joined after it started (autoplay's, Play next, Add to queue): while one
    /// plays, it isn't the album or playlist it was started from that's playing.
    elsewhere: std::collections::HashSet<String>,
    /// The song playing (or paused, or loading).
    pub index: Option<usize>,
    pub repeat: Repeat,
    /// Shuffle is on: the songs' ids in the order they had, to go back to when it's off.
    /// A new queue starts with it off.
    unshuffled: Option<Vec<String>>,
    /// The queue is a playlist played while its songs were still coming in: the rest
    /// join the queue as they arrive.
    pub fill: Option<QueueFill>,
    /// Explicit songs are hidden: none join, and a queue started with some leaves them out.
    pub hide_explicit: bool,
    /// Smart shuffle's songs mixed in since shuffle went on (see `mix_in`).
    mixed: std::collections::HashSet<String>,
}

/// Smart shuffle mixes one song in after every this many.
const MIX_EVERY: usize = 3;

/// The queue as it was before a removal or a clear, for Undo: it comes back only onto
/// the queue that change left, untouched since.
pub struct Saved {
    entries: Vec<Entry>,
    elsewhere: std::collections::HashSet<String>,
    index: Option<usize>,
    fill: Option<QueueFill>,
    /// Shuffle as it was: the order to go back to.
    unshuffled: Option<Vec<String>>,
    /// Smart shuffle's songs mixed into `entries`.
    mixed: std::collections::HashSet<String>,
    /// What the change left: its songs and the one playing.
    left: Fingerprint,
    /// Pages of the playlist it was filling from that came in since (and whether more
    /// were to come): they join it as it comes back.
    pages: Vec<(Vec<Track>, bool)>,
}

type Fingerprint = (Vec<(String, Option<String>)>, Option<usize>);

/// How many songs before and after the current one a saved session keeps: liked-songs
/// queues can run to 1000+ songs.
const SAVED_BEFORE: usize = 50;
const SAVED_AFTER: usize = 150;

impl Queue {
    pub fn new(repeat: Repeat) -> Self {
        Self { entries: Vec::new(), elsewhere: Default::default(), index: None, repeat, unshuffled: None, fill: None, hide_explicit: false, mixed: Default::default() }
    }

    pub fn shuffled(&self) -> bool {
        self.unshuffled.is_some()
    }

    /// Shuffle off, leaving the songs as they are.
    pub fn clear_shuffle(&mut self) {
        self.unshuffled = None;
        self.mixed.clear();
    }

    pub fn current(&self) -> Option<&Track> {
        self.current_entry().map(|e| &e.track)
    }

    pub fn current_entry(&self) -> Option<&Entry> {
        self.index.and_then(|i| self.entries.get(i))
    }

    /// The song playing joined after the queue started, rather than being what it was
    /// started with.
    pub fn plays_elsewhere(&self) -> bool {
        self.current().is_some_and(|t| self.elsewhere.contains(&t.id))
    }

    /// Song `i` came from what the queue was started from (not added since, mixed in,
    /// or queued in a jam).
    pub fn is_from_source(&self, i: usize) -> bool {
        self.entries.get(i).is_some_and(|e| e.from_source && e.jam.is_none() && !self.mixed.contains(&e.track.id))
    }

    fn note_added(&mut self, id: &str) {
        if !self.entries.iter().any(|e| e.track.id == id) {
            self.elsewhere.insert(id.to_owned());
        }
    }

    /// The song playing is the last one.
    pub fn at_end(&self) -> bool {
        self.index.is_some_and(|i| i + 1 >= self.entries.len())
    }

    /// Play `tracks` from `start`; `fill`: a playlist still coming in, whose other songs
    /// follow. False (and nothing changes) when there are none. With explicit songs hidden
    /// they're left out, and an explicit `start` plays the next song that isn't.
    pub fn replace(&mut self, mut tracks: Vec<Track>, mut start: usize, fill: Option<QueueFill>) -> bool {
        if self.hide_explicit {
            start = tracks.iter().take(start).filter(|t| !t.explicit).count();
            tracks.retain(|t| !t.explicit);
        }
        if tracks.is_empty() {
            return false;
        }
        self.fill = fill;
        self.index = Some(start.min(tracks.len() - 1));
        self.entries = tracks.into_iter().map(Entry::source).collect();
        self.elsewhere.clear();
        self.unshuffled = None;
        self.mixed.clear();
        true
    }

    /// `replace`, with shuffle carrying over as repeat does: on, the song picked plays first
    /// and the rest are shuffled behind it, as the Shuffle button would (#376).
    pub fn replace_keeping_shuffle(&mut self, tracks: Vec<Track>, start: usize, fill: Option<QueueFill>) -> bool {
        let shuffled = self.shuffled();
        let played = self.replace(tracks, start, fill);
        if played && shuffled {
            self.toggle_shuffle();
        }
        played
    }

    /// Only the song playing is left, for a radio from it to follow, without it starting
    /// over. Unlike `replace` it stays when it's an explicit one left to finish.
    pub fn keep_current(&mut self) -> Option<Track> {
        let cur = self.current_entry()?.clone();
        let track = cur.track.clone();
        self.entries = vec![cur];
        self.index = Some(0);
        self.elsewhere.clear();
        self.unshuffled = None;
        self.mixed.clear();
        self.fill = None;
        Some(track)
    }

    /// Play `tracks` shuffled, with shuffle on (see `shuffle_to_play`): false as `replace`.
    pub fn replace_shuffled(&mut self, mut tracks: Vec<Track>, fill: Option<QueueFill>) -> bool {
        let order = tracks.iter().map(|t| t.id.clone()).collect();
        super::shuffle_to_play(&mut tracks, self);
        let played = self.replace(tracks, 0, fill);
        if played {
            self.unshuffled = Some(order);
            self.mixed.clear();
        }
        played
    }

    /// Take up a queue from elsewhere (last session, another device), at `index`, which
    /// the caller has checked is one of `tracks`.
    /// `unshuffled`: shuffled, the order to go back to (see `saved_order`).
    pub fn adopt(&mut self, tracks: Vec<Track>, index: usize, unshuffled: Option<Vec<String>>) {
        self.entries = tracks.into_iter().map(Entry::source).collect();
        self.elsewhere.clear();
        self.index = Some(index);
        self.fill = None;
        self.unshuffled = unshuffled;
        self.mixed.clear();
        self.drop_explicit();
    }

    /// With explicit songs hidden, take them out, all but the one playing.
    pub fn drop_explicit(&mut self) {
        if !self.hide_explicit {
            return;
        }
        let mut i = 0;
        let (cur, mut index) = (self.index, self.index);
        self.entries.retain(|e| {
            let keep = !e.track.explicit || Some(i) == cur;
            if !keep && cur.is_some_and(|c| i < c) {
                index = index.map(|c| c - 1);
            }
            i += 1;
            keep
        });
        self.index = index;
    }

    /// Next, or the end of a song: true when there's a song to play. At the end of a
    /// playlist still coming in, playback waits for its next songs. (Repeating one song
    /// is the caller's: a song's end replays it rather than coming here.)
    pub fn advance(&mut self) -> bool {
        let Some(i) = self.index else { return false };
        if i + 1 < self.entries.len() {
            self.index = Some(i + 1);
        } else if let Some(fill) = &mut self.fill {
            fill.ran_out = true;
            return false;
        } else if self.repeat == Repeat::All && !self.entries.is_empty() {
            self.index = Some(0);
        } else {
            return false;
        }
        // An explicit song left to finish when those were hidden goes once it has.
        self.drop_explicit();
        !self.current().is_some_and(|t| self.hide_explicit && t.explicit)
    }

    /// Back to the song before: false at the first.
    pub fn back(&mut self) -> bool {
        match self.index.filter(|&i| i > 0) {
            Some(i) => {
                self.index = Some(i - 1);
                self.drop_explicit();
                true
            }
            None => false,
        }
    }

    /// What plays after the current song, to fetch ahead.
    pub fn upcoming(&self) -> Option<&Track> {
        let i = self.index?;
        let entry = match self.repeat {
            Repeat::One => None,
            Repeat::All => self.entries.get(i + 1).or(self.entries.first()),
            Repeat::Off => self.entries.get(i + 1),
        };
        entry.map(|e| &e.track)
    }

    /// A song started: it no longer waits for a playlist's next songs.
    pub fn started(&mut self) {
        if let Some(fill) = &mut self.fill {
            fill.ran_out = false;
        }
    }

    /// Shuffle on: the song playing first, then all the others shuffled, those already
    /// played too (and what of a playlist is still coming in, as it comes). Off: the songs
    /// back in the order they had, going on from the song playing (see `unshuffle`).
    pub fn toggle_shuffle(&mut self) {
        if let Some(order) = self.unshuffled.take() {
            self.drop_mixed();
            return self.unshuffle(&order);
        }
        // Nothing to shuffle: the next queue would turn it off anyway.
        if self.entries.is_empty() {
            return;
        }
        self.unshuffled = Some(self.entries.iter().map(|e| e.track.id.clone()).collect());
        self.mixed.clear();
        let cur = self.index.filter(|&i| i < self.entries.len());
        if let Some(c) = cur {
            self.entries[..=c].rotate_right(1);
            self.index = Some(0);
        }
        let (done, rest) = self.entries.split_at_mut(usize::from(cur.is_some()));
        super::shuffle(rest, done, |e| &e.track);
    }

    /// Put the songs in `order` (ids, of the songs shuffle started with and those that came
    /// in since), the song playing in its place there, so what comes after it plays next.
    /// Songs that joined while shuffled (Play next, Add to queue, autoplay) stay beside it:
    /// those that were to come right after it, those that played right before.
    fn unshuffle(&mut self, order: &[String]) {
        // Nothing playing: the songs in their order, any that joined last.
        let cur = self.index.filter(|&i| i < self.entries.len());
        // Each song's place in `order`, a song in it twice taking its places in turn.
        let mut places: std::collections::HashMap<&str, std::collections::VecDeque<usize>> = Default::default();
        for (i, id) in order.iter().enumerate() {
            places.entry(id).or_default().push_back(i);
        }
        let place: Vec<Option<usize>> = self.entries.iter().map(|e| places.get_mut(e.track.id.as_str()).and_then(|p| p.pop_front())).collect();
        // Where the song playing goes: its place, or (one that joined) after the nearest
        // song before it that has one.
        let at = match cur {
            None => (order.len(), 2),
            Some(cur) => match place[cur] {
                Some(p) => (p, 1),
                None => place[..cur].iter().rev().flatten().next().map_or((0, 0), |&p| (p, 2)),
            },
        };
        let key = |i: usize| match place[i] {
            Some(p) => (p, 1),
            None if at.1 != 1 => at,
            None => (at.0, if Some(i) < cur { 0 } else { 2 }),
        };
        // Stable: songs with one key keep the order they had.
        let mut new: Vec<usize> = (0..self.entries.len()).collect();
        new.sort_by_key(|&i| key(i));
        self.index = cur.and_then(|cur| new.iter().position(|&i| i == cur));
        let mut old: Vec<Entry> = self.entries.iter_mut().map(std::mem::take).collect();
        self.entries = new.into_iter().map(|i| std::mem::take(&mut old[i])).collect();
    }

    /// Play the entry after the current song: true when nothing was playing, so it starts now.
    pub fn play_next(&mut self, entry: impl Into<Entry>) -> bool {
        let at = self.index.map_or(0, |i| i + 1).min(self.entries.len());
        let mut entry = entry.into();
        entry.from_source = false;
        self.note_added(&entry.track.id);
        self.entries.insert(at, entry);
        if self.index.is_some() {
            return false;
        }
        self.index = Some(0);
        true
    }

    /// Entries after the current song (`next`), in their order, or at the end: true when
    /// nothing was playing, so the first starts now.
    pub fn add_many(&mut self, entries: Vec<Entry>, next: bool) -> bool {
        if next && self.index.is_some() {
            // Each goes in right after the current song, so the last first.
            for e in entries.into_iter().rev() {
                self.play_next(e);
            }
            return false;
        }
        let mut start = false;
        for e in entries {
            start |= self.enqueue(e);
        }
        start
    }

    /// The entry is the current song, the one before it played and what was to come
    /// still after it.
    pub fn play_now(&mut self, entry: impl Into<Entry>) {
        if !self.play_next(entry) {
            self.index = self.index.map(|i| i + 1);
        }
    }

    /// Add the entry at the end: true when nothing was playing, so it starts now.
    pub fn enqueue(&mut self, entry: impl Into<Entry>) -> bool {
        let mut entry = entry.into();
        entry.from_source = false;
        self.note_added(&entry.track.id);
        self.entries.push(entry);
        if self.index.is_some() {
            return false;
        }
        self.index = Some(self.entries.len() - 1);
        true
    }

    /// Take song `i` out, unless it's the one playing: the queue before, for Undo.
    pub fn remove(&mut self, i: usize) -> Option<Saved> {
        if i >= self.entries.len() || Some(i) == self.index {
            return None;
        }
        let before = self.save();
        self.entries.remove(i);
        if let Some(cur) = self.index.filter(|&c| c > i) {
            self.index = Some(cur - 1);
        }
        Some(self.left(before))
    }

    /// Take song `i` out, including the one playing: the queue before (for Undo) and what
    /// playback is left with.
    pub fn remove_at(&mut self, i: usize) -> Option<(Saved, RemovedTrack)> {
        if i >= self.entries.len() {
            return None;
        }
        if Some(i) != self.index {
            return self.remove(i).map(|saved| (saved, RemovedTrack::Other));
        }
        let before = self.save();
        self.entries.remove(i);
        let outcome = if i < self.entries.len() {
            self.index = Some(i);
            RemovedTrack::Advanced
        } else if let Some(fill) = &mut self.fill {
            fill.ran_out = true;
            self.index = None;
            if self.entries.is_empty() { RemovedTrack::Emptied } else { RemovedTrack::Ended }
        } else if self.entries.is_empty() {
            self.index = None;
            RemovedTrack::Emptied
        } else if self.repeat == Repeat::All {
            self.index = Some(0);
            RemovedTrack::Advanced
        } else {
            self.index = None;
            RemovedTrack::Ended
        };
        Some((self.left(before), outcome))
    }

    /// Everything but the song playing goes, the songs played before it too, and a
    /// playlist still coming in stops joining: the queue before, for Undo. `None` when
    /// there's nothing to take out.
    pub fn clear(&mut self) -> Option<Saved> {
        let keep = self.current_entry().cloned();
        if self.entries.len() <= usize::from(keep.is_some()) && self.fill.is_none() {
            return None;
        }
        let before = self.save();
        self.entries = keep.into_iter().collect();
        self.index = self.index.map(|_| 0);
        self.fill = None;
        Some(self.left(before))
    }

    /// The queue as it was before a change, if nothing has changed it since: `None`
    /// (and nothing changes) otherwise. True when playback was waiting at the end for more
    /// and now has a next song to go on to.
    /// `playing_it`: what's playing is the playlist it was filling from.
    pub fn restore(&mut self, s: Saved, playing_it: impl Fn(&str) -> bool) -> Option<bool> {
        if self.fingerprint() != s.left {
            return None;
        }
        // Only carry a waiting fill when a song was still playing; after the playing
        // song itself was removed, restoring replays it rather than skipping past it.
        let waiting = self.index.is_some() && self.fill.as_ref().is_some_and(|f| f.ran_out);
        (self.entries, self.elsewhere, self.index, self.fill, self.unshuffled, self.mixed) = (s.entries, s.elsewhere, s.index, s.fill, s.unshuffled, s.mixed);
        for (tracks, more) in s.pages {
            let Some(f) = &self.fill else { break };
            let (id, load) = (f.id.clone(), f.load);
            self.fill_from(&id, load, tracks, more, playing_it(&id));
        }
        if !waiting {
            return Some(false);
        }
        if self.at_end() && let Some(f) = &mut self.fill {
            f.ran_out = true;
        }
        Some(!self.at_end())
    }

    /// [`Self::fill_from`], with `saved` (the queue before a change, for Undo) getting
    /// the page too when it was filling from that load. Joining this queue then isn't a
    /// change that keeps it from coming back.
    pub fn fill_saved(&mut self, saved: Option<&mut Saved>, id: &str, load: u64, tracks: Vec<Track>, more: bool, playing_it: bool) -> Option<Filled> {
        let Some(s) = saved.filter(|s| s.fill.as_ref().is_some_and(|f| f.id == id && f.load == load)) else {
            return self.fill_from(id, load, tracks, more, playing_it);
        };
        let untouched = self.fingerprint() == s.left;
        s.pages.push((tracks.clone(), more));
        let filled = self.fill_from(id, load, tracks, more, playing_it);
        if untouched {
            s.left = self.fingerprint();
        }
        filled
    }

    fn save(&self) -> Saved {
        Saved { entries: self.entries.clone(), elsewhere: self.elsewhere.clone(), index: self.index, fill: self.fill.clone(), unshuffled: self.unshuffled.clone(), mixed: self.mixed.clone(), left: Default::default(), pages: Vec::new() }
    }

    fn left(&self, mut before: Saved) -> Saved {
        before.left = self.fingerprint();
        before
    }

    fn fingerprint(&self) -> Fingerprint {
        (self.entries.iter().map(|e| (e.track.id.clone(), e.jam_id().map(str::to_owned))).collect(), self.index)
    }

    /// Move song `from` to the gap `gap` between songs (0 is above the first), both counted
    /// before the move, as YouTube Music's own queue does: a song already played can come
    /// back after the one playing, and one to come can go before it. The song playing goes
    /// on playing wherever it ends up. False when it wouldn't change anything.
    pub fn move_track(&mut self, from: usize, gap: usize) -> bool {
        if from >= self.entries.len() || gap > self.entries.len() || gap == from || gap == from + 1 {
            return false;
        }
        let t = self.entries.remove(from);
        let to = if gap > from { gap - 1 } else { gap };
        self.entries.insert(to, t);
        self.index = self.index.map(|i| match i {
            _ if i == from => to,
            _ if from < i && to >= i => i - 1,
            _ if from > i && to <= i => i + 1,
            _ => i,
        });
        true
    }

    /// Put an entry dragged in from another list at the gap `gap` between songs (0 is above the
    /// first). The song playing goes on playing.
    pub fn insert_at(&mut self, gap: usize, entry: impl Into<Entry>) {
        let gap = gap.min(self.entries.len());
        let mut entry = entry.into();
        entry.from_source = false;
        self.note_added(&entry.track.id);
        self.entries.insert(gap, entry);
        if let Some(i) = &mut self.index
            && gap <= *i
        {
            *i += 1;
        }
    }

    /// Smart shuffle: `tracks` (a radio's) mixed into what's still to come while shuffled,
    /// one after every `MIX_EVERY` songs past the next one (it may be loading already),
    /// without songs already queued. They go again with shuffle (see `drop_mixed`).
    pub fn mix_in(&mut self, tracks: Vec<Track>) {
        let Some(i) = self.index.filter(|_| self.unshuffled.is_some()) else { return };
        let mut have: std::collections::HashSet<String> = self.entries.iter().map(|e| e.track.id.clone()).collect();
        let mut at = i + 1;
        for t in tracks.into_iter().filter(|t| !(self.hide_explicit && t.explicit) && have.insert(t.id.clone())) {
            at += MIX_EVERY;
            if at > self.entries.len() {
                break;
            }
            self.mixed.insert(t.id.clone());
            self.elsewhere.insert(t.id.clone());
            self.entries.insert(at, t.into());
            at += 1;
        }
    }

    /// Whether Smart shuffle mixed this song in.
    pub fn is_mixed(&self, id: &str) -> bool {
        self.mixed.contains(id)
    }

    /// Smart shuffle's songs still to come go (shuffle went off, or Smart shuffle did).
    pub fn drop_mixed(&mut self) {
        let mixed = std::mem::take(&mut self.mixed);
        let Some(cur) = self.index else { return };
        let mut i = 0;
        self.entries.retain(|e| {
            i += 1;
            i - 1 <= cur || e.jam.is_some() || !mixed.contains(&e.track.id)
        });
    }

    /// Radio songs for `seed` join the end, without the seed or songs already queued.
    /// Returns whether the song playing was the last one.
    pub fn add_radio(&mut self, seed: &str, tracks: Vec<Track>) -> bool {
        let have: std::collections::HashSet<String> = self.entries.iter().map(|e| e.track.id.clone()).collect();
        let was_at_end = self.at_end();
        let added: Vec<Track> = tracks.into_iter().filter(|t| t.id != seed && !have.contains(&t.id) && !(self.hide_explicit && t.explicit)).collect();
        self.elsewhere.extend(added.iter().map(|t| t.id.clone()));
        self.entries.extend(added.into_iter().map(Entry::from));
        was_at_end
    }

    /// The next page of the playlist the queue fills from (`id`, `load`) joins it; `more`:
    /// pages still follow. `playing_it`: the queue still plays that playlist. `None` when
    /// the page doesn't apply (though the last one still ends the fill); an empty last
    /// page that does still says whether playback was waiting for it.
    pub fn fill_from(&mut self, id: &str, load: u64, tracks: Vec<Track>, more: bool, playing_it: bool) -> Option<Filled> {
        let fill = self.fill.as_mut().filter(|f| f.id == id && f.load == load)?;
        let ran_out = std::mem::take(&mut fill.ran_out);
        if !more {
            self.fill = None;
        }
        if !playing_it {
            return None;
        }
        let hide = self.hide_explicit;
        // A song Smart shuffle mixed in is the playlist's own after all: its copy from here
        // stays, and the mixed-in one, if still to come, goes.
        for t in tracks.iter().filter(|t| !(hide && t.explicit)) {
            if self.mixed.remove(&t.id) {
                self.elsewhere.remove(&t.id);
                if let Some(cur) = self.index
                    && let Some(at) = self.entries.iter().skip(cur + 1).position(|e| e.jam.is_none() && e.track.id == t.id)
                {
                    self.entries.remove(cur + 1 + at);
                }
            }
        }
        let was_at_end = self.at_end();
        let old_len = self.entries.len();
        let was_empty_index = self.index.is_none();
        if let Some(order) = &mut self.unshuffled {
            order.extend(tracks.iter().map(|t| t.id.clone()));
        }
        self.entries.extend(tracks.into_iter().filter(|t| !(hide && t.explicit)).map(Entry::source));
        if self.unshuffled.is_some() {
            // Mixed into what's still to come, past the next song (it may be loading already).
            // With no song playing (the last one was removed while waiting), only the new
            // tracks shuffle so already-played songs stay in place.
            let from = self.index.map_or(old_len, |i| i + if was_at_end { 1 } else { 2 }).min(self.entries.len());
            let (done, rest) = self.entries.split_at_mut(from);
            super::shuffle(rest, done, |e| &e.track);
        }
        let play_current = if ran_out && was_empty_index {
            if self.entries.len() > old_len {
                self.index = Some(old_len);
                true
            } else if more {
                if let Some(f) = &mut self.fill {
                    f.ran_out = true;
                }
                false
            } else if self.repeat == Repeat::All && !self.entries.is_empty() {
                self.index = Some(0);
                true
            } else {
                false
            }
        } else {
            false
        };
        Some(Filled { ran_out: ran_out && !was_empty_index, play_current, was_at_end })
    }

    /// Every song in the queue, in its order and each once: what Save queue puts in a
    /// playlist. Play next and Add to queue can queue a song again, and it'd go in twice.
    pub fn songs_once(&self) -> Vec<Track> {
        let mut seen = std::collections::HashSet::new();
        self.entries.iter().map(|e| &e.track).filter(|t| seen.insert(t.id.as_str())).cloned().collect()
    }

    /// The part of the queue a saved session keeps, and the current song's place in it.
    pub fn saved(&self) -> Option<(Vec<Track>, usize)> {
        let (entries, index) = self.saved_entries()?;
        Some((entries.iter().map(|e| e.track.clone()).collect(), index))
    }

    fn saved_entries(&self) -> Option<(&[Entry], usize)> {
        let i = self.index?;
        let from = i.saturating_sub(SAVED_BEFORE);
        let to = (i + SAVED_AFTER).min(self.entries.len());
        Some((&self.entries[from..to], i - from))
    }

    /// Shuffled, the order to go back to of the songs a saved session keeps (`saved`).
    pub fn saved_order(&self) -> Option<Vec<String>> {
        let (kept, _) = self.saved_entries()?;
        let ids: std::collections::HashSet<&str> = kept.iter().map(|e| e.track.id.as_str()).collect();
        Some(self.unshuffled.as_ref()?.iter().filter(|id| ids.contains(id.as_str())).cloned().collect())
    }

    /// Of the songs a saved session keeps, those Smart shuffle mixed in, so they're still
    /// its after a restart: shuffle going off takes them out again.
    pub fn saved_mixed(&self) -> Vec<String> {
        let Some((kept, _)) = self.saved_entries() else { return Vec::new() };
        kept.iter().filter(|e| e.jam.is_none() && self.mixed.contains(&e.track.id)).map(|e| e.track.id.clone()).collect()
    }

    /// A restored session's Smart shuffle songs (`saved_mixed`), while it's still shuffled.
    pub fn restore_mixed(&mut self, ids: Vec<String>) {
        if self.shuffled() {
            self.mixed = ids.into_iter().filter(|id| self.entries.iter().any(|e| e.track.id == *id)).collect();
            for e in &mut self.entries {
                if self.mixed.contains(&e.track.id) {
                    e.from_source = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Entry, JamEntry, Queue, QueueFill, RemovedTrack, Repeat, Track};

    #[test]
    fn autoplay_and_added_songs_arent_what_the_queue_was_started_from() {
        let mut q = Queue::new(Repeat::Off);
        q.replace(vec![track("a"), track("b")], 0, None);
        assert!(!q.plays_elsewhere());
        q.play_next(track("next"));
        q.enqueue(track("last"));
        q.add_radio("b", vec![track("radio"), track("a")]);
        let ids: Vec<&str> = q.entries.iter().map(|e| e.track.id.as_str()).collect();
        assert_eq!(ids, ["a", "next", "b", "last", "radio"]);
        for (i, elsewhere) in [false, true, false, true, true].into_iter().enumerate() {
            q.index = Some(i);
            assert_eq!(q.plays_elsewhere(), elsewhere, "{}", ids[i]);
        }
        // Back to a song of its own, and a new queue forgets them.
        assert!(q.back() && q.back());
        assert!(!q.plays_elsewhere());
        q.replace(vec![track("radio")], 0, None);
        assert!(!q.plays_elsewhere());
    }

    #[test]
    fn smart_shuffle_mixes_one_in_every_three_and_takes_them_out_with_shuffle() {
        let mut q = Queue::new(Repeat::Off);
        let songs: Vec<Track> = ["a", "b", "c", "d", "e", "f", "g", "h"].map(track).into();
        // Not shuffled: nothing joins.
        q.replace(songs.clone(), 0, None);
        q.mix_in(vec![track("r1")]);
        assert_eq!(q.entries.len(), 8);
        q.replace_shuffled(songs, None);
        let before: Vec<String> = q.entries.iter().map(|e| e.track.id.clone()).collect();
        // Songs already queued don't come again, and none goes past the end.
        q.mix_in(vec![track("r1"), track(&before[3]), track("r1"), track("r2"), track("r3")]);
        let mixed: Vec<usize> = q.entries.iter().enumerate().filter(|(_, e)| e.track.id.starts_with('r')).map(|(i, _)| i).collect();
        assert_eq!(mixed, [4, 8], "{:?}", ids(&q));
        assert!(q.is_mixed(&q.entries[4].track.id) && !q.is_mixed(&q.entries[3].track.id));
        assert!(q.advance() && q.advance());
        let playing = q.current().unwrap().id.clone();
        q.toggle_shuffle();
        // Off: the ones still to come go, the song playing stays playing.
        assert_eq!(q.current().unwrap().id, playing);
        assert!(!q.entries.iter().any(|e| e.track.id.starts_with('r')), "{:?}", ids(&q));
        assert_eq!(q.entries.len(), 8);
    }

    #[test]
    fn smart_shuffles_songs_dont_carry_over_into_the_next_queue() {
        let songs: Vec<Track> = ["a", "b", "c", "d", "e", "f", "g", "h"].map(track).into();
        let mut q = Queue::new(Repeat::Off);
        q.replace_shuffled(songs, None);
        q.mix_in(vec![track("r1")]);
        assert!(q.entries.iter().any(|e| e.track.id == "r1"));
        // An album with that song in it, played in order: it's the album's own now.
        q.replace(vec![track("x"), track("r1"), track("y")], 0, None);
        q.drop_mixed();
        assert_eq!(ids(&q), ["x", "r1", "y"]);
    }

    #[test]
    fn shuffle_carries_over_to_a_song_picked_from_a_list() {
        let list: Vec<Track> = ["a", "b", "c", "d", "e", "f"].map(track).into();
        let mut q = Queue::new(Repeat::Off);
        // Off: the list in its order, from the song picked.
        assert!(q.replace_keeping_shuffle(list.clone(), 3, None));
        assert!(!q.shuffled());
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "d", "e", "f"], Some(3)));
        // On: still on, the song picked first and the whole list behind it.
        q.toggle_shuffle();
        assert!(q.replace_keeping_shuffle(list.clone(), 3, None));
        assert!(q.shuffled());
        assert_eq!((q.index, q.current().unwrap().id.as_str()), (Some(0), "d"));
        let mut all = ids(&q);
        all.sort();
        assert_eq!(all, ["a", "b", "c", "d", "e", "f"]);
        // Turning it off puts the list back in order, going on from the song playing.
        q.toggle_shuffle();
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "d", "e", "f"], Some(3)));
        // A plain replace (a radio) still turns it off.
        q.toggle_shuffle();
        q.replace(vec![track("r")], 0, None);
        assert!(!q.shuffled());
    }

    #[test]
    fn a_mixed_in_song_the_playlist_has_too_stays_once_with_shuffle_off() {
        let songs: Vec<Track> = ["a", "b", "c", "d", "e", "f", "g", "h"].map(track).into();
        let mut q = Queue::new(Repeat::Off);
        q.replace_shuffled(songs, filling("PL1", 1));
        q.mix_in(vec![track("p9")]);
        // The playlist's next page has it: the mixed-in copy still to come goes.
        q.fill_from("PL1", 1, vec![track("p9"), track("i")], false, true);
        assert_eq!(q.entries.iter().filter(|e| e.track.id == "p9").count(), 1, "{:?}", ids(&q));
        q.toggle_shuffle();
        assert_eq!(q.entries.iter().filter(|e| e.track.id == "p9").count(), 1, "{:?}", ids(&q));
        assert_eq!(q.entries.len(), 10);
    }

    #[test]
    fn a_song_already_queued_stays_part_of_it_when_added_again() {
        let mut q = Queue::new(Repeat::Off);
        q.replace(vec![track("a"), track("b")], 0, None);
        q.enqueue(track("b"));
        q.index = Some(1);
        assert!(!q.plays_elsewhere());
    }

    #[test]
    fn hidden_explicit_songs_stay_out_of_the_queue() {
        let e = |id: &str| Track { explicit: true, ..track(id) };
        let mut q = Queue::new(Repeat::Off);
        q.hide_explicit = true;
        // Started at an explicit song: the next clean one plays, or else the last.
        assert!(q.replace(vec![e("a"), track("b"), e("c"), track("d"), e("f")], 2, None));
        assert_eq!((ids(&q), q.current().unwrap().id.as_str()), (vec!["b", "d"], "d"));
        assert!(q.replace(vec![track("b"), e("c")], 1, None));
        assert_eq!(q.current().unwrap().id, "b");
        assert!(!q.replace(vec![e("c")], 0, None));
        // Radio and a playlist's next pages leave them out too.
        q.add_radio("b", vec![e("r1"), track("r2")]);
        q.fill = filling("PL1", 1);
        q.fill_from("PL1", 1, vec![e("p1"), track("p2")], false, true);
        assert_eq!(ids(&q), ["b", "r2", "p2"]);
        // Turned on with some queued: all go but the one playing.
        let mut q = queue(&["a", "b", "c", "d"], 2, Repeat::Off);
        for i in [0, 2, 3] {
            q.entries[i].track.explicit = true;
        }
        q.drop_explicit();
        assert_eq!(ids(&q).len(), 4);
        q.hide_explicit = true;
        q.drop_explicit();
        assert_eq!((ids(&q), q.index), (vec!["b", "c"], Some(1)));
        // It goes once playback moves on, and Repeat All doesn't come back to it.
        q.repeat = Repeat::All;
        assert!(q.advance());
        assert_eq!((ids(&q), q.index), (vec!["b"], Some(0)));
        let mut q = queue(&["a"], 0, Repeat::All);
        q.entries[0].track.explicit = true;
        q.hide_explicit = true;
        assert!(!q.advance());
    }

    #[test]
    fn save_queue_takes_every_song_once_in_queue_order() {
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        q.play_next(track("c"));
        q.enqueue(track("a"));
        q.enqueue(track("d"));
        assert_eq!(ids(&q), ["a", "b", "c", "c", "a", "d"]);
        let saved: Vec<String> = q.songs_once().into_iter().map(|t| t.id).collect();
        assert_eq!(saved, ["a", "b", "c", "d"]);
        assert!(Queue::new(Repeat::Off).songs_once().is_empty());
    }

    /// An album's songs go next in their order, or at the end; into an empty queue, the
    /// first plays.
    #[test]
    fn a_collection_goes_next_or_last_in_its_order() {
        let album = || ["x", "y", "z"].map(|id| super::Entry::from(track(id))).to_vec();
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        assert!(!q.add_many(album(), true));
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "x", "y", "z", "c"], Some(1)));
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        assert!(!q.add_many(album(), false));
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "x", "y", "z"], Some(1)));
        for next in [true, false] {
            let mut q = Queue::new(Repeat::Off);
            assert!(q.add_many(album(), next));
            assert_eq!((ids(&q), q.index), (vec!["x", "y", "z"], Some(0)));
        }
    }

    /// What was to come stays after a song played at once, empty or not.
    #[test]
    fn a_song_played_now_keeps_the_queue() {
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        q.play_now(track("x"));
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "x", "c"], Some(2)));
        let mut q = Queue::new(Repeat::Off);
        q.play_now(track("x"));
        assert_eq!((ids(&q), q.index), (vec!["x"], Some(0)));
    }

    fn track(id: &str) -> Track {
        Track { id: id.into(), title: id.into(), artists: vec![], ..Default::default() }
    }

    fn queue(songs: &[&str], index: usize, repeat: Repeat) -> Queue {
        let mut q = Queue::new(repeat);
        assert!(q.replace(songs.iter().map(|s| track(s)).collect(), index, None));
        q
    }

    fn ids(q: &Queue) -> Vec<&str> {
        q.entries.iter().map(|e| e.track.id.as_str()).collect()
    }

    fn filling(id: &str, load: u64) -> Option<QueueFill> {
        Some(QueueFill { id: id.into(), load, ran_out: false })
    }

    #[test]
    fn songs_to_come_move_between_others() {
        let mut q = queue(&["a", "b", "c", "d", "e"], 1, Repeat::Off);
        // Down: the gap above "e", counted before the move.
        assert!(q.move_track(2, 4));
        assert_eq!(ids(&q), ["a", "b", "d", "c", "e"]);
        // Up: right after the song playing.
        assert!(q.move_track(4, 2));
        assert_eq!(ids(&q), ["a", "b", "e", "d", "c"]);
        // To the very end.
        assert!(q.move_track(2, 5));
        assert_eq!(ids(&q), ["a", "b", "d", "c", "e"]);
        assert_eq!(q.index, Some(1));
    }

    #[test]
    fn songs_played_and_to_come_move_round_the_song_playing() {
        // A song already played comes back right after the one playing.
        let mut q = queue(&["a", "b", "c", "d"], 2, Repeat::Off);
        assert!(q.move_track(0, 3));
        assert_eq!(ids(&q), ["b", "c", "a", "d"]);
        assert_eq!(q.current().unwrap().id, "c");
        // One to come goes before it, among those played.
        assert!(q.move_track(3, 0));
        assert_eq!(ids(&q), ["d", "b", "c", "a"]);
        assert_eq!(q.current().unwrap().id, "c");
        // The song playing itself, down and back up: it goes on playing.
        assert!(q.move_track(2, 4));
        assert_eq!(ids(&q), ["d", "b", "a", "c"]);
        assert_eq!(q.current().unwrap().id, "c");
        assert!(q.move_track(3, 0));
        assert_eq!(ids(&q), ["c", "d", "b", "a"]);
        assert_eq!(q.index, Some(0));
        // Where it already is, and out of range.
        let before = ids(&q).join("");
        assert!(!q.move_track(2, 2));
        assert!(!q.move_track(2, 3));
        assert!(!q.move_track(4, 2));
        assert!(!q.move_track(2, 5));
        assert_eq!(ids(&q).join(""), before);
    }

    #[test]
    fn a_song_dragged_in_goes_where_it_was_let_go() {
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        // Above the song playing, which goes on playing.
        q.insert_at(0, track("x"));
        assert_eq!(ids(&q), ["x", "a", "b", "c"]);
        assert_eq!(q.current().unwrap().id, "b");
        // Right after it: it plays next.
        q.insert_at(3, track("y"));
        assert_eq!(ids(&q), ["x", "a", "b", "y", "c"]);
        assert_eq!(q.upcoming().unwrap().id, "y");
        // Past the end goes at the end.
        q.insert_at(99, track("z"));
        assert_eq!(ids(&q).last(), Some(&"z"));
        assert_eq!(q.current().unwrap().id, "b");
    }

    #[test]
    fn with_nothing_playing_every_song_moves() {
        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        q.index = None;
        assert!(q.move_track(2, 0));
        assert_eq!(ids(&q), ["c", "a", "b"]);
    }

    #[test]
    fn next_and_back_follow_repeat() {
        let mut q = queue(&["a", "b"], 0, Repeat::Off);
        assert!(q.advance());
        assert_eq!(q.index, Some(1));
        // At the end: stays there, unless repeating all.
        assert!(!q.advance());
        assert_eq!(q.index, Some(1));
        q.repeat = Repeat::All;
        assert!(q.advance());
        assert_eq!(q.index, Some(0));
        // Next moves on even when repeating one song (the song's own end replays it).
        q.repeat = Repeat::One;
        assert!(q.advance());
        assert_eq!(q.index, Some(1));
        assert!(q.back());
        assert!(!q.back());
        assert_eq!(q.index, Some(0));
        // Nothing queued: nothing to do.
        assert!(!Queue::new(Repeat::All).advance());
    }

    #[test]
    fn what_plays_next_is_fetched_ahead() {
        let q = queue(&["a", "b"], 1, Repeat::Off);
        assert!(q.upcoming().is_none());
        let q = queue(&["a", "b"], 1, Repeat::All);
        assert_eq!(q.upcoming().unwrap().id, "a");
        let q = queue(&["a", "b"], 0, Repeat::One);
        assert!(q.upcoming().is_none());
        let q = queue(&["a", "b"], 0, Repeat::Off);
        assert_eq!(q.upcoming().unwrap().id, "b");
    }

    #[test]
    fn playing_nothing_leaves_the_queue_as_it_was() {
        let mut q = Queue::new(Repeat::Off);
        q.replace(vec![track("a")], 0, filling("PL1", 1));
        assert!(!q.replace(vec![], 0, None));
        assert_eq!(ids(&q), ["a"]);
        assert_eq!(q.fill.as_ref().unwrap().id, "PL1");
        // A start past the end plays the last song.
        assert!(q.replace(vec![track("x"), track("y")], 9, None));
        assert_eq!(q.current().unwrap().id, "y");
    }

    #[test]
    fn songs_added_by_hand() {
        let mut q = Queue::new(Repeat::Off);
        // Into an empty queue: it starts.
        assert!(q.enqueue(track("a")));
        assert_eq!(q.index, Some(0));
        assert!(!q.enqueue(track("c")));
        assert!(!q.play_next(track("b")));
        assert_eq!(ids(&q), ["a", "b", "c"]);
        let mut empty = Queue::new(Repeat::Off);
        assert!(empty.play_next(track("x")));
        assert_eq!(empty.current().unwrap().id, "x");

        // Taking one out keeps the song playing where it is; the one playing stays.
        q.index = Some(2);
        assert!(q.remove(0).is_some());
        assert_eq!(ids(&q), ["b", "c"]);
        assert_eq!(q.current().unwrap().id, "c");
        assert!(q.remove(1).is_none());
        assert!(q.remove(5).is_none());
        assert_eq!(ids(&q), ["b", "c"]);
    }

    #[test]
    fn undoing_a_removal_brings_back_the_queue_as_it_was() {
        // A song played before the current one: the current one moves up a place.
        let mut q = queue(&["a", "b", "c", "d"], 2, Repeat::Off);
        q.enqueue(track("e"));
        let saved = q.remove(0).unwrap();
        assert_eq!((ids(&q), q.index), (vec!["b", "c", "d", "e"], Some(1)));
        assert!(q.restore(saved, |_| true).is_some());
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "d", "e"], Some(2)));
        // "e" still counts as added, not as what the queue was started from.
        q.index = Some(4);
        assert!(q.plays_elsewhere());
    }

    #[test]
    fn undoing_a_clear_brings_back_what_played_and_whats_to_come() {
        let mut q = queue(&["a", "b", "c", "d"], 1, Repeat::Off);
        q.fill = filling("PL1", 7);
        let saved = q.clear().unwrap();
        assert_eq!((ids(&q), q.index, q.fill.is_none()), (vec!["b"], Some(0), true));
        assert!(q.clear().is_none(), "only the song playing is left");
        assert!(q.restore(saved, |_| true).is_some());
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "d"], Some(1)));
        let fill = q.fill.as_ref().unwrap();
        assert_eq!((fill.id.as_str(), fill.load), ("PL1", 7));
        // With nothing playing, all of it goes.
        q.index = None;
        q.clear().unwrap();
        assert!(q.entries.is_empty() && q.index.is_none());
        assert!(Queue::new(Repeat::Off).clear().is_none());
    }

    #[test]
    fn pages_that_come_in_while_an_undo_waits_join_the_queue_it_brings_back() {
        // Cleared: the page goes nowhere now, and joins the queue back from Undo.
        let mut q = queue(&["a", "b"], 0, Repeat::Off);
        q.fill = filling("PL1", 7);
        let mut saved = q.clear().unwrap();
        assert!(q.fill_saved(Some(&mut saved), "PL2", 7, vec![track("x")], true, true).is_none());
        assert!(q.fill_saved(Some(&mut saved), "PL1", 7, vec![track("c")], true, true).is_none());
        assert!(q.restore(saved, |_| true).is_some());
        assert_eq!(ids(&q), ["a", "b", "c"]);
        assert!(q.fill.is_some(), "more is to come");
        // Taken out of: the page joins now, and isn't a change that stops the Undo.
        let mut saved = q.remove(1).unwrap();
        q.fill_saved(Some(&mut saved), "PL1", 7, vec![track("d")], false, true).unwrap();
        assert_eq!(ids(&q), ["a", "c", "d"]);
        assert!(q.restore(saved, |_| true).is_some());
        assert_eq!(ids(&q), ["a", "b", "c", "d"]);
        assert!(q.fill.is_none(), "that was the last page");
    }

    #[test]
    fn playback_waiting_at_the_end_still_waits_or_goes_on_after_an_undo() {
        // The song after it taken out, then playback reached the end and waits: Undo brings
        // that song back to go on to.
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        q.fill = filling("PL1", 7);
        let saved = q.remove(2).unwrap();
        assert!(!q.advance());
        assert_eq!(q.restore(saved, |_| true), Some(true));
        assert_eq!(ids(&q), ["a", "b", "c"]);
        // An earlier song taken out: still at the end, so it waits on for the next page.
        let mut q = queue(&["a", "b", "c"], 2, Repeat::Off);
        q.fill = filling("PL1", 7);
        let saved = q.remove(0).unwrap();
        assert!(!q.advance());
        assert_eq!(q.restore(saved, |_| true), Some(false));
        let f = q.fill_from("PL1", 7, vec![track("d")], false, true).unwrap();
        assert!(f.ran_out);
    }

    #[test]
    fn undoing_a_clear_brings_back_shuffle_as_it_was() {
        let songs = numbered(20);
        let refs: Vec<&str> = songs.iter().map(String::as_str).collect();
        let mut q = queue(&refs, 0, Repeat::Off);
        q.toggle_shuffle();
        let shuffled = ids(&q).iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let saved = q.clear().unwrap();
        // Off and on again with only the song playing left: the same songs, still undoable.
        q.toggle_shuffle();
        q.toggle_shuffle();
        assert!(q.restore(saved, |_| true).is_some());
        assert!(q.shuffled());
        assert_eq!(ids(&q), shuffled);
        q.toggle_shuffle();
        assert_eq!(ids(&q), refs);
    }

    #[test]
    fn a_queue_changed_since_isnt_undone() {
        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        let saved = q.remove(2).unwrap();
        q.enqueue(track("x"));
        assert!(q.restore(saved, |_| true).is_none());
        assert_eq!(ids(&q), ["a", "b", "x"]);
        // Playback moving on counts too: the song playing would be another.
        let saved = q.clear().unwrap();
        q.enqueue(track("y"));
        q.advance();
        assert!(q.restore(saved, |_| true).is_none());
        assert_eq!((ids(&q), q.index), (vec!["a", "y"], Some(1)));
    }

    #[test]
    fn radio_adds_only_new_songs() {
        let mut q = queue(&["seed", "a"], 1, Repeat::Off);
        assert!(q.add_radio("seed", vec![track("seed"), track("a"), track("b"), track("c")]));
        assert_eq!(ids(&q), ["seed", "a", "b", "c"]);
        assert!(!q.add_radio("seed", vec![track("d")]));
    }

    #[test]
    fn radio_from_the_song_playing_keeps_it() {
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        q.fill = filling("PL1", 1);
        q.unshuffled = Some(vec!["c".into(), "b".into(), "a".into()]);
        assert_eq!(q.keep_current().unwrap().id, "b");
        assert_eq!((ids(&q), q.index), (vec!["b"], Some(0)));
        assert!(q.fill.is_none() && !q.shuffled());
        // Its radio follows it, and a later one adds only what's new.
        assert!(q.add_radio("b", vec![track("b"), track("x"), track("y")]));
        assert_eq!(ids(&q), ["b", "x", "y"]);
        assert_eq!(q.current().unwrap().id, "b");

        // An explicit song left to finish once those were hidden stays too.
        let mut q = queue(&["a", "e"], 1, Repeat::Off);
        q.entries[1].track.explicit = true;
        q.hide_explicit = true;
        assert_eq!(q.keep_current().unwrap().id, "e");
        assert_eq!(ids(&q), ["e"]);
        assert!(Queue::new(Repeat::Off).keep_current().is_none());
    }

    #[test]
    fn a_playlist_still_coming_in_fills_the_queue() {
        let mut q = Queue::new(Repeat::Off);
        q.replace(vec![track("a"), track("b")], 0, filling("PL1", 3));
        // Another playlist's page, or another load's, doesn't join.
        assert!(q.fill_from("PL2", 3, vec![track("x")], true, true).is_none());
        assert!(q.fill_from("PL1", 2, vec![track("x")], true, true).is_none());
        let f = q.fill_from("PL1", 3, vec![track("c")], true, true).unwrap();
        assert!(!f.ran_out && !f.was_at_end);
        assert_eq!(ids(&q), ["a", "b", "c"]);

        // Playback reached the end before the next page: it waits, then carries on.
        q.index = Some(2);
        assert!(!q.advance());
        assert!(q.fill.as_ref().unwrap().ran_out);
        let f = q.fill_from("PL1", 3, vec![track("d")], false, true).unwrap();
        assert!(f.ran_out && f.was_at_end);
        assert!(q.fill.is_none());
        assert!(q.advance());
        assert_eq!(q.current().unwrap().id, "d");
    }

    #[test]
    fn waiting_for_a_playlist_comes_before_repeating_it() {
        let mut q = Queue::new(Repeat::All);
        q.replace(vec![track("a"), track("b")], 1, filling("PL1", 1));
        // At the end of what came: it waits rather than starting over.
        assert!(!q.advance());
        assert_eq!(q.index, Some(1));
        // The load ends with nothing more: playback goes on, and now starts over.
        let f = q.fill_from("PL1", 1, vec![], false, true).unwrap();
        assert!(f.ran_out && f.was_at_end);
        assert!(q.fill.is_none());
        assert!(q.advance());
        assert_eq!(q.index, Some(0));
    }

    #[test]
    fn filling_stops_when_something_else_plays() {
        let mut q = Queue::new(Repeat::Off);
        q.replace(vec![track("a")], 0, filling("PL1", 1));
        // The queue plays something else now: the page doesn't join, and the last one ends the fill.
        assert!(q.fill_from("PL1", 1, vec![track("b")], true, false).is_none());
        assert!(q.fill.is_some());
        assert!(q.fill_from("PL1", 1, vec![track("c")], false, false).is_none());
        assert!(q.fill.is_none());
        assert_eq!(ids(&q), ["a"]);
        // A song starting means it no longer waits.
        q.replace(vec![track("a")], 0, filling("PL1", 2));
        q.advance();
        q.started();
        assert!(!q.fill.as_ref().unwrap().ran_out);
    }

    fn numbered(n: usize) -> Vec<String> {
        (0..n).map(|i| i.to_string()).collect()
    }

    #[test]
    fn shuffle_on_puts_the_song_playing_first_and_off_puts_the_order_back() {
        let songs = numbered(40);
        let refs: Vec<&str> = songs.iter().map(String::as_str).collect();
        let mut q = queue(&refs, 5, Repeat::Off);
        q.toggle_shuffle();
        assert!(q.shuffled());
        // The song playing first, then all the others, those played too.
        assert_eq!((ids(&q)[0], q.index), ("5", Some(0)));
        let mut rest: Vec<&str> = ids(&q)[1..].to_vec();
        let others: Vec<&str> = refs.iter().copied().filter(|&s| s != "5").collect();
        // 39 songs coming back in their order by chance is too unlikely to happen.
        assert_ne!(rest, others);
        rest.sort_by_key(|s| s.parse::<u32>().unwrap());
        assert_eq!(rest, others);
        // A few shuffled songs later, off goes on from the song playing in its own place.
        q.advance();
        q.advance();
        let playing = q.current().unwrap().id.clone();
        q.toggle_shuffle();
        assert!(!q.shuffled());
        assert_eq!(ids(&q), refs);
        assert_eq!(q.current().unwrap().id, playing);
        // With nothing playing, all of it shuffles and comes back.
        q.index = None;
        q.toggle_shuffle();
        assert_ne!(ids(&q), refs);
        q.toggle_shuffle();
        assert_eq!((ids(&q), q.index), (refs.clone(), None));
        // An empty queue has nothing to shuffle.
        let mut empty = Queue::new(Repeat::Off);
        empty.toggle_shuffle();
        assert!(!empty.shuffled());
        // A new queue starts with it off.
        q.toggle_shuffle();
        q.replace(vec![track("a")], 0, None);
        assert!(!q.shuffled());
    }

    #[test]
    fn songs_added_while_shuffled_stay_beside_the_song_playing() {
        let mut q = queue(&["a", "b", "c", "d", "e"], 0, Repeat::Off);
        q.toggle_shuffle();
        // "x" played between two of the shuffled songs, "y" is up next, "z" last.
        let at = q.index.unwrap() + 1;
        q.entries.insert(at, track("x").into());
        q.advance();
        q.advance();
        q.play_next(track("y"));
        q.enqueue(track("z"));
        let playing = q.current().unwrap().id.clone();
        q.toggle_shuffle();
        let order = ids(&q);
        let i = q.index.unwrap();
        assert_eq!(order[i], playing);
        assert_eq!(order[i - 1], "x");
        assert_eq!(order[i + 1..i + 3], ["y", "z"]);
        let theirs: Vec<&str> = order.iter().copied().filter(|s| !["x", "y", "z"].contains(s)).collect();
        assert_eq!(theirs, ["a", "b", "c", "d", "e"]);
        // A song that joined, playing: after the nearest one before it that didn't.
        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        q.toggle_shuffle();
        let before = q.entries[2].track.id.clone();
        q.enqueue(track("z"));
        q.index = Some(3);
        q.toggle_shuffle();
        let order = ids(&q);
        let i = q.index.unwrap();
        assert_eq!(order[i], "z");
        assert_eq!(order[i - 1], before);
    }

    #[test]
    fn a_shuffled_playlists_next_pages_mix_in_and_come_back_in_order() {
        let songs = numbered(40);
        let refs: Vec<&str> = songs.iter().map(String::as_str).collect();
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace_shuffled(refs[..10].iter().map(|s| track(s)).collect(), filling("PL1", 1)));
        q.advance();
        q.advance();
        // The song after the current one stays: it may be loading already.
        let first: Vec<String> = ids(&q)[..4].iter().map(|s| s.to_string()).collect();
        let more: Vec<Track> = (10..40).map(|i| track(&i.to_string())).collect();
        q.fill_from("PL1", 1, more, true, true).unwrap();
        assert_eq!(ids(&q)[..4], first);
        assert_ne!(ids(&q)[4..], refs[4..]);
        let mut all = ids(&q);
        all.sort_by_key(|s| s.parse::<u32>().unwrap());
        assert_eq!(all, refs);
        q.toggle_shuffle();
        assert_eq!(ids(&q), refs);
        // Pages after it's off join in order.
        q.fill_from("PL1", 1, vec![track("40")], false, true).unwrap();
        assert_eq!(ids(&q).last(), Some(&"40"));
    }

    #[test]
    fn a_saved_session_keeps_the_songs_around_the_current_one() {
        let songs: Vec<String> = (0..300).map(|i| i.to_string()).collect();
        let refs: Vec<&str> = songs.iter().map(String::as_str).collect();
        let q = queue(&refs, 120, Repeat::Off);
        let (saved, i) = q.saved().unwrap();
        assert_eq!((saved.len(), i), (200, 50));
        assert_eq!(saved[i].id, "120");
        let q = queue(&refs[..10], 3, Repeat::Off);
        let (saved, i) = q.saved().unwrap();
        assert_eq!((saved.len(), i), (10, 3));
        assert!(Queue::new(Repeat::Off).saved().is_none());
    }

    #[test]
    fn a_saved_session_stays_shuffled() {
        let songs: Vec<String> = (0..300).map(|i| i.to_string()).collect();
        let refs: Vec<&str> = songs.iter().map(String::as_str).collect();
        let mut q = queue(&refs, 0, Repeat::Off);
        q.toggle_shuffle();
        let (saved, i) = q.saved().unwrap();
        let order = q.saved_order().unwrap();
        // Only the songs it keeps, in the order they had.
        let mut kept: Vec<String> = saved.iter().map(|t| t.id.clone()).collect();
        kept.sort_by_key(|s| s.parse::<u32>().unwrap());
        assert_eq!(order, kept);

        let mut back = Queue::new(Repeat::Off);
        back.adopt(saved, i, Some(order));
        assert!(back.shuffled());
        back.toggle_shuffle();
        assert_eq!(ids(&back), kept);
        assert!(queue(&refs, 0, Repeat::Off).saved_order().is_none());
    }

    #[test]
    fn smart_shuffles_songs_are_still_its_after_a_restart() {
        let songs: Vec<Track> = ["a", "b", "c", "d", "e", "f", "g", "h"].map(track).into();
        let mut q = Queue::new(Repeat::Off);
        q.replace_shuffled(songs, None);
        q.mix_in(vec![track("r1"), track("r2")]);
        let (saved, i) = q.saved().unwrap();
        let (order, mixed) = (q.saved_order(), q.saved_mixed());
        assert_eq!(mixed, ["r1", "r2"]);

        let mut back = Queue::new(Repeat::Off);
        back.adopt(saved, i, order);
        back.restore_mixed(mixed);
        assert!(back.is_mixed("r1"));
        // Shuffle off: they go, rather than all landing after the song playing.
        back.toggle_shuffle();
        assert!(!back.entries.iter().any(|e| e.track.id.starts_with('r')), "{:?}", ids(&back));
        assert_eq!(back.entries.len(), 8);
    }

    #[test]
    fn is_from_source_excludes_elsewhere_mixed_and_jam_entries() {
        let songs: Vec<Track> = ["a", "b", "c", "d", "e", "f", "g", "h"].map(track).into();
        let mut q = Queue::new(Repeat::Off);
        q.replace_shuffled(songs, None);
        q.mix_in(vec![track("r1")]);
        q.play_next(track("added"));
        // Jam entry pushed directly so it isn't masked by `elsewhere`.
        q.entries.push(Entry::new(track("j1"), Some(JamEntry::new("owner".into(), Some("Sam".into())))));

        let pos = |id: &str| q.entries.iter().position(|e| e.track.id == id).unwrap();
        assert!(q.is_from_source(pos("a")));
        assert!(!q.is_from_source(pos("added")));
        assert!(!q.is_from_source(pos("r1")));
        assert!(!q.is_from_source(pos("j1")));
        assert!(!q.is_from_source(q.entries.len()));
    }

    #[test]
    fn remove_at_non_current_keeps_playing_and_restores() {
        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        let (saved, outcome) = q.remove_at(1).unwrap();
        assert_eq!(outcome, RemovedTrack::Other);
        assert_eq!(ids(&q), ["a", "c"]);
        assert_eq!(q.index, Some(0));
        assert!(q.remove_at(q.entries.len()).is_none());

        assert_eq!(q.restore(saved, |_| false), Some(false));
        assert_eq!(ids(&q), ["a", "b", "c"]);
        assert_eq!(q.index, Some(0));
    }

    #[test]
    fn remove_at_current_middle_advances_to_next_and_restores() {
        let mut q = queue(&["a", "b", "c"], 1, Repeat::Off);
        let (saved, outcome) = q.remove_at(1).unwrap();
        assert_eq!(outcome, RemovedTrack::Advanced);
        assert_eq!(ids(&q), ["a", "c"]);
        assert_eq!(q.index, Some(1));
        assert_eq!(q.current().map(|t| t.id.as_str()), Some("c"));

        assert_eq!(q.restore(saved, |_| false), Some(false));
        assert_eq!(ids(&q), ["a", "b", "c"]);
        assert_eq!(q.index, Some(1));
        assert_eq!(q.current().map(|t| t.id.as_str()), Some("b"));
    }

    #[test]
    fn remove_at_current_last_with_repeat_all_wraps_to_start() {
        let mut q = queue(&["a", "b"], 1, Repeat::All);
        let (saved, outcome) = q.remove_at(1).unwrap();
        assert_eq!(outcome, RemovedTrack::Advanced);
        assert_eq!(ids(&q), ["a"]);
        assert_eq!(q.index, Some(0));
        assert_eq!(q.current().map(|t| t.id.as_str()), Some("a"));

        assert_eq!(q.restore(saved, |_| false), Some(false));
        assert_eq!(ids(&q), ["a", "b"]);
        assert_eq!(q.index, Some(1));
    }

    #[test]
    fn remove_at_current_last_without_repeat_all_ends_without_jumping_back() {
        for repeat in [Repeat::Off, Repeat::One] {
            let mut q = queue(&["a", "b"], 1, repeat);
            let (saved, outcome) = q.remove_at(1).unwrap();
            assert_eq!(outcome, RemovedTrack::Ended);
            assert_eq!(ids(&q), ["a"]);
            assert_eq!(q.index, None);

            assert_eq!(q.restore(saved, |_| false), Some(false));
            assert_eq!(ids(&q), ["a", "b"]);
            assert_eq!(q.index, Some(1));
        }
    }

    #[test]
    fn remove_at_only_entry_empties_queue_even_with_repeat_all() {
        let mut q = queue(&["a"], 0, Repeat::All);
        let (saved, outcome) = q.remove_at(0).unwrap();
        assert_eq!(outcome, RemovedTrack::Emptied);
        assert!(q.entries.is_empty());
        assert_eq!(q.index, None);

        assert_eq!(q.restore(saved, |_| false), Some(false));
        assert_eq!(ids(&q), ["a"]);
        assert_eq!(q.index, Some(0));
    }

    #[test]
    fn removing_last_playing_track_while_filling_resumes_when_next_page_arrives() {
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![track("a"), track("b")], 1, filling("PL1", 1)));
        let (mut saved, outcome) = q.remove_at(1).unwrap();
        assert_eq!(outcome, RemovedTrack::Ended);
        assert_eq!(q.index, None);
        assert!(q.fill.as_ref().is_some_and(|f| f.ran_out));

        let filled = q.fill_saved(Some(&mut saved), "PL1", 1, vec![track("c"), track("d")], false, true).unwrap();
        assert!(!filled.ran_out);
        assert!(filled.play_current);
        assert_eq!(ids(&q), ["a", "c", "d"]);
        assert_eq!(q.index, Some(1));
        assert_eq!(q.current().map(|t| t.id.as_str()), Some("c"));

        // Undo brings back the removed song and keeps the page that arrived meanwhile.
        assert_eq!(q.restore(saved, |id| id == "PL1"), Some(false));
        assert_eq!(ids(&q), ["a", "b", "c", "d"]);
        assert_eq!(q.index, Some(1));
        assert_eq!(q.current().map(|t| t.id.as_str()), Some("b"));
    }

    #[test]
    fn is_from_source_excludes_duplicate_play_next_enqueue_and_insert_entries() {
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![track("a"), track("b")], 0, None));
        q.play_next(track("a"));
        q.enqueue(track("b"));
        q.insert_at(0, track("a"));
        // Entries: [a(inserted), a(source), a(play_next), b(source), b(enqueued)]
        assert_eq!(q.entries.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), ["a", "a", "a", "b", "b"]);
        assert!(!q.is_from_source(0));
        assert!(q.is_from_source(1));
        assert!(!q.is_from_source(2));
        assert!(q.is_from_source(3));
        assert!(!q.is_from_source(4));
    }

    #[test]
    fn undo_preserves_smart_shuffle_mixed_and_unshuffle_after_ended_clears_mixed() {
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![track("a"), track("b"), track("c"), track("d"), track("e")], 0, None));
        q.toggle_shuffle();
        q.mix_in(vec![track("m1")]);
        assert!(q.is_mixed("m1"));
        let mixed_idx = q.entries.iter().position(|e| e.track.id == "m1").unwrap();
        assert!(!q.is_from_source(mixed_idx));

        // Remove a source track, then Undo: Smart shuffle provenance stays intact so Shuffle off removes m1.
        let remove_idx = q.entries.iter().enumerate().find(|&(i, e)| i != 0 && e.track.id != "m1").unwrap().0;
        let (saved, _) = q.remove_at(remove_idx).unwrap();
        assert_eq!(q.restore(saved, |_| false), Some(false));
        assert!(q.is_mixed("m1"));
        q.toggle_shuffle();
        assert!(!q.is_mixed("m1"));
        assert!(!q.entries.iter().any(|e| e.track.id == "m1"));

        // Removing the last playing track after a mixed-in song leaves index == None; turning Shuffle off clears mixed.
        let mut q2 = Queue::new(Repeat::Off);
        assert!(q2.replace(vec![track("a"), track("b"), track("c"), track("d"), track("e")], 0, None));
        q2.toggle_shuffle();
        q2.mix_in(vec![track("m1")]);
        assert!(q2.is_mixed("m1"));
        let last = q2.entries.len() - 1;
        q2.index = Some(last);
        let (_, outcome) = q2.remove_at(last).unwrap();
        assert_eq!(outcome, RemovedTrack::Ended);
        assert_eq!(q2.index, None);
        q2.toggle_shuffle();
        assert!(!q2.shuffled());
        assert!(!q2.is_mixed("m1"));
    }
}
