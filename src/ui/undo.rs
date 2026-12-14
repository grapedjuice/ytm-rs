//! Undo for what has no button to take it back: songs out of the queue, the queue
//! cleared, songs out of your playlist, a like taken away, a playlist deleted. The toast
//! saying so has the Undo (Ctrl+Z too, while it shows). YouTube Music is only told once
//! the toast goes, the next one comes or the app closes: until then it's all here, and
//! Undo just puts it back as it was.

use std::collections::HashMap;

use crate::backend::{Req, UnlikeVersions};
use crate::model::{Card, Target, Track};

use super::lists::{self, LIBRARY_SONGS, LIKED_MUSIC, Taken, Unliked};
use super::{App, LibTab, Page, queue, saved};

pub enum Undo {
    Queue(queue::Saved),
    /// The exact uploads being unrated, their prior liked state and rows, and the request.
    Unlike { targets: Vec<String>, liked: Vec<String>, was: Unliked, send: Box<Req> },
    /// Rows taken out of a playlist.
    Removal { id: String, rows: Vec<Taken> },
    /// A playlist deleted, and its card with its place in the library.
    Delete { id: String, card: Option<(usize, Card)> },
    /// A song, album or playlist removed from the library.
    RemoveFromLibrary {
        target: Box<Target>,
        /// The album's browse id when removing an album (directly or via its `save_id` playlist).
        album_id: Option<String>,
        /// Its card and place in `library.albums` or `library.playlists` (or `sidebar_cache`).
        card: Option<(usize, Box<Card>)>,
        /// Rows taken out of `LIBRARY_SONGS` when removing a song.
        rows: Vec<Taken>,
    },
}

impl Undo {
    /// What tells YouTube Music, now that it stands.
    fn into_req(self) -> Option<Req> {
        match self {
            Undo::Queue(_) => None,
            Undo::Unlike { send, .. } => Some(*send),
            Undo::Removal { id, rows } => Some(Req::RemoveFromPlaylist { items: items(&rows), playlist_id: id }),
            Undo::Delete { id, .. } => Some(Req::DeletePlaylist(id)),
            Undo::RemoveFromLibrary { target, .. } => Some(Req::SaveToLibrary { target: *target, save: false }),
        }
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
        // A song removed from the library stays shown as removed until YouTube Music answers.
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
            Undo::RemoveFromLibrary { target: Box::new(target), album_id, card, rows },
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
    /// already: what it lists comes back with a reload.
    pub(super) fn library_removal_failed(&mut self, target: &Target, error: String) {
        match target {
            Target::Song(t) => {
                saved::set_removing_song(&t.id, false);
                if self.lists.known(LIBRARY_SONGS) {
                    self.load_list(LIBRARY_SONGS, false, true);
                }
            }
            Target::Album(id) => saved::set_album(id, true),
            Target::Playlist(_) | Target::Artist(_) => {}
        }
        // Its card, and which albums are saved.
        self.request_library();
        self.toast(error);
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
        if same_library_item(pending, target) {
            return true;
        }
        match (target, album_id.as_deref()) {
            (Target::Album(id), Some(aid)) => id == aid,
            (Target::Playlist(save_id), Some(aid)) => self.album_id_for_save(save_id).as_deref() == Some(aid),
            _ => false,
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
            Undo::Queue(saved) => {
                let source = &self.queue_source;
                let Some(go_on) = self.queue.restore(saved, |id| matches!(source, Some(Target::Playlist(p)) if p == id)) else {
                    return self.toast(crate::tr!("status-queue-changed"));
                };
                // Its load ended or gave way to another meanwhile: nothing more comes.
                let live = self.queue.fill.as_ref().is_some_and(|f| self.receiving(&f.id) && self.opened(&f.id).is_some_and(|o| o.load == f.load));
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
            Undo::RemoveFromLibrary { target, album_id, card, rows } => {
                self.toast = None;
                match *target {
                    Target::Song(t) => {
                        saved::set_removing_song(&t.id, false);
                        if !rows.is_empty() {
                            self.lists.put_back(LIBRARY_SONGS, rows);
                            self.after_put_back(LIBRARY_SONGS);
                        } else if self.lists.known(LIBRARY_SONGS) {
                            // Loaded since and left out of it: it comes back with a reload.
                            self.load_list(LIBRARY_SONGS, false, true);
                        }
                    }
                    Target::Album(_) | Target::Playlist(_) => {
                        if let Some(aid) = album_id {
                            saved::set_album(&aid, true);
                            match (self.library.as_mut().map(|l| &mut l.albums), card) {
                                (Some(albums), Some((i, card))) => albums.insert(i.min(albums.len()), *card),
                                _ => self.request_library(),
                            }
                        } else {
                            match (self.playlist_cards(), card) {
                                (Some(cards), Some((i, card))) => cards.insert(i.min(cards.len()), *card),
                                _ => self.request_library(),
                            }
                        }
                    }
                    Target::Artist(_) => {}
                }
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
        let undo = Undo::RemoveFromLibrary { target: Box::new(target.clone()), album_id: None, card: None, rows: Vec::new() };
        assert!(matches!(undo.into_req(), Some(Req::SaveToLibrary { target: t, save: false }) if t == target));
    }
}
