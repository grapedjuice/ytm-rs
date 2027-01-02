//! Page bodies. Every page fades and slides in when navigated to.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::Ordering;

use egui::{Align2, Color32, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};

use super::arrive;
use super::widgets::{self, HeaderButton, RowOpts, card, card_sized, chip, h_scroll, h_scroll_widths, named, paint_cover, pill, shelf_arrows, shelf_header, shelf_header_action, track_row};
use super::find::{ListFind, Sort};
use super::row_drag::{self, RowDrag};
use super::{Action, App, LibTab, Page, Selection};
use crate::backend::{ArtistPage, ArtistReleaseLoad, Collection, PlaylistSort, SearchResults, SearchSection};
use crate::model::{Card, Link, ShelfKind, Target, Track};
use crate::theme::{self, icon};
use crate::themes_site::{self, Sort as ThemeSort};
use crate::ytm::{Scope, Spelling};

const CARD: f32 = 180.0;
const CARD_WIDE: f32 = 320.0;

fn page_still_loading(app: &App) -> bool {
    match &app.page {
        Page::Playlist(id) | Page::Album(id) => app.opened(id).is_none() || app.lists.loading(id),
        Page::Artist(id) => app.artist.as_ref().is_none_or(|a| a.id != *id),
        Page::Search(q) => shown_results(&app.search, &app.scoped, q, app.scope_for(q)).is_none(),
        Page::Library(LibTab::Songs) => app.opened(super::LIKED_MUSIC).is_none() || app.lists.loading(super::LIKED_MUSIC),
        Page::Library(LibTab::History) => app.history.is_none(),
        Page::Library(LibTab::Uploads) => app.uploads.is_none(),
        Page::Library(LibTab::Downloads) => app.offline_playlist.is_none() && app.downloads.is_none(),
        Page::Library(LibTab::Cached) => app.cached.is_none(),
        _ => false,
    }
}

pub fn page(app: &mut App, ui: &mut Ui, now: f64) {
    if app.scroll_to_song.as_ref().is_some_and(|(p, _)| p != &app.page) {
        app.scroll_to_song = None;
    }
    widgets::set_scroll_to_song(ui.ctx(), app.scroll_to_song.as_ref().map(|(_, id)| id.as_str()));
    arrive::page(ui.ctx(), app.page_changed);
    let t = if theme::anim_off() { 1.0 } else { theme::ease_out(((now - app.page_changed) / theme::secs(0.32)) as f32) };
    let rise = app.look().app.page_rise_px * (1.0 - t);
    if rise > 0.0 {
        ui.add_space(rise);
    }
    if t < 1.0 {
        // The fade-in finishes even when nothing else is drawing frames.
        ui.ctx().request_repaint();
    }
    ui.set_opacity(0.15 + 0.85 * t);
    let page = app.page.clone();
    let insets = app.page_insets;
    if page == Page::Home && app.look().app.scrollbar_home_hidden && !theme::always_show_scrollbars() {
        let bar = &mut ui.spacing_mut().scroll;
        (bar.dormant_handle_opacity, bar.active_handle_opacity, bar.interact_handle_opacity) = (0.0, 0.0, 0.0);
    }
    // Each page (each album, each search) keeps its own scroll position.
    // A search's Show all too, so closing it goes back to where the results were.
    let mut area = egui::ScrollArea::vertical().id_salt(("page", &page, app.search_all_shown())).auto_shrink(false);
    // At the window's right edge: clear of where it resizes the window.
    ui.spacing_mut().scroll.bar_outer_margin += super::titlebar::edge_inset();
    // Dev hook: YTM_SCROLL=<px> pins the page scroll, for screenshots of lower sections.
    if let Some(y) = super::dev_var("YTM_SCROLL").and_then(|v| v.parse::<f32>().ok()) {
        area = area.vertical_scroll_offset(y);
    }
    let ahead = egui::Id::unique(("prefetch", &page, app.search_all_shown()));
    super::prefetch::begin(ui.ctx(), ahead);
    let out = area.show(ui, |ui| {
        ui.set_max_width((ui.available_width() - 20.0).max(0.0));
        ui.add_space(18.0 * (1.0 - t) + insets[0]);
        // Choosing a match for a transferred song follows onto every page but the
        // transfer's own, so hunting the right version never looks like it lost the pick.
        if page != Page::Transfer {
            super::transfer::pick_banner(app, ui);
        }
        match &page {
            Page::Home => home(app, ui, now),
            Page::Explore => explore(app, ui, now),
            Page::NewReleases => new_releases(app, ui, now),
            Page::Mood(p) => mood(app, ui, p, now),
            Page::Search(q) => search(app, ui, q, now),
            Page::Album(id) | Page::Playlist(id) => collection(app, ui, id, now),
            Page::Artist(id) => artist(app, ui, id, now),
            Page::Library(tab) => library(app, ui, *tab, now),
            Page::ListenAgain(params) => listen_again(app, ui, params, now),
            Page::Settings => {}
            Page::Transfer => super::transfer::page(app, ui, now),
            Page::Jam => super::jam::page(app, ui),
            Page::Recap => super::recap::page(app, ui),
        }
        ui.add_space(40.0 + insets[1]);
    });
    app.page_scrolled = out.state.clamped_offset().y;
    super::prefetch::finish(ui.ctx(), ahead, app.page_scrolled);
    if app.scroll_to_song.is_some() && (widgets::scroll_to_song_consumed(ui.ctx()) || !page_still_loading(app)) {
        app.scroll_to_song = None;
    }
    // Always clear the temp target once the page finishes so the queue drawer never consumes it.
    widgets::set_scroll_to_song(ui.ctx(), None);
    selection_bar(app, ui.ctx(), &page, out.inner_rect);
    // Infinite scroll on home: fetch the next shelves when nearing the bottom.
    if page == Page::Home {
        let remaining = out.content_size.y - (out.state.clamped_offset().y + out.inner_rect.height());
        if let Some(h) = &mut app.home {
            // A failed fetch reports nothing (it's a quiet request): allow a retry later.
            if h.loading_more.is_some_and(|t| now - t > 20.0) {
                h.loading_more = None;
            }
            if remaining < 700.0 && h.loading_more.is_none()
                && let Some(token) = h.continuation.clone()
            {
                h.loading_more = Some(now);
                app.backend.request(crate::backend::Req::HomeMore(token, app.home_videos));
            }
        }
    }
}

/// What every song row needs from the app, gathered once per frame.
pub(super) struct Rows {
    current: widgets::PlayingSong,
    playing: bool,
    accent: Color32,
    now: f64,
    hide_explicit: bool,
    hiding: std::sync::Arc<super::hidden::Hidden>,
    replays: bool,
    /// A match for a transferred song is being chosen: a song row picks its song.
    pub(super) transfer_pick: bool,
    /// Settings › Appearance › Artist column in song lists: on a wide list, the artists in a
    /// column of their own.
    pub(super) artist_column: bool,
}

impl Rows {
    pub(super) fn new(app: &App, now: f64) -> Self {
        Self {
            current: app.playing_song(),
            playing: app.playing(),
            accent: app.accent_color(),
            now,
            hide_explicit: app.hide_explicit,
            hiding: app.hiding.clone(),
            replays: app.click_replays(),
            transfer_pick: app.xfer.picking.is_some(),
            artist_column: app.artist_column,
        }
    }

    /// What a song row's click does: plays, or picks its song while a transfer match is
    /// being chosen (that follows onto every page, its banner above).
    pub(super) fn play(&self, a: Action) -> Action {
        match super::actions::picked_track(&a) {
            Some(t) if self.transfer_pick => Action::TransferPick(t),
            _ => a,
        }
    }

    /// What a click on a song grid's row (Home, Explore, Related) does: starts its radio,
    /// or picks its song while a transfer match is being chosen, as a list's row does.
    pub(super) fn open_song(&self, t: Track) -> Action {
        if self.transfer_pick { Action::TransferPick(t) } else { Action::Open(Target::Song(t)) }
    }

    /// Rows a click doesn't play from as a list (the queue, Related): the song playing keeps its bars.
    pub(super) fn without_replay(mut self) -> Self {
        self.replays = false;
        self
    }

    /// `t` is listed: it isn't an explicit song while those are hidden, nor by a hidden artist.
    pub(super) fn shows(&self, t: &Track) -> bool {
        !(self.hide_explicit && t.explicit) && !self.hiding.by_artist(t)
    }

    pub(super) fn opts(&self, liked: &HashSet<String>, t: &Track, number: Option<usize>, show_album: bool) -> RowOpts {
        RowOpts {
            number,
            playlist_number: None,
            show_album,
            plays_col: t.plays.is_some(),
            plays: None,
            dur_w: t.duration.map_or(0.0, widgets::time_col_w),
            current: self.current.is(&t.id),
            playing: self.playing,
            accent: self.accent,
            time: self.now,
            liked: liked.contains(&t.id),
            added: None,
            smart_shuffle: false,
            pick: false,
            selected: None,
            focused: None,
            remove: None,
            queue_remove: None,
            album_artists: false,
            replays: self.replays && self.current.is(&t.id),
            hidden: false,
            artist_col: false,
        }
    }
}

/// A page's data hasn't arrived: shimmering placeholders while it loads, a retry if the
/// request failed.
fn placeholder(app: &mut App, ui: &mut Ui, now: f64, rows: usize, card: f32) {
    if app.load_failed {
        // Offline: asked again quietly, less often the longer it lasts; reachable, it loads (#366).
        if app.offline {
            let mut next = *app.online_check.get_or_insert(now + app.online_wait);
            if now >= next {
                app.online_wait = (app.online_wait * 2.0).min(super::ONLINE_WAIT_MOST);
                next = now + app.online_wait;
                app.online_check = Some(next);
                app.backend.request(crate::backend::Req::Reachable);
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((next - now).max(0.1)));
        }
        if app.offline {
            offline(app, ui);
            return;
        }
        ui.add_space(40.0);
        ui.add(egui::Label::new(RichText::new(crate::tr!("nav-load-failed")).color(theme::text_dim())).wrap());
        ui.add_space(12.0);
        if pill(ui, crate::tr!("ui-try-again"), None, false).clicked() {
            app.refresh();
        }
    } else {
        widgets::skeleton(ui, now, rows, card);
    }
}

/// A page that couldn't load because YouTube Music can't be reached: a centered block
/// that says so, with a retry and the way to the songs that still play. In the middle of
/// what's seen of the page, by the block's height last frame (it wraps with the width).
fn offline(app: &mut App, ui: &mut Ui) {
    let height_id = ui.scope_id().with("offline-height");
    let height = ui.ctx().data(|d| d.get_temp::<f32>(height_id)).unwrap_or(200.0);
    let room = ui.clip_rect().bottom() - app.page_insets[1] - ui.cursor().top();
    ui.add_space(((room - height) / 2.0).max(24.0));
    let top = ui.cursor().top();
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        super::vector::lucide(ui, super::vector::WIFI_OFF, rect.center(), 56.0, theme::text_dim());
        ui.add_space(18.0);
        let heading = if crate::proxy::in_use() || crate::proxy::dns_active() { crate::tr!("nav-offline-proxy") } else { crate::tr!("nav-offline") };
        ui.label(RichText::new(heading).font(theme::bold(20.0)).color(theme::text()));
        ui.add_space(8.0);
        ui.add(egui::Label::new(RichText::new(super::offline_text(false)).color(theme::text_dim())).wrap());
    });
    ui.add_space(20.0);
    let (retry, downloads) = (crate::tr!("ui-try-again"), LibTab::Downloads.label());
    let gap = 8.0 + ui.spacing().item_spacing.x;
    let row = widgets::pill_width(ui, retry, None) + gap + widgets::pill_width(ui, downloads, Some(icon::DOWNLOAD));
    let bottom = ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - row) / 2.0).max(0.0));
        if pill(ui, retry, None, false).clicked() {
            app.refresh();
        }
        ui.add_space(8.0);
        if pill(ui, downloads, Some(icon::DOWNLOAD), false).clicked() {
            app.go(Page::Library(LibTab::Downloads));
        }
    }).response.rect.bottom();
    if (bottom - top - height).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(height_id, bottom - top));
        ui.ctx().request_repaint();
    }
}

/// A page's main Play button. Shows Pause while this page's album / playlist / artist
/// is playing, and toggles instead of restarting when it's already loaded.
fn play_pill(ui: &mut Ui, acts: &mut Vec<Action>, target: &Target, start: impl FnOnce() -> Option<Action>) {
    let active = widgets::active_state(ui, target);
    let (label, glyph) = if active == Some(true) { (crate::tr!("ui-pause"), icon::PAUSE) } else { (crate::tr!("ui-play"), icon::PLAY) };
    // Under the button, placed once the button has said where it is.
    let shadow_at = ui.painter().add(egui::Shape::Noop);
    let resp = pill(ui, label, Some(glyph), true);
    if let Some([y, blur, a]) = crate::preset::active().app.header_play_shadow {
        let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
        let s = egui::epaint::Shadow { offset: [0, y as i8], blur: blur as u8, spread: 0, color: theme::with_alpha(accent, a) };
        ui.painter().set(shadow_at, s.as_shape(resp.rect, egui::CornerRadius::same((resp.rect.height() / 2.0) as u8)));
    }
    if resp.clicked() {
        if active.is_some() {
            acts.push(Action::TogglePlay);
        } else if let Some(action) = start() {
            acts.push(action);
        }
    }
}

/// A list's Play button: all of it from the top, in the order it's sorted on `page`.
fn play_all(find: &ListFind, page: &Page, tracks: &[Track]) -> Action {
    play_from(find, page, tracks, None)
}

/// Queue all of `tracks` in `page`'s sort order — narrowing with the find box only changes
/// which rows are on screen — from the top (`None`) or from `tracks[row]`.
fn play_from(find: &ListFind, page: &Page, tracks: &[Track], row: Option<usize>) -> Action {
    match find.sorted(page, tracks) {
        Some(order) => {
            let at = row.and_then(|i| order.iter().position(|&r| r == i)).unwrap_or(0);
            Action::PlayFound(order.iter().map(|&r| tracks[r].clone()).collect(), at)
        }
        None => Action::Play(tracks.to_vec(), row.unwrap_or(0)),
    }
}

fn card_row(ui: &mut Ui, id: &str, title: &str, cards: &[Card], acts: &mut Vec<Action>) {
    release_card_row(ui, id, title, cards, acts, false, None);
}

/// [`card_row`] with Show all at the end of its heading: whether it was clicked.
fn card_row_show_all(ui: &mut Ui, id: &str, title: &str, cards: &[Card], acts: &mut Vec<Action>) -> bool {
    if cards.is_empty() {
        return false;
    }
    let g = arrive::group(ui, id);
    let ((l, r), all) = arrive::item(ui, g, 0, 10.0, |ui| shelf_header_action(ui, title, None, None, Some(shelf_arrows(ui, id, false)), Some(crate::tr!("nav-show-all")), None));
    let nudge = r as i32 - l as i32;
    h_scroll(ui, id, nudge, cards.len(), CARD, 18.0, |ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (i, c) in cards.iter().enumerate() {
            arrive::item(ui, g, 1 + i, 16.0, |ui| card(ui, c, CARD, false, None, acts));
        }
    });
    all
}

/// [`card_row`] with a button in its heading. Returns whether the arrows reached the end,
/// where there can be `more` to bring in, and whether the button was clicked.
fn release_card_row(ui: &mut Ui, id: &str, title: &str, cards: &[Card], acts: &mut Vec<Action>, more: bool, button: Option<HeaderButton>) -> (bool, bool) {
    if cards.is_empty() {
        return (false, false);
    }
    let g = arrive::group(ui, id);
    let ((l, r), clicked) = arrive::item(ui, g, 0, 10.0, |ui| widgets::shelf_header_buttons(ui, title, None, None, Some(shelf_arrows(ui, id, more)), button.as_slice(), None));
    let nudge = r as i32 - l as i32;
    let reached_end = h_scroll(ui, id, nudge, cards.len(), CARD, 18.0, |ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (i, c) in cards.iter().enumerate() {
            arrive::item(ui, g, 1 + i, 16.0, |ui| card(ui, c, CARD, false, None, acts));
        }
    }).1;
    (reached_end, clicked.is_some())
}

/// Songs laid out in columns of `rows`, scrolling sideways (Quick picks). Clicking a
/// song starts its radio. Returns whether the arrows reached the end, where there can be
/// `more` to bring in.
#[allow(clippy::too_many_arguments)]
fn song_grid(ui: &mut Ui, rows_ctx: &Rows, liked: &HashSet<String>, acts: &mut Vec<Action>, id: &str, title: &str, strap: Option<&str>, tracks: &[Track], rows: usize, play_all: bool, more: bool, hide: Option<&mut bool>) -> bool {
    let tracks: Vec<&Track> = tracks.iter().filter(|t| rows_ctx.shows(t)).collect();
    let g = arrive::group(ui, id);
    let action = (play_all && !tracks.is_empty()).then_some(crate::tr!("ui-play-all"));
    let ((l, r), play) = arrive::item(ui, g, 0, 10.0, |ui| shelf_header_action(ui, title, strap, None, Some(shelf_arrows(ui, id, more)), action, hide));
    if play {
        acts.push(Action::PlayAll(tracks.iter().copied().cloned().collect()));
    }
    let nudge = r as i32 - l as i32;
    // Columns of about 360 that fill the width exactly, so the shelf rests on whole ones.
    let avail = ui.available_width();
    let cols = ((avail + 16.0) / (360.0 + 16.0)).round().max(1.0);
    let col_w = ((avail + 16.0) / cols - 16.0).max(1.0);
    let mut picked = None;
    let dur_w = widgets::list_dur_w(ui, tracks.iter().copied());
    let (_, reached_end) = h_scroll(ui, id, nudge, tracks.len().div_ceil(rows.max(1)), col_w, 16.0, |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        for (c, col) in tracks.chunks(rows.max(1)).enumerate() {
            ui.allocate_ui(vec2(col_w, rows as f32 * 60.0), |ui| {
                ui.set_width(col_w);
                ui.vertical(|ui| {
                    for (i, t) in col.iter().enumerate() {
                        let o = RowOpts { dur_w, ..rows_ctx.opts(liked, t, None, false) };
                        let resp = arrive::item(ui, g, 1 + c + i, 10.0, |ui| track_row(ui, t, &o, acts));
                        if widgets::row_activated(ui, &resp, rows_ctx.transfer_pick) {
                            picked = Some(c * rows + i);
                        }
                    }
                });
            });
        }
    });
    if let Some(i) = picked {
        acts.push(rows_ctx.open_song(Track::clone(tracks[i])));
    }
    reached_end
}

/// Where a song list lives: the page its selection belongs to, and whether it's your own
/// playlist (so songs can be taken out of it).
struct ListCtx<'a> {
    sel: &'a mut Selection,
    find: &'a ListFind,
    drag: &'a mut Option<RowDrag>,
    /// Rows can be dragged into another order.
    movable: bool,
    page: &'a Page,
    own: bool,
    /// The album or podcast show the rows are of: rows by just its own artists (or the show)
    /// leave their artist line out, and the rest link their credits through its own songs.
    album: Option<&'a Collection>,
    playlist_numbers: bool,
}

/// A song is by the album's own artists (in any order), so its row needn't name them:
/// only features, compilations and the like show who's on each song. The same artist is
/// the same profile where both are linked, else the same name (in any case).
fn by_album_artists(song: &[Link], album: &[Link]) -> bool {
    let same = |a: &Link, b: &Link| match (&a.id, &b.id) {
        (Some(x), Some(y)) => x == y,
        _ => a.name.to_lowercase() == b.name.to_lowercase(),
    };
    !album.is_empty() && song.len() == album.len() && song.iter().all(|a| album.iter().any(|b| same(a, b)))
}

/// Who the rows on an album's or podcast show's page needn't name: the album's artists, or
/// the show itself (the page's own `artists` are its channel).
fn page_artists(c: &Collection) -> Cow<'_, [Link]> {
    c.show().map_or(Cow::Borrowed(&c.artists), |show| Cow::Owned(vec![show]))
}

/// A row's artists: whether they're just the album's own (`album_artists`), and whether
/// they get a column of their own (`artist_col`). The column is for lists of many artists'
/// songs; an album's rows all keep them on the line under the title, features and
/// compilations too, the same on every row.
fn row_artists(song: &[Link], album: Option<&[Link]>, column: bool) -> (bool, bool) {
    (album.is_some_and(|a| by_album_artists(song, a)), column && album.is_none())
}

/// A long song list; only the rows on screen are built. Clicking one plays `tracks` from it,
/// or picks it while selecting: Ctrl-click picks one song, Shift-click a run of them.
#[allow(clippy::too_many_arguments)]
fn list(ui: &mut Ui, rows: &Rows, liked: &HashSet<String>, tracks: &[Track], show_album: bool, number: impl Fn(usize, &Track) -> Option<usize>, cx: ListCtx, acts: &mut Vec<Action>) {
    let ListCtx { sel, find, drag, movable, page, own, album, playlist_numbers } = cx;
    let shown = find.rows(page, tracks);
    let selecting = sel.on(page);
    let plays_col = tracks.iter().any(|t| t.plays.is_some());
    let dur_w = widgets::list_dur_w(ui, tracks);
    // Only the whole list in its own order has an order to change. Hidden explicit songs
    // aside: rows are dragged among the ones on show, then counted back in the whole list.
    let movable = movable && !selecting && !find.searching(page) && !find.reordered(page);
    let n = shown.as_ref().map_or(tracks.len(), |s| s.len());
    // Rows on show changing mid-drag (find typed into) make it another list: the drag ends.
    let (drag_list, top) = (egui::Id::unique(("list", page)).with(&shown), ui.cursor().top());
    if let Some(target_id) = widgets::scroll_to_song_target(ui)
        && let Some(k) = (0..n).find(|&k| {
            let i = shown.as_ref().map_or(k, |s| s[k]);
            tracks[i].id == target_id
        })
    {
        widgets::try_scroll_to_list_index(ui, top, k);
    }
    let g = arrive::group(ui, ("list", page));
    let own_artists = album.map(page_artists);
    widgets::visible_rows(ui, n, |ui, k| {
        let i = shown.as_ref().map_or(k, |s| s[k]);
        let t = &tracks[i];
        // Keyed on the song as well as the place: a song's open menu closes when the order
        // changes under it, instead of turning into another song's.
        ui.push_id(&t.id, |ui| {
            // Any song can be dragged onto a playlist in the sidebar.
            row_drag::grip(ui, drag, drag_list, k, t);
            let (album_artists, artist_col) = row_artists(&t.artists, own_artists.as_deref(), rows.artist_column);
            let o = RowOpts {
                playlist_number: playlist_numbers.then_some((i + 1, tracks.len())),
                selected: selecting.then(|| sel.rows.contains(&i)),
                focused: Some(sel.is_focused(page, i)),
                remove: match page {
                    Page::Library(LibTab::Recognized) => Some(widgets::RemoveFrom::Recognized),
                    _ => own.then_some(widgets::RemoveFrom::PageRow(i)),
                },
                plays_col,
                dur_w,
                album_artists,
                artist_col,
                ..rows.opts(liked, t, number(i, t), show_album)
            };
            let credit_video = album.map(|album| album.artist_credit_video(i, &t.id));
            let resp = arrive::item(ui, g, k, 10.0, |ui| widgets::track_row_with_artist_links(ui, t, &o, credit_video, acts));
            // A run of picks is of the rows on show, in their order on screen.
            let click = widgets::row_click(ui, &resp, rows.transfer_pick, selecting, sel.active);
            if sel.click(page, i, shown.as_deref(), click) {
                acts.push(rows.play(play_from(find, page, tracks, Some(i))));
            }
        });
    });
    // An album's rows show numbers instead of covers.
    if n > 0 && number(0, &tracks[0]).is_none() {
        super::prefetch::rows(ui, top, n, |k| &tracks[shown.as_ref().map_or(k, |s| s[k])]);
    }
    if !movable {
        row_drag::carry(ui, drag, drag_list);
    } else if let Some(d) = row_drag::feedback(ui, drag, drag_list, row_drag::Rows { top, first: 0, lowest: 0, end: n, accent: rows.accent, spaced: None }) {
        // Past the last row on show is the end of the whole list.
        let whole = |r: usize| shown.as_ref().map_or(r, |s| s.get(r).copied().unwrap_or(tracks.len()));
        acts.push(Action::PlaylistMove { from: whole(d.from), gap: whole(d.gap), id: d.id });
    }
}

/// Whether a playlist is one of yours or saved to the library: known, or not yet while the
/// library is still loading (then a remembered Most played is kept, not dropped).
#[derive(Clone, Copy, PartialEq, Eq)]
enum InLibrary {
    Yes,
    No,
    /// The library hasn't arrived yet and nothing cached says it's in it.
    Unknown,
}

impl InLibrary {
    /// Most played is offered: it's in the library, or may be once it loads.
    fn offered(self) -> bool {
        self != Self::No
    }

    /// The library says it isn't in it: an order it no longer offers goes back to its own.
    fn gone(self) -> bool {
        self == Self::No
    }
}

/// The Sort button and the box that narrow a page's song list, against the right edge of
/// its row of buttons.
fn find_box_right(ui: &mut Ui, find: &mut ListFind, sel: &mut Selection, page: &Page, tracks: &[Track]) {
    find_tools(ui, find, sel, page, tracks, &[], false, false, &mut Vec::new(), true, InLibrary::No);
}

/// The Sort button, then the find box; `right`: against the right edge of the row. Your own
/// playlist (`saved` has its orders) gets YouTube Music's Sort, the rest the app's own;
/// `busy`: it can't be sorted for now; `sorting`: because a sort of it is under way.
/// `in_library`: the playlist is one of yours or saved to the library, so it offers Most played.
#[allow(clippy::too_many_arguments)]
fn find_tools(ui: &mut Ui, find: &mut ListFind, sel: &mut Selection, page: &Page, tracks: &[Track], saved: &[PlaylistSort], busy: bool, sorting: bool, acts: &mut Vec<Action>, right: bool, in_library: InLibrary) {
    let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    // A row of its own height: on a line of its own (under the page's buttons) the rest of
    // the page's height would be taken, with the row centred in it.
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), layout, |ui| {
        if right {
            find_field(ui, find, sel, page, tracks, super::find::BOX_W);
        }
        match page {
            Page::Playlist(id) if !saved.is_empty() => saved_sort_pill(ui, find, page, id, saved, busy, sorting, acts, false, in_library),
            _ => sort_pill(ui, find, page, false, in_library),
        }
        if !right {
            find_field(ui, find, sel, page, tracks, super::find::BOX_W);
        }
    });
}

/// The compact header's find box and Sort button, on a row of their own over the list: Sort
/// at its right end, the box as wide as that leaves. No row at all with neither to show.
#[allow(clippy::too_many_arguments)]
fn find_row(ui: &mut Ui, find: &mut ListFind, sel: &mut Selection, page: &Page, tracks: &[Track], saved: &[PlaylistSort], busy: bool, sorting: bool, acts: &mut Vec<Action>, in_library: InLibrary) {
    let (sorts, finds) = (!sort_options(page, in_library).is_empty() && !find.holding(page), find.shows(page, tracks));
    if !sorts && !finds {
        return;
    }
    let compact = finds && ui.available_width() < super::find::BOX_W + SORT_W;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        match page {
            Page::Playlist(id) if !saved.is_empty() => saved_sort_pill(ui, find, page, id, saved, busy, sorting, acts, compact, in_library),
            _ => sort_pill(ui, find, page, compact, in_library),
        }
        find_field(ui, find, sel, page, tracks, f32::INFINITY);
    });
    ui.add_space(16.0);
}

/// What's looked for changing leaves no picks behind that can't be seen.
fn find_field(ui: &mut Ui, find: &mut ListFind, sel: &mut Selection, page: &Page, tracks: &[Track], widest: f32) {
    if find.show(ui, page, tracks, widest) && sel.page.as_ref() == Some(page) {
        sel.rows.clear();
        sel.anchor = None;
    }
}

/// The room [`sort_pill`] takes, at its widest.
const SORT_W: f32 = 175.0;

/// The orders `page`'s list can be shown in, its own order first. None for an album, which
/// keeps its track order. `in_library`: a playlist of yours or saved to the library, which
/// gets Most played; the rest of a playlist's orders don't depend on it.
fn sort_options(page: &Page, in_library: InLibrary) -> Vec<(Sort, &'static str)> {
    // Lists that come newest first can turn around. Loading YouTube Music's own sorts just to
    // look can't be used: past the first 100 songs its pages come back unsorted. (Your own
    // playlists use its menu instead, which saves the order: see `saved_sort_pill`.)
    let (own, newest_first, most_played) = match page {
        Page::Playlist(id) if id == super::LIKED_MUSIC => (crate::tr!("ui-recently-liked"), true, true),
        // A podcast show lists episodes, not songs.
        Page::Playlist(id) if crate::ytm::is_show(id) => (crate::tr!("ui-custom-order"), false, false),
        // A playlist in the library: this computer's own plays of its songs.
        Page::Playlist(_) => (crate::tr!("ui-custom-order"), false, in_library.offered()),
        // Liked songs, as its own page: this computer's own plays of them.
        Page::Library(LibTab::Songs) => (crate::tr!("ui-recently-liked"), true, true),
        Page::Library(LibTab::Saved) => (crate::tr!("ui-recently-added"), true, true),
        Page::Library(LibTab::History) => (crate::tr!("ui-recently-played"), true, false),
        Page::Library(LibTab::Uploads) => (crate::tr!("ui-recently-added"), true, true),
        Page::Library(LibTab::Downloads) => (crate::tr!("ui-newest-first"), true, true),
        Page::Library(LibTab::Recognized) => (crate::tr!("ui-newest-first"), true, false),
        Page::Library(LibTab::Cached) => (crate::tr!("ui-recently-played"), true, false),
        Page::Library(LibTab::Playlists | LibTab::Albums | LibTab::Artists | LibTab::Podcasts) => return vec![(Sort::Default, crate::tr!("ui-recent")), (Sort::Title, "A–Z"), (Sort::TitleDesc, "Z–A")],
        _ => return Vec::new(),
    };
    let mut options = vec![(Sort::Default, own)];
    if newest_first {
        options.push((Sort::Reversed, crate::tr!("ui-oldest-first")));
    }
    options.extend([(Sort::Title, crate::tr!("ui-title")), (Sort::Artist, crate::tr!("ui-artist")), (Sort::Album, crate::tr!("ui-album")), (Sort::Duration, crate::tr!("ui-duration"))]);
    if most_played {
        options.push((Sort::MostPlayed, crate::tr!("ui-most-played")));
    }
    options
}

/// A list's Sort button, with its orders in a menu. Away while the list is still coming in.
fn sort_pill(ui: &mut Ui, find: &mut ListFind, page: &Page, compact: bool, in_library: InLibrary) {
    let options = sort_options(page, in_library);
    if options.is_empty() || find.holding(page) {
        return;
    }
    let mut now = find.sort(page);
    // An order this list no longer offers (a playlist taken out of the library): its own
    // again. While the library is still loading, a remembered one is kept for when it comes.
    if in_library.gone() && now != Sort::Default && !options.iter().any(|(s, _)| *s == now) {
        find.set_sort(page, Sort::Default);
        now = Sort::Default;
    }
    let label = match options.iter().find(|(s, _)| *s == now && now != Sort::Default) {
        Some((_, name)) => tr!("ui-sort-by", name = *name),
        None => crate::tr!("ui-sort").to_owned(),
    };
    let resp = if compact {
        widgets::custom_icon_pill(ui, &label, false, |ui, c, fg| super::vector::lucide(ui, super::vector::ARROW_UP_DOWN, c, 17.0, fg))
    } else {
        pill(ui, &label, None, false)
    };
    let resp = if now == Sort::MostPlayed { resp.on_hover_text(crate::tr!("ui-most-played-hint")) } else { resp };
    widgets::menu_popup(&resp).show(|ui| {
        widgets::menu_body(ui, 190.0);
        for (s, name) in options {
            let picked = if s == Sort::MostPlayed {
                widgets::menu_choice_hint(ui, name, s == now, crate::tr!("ui-most-played-hint"))
            } else {
                widgets::menu_choice(ui, name, s == now)
            };
            if picked {
                find.set_sort(page, s);
            }
        }
    });
}

/// Your own playlist's Sort button: YouTube Music's orders, saved to the playlist as there,
/// which then loads again in the new order, and this computer's own Most played. Away while
/// the list is still coming in.
#[allow(clippy::too_many_arguments)]
fn saved_sort_pill(ui: &mut Ui, find: &mut ListFind, page: &Page, id: &str, saved: &[PlaylistSort], busy: bool, sorting: bool, acts: &mut Vec<Action>, compact: bool, in_library: InLibrary) {
    if find.holding(page) {
        return;
    }
    let mut now = find.sort(page);
    // It comes in the order picked here: none of the app's own sorts on top, but for Most
    // played, which stays on this computer while the playlist is in the library. While the
    // library is still loading, a remembered one is kept for when it comes.
    if now != Sort::Default && (now != Sort::MostPlayed || in_library.gone()) {
        find.set_sort(page, Sort::Default);
        now = Sort::Default;
    }
    // One sort at a time: what's ticked is stale until the playlist has loaded again.
    let label = match now {
        Sort::MostPlayed => tr!("ui-sort-by", name = crate::tr!("ui-most-played")),
        _ => match saved.iter().find(|s| s.on && !s.manual) {
            _ if sorting => crate::tr!("ui-sorting").to_owned(),
            Some(s) => tr!("ui-sort-by", name = s.name.as_str()),
            None => crate::tr!("ui-sort").to_owned(),
        },
    };
    let resp = ui.add_enabled_ui(!busy, |ui| {
        if compact {
            widgets::custom_icon_pill(ui, &label, false, |ui, c, fg| super::vector::lucide(ui, super::vector::ARROW_UP_DOWN, c, 17.0, fg))
        } else {
            pill(ui, &label, None, false)
        }
    }).inner;
    let resp = if now == Sort::MostPlayed { resp.on_hover_text(crate::tr!("ui-most-played-hint")) } else { resp };
    widgets::menu_popup(&resp).show(|ui| {
        widgets::menu_body(ui, 190.0);
        for s in saved {
            if widgets::menu_choice(ui, &s.name, s.on && now != Sort::MostPlayed) {
                // Back to this order: the one it already loads in needs no request.
                find.set_sort(page, Sort::Default);
                if !s.on {
                    acts.push(Action::SortPlaylist(id.to_owned(), s.actions.clone()));
                }
            }
        }
        if in_library.offered() && widgets::menu_choice_hint(ui, crate::tr!("ui-most-played"), now == Sort::MostPlayed, crate::tr!("ui-most-played-hint")) && now != Sort::MostPlayed {
            find.set_sort(page, Sort::MostPlayed);
        }
    });
}

/// A list page's "Select" button: turns select mode on and off.
fn select_pill(ui: &mut Ui, sel: &mut Selection, page: &Page) {
    let on = sel.on(page);
    if pill(ui, if on { crate::tr!("ui-done") } else { crate::tr!("ui-select") }, Some(icon::LIST_CHECKS), false).clicked() {
        if on { sel.clear() } else { sel.start(page) }
    }
}

/// The songs a page lists, and whether they're your own playlist's.
fn selectable<'a>(app: &'a App, page: &Page) -> Option<(&'a [Track], bool)> {
    match page {
        Page::Album(id) | Page::Playlist(id) => {
            app.opened(id).map(|o| &o.c).map(|c| (c.tracks.as_slice(), app.logged_in && c.owned && !c.is_album))
        }
        Page::Library(LibTab::Songs) => app.opened(super::LIKED_MUSIC).map(|o| (o.c.tracks.as_slice(), false)),
        Page::Library(LibTab::Saved) => app.opened(super::LIBRARY_SONGS).map(|o| (o.c.tracks.as_slice(), false)),
        Page::Library(LibTab::History) => app.history.as_ref().map(|h| (h.tracks.as_slice(), false)),
        Page::Library(LibTab::Uploads) => app.uploads.as_deref().map(|u| (u, false)),
        Page::Library(LibTab::Downloads) => app.downloads.as_deref().map(|d| (d, false)),
        Page::Library(LibTab::Cached) => app.cached.as_deref().map(|c| (c, false)),
        Page::Library(LibTab::Recognized) => Some((app.recognized.songs(), false)),
        _ => None,
    }
}

/// While selecting: a bar floating over the bottom of the page with what to do with the picks.
fn selection_bar(app: &mut App, ctx: &egui::Context, page: &Page, area: Rect) {
    if !app.selection.on(page) {
        return;
    }
    let Some((tracks, own)) = selectable(app, page) else { return };
    // With a list narrowed by find, "all" is what's on show.
    let shown = app.find.rows(page, tracks);
    let n = shown.as_ref().map_or(tracks.len(), |s| s.len());
    // In the order on screen.
    let picked: Vec<Track> = match &shown {
        Some(s) => s.iter().filter(|i| app.selection.rows.contains(i)).map(|&i| tracks[i].clone()).collect(),
        None => app.selection.rows.iter().filter_map(|&i| tracks.get(i).cloned()).collect(),
    };
    let all = !picked.is_empty() && picked.len() == n;
    let all_liked = !picked.is_empty() && picked.iter().all(|t| app.liked.contains(&t.id));
    let unlike_target = all_liked.then(|| egui::Id::unique((page, picked.iter().map(|track| (&track.id, &track.stands_for)).collect::<Vec<_>>())));
    // Labelled buttons when there's room, icons with tooltips when the window is narrow.
    let wide = area.width() > 820.0;
    let button = |ui: &mut Ui, label: &str, glyph: char, primary: bool| {
        if wide { pill(ui, label, Some(glyph), primary) } else { widgets::icon_button(ui, glyph, 18.0, label, false) }
    };
    let mut acts = Vec::new();
    let mut toggle_all = false;
    let mut done = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::unique("selection-bar"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        // Above a floating player bar the page runs under.
        .fixed_pos(pos2(area.center().x, area.bottom() - 18.0 - app.page_insets[1]))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::menu_fill_solid())
                .corner_radius(ui.visuals().menu_corner_radius)
                .inner_margin(egui::Margin { left: 20, right: 10, top: 8, bottom: 8 })
                .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: theme::shade(0.45) })
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let count = if picked.is_empty() { crate::tr!("ui-select-songs").to_owned() } else { tr!("ui-selected-count", count = picked.len()) };
                        ui.label(RichText::new(count).font(theme::semibold(14.0)).color(theme::text()));
                        ui.add_space(10.0);
                        if !picked.is_empty() {
                            if button(ui, crate::tr!("ui-add-playlist"), icon::LIST_PLUS, true).clicked() {
                                acts.push(Action::AddToPlaylist(picked.clone()));
                            }
                            if own && button(ui, crate::tr!("ui-remove-playlist"), icon::LIST_MINUS, false).clicked() {
                                acts.push(Action::RemoveFromPlaylist(app.selection.rows.iter().copied().collect()));
                            }
                            if matches!(page, Page::Library(LibTab::Recognized)) && button(ui, crate::tr!("ui-remove"), icon::LIST_MINUS, false).clicked() {
                                acts.push(Action::RemoveRecognized(picked.iter().map(|t| t.id.clone()).collect()));
                            }
                            let rate = match unlike_target {
                                Some(target) => widgets::unlike_pill(ui, crate::tr!("ui-unlike"), wide, target),
                                None => button(ui, crate::tr!("ui-like"), icon::HEART, false).clicked(),
                            };
                            if rate {
                                acts.push(Action::LikeMany(picked.clone(), !all_liked));
                            }
                            if button(ui, crate::tr!("ui-add-queue"), icon::LIST_MUSIC, false).clicked() {
                                acts.extend(picked.iter().cloned().map(Action::Enqueue));
                            }
                            if !matches!(page, Page::Library(LibTab::Downloads)) && button(ui, crate::tr!("settings-download"), icon::DOWNLOAD, false).clicked() {
                                acts.push(Action::DownloadMany(None, String::new(), Some(picked.clone())));
                            }
                        }
                        toggle_all = button(ui, if all { crate::tr!("ui-select-none") } else { crate::tr!("ui-select-all") }, icon::LIST_CHECKS, false).clicked();
                        done |= widgets::icon_button(ui, icon::X, 18.0, crate::tr!("ui-done-selecting"), false).clicked();
                    });
                });
        });
    if toggle_all {
        let page = page.clone();
        app.selection.start(&page);
        if !all {
            app.selection.rows = shown.map_or_else(|| (0..n).collect(), |s| s.iter().copied().collect());
        }
    }
    if done || !acts.is_empty() {
        app.selection.clear();
    }
    app.actions.extend(acts);
}

// ------------------------------------------------------------------ home

fn home(app: &mut App, ui: &mut Ui, now: f64) {
    if let Some(h) = &app.home
        && !h.chips.is_empty()
    {
        ui.add_space(6.0);
        let g = arrive::group(ui, "home-chips");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for (i, c) in h.chips.iter().enumerate() {
                if arrive::item(ui, g, i, 6.0, |ui| chip(ui, browse_label(&c.title), c.selected)).clicked() {
                    let params = if c.selected { None } else { c.params.clone() };
                    app.actions.push(Action::HomeChip(params));
                }
            }
        });
    }
    // A refresh keeps showing the current feed; the skeleton is only for an empty one.
    if app.home.as_ref().is_none_or(|h| app.home_loading && h.shelves.is_empty()) {
        placeholder(app, ui, now, 3, CARD);
        return;
    }
    let widescreen = app.home_videos && app.home_video_widescreen;
    let rows = Rows::new(app, now);
    let Some(h) = &app.home else { return };
    if h.shelves.is_empty() {
        ui.add_space(40.0);
        ui.label(RichText::new(crate::tr!("nav-empty")).color(theme::text_dim()));
    }
    let mut more_picks = None;
    let picks = crate::model::quick_picks(&h.shelves, app.locale.hl);
    // Each chip's feed scrolls on its own.
    let chip = h.chips.iter().find(|c| c.selected).map(|c| c.title.as_str());
    let mut hide_title = None;
    for (i, s) in h.shelves.iter().enumerate() {
        if app.hidden_home.iter().any(|t| same_home_section(t, &s.title)) {
            continue;
        }
        let mut hide = false;
        let id = format!("{:?}", ("home", i, &s.title, chip));
        let title = home_label(&s.title);
        // For the menus of this shelf's items: no other page offers it.
        ui.data_mut(|d| d.insert_temp(widgets::not_interested_id(), s.not_interested.clone()));
        match &s.kind {
            ShelfKind::Cards(cards) => {
                let cards: Vec<&Card> = cards.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !rows.shows(t))).collect();
                if cards.is_empty() {
                    continue;
                }
                let (strap, thumb) = if s.own { (None, None) } else { (s.strapline.as_deref(), s.strap_thumb.as_deref()) };
                if s.speed_dial {
                    let more = s.more.as_ref().filter(|m| m.id == crate::ytm::LISTEN_AGAIN).and_then(|m| m.params.as_deref());
                    speed_dial_shelf(ui, &app.liked, &mut app.actions, &id, title, strap, thumb, &cards, more, widescreen, Some(&mut hide));
                } else {
                    cards_shelf(ui, &app.liked, &mut app.actions, &id, title, strap, thumb, &cards, widescreen, Some(&mut hide));
                }
            }
            ShelfKind::Songs { tracks, rows: n, episodes } => {
                let more = picks == Some(i) && !h.picks_loading && !h.picks_expanded;
                if song_grid(ui, &rows, &app.liked, &mut app.actions, &id, title, s.strapline.as_deref(), tracks, *n, !*episodes, more, Some(&mut hide)) && more {
                    more_picks = tracks.last().map(|t| t.id.clone());
                }
            }
        }
        if hide {
            hide_title = Some(s.title.clone());
        }
    }
    ui.data_mut(|d| d.remove::<widgets::NotInterested>(widgets::not_interested_id()));
    if let Some(t) = hide_title {
        app.hidden_home.push(t);
    }
    let loading_more = h.loading_more.is_some();
    if let Some(seed) = more_picks
        && let Some(h) = &mut app.home
    {
        h.picks_loading = true;
        app.backend.request(crate::backend::Req::MoreQuickPicks(seed));
    }
    if loading_more {
        widgets::skeleton(ui, now, 1, CARD);
    }
}

/// A Home section's title as Home shows it.
fn home_label(title: &str) -> &str {
    match title {
        "Listen again" | "Speed dial" => tr!("nav-listen-again"),
        "Quick picks" => tr!("nav-quick-picks"),
        "Your mixes" => tr!("nav-your-mixes"),
        _ => browse_label(title),
    }
}

/// Whether two section titles are one section: YouTube Music sends Listen again as Speed
/// dial too, so hiding either hides both.
fn same_home_section(a: &str, b: &str) -> bool {
    let listen_again = |t: &str| matches!(t, "Listen again" | "Speed dial");
    a == b || (listen_again(a) && listen_again(b))
}

/// Card width for a shelf entry: 16:9 widescreen (`CARD_WIDE`) for videos when enabled,
/// otherwise square (`CARD`).
fn card_width(c: &Card, widescreen: bool) -> f32 {
    if widescreen && matches!(&c.target, Target::Song(t) if t.has_video()) { CARD_WIDE } else { CARD }
}

fn draw_card_row(ui: &mut Ui, liked: &HashSet<String>, acts: &mut Vec<Action>, g: Option<f64>, row: &[(usize, &Card, f32)]) {
    ui.spacing_mut().item_spacing.x = 18.0;
    for &(i, c, w) in row {
        let is_liked = matches!(&c.target, Target::Song(t) if liked.contains(&t.id));
        arrive::item(ui, g, 1 + i, 16.0, |ui| card_sized(ui, c, vec2(w, CARD), w > CARD, is_liked, None, acts));
    }
}

/// Cards scrolling sideways under a shelf's title. When `widescreen` is true, video
/// cards render in 16:9 (`CARD_WIDE × CARD`) alongside square `CARD × CARD` cards.
#[allow(clippy::too_many_arguments)]
fn cards_shelf(ui: &mut Ui, liked: &HashSet<String>, acts: &mut Vec<Action>, id: &str, title: &str, strap: Option<&str>, thumb: Option<&str>, cards: &[&Card], widescreen: bool, hide: Option<&mut bool>) {
    cards_shelf_buttons(ui, liked, acts, id, title, strap, thumb, cards, widescreen, &[], hide);
}

/// [`cards_shelf`] with `buttons` in its heading: which of them was clicked.
#[allow(clippy::too_many_arguments)]
fn cards_shelf_buttons(ui: &mut Ui, liked: &HashSet<String>, acts: &mut Vec<Action>, id: &str, title: &str, strap: Option<&str>, thumb: Option<&str>, cards: &[&Card], widescreen: bool, buttons: &[HeaderButton], hide: Option<&mut bool>) -> Option<usize> {
    let g = arrive::group(ui, id);
    let ((l, r), clicked) = arrive::item(ui, g, 0, 10.0, |ui| widgets::shelf_header_buttons(ui, title, strap, thumb, Some(shelf_arrows(ui, id, false)), buttons, hide));
    let nudge = r as i32 - l as i32;
    let row: Vec<(usize, &Card, f32)> = cards.iter().enumerate().map(|(i, &c)| (i, c, card_width(c, widescreen))).collect();
    let widths: Vec<f32> = row.iter().map(|(_, _, w)| *w).collect();
    h_scroll_widths(ui, id, nudge, &widths, 18.0, |ui| draw_card_row(ui, liked, acts, g, &row));
    clicked
}

fn speed_dial_songs(cards: &[&Card]) -> Vec<Track> {
    cards
        .iter()
        .filter_map(|c| match &c.target {
            Target::Song(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// The speed dial shelf: the same cards in two rows, so a page shows twice as many. Its
/// columns scroll sideways as one shelf; its Shuffle plays the shelf's songs in random
/// order, its History opens Library › History and its More Listen again's own page. Its ⋮
/// hides the section like any other Home shelf. On a page too wide for two rows to reach
/// its edge the cards go in one row instead. With widescreen video cards on, a column
/// holds two videos or two square cards, so both rows share one scroll position.
#[allow(clippy::too_many_arguments)]
fn speed_dial_shelf(ui: &mut Ui, liked: &HashSet<String>, acts: &mut Vec<Action>, id: &str, title: &str, strap: Option<&str>, thumb: Option<&str>, cards: &[&Card], more_params: Option<&str>, widescreen: bool, hide: Option<&mut bool>) {
    let g = arrive::group(ui, id);
    let buttons = [
        HeaderButton { glyph: Some(icon::SHUFFLE), ..HeaderButton::new(crate::tr!("ui-shuffle")) },
        HeaderButton::new(crate::tr!("nav-history")),
        HeaderButton::new(crate::tr!("player-more")),
    ];
    let start = usize::from(!cards.iter().any(|c| matches!(c.target, Target::Song(_))));
    let ((l, r), clicked) = arrive::item(ui, g, 0, 10.0, |ui| {
        widgets::shelf_header_buttons(ui, title, strap, thumb, Some(shelf_arrows(ui, id, false)), &buttons[start..], hide)
    });
    match clicked.map(|i| i + start) {
        Some(0) => acts.push(Action::Shuffle(speed_dial_songs(cards))),
        Some(1) => acts.push(Action::Go(Page::Library(LibTab::History))),
        Some(2) => acts.push(Action::Go(Page::ListenAgain(more_params.map(str::to_owned)))),
        _ => {}
    }
    let nudge = r as i32 - l as i32;
    if !speed_dial_wide(cards, widescreen) {
        let rows = speed_dial_rows(cards.len(), widgets::shelf_visible(ui.available_width(), CARD, 18.0));
        h_scroll(ui, id, nudge, cards.len().div_ceil(rows), CARD, 18.0, |ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            for (col, stack) in cards.chunks(rows).enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(CARD);
                    ui.spacing_mut().item_spacing.y = 18.0;
                    for (row, c) in stack.iter().enumerate() {
                        let is_liked = matches!(&c.target, Target::Song(t) if liked.contains(&t.id));
                        arrive::item(ui, g, 1 + col * rows + row, 16.0, |ui| card(ui, c, CARD, is_liked, None, acts));
                    }
                });
            }
        });
        return;
    }
    let columns = speed_dial_columns(cards, widescreen);
    let widths: Vec<f32> = columns.iter().map(|(w, _)| *w).collect();
    if !speed_dial_two_rows(&widths, ui.available_width(), 18.0) {
        let single: Vec<(usize, &Card, f32)> = cards.iter().enumerate().map(|(i, &c)| (i, c, card_width(c, widescreen))).collect();
        let widths: Vec<f32> = single.iter().map(|(_, _, w)| *w).collect();
        h_scroll_widths(ui, id, nudge, &widths, 18.0, |ui| draw_card_row(ui, liked, acts, g, &single));
        return;
    }
    h_scroll_widths(ui, id, nudge, &widths, 18.0, |ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (w, stack) in &columns {
            ui.vertical(|ui| {
                ui.set_width(*w);
                ui.spacing_mut().item_spacing.y = 18.0;
                for &i in stack {
                    let c = cards[i];
                    let is_liked = matches!(&c.target, Target::Song(t) if liked.contains(&t.id));
                    arrive::item(ui, g, 1 + i, 16.0, |ui| card_sized(ui, c, vec2(*w, CARD), *w > CARD, is_liked, None, acts));
                }
            });
        }
    });
}

/// The speed dial's rows: two, its columns of two cards (the last alone when the cards are
/// odd) paged whole, while those columns reach the page's edge. Where `visible` columns
/// would leave it short, one row, which does reach it or shows every card.
fn speed_dial_rows(cards: usize, visible: usize) -> usize {
    if cards.div_ceil(2) >= visible { 2 } else { 1 }
}

/// Whether the speed dial needs the widescreen layout: only with widescreen cards on and
/// a video among its cards. Otherwise it keeps its square columns.
fn speed_dial_wide(cards: &[&Card], widescreen: bool) -> bool {
    cards.iter().any(|c| card_width(c, widescreen) > CARD)
}

/// The widescreen speed dial's columns, as `(width, card indices)`: two videos stacked in
/// a wide column, two square cards in a square one, each column where its first card
/// falls. A card left without a partner of its shape goes in a column of its own at the
/// end, so no column mid-shelf has an empty half.
fn speed_dial_columns(cards: &[&Card], widescreen: bool) -> Vec<(f32, Vec<usize>)> {
    let mut columns: Vec<(f32, Vec<usize>)> = Vec::new();
    // The column waiting for a second card, square and wide.
    let mut open: [Option<usize>; 2] = [None, None];
    for (i, c) in cards.iter().enumerate() {
        let w = card_width(c, widescreen);
        let kind = usize::from(w > CARD);
        match open[kind].take() {
            Some(col) => columns[col].1.push(i),
            None => {
                open[kind] = Some(columns.len());
                columns.push((w, vec![i]));
            }
        }
    }
    let (pairs, lone): (Vec<_>, Vec<_>) = columns.into_iter().partition(|(_, stack)| stack.len() == 2);
    pairs.into_iter().chain(lone).collect()
}

/// Whether the widescreen speed dial's columns (`widths`) reach the page's edge (`full`
/// wide); on a wide page where two rows would end short, one row goes instead.
fn speed_dial_two_rows(widths: &[f32], full: f32, gap: f32) -> bool {
    let visible = widgets::shelf_visible(full, CARD, gap);
    let edge = visible as f32 * (CARD + gap) - gap;
    let row = if widths.is_empty() { 0.0 } else { widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32 };
    row + 1e-3 >= edge
}

// ------------------------------------------------------------------ listen again

/// Listen again's own page: every song, album and playlist to hear again, in a grid. The
/// next page loads as the end comes near, until YouTube Music has no more.
fn listen_again(app: &mut App, ui: &mut Ui, params: &Option<String>, now: f64) {
    page_title(ui, crate::tr!("nav-listen-again"));
    if !app.logged_in {
        sign_in_prompt(app, ui);
        return;
    }
    if app.listen_again.as_ref().is_none_or(|l| &l.params != params) {
        placeholder(app, ui, now, 3, CARD);
        return;
    }
    ui.add_space(14.0);
    let rows = Rows::new(app, now);
    let Some(l) = &app.listen_again else { return };
    let cards: Vec<&Card> = l.cards.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !rows.shows(t))).collect();
    if cards.is_empty() && l.continuation.is_none() {
        ui.add_space(20.0);
        ui.label(RichText::new(crate::tr!("nav-empty")).color(theme::text_dim()));
    }
    let g = arrive::group(ui, "listen-again");
    let acts = &mut app.actions;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(20.0, 22.0);
        for (i, c) in cards.iter().enumerate() {
            let is_liked = matches!(&c.target, Target::Song(t) if app.liked.contains(&t.id));
            arrive::item(ui, g, i, 16.0, |ui| card(ui, c, CARD, is_liked, None, acts));
        }
    });
    // While there's another page, cards still to come end the list; the next page is
    // asked for once they're less than a screen away, one page at a time.
    let mut load = false;
    if l.continuation.is_some() {
        let top = ui.cursor().top();
        widgets::skeleton(ui, now, 1, CARD);
        let near = Rect::from_x_y_ranges(ui.max_rect().x_range(), top - 600.0..=ui.cursor().top());
        load = !l.loading_more && ui.is_rect_visible(near);
    }
    if load
        && let Some(l) = &mut app.listen_again
        && let Some(token) = l.continuation.clone()
    {
        l.loading_more = true;
        l.used.insert(token.clone());
        app.backend.request(crate::backend::Req::ListenAgainMore(token));
    }
}

// ------------------------------------------------------------------ explore

fn explore(app: &mut App, ui: &mut Ui, now: f64) {
    page_title(ui, crate::tr!("nav-explore"));
    if app.explore.is_none() {
        placeholder(app, ui, now, 2, CARD);
        return;
    }
    let rows = Rows::new(app, now);
    // Out of the app while it's drawn: the charts' place can show that they load.
    let Some(e) = app.explore.take() else { return };
    let new = if app.logged_in { crate::tr!("nav-new-releases-for-you") } else { crate::tr!("nav-new-releases") };
    // Show all where YouTube Music lists more than the row's pick of them.
    if e.new_all.len() > e.new_albums.len() {
        if card_row_show_all(ui, "ex-new", new, &e.new_albums, &mut app.actions) {
            app.actions.push(Action::Go(Page::NewReleases));
        }
    } else {
        card_row(ui, "ex-new", new, &e.new_albums, &mut app.actions);
    }
    let picked = charts_country_picker(ui, &e, app.charts_country.as_deref());
    if e.asked != app.charts_country {
        // Another country's: not shown as the picked one's while those load, or if they can't.
        placeholder(app, ui, now, 1, CARD);
    } else {
        if !e.top.is_empty() {
            song_grid(ui, &rows, &app.liked, &mut app.actions, "ex-top", crate::tr!("nav-top-songs"), None, &e.top, 4, true, false, None);
        }
        card_row(ui, "ex-charts", crate::tr!("nav-charts"), &e.charts, &mut app.actions);
    }
    for g in &e.moods {
        mood_grid(ui, g, &mut app.actions);
    }
    app.explore = Some(e);
    if picked.is_some() {
        app.charts_country = picked;
        app.refresh();
    }
}

/// The country the charts below are for, `asked` for or YouTube Music's own choice, and the
/// others to pick from. Returns a newly picked one.
fn charts_country_picker(ui: &mut Ui, e: &super::Explore, asked: Option<&str>) -> Option<String> {
    let theirs = e.countries.iter().find(|c| c.1)?.0.as_str();
    let shown = asked.filter(|_| e.asked.as_deref() != asked).unwrap_or(theirs);
    let mut picked = None;
    ui.add_space(26.0);
    let btn = dropdown_button(ui, &charts_country_name(shown), 210.0, tr!("nav-charts-country")).on_hover_text(tr!("nav-charts-country"));
    widgets::menu_popup(&btn).show(|ui| {
        widgets::menu_body(ui, 260.0);
        dropdown_list(ui, 320.0, |ui| {
            for (code, _) in &e.countries {
                if option_row(ui, &charts_country_name(code), code == shown).clicked() {
                    picked = (code != shown).then(|| code.clone());
                    ui.close();
                }
            }
        });
    });
    picked
}

fn charts_country_name(code: &str) -> String {
    if code == crate::ytm::GLOBAL { tr!("nav-charts-global").to_owned() } else { crate::i18n::country_name(code) }
}

/// Explore's Show all for new releases: every new album and single YouTube Music lists,
/// in a grid.
fn new_releases(app: &mut App, ui: &mut Ui, now: f64) {
    page_title(ui, crate::tr!("nav-new-albums-singles"));
    if app.explore.is_none() {
        placeholder(app, ui, now, 3, CARD);
        return;
    }
    let Some(e) = &app.explore else { return };
    let acts = &mut app.actions;
    ui.add_space(14.0);
    let g = arrive::group(ui, "new-releases");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(20.0, 22.0);
        for (i, c) in e.new_all.iter().enumerate() {
            arrive::item(ui, g, i, 16.0, |ui| card(ui, c, CARD, false, None, acts));
        }
    });
}

/// Translate standard browse labels while keeping YouTube's titles and filter params intact.
pub(super) fn browse_label(title: &str) -> &str {
    match title {
        "Moods & genres" => tr!("nav-mood-genres"),
        "Podcasts" => tr!("nav-podcasts"),
        "Moods & moments" => tr!("mood-group-moments"),
        "Genres" => tr!("mood-group-genres"),
        "Autumn" => tr!("mood-autumn"),
        "Chill" => tr!("mood-chill"),
        "Commute" => tr!("mood-commute"),
        "Energize" => tr!("mood-energize"),
        "Feel good" => tr!("mood-feel-good"),
        "Focus" => tr!("mood-focus"),
        "Gaming" => tr!("mood-gaming"),
        "Party" => tr!("mood-party"),
        "Relax" => tr!("mood-relax"),
        "Romance" => tr!("mood-romance"),
        "Sad" => tr!("mood-sad"),
        "Sleep" => tr!("mood-sleep"),
        "Summer" => tr!("mood-summer"),
        "Winter" => tr!("mood-winter"),
        "Workout" => tr!("mood-workout"),
        "African" => tr!("genre-african"),
        "Arabic" => tr!("genre-arabic"),
        "Blues" => tr!("genre-blues"),
        "Bollywood & Indian" => tr!("genre-bollywood"),
        "Classical" => tr!("genre-classical"),
        "Country & Americana" => tr!("genre-country"),
        "Dance & electronic" => tr!("genre-dance"),
        "Decades" => tr!("genre-decades"),
        "Family" => tr!("genre-family"),
        "Folk & acoustic" => tr!("genre-folk"),
        "German hip-hop" => tr!("genre-german-hip-hop"),
        "German pop" => tr!("genre-german-pop"),
        "Hip-hop" => tr!("genre-hip-hop"),
        "Indie & alternative" => tr!("genre-indie"),
        "J-Pop" => tr!("genre-j-pop"),
        "Jazz" => tr!("genre-jazz"),
        "K-Pop" => tr!("genre-k-pop"),
        "Latin" => tr!("genre-latin"),
        "Mandopop & cantopop" => tr!("genre-mandopop"),
        "Metal" => tr!("genre-metal"),
        "Pop" => tr!("genre-pop"),
        "R&B & soul" => tr!("genre-rnb"),
        "Reggae & caribbean" => tr!("genre-reggae"),
        "Rock" => tr!("genre-rock"),
        "Schlager" => tr!("genre-schlager"),
        "Soundtracks & musicals" => tr!("genre-soundtracks"),
        "Throwback" => tr!("home-throwback"),
        "Song mixes" => tr!("home-song-mixes"),
        _ => title,
    }
}

/// A group of Moods & genres: its categories in as many columns as fit, each opening its page.
fn mood_grid(ui: &mut Ui, g: &crate::ytm::MoodGroup, acts: &mut Vec<Action>) {
    let arr = arrive::group(ui, ("moods", &g.title));
    arrive::item(ui, arr, 0, 10.0, |ui| shelf_header(ui, browse_label(&g.title), None, None, None));
    let gap = 14.0;
    let w = ui.available_width();
    let cols = ((w + gap) / (190.0 + gap)).floor().max(1.0);
    // A little under the exact share, so rounding never pushes the last one to a new line.
    let bw = ((w - gap * (cols - 1.0)) / cols - 0.5).max(60.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for (i, m) in g.moods.iter().enumerate() {
            if arrive::item(ui, arr, 1 + i / 2, 10.0, |ui| mood_button(ui, m, bw)).clicked() {
                acts.push(Action::Go(Page::Mood(m.params.clone())));
            }
        }
    });
}

/// A category's button: its name, and the stripe of its own colour down the left edge.
fn mood_button(ui: &mut Ui, m: &crate::ytm::Mood, w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 48.0), Sense::click());
    let title = browse_label(&m.title);
    let resp = named(resp, title).on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let radius = (crate::preset::active().chrome.radius * 0.4).clamp(4.0, 12.0) as u8;
    let p = ui.painter();
    p.rect_filled(rect, radius, theme::glass(0.08 + 0.06 * h));
    let [_, r, g, b] = m.color.to_be_bytes();
    let stripe = Rect::from_min_size(rect.min, vec2(6.0, rect.height()));
    p.rect_filled(stripe, egui::CornerRadius { nw: radius, sw: radius, ne: 0, se: 0 }, Color32::from_rgb(r, g, b));
    let font = theme::semibold(14.5);
    let y = rect.center().y - ui.fonts_mut(|f| f.row_height(&font)) / 2.0;
    widgets::text_at(ui, pos2(rect.left() + 20.0, y), title, font, theme::text(), w - 28.0);
    resp
}

/// A Moods & genres category: its shelves of playlists.
fn mood(app: &mut App, ui: &mut Ui, params: &str, now: f64) {
    let Some(m) = app.mood.as_ref().filter(|m| m.params == params) else {
        placeholder(app, ui, now, 3, CARD);
        return;
    };
    page_title(ui, browse_label(&m.title));
    let rows = Rows::new(app, now);
    for (i, s) in m.shelves.iter().enumerate() {
        let id = format!("{:?}", ("mood", i, &s.title, params));
        match &s.kind {
            ShelfKind::Cards(cards) => {
                let cards: Vec<&Card> = cards.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !rows.shows(t))).collect();
                if !cards.is_empty() {
                    cards_shelf(ui, &app.liked, &mut app.actions, &id, &s.title, s.strapline.as_deref(), s.strap_thumb.as_deref(), &cards, false, None);
                }
            }
            ShelfKind::Songs { tracks, rows: n, episodes } => {
                song_grid(ui, &rows, &app.liked, &mut app.actions, &id, &s.title, s.strapline.as_deref(), tracks, *n, !*episodes, false, None);
            }
        }
    }
}

pub(super) fn page_title(ui: &mut Ui, title: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(title).font(theme::bold(34.0)).color(theme::text()));
}

// ------------------------------------------------------------------ search

fn search(app: &mut App, ui: &mut Ui, q: &str, now: f64) {
    // The pick banner draws above the page, in `page`; this page's rows pick for the match.
    let pick = app.xfer.picking.is_some();
    if let Some(section) = app.search_all_shown() {
        search_all(app, ui, q, section, pick, now);
        return;
    }
    if app.logged_in {
        scope_tabs(app, ui, q);
    }
    let scope = app.scope_for(q);
    if shown_results(&app.search, &app.scoped, q, scope).is_none() {
        placeholder(app, ui, now, 2, CARD);
        return;
    }
    let rows = Rows::new(app, now);
    // A song played from here starts its radio, as in YouTube Music, rather than the other
    // results queued after it; the one playing pauses or resumes.
    let current = app.playing_song();
    let play = |t: &Track| search_play(t, pick, &current);
    let Some(r) = shown_results(&app.search, &app.scoped, q, scope) else { return };
    // Songs, Videos and the shelves of YouTube Music's own picks open in full from their
    // Show all.
    let mut show_all: Option<SearchSection> = None;
    let acts = &mut app.actions;
    let liked = &app.liked;
    // Songs here can be dragged onto a playlist in the sidebar, but not into another order.
    let drag = &mut app.row_drag;
    let ids = |section: &str| egui::Id::unique(("search", section));
    // Each search's shelves scroll on their own: one scrolled for an earlier query
    // doesn't open scrolled here.
    let shelf = |name: &str| format!("s-{name}-{scope:?}-{q}");
    let tracks: Vec<&Track> = r.tracks.iter().filter(|t| rows.shows(t)).collect();
    let videos: Vec<&Track> = r.videos.iter().filter(|t| rows.shows(t)).collect();
    let episodes: Vec<&Track> = r.episodes.iter().filter(|t| rows.shows(t)).collect();
    // A list whose rows are all hidden (explicit ones, say) can still have more to show.
    let more = r.tracks_more.is_some() || r.videos_more.is_some();
    if !more && tracks.is_empty() && videos.is_empty() && r.artists.is_empty() && r.albums.is_empty() && r.playlists.is_empty() && r.community.is_empty() && r.podcasts.is_empty() && episodes.is_empty() {
        page_title(
            ui,
            match scope {
                Scope::Everywhere => crate::tr!("nav-no-results"),
                Scope::Library => crate::tr!("nav-no-library-results"),
                Scope::Uploads => crate::tr!("nav-no-upload-results"),
            },
        );
        return;
    }
    // The spelling the answer went by, as it says so.
    match &r.spelling {
        Some(Spelling::ShowingFor(words)) => {
            ui.add_space(6.0);
            ui.label(RichText::new(tr!("nav-showing-results-for", query = words.as_str())).font(theme::regular(14.0)).color(theme::text_dim()));
        }
        Some(Spelling::DidYouMean(words)) => {
            ui.add_space(6.0);
            let text = RichText::new(tr!("nav-did-you-mean", query = words.as_str())).font(theme::regular(14.0)).color(theme::text_dim());
            if ui.add(egui::Label::new(text).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(Action::Go(Page::Search(words.clone())));
            }
        }
        None => {}
    }
    ui.add_space(8.0);
    // YouTube Music's own Top result, unless it's a song or video that's hidden here.
    let hide_videos = app.hide_search_videos;
    let own_top = r.top.as_ref().filter(|c| match &c.target {
        Target::Song(t) => rows.shows(t) && !(hide_videos && t.video),
        _ => true,
    });
    // Without one (your library, your uploads): the first artist when the query names
    // one, otherwise the first song.
    let top_card = |ui: &mut Ui, acts: &mut Vec<Action>| {
        if let Some(top) = own_top {
            let liked_top = matches!(&top.target, Target::Song(t) if liked.contains(&t.id));
            top_result(ui, top, liked_top, pick, acts);
        } else if let Some(top) = r.artists.first().filter(|a| a.title.eq_ignore_ascii_case(q.trim())) {
            top_result(ui, top, false, false, acts);
        } else if let Some(t) = tracks.first().copied() {
            let c = Card {
                title: t.title.clone(),
                subtitle: format!("{} • {}", tr!("ui-song"), t.artist_line()),
                thumbs: t.thumbs.clone(),
                target: Target::Song(t.clone()),
                round: false,
                links: t.artists.clone(),
                album: None,
                album_explicit: false,
            };
            top_result(ui, &c, liked.contains(&t.id), pick, acts);
        }
    };
    let mut songs = |ui: &mut Ui, acts: &mut Vec<Action>| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                // The pill's height from the start, so the heading is centred beside it.
                if !pick && !tracks.is_empty() {
                    ui.set_min_height(38.0);
                }
                ui.label(RichText::new(crate::tr!("nav-songs")).font(theme::bold(24.0)));
                // A song played alone starts its radio; this plays the songs found, in order
                // (these and More songs), as a list does.
                if !pick && !tracks.is_empty() && pill(ui, crate::tr!("ui-play"), Some(icon::PLAY), true).clicked() {
                    acts.push(Action::PlayFound(tracks.iter().map(|&t| t.clone()).collect(), 0));
                }
                // Here when there's no More songs to put it on.
                if tracks.len() <= 4 && r.tracks_more.is_some() && show_all_pill(ui) {
                    show_all = Some(SearchSection::Songs);
                }
            });
            ui.add_space(8.0);
            let plays_col = tracks.iter().take(4).any(|t| t.plays.is_some());
            let dur_w = widgets::list_dur_w(ui, tracks.iter().copied().take(4));
            let g = arrive::group(ui, "search-songs");
            for (i, t) in tracks.iter().copied().take(4).enumerate() {
                // Its own scope, so a picked-up row dims alone.
                ui.push_id(i, |ui| {
                    row_drag::grip(ui, drag, ids("songs"), i, t);
                    let o = RowOpts { pick, plays_col, dur_w, ..rows.opts(liked, t, None, false) };
                    let resp = arrive::item(ui, g, i, 10.0, |ui| track_row(ui, t, &o, acts));
                    if widgets::row_activated(ui, &resp, pick) {
                        acts.push(play(t));
                    }
                });
            }
            row_drag::carry(ui, drag, ids("songs"));
        });
    };
    // Songs beside it while there's room for their rows, else under it.
    if ui.available_width() >= TOP_RESULT_W + TOP_RESULT_GAP + SONGS_MIN_W {
        ui.horizontal_top(|ui| {
            top_card(ui, acts);
            ui.add_space(TOP_RESULT_GAP);
            songs(ui, acts);
        });
    } else {
        top_card(ui, acts);
        if !tracks.is_empty() || r.tracks_more.is_some() {
            ui.add_space(26.0);
            songs(ui, acts);
        }
    }
    if found_cards(ui, &shelf("artists"), crate::tr!("nav-artists"), &r.artists, &r.all_artists, acts) {
        show_all = Some(SearchSection::Artists);
    }
    if found_cards(ui, &shelf("albums"), crate::tr!("nav-albums"), &r.albums, &r.all_albums, acts) {
        show_all = Some(SearchSection::Albums);
    }
    if (!videos.is_empty() || r.videos_more.is_some()) && !app.hide_search_videos {
        ui.add_space(26.0);
        if search_heading(ui, crate::tr!("nav-videos"), videos.len() > VIDEOS_SHOWN || r.videos_more.is_some()) {
            show_all = Some(SearchSection::Videos);
        }
        ui.add_space(10.0);
        let plays_col = videos.iter().take(VIDEOS_SHOWN).any(|t| t.plays.is_some());
        let dur_w = widgets::list_dur_w(ui, videos.iter().copied().take(VIDEOS_SHOWN));
        for (i, t) in videos.iter().copied().take(VIDEOS_SHOWN).enumerate() {
            ui.push_id(("videos", i), |ui| {
                row_drag::grip(ui, drag, ids("videos"), i, t);
                let o = RowOpts { pick, plays_col, dur_w, ..rows.opts(liked, t, None, false) };
                let resp = track_row(ui, t, &o, acts);
                if widgets::row_activated(ui, &resp, pick) {
                    acts.push(play(t));
                }
            });
        }
        row_drag::carry(ui, drag, ids("videos"));
    }
    if tracks.len() > 4 {
        ui.add_space(26.0);
        if search_heading(ui, crate::tr!("nav-more-songs"), r.tracks_more.is_some()) {
            show_all = Some(SearchSection::Songs);
        }
        ui.add_space(10.0);
        let plays_col = tracks.iter().skip(4).any(|t| t.plays.is_some());
        let dur_w = widgets::list_dur_w(ui, tracks.iter().copied().skip(4));
        let g = arrive::group(ui, "search-more");
        for (i, t) in tracks.iter().copied().skip(4).enumerate() {
            ui.push_id(("more", i), |ui| {
                row_drag::grip(ui, drag, ids("more"), i, t);
                let o = RowOpts { pick, plays_col, dur_w, ..rows.opts(liked, t, None, true) };
                let resp = arrive::item(ui, g, i, 10.0, |ui| track_row(ui, t, &o, acts));
                if widgets::row_activated(ui, &resp, pick) {
                    acts.push(play(t));
                }
            });
        }
        row_drag::carry(ui, drag, ids("more"));
    }
    if found_cards(ui, &shelf("pl"), crate::tr!("nav-playlists"), &r.playlists, &r.all_playlists, acts) {
        show_all = Some(SearchSection::Playlists);
    }
    card_row(ui, &shelf("community"), crate::tr!("nav-community-playlists"), &r.community, acts);
    card_row(ui, &shelf("podcasts"), crate::tr!("nav-podcasts"), &r.podcasts, acts);
    if !episodes.is_empty() {
        ui.add_space(26.0);
        ui.label(RichText::new(crate::tr!("nav-episodes")).font(theme::bold(24.0)));
        ui.add_space(10.0);
        let dur_w = widgets::list_dur_w(ui, episodes.iter().copied().take(6));
        for (i, t) in episodes.iter().copied().take(6).enumerate() {
            ui.push_id(("episodes", i), |ui| {
                row_drag::grip(ui, drag, ids("episodes"), i, t);
                let o = RowOpts { pick, dur_w, ..rows.opts(liked, t, None, false) };
                let resp = track_row(ui, t, &o, acts);
                if widgets::row_activated(ui, &resp, pick) {
                    // An episode plays alone: a radio from it would queue songs after it.
                    acts.push(match play(t) {
                        Action::Open(Target::Song(t)) => Action::Play(vec![t], 0),
                        other => other,
                    });
                }
            });
        }
        row_drag::carry(ui, drag, ids("episodes"));
    }
    if show_all.is_some() {
        app.show_search_all(show_all);
    }
}

/// The videos the search page shows: Show all has the rest.
const VIDEOS_SHOWN: usize = 10;

/// What clicking a found song does: picking a transfer match picks it, the one playing
/// pauses or resumes, any other starts its radio.
fn search_play(t: &Track, pick: bool, current: &widgets::PlayingSong) -> Action {
    if pick {
        Action::TransferPick(t.clone())
    } else if current.is(&t.id) {
        Action::TogglePlay
    } else {
        Action::Open(Target::Song(t.clone()))
    }
}

fn show_all_pill(ui: &mut Ui) -> bool {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| pill(ui, crate::tr!("nav-show-all"), None, false).clicked()).inner
}

/// A search section's heading, with Show all at its end when there's more than it shows.
fn search_heading(ui: &mut Ui, title: &str, show_all: bool) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(theme::bold(24.0)));
        show_all && show_all_pill(ui)
    })
    .inner
}

/// A search shelf of artists, albums or playlists. With `all` (every one found), `cards`
/// are the few YouTube Music's own answer ranked and the heading has a Show all: whether
/// it was clicked.
fn found_cards(ui: &mut Ui, id: &str, title: &str, cards: &[Card], all: &[Card], acts: &mut Vec<Action>) -> bool {
    if all.is_empty() || cards.is_empty() {
        card_row(ui, id, title, cards, acts);
        return false;
    }
    ui.add_space(26.0);
    let show_all = search_heading(ui, title, true);
    ui.add_space(12.0);
    let g = arrive::group(ui, id);
    h_scroll(ui, id, 0, cards.len(), CARD, 18.0, |ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (i, c) in cards.iter().enumerate() {
            arrive::item(ui, g, i, 16.0, |ui| card(ui, c, CARD, false, None, acts));
        }
    });
    show_all
}

/// A search's Show all for artists, albums or playlists: every one found, in a grid.
fn search_all_cards(app: &mut App, ui: &mut Ui, q: &str, scope: Scope, section: SearchSection) {
    let Some(r) = shown_results(&app.search, &app.scoped, q, scope) else { return };
    let (title, cards) = match section {
        SearchSection::Artists => (crate::tr!("nav-artists"), &r.all_artists),
        SearchSection::Albums => (crate::tr!("nav-albums"), &r.all_albums),
        SearchSection::Playlists => (crate::tr!("nav-playlists"), &r.all_playlists),
        SearchSection::Songs | SearchSection::Videos => return,
    };
    let acts = &mut app.actions;
    let mut close = false;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.set_min_height(38.0);
        close = widgets::icon_button(ui, icon::CHEVRON_LEFT, 20.0, crate::tr!("nav-back"), false).clicked();
        ui.label(RichText::new(title).font(theme::bold(24.0)));
    });
    ui.add_space(14.0);
    let g = arrive::group(ui, ("search-all", section));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(20.0, 22.0);
        for (i, c) in cards.iter().enumerate() {
            arrive::item(ui, g, i, 16.0, |ui| card(ui, c, CARD, false, None, acts));
        }
    });
    if close {
        app.show_search_all(None);
    }
}

/// A search's Show all: every song or video found, the next page loading as the end of
/// the list comes near, until YouTube Music has no more.
fn search_all(app: &mut App, ui: &mut Ui, q: &str, section: SearchSection, pick: bool, now: f64) {
    let scope = app.scope_for(q);
    if shown_results(&app.search, &app.scoped, q, scope).is_none() {
        placeholder(app, ui, now, 2, CARD);
        return;
    }
    if matches!(section, SearchSection::Artists | SearchSection::Albums | SearchSection::Playlists) {
        search_all_cards(app, ui, q, scope, section);
        return;
    }
    let rows = Rows::new(app, now);
    let current = app.playing_song();
    let Some(r) = shown_results(&app.search, &app.scoped, q, scope) else { return };
    let (title, found, more, loading) = match section {
        SearchSection::Artists | SearchSection::Albums | SearchSection::Playlists => return,
        SearchSection::Songs => (crate::tr!("nav-songs"), &r.tracks, r.tracks_more.is_some(), r.tracks_more_loading),
        SearchSection::Videos => (crate::tr!("nav-videos"), &r.videos, r.videos_more.is_some(), r.videos_more_loading),
    };
    let found: Vec<&Track> = found.iter().filter(|t| rows.shows(t)).collect();
    let acts = &mut app.actions;
    let liked = &app.liked;
    let drag = &mut app.row_drag;
    let mut close = false;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.set_min_height(38.0);
        if widgets::icon_button(ui, icon::CHEVRON_LEFT, 20.0, crate::tr!("nav-back"), false).clicked() {
            close = true;
        }
        ui.label(RichText::new(title).font(theme::bold(24.0)));
        if !pick && section == SearchSection::Songs && !found.is_empty() && pill(ui, crate::tr!("ui-play"), Some(icon::PLAY), true).clicked() {
            acts.push(Action::PlayFound(found.iter().map(|&t| t.clone()).collect(), 0));
        }
    });
    ui.add_space(10.0);
    let list = egui::Id::unique(("search-all", section));
    let plays_col = found.iter().any(|t| t.plays.is_some());
    let dur_w = widgets::list_dur_w(ui, found.iter().copied());
    let g = arrive::group(ui, ("search-all", section));
    for (i, t) in found.iter().copied().enumerate() {
        ui.push_id(i, |ui| {
            row_drag::grip(ui, drag, list, i, t);
            let o = RowOpts { pick, plays_col, dur_w, ..rows.opts(liked, t, None, section == SearchSection::Songs) };
            let resp = arrive::item(ui, g, i, 10.0, |ui| track_row(ui, t, &o, acts));
            if widgets::row_activated(ui, &resp, pick) {
                acts.push(search_play(t, pick, &current));
            }
        });
    }
    row_drag::carry(ui, drag, list);
    // While there's another page, rows still to come end the list; the next page is
    // asked for once they're less than a screen away, one page at a time.
    let mut load = false;
    if more {
        let top = ui.cursor().top();
        widgets::skeleton_rows(ui, now, 2);
        let near = Rect::from_x_y_ranges(ui.max_rect().x_range(), top - 600.0..=ui.cursor().top());
        load = !loading && ui.is_rect_visible(near);
    }
    if close {
        app.show_search_all(None);
    } else if load {
        search_more(app, q, scope, section);
    }
}

/// Ask for the next page of a search's songs or videos, while there is one and none is
/// on its way.
fn search_more(app: &mut App, q: &str, scope: Scope, section: SearchSection) {
    // Only YouTube Music's own results come in pages.
    if scope != Scope::Everywhere {
        return;
    }
    let Some(r) = app.search.as_mut().filter(|r| r.query == q) else { return };
    let (more, signed_in, loading) = match section {
        SearchSection::Songs => (&r.tracks_more, r.tracks_more_signed_in, &mut r.tracks_more_loading),
        SearchSection::Videos => (&r.videos_more, r.videos_more_signed_in, &mut r.videos_more_loading),
        // These arrive whole.
        SearchSection::Artists | SearchSection::Albums | SearchSection::Playlists => return,
    };
    if let Some(token) = more.clone().filter(|_| !*loading) {
        *loading = true;
        app.backend.request(crate::backend::Req::SearchMore { query: q.to_owned(), scope, section, token, signed_in });
    }
}

/// YT Music, Library and Uploads over a search's results, as on music.youtube.com: all of
/// YouTube Music, or only what's in your library or what you uploaded. Like the library's
/// tabs they swap in place, and the one shown refreshes.
fn scope_tabs(app: &mut App, ui: &mut Ui, q: &str) {
    let shown = app.scope_for(q);
    let mut picked = None;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (scope, label) in [(Scope::Everywhere, "YT Music"), (Scope::Library, crate::tr!("nav-library")), (Scope::Uploads, crate::tr!("nav-uploads"))] {
            if chip(ui, label, scope == shown).clicked() {
                picked = Some(scope);
            }
        }
    });
    ui.add_space(6.0);
    match picked {
        Some(scope) if scope == shown => app.refresh(),
        Some(scope) => {
            app.search_scope = (q.to_owned(), scope);
            app.page_loaded();
        }
        None => {}
    }
}

/// The results of the search tab shown, once they're in.
pub(super) fn shown_results<'a>(search: &'a Option<SearchResults>, scoped: &'a [SearchResults], q: &str, scope: Scope) -> Option<&'a SearchResults> {
    match scope {
        Scope::Everywhere => search.as_ref().filter(|r| r.query == q),
        _ => scoped.iter().find(|r| r.query == q && r.scope == scope),
    }
}

/// The Top result card's width, and the gap after it when Songs are beside it.
const TOP_RESULT_W: f32 = 420.0;
const TOP_RESULT_GAP: f32 = 24.0;
/// The narrowest Songs column shown beside Top result: below it, Songs go under it.
const SONGS_MIN_W: f32 = 320.0;

/// `pick`: choosing a transfer match, so clicking a song picks it.
fn top_result(ui: &mut Ui, c: &Card, liked: bool, pick: bool, acts: &mut Vec<Action>) {
    ui.vertical(|ui| {
        ui.label(RichText::new(crate::tr!("nav-top-result")).font(theme::bold(24.0)));
        ui.add_space(8.0);
        // Narrower in a window too narrow for it.
        let w = ui.available_width().clamp(260.0, TOP_RESULT_W);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 236.0), Sense::click());
        let resp = named(resp, &widgets::card_name(c)).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), widgets::pointer_on(&resp), 0.2);
        ui.painter().rect_filled(rect, theme::corner(14.0), theme::glass(0.07 + 0.05 * h));
        let img = Rect::from_min_size(rect.min + vec2(20.0, 20.0), Vec2::splat(110.0));
        paint_cover(ui, img, &c.thumbs, if c.round { 55.0 } else { theme::card_radius() }, 1.0);
        let x = rect.left() + 20.0;
        widgets::text_at(ui, pos2(x, img.bottom() + 16.0), &c.title, theme::bold(26.0), theme::text(), rect.width() - 40.0);
        // The subtitle stops short of the play button, which sits on its line.
        let pos = pos2(x, img.bottom() + 52.0);
        let font = theme::regular(14.0);
        let color = theme::text_dim();
        let mut badge_w = widgets::album_badge_before(ui, pos, c.album_explicit, &font, color);
        if let Target::Song(t) = &c.target
            && let Some(kind) = t.live
        {
            let pill = widgets::live_pill_at(ui, pos2(pos.x + badge_w, img.bottom() + 60.0), egui::Align2::LEFT_CENTER, kind, theme::bold(10.5));
            badge_w += pill.width() + 8.0;
        }
        let sub_w = (rect.width() - 20.0 - 82.0 - badge_w).max(0.0);
        widgets::linked_text(ui, pos + vec2(badge_w, 0.0), &c.subtitle, &c.links, font, color, sub_w, acts);
        // Floating play button
        let pc = rect.right_bottom() + vec2(-44.0, -44.0 + 6.0 * (1.0 - h));
        let pr = Rect::from_center_size(pc, Vec2::splat(52.0));
        let active = widgets::active_state(ui, &c.target);
        // A song's: Alt held over it plays a bit of its hook (hook_preview), bars on its cover.
        if let Target::Song(t) = &c.target
            && super::hook_preview::row(ui, t, widgets::pointer_on(&resp) && active.is_none())
        {
            ui.painter().rect_filled(img, theme::card_radius(), theme::shade(0.45));
            widgets::equalizer(ui, img.shrink(32.0), ui.input(|i| i.time), true, Color32::WHITE);
        }
        let playing = active == Some(true);
        let label = if playing { tr!("player-pause-item", title = c.title.as_str()) } else { tr!("player-play-item", title = c.title.as_str()) };
        let p = named(ui.interact(pr, resp.id.with("play"), Sense::click()), &label).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().circle_filled(pc, 26.0, theme::with_alpha(Color32::WHITE, 0.4 + 0.6 * h));
        widgets::play_pause_glyph(ui, pc, 10.0, Color32::from_gray(15), playing);
        let behavior = if matches!(c.target, Target::Song(_)) { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
        // Right-click anywhere on the card opens its menu, even over the play button or a linked name.
        widgets::right_click_menu(&resp)
            .close_behavior(behavior)
            .show(|ui| widgets::card_menu_contents(ui, c, liked, None, acts));
        if p.clicked() {
            acts.push(match &c.target {
                _ if active.is_some() => Action::TogglePlay,
                Target::Song(t) => Action::Open(Target::Song(t.clone())),
                t => Action::PlayCollection(t.clone(), false),
            });
        } else if resp.clicked() {
            acts.push(match &c.target {
                Target::Song(t) if pick => Action::TransferPick(t.clone()),
                t => Action::Open(t.clone()),
            });
        }
    });
}

// ------------------------------------------------------------------ album / playlist

/// An album's, playlist's or artist's Radio button: its own mix, as YouTube Music's
/// Start mix plays, starting with its first song. Without one (Liked Music, uploads),
/// the first song's radio.
fn radio(first: &Track, mix: &Option<String>) -> Action {
    match mix {
        Some(mix) => Action::Mix(first.clone(), mix.clone()),
        None => Action::Radio(first.clone()),
    }
}

/// A collection's total length in its largest unit plus the next one down when
/// that is nonzero ("1 hr, 23 min"), so seconds are dropped from an hour up. Hours
/// are the largest unit: a day or more keeps its minutes ("24 hr, 45 min").
fn collection_duration(seconds: u64) -> String {
    let hours = seconds / 3_600;
    let minutes = seconds / 60 % 60;
    let remaining_seconds = seconds % 60;
    if hours > 0 {
        if minutes > 0 { tr!("ui-duration-hours-minutes", hours = hours, minutes = minutes) } else { tr!("ui-duration-hours", hours = hours) }
    } else if seconds >= 60 {
        if remaining_seconds > 0 { tr!("ui-duration-minutes-seconds", minutes = seconds / 60, seconds = remaining_seconds) } else { tr!("ui-duration-minutes", minutes = seconds / 60) }
    } else {
        tr!("ui-duration-seconds", seconds = seconds)
    }
}

/// The header's line under the byline: how many songs, and how long they are. A playlist's
/// byline already has YouTube Music's own count, so only the length goes here, and only once
/// `complete`: until then `seconds` is just the songs that have loaded. The line keeps its
/// height meanwhile, so the page doesn't move when it comes.
fn length_line(c: &crate::backend::Collection, seconds: u64, complete: bool) -> String {
    match (c.count, complete) {
        (Some(_), true) => collection_duration(seconds),
        (Some(_), false) => " ".to_owned(),
        (None, _) => format!("{} • {}", c.item_count(c.tracks.len() as u64), collection_duration(seconds)),
    }
}

fn collection(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
    if app.opened(id).is_none() {
        placeholder(app, ui, now, 1, 232.0);
        return;
    }
    let rows = Rows::new(app, now);
    let downloaded = all_downloaded(app, id);
    let run = app.download_runs.iter().find(|r| r.key == id).map(|r| (r.done, r.total, r.cancelled));
    // A playlist can be kept downloaded, signed in; an album doesn't change, so its Download is enough.
    let kept = app.lists.get(id).filter(|o| app.logged_in && !o.c.is_album && !crate::ytm::library_artist(id)).map(|_| app.wants_downloaded(id));
    let phone_plays = app.phone_plays();
    let Some(o) = app.lists.get(id) else { return };
    // Sorted once all of it is here: until then it plays as it arrives.
    app.find.hold(&app.page, !o.complete);
    // A hidden artist's own album (or a playlist of only their songs) still lists them.
    app.find.list_own(&app.page, app.hiding.owns(if o.c.is_album { &o.c.artists } else { &[] }, o.c.tracks.iter()));
    let (c, more) = (&o.c, app.receiving(id));
    // A sort of it is under way. None starts while it loads (what's ticked may be stale) or a
    // drag is still being saved (the load after the sort would wait for it).
    let sorting = app.sorting.contains_key(id);
    let busy = sorting || app.lists.loading(id) || app.lists.moving(id);
    // Kept in sync with a Spotify playlist: said by its title.
    let synced = if c.owned && !c.is_album { app.transfer.row_for_playlist(id, &app.backend.api()) } else { None };
    let acts = &mut app.actions;
    let tracks = &c.tracks;
    let is_album = c.is_album;
    // A playlist of yours or saved to the library: it offers Most played. Until the library
    // has arrived, last launch's sidebar cache says; if it says nothing either and the library
    // is still loading, the choice isn't known yet, and a remembered Most played isn't dropped.
    let target = Target::Playlist(id.to_owned());
    let in_cards = |cards: &[Card]| cards.iter().any(|card| card.target == target);
    let saved_to_library = !is_album && app.library.as_ref().is_some_and(|l| in_cards(&l.playlists));
    let in_library = if is_album {
        InLibrary::No
    } else if c.owned || saved_to_library {
        InLibrary::Yes
    } else if app.library.as_ref().is_some_and(|l| l.playlists_complete) || !app.logged_in {
        // The library loaded every page and doesn't list it: it isn't in it.
        InLibrary::No
    } else if app.sidebar_cache.as_ref().is_some_and(|cards| in_cards(cards)) {
        InLibrary::Yes
    } else {
        // Not loaded yet, or its playlists didn't load: not known either way.
        InLibrary::Unknown
    };
    let look = &crate::preset::active();
    // Under the art, fading out down the header: one more picture, already loaded for the cover.
    if let Some(a) = look.app.immersive_header
        && !crate::covers::hidden()
    {
        let top = ui.cursor().min;
        let band = Rect::from_min_max(pos2(ui.max_rect().left(), top.y), pos2(ui.max_rect().right(), top.y + 340.0));
        // On a pale page the picture stays faint: dark text goes over it.
        let shown = look.app.header_image_alpha.unwrap_or(a) * if theme::light() { 0.35 } else { 1.0 };
        widgets::paint_cover_fill(ui, band, &c.thumbs, theme::with_alpha(Color32::WHITE, shown));
        match look.app.header_gradient {
            Some([from, to]) => super::shell::smooth_vgradient(ui.painter(), band, theme::shade(from), theme::shade(to)),
            None => super::shell::smooth_vgradient(ui.painter(), band, Color32::TRANSPARENT, look.solid()),
        }
        // Feathered into the page at the top and both sides, so the picture has no hard edge.
        let (page, clear) = (look.solid(), Color32::TRANSPARENT);
        let edge = 90.0_f32.min(band.width() / 4.0);
        super::shell::smooth_vgradient(ui.painter(), band.with_max_y(band.top() + 70.0), page, clear);
        super::shell::smooth_hgradient(ui.painter(), band.with_max_x(band.left() + edge), page, clear);
        super::shell::smooth_hgradient(ui.painter(), band.with_min_x(band.right() - edge), clear, page);
    }
    ui.add_space(18.0);
    // Your own playlist's cover opens Edit playlist, where its picture changes too.
    let editable = app.logged_in && !is_album && c.owned && !matches!(id, "LM" | "SE");
    let preview = is_album && !c.thumbs.is_empty() && !crate::covers::hidden();
    ui.horizontal_top(|ui| {
        let (img, img_resp) = ui.allocate_exact_size(Vec2::splat(232.0), if editable || preview { Sense::click() } else { Sense::hover() });
        let img = if look.app.header_art_hover != 1.0 { Rect::from_center_size(img.center(), img.size() * (1.0 + (look.app.header_art_hover - 1.0) * theme::anim_bool(ui.ctx(), "header-art-h", img_resp.hovered(), 0.2))) } else { img };
        match look.app.header_art_shadow {
            // An empty tile is see-through: a shadow would show inside it.
            _ if crate::covers::hidden() => {}
            Some([sy, sb, sa]) => widgets::soft_shadow(ui, img.translate(vec2(0.0, sy)), 10.0, sb, sa),
            // A faint close shadow under a wide, light one: the cover sits on the page
            // without a dark halo round it. Lighter still on a pale page.
            None => {
                let k = if theme::light() { 0.6 } else { 1.0 };
                widgets::soft_shadow_placed(ui, img.translate(vec2(0.0, 4.0)), 10.0, 12.0, 0.16 * k);
                widgets::soft_shadow_placed(ui, img.translate(vec2(0.0, 14.0)), 10.0, 44.0, 0.26 * k);
            }
        }
        widgets::paint_list_cover(ui, img, &c.thumbs, id, theme::card_radius() + 2.0, 1.0);
        widgets::download_veil(ui, img, theme::card_radius() + 2.0, id);
        // Over the download's veil, so the pencil isn't split by it.
        if editable {
            let resp = widgets::named(img_resp, tr!("dialog-edit-playlist")).on_hover_cursor(egui::CursorIcon::PointingHand);
            let h = theme::anim_bool(ui.ctx(), resp.id.with("edit"), resp.hovered() || resp.has_focus(), 0.15);
            if h > 0.0 {
                ui.painter().rect_filled(img, theme::card_radius() + 2.0, theme::shade(0.45 * h));
                super::vector::pencil(ui, img.center(), 36.0, theme::with_alpha(Color32::WHITE, h));
            }
            if resp.clicked() {
                acts.push(Action::EditPlaylist);
            }
        } else if preview {
            let label = tr!("ui-preview-album-cover");
            let resp = widgets::named(img_resp, label).on_hover_cursor(egui::CursorIcon::ZoomIn);
            widgets::focus_ring(ui, &resp, img, theme::card_radius() + 2.0);
            if resp.on_hover_text(label).clicked() {
                acts.push(Action::PreviewAlbumCover(c.thumbs.clone()));
            }
        }
        ui.add_space(26.0);
        ui.vertical(|ui| {
            let full = ui.available_width();
            ui.add_space(24.0);
            ui.vertical(|ui| {
                ui.set_max_width(full.min(760.0));
                let kind = if is_album { tr!("ui-album") } else if c.is_show() { tr!("ui-podcast") } else { tr!("transfer-playlist") };
                match &synced {
                    Some(link) => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(crate::i18n::upper(kind)).font(theme::semibold(12.0)).color(theme::text_dim()));
                            ui.add_space(4.0);
                            super::transfer::synced_tag(&app.transfer, &app.backend, ui, link, acts);
                        });
                    }
                    None => {
                        ui.label(RichText::new(crate::i18n::upper(kind)).font(theme::semibold(12.0)).color(theme::text_dim()));
                    }
                }
                let title = ui.label(RichText::new(&c.title).font(theme::weighted(look.app.header_title_weight, look.app.header_title_px)).color(theme::text()));
                if c.album_explicit {
                    title.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr!("ui-album-explicit", title = c.title.as_str())));
                }
                ui.add_space(2.0);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
                let font = theme::regular(15.0);
                let color = theme::text_dim();
                let badge_w = widgets::album_badge_before(ui, r.min, c.album_explicit, &font, color);
                widgets::linked_text(ui, r.min + vec2(badge_w, 0.0), &c.byline(), &c.artists, font, color, r.width() - badge_w, acts);
                let total_seconds: u64 = tracks.iter().filter_map(|t| t.duration).map(u64::from).sum();
                if total_seconds > 0 {
                    ui.label(RichText::new(length_line(c, total_seconds, o.complete)).font(theme::regular(13.5)).color(theme::text_faint()));
                }
                if let Some(d) = c.description.as_deref().filter(|d| !d.trim().is_empty()) {
                    ui.add_space(6.0);
                    let trimmed = d.trim();
                    // Without Wikipedia's credit line, which the dialog shows with its links.
                    let (body, credit) = widgets::split_credit(trimmed);
                    let g = widgets::galley_wrapped(ui, body, theme::regular(13.5), theme::text_dim(), ui.available_width(), 2);
                    ui.label(g.clone());
                    // The rest opens in a dialog: the header stays the same height.
                    if (widgets::is_elided(&g, body) || !credit.is_empty()) && more_link(ui, crate::tr!("player-more")) {
                        acts.push(Action::Description(c.title.clone(), trimmed.to_owned()));
                    }
                }
            });
            ui.add_space(16.0);
            let compact = app.compact_collection_actions;
            let target = if is_album { Target::Album(id.to_owned()) } else { Target::Playlist(id.to_owned()) };
            // Played partway and left for something else: on from the song it got
            // to. Not from its first, which is Play's.
            let resume_idx = (!is_album && widgets::active_state(ui, &target).is_none())
                .then(|| app.left_lists.at(id).and_then(|at| tracks.iter().position(|t| t.id == at)).filter(|&i| i > 0))
                .flatten();
            let smart_ok = app.smart_shuffle_enabled && !phone_plays;
            // Still counts as playing this playlist while a Smart shuffle recommended song plays.
            let here = widgets::active_state(ui, &target).is_some() || (app.queue.current().is_some() && app.queue_source.as_ref() == Some(&target));
            let mode = if here && app.queue.shuffled() {
                if smart_ok && app.smart_shuffle { super::ShuffleState::Smart } else { super::ShuffleState::On }
            } else {
                super::ShuffleState::Off
            };
            // The most these buttons take (Save to library's the widest); below that, the
            // find box takes a line of its own. The compact header has it over the list.
            const BUTTONS_W: f32 = 820.0;
            let tools_w = super::find::BOX_W + if is_album { 0.0 } else { SORT_W };
            let beside = !compact && full >= BUTTONS_W + tools_w;
            let page = &app.page;
            let (selection, find) = (&mut app.selection, &mut app.find);
            ui.horizontal(|ui| {
                let width = if beside { full - tools_w - 16.0 } else { full };
                ui.allocate_ui_with_layout(vec2(width, 38.0), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    play_pill(ui, acts, &target, || (!tracks.is_empty()).then(|| play_all(find, page, tracks)));
                    if let Some(i) = resume_idx
                        && pill(ui, crate::tr!("ui-resume"), Some(icon::HISTORY), false).on_hover_text(tr!("ui-resume-from", title = tracks[i].title.as_str())).clicked()
                    {
                        acts.push(Action::Play(tracks.clone(), i));
                    }
                    let shuffle_resp = match mode {
                        super::ShuffleState::Smart => widgets::custom_pill(ui, crate::tr!("settings-smart-shuffle"), true, |ui, c, fg| super::vector::lucide(ui, super::vector::SMART_SHUFFLE, c, 17.0, fg)),
                        super::ShuffleState::On => pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), true),
                        super::ShuffleState::Off => pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false),
                    }
                    .on_hover_text(match (mode, smart_ok) {
                        (super::ShuffleState::Off, true) => crate::tr!("settings-shuffle-tip-off-menu"),
                        (super::ShuffleState::Off, false) => crate::tr!("settings-shuffle-tip-off"),
                        (super::ShuffleState::On, true) => crate::tr!("settings-shuffle-tip-on-smart"),
                        (super::ShuffleState::On, false) => crate::tr!("settings-shuffle-tip-on"),
                        (super::ShuffleState::Smart, _) => crate::tr!("settings-shuffle-tip-smart"),
                    });
                    if shuffle_resp.clicked() && !tracks.is_empty() {
                        if here {
                            let next = match (mode, smart_ok) {
                                (super::ShuffleState::Off, _) => super::ShuffleState::On,
                                (super::ShuffleState::On, true) => super::ShuffleState::Smart,
                                (super::ShuffleState::On, false) | (super::ShuffleState::Smart, _) => super::ShuffleState::Off,
                            };
                            acts.push(Action::SetShuffleMode(next));
                        } else {
                            acts.push(Action::ShuffleWithMode(tracks.clone(), false));
                        }
                    }
                    if smart_ok {
                        widgets::context_popup(&shuffle_resp).show(|ui| {
                            widgets::menu_body(ui, 170.0);
                            if option_row(ui, crate::tr!("settings-shuffle-off"), mode == super::ShuffleState::Off).clicked() {
                                if here {
                                    acts.push(Action::SetShuffleMode(super::ShuffleState::Off));
                                }
                                ui.close();
                            }
                            if option_row(ui, crate::tr!("ui-shuffle"), mode == super::ShuffleState::On).clicked() {
                                if here {
                                    acts.push(Action::SetShuffleMode(super::ShuffleState::On));
                                } else if !tracks.is_empty() {
                                    acts.push(Action::ShuffleWithMode(tracks.clone(), false));
                                }
                                ui.close();
                            }
                            if option_row(ui, crate::tr!("settings-smart-shuffle"), mode == super::ShuffleState::Smart).clicked() {
                                if here {
                                    acts.push(Action::SetShuffleMode(super::ShuffleState::Smart));
                                } else if !tracks.is_empty() {
                                    acts.push(Action::ShuffleWithMode(tracks.clone(), true));
                                }
                                ui.close();
                            }
                        });
                    }
                    // From the first song listed, not one by a hidden artist before it.
                    if !compact
                        && let Some(first) = tracks.iter().find(|t| !find.leaves_out(page, t))
                        && pill(ui, crate::tr!("ui-radio"), Some(icon::RADIO), false).clicked() {
                            acts.push(radio(first, &c.mix));
                        }
                    if !compact && !tracks.is_empty() {
                        select_pill(ui, selection, page);
                    }
                    // Liked Music, Episodes for later and an artist's songs in the library are the
                    // account's own lists: they can't be saved, removed, edited or deleted.
                    let auto = matches!(id, "LM" | "SE") || crate::ytm::library_artist(id);
                    if app.logged_in && !auto {
                        let saved = app.library.as_ref().is_some_and(|l| {
                            let cards = if is_album { &l.albums } else { &l.playlists };
                            cards.iter().any(|card| card.target == target)
                        });
                        // Saving only applies to someone else's playlist or an album.
                        let save_id = if is_album { c.save_id.clone() } else { (!c.owned).then(|| id.to_owned()) };
                        if let Some(save_id) = save_id {
                            let label = if saved { crate::tr!("ui-remove-library") } else { crate::tr!("ui-save-library") };
                            let clicked = if compact {
                                widgets::custom_icon_pill(ui, label, false, |ui, c, fg| super::vector::bookmark(ui, c, 17.0, saved, fg)).clicked()
                            } else {
                                pill(ui, label, None, false).clicked()
                            };
                            if clicked {
                                acts.push(Action::SaveToLibrary(Target::Playlist(save_id), !saved));
                            }
                        }
                    }
                    if let Some((.., true)) = run {
                        // Cancelled: the songs on their way finish first.
                        pill(ui, crate::tr!("ui-stopping"), None, false);
                    } else if let Some((done, total, _)) = run {
                        if pill(ui, &tr!("ui-download-progress", done = done, total = total), Some(icon::X), false).on_hover_text(crate::tr!("ui-cancel-download")).clicked() {
                            acts.push(Action::CancelDownload(id.to_owned()));
                        }
                    } else if downloaded {
                        let tip = if c.is_show() { tr!("ui-all-episodes-downloaded") } else { tr!("ui-all-downloaded") };
                        if compact {
                            widgets::icon_pill(ui, tip, icon::CHECK, false);
                        } else {
                            pill(ui, crate::tr!("ui-downloaded"), Some(icon::CHECK), false).on_hover_text(tip);
                        }
                    } else if !tracks.is_empty() {
                        let clicked = if compact {
                            widgets::icon_pill(ui, crate::tr!("settings-download"), icon::DOWNLOAD, false).clicked()
                        } else {
                            pill(ui, crate::tr!("settings-download"), Some(icon::DOWNLOAD), false).clicked()
                        };
                        if clicked {
                            // A whole list goes as it is; a partial one is fetched in full by the backend.
                            acts.push(Action::DownloadMany(Some(target.clone()), c.title.clone(), o.complete.then(|| tracks.clone())));
                        }
                    }
                    // Only your own playlists can be edited or deleted (mixes and others' playlists can't).
                    let own = app.logged_in && !auto && !is_album && c.owned;
                    // In the sidebar (a playlist in the library), or left out of it.
                    let hidden = saved_to_library.then(|| app.hidden.iter().any(|h| h == id));
                    let more = widgets::more_pill(ui, crate::tr!("ui-more-options"));
                    widgets::menu_popup(&more).show(|ui| {
                        widgets::menu_body(ui, 190.0);
                        if compact
                            && let Some(first) = tracks.iter().find(|t| !find.leaves_out(page, t))
                            && widgets::menu_action(ui, Some(icon::RADIO), crate::tr!("ui-radio"))
                        {
                            acts.push(radio(first, &c.mix));
                        }
                        // While selecting, the bar over the page's bottom has the way out.
                        if compact && !tracks.is_empty() && !selection.on(page) && widgets::menu_action(ui, Some(icon::LIST_CHECKS), crate::tr!("ui-select")) {
                            selection.start(page);
                        }
                        if !tracks.is_empty() {
                            if widgets::menu_action(ui, Some(icon::SKIP_FORWARD), crate::tr!("player-play-next")) {
                                acts.push(Action::QueueCollection(target.clone(), true));
                            }
                            if widgets::menu_action(ui, Some(icon::LIST_MUSIC), crate::tr!("ui-add-queue")) {
                                acts.push(Action::QueueCollection(target.clone(), false));
                            }
                        }
                        if !is_album && !c.is_show() {
                            widgets::menu_submenu(ui, None, tr!("ui-export-playlist"), |ui| {
                                widgets::menu_body(ui, 170.0);
                                use crate::playlist_export::Format;
                                for (format, label) in [(Format::Csv, tr!("dialog-export-csv")), (Format::Json, tr!("dialog-export-json"))] {
                                    if widgets::menu_plain(ui, label) {
                                        acts.push(Action::ExportPlaylist { id: id.to_owned(), title: c.title.clone(), format });
                                    }
                                }
                            });
                        }
                        if super::actions::shareable(&target) && widgets::menu_action(ui, Some(icon::LINK), crate::tr!("ui-share")) {
                            acts.push(Action::Share(target.clone()));
                        }
                        if (crate::downloads::has_list_folder(id) || crate::downloads::any_listed(tracks))
                            && widgets::menu_action(ui, Some(icon::FOLDER_OPEN), tr!("widget-show-in-folder"))
                        {
                            crate::downloads::show_list(id, tracks);
                        }
                        if let Some(kept) = kept
                            && widgets::menu_action(ui, Some(if kept { icon::CHECK } else { icon::DOWNLOAD }), crate::tr!("ui-keep-downloaded"))
                        {
                            acts.push(Action::KeepDownloaded(id.to_owned(), !kept));
                        }
                        if let Some(hidden) = hidden
                            && widgets::menu_action(ui, None, if hidden { crate::tr!("widget-show-in-sidebar") } else { crate::tr!("widget-hide-from-sidebar") })
                        {
                            acts.push(Action::HideInSidebar(id.to_owned(), !hidden));
                        }
                        if own {
                            if widgets::menu_action(ui, Some(icon::SETTINGS), crate::tr!("ui-edit")) { acts.push(Action::EditPlaylist); }
                            if widgets::menu_action(ui, Some(icon::USERS), crate::tr!("ui-collaborate")) { acts.push(Action::Collaborate); }
                            if widgets::menu_action(ui, Some(icon::TRASH_2), crate::tr!("ui-delete")) { acts.push(Action::DeletePlaylist); }
                        }
                    });
                });
                if beside {
                    find_tools(ui, find, selection, page, tracks, &c.sorts, busy, sorting, acts, true, in_library);
                }
            });
            if !beside && !compact {
                ui.add_space(10.0);
                find_tools(ui, find, selection, page, tracks, &c.sorts, busy, sorting, acts, false, in_library);
            }
        });
    });
    ui.add_space(26.0);
    if app.compact_collection_actions {
        find_row(ui, &mut app.find, &mut app.selection, &app.page, tracks, &c.sorts, busy, sorting, acts, in_library);
    }
    let number = |i: usize, t: &Track| is_album.then(|| t.track_nr.map_or(i + 1, |n| n as usize));
    let own = app.logged_in && c.owned && !is_album;
    // Only with all of it here and no load that would bring the old order back.
    // And in the custom order, not one of YouTube Music's sorts.
    let suggest = own && o.complete && !matches!(id, "LM" | "SE");
    let movable = own && o.complete && !app.lists.loading(id) && !matches!(id, "LM" | "SE") && c.sorts.iter().all(|s| !s.on || s.manual);
    list(ui, &rows, &app.liked, tracks, !is_album, number, ListCtx { sel: &mut app.selection, find: &app.find, drag: &mut app.row_drag, movable, page: &app.page, own, album: (is_album || c.is_show()).then_some(c), playlist_numbers: !is_album && !c.is_show() && app.playlist_track_numbers }, acts);
    if more {
        widgets::skeleton_rows(ui, now, 3);
    }
    if is_album && !c.other_versions.is_empty() {
        let cards: Vec<&Card> = c.other_versions.iter().collect();
        cards_shelf(ui, &app.liked, acts, &format!("album-versions-{id}"), crate::tr!("nav-other-versions"), None, None, &cards, false, None);
    }
    // Only your whole playlists: Liked Music and Episodes for later aren't ones to add to.
    if app.playlist_suggestions && suggest {
        super::suggested::section(app, ui, id, now);
    }
}

/// Whether every song of a fully loaded album or playlist is downloaded; worked out once
/// per list (its songs and the downloads folder) and kept until a download changes it.
fn all_downloaded(app: &mut App, id: &str) -> bool {
    use std::hash::{Hash, Hasher};
    let Some(o) = app.lists.get(id).filter(|o| o.complete) else { return false };
    // Not while it downloads: its files land one by one, and the run says how far it is.
    if app.download_runs.iter().any(|r| r.key == id) {
        return false;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::downloads::folder().hash(&mut h);
    crate::downloads::looks().hash(&mut h);
    o.c.tracks.iter().for_each(|t| t.id.hash(&mut h));
    let seen = h.finish();
    if let Some(&(s, all)) = app.all_downloaded.get(id)
        && s == seen
    {
        return all;
    }
    let all = !o.c.tracks.is_empty() && crate::downloads::all_listed(&o.c.tracks);
    app.all_downloaded.insert(id.to_owned(), (seen, all));
    all
}

/// The cover of an album or playlist being downloaded, from its kept copy or its card.
fn run_thumbs<'a>(app: &'a App, key: &str) -> &'a [crate::model::Thumb] {
    if let Some(o) = app.opened(key) {
        return &o.c.thumbs;
    }
    let lib = app.library.iter().flat_map(|l| l.playlists.iter().chain(&l.albums));
    lib.chain(app.sidebar_cache.iter().flatten())
        .find(|c| matches!(&c.target, Target::Album(id) | Target::Playlist(id) if id == key))
        .map_or(&[], |c| &c.thumbs)
}

/// A download of many songs in Library › Downloads: its cover (veiled as it goes), its
/// name, how far it's got, and a button to cancel it. True when cancelled.
fn download_run(ui: &mut Ui, r: &crate::backend::DownloadRun, thumbs: &[crate::model::Thumb], width: f32) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 64.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, theme::corner(10.0), theme::glass(0.04));
    let img = Rect::from_min_size(rect.min + vec2(10.0, 10.0), Vec2::splat(44.0));
    if r.title.is_empty() {
        p.rect_filled(img, theme::thumb_radius(), theme::glass_panel(0.07));
        widgets::icon_at(ui, img.center(), icon::DOWNLOAD, 20.0, theme::text_dim());
    } else {
        widgets::paint_list_cover(ui, img, thumbs, &r.key, theme::thumb_radius(), 1.0);
        widgets::download_veil(ui, img, theme::thumb_radius(), &r.key);
    }
    let close = Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), Vec2::splat(32.0));
    let x = img.right() + 14.0;
    let w = close.left() - 14.0 - x;
    let title = if r.title.is_empty() { crate::tr!("ui-selected-songs") } else { &r.title };
    widgets::text_at(ui, pos2(x, rect.top() + 11.0), title, theme::semibold(14.0), theme::text(), w);
    widgets::text_at(ui, pos2(x, rect.top() + 30.0), &if r.cancelled { crate::tr!("ui-stopping").to_owned() } else { tr!("ui-download-count-progress", done = r.done, total = r.total) }, theme::regular(12.5), theme::text_dim(), w);
    let bar = Rect::from_min_size(pos2(x, rect.bottom() - 12.0), vec2(w, 3.0));
    let f = theme::anim(ui.ctx(), ("download-run-bar", &r.key), r.done as f32 / r.total.max(1) as f32, 0.4);
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    p.rect_filled(bar, 1.5, theme::glass(0.1));
    p.rect_filled(Rect::from_min_size(bar.min, vec2(w * f, bar.height())), 1.5, accent);
    if r.cancelled {
        return false;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(close));
    widgets::icon_button(&mut child, icon::X, 16.0, crate::tr!("ui-cancel-download"), false).clicked()
}

// ------------------------------------------------------------------ artist

fn artist(app: &mut App, ui: &mut Ui, id: &str, now: f64) {
    if app.artist.as_ref().is_none_or(|a| a.id != id) {
        placeholder(app, ui, now, 2, CARD);
        return;
    }
    let mut rows = Rows::new(app, now);
    // A hidden artist's own page still lists their songs.
    let ids = app.artist.as_ref().map(|a| super::hidden::artist_ids(id, &a.name, a.channel_id.as_deref(), &a.top)).unwrap_or_default();
    let hidden = ids.iter().any(|id| app.hiding.artist(id));
    if hidden {
        rows.hiding = Default::default();
        // Hidden from a song's menu, which knows only one of their ids: the others too.
        if let Some(a) = app.artist.as_ref().filter(|_| !ids.iter().all(|id| app.hiding.artist(id))) {
            let name = a.name.clone();
            app.change_hidden(|h| h.set_artist(&ids, &name, true));
        }
    }
    let accent = app.accent_color();
    let Some(a) = &mut app.artist else { return };
    let subscribing = app.subscriptions.busy();
    let acts = &mut app.actions;
    let drag = &mut app.row_drag;
    let top: Vec<&Track> = a.top.iter().filter(|t| rows.shows(t)).collect();
    // Videos stand in for Top songs on a channel with none shown (a user channel, a cover
    // artist), whose page would be empty without them; an artist's page has its songs.
    let videos: Vec<&Card> = if top.is_empty() {
        a.videos.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !rows.shows(t))).collect()
    } else {
        Vec::new()
    };
    // Only a click needs an owned queue. Radio just needs the first playable song.
    let songs = || top.iter().copied().chain(videos.iter().filter_map(|c| match &c.target {
        Target::Song(t) => Some(t),
        _ => None,
    }));
    let queue = || songs().cloned().collect::<Vec<_>>();
    // An artist of your uploads: all your songs by them, as on the website.
    let uploaded = crate::ytm::uploaded(id);
    // Hero banner fading into the page.
    let w = ui.available_width();
    let hero_h = (w * 0.34).clamp(240.0, 380.0);
    let (hero, _) = ui.allocate_exact_size(vec2(w, hero_h), Sense::hover());
    if let Some(t) = a.banner.iter().max_by_key(|t| t.width) {
        let img_ratio = if t.height > 0 { t.width as f32 / t.height as f32 } else { 16.0 / 9.0 };
        // Cover-fit: crop the image's top band to the hero's aspect.
        let vis_h = (img_ratio / (w / hero_h)).min(1.0);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, vis_h));
        ui.painter().rect_filled(hero, theme::corner(14.0), theme::glass_panel(0.07));
        if !crate::covers::hidden() {
            widgets::paint_remote(ui, &t.url, hero, theme::corner(14.0), uv, Color32::WHITE);
        }
    } else {
        ui.painter().rect_filled(hero, theme::corner(14.0), theme::with_alpha(accent, 0.25));
    }
    // The theme's darkening, fading in from 40 px above the middle; its top alpha reaches up
    // to the banner's top edge instead of starting there in a hard line.
    let [from, to] = crate::preset::active().app.header_gradient.unwrap_or([0.0, 0.85]).map(|a| a.clamp(0.0, 1.0));
    let wash = egui::Rangef::new(hero.center().y - 40.0, hero.bottom());
    super::shell::picture_wash(ui.painter(), hero, egui::CornerRadius::same(theme::corner(14.0) as u8), theme::corner(14.0), wash, from, to);
    let base = hero.left_bottom() + vec2(28.0, -30.0);
    // Behind the name and the subscriber count, at least as dark as the default darkening has
    // it, so they read on a pale picture whatever the theme's darkening leaves there. What
    // that takes on top of the theme's, wherever it's needed at all, only grows further down,
    // so a row just under the count (descenders and all) says how much: held from the name's
    // top down, fading in above it.
    let t = egui::remap_clamp(base.y - 10.0, wash.min..=wash.max, 0.0..=1.0);
    let scrim = 1.0 - (1.0 - 0.85 * t) / (1.0 - egui::lerp(from..=to, t)).max(1e-3);
    if scrim > 0.002 {
        super::shell::picture_wash(ui.painter(), hero, egui::CornerRadius::same(theme::corner(14.0) as u8), theme::corner(14.0), egui::Rangef::new(base.y - 210.0, base.y - 110.0), 0.0, scrim);
    }
    ui.painter().text(base - vec2(0.0, 44.0), Align2::LEFT_BOTTOM, &a.name, theme::bold(58.0), Color32::WHITE);
    let numbers: Vec<String> = [
        a.subscribers.map(|s| crate::tr!("status-subscribers", count = s, shown = crate::i18n::count(s))),
        a.monthly_audience.map(|m| crate::tr!("status-monthly-audience", count = m, shown = crate::i18n::count(m))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !numbers.is_empty() {
        ui.painter().text(base - vec2(0.0, 18.0), Align2::LEFT_BOTTOM, numbers.join(" • "), theme::regular(14.0), theme::dim_on_picture(theme::text_dim(), theme::light()));
    }
    ui.add_space(18.0);
    artist_buttons(ui, a, songs(), ids, hidden, subscribing, acts);
    if !top.is_empty() {
        ui.add_space(26.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(if uploaded { crate::tr!("nav-songs") } else { crate::tr!("nav-top-songs") }).font(theme::bold(24.0)).color(theme::text()));
            if let Some(pl) = &a.top_playlist {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill(ui, crate::tr!("nav-show-all"), None, false).clicked() {
                        acts.push(Action::Open(Target::Playlist(pl.clone())));
                    }
                });
            }
        });
        ui.add_space(12.0);
        let plays_col = top.iter().take(5).any(|t| t.plays.is_some());
        let dur_w = widgets::list_dur_w(ui, top.iter().copied().take(if uploaded { top.len() } else { 8 }));
        // They can be dragged onto a playlist in the sidebar.
        let list = egui::Id::unique(("artist-top", id));
        // Two columns on a wide page, in the themes that have them.
        let cols = crate::preset::active().app.top_songs_cols.clamp(1, 2) as usize;
        if cols == 2 && !uploaded && ui.available_width() >= 900.0 {
            let shown = top.len().min(8);
            ui.columns(2, |c| {
                for (i, t) in top.iter().enumerate().take(shown) {
                    c[i % 2].push_id(i, |ui| {
                        row_drag::grip(ui, drag, list, i, t);
                        let o = RowOpts { plays_col: false, dur_w, ..rows.opts(&app.liked, t, None, true) };
                        let resp = track_row(ui, t, &o, acts);
                        if widgets::row_activated(ui, &resp, rows.transfer_pick) {
                            acts.push(rows.play(Action::Play(queue(), i)));
                        }
                    });
                }
            });
        } else {
        for (i, t) in top.iter().enumerate().take(if uploaded { top.len() } else { 5 }) {
            // Its own scope, so a picked-up row dims alone.
            ui.push_id(i, |ui| {
                row_drag::grip(ui, drag, list, i, t);
                let o = RowOpts { plays_col, dur_w, ..rows.opts(&app.liked, t, None, true) };
                let resp = track_row(ui, t, &o, acts);
                if widgets::row_activated(ui, &resp, rows.transfer_pick) {
                    acts.push(rows.play(Action::Play(queue(), i)));
                }
            });
        }
        }
        row_drag::carry(ui, drag, list);
    }
    for (i, shelf) in a.releases.iter_mut().enumerate() {
        let row_id = format!("a-releases-{id}-{i}");
        let title = if shelf.title.is_empty() { crate::tr!("nav-albums-singles") } else { &shelf.title };
        let more = matches!(shelf.load, ArtistReleaseLoad::Ready(_));
        // The releases its button asked for come in at the shelf's far end, out of sight:
        // it glides to the first of them. Not those its arrow asked for, which is there.
        let asked_id = egui::Id::unique(("a-releases-asked", &row_id));
        if !matches!(shelf.load, ArtistReleaseLoad::Loading(_))
            && let Some(had) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(asked_id))
            && shelf.cards.len() > had
        {
            widgets::shelf_reveal(ui.ctx(), &row_id, had);
        }
        let button = match shelf.load {
            ArtistReleaseLoad::Ready(_) => Some(HeaderButton::new(crate::tr!("nav-more-releases"))),
            ArtistReleaseLoad::Loading(_) => Some(HeaderButton { enabled: false, ..HeaderButton::new(crate::tr!("ui-loading")) }),
            ArtistReleaseLoad::Failed(_) => Some(HeaderButton { hint: Some(crate::tr!("nav-load-failed")), ..HeaderButton::new(crate::tr!("ui-try-again")) }),
            ArtistReleaseLoad::Exhausted => None,
        };
        let (reached_end, pressed) = release_card_row(ui, &row_id, title, &shelf.cards, acts, more, button);
        let had = shelf.cards.len();
        if (pressed || (more && reached_end)) && let Some(source) = shelf.start() {
            if pressed {
                ui.ctx().data_mut(|d| d.insert_temp(asked_id, had));
            }
            app.backend.request(crate::backend::Req::ArtistReleases { id: a.id.clone(), asked: a.asked, shelf: i, source });
        }
    }
    if !videos.is_empty() {
        cards_shelf(ui, &app.liked, acts, &format!("a-videos-{id}"), crate::tr!("nav-videos"), None, None, &videos, false, None);
    }
    // Their songs you've saved, less those hidden as explicit.
    let library: Vec<&Card> = a.library.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !rows.shows(t))).collect();
    if !library.is_empty() {
        // All of them as one queue: the cards only play one each, and the shelf only has
        // some of them. Without the list they're on, the shelf's.
        let songs: Vec<Track> = library.iter().filter_map(|c| if let Target::Song(t) = &c.target { Some(t.clone()) } else { None }).collect();
        let list = a.library_list.clone().map(Target::Playlist);
        let mut buttons = Vec::new();
        if !songs.is_empty() {
            buttons.push(HeaderButton { glyph: Some(icon::PLAY), ..HeaderButton::new(crate::tr!("ui-play")) });
            buttons.push(HeaderButton { glyph: Some(icon::SHUFFLE), ..HeaderButton::new(crate::tr!("ui-shuffle")) });
            if list.is_some() {
                buttons.push(HeaderButton::new(crate::tr!("nav-show-all")));
            }
        }
        match (cards_shelf_buttons(ui, &app.liked, acts, &format!("a-lib-{id}"), crate::tr!("nav-from-library"), None, None, &library, false, &buttons, None), list) {
            (Some(0), Some(list)) => acts.push(Action::PlayCollection(list, false)),
            (Some(0), None) => acts.push(Action::Play(songs, 0)),
            (Some(1), Some(list)) => acts.push(Action::PlayCollection(list, true)),
            (Some(1), None) => acts.push(Action::Shuffle(songs)),
            (Some(_), Some(list)) => acts.push(Action::Open(list)),
            _ => {}
        }
    }
    card_row(ui, &format!("a-pl-{id}"), crate::tr!("nav-featured-on"), &a.playlists, acts);
    card_row(ui, &format!("a-sim-{id}"), crate::tr!("nav-similar-artists"), &a.similar, acts);
    if let Some(d) = a.description.as_deref().filter(|d| !d.trim().is_empty()) {
        shelf_header(ui, crate::tr!("settings-about"), None, None, None);
        // Wikipedia's credit is a line of its own under the text, so cutting the text
        // short doesn't cut its links.
        let (trimmed, credit) = widgets::split_credit(d.trim());
        let (font, width) = (theme::regular(14.5), ui.available_width().min(820.0));
        let g = widgets::galley_wrapped(ui, trimmed, font.clone(), theme::text_dim(), width, 8);
        if trimmed.is_empty() {
            // The credit alone.
        } else if !widgets::is_elided(&g, trimmed) {
            ui.add(egui::Label::new(g).selectable(true));
        } else {
            // It's the page's last part, so it opens where it is.
            let open_id = egui::Id::unique(("artist-about-open", id));
            let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
            let g = if open { widgets::galley_wrapped(ui, trimmed, font, theme::text_dim(), width, usize::MAX) } else { g };
            ui.add(egui::Label::new(g).selectable(true));
            if more_link(ui, if open { crate::tr!("player-less") } else { crate::tr!("player-more") }) {
                ui.data_mut(|d| d.insert_temp(open_id, !open));
            }
        }
        widgets::credit_line(ui, &credit);
    }
}

/// The buttons under an artist's banner. `songs` are the page's, `ids` all of the artist's.
fn artist_buttons<'a>(ui: &mut Ui, a: &ArtistPage, songs: impl Iterator<Item = &'a Track> + Clone, ids: Vec<String>, hidden: bool, subscribing: bool, acts: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        let first = songs.clone().next();
        let queue = || songs.clone().cloned().collect::<Vec<_>>();
        play_pill(ui, acts, &Target::Artist(a.id.clone()), || {
            first.map(|_| Action::Play(queue(), 0))
        });
        if pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() && first.is_some() {
            acts.push(Action::Shuffle(queue()));
        }
        if let Some(first) = first
            && pill(ui, crate::tr!("ui-radio"), Some(icon::RADIO), false).clicked() {
                acts.push(radio(first, &a.mix));
            }
        // Greyed out while a subscribe or unsubscribe runs: a click then wouldn't count. Not
        // `add_enabled_ui`, whose own Ui would wrap the button under itself.
        if a.channel_id.is_some()
            && ui.add_enabled(!subscribing, |ui: &mut Ui| pill(ui, if a.subscribed { crate::tr!("ui-subscribed") } else { crate::tr!("ui-subscribe") }, None, false)).clicked()
        {
            acts.push(Action::Subscribe(!a.subscribed));
        }
        if pill(ui, if hidden { crate::tr!("ui-unhide-artist") } else { crate::tr!("ui-hide-artist") }, None, false).clicked() {
            acts.push(Action::HideArtist { ids, name: a.name.clone(), hide: !hidden });
        }
    });
}

/// "More" (or "Less") under a description cut short, in the text's own size.
fn more_link(ui: &mut Ui, label: &str) -> bool {
    ui.add_space(4.0);
    let g = widgets::galley(ui, label, theme::semibold(13.5), theme::text(), f32::INFINITY);
    let (r, resp) = ui.allocate_exact_size(g.size(), Sense::click());
    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().hline(r.x_range(), r.bottom() - 1.0, egui::Stroke::new(1.0, theme::text()));
    }
    ui.painter().galley(r.min, g, theme::text());
    resp.clicked()
}

// ------------------------------------------------------------------ library

/// A page that needs the account: why, and the button to sign in.
fn sign_in_prompt(app: &mut App, ui: &mut Ui) {
    ui.add_space(10.0);
    widgets::note(ui, crate::tr!("nav-library-sign-in"), egui::TextStyle::Body.resolve(ui.style()), theme::text_dim());
    ui.add_space(12.0);
    if pill(ui, crate::tr!("settings-sign-in-with-google"), Some(icon::CIRCLE_USER), true).clicked() {
        app.start_sign_in(ui.ctx());
    }
}

fn library(app: &mut App, ui: &mut Ui, tab: LibTab, now: f64) {
    page_title(ui, tr!("nav-library"));
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (podcasts, kept) = (app.show_podcasts, app.audio_cache);
        for t in LibTab::ALL.into_iter().filter(|t| t.offered(podcasts, kept)) {
            if chip(ui, t.label(), tab == t).clicked() {
                // Tabs swap in place (no history entry); the current one refreshes.
                if tab == t {
                    app.refresh();
                } else {
                    app.page = Page::Library(t);
                    app.page_loaded();
                }
            }
        }
    });
    ui.add_space(12.0);
    if !app.logged_in && !tab.on_this_computer() {
        sign_in_prompt(app, ui);
        return;
    }
    // `side`: the pinned and the hidden, on Library › Playlists, where playlists are pinned or hidden.
    let grid = |ui: &mut Ui, cards: &[Card], order: &[usize], side: Option<(&[String], &[String])>, acts: &mut Vec<Action>| {
        let g = arrive::group(ui, "library-grid");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(20.0, 22.0);
            for (k, &i) in order.iter().enumerate() {
                let pin = side.map(|(pinned, hidden)| {
                    let has = |list: &[String]| matches!(&cards[i].target, Target::Playlist(id) if list.contains(id));
                    widgets::Side { pinned: has(pinned), hidden: has(hidden) }
                });
                arrive::item(ui, g, k, 16.0, |ui| card(ui, &cards[i], CARD, false, pin, acts));
            }
        });
    };
    let rows = Rows::new(app, now);
    let plain = |_: usize, _: &Track| None;
    match tab {
        LibTab::History => {
            if app.history.is_none() {
                placeholder(app, ui, now, 1, 48.0);
                return;
            }
            let Some(h) = &app.history else { return };
            ui.horizontal(|ui| {
                if !h.tracks.is_empty() && pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() {
                    app.actions.push(Action::Shuffle(h.tracks.clone()));
                }
                find_box_right(ui, &mut app.find, &mut app.selection, &app.page, &h.tracks);
            });
            ui.add_space(8.0);
            list(ui, &rows, &app.liked, &h.tracks, true, plain, ListCtx { sel: &mut app.selection, find: &app.find, drag: &mut app.row_drag, movable: false, page: &app.page, own: false, album: None, playlist_numbers: false }, &mut app.actions);
            let mut load = false;
            if h.pages.more() {
                let top = ui.cursor().top();
                widgets::skeleton(ui, now, 1, 48.0);
                let near = Rect::from_x_y_ranges(ui.max_rect().x_range(), top - 600.0..=ui.cursor().top());
                load = ui.is_rect_visible(near);
            }
            if load {
                app.request_history_more();
            }
        }
        LibTab::Uploads => {
            ui.horizontal(|ui| {
                if pill(ui, crate::tr!("nav-upload-music"), Some(icon::UPLOAD), true).clicked() {
                    app.pick_uploads(ui.ctx());
                }
                if app.uploads.as_ref().is_some_and(|u| !u.is_empty()) {
                    if pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() {
                        app.actions.push(Action::Shuffle(app.uploads.clone().unwrap_or_default()));
                    }
                    // Picked songs download together from the selection bar.
                    select_pill(ui, &mut app.selection, &app.page);
                }
                if let Some(up) = &app.uploads {
                    find_box_right(ui, &mut app.find, &mut app.selection, &app.page, up);
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(crate::tr!("nav-upload-drop")).font(theme::regular(13.0)).color(theme::text_dim()));
            ui.add_space(12.0);
            if app.uploads.is_none() {
                placeholder(app, ui, now, 1, 48.0);
                return;
            }
            let Some(up) = &app.uploads else { return };
            if up.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new(crate::tr!("nav-no-uploads")).color(theme::text_dim()));
            }
            list(ui, &rows, &app.liked, up, true, plain, ListCtx { sel: &mut app.selection, find: &app.find, drag: &mut app.row_drag, movable: false, page: &app.page, own: false, album: None, playlist_numbers: false }, &mut app.actions);
        }
        LibTab::Cached => {
            let Some(songs) = &app.cached else {
                placeholder(app, ui, now, 1, 48.0);
                return;
            };
            if !songs.is_empty() {
                ui.horizontal(|ui| {
                    if pill(ui, crate::tr!("ui-play"), Some(icon::PLAY), true).clicked() {
                        app.actions.push(play_all(&app.find, &app.page, songs));
                    }
                    if pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() {
                        app.actions.push(Action::Shuffle(songs.clone()));
                    }
                    select_pill(ui, &mut app.selection, &app.page);
                    find_box_right(ui, &mut app.find, &mut app.selection, &app.page, songs);
                });
                ui.add_space(6.0);
            }
            widgets::note(ui, crate::tr!("nav-cached-desc"), theme::regular(13.0), theme::text_dim());
            ui.add_space(12.0);
            if songs.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new(crate::tr!("nav-no-cached")).color(theme::text_dim()));
                return;
            }
            list(ui, &rows, &app.liked, songs, true, plain, ListCtx { sel: &mut app.selection, find: &app.find, drag: &mut app.row_drag, movable: false, page: &app.page, own: false, album: None, playlist_numbers: false }, &mut app.actions);
        }
        LibTab::Downloads => {
            if super::offline_playlists::draw(app, ui, &rows) {
                return;
            }
            let Some(songs) = &app.downloads else { return };
            ui.horizontal(|ui| {
                if !songs.is_empty() {
                    if pill(ui, crate::tr!("ui-play"), Some(icon::PLAY), true).clicked() {
                        app.actions.push(play_all(&app.find, &app.page, songs));
                    }
                    if pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() {
                        app.actions.push(Action::Shuffle(songs.clone()));
                    }
                }
                if pill(ui, crate::tr!("nav-open-folder"), Some(icon::FOLDER_OPEN), false).clicked() {
                    crate::downloads::open_folder();
                }
                if !songs.is_empty() {
                    select_pill(ui, &mut app.selection, &app.page);
                    find_box_right(ui, &mut app.find, &mut app.selection, &app.page, songs);
                }
            });
            // Side by side, as many to a line as fit at 280 wide or more.
            let mut cancel = None;
            let (gap, full) = (8.0, ui.available_width());
            let cols = (((full + gap) / (280.0 + gap)).floor() as usize).max(1);
            let w = (full - gap * (cols - 1) as f32) / cols as f32;
            for line in app.download_runs.chunks(cols) {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for r in line {
                        if download_run(ui, r, run_thumbs(app, &r.key), w) {
                            cancel = Some(r.key.clone());
                        }
                    }
                });
            }
            if let Some(key) = cancel {
                app.actions.push(Action::CancelDownload(key));
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(crate::tr!("nav-offline-downloads"))
                    .font(theme::regular(13.0))
                    .color(theme::text_dim()),
            );
            ui.add_space(12.0);
            if songs.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new(crate::tr!("nav-no-downloads")).color(theme::text_dim()));
                return;
            }
            list(ui, &rows, &app.liked, songs, true, plain, ListCtx { sel: &mut app.selection, find: &app.find, drag: &mut app.row_drag, movable: false, page: &app.page, own: false, album: None, playlist_numbers: false }, &mut app.actions);
        }
        LibTab::Recognized => {
            let songs = app.recognized.songs();
            if songs.is_empty() {
                ui.add_space(20.0);
                ui.label(RichText::new(crate::tr!("nav-no-recognized")).color(theme::text_dim()));
                return;
            }
            ui.horizontal(|ui| {
                if pill(ui, crate::tr!("ui-play"), Some(icon::PLAY), true).clicked() {
                    app.actions.push(play_all(&app.find, &app.page, songs));
                }
                if pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() {
                    app.actions.push(Action::Shuffle(songs.to_vec()));
                }
                select_pill(ui, &mut app.selection, &app.page);
                if pill(ui, crate::tr!("settings-clear"), None, false).clicked() {
                    app.dialog = Some(super::Dialog::ConfirmClearRecognized);
                }
                find_box_right(ui, &mut app.find, &mut app.selection, &app.page, songs);
            });
            ui.add_space(10.0);
            list(ui, &rows, &app.liked, songs, true, plain, ListCtx { sel: &mut app.selection, find: &app.find, drag: &mut app.row_drag, movable: false, page: &app.page, own: false, album: None, playlist_numbers: false }, &mut app.actions);
        }
        // Liked Music, and the songs saved to the library: kept like any playlist.
        LibTab::Songs | LibTab::Saved => {
            let id = if tab == LibTab::Songs { super::LIKED_MUSIC } else { super::LIBRARY_SONGS };
            if app.opened(id).is_none() {
                placeholder(app, ui, now, 1, 48.0);
                return;
            }
            let more = app.receiving(id);
            let Some(o) = app.lists.get(id) else { return };
            app.find.hold(&app.page, !o.complete);
            let liked = &o.c.tracks;
            if liked.is_empty() && o.complete {
                ui.add_space(20.0);
                ui.label(RichText::new(crate::tr!("nav-empty")).color(theme::text_dim()));
            }
            if !liked.is_empty() {
                ui.horizontal(|ui| {
                    if pill(ui, crate::tr!("ui-play"), Some(icon::PLAY), true).clicked() {
                        app.actions.push(play_all(&app.find, &app.page, liked));
                    }
                    if pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() {
                        app.actions.push(Action::Shuffle(liked.clone()));
                    }
                    select_pill(ui, &mut app.selection, &app.page);
                    find_box_right(ui, &mut app.find, &mut app.selection, &app.page, liked);
                });
                ui.add_space(10.0);
            }
            list(ui, &rows, &app.liked, liked, true, plain, ListCtx { sel: &mut app.selection, find: &app.find, drag: &mut app.row_drag, movable: false, page: &app.page, own: false, album: None, playlist_numbers: app.playlist_track_numbers }, &mut app.actions);
            if more {
                widgets::skeleton_rows(ui, now, 3);
            }
        }
        _ => {
            if app.library.is_none() {
                placeholder(app, ui, now, 2, CARD);
                return;
            }
            let Some(lib) = &app.library else { return };
            let cards = match tab {
                LibTab::Playlists => &lib.playlists,
                LibTab::Albums => &lib.albums,
                LibTab::Artists => &lib.artists,
                LibTab::Podcasts => &lib.podcasts,
                LibTab::Songs | LibTab::Saved | LibTab::History | LibTab::Uploads | LibTab::Downloads | LibTab::Cached | LibTab::Recognized => unreachable!(),
            };
            let page = &app.page;
            ui.horizontal(|ui| {
                if tab == LibTab::Playlists && pill(ui, crate::tr!("ui-new-playlist"), None, false).clicked() {
                    app.actions.push(Action::NewPlaylist(Vec::new()));
                }
                if !cards.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| sort_pill(ui, &mut app.find, page, false, InLibrary::No));
                }
            });
            ui.add_space(14.0);
            // A part that didn't load is empty only for now, so it gets no message.
            let failed = match tab {
                LibTab::Albums => lib.albums_failed,
                LibTab::Artists => lib.artists_failed,
                _ => false,
            };
            if tab != LibTab::Playlists && cards.is_empty() && !failed {
                ui.add_space(20.0);
                ui.label(RichText::new(crate::tr!("nav-empty")).color(theme::text_dim()));
            }
            let side = (tab == LibTab::Playlists).then_some((app.pinned.as_slice(), app.hidden.as_slice()));
            let order = super::collections::pinned_first(side.map_or(&[][..], |s| s.0), cards, app.find.cards(page, cards).iter().copied());
            grid(ui, cards, &order, side, &mut app.actions);
        }
    }
}

// ------------------------------------------------------------------ settings

/// Settings' categories, listed in groups down the side of its sheet.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SettingsTab {
    #[default]
    General,
    Downloads,
    Shortcuts,
    Account,
    Connections,
    Themes,
    Appearance,
    Mini,
    Playback,
    Sound,
    Equalizer,
    Lyrics,
    Videos,
    Content,
    Advanced,
    About,
}

/// What a category's row shows beside its name: one of the icon font's glyphs, or a Lucide
/// outline the font hasn't got.
enum TabIcon {
    Glyph(char),
    Path(&'static str),
}

/// Lucide 0.460's outlines (ISC, as the icon font), as path data in its 24-unit box.
mod tab_icons {
    pub const SLIDERS: &str = "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4";
    pub const CLAPPERBOARD: &str = "M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3ZM6.2 5.3l3.1 3.9M12.4 3.4l3.1 4M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z";
    pub const SHIELD: &str = "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z";
    pub const PALETTE: &str = "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2zM13 6.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0M17 10.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0M8 7.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0M6 12.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0";
    pub const PAINTBRUSH: &str = "M14.622 17.897l-10.68-2.913M18.376 2.622a1 1 0 1 1 3.002 3.002L17.36 9.643a.5.5 0 0 0 0 .707l.944.944a2.41 2.41 0 0 1 0 3.408l-.944.944a.5.5 0 0 1-.707 0L8.354 7.348a.5.5 0 0 1 0-.707l.944-.944a2.41 2.41 0 0 1 3.408 0l.944.944a.5.5 0 0 0 .707 0zM9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15";
    pub const KEYBOARD: &str = "M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z";
    pub const WRENCH: &str = "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z";
    pub const INFO: &str = "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0M12 16v-4M12 8h.01";
}

impl SettingsTab {
    /// In the order they're listed.
    pub(super) const ALL: [Self; 16] = [
        Self::General,
        Self::Downloads,
        Self::Shortcuts,
        Self::Account,
        Self::Connections,
        Self::Themes,
        Self::Appearance,
        Self::Mini,
        Self::Playback,
        Self::Sound,
        Self::Equalizer,
        Self::Lyrics,
        Self::Videos,
        Self::Content,
        Self::Advanced,
        Self::About,
    ];

    /// The categories under their group's heading.
    fn groups() -> [(&'static str, &'static [Self]); 5] {
        use SettingsTab::*;
        [
            (tr!("settings-group-app"), &[General, Downloads, Shortcuts]),
            (tr!("settings-group-accounts"), &[Account, Connections]),
            (tr!("settings-group-look"), &[Themes, Appearance, Mini]),
            (tr!("settings-group-listening"), &[Playback, Sound, Equalizer, Lyrics, Videos, Content]),
            (tr!("settings-group-more"), &[Advanced, About]),
        ]
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Playback => tr!("settings-playback"),
            Self::Sound => tr!("settings-sound"),
            Self::Equalizer => tr!("settings-equalizer"),
            Self::Lyrics => tr!("settings-lyrics"),
            Self::Videos => tr!("settings-music-videos"),
            Self::Content => tr!("settings-content-and-ratings"),
            Self::Themes => tr!("settings-themes"),
            Self::Appearance => tr!("settings-appearance"),
            Self::Mini => tr!("settings-mini-player"),
            Self::Account => tr!("settings-account"),
            Self::Connections => tr!("settings-connections"),
            Self::General => tr!("settings-general"),
            Self::Downloads => tr!("settings-downloads"),
            Self::Shortcuts => tr!("settings-keyboard-shortcuts"),
            Self::Advanced => tr!("settings-advanced"),
            Self::About => tr!("settings-about"),
        }
    }

    fn icon(self) -> TabIcon {
        use TabIcon::{Glyph, Path};
        match self {
            Self::Playback => Glyph(icon::PLAY),
            Self::Sound => Glyph(icon::VOLUME_2),
            Self::Equalizer => Path(tab_icons::SLIDERS),
            Self::Lyrics => Glyph(icon::MIC_VOCAL),
            Self::Videos => Path(tab_icons::CLAPPERBOARD),
            Self::Content => Path(tab_icons::SHIELD),
            Self::Themes => Path(tab_icons::PALETTE),
            Self::Appearance => Path(tab_icons::PAINTBRUSH),
            Self::Mini => Glyph(icon::PICTURE_IN_PICTURE),
            Self::Account => Glyph(icon::CIRCLE_USER),
            Self::Connections => Glyph(icon::LINK),
            Self::General => Glyph(icon::SETTINGS),
            Self::Downloads => Glyph(icon::DOWNLOAD),
            Self::Shortcuts => Path(tab_icons::KEYBOARD),
            Self::Advanced => Path(tab_icons::WRENCH),
            Self::About => Path(tab_icons::INFO),
        }
    }

    fn paint_icon(self, ui: &Ui, center: egui::Pos2, size: f32, color: Color32) {
        match self.icon() {
            TabIcon::Glyph(g) => widgets::icon_at(ui, center, g, size, color),
            TabIcon::Path(d) => super::vector::lucide(ui, d, center, size, color),
        }
    }
}

/// What Settings' search box is looking for, for the frame being drawn. Only Settings
/// sets it, so the rows and cards other pages borrow stay as they are.
#[derive(Default)]
struct SettingsFilter {
    words: Vec<String>,
    /// The section and category being drawn, which count as part of each row's text.
    section: String,
    tab: &'static str,
    /// What's shown so far, in this section and on the whole page.
    in_section: usize,
    total: usize,
}

thread_local! {
    static FILTER: RefCell<SettingsFilter> = RefCell::default();
}

fn settings_words(query: &str) -> Vec<String> {
    super::find::fold(query).split_whitespace().map(str::to_owned).collect()
}

/// Every word is in the text or section name, ignoring case and accents. Also try
/// the original spelling so a word half typed ("colou") still finds "colours".
fn words_match(words: &[String], section: &str, text: &str) -> bool {
    words_in(words, section, text, false)
}

/// [`words_match`] for a theme's card. Its description is prose, which has a short word
/// inside a longer one often ("mini" in "Minimal"), so there a short word must be a
/// whole one.
fn theme_match(words: &[String], section: &str, text: &str) -> bool {
    words_in(words, section, text, true)
}

fn words_in(words: &[String], section: &str, text: &str, whole: bool) -> bool {
    let (section, text) = (super::find::fold(section), super::find::fold(text));
    let (section_one, text_one) = (one_spelling(&section), one_spelling(&text));
    words.iter().enumerate().all(|(i, w)| {
        let (one, last) = (one_spelling(w), i + 1 == words.len());
        let found = |s: &&String, w: &str| if whole { word_in(s, w, last) } else { s.contains(w) };
        [&section, &text].iter().any(|s| found(s, w)) || [&section_one, &text_one].iter().any(|s| found(s, &one))
    })
}

/// Whether `w` is in `s`, a short word as a whole one there, or with an "s", unless it's
/// the `last` word, which may be half typed: then as the start of one.
fn word_in(s: &str, w: &str, last: bool) -> bool {
    if w.len() > 4 || !w.chars().all(|c| c.is_ascii_alphanumeric()) {
        return s.contains(w);
    }
    s.split(|c: char| !c.is_alphanumeric()).any(|t| if last { t.starts_with(w) } else { t == w || t.strip_suffix('s') == Some(w) })
}

/// British and American spellings as one, so "centred" finds "Centered" and "color"
/// finds "Colours".
fn one_spelling(s: &str) -> String {
    s.replace("centred", "centered").replace("centre", "center").replace("colour", "color")
}

pub(super) fn filtering() -> bool {
    FILTER.with_borrow(|f| !f.words.is_empty())
}

/// Whether what's looked for is in `text`, and it isn't counted as shown.
fn filter_hit(text: &str) -> bool {
    FILTER.with_borrow(|f| f.words.is_empty() || words_match(&f.words, &f.section, text))
}

/// Whether something described by `text` is shown. In a search it's counted, and set off
/// from what's above it, as the rows that would have gone between aren't there.
pub(super) fn filter_show(ui: &mut Ui, text: &str) -> bool {
    if !filtering() {
        return true;
    }
    if !filter_hit(text) {
        return false;
    }
    let first = FILTER.with_borrow_mut(|f| {
        f.in_section += 1;
        f.total += 1;
        f.in_section == 1
    });
    if !first {
        divider_line(ui);
    }
    true
}

/// A window narrower than this has Settings fill it, its categories a page of their own.
const SETTINGS_NARROW: f32 = 860.0;
/// The sheet's largest size, for a big monitor.
const SETTINGS_MAX: Vec2 = vec2(1180.0, 860.0);
const SETTINGS_NAV: f32 = 236.0;
const SETTINGS_HEAD: f32 = 56.0;
const SETTINGS_COLUMN: f32 = 760.0;
const SETTINGS_SEARCH_H: f32 = 34.0;

/// Settings, as a sheet over the app: its categories down the side and the one picked
/// beside them. `region`: the window above the player bar, which stays usable under it.
pub(super) fn settings_sheet(app: &mut App, ctx: &egui::Context, region: Rect) {
    // Faded linearly: eased, it would hang on screen most of the way out.
    let e = theme::anim_bool_linear(ctx, "settings-sheet", app.settings_open, 0.16);
    if e <= 0.001 {
        // Opened again, a narrow window starts at the list of categories.
        app.settings_page = false;
        return;
    }
    let words = settings_words(&app.settings_query);
    FILTER.set(SettingsFilter { words, ..Default::default() });
    let narrow = region.width() < SETTINGS_NARROW;
    // Clear of the window's own buttons, which stay over it.
    let top = if super::titlebar::custom() || cfg!(target_os = "macos") { 44.0 } else { 16.0 };
    let sheet = if narrow {
        region.with_min_y(region.top() + top)
    } else {
        let room = Rect::from_min_max(pos2(region.left() + 32.0, region.top() + top), pos2(region.right() - 32.0, region.bottom() - 20.0));
        Rect::from_center_size(room.center(), room.size().min(SETTINGS_MAX))
    };
    let sheet = sheet.translate(vec2(0.0, (1.0 - theme::ease_out(e)) * 14.0));
    // Over the queue, when it floats over the page too.
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("settings-sheet"));
    ctx.move_to_top(layer);
    // The sheet stops above the player bar so the bar stays usable, but its scrim covers the
    // whole window so the bar does not remain visually bright under Settings.
    ctx.layer_painter(layer).rect_filled(ctx.content_rect(), 0.0, theme::shade(0.45 * e));
    egui::Area::new(egui::Id::unique("settings-sheet")).order(egui::Order::Middle).fixed_pos(region.min).constrain(false).show(ctx, |ui| {
        ui.set_clip_rect(region);
        // The app shows through, dimmed, and a click on it closes Settings.
        let scrim = ui.allocate_rect(region, Sense::click());
        super::titlebar::drag_area(ui, Rect::from_min_size(region.min, vec2(region.width(), top)), "settings-scrim");
        ui.multiply_opacity(e);
        let frame = super::notes::surface();
        let [r, g, b, _] = frame.fill.to_srgba_unmultiplied();
        let radius = if narrow { egui::CornerRadius { nw: frame.corner_radius.nw, ne: frame.corner_radius.ne, sw: 0, se: 0 } } else { frame.corner_radius };
        let frame = frame.fill(Color32::from_rgb(r, g, b)).corner_radius(radius);
        ui.painter().add(if narrow { frame.shadow(egui::epaint::Shadow::NONE) } else { frame }.paint(sheet));
        // Clicks on the sheet are its own.
        ui.interact(sheet, ui.scope_id().with("sheet"), Sense::click());
        let line = egui::Stroke::new(1.0, theme::glass(0.07));
        if narrow {
            settings_header(app, ui, Rect::from_min_size(sheet.min, vec2(sheet.width(), SETTINGS_HEAD)), true);
            ui.painter().hline(sheet.x_range(), sheet.top() + SETTINGS_HEAD, line);
            let below = sheet.with_min_y(sheet.top() + SETTINGS_HEAD + 1.0);
            if app.settings_page && !filtering() {
                settings_body(app, ui, below);
            } else {
                let mut search = ui.new_child(egui::UiBuilder::new().max_rect(below.shrink2(vec2(16.0, 12.0))).layout(egui::Layout::top_down(egui::Align::Min)));
                settings_search(app, &mut search);
                let rest = below.with_min_y(search.min_rect().bottom() + 6.0);
                if filtering() {
                    settings_body(app, ui, rest);
                } else {
                    settings_nav(app, &mut ui.new_child(egui::UiBuilder::new().max_rect(rest.shrink2(vec2(10.0, 0.0)))), true);
                }
            }
        } else {
            let nav = sheet.with_max_x(sheet.left() + SETTINGS_NAV);
            let rr = egui::CornerRadius { nw: radius.nw, sw: radius.sw, ne: 0, se: 0 };
            ui.painter().rect_filled(nav, rr, theme::glass(0.03));
            ui.painter().vline(nav.right(), nav.y_range(), line);
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(nav.shrink2(vec2(12.0, 14.0))).layout(egui::Layout::top_down(egui::Align::Min)));
            settings_search(app, &mut side);
            side.add_space(6.0);
            settings_nav(app, &mut side, false);
            let main = sheet.with_min_x(nav.right() + 1.0);
            settings_header(app, ui, Rect::from_min_size(main.min, vec2(main.width(), SETTINGS_HEAD)), false);
            ui.painter().hline(main.x_range(), main.top() + SETTINGS_HEAD, line);
            settings_body(app, ui, main.with_min_y(main.top() + SETTINGS_HEAD + 1.0));
        }
        if scrim.clicked() {
            app.settings_open = false;
        }
    });
    FILTER.take();
}

/// Above what's on show: where it is, and what closes it. A restart that settings changed
/// here are waiting on is a button in it, so nothing on the page moves for it.
fn settings_header(app: &mut App, ui: &mut Ui, rect: Rect, narrow: bool) {
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(if narrow { 10.0 } else { 24.0 }, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let page = if filtering() { tr!("settings-search-results") } else { app.settings_tab.label() };
    if !narrow {
        row.label(RichText::new(tr!("settings-title")).font(theme::regular(14.5)).color(theme::text_dim()));
        widgets::icon_at(&row, pos2(row.cursor().left() + 11.0, rect.center().y), icon::CHEVRON_RIGHT, 14.0, theme::text_faint());
        row.add_space(22.0);
        row.label(RichText::new(page).font(theme::semibold(14.5)).color(theme::text()));
    } else if app.settings_page && !filtering() {
        if widgets::icon_button(&mut row, icon::CHEVRON_LEFT, 18.0, crate::tr!("nav-back"), false).clicked() {
            app.settings_page = false;
        }
        row.label(RichText::new(page).font(theme::bold(17.0)).color(theme::text()));
    } else {
        row.add_space(6.0);
        row.label(RichText::new(tr!("settings-title")).font(theme::bold(19.0)).color(theme::text()));
    }
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if widgets::icon_button(ui, icon::X, 16.0, crate::tr!("ui-close"), false).clicked() {
            app.settings_open = false;
        }
        let why = restart_reasons(app);
        if !why.is_empty() {
            ui.add_space(6.0);
            if pill(ui, tr!("settings-restart-to-apply"), None, true).on_hover_text(why.join("\n\n")).clicked() {
                app.restart(ui.ctx());
            }
        }
    });
}

/// What's been changed that only takes effect from the next start, as each one says it.
fn restart_reasons(app: &App) -> Vec<&'static str> {
    use super::mini;
    use crate::renderer::{self, Renderer};
    let opengl = renderer::active() == Renderer::OpenGl;
    let mut why = Vec::new();
    if crate::i18n::resolve(app.language.as_deref()) != crate::i18n::current() {
        why.push(tr!("settings-language-restart-desc"));
    }
    // A Wayland window can only be minimized, and can't bring itself back: from the next
    // start the app opens an X11 window instead while this is on.
    if app.close_to_tray && crate::wayland_window() {
        why.push(tr!("settings-close-to-tray-restart-desc"));
    }
    if cfg!(target_os = "linux") && app.titlebar_saved.own_here() != super::titlebar::custom() && std::env::var_os("YTM_NATIVE_TITLEBAR").is_none() {
        why.push(tr!("settings-title-bar-restart-desc"));
    }
    if app.wgpu_renderer != (renderer::active() == Renderer::Wgpu) {
        why.push(tr!("settings-renderer-restart-desc"));
    }
    #[cfg(windows)]
    if app.disable_rtss != crate::rtss::active() {
        why.push(tr!("settings-rtss-restart-desc"));
    }
    // The window type follows from the next start (Close to tray's covers it on).
    if crate::wayland_session() && app.mini_x11 == crate::wayland_window() && !app.close_to_tray {
        why.push(tr!("settings-keep-on-top-wayland-restart-desc"));
    }
    if opengl && app.pill_saved != mini::pill_active() {
        why.push(tr!("settings-pill-mini-player-restart-desc"));
    }
    if opengl && crate::backdrop::supported() && app.backdrop_saved != crate::backdrop::active() {
        why.push(tr!("settings-window-material-restart-desc"));
    }
    if app.proxy_saved != *crate::proxy::active() {
        why.push(tr!("settings-proxy-restart-desc"));
    }
    if app.dns_saved != *crate::dns::active() {
        why.push(tr!("settings-dns-restart-desc"));
    }
    why
}

/// The settings on show, in a column down the middle of `rect`; in a search, every one
/// that matches.
fn settings_body(app: &mut App, ui: &mut Ui, rect: Rect) {
    let mut area = egui::ScrollArea::vertical().id_salt(("settings", if filtering() { None } else { Some(app.settings_tab.label()) })).auto_shrink(false);
    // Dev hook: YTM_SCROLL=<px> pins the page scroll, for screenshots of lower sections.
    if let Some(y) = super::dev_var("YTM_SCROLL").and_then(|v| v.parse::<f32>().ok()) {
        area = area.vertical_scroll_offset(y);
    }
    let mut column = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    column.set_clip_rect(rect.intersect(ui.clip_rect()));
    area.show_viewport(&mut column, |ui, viewport| {
        let w = ui.available_width();
        let col = (w - 48.0).clamp(0.0, SETTINGS_COLUMN);
        let side = ((w - col) / 2.0).min(127.0) as i8;
        egui::Frame::new().inner_margin(egui::Margin { left: side, right: side, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.set_width(col);
            if filtering() {
                for tab in SettingsTab::ALL {
                    FILTER.with_borrow_mut(|f| f.tab = tab.label());
                    settings_tab(app, ui, tab);
                }
                if FILTER.with_borrow(|f| f.total == 0) {
                    // In the middle of the column, as the other empty pages, not a line in its corner.
                    ui.add_space(96.0);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                        widgets::icon_at(ui, r.center(), icon::SEARCH, 32.0, theme::text_faint());
                        ui.add_space(14.0);
                        ui.label(RichText::new(tr!("settings-no-match", query = app.settings_query.trim())).font(theme::semibold(16.0)).color(theme::text_dim()));
                    });
                }
            } else {
                FILTER.with_borrow_mut(|f| f.tab = app.settings_tab.label());
                settings_tab(app, ui, app.settings_tab);
            }
            ui.add_space(32.0);
        });
        // A search's results follow what's typed.
        if !filtering() {
            // The space the room's own spacing takes counts too: a short page doesn't scroll.
            let h = ui.min_rect().height() + ui.spacing().item_spacing.y;
            let room = settle_room(ui.ctx(), viewport.bottom() - h, (viewport.height() - h).max(0.0), h);
            if room > 0.0 {
                ui.add_space(room);
            }
        }
    });
}

/// Empty room under the settings, `h` tall now, when a section folds away (Discord's,
/// switched off) while scrolled down: while the page shrinks, all the room it takes to
/// stay where it's scrolled to (`needed`), so the section folds up under the pointer
/// rather than pull the page down; then less and less, so the page glides to its end.
/// `fill`: what only fills out a page shorter than the window, which moves nothing, so
/// it isn't part of the glide.
fn settle_room(ctx: &egui::Context, needed: f32, fill: f32, h: f32) -> f32 {
    #[derive(Clone, Copy, Default)]
    struct Settle {
        h: f32,
        /// The room that keeps the page where it was, past `fill`.
        scroll: f32,
        since: f64,
    }
    const SECS: f64 = 0.45;
    let id = egui::Id::unique("settings-settle");
    let now = ctx.input(|i| i.time);
    let mut s = ctx.data(|d| d.get_temp::<Settle>(id)).unwrap_or_default();
    let needed = needed.max(0.0);
    if h < s.h - 0.5 {
        s.scroll = (needed - fill).max(0.0);
        s.since = now;
    }
    s.h = h;
    ctx.data_mut(|d| d.insert_temp(id, s));
    let t = ((now - s.since) / theme::secs(SECS)) as f32;
    // Scrolling back up meanwhile gives it back sooner.
    let room = (fill + s.scroll * (1.0 - theme::ease_in_out(t.clamp(0.0, 1.0)))).min(needed);
    if t < 1.0 && s.scroll > 0.0 {
        ctx.request_repaint();
    }
    room
}

/// Picking a category ends a search: it's where you were looking to go.
fn settings_open(app: &mut App, tab: SettingsTab) {
    app.settings_tab = tab;
    app.settings_query.clear();
    app.settings_page = true;
}

fn settings_tab(app: &mut App, ui: &mut Ui, tab: SettingsTab) {
    match tab {
        SettingsTab::Playback => {
            settings_playback(app, ui);
            settings_tempo(app, ui);
            settings_remembered(app, ui);
            settings_sources(app, ui);
        }
        SettingsTab::Sound => settings_sound(app, ui),
        SettingsTab::Equalizer => settings_equalizer(app, ui),
        SettingsTab::Lyrics => settings_lyrics(app, ui),
        SettingsTab::Videos => settings_videos(app, ui),
        SettingsTab::Content => settings_content(app, ui),
        SettingsTab::Themes => settings_themes(app, ui),
        SettingsTab::Appearance => {
            settings_appearance(app, ui);
            settings_app_icon(app, ui);
        }
        SettingsTab::Mini => settings_mini(app, ui),
        SettingsTab::Account => settings_account(app, ui),
        SettingsTab::Connections => {
            settings_connections(app, ui);
            super::presence::settings(app, ui);
            super::transfer::settings_section(app, ui);
        }
        SettingsTab::General => {
            settings_language(app, ui);
            settings_window(app, ui);
            settings_song_info(app, ui);
            settings_sharing(app, ui);
            settings_home(app, ui);
        }
        SettingsTab::Downloads => {
            settings_downloads(app, ui);
            settings_storage(app, ui);
        }
        SettingsTab::Shortcuts => {
            #[cfg(not(target_os = "macos"))]
            settings_section(ui, tab.label(), None, None, |ui| {
                super::hotkeys::settings_rows(app, ui, &[crate::hotkeys::Cmd::OpenSettings]);
            });
            super::hotkeys::settings_section(app, ui);
            settings_shortcuts(ui);
        }
        SettingsTab::Advanced => {
            settings_advanced(app, ui);
            settings_section(ui, tr!("settings-network"), None, None, |ui| network(app, ui));
        }
        SettingsTab::About => {
            settings_updates(app, ui);
            settings_about(app, ui);
            if !filtering() {
                settings_sign_off(app, ui);
            }
        }
    }
}

/// The categories under their groups' headings. `chevrons`: a narrow window's list, where
/// each one opens as a page of its own.
fn settings_nav(app: &mut App, ui: &mut Ui, chevrons: bool) {
    let accent = app.accent_color();
    let mut pick = None;
    egui::ScrollArea::vertical().id_salt("settings-nav").auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, (group, tabs)) in SettingsTab::groups().into_iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), if i == 0 { 24.0 } else { 34.0 }), Sense::hover());
            ui.painter().text(pos2(rect.left() + 10.0, rect.bottom() - 7.0), Align2::LEFT_BOTTOM, group, theme::semibold(12.0), theme::text_faint());
            for &tab in tabs {
                let selected = !chevrons && !filtering() && tab == app.settings_tab;
                if settings_nav_row(ui, tab, selected, chevrons, accent).clicked() {
                    pick = Some(tab);
                }
            }
        }
        ui.add_space(10.0);
    });
    if let Some(t) = pick {
        settings_open(app, t);
    }
}

fn settings_nav_row(ui: &mut Ui, tab: SettingsTab, selected: bool, chevron: bool, accent: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if chevron { 44.0 } else { 32.0 }), Sense::click());
    let resp = named(resp, tab.label()).on_hover_cursor(egui::CursorIcon::PointingHand);
    // Too long for the column, it ends in "…", in full on hover.
    let room = rect.width() - 40.0 - if chevron { 32.0 } else { 10.0 };
    let text = widgets::galley_based(ui, tab.label(), theme::semibold(13.5), Color32::PLACEHOLDER, room, widgets::ui_base());
    let resp = if widgets::is_elided(&text, tab.label()) { resp.on_hover_text(tab.label()) } else { resp };
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.15);
    if h + s > 0.0 {
        ui.painter().rect_filled(rect, theme::corner(8.0), theme::glass(0.05 * h + 0.09 * s));
    }
    let color = theme::lerp_color(theme::text_dim(), theme::text(), h.max(s));
    tab.paint_icon(ui, pos2(rect.left() + 20.0, rect.center().y), 16.0, theme::lerp_color(color, accent, s));
    ui.painter().galley(pos2(rect.left() + 40.0, rect.center().y - text.size().y / 2.0), text, color);
    if chevron {
        widgets::icon_at(ui, pos2(rect.right() - 16.0, rect.center().y), icon::CHEVRON_RIGHT, 15.0, theme::text_faint());
    }
    resp
}

fn settings_search(app: &mut App, ui: &mut Ui) {
    let (rect, field) = ui.allocate_exact_size(vec2(ui.available_width(), SETTINGS_SEARCH_H), Sense::click());
    let field = field.on_hover_cursor(egui::CursorIcon::Text);
    ui.painter().rect_filled(rect, theme::corner(9.0), theme::glass(0.07));
    widgets::icon_at(ui, pos2(rect.left() + 16.0, rect.center().y), icon::SEARCH, 14.0, theme::text_dim());
    let clearable = !app.settings_query.is_empty();
    let end = rect.right() - if clearable { 32.0 } else { 34.0 };
    let inner = Rect::from_min_max(pos2(rect.left() + 31.0, rect.top() + 3.0), pos2(end, rect.bottom() - 3.0));
    let hint = tr!("settings-search-box");
    let edit = ui.put(
        inner,
        egui::TextEdit::singleline(&mut app.settings_query)
            .id(egui::Id::unique("settings-search"))
            .hint_text(widgets::ui_text(hint, egui::TextStyle::Body.resolve(ui.style()), theme::text_faint()))
            .font(theme::regular(13.5))
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    ).accessible_name(hint);
    if clearable {
        let x = Rect::from_center_size(pos2(rect.right() - 17.0, rect.center().y), Vec2::splat(24.0));
        let resp = named(ui.interact(x, ui.scope_id().with("settings-clear"), Sense::click()), tr!("settings-clear")).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        if h > 0.0 {
            ui.painter().circle_filled(x.center(), 12.0, theme::glass(0.10 * h));
        }
        widgets::icon_at(ui, x.center(), icon::X, 13.0, theme::lerp_color(theme::text_dim(), theme::text(), h));
        if resp.clicked() {
            app.settings_query.clear();
            edit.request_focus();
        }
    } else if !edit.has_focus() {
        // `/` goes to the search box, as on the web.
        let key = Rect::from_center_size(pos2(rect.right() - 17.0, rect.center().y), vec2(18.0, 18.0));
        ui.painter().rect_stroke(key, theme::corner(4.0), egui::Stroke::new(1.0, theme::glass(0.16)), egui::StrokeKind::Inside);
        ui.painter().text(key.center(), Align2::CENTER_CENTER, "/", theme::semibold(11.0), theme::text_faint());
    }
    if field.clicked() || (!ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Slash))) {
        edit.request_focus();
    }
    // Esc takes the focus from a text box: it clears this one too.
    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.settings_query.clear();
    }
}


/// Settings › Account: signing in and out, and which channel to use.
fn settings_account(app: &mut App, ui: &mut Ui) {
    let busy = app.signing_in.load(Ordering::Relaxed);
    let (mut sign_in, mut sign_out) = (false, false);
    // Asked again now and then while Settings shows: a failed ask, or a channel made since.
    let now = ui.input(|i| i.time);
    if app.logged_in && app.channels_asked.is_none_or(|at| now - at > 60.0) {
        app.channels_asked = Some(now);
        app.backend.request(crate::backend::Req::Channels);
    }
    settings_section(ui, tr!("settings-account"), None, None, |ui| {
        if app.logged_in {
            let name = app.account_name.clone().unwrap_or_else(|| "YouTube Music".to_owned());
            let desc = if cfg!(windows) { tr!("settings-signed-in-desc") } else { tr!("settings-signed-in-desc-system") };
            setting_row_buttons(ui, &name, Some(desc), &[tr!("settings-sign-out")], |ui| {
                sign_out = pill(ui, tr!("settings-sign-out"), Some(icon::LOG_OUT), false).clicked();
            });
            // Also with one, when the one in use isn't it (a brand channel since deleted).
            if app.channels.as_ref().is_some_and(|c| c.list.len() > 1 || !c.list.iter().any(|l| l.page_id == c.current)) {
                divider(ui);
                setting_row(ui, tr!("settings-channel"), Some(tr!("settings-channel-desc")), |ui| {
                    channel_picker(app, ui);
                });
            }
            divider(ui);
            setting_row(ui, tr!("settings-music-premium"), Some(tr!("settings-music-premium-desc")), |ui| {
                if toggle(ui, &mut app.music_premium, tr!("settings-music-premium")).changed() {
                    app.backend.set_music_premium(app.music_premium);
                    // Turned on: the signed-in player gets ready for the songs it now plays.
                    if app.music_premium {
                        app.backend.warm_signed_in();
                    }
                }
            });
        } else {
            setting_row_buttons(ui, tr!("settings-not-signed-in"), Some(tr!("settings-not-signed-in-desc")), &[tr!("settings-sign-in-with-google")], |ui| {
                if busy {
                    widgets::loader(ui);
                } else {
                    sign_in = pill(ui, tr!("settings-sign-in-with-google"), Some(icon::CIRCLE_USER), true).clicked();
                }
            });
            divider(ui);
            setting_row_buttons(ui, tr!("settings-sign-in-with-cookies"), Some(tr!("settings-sign-in-with-cookies-desc")), &[tr!("settings-paste-cookies")], |ui| {
                if pill(ui, tr!("settings-paste-cookies"), None, false).clicked() {
                    app.cookie_import_open = !app.cookie_import_open;
                }
            });
            if app.cookie_import_open {
                ui.add_space(4.0);
                if super::account::cookie_paste_box(
                    ui,
                    &mut app.cookie_input,
                    tr!("settings-cookie-instructions"),
                    tr!("settings-cookie-hint"),
                    "https://www.youtube.com/",
                    busy,
                ) {
                    let cookie = super::account::normalize_cookie_header(&app.cookie_input);
                    if !cookie.is_empty() {
                        app.backend.request(crate::backend::Req::SetCookie(cookie));
                        app.cookie_input.clear();
                        app.cookie_import_open = false;
                    }
                }
            }
        }
    });
    if busy && !filtering() {
        ui.add_space(6.0);
        widgets::note(ui, tr!("settings-sign-in-finish"), theme::regular(12.5), theme::text_dim());
    }
    if sign_in {
        app.start_sign_in(ui.ctx());
    }
    if sign_out {
        app.settle_now();
        app.backend.request(crate::backend::Req::Logout);
    }
}

fn channel_picker(app: &mut App, ui: &mut Ui) {
    let Some(crate::backend::Channels { list, current, epoch }) = &app.channels else { return };
    // A brand channel often has the account's name: the handle, or "No channel" (as
    // YouTube's switcher says), tells them apart.
    let label = |c: &crate::ytm::Channel| match (&c.handle, c.has_channel) {
        (Some(h), _) => format!("{} ({h})", c.name),
        (None, false) => tr!("settings-no-channel", name = c.name.as_str()),
        (None, true) => c.name.clone(),
    };
    // The button is narrower: a handle alone is enough there.
    let shown = match list.iter().find(|c| c.page_id == *current) {
        Some(c) => c.handle.clone().unwrap_or_else(|| label(c)),
        None => tr!("settings-another-channel").to_owned(),
    };
    // A transfer would go on as the new channel.
    if app.transfer.running() {
        widgets::note(ui, tr!("settings-channel-not-during-transfer"), theme::regular(13.0), theme::text_dim());
        return;
    }
    let switching = app.switching_to.is_some();
    let btn = dropdown_button(ui, if switching { tr!("settings-switching") } else { &shown }, 220.0, tr!("settings-channel"));
    let mut pick = None;
    widgets::menu_popup(&btn).show(|ui| {
        widgets::menu_body(ui, 300.0);
        dropdown_list(ui, 320.0, |ui| {
            for c in list {
                if option_row(ui, &label(c), c.page_id == *current).clicked() {
                    pick = Some(c.clone());
                    ui.close();
                }
            }
        });
    });
    if let Some(c) = pick.filter(|c| c.page_id != *current && !switching) {
        app.switching_to = Some(label(&c));
        let epoch = *epoch;
        app.settle_now();
        app.backend.request(crate::backend::Req::SwitchChannel { page_id: c.page_id, epoch });
    }
}

/// Settings › Playback.
fn settings_playback(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-playback"), None, None, |ui| {
        setting_row(ui, tr!("settings-autoplay"), Some(tr!("settings-autoplay-desc")), |ui| {
            toggle(ui, &mut app.autoplay, tr!("settings-autoplay"));
        });
        divider(ui);
        if app.autoplay {
            let title = tr!("settings-autoplay-from");
            setting_row(ui, title, Some(tr!("settings-autoplay-from-desc")), |ui| {
                let label = |related| if related { tr!("player-related") } else { tr!("ui-radio") };
                let btn = dropdown_button(ui, label(app.autoplay_related), 160.0, title);
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 160.0);
                    for related in [false, true] {
                        if option_row(ui, label(related), related == app.autoplay_related).clicked() {
                            app.autoplay_related = related;
                            ui.close();
                        }
                    }
                });
            });
            divider(ui);
        }
        setting_row(ui, tr!("settings-pick-up-queue"), Some(tr!("settings-pick-up-queue-desc")), |ui| {
            toggle(ui, &mut app.pick_up_queue, tr!("settings-pick-up-queue"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-resume-on-open"), Some(tr!("settings-resume-on-open-desc")), |ui| {
            toggle(ui, &mut app.resume_on_open, tr!("settings-resume-on-open"));
        });
        divider(ui);
        let title = tr!("settings-shuffle-mode");
        setting_row(ui, title, Some(tr!("settings-shuffle-mode-desc")), |ui| {
            let btn = dropdown_button(ui, app.shuffle_mode.label(), 160.0, title);
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 160.0);
                for mode in super::ShuffleMode::ALL {
                    if option_row(ui, mode.label(), mode == app.shuffle_mode).clicked() {
                        app.shuffle_mode = mode;
                        app.queue.shuffle_mode = mode;
                        ui.close();
                    }
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-shuffle-unplayed-albums"), Some(tr!("settings-shuffle-unplayed-albums-desc")), |ui| {
            toggle(ui, &mut app.shuffle_unplayed_albums, tr!("settings-shuffle-unplayed-albums"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-smart-shuffle"), Some(tr!("settings-smart-shuffle-desc")), |ui| {
            if toggle(ui, &mut app.smart_shuffle_enabled, tr!("settings-smart-shuffle")).changed() && !app.smart_shuffle_enabled {
                app.smart_shuffle = false;
                app.queue.drop_mixed();
            }
        });
        if app.smart_shuffle_enabled {
            divider(ui);
            setting_row(ui, tr!("settings-smart-shuffle-interval"), Some(tr!("settings-smart-shuffle-interval-desc")), |ui| {
                let mut changed = false;
                ui.spacing_mut().item_spacing.x = 6.0;
                // `setting_row` lays controls out right-to-left, so emit `+`, label, then `−`.
                if ui.add_enabled(app.smart_shuffle_every < 10, egui::Button::new("+").min_size(vec2(28.0, 28.0))).clicked() {
                    app.smart_shuffle_every = (app.smart_shuffle_every + 1).min(10);
                    changed = true;
                }
                let label = tr!("settings-smart-shuffle-interval-songs", count = app.smart_shuffle_every);
                ui.label(egui::RichText::new(label).font(theme::semibold(13.0)).color(theme::text()));
                if ui.add_enabled(app.smart_shuffle_every > 1, egui::Button::new("−").min_size(vec2(28.0, 28.0))).clicked() {
                    app.smart_shuffle_every = app.smart_shuffle_every.saturating_sub(1).max(1);
                    changed = true;
                }
                if changed && app.smart_shuffle && app.queue.shuffled() {
                    app.queue.drop_mixed();
                    app.smart_mix();
                }
            });
        }
        divider(ui);
        setting_row(ui, tr!("settings-keep-screen-on"), Some(tr!("settings-keep-screen-on-desc")), |ui| {
            toggle(ui, &mut app.keep_screen_on, tr!("settings-keep-screen-on"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-double-click-play"), Some(tr!("settings-double-click-play-desc")), |ui| {
            toggle(ui, &mut app.double_click_to_play, tr!("settings-double-click-play"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-queue-up-next"), Some(tr!("settings-queue-up-next-desc")), |ui| {
            toggle(ui, &mut app.queue_up_next, tr!("settings-queue-up-next"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-keep-queued-on-play"), Some(tr!("settings-keep-queued-on-play-desc")), |ui| {
            toggle(ui, &mut app.keep_queued_on_play, tr!("settings-keep-queued-on-play"));
        });
        if cfg!(target_os = "linux") {
            divider(ui);
            setting_row(ui, tr!("settings-hide-disconnected-outputs"), Some(tr!("settings-hide-disconnected-outputs-desc")), |ui| {
                toggle(ui, &mut app.hide_disconnected_outputs, tr!("settings-hide-disconnected-outputs"));
            });
        }
    });
    settings_section(ui, tr!("settings-section-between-songs"), None, None, |ui| {
        // Off (and shown off) while crossfade is on: songs overlap rather than chaining end to end.
        ui.add_enabled_ui(!app.crossfade, |ui| {
            setting_row(ui, tr!("settings-gapless-playback"), Some(tr!("settings-gapless-playback-desc")), |ui| {
                let mut on = !app.crossfade && app.gapless;
                if toggle(ui, &mut on, tr!("settings-gapless-playback")).changed() {
                    app.gapless = on;
                    app.set_gapless();
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-crossfade-songs"), Some(tr!("settings-crossfade-songs-desc")), |ui| {
            if toggle(ui, &mut app.crossfade, tr!("settings-crossfade-songs")).changed() {
                app.set_crossfade();
            }
        });
        if app.crossfade {
            divider(ui);
            setting_row_wide(ui, tr!("settings-crossfade-length"), None, SLIDER_W, |ui| {
                if seconds_slider(ui, &mut app.crossfade_secs, 1..=super::CROSSFADE_MAX, tr!("settings-crossfade-length")).changed() {
                    app.set_crossfade();
                }
            });
            divider(ui);
            let title = tr!("settings-crossfade-style");
            setting_row(ui, title, Some(tr!("settings-crossfade-style-desc")), |ui| {
                let btn = dropdown_button(ui, app.crossfade_style.label(), 160.0, title);
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 160.0);
                    for style in crate::audio::CrossfadeStyle::ALL {
                        if option_row(ui, style.label(), style == app.crossfade_style).clicked() {
                            app.crossfade_style = style;
                            app.audio.set_crossfade_style(style);
                            ui.close();
                        }
                    }
                });
            });
            divider(ui);
            setting_row(ui, tr!("settings-crossfade-when-skipping"), Some(tr!("settings-crossfade-when-skipping-desc")), |ui| {
                toggle(ui, &mut app.crossfade_skips, tr!("settings-crossfade-when-skipping"));
            });
        }
        divider(ui);
        setting_row(ui, tr!("settings-skip-silence"), Some(tr!("settings-skip-silence-desc")), |ui| {
            if toggle(ui, &mut app.skip_silence, tr!("settings-skip-silence")).changed() {
                app.audio.set_skip_silence(app.skip_silence);
            }
        });
    });
}

/// A change to the list of the user's own audio sources, made on one of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceChange {
    Switch(usize, bool),
    Swap(usize, usize),
    Remove(usize),
}

impl SourceChange {
    fn apply(self, list: &mut Vec<crate::sources::UserSource>) {
        match self {
            Self::Switch(i, on) => list[i].enabled = on,
            Self::Swap(a, b) => list.swap(a, b),
            Self::Remove(i) => drop(list.remove(i)),
        }
    }
}

/// Why an address can't be a source, in the app's language.
fn source_error(e: crate::sources::AddError) -> &'static str {
    use crate::sources::AddError::*;
    match e {
        BadAddress => tr!("settings-source-bad-address"),
        Insecure => tr!("settings-source-insecure"),
        Unreachable => tr!("settings-source-unreachable"),
        NotAddOn => tr!("settings-source-not-a-source"),
        NoSearch => tr!("settings-source-no-search"),
        Declined => tr!("settings-source-declined"),
    }
}

/// The user's sources, a row each in the order they're asked: its name and the host
/// it's on (never the rest of its address, which can hold a token), with its switch and
/// the buttons that move, remove and test it, and under it what `test` found, if that's
/// the one tested. The change asked for, and which one is to be tested.
fn source_rows(ui: &mut Ui, list: &[crate::sources::UserSource], test: &super::SourceTest) -> (Option<SourceChange>, Option<usize>) {
    let (mut change, mut try_out) = (None, None);
    let testing = matches!(test, Some((_, None)));
    for (i, s) in list.iter().enumerate() {
        let row = setting_row_response(ui, &s.name, Some(&s.host()), &[], 320.0, |ui| {
            let mut on = s.enabled;
            if toggle(ui, &mut on, &s.name).changed() {
                change = Some(SourceChange::Switch(i, on));
            }
            if pill(ui, tr!("ui-remove"), None, false).clicked() {
                change = Some(SourceChange::Remove(i));
            }
            // One at a time.
            if ui.add_enabled_ui(!testing, |ui| pill(ui, tr!("settings-test"), None, false)).inner.clicked() {
                try_out = Some(i);
            }
            if ui.add_enabled(i + 1 < list.len(), egui::Button::new("↓").min_size(vec2(28.0, 24.0))).on_hover_text(tr!("settings-lower")).clicked() {
                change = Some(SourceChange::Swap(i, i + 1));
            }
            if ui.add_enabled(i > 0, egui::Button::new("↑").min_size(vec2(28.0, 24.0))).on_hover_text(tr!("settings-higher")).clicked() {
                change = Some(SourceChange::Swap(i, i - 1));
            }
        });
        if let (Some(_), Some((_, found))) = (row, test.as_ref().filter(|(url, _)| *url == s.url)) {
            let (text, color) = match found {
                None => (tr!("settings-checking"), theme::text_dim()),
                Some(Ok(())) => (tr!("settings-source-answered"), theme::text_dim()),
                Some(Err(e)) => (source_error(*e), theme::RED),
            };
            widgets::note(ui, text, theme::regular(12.5), color);
            ui.add_space(12.0);
        }
        divider(ui);
    }
    (change, try_out)
}

/// Let go of what a test of a source found once that source is gone from the list.
fn forget_gone(test: &mut super::SourceTest, list: &[crate::sources::UserSource]) {
    test.take_if(|(url, found)| found.is_some() && !list.iter().any(|s| s.url == *url));
}

/// Save the user's sources as changed, and say so if they couldn't be. The playing song
/// goes on as it is; the next one, fetched ahead by the old list, is fetched again.
pub(super) fn save_sources(app: &mut App, list: &[crate::sources::UserSource]) -> bool {
    match crate::sources::save(app.backend.data_dir(), list) {
        Ok(()) => {
            app.clear_staged();
            app.backend.sources_changed();
            app.prefetch_next();
            true
        }
        Err(e) => {
            app.source_note = Some((false, tr!("settings-source-save-failed", error = format!("{e:#}"))));
            false
        }
    }
}

/// Whether an address that checked out is asked about before it's kept: every one is,
/// the first and each after it, unless it's in the list already (which is said instead).
fn asks_before_adding(list: &[crate::sources::UserSource], source: &crate::sources::UserSource) -> bool {
    !list.iter().any(|s| s.url == source.url)
}

/// Add a source whose address checked out (`sources::check`) to the end of the list,
/// unless it's there already.
pub(super) fn add_source(app: &mut App, source: crate::sources::UserSource) {
    let mut list = crate::sources::current().to_vec();
    if list.iter().any(|s| s.url == source.url) {
        app.source_note = Some((false, tr!("settings-source-already-added").to_owned()));
        return;
    }
    let added = tr!("settings-source-added", name = source.name.as_str(), host = source.host());
    list.push(source);
    if save_sources(app, &list) {
        app.source_url.clear();
        app.source_note = Some((true, added));
    }
}

/// Settings › Playback › Sources: audio sources of the user's own, asked for a song
/// before YouTube Music is. The app comes with none.
fn settings_sources(app: &mut App, ui: &mut Ui) {
    // An address whose check came back: each source is asked about before it's kept.
    // Not while another dialog is open, which the question would take the place of; it
    // waits for that one to close.
    let checked = if app.dialog.is_some() { None } else { app.source_check.lock().unwrap().take_if(|c| c.is_some()).flatten() };
    match checked {
        Some(Ok(source)) if asks_before_adding(&crate::sources::current(), &source) => app.dialog = Some(super::Dialog::ConfirmSource(source)),
        // In the list already, which it says.
        Some(Ok(source)) => add_source(app, source),
        Some(Err(e)) => app.source_note = Some((false, source_error(e).to_owned())),
        None => {}
    }
    let list = crate::sources::current();
    let test = {
        let mut test = app.source_test.lock().unwrap();
        forget_gone(&mut test, &list);
        test.clone()
    };
    let (mut change, mut try_out, mut add) = (None, None, false);
    settings_section(ui, tr!("settings-sources"), None, None, |ui| {
        let note = if list.is_empty() { tr!("settings-sources-empty") } else { tr!("settings-sources-note") };
        if filter_show(ui, note) {
            ui.add_space(12.0);
            widgets::note(ui, note, theme::regular(12.5), theme::text_dim());
            ui.add_space(12.0);
            divider(ui);
        }
        (change, try_out) = source_rows(ui, &list, &test);
        if !list.is_empty() {
            setting_row(ui, tr!("settings-sources-downloads"), Some(tr!("settings-sources-downloads-desc")), |ui| {
                let mut on = crate::sources::downloads();
                if toggle(ui, &mut on, tr!("settings-sources-downloads")).changed() {
                    crate::sources::set_downloads(on);
                }
            });
            divider(ui);
        }
        // Shown with the rest in a search for it.
        if !filter_hit(&format!("{} {note}", tr!("settings-source-address"))) {
            return;
        }
        ui.add_space(12.0);
        let checking = matches!(*app.source_check.lock().unwrap(), Some(None));
        // Not before the saved list is read: there'd be nothing to add it to.
        let ready = !checking && crate::sources::loaded() && !app.source_url.trim().is_empty();
        let field = super::text_field(ui, tr!("settings-source-address"), &mut app.source_url, false, "https://");
        add = ready && field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if checking {
                widgets::loader(ui);
                ui.add_space(8.0);
                widgets::note(ui, tr!("settings-checking"), theme::regular(12.5), theme::text_dim());
            } else {
                add |= pill(ui, tr!("settings-source-add"), None, ready).clicked() && ready;
                ui.add_space(8.0);
                let note = if cfg!(windows) { tr!("settings-source-kept-note") } else { tr!("settings-source-kept-note-system") };
                widgets::note(ui, note, theme::regular(12.5), theme::text_dim());
            }
        });
        if let Some((ok, text)) = &app.source_note {
            ui.add_space(8.0);
            ui.label(RichText::new(text).font(theme::regular(12.5)).color(if *ok { theme::text_dim() } else { theme::RED }));
        }
        ui.add_space(12.0);
    });
    if let Some(change) = change {
        let mut changed = list.to_vec();
        change.apply(&mut changed);
        if save_sources(app, &changed) {
            app.source_note = None;
            // (One that's still running goes on, and is said when it's done.)
            app.source_test.lock().unwrap().take_if(|(_, found)| found.is_some());
        }
    }
    if let Some(s) = try_out.and_then(|i| list.get(i)) {
        // Off this thread, as the check of one being added is.
        let (slot, b, url) = (app.source_test.clone(), app.backend.clone(), s.url.clone());
        *slot.lock().unwrap() = Some((url.clone(), None));
        app.backend.spawn(async move {
            let found = crate::sources::test(&url).await;
            *slot.lock().unwrap() = Some((url, Some(found)));
            b.wake();
        });
    }
    if add {
        // Asked off this thread: the page stays as it is until the answer comes.
        let (slot, b, pasted) = (app.source_check.clone(), app.backend.clone(), app.source_url.trim().to_owned());
        app.source_note = None;
        *slot.lock().unwrap() = Some(None);
        app.backend.spawn(async move {
            let checked = crate::sources::check(&pasted).await;
            *slot.lock().unwrap() = Some(Some(checked));
            b.wake();
        });
    }
}

/// Settings › Content & ratings: what's shown, and what a like or dislike does.
fn settings_content(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-content"), None, None, |ui| {
        setting_row(ui, tr!("settings-hide-explicit-songs"), Some(tr!("settings-hide-explicit-songs-desc")), |ui| {
            if toggle(ui, &mut app.hide_explicit, tr!("settings-hide-explicit-songs")).changed() {
                app.set_hide_explicit();
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-show-podcasts"), Some(tr!("settings-show-podcasts-desc")), |ui| {
            if toggle(ui, &mut app.show_podcasts, tr!("settings-show-podcasts")).changed() {
                app.set_show_podcasts();
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-personal-search"), Some(tr!("settings-personal-search-desc")), |ui| {
            if toggle(ui, &mut app.personal_search, tr!("settings-personal-search")).changed() {
                app.set_personal_search();
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-playlist-suggestions"), Some(tr!("settings-playlist-suggestions-desc")), |ui| {
            toggle(ui, &mut app.playlist_suggestions, tr!("settings-playlist-suggestions"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-show-comments"), Some(tr!("settings-show-comments-desc")), |ui| {
            if toggle(ui, &mut app.show_comments, tr!("settings-show-comments")).changed() && !app.show_comments && app.np_tab == super::NpTab::Comments {
                app.np_tab = super::NpTab::Art;
            }
        });
        divider(ui);
        // Only with hiding on: it's off (and shown off) until then.
        ui.add_enabled_ui(app.hide_explicit, |ui| {
            setting_row(ui, tr!("settings-use-youtubes-restricted-mode"), Some(tr!("settings-use-youtubes-restricted-mode-desc")), |ui| {
                let mut on = app.hide_explicit && app.restricted_mode;
                if toggle(ui, &mut on, tr!("settings-use-youtubes-restricted-mode")).changed() {
                    app.restricted_mode = on;
                    app.set_hide_explicit();
                }
            });
        });
    });
    settings_hidden(app, ui);
    settings_section(ui, tr!("settings-song-ratings"), None, None, |ui| {
        let ratings = &mut app.rating_settings;
        for (i, (title, description, value)) in [
            (tr!("settings-ratings-player-button"), tr!("settings-ratings-player-button-desc"), &mut ratings.player_button),
            (tr!("settings-ratings-list-icons"), tr!("settings-ratings-list-icons-desc"), &mut ratings.list_icons),
            (tr!("settings-ratings-dim-disliked"), tr!("settings-ratings-dim-disliked-desc"), &mut ratings.dim_disliked),
            (tr!("settings-ratings-skip-disliked"), tr!("settings-ratings-skip-disliked-desc"), &mut ratings.skip_disliked),
            (tr!("settings-ratings-dislike-notices"), tr!("settings-ratings-dislike-notices-desc"), &mut ratings.dislike_notices),
            (tr!("settings-ratings-unlike-notices"), tr!("settings-ratings-unlike-notices-desc"), &mut ratings.unlike_notices),
            (tr!("settings-ratings-safe-likes"), tr!("settings-ratings-safe-likes-desc"), &mut ratings.confirm_unlike),
        ].into_iter().enumerate() {
            if i != 0 {
                divider(ui);
            }
            setting_row(ui, title, Some(description), |ui| {
                toggle(ui, value, title);
            });
        }
        divider(ui);
        setting_row(ui, tr!("settings-ratings-hold-to-remove"), None, |ui| {
            ui.add_enabled_ui(ratings.confirm_unlike, |ui| {
                use super::ratings::{DEFAULT_UNLIKE_MS, MAX_UNLIKE_MS, MIN_UNLIKE_MS};
                let font = egui::TextStyle::Body.resolve(ui.style());
                let width = ui.painter().layout_no_wrap("8888 ms".to_owned(), font, theme::text()).size().x;
                ui.add_sized(vec2(width, 26.0), egui::Label::new(format!("{:.0} ms", ratings.unlike_hold_ms)).halign(egui::Align::RIGHT));
                slider_track(ui, &mut ratings.unlike_hold_ms, (MIN_UNLIKE_MS, MAX_UNLIKE_MS, 50.0), Some(DEFAULT_UNLIKE_MS), 112.0, tr!("settings-ratings-hold-to-remove"));
            });
        });
    });
}

/// Settings › Sound.
fn settings_sound(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-sound"), None, None, |ui| {
        let desc = normalization_desc(app);
        setting_row(ui, tr!("settings-volume-normalization"), Some(&desc), |ui| {
            use crate::audio::Normalize;
            let btn = dropdown_button(ui, app.normalize.label(), 120.0, tr!("settings-volume-normalization"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 120.0);
                for level in Normalize::ALL {
                    if option_row(ui, level.label(), level == app.normalize).clicked() {
                        app.normalize = level;
                        app.audio.set_normalize(level);
                        ui.close();
                    }
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-logarithmic-volume"), Some(tr!("settings-logarithmic-volume-desc")), |ui| {
            if toggle(ui, &mut app.log_volume, tr!("settings-logarithmic-volume")).changed() {
                app.audio.set_log_volume(app.log_volume);
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-volume-step"), Some(tr!("settings-volume-step-desc")), |ui| {
            let pct = |s: u32| format!("{s}%");
            let btn = dropdown_button(ui, &pct(app.volume_step), 120.0, tr!("settings-volume-step"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 120.0);
                for step in super::volume_wheel::STEPS {
                    if option_row(ui, &pct(step), step == app.volume_step).clicked() {
                        app.volume_step = step;
                        ui.close();
                    }
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-fade-when-pausing"), Some(tr!("settings-fade-when-pausing-desc")), |ui| {
            if toggle(ui, &mut app.pause_fade, tr!("settings-fade-when-pausing")).changed() {
                app.audio.set_pause_fade(app.pause_fade);
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-high-quality-audio"), Some(tr!("settings-high-quality-audio-desc")), |ui| {
            if toggle(ui, &mut app.high_quality, tr!("settings-high-quality-audio")).changed() {
                app.backend.set_high_quality(app.high_quality);
            }
        });
        divider(ui);
        stereo_settings(app, ui);
        divider(ui);
        let desc = if cfg!(windows) { tr!("settings-output-device-desc") } else { tr!("settings-output-device-desc-system") };
        setting_row(ui, tr!("settings-output-device"), Some(desc), |ui| {
            play_on_picker(app, ui);
        });
        divider(ui);
        setting_row(ui, tr!("settings-pinned-devices"), Some(tr!("settings-pinned-devices-desc")), |ui| {
            pinned_device_picker(app, ui, Slot::A);
            ui.add_space(8.0);
            pinned_device_picker(app, ui, Slot::B);
        });
        divider(ui);
        let label = tr!("settings-local-network");
        setting_row(ui, label, Some(tr!("settings-local-network-desc")), |ui| {
            if toggle(ui, &mut app.local_network, label).changed() {
                app.set_local_network();
            }
        });
    });
}

/// Settings › Music videos.
fn settings_videos(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-music-videos"), None, None, |ui| {
        setting_row(ui, tr!("settings-songs-not-videos"), Some(tr!("settings-songs-not-videos-desc")), |ui| {
            toggle(ui, &mut app.play_songs, tr!("settings-songs-not-videos"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-show-music-videos"), Some(tr!("settings-show-music-videos-desc")), |ui| {
            let mut on = app.show_video;
            if toggle(ui, &mut on, tr!("settings-show-music-videos")).changed() {
                app.actions.push(Action::ToggleVideo);
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-video-quality"), Some(tr!("settings-video-quality-desc")), |ui| {
            let label = |h: u32| format!("{h}p");
            let btn = dropdown_button(ui, &label(app.video_quality), 120.0, tr!("settings-video-quality"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 120.0);
                for h in super::VIDEO_QUALITIES {
                    if option_row(ui, &label(h), h == app.video_quality).clicked() {
                        super::nowplaying::set_video_quality(app, h);
                        ui.close();
                    }
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-ambient-light"), Some(tr!("settings-ambient-light-desc")), |ui| {
            toggle(ui, &mut app.ambient_light, tr!("settings-ambient-light"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-animated-covers"), Some(tr!("settings-animated-covers-desc")), |ui| {
            toggle(ui, &mut app.animated_covers, tr!("settings-animated-covers"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-hide-videos-in-search"), Some(tr!("settings-hide-videos-in-search-desc")), |ui| {
            toggle(ui, &mut app.hide_search_videos, tr!("settings-hide-videos-in-search"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-home-music-videos"), Some(tr!("settings-home-music-videos-desc")), |ui| {
            if toggle(ui, &mut app.home_videos, tr!("settings-home-music-videos")).changed() {
                app.set_home_videos();
            }
        });
        divider(ui);
        ui.add_enabled_ui(app.home_videos, |ui| {
            setting_row(ui, tr!("settings-widescreen-home-videos"), Some(tr!("settings-widescreen-home-videos-desc")), |ui| {
                let mut on = app.home_videos && app.home_video_widescreen;
                if toggle(ui, &mut on, tr!("settings-widescreen-home-videos")).changed() {
                    app.home_video_widescreen = on;
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-skip-non-music-parts"), Some(tr!("settings-skip-non-music-parts-desc")), |ui| {
            if toggle(ui, &mut app.sponsorblock, tr!("settings-skip-non-music-parts")).changed() {
                app.request_segments();
            }
        });
    });
}

/// Settings › Downloads.
fn settings_downloads(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-downloads"), None, Some(tr!("settings-downloads-note")), |ui| {
        let folder = crate::downloads::folder().display().to_string();
        setting_row_buttons(ui, tr!("settings-download-folder"), Some(&folder), &[tr!("settings-change"), tr!("settings-open")], |ui| {
            if pill(ui, tr!("settings-change"), None, false).clicked() {
                crate::downloads::pick_folder(ui.ctx());
            }
            ui.add_space(6.0);
            if pill(ui, tr!("settings-open"), Some(icon::FOLDER_OPEN), false).clicked() {
                crate::downloads::open_folder();
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-download-liked"), Some(tr!("settings-download-liked-desc")), |ui| {
            let mut on = app.download_liked;
            if toggle(ui, &mut on, tr!("settings-download-liked")).changed() {
                app.keep_downloaded(super::lists::LIKED_MUSIC, on);
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-keep-downloaded-playlists"), Some(tr!("settings-keep-downloaded-playlists-desc")), |ui| {
            toggle(ui, &mut app.keep_downloaded_playlists, tr!("settings-keep-downloaded-playlists"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-kept-cleanup"), Some(tr!("settings-kept-cleanup-desc")), |ui| {
            let mut on = crate::downloads::cleanup();
            // Changed while the downloads move, it would wait for that, and the window with it.
            if ui.add_enabled_ui(!app.move_downloads.moving(), |ui| toggle(ui, &mut on, tr!("settings-kept-cleanup"))).inner.changed() {
                crate::downloads::set_cleanup(on);
                // Off: what kept playlists downloaded is the listener's from now on.
                app.relist_kept();
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-folder-per-list"), Some(tr!("settings-folder-per-list-desc")), |ui| {
            let mut on = crate::downloads::per_list();
            if toggle(ui, &mut on, tr!("settings-folder-per-list")).changed() {
                crate::downloads::set_per_list(on);
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-folder-per-artist"), Some(tr!("settings-folder-per-artist-desc")), |ui| {
            // Only albums in a folder of their own have one to put in an artist's.
            ui.add_enabled_ui(crate::downloads::per_list(), |ui| {
                let mut on = crate::downloads::per_artist();
                if toggle(ui, &mut on, tr!("settings-folder-per-artist")).changed() {
                    crate::downloads::set_per_artist(on);
                }
            });
        });
        divider(ui);
        use crate::downloads::FileLyrics;
        let label = |m: FileLyrics| match m {
            FileLyrics::Synced => tr!("settings-file-lyrics-synced"),
            FileLyrics::Plain => tr!("settings-file-lyrics-plain"),
            FileLyrics::Off => tr!("settings-file-lyrics-off"),
        };
        let mut pick = None;
        setting_row(ui, tr!("settings-file-lyrics"), Some(tr!("settings-file-lyrics-desc")), |ui| {
            let now = crate::downloads::file_lyrics();
            let btn = dropdown_button(ui, label(now), 160.0, tr!("settings-file-lyrics"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 160.0);
                for m in FileLyrics::ALL {
                    if option_row(ui, label(m), m == now).clicked() {
                        pick = Some(m);
                        ui.close();
                    }
                }
            });
        });
        if let Some(m) = pick {
            crate::downloads::set_file_lyrics(m);
        }
        divider(ui);
        use crate::downloads::FileFormat;
        let label = |f: FileFormat| match f {
            FileFormat::Aac => tr!("settings-file-format-aac"),
            FileFormat::Opus => tr!("settings-file-format-opus"),
            FileFormat::Mp3 => tr!("settings-file-format-mp3"),
        };
        let now = crate::downloads::format();
        // MP3 isn't YouTube's own: what that costs is said once it's picked.
        let desc = if now == FileFormat::Mp3 { tr!("settings-file-format-mp3-desc") } else { tr!("settings-file-format-desc") };
        setting_row(ui, tr!("settings-file-format"), Some(desc), |ui| {
            let btn = dropdown_button(ui, label(now), 160.0, tr!("settings-file-format"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 160.0);
                for f in FileFormat::ALL {
                    if option_row(ui, label(f), f == now).clicked() {
                        crate::downloads::set_format(f);
                        ui.close();
                    }
                }
            });
        });
        if now == FileFormat::Opus {
            divider(ui);
            let label = |only: bool| if only { tr!("settings-no-opus-skip") } else { tr!("settings-no-opus-aac") };
            let only = crate::downloads::opus_only();
            setting_row(ui, tr!("settings-no-opus"), Some(tr!("settings-no-opus-desc")), |ui| {
                let btn = dropdown_button(ui, label(only), 160.0, tr!("settings-no-opus"));
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 160.0);
                    for o in [false, true] {
                        if option_row(ui, label(o), o == only).clicked() {
                            crate::downloads::set_opus_only(o);
                            ui.close();
                        }
                    }
                });
            });
            divider(ui);
            let mut as_ogg = crate::downloads::opus_as_ogg();
            let prompt_id = egui::Id::unique("opus-to-ogg-prompt");
            setting_row(ui, tr!("settings-opus-as-ogg"), Some(tr!("settings-opus-as-ogg-desc")), |ui| {
                if toggle(ui, &mut as_ogg, tr!("settings-opus-as-ogg")).changed() {
                    crate::downloads::set_opus_as_ogg(as_ogg);
                    let count = if as_ogg { crate::downloads::count_opus_ext("opus") } else { 0 };
                    ui.data_mut(|d| d.insert_temp(prompt_id, count));
                }
            });
            let count = if as_ogg { ui.data(|d| d.get_temp::<usize>(prompt_id)).unwrap_or(0) } else { 0 };
            if count > 0 {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    ui.label(
                        egui::RichText::new(tr!("settings-opus-as-ogg-prompt", count = count))
                            .font(theme::regular(12.5))
                            .color(theme::text_dim()),
                    );
                    if pill(ui, tr!("settings-opus-as-ogg-rename"), None, true).clicked() {
                        let renamed = crate::downloads::rename_opus_ext("opus", "ogg");
                        ui.data_mut(|d| d.insert_temp(prompt_id, 0usize));
                        app.toast(tr!("settings-opus-as-ogg-renamed", count = renamed));
                    }
                    if pill(ui, tr!("settings-opus-as-ogg-keep"), None, false).clicked() {
                        ui.data_mut(|d| d.insert_temp(prompt_id, 0usize));
                    }
                });
                ui.add_space(4.0);
            }
        }
    });
}

/// Settings › Storage: how much room the cache takes, and clearing it.
fn settings_storage(app: &mut App, ui: &mut Ui) {
    if let Some(freed) = app.storage.take_freed() {
        app.toast(tr!("settings-cache-cleared", size = crate::cache::size_text(freed)));
    }
    let data_dir = app.backend.data_dir().to_path_buf();
    let cache_dir = crate::audio_cache::dir(&data_dir);
    let cache_dir_custom = crate::audio_cache::custom(&data_dir);
    let dir_changed = ui.data_mut(|d| {
        let id = egui::Id::unique("settings-storage-cache-dir");
        let changed = d.get_temp::<std::path::PathBuf>(id).as_ref() != Some(&cache_dir);
        if changed {
            d.insert_temp(id, cache_dir.clone());
        }
        changed
    });
    if dir_changed {
        app.storage.remeasure();
    }
    let now = ui.input(|i| i.time);
    let size = app.storage.size(ui.ctx(), app.backend.data_dir(), now);
    let clearing = app.storage.clearing();
    settings_section(ui, tr!("settings-storage"), None, None, |ui| {
        let desc = match size {
            _ if clearing => tr!("settings-clearing").to_owned(),
            Some(n) => crate::cache::size_text(n),
            None => tr!("settings-measuring").to_owned(),
        };
        setting_row_buttons(ui, tr!("settings-cache"), Some(&desc), &[tr!("settings-clear-cache")], |ui| {
            if pill(ui, tr!("settings-clear-cache"), None, false).clicked() && !clearing {
                app.dialog = Some(super::Dialog::ConfirmClearCache);
            }
        });
        divider(ui);
        let label = tr!("settings-audio-cache");
        setting_row(ui, label, Some(tr!("settings-audio-cache-desc")), |ui| {
            if toggle(ui, &mut app.audio_cache, label).changed() {
                app.apply_audio_cache();
            }
        });
        divider(ui);
        let gb = |g: u32| tr!("settings-size-gb", size = g.to_string());
        let used = match app.storage.audio_size() {
            _ if clearing => tr!("settings-clearing").to_owned(),
            Some(n) => tr!("settings-audio-cache-used", used = crate::cache::size_text(n), limit = gb(app.audio_cache_gb)),
            None => tr!("settings-measuring").to_owned(),
        };
        ui.add_enabled_ui(app.audio_cache, |ui| {
            setting_row(ui, tr!("settings-audio-cache-limit"), Some(&used), |ui| {
                let btn = dropdown_button(ui, &gb(app.audio_cache_gb), 120.0, tr!("settings-audio-cache-limit"));
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 120.0);
                    for g in crate::audio_cache::CAPS_GB {
                        if option_row(ui, &gb(g), g == app.audio_cache_gb).clicked() {
                            app.audio_cache_gb = g;
                            app.apply_audio_cache();
                            ui.close();
                        }
                    }
                });
            });
        });
        divider(ui);
        let folder = cache_dir.display().to_string();
        let cap = app.audio_cache.then(|| crate::audio_cache::cap_bytes(app.audio_cache_gb));
        let change = tr!("settings-change");
        let open = tr!("settings-open");
        let reset = tr!("settings-audio-cache-folder-reset");
        let buttons: Vec<&str> = [Some(change), Some(open), cache_dir_custom.then_some(reset)].into_iter().flatten().collect();
        let row = setting_row_response(ui, tr!("settings-audio-cache-folder"), Some(&folder), &buttons, 290.0, |ui| {
            if pill(ui, change, None, false).clicked() {
                crate::audio_cache::pick_folder(ui.ctx(), &data_dir, cap);
            }
            ui.add_space(6.0);
            if pill(ui, open, Some(icon::FOLDER_OPEN), false).clicked() {
                crate::audio_cache::open_folder(&data_dir);
            }
            if cache_dir_custom {
                ui.add_space(6.0);
                if pill(ui, reset, None, false).clicked() {
                    crate::audio_cache::reset_folder(ui.ctx(), &data_dir, cap);
                }
            }
        });
        if let Some(row) = row {
            row.on_hover_text(tr!("settings-audio-cache-folder-desc"));
        }
        super::sing::storage_row(app, ui);
        divider(ui);
        let label = tr!("settings-history");
        setting_row(ui, label, Some(tr!("settings-history-desc")), |ui| {
            if toggle(ui, &mut app.listening_on, label).changed() {
                app.listening.set_on(app.listening_on && crate::backend::reports_plays());
            }
        });
        divider(ui);
        setting_row_buttons(ui, tr!("settings-history-data"), None, &[tr!("settings-clear-history"), tr!("settings-export-history")], |ui| {
            if pill(ui, tr!("settings-clear-history"), None, false).clicked() {
                app.dialog = Some(super::Dialog::ConfirmClearHistory);
            }
            if pill(ui, tr!("settings-export-history"), None, false).clicked() {
                // On its own thread, so the window can make way for the picker.
                let export = app.listening.exporter();
                std::thread::spawn(move || {
                    let path = super::picking(|| {
                        rfd::FileDialog::new().set_title(tr!("settings-export-history")).add_filter("JSON Lines", &["jsonl"]).set_file_name("listening history.jsonl").save_file()
                    });
                    if let Some(path) = path {
                        export(path);
                    }
                });
            }
        });
    });
}

/// Settings › Lyrics: the better-lyrics extension's options.
fn settings_lyrics(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-lyrics"), None, None, |ui| {
        // Another theme's lyrics (Spicy's, Apple Music's, …) under this theme's pages.
        setting_row(ui, tr!("settings-lyrics-look"), Some(tr!("settings-lyrics-look-desc")), |ui| {
            let theme_default = tr!("settings-theme-default");
            let now = app.lyric_prefs.look_here().map_or(theme_default, |p| p.name.as_str());
            let btn = dropdown_button(ui, now, 210.0, tr!("settings-lyrics-look"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 260.0);
                dropdown_list(ui, 320.0, |ui| {
                    let looks = std::iter::once(None).chain(crate::preset::all().iter().chain(crate::preset::installed()).map(Some));
                    for p in looks {
                        let id = p.map(|p| p.id.clone());
                        let checked = id == app.lyric_prefs.look;
                        let row = option_row(ui, p.map_or(theme_default, |p| p.name.as_str()), checked);
                        if checked && btn.clicked() {
                            row.scroll_to_me(Some(egui::Align::Center));
                        }
                        if row.clicked() {
                            app.lyric_prefs.look = id;
                            ui.close();
                        }
                    }
                });
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-text-size"), Some(tr!("settings-text-size-desc")), |ui| {
            percent_stepper(ui, &mut app.lyric_prefs.text_scale, super::lyric_prefs::TEXT_SCALE, tr!("settings-larger"), tr!("settings-smaller"));
        });
        divider(ui);
        use crate::preset::Weight;
        let weight_name = |w: Option<Weight>| match w {
            None => tr!("settings-theme-default"),
            Some(Weight::Light) => tr!("settings-weight-light"),
            Some(Weight::Regular) => tr!("settings-weight-regular"),
            Some(Weight::Medium) => tr!("settings-weight-medium"),
            Some(Weight::Semibold) => tr!("settings-weight-semibold"),
            Some(Weight::Bold) => tr!("settings-weight-bold"),
            Some(Weight::ExtraBold) => tr!("settings-weight-extra-bold"),
        };
        setting_row(ui, tr!("settings-line-weight"), Some(tr!("settings-line-weight-desc")), |ui| {
            let now = app.lyric_prefs.weight;
            let btn = dropdown_button(ui, weight_name(now), 160.0, tr!("settings-line-weight"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 160.0);
                for w in std::iter::once(None).chain(Weight::ALL.map(Some)) {
                    if option_row(ui, weight_name(w), w == now).clicked() {
                        app.lyric_prefs.weight = w;
                        ui.close();
                    }
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-lyrics-font"), Some(tr!("settings-lyrics-font-desc")), |ui| {
            if let Some(name) = font_picker(ui, &theme::lyric_font_choice(), tr!("settings-lyrics-font"), tr!("settings-lyrics-font-app"), false) {
                theme::set_lyric_font_choice(&name);
                // Applied again next frame, which loads an installed font.
                app.chrome_applied = Some(String::new());
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-quick-line-changes"), Some(tr!("settings-quick-line-changes-desc")), |ui| {
            toggle(ui, &mut app.quick_lyric_scroll, tr!("settings-quick-line-changes"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-lyrics-full-frame-rate"), Some(tr!("settings-lyrics-full-frame-rate-desc")), |ui| {
            toggle(ui, &mut app.lyrics_full_rate, tr!("settings-lyrics-full-frame-rate"));
        });
    });
    settings_section(ui, tr!("settings-section-translation"), None, None, |ui| {
        setting_row(ui, tr!("settings-romanization"), Some(tr!("settings-romanization-desc")), |ui| {
            toggle(ui, &mut app.show_roman, tr!("settings-romanization"));
        });
        if app.show_roman {
            divider(ui);
            setting_row(ui, tr!("settings-roman-only"), Some(tr!("settings-roman-only-desc")), |ui| {
                toggle(ui, &mut app.roman_only, tr!("settings-roman-only"));
            });
            divider(ui);
            let label = tr!("settings-skip-romanization");
            setting_row(ui, label, Some(tr!("settings-skip-romanization-desc")), |ui| {
                language_exceptions(ui, label, &mut app.lyric_prefs.skip_romanization);
            });
        }
        divider(ui);
        setting_row(ui, tr!("settings-translation"), Some(tr!("settings-translation-desc")), |ui| {
            toggle(ui, &mut app.show_trans, tr!("settings-translation"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-translate-into"), None, |ui| {
            let current = crate::i18n::lyrics_name(&app.lyric_prefs.target);
            if let Some(Some(code)) = language_picker(ui, &current, tr!("settings-translate-into"), Some(&app.lyric_prefs.target), None, false, |lang| lang.lyrics) {
                app.lyric_prefs.target = code.to_owned();
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-translate-fallback"), Some(tr!("settings-translate-fallback-desc")), |ui| {
            let none = tr!("settings-translate-fallback-none");
            let current = app.lyric_prefs.fallback_target.as_deref().map_or(none.into(), crate::i18n::lyrics_name);
            if let Some(pick) = language_picker(ui, &current, tr!("settings-translate-fallback"), app.lyric_prefs.fallback_target.as_deref(), Some(none), false, |lang| lang.lyrics) {
                app.lyric_prefs.fallback_target = pick.map(str::to_owned);
            }
        });
        divider(ui);
        let label = tr!("settings-skip-translation");
        setting_row(ui, label, Some(tr!("settings-skip-translation-desc")), |ui| {
            language_exceptions(ui, label, &mut app.lyric_prefs.skip_translation);
        });
        divider(ui);
        setting_row(ui, tr!("settings-translation-size"), Some(tr!("settings-translation-size-desc")), |ui| {
            percent_stepper(ui, &mut app.lyric_prefs.deco_scale, super::lyric_prefs::DECO_SCALE, tr!("settings-larger"), tr!("settings-smaller"));
        });
    });
    settings_section(ui, tr!("settings-lyrics-timing"), None, None, |ui| {
        // Offsets: seconds taken off the lyrics clock, as the extension's dock sets them.
        for (i, (title, desc, which)) in [
            (tr!("settings-timing-offset"), tr!("settings-timing-offset-desc"), 0),
            (tr!("settings-word-synced-trim"), tr!("settings-word-synced-trim-desc"), 1),
            (tr!("settings-line-synced-trim"), tr!("settings-line-synced-trim-desc"), 2),
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                divider(ui);
            }
            setting_row(ui, title, Some(desc), |ui| {
                let v = match which {
                    0 => &mut app.lyric_prefs.global_offset,
                    1 => &mut app.lyric_prefs.word_trim,
                    _ => &mut app.lyric_prefs.line_trim,
                };
                if ui.add(egui::Button::new("+").min_size(vec2(28.0, 26.0))).on_hover_text(tr!("settings-later")).clicked() {
                    *v = ((*v + 0.1) * 10.0).round() / 10.0;
                }
                ui.label(egui::RichText::new(format!("{:+.1} s", *v).replace("+0.0", "0.0")).font(theme::semibold(13.0)));
                if ui.add(egui::Button::new("−").min_size(vec2(28.0, 26.0))).on_hover_text(tr!("settings-earlier")).clicked() {
                    *v = ((*v - 0.1) * 10.0).round() / 10.0;
                }
            });
        }
    });
    settings_section(ui, tr!("settings-lyrics-sources"), None, None, |ui| {
        // Source order: the first enabled source with lyrics for a song is shown; the
        // lyrics toolbar can pick another for that song.
        let names = app.lyric_prefs.order.iter().map(|(p, _)| p.name()).collect::<Vec<_>>().join(" ");
        if !filter_show(ui, &format!("{} {names}", tr!("settings-lyrics-sources-note"))) {
            return;
        }
        ui.add_space(12.0);
        widgets::note(ui, tr!("settings-lyrics-sources-note"), theme::regular(12.5), theme::text_dim());
        if crate::lyrics::proxy_unavailable() {
            ui.add_space(4.0);
            widgets::note(ui, tr!("settings-lyrics-sources-no-key"), theme::regular(12.5), theme::text_dim());
        }
        ui.add_space(8.0);
        let n = app.lyric_prefs.order.len();
        let mut swap: Option<(usize, usize)> = None;
        let mut changed = false;
        let mut netease_enabled = false;
        for (i, entry) in app.lyric_prefs.order.iter_mut().enumerate() {
            let (p, on) = *entry;
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let mut enabled = on;
            let toggle = toggle(&mut row, &mut enabled, p.name());
            let toggle = if p.is_netease() {
                toggle.on_hover_text(tr!("settings-netease-source-desc"))
            } else {
                toggle
            };
            if toggle.changed() {
                entry.1 = enabled;
                changed = true;
                netease_enabled |= p.is_netease() && enabled;
            }
            row.add_space(10.0);
            let kind = super::nowplaying::sync_label(p.sync());
            row.label(egui::RichText::new(p.name()).font(theme::semibold(13.5)).color(if on { theme::text() } else { theme::text_dim() }));
            row.label(egui::RichText::new(kind).font(theme::regular(12.0)).color(theme::text_dim()));
            row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(i + 1 < n, egui::Button::new("↓").min_size(vec2(28.0, 24.0))).on_hover_text(tr!("settings-lower")).clicked() {
                    swap = Some((i, i + 1));
                }
                if ui.add_enabled(i > 0, egui::Button::new("↑").min_size(vec2(28.0, 24.0))).on_hover_text(tr!("settings-higher")).clicked() {
                    swap = Some((i, i - 1));
                }
            });
        }
        if let Some((a, b)) = swap {
            app.lyric_prefs.order.swap(a, b);
            changed = true;
        }
        // Downloaded files' lyrics follow the new order the next time each song plays.
        if changed {
            app.lyric_prefs.share();
        }
        if netease_enabled && let Some(track) = app.playing_as().or_else(|| app.current()).cloned() {
            app.ask_lyrics_now(track);
        }
        ui.add_space(6.0);
    });
}

/// A setting that's a multiple of the theme's own value: + and − by `step` within
/// `min..=max`, shown as a percentage (100%: the theme's).
fn percent_stepper(ui: &mut Ui, v: &mut f32, (min, max, step): (f32, f32, f32), more: &str, less: &str) {
    // In hundredths, so steps land on exact values and 100% is exactly the theme's.
    let snap = |x: f32| (x * 100.0).round() / 100.0;
    if ui.add_enabled(*v < max - 0.001, egui::Button::new("+").min_size(vec2(28.0, 26.0))).on_hover_text(more).clicked() {
        *v = snap(*v + step).min(max);
    }
    ui.label(egui::RichText::new(format!("{:.0}%", *v * 100.0)).font(theme::semibold(13.0)));
    if ui.add_enabled(*v > min + 0.001, egui::Button::new("−").min_size(vec2(28.0, 26.0))).on_hover_text(less).clicked() {
        *v = snap(*v - step).max(min);
    }
}

/// Animation speed: [`percent_stepper`]'s steps, and one more past the fastest, Off (#446).
fn anim_speed_stepper(ui: &mut Ui, v: &mut f32) {
    let (min, max, step) = theme::ANIM_SPEED_RANGE;
    let snap = |x: f32| (x * 100.0).round() / 100.0;
    if ui.add_enabled(*v < theme::ANIM_OFF, egui::Button::new("+").min_size(vec2(28.0, 26.0))).on_hover_text(tr!("settings-faster")).clicked() {
        *v = if *v >= max - 0.001 { theme::ANIM_OFF } else { snap(*v + step).min(max) };
    }
    // After the click: + at 400% shows Off at once.
    let off = *v >= theme::ANIM_OFF;
    let shown = if off { tr!("ui-off").to_owned() } else { format!("{:.0}%", *v * 100.0) };
    ui.label(egui::RichText::new(shown).font(theme::semibold(13.0)));
    if ui.add_enabled(*v > min + 0.001, egui::Button::new("−").min_size(vec2(28.0, 26.0))).on_hover_text(tr!("settings-slower")).clicked() {
        *v = if off { max } else { snap(*v - step).max(min) };
    }
}

/// Settings › Themes: light or dark, the accent colour, and the themes to pick from.
fn settings_themes(app: &mut App, ui: &mut Ui) {
    let was_theme = app.theme_id.clone();
    settings_section(ui, tr!("settings-colours"), None, None, |ui| {
        let desc = if cfg!(windows) {
            tr!("settings-mode-desc-windows")
        } else {
            tr!("settings-mode-desc")
        };
        let mut pick = None;
        setting_row(ui, tr!("settings-mode"), Some(desc), |ui| {
            let btn = dropdown_button(ui, app.appearance.label(), 160.0, tr!("settings-mode"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 160.0);
                for a in theme::Appearance::ALL {
                    if option_row(ui, a.label(), a == app.appearance).clicked() {
                        pick = Some(a);
                        ui.close();
                    }
                }
            });
        });
        if let Some(a) = pick {
            app.appearance = a;
        }
        divider(ui);
        {
            use super::AccentSource;
            // System is offered where there's a system accent to follow (Windows).
            let has_system = theme::system_accent().is_some();
            let desc = if app.accent_source == AccentSource::File {
                tr!("settings-accent-desc-file").to_owned()
            } else if has_system {
                tr!("settings-accent-desc-windows").to_owned()
            } else {
                tr!("settings-accent-desc").to_owned()
            };
            let button = if app.accent_source == AccentSource::File { tr!("settings-edit-file") } else { "" };
            setting_row_buttons(ui, tr!("settings-accent-colour"), Some(&desc), &[button], |ui| {
                let btn = dropdown_button(ui, app.accent_source.label(), 120.0, tr!("settings-accent-colour"));
                let mut pick = None;
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 120.0);
                    let current = app.accent_source;
                    // Custom starts from the colour showing now (before light pages deepen
                    // it, or it would be deepened twice).
                    let options = [AccentSource::Theme, AccentSource::System, AccentSource::File, AccentSource::Custom(app.base_accent())];
                    for o in options.into_iter().filter(|o| has_system || *o != AccentSource::System) {
                        let selected = std::mem::discriminant(&o) == std::mem::discriminant(&current);
                        if option_row(ui, o.label(), selected).clicked() {
                            pick = (!selected).then_some(o);
                            ui.close();
                        }
                    }
                });
                // Picking the file opens it, with a starter one written if there's none yet.
                let mut edit = pick == Some(AccentSource::File);
                if let Some(p) = pick {
                    if p == AccentSource::File
                        && let Err(e) = theme::ensure_theme_file(&app.theme_file(), app.base_accent())
                    {
                        log::warn!("theme file: couldn't write {}: {e}", app.theme_file().display());
                    }
                    app.accent_source = p;
                }
                if app.accent_source == AccentSource::File {
                    ui.add_space(8.0);
                    edit |= pill(ui, tr!("settings-edit-file"), None, false).clicked();
                }
                if edit {
                    let file = app.theme_file();
                    if let Err(e) = theme::ensure_theme_file(&file, app.base_accent()) {
                        log::warn!("theme file: couldn't write {}: {e}", file.display());
                    }
                    theme::open_in_editor(&file);
                }
                if let AccentSource::Custom(c) = &mut app.accent_source {
                    ui.add_space(8.0);
                    super::colorpick::button(ui, c, tr!("settings-custom-accent-colour"));
                }
            });
        }
        divider(ui);
        setting_row(ui, tr!("settings-accent-coloured-controls"), Some(tr!("settings-accent-coloured-controls-desc")), |ui| {
            toggle(ui, &mut app.accent_controls, tr!("settings-accent-coloured-controls"));
        });
    });

    let current = crate::preset::get(&app.theme_id).name.clone();
    // Not a card of rows, so it's narrowed here: to the themes that match.
    let shown: Vec<&crate::preset::Preset> = FILTER.with_borrow_mut(|f| {
        f.section = tr!("settings-themes").to_owned();
        crate::preset::all().iter().filter(|p| f.words.is_empty() || theme_match(&f.words, &f.section, &format!("{} {} {}", p.name, p.creators.join(" "), p.blurb))).collect()
    });
    if !shown.is_empty() {
        FILTER.with_borrow_mut(|f| f.total += shown.len());
        section_label(ui, tr!("settings-themes"), settings_value(Some(&current)).as_deref());
        if !filtering() {
            widgets::note(ui, tr!("settings-themes-included-note"), theme::regular(13.0), theme::text_dim());
            ui.add_space(12.0);
        }
        themes(app, ui, &shown);
    }
    installed_themes(app, ui);
    community_themes(app, ui);
    if was_theme != app.theme_id {
        // The blur is baked into the art when it arrives: the same song needs it again.
        app.art_key = None;
        app.request_art();
    }
}

/// Settings › Appearance: the type, what's shown where, the background and how things move.
fn settings_appearance(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-section-text"), None, None, |ui| {
        setting_row(ui, tr!("settings-font"), Some(tr!("settings-font-desc")), |ui| {
            if let Some(name) = font_picker(ui, &theme::font_choice(), tr!("settings-font"), tr!("settings-themes-font"), true) {
                theme::set_font_choice(&name);
                // Applied again next frame. Not None: that's the first frame, which adds a texture loader.
                app.chrome_applied = Some(String::new());
            }
        });
        divider(ui);
        settings_zoom(ui);
    });
    settings_section(ui, tr!("settings-section-layout"), None, None, |ui| {
        setting_row(ui, tr!("settings-centered-search-bar"), Some(tr!("settings-centered-search-bar-desc")), |ui| {
            toggle(ui, &mut app.centered_search_bar, tr!("settings-centered-search-bar"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-collapse-sidebar"), Some(tr!("settings-collapse-sidebar-desc")), |ui| {
            // As chosen, not as a narrow window shows it: a theme that starts as a rail turns the setting around.
            let mut collapsed = super::shell::rail_chosen(app);
            if toggle(ui, &mut collapsed, tr!("settings-collapse-sidebar")).changed() {
                app.sidebar_collapsed = !app.sidebar_collapsed;
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-artist-column"), Some(tr!("settings-artist-column-desc")), |ui| {
            toggle(ui, &mut app.artist_column, tr!("settings-artist-column"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-playlist-track-numbers"), Some(tr!("settings-playlist-track-numbers-desc")), |ui| {
            toggle(ui, &mut app.playlist_track_numbers, tr!("settings-playlist-track-numbers"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-hide-covers"), Some(tr!("settings-hide-covers-desc")), |ui| {
            let before = app.hide_covers;
            toggle(ui, &mut app.hide_covers, tr!("settings-hide-covers"));
            if app.hide_covers != before {
                app.covers_switched();
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-quality-badge"), Some(tr!("settings-quality-badge-desc")), |ui| {
            toggle(ui, &mut app.quality_badge, tr!("settings-quality-badge"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-np-playlist"), Some(tr!("settings-np-playlist-desc")), |ui| {
            toggle(ui, &mut app.np_playlist, tr!("settings-np-playlist"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-always-show-seek-knob"), Some(tr!("settings-always-show-seek-knob-desc")), |ui| {
            toggle(ui, &mut app.seek_knob_always, tr!("settings-always-show-seek-knob"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-waveform-seek-bar"), Some(tr!("settings-waveform-seek-bar-desc")), |ui| {
            toggle(ui, &mut app.waveform_seek_bar, tr!("settings-waveform-seek-bar"));
        });
        // Where the app draws the title bar itself: Windows, and Linux where it's asked to.
        if super::titlebar::custom() {
            divider(ui);
            setting_row(ui, tr!("settings-classic-title-bar"), Some(tr!("settings-classic-title-bar-desc")), |ui| {
                toggle(ui, &mut app.classic_titlebar, tr!("settings-classic-title-bar"));
            });
        }
    });
    settings_section(ui, tr!("settings-background"), None, None, |ui| {
        if crate::backdrop::supported() {
            settings_backdrop(app, ui);
            divider(ui);
        }
        setting_row(ui, tr!("settings-animated-background"), Some(tr!("settings-animated-background-desc")), |ui| {
            toggle(ui, &mut app.anim_bg, tr!("settings-animated-background"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-background-speed"), Some(tr!("settings-background-speed-desc")), |ui| {
            percent_stepper(ui, &mut app.bg_speed, super::shell::BG_SPEED, tr!("settings-faster"), tr!("settings-slower"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-background-brightness"), Some(tr!("settings-background-brightness-desc")), |ui| {
            percent_stepper(ui, &mut app.bg_brightness, super::shell::BG_BRIGHTNESS, tr!("settings-brighter"), tr!("settings-darker"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-flat-background"), Some(tr!("settings-flat-background-desc")), |ui| {
            toggle(ui, &mut app.flat_bg, tr!("settings-flat-background"));
            // Next to the toggle. Only a pick is kept, so the theme's colour follows light and dark.
            if app.flat_bg {
                ui.add_space(8.0);
                let was = super::shell::base_color(app);
                let mut c = was;
                super::colorpick::button(ui, &mut c, tr!("settings-flat-background-colour"));
                if c != was {
                    app.flat_color = Some(c);
                }
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-frosted-glass"), Some(tr!("settings-frosted-glass-desc")), |ui| {
            toggle(ui, &mut app.glass_on, tr!("settings-frosted-glass"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-up-next-beside-lyrics"), Some(tr!("settings-up-next-beside-lyrics-desc")), |ui| {
            toggle(ui, &mut app.np_queue_beside, tr!("settings-up-next-beside-lyrics"));
        });
        divider(ui);
        let title = tr!("settings-np-look");
        setting_row(ui, title, Some(tr!("settings-np-look-desc")), |ui| {
            let btn = dropdown_button(ui, app.np_look.name(), 160.0, title);
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 160.0);
                for look in super::np_controls::Look::ALL {
                    if option_row(ui, look.name(), look == app.np_look).clicked() {
                        app.np_look = look;
                        ui.close();
                    }
                }
            });
        });
        divider(ui);
        setting_row(ui, tr!("settings-np-rest"), Some(tr!("settings-np-rest-desc")), |ui| {
            toggle(ui, &mut app.np_rest, tr!("settings-np-rest"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-lyrics-hide-bar"), Some(tr!("settings-lyrics-hide-bar-desc")), |ui| {
            toggle(ui, &mut app.lyrics_hide_bar, tr!("settings-lyrics-hide-bar"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-lyrics-hide-title"), Some(tr!("settings-lyrics-hide-title-desc")), |ui| {
            toggle(ui, &mut app.lyrics_hide_title, tr!("settings-lyrics-hide-title"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-pulse-with-the-music"), Some(tr!("settings-pulse-with-the-music-desc")), |ui| {
            toggle(ui, &mut app.reactive_bg, tr!("settings-pulse-with-the-music"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-visualizer"), Some(tr!("settings-visualizer-desc")), |ui| {
            if toggle(ui, &mut app.visualizer, tr!("settings-visualizer")).changed() {
                app.audio.set_spectrum(app.visualizer);
            }
        });
        divider(ui);
        setting_row(ui, tr!("settings-dim-bright-covers"), Some(tr!("settings-dim-bright-covers-desc")), |ui| {
            toggle(ui, &mut app.dim_bright, tr!("settings-dim-bright-covers"));
        });
    });
    settings_section(ui, tr!("settings-section-motion"), None, None, |ui| {
        setting_row(ui, tr!("settings-animation-speed"), Some(tr!("settings-animation-speed-desc")), |ui| {
            anim_speed_stepper(ui, &mut app.anim_speed);
        });
        divider(ui);
        setting_row(ui, tr!("settings-high-refresh"), Some(tr!("settings-high-refresh-desc")), |ui| {
            toggle(ui, &mut app.high_refresh, tr!("settings-high-refresh"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-smooth-scrolling"), Some(tr!("settings-smooth-scrolling-desc")), |ui| {
            toggle(ui, &mut app.smooth_scroll, tr!("settings-smooth-scrolling"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-always-show-scrollbars"), Some(tr!("settings-always-show-scrollbars-desc")), |ui| {
            toggle(ui, &mut app.always_show_scrollbars, tr!("settings-always-show-scrollbars"));
        });
        divider(ui);
        setting_row(ui, tr!("settings-compact-collection-actions"), Some(tr!("settings-compact-collection-actions-desc")), |ui| {
            toggle(ui, &mut app.compact_collection_actions, tr!("settings-compact-collection-actions"));
        });
        if cfg!(target_os = "macos") {
            divider(ui);
            setting_row(ui, tr!("settings-rubber-band-scrolling"), Some(tr!("settings-rubber-band-scrolling-desc")), |ui| {
                toggle(ui, &mut app.rubber_band, tr!("settings-rubber-band-scrolling"));
            });
        }
    });
}

fn zoom_desc(mac: bool) -> &'static str {
    if mac { tr!("settings-zoom-desc-mac") } else { tr!("settings-zoom-desc") }
}

/// Settings › Appearance › Zoom: the size of everything, as Ctrl/Cmd + plus / minus sets it.
fn settings_zoom(ui: &mut Ui) {
    const STEPS: [f32; 9] = [0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
    let pct = |z: f32| format!("{}%", (z * 100.0).round() as i32);
    let zoom = ui.ctx().zoom_factor();
    let mut pick = None;
    setting_row(ui, tr!("settings-zoom"), Some(zoom_desc(cfg!(target_os = "macos"))), |ui| {
        let btn = dropdown_button(ui, &pct(zoom), 120.0, tr!("settings-zoom"));
        widgets::menu_popup(&btn).show(|ui| {
            widgets::menu_body(ui, 120.0);
            for z in STEPS {
                if option_row(ui, &pct(z), (z - zoom).abs() < 0.005).clicked() {
                    pick = Some(z);
                    ui.close();
                }
            }
        });
    });
    if let Some(z) = pick {
        ui.ctx().set_zoom_factor(z);
    }
}

/// Settings › General › Language: the app's own text. It changes from the next start.
fn settings_language(app: &mut App, ui: &mut Ui) {
    use crate::i18n;
    let system = tr!("settings-language-system", language = i18n::name(i18n::resolve(None)));
    settings_section(ui, tr!("settings-language"), None, None, |ui| {
        setting_row(ui, tr!("settings-language"), Some(tr!("settings-language-desc")), |ui| {
            let current = app.language.as_deref().map_or_else(|| system.clone(), i18n::name);
            if let Some(pick) = language_picker(ui, &current, tr!("settings-language"), app.language.as_deref(), Some(&system), true, |lang| lang.locale) {
                app.language = pick.map(str::to_owned);
            }
        });
    });
}

struct LyricsLanguage {
    code: &'static str,
    name: String,
    folded: String,
}

impl LyricsLanguage {
    fn new(code: &'static str, key: &str, localized: &str) -> Self {
        // One choice covers all regions. Keep its label localized, but let people
        // search in English or in the language's own script too.
        fn without_region(name: &str) -> &str {
            name.split(['(', '（']).next().unwrap_or(name).trim()
        }
        let name = without_region(localized).to_owned();
        let mut folded = super::find::fold(&name);
        if let Some(&(_, english, native)) = crate::locale::language(key) {
            for alias in [english, native].map(without_region) {
                if !alias.is_empty() && alias != name {
                    folded.push('\n');
                    folded.push_str(&super::find::fold(alias));
                }
            }
        }
        Self { code, name, folded }
    }

    fn matches(&self, filter: &str) -> bool {
        self.code.starts_with(filter) || self.folded.contains(filter)
    }
}

/// Keep the filter inside the popup so it never changes the settings search.
fn dropdown_filter(ui: &mut Ui, button: &egui::Response) -> (String, egui::Response) {
    let id = button.id.with("dropdown-filter");
    let mut query = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_default();
    if button.clicked() {
        query.clear();
    }
    let hint = crate::tr!("settings-search");
    let search = ui.add(egui::TextEdit::singleline(&mut query)
        .hint_text(hint)
        .margin(egui::Margin::symmetric(10, 7))
        .desired_width(ui.available_width())).accessible_name(hint);
    if button.clicked() {
        search.request_focus();
    }
    let filter = super::find::fold(query.trim());
    ui.data_mut(|d| d.insert_temp(id, query));
    (filter, search)
}

/// Keep the menu open for several picks. The interface language changes only on restart.
fn language_exceptions(ui: &mut Ui, label: &str, selected: &mut std::collections::BTreeSet<&'static str>) {
    static LANGUAGES: std::sync::OnceLock<Vec<LyricsLanguage>> = std::sync::OnceLock::new();
    let languages = LANGUAGES.get_or_init(|| {
        let mut names: Vec<_> = super::lyric_prefs::source_languages().map(|(code, key)| {
            LyricsLanguage::new(code, key, &crate::i18n::content_language_name(key))
        }).collect();
        names.sort_by_cached_key(|lang| lang.name.to_lowercase());
        names
    });
    let names = languages.iter().filter(|lang| selected.contains(lang.code)).map(|lang| lang.name.as_str()).collect::<Vec<_>>().join(", ");
    let button = dropdown_button(ui, if names.is_empty() { crate::tr!("ui-none") } else { &names }, 210.0, label);
    widgets::menu_popup(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        widgets::menu_body(ui, 260.0);
        let (filter, search) = dropdown_filter(ui, &button);
        dropdown_list(ui, 280.0, |ui| {
            // Otherwise a short result list can flip the popup below the button as you type.
            ui.set_min_height(280.0);
            let mut found = false;
            for lang in languages {
                if !lang.matches(&filter) {
                    continue;
                }
                found = true;
                if option_row(ui, &lang.name, selected.contains(lang.code)).clicked() {
                    if !selected.remove(lang.code) {
                        selected.insert(lang.code);
                    }
                    ui.data_mut(|d| d.remove::<String>(button.id.with("dropdown-filter")));
                    search.request_focus();
                }
            }
            if !found {
                ui.label(crate::tr!("nav-no-results"));
            }
        });
    });
}

/// The interface and lyrics settings' language rows. With `progress`, each also says how
/// much of the app is translated; lyrics are translated by a service, whatever the app has.
fn language_picker(
    ui: &mut Ui,
    current: &str,
    label: &str,
    selected: Option<&str>,
    system: Option<&str>,
    progress: bool,
    code: impl Fn(&crate::i18n::Language) -> &'static str,
) -> Option<Option<&'static str>> {
    let button = dropdown_button(ui, current, 210.0, label);
    let mut pick = None;
    widgets::menu_popup(&button).show(|ui| {
        widgets::menu_body(ui, 260.0);
        dropdown_list(ui, 320.0, |ui| {
            if let Some(system) = system
                && option_row(ui, system, selected.is_none()).clicked()
            {
                pick = Some(None);
                ui.close();
            }
            for language in crate::i18n::LANGUAGES {
                let code = code(language);
                let checked = selected == Some(code);
                let percent = (progress && language.locale != "en-US").then(|| tr!("recap-percent", n = crate::i18n::translated(language.locale)));
                let row = option_row_marked(ui, &crate::i18n::name(language.locale), None, percent.as_deref(), checked);
                if checked && button.clicked() {
                    row.scroll_to_me(Some(egui::Align::Center));
                }
                if row.clicked() {
                    pick = Some(Some(code));
                    ui.close();
                }
            }
        });
    });
    pick
}

fn song_info_matches(code: &str, label: &str, english: &str, filter: &str) -> bool {
    filter.is_empty() || code.to_ascii_lowercase().starts_with(filter)
        || super::find::fold(label).contains(filter) || super::find::fold(english).contains(filter)
}

fn song_info_menu(button: &egui::Response, selected: &mut &'static str, options: impl Iterator<Item = (&'static str, String, &'static str)>) {
    widgets::menu_popup(button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        widgets::menu_body(ui, 260.0);
        let (filter, _) = dropdown_filter(ui, button);
        dropdown_list(ui, 280.0, |ui| {
            ui.set_min_height(280.0);
            let mut found = false;
            for (code, label, english) in options {
                if !song_info_matches(code, &label, english, &filter) {
                    continue;
                }
                found = true;
                if option_row(ui, &label, code == *selected).clicked() {
                    *selected = code;
                    ui.close();
                }
            }
            if !found {
                ui.label(crate::tr!("nav-no-results"));
            }
        });
    });
}

/// Settings › General › Song info: the language and country YouTube Music answers in,
/// for titles, names and shelves. Applies at once.
fn settings_song_info(app: &mut App, ui: &mut Ui) {
    use crate::locale::{self, COUNTRIES, LANGUAGES};
    let mut pick = app.locale;
    settings_section(ui, tr!("settings-song-info"), None, None, |ui| {
        setting_row(ui, tr!("settings-song-info-language"), Some(tr!("settings-song-info-language-desc")), |ui| {
            let current = locale::language(pick.hl).map_or_else(|| pick.hl.to_owned(), locale::language_label);
            let btn = dropdown_button(ui, &current, 210.0, tr!("settings-song-info-language"));
            song_info_menu(&btn, &mut pick.hl, LANGUAGES.iter().map(|l| (l.0, locale::language_label(l), l.1)));
        });
        divider(ui);
        setting_row(ui, tr!("settings-song-info-country"), Some(tr!("settings-song-info-country-desc")), |ui| {
            let current = crate::i18n::country_name(pick.gl);
            let btn = dropdown_button(ui, &current, 210.0, tr!("settings-song-info-country"));
            song_info_menu(&btn, &mut pick.gl, COUNTRIES.iter().map(|&(code, name)| (code, crate::i18n::country_name(code), name)));
        });
    });
    if pick != app.locale {
        app.locale = pick;
        app.set_locale();
    }
}

/// Settings › General › Sharing: whether Copy link and Share hand out youtube.com links
/// rather than music.youtube.com ones. Applies at once.
fn settings_sharing(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-sharing"), None, None, |ui| {
        setting_row(ui, tr!("settings-youtube-links"), Some(tr!("settings-youtube-links-desc")), |ui| {
            toggle(ui, &mut app.youtube_links, tr!("settings-youtube-links"));
        });
    });
}

/// Settings › General › Home: the sections hidden from Home (each one's ⋮ › Hide this
/// section), each with a button that brings it back.
fn settings_home(app: &mut App, ui: &mut Ui) {
    let labels: Vec<&str> = app.hidden_home.iter().map(|t| home_label(t)).collect();
    if let Some(i) = hidden_list(ui, tr!("settings-hidden-home"), tr!("settings-hidden-home-none"), &labels) {
        // Both names of Listen again go, or the one left would keep it hidden.
        let title = app.hidden_home.remove(i);
        app.hidden_home.retain(|t| !same_home_section(t, &title));
    }
}

/// Settings › Content & ratings: the artists and songs hidden from their menus.
fn settings_hidden(app: &mut App, ui: &mut Ui) {
    let hiding = app.hiding.clone();
    let mut artists = hiding.artist_list();
    artists.sort_by_key(|(_, name)| *name);
    let names: Vec<&str> = artists.iter().map(|(_, name)| *name).collect();
    if let Some(i) = hidden_list(ui, tr!("settings-hidden-artists"), tr!("settings-hidden-artists-none"), &names) {
        app.change_hidden(|h| h.set_artist(std::slice::from_ref(artists[i].0), "", false));
    }
    // One hidden before titles were kept goes by its id.
    let mut songs: Vec<(&str, &String)> = hiding.songs.iter().map(|id| (hiding.titles.get(id).unwrap_or(id).as_str(), id)).collect();
    songs.sort_unstable();
    let titles: Vec<&str> = songs.iter().map(|(title, _)| *title).collect();
    if let Some(i) = hidden_list(ui, tr!("settings-hidden-songs"), tr!("settings-hidden-songs-none"), &titles) {
        app.change_hidden(|h| h.unhide_song(songs[i].1));
    }
}

/// A settings card of what's hidden, each with a button that brings it back: the one
/// clicked. `none`: what it says with nothing hidden.
fn hidden_list(ui: &mut Ui, title: &str, none: &str, labels: &[&str]) -> Option<usize> {
    let mut show = None;
    settings_section(ui, title, None, None, |ui| {
        if labels.is_empty() {
            // As tall as a setting row, the line centered in it like a row's text.
            let text = none;
            if !filter_show(ui, text) {
                return;
            }
            let w = ui.available_width();
            let base = widgets::ui_base();
            let g = widgets::galley_based(ui, text, theme::regular(13.0), theme::text_dim(), w, base);
            let (rect, _) = ui.allocate_exact_size(vec2(w, (g.size().y + 26.0).max(58.0)), Sense::hover());
            let x = if base.is_some() { rect.right() - g.size().x } else { rect.left() };
            ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, theme::text_dim());
            return;
        }
        for (i, label) in labels.iter().enumerate() {
            if i > 0 {
                divider(ui);
            }
            setting_row(ui, label, None, |ui| {
                if widgets::pill(ui, tr!("settings-hidden-home-show"), None, false).clicked() {
                    show = Some(i);
                }
            });
        }
    });
    show
}

/// Settings › Window.
fn settings_window(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-window"), None, None, |ui| {
        setting_row(ui, tr!("settings-open-on"), Some(tr!("settings-open-on-desc")), |ui| {
            let current = super::start_page_label(&app.start_page);
            let btn = dropdown_button(ui, &current, 200.0, tr!("settings-open-on"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 200.0);
                for (_, page) in super::START_PAGES {
                    // Podcasts and Cached are Library tabs only with their settings on.
                    if matches!(page, Page::Library(t) if !t.offered(app.show_podcasts, app.audio_cache)) && app.start_page != page {
                        continue;
                    }
                    if option_row(ui, &super::start_page_label(&page), page == app.start_page).clicked() {
                        app.start_page = page;
                        ui.close();
                    }
                }
            });
        });
        // winit can't keep a Wayland window above others.
        if !crate::wayland_window() {
            divider(ui);
            setting_row(ui, tr!("settings-window-on-top"), Some(tr!("settings-window-on-top-desc")), |ui| {
                toggle(ui, &mut app.window_on_top, tr!("settings-window-on-top"));
            });
        }
        divider(ui);
        // On some Linux desktops a click on the icon opens its menu.
        let how = if cfg!(target_os = "linux") {
            tr!("settings-close-to-tray-desc-linux")
        } else if cfg!(target_os = "macos") {
            tr!("settings-close-to-tray-desc-macos")
        } else {
            tr!("settings-close-to-tray-desc")
        };
        setting_row(ui, tr!("settings-close-to-tray"), Some(how), |ui| {
            toggle(ui, &mut app.close_to_tray, tr!("settings-close-to-tray"));
        });
        // On, with nowhere to put the icon (Linux): the same reason, while that lasts.
        let no_tray = app.tray.is_some() && !app.tray_visible();
        if let Some(e) = app.tray_error.as_deref().or(no_tray.then(|| tr!("settings-tray-no-host"))) {
            ui.label(RichText::new(e).font(theme::regular(12.5)).color(theme::RED));
            ui.add_space(8.0);
        }
        if app.close_to_tray {
            divider(ui);
            setting_row(ui, tr!("settings-tray-click-plays"), Some(tr!("settings-tray-click-plays-desc")), |ui| {
                toggle(ui, &mut app.tray_click_plays, tr!("settings-tray-click-plays"));
            });
        }
        if crate::autostart::supported() {
            use crate::autostart::Start;
            divider(ui);
            let label = |s: Start| match s {
                Start::Off => tr!("settings-autostart-off"),
                Start::Window => tr!("settings-autostart-window"),
                Start::Minimized => tr!("settings-autostart-minimized"),
                Start::Tray => tr!("settings-autostart-tray"),
            };
            setting_row(ui, tr!("settings-autostart"), Some(tr!("settings-autostart-desc")), |ui| {
                let btn = dropdown_button(ui, label(app.autostart), 200.0, tr!("settings-autostart"));
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 200.0);
                    for s in Start::ALL {
                        if option_row(ui, label(s), s == app.autostart).clicked() {
                            app.set_autostart(s);
                            ui.close();
                        }
                    }
                });
            });
            if let Some(e) = &app.autostart_error {
                ui.label(RichText::new(e).font(theme::regular(12.5)).color(theme::RED));
                ui.add_space(8.0);
            }
        }
        if crate::notify::SUPPORTED {
            divider(ui);
            let ok = crate::notify::available();
            let desc = if ok {
                tr!("settings-song-notifications-desc")
            } else {
                tr!("settings-song-notifications-unavailable")
            };
            ui.add_enabled_ui(ok, |ui| {
                setting_row(ui, tr!("settings-song-notifications"), Some(desc), |ui| {
                    toggle(ui, &mut app.song_notifications, tr!("settings-song-notifications"));
                });
            });
        }
        divider(ui);
        setting_row(ui, tr!("settings-media-controls"), Some(tr!("settings-media-controls-desc")), |ui| {
            if toggle(ui, &mut app.media_controls, tr!("settings-media-controls")).changed()
                && let Some(m) = &mut app.media
            {
                m.set_enabled(app.media_controls);
            }
        });
    });
}

/// Settings › Advanced: how the window's drawn, which takes a restart.
fn settings_advanced(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-advanced"), None, None, |ui| {
        if cfg!(target_os = "linux") {
            use super::titlebar::Choice;
            let saved = app.titlebar_saved;
            setting_row(ui, tr!("settings-title-bar"), Some(tr!("settings-title-bar-desc")), |ui| {
                let btn = dropdown_button(ui, saved.label(), 120.0, tr!("settings-title-bar"));
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 120.0);
                    for c in Choice::ALL {
                        if option_row(ui, c.label(), c == saved).clicked() {
                            match c.save(app.backend.data_dir()) {
                                Ok(()) => app.titlebar_saved = c,
                                Err(e) => log::warn!("title bar: couldn't save the setting: {e}"),
                            }
                            ui.close();
                        }
                    }
                });
            });
            divider(ui);
        }
        let api = crate::renderer::api_name();
        let title = tr!("settings-draw-with", api = api);
        let desc = tr!("extra-renderer-desc", api = api);
        setting_row(ui, &title, Some(&desc), |ui| {
            if toggle(ui, &mut app.wgpu_renderer, &title).changed() {
                use crate::renderer::Renderer;
                let r = if app.wgpu_renderer { Renderer::Wgpu } else { Renderer::OpenGl };
                if let Err(e) = crate::renderer::save(app.backend.data_dir(), r) {
                    log::warn!("renderer: couldn't save the setting: {e}");
                }
            }
        });
        if cfg!(windows) {
            divider(ui);
            let title = tr!("settings-disable-rtss");
            let desc = tr!("settings-disable-rtss-desc");
            setting_row(ui, title, Some(desc), |ui| {
                if toggle(ui, &mut app.disable_rtss, title).changed()
                    && let Err(e) = crate::rtss::save(app.backend.data_dir(), app.disable_rtss)
                {
                    log::warn!("rtss: couldn't save the setting: {e}");
                }
            });
        }
        divider(ui);
        setting_row_buttons(ui, tr!("settings-settings-file"), Some(tr!("settings-settings-file-desc")), &[tr!("settings-import-settings"), tr!("settings-export-settings")], |ui| {
            if pill(ui, tr!("settings-import-settings"), None, false).clicked() {
                app.pick_settings_import(ui.ctx());
            }
            if pill(ui, tr!("settings-export-settings"), None, false).clicked() {
                app.pick_settings_export(ui.ctx());
            }
        });
    });
}

/// Settings › Mini player.
fn settings_mini(app: &mut App, ui: &mut Ui) {
    use super::mini;
    let opengl = crate::renderer::active() == crate::renderer::Renderer::OpenGl;
    let desc = if opengl {
        tr!("settings-pill-mini-player-desc")
    } else {
        tr!("settings-pill-mini-player-desc-needs-opengl")
    };
    settings_section(ui, tr!("settings-mini-player"), None, None, |ui| {
        setting_row(ui, tr!("settings-auto-mini-player"), Some(tr!("settings-auto-mini-player-desc")), |ui| {
            toggle(ui, &mut app.auto_mini_on_focus_loss, tr!("settings-auto-mini-player"));
        });
        divider(ui);
        ui.add_enabled_ui(opengl, |ui| {
            setting_row(ui, tr!("settings-pill-mini-player"), Some(desc), |ui| {
                let mut on = opengl && app.pill_saved;
                if toggle(ui, &mut on, tr!("settings-pill-mini-player")).changed() {
                    match mini::save_pill(app.backend.data_dir(), on) {
                        Ok(()) => app.pill_saved = on,
                        Err(e) => log::warn!("mini player: couldn't save the style: {e}"),
                    }
                }
            });
            // A Wayland window can't be placed by the app (an X11 one through XWayland can).
            if !crate::wayland_window() {
                divider(ui);
                setting_row(ui, tr!("settings-mini-pill-snap"), Some(tr!("settings-mini-pill-snap-desc")), |ui| {
                    toggle(ui, &mut app.mini.pill_snap, tr!("settings-mini-pill-snap"));
                });
            }
        });
        divider(ui);
        {
            const STEPS: [f32; 9] = [0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
            let pct = |z: f32| format!("{}%", (z * 100.0).round() as i32);
            let scale = app.mini.scale;
            setting_row(ui, tr!("settings-mini-scale"), Some(tr!("settings-mini-scale-desc")), |ui| {
                let btn = dropdown_button(ui, &pct(scale), 120.0, tr!("settings-mini-scale"));
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 120.0);
                    for z in STEPS {
                        if option_row(ui, &pct(z), (z - scale).abs() < 0.005).clicked() {
                            app.mini.set_scale(z);
                            ui.close();
                        }
                    }
                });
            });
        }
        divider(ui);
        setting_row(ui, tr!("settings-keep-on-top"), Some(tr!("settings-keep-on-top-desc")), |ui| {
            let mut on = app.mini.pinned;
            if toggle(ui, &mut on, tr!("settings-keep-on-top")).changed() {
                app.mini.set_pinned(ui.ctx(), on);
            }
        });
        #[cfg(any(target_os = "macos", windows))]
        ui.add_enabled_ui(app.mini.pinned, |ui| {
            divider(ui);
            setting_row(ui, tr!("settings-mini-all-spaces"), Some(tr!("settings-mini-all-spaces-desc")), |ui| {
                toggle(ui, &mut app.mini.all_spaces, tr!("settings-mini-all-spaces"));
            });
        });
        // An app in full screen has a Space of its own, which only a mini player on every one joins.
        #[cfg(target_os = "macos")]
        ui.add_enabled_ui(app.mini.pinned && app.mini.all_spaces, |ui| {
            divider(ui);
            setting_row(ui, tr!("settings-mini-over-fullscreen"), Some(tr!("settings-mini-over-fullscreen-desc")), |ui| {
                toggle(ui, &mut app.mini.over_fullscreen, tr!("settings-mini-over-fullscreen"));
            });
        });
        divider(ui);
        {
            use super::mini::ScrollAction;
            let label = |a: ScrollAction| match a {
                ScrollAction::Volume => tr!("settings-mini-scroll-volume"),
                ScrollAction::Seek => tr!("settings-mini-scroll-seek"),
                ScrollAction::Swipe => tr!("settings-mini-swipe"),
            };
            let current = app.mini.scroll_action.effective();
            setting_row(ui, tr!("settings-mini-scroll-action"), Some(tr!("settings-mini-scroll-action-desc")), |ui| {
                let btn = dropdown_button(ui, label(current), 170.0, tr!("settings-mini-scroll-action"));
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 170.0);
                    let mut opts = vec![ScrollAction::Volume, ScrollAction::Seek];
                    if !crate::wayland_window() {
                        opts.push(ScrollAction::Swipe);
                    }
                    for action in opts {
                        if option_row(ui, label(action), action == current).clicked() {
                            app.mini.scroll_action = action;
                            ui.close();
                        }
                    }
                });
            });
        }
        // winit can't keep a Wayland window above others; an X11 one (XWayland) can.
        if crate::wayland_session() {
            divider(ui);
            setting_row(ui, tr!("settings-keep-on-top-wayland"), Some(tr!("settings-keep-on-top-wayland-desc")), |ui| {
                toggle(ui, &mut app.mini_x11, tr!("settings-keep-on-top-wayland"));
            });
        }
    });
    ui.add_enabled_ui(opengl, |ui| {
        settings_section(ui, tr!("settings-lyrics"), None, None, |ui| {
            setting_row(ui, tr!("settings-mini-autohide"), Some(tr!("settings-mini-autohide-desc")), |ui| {
                toggle(ui, &mut app.mini.lyrics_autohide, tr!("settings-mini-autohide"));
            });
            divider(ui);
            setting_row(ui, tr!("settings-mini-next-line"), Some(tr!("settings-mini-next-line-desc")), |ui| {
                toggle(ui, &mut app.mini.next_line, tr!("settings-mini-next-line"));
            });
            divider(ui);
            setting_row(ui, tr!("settings-mini-translation"), Some(tr!("settings-mini-translation-desc")), |ui| {
                toggle(ui, &mut app.mini.translation, tr!("settings-mini-translation"));
            });
            divider(ui);
            setting_row(ui, tr!("settings-mini-pill-extended"), Some(tr!("settings-mini-pill-extended-desc")), |ui| {
                toggle(ui, &mut app.mini.pill_extended, tr!("settings-mini-pill-extended"));
            });
        });
        settings_section(ui, tr!("settings-background"), None, None, |ui| {
            // The cover fills the card, where the window can be shaped.
            if mini::card_available() {
                setting_row(ui, tr!("settings-mini-cover-bg"), Some(tr!("settings-mini-cover-bg-desc")), |ui| {
                    toggle(ui, &mut app.mini.cover_bg, tr!("settings-mini-cover-bg"));
                });
                if app.mini.cover_bg {
                    divider(ui);
                    setting_row_wide(ui, tr!("settings-mini-cover-blur"), None, SLIDER_W, |ui| {
                        step_slider(ui, &mut app.mini.cover_blur, (0.0, 10.0, 1.0), Some(0.0), |v| format!("{}", v.round() as u32), tr!("settings-mini-cover-blur"));
                    });
                    divider(ui);
                    setting_row_wide(ui, tr!("settings-mini-cover-opacity"), None, SLIDER_W, |ui| {
                        // Fills from the left like a level; a double-click still goes to 100%.
                        step_slider_home(ui, &mut app.mini.cover_opacity, (0.0, 100.0, 1.0), Some(0.0), Some(100.0), |v| format!("{}%", v.round() as u32), tr!("settings-mini-cover-opacity"));
                    });
                }
                divider(ui);
            }
            setting_row_wide(ui, tr!("settings-mini-pill-opacity"), Some(tr!("settings-mini-pill-opacity-desc")), SLIDER_W, |ui| {
                step_slider_home(ui, &mut app.mini.pill_opacity, (10.0, 100.0, 1.0), Some(10.0), Some(100.0), |v| format!("{}%", v.round() as u32), tr!("settings-mini-pill-opacity"));
            });
        });
    });
}

/// Settings › Appearance › Window material: Windows 11's Mica, Mica Alt or Acrylic.
fn settings_backdrop(app: &mut App, ui: &mut Ui) {
    use crate::backdrop::{self, Backdrop};
    let saved = app.backdrop_saved;
    let opengl = crate::renderer::active() == crate::renderer::Renderer::OpenGl;
    let desc = if opengl { tr!("settings-window-material-desc") } else { tr!("settings-window-material-desc-needs-opengl") };
    let mut pick = None;
    ui.add_enabled_ui(opengl, |ui| {
        setting_row(ui, tr!("settings-window-material"), Some(desc), |ui| {
            let btn = dropdown_button(ui, saved.label(), 160.0, tr!("settings-window-material"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 160.0);
                for b in Backdrop::ALL {
                    if option_row(ui, b.label(), b == saved).clicked() {
                        pick = Some(b);
                        ui.close();
                    }
                }
            });
        });
    });
    if let Some(b) = pick {
        match backdrop::save(app.backend.data_dir(), b) {
            Ok(()) => app.backdrop_saved = b,
            Err(e) => log::warn!("backdrop: couldn't save the setting: {e}"),
        }
    }
}

/// Settings › Appearance › App icon.
fn settings_app_icon(app: &mut App, ui: &mut Ui) {
    // Linux desktops take the icon from the app's menu entry.
    let (what, more) = if cfg!(target_os = "linux") {
        (tr!("settings-app-icon-note-linux"), "")
    } else {
        (tr!("settings-app-icon-note"), " A pinned taskbar icon can take a moment to catch up.")
    };
    let stuck = if crate::appicon::desktop_shortcut_stuck() { format!(" {}.", tr!("settings-app-icon-note-desktop")) } else { String::new() };
    settings_section(ui, tr!("settings-app-icon"), Some(crate::appicon::get(app.app_icon).name()), Some(&format!("{what}.{more}{stuck}")), |ui| {
        if filter_show(ui, what) {
            ui.add_space(14.0);
            app_icons(app, ui);
            ui.add_space(14.0);
        }
        divider(ui);
        setting_row(ui, tr!("settings-preview"), Some(tr!("settings-preview-desc")), |ui| {
            icon_preview(ui, crate::appicon::get(app.app_icon));
        });
    });
}

/// Settings › Connections, above Discord's sections (`presence::settings`).
fn settings_connections(app: &mut App, ui: &mut Ui) {
    let mut remote_enabled = app.remote_enabled;
    let mut remote_playlists_enabled = app.remote_playlists_enabled;
    settings_section(ui, tr!("settings-connections"), None, None, |ui| {
        let busy = app.lastfm_busy.load(Ordering::Relaxed);
        let available = crate::lastfm::available();
        let desc = match &app.lastfm_user {
            Some(name) => tr!("settings-lastfm-connected", name = name.as_str()),
            None if !available => tr!("settings-lastfm-unavailable").to_owned(),
            None if busy => tr!("settings-lastfm-allow").to_owned(),
            None => tr!("settings-lastfm-desc").to_owned(),
        };
        let (mut connect, mut disconnect) = (false, false);
        let button = if app.lastfm_user.is_some() { tr!("settings-disconnect") } else if available { tr!("settings-connect") } else { "" };
        setting_row_buttons(ui, "Last.fm", Some(&desc), &[button], |ui| {
            if app.lastfm_user.is_some() {
                disconnect = pill(ui, tr!("settings-disconnect"), None, false).clicked();
            } else if busy {
                widgets::loader(ui);
            } else if available {
                connect = pill(ui, tr!("settings-connect"), None, false).clicked();
            }
        });
        if connect {
            app.lastfm_sign_in();
        }
        if disconnect {
            app.lastfm_sign_out();
        }
        divider(ui);
        let busy = app.listenbrainz_busy.load(Ordering::Relaxed);
        let desc = match (&app.listenbrainz_user, crate::listenbrainz::server_host()) {
            (Some(name), Some(server)) => tr!("settings-listenbrainz-connected-server", name = name.as_str(), server = server),
            (Some(name), None) => tr!("settings-listenbrainz-connected", name = name.as_str()),
            (None, _) => tr!("settings-listenbrainz-desc").to_owned(),
        };
        let (mut connect, mut disconnect) = (false, false);
        let typed = !app.listenbrainz_token.trim().is_empty();
        let button = if app.listenbrainz_user.is_some() { tr!("settings-disconnect") } else { tr!("settings-connect") };
        setting_row_buttons(ui, "ListenBrainz", Some(&desc), &[button], |ui| {
            if app.listenbrainz_user.is_some() {
                disconnect = pill(ui, tr!("settings-disconnect"), None, false).clicked();
            } else if busy {
                widgets::loader(ui);
            } else {
                connect = pill(ui, tr!("settings-connect"), None, typed).clicked() && typed;
            }
        });
        // Shown with its row in a search.
        if app.listenbrainz_user.is_none() && filter_hit(&format!("ListenBrainz {desc} {button}")) {
            let resp = super::text_field(ui, tr!("settings-user-token"), &mut app.listenbrainz_token, false, tr!("settings-listenbrainz-token-hint"));
            connect |= typed && !busy && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                ui.hyperlink_to(widgets::ui_text(tr!("settings-listenbrainz-token-link"), theme::regular(12.5), if theme::light() { Color32::from_rgb(0, 102, 204) } else { Color32::from_rgb(62, 166, 255) }), "https://listenbrainz.org/settings/");
            });

            ui.add_space(12.0);
            let resp = super::text_field(ui, tr!("settings-listenbrainz-server"), &mut app.listenbrainz_server, false, tr!("settings-listenbrainz-server-hint"));
            connect |= typed && !busy && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(12.0);
        }
        if connect {
            app.listenbrainz_connect();
        }
        if disconnect {
            app.listenbrainz_sign_out();
        }
        divider(ui);
        setting_row(ui, tr!("settings-stream-deck"), Some(tr!("settings-stream-deck-desc")), |ui| {
            toggle(ui, &mut remote_enabled, tr!("settings-stream-deck"));
        });
        if remote_enabled {
            divider(ui);
            setting_row(ui, tr!("settings-stream-deck-playlists"), Some(tr!("settings-stream-deck-playlists-desc")), |ui| {
                toggle(ui, &mut remote_playlists_enabled, tr!("settings-stream-deck-playlists"));
            });
        }
    });
    app.remote_enabled = remote_enabled;
    app.remote_playlists_enabled = remote_playlists_enabled;
    super::aerilink::settings(app, ui);
}

/// The button a search finds the update status by. "Check now" also while the loader is in its
/// place: the row would vanish from the search at the click.
fn update_button(state: Option<&crate::update::State>) -> &'static str {
    use crate::update::State;
    match state {
        Some(State::Ready { .. }) => tr!("settings-restart-to-update"),
        Some(State::Available { .. }) if !crate::update::flatpak() => tr!("settings-download"),
        _ => tr!("settings-check-now"),
    }
}

/// Settings › Updates.
fn settings_updates(app: &mut App, ui: &mut Ui) {
    let state = app.updater.as_ref().map(|u| u.state());
    let installed = super::updatable();
    let (mut check, mut restart, mut channel) = (false, false, None);
    settings_section(ui, tr!("settings-updates"), None, None, |ui| {
        use crate::update::State;
        let status = if !installed {
            tr!("settings-updates-dev-build").to_owned()
        } else {
            match &state {
                Some(State::Checking) => tr!("settings-checking-for-updates").to_owned(),
                Some(State::UpToDate) => tr!("settings-up-to-date", version = crate::update::current_version()),
                Some(State::Downloading { version, percent }) => tr!("settings-update-downloading", version = version.as_str(), percent = *percent),
                Some(State::Ready { version, .. }) => tr!("settings-update-ready", version = version.as_str()),
                Some(State::Available { version, .. }) => tr!("settings-update-available", version = version.as_str(), step = crate::update::package_step()),
                Some(State::RateLimited { until }) => {
                    let secs = until.saturating_duration_since(std::time::Instant::now()).as_secs();
                    tr!("settings-update-rate-limited", minutes = secs.div_ceil(60).max(1))
                }
                Some(State::Failed(e)) => tr!("settings-update-failed", error = e.to_string()),
                _ => tr!("settings-version", version = crate::update::current_version()),
            }
        };
        let auto_desc = if crate::update::packaged() {
            tr!("settings-automatic-updates-desc-packaged")
        } else {
            tr!("settings-automatic-updates-desc")
        };
        setting_row(ui, tr!("settings-automatic-updates"), Some(auto_desc), |ui| {
            ui.add_enabled_ui(installed, |ui| toggle(ui, &mut app.auto_update, tr!("settings-automatic-updates")));
        });
        divider(ui);
        // A Flatpak gets whichever version Flatpak gives it: there's no channel to pick.
        if !crate::update::flatpak() {
            let desc = tr!("extra-channel-release-desc");
            setting_row(ui, tr!("settings-update-channel"), Some(desc), |ui| {
                ui.add_enabled_ui(installed, |ui| {
                    let btn = dropdown_button(ui, if app.update_nightly { tr!("settings-nightly") } else { tr!("settings-stable") }, 140.0, tr!("settings-update-channel"));
                    widgets::menu_popup(&btn).show(|ui| {
                        widgets::menu_body(ui, 140.0);
                        for (label, nightly) in [(tr!("settings-stable"), false), (tr!("settings-nightly"), true)] {
                            if option_row(ui, label, nightly == app.update_nightly).clicked() {
                                channel = Some(nightly);
                                ui.close();
                            }
                        }
                    });
                });
            });
            divider(ui);
        }
        let button = if installed { update_button(state.as_ref()) } else { "" };
        setting_row_buttons(ui, tr!("settings-status"), Some(&status), &[button], |ui| {
            if !installed {
                return;
            }
            match &state {
                Some(State::Ready { .. }) => restart = pill(ui, tr!("settings-restart-to-update"), Some(icon::SPARKLES), true).clicked(),
                // A Flatpak has nothing to download: Flatpak updates it.
                Some(State::Available { url, .. }) if !crate::update::flatpak() => {
                    if pill(ui, tr!("settings-download"), Some(icon::SPARKLES), true).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                }
                Some(State::Checking | State::Downloading { .. }) => {
                    widgets::loader(ui);
                }
                _ => check = pill(ui, tr!("settings-check-now"), None, false).clicked(),
            }
        });
        // The other kind of Linux install, still there beside this one.
        if let Some((kind, cmd)) = crate::update::other_copy() {
            divider(ui);
            setting_row(ui, tr!("settings-another-copy"), Some(&tr!("settings-another-copy-desc", kind = kind.to_string(), cmd = cmd.to_string())), |_| {});
        }
        // Release notes for the version that's ready, else the one running.
        let (notes_v, ready) = match &state {
            Some(State::Ready { version, .. } | State::Available { version, .. }) => (version.clone(), true),
            _ => (crate::update::current_version(), false),
        };
        if let Some(md) = app.updater.as_ref().and_then(|u| u.notes(&notes_v)).filter(|_| !filtering()) {
            divider(ui);
            let id = egui::Id::unique(("whats-new-open", &notes_v));
            let mut open = ui.data(|d| d.get_temp(id)).unwrap_or(ready);
            ui.add_space(12.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
            let resp = widgets::named(resp, tr!("settings-whats-new")).on_hover_cursor(egui::CursorIcon::PointingHand);
            widgets::icon_at(ui, pos2(rect.left() + 8.0, rect.center().y), if open { icon::CHEVRON_DOWN } else { icon::CHEVRON_RIGHT }, 16.0, theme::text());
            ui.painter().text(pos2(rect.left() + 24.0, rect.center().y), Align2::LEFT_CENTER, tr!("settings-whats-new-in", version = notes_v.to_string()), theme::semibold(14.0), theme::text());
            if resp.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(id, open));
            }
            if open {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.vertical(|ui| {
                        crate::ui::notes::show(ui, &crate::ui::notes::parse(&md), 13.5);
                        ui.add_space(6.0);
                        crate::ui::notes::github_link(ui);
                    });
                });
            }
            ui.add_space(12.0);
        }
    });
    if let Some(nightly) = channel {
        app.update_dismissed = None;
        app.set_update_nightly(nightly);
    }
    if check && let Some(u) = &app.updater {
        app.update_dismissed = None;
        u.check();
    }
    if restart {
        app.restart_to_update(ui.ctx());
    }
}

/// The fixed in-window shortcut rows shown in Settings › Keyboard shortcuts.
/// `mac`: use macOS modifier names (`Cmd`, `Option`) and include the app menu's `Cmd + ,`.
fn shortcut_rows(mac: bool) -> Vec<(&'static str, [&'static str; 3], usize)> {
    let cmd = if mac { tr!("settings-cmd") } else { tr!("settings-ctrl") };
    let alt = if mac { tr!("settings-option") } else { tr!("settings-alt") };
    let one = |what, k| (what, [k, "", ""], 1);
    let two = |what, a, b| (what, [a, b, ""], 2);
    let three = |what, a, b, c| (what, [a, b, c], 3);
    let mut keys = Vec::with_capacity(26);
    keys.extend([
        one(tr!("settings-play-pause"), tr!("settings-space")),
        two(tr!("settings-next-previous-song"), cmd, "→ / ←"),
        two(tr!("settings-next-previous-song"), tr!("settings-shift"), "N / P"),
        two(tr!("settings-volume-up-down"), cmd, "↑ / ↓"),
        one(tr!("settings-shortcut-seek"), "← / →"),
        one(tr!("settings-shortcut-jump"), "0 – 9"),
        one(tr!("settings-shortcut-like"), "+"),
        one(tr!("settings-shortcut-shuffle"), "S"),
    ]);
    if mac {
        // The Mac app menu binds Settings… to Cmd+, so the fixed table shows it once here.
        keys.push(two(tr!("settings-shortcut-open-settings"), cmd, ","));
    }
    keys.extend([
        two(tr!("settings-shortcut-command-palette"), cmd, "K"),
        two(tr!("settings-search"), cmd, "F"),
        three(tr!("settings-shortcut-find-in-list"), cmd, tr!("settings-shift"), "F"),
        one(tr!("settings-shortcut-now-playing"), "N"),
        one(tr!("settings-lyrics-and-now-playing"), "L"),
        one(tr!("settings-shortcut-queue"), "Q"),
        one(tr!("settings-shortcut-full-screen"), "F / F11"),
        one(tr!("settings-shortcut-video-fill"), "Z"),
        // Stays Ctrl+M on macOS too: Cmd+M is Window › Minimize.
        two(tr!("settings-mini-player-on-off"), tr!("settings-ctrl"), "M"),
        two(tr!("settings-back-forward"), alt, "← / →"),
        one(tr!("settings-shortcut-back-forward-mouse"), tr!("settings-side-buttons")),
        if mac { two(tr!("settings-refresh-the-page"), cmd, "R") } else { one(tr!("settings-refresh-the-page"), tr!("settings-f5-ctrl-r")) },
        two(tr!("settings-zoom-in-out"), cmd, "+ / −"),
        two(tr!("settings-shortcut-zoom-reset"), cmd, "0"),
        one(tr!("settings-shortcut-leave"), tr!("settings-esc")),
        two(tr!("settings-shortcut-undo"), cmd, "Z"),
        two(tr!("settings-shortcut-quit"), cmd, "Q"),
    ]);
    keys
}

/// The fixed in-window shortcuts, below the editable ones.
fn settings_shortcuts(ui: &mut Ui) {
    settings_section(ui, tr!("settings-other-keyboard-shortcuts"), None, None, |ui| {
        let keys = shortcut_rows(cfg!(target_os = "macos"));
        for (i, (what, caps, len)) in keys.iter().enumerate() {
            let combo = &caps[..*len];
            if !filter_show(ui, &format!("{what} {}", combo.join(" "))) {
                continue;
            }
            if i > 0 {
                divider(ui);
            }
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, *what, theme::regular(14.0), theme::text());
            let mut x = rect.right();
            for (j, k) in combo.iter().enumerate().rev() {
                x = keycap(ui, pos2(x, rect.center().y), k) - 6.0;
                if j > 0 {
                    let plus = ui.painter().text(pos2(x, rect.center().y), Align2::RIGHT_CENTER, "+", theme::regular(13.0), theme::text_dim());
                    x = plus.left() - 6.0;
                }
            }
        }
    });
}

/// Settings › About.
fn settings_about(app: &mut App, ui: &mut Ui) {
    settings_section(ui, tr!("settings-about"), None, None, |ui| {
        // Text can't be selected in the app: the version for a bug report is copied
        // with the button, or a double-click on the row.
        // The bare version, as the bug report's version field wants it.
        let version = crate::update::build_version();
        // The row only senses hover, so it's no extra Tab stop: the pill is the one for
        // the keyboard and screen readers.
        let (mut copy, mut on_pill) = (false, false);
        let row = setting_row_response(ui, &format!("Aeri {version}"), Some(tr!("settings-about-tagline")), &[tr!("settings-copy")], 210.0, |ui| {
            let p = pill(ui, tr!("settings-copy"), Some(icon::COPY), false);
            (copy, on_pill) = (p.clicked(), p.contains_pointer());
        });
        let twice = row.filter(|r| r.contains_pointer() && !on_pill).is_some_and(|r| {
            r.on_hover_text(tr!("settings-copy-version-tip"));
            let (click, double, now) = ui.input(|i| {
                let p = &i.pointer;
                (p.primary_clicked(), p.button_double_clicked(egui::PointerButton::Primary), i.time)
            });
            let delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
            // Both clicks have to land on the row: a first click that closed a popup over it doesn't count.
            let id = egui::Id::unique("about-version-click");
            let last = ui.data_mut(|d| {
                let last = d.get_temp::<f64>(id);
                if click {
                    d.insert_temp(id, now);
                }
                last
            });
            click && double && last.is_some_and(|t| now - t <= delay)
        });
        if copy || twice {
            ui.ctx().copy_text(version);
            app.toast(tr!("settings-version-copied"));
        }
        divider(ui);
        setting_row_buttons(ui, tr!("settings-log-files"), Some(tr!("settings-log-files-desc")), &[tr!("settings-open")], |ui| {
            if pill(ui, tr!("settings-open"), Some(icon::FOLDER_OPEN), false).clicked() {
                crate::downloads::open_dir(&crate::data_dir());
            }
        });
        for (title, desc) in [
            (tr!("settings-lyrics"), tr!("settings-about-lyrics-sources")),
            (tr!("settings-themes"), tr!("settings-about-themes-credit")),
            (tr!("settings-background"), tr!("settings-about-background-credit")),
            (tr!("settings-fonts-and-icons"), tr!("settings-about-fonts-credit")),
        ] {
            divider(ui);
            setting_row(ui, title, Some(desc), |_| {});
        }
    });
}

/// The last thing on the page: the app icon, its name and its download count.
fn settings_sign_off(app: &mut App, ui: &mut Ui) {
    let downloads = app.updater.as_ref().and_then(|u| u.downloads());
    let text = match downloads {
        // The number for the language to pick its plural by; shown with its separators.
        Some(n) => tr!("settings-downloads-and-counting", count = n, shown = thousands(n)),
        None => tr!("settings-counting-downloads").to_owned(),
    };
    ui.add_space(40.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
    icon_at(ui, crate::appicon::get(app.app_icon), Rect::from_center_size(pos2(rect.center().x, rect.top() + 22.0), vec2(44.0, 44.0)));
    ui.painter().text(pos2(rect.center().x, rect.top() + 58.0), Align2::CENTER_CENTER, "Aeri", theme::bold(17.0), theme::text());
    ui.painter().text(pos2(rect.center().x, rect.top() + 82.0), Align2::CENTER_CENTER, text, theme::regular(13.0), theme::text_dim());
}

/// Settings › Network: the stream fallback, proxy, and connection test.
fn network(app: &mut App, ui: &mut Ui) {
    use crate::proxy::{self, Setting};
    const HIGHLIGHT_SECS: f64 = 3.0;
    let label = tr!("settings-backup-stream");
    setting_row(ui, label, Some(tr!("settings-backup-stream-desc")), |ui| {
        let response = toggle(ui, &mut app.backup_stream, label);
        let now = ui.input(|input| input.time);
        if std::mem::take(&mut app.reveal_backup_setting) {
            response.scroll_to_me(Some(egui::Align::Center));
            response.request_focus();
            app.backup_setting_highlight_until = now + HIGHLIGHT_SECS;
        }
        let remaining = app.backup_setting_highlight_until - now;
        if remaining > 0.0 {
            let elapsed = (HIGHLIGHT_SECS - remaining) as f32;
            let pulse = 0.5 + 0.5 * (elapsed * std::f32::consts::TAU).cos();
            let fade = (remaining / theme::secs(0.25)).min(1.0) as f32;
            let color = theme::with_alpha(app.accent_color(), (0.2 + 0.8 * pulse) * fade);
            let stroke = egui::Stroke::new(2.0, color);
            ui.painter().rect_stroke(response.rect.expand(4.0), response.rect.height() / 2.0 + 4.0, stroke, egui::StrokeKind::Outside);
            ui.ctx().request_repaint();
        }
        if response.changed() {
            app.backend.set_backup_stream(app.backup_stream);
        }
    });
    divider(ui);
    let same = |a: &Setting, b: &Setting| std::mem::discriminant(a) == std::mem::discriminant(b);
    let mut pick = None;
    setting_row(ui, tr!("settings-proxy"), Some(tr!("settings-proxy-desc")), |ui| {
        let btn = dropdown_button(ui, app.proxy_mode.label(), 220.0, tr!("settings-proxy"));
        widgets::menu_popup(&btn).show(|ui| {
            widgets::menu_body(ui, 220.0);
            for s in [Setting::System, Setting::Off, Setting::Custom(String::new())] {
                if option_row(ui, s.label(), same(&s, &app.proxy_mode)).clicked() {
                    pick = Some(s);
                    ui.close();
                }
            }
        });
    });
    if let Some(s) = pick {
        app.proxy_error = None;
        *app.proxy_test.lock().unwrap() = None;
        app.proxy_mode = s.clone();
        // System and Off take effect as picked; a custom address once it's saved.
        if !matches!(s, Setting::Custom(_)) {
            match proxy::save(app.backend.data_dir(), &s) {
                Ok(()) => app.proxy_saved = s,
                Err(e) => app.proxy_error = Some(format!("{e:#}")),
            }
        }
    }
    match &app.proxy_mode {
        Setting::System => {
            divider(ui);
            // Read from the registry: every couple of seconds, not every frame.
            let now = ui.input(|i| i.time);
            let id = egui::Id::unique("windows-proxy-desc");
            let cached = ui.data(|d| d.get_temp::<(f64, String)>(id)).filter(|(at, _)| now - at < 2.0);
            let desc = match cached {
                Some((_, desc)) => desc,
                None => {
                    let desc = match (proxy::system(), cfg!(windows)) {
                        (Some(p), true) => tr!("settings-proxy-windows-uses", proxy = proxy::redact(&p)),
                        (None, true) => tr!("settings-proxy-windows-none").to_owned(),
                        (Some(p), false) => tr!("settings-proxy-environment-sets", proxy = proxy::redact(&p)),
                        (None, false) => tr!("settings-proxy-environment-none").to_owned(),
                    };
                    ui.data_mut(|d| d.insert_temp(id, (now, desc.clone())));
                    desc
                }
            };
            setting_row(ui, if cfg!(windows) { tr!("settings-windows-proxy") } else { tr!("settings-system-proxy") }, Some(&desc), |_| {});
        }
        Setting::Custom(_) if !filter_hit(tr!("settings-proxy-address")) => {}
        Setting::Custom(_) => {
            divider(ui);
            ui.add_space(12.0);
            super::text_field(ui, tr!("settings-address"), &mut app.proxy_url, false, "http://127.0.0.1:8080 or socks5://user:pass@host:1080");
            ui.add_space(10.0);
            let custom = Setting::Custom(app.proxy_url.trim().to_owned());
            let saved = app.proxy_saved == custom;
            let mut save = false;
            ui.horizontal(|ui| {
                save = pill(ui, if saved { tr!("settings-saved") } else { tr!("settings-save") }, None, !saved).clicked() && !saved;
                ui.add_space(8.0);
                let note = if cfg!(windows) { tr!("settings-proxy-password-note") } else { tr!("settings-proxy-password-note-system") };
                widgets::note(ui, note, theme::regular(12.5), theme::text_dim());
            });
            if save {
                match proxy::save(app.backend.data_dir(), &custom) {
                    Ok(()) => {
                        app.proxy_saved = custom;
                        app.proxy_error = None;
                    }
                    Err(e) => app.proxy_error = Some(format!("{e:#}")),
                }
            }
            ui.add_space(12.0);
        }
        Setting::Off => {}
    }
    if let Some(e) = &app.proxy_error {
        ui.label(RichText::new(e).font(theme::regular(12.5)).color(theme::RED));
        ui.add_space(8.0);
    }
    divider(ui);
    let same_dns = |a: &crate::dns::Setting, b: &crate::dns::Setting| std::mem::discriminant(a) == std::mem::discriminant(b);
    let mut pick_dns = None;
    let dns_desc = if cfg!(target_os = "macos") { tr!("settings-dns-desc-macos") } else { tr!("settings-dns-desc") };
    setting_row(ui, tr!("settings-dns"), Some(dns_desc), |ui| {
        let btn = dropdown_button(ui, app.dns_mode.label(), 220.0, tr!("settings-dns"));
        widgets::menu_popup(&btn).show(|ui| {
            widgets::menu_body(ui, 220.0);
            for s in crate::dns::Setting::choices() {
                if option_row(ui, s.label(), same_dns(&s, &app.dns_mode)).clicked() {
                    pick_dns = Some(s);
                    ui.close();
                }
            }
        });
    });
    if let Some(s) = pick_dns {
        app.dns_error = None;
        *app.proxy_test.lock().unwrap() = None;
        app.dns_mode = s.clone();
        if !matches!(s, crate::dns::Setting::Custom(_)) {
            match crate::dns::save(app.backend.data_dir(), &s) {
                Ok(()) => app.dns_saved = s,
                Err(e) => app.dns_error = Some(format!("{e:#}")),
            }
        }
    }
    if matches!(app.dns_mode, crate::dns::Setting::Custom(_)) && filter_hit(tr!("settings-dns-address")) {
        divider(ui);
        ui.add_space(12.0);
        super::text_field(ui, tr!("settings-dns-address"), &mut app.dns_url, false, "https://cloudflare-dns.com/dns-query");
        ui.add_space(10.0);
        let custom = crate::dns::Setting::Custom(app.dns_url.trim().to_owned());
        let saved = app.dns_saved == custom;
        let mut save = false;
        ui.horizontal(|ui| {
            save = pill(ui, if saved { tr!("settings-saved") } else { tr!("settings-save") }, None, !saved).clicked() && !saved;
            ui.add_space(8.0);
            widgets::note(ui, tr!("settings-dns-custom-note"), theme::regular(12.5), theme::text_dim());
        });
        if save {
            match crate::dns::save(app.backend.data_dir(), &custom) {
                Ok(()) => {
                    app.dns_saved = custom;
                    app.dns_error = None;
                }
                Err(e) => app.dns_error = Some(format!("{e:#}")),
            }
        }
        ui.add_space(12.0);
    }
    if let Some(e) = &app.dns_error {
        ui.label(RichText::new(e).font(theme::regular(12.5)).color(theme::RED));
        ui.add_space(8.0);
    }
    divider(ui);
    let result = app.proxy_test.lock().unwrap().clone();
    let desc = match &result {
        Some(Some((_, msg))) => msg.clone(),
        Some(None) => tr!("settings-checking").to_owned(),
        None => tr!("settings-proxy-test-desc").to_owned(),
    };
    setting_row_buttons(ui, tr!("settings-test-connection"), Some(&desc), &[tr!("settings-test")], |ui| {
        if matches!(result, Some(None)) {
            widgets::loader(ui);
        } else if pill(ui, tr!("settings-test"), None, false).clicked() {
            let s = match &app.proxy_mode {
                Setting::Custom(_) => Setting::Custom(app.proxy_url.trim().to_owned()),
                other => other.clone(),
            };
            let d = match &app.dns_mode {
                crate::dns::Setting::Custom(_) => crate::dns::Setting::Custom(app.dns_url.trim().to_owned()),
                other => other.clone(),
            };
            let (slot, b) = (app.proxy_test.clone(), app.backend.clone());
            *slot.lock().unwrap() = Some(None);
            app.backend.spawn(async move {
                let out = match proxy::test(&s, &d).await {
                    Ok(t) => (true, tr!("settings-test-working", ms = t.as_millis() as u64)),
                    Err(e) => (false, tr!("settings-test-failed", error = format!("{e:#}"))),
                };
                *slot.lock().unwrap() = Some(Some(out));
                b.wake();
            });
        }
    });
}

/// The icon picker: a tile per icon in even rows, five across (two when that's too tight).
fn app_icons(app: &mut App, ui: &mut Ui) {
    let gap = 12.0;
    let avail = ui.available_width();
    let cols = if avail + gap >= 5.0 * (92.0 + gap) { 5.0 } else { 2.0 };
    let w = ((avail + gap) / cols - gap).floor();
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        ui.horizontal_wrapped(|ui| {
            for v in crate::appicon::ALL {
                if app_icon_tile(ui, v, w, app.app_icon == v.id, app.accent_color()).clicked() {
                    picked = Some(v.id);
                }
            }
        });
    });
    if let Some(id) = picked {
        app.set_app_icon(ui.ctx(), id);
    }
}

fn app_icon_tile(ui: &mut Ui, v: &crate::appicon::Variant, w: f32, selected: bool, accent: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 112.0), Sense::click());
    let resp = named(resp, &tr!("settings-app-icon-named", name = v.name())).on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.2);
    let painter = ui.painter();
    painter.rect_filled(rect, theme::corner(12.0), theme::glass(0.03 + 0.04 * h).lerp_to_gamma(theme::with_alpha(accent, 0.14), s));
    let ring = theme::glass(0.06).lerp_to_gamma(accent, s);
    painter.rect_stroke(rect, theme::corner(12.0), egui::Stroke::new(2.0, ring), egui::StrokeKind::Inside);
    icon_at(ui, v, Rect::from_center_size(pos2(rect.center().x, rect.top() + 46.0), Vec2::splat(56.0)));
    // Narrow tiles get a smaller label so "YouTube Music" still fits.
    let font = theme::semibold(if w >= 108.0 { 13.0 } else { 12.0 });
    let label = widgets::galley(ui, v.name(), font.clone(), theme::text(), w - 8.0);
    widgets::text_at(ui, pos2(rect.center().x - label.size().x / 2.0, rect.top() + 84.0), v.name(), font, theme::text(), w - 8.0);
    resp
}

/// The chosen icon on a dark taskbar, as a running app (24 px) and in the tray (16 px).
fn icon_preview(ui: &mut Ui, v: &crate::appicon::Variant) {
    let (rect, _) = ui.allocate_exact_size(vec2(236.0, 48.0), Sense::hover());
    let rect = Rect::from_min_size(pos2(ui.max_rect().right() - 236.0, rect.top()), rect.size());
    let painter = ui.painter();
    painter.rect(rect, 10.0, Color32::from_rgb(28, 28, 28), egui::Stroke::new(1.0, Color32::from_white_alpha(18)), egui::StrokeKind::Inside);
    let mut x = rect.left() + 12.0;
    for c in [Color32::from_rgb(58, 123, 213), Color32::from_rgb(242, 179, 61)] {
        painter.rect_filled(Rect::from_center_size(pos2(x + 18.0, rect.center().y), Vec2::splat(20.0)), 4.0, c);
        x += 42.0;
    }
    let app = Rect::from_center_size(pos2(x + 20.0, rect.center().y), Vec2::splat(40.0));
    painter.rect_filled(app, theme::corner(6.0), Color32::from_white_alpha(18));
    icon_at(ui, v, Rect::from_center_size(app.center() - vec2(0.0, 3.0), Vec2::splat(24.0)));
    painter.rect_filled(Rect::from_center_size(pos2(app.center().x, app.bottom() - 5.0), vec2(14.0, 3.0)), 2.0, Color32::from_rgb(108, 180, 255));
    x = app.right() + 10.0;
    painter.vline(x, Rect::from_center_size(rect.center(), vec2(1.0, 24.0)).y_range(), egui::Stroke::new(1.0, Color32::from_white_alpha(30)));
    icon_at(ui, v, Rect::from_center_size(pos2(x + 20.0, rect.center().y), Vec2::splat(16.0)));
    painter.text(pos2(x + 38.0, rect.center().y), Align2::LEFT_CENTER, "9:41 PM", theme::regular(12.0), Color32::from_gray(230));
}

/// Paint `v` into `rect`, from the ICO entry that fits its size in physical pixels.
pub(super) fn icon_at(ui: &Ui, v: &crate::appicon::Variant, rect: Rect) {
    let px = (rect.width() * ui.ctx().pixels_per_point()).ceil() as u32;
    // A texture per entry, not per size asked for: zooming mostly lands on the same entry.
    let w = v.entry_width(px);
    let key = egui::Id::unique(("app-icon", v.id, w));
    let tex = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(key)).or_else(|| {
        let img = v.pixels(px)?;
        let image = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
        let tex = ui.ctx().load_texture(format!("app-icon-{}-{w}", v.id), image, egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        Some(tex)
    });
    if let Some(tex) = tex {
        ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// A font setting: its default, a bundled face, or one installed on this PC.
/// Returns the new choice ("" for `default`, the font it falls back to). `latin_only`
/// leaves out installed fonts without Latin letters.
fn font_picker(ui: &mut Ui, current: &str, label: &str, default: &str, latin_only: bool) -> Option<String> {
    let btn = dropdown_button(ui, if current.is_empty() { default } else { current }, 220.0, label);
    let just_opened = btn.clicked();
    let mut picked = None;
    widgets::menu_popup(&btn).show(|ui| {
        widgets::menu_body(ui, 220.0);
        dropdown_list(ui, 360.0, |ui| {
            let mut row = |ui: &mut Ui, label: &str, value: &str| {
                let on = current.eq_ignore_ascii_case(value);
                let r = option_row(ui, label, on);
                if on && just_opened {
                    r.scroll_to_me(Some(egui::Align::Center));
                }
                if r.clicked() {
                    picked = Some(value.to_owned());
                    ui.close();
                }
            };
            row(ui, default, "");
            for name in theme::BUNDLED_FONTS {
                row(ui, name, name);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                widgets::note(ui, tr!("settings-installed-on-this-pc"), theme::semibold(12.0), theme::text_faint());
            });
            ui.add_space(4.0);
            let ctx = ui.ctx().clone();
            match theme::installed_fonts(move || ctx.request_repaint()) {
                Some(fonts) => {
                    for f in fonts.iter().filter(|f| f.latin || !latin_only) {
                        row(ui, &f.name, &f.name);
                    }
                }
                None => {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        widgets::note(ui, tr!("settings-looking-for-fonts"), theme::regular(13.0), theme::text_dim());
                    });
                }
            }
        });
    });
    picked.filter(|p| *p != current)
}

/// The output device that follows the system's choice. On Linux that's ALSA's default,
/// which plays through PipeWire or PulseAudio where they run.
fn system_default() -> &'static str {
    if cfg!(windows) { tr!("settings-windows-default") } else { tr!("settings-system-default") }
}

/// Where the music plays, by name: the phone's, the sound card's or the speakers', saying so
/// if they're not there. Speakers are found in the background, so this is read afresh.
pub(super) fn destination_label(app: &App) -> String {
    use crate::destination::{self, Destination};
    if let Some(phone) = app.phone_place() {
        return phone.name;
    }
    match &app.destination {
        Destination::Local(None) => system_default().to_owned(),
        Destination::Local(Some(id)) => card_label(id, &app.destination_name, &app.output_devices).unwrap_or_else(|missing| missing),
        Destination::Remote { members, .. } => match destination::find_all(members) {
            Some(found) => found.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", "),
            None => not_connected(&app.destination_name),
        },
    }
}

/// A sound card by name: as `devices` lists it, or as `saved` while nothing could be
/// listed. `Err` is the name saying it isn't connected, as Play on shows it.
pub(super) fn card_label(id: &str, saved: &str, devices: &[crate::audio::OutputDevice]) -> Result<String, String> {
    match devices.iter().find(|d| d.id == id) {
        Some(d) => Ok(d.name.clone()),
        None if devices.is_empty() => Ok(saved.to_owned()),
        None => Err(not_connected(saved)),
    }
}

/// `name`, saying it isn't connected.
fn not_connected(name: &str) -> String {
    tr!("settings-not-connected", name = if name.is_empty() { "?" } else { name })
}

fn play_on_picker(app: &mut App, ui: &mut Ui) {
    let btn = dropdown_button(ui, &destination_label(app), 210.0, tr!("settings-output-device"));
    let popup = widgets::menu_popup(&btn);
    play_on_menu(app, btn.clicked(), popup, 340.0);
}

/// "Play on", in `popup` (`opened` this frame): this computer's sound cards, the paired
/// phones, then speakers on the network. For Settings › Playback and the player bar's button.
pub(super) fn play_on_menu(app: &mut App, opened: bool, popup: egui::Popup, width: f32) {
    use super::aerilink::PhoneIs;
    use crate::destination::{self, Destination};
    // Listed when opened, so a device that just connected shows up. Only then: the player
    // bar draws this every frame, and listing asks the system each time.
    // When speakers began to be looked for, to say so for a while: they answer in seconds.
    let since = egui::Id::unique("play-on-looking");
    if opened {
        let card = match &app.destination {
            Destination::Local(id) => id.as_deref(),
            Destination::Remote { .. } => None,
        };
        app.output_devices = crate::audio::output_devices_filtered(card, app.hide_disconnected_outputs);
        destination::discover();
        // The time first: reading it inside `data_mut` would wait on the lock it holds.
        let now = popup.ctx().input(|i| i.time);
        popup.ctx().data_mut(|d| d.insert_temp(since, now));
    }
    let mut pick: Option<(Destination, String)> = None;
    // It stays open on a pick, to watch the speaker or phone connect or pick again.
    popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        // Speakers turn up as they answer, and connect a while after they're picked.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        app.speakers_wanted = Some(std::time::Instant::now());
        widgets::menu_body(ui, width);
        // As tall as what's in it: it scrolls only past what the window has room for.
        let room = (ui.ctx().content_rect().height() - 140.0).max(200.0);
        // A popup has 400 points otherwise.
        ui.set_max_height(room);
        dropdown_list(ui, room, |ui| {
            let phones = app.phone_places();
            // The music's on a phone, or on its way there: the destination is only what it comes
            // back to, so nothing else is picked meanwhile.
            let here = phones.iter().all(|p| matches!(p.is, PhoneIs::NotIt));
            super::nowplaying::menu_caption(ui, tr!("settings-this-computer"));
            let speaker = Some(theme::icon::MONITOR_SPEAKER);
            // A sound card plays at once: nothing to watch, so the menu closes as it did.
            if option_row_marked(ui, system_default(), speaker, None, here && app.destination == Destination::Local(None)).clicked() {
                pick = Some((Destination::Local(None), String::new()));
                ui.close();
            }
            for d in &app.output_devices {
                if option_row_marked(ui, &d.name, speaker, None, here && app.destination == Destination::Local(Some(d.id.clone()))).clicked() {
                    pick = Some((Destination::Local(Some(d.id.clone())), d.name.clone()));
                    ui.close();
                }
            }
            if !phones.is_empty() {
                widgets::menu_divider(ui);
                super::nowplaying::menu_caption(ui, tr!("settings-link-your-phone"));
                for phone in &phones {
                    // Nothing to do on the one that's picked.
                    if phone_row(ui, phone).clicked()
                        && matches!(phone.is, PhoneIs::NotIt)
                        && let Some(to) = phone.to
                    {
                        app.move_to_phone(to, &phone.name);
                    }
                }
            }
            widgets::menu_divider(ui);
            super::nowplaying::menu_caption(ui, tr!("settings-on-your-network"));
            // Speakers need the network looked over, which Windows' firewall asks about:
            // only once it's asked for. The menu stays open for them to turn up. It's the
            // setting in Settings › Playback, so it stays on: its switch turns it off here too.
            let hint = (!app.local_network).then(|| tr!("settings-local-network-hint"));
            if switch_row(ui, theme::icon::AIRPLAY, &mut app.local_network, tr!("settings-local-network"), hint).changed() {
                app.set_local_network();
                if app.local_network {
                    let now = ui.input(|i| i.time);
                    ui.data_mut(|d| d.insert_temp(since, now));
                }
            }
            if !app.local_network {
                return;
            }
            let found = destination::receivers();
            let state = app.audio.remote_state();
            for r in &found {
                if speaker_row(ui, r, here && r.ids().any(|id| app.destination.has(id)), &state).clicked() {
                    pick = Some((Destination::speaker(r), r.name.clone()));
                }
            }
            // Looking, for `LOOKING` after it's opened; then nothing, or that there's none.
            const LOOKING: f64 = 8.0;
            let now = ui.input(|i| i.time);
            let looking = ui.data(|d| d.get_temp::<f64>(since)).is_some_and(|t| now - t < LOOKING);
            let note = match (looking, found.is_empty()) {
                (true, true) => Some(tr!("settings-airplay-searching")),
                (true, false) => Some(tr!("settings-speakers-searching-more")),
                (false, true) => Some(tr!("settings-speakers-none")),
                (false, false) => None,
            };
            if let Some(note) = note {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                if looking {
                    spinner(ui, pos2(r.left() + 20.0, r.center().y), 5.0, theme::text_faint());
                }
                widgets::text_at(ui, pos2(r.left() + 38.0, r.center().y - 8.0), note, theme::regular(13.0), theme::text_faint(), r.width() - 50.0);
            }
        });
    });
    if let Some((to, name)) = pick {
        app.set_destination(to, name);
    }
}

/// The sound cards a pin's picker offers: all but the one the other pin has, as two pins
/// on one card would switch nowhere.
fn pin_choices<'a>(devices: &'a [crate::audio::OutputDevice], other: Option<&super::Pin>) -> impl Iterator<Item = &'a crate::audio::OutputDevice> {
    let other = other.map(|(to, _)| to.clone());
    devices.iter().filter(move |d| other.as_ref().is_none_or(|o| *o != crate::destination::Destination::Local(Some(d.id.clone()))))
}

/// Which of the two pins a picker edits.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    A,
    B,
}

/// The picker for a pinned device (Settings > Playback): the sound cards alone, and
/// nothing pinned to unpin. The switch shortcut (Settings > Keyboard shortcuts) jumps
/// between the two pins.
fn pinned_device_picker(app: &mut App, ui: &mut Ui, slot: Slot) {
    use crate::destination::Destination;
    let (picked, other) = match slot {
        Slot::A => (&app.pinned_a, &app.pinned_b),
        Slot::B => (&app.pinned_b, &app.pinned_a),
    };
    let label = match slot {
        Slot::A => tr!("settings-pin-a"),
        Slot::B => tr!("settings-pin-b"),
    };
    let current = match picked {
        None => tr!("settings-pin-none").to_owned(),
        Some((Destination::Local(Some(id)), name)) => card_label(id, name, &app.pin_devices).unwrap_or_else(|missing| missing),
        Some((_, name)) => name.clone(),
    };
    let btn = dropdown_button(ui, &current, 160.0, label);
    if btn.clicked() {
        // Listed around this pin, so on Linux the way ALSA plays it is the one offered.
        let card = match picked {
            Some((Destination::Local(id), _)) => id.as_deref(),
            _ => None,
        };
        app.pin_devices = crate::audio::output_devices_filtered(card, app.hide_disconnected_outputs);
    }
    let mut pick: Option<Option<(Destination, String)>> = None;
    widgets::menu_popup(&btn).show(|ui| {
        widgets::menu_body(ui, 300.0);
        dropdown_list(ui, 300.0, |ui| {
            if option_row(ui, tr!("settings-pin-none"), picked.is_none()).clicked() {
                pick = Some(None);
                ui.close();
            }
            for d in pin_choices(&app.pin_devices, other.as_ref()) {
                let checked = picked.as_ref().is_some_and(|(cur, _)| *cur == Destination::Local(Some(d.id.clone())));
                if option_row(ui, &d.name, checked).clicked() {
                    pick = Some(Some((Destination::Local(Some(d.id.clone())), d.name.clone())));
                    ui.close();
                }
            }
        });
    });
    if let Some(pick) = pick {
        match slot {
            Slot::A => app.pinned_a = pick,
            Slot::B => app.pinned_b = pick,
        }
    }
}

/// A small circle going round, for something on its way.
fn spinner(ui: &Ui, center: egui::Pos2, radius: f32, color: egui::Color32) {
    let a = ui.input(|i| i.time) as f32 * 6.0;
    let points = (0..16).map(|i| {
        let t = a + i as f32 * 0.28;
        center + vec2(t.cos(), t.sin()) * radius
    });
    ui.painter().add(egui::Shape::line(points.collect(), egui::Stroke::new(1.5, color)));
    // Fifteen updates per second keep the spinner legible without extra layout work.
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(66));
}

/// On the row picked in "Play on": a check, or a spinner while it's still `coming`.
fn picked_mark(ui: &Ui, center: egui::Pos2, coming: bool) {
    if coming {
        spinner(ui, center, 6.0, theme::text());
    } else {
        widgets::icon_at(ui, center, theme::icon::CHECK, 15.0, theme::text());
    }
}

/// A speaker on the network in "Play on": its kind's icon, its name and kind, and on the
/// one picked a check, a spinner while it connects, or why it isn't playing under it.
fn speaker_row(ui: &mut Ui, r: &crate::destination::Receiver, selected: bool, state: &crate::audio::RemoteState) -> egui::Response {
    use crate::audio::RemoteState;
    let why = match state {
        RemoteState::Failed(why) if selected => Some(why.as_str()),
        _ => None,
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if why.is_some() { 52.0 } else { 34.0 }), Sense::click());
    let resp = widgets::named(resp, &r.name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    if h > 0.0 || selected {
        ui.painter().rect_filled(rect, theme::menu_item_radius(), theme::glass(0.05 * selected as u8 as f32 + 0.08 * h));
    }
    let kind = r.best();
    let y = rect.top() + 17.0;
    let x = rect.left() + 38.0;
    widgets::icon_at(ui, pos2(rect.left() + 20.0, y), kind.icon(), 15.0, theme::text_dim());
    let label = ui.painter().layout_no_wrap(kind.label().to_owned(), theme::regular(12.0), theme::text_faint());
    // At the edge, leaving room for the check only on the row that has it.
    let label_x = rect.right() - if selected { 36.0 } else { 12.0 } - label.size().x;
    ui.painter().galley(pos2(label_x, y - label.size().y / 2.0), label, theme::text_faint());
    let font = if selected { theme::semibold(14.0) } else { theme::regular(14.0) };
    widgets::text_at_elided(ui, pos2(x, y - 9.0), &r.name, font, theme::text(), label_x - 10.0 - x);
    if selected {
        picked_mark(ui, pos2(rect.right() - 16.0, y), *state == RemoteState::Connecting);
    }
    if let Some(why) = why {
        widgets::text_at_elided(ui, pos2(x, y + 10.0), why, theme::regular(12.0), theme::text_dim(), rect.right() - 16.0 - x);
    }
    resp
}

/// A paired phone in "Play on": as the other rows, and on the one picked a check, or a spinner
/// while the music is on its way there or its connection is lost. Dimmed when it can't be
/// picked now, with what to do about it under it if it isn't connected.
fn phone_row(ui: &mut Ui, phone: &super::aerilink::PhonePlace) -> egui::Response {
    use super::aerilink::PhoneIs;
    let selected = !matches!(phone.is, PhoneIs::NotIt);
    let on = selected || phone.to.is_some();
    let note = match phone.is {
        PhoneIs::Reconnecting => Some(tr!("settings-link-reconnecting")),
        PhoneIs::NotIt if !phone.here => Some(tr!("settings-link-open-there")),
        _ => None,
    };
    let sense = if on { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if note.is_some() { 52.0 } else { 34.0 }), sense);
    let mut resp = widgets::named(resp, &phone.name);
    if on {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        if h > 0.0 || selected {
            ui.painter().rect_filled(rect, theme::menu_item_radius(), theme::glass(0.05 * selected as u8 as f32 + 0.08 * h));
        }
    }
    let (icon, text) = if on { (theme::text_dim(), theme::text()) } else { (theme::text_faint(), theme::text_faint()) };
    let y = rect.top() + 17.0;
    let x = rect.left() + 38.0;
    phone_icon(ui, pos2(rect.left() + 20.0, y), 15.0, icon);
    let font = if selected { theme::semibold(14.0) } else { theme::regular(14.0) };
    widgets::text_at_elided(ui, pos2(x, y - 9.0), &phone.name, font, text, rect.right() - if selected { 36.0 } else { 16.0 } - x);
    if selected {
        picked_mark(ui, pos2(rect.right() - 16.0, y), !matches!(phone.is, PhoneIs::Place));
    }
    if let Some(note) = note {
        widgets::text_at_elided(ui, pos2(x, y + 10.0), note, theme::regular(12.0), theme::text_faint(), rect.right() - 16.0 - x);
    }
    resp
}

/// Lucide's "smartphone", which isn't in the font's subset, as large as one of the font's
/// icons at `size`.
pub(super) fn phone_icon(ui: &Ui, center: egui::Pos2, size: f32, color: Color32) {
    let unit = size / 24.0;
    let body = Rect::from_center_size(center, vec2(14.0, 20.0) * unit);
    ui.painter().rect_stroke(body, 2.0 * unit, egui::Stroke::new(2.0 * unit, color), egui::StrokeKind::Middle);
    ui.painter().circle_filled(center + vec2(0.0, 6.0 * unit), 1.2 * unit, color);
}

/// A menu row with a switch at its end, and `hint` under its label: a click anywhere on it
/// turns `on` over. One control; the switch is only drawn, as in the lyrics menu's.
pub(super) fn switch_row(ui: &mut Ui, mark: char, on: &mut bool, label: &str, hint: Option<&str>) -> egui::Response {
    // The label and hint wrap: in some languages they don't fit on one line beside the switch.
    let w = ui.available_width();
    let label_g = ui.painter().layout(label.to_owned(), theme::regular(14.0), theme::text(), w - 89.0);
    let hint_g = hint.map(|h| ui.painter().layout(h.to_owned(), theme::regular(12.0), theme::text_faint(), w - 50.0));
    let height = 16.0 + label_g.size().y + hint_g.as_ref().map_or(0.0, |g| 1.0 + g.size().y);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height.max(34.0)), Sense::click());
    let mut resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), value, label));
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    if h > 0.0 {
        ui.painter().rect_filled(rect, theme::menu_item_radius(), theme::glass(0.08 * h));
    }
    paint_switch(ui, &resp, Rect::from_center_size(pos2(rect.right() - 27.0, rect.top() + 17.0), vec2(32.0, 18.0)), value);
    let x = rect.left() + 38.0;
    widgets::icon_at(ui, pos2(rect.left() + 20.0, rect.top() + 17.0), mark, 15.0, theme::text_dim());
    let label_h = label_g.size().y;
    ui.painter().galley(pos2(x, rect.top() + 8.0), label_g, theme::text());
    if let Some(g) = hint_g {
        ui.painter().galley(pos2(x, rect.top() + 9.0 + label_h), g, theme::text_faint());
    }
    resp
}

/// A menu row's switch at `track`, for the row `resp`.
pub(super) fn paint_switch(ui: &Ui, resp: &egui::Response, track: Rect, on: bool) {
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let t = theme::anim_bool(ui.ctx(), resp.id.with("t"), on, 0.16);
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    ui.painter().rect_filled(track, 9.0, theme::lerp_color(theme::glass(0.16 + 0.06 * h), accent, t));
    ui.painter().circle_filled(pos2(egui::lerp(track.left() + 9.0..=track.right() - 9.0, t), track.center().y), 7.0, if t < 0.5 { Color32::WHITE } else { knob_on(accent) });
}

/// A switched-on switch's knob: on a pale accent a white one would vanish into its track.
fn knob_on(accent: Color32) -> Color32 {
    let pale = accent.r() as u32 + accent.g() as u32 + accent.b() as u32 > 620;
    if pale { Color32::from_gray(24) } else { Color32::WHITE }
}

/// An equalizer preset's name (`eq::PRESETS`'), in the app's language.
fn eq_preset_label(name: &'static str) -> &'static str {
    eq_preset_message(name).unwrap_or(name)
}

fn eq_preset_message(name: &str) -> Option<&'static str> {
    Some(match name {
        "Flat" => tr!("settings-eq-flat"),
        "Bass boost" => tr!("settings-eq-bass-boost"),
        "Treble boost" => tr!("settings-eq-treble-boost"),
        "Vocal" => tr!("settings-eq-vocal"),
        "Rock" => tr!("settings-eq-rock"),
        "Pop" => tr!("settings-eq-pop"),
        "Electronic" => tr!("settings-eq-electronic"),
        "Acoustic" => tr!("settings-eq-acoustic"),
        "Classical" => tr!("settings-eq-classical"),
        "Late night" => tr!("settings-eq-late-night"),
        _ => return None,
    })
}

/// Settings › Playback › Equalizer.
fn settings_equalizer(app: &mut App, ui: &mut Ui) {
    use crate::audio::eq;
    settings_section(ui, tr!("settings-equalizer"), None, None, |ui| {
        setting_row(ui, tr!("settings-equalizer"), Some(tr!("settings-equalizer-desc")), |ui| {
            if toggle(ui, &mut app.eq_on, tr!("settings-equalizer")).changed() {
                app.set_eq();
            }
        });
        // Whether the equalizer is on or off: off can be what the song is to have.
        divider(ui);
        remember_song_row(app, ui);
        ui.add_enabled_ui(app.eq_on, |ui| {
            divider(ui);
            setting_row(ui, tr!("settings-preset"), None, |ui| {
                let btn = dropdown_button(ui, eq::preset_name(&app.eq_gains).map_or(tr!("settings-custom"), eq_preset_label), 180.0, tr!("settings-equalizer-preset"));
                let mut pick = None;
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 200.0);
                    dropdown_list(ui, 380.0, |ui| {
                        for (name, gains) in &eq::PRESETS {
                            if option_row(ui, eq_preset_label(name), app.eq_gains == *gains).clicked() {
                                pick = Some(*gains);
                                ui.close();
                            }
                        }
                    });
                });
                if let Some(g) = pick {
                    app.eq_gains = g;
                    app.set_eq();
                }
            });
            if filter_show(ui, tr!("settings-equalizer-search-words")) {
                divider(ui);
                if eq_bands(ui, &mut app.eq_gains) {
                    app.set_eq();
                }
            }
            divider(ui);
            setting_row(ui, tr!("settings-prevent-clipping"), Some(tr!("settings-prevent-clipping-desc")), |ui| {
                if toggle(ui, &mut app.eq_no_clip, tr!("settings-prevent-clipping")).changed() {
                    app.set_eq();
                }
            });
        });
    });
}

fn settings_tempo(app: &mut App, ui: &mut Ui) {
    let unused = tempo_unused(app.jam.active(), app.phone_plays());
    settings_section(ui, tr!("settings-playback-speed"), None, unused, |ui| {
        setting_row(ui, tr!("settings-playback-speed"), Some(tr!("settings-playback-speed-desc")), |ui| {
            toggle(ui, &mut app.tempo_on, tr!("settings-playback-speed"));
        });
        ui.add_enabled_ui(app.tempo_on && unused.is_none(), |ui| {
            use crate::audio::tempo::{MAX_SPEED, MIN_SPEED};
            divider(ui);
            setting_row_wide(ui, tr!("settings-speed"), None, SLIDER_W, |ui| {
                // An episode plays at the podcast speed, in the row below: this one stays the songs'.
                let aside = if crate::ytm::podcasts() { app.song_sound.songs_speed_aside() } else { None };
                step_slider(ui, aside.unwrap_or(&mut app.speed), (MIN_SPEED, MAX_SPEED, 0.05), Some(1.0), times, tr!("settings-speed"));
            });
            if crate::ytm::podcasts() {
                divider(ui);
                setting_row_wide(ui, tr!("settings-podcast-speed"), Some(tr!("settings-podcast-speed-desc")), SLIDER_W, |ui| {
                    let mut speed = app.podcast_speed();
                    if step_slider(ui, &mut speed, (MIN_SPEED, MAX_SPEED, 0.05), Some(1.0), times, tr!("settings-podcast-speed")).changed() {
                        app.set_podcast_speed(speed);
                    }
                });
            }
            divider(ui);
            setting_row(ui, tr!("settings-keep-pitch"), Some(tr!("settings-keep-pitch-desc")), |ui| {
                let mut keep = app.sound().tempo.keeps_pitch();
                if toggle(ui, &mut keep, tr!("settings-keep-pitch")).changed() {
                    (app.keep_pitch, app.pitch_follows) = (keep, false);
                }
            });
            divider(ui);
            setting_row_wide(ui, tr!("settings-transpose"), Some(tr!("settings-transpose-desc")), SLIDER_W, |ui| {
                let mut v = app.transpose as f32;
                let max = crate::audio::tempo::MAX_SEMITONES as f32;
                step_slider(ui, &mut v, (-max, max, 1.0), Some(0.0), |v| semitones(v.round() as i32), tr!("settings-transpose"));
                app.transpose = v.round() as i32;
            });
            divider(ui);
            setting_row_wide(ui, tr!("settings-eq-bass-boost"), Some(tr!("settings-bass-desc")), SLIDER_W, |ui| {
                let mut v = app.bass as f32;
                step_slider(ui, &mut v, (0.0, 100.0, 5.0), Some(0.0), |v| effect_amount(v.round() as u8), tr!("settings-eq-bass-boost"));
                app.bass = v.round() as u8;
            });
            divider(ui);
            setting_row_wide(ui, tr!("settings-reverb"), Some(tr!("settings-reverb-desc")), SLIDER_W, |ui| {
                let mut v = app.reverb as f32;
                step_slider(ui, &mut v, (0.0, 100.0, 5.0), Some(0.0), |v| effect_amount(v.round() as u8), tr!("settings-reverb"));
                app.reverb = v.round() as u8;
            });
            divider(ui);
            setting_row(ui, tr!("settings-reverb-room-size"), None, |ui| {
                let btn = dropdown_button(ui, app.reverb_room.label(), 120.0, tr!("settings-reverb-room-size"));
                widgets::menu_popup(&btn).show(|ui| {
                    widgets::menu_body(ui, 120.0);
                    for room in crate::audio::reverb::RoomSize::ALL {
                        if option_row(ui, room.label(), room == app.reverb_room).clicked() {
                            app.reverb_room = room;
                            ui.close();
                        }
                    }
                });
            });
            divider(ui);
            remember_song_row(app, ui);
        });
    });
}

/// "Remember for this song", in the equalizer's and the speed's settings: one switch, as
/// both are remembered together.
fn remember_song_row(app: &mut App, ui: &mut Ui) {
    let own = app.song_sound.is_own();
    // Which song that is: Settings can cover the player.
    let title = app.current().map(|t| t.title.clone());
    ui.add_enabled_ui(title.is_some(), |ui| {
        setting_row(ui, tr!("player-remember-song"), title.as_deref(), |ui| {
            let mut on = own;
            if toggle(ui, &mut on, tr!("player-remember-song")).changed() {
                app.set_song_remembered(on);
            }
        });
    });
}

/// Settings › Playback › Remembered songs: those with a sound of their own, and what it
/// is, each with a button that forgets it. Only once there are any.
fn settings_remembered(app: &mut App, ui: &mut Ui) {
    // Before "Show all".
    const SHOWN: usize = 8;
    let count = app.song_sound.songs().len();
    if count == 0 {
        return;
    }
    let all_id = egui::Id::unique("remembered-songs-all");
    // A search looks through all of them.
    let all = filtering() || ui.data(|d| d.get_temp(all_id).unwrap_or(false));
    settings_section(ui, tr!("settings-remembered-songs"), None, None, |ui| {
        let mut forget = None;
        for (i, song) in app.song_sound.songs().take(if all { count } else { SHOWN }).enumerate() {
            if i > 0 {
                divider(ui);
            }
            let desc = std::iter::once(song.artist.clone()).filter(|a| !a.is_empty()).chain(remembered_parts(song)).collect::<Vec<_>>().join(" · ");
            setting_row(ui, &song.title, Some(&desc), |ui| {
                if widgets::pill(ui, tr!("settings-remembered-forget"), None, false).clicked() {
                    forget = Some(song.clone());
                }
            });
        }
        if let Some(song) = forget {
            app.forget_song(&song);
        }
        if count > 1 {
            divider(ui);
            setting_row_buttons(ui, &tr!("settings-remembered-count", count = count), None, &[tr!("settings-remembered-forget-all")], |ui| {
                if widgets::pill(ui, tr!("settings-remembered-forget-all"), None, false).clicked() {
                    app.forget_all_songs();
                }
                if !all && count > SHOWN && widgets::pill(ui, tr!("nav-show-all"), None, false).clicked() {
                    ui.data_mut(|d| d.insert_temp(all_id, true));
                }
            });
        }
    });
}

/// What a remembered song is set to: "1.25×", "Reverb 40%", "Equalizer: Rock".
fn remembered_parts(song: &super::song_sound::Saved) -> Vec<String> {
    use crate::audio::eq;
    let tempo = song.tempo.unwrap_or_default();
    let mut parts: Vec<_> = super::shell::tempo_parts(tempo).collect();
    let preset = if song.eq.on {
        eq::preset_name(&song.eq.gains).map_or(tr!("settings-custom"), eq_preset_label)
    } else {
        tr!("ui-off")
    };
    parts.push(tr!("settings-remembered-eq", preset = preset));
    parts
}

/// Why the speed and effects set here aren't heard, if they aren't: in a jam, or while a phone
/// plays the music, which isn't told of them. They can't be changed then, unheard.
pub(super) fn tempo_unused(jam: bool, on_phone: bool) -> Option<&'static str> {
    if jam {
        Some(tr!("settings-playback-speed-jam-note"))
    } else {
        on_phone.then(|| tr!("settings-playback-speed-phone-note"))
    }
}

/// A speed as it's shown: 1×, 1.5×, 1.25×.
pub(super) fn times(v: f32) -> String {
    format!("{}×", (v * 100.0).round() / 100.0)
}

/// A reverb or bass amount as it's shown: Off, 40%.
pub(super) fn effect_amount(n: u8) -> String {
    if n == 0 { tr!("ui-off").to_owned() } else { format!("{n}%") }
}

/// A transpose as it's shown: 0, +2, −3.
pub(super) fn semitones(n: i32) -> String {
    match n {
        0 => "0".to_owned(),
        n if n > 0 => format!("+{n}"),
        n => format!("\u{2212}{}", -n),
    }
}

/// The equalizer's bands as vertical sliders, over the curve they make together.
/// Drag or click to set one, or double-click for 0 dB.
/// True if one changed.
fn eq_bands(ui: &mut Ui, gains: &mut crate::audio::eq::Gains) -> bool {
    use crate::audio::eq::{BANDS, MAX_DB, response};
    const LABELS: [&str; 10] = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
    const NAMES: [&str; 10] = ["31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"];
    const GUTTER: f32 = 34.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 210.0), Sense::hover());
    let fade = if ui.is_enabled() { 1.0 } else { 0.45 };
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let p = ui.painter();
    let top = rect.top() + 26.0;
    let bottom = rect.bottom() - 30.0;
    let mid = (top + bottom) / 2.0;
    let y_of = |db: f32| mid - db / MAX_DB * (bottom - top) / 2.0;
    let col_w = (rect.width() - GUTTER) / BANDS.len() as f32;
    let x_of = |i: f32| rect.left() + GUTTER + col_w * (i + 0.5);
    for (db, text) in [(MAX_DB, "+12"), (0.0, "0"), (-MAX_DB, "−12")] {
        p.text(pos2(rect.left(), y_of(db)), Align2::LEFT_CENTER, text, theme::regular(11.5), theme::with_alpha(theme::text_dim(), fade));
    }
    p.line_segment([pos2(x_of(-0.5), mid), pos2(x_of(9.5), mid)], egui::Stroke::new(1.0, theme::glass(0.10 * fade)));
    // Bands are an octave apart, so evenly spaced columns sit on a log frequency axis.
    // The curve can go a little past ±12 between bands; it runs off the top rather than
    // flattening there and hiding it. It's drawn from the first band to the last: past
    // them it only shows the filters' tails, which the sliders don't set.
    let db_at = response(gains);
    let curve: Vec<egui::Pos2> = (0..=180)
        .map(|k| {
            let i = 9.0 * k as f32 / 180.0;
            pos2(x_of(i), y_of(db_at(BANDS[0] * 2f32.powf(i))))
        })
        .collect();
    ui.painter_at(rect).add(egui::Shape::line(curve, egui::Stroke::new(2.0, theme::with_alpha(accent, 0.55 * fade))));
    let mut changed = false;
    for (i, g) in gains.iter_mut().enumerate() {
        let x = x_of(i as f32);
        // Just the track and a knob's reach past its ends, so clicking a label doesn't
        // send the band to the bottom.
        let col = Rect::from_min_max(pos2(x - col_w / 2.0, top - 8.0), pos2(x + col_w / 2.0, bottom + 8.0));
        let mut resp = ui.interact(col, ui.scope_id().with(("eq-band", i)), Sense::click_and_drag());
        let name = NAMES[i];
        let old = *g;
        if resp.double_clicked() {
            *g = 0.0;
        } else if let Some(pos) = resp.interact_pointer_pos()
            && (resp.dragged() || resp.clicked())
        {
            *g = (((mid - pos.y) / ((bottom - top) / 2.0) * MAX_DB * 2.0).round() / 2.0).clamp(-MAX_DB, MAX_DB);
        }
        if *g != old {
            changed = true;
            resp.mark_changed();
        }
        let value = *g;
        resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), value as f64, name));
        let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || resp.dragged() || resp.has_focus(), 0.12);
        let track = Rect::from_center_size(pos2(x, mid), vec2(4.0, bottom - top));
        p.rect_filled(track, 2.0, theme::glass(0.15 * fade));
        let knob = pos2(x, y_of(value));
        p.rect_filled(Rect::from_two_pos(pos2(x - 2.0, mid), pos2(x + 2.0, knob.y)), 2.0, theme::with_alpha(accent, fade));
        p.circle_filled(knob + vec2(0.0, 1.0), 7.0 + h, theme::shade(0.25 * fade));
        p.circle_filled(knob, 7.0 + h, theme::with_alpha(Color32::WHITE, fade));
        if h > 0.0 {
            let text = match value {
                0.0 => tr!("settings-0-db").to_owned(),
                v if v > 0.0 => format!("+{v} dB"),
                v => format!("−{} dB", -v),
            };
            p.text(pos2(x, rect.top() + 9.0), Align2::CENTER_CENTER, text, theme::semibold(12.0), theme::with_alpha(theme::text(), h * fade));
        }
        p.text(pos2(x, rect.bottom() - 12.0), Align2::CENTER_CENTER, LABELS[i], theme::regular(12.0), theme::with_alpha(theme::text_dim(), fade));
    }
    changed
}

/// Volume normalization's description: what the levels do, and what it does to the song playing.
fn normalization_desc(app: &App) -> String {
    use crate::audio::Normalize;
    let what = match app.normalize {
        Normalize::Off => return tr!("settings-normalization-off-desc").to_owned(),
        Normalize::Loud => tr!("settings-normalization-loud-desc"),
        Normalize::Normal => tr!("settings-normalization-normal-desc"),
        Normalize::Quiet => tr!("settings-normalization-quiet-desc"),
    };
    match (app.current().is_some(), super::shell::normalization_note(app)) {
        (true, Some(note)) => format!("{what} {note}"),
        _ => what.to_owned(),
    }
}

/// Settings › Sound: crossfeed, mono and balance.
fn stereo_settings(app: &mut App, ui: &mut Ui) {
    use crate::audio::stereo::Crossfeed;
    let before = app.stereo;
    // Nothing for it to do on mono: it's off (and shown off) until then.
    ui.add_enabled_ui(!app.stereo.mono, |ui| {
        setting_row(ui, tr!("settings-headphone-crossfeed"), Some(tr!("settings-headphone-crossfeed-desc")), |ui| {
            let shown = if app.stereo.mono { Crossfeed::Off } else { app.stereo.crossfeed };
            let btn = dropdown_button(ui, shown.label(), 120.0, tr!("settings-headphone-crossfeed"));
            widgets::menu_popup(&btn).show(|ui| {
                widgets::menu_body(ui, 120.0);
                for c in Crossfeed::ALL {
                    if option_row(ui, c.label(), c == app.stereo.crossfeed).clicked() {
                        app.stereo.crossfeed = c;
                        ui.close();
                    }
                }
            });
        });
    });
    divider(ui);
    setting_row(ui, tr!("settings-mono-audio"), Some(tr!("settings-mono-audio-desc")), |ui| {
        toggle(ui, &mut app.stereo.mono, tr!("settings-mono-audio"));
    });
    divider(ui);
    setting_row_wide(ui, tr!("settings-balance"), Some(tr!("settings-balance-desc")), SLIDER_W, |ui| {
        let mut b = app.stereo.balance as f32;
        let side = |v: f32| match v {
            0.0 => tr!("settings-centre").to_owned(),
            v if v < 0.0 => format!("L {}", -v),
            v => format!("R {v}"),
        };
        if step_slider(ui, &mut b, (-100.0, 100.0, 5.0), Some(0.0), side, tr!("settings-balance")).changed() {
            app.stereo.balance = b as i8;
        }
    });
    if app.stereo != before {
        app.audio.set_stereo(app.stereo);
    }
}

/// A dropdown's closed state: the chosen value and a chevron on a glass pill.
pub(super) fn dropdown_button(ui: &mut Ui, value: &str, width: f32, name: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let resp = widgets::named(resp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || open, 0.12);
    ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08 + 0.05 * h));
    widgets::text_at(ui, pos2(rect.left() + 14.0, rect.center().y - 9.0), value, theme::regular(14.0), theme::text(), rect.width() - 44.0);
    let glyph = if open { theme::icon::CHEVRON_UP } else { theme::icon::CHEVRON_DOWN };
    widgets::icon_at(ui, pos2(rect.right() - 18.0, rect.center().y), glyph, 15.0, theme::lerp_color(theme::text_dim(), theme::text(), h));
    resp
}

/// A dropdown list that scrolls past `max_height`. While it does, rows stop short of a
/// thin scrollbar instead of running under it.
fn dropdown_list(ui: &mut Ui, max_height: f32, add: impl FnOnce(&mut Ui)) {
    let key = ui.scope_id().with("overflows");
    let overflows = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.bar_width = 6.0;
    let gutter = scroll.bar_width + scroll.bar_outer_margin + 2.0;
    let out = egui::ScrollArea::vertical().max_height(max_height).auto_shrink([false, true]).show(ui, |ui| {
        if overflows {
            ui.set_max_width(ui.available_width() - gutter);
        }
        add(ui);
    });
    ui.data_mut(|d| d.insert_temp(key, out.content_size.y > out.inner_rect.height() + 0.5));
}

/// A dropdown option: hover glass, and a check on the chosen one.
pub(super) fn option_row(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    option_row_marked(ui, label, None, None, selected)
}

/// An option with an icon before it, or a value at its end, short of the check's place so
/// that the values line up.
fn option_row_marked(ui: &mut Ui, label: &str, mark: Option<char>, value: Option<&str>, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let resp = widgets::named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    if h > 0.0 || selected {
        ui.painter().rect_filled(rect, theme::menu_item_radius(), theme::glass(0.05 * selected as u8 as f32 + 0.08 * h));
    }
    let font = if selected { theme::semibold(14.0) } else { theme::regular(14.0) };
    let mut x = rect.left() + 12.0;
    if let Some(m) = mark {
        widgets::icon_at(ui, pos2(x + 8.0, rect.center().y), m, 15.0, theme::text_dim());
        x += 26.0;
    }
    let mut right = rect.right() - 32.0;
    if let Some(v) = value {
        right = ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, v, theme::regular(13.0), theme::text_dim()).left() - 12.0;
    }
    widgets::text_at(ui, pos2(x, rect.center().y - 9.0), label, font, theme::text(), right - x);
    if selected {
        widgets::icon_at(ui, pos2(rect.right() - 16.0, rect.center().y), theme::icon::CHECK, 15.0, theme::text());
    }
    resp
}

/// 12345 -> "12,345".
pub(super) fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Small heading above a settings card, with an optional value on the right.
pub(super) fn section_label(ui: &mut Ui, title: &str, value: Option<&str>) {
    ui.add_space(30.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    section_heading(ui, rect, title, value);
    ui.add_space(10.0);
}

fn section_heading(ui: &Ui, rect: Rect, title: &str, value: Option<&str>) {
    ui.painter().text(pos2(rect.left() + 2.0, rect.center().y), Align2::LEFT_CENTER, title, theme::bold(17.0), theme::text());
    if let Some(v) = value {
        ui.painter().text(pos2(rect.right() - 2.0, rect.center().y), Align2::RIGHT_CENTER, v, theme::semibold(13.0), theme::text_dim());
    }
}

/// The value beside a section's heading: in a search, the category it's in.
fn settings_value(value: Option<&str>) -> Option<String> {
    FILTER.with_borrow(|f| if f.words.is_empty() { value.map(str::to_owned) } else { Some(f.tab.to_owned()) })
}

fn settings_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::glass_panel(0.06))
        .stroke(egui::Stroke::new(1.0, theme::glass_panel(0.05)))
        .corner_radius(theme::panel_radius())
        .inner_margin(egui::Margin::symmetric(20, 6))
}

pub(super) fn settings_card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    settings_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui);
    });
}

/// A section of Settings: its heading, a line about it, and a card of rows. In a search
/// it shows only the rows that match, and nothing at all if none do.
pub(super) fn settings_section(ui: &mut Ui, title: &str, value: Option<&str>, note: Option<&str>, body: impl FnOnce(&mut Ui)) {
    if !filtering() {
        // The page's own name, above its first card, is already in the header.
        if FILTER.with_borrow(|f| f.tab == title) {
            ui.add_space(24.0);
        } else {
            section_label(ui, title, value);
        }
        if let Some(n) = note {
            widgets::note(ui, n, theme::regular(13.0), theme::text_dim());
            ui.add_space(12.0);
        }
        settings_card(ui, body);
        return;
    }
    FILTER.with_borrow_mut(|f| {
        f.section = title.to_owned();
        f.in_section = 0;
    });
    // In a child, for whether it had anything to show to decide if it takes up room.
    const HEADING: f32 = 60.0;
    let area = ui.available_rect_before_wrap();
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("settings-section", title)).max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
    child.add_space(HEADING);
    let mut card = settings_frame().begin(&mut child);
    let w = card.content_ui.available_width();
    card.content_ui.set_width(w);
    body(&mut card.content_ui);
    if FILTER.with_borrow(|f| f.in_section > 0) {
        card.end(&mut child);
        let heading = Rect::from_min_size(pos2(area.left(), area.top() + 30.0), vec2(area.width(), 20.0));
        section_heading(ui, heading, title, settings_value(value).as_deref().filter(|v| *v != title));
        ui.advance_cursor_after_rect(child.min_rect());
    }
}

/// A settings row: title and description on the left, the control on the right. A search
/// that doesn't find it leaves it out.
pub(super) fn setting_row(ui: &mut Ui, title: &str, desc: Option<&str>, control: impl FnOnce(&mut Ui)) {
    setting_row_wide(ui, title, desc, 210.0, control);
}

/// A settings row that a search also finds by the labels of its `buttons`.
pub(super) fn setting_row_buttons(ui: &mut Ui, title: &str, desc: Option<&str>, buttons: &[&str], control: impl FnOnce(&mut Ui)) {
    setting_row_response(ui, title, desc, buttons, 210.0, control);
}

/// A settings row whose controls take `control_w` rather than one control's 210.
pub(super) fn setting_row_wide(ui: &mut Ui, title: &str, desc: Option<&str>, control_w: f32, control: impl FnOnce(&mut Ui)) {
    setting_row_response(ui, title, desc, &[], control_w, control);
}

/// A settings row, and its hover response; `None` when a search leaves it out.
fn setting_row_response(ui: &mut Ui, title: &str, desc: Option<&str>, buttons: &[&str], control_w: f32, control: impl FnOnce(&mut Ui)) -> Option<egui::Response> {
    if !filter_show(ui, &format!("{title} {} {}", desc.unwrap_or_default(), buttons.join(" "))) {
        return None;
    }
    let w = ui.available_width();
    // A control wider than its room (a long button label, in some languages) takes
    // more, as wide as it was last frame, so the text never runs under it.
    let drawn = ui.scope_id().with(("setting-control", title));
    let control_w = control_w.max(ui.data(|d| d.get_temp::<f32>(drawn)).unwrap_or(0.0));
    let text_w = (w - control_w - 20.0).max(200.0);
    let base = widgets::ui_base();
    let title_g = widgets::galley_based(ui, title, theme::semibold(14.5), theme::text(), text_w, base);
    // Up to three lines, and as many again for each line the description starts itself.
    let desc_g = desc.map(|d| widgets::galley_wrapped_based(ui, d, theme::regular(12.5), theme::text_dim(), text_w, 3 * (1 + d.matches('\n').count()), base));
    let text_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 3.0);
    let h = (text_h + 26.0).max(58.0);
    let (rect, row) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let fade = if ui.is_enabled() { 1.0 } else { 0.45 };
    let top = rect.center().y - text_h / 2.0;
    // In a right-to-left language, the text starts at the right of its column.
    let x = |g: &egui::Galley| if base.is_some() { rect.left() + text_w - g.size().x } else { rect.left() };
    let title_pos = pos2(x(&title_g), top);
    widgets::galley_tipped(ui, title_pos, title_g.clone(), theme::with_alpha(theme::text(), fade), title);
    if let (Some(d), Some(g)) = (desc, desc_g) {
        let desc_pos = pos2(x(&g), top + title_g.size().y + 3.0);
        widgets::galley_tipped(ui, desc_pos, g, theme::with_alpha(theme::text_dim(), fade), d);
    }
    let ctl = Rect::from_min_max(pos2(rect.left() + text_w + 20.0, rect.top()), rect.max);
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(ctl).layout(egui::Layout::right_to_left(egui::Align::Center)));
    control(&mut cui);
    let used = cui.min_rect().width();
    if used > control_w + 0.5 {
        ui.data_mut(|d| d.insert_temp(drawn, used));
        ui.ctx().request_repaint();
    }
    Some(row)
}

pub(super) fn divider(ui: &mut Ui) {
    // A search has rows left out: each one it shows draws its own.
    if !filtering() {
        divider_line(ui);
    }
}

fn divider_line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::glass_panel(0.07));
}

/// On/off switch tinted with the accent.
pub(super) fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> egui::Response {
    let tl = crate::preset::active().app.toggle_look;
    let [tw, th] = tl.size.unwrap_or([44.0, 26.0]);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), value, name));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let t = theme::anim_bool(ui.ctx(), resp.id.with("t"), value, 0.16);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let fade = if ui.is_enabled() { 1.0 } else { 0.4 };
    let off = theme::glass(0.16 + 0.06 * h);
    let off = if tl.outline { Color32::TRANSPARENT } else { off };
    ui.painter().rect_filled(rect, th / 2.0, theme::with_alpha(theme::lerp_color(off, accent, t), fade));
    if tl.outline && t < 1.0 {
        let line = match tl.off_outline {
            Some([px, a]) => egui::Stroke::new(px, theme::with_alpha(if theme::light() { Color32::BLACK } else { Color32::WHITE }, a * (1.0 - t) * fade)),
            None => egui::Stroke::new(1.5, theme::with_alpha(theme::text_dim(), (1.0 - t) * fade)),
        };
        ui.painter().rect_stroke(rect, th / 2.0, line, egui::StrokeKind::Inside);
    }
    if tl.on_outline && t > 0.0 {
        ui.painter().rect_filled(rect, th / 2.0, theme::with_alpha(theme::shade(1.0), t * fade));
        ui.painter().rect_stroke(rect, th / 2.0, egui::Stroke::new(2.0, theme::with_alpha(Color32::WHITE, t * fade)), egui::StrokeKind::Inside);
    }
    let knob_r = tl.knob.unwrap_or(20.0) / 2.0;
    let knob = pos2(egui::lerp(rect.left() + th / 2.0..=rect.right() - th / 2.0, t), rect.center().y);
    ui.painter().circle_filled(knob + vec2(0.0, 1.0), knob_r, theme::shade(0.25 * fade));
    let on_knob = if tl.on_outline { Color32::WHITE } else { knob_on(accent) };
    ui.painter().circle_filled(knob, knob_r, theme::with_alpha(if tl.outline && t < 0.5 { theme::text_dim() } else if t < 0.5 { Color32::WHITE } else { on_knob }, fade));
    resp
}

/// Whole seconds on a track like the volume slider's, with the ends labelled and the
/// value beside it: click or drag to set (scrolling over it scrolls the page).
fn seconds_slider(ui: &mut Ui, v: &mut u32, range: std::ops::RangeInclusive<u32>, name: &str) -> egui::Response {
    let mut f = *v as f32;
    let resp = step_slider(ui, &mut f, (*range.start() as f32, *range.end() as f32, 1.0), None, |v| format!("{v} s"), name);
    *v = f as u32;
    resp
}

/// A slider over `lo..=hi` in steps of `step`, for a settings row: the value, then the
/// track between its ends. It fills from `from` (`lo` when none) to the knob.
fn step_slider(ui: &mut Ui, v: &mut f32, range: (f32, f32, f32), from: Option<f32>, text: impl Fn(f32) -> String, name: &str) -> egui::Response {
    step_slider_home(ui, v, range, from, from, text, name)
}

/// [`step_slider`] with the fill's start and the double-click's home apart.
fn step_slider_home(ui: &mut Ui, v: &mut f32, (lo, hi, step): (f32, f32, f32), fill_from: Option<f32>, home: Option<f32>, text: impl Fn(f32) -> String, name: &str) -> egui::Response {
    let label = |ui: &mut Ui, g: std::sync::Arc<egui::Galley>, w: Option<f32>, color: Color32| {
        let (rect, _) = ui.allocate_exact_size(vec2(w.unwrap_or(g.size().x), 26.0), Sense::hover());
        ui.painter().galley(pos2(rect.right() - g.size().x, rect.center().y - g.size().y / 2.0), g, color);
    };
    let end = |ui: &Ui, v: f32| widgets::galley(ui, &text(v), theme::regular(12.0), theme::text_dim(), 60.0);
    let (hi_g, lo_g) = (end(ui, hi), end(ui, lo));
    label(ui, widgets::galley(ui, &text(*v), theme::semibold(13.0), theme::text(), 60.0), Some(40.0), theme::text());
    ui.add_space(6.0);
    label(ui, hi_g, None, theme::text_dim());
    // Shorter where the row hasn't the room (a narrow window), not over its description.
    let width = (ui.available_width() - lo_g.size().x - 2.0 * ui.spacing().item_spacing.x).clamp(60.0, 170.0);
    let resp = slider_track_home(ui, v, (lo, hi, step), fill_from, home, width, name);
    label(ui, lo_g, None, theme::text_dim());
    resp
}

/// Room for a step slider in a settings row: its value, its ends and the track.
const SLIDER_W: f32 = 310.0;

/// Just the track and knob of a step slider, `width` wide.
pub(super) fn slider_track(ui: &mut Ui, v: &mut f32, range: (f32, f32, f32), from: Option<f32>, width: f32, name: &str) -> egui::Response {
    slider_track_home(ui, v, range, from, from, width, name)
}

/// [`slider_track`] with the fill's start and the double-click's home apart.
pub(super) fn slider_track_home(ui: &mut Ui, v: &mut f32, (lo, hi, step): (f32, f32, f32), fill_from: Option<f32>, home: Option<f32>, width: f32, name: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 16.0, 4.0));
    let old = *v;
    // Back home on a double-click, as the equalizer's bands go back to 0.
    if let Some(home) = home.filter(|_| resp.double_clicked()) {
        *v = home;
    } else if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        *v = (((lo + t * (hi - lo)) / step).round() * step).clamp(lo, hi);
    }
    if *v != old {
        resp.mark_changed();
    }
    let value = *v;
    resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), value as f64, name));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || resp.dragged(), 0.12);
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let x = |v: f32| egui::lerp(track.left()..=track.right(), (v - lo) / (hi - lo));
    let knob = pos2(x(value), track.center().y);
    let from = x(fill_from.unwrap_or(lo));
    ui.painter().rect_filled(track, 2.0, theme::glass(0.15));
    ui.painter().rect_filled(Rect::from_min_max(pos2(from.min(knob.x), track.min.y), pos2(from.max(knob.x), track.max.y)), 2.0, accent);
    ui.painter().circle_filled(knob + vec2(0.0, 1.0), 7.0 + h, theme::shade(0.25));
    ui.painter().circle_filled(knob, 7.0 + h, Color32::WHITE);
    resp
}

/// Draw a key cap whose right edge is at `right`; returns its left edge.
pub(super) fn keycap(ui: &Ui, right: egui::Pos2, key: &str) -> f32 {
    let g = widgets::galley(ui, key, theme::semibold(12.5), theme::text(), 200.0);
    let size = vec2((g.size().x + 18.0).max(30.0), 26.0);
    let rect = Rect::from_min_size(pos2(right.x - size.x, right.y - size.y / 2.0), size);
    ui.painter().rect_filled(rect, theme::corner(7.0), theme::glass(0.08));
    ui.painter().rect_stroke(rect, theme::corner(7.0), egui::Stroke::new(1.0, theme::glass(0.12)), egui::StrokeKind::Inside);
    ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left() + 2.0, rect.bottom() - 2.0), pos2(rect.right() - 2.0, rect.bottom())), 2.0, theme::shade(0.25));
    ui.painter().galley(rect.center() - g.size() / 2.0, g, theme::text());
    rect.left()
}

/// The app's own themes: one card each, with its name and creators.
fn themes(app: &mut App, ui: &mut Ui, shown: &[&crate::preset::Preset]) {
    let mut picked = None;
    theme_grid(ui, |ui, w| {
        for p in shown {
            let selected = app.theme_id == p.id;
            if theme_card(ui, p, w, selected, app.accent_color()).clicked() {
                picked = Some(p.id.clone());
            }
        }
    });
    if let Some(id) = picked {
        app.theme_id = id;
    }
}

/// A grid of theme cards: `cards` adds them, each as wide as it's told.
fn theme_grid(ui: &mut Ui, cards: impl FnOnce(&mut Ui, f32)) {
    let avail = ui.available_width();
    let gap = 16.0;
    let cols = ((avail + gap) / (200.0 + gap)).floor().max(1.0);
    let w = ((avail + gap) / cols - gap).floor();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap + 4.0);
        ui.horizontal_wrapped(|ui| cards(ui, w));
    });
}

/// Settings › Themes: the themes installed on top of the app's own. A right-click on one
/// has Remove, and Update while there's a newer version, which its card says.
fn installed_themes(app: &mut App, ui: &mut Ui) {
    let shown: Vec<&crate::preset::Preset> = FILTER.with_borrow_mut(|f| {
        f.section = tr!("themes-installed").to_owned();
        crate::preset::installed().into_iter().filter(|p| f.words.is_empty() || theme_match(&f.words, &f.section, &format!("{} {} {}", p.name, p.creators.join(" "), p.blurb))).collect()
    });
    if shown.is_empty() {
        return;
    }
    FILTER.with_borrow_mut(|f| f.total += shown.len());
    section_label(ui, tr!("themes-installed"), settings_value(None).as_deref());
    ui.add_space(12.0);
    let (mut picked, mut updated, mut removed) = (None, None, None);
    theme_grid(ui, |ui, w| {
        for p in &shown {
            let image = app.theme_image(&p.id);
            let by = if p.creators.is_empty() { String::new() } else { tr!("extra-theme-author", name = p.creators.join(", ")) };
            let tip = if p.source.is_empty() { String::new() } else { tr!("extra-theme-source", source = p.source.as_str()) };
            let update = app.themes.updates.offered(&p.id);
            let card = ThemeCard { name: &p.name, by: &by, tip: &tip, image: image.map(Into::into), badge: update.then(|| tr!("themes-update-available")) };
            let resp = theme_card_of(ui, card, w, app.theme_id == p.id, app.accent_color());
            if resp.clicked() {
                picked = Some(p.id.clone());
            }
            widgets::right_click_menu(&resp).show(|ui| {
                widgets::menu_body(ui, 170.0);
                if update && widgets::menu_action(ui, Some(icon::DOWNLOAD), tr!("dialog-theme-update")) {
                    updated = Some(p.id.clone());
                }
                if widgets::menu_action(ui, Some(icon::TRASH_2), tr!("themes-remove")) {
                    removed = Some(p.id.clone());
                }
            });
        }
    });
    if let Some(id) = picked {
        app.theme_id = id;
    }
    if let Some(id) = updated {
        app.update_themes([id]);
    }
    if let Some(id) = removed {
        app.remove_theme(&id);
    }
}

/// Settings › Themes: the themes where they're shared, the most downloaded or the newest,
/// but for those here already, installed and changed to with a click, then the way to the
/// rest and to a theme in a file. Without the list, that's said. While the site has no
/// address, it's only the theme in a file, under the themes.
fn community_themes(app: &mut App, ui: &mut Ui) {
    let Some(gallery) = themes_site::gallery_url() else {
        let import = FILTER.with_borrow_mut(|f| {
            f.section = tr!("settings-themes").to_owned();
            let import = f.words.is_empty() || words_match(&f.words, &f.section, tr!("themes-import"));
            f.total += usize::from(import);
            import
        });
        if import {
            ui.add_space(20.0);
            if pill(ui, tr!("themes-import"), Some(icon::FOLDER_OPEN), false).clicked() {
                app.pick_theme_file(ui.ctx());
            }
        }
        return;
    };
    let title = tr!("themes-community");
    // A search shows what's here already, of both lists: it's the page itself that asks for them.
    let cards: Vec<(ThemeSort, themes_site::Card)> = if filtering() {
        let popular = app.site_themes_known(ThemeSort::Popular);
        let new: Vec<_> = app.site_themes_known(ThemeSort::New).into_iter().filter(|c| !popular.iter().any(|p| p.slug == c.slug)).map(|c| (ThemeSort::New, c)).collect();
        popular.into_iter().map(|c| (ThemeSort::Popular, c)).chain(new).collect()
    } else {
        let tab = app.themes.tab;
        app.site_themes(ui.ctx()).into_iter().map(|c| (tab, c)).collect()
    };
    let none = cards.is_empty();
    let (cards, browse, import) = FILTER.with_borrow_mut(|f| {
        f.section = title.to_owned();
        let cards: Vec<_> = cards.into_iter().filter(|(_, c)| !crate::preset::is_installed(&c.slug)).filter(|(_, c)| f.words.is_empty() || theme_match(&f.words, &f.section, &format!("{} {}", c.name, c.owner))).collect();
        let button = |label: &str| f.words.is_empty() || words_match(&f.words, &f.section, label);
        (cards, button(tr!("themes-browse")), button(tr!("themes-import")))
    });
    if cards.is_empty() && !browse && !import {
        return;
    }
    FILTER.with_borrow_mut(|f| f.total += cards.len() + usize::from(browse) + usize::from(import));
    section_label(ui, title, settings_value(None).as_deref());
    if !filtering() {
        theme_tabs(app, ui);
    }
    ui.add_space(12.0);
    if !cards.is_empty() {
        let mut wanted = None;
        let (now, offset) = (crate::unix_ms(), crate::ytmapi::utc_offset_minutes());
        theme_grid(ui, |ui, w| {
            for (sort, c) in &cards {
                let image = c.image.as_deref().and_then(themes_site::image_url);
                // A new theme's age is always said in full: it's a long name that's cut.
                let mut letters = c.owner.chars().count();
                let mut by = theme_by(c, *sort, now, offset, letters);
                while *sort == ThemeSort::New && letters > 1 && widgets::galley(ui, &by, theme::regular(12.0), Color32::PLACEHOLDER, f32::INFINITY).size().x > w - 4.0 {
                    letters -= 1;
                    by = theme_by(c, *sort, now, offset, letters);
                }
                let card = ThemeCard { name: &c.name, by: &by, tip: "", image: image.map(Into::into), badge: None };
                if theme_card_of(ui, card, w, app.theme_id == c.slug, app.accent_color()).clicked() {
                    wanted = Some(c.slug.clone());
                }
            }
        });
        if let Some(slug) = wanted {
            app.install_theme(slug, false);
        }
        ui.add_space(16.0);
    } else if none && !filtering() {
        if app.site_themes_coming() {
            widgets::loader(ui);
        } else {
            ui.add(egui::Label::new(RichText::new(tr!("themes-failed-unreachable")).color(theme::text_dim())).wrap());
            ui.add_space(12.0);
            if pill(ui, tr!("ui-try-again"), None, false).clicked() {
                app.retry_site_themes();
                ui.ctx().request_repaint();
            }
        }
        ui.add_space(16.0);
    } else if !filtering() {
        ui.add(egui::Label::new(RichText::new(tr!("themes-all-installed")).color(theme::text_dim())).wrap());
        ui.add_space(16.0);
    }
    if !filtering() && let Some(loading) = app.more_site_themes() {
        if ui.add_enabled_ui(!loading, |ui| widgets::pill_at_least(ui, tr!("themes-show-more"), None, false, ui.available_width())).inner.clicked() {
            app.load_more_site_themes();
        }
        ui.add_space(12.0);
    }
    ui.horizontal(|ui| {
        if browse && pill(ui, tr!("themes-browse"), Some(icon::LINK), false).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(gallery.clone()));
        }
        if import && pill(ui, tr!("themes-import"), Some(icon::FOLDER_OPEN), false).clicked() {
            app.pick_theme_file(ui.ctx());
        }
    });
}

/// Popular and New over the community's themes, with how many new ones the listener hasn't
/// seen on the corner of New.
fn theme_tabs(app: &mut App, ui: &mut Ui) {
    let unseen = app.new_themes_count();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (sort, label) in [(ThemeSort::Popular, tr!("themes-popular")), (ThemeSort::New, tr!("themes-new"))] {
            let resp = chip(ui, label, app.themes.tab == sort);
            if resp.clicked() {
                app.themes.tab = sort;
            }
            if sort == ThemeSort::New && unseen > 0 {
                let accent = app.accent_color();
                let g = widgets::galley(ui, &unseen_label(unseen), theme::semibold(11.0), theme::on_fill(accent), 40.0);
                let size = vec2((g.size().x + 10.0).max(18.0), 18.0);
                let badge = Rect::from_center_size(resp.rect.right_top() + vec2(-3.0, 2.0), size);
                ui.painter().rect_filled(badge, badge.height() / 2.0, accent);
                ui.painter().galley(badge.center() - g.size() / 2.0, g, theme::on_fill(accent));
            }
        }
    });
}

/// A number of themes not seen yet, short enough for the corner of a tab.
fn unseen_label(count: usize) -> String {
    if count > 9 { "9+".to_owned() } else { count.to_string() }
}

/// The line under a shared theme's name: whom it's by and, by the list it's in, how often
/// it was downloaded or how long it's been out. The name is no longer than `letters`.
fn theme_by(c: &themes_site::Card, sort: ThemeSort, now: u64, offset: i32, letters: usize) -> String {
    let (name, named) = (themes_site::shown(&c.owner, letters), !c.owner.is_empty());
    match (sort, c.published) {
        (ThemeSort::Popular, _) => {
            let downloads = tr!("themes-downloads", count = c.downloads);
            if named { tr!("themes-by-and-downloads", name = name, downloads = downloads) } else { downloads }
        }
        (ThemeSort::New, Some(at)) => {
            let age = super::theme_store::age(at, now, offset);
            if named { tr!("themes-by-and-age", name = name, age = age) } else { age }
        }
        (ThemeSort::New, None) => if named { tr!("extra-theme-author", name = name) } else { String::new() },
    }
}

/// What a theme's card says and shows.
struct ThemeCard<'a> {
    name: &'a str,
    /// The line under the name.
    by: &'a str,
    /// Said when pointed at, if anything.
    tip: &'a str,
    /// Its picture: the app's own for a built-in theme, else the one where themes are
    /// shared, if it has one there.
    image: Option<egui::ImageSource<'static>>,
    /// Said over its picture, if anything.
    badge: Option<&'a str>,
}

fn theme_card(ui: &mut Ui, p: &crate::preset::Preset, w: f32, selected: bool, accent: Color32) -> egui::Response {
    let by = if p.creators.is_empty() { tr!("extra-built-in").to_owned() } else { tr!("extra-theme-author", name = p.creators.join(", ")) };
    // Just where it comes from, on one small line: the card already has its name and maker.
    let tip = tr!("extra-theme-source", source = p.source.as_str());
    theme_card_of(ui, ThemeCard { name: &p.name, by: &by, tip: &tip, image: built_in_picture(&p.id), badge: None }, w, selected, accent)
}

/// A built-in theme's picture: the player with it on, the same song and line in each.
fn built_in_picture(id: &str) -> Option<egui::ImageSource<'static>> {
    match id {
        "aeri" => Some(("bytes://theme/aeri.webp", include_bytes!("../../assets/themes/previews/aeri.webp")).into()),
        "classic" => Some(("bytes://theme/classic.webp", include_bytes!("../../assets/themes/previews/classic.webp")).into()),
        _ => None,
    }
}

fn theme_card_of(ui: &mut Ui, card: ThemeCard, w: f32, selected: bool, accent: Color32) -> egui::Response {
    let img_h = (w * 0.625).round();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, img_h + 52.0), Sense::click());
    let resp = named(resp, &tr!("extra-theme-accessible-name", name = card.name)).on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.2);
    let img = Rect::from_min_size(rect.min, vec2(w, img_h));
    let painter = ui.painter();
    painter.rect_filled(rect.expand(6.0), theme::corner(16.0), theme::glass(0.04 * h + 0.06 * s));
    // A small abstract of the look, for a theme with no picture.
    painter.rect_filled(img, theme::corner(10.0), Color32::from_rgb(22, 18, 28));
    let c = img.center();
    painter.circle_filled(c - vec2(w * 0.18, 0.0), img_h * 0.42, theme::with_alpha(accent, 0.35));
    painter.circle_filled(c + vec2(w * 0.2, img_h * 0.1), img_h * 0.36, theme::with_alpha(Color32::from_rgb(110, 80, 200), 0.3));
    painter.rect_filled(Rect::from_center_size(c - vec2(w * 0.22, 0.0), Vec2::splat(img_h * 0.42)), 6.0, theme::glass_panel(0.25));
    for (i, len) in [0.34f32, 0.42, 0.28].iter().enumerate() {
        let y = c.y - img_h * 0.12 + i as f32 * img_h * 0.13;
        let a = if i == 1 { 0.9 } else { 0.35 };
        painter.rect_filled(Rect::from_min_size(pos2(c.x - w * 0.02, y), vec2(w * len, img_h * 0.07)), 4.0, theme::with_alpha(Color32::WHITE, a));
    }
    // Over it once it's loaded, cropped to the card: until then, or without one, the abstract.
    if let Some(image) = card.image
        && let Ok(egui::load::TexturePoll::Ready { texture }) = egui::Image::new(image).load_for_size(ui.ctx(), img.size())
    {
        let (have, want) = (texture.size.x / texture.size.y.max(1.0), img.width() / img.height());
        let part = if have > want { vec2(want / have, 1.0) } else { vec2(1.0, have / want.max(f32::EPSILON)) };
        let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
        egui::Image::from_texture(texture).uv(uv).corner_radius(theme::corner(10.0)).paint_at(ui, img);
    }
    if h > 0.0 {
        painter.rect_filled(img, theme::corner(10.0), theme::glass(0.06 * h));
    }
    if let Some(text) = card.badge {
        let g = widgets::galley(ui, text, theme::semibold(12.0), theme::on_fill(accent), w - 60.0);
        let badge = Rect::from_min_size(img.min + vec2(8.0, 8.0), g.size() + vec2(16.0, 8.0));
        painter.rect_filled(badge, badge.height() / 2.0, accent);
        painter.galley(badge.center() - g.size() / 2.0, g, theme::on_fill(accent));
    }
    if s > 0.0 {
        painter.rect_stroke(img.expand(2.0), theme::corner(12.0), egui::Stroke::new(2.5, theme::with_alpha(Color32::WHITE, s)), egui::StrokeKind::Outside);
        let badge = pos2(img.right() - 18.0, img.top() + 18.0);
        painter.circle_filled(badge, 12.0 * s, Color32::WHITE);
        widgets::icon_at(ui, badge, icon::CHECK, 14.0 * s, Color32::from_gray(15));
    }
    let name_y = img.bottom() + 10.0;
    widgets::text_at(ui, pos2(rect.left() + 2.0, name_y), card.name, theme::semibold(14.5), theme::text(), w - 4.0);
    widgets::text_at(ui, pos2(rect.left() + 2.0, name_y + 20.0), card.by, theme::regular(12.0), theme::text_faint(), w - 4.0);
    if card.tip.is_empty() {
        return resp;
    }
    resp.on_hover_ui(|ui| {
        ui.add(egui::Label::new(egui::RichText::new(card.tip).font(theme::regular(12.0)).color(theme::text_dim())).extend());
    })
}

#[cfg(test)]
mod settings_search_tests {
    use super::*;

    #[test]
    fn every_built_in_theme_has_its_own_picture() {
        let mut seen = Vec::new();
        for p in crate::preset::all() {
            let Some(egui::ImageSource::Bytes { bytes, .. }) = built_in_picture(&p.id) else { panic!("no picture for {}", p.id) };
            assert!(image::load_from_memory(&bytes).is_ok(), "{}", p.id);
            assert!(!seen.contains(&bytes.to_vec()), "{}", p.id);
            seen.push(bytes.to_vec());
        }
    }

    #[test]
    fn song_info_search_matches_labels_english_names_and_codes() {
        use super::super::find::fold;
        for query in ["Română", "romana", "Romanian", "RO", ""] {
            assert!(song_info_matches("ro", "Română", "Romanian", &fold(query)));
        }
        assert!(song_info_matches("de", "German (Deutsch)", "German", "deutsch"));
        assert!(song_info_matches("DE", "Germania", "Germany", "de"));
        assert!(song_info_matches("DE", "Germania", "Germany", "germany"));
        assert!(song_info_matches("zh-CN", "Chinese (Simplified)", "Chinese (Simplified)", "zh"));
        assert!(song_info_matches("pt-BR", "Português (Brasil)", "Portuguese (Brazil)", "pt-br"));
        assert!(!song_info_matches("RO", "România", "Romania", "germany"));
    }

    #[test]
    fn lyrics_language_search_ignores_accents_and_accepts_codes() {
        let ro = LyricsLanguage::new("ro", "ro", "Română");
        let de = LyricsLanguage::new("de", "de", "Germană");
        assert!(ro.matches("romana"));
        assert!(ro.matches(&super::super::find::fold("MÂNĂ")));
        assert!(de.matches("germana"));
        assert!(de.matches("de"));
        assert!(de.matches(""));
        assert!(!de.matches("romana"));
    }

    #[test]
    fn lyrics_exceptions_accept_native_and_english_names_without_changing_the_label() {
        use super::super::find::fold;
        let ro = LyricsLanguage::new("ro", "ro", "Romanian");
        assert!(ro.matches(&fold("ROMÂNĂ")));
        assert!(ro.matches("romana"));
        assert_eq!(ro.name, "Romanian");
        let ja = LyricsLanguage::new("ja", "ja", "Japoneză");
        for query in ["日本語", "Japanese", "japoneza", "ja"] {
            assert!(ja.matches(&fold(query)), "{query}");
        }
        let zh = LyricsLanguage::new("zh", "zh-CN", "Chinese (Simplified)");
        assert!(zh.matches("中文"));
        assert_eq!(zh.name, "Chinese");
        assert!(!zh.matches("simplified"));
    }

    #[test]
    fn a_new_theme_says_how_old_it_is_and_never_its_downloads() {
        let now = 1_798_515_650_948;
        let card = |owner: &str, published| themes_site::Card { slug: "soft".into(), name: "Soft".into(), owner: owner.into(), image: None, downloads: 3, published };
        assert_eq!(theme_by(&card("someone", Some(now)), ThemeSort::New, now, 0, 40), "by someone · today");
        assert_eq!(theme_by(&card("", Some(now)), ThemeSort::New, now, 0, 40), "today");
        assert_eq!(theme_by(&card("someone", None), ThemeSort::New, now, 0, 40), "by someone");
        assert_eq!(theme_by(&card("", None), ThemeSort::New, now, 0, 40), "");
        assert_eq!(theme_by(&card("someone", Some(now)), ThemeSort::Popular, now, 0, 40), "by someone · 3 downloads");
        // Cut to fit, it's the name that's shorter.
        assert_eq!(theme_by(&card("huancaromeronillsbrayan12-art", Some(now)), ThemeSort::New, now, 0, 10), "by huancarom… · today");
        assert_eq!([1, 9, 10, 300].map(unseen_label), ["1", "9", "9+", "9+"]);
    }

    use super::settings_words as words;

    #[test]
    fn settings_ignore_accents_in_queries_sections_and_labels() {
        assert!(words_match(&words("redare automata"), "Redare", "Redare automată"));
        assert!(words_match(&words("tastatura ÎNAINTE"), "Comenzi rapide de la tastatură", "Înainte"));
        assert!(words_match(&words("automată"), "Redare", "Automata"));
        assert!(!words_match(&words("redare manuala"), "Redare", "Redare automată"));
    }

    #[test]
    fn either_spelling_finds_the_search_bar_and_no_theme() {
        for q in ["centered", "centred", "centred search bar"] {
            assert!(words_match(&words(q), "Appearance", "Centered search bar"), "{q}");
            assert!(!crate::preset::all().iter().any(|p| words_match(&words(q), "Themes", &format!("{} {} {}", p.name, p.creators.join(" "), p.blurb))), "{q}");
        }
        assert!(words_match(&words("color"), "Appearance", "Accent colour"));
        // Half typed, as it's spelt there.
        assert!(words_match(&words("colou"), "Themes", "Album-art colours"));
    }

    /// "mini" isn't found inside "Minimal" in a theme's description, unless it's the word
    /// still being typed. A setting's name still has words inside others.
    #[test]
    fn a_short_word_is_a_whole_word_in_a_theme() {
        let q = words("pill mini player");
        assert!(words_match(&q, "Window", "Pill mini player"));
        assert!(!crate::preset::all().iter().any(|p| theme_match(&q, "Themes", &format!("{} {} {}", p.name, p.creators.join(" "), p.blurb))));
        assert!(theme_match(&words("pill mini"), "Themes", "Minimal dark skin with a pill player bar"));
        assert!(theme_match(&words("tab bar"), "Themes", "Tabs in the top bar"));
        assert!(!theme_match(&words("tab bar"), "Themes", "Table in the top bar"));
        assert!(words_match(&words("auto play"), "Playback", "Autoplay"));
        assert!(words_match(&words("fade length"), "Playback", "Crossfade length"));
        assert!(words_match(&words("速度"), "再生", "再生速度"));
    }

    #[test]
    fn every_word_has_to_be_there_in_any_case() {
        assert!(words_match(&words("Close TRAY"), "Window", "Close to tray"));
        assert!(!words_match(&words("close discord"), "Window", "Close to tray"));
    }

    #[test]
    fn a_section_s_name_counts_for_its_rows() {
        assert!(words_match(&words("network"), "Network", "Test connection"));
        assert!(words_match(&words("network test"), "Network", "Test connection"));
    }

    /// Whether `control` ran for a row, and how much room the section took, while
    /// searching for `q`.
    fn section_with_a_row(q: &str) -> (bool, f32) {
        let ctx = egui::Context::default();
        let (mut ran, mut height) = (false, 0.0);
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
        let mut output = ctx.run_ui(raw, |ui| {
            FILTER.set(SettingsFilter { words: words(q), ..Default::default() });
            let top = ui.cursor().top();
            settings_section(ui, "Window", None, None, |ui| {
                setting_row_buttons(ui, "Close to tray", Some("Keeps the music playing."), &["Hide now", "Quit"], |_| ran = true);
            });
            height = ui.cursor().top() - top;
            FILTER.take();
        });
        output.textures_delta.clear();
        (ran, height)
    }

    #[test]
    fn a_section_with_nothing_found_takes_no_room() {
        let (ran, height) = section_with_a_row("discord");
        assert!(!ran);
        assert_eq!(height, 0.0);
    }

    #[test]
    fn a_section_with_a_match_shows_it() {
        let (ran, height) = section_with_a_row("music");
        assert!(ran);
        assert!(height > 60.0, "the heading and the row need room, got {height}");
    }

    #[test]
    fn a_row_is_found_by_its_buttons() {
        for q in ["hide now", "QUIT", "tray quit", "window hide", "hid"] {
            assert!(section_with_a_row(q).0, "{q}");
        }
        assert!(!section_with_a_row("quit discord").0);
    }

    #[test]
    fn check_now_still_finds_the_row_while_it_checks() {
        use crate::update::State;
        let version = || "1.0.0".to_owned();
        let check = tr!("settings-check-now");
        for state in [State::Idle, State::Checking, State::Downloading { version: version(), percent: 5 }, State::UpToDate, State::Failed(String::new())] {
            assert_eq!(update_button(Some(&state)), check);
        }
        let ready = State::Ready { version: version(), installer: Default::default() };
        assert_eq!(update_button(Some(&ready)), tr!("settings-restart-to-update"));
    }

    #[test]
    fn rows_elsewhere_are_never_filtered() {
        // Jam and transfer use the same rows, with no search on their pages.
        assert!(!filtering());
        assert!(filter_hit("anything at all"));
    }
}

#[cfg(test)]
mod album_artist_tests {
    use super::{by_album_artists, page_artists, row_artists};
    use crate::backend::Collection;
    use crate::model::Link;

    fn names(n: &[&str]) -> Vec<Link> {
        n.iter().map(|n| Link { name: (*n).to_owned(), id: None }).collect()
    }

    /// A solo album's songs leave their artists out; a feature and a compilation's song
    /// name theirs. A duo's names in another order are still the album's.
    #[test]
    fn only_songs_by_others_than_the_album_artists_name_them() {
        let album = names(&["Lead"]);
        assert!(by_album_artists(&names(&["Lead"]), &album));
        assert!(!by_album_artists(&names(&["Lead", "Guest"]), &album));
        assert!(!by_album_artists(&names(&["Someone"]), &names(&["Various Artists"])));
        assert!(by_album_artists(&names(&["B", "A"]), &names(&["A", "B"])));
        assert!(!by_album_artists(&names(&["Lead"]), &[]));
        assert!(by_album_artists(&names(&["LEAD"]), &album));
        // Two artists of one name are told apart by their profiles.
        let linked = |id: &str| vec![Link { name: "Nova".to_owned(), id: Some(id.to_owned()) }];
        assert!(by_album_artists(&linked("UC_a"), &linked("UC_a")));
        assert!(!by_album_artists(&linked("UC_b"), &linked("UC_a")));
    }

    /// With the artist column on, an album's rows still have none, a feature's and a
    /// compilation's too; other lists get it.
    #[test]
    fn an_albums_rows_have_no_artist_column_even_when_it_is_on() {
        let album = names(&["Lead"]);
        assert_eq!(row_artists(&names(&["Lead"]), Some(&album), true), (true, false));
        assert_eq!(row_artists(&names(&["Lead", "Guest"]), Some(&album), true), (false, false));
        assert_eq!(row_artists(&names(&["Someone"]), Some(&names(&["Various Artists"])), true), (false, false));
        assert_eq!(row_artists(&names(&["Lead", "Guest"]), None, true), (false, true));
        assert_eq!(row_artists(&names(&["Lead", "Guest"]), None, false), (false, false));
    }

    /// Every episode on a show's page is by the show, so its rows don't repeat it; the
    /// page's own artists are the channel it's from. An album's are still its own.
    #[test]
    fn a_shows_rows_dont_repeat_the_show() {
        let page = |id: &str, is_album: bool| Collection {
            id: id.to_owned(),
            is_album,
            album_explicit: false,
            save_id: None,
            mix: None,
            title: "Radiolab".to_owned(),
            subtitle: String::new(),
            artists: names(&["WNYC Studios"]),
            description: None,
            thumbs: Vec::new(),
            tracks: Vec::new(),
            album_credit_videos: Vec::new(),
            other_versions: Vec::new(),
            set_ids: Vec::new(),
            count: None,
            owned: false,
            sorts: Vec::new(),
            suggestions_token: None,
        };
        let episode = [Link { name: "Radiolab".to_owned(), id: Some("MPSPPL1".to_owned()) }];
        let show = page("MPSPPL1", false);
        assert_eq!(row_artists(&episode, Some(&page_artists(&show)), true), (true, false));
        assert_eq!(row_artists(&names(&["Someone"]), Some(&page_artists(&show)), true), (false, false));
        assert_eq!(*page_artists(&page("MPREb_1", true)), names(&["WNYC Studios"]));
    }
}

#[cfg(test)]
mod eq_preset_tests {
    #[test]
    fn every_equalizer_preset_has_a_message() {
        for (name, _) in &crate::audio::eq::PRESETS {
            assert!(super::eq_preset_message(name).is_some(), "{name}");
        }
    }
}

#[cfg(test)]
mod tempo_tests {
    #[test]
    fn speed_and_effects_say_why_they_are_not_heard() {
        use super::tempo_unused;
        assert_eq!(tempo_unused(false, false), None);
        let (jam, phone) = (tempo_unused(true, false).unwrap(), tempo_unused(false, true).unwrap());
        assert!(jam != phone && !phone.is_empty());
    }
}

#[cfg(test)]
mod speed_dial_tests {
    use super::{CARD, CARD_WIDE, Card, Target, Track, same_home_section, speed_dial_columns, speed_dial_rows, speed_dial_songs, speed_dial_two_rows, speed_dial_wide};

    fn item(video: bool) -> Card {
        Card { title: String::new(), subtitle: String::new(), thumbs: Vec::new(), target: Target::Song(Track { video, ..Default::default() }), round: false, links: Vec::new(), album: None, album_explicit: false }
    }

    fn shelf_width(columns: usize) -> f32 {
        columns as f32 * (CARD + 18.0) - 18.0
    }

    /// Two rows while their columns reach the page's edge, so the shelf pages by as many
    /// cards as two rows show.
    #[test]
    fn two_rows_where_their_columns_fill_the_page() {
        // The account's shelf has 17 cards: nine columns, the last holding one.
        assert_eq!(speed_dial_rows(17, 6), 2);
        assert_eq!(speed_dial_rows(17, 9), 2);
        assert_eq!(speed_dial_rows(20, 10), 2);
    }

    /// A wide page that two rows would leave empty at its end gets one row instead.
    #[test]
    fn one_row_where_two_would_end_short() {
        assert_eq!(speed_dial_rows(20, 11), 1);
        assert_eq!(speed_dial_rows(20, 12), 1);
        // Every card fits in one row.
        assert_eq!(speed_dial_rows(17, 20), 1);
        assert_eq!(speed_dial_rows(1, 6), 1);
    }

    /// Hidden under one name, Listen again stays hidden under the other.
    #[test]
    fn hidden_listen_again_and_speed_dial_are_one_section() {
        assert!(same_home_section("Listen again", "Speed dial"));
        assert!(same_home_section("Speed dial", "Listen again"));
        assert!(same_home_section("Covers", "Covers"));
        assert!(!same_home_section("Listen again", "Quick picks"));
        assert!(!same_home_section("Covers", "Speed dial"));
    }

    /// With widescreen cards off, or no video in the shelf, the speed dial keeps its
    /// square columns, videos included.
    #[test]
    fn square_columns_unless_widescreen_has_a_video_to_show() {
        let (song, video) = (item(false), item(true));
        assert!(!speed_dial_wide(&[&song, &video, &video], false));
        assert!(!speed_dial_wide(&[&song, &song, &song], true));
        assert!(speed_dial_wide(&[&song, &video, &song], true));
    }

    /// Both rows sit in the same columns, so they scroll as one: one scroller, one offset,
    /// and the same cut at the edges in the top row and the bottom row alike.
    #[test]
    fn widescreen_rows_share_their_columns() {
        let (song, video) = (item(false), item(true));
        let cards = [&song, &video, &song, &song, &video, &song, &song];
        let columns = speed_dial_columns(&cards, true);
        assert_eq!(columns, [(CARD, vec![0, 2]), (CARD_WIDE, vec![1, 4]), (CARD, vec![3, 5]), (CARD, vec![6])]);
        // Every card is in exactly one column, and every column holds the same shape.
        let mut all: Vec<usize> = columns.iter().flat_map(|(_, s)| s.clone()).collect();
        all.sort_unstable();
        assert_eq!(all, (0..cards.len()).collect::<Vec<_>>());
        for (w, stack) in &columns {
            assert!(stack.iter().all(|&i| super::card_width(cards[i], true) == *w));
        }

        // An unpaired video goes at the end rather than leaving a half-empty column mid-shelf.
        let one_video = [&video, &song, &song, &song, &song];
        assert_eq!(speed_dial_columns(&one_video, true), [(CARD, vec![1, 2]), (CARD, vec![3, 4]), (CARD_WIDE, vec![0])]);
    }

    /// The widescreen speed dial falls back to one row where two would end short.
    #[test]
    fn widescreen_two_rows_only_while_they_reach_the_edge() {
        let widths = [CARD, CARD_WIDE, CARD, CARD, CARD_WIDE, CARD];
        let row = widths.iter().sum::<f32>() + 18.0 * 5.0;
        assert!(speed_dial_two_rows(&widths, shelf_width(6), 18.0));
        assert!(speed_dial_two_rows(&widths, row, 18.0));
        assert!(!speed_dial_two_rows(&widths, shelf_width(9), 18.0));
        assert!(!speed_dial_two_rows(&[CARD_WIDE], shelf_width(6), 18.0));
    }

    /// Shuffle plays the shelf's songs, not its artists, albums and playlists.
    #[test]
    fn shuffle_takes_only_the_songs() {
        let song = |id: &str| Card { target: Target::Song(Track { id: id.into(), ..Default::default() }), ..item(false) };
        let (a, artist, b) = (song("a"), Card { target: Target::Artist("UC1".into()), ..item(false) }, song("b"));
        let ids: Vec<String> = speed_dial_songs(&[&a, &artist, &b]).into_iter().map(|t| t.id).collect();
        assert_eq!(ids, ["a", "b"]);
        assert!(speed_dial_songs(&[&artist]).is_empty());
    }
}

#[cfg(test)]
mod transfer_pick_tests {
    use super::*;

    fn rows(transfer_pick: bool) -> Rows {
        Rows { current: Default::default(), playing: false, accent: Color32::RED, now: 0.0, hide_explicit: false, hiding: Default::default(), replays: false, transfer_pick, artist_column: false }
    }

    /// While a transfer match is chosen, a song row picks its song; the header's Play,
    /// Resume and Radio pills don't go through rows, so they still play.
    #[test]
    fn only_a_song_row_picks_a_transfer_match() {
        let track = |id: &str| Track { id: id.into(), ..Track::default() };
        let list = vec![track("a"), track("b")];
        match rows(true).play(Action::Play(list.clone(), 1)) {
            Action::TransferPick(t) => assert_eq!(t.id, "b"),
            _ => panic!("a row picks"),
        }
        match rows(true).play(Action::PlayFound(list.clone(), 0)) {
            Action::TransferPick(t) => assert_eq!(t.id, "a"),
            _ => panic!("a found row picks"),
        }
        assert!(matches!(rows(false).play(Action::Play(list.clone(), 1)), Action::Play(_, 1)));
        assert!(matches!(rows(true).play(Action::Play(vec![], 0)), Action::Play(..)));
        // Not a row: an album's Play, Shuffle and a radio still play.
        assert!(matches!(rows(true).play(Action::PlayCollection(Target::Album("MPRE1".into()), false)), Action::PlayCollection(..)));
        assert!(matches!(rows(true).play(Action::Shuffle(list.clone())), Action::Shuffle(_)));
        assert!(matches!(rows(true).play(Action::Radio(track("a"))), Action::Radio(_)));
    }

    /// A Home or Explore song grid's row picks too, and otherwise starts the song's radio.
    #[test]
    fn a_song_grid_row_picks_a_transfer_match() {
        let t = Track { id: "c".into(), ..Track::default() };
        assert!(matches!(rows(true).open_song(t.clone()), Action::TransferPick(p) if p.id == "c"));
        assert!(matches!(rows(false).open_song(t), Action::Open(Target::Song(p)) if p.id == "c"));
    }
}

#[cfg(test)]
mod collection_duration_tests {
    use super::{collection_duration, length_line};
    use crate::backend::Collection;

    #[test]
    fn a_playlist_s_count_shows_once_and_its_length_when_all_of_it_is_here() {
        let tracks = vec![crate::model::Track::default(); 2];
        let playlist = Collection { count: Some(300), tracks: tracks.clone(), ..Default::default() };
        assert_eq!(length_line(&playlist, 256, false).trim(), "");
        assert_eq!(length_line(&playlist, 256, true), "4 min, 16 sec");
        // An album's byline has no count.
        let album = Collection { is_album: true, tracks, ..Default::default() };
        assert_eq!(length_line(&album, 256, true), "2 songs • 4 min, 16 sec");
    }

    #[test]
    fn uses_seconds_and_minutes_below_an_hour() {
        assert_eq!(collection_duration(39), "39 sec");
        assert_eq!(collection_duration(60), "1 min");
        assert_eq!(collection_duration(256), "4 min, 16 sec");
    }

    #[test]
    fn uses_hours_and_minutes_without_seconds() {
        assert_eq!(collection_duration(3_600), "1 hr");
        assert_eq!(collection_duration(3_600 + 23 * 60 + 59), "1 hr, 23 min");
    }

    #[test]
    fn stays_in_hours_and_minutes_from_a_day_up() {
        assert_eq!(collection_duration(86_400), "24 hr");
        assert_eq!(collection_duration(86_400 + 45 * 60), "24 hr, 45 min");
        assert_eq!(collection_duration(86_400 + 3 * 3_600 + 59 * 60 + 59), "27 hr, 59 min");
        assert_eq!(collection_duration(5 * 86_400 + 60), "120 hr, 1 min");
    }

    #[test]
    fn edges_stay_in_the_smaller_unit() {
        assert_eq!(collection_duration(0), "0 sec");
        assert_eq!(collection_duration(59), "59 sec");
        assert_eq!(collection_duration(3_599), "59 min, 59 sec");
        assert_eq!(collection_duration(86_399), "23 hr, 59 min");
        assert_eq!(collection_duration(86_400 + 59), "24 hr");
    }
}

#[cfg(test)]
mod artist_button_tests {
    use egui::{Pos2, RawInput, Rect, vec2};

    use super::artist_buttons;
    use crate::backend::ArtistPage;
    use crate::model::Track;

    fn page() -> ArtistPage {
        ArtistPage {
            id: "UCa".into(),
            name: "A".into(),
            banner: Vec::new(),
            subscribers: None,
            monthly_audience: None,
            subscribed: false,
            channel_id: Some("UCa".into()),
            mix: None,
            asked: std::time::Instant::now(),
            description: None,
            top: vec![Track { id: "a".into(), ..Track::default() }],
            top_playlist: None,
            releases: Vec::new(),
            videos: Vec::new(),
            library: Vec::new(),
            library_list: None,
            playlists: Vec::new(),
            similar: Vec::new(),
        }
    }

    #[test]
    fn the_buttons_stay_on_the_page_however_narrow_it_is() {
        let labels = [crate::tr!("ui-play"), crate::tr!("ui-shuffle"), crate::tr!("ui-radio"), crate::tr!("ui-subscribe"), crate::tr!("ui-hide-artist")];
        let page = page();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        for subscribing in [false, true] {
            for width in (160..=800).step_by(10).map(|w| w as f32) {
                let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))), ..Default::default() };
                let mut row = Rect::NOTHING;
                let mut out = ctx.run_ui(raw, |ui| {
                    artist_buttons(ui, &page, page.top.iter(), Vec::new(), false, subscribing, &mut Vec::new());
                    row = ui.min_rect();
                });
                out.textures_delta.clear();
                let nodes = out.platform_output.accesskit_update.unwrap().nodes;
                let at = labels.map(|label| {
                    let b = nodes.iter().find(|(_, n)| n.label() == Some(label)).and_then(|(_, n)| n.bounds()).unwrap();
                    Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32))
                });
                assert!(row.right() <= width, "the page is {} wide at {width}", row.right());
                for (i, r) in at.iter().enumerate() {
                    assert!(r.right() <= width, "{} ends at {} at {width}", labels[i], r.right());
                    // After the one before it, or first in a row of its own.
                    let after = i > 0 && r.top() == at[i - 1].top() && r.left() > at[i - 1].right();
                    let new_row = r.left() == at[0].left() && (i == 0 || r.top() > at[i - 1].bottom());
                    assert!(after || new_row, "{} is at {r:?} at {width}, after {:?}", labels[i], i.checked_sub(1).map(|i| at[i]));
                }
            }
        }
    }
}

#[cfg(test)]
mod song_grid_tests {
    use std::collections::HashSet;

    use egui::{Color32, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    use super::{Rows, song_grid};
    use crate::model::Track;
    use crate::ui::{Action, widgets::PlayingSong};

    fn rows(hide_explicit: bool) -> Rows {
        Rows {
            current: PlayingSong::default(),
            playing: false,
            accent: Color32::WHITE,
            now: 0.0,
            hide_explicit,
            hiding: Default::default(),
            replays: false,
            transfer_pick: false,
            artist_column: false,
        }
    }

    fn track(id: &str, explicit: bool) -> Track {
        Track { id: id.into(), title: id.into(), explicit, ..Track::default() }
    }

    fn play_all_center(ctx: &egui::Context, rows_ctx: &Rows, tracks: &[Track], play_all: bool) -> Option<Pos2> {
        let liked = HashSet::new();
        let mut acts = Vec::new();
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            song_grid(ui, rows_ctx, &liked, &mut acts, "test-shelf", "Song mixes", None, tracks, 4, play_all, false, None);
        });
        out.textures_delta.clear();
        let label = crate::tr!("ui-play-all");
        out.platform_output.accesskit_update.as_ref().and_then(|u| {
            u.nodes.iter().find_map(|(_, node)| {
                (node.label() == Some(label)).then_some(node.bounds()?).map(|b| pos2((b.x0 as f32 + b.x1 as f32) * 0.5, (b.y0 as f32 + b.y1 as f32) * 0.5))
            })
        })
    }

    #[test]
    fn play_all_queues_only_visible_songs_and_skips_podcasts() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let liked = HashSet::new();
        let tracks = [track("a", false), track("b", true), track("c", false)];
        let rows_ctx = rows(true);

        // First render finds the Play all pill; clicking it queues only the non-explicit songs.
        let center = play_all_center(&ctx, &rows_ctx, &tracks, true).expect("Play all button missing");
        let mut acts = Vec::new();
        for events in [
            vec![Event::PointerMoved(center), Event::PointerButton { pos: center, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
            vec![Event::PointerButton { pos: center, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }],
        ] {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 400.0))), events, ..Default::default() };
            ctx.run_ui(raw, |ui| {
                song_grid(ui, &rows_ctx, &liked, &mut acts, "test-shelf", "Song mixes", None, &tracks, 4, true, false, None);
            }).textures_delta.clear();
        }
        assert_eq!(acts.len(), 1);
        match &acts[0] {
            Action::PlayAll(queued) => {
                let ids: Vec<&str> = queued.iter().map(|t| t.id.as_str()).collect();
                assert_eq!(ids, ["a", "c"]);
            }
            _ => panic!("expected PlayAll"),
        }

        // Podcast episode shelves and shelves with every track hidden don't show Play all.
        assert!(play_all_center(&ctx, &rows_ctx, &tracks, false).is_none());
        assert!(play_all_center(&ctx, &rows_ctx, &[track("b", true)], true).is_none());
    }
}

#[cfg(test)]
mod pinned_device_tests {
    use super::{card_label, pin_choices};
    use crate::audio::OutputDevice;
    use crate::destination::Destination;

    fn card(id: &str, name: &str) -> OutputDevice {
        OutputDevice { id: id.to_owned(), name: name.to_owned() }
    }

    /// A pinned card that's unplugged says so, as Play on does, rather than its name alone:
    /// the system's default plays in its place.
    #[test]
    fn a_card_not_listed_is_not_connected() {
        let listed = [card("a", "Desk Speakers"), card("b", "USB Headset")];
        assert_eq!(card_label("b", "Old name", &listed), Ok("USB Headset".to_owned()));
        let missing = card_label("c", "Studio Monitors", &listed).unwrap_err();
        assert!(missing.contains("Studio Monitors") && missing.contains("not connected"), "{missing}");
        assert!(card_label("c", "", &listed).unwrap_err().contains('?'));
        // Nothing listed (not looked yet, or the system wouldn't say): the saved name.
        assert_eq!(card_label("c", "Studio Monitors", &[]), Ok("Studio Monitors".to_owned()));
    }

    #[test]
    fn a_pin_picker_leaves_out_the_other_pins_card() {
        let listed = [card("a", "Desk Speakers"), card("b", "USB Headset"), card("c", "HDMI")];
        let ids = |other: Option<&super::super::Pin>| pin_choices(&listed, other).map(|d| d.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids(None), ["a", "b", "c"]);
        assert_eq!(ids(Some(&(Destination::Local(Some("b".into())), "USB Headset".into()))), ["a", "c"]);
        // A pin on something that isn't a listed card hides nothing.
        assert_eq!(ids(Some(&(Destination::Local(None), String::new()))), ["a", "b", "c"]);
    }
}

#[cfg(test)]
mod source_settings_tests {
    use super::*;
    use crate::sources::{AddError, UserSource};

    fn source(url: &str, name: &str) -> UserSource {
        UserSource { url: url.to_owned(), name: name.to_owned(), id: name.to_lowercase(), enabled: true, allow_downloads: true }
    }

    /// All the text drawn for the rows of `list`, in a search for `q`.
    fn rows_drawn(list: &[UserSource], q: &str) -> String {
        rows_tested(list, q, &None)
    }

    /// `rows_drawn`, with a `test` of one of them.
    fn rows_tested(list: &[UserSource], q: &str, test: &super::super::SourceTest) -> String {
        fn text(shape: &egui::Shape, out: &mut String) {
            match shape {
                egui::Shape::Text(t) => {
                    out.push_str(t.galley.text());
                    out.push('\n');
                }
                egui::Shape::Vec(all) => all.iter().for_each(|s| text(s, out)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
        let mut output = ctx.run_ui(raw, |ui| {
            FILTER.set(SettingsFilter { words: q.to_lowercase().split_whitespace().map(str::to_owned).collect(), ..Default::default() });
            settings_section(ui, "Sources", None, None, |ui| assert_eq!(source_rows(ui, list, test), (None, None)));
            FILTER.take();
        });
        output.textures_delta.clear();
        let mut out = String::new();
        output.shapes.iter().for_each(|s| text(&s.shape, &mut out));
        out
    }

    #[test]
    fn a_row_shows_a_source_s_name_and_host_and_never_its_address() {
        let list = [source("https://user:hunter2@example.com/t0ken/abc?key=s3cret", "My server"), source("http://127.0.0.1:8080/priv4te", "Other one")];
        let drawn = rows_drawn(&list, "");
        for shown in ["My server", "example.com", "Other one", "127.0.0.1"] {
            assert!(drawn.contains(shown), "{shown} isn't in {drawn:?}");
        }
        for secret in ["t0ken", "abc", "s3cret", "hunter2", "priv4te", "8080", "https://", "http://"] {
            assert!(!drawn.contains(secret), "{secret} is in {drawn:?}");
        }
        // A search finds a source by its name or its host, and leaves the others out.
        let drawn = rows_drawn(&list, "example.com");
        assert!(drawn.contains("My server") && !drawn.contains("Other one"), "{drawn:?}");
        let drawn = rows_drawn(&list, "other");
        assert!(drawn.contains("127.0.0.1") && !drawn.contains("My server"), "{drawn:?}");
        // With none, there are no rows.
        assert!(!rows_drawn(&[], "").contains("example.com"));
    }

    /// What a test found is said under the source it was of, wherever that has moved to, and
    /// under no other; one of a source that's gone isn't said at all.
    #[test]
    fn a_test_is_said_under_the_source_it_was_of() {
        let list = [source("https://example.com/t0ken", "First"), source("https://example.org/priv4te", "Second")];
        let turned = [list[1].clone(), list[0].clone()];
        let answered = tr!("settings-source-answered");
        for (found, said) in [(None, tr!("settings-checking")), (Some(Ok(())), answered), (Some(Err(AddError::Declined)), source_error(AddError::Declined))] {
            let test = Some((list[1].url.clone(), found));
            let drawn = rows_tested(&list, "", &test);
            assert_eq!(drawn.matches(said).count(), 1, "{drawn:?}");
            assert!(drawn.find(said) > drawn.find("Second"), "{drawn:?}");
            let drawn = rows_tested(&turned, "", &test);
            assert!(drawn.find(said) > drawn.find("Second") && drawn.find(said) < drawn.find("First"), "{drawn:?}");
            for secret in ["t0ken", "priv4te", "https://"] {
                assert!(!drawn.contains(secret), "{secret} is in {drawn:?}");
            }
            // Nor where a search leaves its source out, or its source is gone.
            assert!(!rows_tested(&list, "first", &test).contains(said));
            assert!(!rows_tested(&list[..1], "", &test).contains(said));
        }
        // It's let go of then, once it's done; while it runs no other is started.
        let done = Some((list[1].url.clone(), Some(Ok(()))));
        for (test, list, kept) in [(done.clone(), &list[..], true), (done, &list[..1], false), (Some((list[1].url.clone(), None)), &list[..1], true)] {
            let mut test = test;
            forget_gone(&mut test, list);
            assert_eq!(test.is_some(), kept);
        }
    }

    /// Test asks for the source of its row to be tested, and for no change to the list; while
    /// one runs, no row's does anything. The buttons keep clear of the name and the host in
    /// the smallest window.
    #[test]
    fn a_test_is_asked_for_by_its_row_one_at_a_time() {
        let list = [source("https://example.com/a", "First"), source("https://example.org/b", "Second")];
        // The smallest window, less the page's margins and the card's.
        let w = crate::MIN_SIZE[0] - 48.0 - 40.0;
        let running = Some((list[0].url.clone(), None));
        for (test, asked) in [(&None, Some(1)), (&running, None)] {
            let ctx = egui::Context::default();
            let (mut at, mut got) = (egui::Pos2::ZERO, Vec::new());
            for frame in 0..6 {
                let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                let events = match frame {
                    3 => vec![egui::Event::PointerMoved(at), press(true)],
                    4 => vec![press(false)],
                    _ => Vec::new(),
                };
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(w, 600.0))), events, ..Default::default() };
                let mut output = ctx.run_ui(raw, |ui| got.push(source_rows(ui, &list, test)));
                output.textures_delta.clear();
                let texts: Vec<(String, Rect)> = output.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_owned(), t.visual_bounding_rect())) } else { None }).collect();
                let of = |said: &str| texts.iter().filter(|(text, _)| text == said).map(|(_, r)| *r).collect::<Vec<_>>();
                let buttons = of(tr!("settings-test"));
                assert_eq!(buttons.len(), 2, "{texts:?}");
                at = buttons[1].center();
                let left = of("↑")[1].left();
                assert!(left > of("example.org")[0].right() && left > 200.0 && buttons[1].right() < w, "{texts:?}");
            }
            assert!(got.iter().all(|(change, _)| change.is_none()));
            assert_eq!(got.iter().filter_map(|(_, test)| *test).collect::<Vec<_>>(), asked.into_iter().collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_change_is_made_to_the_row_it_was_asked_of() {
        let list = || vec![source("https://example.com/a", "A"), source("https://example.com/b", "B"), source("https://example.com/c", "C")];
        let after = |change: SourceChange| {
            let mut list = list();
            change.apply(&mut list);
            list.iter().map(|s| format!("{}{}", s.name, if s.enabled { "" } else { " off" })).collect::<Vec<_>>().join(", ")
        };
        assert_eq!(after(SourceChange::Switch(1, false)), "A, B off, C");
        assert_eq!(after(SourceChange::Swap(0, 1)), "B, A, C");
        assert_eq!(after(SourceChange::Swap(2, 1)), "A, C, B");
        assert_eq!(after(SourceChange::Remove(0)), "B, C");
    }

    #[test]
    fn every_source_is_asked_about_before_it_is_added() {
        let (first, second) = (source("https://example.com/a", "A"), source("https://example.com/b", "B"));
        assert!(asks_before_adding(&[], &first));
        // Not only the first.
        assert!(asks_before_adding(std::slice::from_ref(&first), &second));
        assert!(asks_before_adding(&[first.clone(), source("https://example.com/c", "C")], &second));
        // One that's there already isn't asked about: it isn't added.
        assert!(!asks_before_adding(&[first.clone(), second], &first));
        // The question says what the source gets, and whose address it sees.
        let body = tr!("dialog-add-source-body", name = "My server", host = "example.com");
        assert!(body.contains("My server (example.com)") && body.contains("title and artist") && body.contains("up next") && body.contains("download") && body.contains("proxy"), "{body}");
        assert!(!body.contains("length"), "{body}");
    }

    #[test]
    fn each_reason_an_address_cant_be_added_has_its_own_words() {
        let all = [AddError::BadAddress, AddError::Insecure, AddError::Unreachable, AddError::NotAddOn, AddError::NoSearch, AddError::Declined].map(source_error);
        for (i, text) in all.iter().enumerate() {
            assert!(!text.is_empty() && !all[..i].contains(text), "{text:?}");
            // Nothing that says where to get one.
            assert!(!text.contains("example") && !text.contains("www"), "{text:?}");
        }
    }
}

#[cfg(test)]
mod sort_option_tests {
    use super::*;

    #[test]
    fn most_played_is_offered_where_it_makes_sense() {
        let has = |p: &Page, in_library: InLibrary| sort_options(p, in_library).iter().any(|(s, _)| *s == Sort::MostPlayed);
        // Song lists this computer plays: yes.
        assert!(has(&Page::Playlist(super::super::LIKED_MUSIC.into()), InLibrary::No));
        // A playlist's songs have it only when it's in the library (yours or saved); while
        // the library is still loading, it's offered so a remembered one isn't lost.
        assert!(has(&Page::Playlist("PL_other".into()), InLibrary::Yes));
        assert!(has(&Page::Playlist("PL_other".into()), InLibrary::Unknown));
        assert!(!has(&Page::Playlist("PL_other".into()), InLibrary::No));
        assert!(!has(&Page::Playlist("RDCLAK5uy_mix".into()), InLibrary::No));
        assert!(has(&Page::Library(LibTab::Songs), InLibrary::No));
        assert!(has(&Page::Library(LibTab::Saved), InLibrary::No));
        assert!(has(&Page::Library(LibTab::Uploads), InLibrary::No));
        assert!(has(&Page::Library(LibTab::Downloads), InLibrary::No));
        // Episodes, albums, grids and the rest: no.
        assert!(!has(&Page::Playlist("MPSPPL1".into()), InLibrary::Yes));
        assert!(!has(&Page::Album("MPREb_1".into()), InLibrary::Yes));
        assert!(!has(&Page::Library(LibTab::History), InLibrary::No));
        assert!(!has(&Page::Library(LibTab::Cached), InLibrary::No));
        assert!(!has(&Page::Library(LibTab::Recognized), InLibrary::No));
        assert!(!has(&Page::Library(LibTab::Playlists), InLibrary::No));
        assert!(!has(&Page::Library(LibTab::Albums), InLibrary::No));
        assert!(!has(&Page::Library(LibTab::Artists), InLibrary::No));
        assert!(!has(&Page::Library(LibTab::Podcasts), InLibrary::No));
        assert!(sort_options(&Page::Home, InLibrary::No).is_empty());
    }
}

#[cfg(test)]
mod shortcut_table_tests {
    use super::{shortcut_rows, zoom_desc};

    fn find_combo(rows: &[(&str, [&str; 3], usize)], label: &str) -> Vec<String> {
        rows.iter().find(|(l, ..)| *l == label).map(|(_, caps, len)| caps[..*len].iter().map(|s| (*s).to_owned()).collect()).unwrap_or_default()
    }

    #[test]
    fn macos_shortcut_table_uses_cmd_option_and_keeps_ctrl_m() {
        let mac = shortcut_rows(true);
        let cmd = crate::tr!("settings-cmd");
        let opt = crate::tr!("settings-option");
        assert_eq!(find_combo(&mac, crate::tr!("settings-next-previous-song")), [cmd, "→ / ←"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-volume-up-down")), [cmd, "↑ / ↓"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-shortcut-command-palette")), [cmd, "K"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-search")), [cmd, "F"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-refresh-the-page")), [cmd, "R"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-back-forward")), [opt, "← / →"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-shortcut-undo")), [cmd, "Z"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-shortcut-quit")), [cmd, "Q"]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-shortcut-open-settings")), [cmd, ","]);
        assert_eq!(find_combo(&mac, crate::tr!("settings-shortcut-shuffle")), ["S"]);
        // Mini player stays Ctrl+M because Cmd+M is Window › Minimize on macOS.
        assert_eq!(find_combo(&mac, crate::tr!("settings-mini-player-on-off")), [crate::tr!("settings-ctrl"), "M"]);
        assert!(zoom_desc(true).contains(cmd));
    }

    #[test]
    fn non_mac_shortcut_table_uses_ctrl_alt_and_includes_shuffle() {
        let other = shortcut_rows(false);
        assert_eq!(find_combo(&other, crate::tr!("settings-next-previous-song")), [crate::tr!("settings-ctrl"), "→ / ←"]);
        assert_eq!(find_combo(&other, crate::tr!("settings-volume-up-down")), [crate::tr!("settings-ctrl"), "↑ / ↓"]);
        assert_eq!(find_combo(&other, crate::tr!("settings-refresh-the-page")), [crate::tr!("settings-f5-ctrl-r")]);
        assert_eq!(find_combo(&other, crate::tr!("settings-back-forward")), [crate::tr!("settings-alt"), "← / →"]);
        assert_eq!(find_combo(&other, crate::tr!("settings-shortcut-shuffle")), ["S"]);
        assert!(find_combo(&other, crate::tr!("settings-shortcut-open-settings")).is_empty());
        assert!(zoom_desc(false).contains(crate::tr!("settings-ctrl")));
    }
}

#[cfg(test)]
mod list_play_tests {
    use std::collections::HashSet;

    use egui::{Color32, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    use super::{ListCtx, ListFind, Page, Rows, Selection, Sort, list, play_all, play_from};
    use crate::model::{Link, Track};
    use crate::ui::{Action, LibTab, actions::picked_track, widgets};

    fn track(title: &str, artist: &str) -> Track {
        Track {
            id: title.to_owned(),
            title: title.to_owned(),
            artists: vec![Link { name: artist.to_owned(), id: None }],
            ..Track::default()
        }
    }

    /// Long enough (`>= 12`) for `ListFind` to show its search box, with `tracks[0]` sorting
    /// last by title so sorted index `0` differs from `tracks[0]`'s sorted position.
    fn songs() -> Vec<Track> {
        vec![
            track("Zulu", "Daft Punk"),
            track("Bravo", "Angèle"),
            track("Echo", "Dua Lipa"),
            track("Alpha", "Daft Punk"),
            track("Delta", "Other"),
            track("Foxtrot", "Other"),
            track("Golf", "Other"),
            track("Hotel", "Other"),
            track("India", "Other"),
            track("Juliet", "Other"),
            track("Kilo", "Other"),
            track("Lima", "Other"),
        ]
    }

    fn rows(transfer_pick: bool) -> Rows {
        Rows {
            current: widgets::PlayingSong::default(),
            playing: false,
            accent: Color32::WHITE,
            now: 0.0,
            hide_explicit: false,
            hiding: Default::default(),
            replays: false,
            transfer_pick,
            artist_column: false,
        }
    }

    fn find_with_query(page: &Page, tracks: &[Track], query: &str) -> ListFind {
        let ctx = egui::Context::default();
        let mut find = ListFind::default();
        let screen = Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
        let focus = Modifiers::COMMAND | Modifiers::SHIFT;
        ctx.run_ui(
            RawInput {
                screen_rect: screen,
                events: vec![
                    Event::ModifiersChanged(focus),
                    Event::Key { key: Key::F, physical_key: None, pressed: true, repeat: false, modifiers: focus },
                ],
                ..Default::default()
            },
            |ui| {
                find.show(ui, page, tracks, 260.0);
            },
        )
        .textures_delta
        .clear();
        ctx.run_ui(
            RawInput {
                screen_rect: screen,
                events: vec![Event::ModifiersChanged(Modifiers::NONE), Event::Text(query.to_owned())],
                ..Default::default()
            },
            |ui| {
                find.show(ui, page, tracks, 260.0);
            },
        )
        .textures_delta
        .clear();
        assert!(find.searching(page), "find query {query:?} did not stick");
        find
    }

    fn ids(tracks: &[Track]) -> Vec<&str> {
        tracks.iter().map(|t| t.id.as_str()).collect()
    }

    #[test]
    fn unsorted_list_with_find_active_queues_all_tracks_at_full_list_index() {
        let page = Page::Playlist("PL1".into());
        let tracks = songs();
        let find = find_with_query(&page, &tracks, "daft");
        let shown = find.rows(&page, &tracks).expect("narrowed by query");
        assert_eq!(&*shown, &[0, 3]);

        // Clicking the second visible match (`k = 1` -> `i = 3`, "Alpha") emits `Action::Play`
        // with the full underlying list and full-list index `3`, preserving the active query.
        let act = play_from(&find, &page, &tracks, Some(shown[1]));
        assert!(find.searching(&page));
        assert_eq!(picked_track(&act).unwrap().id, "Alpha");
        match &act {
            Action::Play(queued, at) => {
                assert_eq!(*at, 3);
                assert_eq!(ids(queued), ids(&tracks));
                assert_eq!(queued[*at].id, "Alpha");
            }
            _ => panic!("expected Action::Play"),
        }
    }

    #[test]
    fn sorted_list_with_find_active_queues_full_sorted_order_at_clicked_position() {
        let tracks = songs();

        // Title sort: "Alpha" (3) is first (`0`), "Zulu" (0) is last (`11`).
        let playlist = Page::Playlist("PL1".into());
        let mut by_title = find_with_query(&playlist, &tracks, "daft");
        by_title.set_sort(&playlist, Sort::Title);
        let shown = by_title.rows(&playlist, &tracks).expect("narrowed and sorted");
        assert_eq!(&*shown, &[3, 0]);

        // Clicking `i = 0` ("Zulu", visible row `k = 1`) must resolve its sorted position (`11`),
        // not sorted index `0` ("Alpha"), and queue all 12 songs in Title order.
        let act = play_from(&by_title, &playlist, &tracks, Some(shown[1]));
        assert!(by_title.searching(&playlist));
        assert_eq!(picked_track(&act).unwrap().id, "Zulu");
        match &act {
            Action::PlayFound(queued, at) => {
                assert_eq!(queued.len(), tracks.len());
                assert_eq!(*at, 11);
                assert_eq!(queued[0].id, "Alpha");
                assert_eq!(queued[*at].id, "Zulu");
            }
            _ => panic!("expected Action::PlayFound"),
        }

        // Reversed sort on a Library song tab: `tracks` reversed in full, starting at "Alpha" (`8`).
        let history = Page::Library(LibTab::History);
        let mut reversed = find_with_query(&history, &tracks, "daft");
        reversed.set_sort(&history, Sort::Reversed);
        let shown = reversed.rows(&history, &tracks).expect("narrowed and reversed");
        assert_eq!(&*shown, &[3, 0]);

        let act = play_from(&reversed, &history, &tracks, Some(shown[0]));
        assert_eq!(picked_track(&act).unwrap().id, "Alpha");
        match &act {
            Action::PlayFound(queued, at) => {
                let expected: Vec<&str> = tracks.iter().rev().map(|t| t.id.as_str()).collect();
                assert_eq!(ids(queued), expected);
                assert_eq!(*at, 8);
                assert_eq!(queued[*at].id, "Alpha");
            }
            _ => panic!("expected Action::PlayFound"),
        }
    }

    #[test]
    fn play_all_with_find_active_starts_at_top_of_full_or_sorted_list() {
        let page = Page::Playlist("PL1".into());
        let tracks = songs();
        // Query matches only "Echo" (`tracks[2]`), neither index `0` ("Zulu") nor sorted `0` ("Alpha").
        let mut find = find_with_query(&page, &tracks, "echo");
        assert_eq!(find.rows(&page, &tracks).as_deref(), Some(&[2][..]));

        let unsorted = play_all(&find, &page, &tracks);
        assert_eq!(picked_track(&unsorted).unwrap().id, "Zulu");
        match &unsorted {
            Action::Play(queued, at) => {
                assert_eq!(*at, 0);
                assert_eq!(ids(queued), ids(&tracks));
                assert_eq!(queued[0].id, "Zulu");
            }
            _ => panic!("expected Action::Play"),
        }

        find.set_sort(&page, Sort::Title);
        let sorted = play_all(&find, &page, &tracks);
        assert_eq!(picked_track(&sorted).unwrap().id, "Alpha");
        match &sorted {
            Action::PlayFound(queued, at) => {
                assert_eq!(*at, 0);
                assert_eq!(queued.len(), tracks.len());
                assert_eq!(queued[0].id, "Alpha");
            }
            _ => panic!("expected Action::PlayFound"),
        }
    }

    #[test]
    fn clicking_filtered_list_row_plays_full_list_and_keeps_query_and_transfer_pick() {
        let page = Page::Playlist("PL1".into());
        let tracks = songs();
        let liked = HashSet::new();
        let plain = |_: usize, _: &Track| None;

        for (sort, transfer_pick, expected_id, expected_at) in [
            (Sort::Default, false, "Alpha", 3),
            (Sort::Title, false, "Zulu", 11),
            (Sort::Title, true, "Zulu", 11),
        ] {
            let mut find = find_with_query(&page, &tracks, "daft");
            find.set_sort(&page, sort);
            let ctx = egui::Context::default();
            let rows_ctx = rows(transfer_pick);
            let mut sel = Selection::default();
            let mut drag = None;
            let mut acts = Vec::new();
            let (mut top, mut row_h) = (0.0, 56.0);

            let screen = Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
            // Initial layout pass, then press and release on the second visible match (`k = 1`).
            ctx.run_ui(RawInput { screen_rect: screen, ..Default::default() }, |ui| {
                top = ui.cursor().top();
                row_h = widgets::row_height(ui);
                list(ui, &rows_ctx, &liked, &tracks, true, plain, ListCtx { sel: &mut sel, find: &find, drag: &mut drag, movable: false, page: &page, own: false, album: None, playlist_numbers: false }, &mut acts);
            })
            .textures_delta
            .clear();

            let target = pos2(120.0, top + row_h + 14.0);
            for events in [
                vec![Event::PointerMoved(target), Event::PointerButton { pos: target, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
                vec![Event::PointerButton { pos: target, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }],
            ] {
                ctx.run_ui(RawInput { screen_rect: screen, events, ..Default::default() }, |ui| {
                    list(ui, &rows_ctx, &liked, &tracks, true, plain, ListCtx { sel: &mut sel, find: &find, drag: &mut drag, movable: false, page: &page, own: false, album: None, playlist_numbers: false }, &mut acts);
                })
                .textures_delta
                .clear();
            }

            assert!(find.searching(&page));
            assert_eq!(acts.len(), 1);
            if transfer_pick {
                match &acts[0] {
                    Action::TransferPick(t) => assert_eq!(t.id, expected_id),
                    _ => panic!("expected Action::TransferPick"),
                }
            } else {
                assert_eq!(picked_track(&acts[0]).unwrap().id, expected_id);
                match (&acts[0], sort) {
                    (Action::Play(queued, at), Sort::Default) => {
                        assert_eq!(*at, expected_at);
                        assert_eq!(queued.len(), tracks.len());
                        assert_eq!(queued[*at].id, expected_id);
                    }
                    (Action::PlayFound(queued, at), Sort::Title) => {
                        assert_eq!(*at, expected_at);
                        assert_eq!(queued.len(), tracks.len());
                        assert_eq!(queued[*at].id, expected_id);
                    }
                    _ => panic!("unexpected action variant for {sort:?}"),
                }
            }
        }
    }
}
