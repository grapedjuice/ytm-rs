//! Android TV layout and directional focus. Keep the music data and playback actions in
//! the shared app; only the 10-foot shell and remote behavior differ here.

use std::hash::{Hash, Hasher};

use egui::{Color32, Id, LayerId, Pos2, RawInput, Rect, Response, Sense, Ui, pos2, vec2};

use super::{Action, App, LibTab, NpTab, Page, widgets};
use crate::theme::{self, icon};

pub const NAV_WIDTH: f32 = 204.0;
const NAV_ITEM_HEIGHT: f32 = 54.0;
const PLAYER_SAFE_AREA: f32 = 86.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone)]
struct Target {
    id: Id,
    rect: Rect,
    layer: LayerId,
    label: String,
}

#[derive(Clone, Default)]
struct FocusMap {
    active: bool,
    scope: u64,
    focused: Option<Id>,
    targets: Vec<Target>,
    building: Vec<Target>,
    restore: Vec<(u64, Id)>,
    select_down_at: Option<Pos2>,
}

fn state_id() -> Id {
    Id::unique("ytm-rs-android-tv-focus")
}

pub fn is_tv(screen: Rect) -> bool {
    let size = screen.size();
    // A 1280x720 panel at the TV's 213 dpi reports roughly 961x540 egui points.
    // Leave enough margin for safe-area insets and other 720p Leanback devices.
    size.x >= 800.0 && size.y >= 450.0 && size.x / size.y.max(1.0) >= 1.5
}

fn scope(app: &App) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    app.page.hash(&mut h);
    app.np_open.hash(&mut h);
    match app.np_tab {
        NpTab::Lyrics => 0u8,
        NpTab::UpNext => 1,
        NpTab::Related => 2,
        NpTab::Comments => 3,
        NpTab::Art => 4,
    }
    .hash(&mut h);
    app.current().map(|track| track.id.as_str()).hash(&mut h);
    app.settings_open.hash(&mut h);
    app.dialog.is_some().hash(&mut h);
    app.palette.is_open().hash(&mut h);
    h.finish()
}

fn switch_scope(map: &mut FocusMap, next: u64) {
    if map.scope == next {
        return;
    }
    if let Some(id) = map.focused {
        map.restore.retain(|(old, _)| *old != map.scope);
        map.restore.push((map.scope, id));
        if map.restore.len() > 16 {
            map.restore.remove(0);
        }
    }
    map.scope = next;
    map.focused = map
        .restore
        .iter()
        .find_map(|(saved_scope, id)| (*saved_scope == next).then_some(*id));
    map.targets.clear();
    map.building.clear();
}

pub fn begin(app: &App, ctx: &egui::Context, screen: Rect) {
    let active = is_tv(screen);
    let next_scope = scope(app);
    ctx.data_mut(|data| {
        let mut map = data.get_temp::<FocusMap>(state_id()).unwrap_or_default();
        map.active = active;
        if active {
            switch_scope(&mut map, next_scope);
            map.building.clear();
        }
        data.insert_temp(state_id(), map);
    });
}

fn interval_gap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a0 - b1).max(b0 - a1).max(0.0)
}

fn overlap_ratio(a: Rect, b: Rect) -> f32 {
    let intersection = a.intersect(b);
    let smaller = (a.width() * a.height()).min(b.width() * b.height()).max(1.0);
    (intersection.width().max(0.0) * intersection.height().max(0.0)) / smaller
}

fn score(from: &Target, to: &Target, direction: Direction) -> Option<f32> {
    if from.id == to.id || overlap_ratio(from.rect, to.rect) > 0.92 {
        return None;
    }
    let (main, cross) = match direction {
        Direction::Left if to.rect.center().x < from.rect.center().x => (
            from.rect.center().x - to.rect.center().x,
            interval_gap(from.rect.top(), from.rect.bottom(), to.rect.top(), to.rect.bottom()),
        ),
        Direction::Right if to.rect.center().x > from.rect.center().x => (
            to.rect.center().x - from.rect.center().x,
            interval_gap(from.rect.top(), from.rect.bottom(), to.rect.top(), to.rect.bottom()),
        ),
        Direction::Up if to.rect.center().y < from.rect.center().y => (
            from.rect.center().y - to.rect.center().y,
            interval_gap(from.rect.left(), from.rect.right(), to.rect.left(), to.rect.right()),
        ),
        Direction::Down if to.rect.center().y > from.rect.center().y => (
            to.rect.center().y - from.rect.center().y,
            interval_gap(from.rect.left(), from.rect.right(), to.rect.left(), to.rect.right()),
        ),
        _ => return None,
    };
    // A same-row/column target wins. The layer surcharge keeps transient overlays from
    // stealing focus from the page while still allowing the player strip to be reached.
    let layer_cost = if from.layer == to.layer { 0.0 } else { 1800.0 };
    Some(main + cross * 2.4 + layer_cost)
}

fn next_target(targets: &[Target], focused: Option<Id>, direction: Direction) -> Option<Id> {
    let from = targets.iter().find(|target| Some(target.id) == focused)?;
    targets
        .iter()
        .filter_map(|target| score(from, target, direction).map(|cost| (cost, target.id)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

fn keep_layer_targets(targets: &mut Vec<Target>, modal: Option<LayerId>, order: Option<egui::Order>) {
    if let Some(modal) = modal {
        targets.retain(|target| target.layer == modal);
    } else if let Some(order) = order {
        targets.retain(|target| target.layer.order == order);
    }
}

fn direction(key: egui::Key) -> Option<Direction> {
    match key {
        egui::Key::ArrowLeft => Some(Direction::Left),
        egui::Key::ArrowRight => Some(Direction::Right),
        egui::Key::ArrowUp => Some(Direction::Up),
        egui::Key::ArrowDown => Some(Direction::Down),
        _ => None,
    }
}

fn node_at(map: &FocusMap, id: Id) -> Option<&Target> {
    map.targets.iter().find(|target| target.id == id)
}

/// Remove Android TV arrows from egui's screen-wide geometric focus search and replace it
/// with a stable target choice. Center/Enter/Space becomes a pointer click on the focused
/// target so hand-painted ytm-rs controls activate the same way as a normal button.
pub fn raw_input(app: &mut App, ctx: &egui::Context, raw: &mut RawInput) {
    let screen = raw.screen_rect.unwrap_or_else(|| ctx.content_rect());
    if !is_tv(screen) {
        ctx.data_mut(|data| {
            if let Some(mut map) = data.get_temp::<FocusMap>(state_id()) {
                map.active = false;
                data.insert_temp(state_id(), map);
            }
        });
        return;
    }

    let next_scope = scope(app);
    let mut map = ctx.data(|data| data.get_temp::<FocusMap>(state_id()).unwrap_or_default());
    map.active = true;
    switch_scope(&mut map, next_scope);

    let focused_widget = ctx.memory(|memory| memory.focused());
    let editing = ctx.text_edit_focused()
        || (ctx.egui_wants_keyboard_input() && focused_widget != map.focused);
    let mut kept = Vec::with_capacity(raw.events.len());
    let mut generated = Vec::new();

    for event in std::mem::take(&mut raw.events) {
        let egui::Event::Key { key, pressed, repeat, modifiers, .. } = &event else {
            kept.push(event);
            continue;
        };
        if editing || !modifiers.is_none() {
            kept.push(event);
            continue;
        }

        if let Some(dir) = direction(*key) {
            if !pressed {
                continue;
            }
            let current = map.focused.or(focused_widget);
            if let Some(from) = current.and_then(|id| node_at(&map, id))
                && (from.label == crate::tr!("ui-seek") || from.label == "Seek")
                && matches!(dir, Direction::Left | Direction::Right)
            {
                app.seek_by_key(ctx, dir == Direction::Left, *repeat);
                continue;
            }
            let target = next_target(&map.targets, current, dir).or_else(|| {
                current.is_none().then(|| map.targets.first().map(|node| node.id)).flatten()
            });
            if let Some(id) = target {
                map.focused = Some(id);
                ctx.memory_mut(|memory| memory.request_focus(id));
            }
            continue;
        }

        if matches!(*key, egui::Key::Enter | egui::Key::Space) {
            let current = map.focused.or(focused_widget);
            if let Some(center) = current.and_then(|id| node_at(&map, id).map(|target| target.rect.center())) {
                if *pressed && !*repeat {
                    map.select_down_at = Some(center);
                    generated.push(egui::Event::PointerMoved(center));
                    generated.push(egui::Event::PointerButton {
                        pos: center,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    });
                } else if !pressed {
                    let at = map.select_down_at.take().unwrap_or(center);
                    generated.push(egui::Event::PointerMoved(at));
                    generated.push(egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                continue;
            }
        }
        kept.push(event);
    }

    kept.extend(generated);
    raw.events = kept;
    ctx.data_mut(|data| data.insert_temp(state_id(), map));
}

pub fn register_focus(response: &Response, label: &str) {
    if !response.sense.is_focusable() || !response.sense.senses_click() || !response.enabled() || !response.rect.is_positive() {
        return;
    }
    let tv = response.ctx.data(|data| data.get_temp::<FocusMap>(state_id()).is_some_and(|map| map.active));
    if !tv {
        return;
    }

    let target = Target { id: response.id, rect: response.rect, layer: response.layer_id, label: label.to_owned() };
    // Read focus before taking the context lock again to update the focus map.
    let has_focus = response.has_focus();
    response.ctx.data_mut(|data| {
        let mut map = data.get_temp::<FocusMap>(state_id()).unwrap_or_default();
        if map.active {
            if let Some(existing) = map.building.iter_mut().find(|item| item.id == target.id) {
                *existing = target.clone();
            } else {
                map.building.push(target.clone());
            }
            if has_focus {
                map.focused = Some(response.id);
            }
            data.insert_temp(state_id(), map);
        }
    });

    let focused = response.ctx.data(|data| data.get_temp::<FocusMap>(state_id()).is_some_and(|map| map.focused == Some(response.id)));
    if focused {
        response.request_focus();
        response.scroll_to_me(Some(egui::Align::Center));
        let mode = if theme::light() { egui::Theme::Light } else { egui::Theme::Dark };
        let visuals = response.ctx.style_of(mode).visuals.clone();
        let painter = response.ctx.layer_painter(response.layer_id);
        let ink = if visuals.dark_mode { Color32::WHITE } else { Color32::BLACK };
        let accent = visuals.selection.bg_fill;
        painter.rect_stroke(response.rect.expand(3.0), egui::CornerRadius::same(10), egui::Stroke::new(3.0, ink), egui::StrokeKind::Outside);
        painter.rect_stroke(response.rect.expand(1.0), egui::CornerRadius::same(9), egui::Stroke::new(1.5, accent), egui::StrokeKind::Outside);
    }
}

fn initial_target(targets: &[Target], screen: Rect) -> Option<Id> {
    targets
        .iter()
        .min_by(|a, b| {
            let rank = |target: &Target| {
                let in_content = target.rect.left() >= screen.left() + NAV_WIDTH - 8.0
                    && target.rect.top() > screen.top() + 30.0
                    && target.rect.bottom() < screen.bottom() - PLAYER_SAFE_AREA;
                let area_rank = if in_content { 0.0 } else { 1_000_000.0 };
                area_rank + target.rect.top() * 100.0 + target.rect.left()
            };
            rank(a).total_cmp(&rank(b))
        })
        .map(|target| target.id)
}

pub fn finish(app: &App, ctx: &egui::Context, screen: Rect) {
    let mut map = ctx.data(|data| data.get_temp::<FocusMap>(state_id()).unwrap_or_default());
    if !map.active {
        return;
    }
    let modal = ctx.memory(|memory| memory.top_modal_layer());
    let order = if modal.is_none() && egui::Popup::is_any_open(ctx) {
        Some(egui::Order::Foreground)
    } else if modal.is_none() && (app.np_open || app.settings_open) {
        Some(egui::Order::Middle)
    } else {
        None
    };
    keep_layer_targets(&mut map.building, modal, order);
    let editing = ctx.text_edit_focused() || ctx.egui_wants_keyboard_input();
    let current_is_visible = map.focused.is_some_and(|id| map.building.iter().any(|target| target.id == id));
    if !editing && !current_is_visible {
        map.focused = initial_target(&map.building, screen);
    }
    map.targets = std::mem::take(&mut map.building);
    if let Some(id) = map.focused.filter(|id| map.targets.iter().any(|target| target.id == *id)) {
        ctx.memory_mut(|memory| memory.request_focus(id));
    }
    ctx.data_mut(|data| data.insert_temp(state_id(), map));
}

pub fn sidebar(app: &mut App, ui: &mut Ui) {
    ui.set_min_width(NAV_WIDTH - 28.0);
    ui.set_max_width(NAV_WIDTH - 28.0);
    ui.vertical(|ui| {
        ui.add_space(12.0);
        let brand = ui.allocate_rect(
            Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 60.0)),
            Sense::hover(),
        );
        widgets::icon_at(ui, pos2(brand.rect.left() + 18.0, brand.rect.center().y), icon::MUSIC, 25.0, app.accent_color());
        ui.painter().text(
            pos2(brand.rect.left() + 42.0, brand.rect.center().y),
            egui::Align2::LEFT_CENTER,
            "ytm-rs",
            theme::bold(21.0),
            theme::text(),
        );
        ui.add_space(14.0);

        let p = app.page.clone();
        nav_item(app, ui, "tv-home", crate::tr!("nav-home"), icon::HOUSE, matches!(p, Page::Home), Page::Home);
        nav_item(app, ui, "tv-explore", crate::tr!("nav-explore"), icon::COMPASS, matches!(p, Page::Explore | Page::Mood(_)), Page::Explore);
        let search_page = Page::Search(app.search_text.clone());
        nav_item(app, ui, "tv-search", crate::tr!("nav-search-music"), icon::SEARCH, matches!(p, Page::Search(_)), search_page);
        nav_item(app, ui, "tv-library", crate::tr!("nav-library"), icon::LIBRARY, matches!(p, Page::Library(_)), Page::Library(LibTab::Playlists));

        ui.add_space(18.0);
        if app.current().is_some() {
            nav_action(app, ui, "tv-lyrics", crate::tr!("settings-lyrics"), icon::MIC_VOCAL, app.np_open && app.np_tab == NpTab::Lyrics, true, |app| {
                app.np_tab = NpTab::Lyrics;
                app.actions.push(Action::OpenNowPlaying(true));
            });
            nav_action(app, ui, "tv-now-playing", crate::tr!("ui-now-playing"), icon::MUSIC, app.np_open, true, |app| {
                app.actions.push(Action::OpenNowPlaying(true));
            });
        } else {
            nav_action(app, ui, "tv-lyrics", crate::tr!("settings-lyrics"), icon::MIC_VOCAL, false, false, |_| {});
            nav_action(app, ui, "tv-now-playing", crate::tr!("ui-now-playing"), icon::MUSIC, false, false, |_| {});
        }

        ui.add_space(18.0);
        nav_action(app, ui, "tv-settings", crate::tr!("settings-title"), icon::SETTINGS, matches!(p, Page::Settings), true, |app| {
            app.actions.push(Action::Go(Page::Settings));
        });
    });
}

fn nav_item(app: &mut App, ui: &mut Ui, key: &'static str, label: &str, glyph: char, selected: bool, page: Page) {
    nav_action(app, ui, key, label, glyph, selected, true, move |app| app.actions.push(Action::Go(page)));
}

fn nav_action(app: &mut App, ui: &mut Ui, key: &'static str, label: &str, glyph: char, selected: bool, enabled: bool, action: impl FnOnce(&mut App)) {
    let size = vec2(ui.available_width(), NAV_ITEM_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = widgets::named(ui.interact(rect, ui.scope_id().with(key), sense), label);
    let focused = resp.has_focus();
    let fill = if selected { theme::glass(0.16) } else if focused { theme::glass(0.09) } else { Color32::TRANSPARENT };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(13), fill);
    }
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(pos2(rect.left() + 1.0, rect.top() + 14.0), vec2(3.0, rect.height() - 28.0)),
            egui::CornerRadius::same(2),
            app.accent_color(),
        );
    }
    let color = if enabled { theme::text() } else { theme::text_faint() };
    widgets::icon_at(ui, pos2(rect.left() + 25.0, rect.center().y), glyph, 20.0, color);
    ui.painter().text(
        pos2(rect.left() + 48.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        theme::semibold(16.0),
        color,
    );
    if enabled && resp.clicked() {
        action(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(name: &'static str, x: f32, y: f32, w: f32, h: f32) -> Target {
        Target {
            id: Id::new(name),
            rect: Rect::from_min_size(pos2(x, y), vec2(w, h)),
            layer: LayerId::new(egui::Order::Panel, Id::new("screen")),
            label: name.to_owned(),
        }
    }

    #[test]
    fn horizontal_move_stays_in_its_row_when_a_diagonal_target_is_closer() {
        let nodes = [target("a", 100.0, 100.0, 100.0, 80.0), target("same-row", 240.0, 100.0, 100.0, 80.0), target("diagonal", 210.0, 190.0, 80.0, 60.0)];
        assert_eq!(next_target(&nodes, Some(Id::new("a")), Direction::Right), Some(Id::new("same-row")));
    }

    #[test]
    fn vertical_move_prefers_the_same_column() {
        let nodes = [target("a", 300.0, 100.0, 100.0, 70.0), target("same-column", 300.0, 205.0, 100.0, 70.0), target("nearby", 160.0, 190.0, 80.0, 50.0)];
        assert_eq!(next_target(&nodes, Some(Id::new("a")), Direction::Down), Some(Id::new("same-column")));
    }

    #[test]
    fn focus_does_not_jump_backwards_or_loop_at_an_edge() {
        let nodes = [target("a", 100.0, 100.0, 100.0, 80.0), target("b", 240.0, 100.0, 100.0, 80.0)];
        assert_eq!(next_target(&nodes, Some(Id::new("a")), Direction::Left), None);
        assert_eq!(next_target(&nodes, Some(Id::new("b")), Direction::Right), None);
    }

    #[test]
    fn recognizes_the_tv_at_its_density_scaled_720p_resolution() {
        assert!(is_tv(Rect::from_min_size(pos2(0.0, 0.0), vec2(961.0, 540.0))));
    }

    #[test]
    fn does_not_treat_a_short_phone_landscape_view_as_a_tv() {
        assert!(!is_tv(Rect::from_min_size(pos2(0.0, 0.0), vec2(850.0, 390.0))));
    }

    #[test]
    fn modal_keeps_directional_focus_inside_its_layer() {
        let page = target("page", 100.0, 100.0, 100.0, 80.0);
        let modal = Target {
            layer: LayerId::new(egui::Order::Foreground, Id::new("modal")),
            ..target("modal-control", 300.0, 100.0, 100.0, 80.0)
        };
        let mut nodes = vec![page, modal.clone()];
        keep_layer_targets(&mut nodes, Some(modal.layer), None);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].id, modal.id);
    }
}
