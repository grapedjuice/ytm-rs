//! Undo for what has no button to take it back: songs out of the queue, the queue
//! cleared, songs out of your playlist, a like taken away, a playlist deleted, a song's own
//! sound forgotten. The toast saying so has the Undo (Ctrl+Z too, while it shows). YouTube
//! Music is only told once the toast goes, the next one comes or the app closes: until
//! then it's all here, and Undo just puts it back as it was.

use std::collections::HashMap;

use crate::backend::{Library, Req, UnlikeVersions};
use crate::model::{Card, Target, Track};

use super::lists::{self, LIBRARY_SONGS, LIKED_MUSIC, Lists, Taken, Unliked};
use super::{App, HISTORY_LIST, LibTab, Page, queue, saved};

pub enum Undo {
    Queue(queue::Saved),
    /// The exact uploads being unrated, their prior liked state and rows, and the request.
    Unlike { targets: Vec<String>, liked: Vec<String>, was: Unliked, send: Box<Req> },
    /// Rows taken out of a playlist.
    Removal { id: String, rows: Vec<Taken> },
    /// A playlist deleted, and its card with its place in the library.
    Delete { id: String, card: Option<(usize, Card)> },
    /// A song the quick add put into `playlist`: its toast offers Change, which opens the
    /// dialog to tick another and untick that one. YouTube Music has it.
    Added { track: Track, playlist: String },
    /// A song, album or playlist removed from the library.
    RemoveFromLibrary {
        target: Box<Target>,
        /// The album's browse id when removing an album (directly or via its `save_id` playlist).
        album_id: Option<String>,
        /// Its card and place in `library.albums` or `library.playlists` (or `sidebar_cache`).
        card: Option<(usize, Box<Card>)>,
        /// Rows taken out of `LIBRARY_SONGS` when removing a song.
        rows: Vec<Taken>,
        /// Removed again while an earlier removal was on its way (saved again meanwhile):
        /// should that one go through, Undo must save it again on YouTube Music too.
        after_removal: bool,
    },
    /// Songs whose own sound was forgotten, with their places in the list.
    SongSound(Vec<(usize, super::song_sound::Saved)>),
}

impl Undo {
    /// What the toast's button says, and its tooltip: Change, which undoes nothing by
    /// itself, has none.
    pub(super) fn button(&self) -> (&'static str, Option<String>) {
        match self {
            Undo::Added { .. } => (crate::tr!("ui-change"), None),
            _ => (crate::tr!("ui-undo"), Some(undo_shortcut(cfg!(target_os = "macos")))),
        }
    }

    /// What tells YouTube Music, now that it stands.
    fn into_req(self) -> Option<Req> {
        match self {
            Undo::Queue(_) | Undo::SongSound(_) => None,
            Undo::Unlike { send, .. } => Some(*send),
            Undo::Removal { id, rows } => Some(Req::RemoveFromPlaylist { items: items(&rows), playlist_id: id }),
            Undo::Delete { id, .. } => Some(Req::DeletePlaylist(id)),
            Undo::Added { .. } => None,
            Undo::RemoveFromLibrary { target, .. } => Some(Req::SaveToLibrary { target: *target, save: false }),
        }
    }
}

/// Tooltip for the Undo toast button: `Cmd+Z` on macOS, `Ctrl+Z` elsewhere.
fn undo_shortcut(mac: bool) -> String {
    if mac {
        let key = format!("{}+Z", crate::tr!("settings-cmd"));
        crate::tr!("player-with-shortcut", action = crate::tr!("ui-undo"), key = key.as_str())
    } else {
        crate::tr!("ui-undo-shortcut").to_owned()
    }
}

/// What an unlike's Undo likes again: the songs of `ids` liked before it, and the
/// versions standing in for them that it takes away with them.
fn liked_before<'a>(ids: impl IntoIterator<Item = &'a str>, stand_ins: Option<&HashMap<String, String>>, is_liked: impl Fn(&str) -> bool) -> Vec<String> {
    let mut liked = Vec::new();
    for id in ids.into_iter().filter(|id| is_liked(id)) {
        liked.push(id.to_owned());
        liked.extend(stand_ins.and_then(|s| s.get(id)).cloned());
    }
    liked
}

/// Whether two library items are the same one: a song by its video id, as the rows of
/// different pages carry it with different details.
fn same_library_item(a: &Target, b: &Target) -> bool {
    match (a, b) {
        (Target::Song(x), Target::Song(y)) => x.id == y.id,
        _ => a == b,
    }
}

/// What a removal from the library took out here, kept to put back.
#[derive(Default)]
pub struct LibraryTaken {
    album_id: Option<String>,
    card: Option<(usize, Box<Card>)>,
    rows: Vec<Taken>,
}

/// A removal from the library sent to YouTube Music, not answered yet.
struct InFlight {
    target: Target,
    album_id: Option<String>,
    /// What it took out here; taken back out when it's saved again meanwhile.
    taken: LibraryTaken,
    /// Saved again meanwhile, by this target: saved once the removal is answered, as sent
    /// now it could land first, and the song's toggle still says it's saved.
    resave: Option<Target>,
}

/// What to do once YouTube Music answered a removal from the library.
#[derive(Debug, PartialEq)]
pub enum Answered {
    /// Not one sent from here (signed out since, say).
    Unknown,
    /// It stands, or failed with what it took out already back.
    Done,
    /// Save it again, by this target: it was saved again while the removal was on its way.
    Save(Target),
    /// It failed: put back what it took out.
    PutBack(LibraryTaken),
}

impl std::fmt::Debug for LibraryTaken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryTaken").field("album_id", &self.album_id).field("card", &self.card.is_some()).field("rows", &self.rows.len()).finish()
    }
}

impl PartialEq for LibraryTaken {
    fn eq(&self, other: &Self) -> bool {
        self.album_id == other.album_id && self.card == other.card && items(&self.rows) == items(&other.rows)
    }
}

/// Removals from the library sent to YouTube Music and not answered yet. Which one a
/// target is goes by `same`: given the removal's target and album, whether it's that one.
#[derive(Default)]
pub struct LibraryRemovals(Vec<InFlight>);

impl LibraryRemovals {
    pub fn sent(&mut self, target: Target, taken: LibraryTaken) {
        self.0.push(InFlight { album_id: taken.album_id.clone(), target, taken, resave: None });
    }

    fn find(&mut self, same: impl Fn(&Target, Option<&str>) -> bool) -> Option<&mut InFlight> {
        self.0.iter_mut().find(|r| same(&r.target, r.album_id.as_deref()))
    }

    /// Saved again (as `target`) while its removal is on its way: the removal's target and
    /// what it took out, to put back here now, and it's saved once the removal is answered.
    /// `None`: none on its way.
    pub fn save_again(&mut self, target: &Target, same: impl Fn(&Target, Option<&str>) -> bool) -> Option<(Target, LibraryTaken)> {
        let r = self.find(same)?;
        r.resave = Some(target.clone());
        Some((r.target.clone(), std::mem::take(&mut r.taken)))
    }

    /// Removed again before the first removal was answered: it's no longer saved after.
    /// `true`: one was on its way.
    pub fn remove_again(&mut self, same: impl Fn(&Target, Option<&str>) -> bool) -> bool {
        let Some(r) = self.find(same) else { return false };
        r.resave = None;
        true
    }

    /// The Undo of removing `target` again, made `after_removal` an earlier one was on its
    /// way: saved once that one is answered, if it still is; the target to save now if that
    /// one went through already, as YouTube Music took it out.
    pub fn undo_removal(&mut self, target: &Target, same: impl Fn(&Target, Option<&str>) -> bool, after_removal: bool) -> Option<Target> {
        match self.save_again(target, same) {
            Some(_) => None,
            None => after_removal.then(|| target.clone()),
        }
    }

    /// The Undo of removing `target` is gone: `true` when the removal is to be sent, and it's
    /// kept as on its way. Made `after_removal` an earlier one was on its way that has gone
    /// through since: YouTube Music took it out already, nothing to send.
    pub fn expired(&mut self, target: Target, taken: LibraryTaken, same: impl Fn(&Target, Option<&str>) -> bool, after_removal: bool) -> bool {
        if after_removal && self.find(same).is_none() {
            return false;
        }
        self.sent(target, taken);
        true
    }

    /// YouTube Music answered the removal of `target`: `ok`, it took it.
    pub fn answered(&mut self, target: &Target, ok: bool) -> Answered {
        let Some(i) = self.0.iter().position(|r| same_library_item(&r.target, target)) else {
            return Answered::Unknown;
        };
        let r = self.0.remove(i);
        match (ok, r.resave) {
            (true, Some(save)) => Answered::Save(save),
            (true, None) | (false, Some(_)) => Answered::Done,
            (false, None) => Answered::PutBack(r.taken),
        }
    }
}

/// What putting back a removal from the library leaves to do: Library › Songs got rows
/// back (`songs`), or it or the library must load again to show it.
#[derive(Debug, Default, PartialEq)]
struct PutBack {
    songs: bool,
    reload_songs: bool,
    reload_library: bool,
}

/// Put back here what removing `target` from the library took out: its rows in Library ›
/// Songs, or its card in the library (or the sidebar's), and the album shown saved again.
fn put_back_library(lists: &mut Lists, library: Option<&mut Library>, sidebar: Option<&mut Vec<Card>>, target: &Target, taken: LibraryTaken) -> PutBack {
    let mut done = PutBack::default();
    let LibraryTaken { album_id, card, rows } = taken;
    match target {
        Target::Song(t) => {
            saved::set_removing_song(&t.id, false);
            if !rows.is_empty() {
                lists.put_back(LIBRARY_SONGS, rows);
                done.songs = true;
            } else if lists.known(LIBRARY_SONGS) {
                // Loaded since and left out of it: it comes back with a reload.
                done.reload_songs = true;
            }
        }
        Target::Album(_) | Target::Playlist(_) => {
            let cards = if let Some(aid) = &album_id {
                saved::set_album(aid, true);
                library.map(|l| &mut l.albums)
            } else {
                library.map(|l| &mut l.playlists).or(sidebar)
            };
            match (cards, card) {
                // Listed again already (a library load meanwhile): not twice.
                (Some(cards), Some((_, card))) if cards.iter().any(|c| c.target == card.target) => {}
                (Some(cards), Some((i, card))) => cards.insert(i.min(cards.len()), *card),
                _ => done.reload_library = true,
            }
        }
        Target::Artist(_) => {}
    }
    done
}

/// The Undo standing, taken out with what it took out here, when it's of removing `target`
/// (the target of a removal YouTube Music just refused) from the library again.
fn removed_again(undo: &mut Option<Undo>, target: &Target) -> Option<(Target, LibraryTaken)> {
    let Some(Undo::RemoveFromLibrary { target: pending, album_id, .. }) = undo else { return None };
    let album = matches!(target, Target::Album(id) if album_id.as_deref() == Some(id));
    if !(same_library_item(pending, target) || album) {
        return None;
    }
    let Some(Undo::RemoveFromLibrary { target, album_id, card, rows, .. }) = undo.take() else { return None };
    Some((*target, LibraryTaken { album_id, card, rows }))
}

/// Rows taken out, as YouTube Music is told of them.
pub(super) fn items(rows: &[Taken]) -> Vec<(String, String)> {
    rows.iter().map(|t| (t.track.id.clone(), t.set_id.clone().unwrap_or_default())).collect()
}

impl App {
    pub(super) fn toast_undo(&mut self, msg: impl Into<String>, undo: Undo) {
        self.toast = None;
        self.settle();
        self.toast = Some((msg.into(), -1.0));
        self.undo = Some(undo);
    }

    fn take_undo_request(&mut self) -> Option<Req> {
        let undo = self.undo.take()?;
        if let Undo::Unlike { targets, .. } = &undo {
            self.confirm_unliked(targets);
        }
        if let Undo::Delete { id, .. } = &undo {
            self.made_playlists.retain(|(c, _)| !matches!(&c.target, Target::Playlist(p) if p == id));
        }
        // A song removed from the library stays shown as removed until YouTube Music answers,
        // and what it took out is kept to put back if it refuses.
        if let Undo::RemoveFromLibrary { target, album_id, card, rows, after_removal } = undo {
            let req = Req::SaveToLibrary { target: (*target).clone(), save: false };
            let same = self.same_removal(&target);
            if !self.library_removals.expired(*target, LibraryTaken { album_id, card, rows }, same, after_removal) {
                // Removed on YouTube Music already: no answer comes to show it removed.
                if let Req::SaveToLibrary { target: Target::Song(t), .. } = &req {
                    saved::set_removing_song(&t.id, false);
                }
                return None;
            }
            return Some(req);
        }
        undo.into_req()
    }

    /// The toast's Undo is gone (or about to be): what it could take back stands, and
    /// YouTube Music is told.
    pub(super) fn settle(&mut self) {
        let Some(req) = self.take_undo_request() else { return };
        // Hidden through loads until YouTube Music lists them gone: it's only told now.
        if let Req::RemoveFromPlaylist { playlist_id, items } = &req {
            self.lists.edits.remove(playlist_id, items);
        }
        self.backend.request(req);
    }

    /// The same, waited for: the app closing, or signing out or switching channel,
    /// can't leave it to go after.
    pub(super) fn settle_now(&mut self) {
        if self.undo.is_some() {
            self.toast = None;
        }
        if let Some(req) = self.take_undo_request() {
            self.backend.request_now(req);
        }
    }

    /// Likes of `tracks` taken away here at once, and from YouTube Music (by `send`) once
    /// the Undo is gone.
    pub(super) fn unlike_soon(&mut self, tracks: Vec<Track>, send: Req) {
        let mut targets: Vec<_> = tracks.iter().map(|t| t.id.clone()).collect();
        if let Req::LikeMany { versions, .. } = &send {
            targets.extend(versions.stand_ins.values().cloned());
        }
        if targets.iter().all(|id| self.unliking_soon(id)) {
            return;
        }
        self.rating(|id| targets.iter().any(|target| target == id));
        if !self.rating_settings.unlike_notices || self.mini.busy() {
            self.set_liked(&tracks, false);
            self.confirm_unliked(&targets);
            self.backend.request(send);
            return;
        }
        let stand_ins = match &send {
            Req::LikeMany { versions, .. } => Some(&versions.stand_ins),
            _ => None,
        };
        let liked = liked_before(tracks.iter().map(|t| t.id.as_str()), stand_ins, |id| self.ratings.is_liked(id, &self.liked));
        let was = self.lists.unliking(&tracks);
        self.set_liked(&tracks, false);
        self.confirm_unliked(&targets);
        let msg = match send {
            Req::LikeMany { .. } => tr!("likes-removed", count = tracks.len()),
            _ => crate::tr!("status-removed-liked").to_owned(),
        };
        self.toast_undo(msg, Undo::Unlike { targets, liked, was, send: Box::new(send) });
    }

    fn confirm_unliked(&mut self, targets: &[String]) {
        for id in targets {
            self.ratings.confirm(id, crate::ytm::SongRating::Indifferent);
        }
    }

    pub(super) fn pending_unlikes(&self) -> &[String] {
        match &self.undo {
            Some(Undo::Unlike { targets, .. }) => targets,
            _ => &[],
        }
    }

    /// Clicking the same heart again before its removal was sent cancels the undoable edit.
    pub(super) fn unliking_soon(&self, id: &str) -> bool {
        self.pending_unlikes().iter().any(|target| target == id)
    }

    /// Songs about to be rated anew while an unlike waits for its Undo. That unlike doesn't
    /// go for them (sent after, it would take the new rating away), but it still goes, now,
    /// for the rest of what it was taking away: those stay unliked.
    pub(super) fn rating(&mut self, rated: impl Fn(&str) -> bool) {
        if !self.pending_unlikes().iter().any(|id| rated(id)) {
            return;
        }
        let Some(Undo::Unlike { targets, send, .. }) = self.undo.take() else { return };
        // Its toast's Undo has nothing left to take back.
        self.toast = None;
        let (keep, rest): (Vec<_>, Vec<_>) = targets.into_iter().partition(|id| rated(id));
        if rest.is_empty() {
            return;
        }
        self.confirm_unliked(&rest);
        // What it was leaving alone stays so, and the rest's music videos still go with them.
        let mut versions = match *send {
            Req::LikeMany { versions, .. } => versions,
            _ => UnlikeVersions::default(),
        };
        versions.stand_ins.retain(|id, _| rest.contains(id));
        versions.keep.extend(keep);
        self.backend.request(Req::LikeMany { video_ids: rest, like: false, versions });
    }

    /// Gone from here at once, and from YouTube Music once the Undo is: it can't bring
    /// a deleted playlist back.
    pub(super) fn delete_soon(&mut self, id: String) {
        let card = self.playlist_cards().and_then(|cards| {
            let i = cards.iter().position(|c| matches!(&c.target, Target::Playlist(p) if *p == id))?;
            Some((i, cards.remove(i)))
        });
        self.leave_playlist(&id);
        self.toast_undo(crate::tr!("status-playlist-deleted"), Undo::Delete { id, card });
    }

    /// Taken out of the library here at once, and from YouTube Music once the Undo is gone.
    pub(super) fn remove_from_library_soon(&mut self, target: Target) {
        if self.removing_from_library(&target) {
            return;
        }
        // Saved again while its first removal is on its way, and now removed again.
        let same = self.same_removal(&target);
        let after_removal = self.library_removals.remove_again(same);
        let song_id = match &target {
            Target::Song(track) => Some(track.id.clone()),
            _ => None,
        };
        let mut album_id = None;
        let mut card = None;
        let mut rows = Vec::new();
        match &target {
            Target::Song(track) => {
                if let Some(c) = self.lists.collection_mut(LIBRARY_SONGS) {
                    rows = lists::take_song(c, &track.id);
                }
                if !rows.is_empty() {
                    self.after_put_back(LIBRARY_SONGS);
                }
            }
            Target::Album(id) => {
                album_id = Some(id.clone());
                saved::set_album(id, false);
                card = self.take_album_card(id);
            }
            Target::Playlist(id) => {
                if let Some(aid) = self.album_id_for_save(id) {
                    saved::set_album(&aid, false);
                    card = self.take_album_card(&aid);
                    album_id = Some(aid);
                } else {
                    card = self.playlist_cards().and_then(|cards| {
                        let i = cards.iter().position(|c| matches!(&c.target, Target::Playlist(p) if p == id))?;
                        Some((i, Box::new(cards.remove(i))))
                    });
                }
            }
            Target::Artist(_) => return,
        }
        self.toast_undo(
            crate::tr!("status-library-removed"),
            Undo::RemoveFromLibrary { target: Box::new(target), album_id, card, rows, after_removal },
        );
        if let Some(id) = song_id {
            saved::set_removing_song(&id, true);
        }
    }

    /// Library › Songs as kept, without the songs being removed from the library here: a
    /// load from before YouTube Music took the removal still lists them.
    pub(super) fn hide_removing_songs(&mut self) {
        let Some(c) = self.lists.collection_mut(LIBRARY_SONGS) else { return };
        let rows = lists::rows_of(&c.tracks, saved::removing_song);
        if !rows.is_empty() {
            c.remove_rows(&rows);
            self.after_put_back(LIBRARY_SONGS);
        }
    }

    /// YouTube Music didn't take a removal from the library, though it's gone from here
    /// already: what it took out comes back here at once, offline too, and the library
    /// loads again to be sure.
    pub(super) fn library_removal_failed(&mut self, target: &Target, error: String) {
        // Removed again meanwhile: YouTube Music still has it, so that removal's Undo goes too
        // and it's put back here, rather than the error toast settling it into another removal.
        let removed_again = removed_again(&mut self.undo, target);
        match self.library_removals.answered(target, false) {
            Answered::PutBack(taken) => self.put_back_library(target, taken),
            // Saved again meanwhile: put back then.
            Answered::Done | Answered::Save(_) => {}
            // Not kept (signed out since): it comes back with a reload.
            Answered::Unknown => match target {
                Target::Song(t) => {
                    saved::set_removing_song(&t.id, false);
                    if self.lists.known(LIBRARY_SONGS) {
                        self.load_list(LIBRARY_SONGS, false, true);
                    }
                }
                Target::Album(id) => saved::set_album(id, true),
                Target::Playlist(_) | Target::Artist(_) => {}
            },
        }
        if let Some((pending, taken)) = removed_again {
            self.toast = None;
            self.put_back_library(&pending, taken);
        }
        // Its card, and which albums are saved.
        self.request_library();
        self.toast(error);
    }

    /// YouTube Music took a removal from the library: the save to send now, if it was
    /// saved again meanwhile.
    pub(super) fn library_removal_done(&mut self, target: &Target) -> Option<Req> {
        match self.library_removals.answered(target, true) {
            Answered::Save(target) => Some(Req::SaveToLibrary { target, save: true }),
            _ => None,
        }
    }

    /// Saved again: `true` when its removal is on its way, and then it's put back here
    /// now and saved once YouTube Music answered the removal.
    pub(super) fn save_again_after_removal(&mut self, target: &Target) -> bool {
        let same = self.same_removal(target);
        let Some((removed, taken)) = self.library_removals.save_again(target, same) else { return false };
        self.put_back_library(&removed, taken);
        true
    }

    /// Put back here what removing `target` from the library took out.
    fn put_back_library(&mut self, target: &Target, taken: LibraryTaken) {
        let done = put_back_library(&mut self.lists, self.library.as_mut(), self.sidebar_cache.as_mut(), target, taken);
        if done.songs {
            self.after_put_back(LIBRARY_SONGS);
        }
        if done.reload_songs {
            self.load_list(LIBRARY_SONGS, false, true);
        }
        if done.reload_library {
            self.request_library();
        }
    }

    fn take_album_card(&mut self, id: &str) -> Option<(usize, Box<Card>)> {
        let albums = &mut self.library.as_mut()?.albums;
        let i = albums.iter().position(|c| matches!(&c.target, Target::Album(a) if a == id))?;
        Some((i, Box::new(albums.remove(i))))
    }

    /// Album page Save/Remove passes `c.save_id` as `Target::Playlist(save_id)`.
    fn album_id_for_save(&self, save_id: &str) -> Option<String> {
        let id = self.page_list()?;
        let c = &self.lists.get(id)?.c;
        (c.is_album && c.save_id.as_deref() == Some(save_id)).then(|| c.id.clone())
    }

    /// Whether `target` is waiting on its Remove-from-library Undo.
    pub(super) fn removing_from_library(&self, target: &Target) -> bool {
        let Some(Undo::RemoveFromLibrary { target: pending, album_id, .. }) = &self.undo else {
            return false;
        };
        self.same_removal(target)(pending, album_id.as_deref())
    }

    /// Whether a removal from the library (of its target, and album) is of `target`: an
    /// album page saves its album by the album's own playlist.
    fn same_removal(&self, target: &Target) -> impl Fn(&Target, Option<&str>) -> bool + use<> {
        let target = target.clone();
        let save_album = match &target {
            Target::Playlist(save_id) => self.album_id_for_save(save_id),
            _ => None,
        };
        move |pending, album_id| {
            same_library_item(pending, &target)
                || match (&target, album_id) {
                    (Target::Album(id), Some(aid)) => id == aid,
                    (Target::Playlist(_), Some(aid)) => save_album.as_deref() == Some(aid),
                    _ => false,
                }
        }
    }

    /// Playlist `id` waits to be removed from the library: a library load still listing it leaves it out.
    pub(super) fn removing_playlist_from_library(&self, id: &str) -> bool {
        matches!(&self.undo, Some(Undo::RemoveFromLibrary { target, album_id: None, .. }) if matches!(target.as_ref(), Target::Playlist(p) if p == id))
    }

    /// Album `id` waits to be removed from the library: a library load still listing it leaves it out.
    pub(super) fn removing_album_from_library(&self, id: &str) -> bool {
        matches!(&self.undo, Some(Undo::RemoveFromLibrary { album_id: Some(aid), .. }) if aid == id)
    }

    /// Off a deleted playlist's page, and Back and Forward skip it.
    pub(super) fn leave_playlist(&mut self, id: &str) {
        let gone = Page::Playlist(id.to_owned());
        if self.page == gone {
            self.go(Page::Library(LibTab::Playlists));
        }
        self.back.retain(|p| *p != gone);
        self.back.dedup();
        self.forward.retain(|p| *p != gone);
        self.forward.dedup();
    }

    /// Taking songs out of playlist `id` failed: they come back with a reload, but not
    /// ones still waiting for their Undo.
    pub(super) fn removal_failed(&mut self, id: &str) {
        self.lists.edits.removal_failed(id);
        if let Some(Undo::Removal { id: p, rows }) = &self.undo && p == id {
            self.lists.edits.remove(id, &items(rows));
        }
    }

    /// Whether the Undo standing is for song `video_id` taken out of playlist `id`.
    pub(super) fn removal_pending(&self, id: &str, video_id: &str) -> bool {
        matches!(&self.undo, Some(Undo::Removal { id: p, rows }) if p == id && rows.iter().any(|r| r.track.id == video_id))
    }

    /// Song `video_id` goes back into playlist `id`, if the Undo standing is for taking it
    /// out. Songs taken out with it stay out: YouTube Music is told of those now.
    pub(super) fn undo_removal(&mut self, id: &str, video_id: &str) -> bool {
        let others = match &self.undo {
            Some(Undo::Removal { rows, .. }) if self.removal_pending(id, video_id) => {
                items(rows).into_iter().filter(|(v, _)| v != video_id).collect::<Vec<_>>()
            }
            _ => return false,
        };
        self.undo();
        if !others.is_empty() {
            self.lists.out_again(id, &others);
            self.after_put_back(id);
            self.backend.request(Req::RemoveFromPlaylist { playlist_id: id.to_owned(), items: others });
        }
        true
    }

    /// Settled before playlist `id` changes order: rows put back go by the rows near them.
    pub(super) fn settle_removal(&mut self, id: &str) {
        if matches!(&self.undo, Some(Undo::Removal { id: p, .. }) if p == id) {
            self.settle();
        }
    }

    /// Playlist `id` waits to be deleted: a library load still listing it leaves it out.
    pub(super) fn deleting_soon(&self, id: &str) -> bool {
        self.deleting() == Some(id)
    }

    /// The playlist waiting to be deleted, if one is.
    pub(super) fn deleting(&self) -> Option<&str> {
        match &self.undo {
            Some(Undo::Delete { id, .. }) => Some(id),
            _ => None,
        }
    }

    pub(super) fn undo(&mut self) {
        let Some(undo) = self.undo.take() else { return };
        match undo {
            Undo::Queue(_) if self.jam.guest() => self.toast(crate::tr!("jam-host-only-queue")),
            // It was the queue here, not the phone's.
            Undo::Queue(_) if self.queue_is_phones() => self.toast(crate::tr!("status-queue-changed")),
            Undo::Queue(saved) => {
                let source = &self.queue_source;
                let playing_it = |id: &str| id == HISTORY_LIST || matches!(source, Some(Target::Playlist(p)) if p == id);
                let Some(go_on) = self.queue.restore(saved, playing_it) else {
                    return self.toast(crate::tr!("status-queue-changed"));
                };
                // Its load ended or gave way to another meanwhile: nothing more comes.
                let live = self.queue.fill.as_ref().is_some_and(|f| match f.id.as_str() {
                    HISTORY_LIST => self.history_queue.as_ref().is_some_and(|(load, pages)| *load == f.load && pages.more()),
                    id => self.receiving(id) && self.opened(id).is_some_and(|o| o.load == f.load),
                });
                if !live {
                    self.queue.fill = None;
                }
                super::jam::queue_came_back(self);
                self.toast = None;
                if go_on {
                    self.next();
                } else {
                    self.prefetch_next();
                }
            }
            Undo::Unlike { liked, was, .. } => {
                self.toast = None;
                for id in &liked {
                    self.ratings.confirm(id, crate::ytm::SongRating::Like);
                }
                self.liked.extend(liked);
                self.lists.unlike_undone(was);
                self.after_put_back(LIKED_MUSIC);
            }
            Undo::Removal { id, rows } => {
                self.toast = None;
                // Unticked in the Add to playlist dialog, still open: ticked again.
                if let Some(super::Dialog::PickPlaylist { tracks, ticks, .. }) = &mut self.dialog
                    && tracks.first().is_some_and(|x| rows.iter().any(|t| t.track.id == x.id))
                {
                    ticks.put_back(&id);
                }
                self.lists.put_back(&id, rows);
                self.after_put_back(&id);
            }
            Undo::Delete { card, .. } => {
                self.toast = None;
                match (self.playlist_cards(), card) {
                    (Some(cards), Some((i, card))) => cards.insert(i.min(cards.len()), card),
                    // Not among the cards shown: it comes back with the library.
                    _ => self.request_library(),
                }
            }
            Undo::Added { track, playlist } => {
                self.toast = None;
                // The mini player has no room for the dialog.
                if self.mini.busy() {
                    self.apply(super::Action::Mini(false));
                }
                self.pick_playlist(vec![track], Some(playlist));
            }
            Undo::RemoveFromLibrary { target, album_id, card, rows, after_removal } => {
                self.toast = None;
                // Removed again while an earlier removal is on its way: saved after that one,
                // or now if YouTube Music took that one already.
                let same = self.same_removal(&target);
                if let Some(save) = self.library_removals.undo_removal(&target, same, after_removal) {
                    self.backend.request(Req::SaveToLibrary { target: save, save: true });
                }
                self.put_back_library(&target, LibraryTaken { album_id, card, rows });
            }
            Undo::SongSound(songs) => {
                self.toast = None;
                self.songs_put_back(songs);
            }
        }
    }

    /// The playlists the sidebar and Library show: the library's, or last launch's.
    pub(super) fn playlist_cards(&mut self) -> Option<&mut Vec<Card>> {
        self.library.as_mut().map(|l| &mut l.playlists).or(self.sidebar_cache.as_mut())
    }

    /// Rows came back into `list`: its count, and picks (by row number) on its page.
    fn after_put_back(&mut self, list: &str) {
        self.sync_card_count(list);
        if self.page_list() == Some(list) {
            self.selection.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoing_an_unlike_likes_again_the_versions_it_took_away() {
        let stand_ins = HashMap::from([("audio".to_owned(), "video".to_owned()), ("other".to_owned(), "its-video".to_owned())]);
        let liked = |id: &str| id != "other";
        assert_eq!(liked_before(["audio", "other", "plain"], Some(&stand_ins), liked), ["audio", "video", "plain"]);
        assert_eq!(liked_before(["audio", "plain"], None, liked), ["audio", "plain"]);
    }

    #[test]
    fn a_song_waiting_on_its_library_removal_is_the_same_song_from_any_page() {
        let song = |id: &str, title: &str, album: Option<&str>| {
            Target::Song(Track {
                id: id.into(),
                title: title.into(),
                album: album.map(|a| crate::model::Link { name: a.into(), id: Some(format!("MPRE{a}")) }),
                ..Default::default()
            })
        };
        // Removed from Library › Songs, saved again from an album page that lists it with more.
        assert!(same_library_item(&song("v1", "Song", None), &song("v1", "Song (Remastered)", Some("Album"))));
        assert!(!same_library_item(&song("v1", "Song", None), &song("v2", "Song", None)));
        let playlist = |id: &str| Target::Playlist(id.into());
        assert!(same_library_item(&playlist("PL1"), &playlist("PL1")));
        assert!(!same_library_item(&playlist("PL1"), &Target::Album("PL1".into())));
    }

    #[test]
    fn settling_library_removal_sends_save_false() {
        let target = Target::Playlist("PL123".to_owned());
        let undo = Undo::RemoveFromLibrary { target: Box::new(target.clone()), album_id: None, card: None, rows: Vec::new(), after_removal: false };
        assert!(matches!(undo.into_req(), Some(Req::SaveToLibrary { target: t, save: false }) if t == target));
    }

    fn song(id: &str) -> Target {
        Target::Song(Track { id: id.into(), title: id.into(), ..Default::default() })
    }

    fn card(id: &str) -> Card {
        Card { title: id.into(), subtitle: String::new(), thumbs: vec![], target: Target::Playlist(id.into()), round: false, links: vec![], album: None, album_explicit: false }
    }

    #[test]
    fn saved_again_while_its_removal_is_on_its_way_it_is_saved_once_the_removal_is_answered() {
        let removed = song("resave01");
        let same = |t: &Target| {
            let t = t.clone();
            move |pending: &Target, _: Option<&str>| same_library_item(pending, &t)
        };
        let mut removals = LibraryRemovals::default();
        removals.sent(removed.clone(), LibraryTaken::default());
        // Saved again from another page, which carries more of the song.
        let again = Target::Song(Track { id: "resave01".into(), title: "Song (Remastered)".into(), ..Default::default() });
        assert!(removals.save_again(&again, same(&again)).is_some(), "its removal is on its way");
        assert!(removals.save_again(&song("other"), same(&song("other"))).is_none());
        // Not sent now: only once the removal is answered, so it can't land first.
        assert_eq!(removals.answered(&removed, true), Answered::Save(again.clone()));
        assert_eq!(removals.answered(&removed, true), Answered::Unknown, "answered once");

        // The removal failed: it's still saved, and was put back when saved again.
        removals.sent(removed.clone(), LibraryTaken::default());
        removals.save_again(&again, same(&again));
        assert_eq!(removals.answered(&removed, false), Answered::Done);

        // Removed again before the first removal was answered: no save after it.
        removals.sent(removed.clone(), LibraryTaken::default());
        removals.save_again(&again, same(&again));
        assert!(removals.remove_again(same(&removed)));
        assert_eq!(removals.answered(&removed, true), Answered::Done);
        assert!(!removals.remove_again(same(&removed)), "none on its way");
    }

    #[test]
    fn undoing_a_removal_made_again_after_the_first_went_through_saves_it_again() {
        let removed = song("reundo01");
        let same = |t: &Target| {
            let t = t.clone();
            move |pending: &Target, _: Option<&str>| same_library_item(pending, &t)
        };
        let mut removals = LibraryRemovals::default();
        // Removed, saved again while that's on its way, and removed again (a new Undo).
        removals.sent(removed.clone(), LibraryTaken::default());
        removals.save_again(&removed, same(&removed));
        let after_removal = removals.remove_again(same(&removed));
        assert!(after_removal);
        // The first removal went through before Undo: YouTube Music doesn't have it now.
        assert_eq!(removals.answered(&removed, true), Answered::Done);
        assert_eq!(removals.undo_removal(&removed, same(&removed), after_removal), Some(removed.clone()), "saved again now");

        // Undo before the first removal is answered: saved once it is, not now.
        removals.sent(removed.clone(), LibraryTaken::default());
        removals.save_again(&removed, same(&removed));
        let after_removal = removals.remove_again(same(&removed));
        assert_eq!(removals.undo_removal(&removed, same(&removed), after_removal), None);
        assert_eq!(removals.answered(&removed, true), Answered::Save(removed.clone()));

        // A plain removal's Undo sends nothing: it never left.
        assert_eq!(removals.undo_removal(&removed, same(&removed), false), None);
    }

    #[test]
    fn a_removal_made_again_after_the_first_went_through_sends_nothing_when_its_undo_goes() {
        let removed = song("reexpire01");
        let same = |t: &Target| {
            let t = t.clone();
            move |pending: &Target, _: Option<&str>| same_library_item(pending, &t)
        };
        let mut removals = LibraryRemovals::default();
        removals.sent(removed.clone(), LibraryTaken::default());
        removals.save_again(&removed, same(&removed));
        let after_removal = removals.remove_again(same(&removed));
        // The first removal went through, then the second Undo goes: YouTube Music has it out.
        assert_eq!(removals.answered(&removed, true), Answered::Done);
        assert!(!removals.expired(removed.clone(), LibraryTaken::default(), same(&removed), after_removal), "no second save: false");
        assert_eq!(removals.answered(&removed, true), Answered::Unknown, "nothing kept as on its way");

        // The first still on its way when the second Undo goes: this one is sent too.
        removals.sent(removed.clone(), LibraryTaken::default());
        removals.save_again(&removed, same(&removed));
        let after_removal = removals.remove_again(same(&removed));
        assert!(removals.expired(removed.clone(), LibraryTaken::default(), same(&removed), after_removal));

        // A plain removal is always sent.
        let mut removals = LibraryRemovals::default();
        assert!(removals.expired(removed.clone(), LibraryTaken::default(), same(&removed), false));
    }

    #[test]
    fn a_first_removal_failing_while_the_second_undo_is_open_takes_that_undo_back() {
        let removed = song("refail01");
        let mut undo = Some(Undo::RemoveFromLibrary {
            target: Box::new(removed.clone()),
            album_id: None,
            card: None,
            rows: Vec::new(),
            after_removal: true,
        });
        // Another item's failure leaves it standing.
        assert!(removed_again(&mut undo, &song("other")).is_none());
        assert!(undo.is_some());
        // Its own: the Undo is gone, so the error toast settles nothing into a second removal.
        let (target, _) = removed_again(&mut undo, &removed).expect("its Undo is taken back");
        assert_eq!(target, removed);
        assert!(undo.is_none(), "nothing left to send");

        // An album removed again by its album page's playlist.
        let mut undo = Some(Undo::RemoveFromLibrary {
            target: Box::new(Target::Playlist("OLAK1".into())),
            album_id: Some("MPRE1".into()),
            card: None,
            rows: Vec::new(),
            after_removal: true,
        });
        assert!(removed_again(&mut undo, &Target::Album("MPRE1".into())).is_some());
        assert!(undo.is_none());
    }

    #[test]
    fn a_card_listed_again_meanwhile_is_not_put_back_twice() {
        let lists = &mut Lists::default();
        let playlist = Target::Playlist("PLtwice".into());
        // A library load meanwhile lists it again, where YouTube Music has it.
        let mut sidebar = vec![card("PL0"), card("PLtwice"), card("PL2")];
        let taken = LibraryTaken { album_id: None, card: Some((0, Box::new(card("PLtwice")))), rows: vec![] };
        let done = put_back_library(lists, None, Some(&mut sidebar), &playlist, taken);
        assert_eq!(done, PutBack::default());
        assert_eq!(sidebar.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["PL0", "PLtwice", "PL2"]);
    }

    #[test]
    fn a_failed_library_removal_puts_back_what_it_took_out_without_a_reload() {
        use super::super::lists::tests::{ids, library_songs};
        // A song: its row in Library › Songs, where it was.
        let mut lists = library_songs(&["a", "libundo01", "b"]);
        let removed = song("libundo01");
        let rows = lists::take_song(lists.collection_mut(LIBRARY_SONGS).unwrap(), "libundo01");
        saved::set_removing_song("libundo01", true);
        let mut removals = LibraryRemovals::default();
        removals.sent(removed.clone(), LibraryTaken { album_id: None, card: None, rows });
        assert_eq!(ids(&lists, LIBRARY_SONGS), ["a", "b"]);
        let Answered::PutBack(taken) = removals.answered(&removed, false) else { panic!("its rows are kept") };
        let done = put_back_library(&mut lists, None, None, &removed, taken);
        assert_eq!(done, PutBack { songs: true, ..PutBack::default() }, "no reload");
        assert_eq!(ids(&lists, LIBRARY_SONGS), ["a", "libundo01", "b"]);
        assert!(!saved::removing_song("libundo01"));

        // A playlist: its card in the sidebar, where it was.
        let playlist = Target::Playlist("PLundo".into());
        let mut sidebar = vec![card("PL0"), card("PL2")];
        removals.sent(playlist.clone(), LibraryTaken { album_id: None, card: Some((1, Box::new(card("PLundo")))), rows: vec![] });
        let Answered::PutBack(taken) = removals.answered(&playlist, false) else { panic!("its card is kept") };
        let done = put_back_library(&mut lists, None, Some(&mut sidebar), &playlist, taken);
        assert_eq!(done, PutBack::default(), "no reload");
        assert_eq!(sidebar.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["PL0", "PLundo", "PL2"]);

        // It went through: nothing to put back.
        removals.sent(playlist.clone(), LibraryTaken::default());
        assert_eq!(removals.answered(&playlist, true), Answered::Done);
    }
}
