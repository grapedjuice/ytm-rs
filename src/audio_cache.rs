//! Settings › Storage › Keep played songs on disk: songs streamed in full, kept as YouTube
//! sent them, so playing one again doesn't download it again. Off unless turned on.
//!
//! One file per song in the cache folder, `<video id>.cache`: a short tag, the length of
//! a JSON header, the header (what the audio is), then the audio. The folder is
//! `audio_cache/` in the data folder, or `aeri_audio_cache/` inside the folder Settings ›
//! Downloads › Storage chose for it.
//!
//! - Read after Downloads and before the network (`Backend::find_stream`). A song read is
//!   marked as used, which is what the trim goes by.
//! - Written only for a stream that came whole: one file (not HLS segments or a podcast's
//!   feed), every byte there, no error, not stopped, not the windowed kind kept only in
//!   part (over 40 MB), and with an audio file's first bytes.
//! - Kept to the size picked, the least recently played going first: at startup, when
//!   it's turned on or the size changes, and every `TRIM_EVERY` songs written.
//! - Turned off, nothing is written or read, and the songs kept stay until Clear cache
//!   (it's one of the cache's folders) or until it's turned on at a smaller size.
//! - A Clear cache bumps `EPOCH`: a write for a stream that began before it is dropped,
//!   so a song finishing as the cache is cleared doesn't put it back.
//! - Downloads come first: a song that's downloaded is never written, and its copy here
//!   goes when it's downloaded. Its Song info says it came from here, never Downloaded.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::model::Track;
use crate::quality::{Codec, Origin, StreamInfo};
use crate::stream::Shared;

/// The folder in the data folder, where songs have always been kept.
pub const DIR: &str = "audio_cache";
/// The folder kept inside a folder picked in Settings. Not `audio_cache`: a picked folder
/// may hold another app's folder by that name.
pub const PICKED_DIR: &str = "aeri_audio_cache";
/// The file in the data folder that names another cache folder, when one was chosen.
const SETTING: &str = "audio_cache_dir";
const EXT: &str = ".cache";
/// What the songs kept are called, by their ids: the audio files don't say.
const NAMES: &str = "tracks.json";
/// What a file starts with, and its version.
pub(crate) const TAG: &[u8; 8] = b"ytmac\x001\n";
/// The sizes it can be kept to, in GB.
pub const CAPS_GB: [u32; 4] = [1, 2, 5, 10];
pub const DEFAULT_GB: u32 = 2;
/// Trimmed again after this many songs written.
pub const TRIM_EVERY: usize = 10;
/// No header comes close.
const MAX_HEADER: usize = 64 * 1024;

/// A size picked, in bytes; one not offered is the default.
pub fn cap_bytes(gb: u32) -> u64 {
    let gb = if CAPS_GB.contains(&gb) { gb } else { DEFAULT_GB };
    u64::from(gb) << 30
}

/// What the audio in a file is.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
pub struct Header {
    pub video_id: String,
    /// "opus", "aac", "mp3", or "" when not known.
    pub codec: String,
    pub itag: Option<u32>,
    pub kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub duration_ms: u64,
    pub loudness_db: Option<f32>,
    /// The Premium stream (the signed-in web player's), not the one everyone gets.
    pub premium: bool,
    /// When it was written (Unix seconds).
    pub saved_at: u64,
}

fn codec_name(c: Codec) -> &'static str {
    match c {
        Codec::Opus => "opus",
        Codec::Aac => "aac",
        Codec::Mp3 => "mp3",
        // A source's file, which is never kept (`whole`).
        Codec::Flac | Codec::Alac | Codec::Wav | Codec::Unknown => "",
    }
}

/// Where the setting resolved, kept in memory: after the first read, drawing Settings or
/// looking a song up never touches the chosen folder (a sleeping or missing drive).
#[derive(Clone)]
struct Choice {
    /// The folder chosen in Settings, or the data folder when none was chosen.
    base: PathBuf,
    /// Whether `base` is another place than the data folder.
    custom: bool,
    /// When custom, the data folder's own `audio_cache`, where songs kept before the
    /// change may still be, unless the chosen `aeri_audio_cache` is that same folder (a link
    /// to it, say), which is then counted once and no old folder is returned.
    old: Option<PathBuf>,
}

impl Choice {
    /// Where the songs are kept: `audio_cache` in the data folder, or `aeri_audio_cache`
    /// inside the folder chosen in Settings.
    fn active(&self) -> PathBuf {
        self.base.join(if self.custom { PICKED_DIR } else { DIR })
    }
}

static CHOICES: RwLock<Option<HashMap<PathBuf, Choice>>> = RwLock::new(None);

fn default_choice(data_dir: &Path) -> Choice {
    Choice { base: data_dir.to_path_buf(), custom: false, old: None }
}

fn custom_choice(data_dir: &Path, base: PathBuf) -> Choice {
    let active = base.join(PICKED_DIR);
    let old = data_dir.join(DIR);
    let old = (!same_folder(&active, &old)).then_some(old);
    Choice { base, custom: true, old }
}

/// Read the setting from the data folder, like the rest of the settings that belong to
/// this computer. Only called the first time a data folder is asked about, and when the
/// choice changes.
fn read_choice(data_dir: &Path) -> Choice {
    if let Ok(raw) = std::fs::read_to_string(data_dir.join(SETTING)) {
        let picked = PathBuf::from(raw);
        if !picked.as_os_str().is_empty() && !same_folder(&picked, data_dir) {
            return custom_choice(data_dir, picked);
        }
    }
    default_choice(data_dir)
}

/// The choice for `data_dir`, from memory once known.
fn choice(data_dir: &Path) -> Choice {
    {
        let choices = CHOICES.read().unwrap_or_else(|e| e.into_inner());
        if let Some(choice) = choices.as_ref().and_then(|m| m.get(data_dir)) {
            return choice.clone();
        }
    }
    let loaded = read_choice(data_dir);
    let mut choices = CHOICES.write().unwrap_or_else(|e| e.into_inner());
    // A folder change may have resolved it while this read the setting from disk.
    choices.get_or_insert_with(HashMap::new).entry(data_dir.to_owned()).or_insert(loaded).clone()
}

fn remember_choice(data_dir: &Path, resolved: Choice) {
    CHOICES.write().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(data_dir.to_owned(), resolved);
}

/// The folder songs are kept in: `audio_cache` in the data folder, or `aeri_audio_cache`
/// inside the place Settings chose.
pub fn dir(data_dir: &Path) -> PathBuf {
    choice(data_dir).active()
}

/// The active cache folder and, when another place is chosen, the data folder's own
/// `audio_cache`, where songs kept before the change may still be. Both come from one
/// resolved choice.
pub fn folders(data_dir: &Path) -> (PathBuf, Option<PathBuf>) {
    let choice = choice(data_dir);
    let active = choice.active();
    (active, if choice.custom { choice.old } else { None })
}

/// Whether `a` and `b` name the same folder: as spelled, or by where they lead when both
/// can be reached (symlinks, case-insensitive names, Windows drive paths). A path on a
/// drive that isn't there is kept as configured.
fn same_folder(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Whether Settings chose another place for the kept songs.
pub fn custom(data_dir: &Path) -> bool {
    choice(data_dir).custom
}

/// Held while a folder is being read for a write or clear, and taken alone while Settings
/// changes it: a write under way finishes in the folder it began in, and one not yet
/// written lands in the folder that is active when it gets to write.
static FOLDER: RwLock<()> = RwLock::new(());

fn reading_folder() -> std::sync::RwLockReadGuard<'static, ()> {
    FOLDER.read().unwrap_or_else(|e| e.into_inner())
}

fn changing_folder() -> std::sync::RwLockWriteGuard<'static, ()> {
    FOLDER.write().unwrap_or_else(|e| e.into_inner())
}

/// Keep songs under `chosen` (in its own `aeri_audio_cache` folder), or in the data
/// folder's `audio_cache` when it's `None` (or the data folder itself). The cache folder is
/// created when missing.
/// Writes under way finish first. Songs kept in the folder left behind move to the new
/// one; if one can't be copied, moving stops there and the songs that didn't go stay in
/// the old folder. Blocking: run it off the UI thread (`pick_folder` and `reset_folder` do).
#[cfg(test)]
pub fn set_dir(data_dir: &Path, chosen: Option<&Path>) -> std::io::Result<()> {
    set_dir_with_cap(data_dir, chosen, None)
}

/// `set_dir`, trimming the new active folder to `cap` bytes when one is given. Blocking:
/// run it off the UI thread.
pub fn set_dir_with_cap(data_dir: &Path, chosen: Option<&Path>, cap: Option<u64>) -> std::io::Result<()> {
    let _folder = changing_folder();
    let old = choice(data_dir);
    let setting = data_dir.join(SETTING);
    let base = match chosen.filter(|base| !same_folder(base, data_dir)) {
        Some(base) => {
            let cache_folder = base.join(PICKED_DIR);
            if crate::cache::is_cleared_folder(data_dir, base) || crate::cache::is_cleared_folder(data_dir, &cache_folder) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "the chosen folder is one Clear cache empties, or lies inside one",
                ));
            }
            // The setting is a plain text file, so the path has to be one.
            let Some(text) = base.to_str() else {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "the chosen folder's path isn't valid UTF-8"));
            };
            std::fs::create_dir_all(&cache_folder)?;
            crate::cache::write_atomic(&setting, text.as_bytes())?;
            Some(base.to_path_buf())
        }
        None => {
            match std::fs::remove_file(&setting) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            None
        }
    };
    let new = match base {
        Some(base) => custom_choice(data_dir, base),
        None => default_choice(data_dir),
    };
    let (old_active, new_active) = (old.active(), new.active());
    let all_moved = same_folder(&old_active, &new_active) || move_cache(&old_active, &new_active);
    remember_choice(data_dir, new);
    if all_moved {
        if let Some(cap) = cap.filter(|&cap| cap > 0) {
            let (evicted, left) = crate::cache::trim(&new_active, EXT, cap, |name| own_in(&new_active, name), |_, _| false);
            log::info!("songs kept on disk: {evicted} trimmed to fit {cap} bytes after a folder change, {left} bytes kept");
        }
    } else {
        log::warn!(
            "audio cache: not every song could move from {}; the ones that didn't stay there and the new folder isn't trimmed",
            old_active.display()
        );
    }
    Ok(())
}

/// Move the songs kept in `from` into `to`, merging their names into `to`'s. Leftovers
/// of unfinished writes go; anything that isn't the cache's stays where it is. A song
/// `to` already has stays there, and its old copy goes. A song that can't be moved stops
/// the move and stays in `from` with the ones after it. Returns whether every song moved.
/// Blocking.
fn move_cache(from: &Path, to: &Path) -> bool {
    move_songs(from, to, move_file)
}

/// `move_cache`, with how a song is moved handed in so a test can fail one copy.
fn move_songs(from: &Path, to: &Path, mut move_song: impl FnMut(&Path, &Path) -> std::io::Result<()>) -> bool {
    let entries = match std::fs::read_dir(from) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
        Err(e) => {
            log::warn!("audio cache: couldn't read {} to move its songs: {e}", from.display());
            return false;
        }
    };
    if let Err(e) = std::fs::create_dir_all(to) {
        log::warn!("audio cache: couldn't make {}: {e}", to.display());
        return false;
    }
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    let mut all_moved = true;
    for entry in entries {
        let Ok(file_type) = entry.file_type() else { continue };
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(text) = name.to_str() else { continue };
        if text == NAMES || !own_in(from, &name) {
            continue;
        }
        let path = entry.path();
        if text.strip_suffix(EXT).is_some_and(valid_id) {
            let dest = to.join(&name);
            if dest.exists() {
                if tagged(&dest) {
                    let _ = std::fs::remove_file(&path);
                    continue;
                }
                log::warn!("audio cache: {} isn't a kept song; stopping and keeping {}", dest.display(), path.display());
                all_moved = false;
                break;
            }
            if let Err(e) = move_song(&path, &dest) {
                log::warn!("audio cache: couldn't move {} into {}: {e}; keeping it and stopping", path.display(), to.display());
                all_moved = false;
                break;
            }
        } else {
            // A spare of an unfinished write; the folder change waited for writes to end.
            let _ = std::fs::remove_file(&path);
        }
    }
    let names_moved = merge_names(from, to, all_moved);
    let all_moved = all_moved && names_moved;
    if all_moved {
        // Only when the old folder has nothing else in it.
        let _ = std::fs::remove_dir(from);
    }
    all_moved
}

/// Move `from` to `to`, which isn't there. Across drives the file is copied beside `to`
/// first and then moved in, so an unfinished copy never takes the song's name. Blocking.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    static MOVES: AtomicU64 = AtomicU64::new(0);
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let tmp = to.with_extension(format!("{}.{}.tmp", std::process::id(), MOVES.fetch_add(1, Ordering::Relaxed)));
    let copied = std::fs::copy(from, &tmp).and_then(|_| std::fs::rename(&tmp, to));
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    let _ = std::fs::remove_file(from);
    Ok(())
}

/// Carry the names kept in `from` over to `to`: the new folder's name for a song both
/// know stays, and only songs in `to` are listed. `from`'s list goes only when every song
/// moved and the merged list was written; otherwise it stays for the songs still there.
/// Returns whether the list was written and, when `all_moved`, `from`'s list removed.
/// Blocking.
fn merge_names(from: &Path, to: &Path, all_moved: bool) -> bool {
    let old_path = from.join(NAMES);
    if !old_path.exists() {
        return all_moved;
    }
    if !names_ok(&old_path) {
        return false;
    }
    let _naming = NAMING.lock().unwrap_or_else(|e| e.into_inner());
    let mut names = names_in(to);
    for (id, track) in names_in(from) {
        if kept_in(to, &id) {
            names.entry(id).or_insert(track);
        }
    }
    names.retain(|id, _| kept_in(to, id));
    let written = serde_json::to_vec(&names).map_err(std::io::Error::other).and_then(|json| crate::cache::write_atomic(&to.join(NAMES), &json));
    if let Err(e) = written {
        log::warn!("audio cache: couldn't merge kept song names into {}: {e}", to.display());
        return false;
    }
    if !all_moved {
        return false;
    }
    let _ = std::fs::remove_file(&old_path);
    true
}

/// Ask for a place for the cache folder (the system picker, on its own thread).
pub fn pick_folder(ctx: &egui::Context, data_dir: &Path, cap: Option<u64>) {
    let (ctx, data_dir) = (ctx.clone(), data_dir.to_owned());
    std::thread::spawn(move || {
        let current = choice(&data_dir).base;
        if let Some(picked) = crate::ui::picking(|| rfd::FileDialog::new().set_title(crate::tr!("settings-audio-cache-folder")).set_directory(&current).pick_folder()) {
            if let Err(e) = set_dir_with_cap(&data_dir, Some(&picked), cap) {
                log::warn!("audio cache: couldn't use {}: {e}", picked.display());
            }
            ctx.request_repaint();
        }
    });
}

/// Put the cache folder back in the data folder, on its own thread: waiting for writes
/// under way and moving the songs kept in the chosen folder must not hold up a frame.
pub fn reset_folder(ctx: &egui::Context, data_dir: &Path, cap: Option<u64>) {
    let (ctx, data_dir) = (ctx.clone(), data_dir.to_owned());
    std::thread::spawn(move || {
        if let Err(e) = set_dir_with_cap(&data_dir, None, cap) {
            log::warn!("audio cache: couldn't reset the folder: {e}");
        }
        ctx.request_repaint();
    });
}

/// Open the cache folder in the file manager, making it first when it isn't there yet.
pub fn open_folder(data_dir: &Path) {
    let dir = dir(data_dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::downloads::open_dir(&dir);
}

/// Whether `name` could be a file this cache writes: `tracks.json`, a kept song named for a
/// video id that's one, or the spare of an unfinished write (`<id>.<pid>.<n>.tmp` or
/// `tracks.<pid>.<n>.tmp`). A chosen folder may hold other things, which aren't the
/// cache's and must stay.
fn app_file(name: &std::ffi::OsStr) -> bool {
    let Some(name) = name.to_str() else { return false };
    if name == NAMES || name.strip_suffix(EXT).is_some_and(valid_id) {
        return true;
    }
    let Some(stem) = name.strip_suffix(".tmp") else { return false };
    let Some((stem, count)) = stem.rsplit_once('.') else { return false };
    let Some((base, pid)) = stem.rsplit_once('.') else { return false };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(count) && digits(pid) && (base == "tracks" || valid_id(base))
}

/// Whether `path` starts with the tag this cache writes at the start of a kept song. Only
/// the first bytes are read, not the whole song.
fn tagged(path: &Path) -> bool {
    use std::io::Read;
    let mut tag = [0u8; TAG.len()];
    std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut tag)).is_ok_and(|()| &tag == TAG)
}

/// Whether `name` in `dir` is a file this cache wrote: a song (or its spare) carrying the
/// `ytmac` tag, or a names list in this cache's format. Anything else in a chosen folder,
/// even one named like ours, isn't the cache's: it isn't counted, moved, trimmed or deleted.
fn own_in(dir: &Path, name: &std::ffi::OsStr) -> bool {
    if !app_file(name) {
        return false;
    }
    let Some(text) = name.to_str() else { return false };
    let path = dir.join(name);
    if text == NAMES || text.starts_with("tracks.") {
        names_ok(&path)
    } else {
        tagged(&path)
    }
}

/// Bytes the cache's own files take in `dir`, which is the cache folder itself. A folder
/// that isn't there yet has none; an unreadable one (an unmounted drive, say) is an error,
/// not zero.
pub fn checked_size(dir: &Path) -> std::io::Result<u64> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let mut bytes = 0;
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            // Gone while measuring: nothing to add, and nothing wrong with the folder.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        let name = entry.file_name();
        if !app_file(&name) {
            continue;
        }
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if !file_type.is_file() || !own_in(dir, &name) {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        bytes += meta.len();
    }
    Ok(bytes)
}

/// Bytes the cache's own files take in `dir`, which is the cache folder itself.
#[cfg(test)]
pub fn size_at(dir: &Path) -> u64 {
    checked_size(dir).unwrap_or(0)
}

/// Bytes the cache's own files take in its folder.
#[cfg(test)]
pub fn size(data_dir: &Path) -> u64 {
    size_at(&dir(data_dir))
}

/// Delete the songs kept in `dir`, their names and leftovers of unfinished writes. Only the
/// files this cache wrote go: songs need its `ytmac` tag and names need its format, so a
/// folder may hold other apps' files named like ours and they stay.
pub fn clear_at(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut freed = 0;
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let name = entry.file_name();
        if !own_in(dir, &name) {
            continue;
        }
        let path = entry.path();
        let len = entry.metadata().map_or(0, |m| m.len());
        if std::fs::remove_file(&path).is_ok() {
            freed += len;
        }
    }
    freed
}

/// Delete the kept songs in the active folder and, when another place is chosen, those in
/// the data folder's own `audio_cache`. Returns the bytes freed.
pub fn clear_all(data_dir: &Path) -> u64 {
    let _folder = reading_folder();
    let (active, old) = folders(data_dir);
    clear_at(&active) + old.as_deref().map_or(0, clear_at)
}

/// `video_id`'s file, for an id that's one: letters, digits, `-` and `_` only, so no name
/// reaches outside the folder.
fn path(data_dir: &Path, video_id: &str) -> Option<PathBuf> {
    file_in(&dir(data_dir), video_id)
}

/// Whether `video_id` can name a kept song.
fn valid_id(video_id: &str) -> bool {
    !video_id.is_empty() && video_id.len() <= 64 && video_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `video_id`'s file in `cache`, when the id is one.
fn file_in(cache: &Path, video_id: &str) -> Option<PathBuf> {
    valid_id(video_id).then(|| cache.join(format!("{video_id}{EXT}")))
}

/// Whether a copy of `video_id` is kept (readable or not: `open` says).
pub fn kept(data_dir: &Path, video_id: &str) -> bool {
    file_in(&dir(data_dir), video_id).is_some_and(|p| p.exists())
}

/// An audio file's first bytes: MP4 (`ftyp`), WebM (EBML) or Ogg.
pub fn audio_magic(data: &[u8]) -> bool {
    data.get(4..8) == Some(b"ftyp") || data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) || data.starts_with(b"OggS")
}

pub fn encode(header: &Header, audio: &[u8]) -> Vec<u8> {
    let json = serde_json::to_vec(header).unwrap_or_default();
    let mut out = Vec::with_capacity(TAG.len() + 4 + json.len() + audio.len());
    out.extend_from_slice(TAG);
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(audio);
    out
}

/// The header, and where the audio starts. `None` for a file that isn't one of these.
pub fn decode(data: &[u8]) -> Option<(Header, usize)> {
    let rest = data.strip_prefix(TAG.as_slice())?;
    let len = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    if len > MAX_HEADER {
        return None;
    }
    let header = serde_json::from_slice(rest.get(4..4 + len)?).ok()?;
    let start = TAG.len() + 4 + len;
    audio_magic(&data[start..]).then_some((header, start))
}

/// Held while `NAMES` is written, or two songs noted at once would lose one of them.
static NAMING: Mutex<()> = Mutex::new(());

fn read_names(path: &Path) -> Option<HashMap<String, Track>> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn names_in(cache: &Path) -> HashMap<String, Track> {
    read_names(&cache.join(NAMES)).unwrap_or_default()
}

/// Whether `path` is a names list of this cache (a map of kept songs), not another file.
fn names_ok(path: &Path) -> bool {
    read_names(path).is_some()
}

fn kept_in(cache: &Path, video_id: &str) -> bool {
    file_in(cache, video_id).is_some_and(|p| p.is_file())
}

/// Notes what `track`, which plays, is called, for `tracks` to list it by once it's kept.
/// Names of songs that aren't any more go. The folder is read once, so a change of folder
/// can't mix one folder's names with another's. Blocking.
pub fn remember(data_dir: &Path, track: &Track) {
    let _folder = reading_folder();
    let cache = dir(data_dir);
    // One played from a bare link goes by its id until its name is in.
    let known = valid_id(&track.id) && !track.title.is_empty() && track.title != track.id;
    if !known {
        return;
    }
    let _naming = NAMING.lock().unwrap_or_else(|e| e.into_inner());
    let mut names = names_in(&cache);
    // (Its play count and place on an album's page are of the list it was played from.)
    let track = Track { plays: None, track_nr: None, ..track.clone() };
    if names.get(&track.id) == Some(&track) {
        return;
    }
    names.retain(|id, _| kept_in(&cache, id));
    names.insert(track.id.clone(), track);
    let written = serde_json::to_vec(&names).map_err(std::io::Error::other).and_then(|json| crate::cache::write_atomic(&cache.join(NAMES), &json));
    if let Err(e) = written {
        log::warn!("couldn't note what a kept song is called: {e}");
    }
}

/// The songs kept, the last played first. Only the folder and the names are read, none of
/// the audio. One kept before names were gets its from the listening history; without one
/// there either, it's left out until it plays again. Blocking.
pub fn tracks(data_dir: &Path) -> Vec<Track> {
    let cache = dir(data_dir);
    let Ok(files) = std::fs::read_dir(&cache) else { return Vec::new() };
    let mut songs: Vec<(std::time::SystemTime, String)> = files
        .flatten()
        .filter_map(|f| {
            let id = f.file_name().to_str()?.strip_suffix(EXT)?.to_owned();
            valid_id(&id).then_some(())?;
            // Playing one marks it (`open`), which is what the trim goes by too.
            Some((f.metadata().ok()?.modified().ok()?, id))
        })
        .collect();
    songs.sort_by(|a, b| b.cmp(a));
    let mut names = names_in(&cache);
    let nameless: Vec<&str> = songs.iter().map(|(_, id)| id.as_str()).filter(|id| !names.contains_key(*id)).collect();
    if !nameless.is_empty() {
        match crate::history::songs(data_dir, &nameless) {
            Ok(found) => names.extend(found.into_iter().map(|t| (t.id.clone(), t))),
            Err(e) => log::info!("no names from the listening history for kept songs: {e:#}"),
        }
    }
    let all = songs.len();
    let tracks: Vec<Track> = songs.into_iter().filter_map(|(_, id)| names.remove(&id)).collect();
    if tracks.len() < all {
        log::info!("{} kept songs have no name yet and aren't listed", all - tracks.len());
    }
    tracks
}

/// `video_id`'s audio, as a complete stream buffer, if it's kept. `want_premium`: the
/// Premium stream is what playing it would get now, so a copy of the other one isn't
/// taken (it stays, should Premium go).
pub fn open(data_dir: &Path, video_id: &str, want_premium: bool) -> Option<Arc<Shared>> {
    let path = path(data_dir, video_id)?;
    let mut data = std::fs::read(&path).ok()?;
    let Some((h, start)) = decode(&data) else {
        if tagged(&path) {
            log::warn!("{video_id}: the kept copy isn't readable; dropping it");
            let _ = std::fs::remove_file(&path);
        }
        return None;
    };
    if h.video_id != video_id {
        return None;
    }
    if want_premium && !h.premium {
        log::info!("{video_id}: kept copy is the standard stream, and Premium's is due; not using it");
        return None;
    }
    crate::cache::touch(&path);
    log::info!("{video_id}: playing the copy kept on disk");
    data.drain(..start);
    let info = StreamInfo {
        codec: Codec::from_ext(&h.codec),
        itag: h.itag,
        kbps: h.kbps,
        bit_depth: None,
        sample_rate: h.sample_rate,
        origin: Origin::Cached { premium: h.premium },
    };
    let shared = Shared::from_bytes(data, h.duration_ms, h.loudness_db);
    shared.set_info(info);
    Some(shared)
}

/// Why a finished stream isn't kept, for the log and tests.
#[derive(Debug, PartialEq, Eq)]
pub enum Skip {
    Failed,
    Stopped,
    Segments,
    Feed,
    /// A file of one of the user's own sources: theirs, not a copy of YouTube's stream.
    Source,
    /// Over 40 MB: kept in memory only in part while it plays.
    Windowed,
    Incomplete,
    WrongLength,
    NotAudio,
    Downloaded,
    /// A Clear cache came after the stream began.
    Cleared,
    /// Another write of this song is under way.
    Busy,
}

/// A finished stream's audio, whole, if it's worth keeping.
pub fn whole(shared: &Shared) -> Result<Vec<u8>, Skip> {
    if shared.error().is_some() {
        return Err(Skip::Failed);
    }
    if shared.cancelled() {
        return Err(Skip::Stopped);
    }
    if shared.segments.is_some() {
        return Err(Skip::Segments);
    }
    if shared.feed {
        return Err(Skip::Feed);
    }
    if shared.own {
        return Err(Skip::Source);
    }
    if shared.total > crate::stream::WINDOWED_FROM {
        return Err(Skip::Windowed);
    }
    let bytes = shared.bytes().ok_or(Skip::Incomplete)?;
    check(shared.total, &bytes)?;
    Ok(bytes)
}

/// Every byte there, and audio.
fn check(total: u64, bytes: &[u8]) -> Result<(), Skip> {
    if bytes.is_empty() || (total > 0 && bytes.len() as u64 != total) {
        return Err(Skip::WrongLength);
    }
    if !audio_magic(bytes) {
        return Err(Skip::NotAudio);
    }
    Ok(())
}

/// Clear caches so far, by data folder. Held while a file is written, so a clear waits
/// for a write under way (and then deletes its file) or the write sees it and doesn't happen.
/// `remove` holds it too: a download's removal and a write's last check go one at a time.
static EPOCHS: Mutex<Option<HashMap<PathBuf, u64>>> = Mutex::new(None);

fn epochs() -> std::sync::MutexGuard<'static, Option<HashMap<PathBuf, u64>>> {
    EPOCHS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The Clear cache count now: taken as a stream starts, and handed to `store`.
pub fn epoch(data_dir: &Path) -> u64 {
    epochs().as_ref().and_then(|m| m.get(data_dir).copied()).unwrap_or(0)
}

/// A Clear cache is starting: writes for streams begun before it are dropped.
pub fn bump_epoch(data_dir: &Path) {
    *epochs().get_or_insert_default().entry(data_dir.to_owned()).or_default() += 1;
}

/// Songs being written now.
static WRITING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Holds a song's place in `WRITING` while it's written.
struct Writing(String);

impl Writing {
    fn take(video_id: &str) -> Option<Self> {
        let mut w = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        w.get_or_insert_default().insert(video_id.to_owned()).then(|| Self(video_id.to_owned()))
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        if let Some(w) = WRITING.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            w.remove(&self.0);
        }
    }
}

/// Keep `shared`, `video_id`'s finished stream, if it's worth it. `epoch`: as the stream
/// began. `downloaded`: whether the song is downloaded now, asked again under the same lock
/// as `remove`, so a download landing meanwhile never leaves a kept copy beside its file.
/// Blocking: run it off the async threads.
pub fn store(data_dir: &Path, video_id: &str, shared: &Shared, epoch: u64, downloaded: impl Fn() -> bool) -> Result<(), Skip> {
    if downloaded() {
        return Err(Skip::Downloaded);
    }
    if !valid_id(video_id) {
        return Err(Skip::NotAudio);
    }
    let audio = whole(shared)?;
    let _writing = Writing::take(video_id).ok_or(Skip::Busy)?;
    let info = shared.info();
    let premium = info.is_some_and(|i| matches!(i.origin, Origin::Premium | Origin::Cached { premium: true }));
    let header = Header {
        video_id: video_id.to_owned(),
        codec: codec_name(info.map_or(if shared.opus { Codec::Opus } else { Codec::Aac }, |i| i.codec)).to_owned(),
        itag: info.and_then(|i| i.itag),
        kbps: info.and_then(|i| i.kbps).or_else(|| crate::quality::kbps(audio.len() as u64, shared.duration_ms, None)),
        sample_rate: info.and_then(|i| i.sample_rate),
        duration_ms: shared.duration_ms,
        loudness_db: shared.loudness_db,
        premium,
        saved_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
    };
    let file = encode(&header, &audio);
    // The folder is read under the lock: a change of folder waits for this write, and one
    // picked while the song was encoding sends it to the new folder.
    let _folder = reading_folder();
    let path = file_in(&dir(data_dir), video_id).ok_or(Skip::NotAudio)?;
    let now = epochs();
    if now.as_ref().and_then(|m| m.get(data_dir).copied()).unwrap_or(0) != epoch {
        return Err(Skip::Cleared);
    }
    if downloaded() {
        return Err(Skip::Downloaded);
    }
    if let Err(e) = crate::cache::write_atomic(&path, &file) {
        log::warn!("{video_id}: couldn't keep the stream on disk: {e}");
        return Err(Skip::NotAudio);
    }
    drop(now);
    log::info!("{video_id}: kept on disk ({} bytes)", audio.len());
    Ok(())
}

/// The kept copy of `video_id` goes (it's been downloaded).
pub fn remove(data_dir: &Path, video_id: &str) {
    // A write under way finishes first, or sees the download and doesn't happen.
    let _writes = epochs();
    if let Some(p) = path(data_dir, video_id)
        && tagged(&p)
        && std::fs::remove_file(&p).is_ok()
    {
        log::info!("{video_id}: downloaded; its kept copy is gone");
    }
}

/// Down to `cap` bytes, the least recently played first; leftovers of writes cut short go
/// too. Returns how many went for room, and the bytes left.
pub fn trim(data_dir: &Path, cap: u64) -> (usize, u64) {
    let _folder = reading_folder();
    let cache = dir(data_dir);
    crate::cache::trim(&cache, EXT, cap, |name| own_in(&cache, name), |_, _| false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::Shared;

    /// A test's own data folder.
    fn data_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ytm-rs-audio-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// An MP4's start, then `len` bytes in all.
    fn mp4(len: usize) -> Vec<u8> {
        let mut v = vec![0u8; len];
        v[4..8].copy_from_slice(b"ftyp");
        v
    }

    fn finished(data: Vec<u8>, origin: Origin) -> Arc<Shared> {
        let s = Shared::from_bytes(data, 180_000, Some(-3.5));
        s.set_info(StreamInfo::new(Codec::Aac, Some(140), Some(128), origin));
        s
    }

    #[test]
    fn a_file_reads_back_as_written() {
        let h = Header { video_id: "abc".into(), codec: "opus".into(), itag: Some(251), kbps: Some(130), sample_rate: Some(48_000), duration_ms: 1000, loudness_db: Some(-1.0), premium: true, saved_at: 5 };
        let audio = b"OggS and the rest".to_vec();
        let file = encode(&h, &audio);
        let (back, start) = decode(&file).unwrap();
        assert_eq!(back, h);
        assert_eq!(&file[start..], audio.as_slice());
        // Not one of these, or cut short: nothing.
        assert!(decode(b"OggS plain").is_none());
        assert!(decode(&file[..20]).is_none());
        // Not audio after the header.
        assert!(decode(&encode(&h, b"<html>")).is_none());
    }

    #[test]
    fn only_a_whole_single_file_stream_is_kept() {
        assert!(whole(&finished(mp4(1000), Origin::Stream)).is_ok());
        let webm = [vec![0x1a, 0x45, 0xdf, 0xa3], vec![0; 100]].concat();
        assert!(whole(&Shared::from_bytes(webm, 1000, None)).is_ok());

        // Failed (a 403 past its refreshes, say).
        let failed = finished(mp4(1000), Origin::Stream);
        failed.fail_for_test("HTTP 403", true, true);
        assert_eq!(whole(&failed), Err(Skip::Failed));
        // Stopped: skipped before it was all there.
        let stopped = finished(mp4(1000), Origin::Stream);
        stopped.cancel();
        assert_eq!(whole(&stopped), Err(Skip::Stopped));
        // Not all of it came.
        assert_eq!(whole(&Shared::new(300_000, 1000, None, true, false)), Err(Skip::Incomplete));
        // A prefetch's start only.
        assert_eq!(whole(&Shared::new(3_000_000, 1000, None, true, true)), Err(Skip::Incomplete));
        // HLS segments, and a podcast feed's file.
        assert_eq!(whole(&Shared::segmented(vec![0.0, 7.0], 14_000, None, false)), Err(Skip::Segments));
        assert_eq!(whole(&Shared::feed(1000, 1000, false)), Err(Skip::Feed));
        // A file of one of the user's own sources, even once it's all there.
        assert_eq!(whole(&Shared::source(1000, false, false)), Err(Skip::Source));
        // Over 40 MB: windowed while it plays.
        let big = finished(mp4(crate::stream::WINDOWED_FROM as usize + 1), Origin::Stream);
        assert_eq!(whole(&big), Err(Skip::Windowed));
        // Not audio: an error page, say.
        assert_eq!(whole(&Shared::from_bytes(b"<html>nope</html>".to_vec(), 1000, None)), Err(Skip::NotAudio));
        // Fewer bytes than the stream said.
        assert_eq!(check(2000, &mp4(1000)), Err(Skip::WrongLength));
        assert_eq!(check(0, &[]), Err(Skip::WrongLength));
        assert_eq!(check(1000, &mp4(1000)), Ok(()));
    }

    #[test]
    fn kept_and_played_back_with_what_it_is() {
        let d = data_dir("roundtrip");
        let s = finished(mp4(5000), Origin::Stream);
        assert_eq!(store(&d, "song1", &s, epoch(&d), || false), Ok(()));
        let back = open(&d, "song1", false).unwrap();
        assert_eq!(back.bytes().unwrap(), mp4(5000));
        assert_eq!(back.duration_ms, 180_000);
        assert_eq!(back.loudness_db, Some(-3.5));
        let info = back.info().unwrap();
        assert_eq!((info.codec, info.itag, info.kbps), (Codec::Aac, Some(140), Some(128)));
        // Never shown as a download.
        assert_eq!(info.origin, Origin::Cached { premium: false });
        assert!(open(&d, "other", false).is_none());
        // No name that reaches out of the folder.
        assert_eq!(store(&d, "../escape", &s, epoch(&d), || false), Err(Skip::NotAudio));
        assert!(open(&d, "../song1", false).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn premium_skips_a_standard_copy() {
        let d = data_dir("premium");
        store(&d, "std", &finished(mp4(1000), Origin::Stream), epoch(&d), || false).unwrap();
        store(&d, "prem", &finished(mp4(1000), Origin::Premium), epoch(&d), || false).unwrap();
        assert!(open(&d, "std", true).is_none(), "Premium's stream is due: the 128k copy isn't taken");
        assert!(dir(&d).join("std.cache").exists(), "but it stays, should Premium go");
        assert!(open(&d, "std", false).is_some());
        let prem = open(&d, "prem", true).unwrap();
        assert_eq!(prem.info().unwrap().origin, Origin::Cached { premium: true });
        assert!(open(&d, "prem", false).is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_downloaded_song_isnt_kept_and_its_copy_goes() {
        let d = data_dir("downloads");
        let s = finished(mp4(1000), Origin::Stream);
        assert_eq!(store(&d, "dl", &s, epoch(&d), || true), Err(Skip::Downloaded));
        assert!(!dir(&d).join("dl.cache").exists());
        store(&d, "dl", &s, epoch(&d), || false).unwrap();
        remove(&d, "dl");
        assert!(open(&d, "dl", false).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A download that lands while the stream is written: either the write sees it and
    /// stops, or its removal waits for the write and then takes the file. Never both kept.
    #[test]
    fn a_download_landing_mid_write_leaves_no_copy() {
        let d = data_dir("dl-race");
        let s = finished(mp4(1000), Origin::Stream);
        // Downloaded between the first look and the last: not written.
        let looks = std::sync::atomic::AtomicUsize::new(0);
        let late = || looks.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 0;
        assert_eq!(store(&d, "late-dl", &s, epoch(&d), late), Err(Skip::Downloaded));
        assert!(!dir(&d).join("late-dl.cache").exists());
        // The download's removal starts while the write is at its last check (the second
        // look, under the lock): it waits for the file, then takes it.
        let (looks, remover) = (std::sync::atomic::AtomicUsize::new(0), Mutex::new(None));
        let downloaded = || {
            if looks.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 1 {
                let d = d.clone();
                *remover.lock().unwrap() = Some(std::thread::spawn(move || remove(&d, "race")));
                // Room for an unsynchronized removal to run before the file is there.
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            false
        };
        assert_eq!(store(&d, "race", &s, epoch(&d), downloaded), Ok(()));
        remover.lock().unwrap().take().unwrap().join().unwrap();
        assert!(!dir(&d).join("race.cache").exists(), "the removal ran after the write");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_clear_cache_isnt_undone_by_a_write_under_way() {
        let d = data_dir("clear");
        let s = finished(mp4(1000), Origin::Stream);
        // The stream began, then the cache was cleared.
        let began = epoch(&d);
        let freed = crate::cache::clear(&d, false);
        assert_eq!(freed, 0);
        assert_eq!(store(&d, "late", &s, began, || false), Err(Skip::Cleared));
        assert!(!dir(&d).join("late.cache").exists());
        // A stream begun after it is kept.
        assert_eq!(store(&d, "late", &s, epoch(&d), || false), Ok(()));
        // And Clear cache takes it, counted in the cache's size.
        assert!(crate::cache::size(&d) > 1000);
        assert!(crate::cache::clear(&d, false) > 1000);
        assert!(open(&d, "late", false).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn one_write_of_a_song_at_a_time() {
        let d = data_dir("busy");
        let held = Writing::take("dup").unwrap();
        assert_eq!(store(&d, "dup", &finished(mp4(1000), Origin::Stream), epoch(&d), || false), Err(Skip::Busy));
        drop(held);
        assert_eq!(store(&d, "dup", &finished(mp4(1000), Origin::Stream), epoch(&d), || false), Ok(()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn trimmed_least_recently_played_first() {
        let d = data_dir("trim");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        for (i, id) in ["a", "b", "c"].iter().enumerate() {
            store(&d, id, &finished(mp4(10_000), Origin::Stream), epoch(&d), || false).unwrap();
            let f = std::fs::File::options().write(true).open(dir(&d).join(format!("{id}.cache"))).unwrap();
            f.set_modified(old + std::time::Duration::from_secs(i as u64 * 60)).unwrap();
        }
        // "a" is played again: it's the newest now.
        assert!(open(&d, "a", false).is_some());
        // A write cut short long ago leaves its spare behind.
        let spare = dir(&d).join("x.1.2.tmp");
        std::fs::write(&spare, tagged_bytes(12)).unwrap();
        std::fs::File::options().write(true).open(&spare).unwrap().set_modified(old).unwrap();
        let one = std::fs::metadata(dir(&d).join("a.cache")).unwrap().len();
        // The cap lowered to two songs' room: the oldest, "b", goes.
        let (evicted, left) = trim(&d, one * 2);
        assert_eq!((evicted, left), (1, one * 2));
        assert!(!dir(&d).join("b.cache").exists());
        assert!(dir(&d).join("a.cache").exists() && dir(&d).join("c.cache").exists());
        assert!(!dir(&d).join("x.1.2.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sizes_offered() {
        assert_eq!(cap_bytes(1), 1 << 30);
        assert_eq!(cap_bytes(10), 10 << 30);
        assert_eq!(cap_bytes(3), 2 << 30, "one not offered is the default");
    }

    #[test]
    fn an_unreadable_cache_folder_is_an_error_not_zero() {
        let d = data_dir("unreadable-size");
        let file = d.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(checked_size(&file).is_err(), "a folder that can't be read isn't empty");
        assert_eq!(checked_size(&d.join("missing")).unwrap(), 0, "a folder not there yet is empty");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn chosen_folder_holds_the_kept_songs_and_clear_leaves_other_files() {
        let d = data_dir("chosen-folder");
        let place = d.join("on-another-drive");
        let chosen = place.join(PICKED_DIR);
        assert_eq!(dir(&d), d.join(DIR));
        assert!(!custom(&d));
        set_dir(&d, Some(&place)).unwrap();
        // Read from the data folder, so the choice is still there after a restart.
        assert_eq!(dir(&d), chosen);
        assert!(custom(&d));
        let s = finished(mp4(5000), Origin::Stream);
        store(&d, "moved", &s, epoch(&d), || false).unwrap();
        assert!(chosen.join("moved.cache").exists());
        assert!(!d.join(DIR).join("moved.cache").exists());
        remember(&d, &song("moved", "Moved"));
        assert_eq!(tracks(&d), [song("moved", "Moved")]);
        assert!(open(&d, "moved", false).is_some());
        // Clear cache takes what's in the chosen folder, and leaves what's beside it.
        std::fs::write(place.join("notes.txt"), b"not ours").unwrap();
        assert!(crate::cache::clear(&d, false) > 5000);
        assert!(open(&d, "moved", false).is_none());
        assert!(place.join("notes.txt").exists());
        assert!(!chosen.join("tracks.json").exists());
        // The data folder comes back, also when it's picked explicitly.
        set_dir(&d, None).unwrap();
        assert_eq!(dir(&d), d.join(DIR));
        assert!(!custom(&d));
        set_dir(&d, Some(&place)).unwrap();
        set_dir(&d, Some(&d)).unwrap();
        assert_eq!(dir(&d), d.join(DIR));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn songs_in_the_old_folder_move_to_the_new_one() {
        let d = data_dir("old-folder");
        let place = d.join("chosen");
        let s = finished(mp4(1000), Origin::Stream);
        store(&d, "old", &s, epoch(&d), || false).unwrap();
        remember(&d, &song("old", "Old"));
        set_dir(&d, Some(&place)).unwrap();
        assert!(open(&d, "old", false).is_some(), "the song moved to the new folder");
        assert!(!d.join(DIR).join("old.cache").exists(), "nothing stayed in the old folder");
        assert_eq!(tracks(&d), [song("old", "Old")], "its name moved with it");
        store(&d, "new", &s, epoch(&d), || false).unwrap();
        set_dir(&d, None).unwrap();
        assert!(open(&d, "old", false).is_some(), "and back to the data folder");
        assert!(open(&d, "new", false).is_some());
        assert!(!place.join(PICKED_DIR).join("new.cache").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_default_folder_keeps_its_name_and_a_picked_one_uses_aeri_audio_cache() {
        let d = data_dir("folder-names");
        // Songs kept by earlier versions sit in the data folder's audio_cache.
        write_kept(&d.join("audio_cache"), "old", 1000);
        write_names(&d.join("audio_cache"), &[song("old", "Old")]);
        assert_eq!(dir(&d), d.join("audio_cache"));
        assert_eq!(tracks(&d), [song("old", "Old")], "songs kept before still show up");
        assert!(open(&d, "old", false).is_some());
        // A picked folder may hold another app's audio_cache: ours goes in aeri_audio_cache.
        let place = d.join("place");
        write_kept(&place.join("audio_cache"), "theirs", 1000);
        set_dir(&d, Some(&place)).unwrap();
        assert_eq!(dir(&d), place.join("aeri_audio_cache"));
        assert!(place.join("aeri_audio_cache").join("old.cache").exists(), "the song moved into the picked folder's own cache");
        assert!(place.join("audio_cache").join("theirs.cache").exists(), "the other audio_cache is left alone");
        assert!(!place.join("aeri_audio_cache").join("theirs.cache").exists());
        // Reset puts it back in the data folder's audio_cache.
        set_dir(&d, None).unwrap();
        assert_eq!(dir(&d), d.join("audio_cache"));
        assert!(open(&d, "old", false).is_some());
        assert_eq!(tracks(&d), [song("old", "Old")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_files_the_cache_could_write_are_counted_cleared_or_trimmed() {
        let d = data_dir("foreign-files");
        let place = d.join("place");
        set_dir(&d, Some(&place)).unwrap();
        let cache = place.join(PICKED_DIR);
        let names = serde_json::to_vec(&HashMap::<String, Track>::new()).unwrap();
        let files: Vec<(&str, Vec<u8>)> = vec![
            ("song.cache", tagged_bytes(16)),
            ("tracks.json", names.clone()),
            ("song.123.4.tmp", tagged_bytes(10)),
            ("tracks.123.4.tmp", names.clone()),
            // Named like ours, but written by another app: no tag, no names format.
            ("other-app.cache", vec![b'x'; 22]),
            ("other-app.123.4.tmp", vec![b'x'; 5]),
            ("backup export.cache", vec![0u8; 20]),
            ("notes.tmp", vec![0u8; 30]),
            ("playlist.cache.bak", vec![0u8; 40]),
            ("other.json", vec![0u8; 50]),
        ];
        for (name, bytes) in files {
            std::fs::write(cache.join(name), bytes).unwrap();
        }
        // Only our own files count: tagged songs and spares, and our names list.
        let ours = 16 + names.len() + 10 + names.len();
        assert_eq!(size(&d) as usize, ours);
        assert_eq!(crate::cache::size(&d) as usize, ours);
        // Trimming with no room evicts the kept song, leaving foreign files alone.
        assert_eq!(trim(&d, 0), (1, 0));
        assert!(!cache.join("song.cache").exists());
        let foreign = ["other-app.cache", "other-app.123.4.tmp", "backup export.cache", "notes.tmp", "playlist.cache.bak", "other.json"];
        for kept in foreign {
            assert!(cache.join(kept).exists(), "{kept} stays");
        }
        // Clearing takes the cache's own files, not the others in the chosen folder.
        assert_eq!(crate::cache::clear(&d, false) as usize, names.len() + 10 + names.len());
        for kept in foreign {
            assert!(cache.join(kept).exists(), "{kept} stays");
        }
        for gone in ["tracks.json", "song.123.4.tmp", "tracks.123.4.tmp"] {
            assert!(!cache.join(gone).exists(), "{gone} goes");
        }
        assert_eq!(crate::cache::size(&d), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn names_follow_their_songs_between_folders() {
        let d = data_dir("names-folders");
        let (a, b) = (d.join("a"), d.join("b"));
        let s = finished(mp4(1000), Origin::Stream);
        set_dir(&d, Some(&a)).unwrap();
        store(&d, "in-a", &s, epoch(&d), || false).unwrap();
        remember(&d, &song("in-a", "In A"));
        set_dir(&d, Some(&b)).unwrap();
        assert_eq!(tracks(&d), [song("in-a", "In A")], "the name went along to B");
        assert!(!a.join(PICKED_DIR).join("in-a.cache").exists());
        assert!(!names_in(&a.join(PICKED_DIR)).contains_key("in-a"));
        assert!(names_in(&b.join(PICKED_DIR)).contains_key("in-a"));
        store(&d, "in-b", &s, epoch(&d), || false).unwrap();
        remember(&d, &song("in-b", "In B"));
        set_dir(&d, None).unwrap();
        let mut listed = tracks(&d);
        listed.sort_by(|x, y| x.id.cmp(&y.id));
        assert_eq!(listed, [song("in-a", "In A"), song("in-b", "In B")]);
        // A song noted in the default folder moves along with the others and doesn't
        // leave its name behind in the default folder's list.
        store(&d, "in-default", &s, epoch(&d), || false).unwrap();
        remember(&d, &song("in-default", "In Default"));
        set_dir(&d, Some(&b)).unwrap();
        let mut listed = tracks(&d);
        listed.sort_by(|x, y| x.id.cmp(&y.id));
        assert_eq!(listed, [song("in-a", "In A"), song("in-b", "In B"), song("in-default", "In Default")]);
        assert!(!names_in(&d.join(DIR)).contains_key("in-default"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_chosen_folder_is_kept_in_memory() {
        let d = data_dir("memory-choice");
        let place = d.join("place");
        set_dir(&d, Some(&place)).unwrap();
        // Changing the setting file behind the cache's back doesn't send lookups to disk.
        std::fs::write(d.join(SETTING), d.join("elsewhere").to_string_lossy().as_bytes()).unwrap();
        assert_eq!(dir(&d), place.join(PICKED_DIR));
        assert!(custom(&d));
        // Choosing again through the API does update it.
        set_dir(&d, None).unwrap();
        assert_eq!(dir(&d), d.join(DIR));
        assert!(!custom(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn moving_merges_names_and_keeps_the_new_folders_copy_of_a_song() {
        let d = data_dir("merge-old");
        let place = d.join("already");
        let old_cache = d.join(DIR);
        let new_cache = place.join(PICKED_DIR);
        // The folder that will be chosen already has a song, and a newer copy of another.
        write_kept(&new_cache, "both", 2000);
        write_kept(&new_cache, "there", 1000);
        write_names(&new_cache, &[song("both", "Newer Both"), song("there", "There")]);
        // The active folder has its own copy of `both`, a song only it has, a stale spare
        // and a file that isn't the cache's.
        write_kept(&old_cache, "both", 1000);
        write_kept(&old_cache, "only-old", 1000);
        write_names(&old_cache, &[song("both", "Older Both"), song("only-old", "Only Old"), song("gone", "Gone")]);
        std::fs::write(old_cache.join("only-old.123.4.tmp"), tagged_bytes(12)).unwrap();
        std::fs::write(old_cache.join("notes.txt"), b"not ours").unwrap();
        set_dir(&d, Some(&place)).unwrap();
        assert_eq!(open(&d, "both", false).unwrap().bytes().unwrap().len(), 2000, "the destination's copy stayed");
        assert_eq!(open(&d, "only-old", false).unwrap().bytes().unwrap().len(), 1000);
        let names = names_in(&new_cache);
        assert_eq!(names.keys().cloned().collect::<HashSet<_>>(), HashSet::from(["both".to_owned(), "there".to_owned(), "only-old".to_owned()]));
        assert_eq!(names["both"].title, "Newer Both");
        assert_eq!(names["only-old"].title, "Only Old");
        assert!(!names.contains_key("gone"), "names of songs not kept in the new folder don't linger");
        assert!(!old_cache.join("only-old.123.4.tmp").exists());
        assert!(!old_cache.join(NAMES).exists());
        assert!(old_cache.join("notes.txt").exists(), "a file that isn't the cache's stays");
        assert!(old_cache.exists(), "the folder stays while it holds other files");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn songs_moved_to_the_new_folder_are_trimmed_to_the_cap() {
        let d = data_dir("move-trim");
        let place = d.join("place");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let s = finished(mp4(1000), Origin::Stream);
        for (i, id) in ["trim-a", "trim-b", "trim-c"].iter().enumerate() {
            store(&d, id, &s, epoch(&d), || false).unwrap();
            let f = std::fs::File::options().write(true).open(d.join(DIR).join(format!("{id}.cache"))).unwrap();
            f.set_modified(old + std::time::Duration::from_secs(i as u64 * 60)).unwrap();
        }
        let one = std::fs::metadata(d.join(DIR).join("trim-a.cache")).unwrap().len();
        set_dir_with_cap(&d, Some(&place), Some(one * 2)).unwrap();
        let cache = place.join(PICKED_DIR);
        assert!(cache.join("trim-b.cache").exists() && cache.join("trim-c.cache").exists(), "the newest two fit");
        assert!(!cache.join("trim-a.cache").exists(), "the least recently played one was trimmed in the new folder");
        assert!(!d.join(DIR).join("trim-a.cache").exists() && !d.join(DIR).join("trim-c.cache").exists(), "nothing left behind in the old folder");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_failed_copy_stops_the_move_and_keeps_the_songs_in_the_old_folder() {
        let d = data_dir("move-fails");
        let place = d.join("place");
        let old_cache = d.join(DIR);
        let new_cache = place.join(PICKED_DIR);
        for id in ["a-song", "b-song", "c-song"] {
            write_kept(&old_cache, id, 1000);
        }
        write_names(&old_cache, &[song("a-song", "A"), song("b-song", "B"), song("c-song", "C")]);
        let moved = move_songs(&old_cache, &new_cache, |from, to| {
            if to.file_name().is_some_and(|name| name == "b-song.cache") {
                Err(std::io::Error::other("the drive is full or gone"))
            } else {
                move_file(from, to)
            }
        });
        assert!(!moved, "the move didn't finish");
        assert!(new_cache.join("a-song.cache").exists(), "the song copied before the failure moved");
        assert!(!old_cache.join("a-song.cache").exists());
        assert!(old_cache.join("b-song.cache").exists(), "the song that couldn't be copied stays where it was");
        assert!(!new_cache.join("b-song.cache").exists());
        assert!(old_cache.join("c-song.cache").exists(), "the move stops instead of trying the next song");
        assert!(!new_cache.join("c-song.cache").exists());
        assert!(old_cache.join(NAMES).exists(), "the old names stay for the songs still there");
        assert_eq!(names_in(&new_cache).keys().cloned().collect::<HashSet<_>>(), HashSet::from(["a-song".to_owned()]));
        assert_eq!(names_in(&old_cache).len(), 3);
        assert!(old_cache.exists(), "the old folder stays");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn changing_folders_when_a_song_cant_be_moved_keeps_it_and_skips_the_trim() {
        let d = data_dir("move-fails-change");
        let place = d.join("place");
        let old_cache = d.join(DIR);
        let new_cache = place.join(PICKED_DIR);
        for id in ["a-song", "b-song", "c-song"] {
            write_kept(&old_cache, id, 1000);
        }
        write_names(&old_cache, &[song("a-song", "A"), song("b-song", "B"), song("c-song", "C")]);
        // Something that isn't a kept song already sits where b-song would go.
        std::fs::create_dir_all(new_cache.join("b-song.cache")).unwrap();
        set_dir_with_cap(&d, Some(&place), Some(1)).unwrap();
        assert_eq!(dir(&d), new_cache, "the chosen folder is still the new one");
        assert!(new_cache.join("a-song.cache").exists(), "the song that copied stays, and isn't trimmed while the move is unfinished");
        assert!(old_cache.join("b-song.cache").exists() && old_cache.join("c-song.cache").exists(), "the songs that didn't move stay in the old folder");
        assert!(!new_cache.join("c-song.cache").exists());
        assert!(old_cache.join(NAMES).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn another_apps_folder_and_untagged_songs_are_left_alone() {
        let d = data_dir("other-app");
        let place = d.join("place");
        // Another app keeps its own audio_cache in the chosen folder.
        let other = place.join("audio_cache");
        std::fs::create_dir_all(&other).unwrap();
        let foreign_song = other.join("foreign.cache");
        std::fs::write(&foreign_song, b"another app's audio cache").unwrap();
        set_dir(&d, Some(&place)).unwrap();
        assert_eq!(dir(&d), place.join(PICKED_DIR));
        let ours = place.join(PICKED_DIR);
        write_kept(&ours, "ours", 1000);
        // Even inside our folder, a song-shaped file without the ytmac tag isn't ours.
        let impostor = ours.join("theirs.cache");
        std::fs::write(&impostor, b"their bytes under our folder's name").unwrap();
        let size = std::fs::metadata(ours.join("ours.cache")).unwrap().len();
        assert_eq!(checked_size(&ours).unwrap(), size, "only the tagged song counts");
        assert_eq!(crate::cache::size(&d), size);
        assert_eq!(crate::cache::clear(&d, false), size);
        assert!(!ours.join("ours.cache").exists());
        assert!(impostor.exists(), "an untagged song-shaped file stays");
        assert!(foreign_song.exists(), "another app's folder isn't touched");
        // Trimming only evicts the tagged song, leaving untagged files alone.
        write_kept(&ours, "ours2", 1000);
        assert_eq!(trim(&d, 0), (1, 0));
        assert!(!ours.join("ours2.cache").exists());
        assert!(impostor.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn reset_moves_the_choice_off_the_calling_thread() {
        let d = data_dir("reset-thread");
        let place = d.join("place");
        let s = finished(mp4(1000), Origin::Stream);
        set_dir(&d, Some(&place)).unwrap();
        store(&d, "kept", &s, epoch(&d), || false).unwrap();
        remember(&d, &song("kept", "Kept"));
        let ctx = egui::Context::default();
        reset_folder(&ctx, &d, None);
        let mut reset = false;
        for _ in 0..500 {
            if !custom(&d) {
                reset = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(reset, "the reset ran on its own thread");
        assert_eq!(dir(&d), d.join(DIR));
        assert!(open(&d, "kept", false).is_some(), "the song moved back to the data folder");
        assert_eq!(tracks(&d), [song("kept", "Kept")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_data_folder_counts_as_the_same_place() {
        let d = data_dir("symlink-identity");
        let link = d.parent().unwrap().join(format!("ytm-rs-audio-cache-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&d, &link).unwrap();
        std::fs::create_dir_all(d.join(DIR)).unwrap();
        std::fs::write(d.join(DIR).join("old.cache"), tagged_bytes(12)).unwrap();
        // Picking the real folder while the app runs from a link is still the default.
        set_dir(&link, Some(&d)).unwrap();
        assert!(!custom(&link));
        assert_eq!(dir(&link), link.join(DIR));
        assert_eq!(crate::cache::size(&link), 12, "counted once, not twice");
        // A genuinely different folder is still a chosen place, and its old count is once.
        let other = d.join("other");
        set_dir(&link, Some(&other)).unwrap();
        assert!(custom(&link));
        assert_eq!(crate::cache::size(&link), 12);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_file(&link);
    }

    #[cfg(unix)]
    #[test]
    fn a_chosen_cache_that_links_to_the_old_one_counts_once() {
        let d = data_dir("linked-cache");
        let place = d.join("place");
        std::fs::create_dir_all(d.join(DIR)).unwrap();
        std::fs::write(d.join(DIR).join("song.cache"), tagged_bytes(10)).unwrap();
        std::fs::create_dir_all(&place).unwrap();
        std::os::unix::fs::symlink(d.join(DIR), place.join(PICKED_DIR)).unwrap();
        set_dir(&d, Some(&place)).unwrap();
        assert_eq!(crate::cache::size(&d), 10, "the same cache folder isn't counted twice");
        assert_eq!(crate::cache::clear(&d, false), 10);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_clear_cache_empties_isnt_taken_as_the_cache_place() {
        let d = data_dir("cleared-subfolder");
        let thumbs = d.join("thumbs");
        std::fs::create_dir_all(&thumbs).unwrap();
        std::fs::write(thumbs.join("notes.txt"), b"keep").unwrap();
        assert!(set_dir(&d, Some(&thumbs)).is_err(), "thumbs is emptied by Clear cache");
        assert!(set_dir(&d, Some(&thumbs.join("new"))).is_err(), "inside thumbs is no safer");
        assert!(!thumbs.join("new").exists() && !thumbs.join(PICKED_DIR).exists());
        assert!(!custom(&d));
        // A folder Clear cache doesn't reach is fine, inside the data folder or elsewhere.
        let inside = d.join("kept-songs");
        set_dir(&d, Some(&inside)).unwrap();
        assert_eq!(dir(&d), inside.join(PICKED_DIR));
        let outside = d.parent().unwrap().join(format!("ytm-rs-audio-cache-outside-{}", std::process::id()));
        set_dir(&d, Some(&outside)).unwrap();
        assert_eq!(dir(&d), outside.join(PICKED_DIR));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_cache_folder_linked_into_a_cleared_folder_is_refused() {
        let d = data_dir("linked-cleared");
        let thumbs = d.join("thumbs");
        std::fs::create_dir_all(&thumbs).unwrap();
        std::fs::write(thumbs.join("notes.txt"), b"keep").unwrap();
        let sneaky = d.join("sneaky");
        std::fs::create_dir_all(&sneaky).unwrap();
        std::os::unix::fs::symlink(&thumbs, sneaky.join(PICKED_DIR)).unwrap();
        assert!(set_dir(&d, Some(&sneaky)).is_err(), "its cache folder leads into thumbs");
        assert!(!custom(&d));
        assert!(thumbs.join("notes.txt").exists());
        // Linking to the default cache folder is still allowed.
        let link = d.join("links-to-default");
        std::fs::create_dir_all(&link).unwrap();
        std::fs::create_dir_all(d.join(DIR)).unwrap();
        std::os::unix::fs::symlink(d.join(DIR), link.join(PICKED_DIR)).unwrap();
        set_dir(&d, Some(&link)).unwrap();
        assert_eq!(dir(&d), link.join(PICKED_DIR));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_with_trailing_whitespace_is_kept_exactly() {
        let d = data_dir("trailing-newline");
        let place = d.join("songs\n");
        set_dir(&d, Some(&place)).unwrap();
        assert_eq!(dir(&d), place.join(PICKED_DIR));
        assert!(place.join(PICKED_DIR).is_dir(), "the folder that was chosen is the one used");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_isnt_text_is_refused_before_anything_is_created() {
        use std::os::unix::ffi::OsStringExt;
        let d = data_dir("non-utf8");
        let bad = d.join(std::ffi::OsString::from_vec(b"not-text\xff".to_vec()));
        assert!(set_dir(&d, Some(&bad)).is_err());
        assert!(!bad.join(PICKED_DIR).exists());
        assert!(!custom(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn song(id: &str, title: &str) -> Track {
        Track { id: id.into(), title: title.into(), ..Track::default() }
    }

    /// Bytes of a file that starts with the cache's `ytmac` tag, `len` bytes in all.
    fn tagged_bytes(len: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; len];
        bytes[..TAG.len()].copy_from_slice(TAG);
        bytes
    }

    /// A valid kept song put straight into a cache folder, `audio_len` bytes of audio.
    fn write_kept(cache: &Path, id: &str, audio_len: usize) {
        std::fs::create_dir_all(cache).unwrap();
        let header = Header { video_id: id.into(), codec: "aac".into(), itag: Some(140), kbps: Some(128), sample_rate: None, duration_ms: 180_000, loudness_db: None, premium: false, saved_at: 1 };
        std::fs::write(cache.join(format!("{id}{EXT}")), encode(&header, &mp4(audio_len))).unwrap();
    }

    /// A folder's `tracks.json`, written straight.
    fn write_names(cache: &Path, tracks: &[Track]) {
        std::fs::create_dir_all(cache).unwrap();
        let names: HashMap<String, Track> = tracks.iter().cloned().map(|t| (t.id.clone(), t)).collect();
        std::fs::write(cache.join(NAMES), serde_json::to_vec(&names).unwrap()).unwrap();
    }

    #[test]
    fn kept_songs_are_listed_by_name_the_last_played_first() {
        let d = data_dir("tracks");
        assert!(tracks(&d).is_empty());
        let at = |secs| std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        for (id, played) in [("older", 100), ("newer", 300), ("nameless", 200)] {
            std::fs::create_dir_all(dir(&d)).unwrap();
            let file = path(&d, id).unwrap();
            // Not even audio: only the folder is looked at.
            std::fs::write(&file, b"x").unwrap();
            std::fs::File::options().write(true).open(&file).unwrap().set_modified(at(played)).unwrap();
        }
        remember(&d, &Track { plays: Some(7), track_nr: Some(3), ..song("older", "Older") });
        // Noted as it starts to play, before it's kept.
        remember(&d, &song("coming", "Coming"));
        remember(&d, &song("newer", "Newer"));
        assert_eq!(tracks(&d), [song("newer", "Newer"), song("older", "Older")]);
        // One that never was kept (skipped) isn't noted for good.
        assert!(!names_in(&dir(&d)).contains_key("coming"));
        // Not ids: nothing outside the folder, and no song of a phone's, which has none.
        remember(&d, &song("", "Nothing"));
        remember(&d, &song("../x", "Outside"));
        remember(&d, &song("nameless", "nameless"));
        assert_eq!(names_in(&dir(&d)).len(), 2);
        // A trim leaves the names alone; once its file is gone, a song isn't listed.
        trim(&d, u64::MAX);
        std::fs::remove_file(path(&d, "newer").unwrap()).unwrap();
        assert_eq!(tracks(&d), [song("older", "Older")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn songs_kept_before_names_were_get_theirs_from_the_listening_history() {
        let d = data_dir("history-names");
        std::fs::create_dir_all(dir(&d)).unwrap();
        for id in ["heard", "never"] {
            std::fs::write(path(&d, id).unwrap(), b"x").unwrap();
        }
        let db = crate::history::open_for_tests(&d);
        db.execute_batch(
            "INSERT INTO songs (id, title, album_id, album, length_ms, art) VALUES ('heard', 'Heard', 'MPRE1', 'Album', 200000, 'https://i.ytimg.com/vi/a/w.jpg'), ('gone', 'Gone', NULL, NULL, NULL, NULL);
             INSERT INTO song_artists (song_id, pos, artist_id, name) VALUES ('heard', 1, NULL, 'Two'), ('heard', 0, 'UC1', 'One');",
        )
        .unwrap();
        let got = tracks(&d);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].id.as_str(), got[0].artist_line().as_str(), got[0].duration, got[0].thumbs.len()), ("heard", "One, Two", Some(200), 1));
        assert_eq!(got[0].album.as_ref().and_then(|a| a.id.as_deref()), Some("MPRE1"));
        drop(db);
        let _ = std::fs::remove_dir_all(&d);
    }
}
