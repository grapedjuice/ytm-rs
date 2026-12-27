//! The downloads folder moved to the app's new name, once the listener says so:
//! `Music\ytm-rs` to `Music\Aeri`, with every file in it.
//!
//! The index has each song's whole path, so what's on disk and what's recorded can't change
//! in one go, and the app can be closed or killed between any two steps. The order, and what
//! the next start makes of each place it can stop:
//!
//! 1. Where everything goes is settled, with a free name for a file whose own is taken. The
//!    journal (`downloads-move.json`) says it of each song whose file is there, and is on
//!    disk before anything moves. Stopped here: every file is where the index says.
//! 2. The files are renamed, the whole folder at once where it can be, else one by one. One
//!    whose name is taken meanwhile stays. Stopped here: a song whose old place is empty is
//!    at its new one, which was free before and only its own file was to go to.
//! 3. The index is written with the new places, whole or not at all. Stopped before: as 2.
//! 4. The journal says it's done, and stays until the settings have the folder's new name.
//!
//! Only that record ever gives a song another path: a file of the same name may be another's.
//! No file is ever written over: one that can't be renamed stays where it is, and where the
//! index says. Only folders left empty go.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use super::{DEFAULT_NAMES, State, same_dir, save_index};

const JOURNAL: &str = "downloads-move.json";

/// The folder the downloads are in, and the one they'd move to.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// How a move went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moved {
    All,
    /// All but this many files, which are still in the old folder.
    But(usize),
    /// Nothing could be moved: all is as it was.
    Nothing,
}

/// A move there is to make.
struct Survey {
    from: PathBuf,
    to: PathBuf,
    /// The old folder is a link, so it can only be renamed, not emptied.
    link: bool,
    /// The paths recorded that lead into the old folder, with where in it.
    songs: Vec<(PathBuf, PathBuf)>,
    /// The places in the new folder that songs are recorded at, their files there or not, and
    /// the folders those are in (by `key`). Another song's file there would be taken for theirs.
    taken: HashSet<PathBuf>,
}

/// The move there is to offer: the downloads go to the default folder, it has its old name,
/// there's something in it, and it's known which songs are. Disk work.
pub(super) fn offer(state: &RwLock<State>, music: &Path) -> Option<Offer> {
    survey(state, music).map(|s| Offer { from: s.from, to: s.to })
}

fn survey(state: &RwLock<State>, music: &Path) -> Option<Survey> {
    let [to, from] = DEFAULT_NAMES.map(|n| music.join(n));
    let paths: HashSet<PathBuf> = {
        let st = state.read().unwrap();
        if st.default_name != DEFAULT_NAMES[1] || !same_dir(&st.folder, &from) {
            return None;
        }
        st.index.values().flat_map(|e| std::iter::once(e.path.clone()).chain(e.copies.iter().map(|c| c.path.clone()))).collect()
    };
    let link = std::fs::symlink_metadata(&from).ok()?.is_symlink();
    // A link to a folder that's away fails here too. What a file manager leaves in a folder
    // it showed isn't something in it.
    std::fs::read_dir(&from).ok()?.find(|e| e.as_ref().map_or(true, |e| !junk(&e.file_name())))?.ok()?;
    let old = from.canonicalize().ok()?;
    let new = match std::fs::symlink_metadata(&to) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => music.canonicalize().ok()?.join(DEFAULT_NAMES[0]),
        Err(_) => return None,
        // A link can be renamed, and still leads where it did. Merging what it leads to would
        // take the files out of where the listener put them.
        Ok(_) if link || !to.is_dir() => return None,
        Ok(_) => to.canonicalize().ok()?,
    };
    // Not the same folder by another name, or one in the other.
    if old.starts_with(&new) || new.starts_with(&old) {
        return None;
    }
    let (mut songs, mut taken, mut seen) = (Vec::new(), HashSet::new(), HashMap::new());
    for path in paths {
        match locate(&path, &[&old, &new], &mut seen) {
            Ok(Some((0, rel))) => songs.push((path, rel)),
            Ok(Some((_, rel))) => taken.extend(key(&rel).ancestors().filter(|a| !a.as_os_str().is_empty()).map(Path::to_path_buf)),
            Ok(None) => {}
            Err(e) => {
                log::warn!("the downloads folder keeps its old name, as it can't be told whether {} is in it: {e}", path.display());
                return None;
            }
        }
    }
    (!link || taken.is_empty()).then_some(Survey { from, to, link, songs, taken })
}

/// Which of the folders `dirs` (as `canonicalize` has them) `path` leads into, however it's
/// written, and where in it. Not whether the file is there. `seen`: folders looked up already.
fn locate(path: &Path, dirs: &[&Path], seen: &mut HashMap<PathBuf, Option<PathBuf>>) -> io::Result<Option<(usize, PathBuf)>> {
    let mut real = |dir: &Path| -> io::Result<Option<PathBuf>> {
        if let Some(known) = seen.get(dir) {
            return Ok(known.clone());
        }
        let found = match dir.canonicalize() {
            Ok(real) => Some(real),
            Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => None,
            Err(e) => return Err(e),
        };
        seen.insert(dir.to_owned(), found.clone());
        Ok(found)
    };
    // On a drive that's away: asked once, not for each of its folders.
    if path.ancestors().last().is_none_or(|root| root.as_os_str().is_empty()) || real(path.ancestors().last().unwrap_or(path))?.is_none() {
        return Ok(None);
    }
    // From the file's own folder up: one that's a link out of `dirs` is still in them itself.
    for dir in path.ancestors().skip(1) {
        let (Some(real), Ok(rest)) = (real(dir)?, path.strip_prefix(dir)) else { continue };
        let at = real.join(rest);
        if let Some(found) = dirs.iter().enumerate().find_map(|(i, d)| Some((i, under(&at, d)?))) {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// A song in the journal: its path in the index, and its file's places in the old folder and
/// the new one.
#[derive(Clone, Serialize, Deserialize)]
struct Song {
    path: PathBuf,
    from: PathBuf,
    to: PathBuf,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Journal {
    from: PathBuf,
    to: PathBuf,
    songs: Vec<Song>,
    pub(super) done: bool,
}

impl Journal {
    /// The journal there is, if it's of a move between the folders in `music`, with what can
    /// be trusted in it.
    pub(super) fn read(data_dir: &Path, music: &Path) -> Option<Self> {
        let mut journal: Self = serde_json::from_slice(&std::fs::read(data_dir.join(JOURNAL)).ok()?).ok()?;
        let [to, from] = DEFAULT_NAMES.map(|n| music.join(n));
        if !same_dir(&journal.from, &from) || !same_dir(&journal.to, &to) {
            return None;
        }
        journal.songs.retain(|s| plain(&s.from) && plain(&s.to));
        Some(journal)
    }

    /// Put it on disk, in place of any before it, whole or not at all.
    fn write(&self, data_dir: &Path) -> io::Result<()> {
        let file = data_dir.join(JOURNAL);
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::File::options().write(true).open(&tmp)?.sync_all()?;
        std::fs::rename(&tmp, &file)
    }

    /// Whether the folder has its new name: finished, or cut short with only the record of it
    /// left to write.
    pub(super) fn over(&self) -> bool {
        self.done || (self.to.is_dir() && left_empty(&self.from))
    }

    pub(super) fn remove(data_dir: &Path) {
        if let Err(e) = std::fs::remove_file(data_dir.join(JOURNAL)) {
            log::warn!("couldn't remove the record of the downloads' move: {e}");
        }
    }

    /// Where each song is once the move gets to it: what readers go by between its file's move
    /// and the index's.
    pub(super) fn expected(&self) -> HashMap<PathBuf, PathBuf> {
        self.songs.iter().map(|s| (s.path.clone(), self.to.join(&s.to))).collect()
    }
}

/// Whether the folder is gone, or has nothing in it. Not one that can't be read.
fn left_empty(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(mut d) => d.next().is_none(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

/// A file Windows or macOS makes in a folder of its own accord: its settings, or pictures of
/// what's in it.
fn junk(name: &std::ffi::OsStr) -> bool {
    ["desktop.ini", "thumbs.db", ".ds_store"].iter().any(|j| name.eq_ignore_ascii_case(j))
}

fn missing(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}

/// The same for two paths that are one: on Windows, whatever the case of their letters.
fn key(path: &Path) -> PathBuf {
    if cfg!(windows) { lower(path) } else { path.components().collect() }
}

fn lower(path: &Path) -> PathBuf {
    path.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()
}

/// Only names, so that it can't lead out of the folder it's in.
fn plain(rel: &Path) -> bool {
    rel.components().next().is_some() && rel.components().all(|c| matches!(c, Component::Normal(_)))
}

/// What `path` is called in the folder `dir`, if it's somewhere under it.
fn under(path: &Path, dir: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    let head: PathBuf = parts.by_ref().take(dir.components().count()).collect();
    let rel = parts.as_path();
    (plain(rel) && same_dir(&head, dir)).then(|| rel.to_owned())
}

/// Finish the record of a move that was cut short. At the start, on a thread of its own, with
/// nothing saved meanwhile.
pub(super) fn recover(state: &RwLock<State>, data_dir: &Path, music: &Path) {
    let Some(mut journal) = Journal::read(data_dir, music).filter(|j| !j.done) else { return };
    let moved = journal.songs.iter().filter(|s| missing(&journal.from.join(&s.from)) && journal.to.join(&s.to).is_file());
    let moved: HashMap<_, _> = moved.map(|s| (s.path.clone(), journal.to.join(&s.to))).collect();
    log::info!("the downloads' move was cut short, with {} songs moved", moved.len());
    record(state, moved);
    // Until the index is saved, the journal is the record of what moved.
    if !save_index(state, true) {
        return;
    }
    if journal.over() {
        journal.done = true;
        if let Err(e) = journal.write(data_dir) {
            log::warn!("couldn't write down that the downloads are moved: {e}");
        }
    } else if journal.from.is_dir() {
        // It's asked about again, for what's left.
        Journal::remove(data_dir);
    }
}

/// Put the songs that moved at their new paths, by their old.
fn record(state: &RwLock<State>, moved: HashMap<PathBuf, PathBuf>) {
    let mut st = state.write().unwrap();
    for e in st.index.values_mut() {
        if let Some(new) = moved.get(&e.path) {
            e.path.clone_from(new);
        }
        for c in &mut e.copies {
            if let Some(new) = moved.get(&c.path) {
                c.path.clone_from(new);
            }
        }
    }
    // Only those that moved: a file that stayed and is deleted later is gone.
    st.moved = moved;
}

/// Move the downloads from the folder's old name to its new one, and record them there. Call
/// with nothing else writing in it.
pub(super) fn carry(state: &RwLock<State>, data_dir: &Path, music: &Path) -> Moved {
    let Some(Survey { from, to, link, songs, taken }) = survey(state, music) else { return Moved::Nothing };
    let mut mover = Mover { taken, left: 0, done: HashSet::new(), made: Vec::new(), from, to };
    let mut steps = Vec::new();
    mover.plan(Path::new(""), Path::new(""), &mut steps);
    let to_of: HashMap<PathBuf, &Path> = steps.iter().map(|s| (key(&s.from), s.to.as_path())).collect();
    let goes = |rel: &Path| rel.ancestors().find_map(|a| Some(join(to_of.get(&key(a))?, rel.strip_prefix(a).ok()?)));
    let there = songs.into_iter().filter(|(path, _)| path.is_file());
    // A song that's there under a name the folder doesn't list, as in letters of another case,
    // could go without it being written down where.
    let songs = there.map(|(path, from)| goes(&from).map(|to| Song { to, path: path.clone(), from }).ok_or(path)).collect();
    let songs = match songs {
        Ok(songs) => songs,
        Err(path) => {
            log::warn!("downloads not moved, as it can't be told where {} would go", path.display());
            return Moved::Nothing;
        }
    };
    let mut journal = Journal { from: mover.from.clone(), to: mover.to.clone(), songs, done: false };
    // The index first: this journal takes the place of one it may not have been saved since.
    if !save_index(state, true) {
        return Moved::Nothing;
    }
    if let Err(e) = journal.write(data_dir) {
        log::warn!("downloads not moved, as it couldn't be written down first: {e}");
        return Moved::Nothing;
    }
    step();
    state.write().unwrap().moved = journal.expected();

    // Whole when nothing in it goes by another name.
    let whole = if mover.taken.is_empty() && missing(&mover.to) { rename_new(&mover.from, &mover.to) } else { Err(io::ErrorKind::AlreadyExists.into()) };
    if let Err(e) = whole {
        log::info!("the downloads folder isn't renamed whole ({e}): moving what's in it");
        if !link {
            // Over again for files something had open for a moment, such as a virus scanner.
            for wait in [0, 300, 700] {
                std::thread::sleep(std::time::Duration::from_millis(wait));
                steps = mover.run(steps);
                if steps.is_empty() {
                    break;
                }
            }
            mover.tidy();
        }
    } else {
        mover.done.insert(PathBuf::new());
        mover.left = 0;
        steps.clear();
    }
    step();
    let (left, done) = (mover.left + steps.len(), mover.done);
    if done.is_empty() {
        state.write().unwrap().moved.clear();
        Journal::remove(data_dir);
        return Moved::Nothing;
    }
    let moved = journal.songs.iter().filter(|s| key(&s.from).ancestors().any(|a| done.contains(a)));
    record(state, moved.map(|s| (s.path.clone(), journal.to.join(&s.to))).collect());
    step();
    if save_index(state, true) {
        step();
        journal.done = true;
        if let Err(e) = journal.write(data_dir) {
            log::warn!("couldn't write down that the downloads are moved: {e}");
        }
    }
    step();
    let mut st = state.write().unwrap();
    st.default_name = DEFAULT_NAMES[0];
    // Unless another was picked meanwhile.
    if same_dir(&st.folder, &journal.from) {
        st.folder = journal.to;
    }
    log::info!("downloads moved to the new folder, {left} files left in the old one");
    if left == 0 { Moved::All } else { Moved::But(left) }
}

/// `dir` with `rest` in it. An empty `rest` would add a separator.
fn join(dir: &Path, rest: &Path) -> PathBuf {
    if rest.as_os_str().is_empty() { dir.to_owned() } else { dir.join(rest) }
}

/// One rename: a file's, a link's, or a folder's with all that's in it.
struct Step {
    from: PathBuf,
    to: PathBuf,
    dir: bool,
}

struct Mover {
    from: PathBuf,
    to: PathBuf,
    /// As in `Survey`.
    taken: HashSet<PathBuf>,
    /// Files in folders that can't be read.
    left: usize,
    /// What has been renamed, by `key` of where it was.
    done: HashSet<PathBuf>,
    /// The folders made in the new one, which go again if nothing came to them.
    made: Vec<PathBuf>,
}

impl Mover {
    /// What's in the folder `rel` of the old one, each with whether it's a folder itself. A
    /// link isn't: it's moved as one, never what it leads to.
    fn list(&self, rel: &Path) -> io::Result<Vec<(std::ffi::OsString, bool)>> {
        std::fs::read_dir(join(&self.from, rel))?.map(|e| e.and_then(|e| Ok((e.file_name(), e.file_type()?.is_dir())))).collect()
    }

    /// The steps that take what's in the folder `rel` of the old one to `to_rel` of the new.
    fn plan(&mut self, rel: &Path, to_rel: &Path, steps: &mut Vec<Step>) {
        let Ok(entries) = self.list(rel) else {
            self.left += 1;
            return;
        };
        // No two go by one name, for a file system that doesn't tell the case of letters apart.
        let mut names: HashSet<PathBuf> = entries.iter().map(|(name, _)| lower(Path::new(name))).collect();
        for (name, dir) in entries {
            let (from, to) = (rel.join(&name), to_rel.join(&name));
            let there = std::fs::symlink_metadata(self.to.join(&to));
            let recorded = self.taken.contains(&key(&to));
            if !recorded && there.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
                steps.push(Step { from, to, dir });
            } else if dir && there.map_or(recorded, |t| t.is_dir()) {
                self.plan(&from, &to, steps);
            } else {
                let free = |p: &PathBuf| !self.taken.contains(&key(p)) && missing(&self.to.join(p));
                match (2..10_000).map(|n| numbered(&to, n, dir)).find(|p| free(p) && names.insert(lower(Path::new(p.file_name().unwrap_or_default())))) {
                    Some(to) => steps.push(Step { from, to, dir }),
                    None => self.left += 1,
                }
            }
        }
    }

    /// Take the steps, and give back those that couldn't be.
    fn run(&mut self, steps: Vec<Step>) -> Vec<Step> {
        let mut left = Vec::new();
        for s in steps {
            step();
            self.make(s.to.parent());
            match rename_new(&self.from.join(&s.from), &self.to.join(&s.to)) {
                Ok(()) => {
                    self.done.insert(key(&s.from));
                }
                // Something in it is in use: the rest can still go.
                Err(_) if s.dir => match self.list(&s.from) {
                    Ok(inside) => {
                        self.make(Some(&s.to));
                        if inside.is_empty() && self.to.join(&s.to).is_dir() {
                            // Moved by being made: it isn't one to take away again.
                            self.made.pop();
                            self.done.insert(key(&s.from));
                        }
                        let inside = inside.into_iter().map(|(name, dir)| Step { from: s.from.join(&name), to: s.to.join(&name), dir }).collect();
                        left.extend(self.run(inside));
                    }
                    Err(_) => left.push(s),
                },
                Err(e) => {
                    log::warn!("{} stays in the old folder: {e}", self.from.join(&s.from).display());
                    left.push(s);
                }
            }
        }
        left
    }

    /// Make the folder `rel` of the new one, and those it's in.
    fn make(&mut self, rel: Option<&Path>) {
        let dirs: Vec<_> = rel.into_iter().flat_map(Path::ancestors).collect();
        for dir in dirs.into_iter().rev().map(|d| join(&self.to, d)) {
            if std::fs::create_dir(&dir).is_ok() {
                self.made.push(dir);
            }
        }
    }

    /// Take away the folders left empty.
    fn tidy(&self) {
        fn clear(dir: &Path) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    clear(&e.path());
                }
            }
            // It goes only when empty.
            let _ = std::fs::remove_dir(dir);
        }
        clear(&self.from);
        for dir in self.made.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
    }
}

/// "Song (2).m4a", as a download's whose name is taken; "Album (2)" for a folder.
fn numbered(path: &Path, n: usize, dir: bool) -> PathBuf {
    let whole = path.file_name().unwrap_or_default();
    let (stem, ext) = if dir { (whole, None) } else { (path.file_stem().unwrap_or_default(), path.extension()) };
    let mut name = stem.to_owned();
    name.push(format!(" ({n})"));
    if let Some(ext) = ext {
        name.push(".");
        name.push(ext);
    }
    path.with_file_name(name)
}

/// Rename `from` to `to`, or fail if there's anything at `to`: `std::fs::rename` writes over it.
/// A folder may be refused where a file isn't.
#[cfg(windows)]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
    // As `std::fs` does, for paths longer than the 260 characters Windows takes otherwise.
    let wide = |p: &Path| -> io::Result<Vec<u16>> {
        let text: Vec<u16> = std::path::absolute(p)?.as_os_str().encode_wide().collect();
        let slash = u16::from(b'\\');
        let (prefix, rest) = match text.as_slice() {
            // Already one of these: \\?\ or \\.\.
            [a, b, c, ..] if [*a, *b] == [slash; 2] && b"?.".map(u16::from).contains(c) => ("", &text[..]),
            [a, b, ..] if [*a, *b] == [slash; 2] => (r"\\?\UNC", &text[1..]),
            _ => (r"\\?\", &text[..]),
        };
        Ok(prefix.encode_utf16().chain(rest.iter().copied()).chain([0]).collect())
    };
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: both end in a zero and live past the call.
    unsafe { MoveFileExW(windows::core::PCWSTR(from.as_ptr()), windows::core::PCWSTR(to.as_ptr()), MOVE_FILE_FLAGS(0)) }
        .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xffff))
}

#[cfg(unix)]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let path = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::from);
    let (a, b) = (path(from)?, path(to)?);
    // SAFETY: both end in a zero and live past the call.
    #[cfg(target_os = "macos")]
    let done = unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } == 0;
    // SAFETY: as above.
    #[cfg(not(target_os = "macos"))]
    let done = unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) } == 0;
    if done {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    if [libc::EINVAL, libc::ENOSYS, libc::ENOTSUP].contains(&e.raw_os_error().unwrap_or(0)) {
        return relink(from, to);
    }
    Err(e)
}

/// `rename_new` on a file system that can't promise it: a second name for the file, which is
/// refused if it's taken, then the first gone. A folder can't have two, so that's refused, and
/// its files go one by one. So is a file where the file system has no links: it stays.
#[cfg(any(unix, test))]
fn relink(from: &Path, to: &Path) -> io::Result<()> {
    if std::fs::symlink_metadata(from)?.is_dir() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    std::fs::hard_link(from, to)?;
    // Stopped here, it has both names, and is recorded by the first.
    std::fs::remove_file(from).inspect_err(|_| {
        // It keeps the first. This one is new: there was nothing at `to`.
        let _ = std::fs::remove_file(to);
    })
}

/// Between two steps of a move: where a test stops it short, as if the app was killed.
#[cfg(not(test))]
fn step() {}

#[cfg(test)]
fn step() {
    tests::STOP_AFTER.with(|s| {
        if let Some(n) = s.get() {
            assert!(n > 0, "stopped");
            s.set(Some(n - 1));
        }
    });
}

#[cfg(test)]
#[path = "moving_tests.rs"]
mod tests;
