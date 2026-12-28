//! What Aeri Link keeps the same on this computer and a paired phone, and when each of it
//! last changed.
//!
//! Nothing else in the app notes when the equalizer was changed or a song hidden. So this keeps
//! a hash and a time for every item, and looks at them all now and then: one whose hash is
//! new or different changed since the last look. The hashes are only ever compared with this
//! app's own, so a phone needn't write a value the same way.
//!
//! No values are in it, and it knows nothing of the network. It's kept in `link.json`, but
//! for the sources: their ids are hashes of addresses, which may hold a token short enough to
//! guess from one. That part is kept in the credential store, as the list itself is.
//!
//! What it says is here has to be on the disk before it is: if the app ended in between, what
//! a phone sent last would look deleted at the next start, and go from the phone too. Sources
//! are saved as they come. The rest is in the settings (`app.ron`), so `link.json`
//! waits for those (`hold`, `settle`). Both hold the same number, too: settings that weren't
//! saved together with it say nothing of what was deleted (`settings_had`).
//!
//! A first meeting puts both sides together, and what was changed or deleted before it has no
//! say there (`Mark::counts`). What's before it goes by this computer's own clock alone.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;

const FILE: &str = "link.json";
const VAULT: &str = "link-sources";
/// The app's settings, and what the number is called in them.
const SETTINGS: &str = "app.ron";
pub const STAMP: &str = "link_stamp";
/// The number in settings that were imported, which no `link.json` gets to.
pub const IMPORTED: u64 = u64::MAX;
/// How long after they were saved the settings are looked for on the disk: twice as long each
/// time, up to this.
const LOOK_AGAIN: Duration = Duration::from_millis(20);
const LOOK_RARELY: Duration = Duration::from_secs(30);
/// How long it's remembered that something was deleted, for a phone that was away.
const DELETED_FOR: u64 = 180 * 24 * 60 * 60 * 1000;
/// A clock this far ahead of ours is wrong: what it says changed then changed now.
const AHEAD: u64 = 10 * 60 * 1000;
/// The most items of one kind that are kept, whatever a phone sends.
pub const MAX_ITEMS: usize = 20_000;
/// The most plays that are kept: a year or more of listening is more than [MAX_ITEMS] of
/// anything else.
pub const MAX_PLAYS: usize = 100_000;

/// The kinds of things kept the same, by the names a phone calls them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The equalizer and the loudness setting.
    Sound,
    /// Songs and artists hidden from their menus.
    Hidden,
    /// The user's own audio sources. Only with a phone it's switched on for.
    Sources,
    /// The plays of the listening history, each once. Nothing deleted on one side goes from the
    /// other: what was played on it stays there, and clearing it only clears it there.
    Plays,
    /// How songs play and what lists show. Only with a phone that has it switched on for this computer.
    Settings,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Sound, Kind::Hidden, Kind::Sources, Kind::Plays, Kind::Settings];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Sound => "sound",
            Kind::Hidden => "hidden",
            Kind::Sources => "sources",
            Kind::Plays => "plays",
            Kind::Settings => "settings",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Whether something deleted on one device goes from the other too.
    pub fn deletes(self) -> bool {
        matches!(self, Kind::Hidden | Kind::Sources)
    }

    /// The most items of this kind that are kept.
    pub fn limit(self) -> usize {
        match self {
            Kind::Plays => MAX_PLAYS,
            _ => MAX_ITEMS,
        }
    }
}

/// When something changed (ms since 1970): as it's told, which may be by a phone's clock, and
/// by this computer's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct When {
    pub at: u64,
    own: u64,
    /// Not what a phone said: it's to hear of it too.
    pub anew: bool,
}

impl When {
    /// As a phone tells it, whose clock is `ahead` of this computer's.
    pub fn told(at: u64, ahead: i64, now: u64) -> Self {
        Self { at, own: at.saturating_add_signed(ahead.saturating_neg()).min(now), anew: false }
    }

    /// `now`, in place of `was`.
    fn now(was: Option<&Mark>, now: u64) -> Self {
        Self { at: after(was, now), own: now, anew: true }
    }
}

impl From<u64> for When {
    fn from(at: u64) -> Self {
        Self { at, own: at, anew: false }
    }
}

/// One item: the hash of its value, and when it last changed (ms since 1970). 0 is "before
/// this was kept", which any change since comes after.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    h: String,
    at: u64,
    /// When that was by this computer's own clock. `None`: the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    own: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    del: bool,
    /// It isn't here as it was no use here, not as anyone deleted it: never told, so another
    /// phone doesn't take it for a deletion.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unfit: bool,
}

impl Mark {
    fn of(h: &str, when: impl Into<When>) -> Self {
        let When { at, own, .. } = when.into();
        Self { h: h.to_owned(), at, own: (at > 0 && own != at).then_some(own), ..Self::default() }
    }

    fn deleted(when: impl Into<When>) -> Self {
        Self { del: true, ..Self::of("", when) }
    }

    /// What this counts as to a phone that `kind` is kept the same with since `since`: a value
    /// from before that has no time (0), and a deletion was none (`None`). A kind that keeps
    /// its deletions to itself goes by them all the same.
    fn counts(&self, kind: Kind, since: u64) -> Option<u64> {
        if self.unfit || self.own.unwrap_or(self.at) >= since {
            return Some(self.at);
        }
        match self.del {
            false => Some(0),
            true => (!kind.deletes()).then_some(self.at),
        }
    }

    /// Deleted, and a phone is told so. (Never at 0, which reads as something that's here.)
    fn told_deleted(&self, kind: Kind) -> bool {
        self.del && !self.unfit && self.at > 0 && kind.deletes()
    }
}

pub type Marks = BTreeMap<String, Mark>;

/// When something that was as `was` says changed, if that's `now`. What it takes the place of
/// may have a later time: from a phone whose clock is a little ahead, or from before this
/// computer's was set back. With the plain time, the older value would win and come back. One
/// further ahead is only known here, from when this computer's clock was wrong: a phone took
/// it as changed when it heard of it. The plain time is after that, and before what changes
/// there next.
fn after(was: Option<&Mark>, now: u64) -> u64 {
    match was {
        Some(m) if m.at <= now + AHEAD => now.max(m.at + 1),
        _ => now,
    }
}

/// How the settings stand to `link.json`, when the two weren't saved together.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Settings {
    /// They're from before it: lost, or copied back.
    Older,
    /// The app ended before it was saved.
    Newer,
    Imported,
}

/// The hash a value is known by.
pub fn hash(value: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(value.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// When the sources changed, as `Ledger::save` left it. `None`: they were never looked at, or
/// it can't be read. For a thread of its own: the system may ask first whether the app may.
pub fn saved_sources(data_dir: &Path) -> Option<Marks> {
    super::saves::done(Duration::MAX);
    serde_json::from_slice(&crate::vault::get(VAULT, data_dir)?).ok()
}

/// The sources that are about to be saved don't take the place of the ones that were: what was
/// noted of those goes, or they'd count as removed. It's written over, not deleted: where the
/// credential store refuses that too, it goes to a file, which is read before the store.
pub fn drop_saved_sources(data_dir: &Path) -> anyhow::Result<()> {
    // Without `link.json` there was never a phone to note them for.
    if !data_dir.join(FILE).exists() {
        return Ok(());
    }
    crate::vault::set(VAULT, data_dir, b"null")
}

/// Whether `saved`, a settings file, is whole and holds the number `stamp`.
fn stamped(saved: &str, stamp: u64) -> bool {
    // A line break in a value is written as `\n`, so only the end of it all looks like this.
    saved.trim_end().ends_with("\n}") && saved.contains(&format!("\"{STAMP}\": \"{stamp}\""))
}

/// Write `link.json`; whether it could be.
fn write(data_dir: &Path, file: &str) -> bool {
    crate::cache::write_atomic(&data_dir.join(FILE), file.as_bytes()).inspect_err(|e| log::warn!("link: {FILE} not saved: {e}")).is_ok()
}

/// `link.json` as it's to be written once the settings with its number are on the disk.
struct Held {
    file: String,
    look: Instant,
    pause: Duration,
}

#[derive(Default)]
pub struct Ledger {
    /// This computer's id, made once: what a phone knows it by.
    pub id: String,
    /// A kind that isn't here was never looked at.
    kinds: BTreeMap<Kind, Marks>,
    /// Changed since they were saved: `link.json`, and the sources' part.
    unsaved: bool,
    unsaved_sources: bool,
    /// The number of the last `link.json`: one more each time.
    stamp: u64,
    held: Option<Held>,
    /// The kinds of which the settings that were read say something else than this, until the
    /// next look, how that comes, and the number in them.
    apart: Vec<Kind>,
    how: Option<Settings>,
    had: u64,
}

impl Ledger {
    /// The saved one, all but the sources' part (`put_sources`). A missing or damaged file
    /// starts a new one, under a new id.
    pub fn load(data_dir: &Path) -> Self {
        let mut ledger = Self::default();
        if let Ok(bytes) = std::fs::read(data_dir.join(FILE))
            && let Ok(Value::Object(mut saved)) = serde_json::from_slice(&bytes)
        {
            if let Some(Value::String(id)) = saved.remove("id")
                && super::valid_id(&id)
            {
                ledger.id = id;
            }
            ledger.stamp = saved.get("stamp").and_then(Value::as_u64).unwrap_or_default();
            for kind in Kind::ALL.into_iter().filter(|k| *k != Kind::Sources) {
                if let Some(marks) = saved.remove(kind.key()).and_then(|v| serde_json::from_value(v).ok()) {
                    ledger.kinds.insert(kind, marks);
                }
            }
        }
        if ledger.id.is_empty() {
            ledger.id = format!("{:016x}", getrandom::u64().unwrap_or_else(|_| crate::unix_ms()));
            ledger.unsaved = true;
        }
        ledger
    }

    /// The sources' part, read once it's needed (`saved_sources`).
    pub fn put_sources(&mut self, saved: Option<Marks>) {
        if let Some(marks) = saved {
            self.kinds.entry(Kind::Sources).or_insert(marks);
        }
    }

    /// The settings were read, and hold the number `stamp`. With another one than this has, the
    /// two weren't saved together: what's missing in them was deleted by nobody, and a phone
    /// that has it is asked for it again. What differs was changed by nobody either if they're
    /// older. If they're newer it was, and someone who imported them meant all that's in them.
    pub fn settings_had(&mut self, stamp: u64) {
        let how = match stamp {
            IMPORTED => Settings::Imported,
            _ if stamp < self.stamp => Settings::Older,
            _ if stamp > self.stamp => Settings::Newer,
            _ => return,
        };
        self.apart = [Kind::Sound, Kind::Hidden, Kind::Settings].into_iter().filter(|k| self.kinds.contains_key(k)).collect();
        if !self.apart.is_empty() {
            log::warn!("link: the settings and what's kept of them don't belong together ({how:?}), so what's missing doesn't count as deleted");
        }
        self.how = Some(how);
        self.had = stamp;
        // The next one is later than both.
        if how == Settings::Newer {
            self.stamp = stamp;
        }
    }

    /// Whether `link.json` is to be saved, for which the settings must be first.
    pub fn unsaved(&self) -> bool {
        self.unsaved && self.apart.is_empty()
    }

    /// The settings are about to be saved: `link.json` as it is now waits for them. Returns the
    /// number they're to hold: the one they had, until this was compared with them.
    pub fn hold(&mut self) -> u64 {
        if !self.apart.is_empty() {
            return self.had;
        }
        if std::mem::take(&mut self.unsaved) {
            self.stamp += 1;
            self.held = Some(Held { file: self.file(), look: Instant::now(), pause: LOOK_AGAIN });
        }
        self.stamp
    }

    /// Write the `link.json` that waits, if the settings are on the disk by now. Returns how
    /// long until the next look, if they aren't.
    pub fn settle(&mut self, data_dir: &Path) -> Option<Duration> {
        let held = self.held.as_mut()?;
        let left = held.look.saturating_duration_since(Instant::now());
        if !left.is_zero() {
            return Some(left);
        }
        if std::fs::read_to_string(data_dir.join(SETTINGS)).is_ok_and(|saved| stamped(&saved, self.stamp)) && write(data_dir, &held.file) {
            self.held = None;
            return None;
        }
        let pause = held.pause;
        held.look = Instant::now() + pause;
        held.pause = (pause * 2).min(LOOK_RARELY);
        Some(pause)
    }

    fn file(&self) -> String {
        let mut file = serde_json::Map::new();
        file.insert("v".into(), 1.into());
        file.insert("id".into(), self.id.as_str().into());
        file.insert("stamp".into(), self.stamp.into());
        for (kind, marks) in self.kinds.iter().filter(|(k, _)| **k != Kind::Sources) {
            file.insert(kind.key().into(), serde_json::to_value(marks).unwrap_or_default());
        }
        Value::Object(file).to_string()
    }

    /// Save it at once, as it has nothing to say of the settings that isn't on the disk: it's
    /// just read, or empty.
    pub fn save(&mut self, data_dir: &Path) {
        if self.unsaved {
            self.held = None;
            self.unsaved = !write(data_dir, &self.file());
        }
        self.save_sources(data_dir);
    }

    /// Save the sources' part. The list itself always is by then.
    pub fn save_sources(&mut self, data_dir: &Path) {
        if std::mem::take(&mut self.unsaved_sources)
            && let Some(marks) = self.kinds.get(&Kind::Sources)
            && let Ok(marks) = serde_json::to_vec(marks)
        {
            let dir = data_dir.to_owned();
            super::saves::later(move || {
                if let Err(e) = crate::vault::set(VAULT, &dir, &marks) {
                    log::warn!("link: the sources' times not saved: {e:#}");
                }
            });
        }
    }

    /// No phone is left, so when things changed is of no use: the next one starts from what
    /// there is by then. This computer stays the same one, under its id.
    pub fn forget(&mut self, data_dir: &Path) {
        self.forget_sources(data_dir);
        self.kinds.clear();
        self.apart.clear();
        self.unsaved = true;
        self.save(data_dir);
    }

    /// The same for the sources alone.
    pub fn forget_sources(&mut self, data_dir: &Path) {
        self.kinds.remove(&Kind::Sources);
        self.unsaved_sources = false;
        let dir = data_dir.to_owned();
        super::saves::later(move || crate::vault::delete(VAULT, &dir));
    }

    /// The same for the listening history alone, which is kept in `link.json` with the rest.
    pub fn forget_plays(&mut self, data_dir: &Path) {
        self.kinds.remove(&Kind::Plays);
        self.unsaved = true;
        self.save(data_dir);
    }

    /// Whether there were any sources here at the last look.
    pub fn has_sources(&self) -> bool {
        self.kinds.get(&Kind::Sources).is_some_and(|marks| marks.iter().any(|(id, m)| !m.del && id != super::ORDER))
    }

    fn changed(&mut self, kind: Kind) {
        match kind {
            Kind::Sources => self.unsaved_sources = true,
            _ => self.unsaved = true,
        }
    }

    /// Look at every item of `kind` there is now, by id with its hash: what changed since the
    /// last look, or went, did so `now` (when it was noticed). The first look only takes stock.
    /// Returns the ids to tell a phone about.
    pub fn walk(&mut self, kind: Kind, items: &BTreeMap<String, String>, now: u64) -> Vec<String> {
        let Some(marks) = self.kinds.get_mut(&kind) else {
            let marks = items.iter().map(|(id, h)| (id.clone(), Mark::of(h, 0))).collect();
            self.kinds.insert(kind, marks);
            self.changed(kind);
            return Vec::new();
        };
        let apart = self.apart.iter().position(|k| *k == kind).map(|i| self.apart.swap_remove(i)).and(self.how);
        if apart.is_some() {
            // What's kept came from a phone or went to one: those still have it, and what's
            // missing is new here.
            marks.retain(|id, m| m.del || items.contains_key(id));
        }
        if apart == Some(Settings::Older) {
            // At 0, theirs is the later one.
            for (id, h) in items {
                if marks.get(id).is_none_or(|m| m.h != *h || m.del) {
                    marks.insert(id.clone(), Mark::of(h, 0));
                }
            }
            self.changed(kind);
            return Vec::new();
        }
        let mut tell = Vec::new();
        let mut touched = apart.is_some();
        for (id, h) in items {
            if apart != Some(Settings::Imported) && marks.get(id).is_some_and(|m| m.h == *h && !m.del) {
                continue;
            }
            marks.insert(id.clone(), Mark::of(h, When::now(marks.get(id), now)));
            tell.push(id.clone());
        }
        for (id, m) in marks.iter_mut().filter(|(id, m)| !m.del && !items.contains_key(*id)) {
            *m = Mark::deleted(When::now(Some(&*m), now));
            touched = true;
            if kind.deletes() {
                tell.push(id.clone());
            }
        }
        // One that isn't told about is kept for good: without it, it would come back from the
        // phone, which still has it, and something that's no use here would be asked for again
        // each time a phone connects.
        if kind.deletes() {
            let before = marks.len();
            marks.retain(|_, m| !m.del || m.unfit || now.saturating_sub(m.at) < DELETED_FOR);
            touched |= marks.len() != before;
        }
        if touched || !tell.is_empty() {
            self.changed(kind);
        }
        tell
    }

    /// The times a phone is told that `kind` is kept the same with since `since`, of all of it
    /// or only of `ids`: negative for what was deleted.
    pub fn times(&self, kind: Kind, ids: Option<&[String]>, since: u64) -> Vec<(String, i64)> {
        let Some(marks) = self.kinds.get(&kind) else { return Vec::new() };
        let told = |id: &String, m: &Mark| {
            let at = m.counts(kind, since)? as i64;
            match m.del {
                true => m.told_deleted(kind).then(|| (id.clone(), -at)),
                false => Some((id.clone(), at)),
            }
        };
        match ids {
            Some(ids) => ids.iter().filter_map(|id| told(id, marks.get(id)?)).collect(),
            None => marks.iter().filter_map(|(id, m)| told(id, m)).collect(),
        }
    }

    /// How many items of `kind` are held here (not deleted): the room there is for more. A
    /// deleted one doesn't take room, so a history that was cleared or trimmed must not keep
    /// what was played since from coming over. Counted by whoever asks for many items in a row,
    /// rather than once for each of them.
    pub fn held(&self, kind: Kind) -> usize {
        self.kinds.get(&kind).map_or(0, |m| m.values().filter(|m| !m.del).count())
    }

    /// Of what a phone has (`times`, as it told them), what to ask it for: what's later than
    /// ours, and what isn't here at all, or was deleted here before `since`. With neither ever
    /// changed (both at 0) nothing is asked for: the phone settles those, and tells.
    pub fn wanted(&self, kind: Kind, theirs: &BTreeMap<String, i64>, since: u64) -> Vec<String> {
        let marks = self.kinds.get(&kind);
        let mut room = kind.limit().saturating_sub(self.held(kind));
        theirs
            .iter()
            .filter(|(id, at)| {
                let deleted = **at < 0;
                if deleted && !kind.deletes() {
                    return false;
                }
                match marks.and_then(|m| m.get(*id)) {
                    Some(mine) => match mine.counts(kind, since) {
                        Some(ours) => at.unsigned_abs() > ours && !(deleted && mine.del),
                        None => !deleted,
                    },
                    // Nothing to delete. New here, as far as there's room.
                    None if deleted || room == 0 => false,
                    None => {
                        room -= 1;
                        true
                    }
                }
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// When an item a phone sent changed, if that's to be taken: it's later than ours, or
    /// isn't here and there's room for it with the `coming` ones that are taken along with it,
    /// `held` being how many are held here ([Ledger::held]), counted once for a whole message.
    /// Ours counts as it does to that phone (`since`). One from a clock that runs ahead changed
    /// now, and so did one that isn't later than what it takes the place of, which only didn't
    /// count there: whoever else knows of that hears that this came after it.
    #[allow(clippy::too_many_arguments)]
    pub fn accepts(&self, kind: Kind, id: &str, when: When, del: bool, now: u64, held: usize, coming: usize, since: u64) -> Option<When> {
        let when = if when.at > now + AHEAD { When { at: now, ..when } } else { when };
        if del && !kind.deletes() {
            return None;
        }
        match self.kinds.get(&kind).and_then(|m| m.get(id)) {
            Some(mine) => {
                let newer = mine.counts(kind, since).map_or(!del, |ours| when.at > ours);
                let when = if mine.at > 0 && mine.at >= when.at { When::now(Some(mine), now) } else { when };
                newer.then_some(when)
            }
            None => (!del && held + coming < kind.limit()).then_some(when),
        }
    }

    /// When `id` was deleted, for a phone that asks for it.
    pub fn deleted(&self, kind: Kind, id: &str, since: u64) -> Option<u64> {
        self.kinds.get(&kind)?.get(id).filter(|m| m.told_deleted(kind))?.counts(kind, since)
    }

    /// When `id`, which is here, last changed.
    pub fn at(&self, kind: Kind, id: &str, since: u64) -> Option<u64> {
        self.kinds.get(&kind)?.get(id).filter(|m| !m.del)?.counts(kind, since)
    }

    /// An item was taken from a phone, which changed it `at`: `hash` is of what's here now
    /// (`None`: nothing). Both say the same from here on, and it isn't taken for a change
    /// made here. One that was no use here is noted the same, with the hash of what stays, so
    /// it isn't asked for again and ours isn't sent back for it; `unfit` if nothing's here.
    pub fn taken(&mut self, kind: Kind, id: &str, hash: Option<&str>, when: impl Into<When>, unfit: bool) {
        let mark = match hash {
            Some(h) => Mark::of(h, when),
            None => Mark { unfit, ..Mark::deleted(when) },
        };
        self.kinds.entry(kind).or_default().insert(id.to_owned(), mark);
        self.changed(kind);
    }

    /// `id`'s value changed along with something that was taken: no change made here, so it
    /// keeps its time.
    pub fn follow(&mut self, kind: Kind, id: &str, hash: &str) {
        if let Some(m) = self.kinds.get_mut(&kind).and_then(|m| m.get_mut(id)).filter(|m| !m.del && m.h != hash) {
            hash.clone_into(&mut m.h);
            self.changed(kind);
        }
    }
}

#[cfg(test)]
mod together;

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 24 * 60 * 60 * 1000;
    const NOW: u64 = 1_766_500_000_000;

    fn items(list: &[(&str, &str)]) -> BTreeMap<String, String> {
        list.iter().map(|(id, v)| ((*id).to_owned(), hash(v))).collect()
    }

    fn times(list: &[(&str, i64)]) -> BTreeMap<String, i64> {
        list.iter().map(|(id, at)| ((*id).to_owned(), *at)).collect()
    }

    fn told(l: &Ledger, kind: Kind) -> BTreeMap<String, i64> {
        l.times(kind, None, 0).into_iter().collect()
    }

    fn accepts(l: &Ledger, kind: Kind, id: &str, at: u64, del: bool, now: u64, coming: usize) -> Option<u64> {
        l.accepts(kind, id, at.into(), del, now, l.held(kind), coming, 0).map(|when| when.at)
    }

    /// Everything `from` has that `to` wants, taken as it is.
    fn sync(from: &Ledger, to: &mut Ledger, kind: Kind, now: u64) -> Vec<String> {
        let ids = to.wanted(kind, &told(from, kind), 0);
        for id in &ids {
            let m = &from.kinds[&kind][id];
            let at = to.accepts(kind, id, m.at.into(), m.del, now, to.held(kind), 0, 0).expect("wanted, so taken");
            to.taken(kind, id, (!m.del).then_some(m.h.as_str()), at, false);
        }
        ids
    }

    #[test]
    fn a_hash_is_the_start_of_the_values_sha_256() {
        assert_eq!(hash("abc"), "ba7816bf8f01cfea");
    }

    #[test]
    fn the_first_look_takes_stock_and_later_ones_see_what_changed() {
        let mut l = Ledger::default();
        assert!(l.walk(Kind::Hidden, &items(&[("s:a", "A"), ("s:b", "B")]), NOW).is_empty());
        assert_eq!(told(&l, Kind::Hidden), times(&[("s:a", 0), ("s:b", 0)]));
        // Nothing changed, nothing to say or save.
        l.unsaved = false;
        assert!(l.walk(Kind::Hidden, &items(&[("s:a", "A"), ("s:b", "B")]), NOW + 1).is_empty());
        assert!(!l.unsaved);
        // One changed, one new, one gone.
        let mut changed = l.walk(Kind::Hidden, &items(&[("s:a", "A2"), ("s:c", "C")]), NOW + 2);
        changed.sort();
        assert_eq!(changed, ["s:a", "s:b", "s:c"]);
        let at = NOW as i64 + 2;
        assert_eq!(told(&l, Kind::Hidden), times(&[("s:a", at), ("s:b", -at), ("s:c", at)]));
        assert_eq!(l.times(Kind::Hidden, Some(&["s:b".into(), "s:x".into()]), 0), [("s:b".to_owned(), -at)]);
        // Back again.
        assert_eq!(l.walk(Kind::Hidden, &items(&[("s:a", "A2"), ("s:b", "B"), ("s:c", "C")]), NOW + 3), ["s:b"]);
        assert_eq!(told(&l, Kind::Hidden)["s:b"], NOW as i64 + 3);
    }

    #[test]
    fn a_kind_that_was_empty_at_first_sees_what_comes_later() {
        let mut l = Ledger::default();
        l.walk(Kind::Hidden, &items(&[]), NOW);
        assert_eq!(l.walk(Kind::Hidden, &items(&[("s:a", "A")]), NOW + 1), ["s:a"]);
        assert_eq!(told(&l, Kind::Hidden), times(&[("s:a", NOW as i64 + 1)]));
    }

    #[test]
    fn a_change_comes_after_what_it_changed_though_the_clock_went_back() {
        let mut l = Ledger::default();
        l.walk(Kind::Sound, &items(&[]), NOW);
        l.taken(Kind::Sound, "eq", Some(&hash("1")), NOW, false);
        assert_eq!(l.walk(Kind::Sound, &items(&[("eq", "0")]), NOW - AHEAD), ["eq"]);
        assert_eq!(told(&l, Kind::Sound)["eq"], NOW as i64 + 1);
        // One that's gone is no different.
        l.walk(Kind::Hidden, &items(&[]), NOW);
        l.taken(Kind::Hidden, "s:a", Some(&hash("A")), NOW, false);
        assert_eq!(l.walk(Kind::Hidden, &items(&[]), NOW - AHEAD), ["s:a"]);
        assert_eq!(told(&l, Kind::Hidden)["s:a"], -(NOW as i64 + 1));
    }

    #[test]
    fn a_change_counts_from_now_once_a_clock_far_ahead_is_put_right() {
        let mut l = Ledger::default();
        let ahead = NOW + AHEAD + 1;
        l.walk(Kind::Hidden, &items(&[]), ahead);
        l.walk(Kind::Hidden, &items(&[("s:a", "A"), ("s:b", "B"), ("s:c", "C")]), ahead);
        assert_eq!(told(&l, Kind::Hidden)["s:a"], ahead as i64);
        // The clock is right again: one changed, one gone, one as it was.
        let mut changed = l.walk(Kind::Hidden, &items(&[("s:a", "A2"), ("s:c", "C")]), NOW);
        changed.sort();
        assert_eq!(changed, ["s:a", "s:b"]);
        let now = NOW as i64;
        assert_eq!(told(&l, Kind::Hidden), times(&[("s:a", now), ("s:b", -now), ("s:c", ahead as i64)]));
        // So what a phone changes next wins, rather than waiting for that time to come.
        assert_eq!(l.wanted(Kind::Hidden, &times(&[("s:a", now + 1), ("s:b", now + 1)]), 0), ["s:a", "s:b"]);
        assert_eq!(accepts(&l, Kind::Hidden, "s:a", NOW + 1, false, NOW + 1, 0), Some(NOW + 1));
    }

    #[test]
    fn deletions_are_forgotten_in_time_where_they_are_told() {
        let mut l = Ledger::default();
        for kind in [Kind::Hidden, Kind::Sound] {
            l.walk(kind, &items(&[("x", "X")]), NOW);
            l.walk(kind, &items(&[]), NOW + 1);
            l.walk(kind, &items(&[]), NOW + 179 * DAY);
            assert_eq!(l.kinds[&kind].len(), 1);
            l.walk(kind, &items(&[]), NOW + 181 * DAY);
        }
        assert!(l.kinds[&Kind::Hidden].is_empty());
        // A removal that isn't told stays this computer's own: the phone's copy isn't
        // fetched, unless it changed since.
        assert!(told(&l, Kind::Sound).is_empty());
        assert!(l.wanted(Kind::Sound, &times(&[("x", 0)]), 0).is_empty());
        assert!(l.wanted(Kind::Sound, &times(&[("x", NOW as i64)]), 0).is_empty());
        assert_eq!(l.wanted(Kind::Sound, &times(&[("x", NOW as i64 + 2)]), 0), ["x"]);
    }

    #[test]
    fn the_later_time_wins_item_by_item() {
        let (mut here, mut phone) = (Ledger::default(), Ledger::default());
        here.walk(Kind::Hidden, &items(&[("s:a", "A"), ("s:b", "B"), ("s:here", "H")]), NOW);
        phone.walk(Kind::Hidden, &items(&[("s:a", "a"), ("s:b", "b"), ("s:phone", "P")]), NOW);
        // Before any change: each takes what it hasn't got, and leaves what both have.
        assert_eq!(sync(&phone, &mut here, Kind::Hidden, NOW), ["s:phone"]);
        assert_eq!(sync(&here, &mut phone, Kind::Hidden, NOW), ["s:here"]);
        assert_eq!(told(&here, Kind::Hidden).len(), 4);
        // Taking it wasn't a change made here.
        let now_here = items(&[("s:a", "A"), ("s:b", "B"), ("s:here", "H"), ("s:phone", "P")]);
        assert!(here.walk(Kind::Hidden, &now_here, NOW + 1).is_empty());
        // The phone changes one and deletes another; this computer changed that one before.
        here.walk(Kind::Hidden, &items(&[("s:a", "A"), ("s:b", "B2"), ("s:here", "H"), ("s:phone", "P")]), NOW + 5);
        phone.walk(Kind::Hidden, &items(&[("s:a", "a2"), ("s:here", "H"), ("s:phone", "P")]), NOW + 9);
        assert_eq!(sync(&phone, &mut here, Kind::Hidden, NOW + 10), ["s:a", "s:b"]);
        assert!(sync(&here, &mut phone, Kind::Hidden, NOW + 10).is_empty());
        assert_eq!(told(&here, Kind::Hidden), told(&phone, Kind::Hidden));
        assert_eq!(told(&here, Kind::Hidden)["s:b"], -(NOW as i64 + 9));
    }

    #[test]
    fn what_neither_changed_is_left_to_the_phone() {
        let mut l = Ledger::default();
        l.walk(Kind::Sound, &items(&[("eq", "1")]), NOW);
        assert!(l.wanted(Kind::Sound, &times(&[("eq", 0)]), 0).is_empty());
        assert_eq!(accepts(&l, Kind::Sound, "eq", 0, false, NOW, 0), None);
        // It settled on one, whichever it was, and stamped it.
        assert_eq!(l.wanted(Kind::Sound, &times(&[("eq", 5)]), 0), ["eq"]);
        assert_eq!(accepts(&l, Kind::Sound, "eq", 5, false, NOW, 0), Some(5));
    }

    #[test]
    fn a_deletion_is_only_taken_where_it_means_something() {
        let mut l = Ledger::default();
        l.walk(Kind::Hidden, &items(&[("s:a", "A")]), NOW);
        l.walk(Kind::Sound, &items(&[("eq", "1")]), NOW);
        // Nothing here to delete, or a kind that keeps its own.
        assert!(l.wanted(Kind::Hidden, &times(&[("s:x", -5)]), 0).is_empty());
        assert_eq!(accepts(&l, Kind::Hidden, "s:x", 5, true, NOW, 0), None);
        assert!(l.wanted(Kind::Sound, &times(&[("eq", -5)]), 0).is_empty());
        assert_eq!(accepts(&l, Kind::Sound, "eq", 5, true, NOW, 0), None);
        assert_eq!(l.wanted(Kind::Hidden, &times(&[("s:a", -5)]), 0), ["s:a"]);
        // Even i64's own lowest, which has no positive of its own.
        assert_eq!(l.wanted(Kind::Hidden, &times(&[("s:a", i64::MIN)]), 0), ["s:a"]);
    }

    #[test]
    fn something_unfit_isnt_told_as_deleted_nor_asked_for_again() {
        let mut l = Ledger::default();
        l.walk(Kind::Sources, &items(&[("order", "[]")]), NOW);
        l.taken(Kind::Sources, "0123456789abcdef", None, 7, true);
        l.taken(Kind::Sources, "fedcba9876543210", None, 7, false);
        assert!(l.wanted(Kind::Sources, &times(&[("0123456789abcdef", 7), ("fedcba9876543210", 7)]), 0).is_empty());
        assert_eq!(l.wanted(Kind::Sources, &times(&[("0123456789abcdef", 8)]), 0), ["0123456789abcdef"]);
        assert_eq!(told(&l, Kind::Sources), times(&[("fedcba9876543210", -7), ("order", 0)]));
        assert_eq!((l.deleted(Kind::Sources, "0123456789abcdef", 0), l.deleted(Kind::Sources, "fedcba9876543210", 0)), (None, Some(7)));
        assert_eq!((l.at(Kind::Sources, "fedcba9876543210", 0), l.at(Kind::Sources, "order", 0)), (None, Some(0)));
        // Added here by hand after all, it's a change like any other.
        assert_eq!(l.walk(Kind::Sources, &items(&[("order", "[]"), ("0123456789abcdef", "X")]), NOW + 1), ["0123456789abcdef"]);
    }

    #[test]
    fn something_unfit_stays_known_however_old_it_is() {
        const OLD: u64 = NOW - 200 * DAY;
        let dir = std::env::temp_dir().join(format!("ytm-aerilink-unfit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut l = Ledger::load(&dir);
        l.walk(Kind::Hidden, &items(&[]), NOW);
        // One from before the phone kept times, one from long ago, and one deleted back then.
        l.taken(Kind::Hidden, "s:first", None, 0, true);
        l.taken(Kind::Hidden, "s:old", None, OLD, true);
        l.taken(Kind::Hidden, "s:gone", None, OLD, false);
        // Looked at again and again, and after a restart.
        for day in 0..3 {
            assert!(l.walk(Kind::Hidden, &items(&[]), NOW + day * DAY).is_empty());
        }
        l.save(&dir);
        let mut l = Ledger::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(l.walk(Kind::Hidden, &items(&[]), NOW + 400 * DAY).is_empty());
        // The phone still has both as they were: not asked for, nor taken if they come.
        assert!(l.wanted(Kind::Hidden, &times(&[("s:first", 0), ("s:old", OLD as i64)]), 0).is_empty());
        assert_eq!(accepts(&l, Kind::Hidden, "s:first", 0, false, NOW, 0), None);
        assert_eq!(accepts(&l, Kind::Hidden, "s:old", OLD, false, NOW, 0), None);
        // No phone hears that they were deleted. The one that was is forgotten by now.
        assert!(told(&l, Kind::Hidden).is_empty());
        assert_eq!((l.deleted(Kind::Hidden, "s:first", 0), l.deleted(Kind::Hidden, "s:old", 0)), (None, None));
        assert_eq!(l.kinds[&Kind::Hidden].keys().collect::<Vec<_>>(), ["s:first", "s:old"]);
        // Changed on the phone since, it may be of use after all.
        assert_eq!(l.wanted(Kind::Hidden, &times(&[("s:first", 1), ("s:old", OLD as i64 + 1)]), 0), ["s:first", "s:old"]);
        assert_eq!(accepts(&l, Kind::Hidden, "s:first", 1, false, NOW, 0), Some(1));
        l.taken(Kind::Hidden, "s:first", Some(&hash("Song")), 1, false);
        assert_eq!(told(&l, Kind::Hidden), times(&[("s:first", 1)]));
        // And of the sources, where it's what an address with no source at it comes to.
        let mut l = Ledger::default();
        l.walk(Kind::Sources, &items(&[("order", "[]")]), NOW);
        l.taken(Kind::Sources, "0123456789abcdef", None, 0, true);
        l.walk(Kind::Sources, &items(&[("order", "[]")]), NOW + 1);
        assert!(l.wanted(Kind::Sources, &times(&[("0123456789abcdef", 0), ("order", 0)]), 0).is_empty());
    }

    #[test]
    fn with_no_phone_left_the_next_one_starts_anew() {
        let dir = std::env::temp_dir().join(format!("ytm-aerilink-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut l = Ledger::load(&dir);
        let id = l.id.clone();
        l.walk(Kind::Hidden, &items(&[("s:a", "A"), ("s:b", "B")]), NOW);
        l.walk(Kind::Hidden, &items(&[("s:a", "A2")]), NOW + 1);
        l.walk(Kind::Sources, &items(&[("0123456789abcdef", "Mine")]), NOW);
        l.save(&dir);
        assert!(saved_sources(&dir).is_some_and(|marks| marks.contains_key("0123456789abcdef")));
        l.forget(&dir);
        assert!(l.kinds.is_empty() && l.id == id);
        let mut l = Ledger::load(&dir);
        l.put_sources(saved_sources(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(l.kinds.is_empty() && l.id == id);
        // What was changed or deleted before is no news to the next one.
        assert!(l.walk(Kind::Hidden, &items(&[("s:a", "A2")]), NOW + 2).is_empty());
        assert_eq!(told(&l, Kind::Hidden), times(&[("s:a", 0)]));
    }

    #[test]
    fn sources_saved_over_ones_that_couldnt_be_read_remove_none_of_them() {
        let dir = std::env::temp_dir().join(format!("ytm-aerilink-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        drop_saved_sources(&dir).unwrap();
        assert!(crate::vault::get(VAULT, &dir).is_none(), "there was never a phone");
        std::fs::write(dir.join(FILE), "{}").unwrap();
        let at_start = |now: u64, ids: &[(&str, &str)]| {
            let mut l = Ledger::load(&dir);
            l.put_sources(saved_sources(&dir));
            l.walk(Kind::Sources, &items(ids), now);
            l.save_sources(&dir);
            super::super::saved(Duration::MAX);
            told(&l, Kind::Sources)
        };
        at_start(NOW, &[("a", "A"), ("b", "B")]);
        // The list can't be read. "c" is added by hand, with no phone there, and Aeri starts again.
        drop_saved_sources(&dir).unwrap();
        let lost = at_start(NOW + 1, &[("c", "C")]);
        // After that, what's gone was removed.
        let removed = at_start(NOW + 2, &[]);
        crate::vault::delete(VAULT, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(lost, times(&[("c", 0)]));
        assert_eq!(removed, times(&[("c", -((NOW + 2) as i64))]));
    }

    /// A settings file as eframe writes it.
    fn settings(stamp: u64) -> String {
        format!("{{\r\n    \"hidden_tracks\": \"[\\\"a\\\"]\",\r\n    \"{STAMP}\": \"{stamp}\",\r\n    \"volume\": \"0.5\",\r\n}}")
    }

    #[test]
    fn a_settings_file_counts_once_its_whole_and_has_the_number() {
        assert!(stamped(&settings(12), 12));
        assert!(!stamped(&settings(12), 1) && !stamped(&settings(12), 13));
        // Cut off, as it's written over: the number is there, but maybe not all of the rest.
        let whole = settings(12);
        for (i, _) in whole.char_indices() {
            assert!(!stamped(&whole[..i], 12), "{}", &whole[..i]);
        }
        // Another setting's text that reads like it.
        assert!(!stamped("{\n    \"a\": \"\\\"link_stamp\\\": \\\"12\\\"\",\n}", 12));
    }

    #[test]
    fn it_isnt_saved_before_the_settings_are() {
        let dir = std::env::temp_dir().join(format!("ytm-aerilink-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut l = Ledger::load(&dir);
        l.save(&dir);
        l.walk(Kind::Hidden, &items(&[]), NOW);
        l.taken(Kind::Hidden, "s:a", Some(&hash("A")), NOW, false);
        assert!(l.unsaved());
        let stamp = l.hold();
        assert!(!l.unsaved());
        // The settings on the disk are still the ones from before.
        std::fs::write(dir.join(SETTINGS), settings(stamp - 1)).unwrap();
        assert!(l.settle(&dir).is_some());
        assert!(Ledger::load(&dir).kinds.is_empty());
        std::fs::write(dir.join(SETTINGS), settings(stamp)).unwrap();
        while let Some(wait) = l.settle(&dir) {
            std::thread::sleep(wait);
        }
        let mut back = Ledger::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(back.kinds[&Kind::Hidden].keys().collect::<Vec<_>>(), ["s:a"]);
        // They match, so what's gone at the next start was deleted.
        back.settings_had(stamp);
        assert_eq!(back.walk(Kind::Hidden, &items(&[]), NOW + 1), ["s:a"]);
    }

    #[test]
    fn settings_older_than_it_delete_and_change_nothing() {
        let (mut here, mut phone) = (Ledger::default(), Ledger::default());
        let theirs = items(&[("s:a", "A"), ("s:b", "B")]);
        here.walk(Kind::Hidden, &items(&[("s:b", "B"), ("s:c", "C")]), NOW);
        here.walk(Kind::Sound, &items(&[("eq", "0"), ("normalize", "1")]), NOW);
        phone.walk(Kind::Hidden, &items(&[]), NOW);
        phone.walk(Kind::Hidden, &theirs, NOW + 1);
        phone.walk(Kind::Sound, &items(&[("eq", "0"), ("normalize", "1")]), NOW);
        phone.walk(Kind::Sound, &items(&[("eq", "1"), ("normalize", "1")]), NOW + 1);
        phone.taken(Kind::Hidden, "s:c", None, NOW + 2, false);
        for kind in [Kind::Hidden, Kind::Sound] {
            sync(&phone, &mut here, kind, NOW + 3);
        }
        here.hold();
        // The app ends there. Its settings are still from before the phone was ever heard.
        here.settings_had(0);
        assert!(here.walk(Kind::Hidden, &items(&[("s:b", "B"), ("s:c", "C")]), NOW + 100).is_empty());
        assert!(here.walk(Kind::Sound, &items(&[("eq", "0"), ("normalize", "1")]), NOW + 100).is_empty());
        // The phone loses nothing, and what it sent before comes once more.
        for kind in [Kind::Hidden, Kind::Sound] {
            assert!(phone.wanted(kind, &told(&here, kind), 0).is_empty());
        }
        assert_eq!(sync(&phone, &mut here, Kind::Hidden, NOW + 101), ["s:a", "s:c"]);
        assert_eq!(sync(&phone, &mut here, Kind::Sound, NOW + 101), ["eq"]);
        assert_eq!(told(&here, Kind::Hidden), told(&phone, Kind::Hidden));
        assert_eq!(here.kinds[&Kind::Sound]["eq"].h, hash("1"));
        // From then on what's missing was deleted, as ever.
        assert_eq!(here.walk(Kind::Hidden, &items(&[("s:b", "B")]), NOW + 200), ["s:a"]);
    }

    #[test]
    fn a_change_counts_from_when_it_was_made_not_from_when_it_was_looked_at() {
        let (mut here, mut phone) = (Ledger::default(), Ledger::default());
        for l in [&mut here, &mut phone] {
            l.walk(Kind::Sound, &items(&[("eq_gains", "0")]), NOW);
        }
        // Here first, then on the phone, which tells before there was a look here.
        phone.walk(Kind::Sound, &items(&[("eq_gains", "phone")]), NOW + 5_000);
        here.walk(Kind::Sound, &items(&[("eq_gains", "here")]), NOW + 4_000);
        assert_eq!(sync(&phone, &mut here, Kind::Sound, NOW + 6_000), ["eq_gains"]);
        assert!(phone.wanted(Kind::Sound, &told(&here, Kind::Sound), 0).is_empty());
    }

    #[test]
    fn it_knows_whether_there_were_sources() {
        let mut l = Ledger::default();
        assert!(!l.has_sources());
        // Their order is there without any, and one of a phone's that's no use never was here.
        l.walk(Kind::Sources, &items(&[("order", "[]")]), NOW);
        l.taken(Kind::Sources, "0123456789abcdef", None, 7, true);
        assert!(!l.has_sources());
        l.walk(Kind::Sources, &items(&[("order", "[1]"), ("fedcba9876543210", "Mine")]), NOW + 1);
        assert!(l.has_sources());
        l.walk(Kind::Sources, &items(&[("order", "[]")]), NOW + 2);
        assert!(!l.has_sources());
    }

    #[test]
    fn what_changes_along_with_something_taken_keeps_its_time() {
        let mut l = Ledger::default();
        l.walk(Kind::Sources, &items(&[("order", "[]")]), NOW);
        l.follow(Kind::Sources, "order", &hash("[1]"));
        l.follow(Kind::Sources, "other", &hash("x"));
        assert!(l.walk(Kind::Sources, &items(&[("order", "[1]")]), NOW + 1).is_empty());
        assert_eq!(told(&l, Kind::Sources), times(&[("order", 0)]));
    }

    #[test]
    fn a_time_from_a_clock_running_ahead_is_now() {
        let mut l = Ledger::default();
        l.walk(Kind::Sound, &items(&[("eq", "1")]), NOW);
        assert_eq!(accepts(&l, Kind::Sound, "eq", NOW + 5 * 60_000, false, NOW, 0), Some(NOW + 5 * 60_000));
        assert_eq!(accepts(&l, Kind::Sound, "eq", NOW + 11 * 60_000, false, NOW, 0), Some(NOW));
        assert_eq!(accepts(&l, Kind::Sound, "eq", u64::MAX, false, NOW, 0), Some(NOW));
    }

    #[test]
    fn a_phone_cant_fill_it_without_end() {
        let mut l = Ledger::default();
        l.walk(Kind::Hidden, &items(&[("s:a", "A")]), NOW);
        let many: BTreeMap<String, i64> = (0..MAX_ITEMS + 500).map(|i| (format!("s:{i}"), 1)).collect();
        let ids = l.wanted(Kind::Hidden, &many, 0);
        assert_eq!(ids.len(), MAX_ITEMS - 1);
        // Those that come in one message share the room there is.
        assert_eq!(accepts(&l, Kind::Hidden, "s:more", 1, false, NOW, MAX_ITEMS - 2), Some(1));
        assert_eq!(accepts(&l, Kind::Hidden, "s:more", 1, false, NOW, MAX_ITEMS - 1), None);
        for id in &ids {
            l.taken(Kind::Hidden, id, Some(&hash(id)), 1, false);
        }
        assert_eq!(accepts(&l, Kind::Hidden, "s:more", 1, false, NOW, 0), None);
        // What's here already still changes.
        assert_eq!(accepts(&l, Kind::Hidden, "s:a", 1, false, NOW, 0), Some(1));
    }

    #[test]
    fn a_historys_plays_have_room_of_their_own() {
        let mut l = Ledger::default();
        let many: BTreeMap<String, String> = (0..MAX_ITEMS + 1).map(|i| (format!("p:{i}:dQw4w9WgXcQ"), i.to_string())).collect();
        assert!(l.walk(Kind::Plays, &many, NOW).is_empty());
        // More than anything else that's kept the same still comes in.
        assert_eq!(l.wanted(Kind::Plays, &times(&[("p:new:dQw4w9WgXcQ", 1)]), 0), ["p:new:dQw4w9WgXcQ"]);
        // Cleared here: nothing is told of it, and what was played there stays there.
        l.walk(Kind::Plays, &items(&[]), NOW + 1);
        assert!(told(&l, Kind::Plays).is_empty());
        let theirs: BTreeMap<String, i64> = many.keys().map(|id| (id.clone(), 1)).collect();
        assert!(l.wanted(Kind::Plays, &theirs, 0).is_empty());
        // And what was played since still has room, rather than the lot that was cleared taking it.
        assert_eq!(l.wanted(Kind::Plays, &times(&[("p:new:dQw4w9WgXcQ", 1)]), 0), ["p:new:dQw4w9WgXcQ"]);
        assert_eq!(accepts(&l, Kind::Plays, "p:new:dQw4w9WgXcQ", 1, false, NOW, 0), Some(1));
    }

    #[test]
    fn a_first_sync_of_twenty_thousand_plays_is_taken_in_one_go() {
        // A history worth of plays, as a first sync of it arrives. Every item of a message asks
        // whether to take it, so counting what's held for each one would make this take minutes;
        // the one asking counts once and passes it on instead.
        let many: BTreeMap<String, String> = (0..20_000).map(|i| (format!("p:{i}:dQw4w9WgXcQ"), i.to_string())).collect();
        let theirs: BTreeMap<String, i64> = many.keys().map(|id| (id.clone(), 1)).collect();
        let mut l = Ledger::default();
        assert_eq!(l.wanted(Kind::Plays, &theirs, 0).len(), 20_000);
        let (held, mut coming) = (l.held(Kind::Plays), 0);
        for (id, h) in &many {
            let when = l.accepts(Kind::Plays, id, 1.into(), false, NOW, held, coming, 0).expect("it was asked for");
            l.taken(Kind::Plays, id, Some(h), when, false);
            coming += 1;
        }
        assert_eq!(l.held(Kind::Plays), 20_000);
        assert_eq!(told(&l, Kind::Plays).len(), 20_000);
        // What's here already isn't asked for again.
        assert!(l.wanted(Kind::Plays, &theirs, 0).is_empty());
    }

    #[test]
    fn a_file_with_notes_of_themes_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("ytm-aerilink-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let text = r#"{"v":1,"id":"0123456789abcdef","stamp":3,"themes":{"ink":{"h":"ab","at":5}},"sound":{"eq":{"h":"cd","at":6}},"hidden":{"s:a":{"at":7,"del":true}}}"#;
        std::fs::write(dir.join(FILE), text).unwrap();
        let l = Ledger::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((l.id.as_str(), l.stamp, l.unsaved), ("0123456789abcdef", 3, false));
        assert_eq!(l.kinds.keys().copied().collect::<Vec<_>>(), [Kind::Sound, Kind::Hidden]);
        assert_eq!(told(&l, Kind::Sound), times(&[("eq", 6)]));
        assert_eq!(told(&l, Kind::Hidden), times(&[("s:a", -7)]));
    }

    #[test]
    fn it_comes_back_as_it_was_saved_and_never_with_the_sources() {
        let dir = std::env::temp_dir().join(format!("ytm-aerilink-ledger-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut l = Ledger::load(&dir);
        assert!(super::super::valid_id(&l.id));
        l.walk(Kind::Hidden, &items(&[("s:a", "A"), ("s:b", "B")]), NOW);
        l.walk(Kind::Hidden, &items(&[("s:a", "A")]), NOW + 1);
        l.walk(Kind::Sources, &items(&[("0123456789abcdef", "Mine")]), NOW);
        // Only the file here: the other part would go to this computer's credential store.
        l.unsaved_sources = false;
        l.save(&dir);
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(!text.contains("sources") && !text.contains("0123456789abcdef"), "{text}");
        let back = Ledger::load(&dir);
        assert_eq!(back.id, l.id);
        assert_eq!(told(&back, Kind::Hidden), told(&l, Kind::Hidden));
        assert!(!back.kinds.contains_key(&Kind::Sources));
        // A damaged one starts over.
        std::fs::write(dir.join(FILE), b"{\"id\":\"..\\\\x\",\"hidden\":7").unwrap();
        assert!(Ledger::load(&dir).kinds.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
