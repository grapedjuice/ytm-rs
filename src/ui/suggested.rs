//! The "Suggested songs" section under one of your own playlists: the songs YouTube
//! Music offers for it, each with a + that adds it, and Refresh for the next batch.

use std::collections::{HashMap, HashSet};

use egui::{Align, Layout, RichText, Ui, vec2};

use super::pages::Rows;
use super::{Action, App, widgets};
use crate::backend::Req;
use crate::model::Track;
use crate::theme::{self, icon};
use crate::ytm::{Duplicates, SuggestedSongs};

/// Playlists whose suggestions are kept; past this the finished ones are dropped.
const MAX_LISTS: usize = 32;
/// How long a failed or unanswered ask waits before it is made again (seconds).
const RETRY_AFTER: f64 = 60.0;
/// Rows held for the section while its first batch is on its way (a batch is about 7).
const PLACEHOLDER_ROWS: usize = 5;

enum Entry {
    Loading(f64),
    Failed(f64),
    Ready(Ready),
}

struct Ready {
    tracks: Vec<Track>,
    /// The token that asks for the next batch.
    next: Option<String>,
    refreshing: bool,
    /// When the pending refresh was sent; one that never answers is given up on.
    refresh_at: f64,
    /// Added to the playlist from here: they leave the list.
    added: HashSet<String>,
}

impl Ready {
    fn open(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|t| !self.added.contains(&t.id))
    }
}

/// The suggestions of each own playlist opened this run, by playlist id.
#[derive(Default)]
pub(super) struct State {
    lists: HashMap<String, Entry>,
}

impl State {
    /// The account changed: these were the last one's.
    pub(super) fn clear(&mut self) {
        self.lists.clear();
    }

    /// The first batch of playlist `id`, asked for once (again after a while if it failed).
    fn want(&mut self, id: &str, now: f64) -> Option<Req> {
        match self.lists.get(id) {
            Some(Entry::Failed(at) | Entry::Loading(at)) if now - at > RETRY_AFTER => {}
            Some(_) => return None,
            None => {}
        }
        if self.lists.len() >= MAX_LISTS {
            self.lists.retain(|k, e| k == id || matches!(e, Entry::Loading(_)));
        }
        self.lists.insert(id.to_owned(), Entry::Loading(now));
        Some(Req::Suggestions { playlist_id: id.to_owned(), refresh: None })
    }

    /// Gives up on a refresh that never answered, so Refresh can be pressed again.
    fn expire(&mut self, id: &str, now: f64) {
        if let Some(Entry::Ready(r)) = self.lists.get_mut(id)
            && r.refreshing
            && now - r.refresh_at > RETRY_AFTER
        {
            r.refreshing = false;
        }
    }

    fn refresh(&mut self, id: &str, now: f64) -> Option<Req> {
        let Some(Entry::Ready(r)) = self.lists.get_mut(id) else { return None };
        let token = r.next.clone().filter(|_| !r.refreshing)?;
        r.refreshing = true;
        r.refresh_at = now;
        Some(Req::Suggestions { playlist_id: id.to_owned(), refresh: Some(token) })
    }

    pub(super) fn on_resp(&mut self, id: &str, batch: Option<SuggestedSongs>, now: f64) {
        match (batch, self.lists.get_mut(id)) {
            (Some(b), old) => {
                // What was added from here stays gone, even if a later batch offers it again.
                let added = match old {
                    Some(Entry::Ready(r)) => std::mem::take(&mut r.added),
                    _ => HashSet::new(),
                };
                self.lists.insert(id.to_owned(), Entry::Ready(Ready { tracks: b.tracks, next: b.next, refreshing: false, refresh_at: 0.0, added }));
            }
            // A failed Refresh keeps the songs on offer, and can be pressed again.
            (None, Some(Entry::Ready(r))) => r.refreshing = false,
            (None, _) => {
                self.lists.insert(id.to_owned(), Entry::Failed(now));
            }
        }
    }
}

fn heading(ui: &mut Ui, refresh: Option<bool>) -> bool {
    ui.add_space(30.0);
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("ui-suggested-songs")).font(theme::bold(20.0)).color(theme::text()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(can) = refresh
                && widgets::pill(ui, tr!("ui-suggested-refresh"), None, false).clicked()
            {
                clicked = can;
            }
        });
    });
    ui.add_space(6.0);
    clicked
}

/// Below the playlist's songs, so what loads here never moves anything above it.
pub(super) fn section(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
    if let Some(req) = app.suggested.want(id, now) {
        app.backend.request(req);
    }
    app.suggested.expire(id, now);
    let rows = Rows::new(app, now);
    let Some(Entry::Ready(ready)) = app.suggested.lists.get(id) else {
        if matches!(app.suggested.lists.get(id), Some(Entry::Loading(_))) {
            heading(ui, None);
            widgets::skeleton_rows(ui, now, PLACEHOLDER_ROWS);
        }
        return;
    };
    let (can_refresh, refreshing) = (ready.next.is_some() && !ready.refreshing, ready.refreshing);
    // YouTube Music had none for it: no section at all.
    if ready.open().next().is_none() && !can_refresh && !refreshing {
        return;
    }
    let refresh = heading(ui, (can_refresh || refreshing).then_some(can_refresh));
    let (mut add, mut play) = (None, None);
    let height = widgets::row_height(ui);
    // A refresh swaps the whole batch, so its placeholder takes the old rows' place (same
    // count, nothing below moves) instead of sitting under songs about to go.
    if refreshing {
        widgets::skeleton_rows(ui, now, ready.open().count().max(1));
    }
    for (i, t) in ready.open().enumerate().filter(|_| !refreshing) {
        ui.push_id(("suggested", &t.id), |ui| {
            let o = rows.opts(&app.liked, t, None, false);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 46.0).max(1.0);
                let resp = ui.allocate_ui_with_layout(vec2(w, height), Layout::top_down(Align::Min), |ui| widgets::track_row(ui, t, &o, &mut app.actions)).inner;
                if resp.clicked() {
                    play = Some(i);
                }
                if widgets::icon_button(ui, icon::LIST_PLUS, 18.0, tr!("ui-suggested-add"), false).clicked() {
                    add = Some(i);
                }
            });
        });
    }
    if let Some(i) = play {
        app.actions.push(Action::Play(ready.open().cloned().collect(), i));
    }
    let added = add.and_then(|i| ready.open().nth(i).cloned());
    if let Some(t) = added {
        if let Some(Entry::Ready(r)) = app.suggested.lists.get_mut(id) {
            r.added.insert(t.id.clone());
        }
        app.add_to_playlist(id.to_owned(), std::slice::from_ref(&t), Duplicates::Skip, false);
    }
    if refresh && let Some(req) = app.suggested.refresh(id, now) {
        app.backend.request(req);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(ids: &[&str], next: Option<&str>) -> SuggestedSongs {
        let track = |id: &str| Track { id: id.to_owned(), title: format!("Song {id}"), ..Default::default() };
        SuggestedSongs { tracks: ids.iter().map(|id| track(id)).collect(), next: next.map(str::to_owned) }
    }

    fn open(s: &State, id: &str) -> Vec<String> {
        let Some(Entry::Ready(r)) = s.lists.get(id) else { panic!("not ready") };
        r.open().map(|t| t.id.clone()).collect()
    }

    #[test]
    fn asks_once_refreshes_and_keeps_added_songs_gone() {
        let mut s = State::default();
        assert!(s.want("PL1", 0.0).is_some());
        assert!(s.want("PL1", 1.0).is_none(), "asked once");
        s.on_resp("PL1", Some(batch(&["a", "b"], Some("T1"))), 2.0);
        let Some(Entry::Ready(r)) = s.lists.get_mut("PL1") else { panic!("not ready") };
        r.added.insert("a".to_owned());
        assert_eq!(open(&s, "PL1"), ["b"]);
        let Some(Req::Suggestions { refresh: Some(t), .. }) = s.refresh("PL1", 0.0) else { panic!("no refresh") };
        assert_eq!(t, "T1");
        assert!(s.refresh("PL1", 0.0).is_none(), "one refresh at a time");
        s.on_resp("PL1", Some(batch(&["a", "c"], None)), 3.0);
        assert_eq!(open(&s, "PL1"), ["c"]);
        assert!(s.refresh("PL1", 0.0).is_none(), "no token, no refresh");
    }

    #[test]
    fn a_refresh_that_never_answers_is_given_up() {
        let mut s = State::default();
        s.want("PL1", 0.0);
        s.on_resp("PL1", Some(batch(&["a"], Some("T1"))), 1.0);
        assert!(s.refresh("PL1", 2.0).is_some());
        s.expire("PL1", 30.0);
        assert!(s.refresh("PL1", 30.0).is_none(), "still waiting");
        s.expire("PL1", 2.0 + RETRY_AFTER + 1.0);
        assert!(s.refresh("PL1", 100.0).is_some(), "given up, so Refresh works again");
    }

    #[test]
    fn a_failed_ask_is_made_again_later() {
        let mut s = State::default();
        s.want("PL1", 0.0);
        s.on_resp("PL1", None, 1.0);
        assert!(s.want("PL1", 30.0).is_none());
        assert!(s.want("PL1", 100.0).is_some());
    }
}
