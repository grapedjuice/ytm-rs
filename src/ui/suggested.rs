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
/// How far below the view the section's first batch is asked for, so it's usually in by
/// the time the end of the playlist is scrolled to (points).
const LOOKAHEAD: f32 = 200.0;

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
}

impl Ready {
    /// The songs on offer: not ones the playlist has (`listed`, so one added from here, or
    /// any other way, leaves the list, and comes back if adding it failed), nor explicit
    /// ones while those are hidden.
    fn shown(&self, listed: &[Track], hide_explicit: bool) -> Vec<&Track> {
        let offered: HashSet<&str> = self.tracks.iter().map(|t| t.id.as_str()).collect();
        let have: HashSet<&str> = listed.iter().map(|t| t.id.as_str()).filter(|id| offered.contains(id)).collect();
        self.tracks.iter().filter(|t| !(hide_explicit && t.explicit) && !have.contains(t.id.as_str())).collect()
    }
}

/// The suggestions of each own playlist seen this run, by playlist id.
#[derive(Default)]
pub(super) struct State {
    lists: HashMap<String, Entry>,
    /// The request each playlist awaits: an answer to an earlier one is dropped.
    asked: HashMap<String, u64>,
    /// The token each playlist's suggestions were asked by: once its page names another
    /// (or none), they're that old page's.
    sources: HashMap<String, String>,
    generation: u64,
    /// The account (`Api::epoch`) these are for.
    epoch: u64,
}

impl State {
    /// Another account or channel: these were the last one's.
    pub(super) fn sync_account(&mut self, epoch: u64) {
        if self.epoch != epoch {
            *self = Self { generation: self.generation, epoch, ..Default::default() };
        }
    }

    /// Playlist `id`'s page now names `token`: suggestions asked by another are dropped,
    /// with their pending answer.
    fn sync_token(&mut self, id: &str, token: Option<&str>) {
        if self.sources.get(id).map(String::as_str) != token {
            self.lists.remove(id);
            self.asked.remove(id);
            self.sources.remove(id);
        }
    }

    fn ask(&mut self, id: &str, token: String, refresh: bool) -> Req {
        self.generation += 1;
        self.asked.insert(id.to_owned(), self.generation);
        Req::Suggestions { playlist_id: id.to_owned(), token, refresh, generation: self.generation, epoch: self.epoch }
    }

    /// The first batch of playlist `id`, by the `token` its page named (`None`: it offers
    /// none, and nothing is asked). Asked for once; again after a while if it failed or
    /// never answered.
    fn want(&mut self, id: &str, token: Option<&str>, now: f64) -> Option<Req> {
        match self.lists.get(id) {
            Some(Entry::Failed(at) | Entry::Loading(at)) if now - at > RETRY_AFTER => {}
            Some(_) => return None,
            None => {}
        }
        let token = token?;
        if self.lists.len() >= MAX_LISTS {
            self.lists.retain(|k, e| k == id || matches!(e, Entry::Loading(_)));
            let lists = &self.lists;
            self.asked.retain(|k, _| lists.contains_key(k));
            self.sources.retain(|k, _| lists.contains_key(k));
        }
        self.lists.insert(id.to_owned(), Entry::Loading(now));
        self.sources.insert(id.to_owned(), token.to_owned());
        Some(self.ask(id, token.to_owned(), false))
    }

    /// Gives up on a refresh that never answered, so Refresh can be pressed again; its
    /// late answer no longer counts. (A first batch that never answered is asked again by
    /// `want`, which replaces the ask; until then a late answer is still that token's.)
    fn expire(&mut self, id: &str, now: f64) {
        if let Some(Entry::Ready(r)) = self.lists.get_mut(id)
            && r.refreshing
            && now - r.refresh_at > RETRY_AFTER
        {
            r.refreshing = false;
            self.asked.remove(id);
        }
    }

    fn refresh(&mut self, id: &str, now: f64) -> Option<Req> {
        let Some(Entry::Ready(r)) = self.lists.get_mut(id) else { return None };
        let token = r.next.clone().filter(|_| !r.refreshing)?;
        r.refreshing = true;
        r.refresh_at = now;
        Some(self.ask(id, token, true))
    }

    /// The answer to request `generation`, asked as the account of `epoch`; `current` is
    /// the account's now. Only the one a playlist awaits counts.
    pub(super) fn on_resp(&mut self, id: &str, generation: u64, epoch: u64, current: u64, batch: Option<SuggestedSongs>, now: f64) {
        self.sync_account(current);
        if epoch != self.epoch || self.asked.get(id) != Some(&generation) {
            return;
        }
        self.asked.remove(id);
        match (batch, self.lists.get_mut(id)) {
            (Some(b), _) => {
                self.lists.insert(id.to_owned(), Entry::Ready(Ready { tracks: b.tracks, next: b.next, refreshing: false, refresh_at: 0.0 }));
            }
            // A failed Refresh keeps the songs on offer, and can be pressed again.
            (None, Some(Entry::Ready(r))) => r.refreshing = false,
            (None, _) => {
                self.lists.insert(id.to_owned(), Entry::Failed(now));
            }
        }
    }
}

/// Whether a section starting at `top` is in the view that ends at `bottom`, or close
/// enough below it to ask for its songs.
fn near_view(top: f32, bottom: f32) -> bool {
    top <= bottom + LOOKAHEAD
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

/// Below the playlist's songs, so what loads here never moves anything above it. Asked
/// for only once the end of the playlist is scrolled near, so opening a long playlist to
/// play it asks for nothing more.
pub(super) fn section(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
    app.suggested.sync_account(app.backend.api().epoch());
    let token = app.lists.get(id).and_then(|o| o.c.suggestions_token.as_deref());
    app.suggested.sync_token(id, token);
    if ui.is_visible()
        && near_view(ui.cursor().top(), ui.clip_rect().bottom())
        && let Some(req) = app.suggested.want(id, token, now)
    {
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
    let Some(listed) = app.lists.get(id) else { return };
    let mut shown = ready.shown(&listed.c.tracks, app.hide_explicit);
    shown.retain(|t| rows.shows(t));
    let (can_refresh, refreshing) = (ready.next.is_some() && !ready.refreshing, ready.refreshing);
    // None on offer, and no other batch to ask for: no section at all.
    if shown.is_empty() && !can_refresh && !refreshing {
        return;
    }
    let refresh = heading(ui, (can_refresh || refreshing).then_some(can_refresh));
    let (mut add, mut play) = (None, None);
    let height = widgets::row_height(ui);
    // A refresh swaps the whole batch, so its placeholder takes the old rows' place (same
    // count, nothing below moves) instead of sitting under songs about to go.
    if refreshing {
        widgets::skeleton_rows(ui, now, shown.len().max(1));
    } else {
        let dur_w = widgets::list_dur_w(ui, shown.iter().copied());
        for (i, t) in shown.iter().enumerate() {
            ui.push_id(("suggested", &t.id), |ui| {
                let o = widgets::RowOpts { dur_w, ..rows.opts(&app.liked, t, None, false) };
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 46.0).max(1.0);
                    let resp = ui.allocate_ui_with_layout(vec2(w, height), Layout::top_down(Align::Min), |ui| widgets::track_row(ui, t, &o, &mut app.actions)).inner;
                    // As every song row: Double-click to play, and a transfer match picked.
                    if widgets::row_activated(ui, &resp, rows.transfer_pick) {
                        play = Some(i);
                    }
                    if widgets::icon_button(ui, icon::LIST_PLUS, 18.0, tr!("ui-suggested-add"), false).clicked() {
                        add = Some(i);
                    }
                });
            });
        }
    }
    if let Some(i) = play {
        app.actions.push(rows.play(Action::Play(shown.iter().copied().cloned().collect(), i)));
    }
    // Into the playlist at once, which takes it off the list; back on it if that fails.
    let added = add.map(|i| shown[i].clone());
    if let Some(t) = added {
        app.add_to_playlist(id.to_owned(), std::slice::from_ref(&t), Duplicates::Skip, false);
    }
    if refresh && let Some(req) = app.suggested.refresh(id, now) {
        app.backend.request(req);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track { id: id.to_owned(), title: format!("Song {id}"), ..Default::default() }
    }

    fn batch(ids: &[&str], next: Option<&str>) -> SuggestedSongs {
        SuggestedSongs { tracks: ids.iter().map(|id| track(id)).collect(), next: next.map(str::to_owned) }
    }

    fn ready<'a>(s: &'a State, id: &str) -> &'a Ready {
        let Some(Entry::Ready(r)) = s.lists.get(id) else { panic!("not ready") };
        r
    }

    fn open(s: &State, id: &str) -> Vec<String> {
        ready(s, id).shown(&[], false).iter().map(|t| t.id.clone()).collect()
    }

    /// The request's token, whether it's a refresh, and its generation.
    fn asked(req: Option<Req>) -> (String, bool, u64) {
        let Some(Req::Suggestions { token, refresh, generation, .. }) = req else { panic!("nothing asked") };
        (token, refresh, generation)
    }

    #[test]
    fn the_first_batch_is_asked_by_the_token_the_playlist_page_named() {
        let mut s = State::default();
        let (token, refresh, g) = asked(s.want("PL1", Some("SECTIONS"), 0.0));
        assert_eq!((token.as_str(), refresh), ("SECTIONS", false), "no second load of the playlist's page");
        assert!(s.want("PL1", Some("SECTIONS"), 1.0).is_none(), "asked once");
        s.on_resp("PL1", g, 0, 0, Some(batch(&["a", "b"], Some("T1"))), 2.0);
        assert_eq!(open(&s, "PL1"), ["a", "b"]);
        let (token, refresh, _) = asked(s.refresh("PL1", 3.0));
        assert_eq!((token.as_str(), refresh), ("T1", true));
        assert!(s.refresh("PL1", 3.0).is_none(), "one refresh at a time");
    }

    #[test]
    fn a_playlist_that_offers_none_asks_for_nothing() {
        let mut s = State::default();
        assert!(s.want("PL1", None, 0.0).is_none());
        assert!(s.want("PL1", None, 1000.0).is_none());
        assert!(s.lists.is_empty() && s.asked.is_empty());
    }

    #[test]
    fn a_refresh_replaces_the_batch_and_without_a_token_ends() {
        let mut s = State::default();
        let (_, _, g) = asked(s.want("PL1", Some("S"), 0.0));
        s.on_resp("PL1", g, 0, 0, Some(batch(&["a", "b"], Some("T1"))), 1.0);
        let (_, _, g) = asked(s.refresh("PL1", 2.0));
        s.on_resp("PL1", g, 0, 0, Some(batch(&["c"], None)), 3.0);
        assert_eq!(open(&s, "PL1"), ["c"]);
        assert!(s.refresh("PL1", 4.0).is_none(), "no token, no refresh");
    }

    #[test]
    fn songs_in_the_playlist_and_hidden_explicit_ones_are_left_out() {
        let mut s = State::default();
        let (_, _, g) = asked(s.want("PL1", Some("S"), 0.0));
        let mut b = batch(&["a", "b", "c", "d"], None);
        b.tracks[2].explicit = true;
        s.on_resp("PL1", g, 0, 0, Some(b), 1.0);
        let r = ready(&s, "PL1");
        let ids = |v: Vec<&Track>| v.into_iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        // "b" is in the playlist (added from here, or any other way).
        let listed = [track("x"), track("b"), track("y")];
        assert_eq!(ids(r.shown(&listed, false)), ["a", "c", "d"]);
        assert_eq!(ids(r.shown(&listed, true)), ["a", "d"]);
        // Added and then taken out again (adding failed): offered again.
        assert_eq!(ids(r.shown(&[track("x")], true)), ["a", "b", "d"]);
    }

    #[test]
    fn a_refresh_that_never_answers_is_given_up_and_its_late_answer_dropped() {
        let mut s = State::default();
        let (_, _, g) = asked(s.want("PL1", Some("S"), 0.0));
        s.on_resp("PL1", g, 0, 0, Some(batch(&["a"], Some("T1"))), 1.0);
        let (_, _, first) = asked(s.refresh("PL1", 2.0));
        s.expire("PL1", 30.0);
        assert!(s.refresh("PL1", 30.0).is_none(), "still waiting");
        s.expire("PL1", 2.0 + RETRY_AFTER + 1.0);
        let (_, _, second) = asked(s.refresh("PL1", 100.0));
        s.on_resp("PL1", first, 0, 0, Some(batch(&["late"], Some("T2"))), 101.0);
        assert!(ready(&s, "PL1").refreshing, "the given-up refresh's answer doesn't count");
        s.on_resp("PL1", second, 0, 0, Some(batch(&["b"], Some("T3"))), 102.0);
        assert_eq!(open(&s, "PL1"), ["b"]);
    }

    #[test]
    fn a_given_up_refresh_answering_late_leaves_the_batch_alone() {
        let mut s = State::default();
        let (_, _, g) = asked(s.want("PL1", Some("S"), 0.0));
        s.on_resp("PL1", g, 0, 0, Some(batch(&["a"], Some("T1"))), 1.0);
        let (_, _, late) = asked(s.refresh("PL1", 2.0));
        s.expire("PL1", 2.0 + RETRY_AFTER + 1.0);
        assert!(!s.asked.contains_key("PL1"));
        s.on_resp("PL1", late, 0, 0, Some(batch(&["late"], Some("T2"))), 100.0);
        assert_eq!(open(&s, "PL1"), ["a"], "shown batch unchanged");
        assert_eq!(ready(&s, "PL1").next.as_deref(), Some("T1"));
    }

    #[test]
    fn another_token_on_the_playlist_page_drops_the_old_suggestions() {
        let mut s = State::default();
        let (_, _, g) = asked(s.want("PL1", Some("S1"), 0.0));
        s.on_resp("PL1", g, 0, 0, Some(batch(&["a"], Some("T1"))), 1.0);
        s.sync_token("PL1", Some("S1"));
        assert_eq!(open(&s, "PL1"), ["a"], "same token: kept");
        // Reloaded, the page names another token: asked again by it.
        s.sync_token("PL1", Some("S2"));
        assert!(s.lists.is_empty() && s.asked.is_empty());
        let (token, _, pending) = asked(s.want("PL1", Some("S2"), 2.0));
        assert_eq!(token, "S2");
        // Reloaded again, naming none: the pending ask's answer is dropped, nothing shown.
        s.sync_token("PL1", None);
        s.on_resp("PL1", pending, 0, 0, Some(batch(&["old"], None)), 3.0);
        assert!(s.lists.is_empty() && s.asked.is_empty());
        assert!(s.want("PL1", None, 4.0).is_none());
    }

    #[test]
    fn a_pending_refresh_is_dropped_with_its_playlists_old_token() {
        let mut s = State::default();
        let (_, _, g) = asked(s.want("PL1", Some("S1"), 0.0));
        s.on_resp("PL1", g, 0, 0, Some(batch(&["a"], Some("T1"))), 1.0);
        let (_, _, refresh) = asked(s.refresh("PL1", 2.0));
        s.sync_token("PL1", None);
        s.on_resp("PL1", refresh, 0, 0, Some(batch(&["late"], None)), 3.0);
        assert!(!s.lists.contains_key("PL1"), "the old token's late refresh doesn't bring it back");
    }

    #[test]
    fn a_failed_ask_is_made_again_later_and_only_the_latest_answer_counts() {
        let mut s = State::default();
        let (_, _, g) = asked(s.want("PL1", Some("S"), 0.0));
        s.on_resp("PL1", g, 0, 0, None, 1.0);
        assert!(s.want("PL1", Some("S"), 30.0).is_none());
        let (_, _, retry) = asked(s.want("PL1", Some("S2"), 100.0));
        s.on_resp("PL1", g, 0, 0, Some(batch(&["old"], None)), 101.0);
        assert!(matches!(s.lists.get("PL1"), Some(Entry::Loading(_))));
        s.on_resp("PL1", retry, 0, 0, Some(batch(&["new"], None)), 102.0);
        assert_eq!(open(&s, "PL1"), ["new"]);
    }

    #[test]
    fn an_answer_for_another_account_is_dropped_and_the_old_ones_go() {
        let mut s = State::default();
        s.sync_account(1);
        let (_, _, g) = asked(s.want("PL1", Some("S"), 0.0));
        s.on_resp("PL1", g, 1, 1, Some(batch(&["a"], None)), 1.0);
        let (_, _, pending) = asked(s.want("PL2", Some("S"), 2.0));
        // Signed in as another account: the first one's are gone, and its late answer too.
        s.on_resp("PL2", pending, 1, 2, Some(batch(&["b"], None)), 3.0);
        assert!(s.lists.is_empty() && s.asked.is_empty());
        let Some(Req::Suggestions { epoch, generation, .. }) = s.want("PL2", Some("S"), 4.0) else { panic!("nothing asked") };
        assert_eq!(epoch, 2);
        assert!(generation > pending, "generations go on, so an old answer can't pass for a new one");
    }

    #[test]
    fn past_the_limit_finished_playlists_are_dropped_with_their_pending_refreshes() {
        let mut s = State::default();
        let mut refresh = 0;
        for i in 0..MAX_LISTS {
            let id = format!("PL{i}");
            let (_, _, g) = asked(s.want(&id, Some("S"), 0.0));
            s.on_resp(&id, g, 0, 0, Some(batch(&["a"], Some("T"))), 0.0);
            if i == 0 {
                (_, _, refresh) = asked(s.refresh(&id, 0.0));
            }
        }
        assert!(s.want("PLnew", Some("S"), 1.0).is_some());
        assert_eq!(s.lists.len(), 1);
        s.on_resp("PL0", refresh, 0, 0, Some(batch(&["late"], None)), 2.0);
        assert!(!s.lists.contains_key("PL0"), "a dropped playlist's late answer doesn't bring it back");
    }

    #[test]
    fn the_first_batch_waits_until_the_end_of_the_playlist_is_near() {
        // A short playlist: the section starts inside the view.
        assert!(near_view(400.0, 900.0));
        // Just below the view: asked a little ahead.
        assert!(near_view(900.0 + LOOKAHEAD - 1.0, 900.0));
        // A long playlist, its end far below: nothing asked yet.
        assert!(!near_view(5000.0, 900.0));
        assert!(!near_view(900.0 + LOOKAHEAD + 1.0, 900.0));
    }
}
