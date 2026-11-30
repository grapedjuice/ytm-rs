//! Now playing's Related panel: similar tracks, recommended playlists, and similar
//! artists for the playing song, from its Related tab (`MPTR…`).

use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use egui::{RichText, Ui};

use super::pages::{Rows, browse_label};
use super::widgets;
use super::{Action, App};
use crate::backend::Req;
use crate::model::{Card, Shelf, ShelfKind, Target, Track};
use crate::theme;

const CARD: f32 = 148.0;

#[derive(Clone, Debug, Default, PartialEq)]
enum Load {
    #[default]
    Loading,
    Ready,
    Empty,
    Failed,
}

#[derive(Default)]
struct State {
    video: Option<String>,
    load: Load,
    shelves: Arc<Vec<Shelf>>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

/// Stores the related shelves that came back for `video_id` (`None`: the request failed).
pub fn on_page(video_id: &str, shelves: Option<Vec<Shelf>>) {
    let mut st = STATE.lock().unwrap();
    if st.video.as_deref() != Some(video_id) {
        return;
    }
    match shelves {
        None => st.load = Load::Failed,
        Some(s) if s.is_empty() => {
            st.shelves = Arc::default();
            st.load = Load::Empty;
        }
        Some(s) => {
            st.shelves = Arc::new(s);
            st.load = Load::Ready;
        }
    }
}

/// Renders the Related panel for the currently playing song.
pub fn panel(app: &mut App, ui: &mut Ui, now: f64) {
    let Some(video) = app.playing_id().map(str::to_owned) else { return };
    let (load, shelves) = {
        let mut st = STATE.lock().unwrap();
        if st.video.as_deref() != Some(video.as_str()) {
            *st = State { video: Some(video.clone()), ..Default::default() };
            app.backend.request(Req::Related { video_id: video.clone() });
        }
        (st.load.clone(), st.shelves.clone())
    };
    match load {
        Load::Loading => {
            ui.label(RichText::new(crate::tr!("player-loading-related")).color(theme::text_dim()));
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        Load::Empty => {
            ui.label(RichText::new(crate::tr!("player-no-related")).color(theme::text_dim()));
        }
        Load::Failed => {
            ui.label(RichText::new(crate::tr!("player-related-load-failed")).color(theme::text_dim()));
            ui.add_space(6.0);
            if widgets::default_chip(ui, crate::tr!("ui-try-again"), false).clicked() {
                let mut st = STATE.lock().unwrap();
                if st.video.as_deref() == Some(video.as_str()) {
                    st.load = Load::Loading;
                    app.backend.request(Req::Related { video_id: video });
                }
            }
        }
        Load::Ready => {
            let rows = Rows::new(app, now);
            let mut picked = None;
            egui::ScrollArea::vertical().id_salt(("np-related", &video)).auto_shrink(false).show(ui, |ui| {
                for (i, s) in shelves.iter().enumerate() {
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
                            egui::ScrollArea::horizontal().id_salt(("np-related-cards", &video, i, &s.title)).auto_shrink([false, true]).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 14.0;
                                    for c in cards {
                                        let is_liked = matches!(&c.target, Target::Song(t) if app.liked.contains(&t.id));
                                        widgets::card(ui, c, CARD, is_liked, None, &mut app.actions);
                                    }
                                });
                                ui.add_space(4.0);
                            });
                            ui.add_space(16.0);
                        }
                    }
                }
                ui.add_space(12.0);
            });
            if let Some(t) = picked {
                app.actions.push(Action::Radio(t));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Load, STATE, State, on_page};
    use crate::model::{Shelf, ShelfKind};

    #[test]
    fn on_page_ignores_stale_video_and_tracks_current() {
        {
            let mut st = STATE.lock().unwrap();
            *st = State { video: Some("cur".into()), ..Default::default() };
        }
        on_page("old", Some(Vec::new()));
        assert_eq!(STATE.lock().unwrap().load, Load::Loading);

        on_page("cur", Some(Vec::new()));
        assert_eq!(STATE.lock().unwrap().load, Load::Empty);

        on_page("cur", None);
        assert_eq!(STATE.lock().unwrap().load, Load::Failed);

        let shelf = Shelf {
            title: "You might also like".into(),
            strapline: None,
            strap_thumb: None,
            own: false,
            kind: ShelfKind::Cards(Vec::new()),
        };
        on_page("cur", Some(vec![shelf]));
        let st = STATE.lock().unwrap();
        assert_eq!(st.load, Load::Ready);
        assert_eq!(st.shelves.len(), 1);
    }
}
