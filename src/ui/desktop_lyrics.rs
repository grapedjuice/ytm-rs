//! Desktop lyrics: the line being sung in a see-through window of its own, above the other
//! windows, so the lyrics can be read over any app or game. Locked, it lets every click
//! through to what's under it; unlocked, pointing at it shows a frame to drag it by, its
//! sides to resize it from, and buttons to lock or hide it.
//!
//! Turned on, locked and sized from Now playing's ⋯ menu (see `nowplaying`), or the
//! command palette.
//!
//! Only OpenGL can make the window see-through, and only when the app's first window was
//! made so: the setting takes effect from the next start (see `main`). On Wayland the app
//! opens an X11 window instead, which can be placed and kept above the others.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use egui::{Color32, Pos2, Rect, ResizeDirection, Sense, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};

use super::widgets;
use super::{App, karaoke};
use crate::theme::{self, icon};

// Decisions that are easy to change.

/// The window the first time, in points.
const SIZE: Vec2 = vec2(860.0, 120.0);
const MIN_SIZE: Vec2 = vec2(320.0, 64.0);
/// Above the work area's bottom, the first time: clear of a taskbar or dock.
const BOTTOM_GAP: f32 = 80.0;
/// The line's text size in points: min, max, step, and the first one.
pub const TEXT: (f32, f32, f32) = (12.0, 96.0, 1.0);
pub const TEXT_DEFAULT: f32 = 30.0;
/// The A− and A+ buttons' step, in points.
const TEXT_BUTTON_STEP: f32 = 2.0;
/// The frame's corners.
const RADIUS: f32 = 14.0;
/// Its sides, where a drag resizes the window.
const EDGE: f32 = 8.0;
/// After the pointer leaves, the frame stays this long, in seconds.
const LINGER: f64 = 0.6;

static SEE_THROUGH: AtomicBool = AtomicBool::new(false);

/// This run's first window was made see-through, on OpenGL: the lyrics' window can be
/// too. Set once by `main`, before the window opens.
pub fn set_see_through(on: bool) {
    SEE_THROUGH.store(on, Ordering::Relaxed);
}

pub fn see_through() -> bool {
    SEE_THROUGH.load(Ordering::Relaxed)
}

pub(super) struct DesktopLyrics {
    pub on: bool,
    /// Clicks go through it.
    pub locked: bool,
    /// The line's text size, in points.
    pub text: f32,
    /// A dark outline around the words, so they read over a light window too.
    pub outline: bool,
    /// Its outer top-left and inner size, in points, where it was last.
    place: Option<Pos2>,
    size: Vec2,
    /// Where this opening started. The builder keeps it so egui doesn't move the window
    /// back each frame while it's dragged or resized.
    opened: Option<(Option<Pos2>, Vec2)>,
    view: karaoke::View,
    key: u64,
    /// When the pointer was last on it, in egui's time.
    hovered_at: f64,
}

impl DesktopLyrics {
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Self {
        let rect = get("desktop_lyrics_rect").and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 4 && n.iter().all(|x| x.is_finite())).then(|| (pos2(n[0], n[1]), vec2(n[2], n[3]).max(MIN_SIZE)))
        });
        DesktopLyrics {
            on: get("desktop_lyrics").is_some_and(|v| v == "1"),
            locked: get("desktop_lyrics_locked").is_some_and(|v| v == "1"),
            outline: get("desktop_lyrics_outline").is_none_or(|v| v == "1"),
            text: get("desktop_lyrics_text").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(TEXT_DEFAULT).clamp(TEXT.0, TEXT.1),
            place: rect.map(|r| r.0),
            size: rect.map_or(SIZE, |r| r.1),
            opened: None,
            view: karaoke::View::default(),
            key: 0,
            hovered_at: f64::NEG_INFINITY,
        }
    }

    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        let b = |on: bool| if on { "1" } else { "0" }.to_owned();
        storage.set_string("desktop_lyrics", b(self.on));
        storage.set_string("desktop_lyrics_locked", b(self.locked));
        storage.set_string("desktop_lyrics_text", format!("{}", self.text));
        storage.set_string("desktop_lyrics_outline", b(self.outline));
        if let Some(p) = self.place {
            storage.set_string("desktop_lyrics_rect", format!("{},{},{},{}", p.x, p.y, self.size.x, self.size.y));
        }
    }

    /// Turned on, it shows only from the next start: the window it needs is made then.
    pub fn needs_restart(&self) -> bool {
        self.on && (!see_through() || (crate::wayland_session() && crate::wayland_window()))
    }
}

/// Shows where the lyrics' window can be: OpenGL draws the app.
pub fn available() -> bool {
    crate::renderer::active() == crate::renderer::Renderer::OpenGl
}

/// The lyrics' window. From `App::ui`, before the hidden window's early return: it stays
/// up with the app in the tray or minimized.
pub(super) fn show(app: &mut App, ctx: &egui::Context) {
    if !app.desktop_lyrics.on || !available() || app.current().is_none() {
        app.desktop_lyrics.opened = None;
        return;
    }
    let d = &mut app.desktop_lyrics;
    let (start, size) = *d.opened.get_or_insert_with(|| (d.place.or_else(|| first_place(ctx, d.size)), d.size));
    let mut builder = ViewportBuilder::default()
        .with_title(crate::tr!("settings-desktop-lyrics"))
        .with_app_id("ytm-rs-lyrics")
        .with_inner_size(size)
        .with_min_inner_size(MIN_SIZE)
        .with_decorations(false)
        .with_resizable(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_transparent(true)
        // Not the keyboard: the user is in another app, reading along.
        .with_active(false)
        .with_mouse_passthrough(app.desktop_lyrics.locked);
    if let Some(p) = start {
        builder = builder.with_position(p);
    }
    let animating = ctx.show_viewport_immediate(ViewportId::from_hash_of("desktop-lyrics"), builder, |ui, _| body(app, ui));
    if animating {
        // Repaints come from the app's window: an immediate viewport is drawn in its pass.
        super::pace::repaint_after(ctx, Duration::from_millis(16));
    }
}

/// Centered above the work area's bottom.
fn first_place(ctx: &egui::Context, size: Vec2) -> Option<Pos2> {
    let ppp = ctx.pixels_per_point();
    let area = crate::fullscreen::work_area()
        .map(|r| Rect::from_min_max((r.min.to_vec2() / ppp).to_pos2(), (r.max.to_vec2() / ppp).to_pos2()))
        .or_else(|| ctx.input(|i| i.viewport().monitor_size).map(|s| Rect::from_min_size(Pos2::ZERO, s)))?;
    Some(pos2(area.center().x - size.x / 2.0, area.bottom() - size.y - BOTTOM_GAP))
}

/// Draws the window's contents. Returns whether it's moving and wants frames.
fn body(app: &mut App, ui: &mut Ui) -> bool {
    let ctx = ui.ctx().clone();
    let r = ctx.content_rect();
    let now = ctx.input(|i| i.time);
    if ctx.input(|i| i.viewport().close_requested()) {
        app.desktop_lyrics.on = false;
    }
    // Where it is now, to open there next time. Only once the system has placed it.
    if let Some(o) = ctx.input(|i| i.viewport().outer_rect).filter(|o| o.width() >= MIN_SIZE.x * 0.5) {
        app.desktop_lyrics.place = Some(o.min);
    }
    if let Some(i) = ctx.input(|i| i.viewport().inner_rect).filter(|i| i.width() >= MIN_SIZE.x * 0.5) {
        app.desktop_lyrics.size = i.size();
    }

    let locked = app.desktop_lyrics.locked;
    let hovered = !locked && ctx.input(|i| i.pointer.hover_pos().is_some());
    if hovered {
        app.desktop_lyrics.hovered_at = now;
    }
    let lingering = now - app.desktop_lyrics.hovered_at < LINGER;
    let frame = if locked { 0.0 } else { theme::anim_bool(&ctx, "desktop-lyrics-frame", hovered || lingering, 0.15) };
    if !locked && !hovered && lingering {
        ctx.request_repaint_after(Duration::from_secs_f64(LINGER - (now - app.desktop_lyrics.hovered_at)));
    }
    // Without a see-through window this one is black anyway: give it its frame for good.
    let fill = if see_through() { frame } else { 1.0 };
    if fill > 0.0 {
        let p = ui.painter();
        p.rect_filled(r.shrink(1.0), RADIUS, Color32::from_black_alpha((120.0 * fill) as u8));
        p.rect_stroke(r.shrink(1.0), RADIUS, egui::Stroke::new(1.0, Color32::from_white_alpha((40.0 * frame) as u8)), egui::StrokeKind::Inside);
    }

    if !locked {
        moves(ui, r);
        // The wheel over it sizes the text: there's nothing in it to scroll.
        let wheel = ctx.input(|i| if i.pointer.hover_pos().is_some() { i.smooth_scroll_delta.y } else { 0.0 });
        if wheel != 0.0 {
            set_text(app, app.desktop_lyrics.text + wheel / 20.0);
        }
    }
    let lines = r.shrink2(vec2(28.0, 6.0));
    let animating = lyric(app, ui, lines, now);
    if !locked && frame > 0.01 {
        buttons(app, ui, r, frame);
    }
    animating || (frame > 0.0 && frame < 1.0)
}

/// Unlocked: its background drags the window, its sides resize it.
fn moves(ui: &mut Ui, r: Rect) {
    let ctx = ui.ctx().clone();
    let bg = ui.interact(r, egui::Id::unique("desktop-lyrics-move"), Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab);
    if bg.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    for (side, dir, cursor) in [
        (Rect::from_min_max(pos2(r.right() - EDGE, r.top()), r.max), ResizeDirection::East, egui::CursorIcon::ResizeHorizontal),
        (Rect::from_min_max(r.min, pos2(r.left() + EDGE, r.bottom())), ResizeDirection::West, egui::CursorIcon::ResizeHorizontal),
        (Rect::from_min_max(pos2(r.left() + EDGE, r.bottom() - EDGE), pos2(r.right() - EDGE, r.bottom())), ResizeDirection::South, egui::CursorIcon::ResizeVertical),
        (Rect::from_min_max(pos2(r.left() + EDGE, r.top()), pos2(r.right() - EDGE, r.top() + EDGE)), ResizeDirection::North, egui::CursorIcon::ResizeVertical),
    ] {
        let edge = ui.interact(side, egui::Id::unique(("desktop-lyrics-edge", format!("{dir:?}"))), Sense::drag()).on_hover_cursor(cursor);
        if edge.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

/// Kept unrounded, so the wheel's small steps add up; drawn at whole points.
fn set_text(app: &mut App, size: f32) {
    app.desktop_lyrics.text = size.clamp(TEXT.0, TEXT.1);
}

/// Lock and hide in the top-right corner, and text smaller and larger in the top-left,
/// while the frame shows.
fn buttons(app: &mut App, ui: &mut Ui, r: Rect, shown: f32) {
    let mut x = r.left() + 8.0;
    for (label, name, step) in [("A\u{2212}", crate::tr!("desktop-lyrics-smaller"), -TEXT_BUTTON_STEP), ("A+", crate::tr!("desktop-lyrics-larger"), TEXT_BUTTON_STEP)] {
        let at = Rect::from_min_size(pos2(x, r.top() + 6.0), vec2(36.0, 31.0));
        let resp = ui.interact(at, egui::Id::unique(("desktop-lyrics-text", label)), Sense::click()).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let resp = widgets::named(resp, name);
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(at, 8.0, Color32::from_white_alpha((30.0 * shown) as u8));
        }
        p.text(at.center(), egui::Align2::CENTER_CENTER, label, theme::semibold(15.0), Color32::from_white_alpha((230.0 * shown) as u8));
        if resp.clicked() {
            set_text(app, app.desktop_lyrics.text.round() + step);
        }
        x += at.width() + 2.0;
    }
    let size = 15.0;
    let d: f32 = size + 16.0;
    let mut x = r.right() - 8.0 - d;
    for (glyph, name, key) in [
        (icon::X, crate::tr!("desktop-lyrics-hide"), "hide"),
        (icon::PIN, crate::tr!("desktop-lyrics-lock"), "lock"),
    ] {
        let at = Rect::from_min_size(pos2(x, r.top() + 6.0), Vec2::splat(d));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
        child.multiply_opacity(shown);
        if widgets::icon_button(&mut child, glyph, size, name, false).clicked() {
            match key {
                "hide" => app.desktop_lyrics.on = false,
                _ => app.desktop_lyrics.locked = true,
            }
        }
        x -= d;
    }
}

/// The line being sung, with the same word-by-word sweep as the mini player's pill.
/// Before the first line (and for a song without synced lyrics) the song's name, dimmed.
fn lyric(app: &mut App, ui: &mut Ui, area: Rect, now: f64) -> bool {
    let size = app.desktop_lyrics.text.round();
    let playing = app.playing();
    let pos = app.audio.status.position_smooth().as_secs_f64() - app.audio.status.lyric_latency().as_secs_f64();
    let pos = app.lyric_clock.tick(pos, playing, now, app.audio.status.speed() as f64);
    // The fields one by one, not `app`'s methods: the lyrics stay borrowed while the view,
    // beside them, changes.
    let synced = app.lyrics.as_ref().and_then(|(id, set)| Some((id, set.get(app.lyric_prefs.choose(id, set)?)?)));
    let Some((id, lyrics)) = synced.filter(|(_, l)| l.sync != crate::lyrics::Sync::None) else {
        name(app, ui, area, size);
        return false;
    };
    let t = pos - app.lyric_prefs.offset(id, lyrics.provider, lyrics.sync == crate::lyrics::Sync::Word);
    let t_ms = (t * 1000.0) as i32;
    if !lyrics.lines.iter().any(|l| !l.instrumental && !l.text.trim().is_empty() && l.start <= t_ms) {
        name(app, ui, area, size);
        return false;
    }
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut h);
        lyrics.provider.key().hash(&mut h);
        "desktop".hash(&mut h);
        size.to_bits().hash(&mut h);
        h.finish()
    };
    if app.desktop_lyrics.key != key {
        app.desktop_lyrics.key = key;
        app.desktop_lyrics.view.reset();
    }
    let mut line_ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
    line_ui.set_clip_rect(area);
    let lucid = crate::preset::get("lucid");
    let frame = karaoke::Frame {
        lyrics,
        key,
        roman: Vec::new(),
        trans: Vec::new(),
        t,
        playing,
        now,
        rect: area,
        style: style(),
        accent: crate::preset::hex(&lucid.accent).unwrap_or(Color32::WHITE),
        centered: true,
        own: karaoke::Own {
            scale: 1.0,
            weight: None,
            deco_scale: 1.0,
            size: Some(size),
            anchor: Some(0.5),
            padding: Some(0.0),
            ink: None,
            follow: true,
            active_row: true,
            outline: if app.desktop_lyrics.outline { outline_width(size) } else { 0.0 },
        },
        fullscreen: false,
        glass_chip: None,
        quick_scroll: false,
        soft: false,
    };
    let mut view = std::mem::take(&mut app.desktop_lyrics.view);
    let out = view.show(&mut line_ui, frame);
    app.desktop_lyrics.view = view;
    out.animating
}

/// The outline's width for text `size` points: thin enough to keep the letters open.
fn outline_width(size: f32) -> f32 {
    (size * 0.05).clamp(1.0, 3.0)
}

/// Lucid's look, with a shadow under the words so they read over a light window too.
fn style() -> &'static crate::preset::LyricStyle {
    static STYLE: std::sync::OnceLock<crate::preset::LyricStyle> = std::sync::OnceLock::new();
    STYLE.get_or_init(|| {
        let mut s = crate::preset::get("lucid").lyrics.clone();
        s.word_shadow = Some([1.5, 0.85]);
        s.word_shadow_unsung = true;
        s
    })
}

/// The song's title and artists, dimmed, in the middle.
fn name(app: &App, ui: &Ui, area: Rect, size: f32) {
    let Some(t) = app.current() else { return };
    let text = format!("{} · {}", t.title, t.artist_line());
    let g = widgets::galley(ui, &text, theme::semibold(size * 0.6), Color32::WHITE, area.width());
    let at = area.center() - g.size() / 2.0;
    let p = ui.painter();
    if app.desktop_lyrics.outline {
        let w = outline_width(size * 0.6);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            p.galley_with_override_text_color(at + vec2(a.cos(), a.sin()) * w, g.clone(), Color32::from_black_alpha(200));
        }
    }
    p.galley_with_override_text_color(at + vec2(0.0, 1.5), g.clone(), Color32::from_black_alpha(180));
    p.galley_with_override_text_color(at, g, Color32::from_white_alpha(220));
}
