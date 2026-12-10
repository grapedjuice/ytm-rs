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
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use futures_util::{StreamExt, stream};

use super::spotify::{self, Source, Track};
use super::{CONCURRENCY, Dest, PLAYLIST_MAX, Search, Transfer, best, candidates, retry, search_song, signed_out};
use crate::ytm;
use crate::ytmapi::Api;

const LINK_VERSION: u32 = 1;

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
fn carry_over(old: Vec<LinkSong>, read: Vec<Track>) -> Vec<LinkSong> {
    let mut by_uri: HashMap<String, VecDeque<LinkSong>> = HashMap::new();
    let mut by_label: HashMap<String, VecDeque<LinkSong>> = HashMap::new();
    for song in old {
        match song.track.uri.clone() {
            Some(uri) => by_uri.entry(uri).or_default().push_back(song),
            None => by_label.entry(label(&song.track)).or_default().push_back(song),
        }
    }
    read.into_iter()
        .map(|track| {
            let seen = track.uri.as_ref().and_then(|u| by_uri.get_mut(u)?.pop_front()).or_else(|| by_label.get_mut(&label(&track))?.pop_front());
            match seen {
                Some(song) => LinkSong { track, ..song },
                None => LinkSong { track, result: Search::Pending, added: None },
            }
        })
        .collect()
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
        links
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
    }

    /// Which sign-in and channel a link made now would belong to.
    pub(super) fn scope(api: &Api) -> Option<(String, String)> {
        let account = api.account()?;
        Some((account.cache_id().to_owned(), account.channel().unwrap_or_default().to_owned()))
    }

    /// The link is for the account signed in now.
    pub fn own_link(&self, link: &Link, api: &Api) -> bool {
        Self::scope(api).is_some_and(|s| s == link.account)
    }

    /// Take a link made with another sign-in over to this one (the same account signed
    /// in again gets a new sign-in ID).
    pub fn adopt_link(&self, key: &str, api: &Api) {
        if let (Some(mut link), Some(scope)) = (self.link(key), Self::scope(api)) {
            link.account = scope;
            link.error = None;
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
            Link { version: LINK_VERSION, key: j.source.key().to_owned(), name: j.name.clone(), art: j.art.clone(), dest, account, songs, last_checked: Some(now()), last_added: 0, error: None }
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
        let (this, api, key) = (self.clone(), rt.api(), key.to_owned());
        rt.spawn(async move {
            let res = this.check(&api, &key).await;
            if let Some(mut link) = this.link(&key) {
                match res {
                    Ok(()) => link.error = None,
                    Err(e) => {
                        log::warn!("spotify sync: {e:#}");
                        link.error = Some(e.to_string());
                    }
                }
                this.put_link(link);
            }
            *this.checking.lock().unwrap() = None;
            this.wake();
        });
        self.wake();
    }

    async fn check(&self, api: &Api, key: &str) -> Result<()> {
        let mut link = self.link(key).context("no such synced playlist")?;
        let epoch = api.epoch();
        anyhow::ensure!(self.own_link(&link, api), crate::tr!("sync-error-other-account"));
        let source = link.source();
        let cookie = self.cookie();
        anyhow::ensure!(cookie.is_some() || source != Source::Liked, crate::tr!("transfer-error-liked-signed-out"));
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
        link.songs = carry_over(std::mem::take(&mut link.songs), playlist.tracks);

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
        let dry = std::env::var_os("YTM_TRANSFER_DRY").is_some();
        if !ids.is_empty() && !dry {
            match &mut link.dest {
                LinkDest::Playlists { title, ids: parts } => {
                    let mut room = (PLAYLIST_MAX * parts.len()).saturating_sub(have.len() - ids.len());
                    for batch in ids.chunks(200) {
                        let (fits, over) = batch.split_at(room.min(batch.len()));
                        if let (false, Some(part)) = (fits.is_empty(), parts.last()) {
                            retry(|| ytm::add_videos(api, part, fits, ytm::Duplicates::Skip)).await.context(crate::tr!("transfer-error-add"))?;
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
        let songs = carry_over(old, read);
        assert_eq!(songs.len(), 3, "the song gone from Spotify is left out");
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
        let songs = carry_over(old, read);
        assert_eq!(songs[0].added.as_deref(), Some("a"));
        assert_eq!(songs[0].track.uri.as_deref(), Some("spotify:track:1"));
        assert_eq!(songs[1].added.as_deref(), Some("b"));
        assert!(songs[2].result == Search::Pending, "a second copy added on Spotify is new");
    }

    #[test]
    fn to_review_counts_only_doubtful_songs_not_added() {
        let mut link = Link { version: LINK_VERSION, key: "k".into(), name: "n".into(), art: None, dest: LinkDest::Liked, account: Default::default(), songs: vec![added("One", None, "a")], last_checked: None, last_added: 0, error: None };
        link.songs.push(LinkSong { track: track("Two", None), result: Search::Unsure(YtTrack::default()), added: None });
        link.songs.push(LinkSong { track: track("Three", None), result: Search::Missing, added: None });
        assert_eq!(link.to_review(), 1);
    }
}
