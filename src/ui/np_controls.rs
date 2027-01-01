//! Now playing's own controls, and how they get out of the way: the looks it can take, the
//! tabs at its top with Sing in them, and all of it fading out while the music plays and
//! nothing moves.

use std::sync::Mutex;

use egui::{Color32, Context, Id, Rangef, Rect, Sense, Ui, Vec2, pos2, vec2};

use super::widgets::{self, named};
use super::{App, NpTab, nowplaying, pointer_hide, sing, titlebar};
use crate::preset::{BgMode, Layout, Preset, Shape, Side};
use crate::theme;

// ------------------------------------------------------------------ looks

/// How Now playing shows the song, over whichever theme is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    /// As the theme has it.
    #[default]
    Theme,
    /// The cover as a record, turning.
    Record,
    /// The cover as big as the window is high, running into the lyrics.
    Poster,
    /// The lyrics alone, in the middle.
    Words,
}

impl Look {
    pub const ALL: [Look; 4] = [Look::Theme, Look::Record, Look::Poster, Look::Words];

    pub fn key(self) -> &'static str {
        match self {
            Look::Theme => "theme",
            Look::Record => "record",
            Look::Poster => "poster",
            Look::Words => "words",
        }
    }

    pub fn from_key(key: &str) -> Look {
        Look::ALL.into_iter().find(|l| l.key() == key).unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Look::Theme => crate::tr!("np-look-theme"),
            Look::Record => crate::tr!("np-look-record"),
            Look::Poster => crate::tr!("np-look-poster"),
            Look::Words => crate::tr!("np-look-words"),
        }
    }

    /// How much bigger the lyrics are than usual: alone, they have the room.
    pub fn lyric_scale(self) -> f32 {
        if self == Look::Words { 1.18 } else { 1.0 }
    }

    fn step(self, by: isize) -> Look {
        let at = Look::ALL.iter().position(|l| *l == self).unwrap_or(0) as isize;
        Look::ALL[(at + by).rem_euclid(Look::ALL.len() as isize) as usize]
    }

    /// `theme` with this look over it. Each is made once and kept, as the themes are.
    pub fn over(self, theme: &'static Preset) -> &'static Preset {
        static MADE: Mutex<Vec<(usize, Look, &'static Preset)>> = Mutex::new(Vec::new());
        if self == Look::Theme {
            return theme;
        }
        let of = std::ptr::from_ref(theme) as usize;
        let mut made = MADE.lock().unwrap();
        if let Some((.., p)) = made.iter().find(|(t, l, _)| *t == of && *l == self) {
            return p;
        }
        let p: &'static Preset = Box::leak(Box::new(self.make(theme)));
        made.push((of, self, p));
        p
    }

    fn make(self, theme: &Preset) -> Preset {
        let mut p = theme.clone();
        let (cover, np, bg) = (&mut p.cover, &mut p.now_playing, &mut p.background);
        // What the theme does with its own cover and layout doesn't fit another one.
        cover.fullscreen = None;
        cover.offset_vh = [0.0, 0.0];
        cover.padding = [0.0, 0.0];
        cover.top_only = false;
        cover.overlay_gradient = None;
        cover.brightness = 1.0;
        cover.opacity = 1.0;
        if bg.mode == BgMode::CoverFullbleed {
            bg.mode = BgMode::Kawarp;
        }
        bg.fullscreen_fullbleed = None;
        np.info_card = false;
        np.show_title = true;
        np.fullscreen_show_title = None;
        match self {
            Look::Theme => {}
            Look::Record => {
                cover.layout = Layout::Split;
                cover.shape = Shape::Record;
                cover.record_details = true;
                cover.spin_secs = 14.0;
            }
            Look::Poster => {
                cover.layout = Layout::LyricsOnly;
                // The picture is on the left, and the lyrics start where it ends.
                cover.side = Side::Left;
                np.fullscreen_panel_frac = None;
                bg.fullscreen_fullbleed = Some(1.0);
                // The picture keeps its own light; the panel's side is darkened to read on.
                bg.scrim_gradient = Some([0.0, 0.32]);
                bg.scrim_across = true;
                bg.fullbleed_windowed = true;
                bg.fullbleed_fade = true;
                bg.fade = [0.5, 0.97];
                np.info_card = true;
                np.info_card_fullscreen_only = false;
                np.info_card_text_only = true;
                np.info_card_top = false;
                np.info_card_margin = 0.0;
                np.info_card_look = [0.0, 12.0];
                np.title_shadow = Some([1.0, 0.7]);
            }
            Look::Words => {
                cover.layout = Layout::LyricsOnly;
                np.fullscreen_panel_frac = None;
            }
        }
        p
    }
}

/// How long the old look takes to leave, and the new one to come in (s).
const LEAVE: f32 = 0.16;
const ARRIVE: f32 = 0.34;

/// Once a frame, before Now playing: goes over to the look picked, fading through nothing.
pub(super) fn settle_look(app: &mut App, ctx: &Context, now: f64) {
    let same = app.np_look == app.np_look_shown;
    app.np_look_fade = theme::anim_bool_linear(ctx, "np-look-fade", same, if same { ARRIVE } else { LEAVE });
    if !same && app.np_look_fade <= 0.0 {
        app.np_look_shown = app.np_look;
        // An animated cover starts again in a look that has one. In the others nothing would
        // stop it, and its colors would stay.
        app.drop_cover_clip(now);
        ctx.request_repaint();
    }
}

/// A look's little picture over the dots, and the room between two.
const TILE: Vec2 = vec2(66.0, 44.0);
const TILE_GAP: f32 = 8.0;
const TILE_LABEL: f32 = 20.0;
/// How tall the row of dots is.
pub(super) const DOTS_H: f32 = 26.0;

/// Dots under the cover, one for each look, with an arrow to each side; pointed at, a little
/// picture of each comes up over them. A click on any goes to it. They go where the cover
/// does, but not from under the pointer: a second click there is another step.
pub(super) fn look_dots(app: &mut App, ui: &mut Ui, center: egui::Pos2) {
    let up = Id::unique("np-looks-up");
    let was = ui.ctx().data(|d| d.get_temp::<bool>(up)).unwrap_or(false);
    let held = Id::unique("np-looks-x");
    let x = if was { ui.ctx().data(|d| d.get_temp::<f32>(held)).unwrap_or(center.x) } else { center.x };
    ui.ctx().data_mut(|d| d.insert_temp(held, x));
    let center = pos2(theme::anim(ui.ctx(), "np-looks-at", x, 0.35), center.y);
    const DOT: f32 = 18.0;
    const ARROW: f32 = 26.0;
    let n = Look::ALL.len() as f32;
    let row = Rect::from_center_size(center, vec2(n * DOT + 2.0 * ARROW, DOTS_H));
    let size = vec2(n * TILE.x + (n - 1.0) * TILE_GAP + 20.0, TILE.y + TILE_LABEL + 18.0);
    let area = ui.max_rect();
    let x = center.x.clamp(area.left() + size.x / 2.0, (area.right() - size.x / 2.0).max(area.left() + size.x / 2.0));
    let panel = Rect::from_min_size(pos2(x - size.x / 2.0, row.top() - 6.0 - size.y), size);
    // Up, it stays for the pointer on its way to it and on it.
    let near = ui.rect_contains_pointer(row.expand(6.0)) || (was && ui.rect_contains_pointer(panel.union(row).expand(10.0)));
    let focused = ui.memory(|m| m.focused()).is_some_and(|f| Look::ALL.into_iter().any(|l| f == Id::unique(("np-look", l.key()))));
    ui.ctx().data_mut(|d| d.insert_temp(up, near));
    let on = theme::anim_bool(ui.ctx(), "np-looks-shown", near || focused, 0.2);
    let mut pick = None;
    for (left, by, name) in [(true, -1, crate::tr!("np-look-previous")), (false, 1, crate::tr!("np-look-next"))] {
        let x = if left { row.left() + ARROW / 2.0 } else { row.right() - ARROW / 2.0 };
        let r = Rect::from_center_size(pos2(x, row.center().y), Vec2::splat(ARROW));
        let resp = named(ui.interact(r, Id::unique(("np-look-step", by)), Sense::click()), name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        ui.painter().circle_filled(r.center(), 13.0, theme::with_alpha(Color32::WHITE, 0.14 * h));
        let glyph = if left { theme::icon::CHEVRON_LEFT } else { theme::icon::CHEVRON_RIGHT };
        widgets::icon_at(ui, r.center(), glyph, 16.0, theme::with_alpha(Color32::WHITE, 0.45 + 0.55 * on.max(h)));
        widgets::focus_ring(ui, &resp, r, 13.0);
        if resp.clicked() {
            pick = Some(app.np_look.step(by));
        }
    }
    for (i, look) in Look::ALL.into_iter().enumerate() {
        let c = pos2(row.left() + ARROW + DOT * (i as f32 + 0.5), row.center().y);
        let r = Rect::from_center_size(c, Vec2::splat(DOT));
        let resp = named(ui.interact(r, Id::unique(("np-look", look.key())), Sense::click()), look.name()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let k = theme::anim_bool(ui.ctx(), resp.id.with("on"), look == app.np_look, 0.2);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        // Dark around it, for a bright cover under it.
        ui.painter().circle_filled(c, 4.8 + 1.4 * k + h, theme::shade(0.28));
        ui.painter().circle_filled(c, 3.3 + 1.4 * k + h, theme::with_alpha(Color32::WHITE, (0.42 + 0.58 * k + 0.3 * h).min(1.0)));
        widgets::focus_ring(ui, &resp, r, 9.0);
        if resp.clicked() {
            pick = Some(look);
        }
    }
    if on > 0.0 {
        pick = look_tiles(app, ui, panel.translate(vec2(0.0, 8.0 * (1.0 - on))), on).or(pick);
    }
    if let Some(look) = pick {
        app.np_look = look;
    }
}

/// The looks as little pictures on a card at `at`, `on` of the way in: the one clicked.
fn look_tiles(app: &App, ui: &mut Ui, at: Rect, on: f32) -> Option<Look> {
    let mut ui = ui.new_child(egui::UiBuilder::new().scope_id(Id::unique("np-looks")).max_rect(at));
    ui.multiply_opacity(on);
    if let Some(g) = app.look().app.glass.switch {
        crate::shader::frost(ui.painter(), at, crate::shader::Frost { look: g, radius: 16.0, opacity: ui.opacity(), fade: 0.0 });
    }
    ui.painter().rect_filled(at, 16.0, theme::with_alpha(Color32::from_rgb(16, 14, 20), 0.82));
    ui.painter().rect_stroke(at, 16.0, egui::Stroke::new(1.0, theme::with_alpha(Color32::WHITE, 0.1)), egui::StrokeKind::Inside);
    let mut pick = None;
    for (i, look) in Look::ALL.into_iter().enumerate() {
        let tile = Rect::from_min_size(at.min + vec2(10.0 + i as f32 * (TILE.x + TILE_GAP), 10.0), TILE);
        let hit = Rect::from_min_max(tile.min, pos2(tile.right(), at.bottom() - 4.0));
        let resp = named(ui.interact(hit, Id::unique(("np-look-tile", look.key())), Sense::click()), look.name()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let k = theme::anim_bool(ui.ctx(), resp.id.with("on"), look == app.np_look, 0.2);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        look_picture(&ui, look, tile, app.accent_color(), 0.6 + 0.4 * k.max(h));
        if k > 0.0 {
            ui.painter().rect_stroke(tile.expand(2.0), 9.0, egui::Stroke::new(1.5, theme::with_alpha(Color32::WHITE, k)), egui::StrokeKind::Outside);
        }
        let ink = theme::with_alpha(Color32::WHITE, 0.62 + 0.38 * k.max(h));
        let name = widgets::galley(&ui, look.name(), theme::semibold(11.5), ink, TILE.x + TILE_GAP - 2.0);
        ui.painter().galley(pos2(tile.center().x, tile.bottom() + 5.0 + TILE_LABEL / 2.0) - name.size() / 2.0, name, ink);
        if resp.clicked() {
            pick = Some(look);
        }
    }
    pick
}

/// What a look does with the cover and the lyrics, in a few shapes.
fn look_picture(ui: &Ui, look: Look, r: Rect, accent: Color32, ink: f32) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 7.0, theme::lerp_color(Color32::from_rgb(34, 31, 42), accent, 0.28));
    let art = theme::with_alpha(theme::lerp_color(accent, Color32::WHITE, 0.35), ink);
    // Three lines, the middle one being sung.
    let lines = |x: Rangef, middle: bool| {
        for (i, w) in [0.72, 1.0, 0.6].into_iter().enumerate() {
            let len = x.span() * w;
            let left = if middle { x.center() - len / 2.0 } else { x.min };
            let bar = Rect::from_min_size(pos2(left, r.center().y - 10.5 + 9.0 * i as f32), vec2(len, 3.0));
            p.rect_filled(bar, 1.5, theme::with_alpha(Color32::WHITE, ink * if i == 1 { 1.0 } else { 0.4 }));
        }
    };
    let beside = Rangef::new(r.left() + 33.0, r.right() - 7.0);
    match look {
        Look::Theme => {
            p.rect_filled(Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), Vec2::splat(20.0)), 3.0, art);
            lines(beside, false);
        }
        Look::Record => {
            let c = pos2(r.left() + 18.0, r.center().y);
            p.circle_filled(c, 11.0, art);
            p.circle_stroke(c, 7.5, egui::Stroke::new(0.8, theme::shade(0.35)));
            p.circle_filled(c, 2.2, theme::shade(0.75));
            lines(beside, false);
        }
        Look::Poster => {
            let half = r.with_max_x(r.left() + 20.0);
            p.rect_filled(half, egui::CornerRadius { nw: 7, sw: 7, ne: 0, se: 0 }, art);
            super::shell::hgradient(&p, Rect::from_min_max(half.right_top(), pos2(r.left() + 38.0, r.bottom())), art, Color32::TRANSPARENT);
            lines(Rangef::new(r.left() + 36.0, r.right() - 6.0), false);
        }
        Look::Words => lines(Rangef::new(r.left() + 10.0, r.right() - 10.0), true),
    }
}

/// How far into the song it is, `f` of the way, as a line round a record's rim.
pub(super) fn record_progress(ui: &Ui, c: egui::Pos2, r: f32, f: f32, shown: f32) {
    let steps = (f.clamp(0.0, 1.0) * 180.0).ceil() as usize;
    if steps == 0 || shown <= 0.01 {
        return;
    }
    let turn = f.clamp(0.0, 1.0) * std::f32::consts::TAU;
    let points: Vec<egui::Pos2> = (0..=steps).map(|i| c + Vec2::angled(-std::f32::consts::FRAC_PI_2 + turn * i as f32 / steps as f32) * r).collect();
    let end = points[steps];
    ui.painter().circle_stroke(c, r, egui::Stroke::new(2.0, theme::with_alpha(Color32::WHITE, 0.12 * shown)));
    ui.painter().add(egui::Shape::line(points, egui::Stroke::new(2.5, theme::with_alpha(Color32::WHITE, 0.85 * shown))));
    ui.painter().circle_filled(end, 3.5, theme::with_alpha(Color32::WHITE, shown));
}

/// Light lying on a record while the cover on it turns: two soft beams across it.
pub(super) fn record_light(ui: &Ui, c: egui::Pos2, r: f32) {
    const STEPS: u32 = 96;
    let mut mesh = egui::Mesh::default();
    for i in 0..=STEPS {
        let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        // Up from the left and out to the right, narrow and soft.
        let beam = (a * 2.0 + 1.1).cos().max(0.0).powi(6);
        let light = theme::with_alpha(Color32::WHITE, 0.34 * beam);
        let dir = Vec2::angled(a);
        mesh.colored_vertex(c + dir * (r * 0.1), theme::with_alpha(Color32::WHITE, 0.1 * beam));
        mesh.colored_vertex(c + dir * (r * 0.62), light);
        mesh.colored_vertex(c + dir * r, theme::with_alpha(Color32::WHITE, 0.16 * beam));
        if i > 0 {
            let n = i * 3;
            for k in 0..2 {
                mesh.add_triangle(n - 3 + k, n - 2 + k, n + k);
                mesh.add_triangle(n - 2 + k, n + 1 + k, n + k);
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

// ------------------------------------------------------------------ out of the way

/// How long nothing moves before the controls go, and how long with the pointer left on them.
const STILL: f64 = pointer_hide::STILL_SECS;
const STILL_ON_THEM: f64 = 6.0;

/// How long the music may stop before it counts as paused.
const BETWEEN_SONGS: f64 = 1.0;

fn goes_on(stopped: f64) -> bool {
    stopped < BETWEEN_SONGS
}

/// How long the controls stay, still for `still` seconds. `None`: for as long as they're `held`.
fn stays(still: f64, held: bool, on_them: bool) -> Option<f64> {
    (!held).then(|| ((if on_them { STILL_ON_THEM } else { STILL }) - still).max(0.0))
}

/// How far the pointer goes before it counts as moved: a desk shaking with the bass isn't.
const NUDGE: f32 = 8.0;

/// Whether anything was done this frame: a key, a click, the wheel, or the pointer moved
/// further than [`NUDGE`] from where it was the last time.
fn stirred(ctx: &Context) -> bool {
    let rested = Id::unique("np-pointer-rested");
    let at = ctx.input(|i| i.pointer.latest_pos());
    let from = ctx.data(|d| d.get_temp::<egui::Pos2>(rested));
    let far = match (at, from) {
        (Some(a), Some(b)) => a.distance(b) > NUDGE,
        (a, b) => a.is_some() != b.is_some(),
    };
    let moves = |e: &egui::Event| matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_));
    let more = ctx.input(|i| i.pointer.any_down() || i.events.iter().any(|e| !moves(e)));
    // The wheel over a cover is taken before it gets here, but noted.
    let done = far || more || pointer_hide::wheeled(ctx);
    if done {
        ctx.data_mut(|d| match at {
            Some(p) => {
                d.insert_temp(rested, p);
            }
            None => d.remove::<egui::Pos2>(rested),
        });
    }
    done
}

/// Once a frame, before anything of Now playing: how much of its controls shows. They go
/// while a song plays and nothing moves, the player bar and the window's buttons with them,
/// and are back with the next move. Full screen has its own way (`nowplaying::body`).
pub(super) fn rest(app: &mut App, ctx: &Context, now: f64) {
    let since_id = Id::unique("np-still-since");
    // From one song to the next nothing plays for a moment: that isn't a pause.
    let played = Id::unique("np-last-played");
    let plays = app.playing() || app.buffering;
    if plays {
        ctx.data_mut(|d| d.insert_temp(played, now));
    }
    let paused = now - ctx.data(|d| d.get_temp::<f64>(played)).unwrap_or(f64::MIN);
    let plays = plays || goes_on(paused);
    if !app.playing() && plays {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(BETWEEN_SONGS));
    }
    let on = app.np_rest && app.np_open && !app.fullscreen && !app.settings_open && !(app.queue_shown() && app.queue.sel.on) && app.current().is_some() && plays;
    let moved = !on || stirred(ctx);
    let since = ctx.data(|d| d.get_temp::<f64>(since_id)).filter(|_| !moved).unwrap_or_else(|| {
        ctx.data_mut(|d| d.insert_temp(since_id, now));
        now
    });
    let mut shown = true;
    if on {
        let screen = ctx.content_rect();
        let focused = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|f| f.layer_id == nowplaying::layer() || f.layer_id == nowplaying::bar_layer() || titlebar::has_layer(f.layer_id));
        // Search lyrics is a window, not one of the modals.
        let held = focused || app.seek_drag.is_some() || app.dialog.is_some() || egui::Popup::is_any_open(ctx) || ctx.memory(|m| m.top_modal_layer()).is_some();
        let on_them = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| p.y < screen.top() + 60.0 || p.y > screen.bottom() - app.bar_height());
        if let Some(left) = stays(now - since, held, on_them) {
            shown = left > 0.0;
            if shown {
                // An idle window draws nothing more by itself: come back when it's time.
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left + 0.02));
            }
        }
    }
    app.np_controls = theme::anim_bool(ctx, "np-controls", shown, if shown { 0.22 } else { 0.9 }).clamp(0.0, 1.0);
    titlebar::set_shown(ctx, app.np_controls);
}

// ------------------------------------------------------------------ tabs

const TAB_H: f32 = 34.0;
/// The header's ⋯ and full-screen buttons, and the window buttons' notch with both in it.
const HEADER_BUTTONS_W: f32 = 84.0;
const NOTCH_W: f32 = 196.0;
const TAB_PAD: f32 = 15.0;
/// Sing's part at the end of Lyrics: a line as far from the word as from the microphone after
/// it, which sits in the middle of the tab's round end. With Sing on, the level comes out of it.
const LINE_GAP: f32 = 11.0;
const MIC_W: f32 = TAB_H;
const LEVEL_W: f32 = 150.0;
/// Narrower than this, its slider is too short to use.
const LEVEL_MIN_W: f32 = 110.0;

/// Where the tabs go: on the header's line, in the middle of the window whatever is under them,
/// or as near it as what else is in the header lets them. `None` where there's no room for them
/// (a narrow window), which keeps them in the header's buttons. With it, how wide Sing's level
/// is once it's out: 0 where only the tabs fit.
pub(super) fn tabs_at(app: &App, ui: &Ui, header: Rect, switch_at: Option<Rect>) -> Option<(Rect, f32)> {
    let shut = widths(app, ui, 0.0).iter().map(|t| t.1).sum::<f32>() + 8.0;
    let left = header.left() + titlebar::left_gap(ui.ctx(), header, 0.0) + 44.0;
    // Clear of what's at the other end, the full-screen button that comes out beside ⋯
    // included: measured while it's out, the tabs would move as the pointer gets near.
    let right = if titlebar::notch_shown(ui.ctx()) {
        ui.ctx().content_rect().right() - NOTCH_W
    } else {
        header.right() - titlebar::right_gap(ui.ctx(), header, 0.0) - HEADER_BUTTONS_W
    } - 8.0;
    let middle = header.center().x;
    // The Song/Video switch is over the cover, so right of the middle with a cover on the right.
    // In the middle itself, it has the tabs on its right (a point over: rounding isn't a side).
    let (left, right) = match switch_at.filter(|s| s.intersects(header)) {
        Some(s) if s.center().x > middle + 1.0 => (left, right.min(s.left() - 14.0)),
        Some(s) => (left.max(s.right() + 14.0), right),
        None => (left, right),
    };
    let open = if crate::sing::supported() { sing_open(ui.ctx()) } else { 0.0 };
    let (across, level) = pill_in(Rangef::new(left, right), middle, shut, open)?;
    Some((Rect::from_min_size(pos2(across.min, header.center().y - TAB_H / 2.0 + 4.0), vec2(across.span(), TAB_H + 8.0)), level))
}

/// Where a pill `shut` wide goes in `room`, its middle on `center` if it can, with Sing's level
/// `open` of the way out of it, and how wide that level is all the way out. It grows as much to
/// each side as the level comes out. `None`: it doesn't fit.
fn pill_in(room: Rangef, center: f32, shut: f32, open: f32) -> Option<(Rangef, f32)> {
    let left_over = room.max - room.min - shut;
    if left_over < 0.0 {
        return None;
    }
    let level = if left_over < LEVEL_MIN_W { 0.0 } else { left_over.min(LEVEL_W) };
    let w = shut + level * open;
    // Rounding can put the last place it fits a hair before the first.
    let x = (center - w / 2.0).clamp(room.min, (room.max - w).max(room.min));
    Some((Rangef::new(x, x + w), level))
}

/// The tabs shown and how wide each is, Sing's part of Lyrics included, with `level` of its
/// level out.
fn widths(app: &App, ui: &Ui, level: f32) -> Vec<(NpTab, f32, &'static str)> {
    let mut tabs = vec![(NpTab::Lyrics, crate::tr!("settings-lyrics")), (NpTab::UpNext, crate::tr!("ui-up-next")), (NpTab::Related, crate::tr!("player-related"))];
    if app.show_comments {
        tabs.push((NpTab::Comments, crate::tr!("player-comments")));
    }
    tabs.into_iter()
        .map(|(tab, label)| {
            let text = ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(13.5), Color32::PLACEHOLDER).size().x;
            let sing = if tab == NpTab::Lyrics && crate::sing::supported() { LINE_GAP + MIC_W - TAB_PAD + level } else { 0.0 };
            (tab, text + 2.0 * TAB_PAD + sing, label)
        })
        .collect()
}

/// How far the singer's level is out beside the microphone.
fn sing_open(ctx: &Context) -> f32 {
    theme::anim_bool(ctx, "np-sing-open", crate::sing::on() && crate::sing::track_ok(), 0.3)
}

/// Lyrics, Up next, Related and Comments in one pill, the light behind the one that's on
/// gliding between them. Sing is part of Lyrics: its microphone, then the singer's level,
/// `level_w` wide.
pub(super) fn tabs(app: &mut App, ui: &mut Ui, (at, level_w): (Rect, f32), no_lyrics: bool, video_mode: bool) {
    if !app.show_comments && app.np_tab == NpTab::Comments {
        app.np_tab = NpTab::Art;
    }
    let radius = at.height() / 2.0;
    if let Some(g) = app.look().app.glass.switch {
        crate::shader::frost(ui.painter(), at, crate::shader::Frost { look: g, radius, opacity: ui.opacity(), fade: 0.0 });
    }
    ui.painter().rect_filled(at, radius, theme::shade(0.3));
    ui.painter().rect_stroke(at, radius, egui::Stroke::new(1.0, theme::with_alpha(Color32::WHITE, 0.07)), egui::StrokeKind::Inside);
    let on = |app: &App, tab: NpTab| match tab {
        NpTab::Lyrics => app.np_tab == NpTab::Lyrics && !no_lyrics,
        NpTab::UpNext => app.np_tab == NpTab::UpNext || (app.queue_open && app.queue_beside()),
        t => app.np_tab == t,
    };
    let tabs = widths(app, ui, level_w * sing_open(ui.ctx()));
    let mut x = at.left() + 4.0;
    let mut places = Vec::new();
    for &(tab, w, label) in &tabs {
        places.push((tab, Rect::from_min_size(pos2(x, at.top() + 4.0), vec2(w, TAB_H)), label));
        x += w;
    }
    // Measured from the pill's own edge, so it doesn't lag behind when the pill moves.
    let picked = places.iter().find(|p| on(app, p.0)).map(|p| p.1);
    let lit = theme::anim_bool(ui.ctx(), "np-tab-lit", picked.is_some(), 0.2);
    let last = Id::unique("np-tab-last");
    let to = picked.map(|r| (r.left() - at.left(), r.right() - at.left())).or_else(|| ui.ctx().data(|d| d.get_temp::<(f32, f32)>(last)));
    if let Some((l, r)) = to {
        ui.ctx().data_mut(|d| d.insert_temp(last, (l, r)));
        let (l, r) = (theme::anim(ui.ctx(), "np-tab-l", l, 0.3), theme::anim(ui.ctx(), "np-tab-r", r, 0.3));
        let light = Rect::from_x_y_ranges(at.left() + l..=at.left() + r, at.top() + 4.0..=at.bottom() - 4.0);
        ui.painter().rect_filled(light, TAB_H / 2.0, theme::with_alpha(Color32::WHITE, 0.2 * lit));
    }
    for (tab, r, label) in places {
        let off = tab == NpTab::Lyrics && no_lyrics;
        let g = ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(13.5), Color32::PLACEHOLDER);
        let text_w = g.size().x;
        // Beside Sing's slider only the word is the tab: a miss mustn't close the lyrics.
        let sings = tab == NpTab::Lyrics && crate::sing::supported() && level_w * sing_open(ui.ctx()) > 0.0;
        let hit = if sings { r.with_max_x(r.left() + TAB_PAD + text_w) } else { r };
        let resp = ui.interact(hit, Id::unique(("np-tab", label)), if off { Sense::hover() } else { Sense::click() });
        let resp = if off {
            resp.on_hover_text(if video_mode { crate::tr!("player-video-lyrics") } else { crate::tr!("player-no-lyrics") })
        } else {
            named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand)
        };
        let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), on(app, tab), 0.2);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() && !off, 0.12);
        let ink = theme::with_alpha(Color32::WHITE, if off { 0.32 } else { (0.66 + 0.34 * s.max(h)).min(1.0) });
        ui.painter().galley(pos2(r.left() + TAB_PAD, r.center().y - g.size().y / 2.0), g, ink);
        widgets::focus_ring(ui, &resp, r, TAB_H / 2.0);
        if resp.clicked() {
            match tab {
                NpTab::Lyrics => app.toggle_lyrics(),
                NpTab::UpNext => app.toggle_queue(),
                // The one that's on, clicked again, leaves the cover on its own.
                t => app.np_tab = if app.np_tab == t { NpTab::Art } else { t },
            }
        }
        if tab == NpTab::Lyrics && crate::sing::supported() {
            let mic = Rect::from_min_size(pos2(r.left() + TAB_PAD + text_w + LINE_GAP, r.top()), vec2(MIC_W, TAB_H));
            sing::in_tab(app, ui, mic, level_w, sing_open(ui.ctx()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_are_kept_by_their_key_and_go_round() {
        for l in Look::ALL {
            assert_eq!(Look::from_key(l.key()), l);
        }
        assert_eq!(Look::from_key("from a newer version"), Look::Theme);
        assert_eq!(Look::Words.step(1), Look::Theme);
        assert_eq!(Look::Theme.step(-1), Look::Words);
    }

    /// Over any theme, each look is what it says, and the theme's own is untouched.
    #[test]
    fn a_look_goes_over_every_theme() {
        for theme in crate::preset::all() {
            assert!(std::ptr::eq(Look::Theme.over(theme), theme));
            let record = Look::Record.over(theme);
            assert!(record.cover.shape == Shape::Record && record.cover.layout == Layout::Split);
            let poster = Look::Poster.over(theme);
            assert!(poster.background.fullbleed(false) && poster.background.fullbleed(true));
            assert!(poster.now_playing.shows_info_card(false));
            let words = Look::Words.over(theme);
            assert!(words.cover.layout_in(true) == Layout::LyricsOnly && !words.background.fullbleed(true));
            assert!(std::ptr::eq(record, Look::Record.over(theme)), "made once");
            assert!(record.id == theme.id && record.chrome.bar_height == theme.chrome.bar_height);
        }
    }

    /// What a theme sets for its own layout doesn't come along into another.
    #[test]
    fn a_look_leaves_the_themes_layout_behind() {
        let mut theme = crate::preset::all()[0].clone();
        theme.cover.side = Side::Right;
        theme.now_playing.fullscreen_panel_frac = Some(0.4);
        for look in [Look::Poster, Look::Words] {
            assert_eq!(look.make(&theme).now_playing.fullscreen_panel_frac, None);
        }
        assert!(Look::Poster.make(&theme).cover.side == Side::Left);
        assert!(Look::Record.make(&theme).cover.side == Side::Right, "a record goes where the cover does");
    }

    /// Sing's level never costs the tabs their place: it takes what's left, or stays in.
    #[test]
    fn the_tabs_stay_when_the_level_has_no_room() {
        let at = |right: f32, center: f32, open: f32| pill_in(Rangef::new(100.0, right), center, 260.0, open);
        assert_eq!(at(359.0, 230.0, 0.0), None);
        assert_eq!(at(359.0, 230.0, 1.0), None);
        // Room for the tabs alone, for a short level, and for all of it.
        assert_eq!(at(400.0, 250.0, 1.0), Some((Rangef::new(120.0, 380.0), 0.0)));
        assert_eq!(at(480.0, 250.0, 1.0), Some((Rangef::new(100.0, 480.0), 120.0)));
        assert_eq!(at(900.0, 325.0, 1.0), Some((Rangef::new(120.0, 530.0), LEVEL_W)));
        // It's as wide in the end from the start, and the pill moves no more than it comes out.
        let mut last = at(480.0, 350.0, 0.0).unwrap();
        for i in 1..=50 {
            let next = at(480.0, 350.0, i as f32 / 50.0).unwrap();
            assert_eq!(next.1, last.1);
            assert!(next.0.min >= 100.0 && next.0.max <= 480.01);
            assert!((next.0.min - last.0.min).abs() <= 120.0 / 50.0 + 0.01);
            last = next;
        }
    }

    /// With room on both sides its middle stays put as the level comes out.
    #[test]
    fn the_tabs_stay_in_the_middle() {
        for open in [0.0, 0.5, 1.0] {
            let (at, level) = pill_in(Rangef::new(100.0, 1700.0), 960.0, 260.0, open).unwrap();
            assert!((at.center() - 960.0).abs() < 0.01 && (at.span() - 260.0 - LEVEL_W * open).abs() < 0.01);
            assert_eq!(level, LEVEL_W);
        }
    }

    /// Where it only just fits, rounding doesn't leave it nowhere to go.
    #[test]
    fn the_tabs_go_where_they_just_fit() {
        for i in 0..2000 {
            let (left, shut) = (64.0 + i as f32 * 0.137, 263.3 + i as f32 * 0.071);
            for level in [0.0, 111.7, 149.9] {
                if let Some((at, _)) = pill_in(Rangef::new(left, left + shut + level), 500.0, shut, 1.0) {
                    assert!(at.min >= left && at.max <= left + shut + level + 0.01);
                }
            }
        }
    }

    #[test]
    fn controls_go_once_nothing_moves() {
        assert_eq!(stays(0.0, false, false), Some(STILL));
        assert_eq!(stays(STILL, false, false), Some(0.0));
        assert_eq!(stays(STILL, false, true), Some(STILL_ON_THEM - STILL), "longer with the pointer on them");
        assert_eq!(stays(60.0, false, true), Some(0.0), "but not for good");
        assert_eq!(stays(60.0, true, false), None, "a menu open holds them");
        assert!(goes_on(0.3) && !goes_on(2.0), "the gap between two songs isn't a pause");
    }
}
