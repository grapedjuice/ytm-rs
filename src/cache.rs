//! What Settings › Storage clears: what the app fetched and keeps only to be quicker, all
//! of which it fetches again when needed. Sign-in, settings, downloads (and their lyrics),
//! the helpers playback runs on, and logs stay. Also how the caches in it write and trim.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// Folders in the data folder that are only a cache.
const DIRS: &[&str] = &[
    // Covers and thumbnails, kept so the next launch shows them at once.
    "thumbs",
    // Romanized and translated lyrics.
    "translations",
    // Lyrics fetched for songs, kept so a replay or restart doesn't ask again.
    "lyrics_cache",
    // The browser profile the lyrics check runs in (its token, `lyrics_jwt`, stays).
    "webview-lyrics",
    // Downloaded updates: an installer, an unpacked build, the last install's log.
    "updates",
    // Error reports from versions up to 0.2.11.
    "rustypipe_reports",
];

/// The folder of downloaded updates, left alone while one downloads or waits to install.
const UPDATES: &str = "updates";

/// Bytes the cache takes up, and how much of it is the songs kept on disk. Both are read
/// from one snapshot of the folder setting, so they describe the same place. When the
/// kept songs moved to another place, the ones left in the data folder's own
/// `aeri_audio_cache` still take room, so they count too.
fn measure(data_dir: &Path) -> std::io::Result<(u64, u64)> {
    let (active, old) = crate::audio_cache::folders(data_dir);
    let mut audio = crate::audio_cache::checked_size(&active)?;
    if let Some(old) = old {
        audio += crate::audio_cache::checked_size(&old)?;
    }
    let rest: u64 = DIRS.iter().map(|d| dir_size(&data_dir.join(d))).sum();
    Ok((rest + audio, audio))
}

/// Bytes the cache takes up. When the kept songs moved to another place, the ones left in
/// the data folder's own `aeri_audio_cache` still take room, so they count too.
#[cfg(test)]
pub fn size(data_dir: &Path) -> u64 {
    measure(data_dir).map_or(0, |(size, _)| size)
}

/// Delete the cache, keeping downloaded updates when `keep_updates`. Files in use (the
/// lyrics check's window, if it's open) are skipped. Returns the bytes freed.
pub fn clear(data_dir: &Path, keep_updates: bool) -> u64 {
    // Songs finishing now aren't written back after it.
    crate::audio_cache::bump_epoch(data_dir);
    let mut freed: u64 = DIRS.iter().filter(|d| !(keep_updates && **d == UPDATES)).map(|d| clear_dir(&data_dir.join(d))).sum();
    freed += crate::audio_cache::clear_all(data_dir);
    freed
}

pub fn dir_size(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// `path` as the filesystem resolves it, with the part that doesn't exist yet kept on the
/// end when the folder it would be made in can be resolved. Falls back to the path as given.
fn resolved(path: &Path) -> std::path::PathBuf {
    if let Ok(p) = std::fs::canonicalize(path) {
        return p;
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_or_else(|_| path.to_path_buf(), |cwd| cwd.join(path))
    };
    let mut tail = Vec::new();
    let mut cur = absolute.as_path();
    while let Some(name) = cur.file_name() {
        tail.push(name.to_os_string());
        let Some(parent) = cur.parent() else { break };
        if let Ok(mut base) = std::fs::canonicalize(parent) {
            for part in tail.iter().rev() {
                base.push(part);
            }
            return base;
        }
        cur = parent;
    }
    absolute
}

/// Whether `path` is a folder Clear cache empties (one of `DIRS` in the data folder), or
/// lies inside one. A chosen cache there would have unrelated files cleared with it.
pub fn is_cleared_folder(data_dir: &Path, path: &Path) -> bool {
    let path = resolved(path);
    DIRS.iter().any(|d| {
        let folder = resolved(&data_dir.join(d));
        path == folder || path.starts_with(&folder)
    })
}

/// Everything in `dir`, but `dir` itself stays: what's running writes into it.
fn clear_dir(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let mut freed = 0;
    for e in rd.flatten() {
        let path = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => {
                freed += clear_dir(&path);
                let _ = std::fs::remove_dir(&path);
            }
            Ok(_) => {
                let len = e.metadata().map_or(0, |m| m.len());
                if std::fs::remove_file(&path).is_ok() {
                    freed += len;
                }
            }
            Err(_) => {}
        }
    }
    freed
}

/// A spare older than this is a leftover of a write that never finished (a crash); younger,
/// it may be another task's write still under way.
const STALE_TMP_AGE: Duration = Duration::from_secs(5 * 60);

/// Write `bytes` to `path` whole: beside it first, then moved in, so a crash leaves no half
/// a file. The spare is named for this write alone, since two tasks can write one file at once.
/// If the write or the move fails, the spare goes.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.{}.tmp", std::process::id(), WRITES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Mark `path` as just used: its modified time is what `trim` evicts by.
pub fn touch(path: &Path) {
    if let Ok(f) = std::fs::File::options().write(true).open(path) {
        let _ = f.set_modified(SystemTime::now());
    }
}

/// Keep a cache folder in bounds: leftovers of unfinished writes go (once older than
/// `STALE_TMP_AGE`, so a write under way is left alone), then entries (files
/// ending in `ext`) that `stale` says are no use, then the least recently used until the
/// entries take at most `cap` bytes. `owns` says whether a file belongs to this cache;
/// anything else in the folder is left alone. Returns how many were evicted for room, and
/// the bytes left.
pub fn trim(dir: &Path, ext: &str, cap: u64, owns: impl Fn(&std::ffi::OsStr) -> bool, stale: impl Fn(&Path, &std::fs::Metadata) -> bool) -> (usize, u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, 0) };
    let mut kept = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let name = e.file_name();
        if !owns(&name) {
            continue;
        }
        let name = name.to_string_lossy();
        if !name.ends_with(ext) {
            let old = meta.modified().ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age > STALE_TMP_AGE);
            if name.ends_with(".tmp") && old {
                let _ = std::fs::remove_file(&path);
            }
            continue;
        }
        if stale(&path, &meta) {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        kept.push((meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), meta.len(), path));
    }
    let mut total: u64 = kept.iter().map(|k| k.1).sum();
    let mut evicted = 0;
    if total > cap {
        kept.sort_by_key(|k| k.0);
        for (_, len, path) in kept {
            if total <= cap {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= len;
                evicted += 1;
            }
        }
    }
    (evicted, total)
}

/// The cache's size as Settings shows it, measured and cleared off the UI thread.
#[derive(Default)]
pub struct Storage {
    inner: Arc<Mutex<Inner>>,
    /// When it was last measured (app time, s).
    measured: Option<f64>,
}

#[derive(Default)]
struct Inner {
    size: Option<u64>,
    /// Of which the songs kept on disk.
    audio: Option<u64>,
    clearing: bool,
    /// What the last clear freed, until it's said.
    freed: Option<u64>,
    /// Bumped when the folder changes, so measurements of the previous place are dropped.
    generation: u64,
}

impl Inner {
    /// Publish a measurement, unless the folder changed since it began. Returns whether it
    /// was taken.
    fn publish(&mut self, generation: u64, measured: (u64, u64)) -> bool {
        if self.generation != generation {
            return false;
        }
        (self.size, self.audio) = (Some(measured.0), Some(measured.1));
        true
    }
}

/// Measured again this often while Settings shows it: covers keep coming in.
const REMEASURE: f64 = 10.0;

impl Storage {
    /// The size, `None` until it's measured.
    pub fn size(&mut self, ctx: &egui::Context, data_dir: &Path, now: f64) -> Option<u64> {
        let stale = self.measured.is_none_or(|at| now - at > REMEASURE);
        if stale && !self.clearing() {
            self.measured = Some(now);
            let (inner, dir, ctx) = (self.inner.clone(), data_dir.to_owned(), ctx.clone());
            let generation = self.inner.lock().unwrap().generation;
            std::thread::spawn(move || {
                let measured = measure(&dir);
                let mut g = inner.lock().unwrap();
                // An unreadable folder keeps the last size measured, not zero.
                if let Ok(measured) = measured {
                    g.publish(generation, measured);
                }
                drop(g);
                ctx.request_repaint();
            });
        }
        self.inner.lock().unwrap().size
    }

    /// The size last measured, without measuring again.
    pub fn known(&self) -> Option<u64> {
        self.inner.lock().unwrap().size
    }

    /// What the songs kept on disk take, of the size; measured with it.
    pub fn audio_size(&self) -> Option<u64> {
        self.inner.lock().unwrap().audio
    }

    pub fn clearing(&self) -> bool {
        self.inner.lock().unwrap().clearing
    }

    /// Measure again now: the cache folder changed, so the last size is of another place.
    /// The old folder's sizes go, and a measurement still running for it is dropped when it
    /// finishes.
    pub fn remeasure(&mut self) {
        self.measured = None;
        let mut g = self.inner.lock().unwrap();
        g.generation = g.generation.wrapping_add(1);
        (g.size, g.audio) = (None, None);
    }

    pub fn clear(&mut self, ctx: &egui::Context, data_dir: &Path, keep_updates: bool) {
        let mut g = self.inner.lock().unwrap();
        if g.clearing {
            return;
        }
        g.clearing = true;
        // A measurement begun before the clear must not publish its pre-clear sizes after.
        g.generation = g.generation.wrapping_add(1);
        let generation = g.generation;
        drop(g);
        let (inner, dir, ctx) = (self.inner.clone(), data_dir.to_owned(), ctx.clone());
        std::thread::spawn(move || {
            let freed = clear(&dir, keep_updates);
            let measured = measure(&dir);
            match &measured {
                Ok((left, _)) => log::info!("storage: cleared the cache, {freed} bytes freed, {left} left"),
                Err(e) => log::info!("storage: cleared the cache, {freed} bytes freed; couldn't measure what's left: {e}"),
            }
            let mut g = inner.lock().unwrap();
            g.freed = Some(freed);
            g.clearing = false;
            let published = measured.ok().is_some_and(|measured| g.publish(generation, measured));
            if !published {
                (g.size, g.audio) = (None, None);
            }
            drop(g);
            ctx.request_repaint();
        });
    }

    /// What the last clear freed, once.
    pub fn take_freed(&self) -> Option<u64> {
        self.inner.lock().unwrap().freed.take()
    }
}

/// `bytes` for people, in the app's language: "0 MB", "12 MB", "1.4 GB" ("1,4 GB" in German).
pub fn size_text(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = bytes as f64 / MB;
    if mb >= 1024.0 {
        crate::tr!("settings-size-gb", size = crate::i18n::decimal(&format!("{:.1}", mb / 1024.0)))
    } else if bytes > 0 && mb < 1.0 {
        crate::tr!("settings-size-under-mb").to_owned()
    } else {
        crate::tr!("settings-size-mb", size = (mb.round() as u64).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes of a file that starts with the audio cache's tag, `len` bytes in all.
    fn tagged_bytes(len: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; len];
        bytes[..crate::audio_cache::TAG.len()].copy_from_slice(crate::audio_cache::TAG);
        bytes
    }

    #[test]
    fn clears_the_cache_and_keeps_the_rest() {
        let dir = std::env::temp_dir().join("ytm-rs-cache-test");
        let _ = std::fs::remove_dir_all(&dir);
        for (path, len) in [
            ("thumbs/a".to_owned(), 100),
            (format!("{}/song.cache", crate::audio_cache::DIR), 40),
            ("webview-lyrics/EBWebView/Default/Cookies".to_owned(), 50),
            ("updates/ytm-rs-setup.exe".to_owned(), 1000),
            ("lyrics/song.lrc".to_owned(), 7),
            ("webview/Cookies".to_owned(), 9),
            ("app.ron".to_owned(), 3),
            ("lyrics_jwt".to_owned(), 2),
        ] {
            let p = dir.join(&path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, vec![0u8; len]).unwrap();
        }
        // A kept song starts with the cache's tag.
        std::fs::write(dir.join(crate::audio_cache::DIR).join("song.cache"), tagged_bytes(40)).unwrap();
        assert_eq!(size(&dir), 1190);
        assert_eq!(clear(&dir, true), 190);
        assert!(dir.join("updates/ytm-rs-setup.exe").exists());
        assert!(dir.join("thumbs").is_dir() && !dir.join("thumbs/a").exists());
        assert!(!dir.join("webview-lyrics/EBWebView").exists());
        assert_eq!(clear(&dir, false), 1000);
        assert_eq!(size(&dir), 0);
        for kept in ["lyrics/song.lrc", "webview/Cookies", "app.ron", "lyrics_jwt"] {
            assert!(dir.join(kept).exists(), "{kept}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trim_leaves_a_write_under_way_and_clears_old_leftovers() {
        let dir = std::env::temp_dir().join("ytm-rs-cache-trim-tmp-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fresh = dir.join("a.1.0.tmp");
        let old = dir.join("b.1.1.tmp");
        std::fs::write(&fresh, b"x").unwrap();
        std::fs::write(&old, b"x").unwrap();
        let f = std::fs::File::options().write(true).open(&old).unwrap();
        f.set_modified(SystemTime::now() - STALE_TMP_AGE - Duration::from_secs(60)).unwrap();
        drop(f);
        trim(&dir, ".json", u64::MAX, |_| true, |_, _| false);
        assert!(fresh.exists(), "a write under way is kept");
        assert!(!old.exists(), "an old leftover goes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_write_leaves_no_spare() {
        let dir = std::env::temp_dir().join("ytm-rs-cache-write-fail-test");
        let _ = std::fs::remove_dir_all(&dir);
        // A folder (not empty) where the file should go: the move in fails.
        let path = dir.join("entry.json");
        std::fs::create_dir_all(path.join("inside")).unwrap();
        assert!(write_atomic(&path, b"data").is_err());
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["entry.json"], "only the folder is there, no spare");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn size_and_clear_follow_the_chosen_audio_cache_folder() {
        let data = std::env::temp_dir().join(format!("ytm-rs-cache-chosen-{}", std::process::id()));
        let place = data.join("custom");
        let chosen = place.join(crate::audio_cache::DIR);
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(data.join("thumbs")).unwrap();
        std::fs::write(data.join("thumbs/a"), vec![0u8; 100]).unwrap();
        // A song kept while the data folder's own aeri_audio_cache was in use.
        std::fs::create_dir_all(data.join(crate::audio_cache::DIR)).unwrap();
        std::fs::write(data.join(crate::audio_cache::DIR).join("old.cache"), tagged_bytes(30)).unwrap();
        crate::audio_cache::set_dir(&data, Some(&place)).unwrap();
        std::fs::write(chosen.join("song.cache"), tagged_bytes(40)).unwrap();
        std::fs::write(chosen.join("backup export.cache"), vec![0u8; 9]).unwrap();
        std::fs::write(place.join("keep.txt"), vec![0u8; 7]).unwrap();
        assert_eq!(measure(&data).unwrap(), (170, 70), "the old folder's cache still counts as songs");
        assert_eq!(size(&data), 170);
        assert_eq!(clear(&data, false), 170);
        assert!(place.join("keep.txt").exists());
        assert!(chosen.join("backup export.cache").exists(), "a file the cache couldn't have named stays");
        assert!(!chosen.join("song.cache").exists());
        assert!(!data.join(crate::audio_cache::DIR).join("old.cache").exists(), "Clear cache takes the old folder's songs too");
        assert_eq!(measure(&data).unwrap(), (0, 0), "the file the cache couldn't have named isn't cache");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_cache_folder_that_cant_be_read_isnt_measured_as_zero() {
        let data = std::env::temp_dir().join(format!("ytm-rs-cache-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        // A file where the audio cache folder belongs: trying to read it fails everywhere.
        std::fs::write(data.join(crate::audio_cache::DIR), b"not a folder").unwrap();
        assert!(measure(&data).is_err());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_measurement_of_the_previous_folder_is_dropped() {
        let mut s = Storage::default();
        {
            let mut g = s.inner.lock().unwrap();
            (g.size, g.audio) = (Some(100), Some(50));
        }
        let previous = s.inner.lock().unwrap().generation;
        s.remeasure();
        let mut g = s.inner.lock().unwrap();
        assert_eq!((g.size, g.audio), (None, None), "the old folder's sizes go at once");
        assert!(!g.publish(previous, (100, 50)), "a measurement from before the folder changed is rejected");
        assert_eq!((g.size, g.audio), (None, None));
        let current = g.generation;
        assert!(g.publish(current, (70, 20)));
        assert_eq!((g.size, g.audio), (Some(70), Some(20)));
    }

    #[test]
    fn clearing_starts_a_new_measurement_generation() {
        let data = std::env::temp_dir().join(format!("ytm-rs-cache-clear-gen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(data.join("thumbs")).unwrap();
        std::fs::write(data.join("thumbs/a"), vec![0u8; 20]).unwrap();
        let ctx = egui::Context::default();
        let mut s = Storage::default();
        let before = s.inner.lock().unwrap().generation;
        s.clear(&ctx, &data, false);
        assert_eq!(s.inner.lock().unwrap().generation, before + 1, "measurements started before the clear are dropped");
        for _ in 0..200 {
            if !s.clearing() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!s.clearing());
        assert_eq!((s.known(), s.audio_size()), (Some(0), Some(0)), "the clear's own measurement is published");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn sizes_read_plainly() {
        assert_eq!(size_text(0), "0 MB");
        assert_eq!(size_text(1000), "Less than 1 MB");
        assert_eq!(size_text(98 * 1024 * 1024 + 300_000), "98 MB");
        assert_eq!(size_text(1536 * 1024 * 1024), "1.5 GB");
    }
}
