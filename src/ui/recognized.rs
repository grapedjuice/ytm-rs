//! Library › Recognized: the songs Recognize song found, the latest first. They're kept in
//! a file of this computer's own, whatever account is signed in.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::model::Track;

const FILE: &str = "recognized.json";

#[derive(Default)]
pub(super) struct Recognized {
    /// `None` when the file is there but couldn't be read: it isn't written over.
    file: Option<PathBuf>,
    songs: Vec<Track>,
}

impl Recognized {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join(FILE);
        let read = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).or_else(|e| {
                log::warn!("recognized songs unreadable, starting with none: {e}");
                std::fs::rename(&file, file.with_extension("json.bad")).map(|()| Vec::new())
            }),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        };
        match read {
            Ok(songs) => Self { file: Some(file), songs },
            Err(e) => {
                log::warn!("recognized songs not read, so none are saved this time: {e}");
                Self::default()
            }
        }
    }

    pub fn songs(&self) -> &[Track] {
        &self.songs
    }

    /// One recognized before moves to the top.
    pub fn add(&mut self, song: Track) {
        self.songs.retain(|s| s.id != song.id);
        // The play count is of today: kept, it would only grow old.
        self.songs.insert(0, Track { plays: None, ..song });
        self.save();
    }

    pub fn remove(&mut self, ids: &[String]) {
        self.songs.retain(|s| !ids.contains(&s.id));
        self.save();
    }

    pub fn clear(&mut self) {
        self.songs.clear();
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let written = serde_json::to_vec(&self.songs).map_err(std::io::Error::from).and_then(|json| crate::cache::write_atomic(file, &json));
        if let Err(e) = written {
            log::warn!("recognized songs not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> Track {
        Track { id: id.into(), title: format!("Song {id}"), ..Default::default() }
    }

    fn ids(r: &Recognized) -> Vec<&str> {
        r.songs().iter().map(|s| s.id.as_str()).collect()
    }

    /// An empty folder of its own for the test `name`.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aeri-recognized-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn songs_are_kept_latest_first_and_once_each() {
        let dir = folder("kept");
        let mut r = Recognized::load(&dir);
        for id in ["a", "b", "c", "a"] {
            r.add(song(id));
        }
        assert_eq!(ids(&r), ["a", "c", "b"]);
        assert_eq!(Recognized::load(&dir).songs(), r.songs(), "the next launch has them all");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn removed_and_cleared_songs_stay_gone() {
        let dir = folder("gone");
        let mut r = Recognized::load(&dir);
        for id in ["a", "b", "c"] {
            r.add(song(id));
        }
        r.remove(&["c".into(), "a".into()]);
        assert_eq!(ids(&Recognized::load(&dir)), ["b"]);
        r.clear();
        assert!(Recognized::load(&dir).songs().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_file_is_kept_aside() {
        let dir = folder("damaged");
        std::fs::write(dir.join(FILE), "[{").unwrap();
        let mut r = Recognized::load(&dir);
        assert!(r.songs().is_empty());
        r.add(song("a"));
        assert_eq!(ids(&Recognized::load(&dir)), ["a"]);
        assert_eq!(std::fs::read_to_string(dir.join("recognized.json.bad")).unwrap(), "[{");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
