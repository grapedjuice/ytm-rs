//! Undo for what has no button to take it back: songs out of the queue, the queue
//! cleared, songs out of your playlist, a like taken away, a playlist deleted. The toast
//! saying so has the Undo (Ctrl+Z too, while it shows). YouTube Music is only told once
//! the toast goes, the next one comes or the app closes: until then it's all here, and
//! Undo just puts it back as it was.

use crate::backend::{Req, UnlikeVersions};
use crate::model::{Card, Target, Track};

use super::lists::{LIKED_MUSIC, Taken, Unliked};
use super::{App, LibTab, Page, queue};

/// Queue state before taking a song out of the playing playlist, for Undo.
pub struct QueueUndo {
    pub saved: queue::Saved,
    pub was_current: bool,
    pub source: Option<Target>,
}

pub enum Undo {
    Queue(queue::Saved),
    /// The exact uploads being unrated, their prior liked state and rows, and the request.
    Unlike { targets: Vec<String>, liked: Vec<String>, was: Unliked, send: Box<Req> },
    /// Rows taken out of a playlist, and the queue before when taken from the player or queue.
    Removal { id: String, rows: Vec<Taken>, queue: Option<QueueUndo> },
    /// A playlist deleted, and its card with its place in the library.
    Delete { id: String, card: Option<(usize, Card)> },
}

impl Undo {
    /// What tells YouTube Music, now that it stands.
    fn into_req(self) -> Option<Req> {
        match self {
            Undo::Queue(_) => None,
            Undo::Unlike { send, .. } => Some(*send),
            Undo::Removal { id, rows, .. } => Some(Req::RemoveFromPlaylist { items: items(&rows), playlist_id: id }),
            Undo::Delete { id, .. } => Some(Req::DeletePlaylist(id)),
        }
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
        let liked = tracks.iter().filter(|t| self.liked.contains(&t.id)).map(|t| t.id.clone()).collect();
        let was = self.lists.unliking(&tracks);
        self.set_liked(&tracks, false);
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
        let Some(Undo::Unlike { targets, .. }) = self.undo.take() else { return };
        // Its toast's Undo has nothing left to take back.
        self.toast = None;
        let (keep, rest): (Vec<_>, Vec<_>) = targets.into_iter().partition(|id| rated(id));
        if rest.is_empty() {
            return;
        }
        self.confirm_unliked(&rest);
        let versions = UnlikeVersions { keep: keep.into_iter().collect(), ..Default::default() };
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
        if let Some(Undo::Removal { id: p, rows, .. }) = &self.undo && p == id {
            self.lists.edits.remove(id, &items(rows));
        }
    }

    /// Whether the Undo standing is for song `video_id` taken out of playlist `id`.
    pub(super) fn removal_pending(&self, id: &str, video_id: &str) -> bool {
        matches!(&self.undo, Some(Undo::Removal { id: p, rows, .. }) if p == id && rows.iter().any(|r| r.track.id == video_id))
    }

    /// Settled before playlist `id` changes order: rows put back go by the rows near them.
    pub(super) fn settle_removal(&mut self, id: &str) {
        if matches!(&self.undo, Some(Undo::Removal { id: p, .. }) if p == id) {
            self.settle();
        }
    }

    /// Playlist `id` waits to be deleted: a library load still listing it leaves it out.
    pub(super) fn deleting_soon(&self, id: &str) -> bool {
        matches!(&self.undo, Some(Undo::Delete { id: d, .. }) if d == id)
    }

    pub(super) fn undo(&mut self) {
        let Some(undo) = self.undo.take() else { return };
        match undo {
            Undo::Queue(_) if self.jam.guest() => self.toast(crate::tr!("jam-host-only-queue")),
            Undo::Queue(saved) => {
                if !self.restore_queue(saved) {
                    return self.toast(crate::tr!("status-queue-changed"));
                }
                self.toast = None;
            }
            Undo::Unlike { liked, was, .. } => {
                self.toast = None;
                self.liked.extend(liked);
                self.lists.unlike_undone(was);
                self.after_put_back(LIKED_MUSIC);
            }
            Undo::Removal { id, rows, queue } => {
                self.toast = None;
                // Unticked in the Add to playlist dialog, still open: ticked again.
                if let Some(super::Dialog::PickPlaylist { tracks, ticks, .. }) = &mut self.dialog
                    && tracks.first().is_some_and(|x| rows.iter().any(|t| t.track.id == x.id))
                {
                    ticks.put_back(&id);
                }
                let was_current = queue.as_ref().is_some_and(|q| q.was_current);
                let restore = queue.filter(|_| !self.jam.guest()).map(|q| (q.saved, q.source));
                let restored = undo_removal_state(&mut self.lists, &mut self.queue, &mut self.queue_source, &id, rows, restore);
                self.after_put_back(&id);
                if let Some(go_on) = restored {
                    self.finish_queue_restore(was_current, go_on);
                }
            }
            Undo::Delete { card, .. } => {
                self.toast = None;
                match (self.playlist_cards(), card) {
                    (Some(cards), Some((i, card))) => cards.insert(i.min(cards.len()), card),
                    // Not among the cards shown: it comes back with the library.
                    _ => self.request_library(),
                }
            }
        }
    }

    /// Put the queue back as it was before a removal or clear, if nothing changed it since.
    fn restore_queue(&mut self, saved: queue::Saved) -> bool {
        let Some(go_on) = self.queue.restore(saved, |id| matches!(&self.queue_source, Some(Target::Playlist(p)) if p == id)) else {
            return false;
        };
        self.finish_queue_restore(false, go_on);
        true
    }

    fn finish_queue_restore(&mut self, was_current: bool, go_on: bool) {
        // Its load ended or gave way to another meanwhile: nothing more comes.
        let live = self.queue.fill.as_ref().is_some_and(|f| self.receiving(&f.id) && self.opened(&f.id).is_some_and(|o| o.load == f.load));
        if !live {
            self.queue.fill = None;
        }
        super::jam::queue_came_back(self);
        if was_current {
            self.play_current();
        } else if go_on {
            self.next();
        } else {
            self.prefetch_next();
        }
    }

    /// The playlists the sidebar and Library show: the library's, or last launch's.
    fn playlist_cards(&mut self) -> Option<&mut Vec<Card>> {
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

/// Restore the removed playlist rows and, when `restore` is given and the queue has not
/// changed since, restore the queue and its source too.
fn undo_removal_state(
    lists: &mut super::lists::Lists,
    queue: &mut queue::Queue,
    queue_source: &mut Option<Target>,
    id: &str,
    rows: Vec<Taken>,
    restore: Option<(queue::Saved, Option<Target>)>,
) -> Option<bool> {
    lists.put_back(id, rows);
    let (saved, source) = restore?;
    let playing_source = queue_source.as_ref().or(source.as_ref());
    let go_on = queue.restore(saved, |p| matches!(playing_source, Some(Target::Playlist(s)) if s == p))?;
    if queue_source.is_none() {
        *queue_source = source;
    }
    Some(go_on)
}

#[cfg(test)]
mod tests {
    use super::{items, undo_removal_state};
    use super::super::Repeat;
    use super::super::lists::{Lists, taken};
    use super::super::queue::{Queue, RemovedTrack};
    use crate::backend::Collection;
    use crate::model::{Target, Track};

    fn track(id: &str) -> Track {
        Track { id: id.into(), title: id.into(), artists: vec![], ..Default::default() }
    }

    fn playlist(id: &str, rows: &[(&str, Option<&str>)]) -> Collection {
        Collection {
            id: id.into(),
            is_album: false,
            save_id: None,
            mix: None,
            title: String::new(),
            subtitle: String::new(),
            artists: vec![],
            description: None,
            thumbs: vec![],
            tracks: rows.iter().map(|(v, _)| track(v)).collect(),
            set_ids: rows.iter().map(|(_, s)| s.map(str::to_owned)).collect(),
            count: Some(rows.len() as u64),
            owned: true,
            sorts: Vec::new(),
        }
    }

    #[test]
    fn undo_removal_with_stale_queue_still_restores_playlist() {
        let mut lists = Lists::default();
        let load = lists.load("PL1", false, false).unwrap().load;
        lists.arrived(load, playlist("PL1", &[("a", Some("set1")), ("b", Some("set2"))]), false, &[]);

        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![track("a"), track("b")], 0, None));
        let mut source = Some(Target::Playlist("PL1".into()));
        let (saved, outcome) = q.remove_at(0).unwrap();
        assert_eq!(outcome, RemovedTrack::Advanced);
        let c = lists.collection_mut("PL1").unwrap();
        let rows = taken(c, &[0]);
        c.remove_rows(&[0]);
        lists.edits.remove("PL1", &items(&rows));

        // Queue changes before Undo: queue restore declines, playlist row still comes back.
        q.play_next(track("x"));
        assert_eq!(undo_removal_state(&mut lists, &mut q, &mut source, "PL1", rows, Some((saved, Some(Target::Playlist("PL1".into()))))), None);
        assert_eq!(lists.get("PL1").unwrap().c.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(q.entries.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), ["b", "x"]);
    }

    #[test]
    fn undo_removal_of_only_track_restores_playlist_queue_and_source() {
        let mut lists = Lists::default();
        let load = lists.load("PL1", false, false).unwrap().load;
        lists.arrived(load, playlist("PL1", &[("a", Some("set1"))]), false, &[]);

        let mut q = Queue::new(Repeat::Off);
        assert!(q.replace(vec![track("a")], 0, None));
        let prev_source = Some(Target::Playlist("PL1".into()));
        let mut source = None;
        let (saved, outcome) = q.remove_at(0).unwrap();
        assert_eq!(outcome, RemovedTrack::Emptied);
        let c = lists.collection_mut("PL1").unwrap();
        let rows = taken(c, &[0]);
        c.remove_rows(&[0]);
        lists.edits.remove("PL1", &items(&rows));

        assert_eq!(undo_removal_state(&mut lists, &mut q, &mut source, "PL1", rows, Some((saved, prev_source.clone()))), Some(false));
        assert_eq!(lists.get("PL1").unwrap().c.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a"]);
        assert_eq!(q.entries.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), ["a"]);
        assert_eq!(q.index, Some(0));
        assert_eq!(source, prev_source);
    }
}

