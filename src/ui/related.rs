//! Now playing's Related panel: similar tracks, recommended playlists, and similar
//! artists for the playing song, from its Related tab (`MPTR…`).

use std::time::Duration;

use egui::{RichText, Ui};

use super::pages::{Rows, browse_label};
use super::widgets;
use super::{Action, App};
use crate::backend::Req;
use crate::model::{Card, Shelf, ShelfKind, Target, Track};
use crate::theme;

const CARD: f32 = 148.0;

#[derive(Debug, Default, PartialEq)]
enum Load {
    #[default]
    Loading,
    Ready,
    Empty,
    Failed,
}

#[derive(Default)]
pub(super) struct State {
    video: Option<String>,
    generation: u64,
    epoch: u64,
    load: Load,
    shelves: Vec<Shelf>,
}

impl State {
    pub(super) fn sync_account(&mut self, epoch: u64) {
        if self.epoch != epoch {
            *self = Self { generation: self.generation, epoch, ..Default::default() };
        }
    }

    fn request(&mut self, video_id: String) -> Req {
        self.video = Some(video_id.clone());
        self.generation += 1;
        self.load = Load::Loading;
        self.shelves.clear();
        Req::Related { video_id, generation: self.generation, epoch: self.epoch }
    }

    pub(super) fn on_page(&mut self, generation: u64, epoch: u64, current_epoch: u64, shelves: Option<Vec<Shelf>>) {
        self.sync_account(current_epoch);
        if generation != self.generation || epoch != self.epoch {
            return;
        }
        match shelves {
            None => self.load = Load::Failed,
            Some(s) if s.is_empty() => self.load = Load::Empty,
            Some(s) => {
                self.shelves = s;
                self.load = Load::Ready;
            }
        }
    }
}

/// Renders the Related panel for the currently playing song.
pub fn panel(app: &mut App, ui: &mut Ui, now: f64) {
    app.related.sync_account(app.backend.api().epoch());
    let Some(video) = app.playing_id().map(str::to_owned) else { return };
    if app.related.video.as_ref() != Some(&video) {
        app.backend.request(app.related.request(video.clone()));
    }
    match app.related.load {
        Load::Loading => {
            status(ui, crate::tr!("player-loading-related"));
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        Load::Empty => {
            status(ui, crate::tr!("player-no-related"));
        }
        Load::Failed => {
            status(ui, crate::tr!("player-related-load-failed"));
            ui.add_space(6.0);
            let retry = if widgets::mirrored() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| widgets::default_chip(ui, crate::tr!("ui-try-again"), false)).inner
            } else {
                widgets::default_chip(ui, crate::tr!("ui-try-again"), false)
            };
            if retry.clicked() {
                app.backend.request(app.related.request(video));
            }
        }
        Load::Ready => {
            let rows = Rows::new(app, now).without_replay();
            let mut picked = None;
            egui::ScrollArea::vertical().id_salt(("np-related", &video)).auto_shrink(false).show(ui, |ui| {
                for (i, s) in app.related.shelves.iter().enumerate() {
                    let title = browse_label(&s.title);
                    match &s.kind {
                        ShelfKind::Songs { tracks, .. } => {
                            let tracks: Vec<&Track> = tracks.iter().filter(|t| rows.shows(t)).collect();
                            if tracks.is_empty() {
                                continue;
                            }
                            widgets::shelf_header(ui, title, s.strapline.as_deref(), None, None);
                            for t in tracks {
                                let o = rows.opts(&app.liked, t, None, false);
                                if widgets::track_row(ui, t, &o, &mut app.actions).clicked() {
                                    picked = Some(Track::clone(t));
                                }
                            }
                            ui.add_space(16.0);
                        }
                        ShelfKind::Cards(cards) => {
                            let cards: Vec<&Card> = cards.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !rows.shows(t))).collect();
                            if cards.is_empty() {
                                continue;
                            }
                            widgets::shelf_header(ui, title, s.strapline.as_deref(), None, None);
                            let row = |ui: &mut Ui| {
                                ui.spacing_mut().item_spacing.x = 14.0;
                                for c in &cards {
                                    let is_liked = matches!(&c.target, Target::Song(t) if app.liked.contains(&t.id));
                                    widgets::card(ui, c, CARD, is_liked, None, &mut app.actions);
                                }
                            };
                            let area = egui::ScrollArea::horizontal().id_salt(("np-related-cards", &video, i, &s.title)).auto_shrink([false, true]);
                            if widgets::mirrored() {
                                // From the right, scrolled to there at first (#789).
                                let content_w = cards.len() as f32 * (CARD + 14.0) - 14.0;
                                area.stick_to_right(true).show(ui, |ui| {
                                    let at = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(content_w.max(ui.available_width()), ui.spacing().interact_size.y));
                                    ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::right_to_left(egui::Align::Min)), row);
                                    ui.add_space(4.0);
                                });
                            } else {
                                area.show(ui, |ui| {
                                    ui.horizontal(row);
                                    ui.add_space(4.0);
                                });
                            }
                            ui.add_space(16.0);
                        }
                    }
                }
                ui.add_space(12.0);
            });
            if let Some(t) = picked {
                app.actions.push(Action::Open(Target::Song(t)));
            }
        }
    }
}

/// How the panel is coming along: from the right in a right-to-left language (#789).
fn status(ui: &mut Ui, text: &str) {
    if widgets::mirrored() {
        widgets::note(ui, text, egui::TextStyle::Body.resolve(ui.style()), theme::text_dim());
    } else {
        ui.label(RichText::new(text).color(theme::text_dim()));
    }
}

#[cfg(test)]
mod tests {
    use super::{Load, Req, State};
    use crate::model::{Shelf, ShelfKind};

    fn shelf(title: &str) -> Shelf {
        Shelf {
            title: title.into(),
            strapline: None,
            strap_thumb: None,
            own: false,
            kind: ShelfKind::Cards(Vec::new()),
        }
    }

    #[test]
    fn on_page_ignores_an_earlier_request_for_the_same_song() {
        let mut st = State::default();
        let Req::Related { generation: first, epoch, .. } = st.request("a".into()) else { unreachable!() };
        let Req::Related { generation: skipped, .. } = st.request("b".into()) else { unreachable!() };
        let Req::Related { generation: current, .. } = st.request("a".into()) else { unreachable!() };

        st.on_page(skipped, epoch, epoch, None);
        assert_eq!(st.load, Load::Loading);
        st.on_page(current, epoch, epoch, Some(vec![shelf("Current A")]));
        st.on_page(first, epoch, epoch, Some(vec![shelf("Earlier A")]));
        assert_eq!(st.load, Load::Ready);
        assert_eq!(st.shelves[0].title, "Current A");
    }

    #[test]
    fn account_switch_drops_a_pending_reply_and_clears_results_for_the_same_song() {
        let mut st = State::default();
        st.sync_account(1);
        let Req::Related { generation, epoch, .. } = st.request("a".into()) else { unreachable!() };

        // The old reply can already be queued when the epoch changes, before a new request.
        st.on_page(generation, epoch, 2, Some(vec![shelf("Old channel")]));
        assert_eq!(st.load, Load::Loading);
        assert!(st.shelves.is_empty());
        assert!(st.video.is_none());

        let Req::Related { generation, epoch, .. } = st.request("a".into()) else { unreachable!() };
        assert_eq!(epoch, 2);
        st.on_page(generation, epoch, 2, Some(vec![shelf("New channel")]));
        assert_eq!(st.shelves[0].title, "New channel");

        st.sync_account(3);
        assert_eq!(st.load, Load::Loading);
        assert!(st.shelves.is_empty());
        assert!(st.video.is_none());
    }

    #[test]
    fn failed_load_can_be_retried() {
        let mut st = State::default();
        let Req::Related { generation: failed, epoch, .. } = st.request("a".into()) else { unreachable!() };
        st.on_page(failed, epoch, epoch, None);
        assert_eq!(st.load, Load::Failed);

        let Req::Related { generation: retry, .. } = st.request("a".into()) else { unreachable!() };
        assert_ne!(retry, failed);
        assert_eq!(st.load, Load::Loading);
        st.on_page(retry, epoch, epoch, Some(Vec::new()));
        assert_eq!(st.load, Load::Empty);
    }
}
