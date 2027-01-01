//! The macOS notch mini player's rendering and interaction. Native AppKit window
//! placement and click-through live in `macos`.

mod macos;
use macos::{focus_dialog, mouse, primary_down};
pub(in crate::ui) use macos::{
    FADE_IN_SECS, FADE_OUT_SECS, enter, frame_is, geometry, restore_hidden, set_alpha, set_click_through, set_frame, set_place_frame,
};

use std::cell::Cell;
use std::time::Duration;

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};

use super::super::widgets::{self, icon_at, named, paint_disc, text_at, title_at};
use crate::theme::{self, icon};
use crate::ui::{Action, App, Dialog};

/// The wing on the right of the notch, where the waveform sits (egui points).
const WING_R: f32 = 56.0;
/// The expanded card dimensions.
const HOVER_W: f32 = 380.0;
const HOVER_H: f32 = 188.0;
/// Room below the hardware notch for the cover, seek bar and playback controls.
const TOOLS_Y: f32 = 66.0;
const SEEK_Y: f32 = 94.0;
const TRANSPORT_Y: f32 = 128.0;
const LYRICS_Y: f32 = 150.0;
const HARDWARE_GAP: f32 = 8.0;
const CONTENT_H: f32 = HARDWARE_GAP + LYRICS_Y + 4.0;
/// Extra card height when Up next or Lyrics is open.
const QUEUE_EXTRA_H: f32 = 136.0;
const LYRICS_H: f32 = 160.0;
/// The top-edge pill on a display without a hardware notch.
const PILL_W: f32 = 220.0;
const PILL_H: f32 = 34.0;
/// How far past the open card the pointer may stray before it closes, so a click near
/// the edge doesn't close it (egui points).
const KEEP_OPEN: f32 = 28.0;
/// Opening into the card on hover, and closing (seconds).
const HOVER_SECS: f64 = 0.34;
/// How long the volume percentage badge stays up after a wheel change (seconds).
const VOLUME_SECS: f64 = 1.5;

/// Where the player sits on screen this run, in egui points from the top left of the
/// virtual desktop (the coordinate space winit asks for positions in).
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    /// The area occupied by the native window, in desktop coordinates.
    pub screen: Rect,
    /// The idle strip: the notch's hole and its two wings.
    pub idle: Rect,
    /// The card it opens into while pointed at.
    pub hover: Rect,
    /// The hole itself, for laying the content out below it.
    pub notch_h: f32,
    pub has_notch: bool,
    /// Platform points to egui points, for the contents of the idle strip.
    native_to_ui: f32,
}

thread_local! {
    /// Bumped to start the hover animation over from closed.
    static HOVER_GEN: Cell<u32> = const { Cell::new(0) };
}

/// Only the hardware strip follows AppKit's scale. The open card needs room for
/// controls laid out in egui points, including when the listener zooms the UI.
fn hover_rect(top_center: Pos2, notch_h: f32, has_notch: bool) -> Rect {
    let height = if has_notch { HOVER_H.max(notch_h + CONTENT_H) } else { HOVER_H };
    Rect::from_min_size(top_center - vec2(HOVER_W / 2.0, 0.0), vec2(HOVER_W, height))
}

/// The painted shape, excluding its transparent corners and the hover grace area.
pub fn pointer_over(ctx: &egui::Context, g: &Geometry, h: f32) -> bool {
    if modal_open(ctx) {
        return true;
    }
    let shape = lerp_rect(g.idle, card_rect(g, list_t(ctx), lyrics_t(ctx)), h);
    let toast_rect = ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique("notch-toast-rect"))).unwrap_or(Rect::NOTHING);
    mouse(ctx.pixels_per_point()).is_some_and(|p| {
        let local = p - g.screen.min.to_vec2();
        contains_shape(shape, radius(g, h), g.has_notch, p)
            || toast_rect.contains(local)
            || popup_over(ctx, local)
    })
}

fn modal_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-modal"))).unwrap_or(false)
}

fn popup_over(ctx: &egui::Context, local: Pos2) -> bool {
    egui::Popup::is_any_open(ctx) && ctx.layer_id_at(local).is_some_and(|layer| layer.order == egui::Order::Foreground)
}

fn menus_area(ctx: &egui::Context) -> Rect {
    ctx.memory(|m| {
        m.areas()
            .visible_layer_ids()
            .into_iter()
            .filter(|layer| layer.order == egui::Order::Foreground)
            .filter_map(|layer| m.area_rect(layer.id))
            .fold(Rect::NOTHING, |area, rect| area.union(rect))
    })
}

fn held(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-held"))).unwrap_or(false)
}

fn lyrics_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-lyrics"))).unwrap_or(false)
}

fn set_lyrics(ctx: &egui::Context, on: bool) {
    if on {
        set_list(ctx, false);
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-lyrics"), on));
    ctx.request_repaint();
}

fn lyrics_t(ctx: &egui::Context) -> f32 {
    smooth(ctx.animate_bool_with_time(egui::Id::unique("notch-lyrics-t"), lyrics_open(ctx), theme::secs(0.28) as f32))
}

fn radius(g: &Geometry, h: f32) -> f32 {
    let round = if g.has_notch { 10.0 } else { PILL_H / 2.0 } * g.native_to_ui;
    (round + (22.0 - round) * h).round()
}

fn contains_shape(rect: Rect, radius: f32, has_notch: bool, p: Pos2) -> bool {
    if !rect.contains(p) {
        return false;
    }
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let nearest = pos2(
        p.x.clamp(rect.left() + r, rect.right() - r),
        p.y.clamp(rect.top() + if has_notch { 0.0 } else { r }, rect.bottom() - r),
    );
    p.distance_sq(nearest) <= r * r
}

/// Whether the pointer is on the player, and how far the card has opened, 0 to 1. Once
/// open, the whole card keeps it open; closed, only the strip opens it.
pub fn hover(ctx: &egui::Context, g: &Geometry) -> (bool, f32) {
    let id = egui::Id::unique(("notch-hover", HOVER_GEN.get()));
    let was = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let area = if was { card_rect(g, list_t(ctx), lyrics_t(ctx)) } else { g.idle };
    let pointer = mouse(ctx.pixels_per_point());
    // A menu the player opened counts as part of it until the pointer leaves it.
    let local = pointer.map(|p| p - g.screen.min.to_vec2());
    let menu_id = egui::Id::unique("notch-menu-area");
    let mut menus = ctx.data(|d| d.get_temp::<Rect>(menu_id)).unwrap_or(Rect::NOTHING);
    let drawn = menus_area(ctx);
    if drawn.is_positive() {
        menus = drawn;
    } else if local.is_some_and(|p| !menus.contains(p)) {
        menus = Rect::NOTHING;
    }
    ctx.data_mut(|d| d.insert_temp(menu_id, menus));
    let on_menu = local.is_some_and(|p| menus.contains(p));
    // Outside the card and its menu, clicks pass through to the app underneath.
    if egui::Popup::is_any_open(ctx) && primary_down()
        && pointer.is_some_and(|p| !area.contains(p) && !popup_over(ctx, p - g.screen.min.to_vec2()))
    {
        egui::Popup::close_all(ctx);
    }
    let mut over = pointer.is_some_and(|p| area.expand(if was { KEEP_OPEN } else { 2.0 }).contains(p));
    over |= on_menu;
    over |= was && ctx.input(|i| i.pointer.any_down());
    over |= held(ctx) || modal_open(ctx) || egui::Popup::is_any_open(ctx);
    let seen_id = egui::Id::unique("notch-over-at");
    let time = ctx.input(|i| i.time);
    if over {
        ctx.data_mut(|d| d.insert_temp(seen_id, time));
    } else if was && time - ctx.data(|d| d.get_temp::<f64>(seen_id)).unwrap_or(0.0) < 0.15 {
        over = true;
    }
    if over != was {
        ctx.data_mut(|d| d.insert_temp(id, over));
    }
    let t = ctx.animate_bool_with_time(id.with("t"), over, theme::secs(HOVER_SECS) as f32);
    (over, smooth(t))
}

/// Reset the card to closed so re-entering the notch starts fresh.
pub fn reset_hover(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-modal"), false));
    egui::Popup::close_all(ctx);
    HOVER_GEN.set(HOVER_GEN.get().wrapping_add(1));
    set_list(ctx, false);
    set_lyrics(ctx, false);
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique("notch-held"), false);
        d.insert_temp(egui::Id::unique("notch-menu-area"), Rect::NOTHING);
        d.insert_temp(egui::Id::unique("notch-toast-rect"), Rect::NOTHING);
        d.insert_temp(egui::Id::unique("notch-volume-shown"), f64::NEG_INFINITY);
    });
    ctx.animate_bool_with_time(egui::Id::unique("notch-lyrics-t"), false, 0.0);
    ctx.animate_bool_with_time(egui::Id::unique("notch-list-t"), false, 0.0);
}

fn card_rect(g: &Geometry, l: f32, lyrics: f32) -> Rect {
    Rect::from_min_size(g.hover.min, vec2(g.hover.width(), g.hover.height() + QUEUE_EXTRA_H * l + LYRICS_H * lyrics))
}

fn list_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("notch-list"))).unwrap_or(false)
}

fn set_list(ctx: &egui::Context, on: bool) {
    if on {
        egui::Popup::close_all(ctx);
        set_lyrics(ctx, false);
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-list"), on));
}

fn list_t(ctx: &egui::Context) -> f32 {
    smooth(ctx.animate_bool_with_time(egui::Id::unique("notch-list-t"), list_open(ctx), theme::secs(0.28) as f32))
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t))
}

/// The color a track's sleeve leads with, or the app's accent when it has no vivid color.
fn gradient(app: &mut App) -> [Color32; 2] {
    let key = app.current().map_or_else(String::new, |t| t.id.clone());
    if let Some((cached, colors)) = &app.mini.notch_gradient
        && *cached == key
    {
        return *colors;
    }
    let colors = match app.track_art.as_ref().filter(|_| app.art_key.as_deref() == Some(key.as_str())).and_then(|art| dominant(&art.rgba)) {
        Some(color) => [color, theme::lerp_color(color, Color32::BLACK, 0.55)],
        None if key.is_empty() => {
            let grey = Color32::from_rgb(0xD0, 0xD0, 0xD0);
            [grey, theme::lerp_color(grey, Color32::BLACK, 0.55)]
        }
        None => {
            let accent = app.accent_color();
            [accent, theme::lerp_color(accent, Color32::BLACK, 0.55)]
        }
    };
    app.mini.notch_gradient = Some((key, colors));
    colors
}

/// Average vivid pixels from the cover so dark or washed-out regions don't mute the glow.
fn dominant(rgba: &[u8]) -> Option<Color32> {
    let (mut n, mut r, mut g, mut b) = (0u32, 0u64, 0u64, 0u64);
    for p in rgba.as_chunks::<4>().0 {
        let (rf, gf, bf) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let saturation = if max > 0.0 { (max - min) / max } else { 0.0 };
        if saturation >= 0.35 && max >= 0.45 {
            n += 1;
            r += u64::from(p[0]);
            g += u64::from(p[1]);
            b += u64::from(p[2]);
        }
    }
    (n > 0).then(|| Color32::from_rgb((r / u64::from(n)) as u8, (g / u64::from(n)) as u8, (b / u64::from(n)) as u8))
}

/// Draw the notch player: the idle strip expanding into its card on hover.
pub fn ui(app: &mut App, ui: &mut Ui, now: f64) {
    let ctx = ui.ctx().clone();
    if app.dialog.is_none() && app.done_adds.waiting() {
        app.dialog = app.done_adds.next_question();
    }
    if matches!(app.dialog, Some(Dialog::PickPlaylist { .. }))
        && !modal_open(&ctx)
        && app.library_requested.elapsed() >= Duration::from_secs(1)
    {
        app.request_library();
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-modal"), app.dialog.is_some()));
    let Some(g) = geometry(ctx.pixels_per_point()) else { return };
    let origin = g.screen.min.to_vec2();
    let local = |r: Rect| r.translate(-origin);

    let l = list_t(&ctx);
    let y = lyrics_t(&ctx);
    let pass = ctx.cumulative_pass_nr();
    let (over, h) = match app.mini.notch_hover {
        Some((p, over, h)) if p == pass => (over, h),
        _ => hover(&ctx, &g),
    };
    if !over {
        set_list(&ctx, false);
    }
    let colors = gradient(app);
    let idle = local(g.idle);
    let card = local(card_rect(&g, l, y));
    let shape = lerp_rect(idle, card, h);
    let below = if g.has_notch { g.notch_h } else { 0.0 };
    let live = over && h > 0.9 && !modal_open(&ctx);

    if !modal_open(&ctx) && !egui::Popup::is_any_open(&ctx) && pointer_over(&ctx, &g, h) {
        let backdrop = named(
            ui.interact(shape, ui.scope_id().with("notch-expand"), Sense::click()),
            crate::tr!("player-full-window"),
        ).on_hover_cursor(egui::CursorIcon::PointingHand);
        if backdrop.clicked() {
            app.actions.push(Action::Mini(false));
        }
    }
    // Square top corners join the hardware notch at the screen edge.
    let radius = radius(&g, h) as u8;
    let top = if g.has_notch { 0 } else { radius };
    let corners = CornerRadius { nw: top, ne: top, sw: radius, se: radius };
    ui.painter().rect_filled(shape, corners, Color32::BLACK);
    tint(ui, shape, shape.top() + below, f32::from(radius), colors[0], h);

    let track = app.current().cloned();
    let pad = 16.0;
    let content_top = card.top() + if g.has_notch { g.notch_h + HARDWARE_GAP } else { 12.0 };

    // The cover spins like a record from the left wing into the open card.
    let side = if g.has_notch { (g.notch_h - 8.0 * g.native_to_ui).max(10.0 * g.native_to_ui) } else { 26.0 * g.native_to_ui };
    let cover_idle = Rect::from_min_size(pos2(idle.left() + 6.0 * g.native_to_ui, idle.center().y - side / 2.0), Vec2::splat(side));
    let cover_card = Rect::from_min_size(pos2(card.left() + pad, content_top), Vec2::splat(64.0));
    let cover = lerp_rect(cover_idle, cover_card, h);
    let (center, r) = (cover.center(), cover.width() / 2.0);
    match &track {
        Some(t) => {
            let angle = disc_angle(&ctx, app.playing());
            super::super::cover_fade::mix(&ctx, "notch-disc", t, (0.0, 0.45), |song, part, _| {
                paint_disc(ui, center, r, song, angle, Color32::WHITE.gamma_multiply(part.alpha(1.0)), 160)
            });
            paint_cd_overlay(ui, center, r);
        }
        None => {
            ui.painter().circle_filled(center, r, Color32::from_white_alpha(22));
            icon_at(ui, center, icon::MUSIC, r * 0.8, Color32::from_white_alpha(140));
        }
    }

    let time = ctx.input(|i| i.time);
    let level_id = egui::Id::unique("notch-volume-level");
    let shown_id = egui::Id::unique("notch-volume-shown");
    let level = app.audio.volume();
    if ctx.data(|d| d.get_temp::<f32>(level_id)).is_some_and(|old| (old - level).abs() > f32::EPSILON) {
        ctx.data_mut(|d| d.insert_temp(shown_id, time));
    }

    let wing_idle = Rect::from_min_max(pos2(idle.right() - WING_R * g.native_to_ui, idle.top()), idle.right_bottom());
    let wing_card = Rect::from_min_size(pos2(card.right() - pad - 44.0, content_top), vec2(44.0, 26.0));
    waveform(app, ui, lerp_rect(wing_idle, wing_card, h), colors, 1.0);

    // Controls ride the shape's bottom edge so closing tucks them cleanly into the notch.
    let a = smooth(((h - 0.2) / 0.5).clamp(0.0, 1.0));
    if a > 0.01 {
        let ct = content_top + (shape.bottom() - card.bottom());
        ui.set_clip_rect(Rect::from_min_max(pos2(shape.left(), shape.top() + below), shape.max));
        let text_x = cover_card.right() + 14.0;
        let text_w = (wing_card.left() - 8.0 - text_x).max(20.0);
        let (title, artists) = match &track {
            Some(t) => (t.title.clone(), t.artist_line()),
            None => (crate::tr!("player-nothing-playing").to_owned(), String::new()),
        };
        let explicit = track.as_ref().is_some_and(|t| t.explicit);
        let (title_font, artist_font) = (theme::semibold(14.0), theme::regular(11.5));
        let white = Color32::WHITE.gamma_multiply(a);
        let grey = Color32::from_rgb(0xA0, 0xA0, 0xA0).gamma_multiply(a);
        let title_pos = pos2(text_x, ct + 2.0);
        scrolling_line(ui, title_pos, &title, explicit, title_font, white, text_w);
        let artist_pos = pos2(text_x, ct + 25.0);
        scrolling_line(ui, artist_pos, &artists, false, artist_font, grey, text_w);

        let am = a * (1.0 - l);
        if am > 0.01 {
            let controls = live && l < 0.1;
            let (left, right) = (card.left() + pad, card.right() - pad);
            let accent = app.accent_color();

            let tool_y = ct + TOOLS_Y;
            volume(app, ui, pos2(right - 12.0, tool_y), am, controls);
            tools(app, ui, pos2(right - 56.0, tool_y), am, controls);
            if let Some(song) = app.playing_track().or(track.as_ref())
                && round_button(ui, pos2(right - 100.0, tool_y), icon::LIST_PLUS, crate::tr!("ui-add-playlist"), "add-current", am, Color32::WHITE, false)
                && controls
            {
                app.actions.push(Action::AddToPlaylist(vec![song.clone()]));
            }
            if controls && let Some(at) = ctx.data(|d| d.get_temp::<f64>(shown_id)).filter(|at| time - at < VOLUME_SECS) {
                volume_badge(ui, pos2(wing_card.center().x, ct + 36.0), app.audio.volume(), am);
                ctx.request_repaint_after(Duration::from_secs_f64((at + VOLUME_SECS - time).max(0.0)));
            }

            let ty = ct + SEEK_Y;
            if app.is_live() {
                widgets::live_badge_at(ui, pos2(card.center().x, ty + 6.5), Align2::CENTER_CENTER, theme::semibold(11.0), Color32::WHITE.gamma_multiply(am));
            } else {
                let total = super::song_length(app, track.as_ref());
                let played = app.seek_drag.unwrap_or(app.audio.status.position_smooth().as_secs_f32()).min(total.max(0.0));
                let dim = Color32::from_white_alpha(130).gamma_multiply(am);
                let font = theme::regular(10.5);
                crossfade(ui, "notch-time-played", pos2(left, ty), egui::Align::LEFT, &crate::ui::fmt_time(played as u32), font.clone(), dim);
                crossfade(ui, "notch-time-total", pos2(right, ty), egui::Align::RIGHT, &crate::ui::fmt_time(total as u32), font, dim);
                let bar = Rect::from_min_max(pos2(left + 42.0, ty + 5.0), pos2(right - 42.0, ty + 8.0));
                seek(app, ui, bar, track.as_ref(), colors, am, controls);
            }

            // Seven evenly spaced transport controls with play/pause in the center.
            let slot = (right - left) / 7.0;
            let cy = ct + TRANSPORT_Y;
            let at = |i: usize| pos2(left + slot * (i as f32 + 0.5), cy);
            let enabled = controls && track.is_some();

            like_button(app, ui, at(0), am, enabled);
            let shuffled = app.queue.shuffled();
            if round_button(ui, at(1), icon::SHUFFLE, crate::tr!("ui-shuffle"), "shuffle", am, if shuffled { accent } else { Color32::WHITE }, shuffled) && controls {
                app.toggle_shuffle();
            }
            if round_button(ui, at(2), icon::SKIP_BACK, crate::tr!("ui-previous"), "prev", am, Color32::WHITE, false) && enabled {
                app.prev();
            }
            let playing = app.playing();
            let play = Rect::from_center_size(at(3), vec2(48.0, 44.0));
            let resp = named(ui.interact(play, ui.scope_id().with("notch-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") })
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let hov = theme::anim_bool(&ctx, resp.id.with("h"), resp.hovered(), 0.15);
            let look = &crate::preset::active().app.controls;
            let scale = if resp.is_pointer_button_down_on() { look.press_scale } else { 1.0 + (look.play_hover_scale - 1.0) * hov };
            ui.painter().circle_filled(at(3), 17.0 * scale, Color32::WHITE.gamma_multiply(am));
            super::play_glyph(app, ui, at(3), 1.2 * scale, Color32::BLACK.gamma_multiply(am), now);
            if resp.clicked() && enabled {
                app.toggle();
            }
            if round_button(ui, at(4), icon::SKIP_FORWARD, crate::tr!("ui-next"), "next", am, Color32::WHITE, false) && enabled {
                app.next();
            }
            let (repeat_icon, repeating) = match app.queue.repeat {
                super::super::Repeat::Off => (icon::REPEAT, false),
                super::super::Repeat::All => (icon::REPEAT, true),
                super::super::Repeat::One => (icon::REPEAT_1, true),
            };
            if round_button(ui, at(5), repeat_icon, crate::tr!("ui-repeat"), "repeat", am, if repeating { accent } else { Color32::WHITE }, repeating) && controls {
                app.queue.repeat = app.queue.repeat.next();
            }
            if round_button(ui, at(6), icon::LIST_MUSIC, crate::tr!("ui-up-next"), "lists", am, Color32::WHITE, false) && controls {
                set_list(&ctx, true);
            }
        }

        if y > 0.01 && l < 0.1 {
            let area = Rect::from_min_max(pos2(card.left() + pad, content_top + LYRICS_Y), pos2(card.right() - pad, shape.bottom() - 12.0));
            if area.height() > 12.0 {
                let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-lyrics").max_rect(area));
                child.set_clip_rect(area.intersect(ui.clip_rect()));
                child.multiply_opacity(a * y);
                if !live || y < 0.9 {
                    child.disable();
                }
                super::card_lyrics(app, &mut child, area, 1.0, now, true);
            }
        }

        let al = a * l;
        if al > 0.01 {
            let area = Rect::from_min_max(pos2(card.left() + pad, ct + 76.0), pos2(card.right() - pad, shape.bottom() - 10.0));
            let heading = Rect::from_min_size(area.min, vec2(area.width(), 32.0));
            text_at(ui, heading.min + vec2(2.0, 3.0), crate::tr!("ui-up-next"), theme::semibold(12.0), Color32::from_rgb(0xA0, 0xA0, 0xA0).gamma_multiply(al), heading.width() - 32.0);
            if round_button(ui, pos2(heading.right() - 12.0, heading.center().y), icon::CHEVRON_DOWN, crate::tr!("ui-close"), "list-back", al, Color32::WHITE, false) && live && l > 0.9 {
                set_list(&ctx, false);
            }
            let list_area = Rect::from_min_max(pos2(area.left(), heading.bottom() + 4.0), area.max);
            if list_area.height() > 12.0 {
                let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-queue").max_rect(list_area));
                child.set_clip_rect(list_area.intersect(ui.clip_rect()));
                child.multiply_opacity(al);
                if !live || l < 0.9 || !list_open(&ctx) {
                    child.disable();
                }
                super::up_next_list(app, &mut child, list_area, true);
                // Rows dissolve into the card at both ends instead of being cut off.
                let (tint_top, tint_bottom) = (shape.top() + below, shape.bottom());
                let backdrop = |y: f32| {
                    let k = ((y - tint_top) / (tint_bottom - tint_top).max(1.0)).clamp(0.0, 1.0);
                    theme::lerp_color(Color32::BLACK, colors[0], 0.32 * k * h).gamma_multiply(al)
                };
                list_edge_fades(ui, list_area, backdrop);
            }
        }
    }
    ui.set_clip_rect(ctx.content_rect());
    toast(app, ui, shape);

    focus_dialog(&ctx, matches!(app.dialog, Some(Dialog::PickPlaylist { .. } | Dialog::NewPlaylist { .. })));
    if app.dialog.is_some() {
        set_click_through(false);
        app.draw_dialog(&ctx);
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-modal"), app.dialog.is_some()));
    // Saved after controls so a speaker click doesn't trigger the wheel badge on the next frame.
    ctx.data_mut(|d| d.insert_temp(level_id, app.audio.volume()));

    if app.playing() {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

/// The card's color deepens below the hardware notch, whose band stays black.
fn tint(ui: &Ui, shape: Rect, top: f32, radius: f32, color: Color32, k: f32) {
    let bottom = shape.bottom();
    if k < 0.01 || bottom - top < 8.0 {
        return;
    }
    let r = radius.min((bottom - top) / 2.0);
    let mut rows = vec![top, bottom - r];
    rows.extend((1..=8).map(|i| bottom - r + r * (i as f32 / 8.0 * std::f32::consts::FRAC_PI_2).sin()));
    let mut mesh = egui::Mesh::default();
    for (n, &y) in rows.iter().enumerate() {
        let inset = if y > bottom - r { r - (r * r - (y - (bottom - r)).powi(2)).max(0.0).sqrt() } else { 0.0 };
        let c = color.gamma_multiply(0.32 * ((y - top) / (bottom - top)).clamp(0.0, 1.0) * k);
        mesh.colored_vertex(pos2(shape.left() + inset, y), c);
        mesh.colored_vertex(pos2(shape.right() - inset, y), c);
        if n > 0 {
            let i = 2 * (n as u32 - 1);
            mesh.add_triangle(i, i + 1, i + 3);
            mesh.add_triangle(i, i + 3, i + 2);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Gradient strips over the top and bottom of a scrolling list, from the card's own
/// color at the list's edge to nothing 16 points in.
fn list_edge_fades(ui: &Ui, list: Rect, backdrop: impl Fn(f32) -> Color32) {
    const FADE: f32 = 16.0;
    let mut mesh = egui::Mesh::default();
    let mut strip = |top: f32, bottom: f32, from: Color32, to: Color32| {
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(list.left(), top), from);
        mesh.colored_vertex(pos2(list.right(), top), from);
        mesh.colored_vertex(pos2(list.right(), bottom), to);
        mesh.colored_vertex(pos2(list.left(), bottom), to);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    };
    strip(list.top(), list.top() + FADE, backdrop(list.top()), Color32::TRANSPARENT);
    strip(list.bottom() - FADE, list.bottom(), Color32::TRANSPARENT, backdrop(list.bottom()));
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn sleep_label(app: &App) -> String {
    match app.sleep {
        None => crate::tr!("player-sleep-off").to_owned(),
        Some(super::super::Sleep::SongEnd) => crate::tr!("player-sleep-song-end").to_owned(),
        Some(super::super::Sleep::At(at)) => crate::tr!("player-sleep-minutes", minutes = at.saturating_duration_since(std::time::Instant::now()).as_secs().div_ceil(60)),
    }
}

fn sleep_choices(app: &mut App, ui: &mut Ui) {
    let mut pick = None;
    if widgets::menu_choice(ui, crate::tr!("player-sleep-off"), app.sleep.is_none()) {
        pick = Some(None);
    }
    for m in [15, 30, 45, 60] {
        if widgets::menu_choice(ui, &crate::tr!("player-sleep-minutes", minutes = m), false) {
            pick = Some(Some(super::super::Sleep::At(std::time::Instant::now() + Duration::from_secs(m * 60))));
        }
    }
    if widgets::menu_choice(ui, crate::tr!("player-sleep-song-end"), app.sleep == Some(super::super::Sleep::SongEnd)) {
        pick = Some(Some(super::super::Sleep::SongEnd));
    }
    if let Some(sleep) = pick {
        app.set_sleep(sleep);
    }
}

/// Crossfade individual changed digits in fixed-width slots so the colon never shifts.
fn crossfade(ui: &Ui, id: &str, anchor: Pos2, align: egui::Align, text: &str, font: egui::FontId, color: Color32) {
    let now = ui.input(|i| i.time);
    let key = egui::Id::unique(id);
    let (mut old, mut cur, mut since): (String, String, f64) =
        ui.ctx().data(|d| d.get_temp(key)).unwrap_or((text.to_owned(), text.to_owned(), now - 10.0));
    if cur != text {
        old = std::mem::replace(&mut cur, text.to_owned());
        since = if old.chars().count() == cur.chars().count() { now } else { now - 10.0 };
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, (old.clone(), cur.clone(), since)));
    let t = if theme::anim_off() { 1.0 } else { theme::ease_out(((now - since) / theme::secs(0.7)) as f32) };
    let size = |c: char| ui.painter().layout_no_wrap(c.to_string(), font.clone(), color).size().x;
    let slot = ('0'..='9').map(size).fold(0.0, f32::max);
    let width = |c: char| if c.is_ascii_digit() { slot } else { size(c) };
    let total: f32 = cur.chars().map(width).sum();
    let mut x = match align {
        egui::Align::Center => anchor.x - total / 2.0,
        egui::Align::Max => anchor.x - total,
        _ => anchor.x,
    };
    let old_chars: Vec<char> = old.chars().collect();
    for (i, c) in cur.chars().enumerate() {
        let w = width(c);
        let put = |c: char, k: f32| {
            let galley = ui.painter().layout_no_wrap(c.to_string(), font.clone(), color);
            let at = pos2(x + (w - galley.size().x) / 2.0, anchor.y);
            ui.painter().galley_with_override_text_color(at, galley, color.gamma_multiply(k));
        };
        match old_chars.get(i) {
            Some(&was) if was != c && t < 1.0 => {
                put(was, 1.0 - t);
                put(c, t);
            }
            _ => put(c, 1.0),
        }
        x += w;
    }
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
}

fn disc_angle(ctx: &egui::Context, playing: bool) -> f32 {
    let id = egui::Id::unique("notch-disc");
    let mut angle = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    if playing {
        angle = (angle + ctx.input(|i| i.stable_dt) * 1.6) % std::f32::consts::TAU;
        ctx.data_mut(|d| d.insert_temp(id, angle));
    }
    angle
}

/// Subtle CD rim, frosted inner ring, white hub, and center hole scaled to the disc radius.
fn paint_cd_overlay(ui: &Ui, center: Pos2, r: f32) {
    if r < 6.0 {
        return;
    }
    let p = ui.painter();
    let rim = (r * 0.055).clamp(0.7, 1.8);
    // Outer translucent silver rim.
    p.circle_stroke(center, r - rim * 0.5, egui::Stroke::new(rim, Color32::from_rgba_unmultiplied(235, 240, 248, 175)));
    p.circle_stroke(center, r - rim - 0.5, egui::Stroke::new(0.6, Color32::from_black_alpha(90)));
    // Frosted inner ring around the hub.
    p.circle_filled(center, r * 0.36, Color32::from_white_alpha(44));
    p.circle_stroke(center, r * 0.36, egui::Stroke::new(0.6, Color32::from_white_alpha(90)));
    // Matte white center hub with subtle inner bevel.
    p.circle_filled(center, r * 0.25, Color32::from_rgba_unmultiplied(238, 240, 246, 238));
    p.circle_stroke(center, r * 0.25, egui::Stroke::new(0.6, Color32::from_black_alpha(45)));
    p.circle_stroke(center, r * 0.16, egui::Stroke::new(0.7, Color32::from_black_alpha(26)));
    // Center spindle hole.
    p.circle_filled(center, r * 0.095, Color32::from_rgba_unmultiplied(18, 20, 26, 235));
    p.circle_stroke(center, r * 0.095, egui::Stroke::new(0.6, Color32::from_white_alpha(85)));
}

/// Text too long for `width`, scrolling continuously via the shared title marquee so
/// explicit badges stay pinned and faded edges work over any backdrop.
fn scrolling_line(ui: &Ui, pos: Pos2, text: &str, explicit: bool, font: egui::FontId, color: Color32, width: f32) {
    if !theme::anim_off() && width > 0.0 {
        let now = ui.input(|i| i.time);
        let id = egui::Id::unique(("notch-marquee", text, font.size.to_bits()));
        let elapsed = ui.ctx().data_mut(|data| {
            let (mut start, last, old_width) = data.get_temp::<(f64, f64, f32)>(id).unwrap_or((now, now, width));
            if now - last > 0.25 || (old_width - width).abs() > 0.5 {
                start = now;
            }
            data.insert_temp(id, (start, now, width));
            (now - start) as f32
        });
        if widgets::title_scrolled_at(ui, pos, text, explicit, font.clone(), color, width, elapsed, None).is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
            return;
        }
    }
    title_at(ui, pos, text, explicit, font, color, width);
}

pub fn toast_hovered(ctx: &egui::Context) -> bool {
    let rect = ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique("notch-toast-rect"))).unwrap_or(Rect::NOTHING);
    ctx.pointer_hover_pos().is_some_and(|p| rect.contains(p))
}

fn toast(app: &mut App, ui: &Ui, shape: Rect) {
    let rect_id = egui::Id::unique("notch-toast-rect");
    let Some((msg, shown)) = app.toast.as_ref().map(|(m, s)| (m.clone(), *s)) else {
        ui.ctx().data_mut(|d| d.insert_temp(rect_id, Rect::NOTHING));
        return;
    };
    if shown < 0.0 {
        ui.ctx().data_mut(|d| d.insert_temp(rect_id, Rect::NOTHING));
        return;
    }
    let age = (super::super::clock() - shown) as f32;
    let hold = app.toast_hold();
    let t = if theme::anim_off() { 1.0 } else { theme::ease_out(age / theme::secs(0.25) as f32) }
        * (1.0 - ((age - hold) / theme::secs(0.4) as f32).clamp(0.0, 1.0));
    if t <= 0.01 {
        ui.ctx().data_mut(|d| d.insert_temp(rect_id, Rect::NOTHING));
        return;
    }
    let ink = Color32::WHITE.gamma_multiply(t);
    let galley = ui.painter().layout_no_wrap(msg, theme::regular(12.0), ink);
    let undo = app.undo.as_ref().map(|u| u.button()).map(|(label, tip)| {
        (ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(12.0), ink), label, tip)
    });
    let extra_w = undo.as_ref().map_or(0.0, |(g, ..)| 10.0 + g.size().x);
    let size = vec2(galley.size().x + extra_w, galley.size().y) + vec2(28.0, 18.0);
    let top = shape.bottom() + 10.0 + 8.0 * (1.0 - t);
    let rect = Rect::from_center_size(pos2(shape.center().x, top + size.y / 2.0), size);
    ui.painter().rect_filled(rect, size.y / 2.0, Color32::BLACK.gamma_multiply(t));
    let msg_pos = rect.min + vec2(14.0, 9.0);
    let msg_end = msg_pos.x + galley.size().x;
    ui.painter().galley(msg_pos, galley, Color32::WHITE);
    if let Some((ug, label, tip)) = undo {
        let ur = Rect::from_min_size(pos2(msg_end + 10.0, msg_pos.y), ug.size());
        let mut resp = named(ui.interact(ur.expand(4.0), ui.scope_id().with("notch-toast-undo"), Sense::click()), label)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some(tip) = tip {
            resp = resp.on_hover_text(tip);
        }
        if resp.hovered() {
            ui.painter().hline(ur.x_range(), ur.bottom(), egui::Stroke::new(1.0, ink));
        }
        ui.painter().galley(ur.min, ug, Color32::WHITE);
        if resp.clicked() {
            app.actions.push(Action::Undo);
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(rect_id, rect));
    ui.ctx().request_repaint();
}

fn volume(app: &mut App, ui: &mut Ui, center: Pos2, opacity: f32, enabled: bool) {
    let level = app.audio.volume();
    let glyph = if level == 0.0 { icon::VOLUME_X } else if level < 0.5 { icon::VOLUME_1 } else { icon::VOLUME_2 };
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-volume").max_rect(Rect::from_center_size(center, vec2(40.0, 40.0))));
    if !enabled {
        child.disable();
    }
    let resp = round_control(&mut child, center, glyph, crate::tr!("ui-mute"), "mute", opacity, Color32::WHITE, false)
        .on_hover_text(crate::tr!("player-notch-volume-hint"));
    app.volume_wheel.cover(&child, resp.rect, false);
    if resp.clicked() {
        super::toggle_mute(app, &child);
        child.data_mut(|d| d.insert_temp(egui::Id::unique("notch-volume-shown"), f64::NEG_INFINITY));
    }
}

fn volume_badge(ui: &Ui, center: Pos2, level: f32, opacity: f32) {
    let text = crate::tr!("player-notch-volume", percent = (level * 100.0).round());
    let galley = widgets::galley(ui, &text, theme::regular(10.0), Color32::WHITE.gamma_multiply(opacity), f32::INFINITY);
    let badge = Rect::from_center_size(center, galley.size() + vec2(12.0, 4.0));
    ui.painter().rect_filled(badge, 9.0, Color32::from_white_alpha((32.0 * opacity) as u8));
    ui.painter().galley(center - galley.size() / 2.0, galley, Color32::WHITE);
}

fn tools(app: &mut App, ui: &mut Ui, center: Pos2, opacity: f32, enabled: bool) {
    let ctx = ui.ctx().clone();
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-tools").max_rect(Rect::from_center_size(center, vec2(40.0, 40.0))));
    if !enabled {
        child.disable();
    }
    let resp = round_control(&mut child, center, icon::ELLIPSIS_VERTICAL, crate::tr!("ui-options"), "options", opacity, Color32::WHITE, false)
        .on_hover_text(crate::tr!("ui-options"));
    let devices = resp.id.with("devices");
    let mut open_devices = false;
    widgets::menu_popup(&resp).align(egui::RectAlign::BOTTOM_END).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        widgets::menu_body(ui, 280.0);
        let lyrics = lyrics_open(&ctx);
        if widgets::menu_choice(ui, crate::tr!("settings-lyrics"), lyrics) {
            set_lyrics(&ctx, !lyrics);
            app.mini.lyric_view.resume();
        }
        let keep = held(&ctx);
        if widgets::menu_choice(ui, crate::tr!("player-notch-keep-open"), keep) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-held"), !keep));
        }
        widgets::menu_divider(ui);
        if widgets::menu_action(ui, Some(icon::MONITOR_SPEAKER), crate::tr!("settings-output-device")) {
            open_devices = true;
        }
        if !app.jam.active() {
            let label = format!("{} · {}", crate::tr!("player-sleep-timer"), sleep_label(app));
            widgets::menu_submenu(ui, Some(icon::HISTORY), &label, |ui| {
                widgets::menu_body(ui, 220.0);
                sleep_choices(app, ui);
            });
            if app.sleep.is_some() {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
    });
    if open_devices {
        egui::Popup::open_id(&ctx, devices);
    }
    let popup = widgets::menu_popup(&resp).id(devices).open_memory(None).align(egui::RectAlign::BOTTOM_END);
    super::super::pages::play_on_menu(app, open_devices, popup, 320.0);
}

fn like_button(app: &mut App, ui: &mut Ui, center: Pos2, opacity: f32, enabled: bool) {
    let rect = Rect::from_center_size(center, vec2(40.0, 40.0));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("notch-like").max_rect(rect));
    if !enabled {
        child.disable();
    }
    let ui = &child;
    let track = app.playing_track().or_else(|| app.current());
    let track_id = track.map(|t| t.id.as_str()).unwrap_or_default();
    let liked = app.heard_liked();
    let name = if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") };
    let resp = named(ui.interact(rect, ui.scope_id().with((track_id, app.generation)), Sense::click()), name)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let gesture = super::super::ratings::like_gesture(ui, &resp, (), liked, None);
    let resp = if gesture.hint { resp } else { resp.on_hover_text(name) };
    let hover = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let pop = theme::anim_bool(ui.ctx(), ("liked", track_id), liked, 0.3);
    ui.painter().circle_filled(center, 18.0, Color32::from_white_alpha((25.5 * hover * opacity) as u8));
    let size = 19.0 * (1.0 + (app.look().chrome.like_hover_scale - 1.0) * hover)
        * (1.0 + 0.25 * (pop * std::f32::consts::PI).sin());
    let idle = theme::lerp_color(Color32::from_gray(160), Color32::WHITE, hover);
    let outline = theme::lerp_color(idle, theme::RED, pop).gamma_multiply(opacity);
    super::super::ratings::unlike_heart(ui, center, size, pop, outline, theme::RED.gamma_multiply(opacity), gesture.progress);
    if gesture.hint {
        super::super::ratings::unlike_hint(ui, &resp);
    }
    if gesture.activate {
        if !app.logged_in {
            app.toast(crate::tr!("status-sign-in-like"));
        } else if let Some(action) = app.heard_like_action(!liked) {
            app.actions.push(action);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn round_button(ui: &mut Ui, center: Pos2, glyph: char, name: &str, id: &str, opacity: f32, color: Color32, active: bool) -> bool {
    round_control(ui, center, glyph, name, id, opacity, color, active).on_hover_text(name).clicked()
}

#[allow(clippy::too_many_arguments)]
fn round_control(ui: &mut Ui, center: Pos2, glyph: char, name: &str, id: &str, opacity: f32, color: Color32, active: bool) -> egui::Response {
    let rect = Rect::from_center_size(center, vec2(40.0, 40.0));
    let resp = ui.interact(rect, ui.scope_id().with(("notch-btn", id)), Sense::click());
    let resp = named(resp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let look = &crate::preset::active().app.controls;
    let down = resp.is_pointer_button_down_on();
    let scale = if down { look.press_scale } else { 1.0 + (look.hover_scale - 1.0) * h };
    let fill = (24.0 / 255.0 * h).max(if down { look.press_fill } else { 0.0 });
    ui.painter().circle_filled(center, 12.0 * scale, Color32::from_white_alpha((255.0 * fill * opacity) as u8));
    let ink = color.gamma_multiply(opacity * (0.82 + 0.18 * h));
    icon_at(ui, center, glyph, 16.0 * scale, ink);
    if active {
        ui.painter().circle_filled(pos2(center.x, center.y + 16.0), 2.0, color.gamma_multiply(opacity));
    }
    resp
}

/// Seven-bar spectrum visualizer that spreads outward from the center bass bar.
fn waveform(app: &App, ui: &Ui, wing: Rect, colors: [Color32; 2], opacity: f32) {
    if opacity <= 0.01 || wing.width() < 10.0 || wing.height() < 6.0 {
        return;
    }
    const N: usize = 7;
    const MID: usize = N / 2;
    let fit = (wing.width() / 44.0).min(1.0);
    let w = 3.0 * fit;
    let gap = 3.0 * fit;
    const BAND: [usize; MID + 1] = [2, 5, 9, 13];
    const SHAPE: [f32; MID + 1] = [1.0, 0.78, 0.58, 0.42];
    let bars = app.audio.status.spectrum();
    let playing = app.playing();
    let id = egui::Id::unique("notch-wave");
    let mut st: [[f32; MID + 1]; 3] = ui.ctx().data(|d| d.get_temp(id)).unwrap_or([[0.0; MID + 1]; 3]);
    let [level, avg, peak] = &mut st;
    for d in 0..=MID {
        let v = match (playing, d) {
            (false, _) => 0.0,
            (_, 0) => bars[..6].iter().copied().fold(0.0, f32::max),
            _ => (bars[BAND[d]] + bars[BAND[d] + 1]) / 2.0,
        };
        if playing {
            avg[d] += (v - avg[d]) * 0.015;
            peak[d] = if v > peak[d] { v } else { peak[d] + (avg[d] - peak[d]) * 0.004 };
            let range = (peak[d] - avg[d]).max(0.06);
            let x = (v - avg[d]) / range;
            let target = (0.4 + 0.6 * x).clamp(0.0, 1.0) * SHAPE[d];
            let up = 0.7 - 0.1 * d as f32;
            let k = if target > level[d] { up } else { 0.22 };
            level[d] += (target - level[d]) * k;
        } else {
            level[d] *= 0.85;
        }
    }
    let level = *level;
    ui.ctx().data_mut(|data| data.insert_temp(id, st));
    let max_h = (wing.height() - 4.0).clamp(8.0, 24.0);
    let total = N as f32 * w + (N as f32 - 1.0) * gap;
    let x = wing.center().x - total / 2.0;
    for i in 0..N {
        let d = i.abs_diff(MID);
        let t = i as f32 / (N - 1) as f32;
        let h = 3.0 + (max_h - 3.0) * level[d];
        let bar = Rect::from_center_size(pos2(x + i as f32 * (w + gap) + w / 2.0, wing.center().y), vec2(w, h));
        let color = theme::lerp_color(theme::lerp_color(colors[0], Color32::WHITE, 0.12), colors[1], t);
        ui.painter().rect_filled(bar, 1.5, color.gamma_multiply(opacity));
    }
}

fn seek(app: &mut App, ui: &mut Ui, bar: Rect, track: Option<&crate::model::Track>, colors: [Color32; 2], opacity: f32, live: bool) {
    let total = super::song_length(app, track);
    let status = app.audio.status.clone();
    let pos = app.seek_drag.unwrap_or(status.position_smooth().as_secs_f32()).min(total.max(0.0));
    let frac = if total > 0.0 { (pos / total).clamp(0.0, 1.0) } else { 0.0 };
    ui.painter().rect_filled(bar, 1.5, Color32::from_white_alpha((40.0 * opacity) as u8));
    let right = bar.left() + bar.width() * frac;
    if right - bar.left() > 0.5 {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(pos2(bar.left(), bar.top()), colors[0].gamma_multiply(opacity));
        mesh.colored_vertex(pos2(right, bar.top()), colors[1].gamma_multiply(opacity));
        mesh.colored_vertex(pos2(right, bar.bottom()), colors[1].gamma_multiply(opacity));
        mesh.colored_vertex(pos2(bar.left(), bar.bottom()), colors[0].gamma_multiply(opacity));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    }
    if !live || total <= 0.0 {
        return;
    }
    let hit = Rect::from_min_max(bar.min - vec2(0.0, 8.0), bar.max + vec2(0.0, 3.0));
    let resp = ui.interact(hit, ui.scope_id().with("notch-seek"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(p) = resp.interact_pointer_pos() {
        let at = ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0) * total;
        if resp.dragged_by(egui::PointerButton::Primary) {
            app.seek_drag = Some(at);
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) || resp.clicked() {
            app.seek_drag = None;
            app.actions.push(Action::Seek(at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_controls_and_panels_inside_the_card() {
        for zoom in [0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
            for has_notch in [false, true] {
                let k = 1.0 / zoom;
                let notch_h = 34.0 * k;
                let top_center = pos2(-400.0 * k, 20.0 * k);
                let hover = hover_rect(top_center, notch_h, has_notch);
                let g = Geometry {
                    screen: Rect::from_min_size(pos2(-1512.0 * k, 0.0), vec2(1512.0, 982.0) * k),
                    idle: Rect::from_min_size(top_center - vec2(100.0 * k, 0.0), vec2(200.0, 34.0) * k),
                    hover,
                    notch_h,
                    has_notch,
                    native_to_ui: k,
                };
                let content_top = hover.top() + if has_notch { notch_h + HARDWARE_GAP } else { 12.0 };
                let controls = Rect::from_min_max(
                    pos2(hover.left() + 16.0, content_top),
                    pos2(hover.right() - 16.0, content_top + TRANSPORT_Y + 22.0),
                );
                assert!(hover.contains_rect(controls), "clipped controls at zoom {zoom}");
                assert_eq!(hover.center().x, top_center.x);
                assert_eq!(hover.width(), HOVER_W);
                assert_eq!(card_rect(&g, 0.0, 0.0), hover);
                let open = card_rect(&g, 1.0, 0.0);
                let list_top = content_top + 76.0 + 32.0 + 4.0;
                assert!(open.bottom() - 10.0 - list_top >= 120.0, "clipped queue at zoom {zoom}");
                let lyrics = card_rect(&g, 0.0, 1.0);
                assert!(lyrics.bottom() - 12.0 - (content_top + LYRICS_Y) >= 120.0, "clipped lyrics at zoom {zoom}");
            }
        }
    }

    #[test]
    fn lyrics_and_queue_are_exclusive_and_reentering_releases_the_card() {
        let ctx = egui::Context::default();
        set_lyrics(&ctx, true);
        assert!(lyrics_open(&ctx));
        assert!(!list_open(&ctx));
        set_list(&ctx, true);
        assert!(list_open(&ctx));
        assert!(!lyrics_open(&ctx));
        set_lyrics(&ctx, true);
        assert!(!list_open(&ctx));
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-held"), true));
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-menu-area"), Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0))));
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("notch-volume-shown"), 3.0));
        assert!(held(&ctx));
        reset_hover(&ctx);
        assert!(!held(&ctx));
        assert!(!lyrics_open(&ctx));
        assert!(!list_open(&ctx));
        assert_eq!(lyrics_t(&ctx), 0.0);
        assert_eq!(ctx.data(|d| d.get_temp::<Rect>(egui::Id::unique("notch-menu-area"))), Some(Rect::NOTHING));
        assert_eq!(ctx.data(|d| d.get_temp::<f64>(egui::Id::unique("notch-volume-shown"))), Some(f64::NEG_INFINITY));
    }

    #[test]
    fn transparent_corners_and_hover_grace_do_not_take_clicks() {
        let rect = Rect::from_min_size(pos2(100.0, 0.0), vec2(380.0, 170.0));
        for has_notch in [false, true] {
            assert!(contains_shape(rect, 22.0, has_notch, rect.center()));
            assert!(!contains_shape(rect, 22.0, has_notch, rect.left_bottom()));
            assert!(!contains_shape(rect, 22.0, has_notch, rect.right_bottom()));
            let outside = rect.right_center() + vec2(10.0, 0.0);
            assert!(rect.expand(KEEP_OPEN).contains(outside));
            assert!(!contains_shape(rect, 22.0, has_notch, outside));
        }
        assert!(contains_shape(rect, 22.0, true, rect.left_top()));
        assert!(!contains_shape(rect, 22.0, false, rect.left_top()));
    }
}
