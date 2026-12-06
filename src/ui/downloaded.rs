//! Downloaded albums and playlists: their rows in Library › Downloads, their grids with
//! Albums or Playlists picked too, and the page of each (`Page::Downloaded`), which plays
//! from the files.

use std::collections::HashSet;

use egui::{Rect, Response, RichText, Sense, Ui, Vec2, pos2, vec2};

use crate::downloads::lists::List;
use crate::model::{Target, Track};
use crate::theme::{self, icon};

use super::pages::{CARD, Rows};
use super::widgets::{self, pill};
use super::{Action, App, LibTab, Page};

/// The lists', downloads' and kept playlists' changes, and the sign-in.
type Key = (u64, u64, usize, u64, Option<(String, String)>);

/// What was worked out from the lists, and from what.
#[derive(Default)]
pub(super) struct Shown {
    key: Option<Key>,
    /// Each with how many of its songs are here.
    lists: Vec<(List, usize)>,
}

impl App {
    /// The ones this sign-in sees with any song still here, newest first. A kept
    /// playlist's own copy is its latest.
    pub(super) fn downloaded_lists(&mut self) -> &[(List, usize)] {
        let scope = self.backend.playlist_cache_scope();
        let key = (crate::downloads::lists::changes(), crate::downloads::looks(), crate::downloads::saves(), self.offline_playlists.changes, scope.clone());
        if self.downloaded.key.as_ref() != Some(&key) {
            let mut kept = self.offline_playlists.kept(scope.as_ref());
            let mut lists = crate::downloads::lists::all(scope.as_ref());
            for l in &mut lists {
                if let Some(i) = kept.iter().position(|k| k.id == l.id) {
                    l.tracks = kept.remove(i).tracks;
                }
            }
            lists.extend(kept);
            self.downloaded.lists = lists.into_iter().map(|l| {
                let have = crate::downloads::count_listed(&l.tracks);
                (l, have)
            }).filter(|(_, have)| *have > 0).collect();
            self.downloaded.key = Some(key);
        }
        &self.downloaded.lists
    }

    /// Ask before removing list `id`.
    pub(super) fn ask_remove_download(&mut self, id: &str) {
        if let Some((title, ids)) = self.removal(id) {
            self.dialog = Some(super::Dialog::ConfirmRemoveDownload { id: id.to_owned(), title, ids, changed: false });
        }
    }

    /// List `id`'s title and the songs removing it deletes: all but those another
    /// downloaded list, kept playlist or (kept downloaded) Liked Music has.
    fn removal(&mut self, id: &str) -> Option<(String, Vec<String>)> {
        // Else its open page's, when it was downloaded song by song.
        let found = self.downloaded_lists().iter().map(|(l, _)| l).find(|l| l.id == id).map(|l| (l.title.clone(), l.tracks.clone()));
        let (title, tracks) = found.or_else(|| self.lists.get(id).map(|o| (o.c.title.clone(), o.c.tracks.clone())))?;
        let mut kept = crate::downloads::lists::songs_of_others(id);
        kept.extend(self.offline_playlists.songs_of_others(id).map(str::to_owned));
        if self.download_liked && id != super::lists::LIKED_MUSIC {
            kept.extend(self.liked.iter().cloned());
        }
        let here: Vec<Track> = tracks.into_iter().filter(crate::downloads::is_listed).collect();
        Some((title, crate::downloads::lists::only_here(&here, &kept)))
    }

    /// Confirmed, as worked out now: if that's other songs than the dialog said (a
    /// download finished, or another list took some), it asks again.
    pub(super) fn confirm_remove_download(&mut self, id: &str, asked: &[String]) {
        let same = |ids: &[String]| ids.iter().collect::<HashSet<_>>() == asked.iter().collect();
        match self.removal(id) {
            Some((title, ids)) if !same(&ids) => self.dialog = Some(super::Dialog::ConfirmRemoveDownload { id: id.to_owned(), title, ids, changed: true }),
            Some((title, ids)) => self.remove_download(id, title, ids),
            None => {}
        }
    }

    /// A kept playlist stops being kept, or its next load would download it again.
    fn remove_download(&mut self, id: &str, title: String, ids: Vec<String>) {
        if self.wants_downloaded(id) {
            self.keep_downloaded(id, false);
        }
        self.forget_offline_playlist(id);
        crate::downloads::lists::forget(id);
        if matches!(&self.page, Page::Downloaded(p) if p == id) {
            self.actions.push(Action::Go(Page::Library(LibTab::Downloads)));
        }
        self.backend.request(crate::backend::Req::DeleteMany { ids, title });
    }
}

/// A list's row in Library › Downloads: its cover, title and byline.
fn list_row(ui: &mut Ui, l: &List, width: f32) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(width, 56.0), Sense::click());
    let resp = widgets::named(resp, &l.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    ui.painter().rect_filled(r, theme::thumb_radius().min(8.0) + 2.0, theme::glass(0.05 + 0.05 * h));
    widgets::focus_ring(ui, &resp, r, theme::thumb_radius().min(8.0) + 2.0);
    let art = Rect::from_center_size(pos2(r.left() + 28.0, r.center().y), Vec2::splat(40.0));
    widgets::paint_list_cover(ui, art, &l.id, &l.thumbs, theme::thumb_radius().min(6.0));
    let x = art.right() + 12.0;
    let w = (r.right() - x - 12.0).max(0.0);
    if l.byline.is_empty() {
        widgets::text_at(ui, pos2(x, r.center().y - 9.0), &l.title, theme::semibold(14.0), theme::text(), w);
    } else {
        widgets::text_at(ui, pos2(x, r.center().y - 19.0), &l.title, theme::semibold(14.0), theme::text(), w);
        widgets::text_at(ui, pos2(x, r.center().y + 2.0), &l.byline, theme::regular(13.0), theme::text_dim(), w);
    }
    resp
}

/// A list's card in the grids, and whether its play button was clicked.
fn list_card(ui: &mut Ui, l: &List, width: f32) -> (Response, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, width + 58.0), Sense::click());
    let resp = widgets::named(resp, &l.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return (resp, false);
    }
    // As on the Library's cards: the play button on top takes the hover.
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), widgets::pointer_on(&resp), 0.22);
    let img = Rect::from_min_size(rect.min, Vec2::splat(width));
    let radius = theme::card_radius().min(width / 2.0);
    widgets::paint_list_cover(ui, img, &l.id, &l.thumbs, radius);
    ui.painter().rect_filled(img, radius, theme::shade(0.15 * h));
    widgets::focus_ring(ui, &resp, img, radius);
    let play = widgets::card_play(ui, &resp, img, h, &l.title, false);
    widgets::text_at(ui, pos2(rect.left(), img.bottom() + 10.0), &l.title, theme::semibold(14.0), theme::text(), width);
    let sub = if l.byline.is_empty() { kind(l) } else { &l.byline };
    widgets::text_at(ui, pos2(rect.left(), img.bottom() + 30.0), sub, theme::regular(13.0), theme::text_dim(), width);
    (resp, play)
}

/// What a list's right-click menu was used for.
enum Picked {
    Play(bool),
    Remove,
}

/// A list's row or card's right-click menu.
fn list_menu(resp: &Response, l: &List) -> Option<Picked> {
    let mut picked = None;
    widgets::right_click_menu(resp).show(|ui| {
        widgets::menu_body(ui, 190.0);
        if widgets::menu_action(ui, Some(icon::PLAY), crate::tr!("ui-play")) {
            picked = Some(Picked::Play(false));
        }
        if widgets::menu_action(ui, Some(icon::SHUFFLE), crate::tr!("ui-shuffle")) {
            picked = Some(Picked::Play(true));
        }
        if widgets::menu_action(ui, Some(icon::FOLDER_OPEN), crate::tr!("widget-show-in-folder")) {
            crate::downloads::show_list(&l.id, &l.tracks);
        }
        if widgets::menu_action(ui, Some(icon::TRASH_2), crate::tr!("dialog-remove-download")) {
            picked = Some(Picked::Remove);
        }
    });
    picked
}

impl App {
    fn picked_from_menu(&mut self, l: &List, picked: Picked) {
        match picked {
            Picked::Play(shuffled) => {
                let mut queue = l.tracks.clone();
                if shuffled {
                    super::shuffle(&mut queue, &[], |t| t);
                }
                self.play_offline(queue, None);
            }
            // Not while it downloads: songs on their way would land after.
            Picked::Remove if self.download_runs.iter().any(|r| r.key == l.id) => {}
            Picked::Remove => self.ask_remove_download(&l.id),
        }
    }
}

fn kind(l: &List) -> &'static str {
    if l.album { crate::tr!("ui-album") } else { crate::tr!("transfer-playlist") }
}

/// Library › Downloads' albums, then its playlists, one under another; past `ROWS`
/// rows, each scrolls in its own space.
pub(super) fn shelves(app: &mut App, ui: &mut Ui) {
    const ROWS: usize = 5;
    let lists = app.downloaded_lists().to_vec();
    let width = ui.available_width();
    for album in [true, false] {
        let shown: Vec<&List> = lists.iter().map(|(l, _)| l).filter(|l| l.album == album).collect();
        if shown.is_empty() {
            continue;
        }
        let label = if album { crate::tr!("nav-albums") } else { crate::tr!("nav-playlists") };
        ui.label(RichText::new(label).font(theme::semibold(16.0)).color(theme::text()));
        ui.add_space(8.0);
        let gap = ui.spacing().item_spacing.y;
        egui::ScrollArea::vertical().id_salt(("downloaded-lists", album)).max_height(ROWS as f32 * (56.0 + gap) - gap).auto_shrink([false, true]).show(ui, |ui| {
            for l in &shown {
                ui.push_id(&l.id, |ui| {
                    let resp = list_row(ui, l, ui.available_width().min(width));
                    if let Some(p) = list_menu(&resp, l) {
                        app.picked_from_menu(l, p);
                    } else if resp.clicked() {
                        app.actions.push(Action::Go(Page::Downloaded(l.id.clone())));
                    }
                });
            }
        });
        ui.add_space(16.0);
    }
}

/// Downloads with Albums or Playlists picked: those downloaded, as cards.
pub(super) fn grid(app: &mut App, ui: &mut Ui, album: bool) {
    let lists: Vec<List> = app.downloaded_lists().iter().map(|(l, _)| l).filter(|l| l.album == album).cloned().collect();
    if lists.is_empty() {
        ui.add_space(20.0);
        let none = if album { crate::tr!("nav-no-downloaded-albums") } else { crate::tr!("nav-no-downloaded-playlists") };
        ui.label(RichText::new(none).color(theme::text_dim()));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(20.0, 22.0);
        for l in &lists {
            ui.push_id(&l.id, |ui| {
                let (resp, play) = list_card(ui, l, CARD);
                if let Some(p) = list_menu(&resp, l) {
                    app.picked_from_menu(l, p);
                } else if play {
                    app.picked_from_menu(l, Picked::Play(false));
                } else if resp.clicked() {
                    app.actions.push(Action::Go(Page::Downloaded(l.id.clone())));
                }
            });
        }
    });
}

/// A downloaded list's page: its songs, played from their files in its order.
pub(super) fn page(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
    let Some((l, have)) = app.downloaded_lists().iter().find(|(l, _)| l.id == id).cloned() else {
        ui.add_space(20.0);
        ui.label(RichText::new(crate::tr!("nav-download-gone")).color(theme::text_dim()));
        return;
    };
    let rows = Rows::new(app, now);
    let tracks: Vec<&Track> = l.tracks.iter().filter(|t| rows.shows(t)).collect();
    let (allow_song, clean) = (app.allows_song_versions(), app.hide_explicit);
    let is_available = |t: &Track| crate::downloads::can_play(t, allow_song, clean);
    let checking = app.offline_play_pending.is_some();
    let can_play = !checking && tracks.iter().any(|t| is_available(t));
    ui.add_space(18.0);
    let (play, shuffle) = header(app, ui, &l, have, checking, can_play);
    ui.add_space(26.0);
    let mut picked = None;
    widgets::visible_rows(ui, tracks.len(), |ui, i| {
        let track = tracks[i];
        let available = is_available(track);
        let number = if l.album { track.track_nr.map_or(i + 1, usize::from) } else { i + 1 };
        let mut opts = rows.opts(&app.liked, track, Some(number), false);
        if !available {
            opts.added = Some(crate::tr!("nav-not-downloaded").to_owned());
        }
        if ui.add_enabled_ui(available, |ui| widgets::track_row(ui, track, &opts, &mut app.actions)).inner.clicked() {
            picked = Some(i);
        }
    });
    if play || shuffle || picked.is_some() {
        let mut queue: Vec<Track> = tracks.into_iter().cloned().collect();
        if shuffle {
            super::shuffle(&mut queue, &[], |t| t);
        }
        app.play_offline(queue, picked);
    }
}

/// The cover and title beside the buttons. Says whether Play or Shuffle was clicked.
fn header(app: &mut App, ui: &mut Ui, l: &List, have: usize, checking: bool, can_play: bool) -> (bool, bool) {
    let mut clicked = (false, false);
    ui.horizontal_top(|ui| {
        let (img, _) = ui.allocate_exact_size(Vec2::splat(232.0), Sense::hover());
        widgets::soft_shadow(ui, img, 10.0, 40.0, 0.5);
        widgets::paint_list_cover(ui, img, &l.id, &l.thumbs, theme::card_radius() + 2.0);
        ui.add_space(26.0);
        ui.vertical(|ui| {
            ui.add_space(24.0);
            titles(ui, l, have);
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                clicked = buttons(app, ui, l, have, checking, can_play);
            });
        });
    });
    clicked
}

/// The kind, title, byline and how many songs are on this computer.
fn titles(ui: &mut Ui, l: &List, have: usize) {
    ui.label(RichText::new(kind(l).to_uppercase()).font(theme::semibold(12.0)).color(theme::text_dim()));
    let look = &crate::preset::active();
    ui.label(RichText::new(&l.title).font(theme::weighted(look.app.header_title_weight, look.app.header_title_px)).color(theme::text()));
    ui.add_space(2.0);
    if !l.byline.is_empty() {
        ui.label(RichText::new(&l.byline).font(theme::regular(15.0)).color(theme::text_dim()));
    }
    let count = crate::tr!("nav-downloaded-count", have = have, total = l.tracks.len());
    ui.label(RichText::new(count).font(theme::regular(13.5)).color(theme::text_faint()));
}

/// Play, Shuffle, the download toggle, "go to" and the menu. Says whether Play or Shuffle was clicked.
fn buttons(app: &mut App, ui: &mut Ui, l: &List, have: usize, checking: bool, can_play: bool) -> (bool, bool) {
    let label = if checking { crate::tr!("ui-loading") } else { crate::tr!("ui-play") };
    let play = ui.add_enabled_ui(can_play, |ui| pill(ui, label, Some(icon::PLAY), true).clicked()).inner;
    let shuffle = ui.add_enabled_ui(can_play, |ui| pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked()).inner;
    let target = if l.album { Target::Album(l.id.clone()) } else { Target::Playlist(l.id.clone()) };
    let running = download_toggle(app, ui, l, have, &target);
    if !crate::offline::is_on() {
        let open = if l.album { crate::tr!("nav-go-to-album") } else { crate::tr!("nav-go-to-playlist") };
        if pill(ui, open, None, false).clicked() {
            app.actions.push(Action::Open(target));
        }
    }
    let more = widgets::more_pill(ui, crate::tr!("ui-more-options"));
    widgets::menu_popup(&more).show(|ui| {
        widgets::menu_body(ui, 190.0);
        if widgets::menu_action(ui, Some(icon::FOLDER_OPEN), crate::tr!("widget-show-in-folder")) {
            crate::downloads::show_list(&l.id, &l.tracks);
        }
        // Not while it downloads: songs on their way would land after.
        if !running && widgets::menu_action(ui, Some(icon::TRASH_2), crate::tr!("dialog-remove-download")) {
            app.actions.push(Action::RemoveDownloadedList(l.id.clone()));
        }
    });
    (play, shuffle)
}

/// The round button: download the rest, cancel, or remove. Says whether the list is downloading.
fn download_toggle(app: &mut App, ui: &mut Ui, l: &List, have: usize, target: &Target) -> bool {
    let run = app.download_runs.iter().find(|r| r.key == l.id).map(|r| (r.done, r.total, r.cancelled));
    let state = match run {
        Some((.., true)) => Some(widgets::DownloadState::Stopping),
        Some((done, total, _)) => Some(widgets::DownloadState::Running { done, total }),
        None if have >= l.tracks.len() => Some(widgets::DownloadState::On),
        None => (!crate::offline::is_on()).then_some(widgets::DownloadState::Off),
    };
    if let Some(state) = state
        && widgets::download_toggle(ui, state).clicked()
    {
        match state {
            widgets::DownloadState::Running { .. } => app.actions.push(Action::CancelDownload(l.id.clone())),
            widgets::DownloadState::On => app.actions.push(Action::RemoveDownloadedList(l.id.clone())),
            // The rest of it.
            widgets::DownloadState::Off => app.actions.push(Action::DownloadMany(Some(target.clone()), l.title.clone(), Some(l.tracks.clone()))),
            widgets::DownloadState::Stopping => {}
        }
    }
    run.is_some()
}
