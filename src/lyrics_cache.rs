//! The lyrics kept between runs, so a replay, a restart or a song with no lyrics doesn't ask
//! Better Lyrics again. One small gzip file per song in `lyrics_cache/`; the least recently
//! used go when the folder passes `CAP`. Anything unreadable is a miss, never an error.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Serialize};

use crate::lyrics::{Lyrics, LyricsSet};

/// Bumped when what an entry holds changes, so old entries read as misses (`Entry::current`).
const VERSION: u32 = 3;
/// Custom lyrics are the user's own data, not a disposable cache: they get their own
/// version, so bumping the cache's never touches them.
const CUSTOM_VERSION: u32 = 1;

/// The folder's size, past which the least recently used entries go.
const CAP: u64 = 50 * 1024 * 1024;

/// The folder is checked for size after this many writes, and when the app starts.
const SWEEP_EVERY: u32 = 25;

#[derive(Serialize, Deserialize)]
struct Entry {
    version: u32,
    /// When it was saved (unix seconds).
    saved: u64,
    video_id: String,
    netease: bool,
    /// No sources: Better Lyrics answered and nobody had lyrics.
    set: LyricsSet,
}

impl Entry {
    /// Version 1 is from before YouTube Music's own lyrics came with times, and version 2
    /// from before LRCLib's word-timed lyrics were a source: an entry of either can be
    /// missing lyrics a fresh look would find, and would hide them for the whole TTL.
    /// Only a song that shows no word-timed lyrics (`shown` says which lyrics do,
    /// a downloaded song's saved Musixmatch lyrics kept alongside the entry
    /// included) is looked up again for them, to spare the lyrics service. An entry
    /// that already holds LRCLib's word-timed lyrics (saved after they arrived,
    /// before the version moved) is kept whatever it shows.
    fn current(&self, shown: impl Fn(&str, &LyricsSet) -> Option<Lyrics>) -> bool {
        self.version == VERSION
            || (self.version == 1 || self.version == 2) && !self.set.missing_lrclib_word(shown(&self.video_id, &self.set).as_ref())
    }
}

#[derive(Serialize, Deserialize)]
struct CustomEntry {
    version: u32,
    video_id: String,
    set: LyricsSet,
}

pub struct DiskCache {
    dir: PathBuf,
    /// Persistent user-chosen or local-file lyrics; kept outside `dir` so `sweep` never evicts them.
    custom_dir: PathBuf,
    /// How long lyrics that were found, and "no lyrics", are believed (seconds).
    ttl_found: u64,
    ttl_none: u64,
    writes: AtomicU32,
}

/// Whether a result may be kept: only when every source answered (Better Lyrics too, which
/// isn't asked while its token is in backoff) and the song's length was known, without
/// which Better Lyrics only finds plain lyrics. Otherwise what came back is a stopgap
/// that would stay for days.
pub fn cacheable(all_ok: bool, duration: Option<u32>) -> bool {
    all_ok && duration.is_some_and(|d| d > 0)
}

impl DiskCache {
    pub fn new(dir: PathBuf, custom_dir: PathBuf, ttl_found: u64, ttl_none: u64) -> Self {
        Self { dir, custom_dir, ttl_found, ttl_none, writes: AtomicU32::new(0) }
    }

    /// Trim an oversized folder; run once at startup, off the UI thread.
    pub fn sweep_in_background(self: &std::sync::Arc<Self>) {
        let this = self.clone();
        std::thread::spawn(move || this.sweep(crate::unix_secs()));
    }

    fn safe_video_id(video_id: &str) -> bool {
        // A video id is letters, digits, `-` and `_`: anything else never names a file.
        !video_id.is_empty() && video_id.len() <= 32 && video_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }

    fn file(&self, video_id: &str, netease: bool) -> Option<PathBuf> {
        Self::safe_video_id(video_id).then(|| self.dir.join(format!("{video_id}-{}.json.gz", u8::from(netease))))
    }

    fn custom_file(&self, video_id: &str) -> Option<PathBuf> {
        Self::safe_video_id(video_id).then(|| self.custom_dir.join(format!("{video_id}.json.gz")))
    }

    /// Load user-saved custom lyrics for `video_id`, if any. Never expires, and a file that
    /// can't be read is left alone: it's the user's own lyrics, not a cache to throw away.
    pub fn load_custom(&self, video_id: &str) -> Option<LyricsSet> {
        let path = self.custom_file(video_id)?;
        let bytes = std::fs::read(&path).ok()?;
        match decode::<CustomEntry>(&bytes) {
            Some(e) if e.version == CUSTOM_VERSION && e.video_id == video_id => Some(e.set),
            _ => {
                log::warn!("lyrics custom: {video_id} unreadable or from another version, kept but not used");
                None
            }
        }
    }

    /// Whether `video_id` has saved custom lyrics on disk.
    pub fn has_custom(&self, video_id: &str) -> bool {
        self.custom_file(video_id).is_some_and(|p| p.is_file())
    }

    /// Atomically save user-chosen custom lyrics for `video_id` outside the TTL/LRU cache.
    pub fn save_custom(&self, video_id: &str, set: &LyricsSet) -> anyhow::Result<()> {
        let path = self.custom_file(video_id).ok_or_else(|| anyhow::anyhow!("invalid video id"))?;
        let entry = CustomEntry { version: CUSTOM_VERSION, video_id: video_id.to_owned(), set: set.clone() };
        let bytes = encode(&entry).ok_or_else(|| anyhow::anyhow!("failed to encode custom lyrics"))?;
        crate::cache::write_atomic(&path, &bytes)?;
        log::info!("lyrics custom: saved {video_id} ({} sources, {} bytes)", set.sources.len(), bytes.len());
        Ok(())
    }

    /// Remove any saved custom lyrics for `video_id`. None saved counts as removed.
    pub fn clear_custom(&self, video_id: &str) -> std::io::Result<()> {
        let Some(path) = self.custom_file(video_id) else { return Ok(()) };
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// The kept lyrics (`Some(empty)` for a kept "no lyrics"), unless there are none, they've
    /// expired or the file can't be read. The `bool` says the entry is from before LRCLib's
    /// word-timed lyrics were a source, kept only because a fresh look wouldn't change what
    /// shows: whoever keeps or saves them keeps that with them. `shown` says which
    /// lyrics show when an old entry is kept for the song, its saved Musixmatch
    /// lyrics included (`lyrics::shown_lyrics`). Blocking IO: call from
    /// `spawn_blocking`.
    pub fn load(&self, video_id: &str, netease: bool, now: u64, shown: impl Fn(&str, &LyricsSet) -> Option<Lyrics>) -> Option<(LyricsSet, bool)> {
        let path = self.file(video_id, netease)?;
        let bytes = std::fs::read(&path).ok()?;
        let entry = match decode::<Entry>(&bytes) {
            Some(e) if e.current(shown) && e.video_id == video_id && e.netease == netease => e,
            // A file of another version or that doesn't read is no use to anyone.
            _ => {
                log::debug!("lyrics cache: {video_id} unreadable or old, dropped");
                let _ = std::fs::remove_file(&path);
                return None;
            }
        };
        let ttl = if entry.set.sources.is_empty() { self.ttl_none } else { self.ttl_found };
        if now.saturating_sub(entry.saved) >= ttl {
            log::debug!("lyrics cache: {video_id} expired");
            let _ = std::fs::remove_file(&path);
            return None;
        }
        // Its modified time is when it was last used, which is what the sweep trims by.
        crate::cache::touch(&path);
        Some((entry.set, entry.version < VERSION))
    }

    /// Keep `set` (empty for "no lyrics"). Blocking IO: call from `spawn_blocking`.
    pub fn store(&self, video_id: &str, netease: bool, set: &LyricsSet, now: u64) {
        let Some(path) = self.file(video_id, netease) else { return };
        let entry = Entry { version: VERSION, saved: now, video_id: video_id.to_owned(), netease, set: set.clone() };
        let Some(bytes) = encode(&entry) else { return };
        // A download and a play can store one song at once.
        match crate::cache::write_atomic(&path, &bytes) {
            Ok(()) => log::info!("lyrics cache: wrote {video_id} ({} sources, {} bytes)", set.sources.len(), bytes.len()),
            Err(e) => log::warn!("lyrics cache: couldn't write {video_id}: {e}"),
        }
        if self.writes.fetch_add(1, Ordering::Relaxed) % SWEEP_EVERY == SWEEP_EVERY - 1 {
            self.sweep(now);
        }
    }

    /// Delete expired and unreadable entries, then the least recently used until the folder
    /// is within `CAP`.
    pub fn sweep(&self, now: u64) {
        self.sweep_to(now, CAP);
    }

    fn sweep_to(&self, now: u64, cap: u64) {
        let (evicted, total) = crate::cache::trim(&self.dir, ".json.gz", cap, |path, _| {
            std::fs::read(path).ok().and_then(|b| decode::<Entry>(&b)).is_none_or(|en| {
                let ttl = if en.set.sources.is_empty() { self.ttl_none } else { self.ttl_found };
                !en.current(|id, set| crate::lyrics::shown_lyrics(id, set, crate::downloads::saved_musixmatch(id).as_ref(), crate::downloads::chosen_source))
                    || now.saturating_sub(en.saved) >= ttl
            })
        });
        if evicted > 0 {
            log::info!("lyrics cache: evicted {evicted} least recently used entries, {total} bytes left");
        }
    }
}

fn encode<T: Serialize>(e: &T) -> Option<Vec<u8>> {
    let json = serde_json::to_vec(e).ok()?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&json).ok()?;
    gz.finish().ok()
}

fn decode<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Option<T> {
    let mut json = Vec::new();
    flate2::read::GzDecoder::new(bytes).read_to_end(&mut json).ok()?;
    serde_json::from_slice(&json).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Line, Lyrics, Provider, Sync, SyncKind};
    use std::time::SystemTime;

    const FOUND: u64 = 1000;
    const NONE: u64 = 100;

    fn cache(name: &str) -> DiskCache {
        let root = std::env::temp_dir().join(format!("ytm-rs-lyrics-cache-test-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        DiskCache::new(root.join("lyrics_cache"), root.join("lyrics_custom"), FOUND, NONE)
    }

    /// The lyrics that show, by the listener's choice as it stands.
    fn shown(video_id: &str, set: &LyricsSet) -> Option<Lyrics> {
        crate::downloads::chosen_source(video_id, set).and_then(|p| set.get(p).cloned())
    }

    fn set(text: &str) -> LyricsSet {
        let line = Line { start: 1000, dur: 2000, text: text.to_owned(), ..Default::default() };
        LyricsSet { sources: vec![Lyrics { lines: vec![line], sync: Sync::Line, provider: Provider::BLyricsSynced, language: None, songwriters: vec![], unison: None }], ..Default::default() }
    }

    fn text(s: &LyricsSet) -> &str {
        &s.sources[0].lines[0].text
    }

    #[test]
    fn stores_then_loads() {
        let c = cache("roundtrip");
        c.store("abc_DEF-123", false, &set("hello"), 10);
        let (got, old) = c.load("abc_DEF-123", false, 20, shown).unwrap();
        assert_eq!(text(&got), "hello");
        assert!(!old, "just stored, at the current version");
        // Another NetEase setting is another entry.
        assert!(c.load("abc_DEF-123", true, 20, shown).is_none());
        assert!(c.load("other", false, 20, shown).is_none());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn expired_entries_are_misses() {
        let c = cache("expired");
        c.store("found", false, &set("x"), 0);
        c.store("none", false, &LyricsSet::default(), 0);
        assert!(c.load("found", false, FOUND - 1, shown).is_some());
        assert!(c.load("none", false, NONE - 1, shown).is_some());
        assert!(c.load("found", false, FOUND, shown).is_none());
        assert!(c.load("none", false, NONE, shown).is_none());
        // They were deleted when met.
        assert!(!c.file("found", false).unwrap().exists());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn no_lyrics_is_served_within_its_ttl() {
        let c = cache("negative");
        c.store("none", false, &LyricsSet::default(), 0);
        let (got, _) = c.load("none", false, NONE - 1, shown).expect("a kept 'no lyrics'");
        assert!(got.sources.is_empty());
        // The longer wait is for lyrics that were found, not for these.
        assert!(c.load("none", false, NONE + 1, shown).is_none());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn corrupt_files_are_ignored() {
        let c = cache("corrupt");
        std::fs::create_dir_all(&c.dir).unwrap();
        std::fs::write(c.file("bad", false).unwrap(), b"not gzip at all").unwrap();
        assert!(c.load("bad", false, 0, shown).is_none());
        // Valid gzip around something that isn't an entry.
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(b"{\"version\":1}").unwrap();
        std::fs::write(c.file("bad2", false).unwrap(), gz.finish().unwrap()).unwrap();
        assert!(c.load("bad2", false, 0, shown).is_none());
        std::fs::write(c.file("empty", false).unwrap(), b"").unwrap();
        assert!(c.load("empty", false, 0, shown).is_none());
        // And it still stores over them.
        c.store("bad", false, &set("fine"), 0);
        assert!(c.load("bad", false, 1, shown).is_some());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn another_version_is_a_miss() {
        let c = cache("version");
        std::fs::create_dir_all(&c.dir).unwrap();
        let old = Entry { version: VERSION + 1, saved: 0, video_id: "v".to_owned(), netease: false, set: set("x") };
        std::fs::write(c.file("v", false).unwrap(), encode(&old).unwrap()).unwrap();
        assert!(c.load("v", false, 1, shown).is_none());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    /// Versions 1 and 2 are from before LRCLib's word-timed lyrics were a source (and 1
    /// from before YouTube Music's own lyrics came with times): a song showing only
    /// line-timed or plain lyrics may have word-timed ones a fresh look would find.
    #[test]
    fn old_versions_are_misses_for_a_song_that_shows_no_word_timed_lyrics() {
        let c = cache("old-versions");
        std::fs::create_dir_all(&c.dir).unwrap();
        let entry = |id: &str, version: u32, source: Provider| {
            let mut set = set("x");
            set.sources[0].provider = source;
            set.sources[0].sync = match source.sync() {
                SyncKind::Syllable | SyncKind::Word => Sync::Word,
                SyncKind::Line => Sync::Line,
                SyncKind::Unsynced => Sync::None,
            };
            Entry { version, saved: 0, video_id: id.to_owned(), netease: false, set }
        };
        let keep = |id: &str, version: u32, source: Provider| {
            std::fs::write(c.file(id, false).unwrap(), encode(&entry(id, version, source)).unwrap()).unwrap()
        };
        // Line-timed LRCLib lyrics from before its word-timed ones were read: looked up again.
        keep("lrclib-line", 2, Provider::LrclibSynced);
        assert!(c.load("lrclib-line", false, 1, shown).is_none());
        // Plain lyrics likewise, of either old version.
        keep("plain", 1, Provider::YoutubePlain);
        assert!(c.load("plain", false, 1, shown).is_none());
        // Already showing word-timed lyrics: kept, to spare the lyrics service, but
        // still old: saving them for a download mustn't mark them freshly looked up.
        keep("rich", 2, Provider::BLyricsRich);
        let (got, old) = c.load("rich", false, 1, shown).unwrap();
        assert!(!got.sources.is_empty() && old);
        // The sweep goes by the same.
        keep("lrclib-line", 2, Provider::LrclibSynced);
        c.sweep_to(1, u64::MAX);
        assert!(c.file("rich", false).unwrap().exists() && !c.file("lrclib-line", false).unwrap().exists());
        // Word-timed lyrics the listener puts after line-timed ones aren't what shows.
        let mut line = set("x").sources.remove(0);
        line.provider = Provider::LrclibSynced;
        assert!(!entry("both", 2, Provider::BLyricsRich).current(|_, _| Some(line.clone())));
        // An entry already holding LRCLib's word-timed lyrics is kept whatever it shows.
        let mut set = set("x");
        set.sources[0].provider = Provider::LrclibSynced;
        let mut word = set.sources[0].clone();
        word.provider = Provider::LrclibWord;
        word.sync = Sync::Word;
        set.sources.push(word);
        let held = Entry { version: 2, saved: 0, video_id: "held".to_owned(), netease: false, set };
        assert!(held.current(|_, _| Some(line.clone())));
        // A downloaded song's saved Musixmatch lyrics are kept alongside an entry
        // when it's saved for the song, so they're what the entry is judged by: a
        // pick on line-timed ones shows those over the entry's word-timed lyrics,
        // and the entry is looked up again for LRCLib's instead of skipping that
        // look every play. Word-timed ones, or unpicked line-timed ones behind the
        // word-timed lyrics, still spare it.
        let musixmatch = |sync| Lyrics {
            lines: vec![Line { start: 1000, dur: 2000, text: "kept".to_owned(), ..Default::default() }],
            sync,
            provider: Provider::MusixmatchSaved,
            language: None,
            songwriters: vec![],
            unison: None,
        };
        let order: Vec<_> = Provider::ALL.iter().map(|p| (*p, true)).collect();
        let pins = std::collections::HashMap::from([("rich".to_owned(), Provider::MusixmatchSaved)]);
        let shown = |saved: &Lyrics, pins: &std::collections::HashMap<String, Provider>| {
            let (order, pins, saved) = (order.clone(), pins.clone(), saved.clone());
            move |id: &str, set: &LyricsSet| crate::lyrics::shown_lyrics(id, set, Some(&saved), |id, kept| crate::lyrics::choose(&order, &pins, id, kept))
        };
        keep("rich", 2, Provider::BLyricsRich);
        assert!(c.load("rich", false, 1, shown(&musixmatch(Sync::Line), &std::collections::HashMap::new())).is_some_and(|(_, old)| old));
        assert!(c.load("rich", false, 1, shown(&musixmatch(Sync::Word), &pins)).is_some());
        assert!(c.load("rich", false, 1, shown(&musixmatch(Sync::Line), &pins)).is_none());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn only_a_complete_answer_is_kept() {
        assert!(cacheable(true, Some(200)));
        // A source that failed, or a song without a length, is no answer to keep.
        assert!(!cacheable(false, Some(200)));
        assert!(!cacheable(true, None));
        assert!(!cacheable(true, Some(0)));
    }

    #[test]
    fn unsafe_ids_name_no_file() {
        let c = cache("ids");
        assert!(c.file("../x", false).is_none());
        assert!(c.file("", false).is_none());
        assert!(c.file("a/b", false).is_none());
        c.store("../escape", false, &set("x"), 0);
        assert!(!c.dir.exists());
    }

    #[test]
    fn eviction_keeps_the_folder_under_the_cap_oldest_first() {
        let c = cache("evict");
        for (i, id) in ["oldest", "middle", "newest"].into_iter().enumerate() {
            c.store(id, false, &set(&"x".repeat(2000 + i)), 0);
            // Used one a minute apart, in this order.
            let f = std::fs::File::options().write(true).open(c.file(id, false).unwrap()).unwrap();
            f.set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 + 60 * i as u64)).unwrap();
        }
        let size = |id: &str| std::fs::metadata(c.file(id, false).unwrap()).unwrap().len();
        let (middle, newest) = (size("middle"), size("newest"));
        // Room for two: the oldest goes.
        c.sweep_to(1, middle + newest);
        assert!(!c.file("oldest", false).unwrap().exists());
        assert!(c.file("middle", false).unwrap().exists() && c.file("newest", false).unwrap().exists());
        // Room for one: the next oldest goes, and the total fits.
        c.sweep_to(1, newest);
        assert!(!c.file("middle", false).unwrap().exists());
        assert!(c.file("newest", false).unwrap().exists());
        assert!(std::fs::read_dir(&c.dir).unwrap().flatten().map(|e| e.metadata().unwrap().len()).sum::<u64>() <= newest);
        // Expired ones go whatever the cap.
        c.sweep_to(FOUND + 1, u64::MAX);
        assert!(!c.file("newest", false).unwrap().exists());
        let _ = std::fs::remove_dir_all(c.dir.parent().unwrap());
    }

    #[test]
    fn custom_lyrics_save_load_has_and_clear() {
        let c = cache("custom-roundtrip");
        assert!(!c.has_custom("track_1"));
        assert!(c.load_custom("track_1").is_none());

        c.save_custom("track_1", &set("custom line")).unwrap();
        assert!(c.has_custom("track_1"));
        assert_eq!(text(&c.load_custom("track_1").unwrap()), "custom line");

        // Unsafe ids are rejected.
        assert!(c.save_custom("../escape", &set("bad")).is_err());
        assert!(!c.has_custom("../escape"));

        c.clear_custom("track_1").unwrap();
        assert!(!c.has_custom("track_1"));
        // Clearing again (nothing saved) is not an error.
        c.clear_custom("track_1").unwrap();
        assert!(c.load_custom("track_1").is_none());
        let _ = std::fs::remove_dir_all(c.dir.parent().unwrap());
    }

    #[test]
    fn sweep_does_not_delete_custom_lyrics() {
        let c = cache("custom-survives-sweep");
        c.store("cached", false, &set("auto"), 0);
        c.save_custom("cached", &set("user chosen")).unwrap();

        // Sweep with zero cap and far-future timestamp wipes the TTL/LRU cache...
        c.sweep_to(FOUND + 10_000, 0);
        assert!(c.load("cached", false, FOUND + 10_000, shown).is_none());
        assert!(!c.file("cached", false).unwrap().exists());

        // ...while custom lyrics remain intact.
        assert!(c.has_custom("cached"));
        assert_eq!(text(&c.load_custom("cached").unwrap()), "user chosen");
        let _ = std::fs::remove_dir_all(c.dir.parent().unwrap());
    }

    #[test]
    fn a_custom_entry_of_another_version_is_kept_not_read() {
        let c = cache("custom-other-version");
        let path = c.custom_file("song1").unwrap();
        std::fs::create_dir_all(&c.custom_dir).unwrap();
        let newer = CustomEntry { version: CUSTOM_VERSION + 1, video_id: "song1".to_owned(), set: set("from the future") };
        std::fs::write(&path, encode(&newer).unwrap()).unwrap();

        // Not read as if it were this version's...
        assert!(c.load_custom("song1").is_none());
        // ...but still the user's, so it stays on disk.
        assert!(path.is_file());
        let _ = std::fs::remove_dir_all(c.dir.parent().unwrap());
    }
}
