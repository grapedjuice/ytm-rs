//! Android TV layout and directional focus. Keep the music data and playback actions in
//! the shared app; only the 10-foot shell and remote behavior differ here.

use std::hash::{Hash, Hasher};

use egui::{Color32, Id, LayerId, Pos2, RawInput, Rect, Response, Sense, Ui, pos2, vec2};

use super::{Action, App, LibTab, NpTab, Page, widgets};
use crate::theme::{self, icon};

pub const NAV_WIDTH: f32 = 184.0;
const NAV_ITEM_HEIGHT: f32 = 42.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsPane {
    Categories,
    Options,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Zone {
    #[default]
    Other,
    Rail,
    Header,
    Browse,
    Queue,
    Lyrics,
    Transport,
}

#[derive(Clone)]
struct Target {
    id: Id,
    rect: Rect,
    hit: Option<Rect>,
    pane: Option<SettingsPane>,
    slider: bool,
    layer: LayerId,
    label: String,
    lyric_line: Option<usize>,
    zone: Zone,
    shelf: Option<Id>,
    horizontally_visible: bool,
    browse_item: bool,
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
    scroll_to: Option<Id>,
    preferred: Option<Id>,
    pane: Option<SettingsPane>,
    settings: bool,
    popup: bool,
    popup_return: Option<Id>,
    adjusting: Option<Id>,
    slider_delta: i32,
    zone: Zone,
    shelf: Option<Id>,
    pending_lyric: Option<usize>,
    page_view: Option<(Rect, f32)>,
    page_scroll: Option<f32>,
    browse_focus: Option<Id>,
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
    if app.np_open {
        std::mem::discriminant(&app.np_tab).hash(&mut h);
    }
    app.queue_open.hash(&mut h);
    app.settings_open.hash(&mut h);
    app.dialog.is_some().hash(&mut h);
    app.palette.is_open().hash(&mut h);
    h.finish()
}

fn switch_scope(map: &mut FocusMap, next: u64, opening_player: bool) {
    if map.scope == next {
        return;
    }
    let return_focus = if opening_player { map.browse_focus.or(map.focused) } else { map.focused };
    if let Some(id) = return_focus {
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
    map.scroll_to = None;
    map.preferred = None;
    map.adjusting = None;
    map.popup_return = None;
    map.popup = false;
    map.pending_lyric = None;
    map.select_down_at = None;
    map.page_view = None;
    map.page_scroll = None;
    map.browse_focus = None;
}

pub fn begin(app: &App, ctx: &egui::Context, screen: Rect) {
    let active = is_tv(screen);
    let next_scope = scope(app);
    ctx.data_mut(|data| {
        let map = data.get_temp_mut_or_default::<FocusMap>(state_id());
        map.active = active;
        map.settings = app.settings_open;
        map.pane = None;
        map.zone = Zone::Other;
        map.shelf = None;
        if active {
            switch_scope(map, next_scope, app.np_open);
            map.building.clear();
            map.preferred = None;
        }
    });
}

pub(super) fn zone(ctx: &egui::Context, zone: Zone) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<FocusMap>(state_id()).zone = zone);
}

pub(super) fn shelf(ctx: &egui::Context, shelf: Option<Id>) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<FocusMap>(state_id()).shelf = shelf);
}

pub(super) fn page_view(ctx: &egui::Context, viewport: Rect, offset: f32) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<FocusMap>(state_id()).page_view = Some((viewport, offset)));
}

pub(super) fn take_page_scroll(ctx: &egui::Context) -> Option<f32> {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<FocusMap>(state_id()).page_scroll.take())
}

fn interval_gap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a0 - b1).max(b0 - a1).max(0.0)
}

fn overlap_ratio(a: Rect, b: Rect) -> f32 {
    let intersection = a.intersect(b);
    let smaller = (a.width() * a.height()).min(b.width() * b.height()).max(1.0);
    (intersection.width().max(0.0) * intersection.height().max(0.0)) / smaller
}

fn score(from: &Target, to: &Target, direction: Direction) -> Option<(bool, bool, bool, f32)> {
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
    // Prefer overlapping rows or columns before comparing distance. A short diagonal
    // should not pull focus out of a row. Within a row prefer the current layer.
    let outside_lyrics = from.lyric_line.is_some() && to.lyric_line.is_none() && matches!(direction, Direction::Up | Direction::Down);
    Some((outside_lyrics, cross > 0.0, from.layer != to.layer, main + cross * 2.4))
}

fn next_target(targets: &[Target], focused: Option<Id>, direction: Direction) -> Option<Id> {
    let from = targets.iter().find(|target| Some(target.id) == focused)?;
    let nearest = |allowed: &dyn Fn(&Target) -> bool| {
        targets.iter().filter(|target| allowed(target))
            .filter_map(|target| score(from, target, direction).map(|cost| (cost, target.id)))
            .min_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.cmp(&b.0.1)).then(a.0.2.cmp(&b.0.2)).then(a.0.3.total_cmp(&b.0.3)))
            .map(|(_, id)| id)
    };
    let visible = |zone| nearest(&|to| to.zone == zone && to.hit.is_some());
    match (from.zone, direction) {
        (Zone::Browse, Direction::Up | Direction::Down) => {
            let in_feed = |to: &Target| to.zone == Zone::Browse && to.horizontally_visible;
            nearest(&|to| in_feed(to) && to.browse_item)
                .or_else(|| (!from.browse_item).then(|| nearest(&in_feed)).flatten())
                .or_else(|| (direction == Direction::Up).then(|| visible(Zone::Header)).flatten())
        }
        (Zone::Browse, Direction::Left | Direction::Right) => {
            nearest(&|to| to.zone == Zone::Browse && to.shelf == from.shelf &&
                (to.shelf.is_some() || to.hit.is_some()) &&
                from.rect.bottom().min(to.rect.bottom()) > from.rect.top().max(to.rect.top()))
                .or_else(|| (direction == Direction::Left).then(|| visible(Zone::Rail)).flatten())
        }
        (Zone::Rail, Direction::Right) => visible(Zone::Browse).or_else(|| visible(Zone::Header)),
        (Zone::Rail, _) => visible(Zone::Rail),
        (Zone::Header, Direction::Down) => visible(Zone::Browse),
        (Zone::Header, Direction::Left) => visible(Zone::Header).or_else(|| visible(Zone::Rail)),
        (Zone::Header, _) => visible(Zone::Header),
        (Zone::Lyrics, Direction::Up | Direction::Down) => visible(Zone::Lyrics),
        (Zone::Lyrics, Direction::Left) => visible(Zone::Transport),
        (Zone::Lyrics, Direction::Right) => targets.iter().find(|to|
            to.id != from.id && to.zone == Zone::Lyrics && to.lyric_line.is_none() && to.hit.is_some()).map(|to| to.id),
        (Zone::Queue, Direction::Up | Direction::Down) => nearest(&|to| to.zone == Zone::Queue && to.horizontally_visible),
        (Zone::Queue, Direction::Left) => visible(Zone::Transport),
        (Zone::Queue, Direction::Right) => visible(Zone::Queue),
        (Zone::Transport, Direction::Right) => nearest(&|to| to.zone == Zone::Transport && to.hit.is_some()
            && from.rect.bottom().min(to.rect.bottom()) > from.rect.top().max(to.rect.top()))
            .or_else(|| visible(Zone::Lyrics)).or_else(|| visible(Zone::Queue)),
        (Zone::Transport, _) => visible(Zone::Transport),
        _ => nearest(&|to| to.hit.is_some()),
    }
}

fn settings_target(map: &FocusMap, from: &Target, direction: Direction) -> Option<Id> {
    let candidates = |pane| map.targets.iter().filter(move |target| target.pane == pane && target.id != from.id);
    let nearest = |pane| {
        candidates(pane).filter(|target| target.hit.is_some())
            .min_by(|a, b| {
                (a.rect.center().y - from.rect.center().y).abs()
                    .total_cmp(&(b.rect.center().y - from.rect.center().y).abs())
            }).map(|target| target.id)
    };
    match (from.pane, direction) {
        (Some(pane), Direction::Up | Direction::Down) => {
            let sign = if direction == Direction::Down { 1.0 } else { -1.0 };
            candidates(Some(pane)).filter_map(|target| {
                let dy = sign * (target.rect.center().y - from.rect.center().y);
                (dy > 4.0).then_some((dy, (target.rect.center().x - from.rect.center().x).abs(), target.id))
            }).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|(_, _, id)| id)
            .or_else(|| (direction == Direction::Up && !map.popup).then(|| nearest(None)).flatten())
        }
        (Some(SettingsPane::Categories), Direction::Right) => nearest(Some(SettingsPane::Options)),
        (Some(SettingsPane::Options), Direction::Left | Direction::Right) => {
            candidates(Some(SettingsPane::Options)).filter_map(|target| {
                let (diagonal, _, _, distance) = score(from, target, direction)?;
                (!diagonal && target.hit.is_some()).then_some((distance, target.id))
            }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
            .or_else(|| (direction == Direction::Left && !map.popup).then(|| {
                map.preferred.filter(|id| node_at(map, *id).is_some())
                    .or_else(|| nearest(Some(SettingsPane::Categories)))
            }).flatten())
        }
        _ => next_target(&map.targets, Some(from.id), direction),
    }
}

pub(super) fn settings_pane(ctx: &egui::Context, pane: Option<SettingsPane>) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<FocusMap>(state_id()).pane = pane);
}

pub(super) fn prefer(response: &Response) {
    response.ctx.data_mut(|data| {
        let map = data.get_temp_mut_or_default::<FocusMap>(state_id());
        if map.active {
            map.preferred = Some(response.id);
        }
    });
}

#[cfg(target_os = "android")]
pub(super) fn cancel_settings_adjustment(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| {
        let map = data.get_temp_mut_or_default::<FocusMap>(state_id());
        map.slider_delta = 0;
        map.adjusting.take().is_some()
    })
}

pub(super) fn slider_input(response: &Response, label: &str) -> i32 {
    register_target(response, label, false, None, true, false);
    response.ctx.data_mut(|data| {
        let map = data.get_temp_mut_or_default::<FocusMap>(state_id());
        if map.adjusting == Some(response.id) { std::mem::take(&mut map.slider_delta) } else { 0 }
    })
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
            data.get_temp_mut_or_default::<FocusMap>(state_id()).active = false;
        });
        return;
    }

    if !raw.events.iter().any(|event| matches!(event, egui::Event::Key { key, modifiers, .. }
        if modifiers.is_none() && (direction(*key).is_some() || matches!(*key, egui::Key::Enter | egui::Key::Space))))
    {
        return;
    }
    let next_scope = scope(app);
    let mut map = ctx.data(|data| data.get_temp::<FocusMap>(state_id()).unwrap_or_default());
    map.active = true;
    switch_scope(&mut map, next_scope, app.np_open);

    let focused_widget = ctx.memory(|memory| memory.focused());
    let editing = ctx.text_edit_focused();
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
            if map.adjusting.is_some() && map.adjusting == current {
                if matches!(dir, Direction::Left | Direction::Right) {
                    map.slider_delta = (map.slider_delta + if dir == Direction::Left { -1 } else { 1 }).clamp(-10, 10);
                    continue;
                }
                map.adjusting = None;
                map.slider_delta = 0;
            }
            if let Some(from) = current.and_then(|id| node_at(&map, id))
                && !from.slider
                && (from.label == crate::tr!("ui-seek") || from.label == "Seek")
                && matches!(dir, Direction::Left | Direction::Right)
            {
                app.seek_by_key(ctx, dir == Direction::Left, *repeat);
                continue;
            }
            if matches!(dir, Direction::Up | Direction::Down)
                && let Some(line) = current.and_then(|id| node_at(&map, id)).and_then(|from| from.lyric_line)
            {
                let at = map.pending_lyric.unwrap_or(line);
                map.pending_lyric = Some(if dir == Direction::Up { at.saturating_sub(1) } else { at + 1 });
                continue;
            }
            let target = if map.settings {
                current.and_then(|id| node_at(&map, id)).and_then(|from| settings_target(&map, from, dir))
            } else {
                next_target(&map.targets, current, dir)
            }.or_else(|| {
                current.filter(|id| node_at(&map, *id).is_some()).is_none().then(|| initial_target(&map.targets, screen)).flatten()
            });
            if let Some(id) = target {
                map.focused = Some(id);
                if matches!(dir, Direction::Up | Direction::Down)
                    && let Some(to) = node_at(&map, id)
                    && to.zone == Zone::Browse
                    && let Some((viewport, offset)) = map.page_view
                {
                    let to = to.rect;
                    let margin = 8.0;
                    let delta = if to.top() < viewport.top() + margin { to.top() - viewport.top() - margin }
                        else if to.bottom() > viewport.bottom() - margin { to.bottom() - viewport.bottom() + margin }
                        else { 0.0 };
                    if delta != 0.0 {
                        map.page_scroll = Some((offset + delta).max(0.0));
                    }
                    map.scroll_to = None;
                } else {
                    map.scroll_to = Some(id);
                }
                ctx.memory_mut(|memory| memory.request_focus(id));
            }
            continue;
        }

        if matches!(*key, egui::Key::Enter | egui::Key::Space) {
            let current = map.focused.or(focused_widget).and_then(|id| node_at(&map, id));
            if let Some(slider) = current.filter(|target| target.slider && target.hit.is_some()) {
                if *pressed && !*repeat {
                    map.adjusting = (map.adjusting != Some(slider.id)).then_some(slider.id);
                    map.slider_delta = 0;
                }
                continue;
            }
            let center = current.and_then(|target| target.hit.map(|rect| rect.center()));
            let at = if *pressed && !*repeat {
                map.select_down_at = center;
                center
            } else if !pressed {
                map.select_down_at.take()
            } else {
                None
            };
            if let Some(pos) = at {
                generated.push(egui::Event::PointerMoved(pos));
                generated.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: *pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                if !pressed {
                    generated.push(egui::Event::PointerGone);
                }
                continue;
            }
            if center.is_some() {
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
    register_target(response, label, false, None, false, false);
}

pub(super) fn register_browse_item(response: &Response, label: &str) {
    register_target(response, label, false, None, false, true);
}

#[cfg(target_os = "android")]
pub fn register_metadata(response: &Response, label: &str) {
    register_target(response, label, true, None, false, false);
}

#[cfg(target_os = "android")]
pub fn register_lyric(response: &Response, label: &str, index: usize) {
    register_target(response, label, false, Some(index), false, false);
}

pub(super) fn take_lyric_target(ctx: &egui::Context) -> Option<usize> {
    ctx.data_mut(|data| {
        let map = data.get_temp_mut_or_default::<FocusMap>(state_id());
        if map.zone == Zone::Lyrics { map.pending_lyric.take() } else { None }
    })
}

pub(super) fn focus_lyric(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<FocusMap>(state_id()).focused = Some(id));
}

fn register_target(response: &Response, label: &str, incidental: bool, lyric_line: Option<usize>, slider: bool, browse_item: bool) {
    let visible = response.interact_rect;
    if !response.sense.is_focusable() || !response.sense.senses_click() || !response.enabled() || !response.rect.is_positive() {
        return;
    }
    let hit = (visible.is_positive() && visible.width() >= 8.0 && visible.height() >= 8.0).then_some(visible);
    let (focused, scroll, adjusting, zone) = response.ctx.data_mut(|data| {
        let map = data.get_temp_mut_or_default::<FocusMap>(state_id());
        if !map.active || incidental {
            return (false, false, false, Zone::Other);
        }
        let pane = if map.settings { map.pane } else { None };
        let scroll_zone = matches!(map.zone, Zone::Browse | Zone::Queue);
        if hit.is_none() && pane.is_none() && !scroll_zone {
            return (false, false, false, Zone::Other);
        }
        let rect = if pane.is_some() || scroll_zone { response.rect } else { visible };
        let horizontally_visible = visible.width() >= 8.0;
        map.building.push(Target { id: response.id, rect, hit, pane, slider, layer: response.layer_id, label: label.to_owned(), lyric_line, zone: map.zone, shelf: map.shelf, horizontally_visible, browse_item });
        let focused = map.focused == Some(response.id);
        let scroll = focused && map.scroll_to == Some(response.id);
        if scroll {
            map.scroll_to = None;
        }
        (focused, scroll, map.adjusting == Some(response.id), map.zone)
    });

    if focused && scroll {
        response.scroll_to_me(if hit.is_some() { None } else { Some(egui::Align::Center) });
    }
    if focused && hit.is_some() {
        let rect = response.rect;
        let painter = response.ctx.layer_painter(response.layer_id)
            .with_clip_rect(response.interact_rect.expand(3.0));
        let light = theme::light();
        let ink = Color32::from_gray(if light { 78 } else { 205 });
        let compact = matches!(zone, Zone::Header | Zone::Transport)
            && rect.width() <= rect.height() * 1.25 && rect.height() <= 50.0;
        let radius = if compact { rect.height() * 0.5 } else { 9.0 };
        if compact {
            let fill = if light { Color32::from_black_alpha(24) } else { Color32::from_white_alpha(30) };
            painter.rect_filled(rect, radius, fill);
        }
        painter.rect_stroke(rect.expand(1.0), radius + 1.0,
            egui::Stroke::new(if adjusting { 3.0 } else { 2.0 }, ink), egui::StrokeKind::Outside);
    }
}

fn initial_target(targets: &[Target], screen: Rect) -> Option<Id> {
    targets
        .iter()
        .filter(|target| target.hit.is_some())
        .min_by(|a, b| {
            let rank = |target: &Target| {
                let in_content = target.rect.left() >= screen.left() + NAV_WIDTH - 8.0
                    && target.zone != Zone::Header;
                let area_rank = if in_content { 0.0 } else { 1_000_000.0 };
                area_rank + target.rect.top() * 100.0 + target.rect.left()
            };
            rank(a).total_cmp(&rank(b))
        })
        .map(|target| target.id)
}

pub fn finish(app: &App, ctx: &egui::Context, screen: Rect) {
    let popup = egui::Popup::is_any_open(ctx);
    let modal = ctx.memory(|memory| memory.top_modal_layer()).or_else(|| {
        (app.settings_open && !popup).then(super::pages::settings_layer)
    });
    let order = if modal.is_none() && popup {
        Some(egui::Order::Foreground)
    } else if modal.is_none() && (app.np_open || app.settings_open) {
        Some(egui::Order::Middle)
    } else {
        None
    };
    let editing = ctx.text_edit_focused();
    let (focused, changed) = ctx.data_mut(|data| {
        let map = data.get_temp_mut_or_default::<FocusMap>(state_id());
        if !map.active {
            return (None, false);
        }
        if map.settings && popup && !map.popup {
            map.popup_return = map.focused;
        }
        if map.settings && !popup && map.popup {
            map.focused = map.popup_return.take();
        }
        map.popup = popup;
        keep_layer_targets(&mut map.building, modal, order);
        let before = map.focused;
        let available = |id| map.building.iter().any(|target| target.id == id);
        if !editing && !map.focused.is_some_and(available) {
            map.focused = map.preferred.filter(|id| available(*id))
                .or_else(|| initial_target(&map.building, screen));
            if map.settings {
                map.scroll_to = map.focused;
            }
        }
        let focused = map.focused.filter(|id| available(*id));
        if let Some(id) = focused && map.building.iter().any(|target| target.id == id && target.zone == Zone::Browse && target.browse_item) {
            map.browse_focus = Some(id);
        }
        std::mem::swap(&mut map.targets, &mut map.building);
        (focused, before != map.focused)
    });
    if !editing && let Some(id) = focused {
        ctx.memory_mut(|memory| {
            if !memory.has_focus(id) {
                memory.request_focus(id);
            }
        });
    }
    if changed {
        ctx.request_repaint();
    }
}

pub fn sidebar(app: &mut App, ui: &mut Ui) {
    zone(ui.ctx(), Zone::Rail);
    ui.set_min_width(NAV_WIDTH - 28.0);
    ui.set_max_width(NAV_WIDTH - 28.0);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let brand = ui.allocate_rect(
            Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 44.0)),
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
        ui.add_space(10.0);

        let p = app.page.clone();
        nav_item(app, ui, "tv-home", crate::tr!("settings-home"), icon::HOUSE, matches!(p, Page::Home), Page::Home);
        nav_item(app, ui, "tv-explore", crate::tr!("nav-explore"), icon::COMPASS, matches!(p, Page::Explore | Page::Mood(_)), Page::Explore);
        #[cfg(target_os = "android")]
        {
            let ctx = ui.ctx().clone();
            nav_action(app, ui, "tv-search", crate::tr!("nav-search"), icon::SEARCH, matches!(p, Page::Search(_)), move |_| {
                super::mobile::open_search(ctx);
            });
        }
        nav_item(app, ui, "tv-library", crate::tr!("nav-library"), icon::LIBRARY, matches!(p, Page::Library(_)), Page::Library(LibTab::Playlists));

        ui.add_space(6.0);
        if app.current().is_some() {
            nav_action(app, ui, "tv-lyrics", crate::tr!("settings-lyrics"), icon::MIC_VOCAL, app.np_open && app.np_tab == NpTab::Lyrics, |app| {
                app.np_tab = NpTab::Lyrics;
                app.actions.push(Action::OpenNowPlaying(true));
            });
        }

        ui.add_space(6.0);
        nav_action(app, ui, "tv-settings", crate::tr!("settings-title"), icon::SETTINGS, matches!(p, Page::Settings), |app| {
            app.actions.push(Action::Go(Page::Settings));
        });
    });
    zone(ui.ctx(), Zone::Other);
}

fn nav_item(app: &mut App, ui: &mut Ui, key: &'static str, label: &str, glyph: char, selected: bool, page: Page) {
    nav_action(app, ui, key, label, glyph, selected, move |app| app.actions.push(Action::Go(page)));
}

fn nav_action(app: &mut App, ui: &mut Ui, key: &'static str, label: &str, glyph: char, selected: bool, action: impl FnOnce(&mut App)) {
    let size = vec2(ui.available_width(), NAV_ITEM_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let resp = widgets::named(ui.interact(rect, ui.scope_id().with(key), Sense::click()), label);
    if selected {
        ui.ctx().data_mut(|data| {
            data.get_temp_mut_or_default::<FocusMap>(state_id()).preferred = Some(resp.id);
        });
    }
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
    let color = theme::text();
    widgets::icon_at(ui, pos2(rect.left() + 19.0, rect.center().y), glyph, 20.0, color);
    let text_rect = Rect::from_min_max(pos2(rect.left() + 36.0, rect.top()), rect.max - vec2(9.0, 0.0));
    let mut text = ui.new_child(egui::UiBuilder::new().max_rect(text_rect)
        .layout(egui::Layout::left_to_right(egui::Align::Center)));
    text.add(egui::Label::new(egui::RichText::new(label).font(theme::semibold(15.0)).color(color)).truncate());
    if resp.clicked() {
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
            hit: Some(Rect::from_min_size(pos2(x, y), vec2(w, h))),
            pane: None,
            slider: false,
            layer: LayerId::new(egui::Order::Panel, Id::new("screen")),
            label: name.to_owned(),
            lyric_line: None,
            zone: Zone::Other,
            shelf: None,
            horizontally_visible: true,
            browse_item: true,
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
    fn down_reaches_the_next_shelf_before_another_focus_area() {
        let mut first = target("first", 300.0, 240.0, 150.0, 180.0);
        first.zone = Zone::Browse;
        first.shelf = Some(Id::new("row-1"));
        let mut below = target("below", 300.0, 580.0, 150.0, 180.0);
        below.zone = Zone::Browse;
        below.shelf = Some(Id::new("row-2"));
        below.hit = None;
        let mut player = target("player", 300.0, 438.0, 120.0, 35.0);
        player.zone = Zone::Header;
        let nodes = [first, below, player];
        assert_eq!(next_target(&nodes, Some(Id::new("first")), Direction::Down), Some(Id::new("below")));
        assert_eq!(next_target(&nodes, Some(Id::new("below")), Direction::Down), None);
    }

    #[test]
    fn right_reaches_the_offscreen_card_in_the_same_shelf() {
        let mut first = target("first", 300.0, 240.0, 150.0, 180.0);
        first.zone = Zone::Browse;
        first.shelf = Some(Id::new("row-1"));
        let mut last = target("last", 460.0, 240.0, 150.0, 180.0);
        last.zone = Zone::Browse;
        last.shelf = first.shelf;
        last.hit = None;
        last.horizontally_visible = false;
        assert_eq!(next_target(&[first, last], Some(Id::new("first")), Direction::Right), Some(Id::new("last")));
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
