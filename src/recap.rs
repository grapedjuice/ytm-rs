//! Listening stats for the Recap page, its story and its share cards, worked out from the
//! history kept on this computer ([`crate::history`]). The file is read on a thread of its
//! own; the UI asks with a [`Request`] and gets [`Stats`] back.
//!
//! Every figure follows the history's own rules: a play counts the way
//! [`crate::history::counts`] says, a skip is [`crate::history::skipped`], heard time is the
//! time actually heard (not the song's length), and days and hours are in the time zone each
//! play was heard in.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};

pub const DAY_MS: i64 = 86_400_000;
const HOUR_MS: i64 = 3_600_000;
/// The furthest any time zone is ahead of UTC (Kiribati, +14:00).
const MAX_OFFSET_MS: i64 = 14 * HOUR_MS;
/// How many songs, artists and albums the ranked lists keep.
const TOP: usize = 50;
/// "Heard through, every time" wants at least this many plays.
pub const THROUGH_PLAYS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Period {
    Week,
    Month,
    Year,
    All,
}

impl Period {
    pub const ALL: [Self; 4] = [Self::Week, Self::Month, Self::Year, Self::All];

    /// For file names.
    pub fn key(self) -> &'static str {
        match self {
            Self::Week => "7-days",
            Self::Month => "30-days",
            Self::Year => "year",
            Self::All => "all-time",
        }
    }
}

/// Whose plays: the signed-in account's (or the signed-out ones'), or everyone's on this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Account,
    Computer,
}

/// How a play ended, as the history keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Done,
    Changed,
    Stopped,
    Quit,
    Crash,
    /// Still playing.
    Open,
}

impl Ended {
    fn parse(s: &str) -> Self {
        match s {
            "done" => Self::Done,
            "changed" => Self::Changed,
            "stopped" => Self::Stopped,
            "quit" => Self::Quit,
            "crash" => Self::Crash,
            _ => Self::Open,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Changed => "changed",
            Self::Stopped => "stopped",
            Self::Quit => "quit",
            Self::Crash => "crash",
            Self::Open => "open",
        }
    }
}

/// Where a play was started: the history's context kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Album,
    Playlist,
    Artist,
    Queue,
    History,
    Downloads,
    Uploads,
    /// Nothing recorded: a single song, a link, the radio's first song…
    Other,
}

impl Source {
    pub const ALL: [Self; 8] = [Self::Album, Self::Playlist, Self::Artist, Self::Queue, Self::History, Self::Downloads, Self::Uploads, Self::Other];

    fn parse(s: Option<&str>) -> Self {
        match s {
            Some("album") => Self::Album,
            Some("playlist") => Self::Playlist,
            Some("artist") => Self::Artist,
            Some("queue") => Self::Queue,
            Some("history") => Self::History,
            Some("downloads") => Self::Downloads,
            Some("uploads") => Self::Uploads,
            _ => Self::Other,
        }
    }
}

/// A song as the history keeps it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SongInfo {
    pub id: String,
    pub title: String,
    /// `(browse id, name)` each, in order.
    pub artists: Vec<(Option<String>, String)>,
    pub album: Option<(Option<String>, String)>,
    pub length_ms: Option<u64>,
    pub art: Option<String>,
    /// By an artist hidden in the app: in the totals, and left out of every list.
    pub hidden: bool,
}

impl SongInfo {
    pub fn artist_names(&self) -> String {
        self.artists.iter().map(|a| a.1.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// For playing it.
    pub fn track(&self) -> crate::model::Track {
        use crate::model::{Link, Thumb, Track};
        Track {
            id: self.id.clone(),
            title: self.title.clone(),
            artists: self.artists.iter().map(|(id, name)| Link { name: name.clone(), id: id.clone() }).collect(),
            album: self.album.as_ref().map(|(id, name)| Link { name: name.clone(), id: id.clone() }),
            duration: self.length_ms.map(|l| (l / 1000) as u32),
            thumbs: self.art.iter().map(|url| Thumb { url: url.clone(), width: 544, height: 544 }).collect(),
            ..Track::default()
        }
    }
}

/// One play.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    /// Into the songs it came with.
    pub song: usize,
    pub started_ms: i64,
    pub offset_min: i32,
    pub heard_ms: u64,
    pub length_ms: Option<u64>,
    pub ended: Ended,
    pub source: Source,
}

impl Play {
    fn local_ms(&self) -> i64 {
        self.started_ms + i64::from(self.offset_min) * 60_000
    }

    /// The day it started on, where it was heard: days since 1970-01-01.
    pub fn day(&self) -> i64 {
        self.local_ms().div_euclid(DAY_MS)
    }

    /// The hour it started in, where it was heard.
    pub fn hour(&self) -> usize {
        (self.local_ms().rem_euclid(DAY_MS) / HOUR_MS) as usize
    }

    pub fn counts(&self) -> bool {
        crate::history::counts(self.heard_ms, self.length_ms)
    }

    pub fn skipped(&self) -> bool {
        crate::history::skipped(self.heard_ms, self.ended.word())
    }
}

// ------------------------------------------------------------------ days

/// Days since 1970-01-01 of a date (proleptic Gregorian; Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day since 1970-01-01: (year, month 1–12, day 1–31).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// Monday 0 to Sunday 6.
pub fn weekday(day: i64) -> usize {
    // 1970-01-01 was a Thursday.
    (day + 3).rem_euclid(7) as usize
}

/// Today, here, as days since 1970-01-01.
pub fn today(now_ms: i64, offset_min: i32) -> i64 {
    (now_ms + i64::from(offset_min) * 60_000).div_euclid(DAY_MS)
}

/// The days a period covers, first and last (today), both included. All time starts on the
/// first day anything was played.
pub fn range(period: Period, today: i64, first_play: Option<i64>) -> (i64, i64) {
    let first = match period {
        Period::Week => today - 6,
        Period::Month => today - 29,
        Period::Year => days_from_civil(civil_from_days(today).0, 1, 1),
        Period::All => first_play.unwrap_or(today).min(today),
    };
    (first, today)
}

/// The stretch a period is compared with: as many days right before it, or the same dates
/// a year earlier. All time has none.
pub fn before(period: Period, today: i64) -> Option<(i64, i64)> {
    let (first, last) = range(period, today, None);
    match period {
        Period::Week | Period::Month => Some((first - (last - first + 1), first - 1)),
        Period::Year => {
            let (y, m, d) = civil_from_days(today);
            // February 29 has no date a year earlier: up to the 28th then.
            let d = if (m, d) == (2, 29) { 28 } else { d };
            Some((days_from_civil(y - 1, 1, 1), days_from_civil(y - 1, m, d)))
        }
        Period::All => None,
    }
}

pub fn ratio(part: u64, whole: u64) -> f32 {
    if whole == 0 { 0.0 } else { (part as f64 / whole as f64) as f32 }
}

// ------------------------------------------------------------------ stats

/// Plays added up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub plays: u32,
    pub counted: u32,
    pub heard_ms: u64,
    /// Played to the end.
    pub done: u32,
    /// Plays that are over (not the one still playing), for rates.
    pub ended: u32,
}

impl Tally {
    fn add(&mut self, p: &Play) {
        self.plays += 1;
        self.counted += u32::from(p.counts());
        self.heard_ms += p.heard_ms;
        self.done += u32::from(p.ended == Ended::Done);
        self.ended += u32::from(p.ended != Ended::Open);
    }

    pub fn finish_rate(&self) -> f32 {
        ratio(u64::from(self.done), u64::from(self.ended))
    }

    /// Most counted plays first, then most heard.
    fn rank(&self) -> (u32, u64) {
        (self.counted, self.heard_ms)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SongStat {
    pub song: SongInfo,
    pub tally: Tally,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArtistStat {
    pub id: Option<String>,
    pub name: String,
    pub tally: Tally,
    /// Its most played song's cover.
    pub art: Option<String>,
    /// Its most played song: title and counted plays.
    pub top_song: Option<(String, u32)>,
    pub songs: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlbumStat {
    pub id: Option<String>,
    pub name: String,
    pub artist: String,
    pub art: Option<String>,
    pub tally: Tally,
    pub songs: u32,
    /// Of its songs, those played to the end at least once.
    pub songs_through: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streak {
    pub days: u32,
    /// Its first day.
    pub start: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    Day,
    Week,
    Month,
}

/// A bar of the listening ribbon: the days `start..=end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub start: i64,
    pub end: i64,
    pub heard_ms: u64,
}

/// What a ribbon bar's days had most of: an album, or a song that isn't on one.
#[derive(Clone, Debug, PartialEq)]
pub struct Lead {
    pub name: String,
    pub artist: String,
    pub album_id: Option<String>,
    pub art: Option<String>,
    pub heard_ms: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// The ones that count.
    pub plays: u32,
    pub heard_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub period: Period,
    pub scope: Scope,
    pub first_day: i64,
    pub last_day: i64,
    pub total: Tally,
    pub skipped: u32,
    /// Distinct songs played.
    pub songs: u32,
    /// Of those, the ones played to the end at least once.
    pub songs_through: u32,
    /// Heard time on each day, from `first_day`.
    pub daily: Vec<u64>,
    pub active_days: u32,
    pub longest: Streak,
    /// Days in a row up to today (or yesterday, while today has nothing yet).
    pub current: u32,
    pub grain: Grain,
    pub ribbon: Vec<Bucket>,
    /// One for each bar of `ribbon`, None where nothing was heard.
    pub leads: Vec<Option<Lead>>,
    /// Heard time over the stretch before this one (see [`before`]). None when the history
    /// doesn't reach back over all of it, as a comparison would only show that.
    pub before_ms: Option<u64>,
    /// Monday first, by the hour each play started.
    pub heat: [[Cell; 24]; 7],
    /// Heard time by the hour each play started.
    pub hours: [u64; 24],
    /// Plays by where they were started, most first; none empty.
    pub sources: Vec<(Source, u32)>,
    pub top_songs: Vec<SongStat>,
    pub top_artists: Vec<ArtistStat>,
    pub top_albums: Vec<AlbumStat>,
    /// Played at least three times, to the end every time; most played first.
    pub heard_through: Vec<SongStat>,
}

impl Stats {
    pub fn is_empty(&self) -> bool {
        self.total.plays == 0
    }

    pub fn days(&self) -> u32 {
        (self.last_day - self.first_day + 1).max(1) as u32
    }

    pub fn finish_rate(&self) -> f32 {
        self.total.finish_rate()
    }

    pub fn skip_rate(&self) -> f32 {
        ratio(u64::from(self.skipped), u64::from(self.total.ended))
    }

    pub fn daily_average_ms(&self) -> u64 {
        self.total.heard_ms / u64::from(self.days())
    }

    pub fn busiest_day(&self) -> Option<(i64, u64)> {
        let (i, &ms) = self.daily.iter().enumerate().max_by_key(|&(i, ms)| (*ms, std::cmp::Reverse(i)))?;
        (ms > 0).then(|| (self.first_day + i as i64, ms))
    }

    pub fn peak_hour(&self) -> Option<usize> {
        let (h, &ms) = self.hours.iter().enumerate().max_by_key(|&(h, ms)| (*ms, std::cmp::Reverse(h)))?;
        (ms > 0).then_some(h)
    }

    /// The first hour of the busiest three in a row (around midnight too).
    pub fn peak_window(&self) -> Option<usize> {
        let sum = |h: usize| (0..3).map(|i| self.hours[(h + i) % 24]).sum::<u64>();
        let (h, ms) = (0..24).map(|h| (h, sum(h))).max_by_key(|&(h, ms)| (ms, std::cmp::Reverse(h)))?;
        (ms > 0).then_some(h)
    }

    /// The share of heard time started in these hours.
    fn hours_share(&self, hours: impl Iterator<Item = usize>) -> f32 {
        ratio(hours.map(|h| self.hours[h % 24]).sum(), self.total.heard_ms)
    }

    /// 10 PM – 4 AM.
    pub fn late_share(&self) -> f32 {
        self.hours_share(22..28)
    }

    /// 8 AM – 6 PM.
    pub fn day_share(&self) -> f32 {
        self.hours_share(8..18)
    }

    pub fn top_artist_share(&self) -> f32 {
        self.top_artists.first().map_or(0.0, |a| ratio(a.tally.heard_ms, self.total.heard_ms))
    }

    pub fn heat_max(&self) -> u64 {
        self.heat.iter().flatten().map(|c| c.heard_ms).max().unwrap_or(0)
    }
}

/// Add up `plays` (already the scope's) over `period`, ending `today`.
pub fn compute(songs: &[SongInfo], plays: &[Play], period: Period, scope: Scope, today: i64) -> Stats {
    let first_play = plays.iter().map(Play::day).min();
    let (first_day, last_day) = range(period, today, first_play);
    let span = (last_day - first_day + 1).max(1) as usize;
    let before_ms = before(period, today)
        .filter(|(from, _)| first_play.is_some_and(|f| f <= *from))
        .map(|(from, to)| plays.iter().filter(|p| (from..=to).contains(&p.day())).map(|p| p.heard_ms).sum());
    let plays: Vec<&Play> = plays.iter().filter(|p| (first_day..=last_day).contains(&p.day()) && p.song < songs.len()).collect();

    let mut total = Tally::default();
    let mut skipped = 0;
    let mut daily = vec![0u64; span];
    let mut heat = [[Cell::default(); 24]; 7];
    let mut hours = [0u64; 24];
    let mut sources: HashMap<Source, u32> = HashMap::new();
    let mut per_song: HashMap<usize, Tally> = HashMap::new();
    // Older history rows saved some songs without a length; their plays still have one.
    let mut play_length: HashMap<usize, u64> = HashMap::new();
    let mut active = vec![false; span];
    for p in &plays {
        total.add(p);
        skipped += u32::from(p.skipped());
        let i = (p.day() - first_day) as usize;
        daily[i] += p.heard_ms;
        active[i] |= p.heard_ms > 0;
        let cell = &mut heat[weekday(p.day())][p.hour()];
        cell.plays += u32::from(p.counts());
        cell.heard_ms += p.heard_ms;
        hours[p.hour()] += p.heard_ms;
        *sources.entry(p.source).or_default() += 1;
        per_song.entry(p.song).or_default().add(p);
        if let Some(l) = p.length_ms {
            play_length.insert(p.song, l);
        }
    }

    let mut song_stats: Vec<SongStat> = per_song
        .iter()
        .map(|(&i, t)| {
            let mut song = songs[i].clone();
            song.length_ms = song.length_ms.or_else(|| play_length.get(&i).copied());
            SongStat { song, tally: t.clone() }
        })
        .collect();
    song_stats.sort_by(|a, b| b.tally.rank().cmp(&a.tally.rank()).then_with(|| a.song.title.cmp(&b.song.title)).then_with(|| a.song.id.cmp(&b.song.id)));

    let songs_played = song_stats.len() as u32;
    let songs_through = song_stats.iter().filter(|s| s.tally.done > 0).count() as u32;
    song_stats.retain(|s| !s.song.hidden);

    let mut heard_through: Vec<SongStat> = song_stats.iter().filter(|s| s.tally.plays >= THROUGH_PLAYS && s.tally.done == s.tally.plays).cloned().collect();
    heard_through.sort_by(|a, b| b.tally.plays.cmp(&a.tally.plays).then_with(|| b.tally.heard_ms.cmp(&a.tally.heard_ms)));
    heard_through.truncate(TOP);

    let top_artists = artists(&song_stats);
    let top_albums = albums(&song_stats);

    let mut sources: Vec<(Source, u32)> = sources.into_iter().collect();
    sources.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| Source::ALL.iter().position(|s| *s == a.0).cmp(&Source::ALL.iter().position(|s| *s == b.0))));

    let (longest, current) = streaks(&active, first_day);
    let (grain, ribbon) = ribbon(&daily, first_day);
    let leads = leads(songs, &plays, &ribbon);
    song_stats.truncate(TOP);
    Stats {
        period,
        scope,
        first_day,
        last_day,
        total,
        skipped,
        songs: songs_played,
        songs_through,
        active_days: active.iter().filter(|a| **a).count() as u32,
        daily,
        longest,
        current,
        grain,
        ribbon,
        leads,
        before_ms,
        heat,
        hours,
        sources,
        top_songs: song_stats,
        top_artists,
        top_albums,
        heard_through,
    }
}

/// The longest run of days with listening, and the run up to the last day (or the one before
/// it, which may just not have started yet).
pub fn streaks(active: &[bool], first_day: i64) -> (Streak, u32) {
    let mut longest = Streak::default();
    let mut run = 0u32;
    for (i, &on) in active.iter().enumerate() {
        run = if on { run + 1 } else { 0 };
        if run > longest.days {
            longest = Streak { days: run, start: first_day + i as i64 + 1 - i64::from(run) };
        }
    }
    let up_to = |end: usize| active[..end].iter().rev().take_while(|a| **a).count() as u32;
    let current = match active.last() {
        Some(true) => up_to(active.len()),
        Some(false) => up_to(active.len() - 1),
        None => 0,
    };
    (longest, current)
}

/// The ribbon's bars: a day each over two months or less, a week each up to a bit more than
/// a year, else a calendar month each.
pub fn ribbon(daily: &[u64], first_day: i64) -> (Grain, Vec<Bucket>) {
    let last = first_day + daily.len() as i64 - 1;
    let heard = |from: i64, to: i64| -> u64 { (from.max(first_day)..=to.min(last)).map(|d| daily[(d - first_day) as usize]).sum() };
    let grain = match daily.len() {
        0..=62 => Grain::Day,
        63..=400 => Grain::Week,
        _ => Grain::Month,
    };
    let mut out = Vec::new();
    match grain {
        Grain::Day => out.extend((first_day..=last).map(|d| Bucket { start: d, end: d, heard_ms: heard(d, d) })),
        // Ending on the last day, so the newest bar is a whole week.
        Grain::Week => {
            let mut end = last;
            while end >= first_day {
                let start = (end - 6).max(first_day);
                out.push(Bucket { start, end, heard_ms: heard(start, end) });
                end = start - 1;
            }
            out.reverse();
        }
        Grain::Month => {
            let mut start = first_day;
            while start <= last {
                let (y, m, _) = civil_from_days(start);
                let next = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
                let end = (next - 1).min(last);
                out.push(Bucket { start, end, heard_ms: heard(start, end) });
                start = next;
            }
        }
    }
    (grain, out)
}

/// What each of `buckets` had the most heard time of. Its cover is the one of the song
/// heard most from it there.
fn leads(songs: &[SongInfo], plays: &[&Play], buckets: &[Bucket]) -> Vec<Option<Lead>> {
    let mut heard: Vec<HashMap<usize, u64>> = vec![HashMap::new(); buckets.len()];
    for p in plays.iter().filter(|p| p.heard_ms > 0 && !songs[p.song].hidden) {
        let i = buckets.partition_point(|b| b.end < p.day());
        if let Some(h) = heard.get_mut(i) {
            *h.entry(p.song).or_default() += p.heard_ms;
        }
    }
    let lead = |h: HashMap<usize, u64>| {
        let mut by_time: Vec<(usize, u64)> = h.into_iter().collect();
        by_time.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| songs[a.0].id.cmp(&songs[b.0].id)));
        let mut found: Vec<Lead> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for (i, ms) in by_time {
            let song = &songs[i];
            let (key, name, album_id) = match &song.album {
                Some((id, name)) => (artist_key(id, name), name, id.clone()),
                None => (format!("song {}", song.id), &song.title, None),
            };
            match at.entry(key) {
                Entry::Occupied(e) => found[*e.get()].heard_ms += ms,
                Entry::Vacant(e) => {
                    e.insert(found.len());
                    let artist = song.artists.first().map(|a| a.1.clone()).unwrap_or_default();
                    found.push(Lead { name: name.clone(), artist, album_id, art: song.art.clone(), heard_ms: ms });
                }
            }
        }
        // The first of equals: the one with the song heard most.
        found.into_iter().reduce(|a, b| if b.heard_ms > a.heard_ms { b } else { a })
    };
    heard.into_iter().map(lead).collect()
}

fn artist_key(id: &Option<String>, name: &str) -> String {
    id.clone().unwrap_or_else(|| name.to_lowercase())
}

/// Every artist on a song gets its plays.
fn artists(songs: &[SongStat]) -> Vec<ArtistStat> {
    let mut by: HashMap<String, ArtistStat> = HashMap::new();
    // `songs` is ranked, so an artist's first song is its top song.
    for s in songs {
        for (id, name) in &s.song.artists {
            let a = by.entry(artist_key(id, name)).or_insert_with(|| ArtistStat {
                id: id.clone(),
                name: name.clone(),
                tally: Tally::default(),
                art: s.song.art.clone(),
                top_song: Some((s.song.title.clone(), s.tally.counted)),
                songs: 0,
            });
            a.songs += 1;
            let t = &mut a.tally;
            t.plays += s.tally.plays;
            t.counted += s.tally.counted;
            t.heard_ms += s.tally.heard_ms;
            t.done += s.tally.done;
            t.ended += s.tally.ended;
        }
    }
    let mut out: Vec<ArtistStat> = by.into_values().collect();
    out.sort_by(|a, b| b.tally.rank().cmp(&a.tally.rank()).then_with(|| a.name.cmp(&b.name)));
    out.truncate(TOP);
    out
}

fn albums(songs: &[SongStat]) -> Vec<AlbumStat> {
    let mut by: HashMap<String, AlbumStat> = HashMap::new();
    for s in songs {
        let Some((id, name)) = &s.song.album else { continue };
        let a = by.entry(artist_key(id, name)).or_insert_with(|| AlbumStat {
            id: id.clone(),
            name: name.clone(),
            artist: s.song.artists.first().map(|a| a.1.clone()).unwrap_or_default(),
            art: s.song.art.clone(),
            tally: Tally::default(),
            songs: 0,
            songs_through: 0,
        });
        a.songs += 1;
        a.songs_through += u32::from(s.tally.done > 0);
        let t = &mut a.tally;
        t.plays += s.tally.plays;
        t.counted += s.tally.counted;
        t.heard_ms += s.tally.heard_ms;
        t.done += s.tally.done;
        t.ended += s.tally.ended;
    }
    let mut out: Vec<AlbumStat> = by.into_values().collect();
    out.sort_by(|a, b| b.tally.rank().cmp(&a.tally.rank()).then_with(|| a.name.cmp(&b.name)));
    out.truncate(TOP);
    out
}

// ------------------------------------------------------------------ reading

/// What to work out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub period: Period,
    pub scope: Scope,
    /// The history's key for the account signed in, None signed out or for everyone's plays.
    pub account: Option<String>,
    /// Artists hidden in the app, by channel id.
    pub hidden: Vec<String>,
}

/// Read the plays a request wants and add them up. `today` is in days since 1970, here.
pub fn load(dir: &Path, req: &Request, today: i64) -> anyhow::Result<Stats> {
    // The writer updates the history to the current schema right after launch: wait for it
    // rather than fail, so Recap doesn't show an error it would keep for its fresh spell.
    let db = {
        let mut tries = 0;
        loop {
            match crate::history::open_read(dir) {
                Err(e) if e.downcast_ref::<crate::history::Migrating>().is_some() && tries < 20 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(100));
                }
                out => break out?,
            }
        }
    };
    let Some(db) = db else {
        return Ok(compute(&[], &[], req.period, req.scope, today));
    };
    // Back over the stretch before too, to compare with it, and a play on or before its
    // first day, which says the history covers it.
    let first = before(req.period, today).map_or(i64::MIN, |b| b.0);
    let every_account = req.scope == Scope::Computer;
    let since = if req.period == Period::All {
        i64::MIN
    } else {
        // A play is on a day where it was heard: the earliest one on `first` started this
        // much before it in UTC.
        let start = first * DAY_MS - MAX_OFFSET_MS;
        let earlier: Option<i64> = db.query_row(
            "SELECT max(started_ms) FROM plays WHERE started_ms < ?1 AND (?2 OR account IS ?3)",
            rusqlite::params![start, every_account, req.account],
            |r| r.get(0),
        )?;
        earlier.unwrap_or(start)
    };

    let mut q = db.prepare(
        "SELECT p.song_id, p.started_ms, p.utc_offset_min, p.heard_ms, coalesce(p.length_ms, s.length_ms), p.ended, p.context
         FROM plays p LEFT JOIN songs s ON s.id = p.song_id
         WHERE p.started_ms >= ?1 AND (?2 OR p.account IS ?3)
         ORDER BY p.started_ms",
    )?;
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut plays = Vec::new();
    let mut rows = q.query(rusqlite::params![since, every_account, req.account])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let next = index.len();
        let song = *index.entry(id).or_insert(next);
        let length: Option<i64> = r.get(4)?;
        let ended: String = r.get(5)?;
        let context: Option<String> = r.get(6)?;
        plays.push(Play {
            song,
            started_ms: r.get(1)?,
            offset_min: r.get(2)?,
            heard_ms: r.get::<_, i64>(3)?.max(0) as u64,
            length_ms: length.filter(|l| *l > 0).map(|l| l as u64),
            ended: Ended::parse(&ended),
            source: Source::parse(context.as_deref()),
        });
    }
    drop(rows);

    let mut songs = vec![SongInfo::default(); index.len()];
    for (id, &i) in &index {
        songs[i].id.clone_from(id);
    }
    let mut q = db.prepare("SELECT id, title, album_id, album, length_ms, art FROM songs")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let Some(&i) = index.get(&id) else { continue };
        let album: Option<String> = r.get(3)?;
        let album_id: Option<String> = r.get(2)?;
        let length: Option<i64> = r.get(4)?;
        songs[i] = SongInfo {
            id,
            title: r.get(1)?,
            artists: Vec::new(),
            album: album.map(|a| (album_id, a)),
            length_ms: length.filter(|l| *l > 0).map(|l| l as u64),
            art: r.get(5)?,
            hidden: false,
        };
    }
    drop(rows);
    let mut q = db.prepare("SELECT song_id, artist_id, name FROM song_artists ORDER BY song_id, pos")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        if let Some(&i) = index.get(&id) {
            let artist: Option<String> = r.get(1)?;
            songs[i].hidden |= artist.as_ref().is_some_and(|a| req.hidden.contains(a));
            songs[i].artists.push((artist, r.get(2)?));
        }
    }
    Ok(compute(&songs, &plays, req.period, req.scope, today))
}

/// The UI's side: has stats worked out on another thread, one request at a time, and keeps
/// the latest.
pub struct Loader {
    dir: PathBuf,
    tx: Sender<(u64, Request, Result<Stats, String>)>,
    rx: Receiver<(u64, Request, Result<Stats, String>)>,
    sent: u64,
    got: u64,
    asked: Option<Request>,
    asked_at: Option<Instant>,
    pub stats: Option<Arc<Stats>>,
    /// What `stats` is for.
    pub shown: Option<Request>,
    pub error: Option<String>,
}

impl Loader {
    pub fn new(dir: &Path) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self { dir: dir.to_owned(), tx, rx, sent: 0, got: 0, asked: None, asked_at: None, stats: None, shown: None, error: None }
    }

    /// Take in what came, and ask for `req` unless it was asked for less than `fresh` ago.
    pub fn update(&mut self, ctx: &egui::Context, req: Request, fresh: Duration) {
        // Never someone else's plays, not even until their own are there.
        if req.scope == Scope::Account && self.shown.as_ref().is_some_and(|s| s.scope != Scope::Account || s.account != req.account) {
            (self.stats, self.shown) = (None, None);
        }
        self.poll(&req);
        // The one under way first: switching quickly would start a thread for every step.
        if self.loading() {
            return;
        }
        if self.asked.as_ref() == Some(&req) && self.asked_at.is_some_and(|t| t.elapsed() < fresh) {
            return;
        }
        self.sent += 1;
        let (n, tx, dir, ctx) = (self.sent, self.tx.clone(), self.dir.clone(), ctx.clone());
        self.asked = Some(req.clone());
        self.asked_at = Some(Instant::now());
        let spawned = std::thread::Builder::new().name("recap".into()).spawn(move || {
            let now = crate::unix_ms() as i64;
            let today = today(now, crate::ytmapi::utc_offset_minutes());
            let out = load(&dir, &req, today).map_err(|e| {
                if e.downcast_ref::<crate::history::Migrating>().is_some() {
                    crate::tr!("recap-history-updating").to_owned()
                } else {
                    format!("{e:#}")
                }
            });
            if let Err(e) = &out {
                log::warn!("recap: couldn't read the history: {e}");
            }
            let _ = tx.send((n, req, out));
            ctx.request_repaint();
        });
        if let Err(e) = spawned {
            log::warn!("recap: couldn't start its thread: {e}");
            self.got = self.sent;
        }
    }

    fn poll(&mut self, wanted: &Request) {
        while let Ok((n, req, out)) = self.rx.try_recv() {
            if n <= self.got {
                continue;
            }
            self.got = n;
            // Something else was chosen since.
            if req != *wanted {
                continue;
            }
            match out {
                Ok(s) => {
                    self.stats = Some(Arc::new(s));
                    self.shown = Some(req);
                    self.error = None;
                }
                Err(e) => {
                    if self.shown.as_ref() != Some(wanted) {
                        (self.stats, self.shown) = (None, None);
                    }
                    self.error = Some(e);
                }
            }
        }
    }

    /// The history was cleared: nothing read before counts, on its way or here.
    pub fn forget(&mut self) {
        self.got = self.sent;
        self.asked = None;
        (self.stats, self.shown, self.error) = (None, None, None);
    }

    pub fn loading(&self) -> bool {
        self.got < self.sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str, artists: &[&str], album: Option<&str>, length_s: u64) -> SongInfo {
        SongInfo {
            id: id.into(),
            title: format!("Song {id}"),
            artists: artists.iter().map(|a| (Some(format!("UC{a}")), (*a).to_owned())).collect(),
            album: album.map(|a| (Some(format!("MPRE{a}")), a.to_owned())),
            length_ms: Some(length_s * 1000),
            art: Some(format!("https://example.com/{id}.jpg")),
            hidden: false,
        }
    }

    /// A play at `(day, hour)` local time in UTC+`offset_h`, `heard_s` heard.
    fn play(song: usize, (day, hour, offset_h): (i64, i64, i32), heard_s: u64, length_s: u64, ended: Ended, source: Source) -> Play {
        Play {
            song,
            started_ms: day * DAY_MS + hour * HOUR_MS - i64::from(offset_h) * HOUR_MS,
            offset_min: offset_h * 60,
            heard_ms: heard_s * 1000,
            length_ms: Some(length_s * 1000),
            ended,
            source,
        }
    }

    #[test]
    fn dates_go_both_ways() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(civil_from_days(days_from_civil(2026, 12, 19)), (2026, 12, 19));
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        // 2026-12-19 is a Saturday.
        assert_eq!(weekday(days_from_civil(2026, 12, 19)), 5);
        assert_eq!(weekday(0), 3);
    }

    #[test]
    fn periods_cover_their_days() {
        let today = days_from_civil(2026, 3, 10);
        assert_eq!(range(Period::Week, today, None), (today - 6, today));
        assert_eq!(range(Period::Month, today, None), (today - 29, today));
        assert_eq!(range(Period::Year, today, None), (days_from_civil(2026, 1, 1), today));
        assert_eq!(range(Period::All, today, Some(today - 400)), (today - 400, today));
        assert_eq!(range(Period::All, today, None), (today, today));
    }

    #[test]
    fn days_and_hours_are_where_the_play_was_heard() {
        let day = days_from_civil(2026, 6, 1);
        // 23:30 in Tokyo is 14:30 UTC the same day; 01:00 in New York is 05:00 UTC.
        let tokyo = play(0, (day, 23, 9), 60, 200, Ended::Done, Source::Album);
        assert_eq!((tokyo.day(), tokyo.hour()), (day, 23));
        let ny = play(0, (day, 1, -4), 60, 200, Ended::Done, Source::Album);
        assert_eq!((ny.day(), ny.hour()), (day, 1));
        assert_eq!(ny.started_ms, day * DAY_MS + 5 * HOUR_MS);
    }

    #[test]
    fn nothing_played_has_no_nan_and_no_streak() {
        let s = compute(&[], &[], Period::Month, Scope::Account, 20_000);
        assert!(s.is_empty());
        assert_eq!(s.days(), 30);
        assert_eq!((s.finish_rate(), s.skip_rate()), (0.0, 0.0));
        assert_eq!((s.late_share(), s.day_share(), s.top_artist_share()), (0.0, 0.0, 0.0));
        assert_eq!((s.daily_average_ms(), s.heat_max()), (0, 0));
        assert_eq!((s.peak_hour(), s.peak_window(), s.busiest_day()), (None, None, None));
        assert_eq!((s.longest, s.current), (Streak::default(), 0));
        assert_eq!(s.ribbon.len(), 30);
        assert!(s.top_songs.is_empty() && s.top_artists.is_empty() && s.sources.is_empty());
        let all = compute(&[], &[], Period::All, Scope::Computer, 20_000);
        assert_eq!(all.days(), 1);
    }

    #[test]
    fn plays_add_up_the_historys_way() {
        let today = days_from_civil(2026, 12, 19);
        let songs = vec![info("a", &["Caribou"], Some("Suddenly"), 200), info("b", &["Four Tet", "Caribou"], None, 300), info("c", &["Jamie xx"], Some("In Colour"), 20)];
        let plays = vec![
            play(0, (today, 23, 1), 200, 200, Ended::Done, Source::Album),
            play(0, (today - 1, 22, 1), 200, 200, Ended::Done, Source::Album),
            play(0, (today - 2, 9, 1), 120, 200, Ended::Changed, Source::Playlist),
            // A skip: changed within 30 seconds.
            play(1, (today, 10, 1), 10, 300, Ended::Changed, Source::Queue),
            // Moved on later, counted (half heard).
            play(1, (today - 5, 10, 1), 160, 300, Ended::Changed, Source::Queue),
            // Too short to count, however much of it was heard.
            play(2, (today, 11, 1), 20, 20, Ended::Done, Source::Other),
            // Still playing: heard time and plays, but no rates.
            play(2, (today, 12, 1), 5, 20, Ended::Open, Source::Other),
            // Before the week.
            play(0, (today - 7, 10, 1), 200, 200, Ended::Done, Source::Album),
        ];
        let s = compute(&songs, &plays, Period::Week, Scope::Account, today);
        assert_eq!(s.total.plays, 7);
        assert_eq!(s.total.counted, 4);
        assert_eq!(s.total.heard_ms, (200 + 200 + 120 + 10 + 160 + 20 + 5) * 1000);
        assert_eq!((s.total.done, s.total.ended, s.skipped), (3, 6, 1));
        assert_eq!(s.finish_rate(), 0.5);
        assert!((s.skip_rate() - 1.0 / 6.0).abs() < 1e-6);
        assert_eq!((s.songs, s.songs_through), (3, 2));

        assert_eq!(s.top_songs[0].song.id, "a");
        assert_eq!(s.top_songs[0].tally.counted, 3);
        assert_eq!(s.top_songs[1].song.id, "b");
        // Caribou has both of its songs' plays, Four Tet only the one.
        assert_eq!(s.top_artists[0].name, "Caribou");
        assert_eq!(s.top_artists[0].tally.counted, 4);
        assert_eq!(s.top_artists[0].songs, 2);
        assert_eq!(s.top_artists[0].top_song, Some(("Song a".into(), 3)));
        assert_eq!(s.top_albums[0].name, "Suddenly");
        assert_eq!((s.top_albums[0].songs, s.top_albums[0].songs_through), (1, 1));
        // Played three times, but not to the end every time.
        assert!(s.heard_through.is_empty());

        assert_eq!(s.sources[0], (Source::Album, 2));
        assert_eq!(s.sources.iter().map(|x| x.1).sum::<u32>(), 7);
    }

    #[test]
    fn heard_through_wants_three_plays_all_finished() {
        let today = 20_000;
        let songs = vec![info("a", &["A"], None, 200), info("b", &["B"], None, 200)];
        let mut plays: Vec<Play> = (0..4).map(|d| play(0, (today - d, 10, 0), 200, 200, Ended::Done, Source::Album)).collect();
        plays.extend((0..2).map(|d| play(1, (today - d, 10, 0), 200, 200, Ended::Done, Source::Album)));
        let s = compute(&songs, &plays, Period::Week, Scope::Account, today);
        assert_eq!(s.heard_through.len(), 1);
        assert_eq!(s.heard_through[0].song.id, "a");
        assert_eq!(s.heard_through[0].tally.plays, 4);
    }

    #[test]
    fn streaks_count_days_in_a_row() {
        let on = |s: &str| s.chars().map(|c| c == '#').collect::<Vec<_>>();
        assert_eq!(streaks(&on("##.###.#"), 100), (Streak { days: 3, start: 103 }, 1));
        // Today has nothing yet: the run up to yesterday still counts.
        assert_eq!(streaks(&on(".####."), 0), (Streak { days: 4, start: 1 }, 4));
        assert_eq!(streaks(&on("#..."), 0), (Streak { days: 1, start: 0 }, 0));
        assert_eq!(streaks(&[], 0), (Streak::default(), 0));
        // The first of two equally long runs.
        assert_eq!(streaks(&on("##.##"), 0).0, Streak { days: 2, start: 0 });
    }

    #[test]
    fn heatmap_and_hours_follow_local_time() {
        let monday = days_from_civil(2026, 12, 14);
        let songs = vec![info("a", &["A"], None, 200)];
        let plays = vec![
            play(0, (monday, 23, 9), 100, 200, Ended::Done, Source::Album),
            play(0, (monday, 23, -5), 50, 200, Ended::Done, Source::Album),
            play(0, (monday + 6, 0, 0), 30, 200, Ended::Done, Source::Album),
            play(0, (monday + 2, 9, 0), 40, 200, Ended::Done, Source::Album),
        ];
        let s = compute(&songs, &plays, Period::Week, Scope::Account, monday + 6);
        // Heard for too little of the song to count, and still time heard.
        assert_eq!(s.heat[0][23], Cell { plays: 1, heard_ms: 150_000 });
        // Too short to count, and still time heard.
        assert_eq!(s.heat[6][0], Cell { plays: 0, heard_ms: 30_000 });
        assert_eq!(s.heat_max(), 150_000);
        assert_eq!(s.peak_hour(), Some(23));
        // 10 PM to 1 AM: across midnight.
        assert_eq!(s.peak_window(), Some(22));
        assert!((s.late_share() - 180.0 / 220.0).abs() < 1e-6);
        assert!((s.day_share() - 40.0 / 220.0).abs() < 1e-6);
        assert_eq!(s.active_days, 3);
        assert_eq!(s.busiest_day(), Some((monday, 150_000)));
    }

    #[test]
    fn a_period_is_compared_with_the_stretch_before_it() {
        let today = days_from_civil(2026, 3, 10);
        assert_eq!(before(Period::Week, today), Some((today - 13, today - 7)));
        assert_eq!(before(Period::Month, today), Some((today - 59, today - 30)));
        assert_eq!(before(Period::Year, today), Some((days_from_civil(2025, 1, 1), days_from_civil(2025, 3, 10))));
        assert_eq!(before(Period::All, today), None);
        let leap_day = days_from_civil(2028, 2, 29);
        assert_eq!(before(Period::Year, leap_day), Some((days_from_civil(2027, 1, 1), days_from_civil(2027, 2, 28))));

        let songs = vec![info("a", &["A"], None, 200)];
        let on = |d: i64, s: u64| play(0, (d, 12, 0), s, 200, Ended::Done, Source::Album);
        let mut plays = vec![on(today - 7, 50), on(today - 12, 30), on(today, 100)];
        // Nothing from the stretch's first day or before: the history may start inside it.
        assert_eq!(compute(&songs, &plays, Period::Week, Scope::Account, today).before_ms, None);
        plays.push(on(today - 40, 200));
        let s = compute(&songs, &plays, Period::Week, Scope::Account, today);
        assert_eq!((s.before_ms, s.total.heard_ms), (Some(80_000), 100_000));
    }

    #[test]
    fn each_bar_leads_with_its_most_heard_album() {
        let today = 20_000;
        let songs = vec![info("a", &["A"], Some("One"), 200), info("b", &["A"], Some("One"), 200), info("c", &["C"], Some("Two"), 300), info("d", &["D"], None, 300)];
        let on = |song: usize, d: i64, s: u64| play(song, (d, 12, 0), s, 300, Ended::Done, Source::Album);
        // One's two songs together beat Two's longer one.
        let plays = vec![on(0, today, 120), on(1, today, 150), on(2, today, 200), on(3, today - 1, 90)];
        let s = compute(&songs, &plays, Period::Week, Scope::Account, today);
        assert_eq!(s.leads.len(), s.ribbon.len());
        let last = s.leads[6].as_ref().unwrap();
        assert_eq!((last.name.as_str(), last.heard_ms), ("One", 270_000));
        assert_eq!(last.art, songs[1].art);
        let single = s.leads[5].as_ref().unwrap();
        assert_eq!((single.name.as_str(), single.album_id.as_ref()), ("Song d", None));
        assert!(s.leads[..5].iter().all(Option::is_none));
    }

    #[test]
    fn the_ribbon_fits_its_period() {
        let (g, b) = ribbon(&[1; 30], 1000);
        assert_eq!((g, b.len()), (Grain::Day, 30));
        let (g, b) = ribbon(&[1; 100], 1000);
        assert_eq!(g, Grain::Week);
        assert_eq!(b.last().unwrap(), &Bucket { start: 1093, end: 1099, heard_ms: 7 });
        assert_eq!(b.first().unwrap().start, 1000);
        assert_eq!(b.iter().map(|b| b.heard_ms).sum::<u64>(), 100);
        let first = days_from_civil(2024, 1, 15);
        let (g, b) = ribbon(&vec![1; 500], first);
        assert_eq!(g, Grain::Month);
        assert_eq!(b[0], Bucket { start: first, end: days_from_civil(2024, 1, 31), heard_ms: 17 });
        assert_eq!(b[1].start, days_from_civil(2024, 2, 1));
        assert_eq!(b.iter().map(|b| b.heard_ms).sum::<u64>(), 500);
    }

    #[test]
    fn the_top_artists_share_is_of_the_time_heard() {
        let today = 20_000;
        let songs = vec![info("a", &["A"], None, 200), info("b", &["B"], None, 200)];
        let mut plays: Vec<Play> = (0..5).map(|d| play(0, (today - d, 10, 0), 150, 200, Ended::Done, Source::Album)).collect();
        plays.push(play(1, (today, 10, 0), 250, 200, Ended::Done, Source::Album));
        let s = compute(&songs, &plays, Period::Week, Scope::Account, today);
        assert!((s.top_artist_share() - 0.75).abs() < 1e-6);
    }

    #[test]
    fn a_song_saved_without_a_length_takes_its_plays() {
        let today = 20_000;
        let mut songs = vec![info("a", &["A"], None, 0), info("b", &["B"], None, 100)];
        songs[0].length_ms = None;
        let plays = vec![play(0, (today, 10, 0), 240, 240, Ended::Done, Source::Album), play(1, (today, 11, 0), 100, 100, Ended::Done, Source::Album)];
        let s = compute(&songs, &plays, Period::Week, Scope::Account, today);
        assert_eq!(s.top_songs[0].song.length_ms, Some(240_000));
    }

    #[test]
    fn the_loader_keeps_only_what_is_still_wanted() {
        let mut l = Loader::new(Path::new("."));
        let req = |period, account: &str| Request { period, scope: Scope::Account, account: Some(account.into()), hidden: Vec::new() };
        let answer = |l: &mut Loader, r: &Request| {
            l.sent += 1;
            l.tx.send((l.sent, r.clone(), Ok(compute(&[], &[], r.period, r.scope, 20_000)))).unwrap();
        };
        let (week, year) = (req(Period::Week, "me"), req(Period::Year, "me"));
        answer(&mut l, &week);
        l.poll(&year);
        assert!(l.stats.is_none() && !l.loading());
        answer(&mut l, &year);
        l.poll(&year);
        assert_eq!(l.shown.as_ref(), Some(&year));
        // Cleared with an answer on its way.
        answer(&mut l, &year);
        l.forget();
        l.poll(&year);
        assert!(l.stats.is_none() && l.shown.is_none());
        // Everyone's plays go at once when only one account's are wanted.
        let everyone = Request { period: Period::Year, scope: Scope::Computer, account: None, hidden: Vec::new() };
        answer(&mut l, &everyone);
        l.poll(&everyone);
        assert!(l.stats.is_some());
        l.update(&egui::Context::default(), year, Duration::ZERO);
        assert!(l.stats.is_none() && l.shown.is_none());
    }

    #[test]
    fn reads_the_scope_and_period_from_the_file() {
        let dir = std::env::temp_dir().join(format!("ytm-recap-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let today = days_from_civil(2026, 12, 19);
        let req = |period, scope, account: Option<&str>| Request { period, scope, account: account.map(Into::into), hidden: Vec::new() };
        // No history yet: empty, not an error.
        assert!(load(&dir, &req(Period::Week, Scope::Account, None), today).unwrap().is_empty());

        let db = crate::history::open_for_tests(&dir);
        db.execute_batch(
            "INSERT INTO songs (id, title, album_id, album, length_ms, art) VALUES ('a', 'Sun', 'MPa', 'Swim', 200000, 'https://x/a'), ('b', 'Moon', NULL, NULL, NULL, NULL);
             INSERT INTO song_artists (song_id, pos, artist_id, name) VALUES ('a', 0, 'UC1', 'Caribou'), ('a', 1, NULL, 'Daphni'), ('b', 0, 'UC2', 'Four Tet');",
        )
        .unwrap();
        let add = |song: &str, account: Option<&str>, day: i64, heard_s: i64, ended: &str, ctx: Option<&str>| {
            db.execute(
                "INSERT INTO plays (song_id, account, started_ms, utc_offset_min, heard_ms, length_ms, ended, context) VALUES (?1, ?2, ?3, 60, ?4, NULL, ?5, ?6)",
                rusqlite::params![song, account, day * DAY_MS + 9 * HOUR_MS, heard_s * 1000, ended, ctx],
            )
            .unwrap();
        };
        add("a", Some("me"), today, 200, "done", Some("album"));
        add("a", Some("me"), today - 3, 150, "changed", Some("playlist"));
        add("b", Some("other"), today, 300, "stopped", None);
        add("b", None, today - 1, 260, "done", Some("downloads"));
        add("a", Some("me"), today - 40, 200, "done", Some("album"));

        let mine = load(&dir, &req(Period::Week, Scope::Account, Some("me")), today).unwrap();
        assert_eq!((mine.total.plays, mine.total.counted), (2, 2));
        assert_eq!(mine.top_songs[0].song.artists, vec![(Some("UC1".into()), "Caribou".into()), (None, "Daphni".into())]);
        assert_eq!(mine.top_songs[0].song.album, Some((Some("MPa".into()), "Swim".into())));
        assert_eq!(mine.top_artists.len(), 2);
        let signed_out = load(&dir, &req(Period::Week, Scope::Account, None), today).unwrap();
        assert_eq!(signed_out.total.plays, 1);
        assert_eq!(signed_out.sources, vec![(Source::Downloads, 1)]);
        // A song of unknown length counts after four minutes.
        assert_eq!(signed_out.total.counted, 1);
        let everyone = load(&dir, &req(Period::Week, Scope::Computer, Some("me")), today).unwrap();
        assert_eq!(everyone.total.plays, 4);
        let all = load(&dir, &req(Period::All, Scope::Account, Some("me")), today).unwrap();
        assert_eq!((all.total.plays, all.first_day), (3, today - 40));
        // A hidden artist's songs are left out of the lists, not of the totals.
        let hiding = Request { hidden: vec!["UC1".into()], ..req(Period::Week, Scope::Computer, None) };
        let hiding = load(&dir, &hiding, today).unwrap();
        assert_eq!((hiding.total.plays, hiding.songs), (4, 2));
        assert_eq!(hiding.top_songs.iter().map(|s| s.song.id.as_str()).collect::<Vec<_>>(), ["b"]);
        assert_eq!(hiding.top_artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Four Tet"]);
        assert!(hiding.top_albums.is_empty());
        assert!(hiding.leads.iter().flatten().all(|l| l.name == "Moon"));
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
