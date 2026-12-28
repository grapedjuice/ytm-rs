//! Songs recognized by Shazam and matched on YouTube Music, kept locally on this computer
//! in `recognized-songs.json` so they can be revisited, played, or removed later.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::model::Track;

const FILE: &str = "recognized-songs.json";
/// Enough to keep months of discoveries without letting the JSON file grow without bound.
const MAX_ENTRIES: usize = 500;

/// One recognized song and when it was found (unix seconds).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub track: Track,
    pub at: u64,
}

/// Ordered newest first, deduplicated by `track.id`.
#[derive(Clone, Debug, Default)]
pub struct History {
    entries: Vec<Entry>,
    /// Mirrored for zero-allocation borrowing by list rendering, search, sort, and playback.
    tracks: Vec<Track>,
}

impl Serialize for History {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.entries.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for History {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut entries = Vec::<Entry>::deserialize(deserializer)?;
        let mut seen = std::collections::HashSet::new();
        entries.retain(|e| seen.insert(e.track.id.clone()));
        entries.truncate(MAX_ENTRIES);
        let tracks = entries.iter().map(|e| e.track.clone()).collect();
        Ok(Self { entries, tracks })
    }
}

impl PartialEq for History {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl History {
    pub fn load(dir: &Path) -> Self {
        std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Serialize and replace the file off the UI thread. A write started later always wins,
    /// including clearing the history and removing the file.
    pub fn store(&self, dir: &Path) {
        static STARTED: AtomicU64 = AtomicU64::new(0);
        static WRITTEN: Mutex<u64> = Mutex::new(0);
        let path = dir.join(FILE);
        let entries = self.entries.clone();
        let serial = STARTED.fetch_add(1, Ordering::Relaxed) + 1;
        std::thread::spawn(move || {
            let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
            if *written > serial {
                return;
            }
            *written = serial;
            save_entries(&path, &entries);
        });
    }

    /// Adds `track` at the front. If its id was already saved, it moves to the front with
    /// the new track metadata and timestamp.
    pub fn record(&mut self, track: Track, at: u64) {
        if let Some(i) = self.entries.iter().position(|e| e.track.id == track.id) {
            self.entries.remove(i);
            self.tracks.remove(i);
        }
        self.tracks.insert(0, track.clone());
        self.entries.insert(0, Entry { track, at });
        self.entries.truncate(MAX_ENTRIES);
        self.tracks.truncate(MAX_ENTRIES);
    }

    /// Removes every entry whose track id is in `ids`, returning how many were removed.
    pub fn remove(&mut self, ids: &[String]) -> usize {
        if ids.is_empty() {
            return 0;
        }
        let before = self.entries.len();
        self.entries.retain(|e| !ids.contains(&e.track.id));
        self.tracks.retain(|t| !ids.contains(&t.id));
        before - self.entries.len()
    }

    /// Removes every entry, returning whether there were any.
    pub fn clear(&mut self) -> bool {
        let had = !self.entries.is_empty();
        self.entries.clear();
        self.tracks.clear();
        had
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }
}

fn save_entries(path: &Path, entries: &[Entry]) {
    if entries.is_empty() {
        if let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("recognize: couldn't remove history file: {e}");
        }
        return;
    }
    if let Some(parent) = path.parent()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        log::warn!("recognize: couldn't create history directory: {e}");
        return;
    }
    let tmp = path.with_extension("json.tmp");
    let result = serde_json::to_vec(entries)
        .map_err(std::io::Error::other)
        .and_then(|bytes| std::fs::write(&tmp, bytes))
        .and_then(|()| std::fs::rename(&tmp, path));
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        log::warn!("recognize: couldn't save history: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, title: &str) -> Track {
        Track { id: id.into(), title: title.into(), ..Default::default() }
    }

    fn temp_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ytm-recognized-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn records_newest_first_and_deduplicates_by_id() {
        let mut h = History::default();
        h.record(track("a", "First"), 100);
        h.record(track("b", "Second"), 200);
        h.record(track("a", "First updated"), 300);

        let ids: Vec<&str> = h.entries().iter().map(|e| e.track.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "b"]);
        assert_eq!(h.entries()[0].track.title, "First updated");
        assert_eq!(h.entries()[0].at, 300);
        assert_eq!(h.tracks().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ids);
    }

    #[test]
    fn caps_at_max_entries() {
        let mut h = History::default();
        for i in 0..(MAX_ENTRIES + 10) {
            h.record(track(&format!("id-{i}"), &format!("Song {i}")), i as u64);
        }
        assert_eq!(h.entries().len(), MAX_ENTRIES);
        assert_eq!(h.tracks().len(), MAX_ENTRIES);
        assert_eq!(h.entries()[0].track.id, format!("id-{}", MAX_ENTRIES + 9));
        assert_eq!(h.entries().last().unwrap().track.id, "id-10");
    }

    #[test]
    fn removes_selected_ids_and_clears() {
        let mut h = History::default();
        h.record(track("a", "A"), 1);
        h.record(track("b", "B"), 2);
        h.record(track("c", "C"), 3);

        assert_eq!(h.remove(&["b".into(), "missing".into()]), 1);
        assert_eq!(h.tracks().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["c", "a"]);
        assert_eq!(h.entries().len(), 2);

        assert!(h.clear());
        assert!(h.entries().is_empty());
        assert!(h.tracks().is_empty());
        assert!(!h.clear());
    }

    #[test]
    fn round_trips_json_and_handles_missing_or_corrupt() {
        let dir = temp_dir();
        let path = dir.join(FILE);
        assert_eq!(History::load(&dir), History::default());

        let mut h = History::default();
        h.record(track("a", "A"), 10);
        h.record(track("b", "B"), 20);
        save_entries(&path, h.entries());
        assert_eq!(History::load(&dir), h);

        // Clearing removes the file rather than leaving an empty list on disk.
        save_entries(&path, &[]);
        assert!(!path.exists());

        std::fs::write(&path, b"{not json").unwrap();
        assert_eq!(History::load(&dir), History::default());

        // Duplicates in a hand-edited file are dropped on load.
        let dup = serde_json::json!([
            { "track": track("a", "Newer"), "at": 30 },
            { "track": track("a", "Older"), "at": 10 },
            { "track": track("b", "B"), "at": 20 }
        ]);
        std::fs::write(&path, serde_json::to_vec(&dup).unwrap()).unwrap();
        let loaded = History::load(&dir);
        assert_eq!(loaded.entries().len(), 2);
        assert_eq!(loaded.entries()[0].track.title, "Newer");
        assert_eq!(loaded.tracks().len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
