//! Keeping a transferred playlist in step with Spotify.
//!
//! A finished transfer can leave a [`Link`]: this Spotify playlist feeds that YouTube
//! Music playlist. A check reads the Spotify playlist again, matches the songs that are
//! new since the last one, and adds the sure matches; doubtful ones wait for a review
//! and hold nothing up. Songs already seen are never added again, so one removed on the
//! YouTube Music side stays removed.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use futures_util::{StreamExt, stream};

use super::spotify::{self, Source, Track};
use super::{CONCURRENCY, Dest, PLAYLIST_MAX, Search, Transfer, best, candidates, retry, search_song, signed_out};
use crate::ytm;
use crate::ytmapi::Api;

const LINK_VERSION: u32 = 1;
const HOUR: u64 = 3600;

/// When synced playlists are checked without being asked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Auto {
    Off,
    /// Once each time the app starts.
    Start,
    /// At the start, then every six hours while the app stays open.
    Hours,
}

impl Auto {
    pub const ALL: [Auto; 3] = [Auto::Off, Auto::Start, Auto::Hours];

    fn key(self) -> &'static str {
        match self {
            Auto::Off => "off",
            Auto::Start => "start",
            Auto::Hours => "6h",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Auto::Off => crate::tr!("sync-auto-off"),
            Auto::Start => crate::tr!("sync-auto-start"),
            Auto::Hours => crate::tr!("sync-auto-hours"),
        }
    }
}

/// Why a link's checks fail, when it's for the user to put right.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Problem {
    /// The Spotify sign-in is gone or expired, and this playlist needs one.
    SpotifySignIn,
    /// Spotify no longer has the playlist, or it was made private.
    Unreadable,
    /// The YouTube Music playlist was deleted.
    PlaylistGone,
}

/// A link as its row shows it, without its songs.
#[derive(Clone)]
pub struct Row {
    pub key: String,
    pub name: String,
    pub art: Option<String>,
    pub liked: bool,
    /// The playlist to open (its newest part), when it goes to one; and every part.
    pub playlist: Option<String>,
    pub parts: Vec<String>,
    pub account: (String, String),
    pub songs: usize,
    pub to_review: usize,
    pub last_checked: Option<u64>,
    pub last_added: usize,
    pub last_removed: usize,
    /// Songs removed on Spotify are removed here too.
    pub remove: bool,
    pub problem: Option<Problem>,
    /// Shown once checks have failed three times running.
    pub error: Option<String>,
}

/// Where a link's songs go.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum LinkDest {
    /// The playlist's name, and its parts' IDs (more than one past 5,000 songs).
    Playlists { title: String, ids: Vec<String> },
    Liked,
}

/// One song of the Spotify playlist, as of the last check.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct LinkSong {
    pub track: Track,
    /// `Pending`: not searched yet (the search failed; the next check tries again).
    pub result: Search,
    /// The YouTube Music song this link put in the destination.
    #[serde(default)]
    pub added: Option<String>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Link {
    version: u32,
    /// Spotify playlist ID, or "liked".
    pub key: String,
    /// The Spotify playlist's name when last read.
    pub name: String,
    #[serde(default)]
    pub art: Option<String>,
    pub dest: LinkDest,
    /// The YouTube Music sign-in and channel the destination belongs to.
    pub account: (String, String),
    pub songs: Vec<LinkSong>,
    /// Unix seconds.
    #[serde(default)]
    pub last_checked: Option<u64>,
    /// Songs the last check added.
    #[serde(default)]
    pub last_added: usize,
    /// Why the last check failed.
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub problem: Option<Problem>,
    /// Take a song out of the playlist once it's gone from the Spotify one. Only songs
    /// this link added, and never from Liked Music.
    #[serde(default)]
    pub remove: bool,
    /// Songs the last check removed.
    #[serde(default)]
    pub last_removed: usize,
    /// Checks failed in a row.
    #[serde(default)]
    failures: u32,
    /// When a check last ran, whether or not it worked (Unix seconds).
    #[serde(default)]
    last_tried: Option<u64>,
}

impl Link {
    pub fn source(&self) -> Source {
        Source::parse_key(&self.key)
    }

    /// Songs with a doubtful match, waiting for a review.
    pub fn to_review(&self) -> usize {
        self.songs.iter().filter(|s| matches!(s.result, Search::Unsure(_)) && s.added.is_none()).count()
    }

    /// The playlist to open (its newest part), when it goes to one.
    pub fn playlist(&self) -> Option<&str> {
        match &self.dest {
            LinkDest::Playlists { ids, .. } => ids.last().map(String::as_str),
            LinkDest::Liked => None,
        }
    }

    fn row(&self) -> Row {
        Row {
            key: self.key.clone(),
            name: self.name.clone(),
            art: self.art.clone(),
            liked: self.dest == LinkDest::Liked,
            playlist: self.playlist().map(str::to_owned),
            parts: match &self.dest {
                LinkDest::Playlists { ids, .. } => ids.clone(),
                LinkDest::Liked => Vec::new(),
            },
            account: self.account.clone(),
            songs: self.songs.len(),
            to_review: self.to_review(),
            last_checked: self.last_checked,
            last_added: self.last_added,
            last_removed: self.last_removed,
            remove: self.remove,
            problem: self.problem,
            error: self.error.clone().filter(|_| self.failures >= 3),
        }
    }

    /// Whether a check is due without being asked for. A check that failed is tried
    /// again after an hour, then six, then once a day; one that needs the user (the
    /// playlist is gone on either side) waits for them.
    fn due(&self, auto: Auto, now: u64, started: u64) -> bool {
        if auto == Auto::Off || matches!(self.problem, Some(Problem::Unreadable | Problem::PlaylistGone)) {
            return false;
        }
        let last = self.last_tried.or(self.last_checked).unwrap_or(0);
        match (self.failures, auto) {
            (0, Auto::Start) => last < started,
            (0, _) => now >= last + 6 * HOUR,
            (1, _) => now >= last + HOUR,
            (2, _) => now >= last + 6 * HOUR,
            _ => now >= last + 24 * HOUR,
        }
    }
}

/// What a failed check says about the link, if it's for the user to put right.
fn problem(e: &anyhow::Error) -> Option<Problem> {
    e.chain().find_map(|c| {
        if c.is::<spotify::SignedOut>() {
            Some(Problem::SpotifySignIn)
        } else if c.is::<spotify::NotFound>() {
            Some(Problem::Unreadable)
        } else if c.is::<PlaylistGone>() {
            Some(Problem::PlaylistGone)
        } else {
            None
        }
    })
}

/// The YouTube Music playlist a link adds to is no longer there.
#[derive(Debug)]
struct PlaylistGone;

impl std::fmt::Display for PlaylistGone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::tr!("sync-playlist-gone"))
    }
}

impl std::error::Error for PlaylistGone {}

fn not_found(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<crate::ytmapi::ApiError>().is_some_and(|a| a.status == 404))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What tells one Spotify song from another: its URI, or for a song saved before those
/// were kept, its title, artists and length.
fn label(t: &Track) -> String {
    format!("{}|{}|{}", t.name.to_lowercase(), t.artist_line().to_lowercase(), t.duration.unwrap_or(0))
}

/// The link's songs after reading the playlist again, in Spotify's order: songs seen
/// before keep what's known about them (each copy of a song listed twice keeps its
/// own), new ones are `Pending`. Songs no longer on Spotify are left out.
fn carry_over(old: Vec<LinkSong>, read: Vec<Track>) -> (Vec<LinkSong>, Vec<LinkSong>) {
    let mut by_uri: HashMap<String, VecDeque<LinkSong>> = HashMap::new();
    let mut by_label: HashMap<String, VecDeque<LinkSong>> = HashMap::new();
    for song in old {
        match song.track.uri.clone() {
            Some(uri) => by_uri.entry(uri).or_default().push_back(song),
            None => by_label.entry(label(&song.track)).or_default().push_back(song),
        }
    }
    let songs = read
        .into_iter()
        .map(|track| {
            let seen = track.uri.as_ref().and_then(|u| by_uri.get_mut(u)?.pop_front()).or_else(|| by_label.get_mut(&label(&track))?.pop_front());
            match seen {
                Some(song) => LinkSong { track, ..song },
                None => LinkSong { track, result: Search::Pending, added: None },
            }
        })
        .collect();
    let gone = by_uri.into_values().chain(by_label.into_values()).flatten().collect();
    (songs, gone)
}

/// The songs to take out of the playlist: the ones this link added that are gone from
/// Spotify, unless a song still there goes to the same one.
fn to_remove(songs: &[LinkSong], gone: &[LinkSong]) -> HashSet<String> {
    let keep: HashSet<&str> = songs.iter().filter_map(|s| s.added.as_deref()).collect();
    gone.iter().filter_map(|s| s.added.clone()).filter(|id| !keep.contains(id.as_str())).collect()
}

impl Transfer {
    fn links_dir(&self) -> PathBuf {
        self.dir().join("links")
    }

    pub(super) fn load_links(&self) -> Vec<Link> {
        let Ok(dir) = std::fs::read_dir(self.links_dir()) else { return Vec::new() };
        let mut links: Vec<Link> = dir
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_slice::<Link>(&std::fs::read(e.path()).ok()?).ok())
            .filter(|l| l.version == LINK_VERSION)
            .collect();
        links.sort_by_key(|l| l.name.to_lowercase());
        *self.rows.lock().unwrap() = links.iter().map(Link::row).collect();
        let auto = std::fs::read_to_string(self.dir().join("sync")).ok();
        let auto = Auto::ALL.into_iter().find(|a| Some(a.key()) == auto.as_deref().map(str::trim)).unwrap_or(Auto::Hours);
        self.auto.store(auto as u8, Ordering::Relaxed);
        links
    }

    pub fn auto(&self) -> Auto {
        Auto::ALL[self.auto.load(Ordering::Relaxed) as usize % 3]
    }

    pub fn set_auto(&self, auto: Auto) {
        self.auto.store(auto as u8, Ordering::Relaxed);
        let write = std::fs::create_dir_all(self.dir()).and_then(|()| std::fs::write(self.dir().join("sync"), auto.key()));
        if let Err(e) = write {
            log::warn!("couldn't save how often synced playlists are checked: {e}");
        }
    }

    /// The links as their rows show them.
    pub fn rows(&self) -> Vec<Row> {
        self.rows.lock().unwrap().clone()
    }

    /// The first link of this account's that needs the user: songs to review, or a
    /// problem only they can put right.
    pub fn needs_you(&self, api: &Api) -> Option<Row> {
        let scope = Self::scope(api)?;
        self.rows.lock().unwrap().iter().find(|r| r.account == scope && (r.to_review > 0 || r.problem.is_some())).cloned()
    }

    /// "Added 4 songs to Road Trip", from checks that ran on their own; and why a check
    /// that was asked for failed.
    pub fn take_notices(&self) -> Vec<String> {
        std::mem::take(&mut self.notices.lock().unwrap())
    }

    /// Keep `link` (in place of the one for the same Spotify playlist) and write it.
    fn put_link(&self, link: Link) {
        let path = self.links_dir().join(format!("{}.json", link.key));
        let write = || -> Result<()> {
            std::fs::create_dir_all(self.links_dir())?;
            let tmp = path.with_extension("json.tmp");
            std::fs::write(&tmp, serde_json::to_vec(&link)?)?;
            std::fs::rename(&tmp, &path)?;
            Ok(())
        };
        if let Err(e) = write() {
            log::warn!("couldn't save the synced playlist: {e:#}");
        }
        let mut links = self.links.lock().unwrap();
        match links.iter_mut().find(|l| l.key == link.key) {
            Some(l) => *l = link,
            None => {
                links.push(link);
                links.sort_by_key(|l| l.name.to_lowercase());
            }
        }
        *self.rows.lock().unwrap() = links.iter().map(Link::row).collect();
    }

    pub fn link(&self, key: &str) -> Option<Link> {
        self.links.lock().unwrap().iter().find(|l| l.key == key).cloned()
    }

    /// The Spotify playlist being checked now.
    pub fn checking(&self) -> Option<String> {
        self.checking.lock().unwrap().clone()
    }

    /// Stop syncing: the YouTube Music playlist stays as it is.
    pub fn unlink(&self, key: &str) {
        let _ = std::fs::remove_file(self.links_dir().join(format!("{key}.json")));
        self.links.lock().unwrap().retain(|l| l.key != key);
        self.rows.lock().unwrap().retain(|r| r.key != key);
    }

    /// Whether songs removed on Spotify are removed from the link's playlist too. From
    /// the next check on: what's gone already stays.
    pub fn set_remove(&self, key: &str, on: bool) {
        if let Some(mut link) = self.link(key) {
            link.remove = on;
            self.put_link(link);
        }
    }

    /// The link that adds to this playlist, when it's this account's.
    pub fn row_for_playlist(&self, id: &str, api: &Api) -> Option<Row> {
        let scope = Self::scope(api)?;
        self.rows.lock().unwrap().iter().find(|r| r.account == scope && r.parts.iter().any(|p| p == id)).cloned()
    }

    /// Signed in to Spotify again: the links that were waiting for it are due at once.
    pub(super) fn spotify_signed_in(&self) {
        let waiting: Vec<Link> = self.links.lock().unwrap().iter().filter(|l| l.problem == Some(Problem::SpotifySignIn)).cloned().collect();
        for mut link in waiting {
            (link.problem, link.error, link.failures, link.last_tried) = (None, None, 0, None);
            self.put_link(link);
        }
    }

    /// Which sign-in and channel a link made now would belong to.
    pub(super) fn scope(api: &Api) -> Option<(String, String)> {
        let account = api.account()?;
        Some((account.cache_id().to_owned(), account.channel().unwrap_or_default().to_owned()))
    }

    /// The link is for the account signed in now.
    fn own_link(&self, link: &Link, api: &Api) -> bool {
        Self::scope(api).is_some_and(|s| s == link.account)
    }

    /// The row's link is for the account signed in now.
    pub fn own(row: &Row, api: &Api) -> bool {
        Self::scope(api).is_some_and(|s| s == row.account)
    }

    /// Take a link made with another sign-in over to this one (the same account signed
    /// in again gets a new sign-in ID).
    pub fn adopt_link(&self, key: &str, api: &Api) {
        if let (Some(mut link), Some(scope)) = (self.link(key), Self::scope(api)) {
            link.account = scope;
            (link.problem, link.error, link.failures) = (None, None, 0);
            self.put_link(link);
        }
    }

    /// A finished transfer becomes a link.
    pub(super) fn link_job(&self, api: &Api) {
        let Some(account) = Self::scope(api) else { return };
        let link = self.with_job(|j| {
            let dest = match &j.dest {
                Dest::Playlist(title) => LinkDest::Playlists { title: title.clone(), ids: j.created.clone() },
                Dest::Liked => LinkDest::Liked,
            };
            let songs = j.tracks.iter().zip(&j.results).map(|(t, r)| LinkSong { track: t.clone(), result: r.clone(), added: r.track().map(|t| t.id.clone()) }).collect();
            Link { version: LINK_VERSION, key: j.source.key().to_owned(), name: j.name.clone(), art: j.art.clone(), dest, account, songs, last_checked: Some(now()), last_added: 0, error: None, problem: None, remove: false, last_removed: 0, failures: 0, last_tried: None }
        });
        self.put_link(link);
    }

    /// A review of a link's doubtful songs is done: keep what was decided.
    pub(super) fn settle_review(&self, key: &str) {
        let Some(mut link) = self.link(key) else { return };
        let decided: Vec<(usize, Search)> = self.with_job(|j| j.link_songs.iter().copied().zip(j.results.iter().cloned()).collect());
        for (i, result) in decided {
            let Some(song) = link.songs.get_mut(i) else { continue };
            match result {
                // "Keep current pick" leaves it Unsure, and it was added.
                Search::Found(t) | Search::Unsure(t) => {
                    song.added = Some(t.id.clone());
                    song.result = Search::Found(t);
                }
                other => song.result = other,
            }
        }
        self.put_link(link);
    }

    /// Read the Spotify playlist again and add what's new. Runs on its own, beside
    /// whatever is playing; the link's row shows how it went.
    pub fn check_link(self: &Arc<Self>, rt: &crate::backend::Backend, key: &str) {
        let (this, api, key) = (self.clone(), rt.api(), key.to_owned());
        rt.spawn(async move { this.run_check(&api, &key, false).await });
    }

    /// One check, and what it leaves on the link. `asked`: the user pressed Check now;
    /// otherwise it's the schedule's, which says what it added and keeps quiet about a
    /// failure until it has failed three times.
    async fn run_check(&self, api: &Api, key: &str, scheduled: bool) {
        if self.running() {
            return;
        }
        {
            // One at a time.
            let mut checking = self.checking.lock().unwrap();
            if checking.is_some() {
                return;
            }
            *checking = Some(key.to_owned());
        }
        self.wake();
        let res = self.check(api, key).await;
        if let Some(mut link) = self.link(key) {
            link.last_tried = Some(now());
            match res {
                Ok(()) => {
                    (link.problem, link.error, link.failures) = (None, None, 0);
                    let to = match &link.dest {
                        LinkDest::Playlists { title, .. } => title.clone(),
                        LinkDest::Liked => crate::tr!("transfer-liked-songs").to_owned(),
                    };
                    if scheduled && link.last_added > 0 {
                        self.notices.lock().unwrap().push(crate::tr!("sync-notice", count = link.last_added, name = to.as_str()));
                    }
                    if scheduled && link.last_removed > 0 {
                        self.notices.lock().unwrap().push(crate::tr!("sync-notice-removed", count = link.last_removed, name = to.as_str()));
                    }
                }
                Err(e) => {
                    log::warn!("spotify sync: {e:#}");
                    link.problem = problem(&e);
                    link.failures += 1;
                    link.error = Some(e.to_string());
                    if !scheduled && link.problem.is_none() {
                        self.notices.lock().unwrap().push(e.to_string());
                    }
                }
            }
            self.put_link(link);
        }
        *self.checking.lock().unwrap() = None;
        self.wake();
    }

    /// Start checking the links on their own (see [`Auto`]). Once; the first check waits
    /// ten seconds so it doesn't compete with the app starting up.
    pub fn ensure_schedule(self: &Arc<Self>, rt: &crate::backend::Backend) {
        if self.scheduled.swap(true, Ordering::Relaxed) {
            return;
        }
        let (this, api, started) = (self.clone(), rt.api(), now());
        // Dev hook: YTM_SYNC_AFTER=<secs> is the wait before the first check.
        let first = std::env::var("YTM_SYNC_AFTER").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
        rt.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(first)).await;
            loop {
                let due = {
                    let (auto, at) = (this.auto(), now());
                    let links = this.links.lock().unwrap();
                    links.iter().find(|l| this.own_link(l, &api) && l.due(auto, at, started)).map(|l| l.key.clone())
                };
                match due.filter(|_| !this.running()) {
                    Some(key) => {
                        this.run_check(&api, &key, true).await;
                        // Not one straight after another.
                        tokio::time::sleep(std::time::Duration::from_secs(5 + now() % 7)).await;
                    }
                    None => tokio::time::sleep(std::time::Duration::from_secs(60)).await,
                }
            }
        });
    }

    async fn check(&self, api: &Api, key: &str) -> Result<()> {
        let mut link = self.link(key).context("no such synced playlist")?;
        let epoch = api.epoch();
        anyhow::ensure!(self.own_link(&link, api), crate::tr!("sync-error-other-account"));
        let source = link.source();
        let cookie = self.cookie();
        if cookie.is_none() && source == Source::Liked {
            return Err(anyhow::Error::new(spotify::SignedOut));
        }
        let client = spotify::Client::connect(cookie.as_deref(), &self.data_dir).await?;
        let playlist = match &source {
            Source::Playlist(id) => client.playlist(id, |_, _| {}).await?,
            Source::Liked => client.liked(|_, _| {}).await?,
        };
        if source != Source::Liked {
            link.name = playlist.name;
        }
        if playlist.art.is_some() {
            link.art = playlist.art;
        }
        // An empty answer for a playlist that had songs is more likely Spotify's mistake
        // than the user's doing, and would empty the playlist here.
        anyhow::ensure!(!(link.remove && playlist.tracks.is_empty() && !link.songs.is_empty()), crate::tr!("sync-error-empty"));
        let (songs, gone) = carry_over(std::mem::take(&mut link.songs), playlist.tracks);
        link.songs = songs;
        let dry = std::env::var_os("YTM_TRANSFER_DRY").is_some();

        // ---- take out what's gone from Spotify, first: if this fails, the link isn't
        // saved, and the next check finds the same songs gone
        let mut removed = 0;
        if link.remove && let LinkDest::Playlists { ids: parts, .. } = &link.dest {
            let mut drop = to_remove(&link.songs, &gone);
            if dry {
                removed = drop.len();
            } else if !drop.is_empty() {
                anyhow::ensure!(api.epoch() == epoch, crate::tr!("transfer-error-account-changed"));
                for part in parts {
                    let there = match retry(|| ytm::playlist(api, part, true, Some(PLAYLIST_MAX))).await {
                        Ok(there) => there,
                        Err(e) if not_found(&e) => return Err(anyhow::Error::new(PlaylistGone)),
                        Err(e) => return Err(e.context(crate::tr!("sync-error-remove"))),
                    };
                    // One entry each: a copy the user added themself stays.
                    let entries: Vec<(String, String)> = there
                        .tracks
                        .iter()
                        .zip(there.set_ids.iter().chain(std::iter::repeat(&None)))
                        .filter(|(t, _)| drop.remove(&t.id))
                        .map(|(t, set)| (t.id.clone(), set.clone().unwrap_or_default()))
                        .collect();
                    for batch in entries.chunks(200) {
                        retry(|| ytm::remove_videos(api, part, batch)).await.context(crate::tr!("sync-error-remove"))?;
                    }
                    removed += entries.len();
                }
            }
        }

        // ---- match the new songs; the doubtful ones a second time, as a transfer does
        let todo: Vec<(usize, Track)> = link.songs.iter().enumerate().filter(|(_, s)| s.result == Search::Pending).map(|(i, s)| (i, s.track.clone())).collect();
        let found: Vec<(usize, Result<Search>)> = stream::iter(todo)
            .map(|(i, t)| async move {
                let first = match search_song(api, &t).await {
                    Ok(Some((hit, true))) => return (i, Ok(Search::Found(hit))),
                    Ok(Some((hit, false))) => Search::Unsure(hit),
                    Ok(None) => Search::Missing,
                    Err(e) => return (i, Err(e)),
                };
                let songs: Vec<_> = candidates(api, &t).await.unwrap_or_default().into_iter().filter(|(_, video)| !video).map(|(h, _)| h).collect();
                (i, Ok(match best(&songs, &t) {
                    Some((hit, true)) => Search::Found(hit),
                    Some((hit, false)) if first == Search::Missing => Search::Unsure(hit),
                    _ => first,
                }))
            })
            .buffer_unordered(CONCURRENCY)
            .collect()
            .await;
        for (i, res) in found {
            match res {
                Ok(result) => link.songs[i].result = result,
                Err(e) if signed_out(&e) => return Err(e.context(crate::tr!("transfer-error-signed-out"))),
                // Stays pending: the next check searches it again.
                Err(e) => log::debug!("spotify sync search: {e:#}"),
            }
        }

        // ---- add the sure matches this link hasn't added yet
        let mut have: HashSet<String> = link.songs.iter().filter_map(|s| s.added.clone()).collect();
        let new: Vec<(usize, String)> = link
            .songs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.added.is_none())
            .filter_map(|(i, s)| match &s.result {
                Search::Found(t) => Some((i, t.id.clone())),
                _ => None,
            })
            .collect();
        // A second copy of a song that's there already counts as added, as in a transfer.
        let ids: Vec<String> = new.iter().map(|(_, id)| id.clone()).filter(|id| have.insert(id.clone())).collect();
        anyhow::ensure!(api.epoch() == epoch, crate::tr!("transfer-error-account-changed"));
        if !ids.is_empty() && !dry {
            match &mut link.dest {
                LinkDest::Playlists { title, ids: parts } => {
                    let mut room = (PLAYLIST_MAX * parts.len()).saturating_sub(have.len() - ids.len());
                    for batch in ids.chunks(200) {
                        let (fits, over) = batch.split_at(room.min(batch.len()));
                        if let (false, Some(part)) = (fits.is_empty(), parts.last())
                            && let Err(e) = retry(|| ytm::add_videos(api, part, fits, ytm::Duplicates::Skip)).await
                        {
                            return Err(if not_found(&e) { anyhow::Error::new(PlaylistGone) } else { e.context(crate::tr!("transfer-error-add")) });
                        }
                        room -= fits.len();
                        if !over.is_empty() {
                            let part_title = if parts.is_empty() { title.clone() } else { format!("{title} ({})", parts.len() + 1) };
                            parts.push(ytm::create_playlist_with(api, &part_title, over).await.context(crate::tr!("transfer-error-create"))?);
                            room = PLAYLIST_MAX - over.len();
                        }
                    }
                }
                LinkDest::Liked => {
                    let _turn = crate::backend::LIKES.lock().await;
                    let liked = retry(|| ytm::playlist(api, "LM", true, Some(20_000))).await.context(crate::tr!("transfer-error-read-liked"))?;
                    let liked: HashSet<String> = liked.tracks.into_iter().map(|t| t.id).collect();
                    // Oldest first, so Liked Music ends up in Spotify's order.
                    for id in ids.iter().rev().filter(|id| !liked.contains(*id)) {
                        retry(|| ytm::set_like(api, id, true)).await.context(crate::tr!("transfer-error-like"))?;
                        tokio::time::sleep(crate::backend::LIKE_GAP).await;
                    }
                }
            }
        }
        if !dry {
            for (i, id) in new {
                link.songs[i].added = Some(id);
            }
        }
        link.last_added = ids.len();
        link.last_removed = removed;
        link.last_checked = Some(now());
        self.put_link(link);
        Ok(())
    }

    /// Go through a link's doubtful songs in the transfer's review; the ones picked are
    /// added to its playlist.
    pub fn review_link(self: &Arc<Self>, rt: &crate::backend::Backend, key: &str) {
        let Some(link) = self.link(key) else { return };
        if self.checking().is_some() || !self.own_link(&link, &rt.api()) {
            return;
        }
        let dest = match &link.dest {
            LinkDest::Playlists { title, .. } => Dest::Playlist(title.clone()),
            LinkDest::Liked => Dest::Liked,
        };
        self.start_with(rt, link.source(), dest, false, false, true);
    }

    /// A review job's songs: the link's doubtful ones, and where each sits in the link.
    pub(super) fn review_songs(&self, key: &str) -> Result<(Link, Vec<usize>)> {
        let link = self.link(key).context("no such synced playlist")?;
        let at: Vec<usize> = link.songs.iter().enumerate().filter(|(_, s)| matches!(s.result, Search::Unsure(_)) && s.added.is_none()).map(|(i, _)| i).collect();
        anyhow::ensure!(!at.is_empty(), crate::tr!("sync-nothing-to-review"));
        Ok((link, at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Track as YtTrack;

    fn track(name: &str, uri: Option<&str>) -> Track {
        Track { name: name.into(), artists: vec!["Artist".into()], local: false, art: None, duration: Some(200), uri: uri.map(str::to_owned) }
    }

    fn added(name: &str, uri: Option<&str>, id: &str) -> LinkSong {
        LinkSong { track: track(name, uri), result: Search::Found(YtTrack { id: id.into(), ..Default::default() }), added: Some(id.into()) }
    }

    #[test]
    fn carry_over_keeps_seen_songs_and_marks_new_ones() {
        let old = vec![added("One", Some("spotify:track:1"), "a"), added("Two", Some("spotify:track:2"), "b"), added("Gone", Some("spotify:track:9"), "z")];
        let read = vec![track("New", Some("spotify:track:3")), track("Two (Remastered)", Some("spotify:track:2")), track("One", Some("spotify:track:1"))];
        let (songs, gone) = carry_over(old, read);
        assert_eq!(songs.len(), 3, "the song gone from Spotify is left out");
        assert_eq!(gone.iter().map(|s| s.track.name.as_str()).collect::<Vec<_>>(), ["Gone"]);
        assert_eq!(to_remove(&songs, &gone), HashSet::from(["z".to_owned()]));
        assert!(songs[0].result == Search::Pending && songs[0].added.is_none());
        assert_eq!(songs[1].added.as_deref(), Some("b"));
        assert_eq!(songs[1].track.name, "Two (Remastered)", "the fresh read replaces the saved song");
        assert_eq!(songs[2].added.as_deref(), Some("a"));
    }

    #[test]
    fn carry_over_counts_copies_and_matches_songs_saved_without_an_id() {
        // Saved before IDs were kept: matched by title, artist and length, then given its ID.
        let old = vec![added("Old", None, "a"), added("Twice", Some("spotify:track:2"), "b")];
        let read = vec![track("Old", Some("spotify:track:1")), track("Twice", Some("spotify:track:2")), track("Twice", Some("spotify:track:2"))];
        let (songs, gone) = carry_over(old, read);
        assert!(gone.is_empty());
        assert_eq!(songs[0].added.as_deref(), Some("a"));
        assert_eq!(songs[0].track.uri.as_deref(), Some("spotify:track:1"));
        assert_eq!(songs[1].added.as_deref(), Some("b"));
        assert!(songs[2].result == Search::Pending, "a second copy added on Spotify is new");
    }

    #[test]
    fn only_songs_the_link_added_and_nothing_still_wanted_are_removed() {
        // Two Spotify songs went to the same YouTube Music song "a"; one of them is gone.
        let old = vec![added("Single", Some("spotify:track:1"), "a"), added("Album cut", Some("spotify:track:2"), "a"), added("Gone", Some("spotify:track:3"), "g")];
        let mut never = added("Never added", Some("spotify:track:4"), "n");
        never.added = None;
        let old = old.into_iter().chain([never]).collect();
        let (songs, gone) = carry_over(old, vec![track("Single", Some("spotify:track:1"))]);
        assert_eq!(gone.len(), 3);
        assert_eq!(to_remove(&songs, &gone), HashSet::from(["g".to_owned()]), "\"a\" is still wanted, and \"n\" was never added");
    }

    fn link() -> Link {
        Link { version: LINK_VERSION, key: "k".into(), name: "n".into(), art: None, dest: LinkDest::Liked, account: Default::default(), songs: Vec::new(), last_checked: None, last_added: 0, error: None, problem: None, remove: false, last_removed: 0, failures: 0, last_tried: None }
    }

    #[test]
    fn a_check_is_due_by_the_setting_and_backs_off_after_failures() {
        let (started, now) = (1_000_000, 1_000_000 + 100);
        let mut l = link();
        l.last_checked = Some(started - 10);
        assert!(!l.due(Auto::Off, now, started));
        assert!(l.due(Auto::Start, now, started), "not checked since the app started");
        assert!(!l.due(Auto::Hours, now, started), "checked less than six hours ago");
        assert!(l.due(Auto::Hours, started - 10 + 6 * HOUR, started));
        l.last_tried = Some(now);
        assert!(!l.due(Auto::Start, now + 30 * HOUR, started), "once a run");

        l.failures = 1;
        assert!(!l.due(Auto::Hours, now + HOUR - 1, started));
        assert!(l.due(Auto::Start, now + HOUR, started), "a failed check is tried again");
        l.failures = 2;
        assert!(!l.due(Auto::Hours, now + HOUR, started) && l.due(Auto::Hours, now + 6 * HOUR, started));
        l.failures = 7;
        assert!(!l.due(Auto::Hours, now + 6 * HOUR, started) && l.due(Auto::Hours, now + 24 * HOUR, started));
        assert!(!l.due(Auto::Off, now + 24 * HOUR, started));
    }

    #[test]
    fn a_playlist_gone_on_either_side_waits_for_the_user() {
        let mut l = link();
        for p in [Problem::Unreadable, Problem::PlaylistGone] {
            l.problem = Some(p);
            assert!(!l.due(Auto::Hours, u64::MAX / 2, 0));
        }
        l.problem = Some(Problem::SpotifySignIn);
        assert!(l.due(Auto::Hours, u64::MAX / 2, 0), "tried again in case they signed in");
        assert_eq!(problem(&anyhow::Error::new(spotify::SignedOut).context("reading")), Some(Problem::SpotifySignIn));
        assert_eq!(problem(&anyhow::Error::new(spotify::NotFound)), Some(Problem::Unreadable));
        assert_eq!(problem(&anyhow::anyhow!("no connection")), None);
    }

    #[test]
    fn an_error_shows_on_the_row_after_three_failures() {
        let mut l = link();
        l.error = Some("no connection".into());
        l.failures = 2;
        assert!(l.row().error.is_none());
        l.failures = 3;
        assert_eq!(l.row().error.as_deref(), Some("no connection"));
    }

    #[test]
    fn to_review_counts_only_doubtful_songs_not_added() {
        let mut link = link();
        link.songs.push(added("One", None, "a"));
        link.songs.push(LinkSong { track: track("Two", None), result: Search::Unsure(YtTrack::default()), added: None });
        link.songs.push(LinkSong { track: track("Three", None), result: Search::Missing, added: None });
        assert_eq!(link.to_review(), 1);
    }
}
