//! A computer and phones that keep things the same, over weeks: what's paired, forgotten, lost
//! and brought back in between, and what of that each of them ends up with. A phone goes by the
//! same rules, so here it has a ledger of the same make.

use super::*;

const MINUTE: u64 = 60 * 1000;
const DAY: u64 = 24 * 60 * MINUTE;
const START: u64 = 1_766_500_000_000;

type Things = BTreeMap<Kind, BTreeMap<String, String>>;

struct Side {
    ledger: Ledger,
    here: Things,
    /// How far its clock is ahead (ms).
    ahead: i64,
    /// What's on its disk: the settings with their number, and the ledger with its own.
    settings: (Things, u64),
    saved: (BTreeMap<Kind, Marks>, u64),
}

impl Side {
    fn new(here: &[(Kind, &[(&str, &str)])], ahead: i64) -> Self {
        let here: Things = here.iter().map(|(kind, list)| (*kind, list.iter().map(|(id, v)| ((*id).to_owned(), (*v).to_owned())).collect())).collect();
        Self { ledger: Ledger::default(), settings: (here.clone(), 0), here, ahead, saved: Default::default() }
    }

    fn clock(&self, now: u64) -> u64 {
        now.saturating_add_signed(self.ahead)
    }

    fn look(&mut self, now: u64) {
        let now = self.clock(now);
        for (kind, here) in &self.here {
            let hashes = here.iter().map(|(id, v)| (id.clone(), hash(v))).collect();
            self.ledger.walk(*kind, &hashes, now);
        }
    }

    fn set(&mut self, kind: Kind, id: &str, value: &str, now: u64) {
        self.here.entry(kind).or_default().insert(id.to_owned(), value.to_owned());
        self.look(now);
    }

    fn remove(&mut self, kind: Kind, id: &str, now: u64) {
        self.here.entry(kind).or_default().remove(id);
        self.look(now);
    }

    fn ids(&self, kind: Kind) -> Vec<&str> {
        self.here[&kind].keys().map(String::as_str).collect()
    }

    /// The settings are saved, and the ledger after them.
    fn save(&mut self) {
        self.save_settings();
        if self.ledger.held.take().is_some() {
            self.saved = (self.ledger.kinds.clone(), self.ledger.stamp);
        }
    }

    fn save_settings(&mut self) {
        self.settings = (self.here.clone(), self.ledger.hold());
    }

    /// It ends, and starts with what's on its disk.
    fn restart(&mut self) {
        self.here = self.settings.0.clone();
        self.ledger = Ledger { kinds: self.saved.0.clone(), stamp: self.saved.1, ..Ledger::default() };
        self.ledger.settings_had(self.settings.1);
    }

    /// It starts with settings that were imported.
    fn import(&mut self, settings: Things) {
        self.settings = (settings, IMPORTED);
        self.restart();
    }

    /// The last one it was paired with is forgotten.
    fn forget(&mut self) {
        self.ledger.kinds.clear();
        self.ledger.apart.clear();
        self.ledger.unsaved = true;
        self.save();
    }

    /// What `from` has later than this goes here. `paired`: when the two were. A phone also
    /// takes what neither changed as the computer has it.
    fn hear(&mut self, from: &Self, kind: Kind, paired: u64, now: u64, phone: bool) -> bool {
        let (there, here, now) = (from.clock(paired), self.clock(paired), self.clock(now));
        let theirs: BTreeMap<String, i64> = from.ledger.times(kind, None, there).into_iter().collect();
        let mut heard = false;
        for id in self.ledger.wanted(kind, &theirs, here) {
            let value = from.here[&kind].get(&id);
            let at = if value.is_some() { from.ledger.at(kind, &id, there) } else { from.ledger.deleted(kind, &id, there) };
            let when = When::told(at.expect("it was told"), from.ahead - self.ahead, now);
            let when = self.ledger.accepts(kind, &id, when, value.is_none(), now, self.ledger.held(kind), 0, here).expect("it was asked for");
            self.take(kind, &id, value, when);
            heard = true;
        }
        for id in theirs.iter().filter(|(_, at)| phone && **at == 0).map(|(id, _)| id) {
            let value = from.here[&kind].get(id);
            if self.ledger.at(kind, id, here) == Some(0) && self.here[&kind].get(id) != value {
                let when = When::now(self.ledger.kinds[&kind].get(id), now);
                self.take(kind, id, value, when);
                heard = true;
            }
        }
        heard
    }

    fn take(&mut self, kind: Kind, id: &str, value: Option<&String>, when: When) {
        let here = self.here.entry(kind).or_default();
        match value {
            Some(v) => here.insert(id.to_owned(), v.clone()),
            None => here.remove(id),
        };
        self.ledger.taken(kind, id, value.map(|v| hash(v)).as_deref(), when, false);
    }
}

/// The two are connected until neither has anything to tell the other. Whether anything was.
fn talk(phone: &mut Side, desk: &mut Side, paired: u64, now: u64) -> bool {
    let mut told = 0;
    for kind in phone.here.keys().copied().collect::<Vec<_>>() {
        loop {
            phone.look(now);
            desk.look(now);
            let heard = phone.hear(desk, kind, paired, now, true);
            if !desk.hear(phone, kind, paired, now, false) && !heard {
                break;
            }
            told += 1;
            assert!(told < 20, "they never stop");
        }
    }
    phone.save();
    desk.save();
    told > 0
}

const ONE: (&str, &str) = ("s:1", "One");
const TWO: (&str, &str) = ("s:2", "Two");
const THREE: (&str, &str) = ("s:3", "Three");

fn hidden(list: &[(&str, &str)]) -> Side {
    Side::new(&[(Kind::Hidden, list)], 0)
}

#[test]
fn what_was_shown_again_before_a_phone_was_paired_stays_hidden_on_it() {
    let (mut first, mut desk) = (hidden(&[]), hidden(&[ONE, TWO]));
    talk(&mut first, &mut desk, START, START);
    desk.remove(Kind::Hidden, "s:1", START + MINUTE);
    talk(&mut first, &mut desk, START, START + MINUTE);
    assert_eq!(first.ids(Kind::Hidden), ["s:2"]);
    // Months later there's another phone, where it's hidden.
    let later = START + 60 * DAY;
    let mut second = hidden(&[ONE, THREE]);
    talk(&mut second, &mut desk, later, later);
    assert_eq!(second.ids(Kind::Hidden), ["s:1", "s:2", "s:3"]);
    assert_eq!(desk.here, second.here);
    // The first phone knows it was shown again. It's hidden again since, and that's what counts.
    talk(&mut first, &mut desk, START, later + MINUTE);
    assert_eq!(first.here, second.here);
    // Shown again now, it is everywhere.
    first.remove(Kind::Hidden, "s:1", later + 2 * MINUTE);
    talk(&mut first, &mut desk, START, later + 2 * MINUTE);
    talk(&mut second, &mut desk, later, later + 3 * MINUTE);
    assert_eq!(second.ids(Kind::Hidden), ["s:2", "s:3"]);
    assert_eq!(desk.here, second.here);
}

#[test]
fn paired_again_nothing_goes_whichever_side_had_forgotten_the_other() {
    for forgotten in ["the computer", "the phone", "neither"] {
        let mut phone = Side::new(&[(Kind::Hidden, &[ONE]), (Kind::Sound, &[("eq", "0")])], 0);
        let mut desk = Side::new(&[(Kind::Hidden, &[]), (Kind::Sound, &[("eq", "0")])], 0);
        talk(&mut phone, &mut desk, START, START);
        desk.remove(Kind::Hidden, "s:1", START + MINUTE);
        phone.set(Kind::Sound, "eq", "1", START + MINUTE);
        talk(&mut phone, &mut desk, START, START + MINUTE);
        assert!(phone.here[&Kind::Hidden].is_empty() && desk.here[&Kind::Sound]["eq"] == "1");
        match forgotten {
            "the computer" => desk.forget(),
            "the phone" => phone.forget(),
            _ => {}
        }
        // Its first look finds both, with no time to go by.
        desk.here.get_mut(&Kind::Sound).unwrap().insert("eq".to_owned(), "0".to_owned());
        let again = if forgotten == "the phone" { &mut phone } else { &mut desk };
        again.set(Kind::Hidden, "s:1", "One", START + 2 * MINUTE);
        let later = START + DAY;
        talk(&mut phone, &mut desk, later, later);
        assert_eq!(desk.ids(Kind::Hidden), ["s:1"], "{forgotten}");
        assert_eq!(desk.here[&Kind::Sound]["eq"], "0", "{forgotten}: this computer's stands at first");
        assert_eq!(phone.here, desk.here, "{forgotten}");
        // And it stays so.
        assert!(!talk(&mut phone, &mut desk, later, later + MINUTE));
    }
}

#[test]
fn a_phone_carries_settings_between_computers_that_never_meet() {
    let one = |gapless, skip| Side::new(&[(Kind::Settings, &[("gapless", gapless), ("skip_silence", skip)])], 0);
    let (mut phone, mut home, mut work) = (one("1", "0"), one("1", "0"), one("1", "0"));
    talk(&mut phone, &mut home, START, START);
    talk(&mut phone, &mut work, START + MINUTE, START + MINUTE);
    // Changed at home; the phone goes to work the next day.
    home.set(Kind::Settings, "gapless", "0", START + 2 * MINUTE);
    talk(&mut phone, &mut home, START, START + 3 * MINUTE);
    talk(&mut phone, &mut work, START + MINUTE, START + DAY);
    assert_eq!(work.here, home.here);
    // Another one there, and the first one again: both are home in the evening.
    work.set(Kind::Settings, "skip_silence", "1", START + DAY + MINUTE);
    work.set(Kind::Settings, "gapless", "1", START + DAY + MINUTE);
    talk(&mut phone, &mut work, START + MINUTE, START + DAY + 2 * MINUTE);
    talk(&mut phone, &mut home, START, START + DAY + 10 * MINUTE);
    assert_eq!(home.here[&Kind::Settings], BTreeMap::from([("gapless".to_owned(), "1".to_owned()), ("skip_silence".to_owned(), "1".to_owned())]));
    assert_eq!(home.here, work.here);
}

#[test]
fn a_deletion_another_phone_tells_late_is_from_before_as_well() {
    // The clock of the one it was deleted on is right, ahead or behind.
    for ahead in [0, 5 * MINUTE as i64, -5 * MINUTE as i64] {
        let (mut first, mut desk) = (Side::new(&[(Kind::Hidden, &[ONE])], ahead), hidden(&[]));
        talk(&mut first, &mut desk, START, START);
        // Shown again there while the computer is away.
        first.remove(Kind::Hidden, "s:1", START + 30 * MINUTE);
        let (mut second, later) = (hidden(&[ONE]), START + 31 * MINUTE);
        talk(&mut second, &mut desk, later, later);
        // Only now does the computer hear of it, and then the second phone is back.
        talk(&mut first, &mut desk, START, START + 60 * MINUTE);
        talk(&mut second, &mut desk, later, START + 61 * MINUTE);
        assert_eq!(second.ids(Kind::Hidden), ["s:1"], "nobody showed it again since ({ahead})");
        assert_eq!(desk.here, second.here);
    }
}

#[test]
fn imported_settings_delete_nothing_elsewhere_and_stand() {
    let mut phone = Side::new(&[(Kind::Hidden, &[ONE, TWO]), (Kind::Sound, &[("eq", "0")])], 0);
    let mut desk = Side::new(&[(Kind::Hidden, &[]), (Kind::Sound, &[("eq", "0")])], 0);
    talk(&mut phone, &mut desk, START, START);
    let file = desk.here.clone();
    // Since then one was hidden, one shown again, and the equalizer switched on.
    desk.set(Kind::Hidden, "s:3", "Three", START + MINUTE);
    desk.remove(Kind::Hidden, "s:1", START + MINUTE);
    desk.set(Kind::Sound, "eq", "1", START + MINUTE);
    talk(&mut phone, &mut desk, START, START + MINUTE);
    assert_eq!(phone.ids(Kind::Hidden), ["s:2", "s:3"]);
    // One more goes on the phone, which this computer hasn't heard of.
    phone.remove(Kind::Hidden, "s:2", START + 2 * MINUTE);
    desk.import(file);
    talk(&mut phone, &mut desk, START, START + 3 * MINUTE);
    assert_eq!(phone.ids(Kind::Hidden), ["s:1", "s:2", "s:3"], "both lists together");
    assert_eq!(phone.here[&Kind::Sound]["eq"], "0", "someone chose to have it back");
    assert_eq!(phone.here, desk.here);
    // From then on what's missing was deleted, as ever.
    desk.restart();
    desk.remove(Kind::Hidden, "s:3", START + 4 * MINUTE);
    talk(&mut phone, &mut desk, START, START + 4 * MINUTE);
    assert_eq!(phone.ids(Kind::Hidden), ["s:1", "s:2"]);
}

#[test]
fn older_settings_keep_their_number_until_they_were_looked_at() {
    let (mut phone, mut desk) = (hidden(&[ONE]), hidden(&[]));
    desk.look(START);
    desk.save();
    let old = desk.settings.clone();
    talk(&mut phone, &mut desk, START, START);
    // They come back as they were before the phone was heard. The app is closed before it looks
    // at them, or it can't read the phones: it saves its settings all the same, twice.
    desk.settings = old.clone();
    for _ in 0..2 {
        desk.restart();
        assert!(!desk.ledger.unsaved());
        desk.save();
        assert_eq!(desk.settings.1, old.1);
    }
    desk.restart();
    talk(&mut phone, &mut desk, START, START + MINUTE);
    assert_eq!(phone.ids(Kind::Hidden), ["s:1"], "nobody deleted it");
    assert_eq!(desk.here, phone.here);
    // Then they belong together again.
    assert_eq!(desk.settings.1, desk.saved.1);
}

#[test]
fn settings_newer_than_the_ledger_delete_nothing_and_count_as_changed() {
    let (mut phone, mut desk) = (hidden(&[]), hidden(&[ONE, TWO]));
    talk(&mut phone, &mut desk, START, START);
    phone.remove(Kind::Hidden, "s:1", START + MINUTE);
    talk(&mut phone, &mut desk, START, START + MINUTE);
    // Hidden again, and another shown again. The app is gone between the two files.
    desk.set(Kind::Hidden, "s:1", "One", START + 2 * MINUTE);
    desk.remove(Kind::Hidden, "s:2", START + 2 * MINUTE);
    desk.save_settings();
    desk.restart();
    talk(&mut phone, &mut desk, START, START + 3 * MINUTE);
    assert_eq!(phone.ids(Kind::Hidden), ["s:1", "s:2"], "the first was hidden again, and the other may not have been deleted");
    assert_eq!(phone.here, desk.here);
}

#[test]
fn sources_start_anew_once_theyre_shared_again() {
    let sources = |list| Side::new(&[(Kind::Sources, list)], 0);
    let (mut phone, mut desk) = (sources(&[("a", ""), ("b", "")]), sources(&[("b", ""), ("c", "")]));
    talk(&mut phone, &mut desk, START, START);
    assert_eq!((phone.ids(Kind::Sources), desk.ids(Kind::Sources)), (vec!["a", "b", "c"], vec!["a", "b", "c"]));
    // Not shared by this computer any more. The phone, which still would, notes what goes there.
    let dir = std::env::temp_dir().join(format!("ytm-aerilink-unshared-{}", std::process::id()));
    desk.ledger.forget_sources(&dir);
    assert!(!desk.ledger.kinds.contains_key(&Kind::Sources));
    desk.here.get_mut(&Kind::Sources).unwrap().remove("a");
    phone.remove(Kind::Sources, "b", START + MINUTE);
    let later = START + DAY;
    talk(&mut phone, &mut desk, later, later);
    assert_eq!(desk.ids(Kind::Sources), ["a", "b", "c"]);
    assert_eq!(phone.here, desk.here);
    phone.remove(Kind::Sources, "b", later + MINUTE);
    talk(&mut phone, &mut desk, later, later + MINUTE);
    assert_eq!(desk.ids(Kind::Sources), ["a", "c"]);
}

/// Numbers that look random, and are the same ones each time.
struct Dice(u64);

impl Dice {
    /// Below `n`.
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

/// A computer (the last one) and two phones: things are hidden, shown again, paired, forgotten,
/// lost as an app ends, and brought back, in any order. In the end those that are paired have the
/// same. Nothing is gone from one that nobody showed again since it was paired, if `told_apart`:
/// the clocks aren't further apart than what happens.
fn anything(seed: u64, apart: u64, (least, most): (u64, u64), told_apart: bool) {
    let mut dice = Dice(seed);
    let mut now = START;
    let mut log = Vec::new();
    // When each song that's hidden on a device was, by the right time.
    let mut since: [BTreeMap<String, u64>; 3] = Default::default();
    let mut shown: BTreeMap<String, u64> = BTreeMap::new();
    let mut paired = [None; 2];
    let mut files: [Option<Things>; 3] = Default::default();
    let mut before: [Option<(Things, u64)>; 3] = Default::default();
    let mut all: Vec<Side> = (0..3)
        .map(|i| {
            let ahead = dice.roll(2 * apart + 1) as i64 - apart as i64;
            let mut side = Side::new(&[(Kind::Hidden, &[]), (Kind::Sound, &[("eq", "0")])], ahead);
            for n in 1..=5 {
                if dice.roll(2) == 0 {
                    side.here.get_mut(&Kind::Hidden).unwrap().insert(format!("s:{n}"), format!("Song {n}"));
                    since[i].insert(format!("s:{n}"), 0);
                }
            }
            side
        })
        .collect();

    let connect = |all: &mut Vec<Side>, i: usize, at: u64, now: u64, since: &mut [BTreeMap<String, u64>; 3], shown: &BTreeMap<String, u64>, log: &[String]| {
        let was: Vec<BTreeMap<String, String>> = all.iter().map(|s| s.here[&Kind::Hidden].clone()).collect();
        let (phones, desk) = all.split_at_mut(2);
        talk(&mut phones[i], &mut desk[0], at, now);
        let known = since.clone();
        for d in [i, 2] {
            let has = &all[d].here[&Kind::Hidden];
            for id in was[d].keys().filter(|id| !has.contains_key(*id)) {
                let when = shown.get(id).copied().unwrap_or(0);
                assert!(!told_apart || when > at && when >= since[d][id], "seed {seed}: {id} is gone from {d}: {log:#?}");
                since[d].remove(id);
            }
            for id in has.keys().filter(|id| !was[d].contains_key(*id)) {
                since[d].insert(id.clone(), known[if d == 2 { i } else { 2 }][id]);
            }
        }
    };

    for _ in 0..40 {
        now += least + dice.roll(most - least);
        let (d, n) = (dice.roll(3) as usize, dice.roll(5) + 1);
        let (id, song) = (format!("s:{n}"), format!("Song {n}"));
        let i = dice.roll(2) as usize;
        let what = dice.roll(12);
        // As the settings are saved after a change, the ones before it may come back later.
        if matches!(what, 0..=5) {
            all[d].look(now);
            all[d].save();
            before[d] = Some(all[d].settings.clone());
        }
        match what {
            0..=2 => {
                log.push(format!("{id} hidden on {d}"));
                all[d].set(Kind::Hidden, &id, &song, now);
                since[d].entry(id).or_insert(now);
                all[d].save();
            }
            3 | 4 if all[d].here[&Kind::Hidden].contains_key(&id) => {
                log.push(format!("{id} shown again on {d}"));
                all[d].remove(Kind::Hidden, &id, now);
                since[d].remove(&id);
                shown.insert(id, now);
                all[d].save();
            }
            5 => {
                log.push(format!("equalizer on {d}"));
                let eq = dice.roll(100).to_string();
                all[d].set(Kind::Sound, "eq", &eq, now);
                all[d].save();
            }
            6 => {
                log.push(format!("{i} paired"));
                paired[i] = Some(now);
                connect(&mut all, i, now, now, &mut since, &shown, &log);
            }
            7 if paired[i].take().is_some() => {
                let by = dice.roll(3);
                log.push(format!("{i} forgotten by {}", ["the computer", "the phone", "both"][by as usize]));
                if by != 1 && paired == [None; 2] {
                    all[2].forget();
                }
                if by != 0 {
                    all[i].forget();
                }
            }
            8..=11 => {
                match what {
                    8 => log.push(format!("{d} is gone and back")),
                    9 => {
                        log.push(format!("{d} is gone before its ledger is saved, {id} hidden just then"));
                        all[d].set(Kind::Hidden, &id, &song, now);
                        since[d].entry(id).or_insert(now);
                        all[d].save_settings();
                    }
                    10 => {
                        let Some(settings) = before[d].clone() else { continue };
                        log.push(format!("{d} is back with older settings"));
                        all[d].settings = settings;
                    }
                    _ => match files[d].take() {
                        Some(file) => {
                            log.push(format!("{d} imports {:?}", file[&Kind::Hidden].keys()));
                            all[d].settings = (file, IMPORTED);
                        }
                        None => {
                            files[d] = Some(all[d].here.clone());
                            continue;
                        }
                    },
                }
                all[d].restart();
                let imported = all[d].settings.1 == IMPORTED;
                let has = all[d].here[&Kind::Hidden].clone();
                since[d].retain(|id, _| has.contains_key(id));
                for id in has.into_keys() {
                    let when = since[d].entry(id).or_insert(0);
                    if imported {
                        *when = now;
                    }
                }
                all[d].look(now);
                all[d].save();
            }
            _ => {}
        }
        if dice.roll(3) == 0 {
            for (i, at) in paired.iter().enumerate() {
                if let Some(at) = at.filter(|_| dice.roll(3) > 0) {
                    log.push(format!("{i} connected"));
                    connect(&mut all, i, at, now, &mut since, &shown, &log);
                }
            }
        }
    }
    for _ in 0..3 {
        now += most;
        for (i, at) in paired.iter().enumerate() {
            if let Some(at) = *at {
                connect(&mut all, i, at, now, &mut since, &shown, &log);
            }
        }
    }
    for i in (0..2).filter(|i| paired[*i].is_some()) {
        for (kind, here) in &all[i].here {
            let there = &all[2].here[kind];
            let [mine, theirs] = [i, 2].map(|d| &all[d].ledger.kinds[kind]);
            for id in here.keys().chain(there.keys()) {
                // Both changed something that came from a clock ahead of theirs: at the same time.
                let tie = !told_apart && mine.get(id).map(|m| m.at) == theirs.get(id).map(|m| m.at);
                assert!(tie || here.get(id) == there.get(id), "seed {seed}, phone {i}, {id}: {log:#?}");
            }
        }
    }
}

#[test]
fn whatever_happens_nothing_is_lost() {
    for seed in 0..200 {
        anything(seed, 0, (1, 30 * MINUTE), true);
        // Clocks a little apart, and further apart than what happens.
        anything(seed, 2 * MINUTE, (5 * MINUTE, 30 * MINUTE), true);
        anything(seed, 4 * MINUTE, (1, MINUTE), false);
    }
}
