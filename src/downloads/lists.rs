//! Albums and playlists downloaded whole, as they were then, for Library › Downloads
//! (`downloaded-lists.json`, covers in `list-covers`). A playlist downloaded signed in
//! shows only to that sign-in and channel.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, RwLock};

use serde::{Deserialize, Serialize};

use crate::model::{Thumb, Track};

const FILE: &str = "downloaded-lists.json";
const COVERS: &str = "list-covers";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub id: String,
    pub album: bool,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub byline: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thumbs: Vec<Thumb>,
    pub tracks: Vec<Track>,
    /// `Backend::playlist_cache_scope` when it was downloaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<(String, String)>,
    /// Seconds since 1970; 0 for one found from its folder.
    #[serde(default)]
    pub added: u64,
}

impl List {
    pub fn shows_to(&self, scope: Option<&(String, String)>) -> bool {
        self.owner.is_none() || self.owner.as_ref() == scope
    }
}

/// What a list's page has that its songs don't.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    pub byline: String,
    pub thumbs: Vec<Thumb>,
}

struct Store {
    dir: PathBuf,
    /// Newest first.
    lists: Vec<List>,
    /// The file was there but couldn't be read: it's left as it is, not overwritten.
    unread: bool,
}

static STORE: LazyLock<RwLock<Store>> = LazyLock::new(|| RwLock::new(Store { dir: PathBuf::new(), lists: Vec::new(), unread: false }));
static CHANGES: AtomicU64 = AtomicU64::new(0);

pub fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

pub(super) fn init(data_dir: &Path) {
    let loaded = load(&data_dir.join(FILE));
    let unread = loaded.is_none();
    *STORE.write().unwrap() = Store { dir: data_dir.to_path_buf(), lists: loaded.unwrap_or_default(), unread };
    CHANGES.fetch_add(1, Ordering::Relaxed);
}

/// `None` when it's there but can't be read.
fn load(file: &Path) -> Option<Vec<List>> {
    match std::fs::read(file) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            log::warn!("downloaded lists unreadable, starting new ones: {e}");
            let _ = std::fs::rename(file, file.with_extension("json.bad"));
            Vec::new()
        })),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Vec::new()),
        Err(e) => {
            log::warn!("couldn't read the downloaded lists, leaving them as they are: {e}");
            None
        }
    }
}

/// Add it, or update it in place; false when it was there as it is. Disk work.
pub fn record(mut list: List) -> bool {
    {
        let mut st = STORE.write().unwrap();
        match st.lists.iter_mut().find(|l| l.id == list.id) {
            Some(old) => {
                list.added = old.added;
                if *old == list {
                    return false;
                }
                *old = list;
            }
            None => {
                list.added = now();
                st.lists.insert(0, list);
            }
        }
    }
    CHANGES.fetch_add(1, Ordering::Relaxed);
    write();
    true
}

pub fn has_cover(id: &str) -> bool {
    cover_file(&STORE.read().unwrap().dir, id).is_file()
}

pub fn forget(id: &str) {
    let cover = {
        let mut st = STORE.write().unwrap();
        let before = st.lists.len();
        st.lists.retain(|l| l.id != id);
        if st.lists.len() == before {
            return;
        }
        cover_file(&st.dir, id)
    };
    CHANGES.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        let _ = std::fs::remove_file(cover);
        write();
    });
}

/// A playlist found from its folder, put in `playlist`'s order and given `owner`; `None`
/// when that changes nothing. Songs it no longer has stay, at the end.
pub fn from_folder_refreshed(id: &str, playlist: &[Track], owner: Option<(String, String)>) -> Option<List> {
    let mut list = STORE.read().unwrap().lists.iter().find(|l| l.id == id && !l.album && l.added == 0)?.clone();
    let tracks = in_order(&list.tracks, playlist);
    if tracks == list.tracks && owner == list.owner {
        return None;
    }
    list.tracks = tracks;
    list.owner = owner;
    Some(list)
}

fn in_order(tracks: &[Track], order: &[Track]) -> Vec<Track> {
    let at: HashMap<&str, usize> = order.iter().enumerate().rev().map(|(i, t)| (t.id.as_str(), i)).collect();
    let mut sorted = tracks.to_vec();
    sorted.sort_by_key(|t| at.get(t.id.as_str()).copied().unwrap_or(usize::MAX));
    sorted
}

/// The songs of every list but `id`, whoever's.
pub fn songs_of_others(id: &str) -> HashSet<String> {
    STORE.read().unwrap().lists.iter().filter(|l| l.id != id).flat_map(|l| l.tracks.iter().map(|t| t.id.clone())).collect()
}

/// `tracks`' songs, each once, but those `kept` elsewhere.
pub fn only_here(tracks: &[Track], kept: &HashSet<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    tracks.iter().filter(|t| !kept.contains(&t.id) && seen.insert(t.id.as_str())).map(|t| t.id.clone()).collect()
}

pub fn header(id: &str) -> Option<Header> {
    STORE.read().unwrap().lists.iter().find(|l| l.id == id).map(|l| Header { byline: l.byline.clone(), thumbs: l.thumbs.clone() })
}

/// The ones `scope` sees, newest first.
pub fn all(scope: Option<&(String, String)>) -> Vec<List> {
    STORE.read().unwrap().lists.iter().filter(|l| l.shows_to(scope)).cloned().collect()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// As `write_index`: whole or not at all, the last write with the last change.
fn write() {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (json, dir) = {
        let st = STORE.read().unwrap();
        if st.unread {
            return;
        }
        (serde_json::to_vec(&st.lists), st.dir.clone())
    };
    let Ok(json) = json else { return };
    if dir.as_os_str().is_empty() {
        return;
    }
    if let Err(e) = write_atomic(&dir.join(FILE), &json) {
        log::warn!("couldn't save the downloaded lists: {e}");
    }
}

/// Through a temporary file flushed to disk, as `offline::save`: whole even after a power cut.
fn write_atomic(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, file)
}

fn cover_file(dir: &Path, id: &str) -> PathBuf {
    let name: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    dir.join(COVERS).join(format!("{name}.jpg"))
}

/// Disk work.
pub fn save_cover(id: &str, bytes: &[u8]) {
    let file = cover_file(&STORE.read().unwrap().dir, id);
    let saved = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| write_atomic(&file, bytes));
    if let Err(e) = saved {
        log::warn!("couldn't save the cover of {id}: {e}");
    }
}

/// Its saved cover, else the one in its first downloaded song's file. Disk work.
pub fn cover(id: &str) -> Option<Vec<u8>> {
    let (file, tracks) = {
        let st = STORE.read().unwrap();
        (cover_file(&st.dir, id), st.lists.iter().find(|l| l.id == id).map(|l| l.tracks.clone()).unwrap_or_default())
    };
    std::fs::read(file).ok().or_else(|| tracks.iter().find_map(|t| super::cover(&t.id)))
}

/// Lists for songs saved in a list's own folder that no list has yet. Disk work.
pub(super) fn add_from_folders(songs: Vec<(String, PathBuf, Track)>) {
    let new = from_folders(songs);
    {
        let mut st = STORE.write().unwrap();
        let known: HashSet<String> = st.lists.iter().map(|l| l.id.clone()).collect();
        let new: Vec<List> = new.into_iter().filter(|l| !known.contains(&l.id)).collect();
        if new.is_empty() {
            return;
        }
        log::info!("{} downloaded albums and playlists found from their folders", new.len());
        st.lists.extend(new);
    }
    CHANGES.fetch_add(1, Ordering::Relaxed);
    write();
}

pub fn is_album_id(id: &str) -> bool {
    id.starts_with("MPREb_")
}

/// An album in track order, named after its songs' album; a playlist in its files'
/// order, named after its folder.
fn from_folders(songs: Vec<(String, PathBuf, Track)>) -> Vec<List> {
    let mut by_list: BTreeMap<String, Vec<(PathBuf, Track)>> = BTreeMap::new();
    for (list, path, t) in songs {
        by_list.entry(list).or_default().push((path, t));
    }
    by_list
        .into_iter()
        .map(|(id, mut songs)| {
            let album = is_album_id(&id);
            if album {
                songs.sort_by(|(a, x), (b, y)| x.track_nr.unwrap_or(u16::MAX).cmp(&y.track_nr.unwrap_or(u16::MAX)).then_with(|| a.cmp(b)));
            } else {
                songs.sort_by(|(a, _), (b, _)| a.cmp(b));
            }
            let folder = songs.first().and_then(|(p, _)| p.parent()?.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let tracks: Vec<Track> = songs.into_iter().map(|(_, t)| t).collect();
            let named = |t: &Track| t.album.as_ref().map(|a| a.name.trim().to_owned()).filter(|n| !n.is_empty());
            let title = if album { tracks.iter().find_map(named).unwrap_or(folder) } else { folder };
            let on_all = |a: &str| tracks.iter().all(|t| t.artists.iter().any(|b| b.name.trim() == a));
            let byline = match album {
                true => tracks.first().and_then(|t| t.artists.iter().map(|a| a.name.trim()).find(|a| !a.is_empty() && on_all(a))).unwrap_or_default().to_owned(),
                false => String::new(),
            };
            let thumbs = tracks.iter().find(|t| !t.thumbs.is_empty()).map(|t| t.thumbs.clone()).unwrap_or_default();
            let title = if title.is_empty() { id.clone() } else { title };
            List { id, album, title, byline, thumbs, tracks, owner: None, added: 0 }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Link;

    fn song(id: &str, nr: Option<u16>, album: Option<&str>, artists: &[&str]) -> Track {
        Track {
            id: id.into(),
            title: id.into(),
            track_nr: nr,
            album: album.map(|a| Link { name: a.into(), id: None }),
            artists: artists.iter().map(|a| Link { name: (*a).into(), id: None }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn lists_are_made_from_their_folders() {
        let root = PathBuf::from("music");
        let lists = from_folders(vec![
            ("MPREb_1".into(), root.join("A - Album").join("2.m4a"), song("b", Some(2), Some("Album"), &["A", "B"])),
            ("MPREb_1".into(), root.join("A - Album").join("1.m4a"), song("a", Some(1), Some("Album"), &["A"])),
            ("PL1".into(), root.join("Mix").join("z.m4a"), song("z", None, Some("Other"), &["C"])),
            ("PL1".into(), root.join("Mix").join("y.m4a"), song("y", None, None, &["D"])),
        ]);
        assert_eq!(lists.len(), 2);
        let (album, playlist) = (&lists[0], &lists[1]);
        assert!(album.album && !playlist.album);
        assert_eq!(album.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!((album.title.as_str(), album.byline.as_str()), ("Album", "A"));
        assert_eq!(playlist.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["y", "z"]);
        assert_eq!((playlist.title.as_str(), playlist.byline.as_str()), ("Mix", ""));
        assert!(lists.iter().all(|l| l.owner.is_none() && l.added == 0));
    }

    #[test]
    fn a_playlist_shows_only_to_its_sign_in() {
        let scope = |l: &str, c: &str| (l.to_owned(), c.to_owned());
        let mut list = List { id: "PL1".into(), album: false, title: "Mine".into(), byline: String::new(), thumbs: Vec::new(), tracks: Vec::new(), owner: Some(scope("me", "ch")), added: 1 };
        assert!(list.shows_to(Some(&scope("me", "ch"))));
        assert!(!list.shows_to(Some(&scope("me", "other"))));
        assert!(!list.shows_to(None));
        list.owner = None;
        assert!(list.shows_to(None) && list.shows_to(Some(&scope("you", "ch"))));
    }

    #[test]
    fn lists_load_as_saved() {
        let list = List { id: "MPREb_1".into(), album: true, title: "Album".into(), byline: String::new(), thumbs: Vec::new(), tracks: vec![song("a", Some(1), None, &[])], owner: None, added: 5 };
        let json = serde_json::to_string(&vec![list.clone()]).unwrap();
        assert!(!json.contains("byline") && !json.contains("owner"));
        assert_eq!(serde_json::from_str::<Vec<List>>(&json).unwrap(), vec![list]);
    }

    #[test]
    fn a_playlist_from_its_folder_takes_the_playlists_order() {
        let ids = |ts: &[Track]| ts.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        let mine = [song("a", None, None, &[]), song("b", None, None, &[]), song("gone", None, None, &[]), song("c", None, None, &[])];
        let now = [song("c", None, None, &[]), song("new", None, None, &[]), song("a", None, None, &[]), song("b", None, None, &[])];
        assert_eq!(ids(&in_order(&mine, &now)), ["c", "a", "b", "gone"]);
        assert_eq!(ids(&in_order(&mine, &[])), ["a", "b", "gone", "c"]);
    }

    #[test]
    fn removing_a_list_keeps_songs_another_has() {
        let tracks = [song("a", None, None, &[]), song("shared", None, None, &[]), song("a", None, None, &[]), song("b", None, None, &[])];
        let kept = HashSet::from(["shared".to_owned()]);
        assert_eq!(only_here(&tracks, &kept), ["a", "b"]);
    }

    #[test]
    fn an_unreadable_file_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-lists-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load(&dir.join("missing.json")), Some(Vec::new()));
        let bad = dir.join("bad.json");
        std::fs::write(&bad, b"{").unwrap();
        assert_eq!(load(&bad), Some(Vec::new()));
        assert!(!bad.exists() && dir.join("bad.json.bad").exists());
        // A folder in its place can't be read: nothing to start from, and nothing saved over it.
        let folder = dir.join("folder.json");
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(load(&folder), None);
        assert!(folder.is_dir());
        write_atomic(&dir.join("new.json"), b"[]").unwrap();
        assert_eq!(load(&dir.join("new.json")), Some(Vec::new()));
        assert!(!dir.join("new.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cover_files_are_named_safely() {
        let dir = Path::new("data");
        assert_eq!(cover_file(dir, "MPREb_a-B1"), dir.join(COVERS).join("MPREb_a-B1.jpg"));
        assert_eq!(cover_file(dir, "../x/y"), dir.join(COVERS).join("xy.jpg"));
    }
}
