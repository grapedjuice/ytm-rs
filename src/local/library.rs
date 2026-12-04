use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::SystemTime;

use crate::model::Track;

const INDEX: &str = "local_library.json";

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Library {
    pub folders: BTreeSet<PathBuf>,
    pub songs: BTreeMap<String, Song>,
    #[serde(default)]
    removed: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Song {
    pub track: Track,
    pub added: SystemTime,
    pub missing: bool,
}

#[derive(Default)]
pub struct Progress {
    pub canceled: AtomicBool,
    pub visited: AtomicUsize,
    pub reused: AtomicUsize,
}

impl Library {
    pub fn load(dir: &Path) -> anyhow::Result<Self> {
        match fs::File::open(dir.join(INDEX)) {
            Ok(file) => Ok(serde_json::from_reader(std::io::BufReader::new(file))?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, dir: &Path) -> anyhow::Result<()> {
        use std::io::Write;
        let tmp = dir.join("local_library.json.tmp");
        let mut out = std::io::BufWriter::new(fs::File::create(&tmp)?);
        serde_json::to_writer(&mut out, self)?;
        out.flush()?;
        out.get_ref().sync_all()?;
        drop(out);
        Ok(fs::rename(tmp, dir.join(INDEX))?)
    }

    pub fn add_folder(&mut self, path: &Path) -> anyhow::Result<()> {
        let metadata = fs::symlink_metadata(path).map_err(|e| anyhow::anyhow!(super::file_error(path, &e)))?;
        anyhow::ensure!(metadata.is_dir() && walkable(path, &metadata), crate::tr!("local-folder-invalid", name = super::name(path)));
        let path = fs::canonicalize(path).map_err(|e| anyhow::anyhow!(super::file_error(path, &e)))?;
        self.folders.insert(path);
        Ok(())
    }

    fn insert(&mut self, track: Track) {
        let added = self.songs.get(&track.id).map_or_else(SystemTime::now, |s| s.added);
        self.songs.insert(track.id.clone(), Song { track, added, missing: false });
    }

    pub fn import(&mut self, track: Track) {
        if let Some(file) = &track.local {
            self.removed.remove(&file.path);
            self.insert(track);
        }
    }

    pub fn remove(&mut self, id: &str) {
        if let Some(file) = self.songs.remove(id).and_then(|s| s.track.local) {
            self.removed.insert(file.path);
        }
    }

    fn scan_file(&mut self, path: &Path, meta: &fs::Metadata, dir: &Path, progress: &Progress) {
        progress.visited.fetch_add(1, Relaxed);
        if self.removed.contains(path) {
            return;
        }
        let id = super::id(path);
        if let Some(song) = self.songs.get_mut(&id)
            && song.track.local.as_ref().is_some_and(|file| file.unchanged(meta) && file.has_replay_gain_metadata())
        {
            song.missing = false;
            progress.reused.fetch_add(1, Relaxed);
            return;
        }
        match super::read_with_cover(path, dir) {
            Ok(track) => self.insert(track),
            Err(e) => log::warn!("local scan: {e}"),
        }
    }

    pub fn scan(&mut self, dir: &Path, progress: &Progress) {
        let mut pending: Vec<_> = self.folders.iter().cloned().collect();
        let mut seen = BTreeSet::new();
        while let Some(path) = pending.pop() {
            if progress.canceled.load(Relaxed) { return; }
            if !seen.insert(path.clone()) { continue; }
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if !walkable(&path, &meta) { continue; }
            if meta.is_dir() {
                if let Ok(entries) = fs::read_dir(path) {
                    pending.extend(entries.flatten().map(|e| e.path()));
                }
            } else if meta.is_file() && super::is_flac(&path) {
                self.scan_file(&path, &meta, dir, progress);
            }
        }
        let paths: Vec<_> = self.songs.values().filter_map(|s| s.track.local.as_ref().map(|f| f.path.clone())).collect();
        for path in paths {
            if progress.canceled.load(Relaxed) { return; }
            match fs::symlink_metadata(&path) {
                Ok(meta) if !seen.contains(&path) && meta.is_file() && walkable(&path, &meta) => self.scan_file(&path, &meta, dir, progress),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    if let Some(s) = self.songs.get_mut(&super::id(&path)) {
                        s.missing = true;
                    }
                }
                _ => {}
            }
        }
    }

    pub fn locate(&mut self, id: &str, path: &Path, dir: &Path) -> anyhow::Result<Track> {
        anyhow::ensure!(super::is_flac(path), crate::tr!("local-file-invalid", name = super::name(path)));
        let track = super::read_with_cover(path, dir)?;
        let added = self.songs.remove(id).map_or_else(SystemTime::now, |s| s.added);
        self.removed.remove(&track.local.as_ref().unwrap().path);
        self.songs.insert(track.id.clone(), Song { track: track.clone(), added, missing: false });
        Ok(track)
    }

    pub fn move_folder(&mut self, old: &Path, replacement: &Path) -> anyhow::Result<Vec<(String, Track)>> {
        self.add_folder(replacement)?;
        let replacement = fs::canonicalize(replacement).map_err(|e| anyhow::anyhow!(super::file_error(replacement, &e)))?;
        let rewrite = |path: &Path| path.strip_prefix(old).ok().map(|relative| replacement.join(relative));
        let known: Vec<_> = self.folders.iter().filter_map(|p| Some((p.clone(), rewrite(p)?))).collect();
        for (old, new) in known {
            self.folders.remove(&old);
            self.folders.insert(new);
        }
        self.removed = std::mem::take(&mut self.removed).into_iter().map(|p| rewrite(&p).unwrap_or(p)).collect();
        let mut moved = Vec::new();
        let songs = std::mem::take(&mut self.songs);
        for (id, mut song) in songs {
            if let Some(file) = song.track.local.as_mut()
                && let Some(path) = rewrite(&file.path)
            {
                file.path = path;
                song.track.id = super::id(&file.path);
                moved.push((id, song.track.clone()));
            }
            self.songs.insert(song.track.id.clone(), song);
        }
        Ok(moved)
    }
}

fn walkable(path: &Path, metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() || path.file_name().is_some_and(|s| s.as_encoded_bytes().starts_with(b".")) {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN_SYSTEM_OR_REPARSE: u32 = 0x2 | 0x4 | 0x400;
        if metadata.file_attributes() & HIDDEN_SYSTEM_OR_REPARSE != 0 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_reuses_marks_missing_and_relocates_without_writing_audio() {
        let dir = std::env::temp_dir().join(format!("ytm-local-library-test-{}", std::process::id()));
        let root = dir.join("music");
        let nested = root.join("album");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        let a = nested.join("one.flac");
        let b = root.join("two.flac");
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata/local-16-44100.flac");
        for path in [&a, &b, &root.join(".hidden/skipped.flac")] {
            fs::copy(&fixture, path).unwrap();
        }

        let mut library = Library::default();
        library.add_folder(&root).unwrap();
        library.scan(&dir, &Progress::default());
        assert_eq!(library.songs.len(), 2);
        library.save(&dir).unwrap();
        let mut library = Library::load(&dir).unwrap();
        let scan = Progress::default();
        library.scan(&dir, &scan);
        assert_eq!(scan.reused.load(Relaxed), 2);

        let removed = read_id(&a);
        let moved_file = dir.join("renamed.flac");
        fs::rename(&a, &moved_file).unwrap();
        library.scan(&dir, &Progress::default());
        assert!(library.songs[&removed].missing);
        let located = library.locate(&removed, &moved_file, &dir).unwrap();
        assert!(!library.songs.contains_key(&removed));
        assert!(!library.songs[&located.id].missing);

        let old_root = fs::canonicalize(&root).unwrap();
        let new_root = dir.join("renamed-folder");
        fs::rename(root, &new_root).unwrap();
        let moved = library.move_folder(&old_root, &new_root).unwrap();
        assert_eq!(moved.len(), 1);
        library.scan(&dir, &Progress::default());
        assert!(!library.songs[&moved[0].1.id].missing);
        library.remove(&moved[0].1.id);
        library.scan(&dir, &Progress::default());
        assert_eq!(library.songs.len(), 1);
        assert!(new_root.join("two.flac").is_file());
        fs::remove_dir_all(dir).unwrap();
    }

    fn read_id(path: &Path) -> String {
        super::super::id(&fs::canonicalize(path).unwrap())
    }
}
