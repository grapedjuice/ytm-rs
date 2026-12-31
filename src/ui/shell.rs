//! App chrome: background, sidebar, top bar, player bar, queue drawer, toasts.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use egui::emath::GuiRounding as _;
use egui::{Align2, Color32, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};

use super::song_sound::{Tempo, Vibe};
use super::widgets::{self, icon_at, icon_button, named, paint_cover, text_at};
use super::{Action, App, LibTab, NpTab, Page, Repeat, fmt_time, row_drag};
use crate::link::{self, Link};
use crate::model::{Card, Target};
use crate::shader::Params;
use crate::theme::{self, icon};

// ------------------------------------------------------------------ background

/// Vertical gradient (top colour → bottom colour) over `rect`.
use egui::lerp;

pub fn vgradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    gradient(painter, rect, [top, top, bottom, bottom]);
}

/// `vgradient` along a smoothstep, so it has no visible start or end.
pub fn smooth_vgradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    const ROWS: usize = 12;
    let mut mesh = egui::Mesh::default();
    for i in 0..=ROWS {
        let t = i as f32 / ROWS as f32;
        let c = top.lerp_to_gamma(bottom, t * t * (3.0 - 2.0 * t));
        let y = lerp(rect.top()..=rect.bottom(), t);
        mesh.colored_vertex(pos2(rect.left(), y), c);
        mesh.colored_vertex(pos2(rect.right(), y), c);
        if i > 0 {
            let at = (i * 2) as u32;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The same ramp across `rect`, from `left` to `right`.
pub fn smooth_hgradient(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    const COLS: usize = 12;
    let mut mesh = egui::Mesh::default();
    for i in 0..=COLS {
        let t = i as f32 / COLS as f32;
        let c = left.lerp_to_gamma(right, t * t * (3.0 - 2.0 * t));
        let x = lerp(rect.left()..=rect.right(), t);
        mesh.colored_vertex(pos2(x, rect.top()), c);
        mesh.colored_vertex(pos2(x, rect.bottom()), c);
        if i > 0 {
            let at = (i * 2) as u32;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// `color` over `rect`, held down to the last `fade` points and fading out along a smoothstep
/// over those — and over `feather` points at its left and right ends — matching the frosted top
/// row's own fade.
fn fade_out_down(painter: &egui::Painter, rect: Rect, fade: f32, feather: f32, color: Color32) {
    const ROWS: usize = 12;
    const ENDS: usize = 8;
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);

    let mut xs = Vec::with_capacity(if feather > 0.0 { 2 * ENDS + 2 } else { 2 });
    if feather > 0.0 {
        let half = rect.width() * 0.5;
        let f = feather.min(half);
        for i in 0..=ENDS {
            let t = i as f32 / ENDS as f32;
            xs.push((rect.left() + f * t, smooth(t)));
        }
        let right_start = rect.right() - f;
        for i in 0..=ENDS {
            let t = i as f32 / ENDS as f32;
            if i == 0 && (right_start - (rect.left() + f)).abs() < 0.01 {
                continue;
            }
            xs.push((right_start + f * t, 1.0 - smooth(t)));
        }
    } else {
        xs.push((rect.left(), 1.0));
        xs.push((rect.right(), 1.0));
    }

    let from = (rect.bottom() - fade).max(rect.top());
    let mut ys = Vec::with_capacity(ROWS + 2);
    if from > rect.top() {
        ys.push((rect.top(), 1.0));
    }
    for i in 0..=ROWS {
        let t = i as f32 / ROWS as f32;
        ys.push((lerp(from..=rect.bottom(), t), 1.0 - smooth(t)));
    }

    let cols = xs.len() as u32;
    let mut mesh = egui::Mesh::default();
    for (iy, &(y, vy)) in ys.iter().enumerate() {
        for &(x, vx) in &xs {
            let c = Color32::TRANSPARENT.lerp_to_gamma(color, vx * vy);
            mesh.colored_vertex(pos2(x, y), c);
        }
        if iy > 0 {
            let row = iy as u32 * cols;
            let prev = row - cols;
            for ix in 0..(cols - 1) {
                mesh.add_triangle(prev + ix, prev + ix + 1, row + ix);
                mesh.add_triangle(prev + ix + 1, row + ix + 1, row + ix);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A darkening over a picture drawn by `widgets::paint_remote`: black at alpha `top` down to
/// where `ys` starts, fading to `bottom` where it ends, and `bottom` on down. It's drawn in
/// one piece the way the picture was (corners rounded by `cr`, or a squircle of `radius`), so
/// it covers it edge to edge and can't begin or end partway down in a line.
pub fn picture_wash(
    painter: &egui::Painter,
    rect: Rect,
    cr: egui::CornerRadius,
    radius: f32,
    ys: egui::Rangef,
    top: f32,
    bottom: f32,
) {
    let (low, high) = (
        top.min(bottom).clamp(0.0, 1.0),
        top.max(bottom).clamp(0.0, 1.0),
    );
    if high <= 0.0 {
        return;
    }
    let squircle = crate::preset::active().app.squircle
        && radius >= 6.0
        && cr == egui::CornerRadius::same(cr.nw);
    // Where the picture really is: a filled rect goes on whole pixels.
    let shape = if squircle {
        rect
    } else {
        egui::emath::GuiRounding::round_to_pixels(rect, painter.ctx().pixels_per_point())
    };
    let v = |y: f32| {
        let s = (y - ys.min) / ys.span().max(1.0);
        0.25 + 0.5 * if top > bottom { s } else { 1.0 - s }
    };
    // `high` times a ramp the GPU stretches over `ys` and holds past its ends, so it's exact
    // on any mesh: down the ramp's right column it goes from white to clear, down its left it
    // stays white, and across it the fade's low end comes out at `low / high`.
    let u = 0.75 - 0.5 * low / high;
    let ramp = ramp_texture(painter.ctx());
    let uv = Rect::from_x_y_ranges(u..=u, v(shape.top())..=v(shape.bottom()));
    if squircle {
        widgets::paint_squircle_image(painter, ramp.id(), rect, radius, uv, theme::shade(high));
    } else {
        painter.add(
            egui::epaint::RectShape::filled(rect, cr, theme::shade(high))
                .with_texture(ramp.id(), uv),
        );
    }
}

/// White, except its bottom right texel clear, for `picture_wash`.
fn ramp_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::unique("picture-wash-ramp");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let t = ctx.load_texture(
        "picture-wash-ramp",
        egui::ColorImage::new(
            [2, 2],
            vec![
                Color32::WHITE,
                Color32::WHITE,
                Color32::WHITE,
                Color32::TRANSPARENT,
            ],
        ),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Horizontal gradient (left colour → right colour) over `rect`.
pub fn hgradient(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    gradient(painter, rect, [left, right, left, right]);
}

/// Corner colours: left top, right top, left bottom, right bottom.
fn gradient(painter: &egui::Painter, rect: Rect, c: [Color32; 4]) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), c[0]);
    mesh.colored_vertex(rect.right_top(), c[1]);
    mesh.colored_vertex(rect.left_bottom(), c[2]);
    mesh.colored_vertex(rect.right_bottom(), c[3]);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

/// The background mode browse pages use: the theme's own choice, else whatever now
/// playing uses.
fn page_mode(look: &crate::preset::Preset) -> crate::preset::BgMode {
    use crate::preset::{BgMode, PageBg};
    // A theme file's background is the page. A flat colour returns before this.
    if theme::file_background().is_some() {
        return BgMode::Solid;
    }
    match look.app.page_bg {
        PageBg::Same => look.background.mode,
        PageBg::Static => BgMode::CoverStatic,
        PageBg::Accent => BgMode::AccentGradient,
        PageBg::Solid => BgMode::Solid,
    }
}

/// Range and step of Settings › Appearance › Background speed and brightness, as
/// multiples of the theme's own (1: the theme's).
pub const BG_SPEED: (f32, f32, f32) = (0.25, 3.0, 0.25);
pub const BG_BRIGHTNESS: (f32, f32, f32) = (0.5, 2.0, 0.1);

/// A saved factor: the theme's own (1) unless one in range was saved, on its steps so
/// stepping can come back to exactly 100%.
pub fn load_factor(saved: Option<String>, (min, max, step): (f32, f32, f32)) -> f32 {
    let v = saved
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(1.0);
    (((v / step).round() * step * 100.0).round() / 100.0).clamp(min, max)
}

/// Settings › Appearance › Animation speed as saved: a factor in its range, or "off" for
/// [`crate::theme::ANIM_OFF`].
pub fn load_anim_speed(saved: Option<String>) -> f32 {
    match saved.as_deref() {
        Some("off") => crate::theme::ANIM_OFF,
        _ => load_factor(saved, crate::theme::ANIM_SPEED_RANGE),
    }
}

/// The animation speed as it's saved ([`load_anim_speed`] reads it back).
pub fn save_anim_speed(v: f32) -> String {
    if v >= crate::theme::ANIM_OFF {
        "off".to_owned()
    } else {
        format!("{v:.2}")
    }
}

/// Moves the animated background's clock on by a frame. Now playing's backdrop runs on
/// it too, also where the pages' background isn't drawn (full screen).
pub fn background_clock(app: &mut App, now: f64) {
    use crate::preset::BgMode;
    let elapsed = (now - app.last_frame).max(0.0);
    let dt = elapsed.min(0.1);
    app.last_frame = now;
    // A theme's turning or pulsing cover keeps the wall clock's pace (paused too), times Background speed.
    app.layer_time += elapsed * app.bg_speed as f64;
    if app.anim_bg && app.playing() {
        app.drift_time += dt * app.bg_speed as f64;
    }
    let b = &app.look().background;
    let animated = matches!(b.mode, BgMode::Kawarp | BgMode::CoverFullbleed) && b.speed > 0.0;
    if app.anim_bg && animated && app.playing() {
        // `audioSpeedMultiplier`: louder music moves it faster.
        let boost = if app.reactive_bg {
            1.0 + app.audio.status.level().min(1.0) * b.audio_speed
        } else {
            1.0
        };
        app.bg_time += dt * (b.speed * app.bg_speed) as f64 * boost as f64;
    }
}

/// Whether the pages and player bar move on their own while a song plays, beyond its
/// progress line and time: a drifting or music-swelling background, or the bar's
/// spinning record or thumbnail. Without, browsing needs far fewer frames.
pub fn browse_moves(app: &App) -> bool {
    use crate::preset::BgMode;
    let look = app.look();
    if look.chrome.disc_secs.is_some() || look.chrome.thumb_disc_secs.is_some() {
        return true;
    }
    if app.flat_bg
        || app.bg.is_none()
        || crate::backdrop::shows()
        || !matches!(page_mode(look), BgMode::Kawarp | BgMode::CoverFullbleed)
    {
        return false;
    }
    // As `background_clock` and `background` move it.
    let b = &look.background;
    let drifts = app.anim_bg
        && matches!(b.mode, BgMode::Kawarp | BgMode::CoverFullbleed)
        && b.speed > 0.0
        && app.bg_speed > 0.0;
    drifts || (app.reactive_bg && b.reactive > 0.0)
}

/// The background's flat colour, under its art and gradients.
pub fn base_color(app: &App) -> Color32 {
    // The listener's colour, else a theme file's background, else the theme's own.
    if app.flat_bg {
        app.flat_color.unwrap_or_else(|| app.look().solid())
    } else if theme::file_background().is_some() {
        theme::bg()
    } else {
        app.look().solid()
    }
}

/// The page's colour when it's a flat one (the listener's, or a theme file's): the top and
/// player bars then take it, instead of their own dark or white.
pub fn flat_bar_color(app: &App) -> Option<Color32> {
    (app.flat_bg || theme::file_background().is_some()).then(|| base_color(app))
}

/// The docked or floating player bar's fill at `alpha`; `flat`: the page's colour, if flat.
pub fn bar_fill(flat: Option<Color32>, look: &crate::preset::Preset, alpha: f32) -> Color32 {
    if let Some(c) = flat {
        return c;
    }
    match crate::preset::colour(&look.chrome.bar_color).filter(|_| !theme::light()) {
        Some(c) => theme::with_alpha(c, alpha),
        None => theme::panel(alpha),
    }
}

/// The pages' background brightness `dim`, darker still where art this bright would show
/// through too bright for white text (the shade drawn over it takes about a third off).
fn page_art_dim(dim: f32, brightness: f32) -> f32 {
    dim * crate::art::readable_dim(brightness * dim * (1.0 - 0.335))
}

pub fn background(app: &mut App, ui: &mut Ui, screen: Rect, now: f64) {
    use crate::preset::BgMode;
    background_clock(app, now);
    let look = app.look();
    let b = &look.background;
    let painter = ui.painter().clone();
    // One colour, even where Windows' material would otherwise show through.
    if app.flat_bg {
        painter.rect_filled(screen, 0.0, base_color(app));
        theme::set_behind(base_color(app));
        return;
    }
    let mode = page_mode(look);
    // Light pages are the art at full strength under a white wash, a pale tint of the cover.
    let light = theme::light();
    let base = if light {
        1.0
    } else {
        (look.app.page_dim.unwrap_or(b.page_dim) * app.bg_brightness).clamp(0.02, 1.0)
    };
    let dim_for = |brightness: f32| {
        if light || !app.dim_bright {
            base
        } else {
            page_art_dim(base, brightness)
        }
    };
    let dim = dim_for(app.art_brightness);
    // Windows' material shows through instead of the theme's colour, lightly tinted.
    if crate::backdrop::shows() {
        painter.rect_filled(
            screen,
            0.0,
            if light {
                Color32::from_white_alpha(40)
            } else {
                Color32::from_black_alpha(40)
            },
        );
        // Windows' dark material, over a bright desktop.
        theme::set_behind(Color32::from_gray(44));
        return;
    }
    let art = matches!(
        mode,
        BgMode::Kawarp | BgMode::CoverStatic | BgMode::CoverFullbleed
    );
    let bg = app.bg.as_ref().filter(|_| art);
    theme::set_behind(match (&bg, mode) {
        // Where the lists start, under little of the shade below.
        (Some(bg), _) => {
            Color32::from_gray((bg.light() * dim * (1.0 - PAGE_SHADE_TOP) * 255.0) as u8)
        }
        (None, BgMode::Solid) => base_color(app),
        _ => theme::over(
            theme::with_alpha(app.accent_color(), 0.18 * dim / 0.5),
            look.solid(),
        ),
    });
    // The art is drawn opaque over all of it (alpha 1): the colour would never show.
    if bg.is_none() {
        painter.rect_filled(screen, 0.0, base_color(app));
    }
    if let Some(bg) = bg {
        let blend = app.art_blend_at(now);
        let level = if app.reactive_bg && app.playing() {
            (app.audio.status.level() - b.beat_threshold).max(0.0) * b.reactive
        } else {
            0.0
        };
        let still = mode == BgMode::CoverStatic;
        let dim_prev = app.art_prev.dim(dim_for);
        bg.note_dims(dim_prev, dim);
        bg.paint(
            &painter,
            screen,
            Params {
                time: app.bg_time as f32,
                blend,
                intensity: if still { 0.0 } else { b.intensity * 0.9 },
                saturation: look.app.page_saturation.unwrap_or(b.saturation * 0.9),
                dim,
                // The cover fading out keeps its own dimming: it is the bright one, often.
                dim_prev,
                scale: look.app.page_scale.unwrap_or((b.scale - 0.08).max(1.0))
                    + if still { 0.0 } else { level.min(0.5) * 0.08 },
                contrast: look.app.page_contrast,
                dither: b.dither,
                rotate: 0.0,
                alpha: 1.0,
            },
        );
    } else if mode == BgMode::Solid {
        // Plain colour: nothing over it.
    } else {
        vgradient(
            &painter,
            screen,
            theme::with_alpha(app.accent_color(), 0.18 * dim / 0.5),
            look.solid(),
        );
    }
    if light {
        // A solid theme's light colour needs no wash.
        if mode != BgMode::Solid {
            // Background brightness thins or thickens it (212 at 100%).
            let wash = 1.0 - (1.0 - 212.0 / 255.0) / app.bg_brightness;
            painter.rect_filled(
                screen,
                0.0,
                Color32::from_white_alpha((wash * 255.0).round() as u8),
            );
        }
    } else if mode != BgMode::Solid {
        // Keep text readable: darken toward the bottom and under the sidebar.
        vgradient(
            &painter,
            screen,
            theme::shade(PAGE_SHADE_TOP),
            theme::shade(0.55),
        );
    }
    // A theme's own gradients over the pages.
    // A wash meant for dark pages would only dirty light ones.
    if let Some([a, px]) = look.app.page_wash.filter(|_| !light) {
        let c = crate::preset::paint(&look.app.page_wash_color, app.accent_color());
        vgradient(
            &painter,
            Rect::from_min_size(screen.min, vec2(screen.width(), px)),
            theme::with_alpha(c, a),
            Color32::TRANSPARENT,
        );
    }
}

/// A theme's soft light: an ellipse of colour fading out. Six triangles' worth of rings,
/// so it costs next to nothing to draw.
/// `drift` is how far it has floated from its place, in fractions of `area`.
pub fn overlay_light(
    painter: &egui::Painter,
    area: Rect,
    o: &crate::preset::Overlay,
    drift: [f32; 2],
    accent: Color32,
) {
    const STEPS: usize = 40;
    const RINGS: [(f32, f32); 4] = [(0.0, 1.0), (0.4, 0.55), (0.72, 0.18), (1.0, 0.0)];
    let color = theme::with_alpha(crate::preset::paint(&o.color, accent), o.alpha);
    let c = area.min
        + vec2(
            area.width() * (o.x + drift[0]),
            area.height() * (o.y + drift[1]),
        );
    let (rx, ry) = (area.width() * o.rx, area.height() * o.ry);
    let mut m = egui::Mesh::default();
    for &(t, a) in &RINGS {
        for i in 0..STEPS {
            let (sin, cos) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(c + vec2(cos * rx, sin * ry) * t, color.gamma_multiply(a));
        }
    }
    let at = |ring: usize, i: usize| (ring * STEPS + i % STEPS) as u32;
    for ring in 0..RINGS.len() - 1 {
        for i in 0..STEPS {
            m.add_triangle(at(ring, i), at(ring, i + 1), at(ring + 1, i));
            m.add_triangle(at(ring, i + 1), at(ring + 1, i + 1), at(ring + 1, i));
        }
    }
    painter.add(m);
}

// ------------------------------------------------------------------ sidebar

#[cfg(target_os = "macos")]
pub(super) fn macos_sidebar_button(app: &mut App, ui: &Ui, r: Rect) {
    // Keep keyboard focus when the button moves between the sidebar and the toolbar.
    let resp = ui.interact(r, egui::Id::unique("macos-sidebar-toggle"), Sense::click());
    sidebar_button(app, ui, r, resp);
}

fn sidebar_button(app: &mut App, ui: &Ui, r: Rect, resp: egui::Response) {
    let rail = is_rail(app);
    let label = if rail {
        crate::tr!("nav-expand-sidebar")
    } else {
        crate::tr!("settings-collapse-sidebar")
    };
    let resp = named(resp, label)
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let color = theme::lerp_color(theme::text_dim(), theme::text(), h);
    if cfg!(target_os = "macos") {
        let p = ui.painter();
        let c = r.center();
        let radius = r.height() / 2.0;
        let fill = if resp.is_pointer_button_down_on() {
            0.20
        } else if rail {
            0.10 * h
        } else {
            0.08 + 0.07 * h
        };
        p.circle_filled(c, radius, theme::glass(fill));
        if !rail {
            p.circle_stroke(c, radius, egui::Stroke::new(1.0, theme::glass(0.12)));
        }
        let glyph = Rect::from_center_size(c, vec2(16.0, 13.0));
        let stroke = egui::Stroke::new(1.4, color);
        p.rect_stroke(glyph, 3.0, stroke, egui::StrokeKind::Inside);
        let divider = glyph.left() + 5.7;
        p.line_segment(
            [
                pos2(divider, glyph.top() + 1.0),
                pos2(divider, glyph.bottom() - 1.0),
            ],
            stroke,
        );
        for dy in [-2.5, 0.0, 2.5] {
            p.circle_filled(pos2(glyph.left() + 3.2, c.y + dy), 0.65, color);
        }
        widgets::focus_ring(ui, &resp, r, radius);
    } else {
        ui.painter()
            .circle_filled(r.center(), 18.0, theme::glass(0.08 * h));
        for dy in [-5.5, 0.0, 5.5] {
            let y = r.center().y + dy;
            ui.painter().line_segment(
                [pos2(r.center().x - 8.0, y), pos2(r.center().x + 8.0, y)],
                egui::Stroke::new(1.8, color),
            );
        }
    }
    if resp.clicked() {
        app.sidebar_collapsed = !app.sidebar_collapsed;
    }
}

/// How the theme draws nav items.
#[derive(Clone, Copy)]
struct NavLook {
    style: crate::preset::NavStyle,
    radius: f32,
    accent: Color32,
    hover: f32,
    selected: f32,
    outline: f32,
    selected_fill: Option<Color32>,
    bar_px: f32,
}

impl NavLook {
    fn of(app: &App) -> Self {
        let i = &app.look().app.nav_item;
        Self {
            style: app.look().app.nav,
            radius: i
                .radius
                .unwrap_or((app.look().chrome.radius * 0.6).clamp(4.0, 16.0)),
            accent: app.accent_color(),
            hover: i.hover,
            selected: if theme::light() && !i.selected_fill.is_empty() {
                0.12
            } else {
                i.selected
            },
            outline: app.look().app.controls.ghost_outline,
            selected_fill: crate::preset::colour(&i.selected_fill).filter(|_| !theme::light()),
            bar_px: i.bar_px,
        }
    }
}

/// A nav item's background in the theme's nav style; returns its icon colour.
/// `h` and `s` are the hover and selected animations (0..1).
fn nav_bg(ui: &Ui, look: NavLook, rect: Rect, h: f32, s: f32) -> Color32 {
    use crate::preset::NavStyle;
    let (nav_r, accent) = (look.radius, look.accent);
    let icon_fg = theme::lerp_color(theme::text_dim(), theme::text(), (h + s).min(1.0));
    if look.outline > 0.0 && h + s > 0.0 {
        ui.painter().rect_stroke(
            rect,
            nav_r,
            egui::Stroke::new(1.0, theme::glass(look.outline * (h + s).min(1.0))),
            egui::StrokeKind::Inside,
        );
    }
    match look.style {
        NavStyle::Text => {
            ui.painter()
                .rect_filled(rect, nav_r, theme::glass(look.hover * h));
            theme::lerp_color(icon_fg, accent, s)
        }
        NavStyle::Inverse => {
            ui.painter()
                .rect_filled(rect, nav_r, theme::glass(look.hover * h));
            ui.painter()
                .rect_filled(rect, nav_r, theme::with_alpha(theme::text(), s));
            theme::lerp_color(icon_fg, theme::on_text(), s)
        }
        NavStyle::Pill => {
            match look.selected_fill {
                Some(c) => {
                    ui.painter()
                        .rect_filled(rect, nav_r, theme::glass(look.hover * h));
                    ui.painter()
                        .rect_filled(rect, nav_r, theme::with_alpha(c, look.selected * s));
                }
                None => {
                    ui.painter().rect_filled(
                        rect,
                        nav_r,
                        theme::glass(look.hover * h + look.selected * s),
                    );
                }
            }
            icon_fg
        }
        NavStyle::Accent => {
            ui.painter()
                .rect_filled(rect, nav_r, theme::glass(look.hover * h));
            ui.painter()
                .rect_filled(rect, nav_r, theme::with_alpha(accent, 0.22 * s));
            theme::lerp_color(icon_fg, accent, s)
        }
        NavStyle::Bar => {
            ui.painter()
                .rect_filled(rect, nav_r, theme::glass(look.hover * h));
            if let Some(c) = look.selected_fill {
                ui.painter()
                    .rect_filled(rect, nav_r, theme::with_alpha(c, look.selected * s));
            }
            let bar = Rect::from_center_size(
                pos2(rect.left() + 2.0, rect.center().y),
                vec2(3.0, look.bar_px * s),
            );
            ui.painter().rect_filled(bar, 2.0, accent);
            icon_fg
        }
    }
}

/// A pinned playlist's pin leans over, like one stuck in a board.
const PIN_TILT: f32 = 45.0;

/// Where a sidebar playlist's cover play button answers: a square in the cover's middle,
/// clear of its rim, so a click on the rest of the cover still opens the playlist (#633).
fn cover_play_rect(cover: Rect) -> Rect {
    let side = (cover.width().min(cover.height()) - 10.0).clamp(0.0, 26.0);
    Rect::from_center_size(cover.center(), Vec2::splat(side))
}

/// The gaps around the sidebar's divider in a window too low for the usual ones.
const LOW_GAP: f32 = 8.0;

/// What fits of the signed-out sidebar's prompt.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SignInRoom {
    /// The gaps tighten and the divider above Settings goes, for the prompt to fit.
    low: bool,
    note: bool,
    button: bool,
}

/// How the prompt fits in `room`, from under the sidebar's rows to above Settings and its
/// divider (`divider_h`): its note (`note_h`, the gap after it included) and its button. The
/// button comes first: it's what the prompt is for. `t`: how far the sidebar is folded to its rail.
fn sign_in_room(room: f32, note_h: f32, button_h: f32, t: f32, divider_h: f32) -> SignInRoom {
    // The rail has no note.
    let note_h = if t < 0.5 { note_h } else { 0.0 };
    let usual = room - 1.0 - 14.0 - (14.0 - 4.0 * t);
    if usual >= note_h + button_h {
        return SignInRoom {
            low: false,
            note: true,
            button: true,
        };
    }
    let tight = room - 1.0 - 2.0 * LOW_GAP + divider_h;
    SignInRoom {
        low: true,
        note: tight >= note_h + button_h,
        button: tight >= button_h,
    }
}

/// The expanded sidebar's width where the theme sets none and it was never dragged (points).
pub const SIDEBAR_W: f32 = 236.0;

/// How much the shade over a dark page's art takes at its top, where it's least.
const PAGE_SHADE_TOP: f32 = 0.12;

/// The least the player bar's title gets before the bar's buttons make way for it.
const MIN_TITLE_W: f32 = 80.0;
/// The least it gets beside the thumbs-down, which makes way first.
const DISLIKE_TITLE_W: f32 = 160.0;
/// The least of an album name the player bar's byline shows after the artists.
const ALBUM_MIN_W: f32 = 48.0;

/// The least and most the sidebar widens to, the same bounds a theme's own width keeps.
const SIDEBAR_RANGE: (f32, f32) = (200.0, 300.0);

/// Where the width dragged to waits for the next launch: one line in the data folder, as
/// `backdrop` and `renderer` keep theirs, because a theme's width only says where it starts.
const SIDEBAR_W_FILE: &str = "sidebar_width";

/// The width the edge was dragged to, in bits (`0`: never), so the panel and everything
/// drawn from its width see the drag in the same frame.
static DRAGGED_W: AtomicU32 = AtomicU32::new(0);

/// Whether the saved width was looked for yet: the file is read once, not every frame.
static WIDTH_READ: AtomicBool = AtomicBool::new(false);

/// A saved width, within [`SIDEBAR_RANGE`]; a missing or unreadable file leaves the theme's.
fn parse_sidebar_w(saved: &str) -> Option<f32> {
    saved
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1))
}

/// The width last dragged to, if ever; read from the data folder on the first frame.
fn dragged_w(app: &App) -> Option<f32> {
    if !WIDTH_READ.swap(true, Ordering::Relaxed) {
        let saved = std::fs::read_to_string(app.backend.data_dir().join(SIDEBAR_W_FILE)).ok();
        if let Some(w) = saved.as_deref().and_then(parse_sidebar_w) {
            DRAGGED_W.store(w.to_bits(), Ordering::Relaxed);
        }
    }
    match DRAGGED_W.load(Ordering::Relaxed) {
        0 => None,
        bits => Some(f32::from_bits(bits)),
    }
}

/// The expanded sidebar's width: as dragged, else the theme's, always in range.
pub fn sidebar_w(app: &App, ctx: &egui::Context) -> f32 {
    // A dragged width leaves the page its room in this window, beside Up next's least
    // width while that's docked (the same room a dragged Up next leaves it).
    let window = ctx.content_rect().width();
    // As far as it's slid out, so the sidebar gives back its room as Up next goes.
    let q = theme::anim_bool(ctx, "queue-drawer", app.queue_open && !app.np_open, 0.25).min(1.0);
    let queue = if window >= 1000.0 { QUEUE_W.0 * q } else { 0.0 };
    let theme = app.look().app.nav_item.width.unwrap_or(SIDEBAR_W);
    fitted_sidebar_w(dragged_w(app), theme, window - QUEUE_PAGE_MIN - queue)
}

/// The width `dragged` to, no wider than `max`, though never narrower for it than the
/// theme's; else the `theme`'s.
fn fitted_sidebar_w(dragged: Option<f32>, theme: f32, max: f32) -> f32 {
    dragged
        .map_or(theme, |w| w.min(max).max(w.min(theme)))
        .clamp(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1)
}

/// The width while the edge is held; the panel reads it in the frame it's drawn.
fn set_sidebar_w(w: f32) {
    DRAGGED_W.store(
        w.clamp(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1).to_bits(),
        Ordering::Relaxed,
    );
    WIDTH_READ.store(true, Ordering::Relaxed);
}

/// Keeps the width for the next launch: once the edge is let go, not every frame of a drag.
fn save_sidebar_w(app: &App) {
    let bits = DRAGGED_W.load(Ordering::Relaxed);
    if bits == 0 {
        return;
    }
    let file = app.backend.data_dir().join(SIDEBAR_W_FILE);
    if let Err(e) = std::fs::write(&file, format!("{:.0}", f32::from_bits(bits))) {
        log::warn!(
            "sidebar: couldn't save its width to {}: {e}",
            file.display()
        );
    }
}

/// Back to the theme's width, now and next launch.
fn forget_sidebar_w(app: &App) {
    DRAGGED_W.store(0, Ordering::Relaxed);
    WIDTH_READ.store(true, Ordering::Relaxed);
    let _ = std::fs::remove_file(app.backend.data_dir().join(SIDEBAR_W_FILE));
}

/// The rail's width in this theme.
pub fn rail_w(app: &App) -> f32 {
    app.look()
        .app
        .nav_item
        .rail_px
        .max(60.0)
        .max(super::titlebar::rail_min())
}

/// Whether the sidebar shows as a rail: the listener's choice, turned around in a theme
/// that starts as one, so the same button opens and closes it either way.
pub fn is_rail(app: &App) -> bool {
    app.sidebar_collapsed != app.look().app.nav_item.rail
}

/// How collapsed the sidebar is, 0 (full) to 1 (icon rail), eased over the toggle.
pub fn sidebar_collapse(app: &App, ctx: &egui::Context) -> f32 {
    let t = ctx.animate_bool_with_time(
        egui::Id::unique("sidebar-collapse"),
        is_rail(app),
        0.28 * theme::speed(),
    );
    // Ease in-out: starts and lands gently in both directions.
    t * t * (3.0 - 2.0 * t)
}

/// Whether the top bar starts with the theme's name for the app. Only beside the rail: the
/// open sidebar has the name at its top already, right next to it (#414). And not in a
/// narrow row, which needs the room for the search box and the account button.
fn logo_in_bar(tb: &crate::preset::TopBarLook, rail: bool, row_w: f32) -> bool {
    tb.logo_in_bar && !tb.logo_text.is_empty() && rail && row_w >= 620.0
}

/// The theme's name for the app, its last word perhaps in a second colour.
fn logo_name(ui: &mut Ui, logo: &crate::preset::TopBarLook, accent: Color32) -> Rect {
    let c = if logo.logo_color.is_empty() {
        theme::text()
    } else {
        crate::preset::paint(&logo.logo_color, accent)
    };
    ui.spacing_mut().item_spacing.x = 0.0;
    match logo
        .logo_text
        .rsplit_once(' ')
        .filter(|_| !logo.logo_color2.is_empty())
    {
        Some((first, last)) => {
            let r1 = ui
                .label(
                    egui::RichText::new(format!("{first} "))
                        .font(theme::bold(17.0))
                        .color(c),
                )
                .rect;
            // The second colour is for dark pages.
            let last_color = if theme::light() {
                theme::text()
            } else {
                crate::preset::paint(&logo.logo_color2, accent)
            };
            let r2 = ui
                .label(
                    egui::RichText::new(last)
                        .font(theme::bold(17.0))
                        .color(last_color),
                )
                .rect;
            r1.union(r2)
        }
        None => {
            ui.label(
                egui::RichText::new(&logo.logo_text)
                    .font(theme::bold(17.0))
                    .color(c),
            )
            .rect
        }
    }
}

/// One layout for both states, so collapsing animates: the panel narrows while icons
/// and covers keep their column (24 pt from the left) and the labels fade and clip.
pub fn sidebar(app: &mut App, ui: &mut Ui) {
    const ICON_X: f32 = 24.0;
    let t = sidebar_collapse(app, ui.ctx());
    let collapsed = is_rail(app);
    let rail_w = rail_w(app);
    let item = app.look().app.nav_item.clone();
    let idle = app.look().app.controls.idle_alpha.clamp(0.5, 1.0);
    let accent = app.accent_color();
    // Labels fade out over the first two thirds of collapsing (and back in late).
    let a = ((1.0 - t) * 1.5 - 0.5).clamp(0.0, 1.0);
    // Content width when expanded: text keeps its truncation while the panel narrows.
    let full_w = ui.available_width() + (sidebar_w(app, ui.ctx()) - rail_w) * t;
    // The icons sit `ICON_X` in, which centres them on the theme's rail; a rail made wider
    // (to clear macOS's window buttons) moves them over by half what it added, as it
    // collapses. Only that: elsewhere, and in a theme's own wide rail, they stay put.
    let shift = (rail_w - item.rail_px.max(60.0)).max(0.0) / 2.0 * t;
    let icon_x = ICON_X + shift;

    // Brand row. Laid out on its own, with only its height taken here: on the rail
    // it's wider than the rail, and would widen every row under it past what's seen, their
    // highlights cut off at the rail's edge.
    let row_w = ui.available_width();
    let head_rect = Rect::from_min_size(ui.cursor().min, vec2(row_w, ui.spacing().interact_size.y));
    let mut head = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(head_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    {
        let ui = &mut head;
        ui.spacing_mut().item_spacing.x = 0.0;
        if cfg!(target_os = "macos") {
            ui.add_space(icon_x - 16.0);
        } else {
            ui.add_space(4.0 + shift);
            let (r, resp) = ui.allocate_exact_size(vec2(40.0, 32.0), Sense::click());
            sidebar_button(app, ui, r, resp);
            ui.add_space(8.0);
            ui.multiply_opacity(a);
        }
        let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        // Aeri's own mark, whichever app icon is picked; on whole pixels, so it stays sharp.
        let ppp = ui.ctx().pixels_per_point();
        let mark = Rect::from_min_size(r.min.round_to_pixels(ppp), r.size().round_to_pixels(ppp));
        super::pages::icon_at(ui, crate::appicon::get(crate::appicon::CLASSIC), mark);
        if cfg!(target_os = "macos") {
            ui.multiply_opacity(a);
        }
        ui.add_space(8.0);
        let logo = app.look().app.top_bar.clone();
        let text_r = if logo.logo_text.is_empty() {
            ui.label(
                egui::RichText::new("Aeri")
                    .font(theme::bold(22.0))
                    .color(theme::text()),
            )
            .rect
        } else {
            logo_name(ui, &logo, app.accent_color())
        };
        let clickable = !collapsed || cfg!(target_os = "macos");
        let target = if collapsed { r } else { r.union(text_r) };
        let resp = ui.interact(
            target,
            ui.scope_id().with("logo-home"),
            if clickable {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let resp = named(resp, crate::tr!("settings-home"));
        let resp = if clickable {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        };
        if resp.clicked() {
            app.actions.push(Action::Go(Page::Home));
        }
    }
    ui.allocate_space(vec2(row_w, head.min_rect().height()));
    ui.add_space(22.0);

    let mut go_to: Option<Page> = None;
    let look = NavLook::of(app);
    let nav_h = if item.rail_labels {
        lerp(
            item.height..=item.rail_height.unwrap_or(item.height.max(62.0)),
            t,
        )
    } else {
        lerp(item.height..=item.rail_height.unwrap_or(item.height), t)
    };
    let p = app.page.clone();
    let logged_in = app.logged_in;
    let settings_open = app.settings_open;
    let nav = |ui: &mut Ui,
               glyph: char,
               label: &str,
               page: Page,
               selected: bool,
               go_to: &mut Option<Page>| {
        // Settings open over the page, the page's row isn't the one you're on.
        let selected = selected && (page == Page::Settings || !settings_open);
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), nav_h), Sense::click());
        let mut resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
        // A label too long for a narrowed sidebar ends in "…", in full on hover while it's
        // open all the way.
        let x0 = rect.left();
        let room = rect.right() - item.side_margin - 8.0 - (x0 + 48.0 + item.slide);
        let font = if selected {
            theme::semibold(15.0)
        } else {
            theme::regular(15.0)
        };
        // Cut at its logical end in a right-to-left language too.
        let text = widgets::galley_based(
            ui,
            label,
            font,
            Color32::PLACEHOLDER,
            room,
            widgets::ui_base(),
        );
        // On the rail with labels: a small one-line label under the icon, ending in "…"
        // when it doesn't fit, in full on hover.
        let under = (item.rail_labels && t > 0.5).then(|| {
            widgets::galley_based(
                ui,
                label,
                theme::regular(10.5),
                Color32::PLACEHOLDER,
                rect.width() - 2.0 * item.side_margin - 4.0,
                widgets::ui_base(),
            )
        });
        let under_cut = under.as_ref().is_some_and(|g| widgets::is_elided(g, label));
        let full = ((collapsed && !item.rail_labels)
            || under_cut
            || (t < 0.01 && widgets::is_elided(&text, label)))
        .then_some(label);
        // Clicking the page you're on reloads it; say so where that loads anything. (Home
        // stays as it is: only the refresh button reloads it.)
        let refresh = (page == p
            && (matches!(page, Page::Explore) || (logged_in && matches!(page, Page::Library(_)))))
        .then(|| crate::tr!("nav-refresh-shortcut"));
        let tip = match (full, refresh) {
            (Some(l), Some(r)) => Some(format!("{l}\n{r}")),
            (Some(s), None) | (None, Some(s)) => Some(s.to_owned()),
            (None, None) => None,
        };
        if let Some(tip) = tip {
            resp = if collapsed {
                widgets::side_tip(resp, &tip)
            } else {
                resp.on_hover_text(tip)
            };
        }
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.2);
        // The icon and label go by the row, not by its highlight, which a theme's
        // `side_margin` insets: so the icons line up with the menu button and the covers
        // (on the rail too, centred in their highlight there) (#440).
        let rect = rect.shrink2(vec2(item.side_margin, 0.0));
        let fill_rect = if item.hover_zoom != 1.0 {
            Rect::from_center_size(
                rect.center(),
                rect.size() * (1.0 + (item.hover_zoom - 1.0) * h),
            )
        } else {
            rect
        };
        let icon_fg = nav_bg(ui, look, fill_rect, h, s);
        if item.press > 0.0 && resp.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(rect, look.radius, theme::glass(item.press));
        }
        widgets::focus_ring(ui, &resp, rect, look.radius);
        let icon_fg = theme::with_alpha(icon_fg, lerp(idle..=1.0, (h + s).min(1.0)));
        let slid = item.slide * h;
        let icon_y = if under.is_some() {
            rect.center().y - 9.0
        } else {
            rect.center().y
        };
        icon_at(
            ui,
            pos2(
                if under.is_some() {
                    rect.center().x
                } else {
                    x0 + icon_x + slid
                },
                icon_y,
            ),
            glyph,
            19.0,
            icon_fg,
        );
        if let Some(g) = under {
            ui.painter().galley(
                pos2(rect.center().x, rect.center().y + 14.0) - g.size() / 2.0,
                g,
                icon_fg,
            );
        }
        if a > 0.0 {
            let fg = theme::lerp_color(theme::text_dim(), theme::text(), (h + s).min(1.0));
            let fg = match look.style {
                crate::preset::NavStyle::Text => theme::lerp_color(fg, look.accent, s),
                crate::preset::NavStyle::Inverse => theme::lerp_color(fg, theme::on_text(), s),
                _ => fg,
            };
            let at = pos2(x0 + 48.0 + slid, rect.center().y - text.size().y / 2.0);
            ui.painter().galley(
                at,
                text,
                theme::with_alpha(fg, a * lerp(idle..=1.0, (h + s).min(1.0))),
            );
        }
        if resp.clicked() {
            *go_to = Some(page);
        }
    };
    nav(
        ui,
        icon::HOUSE,
        crate::tr!("settings-home"),
        Page::Home,
        matches!(p, Page::Home | Page::ListenAgain(_)),
        &mut go_to,
    );
    nav(
        ui,
        icon::COMPASS,
        crate::tr!("nav-explore"),
        Page::Explore,
        matches!(p, Page::Explore | Page::NewReleases | Page::Mood(_)),
        &mut go_to,
    );
    nav(
        ui,
        icon::LIBRARY,
        crate::tr!("nav-library"),
        Page::Library(LibTab::Playlists),
        matches!(p, Page::Library(_)),
        &mut go_to,
    );
    let jam_label = match app.jam.member_count() {
        n if app.jam.active() && n > 0 => crate::tr!("jam-listening-count", count = n),
        _ => crate::tr!("nav-listen-together").to_owned(),
    };
    nav(
        ui,
        icon::USERS,
        &jam_label,
        Page::Jam,
        p == Page::Jam,
        &mut go_to,
    );
    nav(
        ui,
        icon::CHART,
        crate::tr!("nav-recap"),
        Page::Recap,
        p == Page::Recap,
        &mut go_to,
    );

    let transferring = super::transfer::sidebar_visible(app, ui.input(|i| i.time));
    // A downloaded update (Restart), or for a packaged copy a new one that's out (its notes).
    let (ready, available) = match app.updater.as_ref().map(|u| u.state()) {
        Some(crate::update::State::Ready { version, .. }) => (Some(version), false),
        Some(crate::update::State::Available { version, .. }) => (Some(version), true),
        _ => (None, false),
    };
    let ready = ready.filter(|v| app.update_dismissed.as_deref() != Some(v.as_str()));
    // Settings' row, however tall the theme makes it, the transfer card and the update's:
    // the list ends above them rather than run under them.
    // Each card is 6 pt and the gap egui leaves below its row, then the card: the transfer's
    // 58 pt, the update's 52.
    let card_h = |h: f32| 6.0 + ui.spacing().item_spacing.y + h;
    let divider_h = if item.hide_divider {
        0.0
    } else {
        1.0 + 16.0 + ui.spacing().item_spacing.y
    };
    let bottom_h = nav_h
        + 8.0
        + divider_h
        + if transferring { card_h(58.0) } else { 0.0 }
        + if ready.is_some() { card_h(52.0) } else { 0.0 };
    // The Library page asks to sign in itself (all but what's on this computer, which needs no account): two
    // prompts side by side would be one too many.
    let asks = !app.logged_in && !matches!(&p, Page::Library(tab) if !tab.on_this_computer());
    let ask = asks.then(|| {
        let note_h = widgets::galley_wrapped(
            ui,
            crate::tr!("nav-sign-in-playlists"),
            egui::TextStyle::Body.resolve(ui.style()),
            theme::text_dim(),
            ui.available_width(),
            usize::MAX,
        )
        .size()
        .y;
        sign_in_room(
            ui.available_height() - bottom_h - ui.spacing().item_spacing.y,
            note_h + ui.spacing().item_spacing.y + 8.0,
            if t < 0.5 { 38.0 } else { nav_h },
            t,
            divider_h,
        )
    });
    let low = ask.is_some_and(|a| a.low);
    let (above, below) = if low {
        (LOW_GAP, LOW_GAP)
    } else {
        (14.0, 14.0 - 4.0 * t)
    };
    let bottom_h = if low { bottom_h - divider_h } else { bottom_h };

    ui.add_space(above);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    // With nothing under it, the one above Settings is enough.
    if !item.hide_divider && (app.logged_in || asks) {
        ui.painter().rect_filled(line, 0.0, theme::glass(0.08));
    }
    ui.add_space(below);
    let list_h = (ui.available_height() - bottom_h).max(0.0);
    let bars = if t > 0.0 {
        egui::scroll_area::ScrollBarVisibility::AlwaysHidden
    } else {
        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
    };
    ui.allocate_ui(vec2(ui.available_width(), list_h), |ui| {
        if !app.logged_in {
            // In a low window the note goes, then the button too rather than run under Settings.
            let Some(ask) = ask.filter(|a| a.button) else { return };
            // No taller than the room left (a scroll area is 64 pt at least, unless told otherwise).
            // The note and the rail's icon scroll apart: the note's offset would clip the icon.
            egui::ScrollArea::vertical().id_salt(("sidebar-sign-in", t < 0.5)).auto_shrink(false).min_scrolled_height(0.0).scroll_bar_visibility(bars).show(ui, |ui| {
                // Too wide to squeeze: cross-fade the message and the rail's icon.
                if t < 0.5 {
                    ui.multiply_opacity(1.0 - 2.0 * t);
                    if ask.note {
                        widgets::note(ui, crate::tr!("nav-sign-in-playlists"), egui::TextStyle::Body.resolve(ui.style()), theme::text_dim());
                        ui.add_space(8.0);
                    }
                    if widgets::pill(ui, crate::tr!("nav-sign-in"), Some(icon::CIRCLE_USER), false).clicked() {
                        app.start_sign_in(ui.ctx());
                    }
                } else {
                    ui.multiply_opacity(2.0 * t - 1.0);
                    nav(ui, icon::CIRCLE_USER, crate::tr!("nav-sign-in"), Page::Settings, false, &mut go_to);
                    if go_to.is_some() {
                        app.settings_tab = super::pages::SettingsTab::Account;
                        app.settings_page = true;
                    }
                }
            });
            return;
        }
        // No room for the heading either: nothing, rather than a heading under Settings.
        if list_h < 20.0 * (1.0 - t) + ui.spacing().item_spacing.y {
            return;
        }
        // The heading folds away with the labels.
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0 * (1.0 - t)), Sense::hover());
        if a > 0.0 {
            let label = match item.playlists_label.as_str() {
                "" | "PLAYLISTS" => crate::i18n::upper(crate::tr!("nav-playlists")),
                "Playlists" => crate::tr!("nav-playlists").to_owned(),
                custom => custom.to_owned(),
            };
            ui.painter().text(head.left_top(), Align2::LEFT_TOP, label, theme::semibold(11.5), theme::with_alpha(theme::text_faint(), a));
            if item.playlists_plus && !collapsed {
                let plus = Rect::from_center_size(pos2(head.right() - 10.0, head.top() + 7.0), Vec2::splat(22.0));
                let resp = named(ui.interact(plus, ui.scope_id().with("new-playlist"), Sense::click()), crate::tr!("ui-new-playlist")).on_hover_text(crate::tr!("ui-new-playlist")).on_hover_cursor(egui::CursorIcon::PointingHand);
                let color = if resp.hovered() { theme::text() } else { theme::text_faint() };
                let stroke = egui::Stroke::new(1.6, theme::with_alpha(color, a));
                ui.painter().line_segment([plus.center() - vec2(6.0, 0.0), plus.center() + vec2(6.0, 0.0)], stroke);
                ui.painter().line_segment([plus.center() - vec2(0.0, 6.0), plus.center() + vec2(0.0, 6.0)], stroke);
                if resp.clicked() {
                    app.actions.push(Action::NewPlaylist(Vec::new()));
                }
            }
        }
        // No taller than the room left, however low the window.
        egui::ScrollArea::vertical().id_salt("sidebar-pl").auto_shrink(false).min_scrolled_height(0.0).scroll_bar_visibility(bars).show(ui, |ui| {
            // Last launch's list until the library arrives.
            let Some(playlists) = app.library.as_ref().map(|l| &l.playlists).or(app.sidebar_cache.as_ref()) else {
                // The spinner animates every frame: give up on a request that never answered.
                if app.library_requested.elapsed() < std::time::Duration::from_secs(20) {
                    ui.horizontal(|ui| {
                        ui.add_space(icon_x - 8.0);
                        widgets::loader(ui);
                    });
                } else if t < 0.5 {
                    ui.multiply_opacity(1.0 - 2.0 * t);
                    ui.label(egui::RichText::new(crate::tr!("nav-playlists-failed")).color(theme::text_dim()));
                    ui.add_space(8.0);
                    if widgets::pill(ui, crate::tr!("ui-try-again"), None, false).clicked() {
                        app.request_library();
                    }
                }
                return;
            };
            // A song dragged out of a list goes into the playlist it's let go on: your own
            // playlists (the ones "Add to playlist" offers) and Liked Music.
            row_drag::scroll_targets(ui, &app.row_drag);
            let mut dropped = None;
            let shown = (0..playlists.len()).filter(|&i| !matches!(&playlists[i].target, Target::Playlist(id) if app.hidden.contains(id)));
            for i in super::collections::pinned_first(&app.pinned, playlists, shown) {
                let c = &playlists[i];
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let takes = matches!(&c.target, Target::Playlist(id) if id.starts_with("PL") || id == "LM");
                let over = if takes { row_drag::target(ui, &mut app.row_drag, rect) } else { None };
                if let (Some(row_drag::Over::Dropped(t)), Target::Playlist(id)) = (&over, &c.target) {
                    dropped = Some((id.clone(), t.clone()));
                }
                let mut resp = named(resp, &c.title).on_hover_cursor(egui::CursorIcon::PointingHand);
                if collapsed {
                    resp = widgets::side_tip(resp, &c.title);
                }
                let selected = !app.settings_open && matches!(&c.target, Target::Playlist(id) if app.page == Page::Playlist(id.clone()));
                let active = widgets::active_state(ui, &c.target);
                let pinned = matches!(&c.target, Target::Playlist(id) if app.pinned.contains(id));
                // Under the nav's icons, which centre on their row on a labelled rail.
                let img_x = if item.rail_labels && t > 0.5 { rect.shrink2(vec2(item.side_margin, 0.0)).center().x } else { rect.left() + icon_x };
                let img = Rect::from_center_size(pos2(img_x, rect.center().y), Vec2::splat(36.0));
                // A click on the cover's middle plays the playlist without opening it (#633),
                // as a card's cover does; the row itself still opens it everywhere else.
                let play = (a > 0.0).then(|| cover_play_rect(img)).map(|at| {
                    let name = format!("{} {}", crate::tr!("ui-play"), c.title);
                    let resp = named(ui.interact(at, ui.scope_id().with(("sidebar-play", i)), Sense::click()), &name);
                    widgets::context_popup(&resp).show(|ui| widgets::card_menu_contents(ui, c, false, Some(widgets::Side { pinned, hidden: false }), &mut app.actions));
                    resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand)
                });
                let play_hovered = play.as_ref().is_some_and(|r| r.hovered());
                let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || play_hovered, 0.15);
                let play_on = if play.is_some() { theme::anim_bool(ui.ctx(), resp.id.with("play"), resp.hovered() || play_hovered, 0.12) } else { 0.0 };
                let base_fill = if selected { 0.08 } else if active.is_some() { 0.06 } else { 0.0 };
                ui.painter().rect_filled(rect, theme::corner(8.0), theme::glass(0.05 * h + base_fill));
                if active.is_some() {
                    let bar = Rect::from_min_max(pos2(rect.left() + 1.0, rect.top() + 11.0), pos2(rect.left() + 4.0, rect.bottom() - 11.0));
                    ui.painter().rect_filled(bar, 1.5, accent);
                }
                if matches!(over, Some(row_drag::Over::Held)) {
                    ui.painter().rect_filled(rect, theme::corner(8.0), theme::with_alpha(accent, 0.18));
                    ui.painter().rect_stroke(rect, theme::corner(8.0), egui::Stroke::new(1.5, accent), egui::StrokeKind::Inside);
                }
                // Right-click: the menu a playlist's card has.
                widgets::context_popup(&resp).show(|ui| widgets::card_menu_contents(ui, c, false, Some(widgets::Side { pinned, hidden: false }), &mut app.actions));
                match &c.target {
                    Target::Album(id) | Target::Playlist(id) => widgets::paint_list_cover(ui, img, &c.thumbs, id, theme::thumb_radius(), 1.0),
                    _ => paint_cover(ui, img, &c.thumbs, theme::thumb_radius(), 1.0),
                }
                // Active playlist scrim + equalizer bars so it stays visible even when the accent
                // matches the text color (e.g. Dynamic Background) or when the sidebar is collapsed.
                let scrim = (if active.is_some() { 0.55_f32 } else { 0.0 }).max(0.45 * play_on);
                if scrim > 0.0 {
                    ui.painter().rect_filled(img, theme::thumb_radius(), theme::shade(scrim));
                }
                if let Target::Album(id) | Target::Playlist(id) = &c.target {
                    widgets::download_veil(ui, img, theme::thumb_radius(), id);
                }
                // Pinned: a badge on the cover's corner, on the rail too.
                if pinned {
                    let at = img.right_bottom() - vec2(1.0, 1.0);
                    ui.painter().circle_filled(at, 8.0, theme::shade(0.8));
                    widgets::icon_turned(ui, at, icon::PIN, 10.0, Color32::WHITE, PIN_TILT);
                }
                // Moving only while something else has the window at the higher frame rate: the
                // sidebar is nearly always on screen, and would hold it there.
                if active.is_some() && play_on < 1.0 {
                    let eq_col = theme::with_alpha(Color32::WHITE, 1.0 - play_on);
                    widgets::equalizer_along(ui, img.shrink(10.0), ui.input(|i| i.time), active == Some(true) && app.quick_frames, eq_col);
                }
                if play_on > 0.0 {
                    widgets::play_triangle(ui, img.center(), 7.0, theme::with_alpha(Color32::WHITE, play_on));
                }
                if a > 0.0 {
                    let w = full_w - 58.0;
                    // The one the queue was started from, while it plays from it: in the accent,
                    // as the playing song's row is (#486).
                    let title_col = if active.is_some() { accent } else { theme::text() };
                    text_at(ui, pos2(img.right() + 10.0, rect.top() + 7.0), &c.title, theme::semibold(13.5), theme::with_alpha(title_col, a), w);
                    // A playlist kept downloaded: marked at the start of its subtitle.
                    let mark_w = if widgets::kept_downloaded(ui, &c.target) { widgets::DOWNLOAD_MARK_W } else { 0.0 };
                    if mark_w > 0.0 {
                        widgets::download_mark(ui, img.right() + 10.0, rect.top() + 33.0, a);
                    }
                    text_at(ui, pos2(img.right() + 10.0 + mark_w, rect.top() + 26.0), &c.subtitle, theme::regular(12.0), theme::with_alpha(theme::text_dim(), a), w - mark_w);
                }
                // The first click opens it; a double click plays it too, as its menu's Play does.
                // Only if the first click was on it: the list can change between the two. The
                // one playing goes on (or out of pause), rather than starting over. A click on
                // the cover's play button plays it, and is never also an open.
                let first = egui::Id::unique("sidebar-first-click");
                if play.as_ref().is_some_and(|r| r.clicked()) {
                    app.actions.push(Action::PlayCollection(c.target.clone(), false));
                } else if resp.double_clicked() && ui.data(|d| d.get_temp::<Target>(first)).as_ref() == Some(&c.target) {
                    match widgets::active_state(ui, &c.target) {
                        Some(true) => {}
                        Some(false) => app.actions.push(Action::TogglePlay),
                        None => app.actions.push(Action::PlayCollection(c.target.clone(), false)),
                    }
                } else if resp.clicked() {
                    ui.data_mut(|d| d.insert_temp(first, c.target.clone()));
                    app.actions.push(Action::Open(c.target.clone()));
                }
            }
            match dropped {
                Some((id, t)) if id == "LM" => {
                    app.actions.push(Action::Like(t, true));
                    app.toast(crate::tr!("status-added-liked"));
                }
                Some((playlist_id, t)) => app.add_to_playlist(playlist_id, &[t], crate::ytm::Duplicates::Ask, false),
                None => {}
            }
        });
    });
    if !item.hide_divider && !low {
        ui.add_space(8.0);
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(line, 0.0, theme::glass(0.08));
        ui.add_space(8.0);
    }
    let mut restart = false;
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        nav(
            ui,
            icon::SETTINGS,
            crate::tr!("settings-title"),
            Page::Settings,
            app.settings_open,
            &mut go_to,
        );
        if transferring {
            super::transfer::sidebar_card(app, ui, collapsed, a, icon_x);
        }
        if let Some(v) = &ready {
            ui.add_space(6.0);
            let (rect, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
            let title = if available {
                crate::tr!("window-update-available")
            } else {
                crate::tr!("settings-restart-to-update")
            };
            let mut resp = named(resp, title).on_hover_cursor(egui::CursorIcon::PointingHand);
            if collapsed {
                resp = resp.on_hover_text(if available {
                    crate::tr!("window-release-available", version = v.as_str())
                } else {
                    crate::tr!("window-update-to", version = v.as_str())
                });
            }
            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
            ui.painter().rect_filled(
                rect,
                theme::corner(12.0),
                theme::with_alpha(look.accent, 0.22 + 0.12 * h),
            );
            icon_at(
                ui,
                pos2(rect.left() + icon_x, rect.center().y),
                icon::SPARKLES,
                18.0,
                theme::text(),
            );
            if a > 0.0 {
                ui.painter().text(
                    pos2(rect.left() + 46.0, rect.top() + 17.0),
                    Align2::LEFT_CENTER,
                    title,
                    theme::semibold(13.5),
                    theme::with_alpha(theme::text(), a),
                );
                ui.painter().text(
                    pos2(rect.left() + 46.0, rect.top() + 35.0),
                    Align2::LEFT_CENTER,
                    format!("Aeri {v}"),
                    theme::regular(12.0),
                    theme::with_alpha(theme::text(), 0.75 * a),
                );
            }
            let mut dismiss = false;
            if a > 0.5 && widgets::pointer_on(&resp) {
                let x = Rect::from_center_size(
                    pos2(rect.right() - 15.0, rect.top() + 15.0),
                    Vec2::splat(20.0),
                );
                let xr = named(
                    ui.interact(x, resp.id.with("dismiss"), Sense::click()),
                    crate::tr!("window-dismiss"),
                )
                .on_hover_text(crate::tr!("window-dismiss"))
                .on_hover_cursor(egui::CursorIcon::PointingHand);
                if xr.hovered() {
                    ui.painter()
                        .circle_filled(x.center(), 10.0, theme::glass(0.18));
                }
                icon_at(
                    ui,
                    x.center(),
                    icon::X,
                    12.0,
                    if xr.hovered() {
                        theme::text()
                    } else {
                        theme::with_alpha(theme::text(), 0.72)
                    },
                );
                dismiss |= xr.clicked();
            }
            widgets::context_popup(&resp).show(|ui| {
                widgets::menu_body(ui, 150.0);
                if widgets::menu_action(ui, Some(icon::X), crate::tr!("window-dismiss")) {
                    dismiss = true;
                }
            });
            if dismiss {
                app.update_dismissed = Some(v.clone());
            } else if resp.clicked() && available {
                app.notes_dialog = Some(super::notes::NotesDialog {
                    version: v.clone(),
                    ready: true,
                });
            } else {
                restart = resp.clicked();
            }
        }
    });
    if restart {
        app.restart_to_update(ui.ctx());
    }
    if let Some(page) = go_to {
        app.actions.push(Action::Go(page));
    }
}

/// The sidebar's edge, held.
#[derive(Clone, Copy, Default)]
struct Grab {
    /// How far right of the edge it was grabbed.
    off: f32,
    /// Where it was pressed.
    from: f32,
    /// The pointer's moved since: only then does the width follow it.
    moved: bool,
    /// Where the width last followed it: a pointer held still doesn't widen it into room
    /// that opens meanwhile (Up next going).
    last: f32,
    /// The width changed for it, so it's kept once let go.
    changed: bool,
}

fn sidebar_grab_id() -> egui::Id {
    egui::Id::unique("sidebar-resize-grab")
}

/// Its edge is held, so it stays draggable till let go, under Now Playing too.
pub fn sidebar_resizing(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Grab>(sidebar_grab_id()).is_some())
}

/// Let go of a drag while the edge isn't drawn (Now Playing over it, full screen): the
/// width it had is kept.
pub fn sidebar_resize_settle(app: &App, ctx: &egui::Context) {
    if !ctx.input(|i| i.pointer.any_down())
        && ctx
            .data_mut(|d| d.remove_temp::<Grab>(sidebar_grab_id()))
            .is_some_and(|g| g.changed)
    {
        set_sidebar_w(sidebar_w(app, ctx));
        save_sidebar_w(app);
    }
}

/// The open sidebar's right edge drags to any width in [`SIDEBAR_RANGE`]; a double click
/// puts back the theme's. `drawn` is the sidebar as painted, inside the panel's outer
/// margin (a floating sidebar's gap), and the sidebar is on the left in every language.
pub fn sidebar_resize_handle(app: &mut App, ctx: &egui::Context, drawn: Rect) {
    let x = drawn.right();
    // Inside the sidebar, so it takes nothing from the page, and clear of the title bar's
    // row, which moves the window.
    let edge = Rect::from_min_max(
        pos2(x - 6.0, drawn.top() + super::titlebar::HEIGHT),
        pos2(x, drawn.bottom()),
    );
    egui::Area::new(egui::Id::unique("sidebar-resize"))
        .order(egui::Order::Middle)
        .fixed_pos(edge.min)
        .show(ctx, |ui| {
            let resp = ui
                .allocate_rect(edge, Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            let resp = named(resp, crate::tr!("nav-resize-sidebar"));
            // How far right of the edge it was grabbed (within the strip, should the window have
            // changed since), so the edge stays under the pointer, past either end and back too;
            // and whether it's moved. From the press: what it moved before it counted as a drag
            // counts too.
            let grab = sidebar_grab_id();
            if resp.drag_started()
                && let Some(p) = ctx
                    .input(|i| i.pointer.press_origin())
                    .or(resp.interact_pointer_pos())
            {
                ctx.data_mut(|d| {
                    d.insert_temp(
                        grab,
                        Grab {
                            off: (p.x - x).clamp(-6.0, 0.0),
                            from: p.x,
                            last: p.x,
                            ..Grab::default()
                        },
                    )
                });
            }
            // The release frame's move counts too, up to where it was let go.
            let released = resp.drag_stopped().then(|| {
                ctx.input(|i| {
                    i.events.iter().rev().find_map(|e| match e {
                        egui::Event::PointerButton {
                            pos,
                            pressed: false,
                            ..
                        } => Some(*pos),
                        _ => None,
                    })
                })
            });
            if (resp.dragged() || resp.drag_stopped())
                && let (Some(p), Some(mut g)) = (
                    released.flatten().or(resp.interact_pointer_pos()),
                    ctx.data(|d| d.get_temp::<Grab>(grab)),
                )
            {
                // Only once the pointer moves: an edge held still, while the window or Up next
                // changes the room, doesn't pin the width it has then.
                g.moved |= (p.x - g.from).abs() > 0.5;
                let step = g.moved && p.x != g.last;
                g.last = p.x;
                let now = sidebar_w(app, ctx);
                let w = now + (p.x - g.off - x);
                if step && g.changed {
                    // Its width now, capped or not: where the pointer is once the room opens.
                    set_sidebar_w(w);
                } else if step && (w.clamp(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1) - now).abs() > 0.1 {
                    // Pulled past what the window has room for, it stays as wide as it was
                    // dragged before (a width kept for when Up next closes).
                    let was = DRAGGED_W.load(Ordering::Relaxed);
                    set_sidebar_w(w);
                    if (sidebar_w(app, ctx) - now).abs() > 0.1 {
                        g.changed = true;
                    } else {
                        DRAGGED_W.store(was, Ordering::Relaxed);
                    }
                }
                ctx.data_mut(|d| d.insert_temp(grab, g));
            }
            if !resp.dragged()
                && ctx
                    .data_mut(|d| d.remove_temp::<Grab>(grab))
                    .is_some_and(|g| g.changed)
            {
                // As wide as it ended up, not as far as the pointer went past the window's room.
                set_sidebar_w(sidebar_w(app, ctx));
                save_sidebar_w(app);
            }
            if resp.double_clicked() {
                forget_sidebar_w(app);
            }
            // A line where the edge will go, under the pointer, as Up next's edge shows.
            let shown = theme::anim_bool(
                ctx,
                "sidebar-resize-hover",
                resp.hovered() || resp.dragged(),
                0.12,
            );
            if shown > 0.0 {
                ui.painter().line_segment(
                    [pos2(x, edge.top()), pos2(x, edge.bottom())],
                    egui::Stroke::new(2.0, theme::with_alpha(theme::text(), 0.3 * shown)),
                );
            }
        });
}

// ------------------------------------------------------------------ top bar

/// Round button with a clockwise arrow, drawn like the icon font's (Lucide's rotate-cw),
/// which the bundled subset doesn't have.
fn refresh_button(ui: &mut Ui) -> egui::Response {
    const SIZE: f32 = 18.0;
    let d = SIZE + 18.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(d), Sense::click());
    let resp = named(resp, crate::tr!("nav-refresh"))
        .on_hover_text(crate::tr!("nav-refresh-shortcut"))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    if h > 0.0 {
        ui.painter()
            .circle_filled(rect.center(), d / 2.0, theme::glass(0.10 * h));
    }
    let color = theme::lerp_color(theme::text_dim(), theme::text(), h);
    let press = if resp.is_pointer_button_down_on() {
        0.9
    } else {
        1.0
    };
    // On Lucide's 24-unit grid, centred on (12, 12).
    let unit = SIZE * press / 24.0;
    let at = |x: f32, y: f32| rect.center() + vec2(x - 12.0, y - 12.0) * unit;
    let stroke = egui::Stroke::new(2.0 * unit, color);
    // A circle of radius 9 from three o'clock round to the top right, then on to the arrow.
    let mut arc: Vec<Pos2> = (0..=40)
        .map(|i| {
            let a = (i as f32 / 40.0) * 315.0_f32.to_radians();
            at(12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin())
        })
        .collect();
    arc.push(at(21.0, 8.0));
    let painter = ui.painter();
    painter.add(egui::Shape::line(arc, stroke));
    painter.add(egui::Shape::line(
        vec![at(21.0, 3.0), at(21.0, 8.0), at(16.0, 8.0)],
        stroke,
    ));
    resp
}

/// Leading space before the search box and its width: `(lead, width)`.
///
/// Off, the box sits beside the navigation controls. On, it centers in `row` (or within the
/// capsule when `capsule_px` is set), clamped between `left_edge` and the right-side controls
/// so nothing overlaps on narrow windows.
fn search_box_layout(
    row: egui::Rangef,
    left_edge: f32,
    reserve: f32,
    width_range: (f32, f32),
    capsule_px: Option<f32>,
    centered: bool,
) -> (f32, f32) {
    let (narrowest, max_px) = width_range;
    let widest = max_px.max(narrowest);
    if !centered {
        let avail = (row.max - left_edge).max(0.0);
        return (0.0, (avail - reserve).clamp(narrowest, widest));
    }
    let span_max = capsule_px.map_or(row.max, |max| (row.min + max).min(row.max));
    let right_limit = capsule_px.map_or(row.max - reserve, |max| {
        (row.max - reserve).min(row.min + max - 16.0)
    });
    let width = (right_limit - left_edge).clamp(narrowest, widest);
    let ideal_left = (row.min + span_max) * 0.5 - width * 0.5;
    let max_left = (right_limit - width).max(left_edge);
    let box_left = ideal_left.clamp(left_edge, max_left);
    (box_left - left_edge, width)
}

/// The least blur behind a frosted top row, in points: any less and song rows scrolled under
/// the back and forward buttons stay sharp enough to read through them.
const MIN_TOP_BLUR: f32 = 24.0;
/// How far the frost reaches below the row, fading out, so the page melts into it.
const TOP_FROST_BELOW: f32 = 20.0;
/// How much of the blurred art's highlights the top row rolls off (0 to 1), so its controls
/// stay readable over bright covers without a dark shade.
const TOP_FROST_TAME: f32 = 1.0;

pub fn top_bar(app: &mut App, ui: &mut Ui) -> Rect {
    // With the app's own title bar the account button sits in the window buttons' notch,
    // before the row works out its room. While now playing is up, or on its way, the notch
    // is now playing's: the button doesn't come back to the row meanwhile.
    let in_notch = super::titlebar::notch_shown(ui.ctx());
    if in_notch
        && !app.np_open
        && let Some(mut n) = super::titlebar::notch_ui(
            ui,
            super::titlebar::Side::End,
            super::titlebar::NOTCH_BUTTON.x,
        )
    {
        let (r, resp) = n.allocate_exact_size(super::titlebar::NOTCH_BUTTON, Sense::click());
        let h = theme::anim_bool(n.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        super::titlebar::notch_highlight(&n, r, h, resp.is_pointer_button_down_on());
        account_button(
            app,
            &mut n,
            Rect::from_center_size(r.center(), Vec2::splat(22.0)),
            resp,
            11.0,
        );
    }
    let tb = &app.look().app.top_bar;
    let search_h = app.look().app.search_look.height;
    // What the theme puts behind the row, under its widgets.
    let flat = flat_bar_color(app);
    let glass = app
        .look()
        .app
        .glass
        .top_bar
        .filter(|_| !theme::light() && flat.is_none());
    // The page runs under the row only with working glass; without it, it starts below.
    let under = glass.filter(|_| crate::shader::glass_ready());
    if tb.capsule_px.is_none() && (tb.band.is_some() || under.is_some()) && !theme::light() {
        let shade = |a: f32| flat.map_or_else(|| theme::shade(a), |c| theme::with_alpha(c, a));
        let r = ui.max_rect();
        let screen = ui.ctx().content_rect();
        let [a, px] = tb.band.unwrap_or([0.0, search_h + 34.0]);
        let band = Rect::from_min_max(
            pos2(r.left() - 28.0, screen.top()),
            pos2(r.right(), r.top() + px),
        );
        let scrolled = (app.page_scrolled / 40.0).clamp(0.0, 1.0);
        let on = if tb.band_on_scroll { scrolled } else { 1.0 };
        // The band takes the pointer from what's scrolled under it.
        if let Some(g) = under {
            let back = Rect::from_min_size(
                band.min,
                vec2(band.width(), r.top() + search_h + 6.0 - screen.top()),
            );
            ui.interact(
                back,
                ui.scope_id().with("band-back"),
                Sense::click_and_drag(),
            );
            // It runs up over the window's top, so it moves the window as the title bar would.
            super::titlebar::drag_area_over_search(ui, back, "band-back");
            // Fully blurred behind everything in the row, then fading out a little way into the
            // page below it, so what scrolls up dissolves before it reaches the controls and
            // the frost never ends in a line. It's there only once the page has moved, so at
            // rest the row is clear.
            let row_bottom = r.top() + search_h.max(42.0) + 6.0;
            let frosted = band.with_max_y(row_bottom + TOP_FROST_BELOW);
            let look = [g[0].max(MIN_TOP_BLUR), g[1], g[2]];
            crate::shader::frost_under_controls(
                ui.painter(),
                frosted,
                crate::shader::Frost {
                    look,
                    radius: 0.0,
                    opacity: scrolled,
                    fade: TOP_FROST_BELOW + 12.0,
                },
                28.0,
                TOP_FROST_TAME,
            );
            if a > 0.0 {
                // The theme's own tint keeps its shape: down to where the page starts.
                let top = crate::preset::colour(&tb.band_color)
                    .filter(|_| flat.is_none())
                    .map_or(shade(a * on), |c| theme::with_alpha(c, a * on));
                fade_out_down(
                    ui.painter(),
                    band.with_max_y(row_bottom),
                    (search_h.max(42.0) * 0.8).round(),
                    28.0,
                    top,
                );
            }
        } else if a > 0.0 {
            let top = crate::preset::colour(&tb.band_color)
                .filter(|_| flat.is_none())
                .map_or(shade(a * on), |c| theme::with_alpha(c, a * on));
            smooth_vgradient(ui.painter(), band, top, Color32::TRANSPARENT);
        }
    }
    if let Some(max) = tb.capsule_px {
        let r = ui.max_rect();
        // Ends just past the search box (where it was last frame), not across the empty row.
        let box_right = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(egui::Id::unique("search-box-right")));
        let w = box_right.map_or(r.width().min(max), |x| {
            (x + 16.0 - r.left()).min(r.width()).min(max)
        });
        let pill = Rect::from_min_size(r.min - vec2(10.0, 6.0), vec2(w + 4.0, search_h + 12.0));
        // Dark glass on dark pages, light on light ones, so the box in it stays readable.
        let fill = if let Some(c) = flat {
            c
        } else if theme::light() {
            theme::with_alpha(Color32::WHITE, tb.capsule[0])
        } else {
            theme::shade(tb.capsule[0])
        };
        if let Some(g) = glass {
            ui.interact(
                pill,
                ui.scope_id().with("capsule-back"),
                Sense::click_and_drag(),
            );
            super::titlebar::drag_area_over_search(ui, pill, "capsule-back");
            crate::shader::frost_contained(
                ui.painter(),
                pill,
                crate::shader::Frost {
                    look: g,
                    radius: tb.capsule[1].min(127.0),
                    opacity: 1.0,
                    fade: 0.0,
                },
                0.0,
            );
        }
        ui.painter()
            .rect_filled(pill, tb.capsule[1].min(127.0), fill);
        ui.painter().rect_stroke(
            pill,
            tb.capsule[1].min(127.0),
            egui::Stroke::new(1.0, theme::glass(0.08)),
            egui::StrokeKind::Inside,
        );
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        // Clear of macOS's traffic lights, should the row start under them.
        let gap = super::titlebar::left_gap(ui.ctx(), ui.max_rect(), 0.0);
        if gap > 0.0 {
            ui.add_space(gap);
        }
        let show_logo = logo_in_bar(tb, is_rail(app), ui.available_width());
        let brand = |app: &mut App, ui: &mut Ui| {
            ui.add_space(6.0);
            let accent = app.accent_color();
            let text_r = ui.allocate_ui_with_layout(vec2(136.0, app.look().app.search_look.height.max(30.0)), egui::Layout::left_to_right(egui::Align::Center), |ui| logo_name(ui, tb, accent)).inner;
            let resp = named(ui.interact(text_r, ui.scope_id().with("bar-logo-home"), Sense::click()), crate::tr!("settings-home")).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                app.actions.push(Action::Go(Page::Home));
            }
            ui.add_space(10.0);
        };
        if show_logo && !cfg!(target_os = "macos") {
            brand(app, ui);
        }
        #[cfg(target_os = "macos")]
        ui.add_space((36.0 + ui.spacing().item_spacing.x) * sidebar_collapse(app, ui.ctx()));
        let back = icon_button(ui, icon::CHEVRON_LEFT, 20.0, crate::tr!("nav-back"), false);
        if back.clicked() {
            app.nav_back(ui.ctx());
        }
        if icon_button(ui, icon::CHEVRON_RIGHT, 20.0, crate::tr!("nav-forward"), false).clicked() {
            app.nav_forward();
        }
        if refresh_button(ui).clicked() {
            app.refresh();
        }
        if show_logo && cfg!(target_os = "macos") {
            brand(app, ui);
        }
        ui.add_space(12.0);

        // Room for the account button, and the window buttons when they're over this row;
        // in a narrow window the box gives way rather than run under them.
        let reserve = if in_notch { 0.0 } else { 50.0 } + super::titlebar::right_gap(ui.ctx(), ui.max_rect(), 20.0);
        let narrowest = if super::titlebar::custom() { 120.0 } else { 240.0 };
        let sl = &app.look().app.search_look;
        let (lead, width) = search_box_layout(
            ui.max_rect().x_range(),
            ui.cursor().left(),
            reserve,
            (narrowest, sl.max_px),
            tb.capsule_px,
            app.centered_search_bar,
        );
        if lead > 0.0 {
            ui.add_space(lead);
        }
        // Anywhere on the pill focuses the box, not just on the text area inside it.
        let (rect, field) = ui.allocate_exact_size(vec2(width, sl.height.max(30.0)), Sense::click());
        // Where the box is, for the drag areas drawn behind it next pass: a drag that starts
        // in it selects text, and never moves the window.
        super::titlebar::set_search_box(ui.ctx(), rect);
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("search-box-right"), rect.right()));
        let box_look = &app.look().app;
        // At most a pill, whatever the box's height.
        let box_r = box_look.search_radius.min(rect.height() / 2.0);
        if let Some(g) = box_look.glass.search.filter(|_| !theme::light()) {
            crate::shader::frost(ui.painter(), rect, crate::shader::Frost { look: g, radius: box_r, opacity: 1.0, fade: 0.0 });
        }
        let field = field.on_hover_cursor(egui::CursorIcon::Text);
        let focus = theme::anim_bool(ui.ctx(), "search-focus", app.search_focused, 0.2);
        let rest = egui::lerp(box_look.controls.idle_alpha.clamp(0.5, 1.0)..=1.0, focus);
        let suggesting = app.search_focused && suggesting_any(app) && !app.np_open;
        let open = theme::anim_bool(ui.ctx(), "search-open", suggesting, 0.15);
        let fill = match crate::preset::colour(&sl.color).filter(|_| !theme::light()) {
            Some(c) => theme::with_alpha(c, box_look.search_alpha * rest + 0.05 * focus),
            // A theme's own box colour is for dark pages: on light ones, the usual faint fill.
            None if !sl.color.is_empty() => theme::glass(0.09 * rest + 0.05 * focus),
            None => theme::glass(box_look.search_alpha * rest + 0.05 * focus),
        };
        let fill = match crate::preset::colour(&sl.open_color).filter(|_| !theme::light() && open > 0.0) {
            Some(c) => theme::lerp_color(fill, c, open),
            None => fill,
        };
        // Attached to its open list: square at the bottom.
        let corners = if sl.attached && suggesting { egui::CornerRadius { nw: box_r as u8, ne: box_r as u8, sw: 0, se: 0 } } else { egui::CornerRadius::same(box_r as u8) };
        if sl.attached && suggesting {
            ui.painter().rect_filled(rect, corners, fill);
        } else {
            widgets::fill_rounded(ui, rect, box_r, fill);
        }
        let edge = box_look.search_border.max(0.25 * focus);
        if edge > 0.0 {
            ui.painter().rect_stroke(rect, corners, egui::Stroke::new(1.0, theme::glass(edge)), egui::StrokeKind::Inside);
        }
        let focus_color = crate::preset::colour_or(&sl.focus_color, app.accent_color());
        if let Some(c) = focus_color.filter(|_| focus > 0.0) {
            if sl.underline {
                ui.painter().hline(rect.shrink2(vec2(box_r, 0.0)).x_range(), rect.bottom() - 1.0, egui::Stroke::new(2.0, theme::with_alpha(c, focus)));
            } else {
                ui.painter().rect_stroke(rect, corners, egui::Stroke::new(1.0, theme::with_alpha(c, focus)), egui::StrokeKind::Inside);
            }
            if sl.focus_ring > 0.0 {
                ui.painter().rect_stroke(rect.expand(sl.focus_ring), box_r + sl.focus_ring, egui::Stroke::new(sl.focus_ring, theme::with_alpha(c, 0.3 * focus)), egui::StrokeKind::Inside);
            }
        }
        let search_icon = if sl.accent_icon { app.accent_color() } else { theme::text_dim() };
        icon_at(ui, pos2(rect.left() + 22.0, rect.center().y), icon::SEARCH, 17.0, search_icon);
        let clearable = !app.search_text.is_empty();
        let inner = Rect::from_min_max(pos2(rect.left() + 42.0, rect.top() + 4.0), pos2(rect.right() - if clearable { 78.0 } else { 46.0 }, rect.bottom() - 4.0));
        // Up and Down walk the suggestions (past either end back to what was typed). Taken
        // before the box sees them, where they'd move the caret. Only bare arrows (Shift
        // selects text), and only suggestions for what's typed now, not ones still being replaced.
        let fresh = app.suggestions.0 == app.search_text.trim();
        let n = if fresh { app.suggestions.1.len() + app.suggestions.2.len() } else { 0 };
        if app.search_focused && n > 0 && ui.input(|i| i.modifiers.is_none()) {
            ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    app.suggest_sel = match app.suggest_sel {
                        None => Some(0),
                        Some(s) if s + 1 < n => Some(s + 1),
                        Some(_) => None,
                    };
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    app.suggest_sel = match app.suggest_sel {
                        None => Some(n - 1),
                        Some(0) => None,
                        Some(s) => Some(s - 1),
                    };
                }
            });
        }
        // A link pasted in takes the box, rather than join what's in it.
        if app.search_focused && ui.input(|i| link::pasted(&i.events).is_some()) {
            app.search_text.clear();
        }
        let hint = if app.show_podcasts { crate::tr!("nav-search-podcasts") } else { crate::tr!("nav-search-music") };
        let edit = ui.put(
            inner,
            egui::TextEdit::singleline(&mut app.search_text)
                .hint_text(egui::RichText::new(hint).color(theme::text_faint()))
                .font(theme::regular(15.0))
                .frame(egui::Frame::NONE)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(inner.width()),
        ).accessible_name(hint);
        app.search_rect = Some(rect);
        if std::mem::take(&mut app.search_refocus) {
            edit.request_focus();
        }
        app.search_focused = edit.has_focus();
        if edit.gained_focus() && app.search_text.trim().is_empty() {
            app.suggest_due = Some(ui.input(|i| i.time));
        }
        // Recognize song, at the box's end: in the accent while it listens, and a click stops it.
        let busy = app.recognize.busy();
        let b = Rect::from_center_size(pos2(rect.right() - 25.0, rect.center().y), Vec2::splat(30.0));
        let name = if busy { crate::tr!("recognize-cancel") } else { crate::tr!("recognize-overline") };
        let resp = named(ui.interact(b, ui.scope_id().with("search-recognize"), Sense::click()), name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        if h > 0.0 {
            ui.painter().circle_filled(b.center(), 15.0, theme::glass(0.10 * h));
        }
        let fg = if busy { app.accent_color() } else { theme::lerp_color(theme::text_dim(), theme::text(), h) };
        icon_at(ui, b.center(), icon::HEADPHONES, 16.0, fg);
        if resp.clicked() {
            super::recognize::toggle(app);
        }
        if clearable {
            let x = Rect::from_center_size(pos2(rect.right() - 57.0, rect.center().y), Vec2::splat(30.0));
            let resp = named(ui.interact(x, ui.scope_id().with("search-clear"), Sense::click()), crate::tr!("nav-clear-search")).on_hover_cursor(egui::CursorIcon::PointingHand);
            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
            if h > 0.0 {
                ui.painter().circle_filled(x.center(), 15.0, theme::glass(0.10 * h));
            }
            icon_at(ui, x.center(), icon::X, 16.0, theme::lerp_color(theme::text_dim(), theme::text(), h));
            if resp.clicked() {
                app.search_text.clear();
                app.suggestions = Default::default();
                app.suggest_sel = None;
                app.suggest_due = Some(ui.input(|i| i.time));
                edit.request_focus();
            }
        }
        if field.clicked() || ui.input(|i| i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::F)) {
            edit.request_focus();
        }
        if edit.changed() {
            app.suggest_sel = None;
            let now = ui.input(|i| i.time);
            app.suggest_due = Some(now + 0.22);
            if app.search_text.trim().is_empty() {
                app.suggestions = Default::default();
            }
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let sel = app.suggest_sel.filter(|_| fresh);
            let hit = sel.and_then(|s| s.checked_sub(app.suggestions.1.len())).and_then(|h| app.suggestions.2.get(h)).map(|c| c.target.clone());
            let picked = sel.and_then(|s| app.suggestions.1.get(s)).map(|s| s.text.clone());
            let q = picked.unwrap_or_else(|| app.search_text.trim().to_owned());
            if let Some(target) = hit {
                app.suggestions = Default::default();
                app.actions.push(Action::Open(target));
            } else if let Some(link) = link::parse(&q) {
                // As it was with Enter, not since.
                let shift = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, modifiers, .. } if modifiers.shift)));
                app.actions.push(Action::OpenLink(link, shift));
            } else if !q.is_empty() {
                app.suggestions = Default::default();
                app.actions.push(Action::Go(Page::Search(q)));
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(super::titlebar::right_gap(ui.ctx(), ui.max_rect(), 20.0));
            if !in_notch {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                account_button(app, ui, r, resp, 18.0);
            }
            if app.loading {
                ui.add_space(10.0);
                widgets::loader(ui);
            }
        });
        back.rect
    }).inner
}

/// The account button: the picture, or the name's first letter, or a person when signed
/// out, `radius` round in `r`; to the account's settings when clicked.
fn account_button(app: &mut App, ui: &mut Ui, r: Rect, resp: egui::Response, radius: f32) {
    let resp =
        named(resp, crate::tr!("settings-account")).on_hover_cursor(egui::CursorIcon::PointingHand);
    let initial = app
        .account_name
        .as_deref()
        .and_then(|n| n.chars().next())
        .unwrap_or('?');
    let scale = radius / 18.0;
    if app.logged_in {
        ui.painter().circle_filled(
            r.center(),
            radius,
            theme::lerp_color(app.accent_color(), Color32::BLACK, 0.35),
        );
        if let Some(avatar) = &app.account_avatar {
            widgets::paint_remote(
                ui,
                avatar,
                r,
                radius,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                initial,
                theme::bold(16.0 * scale),
                Color32::WHITE,
            );
        }
    } else {
        ui.painter()
            .circle_filled(r.center(), radius, theme::glass(0.12));
        icon_at(
            ui,
            r.center(),
            icon::USER,
            18.0 * scale.max(0.75),
            theme::text_dim(),
        );
    }
    if resp.clicked() {
        app.settings_tab = super::pages::SettingsTab::Account;
        app.settings_page = true;
        app.actions.push(Action::Go(Page::Settings));
    }
}

/// Search suggestions dropdown under the search box.
pub fn suggestions(app: &mut App, ctx: &egui::Context) {
    let Some(rect) = app.search_rect else { return };
    // Through a press on a remove button too: its release briefly takes the box's focus.
    let show = (app.search_focused || app.forget_held || app.search_menu)
        && suggesting_any(app)
        && !app.np_open;
    let t = theme::anim_bool(ctx, "suggest-open", show, 0.15);
    if t <= 0.0 {
        app.search_menu = false;
        return;
    }
    let sl = &app.look().app.search_look;
    // Attached, or sliding in from a little above.
    let gap = if sl.attached {
        0.0
    } else {
        6.0 - 6.0 * (1.0 - t)
    };
    if sl.drop_grow && t < 1.0 {
        // Grows down from the box, about its top edge.
        let top = rect.left_bottom().to_vec2() + vec2(0.0, gap);
        ctx.set_transform_layer(
            egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("suggestions")),
            egui::emath::TSTransform::from_translation(top)
                * egui::emath::TSTransform::from_scaling(0.85 + 0.15 * t)
                * egui::emath::TSTransform::from_translation(-top),
        );
    }
    egui::Area::new(egui::Id::unique("suggestions"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_bottom() + vec2(0.0, gap))
        // Never pushed up over the box to stay in the window: its height is capped below.
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_opacity(t);
            let drop_r = app
                .look()
                .app
                .search_look
                .drop_radius
                .unwrap_or(14.0)
                .clamp(0.0, 40.0);
            let frosted = app.look().app.glass.search_drop.is_some_and(|g| g[0] > 0.0)
                && crate::shader::glass_ready()
                && !theme::light();
            if let (Some(g), Some(last)) = (
                app.look().app.glass.search_drop,
                ctx.memory(|m| m.area_rect(egui::Id::unique("suggestions"))),
            ) && !theme::light()
            {
                crate::shader::frost(
                    ui.painter(),
                    last,
                    crate::shader::Frost {
                        look: g,
                        radius: drop_r,
                        opacity: t,
                        fade: 0.0,
                    },
                );
            }
            egui::Frame::new()
                .fill(if frosted {
                    theme::menu_fill_alpha(sl.drop_alpha.unwrap_or(app.look().app.menu_look.alpha))
                } else {
                    theme::menu_fill_solid()
                })
                .corner_radius(if sl.attached {
                    egui::CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: drop_r as u8,
                        se: drop_r as u8,
                    }
                } else {
                    egui::CornerRadius::same(drop_r as u8)
                })
                .stroke(if sl.drop_ring > 0.0 {
                    egui::Stroke::new(1.0, theme::glass(sl.drop_ring))
                } else if frosted {
                    ui.style().visuals.window_stroke
                } else {
                    egui::Stroke::NONE
                })
                .inner_margin(6)
                .shadow(if frosted {
                    ui.style().visuals.popup_shadow
                } else {
                    egui::epaint::Shadow {
                        offset: [0, 10],
                        blur: 30,
                        spread: 0,
                        color: theme::shade(0.5),
                    }
                })
                .show(ui, |ui| {
                    ui.set_width(rect.width() - 12.0);
                    if !ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                        app.forget_held = false;
                    }
                    // Releasing that press is a click outside the box, which takes its focus
                    // (and this list) away: give it back until the press is over.
                    if app.forget_held {
                        app.search_refocus = true;
                    }
                    // No taller than the room under the box: kept inside the window, a taller
                    // list would be pushed up over the box, hiding what's typed. The rest scrolls.
                    let room = (ctx.content_rect().bottom() - rect.bottom() - gap - 20.0).max(80.0);
                    // The area is only as tall as last frame (at first egui's default 400): let it grow.
                    ui.set_max_height(room);
                    // The row picked with the arrow keys scrolls into view, once each time it
                    // moves or the room for the list changes.
                    let shown = egui::Id::unique("suggest-sel-shown");
                    let sel = app.suggest_sel.map(|s| (s, room.round() as i32));
                    let follow = sel
                        .filter(|&s| ctx.data(|d| d.get_temp::<(usize, i32)>(shown)) != Some(s))
                        .map(|(s, _)| s);
                    ctx.data_mut(|d| match sel {
                        Some(s) => _ = d.insert_temp(shown, s),
                        None => _ = d.remove_temp::<(usize, i32)>(shown),
                    });
                    // Until a suggested row's menu shows it's open.
                    app.search_menu = false;
                    // Each query's list starts at its top.
                    egui::ScrollArea::vertical()
                        .id_salt(("suggestions", app.search_text.trim()))
                        .max_height(room)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if let Some(link) = link::parse(&app.search_text) {
                                link_row(ui, app, link);
                                return;
                            }
                            let now = ui.input(|i| i.time);
                            let mut picked = false;
                            for (i, s) in app.suggestions.1.clone().into_iter().enumerate() {
                                let term = s.text;
                                // The removed one folds away, and the rows below slide up into its place.
                                if let Some((_, at)) = app
                                    .forgetting
                                    .as_ref()
                                    .filter(|(t, _)| s.forget.as_deref() == Some(t.as_str()))
                                {
                                    let p = ((now - at) / theme::secs(0.18)).clamp(0.0, 1.0) as f32;
                                    let e = 1.0 - (1.0 - p).powi(3);
                                    let gap = ui.spacing().item_spacing.y;
                                    // Its spacing folds away with it, so nothing jumps at the end.
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    let (r, _) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), (40.0 + gap) * (1.0 - e)),
                                        Sense::hover(),
                                    );
                                    ui.spacing_mut().item_spacing.y = gap;
                                    ui.scope(|ui| {
                                        ui.set_clip_rect(r.intersect(ui.clip_rect()));
                                        ui.set_opacity(1.0 - e);
                                        let cy = r.top() + 20.0;
                                        icon_at(
                                            ui,
                                            pos2(r.left() + 20.0, cy),
                                            icon::HISTORY,
                                            15.0,
                                            theme::text_dim(),
                                        );
                                        suggestion_text(
                                            ui,
                                            pos2(r.left() + 42.0, cy - 9.0),
                                            &term,
                                            &app.suggestions.0,
                                            r.width() - 88.0,
                                        );
                                    });
                                    ui.ctx().request_repaint();
                                    continue;
                                }
                                let (r, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 40.0),
                                    Sense::click(),
                                );
                                let resp = named(resp, &term)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let h = theme::anim_bool(
                                    ui.ctx(),
                                    resp.id.with("h"),
                                    resp.contains_pointer() || app.suggest_sel == Some(i),
                                    0.1,
                                );
                                if follow == Some(i) {
                                    resp.scroll_to_me(None);
                                }
                                ui.painter()
                                    .rect_filled(r, sl.item_radius, theme::glass(0.08 * h));
                                let glyph = if s.forget.is_some() {
                                    icon::HISTORY
                                } else {
                                    icon::SEARCH
                                };
                                icon_at(
                                    ui,
                                    pos2(r.left() + 20.0, r.center().y),
                                    glyph,
                                    15.0,
                                    theme::text_dim(),
                                );
                                let room = if s.forget.is_some() { 88.0 } else { 52.0 };
                                suggestion_text(
                                    ui,
                                    pos2(r.left() + 42.0, r.center().y - 9.0),
                                    &term,
                                    &app.suggestions.0,
                                    r.width() - room,
                                );
                                // A past search can be removed from the account's history, or
                                // signed out from this computer's.
                                if let Some(token) = s.forget {
                                    let x = Rect::from_center_size(
                                        pos2(r.right() - 22.0, r.center().y),
                                        Vec2::splat(30.0),
                                    );
                                    let xr = named(
                                        ui.interact(x, resp.id.with("forget"), Sense::click()),
                                        crate::tr!("nav-remove-recent-search"),
                                    )
                                    .on_hover_text(crate::tr!("ui-remove"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let xh = theme::anim_bool(
                                        ui.ctx(),
                                        xr.id.with("h"),
                                        xr.hovered(),
                                        0.1,
                                    );
                                    if xh > 0.0 {
                                        ui.painter().circle_filled(
                                            x.center(),
                                            15.0,
                                            theme::glass(0.12 * xh),
                                        );
                                    }
                                    icon_at(
                                        ui,
                                        x.center(),
                                        icon::TRASH_2,
                                        15.0,
                                        theme::lerp_color(theme::text_dim(), theme::text(), xh),
                                    );
                                    // On the press, and one per press: the next row's button slides
                                    // under the held pointer.
                                    if pick(&xr) && !app.forget_held {
                                        app.forget_held = true;
                                        // One still folding away is done.
                                        if let Some((t, _)) = app.forgetting.take() {
                                            app.suggestions.1.retain(|s| {
                                                s.forget.as_deref() != Some(t.as_str())
                                            });
                                        }
                                        app.forgetting = Some((token.clone(), now));
                                        app.suggest_sel = None;
                                        app.search_refocus = true;
                                        if app.logged_in {
                                            app.suggest_round += 1;
                                            app.forgets_pending += 1;
                                            app.backend
                                                .request(crate::backend::Req::ForgetSearch(token));
                                        } else {
                                            app.recent_searches.retain(|q| *q != token);
                                        }
                                    }
                                }
                                if pick(&resp) {
                                    app.suggestions = Default::default();
                                    app.search_focused = false;
                                    app.actions.push(Action::Go(Page::Search(term)));
                                    picked = true;
                                    break;
                                }
                            }
                            if !picked {
                                suggested_hits(ui, app, follow);
                            }
                            if let Some((t, _)) = app
                                .forgetting
                                .take_if(|(_, at)| now - *at >= theme::secs(0.18))
                            {
                                app.suggestions
                                    .1
                                    .retain(|s| s.forget.as_deref() != Some(t.as_str()));
                                // The rows below moved up: a pick made while it folded away would
                                // now be another one, maybe a song where it was a search.
                                app.suggest_sel = None;
                            }
                        });
                    // A press on the list that picked nothing (its scroll bar, say) isn't one
                    // outside the box either.
                    let last = ctx.memory(|m| m.area_rect(egui::Id::unique("suggestions")));
                    if app.search_focused
                        && ui.input(|i| {
                            i.pointer.any_pressed()
                                && i.pointer
                                    .press_origin()
                                    .zip(last)
                                    .is_some_and(|(p, r)| r.contains(p))
                        })
                    {
                        app.forget_held = true;
                        app.search_refocus = true;
                    }
                });
        });
}

/// Whether the dropdown has anything to show.
fn suggesting_any(app: &App) -> bool {
    !app.suggestions.1.is_empty()
        || !app.suggestions.2.is_empty()
        || link::parse(&app.search_text).is_some()
}

/// In place of suggestions, what Enter does with a link in the search box.
fn link_row(ui: &mut Ui, app: &mut App, link: Link) {
    let hint = crate::tr!("link-queue-hint");
    let item_radius = app.look().app.search_look.item_radius;
    let resp = match app
        .link_preview
        .as_ref()
        .filter(|(l, _)| *l == link)
        .map(|(_, song)| song.as_ref())
    {
        Some(Ok(t)) if !(app.hide_explicit && t.explicit) => {
            let c = Card {
                title: t.title.clone(),
                subtitle: String::new(),
                thumbs: t.thumbs.clone(),
                target: Target::Song(t.clone()),
                round: false,
                links: Vec::new(),
                album: None,
            };
            hit_row(
                ui,
                item_radius,
                &c,
                &format!("{} • {hint}", t.artist_line()),
                true,
            )
        }
        // Not looked up yet, or nothing to show for it.
        preview => {
            let (glyph, label) = match &link {
                Link::Song { .. } | Link::Page(Target::Song(_)) => {
                    (icon::MUSIC, crate::tr!("link-play-song"))
                }
                Link::Page(Target::Album(_)) => (icon::DISC_3, crate::tr!("link-open-album")),
                Link::Page(Target::Playlist(_)) => {
                    (icon::LIST_MUSIC, crate::tr!("link-open-playlist"))
                }
                Link::Page(Target::Artist(_)) | Link::SongArtist { .. } => {
                    (icon::USER, crate::tr!("link-open-artist"))
                }
                Link::Resolve(_) => (icon::LINK, crate::tr!("link-open")),
                Link::Jam(_) => (icon::USERS, crate::tr!("nav-listen-together")),
                Link::Theme(_) => (icon::DOWNLOAD, crate::tr!("themes-link-install")),
                Link::Elsewhere(item) if item.album() => {
                    (icon::DISC_3, crate::tr!("link-find-album"))
                }
                Link::Elsewhere(crate::elsewhere::Item::Short(_)) => {
                    (icon::LINK, crate::tr!("link-open"))
                }
                Link::Elsewhere(_) => (icon::MUSIC, crate::tr!("link-find-song")),
                Link::SpotifyPlaylist(_) => (icon::UPLOAD, crate::tr!("link-transfer-playlist")),
            };
            let line = matches!(link, Link::Song { .. })
                .then(|| preview.and_then(Result::err).map_or(hint, String::as_str));
            // With a line under it, as tall as with its song.
            let (r, resp) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    if line.is_some() { 56.0 } else { 40.0 },
                ),
                Sense::click(),
            );
            ui.painter().rect_filled(r, item_radius, theme::glass(0.08));
            icon_at(
                ui,
                pos2(r.left() + 20.0, r.center().y),
                glyph,
                15.0,
                theme::text_dim(),
            );
            let (x, width) = (r.left() + 42.0, r.width() - 52.0);
            text_at(
                ui,
                pos2(x, r.center().y - if line.is_some() { 19.0 } else { 9.0 }),
                label,
                theme::semibold(15.0),
                theme::text(),
                width,
            );
            if let Some(line) = line {
                text_at(
                    ui,
                    pos2(x, r.center().y + 3.0),
                    line,
                    theme::regular(13.0),
                    theme::text_dim(),
                    width,
                );
            }
            named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand)
        }
    };
    if pick(&resp) {
        app.search_focused = false;
        app.actions
            .push(Action::OpenLink(link, ui.input(|i| i.modifiers.shift)));
    }
}

/// Whether a row of the dropdown is picked: on the main button's press, not its click, as the
/// text box loses its focus (hiding this) on the release first. A right-click picks nothing.
fn pick(resp: &egui::Response) -> bool {
    resp.clicked()
        || (resp.is_pointer_button_down_on() && resp.ctx.input(|i| i.pointer.primary_down()))
}

/// A row of the dropdown: a card's art and title, with `line` under it.
fn hit_row(ui: &mut Ui, item_radius: f32, c: &Card, line: &str, lit: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    let resp = named(resp, &c.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(
        ui.ctx(),
        resp.id.with("h"),
        resp.contains_pointer() || lit,
        0.1,
    );
    ui.painter()
        .rect_filled(r, item_radius, theme::glass(0.08 * h));
    let art = Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), Vec2::splat(40.0));
    let radius = if c.round {
        20.0
    } else {
        theme::thumb_radius().min(6.0)
    };
    paint_cover(ui, art, &c.thumbs, radius, 1.0);
    let x = art.right() + 12.0;
    let width = r.right() - x - 12.0;
    let explicit = matches!(&c.target, Target::Song(t) if t.explicit);
    widgets::title_at(
        ui,
        pos2(x, r.center().y - 19.0),
        &c.title,
        explicit,
        theme::semibold(14.5),
        theme::text(),
        width,
    );
    text_at(
        ui,
        pos2(x, r.center().y + 2.0),
        line,
        theme::regular(13.0),
        theme::text_dim(),
        width,
    );
    resp
}

/// Under the search terms, the songs, videos, artists and albums the typed words most
/// likely mean, with their art: a song or video plays, an artist or album opens. A right-click
/// opens the menu its card has.
fn suggested_hits(ui: &mut Ui, app: &mut App, follow: Option<usize>) {
    let hits = app.suggestions.2.clone();
    if hits.is_empty() {
        return;
    }
    let sl = &app.look().app.search_look;
    let item_radius = sl.item_radius;
    let first = app.suggestions.1.len();
    if first > 0 {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
        ui.painter().hline(
            r.x_range().shrink(12.0),
            r.center().y,
            egui::Stroke::new(1.0, theme::glass(0.08)),
        );
    }
    // Whether a pick from a row's menu opens a page or a dialog.
    let mut acted = None;
    for (j, c) in hits.into_iter().enumerate() {
        let resp = hit_row(
            ui,
            item_radius,
            &c,
            &hit_line(&c),
            app.suggest_sel == Some(first + j),
        );
        if follow == Some(first + j) {
            resp.scroll_to_me(None);
        }
        if pick(&resp) {
            app.suggestions = Default::default();
            app.search_focused = false;
            app.actions.push(Action::Open(c.target));
            break;
        }
        let liked = matches!(&c.target, Target::Song(t) if app.liked.contains(&t.id));
        let behavior = if matches!(c.target, Target::Song(_)) {
            egui::PopupCloseBehavior::CloseOnClickOutside
        } else {
            egui::PopupCloseBehavior::CloseOnClick
        };
        let before = app.actions.len();
        app.search_menu |= widgets::right_click_menu_above(&resp, behavior, |ui| {
            widgets::card_menu_contents(ui, &c, liked, None, &mut app.actions)
        })
        .is_some();
        if app.actions.len() > before {
            acted = Some(app.actions[before..].iter().any(|a| {
                matches!(
                    a,
                    Action::Open(_) | Action::Go(_) | Action::AddToPlaylist(_)
                )
            }));
        }
    }
    match acted {
        // As a pick from the list would.
        Some(true) => {
            app.suggestions = Default::default();
            app.search_focused = false;
            app.search_menu = false;
        }
        // The click on the menu was outside the box, which took its focus: the list stays.
        Some(false) => app.search_refocus = true,
        None => {}
    }
}

/// The line under a suggested row's title. Songs, videos and albums come with theirs
/// ("Song • Daft Punk • 401M plays"); an artist's gives only its audience.
fn hit_line(c: &crate::model::Card) -> String {
    match &c.target {
        Target::Artist(_) if c.subtitle.is_empty() || c.subtitle == "Artist" => {
            crate::tr!("ui-artist").to_string()
        }
        Target::Artist(_) => format!("{} • {}", crate::tr!("ui-artist"), c.subtitle),
        _ => c.subtitle.clone(),
    }
}

/// A suggestion with what's typed in bold and the rest dimmed, as on music.youtube.com.
fn suggestion_text(ui: &Ui, pos: Pos2, text: &str, typed: &str, width: f32) {
    let n = text
        .chars()
        .zip(typed.chars())
        .take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
        .count();
    let split = if n == typed.chars().count() {
        text.char_indices().nth(n).map_or(text.len(), |(i, _)| i)
    } else {
        0
    };
    let (bold, rest) = text.split_at(split);
    let mut job = egui::text::LayoutJob::default();
    job.append(
        bold,
        0.0,
        egui::TextFormat {
            font_id: theme::semibold(15.0),
            color: theme::text(),
            ..Default::default()
        },
    );
    job.append(
        rest,
        0.0,
        egui::TextFormat {
            font_id: theme::regular(15.0),
            color: theme::text_dim(),
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    let g = ui.fonts_mut(|f| f.layout_job(job));
    widgets::galley_tipped(ui, pos, g, theme::text(), text);
}

// ------------------------------------------------------------------ player bar

/// Where the floating bar is in its panel, `slot`: narrower than it in some themes.
pub fn floating_rect(look: &crate::preset::Preset, slot: Rect) -> Rect {
    match look.chrome.bar_max_px {
        Some(w) if slot.width() > w => {
            Rect::from_center_size(slot.center(), vec2(w, slot.height()))
        }
        _ => slot,
    }
}

/// Where the floating bar is beside a sidebar as tall as the window. `slot` is its panel
/// without the sidebar, `left` where the sidebar's panel leaves it to start.
pub fn floating_rect_beside(look: &crate::preset::Preset, slot: Rect, left: f32) -> Rect {
    let beside = floating_rect(look, slot.with_min_x(left));
    match look.chrome.bar_align {
        crate::preset::BarAlign::Content => beside,
        // No wider than it is beside the sidebar, so it only ever has to move right.
        crate::preset::BarAlign::Window => beside.translate(vec2(
            (slot.center().x - beside.width() / 2.0).max(left) - beside.left(),
            0.0,
        )),
    }
}

/// The floating bar, over the page. `slot`: its panel.
pub fn floating_bar(app: &mut App, ui: &mut Ui, slot: Rect, now: f64) {
    let look = app.look();
    let r = floating_rect(look, slot);
    let radius = look.chrome.bar_radius.min(r.height() / 2.0);
    // Takes the pointer from the page under it, also between the buttons.
    ui.interact(r, ui.scope_id().with("bar-back"), Sense::click());
    let [sy, sb, sa] = look.chrome.bar_shadow.unwrap_or([0.0, 24.0, 0.45]);
    widgets::soft_shadow(ui, r.translate(vec2(0.0, sy)), radius, sb, sa);
    let bar_alpha = look.app.bar_alpha.clamp(0.0, 1.0);
    let flat = flat_bar_color(app);
    let glass = look
        .app
        .glass
        .bar
        .filter(|_| crate::shader::glass_ready() && !theme::light() && flat.is_none());
    if let Some(g) = glass {
        crate::shader::frost(
            ui.painter(),
            r,
            crate::shader::Frost {
                look: g,
                radius,
                opacity: 1.0,
                fade: 0.0,
            },
        );
    }
    // With no real blur: the art's colour through it, what a blur of the page would show.
    let fill = if glass.is_some() {
        bar_fill(flat, look, bar_alpha)
    } else {
        bar_fill(flat, look, (bar_alpha + 0.07).min(1.0))
    };
    let fill = match look.chrome.bar_np_alpha.filter(|_| app.np_open) {
        Some(a) => theme::shade(a),
        None => fill,
    };
    ui.painter().rect_filled(r, radius, fill);
    let edge = look
        .chrome
        .bar_border_alpha
        .unwrap_or(if look.app.bar_border { 0.14 } else { 0.08 });
    if !(look.chrome.bar_np_no_edge && app.np_open) {
        let c = crate::preset::colour(&look.chrome.bar_edge_color)
            .map_or(theme::glass(edge), |c| theme::with_alpha(c, edge));
        ui.painter().rect_stroke(
            r,
            radius,
            egui::Stroke::new(1.0, c),
            egui::StrokeKind::Inside,
        );
    }
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(r));
    bar.set_clip_rect(r);
    player_bar(app, &mut bar, now);
}

/// What's off normal, as the tooltip lists it: "1.25×", "+2 semitones", "Reverb 40%",
/// "Bass +30%".
pub(super) fn tempo_parts(t: Tempo) -> impl Iterator<Item = String> {
    use super::pages as p;
    [
        ((t.speed - 1.0).abs() > 0.001).then(|| p::times(t.speed)),
        (t.transpose != 0).then(|| {
            crate::tr!(
                "player-pitch-semitones",
                pitch = p::semitones(t.transpose),
                count = t.transpose.abs()
            )
        }),
        (t.reverb > 0).then(|| crate::tr!("player-reverb-amount", percent = t.reverb)),
        (t.bass > 0).then(|| crate::tr!("player-bass-amount", percent = t.bass)),
    ]
    .into_iter()
    .flatten()
}

/// The player bar's speed button: an icon, lit (with the dot under it) when the speed,
/// pitch, reverb or bass isn't normal, and its tooltip says what's set. The dot is a short bar
/// while the song plays with a sound of its own. Opens sliders for them.
fn tempo_button(
    app: &mut App,
    ui: &mut Ui,
    r: Rect,
    size: f32,
    rest: f32,
    accent: Color32,
    dot_floor: f32,
) {
    let jam = app.jam.active();
    let unused = super::pages::tempo_unused(jam, app.phone_plays());
    let changed = unused.is_none() && app.tempo_changed();
    let remembered = app.song_sound.is_own();
    // In a jam the song's equalizer is still heard.
    let own = remembered && !app.phone_plays();
    let name = crate::tr!("settings-playback-speed");
    let resp = named(
        ui.interact(r, ui.scope_id().with("tempo"), Sense::click()),
        name,
    )
    .on_hover_ui(|ui| {
        if changed {
            let details = tempo_parts(app.sound().tempo)
                .collect::<Vec<_>>()
                .join(" · ");
            ui.label(crate::tr!(
                "player-speed-pitch-details",
                name = name,
                details = details
            ));
        } else {
            ui.label(name);
        }
        if own {
            ui.label(
                egui::RichText::new(crate::tr!("player-sound-saved")).color(theme::text_dim()),
            );
        }
    })
    .on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    if h > 0.0 {
        ui.painter()
            .rect_filled(r, r.height() / 2.0, theme::glass(0.10 * h));
    }
    widgets::focus_ring(ui, &resp, r, r.height() / 2.0);
    let color = theme::with_alpha(
        if changed || own {
            theme::text()
        } else {
            theme::lerp_color(theme::text_dim(), theme::text(), h)
        },
        rest,
    );
    super::vector::lucide(
        ui,
        super::vector::SLIDERS_HORIZONTAL,
        r.center(),
        size,
        color,
    );
    let wide = theme::anim_bool(ui.ctx(), resp.id.with("own"), own, 0.2);
    if changed || own {
        let dot = Rect::from_center_size(
            pos2(r.center().x, (r.bottom() + 3.0).min(dot_floor)),
            vec2(4.0 + 8.0 * wide, 4.0),
        );
        ui.painter().rect_filled(dot, 2.0, accent);
    }
    // A small card over the button: ready-made sounds, then a slider for each thing they set.
    let popup = widgets::menu_popup(&resp)
        .align(egui::RectAlign::TOP_END)
        .align_alternatives(&[egui::RectAlign::BOTTOM_END]);
    popup
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            use super::pages as p;
            use crate::audio::reverb::RoomSize;
            use crate::audio::tempo::{MAX_SEMITONES, MAX_SPEED, MIN_SPEED};
            let back = crate::tr!("ui-back-normal");
            widgets::menu_body(
                ui,
                card_width(
                    ui,
                    &[
                        &Vibe::ALL.map(Vibe::label)[..2],
                        &Vibe::ALL.map(Vibe::label)[2..],
                        &RoomSize::ALL.map(RoomSize::label),
                        &[back],
                    ],
                ),
            );
            ui.add_space(CARD_PAD);
            if let Some(why) = unused {
                ui.horizontal(|ui| {
                    ui.add_space(CARD_PAD);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(why)
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(6.0);
            }
            ui.add_enabled_ui(unused.is_none(), |ui| {
                let now = app.sound().tempo;
                for pair in Vibe::ALL.chunks(2) {
                    card_chips(
                        ui,
                        pair,
                        |v| (v.label(), v.tempo(now) == now),
                        |v| app.set_tempo(v.tempo(now)),
                    );
                    // As far apart as the chips beside each other.
                    ui.add_space(CARD_GAP - ui.spacing().item_spacing.y);
                }
                ui.add_space(4.0);
                tempo_slider(
                    ui,
                    crate::tr!("settings-speed"),
                    &p::times(if jam { 1.0 } else { app.speed }),
                    &mut app.speed,
                    (MIN_SPEED, MAX_SPEED, 0.05),
                    1.0,
                );
                let mut transpose = app.transpose as f32;
                let max = MAX_SEMITONES as f32;
                tempo_slider(
                    ui,
                    crate::tr!("settings-transpose"),
                    &p::semitones(app.transpose),
                    &mut transpose,
                    (-max, max, 1.0),
                    0.0,
                );
                app.transpose = transpose.round() as i32;
                let mut bass = app.bass as f32;
                tempo_slider(
                    ui,
                    crate::tr!("settings-eq-bass-boost"),
                    &p::effect_amount(app.bass),
                    &mut bass,
                    (0.0, 100.0, 5.0),
                    0.0,
                );
                app.bass = bass.round() as u8;
                let mut reverb = app.reverb as f32;
                tempo_slider(
                    ui,
                    crate::tr!("settings-reverb"),
                    &p::effect_amount(app.reverb),
                    &mut reverb,
                    (0.0, 100.0, 5.0),
                    0.0,
                );
                app.reverb = reverb.round() as u8;
                let now = app.reverb_room;
                card_chips(
                    ui,
                    &RoomSize::ALL,
                    |room| (room.label(), room == now),
                    |room| app.reverb_room = room,
                );
                ui.add_space(8.0);
                let (line, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(
                    line.shrink2(vec2(CARD_PAD, 0.0)),
                    0.0,
                    theme::glass_panel(0.08),
                );
                ui.add_space(2.0);
                ui.add_enabled_ui(app.current().is_some(), |ui| {
                    let mut on = remembered;
                    if card_switch(ui, &mut on, crate::tr!("player-remember-song")).changed() {
                        app.set_song_remembered(on);
                    }
                });
                // Always there, so the card keeps its size while the sliders move.
                let normal = !app.tempo_changed();
                ui.add_enabled_ui(!normal, |ui| {
                    if normal {
                        ui.multiply_opacity(0.4);
                    }
                    let mut reset = false;
                    card_chips(ui, &[()], |()| (back, false), |()| reset = true);
                    if reset {
                        app.set_tempo(app.sound().tempo.normal());
                        ui.close();
                    }
                });
            });
            ui.add_space(CARD_PAD);
        });
}

/// The speed card's room on each side, inside the menu's own: everything in it starts and
/// ends there.
const CARD_PAD: f32 = 10.0;
/// Between chips, beside each other and in rows.
const CARD_GAP: f32 = 6.0;

/// How wide the speed card is for these rows of chips: with each row's chips alike as long as
/// that's not too wide, else wide enough for their labels.
fn card_width(ui: &Ui, rows: &[&[&str]]) -> f32 {
    let need = |row: &&[&str]| {
        let widths: Vec<f32> = row
            .iter()
            .map(|label| widgets::chip_width(ui, label))
            .collect();
        let around = CARD_GAP * (row.len() - 1) as f32 + CARD_PAD * 2.0;
        let alike = widths.iter().copied().fold(0.0, f32::max) * row.len() as f32 + around;
        if alike <= 300.0 {
            alike
        } else {
            widths.iter().sum::<f32>() + around
        }
    };
    rows.iter().map(need).fold(248.0, f32::max).ceil()
}

/// A row's `room` shared out: alike, but for the ones whose label `needs` more than that.
fn share_out(needs: &[f32], room: f32) -> Vec<f32> {
    let mut wide = vec![false; needs.len()];
    loop {
        let taken: f32 = needs
            .iter()
            .zip(&wide)
            .filter(|(_, w)| **w)
            .map(|(n, _)| n)
            .sum();
        let each = (room - taken) / wide.iter().filter(|w| !**w).count().max(1) as f32;
        match (0..needs.len()).find(|&i| !wide[i] && needs[i] > each + 0.01) {
            Some(i) => wide[i] = true,
            None => {
                return needs
                    .iter()
                    .zip(wide)
                    .map(|(n, w)| if w { *n } else { each })
                    .collect();
            }
        }
    }
}

/// A row of the speed card's chips, as wide together as the sliders: `look` is one's label
/// and whether it's the one set.
fn card_chips<T: Copy>(
    ui: &mut Ui,
    all: &[T],
    look: impl Fn(T) -> (&'static str, bool),
    mut pick: impl FnMut(T),
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(CARD_PAD);
        let needs: Vec<f32> = all
            .iter()
            .map(|&one| widgets::chip_width(ui, look(one).0))
            .collect();
        let room = ui.available_width() - CARD_PAD - CARD_GAP * (all.len() - 1) as f32;
        for (i, (&one, width)) in all.iter().zip(share_out(&needs, room)).enumerate() {
            if i > 0 {
                ui.add_space(CARD_GAP);
            }
            let (label, on) = look(one);
            if widgets::chip_at_least(ui, label, on, width).clicked() {
                pick(one);
            }
        }
    });
}

/// A switch of the speed card's, laid out as its sliders are: the name where theirs start,
/// the switch where they end.
fn card_switch(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    const SWITCH: f32 = 32.0;
    let text = ui.painter().layout(
        label.to_owned(),
        theme::semibold(13.5),
        theme::text(),
        ui.available_width() - CARD_PAD * 2.0 - SWITCH - 10.0,
    );
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), (text.size().y + 16.0).max(34.0)),
        Sense::click(),
    );
    let mut resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), value, label)
    });
    let row = rect.shrink2(vec2(CARD_PAD, 0.0));
    let at = Rect::from_center_size(
        pos2(row.right() - SWITCH / 2.0, row.center().y),
        vec2(SWITCH, 18.0),
    );
    super::pages::paint_switch(ui, &resp, at, value);
    widgets::focus_ring(ui, &resp, at.expand(2.0), 11.0);
    ui.painter().galley(
        pos2(row.left(), row.center().y - text.size().y / 2.0),
        text,
        theme::text(),
    );
    resp
}

/// One of the speed card's sliders: its name and value over it.
fn tempo_slider(
    ui: &mut Ui,
    name: &str,
    value: &str,
    v: &mut f32,
    range: (f32, f32, f32),
    home: f32,
) {
    let pad = CARD_PAD;
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.label(
            egui::RichText::new(name)
                .font(theme::semibold(13.5))
                .color(theme::text()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(pad);
            ui.label(
                egui::RichText::new(value)
                    .font(theme::regular(13.0))
                    .color(theme::text_dim()),
            );
        });
    });
    ui.horizontal(|ui| {
        ui.add_space(pad - 8.0);
        super::pages::slider_track(
            ui,
            v,
            range,
            Some(home),
            ui.available_width() - pad + 8.0,
            name,
        );
    });
}

/// How far above the player bar's progress line, along its top edge, a press still grabs it.
const SEEK_LIP: f32 = 6.0;
/// How high YouTube's "Most replayed" graph rises over the progress line, shown in full.
const HEAT_H: f32 = 36.0;
/// How much of the song's shape can be clicked before it's pointed at: what now playing
/// leaves empty at its bottom edge.
const WAVE_GRAB: f32 = 20.0;
/// How long Alt is held on its own before the graph shows: not for a quick Alt+Tab.
const ALT_WAIT: f64 = 0.25;

/// Whether Alt has been held on its own a moment, in the focused window. A key with it
/// makes it a shortcut (Alt+Left goes back): nothing shows until it's let go. A click
/// doesn't, so the graph it shows can be clicked to seek.
pub(super) fn alt_alone(ctx: &egui::Context) -> bool {
    // Alt itself comes as a key too (`AltLeft`), held down: not another one. A key counts
    // even when it went down and up within one frame (a quick Alt+Left).
    let not_alt = |k: &egui::Key| !matches!(k, egui::Key::AltLeft | egui::Key::AltRight);
    let (down, other, now) = ctx.input(|i| {
        let m = i.modifiers;
        let key = i.keys_down.iter().any(not_alt)
            || i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Key { key, pressed: true, .. } if not_alt(key)));
        (
            i.focused && m.alt,
            m.ctrl || m.shift || m.command || m.mac_cmd || key,
            i.time,
        )
    });
    let id = egui::Id::unique("alt-alone-since");
    // When it went down, or never (infinity) once it was used with something else.
    let since = ctx.data_mut(|d| {
        let since = d.get_temp_mut_or_default::<Option<f64>>(id);
        *since = match (down, other) {
            (false, _) => None,
            (true, true) => Some(f64::INFINITY),
            (true, false) => Some(since.unwrap_or(now)),
        };
        *since
    });
    let Some(since) = since else { return false };
    let left = ALT_WAIT - (now - since);
    if left > 0.0 && since.is_finite() {
        ctx.request_repaint_after_secs(left as f32);
    }
    left <= 0.0
}

/// YouTube's "Most replayed" graph over the progress `line`, `shown` of the way up: at
/// rest (0), nothing at all. Played up to x `played`.
fn paint_heat(
    p: &egui::Painter,
    heat: &crate::heatmap::Heatmap,
    line: Rect,
    played: f32,
    shown: f32,
    played_c: Color32,
) {
    let base = line.top();
    let t_at = |x: f32| (x - line.left()) / line.width();
    let y_at = |t: f32| base - (3.0 + (HEAT_H - 3.0) * heat.at(t)) * shown;
    // A theme's inset can leave no line at all (or one turned inside out).
    if line.width() < 1.0 {
        return;
    }
    let rest_c = theme::text();
    let played = played.clamp(line.left(), line.right());
    if shown > 0.0 {
        // A shade behind it, so it reads over whatever is under it.
        let shade = Rect::from_x_y_ranges(line.x_range(), base - (HEAT_H + 20.0) * shown..=base);
        smooth_vgradient(
            p,
            shade,
            Color32::TRANSPARENT,
            theme::with_alpha(theme::bg(), 0.92 * shown),
        );
        // Filled down to the line, fading toward it: what's played in the line's colour.
        let mut fill = egui::Mesh::default();
        let mut crests = Vec::new();
        for (x0, x1, c, top_a, bottom_a) in [
            (line.left(), played, played_c, 0.75, 0.15),
            (played, line.right(), rest_c, 0.4, 0.08),
        ] {
            if x1 - x0 < 0.5 {
                continue;
            }
            let n = ((x1 - x0) / 2.0).ceil() as usize;
            let mut crest = Vec::with_capacity(n + 1);
            for i in 0..=n {
                let x = egui::lerp(x0..=x1, i as f32 / n as f32);
                let top = pos2(x, y_at(t_at(x)));
                crest.push(top);
                let k = fill.vertices.len() as u32;
                fill.colored_vertex(top, theme::with_alpha(c, top_a * shown));
                fill.colored_vertex(pos2(x, base), theme::with_alpha(c, bottom_a * shown));
                if i > 0 {
                    fill.add_triangle(k - 2, k - 1, k);
                    fill.add_triangle(k - 1, k + 1, k);
                }
            }
            crests.push((crest, c));
        }
        p.add(fill);
        // Its edge, with a soft glow under it.
        for (crest, c) in crests {
            p.add(egui::Shape::line(
                crest.clone(),
                egui::Stroke::new(5.0, theme::with_alpha(c, 0.12 * shown)),
            ));
            p.add(egui::Shape::line(
                crest,
                egui::Stroke::new(2.0, theme::with_alpha(c, shown)),
            ));
        }
        // The most replayed part: a dot on the graph's edge, fading in and out with it, so
        // none is left on the line once the graph is down.
        if let Some(peak) = heat.peak {
            let x = egui::lerp(line.x_range(), peak);
            let at = pos2(x, y_at(peak));
            let c = if x <= played { played_c } else { rest_c };
            let r = egui::lerp(2.5..=3.5, shown);
            p.circle_filled(at, r + 1.0, theme::with_alpha(theme::bg(), 0.9 * shown));
            p.circle_filled(at, r, theme::with_alpha(c, shown));
        }
    }
}

/// How far in from its sides a bar rounded by `radius` starts, `depth` in from its edge.
pub(super) fn corner_inset(radius: f32, depth: f32) -> f32 {
    let up = (radius - depth).max(0.0);
    radius - (radius * radius - up * up).max(0.0).sqrt()
}

/// The part `r` of a line along the edge of a `bar` rounded by `radius`: the bar's own shape,
/// cut to it, so it ends as the corners curve away.
pub(super) fn edge_line(p: &egui::Painter, bar: Rect, radius: f32, r: Rect, color: Color32) {
    p.with_clip_rect(r).rect_filled(bar, radius, color);
}

/// [`hgradient`] over the part `r` of such a line. In the corners it's thin slices, each of one
/// colour: a gradient's rectangle would stick out of them.
fn edge_gradient(
    p: &egui::Painter,
    bar: Rect,
    radius: f32,
    r: Rect,
    left: Color32,
    right: Color32,
) {
    const SLICE: f32 = 2.0;
    let at = |x: f32| theme::lerp_color(left, right, (x - r.left()) / r.width());
    let (from, to) = (bar.left() + radius, bar.right() - radius);
    let straight = r
        .with_min_x(r.left().max(from))
        .with_max_x(r.right().min(to));
    if straight.width() > 0.0 {
        hgradient(p, straight, at(straight.left()), at(straight.right()));
    }
    for (mut x, end) in [
        (r.left(), r.right().min(from)),
        (r.left().max(to), r.right()),
    ] {
        while x < end {
            let next = (x + SLICE).min(end);
            edge_line(
                p,
                bar,
                radius,
                r.with_min_x(x).with_max_x(next),
                at((x + next) / 2.0),
            );
            x = next;
        }
    }
}

pub fn player_bar(app: &mut App, ui: &mut Ui, now: f64) {
    let full = ui.max_rect();
    // A click on the bar's empty space opens Now playing, or closes it, as on the website.
    // Registered first, so everything on the bar keeps its own clicks.
    let bar_space = ui.interact(full, ui.scope_id().with("bar-np"), Sense::click());
    if bar_space.clicked() {
        app.actions.push(Action::OpenNowPlaying(!app.np_open));
    }
    // A finger swiping up the bar opens it too, and down closes it.
    super::bar_swipe::swipe(app, ui.ctx(), full, "bar", None);
    let look = app.look();
    let (progress_px, progress_r, progress_thumb) = (
        look.chrome.progress_px,
        look.chrome.progress_radius,
        look.chrome.progress_thumb,
    );
    // A floating bar is rounded (as `floating_bar` draws it). The progress line along its edge
    // follows the corners, from where they leave room for it at its thickest. A theme that keeps
    // the line off the bar's sides has it straight, and clear of the corners too.
    let rounded = (look.chrome.player_bar == crate::preset::PlayerBar::Floating)
        .then(|| look.chrome.bar_radius.min(full.height() / 2.0));
    let corners = rounded.filter(|_| {
        look.chrome.progress_inset <= 0.0
            && look.chrome.progress_at != crate::preset::ProgressAt::AboveTransport
    });
    let thickest = progress_px + if progress_thumb { 2.0 } else { 0.0 };
    let inset = match corners {
        Some(r) => corner_inset(r, thickest),
        None => rounded.unwrap_or(0.0).max(look.chrome.progress_inset),
    };
    let track_rect = full.shrink2(vec2(inset, 0.0));
    let at_bottom = look.chrome.progress_at == crate::preset::ProgressAt::Bottom;
    let progress_color = crate::preset::paint(&look.chrome.progress_color, app.accent_color());
    let progress_color = if look.chrome.progress_color == "white" {
        theme::text()
    } else {
        progress_color
    };
    // A fill meant for a dark bar has to show on a light one: at least 3:1 on its track.
    let progress_track = theme::over(theme::glass(look.chrome.progress_track), theme::bg());
    let readable = |c: Color32| {
        if theme::light() {
            theme::deepen(c, progress_track, 3.0)
        } else {
            c
        }
    };
    let progress_color = theme::with_alpha(readable(progress_color), look.chrome.progress_alpha);
    let chrome = &look.chrome;
    if chrome.bar_tint.len() >= 2 && chrome.bar_tint_alpha > 0.0 && !theme::light() {
        let stops = chrome.bar_tint.len();
        for i in 0..stops - 1 {
            let at = |k: usize| {
                theme::with_alpha(
                    crate::preset::paint(&chrome.bar_tint[k], app.accent_color()),
                    chrome.bar_tint_alpha,
                )
            };
            let seg = Rect::from_min_max(
                pos2(
                    egui::lerp(full.x_range(), i as f32 / (stops - 1) as f32),
                    full.top(),
                ),
                pos2(
                    egui::lerp(full.x_range(), (i + 1) as f32 / (stops - 1) as f32),
                    full.bottom(),
                ),
            );
            hgradient(ui.painter(), seg, at(i), at(i + 1));
        }
    }
    if chrome.player_bar != crate::preset::PlayerBar::Floating {
        if chrome.bar_edge_top
            && chrome.bar_border_alpha.is_some()
            && (chrome.bar_np_border || !app.np_open)
        {
            let a = chrome.bar_border_alpha.unwrap_or(0.1);
            let c = crate::preset::colour(&chrome.bar_edge_color)
                .map_or(theme::glass(a), |c| theme::with_alpha(c, a));
            ui.painter()
                .hline(full.x_range(), full.top() + 0.5, egui::Stroke::new(1.0, c));
        }
        if let Some([px, a]) = chrome.bar_docked_shadow.filter(|_| !app.np_open) {
            let p = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                egui::Id::unique("bar-shadow"),
            ));
            vgradient(
                &p,
                Rect::from_min_max(
                    pos2(full.left(), full.top() - px),
                    pos2(full.right(), full.top()),
                ),
                Color32::TRANSPARENT,
                theme::shade(a),
            );
        }
    }
    let status = app.audio.status.clone();
    let track = app.current().cloned();
    let playing = app.playing();
    let live = app.is_live();
    let total = if live {
        0.0
    } else {
        status
            .duration()
            .map(|d| d.as_secs_f32())
            .or(track.as_ref().and_then(|t| t.duration).map(|d| d as f32))
            .unwrap_or(0.0)
    };
    let pos = app
        .seek_drag
        .unwrap_or(status.position_smooth().as_secs_f32())
        .min(total.max(0.0));

    // The cover showing through the bar while now playing is closed, under the progress line.
    // Its blurred colours: the picture itself, stretched across a thin bar, is an unreadable crop.
    if chrome.bar_cover_alpha > 0.0
        && !app.np_open
        && track.is_some()
        && let Some(bg) = app.bg.as_ref()
    {
        let b = &look.background;
        let screen = ui.ctx().content_rect();
        bg.paint(
            &ui.painter().with_clip_rect(full),
            screen,
            crate::shader::Params {
                time: 0.0,
                blend: app.art_blend,
                intensity: 0.0,
                saturation: b.saturation,
                dim: chrome.bar_cover_alpha,
                dim_prev: chrome.bar_cover_alpha,
                scale: b.scale,
                contrast: 1.0,
                dither: b.dither,
                rotate: 0.0,
                alpha: 1.0,
            },
        );
    }

    // Progress line along the top edge; thickens with a knob on hover.
    let above = look.chrome.progress_at == crate::preset::ProgressAt::AboveTransport;
    // Over the transport, as wide as a third of the bar.
    let track_rect = if above {
        Rect::from_center_size(
            pos2(
                full.center().x
                    + look.chrome.transport_shift
                    + look.chrome.transport_shift_frac * full.width(),
                track_rect.center().y,
            ),
            vec2(
                look.chrome
                    .progress_width_frac
                    .map_or((full.width() * 0.34).clamp(220.0, 520.0), |f| {
                        (full.width() * f).max(160.0)
                    }),
                track_rect.height(),
            ),
        )
    } else {
        track_rect
    };
    // The time sits over the line, the line coming down to make room.
    let time_over = above && look.chrome.time_at == crate::preset::TimeAt::AboveProgress;
    let edge_y = if time_over {
        track_rect.top() + 24.0
    } else if above {
        track_rect.top() + 7.0
    } else if at_bottom {
        track_rect.bottom() - progress_px
    } else {
        track_rect.top()
    };
    // The bar's clip would cut a target centred on a line along its edge: those grow inward.
    // One that follows the corners takes clicks to the bar's sides: the song's start and end.
    let hit_x = if corners.is_some() {
        full.x_range()
    } else {
        track_rect.x_range()
    };
    let bar_hit = if above {
        Rect::from_min_size(
            pos2(track_rect.left(), edge_y - 6.0),
            vec2(track_rect.width(), 14.0),
        )
    } else if at_bottom {
        Rect::from_x_y_ranges(hit_x, full.bottom() - 14.0..=full.bottom())
    } else {
        Rect::from_x_y_ranges(hit_x, edge_y..=edge_y + 14.0)
    };
    let resp = ui.interact(
        bar_hit,
        ui.scope_id().with("progress"),
        Sense::click_and_drag(),
    );
    let resp = if total > 0.0 {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    resp.widget_info(|| egui::WidgetInfo::slider(total > 0.0, pos as f64, crate::tr!("ui-seek")));
    // Right-click: A-B repeat, from or to the point clicked.
    super::ab_loop::loop_menu(app, ui, &resp, track_rect, total, pos);
    // A knob shown all the time sticks out of the bar, past the clip that cuts the line's
    // target: it gets a target of its own, above now playing and under menus. Not where the
    // narrow window's queue floats over it.
    let knob_size = chrome
        .progress_thumb_pill
        .map_or(Vec2::splat(2.0 * chrome.progress_thumb_px), |[w, h]| {
            vec2(w, h)
        });
    // At either end of a line that follows the corners, it stays within the bar's sides, and
    // its middle within the curve.
    let knob_x = |x: f32| {
        corners.map_or(x, |r| {
            let least = corner_inset(r, thickest / 2.0).max(knob_size.x / 2.0);
            x.max(full.left() + least).min(full.right() - least)
        })
    };
    let knob_at = pos2(
        knob_x(
            track_rect.left() + track_rect.width() * if total > 0.0 { pos / total } else { 0.0 },
        ),
        edge_y + progress_px / 2.0,
    );
    let knob_rect = Rect::from_center_size(knob_at, knob_size);
    // Nor once the bar has slid away (`nowplaying::tuck_bar`): half of it would stay in sight.
    let always = progress_thumb
        && app.seek_knob_always
        && total > 0.0
        && app.bar_away < 1.0
        && !app.queue_float.is_some_and(|q| q.intersects(knob_rect));
    let knob_resp = always.then(|| {
        let knob = egui::Area::new(ui.scope_id().with("seek-knob-hit"))
            .order(egui::Order::Middle)
            .constrain(false)
            .fixed_pos(knob_rect.min)
            .show(ui.ctx(), |ui| {
                ui.allocate_rect(knob_rect, Sense::click_and_drag())
            });
        ui.ctx().move_to_top(knob.response.layer_id);
        knob.inner.on_hover_cursor(egui::CursorIcon::PointingHand)
    });
    // A line along the bar's top edge can be grabbed from a little above it too, over the
    // page: aimed at, a thin line is easy to miss on that side. Its own target, as the knob's.
    // Neither is kept on screen: egui would move the area up to fit its first guess at a size,
    // and it would go on covering the page that far above (see `widgets::pointer_on`).
    // YouTube's "Most replayed" graph, risen over a line along the top edge with Alt held over
    // the bar. Shown, it's part of the strip above the line: pointed at, it stays up, and a
    // click on it seeks there.
    let heat = (!above && !at_bottom && total > 0.0)
        .then(|| app.heatmap(total).cloned())
        .flatten();
    let heat_id = ui.scope_id().with("heat-shown");
    // The song's shape stands over the same line in now playing, and elsewhere rises while
    // it's pointed at (Settings › Appearance).
    let wave = (!above && !at_bottom && total > 0.0)
        .then(|| app.waveform(total).cloned())
        .flatten();
    let heat_was = if heat.is_some() || wave.is_some() {
        ui.ctx().data(|d| d.get_temp::<f32>(heat_id)).unwrap_or(0.0)
    } else {
        0.0
    };
    let lip = Rect::from_min_max(
        pos2(track_rect.left(), edge_y - SEEK_LIP.max(HEAT_H * heat_was)),
        pos2(track_rect.right(), edge_y),
    );
    let lip_resp = (!above && !at_bottom && total > 0.0).then(|| {
        let area = egui::Area::new(ui.scope_id().with("seek-lip-hit"))
            .order(egui::Order::Middle)
            .constrain(false)
            .fixed_pos(lip.min)
            .show(ui.ctx(), |ui| {
                ui.allocate_rect(lip, Sense::click_and_drag())
            });
        // Kept above what can be over the page there, or it would take the press: now playing
        // (the bar has a layer of its own over it then, kept above the sheet), or the narrow
        // window's floating queue, whose bottom edge is empty padding above the bar.
        if ui.layer_id().order == egui::Order::Middle {
            ui.ctx()
                .set_sublayer(super::nowplaying::layer(), area.response.layer_id);
        } else if app.queue_float.is_some() {
            ui.ctx()
                .set_sublayer(super::queue_float_layer(), area.response.layer_id);
        }
        area.inner.on_hover_cursor(egui::CursorIcon::PointingHand)
    });
    // The targets on their layers, as one.
    let any = |f: fn(&egui::Response) -> bool| {
        f(&resp) || knob_resp.as_ref().is_some_and(f) || lip_resp.as_ref().is_some_and(f)
    };
    let at = |f: fn(&egui::Response) -> Option<egui::Pos2>| {
        f(&resp)
            .or_else(|| knob_resp.as_ref().and_then(f))
            .or_else(|| lip_resp.as_ref().and_then(f))
    };
    // A bar button can sit over the line's target (apple-music-v3's transport, over a line
    // along the bottom). It takes the click, but egui calls the target under it hovered too, as
    // what a drag from there would move: the time tip came up over Next. Not pointed at then.
    let covered = ui.ctx().viewport(|v| {
        v.hits
            .click
            .is_some_and(|w| w.layer_id == resp.layer_id && w.id != resp.id)
    });
    let pointed = [
        (!covered).then_some(&resp),
        knob_resp.as_ref(),
        lip_resp.as_ref(),
    ];
    // Pointed at, the wheel seeks (see `seek_wheel`).
    if !covered {
        app.seek_wheel.hover(&resp);
    }
    if let Some(k) = &knob_resp {
        app.seek_wheel.hover(k);
        // Right on the knob, the same menu as on the line.
        super::ab_loop::loop_menu(app, ui, k, track_rect, total, pos);
    }
    if let Some(l) = &lip_resp {
        app.seek_wheel.hover(l);
        super::ab_loop::loop_menu(app, ui, l, track_rect, total, pos);
    }
    let h = theme::anim_bool(
        ui.ctx(),
        "progress-h",
        pointed.iter().flatten().any(|r| r.hovered()) || any(egui::Response::dragged),
        0.15,
    );
    // Alt over the bar brings it up; then pointing anywhere in it or the bar keeps it, Alt
    // let go or not.
    let open_id = ui.scope_id().with("heat-open");
    let on_bar = pointed.iter().flatten().any(|r| r.hovered())
        || any(egui::Response::dragged)
        || ui.rect_contains_pointer(full);
    let was_open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(open_id))
        .unwrap_or(false);
    // Asked every frame: it keeps track of when Alt went down.
    let alt = alt_alone(ui.ctx());
    let open = heat.is_some() && on_bar && (was_open || alt);
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    let heat_shown = if heat.is_some() {
        theme::anim_bool(ui.ctx(), "heat-shown", open, 0.2)
    } else {
        0.0
    };
    // It goes down as the bar leaves (`nowplaying::tuck_bar`), or it would stand there alone.
    let wave_open = wave.is_some()
        && !open
        && app.bar_away <= 0.0
        && (app.np_open
            || pointed.iter().flatten().any(|r| r.hovered())
            || any(egui::Response::dragged));
    let wave_shown = if wave.is_some() {
        theme::anim_bool(ui.ctx(), "wave-shown", wave_open, 0.2)
    } else {
        0.0
    };
    // How far up either of them is, and how much of that takes the pointer: in now playing
    // the shape is always up, and not pointed at it leaves the page's last row its clicks.
    let risen = heat_shown.max(wave_shown);
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            heat_id,
            heat_shown.max(wave_shown * h.max(WAVE_GRAB / HEAT_H)),
        )
    });
    let thick = progress_px + if progress_thumb { 2.0 * h } else { 0.0 };
    // Along the bottom edge it thickens upward, staying inside the bar.
    let line_y = if at_bottom {
        edge_y - (thick - progress_px)
    } else {
        edge_y
    };
    let line = Rect::from_min_size(
        pos2(track_rect.left(), line_y),
        vec2(track_rect.width(), thick),
    );
    match corners {
        Some(r) => edge_line(
            ui.painter(),
            full,
            r,
            line,
            theme::glass(chrome.progress_track),
        ),
        None => {
            ui.painter()
                .rect_filled(line, progress_r, theme::glass(chrome.progress_track));
        }
    }
    let frac = if total > 0.0 { pos / total } else { 0.0 };
    let filled = Rect::from_min_size(line.min, vec2(line.width() * frac, thick));
    if chrome.progress_gradient.len() >= 2 {
        // Stops along the whole bar, cut off at the position: four vertices a stop.
        let stops = chrome.progress_gradient.len();
        let at = |i: usize| {
            readable(crate::preset::paint(
                &chrome.progress_gradient[i],
                app.accent_color(),
            ))
        };
        for i in 0..stops - 1 {
            let (a, b) = (
                i as f32 / (stops - 1) as f32,
                (i + 1) as f32 / (stops - 1) as f32,
            );
            if a >= frac {
                break;
            }
            let end = b.min(frac);
            let seg = Rect::from_min_max(
                pos2(line.left() + line.width() * a, line.top()),
                pos2(line.left() + line.width() * end, line.bottom()),
            );
            let to = theme::lerp_color(at(i), at(i + 1), (end - a) / (b - a));
            match corners {
                Some(r) => edge_gradient(ui.painter(), full, r, seg, at(i), to),
                None => hgradient(ui.painter(), seg, at(i), to),
            }
        }
    } else if let Some(r) = corners {
        // The end of what's played keeps the line's own rounding, between the corners.
        let round = progress_r.min(thick / 2.0);
        let round = if filled.right() - 2.0 * round >= full.left() + r
            && filled.right() <= full.right() - r
        {
            round
        } else {
            0.0
        };
        let cut = filled.right() - round;
        edge_line(
            ui.painter(),
            full,
            r,
            filled.with_max_x(cut),
            progress_color,
        );
        if round > 0.0 {
            ui.painter()
                .with_clip_rect(filled.with_min_x(cut))
                .rect_filled(filled.with_min_x(cut - round), round, progress_color);
        }
    } else {
        ui.painter().rect_filled(filled, progress_r, progress_color);
    }
    super::ab_loop::paint_loop_within(
        app,
        ui,
        line,
        total,
        pos,
        progress_r,
        theme::text(),
        corners.map(|r| (full, r)),
    );
    if let Some(heat) = &heat {
        // Over the page and now playing, as the knob (drawn after it, on top).
        let over = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            ui.scope_id().with("seek-knob"),
        ));
        paint_heat(
            &over,
            heat,
            line,
            filled.right(),
            heat_shown,
            progress_color,
        );
    }
    if let Some(wave) = wave.filter(|_| wave_shown > 0.0) {
        let over = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            ui.scope_id().with("seek-knob"),
        ));
        let tall = Rect::from_x_y_ranges(
            line.x_range(),
            line.top() - 2.0 - (HEAT_H - 2.0) * wave_shown..=line.top() - 2.0,
        );
        smooth_vgradient(
            &over,
            tall.with_min_y(line.top() - (HEAT_H + 20.0) * wave_shown)
                .with_max_y(line.top()),
            Color32::TRANSPARENT,
            theme::with_alpha(theme::bg(), 0.92 * wave_shown),
        );
        widgets::paint_wave(
            &over,
            &wave,
            tall,
            egui::Align::Max,
            filled.right(),
            (progress_color, theme::with_alpha(theme::text(), 0.45)),
            wave_shown,
        );
    }
    if (h > 0.0 || always) && total > 0.0 {
        if progress_thumb {
            // It sticks out above the bar, over now playing (a higher layer than the bar), so
            // it goes on a layer above both and outside the bar's clip, still under menus.
            let over = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                ui.scope_id().with("seek-knob"),
            ));
            let k = if always { 1.0 } else { h };
            let knob = pos2(knob_x(filled.right()), line.center().y);
            // A knob colour of the theme's own is for a dark bar: on a light one the knob is
            // white with a hairline round it, as Windows' light sliders.
            let edge = (theme::light()
                && crate::preset::colour(&chrome.progress_thumb_color).is_some())
            .then(|| egui::Stroke::new(1.0, theme::shade(0.15)));
            let knob_c = match edge {
                Some(_) => Color32::WHITE,
                None if chrome.progress_thumb_color.is_empty() => progress_color,
                None => crate::preset::paint(&chrome.progress_thumb_color, app.accent_color()),
            };
            match chrome.progress_thumb_pill {
                Some([kw, kh]) => {
                    let r = Rect::from_center_size(knob, vec2(kw, kh) * k);
                    over.rect_filled(r, kw.min(kh) / 2.0, knob_c);
                    if let Some(s) = edge {
                        over.rect_stroke(r, kw.min(kh) / 2.0, s, egui::StrokeKind::Outside);
                    }
                }
                None => {
                    over.circle_filled(knob, chrome.progress_thumb_px * k, knob_c);
                    if let Some(s) = edge {
                        over.circle_stroke(knob, chrome.progress_thumb_px * k + 0.5, s);
                    }
                }
            }
            if chrome.progress_thumb_dot {
                let dot_c = if chrome.progress_thumb_dot_color.is_empty() {
                    theme::on_text()
                } else {
                    crate::preset::paint(&chrome.progress_thumb_dot_color, app.accent_color())
                };
                over.circle_filled(
                    knob,
                    chrome.progress_thumb_px * chrome.progress_thumb_dot_frac * k,
                    dot_c,
                );
            }
        }
        if let Some(p) = pointed.iter().flatten().find_map(|r| r.hover_pos()) {
            // The time tip goes over everything, now playing included.
            let over = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                ui.scope_id().with("seek-over"),
            ));
            let t = ((p.x - line.left()) / line.width()).clamp(0.0, 1.0) * total;
            // Above the graph, when that's up; at its most replayed part, saying so.
            let tip = pos2(p.x, line.top() - 16.0 - HEAT_H * risen);
            let tip_text = crate::preset::colour(&chrome.tip_text).unwrap_or(Color32::WHITE);
            let at_peak = heat.as_ref().and_then(|h| h.peak).is_some_and(|k| {
                heat_shown > 0.5 && (egui::lerp(line.x_range(), k) - p.x).abs() <= 10.0
            });
            let time = fmt_time(t as u32);
            let label = if at_peak {
                crate::tr!("player-most-replayed-at", time = time)
            } else {
                time
            };
            let g = widgets::time_galley(ui, &label, theme::semibold(12.0), tip_text);
            let bg = widgets::keep_in_window(
                ui,
                Rect::from_center_size(tip, g.size() + vec2(12.0, 6.0)),
            );
            over.rect_filled(
                bg,
                theme::menu_radius() as f32,
                crate::preset::colour(&chrome.tip_fill).unwrap_or(theme::shade(0.75)),
            );
            over.galley(bg.min + vec2(6.0, 3.0), g, tip_text);
        }
    }
    if total > 0.0
        && let Some(p) = at(egui::Response::interact_pointer_pos)
    {
        let t = ((p.x - line.left()) / line.width()).clamp(0.0, 1.0) * total;
        // Dragged with the left button: a right-click held or moved a little is the menu's.
        if any(|r| r.dragged_by(egui::PointerButton::Primary)) {
            app.seek_drag = Some(t);
        }
        if any(|r| r.drag_stopped_by(egui::PointerButton::Primary)) || any(egui::Response::clicked)
        {
            app.seek_drag = None;
            app.actions.push(Action::Seek(t));
        }
    }
    // A drag here whose target went away under it (the knob or the strip, as the queue opens
    // over them) ends with no drag stopped: seek to where it got to, rather than leave the
    // line there. Only this line's drag: now playing's and the mini player's set the same.
    let dragging = any(|r| r.dragged_by(egui::PointerButton::Primary));
    let was_id = ui.scope_id().with("seek-was-dragged");
    if ui
        .ctx()
        .data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(was_id), dragging))
        && !dragging
        && let Some(t) = app.seek_drag.take()
    {
        app.actions.push(Action::Seek(t));
    }

    let [pad_x, pad_top] = chrome.bar_pad.unwrap_or([16.0, 6.0]);
    let row = Rect::from_min_max(
        pos2(full.left() + pad_x, full.top() + pad_top),
        pos2(full.right() - pad_x, full.bottom()),
    );
    let cy = row.center().y;
    let time_under = chrome.time_at == crate::preset::TimeAt::UnderTransport;
    // Stock YouTube Music's order: the transport on the left, the song in the middle.
    let song_middle = chrome.bar_layout == crate::preset::BarLayout::SongMiddle;
    let bar_scale = chrome.icon_scale.clamp(0.75, 1.5);
    let bar_rest = chrome.icon_alpha.clamp(0.5, 1.0);

    // Narrow windows give way in steps so nothing overlaps: the transport tightens, the
    // volume slider folds into its icon (hover to show it), then the time goes (the
    // progress line still shows it on hover). The title shortens to keep clear on the left.
    let time_c = [
        theme::with_alpha(theme::text_dim(), chrome.time_alpha),
        theme::text(),
    ];
    let time_font = theme::weighted(chrome.time_weight, 13.0);
    let time_galley = |pos: f32, left: bool| {
        widgets::time_galley(
            ui,
            &super::fmt_running(pos, total, left),
            time_font.clone(),
            time_c[0],
        )
    };
    let time_g = (!live && total > 0.0).then(|| time_galley(pos, app.time_left));
    // Room for the widest it gets, all the time left from the start, so neither a click on
    // the time nor its counting down folds it away or moves it.
    let time_w = if live {
        widgets::live_badge_size(ui, time_font.clone()).x
    } else {
        time_g
            .as_ref()
            .map_or(0.0, |_| time_galley(0.0, true).size().x)
    };
    // Where the song starts: at the left, or just right of the left-hand transport, the
    // middle of what's left then being about the bar's.
    let art_side = chrome
        .thumb_px
        .unwrap_or(full.height() - 26.0)
        .clamp(28.0, 64.0);
    let show_dislike = app.rating_settings.player_button;
    let song_tail = if show_dislike { 116.0 } else { 80.0 };
    // A disliked song keeps its red thumb: it's all that shows it, and the menu can't take it back.
    let disliked = show_dislike && app.heard_disliked();
    let title_w = |room: f32| (row.width() * 0.3 - 110.0).max(80.0).min(room).max(10.0);
    // How wide the longer of the title and byline really is, buttons excluded: without the
    // album that follows the artists (see below), and with it when they leave room for some.
    let (plain_text, album_text) = track.as_ref().map_or((0.0, 0.0), |t| {
        let width = |s: String, font: egui::FontId| {
            ui.painter()
                .layout_no_wrap(s, font, Color32::PLACEHOLDER)
                .size()
                .x
        };
        let byline = theme::regular(chrome.bar_byline_px);
        let artists = width(t.artist_line(), byline.clone());
        let plain = width(
            t.title.clone(),
            theme::weighted(chrome.bar_title_weight, chrome.bar_title_px),
        )
        .max(artists);
        let album = t
            .album
            .as_ref()
            .filter(|a| !a.name.trim().is_empty())
            .map_or(plain, |a| {
                let before = if t.artists.is_empty() {
                    0.0
                } else {
                    artists + width(" \u{2022} ".to_owned(), byline.clone())
                };
                if before + ALBUM_MIN_W > title_w(f32::INFINITY) {
                    plain
                } else {
                    plain.max(before + width(a.name.clone(), byline))
                }
            });
        (plain, album)
    });
    // The quality pill beside the title (Settings › Appearance) counts as the song's text:
    // the block holds it, and the title gives up its width where it's drawn.
    let pill_w = track
        .as_ref()
        .and_then(|t| super::nowplaying::quality_badge_width(app, ui, t))
        .map_or(0.0, |w| w + 6.0);
    let (plain_text, album_text) = (plain_text + pill_w, album_text + pill_w);
    let right_button_step = 40.0;
    let speed_w = if app.tempo_on { right_button_step } else { 0.0 };
    // The right-hand buttons left with `fold` of them folded away (see `song_left_fold`), speed too.
    let right_buttons = |fold: usize| bar_right_buttons(fold) + speed_w;
    // How the theme spreads and scales the transport's buttons.
    let spread = [
        chrome.transport_gap.clamp(0.7, 1.5),
        bar_scale * chrome.transport_scale.clamp(0.75, 1.5),
    ];
    let shift = chrome.transport_shift + chrome.transport_shift_frac * full.width();
    // With the song in the middle, the transport's middle, on the left: closer to the edge by
    // as much as shuffle and repeat took, once they've folded away.
    let left_transport_x = |fold: usize| {
        row.left() + 130.0 + shift
            - (transport_half(false, 0, spread) - transport_half(false, fold, spread))
    };
    // Where the song goes with its text `song_text` wide: (art's middle, text's left, room for
    // it with the song in the middle, where its buttons end).
    let place = |song_text: f32, fold: usize| {
        let art_x = if song_middle {
            // The song centred in the bar, never under the transport to its left.
            let block = art_side + 14.0 + song_text.min(title_w(f32::INFINITY)) + song_tail;
            (row.center().x - block / 2.0 + art_side / 2.0).max(cover_least_x(
                left_transport_x(fold),
                fold,
                spread,
                art_side,
            ))
        } else {
            row.left() + 30.0
        };
        // A record peeking out of the thumbnail takes room before the title.
        let song_x =
            art_x + art_side / 2.0 + 14.0 + chrome.disc_secs.map_or(0.0, |_| art_side * 0.46);
        // Leave room for the right-hand controls even when volume has folded into its icon.
        let middle_room = row.right() - right_buttons(fold) - 40.0 - song_tail - song_x;
        let song_end = song_x
            + if track.is_some() {
                song_text.min(title_w(middle_room)) + song_tail
            } else {
                0.0
            };
        (art_x, song_x, middle_room, song_end)
    };
    // With the song on the left, where its title starts.
    let left_x = track.is_some().then(|| place(plain_text, 0).1);
    let transport_at = |fold: usize| {
        left_transport(
            row.x_range(),
            left_x,
            right_buttons(fold),
            time_w,
            fold,
            disliked,
            spread,
        )
    };
    // Room between the repeat button's edge (plus a gap) and the speed/output/lyrics/queue/expand/
    // mini player buttons. The volume with its slider takes 140 px plus the time; the icon alone, 36.
    // (Transport tightened, volume folded into its icon, room right of the transport.)
    let fits = |song_end: f32, fold: usize| {
        let (tight, free) = if song_middle {
            let free = row.right() - right_buttons(fold) - song_end;
            (free < 140.0 + time_w, free)
        } else {
            let (tight, _, _, free) = transport_at(fold);
            (tight, free)
        };
        let compact_vol = free < 140.0 + time_w || chrome.volume_on_hover || chrome.hide_volume;
        (tight, compact_vol, free)
    };
    let fold = if song_middle {
        // As few folded as leave the volume's icon its room right of the song.
        (0..6)
            .find(|&fold| fits(place(plain_text, fold).3, fold).2 >= 36.0)
            .unwrap_or(6)
    } else {
        song_left_fold(row.x_range(), left_x, speed_w, time_w, disliked, spread)
    };
    // The album only takes room that's free: never the volume slider's or the time's.
    let room_at = |song_end: f32| {
        let (tight, compact_vol, free) = fits(song_end, fold);
        (
            tight,
            compact_vol,
            free >= if compact_vol { 36.0 } else { 140.0 } + time_w,
        )
    };
    let album_fits = room_at(place(album_text, fold).3) == room_at(place(plain_text, fold).3);
    let (art_x, song_x, middle_room, song_end) =
        place(if album_fits { album_text } else { plain_text }, fold);
    let (tight, compact_vol, time_fits) = room_at(song_end);
    let half = transport_half(tight, fold, spread);
    let mid = transport_at(fold).2;
    let show_time =
        time_fits && !time_under && chrome.time_at != crate::preset::TimeAt::AboveProgress;
    // The thumbs-down folds into the song's menu (Dislike is there too) rather than leave the
    // title under `DISLIKE_TITLE_W`. Only with the song on the left, where the room depends on
    // the window's width alone: it's measured from the tightened transport, as the usual one
    // waits for the song's length. A disliked song keeps it, alone once the heart and menu have
    // folded away too.
    let show_dislike = disliked
        || show_dislike
            && fold < 5
            && (song_middle || dislike_fits(mid - transport_half(true, fold, spread), song_x));
    let song_tail = least_tail(fold, show_dislike);

    // Left: now playing
    if let Some(t) = &track {
        let art = Rect::from_center_size(pos2(art_x, cy), Vec2::splat(art_side));
        let thumb_r = chrome.thumb_radius.unwrap_or(theme::thumb_radius() + 1.0);
        // Under the song, sized once the title and its buttons have been placed.
        let block_slot = chrome
            .track_block
            .map(|_| ui.painter().add(egui::Shape::Noop));
        let x = song_x;
        // With the song on the left, its buttons end before the shuffle button.
        let room = if song_middle {
            middle_room
        } else {
            mid - half - 18.0 - 14.0 - song_tail - x
        };
        let w = title_w(room);
        // Only where the title keeps its least width besides it.
        let pill_w = if w > pill_w + MIN_TITLE_W {
            pill_w
        } else {
            0.0
        };
        let w = w - pill_w;
        // Right click on the song has everything about it, like on any song's row. Registered
        // first, so the art, title and artist links above it keep their clicks; they get the
        // same menu below.
        let song_area = Rect::from_min_max(art.left_top(), pos2(x + w + song_tail, art.bottom()));
        let song_menu = ui.interact(song_area, ui.scope_id().with("song-menu"), Sense::click());
        // Between the art, the title and the artists, a click is on the bar's empty space.
        if song_menu.clicked() {
            app.actions.push(Action::OpenNowPlaying(!app.np_open));
        }
        // The bar's empty space has the song's menu as well, not only the part by its title (#973).
        let mut menu_on = vec![bar_space, song_menu];
        if let Some(secs) = look.chrome.disc_secs {
            // A record peeking out from behind the thumbnail, spinning while it plays.
            let turn = if playing {
                (now / secs.max(1.0) as f64 % 1.0) as f32 * std::f32::consts::TAU
            } else {
                0.0
            };
            // Out of its sleeve while playing, back in on pause, if the theme has it move.
            let slide = look.cover.disc_slide_secs;
            let out = if slide > 0.0 {
                theme::ease_in_out(ui.ctx().animate_bool_with_time(
                    egui::Id::unique("bar-disc-out"),
                    playing,
                    slide / theme::anim_speed(),
                ))
            } else {
                1.0
            };
            let c = art.center().lerp(art.right_center(), out);
            ui.painter()
                .circle_filled(c, art.height() * 0.46, Color32::from_gray(18));
            // Its edge, or on a dark bar only the label in the middle shows.
            ui.painter().circle_stroke(
                c,
                art.height() * 0.46,
                egui::Stroke::new(1.0, theme::glass(0.25)),
            );
            let dot = c + vec2(turn.cos(), turn.sin()) * art.height() * 0.28;
            ui.painter()
                .circle_filled(c, art.height() * 0.14, progress_color);
            ui.painter().circle_filled(dot, 1.6, theme::glass(0.5));
        }
        let ar = ui.interact(art, ui.scope_id().with("np-art"), Sense::click());
        // Like the corner's button: opens now playing, or closes it while it's open.
        let np_open = app.np_open;
        let ar = named(
            ar,
            if np_open {
                crate::tr!("ui-close-now-playing")
            } else {
                crate::tr!("ui-open-now-playing")
            },
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
        menu_on.push(ar.clone());
        let ah = theme::anim_bool(ui.ctx(), ar.id.with("h"), ar.hovered(), 0.15);
        if let Some(secs) = chrome.thumb_disc_secs {
            if let Some([blur, a]) = chrome.thumb_glow {
                let c = crate::preset::paint(&chrome.thumb_glow_color, app.accent_color());
                ui.painter().add(
                    egui::epaint::Shadow {
                        offset: [0, 0],
                        blur: blur as u8,
                        spread: 0,
                        color: theme::with_alpha(c, a),
                    }
                    .as_shape(art, egui::CornerRadius::same((art.width() / 2.0) as u8)),
                );
            }
            // The thumbnail as a little record. Frames for it come from the player's own
            // pace; paused, it holds still.
            let turn = if playing {
                (now / secs.max(1.0) as f64 % 1.0) as f32 * std::f32::consts::TAU
            } else {
                0.0
            };
            let px = (art.width() * ui.ctx().pixels_per_point()) as u32;
            super::cover_fade::show(ui, "bar", t, |ui, t| {
                widgets::paint_disc(
                    ui,
                    art.center(),
                    art.width() / 2.0,
                    t,
                    turn,
                    Color32::WHITE,
                    px,
                )
            });
            ui.painter()
                .circle_filled(art.center(), 2.0, theme::shade(0.8));
            ui.painter().circle_stroke(
                art.center(),
                art.width() / 2.0,
                egui::Stroke::new(1.0, theme::glass(0.2)),
            );
        } else {
            if let Some([blur, a]) = chrome.thumb_glow {
                let c = crate::preset::paint(&chrome.thumb_glow_color, app.accent_color());
                ui.painter().add(
                    egui::epaint::Shadow {
                        offset: [0, 0],
                        blur: blur as u8,
                        spread: 0,
                        color: theme::with_alpha(c, a),
                    }
                    .as_shape(art, egui::CornerRadius::same(thumb_r as u8)),
                );
            }
            let px = (art.width() * ui.ctx().pixels_per_point()) as u32;
            super::cover_fade::show(ui, "bar", t, |ui, t| {
                widgets::paint_song_cover_shown(ui, art, t, thumb_r, px)
            });
        }
        if ah > 0.0 {
            ui.painter()
                .rect_filled(art, thumb_r, theme::shade(0.45 * ah));
            icon_at(
                ui,
                art.center(),
                if np_open {
                    icon::CHEVRON_DOWN
                } else {
                    icon::CHEVRON_UP
                },
                22.0,
                theme::with_alpha(Color32::WHITE, ah),
            );
        }
        if ar.clicked() {
            app.actions.push(Action::OpenNowPlaying(!np_open));
        }
        // A title too long for its room scrolls while pointed at, from its start each time.
        // Its bounds are the same either way, so the last frame's say where the pointer is.
        let title_id = ui.scope_id().with("np-title");
        let pointed = !theme::anim_off()
            && ui
                .ctx()
                .read_response(title_id)
                .is_some_and(|r| widgets::pointer_on(&r));
        let since_id = title_id.with("since");
        let since = ui.ctx().data_mut(|d| {
            let since = widgets::marquee_since(
                d.get_temp(since_id).flatten(),
                pointed.then(|| title_id.with(&t.id)),
                now,
            );
            d.insert_temp(since_id, since);
            since
        });
        let (title_pos, title_font) = (
            pos2(x, cy - 19.0),
            theme::weighted(chrome.bar_title_weight, chrome.bar_title_px),
        );
        let scrolled = since.and_then(|(_, at)| {
            widgets::title_scrolled_at(
                ui,
                title_pos,
                &t.title,
                t.explicit,
                title_font.clone(),
                theme::text(),
                w,
                (now - at) as f32,
                chrome.marquee_secs,
            )
        });
        // No tooltip over a title that's scrolling: it's all there to read.
        let (tr, title_elided) = match scrolled {
            Some(r) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
                (r, false)
            }
            None => widgets::title_at_elided(
                ui,
                title_pos,
                &t.title,
                t.explicit,
                title_font,
                theme::text(),
                w,
            ),
        };
        let tresp = ui.interact(tr, title_id, Sense::click());
        menu_on.push(tresp.clone());
        let tresp = named(tresp, &widgets::song_name(&t.title, t.explicit))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let tresp = if title_elided {
            tresp.on_hover_text(&t.title)
        } else {
            tresp
        };
        if tresp.clicked() {
            app.actions.push(Action::OpenNowPlaying(true));
        }
        if pill_w > 0.0 {
            super::nowplaying::quality_badge_at(
                app,
                ui,
                pos2(tr.right() + 6.0, tr.center().y - 12.0),
                t,
                false,
            );
        }
        let mut ax = x;
        // A byline too long for its room scrolls while hovered, and still opens the artist.
        let byline_font = theme::regular(chrome.bar_byline_px);
        let byline_color = theme::with_alpha(theme::text_dim(), chrome.bar_byline_alpha);
        let byline_area =
            Rect::from_min_size(pos2(x, cy + 2.0), vec2(w, chrome.bar_byline_px + 4.0));
        let on_song = ui.rect_contains_pointer(song_area);
        let long = if chrome.byline_marquee && ui.rect_contains_pointer(byline_area) {
            Some(
                ui.painter()
                    .layout_no_wrap(t.artist_line(), byline_font.clone(), byline_color),
            )
            .filter(|g| g.size().x > w)
        } else {
            None
        };
        if let Some(g) = long {
            const GAP: f32 = 40.0;
            let cycle = g.size().x + GAP;
            let speed = chrome.marquee_secs.map_or(30.0, |s| cycle / s.max(1.0));
            let shift = (now as f32 * speed) % cycle;
            let clip = ui.painter().with_clip_rect(byline_area);
            clip.galley(byline_area.min - vec2(shift, 0.0), g.clone(), byline_color);
            clip.galley(byline_area.min + vec2(cycle - shift, 0.0), g, byline_color);
            if chrome.marquee_fade > 0.0 {
                // The bar's own colour over each end, so it fades rather than cuts.
                let edge = bar_fill(flat_bar_color(app), look, 1.0);
                let f = chrome.marquee_fade.min(w / 3.0);
                hgradient(
                    &clip,
                    Rect::from_min_size(byline_area.min, vec2(f, byline_area.height())),
                    edge,
                    Color32::TRANSPARENT,
                );
                hgradient(
                    &clip,
                    Rect::from_min_max(
                        pos2(byline_area.right() - f, byline_area.top()),
                        byline_area.max,
                    ),
                    Color32::TRANSPARENT,
                    edge,
                );
            }
            // A hovered byline stays readable at fifteen updates per second.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(66));
            let resp = named(
                ui.interact(byline_area, ui.scope_id().with("byline"), Sense::click()),
                &t.artist_line(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
            menu_on.push(resp.clone());
            if resp.clicked()
                && let Some(id) = t.artists.first().and_then(|a| a.id.clone())
            {
                app.actions.push(Action::Open(Target::Artist(id)));
            }
            ax = x + w;
        } else {
            let full_artists = t.artist_line();
            let mut cut = false;
            for (i, a) in t.artists.iter().enumerate() {
                let s = if i + 1 < t.artists.len() {
                    format!("{}, ", a.name)
                } else {
                    a.name.clone()
                };
                let (r, elided) = widgets::text_at_elided(
                    ui,
                    pos2(ax, cy + 2.0),
                    &s,
                    byline_font.clone(),
                    byline_color,
                    (x + w - ax).max(10.0),
                );
                let clipped = elided || (i + 1 < t.artists.len() && r.right() > x + w);
                cut |= clipped;
                if let Some(id) = &a.id {
                    let resp = ui.interact(r, ui.scope_id().with(("artist", i)), Sense::click());
                    let resp = named(resp, &a.name).on_hover_cursor(egui::CursorIcon::PointingHand);
                    let resp = if clipped {
                        resp.on_hover_text(&full_artists)
                    } else {
                        resp
                    };
                    menu_on.push(resp.clone());
                    if resp.hovered() {
                        ui.painter().hline(
                            r.x_range(),
                            r.bottom(),
                            egui::Stroke::new(1.0, theme::text_dim()),
                        );
                    }
                    if resp.clicked() {
                        app.actions.push(Action::Open(Target::Artist(id.clone())));
                    }
                } else if clipped {
                    ui.interact(r, ui.scope_id().with(("artist-tip", i)), Sense::hover())
                        .on_hover_text(&full_artists);
                }
                ax = r.right();
                if ax > x + w {
                    break;
                }
            }
            // Then the album, as on the website, when the artists leave room for some of it;
            // it opens the album (#491). Most videos and episodes have none.
            if let Some(album) = t
                .album
                .as_ref()
                .filter(|a| album_fits && !cut && !a.name.trim().is_empty())
            {
                let sep = if t.artists.is_empty() {
                    ""
                } else {
                    " \u{2022} "
                };
                let sep_w = ui
                    .painter()
                    .layout_no_wrap(sep.to_owned(), byline_font.clone(), byline_color)
                    .size()
                    .x;
                let room = x + w - ax - sep_w;
                if room >= ALBUM_MIN_W {
                    ui.painter().text(
                        pos2(ax, cy + 2.0),
                        Align2::LEFT_TOP,
                        sep,
                        byline_font.clone(),
                        byline_color,
                    );
                    let (r, elided) = widgets::text_at_elided(
                        ui,
                        pos2(ax + sep_w, cy + 2.0),
                        &album.name,
                        byline_font.clone(),
                        byline_color,
                        room,
                    );
                    if let Some(id) = &album.id {
                        let resp = ui.interact(r, ui.scope_id().with("album"), Sense::click());
                        let resp = named(resp, &album.name)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let resp = if elided {
                            resp.on_hover_text(&album.name)
                        } else {
                            resp
                        };
                        menu_on.push(resp.clone());
                        if resp.hovered() {
                            ui.painter().hline(
                                r.x_range(),
                                r.bottom(),
                                egui::Stroke::new(1.0, theme::text_dim()),
                            );
                        }
                        if resp.clicked() {
                            app.actions.push(Action::Open(Target::Album(id.clone())));
                        }
                    } else if elided {
                        ui.interact(r, ui.scope_id().with("album-tip"), Sense::hover())
                            .on_hover_text(&album.name);
                    }
                    ax = r.right();
                }
            }
        }
        // Like: a heart right after the title/artist, filled red when liked.
        // What's heard, like Now playing's menu: a song version standing in for the music video.
        let t = &app.playing_track().cloned().unwrap_or_else(|| t.clone());
        let liked = app.heard_liked();
        let text_end = (tr.right() + pill_w).max(ax).min(x + w + pill_w);
        let lpos = pos2(text_end + 24.0, cy);
        let lr = Rect::from_center_size(lpos, Vec2::splat(36.0));
        let dpos = lpos + vec2(36.0, 0.0);
        let dr = Rect::from_center_size(dpos, Vec2::splat(34.0));
        let menu_x = if show_dislike { dpos.x } else { lpos.x };
        let kr = Rect::from_center_size(pos2(menu_x + 34.0, cy), Vec2::splat(30.0));
        if let (Some(slot), Some([a, r])) = (block_slot, chrome.track_block) {
            // Around the heart and menu, or with them folded away, the text.
            let end = if fold < 5 {
                kr.right() + 4.0
            } else if show_dislike {
                lr.right() + 4.0
            } else {
                text_end + 12.0
            };
            let block =
                Rect::from_min_max(art.min - Vec2::splat(4.0), pos2(end, art.bottom() + 4.0));
            ui.painter().set(
                slot,
                egui::epaint::RectShape::filled(block, r, theme::glass(a)),
            );
        }
        // The playlist row the song was played from, when it can come out of your own playlist:
        // the one playing when the menu opened, even if the next copy of the song plays by now.
        let row_id = ui.scope_id().with("menu-row");
        let open = menu_on
            .iter()
            .any(|r| egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(r)));
        let row = match ui.data(|d| d.get_temp::<Option<std::sync::Arc<super::queue::Row>>>(row_id))
        {
            Some(row) if open => row,
            _ => app.queue.current_entry().and_then(|e| e.row.clone()),
        };
        ui.data_mut(|d| d.insert_temp(row_id, row.clone()));
        let remove = row
            .filter(|r| app.own_row(r).is_some())
            .map(widgets::RemoveFrom::Queued);
        for r in &menu_on {
            widgets::context_popup(r)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| bar_song_menu(app, ui, t, liked, remove.as_ref()));
        }
        // Folded away in a very narrow window: a right click on the song has both.
        if fold < 5 {
            let lresp = ui.interact(
                lr,
                ui.scope_id().with(("like", &t.id, app.generation)),
                Sense::click(),
            );
            let like_name = if liked {
                crate::tr!("ui-unlike")
            } else {
                crate::tr!("ui-like")
            };
            let lresp = named(lresp, like_name).on_hover_cursor(egui::CursorIcon::PointingHand);
            let gesture = super::ratings::like_gesture(ui, &lresp, (), liked, None);
            // Named on hover like the bar's other buttons, but not over "hold to remove".
            // With how many like it, when that's the count for the version the heart rates.
            let rated = if app.playing_id() == Some(t.id.as_str()) {
                t.id.as_str()
            } else {
                ""
            };
            // What plays has its count already: screen readers get it without the pointer there.
            let likes = app
                .playing_likes()
                .filter(|_| !rated.is_empty())
                .map(super::ratings::likes_text);
            super::ratings::likes_tip(
                &lresp,
                rated,
                Some(likes.as_deref().unwrap_or(like_name)),
                gesture.hint,
            );
            let lh = theme::anim_bool(ui.ctx(), lresp.id.with("h"), lresp.hovered(), 0.15);
            let pop = theme::anim_bool(ui.ctx(), ("liked", &t.id), liked, 0.3);
            ui.painter()
                .circle_filled(lpos, 18.0, theme::glass(0.1 * lh));
            let rating_size = 19.0;
            let size = rating_size
                * (1.0 + (chrome.like_hover_scale - 1.0) * lh)
                * (1.0 + 0.25 * (pop * std::f32::consts::PI).sin());
            // Hidden at rest in some themes, there as soon as the pointer's on the song, and a liked song always shows it.
            let show_like = !chrome.like_on_hover || liked || on_song || lresp.has_focus();
            let like_a = theme::anim_bool(ui.ctx(), lresp.id.with("show"), show_like, 0.15);
            let idle = theme::lerp_color(theme::text_dim(), theme::text(), lh);
            let outline = theme::with_alpha(theme::lerp_color(idle, theme::RED, pop), like_a);
            if like_a > 0.0 {
                super::ratings::unlike_heart(
                    ui,
                    lpos,
                    size,
                    pop,
                    outline,
                    theme::with_alpha(theme::RED, like_a),
                    gesture.progress,
                );
            }
            if gesture.hint {
                super::ratings::unlike_hint(ui, &lresp);
            }
            if gesture.activate
                && let Some(action) = app.heard_like_action(!liked)
            {
                app.actions.push(action);
            }
            if show_dislike {
                super::ratings::player_button(app, ui, dr, t, rating_size, show_like);
            }
            // Hidden at rest with the heart in the same themes; kept while its menu is open.
            let kid = ui.scope_id().with("song-more");
            let open_id = kid.with("open");
            if !chrome.like_on_hover
                || on_song
                || ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false))
            {
                let more = widgets::more_button(ui, kr, kid, crate::tr!("ui-song-options"))
                    .on_hover_text(crate::tr!("ui-song-options"));
                // Up from the bar: below it is the window's edge.
                widgets::menu_popup(&more)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .align(egui::RectAlign::TOP_START)
                    .show(|ui| bar_song_menu(app, ui, t, liked, remove.as_ref()));
                let open =
                    egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&more));
                ui.data_mut(|d| d.insert_temp(open_id, open));
            }
        } else if show_dislike {
            // Alone where the heart was.
            super::ratings::player_button(app, ui, lr, t, 19.0, true);
        }
    }

    // Centre: transport
    let accent = app.accent_color();
    // Active dots stay inside a short bar, clear of a progress line along its bottom.
    let dot_floor = full.bottom() - 5.0 - if at_bottom { progress_px } else { 0.0 };
    let center = pos2(
        if song_middle {
            left_transport_x(fold)
        } else {
            mid + shift
        },
        cy,
    ) + vec2(
        0.0,
        if time_under {
            -9.0
        } else if time_over {
            12.0
        } else {
            0.0
        },
    );
    let ctl = |ui: &mut Ui, dx: f32, glyph: char, name: &str, active: bool, size: f32| -> bool {
        let r = transport_button(center, dx, size, spread);
        let size = size * spread[1];
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        if matches!(glyph, icon::SKIP_BACK | icon::SKIP_FORWARD) {
            child.multiply_opacity(chrome.side_alpha.clamp(0.5, 1.0));
        }
        let resp = icon_button(&mut child, glyph, size, name, active);
        if active {
            ui.painter().circle_filled(
                pos2(r.center().x, (r.bottom() + 2.0).min(dot_floor)),
                2.0,
                accent,
            );
        }
        resp.clicked()
    };
    let (outer, inner) = transport_dx(tight);
    let ends = fold < 4;
    if ends {
        let smart_ok = app.smart_shuffle_enabled && !app.phone_plays();
        let mode = if app.queue.shuffled() {
            if smart_ok && app.smart_shuffle {
                super::ShuffleState::Smart
            } else {
                super::ShuffleState::On
            }
        } else {
            super::ShuffleState::Off
        };
        let active = mode != super::ShuffleState::Off;
        let tip = match (mode, smart_ok) {
            (super::ShuffleState::Off, _) => crate::tr!("settings-shuffle-tip-off"),
            (super::ShuffleState::On, true) => crate::tr!("settings-shuffle-tip-on-smart"),
            (super::ShuffleState::On, false) => crate::tr!("settings-shuffle-tip-on"),
            (super::ShuffleState::Smart, _) => crate::tr!("settings-shuffle-tip-smart"),
        };
        let r = transport_button(center, -outer, 18.0, spread);
        let size = 18.0 * spread[1];
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        let resp = if mode == super::ShuffleState::Smart {
            let resp = child.interact(r, ui.scope_id().with("smart-shuffle-btn"), Sense::click());
            let resp = named(resp, tip)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(tip);
            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
            let fg = accent.lerp_to_gamma(theme::text(), h * 0.25);
            super::vector::lucide(&child, super::vector::SMART_SHUFFLE, r.center(), size, fg);
            resp
        } else {
            icon_button(&mut child, icon::SHUFFLE, size, tip, active)
        };
        if active {
            ui.painter().circle_filled(
                pos2(r.center().x, (r.bottom() + 2.0).min(dot_floor)),
                2.0,
                accent,
            );
        }
        if resp.clicked() {
            let next = match (mode, smart_ok) {
                (super::ShuffleState::Off, _) => super::ShuffleState::On,
                (super::ShuffleState::On, true) => super::ShuffleState::Smart,
                (super::ShuffleState::On, false) | (super::ShuffleState::Smart, _) => {
                    super::ShuffleState::Off
                }
            };
            app.actions.push(Action::SetShuffleMode(next));
        }
    }
    if ctl(
        ui,
        -inner,
        icon::SKIP_BACK,
        crate::tr!("ui-previous"),
        false,
        22.0,
    ) {
        app.prev();
    }
    let (rep_icon, rep_on) = match app.queue.repeat {
        Repeat::Off => (icon::REPEAT, false),
        Repeat::All => (icon::REPEAT, true),
        Repeat::One => (icon::REPEAT_1, true),
    };
    if ctl(
        ui,
        inner,
        icon::SKIP_FORWARD,
        crate::tr!("ui-next"),
        false,
        22.0,
    ) {
        app.next();
    }
    if ends && ctl(ui, outer, rep_icon, crate::tr!("ui-repeat"), rep_on, 18.0) {
        app.queue.repeat = app.queue.repeat.next();
    }
    let play_size = chrome.play_scale.clamp(0.8, 1.5);
    let pr = Rect::from_center_size(center, Vec2::splat(46.0 * play_size));
    let presp = ui.interact(pr, ui.scope_id().with("play"), Sense::click());
    let presp = named(
        presp,
        if playing {
            crate::tr!("ui-pause")
        } else {
            crate::tr!("ui-play")
        },
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand);
    let ph = theme::anim_bool(ui.ctx(), presp.id.with("h"), presp.hovered(), 0.15);
    let controls = &app.look().app.controls;
    let scale = play_size
        * if presp.is_pointer_button_down_on() {
            0.92
        } else {
            1.0 + (controls.play_hover_scale - 1.0) * ph
        };
    use crate::preset::PlayButton;
    let kind = if app.look().app.accent_controls || app.accent_controls {
        PlayButton::Accent
    } else {
        app.look().chrome.play_button
    };
    let glyph = match kind {
        PlayButton::Disc => {
            let rest = if theme::light() {
                theme::text()
            } else {
                Color32::WHITE
            };
            ui.painter().circle_filled(center, 23.0 * scale, rest);
            theme::on_text()
        }
        PlayButton::Bare => {
            ui.painter()
                .circle_filled(center, 23.0 * scale, theme::glass(0.1 * ph));
            theme::text()
        }
        PlayButton::Ghost => {
            ui.painter()
                .circle_filled(center, 23.0 * scale, theme::glass(0.1 + 0.05 * ph));
            ui.painter().circle_stroke(
                center,
                23.0 * scale,
                egui::Stroke::new(1.0, theme::glass(0.2)),
            );
            theme::text()
        }
        PlayButton::Accent => {
            let a = app.accent_color();
            ui.painter().circle_filled(center, 23.0 * scale, a);
            theme::on_fill(a)
        }
    };
    let morph = theme::anim_bool(ui.ctx(), "play-morph", playing || app.buffering, 0.18);
    if app.buffering {
        let a = now as f32 * 6.0;
        ui.painter()
            .add(egui::Shape::Path(egui::epaint::PathShape::line(
                (0..20)
                    .map(|i| {
                        let t = a + i as f32 * 0.22;
                        center + vec2(t.cos(), t.sin()) * 9.0
                    })
                    .collect(),
                egui::epaint::PathStroke::new(2.5, glyph),
            )));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    } else if morph > 0.5 {
        widgets::pause_bars(ui, center, 8.0 * (2.0 * morph - 1.0).max(0.4), glyph);
    } else {
        widgets::play_triangle(ui, center, 8.5 * (1.0 - 2.0 * morph).max(0.4), glyph);
    }
    if presp.clicked() {
        app.toggle();
    }
    if time_under {
        if live {
            widgets::live_badge_at(
                ui,
                pos2(center.x, center.y + 21.0),
                egui::Align2::CENTER_TOP,
                time_font.clone(),
                time_c[0],
            );
        } else if let Some(g) = time_g.clone() {
            let at = pos2(center.x - g.size().x / 2.0, center.y + 21.0);
            // As wide as the wider of the two, so a second click lands on it too; clear of Play above.
            let hit = Rect::from_x_y_ranges(
                center.x - time_w / 2.0..=center.x + time_w / 2.0,
                at.y.max(pr.bottom())..=at.y + g.size().y,
            );
            widgets::time_toggle(ui, hit, at, g, time_c, &mut app.time_left);
        }
    }
    if time_over {
        if live {
            widgets::live_badge_at(
                ui,
                pos2(line.center().x, edge_y - 3.0),
                egui::Align2::CENTER_BOTTOM,
                time_font.clone(),
                time_c[0],
            );
        } else if let Some(g) = time_g.clone() {
            let at = pos2(
                line.center().x - g.size().x / 2.0,
                edge_y - g.size().y - 3.0,
            );
            // Clear of the progress line's target below, which a press there drags.
            let hit = Rect::from_x_y_ranges(
                line.center().x - time_w / 2.0..=line.center().x + time_w / 2.0,
                at.y..=(at.y + g.size().y).min(bar_hit.top()),
            );
            widgets::time_toggle(ui, hit, at, g, time_c, &mut app.time_left);
        }
    }

    // Right: time, volume, lyrics, queue, expand
    let mut rx = row.right();
    let size = 18.0 * bar_scale;
    // The button is the icon's size plus 16: centred, whatever the theme scales it to. No
    // wider than the step to the next, so a big icon doesn't take the next one's clicks.
    let button_rect = |x| {
        Rect::from_center_size(
            pos2(x - 18.0, cy),
            vec2((size + 16.0).min(right_button_step), size + 16.0),
        )
    };
    let mut right_btn = |ui: &mut Ui, glyph: char, name: &str, active: bool| -> egui::Response {
        let r = button_rect(rx);
        rx -= right_button_step;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        child.multiply_opacity(bar_rest);
        let resp = icon_button(&mut child, glyph, size, name, active);
        if active {
            ui.painter().circle_filled(
                pos2(r.center().x, (cy + size / 2.0 + 11.0).min(dot_floor)),
                2.0,
                accent,
            );
        }
        resp
    };
    // Right to left: now playing keeps the corner (as in YouTube Music), the mini player next to it.
    if right_btn(
        ui,
        if app.np_open {
            icon::CHEVRON_DOWN
        } else {
            icon::CHEVRON_UP
        },
        crate::tr!("ui-now-playing"),
        app.np_open,
    )
    .clicked()
    {
        app.actions.push(Action::OpenNowPlaying(!app.np_open));
    }
    if fold < 2
        && right_btn(
            ui,
            icon::PICTURE_IN_PICTURE,
            crate::tr!("ui-mini-shortcut"),
            false,
        )
        .clicked()
    {
        app.actions.push(Action::Mini(true));
    }
    if fold < 6
        && right_btn(
            ui,
            icon::LIST_MUSIC,
            &crate::tr!(
                "player-with-shortcut",
                action = crate::tr!("ui-queue"),
                key = "Q"
            ),
            app.queue_shown(),
        )
        .clicked()
    {
        app.toggle_queue();
    }
    // Not lit for a song without lyrics: now playing shows its artwork instead.
    let lyrics_on = app.np_open && app.np_tab == NpTab::Lyrics && !app.no_lyrics();
    if fold < 3
        && right_btn(
            ui,
            icon::MIC_VOCAL,
            crate::tr!("settings-lyrics"),
            lyrics_on,
        )
        .clicked()
    {
        app.toggle_lyrics();
    }
    // Where the music plays: network speakers' kind, its name saying which, lit only while
    // the music goes (or is on its way) to them. Not found yet, or let go of while nothing
    // plays, they're only what's picked. A phone that plays, or is about to, comes before both.
    if fold < 1 {
        use super::aerilink::PhoneIs;
        let phone = app.phone_place();
        let kind = app.destination.kind();
        let mut lit = phone.is_some();
        let name = match (&phone, kind) {
            (Some(p), _) => {
                let to = p.name.as_str();
                match p.is {
                    PhoneIs::Coming => crate::tr!("settings-connecting-to", name = to),
                    PhoneIs::Reconnecting => crate::tr!("settings-link-reconnecting-to", name = to),
                    PhoneIs::Place | PhoneIs::NotIt => crate::tr!("settings-playing-on", name = to),
                }
            }
            (None, None) => crate::tr!("settings-output-device").to_owned(),
            (None, Some(_)) => {
                use crate::audio::RemoteState;
                let to = super::pages::destination_label(app);
                let to = to.as_str();
                match app.audio.remote_state() {
                    RemoteState::Connecting => {
                        lit = true;
                        crate::tr!("settings-connecting-to", name = to).to_owned()
                    }
                    RemoteState::Playing => {
                        lit = true;
                        crate::tr!("settings-playing-on", name = to).to_owned()
                    }
                    RemoteState::Failed(_) => {
                        crate::tr!("settings-couldnt-play-on", name = to).to_owned()
                    }
                    RemoteState::Idle => {
                        crate::tr!("settings-play-on-picked", name = to).to_owned()
                    }
                }
            }
        };
        // The icon font has no phone: it's drawn over a button whose own icon is a character
        // that shows nothing. The same button, so that the menu opened from it stays open.
        const BLANK: char = '\u{200b}';
        let glyph = if phone.is_some() {
            BLANK
        } else {
            kind.map_or(icon::MONITOR_SPEAKER, crate::destination::Kind::icon)
        };
        let out = right_btn(ui, glyph, &name, lit);
        if phone.is_some() {
            super::pages::phone_icon(
                ui,
                out.rect.center(),
                size,
                theme::with_alpha(theme::text(), bar_rest),
            );
        }
        let opened = out.clicked();
        let popup = widgets::menu_popup(&out)
            .align(egui::RectAlign::TOP_END)
            .align_alternatives(&[egui::RectAlign::BOTTOM_END]);
        super::pages::play_on_menu(app, opened, popup, 320.0);
    }
    // Volume normalization: off / loud / normal / quiet, without opening Settings. The icon
    // reads as a waveform; it lights up while normalization is on. Folds away in narrow bars.
    if fold < 4 {
        use crate::audio::Normalize;
        let out = right_btn(
            ui,
            icon::WAVEFORM,
            crate::tr!("settings-volume-normalization"),
            app.normalize != Normalize::Off,
        );
        let popup = widgets::menu_popup(&out)
            .align(egui::RectAlign::TOP_END)
            .align_alternatives(&[egui::RectAlign::BOTTOM_END]);
        popup
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                widgets::menu_body(ui, 160.0);
                for level in Normalize::ALL {
                    if super::pages::option_row(ui, level.label(), level == app.normalize).clicked()
                    {
                        app.normalize = level;
                        app.audio.set_normalize(level);
                        ui.close();
                    }
                }
            });
    }
    if app.tempo_on {
        tempo_button(app, ui, button_rect(rx), size, bar_rest, accent, dot_floor);
        rx -= right_button_step;
    }
    // Volume: a slider beside its icon, or in a narrow window the icon alone with the
    // slider in a small popup above it while the pointer is over either. A theme that
    // hides the volume hides only the slider in the bar: the icon and its popup stay.
    let vol = app.audio.volume();
    let vi = if compact_vol {
        Rect::from_center_size(pos2(rx - 16.0, cy), Vec2::splat(32.0))
    } else {
        let slider = Rect::from_min_size(pos2(rx - 96.0, cy - 10.0), vec2(90.0, 20.0));
        volume_slider(app, ui, slider, "vol");
        Rect::from_center_size(pos2(slider.left() - 18.0, cy), Vec2::splat(32.0))
    };
    let vglyph = if vol == 0.0 {
        icon::VOLUME_X
    } else if vol < 0.5 {
        icon::VOLUME_1
    } else {
        icon::VOLUME_2
    };
    let mresp = named(
        ui.interact(vi, ui.scope_id().with("mute"), Sense::click()),
        crate::tr!("ui-mute"),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand);
    icon_at(
        ui,
        vi.center(),
        vglyph,
        18.0,
        if mresp.hovered() {
            theme::text()
        } else {
            theme::text_dim()
        },
    );
    if compact_vol {
        let pop_id = ui.scope_id().with("vol-pop");
        let pop = Rect::from_center_size(pos2(vi.center().x, full.top() - 30.0), vec2(140.0, 40.0));
        // Stays open across the gap between icon and popup, and while dragging.
        let keep = ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|p| pop.union(vi).expand(4.0).contains(p))
            || ui.input(|i| i.pointer.any_down());
        let open =
            mresp.hovered() || (ui.data(|d| d.get_temp::<bool>(pop_id).unwrap_or(false)) && keep);
        ui.data_mut(|d| d.insert_temp(pop_id, open));
        let a = theme::anim_bool(ui.ctx(), pop_id.with("a"), open, 0.12);
        if a > 0.0 {
            egui::Area::new(pop_id)
                .order(egui::Order::Foreground)
                .fixed_pos(pop.min)
                .interactable(open)
                .show(ui.ctx(), |ui| {
                    ui.set_opacity(a);
                    let (r, _) = ui.allocate_exact_size(pop.size(), Sense::hover());
                    widgets::menu_panel(ui, r, theme::corner(20.0), a);
                    volume_slider(
                        app,
                        ui,
                        Rect::from_center_size(r.center(), vec2(r.width() - 32.0, 20.0)),
                        "s",
                    );
                });
        }
        // Scrolling over the icon still sets the volume.
        let scroll = if mresp.hovered() {
            super::autoscroll::wheel_y(ui)
        } else {
            0.0
        };
        if scroll != 0.0 {
            app.audio
                .set_volume((vol + scroll * app.volume_per_px()).clamp(0.0, 1.0));
        }
    }
    if mresp.clicked() {
        super::mini::toggle_mute(app, ui);
    }
    if show_time {
        let gap = if compact_vol { 4.0 } else { 10.0 };
        let right = vi.left() - gap;
        if live {
            widgets::live_badge_at(
                ui,
                pos2(right, cy),
                egui::Align2::RIGHT_CENTER,
                time_font.clone(),
                time_c[0],
            );
        } else if let Some(g) = time_g {
            let at = pos2(right - g.size().x, cy - g.size().y / 2.0);
            let hit = Rect::from_x_y_ranges(right - time_w..=right, at.y..=at.y + g.size().y);
            widgets::time_toggle(ui, hit, at, g, time_c, &mut app.time_left);
        }
    }
}

/// The playing song's menu in the player bar, with Now playing's sleep timer row too.
fn bar_song_menu(
    app: &mut App,
    ui: &mut Ui,
    t: &crate::model::Track,
    liked: bool,
    remove: Option<&widgets::RemoveFrom>,
) {
    widgets::song_menu(ui, t, None, liked, remove, None, &mut app.actions);
    // Not in a jam: pausing would pause everyone in it.
    if !app.jam.active() {
        widgets::menu_divider(ui);
        super::nowplaying::sleep_row(app, ui);
    }
}

/// Where Mute keeps the volume to go back to (the player bar's and the mini player's).
pub fn unmute_id() -> egui::Id {
    egui::Id::unique("unmute")
}

/// Whether a phone plays the music, so that nothing of its sound is this computer's.
pub(super) fn on_phone(app: &App) -> bool {
    use super::aerilink::PhoneIs;
    app.phone_place()
        .is_some_and(|p| matches!(p.is, PhoneIs::Place | PhoneIs::Reconnecting))
}

/// What volume normalization does to the song playing, for its setting. None while it's off,
/// or a phone plays.
pub(super) fn normalization_note(app: &App) -> Option<String> {
    if app.normalize == crate::audio::Normalize::Off || on_phone(app) {
        return None;
    }
    Some(match app.audio.normalization() {
        None => crate::tr!("settings-normalization-song-no-figure").to_owned(),
        Some(db) if db.abs() < 0.05 => crate::tr!("settings-normalization-song-level").to_owned(),
        Some(db) => {
            let by = format!("{:.1}", db.abs());
            if db > 0.0 {
                crate::tr!("settings-normalization-song-up", db = by)
            } else {
                crate::tr!("settings-normalization-song-down", db = by)
            }
        }
    })
}

/// The volume track: click or drag to set, scroll over it to nudge. Pointed at, the
/// volume shows above the knob.
pub(super) fn volume_slider(app: &mut App, ui: &mut Ui, slider: Rect, salt: &str) {
    let vol = app.audio.volume();
    let vresp = ui
        .interact(slider, ui.scope_id().with(salt), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    vresp.widget_info(|| egui::WidgetInfo::slider(true, vol as f64, crate::tr!("ui-volume")));
    let vh = theme::anim_bool(
        ui.ctx(),
        ui.scope_id().with((salt, "h")),
        vresp.hovered() || vresp.dragged(),
        0.15,
    );
    let track_r = Rect::from_center_size(slider.center(), vec2(slider.width(), 4.0));
    ui.painter().rect_filled(track_r, 2.0, theme::glass(0.15));
    let fill = Rect::from_min_size(track_r.min, vec2(track_r.width() * vol, 4.0));
    let accent = app.accent_color();
    let (rest, full) = if app.look().app.accent_controls || app.accent_controls {
        (accent, accent)
    } else {
        (theme::text_dim(), theme::text())
    };
    ui.painter()
        .rect_filled(fill, 2.0, theme::lerp_color(rest, full, vh));
    ui.painter()
        .circle_filled(pos2(fill.right(), track_r.center().y), 2.0 + 4.5 * vh, full);
    if let Some(p) = vresp.interact_pointer_pos()
        && (vresp.dragged() || vresp.clicked())
    {
        app.audio
            .set_volume(((p.x - track_r.left()) / track_r.width()).clamp(0.0, 1.0));
    }
    if vresp.hovered() {
        let scroll = super::autoscroll::wheel_y(ui);
        if scroll != 0.0 {
            app.audio
                .set_volume((vol + scroll * app.volume_per_px()).clamp(0.0, 1.0));
        }
    }
    if vh > 0.0 {
        // Where the volume is now, after this frame's drag or scroll. Above everything,
        // so the player bar's popup slider doesn't cut it off.
        let now = app.audio.volume();
        let at = pos2(track_r.left() + track_r.width() * now, track_r.top() - 12.0);
        let layer = egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with((salt, "pct")));
        ui.ctx().layer_painter(layer).text(
            at,
            Align2::CENTER_BOTTOM,
            format!("{}%", (now * 100.0).round()),
            theme::semibold(12.0),
            theme::with_alpha(theme::text(), vh),
        );
    }
}

// ------------------------------------------------------------------ queue drawer

/// The player bar's right-hand buttons, with `fold` of the bar's buttons folded away (see
/// `song_left_fold`): now playing, the mini player, the queue, lyrics and where it plays,
/// 40 apart. Volume and speed aside.
fn bar_right_buttons(fold: usize) -> f32 {
    // The five buttons drawn from the right (now playing, mini, queue, lyrics, play on),
    // minus what has folded away, plus the volume-normalization button while it shows (fold < 4).
    ((5 - fold.min(3) - usize::from(fold >= 6)) + usize::from(fold < 4)) as f32 * 40.0
}

/// One of the player bar's transport buttons, `dx` off its middle `center` with its icon
/// `size`, as the theme spreads (`look[0]`) and scales (`look[1]`) them.
fn transport_button(center: egui::Pos2, dx: f32, size: f32, look: [f32; 2]) -> Rect {
    Rect::from_center_size(
        center + vec2(dx * look[0], 0.0),
        Vec2::splat(size * look[1] + 16.0),
    )
}

/// How far the player bar's transport buttons sit from its middle, `tight`ened or not:
/// shuffle and repeat, then previous and next.
fn transport_dx(tight: bool) -> (f32, f32) {
    if tight { (108.0, 56.0) } else { (124.0, 64.0) }
}

/// Half the player bar's transport as it's drawn: to repeat's far edge, or with shuffle
/// and repeat folded away (`fold` 4 on), to next's.
fn transport_half(tight: bool, fold: usize, look: [f32; 2]) -> f32 {
    let (outer, inner) = transport_dx(tight);
    let end = if fold >= 4 {
        transport_button(egui::Pos2::ZERO, inner, 22.0, look)
    } else {
        transport_button(egui::Pos2::ZERO, outer, 18.0, look)
    };
    end.right()
}

/// With the song on the left of a bar spanning `row`, the transport's middle, `half` its
/// half width: the bar's, or off it so it never runs under the volume's icon (32, and a
/// few points before it) and the buttons, `right` wide, right of it, nor, if it can help
/// it, past the bar's left or under the song's title starting at `song_x`, at its least
/// width, and its buttons, `tail` wide, after it.
fn transport_mid(row: egui::Rangef, half: f32, right: f32, song_x: Option<f32>, tail: f32) -> f32 {
    let least = song_x.map_or(row.min, |x| x + MIN_TITLE_W + tail + 32.0) + half;
    row.center().max(least).min(row.max - right - 36.0 - half)
}

/// The song's heart and menu, and its thumbs-down if `dislike`, as wide as they take, `fold`
/// of the bar's buttons folded away: the heart and menu go at 5, a disliked song's thumb stays.
fn least_tail(fold: usize, dislike: bool) -> f32 {
    match (fold >= 5, dislike) {
        (true, false) => 0.0,
        (true, true) => 36.0,
        (false, false) => 80.0,
        (false, true) => 116.0,
    }
}

/// Whether the thumbs-down has room beside the song's heart and menu, its title starting at
/// `song_x` and the transport at `end`: it's the first to make way for the title.
fn dislike_fits(end: f32, song_x: f32) -> bool {
    end - 32.0 - least_tail(0, true) - song_x >= DISLIKE_TITLE_W
}

/// With the song on the left of a bar spanning `row`, its title starting at `song_x`, the
/// buttons right of the transport `right` wide, `fold` of the bar's buttons folded away and
/// the time `time_w` wide: (the transport tightened, half its width, its middle, the room
/// between it and those buttons). The drawing and `song_left_fold` both go by it.
fn left_transport(
    row: egui::Rangef,
    song_x: Option<f32>,
    right: f32,
    time_w: f32,
    fold: usize,
    disliked: bool,
    look: [f32; 2],
) -> (bool, f32, f32, f32) {
    let at = |tight: bool| {
        let half = transport_half(tight, fold, look);
        let mid = transport_mid(row, half, right, song_x, least_tail(fold, disliked));
        (half, mid, row.max - right - (mid + half + 12.0))
    };
    let tight = at(false).2 < 140.0 + time_w;
    let (half, mid, free) = at(tight);
    (tight, half, mid, free)
}

/// With the song on the left of a bar spanning `row`, its title starting at `song_x` (none
/// without a song), and `speed` wide for the speed button: how many of the buttons that have
/// another way in fold away. A window about as narrow as it gets, or narrower still, as a tiling
/// window manager makes it (#685), gives them up in turn, until the transport fits in the bar and
/// the title has its least width before it: where it plays (in Settings), the mini player and
/// lyrics (in the command palette), shuffle and repeat (both), the song's heart and menu (a right
/// click on the song has them), the queue (Q).
fn song_left_fold(
    row: egui::Rangef,
    song_x: Option<f32>,
    speed: f32,
    time_w: f32,
    disliked: bool,
    look: [f32; 2],
) -> usize {
    (0..6)
        .find(|&fold| {
            let (_, half, mid, _) = left_transport(
                row,
                song_x,
                bar_right_buttons(fold) + speed,
                time_w,
                fold,
                disliked,
                look,
            );
            let left = mid - half;
            left >= row.min - 0.5
                && song_x.is_none_or(|x| {
                    left - 32.0 - least_tail(fold, disliked) - x >= MIN_TITLE_W - 0.01
                })
        })
        .unwrap_or(6)
}

/// With the song in the middle of the bar and the transport's middle at `transport_x`, the
/// least the cover's middle can be, the cover `art_side` wide: clear of where the transport
/// ends, `fold` of the bar's buttons folded away.
fn cover_least_x(transport_x: f32, fold: usize, look: [f32; 2], art_side: f32) -> f32 {
    transport_x + transport_half(false, fold, look) + 10.0 + art_side / 2.0
}

/// The side Up next's width: narrowest, as it starts, and widest.
pub const QUEUE_W: (f32, f32, f32) = (300.0, 340.0, 720.0);
/// What the page keeps beside a widened Up next.
pub const QUEUE_PAGE_MIN: f32 = 480.0;

/// The width saved, or as it starts.
pub fn load_queue_w(saved: Option<String>) -> f32 {
    saved
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(QUEUE_W.1)
        .clamp(QUEUE_W.0, QUEUE_W.2)
}

/// How wide Up next is drawn: as dragged, within `room`, but never narrower than its least.
pub fn queue_w(app: &App, room: f32) -> f32 {
    app.queue_w.min(room).max(QUEUE_W.0)
}

/// Up next's left edge (`panel` is the panel): drag it to make Up next wider or narrower,
/// within `room`; a double click puts it back.
pub fn queue_resize_handle(app: &mut App, ctx: &egui::Context, panel: Rect, room: f32) {
    // Below the title bar's row, which moves the window, and mostly over the panel: the
    // page's scroll bar is just left of it.
    let edge = Rect::from_min_max(
        pos2(panel.left() - 2.0, panel.top() + super::titlebar::HEIGHT),
        pos2(panel.left() + 5.0, panel.bottom()),
    );
    egui::Area::new(egui::Id::unique("queue-resize"))
        .order(egui::Order::Middle)
        .fixed_pos(edge.min)
        .show(ctx, |ui| {
            let resp = ui
                .allocate_rect(edge, Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if resp.dragged() {
                // Leftwards is wider. From the width drawn, so a drag starts where the edge is.
                let from = app.queue_w.min(room).max(QUEUE_W.0);
                app.queue_w =
                    (from - resp.drag_delta().x).clamp(QUEUE_W.0, room.clamp(QUEUE_W.0, QUEUE_W.2));
            }
            if resp.double_clicked() {
                app.queue_w = QUEUE_W.1;
            }
            let shown = theme::anim_bool(
                ctx,
                "queue-resize-hover",
                resp.hovered() || resp.dragged(),
                0.12,
            );
            if shown > 0.0 {
                let x = panel.left() + 1.0;
                ui.painter().line_segment(
                    [pos2(x, edge.top()), pos2(x, edge.bottom())],
                    egui::Stroke::new(2.0, theme::with_alpha(theme::text(), 0.3 * shown)),
                );
            }
        });
}

pub fn queue_drawer(app: &mut App, ui: &mut Ui) {
    // Below the window buttons when they're over the drawer's top, not beside them: its
    // Close next to the window's own was easy to mix up.
    let top = ui.cursor().min.y;
    if let Some(b) = super::titlebar::buttons_rect(ui.ctx())
        .filter(|b| b.left() < ui.max_rect().right() && b.bottom() > top)
    {
        ui.add_space(b.bottom() + 8.0 - top);
    }
    let q = &app.look().app;
    // The card is dark in light mode too: what's on it stays white.
    let mut white_on_card = false;
    if q.queue_card
        && !crate::covers::hidden()
        && let Some(t) = app.current().cloned()
    {
        // The heading on a card of what's playing.
        let r = Rect::from_min_size(
            ui.cursor().min - vec2(4.0, 6.0),
            vec2(ui.available_width() + 8.0, 44.0),
        );
        widgets::paint_song_cover_fill(ui, r, &t, Color32::from_gray(110));
        ui.painter().rect_filled(r, 0.0, theme::shade(0.35));
        white_on_card = theme::light();
    }
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = if white_on_card {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                let resp = named(resp, crate::tr!("ui-close-queue"))
                    .on_hover_text(crate::tr!("ui-close-queue"))
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
                ui.painter().circle_filled(
                    r.center(),
                    16.0,
                    theme::with_alpha(Color32::WHITE, 0.15 * h),
                );
                widgets::focus_ring(ui, &resp, r, 16.0);
                icon_at(ui, r.center(), icon::X, 16.0, Color32::WHITE);
                resp
            } else {
                icon_button(ui, icon::X, 16.0, crate::tr!("ui-close-queue"), false)
            };
            if close.clicked() {
                app.queue_open = false;
            }
            // Picking songs out of the queue, for what to do with them at once below the
            // list: Clear queue and Save queue stand down, so neither reads as working on
            // just the picks.
            let picking = app.queue.sel.on;
            if !picking {
                // Left of Close, with more in the queue than the song playing.
                if app.queue.entries.len() > usize::from(app.queue.index.is_some())
                    && icon_button(ui, icon::TRASH_2, 15.0, crate::tr!("ui-clear-queue"), false)
                        .clicked()
                {
                    app.actions.push(Action::QueueClear);
                }
                // Left of Clear queue, signed in: all of it into a new playlist or one of yours.
                if app.logged_in
                    && !app.queue.entries.is_empty()
                    && icon_button(
                        ui,
                        icon::LIST_PLUS,
                        15.0,
                        crate::tr!("ui-save-queue"),
                        false,
                    )
                    .clicked()
                {
                    app.actions
                        .push(Action::AddToPlaylist(app.queue.songs_once()));
                }
            }
            // Left of Save queue: the picks' own button.
            if !app.queue.entries.is_empty() {
                let what = if picking {
                    crate::tr!("ui-done")
                } else {
                    crate::tr!("ui-select")
                };
                if icon_button(ui, icon::LIST_CHECKS, 15.0, what, false).clicked() {
                    if picking {
                        app.queue.sel.clear();
                    } else {
                        app.queue.sel.start();
                    }
                }
            }
            // The heading last, in what's left: a long translation is cut short, not drawn under the buttons.
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let label = crate::tr!("ui-up-next");
                let (label, size) = if q.queue_upper {
                    (crate::i18n::upper(label), 13.0)
                } else {
                    (label.to_owned(), 20.0)
                };
                let font = theme::bold(size);
                // Cut at its end, which in Arabic is its left: egui's own truncation keeps the end.
                let (r, resp) = ui.allocate_exact_size(
                    vec2(ui.available_width(), ui.fonts_mut(|f| f.row_height(&font))),
                    Sense::hover(),
                );
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
                text_at(
                    ui,
                    r.min,
                    &label,
                    font,
                    if white_on_card {
                        Color32::WHITE
                    } else {
                        theme::text()
                    },
                    r.width(),
                );
            });
        });
    });
    ui.add_space(8.0);
    queue_list(app, ui, "drawer");
}

/// "Play similar songs automatically". A long translation wraps: one wider than Up next
/// would widen it past the window, and the page would take that overflow, over the drawer.
fn autoplay_toggle(ui: &mut Ui, on: &mut bool, pad: f32, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(pad);
        widgets::check(ui, on, text);
    });
}

/// "Playing from playlist", and its name, which opens it when clickable.
fn playing_from(app: &mut App, ui: &mut Ui) {
    let Some((label, name, origin)) = app.playing_from() else {
        return;
    };
    ui.label(
        egui::RichText::new(label)
            .font(theme::regular(12.5))
            .color(theme::text_dim()),
    );
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    let (r, elided) = widgets::text_at_elided(
        ui,
        pos2(rect.left(), rect.top() + 1.0),
        &name,
        theme::semibold(15.0),
        theme::text(),
        w,
    );
    let sense = if origin.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = named(
        ui.interact(r, ui.scope_id().with("playing-from"), sense),
        &name,
    );
    let resp = if origin.is_some() {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let resp = if elided {
        resp.on_hover_text(&name)
    } else {
        resp
    };
    if let Some(origin) = origin {
        if resp.hovered() {
            ui.painter().hline(
                r.x_range(),
                r.bottom(),
                egui::Stroke::new(1.0, theme::text()),
            );
        }
        if resp.clicked() {
            app.actions.push(Action::OpenPlayingFrom(origin));
        }
    }
    ui.add_space(8.0);
}

/// Up next's scroll area, for `n` songs and `extra` space among them. A new current song
/// (`at`: its index and id), or a new queue, brings it to the top of the list, as far as the
/// list can scroll. After a drop (see `queue_dropped`) the list stays where it is.
fn queue_area(
    ui: &Ui,
    salt: &str,
    at: (Option<usize>, Option<String>),
    n: usize,
    extra: f32,
) -> egui::ScrollArea {
    let area = egui::ScrollArea::vertical()
        .id_salt(("queue", salt))
        .auto_shrink(false);
    let shown = egui::Id::unique(("queue-at", salt));
    // Taken whether or not the place changed: it's for the drop just made, not a later one.
    let dropped = ui.data_mut(|d| d.remove_temp::<Option<String>>(queue_dropped_id(salt)));
    if ui
        .data(|d| d.get_temp::<(Option<usize>, Option<String>)>(shown))
        .as_ref()
        == Some(&at)
    {
        return area;
    }
    let (h, view) = (widgets::row_height(ui), ui.available_height());
    let row = at.0.unwrap_or(0) as f32 * h;
    let stay = dropped.is_some_and(|id| id == at.1);
    ui.data_mut(|d| d.insert_temp(shown, at));
    if stay {
        return area;
    }
    // Past the last song it would spring back up.
    area.vertical_scroll_offset(row.min(n as f32 * h + extra - view).max(0.0))
}

/// A song was let go in Up next while `playing` (its id) plays. The drop is done before the
/// list is next built, and may give that song another place: the list stays put for it then.
fn queue_dropped(ui: &Ui, salt: &str, playing: Option<String>) {
    ui.data_mut(|d| d.insert_temp(queue_dropped_id(salt), playing));
}

fn queue_dropped_id(salt: &str) -> egui::Id {
    egui::Id::unique(("queue-dropped", salt))
}

/// Room under the last song for the pick bar.
const PICK_BAR_ROOM: f32 = 64.0;

/// The chips over a radio's songs, in one row that scrolls sideways: each puts another mix
/// in the place of the radio songs to come. Not for a jam's guest, whose queue is the host's,
/// nor while a phone plays, whose queue is its own.
fn radio_chips(app: &mut App, ui: &mut Ui, pad: f32, salt: &str) {
    let theirs = app.jam.guest() || app.phone_plays();
    if app.queue.chips_shown(theirs).is_empty() {
        return;
    }
    ui.add_space(6.0);
    let pending = app.radio_chip_pending();
    let mut picked = None;
    ui.scope(|ui| {
        // A plain mouse wheel scrolls it too.
        ui.style_mut().always_scroll_the_only_direction = true;
        egui::ScrollArea::horizontal()
            .id_salt(("radio-chips", salt))
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    for c in &app.queue.chips {
                        let on = pending.map_or(c.selected, |mix| c.mix == mix);
                        if widgets::chip(ui, &c.title, on).clicked() && !on {
                            picked = Some(c.mix.clone());
                        }
                    }
                });
            });
    });
    if let Some(mix) = picked {
        app.actions.push(Action::RadioChip(mix));
    }
}

/// The whole queue, scrolled to the current song when it changes: the songs already
/// played are above it. Shared by the drawer and now playing.
pub fn queue_list(app: &mut App, ui: &mut Ui, salt: &str) {
    let rows = super::pages::Rows::new(app, ui.input(|i| i.time)).without_replay();
    let q = app.look().app.queue_look;
    let differs = q.thumb_radius.is_some()
        || q.radius.is_some()
        || q.pad.is_some()
        || q.hover_border.is_some()
        || q.image_zoom.is_some()
        || q.image_dim.is_some();
    if app.queue.entries.is_empty() {
        app.queue.sel.clear();
        ui.label(egui::RichText::new(crate::tr!("ui-empty-queue")).color(theme::text_dim()));
        return;
    }
    // Picking songs out of the queue: checkboxes lead the rows, clicks pick (Shift-click a
    // run of them), and a bar below takes what the picks are for.
    let picking = app.queue.sel.on;
    let start = app.queue.index.unwrap_or(0);
    // Above the list, so they stay in sight however far up it's scrolled.
    playing_from(app, ui);
    autoplay_toggle(
        ui,
        &mut app.autoplay,
        q.side_pad,
        crate::tr!("ui-auto-similar"),
    );
    if app.jam.is_host() {
        super::jam::order_row(app, ui, q.side_pad);
    }
    radio_chips(app, ui, q.side_pad, salt);
    ui.add_space(6.0);
    let at = (app.queue.index, app.queue.current().map(|t| t.id.clone()));
    // The space under the current song, and the pick bar's.
    let extra = if app.queue.index.is_some() {
        q.current_gap
    } else {
        0.0
    } + if picking { PICK_BAR_ROOM } else { 0.0 };
    let area = queue_area(ui, salt, at, app.queue.entries.len(), extra);
    ui.data_mut(|d| d.insert_temp(egui::Id::unique("in-queue"), differs));
    // A pick made while picking goes on `sel` once the list is done with `app.queue`; the
    // click itself is read inside, where it's borrowed.
    let phone_plays = app.phone_plays();
    let mut picked_click = None;
    let mut played_click = false;
    area.show(ui, |ui| {
        let accent = app.accent_color();
        // Songs played from your own playlist can come out of it, by their row.
        let (editing, deleting) = (app.editing(), app.deleting().map(str::to_owned));
        let lists = &app.lists;
        let own_row = |e: &super::queue::Entry| {
            e.row.clone().filter(|r| {
                editing && super::collections::own_row_in(lists, deleting.as_deref(), r).is_some()
            })
        };
        let (queue_state, liked, acts, has_current, drag, picked_click, played_click) = (
            &app.queue,
            &app.liked,
            &mut app.actions,
            app.queue.index.is_some(),
            &mut app.row_drag,
            &mut picked_click,
            &mut played_click,
        );
        let queue = &queue_state.entries;
        let dur_w = widgets::list_dur_w(queue.iter().map(|e| &e.track));
        // Songs can be dragged into another order, those played and the one playing too, and
        // songs dragged in from other lists land where they're let go; in a jam, by the host.
        // Not while picking: the picks go by place, so nothing moves.
        let (list, movable) = (egui::Id::unique(("queue", salt)), !app.jam.guest());
        let gap = if has_current { q.current_gap } else { 0.0 };
        // The songs below the current one are `gap` lower.
        let top = ui.cursor().top();
        widgets::visible_rows_gap(ui, queue.len(), start, gap, |ui, i| {
            let entry = &queue[i];
            let t = &entry.track;
            let current = i == start && has_current;
            if movable && !picking {
                row_drag::grip_entry(ui, drag, list, i, entry);
            }
            let queue_remove = (!current && drag.is_none() && !picking).then_some(i);
            // A jam's songs say who added them, and Smart shuffle's say so.
            let (added, smart_shuffle) = match entry.jam.as_ref().and_then(|j| j.by.as_deref()) {
                Some(name) => (Some(crate::tr!("player-added-by", name = name)), false),
                None if queue_state.is_mixed(&t.id) => {
                    (Some(crate::tr!("settings-smart-shuffle").to_owned()), true)
                }
                None => (None, false),
            };
            let remove = own_row(entry).map(widgets::RemoveFrom::Queued);
            let o = widgets::RowOpts {
                current,
                added,
                smart_shuffle,
                remove,
                queue_remove,
                dur_w,
                selected: picking.then(|| queue_state.sel.rows.contains(&i)),
                focused: Some(queue_state.sel.is_focused(i)),
                hidden: queue_state.skips(&app.hiding, t),
                ..rows.opts(liked, t, None, false)
            };
            let resp = widgets::track_row(ui, t, &o, acts);
            // Ctrl-click picks one, Shift-click a run of them, a plain one while picking
            // toggles, and with Double-click to play highlights it alone: the playing row
            // behaves like the rest.
            let click = widgets::row_click(ui, &resp, false, picking, queue_state.sel.mode);
            if let Some(pick) = click.pick {
                *picked_click = Some((i, pick));
            }
            if click.play {
                *played_click = true;
                // The playing row pauses/resumes instead of doing nothing.
                acts.push(if current {
                    Action::TogglePlay
                } else {
                    Action::QueueJump(i)
                });
            }
        });
        let rows = row_drag::Rows {
            top,
            first: 0,
            lowest: 0,
            end: queue.len(),
            accent,
            spaced: (gap > 0.0).then_some((start, gap)),
        };
        let playing = || queue_state.current().map(|t| t.id.clone());
        if let Some(d) = row_drag::feedback(ui, drag, list, rows) {
            queue_dropped(ui, salt, playing());
            acts.push(Action::QueueMove {
                from: d.from,
                gap: d.gap,
                id: d.id,
                entry: d.entry,
            });
        }
        if movable && let Some((gap, track)) = row_drag::receive(ui, drag, list, rows) {
            queue_dropped(ui, salt, playing());
            acts.push(Action::QueueInsert { gap, track });
        }
        // Room under the last song for the pick bar or floating Reshuffle pill, so it scrolls clear.
        let show_reshuffle = !picking
            && !phone_plays
            && queue_state.shuffled()
            && movable
            && queue_state.index.map_or(queue.len(), |i| i + 1) + 1 < queue.len();
        if picking {
            ui.add_space(PICK_BAR_ROOM);
        } else if show_reshuffle {
            ui.add_space(52.0);
        }
    });
    if let Some((i, pick)) = picked_click {
        app.queue.sel.click(i, pick);
    } else if played_click {
        app.queue.sel.focused = None;
    }
    let show_reshuffle = !picking
        && !phone_plays
        && app.queue.shuffled()
        && !app.jam.guest()
        && app.queue.index.map_or(app.queue.entries.len(), |i| i + 1) + 1 < app.queue.entries.len();
    if picking {
        pick_bar(app, ui.ctx(), ui.max_rect(), salt);
    } else if show_reshuffle {
        reshuffle_pill(app, ui.ctx(), ui.max_rect(), salt);
    }
    ui.data_mut(|d| d.insert_temp(egui::Id::unique("in-queue"), false));
}

/// Floating pill over the bottom-center of the queue when shuffle or smart shuffle is on,
/// letting the listener freshly reorder the upcoming songs without toggling shuffle off and on.
fn reshuffle_pill(app: &mut App, ctx: &egui::Context, area: Rect, salt: &str) {
    let smart = app.smart_shuffle;
    let mut clicked = false;
    egui::Area::new(egui::Id::unique(("queue-reshuffle-pill", salt)))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(area.center().x, area.bottom() - 14.0))
        .show(ctx, |ui| {
            let label = crate::tr!("player-reshuffle");
            let font = theme::semibold(13.0);
            let galley = ui
                .painter()
                .layout_no_wrap(label.to_owned(), font, theme::text());
            let icon_w = 15.0;
            let gap = 7.0;
            let pad_x = 16.0;
            let h = 34.0;
            let w = pad_x + icon_w + gap + galley.size().x + pad_x;
            let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let hovered = resp.hovered();
            let pressed = resp.is_pointer_button_down_on();
            let fill = if pressed {
                theme::menu_fill_solid().gamma_multiply(0.85)
            } else if hovered {
                theme::menu_fill_solid().lerp_to_gamma(theme::text(), 0.08)
            } else {
                theme::menu_fill_solid()
            };
            let shadow = egui::epaint::Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: theme::shade(0.22),
            };
            ui.painter()
                .add(shadow.as_shape(rect, egui::CornerRadius::same((h / 2.0) as u8)));
            ui.painter().rect(
                rect,
                egui::CornerRadius::same((h / 2.0) as u8),
                fill,
                egui::Stroke::new(1.0, theme::glass(if hovered { 0.18 } else { 0.10 })),
                egui::StrokeKind::Inside,
            );
            let fg = theme::text();
            let icon_center = pos2(rect.left() + pad_x + icon_w / 2.0, rect.center().y);
            if smart {
                super::vector::lucide(
                    ui,
                    super::vector::SMART_SHUFFLE,
                    icon_center,
                    15.0,
                    app.accent_color(),
                );
            } else {
                ui.painter().text(
                    icon_center,
                    Align2::CENTER_CENTER,
                    icon::SHUFFLE.to_string(),
                    theme::icon_font(15.0),
                    app.accent_color(),
                );
            }
            ui.painter().galley(
                pos2(
                    rect.left() + pad_x + icon_w + gap,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                fg,
            );
            if resp.clicked() {
                clicked = true;
            }
        });
    if clicked {
        app.actions.push(Action::Reshuffle);
    }
}

/// While picking songs out of the queue (#754): what to do with the picks, floating over
/// the bottom of the list (`area`). Shift+arrows extend the pick, Ctrl+A (Cmd+A on macOS) picks all of them.
fn pick_bar(app: &mut App, ctx: &egui::Context, area: Rect, salt: &str) {
    let n = app.queue.entries.len();
    // Keys the picks answer to, with nothing in front of them and no box to type into.
    let covered = egui::Popup::is_any_open(ctx)
        || ctx.memory(|m| m.top_modal_layer()).is_some()
        || app.dialog.is_some()
        || app.hotkeys.capturing();
    let (mut extend, mut all) = (None, false);
    if !covered && !ctx.egui_wants_keyboard_input() {
        // Shift+arrows walk the pick, and with just Shift, so a caret or a listbox
        // elsewhere keeps its own; Ctrl+A takes (or leaves) all of them.
        let shifted = |key: egui::Key| {
            ctx.input(|i| {
                i.events.iter().any(|e| matches!(e, egui::Event::Key { key: which, pressed: true, modifiers, .. } if *which == key && modifiers.shift && !modifiers.ctrl && !modifiers.alt && !modifiers.command && !modifiers.mac_cmd))
            })
        };
        extend = if shifted(egui::Key::ArrowDown) {
            Some(true)
        } else if shifted(egui::Key::ArrowUp) {
            Some(false)
        } else {
            None
        };
        all = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A));
    }
    if let Some(down) = extend {
        let from = app.queue.sel.cursor.or(app.queue.sel.anchor).unwrap_or(0);
        let to = if down {
            (from + 1).min(n - 1)
        } else {
            from.saturating_sub(1)
        };
        let anchor = app.queue.sel.anchor.unwrap_or(from);
        app.queue.sel.rows = (anchor.min(to)..=anchor.max(to)).collect();
        app.queue.sel.cursor = Some(to);
        app.queue.sel.anchor = Some(anchor);
    }
    if all {
        app.queue.sel.pick_all(n);
    }
    let mut acts = Vec::new();
    egui::Area::new(egui::Id::unique(("queue-pick-bar", salt)))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(area.center().x, area.bottom() - 14.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::menu_fill_solid())
                .corner_radius(ui.visuals().menu_corner_radius)
                .inner_margin(egui::Margin {
                    left: 20,
                    right: 10,
                    top: 8,
                    bottom: 8,
                })
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: theme::shade(0.45),
                })
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let picked = app.queue.sel.rows.len();
                        let count = if picked == 0 {
                            crate::tr!("ui-select-songs").to_owned()
                        } else {
                            crate::tr!("ui-selected-count", count = picked)
                        };
                        ui.label(
                            egui::RichText::new(count)
                                .font(theme::semibold(14.0))
                                .color(theme::text()),
                        );
                        ui.add_space(6.0);
                        if picked > 0 {
                            // The picks in queue order, into a playlist of the listener's.
                            if widgets::icon_button(
                                ui,
                                icon::LIST_PLUS,
                                16.0,
                                crate::tr!("ui-add-playlist"),
                                false,
                            )
                            .clicked()
                            {
                                acts.push(Action::AddToPlaylist(
                                    app.queue
                                        .sel
                                        .rows
                                        .iter()
                                        .filter_map(|&i| app.queue.entries.get(i))
                                        .map(|e| e.track.clone())
                                        .collect(),
                                ));
                            }
                            if widgets::icon_button(
                                ui,
                                icon::TRASH_2,
                                15.0,
                                crate::tr!("ui-remove-queue"),
                                false,
                            )
                            .clicked()
                            {
                                acts.push(Action::QueueRemoveMany(
                                    app.queue.sel.rows.iter().copied().collect(),
                                ));
                            }
                        }
                        if widgets::icon_button(
                            ui,
                            icon::LIST_CHECKS,
                            15.0,
                            if picked == n {
                                crate::tr!("ui-select-none")
                            } else {
                                crate::tr!("ui-select-all")
                            },
                            false,
                        )
                        .clicked()
                        {
                            app.queue.sel.pick_all(n);
                        }
                        if widgets::icon_button(
                            ui,
                            icon::X,
                            16.0,
                            crate::tr!("ui-done-selecting"),
                            false,
                        )
                        .clicked()
                        {
                            app.queue.sel.clear();
                        }
                    });
                });
        });
    // What the picks were for: with them gone, picking is done. Signed out, adding them to a
    // playlist only asks to sign in, so they stay picked.
    if !acts.is_empty() {
        if app.logged_in || !matches!(acts[..], [Action::AddToPlaylist(_)]) {
            app.queue.sel.clear();
        }
        app.actions.extend(acts);
    }
}

// ------------------------------------------------------------------ toast

pub(super) fn toast_hovered(ctx: &egui::Context) -> bool {
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("toast"));
    ctx.pointer_hover_pos().is_some_and(|pointer| {
        ctx.memory(|m| {
            m.areas().is_visible(&layer)
                && m.area_rect(layer.id).is_some_and(|r| r.contains(pointer))
        })
    })
}

/// Timed by `super::clock`, as the toast's time runs out in `logic`.
pub fn toast(app: &mut App, ctx: &egui::Context) {
    let now = super::clock();
    let Some((msg, shown)) = &app.toast else {
        return;
    };
    if *shown < 0.0 {
        return;
    }
    let (msg, shown) = (msg.clone(), *shown);
    let age = (now - shown) as f32;
    let tl = app.look().app.toast_look.clone();
    let hold = app.toast_hold();
    let undo = app.undo.as_ref().map(|u| u.button());
    let folder = app.shown_folder().cloned();
    // With animations off it's there from its first frame, not a frame later.
    let shown = if theme::anim_off() {
        1.0
    } else {
        theme::ease_out(age / theme::secs(0.25) as f32)
    };
    let t = shown * (1.0 - ((age - hold) / theme::secs(0.4) as f32).clamp(0.0, 1.0));
    let screen = ctx.content_rect();
    let (mut clicked, mut open) = (false, false);
    egui::Area::new(egui::Id::unique("toast"))
        .order(egui::Order::Tooltip)
        .pivot(Align2::CENTER_BOTTOM)
        // Above the player bar; in the mini player, over the strip's middle.
        .fixed_pos(Pos2::new(
            screen.center().x,
            if screen.height() < 200.0 {
                screen.center().y + 22.0
            } else {
                screen.bottom() - 104.0
            } + 14.0 * (1.0 - t),
        ))
        .show(ctx, |ui| {
            ui.set_opacity(t);
            let glass = app
                .look()
                .app
                .glass
                .toast
                .filter(|_| crate::shader::glass_ready());
            // One radius for the frost and the frame, so the frost doesn't show past a capped corner.
            let radius = tl.radius.clamp(0.0, 40.0);
            if let (Some(g), Some(last)) = (
                glass,
                ctx.memory(|m| m.area_rect(egui::Id::unique("toast"))),
            ) {
                crate::shader::frost(
                    ui.painter(),
                    last,
                    crate::shader::Frost {
                        look: g,
                        radius,
                        opacity: t,
                        fade: 0.0,
                    },
                );
            }
            egui::Frame::new()
                .fill(
                    match crate::preset::colour(&tl.color).filter(|_| !theme::light()) {
                        // A pale see-through toast under light text only works frosted.
                        Some(c)
                            if glass.is_none()
                                && tl.alpha < 0.6
                                && tl.text_color.is_empty()
                                && c.r() as u32 + c.g() as u32 + c.b() as u32 > 380 =>
                        {
                            theme::menu_fill_solid()
                        }
                        Some(c) => theme::with_alpha(
                            c,
                            if glass.is_some() {
                                tl.alpha
                            } else {
                                tl.alpha.max(0.85)
                            },
                        ),
                        None if glass.is_some() => theme::menu_fill(),
                        None => theme::menu_fill_solid(),
                    },
                )
                .stroke(if tl.border[1] > 0.0 {
                    egui::Stroke::new(tl.border[1], theme::glass(tl.border[0]))
                } else if glass.is_some() {
                    ui.style().visuals.window_stroke
                } else {
                    egui::Stroke::NONE
                })
                .corner_radius(radius as u8)
                .inner_margin(egui::Margin::symmetric(18, 12))
                .shadow(if glass.is_some() {
                    ui.style().visuals.popup_shadow
                } else {
                    egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: theme::shade(0.45),
                    }
                })
                .show(ui, |ui| {
                    ui.set_max_width(520.0);
                    let color = crate::preset::colour(&tl.text_color)
                        .filter(|_| !theme::light())
                        .unwrap_or_else(theme::text);
                    ui.horizontal(|ui| {
                        ui.label(widgets::ui_text(&msg, theme::regular(14.0), color));
                        // A link-like button after the message: Undo or Change, or an export's Open folder.
                        let button = |ui: &mut Ui, label: &str, tip: Option<&str>| {
                            ui.add_space(10.0);
                            let text = ui.painter().layout_no_wrap(
                                label.to_owned(),
                                theme::semibold(14.0),
                                color,
                            );
                            let (r, resp) = ui.allocate_exact_size(text.size(), Sense::click());
                            let mut resp =
                                named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if let Some(tip) = tip {
                                resp = resp.on_hover_text(tip);
                            }
                            if resp.hovered() {
                                ui.painter().hline(
                                    r.x_range(),
                                    r.bottom(),
                                    egui::Stroke::new(1.0, color),
                                );
                            }
                            widgets::focus_ring(ui, &resp, r.expand(3.0), 4.0);
                            ui.painter().galley(r.min, text, color);
                            resp.clicked()
                        };
                        if let Some((label, tip)) = undo {
                            clicked = button(ui, label, tip);
                        } else if folder.is_some() {
                            open = button(ui, crate::tr!("nav-open-folder"), None);
                        }
                    });
                });
        });
    if clicked {
        app.actions.push(Action::Undo);
    }
    if open && let Some(dir) = folder {
        crate::downloads::open_dir(&dir);
    }
    // Frames only while it fades in or out; in between it just waits.
    if (theme::secs(0.25) as f32..hold).contains(&age) {
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(hold - age));
    } else if age < hold + theme::secs(0.4) as f32 {
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BG_BRIGHTNESS, BG_SPEED, MIN_TITLE_W, QUEUE_W, SignInRoom, Tempo, autoplay_toggle,
        bar_right_buttons, corner_inset, cover_least_x, cover_play_rect, dislike_fits,
        fitted_sidebar_w, floating_rect, floating_rect_beside, least_tail, left_transport,
        load_anim_speed, load_factor, load_queue_w, logo_in_bar, parse_sidebar_w, save_anim_speed,
        search_box_layout, sign_in_room, song_left_fold, tempo_parts, transport_button,
        transport_dx, transport_half,
    };

    /// The bars take a flat page colour, and are unchanged without one.
    #[test]
    fn a_long_label_takes_its_room_from_the_other_chips_not_from_beside_them() {
        use super::share_out;
        // They fit alike.
        assert_eq!(share_out(&[60.0, 50.0, 70.0], 216.0), [72.0; 3]);
        // "Big hall" needs more: the row still ends where the sliders do.
        assert_eq!(share_out(&[64.0, 50.0, 76.0], 216.0), [70.0, 70.0, 76.0]);
        // Two long ones, the second only once the first has its room.
        assert_eq!(share_out(&[100.0, 40.0, 70.0], 216.0), [100.0, 46.0, 70.0]);
        assert_eq!(share_out(&[80.0], 228.0), [228.0]);
    }

    #[test]
    fn bars_follow_a_flat_background() {
        let look = &crate::preset::all()[0];
        let c = egui::Color32::from_rgb(10, 80, 120);
        assert_eq!(super::bar_fill(Some(c), look, 0.5), c);
        assert_ne!(super::bar_fill(None, look, 1.0), c);
    }

    /// A line along a rounded bar's edge starts where the corner leaves room for it: at the
    /// bar's side once it's as deep as the corner, and a pill's furthest in.
    #[test]
    fn an_edge_line_starts_where_the_corner_does() {
        assert_eq!(corner_inset(0.0, 3.0), 0.0);
        assert_eq!(corner_inset(4.0, 5.0), 0.0);
        assert_eq!(corner_inset(18.0, 0.0), 18.0);
        // 3-4-5: 2 down a corner of 5 is 3 down from its middle, 4 out from it.
        assert_eq!(corner_inset(5.0, 2.0), 1.0);
        for depth in [3.0, 5.0] {
            assert!(
                corner_inset(18.0, depth) < corner_inset(43.0, depth)
                    && corner_inset(43.0, depth) < 43.0
            );
        }
    }

    /// Beside a sidebar as tall as the window, the floating bar is in the middle of the window
    /// or of what's beside the sidebar, and never over the sidebar.
    #[test]
    fn a_floating_bar_keeps_clear_of_a_full_height_sidebar() {
        use crate::preset::{BarAlign, Preset};
        // The sidebar is 236 wide, the bar's margin 14.
        let at = |window: f32, align: BarAlign, max: Option<f32>| {
            let mut look = Preset::default();
            look.chrome.bar_align = align;
            look.chrome.bar_max_px = max;
            let slot =
                egui::Rect::from_min_max(egui::pos2(14.0, 700.0), egui::pos2(window - 14.0, 772.0));
            let r = floating_rect_beside(&look, slot, 250.0);
            assert!(
                r.left() >= 250.0 && r.right() <= slot.right() && r.y_range() == slot.y_range(),
                "{r:?} in {window}"
            );
            // With no sidebar in the way, it's where it always was.
            assert_eq!(
                floating_rect_beside(&look, slot, slot.left()),
                floating_rect(&look, slot)
            );
            (r.left(), r.right())
        };
        // Room for both: each in its own middle.
        assert_eq!(at(1400.0, BarAlign::Window, Some(800.0)), (300.0, 1100.0));
        assert_eq!(at(1400.0, BarAlign::Content, Some(800.0)), (418.0, 1218.0));
        // The window's middle would put it over the sidebar: moved right, just clear of it.
        assert_eq!(at(1000.0, BarAlign::Window, Some(600.0)), (250.0, 850.0));
        assert_eq!(at(1000.0, BarAlign::Content, Some(600.0)), (318.0, 918.0));
        // No narrower limit than the room beside the sidebar: all of it, either way.
        for align in [BarAlign::Window, BarAlign::Content] {
            assert_eq!(at(760.0, align, Some(600.0)), (250.0, 746.0));
            assert_eq!(at(1400.0, align, None), (250.0, 1386.0));
            assert_eq!(at(1400.0, align, Some(5000.0)), (250.0, 1386.0));
        }
    }

    #[test]
    fn tempo_tooltip_only_lists_changes_from_normal() {
        let parts = |speed, transpose, reverb, bass| {
            tempo_parts(Tempo {
                speed,
                transpose,
                reverb,
                bass,
                ..Tempo::default()
            })
            .collect::<Vec<_>>()
        };
        assert!(parts(1.0, 0, 0, 0).is_empty());
        assert_eq!(parts(1.25, 0, 0, 0), ["1.25×"]);
        assert_eq!(parts(1.0, -1, 0, 0), ["−1 semitone"]);
        assert_eq!(
            parts(1.25, 2, 40, 30),
            ["1.25×", "+2 semitones", "Reverb 40%", "Bass +30%"]
        );
    }

    /// A theme with the app's name in the top bar shows it there only beside the rail: the
    /// open sidebar has it at its top already (#414).
    #[test]
    fn the_apps_name_shows_once() {
        let bar: &crate::preset::TopBarLook =
            &serde_json::from_str(r#"{"logo_text": "YouTube Music", "logo_in_bar": true}"#)
                .unwrap();
        assert!(logo_in_bar(bar, true, 1200.0));
        assert!(!logo_in_bar(bar, false, 1200.0));
        assert!(!logo_in_bar(bar, true, 500.0));
    }

    /// A long translation of the autoplay toggle stays inside Up next: wider, it would push
    /// the drawer past the window and the page beside it into the drawer (#327).
    #[test]
    fn a_long_autoplay_toggle_keeps_the_page_out_of_up_next() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 600.0));
        let page = std::cell::Cell::new(egui::Rect::NOTHING);
        for _ in 0..2 {
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            ctx.run_ui(raw, |ui| {
                egui::Panel::right("queue")
                    .resizable(false)
                    .exact_size(QUEUE_W.0)
                    .show(ui, |ui| {
                        autoplay_toggle(
                            ui,
                            &mut true,
                            8.0,
                            &"Reproducir canciones similares automáticamente ".repeat(3),
                        );
                    });
                egui::CentralPanel::default().show(ui, |ui| page.set(ui.max_rect()));
            })
            .textures_delta
            .clear();
        }
        assert!(
            page.get().right() <= screen.right() - QUEUE_W.0,
            "{:?}",
            page.get()
        );
    }

    /// Up next with `n` songs, a frame for each current song in `playing`: the scroll offset
    /// each frame drew its rows at, in rows.
    fn queue_offsets(n: usize, playing: &[usize]) -> Vec<f32> {
        let frames: Vec<_> = playing.iter().map(|&i| (i, i, false)).collect();
        queue_offsets_dropping(n, &frames)
    }

    /// The same, a frame for each (place, song, whether a song is dropped in the list).
    fn queue_offsets_dropping(n: usize, frames: &[(usize, usize, bool)]) -> Vec<f32> {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(340.0, 600.0));
        let mut drawn = Vec::new();
        for (frame, &(i, song, drop)) in frames.iter().enumerate() {
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(frame as f64 / 60.0),
                ..Default::default()
            };
            ctx.run_ui(raw, |ui| {
                let h = super::widgets::row_height(ui);
                let area = super::queue_area(ui, "test", (Some(i), Some(song.to_string())), n, 0.0);
                let view = ui.cursor().top();
                area.show(ui, |ui| {
                    drawn.push((view - ui.cursor().top()) / h);
                    super::widgets::visible_rows_gap(ui, n, i, 0.0, |ui, _| {
                        ui.allocate_space(egui::vec2(100.0, h - ui.spacing().item_spacing.y));
                    });
                    if drop {
                        super::queue_dropped(ui, "test", Some(song.to_string()));
                    }
                });
            })
            .textures_delta
            .clear();
        }
        drawn
    }

    /// At the queue's end there's nothing to scroll past: Up next is drawn where it stays,
    /// not past its last song and back.
    #[test]
    fn up_next_never_scrolls_past_its_last_song() {
        let at = queue_offsets(30, &[0, 0, 29, 29, 29, 29]);
        assert!(
            at[2] < 29.0 && at[2..].iter().all(|o| (o - at[2]).abs() < 0.01),
            "{at:?}"
        );
        // Fewer songs than fit: it never moves.
        assert_eq!(queue_offsets(3, &[0, 1, 1, 2, 2]), [0.0; 5]);
    }

    /// A song dropped in Up next can give the one playing another place: the list stays where
    /// it is. Any other change still brings the song playing to the top.
    #[test]
    fn up_next_stays_put_for_a_drop_only() {
        // Song 5 plays; a drop moves it to 8, and it stays put in the frames after too.
        assert_eq!(
            queue_offsets_dropping(
                40,
                &[(5, 5, false), (5, 5, true), (8, 5, false), (8, 5, false)]
            ),
            [5.0; 4]
        );
        // The next song after that scrolls, and so does the same song elsewhere without a drop.
        assert_eq!(
            queue_offsets_dropping(
                40,
                &[(5, 5, true), (8, 5, false), (9, 9, false), (2, 9, false)]
            ),
            [5.0, 5.0, 9.0, 2.0]
        );
        // The drop left the song playing where it was: what changes later isn't its doing.
        assert_eq!(
            queue_offsets_dropping(40, &[(5, 5, true), (5, 5, false), (8, 5, false)]),
            [5.0, 5.0, 8.0]
        );
        // Another song started just as one was dropped.
        assert_eq!(
            queue_offsets_dropping(40, &[(5, 5, true), (6, 6, false)]),
            [5.0, 6.0]
        );
    }

    /// Up next starts at its own width; saved, it stays between its narrowest and widest.
    #[test]
    fn queue_width_loads_within_its_range() {
        assert_eq!(load_queue_w(None), QUEUE_W.1);
        assert_eq!(load_queue_w(Some("x".into())), QUEUE_W.1);
        assert_eq!(load_queue_w(Some("NaN".into())), QUEUE_W.1);
        assert_eq!(load_queue_w(Some("512".into())), 512.0);
        assert_eq!(load_queue_w(Some("10".into())), QUEUE_W.0);
        assert_eq!(load_queue_w(Some("5000".into())), QUEUE_W.2);
    }

    /// Unsaved or unreadable, the sidebar is the theme's width; saved, it stays in range.
    #[test]
    fn a_saved_sidebar_width_keeps_to_its_range() {
        assert_eq!(parse_sidebar_w("240"), Some(240.0));
        assert_eq!(parse_sidebar_w(" 236\n"), Some(236.0));
        assert_eq!(parse_sidebar_w("10"), Some(200.0));
        assert_eq!(parse_sidebar_w("5000"), Some(300.0));
        assert_eq!(parse_sidebar_w("NaN"), None);
        assert_eq!(parse_sidebar_w(""), None);
        assert_eq!(parse_sidebar_w("wide"), None);
    }

    /// A dragged width leaves the page its room, but the window never takes it below the
    /// theme's; never dragged, it's the theme's.
    #[test]
    fn a_dragged_sidebar_leaves_the_page_room() {
        assert_eq!(fitted_sidebar_w(None, 236.0, 100.0), 236.0);
        assert_eq!(fitted_sidebar_w(Some(290.0), 236.0, 1000.0), 290.0);
        assert_eq!(fitted_sidebar_w(Some(290.0), 236.0, 250.0), 250.0);
        assert_eq!(fitted_sidebar_w(Some(290.0), 236.0, 100.0), 236.0);
        assert_eq!(fitted_sidebar_w(Some(210.0), 236.0, 100.0), 210.0);
    }

    /// Unsaved or unreadable, the background is the theme's own; saved, it stays in range.
    #[test]
    fn background_factors_default_to_the_theme() {
        assert_eq!(load_factor(None, BG_SPEED), 1.0);
        assert_eq!(load_factor(Some("NaN".into()), BG_BRIGHTNESS), 1.0);
        assert_eq!(load_factor(Some("x".into()), BG_SPEED), 1.0);
        assert_eq!(load_factor(Some("1.50".into()), BG_SPEED), 1.5);
        assert_eq!(
            load_factor(Some("9".into()), BG_BRIGHTNESS),
            BG_BRIGHTNESS.1
        );
        assert_eq!(load_factor(Some("0".into()), BG_SPEED), BG_SPEED.0);
        // Off its steps (an older or hand-edited save), it comes back onto them.
        assert_eq!(load_factor(Some("1.05".into()), BG_SPEED), 1.0);
        assert_eq!(load_factor(Some("0.93".into()), BG_BRIGHTNESS), 0.9);
    }

    /// Animation speed goes from the theme's own up to four times as fast, in quarters.
    #[test]
    fn a_saved_animation_speed_loads_on_its_steps_and_in_range() {
        let load = |v: &str| load_factor(Some(v.to_owned()), crate::theme::ANIM_SPEED_RANGE);
        assert_eq!(load_factor(None, crate::theme::ANIM_SPEED_RANGE), 1.0);
        assert_eq!(load("2.00"), 2.0);
        assert_eq!(load("1.3"), 1.25);
        assert_eq!(load("0.5"), 1.0);
        assert_eq!(load("9"), 4.0);
        assert_eq!(load("0"), 1.0);
        assert_eq!(load("fast"), 1.0);
        assert_eq!(load("NaN"), 1.0);
        // Off, the step past the fastest, comes back as Off; a number never loads as it.
        assert_eq!(
            load_anim_speed(Some(save_anim_speed(crate::theme::ANIM_OFF))),
            crate::theme::ANIM_OFF
        );
        assert_eq!(load_anim_speed(Some(save_anim_speed(2.5))), 2.5);
        assert_eq!(load_anim_speed(Some("1000".into())), 4.0);
        assert_eq!(load_anim_speed(None), 1.0);
    }

    #[test]
    fn a_low_window_keeps_the_sign_in_button_before_its_note() {
        let at = |room| sign_in_room(room, 43.0, 38.0, 0.0, 25.0);
        assert_eq!(
            at(400.0),
            SignInRoom {
                low: false,
                note: true,
                button: true
            }
        );
        // The shortest window: the note alone was left, cut off.
        assert_eq!(
            at(56.0),
            SignInRoom {
                low: true,
                note: false,
                button: true
            }
        );
        assert!(!at(20.0).button);
        // More room never shows less.
        let shown = |r: SignInRoom| usize::from(r.note) + usize::from(r.button);
        for room in 0..200 {
            assert!(
                shown(at(room as f32 + 1.0)) >= shown(at(room as f32)),
                "{room}"
            );
        }
    }

    #[test]
    fn a_narrow_bar_folds_buttons_rather_than_overlap_them() {
        let flat = [1.0, 1.0];
        // A song on the left, its title 67 in, disliked or not, and none playing; the time 80 wide (#685).
        for (song, disliked) in [(Some(67.0), false), (Some(67.0), true), (None, false)] {
            let mut folded = 0;
            for width in (300..=1400).rev().step_by(5) {
                // The bar's row, inside its padding.
                let row = egui::Rangef::new(16.0, width as f32 - 16.0);
                let song_x = song.map(|x| row.min + x);
                let fold = song_left_fold(row, song_x, 0.0, 80.0, disliked, flat);
                assert!(
                    fold >= folded,
                    "{width} {song:?}: a narrower bar folds less ({fold} < {folded})"
                );
                folded = fold;
                let right = bar_right_buttons(fold);
                let (tight, half, mid, _) =
                    left_transport(row, song_x, right, 80.0, fold, disliked, flat);
                // The buttons as drawn end where its half says.
                let (outer, inner) = transport_dx(tight);
                let end = if fold < 4 {
                    transport_button(egui::pos2(mid, 0.0), outer, 18.0, flat)
                } else {
                    transport_button(egui::pos2(mid, 0.0), inner, 22.0, flat)
                };
                assert!(
                    (end.right() - (mid + half)).abs() < 0.01,
                    "{width} {song:?}"
                );
                // Inside the bar, clear of the volume's icon and the buttons on the right, ...
                assert!(mid - half >= row.min - 0.5, "{width} {song:?}: fold {fold}");
                assert!(
                    mid + half + 36.0 + right <= row.max + 0.01,
                    "{width} {song:?}"
                );
                // ... and from 355 on (as in #685), of the song's title, cut to its least, and its
                // buttons on the left, with as much room as between the cover and the title. A
                // disliked song's thumb, kept once all else has folded, takes 36 more.
                if let Some(x) = song_x {
                    let tail = least_tail(fold, disliked);
                    let title = (mid - half - 32.0 - tail - x).max(10.0);
                    let least = if disliked { 355 + 36 } else { 355 };
                    assert!(
                        width < least || x + title + tail + 14.0 <= mid - half,
                        "{width} {disliked}: fold {fold}"
                    );
                }
                // As wide as the window's least, or wider, the title keeps its least width with
                // no more than one button gone; a little wider, none is and it's in the middle.
                if width >= 760 && !disliked {
                    assert!(
                        song_x.is_none_or(|x| mid - half - 32.0 - least_tail(fold, disliked) - x
                            >= MIN_TITLE_W - 0.01),
                        "{width} {song:?}"
                    );
                    assert!(fold <= 1, "{width} {song:?}: fold {fold}");
                }
                if width >= 820 && !disliked {
                    assert_eq!(fold, 0, "{width} {song:?}");
                    assert_eq!(mid, row.center(), "{width} {song:?}");
                }
            }
            assert!(folded > 0, "{song:?}");
        }
        // Nothing playing, a narrow window folds too rather than run off the left.
        assert!(song_left_fold(egui::Rangef::new(16.0, 434.0), None, 0.0, 0.0, false, flat) > 0);
        assert_eq!(
            song_left_fold(
                egui::Rangef::new(16.0, 339.0),
                Some(83.0),
                0.0,
                80.0,
                false,
                flat
            ),
            6
        );
    }

    /// The thumbs-down makes way for the title before anything else does, only once the window
    /// is narrower than it opens, and at the same width before the song's length is known.
    #[test]
    fn the_thumbs_down_makes_way_for_the_title_first() {
        let flat = [1.0, 1.0];
        let at = |width: f32, time_w: f32| {
            let row = egui::Rangef::new(16.0, width - 16.0);
            let song_x = row.min + 74.0;
            let fold = song_left_fold(row, Some(song_x), 0.0, time_w, false, flat);
            let mid = left_transport(
                row,
                Some(song_x),
                bar_right_buttons(fold),
                time_w,
                fold,
                false,
                flat,
            )
            .2;
            (
                dislike_fits(mid - transport_half(true, fold, flat), song_x),
                fold,
            )
        };
        for time_w in [0.0, 80.0] {
            assert_eq!(at(crate::DEFAULT_SIZE[0], time_w), (true, 0));
            assert_eq!(at(1046.0, time_w), (true, 0));
            assert_eq!(at(1045.0, time_w), (false, 0));
            assert_eq!(at(1000.0, time_w), (false, 0));
        }
        for width in 300..1400 {
            let (fits, fold) = at(width as f32, 80.0);
            assert_eq!(fits, at(width as f32, 0.0).0, "{width}");
            assert_eq!(fits, width >= 1046, "{width}: fold {fold}");
        }
    }

    /// With the song in the middle, as in Lucid, the cover never reaches the transport on its
    /// left, whatever the theme spreads and scales it to and however much has folded.
    #[test]
    fn the_cover_keeps_clear_of_the_transport_left_of_it() {
        // Lucid's and the other shared themes' with this layout.
        for sizes in [
            "{}",
            r#"{"icon_scale": 0.75}"#,
            r#"{"transport_scale": 0.8}"#,
            r#"{"transport_gap": 0.8, "transport_scale": 1.12}"#,
        ] {
            let c: crate::preset::Chrome = serde_json::from_str(sizes).unwrap();
            let look = [
                c.transport_gap.clamp(0.7, 1.5),
                c.icon_scale.clamp(0.75, 1.5) * c.transport_scale.clamp(0.75, 1.5),
            ];
            let x = 146.0;
            for fold in 0..=6 {
                for art_side in [28.0, 46.0, 64.0] {
                    let cover_left = cover_least_x(x, fold, look, art_side) - art_side / 2.0;
                    for tight in [false, true] {
                        let (outer, inner) = transport_dx(tight);
                        let next = transport_button(egui::pos2(x, 0.0), inner, 22.0, look);
                        let repeat = transport_button(egui::pos2(x, 0.0), outer, 18.0, look);
                        let end = if fold < 4 {
                            next.right().max(repeat.right())
                        } else {
                            next.right()
                        };
                        assert!(
                            cover_left >= end + 10.0 - 0.01,
                            "{sizes}: fold {fold}, cover {art_side}"
                        );
                    }
                }
            }
        }
    }

    /// Off by default, the search box stays beside the navigation buttons with no leading gap.
    #[test]
    fn search_box_layout_defaults_to_left_aligned() {
        let row = egui::Rangef::new(28.0, 1228.0);
        let (lead, w) = search_box_layout(row, 168.0, 70.0, (240.0, 460.0), None, false);
        assert_eq!(lead, 0.0);
        assert_eq!(w, 460.0);

        let (lead, w) = search_box_layout(
            egui::Rangef::new(28.0, 528.0),
            168.0,
            70.0,
            (240.0, 460.0),
            None,
            false,
        );
        assert_eq!(lead, 0.0);
        assert_eq!(w, 290.0);
    }

    /// The sidebar's cover play button is the middle of the cover, clear of its rim, so the
    /// rest of the cover (and the row) still opens the playlist (#633).
    #[test]
    fn the_sidebar_play_button_keeps_off_the_covers_rim() {
        let cover = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(36.0, 36.0));
        let play = cover_play_rect(cover);
        assert_eq!(play.center(), cover.center());
        assert_eq!(play.size(), egui::vec2(26.0, 26.0));
        assert!(cover.contains_rect(play));
        assert!(play.contains(cover.center()));
        assert!(!play.contains(cover.left_top()));
        assert!(!play.contains(cover.right_bottom()));
    }

    /// Centered on a wide row, the search box sits on the row's midpoint; on narrow rows it
    /// clamps against left and right controls without overlapping either.
    #[test]
    fn centered_search_box_centers_when_wide_and_clamps_when_narrow() {
        // Wide row: centered on (28 + 1228) / 2 = 628.
        let row = egui::Rangef::new(28.0, 1228.0);
        let left_edge = 168.0;
        let reserve = 70.0;
        let (lead, w) = search_box_layout(row, left_edge, reserve, (240.0, 460.0), None, true);
        let box_left = left_edge + lead;
        assert_eq!(w, 460.0);
        assert_eq!(box_left + w * 0.5, 628.0);
        assert!(box_left >= left_edge);
        assert!(box_left + w <= row.max - reserve);

        // Narrow row where ideal center would cross left controls: clamps to left_edge.
        let narrow = egui::Rangef::new(0.0, 700.0);
        let (lead, w) = search_box_layout(narrow, 160.0, 70.0, (240.0, 460.0), None, true);
        assert_eq!(lead, 0.0);
        assert_eq!(w, 460.0);
        assert!(160.0 + lead + w <= narrow.max - 70.0);

        // Asymmetric right reserve (e.g. window buttons): clamps clear of the right reserve.
        let row = egui::Rangef::new(0.0, 800.0);
        let (lead, w) = search_box_layout(row, 140.0, 280.0, (240.0, 300.0), None, true);
        let box_left = 140.0 + lead;
        assert_eq!(w, 300.0);
        assert!(box_left >= 140.0);
        assert_eq!(box_left + w, row.max - 280.0);

        // Cramped row narrower than narrowest: falls back to left_edge at narrowest width.
        let cramped = egui::Rangef::new(0.0, 360.0);
        let (lead, w) = search_box_layout(cramped, 140.0, 70.0, (240.0, 460.0), None, true);
        assert_eq!(lead, 0.0);
        assert_eq!(w, 240.0);
    }

    /// With a capsule theme on a very wide window, the centered search box centers within the
    /// capsule and stays inside its right edge.
    #[test]
    fn centered_search_box_stays_within_capsule() {
        let row = egui::Rangef::new(28.0, 1828.0);
        let left_edge = 168.0;
        let (lead, w) = search_box_layout(row, left_edge, 70.0, (240.0, 460.0), Some(1400.0), true);
        let box_left = left_edge + lead;
        assert_eq!(w, 460.0);
        // Capsule spans 28..=1428, midpoint 728.
        assert_eq!(box_left + w * 0.5, 728.0);
        assert!(box_left + w <= row.min + 1400.0 - 16.0);
    }
}
