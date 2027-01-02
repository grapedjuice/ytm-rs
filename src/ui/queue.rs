//! The play queue: its songs, the one playing, repeat, shuffle, and the songs of a
//! playlist still coming in. Only the state: the app starts the songs these pick, prefetches,
//! and asks for radio.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use super::hidden::Hidden;
use crate::jam::QueueEntry as JamEntry;
use crate::model::{Link, RadioChip, Track};

/// Local to the queue. A track can appear twice from different playlists,
/// and its playlist name must not travel with the track to a jam or Aeri Link.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct PlaylistSource {
    pub id: String,
    pub title: String,
}

/// A song at one place in the playback queue.
#[derive(Clone, Default)]
pub struct Entry {
    pub track: Track,
    pub playlist: Option<Arc<PlaylistSource>>,
    pub jam: Option<Arc<JamEntry>>,
    /// The playlist row it was played from, when that's known: Remove from playlist takes
    /// out that row and no other copy of the song.
    pub row: Option<Arc<Row>>,
    /// A radio put it here (`Queue::add_radio`), so another of its mixes takes it out.
    pub radio: bool,
    /// Explicitly added by the user via Play next or Add to queue (up-next mode).
    pub queued: bool,
    /// Position in `Queue::unshuffled` while shuffle is on, so duplicate copies of a song
    /// return to their own places when shuffle turns off.
    unshuffled_at: Option<usize>,
}

/// One row of a playlist: the playlist and the row's own id (its `setVideoId`).
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub playlist: String,
    pub set_id: String,
}

/// The song list a queue was started from, so a click on the song playing in another
/// list plays it again from there rather than pausing it.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum QueueList {
    Album(String),
    Playlist(String),
    Artist(String),
    History,
    Uploads,
    Downloads,
    /// The songs kept on disk as they played (Library › Cached).
    Cached,
    Recognized,
    /// A playlist kept downloaded, on the Downloads tab.
    Offline(String),
}

impl QueueList {
    pub fn of(target: &crate::model::Target) -> Option<Self> {
        use crate::model::Target;
        match target {
            Target::Album(id) => Some(Self::Album(id.clone())),
            Target::Playlist(id) => Some(Self::Playlist(id.clone())),
            Target::Artist(id) => Some(Self::Artist(id.clone())),
            Target::Song(_) => None,
        }
    }

    pub fn target(&self) -> Option<crate::model::Target> {
        use crate::model::Target;
        match self {
            Self::Album(id) => Some(Target::Album(id.clone())),
            Self::Playlist(id) => Some(Target::Playlist(id.clone())),
            Self::Artist(id) => Some(Target::Artist(id.clone())),
            Self::History | Self::Uploads | Self::Downloads | Self::Cached | Self::Recognized | Self::Offline(_) => None,
        }
    }
}

/// Whether a click on the song playing, in the list `page` shows (`None`: not a list),
/// pauses or resumes it: the queue plays from that list, and the song playing is one of
/// it rather than one that joined after (`elsewhere`). Otherwise it plays again from there.
pub fn pauses_in(page: Option<&QueueList>, queue: Option<&QueueList>, elsewhere: bool) -> bool {
    page.is_none_or(|p| !elsewhere && queue == Some(p))
}

impl Entry {
    pub fn new(track: Track, jam: Option<JamEntry>) -> Self {
        Self { track, jam: jam.map(Arc::new), ..Self::default() }
    }

    /// `track` played from row `set_id` of `playlist`, if it has one.
    pub fn listed(track: Track, playlist: &str, set_id: Option<String>) -> Self {
        // An empty one would remove the song by its video id: every copy.
        let row = set_id.filter(|s| !s.is_empty()).map(|set_id| Arc::new(Row { playlist: playlist.to_owned(), set_id }));
        Self { track, row, ..Self::default() }
    }

    pub fn with_playlist(mut self, playlist: Option<Arc<PlaylistSource>>) -> Self {
        self.playlist = playlist;
        self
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

/// The rows picked while selecting songs out of the queue: checkboxes lead them and clicks
/// pick, until Done. Rows are indices, and the queue keeps them on the songs they name as
/// songs join, go and move around them (see `Queue`), so a pick never lands on another song.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Picked {
    /// Picking, even with nothing picked yet (the picks can be picked off again).
    pub on: bool,
    /// Picking from the Pick button: every click picks, Double-click to play's too.
    pub mode: bool,
    /// The picked rows.
    pub rows: std::collections::BTreeSet<usize>,
    /// The row the last pick by hand was on: with Shift, a run of rows picks from it.
    pub anchor: Option<usize>,
    /// The row Shift+arrows extend the pick to, from `anchor`.
    pub cursor: Option<usize>,
    /// Single-clicked row highlighted when Double-click to play is on (without entering selection mode).
    pub focused: Option<usize>,
}

impl Picked {
    pub fn is_focused(&self, i: usize) -> bool {
        !self.on && self.focused == Some(i)
    }

    /// Start picking, with nothing picked yet.
    pub fn start(&mut self) {
        *self = Self { on: true, mode: true, ..Self::default() };
    }

    /// Highlight row `i` alone and anchor Shift-click ranges without entering selection mode,
    /// clearing any existing picks.
    pub fn only(&mut self, i: usize) {
        *self = Self { on: false, mode: false, rows: Default::default(), anchor: Some(i), cursor: Some(i), focused: Some(i) };
    }

    /// Do what a click on row `i` picked (`widgets::row_click`).
    pub fn click(&mut self, i: usize, pick: super::widgets::RowPick) {
        match pick {
            super::widgets::RowPick::Only => self.only(i),
            p => self.pick(i, p == super::widgets::RowPick::Range),
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Toggle row `i`, or with `range` pick every row from the last one picked by hand to it.
    pub fn pick(&mut self, i: usize, range: bool) {
        self.on = true;
        self.focused = None;
        match self.anchor.filter(|_| range) {
            Some(a) => self.rows.extend(a.min(i)..=a.max(i)),
            None => {
                if !self.rows.remove(&i) {
                    self.rows.insert(i);
                }
                self.anchor = Some(i);
            }
        }
        self.cursor = Some(i);
        // Outside the Select button's mode, unpicking the last row leaves selection mode,
        // matching playlist selection.
        if !self.mode && self.rows.is_empty() {
            self.clear();
        }
    }

    /// Pick every row, or with some picked (all of them), none: outside the Select button's
    /// mode, that's the end of picking, as in a playlist.
    pub fn pick_all(&mut self, n: usize) {
        if self.rows.len() == n {
            self.rows.clear();
        } else {
            self.rows = (0..n).collect();
        }
        self.on = true;
        if !self.mode && self.rows.is_empty() {
            self.clear();
        }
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

/// More of a playlist joined the queue.
pub struct Filled {
    /// Playback was waiting for it: go on to the next song.
    pub ran_out: bool,
    /// The song playing was the last one before.
    pub was_at_end: bool,
}

pub struct Queue {
    pub entries: Vec<Entry>,
    /// Songs that joined after it started (autoplay's, Play next, Add to queue): while one
    /// plays, it isn't the album or playlist it was started from that's playing.
    elsewhere: std::collections::HashSet<String>,
    /// Those of `elsewhere` that joined before the restart (`restore_joined`).
    joined_before: std::collections::HashSet<String>,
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
    /// How shuffled queues order tracks.
    pub shuffle_mode: super::shuffle::ShuffleMode,
    /// It was started from a hidden artist's own page or album: their songs in it play,
    /// though not those that join after.
    pub hidden_asked: bool,
    /// Smart shuffle's songs mixed in since shuffle went on (see `mix_in`).
    mixed: std::collections::HashSet<String>,
    /// The rows picked while selecting songs out of the queue (`Picked`): kept on the songs
    /// they name as songs join, go and move around them, and gone when the order does.
    pub sel: Picked,
    /// The chips over the last radio that joined, none before one does: another mix each
    /// for its songs still to come (see `take_mix`).
    pub chips: Vec<RadioChip>,
    /// Playback can start on the audio thread just before the UI skips to another song.
    pending_plays: BTreeMap<u64, String>,
    played: HashSet<String>,
    /// A pause called off the wait for more songs at this one, played as this generation:
    /// Play goes on to them (`take_called_off`). `None` once Play is for the song itself.
    pub called_off: Option<(u64, String)>,
}

/// Smart shuffle mixes one song in after every this many.
#[cfg(test)]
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
    chips: Vec<RadioChip>,
    /// What the change left: its songs and the one playing.
    left: Fingerprint,
    /// Pages of the playlist it was filling from that came in since (and whether more
    /// were to come): they join it as it comes back.
    pages: Vec<(Vec<Entry>, bool)>,
}

type Fingerprint = (Vec<(String, Option<String>, Option<Arc<Row>>)>, Option<usize>);

/// How many songs before and after the current one a saved session keeps: liked-songs
/// queues can run to 1000+ songs.
const SAVED_BEFORE: usize = 50;
const SAVED_AFTER: usize = 150;

impl Queue {
    pub fn new(repeat: Repeat) -> Self {
        Self { entries: Vec::new(), elsewhere: Default::default(), joined_before: Default::default(), index: None, repeat, unshuffled: None, fill: None, hide_explicit: false, shuffle_mode: Default::default(), hidden_asked: false, mixed: Default::default(), sel: Default::default(), chips: Vec::new(), pending_plays: Default::default(), played: Default::default(), called_off: None }
    }

    /// The picks from row `from` on move down `n`: songs joining at or above them.
    fn picks_inserted(&mut self, from: usize, n: usize) {
        let shift = |r: usize| if r >= from { r + n } else { r };
        self.sel.rows = self.sel.rows.iter().map(|&r| shift(r)).collect();
        self.sel.anchor = self.sel.anchor.map(shift);
        self.sel.cursor = self.sel.cursor.map(shift);
        self.sel.focused = self.sel.focused.map(shift);
    }

    /// Row `i` goes: it isn't picked any more, and the songs after it move up a row.
    fn picks_removed(&mut self, i: usize) {
        self.sel.rows.remove(&i);
        let shift = |r: usize| if r > i { r - 1 } else { r };
        self.sel.rows = self.sel.rows.iter().map(|&r| shift(r)).collect();
        self.sel.anchor = self.sel.anchor.filter(|&r| r != i).map(shift);
        self.sel.cursor = self.sel.cursor.filter(|&r| r != i).map(shift);
        self.sel.focused = self.sel.focused.filter(|&r| r != i).map(shift);
    }

    /// The songs in another order (`move_track`): each pick follows its song, as the one
    /// playing keeps playing wherever it ends up.
    fn picks_moved(&mut self, from: usize, to: usize) {
        let follow = |r: usize| match r {
            _ if r == from => to,
            _ if from < r && to >= r => r - 1,
            _ if from > r && to <= r => r + 1,
            _ => r,
        };
        self.sel.rows = self.sel.rows.iter().map(|&r| follow(r)).collect();
        self.sel.anchor = self.sel.anchor.map(follow);
        self.sel.cursor = self.sel.cursor.map(follow);
        self.sel.focused = self.sel.focused.map(follow);
    }

    pub fn shuffled(&self) -> bool {
        self.unshuffled.is_some()
    }

    /// Shuffle off, leaving the songs as they are.
    pub fn clear_shuffle(&mut self) {
        self.unshuffled = None;
        self.mixed.clear();
        self.clear_unshuffled_marks();
    }

    fn clear_unshuffled_marks(&mut self) {
        for e in &mut self.entries {
            e.unshuffled_at = None;
        }
    }

    pub fn current(&self) -> Option<&Track> {
        self.current_entry().map(|e| &e.track)
    }

    pub fn current_entry(&self) -> Option<&Entry> {
        self.index.and_then(|i| self.entries.get(i))
    }

    /// `album` for every copy of song `id` that has none (a song played from a card, whose
    /// text doesn't name its album). Whether any took it.
    pub fn name_album(&mut self, id: &str, album: &Link) -> bool {
        let mut named = false;
        for e in self.entries.iter_mut().filter(|e| e.track.id == id && e.track.album.is_none()) {
            e.track.album = Some(album.clone());
            named = true;
        }
        named
    }

    /// `year` for every copy of song `id` that has none. Whether any took it.
    pub fn set_year(&mut self, id: &str, year: u16) -> bool {
        let mut named = false;
        for e in self.entries.iter_mut().filter(|e| e.track.id == id && e.track.year.is_none()) {
            e.track.year = Some(year);
            named = true;
        }
        named
    }

    /// Clears cached live/station badges on every copy of `id` once playback confirms it is no
    /// longer a live broadcast.
    pub fn clear_live(&mut self, id: &str) -> bool {
        let mut cleared = false;
        for e in self.entries.iter_mut().filter(|e| e.track.id == id && e.track.live.is_some()) {
            e.track.live = None;
            cleared = true;
        }
        cleared
    }

    /// The song playing joined after the queue started, rather than being what it was
    /// started with.
    pub fn plays_elsewhere(&self) -> bool {
        self.current().is_some_and(|t| self.elsewhere.contains(&t.id))
    }

    /// Songs joined since the queue started, or was taken up (`adopt`): not those that had
    /// before a restart.
    pub fn has_added(&self) -> bool {
        self.elsewhere.iter().any(|id| !self.joined_before.contains(id))
    }

    fn note_added(&mut self, id: &str) {
        if !self.entries.iter().any(|e| e.track.id == id) {
            self.joins(id.to_owned());
        }
    }

    /// A song not in the queue joins it: new, even if it had joined before the restart and
    /// was removed since.
    fn joins(&mut self, id: String) {
        self.joined_before.remove(&id);
        self.elsewhere.insert(id);
    }

    /// The songs still to come that someone queued in a jam (`Entry::jam`), in their order.
    pub fn jam_to_come(&self) -> Vec<Entry> {
        let from = self.index.map_or(self.entries.len(), |i| i + 1);
        self.entries.iter().skip(from).filter(|e| e.jam.is_some()).map(|e| Entry { unshuffled_at: None, ..e.clone() }).collect()
    }

    /// The songs still to come that the user explicitly queued (`Entry::queued`), in their order.
    pub fn queued_to_come(&self) -> Vec<Entry> {
        let from = self.index.map_or(self.entries.len(), |i| i + 1);
        self.entries.iter().skip(from).filter(|e| e.queued).map(|e| Entry { unshuffled_at: None, ..e.clone() }).collect()
    }

    /// The song playing is the last one.
    pub fn at_end(&self) -> bool {
        self.index.is_some_and(|i| i + 1 >= self.entries.len())
    }

    /// Whether the queue fills from `id` (its load `load`) and has fewer than `ahead` songs
    /// still to come, those in `hidden` aside.
    pub fn runs_low(&self, id: &str, load: u64, ahead: usize, hidden: &Hidden) -> bool {
        self.fill.as_ref().is_some_and(|f| f.id == id && f.load == load)
            && self.entries.iter().skip(self.index.map_or(0, |i| i + 1)).filter(|e| !self.skips(hidden, &e.track)).take(ahead).count() < ahead
    }

    /// Whether playback goes past `t`, one of the queue's songs: it's in `hidden`, and not
    /// asked for (`hidden_asked`).
    pub fn skips(&self, hidden: &Hidden, t: &Track) -> bool {
        hidden.song(&t.id) || (hidden.by_artist(t) && !(self.hidden_asked && !self.elsewhere.contains(&t.id)))
    }

    /// `at_end`, or only songs in `hidden` are still to come.
    pub fn at_end_past(&self, hidden: &Hidden) -> bool {
        self.index.is_some_and(|i| self.entries.iter().skip(i + 1).all(|e| self.skips(hidden, &e.track)))
    }

    /// Play `tracks` from `start`; `fill`: a playlist still coming in, whose other songs
    /// follow. False (and nothing changes) when there are none. With explicit songs hidden
    /// they're left out, and an explicit `start` plays the next song that isn't.
    pub fn replace(&mut self, tracks: Vec<impl Into<Entry>>, start: usize, fill: Option<QueueFill>) -> bool {
        let entries: Vec<Entry> = tracks.into_iter().map(|t| Entry { unshuffled_at: None, ..t.into() }).collect();
        self.replace_entries(entries, start, fill)
    }

    fn replace_entries(&mut self, mut entries: Vec<Entry>, mut start: usize, fill: Option<QueueFill>) -> bool {
        if self.hide_explicit {
            start = entries.iter().take(start).filter(|e| !e.track.explicit).count();
            entries.retain(|e| !e.track.explicit);
        }
        if entries.is_empty() {
            return false;
        }
        self.fill = fill;
        self.index = Some(start.min(entries.len() - 1));
        self.entries = entries;
        self.reset_play_history();
        self.elsewhere.clear();
        self.joined_before.clear();
        self.hidden_asked = false;
        self.unshuffled = None;
        self.mixed.clear();
        self.sel.clear();
        self.chips.clear();
        true
    }

    /// `replace`, with shuffle carrying over as repeat does: on, the song picked plays first
    /// and the rest are shuffled behind it, as the Shuffle button would (#376).
    pub fn replace_keeping_shuffle(&mut self, tracks: Vec<impl Into<Entry>>, start: usize, fill: Option<QueueFill>) -> bool {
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
        let mut cur = self.current_entry()?.clone();
        cur.unshuffled_at = None;
        let track = cur.track.clone();
        self.entries = vec![cur];
        self.reset_play_history();
        self.index = Some(0);
        self.elsewhere.clear();
        self.joined_before.clear();
        self.unshuffled = None;
        self.mixed.clear();
        self.fill = None;
        self.sel.clear();
        self.chips.clear();
        Some(track)
    }

    /// Play `tracks` shuffled, with shuffle on (see `shuffle_to_play`): false as `replace`.
    pub fn replace_shuffled(&mut self, tracks: Vec<impl Into<Entry>>, fill: Option<QueueFill>) -> bool {
        let mut entries: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
        for (i, e) in entries.iter_mut().enumerate() {
            e.unshuffled_at = Some(i);
        }
        let order = entries.iter().map(|e| e.track.id.clone()).collect();
        super::shuffle_to_play(&mut entries, self);
        let played = self.replace_entries(entries, 0, fill);
        if played {
            self.unshuffled = Some(order);
            self.mixed.clear();
        }
        played
    }

    /// Take up a queue from elsewhere (last session, another device), at `index`, which
    /// the caller has checked is one of `tracks`.
    /// `unshuffled`: shuffled, the order to go back to (see `saved_order`).
    pub fn adopt(&mut self, tracks: Vec<impl Into<Entry>>, index: usize, unshuffled: Option<Vec<String>>) {
        self.entries = tracks.into_iter().map(Into::into).collect();
        self.reset_play_history();
        self.elsewhere.clear();
        self.joined_before.clear();
        self.hidden_asked = false;
        self.index = Some(index);
        self.fill = None;
        if let Some(order) = &unshuffled {
            // Older sessions and remote handoffs carry only track ids; keep any row positions
            // already restored from the local session.
            if self.entries.iter().all(|e| e.unshuffled_at.is_none()) {
                let mut places: std::collections::HashMap<&str, std::collections::VecDeque<usize>> = Default::default();
                for (i, id) in order.iter().enumerate() {
                    places.entry(id.as_str()).or_default().push_back(i);
                }
                for e in &mut self.entries {
                    e.unshuffled_at = places.get_mut(e.track.id.as_str()).and_then(|p| p.pop_front());
                }
            }
        } else {
            self.clear_unshuffled_marks();
        }
        self.unshuffled = unshuffled;
        self.mixed.clear();
        self.sel.clear();
        self.chips.clear();
        self.drop_explicit();
    }

    /// The queue shown is another device's, and is shuffled there or isn't: the order it had
    /// before is known there only.
    pub fn show_shuffled(&mut self, on: bool) {
        if on {
            for (i, e) in self.entries.iter_mut().enumerate() {
                e.unshuffled_at = Some(i);
            }
            self.unshuffled = Some(self.entries.iter().map(|e| e.track.id.clone()).collect());
        } else {
            self.unshuffled = None;
            self.clear_unshuffled_marks();
        }
    }

    /// The queue shown is another device's, with nothing in it.
    pub fn show_nothing(&mut self) {
        self.adopt(Vec::<Track>::new(), 0, None);
        self.index = None;
    }

    /// A song only another device has can't stay as its queue does. Whether it was the current
    /// one: the next is then, or the last.
    pub fn drop_unnamed(&mut self) -> bool {
        let Some(i) = self.entries.iter().position(|e| e.track.id.is_empty()) else { return false };
        self.entries.remove(i);
        let current = self.index == Some(i);
        self.index = self.index.map(|c| c - usize::from(c > i)).map(|c| c.min(self.entries.len().saturating_sub(1))).filter(|_| !self.entries.is_empty());
        current
    }

    /// The current song is `length` long, by the device that played it: kept if the song
    /// doesn't say itself.
    pub fn note_length(&mut self, length: Duration) {
        let secs = length.as_secs_f64().round() as u32;
        if secs > 0
            && let Some(e) = self.index.and_then(|i| self.entries.get_mut(i))
        {
            e.track.duration = e.track.duration.filter(|d| *d > 0).or(Some(secs));
        }
    }

    /// With explicit songs hidden, take them out, all but the one playing.
    pub fn drop_explicit(&mut self) {
        if !self.hide_explicit {
            return;
        }
        let mut i = 0;
        let (cur, mut index) = (self.index, self.index);
        let mut dropped = Vec::new();
        self.entries.retain(|e| {
            let keep = !e.track.explicit || Some(i) == cur;
            if !keep && cur.is_some_and(|c| i < c) {
                index = index.map(|c| c - 1);
            }
            if !keep {
                dropped.push(i);
            }
            i += 1;
            keep
        });
        self.index = index;
        // A picked song taken out isn't picked any more, and the picks after it move up.
        if !dropped.is_empty() && (!self.sel.rows.is_empty() || self.sel.anchor.is_some() || self.sel.cursor.is_some() || self.sel.focused.is_some()) {
            let moves = |r: usize| r - dropped.iter().filter(|&&d| d < r).count();
            self.sel.rows = self.sel.rows.iter().filter(|r| dropped.binary_search(r).is_err()).map(|&r| moves(r)).collect();
            self.sel.anchor = self.sel.anchor.filter(|r| dropped.binary_search(r).is_err()).map(moves);
            self.sel.cursor = self.sel.cursor.filter(|r| dropped.binary_search(r).is_err()).map(moves);
            self.sel.focused = self.sel.focused.filter(|r| dropped.binary_search(r).is_err()).map(moves);
        }
    }

    /// Next, or the end of a song: true when there's a song to play. At the end of a
    /// playlist still coming in, playback waits for its next songs. (Repeating one song
    /// is the caller's: a song's end replays it rather than coming here.)
    pub fn advance(&mut self) -> bool {
        let Some(i) = self.index else { return false };
        if i + 1 < self.entries.len() {
            self.index = Some(i + 1);
        } else if self.fill.is_some() {
            self.wait_for_more();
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

    /// Playback stopped at the end: it goes on with the next songs of a playlist still coming in.
    pub fn wait_for_more(&mut self) {
        if let Some(fill) = &mut self.fill {
            fill.ran_out = true;
        }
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

    /// `advance`, past the songs in `hidden` (a song's Hide song). False when none is left
    /// to play, and then the queue stays on the song it was on.
    pub fn advance_past(&mut self, hidden: &Hidden) -> bool {
        self.step_past(hidden, Self::advance)
    }

    /// `back`, past the songs in `hidden`, as `advance_past`.
    pub fn back_past(&mut self, hidden: &Hidden) -> bool {
        self.step_past(hidden, Self::back)
    }

    fn step_past(&mut self, hidden: &Hidden, step: fn(&mut Self) -> bool) -> bool {
        let from = self.index;
        // An explicit song left to finish goes once the queue steps off it (`drop_explicit`):
        // kept here, it comes back if no song is found to step to.
        let leaving = self.current().is_some_and(|t| self.hide_explicit && t.explicit).then(|| (self.entries.clone(), self.sel.clone()));
        for _ in 0..self.entries.len().max(1) {
            if !step(self) {
                break;
            }
            if !self.current().is_some_and(|t| self.skips(hidden, t)) {
                return true;
            }
        }
        if let Some((entries, sel)) = leaving {
            (self.entries, self.sel) = (entries, sel);
        }
        self.index = from;
        false
    }

    /// Repeat One replays the song, unless it's hidden, or an explicit one left to finish when
    /// those were hidden.
    pub fn repeats_one(&self, hidden: &Hidden) -> bool {
        self.repeat == Repeat::One && !self.current().is_some_and(|t| (self.hide_explicit && t.explicit) || self.skips(hidden, t))
    }

    /// What gapless handoff stages after the current song: none at the end of a playlist still
    /// loading (`advance` waits for more there instead of wrapping on Repeat All), or when what
    /// comes is explicit while those are hidden, or hidden itself (the song's end skips it).
    pub fn gapless_next(&self, repeat_one: bool, hidden: &Hidden) -> Option<&Track> {
        let track = if repeat_one {
            self.current()
        } else if self.fill.is_some() && self.at_end() {
            None
        } else {
            self.upcoming()
        }?;
        (!(self.hide_explicit && track.explicit) && !self.skips(hidden, track)).then_some(track)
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

    /// Paused while waiting for more songs.
    pub fn call_off(&mut self, generation: u64) {
        self.called_off = self.current().map(|t| (generation, t.id.clone()));
    }

    /// Whether Play goes on to the songs awaited before the pause: once, and only from the
    /// song they were awaited at. Another device's queue puts one here without a new play.
    pub fn take_called_off(&mut self, generation: u64) -> bool {
        self.called_off.take().is_some_and(|(g, id)| g == generation && self.current().is_some_and(|t| t.id == id))
    }

    fn reset_play_history(&mut self) {
        self.pending_plays.clear();
        self.played.clear();
    }

    pub fn expect_playback(&mut self, generation: u64) {
        if let Some(track) = self.current() {
            self.pending_plays.insert(generation, track.id.clone());
        }
    }

    pub fn confirm_playback(&mut self, generation: u64) {
        if let Some(id) = self.pending_plays.remove(&generation) {
            self.played.insert(id);
        }
        // The engine cannot start an older request after this confirmation.
        self.pending_plays.retain(|&g, _| g > generation);
    }

    /// The original mode starts a new shuffled run with the current song.
    pub fn toggle_shuffle(&mut self) {
        self.toggle_shuffle_with_history(false);
    }

    /// On, optionally keep previously started songs behind the playback cursor.
    /// Off, go on from the current song in the original order (see `unshuffle`).
    pub fn toggle_shuffle_with_history(&mut self, unplayed_only: bool) {
        // The songs come back in another order: nothing stays picked.
        self.sel.clear();
        if self.unshuffled.take().is_some() {
            self.drop_mixed();
            return self.unshuffle();
        }
        // Nothing to shuffle: the next queue would turn it off anyway.
        if self.entries.is_empty() {
            return;
        }
        for (i, e) in self.entries.iter_mut().enumerate() {
            e.unshuffled_at = Some(i);
        }
        self.unshuffled = Some(self.entries.iter().map(|e| e.track.id.clone()).collect());
        self.mixed.clear();
        let cur = self.index.filter(|&i| i < self.entries.len());
        if let Some(c) = cur {
            self.entries[..=c].rotate_right(1);
            self.index = Some(0);
        }
        let mut next = usize::from(cur.is_some());
        if unplayed_only && cur.is_some() {
            let (mut history, mut upcoming): (Vec<_>, Vec<_>) = self.entries.drain(1..)
                .partition(|entry| self.played.contains(&entry.track.id));
            self.index = Some(history.len());
            next += history.len();
            history.append(&mut self.entries);
            history.append(&mut upcoming);
            self.entries = history;
        }
        let (done, rest) = self.entries.split_at_mut(next);
        super::shuffle_with_mode(rest, done, self.shuffle_mode, |e| &e.track);
    }

    /// Freshly shuffle the upcoming songs without turning shuffle off or losing the original order.
    /// Explicitly queued, jam-added, and Smart shuffle songs stay in their slots.
    pub fn reshuffle(&mut self) {
        if !self.shuffled() {
            return;
        }
        self.sel.clear();
        let cur = self.index.filter(|&i| i < self.entries.len());
        let next = cur.map_or(0, |c| c + 1);
        if next + 1 >= self.entries.len() {
            return;
        }
        let upcoming: Vec<Entry> = self.entries.drain(next..).collect();
        let fixed: Vec<bool> = upcoming.iter().map(|e| e.queued || e.jam.is_some() || self.mixed.contains(&e.track.id)).collect();
        let mut pool: Vec<Entry> = upcoming.iter().zip(&fixed).filter(|(_, f)| !**f).map(|(e, _)| e.clone()).collect();
        if pool.len() > 1 {
            super::shuffle_with_mode(&mut pool, &self.entries[..next], self.shuffle_mode, |e| &e.track);
        }
        let mut pool_iter = pool.into_iter();
        for (entry, is_fixed) in upcoming.into_iter().zip(fixed) {
            if is_fixed {
                self.entries.push(entry);
            } else if let Some(next_entry) = pool_iter.next() {
                self.entries.push(next_entry);
            }
        }
    }

    /// Put the songs back in their original order, the song playing in its place there, so
    /// what comes after it plays next. Songs that joined while shuffled (Play next, Add to
    /// queue, autoplay) stay beside it: those that were to come right after it, those that
    /// played right before.
    fn unshuffle(&mut self) {
        // Nothing playing: the songs in their order, any that joined last.
        let cur = self.index.filter(|&i| i < self.entries.len());
        let place: Vec<Option<usize>> = self.entries.iter_mut().map(|e| e.unshuffled_at.take()).collect();
        // Where the song playing goes: its place, or (one that joined) after the nearest
        // song before it that has one.
        let at = match cur {
            None => (usize::MAX, 2),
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

    /// A song's length in seconds, if one of its entries has it.
    pub fn duration(&self, id: &str) -> Option<u32> {
        self.entries.iter().filter(|e| e.track.id == id).find_map(|e| e.track.duration)
    }

    /// Play the entry after the current song: true when nothing was playing, so it starts now.
    pub fn play_next(&mut self, entry: impl Into<Entry>) -> bool {
        let at = self.index.map_or(0, |i| i + 1).min(self.entries.len());
        let mut entry = entry.into();
        entry.queued = true;
        entry.unshuffled_at = None;
        self.note_added(&entry.track.id);
        self.picks_inserted(at, 1);
        self.entries.insert(at, entry);
        if self.index.is_some() {
            return false;
        }
        self.index = Some(0);
        true
    }

    /// Add the entry right after any previously queued up-next tracks, before remaining
    /// playlist or autoplay tracks: true when nothing was playing, so it starts now.
    pub fn enqueue_up_next(&mut self, entry: impl Into<Entry>) -> bool {
        let mut entry = entry.into();
        entry.queued = true;
        entry.unshuffled_at = None;
        let Some(cur) = self.index else {
            return self.enqueue(entry);
        };
        let mut at = (cur + 1).min(self.entries.len());
        while at < self.entries.len() && self.entries[at].queued {
            at += 1;
        }
        self.note_added(&entry.track.id);
        self.picks_inserted(at, 1);
        self.entries.insert(at, entry);
        false
    }

    /// The songs added by hand that come right after the current one, by id.
    pub fn added_to_come(&self) -> Vec<String> {
        let from = self.index.map_or(0, |i| i + 1).min(self.entries.len());
        self.entries[from..].iter().take_while(|e| e.queued).map(|e| e.track.id.clone()).collect()
    }

    /// Mark the songs to come as added by hand through the last of those `ids` names (see
    /// `added_block`): a queue from another device doesn't say which were. Those before them
    /// were added there, and go with them.
    pub fn mark_added(&mut self, ids: &[String]) {
        let from = self.index.map_or(0, |i| i + 1).min(self.entries.len());
        let end = added_block(self.entries[from..].iter().map(|e| e.track.id.as_str()), ids).1;
        for e in &mut self.entries[from..from + end] {
            e.queued = true;
        }
    }

    /// Add multiple entries in order right after any previously queued up-next tracks.
    pub fn add_many_up_next(&mut self, entries: Vec<Entry>) -> bool {
        self.add_many_at(entries, |q| {
            let from = q.index.map_or(0, |i| i + 1).min(q.entries.len());
            from + q.entries[from..].iter().take_while(|e| e.queued).count()
        })
    }

    /// Add multiple entries in order at the place `at` gives. Nothing playing, the first
    /// goes at the end and starts (true), and `at` is asked with it current.
    fn add_many_at(&mut self, entries: Vec<Entry>, at: impl FnOnce(&Self) -> usize) -> bool {
        let mut entries = entries.into_iter().map(|e| Entry { queued: true, unshuffled_at: None, ..e });
        let mut start = false;
        if self.index.is_none() {
            let Some(first) = entries.next() else { return false };
            start = self.enqueue(first);
        }
        // All at once: a long playlist would be gone through again for each of its songs.
        let at = at(self);
        let entries: Vec<Entry> = entries.collect();
        let have: HashSet<&str> = self.entries.iter().map(|e| e.track.id.as_str()).collect();
        let new: Vec<String> = entries.iter().map(|e| &e.track.id).filter(|id| !have.contains(id.as_str())).cloned().collect();
        new.into_iter().for_each(|id| self.joins(id));
        self.picks_inserted(at, entries.len());
        self.entries.splice(at..at, entries);
        start
    }

    /// Entries after the current song (`next`), in their order, or where `enqueue` adds: true
    /// when nothing was playing, so the first starts now.
    pub fn add_many(&mut self, entries: Vec<Entry>, next: bool) -> bool {
        if next && self.index.is_some() {
            // Each goes in right after the current song, so the last first.
            for e in entries.into_iter().rev() {
                self.play_next(e);
            }
            return false;
        }
        self.add_many_at(entries, Self::before_radio)
    }

    /// The place of the first radio song still to come, or the end when there's none (or
    /// nothing plays): what the listener adds goes ahead of what autoplay did, but after what
    /// they added before.
    fn before_radio(&self) -> usize {
        let from = self.index.map_or(self.entries.len(), |i| i + 1);
        let radio = self.entries.iter().skip(from).position(|e| e.radio).map_or(self.entries.len(), |i| from + i);
        // Never ahead of what was added before.
        self.entries.iter().rposition(|e| e.queued).map_or(radio, |i| radio.max(i + 1))
    }

    /// The entry is the current song, the one before it played and what was to come
    /// still after it.
    pub fn play_now(&mut self, entry: impl Into<Entry>) {
        if !self.play_next(entry) {
            self.index = self.index.map(|i| i + 1);
        }
    }

    /// Add the entry at the end, ahead of a radio's songs still to come (`before_radio`): true
    /// when nothing was playing, so it starts now.
    pub fn enqueue(&mut self, entry: impl Into<Entry>) -> bool {
        let mut entry = entry.into();
        entry.queued = true;
        entry.unshuffled_at = None;
        self.note_added(&entry.track.id);
        let at = self.before_radio();
        self.picks_inserted(at, 1);
        self.entries.insert(at, entry);
        if self.index.is_some() {
            return false;
        }
        self.index = Some(at);
        true
    }

    /// Take song `i` out, unless it's the one playing: the queue before, for Undo.
    pub fn remove(&mut self, i: usize) -> Option<Saved> {
        if i >= self.entries.len() || Some(i) == self.index {
            return None;
        }
        let before = self.save();
        self.picks_removed(i);
        self.entries.remove(i);
        if let Some(cur) = self.index.filter(|&c| c > i) {
            self.index = Some(cur - 1);
        }
        Some(self.left(before))
    }

    /// Take the songs `rows` name out, the one playing staying (and unpicked): the queue
    /// before, for Undo. `None` when none of them goes.
    pub fn remove_many(&mut self, rows: &[usize]) -> Option<Saved> {
        let mut gone: Vec<usize> = rows.iter().copied().filter(|&i| i < self.entries.len() && Some(i) != self.index).collect();
        if gone.is_empty() {
            return None;
        }
        gone.sort_unstable();
        gone.dedup();
        let before = self.save();
        // Lowest first: each one out already shifts the songs after it up a row.
        for (k, &i) in gone.iter().enumerate() {
            let at = i - k;
            self.picks_removed(at);
            self.entries.remove(at);
        }
        if let Some(cur) = self.index {
            self.index = Some(cur - gone.iter().filter(|&&i| i < cur).count());
            self.sel.rows.remove(&self.index.unwrap());
        }
        Some(self.left(before))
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
        self.sel.clear();
        // A chip's mix still on its way would fill it again.
        self.chips.clear();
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
        let waiting = self.fill.as_ref().is_some_and(|f| f.ran_out);
        (self.entries, self.elsewhere, self.index, self.fill, self.unshuffled) = (s.entries, s.elsewhere, s.index, s.fill, s.unshuffled);
        self.chips = s.chips;
        self.mixed.clear();
        self.sel.clear();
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
    pub fn fill_saved(&mut self, saved: Option<&mut Saved>, id: &str, load: u64, tracks: Vec<impl Into<Entry>>, more: bool, playing_it: bool) -> Option<Filled> {
        let tracks: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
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
        Saved { entries: self.entries.clone(), elsewhere: self.elsewhere.clone(), index: self.index, fill: self.fill.clone(), unshuffled: self.unshuffled.clone(), chips: self.chips.clone(), left: Default::default(), pages: Vec::new() }
    }

    fn left(&self, mut before: Saved) -> Saved {
        before.left = self.fingerprint();
        before
    }

    fn fingerprint(&self) -> Fingerprint {
        (self.entries.iter().map(|e| (e.track.id.clone(), e.jam_id().map(str::to_owned), e.row.clone())).collect(), self.index)
    }

    /// Song `i` plays next, as one queued with Play next does: a radio's, playlist's or Smart
    /// shuffle's song is the listener's from then on. False when it was next already.
    pub fn move_next(&mut self, i: usize) -> bool {
        if i >= self.entries.len() || Some(i) == self.index {
            return false;
        }
        let moved = self.move_track(i, self.index.map_or(0, |c| c + 1));
        let entry = &mut self.entries[self.index.map_or(0, |c| c + 1)];
        (entry.queued, entry.radio) = (true, false);
        self.mixed.remove(&entry.track.id);
        moved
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
        self.picks_moved(from, to);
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
        entry.queued = true;
        entry.unshuffled_at = None;
        self.note_added(&entry.track.id);
        self.picks_inserted(gap, 1);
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
    #[cfg(test)]
    pub fn mix_in(&mut self, tracks: Vec<Track>) {
        self.mix_in_every(tracks, MIX_EVERY);
    }

    /// Same as [`mix_in`], using a custom spacing (`1..=10` songs between recommendations).
    pub fn mix_in_every(&mut self, tracks: Vec<Track>, every: usize) {
        let Some(i) = self.index.filter(|_| self.unshuffled.is_some()) else { return };
        let step = every.clamp(1, 10);
        // Songs land in among the ones to come: the picks would follow them across.
        self.sel.clear();
        let mut have: std::collections::HashSet<String> = self.entries.iter().map(|e| e.track.id.clone()).collect();
        let mut at = i + 1;
        let hide = self.hide_explicit;
        for t in tracks.into_iter().filter(|t| !(hide && t.explicit) && have.insert(t.id.clone())) {
            at += step;
            if at > self.entries.len() {
                break;
            }
            self.mixed.insert(t.id.clone());
            self.joins(t.id.clone());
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
        // Songs go from among the ones to come: the picks would follow them across.
        self.sel.clear();
        let Some(cur) = self.index else { return };
        let mixed = std::mem::take(&mut self.mixed);
        let mut i = 0;
        self.entries.retain(|e| {
            i += 1;
            i - 1 <= cur || e.jam.is_some() || !mixed.contains(&e.track.id)
        });
    }

    /// The chips to show over Up next. None over another's queue (a jam host's, or a
    /// phone's): a mix would change the copy shown here, not what plays.
    pub fn chips_shown(&self, theirs: bool) -> &[RadioChip] {
        if theirs { &[] } else { &self.chips }
    }

    /// The chips, and which songs a radio put here, to have again with `keep_mixes`.
    pub fn mixes(&self) -> (Vec<RadioChip>, Vec<bool>) {
        (self.chips.clone(), self.entries.iter().map(|e| e.radio).collect())
    }

    /// The same songs are back from another device, which doesn't say which were a radio's:
    /// a chip's mix takes out those only.
    pub fn keep_mixes(&mut self, (chips, radio): (Vec<RadioChip>, Vec<bool>)) {
        self.chips = chips;
        for (e, radio) in self.entries.iter_mut().zip(radio) {
            e.radio = radio;
        }
    }

    /// Radio songs for `seed` join the end, without the seed or songs already queued.
    /// Returns whether the song playing was the last one.
    pub fn add_radio(&mut self, seed: &str, tracks: Vec<Track>) -> bool {
        let have: std::collections::HashSet<String> = self.entries.iter().map(|e| e.track.id.clone()).collect();
        let was_at_end = self.at_end();
        let added: Vec<Track> = tracks.into_iter().filter(|t| t.id != seed && !have.contains(&t.id) && !(self.hide_explicit && t.explicit)).collect();
        added.iter().for_each(|t| self.joins(t.id.clone()));
        self.entries.extend(added.into_iter().map(|t| Entry { radio: true, ..t.into() }));
        was_at_end
    }

    /// Autoplay from related songs takes one of `tracks` at a time: any that isn't queued
    /// yet, by another artist than the song playing if there is one.
    pub fn pick_related(&self, mut tracks: Vec<Track>) -> Option<Track> {
        use super::shuffle::{ShuffleMode, artist, shuffle_with_mode};
        let have: HashSet<&str> = self.entries.iter().map(|e| e.track.id.as_str()).collect();
        tracks.retain(|t| !have.contains(t.id.as_str()) && !(self.hide_explicit && t.explicit));
        let playing = self.current().and_then(artist);
        if tracks.iter().any(|t| artist(t) != playing) {
            tracks.retain(|t| artist(t) != playing);
        }
        shuffle_with_mode(&mut tracks, &[], ShuffleMode::TrueRandom, |t| t);
        tracks.into_iter().next()
    }

    /// A chip's mix is here, for `add_radio`: the radio songs still to come make way, and the
    /// ones added by hand stay. `mix`: the chip's; `None` when it couldn't be made, and it's
    /// the song's own radio, the first chip's. With no song of `tracks` (`seed`'s mix) to join,
    /// nothing changes.
    pub fn take_mix(&mut self, mix: Option<&str>, seed: &str, tracks: &[Track]) {
        let from = self.index.map_or(0, |i| i + 1);
        let stays: HashSet<&str> = self.entries.iter().enumerate().filter(|(i, e)| *i < from || !e.radio).map(|(_, e)| e.track.id.as_str()).collect();
        if !tracks.iter().any(|t| t.id != seed && !stays.contains(t.id.as_str()) && !(self.hide_explicit && t.explicit)) {
            return;
        }
        for (i, c) in self.chips.iter_mut().enumerate() {
            c.selected = mix.map_or(i == 0, |m| c.mix == m);
        }
        // Songs go from among the ones to come: the picks would follow them across.
        self.sel.clear();
        let mut i = 0;
        self.entries.retain(|e| {
            i += 1;
            i <= from || !e.radio
        });
    }

    /// The next page of the playlist the queue fills from (`id`, `load`) joins it; `more`:
    /// pages still follow. `playing_it`: the queue still plays that playlist. `None` when
    /// the page doesn't apply (though the last one still ends the fill); an empty last
    /// page that does still says whether playback was waiting for it.
    pub fn fill_from(&mut self, id: &str, load: u64, tracks: Vec<impl Into<Entry>>, more: bool, playing_it: bool) -> Option<Filled> {
        let fill = self.fill.as_mut().filter(|f| f.id == id && f.load == load)?;
        let ran_out = std::mem::take(&mut fill.ran_out);
        if !more {
            self.fill = None;
        }
        if !playing_it {
            return None;
        }
        let hide = self.hide_explicit;
        let mut tracks: Vec<Entry> = tracks.into_iter().map(|t| Entry { unshuffled_at: None, ..t.into() }).collect();
        // A song Smart shuffle mixed in is the playlist's own after all: its copy from here
        // stays, and the mixed-in one, if still to come, goes.
        for t in tracks.iter().map(|e| &e.track).filter(|t| !(hide && t.explicit)) {
            if self.mixed.remove(&t.id) {
                self.elsewhere.remove(&t.id);
                let cur = self.index.unwrap_or(0);
                if let Some(at) = self.entries.iter().skip(cur + 1).position(|e| e.jam.is_none() && e.track.id == t.id) {
                    self.entries.remove(cur + 1 + at);
                }
            }
        }
        let was_at_end = self.at_end();
        if let Some(order) = &mut self.unshuffled {
            let base = order.len();
            for (k, e) in tracks.iter_mut().enumerate() {
                e.unshuffled_at = Some(base + k);
            }
            order.extend(tracks.iter().map(|e| e.track.id.clone()));
        }
        self.entries.extend(tracks.into_iter().filter(|e| !(hide && e.track.explicit)));
        if self.unshuffled.is_some() {
            // Shuffled, the songs to come come in another order: nothing stays picked.
            self.sel.clear();
            // Mixed into what's still to come, past the next song (it may be loading already)
            // and any explicitly queued songs so kept/queued tracks aren't shuffled into the playlist.
            let mut from = self.index.map_or(0, |i| i + if was_at_end { 1 } else { 2 }).min(self.entries.len());
            while from < self.entries.len() && self.entries[from].queued {
                from += 1;
            }
            let (done, rest) = self.entries.split_at_mut(from);
            if rest.iter().any(|e| e.queued) {
                let mut slots = Vec::new();
                let mut movable = Vec::new();
                for (i, e) in rest.iter().enumerate() {
                    if !e.queued {
                        slots.push(i);
                        movable.push(e.clone());
                    }
                }
                super::shuffle_with_mode(&mut movable, done, self.shuffle_mode, |e| &e.track);
                for (slot, entry) in slots.into_iter().zip(movable) {
                    rest[slot] = entry;
                }
            } else {
                super::shuffle_with_mode(rest, done, self.shuffle_mode, |e| &e.track);
            }
        }
        Some(Filled { ran_out, was_at_end })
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

    /// Store each name once, with positions relative to the portion saved.
    pub fn saved_playlists(&self) -> Vec<(PlaylistSource, Vec<usize>)> {
        let Some((entries, _)) = self.saved_entries() else { return Vec::new() };
        let mut places = BTreeMap::new();
        for (i, entry) in entries.iter().enumerate() {
            if let Some(source) = entry.playlist.as_deref() {
                places.entry(source).or_insert_with(Vec::new).push(i);
            }
        }
        places.into_iter().map(|(source, rows)| (source.clone(), rows)).collect()
    }

    fn saved_entries(&self) -> Option<(&[Entry], usize)> {
        let (from, kept) = self.around(SAVED_BEFORE, SAVED_AFTER)?;
        Some((kept, self.index? - from))
    }

    /// The part of the queue from `before` songs ahead of the current one up to `after` past
    /// it, and the place its first song has.
    pub fn around(&self, before: usize, after: usize) -> Option<(usize, &[Entry])> {
        let i = self.index?;
        let from = i.saturating_sub(before);
        let to = (i + after).min(self.entries.len());
        Some((from, &self.entries[from..to]))
    }

    fn saved_unshuffled_pairs(&self) -> Option<(&[Entry], Vec<usize>)> {
        self.unshuffled.as_ref()?;
        let (kept, _) = self.saved_entries()?;
        let mut pairs: Vec<(usize, usize)> = kept.iter().enumerate().filter_map(|(row, e)| e.unshuffled_at.map(|slot| (slot, row))).collect();
        pairs.sort_unstable();
        Some((kept, pairs.into_iter().map(|(_, row)| row).collect()))
    }

    /// Shuffled, the order to go back to of the songs a saved session keeps (`saved`).
    pub fn saved_order(&self) -> Option<Vec<String>> {
        let (kept, rows) = self.saved_unshuffled_pairs()?;
        Some(rows.into_iter().map(|row| kept[row].track.id.clone()).collect())
    }

    /// Shuffled, positions in `saved` in their unshuffled order, so duplicate songs keep
    /// their own places across a restart.
    pub fn saved_unshuffled_rows(&self) -> Vec<usize> {
        self.saved_unshuffled_pairs().map_or_else(Vec::new, |(_, rows)| rows)
    }

    /// Shuffled, the order to go back to of `part`, some of the queue's songs.
    pub fn order_of<'a>(&self, part: impl Iterator<Item = &'a Track>) -> Option<Vec<String>> {
        let ids: std::collections::HashSet<&str> = part.map(|t| t.id.as_str()).collect();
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
        }
    }

    /// Which of `saved`'s songs joined after the queue started (`elsewhere`), so a restart
    /// doesn't make them part of the album or playlist it was started from.
    pub fn saved_joined(&self) -> Vec<String> {
        let Some((kept, _)) = self.saved_entries() else { return Vec::new() };
        let mut seen = HashSet::new();
        kept.iter().map(|e| &e.track.id).filter(|id| self.elsewhere.contains(*id) && seen.insert(id.as_str())).cloned().collect()
    }

    /// A restored session's songs that had joined it (`saved_joined`).
    pub fn restore_joined(&mut self, ids: Vec<String>) {
        self.elsewhere = ids.into_iter().filter(|id| self.entries.iter().any(|e| e.track.id == *id)).collect();
        self.joined_before = self.elsewhere.clone();
    }

    /// Which of `saved`'s songs were explicitly queued (`Entry::queued`), so they stay marked
    /// across a restart.
    pub fn saved_queued(&self) -> Vec<String> {
        let Some((kept, _)) = self.saved_entries() else { return Vec::new() };
        kept.iter().filter(|e| e.queued).map(|e| e.track.id.clone()).collect()
    }

    /// Which of `saved`'s songs a radio added (`Entry::radio`), by their places in it: the
    /// same song may be there again, added by hand.
    pub fn saved_radio(&self) -> Vec<usize> {
        let Some((kept, _)) = self.saved_entries() else { return Vec::new() };
        kept.iter().enumerate().filter(|(_, e)| e.radio).map(|(i, _)| i).collect()
    }

    /// Restore `Entry::queued` flags from a saved session (`saved_queued`). A radio's copy of
    /// a song (`restored`) stays the radio's.
    pub fn restore_queued(&mut self, ids: Vec<String>) {
        let set: std::collections::HashSet<String> = ids.into_iter().collect();
        if set.is_empty() {
            return;
        }
        for e in &mut self.entries {
            if !e.radio && set.contains(&e.track.id) {
                e.queued = true;
            }
        }
    }
}

/// Apply the session's playlist, radio and unshuffled positions to the original saved rows.
/// Done before `adopt`, which can leave songs out.
pub fn restored(tracks: Vec<Track>, radio: &[usize], playlists: Vec<(PlaylistSource, Vec<usize>)>, unshuffled_rows: &[usize]) -> Vec<Entry> {
    let mut entries: Vec<Entry> = tracks.into_iter().map(Entry::from).collect();
    for (source, rows) in playlists {
        let source = Arc::new(source);
        for i in rows {
            if let Some(e) = entries.get_mut(i) {
                e.playlist = Some(source.clone());
            }
        }
    }
    for &i in radio {
        if let Some(e) = entries.get_mut(i) {
            e.radio = true;
        }
    }
    for (slot, &i) in unshuffled_rows.iter().enumerate() {
        if let Some(e) = entries.get_mut(i)
            && e.unshuffled_at.is_none()
        {
            e.unshuffled_at = Some(slot);
        }
    }
    entries
}

/// Which of the songs to come (`to_come`, those after the current one) are the ones added by
/// hand that `added` names. Songs before the first of them are passed over, as they were added
/// on the other device, and from there it's the run of named songs: the same song further down
/// is just part of the list. Returns which of `added` are in that run, and where among
/// `to_come` it ends (0: none is there).
pub fn added_block<'a>(to_come: impl IntoIterator<Item = &'a str>, added: &[impl AsRef<str>]) -> (Vec<bool>, usize) {
    let mut found = vec![false; added.len()];
    let mut end = 0;
    for (i, id) in to_come.into_iter().enumerate() {
        match (0..added.len()).find(|&k| !found[k] && added[k].as_ref() == id) {
            Some(k) => {
                found[k] = true;
                end = i + 1;
            }
            // Only so many are passed over: a copy far down an unrelated queue would otherwise
            // make everything before it count as added.
            None if end > 0 || i >= 20 => break,
            None => {}
        }
    }
    (found, end)
}

#[cfg(test)]
mod tests {
    use super::{added_block, Duration, Entry, JamEntry, Queue, QueueFill, QueueList, RadioChip, Repeat, Track, pauses_in};

    #[test]
    fn pauses_in_matches_list_and_elsewhere() {
        let a = QueueList::Playlist("A".into());
        let b = QueueList::Playlist("B".into());
        assert!(pauses_in(None, None, false));
        assert!(pauses_in(Some(&a), Some(&a), false));
        assert!(!pauses_in(Some(&a), Some(&a), true));
        assert!(!pauses_in(Some(&b), Some(&a), false));
        assert!(!pauses_in(Some(&a), None, false));
    }

    #[test]
    fn queue_list_serde_round_trip() {
        for item in [QueueList::Playlist("PL1".into()), QueueList::History] {
            let json = serde_json::to_string(&item).unwrap();
            let back: QueueList = serde_json::from_str(&json).unwrap();
            assert_eq!(back, item);
        }
    }

    #[test]
    fn queue_list_target_round_trip() {
        use crate::model::Target;
        for target in [Target::Album("AL1".into()), Target::Playlist("PL1".into()), Target::Artist("AR1".into())] {
            let list = QueueList::of(&target).unwrap();
            assert_eq!(list.target(), Some(target));
        }
        for list in [QueueList::History, QueueList::Uploads, QueueList::Downloads, QueueList::Cached, QueueList::Recognized, QueueList::Offline("PL1".into())] {
            assert_eq!(list.target(), None);
        }
    }

    #[test]
    fn a_related_song_is_a_new_one_by_another_artist_where_there_is_one() {
        let by = |id: &str, artist: &str| Track { artists: vec![crate::model::Link { name: artist.into(), id: None }], ..track(id) };
        let mut q = Queue::new(Repeat::Off);
        q.replace(vec![by("a", "X"), by("b", "Y")], 1, None);
        let pick = |q: &Queue, tracks: &[Track]| q.pick_related(tracks.to_vec()).map(|t| t.id);
        // At random, so asked many times over.
        for _ in 0..50 {
            assert_eq!(pick(&q, &[by("a", "X"), by("c", "Y"), by("d", "Z"), by("e", "Y")]).as_deref(), Some("d"));
        }
        // Even when nearly all of them are by the one playing.
        let mostly: Vec<Track> = (0..17).map(|i| by(&format!("y{i}"), "Y")).chain([by("d", "Z")]).collect();
        for _ in 0..50 {
            assert_eq!(pick(&q, &mostly).as_deref(), Some("d"));
        }
        // Only the same artist's left: still one, rather than stopping.
        assert_eq!(pick(&q, &[by("b", "Y"), by("c", "Y")]).as_deref(), Some("c"));
        assert_eq!(pick(&q, &[by("a", "X"), by("b", "Y")]), None);
        q.hide_explicit = true;
        assert_eq!(pick(&q, &[Track { explicit: true, ..by("c", "Z") }]), None);
    }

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
    fn smart_shuffle_mix_in_every_respects_interval_and_clamps() {
        let songs: Vec<Track> = ["a", "b", "c", "d", "e", "f", "g", "h"].map(track).into();
        let mut q = Queue::new(Repeat::Off);
        q.replace_shuffled(songs.clone(), None);
        q.mix_in_every(vec![track("r1"), track("r2"), track("r3")], 2);
        let mixed: Vec<usize> = q.entries.iter().enumerate().filter(|(_, e)| e.track.id.starts_with('r')).map(|(i, _)| i).collect();
        assert_eq!(mixed, [3, 6, 9], "{:?}", ids(&q));

        // Values below 1 clamp to 1.
        let mut q = Queue::new(Repeat::Off);
        q.replace_shuffled(songs, None);
        q.mix_in_every(vec![track("r1"), track("r2")], 0);
        let mixed: Vec<usize> = q.entries.iter().enumerate().filter(|(_, e)| e.track.id.starts_with('r')).map(|(i, _)| i).collect();
        assert_eq!(mixed, [2, 4], "{:?}", ids(&q));
    }

    #[test]
    fn a_smart_shuffle_song_moved_to_play_next_stays_with_shuffle_off() {
        let mut q = Queue::new(Repeat::Off);
        q.replace_shuffled(["a", "b", "c", "d", "e", "f", "g", "h"].map(track).into(), None);
        q.mix_in(vec![track("r1"), track("r2")]);
        let at = q.entries.iter().position(|e| e.track.id == "r1").unwrap();
        assert!(q.move_next(at));
        q.toggle_shuffle();
        let left = ids(&q);
        assert!(left.contains(&"r1") && !left.contains(&"r2"), "{left:?}");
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

    /// Add to queue goes after the album playing and what was added before, ahead of autoplay's
    /// songs (#1474).
    #[test]
    fn added_songs_go_ahead_of_autoplays() {
        let album = || ["x", "y", "z"].map(|id| Entry::from(track(id))).to_vec();
        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        q.add_radio("c", vec![track("r1"), track("r2")]);
        // Picks stay on their songs: "c" and "r1".
        q.sel.rows = [2, 3].into();
        (q.sel.anchor, q.sel.cursor, q.sel.focused) = (Some(3), Some(2), Some(4));
        assert!(!q.add_many(album(), false));
        assert_eq!(ids(&q), ["a", "b", "c", "x", "y", "z", "r1", "r2"]);
        assert!(!q.enqueue(track("last")));
        assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "x", "y", "z", "last", "r1", "r2"], Some(0)));
        assert_eq!(q.sel.rows, [2, 7].into());
        assert_eq!((q.sel.anchor, q.sel.cursor, q.sel.focused), (Some(7), Some(2), Some(8)));
        assert!(q.entries[3..7].iter().all(|e| e.queued && !e.radio));
        q.index = Some(3);
        assert!(q.plays_elsewhere());

        // During autoplay's own songs, they're next, in the order they were added.
        let mut q = queue(&["a"], 0, Repeat::Off);
        q.add_radio("a", vec![track("r1"), track("r2"), track("r3")]);
        q.index = Some(1);
        q.enqueue(track("x"));
        q.enqueue(track("y"));
        assert_eq!(ids(&q), ["a", "r1", "x", "y", "r2", "r3"]);
        // Only radio songs already played: at the end.
        q.index = Some(5);
        q.enqueue(track("z"));
        assert_eq!(ids(&q), ["a", "r1", "x", "y", "r2", "r3", "z"]);
    }

    /// Added before autoplay's songs are here, they're ahead of them all the same, and under
    /// Repeat all the next one is the added one.
    #[test]
    fn songs_added_before_the_radio_comes_stay_ahead_of_it() {
        let mut q = queue(&["a", "b"], 1, Repeat::All);
        q.enqueue(track("x"));
        assert_eq!(q.upcoming().unwrap().id, "x");
        q.add_radio("b", vec![track("r1")]);
        q.enqueue(track("y"));
        assert_eq!(ids(&q), ["a", "b", "x", "y", "r1"]);
    }

    /// With songs there but none playing, the first one added plays, from the end.
    #[test]
    fn adding_with_nothing_playing_starts_the_first_added() {
        let idle = || {
            let mut q = queue(&["a"], 0, Repeat::Off);
            q.add_radio("a", vec![track("r1")]);
            q.index = None;
            q
        };
        let mut q = idle();
        assert!(q.enqueue(track("x")));
        assert_eq!((ids(&q), q.index), (vec!["a", "r1", "x"], Some(2)));
        for next in [true, false] {
            let mut q = idle();
            assert!(!q.add_many(Vec::new(), next));
            assert_eq!(q.index, None);
            assert!(q.add_many(vec![track("x").into(), track("y").into()], next));
            assert_eq!((ids(&q), q.index), (vec!["a", "r1", "x", "y"], Some(2)));
        }
    }

    /// Autoplay's songs in among the others (a shuffle, a drag): ahead of the first of them.
    /// One made the listener's with Play next isn't one of them, nor is Smart shuffle's.
    #[test]
    fn added_songs_go_ahead_of_the_first_radio_song() {
        let mut q = queue(&["a", "b"], 0, Repeat::Off);
        q.add_radio("b", vec![track("r1"), track("r2")]);
        assert!(q.move_track(1, 3));
        assert_eq!(ids(&q), ["a", "r1", "b", "r2"]);
        q.enqueue(track("x"));
        assert_eq!(ids(&q), ["a", "x", "r1", "b", "r2"]);
        assert!(q.move_next(4));
        q.enqueue(track("y"));
        assert_eq!(ids(&q), ["a", "r2", "x", "y", "r1", "b"]);

        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        q.toggle_shuffle();
        q.mix_in_every(vec![track("smart")], 1);
        q.add_radio("a", vec![track("r1")]);
        let before = ids(&q).into_iter().map(str::to_owned).collect::<Vec<_>>();
        q.enqueue(track("x"));
        assert_eq!(ids(&q)[..4], before[..4]);
        assert_eq!(ids(&q)[4..], ["x", "r1"]);
    }

    /// A song added never plays before one added earlier, wherever autoplay's songs are: after
    /// Previous, one of them dragged up, or a shuffle.
    #[test]
    fn added_songs_never_go_ahead_of_earlier_ones() {
        // Added during autoplay's first song, then back to the one before it.
        let mut q = queue(&["a"], 0, Repeat::Off);
        q.add_radio("a", vec![track("r1"), track("r2")]);
        q.index = Some(1);
        q.enqueue(track("x"));
        q.index = Some(0);
        q.enqueue(track("y"));
        q.add_many(vec![track("z1").into(), track("z2").into()], false);
        assert_eq!(ids(&q), ["a", "r1", "x", "y", "z1", "z2", "r2"]);

        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        q.enqueue(track("x"));
        q.add_radio("a", vec![track("r1"), track("r2")]);
        assert!(q.move_track(4, 1));
        q.enqueue(track("y"));
        assert_eq!(ids(&q), ["a", "r1", "b", "c", "x", "y", "r2"]);

        // Whatever order the shuffle comes up with.
        for _ in 0..50 {
            let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
            q.enqueue(track("x"));
            q.add_radio("a", (0..8).map(|i| track(&format!("r{i}"))).collect());
            q.toggle_shuffle();
            q.enqueue(track("y"));
            q.enqueue(track("z"));
            let at = |id: &str| ids(&q).iter().position(|i| *i == id).unwrap();
            assert!(at("x") < at("y") && at("y") < at("z"), "{:?}", ids(&q));
        }

        // One that has played already holds nothing back.
        let mut q = queue(&["a"], 0, Repeat::Off);
        q.enqueue(track("x"));
        q.add_radio("a", vec![track("r1"), track("r2")]);
        q.index = Some(2);
        q.enqueue(track("y"));
        assert_eq!(ids(&q), ["a", "x", "r1", "y", "r2"]);
    }

    /// A radio song taken out and brought back is still one.
    #[test]
    fn added_songs_go_ahead_of_a_radio_song_brought_back() {
        let mut q = queue(&["a"], 0, Repeat::Off);
        q.add_radio("a", vec![track("r1"), track("r2")]);
        let saved = q.remove(1).unwrap();
        assert!(q.restore(saved, |_| false).is_some());
        q.enqueue(track("x"));
        assert_eq!(ids(&q), ["a", "x", "r1", "r2"]);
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

    /// Songs queued in a jam and still to come go on right after a list played in the
    /// queue's place, shuffled or not, and stay next when shuffle goes off (#774).
    #[test]
    fn songs_queued_in_a_jam_stay_next_after_a_list() {
        let jam = |id: &str| Entry::new(track(id), Some(JamEntry::new("guest".into(), None)));
        let mut q = queue(&["a", "b"], 0, Repeat::Off);
        q.play_next(jam("g1"));
        q.enqueue(jam("g2"));
        q.entries.insert(0, jam("g0"));
        q.index = Some(1);
        let queued = q.jam_to_come();
        assert_eq!(queued.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), ["g1", "g2"]);
        let mut plain = Queue::new(Repeat::Off);
        assert!(plain.replace(vec![track("x"), track("y"), track("z")], 1, None));
        plain.add_many(queued.clone(), true);
        assert_eq!((ids(&plain), plain.index), (vec!["x", "y", "g1", "g2", "z"], Some(1)));
        q.toggle_shuffle();
        assert!(q.replace_keeping_shuffle(vec![track("x"), track("y"), track("z")], 1, None));
        q.add_many(queued, true);
        assert_eq!((&ids(&q)[..3], q.index), (&["y", "g1", "g2"][..], Some(0)));
        q.toggle_shuffle();
        assert_eq!((ids(&q), q.index), (vec!["x", "y", "g1", "g2", "z"], Some(1)));
    }

    fn track(id: &str) -> Track {
        Track { id: id.into(), title: id.into(), artists: vec![], ..Default::default() }
    }

    #[test]
    fn a_song_without_a_length_takes_the_one_it_played_with() {
        let mut q = queue(&["a", "b"], 1, Repeat::Off);
        q.note_length(Duration::ZERO);
        assert_eq!(q.entries[1].track.duration, None, "not known there either");
        q.note_length(Duration::from_millis(212_600));
        assert_eq!((q.entries[0].track.duration, q.entries[1].track.duration), (None, Some(213)));
        q.note_length(Duration::from_secs(100));
        assert_eq!(q.entries[1].track.duration, Some(213), "its own stays");
    }

    #[test]
    fn a_queue_taken_up_has_nothing_added_until_something_is() {
        let mut q = Queue::new(Repeat::Off);
        q.adopt(vec![track("a"), track("b")], 0, None);
        assert!(!q.has_added());
        q.insert_at(1, track("c"));
        assert!(q.has_added());
    }

    #[test]
    fn a_song_without_an_album_takes_the_one_looked_up() {
        let album = |name: &str| crate::model::Link { name: name.into(), id: Some(format!("MPREb_{name}")) };
        let mut q = queue(&["a", "b", "a"], 0, Repeat::Off);
        q.entries[1].track.album = Some(album("Own"));
        assert!(q.name_album("a", &album("Found")));
        let albums: Vec<_> = q.entries.iter().map(|e| e.track.album.as_ref().map(|a| a.name.as_str())).collect();
        assert_eq!(albums, [Some("Found"), Some("Own"), Some("Found")]);
        // The album a song came with stays, and so does one already found.
        assert!(!q.name_album("b", &album("Found")));
        assert!(!q.name_album("a", &album("Other")));
        assert!(!q.name_album("gone", &album("Found")));
        assert_eq!(q.current().and_then(|t| t.album.as_ref()).map(|a| a.name.as_str()), Some("Found"));
    }

    #[test]
    fn a_song_without_a_year_takes_the_one_looked_up() {
        let mut q = queue(&["a", "b", "a"], 0, Repeat::Off);
        q.entries[1].track.year = Some(2020);
        assert!(q.set_year("a", 2022));
        let years: Vec<_> = q.entries.iter().map(|e| e.track.year).collect();
        assert_eq!(years, [Some(2022), Some(2020), Some(2022)]);
        assert!(!q.set_year("b", 2022));
        assert!(!q.set_year("a", 2024));
        assert!(!q.set_year("gone", 2022));
        assert_eq!(q.current().and_then(|t| t.year), Some(2022));
    }

    #[test]
    fn a_songs_length_comes_from_whichever_entry_has_it() {
        let mut q = queue(&["a", "b", "a"], 0, Repeat::Off);
        q.entries[2].track.duration = Some(245);
        assert_eq!(q.duration("a"), Some(245));
        assert_eq!(q.duration("b"), None);
        assert_eq!(q.duration("gone"), None);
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

    /// Picked rows stay on the songs they name as songs join, go and move around them.
    #[test]
    fn picks_follow_their_songs() {
        let mut q = queue(&["a", "b", "c", "d"], 1, Repeat::Off);
        q.sel.pick(2, false);
        q.sel.pick(3, true);
        assert_eq!(picked(&q), [2, 3]);
        // A song before them goes: the picks move up with their songs.
        q.remove(0).unwrap();
        assert_eq!(picked(&q), [1, 2]);
        // One of them goes: it isn't picked any more, the other stays on its song.
        q.remove(1).unwrap();
        assert_eq!(picked(&q), [1]);
        // A song joining ahead of them shifts them down; one joining at the end, as
        // autoplay's do, leaves them where they are.
        q.play_next(track("x"));
        assert_eq!(picked(&q), [2]);
        q.add_radio("x", vec![track("r1"), track("r2")]);
        assert_eq!(picked(&q), [2]);
        // The picked song moves: the pick follows it.
        assert!(q.move_track(2, 0));
        assert_eq!(picked(&q), [0]);
        // A new queue leaves nothing picked.
        assert!(q.replace(vec![track("p")], 0, None));
        assert_eq!(q.sel, Default::default());
    }

    #[test]
    fn picks_go_when_the_order_does() {
        let mut q = queue(&["a", "b", "c", "d", "e"], 2, Repeat::Off);
        q.sel.pick(0, false);
        // Shuffled, the songs come back in another order: nothing stays picked.
        q.toggle_shuffle();
        assert_eq!(q.sel, Default::default());
        // Off again, and picking, then shuffle once more: the same.
        assert!(q.replace(vec![track("a"), track("b")], 0, None));
        q.sel.pick(1, false);
        q.toggle_shuffle();
        q.toggle_shuffle();
        assert_eq!(q.sel, Default::default());
    }

    #[test]
    fn picking_songs_out_skips_the_one_playing() {
        let mut q = queue(&["a", "b", "c", "d"], 2, Repeat::Off);
        q.sel.pick(0, false);
        q.sel.pick(2, false);
        // The one playing can't go, the picked one before it does.
        let saved = q.remove_many(&[0, 2]).unwrap();
        assert_eq!((ids(&q), q.index), (vec!["b", "c", "d"], Some(1)));
        assert!(q.sel.rows.is_empty());
        // Undo brings the songs back; the picks don't come back with them.
        assert!(q.restore(saved, |_| true).is_some());
        assert_eq!(ids(&q), ["a", "b", "c", "d"]);
        // Nothing of the picks can go: nothing does.
        let mut q = queue(&["a", "b"], 0, Repeat::Off);
        q.sel.pick(0, false);
        assert!(q.remove_many(&[0, 7]).is_none());
        assert_eq!(ids(&q), ["a", "b"]);
    }

    #[test]
    fn picks_move_up_when_hidden_explicit_songs_go() {
        let mut q = queue(&["a", "b", "e1", "c", "e2", "d"], 1, Repeat::Off);
        // The queue helper's songs are all clean: the two "e" ones are the explicit ones.
        q.entries[2].track.explicit = true;
        q.entries[4].track.explicit = true;
        q.sel.pick(3, false);
        q.hide_explicit = true;
        q.drop_explicit();
        assert_eq!(ids(&q), ["a", "b", "c", "d"]);
        assert_eq!(picked(&q), [2]);
        // The picked one itself goes when it's explicit (all but the one playing do).
        q.sel.pick(0, false);
        q.entries[2].track.explicit = true;
        q.drop_explicit();
        assert_eq!(ids(&q), ["a", "b", "d"]);
        assert_eq!(picked(&q), [0]);
    }

    #[test]
    fn unpicking_the_last_queue_row_exits_selection_unless_select_mode_is_on() {
        let mut sel = super::Picked::default();
        sel.pick(1, false);
        assert!(sel.on && !sel.mode);
        sel.pick(1, false);
        assert!(!sel.on && sel.rows.is_empty() && sel.anchor.is_none());

        // From the Select button: unpicking the last row stays in Select mode.
        sel.start();
        sel.pick(1, false);
        sel.pick(1, false);
        assert!(sel.on && sel.mode && sel.rows.is_empty());
    }

    #[test]
    fn select_none_in_the_queue_exits_selection_unless_select_mode_is_on() {
        let mut sel = super::Picked::default();
        sel.pick(1, false);
        sel.pick_all(3);
        assert_eq!(sel.rows, [0, 1, 2].into());
        sel.pick_all(3);
        assert_eq!(sel, super::Picked::default(), "Select none after a click's pick ends picking");

        sel.start();
        sel.pick_all(3);
        sel.pick_all(3);
        assert!(sel.on && sel.mode && sel.rows.is_empty(), "from the Select button, picking goes on");
    }

    fn picked(q: &Queue) -> Vec<usize> {
        q.sel.rows.iter().copied().collect()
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
        assert!(!q.replace(Vec::<Track>::new(), 0, None));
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
    fn a_queue_thats_anothers_has_no_chips() {
        let mut q = queue(&["now", "r1"], 0, Repeat::Off);
        q.chips = vec![RadioChip { title: "Discover".into(), mix: "discover".into(), selected: false }];
        assert!(q.chips_shown(true).is_empty());
        assert_eq!(q.chips_shown(false).len(), 1);
    }

    #[test]
    fn a_radio_queue_back_unchanged_still_takes_a_chips_mix() {
        let mut q = queue(&["seed"], 0, Repeat::Off);
        q.add_radio("seed", vec![track("r1"), track("r2")]);
        q.play_next(track("mine"));
        q.chips = vec![RadioChip { title: "All".into(), mix: "all".into(), selected: true }, RadioChip { title: "Popular".into(), mix: "popular".into(), selected: false }];
        let mixes = q.mixes();
        // As it comes back: songs only.
        q.adopt(q.entries.iter().map(|e| e.track.clone()).collect(), 0, None);
        q.keep_mixes(mixes);
        q.take_mix(Some("popular"), "seed", &[track("p1")]);
        q.add_radio("seed", vec![track("p1")]);
        assert_eq!(ids(&q), vec!["seed", "mine", "p1"]);
        assert!(!q.chips[0].selected && q.chips[1].selected);
    }

    #[test]
    fn a_chips_mix_takes_the_place_of_the_radio_songs_to_come() {
        let chip = |mix: &str, selected| RadioChip { title: mix.to_uppercase(), mix: mix.into(), selected };
        let selected = |q: &Queue| q.chips.iter().filter(|c| c.selected).map(|c| c.mix.clone()).collect::<Vec<_>>();
        let mut q = queue(&["seed"], 0, Repeat::Off);
        q.add_radio("seed", vec![track("r1"), track("r2"), track("r3")]);
        q.chips = vec![chip("all", true), chip("discover", false)];
        q.index = Some(1);
        q.play_next(track("mine"));
        q.enqueue(track("last"));
        // A radio song queued again by hand is the listener's too.
        q.enqueue(track("r3"));
        assert_eq!(ids(&q), ["seed", "r1", "mine", "last", "r3", "r2", "r3"]);

        // Those played and the one playing stay, and so do the ones added by hand.
        let mix = vec![track("seed"), track("d1"), track("last"), track("r2")];
        q.take_mix(Some("discover"), "r1", &mix);
        q.add_radio("r1", mix);
        assert_eq!(ids(&q), ["seed", "r1", "mine", "last", "r3", "d1", "r2"]);
        assert_eq!((q.current().unwrap().id.as_str(), selected(&q)), ("r1", vec!["discover".to_owned()]));

        // One with nothing new to it leaves the songs to come where they are.
        for none in [vec![], vec![track("r1"), track("seed"), track("mine")]] {
            q.take_mix(None, "r1", &none);
            assert_eq!((ids(&q), selected(&q)), (vec!["seed", "r1", "mine", "last", "r3", "d1", "r2"], vec!["discover".to_owned()]));
        }

        // Cleared, it has no chips to pick from, and Undo brings them back.
        let saved = q.clear().unwrap();
        assert!(q.chips.is_empty());
        assert_eq!(q.restore(saved, |_| false), Some(false));
        assert_eq!(selected(&q), ["discover"]);

        // One that couldn't be made is the song's own radio.
        q.take_mix(None, "r1", &[track("d2")]);
        assert_eq!((ids(&q), selected(&q)), (vec!["seed", "r1", "mine", "last", "r3"], vec!["all".to_owned()]));

        // Another queue has no radio yet.
        q.replace(vec![track("a")], 0, None);
        assert!(q.chips.is_empty());
    }

    #[test]
    fn a_radio_song_moved_to_play_next_is_the_listeners() {
        let mut q = queue(&["seed"], 0, Repeat::Off);
        q.add_radio("seed", vec![track("r1"), track("r2"), track("r3")]);
        assert!(q.move_next(2));
        assert_eq!(ids(&q), ["seed", "r2", "r1", "r3"]);
        // One that's next already is too, and the one playing stays as it is.
        assert!(!q.move_next(1) && !q.move_next(0) && !q.move_next(9));
        q.enqueue_up_next(track("mine"));
        assert_eq!(ids(&q), ["seed", "r2", "mine", "r1", "r3"]);
        q.take_mix(None, "seed", &[track("d1")]);
        assert_eq!(ids(&q), ["seed", "r2", "mine"]);
        // One played before comes back after the one playing.
        q.index = Some(2);
        assert!(q.move_next(0));
        assert_eq!((ids(&q), q.index), (vec!["r2", "mine", "seed"], Some(1)));
        assert!(q.entries[2].queued);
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
    fn play_goes_on_to_awaited_songs_only_from_the_song_they_were_awaited_at() {
        let mut q = queue(&["a"], 0, Repeat::Off);
        assert!(!q.take_called_off(1));
        q.call_off(1);
        assert!(q.take_called_off(1));
        // Once: a later Play is for the song here.
        assert!(!q.take_called_off(1));
        // Another play since, of the same song too.
        q.call_off(1);
        assert!(!q.take_called_off(2));
        // Another device's queue, taken up without a play.
        q.call_off(1);
        q.adopt(vec![track("b"), track("c")], 0, None);
        assert!(!q.take_called_off(1));
        // Songs that joined meanwhile are what was awaited.
        q.call_off(1);
        q.add_radio("b", vec![track("d")]);
        assert!(q.take_called_off(1));
    }

    #[test]
    fn waiting_for_a_playlist_comes_before_repeating_it() {
        let mut q = Queue::new(Repeat::All);
        q.replace(vec![track("a"), track("b")], 1, filling("PL1", 1));
        // At the end of what came: it waits rather than starting over.
        assert!(!q.advance());
        assert_eq!(q.index, Some(1));
        // The load ends with nothing more: playback goes on, and now starts over.
        let f = q.fill_from("PL1", 1, Vec::<Track>::new(), false, true).unwrap();
        assert!(f.ran_out && f.was_at_end);
        assert!(q.fill.is_none());
        assert!(q.advance());
        assert_eq!(q.index, Some(0));
    }

    #[test]
    fn a_queue_runs_low_only_while_it_fills() {
        let mut q = Queue::new(Repeat::Off);
        q.replace(["a", "b", "c", "d"].map(track).into(), 0, filling("PL1", 1));
        let none = hidden(&[]);
        assert!(!q.runs_low("PL1", 1, 3, &none) && q.runs_low("PL1", 1, 4, &none));
        assert!(q.runs_low("PL1", 1, 3, &hidden(&["c"])), "a hidden song won't play");
        q.advance();
        assert!(q.runs_low("PL1", 1, 3, &none));
        assert!(!q.runs_low("PL1", 2, 3, &none) && !q.runs_low("PL2", 1, 3, &none), "another list's or load's");
        // The last page is in.
        q.fill_from("PL1", 1, Vec::<Track>::new(), false, true);
        assert!(!q.runs_low("PL1", 1, 3, &none));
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
    fn album_shuffle_keeps_started_tracks_out_of_the_upcoming_queue() {
        let songs = numbered(20);
        let tracks: Vec<&str> = songs.iter().map(String::as_str).collect();
        let mut q = queue(&tracks, 2, Repeat::Off);
        q.expect_playback(1);
        assert!(q.advance());
        q.expect_playback(2);
        // The confirmation for a quickly skipped song can arrive after Next.
        q.confirm_playback(1);
        q.confirm_playback(2);
        assert!(q.advance());
        q.expect_playback(3);
        q.confirm_playback(3);

        q.toggle_shuffle_with_history(true);

        assert_eq!(q.current().unwrap().id, "4");
        assert_eq!(&ids(&q)[..=2], ["2", "3", "4"]);
        let mut upcoming = ids(&q).split_off(3);
        upcoming.sort_unstable_by_key(|id| id.parse::<usize>().unwrap());
        assert_eq!(upcoming, [&tracks[..2], &tracks[5..]].concat());
        assert_eq!(upcoming.len(), 17);

        q.toggle_shuffle_with_history(true);
        assert_eq!(ids(&q), tracks);
        assert_eq!(q.current().unwrap().id, "4");
    }

    #[test]
    fn album_shuffle_does_not_count_loading_or_a_previous_queue() {
        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        q.expect_playback(1);
        q.confirm_playback(1);
        assert!(q.replace(vec![track("a"), track("b"), track("c")], 0, None));
        q.expect_playback(2);
        assert!(q.advance());
        q.expect_playback(3);
        q.confirm_playback(3);

        q.toggle_shuffle_with_history(true);

        assert_eq!(q.index, Some(0));
        assert_eq!(q.current().unwrap().id, "b");
        assert!(ids(&q)[1..].contains(&"a"));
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
    fn songs_that_joined_still_arent_the_lists_after_a_restart() {
        let mut q = queue(&["a", "b"], 1, Repeat::Off);
        q.enqueue(track("added"));
        q.add_radio("b", vec![track("radio")]);
        let (saved, i) = q.saved().unwrap();
        let joined = q.saved_joined();
        assert_eq!(joined, ["added", "radio"]);

        let mut back = Queue::new(Repeat::Off);
        back.adopt(saved, i, None);
        back.restore_joined(joined);
        // Nothing has joined since, which is what Aeri Link goes by.
        assert!(!back.has_added());
        for (i, elsewhere) in [false, false, true, true].into_iter().enumerate() {
            back.index = Some(i);
            assert_eq!(back.plays_elsewhere(), elsewhere, "{}", back.entries[i].track.id);
        }
        // They're saved again with the next restart, and a new song counts as added.
        assert_eq!(back.saved_joined(), ["added", "radio"]);
        back.enqueue(track("new"));
        assert!(back.has_added());
        // A new queue forgets them.
        back.replace(vec![track("radio")], 0, None);
        assert!(!back.plays_elsewhere() && back.saved_joined().is_empty());
    }

    #[test]
    fn a_song_removed_after_a_restart_and_added_again_counts_as_added() {
        type Add = fn(&mut Queue);
        let ways: [(&str, Add); 4] = [
            ("one", |q| {
                q.enqueue(track("b"));
            }),
            ("many", |q| {
                q.add_many_up_next(vec![track("b").into()]);
            }),
            ("radio", |q| {
                q.add_radio("a", vec![track("b")]);
            }),
            ("smart shuffle", |q| q.mix_in_every(vec![track("b")], 1)),
        ];
        for (way, add) in ways {
            let mut q = Queue::new(Repeat::Off);
            let order = Some(["a", "c", "d", "b"].map(str::to_owned).into());
            q.adopt(["a", "c", "d", "b"].map(track).into(), 0, order);
            q.restore_joined(vec!["b".into()]);
            q.remove(3);
            assert!(!q.has_added(), "{way}: only removed");
            add(&mut q);
            assert!(q.entries.iter().any(|e| e.track.id == "b"), "{way}");
            assert!(q.has_added(), "{way}");
        }
    }

    fn hidden(ids: &[&str]) -> crate::ui::hidden::Hidden {
        crate::ui::hidden::Hidden { songs: ids.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn only_hidden_songs_to_come_is_the_end() {
        let q = queue(&["a", "b", "c"], 0, Repeat::Off);
        assert!(!q.at_end_past(&hidden(&["b"])) && !q.at_end_past(&hidden(&[])));
        assert!(q.at_end_past(&hidden(&["b", "c"])));
        assert!(queue(&["a", "b"], 1, Repeat::Off).at_end_past(&hidden(&[])));
        assert!(!Queue::new(Repeat::Off).at_end_past(&hidden(&[])));
    }

    #[test]
    fn next_and_previous_step_past_hidden_songs() {
        let mut q = queue(&["a", "b", "c", "d"], 0, Repeat::Off);
        let h = hidden(&["b", "c"]);
        assert!(q.advance_past(&h));
        assert_eq!(q.index, Some(3));
        assert!(q.back_past(&h));
        assert_eq!(q.index, Some(0));
    }

    #[test]
    fn with_only_hidden_songs_left_the_queue_stays_on_the_song_playing() {
        let mut q = queue(&["a", "b", "c"], 0, Repeat::Off);
        assert!(!q.advance_past(&hidden(&["b", "c"])));
        assert_eq!(q.index, Some(0));
        q.index = Some(2);
        assert!(!q.back_past(&hidden(&["a", "b"])));
        assert_eq!(q.index, Some(2));
        // Repeat All comes round to the song playing, and with every song hidden it stops.
        let mut q = queue(&["a", "b", "c"], 0, Repeat::All);
        assert!(q.advance_past(&hidden(&["b", "c"])));
        assert_eq!(q.index, Some(0));
        assert!(!q.advance_past(&hidden(&["a", "b", "c"])));
        assert_eq!(q.index, Some(0));
    }

    #[test]
    fn an_explicit_song_left_to_finish_stays_when_only_hidden_songs_follow() {
        for repeat in [Repeat::Off, Repeat::All] {
            let mut q = queue(&["a", "b", "c", "d"], 1, repeat);
            q.entries[1].track.explicit = true;
            q.hide_explicit = true;
            q.sel.rows = [2].into();
            assert!(!q.advance_past(&hidden(&["a", "c", "d"])));
            assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "d"], Some(1)));
            assert_eq!(q.current().map(|t| t.id.as_str()), Some("b"));
            assert_eq!(q.sel.rows, [2].into());
            assert!(!q.back_past(&hidden(&["a", "c", "d"])));
            assert_eq!((ids(&q), q.index), (vec!["a", "b", "c", "d"], Some(1)));
            // With a song to go to, it goes as it always did.
            assert!(q.advance_past(&hidden(&["c"])));
            assert_eq!((ids(&q), q.current().map(|t| t.id.as_str())), (vec!["a", "c", "d"], Some("d")));
        }
    }

    #[test]
    fn a_hidden_artists_songs_play_from_their_own_list_but_not_ones_added_after() {
        let mut h = crate::ui::hidden::Hidden::default();
        h.set_artist(&["UC1".into()], "Artist", true);
        let by = |id: &str| Track { id: id.into(), artists: vec![crate::model::Link { name: "Artist".into(), id: Some("UC1".into()) }], ..Default::default() };
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![by("a"), by("b"), by("c")], 0, None));
        assert!(q.at_end_past(&h) && !q.advance_past(&h));
        q.hidden_asked = true;
        assert!(!q.at_end_past(&h));
        assert_eq!(q.gapless_next(false, &h).map(|t| t.id.as_str()), Some("b"));
        assert!(q.advance_past(&h));
        assert_eq!(q.index, Some(1));
        // One of them hidden by itself is still skipped.
        h.set_song(&by("c"), true);
        assert!(!q.advance_past(&h));
        h.unhide_song("c");
        q.enqueue(by("d"));
        assert!(q.advance_past(&h) && !q.advance_past(&h));
        assert_eq!(q.index, Some(2));
        // Another queue starts over.
        assert!(q.replace(vec![by("a"), by("b")], 0, None));
        assert!(!q.advance_past(&h));
    }

    #[test]
    fn repeat_one_doesnt_replay_a_hidden_song() {
        let q = queue(&["a", "b"], 0, Repeat::One);
        assert!(q.repeats_one(&hidden(&[])));
        assert!(q.repeats_one(&hidden(&["b"])));
        assert!(!q.repeats_one(&hidden(&["a"])));
    }

    #[test]
    fn gapless_doesnt_stage_a_hidden_song() {
        let q = queue(&["a", "b", "c"], 0, Repeat::Off);
        assert_eq!(q.gapless_next(false, &hidden(&[])).map(|t| t.id.as_str()), Some("b"));
        // The song's end skips it instead, onto what plays.
        assert!(q.gapless_next(false, &hidden(&["b"])).is_none());
        let q = queue(&["a", "b"], 1, Repeat::All);
        assert_eq!(q.gapless_next(false, &hidden(&[])).map(|t| t.id.as_str()), Some("a"));
        assert!(q.gapless_next(false, &hidden(&["a"])).is_none());
    }

    #[test]
    fn a_queue_back_from_elsewhere_keeps_what_was_added() {
        let mut q = queue(&["now", "p1", "p2"], 0, Repeat::Off);
        q.enqueue_up_next(track("a"));
        q.enqueue_up_next(track("b"));
        assert_eq!(q.added_to_come(), ["a", "b"]);
        let mut back = queue(&["now", "a", "b", "p1"], 0, Repeat::Off);
        back.mark_added(&q.added_to_come());
        back.enqueue_up_next(track("c"));
        assert_eq!(ids(&back), vec!["now", "a", "b", "c", "p1"]);
    }

    #[test]
    fn songs_added_on_the_other_device_stay_ahead_of_the_next_add() {
        let mut q = queue(&["now", "theirs", "a", "b", "p1", "a"], 0, Repeat::Off);
        q.mark_added(&["a".to_owned(), "b".to_owned()]);
        assert_eq!(q.added_to_come(), ["theirs", "a", "b"]);
        q.enqueue_up_next(track("c"));
        assert_eq!(ids(&q), vec!["now", "theirs", "a", "b", "c", "p1", "a"]);
    }

    #[test]
    fn a_copy_far_down_isnt_a_block_of_added_songs() {
        let at = |others: usize| added_block(std::iter::repeat_n("p", others).chain(["a"]), &["a"]);
        assert_eq!(at(20), (vec![true], 21));
        assert_eq!(at(21), (vec![false], 0));
    }

    #[test]
    fn enqueue_up_next_inserts_in_fifo_order_ahead_of_remaining_tracks() {
        let mut q = queue(&["now", "p1", "p2"], 0, Repeat::Off);
        assert!(!q.enqueue_up_next(track("a")));
        assert!(!q.enqueue_up_next(track("b")));
        assert_eq!(ids(&q), vec!["now", "a", "b", "p1", "p2"]);

        // Play next goes immediately after the current track; subsequent up-next additions follow the block.
        assert!(!q.play_next(track("c")));
        assert!(!q.enqueue_up_next(track("d")));
        assert_eq!(ids(&q), vec!["now", "c", "a", "b", "d", "p1", "p2"]);

        // Advancing into the queued block keeps appending before the remaining playlist tracks.
        q.index = Some(1);
        assert!(!q.enqueue_up_next(track("e")));
        assert_eq!(ids(&q), vec!["now", "c", "a", "b", "d", "e", "p1", "p2"]);
    }

    #[test]
    fn add_many_up_next_preserves_order_and_starts_an_empty_queue() {
        let mut empty = Queue::new(Repeat::Off);
        assert!(empty.add_many_up_next(vec![track("a").into(), track("b").into()]));
        assert_eq!((ids(&empty), empty.index), (vec!["a", "b"], Some(0)));

        let mut q = queue(&["now", "p1"], 0, Repeat::Off);
        assert!(!q.add_many_up_next(vec![track("x").into(), track("y").into()]));
        assert_eq!(ids(&q), vec!["now", "x", "y", "p1"]);
    }

    #[test]
    fn queued_to_come_preserves_user_queued_songs_across_replace() {
        let mut q = queue(&["a1", "a2", "a3"], 0, Repeat::Off);
        q.play_next(track("q1"));
        q.enqueue_up_next(track("q2"));
        q.enqueue(track("q3"));
        // Dragged-in song after index is also marked queued and kept.
        q.insert_at(2, track("q_drag"));
        // Already-played queued track before index is not carried over.
        q.insert_at(0, track("old_q"));
        assert_eq!(q.index, Some(1));

        let kept = q.queued_to_come();
        let kept_ids: Vec<&str> = kept.iter().map(|e| e.track.id.as_str()).collect();
        assert_eq!(kept_ids, vec!["q1", "q_drag", "q2", "q3"]);

        // Restart round-trip keeps `queued` flags intact.
        let (saved_tracks, saved_idx) = q.saved().unwrap();
        let saved_q = q.saved_queued();
        let mut restored = Queue::new(Repeat::Off);
        restored.adopt(saved_tracks, saved_idx, None);
        restored.restore_queued(saved_q);
        let restored_ids: Vec<String> = restored.queued_to_come().into_iter().map(|e| e.track.id).collect();
        assert_eq!(restored_ids, vec!["q1", "q_drag", "q2", "q3"]);

        // Clicking a song that is also queued (`q1`) shouldn't play it twice once filtered.
        assert!(q.replace(vec![track("q1"), track("b2"), track("b3")], 0, None));
        let mut to_requeue = kept;
        let cur = q.current().unwrap().id.clone();
        to_requeue.retain(|e| e.track.id != cur);
        q.add_many(to_requeue, true);
        assert_eq!(ids(&q), vec!["q1", "q_drag", "q2", "q3", "b2", "b3"]);
        assert_eq!(q.index, Some(0));
        // Still marked queued so a second playlist switch keeps them too.
        let kept_again: Vec<String> = q.queued_to_come().into_iter().map(|e| e.track.id).collect();
        assert_eq!(kept_again, vec!["q_drag", "q2", "q3"]);
    }

    #[test]
    fn fill_from_while_shuffled_keeps_queued_songs_in_place() {
        let mut q = Queue::new(Repeat::Off);
        let page1: Vec<Track> = ["p1", "p2", "p3", "p4"].map(track).into();
        q.replace_shuffled(page1, Some(QueueFill { id: "PL1".into(), load: 1, ran_out: false }));
        // Requeue kept songs right after current, plus one queued at the end.
        q.add_many(vec![track("q1").into(), track("q2").into(), track("q3").into()], true);
        q.enqueue(track("q_end"));
        let end_pos = q.entries.iter().position(|e| e.track.id == "q_end").unwrap();

        let page2: Vec<Track> = (5..=20).map(|n| track(&format!("p{n}"))).collect();
        assert!(q.fill_from("PL1", 1, page2, false, true).is_some());

        // Leading kept queued songs stay right after current in their exact order.
        let after_cur: Vec<&str> = q.entries[1..=3].iter().map(|e| e.track.id.as_str()).collect();
        assert_eq!(after_cur, vec!["q1", "q2", "q3"]);
        assert!(q.entries[1..=3].iter().all(|e| e.queued));
        // End-queued song also stays fixed in place and remains marked queued.
        assert_eq!(q.entries[end_pos].track.id, "q_end");
        assert!(q.entries[end_pos].queued);
    }

    #[test]
    fn restore_queued_keeps_end_queued_after_adopt_and_mark_added() {
        let mut q = queue(&["cur", "p1", "p2", "p3"], 0, Repeat::Off);
        q.play_next(track("q_next"));
        q.enqueue(track("q_end"));
        let added = q.added_to_come();
        let queued: Vec<String> = q.queued_to_come().into_iter().map(|e| e.track.id).collect();
        let tracks: Vec<Track> = q.entries.iter().map(|e| e.track.clone()).collect();

        // Simulate take_over rebuilding the queue via adopt, followed by mark_added + restore_queued.
        let mut taken = Queue::new(Repeat::Off);
        taken.adopt(tracks, 0, None);
        taken.mark_added(&added);
        taken.restore_queued(queued);
        let kept: Vec<String> = taken.queued_to_come().into_iter().map(|e| e.track.id).collect();
        assert_eq!(kept, vec!["q_next", "q_end"]);
    }

    #[test]
    fn reshuffle_keeps_queued_jam_and_smart_shuffle_slots_in_place() {
        let mut q = queue(&["now", "p1", "p2", "p3", "p4", "p5"], 0, Repeat::Off);
        q.toggle_shuffle();
        // Put a Smart shuffle song at index 2, a jam song at index 4, and a queued song at the end.
        let smart_t = track("smart");
        q.mixed.insert(smart_t.id.clone());
        q.entries.insert(2, smart_t.into());
        let jam_e = Entry::new(track("jam"), Some(JamEntry::new("guest".into(), Some("Sam".into()))));
        q.entries.insert(4, jam_e);
        let mut queued_e: Entry = track("queued_end").into();
        queued_e.queued = true;
        q.entries.push(queued_e);

        let end_idx = q.entries.len() - 1;
        q.reshuffle();

        assert_eq!(q.entries[0].track.id, "now");
        assert_eq!(q.entries[2].track.id, "smart");
        assert_eq!(q.entries[4].track.id, "jam");
        assert_eq!(q.entries[end_idx].track.id, "queued_end");
    }

    #[test]
    fn clear_live_removes_stale_badges_for_matching_id() {
        let mut q = queue(&["live1", "other", "live1"], 0, Repeat::Off);
        q.entries[0].track.live = Some(crate::model::LiveKind::Live);
        q.entries[1].track.live = Some(crate::model::LiveKind::Station);
        q.entries[2].track.live = Some(crate::model::LiveKind::Live);
        assert!(q.clear_live("live1"));
        assert!(!q.clear_live("live1"));
        assert_eq!(q.entries[0].track.live, None);
        assert_eq!(q.entries[1].track.live, Some(crate::model::LiveKind::Station));
        assert_eq!(q.entries[2].track.live, None);
    }

    #[test]
    fn unshuffle_keeps_duplicate_tracks_with_their_own_playlist_sources() {
        use std::sync::Arc;
        use super::{PlaylistSource, restored};

        let copy = |name: &str| {
            Entry::from(track("same")).with_playlist(Some(Arc::new(PlaylistSource {
                id: format!("PL{name}"),
                title: name.into(),
            })))
        };
        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![Entry::from(track("now")), copy("First"), Entry::from(track("mid")), copy("Second")], 0, None));

        q.toggle_shuffle();
        // Force the two copies into reversed order, plus add a third copy while shuffled.
        let p1 = q.entries.iter().position(|e| e.playlist.as_deref().is_some_and(|p| p.title == "First")).unwrap();
        let p2 = q.entries.iter().position(|e| e.playlist.as_deref().is_some_and(|p| p.title == "Second")).unwrap();
        if p1 < p2 {
            q.entries.swap(p1, p2);
        }
        q.play_next(copy("Added"));
        q.reshuffle();

        // Save/restore while shuffled also preserves every copy's identity.
        let (saved_tracks, saved_idx) = q.saved().unwrap();
        let mut restored_q = Queue::new(Repeat::Off);
        restored_q.adopt(
            restored(saved_tracks, &q.saved_radio(), q.saved_playlists(), &q.saved_unshuffled_rows()),
            saved_idx,
            q.saved_order(),
        );

        fn describe(q: &Queue) -> Vec<(&str, Option<&str>)> {
            q.entries.iter().map(|e| (e.track.id.as_str(), e.playlist.as_deref().map(|p| p.title.as_str()))).collect()
        }
        let expected = vec![
            ("now", None),
            ("same", Some("Added")),
            ("same", Some("First")),
            ("mid", None),
            ("same", Some("Second")),
        ];
        q.toggle_shuffle();
        assert_eq!(describe(&q), expected);
        restored_q.toggle_shuffle();
        assert_eq!(describe(&restored_q), expected);
    }
}