//! Touch-friendly mobile UI layout: safe-area handling, top search bar, bottom
//! navigation bar, compact docked mini-player, and portrait Now Playing transport.

use egui::{Align2, Color32, Rect, Sense, Ui, Vec2, pos2, vec2};
use egui::epaint::MarginF32;

use super::widgets::{self, icon_at, icon_button, named, paint_cover};
use super::{Action, App, LibTab, Page, Repeat, bar_swipe, fmt_end, fmt_time, ratings, shell};
use crate::link;
use crate::theme::{self, icon};

pub const NAV_BAR_H: f32 = 56.0;
pub const MINI_BAR_H: f32 = 64.0;
pub const NP_TRANSPORT_H: f32 = 116.0;
const MOBILE_MAX_W: f32 = 700.0;

/// Whether the UI should use the touch-friendly mobile layout.
/// Active for `mobile` builds on phone-sized viewports (< 700 pt wide) or when
/// `YTM_MOBILE` is set for desktop testing.
pub fn mobile_layout(ctx: &egui::Context) -> bool {
    is_mobile_width(cfg!(feature = "mobile"), ctx.viewport_rect().width(), super::dev_var("YTM_MOBILE").is_some())
}

fn is_mobile_width(mobile_feature: bool, width: f32, dev_override: bool) -> bool {
    dev_override || (mobile_feature && width < MOBILE_MAX_W)
}

/// Safe-area insets (points) for notches, Dynamic Island, status bars, and gesture bars.
pub fn safe_area(ctx: &egui::Context) -> MarginF32 {
    #[cfg(all(feature = "mobile", target_os = "ios"))]
    if let Some(insets) = crate::mobile::query_ios_insets() {
        return insets;
    }
    let insets = ctx.input(|i| i.safe_area_insets().0);
    #[cfg(all(feature = "mobile", target_os = "ios"))]
    if insets.top == 0.0 && insets.bottom == 0.0 && insets.left == 0.0 && insets.right == 0.0 {
        return crate::mobile::default_ios_safe_insets();
    }
    #[cfg(all(feature = "mobile", target_os = "android"))]
    if insets.top == 0.0 && insets.bottom == 0.0 && insets.left == 0.0 && insets.right == 0.0 {
        return crate::mobile::android_safe_insets();
    }
    insets
}

/// Bottom padding height reserved by mobile bottom bars.
pub(super) fn mobile_bar_height(has_track: bool, np_open: bool, bottom_inset: f32) -> f32 {
    if np_open {
        NP_TRANSPORT_H + bottom_inset
    } else if has_track {
        NAV_BAR_H + MINI_BAR_H + bottom_inset
    } else {
        NAV_BAR_H + bottom_inset
    }
}

/// Mobile top row: contextual back button (or app badge), flexible search pill, and account avatar.
pub(super) fn top_bar(app: &mut App, ui: &mut Ui) {
    let full = ui.max_rect();
    let row_h = 44.0;
    let bar = Rect::from_min_size(full.min, vec2(full.width(), row_h));
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
    row.spacing_mut().item_spacing.x = 8.0;

    let show_back = !app.back.is_empty()
        || !matches!(app.page, Page::Home | Page::Explore | Page::Library(_) | Page::Search(_));
    if show_back {
        if icon_button(&mut row, icon::CHEVRON_LEFT, 22.0, crate::tr!("nav-back"), false).clicked() {
            app.nav_back(row.ctx());
        }
    } else {
        let (badge, resp) = row.allocate_exact_size(Vec2::splat(36.0), Sense::click());
        let resp = named(resp, crate::tr!("settings-home"));
        row.painter().circle_filled(badge.center(), 15.0, app.accent_color());
        widgets::play_triangle(&row, badge.center() + vec2(1.0, 0.0), 6.0, theme::on_fill(app.accent_color()));
        if resp.clicked() {
            app.actions.push(Action::Go(Page::Home));
        }
    }

    let right_reserve = if app.loading { 32.0 } else { 0.0 };
    let search_w = (row.available_width() - right_reserve).max(120.0);
    let (rect, field) = row.allocate_exact_size(vec2(search_w, 38.0), Sense::click());
    let box_r = 19.0;
    let focus = theme::anim_bool(row.ctx(), "mobile-search-focus", app.search_focused, 0.18);
    let fill = theme::glass(0.09 + 0.06 * focus);
    widgets::fill_rounded(&row, rect, box_r, fill);
    row.painter().rect_stroke(
        rect,
        box_r,
        egui::Stroke::new(1.0, theme::glass(0.10 + 0.18 * focus)),
        egui::StrokeKind::Inside,
    );
    icon_at(&row, pos2(rect.left() + 17.0, rect.center().y), icon::SEARCH, 16.0, theme::text_dim());

    let clearable = !app.search_text.is_empty();
    let inner = Rect::from_min_max(
        pos2(rect.left() + 34.0, rect.top() + 3.0),
        pos2(rect.right() - if clearable { 38.0 } else { 14.0 }, rect.bottom() - 3.0),
    );
    if app.search_focused && row.input(|i| link::pasted(&i.events).is_some()) {
        app.search_text.clear();
    }
    let edit = row.put(
        inner,
        egui::TextEdit::singleline(&mut app.search_text)
            .hint_text(
                egui::RichText::new(if app.show_podcasts {
                    crate::tr!("nav-search-podcasts")
                } else {
                    crate::tr!("nav-search-music")
                })
                .color(theme::text_faint()),
            )
            .font(theme::regular(15.0))
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    );
    app.search_rect = Some(rect);
    if std::mem::take(&mut app.search_refocus) {
        edit.request_focus();
    }
    app.search_focused = edit.has_focus();
    if edit.gained_focus() && app.search_text.trim().is_empty() && app.logged_in {
        app.suggest_due = Some(row.input(|i| i.time));
    }
    if clearable {
        let x = Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(34.0));
        let resp = named(row.interact(x, row.scope_id().with("m-search-clear"), Sense::click()), crate::tr!("nav-clear-search"));
        icon_at(&row, x.center(), icon::X, 16.0, theme::text_dim());
        if resp.clicked() {
            app.search_text.clear();
            app.suggestions = Default::default();
            app.suggest_sel = None;
            app.suggest_due = Some(row.input(|i| i.time));
            edit.request_focus();
        }
    }
    if field.clicked() {
        edit.request_focus();
    }
    if edit.changed() {
        app.suggest_sel = None;
        let now = row.input(|i| i.time);
        app.suggest_due = Some(now + 0.22);
        if app.search_text.trim().is_empty() {
            app.suggestions = Default::default();
        }
    }
    if edit.lost_focus() && row.input(|i| i.key_pressed(egui::Key::Enter)) {
        let q = app.search_text.trim().to_owned();
        if let Some(link) = link::parse(&q) {
            app.actions.push(Action::OpenLink(link, false));
        } else if !q.is_empty() {
            app.suggestions = Default::default();
            app.actions.push(Action::Go(Page::Search(q)));
        }
    }

    if app.loading {
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::loader(ui);
        });
    }
    ui.allocate_space(vec2(full.width(), row_h));
}

/// Bottom navigation bar with 4 large touch targets: Home, Explore, Library, Profile.
pub(super) fn bottom_nav(app: &mut App, ui: &mut Ui, bottom_inset: f32) {
    let full = ui.max_rect();
    let look = app.look();
    ui.painter().rect_filled(full, 0.0, shell::bar_fill(look, 0.96));
    ui.painter().hline(full.x_range(), full.top() + 0.5, egui::Stroke::new(1.0, theme::glass(0.08)));

    if let Page::Library(tab) = app.page {
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("mobile-last-lib-tab"), tab));
    }
    let last_lib = ui.ctx().data(|d| d.get_temp::<LibTab>(egui::Id::unique("mobile-last-lib-tab"))).unwrap_or(LibTab::Playlists);

    let bar = Rect::from_min_max(full.min, pos2(full.right(), (full.bottom() - bottom_inset).max(full.top() + 44.0)));
    let col_w = bar.width() / 4.0;
    let accent = app.accent_color();

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tab {
        Home,
        Explore,
        Library,
        Profile,
    }

    let tabs = [
        (Tab::Home, icon::HOUSE, crate::tr!("settings-home"), !app.settings_open && matches!(app.page, Page::Home)),
        (Tab::Explore, icon::COMPASS, crate::tr!("nav-explore"), !app.settings_open && matches!(app.page, Page::Explore | Page::Mood(_))),
        (Tab::Library, icon::LIBRARY, crate::tr!("nav-library"), !app.settings_open && matches!(app.page, Page::Library(_))),
        (Tab::Profile, icon::USER, crate::tr!("nav-profile"), app.settings_open),
    ];

    for (idx, (tab, glyph, label, active)) in tabs.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(bar.left() + col_w * idx as f32, bar.top()), vec2(col_w, bar.height()));
        let resp = named(ui.interact(cell, ui.scope_id().with(("m-nav", idx)), Sense::click()), label);
        let a = theme::anim_bool(ui.ctx(), resp.id.with("a"), active, 0.16);
        let fg = theme::lerp_color(theme::text_dim(), if theme::light() { theme::text() } else { accent }, a);
        let icon_pos = pos2(cell.center().x, cell.top() + 20.0);
        if tab == Tab::Profile && app.logged_in {
            let r = Rect::from_center_size(icon_pos, Vec2::splat(20.0));
            ui.painter().circle_filled(icon_pos, 10.0, theme::lerp_color(accent, Color32::BLACK, 0.35));
            if let Some(avatar) = &app.account_avatar {
                widgets::paint_remote(ui, avatar, r, 10.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            } else {
                let initial = app.account_name.as_deref().and_then(|n| n.chars().next()).unwrap_or('?');
                ui.painter().text(icon_pos, Align2::CENTER_CENTER, initial, theme::bold(11.0), Color32::WHITE);
            }
            if a > 0.01 {
                ui.painter().circle_stroke(icon_pos, 10.5, egui::Stroke::new(1.5, fg));
            }
        } else {
            icon_at(ui, icon_pos, glyph, 20.0, fg);
        }
        let font = if active { theme::semibold(11.0) } else { theme::regular(11.0) };
        ui.painter().text(pos2(cell.center().x, cell.top() + 41.0), Align2::CENTER_CENTER, label, font, fg);
        if resp.clicked() {
            app.queue_open = false;
            app.np_open = false;
            match tab {
                Tab::Home => {
                    app.settings_open = false;
                    app.actions.push(Action::Go(Page::Home));
                }
                Tab::Explore => {
                    app.settings_open = false;
                    app.actions.push(Action::Go(Page::Explore));
                }
                Tab::Library => {
                    app.settings_open = false;
                    app.actions.push(Action::Go(Page::Library(last_lib)));
                }
                Tab::Profile => {
                    app.settings_tab = super::pages::SettingsTab::Account;
                    app.settings_page = true;
                    app.actions.push(Action::Go(Page::Settings));
                }
            }
        }
    }
}

/// Compact docked mini-player shown above the mobile navigation bar.
pub(super) fn mini_player_bar(app: &mut App, ui: &mut Ui, now: f64) {
    let Some(track) = app.current().cloned() else { return };
    let full = ui.max_rect();
    let look = app.look();
    ui.painter().rect_filled(full, 0.0, shell::bar_fill(look, 0.96));
    ui.painter().hline(full.x_range(), full.top() + 0.5, egui::Stroke::new(1.0, theme::glass(0.08)));

    // Swipe up anywhere on the mini-player to open Now Playing.
    bar_swipe::swipe(app, ui.ctx(), full, "mobile-bar", None);

    // Thin progress line along the top edge.
    let status = app.audio.status.clone();
    let total = status
        .duration()
        .map(|d| d.as_secs_f32())
        .or(track.duration.map(|d| d as f32))
        .unwrap_or(0.0);
    let pos = app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0));
    let frac = if total > 0.0 { (pos / total).clamp(0.0, 1.0) } else { 0.0 };
    let accent = app.accent_color();
    let line = Rect::from_min_size(full.min, vec2(full.width(), 2.5));
    ui.painter().rect_filled(line, 0.0, theme::glass(look.chrome.progress_track));
    if frac > 0.0 {
        ui.painter().rect_filled(Rect::from_min_size(line.min, vec2(line.width() * frac, 2.5)), 0.0, accent);
    }

    // Reserve the right side for Like + Play/Pause + Next touch buttons.
    let buttons_w = 132.0;
    let tap_area = Rect::from_min_max(pos2(full.left(), full.top() + 3.0), pos2((full.right() - buttons_w).max(full.left() + 80.0), full.bottom()));
    let tap_resp = named(ui.interact(tap_area, ui.scope_id().with("m-mini-open"), Sense::click()), crate::tr!("ui-open-now-playing"));
    if tap_resp.clicked() {
        app.actions.push(Action::OpenNowPlaying(true));
    }

    let art = Rect::from_center_size(pos2(full.left() + 35.0, full.center().y + 1.0), Vec2::splat(46.0));
    paint_cover(ui, art, &track.thumbs, theme::thumb_radius() + 2.0, 1.0);

    let text_x = art.right() + 12.0;
    let text_w = (tap_area.right() - text_x - 6.0).max(20.0);
    widgets::title_at(ui, pos2(text_x, full.center().y - 16.0), &track.title, track.explicit, theme::semibold(14.5), theme::text(), text_w);
    widgets::text_at(ui, pos2(text_x, full.center().y + 3.0), &track.artist_line(), theme::regular(12.5), theme::text_dim(), text_w);

    let liked = app.heard_liked();
    let like_pos = pos2(full.right() - 108.0, full.center().y + 1.0);
    let like_r = Rect::from_center_size(like_pos, vec2(40.0, 48.0));
    let lresp = named(ui.interact(like_r, ui.scope_id().with(("m-mini-like", &track.id, app.generation)), Sense::click()), if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") });
    let pop = theme::anim_bool(ui.ctx(), ("m-liked", &track.id), liked, 0.25);
    let idle = theme::text_dim();
    let outline = theme::lerp_color(idle, theme::RED, pop);
    ratings::unlike_heart(ui, like_pos, 19.0, pop, outline, theme::RED, 0.0);
    if lresp.clicked()
        && let Some(action) = app.heard_like_action(!liked)
    {
        app.actions.push(action);
    }

    let playing = app.playing() || app.buffering;
    let play_pos = pos2(full.right() - 64.0, full.center().y + 1.0);
    let play_r = Rect::from_center_size(play_pos, vec2(44.0, 48.0));
    let presp = named(ui.interact(play_r, ui.scope_id().with("m-mini-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
    if app.buffering {
        let a = now as f32 * 6.0;
        ui.painter().add(egui::Shape::Path(egui::epaint::PathShape::line(
            (0..16)
                .map(|i| {
                    let t = a + i as f32 * 0.25;
                    play_pos + vec2(t.cos(), t.sin()) * 8.0
                })
                .collect(),
            egui::epaint::PathStroke::new(2.2, theme::text()),
        )));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    } else if playing {
        widgets::pause_bars(ui, play_pos, 7.5, theme::text());
    } else {
        widgets::play_triangle(ui, play_pos, 8.0, theme::text());
    }
    if presp.clicked() {
        app.toggle();
    }

    let next_pos = pos2(full.right() - 22.0, full.center().y + 1.0);
    let next_r = Rect::from_center_size(next_pos, vec2(40.0, 48.0));
    let nresp = named(ui.interact(next_r, ui.scope_id().with("m-mini-next"), Sense::click()), crate::tr!("ui-next"));
    icon_at(ui, next_pos, icon::SKIP_FORWARD, 20.0, theme::text());
    if nresp.clicked() {
        app.next();
    }
}

/// Portrait Now Playing transport bar with touch seek slider and 5 transport controls.
pub(super) fn np_transport_bar(app: &mut App, ui: &mut Ui, now: f64, bottom_inset: f32) {
    let full = ui.max_rect();
    let area = Rect::from_min_max(full.min, pos2(full.right(), (full.bottom() - bottom_inset).max(full.top() + 88.0)));
    let pad_x = 20.0;
    let track = app.current().cloned();
    let status = app.audio.status.clone();
    let total = status
        .duration()
        .map(|d| d.as_secs_f32())
        .or(track.as_ref().and_then(|t| t.duration).map(|d| d as f32))
        .unwrap_or(0.0);
    let pos = app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0));
    let frac = if total > 0.0 { (pos / total).clamp(0.0, 1.0) } else { 0.0 };
    let accent = app.accent_color();

    // Row 1: Seek slider with generous touch hit box and elapsed/remaining labels.
    let seek_hit = Rect::from_min_size(pos2(area.left() + pad_x, area.top() + 6.0), vec2((area.width() - pad_x * 2.0).max(80.0), 28.0));
    let sresp = ui.interact(seek_hit, ui.scope_id().with("m-np-seek"), Sense::click_and_drag());
    let dragging = sresp.dragged_by(egui::PointerButton::Primary);
    if total > 0.0
        && let Some(p) = sresp.interact_pointer_pos()
    {
        let t = ((p.x - seek_hit.left()) / seek_hit.width()).clamp(0.0, 1.0) * total;
        if dragging {
            app.seek_drag = Some(t);
        }
        if sresp.drag_stopped_by(egui::PointerButton::Primary) || sresp.clicked() {
            app.seek_drag = None;
            app.actions.push(Action::Seek(t));
        }
    }
    let bar_line = Rect::from_center_size(seek_hit.center(), vec2(seek_hit.width(), if dragging { 5.0 } else { 4.0 }));
    ui.painter().rect_filled(bar_line, 2.5, theme::glass(0.24));
    let filled = Rect::from_min_size(bar_line.min, vec2(bar_line.width() * frac, bar_line.height()));
    ui.painter().rect_filled(filled, 2.5, Color32::WHITE);
    if total > 0.0 {
        let knob = pos2(filled.right(), bar_line.center().y);
        ui.painter().circle_filled(knob, if dragging { 8.5 } else { 6.5 }, Color32::WHITE);
    }

    let time_y = seek_hit.bottom() + 2.0;
    let time_font = theme::regular(12.0);
    let dim = theme::with_alpha(Color32::WHITE, 0.72);
    widgets::time_at(ui, pos2(seek_hit.left(), time_y), Align2::LEFT_CENTER, &fmt_time(pos as u32), time_font.clone(), dim);
    if total > 0.0 {
        let end_str = fmt_end(pos, total, app.time_left);
        let g = widgets::time_galley(ui, &end_str, time_font, dim);
        let hit = Rect::from_min_size(pos2(seek_hit.right() - g.size().x - 12.0, time_y - 10.0), vec2(g.size().x + 12.0, 22.0));
        let tresp = ui.interact(hit, ui.scope_id().with("m-np-time"), Sense::click());
        ui.painter().galley(pos2(seek_hit.right() - g.size().x, time_y - g.size().y / 2.0), g, dim);
        if tresp.clicked() {
            app.time_left = !app.time_left;
        }
    }

    // Row 2: 5 evenly spaced transport buttons across full width.
    let cy = (area.top() + 74.0).min(area.bottom() - 32.0);
    let span = (area.width() - 48.0).max(200.0);
    let xs = [-0.42, -0.22, 0.0, 0.22, 0.42].map(|f| area.center().x + span * f);

    let shuf_on = app.queue.shuffled();
    let shuf_r = Rect::from_center_size(pos2(xs[0], cy), Vec2::splat(44.0));
    let shuf = named(ui.interact(shuf_r, ui.scope_id().with("m-np-shuf"), Sense::click()), crate::tr!("ui-shuffle"));
    icon_at(ui, shuf_r.center(), icon::SHUFFLE, 19.0, if shuf_on { accent } else { Color32::from_white_alpha(180) });
    if shuf_on {
        ui.painter().circle_filled(pos2(shuf_r.center().x, shuf_r.bottom() - 4.0), 2.0, accent);
    }
    if shuf.clicked() {
        app.toggle_shuffle();
    }

    let prev_r = Rect::from_center_size(pos2(xs[1], cy), Vec2::splat(48.0));
    let prev = named(ui.interact(prev_r, ui.scope_id().with("m-np-prev"), Sense::click()), crate::tr!("ui-previous"));
    icon_at(ui, prev_r.center(), icon::SKIP_BACK, 26.0, Color32::WHITE);
    if prev.clicked() {
        app.prev();
    }

    let playing = app.playing() || app.buffering;
    let play_r = Rect::from_center_size(pos2(xs[2], cy), Vec2::splat(58.0));
    let play = named(ui.interact(play_r, ui.scope_id().with("m-np-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
    let press = if play.is_pointer_button_down_on() { 0.93 } else { 1.0 };
    ui.painter().circle_filled(play_r.center(), 29.0 * press, Color32::WHITE);
    let glyph = Color32::from_gray(16);
    if app.buffering {
        let a = now as f32 * 6.0;
        ui.painter().add(egui::Shape::Path(egui::epaint::PathShape::line(
            (0..20)
                .map(|i| {
                    let t = a + i as f32 * 0.22;
                    play_r.center() + vec2(t.cos(), t.sin()) * 10.0
                })
                .collect(),
            egui::epaint::PathStroke::new(2.5, glyph),
        )));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    } else if playing {
        widgets::pause_bars(ui, play_r.center(), 9.5 * press, glyph);
    } else {
        widgets::play_triangle(ui, play_r.center() + vec2(1.0, 0.0), 10.5 * press, glyph);
    }
    if play.clicked() {
        app.toggle();
    }

    let next_r = Rect::from_center_size(pos2(xs[3], cy), Vec2::splat(48.0));
    let next = named(ui.interact(next_r, ui.scope_id().with("m-np-next"), Sense::click()), crate::tr!("ui-next"));
    icon_at(ui, next_r.center(), icon::SKIP_FORWARD, 26.0, Color32::WHITE);
    if next.clicked() {
        app.next();
    }

    let (rep_icon, rep_on) = match app.queue.repeat {
        Repeat::Off => (icon::REPEAT, false),
        Repeat::All => (icon::REPEAT, true),
        Repeat::One => (icon::REPEAT_1, true),
    };
    let rep_r = Rect::from_center_size(pos2(xs[4], cy), Vec2::splat(44.0));
    let rep = named(ui.interact(rep_r, ui.scope_id().with("m-np-rep"), Sense::click()), crate::tr!("ui-repeat"));
    icon_at(ui, rep_r.center(), rep_icon, 19.0, if rep_on { accent } else { Color32::from_white_alpha(180) });
    if rep_on {
        ui.painter().circle_filled(pos2(rep_r.center().x, rep_r.bottom() - 4.0), 2.0, accent);
    }
    if rep.clicked() {
        app.queue.repeat = app.queue.repeat.next();
    }
}

#[cfg(test)]
mod tests {
    use super::{MINI_BAR_H, NAV_BAR_H, NP_TRANSPORT_H, is_mobile_width, mobile_bar_height};

    #[test]
    fn mobile_layout_switches_below_tablet_width() {
        assert!(is_mobile_width(true, 390.0, false));
        assert!(!is_mobile_width(true, 840.0, false));
        assert!(!is_mobile_width(false, 390.0, false));
        assert!(is_mobile_width(false, 1200.0, true));
    }

    #[test]
    fn mobile_bar_height_tracks_now_playing_and_safe_insets() {
        assert_eq!(mobile_bar_height(false, false, 34.0), NAV_BAR_H + 34.0);
        assert_eq!(mobile_bar_height(true, false, 34.0), NAV_BAR_H + MINI_BAR_H + 34.0);
        assert_eq!(mobile_bar_height(true, true, 34.0), NP_TRANSPORT_H + 34.0);
    }
}
