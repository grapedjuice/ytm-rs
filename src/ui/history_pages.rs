//! Listening history comes a page at a time, for the History tab as it's scrolled and for a
//! queue started from it as its songs run low. Each keeps its own place: the tab starts over
//! whenever it's opened, and the queue plays on from where it was.

use std::collections::HashSet;

use crate::model::Track;

/// A place in the history: the token for the page after it.
#[derive(Clone)]
pub struct HistoryPages {
    next: Option<String>,
    /// The tokens answered so far: one that comes back again ends the list.
    used: HashSet<String>,
    /// The songs so far: one listened to again further back isn't listed twice.
    seen: HashSet<String>,
    asked: bool,
    /// How many pages in a row had no song that could be read.
    empty: usize,
}

/// This many pages without a song end the list.
const MOST_EMPTY: usize = 3;

impl HistoryPages {
    /// After the first page, `tracks`.
    pub fn new(tracks: &[Track], next: Option<String>) -> Self {
        Self { next, used: HashSet::new(), seen: tracks.iter().map(|t| t.id.clone()).collect(), asked: false, empty: 0 }
    }

    /// Whether there's more to come.
    pub fn more(&self) -> bool {
        self.next.is_some()
    }

    /// The token to ask for the next page with, unless it's been asked for already.
    pub fn ask(&mut self) -> Option<String> {
        let token = self.next.clone().filter(|_| !self.asked)?;
        self.asked = true;
        Some(token)
    }

    /// The page `token` was for: the songs in it that are new. `None` when it isn't the page
    /// after this place.
    pub fn answer(&mut self, token: &str, tracks: &[Track], next: Option<&str>) -> Option<Vec<Track>> {
        if self.next.as_deref() != Some(token) {
            return None;
        }
        self.asked = false;
        self.used.insert(token.to_owned());
        self.empty = if tracks.is_empty() { self.empty + 1 } else { 0 };
        self.next = next.filter(|n| self.empty < MOST_EMPTY && !self.used.contains(*n)).map(str::to_owned);
        Some(tracks.iter().filter(|t| self.seen.insert(t.id.clone())).cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn songs(ids: &[&str]) -> Vec<Track> {
        ids.iter().map(|id| Track { id: (*id).into(), ..Default::default() }).collect()
    }

    fn ids(tracks: Option<Vec<Track>>) -> Vec<String> {
        tracks.unwrap().into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn pages_follow_each_other_to_the_end() {
        let mut p = HistoryPages::new(&songs(&["a", "b"]), Some("p2".into()));
        assert_eq!(p.ask().as_deref(), Some("p2"));
        assert_eq!(p.ask(), None, "it's on its way");
        assert!(p.answer("p9", &songs(&["x"]), None).is_none(), "not this list's");
        assert_eq!(ids(p.answer("p2", &songs(&["b", "c"]), Some("p3"))), ["c"]);
        // Only songs listened to again since: older ones may still follow.
        assert_eq!(p.ask().as_deref(), Some("p3"));
        assert!(p.answer("p3", &songs(&["a", "c"]), Some("p4")).unwrap().is_empty());
        assert_eq!(p.ask().as_deref(), Some("p4"));
        // A token that was used before would go round and round.
        assert_eq!(ids(p.answer("p4", &songs(&["d"]), Some("p2"))), ["d"]);
        assert!(!p.more() && p.ask().is_none());
    }

    #[test]
    fn a_page_that_failed_ends_the_list() {
        let mut p = HistoryPages::new(&songs(&["a"]), Some("p2".into()));
        p.ask();
        assert!(p.answer("p2", &[], None).unwrap().is_empty());
        assert!(!p.more());
    }

    #[test]
    fn a_page_without_songs_is_passed_but_not_forever() {
        let mut p = HistoryPages::new(&songs(&["a"]), Some("p2".into()));
        p.answer("p2", &[], Some("p3"));
        assert_eq!(ids(p.answer("p3", &songs(&["b"]), Some("p4"))), ["b"]);
        for (token, next, more) in [("p4", "p5", true), ("p5", "p6", true), ("p6", "p7", false)] {
            p.answer(token, &[], Some(next));
            assert_eq!(p.more(), more, "{token}");
        }
    }

    #[test]
    fn a_queue_keeps_its_place_as_the_tab_goes_on_without_it() {
        let mut tab = HistoryPages::new(&songs(&["a"]), Some("p2".into()));
        tab.ask();
        let mut queue = tab.clone();
        // One answer is for both.
        assert_eq!(ids(tab.answer("p2", &songs(&["b"]), Some("p3"))), ["b"]);
        assert_eq!(ids(queue.answer("p2", &songs(&["b"]), Some("p3"))), ["b"]);
        // Opened again, the tab starts over.
        tab = HistoryPages::new(&songs(&["z", "a"]), Some("new2".into()));
        assert_eq!(queue.ask().as_deref(), Some("p3"));
        assert!(tab.answer("p3", &songs(&["c"]), None).is_none());
        assert_eq!(ids(queue.answer("p3", &songs(&["c"]), None)), ["c"]);
        assert!(tab.more());
    }
}
