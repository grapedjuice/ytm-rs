//! Songs saved to disk: the audio as YouTube serves it, at the best quality the account
//! gets, tagged with title, artists, album and cover, in the downloads folder. AAC in an
//! .m4a, Opus in an .opus (Ogg), or converted to an .mp3 (`mp3.rs`), as the setting says.
//! A downloaded song plays from its file, so it works offline. Where the listener has
//! asked for it, a song comes from one of their own sources instead, and is saved as
//! the file it gave (`save_original`): .flac, .wav, .m4a, .mp3, .opus or .oga.
//!
//! `downloads.json` in the data dir maps video ids to their files; a file that was
//! moved or deleted just stops counting as downloaded. A downloaded song's lyrics are
//! kept in the data dir's `lyrics` folder, every source's, so they show offline too.
//! The file's own lyrics tag, for other players, has the source the listener goes by
//! for that song: timed (LRC) when it has timing, unless the setting says otherwise.
//!
//! With `per_list` on, an album's or playlist's own download puts its songs in a folder
//! of their own under the downloads folder. Songs downloaded already (loose, or in
//! another list's folder) stay where they are and are copied into the new folder too.
//! With `per_artist` on too, an album's folder goes in one named after its artist.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};

use serde::{Deserialize, Serialize};

use crate::lyrics::{LyricsSet, Provider};
use crate::model::Track;
use crate::stream::Shared;

mod moving;
pub use moving::{Moved, Offer};

#[derive(Clone, Serialize, Deserialize)]
struct ListCopy {
    list: String,
    path: PathBuf,
}

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    duration_ms: u64,
    loudness_db: Option<f32>,
    /// A song version: the music video it was downloaded for, and the song, so that
    /// video plays it from this file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stands_for: Option<String>,
    /// More music videos this file is the song version of.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    videos: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    song: Option<Track>,
    /// The song as listed when it was downloaded, for Library › Downloads. Files from
    /// before it was kept are read from their tags instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    track: Option<Track>,
    /// The album or playlist whose folder it was saved in (`ListFolder::id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    list: Option<String>,
    /// Other albums or playlists (`per_list`) whose folders also have a copy of this song.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    copies: Vec<ListCopy>,
    /// The playlists kept downloaded (Liked Music too) it's on disk for, when none of it
    /// was the listener's asking. Empty: downloaded by hand, or before this was kept, and
    /// only ever deleted by hand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kept_for: Vec<String>,
}

impl Entry {
    /// Whether it's the song version of the music video `video_id`.
    fn stands_for(&self, video_id: &str) -> bool {
        self.stands_for.as_deref() == Some(video_id) || self.videos.iter().any(|v| v == video_id)
    }

    /// Primary path followed by any per-list copy paths.
    fn all_paths(&self) -> impl Iterator<Item = &Path> {
        std::iter::once(self.path.as_path()).chain(self.copies.iter().map(|c| c.path.as_path()))
    }
}

/// An album or playlist whose songs go in a folder of their own: its id, the name its
/// folder takes, and the artist whose folder that one goes in (none: the downloads
/// folder itself).
#[derive(Clone, Debug, PartialEq)]
pub struct ListFolder {
    pub id: String,
    pub name: String,
    pub artist: Option<String>,
}

impl ListFolder {
    /// The folder of the album (`album`) or playlist `id`, titled `title`, of `tracks`.
    /// `by_artist` (the setting): an album with an artist on all its songs goes in that
    /// artist's folder, under its title alone.
    pub fn of(id: &str, title: &str, album: bool, tracks: &[Track], by_artist: bool) -> Self {
        let artist = if album && by_artist { list_artist(tracks) } else { None };
        let name = if artist.is_some() { title.to_owned() } else { list_name(title, album, tracks) };
        Self { id: id.to_owned(), name, artist: artist.map(str::to_owned) }
    }
}

struct State {
    index: HashMap<String, Entry>,
    /// Where the index is saved (the data dir's downloads.json).
    file: PathBuf,
    folder: PathBuf,
    /// What the default folder is called, one of `DEFAULT_NAMES`.
    default_name: &'static str,
    /// Albums and playlists get a folder each (the setting).
    per_list: bool,
    /// Albums' folders go in one for their artist (the setting).
    per_artist: bool,
    /// What goes in a file's lyrics tag (the setting).
    file_lyrics: FileLyrics,
    /// The format songs are downloaded in (the setting).
    format: FileFormat,
    /// An Opus download of a song that has no Opus stream fails, rather than saving AAC.
    opus_only: bool,
    /// Songs whose file wasn't there when last looked for. They stay in the index: a
    /// folder on a drive that's away has them back when it's back.
    gone: HashSet<String>,
    /// The songs saved this session, in the order they were: Library › Downloads takes
    /// on the new ones (`saved_since`) without looking at every file again.
    saved: Vec<String>,
    /// The music videos the files are song versions of, with the songs that stand in for
    /// them: rows look a music video up each frame without going through every download.
    by_video: HashMap<String, Vec<String>>,
    /// Files being moved to the folder's new name, or just moved (`moving`), from where they
    /// were: whoever has the old path finds the file.
    moved: HashMap<PathBuf, PathBuf>,
}

impl State {
    /// Work out `by_video` again, after the index changed.
    fn relink(&mut self) {
        self.by_video.clear();
        for (id, e) in &self.index {
            for v in e.stands_for.iter().chain(&e.videos) {
                self.by_video.entry(v.clone()).or_default().push(id.clone());
            }
        }
    }
}

static STATE: LazyLock<RwLock<State>> =
    LazyLock::new(|| RwLock::new(State { index: HashMap::new(), file: PathBuf::new(), folder: music_folder().join(DEFAULT_NAMES[0]), default_name: DEFAULT_NAMES[0], per_list: false, per_artist: false, file_lyrics: FileLyrics::Synced, format: FileFormat::Aac, opus_only: false, gone: HashSet::new(), saved: Vec::new(), by_video: HashMap::new(), moved: HashMap::new() }));

/// The default folder's name in the Music folder, and the one it had before the app was
/// renamed, which those who have it keep.
const DEFAULT_NAMES: [&str; 2] = ["Aeri", "ytm-rs"];

/// The system's Music folder. `YTM_MUSIC_DIR` is another to use, for test runs: without it
/// they'd be in the listener's own.
fn music_folder() -> PathBuf {
    // Tests never see the real one, whatever they call.
    #[cfg(test)]
    let other = Some(std::env::temp_dir().join(format!("ytm-rs-test-music-{}", std::process::id())).into());
    #[cfg(not(test))]
    let other = std::env::var_os("YTM_MUSIC_DIR");
    music_folder_or(other)
}

fn music_folder_or(other: Option<std::ffi::OsString>) -> PathBuf {
    if let Some(dir) = other.filter(|d| !d.is_empty()) {
        return dir.into();
    }
    directories::UserDirs::new()
        .and_then(|u| u.audio_dir().map(Path::to_path_buf).or_else(|| Some(u.home_dir().join("Music"))))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// What the default folder is called, for the settings to keep: settled once
/// (`pick_default_name`), as a folder deleted or on a drive that's away mustn't change it.
pub fn default_name() -> &'static str {
    STATE.read().unwrap().default_name
}

/// The downloads folder for the settings to keep: empty for the default.
pub fn saved_folder() -> String {
    // Folder and name looked at in one go: a move changes both.
    let st = STATE.read().unwrap();
    if st.folder == music_folder().join(st.default_name) { String::new() } else { st.folder.display().to_string() }
}

/// The default folder's name: the `saved` one, else (the first launch since it has two) the
/// old one where `music` has a folder by it or songs were saved before. `songs`: every
/// downloaded file's path, there or not, or `None` if the record of them can't be read.
fn pick_default_name<'a>(saved: &str, music: &Path, songs: Option<impl Iterator<Item = &'a Path>>) -> &'static str {
    let [new, old] = DEFAULT_NAMES;
    if let Some(name) = DEFAULT_NAMES.into_iter().find(|n| *n == saved) {
        return name;
    }
    // Songs only in the new folder are from a launch that ended before it saved the name.
    let saved_before = songs.is_none_or(|mut s| s.any(|p| !p.starts_with(music.join(new))));
    if saved_before || music.join(old).is_dir() { old } else { new }
}

/// What a downloaded file's lyrics tag holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileLyrics {
    /// Timed lyrics as LRC, where the source has timing; plain words where it doesn't.
    Synced,
    Plain,
    Off,
}

impl FileLyrics {
    pub const ALL: [Self; 3] = [Self::Synced, Self::Plain, Self::Off];

    pub fn key(self) -> &'static str {
        match self {
            Self::Synced => "synced",
            Self::Plain => "plain",
            Self::Off => "off",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL.into_iter().find(|m| m.key() == key).unwrap_or(Self::Synced)
    }
}

/// The format songs are downloaded in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileFormat {
    /// AAC in an .m4a, which nearly every player plays.
    Aac,
    /// Opus in an .opus (Ogg): YouTube's best stream for most songs.
    Opus,
    /// Converted to an .mp3 from YouTube's stream: plays everywhere, a step down in quality.
    Mp3,
}

impl FileFormat {
    pub const ALL: [Self; 3] = [Self::Aac, Self::Opus, Self::Mp3];

    pub fn key(self) -> &'static str {
        match self {
            Self::Aac => "aac",
            Self::Opus => "opus",
            Self::Mp3 => "mp3",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL.into_iter().find(|f| f.key() == key).unwrap_or(Self::Aac)
    }
}

/// Load the index; `folder` is the saved setting (empty for the default), `default_name`
/// what the default is called (empty until it's settled), `per_list` the folder-per-list
/// one, `file_lyrics` the lyrics-in-the-file one, `format` and `opus_only` the format ones.
pub fn init(data_dir: &Path, folder: &str, default_name: &str, per_list: bool, file_lyrics: FileLyrics, format: FileFormat, opus_only: bool) {
    let file = data_dir.join("downloads.json");
    let mut unread = false;
    let index: HashMap<String, Entry> = match std::fs::read(&file) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            unread = true;
            // Kept aside: the next save would overwrite the only record of these songs.
            log::warn!("downloads index unreadable, starting a new one: {e}");
            let _ = std::fs::rename(&file, file.with_extension("json.bad"));
            HashMap::new()
        }),
        Err(e) => {
            unread = e.kind() != std::io::ErrorKind::NotFound;
            HashMap::new()
        }
    };
    let music = music_folder();
    let journal = moving::Journal::read(data_dir, &music);
    // The folder has its new name once a move is over, whether or not the settings were saved since.
    let default_name = if let Some(j) = journal.as_ref().filter(|j| j.over()) {
        if j.done && default_name == DEFAULT_NAMES[0] {
            moving::Journal::remove(data_dir);
        }
        DEFAULT_NAMES[0]
    } else {
        pick_default_name(default_name, &music, (!unread).then(|| index.values().map(|e| e.path.as_path())))
    };
    let mut st = STATE.write().unwrap();
    st.default_name = default_name;
    st.index = index;
    st.relink();
    st.file = file;
    st.folder = if folder.is_empty() { music.join(default_name) } else { PathBuf::from(folder) };
    st.per_list = per_list;
    st.file_lyrics = file_lyrics;
    (st.format, st.opus_only) = (format, opus_only);
    // A move cut short: its files are found by this until the index is put right.
    st.moved = journal.filter(|j| !j.done).map(|j| j.expected()).unwrap_or_default();
    drop(st);
    // Which files are gone: disk work, off the UI thread.
    let data_dir = data_dir.to_owned();
    let (held, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // No song is saved at a place one was moved from until that's recorded.
        let alone = MOVING.write().unwrap_or_else(|e| e.into_inner());
        let _ = held.send(());
        moving::recover(&STATE, &data_dir, &music);
        drop(alone);
        // With the record of the songs unread, their folder is left as it is.
        let offer = if unread { None } else { moving::offer(&STATE, &music) };
        let _ = OFFER.set(offer);
        let mut paths = look_for_files();
        paths.sort();
        paths.dedup();
        unfragment_all(paths);
    });
    let _ = wait.recv();
}

/// Look which files are gone. Every song's path, there or not.
fn look_for_files() -> Vec<PathBuf> {
    let (entries, since) = {
        let st = STATE.read().unwrap();
        let entries: Vec<_> = st
            .index
            .iter()
            .map(|(id, e)| {
                let copies: Vec<PathBuf> = e.copies.iter().map(|c| c.path.clone()).collect();
                (id.clone(), e.path.clone(), copies)
            })
            .collect();
        (entries, st.saved.len())
    };
    let paths = entries.iter().flat_map(|(_, p, copies)| std::iter::once(p).chain(copies).cloned()).collect();
    set_gone(entries.into_iter().filter(|(_, p, copies)| !p.is_file() && !copies.iter().any(|c| c.is_file())).map(|(id, p, _)| (id, p)).collect(), since);
    paths
}

/// The move to the folder's new name there was to offer at launch, once it's been looked for.
static OFFER: std::sync::OnceLock<Option<Offer>> = std::sync::OnceLock::new();

/// The move of the downloads to the folder's new name there is to ask about: `None` until
/// that's known.
pub fn move_offer() -> Option<&'static Option<Offer>> {
    OFFER.get()
}

/// Held by every save from before it looks where the song goes until it's in the index, and
/// alone by a move of the whole folder. Taken before `SAVING` and `WRITING`.
static MOVING: RwLock<()> = RwLock::new(());

/// Move the downloads to the folder's new name. Disk work, which may take a while: songs
/// being saved and lyrics being tagged wait for it. What plays doesn't.
pub fn move_to_new_folder() -> Moved {
    let _alone = MOVING.write().unwrap_or_else(|e| e.into_inner());
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(data_dir) = STATE.read().unwrap().file.parent().map(Path::to_path_buf) else { return Moved::Nothing };
    let moved = moving::carry(&STATE, &data_dir, &music_folder());
    look_for_files();
    moved
}

/// Where a file is, if it's there: at `path`, or where a move has put it since that was read.
fn find(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_owned());
    }
    let moved = STATE.read().unwrap().moved.get(path).cloned();
    moved.filter(|p| p.is_file())
}

/// Read the file at `path`, or where a move has put it: it may go between being found and read.
fn read_file<T, E>(state: &RwLock<State>, path: &Path, read: impl Fn(&Path) -> Result<T, E>) -> Result<T, E> {
    read(path).or_else(|e| {
        let moved = state.read().unwrap().moved.get(path).cloned();
        moved.map_or(Err(e), |p| read(&p))
    })
}

/// `find`, for a path read before its turn to write came.
fn settled(path: &Path) -> PathBuf {
    find(path).unwrap_or_else(|| path.to_owned())
}

/// `find`, with the index in hand.
fn there(st: &State, e: &Entry) -> Option<PathBuf> {
    std::iter::once(&e.path)
        .chain(e.copies.iter().map(|c| &c.path))
        .flat_map(|p| [Some(p), st.moved.get(p)])
        .flatten()
        .find(|p| p.is_file())
        .cloned()
}

/// One write to a downloaded file at a time: a lyrics retag, a save replacing it, or its
/// layout fixed.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Lay out plain the .m4a files that are fragmented as YouTube sends them (saved before
/// they were laid out on download), which Windows' own player can't play. The audio and
/// tags stay, and so does when the file was last changed, which the library sorts by.
fn unfragment_all(paths: Vec<PathBuf>) {
    let mut fixed = 0;
    for path in paths.iter().filter(|p| Container::of_path(p) == Some(Container::M4a)) {
        let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let path = &settled(path);
        if !crate::m4a::is_fragmented(path).unwrap_or(false) {
            continue;
        }
        let part = path.with_extension("m4a.plain.part");
        let done = (|| -> anyhow::Result<Option<&str>> {
            let was = |m: std::fs::Metadata| anyhow::Ok((m.len(), m.modified()?));
            let before = was(std::fs::metadata(path)?)?;
            let data = std::fs::read(path)?;
            let Some(plain) = crate::m4a::unfragment(&data) else { return Ok(Some("laid out unlike YouTube's")) };
            std::fs::write(&part, plain)?;
            std::fs::File::options().write(true).open(&part)?.set_modified(before.1)?;
            // Another program (a tag editor) changed it meanwhile: its change stays.
            if was(std::fs::metadata(path)?)? != before {
                std::fs::remove_file(&part)?;
                return Ok(Some("changed meanwhile"));
            }
            std::fs::rename(&part, path)?;
            Ok(None)
        })();
        match done {
            Ok(None) => fixed += 1,
            Ok(Some(why)) => log::warn!("{}: fragmented, but {why}; left as it is", path.display()),
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                log::warn!("couldn't lay out {} plain: {e:#}", path.display());
            }
        }
    }
    if fixed > 0 {
        log::info!("laid out {fixed} downloaded songs plain, for players that need it");
    }
}

/// Remember these songs' files as gone, from a look begun when `since` songs had been
/// saved this session: not one saved again meanwhile. No disk work here, with the lock
/// held that every row's mark reads.
fn set_gone(missing: Vec<(String, PathBuf)>, since: usize) {
    let mut st = STATE.write().unwrap();
    let saved_since = st.saved.get(since..).unwrap_or_default();
    let gone = missing.into_iter().filter(|(id, p)| !saved_since.contains(id) && st.index.get(id).is_some_and(|e| &e.path == p)).map(|(id, _)| id).collect();
    st.gone = gone;
    LOOKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

static LOOKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many times the files have been looked for: what was worked out from an earlier look
/// is worked out again.
pub fn looks() -> u64 {
    LOOKS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Save the index whole or not at all: a crash mid-write doesn't lose it. Called after
/// a change, with `STATE` let go, so the file is written without holding anyone up. One
/// write at a time, each of the index as it is then: the last write has the last change.
fn write_index() {
    save_index(&STATE, false);
}

/// `write_index`, saying whether it was written. `sync`: on the disk itself by then, not just
/// handed to the system.
fn save_index(state: &RwLock<State>, sync: bool) -> bool {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (json, file) = {
        let st = state.read().unwrap();
        (serde_json::to_vec(&st.index), st.file.clone())
    };
    let Ok(json) = json else { return false };
    let tmp = file.with_extension("json.tmp");
    let written = std::fs::write(&tmp, json)
        .and_then(|_| if sync { std::fs::File::options().write(true).open(&tmp)?.sync_all() } else { Ok(()) })
        .and_then(|_| std::fs::rename(&tmp, &file));
    if let Err(e) = &written {
        log::warn!("couldn't save the downloads index: {e}");
    }
    written.is_ok()
}

pub fn folder() -> PathBuf {
    STATE.read().unwrap().folder.clone()
}

pub fn set_folder(folder: PathBuf) {
    STATE.write().unwrap().folder = folder;
}

/// Whether an album's or playlist's own download puts it in a folder of its own.
pub fn per_list() -> bool {
    STATE.read().unwrap().per_list
}

pub fn set_per_list(on: bool) {
    STATE.write().unwrap().per_list = on;
}

/// Whether an album's folder goes in one named after its artist.
pub fn per_artist() -> bool {
    STATE.read().unwrap().per_artist
}

pub fn set_per_artist(on: bool) {
    STATE.write().unwrap().per_artist = on;
}

/// Settings › Downloads › Delete songs that leave kept playlists.
static CLEANUP: AtomicBool = AtomicBool::new(false);

/// Whether songs a playlist kept downloaded saved go when it no longer lists them.
pub fn cleanup() -> bool {
    CLEANUP.load(Ordering::Relaxed)
}

/// Turned off, every song saved for a kept playlist is the listener's from then on.
pub fn set_cleanup(on: bool) {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    CLEANUP.store(on, Ordering::Relaxed);
}

/// A playlist came without some greyed out rows that couldn't be checked (`ytm::keep_playable`).
static HELD: AtomicBool = AtomicBool::new(false);

/// Whether cleanup waits for another run: a song a playlist seems to have let go of may be
/// one of those rows. Not part of [`cleanup`], as turning that off untags every song.
pub fn cleanup_held() -> bool {
    HELD.load(Ordering::Relaxed)
}

pub fn hold_cleanup() {
    HELD.store(true, Ordering::Relaxed);
}

/// Whether the song `id` has an entry, its file there or not.
pub fn indexed(id: &str) -> bool {
    STATE.read().unwrap().index.contains_key(id)
}

pub fn format() -> FileFormat {
    STATE.read().unwrap().format
}

/// For songs downloaded from now on; those downloaded already stay as they are.
pub fn set_format(f: FileFormat) {
    STATE.write().unwrap().format = f;
}

/// An Opus download of a song without an Opus stream fails, rather than saving AAC.
pub fn opus_only() -> bool {
    STATE.read().unwrap().opus_only
}

pub fn set_opus_only(on: bool) {
    STATE.write().unwrap().opus_only = on;
}

static OPUS_AS_OGG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Save Opus downloads with the `.ogg` extension instead of `.opus` (same Ogg Opus container).
pub fn opus_as_ogg() -> bool {
    OPUS_AS_OGG.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_opus_as_ogg(on: bool) {
    OPUS_AS_OGG.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// How many indexed downloads currently exist on disk with the given extension (e.g. `"opus"`),
/// counting both primary files and per-list copies.
pub fn count_opus_ext(ext: &str) -> usize {
    let st = STATE.read().unwrap_or_else(|e| e.into_inner());
    let mut seen = HashSet::new();
    st.index
        .values()
        .flat_map(|e| std::iter::once(&e.path).chain(e.copies.iter().map(|c| &c.path)))
        .filter(|p| p.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(ext)) && p.is_file() && seen.insert((*p).clone()))
        .count()
}

/// Rename existing indexed downloads (both primary files and per-list copies) from
/// extension `from` to `to` without re-encoding. Updates `downloads.json` and returns
/// how many files were renamed.
pub fn rename_opus_ext(from: &str, to: &str) -> usize {
    let _staying = MOVING.read().unwrap_or_else(|e| e.into_inner());
    let _one = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut renamed = 0usize;
    {
        let mut st = STATE.write().unwrap_or_else(|e| e.into_inner());
        let mut seen = HashSet::new();
        let moved: Vec<(PathBuf, PathBuf)> = st
            .index
            .values()
            .flat_map(|e| std::iter::once(&e.path).chain(e.copies.iter().map(|c| &c.path)))
            .filter_map(|p| {
                let ext = p.extension()?.to_str()?;
                if !ext.eq_ignore_ascii_case(from) || !p.is_file() || !seen.insert(p.clone()) {
                    return None;
                }
                let next = p.with_extension(to);
                if next.exists() {
                    return None;
                }
                Some((p.clone(), next))
            })
            .collect();
        let mut changed = HashMap::new();
        for (old, new) in moved {
            if std::fs::rename(&old, &new).is_ok() {
                st.moved.insert(old.clone(), new.clone());
                changed.insert(old, new);
                renamed += 1;
            }
        }
        if !changed.is_empty() {
            for entry in st.index.values_mut() {
                if let Some(new) = changed.get(&entry.path) {
                    entry.path.clone_from(new);
                }
                for c in &mut entry.copies {
                    if let Some(new) = changed.get(&c.path) {
                        c.path.clone_from(new);
                    }
                }
            }
        }
    }
    drop(_writing);
    if renamed > 0 {
        write_index();
    }
    renamed
}

pub fn file_lyrics() -> FileLyrics {
    STATE.read().unwrap().file_lyrics
}

/// Change what files' lyrics tags hold, and retag every downloaded song to match (in the
/// background; only files whose tag changes are written).
pub fn set_file_lyrics(m: FileLyrics) {
    let ids: Vec<String> = {
        let mut st = STATE.write().unwrap();
        if st.file_lyrics == m {
            return;
        }
        st.file_lyrics = m;
        st.index.keys().filter(|id| !st.gone.contains(*id)).cloned().collect()
    };
    std::thread::spawn(move || {
        for id in ids {
            retag(&id);
        }
    });
}

/// The listener's lyrics source order, per-song picks and per-song timing ("videoId|source"
/// → seconds later), which the files' lyrics follow.
struct Choice {
    order: Vec<(Provider, bool)>,
    pins: HashMap<String, Provider>,
    offsets: HashMap<String, f32>,
}

static CHOICE: LazyLock<RwLock<Choice>> = LazyLock::new(|| RwLock::new(Choice { order: Provider::ALL.iter().map(|p| (*p, true)).collect(), pins: HashMap::new(), offsets: HashMap::new() }));

/// Take on the listener's source order, picks and timing (at start, and when they change).
pub fn set_lyric_choice(order: Vec<(Provider, bool)>, pins: HashMap<String, Provider>, offsets: HashMap<String, f32>) {
    *CHOICE.write().unwrap() = Choice { order, pins, offsets };
}

/// After the listener picks another source for a song: its file's lyrics follow, when
/// it's downloaded (in the background).
pub fn lyrics_picked(video_id: &str) {
    if path(video_id).is_none() {
        return;
    }
    let id = video_id.to_owned();
    std::thread::spawn(move || retag(&id));
}

/// After the listener retimes a song: its file follows once the clicks stop for 2 s, so a
/// few ‹ +0.1s › in a row write it once.
pub fn lyrics_retimed(video_id: &str) {
    if path(video_id).is_none() {
        return;
    }
    let id = video_id.to_owned();
    std::thread::spawn(move || {
        if retime_settled(&id, || std::thread::sleep(std::time::Duration::from_secs(2))) {
            retag(&id);
        }
    });
}

/// Counts this song's click, waits (`wait`), and says whether it's still its last click
/// then. Each song counts its own: retiming another doesn't cancel this one's write.
fn retime_settled(video_id: &str, wait: impl FnOnce()) -> bool {
    static CLICKS: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Default::default);
    let me = {
        let mut clicks = CLICKS.lock().unwrap_or_else(|e| e.into_inner());
        let n = clicks.entry(video_id.to_owned()).or_default();
        *n += 1;
        *n
    };
    wait();
    let mut clicks = CLICKS.lock().unwrap_or_else(|e| e.into_inner());
    let last = clicks.get(video_id) == Some(&me);
    if last {
        clicks.remove(video_id);
    }
    last
}

/// Ask for a new folder (the system picker, on its own thread).
pub fn pick_folder(ctx: &egui::Context) {
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        if let Some(dir) = crate::ui::picking(|| rfd::FileDialog::new().set_title(crate::tr!("settings-download-folder")).set_directory(folder()).pick_folder()) {
            set_folder(dir);
            ctx.request_repaint();
        }
    });
}

pub fn open_folder() {
    let dir = folder();
    let _ = std::fs::create_dir_all(&dir);
    open_dir(&dir);
}

/// Open a folder in the file manager.
pub fn open_dir(dir: &Path) {
    if crate::open::blocked() {
        return;
    }
    #[cfg(windows)]
    {
        let dir = dir.to_owned();
        with_shell(move || shell_open(&dir));
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = crate::open::url(dir);
}

/// Open the song's folder in the file manager with the file selected.
pub fn show_file(path: &Path) {
    if crate::open::blocked() {
        return;
    }
    #[cfg(windows)]
    {
        let path = path.to_owned();
        with_shell(move || shell_select(&path));
    }
    // macOS: Finder reveals it.
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    // Linux: the file manager's ShowItems selects it (Nautilus, Dolphin, Nemo, …);
    // without one, just open the folder.
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // dbus-send splits an array at commas: one in the name is escaped.
        let uri = url::Url::from_file_path(path).map(|u| u.to_string().replace(',', "%2C")).unwrap_or_default();
        let shown = std::process::Command::new("dbus-send")
            .args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"])
            .arg(format!("array:string:{uri}"))
            .arg("string:")
            .output()
            .is_ok_and(|o| o.status.success());
        if !shown && let Some(dir) = path.parent() {
            let _ = crate::open::url(dir);
        }
    }
}

/// Ask the Windows shell to open a folder, so a file manager set in Explorer's place gets it
/// (#1619). On its own thread: the shell needs COM there, and can keep it waiting.
#[cfg(windows)]
fn with_shell(open: impl FnOnce() -> windows::core::Result<()> + Send + 'static) {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    std::thread::spawn(move || {
        // SAFETY: COM on this thread only, for the shell calls in `open`; undone after them.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        if let Err(e) = open() {
            log::warn!("couldn't open a folder: {e}");
        }
        if com {
            unsafe { CoUninitialize() };
        }
    });
}

/// Open `dir` as a double-click on it would.
#[cfg(windows)]
fn shell_open(dir: &Path) -> windows::core::Result<()> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_IDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    // Not its path: for a folder that's gone, the shell would run a program of that name.
    let item = shell_item(dir)?;
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // NOASYNC: the thread ends right after.
        fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpIDList: item.cast(),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `item` is the shell's, freed once, after its last use.
    unsafe {
        let opened = ShellExecuteExW(&mut info);
        CoTaskMemFree(Some(item.cast()));
        opened
    }
}

/// Open the folder `file` is in with the file selected, or just the folder once the file is gone.
#[cfg(windows)]
fn shell_select(file: &Path) -> windows::core::Result<()> {
    use windows::Win32::Foundation::E_ABORT;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::SHOpenFolderAndSelectItems;
    let item = match shell_item(file) {
        Ok(item) => item,
        Err(e) => return file.parent().map_or(Err(e), shell_open),
    };
    // SAFETY: `item` is the shell's, freed once, after its last use.
    let opened = unsafe {
        let opened = SHOpenFolderAndSelectItems(item, None, 0);
        CoTaskMemFree(Some(item.cast()));
        opened
    };
    // Another file manager has opened the folder, but the shell waited 20 s for an Explorer
    // window to select the file in.
    opened.or_else(|e| if e.code() == E_ABORT { Ok(()) } else { Err(e) })
}

/// The shell's name for the file or folder at `path`. The caller frees it.
#[cfg(windows)]
fn shell_item(path: &Path) -> windows::core::Result<*mut windows::Win32::UI::Shell::Common::ITEMIDLIST> {
    // The shell takes no forward slashes here, and looks for a relative path on the Desktop.
    let path = std::path::absolute(path)?;
    let mut item = std::ptr::null_mut();
    // SAFETY: both pointers outlive the call.
    unsafe { windows::Win32::UI::Shell::SHParseDisplayName(&windows::core::HSTRING::from(path.as_path()), None, &mut item, 0, None)? };
    Ok(item)
}

/// Show an album's or playlist's downloads (`tracks`: its songs, when known): its own
/// folder when it has one, else the first of its songs, selected, in the folder that has
/// most of them. Disk work, on its own thread.
pub fn show_list(id: &str, tracks: &[Track]) {
    let (id, tracks) = (id.to_owned(), tracks.to_vec());
    std::thread::spawn(move || {
        let (own, files) = {
            let st = STATE.read().unwrap();
            let own: Vec<PathBuf> = st
                .index
                .values()
                .flat_map(|e| {
                    let primary = (e.list.as_deref() == Some(id.as_str())).then(|| e.path.clone());
                    let copies = e.copies.iter().filter(|c| c.list == id).map(|c| c.path.clone());
                    primary.into_iter().chain(copies)
                })
                .collect();
            let files: Vec<PathBuf> = tracks.iter().filter_map(|t| entry_for(&st, t)).filter_map(|e| there(&st, e)).collect();
            (own, files)
        };
        let here = |v: Vec<PathBuf>| v.into_iter().filter(|p| p.is_file()).collect();
        match to_show(here(own), here(files), &folder()) {
            Some(Shown::Folder(dir)) => open_dir(&dir),
            Some(Shown::File(file)) => show_file(&file),
            // Its files went since the last look: the downloads folder.
            None => open_dir(&folder()),
        }
    });
}

#[derive(Debug, PartialEq)]
enum Shown {
    Folder(PathBuf),
    File(PathBuf),
}

/// What Show in folder shows of a list: the folder its songs were saved in (`own`), one
/// under the downloads folder `root` (`is_list_dir`) before one elsewhere; else the first of its
/// songs' files (`files`, in its order) in the folder that has most of them.
fn to_show(own: Vec<PathBuf>, files: Vec<PathBuf>, root: &Path) -> Option<Shown> {
    let dirs = || own.iter().filter_map(|p| p.parent());
    if let Some(dir) = dirs().filter(|d| is_list_dir(d, root)).min().or_else(|| dirs().min()) {
        return Some(Shown::Folder(dir.to_path_buf()));
    }
    // Each file once (two rows can be one song), in the list's order.
    let mut seen = HashSet::new();
    let files: Vec<&PathBuf> = files.iter().filter(|f| seen.insert(*f)).collect();
    let mut count: HashMap<&Path, usize> = HashMap::new();
    for dir in files.iter().filter_map(|f| f.parent()) {
        *count.entry(dir).or_default() += 1;
    }
    // Most files, then the first folder by name: the same one every time.
    let (dir, _) = count.into_iter().max_by(|(a, x), (b, y)| x.cmp(y).then(b.cmp(a)))?;
    files.into_iter().find(|f| f.parent() == Some(dir)).map(|f| Shown::File(f.clone()))
}

fn candidate_paths(st: &State, e: &Entry) -> Vec<PathBuf> {
    std::iter::once(&e.path)
        .chain(e.copies.iter().map(|c| &c.path))
        .flat_map(|p| [Some(p), st.moved.get(p)])
        .flatten()
        .cloned()
        .collect()
}

/// The song's file, if it's downloaded and still there.
pub fn path(video_id: &str) -> Option<PathBuf> {
    let candidates = {
        let st = STATE.read().unwrap();
        candidate_paths(&st, st.index.get(video_id)?)
    };
    candidates.into_iter().find(|p| p.is_file())
}

/// The file of a downloaded song, or of a music video's song version: what its menu
/// shows in the folder. Disk work.
pub fn file_for(t: &Track) -> Option<PathBuf> {
    path(&t.id).or_else(|| {
        let candidates = {
            let st = STATE.read().unwrap();
            candidate_paths(&st, entry_for(&st, t)?)
        };
        candidates.into_iter().find(|p| p.is_file())
    })
}

/// All existing files of `video_id` on disk (primary and copies), resolved across moves.
fn paths_of(video_id: &str) -> Vec<PathBuf> {
    let candidates = {
        let st = STATE.read().unwrap();
        let Some(e) = st.index.get(video_id) else { return Vec::new() };
        candidate_paths(&st, e)
    };
    let mut seen = HashSet::new();
    candidates.into_iter().filter(|p| p.is_file() && seen.insert(p.clone())).collect()
}

/// Whether all these songs are downloaded, as last looked (no look at the files now, so
/// it's quick enough for the UI thread; startup and Library › Downloads look).
/// A music video counts when its song version is.
#[cfg(test)]
pub fn all_listed(tracks: &[Track]) -> bool {
    let st = STATE.read().unwrap();
    let videos = song_versions(&st, tracks);
    tracks.iter().all(|t| listed_now(&st, &videos, t))
}

/// Whether all these songs are downloaded (and, with `per_list` on, already have a file
/// in `id`'s own folder), as last looked (see `all_listed`).
pub fn all_listed_in(id: &str, tracks: &[Track]) -> bool {
    let st = STATE.read().unwrap();
    if !st.per_list {
        let videos = song_versions(&st, tracks);
        return tracks.iter().all(|t| listed_now(&st, &videos, t));
    }
    tracks.iter().all(|t| entry_for(&st, t).is_some_and(|e| e.list.as_deref() == Some(id) || e.copies.iter().any(|c| c.list == id)))
}

/// Whether this song is downloaded (or, a music video, its song version), as last looked
/// (see `all_listed`): for the mark on its row.
pub fn is_listed(t: &Track) -> bool {
    entry_for(&STATE.read().unwrap(), t).is_some()
}

pub struct PlaybackFile {
    pub song: Option<Track>,
    path: PathBuf,
    duration_ms: u64,
    loudness_db: Option<f32>,
}

fn find_any(paths: &[PathBuf]) -> Option<PathBuf> {
    paths.iter().find_map(|p| find(p))
}

/// Playback prefers the listed upload, then a downloaded song version if allowed.
/// The check uses either the last known availability or the file itself. Copy only
/// the candidates so a disk check never holds the index lock.
fn resolve_playback(id: &str, allow_song: bool, clean: bool, mut pick: impl FnMut(&str, &[PathBuf], bool) -> Option<PathBuf>) -> Option<PlaybackFile> {
    let candidates = {
        let st = STATE.read().unwrap();
        let file = |id: &str, e: &Entry, song| {
            let paths = e.all_paths().map(Path::to_path_buf).collect::<Vec<_>>();
            (id.to_owned(), !st.gone.contains(id), paths, song, e.duration_ms, e.loudness_db)
        };
        let own = st.index.get(id).map(|e| file(id, e, None));
        let songs = st.by_video.get(id).filter(|_| allow_song).into_iter().flatten().filter_map(|id| {
            let e = st.index.get(id)?;
            let song = e.song.as_ref().or(e.track.as_ref()).filter(|t| !(clean && t.explicit))?;
            Some(file(id, e, Some(song.clone())))
        });
        own.into_iter().chain(songs).collect::<Vec<_>>()
    };
    candidates.into_iter().find_map(|(id, listed, paths, song, duration_ms, loudness_db)| {
        let path = pick(&id, &paths, listed)?;
        Some(PlaybackFile { song, path, duration_ms, loudness_db })
    })
}

/// A kept playlist row's playability as last checked, without touching the disk.
pub fn can_play(t: &Track, allow_song: bool, clean: bool) -> bool {
    resolve_playback(&t.id, allow_song && t.music_video, clean, |_, paths, listed| {
        listed.then(|| paths.first().cloned()).flatten()
    })
    .is_some()
}

/// The downloaded file playback can use. Disk work.
pub fn playback_file(id: &str, allow_song: bool, clean: bool) -> Option<PlaybackFile> {
    resolve_playback(id, allow_song, clean, |_, paths, _| find_any(paths))
}

#[derive(Default)]
pub struct CheckedPlaylist {
    pub queue: Option<(Vec<Track>, usize)>,
    pub missing: HashSet<String>,
}

/// Check only the files these rows could play, and keep each occurrence in order.
pub fn check_playback_queue(tracks: Vec<Track>, picked: Option<usize>, allow_song: bool, clean: bool) -> CheckedPlaylist {
    let since = saves();
    let mut checked: HashMap<String, (Vec<PathBuf>, Option<PathBuf>)> = HashMap::new();
    let mut queue = Vec::new();
    let mut start = picked.is_none().then_some(0);
    for (i, t) in tracks.into_iter().enumerate() {
        let file = resolve_playback(&t.id, allow_song && t.music_video, clean, |id, paths, _| {
            if let Some((checked_paths, found)) = checked.get(id)
                && checked_paths == paths
            {
                return found.clone();
            }
            let found = find_any(paths);
            checked.insert(id.to_owned(), (paths.to_vec(), found.clone()));
            found
        });
        if file.is_some() {
            if picked == Some(i) {
                start = Some(queue.len());
            }
            queue.push(t);
        }
    }
    // Apply only these observations, leaving alone files saved again during the check.
    let mut st = STATE.write().unwrap();
    let saved: HashSet<_> = st.saved.get(since..).unwrap_or_default().iter().cloned().collect();
    let mut missing = HashSet::new();
    let mut changed = false;
    for (id, (paths, found)) in checked {
        let unchanged = st.index.get(&id).is_some_and(|e| e.all_paths().eq(paths.iter().map(PathBuf::as_path)));
        if !saved.contains(&id) && unchanged {
            if found.is_some() {
                changed |= st.gone.remove(&id);
            } else {
                changed |= st.gone.insert(id.clone());
                missing.insert(id);
            }
        }
    }
    if changed {
        LOOKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    let queue = start.filter(|_| !queue.is_empty()).map(|i| (queue, i));
    CheckedPlaylist { queue, missing }
}

/// Whether any of these songs are downloaded, as last looked (see `all_listed`).
pub fn any_listed(tracks: &[Track]) -> bool {
    let st = STATE.read().unwrap();
    let videos = song_versions(&st, tracks);
    tracks.iter().any(|t| listed_now(&st, &videos, t))
}

/// Whether songs were saved in the album or playlist `id`'s own folder, as last looked.
pub fn has_list_folder(id: &str) -> bool {
    let st = STATE.read().unwrap();
    st.index.iter().any(|(song, e)| (e.list.as_deref() == Some(id) || e.copies.iter().any(|c| c.list == id)) && !st.gone.contains(song))
}

/// A downloaded song of the album or playlist `id` whose file is here, so its cover can
/// stand in for the list's when that can't be fetched, as offline.
pub fn song_of_list(id: &str) -> Option<String> {
    let st = STATE.read().unwrap();
    list_song(&st.index, &st.gone, id).map(str::to_owned)
}

/// [`song_of_list`] from `index`: one saved in the list's folder, kept for it, or on the
/// album. The same one each time, so the cover doesn't change from frame to frame.
fn list_song<'a>(index: &'a HashMap<String, Entry>, gone: &HashSet<String>, id: &str) -> Option<&'a str> {
    let on_album = |e: &Entry| e.track.as_ref().or(e.song.as_ref()).and_then(|t| t.album.as_ref()).and_then(|a| a.id.as_deref()) == Some(id);
    let of_list = |e: &Entry| e.list.as_deref() == Some(id) || e.copies.iter().any(|c| c.list == id) || e.kept_for.iter().any(|l| l == id) || on_album(e);
    index.iter().filter(|(song, e)| !gone.contains(*song) && of_list(e)).map(|(song, _)| song.as_str()).min()
}

/// The music videos whose song versions are downloaded, when there are any among `tracks`.
fn song_versions<'a>(st: &'a State, tracks: &[Track]) -> HashSet<&'a str> {
    match tracks.iter().any(|t| t.music_video) {
        true => st.index.iter().filter(|(id, _)| !st.gone.contains(*id)).flat_map(|(_, e)| e.stands_for.iter().chain(&e.videos)).map(String::as_str).collect(),
        false => HashSet::new(),
    }
}

fn listed_now(st: &State, videos: &HashSet<&str>, t: &Track) -> bool {
    (st.index.contains_key(&t.id) && !st.gone.contains(&t.id)) || (t.music_video && videos.contains(t.id.as_str()))
}

/// The entry of a song's file, or of a music video's song version, unless it was gone
/// when last looked.
fn entry_for<'a>(st: &'a State, t: &Track) -> Option<&'a Entry> {
    let here = |(id, e): (&String, &'a Entry)| (!st.gone.contains(id)).then_some(e);
    st.index.get_key_value(&t.id).and_then(here).or_else(|| match t.music_video {
        true => st.by_video.get(&t.id).into_iter().flatten().filter_map(|id| st.index.get_key_value(id)).find_map(here),
        false => None,
    })
}

/// The downloaded song version of the music video `video_id`, if its file is still there.
pub fn song_for(video_id: &str) -> Option<Track> {
    let st = STATE.read().unwrap();
    st.index
        .values()
        .find(|e| e.stands_for(video_id) && there(&st, e).is_some())
        .and_then(|e| e.song.clone().or_else(|| e.track.clone()))
}

/// The file `id` plays from: its own, or its song version's when it's a music video.
fn file_of(id: &str) -> Option<PathBuf> {
    let st = STATE.read().unwrap();
    // A file that's gone isn't played from (`entry_for`), so it isn't read either.
    // Only the song versions' files are looked at, not every download's.
    st.index.get(id).and_then(|e| there(&st, e)).or_else(|| st.index.values().filter(|e| e.stands_for(id)).find_map(|e| there(&st, e)))
}

/// The cover tagged in `id`'s downloaded file (see `file_of`), for the background's
/// colours when the art can't be fetched, as offline. Reads the file: disk work.
pub fn cover(id: &str) -> Option<Vec<u8>> {
    let path = file_of(id)?;
    read_file(&STATE, &path, read_tags).inspect_err(|e| log::debug!("no cover from {}: {e:#}", path.display())).ok()?.cover
}

/// The downloaded song `song_id` is the song version of the music video `video_id` too.
/// Writes the index: disk work.
pub fn link_video(song_id: &str, video_id: &str) {
    {
        let mut st = STATE.write().unwrap();
        let Some(e) = st.index.get_mut(song_id) else { return };
        if !add_video(&mut e.stands_for, &mut e.videos, video_id) {
            return;
        }
        if e.song.is_none() {
            e.song = e.track.clone();
        }
        st.relink();
    }
    write_index();
}

/// The song's file if it's downloaded and still there; then, given `for_video`, it's
/// that music video's song version too. Disk work.
pub fn reuse(song_id: &str, for_video: Option<&str>) -> Option<PathBuf> {
    let path = path(song_id)?;
    if let Some(v) = for_video {
        link_video(song_id, v);
    }
    Some(path)
}

/// Make a song version stand for the music video `video_id` too: the first one it's
/// for, else one more. False when it did already.
fn add_video(first: &mut Option<String>, videos: &mut Vec<String>, video_id: &str) -> bool {
    if first.as_deref() == Some(video_id) || videos.iter().any(|v| v == video_id) {
        return false;
    }
    match first {
        None => *first = Some(video_id.to_owned()),
        Some(_) => videos.push(video_id.to_owned()),
    }
    true
}

/// Every downloaded song whose file is still there, newest first: Library › Downloads.
/// A song version is listed as the song (its file plays for the music video too).
pub fn all() -> Vec<Track> {
    let (entries, since) = {
        let st = STATE.read().unwrap();
        (st.index.iter().map(|(id, e)| (id.clone(), e.clone())).collect::<Vec<_>>(), st.saved.len())
    };
    let mut missing = Vec::new();
    let mut found: Vec<(std::time::SystemTime, Track)> = entries
        .into_iter()
        .filter_map(|(id, mut e)| {
            let meta = std::fs::metadata(&e.path).ok().filter(|m| m.is_file()).or_else(|| {
                let p = find(&e.path).or_else(|| e.copies.iter().find_map(|c| find(&c.path)))?;
                let meta = std::fs::metadata(&p).ok().filter(|m| m.is_file())?;
                e.path = p;
                Some(meta)
            });
            let Some(meta) = meta else {
                missing.push((id, e.path));
                return None;
            };
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            Some((modified, listed(id, e)))
        })
        .collect();
    set_gone(missing, since);
    found.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    found.into_iter().map(|(_, t)| t).collect()
}

/// How many songs have been saved this session. Read before `all`: `saved_since` from
/// it gives the ones saved after.
pub fn saves() -> usize {
    STATE.read().unwrap().saved.len()
}

/// The songs saved this session after the first `from`, newest first (each once), and
/// where to ask from next time. From the index alone, no look at the disk: quick enough
/// for the UI thread as each song of a run lands.
pub fn saved_since(from: usize) -> (usize, Vec<Track>) {
    let st = STATE.read().unwrap();
    let mut seen = HashSet::new();
    let tracks = st
        .saved
        .get(from..)
        .unwrap_or_default()
        .iter()
        .rev()
        .filter(|id| seen.insert(id.as_str()))
        .filter_map(|id| Some(listed(id.clone(), st.index.get(id)?.clone())))
        .collect();
    (st.saved.len(), tracks)
}

/// A downloaded song as Library › Downloads lists it: as the song (its file plays for the
/// music video too).
fn listed(id: String, e: Entry) -> Track {
    let mut t = e.track.or(e.song).unwrap_or_else(|| from_tags(&id, &e.path));
    t.id = id;
    (t.music_video, t.video) = (false, false);
    if e.duration_ms > 0 {
        t.duration = Some((e.duration_ms / 1000) as u32);
    }
    t
}

/// A song downloaded before the index kept its details: title, artists and album from
/// the file's tags, else the file's name.
fn from_tags(id: &str, path: &Path) -> Track {
    let tags = read_file(&STATE, path, read_tags).unwrap_or_default();
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| id.to_owned());
    let link = |name: String| crate::model::Link { name, id: None };
    Track {
        id: id.to_owned(),
        title: tags.title.unwrap_or(name),
        artists: tags.artists.into_iter().map(link).collect(),
        album: tags.album.map(link),
        track_nr: tags.track_nr,
        explicit: tags.explicit,
        ..Default::default()
    }
}

/// What a downloaded file's tags say, .m4a, .opus or .mp3 (or .flac or .wav, saved from
/// one of the user's sources).
#[derive(Default, Debug, PartialEq)]
struct FileTags {
    title: Option<String>,
    artists: Vec<String>,
    album: Option<String>,
    track_nr: Option<u16>,
    explicit: bool,
    cover: Option<Vec<u8>>,
    lyrics: Option<String>,
}

/// Vorbis comment names: the usual ones, and Explicit as foobar2000 and MusicBrainz
/// Picard write it.
const TITLE: &str = "TITLE";
const ARTIST: &str = "ARTIST";
const ALBUM_ARTIST: &str = "ALBUMARTIST";
const ALBUM: &str = "ALBUM";
const TRACK_NUMBER: &str = "TRACKNUMBER";
const ADVISORY: &str = "ITUNESADVISORY";
const LYRICS: &str = "LYRICS";

/// ID3v2 frames and descriptions; the explicit one as a TXXX, as in an .opus.
const ID3_TITLE: &str = "TIT2";
const ID3_ARTIST: &str = "TPE1";
const ID3_ALBUM_ARTIST: &str = "TPE2";
const ID3_ALBUM: &str = "TALB";
const ID3_TRACK: &str = "TRCK";
/// Several artists in one TPE1, as Windows writes and reads them.
const ID3_ARTISTS_SEP: &str = "; ";

/// What a downloaded file is, which says how it's tagged.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Container {
    /// AAC in MP4.
    M4a,
    /// Opus in Ogg.
    Opus,
    Mp3,
    /// A file of one of the user's sources, saved as it came.
    Flac,
    Wav,
}

impl Container {
    /// A file's, by its name: as it was saved.
    fn of_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "m4a" => Some(Self::M4a),
            "opus" | "ogg" => Some(Self::Opus),
            "mp3" => Some(Self::Mp3),
            "flac" => Some(Self::Flac),
            "wav" => Some(Self::Wav),
            _ => None,
        }
    }

    /// Downloaded audio's, by how it starts. WebM (Opus as YouTube sends it) is none of
    /// these until it's laid out as Ogg.
    fn of_bytes(audio: &[u8]) -> Option<Self> {
        if audio.get(4..8) == Some(b"ftyp") {
            Some(Self::M4a)
        } else if audio.starts_with(b"OggS") {
            // An Ogg holding something else (FLAC) isn't tagged as an .opus is.
            crate::stream::opus_container(audio).then_some(Self::Opus)
        } else if audio.starts_with(b"fLaC") {
            Some(Self::Flac)
        } else if audio.starts_with(b"RIFF") && audio.get(8..12) == Some(b"WAVE") {
            Some(Self::Wav)
        } else if crate::mp3::is_mp3(audio) {
            Some(Self::Mp3)
        } else {
            None
        }
    }

    fn ext(self) -> &'static str {
        match self {
            Self::M4a => "m4a",
            Self::Opus => if opus_as_ogg() { "ogg" } else { "opus" },
            Self::Mp3 => "mp3",
            Self::Flac => "flac",
            Self::Wav => "wav",
        }
    }
}

fn read_tags(path: &Path) -> anyhow::Result<FileTags> {
    let container = Container::of_path(path);
    if container == Some(Container::Flac) {
        let flac = Flac::read(path)?;
        let tag = flac.comments();
        let text = |key| tag.get(key).map(str::to_owned);
        let pictures = || flac.blocks.iter().filter(|(kind, _)| *kind == Flac::PICTURE).filter_map(|(_, block)| flac_picture_of(block));
        let front = pictures().find(|(kind, _, _)| *kind == 3).or_else(|| pictures().next());
        return Ok(FileTags {
            title: text(TITLE),
            artists: tag.all(ARTIST).map(str::to_owned).collect(),
            album: text(ALBUM),
            track_nr: tag.get(TRACK_NUMBER).and_then(|n| n.split('/').next()?.trim().parse().ok()),
            explicit: tag.get(ADVISORY) == Some("1"),
            cover: front.map(|(_, _, data)| data.to_vec()),
            lyrics: text(LYRICS),
        });
    }
    if matches!(container, Some(Container::Mp3 | Container::Wav)) {
        let tag = if container == Some(Container::Wav) { wav_tags(path)? } else { mp3_tags(path)? };
        let text = |id: &'static str| tag.get_text(&id3_id(id)).map(str::to_owned);
        let pictures = || tag.iter().filter_map(|f| match f {
            lofty::id3::v2::Frame::Picture(p) => Some(&p.picture),
            _ => None,
        });
        let front = pictures().find(|p| p.pic_type() == lofty::picture::PictureType::CoverFront).or_else(|| pictures().next());
        return Ok(FileTags {
            title: text(ID3_TITLE),
            artists: tag.get_texts(&id3_id(ID3_ARTIST)).into_iter().flatten().flat_map(|a| a.split(ID3_ARTISTS_SEP)).map(str::to_owned).collect(),
            album: text(ID3_ALBUM),
            track_nr: tag.get_text(&id3_id(ID3_TRACK)).and_then(|n| n.split('/').next()?.trim().parse().ok()),
            explicit: tag.get_user_text(ADVISORY) == Some("1"),
            cover: front.map(|p| p.data().to_vec()),
            lyrics: tag.unsync_text().next().map(|l| l.content.to_string()),
        });
    }
    if container == Some(Container::Opus) {
        use lofty::ogg::OggPictureStorage;
        let tag = opus_tags(path)?;
        let text = |key| tag.get(key).map(str::to_owned);
        let front = tag.pictures().iter().find(|(p, _)| p.pic_type() == lofty::picture::PictureType::CoverFront);
        return Ok(FileTags {
            title: text(TITLE),
            artists: tag.get_all(ARTIST).map(str::to_owned).collect(),
            album: text(ALBUM),
            // "3" or "3/12".
            track_nr: tag.get(TRACK_NUMBER).and_then(|n| n.split('/').next()?.trim().parse().ok()),
            explicit: tag.get(ADVISORY) == Some("1"),
            cover: front.or(tag.pictures().first()).map(|(p, _)| p.data().to_vec()),
            lyrics: text(LYRICS),
        });
    }
    let tag = mp4ameta::Tag::read_from_path(path)?;
    Ok(FileTags {
        title: tag.title().map(str::to_owned),
        artists: tag.artists().map(str::to_owned).collect(),
        album: tag.album().map(str::to_owned),
        track_nr: tag.track_number(),
        explicit: tag.advisory_rating() == Some(mp4ameta::AdvisoryRating::Explicit),
        cover: tag.artwork().map(|img| img.data.to_vec()),
        lyrics: tag.lyrics().map(str::to_owned),
    })
}

/// An .opus file's Vorbis comments (with its pictures).
fn opus_tags(path: &Path) -> anyhow::Result<lofty::ogg::tag::VorbisComments> {
    use lofty::prelude::*;
    let mut file = std::fs::File::open(path)?;
    let opus = lofty::ogg::OpusFile::read_from(&mut file, lofty::config::ParseOptions::new().read_properties(false))?;
    Ok(opus.vorbis_comments().clone())
}

fn id3_id(id: &'static str) -> lofty::id3::v2::FrameId<'static> {
    lofty::id3::v2::FrameId::Valid(std::borrow::Cow::Borrowed(id))
}

/// An .mp3 file's ID3v2 tag (empty when it has none).
fn mp3_tags(path: &Path) -> anyhow::Result<lofty::id3::v2::Id3v2Tag> {
    use lofty::prelude::*;
    let mut file = std::fs::File::open(path)?;
    let mut mp3 = lofty::mpeg::MpegFile::read_from(&mut file, lofty::config::ParseOptions::new().read_properties(false))?;
    Ok(mp3.remove_id3v2().unwrap_or_default())
}

/// How .mp3 tags are written: ID3v2.3, which Windows' Explorer and its players read.
fn id3_options() -> lofty::config::WriteOptions {
    lofty::config::WriteOptions::default().use_id3v23(true)
}

/// The lyrics frame: unsynchronized lyrics, as other players read them (LRC when timed).
fn id3_lyrics(text: &str) -> lofty::id3::v2::Frame<'static> {
    let frame = lofty::id3::v2::UnsynchronizedTextFrame::new(lofty::TextEncoding::UTF16, *b"XXX", String::new(), text.to_owned());
    lofty::id3::v2::Frame::UnsynchronizedText(frame)
}

/// A downloaded song that was saved without its plays (the list it came from had none).
pub fn lacks_plays(video_id: &str) -> bool {
    STATE.read().unwrap().index.get(video_id).and_then(|e| e.track.as_ref()).is_some_and(|t| t.plays.is_none())
}

/// Keep a downloaded song's plays, looked up after it was saved.
pub fn set_plays(video_id: &str, plays: u64) {
    {
        let mut st = STATE.write().unwrap();
        let Some(t) = st.index.get_mut(video_id).and_then(|e| e.track.as_mut()) else { return };
        t.plays = Some(plays);
    }
    write_index();
}

/// A downloaded song's length in seconds, as its file has it.
pub fn duration(video_id: &str) -> Option<u32> {
    let ms = STATE.read().unwrap().index.get(video_id).map(|e| e.duration_ms)?;
    (ms > 0).then_some((ms / 1000) as u32)
}

/// Where a song's lyrics are kept: `<data dir>/lyrics/<video id>.json`.
fn lyrics_file(video_id: &str) -> Option<PathBuf> {
    let id: String = video_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let dir = STATE.read().unwrap().file.parent()?.join("lyrics");
    (!id.is_empty()).then(|| dir.join(format!("{id}.json")))
}

/// A downloaded song's lyrics file: every source that had lyrics, and the source its
/// audio file's lyrics tag was last written from.
#[derive(Serialize, Deserialize)]
struct SavedLyrics {
    #[serde(flatten)]
    set: LyricsSet,
    /// The source's key ("" for none). Not there in lyrics saved before it was kept: their
    /// file's tag is brought in line once, the next time the song plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tagged: Option<String>,
}

fn read_saved(file: &Path) -> Option<SavedLyrics> {
    let saved: SavedLyrics = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    (!saved.set.sources.is_empty()).then_some(saved)
}

/// The lyrics saved for a downloaded song, every source that had them.
pub fn saved_lyrics(video_id: &str) -> Option<LyricsSet> {
    path(video_id)?;
    read_saved(&lyrics_file(video_id)?).map(|s| s.set)
}

/// How long ago a downloaded song's lyrics were last saved. None when unknown, or when
/// the file is dated later than now (the clock was put back): they're looked up again.
pub fn saved_lyrics_age(video_id: &str) -> Option<std::time::Duration> {
    file_age(&lyrics_file(video_id)?)
}

fn file_age(file: &Path) -> Option<std::time::Duration> {
    let saved = std::fs::metadata(file).ok()?.modified().ok()?;
    std::time::SystemTime::now().duration_since(saved).ok()
}

/// Keep a downloaded song's lyrics for offline, and bring the file's lyrics tag (for
/// other players) up to date. Nothing for a song that isn't downloaded, or lyrics that
/// are empty.
pub fn save_lyrics(video_id: &str, set: &LyricsSet) {
    save_lyrics_if(video_id, set, || true);
}

/// `save_lyrics`, when `keep` (asked once it's this write's turn) still wants it: an
/// automatic look that finished after custom lyrics were saved doesn't write over them.
pub fn save_lyrics_if(video_id: &str, set: &LyricsSet, keep: impl FnOnce() -> bool) {
    let Some(file) = lyrics_file(video_id) else { return };
    if set.sources.is_empty() {
        return;
    }
    // The lyrics and the tag noted with them are written together, so a retag can't put
    // back what they replace.
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let audios = paths_of(video_id);
    if !audios.is_empty() && keep() {
        save_locked_all(&audios, &file, video_id, set, chosen_source);
    }
}

/// Write `set` to the lyrics `file` and every file's tag in `audios`. Call with `WRITING`
/// held. A tag that couldn't be written isn't noted: it's tried again the next time the
/// song plays.
fn save_locked_all(audios: &[PathBuf], file: &Path, video_id: &str, set: &LyricsSet, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>) {
    let tagged = tag_lyrics_all_locked(audios, video_id, set, chosen).map(tag_key);
    let json = serde_json::to_vec(&SavedLyrics { set: set.clone(), tagged }).unwrap_or_default();
    let saved = file.parent().map(std::fs::create_dir_all).transpose().and_then(|_| std::fs::write(file, json));
    if let Err(e) = saved {
        log::warn!("couldn't save the lyrics of {video_id}: {e}");
    }
}

/// A downloaded song's custom lyrics were cleared: it keeps the automatic `set` instead,
/// and when the look finished and found none, the custom lyrics it was saved and tagged
/// with go, its other tags staying. A look that failed part way (`incomplete`) and found
/// nothing leaves the file and tag alone. Nothing when `keep` (asked once it's this
/// write's turn) no longer wants it, as when custom lyrics were saved again meanwhile.
/// The saved lyrics that couldn't be removed are an error.
pub fn reset_lyrics(video_id: &str, set: &LyricsSet, keep: impl FnOnce() -> bool) -> std::io::Result<()> {
    let Some(file) = lyrics_file(video_id) else { return Ok(()) };
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let audios = paths_of(video_id);
    if audios.is_empty() {
        return Ok(());
    }
    reset_files_locked(&audios, &file, video_id, set, chosen_source, keep)
}

#[cfg(test)]
fn reset_files(audio: &Path, file: &Path, video_id: &str, set: &LyricsSet, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>, keep: impl FnOnce() -> bool) -> std::io::Result<()> {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    reset_files_locked(&[settled(audio)], file, video_id, set, chosen, keep)
}

fn reset_files_locked(audios: &[PathBuf], file: &Path, video_id: &str, set: &LyricsSet, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>, keep: impl FnOnce() -> bool) -> std::io::Result<()> {
    if !keep() {
        return Ok(());
    }
    if !set.sources.is_empty() {
        save_locked_all(audios, file, video_id, set, chosen);
        return Ok(());
    }
    if set.incomplete {
        return Ok(());
    }
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    for audio in audios {
        if let Some(container) = Container::of_path(audio)
            && let Err(e) = write_lyrics(audio, container, None)
        {
            log::warn!("couldn't clear the lyrics tag of {}: {e:#}", audio.display());
        }
    }
    Ok(())
}

/// A downloaded song with custom lyrics keeps those: saved and tagged when what it has
/// is something else (they were set before it was downloaded, say), and a tag that
/// couldn't be written is tried again. `custom` is read once it's this write's turn, so
/// a reset or newer save meanwhile isn't undone.
pub fn keep_custom_lyrics(video_id: &str, custom: impl FnOnce() -> Option<LyricsSet>) {
    let Some(file) = lyrics_file(video_id) else { return };
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let audios = paths_of(video_id);
    if !audios.is_empty() {
        keep_custom_files_locked(&audios, &file, video_id, chosen_source, custom);
    }
}

#[cfg(test)]
fn keep_custom_files(audio: &Path, file: &Path, video_id: &str, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>, custom: impl FnOnce() -> Option<LyricsSet>) {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    keep_custom_files_locked(&[settled(audio)], file, video_id, chosen, custom);
}

fn keep_custom_files_locked(audios: &[PathBuf], file: &Path, video_id: &str, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>, custom: impl FnOnce() -> Option<LyricsSet>) {
    let Some(set) = custom().filter(|s| !s.sources.is_empty()) else { return };
    let json = |s: &LyricsSet| serde_json::to_value(s).ok();
    match read_saved(file) {
        Some(saved) if json(&saved.set) == json(&set) => {
            sync_tag_locked_all(audios, file, video_id, chosen, saved, false);
        }
        _ => save_locked_all(audios, file, video_id, &set, chosen),
    }
}

/// Bring a downloaded song's lyrics tag in line with its saved lyrics across all files.
fn retag(video_id: &str) {
    if let Some(file) = lyrics_file(video_id) {
        let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let audios = paths_of(video_id);
        if let Some(saved) = (!audios.is_empty()).then(|| read_saved(&file)).flatten() {
            sync_tag_locked_all(&audios, &file, video_id, chosen_source, saved, true);
        }
    }
}

/// A downloaded song plays with lyrics saved recently enough not to be looked up again:
/// when the source its file's tag should hold has changed since it was written (the
/// source order did, say), the tag follows. No lookup, and nothing written otherwise.
pub fn follow_lyric_choice(video_id: &str) {
    if let Some(file) = lyrics_file(video_id) {
        let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let audios = paths_of(video_id);
        if let Some(saved) = (!audios.is_empty()).then(|| read_saved(&file)).flatten() {
            sync_tag_locked_all(&audios, &file, video_id, chosen_source, saved, false);
        }
    }
}

/// Retag `audio` from the lyrics saved in `file` (`always`, or when the source `chosen`
/// picks isn't the one last tagged), and note the source there, leaving the file's age
/// as it was: it still says when the lyrics were last looked up. True when it retagged;
/// a tag that couldn't be written isn't noted.
#[cfg(test)]
fn sync_tag(audio: &Path, file: &Path, video_id: &str, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>, always: bool) -> bool {
    // Read once it's this one's turn, so lyrics saved meanwhile aren't written over.
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(saved) = read_saved(file) else { return false };
    sync_tag_locked_all(&[settled(audio)], file, video_id, chosen, saved, always)
}

/// `sync_tag` with `WRITING` held and `saved` read from `file` under it.
fn sync_tag_locked_all(audios: &[PathBuf], file: &Path, video_id: &str, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>, mut saved: SavedLyrics, always: bool) -> bool {
    let behind = |saved: &SavedLyrics, key: &str| saved.tagged.as_deref() != Some(key);
    if !always && !behind(&saved, &tag_key(chosen(video_id, &saved.set))) {
        return false;
    }
    // What's noted is the source the tag was just written from, once every file has it.
    let Some(source) = tag_lyrics_all_locked(audios, video_id, &saved.set, chosen) else { return false };
    let key = tag_key(source);
    if behind(&saved, &key) {
        saved.tagged = Some(key);
        let modified = std::fs::metadata(file).and_then(|m| m.modified());
        let kept = std::fs::write(file, serde_json::to_vec(&saved).unwrap_or_default())
            .and_then(|_| std::fs::File::options().write(true).open(file)?.set_modified(modified?));
        if let Err(e) = kept {
            log::warn!("couldn't note the lyrics tag of {video_id}: {e}");
        }
    }
    true
}

/// The source `video_id`'s file's lyrics tag is written from, by the listener's choice.
pub fn chosen_source(video_id: &str, set: &LyricsSet) -> Option<Provider> {
    let c = CHOICE.read().unwrap();
    crate::lyrics::choose(&c.order, &c.pins, video_id, set)
}

fn tag_key(source: Option<Provider>) -> String {
    source.map_or("", |p| p.key()).to_owned()
}

/// Write the lyrics tag `video_id`'s files should have, when they have something else. Call
/// with `WRITING` held: what they should hold is worked out once it's this one's turn, so a
/// write that waited can't put back a pick or setting that a write before it replaced.
/// The source (`chosen` picks it) the tags were written from, or that it would be for
/// files that have none; None when any tag couldn't be written.
fn tag_lyrics_all_locked(audios: &[PathBuf], video_id: &str, set: &LyricsSet, chosen: impl Fn(&str, &LyricsSet) -> Option<Provider>) -> Option<Option<Provider>> {
    if audios.is_empty() {
        return None;
    }
    let source = chosen(video_id, set);
    let want = {
        let c = CHOICE.read().unwrap();
        let shift = source.and_then(|p| c.offsets.get(&format!("{video_id}|{}", p.key()))).map_or(0, |s| (s * 1000.0).round() as i32);
        tag_text(set, source, file_lyrics(), shift)
    };
    let mut all_ok = true;
    for audio in audios {
        // Only .m4a, .opus, .mp3, .flac and .wav files are tagged (title, cover and all).
        let Some(container) = Container::of_path(audio) else { continue };
        if let Err(e) = write_lyrics(audio, container, want.as_deref()) {
            log::warn!("couldn't tag the lyrics of {}: {e:#}", audio.display());
            all_ok = false;
        }
    }
    all_ok.then_some(source)
}

/// Set an .m4a, .opus, .mp3, .flac or .wav file's lyrics tag to `want` (none: no tag), when it holds
/// something else. Written to a copy that then takes the file's place, as a download
/// is: a write cut short (the app quit, the disk full) leaves the song as it was.
fn write_lyrics(audio: &Path, container: Container, want: Option<&str>) -> anyhow::Result<()> {
    let part = audio.with_extension(format!("{}.lyrics.part", container.ext()));
    let written = (|| -> anyhow::Result<()> {
        if container == Container::Flac {
            let mut flac = Flac::read(audio)?;
            let mut tag = flac.comments();
            if tag.get(LYRICS) == want && tag.all(LYRICS).count() <= 1 {
                return Ok(());
            }
            tag.remove(LYRICS);
            if let Some(w) = want {
                tag.items.push((LYRICS.to_owned(), w.to_owned()));
            }
            flac.set_comments(&tag);
            flac.write(audio, &part)?;
        } else if matches!(container, Container::Mp3 | Container::Wav) {
            use lofty::prelude::*;
            let wav = container == Container::Wav;
            let mut tag = if wav { wav_tags(audio)? } else { mp3_tags(audio)? };
            let has = tag.unsync_text().next().map(|l| l.content.as_ref());
            if has == want && tag.unsync_text().count() <= 1 {
                return Ok(());
            }
            tag.remove(&id3_id("USLT")).for_each(drop);
            if let Some(w) = want {
                tag.insert(id3_lyrics(w));
            }
            if wav {
                wav_write(audio, &part, &tag)?;
            } else {
                std::fs::copy(audio, &part)?;
                tag.save_to_path(&part, id3_options())?;
            }
        } else if container == Container::Opus {
            use lofty::prelude::*;
            let mut tag = opus_tags(audio)?;
            if tag.get(LYRICS) == want {
                return Ok(());
            }
            tag.remove(LYRICS).for_each(drop);
            if let Some(w) = want {
                tag.insert(LYRICS.to_owned(), w.to_owned());
            }
            std::fs::copy(audio, &part)?;
            tag.save_to_path(&part, lofty::config::WriteOptions::default())?;
        } else {
            let mut tag = mp4ameta::Tag::read_from_path(audio)?;
            if tag.lyrics() == want {
                return Ok(());
            }
            match want {
                Some(w) => tag.set_lyrics(w),
                None => tag.remove_lyrics(),
            }
            std::fs::copy(audio, &part)?;
            tag.write_to_path(&part)?;
        }
        std::fs::rename(&part, audio)?;
        Ok(())
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

/// What a file's lyrics tag holds: the `source`'s lyrics, as the setting says, timed
/// `shift_ms` later than the source has them.
fn tag_text(set: &LyricsSet, source: Option<Provider>, mode: FileLyrics, shift_ms: i32) -> Option<String> {
    let l = set.get(source?)?;
    let text = match mode {
        FileLyrics::Synced => crate::lyrics::to_lrc(l, shift_ms),
        FileLyrics::Plain => crate::lyrics::plain_words(l),
        FileLyrics::Off => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

/// A downloaded song's audio, as a complete stream buffer for playback.
pub fn open(video_id: &str) -> Option<Arc<Shared>> {
    let file = resolve_playback(video_id, false, false, |_, paths, _| find_any(paths))?;
    let data = read_file(&STATE, &file.path, |p| std::fs::read(p)).ok()?;
    log::info!("{video_id}: playing the downloaded file");
    let ext = file.path.extension().and_then(|e| e.to_str()).unwrap_or_default();
    let info = crate::quality::StreamInfo::downloaded(ext, &data, file.duration_ms);
    let shared = Shared::from_bytes(data, file.duration_ms, file.loudness_db);
    shared.set_info(info);
    Some(shared)
}

/// Write a downloaded song into the folder (`list`'s own, given one) and remember it.
/// Returns the file. `stands_for`: the music video `t` is the song version of.
pub fn save(t: &Track, audio: &[u8], duration_ms: u64, loudness_db: Option<f32>, cover: Option<Vec<u8>>, stands_for: Option<String>, list: Option<&ListFolder>) -> anyhow::Result<PathBuf> {
    let _staying = MOVING.read().unwrap_or_else(|e| e.into_inner());
    let _one = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    // Saved again, a song of a list's folder goes back in it (it stays that list's).
    let place = place_for(t, list)?;
    // Opus comes as WebM, and is saved as Ogg, which other players and tag editors take.
    let given = Container::of_bytes(audio);
    let ogg = match given {
        Some(_) => None,
        None => crate::opus::webm_to_ogg(audio).inspect_err(|e| log::warn!("{}: kept as WebM, not Ogg: {e:#}", t.id)).ok(),
    };
    let container = given.or(ogg.as_ref().map(|_| Container::Opus));
    let ext = container.map_or("webm", Container::ext);
    let audio = match ogg {
        Some(ogg) => ogg,
        None if given == Some(Container::M4a) => crate::m4a::unfragment(audio).unwrap_or_else(|| {
            // YouTube's files say they're DASH segments ("dash" brand); as a file of its
            // own, call it audio, which some players and Explorer go by.
            let mut audio = audio.to_vec();
            if audio.get(8..12) == Some(b"dash") {
                log::warn!("{}: kept fragmented, laid out unlike YouTube's", t.id);
                audio[8..12].copy_from_slice(b"M4A ");
            }
            audio
        }),
        None => audio.to_vec(),
    };
    save_as(t, ext, duration_ms, loudness_db, stands_for, place, |part| {
        std::fs::write(part, &audio)?;
        let tagged = match container {
            Some(Container::M4a) => tag(part, t, cover, false),
            Some(Container::Opus) => tag_opus(part, t, cover, false),
            Some(Container::Mp3) => tag_mp3(part, t, cover),
            // Only a source's file is one of these, and that's saved by `save_original`.
            Some(Container::Flac | Container::Wav) | None => Ok(()),
        };
        if let Err(e) = tagged {
            // Untagged audio still plays; keep it, as it was before a write cut short.
            log::warn!("couldn't tag {}: {e:#}", part.display());
            std::fs::write(part, &audio)?;
        }
        Ok(())
    })
}

/// Where a song being saved goes: the folder, the list whose folder that is, and the
/// file it has there already.
type Place = (PathBuf, Option<String>, Option<PathBuf>);

/// Where `t` is saved (`list`'s own folder, given one), with `save`'s lock held.
fn place_for(t: &Track, list: Option<&ListFolder>) -> anyhow::Result<Place> {
    let (mine, dirs, root) = {
        let st = STATE.read().unwrap();
        (st.index.get(&t.id).map(|e| (e.path.clone(), e.list.clone())), folders(&st.index), st.folder.clone())
    };
    let kept = mine.as_ref().and_then(|(p, list)| Some((p.parent()?, list.as_ref()?))).filter(|(d, _)| is_list_dir(d, &root));
    let (folder, list) = match (kept, list) {
        (Some((dir, id)), _) => (dir.to_path_buf(), Some(id.clone())),
        (None, Some(l)) => (list_dir(&dirs, &root, l), Some(l.id.clone())),
        (None, None) => (root, None),
    };
    std::fs::create_dir_all(&folder)?;
    Ok((folder, list, mine.map(|(p, _)| p)))
}

/// One save at a time: two songs of the same name would otherwise both find it free,
/// and two lists of the same name the same folder.
static SAVING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `save`, of a file `write` writes (to the `.part` it's given, which then takes the
/// song's name): a write that fails leaves no file and nothing in the index.
fn save_as(t: &Track, ext: &str, duration_ms: u64, loudness_db: Option<f32>, stands_for: Option<String>, (folder, list, mine): Place, write: impl FnOnce(&Path) -> anyhow::Result<()>) -> anyhow::Result<PathBuf> {
    // A file already there for this song is replaced; another song's isn't.
    let stem = file_stem(t);
    let mut path = folder.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() && Some(&path) != mine.as_ref() {
        path = folder.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    let part = path.with_extension(format!("{ext}.part"));
    // A retag of the file this replaces doesn't land between.
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = write(&part).and_then(|()| Ok(std::fs::rename(&part, &path)?)) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    // Still holding the write lock: a delete can't take the file away before its entry is in.
    {
        let mut st = STATE.write().unwrap();
        // Saved again, it stays the song version of the videos it was already.
        let (mut first, mut videos, copies, kept_for) = st.index.get(&t.id).map(|e| (e.stands_for.clone(), e.videos.clone(), e.copies.clone(), e.kept_for.clone())).unwrap_or_default();
        if let Some(v) = stands_for {
            add_video(&mut first, &mut videos, &v);
        }
        let song = first.is_some().then(|| t.clone());
        let track = Some(t.clone());
        st.gone.remove(&t.id);
        st.index.insert(t.id.clone(), Entry { path: path.clone(), duration_ms, loudness_db, stands_for: first, videos, song, track, list, copies, kept_for });
        st.saved.push(t.id.clone());
        st.relink();
    }
    drop(_writing);
    write_index();
    Ok(path)
}

/// Copy an already-downloaded song into `list`'s own folder when `per_list` is enabled
/// and that folder doesn't already have it. Returns the new path if copied.
pub fn copy_to_list(t: &Track, list: &ListFolder) -> anyhow::Result<Option<PathBuf>> {
    let _staying = MOVING.read().unwrap_or_else(|e| e.into_inner());
    let _one = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let (song_id, src, folder, taken) = {
        let st = STATE.read().unwrap();
        let Some((song_id, e)) = st.index.get_key_value(&t.id).or_else(|| {
            t.music_video.then(|| st.by_video.get(&t.id)).flatten().into_iter().flatten().find_map(|id| st.index.get_key_value(id))
        }) else {
            return Ok(None);
        };
        let has_path = |p: &PathBuf| [Some(p), st.moved.get(p)].into_iter().flatten().any(|q| q.is_file());
        if (e.list.as_deref() == Some(list.id.as_str()) && has_path(&e.path))
            || e.copies.iter().any(|c| c.list == list.id && has_path(&c.path))
        {
            return Ok(None);
        }
        let Some(src) = there(&st, e) else {
            return Ok(None);
        };
        let dirs = folders(&st.index);
        let folder = list_dir(&dirs, &st.folder, list);
        let taken: Vec<PathBuf> = std::iter::once(&e.path).chain(e.copies.iter().map(|c| &c.path)).cloned().collect();
        (song_id.clone(), src, folder, taken)
    };
    std::fs::create_dir_all(&folder)?;
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("m4a");
    let stem = src.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).map(str::to_owned).unwrap_or_else(|| file_stem(t));
    let mut path = folder.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() && !taken.contains(&path) {
        path = folder.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    let part = path.with_extension(format!("{ext}.part"));
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if !STATE.read().unwrap().index.contains_key(&song_id) {
        return Ok(None);
    }
    if let Err(e) = std::fs::copy(&src, &part).and_then(|_| std::fs::rename(&part, &path)) {
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    {
        let mut st = STATE.write().unwrap();
        if let Some(e) = st.index.get_mut(&song_id) {
            e.copies.retain(|c| c.list != list.id);
            if !(e.list.as_deref() == Some(list.id.as_str()) && e.path == path) {
                e.copies.push(ListCopy { list: list.id.clone(), path: path.clone() });
            }
        }
    }
    drop(_writing);
    write_index();
    LOOKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(Some(path))
}

/// Take a downloaded song off disk: its file, its lyrics, and its place in the index.
/// `None`: it wasn't downloaded (or was already deleted), so there was nothing to do.
pub fn delete(video_id: &str) -> anyhow::Result<Option<PathBuf>> {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let path = delete_held(video_id)?;
    drop(_writing);
    if path.is_some() {
        write_index();
    }
    Ok(path)
}

/// `delete`, with `WRITING` held and the index left to the caller to save.
fn delete_held(video_id: &str) -> anyhow::Result<Option<PathBuf>> {
    let (path, paths) = {
        let st = STATE.read().unwrap();
        let Some(e) = st.index.get(video_id) else {
            return Ok(None);
        };
        let primary = there(&st, e).unwrap_or_else(|| e.path.clone());
        let resolved = |p: &PathBuf| [Some(p), st.moved.get(p)].into_iter().flatten().find(|q| q.is_file()).cloned().unwrap_or_else(|| p.clone());
        let all_paths: Vec<PathBuf> = std::iter::once(&e.path)
            .chain(e.copies.iter().map(|c| &c.path))
            .map(resolved)
            .filter(|p| {
                let at = |other: &Entry| other.path == *p || st.moved.get(&other.path) == Some(p) || other.copies.iter().any(|c| c.path == *p || st.moved.get(&c.path) == Some(p));
                !st.index.iter().any(|(id, other)| id != video_id && at(other))
            })
            .collect();
        (primary, all_paths)
    };
    // Another song's file now has this name (this one's was moved away, and that one saved
    // in its place): only the entry goes.
    let mut removed = Vec::new();
    for p in &paths {
        match std::fs::remove_file(p) {
            Ok(()) => removed.push(p.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => removed.push(p.clone()),
            Err(e) => {
                if !removed.is_empty() {
                    let changed = {
                        let mut st = STATE.write().unwrap();
                        let moved = st.moved.clone();
                        let is_removed = |path: &PathBuf| {
                            let resolved = [Some(path), moved.get(path)].into_iter().flatten().find(|q| q.is_file()).unwrap_or(path);
                            removed.contains(path) || removed.contains(resolved)
                        };
                        if let Some(entry) = st.index.get_mut(video_id) {
                            let prev_copies = entry.copies.len();
                            entry.copies.retain(|c| !is_removed(&c.path));
                            let mut changed = entry.copies.len() != prev_copies;
                            if is_removed(&entry.path) {
                                changed = true;
                                if !entry.copies.is_empty() {
                                    let next = entry.copies.remove(0);
                                    entry.path = next.path;
                                    entry.list = Some(next.list);
                                } else {
                                    st.index.remove(video_id);
                                    st.gone.remove(video_id);
                                    st.relink();
                                }
                            }
                            changed
                        } else {
                            false
                        }
                    };
                    if changed {
                        write_index();
                    }
                }
                return Err(e.into());
            }
        }
    }
    if let Some(l) = lyrics_file(video_id) {
        let _ = std::fs::remove_file(l);
    }
    // Still holding the write lock: a save of this song can't land between the file going
    // and its entry going, and be left out of the index.
    {
        let mut st = STATE.write().unwrap();
        st.index.remove(video_id);
        st.gone.remove(video_id);
        st.relink();
    }
    Ok(Some(path))
}

/// The song `id`, just saved at `path` for the playlists kept downloaded `lists` alone,
/// goes when they all let it go (with the setting on). Only that entry, and only while
/// it's still that file: a video it's the song version of is left as it is.
pub fn tag_kept(id: &str, path: &Path, lists: &[String]) {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if !cleanup() || lists.is_empty() {
        return;
    }
    // The folder may have moved since it was saved.
    let path = settled(path);
    let changed = match STATE.write().unwrap().index.get_mut(id) {
        Some(e) if e.path == path && e.kept_for != lists => {
            e.kept_for = lists.to_vec();
            true
        }
        _ => false,
    };
    drop(_writing);
    if changed {
        write_index();
    }
}

/// The songs of `ids` (a music video's song version for a video) are the listener's now,
/// downloaded by hand: no kept playlist lets them go. Songs not downloaded are left out.
pub fn clear_kept(ids: &[String]) {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let changed = {
        let mut st = STATE.write().unwrap();
        let State { index, by_video, .. } = &mut *st;
        let mut changed = false;
        for id in ids {
            let songs = by_video.get(id).into_iter().flatten().chain(index.contains_key(id).then_some(id));
            let songs: Vec<String> = songs.cloned().collect();
            for song in songs {
                if let Some(e) = index.get_mut(&song)
                    && !e.kept_for.is_empty()
                {
                    e.kept_for.clear();
                    changed = true;
                }
            }
        }
        changed
    };
    drop(_writing);
    if changed {
        write_index();
    }
}

/// The list folder ID corresponding to a `kept_for` key (`"LM <account> <channel>"` -> `"LM"`).
fn list_id_of(kept_id: &str) -> &str {
    if kept_id == "LM" || kept_id.starts_with("LM ") { "LM" } else { kept_id }
}

/// The playlists kept downloaded are `kept`, and `lists` the songs each lists, read whole.
/// A song on disk for a playlist no longer kept is the listener's from then on, as
/// stopping keeps what's downloaded. With every kept playlist in `lists`, the songs saved
/// for them take on each that lists them and let go of each that doesn't, any copy in a
/// folder of a kept playlist that let it go is removed while another kept playlist still
/// keeps it, and one none of its playlists lists any more is taken off disk; with any
/// missing, nothing else is done. With the setting off, every song is the listener's.
/// Returns the songs deleted.
pub fn relist(kept: &[String], lists: &[(String, Vec<String>)]) -> Vec<(String, PathBuf)> {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let RelistResult { freed, dropped_lists, mut changed } = {
        let mut st = STATE.write().unwrap();
        let lists: Vec<(&str, HashSet<&str>)> = lists.iter().map(|(id, songs)| (id.as_str(), songs.iter().map(String::as_str).collect())).collect();
        let whole = kept.iter().all(|k| lists.iter().any(|(id, _)| id == k));
        match cleanup() {
            true => relist_index(&mut st.index, kept, whole.then_some(&lists[..])),
            false => relist_index(&mut st.index, &[], None),
        }
    };
    let mut deleted = Vec::new();
    for id in &freed {
        match delete_held(id) {
            Ok(Some(path)) => deleted.push((id.clone(), path)),
            Ok(None) => {}
            Err(e) => log::warn!("{id}: not kept downloaded any more, but couldn't be deleted: {e:#}"),
        }
    }
    let mut copies_changed = false;
    for (id, dropped) in &dropped_lists {
        if drop_list_copies(id, dropped) {
            changed = true;
            copies_changed = true;
        }
    }
    drop(_writing);
    if changed {
        write_index();
    }
    if !deleted.is_empty() || copies_changed {
        LOOKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    if !deleted.is_empty() {
        log::info!("deleted {} songs no playlist kept downloaded lists any more", deleted.len());
    }
    deleted
}

/// Remove files of `id` in the folders of `dropped` playlists (while `id` remains on disk
/// for other kept playlists), promoting a surviving copy to primary if the primary file's
/// folder was among `dropped`. Called with `WRITING` held. Returns whether the index
/// changed.
fn drop_list_copies(id: &str, dropped: &[String]) -> bool {
    let (primary_drop, copy_drops, shared_paths, can_drop) = {
        let st = STATE.read().unwrap();
        let Some(e) = st.index.get(id) else { return false };
        let resolve = |p: &PathBuf| [Some(p), st.moved.get(p)].into_iter().flatten().find(|q| q.is_file()).cloned().unwrap_or_else(|| p.clone());
        let drop_primary = e.list.as_deref().is_some_and(|l| dropped.iter().any(|d| d == l));
        let primary_disk = resolve(&e.path);
        let primary_survives = !drop_primary && primary_disk.is_file();
        let mut surviving_copy = false;
        let mut copy_drops = Vec::new();
        for c in &e.copies {
            if dropped.iter().any(|d| d == &c.list) {
                copy_drops.push((c.path.clone(), resolve(&c.path)));
            } else if resolve(&c.path).is_file() {
                surviving_copy = true;
            }
        }
        // Keep at least one file on disk when another kept playlist still lists the song.
        if (!primary_survives && !surviving_copy) || (!drop_primary && copy_drops.is_empty()) || (drop_primary && !surviving_copy) {
            return false;
        }
        let mut check_paths: Vec<PathBuf> = copy_drops.iter().map(|(_, d)| d.clone()).collect();
        if drop_primary {
            check_paths.push(primary_disk.clone());
        }
        let shared_paths: HashSet<PathBuf> = check_paths
            .into_iter()
            .filter(|p| {
                let at = |other: &Entry| other.path == *p || st.moved.get(&other.path) == Some(p) || other.copies.iter().any(|c| c.path == *p || st.moved.get(&c.path) == Some(p));
                st.index.iter().any(|(other_id, other)| other_id != id && at(other))
            })
            .collect();
        (drop_primary.then(|| (e.path.clone(), primary_disk)), copy_drops, shared_paths, true)
    };
    if !can_drop {
        return false;
    }
    let remove_one = |disk: &Path| {
        if shared_paths.contains(disk) {
            return true;
        }
        match std::fs::remove_file(disk) {
            Ok(()) => true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => true,
            Err(err) => {
                log::warn!("{id}: couldn't delete {} after leaving playlist: {err:#}", disk.display());
                false
            }
        }
    };
    let removed_copies: Vec<PathBuf> = copy_drops.into_iter().filter(|(_, disk)| remove_one(disk)).map(|(orig, _)| orig).collect();
    let removed_primary = primary_drop.is_some_and(|(_, disk)| remove_one(&disk));
    if removed_copies.is_empty() && !removed_primary {
        return false;
    }
    let mut st = STATE.write().unwrap();
    let State { index, moved, .. } = &mut *st;
    let Some(e) = index.get_mut(id) else { return false };
    let prev_copies = e.copies.len();
    e.copies.retain(|c| !removed_copies.contains(&c.path));
    let mut changed = e.copies.len() != prev_copies;
    if removed_primary {
        let on_disk = |p: &PathBuf| [Some(p), moved.get(p)].into_iter().flatten().any(|q| q.is_file());
        if let Some(pos) = e.copies.iter().position(|c| on_disk(&c.path)).or_else(|| (!e.copies.is_empty()).then_some(0)) {
            let next = e.copies.remove(pos);
            e.path = next.path;
            e.list = Some(next.list);
            changed = true;
        }
    }
    changed
}

struct RelistResult {
    freed: Vec<String>,
    dropped_lists: Vec<(String, Vec<String>)>,
    changed: bool,
}

/// `relist`'s look through the index, with `lists` none when not all are there. Returns
/// the songs no kept playlist wants any more, the `(song_id, dropped_list_ids)` for songs
/// still kept by another playlist, and whether anything changed.
fn relist_index(index: &mut HashMap<String, Entry>, kept: &[String], lists: Option<&[(&str, HashSet<&str>)]>) -> RelistResult {
    let (mut freed, mut dropped_lists, mut changed) = (Vec::new(), Vec::new(), false);
    for (id, e) in index.iter_mut().filter(|(_, e)| !e.kept_for.is_empty()) {
        if e.kept_for.iter().any(|l| !kept.contains(l)) {
            e.kept_for.clear();
            changed = true;
            continue;
        }
        let Some(lists) = lists else { continue };
        let mut dropped = Vec::new();
        for (list, listed) in lists {
            let lists_it = listed.contains(id.as_str()) || e.stands_for.iter().chain(&e.videos).any(|v| listed.contains(v.as_str()));
            let had = e.kept_for.iter().any(|l| l == list);
            if lists_it && !had {
                e.kept_for.push((*list).to_owned());
                changed = true;
            } else if !lists_it && had {
                e.kept_for.retain(|l| l != list);
                dropped.push(list_id_of(list).to_owned());
                changed = true;
            }
        }
        if e.kept_for.is_empty() {
            freed.push(id.clone());
        } else {
            dropped.retain(|d| !e.kept_for.iter().any(|k| list_id_of(k) == d));
            if !dropped.is_empty() {
                dropped_lists.push((id.clone(), dropped));
            }
        }
    }
    freed.sort();
    dropped_lists.sort_by(|a, b| a.0.cmp(&b.0));
    RelistResult { freed, dropped_lists, changed }
}

/// "Artists - Title", safe as a Windows file name.
fn file_stem(t: &Track) -> String {
    let artists = t.artist_line();
    let name = if artists.is_empty() { t.title.clone() } else { format!("{artists} - {}", t.title) };
    let clean = safe_name(&name, 150);
    if clean.is_empty() { t.id.clone() } else { clean }
}

/// The name an album's or playlist's folder takes: "Artist - Album" for an album with an
/// artist on all its songs (the first song's first such), else its title.
pub fn list_name(title: &str, album: bool, tracks: &[Track]) -> String {
    match list_artist(tracks) {
        Some(a) if album => format!("{a} - {title}"),
        _ => title.to_owned(),
    }
}

/// The artist on all of `tracks` (the first song's first such), if there's one.
fn list_artist(tracks: &[Track]) -> Option<&str> {
    let on_all = |a: &str| tracks.iter().all(|t| t.artists.iter().any(|b| b.name.trim() == a));
    tracks.first().and_then(|t| t.artists.iter().map(|a| a.name.trim()).find(|a| !a.is_empty() && on_all(a)))
}

/// Whether `dir` is where a list's folder goes: right under `root`, or under an artist's
/// folder there.
fn is_list_dir(dir: &Path, root: &Path) -> bool {
    let under = |d: &Path| d.parent().is_some_and(|r| same_dir(r, root));
    under(dir) || dir.parent().is_some_and(under)
}

/// The folder for `list`'s songs, under `root` (in its artist's folder there, given one):
/// the one its songs were saved in before (renamed since, or the setting changed, it keeps
/// it), else one by its name that's free, "Name (2)" and on when it's taken (on disk, or
/// by another list's songs).
fn list_dir(dirs: &HashSet<(PathBuf, Option<String>)>, root: &Path, list: &ListFolder) -> PathBuf {
    let before = dirs.iter().filter(|(d, l)| l.as_deref() == Some(list.id.as_str()) && is_list_dir(d, root)).map(|(d, _)| d).min();
    if let Some(dir) = before {
        return dir.to_path_buf();
    }
    // Shorter still: it's one more name in every path below.
    let artist = list.artist.as_deref().map(|a| safe_name(a, 40)).filter(|a| !a.is_empty());
    let root = &artist.map_or_else(|| root.to_path_buf(), |a| root.join(a));
    // Short, so its songs' paths stay within Windows' 260 characters most programs need.
    let name = Some(safe_name(&list.name, 60)).filter(|n| !n.is_empty()).unwrap_or_else(|| safe_name(&list.id, 60));
    // An empty folder isn't (one left by a save that failed).
    let used = |dir: &Path| dir.exists() && !dir.read_dir().is_ok_and(|mut d| d.next().is_none());
    let taken = |dir: &Path| used(dir) || dirs.iter().any(|(d, _)| same_dir(d, dir));
    let mut dir = root.join(&name);
    let mut n = 2;
    while taken(&dir) {
        dir = root.join(format!("{name} ({n})"));
        n += 1;
    }
    dir
}

/// The folders songs are in, each with the list it's for (none: not a list's).
fn folders(index: &HashMap<String, Entry>) -> HashSet<(PathBuf, Option<String>)> {
    index
        .values()
        .flat_map(|e| {
            let primary = e.path.parent().map(|p| (p.to_path_buf(), e.list.clone()));
            let copies = e.copies.iter().filter_map(|c| Some((c.path.parent()?.to_path_buf(), Some(c.list.clone()))));
            primary.into_iter().chain(copies)
        })
        .collect()
}

/// The same folder: on Windows, whatever the case of its letters.
/// Part by part, so "D:/Music/" is "D:\Music" too.
fn same_dir(a: &Path, b: &Path) -> bool {
    match cfg!(windows) {
        true => {
            let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
            parts(a) == parts(b)
        }
        false => a.components().eq(b.components()),
    }
}

/// `name` safe as a Windows file or folder name, of at most `max` characters (and 200
/// bytes, for Linux's 255 with room for " (2).webm.part"): none that Windows refuses, no dot or space at the end, and not a name it keeps for devices
/// (`CON`, `NUL`, `COM1`, …). Empty when nothing's left.
pub(crate) fn safe_name(name: &str, max: usize) -> String {
    let clean: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let mut bytes = 0;
    let clean: String = clean.trim().chars().take(max).take_while(|c| {
        bytes += c.len_utf8();
        bytes <= 200
    }).collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    // Windows goes by the part before the first dot ("nul.m4a" is NUL too).
    let base = clean.split('.').next().unwrap_or_default();
    let device = base.trim_end().to_ascii_uppercase();
    let numbered = |p: &str| {
        device.strip_prefix(p).is_some_and(|n| {
            let mut c = n.chars();
            matches!((c.next(), c.next()), (Some('1'..='9' | '¹' | '²' | '³'), None))
        })
    };
    match matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT") {
        true => format!("{base}_{}", &clean[base.len()..]),
        false => clean.to_owned(),
    }
}

fn tag(path: &Path, t: &Track, cover: Option<Vec<u8>>, scrub: bool) -> anyhow::Result<()> {
    let mut tag = mp4ameta::Tag::read_from_path(path)?;
    // A source's file: what it came with stays, less whatever could hold an address.
    if scrub {
        tag.remove_comments();
        tag.remove_descriptions();
        tag.remove_lyrics();
        tag.retain_strings(|_, text| !carries_address("", text));
        if !t.artists.is_empty() {
            tag.remove_artists();
        }
    }
    tag.set_title(&t.title);
    for (i, a) in t.artists.iter().enumerate() {
        if i == 0 {
            tag.set_artist(&a.name);
        } else {
            tag.add_artist(&a.name);
        }
    }
    if let Some(a) = t.artists.first() {
        tag.set_album_artist(&a.name);
    }
    if let Some(album) = &t.album {
        tag.set_album(&album.name);
    }
    if let Some(n) = t.track_nr {
        tag.set_track_number(n);
    }
    // The "E" other players show too.
    if t.explicit {
        tag.set_advisory_rating(mp4ameta::AdvisoryRating::Explicit);
    }
    let img = cover.and_then(|c| match c.get(..4) {
        Some([0xff, 0xd8, ..]) => Some(mp4ameta::Img::jpeg(c)),
        Some([0x89, b'P', b'N', b'G']) => Some(mp4ameta::Img::png(c)),
        _ => None,
    });
    if let Some(img) = img {
        tag.set_artwork(img);
    }
    tag.write_to_path(path)?;
    Ok(())
}

/// `tag`, for an .opus file: Vorbis comments, an ARTIST each, and the cover as a picture.
fn tag_opus(path: &Path, t: &Track, cover: Option<Vec<u8>>, scrub: bool) -> anyhow::Result<()> {
    use lofty::ogg::OggPictureStorage;
    use lofty::prelude::*;
    let mut tag = opus_tags(path)?;
    // A source's file: what it came with stays, less whatever could hold an address.
    if scrub {
        let kept: Vec<(String, String)> = tag.take_items().filter(|(key, value)| !carries_address(key, value) && !key.eq_ignore_ascii_case(LYRICS) && (t.artists.is_empty() || !key.eq_ignore_ascii_case(ARTIST))).collect();
        kept.into_iter().for_each(|(key, value)| tag.push(key, value));
    }
    tag.insert(TITLE.to_owned(), t.title.clone());
    for a in &t.artists {
        tag.push(ARTIST.to_owned(), a.name.clone());
    }
    if let Some(a) = t.artists.first() {
        tag.insert(ALBUM_ARTIST.to_owned(), a.name.clone());
    }
    if let Some(album) = &t.album {
        tag.insert(ALBUM.to_owned(), album.name.clone());
    }
    if let Some(n) = t.track_nr {
        tag.insert(TRACK_NUMBER.to_owned(), n.to_string());
    }
    if t.explicit {
        tag.insert(ADVISORY.to_owned(), "1".to_owned());
    }
    let mime = cover.as_ref().and_then(|c| match c.get(..4) {
        Some([0xff, 0xd8, ..]) => Some(lofty::picture::MimeType::Jpeg),
        Some([0x89, b'P', b'N', b'G']) => Some(lofty::picture::MimeType::Png),
        _ => None,
    });
    if let (Some(c), Some(mime)) = (cover, mime) {
        let picture = lofty::picture::Picture::unchecked(c).pic_type(lofty::picture::PictureType::CoverFront).mime_type(mime).build();
        tag.insert_picture(picture, None)?;
    }
    tag.save_to_path(path, lofty::config::WriteOptions::default())?;
    Ok(())
}

/// `tag`, for an .mp3 file: ID3v2.3 frames, the artists in one, and the cover as a picture.
fn tag_mp3(path: &Path, t: &Track, cover: Option<Vec<u8>>) -> anyhow::Result<()> {
    use lofty::prelude::*;
    let mut tag = mp3_tags(path)?;
    id3_fill(&mut tag, t, cover);
    tag.save_to_path(path, id3_options())?;
    Ok(())
}

/// The song's fields and cover in an ID3v2 tag, an .mp3's or a .wav's.
fn id3_fill(tag: &mut lofty::id3::v2::Id3v2Tag, t: &Track, cover: Option<Vec<u8>>) {
    use lofty::id3::v2::{Frame, TextInformationFrame};
    let mut text = |id: &'static str, value: String| {
        tag.insert(Frame::Text(TextInformationFrame::new(id3_id(id), lofty::TextEncoding::UTF16, value)));
    };
    text(ID3_TITLE, t.title.clone());
    if !t.artists.is_empty() {
        text(ID3_ARTIST, t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(ID3_ARTISTS_SEP));
    }
    if let Some(a) = t.artists.first() {
        text(ID3_ALBUM_ARTIST, a.name.clone());
    }
    if let Some(album) = &t.album {
        text(ID3_ALBUM, album.name.clone());
    }
    if let Some(n) = t.track_nr {
        text(ID3_TRACK, n.to_string());
    }
    if t.explicit {
        tag.insert_user_text(ADVISORY.to_owned(), "1".to_owned());
    }
    let mime = cover.as_ref().and_then(|c| match c.get(..4) {
        Some([0xff, 0xd8, ..]) => Some(lofty::picture::MimeType::Jpeg),
        Some([0x89, b'P', b'N', b'G']) => Some(lofty::picture::MimeType::Png),
        _ => None,
    });
    if let (Some(c), Some(mime)) = (cover, mime) {
        tag.insert_picture(lofty::picture::Picture::unchecked(c).pic_type(lofty::picture::PictureType::CoverFront).mime_type(mime).build());
    }
}

/// Whether a tag a source's file came with could hold an address or a token of the
/// source's: a comment or the like, a field that names an address, or any value with
/// one in it. Such tags aren't kept in a saved file.
fn carries_address(key: &str, value: &str) -> bool {
    let (key, value) = (key.to_ascii_uppercase(), value.to_ascii_lowercase());
    matches!(key.as_str(), "COMMENT" | "DESCRIPTION" | "CONTACT" | "LICENSE") || key.contains("URL") || key.contains("WWW") || value.contains("://") || value.contains("www.")
}

/// Vorbis comments as a FLAC file holds them, in the file's order.
#[derive(Default, Debug, PartialEq)]
struct Comments {
    vendor: String,
    items: Vec<(String, String)>,
}

impl Comments {
    fn parse(block: &[u8]) -> Option<Self> {
        /// The next `n` bytes of what's `left`.
        fn take<'a>(left: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (bytes, rest) = left.split_at_checked(n)?;
            *left = rest;
            Some(bytes)
        }
        fn number(left: &mut &[u8]) -> Option<usize> {
            Some(u32::from_le_bytes(take(left, 4)?.try_into().ok()?) as usize)
        }
        fn text(left: &mut &[u8]) -> Option<String> {
            let n = number(left)?;
            Some(String::from_utf8_lossy(take(left, n)?).into_owned())
        }
        let mut left = block;
        let vendor = text(&mut left)?;
        let count = number(&mut left)?;
        let mut items = Vec::new();
        for _ in 0..count {
            let item = text(&mut left)?;
            if let Some((key, value)) = item.split_once('=') {
                items.push((key.to_owned(), value.to_owned()));
            }
        }
        Some(Self { vendor, items })
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let text = |out: &mut Vec<u8>, s: &str| {
            out.extend_from_slice(&(s.len() as u32).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
        };
        text(&mut out, &self.vendor);
        out.extend_from_slice(&(self.items.len() as u32).to_le_bytes());
        for (key, value) in &self.items {
            text(&mut out, &format!("{key}={value}"));
        }
        out
    }

    fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.items.iter().filter(move |(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.items.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }

    fn remove(&mut self, key: &str) {
        self.items.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
    }

    fn set(&mut self, key: &str, value: &str) {
        self.remove(key);
        self.items.push((key.to_owned(), value.to_owned()));
    }
}

/// A FLAC file's metadata blocks (each its kind and what it holds), and where its audio
/// starts. The audio itself is never read into memory: `write` copies it across as it
/// is, so a file is retagged in a few tens of kilobytes however large it is.
struct Flac {
    blocks: Vec<(u8, Vec<u8>)>,
    audio_at: u64,
    /// Where its audio ends: the end of the file, or where tags stuck on after it start.
    audio_end: u64,
}

impl Flac {
    const STREAMINFO: u8 = 0;
    const SEEKTABLE: u8 = 3;
    const COMMENTS: u8 = 4;
    const CUESHEET: u8 = 5;
    const PICTURE: u8 = 6;
    /// The most metadata read: a block is 16 MB at most, and a file has a few.
    const MOST: u64 = 64 * 1024 * 1024;

    fn read(path: &Path) -> anyhow::Result<Self> {
        use std::io::{Read, Seek};
        let mut file = std::fs::File::open(path)?;
        // (One may come with an ID3 tag in front of it, or more tags after it.)
        let (starts, audio_end) = audio_span(&mut file)?;
        file.seek(std::io::SeekFrom::Start(starts))?;
        let mut file = std::io::BufReader::new(file);
        let mut magic = [0; 4];
        file.read_exact(&mut magic)?;
        anyhow::ensure!(&magic == b"fLaC", "not a FLAC file");
        let (mut blocks, mut audio_at) = (Vec::new(), starts + 4);
        loop {
            let mut head = [0; 4];
            file.read_exact(&mut head)?;
            let len = u32::from_be_bytes([0, head[1], head[2], head[3]]) as usize;
            audio_at += 4 + len as u64;
            anyhow::ensure!(audio_at - starts <= Self::MOST && audio_at <= audio_end, "too much metadata in a FLAC file");
            let mut block = vec![0; len];
            file.read_exact(&mut block)?;
            blocks.push((head[0] & 0x7f, block));
            if head[0] & 0x80 != 0 {
                break;
            }
        }
        anyhow::ensure!(blocks.first().is_some_and(|(kind, _)| *kind == Self::STREAMINFO), "a FLAC file that doesn't start with what it is");
        Ok(Self { blocks, audio_at, audio_end })
    }

    fn comments(&self) -> Comments {
        self.blocks.iter().find(|(kind, _)| *kind == Self::COMMENTS).and_then(|(_, block)| Comments::parse(block)).unwrap_or_default()
    }

    fn set_comments(&mut self, comments: &Comments) {
        self.blocks.retain(|(kind, _)| *kind != Self::COMMENTS);
        self.blocks.push((Self::COMMENTS, comments.bytes()));
    }

    /// The file `from` (which this was read from) with these blocks, at `to`: what the
    /// stream is, its seek table and cue sheet as they were, the comments and pictures as
    /// they are here, and every audio frame as it was. Padding and application blocks go,
    /// and any tag of another kind stuck on before the file or after it.
    fn write(&self, from: &Path, to: &Path) -> anyhow::Result<()> {
        use std::io::{Read, Seek, Write};
        let kept: Vec<&(u8, Vec<u8>)> = [Self::STREAMINFO, Self::SEEKTABLE, Self::CUESHEET, Self::COMMENTS, Self::PICTURE].iter().flat_map(|kind| self.blocks.iter().filter(move |(k, _)| k == kind)).collect();
        let mut from = std::fs::File::open(from)?;
        from.seek(std::io::SeekFrom::Start(self.audio_at))?;
        let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
        out.write_all(b"fLaC")?;
        for (i, (kind, block)) in kept.iter().enumerate() {
            anyhow::ensure!(block.len() < 1 << 24, "a FLAC block too large to write");
            let last = if i + 1 == kept.len() { 0x80 } else { 0 };
            out.write_all(&[kind | last])?;
            out.write_all(&(block.len() as u32).to_be_bytes()[1..])?;
            out.write_all(block)?;
        }
        let audio = self.audio_end - self.audio_at;
        anyhow::ensure!(std::io::copy(&mut from.take(audio), &mut out)? == audio, "a FLAC file cut short");
        out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        Ok(())
    }
}

/// Where a file's audio starts and ends, between the tags that may be stuck on either
/// end of one whatever kind of file it is: ID3v2 (or APE) before it; ID3v1, APE and
/// Lyrics3 after it. None of those are kept in a file saved from a source.
pub(crate) fn audio_span(file: &mut std::fs::File) -> std::io::Result<(u64, u64)> {
    use std::io::{Read, Seek, SeekFrom};
    let len = file.metadata()?.len();
    let at = |file: &mut std::fs::File, from: u64, buf: &mut [u8]| -> std::io::Result<bool> {
        if from + buf.len() as u64 > len {
            return Ok(false);
        }
        file.seek(SeekFrom::Start(from))?;
        file.read_exact(buf).map(|()| true)
    };
    let le = |b: &[u8]| u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (mut start, mut end) = (0u64, len);
    let mut b = [0u8; 32];
    while at(file, start, &mut b)? {
        let next = if b.starts_with(b"ID3") {
            start + b[6..10].iter().fold(0u64, |n, b| n << 7 | u64::from(b & 0x7f)) + if b[5] & 0x10 != 0 { 20 } else { 10 }
        } else if b.starts_with(b"APETAGEX") {
            start + le(&b[12..16]) + 32
        } else {
            break;
        };
        if next > len {
            break;
        }
        start = next;
    }
    loop {
        let mut tag = [0u8; 3];
        if end >= start + 128 && at(file, end - 128, &mut tag)? && &tag == b"TAG" {
            end -= 128;
        } else if end >= start + 32 && at(file, end - 32, &mut b)? && b.starts_with(b"APETAGEX") {
            // (Its size counts its footer, and not the header it may have as well.)
            let size = le(&b[12..16]) + if b[23] & 0x80 != 0 { 32 } else { 0 };
            if size < 32 || end - start < size {
                break;
            }
            end -= size;
        } else if end >= start + 15 && at(file, end - 15, &mut b[..15])? && &b[6..15] == b"LYRICS200" {
            let Some(size) = std::str::from_utf8(&b[..6]).ok().and_then(|n| n.parse::<u64>().ok()).map(|n| n + 15).filter(|n| end - start >= *n) else { break };
            end -= size;
        } else {
            break;
        }
    }
    Ok((start, end))
}

/// The .mp3 file `from` with `tag` for its ID3v2 tag, at `to`: the tag, then the audio
/// as it was, copied across without being held in memory. Whatever tags the file had
/// on either end (`audio_span`) aren't copied.
fn mp3_write(from: &Path, to: &Path, tag: &lofty::id3::v2::Id3v2Tag) -> anyhow::Result<()> {
    use lofty::prelude::*;
    use std::io::{Read, Seek};
    let mut file = std::fs::File::open(from)?;
    let (start, end) = audio_span(&mut file)?;
    anyhow::ensure!(end > start, "an MP3 file with no audio");
    file.seek(std::io::SeekFrom::Start(start))?;
    let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
    if !tag.is_empty() {
        tag.dump_to(&mut out, id3_options())?;
    }
    anyhow::ensure!(std::io::copy(&mut file.take(end - start), &mut out)? == end - start, "an MP3 file cut short");
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
}

/// A FLAC picture block for a front cover.
fn flac_picture(mime: &str, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 64);
    out.extend_from_slice(&3u32.to_be_bytes());
    out.extend_from_slice(&(mime.len() as u32).to_be_bytes());
    out.extend_from_slice(mime.as_bytes());
    // No description; its size, depth and colors left for the reader to find.
    out.extend_from_slice(&[0; 20]);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// What a FLAC picture block holds: the kind of picture (3: front cover), what kind of
/// image it says it is, and the image.
fn flac_picture_of(block: &[u8]) -> Option<(u32, &str, &[u8])> {
    let be = |at: usize| Some(u32::from_be_bytes(block.get(at..at + 4)?.try_into().ok()?) as usize);
    let mime_len = be(4)?;
    let mime = std::str::from_utf8(block.get(8..8 + mime_len)?).ok()?;
    let desc_at = 8 + mime_len;
    let data_at = desc_at + 4 + be(desc_at)? + 16;
    let data = block.get(data_at + 4..(data_at + 4).checked_add(be(data_at)?)?)?;
    Some((be(0)? as u32, mime, data))
}

/// What kind of image a cover is, as tags name it: JPEG or PNG, or none for anything else.
fn cover_mime(cover: &[u8]) -> Option<&'static str> {
    match cover.get(..4) {
        Some([0xff, 0xd8, ..]) => Some("image/jpeg"),
        Some([0x89, b'P', b'N', b'G']) => Some("image/png"),
        _ => None,
    }
}

/// `tag`, for a source's .flac file, written to `to`: Vorbis comments and the cover as
/// a picture. What the file said of itself stays, less the fields set here and whatever
/// could hold an address (`carries_address`; a picture that's a link, not an image).
fn tag_flac(from: &Path, to: &Path, t: &Track, cover: Option<Vec<u8>>) -> anyhow::Result<()> {
    let mut flac = Flac::read(from)?;
    let mut tag = flac.comments();
    tag.items.retain(|(key, value)| !carries_address(key, value));
    // The vendor string is the source's to fill as it likes: nothing of it is kept.
    tag.vendor.clear();
    tag.set(TITLE, &t.title);
    if !t.artists.is_empty() {
        tag.remove(ARTIST);
        tag.items.extend(t.artists.iter().map(|a| (ARTIST.to_owned(), a.name.clone())));
    }
    if let Some(a) = t.artists.first() {
        tag.set(ALBUM_ARTIST, &a.name);
    }
    if let Some(album) = &t.album {
        tag.set(ALBUM, &album.name);
    }
    if let Some(n) = t.track_nr {
        tag.set(TRACK_NUMBER, &n.to_string());
    }
    if t.explicit {
        tag.set(ADVISORY, "1");
    }
    // The lyrics tag is the app's to write (`write_lyrics`), from the lyrics it finds.
    tag.remove(LYRICS);
    flac.set_comments(&tag);
    match cover.as_deref().and_then(|c| Some((cover_mime(c)?, c))).filter(|(_, c)| c.len() < (1 << 24) - 64) {
        Some((mime, cover)) => {
            flac.blocks.retain(|(kind, _)| *kind != Flac::PICTURE);
            flac.blocks.push((Flac::PICTURE, flac_picture(mime, cover)));
        }
        None => flac.blocks.retain(|(kind, block)| *kind != Flac::PICTURE || flac_picture_of(block).is_some_and(|(_, mime, _)| mime != "-->")),
    }
    flac.write(from, to)
}

/// A .wav file's ID3v2 tag (empty when it has none).
fn wav_tags(path: &Path) -> anyhow::Result<lofty::id3::v2::Id3v2Tag> {
    use lofty::prelude::*;
    let mut file = std::fs::File::open(path)?;
    let wav = lofty::iff::wav::WavFile::read_from(&mut file, lofty::config::ParseOptions::new().read_properties(false))?;
    Ok(wav.id3v2().cloned().unwrap_or_default())
}

/// The .wav file `from` with `tag` for its ID3v2 tag, at `to`: the chunks it takes to
/// play it, as they were and in order (what the samples are, how many, and the samples,
/// copied across without being held in memory); then the tag in an `id3 ` chunk, where
/// players that read tags in a WAV look for it. Every other chunk is a note of some
/// kind (the tag it had, its lists of text, what a broadcaster or a recorder wrote of
/// it), which may hold anything, and isn't kept.
fn wav_write(from: &Path, to: &Path, tag: &lofty::id3::v2::Id3v2Tag) -> anyhow::Result<()> {
    use lofty::prelude::*;
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut file = std::fs::File::open(from)?;
    let size = file.metadata()?.len();
    let mut head = [0; 12];
    file.read_exact(&mut head)?;
    anyhow::ensure!(&head[..4] == b"RIFF" && &head[8..] == b"WAVE", "not a WAV file");
    // Each chunk kept: its name, where what it holds starts, and how long that is.
    let (mut chunks, mut at) = (Vec::new(), 12u64);
    while at + 8 <= size {
        let mut head = [0; 8];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut head)?;
        let (id, mut len) = ([head[0], head[1], head[2], head[3]], u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as u64);
        let starts = at + 8;
        // Samples written as they came, their length never filled in: the rest of the file.
        if &id == b"data" && (len == 0 || starts + len > size) {
            len = size - starts;
        }
        anyhow::ensure!(starts + len <= size, "a WAV file cut short");
        if matches!(&id, b"fmt " | b"fact" | b"data") {
            chunks.push((id, starts, len));
        }
        at = starts + len + (len & 1);
    }
    anyhow::ensure!(chunks.iter().any(|(id, _, _)| id == b"data"), "a WAV file with no samples");
    let mut id3 = Vec::new();
    if !tag.is_empty() {
        tag.dump_to(&mut id3, id3_options())?;
    }
    let padded = |len: u64| 8 + len + (len & 1);
    let total = 4 + chunks.iter().map(|(_, _, len)| padded(*len)).sum::<u64>() + if id3.is_empty() { 0 } else { padded(id3.len() as u64) };
    let total = u32::try_from(total).map_err(|_| anyhow::anyhow!("a WAV file too large to tag"))?;
    let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
    out.write_all(b"RIFF")?;
    out.write_all(&total.to_le_bytes())?;
    out.write_all(b"WAVE")?;
    for (id, starts, len) in chunks {
        out.write_all(&id)?;
        out.write_all(&(len as u32).to_le_bytes())?;
        file.seek(SeekFrom::Start(starts))?;
        anyhow::ensure!(std::io::copy(&mut (&mut file).take(len), &mut out)? == len, "a WAV file cut short");
        if len & 1 == 1 {
            out.write_all(&[0])?;
        }
    }
    if !id3.is_empty() {
        out.write_all(b"id3 ")?;
        out.write_all(&(id3.len() as u32).to_le_bytes())?;
        out.write_all(&id3)?;
        if id3.len() & 1 == 1 {
            out.write_all(&[0])?;
        }
    }
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(())
}

/// Take out of a tag a source's file came with whatever could hold an address: comments,
/// links, private and binary frames, and any text with one in it.
fn id3_scrub(tag: &mut lofty::id3::v2::Id3v2Tag) {
    use lofty::id3::v2::Frame;
    let out: Vec<String> = tag
        .iter()
        .filter(|frame| {
            let id = frame.id_str();
            id.starts_with('W')
                || matches!(id, "COMM" | "PRIV" | "GEOB" | "UFID" | "USER" | "OWNE" | "COMR" | "LINK" | "ENCR" | "USLT" | "SYLT")
                || match frame {
                    Frame::Text(text) => carries_address("", &text.value),
                    Frame::UserText(text) => carries_address(&text.description, &text.content),
                    _ => false,
                }
        })
        .map(|frame| frame.id_str().to_owned())
        .collect();
    for id in out {
        tag.remove(&lofty::id3::v2::FrameId::Valid(std::borrow::Cow::Owned(id))).for_each(drop);
    }
}

/// The largest file of a source's that's read into memory to be saved: one that's laid
/// out again whole (Opus in WebM, as YouTube's is), which is a few megabytes a song.
pub const WHOLE_MOST: u64 = 64 * 1024 * 1024;

/// The largest .m4a of a source's that's saved: tagging one (`mp4ameta`) may read all
/// that comes after its tags into memory to move it along when they grow.
const M4A_MOST: u64 = 256 * 1024 * 1024;

/// Save the file `original`, which one of the user's sources gave for the song `t`
/// (checked to be it, and all of it), as it is: the same audio, bit for bit, in the
/// container it came in, with the song's tags and cover in place of its own (`tag_flac`,
/// `wav_write`, and as a download from YouTube is tagged for the rest). A large FLAC,
/// WAV or MP3 file is copied across from disk, never held in memory; Opus in WebM is
/// read whole (`WHOLE_MOST` at most), and an .m4a may be as it's tagged (`M4A_MOST`).
/// An error, and nothing saved, for a kind of file that isn't saved or one whose tags
/// can't be set: what it came with may say where it's from. FLAC in Ogg is one: its
/// tags aren't rewritten here, and any of its pages could hold an address.
pub fn save_original(t: &Track, original: &Path, duration_ms: u64, cover: Option<Vec<u8>>, stands_for: Option<String>, list: Option<&ListFolder>) -> anyhow::Result<PathBuf> {
    use std::io::{Read, Seek};
    let size = std::fs::metadata(original)?.len();
    let mut head = Vec::new();
    {
        // What it is, by how it starts after any tag stuck on in front of it (a FLAC
        // file with an ID3 tag is a FLAC file).
        let mut file = std::fs::File::open(original)?;
        let (starts, _) = audio_span(&mut file)?;
        file.seek(std::io::SeekFrom::Start(starts))?;
        file.take(64 * 1024).read_to_end(&mut head)?;
    }
    let container = Container::of_bytes(&head);
    let webm = head.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
    if webm {
        // Opus as YouTube sends it: saved as that is, as a tagged .opus.
        anyhow::ensure!(size <= WHOLE_MOST, "too large a WebM file to save");
        return save(t, &std::fs::read(original)?, duration_ms, None, cover, stands_for, list);
    }
    let Some(container) = container else { anyhow::bail!("not a kind of file that's saved") };
    let ext = container.ext();
    anyhow::ensure!(!matches!(container, Container::M4a) || size <= M4A_MOST, "too large an .m4a file to save");
    // Written whole and tagged first, in the downloads folder under a name of this
    // save's own, with no lock held: it's a copy of a file that may be large, and other
    // songs are saved, retagged and deleted meanwhile. Then, as any save, it takes the
    // song's name under the locks, which is a rename.
    static WRITTEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let _staying = MOVING.read().unwrap_or_else(|e| e.into_inner());
    let root = STATE.read().unwrap().folder.clone();
    std::fs::create_dir_all(&root)?;
    let n = WRITTEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let ready = root.join(format!("{}.{}-{n}.{ext}.part", safe_name(&t.id, 40), std::process::id()));
    // Gone however this ends: an error copying it (the disk full, say) as much as one
    // tagging or saving it. Once saved it has been renamed, and there's nothing to take.
    struct Gone<'a>(&'a Path);
    impl Drop for Gone<'_> {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(self.0);
        }
    }
    let _gone = Gone(&ready);
    let part = &ready;
    let written = match container {
        Container::Flac => tag_flac(original, part, t, cover),
        Container::Wav => {
            let mut tag = wav_tags(original).unwrap_or_default();
            id3_scrub(&mut tag);
            id3_fill(&mut tag, t, cover);
            wav_write(original, part, &tag)
        }
        Container::M4a => {
            std::fs::copy(original, part)?;
            tag(part, t, cover, true)
        }
        Container::Opus => {
            std::fs::copy(original, part)?;
            tag_opus(part, t, cover, true)
        }
        Container::Mp3 => {
            let mut tag = mp3_tags(original).unwrap_or_default();
            id3_scrub(&mut tag);
            id3_fill(&mut tag, t, cover);
            mp3_write(original, part, &tag)
        }
    };
    written.and_then(|()| {
        let _one = SAVING.lock().unwrap_or_else(|e| e.into_inner());
        let place = place_for(t, list)?;
        save_as(t, ext, duration_ms, None, stands_for, place, |part| Ok(std::fs::rename(&ready, part)?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Link;

    #[test]
    fn file_names_are_safe_on_windows() {
        let track = |title: &str, artists: Vec<Link>| Track {
            id: "abc".into(),
            title: title.into(),
            artists,
            ..Default::default()
        };
        let t = track("What? / Why: \"Now\"...", vec![Link { name: "AC/DC".into(), id: None }]);
        assert_eq!(file_stem(&t), "AC_DC - What_ _ Why_ _Now_");
        assert_eq!(file_stem(&track("...", Vec::new())), "abc");
        assert_eq!(file_stem(&track("Con", Vec::new())), "Con_");
    }

    #[cfg(windows)]
    #[test]
    fn the_shell_finds_a_file_however_its_path_is_written() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
        use windows::Win32::UI::Shell::SHGetPathFromIDListW;
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap() };
        let dir = std::env::temp_dir().join(format!("ytm-shell-item-{}", std::process::id()));
        let file = dir.join("AC, DC & 'Mưa' ♥.m4a");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "x").unwrap();
        let found = |path: &Path| {
            let item = shell_item(path)?;
            let mut buf = [0; 260];
            unsafe {
                assert!(SHGetPathFromIDListW(item, &mut buf).as_bool());
                CoTaskMemFree(Some(item.cast()));
            }
            let len = buf.iter().position(|&c| c == 0).unwrap();
            windows::core::Result::Ok(PathBuf::from(String::from_utf16(&buf[..len]).unwrap()))
        };
        let forward = PathBuf::from(file.to_str().unwrap().replace('\\', "/"));
        let (as_is, slashes, gone) = (found(&file), found(&forward), found(&dir.join("gone.m4a")));
        // As a relative YTM_DATA_DIR gives: from the working directory, not the Desktop.
        let relative = found(Path::new("./src/downloads"));
        unsafe { CoUninitialize() };
        std::fs::remove_dir_all(&dir).unwrap();
        let as_is = as_is.unwrap();
        assert_eq!(as_is.file_name(), file.file_name());
        assert_eq!(slashes.unwrap(), as_is);
        assert_eq!(relative.unwrap(), std::env::current_dir().unwrap().join("src").join("downloads"));
        assert!(gone.is_err());
    }

    #[test]
    fn folder_names_are_safe_on_windows() {
        assert_eq!(safe_name("Drama: Act I?", 100), "Drama_ Act I_");
        assert_eq!(safe_name("  Mix.  ", 100), "Mix");
        assert_eq!(safe_name("nul", 100), "nul_");
        assert_eq!(safe_name("con. air", 100), "con_. air");
        assert_eq!(safe_name("COM3", 100), "COM3_");
        assert_eq!(safe_name("COM0", 100), "COM0");
        assert_eq!(safe_name("com¹", 100), "com¹_");
        // Long names in a script of wide letters stay within 200 bytes.
        assert_eq!(safe_name(&"漢".repeat(90), 100).len(), 198);
        assert_eq!(safe_name("Console", 100), "Console");
        // Cut short, it doesn't end in a space or a dot either.
        assert_eq!(safe_name("ab. cd", 4), "ab");
        assert_eq!(safe_name("???", 100), "___");
        assert_eq!(safe_name(" . ", 100), "");
    }

    #[test]
    fn albums_are_named_with_their_artist() {
        let by = |artist: &str| Track { artists: vec![Link { name: artist.into(), id: None }], ..Default::default() };
        assert_eq!(list_name("Greatest Hits", true, &[by("Queen"), by("Queen")]), "Queen - Greatest Hits");
        assert_eq!(list_name("Now 100", true, &[by("A"), by("B")]), "Now 100");
        // A guest first on one song: the album's artist all the same.
        let guest = Track { artists: vec![Link { name: "Guest".into(), id: None }, Link { name: "Queen".into(), id: None }], ..Default::default() };
        assert_eq!(list_name("Hits", true, &[by("Queen"), guest]), "Queen - Hits");
        assert_eq!(list_name("Mix", false, &[by("Queen")]), "Mix");
        assert_eq!(list_name("Empty", true, &[]), "Empty");

        // With the artist's folder above it, an album's is its title alone.
        let of = |title: &str, album: bool, tracks: &[Track], by_artist: bool| {
            let l = ListFolder::of("id", title, album, tracks, by_artist);
            (l.artist, l.name)
        };
        assert_eq!(of("Hits", true, &[by("Queen"), by("Queen")], true), (Some("Queen".into()), "Hits".into()));
        assert_eq!(of("Hits", true, &[by("Queen")], false), (None, "Queen - Hits".into()));
        // No one artist on all of it, or a playlist: as without.
        assert_eq!(of("Now 100", true, &[by("A"), by("B")], true), (None, "Now 100".into()));
        assert_eq!(of("Mix", false, &[by("Queen")], true), (None, "Mix".into()));
    }

    #[test]
    fn a_test_run_can_have_a_music_folder_of_its_own() {
        assert_eq!(music_folder_or(Some("scratch/music".into())), PathBuf::from("scratch/music"));
        assert_eq!(music_folder_or(Some("".into())), music_folder_or(None));
        // And the tests never see the real one.
        assert!(music_folder().starts_with(std::env::temp_dir()) && STATE.read().unwrap().folder.starts_with(std::env::temp_dir()));
    }

    #[test]
    fn the_default_folder_keeps_the_name_it_has() {
        let music = std::env::temp_dir().join(format!("ytm-rs-default-folder-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&music);
        std::fs::create_dir_all(&music).unwrap();
        let (old, new, away) = (music.join("ytm-rs").join("a.m4a"), music.join("Aeri").join("b.m4a"), PathBuf::from("/media/away/ytm-rs/c.m4a"));
        let pick = |saved: &str, songs: &[&PathBuf]| pick_default_name(saved, &music, Some(songs.iter().map(|p| p.as_path())));
        // Nothing from before: the new name, also after a first run that never saved it.
        assert_eq!(pick("", &[]), "Aeri");
        assert_eq!(pick("", &[&new]), "Aeri");
        // Songs recorded, their folder deleted or on a drive that's away, or a record that can't be read.
        assert_eq!(pick("", &[&old]), "ytm-rs");
        assert_eq!(pick("", &[&new, &away]), "ytm-rs");
        assert_eq!(pick_default_name("", &music, None::<std::iter::Empty<&Path>>), "ytm-rs");
        // The folder there, with nothing recorded.
        std::fs::create_dir_all(music.join("ytm-rs")).unwrap();
        assert_eq!(pick("", &[]), "ytm-rs");
        // Settled: whatever comes or goes since.
        assert_eq!(pick("Aeri", &[&old]), "Aeri");
        std::fs::remove_dir_all(music.join("ytm-rs")).unwrap();
        assert_eq!(pick("ytm-rs", &[]), "ytm-rs");
        // Not a name of ours: as if none was saved.
        assert_eq!(pick("../x", &[]), "Aeri");
        std::fs::remove_dir_all(&music).unwrap();
    }

    #[test]
    fn an_album_goes_in_its_artists_folder() {
        let root = std::env::temp_dir().join(format!("ytm-rs-artist-dir-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let album = |id: &str, name: &str, artist: Option<&str>| ListFolder { id: id.into(), name: name.into(), artist: artist.map(str::to_owned) };
        let mut index = HashMap::new();

        let hits = root.join("Queen").join("Hits");
        assert_eq!(list_dir(&folders(&index), &root, &album("A1", "Hits", Some("Queen"))), hits);
        // Its songs went there: so do the next, with the setting off since too.
        index.insert("s1".into(), entry(hits.join("s1.m4a"), Some("A1")));
        assert_eq!(list_dir(&folders(&index), &root, &album("A1", "Queen - Hits", None)), hits);
        // Another of the artist's albums, and one of the same name.
        assert_eq!(list_dir(&folders(&index), &root, &album("A2", "Jazz", Some("Queen"))), root.join("Queen").join("Jazz"));
        assert_eq!(list_dir(&folders(&index), &root, &album("A3", "Hits", Some("Queen"))), root.join("Queen").join("Hits (2)"));
        // Another artist's album of that name is free to take it.
        assert_eq!(list_dir(&folders(&index), &root, &album("A4", "Hits", Some("ABBA"))), root.join("ABBA").join("Hits"));
        // An album saved before the setting was on stays where it is.
        index.insert("s2".into(), entry(root.join("Queen - Jazz").join("s2.m4a"), Some("A2")));
        assert_eq!(list_dir(&folders(&index), &root, &album("A2", "Jazz", Some("Queen"))), root.join("Queen - Jazz"));
        // An artist's name that leaves nothing: no folder for it.
        assert_eq!(list_dir(&folders(&index), &root, &album("A5", "Dots", Some(" . "))), root.join("Dots"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn entry(path: PathBuf, list: Option<&str>) -> Entry {
        Entry { path, duration_ms: 0, loudness_db: None, stands_for: None, videos: Vec::new(), song: None, track: None, list: list.map(str::to_owned), copies: Vec::new(), kept_for: Vec::new() }
    }

    /// An album's or playlist's cover stands in from one of its downloaded songs: saved in
    /// its folder, kept for it, or on the album, never one whose file is gone, and the same
    /// one every time.
    #[test]
    fn a_lists_cover_comes_from_a_downloaded_song_of_it() {
        let on_album = |album: &str| {
            let t = Track { album: Some(crate::model::Link { name: "Album".into(), id: Some(album.into()) }), ..Default::default() };
            Entry { track: Some(t), ..entry(PathBuf::from("x.m4a"), None) }
        };
        let kept = Entry { kept_for: vec!["PLkept".into()], ..entry(PathBuf::from("k.m4a"), None) };
        let index = HashMap::from([
            ("b_in_folder".to_owned(), entry(PathBuf::from("b.m4a"), Some("PLmix"))),
            ("a_in_folder".to_owned(), entry(PathBuf::from("a.m4a"), Some("PLmix"))),
            ("loose".to_owned(), entry(PathBuf::from("l.m4a"), None)),
            ("kept".to_owned(), kept),
            ("on_album".to_owned(), on_album("MPREb_album")),
            ("gone_on_album".to_owned(), on_album("MPREb_gone")),
        ]);
        let gone = HashSet::from(["gone_on_album".to_owned()]);
        assert_eq!(list_song(&index, &gone, "PLmix"), Some("a_in_folder"));
        assert_eq!(list_song(&index, &gone, "PLkept"), Some("kept"));
        assert_eq!(list_song(&index, &gone, "MPREb_album"), Some("on_album"));
        assert_eq!(list_song(&index, &gone, "MPREb_gone"), None);
        assert_eq!(list_song(&index, &gone, "PLother"), None);
    }

    #[test]
    fn each_list_gets_a_folder_of_its_own() {
        let root = std::env::temp_dir().join(format!("ytm-rs-list-dir-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let list = |id: &str, name: &str| ListFolder { id: id.into(), name: name.into(), artist: None };
        let mut index = HashMap::new();

        // A new list: its name.
        assert_eq!(list_dir(&folders(&index), &root, &list("PL1", "Mix: 1")), root.join("Mix_ 1"));
        // A loose song is no list's folder.
        index.insert("loose".into(), entry(root.join("a.m4a"), None));
        assert_eq!(list_dir(&folders(&index), &root, &list("PL1", "Mix")), root.join("Mix"));
        // Its songs went there: so do the next, renamed since or not.
        index.insert("s1".into(), entry(root.join("Mix").join("s1.m4a"), Some("PL1")));
        assert_eq!(list_dir(&folders(&index), &root, &list("PL1", "Renamed")), root.join("Mix"));
        // Another list of the same name.
        assert_eq!(list_dir(&folders(&index), &root, &list("PL2", "Mix")), root.join("Mix (2)"));
        // A folder that's there already and isn't a list's.
        std::fs::create_dir_all(root.join("Mine")).unwrap();
        std::fs::write(root.join("Mine").join("x.txt"), "").unwrap();
        assert_eq!(list_dir(&folders(&index), &root, &list("PL3", "Mine")), root.join("Mine (2)"));
        // An empty one is free to take.
        std::fs::create_dir_all(root.join("Left")).unwrap();
        assert_eq!(list_dir(&folders(&index), &root, &list("PL5", "Left")), root.join("Left"));
        // A list's folder under a downloads folder that's no longer the one: a new one here.
        index.insert("s2".into(), entry(root.with_extension("old").join("Jazz").join("s2.m4a"), Some("PL4")));
        assert_eq!(list_dir(&folders(&index), &root, &list("PL4", "Jazz")), root.join("Jazz"));
        // A folder by the same name but for case is the same one on Windows.
        #[cfg(windows)]
        {
            index.insert("s3".into(), entry(root.join("Rock").join("s3.m4a"), Some("PL6")));
            assert_eq!(list_dir(&folders(&index), &root, &list("PL7", "rock")), root.join("rock (2)"));
        }
        // No name left: its id.
        assert_eq!(list_dir(&folders(&index), &root, &list("PL5", "...")), root.join("PL5"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn show_in_folder_opens_a_lists_folder_else_selects_its_songs() {
        let root = PathBuf::from("music");
        let (mix, loose) = (root.join("Mix"), |n: &str| root.join(n));
        // Its own folder, one under the downloads folder first.
        let own = vec![root.join("old").join("Mix").join("a.m4a"), mix.join("b.m4a")];
        assert_eq!(to_show(own, vec![loose("c.m4a")], &root), Some(Shown::Folder(mix.clone())));
        assert_eq!(to_show(vec![PathBuf::from("elsewhere/Mix/a.m4a")], Vec::new(), &root), Some(Shown::Folder(PathBuf::from("elsewhere/Mix"))));
        // Loose songs: the list's first in the folder with most of them, each file once.
        let files = vec![mix.join("x.m4a"), mix.join("x.m4a"), mix.join("x.m4a"), loose("b.m4a"), loose("a.m4a")];
        assert_eq!(to_show(Vec::new(), files, &root), Some(Shown::File(loose("b.m4a"))));
        assert_eq!(to_show(Vec::new(), Vec::new(), &root), None);
    }

    #[test]
    fn a_kept_song_goes_only_when_none_of_its_kept_playlists_lists_it() {
        let kept_for = |lists: &[&str]| Entry { kept_for: lists.iter().map(|l| (*l).to_owned()).collect(), ..entry(PathBuf::from("x.m4a"), None) };
        let mut index = HashMap::from([
            ("shared".to_owned(), kept_for(&["A", "B"])),
            ("only_a".to_owned(), kept_for(&["A"])),
            ("hand".to_owned(), kept_for(&[])),
            ("song".to_owned(), Entry { stands_for: Some("video".into()), ..kept_for(&["A"]) }),
            ("unkept".to_owned(), kept_for(&["C"])),
            ("joined".to_owned(), kept_for(&["A"])),
        ]);
        let lists_of = |index: &HashMap<String, Entry>, id: &str| index[id].kept_for.clone();
        let kept = ["A".to_owned(), "B".to_owned()];
        let set = |ids: &[&'static str]| ids.iter().copied().collect::<HashSet<&str>>();

        // A lets go of all but the music video whose song version this is; B, loaded too,
        // lists two of them.
        let RelistResult { freed, dropped_lists, changed } = relist_index(&mut index, &kept, Some(&[("A", set(&["video"])), ("B", set(&["shared", "joined"]))]));
        assert!(changed);
        assert_eq!(freed, ["only_a"]);
        assert_eq!(dropped_lists, [("joined".to_owned(), vec!["A".to_owned()]), ("shared".to_owned(), vec!["A".to_owned()])]);
        assert_eq!(lists_of(&index, "shared"), ["B"], "B still lists it");
        assert_eq!(lists_of(&index, "joined"), ["B"], "B lists it too, so it's B's now");
        assert_eq!(lists_of(&index, "song"), ["A"], "A lists its music video");
        // Downloaded by hand: never a kept playlist's to let go.
        assert!(lists_of(&index, "hand").is_empty());
        // C isn't kept any more: what it downloaded is the listener's now, not freed.
        assert!(lists_of(&index, "unkept").is_empty());

        // Not all of them there: nothing's let go, as a song may have moved to the one missing.
        let RelistResult { freed, dropped_lists, changed } = relist_index(&mut index, &kept, None);
        assert!(freed.is_empty() && dropped_lists.is_empty() && !changed);
        // Then neither lists anything: each lets go of its own.
        let RelistResult { freed, dropped_lists, .. } = relist_index(&mut index, &kept, Some(&[("A", set(&[])), ("B", set(&[]))]));
        assert_eq!(freed, ["joined", "shared", "song"], "only_a was let go before: it's the listener's or gone by now");
        assert!(dropped_lists.is_empty());
    }

    #[test]
    fn a_song_version_stands_for_each_video_once() {
        let (mut first, mut videos) = (None, Vec::new());
        assert!(add_video(&mut first, &mut videos, "v1"));
        assert!(add_video(&mut first, &mut videos, "v2"));
        assert!(!add_video(&mut first, &mut videos, "v1"));
        assert!(!add_video(&mut first, &mut videos, "v2"));
        assert_eq!((first.as_deref(), videos), (Some("v1"), vec!["v2".to_owned()]));
    }

    /// The only test that sets up `STATE`: saving, linking videos and what Library ›
    /// Downloads takes on, in a folder of its own.
    #[test]
    fn saved_files_are_linked_listed_and_playable() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-downloads-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        init(&dir, &dir.join("music").display().to_string(), "", false, FileLyrics::Synced, FileFormat::Aac, false);
        let song = |id: &str, title: &str| Track { id: id.into(), title: title.into(), ..Default::default() };
        let from = saves();

        let a = save(&song("a", "Same"), b"not mp4", 61_000, None, None, Some("va".into()), None).unwrap();
        let b = save(&song("b", "Same"), b"not mp4", 0, None, None, None, None).unwrap();
        assert_ne!(a, b, "two songs of one name get a file each");
        assert!(a.is_file() && b.is_file());

        // Saved again, a song keeps its file and the videos it stood for.
        assert_eq!(save(&song("a", "Same"), b"not mp4", 61_000, None, None, Some("vb".into()), None).unwrap(), a);
        link_video("a", "vc");
        link_video("a", "va");
        assert_eq!(reuse("a", Some("vd")), Some(a.clone()));
        assert_eq!(reuse("missing", Some("ve")), None);
        {
            let st = STATE.read().unwrap();
            let e = &st.index["a"];
            assert_eq!(e.stands_for.as_deref(), Some("va"));
            assert_eq!(e.videos, ["vb", "vc", "vd"]);
            assert!(e.song.is_some());
        }
        assert_eq!(song_for("vc").map(|t| t.id), Some("a".to_owned()));
        // The cover's read from the song's own file, a music video's from its song version's.
        assert_eq!((file_of("a"), file_of("vc"), file_of("b")), (Some(a.clone()), Some(a.clone()), Some(b.clone())));
        assert_eq!(file_of("missing"), None);
        // Not an .m4a, so no cover, and nothing breaks.
        assert_eq!(cover("a"), None);

        // Written to disk with every change, read back whole.
        let written: HashMap<String, Entry> = serde_json::from_slice(&std::fs::read(dir.join("downloads.json")).unwrap()).unwrap();
        assert_eq!(written["a"].videos, ["vb", "vc", "vd"]);
        assert!(written.contains_key("b"));

        // Newest first, each once, without the music video flags; then nothing new.
        let (seen, new) = saved_since(from);
        assert_eq!(new.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(new[0].duration, Some(61));
        assert_eq!(saved_since(seen), (seen, Vec::new()));

        // Lists' songs go in their own folders, two lists of one name in one each; the
        // loose songs stay where they are.
        let music = dir.join("music");
        let mix = |id: &str| ListFolder { id: id.into(), name: "Mix".into(), artist: None };
        let c = save(&song("c", "C"), b"not mp4", 0, None, None, None, Some(&mix("PL1"))).unwrap();
        let d = save(&song("d", "D"), b"not mp4", 0, None, None, None, Some(&mix("PL2"))).unwrap();
        let e = save(&song("e", "E"), b"not mp4", 0, None, None, None, Some(&mix("PL1"))).unwrap();
        assert_eq!((c.parent(), d.parent(), e.parent()), (Some(&*music.join("Mix")), Some(&*music.join("Mix (2)")), Some(&*music.join("Mix"))));
        assert!(has_list_folder("PL1") && has_list_folder("PL2") && !has_list_folder("PL3"));
        assert_eq!((path("a"), path("c")), (Some(a.clone()), Some(c.clone())));
        let written: HashMap<String, Entry> = serde_json::from_slice(&std::fs::read(dir.join("downloads.json")).unwrap()).unwrap();
        assert_eq!((written["c"].list.as_deref(), written["a"].list.as_deref()), (Some("PL1"), None));

        // Copying an already-downloaded song to another list's folder places a copy there
        // without changing the primary entry, and deleting removes both files.
        let c_copy = copy_to_list(&song("c", "C"), &mix("PL2")).unwrap().unwrap();
        assert_eq!(c_copy.parent(), Some(&*music.join("Mix (2)")));
        assert!(c.is_file() && c_copy.is_file());
        assert_eq!(copy_to_list(&song("c", "C"), &mix("PL1")).unwrap(), None);
        assert_eq!(copy_to_list(&song("c", "C"), &mix("PL2")).unwrap(), None);
        // If the primary file disappears while a copy survives, `path` and `all` still
        // find the song, and `copy_to_list` restores the primary file without duplicating it in `copies`.
        std::fs::remove_file(&c).unwrap();
        assert_eq!(path("c"), Some(c_copy.clone()));
        assert!(all().iter().any(|t| t.id == "c") && is_listed(&song("c", "C")));
        assert_eq!(copy_to_list(&song("c", "C"), &mix("PL1")).unwrap(), Some(c.clone()));
        assert!(c.is_file());
        let written: HashMap<String, Entry> = serde_json::from_slice(&std::fs::read(dir.join("downloads.json")).unwrap()).unwrap();
        assert_eq!(written["c"].copies.iter().map(|c| c.list.as_str()).collect::<Vec<_>>(), ["PL2"]);
        let copy_d = copy_to_list(&song("a", "Same"), &mix("PL3")).unwrap().unwrap();
        assert!(has_list_folder("PL3") && copy_d.is_file());
        assert_eq!(delete("a").unwrap(), Some(a.clone()));
        assert!(!a.exists() && !copy_d.exists() && !has_list_folder("PL3"));
        // Re-save "a" so the rest of the test's assertions on "a" stay intact.
        let a = save(&song("a", "Same"), b"not mp4", 61_000, None, None, Some("va".into()), None).unwrap();
        link_video("a", "vb");
        link_video("a", "vc");
        link_video("a", "vd");
        let _ = &a;
        assert!(any_listed(&[song("x", "X"), song("c", "C")]) && !all_listed(&[song("x", "X"), song("c", "C")]));
        // With `per_list` on, `all_listed_in` requires every song (including a music video's
        // song version) to be in that list's folder, not merely downloaded elsewhere.
        set_per_list(true);
        assert!(all_listed_in("PL1", &[song("c", "C"), song("e", "E")]));
        assert!(!all_listed_in("PL2", &[song("c", "C"), song("d", "D"), song("e", "E")]));
        assert!(all_listed_in("PL2", &[song("c", "C"), song("d", "D")]));
        assert!(!all_listed_in("PL2", &[song("a", "Same")]));
        set_per_list(false);
        assert!(all_listed_in("PL2", &[song("a", "Same")]));
        // A row's mark: the song itself, or a music video whose song version is downloaded.
        let video = |id: &str| Track { music_video: true, ..song(id, "V") };
        assert!(is_listed(&song("c", "C")) && is_listed(&video("vc")));
        assert!(!is_listed(&song("x", "X")) && !is_listed(&video("vx")));

        // A cover tagged the way a download is, read back: a file with no audio, just the
        // boxes the tags need.
        let mut mvhd = [&b"\0\0\0\x6cmvhd"[..], &[0; 100]].concat();
        mvhd[20..24].copy_from_slice(&1000u32.to_be_bytes()); // its timescale
        let m4a = [&b"\0\0\0\x14ftypM4A \0\0\0\0M4A "[..], b"\0\0\0\x74moov", &mvhd, b"\0\0\0\x08mdat"].concat();
        let mut png = Vec::new();
        image::RgbImage::from_pixel(4, 4, image::Rgb([30, 90, 220])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        save(&song("f", "F"), &m4a, 0, None, Some(png.clone()), Some("vf".into()), None).unwrap();
        assert_eq!((cover("f").as_deref(), cover("vf").as_deref()), (Some(&png[..]), Some(&png[..])));
        let art = crate::art::process(&cover("f").unwrap()).unwrap();
        assert!(art.accent.b() > art.accent.r(), "the accent is the cover's blue, not {:?}", art.accent);
        // The video saved on its own too, but that file is gone: its song version's plays,
        // so its cover is taken.
        std::fs::remove_file(save(&song("vf", "VF"), &m4a, 0, None, None, None, None).unwrap()).unwrap();
        assert_eq!(cover("vf").as_deref(), Some(&png[..]));

        // Opus comes as WebM and is saved as a tagged .opus, which plays.
        let o = save(&song("o", "O"), OPUS_WEBM, 1_010, None, Some(png.clone()), None, None).unwrap();
        assert_eq!(o, music.join("O.opus"));
        assert_eq!((read_tags(&o).unwrap().title.as_deref(), cover("o").as_deref()), (Some("O"), Some(&png[..])));
        assert_eq!(open("o").map(|s| crate::stream::decoder(s, true).unwrap().count()), Some(48_480 * 2));

        // MP3: converted from that Opus, and saved as an .mp3 with an ID3v2.3 tag in front
        // of the audio as it was encoded.
        let started = std::time::Instant::now();
        let mp3 = crate::mp3::encode_mp3(OPUS_WEBM.to_vec()).unwrap();
        eprintln!("1.01 s of Opus converted to {} bytes of MP3 in {:?}", mp3.len(), started.elapsed());
        // MPEG-1 Layer III, 256 kbps, 48 kHz; its first frame the Info tag (side info of
        // stereo: 32 bytes), with the delay and padding a player trims.
        assert_eq!((mp3[0], mp3[1] & 0xfe, mp3[2] >> 4, (mp3[2] >> 2) & 3), (0xff, 0xfa, 0b1101, 0b01));
        assert_eq!(&mp3[36..40], b"Info");
        let link = |name: &str| Link { name: name.into(), id: None };
        let t = Track { id: "m".into(), title: "M".into(), artists: vec![link("A"), link("B")], album: Some(link("Album")), track_nr: Some(2), explicit: true, ..Default::default() };
        let m = save(&t, &mp3, 1_010, None, Some(png.clone()), None, None).unwrap();
        assert_eq!(m, music.join("A, B - M.mp3"));
        let audio_of = |file: &Path| {
            let bytes = std::fs::read(file).unwrap();
            assert_eq!(&bytes[..4], b"ID3\x03", "ID3v2.3");
            let size = bytes[6..10].iter().fold(0, |n, b| n << 7 | usize::from(*b));
            bytes[10 + size..].to_vec()
        };
        assert!(audio_of(&m) == mp3, "the audio is as encoded");
        let tags = FileTags {
            title: Some("M".into()),
            artists: vec!["A".into(), "B".into()],
            album: Some("Album".into()),
            track_nr: Some(2),
            explicit: true,
            cover: Some(png.clone()),
            lyrics: None,
        };
        assert_eq!(read_tags(&m).unwrap(), tags);
        assert_eq!(mp3_tags(&m).unwrap().get_text(&id3_id(ID3_ALBUM_ARTIST)), Some("A"));
        assert_eq!(cover("m").as_deref(), Some(&png[..]));
        // Song info calls it what it is: an MP3, downloaded.
        let info = open("m").unwrap().info().cloned().unwrap();
        assert_eq!((info.codec, info.origin_label().as_str()), (crate::quality::Codec::Mp3, "Downloaded (.mp3)"));
        assert!(info.kbps.is_some());
        // It plays, as long as the Opus did: the Info tag's trim leaves no gap either end.
        {
            use rodio::Source;
            let mut d = crate::stream::decoder(open("m").unwrap(), true).unwrap();
            assert_eq!((d.channels().get(), d.sample_rate().get()), (2, 48_000));
            let length = d.total_duration().unwrap();
            assert!(length.abs_diff(std::time::Duration::from_millis(1_010)) < std::time::Duration::from_millis(5), "{length:?}");
            let samples: Vec<f32> = d.by_ref().collect();
            assert_eq!(samples.len(), 48_480 * 2);
            assert!(samples.iter().any(|s| s.abs() > 0.01), "not silence");
            // And seeks exactly.
            d.try_seek(std::time::Duration::from_millis(500)).unwrap();
            assert_eq!(d.count(), (48_480 - 24_000) * 2);
        }

        // Its lyrics go in its USLT frame, LRC as the setting says, and plain once it says so.
        {
            use crate::lyrics::{Line, Lyrics, Sync};
            let line = Line { start: 500, dur: 1000, text: "la".into(), ..Default::default() };
            let set = LyricsSet { sources: vec![Lyrics { lines: vec![line], sync: Sync::Line, provider: Provider::LrclibSynced, language: None, songwriters: vec![], unison: None }], ..Default::default() };
            save_lyrics("m", &set);
            assert_eq!(read_tags(&m).unwrap(), FileTags { lyrics: Some("[00:00.50]la\n[00:01.50]".into()), ..tags });
            let lyrics_become = |want: &str| {
                let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
                while read_tags(&m).ok().and_then(|t| t.lyrics).as_deref() != Some(want) {
                    assert!(std::time::Instant::now() < until, "lyrics tag never became {want:?}");
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            };
            set_file_lyrics(FileLyrics::Plain);
            lyrics_become("la");
            set_file_lyrics(FileLyrics::Synced);
            lyrics_become("[00:00.50]la\n[00:01.50]");
            assert_eq!(mp3_tags(&m).unwrap().unsync_text().count(), 1);
            assert!(audio_of(&m) == mp3, "retagged, the audio stays as it was");
            assert_eq!(read_tags(&m).unwrap().title.as_deref(), Some("M"));
        }

        // A file of one of the user's sources is saved as it came: the same audio in the
        // same container, the song's tags and cover in place of its own, and nothing
        // left in it that could say where it's from.
        {
            use rodio::Source;
            let from = dir.join("from-a-source");
            let given = |name: &str, bytes: &[u8]| {
                std::fs::write(&from, bytes).unwrap();
                let t = Track { id: name.into(), title: name.into(), artists: vec![link("A")], ..Default::default() };
                save_original(&t, &from, 1_000, Some(png.clone()), None, None)
            };
            let plays = |id: &str, codec: crate::quality::Codec, label: &str, pill: &str, bytes: &[u8]| {
                let info = open(id).unwrap().info().cloned().unwrap();
                assert_eq!((info.codec, info.origin_label().as_str(), info.short().as_deref()), (codec, label, Some(pill)));
                let was: Vec<f32> = crate::stream::decoder(crate::stream::Shared::from_bytes(bytes.to_vec(), 0, None), true).unwrap().collect();
                let mut d = crate::stream::decoder(open(id).unwrap(), false).unwrap();
                let (rate, channels) = (d.sample_rate().get() as usize, d.channels().get() as usize);
                let now: Vec<f32> = d.by_ref().collect();
                assert!(!was.is_empty() && was == now, "{id}: every sample as the source's file has it");
                // And seeks, to the sample.
                let at = was.len() / channels / 2;
                d.try_seek(std::time::Duration::from_secs_f64(at as f64 / rate as f64)).unwrap();
                let rest: Vec<f32> = d.collect();
                assert!(rest.len().abs_diff(was.len() - at * channels) <= channels && rest[..] == was[was.len() - rest.len()..], "{id}: sought to its middle");
            };
            let flac = given("fl", SOURCE_FLAC).unwrap();
            assert_eq!(flac, music.join("A - fl.flac"));
            assert_eq!(read_tags(&flac).unwrap(), FileTags { title: Some("fl".into()), artists: vec!["A".into()], cover: Some(png.clone()), ..Default::default() });
            plays("fl", crate::quality::Codec::Flac, "Downloaded (.flac)", "FLAC · 24-bit · 96 kHz", SOURCE_FLAC);
            // One with an ID3 tag in front of it is a FLAC file all the same, saved without it.
            let fronted = given("fi", &[&b"ID3\x04\0\0\0\0\x02\x00"[..], &[0; 256], SOURCE_FLAC].concat()).unwrap();
            assert_eq!(fronted, music.join("A - fi.flac"));
            assert!(std::fs::read(&fronted).unwrap().starts_with(b"fLaC"));
            plays("fi", crate::quality::Codec::Flac, "Downloaded (.flac)", "FLAC · 24-bit · 96 kHz", SOURCE_FLAC);
            let m4a = given("al", SOURCE_ALAC).unwrap();
            assert_eq!(m4a, music.join("A - al.m4a"));
            assert_eq!((read_tags(&m4a).unwrap().title.as_deref(), cover("al").as_deref()), (Some("al"), Some(&png[..])));
            plays("al", crate::quality::Codec::Alac, "Downloaded (.m4a)", "ALAC · 24-bit · 48 kHz", SOURCE_ALAC);
            let wav = given("wv", &source_wav()).unwrap();
            assert_eq!(wav, music.join("A - wv.wav"));
            assert_eq!((read_tags(&wav).unwrap().title.as_deref(), cover("wv").as_deref()), (Some("wv"), Some(&png[..])));
            plays("wv", crate::quality::Codec::Wav, "Downloaded (.wav)", "WAV · 16-bit · 48 kHz", &source_wav());
            // An MP3 with a tag of its source's: the audio stays, the tag's addresses go.
            {
                use lofty::id3::v2::{Frame, Id3v2Tag, TextInformationFrame};
                use lofty::tag::TagExt;
                let mut tag = Id3v2Tag::default();
                let text = |id: &'static str, value: &str| Frame::Text(TextInformationFrame::new(id3_id(id), lofty::TextEncoding::UTF16, value.to_owned()));
                tag.insert(text("TENC", "an encoder"));
                tag.insert(text("TCOP", "see https://example.com/t0ken"));
                tag.insert(id3_lyrics("https://example.com/t0ken"));
                let mut theirs = Vec::new();
                tag.dump_to(&mut theirs, id3_options()).unwrap();
                theirs.extend_from_slice(&mp3);
                let saved = given("m3", &theirs).unwrap();
                assert_eq!(saved, music.join("A - m3.mp3"));
                assert!(audio_of(&saved) == mp3, "the audio is the source's");
                let tag = mp3_tags(&saved).unwrap();
                assert_eq!((tag.get_text(&id3_id("TENC")), tag.get_text(&id3_id("TCOP")), tag.unsync_text().count()), (Some("an encoder"), None, 0));
                assert_eq!(read_tags(&saved).unwrap().title.as_deref(), Some("m3"));
            }
            // Lyrics go in each kind's own tag, and the audio is still what it was.
            {
                use crate::lyrics::{Line, Lyrics, Sync};
                let line = Line { start: 500, dur: 1000, text: "la".into(), ..Default::default() };
                let set = LyricsSet { sources: vec![Lyrics { lines: vec![line], sync: Sync::Line, provider: Provider::LrclibSynced, language: None, songwriters: vec![], unison: None }], ..Default::default() };
                for (id, file) in [("fl", &flac), ("wv", &wav), ("al", &m4a)] {
                    save_lyrics(id, &set);
                    assert_eq!(read_tags(file).unwrap().lyrics.as_deref(), Some("[00:00.50]la\n[00:01.50]"), "{id}");
                    assert_eq!((read_tags(file).unwrap().title.as_deref(), cover(id).as_deref()), (Some(id), Some(&png[..])), "{id}");
                }
                plays("fl", crate::quality::Codec::Flac, "Downloaded (.flac)", "FLAC · 24-bit · 96 kHz", SOURCE_FLAC);
                plays("wv", crate::quality::Codec::Wav, "Downloaded (.wav)", "WAV · 16-bit · 48 kHz", &source_wav());
                plays("al", crate::quality::Codec::Alac, "Downloaded (.m4a)", "ALAC · 24-bit · 48 kHz", SOURCE_ALAC);
            }
            // What isn't a kind of file that's saved, FLAC in an Ogg (whose tags aren't
            // rewritten here, so any page of it could say where it's from, past the
            // first ones too), and an .m4a whose tags can't be set once it's copied,
            // aren't: no file, no part of one, nothing listed.
            let files = || std::fs::read_dir(&music).unwrap().count();
            let before = files();
            assert!(given("no", b"not audio at all, whatever it was called").is_err());
            assert!(given("og", SOURCE_OGG_FLAC).is_err());
            let mut tagged = SOURCE_OGG_FLAC.to_vec();
            tagged.extend(std::iter::repeat_n(0, 128 * 1024).chain(b"url=https://example.com/t0ken".iter().copied()));
            assert!(given("ot", &tagged).is_err());
            assert!(given("bm", b"\0\0\0\x14ftypM4A \0\0\0\0M4A not an mp4 past this").is_err());
            assert_eq!(files(), before);
            assert!(path("no").is_none() && path("og").is_none() && path("ot").is_none() && path("bm").is_none());
            // The index says which file is each song's, and nothing of any source.
            let index = std::fs::read_to_string(dir.join("downloads.json")).unwrap();
            assert!(index.contains("A - fl.flac") && !index.contains("example.com") && !index.contains("t0ken") && !index.contains("from-a-source"));
            // Deleted like any other download.
            assert_eq!(delete("wv").unwrap(), Some(wav.clone()));
            assert!(!wav.exists() && path("wv").is_none());
        }

        // Kept playlists and playback agree about a video whose song alone was saved.
        let vc = video("vc");
        assert!(can_play(&vc, true, false));
        assert!(!can_play(&vc, false, false));
        assert_eq!(playback_file(&vc.id, true, false).and_then(|f| f.song).map(|t| t.id), Some("a".into()));
        assert!(playback_file(&vc.id, false, false).is_none());
        assert!(open(&vc.id).is_none());

        // The check keeps the picked occurrence, even when it skips a deleted file or
        // a version the playback setting doesn't allow.
        assert!(can_play(&song("c", "C"), true, false));
        std::fs::remove_file(&c).unwrap();
        std::fs::remove_file(&c_copy).unwrap();
        let c = song("c", "C");
        let a = song("a", "Same");
        let tracks = vec![a.clone(), c.clone(), vc.clone(), a];
        for (allow_song, ids) in [(true, &["a", "vc", "a"][..]), (false, &["a", "a"][..])] {
            let result = check_playback_queue(tracks.clone(), Some(3), allow_song, false);
            let (queue, start) = result.queue.unwrap();
            assert_eq!(queue.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ids);
            assert_eq!(start, ids.len() - 1);
            assert_eq!(result.missing, HashSet::from(["c".to_owned()]));
        }
        assert!(!can_play(&c, true, false));
        assert!(check_playback_queue(tracks.clone(), Some(1), true, false).queue.is_none());
        assert!(check_playback_queue(tracks, Some(2), false, false).queue.is_none());

        save(&vc, b"not mp4", 0, None, None, None, None).unwrap();
        for allow_song in [true, false] {
            assert!(can_play(&vc, allow_song, false));
            assert!(playback_file(&vc.id, allow_song, false).is_some_and(|f| f.song.is_none()));
        }
        assert!(open(&vc.id).is_some());

        // Deleted, a song goes off disk, out of the index and out of the lists.
        assert_eq!(delete("b").unwrap(), Some(b.clone()));
        assert!(!b.exists());
        assert_eq!(path("b"), None);
        assert!(!is_listed(&song("b", "Same")));
        let written: HashMap<String, Entry> = serde_json::from_slice(&std::fs::read(dir.join("downloads.json")).unwrap()).unwrap();
        assert!(!written.contains_key("b") && written.contains_key("a"));
        // Nothing left to delete the second time.
        assert_eq!(delete("b").unwrap(), None);
        // An entry whose file name another song's file now has: the entry goes, the file stays.
        let a = STATE.read().unwrap().index["a"].clone();
        STATE.write().unwrap().index.insert("moved".into(), a.clone());
        assert_eq!(delete("moved").unwrap(), Some(a.path.clone()));
        assert!(a.path.exists() && path("a").is_some() && path("moved").is_none());
        // Deleted before the index has where a move put it: the file goes, not only its entry,
        // unless it's another song's too.
        let (was, now) = (dir.join("old").join("late.m4a"), dir.join("late.m4a"));
        std::fs::write(&now, b"late").unwrap();
        {
            let mut st = STATE.write().unwrap();
            for id in ["late", "late2"] {
                st.index.insert(id.into(), Entry { path: was.clone(), ..a.clone() });
            }
            st.moved.insert(was, now.clone());
        }
        assert_eq!(delete("late").unwrap(), Some(now.clone()));
        assert!(now.exists() && path("late2").is_some());
        assert_eq!(delete("late2").unwrap(), Some(now.clone()));
        assert!(!now.exists());
        STATE.write().unwrap().moved.clear();

        // Kept downloaded: a song goes when its kept playlists let it go, from a list's own
        // folder or the downloads folder itself; one downloaded by hand never does.
        let kept = |lists: &[&str]| lists.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
        let ids = |ids: &[&str]| ids.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
        let k1 = save(&song("k1", "K1"), b"not mp4", 0, None, None, None, Some(&mix("PLk"))).unwrap();
        let k2 = save(&song("k2", "K2"), b"not mp4", 0, None, None, None, None).unwrap();
        let both = save(&song("both", "Both"), b"not mp4", 0, None, None, None, None).unwrap();
        let hand = save(&song("hand", "Hand"), b"not mp4", 0, None, None, None, None).unwrap();
        assert_eq!(k1.parent(), Some(&*music.join("Mix (3)")));
        let tag_all = || {
            tag_kept("k1", &k1, &kept(&["PLk"]));
            tag_kept("k2", &k2, &kept(&["PLk"]));
            tag_kept("both", &both, &kept(&["PLk", "PLj"]));
        };
        // The setting off: nothing's tagged, so nothing's ever deleted.
        set_cleanup(false);
        tag_all();
        assert!(STATE.read().unwrap().index.values().all(|e| e.kept_for.is_empty()));
        set_cleanup(true);
        tag_all();
        // Only while the entry is still that file.
        tag_kept("hand", &k1, &kept(&["PLk"]));
        // Saved again, it's still on disk for the same playlists.
        save(&song("k2", "K2"), b"not mp4", 0, None, None, None, None).unwrap();
        let written: HashMap<String, Entry> = serde_json::from_slice(&std::fs::read(dir.join("downloads.json")).unwrap()).unwrap();
        assert_eq!((written["k2"].kept_for.clone(), written["hand"].kept_for.clone()), (kept(&["PLk"]), Vec::new()));
        // PLj not loaded: nothing goes, though PLk lets go of k1 and k2.
        let both_kept = kept(&["PLk", "PLj"]);
        assert!(relist(&both_kept, &[("PLk".into(), ids(&["hand"]))]).is_empty());
        // Nor with no lists at all, as while cleanup is held: they stay tagged for a later run.
        assert!(relist(&both_kept, &[]).is_empty());
        assert!(k1.exists() && k2.exists());
        assert_eq!(STATE.read().unwrap().index["k1"].kept_for, kept(&["PLk"]));
        // Turned off: every song is the listener's from then on, and nothing's deleted.
        set_cleanup(false);
        assert!(relist(&both_kept, &[("PLk".into(), ids(&["hand"])), ("PLj".into(), Vec::new())]).is_empty());
        assert!(STATE.read().unwrap().index.values().all(|e| e.kept_for.is_empty()));
        set_cleanup(true);
        tag_all();
        // On, both loaded: what PLk lets go of goes, unless PLj still lists it; by hand stays.
        let mut gone = relist(&both_kept, &[("PLk".into(), ids(&["hand"])), ("PLj".into(), ids(&["both"]))]);
        gone.sort();
        assert_eq!(gone, [("k1".to_owned(), k1.clone()), ("k2".to_owned(), k2.clone())]);
        assert!(!k1.exists() && !k2.exists() && path("k1").is_none());
        assert!(both.exists() && hand.exists());
        // Downloaded by hand meanwhile: it's the listener's, and stays.
        clear_kept(&ids(&["both"]));
        assert!(relist(&both_kept, &[("PLk".into(), Vec::new()), ("PLj".into(), Vec::new())]).is_empty());
        assert!(both.exists());

        // Kept song in two playlists with per-list copies: leaving one removes only its copy,
        // including when the dropped list held the primary file (promoting the surviving copy).
        let s_primary = save(&song("kp", "KP"), b"not mp4", 0, None, None, None, Some(&mix("PLp1"))).unwrap();
        let s_copy = copy_to_list(&song("kp", "KP"), &mix("PLp2")).unwrap().unwrap();
        tag_kept("kp", &s_primary, &kept(&["PLp1", "PLp2"]));
        // Leaving PLp2 removes s_copy while s_primary stays.
        assert!(relist(&kept(&["PLp1", "PLp2"]), &[("PLp1".into(), ids(&["kp"])), ("PLp2".into(), Vec::new())]).is_empty());
        assert!(s_primary.is_file() && !s_copy.exists());
        // Copy back to PLp2, then leave PLp1: s_primary is deleted and s_copy promoted.
        let s_copy = copy_to_list(&song("kp", "KP"), &mix("PLp2")).unwrap().unwrap();
        assert!(relist(&kept(&["PLp1", "PLp2"]), &[("PLp1".into(), ids(&["kp"])), ("PLp2".into(), ids(&["kp"]))]).is_empty());
        assert!(relist(&kept(&["PLp1", "PLp2"]), &[("PLp1".into(), Vec::new()), ("PLp2".into(), ids(&["kp"]))]).is_empty());
        assert!(!s_primary.exists() && s_copy.is_file());
        let written: HashMap<String, Entry> = serde_json::from_slice(&std::fs::read(dir.join("downloads.json")).unwrap()).unwrap();
        assert_eq!(written["kp"].path, s_copy);
        assert_eq!(written["kp"].list.as_deref(), Some("PLp2"));
        assert!(written["kp"].copies.is_empty());
        // Leaving the last kept playlist deletes the promoted file too.
        assert_eq!(relist(&kept(&["PLp1", "PLp2"]), &[("PLp1".into(), Vec::new()), ("PLp2".into(), Vec::new())]).len(), 1);
        assert!(!s_copy.exists());
        set_cleanup(false);

        // Deleting a playlist's primary folder keeps the song playable from another list's copy.
        let rp_track = song("rp", "RP");
        let rp_main = save(&rp_track, b"not mp4", 0, None, None, None, Some(&mix("PLr1"))).unwrap();
        let rp_copy = copy_to_list(&rp_track, &mix("PLr2")).unwrap().unwrap();
        std::fs::remove_dir_all(rp_main.parent().unwrap()).unwrap();
        assert!(!rp_main.exists() && rp_copy.is_file());
        assert_eq!(playback_file("rp", false, false).map(|f| f.path), Some(rp_copy.clone()));
        assert!(open("rp").is_some());
        STATE.write().unwrap().gone.insert("rp".into());
        let checked = check_playback_queue(vec![rp_track.clone()], Some(0), false, false);
        assert_eq!(checked.queue.map(|(q, i)| (q.len(), i)), Some((1, 0)));
        assert!(checked.missing.is_empty());
        assert!(can_play(&rp_track, false, false));
        std::fs::remove_file(&rp_copy).unwrap();
        assert!(playback_file("rp", false, false).is_none());
        assert!(open("rp").is_none());
        let checked = check_playback_queue(vec![rp_track.clone()], Some(0), false, false);
        assert!(checked.queue.is_none());
        assert_eq!(checked.missing, HashSet::from(["rp".to_owned()]));
        assert!(!can_play(&rp_track, false, false));

        // Lyrics updates and `.opus` -> `.ogg` rename touch both the primary file and copies.
        let op_main = save(&song("op", "OP"), OPUS_WEBM, 1_010, None, None, None, Some(&mix("PLo1"))).unwrap();
        let op_copy = copy_to_list(&song("op", "OP"), &mix("PLo2")).unwrap().unwrap();
        assert_eq!((op_main.extension().and_then(|e| e.to_str()), op_copy.extension().and_then(|e| e.to_str())), (Some("opus"), Some("opus")));
        assert_eq!(count_opus_ext("opus"), 3); // "o" + op_main + op_copy
        assert_eq!(rename_opus_ext("opus", "ogg"), 3);
        let op_main_ogg = op_main.with_extension("ogg");
        let op_copy_ogg = op_copy.with_extension("ogg");
        assert!(!op_main.exists() && !op_copy.exists() && op_main_ogg.is_file() && op_copy_ogg.is_file());
        assert_eq!(count_opus_ext("opus"), 0);
        assert_eq!(count_opus_ext("ogg"), 3);
        let line = |text: &str| crate::lyrics::Line { start: 0, dur: 1000, text: text.into(), ..Default::default() };
        let lrc_a = crate::lyrics::Lyrics { lines: vec![line("first")], sync: crate::lyrics::Sync::Line, provider: Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
        let lrc_b = crate::lyrics::Lyrics { lines: vec![line("second")], sync: crate::lyrics::Sync::Line, provider: Provider::LrclibSynced, language: None, songwriters: vec![], unison: None };
        save_lyrics("op", &LyricsSet { sources: vec![lrc_a, lrc_b], ..Default::default() });
        assert!(read_tags(&op_main_ogg).unwrap().lyrics.as_deref().is_some_and(|l| l.contains("first")));
        assert!(read_tags(&op_copy_ogg).unwrap().lyrics.as_deref().is_some_and(|l| l.contains("first")));
        let all_providers = || Provider::ALL.iter().map(|p| (*p, true)).collect();
        set_lyric_choice(all_providers(), HashMap::from([("op".to_owned(), Provider::LrclibSynced)]), HashMap::new());
        follow_lyric_choice("op");
        set_lyric_choice(all_providers(), HashMap::new(), HashMap::new());
        assert!(read_tags(&op_main_ogg).unwrap().lyrics.as_deref().is_some_and(|l| l.contains("second")));
        assert!(read_tags(&op_copy_ogg).unwrap().lyrics.as_deref().is_some_and(|l| l.contains("second")));
        reset_lyrics("op", &LyricsSet::default(), || true).unwrap();
        assert_eq!(read_tags(&op_main_ogg).unwrap().lyrics, None);
        assert_eq!(read_tags(&op_copy_ogg).unwrap().lyrics, None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 1.01 s of stereo Opus in WebM, as YouTube sends it (see `opus::tests`).
    const OPUS_WEBM: &[u8] = include_bytes!("testdata/opus.webm");

    /// Files as one of the user's sources may give them.
    const SOURCE_FLAC: &[u8] = include_bytes!("testdata/ramp-24-96.flac");
    const SOURCE_ALAC: &[u8] = include_bytes!("testdata/ramp-24-48.m4a");
    const SOURCE_OGG_FLAC: &[u8] = include_bytes!("testdata/flac-16-44.oga");

    /// Half a second of 16-bit 48 kHz stereo in a WAV: its samples, and the notes a file
    /// may come with: what made it, with an address in it, what a broadcaster and a
    /// recorder write, and a chunk no one knows.
    fn source_wav() -> Vec<u8> {
        let samples: Vec<u8> = (0..24_000i32).flat_map(|n| [(n % 500 - 250) as i16, (250 - n % 500) as i16]).flat_map(i16::to_le_bytes).collect();
        let info = b"INFOICMT\x1a\0\0\0https://example.com/t0ken\0";
        let chunks: [(&[u8; 4], &[u8]); 6] = [
            (b"fmt ", b"\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0"),
            (b"bext", b"made at example.com for t0ken"),
            (b"LIST", info),
            (b"data", &samples),
            (b"iXML", b"<BWFXML><NOTE>https://example.com/t0ken</NOTE></BWFXML>"),
            (b"odd ", b"abc"),
        ];
        let mut out = b"RIFF\0\0\0\0WAVE".to_vec();
        for (id, body) in chunks {
            out.extend_from_slice(id);
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(body);
            out.resize(out.len() + body.len() % 2, 0);
        }
        let size = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&size.to_le_bytes());
        out
    }

    /// A folder of a test's own.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ytm-rs-downloads-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A .flac of a source's is tagged by rewriting what comes before its audio: every
    /// frame after that is the same byte, the tags it came with that could hold an
    /// address are gone, and the rest stay.
    #[test]
    fn a_sources_flac_is_tagged_around_its_audio() {
        let dir = scratch("flac");
        let (theirs, ours) = (dir.join("theirs.flac"), dir.join("ours.flac"));
        std::fs::write(&theirs, SOURCE_FLAC).unwrap();
        // As a source may send it: its own comments, and two pictures, one a link.
        let plain = Flac::read(&theirs).unwrap();
        let audio = SOURCE_FLAC[plain.audio_at as usize..].to_vec();
        let mut flac = Flac::read(&theirs).unwrap();
        let said = [("ARTIST", "Someone Else"), ("comment", "from https://example.com/t0ken"), ("PURL", "t0ken"), ("ENCODER", "an encoder"), ("ISRC", "GB0000000000"), ("NOTE", "www.example.com"), ("LYRICS", "theirs")];
        flac.set_comments(&Comments { vendor: "a vendor".into(), items: said.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect() });
        flac.blocks.push((Flac::PICTURE, flac_picture("-->", b"https://example.com/t0ken.jpg")));
        flac.write(&theirs, &dir.join("said.flac")).unwrap();
        std::fs::rename(dir.join("said.flac"), &theirs).unwrap();
        let link = |name: &str| Link { name: name.into(), id: None };
        let t = Track { id: "f".into(), title: "F".into(), artists: vec![link("A"), link("B")], album: Some(link("Album")), track_nr: Some(3), explicit: true, ..Default::default() };
        let mut png = Vec::new();
        image::RgbImage::from_pixel(4, 4, image::Rgb([30, 90, 220])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();

        // With no cover to give it, its own picture stays unless it's a link.
        tag_flac(&theirs, &ours, &t, None).unwrap();
        assert_eq!(read_tags(&ours).unwrap().cover, None);
        tag_flac(&theirs, &ours, &t, Some(png.clone())).unwrap();
        let bytes = std::fs::read(&ours).unwrap();
        let tagged = Flac::read(&ours).unwrap();
        assert!(bytes[tagged.audio_at as usize..] == audio[..], "every frame as it came");
        assert_eq!(tagged.blocks[0], plain.blocks[0], "and what the stream is");
        let text = String::from_utf8_lossy(&bytes[..tagged.audio_at as usize]).to_lowercase();
        assert!(!text.contains("example.com") && !text.contains("t0ken") && !text.contains("theirs") && !text.contains("someone else"), "{text}");
        let comments = tagged.comments();
        assert_eq!((comments.vendor.as_str(), comments.get("encoder"), comments.get("ISRC"), comments.get(ALBUM_ARTIST)), ("", Some("an encoder"), Some("GB0000000000"), Some("A")), "the source's vendor string isn't kept");
        let tags = FileTags { title: Some("F".into()), artists: vec!["A".into(), "B".into()], album: Some("Album".into()), track_nr: Some(3), explicit: true, cover: Some(png.clone()), lyrics: None };
        assert_eq!(read_tags(&ours).unwrap(), tags);
        // Other readers find the same in it.
        {
            use lofty::prelude::*;
            let read = lofty::read_from_path(&ours).unwrap();
            let tag = read.primary_tag().unwrap();
            assert_eq!((tag.title().as_deref(), tag.album().as_deref(), tag.pictures().len()), (Some("F"), Some("Album"), 1));
            assert_eq!(read.properties().sample_rate(), Some(96_000));
        }
        // Tags of other kinds stuck on either end of it (ID3 in front, which doesn't
        // stop it being FLAC; ID3v1 and APE after) go, and the audio between stays.
        {
            let front = [&b"ID3\x03\0\0\0\0\x02\x10"[..], b"TCOP\0\0\0\x1a\0\0\0https://example.com/t0ken", &[0; 236]].concat();
            let mut ape = [&b"APETAGEX\xd0\x07\0\0"[..], &73u32.to_le_bytes(), &1u32.to_le_bytes(), &[0, 0, 0, 0xa0], &[0; 8]].concat();
            ape.extend_from_slice(b"\x19\0\0\0\0\0\0\0Comment\0https://example.com/t0ken");
            ape.extend_from_slice(&[&b"APETAGEX\xd0\x07\0\0"[..], &73u32.to_le_bytes(), &1u32.to_le_bytes(), &[0, 0, 0, 0x80], &[0; 8]].concat());
            assert_eq!(ape.len(), 32 + 73);
            let id3v1 = [&b"TAGt0ken at example.com"[..], &[0; 105]].concat();
            let stuck = dir.join("stuck.flac");
            std::fs::write(&stuck, [&front[..], SOURCE_FLAC, &ape, &id3v1].concat()).unwrap();
            assert_eq!(audio_span(&mut std::fs::File::open(&stuck).unwrap()).unwrap(), (front.len() as u64, (front.len() + SOURCE_FLAC.len()) as u64));
            let (bare, clean) = (dir.join("bare.flac"), dir.join("clean.flac"));
            std::fs::write(&bare, SOURCE_FLAC).unwrap();
            tag_flac(&stuck, &clean, &t, Some(png.clone())).unwrap();
            tag_flac(&bare, &stuck, &t, Some(png.clone())).unwrap();
            assert!(std::fs::read(&clean).unwrap() == std::fs::read(&stuck).unwrap(), "the same file as one that came bare");
            std::fs::remove_file(&bare).unwrap();
            // An MP3's are told the same way, each kind alone or together.
            let mp3 = [&[0xff, 0xfb, 0x90, 0x64][..], &[0x55; 2_000]].concat();
            for (name, before, after) in [("none", vec![], vec![]), ("ID3v1", vec![], id3v1.clone()), ("APE", vec![], ape.clone()), ("all", front.clone(), [&ape[..], &id3v1].concat())] {
                std::fs::write(&stuck, [&before[..], &mp3, &after].concat()).unwrap();
                let out = dir.join("clean.mp3");
                mp3_write(&stuck, &out, &Default::default()).unwrap();
                assert!(std::fs::read(&out).unwrap() == mp3, "{name}");
                std::fs::remove_file(&out).unwrap();
            }
            std::fs::remove_file(&stuck).unwrap();
            std::fs::remove_file(&clean).unwrap();
        }
        // Its lyrics are set and taken away the same way.
        write_lyrics(&ours, Container::Flac, Some("la")).unwrap();
        assert_eq!(read_tags(&ours).unwrap(), FileTags { lyrics: Some("la".into()), ..read_tags(&ours).unwrap() });
        write_lyrics(&ours, Container::Flac, None).unwrap();
        assert_eq!(read_tags(&ours).unwrap(), tags);
        let bytes = std::fs::read(&ours).unwrap();
        assert!(bytes[Flac::read(&ours).unwrap().audio_at as usize..] == audio[..]);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no part left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A .wav of a source's keeps every chunk but its notes, which may say anything, and
    /// has the song's tags after them, where they're looked for.
    #[test]
    fn a_sources_wav_is_tagged_after_its_samples() {
        let dir = scratch("wav");
        let (theirs, ours) = (dir.join("theirs.wav"), dir.join("ours.wav"));
        let wav = source_wav();
        std::fs::write(&theirs, &wav).unwrap();
        let t = Track { id: "w".into(), title: "W".into(), artists: vec![Link { name: "A".into(), id: None }], ..Default::default() };
        let mut tag = wav_tags(&theirs).unwrap();
        id3_scrub(&mut tag);
        id3_fill(&mut tag, &t, None);
        wav_write(&theirs, &ours, &tag).unwrap();
        let bytes = std::fs::read(&ours).unwrap();
        let data = |file: &[u8]| {
            let at = file.windows(4).position(|w| w == b"data").unwrap();
            file[at..at + 8 + 96_000].to_vec()
        };
        assert!(data(&bytes) == data(&wav), "every sample as it came");
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8);
        // Only what it takes to play it, and the tag.
        let chunks = |file: &[u8]| {
            let (mut ids, mut at) = (Vec::new(), 12);
            while at + 8 <= file.len() {
                let len = u32::from_le_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
                ids.push(String::from_utf8_lossy(&file[at..at + 4]).into_owned());
                at += 8 + len + len % 2;
            }
            ids
        };
        assert_eq!(chunks(&bytes), ["fmt ", "data", "id3 "]);
        assert!(!bytes.windows(11).any(|w| w == b"example.com") && !bytes.windows(5).any(|w| w == b"t0ken"));
        assert_eq!(read_tags(&ours).unwrap(), FileTags { title: Some("W".into()), artists: vec!["A".into()], ..Default::default() });
        // Tagged again (its lyrics, say), it has one tag still, and the same samples.
        write_lyrics(&ours, Container::Wav, Some("la")).unwrap();
        let again = std::fs::read(&ours).unwrap();
        assert_eq!(read_tags(&ours).unwrap().lyrics.as_deref(), Some("la"));
        assert!(data(&again) == data(&wav));
        assert_eq!(chunks(&again), ["fmt ", "data", "id3 "]);
        // Other readers find the same in it.
        {
            use lofty::prelude::*;
            let read = lofty::read_from_path(&ours).unwrap();
            assert_eq!((read.primary_tag().unwrap().title().as_deref(), read.properties().sample_rate()), (Some("W"), Some(48_000)));
        }
        // One whose samples were never counted, as a file written as it's made is.
        let mut open_ended = wav.clone();
        let at = open_ended.windows(4).position(|w| w == b"data").unwrap();
        open_ended.truncate(at + 8 + 96_000);
        open_ended[at + 4..at + 8].copy_from_slice(&0u32.to_le_bytes());
        std::fs::write(&theirs, &open_ended).unwrap();
        wav_write(&theirs, &ours, &tag).unwrap();
        assert!(data(&std::fs::read(&ours).unwrap())[8..] == data(&wav)[8..]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An .m4a of a source's keeps its audio, and loses the tags that could hold an address.
    #[test]
    fn a_sources_m4a_loses_the_tags_that_could_say_where_its_from() {
        let dir = scratch("m4a");
        let file = dir.join("theirs.m4a");
        std::fs::write(&file, SOURCE_ALAC).unwrap();
        let mut theirs = mp4ameta::Tag::read_from_path(&file).unwrap();
        theirs.set_comment("from https://example.com/t0ken");
        theirs.set_copyright("see www.example.com");
        theirs.set_artist("Someone Else");
        theirs.set_genre("Synth-pop");
        theirs.write_to_path(&file).unwrap();
        let t = Track { id: "a".into(), title: "T".into(), artists: vec![Link { name: "A".into(), id: None }], ..Default::default() };
        tag(&file, &t, None, true).unwrap();
        let bytes = std::fs::read(&file).unwrap();
        assert!(!bytes.windows(11).any(|w| w == b"example.com") && !bytes.windows(5).any(|w| w == b"t0ken"));
        let ours = mp4ameta::Tag::read_from_path(&file).unwrap();
        assert_eq!((ours.title(), ours.artists().collect::<Vec<_>>(), ours.genre()), (Some("T"), vec!["A"], Some("Synth-pop")));
        let samples = |bytes: &[u8]| crate::stream::decoder(crate::stream::Shared::from_bytes(bytes.to_vec(), 0, None), true).unwrap().collect::<Vec<f32>>();
        assert!(samples(&bytes) == samples(SOURCE_ALAC) && !samples(&bytes).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_saved_file_is_told_by_its_name_and_by_whats_in_it() {
        for (name, kind) in [("a.m4a", Some(Container::M4a)), ("a.opus", Some(Container::Opus)), ("a.mp3", Some(Container::Mp3)), ("a.flac", Some(Container::Flac)), ("a.wav", Some(Container::Wav)), ("a.oga", None), ("a.webm", None)] {
            assert_eq!(Container::of_path(Path::new(name)), kind, "{name}");
        }
        assert_eq!(Container::of_bytes(SOURCE_FLAC), Some(Container::Flac));
        assert_eq!(Container::of_bytes(&source_wav()), Some(Container::Wav));
        assert_eq!(Container::of_bytes(SOURCE_ALAC), Some(Container::M4a));
        assert_eq!(Container::of_bytes(SOURCE_OGG_FLAC), None);
        assert!(carries_address("Comment", "") && carries_address("WWWAUDIOFILE", "") && carries_address("ISRC", "see HTTPS://example.com") && !carries_address("ISRC", "GB0000000000"));
    }

    /// An Ogg file's packets after its two header packets: the audio.
    fn ogg_audio(file: &Path) -> Vec<Vec<u8>> {
        let mut r = ogg::reading::PacketReader::new(std::fs::File::open(file).unwrap());
        std::iter::from_fn(|| r.read_packet().unwrap()).skip(2).map(|p| p.data).collect()
    }

    #[test]
    fn opus_files_are_tagged_and_retagged_leaving_the_audio_as_it_is() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-opus-tags-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("song.opus");
        std::fs::write(&file, crate::opus::webm_to_ogg(OPUS_WEBM).unwrap()).unwrap();
        let audio = ogg_audio(&file);
        assert_eq!(audio.len(), 51);

        let link = |name: &str| Link { name: name.into(), id: None };
        let t = Track { id: "o".into(), title: "Song".into(), artists: vec![link("A"), link("B")], album: Some(link("Album")), track_nr: Some(3), explicit: true, ..Default::default() };
        let jpeg = [&[0xff, 0xd8, 0xff, 0xe0][..], &[7; 5000]].concat();
        tag_opus(&file, &t, Some(jpeg.clone()), false).unwrap();
        let tags = FileTags {
            title: Some("Song".into()),
            artists: vec!["A".into(), "B".into()],
            album: Some("Album".into()),
            track_nr: Some(3),
            explicit: true,
            cover: Some(jpeg),
            lyrics: None,
        };
        assert_eq!(read_tags(&file).unwrap(), tags);
        assert_eq!(opus_tags(&file).unwrap().get(ALBUM_ARTIST), Some("A"));
        assert_eq!(ogg_audio(&file), audio);

        write_lyrics(&file, Container::Opus, Some("[00:00.50]la")).unwrap();
        assert_eq!(read_tags(&file).unwrap(), FileTags { lyrics: Some("[00:00.50]la".into()), ..tags });
        assert_eq!(ogg_audio(&file), audio);
        write_lyrics(&file, Container::Opus, None).unwrap();
        assert_eq!(read_tags(&file).unwrap().lyrics, None);
        assert_eq!(ogg_audio(&file), audio);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no part left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fragmented_downloads_are_laid_out_plain_keeping_their_date() {
        use crate::m4a::tests::{fragmented, samples};
        let dir = std::env::temp_dir().join(format!("ytm-rs-unfragment-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (old, other) = (dir.join("old.m4a"), dir.join("other.webm"));
        let data = fragmented(&[samples(10, 1), samples(10, 2)]);
        std::fs::write(&old, &data).unwrap();
        std::fs::write(&other, &data).unwrap();
        let then = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(then).unwrap();

        unfragment_all(vec![old.clone(), other.clone(), dir.join("gone.m4a")]);
        assert_eq!(std::fs::read(&old).unwrap(), crate::m4a::unfragment(&data).unwrap());
        assert_eq!(std::fs::metadata(&old).unwrap().modified().unwrap(), then);
        assert_eq!(std::fs::read(&other).unwrap(), data, "only .m4a files");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no part left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retiming_one_song_doesnt_cancel_anothers_write() {
        // Song a clicked, then song b while a waits: both get written.
        assert!(retime_settled("retime-a", || assert!(retime_settled("retime-b", || {}))));
        // A second click on the same song while the first waits: only the second writes.
        assert!(!retime_settled("retime-a", || assert!(retime_settled("retime-a", || {}))));
    }

    #[test]
    fn the_file_gets_the_chosen_sources_lyrics_as_set() {
        use crate::lyrics::{Line, Lyrics, Sync};
        let lyrics = |provider, text: &str| Lyrics { lines: vec![Line { start: 2000, dur: 1000, text: text.into(), ..Default::default() }], sync: Sync::Line, provider, language: None, songwriters: vec![], unison: None };
        let set = LyricsSet { sources: vec![lyrics(Provider::BLyricsRich, "first"), lyrics(Provider::LrclibSynced, "picked")], ..Default::default() };
        let order: Vec<(Provider, bool)> = Provider::ALL.iter().map(|p| (*p, true)).collect();
        let pins = HashMap::from([("v".to_owned(), Provider::LrclibSynced)]);
        let chosen = crate::lyrics::choose(&order, &pins, "v", &set);
        assert_eq!(tag_text(&set, chosen, FileLyrics::Synced, 0).as_deref(), Some("[00:02.00]picked
[00:03.00]"));
        assert_eq!(tag_text(&set, chosen, FileLyrics::Synced, -300).as_deref(), Some("[00:01.70]picked
[00:02.70]"));
        assert_eq!(tag_text(&set, chosen, FileLyrics::Plain, 0).as_deref(), Some("picked"));
        assert_eq!(tag_text(&set, chosen, FileLyrics::Off, 0), None);
        // No pick: the first in order.
        let first = crate::lyrics::choose(&order, &HashMap::new(), "v", &set);
        assert_eq!(tag_text(&set, first, FileLyrics::Plain, 0).as_deref(), Some("first"));
        assert_eq!(tag_text(&set, None, FileLyrics::Synced, 0), None);
        assert_eq!(FileLyrics::from_key(""), FileLyrics::Synced);
        assert!(FileLyrics::ALL.iter().all(|m| FileLyrics::from_key(m.key()) == *m));
    }

    #[test]
    fn lyrics_saved_with_a_later_date_than_now_are_of_unknown_age() {
        let file = std::env::temp_dir().join(format!("ytm-rs-lyrics-age-test-{}.json", std::process::id()));
        std::fs::write(&file, b"{}").unwrap();
        let set_mtime = |t| std::fs::File::options().write(true).open(&file).unwrap().set_modified(t).unwrap();
        let day = std::time::Duration::from_secs(24 * 3600);
        set_mtime(std::time::SystemTime::now() - day);
        assert!(file_age(&file).is_some_and(|a| a >= day && a < 2 * day));
        // The clock was put back: not "brand new" for weeks, but unknown, so looked up again.
        set_mtime(std::time::SystemTime::now() + day);
        assert_eq!(file_age(&file), None);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_new_source_order_retags_the_file_without_a_lookup_and_only_then() {
        use crate::lyrics::{Line, Lyrics, Sync};
        let dir = std::env::temp_dir().join(format!("ytm-rs-lyrics-tag-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Not an .m4a, .opus or .mp3: the tag itself is left alone, what's noted is what's checked.
        let (audio, file) = (dir.join("song.webm"), dir.join("v.json"));
        let lyrics = |provider| Lyrics { lines: vec![Line { start: 0, dur: 1000, text: "la".into(), ..Default::default() }], sync: Sync::Line, provider, language: None, songwriters: vec![], unison: None };
        let set = LyricsSet { sources: vec![lyrics(Provider::BLyricsRich), lyrics(Provider::LrclibSynced)], ..Default::default() };
        let first = |order: [Provider; 2]| move |_: &str, set: &LyricsSet| crate::lyrics::choose(&order.map(|p| (p, true)), &HashMap::new(), "v", set);
        // Saved before the tagged source was noted, a month ago.
        std::fs::write(&file, serde_json::to_vec(&set).unwrap()).unwrap();
        let month_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(30 * 24 * 3600);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(month_ago).unwrap();
        let noted = || read_saved(&file).unwrap().tagged;
        let rich = first([Provider::BLyricsRich, Provider::LrclibSynced]);
        // Once, to bring the file's tag in line; noted, and the lyrics keep their age.
        assert!(sync_tag(&audio, &file, "v", rich, false));
        assert_eq!(noted().as_deref(), Some(Provider::BLyricsRich.key()));
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), month_ago);
        // Played again, the order as it was: nothing to do.
        assert!(!sync_tag(&audio, &file, "v", rich, false));
        // LRCLib moved up: retagged from it.
        let lrclib = first([Provider::LrclibSynced, Provider::BLyricsRich]);
        assert!(sync_tag(&audio, &file, "v", lrclib, false));
        assert_eq!(noted().as_deref(), Some(Provider::LrclibSynced.key()));
        assert!(!sync_tag(&audio, &file, "v", lrclib, false));
        // A pick or new timing always retags.
        assert!(sync_tag(&audio, &file, "v", lrclib, true));
        assert_eq!(read_saved(&file).unwrap().set.sources.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tag_that_couldnt_be_written_isnt_noted() {
        use crate::lyrics::{Line, Lyrics, Sync};
        let dir = std::env::temp_dir().join(format!("ytm-rs-lyrics-tag-fail-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // An .m4a that isn't one: its tag can't be read or written.
        let (audio, file) = (dir.join("song.m4a"), dir.join("v.json"));
        std::fs::write(&audio, b"not an mp4").unwrap();
        let lyrics = Lyrics { lines: vec![Line { start: 0, dur: 1000, text: "la".into(), ..Default::default() }], sync: Sync::Line, provider: Provider::LrclibSynced, language: None, songwriters: vec![], unison: None };
        let set = LyricsSet { sources: vec![lyrics], ..Default::default() };
        std::fs::write(&file, serde_json::to_vec(&set).unwrap()).unwrap();
        let lrclib = |_: &str, _: &LyricsSet| Some(Provider::LrclibSynced);
        assert!(!sync_tag(&audio, &file, "v", lrclib, false));
        assert!(!sync_tag(&audio, &file, "v", lrclib, true));
        // Still not noted: the next play tries again.
        assert_eq!(read_saved(&file).unwrap().tagged, None);
        assert_eq!(std::fs::read(&audio).unwrap(), b"not an mp4");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reset_with_no_automatic_lyrics_clears_the_saved_ones_and_only_the_lyrics_tag() {
        use crate::lyrics::{Line, Lyrics, Sync};
        let dir = std::env::temp_dir().join(format!("ytm-rs-lyrics-reset-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (audio, file) = (dir.join("song.opus"), dir.join("lyrics").join("o.json"));
        std::fs::write(&audio, crate::opus::webm_to_ogg(OPUS_WEBM).unwrap()).unwrap();
        let t = Track { id: "o".into(), title: "Song".into(), ..Default::default() };
        tag_opus(&audio, &t, None, false).unwrap();
        let line = |text: &str| Line { start: 0, dur: 1000, text: text.into(), ..Default::default() };
        let custom = LyricsSet { sources: vec![Lyrics { lines: vec![line("mine")], sync: Sync::None, provider: Provider::LocalPlain, language: None, songwriters: vec![], unison: None }], ..Default::default() };
        let local = |_: &str, _: &LyricsSet| Some(Provider::LocalPlain);

        // Custom lyrics set before the download: written to it, file and tag.
        keep_custom_files(&audio, &file, "o", local, || Some(custom.clone()));
        assert_eq!(read_saved(&file).unwrap().set.sources[0].lines[0].text, "mine");
        let tagged = read_tags(&audio).unwrap().lyrics;
        assert!(tagged.as_deref().is_some_and(|l| l.contains("mine")), "{tagged:?}");

        // A look that failed part way and found nothing leaves them, file and tag.
        let failed = LyricsSet { incomplete: true, ..Default::default() };
        reset_files(&audio, &file, "o", &failed, local, || true).unwrap();
        assert_eq!(read_saved(&file).unwrap().set.sources[0].lines[0].text, "mine");
        assert!(read_tags(&audio).unwrap().lyrics.is_some_and(|l| l.contains("mine")));

        // A reset that a newer save came before leaves them.
        reset_files(&audio, &file, "o", &LyricsSet::default(), local, || false).unwrap();
        assert!(file.is_file());

        // Reset with nobody having lyrics: the saved ones go, the tag goes, the title stays.
        reset_files(&audio, &file, "o", &LyricsSet::default(), local, || true).unwrap();
        assert!(!file.exists());
        let tags = read_tags(&audio).unwrap();
        assert_eq!((tags.lyrics, tags.title.as_deref()), (None, Some("Song")));
        // Again, with nothing left to remove: fine.
        reset_files(&audio, &file, "o", &LyricsSet::default(), local, || true).unwrap();

        // Custom lyrics cleared meanwhile aren't put back.
        keep_custom_files(&audio, &file, "o", local, || None);
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_lyrics_that_cant_be_removed_fail_the_reset() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-lyrics-reset-error-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // A folder where the lyrics file should be: removing it as a file fails.
        let (audio, file) = (dir.join("song.mp3"), dir.join("lyrics").join("o.json"));
        std::fs::create_dir_all(file.join("inside")).unwrap();
        let none = |_: &str, _: &LyricsSet| None;
        assert!(reset_files(&audio, &file, "o", &LyricsSet::default(), none, || true).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
