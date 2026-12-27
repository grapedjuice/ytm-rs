use std::cell::Cell;
use std::collections::BTreeMap;

use super::super::{Entry, FileFormat, FileLyrics};
use super::*;

thread_local! {
    /// How many more steps a move on this thread takes before it's "killed".
    pub static STOP_AFTER: Cell<Option<usize>> = const { Cell::new(None) };
}

/// A Music folder and a data folder of a test's own.
struct Place {
    root: PathBuf,
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Place {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ytm-rs-moving-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::create_dir_all(root.join("music")).unwrap();
        Self { root }
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn music(&self) -> PathBuf {
        self.root.join("music")
    }

    fn old(&self) -> PathBuf {
        self.music().join("ytm-rs")
    }

    fn new_dir(&self) -> PathBuf {
        self.music().join("Aeri")
    }

    /// A state with these songs (id and path) recorded, the folder by its old name.
    fn state(&self, songs: &[(&str, PathBuf)]) -> RwLock<State> {
        let entry = |p: &PathBuf| Entry { path: p.clone(), duration_ms: 0, loudness_db: None, stands_for: None, videos: Vec::new(), song: None, track: None, list: None, copies: Vec::new(), kept_for: Vec::new() };
        let state = self.with_index(songs.iter().map(|(id, p)| ((*id).to_owned(), entry(p))).collect());
        assert!(save_index(&state, false));
        state
    }

    fn with_index(&self, index: HashMap<String, Entry>) -> RwLock<State> {
        RwLock::new(State {
            index,
            file: self.data().join("downloads.json"),
            folder: self.old(),
            default_name: DEFAULT_NAMES[1],
            per_list: false,
            per_artist: false,
            file_lyrics: FileLyrics::Synced,
            format: FileFormat::Aac,
            opus_only: false,
            gone: HashSet::new(),
            saved: Vec::new(),
            by_video: HashMap::new(),
            moved: HashMap::new(),
        })
    }

    /// The index as it's on disk.
    fn saved(&self) -> HashMap<String, Entry> {
        serde_json::from_slice(&std::fs::read(self.data().join("downloads.json")).unwrap()).unwrap()
    }

    /// The app started again, its settings from before the move: what `init` does.
    fn restart(&self) -> RwLock<State> {
        let state = self.with_index(self.saved());
        if Journal::read(&self.data(), &self.music()).is_some_and(|j| j.over()) {
            let mut st = state.write().unwrap();
            (st.default_name, st.folder) = (DEFAULT_NAMES[0], self.new_dir());
        }
        recover(&state, &self.data(), &self.music());
        state
    }

    /// Every file in Music with what's in it, by its path there.
    fn files(&self) -> BTreeMap<String, String> {
        fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                if e.file_type().unwrap().is_dir() {
                    walk(&e.path(), root, out);
                } else if e.file_type().unwrap().is_file() {
                    let rel = e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                    out.insert(rel, std::fs::read_to_string(e.path()).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.music(), &self.music(), &mut out);
        out
    }
}

fn write(path: &Path, text: &str) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    path.to_owned()
}

fn text_of(state: &RwLock<State>, id: &str) -> String {
    let path = state.read().unwrap().index[id].path.clone();
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{id} at {}: {e}", path.display()))
}

fn contents(files: &BTreeMap<String, String>) -> Vec<&String> {
    let mut all: Vec<_> = files.values().collect();
    all.sort();
    all
}

#[test]
fn the_whole_folder_takes_its_new_name() {
    let p = Place::new("whole");
    let (a, b) = (write(&p.old().join("a.m4a"), "a"), write(&p.old().join("Queen").join("Hits").join("b.opus"), "b"));
    write(&p.old().join("Queen").join("Hits").join("cover.jpg"), "cover");
    write(&p.old().join("notes.txt"), "mine");
    std::fs::create_dir(p.old().join("empty")).unwrap();
    let elsewhere = write(&p.root.join("drive").join("ytm-rs").join("c.m4a"), "c");
    // Its name is like the folder's, and it isn't in it.
    let beside = write(&p.music().join("ytm-rs old").join("d.m4a"), "d");
    let state = p.state(&[("a", a), ("b", b), ("c", elsewhere.clone()), ("d", beside.clone())]);
    assert_eq!(offer(&state, &p.music()), Some(Offer { from: p.old(), to: p.new_dir() }));

    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
    assert!(!p.old().exists() && p.new_dir().join("empty").is_dir());
    assert_eq!(p.files().keys().collect::<Vec<_>>(), ["Aeri/Queen/Hits/b.opus", "Aeri/Queen/Hits/cover.jpg", "Aeri/a.m4a", "Aeri/notes.txt", "ytm-rs old/d.m4a"]);
    // Recorded where they are, in memory and on disk, and the others left alone.
    let hits = p.new_dir().join("Queen").join("Hits").join("b.opus");
    for index in [p.saved(), state.read().unwrap().index.clone()] {
        assert_eq!((&index["a"].path, &index["b"].path), (&p.new_dir().join("a.m4a"), &hits));
        assert_eq!((&index["c"].path, &index["d"].path), (&elsewhere, &beside));
    }
    // New songs go there, and it isn't offered again.
    assert_eq!((state.read().unwrap().default_name, &state.read().unwrap().folder), ("Aeri", &p.new_dir()));
    assert_eq!(offer(&state, &p.music()), None);
}

#[test]
fn a_folder_thats_there_already_takes_the_files_in_and_keeps_its_own() {
    let p = Place::new("merge");
    let songs = [
        ("same", write(&p.old().join("Same.m4a"), "old same")),
        ("album", write(&p.old().join("Album").join("1.m4a"), "old 1")),
        ("more", write(&p.old().join("Album").join("2.m4a"), "old 2")),
        ("only", write(&p.old().join("Only").join("Deep").join("3.m4a"), "old 3")),
        ("odd", write(&p.old().join("Odd").join("4.m4a"), "old 4")),
        ("new", write(&p.new_dir().join("Same.m4a"), "new same")),
    ];
    write(&p.old().join("noext"), "old noext");
    write(&p.new_dir().join("noext"), "new noext");
    write(&p.new_dir().join("Same (2).m4a"), "new same 2");
    write(&p.new_dir().join("Album").join("1.m4a"), "new 1");
    // A file by a folder's name.
    write(&p.new_dir().join("Odd"), "new odd");
    let before = p.files();
    let state = p.state(&songs);

    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
    let after = p.files();
    assert_eq!(contents(&before), contents(&after));
    assert!(!p.old().exists());
    for (name, text) in before.iter().filter(|(name, _)| name.starts_with("Aeri/")) {
        assert_eq!(&after[name], text, "{name} is as it was");
    }
    assert_eq!((after["Aeri/Same (3).m4a"].as_str(), after["Aeri/Album/1 (2).m4a"].as_str()), ("old same", "old 1"));
    assert_eq!((after["Aeri/Odd (2)/4.m4a"].as_str(), after["Aeri/noext (2)"].as_str()), ("old 4", "old noext"));
    for (id, text) in [("same", "old same"), ("album", "old 1"), ("more", "old 2"), ("only", "old 3"), ("odd", "old 4"), ("new", "new same")] {
        assert_eq!(text_of(&state, id), text);
        assert_eq!(text_of(&p.restart(), id), text, "{id} on the next start");
    }
}

#[test]
fn stopped_at_any_step_every_song_is_found_on_the_next_start() {
    // Whole, or file by file with names taken; with a file there only for the index to know.
    for merge in [false, true] {
        for stop in 0.. {
            let p = Place::new(&format!("stopped-{merge}"));
            let mut songs = vec![
                ("a", write(&p.old().join("a.m4a"), "old a")),
                ("b", write(&p.old().join("Album").join("b.m4a"), "old b")),
                ("c", write(&p.old().join("Album").join("c.m4a"), "old c")),
                ("d", write(&p.old().join("Odd").join("d.m4a"), "old d")),
            ];
            write(&p.old().join("cover.jpg"), "old cover");
            if merge {
                songs.push(("n", write(&p.new_dir().join("a.m4a"), "new a")));
                write(&p.new_dir().join("Album").join("b.m4a"), "new b");
                write(&p.new_dir().join("Odd"), "new odd");
                write(&p.new_dir().join("cover.jpg"), "new cover");
            }
            let before = p.files();
            let state = p.state(&songs);
            STOP_AFTER.set(Some(stop));
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| carry(&state, &p.data(), &p.music())));
            STOP_AFTER.set(None);

            let all_there = |state: &RwLock<State>, when: &str| {
                assert_eq!(contents(&before), contents(&p.files()), "stopped after {stop}, {when}");
                for (id, text) in [("a", "old a"), ("b", "old b"), ("c", "old c"), ("d", "old d"), ("n", "new a")] {
                    if id != "n" || merge {
                        assert_eq!(text_of(state, id), text, "stopped after {stop}, {when}");
                    }
                }
            };
            // Before the index is put right, a reader finds each by the journal.
            let cold = p.with_index(p.saved());
            if let Some(j) = Journal::read(&p.data(), &p.music()).filter(|j| !j.done) {
                let mut st = cold.write().unwrap();
                st.moved = j.expected();
                for (id, text) in [("a", "old a"), ("b", "old b"), ("c", "old c"), ("d", "old d")] {
                    let at = super::super::there(&st, &st.index[id]).unwrap_or_else(|| panic!("{id} isn't found, stopped after {stop}"));
                    assert_eq!(std::fs::read_to_string(at).unwrap(), text);
                }
            }
            let next = p.restart();
            all_there(&next, "started again");
            // That was saved: so does the start after, and one of an older version.
            assert!(p.saved().values().all(|e| e.path.is_file()), "stopped after {stop}");
            all_there(&p.restart(), "started twice");
            // Asked again when there's something left, and then all of it goes.
            let next = p.restart();
            let offered = offer(&next, &p.music()).is_some();
            assert_eq!(offered, p.old().exists(), "stopped after {stop}");
            if offered {
                assert_eq!(carry(&next, &p.data(), &p.music()), Moved::All);
                all_there(&next, "moved again");
            }
            assert!(!p.old().exists() && next.read().unwrap().folder == p.new_dir());
            if outcome.is_ok() {
                assert!(stop >= if merge { 9 } else { 5 }, "it was stopped at each step, not {stop}");
                break;
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn a_file_in_use_stays_where_its_recorded_and_the_rest_goes() {
    use std::os::windows::fs::OpenOptionsExt;
    for merge in [false, true] {
        let p = Place::new(&format!("locked-{merge}"));
        let held = write(&p.old().join("Album").join("held.m4a"), "held");
        let songs = [("held", held.clone()), ("b", write(&p.old().join("Album").join("b.m4a"), "b")), ("a", write(&p.old().join("a.m4a"), "a"))];
        if merge {
            // Its name is taken too.
            write(&p.new_dir().join("Album").join("held.m4a"), "another");
        }
        let state = p.state(&songs);
        // Others can read it, and not move it, as with a player that has it open.
        let lock = std::fs::File::options().read(true).share_mode(1).open(&held).unwrap();
        assert_eq!(carry(&state, &p.data(), &p.music()), Moved::But(1));
        assert_eq!(state.read().unwrap().index["held"].path, held);
        for (id, text) in [("held", "held"), ("a", "a"), ("b", "b")] {
            assert_eq!(text_of(&state, id), text);
            assert_eq!(text_of(&p.restart(), id), text);
        }
        assert!(!p.old().join("a.m4a").exists() && p.new_dir().join("Album").join("b.m4a").is_file());
        // New songs go to the new folder, and that's that: it isn't asked about again.
        assert_eq!(state.read().unwrap().folder, p.new_dir());
        assert_eq!(offer(&p.restart(), &p.music()), None);
        drop(lock);
        // Deleted later, it isn't taken for another file in the new folder.
        std::fs::remove_file(&held).unwrap();
        let st = state.read().unwrap();
        assert_eq!(super::super::there(&st, &st.index["held"]), None);
    }
}

#[cfg(windows)]
#[test]
fn with_every_file_in_use_nothing_changes() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = Place::new("all-locked");
    let a = write(&p.old().join("Album").join("a.m4a"), "a");
    let state = p.state(&[("a", a.clone())]);
    let lock = std::fs::File::options().read(true).share_mode(1).open(&a).unwrap();
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::Nothing);
    drop(lock);
    assert!(a.is_file() && !p.new_dir().exists() && !p.data().join(JOURNAL).exists());
    // The old folder is still the one, and it's asked about on the next start.
    assert_eq!(state.read().unwrap().folder, p.old());
    assert!(offer(&p.restart(), &p.music()).is_some());
}

#[test]
fn what_a_file_manager_leaves_in_the_folder_is_nothing_to_move() {
    let p = Place::new("junk");
    let state = p.state(&[("a", p.old().join("a.m4a"))]);
    for name in ["desktop.ini", "Thumbs.db", ".DS_Store"] {
        write(&p.old().join(name), "junk");
    }
    assert_eq!(offer(&state, &p.music()), None);
    // With a song there too, it all goes.
    write(&p.old().join("a.m4a"), "a");
    assert!(offer(&state, &p.music()).is_some());
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
    assert_eq!(text_of(&state, "a"), "a");
    assert!(p.new_dir().join("desktop.ini").is_file() && !p.old().exists());
}

#[test]
fn its_offered_only_for_the_default_folder_by_its_old_name_with_something_in_it() {
    let p = Place::new("offer");
    let state = p.state(&[("a", p.old().join("a.m4a"))]);
    let offered = || offer(&state, &p.music()).is_some();
    // Missing, as on a drive that's away, then empty.
    assert!(!offered());
    std::fs::create_dir(p.old()).unwrap();
    assert!(!offered());
    write(&p.old().join("a.m4a"), "a");
    assert!(offered());
    // A folder of the listener's own.
    state.write().unwrap().folder = p.music().join("mine");
    assert!(!offered());
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::Nothing);
    // On Windows the case of a path's letters doesn't make it another.
    state.write().unwrap().folder = p.music().join("YTM-RS");
    assert_eq!(offered(), cfg!(windows));
    // The new name already.
    state.write().unwrap().folder = p.new_dir();
    state.write().unwrap().default_name = DEFAULT_NAMES[0];
    assert!(!offered());
    // Not asked, or answered No: nothing on disk changes.
    assert_eq!(p.files().keys().collect::<Vec<_>>(), ["ytm-rs/a.m4a"]);
    // A file by the new folder's name.
    state.write().unwrap().folder = p.old();
    state.write().unwrap().default_name = DEFAULT_NAMES[1];
    write(&p.new_dir(), "a file");
    assert!(!offered());
}

#[test]
fn a_song_that_wasnt_moved_is_never_given_another_file() {
    let p = Place::new("by-name");
    // Files by the same names in the new folder: another song's, or no one's.
    let songs = [("gone", p.old().join("3.m4a")), ("lost", p.old().join("4.m4a")), ("other", write(&p.new_dir().join("4.m4a"), "other 4"))];
    write(&p.new_dir().join("3.m4a"), "new 3");
    let same = write(&p.old().join("Same.m4a"), "old same");
    write(&p.new_dir().join("Same.m4a"), "new same");
    let state = p.state(&songs);
    state.write().unwrap().index.extend(p.state(&[("same", same.clone())]).into_inner().unwrap().index);
    assert!(save_index(&state, false));
    let other = p.with_index(state.read().unwrap().index.clone());
    let unmoved = |state: &RwLock<State>| ["gone", "lost"].map(|id| state.read().unwrap().index[id].path.clone()) == [p.old().join("3.m4a"), p.old().join("4.m4a")];
    assert!(unmoved(&p.restart()));
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
    assert!(unmoved(&state) && unmoved(&p.restart()));
    assert_eq!(text_of(&state, "same"), "old same");

    // Another profile with the same Music folder has no record of the move: its song is gone,
    // not the file that has its name now, which it could delete.
    let data = p.root.join("data2");
    std::fs::create_dir_all(&data).unwrap();
    other.write().unwrap().file = data.join("downloads.json");
    recover(&other, &data, &p.music());
    assert_eq!(other.read().unwrap().index["same"].path, same);
    assert!(unmoved(&other));
}

#[test]
fn a_song_gone_from_the_new_folder_isnt_given_the_file_that_comes() {
    // With the new folder there or not, and for a song in a folder of its own.
    for there in [false, true] {
        for stop in [None, Some(3)] {
            let p = Place::new(&format!("dead-{there}"));
            if there {
                std::fs::create_dir(p.new_dir()).unwrap();
            }
            let (dead, deep) = (p.new_dir().join("a.m4a"), p.new_dir().join("Album").join("b.m4a"));
            let songs = [("a", write(&p.old().join("a.m4a"), "a")), ("b", write(&p.old().join("Album").join("b.m4a"), "b")), ("dead", dead.clone()), ("deep", deep.clone())];
            let state = p.state(&songs);
            STOP_AFTER.set(stop);
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| carry(&state, &p.data(), &p.music())));
            STOP_AFTER.set(None);
            assert_eq!(outcome.ok(), stop.is_none().then_some(Moved::All));
            for state in stop.is_none().then_some(state).into_iter().chain([p.restart(), p.restart()]) {
                assert_eq!((text_of(&state, "a"), text_of(&state, "b")), ("a".into(), "b".into()));
                let st = state.read().unwrap();
                assert_eq!((&st.index["dead"].path, &st.index["deep"].path), (&dead, &deep));
                assert!(!dead.exists() && !deep.exists());
            }
        }
    }
}

#[test]
fn a_journal_cant_lead_out_of_the_folders() {
    let p = Place::new("outside");
    let a = p.old().join("a.m4a");
    write(&p.old().join("b.m4a"), "b");
    let private = write(&p.root.join("private").join("x.txt"), "private");
    write(&p.new_dir().join("fine.m4a"), "fine");
    let tampered = |from: PathBuf, to: PathBuf, at: &Path, gone: &str| {
        let state = p.state(&[("a", a.clone())]);
        Journal { from, to, songs: vec![Song { path: a.clone(), from: gone.into(), to: at.to_owned() }], done: false }.write(&p.data()).unwrap();
        recover(&state, &p.data(), &p.music());
        state.read().unwrap().index["a"].path.clone()
    };
    for bad in [Path::new("../../private/x.txt"), &private, Path::new("./../../private/x.txt"), Path::new("")] {
        assert_eq!(tampered(p.old(), p.new_dir(), bad, "a.m4a"), a, "{bad:?}");
    }
    assert_eq!(tampered(p.old(), p.new_dir(), Path::new("fine.m4a"), "../gone"), a);
    // Nor between other folders.
    assert_eq!(tampered(p.old(), p.root.join("private"), Path::new("x.txt"), "a.m4a"), a);
    assert_eq!(tampered(p.root.join("gone"), p.new_dir(), Path::new("fine.m4a"), "a.m4a"), a);
    assert_eq!(tampered(p.old(), p.new_dir(), Path::new("fine.m4a"), "a.m4a"), p.new_dir().join("fine.m4a"));
    // One that can't be read is as none.
    std::fs::write(p.data().join(JOURNAL), "{\"from\":").unwrap();
    assert!(Journal::read(&p.data(), &p.music()).is_none());
}

#[test]
fn songs_recorded_by_another_way_to_the_folder_go_with_it() {
    for merge in [false, true] {
        let p = Place::new(&format!("alias-{merge}"));
        let a = write(&p.old().join("Album").join("a.m4a"), "a");
        write(&p.old().join("b.m4a"), "b");
        write(&p.old().join("c.m4a"), "c");
        if merge {
            write(&p.new_dir().join("b.m4a"), "another");
        }
        // Links to Music, to the folder and to one in it, and a path that goes round.
        let links = ["music2", "folder", "album"].map(|n| p.root.join(n));
        for (at, to) in links.iter().zip([p.music(), p.old(), p.old().join("Album")]) {
            link(at, &to);
        }
        let songs = [
            ("a", a),
            ("a2", links[2].join("a.m4a")),
            ("b", links[0].join("ytm-rs").join("b.m4a")),
            ("c", links[1].join("c.m4a")),
            ("c2", p.root.join("data").join("..").join("music").join("ytm-rs").join("c.m4a")),
            // Gone, on a drive that's away, or elsewhere: left as they are.
            ("gone", links[0].join("ytm-rs").join("No").join("d.m4a")),
            ("away", PathBuf::from(if cfg!(windows) { r"\\?\Volume{00000000-0000-0000-0000-000000000000}\e.m4a" } else { "/no/such/e.m4a" })),
            ("else", write(&p.root.join("drive").join("f.m4a"), "f")),
        ];
        let state = p.state(&songs);
        assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
        for state in [state, p.restart()] {
            for (id, text) in [("a", "a"), ("a2", "a"), ("b", "b"), ("c", "c"), ("c2", "c"), ("else", "f")] {
                assert_eq!(text_of(&state, id), text);
            }
            for (id, path) in &songs[5..] {
                assert_eq!(&state.read().unwrap().index[*id].path, path);
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn its_not_offered_when_a_song_cant_be_told_to_be_in_it() {
    let p = Place::new("untold");
    let a = write(&p.old().join("a.m4a"), "a");
    // A link to itself: where it leads can't be said.
    let round = p.root.join("round");
    std::os::unix::fs::symlink(&round, &round).unwrap();
    let state = p.state(&[("a", a.clone()), ("r", round.join("b.m4a"))]);
    assert_eq!(offer(&state, &p.music()), None);
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::Nothing);
    assert!(a.is_file());
}

#[test]
fn nothing_moves_when_a_song_cant_be_told_where_it_goes() {
    // Whole, or file by file.
    for merge in [false, true] {
        let p = Place::new(&format!("other-case-{merge}"));
        // One name where the case of letters isn't told apart, though not by how they're lowered:
        // a sigma is another at a word's end.
        write(&p.old().join("\u{39f}\u{3a3}"), "a");
        let recorded = p.old().join("\u{3bf}\u{3c3}");
        if !recorded.is_file() {
            return;
        }
        let b = write(&p.old().join("b.m4a"), "b");
        if merge {
            write(&p.new_dir().join("mine.txt"), "mine");
        }
        let state = p.state(&[("a", recorded.clone()), ("b", b.clone())]);
        let before = p.files();
        assert_eq!(carry(&state, &p.data(), &p.music()), Moved::Nothing);
        assert_eq!(p.files(), before);
        assert_eq!((&p.saved()["a"].path, &p.saved()["b"].path), (&recorded, &b));
        assert_eq!((text_of(&state, "a"), text_of(&p.restart(), "a")), ("a".into(), "a".into()));
        assert!(Journal::read(&p.data(), &p.music()).is_none());
    }
}

#[test]
fn nothing_moves_while_the_index_cant_be_written() {
    let p = Place::new("no-index");
    let a = write(&p.old().join("a.m4a"), "a");
    let state = p.state(&[("a", a.clone())]);
    let tmp = p.data().join("downloads.json.tmp");
    std::fs::create_dir(&tmp).unwrap();
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::Nothing);
    assert!(a.is_file() && !p.data().join(JOURNAL).exists());
    std::fs::remove_dir(&tmp).unwrap();

    // Nor is the record of what moved dropped before the index has it.
    STOP_AFTER.set(Some(3));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| carry(&state, &p.data(), &p.music()))).is_err());
    STOP_AFTER.set(None);
    std::fs::create_dir(&tmp).unwrap();
    for _ in 0..2 {
        assert_eq!(text_of(&p.restart(), "a"), "a");
    }
    std::fs::remove_dir(&tmp).unwrap();
    assert_eq!(text_of(&p.restart(), "a"), "a");
    assert_eq!(text_of(&p.with_index(p.saved()), "a"), "a");
}

#[test]
fn every_song_can_be_read_all_through_a_move() {
    let p = Place::new("readers");
    let songs: Vec<(String, PathBuf)> = (0..300)
        .map(|i| {
            let rel = Path::new(&format!("Album{}", i % 10)).join(format!("{i}.m4a"));
            if i % 2 == 0 {
                write(&p.new_dir().join(&rel), "other");
            }
            (i.to_string(), write(&p.old().join(&rel), &i.to_string()))
        })
        .collect();
    let state = p.state(&songs.iter().map(|(id, path)| (id.as_str(), path.clone())).collect::<Vec<_>>());
    let stop = std::sync::atomic::AtomicBool::new(false);
    let (found, missed) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    for (id, _) in &songs {
                        let path = state.read().unwrap().index[id].path.clone();
                        match super::super::read_file(&state, &path, |p| std::fs::read_to_string(p)) {
                            Ok(text) if text == *id => _ = found.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                            other => missed.lock().unwrap().push((id, other)),
                        }
                    }
                }
            });
        }
        assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let missed = missed.into_inner().unwrap();
    assert!(missed.is_empty(), "{missed:?} of {}", found.into_inner());
}

/// A link to the folder `to`: a junction on Windows, which anyone may make.
fn link(at: &Path, to: &Path) {
    #[cfg(windows)]
    {
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap();
        assert!(made.status.success(), "{made:?}");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
}

#[test]
fn a_folder_thats_a_link_is_renamed_and_what_it_leads_to_stays() {
    let p = Place::new("link");
    let drive = p.root.join("drive");
    write(&drive.join("Album").join("a.m4a"), "a");
    link(&p.old(), &drive);
    let state = p.state(&[("a", p.old().join("Album").join("a.m4a"))]);
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
    assert!(std::fs::symlink_metadata(p.new_dir()).unwrap().is_symlink() && std::fs::symlink_metadata(p.old()).is_err());
    assert_eq!(state.read().unwrap().index["a"].path, p.new_dir().join("Album").join("a.m4a"));
    assert_eq!(text_of(&p.restart(), "a"), "a");
    assert!(drive.join("Album").join("a.m4a").is_file());
}

#[test]
fn a_link_isnt_merged_or_walked_out_of() {
    let p = Place::new("link-merge");
    let drive = p.root.join("drive");
    write(&drive.join("a.m4a"), "a");
    write(&p.new_dir().join("b.m4a"), "b");
    link(&p.old(), &drive);
    let state = p.state(&[("a", p.old().join("a.m4a"))]);
    assert_eq!(offer(&state, &p.music()), None);
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::Nothing);
    assert_eq!(text_of(&state, "a"), "a");
    assert!(drive.join("a.m4a").is_file());

    // Nor is the new name being another for the old folder.
    let p = Place::new("link-same");
    let a = write(&p.old().join("a.m4a"), "a");
    link(&p.new_dir(), &p.old());
    let state = p.state(&[("a", a.clone())]);
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::Nothing);
    assert!(a.is_file());

    // A link in the folder goes as one, and what it leads to stays.
    let p = Place::new("link-inside");
    let far = write(&p.root.join("drive").join("far.m4a"), "far");
    write(&p.old().join("a.m4a"), "a");
    write(&p.new_dir().join("b.m4a"), "b");
    link(&p.old().join("Linked"), &p.root.join("drive"));
    let state = p.state(&[("far", p.old().join("Linked").join("far.m4a"))]);
    assert_eq!(carry(&state, &p.data(), &p.music()), Moved::All);
    assert!(far.is_file() && std::fs::symlink_metadata(p.new_dir().join("Linked")).unwrap().is_symlink());
    assert_eq!(text_of(&state, "far"), "far");
}

#[test]
fn a_rename_never_writes_over_whats_there() {
    let p = Place::new("rename");
    let (a, b) = (write(&p.music().join("a"), "a"), write(&p.music().join("b"), "b"));
    assert_eq!(rename_new(&a, &b).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert_eq!((std::fs::read_to_string(&a).unwrap(), std::fs::read_to_string(&b).unwrap()), ("a".into(), "b".into()));
    // Not an empty folder either.
    std::fs::create_dir(p.music().join("dir")).unwrap();
    std::fs::create_dir(p.music().join("there")).unwrap();
    assert!(rename_new(&p.music().join("dir"), &p.music().join("there")).is_err());
    // A path longer than Windows takes by default.
    let deep = (0..6).fold(p.music(), |d, _| d.join("x".repeat(50)));
    let long = write(&deep.join("long"), "long");
    rename_new(&long, &deep.join("longer")).unwrap();
    assert_eq!(std::fs::read_to_string(deep.join("longer")).unwrap(), "long");
}

#[test]
fn a_file_system_without_such_a_rename_never_writes_over_either() {
    let p = Place::new("relink");
    let at = |n: &str| p.music().join(n);
    // Two that go for one name at once: one gets it, and the other stays as it was.
    for _ in 0..200 {
        let files = [write(&at("a"), "a"), write(&at("b"), "b")];
        let start = std::sync::Barrier::new(2);
        let went = std::thread::scope(|s| {
            let goes = files.each_ref().map(|f| s.spawn(|| { start.wait(); relink(f, &at("c")).is_ok() }));
            goes.map(|g| g.join().unwrap())
        });
        assert_eq!(went.iter().filter(|w| **w).count(), 1);
        let (won, lost) = if went[0] { ("a", "b") } else { ("b", "a") };
        assert_eq!((std::fs::read_to_string(at("c")).unwrap(), std::fs::read_to_string(at(lost)).unwrap()), (won.into(), lost.into()));
        assert!(!at(won).exists());
        std::fs::remove_file(at("c")).unwrap();
    }
    // A folder isn't renamed at all, there or not: what's in it goes a file at a time.
    std::fs::create_dir(at("dir")).unwrap();
    assert!(relink(&at("dir"), &at("other")).is_err() && at("dir").is_dir() && !at("other").exists());
}

#[cfg(unix)]
#[test]
fn a_file_whose_old_name_cant_go_keeps_only_that() {
    use std::os::unix::fs::PermissionsExt;
    let p = Place::new("relink-stays");
    let (from, to) = (write(&p.music().join("locked").join("a"), "a"), p.music().join("b"));
    let allow = |mode| std::fs::set_permissions(from.parent().unwrap(), std::fs::Permissions::from_mode(mode)).unwrap();
    allow(0o555);
    // Root may do it all the same.
    let root = std::fs::write(from.with_file_name("probe"), "").is_ok();
    let went = relink(&from, &to);
    allow(0o755);
    if root {
        return;
    }
    assert!(went.is_err() && from.is_file() && !to.exists());
    // One that was there isn't touched.
    write(&to, "b");
    assert!(relink(&from, &to).is_err());
    assert_eq!((std::fs::read_to_string(&from).unwrap(), std::fs::read_to_string(&to).unwrap()), ("a".into(), "b".into()));
}
