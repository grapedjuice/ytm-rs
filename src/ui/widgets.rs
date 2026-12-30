//! Reusable, hand-painted widgets. Everything custom-painted gets an accessible name
//! (`named`), so screen readers and UI Automation can see and invoke it.

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Ui, Vec2, pos2, vec2};

use super::Action;
use super::edge_fade::EdgeFade;
use crate::model::{Card, Link, Target, Thumb, Track, pick_thumb, sized};
use crate::theme::{self, icon};
use crate::ytm::SongRating;

/// The pointer is over `resp` with no other layer on top there. egui's own `contains_pointer`
/// looks past the edge of a thin target on a higher layer (the progress line's, just above
/// the player bar), so whatever's under it would light up as if pointed at.
pub fn pointer_on(resp: &Response) -> bool {
    resp.contains_pointer() && resp.ctx.input(|i| i.pointer.latest_pos()).and_then(|p| resp.ctx.layer_id_at(p)).is_none_or(|l| l == resp.layer_id)
}

/// A song's shape as bars along `area`, as tall as it at the loudest and standing on its
/// bottom, or about its middle: `played` up to that x, `rest` past it, `shown` of the way in.
pub fn paint_wave(p: &egui::Painter, wave: &crate::waveform::Waveform, area: Rect, align: egui::Align, x: f32, (played, rest): (Color32, Color32), shown: f32) {
    const STEP: f32 = 4.0;
    const WIDE: f32 = 2.0;
    let n = (area.width() / STEP) as usize;
    if n == 0 || shown <= 0.0 {
        return;
    }
    let step = area.width() / n as f32;
    for (i, tall) in wave.bars(n).into_iter().enumerate() {
        let left = area.left() + step * i as f32 + (step - WIDE) / 2.0;
        let size = egui::vec2(WIDE, (area.height() * tall).max(WIDE));
        let bar = match align {
            egui::Align::Center => Rect::from_center_size(egui::pos2(left + WIDE / 2.0, area.center().y), size),
            _ => Rect::from_min_size(egui::pos2(left, area.bottom() - size.y), size),
        };
        // The one being played fills as it goes.
        let c = theme::lerp_color(rest, played, ((x - left) / WIDE).clamp(0.0, 1.0));
        p.rect_filled(bar, WIDE / 2.0, c.gamma_multiply(shown));
    }
}

pub fn named(resp: Response, name: &str) -> Response {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp
}

/// `on_hover_text`, but beside the widget, not under it: on the collapsed rail, a tip under
/// an item covers the next one.
pub fn side_tip(resp: Response, text: &str) -> Response {
    let mut tip = egui::containers::Tooltip::for_enabled(&resp);
    tip.popup = tip.popup.align(egui::RectAlign::RIGHT);
    tip.show(|ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        ui.label(text);
    });
    resp
}

/// Single-line text truncated with an ellipsis to `width`. Right-to-left text is put in
/// display order (`bidi`), and cut at its end (the left) when it doesn't fit.
pub fn galley(ui: &Ui, text: &str, font: egui::FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    galley_based(ui, text, font, color, width, None)
}

/// The interface's own text reads its language's way, whatever a sentence starts with.
pub fn ui_base() -> Option<bool> {
    crate::i18n::rtl().then_some(true)
}

/// [`galley`], read right to left or not as `base` says (`None`: by its first letter
/// with a direction; see [`crate::bidi::job_based`]).
pub fn galley_based(ui: &Ui, text: &str, font: egui::FontId, color: Color32, width: f32, base: Option<bool>) -> std::sync::Arc<egui::Galley> {
    let width = width.max(10.0);
    let rtl = base.unwrap_or_else(|| crate::bidi::rtl_base(text));
    let mut job = if !crate::bidi::has_rtl(text) {
        egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color)
    } else if rtl {
        crate::bidi::job_based(&rtl_fit(ui, text, &font, width), font, color, Some(true))
    } else {
        crate::bidi::job_based(text, font, color, Some(false))
    };
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Right-to-left `text`, shortened at its logical end with "…" until it fits `width`
/// (egui would cut the right side, the start of the line).
fn rtl_fit(ui: &Ui, text: &str, font: &egui::FontId, width: f32) -> String {
    let fits = |s: &str| ui.fonts_mut(|f| f.layout_job(crate::bidi::job(s, font.clone(), Color32::WHITE)).size().x) <= width;
    if fits(text) {
        return text.to_owned();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let cut = |n: usize| format!("{}…", text[..chars.get(n).map_or(text.len(), |c| c.0)].trim_end());
    // The most characters that fit with the ellipsis.
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(&cut(mid)) { lo = mid } else { hi = mid - 1 }
    }
    cut(lo)
}

/// A line of text at `pos` whose end, when it's cut short at `width`, fades over `fade` points.
pub fn faded_text_at(ui: &Ui, pos: Pos2, text: &str, font: egui::FontId, color: Color32, width: f32, fade: f32) -> Rect {
    let g = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let rect = Rect::from_min_size(pos, vec2(g.size().x.min(width), g.size().y));
    if g.size().x <= width || fade <= 0.0 {
        let cut = g.size().x > width;
        ui.painter().with_clip_rect(rect.expand2(vec2(0.0, 2.0))).galley(pos, g, color);
        if cut && color.a() >= 16 {
            tip_full_text(ui, rect, text);
        }
        return rect;
    }
    // The glyphs' own mesh, each vertex's alpha by how near the edge it is.
    let mut mesh = egui::Mesh::with_texture(egui::TextureId::default());
    let [w, h] = ui.ctx().fonts(|f| f.font_image_size());
    for row in &g.rows {
        for gl in &row.row.glyphs {
            let uv = gl.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let r = Rect::from_min_size(pos + row.pos.to_vec2() + gl.pos.to_vec2() + uv.offset, uv.size);
            let a = |x: f32| ((pos.x + width - x) / fade).clamp(0.0, 1.0);
            let base = mesh.vertices.len() as u32;
            let u = |x: u16| x as f32 / w as f32;
            let v = |y: u16| y as f32 / h as f32;
            let c = |x: f32| theme::with_alpha(color, a(x));
            mesh.vertices.push(egui::epaint::Vertex { pos: r.left_top(), uv: pos2(u(uv.min[0]), v(uv.min[1])), color: c(r.left()) });
            mesh.vertices.push(egui::epaint::Vertex { pos: r.right_top(), uv: pos2(u(uv.max[0]), v(uv.min[1])), color: c(r.right()) });
            mesh.vertices.push(egui::epaint::Vertex { pos: r.right_bottom(), uv: pos2(u(uv.max[0]), v(uv.max[1])), color: c(r.right()) });
            mesh.vertices.push(egui::epaint::Vertex { pos: r.left_bottom(), uv: pos2(u(uv.min[0]), v(uv.max[1])), color: c(r.left()) });
            mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    ui.painter().with_clip_rect(rect.expand2(vec2(0.0, 2.0))).add(egui::Shape::mesh(mesh));
    if color.a() >= 16 {
        tip_full_text(ui, rect, text);
    }
    rect
}

/// Wrapped text, at most `rows` lines.
pub fn galley_wrapped(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> std::sync::Arc<egui::Galley> {
    galley_wrapped_based(ui, text, font, color, width, rows, None)
}

/// [`galley_wrapped`], read right to left or not as `base` says (see [`galley_based`]).
pub fn galley_wrapped_based(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
    rows: usize,
    base: Option<bool>,
) -> std::sync::Arc<egui::Galley> {
    let width = width.max(10.0);
    if !crate::bidi::has_rtl(text) {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = false;
        job.wrap.overflow_character = Some('…');
        return ui.fonts_mut(|f| f.layout_job(job));
    }
    // Wrapped in reading order, then each row put in display order on its own (ordering
    // the whole text first would start the first row with the end of the sentence). The
    // rows are worked out here by measuring: a shaped row's glyphs don't count its
    // letters (لا is two letters in one glyph), so cutting the text by them split words.
    let measure = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x);
    let rows_text = wrap_rows(text, width, rows, measure);
    let rtl = base.unwrap_or_else(|| crate::bidi::rtl_base(text));
    ui.fonts_mut(|f| f.layout_job(crate::bidi::job_based(&rows_text.join("\n"), font, color, Some(rtl))))
}

/// `text` in rows no wider than `width` by `measure`, broken between words, at most
/// `rows` of them, the last ending in "…" when there was more. A word wider than a row
/// has one to itself.
fn wrap_rows(text: &str, width: f32, rows: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut more = false;
    'lines: for line in text.split('\n') {
        let mut row = String::new();
        for word in line.split(' ').filter(|w| !w.is_empty()) {
            let joined = if row.is_empty() { word.to_owned() } else { format!("{row} {word}") };
            if row.is_empty() || measure(&joined) <= width {
                row = joined;
                continue;
            }
            out.push(std::mem::replace(&mut row, word.to_owned()));
            if out.len() == rows {
                more = true;
                break 'lines;
            }
        }
        out.push(row);
        if out.len() == rows {
            more = text.split('\n').count() > rows;
            break;
        }
    }
    if more && let Some(last) = out.last_mut() {
        let mut words: Vec<&str> = last.split(' ').collect();
        while words.len() > 1 && measure(&format!("{}…", words.join(" "))) > width {
            words.pop();
        }
        *last = format!("{}…", words.join(" "));
    }
    out
}

/// A paragraph of the interface's own text across the width there is, in display
/// order when it has right-to-left letters, and from the right in a right-to-left
/// language. (egui's label would lay its words out left to right.)
pub fn note(ui: &mut Ui, text: &str, font: egui::FontId, color: Color32) -> Response {
    if !crate::bidi::has_rtl(text) {
        // Wrapped in a horizontal row too, where egui would let it run past the edge.
        return ui.add(egui::Label::new(egui::RichText::new(text).font(font).color(color)).wrap());
    }
    let w = ui.available_width();
    let g = galley_wrapped_based(ui, text, font, color, w, usize::MAX, ui_base());
    let (rect, resp) = ui.allocate_exact_size(vec2(w, g.size().y), Sense::hover());
    let x = if crate::i18n::rtl() { rect.right() - g.size().x } else { rect.left() };
    ui.painter().galley(pos2(x, rect.top()), g, color);
    resp
}

/// The interface's own short text as a label's or a hint's, in display order (see
/// [`note`]).
pub fn ui_text(text: &str, font: egui::FontId, color: Color32) -> egui::WidgetText {
    if !crate::bidi::has_rtl(text) {
        return egui::RichText::new(text).font(font).color(color).into();
    }
    crate::bidi::job_based(text, font, color, ui_base()).into()
}

/// Whether `g` was cut short with an ellipsis compared to `text` (covering both egui's
/// LTR wrapping and our RTL truncation helpers).
pub fn is_elided(g: &egui::Galley, text: &str) -> bool {
    if g.elided {
        return true;
    }
    let Some(last) = g.text().lines().last() else { return false };
    let orig_last = text.lines().last().unwrap_or(text);
    (last.starts_with('…') && !orig_last.starts_with('…')) || (last.ends_with('…') && !orig_last.ends_with('…'))
}

/// A description's closing credit, as YouTube Music writes one under text that's
/// Wikipedia's: "From Wikipedia (https://…) under Creative Commons … (http://…)". Returns
/// the text above that line, and the line itself in pieces: each run of words with the
/// address that followed it in brackets, if one did. No pieces when there's no such line.
pub fn split_credit(text: &str) -> (&str, Vec<(&str, Option<&str>)>) {
    let text = text.trim_end();
    let start = text.rfind('\n').map_or(0, |i| i + 1);
    let line = &text[start..];
    if !line.contains("wikipedia.org/") {
        return (text, Vec::new());
    }
    let mut parts = Vec::new();
    let mut rest = line;
    while let Some(open) = ["(https://", "(http://"].iter().filter_map(|p| rest.find(p)).min() {
        // An article's address can have brackets of its own ("Prince_(musician)").
        let mut depth = 0usize;
        let close = rest[open..].char_indices().find_map(|(i, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(open + i)
        });
        let Some(close) = close else { break };
        parts.push((rest[..open].trim(), Some(&rest[open + 1..close])));
        rest = &rest[close + 1..];
    }
    if parts.is_empty() {
        return (text, parts);
    }
    if !rest.trim().is_empty() {
        parts.push((rest.trim(), None));
    }
    (text[..start].trim_end(), parts)
}

/// [`split_credit`]'s pieces on a line of their own, small and dim: the ones with an
/// address open it when clicked.
pub fn credit_line(ui: &mut Ui, parts: &[(&str, Option<&str>)]) {
    if parts.is_empty() {
        return;
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        for &(words, url) in parts.iter().filter(|(w, _)| !w.is_empty()) {
            let g = galley(ui, words, theme::regular(12.5), theme::text_dim(), f32::INFINITY);
            let Some(url) = url else {
                ui.label(g);
                continue;
            };
            let (r, resp) = ui.allocate_exact_size(g.size(), Sense::click());
            let resp = named(resp, words).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(url);
            let color = if resp.hovered() { theme::text() } else { theme::text_dim() };
            ui.painter().hline(r.x_range(), r.bottom() - 1.0, egui::Stroke::new(1.0, color.gamma_multiply(if resp.hovered() { 1.0 } else { 0.5 })));
            ui.painter().galley(r.min, g, color);
            if resp.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
    });
}

/// Show `text` in a hover tooltip when `g` was truncated to fit `rect`.
/// Uses `Sense::hover()` so parent rows, cards, and buttons keep their click and hover
/// states, and works on disabled widgets too (such as disabled settings rows).
pub fn tip_if_elided(ui: &Ui, rect: Rect, g: &egui::Galley, text: &str) {
    if is_elided(g, text) {
        tip_full_text(ui, rect, text);
    }
}

/// Paints `g` at `pos`, with `text` in a hover tooltip when `g` was cut short.
pub fn galley_tipped(ui: &Ui, pos: Pos2, g: std::sync::Arc<egui::Galley>, color: Color32, text: &str) {
    ui.painter().galley(pos, g.clone(), color);
    tip_if_elided(ui, Rect::from_min_size(pos, g.size()), &g, text);
}

fn tip_full_text(ui: &Ui, rect: Rect, text: &str) {
    if text.is_empty() || ui.is_sizing_pass() {
        return;
    }
    let id = ui.scope_id().with(("elided-tip", text, rect.left() as i32, rect.top() as i32));
    let resp = ui.interact(rect, id, Sense::hover());
    if resp.enabled() {
        resp.on_hover_text(text);
    } else {
        resp.on_disabled_hover_text(text);
    }
}

/// Paints single-line truncated text and returns its bounds and whether it was elided,
/// without registering a hover widget (for callers that place a clickable widget over it).
pub fn text_at_elided(ui: &Ui, pos: Pos2, text: &str, font: egui::FontId, color: Color32, width: f32) -> (Rect, bool) {
    let g = galley(ui, text, font, color, width);
    let rect = Rect::from_min_size(pos, g.size());
    let elided = is_elided(&g, text);
    ui.painter().galley(pos, g, color);
    (rect, elided)
}

pub fn text_at(ui: &Ui, pos: Pos2, text: &str, font: egui::FontId, color: Color32, width: f32) -> Rect {
    let (rect, elided) = text_at_elided(ui, pos, text, font, color, width);
    if elided && color.a() >= 16 {
        tip_full_text(ui, rect, text);
    }
    rect
}

/// [`title_at`], returning whether the title was elided without registering a hover widget
/// (for callers that place a clickable widget over the returned rect).
pub fn title_at_elided(ui: &Ui, pos: Pos2, title: &str, explicit: bool, font: egui::FontId, color: Color32, width: f32) -> (Rect, bool) {
    if !explicit {
        return text_at_elided(ui, pos, title, font, color, width);
    }
    let px = font.size;
    let (r, elided) = text_at_elided(ui, pos, title, font, color, width - explicit_badge_width(ui, px));
    (r.union(explicit_badge_after(ui, r, px, color)), elided)
}

/// The explicit badge's side in physical pixels, and the gap before it in points, beside a
/// title `font_px` tall.
fn explicit_badge_size(ui: &Ui, font_px: f32) -> (f32, f32) {
    let ppp = ui.ctx().pixels_per_point();
    let side = (font_px * 0.8 * ppp).round().max(9.0);
    (side, (side * 0.4).round() / ppp)
}

/// What the explicit badge takes of a title's width, with its gap.
fn explicit_badge_width(ui: &Ui, font_px: f32) -> f32 {
    let (side, gap) = explicit_badge_size(ui, font_px);
    side / ui.ctx().pixels_per_point() + gap
}

/// Paints the explicit badge after `r`, a title's last line, and returns where it went.
fn explicit_badge_after(ui: &Ui, r: Rect, font_px: f32, color: Color32) -> Rect {
    let ppp = ui.ctx().pixels_per_point();
    let (side, gap) = explicit_badge_size(ui, font_px);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let b = Rect::from_min_size(pos2(snap(r.right() + gap), snap(r.center().y - side / ppp / 2.0)), Vec2::splat(side / ppp));
    // Drawn from a mask made once per size: one texel a screen pixel, so it stays sharp.
    // Only the current scale's masks are kept; a new scale drops the old ones.
    type Masks = (f32, std::collections::HashMap<usize, egui::TextureHandle>);
    let side = side as usize;
    let id = egui::Id::unique("explicit-badge");
    let cached = ui.ctx().data_mut(|d| {
        let (scale, masks) = d.get_temp_mut_or_default::<Masks>(id);
        if *scale != ppp {
            *scale = ppp;
            masks.clear();
        }
        masks.get(&side).cloned()
    });
    let tex = cached.unwrap_or_else(|| {
        let t = ui.ctx().load_texture("explicit-badge", badge_mask(side), egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Masks>(id).1.insert(side, t.clone()));
        t
    });
    ui.painter().image(tex.id(), b, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), color);
    b
}

/// An album's E goes on the subtitle, leaving its title's width alone. Returns the
/// space to leave before the text.
pub fn album_badge_before(ui: &Ui, pos: Pos2, explicit: bool, font: &egui::FontId, color: Color32) -> f32 {
    if !explicit { return 0.0; }
    let (_, gap) = explicit_badge_size(ui, font.size);
    let line = ui.fonts_mut(|f| f.row_height(font));
    let before = Rect::from_center_size(pos2(pos.x - gap, pos.y + line / 2.0), Vec2::ZERO);
    explicit_badge_after(ui, before, font.size, color);
    explicit_badge_width(ui, font.size)
}

/// A title too long for one line of `width`, wrapped onto at most `rows` with each line
/// aligned to `align`. `None` when it fits on one, or there's no room for more:
/// [`title_at`] has it then.
pub fn title_wrapped(ui: &Ui, title: &str, explicit: bool, font: egui::FontId, width: f32, rows: usize, align: egui::Align) -> Option<std::sync::Arc<egui::Galley>> {
    let width = width - if explicit { explicit_badge_width(ui, font.size) } else { 0.0 };
    if rows < 2 || !is_elided(&galley(ui, title, font.clone(), Color32::PLACEHOLDER, width), title) {
        return None;
    }
    let g = galley_wrapped(ui, title, font, Color32::PLACEHOLDER, width, rows);
    if align == egui::Align::Min {
        return Some(g);
    }
    let mut job = (*g.job).clone();
    job.halign = align;
    Some(ui.fonts_mut(|f| f.layout_job(job)))
}

/// Paints [`title_wrapped`]'s lines at `pos` (the edge or the middle they're aligned to),
/// with the explicit badge after the last. Returns the last line's bounds, badge included.
pub fn title_wrapped_at(ui: &Ui, pos: Pos2, g: &std::sync::Arc<egui::Galley>, title: &str, explicit: bool, font_px: f32, color: Color32) -> Rect {
    ui.painter().galley(pos, g.clone(), color);
    if color.a() >= 16 && is_elided(g, title) {
        tip_full_text(ui, g.rect.translate(pos.to_vec2()), title);
    }
    let last = g.rows.last().map_or(Rect::from_min_size(pos, Vec2::ZERO), |r| r.rect().translate(pos.to_vec2()));
    if explicit { last.union(explicit_badge_after(ui, last, font_px, color)) } else { last }
}

/// Points between a scrolling title's end and its next start.
const MARQUEE_GAP: f32 = 40.0;
/// Seconds a title holds still once pointed at, so its start can be read first.
const MARQUEE_PAUSE: f32 = 0.35;
/// Points a second a title scrolls at when the theme doesn't time it.
const MARQUEE_SPEED: f32 = 36.0;

/// When the pointer came onto a title, kept from frame to frame: `was`, unless the title
/// isn't pointed at now (`on` is `None`) or is another song's.
pub fn marquee_since(was: Option<(egui::Id, f64)>, on: Option<egui::Id>, now: f64) -> Option<(egui::Id, f64)> {
    let on = on?;
    Some(was.filter(|w| w.0 == on).unwrap_or((on, now)))
}

/// How far a title `text_w` wide has scrolled `secs` after it was pointed at, in `room`:
/// where in its round it is, and how far it has come in all. A round takes `round_secs`
/// when the theme sets it. `None` when the title fits.
pub fn marquee_shift(secs: f32, round_secs: Option<f32>, text_w: f32, room: f32) -> Option<(f32, f32)> {
    if text_w <= room {
        return None;
    }
    let cycle = text_w + MARQUEE_GAP;
    let speed = round_secs.map_or(MARQUEE_SPEED, |s| cycle / s.max(1.0));
    let gone = (secs - MARQUEE_PAUSE).max(0.0) * speed;
    Some((gone % cycle, gone))
}

/// A title too long for `width`, scrolled `secs` after it was pointed at. It scrolls in
/// the room [`title_at_elided`] gives the title cut short, with the explicit badge held
/// still after it, so what comes after the title doesn't move. Returns those bounds, or
/// `None`, with nothing painted, when the title fits or reads right to left.
#[allow(clippy::too_many_arguments)]
pub fn title_scrolled_at(ui: &Ui, pos: Pos2, title: &str, explicit: bool, font: egui::FontId, color: Color32, width: f32, secs: f32, round_secs: Option<f32>) -> Option<Rect> {
    if crate::bidi::has_rtl(title) {
        return None;
    }
    let px = font.size;
    let room = width - if explicit { explicit_badge_width(ui, px) } else { 0.0 };
    let full = galley(ui, title, font.clone(), color, f32::INFINITY);
    let (shift, gone) = marquee_shift(secs, round_secs, full.size().x, room)?;
    let clip = Rect::from_min_size(pos, galley(ui, title, font, color, room).size());
    let first = ui.painter().add(egui::Shape::Noop);
    let p = ui.painter().with_clip_rect(clip);
    p.galley(pos - vec2(shift, 0.0), full.clone(), color);
    p.galley(pos + vec2(full.size().x + MARQUEE_GAP - shift, 0.0), full, color);
    // The start fades in as it leaves, and stays faded after a round, when it comes back
    // in at that edge; the glyphs are dimmed, so it works over a see-through bar as well.
    let zone = (clip.width() / 4.0).min(24.0);
    EdgeFade { axis: 0, range: [clip.left(), clip.right()], zones: [gone.min(zone), zone], band: 2.0 }.apply(ui.ctx(), ui.layer_id(), first);
    Some(if explicit { clip.union(explicit_badge_after(ui, clip, px, color)) } else { clip })
}

/// A song's title, followed by the "E" YouTube Music marks explicit songs with: a square
/// in the title's own `color` with the E cut out of it, so whatever's behind shows through.
pub fn title_at(ui: &Ui, pos: Pos2, title: &str, explicit: bool, font: egui::FontId, color: Color32, width: f32) -> Rect {
    let (rect, elided) = title_at_elided(ui, pos, title, explicit, font, color, width);
    if elided && color.a() >= 16 {
        tip_full_text(ui, rect, title);
    }
    rect
}

/// A rounded square with an E cut out of it, `side` pixels across, as white coverage
/// (8×8 samples a pixel) for tinting: smooth edges, and the E shows what's behind.
fn badge_mask(side: usize) -> egui::ColorImage {
    let s = side as f32;
    let radius = s * 0.24;
    // The E, in fractions of the side.
    let (x0, x1, y0, y1, t, arm) = (0.34, 0.68, 0.22, 0.78, 0.12, 0.63);
    let in_e = |x: f32, y: f32| {
        (x0..x1).contains(&x)
            && (y0..y1).contains(&y)
            && (x < x0 + t || y < y0 + t || y > y1 - t || ((y - 0.5).abs() < t / 2.0 && x < arm))
    };
    let in_square = |x: f32, y: f32| {
        let dx = (radius - x).max(x - (s - radius)).max(0.0);
        let dy = (radius - y).max(y - (s - radius)).max(0.0);
        dx * dx + dy * dy <= radius * radius
    };
    const N: usize = 8;
    let pixels = (0..side * side)
        .map(|i| {
            let (px, py) = ((i % side) as f32, (i / side) as f32);
            let hits = (0..N * N)
                .filter(|j| {
                    let x = px + ((j % N) as f32 + 0.5) / N as f32;
                    let y = py + ((j / N) as f32 + 0.5) / N as f32;
                    in_square(x, y) && !in_e(x / s, y / s)
                })
                .count();
            Color32::from_white_alpha((hits * 255 / (N * N)) as u8)
        })
        .collect();
    egui::ColorImage { size: [side, side], source_size: vec2(s, s), pixels }
}

/// What a screen reader calls a song: its title, and whether it's explicit.
pub fn song_name(title: &str, explicit: bool) -> std::borrow::Cow<'_, str> {
    if explicit { crate::tr!("player-song-explicit", title = title).into() } else { title.into() }
}

/// What a screen reader calls a card: its title, and an album's explicit badge.
pub fn card_name(c: &Card) -> std::borrow::Cow<'_, str> {
    if c.album_explicit { crate::tr!("ui-album-explicit", title = c.title.as_str()).into() } else { c.title.as_str().into() }
}

/// Single-line text whose artist names are links: underlined on hover, and a click
/// opens the artist's page. Names without a channel id stay plain text.
#[allow(clippy::too_many_arguments)]
pub fn linked_text(
    ui: &Ui,
    pos: Pos2,
    text: &str,
    links: &[Link],
    font: egui::FontId,
    color: Color32,
    width: f32,
    acts: &mut Vec<Action>,
) -> Rect {
    artist_text(ui, pos, text, links, None, font, color, width, acts)
}

#[allow(clippy::too_many_arguments)]
fn artist_text(
    ui: &Ui,
    pos: Pos2,
    text: &str,
    links: &[Link],
    video_id: Option<&str>,
    font: egui::FontId,
    color: Color32,
    width: f32,
    acts: &mut Vec<Action>,
) -> Rect {
    let g = galley(ui, text, font, color, width);
    let rect = Rect::from_min_size(pos, g.size());
    // Names are found in reading order, then followed to where they're shown: right-to-left
    // text is reordered, its names with it. A right-to-left row too long for its space
    // shows its start and "…" (see `rtl_fit`), as long as the whole.
    let shown = g.job.text.clone();
    let kept = match text.get(..shown.len().saturating_sub('…'.len_utf8())) {
        Some(start) if crate::bidi::visual(text) != shown => start.len(),
        _ => text.len(),
    };
    let spans = credit_spans(text, kept, crate::bidi::rtl_base(text), links);
    for (i, (l, span)) in links.iter().zip(spans).enumerate() {
        let Some(std::ops::Range { start, end }) = span else { continue };
        // An unlinked credit is looked up by name, which can't tell it from a namesake in the row.
        let video_id = video_id.filter(|_| l.id.is_some() || !has_namesake(links, i));
        if l.id.is_none() && video_id.is_none() {
            continue;
        }
        let c0 = shown[..start].chars().count();
        let c1 = shown[..end].chars().count();
        let x0 = g.pos_from_cursor(egui::text::CCursor::new(c0)).min.x;
        let x1 = g.pos_from_cursor(egui::text::CCursor::new(c1)).min.x;
        if x1 - x0 < 2.0 {
            continue; // truncated away
        }
        let r = Rect::from_min_max(pos2(pos.x + x0, rect.top()), pos2(pos.x + x1, rect.bottom()));
        let resp = ui.interact(r, ui.scope_id().with(("artist-link", text, i, pos.x as i32, pos.y as i32)), Sense::click());
        let resp = named(resp, &l.name).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter().hline(r.x_range(), r.bottom() - 1.0, egui::Stroke::new(1.0, color));
        }
        if resp.clicked() {
            if let Some(id) = &l.id {
                acts.push(Action::Open(Target::Artist(id.clone())));
            } else if let Some(video_id) = video_id {
                let link = crate::link::Link::SongArtist { video_id: video_id.to_owned(), name: l.name.clone(), ask: 0 };
                acts.push(Action::OpenLink(link, false));
            }
        }
    }
    ui.painter().galley(pos, g.clone(), color);
    if color.a() >= 16 {
        tip_if_elided(ui, rect, &g, text);
    }
    rect
}

/// Where each credit's name sits in `text` as displayed (read right to left if
/// `rtl_base`), in byte offsets. Only the first `kept` bytes of `text` show, then "…"
/// when that's not all of it. The names are found in reading order in the whole text,
/// each after the one before (a shorter name can also occur inside a preceding one), and
/// then followed through the reordering, so namesakes each keep their own place. A name
/// that doesn't show in full gets none: what's left of it may be just a namesake's
/// spelling (Bob of "Bobby").
fn credit_spans(text: &str, kept: usize, rtl_base: bool, links: &[Link]) -> Vec<Option<std::ops::Range<usize>>> {
    let shown = if kept < text.len() { std::borrow::Cow::Owned(format!("{}…", &text[..kept])) } else { std::borrow::Cow::Borrowed(text) };
    let mut search_from = 0;
    links
        .iter()
        .map(|l| {
            if l.name.is_empty() {
                return None;
            }
            let start = search_from + text[search_from..].find(l.name.as_str())?;
            search_from = start + l.name.len();
            (search_from <= kept).then(|| crate::bidi::visual_range(&shown, rtl_base, start..search_from))
        })
        .collect()
}

/// Whether another credit in the row has the same name as credit `i`: a name lookup
/// for it could answer with the other one's profile.
fn has_namesake(links: &[Link], i: usize) -> bool {
    let key = |l: &Link| l.name.trim().to_lowercase();
    let name = key(&links[i]);
    links.iter().enumerate().any(|(j, l)| j != i && key(l) == name)
}

pub fn icon_at(ui: &Ui, center: Pos2, glyph: char, size: f32, color: Color32) {
    // A theme's own icon for it. Most have none.
    if !crate::preset::active().app.icons.is_empty() && super::vector::name_of(glyph).is_some_and(|name| super::vector::paint_hovered(ui, name, center, size * 1.1, color)) {
        return;
    }
    let glyph = if glyph == theme::icon::PLAYLIST { theme::icon::LIST_MUSIC } else { glyph };
    if glyph == theme::icon::CHART {
        super::vector::lucide(ui, super::vector::CHART, center, size, color);
        return;
    }
    if glyph == theme::icon::BAN {
        super::vector::lucide(ui, super::vector::BAN, center, size, color);
        return;
    }
    if glyph == theme::icon::EYE {
        super::vector::lucide(ui, super::vector::EYE, center, size, color);
        return;
    }
    if glyph == theme::icon::EYE_OFF {
        super::vector::lucide(ui, super::vector::EYE_OFF, center, size, color);
        return;
    }
    if glyph == theme::icon::MIC_VOCAL_OFF {
        super::vector::lucide(ui, super::vector::MIC_VOCAL_OFF, center, size, color);
        return;
    }
    // The same sharp heart a liked song shows, not the font's: menus show both (#505).
    if glyph == theme::icon::HEART {
        heart(ui, center, size, 0.0, color, color);
        return;
    }
    // Centred on the drawn shape: egui places these glyphs flush left in their box
    // (dropping the font's side bearing) and a little high, so box-centring is off.
    let g = ui.painter().layout_no_wrap(glyph.to_string(), theme::icon_font(size), color);
    let ink = g.mesh_bounds;
    let pos = if ink.is_positive() { center - ink.center().to_vec2() } else { center - g.size() / 2.0 };
    // Play is a triangle: centred on its box, its weight sits left. Centre its centroid.
    let pos = if glyph == theme::icon::PLAY { pos + vec2(0.083 * size, 0.0) } else { pos };
    ui.painter().galley(pos, g, color);
}

/// Heart drawn from its parametric curve: an outline, filled by `fill` (0..1). The
/// icon font only has the outline, and a liked song needs to read at a glance.
pub fn heart(ui: &Ui, center: Pos2, size: f32, fill: f32, outline: Color32, fill_color: Color32) {
    heart_as(ui, center, size, fill, outline, fill_color, fill > 0.0);
}

/// [`heart`], with whether it's a like that's been given: an empty one in a song row fills too,
/// under the pointer.
fn heart_as(ui: &Ui, center: Pos2, size: f32, fill: f32, outline: Color32, fill_color: Color32, liked: bool) {
    let inside = (fill > 0.0).then(|| fill_color.gamma_multiply(fill.min(1.0)));
    if super::vector::paint_rating(ui, "like", center, size * 1.2, outline, inside, liked) {
        return;
    }
    if fill > 0.0 {
        super::vector::heart(ui, center, size, true, theme::with_alpha(fill_color, fill * fill_color.a() as f32 / 255.0));
    }
    super::vector::heart(ui, center, size, false, outline);
}

/// What shows something's on its way: a spinner, or in some themes a shape morphing.
pub fn loader(ui: &mut Ui) {
    if !crate::preset::active().app.morph_loader {
        ui.spinner();
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(ui.spacing().interact_size.y), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center();
    let r = rect.width() * 0.46;
    // Lobes coming and going as it turns: 3, 5, 8, ...
    const SHAPES: [f32; 4] = [3.0, 5.0, 8.0, 12.0];
    let phase = t * 0.8;
    let (a, b) = (SHAPES[phase as usize % 4], SHAPES[(phase as usize + 1) % 4]);
    let k = theme::ease_in_out(phase.fract());
    let color = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let pts: Vec<Pos2> = (0..64).map(|i| {
        let ang = i as f32 / 64.0 * std::f32::consts::TAU;
        let wave = |n: f32| (ang * n + t).cos() * 0.14;
        let rr = r * (0.82 + wave(a) * (1.0 - k) + wave(b) * k);
        c + vec2((ang + t * 0.5).cos(), (ang + t * 0.5).sin()) * rr
    }).collect();
    ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// The theme's ring on what has keyboard focus.
pub fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, radius: f32) {
    let Some(f) = crate::preset::active().app.controls.focus.as_ref() else { return };
    if !resp.has_focus() {
        return;
    }
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let c = crate::preset::paint(&f.color, accent);
    let outer = rect.expand(f.px + f.inner_px);
    ui.painter().rect_stroke(outer, radius + f.px + f.inner_px, egui::Stroke::new(f.px, c), egui::StrokeKind::Inside);
    if f.inner_px > 0.0 {
        ui.painter().rect_stroke(rect.expand(f.inner_px), radius + f.inner_px, egui::Stroke::new(f.inner_px, Color32::BLACK), egui::StrokeKind::Inside);
    }
}

/// A rounded rect in the theme's corners: a squircle where it has them.
pub fn fill_rounded(ui: &Ui, rect: Rect, radius: f32, fill: Color32) {
    if crate::preset::active().app.squircle && radius >= 4.0 {
        ui.painter().add(egui::Shape::convex_polygon(squircle(rect, radius), fill, egui::Stroke::NONE));
    } else {
        ui.painter().rect_filled(rect, radius, fill);
    }
}

/// The outline of `rect` with `corner-shape: superellipse(2)` corners of `r`.
pub fn squircle(rect: Rect, r: f32) -> Vec<Pos2> {
    const STEPS: usize = 10;
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let mut pts = Vec::with_capacity((STEPS + 1) * 4);
    let corners = [(rect.right() - r, rect.top() + r, 1.0, -1.0, false), (rect.right() - r, rect.bottom() - r, 1.0, 1.0, true), (rect.left() + r, rect.bottom() - r, -1.0, 1.0, false), (rect.left() + r, rect.top() + r, -1.0, -1.0, true)];
    for (cx, cy, sx, sy, flip) in corners {
        for i in 0..=STEPS {
            let a = i as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            let a = if flip { std::f32::consts::FRAC_PI_2 - a } else { a };
            // |x|^4 + |y|^4 = 1: going around, x from 0 to 1 at the top right.
            // `cos` of a quarter turn comes out a hair below zero, and its root isn't a number.
            let (x, y) = (a.sin().max(0.0).sqrt(), a.cos().max(0.0).sqrt());
            pts.push(pos2(cx + sx * x * r, cy + sy * y * r));
        }
    }
    pts
}

/// Circular icon button with an animated hover halo.
pub fn icon_button(ui: &mut Ui, glyph: char, size: f32, name: &str, active: bool) -> Response {
    icon_button_turning(ui, glyph, size, name, active, None)
}

/// `icon_button` that grows and turns on hover: `[scale, degrees]`.
pub fn icon_button_turning(ui: &mut Ui, glyph: char, size: f32, name: &str, active: bool, hover: Option<[f32; 2]>) -> Response {
    let d = size + 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(d), Sense::click());
    let resp = named(resp, name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let c = &crate::preset::active().app.controls;
    let turned = hover.map_or(0.0, |_| theme::anim_bool(ui.ctx(), resp.id.with("turn"), resp.hovered(), 0.3));
    let [grow, degrees] = hover.map_or([1.0, 0.0], |[s, a]| [1.0 + (s - 1.0) * turned, a * turned]);
    if h > 0.0 {
        ui.painter().circle_filled(rect.center(), d / 2.0 * grow, theme::glass(0.10 * h));
        if c.ghost_outline.max(c.hover_border) > 0.0 {
            ui.painter().circle_stroke(rect.center(), d / 2.0 * grow, egui::Stroke::new(1.0, theme::glass(c.ghost_outline.max(c.hover_border) * h)));
        }
    }
    if c.press_fill > 0.0 && resp.is_pointer_button_down_on() {
        ui.painter().circle_filled(rect.center(), d / 2.0, theme::glass(c.press_fill));
    }
    focus_ring(ui, &resp, rect, d / 2.0);
    let color = if active { theme::text() } else { theme::lerp_color(theme::with_alpha(theme::text_dim(), c.idle_alpha.clamp(0.5, 1.0)), theme::text(), h) };
    let press = if resp.is_pointer_button_down_on() { c.press_scale } else { 1.0 + (c.hover_scale - 1.0) * h };
    if degrees != 0.0 {
        icon_turned(ui, rect.center(), glyph, size * press * grow, color, degrees);
    } else {
        icon_at(ui, rect.center(), glyph, size * press * grow, color);
    }
    resp
}

/// A font icon turned about its middle.
pub fn icon_turned(ui: &Ui, center: Pos2, glyph: char, size: f32, color: Color32, degrees: f32) {
    if super::vector::name_of(glyph).is_some_and(|name| super::vector::paint_hovered(ui, name, center, size * 1.1, color)) {
        return;
    }
    let g = ui.painter().layout_no_wrap(glyph.to_string(), theme::icon_font(size), color);
    let ink = if g.mesh_bounds.is_positive() { g.mesh_bounds.center().to_vec2() } else { g.size() / 2.0 };
    let angle = degrees.to_radians();
    // Text turns about the corner it's placed by.
    let pos = center - egui::emath::Rot2::from_angle(angle) * ink;
    ui.painter().add(egui::epaint::TextShape::new(pos, g, color).with_angle(angle));
}

/// Dark or light text, whichever reads on `bg`.
pub fn contrast(bg: Color32) -> Color32 {
    let l = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if l > 150.0 { Color32::from_gray(20) } else { Color32::WHITE }
}

/// Rounded pill button. `primary` = white with dark text (YouTube Music's Play button).
pub fn pill(ui: &mut Ui, label: &str, glyph: Option<char>, primary: bool) -> Response {
    pill_button(ui, label, glyph, None, primary, true, None, 0.0).0
}

/// A [`pill`] at least `width` wide, its label in the middle.
pub fn pill_at_least(ui: &mut Ui, label: &str, glyph: Option<char>, primary: bool, width: f32) -> Response {
    pill_button(ui, label, glyph, None, primary, true, None, width).0
}

/// A 38×38 round icon button matching [`pill`], with a hover tooltip.
pub fn icon_pill(ui: &mut Ui, label: &str, glyph: char, primary: bool) -> Response {
    pill_button(ui, label, Some(glyph), None, primary, false, None, 0.0).0.on_hover_text(label).on_disabled_hover_text(label)
}

/// A 38×38 round icon button matching [`pill`] with a custom-painted vector icon and hover tooltip.
pub fn custom_icon_pill(ui: &mut Ui, label: &str, primary: bool, draw: impl Fn(&Ui, Pos2, Color32)) -> Response {
    pill_button(ui, label, None, Some(&draw), primary, false, None, 0.0).0.on_hover_text(label).on_disabled_hover_text(label)
}

/// A labeled [`pill`] with a custom-painted vector icon on the left.
pub fn custom_pill(ui: &mut Ui, label: &str, primary: bool, draw: impl Fn(&Ui, Pos2, Color32)) -> Response {
    pill_button(ui, label, None, Some(&draw), primary, true, None, 0.0).0
}

/// How wide `pill` draws this label, for centering a row of them.
pub fn pill_width(ui: &Ui, label: &str, glyph: Option<char>) -> f32 {
    let text = galley(ui, label, theme::semibold(14.0), Color32::PLACEHOLDER, f32::INFINITY);
    text.size().x + if glyph.is_some() { 24.0 } else { 0.0 } + 36.0
}

pub(super) fn unlike_pill(ui: &mut Ui, label: &str, wide: bool, target: egui::Id) -> bool {
    pill_button(ui, label, Some(icon::HEART), None, false, wide, Some(target), 0.0).1
}

type PillIconPainter<'a> = &'a dyn Fn(&Ui, Pos2, Color32);

#[allow(clippy::too_many_arguments)]
fn pill_button(ui: &mut Ui, label: &str, glyph: Option<char>, custom_icon: Option<PillIconPainter<'_>>, primary: bool, labelled: bool, unlike: Option<egui::Id>, least: f32) -> (Response, bool) {
    // Laid out once; the colour is given when it's painted.
    let text = galley(ui, label, theme::semibold(14.0), Color32::PLACEHOLDER, f32::INFINITY);
    let has_icon = glyph.is_some() || custom_icon.is_some();
    let icon_w = if has_icon { 24.0 } else { 0.0 };
    let content = if labelled { text.size().x + icon_w + 36.0 } else { 38.0 };
    let width = content.max(least);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 38.0), Sense::click());
    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let gesture = unlike.map(|target| super::ratings::like_gesture(ui, &resp, target, true, None));
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let c = &crate::preset::active().app.controls;
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let (fill, fg) = if primary && c.accent_primary {
        (theme::lerp_color(accent, Color32::WHITE, 0.12 * h), theme::on_fill(accent))
    } else if primary {
        if theme::light() { (theme::lerp_color(theme::text(), Color32::BLACK, h), Color32::WHITE) } else { (theme::lerp_color(Color32::from_gray(240), Color32::WHITE, h), Color32::from_gray(12)) }
    } else {
        (theme::glass(c.button_fill + c.button_hover * h), theme::text())
    };
    let r = rect.shrink(if resp.is_pointer_button_down_on() { (1.0 - c.press_scale) * 10.0 } else { 0.0 });
    if let Some([y, blur, a]) = c.shadow {
        soft_shadow(ui, r.translate(vec2(0.0, y)), 19.0, blur, a);
    }
    ui.painter().rect_filled(r, 19.0, fill);
    if c.press_fill > 0.0 && !primary && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(r, 19.0, theme::glass(c.press_fill));
    }
    let edge = c.ghost_outline + c.hover_border * h;
    if edge > 0.0 && !primary {
        ui.painter().rect_stroke(r, 19.0, egui::Stroke::new(1.0, theme::glass(edge)), egui::StrokeKind::Inside);
    }
    focus_ring(ui, &resp, r, 19.0);
    let mut x = r.left() + 18.0 + (width - content) / 2.0;
    if let Some(gesture) = &gesture {
        let center = if labelled { pos2(x + 8.0, r.center().y) } else { r.center() };
        super::ratings::unlike_heart(ui, center, 17.0, 1.0, fg, fg, gesture.progress);
        if gesture.hint {
            super::ratings::unlike_hint(ui, &resp);
        }
        x += icon_w;
    } else if let Some(draw) = custom_icon {
        draw(ui, if labelled { pos2(x + 8.0, r.center().y) } else { r.center() }, fg);
        x += icon_w;
    } else if let Some(g) = glyph {
        let at = if labelled { pos2(x + 8.0, r.center().y) } else { r.center() };
        if !super::vector::paint_living(ui, resp.id, resp.hovered(), g, at, 17.0 * 1.1, fg) {
            icon_at(ui, at, g, 17.0, fg);
        }
        x += icon_w;
    }
    if labelled {
        ui.painter().galley(pos2(x, r.center().y - text.size().y / 2.0), text, fg);
    }
    let activated = gesture.map_or_else(|| resp.clicked(), |gesture| gesture.activate);
    (resp, activated)
}

/// A round button the height of a [`pill`], for a menu of what doesn't need a button of its own.
pub fn more_pill(ui: &mut Ui, name: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
    let resp = named(resp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || open, 0.15);
    ui.painter().circle_filled(rect.center(), 19.0, theme::glass(0.10 + 0.08 * h));
    icon_at(ui, rect.center(), icon::ELLIPSIS_VERTICAL, 18.0, theme::text());
    resp
}

/// Selectable chip (home moods, library tabs).
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    chip_at_least(ui, label, selected, 0.0)
}

/// How wide a chip is with this label, picked or not.
pub fn chip_width(ui: &Ui, label: &str) -> f32 {
    let chips = &crate::preset::active().app.chip_look;
    let wide = |weight| ui.painter().layout_no_wrap(label.to_owned(), theme::weighted(weight, 13.5), Color32::PLACEHOLDER).size().x;
    wide(chips.weight).max(chips.selected_weight.map_or(0.0, wide)) + CHIP_PAD
}

/// Beside a chip's label, both sides together.
const CHIP_PAD: f32 = 28.0;

/// How round a chip's corners are.
pub fn chip_radius() -> f32 {
    let look = crate::preset::active();
    // In a segmented row the inner corners are small, the row's ends round by the gap's side.
    match look.app.chip_look.segmented {
        Some([_, inner, _]) => inner,
        None => look.app.chip_radius.unwrap_or((look.chrome.radius * 0.55).clamp(4.0, 17.0)),
    }
}

/// A chip at least `width` wide, its label in the middle: a row of them sharing a width.
pub fn chip_at_least(ui: &mut Ui, label: &str, selected: bool, width: f32) -> Response {
    let chips = &crate::preset::active().app.chip_look;
    let weight = if selected { chips.selected_weight.unwrap_or(chips.weight) } else { chips.weight };
    let text = ui.painter().layout_no_wrap(label.to_owned(), theme::weighted(weight, 13.5), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2((text.size().x + CHIP_PAD).max(width), chips.height), Sense::click());
    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.2);
    use crate::preset::ChipStyle;
    let look = crate::preset::active();
    let style = look.app.chip;
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let (on_fill, on_fg) = match style {
        ChipStyle::Accent => (accent, theme::on_fill(accent)),
        // On a light page the fill is darker than the page the accent was made to read on, and
        // the cover's tint darkens it further: 7 leaves about 5 there.
        ChipStyle::Tonal if theme::light() => {
            let fill = theme::glass(0.2);
            (fill, theme::deepen(accent, theme::over(fill, theme::bg()), 7.0))
        }
        ChipStyle::Tonal => (theme::glass(0.2), accent),
        ChipStyle::Ghost => (theme::glass(0.2), theme::text()),
        _ => (theme::text(), theme::on_text()),
    };
    // A theme's own selected colours are for dark pages, and go as a pair.
    let on_fill = if chips.selected_fill.is_empty() || theme::light() { on_fill } else { theme::with_alpha(crate::preset::paint(&chips.selected_fill, accent), chips.selected_alpha) };
    let on_fg = if chips.selected_text.is_empty() || theme::light() { on_fg } else { crate::preset::paint(&chips.selected_text, accent) };
    let (rest, more) = match style {
        ChipStyle::Outline => (0.0, 0.04),
        ChipStyle::Ghost => (0.1, 0.05),
        _ => (0.09, 0.06),
    };
    let off_fill = theme::glass(chips.fill.unwrap_or(rest) + chips.hover.unwrap_or(more) * h);
    let fill = theme::lerp_color(off_fill, on_fill, s);
    let press = crate::preset::active().app.controls.press_chips;
    let rect = if press < 1.0 && resp.is_pointer_button_down_on() { Rect::from_center_size(rect.center(), rect.size() * press) } else { rect };
    let rect = rect.translate(vec2(0.0, -chips.hover_lift * h));
    let radius = chip_radius();
    ui.painter().rect_filled(rect, radius, fill);
    if chips.border > 0.0 {
        ui.painter().rect_stroke(rect, radius, egui::Stroke::new(1.0, theme::glass(chips.border)), egui::StrokeKind::Inside);
    }
    focus_ring(ui, &resp, rect, radius);
    match style {
        ChipStyle::Outline => {
            ui.painter().rect_stroke(rect, radius, egui::Stroke::new(1.0, theme::glass(0.3 * (1.0 - s))), egui::StrokeKind::Inside);
        }
        ChipStyle::Ghost => {
            ui.painter().rect_stroke(rect, radius, egui::Stroke::new(1.0, theme::glass(0.2)), egui::StrokeKind::Inside);
        }
        _ => {}
    }
    let off_fg = if chips.text_color.is_empty() || theme::light() { theme::text() } else { crate::preset::paint(&chips.text_color, accent) };
    let fg = theme::lerp_color(off_fg, on_fg, s);
    ui.painter().galley(rect.center() - text.size() / 2.0, text, fg);
    resp
}

/// A selectable chip in the app's own look, whatever the theme. Now playing's tabs, always
/// drawn dark.
pub fn default_chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let look = crate::preset::get(crate::preset::DEFAULT_ID);
    let text = ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(13.5), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(text.size().x + 28.0, 34.0), Sense::click());
    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.2);
    let radius = (look.chrome.radius * 0.55).clamp(4.0, 17.0);
    let off_fill = Color32::from_white_alpha(((0.09 + 0.06 * h) * 255.0) as u8);
    ui.painter().rect_filled(rect, radius, theme::lerp_color(off_fill, theme::TEXT, s));
    focus_ring(ui, &resp, rect, radius);
    let fg = theme::lerp_color(theme::TEXT, Color32::from_gray(15), s);
    ui.painter().galley(rect.center() - text.size() / 2.0, text, fg);
    resp
}

/// The size to fetch an image at for `px` pixels: rounded up to a few fixed steps, so
/// resizing the window doesn't fetch a new size every frame and small covers (rows,
/// sidebar, player bar) share one download.
pub(super) fn fetch_px(px: u32) -> u32 {
    const STEPS: [u32; 9] = [60, 120, 180, 240, 360, 544, 720, 960, 1200];
    STEPS.into_iter().find(|&s| s >= px).unwrap_or(1200)
}

/// The cover URL to paint at `px`: that size once it has loaded, else the size shown
/// last for the same cover. A cover that changes size (going full screen, resizing the
/// window) keeps showing instead of blanking until the new size arrives, or for good
/// if that download fails.
fn steady_url(ctx: &egui::Context, base: &str, px: u32) -> String {
    steady_url_for(ctx, base, px, false)
}

fn steady_url_for(ctx: &egui::Context, base: &str, px: u32, wide: bool) -> String {
    let want = crate::model::sized_for(base, px, wide);
    let id = egui::Id::unique(("cover-shown", base, wide));
    let ready = matches!(egui::Image::new(want.as_str()).load_for_size(ctx, Vec2::splat(px as f32)), Ok(egui::load::TexturePoll::Ready { .. }));
    if ready {
        ctx.data_mut(|d| d.insert_temp(id, px));
        return want;
    }
    match ctx.data(|d| d.get_temp::<u32>(id)) {
        Some(shown) if shown != px => crate::model::sized_for(base, shown, wide),
        _ => want,
    }
}

/// The note on a cover's empty panel when there is no cover to draw.
pub fn cover_note(ui: &Ui, rect: Rect) {
    icon_at(ui, rect.center(), icon::MUSIC, rect.width().min(rect.height()) * 0.3, theme::text_faint());
}

/// Paint a cover image (square-cropped, CDN-resized) with a placeholder underneath.
pub fn paint_cover(ui: &Ui, rect: Rect, thumbs: &[Thumb], radius: f32, zoom: f32) {
    cover_shown(ui, rect, thumbs, radius, zoom);
}

/// The album cover tilted toward `tilt`, with `radius` corners. The flat cover is cut into
/// rings, so the perspective doesn't kink the picture across a few long triangles, and its
/// edge fades out over about a pixel, so the tilted outline stays smooth.
pub fn paint_preview_cover(ui: &Ui, rect: Rect, thumbs: &[Thumb], side: f32, radius: f32, tilt: Vec2) {
    use std::f32::consts::FRAC_PI_2;
    let ppp = ui.ctx().pixels_per_point();
    let px = fetch_px((side * ppp) as u32);
    let Some(thumb) = pick_thumb(thumbs, px.min(544)) else {
        paint_cover_px(ui, rect, thumbs, radius, 1.0, px);
        return;
    };
    let url = steady_url(ui.ctx(), &thumb.url, px);
    let Ok(egui::load::TexturePoll::Ready { texture }) = egui::Image::new(url.as_str()).load_for_size(ui.ctx(), rect.size()) else {
        paint_cover_px(ui, rect, thumbs, radius, 1.0, px);
        return;
    };
    let uv = thumb.square_uv();
    let half = rect.width() * 0.5;
    let (sin_x, cos_x) = tilt.y.sin_cos();
    let (sin_y, cos_y) = tilt.x.sin_cos();
    // From the flat cover (centered on zero, `half` to a side) to the screen.
    let project = |p: Vec2| {
        let (x, y) = (p.x / half, p.y / half);
        let depth = x * sin_y + y * sin_x * cos_y;
        rect.center() + vec2(x * cos_y - y * sin_x * sin_y, y * cos_x) * (half / (1.0 - depth * 0.36))
    };
    // Kept inside the picture: past it, a letterboxed thumbnail has its bars.
    let tex = |p: Vec2| {
        let t = (p / (2.0 * half) + Vec2::splat(0.5)).clamp(Vec2::ZERO, Vec2::splat(1.0));
        pos2(egui::lerp(uv.x_range(), t.x), egui::lerp(uv.y_range(), t.y))
    };

    // The outline, as points with their outward normals: each corner's arc, then the
    // straight side to the next corner in a few steps.
    let radius = radius.clamp(1.0, half);
    let arc = ((radius * ppp).sqrt() * 2.0).clamp(4.0, 24.0) as usize;
    const SIDE_STEPS: usize = 8;
    let corners = [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0)];
    let mut outline: Vec<(Vec2, Vec2)> = Vec::new();
    for (i, corner) in corners.iter().enumerate() {
        let center = *corner * (half - radius);
        let start = i as f32 * FRAC_PI_2;
        for step in 0..=arc {
            let normal = Vec2::angled(start + FRAC_PI_2 * step as f32 / arc as f32);
            outline.push((center + normal * radius, normal));
        }
        let normal = Vec2::angled(start + FRAC_PI_2);
        let (from, to) = (center + normal * radius, corners[(i + 1) % 4] * (half - radius) + normal * radius);
        for step in 1..SIDE_STEPS {
            outline.push((from + (to - from) * (step as f32 / SIDE_STEPS as f32), normal));
        }
    }

    // Ring 0 is the faded edge just outside the outline, ring 1 the opaque edge just inside,
    // and the rest smaller copies of it down to the middle. Premultiplied, so the fade has no
    // dark fringe.
    const RINGS: u32 = 8;
    let feather = 1.25 / ppp;
    let mut mesh = egui::Mesh::with_texture(texture.id);
    let mut vertex = |p: Vec2, color| mesh.vertices.push(egui::epaint::Vertex { pos: project(p), uv: tex(p), color });
    for &(p, normal) in &outline {
        vertex(p + normal * feather * 0.5, Color32::TRANSPARENT);
    }
    for ring in 0..RINGS {
        let scale = 1.0 - ring as f32 / RINGS as f32;
        for &(p, normal) in &outline {
            vertex((p - normal * feather * 0.5) * scale, Color32::WHITE);
        }
    }
    vertex(Vec2::ZERO, Color32::WHITE);
    let n = outline.len() as u32;
    let middle = n * (RINGS + 1);
    for ring in 0..=RINGS {
        for k in 0..n {
            let (a, b) = (ring * n + k, ring * n + (k + 1) % n);
            if ring < RINGS {
                mesh.indices.extend([a, b, a + n, a + n, b, b + n]);
            } else {
                mesh.indices.extend([a, b, middle]);
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// [`paint_cover`], false when there's none to show: no thumbnail, or it couldn't be had.
fn cover_shown(ui: &Ui, rect: Rect, thumbs: &[Thumb], radius: f32, zoom: f32) -> bool {
    let px = (rect.width() * ui.ctx().pixels_per_point()) as u32;
    cover_px_shown(ui, rect, thumbs, radius, zoom, px, false)
}

/// [`paint_cover`] fetching the image at `px` rather than the drawn size. A cover that
/// animates in size must ask for one fixed size: every new size is a new download,
/// blank until it arrives.
pub fn paint_cover_px(ui: &Ui, rect: Rect, thumbs: &[Thumb], radius: f32, zoom: f32, px: u32) {
    cover_px_shown(ui, rect, thumbs, radius, zoom, px, false);
}

/// [`paint_cover`] for a song: a downloaded one whose cover can't be fetched, as offline,
/// shows the one in its file.
pub fn paint_song_cover(ui: &Ui, rect: Rect, t: &Track, radius: f32) {
    let px = (rect.width() * ui.ctx().pixels_per_point()) as u32;
    paint_song_cover_px(ui, rect, t, radius, px);
}

/// [`paint_song_cover`] fetching the image at `px` (see [`paint_cover_px`]).
pub fn paint_song_cover_px(ui: &Ui, rect: Rect, t: &Track, radius: f32, px: u32) {
    paint_song_cover_zoomed(ui, rect, t, radius, 1.0, px);
}

/// [`paint_song_cover_px`] showing the middle of the cover, `zoom` times its size.
fn paint_song_cover_zoomed(ui: &Ui, rect: Rect, t: &Track, radius: f32, zoom: f32, px: u32) {
    song_cover_shown(ui, rect, t, radius, zoom, px);
}

/// [`paint_song_cover_px`], saying whether the picture itself showed (not yet while it loads).
pub fn paint_song_cover_shown(ui: &Ui, rect: Rect, t: &Track, radius: f32, px: u32) -> bool {
    song_cover_shown(ui, rect, t, radius, 1.0, px)
}

fn song_cover_shown(ui: &Ui, rect: Rect, t: &Track, radius: f32, zoom: f32, px: u32) -> bool {
    if !ui.is_rect_visible(rect) {
        return true;
    }
    match file_cover(ui, t, px) {
        Some((texture, uv)) => {
            paint_texture(ui, texture, rect, radius, Rect::from_center_size(uv.center(), uv.size() / zoom.max(1.0)), Color32::WHITE);
            true
        }
        None => cover_px_shown(ui, rect, &t.thumbs, radius, zoom, px, false),
    }
}

/// How a cover's own picture is doing, at the size it's drawn.
#[derive(Clone, Copy)]
enum CoverLoad {
    Ready,
    Pending,
    Failed,
}

/// Whether a cover drawn from `url`, now at `load`, can't be had; `failed` is the sizes of
/// that cover that failed to load and haven't since, kept up here (true when it changed).
/// A size still loading counts when any size has failed, so the cover doesn't blank while
/// a failed download is tried again or when it's first drawn at another size; none has
/// when everything loads, so a first load is never replaced. A failed size that loads
/// after all means they can be fetched again and clears the lot; one that never failed
/// (kept from before) clears nothing, so two sizes on screen can't undo each other.
fn cover_failed(failed: &mut Vec<egui::Id>, url: egui::Id, load: CoverLoad) -> (bool, bool) {
    match load {
        CoverLoad::Ready if failed.contains(&url) => {
            failed.clear();
            (false, true)
        }
        CoverLoad::Ready => (false, false),
        CoverLoad::Pending => (!failed.is_empty(), false),
        CoverLoad::Failed if failed.contains(&url) => (true, false),
        CoverLoad::Failed => {
            failed.push(url);
            (true, true)
        }
    }
}

/// The cover in a downloaded song's file and the square of it to show, when the song's
/// own cover at `px` can't be had (see [`cover_failed`]). `None` for a song that isn't
/// downloaded, and until the file's cover is read.
fn file_cover(ui: &Ui, t: &Track, px: u32) -> Option<(egui::load::SizedTexture, Rect)> {
    let px = fetch_px(px);
    let url = pick_thumb(&t.thumbs, px.min(544)).map(|thumb| steady_url(ui.ctx(), &thumb.url, px));
    file_cover_for(ui, t, url.as_deref(), px)
}

/// [`file_cover`] where the song's own cover is drawn from `url`, `px` across: for the
/// covers that pick theirs another way. `None` for a song that has none to fetch.
pub fn file_cover_for(ui: &Ui, t: &Track, url: Option<&str>, px: u32) -> Option<(egui::load::SizedTexture, Rect)> {
    file_cover_from(ui, &t.id, url, px, || crate::downloads::is_listed(t).then(|| t.id.clone()))
}

/// [`paint_cover`] for the album or playlist `id`: when its own cover can't be had, as
/// offline, one of its downloaded songs shows the cover in its file.
pub fn paint_list_cover(ui: &Ui, rect: Rect, thumbs: &[Thumb], id: &str, radius: f32, zoom: f32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let px = fetch_px((rect.width() * ui.ctx().pixels_per_point()) as u32);
    let url = pick_thumb(thumbs, px.min(544)).map(|t| steady_url(ui.ctx(), &t.url, px));
    match file_cover_from(ui, id, url.as_deref(), px, || crate::downloads::song_of_list(id)) {
        Some((texture, uv)) => paint_texture(ui, texture, rect, radius, Rect::from_center_size(uv.center(), uv.size() / zoom.max(1.0)), Color32::WHITE),
        None => paint_cover(ui, rect, thumbs, radius, zoom),
    }
}

/// The cover in the file of the downloaded song `song` names, when the cover of `key` (a
/// song, album or playlist) drawn from `url` at `px` can't be had (see [`cover_failed`]).
/// `song` is only asked then.
fn file_cover_from(ui: &Ui, key: &str, url: Option<&str>, px: u32, song: impl FnOnce() -> Option<String>) -> Option<(egui::load::SizedTexture, Rect)> {
    // Covers hidden: a downloaded song's file cover is a cover too, so it goes the same way.
    if crate::covers::hidden() {
        return None;
    }
    let ctx = ui.ctx();
    let failed = match url {
        Some(url) => {
            let load = match egui::Image::new(url).load_for_size(ctx, Vec2::splat(px as f32)) {
                Ok(egui::load::TexturePoll::Ready { .. }) => CoverLoad::Ready,
                Ok(egui::load::TexturePoll::Pending { .. }) => CoverLoad::Pending,
                Err(_) => CoverLoad::Failed,
            };
            let load = waited_out(load, loading_for(ctx, url, load));
            // By song or list, not by URL: every size of its cover, however it was picked.
            let id = egui::Id::unique(("cover-failed", key));
            let mut sizes = ctx.data(|d| d.get_temp::<Vec<egui::Id>>(id)).unwrap_or_default();
            let (failed, changed) = cover_failed(&mut sizes, egui::Id::unique(url), load);
            // Written only when it changes, not every frame the cover is drawn.
            if changed && sizes.is_empty() {
                ctx.data_mut(|d| d.remove::<Vec<egui::Id>>(id));
            } else if changed {
                ctx.data_mut(|d| d.insert_temp(id, sizes));
            }
            failed
        }
        None => true,
    };
    let song = if failed { song()? } else { return None };
    // By its height alone, so a wide picture's middle square is still `px` across. One
    // fixed size: every new size of it is scaled down again from the file's.
    let size = vec2(f32::INFINITY, fetch_px(px) as f32 / ctx.pixels_per_point());
    match egui::Image::new(format!("{}{song}", crate::images::FILE_COVER)).load_for_size(ctx, size) {
        Ok(egui::load::TexturePoll::Ready { texture }) => Some((texture, file_cover_uv(texture.size))),
        _ => None,
    }
}

/// How long a cover may load before a downloaded song's file stands in for it. A network
/// that hangs rather than failing at once holds each download until it times out, and
/// the cover would stay blank all that time.
const FILE_COVER_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// `load`, with a cover still loading after `waited` past [`FILE_COVER_WAIT`] counted as
/// failed. One that loads after all is shown then, as a failed one that loads is.
fn waited_out(load: CoverLoad, waited: std::time::Duration) -> CoverLoad {
    match load {
        CoverLoad::Pending if waited >= FILE_COVER_WAIT => CoverLoad::Failed,
        load => load,
    }
}

/// How long the picture at `url`, now at `load`, has been loading (none once it isn't).
/// While it waits, a repaint comes when [`FILE_COVER_WAIT`] is up, so a file's cover takes
/// over then even with nothing else moving.
fn loading_for(ctx: &egui::Context, url: &str, load: CoverLoad) -> std::time::Duration {
    let id = egui::Id::unique(("cover-loading", url));
    if !matches!(load, CoverLoad::Pending) {
        if ctx.data(|d| d.get_temp::<std::time::Instant>(id)).is_some() {
            ctx.data_mut(|d| d.remove::<std::time::Instant>(id));
        }
        return std::time::Duration::ZERO;
    }
    // A clock that runs while the window is hidden too, unlike the frame's time.
    let waited = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, std::time::Instant::now)).elapsed();
    if let Some(left) = FILE_COVER_WAIT.checked_sub(waited) {
        ctx.request_repaint_after(left);
    }
    waited
}

/// The centered square of a file's cover `size` pixels, which may be a video's wide or
/// letterboxed thumbnail: cropped like a fetched one, never stretched.
fn file_cover_uv(size: Vec2) -> Rect {
    Thumb { url: String::new(), width: size.x.round() as u32, height: size.y.round() as u32 }.square_uv()
}

/// Whether a cover drawn `px` across needs YouTube's 720 thumbnail rather than `t`. A
/// video's thumbnail is listed at most 480 tall, a square of 480 from it; a wide card
/// shows its whole width, so there only the width counts (a 400×225 one does at 360).
fn wants_bigger(px: u32, t: &Thumb, wide: bool) -> bool {
    if wide { px > t.width } else { px > t.height }
}

/// Paint a 16:9 widescreen thumbnail into `rect` (cropping 4:3 letterboxing or square images).
fn paint_cover_wide(ui: &Ui, rect: Rect, thumbs: &[Thumb], radius: f32, zoom: f32) {
    let px = (rect.width().max(rect.height()) * ui.ctx().pixels_per_point()) as u32;
    cover_px_shown(ui, rect, thumbs, radius, zoom, px, true);
}

fn cover_px_shown(ui: &Ui, rect: Rect, thumbs: &[Thumb], radius: f32, zoom: f32, px: u32, wide: bool) -> bool {
    if !ui.is_rect_visible(rect) {
        super::prefetch::cover(ui, rect, thumbs, px, wide);
        return true;
    }
    let px = fetch_px(px);
    ui.painter().rect_filled(rect, radius, theme::glass_panel(0.07));
    let Some(t) = pick_thumb(thumbs, px.min(544)) else {
        cover_note(ui, rect);
        return false;
    };
    let zoom_uv = |mut uv: Rect| {
        if zoom > 1.0 {
            let c = uv.center();
            uv = Rect::from_center_size(c, uv.size() / zoom);
        }
        uv
    };
    let url = steady_url_for(ui.ctx(), &t.url, px, wide);
    let shown = remote_shown_with(ui, &url, rect, radius, Color32::WHITE, |size| {
        // Use the loaded texture's actual dimensions for widescreen so Google hosts never stretch.
        let uv = if wide { Thumb::wide_uv_for(size.x.round() as u32, size.y.round() as u32) } else { t.square_uv() };
        zoom_uv(uv)
    });
    if wants_bigger(px, t, wide)
        && let Some(big) = crate::model::ytimg_max(&t.url)
    {
        let full = Thumb { url: String::new(), width: 1280, height: 720 };
        let big_uv = zoom_uv(if wide { full.wide_uv() } else { full.square_uv() });
        paint_when_ready(ui, &big, rect, radius, big_uv);
    }
    shown
}

/// `url` over what's painted at `rect`, once it has loaded: nothing meanwhile, nor if it
/// fails, so what's under it shows.
pub fn paint_when_ready(ui: &Ui, url: &str, rect: Rect, radius: f32, uv: Rect) {
    if matches!(egui::Image::new(url).load_for_size(ui.ctx(), rect.size()), Ok(egui::load::TexturePoll::Ready { .. })) {
        paint_remote(ui, url, rect, radius, uv, Color32::WHITE);
    }
}

/// [`paint_song_cover_px`] with its own corners, saying whether the picture showed.
pub fn paint_cover_corners(ui: &Ui, rect: Rect, song: &Track, corners: CornerRadius, px: u32) -> bool {
    let px = fetch_px(px);
    ui.painter().rect_filled(rect, corners, theme::glass(0.07));
    if let Some((texture, uv)) = file_cover(ui, song, px) {
        egui::Image::from_texture(texture).uv(uv).corner_radius(corners).paint_at(ui, rect);
        return true;
    }
    let Some(t) = pick_thumb(&song.thumbs, px.min(544)) else {
        if crate::covers::hidden() {
            cover_note(ui, rect);
        }
        return false;
    };
    let url = steady_url(ui.ctx(), &t.url, px);
    if let Ok(egui::load::TexturePoll::Ready { texture }) = egui::Image::new(url).load_for_size(ui.ctx(), rect.size()) {
        egui::Image::from_texture(texture).uv(t.square_uv()).corner_radius(corners).paint_at(ui, rect);
        return true;
    }
    false
}

/// Paint the cover cropped to fill `rect` (any aspect), tinted, for full-bleed backdrops.
pub fn paint_cover_fill(ui: &Ui, rect: Rect, thumbs: &[Thumb], tint: Color32) {
    cover_fill(ui, rect, 0.0, thumbs, None, tint);
}

/// [`paint_cover_fill`] for a song: the cover in its file when its own can't be fetched,
/// like [`paint_song_cover`].
/// Whether its picture is there, or it has none to wait for.
pub fn paint_song_cover_fill(ui: &Ui, rect: Rect, t: &Track, tint: Color32) -> bool {
    cover_fill(ui, rect, 0.0, &t.thumbs, Some(t), tint)
}

/// Like [`paint_song_cover_fill`], with rounded corners.
pub fn paint_song_cover_fill_rounded(ui: &Ui, rect: Rect, radius: f32, t: &Track, tint: Color32) {
    cover_fill(ui, rect, radius, &t.thumbs, Some(t), tint);
}

fn cover_fill(ui: &Ui, rect: Rect, radius: f32, thumbs: &[Thumb], song: Option<&Track>, tint: Color32) -> bool {
    let ppp = ui.ctx().pixels_per_point();
    let px = fetch_px((rect.width().max(rect.height()) * ppp) as u32).clamp(200, 1200);
    let thumb = pick_thumb(thumbs, px);
    let url = thumb.map(|t| steady_url(ui.ctx(), &t.url, px));
    if let Some((texture, uv)) = song.and_then(|song| file_cover_for(ui, song, url.as_deref(), px)) {
        egui::Image::from_texture(texture).uv(fill_uv(uv, rect.size())).corner_radius(radius).tint(tint).paint_at(ui, rect);
    } else if let (Some(t), Some(url)) = (thumb, url) {
        paint_remote(ui, &url, rect, radius, fill_uv(t.square_uv(), rect.size()), tint);
        return !matches!(egui::Image::new(url).load_for_size(ui.ctx(), rect.size()), Ok(egui::load::TexturePoll::Pending { .. }));
    }
    true
}

/// The middle of the cover at `url` filling `rect`, whatever its shape, fetched `px` wide:
/// rects of different sizes showing one cover share the picture.
pub fn paint_cover_slice(ui: &Ui, url: &str, rect: Rect, radius: f32, px: u32, tint: Color32) {
    if crate::covers::hidden() {
        return;
    }
    remote_shown_with(ui, &sized(url, px), rect, radius, tint, |size| fill_uv(file_cover_uv(size), rect.size()));
}

/// The middle of a cover's square `uv` that fills a rect of `size`, whatever its shape.
fn fill_uv(uv: Rect, size: Vec2) -> Rect {
    let aspect = size.x / size.y.max(1.0);
    let size = if aspect >= 1.0 { vec2(uv.width(), uv.height() / aspect) } else { vec2(uv.width() * aspect, uv.height()) };
    Rect::from_center_size(uv.center(), size)
}

/// Start loading a cover at `px` without drawing it, so it's ready when it appears.
pub fn preload_cover(ctx: &egui::Context, thumbs: &[Thumb], px: u32) {
    let px = fetch_px(px);
    if let Some(t) = pick_thumb(thumbs, px.min(544)) {
        let _ = egui::Image::new(sized(&t.url, px)).load_for_size(ctx, Vec2::splat(px as f32));
    }
}

/// The cover as a disc rotated by `angle` (radians): a textured triangle fan, since
/// egui's image rotation doesn't round corners. Fetched at `px` (see [`paint_cover_px`]);
/// the song's cover, or the one in its file like [`paint_song_cover`].
/// Says whether the picture showed (not while it loads).
pub fn paint_disc(ui: &Ui, center: Pos2, r: f32, song: &Track, angle: f32, tint: Color32, px: u32) -> bool {
    ui.painter().circle_filled(center, r, theme::glass_panel(0.07));
    let px = fetch_px(px);
    let (texture, uv) = if let Some(file) = file_cover(ui, song, px) {
        file
    } else {
        let Some(t) = pick_thumb(&song.thumbs, px.min(544)) else {
            if crate::covers::hidden() {
                cover_note(ui, Rect::from_center_size(center, Vec2::splat(r * 2.0)));
            }
            return false;
        };
        let url = steady_url(ui.ctx(), &t.url, px);
        // While it loads, the loader wakes the UI once it's ready.
        let Ok(egui::load::TexturePoll::Ready { texture }) = egui::Image::new(url).load_for_size(ui.ctx(), Vec2::splat(r * 2.0)) else { return false };
        (texture, t.square_uv())
    };
    let (uc, uh) = (uv.center(), uv.width() / 2.0);
    let mut mesh = egui::Mesh::with_texture(texture.id);
    mesh.vertices.push(egui::epaint::Vertex { pos: center, uv: uc, color: tint });
    let ppp = ui.ctx().pixels_per_point();
    // Enough sides that a big disc doesn't show them, and an edge that fades over about
    // a pixel: a mesh isn't antialiased, so a hard edge shows as steps.
    let n = ((r * ppp * 0.75) as u32).clamp(96, 480);
    let feather = 1.0 / ppp;
    let (inner, outer) = (|i: u32| 1 + 2 * i, |i: u32| 2 + 2 * i);
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        let (sr, cr) = (a - angle).sin_cos();
        let rim = uc + vec2(cr * uh, sr * uv.height() / 2.0);
        mesh.vertices.push(egui::epaint::Vertex { pos: center + vec2(c, s) * (r - feather / 2.0), uv: rim, color: tint });
        mesh.vertices.push(egui::epaint::Vertex { pos: center + vec2(c, s) * (r + feather / 2.0), uv: rim, color: Color32::TRANSPARENT });
        if i > 0 {
            let p = i - 1;
            mesh.add_triangle(0, inner(p), inner(i));
            mesh.add_triangle(inner(p), outer(p), inner(i));
            mesh.add_triangle(outer(p), outer(i), inner(i));
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    true
}

const CARD_SUBTITLE_OFFSET: f32 = 14.0;
const CARD_MENU_SIZE: f32 = 30.0;
const CARD_SUBTITLE_CENTER: f32 = 8.0;

/// Reserve two title lines on every card so the shelf stays level. The menu centered
/// on the subtitle extends below the text and its entire hit area must fit too.
pub(super) fn card_caption_height(ui: &Ui) -> f32 {
    let cl = &crate::preset::active().app.card_look;
    let font = theme::weighted(cl.title_weight, cl.title_px);
    let line = ui.fonts_mut(|f| f.row_height(&font)).ceil();
    CARD_SUBTITLE_OFFSET + 2.0 * line + CARD_SUBTITLE_CENTER + CARD_MENU_SIZE / 2.0
}

/// Album/playlist/artist/song card with hover zoom, scrim and a play button. `pin`: see
/// `card_menu_contents`.
pub fn card(ui: &mut Ui, c: &Card, width: f32, liked: bool, pin: Option<Side>, acts: &mut Vec<Action>) {
    card_sized(ui, c, Vec2::splat(width), false, liked, pin, acts);
}

/// [`card`] with an explicit image size (`size.x × size.y`), using 16:9 framing when `wide`.
pub fn card_sized(ui: &mut Ui, c: &Card, size: Vec2, wide: bool, liked: bool, pin: Option<Side>, acts: &mut Vec<Action>) {
    let (width, img_h) = (size.x, size.y);
    let height = img_h + card_caption_height(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if !ui.is_rect_visible(rect) {
        // The size the picture is then drawn at, or it would be fetched twice.
        let across = if wide { width.max(img_h) } else { width };
        super::prefetch::cover(ui, rect, &c.thumbs, (across * ui.ctx().pixels_per_point()) as u32, wide);
        return;
    }
    let resp = named(resp, &card_name(c)).on_hover_cursor(egui::CursorIcon::PointingHand);
    // `pointer_on`, not hovered: the play button on top takes the hover, and the
    // card must stay "hovered" while the pointer is on it or the button would vanish.
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), pointer_on(&resp), 0.22);
    let look = &crate::preset::active().app;
    let cl = &look.card_look;
    // The whole picture lifting on hover, inside the space it's been given.
    let press = if resp.is_pointer_button_down_on() { look.controls.press_cards } else { 1.0 };
    let img = Rect::from_center_size(rect.min + size / 2.0 - vec2(0.0, cl.lift_px * h), size * ((1.0 + (cl.hover_scale - 1.0) * h) * press));
    let radius = if c.round { img_h / 2.0 } else { theme::card_radius().min(img_h / 2.0) };
    if let Some([y, blur, a]) = cl.shadow.filter(|_| cl.shadow_rest || h > 0.0) {
        soft_shadow(ui, img.translate(vec2(0.0, y)), radius, blur, if cl.shadow_rest { a } else { a * h });
    }
    // No plate behind a round picture: with its radius it would be a pill under the name.
    if look.card_fill > 0.0 && !c.round {
        ui.painter().rect_filled(rect, radius, theme::glass(look.card_fill));
    }
    if look.card_stroke > 0.0 && !c.round {
        ui.painter().rect_stroke(rect, radius, egui::Stroke::new(1.0, theme::glass(look.card_stroke)), egui::StrokeKind::Inside);
    }
    let zoom = 1.0 + cl.image_zoom * h * theme::hover_k();
    match &c.target {
        _ if wide => paint_cover_wide(ui, img, &c.thumbs, radius, zoom),
        Target::Album(id) | Target::Playlist(id) => paint_list_cover(ui, img, &c.thumbs, id, radius, zoom),
        Target::Song(t) => paint_song_cover_zoomed(ui, img, t, radius, zoom, (img.width() * ui.ctx().pixels_per_point()) as u32),
        Target::Artist(_) => paint_cover(ui, img, &c.thumbs, radius, zoom),
    }
    if h > 0.0 && !c.round {
        ui.painter().rect_filled(img, radius, theme::shade(cl.image_dim * h));
    }
    if let Target::Album(id) | Target::Playlist(id) = &c.target {
        download_veil(ui, img, radius, id);
    }
    if cl.image_outline > 0.0 {
        ui.painter().rect_stroke(img, radius, egui::Stroke::new(1.0, theme::glass(cl.image_outline)), egui::StrokeKind::Inside);
    }
    // Play button rises into the corner on hover; on the playing item it stays up
    // and shows pause.
    let active = active_state(ui, &c.target);
    // A song's: Alt held over it plays a bit of its hook (hook_preview), bars on its cover.
    if let Target::Song(t) = &c.target
        && super::hook_preview::row(ui, t, pointer_on(&resp) && active.is_none())
    {
        ui.painter().rect_filled(img, radius, theme::shade(0.45));
        equalizer(ui, Rect::from_center_size(img.center(), Vec2::splat((img.width() * 0.3).min(56.0))), ui.input(|i| i.time), true, Color32::WHITE);
    }
    let h = if active.is_some() { 1.0 } else { h };
    let mut play_hit = false;
    if h > 0.01 {
        let play_px = cl.play_px.max(32.0);
        let center = if cl.play_center {
            img.center()
        } else if c.round {
            // On the circle's diagonal, far enough in that the whole button stays inside it.
            let d = (img.width().min(img.height()) / 2.0 - play_px / 2.0 - 6.0).max(0.0);
            img.center() + Vec2::splat(d * std::f32::consts::FRAC_1_SQRT_2) + vec2(0.0, 8.0 * (1.0 - h))
        } else {
            img.right_bottom() + vec2(-30.0, -30.0 + 8.0 * (1.0 - h))
        };
        let prect = Rect::from_center_size(center, Vec2::splat(play_px));
        let p = ui.interact(prect, resp.id.with("play"), Sense::click());
        let playing = active == Some(true);
        let label = if playing { crate::tr!("player-pause-item", title = c.title.as_str()) } else { crate::tr!("player-play-item", title = c.title.as_str()) };
        let p = named(p, &label).on_hover_cursor(egui::CursorIcon::PointingHand);
        let ph = theme::anim_bool(ui.ctx(), p.id.with("h"), p.hovered(), 0.12);
        let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
        let rest_a = egui::lerp(cl.play_alpha..=cl.play_hover_alpha.unwrap_or(cl.play_alpha), ph) * h;
        let back = crate::preset::colour_or(&cl.play_color, accent).map_or(theme::shade(rest_a), |c| theme::with_alpha(c, rest_a));
        let back = if cl.play_hover_accent { theme::lerp_color(back, accent, ph) } else { back };
        if let Some(g) = look.glass.card_play {
            crate::shader::frost(ui.painter(), Rect::from_center_size(center, prect.size() + Vec2::splat(4.0 * ph)), crate::shader::Frost { look: g, radius: 999.0, opacity: h * shelf_fade(ui, center.x), fade: 0.0 });
        }
        let play_r = (prect.width() / 2.0 + 2.0 * ph) * (1.0 + (cl.play_hover_scale - 1.0) * ph);
        if !cl.play_bare {
            ui.painter().circle_filled(center, play_r, back);
        }
        if cl.play_ring > 0.0 {
            ui.painter().circle_stroke(center, play_r - 0.5, egui::Stroke::new(1.0, theme::with_alpha(Color32::WHITE, cl.play_ring * h)));
        }
        let glyph_c = crate::preset::colour_or(&cl.play_glyph_color, accent).unwrap_or(Color32::WHITE);
        play_pause_glyph(ui, center, cl.play_glyph_px * (1.0 + (cl.play_hover_scale - 1.0) * ph), theme::with_alpha(glyph_c, h), playing);
        play_hit = p.clicked();
    }
    let tcolor = theme::text();
    let title = galley_wrapped(ui, &c.title, theme::weighted(cl.title_weight, cl.title_px), tcolor, width, 2);
    let title_h = title.size().y;
    // Don't let a cover that grows on hover push the menu past the bottom.
    let caption_top = img.bottom().min(rect.top() + img_h);
    let title_pos = pos2(rect.left(), caption_top + 10.0);
    galley_tipped(ui, title_pos, title, tcolor, &c.title);
    let sub_y = caption_top + CARD_SUBTITLE_OFFSET + title_h;
    // A playlist kept downloaded is marked at the start of its subtitle.
    let mark_w = if kept_downloaded(ui, &c.target) { DOWNLOAD_MARK_W } else { 0.0 };
    if mark_w > 0.0 {
        download_mark(ui, rect.left(), sub_y + CARD_SUBTITLE_CENTER, 1.0);
    }
    let font = theme::regular(13.0);
    let color = theme::with_alpha(theme::text_dim(), cl.subtitle_alpha);
    let pos = pos2(rect.left() + mark_w, sub_y);
    let badge_w = album_badge_before(ui, pos, c.album_explicit, &font, color);
    linked_text(ui, pos + vec2(badge_w, 0.0), &c.subtitle, &c.links, font, color, width - 36.0 - mark_w - badge_w, acts);
    // On the subtitle line, whose width leaves room for it, so a two-line title never sits under it.
    let more_rect = Rect::from_center_size(pos2(rect.right() - 16.0, sub_y + CARD_SUBTITLE_CENTER), Vec2::splat(CARD_MENU_SIZE));
    let more = more_button(ui, more_rect, resp.id.with("more"), crate::tr!("ui-options"));
    let behavior = if matches!(c.target, Target::Song(_)) { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
    menu_popup(&more).close_behavior(behavior).show(|ui| card_menu_contents(ui, c, liked, pin, acts));
    // Right-click anywhere on the card opens the same menu, even on the play button,
    // a linked name or ⋮, which take the click themselves.
    right_click_menu(&resp).close_behavior(behavior).show(|ui| card_menu_contents(ui, c, liked, pin, acts));

    if play_hit {
        match &c.target {
            _ if active.is_some() => acts.push(Action::TogglePlay),
            Target::Song(t) => acts.push(Action::Open(Target::Song(t.clone()))),
            t => acts.push(Action::PlayCollection(t.clone(), false)),
        }
    } else if resp.clicked() && !more.clicked() {
        acts.push(Action::Open(c.target.clone()));
    }
}

/// Whether the playlist `target` is kept downloaded (its menu's Keep downloaded).
pub fn kept_downloaded(ui: &Ui, target: &Target) -> bool {
    let Target::Playlist(id) = target else { return false };
    ui.ctx().data(|d| d.get_temp::<std::sync::Arc<Vec<String>>>(egui::Id::unique("kept-downloaded"))).is_some_and(|k| k.contains(id))
}

/// Room the download mark takes at the start of a line, its gap after included.
pub const DOWNLOAD_MARK_W: f32 = 18.0;

/// The mark of a downloaded song or a playlist kept downloaded, at the start of a line
/// whose middle is `y`: an arrow down in a filled circle, as other music apps show it.
/// `alpha` fades it with the line it's on.
pub fn download_mark(ui: &Ui, x: f32, y: f32, alpha: f32) {
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let c = pos2(x + 6.5, y);
    ui.painter().circle_filled(c, 6.5, theme::with_alpha(accent, alpha));
    // Dark or white, whichever reads better on the accent.
    let ink = egui::Stroke::new(1.4, theme::with_alpha(theme::on_fill(accent), alpha));
    ui.painter().line_segment([c + vec2(0.0, -3.5), c + vec2(0.0, 3.2)], ink);
    ui.painter().line(vec![c + vec2(-2.8, 0.6), c + vec2(0.0, 3.4), c + vec2(2.8, 0.6)], ink);
}

/// While the album or playlist `id` downloads, its whole cover darkens, then the darkness
/// recedes from the bottom with the progress, so more and more of the picture shows in its
/// true colours. When the download ends what's left of it fades away.
pub fn download_veil(ui: &Ui, img: Rect, radius: f32, id: &str) {
    let ctx = ui.ctx();
    let runs = ctx.data(|d| d.get_temp::<std::sync::Arc<Vec<(String, f32)>>>(egui::Id::unique("download-progress")));
    let now = runs.as_ref().and_then(|r| r.iter().find(|(k, _)| k == id)).map(|&(_, p)| p);
    // Where it got to, while it shows; not downloading and gone, there's nothing to do.
    let held = egui::Id::unique(("download-veil-held", id));
    let Some(last) = now.or_else(|| ctx.data(|d| d.get_temp::<f32>(held))) else { return };
    let on = theme::anim_bool(ctx, ("download-veil-on", id), now.is_some(), 0.35);
    // The progress shows once the cover is fully dark; fading out, it holds where it was.
    let target = match now {
        Some(f) if on >= 0.999 => f,
        Some(_) => 0.0,
        None => last,
    };
    let p = theme::anim(ctx, ("download-veil", id), target, 0.5);
    if now.is_none() && on <= 0.001 {
        // Gone: a next download of it starts from a dark cover again.
        ctx.data_mut(|d| d.remove::<f32>(held));
        ctx.animate_value_with_time(egui::Id::unique(("download-veil", id)), 0.0, 0.0);
        return;
    }
    ctx.data_mut(|d| d.insert_temp(held, p));
    if p >= 0.999 {
        return;
    }
    let y = egui::lerp(img.bottom()..=img.top(), p);
    // The cover's own rounded shape, dimmed above the progress; the contrast is the edge.
    ui.painter().with_clip_rect(Rect::from_min_max(img.min, pos2(img.right(), y))).rect_filled(img, radius, theme::shade(0.62 * on));
}

/// A playlist's place in the sidebar, where its menu can change it.
#[derive(Clone, Copy, Default)]
pub struct Side {
    pub pinned: bool,
    /// Left out of the sidebar.
    pub hidden: bool,
}

/// A card's menu. `pin`: the playlist's place in the sidebar, where pinning or hiding it is offered.
pub fn card_menu_contents(ui: &mut Ui, c: &Card, liked: bool, pin: Option<Side>, acts: &mut Vec<Action>) {
    match &c.target {
        Target::Song(t) => song_menu(ui, t, c.album.as_deref(), liked, None, None, acts),
        t => {
            menu_body(ui, crate::preset::active().app.menu_look.min_px);
            if menu_action(ui, Some(icon::PLAY), crate::tr!("ui-play")) {
                acts.push(Action::PlayCollection(t.clone(), false));
            }
            if menu_action(ui, Some(icon::SHUFFLE), crate::tr!("ui-shuffle-play")) {
                acts.push(Action::PlayCollection(t.clone(), true));
            }
            if matches!(t, Target::Album(_) | Target::Playlist(_)) {
                if menu_action(ui, Some(icon::SKIP_FORWARD), crate::tr!("player-play-next")) {
                    acts.push(Action::QueueCollection(t.clone(), true));
                }
                if menu_action(ui, Some(icon::LIST_MUSIC), crate::tr!("ui-add-queue")) {
                    acts.push(Action::QueueCollection(t.clone(), false));
                }
            }
            if menu_action(ui, None, crate::tr!("settings-open")) {
                acts.push(Action::Open(t.clone()));
            }
            if let Target::Album(id) = t
                && let Some(saved) = super::saved::album(id).filter(|_| !crate::ytm::uploaded(id))
                && menu_action(ui, Some(icon::LIBRARY), if saved { crate::tr!("ui-remove-library") } else { crate::tr!("ui-save-library") })
            {
                acts.push(Action::SaveToLibrary(t.clone(), !saved));
            }
            // Only an item whose Listen again card, signed in, carried the pin toggle.
            if pin.is_none()
                && let Some(pinned) = crate::ytm::speed_dial(t)
                && menu_action(ui, Some(if pinned { icon::PIN_OFF } else { icon::PIN }), if pinned { crate::tr!("widget-unpin-speed-dial") } else { crate::tr!("widget-pin-speed-dial") })
            {
                acts.push(Action::SpeedDial(t.clone(), !pinned));
            }
            if matches!(t, Target::Album(_) | Target::Playlist(_)) && menu_action(ui, Some(icon::DOWNLOAD), crate::tr!("settings-download")) {
                acts.push(Action::DownloadMany(Some(t.clone()), c.title.clone(), None));
            }
            // Its songs aren't known here: shown when they went in its own folder.
            if let Target::Album(id) | Target::Playlist(id) = t
                && crate::downloads::has_list_folder(id)
                && menu_action(ui, Some(icon::FOLDER_OPEN), crate::tr!("widget-show-in-folder"))
            {
                crate::downloads::show_list(id, &[]);
            }
            if let (Some(Side { pinned, hidden }), Target::Playlist(id)) = (pin, t) {
                if menu_action(ui, Some(if pinned { icon::PIN_OFF } else { icon::PIN }), if pinned { crate::tr!("widget-unpin-playlist") } else { crate::tr!("widget-pin-playlist") }) {
                    acts.push(Action::Pin(id.clone(), !pinned));
                }
                if menu_action(ui, None, if hidden { crate::tr!("widget-show-in-sidebar") } else { crate::tr!("widget-hide-from-sidebar") }) {
                    acts.push(Action::HideInSidebar(id.clone(), !hidden));
                }
            }
            if super::actions::shareable(t) {
                menu_divider(ui);
                if menu_action(ui, None, crate::tr!("ui-copy-link")) {
                    acts.push(Action::Share(t.clone()));
                }
            }
            not_interested_action(ui, t, acts);
        }
    }
}

/// The tokens of the Home shelf being drawn (`Shelf::not_interested`).
pub type NotInterested = std::sync::Arc<std::collections::HashMap<String, String>>;

/// Where Home leaves [`NotInterested`] for its items' menus while it draws them.
pub fn not_interested_id() -> egui::Id {
    egui::Id::unique("home-not-interested")
}

/// A Home item's Not interested, last in its menu, when YouTube Music offered it there.
fn not_interested_action(ui: &mut Ui, target: &Target, acts: &mut Vec<Action>) {
    let Some(tokens) = ui.data(|d| d.get_temp::<NotInterested>(not_interested_id())) else { return };
    let Some(token) = tokens.get(&crate::ytm::target_key(target)) else { return };
    menu_divider(ui);
    if menu_action(ui, Some(icon::BAN), crate::tr!("widget-not-interested")) {
        acts.push(Action::NotInterested(target.clone(), token.clone()));
    }
}

pub fn more_button(ui: &mut Ui, rect: Rect, id: egui::Id, label: &str) -> Response {
    let response = named(ui.interact(rect, id, Sense::click()), label)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response)) {
        ui.painter().rect_filled(rect, theme::corner(7.0), theme::glass(0.16));
    }
    let lit = if crate::preset::active().app.card_look.menu_hover_accent { ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED) } else { theme::text() };
    let color = if response.hovered() { lit } else { theme::text_dim() };
    if crate::preset::active().app.row_look.menu_dots_across {
        for dx in [-5.5, 0.0, 5.5] {
            ui.painter().circle_filled(rect.center() + vec2(dx, 0.0), 1.7, color);
        }
    } else {
        icon_at(ui, rect.center(), icon::ELLIPSIS_VERTICAL, 18.0, color);
    }
    response
}

/// Paints a menu's look (frost, fill, edge and shadow) on `rect`, for a small popup that
/// opens on hover and so can't be a [`menu_popup`]. `opacity` is what `ui` fades in by.
pub(super) fn menu_panel(ui: &Ui, rect: Rect, radius: f32, opacity: f32) {
    if let Some(look) = crate::preset::active().app.glass.menu {
        crate::shader::frost(ui.painter(), rect, crate::shader::Frost { look, radius, opacity, fade: 0.0 });
    }
    let frame = theme::menu_frame(ui.style()).inner_margin(0).corner_radius(radius);
    // egui paints a frame's edge around what it's given.
    ui.painter().add(frame.paint(rect.shrink(frame.stroke.width)));
}

/// Frosts behind an open popup and lets it pop in, as the theme has it.
fn popup_extras(ctx: &egui::Context, id: egui::Id, open: bool) {
    let opened = id.with("opened");
    if !open {
        ctx.data_mut(|d| d.remove::<f64>(opened));
        return;
    }
    let look = &crate::preset::active().app;
    let now = ctx.input(|i| i.time);
    let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(opened, || now));
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("menu-opened"), since));
    // Off: the menu is open at full size from its first frame.
    let since = if theme::anim_off() { f64::NEG_INFINITY } else { since };
    if look.menu_look.item_slide > 0.0 && now - since < theme::secs(0.2) {
        ctx.request_repaint();
    }
    let scale = match look.menu_look.pop {
        Some([from, secs]) => {
            let t = ((now - since) as f32 / theme::secs(f64::from(secs.max(0.01))) as f32).clamp(0.0, 1.0);
            if t < 1.0 {
                ctx.request_repaint();
            }
            egui::lerp(from..=1.0, theme::ease_out(t))
        }
        None => 1.0,
    };
    let Some(rect) = ctx.memory(|m| m.area_rect(id)) else { return };
    // Set every frame, so the zoom's last frame leaves the menu at full size.
    let c = rect.center().to_vec2();
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    ctx.set_transform_layer(layer, egui::emath::TSTransform::from_translation(c) * egui::emath::TSTransform::from_scaling(scale) * egui::emath::TSTransform::from_translation(-c));
    if let Some(glass) = look.glass.menu {
        // In the menu's own layer, before its frame, so it frosts all that's under the menu
        // and zooms with it. A layer of its own fell under Settings' sheet once the menu had
        // been closed, and the sheet's rows showed sharp through the menu (#727).
        let radius = ctx.global_style().visuals.menu_corner_radius.nw as f32;
        crate::shader::frost(&ctx.layer_painter(layer), rect, crate::shader::Frost { look: glass, radius, opacity: 1.0, fade: 0.0 });
    }
}

/// Frost behind an open dialog, and the line along its bottom if the theme has only that.
/// `id` is the dialog's `Order::Foreground` area, and this runs before the area is shown.
pub fn modal_extras(ctx: &egui::Context, id: egui::Id) {
    let look = &crate::preset::active().app;
    let Some(rect) = ctx.memory(|m| m.area_rect(id)) else { return };
    if let Some(glass) = look.glass.dialog {
        // In the dialog's own layer, before its frame, as a menu's. A layer of its own fell
        // under Settings' sheet once the dialog had been closed, and the sheet's rows showed
        // sharp through it (#727).
        let layer = egui::LayerId::new(egui::Order::Foreground, id);
        crate::shader::frost(&ctx.layer_painter(layer), rect, crate::shader::Frost { look: glass, radius: theme::menu_radius() as f32, opacity: 1.0, fade: 0.0 });
    }
    if look.dialog_bottom_line {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("dialog-line")));
        p.hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, theme::glass(look.menu_border.max(0.2))));
    }
}

/// A button's menu, in the theme's look.
pub fn menu_popup<'a>(resp: &Response) -> egui::Popup<'a> {
    let id = egui::Popup::default_response_id(resp);
    popup_extras(&resp.ctx, id, egui::Popup::is_id_open(&resp.ctx, id));
    egui::Popup::menu(resp).frame(theme::menu_frame(&resp.ctx.global_style()))
}

/// [`menu_popup`] open while `open` is, for a dropdown inside another menu: egui keeps
/// one menu open at a time, so opening this one the usual way would close that menu.
pub fn menu_popup_bool<'a>(resp: &Response, open: &'a mut bool) -> egui::Popup<'a> {
    popup_extras(&resp.ctx, egui::Popup::default_response_id(resp), *open);
    egui::Popup::menu(resp).open_bool(open).frame(theme::menu_frame(&resp.ctx.global_style()))
}

/// A menu that a right-click anywhere on `resp` opens at the pointer, even over the
/// buttons and links inside it, which take the click themselves. Any other click on
/// it closes the menu.
pub fn right_click_menu<'a>(resp: &Response) -> egui::Popup<'a> {
    menu_popup(resp)
        .open_memory(if resp.container_secondary_clicked() {
            Some(egui::SetOpenCommand::Bool(true))
        } else if resp.container_clicked() {
            Some(egui::SetOpenCommand::Bool(false))
        } else {
            None
        })
        .at_pointer_fixed()
}

/// [`right_click_menu`] on a row of a `Foreground` area of its own, such as the search
/// box's dropdown, kept over that area. Both are on `Foreground`, and egui keeps a closed
/// menu's place in the order: once a press or a reopen had brought the area above it, a
/// two-finger tap, which presses and lets go in one frame, opened the menu under it (#1342).
pub fn right_click_menu_above<R>(resp: &Response, close: egui::PopupCloseBehavior, content: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>> {
    let menu = right_click_menu(resp).close_behavior(close);
    let layer = egui::LayerId::new(egui::Order::Foreground, menu.get_id());
    let shown = menu.show(content);
    // Set each frame it shows: egui forgets sublayers at the end of every frame.
    if shown.is_some() && resp.layer_id.order == layer.order {
        resp.ctx.set_sublayer(resp.layer_id, layer);
    }
    shown
}

/// A right-click menu, in the theme's look.
pub fn context_popup<'a>(resp: &Response) -> egui::Popup<'a> {
    let id = egui::Popup::default_response_id(resp);
    popup_extras(&resp.ctx, id, egui::Popup::is_id_open(&resp.ctx, id));
    egui::Popup::context_menu(resp).frame(theme::menu_frame(&resp.ctx.global_style()))
}

/// Sets up a menu or dropdown: `width` wide, or as wide as its widest [`menu_action`] or
/// [`menu_choice`] needs (a translation can run longer than the English the width was
/// picked for), with a small gap between rows so two highlights (picked and hovered)
/// never run together.
pub fn menu_body(ui: &mut Ui, width: f32) {
    // A menu's first frame is egui's invisible sizing pass: there the rows widen the menu
    // themselves, so it is placed at its full width before it shows. After that, it takes
    // the widest the rows asked for in the frame before.
    let widest = if ui.is_sizing_pass() { 0.0 } else { ui.ctx().data(|d| d.get_temp::<(u64, f32)>(widest_id(ui))).map_or(0.0, |(_, w)| w) };
    ui.set_width(width.max(widest));
    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
}

/// Where a menu's rows keep the widest of them in a frame, and which frame: under the
/// menu's own layer, as each popup has one.
fn widest_id(ui: &Ui) -> egui::Id {
    ui.layer_id().id.with("menu-widest")
}

/// A thin line between groups of menu rows.
pub fn menu_divider(ui: &mut Ui) {
    ui.add_space(5.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r.shrink2(vec2(8.0, 0.0)), 0.0, theme::glass_panel(0.08));
    ui.add_space(5.0);
}

pub fn menu_action(ui: &mut Ui, glyph: Option<char>, label: &str) -> bool {
    menu_row(ui, glyph, label, true, None)
}

/// A menu row for one of several choices (a Sort menu's orders), ticked when it's the one
/// on. Looks like [`menu_action`]'s rows, the tick where their icons go.
pub fn menu_choice(ui: &mut Ui, label: &str, on: bool) -> bool {
    menu_row(ui, on.then_some(icon::CHECK), label, false, None)
}

/// [`menu_choice`] with a tooltip under it.
pub fn menu_choice_hint(ui: &mut Ui, label: &str, on: bool, hint: &str) -> bool {
    let (resp, picked) = menu_row_at(ui, on.then_some(icon::CHECK), label, false, None, false);
    resp.on_hover_text(hint);
    picked
}

/// A menu row with only its label: no icon, and no arrow in its place.
pub fn menu_plain(ui: &mut Ui, label: &str) -> bool {
    menu_row(ui, None, label, false, None)
}

/// A menu row that opens `contents` beside the menu, on hover or click; an arrow at its
/// end says so. Looks like [`menu_action`]'s rows, and what it opens like [`menu_popup`].
pub fn menu_submenu(ui: &mut Ui, glyph: Option<char>, label: &str, contents: impl FnOnce(&mut Ui)) {
    let (response, _) = menu_row_at(ui, glyph, label, true, None, true);
    show_submenu(ui, &response, contents);
}

/// Opens `contents` beside the menu from the row `response`, on hover or click, framed
/// and animated like [`menu_popup`]. Every submenu in the app goes through here.
pub(super) fn show_submenu(ui: &mut Ui, response: &Response, contents: impl FnOnce(&mut Ui)) {
    use egui::containers::menu::{MenuConfig, SubMenu};
    let id = SubMenu::id_from_widget_id(response.id);
    // The menu's own rows below this one keep the time it opened, so they don't slide in
    // again with the submenu's.
    let menu_opened = ui.ctx().data(|d| d.get_temp::<f64>(egui::Id::unique("menu-opened")));
    popup_extras(ui.ctx(), id, submenu_open_id(ui, id));
    // egui frames a submenu with the window's fill; the menu's frame differs from it only there.
    let config = MenuConfig::find(ui).style(|s: &mut egui::Style| {
        egui::containers::menu::menu_style(s);
        s.visuals.window_fill = theme::menu_fill();
    });
    SubMenu::new().config(config).show(ui, response, contents);
    if let Some(since) = menu_opened {
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("menu-opened"), since));
    }
}

/// Whether the submenu that the row `response` opens is open.
pub(super) fn submenu_open(ui: &Ui, response: &Response) -> bool {
    submenu_open_id(ui, egui::containers::menu::SubMenu::id_from_widget_id(response.id))
}

/// Whether the submenu `id` is open: egui keeps that in the menu, not with its popups.
fn submenu_open_id(ui: &Ui, id: egui::Id) -> bool {
    egui::containers::menu::MenuState::from_ui(ui, |state, _| state.open_item == Some(id))
}

/// A menu row; without a glyph, an arrow in its place when `arrow`, else nothing.
fn menu_row(ui: &mut Ui, glyph: Option<char>, label: &str, arrow: bool, unlike: Option<&Track>) -> bool {
    menu_row_at(ui, glyph, label, arrow, unlike, false).1
}

/// [`menu_row`], with whether it was picked; one that `opens` a submenu stays lit while
/// that's open, has a chevron at its end, and isn't picked itself.
fn menu_row_at(ui: &mut Ui, glyph: Option<char>, label: &str, arrow: bool, unlike: Option<&Track>, opens: bool) -> (Response, bool) {
    let m = crate::preset::active().app.menu_look;
    let text = ui.painter().layout_no_wrap(label.to_owned(), theme::regular(14.0), theme::text());
    // The label after its icon (or before it, on the right), with room at the end, and as
    // far as the slides below move it: what the menu must be wide enough for.
    let need = text.size().x + if m.icon_right { 52.0 } else { 56.0 } + if opens { 22.0 } else { 0.0 } + m.item_slide.max(0.0) + m.row_slide.max(0.0);
    let (id, pass) = (widest_id(ui), ui.ctx().cumulative_pass_nr());
    ui.ctx().data_mut(|d| {
        let widest = d.get_temp_mut_or_default::<(u64, f32)>(id);
        *widest = (pass, if widest.0 == pass { widest.1.max(need) } else { need });
    });
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(need), m.row_px.max(26.0)), Sense::click());
    let response = named(response, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let lit = response.hovered() || (opens && submenu_open(ui, &response));
    if lit {
        ui.painter().rect_filled(rect, theme::menu_row_radius(), theme::glass(m.hover));
    }
    if m.separator > 0.0 {
        ui.painter().hline(rect.x_range(), rect.bottom() + ui.spacing().item_spacing.y / 2.0, egui::Stroke::new(1.0, theme::glass(m.separator)));
    }
    let color = if lit { theme::text() } else { theme::text_dim() };
    // Rows slide in as the menu opens.
    let slide = if m.item_slide > 0.0 && !theme::anim_off() {
        let since = ui.ctx().input(|i| i.time) - ui.ctx().data(|d| d.get_temp::<f64>(egui::Id::unique("menu-opened"))).unwrap_or(0.0);
        m.item_slide * (1.0 - theme::ease_out(since as f32 / theme::secs(0.2) as f32))
    } else {
        0.0
    };
    let slide = slide + if m.row_slide > 0.0 { m.row_slide * theme::anim_bool(ui.ctx(), response.id.with("slide"), response.hovered(), 0.12) } else { 0.0 };
    let (icon_x, text_x) = if m.icon_right { (rect.right() - 19.0 + slide, rect.left() + 12.0 + slide) } else { (rect.left() + 19.0 + slide, rect.left() + 40.0 + slide) };
    let gesture = unlike.map(|track| super::ratings::like_gesture(ui, &response, super::ratings::rating_id(track), true, None));
    if let Some(gesture) = &gesture {
        super::ratings::unlike_heart(ui, pos2(icon_x, rect.center().y), 16.0, 1.0, color, color, gesture.progress);
        if gesture.hint {
            super::ratings::unlike_hint(ui, &response);
        }
    } else if let Some(glyph) = glyph {
        if !super::vector::paint_living(ui, response.id, response.hovered(), glyph, pos2(icon_x, rect.center().y), 16.0 * 1.1, color) {
            icon_at(ui, pos2(icon_x, rect.center().y), glyph, 16.0, color);
        }
    } else if arrow && !(opens && m.icon_right) {
        ui.painter().text(pos2(icon_x, rect.center().y), Align2::CENTER_CENTER, "↗", theme::semibold(17.0), color);
    }
    ui.painter().galley(pos2(text_x, rect.center().y - text.size().y / 2.0), text, theme::text());
    if opens {
        icon_at(ui, pos2(rect.right() - 18.0, rect.center().y), icon::CHEVRON_RIGHT, 14.0, color);
        return (response, false);
    }
    let activate = gesture.map_or_else(|| response.clicked(), |gesture| gesture.activate);
    if activate { ui.close(); }
    (response, activate)
}

/// Where Remove in a song menu takes the song out from.
#[derive(Clone)]
pub enum RemoveFrom {
    /// A row on the open playlist's page.
    PageRow(usize),
    /// The row a queued song was played from.
    Queued(std::sync::Arc<super::queue::Row>),
    /// Library › Recognized.
    Recognized,
}

/// Whether the song `id` is hidden from its menu (Hide song): the queue skips it.
pub fn song_hidden(ctx: &egui::Context, id: &str) -> bool {
    hidden(ctx).is_some_and(|h| h.song(id))
}

/// Whether the artist `id` is hidden (Hide artist): the queue skips their songs.
pub fn artist_hidden(ctx: &egui::Context, id: &str) -> bool {
    hidden(ctx).is_some_and(|h| h.artist(id))
}

fn hidden(ctx: &egui::Context) -> Option<std::sync::Arc<super::hidden::Hidden>> {
    ctx.data(|d| d.get_temp(egui::Id::unique("hidden-tracks")))
}

/// The name of the playlist Ctrl+click on a song's Add to playlist adds to, for its menus.
pub(super) fn set_quick_add(ctx: &egui::Context, playlist: Option<String>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("quick-add"), playlist));
}

/// A song menu's Add to playlist, `resp`, `picked` or not: it asks which, and Ctrl+click
/// (Cmd on macOS) adds to the playlist picked last, which its tooltip names.
fn add_to_playlist(ui: &Ui, resp: Response, picked: bool, t: &Track, acts: &mut Vec<Action>) {
    let quick = ui.ctx().data(|d| d.get_temp::<Option<String>>(egui::Id::unique("quick-add"))).flatten();
    if picked {
        acts.push(match quick.is_some() && ui.input(|i| i.modifiers.command) {
            true => Action::QuickAddToPlaylist(t.clone()),
            false => Action::AddToPlaylist(vec![t.clone()]),
        });
    }
    if let Some(playlist) = quick {
        let key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
        resp.on_hover_text(crate::tr!("ui-quick-add-hint", key = key, playlist = playlist));
    }
}

/// `remove`: where the song can come out of, if it can. `queued`:
/// where it is in the queue, for a row of the queue's own.
pub fn song_menu(ui: &mut Ui, t: &Track, album: Option<&str>, liked: bool, remove: Option<&RemoveFrom>, queued: Option<usize>, acts: &mut Vec<Action>) {
    menu_body(ui, crate::preset::active().app.menu_look.min_px);
    song_actions(ui, t, album, liked, remove, queued, acts);
    not_interested_action(ui, &Target::Song(t.clone()), acts);
}

/// The song menu's items, for menus that add their own (now playing's options).
pub fn song_actions(ui: &mut Ui, t: &Track, album: Option<&str>, liked: bool, remove: Option<&RemoveFrom>, queued: Option<usize>, acts: &mut Vec<Action>) {
    if menu_row(ui, Some(icon::HEART), if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like-song") }, true, liked.then_some(t)) {
        acts.push(Action::Like(t.clone(), !liked));
    }
    if menu_action(ui, Some(icon::THUMBS_DOWN), crate::tr!("ui-dislike-song")) {
        acts.push(Action::Dislike(t.clone()));
    }
    let hidden = song_hidden(ui.ctx(), &t.id);
    if menu_action(ui, Some(if hidden { icon::LIST_PLUS } else { icon::LIST_MINUS }), if hidden { crate::tr!("ui-unhide-song") } else { crate::tr!("ui-hide-song") }) {
        acts.push(Action::Hide(t.clone(), !hidden));
    }
    // The artist Go to artist opens, or the one the song is hidden by.
    let artists = || t.artists.iter().filter_map(|a| Some((a.id.as_deref()?, a.name.as_str())));
    if let Some((id, name)) = artists().find(|(id, _)| artist_hidden(ui.ctx(), id)).or_else(|| artists().next()) {
        let hidden = artist_hidden(ui.ctx(), id);
        if menu_action(ui, Some(if hidden { icon::LIST_PLUS } else { icon::LIST_MINUS }), if hidden { crate::tr!("ui-unhide-artist") } else { crate::tr!("ui-hide-artist") }) {
            acts.push(Action::HideArtist { ids: vec![id.to_owned()], name: name.to_owned(), hide: !hidden });
        }
    }
    let (resp, picked) = menu_row_at(ui, Some(icon::LIST_PLUS), crate::tr!("ui-add-playlist"), false, None, false);
    add_to_playlist(ui, resp, picked, t, acts);
    if let Some(remove) = remove {
        let (label, act) = match remove {
            RemoveFrom::PageRow(i) => (crate::tr!("ui-remove-playlist"), Action::RemoveFromPlaylist(vec![*i])),
            RemoveFrom::Queued(row) => (crate::tr!("ui-remove-playlist"), Action::RemoveQueuedFromPlaylist(row.clone())),
            RemoveFrom::Recognized => (crate::tr!("ui-remove-recognized"), Action::RemoveRecognized(vec![t.id.clone()])),
        };
        if menu_action(ui, Some(icon::LIST_MINUS), label) {
            acts.push(act);
        }
    }
    // Only a song whose own row, signed in, carried YouTube Music's Save to library toggle
    // (an upload's and an episode's don't), or that a search sent signed out found while
    // signed in, whose toggle is looked up once it's saved.
    if let Some(saved) = super::saved::song(&t.id)
        && menu_action(ui, Some(icon::LIBRARY), if saved { crate::tr!("ui-remove-library") } else { crate::tr!("ui-save-library") })
    {
        acts.push(Action::SaveToLibrary(Target::Song(t.clone()), !saved));
    }
    // Only a song seen on Listen again, signed in, carried YouTube Music's pin toggle: the
    // entry follows the item wherever it is listed, as Save to library does.
    if let Some(pinned) = crate::ytm::speed_dial_song(&t.id)
        && menu_action(ui, Some(if pinned { icon::PIN_OFF } else { icon::PIN }), if pinned { crate::tr!("widget-unpin-speed-dial") } else { crate::tr!("widget-pin-speed-dial") })
    {
        acts.push(Action::SpeedDial(Target::Song(t.clone()), !pinned));
    }
    if menu_action(ui, None, crate::tr!("ui-copy-link")) {
        acts.push(Action::Share(Target::Song(t.clone())));
    }
    match crate::downloads::file_for(t) {
        Some(path) => {
            if menu_action(ui, Some(icon::FOLDER_OPEN), crate::tr!("widget-show-in-folder")) {
                crate::downloads::show_file(&path);
            }
            // A music video's row finds its song version's file, which is kept under the song's id.
            if crate::downloads::path(&t.id).is_some() && menu_action(ui, Some(icon::TRASH_2), crate::tr!("widget-delete-download")) {
                acts.push(Action::DeleteDownload(t.clone()));
            }
        }
        None => {
            if menu_action(ui, Some(icon::DOWNLOAD), crate::tr!("settings-download")) {
                acts.push(Action::Download(t.clone()));
            }
        }
    }
    menu_divider(ui);
    song_actions_rest(ui, t, album, queued, acts);
}

/// [`song_actions`]' first five as a row of icons, each named on hover, for a menu that
/// has to stay short: like (held to unlike, as the row is), dislike, add to playlist,
/// copy link, and download or show it in its folder.
pub fn song_action_icons(ui: &mut Ui, t: &Track, liked: bool, acts: &mut Vec<Action>) {
    let gap = 2.0;
    let w = ((ui.available_width() - 4.0 * gap) / 5.0).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let cell = |ui: &mut Ui, label: &str| {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 36.0), Sense::click());
            let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
            let m = crate::preset::active().app.menu_look;
            if resp.hovered() {
                ui.painter().rect_filled(r, theme::menu_row_radius(), theme::glass(m.hover));
            }
            let color = if resp.hovered() { theme::text() } else { theme::text_dim() };
            (r, resp, color)
        };
        let label = if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like-song") };
        let (r, resp, color) = cell(ui, label);
        let mut hint = false;
        let like = if liked {
            let gesture = super::ratings::like_gesture(ui, &resp, super::ratings::rating_id(t), true, None);
            super::ratings::unlike_heart(ui, r.center(), 16.0, 1.0, color, color, gesture.progress);
            if gesture.hint {
                super::ratings::unlike_hint(ui, &resp);
            }
            hint = gesture.hint;
            gesture.activate
        } else {
            icon_at(ui, r.center(), icon::HEART, 16.0, color);
            resp.clicked()
        };
        // The song itself, as the player's heart: it's for what's heard.
        super::ratings::likes_tip(&resp, &t.id, Some(label), hint);
        if like {
            acts.push(Action::Like(t.clone(), !liked));
            ui.close();
        }
        // Each closes the menu, as its row does.
        let icon = |ui: &mut Ui, glyph: char, label: &str| {
            let (r, resp, color) = cell(ui, label);
            let resp = resp.on_hover_text(label);
            icon_at(ui, r.center(), glyph, 16.0, color);
            let picked = resp.clicked();
            if picked {
                ui.close();
            }
            (resp, picked)
        };
        if icon(ui, icon::THUMBS_DOWN, crate::tr!("ui-dislike-song")).1 {
            acts.push(Action::Dislike(t.clone()));
        }
        let (resp, picked) = icon(ui, icon::LIST_PLUS, crate::tr!("ui-add-playlist"));
        add_to_playlist(ui, resp, picked, t, acts);
        if icon(ui, icon::LINK, crate::tr!("ui-copy-link")).1 {
            acts.push(Action::Share(Target::Song(t.clone())));
        }
        match crate::downloads::file_for(t) {
            Some(path) => {
                if icon(ui, icon::FOLDER_OPEN, crate::tr!("widget-show-in-folder")).1 {
                    crate::downloads::show_file(&path);
                }
            }
            None => {
                if icon(ui, icon::DOWNLOAD, crate::tr!("settings-download")).1 {
                    acts.push(Action::Download(t.clone()));
                }
            }
        }
    });
}

/// The album Go to album opens for `t`: its own, or the one `card` (a song card's) names.
/// Neither, and the menu has no Go to album.
pub(super) fn go_to_album(t: &Track, card: Option<&str>) -> Option<String> {
    t.album.as_ref().and_then(|a| a.id.clone()).or_else(|| card.map(str::to_owned))
}

/// The rest of [`song_actions`], past its first five: play next, queue, radio, and to
/// the album and artist. A song `queued` at that place in the queue moves up or comes
/// out instead of going in again.
pub fn song_actions_rest(ui: &mut Ui, t: &Track, album: Option<&str>, queued: Option<usize>, acts: &mut Vec<Action>) {
    if menu_action(ui, Some(icon::SKIP_FORWARD), crate::tr!("player-play-next")) {
        acts.push(match queued {
            Some(i) => Action::QueueNext(i),
            None => Action::PlayNext(t.clone(), None),
        });
    }
    match queued {
        Some(i) => {
            if menu_action(ui, Some(icon::LIST_MINUS), crate::tr!("ui-remove-queue")) {
                acts.push(Action::QueueRemove(i));
            }
        }
        None => {
            if menu_action(ui, Some(icon::LIST_MUSIC), crate::tr!("ui-add-queue")) {
                acts.push(Action::Enqueue(t.clone(), None));
            }
        }
    }
    if menu_action(ui, Some(icon::RADIO), crate::tr!("player-start-radio")) {
        acts.push(Action::Radio(t.clone()));
    }
    let album = go_to_album(t, album);
    if album.is_some() || t.first_artist_id().is_some() {
        menu_divider(ui);
    }
    if let Some(id) = album
        && menu_action(ui, Some(icon::DISC_3), crate::tr!("player-go-to-album"))
    {
        acts.push(Action::Open(Target::Album(id)));
    }
    if let Some(id) = t.first_artist_id()
        && menu_action(ui, Some(icon::USER), crate::tr!("player-go-to-artist")) {
            acts.push(Action::Open(Target::Artist(id.to_owned())));
        }
    if crate::jam::is_video_id(&t.id) && menu_action(ui, Some(icon::MUSIC), crate::tr!("ui-song-info")) {
        acts.push(Action::SongInfo(t.clone()));
    }
    if crate::ytm::upload_entity(&t.id).is_some() {
        menu_divider(ui);
        if menu_action(ui, Some(icon::TRASH_2), crate::tr!("dialog-delete-upload")) {
            acts.push(Action::DeleteUpload(t.clone()));
        }
    }
}

/// Soft drop shadow under a rounded rect (e.g. artwork).
pub fn soft_shadow(ui: &Ui, rect: Rect, radius: f32, blur: f32, alpha: f32) {
    shadow_dropped(ui, rect, radius, blur, alpha, (blur * 0.35) as i8);
}

/// [`soft_shadow`] exactly where `rect` is, for a caller that already moved it by the theme's own offset.
pub fn soft_shadow_placed(ui: &Ui, rect: Rect, radius: f32, blur: f32, alpha: f32) {
    shadow_dropped(ui, rect, radius, blur, alpha, 0);
}

/// A soft round shadow for a disc of any size, fading out over `blur` past its edge.
pub fn disc_shadow(ui: &Ui, center: Pos2, r: f32, blur: f32, alpha: f32) {
    const RINGS: usize = 8;
    const STEPS: usize = 120;
    let mut mesh = egui::Mesh::default();
    for ring in 0..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let fade = (1.0 - t) * (1.0 - t);
        for i in 0..STEPS {
            let (s, c) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(center + vec2(c, s) * (r - 4.0 + (blur + 4.0) * t), theme::shade(alpha * fade));
        }
    }
    let at = |ring: usize, i: usize| (ring * STEPS + i % STEPS) as u32;
    for ring in 0..RINGS {
        for i in 0..STEPS {
            mesh.add_triangle(at(ring, i), at(ring, i + 1), at(ring + 1, i));
            mesh.add_triangle(at(ring, i + 1), at(ring + 1, i + 1), at(ring + 1, i));
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn shadow_dropped(ui: &Ui, rect: Rect, radius: f32, blur: f32, alpha: f32, drop: i8) {
    let s = egui::epaint::Shadow { offset: [0, drop], blur: blur as u8, spread: 0, color: theme::shade(alpha) };
    ui.painter().add(s.as_shape(rect, CornerRadius::same(radius as u8)));
}

/// What's playing, published by the app each frame so cards can show a pause button
/// on the item that's playing.
#[derive(Clone, Default)]
pub struct NowPlaying {
    pub song: PlayingSong,
    pub source: Option<Target>,
    pub playing: bool,
}

impl NowPlaying {
    pub fn id() -> egui::Id {
        egui::Id::unique("now-playing")
    }
}

/// The song playing, as lists light it up: the current track and, while a stand-in plays
/// for it (its song version for a music video, or the other way round), the stand-in.
#[derive(Clone, Default)]
pub struct PlayingSong(pub [Option<String>; 2]);

impl PlayingSong {
    pub fn is(&self, id: &str) -> bool {
        self.0.iter().any(|s| s.as_deref() == Some(id))
    }
}

/// `Some(playing)` when `target` is what's loaded: the current song, or the album /
/// playlist / artist the queue came from.
pub fn active_state(ui: &Ui, target: &Target) -> Option<bool> {
    let np = ui.ctx().data(|d| d.get_temp::<NowPlaying>(NowPlaying::id()))?;
    let hit = match target {
        Target::Song(t) => np.song.is(&t.id),
        t => np.source.as_ref() == Some(t),
    };
    hit.then_some(np.playing)
}

/// Round button glyph: pause bars while `active` is playing, otherwise a play triangle.
pub fn play_pause_glyph(ui: &Ui, center: Pos2, r: f32, color: Color32, playing: bool) {
    if playing && super::vector::paint_hovered(ui, "pause", center, r * 2.7, color) {
        return;
    }
    if playing {
        for dx in [-0.45, 0.45] {
            let bar = Rect::from_center_size(center + vec2(dx * r, 0.0), vec2(r * 0.42, r * 1.7));
            ui.painter().rect_filled(bar, r * 0.1, color);
        }
    } else {
        play_triangle(ui, center, r, color);
    }
}

/// A play triangle `r` tall each way from `center`, with its centroid (not its box) there,
/// so in a round button it looks centred rather than leaning left.
pub fn play_triangle(ui: &Ui, center: Pos2, r: f32, color: Color32) {
    if super::vector::paint_hovered(ui, "play", center, r * 2.9, color) {
        return;
    }
    let pts = vec![
        center + vec2(-r * 0.6 + r / 15.0, -r),
        center + vec2(r + r / 15.0, 0.0),
        center + vec2(-r * 0.6 + r / 15.0, r),
    ];
    ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
}

pub fn pause_bars(ui: &Ui, center: Pos2, r: f32, color: Color32) {
    if super::vector::paint_hovered(ui, "pause", center, r * 2.7, color) {
        return;
    }
    for dx in [-r * 0.45, r * 0.45] {
        let bar = Rect::from_center_size(center + vec2(dx, 0.0), vec2(r * 0.42, r * 1.7));
        ui.painter().rect_filled(bar, 1.5, color);
    }
}

/// The playing row's bars: three rounded bars rising and falling at their own slow
/// pace, settling low when paused. They tell the frame pacing they're on screen, so
/// they move at a steady rate instead of the page's slower one.
pub fn equalizer(ui: &Ui, rect: Rect, time: f64, playing: bool, color: Color32) {
    let ctx = ui.ctx();
    let on = theme::anim_bool(ctx, ui.scope_id().with("eq"), playing, 0.35);
    if on > 0.0 {
        let frame = ctx.cumulative_frame_nr();
        ctx.data_mut(|d| d.insert_temp(equalizer_id(), frame));
    }
    equalizer_bars(ui, rect, time, on, color);
}

/// [`equalizer`] that leaves the frame pacing alone, for bars that only move along with
/// something else that does.
pub fn equalizer_along(ui: &Ui, rect: Rect, time: f64, playing: bool, color: Color32) {
    let on = theme::anim_bool(ui.ctx(), ui.scope_id().with("eq"), playing, 0.35);
    equalizer_bars(ui, rect, time, on, color);
}

/// The bars themselves, `on` from 0 (at rest) to 1 (moving).
fn equalizer_bars(ui: &Ui, rect: Rect, time: f64, on: f32, color: Color32) {
    let px = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * px).round() / px;
    let bar_w = snap((rect.width() * 0.22).max(2.0));
    let gap = snap(bar_w * 0.75);
    let total = bar_w * 3.0 + gap * 2.0;
    let left = snap(rect.center().x - total / 2.0);
    let t = time as f32;
    // Two slow waves per bar, so the motion doesn't visibly repeat.
    const WAVES: [(f32, f32, f32); 3] = [(4.1, 2.3, 0.0), (3.3, 5.2, 1.9), (4.7, 2.9, 3.7)];
    for (i, (a, b, off)) in WAVES.into_iter().enumerate() {
        let wave = 0.5 + 0.3 * (t * a + off).sin() + 0.2 * (t * b + off * 1.7).sin();
        let rest = [0.35, 0.6, 0.45][i];
        let amp = rest + (0.3 + 0.7 * wave.clamp(0.0, 1.0) - rest) * on;
        // The height stays fractional (and the rect unrounded): whole-pixel steps
        // read as stutter on bars this small.
        let h = (rect.height() * amp).max(bar_w);
        let x = left + i as f32 * (bar_w + gap);
        let bar = Rect::from_min_max(pos2(x, snap(rect.bottom()) - h), pos2(x + bar_w, snap(rect.bottom())));
        ui.painter().add(egui::epaint::RectShape::filled(bar, bar_w / 2.0, color).with_round_to_pixels(false));
    }
}

/// Last frame the playing bars were drawn on (frame pacing reads it).
pub fn equalizer_id() -> egui::Id {
    egui::Id::unique("equalizer_frame")
}

/// Whether the playing bars were on screen last frame.
pub fn equalizer_shown(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<u64>(equalizer_id())).is_some_and(|f| f + 1 >= now)
}

pub struct RowOpts {
    pub number: Option<usize>,
    /// Playlist position shown to the left of the cover (`(1-based index, total tracks)`).
    pub playlist_number: Option<(usize, usize)>,
    pub show_album: bool,
    /// Leave room for a plays column, whether or not this song has a count: set for a
    /// whole list, so its album and plays columns line up from row to row.
    pub plays_col: bool,
    /// A count shown in place of the song's own. For the row only: it doesn't travel with
    /// the song to the queue or a jam, as `Track::plays` does.
    pub plays: Option<u64>,
    /// The duration column's width, whether or not this song has one: set for a whole list
    /// (`list_dur_w`), so its album column lines up from row to row.
    pub dur_w: f32,
    pub current: bool,
    pub playing: bool,
    pub accent: Color32,
    pub time: f64,
    pub liked: bool,
    /// In the queue: who or what added the song, as shown ("Added by Sam").
    pub added: Option<String>,
    pub playlist: Option<std::sync::Arc<super::queue::PlaylistSource>>,
    /// Mark the `added` label with the Smart shuffle vector icon and accent color.
    pub smart_shuffle: bool,
    /// Choosing a match for the Spotify transfer: a click picks the song and its cover plays it.
    pub pick: bool,
    /// Selecting songs: a checkbox leads the row; `Some(true)` when this one is picked.
    pub selected: Option<bool>,
    /// Single-click highlight when Double-click to play is on (`Some(b)` when managed by
    /// `Selection`/`Picked`, `None` for non-selectable lists).
    pub focused: Option<bool>,
    /// The list its menu can take it out of.
    pub remove: Option<RemoveFrom>,
    /// The row's index in the queue: on hover, an × takes the duration's place to take it out.
    pub queue_remove: Option<usize>,
    /// On an album page, the song is by the album's own artists: its artist line would
    /// repeat the header on every row, so it's left out.
    pub album_artists: bool,
    /// The song playing, in another list than the queue's: a click plays it again from this one, so on hover it shows play, not the bars.
    pub replays: bool,
    pub hidden: bool,
    /// Settings › Appearance › Artist column in song lists: on a wide row, the artists in a
    /// column of their own instead of under the title.
    pub artist_col: bool,
}

/// Where a song row's text columns go, from the left of its text (`x`) over `avail` points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RowColumns {
    title_w: f32,
    artist_x: Option<f32>,
    album_x: Option<f32>,
    plays_x: Option<f32>,
}

/// A song row's columns. Narrow, everything is under the title. Wide, the album and plays
/// get columns of their own, and the artists too with `artist_col` (and a credit worth
/// showing): the title makes room for them. The plays column stays where it is either way.
fn row_columns(x: f32, avail: f32, show_album: bool, plays_col: bool, artist_col: bool) -> RowColumns {
    let wide = avail > 520.0;
    let at = |f: f32| Some(x + avail * f);
    if wide && artist_col {
        return RowColumns {
            title_w: avail * 0.32,
            artist_x: at(0.35),
            album_x: if show_album { at(0.6) } else { None },
            plays_x: if plays_col { at(0.82) } else { None },
        };
    }
    let (title_w, plays_x, album_x) = match (wide, show_album, plays_col) {
        (true, true, true) => (avail * 0.45, at(0.82), at(0.5)),
        (true, true, false) => (avail * 0.55, None, at(0.6)),
        (true, false, true) => (avail * 0.78, at(0.82), None),
        _ => (avail, None, None),
    };
    RowColumns { title_w, artist_x: None, album_x, plays_x }
}

/// The plays column's text, cut short before the heart and the length at `text_right`: a
/// long count ("986 млн прослушиваний") ran under the heart (#1034).
fn plays_galley(ui: &Ui, plays: &str, px: f32, text_right: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    galley(ui, plays, theme::regular(13.5), color, (text_right - px - 8.0).max(0.0))
}

/// A song row's height with the space to the next.
pub fn row_height(ui: &Ui) -> f32 {
    crate::preset::active().app.row_look.height + ui.spacing().item_spacing.y
}

/// A long list of song rows: only the ones on screen are built; the rest is empty space
/// of the same height. `row(ui, i)` draws row `i`, under an id of its own so its hover
/// and menu state don't jump to another song as the list scrolls.
pub fn visible_rows(ui: &mut Ui, n: usize, row: impl FnMut(&mut Ui, usize)) {
    visible_rows_gap(ui, n, 0, 0.0, row);
}

/// `visible_rows`, with `gap` of space under row `after`.
pub fn visible_rows_gap(ui: &mut Ui, n: usize, after: usize, gap: f32, mut row: impl FnMut(&mut Ui, usize)) {
    let h = row_height(ui);
    let top = ui.cursor().top();
    let clip = ui.clip_rect();
    let gap = if after < n { gap } else { 0.0 };
    // Rows past `after` sit `gap` lower.
    let below = (after + 1) as f32;
    let f = (clip.top() - top) / h;
    let first = if f < below { f.floor() } else { ((clip.top() - top - gap) / h).floor().max(below) };
    let first = (first.max(0.0) as usize).min(n);
    let last = ((((clip.bottom() - top) / h).ceil().max(0.0)) as usize + 1).clamp(first, n);
    // The gap is in what's skipped once its row is.
    ui.add_space(first as f32 * h + if first > after { gap } else { 0.0 });
    for i in first..last {
        ui.push_id(i, |ui| row(ui, i));
        if i == after && gap > 0.0 {
            ui.add_space(gap);
        }
    }
    ui.add_space((n - last) as f32 * h + if last <= after { gap } else { 0.0 });
}

fn double_click_id() -> egui::Id {
    egui::Id::unique("double-click-to-play")
}

fn double_click_highlight_id() -> egui::Id {
    egui::Id::unique("double-click-highlight")
}

/// Share Settings › Playback › Double-click to play songs with track rows.
pub fn set_double_click_to_play(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(double_click_id(), on));
}

fn scroll_to_song_id() -> egui::Id {
    egui::Id::unique("scroll-to-song")
}

/// Share a pending "scroll to playing song" target with lists and track rows.
pub fn set_scroll_to_song(ctx: &egui::Context, id: Option<&str>) {
    ctx.data_mut(|d| match id {
        Some(id) => {
            d.insert_temp(scroll_to_song_id(), id.to_owned());
        }
        None => {
            d.remove_temp::<String>(scroll_to_song_id());
        }
    });
}

/// Read the pending "scroll to playing song" id, if any.
pub fn scroll_to_song_target(ui: &Ui) -> Option<String> {
    ui.ctx().data(|d| d.get_temp::<String>(scroll_to_song_id()))
}

/// Whether the pending "scroll to playing song" target was consumed during this frame.
pub fn scroll_to_song_consumed(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<String>(scroll_to_song_id()).is_none())
}

/// Scroll a virtualized list (`visible_rows`) to row `index` and consume the pending target.
pub fn try_scroll_to_list_index(ui: &mut Ui, top: f32, index: usize) {
    ui.ctx().data_mut(|d| d.remove_temp::<String>(scroll_to_song_id()));
    let h = row_height(ui);
    let rect = Rect::from_min_size(pos2(ui.cursor().left(), top + index as f32 * h), vec2(ui.available_width(), h));
    ui.scroll_to_rect(rect, Some(egui::Align::Center));
}

/// If `track_id` matches the pending "scroll to playing song" target, scroll `rect` into
/// view and consume the target.
fn try_scroll_to_row(ui: &mut Ui, track_id: &str, rect: Rect) {
    if ui.ctx().data(|d| d.get_temp::<String>(scroll_to_song_id())).as_deref() == Some(track_id) {
        ui.ctx().data_mut(|d| d.remove_temp::<String>(scroll_to_song_id()));
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }
}

pub fn double_click_to_play(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<bool>(double_click_id())).unwrap_or(false)
}

/// Whether `resp` should play the track row. With Double-click to play on (unless `pick`
/// is choosing a song for another action): a double click, a single click on the cover's
/// play icon, or Enter or a screen reader's press on the row, as those have no second click.
/// Otherwise any click. The cover plays on its first click only: the second of a double one
/// would play the song again, which pauses it.
pub fn row_activated(ui: &Ui, resp: &Response, pick: bool) -> bool {
    if !pick && double_click_to_play(ui) {
        if on_play_icon(ui, resp) { !resp.double_clicked() } else { resp.double_clicked() || keyed(resp) }
    } else {
        resp.clicked()
    }
}

/// A click that came from the keyboard or a screen reader, not the mouse.
fn keyed(resp: &Response) -> bool {
    resp.clicked() && !resp.clicked_by(egui::PointerButton::Primary)
}

/// How a click picks a song row in a list that can pick songs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowPick {
    /// Highlight the row alone without entering bulk selection (plain click with
    /// Double-click to play on), anchoring Shift-click ranges and clearing any prior picks.
    Only,
    /// The row joins the picks, or leaves them (Ctrl-click, or any click while picking).
    Toggle,
    /// The rows from the last one picked to this one (Shift-click).
    Range,
}

/// What a click on a song row in a list that can pick songs does: a pick, play, or both
/// (a double click picks the row, then plays it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowClick {
    pub pick: Option<RowPick>,
    pub play: bool,
}

/// A click on a song row, as `row_click_does` reads it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Click {
    /// Clicked in any way: the mouse, Enter, or a screen reader.
    pub clicked: bool,
    /// Clicked with the mouse's main button.
    pub mouse: bool,
    pub double: bool,
    /// On the row's checkbox.
    pub on_box: bool,
    /// On the cover's (or track number's) play icon while not selecting.
    pub on_play: bool,
    pub command: bool,
    pub shift: bool,
}

/// What `resp`, a song row in a list that can pick songs, was clicked for. `selecting`:
/// some are picked or the Select button is on, which is `mode`; `pick`: choosing a song for
/// a transfer, where a click picks it for that.
pub fn row_click(ui: &Ui, resp: &Response, pick: bool, selecting: bool, mode: bool) -> RowClick {
    let mods = ui.input(|i| i.modifiers);
    // Only the mouse clicks the checkbox: Enter or a screen reader's press plays the row
    // wherever the pointer rests.
    let on_box = selecting && resp.clicked_by(egui::PointerButton::Primary) && on_checkbox(ui, resp);
    let on_play = !selecting && on_play_icon(ui, resp);
    let click = Click { clicked: resp.clicked(), mouse: resp.clicked_by(egui::PointerButton::Primary), double: resp.double_clicked(), on_box, on_play, command: mods.command, shift: mods.shift };
    row_click_does(click, !pick && double_click_to_play(ui), selecting, mode)
}

/// What `c` does on a song row: with Double-click to play (`double_to_play`), a plain
/// single click highlights the row without entering selection mode; a double click plays
/// the row, and clicking the cover's play icon plays on one click (its first click only:
/// a second play of the song playing pauses it). Ctrl-click, Shift-click, the checkbox,
/// and Select mode still pick songs. Without it, a click plays unless songs are being picked.
pub fn row_click_does(c: Click, double_to_play: bool, selecting: bool, mode: bool) -> RowClick {
    let plain = !c.command && !c.shift;
    // The checkbox takes the mouse's clicks only, not Enter or a double click's second click.
    let on_box = c.on_box && c.mouse && !(double_to_play && c.double);
    // Every click toggles a pick: in the Select button's mode, on the checkbox, or while
    // picking without Double-click to play.
    let toggles = selecting && (mode || on_box || !double_to_play);
    if c.clicked && (toggles || !plain) {
        return RowClick { pick: Some(if c.shift { RowPick::Range } else { RowPick::Toggle }), play: false };
    }
    if !plain {
        RowClick::default()
    } else if double_to_play {
        if c.on_play && !selecting {
            RowClick { pick: None, play: !c.double }
        } else if c.double || (c.clicked && !c.mouse) {
            RowClick { pick: None, play: true }
        } else {
            RowClick { pick: c.clicked.then_some(RowPick::Only), play: false }
        }
    } else {
        RowClick { pick: None, play: c.clicked && !selecting }
    }
}

/// Whether the pointer clicked the cover's (or track number's) play icon on `resp`.
fn on_play_icon(ui: &Ui, resp: &Response) -> bool {
    resp.clicked_by(egui::PointerButton::Primary)
        && ui.data(|d| d.get_temp::<bool>(resp.id.with("on-play"))).unwrap_or(false)
}

/// Whether the pointer is on a picking song row's checkbox, which leads the row.
fn on_checkbox(ui: &Ui, resp: &Response) -> bool {
    let look = &crate::preset::active().app;
    let in_queue = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("in-queue"))).unwrap_or(false);
    let pad = if in_queue { look.queue_look.pad.unwrap_or(look.row_look.pad) } else { look.row_look.pad };
    ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x < resp.rect.left() + pad + 30.0)
}

/// A song lasting this long or more shows "10:00:00", which needs a wider column.
const TEN_HOURS: u32 = 36_000;

/// A song row's duration column: room for "59:59" and "9:59:59", and a little more for a
/// length of ten hours or more ("10:00:00"), which would run into the like button.
pub(super) fn time_col_w(secs: u32) -> f32 {
    if secs >= TEN_HOURS { 64.0 } else { 52.0 }
}

/// Space for a song row's duration or the queue's `×` that takes its place: the list's
/// `dur_w` (see `list_dur_w`), and the usual room for the × in a list without durations.
fn row_duration_width(dur_w: f32, queue_remove: bool) -> f32 {
    if queue_remove { dur_w.max(time_col_w(0)) } else { dur_w }
}

fn live_pill_col_w(ui: &Ui, kind: crate::model::LiveKind) -> f32 {
    (live_pill_size(ui, kind, theme::bold(10.0)).x + 12.0).ceil()
}

fn list_dur_w_with<'a>(tracks: impl IntoIterator<Item = &'a Track>, badge_w: impl Fn(crate::model::LiveKind) -> f32) -> f32 {
    let mut w = 0.0_f32;
    let (mut saw_live, mut saw_station) = (false, false);
    for t in tracks {
        if let Some(d) = t.duration {
            w = w.max(time_col_w(d));
        }
        match t.live {
            Some(crate::model::LiveKind::Live) => saw_live = true,
            Some(crate::model::LiveKind::Station) => saw_station = true,
            None => {}
        }
    }
    if saw_live {
        w = w.max(badge_w(crate::model::LiveKind::Live));
    }
    if saw_station {
        w = w.max(badge_w(crate::model::LiveKind::Station));
    }
    w
}

/// A list's `RowOpts::dur_w`: room for its longest duration or live badge label, the same on
/// every row so its columns line up, and none when no song has one, so titles aren't cut off
/// by an empty gap after the like button (#1092).
pub fn list_dur_w<'a>(ui: &Ui, tracks: impl IntoIterator<Item = &'a Track>) -> f32 {
    list_dur_w_with(tracks, |kind| live_pill_col_w(ui, kind))
}

/// Song row: cover (or index), title, artists, album, duration. Click plays.
pub fn track_row(ui: &mut Ui, t: &Track, o: &RowOpts, acts: &mut Vec<Action>) -> Response {
    track_row_with_artist_links(ui, t, o, None, acts)
}

pub fn track_row_with_artist_links(ui: &mut Ui, t: &Track, o: &RowOpts, video_id: Option<&str>, acts: &mut Vec<Action>) -> Response {
    let in_queue;
    let rl = match ui.data(|d| d.get_temp::<bool>(egui::Id::unique("in-queue"))).filter(|on| *on).map(|_| crate::preset::active().app.queue_look) {
        Some(q) => {
            let base = &crate::preset::active().app.row_look;
            in_queue = crate::preset::RowLook { thumb_radius: q.thumb_radius.or(base.thumb_radius), radius: q.radius.unwrap_or(base.radius), pad: q.pad.unwrap_or(base.pad), hover_border: q.hover_border.unwrap_or(base.hover_border), image_zoom: q.image_zoom.unwrap_or(base.image_zoom), image_dim: q.image_dim.unwrap_or(base.image_dim), ..base.clone() };
            &in_queue
        }
        None => &crate::preset::active().app.row_look,
    };
    let (rect, base) = ui.allocate_exact_size(vec2(ui.available_width(), rl.height), Sense::hover());
    try_scroll_to_row(ui, &t.id, rect);
    if !ui.is_rect_visible(rect) {
        if o.number.is_none() {
            super::prefetch::cover(ui, rect, &t.thumbs, (rl.thumb_px * ui.ctx().pixels_per_point()) as u32, false);
        }
        return base;
    }
    // While dragging, only the drop place should show. Not from the press: the row's drag
    // grip counts as dragged from then, which hid a hover-only ⋮ before its click landed.
    let hovered = pointer_on(&base) && (ui.ctx().dragged_id().is_none() || !ui.input(|i| i.pointer.is_decidedly_dragging()));
    let like_on_hover = !o.pick && o.selected.is_none();
    let (rating, show_rating, dimmed) = super::ratings::row(ui, t, o.liked, hovered && like_on_hover);
    let rating = rating.filter(|r| show_rating && (*r != SongRating::Indifferent || like_on_hover));
    let opacity = if o.hidden { 0.45 } else if dimmed { 0.58 } else { 1.0 };
    let mut dur_w = row_duration_width(o.dur_w, o.queue_remove.is_some());
    if let Some(kind) = t.live {
        dur_w = dur_w.max(live_pill_col_w(ui, kind));
    }
    let rating_w = if show_rating { 28.0 } else { 0.0 };
    // Picking: the cover (left 54 px) plays, the rest of the row picks.
    let hit_left = if o.pick && o.number.is_none() { rect.left() + 54.0 } else { rect.left() };
    let hit_rect = Rect::from_min_max(pos2(hit_left, rect.top()), pos2(rect.right() - 42.0, rect.bottom()));
    let resp = named(ui.interact(hit_rect, base.id.with("play"), Sense::click()), &song_name(&t.title, t.explicit));
    // Keep the pointing-hand cursor during a press before a drag actually starts: the row's
    // drag grip (`Sense::DRAG`) steals `hovered()` on mouse-down, which otherwise flashes the
    // cursor back to the default arrow on click or right-click. Not on a song that can't play.
    if resp.enabled() && (resp.hovered() || (hovered && pointer_on(&resp))) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let dcp = !o.pick && o.selected.is_none() && double_click_to_play(ui);
    let focused_row = match o.focused {
        Some(on) => dcp && on,
        None => {
            let key = (ui.scope_id(), t.id.clone());
            if dcp && resp.clicked_by(egui::PointerButton::Primary) {
                let mods = ui.input(|i| i.modifiers);
                if resp.double_clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(double_click_highlight_id(), None::<(egui::Id, String)>));
                } else if !mods.command && !mods.shift {
                    ui.ctx().data_mut(|d| d.insert_temp(double_click_highlight_id(), Some(key.clone())));
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                ui.ctx().data_mut(|d| d.insert_temp(double_click_highlight_id(), None::<(egui::Id, String)>));
            }
            dcp && ui.ctx().data(|d| d.get_temp::<Option<(egui::Id, String)>>(double_click_highlight_id()).flatten()).as_ref() == Some(&key)
        }
    };
    let h = theme::anim_bool(ui.ctx(), base.id.with("h"), hovered, 0.15);
    // Grows or shrinks on the row's own place, the list around it staying put.
    let press = if resp.is_pointer_button_down_on() { crate::preset::active().app.controls.press_rows } else { 1.0 };
    let rect = if rl.hover_scale != 1.0 || press != 1.0 { Rect::from_center_size(rect.center(), rect.size() * (1.0 + (rl.hover_scale - 1.0) * h) * press) } else { rect };
    let rect = rect.translate(vec2(0.0, -rl.hover_lift * h));
    // What the title sits on, for the playing one's accent to stay readable on its fill. A
    // light page over art is the art under a white wash, gray 212 at its darkest
    // (shell::background), well below the theme's own background. A dark one is as bright as
    // its art shows.
    let sum = |c: Color32| c.r() as u16 + c.g() as u16 + c.b() as u16;
    let mut row_bg = if theme::light() { [theme::bg(), Color32::from_gray(212)].into_iter().min_by_key(|&c| sum(c)).unwrap_or_default() } else { theme::behind() };
    if h > 0.0 || o.current || focused_row {
        let a = if o.current {
            rl.current + 0.05 * h
        } else if focused_row {
            (rl.hover * h).max(0.10)
        } else {
            rl.hover * h
        };
        let fill = if o.current && !rl.current_color.is_empty() { theme::with_alpha(crate::preset::paint(&rl.current_color, o.accent), a) } else { theme::glass(a) };
        row_bg = theme::over(fill, row_bg);
        fill_rounded(ui, rect, rl.radius, fill);
        let outline = crate::preset::active().app.controls.ghost_outline.max(rl.hover_border);
        if outline > 0.0 && h > 0.0 {
            ui.painter().rect_stroke(rect, rl.radius, egui::Stroke::new(1.0, theme::glass(outline * h)), egui::StrokeKind::Inside);
        }
        if o.current && rl.current_bar > 0.0 {
            ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(rl.current_bar, rect.height())), rl.current_bar / 2.0, o.accent);
        }
    }
    if rl.separator > 0.0 {
        ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0, theme::glass(rl.separator)));
    }
    // While selecting, the cover only shows the song (clicks pick) and picked rows are tinted.
    let h = if o.selected.is_some() { 0.0 } else { h };
    // Alt held over it plays a bit of its hook (hook_preview): its bars show meanwhile.
    let previewing = super::hook_preview::row(ui, t, hovered && !o.current);
    let bars = (o.current && !(o.replays && h > 0.0)) || previewing;
    let bars_on = o.playing || previewing;
    if o.selected == Some(true) {
        ui.painter().rect_filled(rect, rl.radius, theme::with_alpha(o.accent, 0.14));
    }
    if o.pick {
        let p = theme::anim_bool(ui.ctx(), base.id.with("p"), resp.hovered(), 0.12);
        if p > 0.0 {
            ui.painter().rect_stroke(rect, rl.radius, egui::Stroke::new(1.5, theme::with_alpha(o.accent, p)), egui::StrokeKind::Inside);
        }
    }
    let mut x = rect.left() + rl.pad;
    let cy = rect.center().y;
    if let Some(on) = o.selected {
        checkbox(ui, base.id.with("pick"), pos2(x + 10.0, cy), on, resp.hovered(), resp.is_pointer_button_down_on());
        x += 30.0;
    }
    // The accent is deepened on light pages and lightened on dark ones, as far as it takes to
    // read on the playing row's fill: a pale one fell to 2:1 there, and a deep blue in the dark.
    let title_col = if dimmed || o.hidden {
        theme::with_alpha(theme::text_dim(), opacity)
    } else if o.current {
        if theme::light() { theme::deepen(o.accent, row_bg, 4.5) } else { theme::lighten(o.accent, row_bg, 4.5) }
    } else {
        theme::text()
    };
    if let Some((n, total)) = o.playlist_number {
        let digits = total.max(1).ilog10() as f32 + 1.0;
        let num_w = (digits * 8.0 + 4.0).max(20.0);
        let color = if o.current { title_col } else { theme::with_alpha(theme::text_dim(), opacity) };
        ui.painter().text(pos2(x + num_w, cy), Align2::RIGHT_CENTER, n.to_string(), theme::regular(13.0), color);
        x += num_w + 12.0;
    }
    let play_rect = if let Some(n) = o.number {
        let slot = Rect::from_center_size(pos2(x + 12.0, cy), vec2(24.0, 24.0));
        if bars {
            equalizer(ui, slot.shrink(4.0), o.time, bars_on, theme::with_alpha(o.accent, opacity));
        } else if h > 0.5 {
            play_triangle(ui, slot.center(), 6.0, theme::text());
        } else {
            ui.painter().text(slot.center(), Align2::CENTER_CENTER, n.to_string(), theme::regular(14.0), theme::with_alpha(theme::text_dim(), opacity));
        }
        x += 36.0;
        slot
    } else {
        let img = Rect::from_min_size(pos2(x, cy - rl.thumb_px / 2.0), Vec2::splat(rl.thumb_px));
        let tr = rl.thumb_radius.unwrap_or_else(theme::thumb_radius);
        paint_song_cover_zoomed(ui, img, t, tr, 1.0 + rl.image_zoom * h, (img.width() * ui.ctx().pixels_per_point()) as u32);
        if dimmed {
            ui.painter().rect_filled(img, tr, theme::panel(1.0 - opacity));
        }
        if o.pick {
            let play = named(ui.interact(img, base.id.with("cover"), Sense::click()), crate::tr!("ui-play")).on_hover_text(crate::tr!("ui-play")).on_hover_cursor(egui::CursorIcon::PointingHand);
            if play.clicked() {
                acts.push(Action::Play(vec![t.clone()], 0));
            }
        }
        if bars {
            ui.painter().rect_filled(img, tr, theme::shade(0.45));
            equalizer(ui, img.shrink(10.0), o.time, bars_on, Color32::WHITE);
        } else if h > 0.0 {
            ui.painter().rect_filled(img, tr, theme::shade(rl.image_dim * h));
            play_triangle(ui, img.center(), 7.0, theme::with_alpha(Color32::WHITE, h));
        }
        x += rl.thumb_px + 14.0;
        img
    };
    if resp.clicked_by(egui::PointerButton::Primary) {
        let on_play = o.selected.is_none()
            && !o.pick
            && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| play_rect.contains(p));
        ui.data_mut(|d| d.insert_temp(resp.id.with("on-play"), on_play));
    }
    let right = rect.right() - 41.0 - rl.pad;
    let dim = theme::with_alpha(theme::text_dim(), rl.byline_alpha * opacity);
    let text_right = right - dur_w - rating_w;
    let avail = text_right - x;
    // An album's own artists are left out, so those rows keep the usual columns.
    let RowColumns { title_w, artist_x, album_x, plays_x } = row_columns(x, avail, o.show_album, o.plays_col, o.artist_col && !o.album_artists);
    let plays = o.plays.or(t.plays).map(|n| crate::tr!("status-plays", count = n, shown = crate::i18n::count(n)));
    let artists = if o.album_artists || artist_x.is_some() { String::new() } else { t.artist_line() };
    let sub = match (&plays, plays_x) {
        (Some(p), None) if artists.is_empty() => Some(p.clone()),
        (Some(p), None) => Some(format!("{artists} \u{2022} {p}")),
        _ => (!artists.is_empty()).then_some(artists),
    };
    // Who added it first: in a narrow queue the end of the line is cut off.
    let sub = match (sub, &o.added) {
        (Some(s), Some(by)) if !s.is_empty() => Some(format!("{by} • {s}")),
        (_, Some(by)) => Some(by.clone()),
        (sub, _) => sub,
    };
    let sub = sub.or_else(|| o.playlist.as_ref().map(|_| String::new()));
    let title_y = if sub.is_some() { cy - 18.0 } else { cy - 9.0 };
    // A downloaded song is marked at the start of its second line (of its only one, with none).
    let marked = crate::downloads::is_listed(t);
    let mark_w = if marked { DOWNLOAD_MARK_W } else { 0.0 };
    let (title_x, title_room) = if sub.is_none() { (x + mark_w, title_w - mark_w) } else { (x, title_w) };
    if marked {
        download_mark(ui, x, if sub.is_some() { cy + 10.0 } else { cy }, opacity);
    }
    title_at(ui, pos2(title_x, title_y), &t.title, t.explicit, theme::semibold(14.5), title_col, title_room);
    if let Some(sub) = &sub {
        // Left out, the artists aren't linked either: "M" would find the M of "1M plays".
        let links = if o.album_artists { &[][..] } else { &t.artists[..] };
        if let Some(source) = &o.playlist {
            let start = x + mark_w;
            icon_at(ui, pos2(start + 6.0, cy + 10.0), icon::LIST_MUSIC, 12.0, dim);
            let pos = pos2(start + 16.0, cy + 2.0);
            let room = (x + title_w - pos.x).max(0.0);
            let width = if sub.is_empty() { room } else { room * 0.55 };
            let (r, cut) = text_at_elided(ui, pos, &source.title, theme::regular(13.0), dim, width);
            let hit = Rect::from_min_max(pos2(start, r.top()), r.max);
            let link = named(ui.interact(hit, base.id.with("queue-playlist"), Sense::click()), &source.title)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if link.hovered() {
                ui.painter().hline(r.x_range(), r.bottom(), egui::Stroke::new(1.0, dim));
            }
            if link.clicked() {
                acts.push(Action::Open(Target::Playlist(source.id.clone())));
            }
            if cut {
                link.on_hover_text(&source.title);
            }
            if !sub.is_empty() && room - r.width() > 16.0 {
                artist_text(ui, pos2(r.right(), pos.y), &format!(" • {sub}"), links, video_id, theme::regular(13.0), dim, room - r.width(), acts);
            }
        } else if o.smart_shuffle
            && let Some(label) = o.added.as_deref()
        {
            let icon_size = 12.5;
            let icon_gap = 4.0;
            let icon_x = x + mark_w + icon_size / 2.0;
            super::vector::lucide(ui, super::vector::SMART_SHUFFLE, pos2(icon_x, cy + 10.0), icon_size, o.accent);
            let text_x = x + mark_w + icon_size + icon_gap;
            let room = (title_w - mark_w - icon_size - icon_gap).max(0.0);
            let font = theme::regular(13.0);
            let label_g = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), o.accent);
            ui.painter().galley(pos2(text_x, cy + 2.0), label_g.clone(), o.accent);
            if let Some(rest) = sub.strip_prefix(label)
                && !rest.is_empty()
            {
                let rest_x = text_x + label_g.size().x;
                let rest_room = (room - label_g.size().x).max(0.0);
                artist_text(ui, pos2(rest_x, cy + 2.0), rest, links, video_id, font, dim, rest_room, acts);
            }
        } else {
            artist_text(ui, pos2(x + mark_w, cy + 2.0), sub, links, video_id, theme::regular(13.0), dim, title_w - mark_w, acts);
        }
    }
    if let Some(ax) = artist_x {
        // Its own column: the names still link, and it stops before the next column.
        let room = album_x.or(plays_x).unwrap_or(text_right) - ax - 10.0;
        artist_text(ui, pos2(ax, cy - 8.0), &t.artist_line(), &t.artists, video_id, theme::regular(13.0), dim, room, acts);
    }
    if let (Some(px), Some(p)) = (plays_x, &plays) {
        let g = plays_galley(ui, p, px, text_right, dim);
        let pr = Rect::from_min_size(pos2(px, cy - g.size().y / 2.0), g.size());
        ui.painter().galley(pr.min, g.clone(), dim);
        tip_if_elided(ui, pr, &g, p);
    }
    if let (Some(ax), Some(album)) = (album_x, &t.album) {
        let w = plays_x.unwrap_or(text_right) - ax - 10.0;
        let album_color = theme::with_alpha(theme::text_dim(), opacity);
        let g = galley(ui, &album.name, theme::regular(13.5), album_color, w);
        let ar = Rect::from_min_size(pos2(ax, cy - 9.0), g.size());
        ui.painter().galley(ar.min, g.clone(), album_color);
        // Album name opens the album, like the artist names.
        if let Some(id) = &album.id {
            let r = named(ui.interact(ar, resp.id.with("album"), Sense::click()), &album.name);
            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.hovered() {
                ui.painter().hline(ar.x_range(), ar.bottom() - 1.0, egui::Stroke::new(1.0, album_color));
            }
            if r.clicked() {
                acts.push(Action::Open(Target::Album(id.clone())));
            }
        }
        tip_if_elided(ui, ar, &g, &album.name);
    }
    if let Some(rating) = rating {
        let label = match rating {
            SongRating::Like => crate::tr!("ui-unlike"),
            SongRating::Dislike => crate::tr!("ui-remove-dislike"),
            SongRating::Indifferent => crate::tr!("ui-like-song"),
        };
        let slot = Rect::from_center_size(pos2(text_right + rating_w / 2.0, cy), Vec2::splat(26.0));
        let button = named(ui.interact(slot, base.id.with(("rating", label)), Sense::click()), label)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let gesture = super::ratings::like_gesture(ui, &button, super::ratings::rating_id(t), rating == SongRating::Like, None);
        let highlighted = button.hovered() || button.has_focus();
        if rating != SongRating::Indifferent || hovered || button.has_focus() {
            if rating == SongRating::Dislike {
                if highlighted && theme::light() {
                    ui.painter().circle_filled(slot.center(), 11.0, theme::shade(0.68));
                }
                super::vector::dislike(ui, slot.center(), 14.0, true, if highlighted { Color32::WHITE } else { dim });
            } else {
                // The heart itself shows the pointer's on it: an empty one fills grey, as a
                // ring of colour round it looked like part of the row (#505).
                let ink = if !highlighted { dim } else if theme::light() { theme::text() } else { Color32::WHITE };
                if rating == SongRating::Like {
                    super::ratings::unlike_heart(ui, slot.center(), 14.0, 1.0, ink, ink, gesture.progress);
                } else {
                    // The pointer only: keyboard focus has its ring, and a filled heart would read as liked.
                    let filled = if button.hovered() { 1.0 } else { 0.0 };
                    heart_as(ui, slot.center(), 14.0, filled, ink, theme::text_dim(), false);
                }
            }
            focus_ring(ui, &button, slot, 13.0);
        }
        if gesture.hint {
            super::ratings::unlike_hint(ui, &button);
        }
        if rating == SongRating::Dislike {
            button.clone().on_hover_text(label);
        } else {
            let label = (rating == SongRating::Indifferent).then_some(label);
            super::ratings::likes_tip(&button, super::ratings::rating_id(t), label, gesture.hint);
        }
        if gesture.activate {
            acts.push(match rating {
                SongRating::Like => Action::RemoveLike(super::ratings::rated_track(t)),
                SongRating::Dislike => Action::RemoveDislike(super::ratings::rating_id(t).to_owned()),
                SongRating::Indifferent => Action::Like(super::ratings::rated_track(t), true),
            });
        }
    }
    // Not `hovered`: the queue's drag grip counts as dragged from the press, which would hide
    // the × before the click lands. The queue leaves it out once a drag has really started.
    match o.queue_remove.filter(|_| pointer_on(&base)) {
        Some(i) => {
            let x = Rect::from_center_size(pos2(right - 14.0, cy), Vec2::splat(28.0));
            let xr = named(ui.interact(x, base.id.with("rm"), Sense::click()), crate::tr!("ui-remove-queue")).on_hover_cursor(egui::CursorIcon::PointingHand);
            if xr.hovered() {
                ui.painter().circle_filled(x.center(), 14.0, theme::glass(0.16));
            }
            icon_at(ui, x.center(), icon::X, 15.0, if xr.hovered() { theme::text() } else { theme::text_dim() });
            if xr.clicked() {
                acts.push(Action::QueueRemove(i));
            }
        }
        None => {
            if let Some(kind) = t.live {
                live_pill_at(ui, pos2(right, cy), Align2::RIGHT_CENTER, kind, theme::bold(10.0));
            } else if let Some(d) = t.duration {
                digits_at(ui, pos2(right, cy), &super::fmt_time(d), theme::regular(13.0), dim);
            }
        }
    }
    let more_rect = Rect::from_center_size(pos2(rect.right() - 20.0, cy), Vec2::splat(30.0));
    // Hidden at rest in some themes, not gone: it's there on hover, and right click opens the same menu.
    let more_id = base.id.with("more");
    let open_id = more_id.with("open");
    if !rl.hover_menu || hovered || ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false)) {
        let more = more_button(ui, more_rect, more_id, crate::tr!("ui-song-options"));
        menu_popup(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| song_menu(ui, t, None, o.liked, o.remove.as_ref(), o.queue_remove, acts));
        if rl.hover_menu {
            let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&more));
            ui.data_mut(|d| d.insert_temp(open_id, open));
        }
    }
    // Right-click anywhere on the row opens the same menu.
    context_popup(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| song_menu(ui, t, None, o.liked, o.remove.as_ref(), o.queue_remove, acts));
    resp
}

/// A time ending at `right`, in even-width digits when the theme has them.
pub fn digits_at(ui: &Ui, right: Pos2, s: &str, font: egui::FontId, color: Color32) -> Rect {
    if !crate::preset::active().app.tabular_digits {
        return ui.painter().text(right, Align2::RIGHT_CENTER, s, font, color);
    }
    time_at(ui, right, Align2::RIGHT_CENTER, s, font, color)
}

/// `s` with every digit centred in a cell as wide as the widest digit, so a running time
/// keeps its width and doesn't shuffle sideways each second (egui can't ask the font for
/// its tabular figures). Everything else keeps its own width.
pub fn time_galley(ui: &Ui, s: &str, font: egui::FontId, color: Color32) -> std::sync::Arc<egui::Galley> {
    use egui::text::{LayoutJob, TextFormat};
    // The exact advance, not the galley's rounded-out size.
    let advance = |g: &egui::Galley| g.rows.first().map_or(0.0, |r| r.row.size.x);
    let width_of = |c: char| advance(&ui.painter().layout_no_wrap(c.to_string(), font.clone(), color));
    let widths: [f32; 10] = std::array::from_fn(|d| width_of(char::from(b'0' + d as u8)));
    let cell = widths.iter().copied().fold(0.0, f32::max);
    let format = TextFormat::simple(font.clone(), color);
    let mut job = LayoutJob::default();
    // The space each digit leaves after itself, given to whatever comes next.
    let mut carry = 0.0;
    // What the whole should measure: the same for every time of the same shape.
    let mut target = 0.0;
    let mut buf = [0u8; 4];
    for c in s.chars() {
        let pad = c.to_digit(10).map_or(0.0, |d| cell - widths[d as usize]);
        target += if c.is_ascii_digit() { cell } else { width_of(c) };
        job.append(c.encode_utf8(&mut buf), carry + pad / 2.0, format.clone());
        carry = pad / 2.0;
    }
    // The last digit's trailing half, so the width doesn't hang on which digit ends it.
    job.append("", carry, format);
    let g = ui.fonts_mut(|f| f.layout_job(job.clone()));
    // Glyph advances are snapped, so the sum can be a hair off: make it up at the end.
    let off = target - advance(&g);
    if off.abs() < 1e-3 {
        return g;
    }
    if let Some(last) = job.sections.last_mut() {
        last.leading_space = (last.leading_space + off).max(0.0);
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// A running time `g` painted at `at` that's a button too (on `hit`): a click swaps the
/// song's length for the time left and back (`left`). Its own target, over the player
/// bar's click for now playing; brighter while hovered or focused.
pub fn time_toggle(ui: &Ui, hit: Rect, at: Pos2, g: std::sync::Arc<egui::Galley>, [rest, hover]: [Color32; 2], left: &mut bool) {
    let name = if *left { tr!("player-time-show-length", time = g.text()) } else { tr!("player-time-show-left", time = g.text()) };
    let resp = named(ui.interact(hit, ui.scope_id().with("time-toggle"), Sense::click()), &name).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        *left = !*left;
    }
    let ring = Rect::from_min_size(at, g.size()).expand(2.0);
    focus_ring(ui, &resp, ring, 4.0);
    // Themes without a focus ring still show where focus is, white text over video included.
    if resp.has_focus() && crate::preset::active().app.controls.focus.is_none() {
        ui.painter().rect_stroke(ring, 4.0, egui::Stroke::new(1.0, hover), egui::StrokeKind::Outside);
    }
    let lit = resp.hovered() || resp.has_focus();
    ui.painter().galley_with_override_text_color(at, g, if lit { hover } else { rest });
}

/// `rect` (a seek bar's time tip) moved as needed to stay 2 px inside the window.
pub fn keep_in_window(ui: &Ui, rect: Rect) -> Rect {
    let win = ui.ctx().content_rect().shrink(2.0);
    let shift = (win.min - rect.min).max(egui::Vec2::ZERO) + (win.max - rect.max).min(egui::Vec2::ZERO);
    rect.translate(shift)
}

/// [`time_galley`] painted with `align` at `pos`, as `Painter::text` would.
pub fn time_at(ui: &Ui, pos: Pos2, align: Align2, s: &str, font: egui::FontId, color: Color32) -> Rect {
    let g = time_galley(ui, s, font, color);
    let rect = align.anchor_size(pos, g.size());
    ui.painter().galley(rect.min, g, color);
    rect
}

fn live_label(kind: crate::model::LiveKind) -> &'static str {
    match kind {
        crate::model::LiveKind::Live => tr!("player-live"),
        crate::model::LiveKind::Station => tr!("player-station"),
    }
}

/// Size of the `● LIVE` / `● STATION` indicator drawn by [`live_badge_at`].
pub fn live_badge_size(ui: &Ui, kind: crate::model::LiveKind, font: egui::FontId) -> Vec2 {
    let dot_r = (font.size * 0.24).clamp(2.5, 4.0);
    let gap = (font.size * 0.38).clamp(4.0, 6.0);
    let g = ui.painter().layout_no_wrap(live_label(kind).to_owned(), font, Color32::PLACEHOLDER);
    vec2(dot_r * 2.0 + gap + g.size().x, g.size().y.max(dot_r * 2.0))
}

/// A compact `● LIVE` or `● STATION` indicator anchored at `pos` with `align`.
pub fn live_badge_at(ui: &Ui, pos: Pos2, align: Align2, kind: crate::model::LiveKind, font: egui::FontId, color: Color32) -> Rect {
    let dot_r = (font.size * 0.24).clamp(2.5, 4.0);
    let gap = (font.size * 0.38).clamp(4.0, 6.0);
    let g = ui.painter().layout_no_wrap(live_label(kind).to_owned(), font, color);
    let size = vec2(dot_r * 2.0 + gap + g.size().x, g.size().y.max(dot_r * 2.0));
    let rect = align.anchor_size(pos, size);
    let dot = pos2(rect.left() + dot_r, rect.center().y);
    ui.painter().circle_filled(dot, dot_r, theme::RED);
    ui.painter().galley(pos2(rect.left() + dot_r * 2.0 + gap, rect.center().y - g.size().y / 2.0), g, color);
    rect
}

const LIVE_PILL_PAD: Vec2 = vec2(5.0, 2.0);

/// Size of the red `LIVE` or `STATION` box badge drawn by [`live_pill_at`].
pub fn live_pill_size(ui: &Ui, kind: crate::model::LiveKind, font: egui::FontId) -> Vec2 {
    let g = ui.painter().layout_no_wrap(live_label(kind).to_owned(), font, Color32::PLACEHOLDER);
    g.size() + LIVE_PILL_PAD * 2.0
}

/// A red `LIVE` or `STATION` box badge for search rows, cards, and queue entries.
pub fn live_pill_at(ui: &Ui, pos: Pos2, align: Align2, kind: crate::model::LiveKind, font: egui::FontId) -> Rect {
    let g = ui.painter().layout_no_wrap(live_label(kind).to_owned(), font, Color32::WHITE);
    let rect = align.anchor_size(pos, g.size() + LIVE_PILL_PAD * 2.0);
    ui.painter().rect_filled(rect, 3.0, theme::RED);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
    rect
}

/// The round 20 px tick box centered on `c`: the accent with a tick when on, an outline when
/// off. `id` keys its animation; `hover` and `press` are its row's or label's.
fn checkbox(ui: &Ui, id: egui::Id, c: Pos2, on: bool, hover: bool, press: bool) {
    let ctx = ui.ctx();
    let t = theme::anim_bool_linear(ctx, id.with("on"), on, 0.3);
    let h = theme::anim_bool(ctx, id.with("h"), hover, 0.12);
    let p = theme::anim_bool(ctx, id.with("p"), press, 0.08);
    let accent = ctx.data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    // The fill comes first and the tick draws in after it; going off, the other way round.
    let fill = theme::ease_out(t / 0.6);
    let tick = theme::ease_out((t - 0.3) / 0.7);
    // Going on, it swells a little past its size; pressed, it gives.
    let pop = if on { 0.14 * (t * std::f32::consts::PI).sin() } else { 0.0 };
    let r = 10.0 * (1.0 + pop - 0.1 * p);
    let painter = ui.painter();
    if fill < 1.0 {
        painter.circle_filled(c, r, theme::glass(0.06 * h * (1.0 - fill)));
        let line = theme::lerp_color(theme::text_dim(), theme::text(), h);
        painter.circle_stroke(c, r - 0.75, egui::Stroke::new(1.5, theme::with_alpha(line, 1.0 - fill)));
    }
    if fill > 0.0 {
        painter.circle_filled(c, r, theme::with_alpha(accent, fill));
    }
    if tick > 0.0 {
        // On a pale accent a white tick would vanish into it.
        let ink = if theme::luma(accent) > 160.0 { Color32::from_gray(20) } else { Color32::WHITE };
        let s = r / 10.0;
        let [a, b, e] = [vec2(-4.0, 0.3), vec2(-1.3, 3.0), vec2(4.0, -3.0)].map(|v| c + v * s);
        let (l1, l2) = ((b - a).length(), (e - b).length());
        let d = tick * (l1 + l2);
        let points = if d <= l1 { vec![a, a + (b - a) * (d / l1)] } else { vec![a, b, b + (e - b) * ((d - l1) / l2)] };
        let w = 2.2 * s;
        for end in [points[0], points[points.len() - 1]] {
            painter.circle_filled(end, w / 2.0, ink);
        }
        painter.add(egui::Shape::line(points, egui::Stroke::new(w, ink)));
    }
}

/// A [`checkbox`] and its label beside it, all of it one click: Autoplay in Up next. A long
/// label wraps, the box staying by its first line.
pub fn check(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let gap = 10.0;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = ui.painter().layout(text.to_owned(), font, Color32::PLACEHOLDER, (ui.available_width() - 20.0 - gap).max(40.0));
    let (rect, mut resp) = ui.allocate_exact_size(vec2(20.0 + gap + galley.size().x, galley.size().y.max(22.0)), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), value, text));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let first = galley.rows.first().map_or(galley.size().y, |r| r.rect().height());
    let top = rect.top() + ((rect.height() - galley.size().y) / 2.0).max(0.0);
    checkbox(ui, resp.id, pos2(rect.left() + 10.0, top + first / 2.0), value, resp.hovered(), resp.is_pointer_button_down_on());
    let h = theme::anim_bool(ui.ctx(), resp.id.with("label"), resp.hovered(), 0.12);
    ui.painter().galley(pos2(rect.left() + 20.0 + gap, top), galley, theme::lerp_color(theme::text_dim(), theme::text(), h));
    resp
}

/// Section header with optional strapline/avatar and ‹ › scroll arrows, which of them have
/// somewhere to go ([`shelf_arrows`]). One that doesn't is dimmed, so the other keeps its
/// place under the pointer; with neither, both are hidden.
/// Returns (scroll left, scroll right) clicks.
pub fn shelf_header(ui: &mut Ui, title: &str, strap: Option<&str>, strap_thumb: Option<&str>, arrows: Option<(bool, bool)>) -> (bool, bool) {
    shelf_header_menu(ui, title, strap, strap_thumb, arrows, None)
}

/// [`shelf_header`] with a ⋮ at its end when `hide` is given, whose menu hides the section
/// (sets `hide`).
pub fn shelf_header_menu(ui: &mut Ui, title: &str, strap: Option<&str>, strap_thumb: Option<&str>, arrows: Option<(bool, bool)>, hide: Option<&mut bool>) -> (bool, bool) {
    shelf_header_action(ui, title, strap, strap_thumb, arrows, None, hide).0
}

/// [`shelf_header`] with a labelled action at its end, such as History on the Listen again
/// shelf, and the ⋮ when `hide` is given. Returns the arrow clicks and whether the action
/// was clicked.
pub fn shelf_header_action(ui: &mut Ui, title: &str, strap: Option<&str>, strap_thumb: Option<&str>, arrows: Option<(bool, bool)>, action: Option<&str>, hide: Option<&mut bool>) -> ((bool, bool), bool) {
    let (res, clicked) = shelf_header_buttons(ui, title, strap, strap_thumb, arrows, action.map(HeaderButton::new).as_slice(), hide);
    (res, clicked.is_some())
}

/// A button in a shelf's heading.
pub struct HeaderButton<'a> {
    pub label: &'a str,
    pub glyph: Option<char>,
    pub hint: Option<&'a str>,
    pub enabled: bool,
}

impl<'a> HeaderButton<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label, glyph: None, hint: None, enabled: true }
    }
}

/// [`shelf_header`] with `buttons` left of the arrows, in order, and the ⋮ when `hide` is
/// given. Where the title wouldn't fit on one line beside them, those with an icon show only
/// that. Returns the arrow clicks and which button was clicked.
pub fn shelf_header_buttons(ui: &mut Ui, title: &str, strap: Option<&str>, strap_thumb: Option<&str>, arrows: Option<(bool, bool)>, buttons: &[HeaderButton], hide: Option<&mut bool>) -> ((bool, bool), Option<usize>) {
    let mut res = (false, false);
    let mut clicked = None;
    let look = &crate::preset::active().app;
    // With nowhere to scroll, the arrows leave the edge to the buttons.
    let arrows = arrows.filter(|&(left, right)| left || right || buttons.is_empty());
    ui.add_space(26.0);
    ui.horizontal(|ui| {
        if let Some(url) = strap_thumb {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 20.0, theme::glass(0.1));
            if crate::covers::hidden() {
                cover_note(ui, r);
            } else {
                paint_remote(ui, url, r, 20.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            ui.add_space(4.0);
        }
        // The buttons' room is kept free, so a long title wraps before it: 34 per icon
        // button, plus the pills' own widths.
        let icons = 2 * usize::from(arrows.is_some()) + usize::from(hide.is_some());
        let mut room = icons as f32 * (34.0 + ui.spacing().item_spacing.x);
        room += buttons.iter().map(|b| pill_width(ui, b.label, b.glyph) + ui.spacing().item_spacing.x).sum::<f32>();
        let heading = egui::RichText::new(title).font(theme::weighted(look.heading_weight, look.heading_px)).extra_letter_spacing(look.heading_tracking_em * look.heading_px).color(theme::text());
        let icon_only = buttons.iter().any(|b| b.glyph.is_some())
            && egui::WidgetText::from(heading.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x > ui.available_width() - room;
        if icon_only {
            room -= buttons.iter().filter(|b| b.glyph.is_some()).map(|b| pill_width(ui, b.label, b.glyph) - 38.0).sum::<f32>();
        }
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - room).max(40.0));
            if let Some(s) = strap {
                ui.label(egui::RichText::new(s.to_uppercase()).font(theme::semibold(12.0)).color(theme::with_alpha(theme::text_dim(), look.strap_alpha)));
            }
            ui.label(heading);
        });
        if arrows.is_some() || !buttons.is_empty() || hide.is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(hide) = hide {
                    // Keyed by the title, so a menu left open closes when a refreshed Home puts
                    // another section here, rather than hiding that one.
                    ui.push_id(("shelf-menu", title), |ui| {
                        let more = icon_button(ui, icon::ELLIPSIS_VERTICAL, 18.0, &crate::tr!("home-section-options", title = title), false);
                        menu_popup(&more).show(|ui| {
                            menu_body(ui, 200.0);
                            if menu_action(ui, Some(icon::X), crate::tr!("home-hide-section")) {
                                *hide = true;
                                ui.close();
                            }
                        });
                    });
                }
                if let Some((left, right)) = arrows {
                    ui.scope(|ui| {
                        if !left && !right {
                            // They keep their room, or the page would shift as they come and go.
                            ui.set_invisible();
                        }
                        let turn = crate::preset::active().app.controls.arrow_hover;
                        let mut arrow = |on, glyph, name: &str| ui.add_enabled_ui(on, |ui| icon_button_turning(ui, glyph, 18.0, name, false, turn)).inner.clicked();
                        res.1 = arrow(right, icon::CHEVRON_RIGHT, &crate::tr!("ui-scroll-right", title = title));
                        res.0 = arrow(left, icon::CHEVRON_LEFT, &crate::tr!("ui-scroll-left", title = title));
                    });
                }
                // Left of the arrows, so they and the menu line up with every other shelf's.
                for (i, b) in buttons.iter().enumerate().rev() {
                    let labelled = b.glyph.is_none() || !icon_only;
                    let mut resp = ui.add_enabled_ui(b.enabled, |ui| pill_button(ui, b.label, b.glyph, None, false, labelled, None, 0.0).0).inner;
                    if let Some(hint) = b.hint.or((!labelled).then_some(b.label)) {
                        resp = resp.on_hover_text(hint);
                    }
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
            });
        }
    });
    ui.add_space(12.0);
    (res, clicked)
}

fn shelf_offset_target(stops: &[f32], from: f32, nudge: i32) -> f32 {
    if nudge > 0 {
        stops.iter().copied().find(|&s| s > from + 0.5).unwrap_or(*stops.last().unwrap())
    } else {
        stops.iter().copied().rev().find(|&s| s < from - 0.5).unwrap_or(stops[0])
    }
}

/// The most of a shelf's edge its cards fade out over, in points.
const EDGE_FADE: f32 = 88.0;

struct ShelfLayout {
    /// Where each card starts.
    xs: Vec<f32>,
    /// Where the arrows stop: at the first card not whole on the page before, and last with
    /// the last card against the right edge.
    stops: Vec<f32>,
    /// At each stop, the room left of the first whole card and right of the last one, where
    /// the next card peeks in.
    rooms: Vec<[f32; 2]>,
    content_width: f32,
}

fn shelf_layout(widths: &[f32], gap: f32, full: f32) -> ShelfLayout {
    let mut xs = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for &w in widths {
        xs.push(x);
        x += w + gap;
    }
    let content_width = (x - gap).max(0.0);
    // The nudge keeps cards sized to fit exactly (Quick picks) from scrolling by a rounding error.
    let last = if content_width - full > 0.5 { content_width - full } else { 0.0 };
    let (mut stops, mut rooms) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < xs.len() && xs[i] < last - 0.5 {
        let mut j = i + 1;
        while j < xs.len() && xs[j] + widths[j] <= xs[i] + full + 0.5 {
            j += 1;
        }
        stops.push(xs[i]);
        rooms.push([0.0, (xs[i] + full - xs[j - 1] - widths[j - 1]).max(0.0)]);
        i = j;
    }
    stops.push(last);
    let whole = xs.iter().find(|&&x| x >= last - 0.5);
    rooms.push([whole.map_or(0.0, |x| (x - last).max(0.0)), 0.0]);
    ShelfLayout { xs, stops, rooms, content_width }
}

impl ShelfLayout {
    fn last_stop(&self) -> f32 {
        *self.stops.last().unwrap()
    }

    /// How far in from the left and right edges the cards fade, scrolled to `at`. At a stop
    /// that's the room beside the whole cards, so none of them is dimmed. On the way to the
    /// next the zones grow and shrink with it, and none is wider than what's out of sight on
    /// its side: at either end there's nothing to fade.
    fn fade(&self, at: f32) -> [f32; 2] {
        let last = self.last_stop();
        let at = at.clamp(0.0, last);
        let next = self.stops.partition_point(|&s| s <= at).min(self.stops.len() - 1);
        let from = next.saturating_sub(1);
        let (a, b) = (self.stops[from], self.stops[next]);
        let t = if b > a { (at - a) / (b - a) } else { 0.0 };
        let moved = (at - a).min(b - at);
        let hidden = [at, last - at];
        std::array::from_fn(|side| {
            let rest = |i: usize| self.rooms[i][side].min(EDGE_FADE);
            egui::lerp(rest(from)..=rest(next), t).max(moved).min(EDGE_FADE).min(hidden[side])
        })
    }
}

fn shelf_arrows_id(id: &str) -> egui::Id {
    egui::Id::unique(("hscroll", id)).with("arrows")
}

/// Which arrows (left, right) have somewhere to go on the [`h_scroll`] of this `id`, as last
/// laid out. At its end there can be `more` to bring in, which the right one asks for.
pub fn shelf_arrows(ui: &Ui, id: &str, more: bool) -> (bool, bool) {
    let (left, right) = ui.ctx().data(|d| d.get_temp(shelf_arrows_id(id))).unwrap_or_default();
    (left, right || (more && left))
}

fn shelf_reveal_id(id: &str) -> egui::Id {
    egui::Id::unique(("hscroll", id)).with("reveal")
}

/// Has the [`h_scroll`] of this `id` glide to its item `index` when it's next laid out:
/// items added at its far end are out of sight until then.
pub fn shelf_reveal(ctx: &egui::Context, id: &str, index: usize) {
    ctx.data_mut(|d| d.insert_temp(shelf_reveal_id(id), index));
}

/// How many whole items `item_width` wide, `gap` apart, a shelf `full` wide shows at once.
pub fn shelf_visible(full: f32, item_width: f32, gap: f32) -> usize {
    // The nudge keeps a grid sized to fit exactly (Quick picks) from losing a column to rounding.
    ((full + gap) / (item_width + gap) + 1e-3).floor().max(1.0) as usize
}

/// Horizontal scroller that animates between pages of cards or song columns. What doesn't
/// fit whole peeks in at the edge and fades out there, a hint that there's more.
pub fn h_scroll<R>(ui: &mut Ui, id: &str, nudge: i32, count: usize, item_width: f32, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    h_scroll_widths(ui, id, nudge, &vec![item_width; count], gap, add)
}

/// [`h_scroll`] with cards of different widths in one shelf.
pub fn h_scroll_widths<R>(ui: &mut Ui, id: &str, nudge: i32, widths: &[f32], gap: f32, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let full = ui.available_width();
    let layout = shelf_layout(widths, gap, full);
    let sid = egui::Id::unique(("hscroll", id));
    let reveal = ui.ctx().data_mut(|d| d.remove_temp::<usize>(shelf_reveal_id(id)));
    let (inner, arrows, reached_end) = scroll_strip(ui, sid, reveal, nudge, full, &layout, add);
    let was = ui.ctx().data_mut(|d| std::mem::replace(d.get_temp_mut_or_default(shelf_arrows_id(id)), arrows));
    if was != arrows {
        ui.ctx().request_repaint();
    }
    (inner, reached_end)
}

fn shelf_fade_id() -> egui::Id {
    egui::Id::unique("shelf-fade")
}

/// How much shows at `x` of the shelf being laid out, 0 to 1. Only for what the GPU draws
/// itself: everything else on it is dimmed once it's all there.
fn shelf_fade(ui: &Ui, x: f32) -> f32 {
    ui.ctx().data(|d| d.get_temp::<EdgeFade>(shelf_fade_id())).map_or(1.0, |f| f.k(x))
}

/// How far past a shelf's end its end card's shadow may show: about the page's left margin.
const SHADOW_ROOM: f32 = 28.0;

fn scroll_strip<R>(
    ui: &mut Ui,
    sid: egui::Id,
    reveal: Option<usize>,
    nudge: i32,
    full: f32,
    layout: &ShelfLayout,
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, (bool, bool), bool) {
    let (stops, last_stop, content_width) = (&layout.stops, layout.last_stop(), layout.content_width);
    let anim_id = sid.with("anim");
    // ScrollArea hashes its id_salt once more. Read that same ID, or left clicks
    // always appear to start from zero.
    let state_id = ui.make_persistent_id(egui::IdSalt::new(sid));
    let current = egui::scroll_area::State::load(ui.ctx(), state_id).map_or(0.0, |s| s.clamped_offset().x);
    let target_id = sid.with("target");
    let coast_id = sid.with("coast");
    // Calls off a glide: the arrows' and a flick's.
    let stop_glide = |ctx: &egui::Context| ctx.data_mut(|d| {
        d.remove::<f32>(target_id);
        d.remove::<f32>(coast_id);
    });
    let mut reached_end = false;
    // Where the arrows send it, and apart from that where a flick coasts to: the arrows
    // page on from where it is now, not from where a flick would have stopped.
    let mut target: Option<f32> = ui.ctx().data(|d| d.get_temp(target_id));
    let mut coast: Option<f32> = ui.ctx().data(|d| d.get_temp(coast_id));
    let mut go = None;
    if nudge != 0 {
        let t = shelf_offset_target(stops, target.unwrap_or(current), nudge);
        reached_end = nudge > 0 && stops.len() > 1 && (t - last_stop).abs() < 0.5;
        go = Some(t);
    }
    // An item asked into view leads the shelf, or is on its last page.
    if let Some(index) = reveal
        && let Some(&x) = layout.xs.get(index)
    {
        go = Some(x.min(last_stop));
    }
    if let Some(t) = go {
        // Snap the animator to the real position, then glide to the target.
        ui.ctx().animate_value_with_time(anim_id, current, 0.0);
        (target, coast) = (Some(t), None);
        ui.ctx().data_mut(|d| {
            d.insert_temp(target_id, t);
            d.remove::<f32>(coast_id);
        });
    }
    let size_id = sid.with("size");
    let mut held = None;
    // The shelf's own drag would take an up-and-down swipe too and the page wouldn't move,
    // so the drag is handled here instead, over the cards as last laid out (only as tall
    // as they are, so it doesn't reach the shelves below).
    let cards = ui.ctx().data(|d| d.get_temp::<Vec2>(size_id)).map(|size| Rect::from_min_size(ui.cursor().min, size));
    let drag = cards.map_or(ShelfDrag::Idle, |rect| {
        let resp = ui.interact(rect, sid.with("drag"), Sense::DRAG);
        shelf_drag(ui, &resp, sid.with("axis"))
    });
    // Sideways scrolling over the shelf (touchpad, Shift+wheel) takes over from any glide,
    // or the glide would put it back.
    if cards.is_some_and(|r| ui.rect_contains_pointer(r)) && ui.input(|i| i.smooth_scroll_delta.x != 0.0) {
        (target, coast) = (None, None);
        stop_glide(ui.ctx());
    }
    match drag {
        ShelfDrag::Move(dx) => {
            (target, coast) = (None, None);
            stop_glide(ui.ctx());
            held = Some((current - dx).clamp(0.0, last_stop));
        }
        ShelfDrag::Coast(dx) => {
            let c = (current - dx).clamp(0.0, last_stop);
            ui.ctx().animate_value_with_time(anim_id, current, 0.0);
            coast = Some(c);
            ui.ctx().data_mut(|d| d.insert_temp(coast_id, c));
        }
        ShelfDrag::Idle => {}
    }
    use egui::scroll_area::{DragScroll, ScrollSource};
    let mut area = egui::ScrollArea::horizontal()
        .id_salt(sid)
        .max_width(full)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .scroll_source(ScrollSource { drag: DragScroll::Never, ..ScrollSource::default() });
    if let Some(x) = held {
        area = area.horizontal_scroll_offset(x);
    } else if let Some(t) = target.or(coast) {
        let v = ui.ctx().animate_value_with_time(anim_id, t, 0.35 * theme::speed());
        area = area.horizontal_scroll_offset(v);
        if (v - t).abs() < 0.5 {
            stop_glide(ui.ctx());
        }
    }
    let page_clip = ui.clip_rect();
    let out = area.show(ui, |ui| ui.horizontal_top(|ui| {
        // At either end, that end's card is whole: its shadow reaches past the shelf into
        // the page's margin instead of being cut off at the shelf's edge.
        let (clip, start) = (ui.clip_rect(), ui.max_rect().left());
        let left = if clip.left() - start < 0.5 { clip.left() - SHADOW_ROOM } else { clip.left() };
        let right = if start + content_width - clip.right() < 0.5 { clip.right() + SHADOW_ROOM } else { clip.right() };
        ui.set_clip_rect(Rect::from_x_y_ranges(left..=right, clip.y_range()).intersect(page_clip));
        ui.set_min_width(content_width);
        let fade = EdgeFade { axis: 0, range: [clip.left(), clip.right()], zones: layout.fade(clip.left() - start), band: 4.0 };
        let first = ui.painter().add(egui::Shape::Noop);
        ui.ctx().data_mut(|d| d.insert_temp(shelf_fade_id(), fade));
        let inner = super::prefetch::shelf(&ui.ctx().clone(), sid.with("prefetch"), current, || add(ui));
        ui.ctx().data_mut(|d| d.remove::<EdgeFade>(shelf_fade_id()));
        fade.apply(ui.ctx(), ui.layer_id(), first);
        inner
    }).inner);
    ui.ctx().data_mut(|d| {
        // Not `inner_rect`'s height: that's all the room left below, over the next shelves.
        d.insert_temp(size_id, vec2(out.inner_rect.width(), out.content_size.y));
    });
    // For the header's next frame: it's drawn before the shelf.
    let at = target.unwrap_or(out.state.clamped_offset().x);
    let goes = |nudge| shelf_offset_target(stops, at, nudge);
    let arrows = (goes(-1) < at - 0.5, goes(1) > at + 0.5);
    (out.inner, arrows, reached_end)
}

/// What a drag on a shelf asks of it this frame: move it by, or coast it on by, points.
pub(super) enum ShelfDrag {
    Idle,
    Move(f32),
    Coast(f32),
}

/// A drag on a shelf. A finger, once it has gone a few points, scrolls only the way it
/// started for the rest of it, as phones and browsers do with a scroller inside a page:
/// the shelf sideways, the page up and down. The mouse's left button drags the shelf
/// sideways only, once it has gone too far for a click. Let go, and it coasts on.
pub(super) fn shelf_drag(ui: &Ui, resp: &Response, state_id: egui::Id) -> ShelfDrag {
    use egui::style::ScrollAnimation;
    /// How far a drag goes before it counts (and before its direction does), points.
    const LOCK: f32 = 6.0;
    /// How much of the speed at letting go it coasts on: points per point/second.
    const COAST: f32 = 0.3;
    let (mut moved, mut axis, mut finger): (Vec2, Option<usize>, bool) = ui.ctx().data(|d| d.get_temp(state_id)).unwrap_or((Vec2::ZERO, None, false));
    if resp.drag_started() {
        // Told once: the frame a finger lifts has no touches left in it.
        (moved, axis, finger) = (Vec2::ZERO, None, ui.input(|i| i.any_touches()));
    }
    let mut out = ShelfDrag::Idle;
    if resp.dragged_by(egui::PointerButton::Primary) {
        // From the press on: the pointer's own delta would count a move made just before it.
        let delta = if resp.drag_started() { resp.total_drag_delta().unwrap_or_default() } else { resp.drag_delta() };
        moved += delta;
        let step = match axis {
            Some(_) => delta,
            // Locked now, past what still counts as a click: what it went before counts too.
            None if moved.length() > LOCK => {
                axis = Some(usize::from(finger && moved.y.abs() >= moved.x.abs()));
                moved
            }
            None => Vec2::ZERO,
        };
        match axis {
            Some(0) => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                out = ShelfDrag::Move(step.x);
            }
            Some(_) => ui.scroll_with_delta_animation(vec2(0.0, step.y), ScrollAnimation::none()),
            None => {}
        }
    }
    if resp.drag_stopped() {
        // Not when the drag was called off (Escape).
        if resp.drag_stopped_by(egui::PointerButton::Primary)
            && let Some(a) = axis
        {
            let speed = (ui.input(|i| i.pointer.velocity())[a] * COAST).clamp(-2000.0, 2000.0);
            if a == 0 {
                // With the last move, when it came in with the letting go.
                out = ShelfDrag::Coast(speed + ui.input(|i| i.pointer.delta().x));
            } else if speed.abs() > 1.0 {
                ui.scroll_with_delta_animation(vec2(0.0, speed), ScrollAnimation::duration(theme::secs(0.6) as f32));
            }
        }
        (moved, axis) = (Vec2::ZERO, None);
    }
    ui.ctx().data_mut(|d| d.insert_temp(state_id, (moved, axis, finger)));
    out
}

/// The skeleton's light band sweeping across `r`, for anything still loading.
pub fn shimmer_band(ui: &Ui, r: Rect, radius: f32, time: f64) {
    let phase = ((time * 0.8) % 1.6) as f32 - 0.3;
    let x = r.left() + (r.width() + 400.0) * phase - 200.0;
    let band = Rect::from_min_max(pos2((x - 120.0).max(r.left()), r.top()), pos2((x + 120.0).min(r.right()), r.bottom()));
    if band.width() > 0.0 {
        ui.painter().rect_filled(band, radius, theme::glass_panel(0.04));
    }
}

/// Paint a remote image into `rect`: the skeleton's shimmer while it downloads (not
/// egui's spinner), then a quick fade-in. One already loaded just shows.
pub fn paint_remote(ui: &Ui, url: &str, rect: Rect, radius: f32, uv: Rect, tint: Color32) {
    remote_shown(ui, url, rect, radius, uv, tint);
}

/// [`paint_remote`], false when the image couldn't be had.
fn remote_shown(ui: &Ui, url: &str, rect: Rect, radius: f32, uv: Rect, tint: Color32) -> bool {
    remote_shown_with(ui, url, rect, radius, tint, |_| uv)
}

fn remote_shown_with(ui: &Ui, url: &str, rect: Rect, radius: f32, tint: Color32, uv_for: impl FnOnce(Vec2) -> Rect) -> bool {
    let fade = 0.22 / f64::from(theme::anim_speed());
    let ctx = ui.ctx();
    let now = ctx.input(|i| i.time);
    let id = egui::Id::unique(("img-fade", url));
    match egui::Image::new(url).load_for_size(ctx, rect.size()) {
        Ok(egui::load::TexturePoll::Ready { texture }) => {
            // Fade only what was seen loading; Some(None) = waiting, Some(Some(t)) = fading since t.
            let a = match ctx.data(|d| d.get_temp::<Option<f64>>(id)) {
                Some(Some(t0)) if now - t0 < fade => ((now - t0) / fade) as f32,
                Some(None) => {
                    ctx.data_mut(|d| d.insert_temp(id, Some(now)));
                    0.0
                }
                _ => 1.0,
            };
            if a < 1.0 {
                ctx.request_repaint();
            }
            let uv = uv_for(texture.size);
            paint_texture(ui, texture, rect, radius, uv, tint.gamma_multiply(theme::ease_out(a)));
        }
        Ok(egui::load::TexturePoll::Pending { .. }) => {
            ctx.data_mut(|d| d.insert_temp::<Option<f64>>(id, None));
            shimmer_band(ui, rect, radius, now);
            ctx.request_repaint_after(std::time::Duration::from_millis(66));
        }
        // A failed image keeps its plain placeholder.
        Err(_) => return false,
    }
    true
}

/// A loaded picture into `rect`, its corners rounded the way the theme rounds them.
fn paint_texture(ui: &Ui, texture: egui::load::SizedTexture, rect: Rect, radius: f32, uv: Rect, tint: Color32) {
    if crate::preset::active().app.squircle && radius >= 6.0 {
        paint_squircle_image(ui.painter(), texture.id, rect, radius, uv, tint);
    } else {
        egui::Image::from_texture(texture).uv(uv).corner_radius(CornerRadius::same(radius as u8)).tint(tint).paint_at(ui, rect);
    }
}

/// A picture in a squircle: a fan with a soft edge.
pub fn paint_squircle_image(painter: &egui::Painter, tex: egui::TextureId, rect: Rect, radius: f32, uv: Rect, tint: Color32) {
    if !rect.is_positive() {
        return;
    }
    let pts = squircle(rect, radius);
    let uv_at = |p: Pos2| pos2(egui::remap(p.x, rect.x_range(), uv.x_range()), egui::remap(p.y, rect.y_range(), uv.y_range()));
    let mut mesh = egui::Mesh::with_texture(tex);
    let c = rect.center();
    mesh.vertices.push(egui::epaint::Vertex { pos: c, uv: uv_at(c), color: tint });
    let n = pts.len() as u32;
    let feather = 0.7 / painter.ctx().pixels_per_point();
    for p in &pts {
        mesh.vertices.push(egui::epaint::Vertex { pos: *p, uv: uv_at(*p), color: tint });
    }
    for p in &pts {
        let out = *p + (*p - c).normalized() * feather;
        mesh.vertices.push(egui::epaint::Vertex { pos: out, uv: uv_at(*p), color: Color32::TRANSPARENT });
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(0, 1 + i, 1 + j);
        mesh.add_triangle(1 + i, 1 + n + i, 1 + j);
        mesh.add_triangle(1 + j, 1 + n + i, 1 + n + j);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Song rows still on their way, at the end of a list that's coming in.
pub fn skeleton_rows(ui: &mut Ui, time: f64, rows: usize) {
    for _ in 0..rows {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), crate::preset::active().app.row_look.height), Sense::hover());
        if !ui.is_rect_visible(r) {
            continue;
        }
        let cy = r.center().y;
        for (b, radius) in [
            (Rect::from_min_size(pos2(r.left() + 10.0, cy - 20.0), Vec2::splat(40.0)), theme::thumb_radius()),
            (Rect::from_min_size(pos2(r.left() + 64.0, cy - 13.0), vec2((r.width() * 0.3).min(260.0), 11.0)), 4.0),
            (Rect::from_min_size(pos2(r.left() + 64.0, cy + 4.0), vec2((r.width() * 0.18).min(160.0), 9.0)), 4.0),
        ] {
            ui.painter().rect_filled(b, radius, theme::glass_panel(0.06));
            shimmer_band(ui, b, radius, time);
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(66));
    }
}

/// Shimmering placeholder blocks while a page loads.
pub fn skeleton(ui: &mut Ui, time: f64, rows: usize, card: f32) {
    let shimmer = |ui: &Ui, r: Rect, radius: f32| {
        ui.painter().rect_filled(r, radius, theme::glass_panel(0.06));
        shimmer_band(ui, r, radius, time);
    };
    let top = ui.cursor().top();
    for _ in 0..rows {
        ui.add_space(26.0);
        let (t, _) = ui.allocate_exact_size(vec2(220.0, 26.0), Sense::hover());
        shimmer(ui, t, 6.0);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            for _ in 0..8 {
                let (r, _) = ui.allocate_exact_size(vec2(card, card + 50.0), Sense::hover());
                shimmer(ui, Rect::from_min_size(r.min, Vec2::splat(card)), 8.0);
                shimmer(ui, Rect::from_min_size(r.min + vec2(0.0, card + 12.0), vec2(card * 0.8, 12.0)), 4.0);
                shimmer(ui, Rect::from_min_size(r.min + vec2(0.0, card + 32.0), vec2(card * 0.5, 10.0)), 4.0);
            }
        });
    }
    // The shimmer needs frames only while it's on screen, and 15 fps is plenty.
    if ui.is_rect_visible(Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top())) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(66));
    }
}

#[cfg(test)]
mod artist_link_tests {
    use crate::model::Link;

    #[test]
    fn an_unlinked_namesake_of_a_linked_credit_is_not_looked_up() {
        let link = |name: &str, id: Option<&str>| Link { name: name.into(), id: id.map(Into::into) };
        let row = [link("Nova", Some("UCnova")), link("Ash", None), link(" nova ", None)];
        assert!(super::has_namesake(&row, 2), "the unlinked Nova would open the linked one's profile");
        assert!(!super::has_namesake(&row, 1), "a name of its own is still looked up");
        assert!(!super::has_namesake(&[link("Nova", None)], 0));
    }
}

#[cfg(test)]
mod wide_cover_tests {
    use super::{Thumb, fetch_px, wants_bigger};

    /// A 320-wide card at 1x asks for 360 px: a 400×225 thumbnail covers that across, so
    /// it doesn't fetch `maxresdefault`. A square card of the same size does.
    #[test]
    fn wide_cards_compare_the_width_only() {
        let t = Thumb { url: String::new(), width: 400, height: 225 };
        let px = fetch_px(320);
        assert_eq!(px, 360);
        assert!(!wants_bigger(px, &t, true));
        assert!(wants_bigger(px, &t, false));
        assert!(wants_bigger(fetch_px(640), &t, true));
    }
}

#[cfg(test)]
mod file_cover_tests {
    use super::{cover_failed, file_cover_uv, fill_uv, waited_out, CoverLoad, FILE_COVER_WAIT};
    use std::time::Duration;

    /// A cover that keeps loading, as on a network that hangs rather than failing, gives way
    /// to the file's after a moment instead of staying blank until it times out; and once
    /// it loads after all, it's shown again.
    #[test]
    fn file_cover_stands_in_for_a_cover_that_hangs() {
        let url = egui::Id::unique("hangs");
        let mut failed = Vec::new();
        let at = |waited: Duration| waited_out(CoverLoad::Pending, waited);
        assert_eq!(cover_failed(&mut failed, url, at(Duration::ZERO)), (false, false));
        assert_eq!(cover_failed(&mut failed, url, at(FILE_COVER_WAIT / 2)), (false, false));
        assert_eq!(cover_failed(&mut failed, url, at(FILE_COVER_WAIT)), (true, true));
        assert_eq!(cover_failed(&mut failed, url, at(FILE_COVER_WAIT * 15)), (true, false));
        // Timed out at last, and tried again: still the file's.
        assert_eq!(cover_failed(&mut failed, url, waited_out(CoverLoad::Failed, Duration::ZERO)), (true, false));
        assert_eq!(cover_failed(&mut failed, url, at(Duration::ZERO)), (true, false));
        assert_eq!(cover_failed(&mut failed, url, waited_out(CoverLoad::Ready, FILE_COVER_WAIT * 2)), (false, true));
        assert!(failed.is_empty());
    }

    /// A cover that can't be fetched stays so through each retry and at a size it's first
    /// drawn at, and a first load with nothing failed never counts as one.
    #[test]
    fn file_cover_stands_in_through_retries_and_new_sizes() {
        let (small, big, kept) = (egui::Id::unique("small"), egui::Id::unique("big"), egui::Id::unique("kept"));
        let mut failed = Vec::new();
        assert_eq!(cover_failed(&mut failed, small, CoverLoad::Pending), (false, false));
        assert_eq!(cover_failed(&mut failed, small, CoverLoad::Ready), (false, false));
        assert_eq!(cover_failed(&mut failed, small, CoverLoad::Failed), (true, true));
        // The same again changes nothing, so nothing is written.
        assert_eq!(cover_failed(&mut failed, small, CoverLoad::Failed), (true, false));
        assert_eq!(cover_failed(&mut failed, small, CoverLoad::Pending), (true, false));
        assert_eq!(cover_failed(&mut failed, big, CoverLoad::Pending), (true, false));
        assert_eq!(cover_failed(&mut failed, big, CoverLoad::Failed), (true, true));
        // A size kept from before is shown as it is, and doesn't make the others load.
        assert_eq!(cover_failed(&mut failed, kept, CoverLoad::Ready), (false, false));
        assert_eq!(cover_failed(&mut failed, big, CoverLoad::Pending), (true, false));
        // One that failed and loads after all: every size is fetched afresh.
        assert_eq!(cover_failed(&mut failed, big, CoverLoad::Ready), (false, true));
        assert!(failed.is_empty());
        assert_eq!(cover_failed(&mut failed, small, CoverLoad::Pending), (false, false));
    }

    /// A file's cover behind a whole window: the middle of its square, as wide or as tall
    /// as the window is, so a wide picture's square isn't squeezed into it.
    #[test]
    fn file_cover_fills_a_rect_from_the_middle_of_its_square() {
        let square = file_cover_uv(egui::vec2(1280.0, 720.0));
        let wide = fill_uv(square, egui::vec2(1600.0, 900.0));
        assert_eq!(wide.center(), square.center());
        assert!((wide.width() - square.width()).abs() < 1e-6);
        assert!((wide.height() - 9.0 / 16.0).abs() < 1e-4);
        // On screen 16:9, as the part of the 1280×720 picture it shows is.
        assert!((wide.width() * 1280.0 / (wide.height() * 720.0) - 16.0 / 9.0).abs() < 1e-3);
        let tall = fill_uv(square, egui::vec2(300.0, 600.0));
        assert!((tall.height() - 1.0).abs() < 1e-6 && (tall.width() - square.width() / 2.0).abs() < 1e-6);
        assert_eq!(fill_uv(square, egui::vec2(500.0, 500.0)), square);
    }

    /// The part of a file's cover that's shown is a centered square of its pixels,
    /// whatever its shape: a wide one loses its sides rather than being squeezed.
    #[test]
    fn file_covers_are_cropped_square_not_stretched() {
        let square = file_cover_uv(egui::vec2(1200.0, 1200.0));
        assert_eq!(square, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)));
        let wide = file_cover_uv(egui::vec2(1280.0, 720.0));
        assert!((wide.center().x - 0.5).abs() < 1e-4 && (wide.center().y - 0.5).abs() < 1e-4);
        assert!((wide.width() * 1280.0 - wide.height() * 720.0).abs() < 0.5);
        assert!((wide.height() - 1.0).abs() < 1e-4);
        // A 4:3 video thumbnail: its bars go too, and what's left is square.
        let boxed = file_cover_uv(egui::vec2(480.0, 360.0));
        assert!((boxed.width() * 480.0 - boxed.height() * 360.0).abs() < 0.5);
        assert!((boxed.min.y - 0.125).abs() < 1e-4);
    }
}

#[cfg(test)]
mod shelf_scroll_tests {
    use super::{EDGE_FADE, ShelfLayout, shelf_layout, shelf_offset_target};
    use crate::ui::edge_fade::EdgeFade;

    /// How much of each point of a card shows on a shelf `full` wide scrolled to `at`: the
    /// least of it, and None for a card that isn't whole on it.
    fn shown(l: &ShelfLayout, widths: &[f32], full: f32, at: f32) -> Vec<Option<f32>> {
        let fade = EdgeFade { axis: 0, range: [0.0, full], zones: l.fade(at), band: 4.0 };
        l.xs.iter().zip(widths).map(|(x, w)| {
            let (a, b) = (x - at, x - at + w);
            (a > -0.5 && b < full + 0.5).then(|| fade.k(a.max(0.0)).min(fade.k(b.min(full))))
        }).collect()
    }

    #[test]
    fn mixed_width_shelves_stop_on_whole_cards_and_end_on_the_last() {
        let widths = [180.0, 320.0, 180.0, 320.0, 180.0, 320.0];
        let layout = shelf_layout(&widths, 18.0, 900.0);
        assert_eq!(layout.content_width, 1590.0);
        // The last card against the right edge, and the one cut on the left peeking in.
        assert_eq!(layout.stops, [0.0, 690.0]);
        assert_eq!(layout.rooms, [[0.0, 184.0], [44.0, 0.0]]);
        assert_eq!(shelf_offset_target(&layout.stops, 0.0, 1), 690.0);
        assert_eq!(shelf_offset_target(&layout.stops, 690.0, -1), 0.0);
    }

    #[test]
    fn every_card_is_whole_and_undimmed_at_some_stop() {
        let mixed = [180.0, 320.0, 180.0, 180.0, 320.0, 320.0, 180.0, 320.0, 180.0];
        for full in (330..1700).step_by(7).map(|w| w as f32) {
            for widths in [&[176.0; 14][..], &[176.0; 3], &mixed, &mixed[..4]] {
                let l = shelf_layout(widths, 18.0, full);
                assert!(l.stops.windows(2).all(|s| s[1] > s[0] + 0.5), "{full}: {:?}", l.stops);
                assert_eq!(l.last_stop(), (l.content_width - full).max(0.0));
                let mut seen = vec![false; widths.len()];
                for &at in &l.stops {
                    for (i, k) in shown(&l, widths, full, at).into_iter().enumerate() {
                        let Some(k) = k else { continue };
                        assert!(k > 0.999, "{full} at {at}: card {i} shows {k}");
                        seen[i] = true;
                    }
                }
                assert!(seen.iter().all(|s| *s), "{full}: {seen:?}");
            }
        }
    }

    #[test]
    fn the_fade_follows_the_scroll_without_a_jump() {
        let widths = [176.0; 14];
        let l = shelf_layout(&widths, 18.0, 500.0);
        // Two whole cards, their gap and 112 points of a third.
        assert_eq!(l.fade(0.0), [0.0, EDGE_FADE]);
        assert_eq!(l.fade(l.stops[1]), [0.0, EDGE_FADE]);
        // At the end, only the card cut on the left.
        assert_eq!(l.fade(l.last_stop()), [EDGE_FADE, 0.0]);
        let mut was = l.fade(0.0);
        for at in 0..=l.last_stop() as i32 {
            let now = l.fade(at as f32);
            assert!(was.iter().zip(now).all(|(a, b)| (a - b).abs() <= 2.0), "at {at}: from {was:?} to {now:?}");
            assert!(now[0] <= at as f32 && now[1] <= l.last_stop() - at as f32, "at {at}: {now:?}");
            was = now;
        }
        // Between stops both edges fade.
        assert_eq!(l.fade((l.stops[1] + l.stops[2]) / 2.0), [EDGE_FADE; 2]);
    }

    #[test]
    fn a_shelf_that_fits_exactly_has_no_fade_at_rest() {
        // Quick picks: columns as wide as makes three of them fill the page.
        let col = (1000.0 + 16.0) / 3.0 - 16.0;
        let l = shelf_layout(&[col; 7], 16.0, 1000.0);
        assert_eq!(l.stops.len(), 3);
        for (stop, columns) in l.stops.iter().zip([0.0, 3.0, 4.0]) {
            assert!((stop - columns * (col + 16.0)).abs() < 0.01, "{:?}", l.stops);
            assert!(l.fade(*stop).iter().all(|z| *z < 0.01));
        }
        // All of it on show: nowhere to go.
        assert_eq!(shelf_layout(&[col; 3], 16.0, 1000.0).stops, [0.0]);
        assert_eq!(shelf_layout(&[], 16.0, 1000.0).stops, [0.0]);
    }

    #[test]
    fn a_squircle_has_only_real_points(){
        let pts = crate::ui::widgets::squircle(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(100.0)), 20.0);
        assert!(pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }

    #[test]
    fn arrows_visit_aligned_pages_in_both_directions() {
        // Five whole cards of 180 and most of a sixth.
        let l = shelf_layout(&[180.0; 14], 18.0, 1100.0);
        assert_eq!(l.stops, [0.0, 5.0 * 198.0, 14.0 * 198.0 - 18.0 - 1100.0]);
        let mut target = 0.0;
        for direction in [1, 1, -1] {
            target = shelf_offset_target(&l.stops, target, direction);
        }
        assert_eq!(target, 5.0 * 198.0);
        assert_eq!(shelf_offset_target(&l.stops, 0.0, -1), 0.0);
    }

    #[test]
    fn the_old_end_goes_on_when_more_cards_arrive() {
        let old = shelf_layout(&[420.0; 5], 16.0, 1292.0);
        let new = shelf_layout(&[420.0; 11], 16.0, 1292.0);
        assert_eq!(shelf_offset_target(&new.stops, old.last_stop(), 1), 3.0 * 436.0);
    }
}

#[cfg(test)]
mod shelf_touch_tests {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2, pos2, vec2};

    /// A page that scrolls up and down with two shelves of cards in it, under a finger
    /// or a mouse.
    struct Page {
        ctx: egui::Context,
        time: f64,
        /// Room above the shelves; changing it moves them on the page.
        above: f32,
        /// The arrows' nudge for the top shelf, next frame.
        nudge: i32,
        /// How many cards the top shelf has, whether more can come in at its end, and where
        /// its arrows could go as last drawn.
        count: usize,
        more: bool,
        arrows: (bool, bool),
        /// How wide its cards are.
        card: f32,
        /// The top shelf's key: the page it's on, as `pages` gives it.
        key: String,
        /// Each shelf's first card, as last drawn, and where it started.
        cards: [Rect; 2],
        start: [Pos2; 2],
        clicks: usize,
    }

    /// How far each shelf has scrolled, and the page.
    #[derive(Debug, Clone, Copy)]
    struct Seen {
        shelf: [f32; 2],
        page: f32,
    }

    #[derive(Clone, Copy)]
    enum How {
        Finger,
        Mouse(PointerButton),
    }

    const LEFT: How = How::Mouse(PointerButton::Primary);

    impl Page {
        fn new(touch_screen: bool) -> Self {
            let mut p = Self { ctx: egui::Context::default(), time: 0.0, above: 100.0, nudge: 0, count: 20, more: false, arrows: (false, false), card: 150.0, key: "shelf-a".into(), cards: [Rect::NOTHING; 2], start: [Pos2::ZERO; 2], clicks: 0 };
            if touch_screen {
                // A touch elsewhere first, so the page knows there's a touch screen.
                p.frame(vec![touch(TouchPhase::Start, pos2(790.0, 590.0)), touch(TouchPhase::End, pos2(790.0, 590.0))]);
            }
            p.idle(3);
            p.start = p.cards.map(|c| c.min);
            p
        }

        fn frame(&mut self, events: Vec<Event>) {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(self.time), predicted_dt: 1.0 / 60.0, events, ..Default::default() };
            self.time += 1.0 / 60.0;
            let ctx = self.ctx.clone();
            let key = self.key.clone();
            let (above, nudge, count, more, width) = (self.above, std::mem::take(&mut self.nudge), self.count, self.more, self.card);
            let mut arrows = (false, false);
            let mut cards = [Rect::NOTHING; 2];
            let mut clicks = 0;
            let mut out = ctx.run_ui(raw, |ui| {
                egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(ui, |ui| {
                    ui.add_space(above);
                    for (s, card) in cards.iter_mut().enumerate() {
                        let (id, nudge, count, width) = if s == 0 { (key.as_str(), nudge, count, width) } else { ("shelf-b", 0, 20, 150.0) };
                        if s == 0 {
                            arrows = super::shelf_arrows(ui, id, more);
                        }
                        super::h_scroll(ui, id, nudge, count, width, 10.0, |ui| {
                            for i in 0..count {
                                let (r, resp) = ui.allocate_exact_size(vec2(width, 150.0), egui::Sense::click());
                                if i == 0 {
                                    *card = r;
                                }
                                clicks += usize::from(resp.clicked());
                            }
                        });
                        ui.add_space(50.0);
                    }
                    ui.add_space(2000.0);
                });
            });
            out.textures_delta.clear();
            self.cards = cards;
            self.arrows = arrows;
            self.clicks += clicks;
        }

        fn idle(&mut self, frames: usize) {
            for _ in 0..frames {
                self.frame(vec![]);
            }
        }

        fn seen(&self) -> Seen {
            let moved = |s: usize| self.start[s] - self.cards[s].min;
            Seen { shelf: [moved(0).x, moved(1).x], page: moved(0).y }
        }

        /// On shelf `s`, `x` points from the window's left.
        fn on(&self, s: usize, x: f32) -> Pos2 {
            pos2(x, self.cards[s].center().y)
        }

        /// A drag from `from` by `by` in `steps`, let go at the end; returns what had moved
        /// just before letting go.
        fn drag(&mut self, how: How, from: Pos2, by: Vec2, steps: usize) -> Seen {
            let button = match how {
                How::Finger => PointerButton::Primary,
                How::Mouse(b) => b,
            };
            let press = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            let finger = |phase, pos| match how {
                How::Finger => vec![touch(phase, pos)],
                How::Mouse(_) => vec![],
            };
            self.frame([finger(TouchPhase::Start, from), vec![Event::PointerMoved(from), press(from, true)]].concat());
            let mut at = from;
            for _ in 0..steps {
                at += by / steps as f32;
                self.frame([finger(TouchPhase::Move, at), vec![Event::PointerMoved(at)]].concat());
            }
            let seen = self.seen();
            self.frame([vec![press(at, false)], finger(TouchPhase::End, at)].concat());
            seen
        }
    }

    fn touch(phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch { device_id: TouchDeviceId(1), id: TouchId(1), phase, pos, force: None }
    }

    #[test]
    fn swiping_up_on_the_cards_scrolls_the_page() {
        let mut p = Page::new(true);
        let seen = p.drag(How::Finger, p.on(0, 300.0), vec2(4.0, -150.0), 10);
        assert!(seen.page > 100.0, "the page didn't scroll: {seen:?}");
        assert_eq!(seen.shelf, [0.0, 0.0], "a shelf moved: {seen:?}");
    }

    #[test]
    fn swiping_sideways_on_the_cards_scrolls_the_shelf() {
        let mut p = Page::new(true);
        let seen = p.drag(How::Finger, p.on(0, 400.0), vec2(-150.0, 4.0), 10);
        assert!(seen.shelf[0] > 100.0, "the shelf didn't scroll: {seen:?}");
        assert_eq!(seen.page, 0.0, "the page moved: {seen:?}");
    }

    #[test]
    fn a_finger_lifted_after_swiping_up_leaves_the_shelf_and_the_page_coasts_on() {
        let mut p = Page::new(true);
        let held = p.drag(How::Finger, p.on(0, 400.0), vec2(-40.0, -200.0), 10);
        p.idle(60);
        let after = p.seen();
        assert_eq!(after.shelf, [0.0, 0.0], "a shelf moved: {after:?}");
        assert!(after.page > held.page + 50.0, "the page didn't coast on: {held:?} then {after:?}");
    }

    #[test]
    fn a_finger_on_the_lower_shelf_after_the_shelves_moved_scrolls_only_it() {
        let mut p = Page::new(true);
        // The shelves move up the page, and a finger lands on the lower one where it is now.
        p.above = 0.0;
        p.idle(1);
        let seen = p.drag(How::Finger, p.on(1, 400.0), vec2(-150.0, 0.0), 10);
        assert_eq!(seen.shelf[0], 0.0, "the upper shelf moved: {seen:?}");
        assert!(seen.shelf[1] > 100.0, "the lower shelf didn't scroll: {seen:?}");
    }

    #[test]
    fn the_mouse_drags_the_shelf_sideways_even_when_it_starts_down() {
        let mut p = Page::new(false);
        let seen = p.drag(LEFT, p.on(1, 400.0), vec2(-150.0, 20.0), 10);
        assert!(seen.shelf[1] > 100.0, "the shelf didn't scroll: {seen:?}");
        assert_eq!((seen.shelf[0], seen.page), (0.0, 0.0), "something else moved: {seen:?}");
    }

    #[test]
    fn a_wobbly_click_is_a_click_and_leaves_the_shelf() {
        let mut p = Page::new(false);
        p.drag(LEFT, p.on(0, 80.0), vec2(-4.0, 1.0), 2);
        p.idle(30);
        assert_eq!(p.clicks, 1);
        assert_eq!(p.seen().shelf, [0.0, 0.0]);
    }

    #[test]
    fn other_mouse_buttons_dont_drag_the_shelf() {
        let mut p = Page::new(false);
        for b in [PointerButton::Secondary, PointerButton::Middle] {
            p.drag(How::Mouse(b), p.on(0, 400.0), vec2(-200.0, 0.0), 10);
        }
        p.idle(30);
        assert_eq!(p.seen().shelf, [0.0, 0.0]);
    }

    #[test]
    fn swiping_back_while_it_coasts_turns_it_around() {
        let mut p = Page::new(true);
        let forward = p.drag(How::Finger, p.on(0, 400.0), vec2(-250.0, 0.0), 10);
        assert!(forward.shelf[0] > 100.0, "the shelf didn't scroll: {forward:?}");
        let gone = p.seen().shelf[0];
        let back = p.drag(How::Finger, p.on(0, 100.0), vec2(250.0, 0.0), 10);
        assert!(back.shelf[0] < gone - 100.0, "the shelf didn't come back: from {gone} to {back:?}");
    }

    #[test]
    fn a_click_that_moves_as_far_as_a_click_may_leaves_the_shelf() {
        let mut p = Page::new(false);
        let at = p.on(0, 300.0);
        // Moved just before the press, too: that's not part of it.
        p.frame(vec![Event::PointerMoved(at - vec2(50.0, 0.0))]);
        p.drag(LEFT, at, vec2(-6.0, 0.0), 1);
        p.idle(30);
        assert_eq!(p.clicks, 1);
        assert_eq!(p.seen().shelf, [0.0, 0.0]);
    }

    #[test]
    fn a_touchpad_swipe_back_during_a_coast_takes_over() {
        let flick = |swipe_back: bool| {
            let mut p = Page::new(false);
            p.drag(LEFT, p.on(0, 600.0), vec2(-200.0, 0.0), 4);
            if swipe_back {
                for _ in 0..5 {
                    p.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(26.0, 0.0), phase: TouchPhase::Move, modifiers: Modifiers::NONE, source: egui::MouseWheelSource::Unknown }]);
                }
            }
            p.idle(90);
            p.seen().shelf[0]
        };
        let (alone, back) = (flick(false), flick(true));
        assert!(alone - back > 100.0, "the swipe back went {}", alone - back);
    }

    #[test]
    fn an_arrow_during_a_coast_goes_to_the_next_page() {
        let mut p = Page::new(false);
        p.drag(LEFT, p.on(0, 600.0), vec2(-200.0, 0.0), 4);
        p.idle(2);
        let from = p.seen().shelf[0];
        p.nudge = 1;
        p.idle(90);
        let to = p.seen().shelf[0];
        // Cards are 160 apart and four or five fit, so the next page is past `from`, within 800.
        assert!(to > from && to - from <= 800.0 && to % 160.0 == 0.0, "from {from} to {to}");
    }

    #[test]
    fn arrows_go_only_where_the_shelf_has_more_to_show() {
        let mut p = Page::new(false);
        assert_eq!(p.arrows, (false, true), "at the start");
        p.nudge = 1;
        p.idle(90);
        assert_eq!(p.arrows, (true, true), "in the middle");
        for _ in 0..5 {
            p.nudge = 1;
            p.idle(90);
        }
        assert_eq!(p.arrows, (true, false), "at the end");
        // More can come in there.
        p.more = true;
        p.idle(1);
        assert_eq!(p.arrows, (true, true), "at the end, with more to come");
        // Fewer cards than fit, even left scrolled, and even with more to come.
        p.count = 3;
        p.idle(3);
        assert_eq!(p.arrows, (false, false), "all on show");
    }

    #[test]
    fn arrows_know_the_end_as_soon_as_a_click_sends_the_shelf_there() {
        let mut p = Page::new(false);
        p.count = 6;
        p.idle(3);
        assert_eq!(p.arrows, (false, true));
        p.nudge = 1;
        p.idle(2);
        assert_eq!(p.arrows, (true, false), "gliding to the end");
        p.idle(90);
        assert_eq!(p.arrows, (true, false), "there");
    }

    #[test]
    fn a_card_wider_than_the_page_can_be_seen_to_its_end_and_sent_back() {
        let mut p = Page::new(false);
        (p.count, p.card) = (1, 1000.0);
        p.idle(3);
        assert_eq!(p.arrows, (false, true));
        p.drag(LEFT, p.on(0, 600.0), vec2(-150.0, 0.0), 4);
        p.idle(90);
        assert!(p.seen().shelf[0] > 100.0 && p.arrows.0, "dragged aside");
        p.nudge = -1;
        p.idle(90);
        assert_eq!((p.seen().shelf[0], p.arrows), (0.0, (false, true)), "sent back");
        p.nudge = 1;
        p.idle(90);
        assert_eq!(p.arrows, (true, false), "its end");
    }

    #[test]
    fn a_card_peeking_in_at_the_edge_is_clicked_like_any_other() {
        let mut p = Page::new(false);
        // Cards are 160 apart, so the fifth is cut; at the end, one on the left is.
        let shelf = p.cards[0].left();
        p.drag(LEFT, p.on(0, shelf + 4.0 * 160.0 + 40.0), vec2(0.0, 0.0), 1);
        assert_eq!(p.clicks, 1);
        for _ in 0..5 {
            p.nudge = 1;
            p.idle(90);
        }
        assert!(p.seen().shelf[0] % 160.0 > 1.0, "no card is cut on the left: {:?}", p.seen());
        p.drag(LEFT, p.on(0, shelf + 60.0), vec2(0.0, 0.0), 1);
        assert_eq!(p.clicks, 2);
    }

    #[test]
    fn a_shelf_on_another_page_starts_at_its_beginning() {
        let mut p = Page::new(false);
        p.nudge = 1;
        p.idle(90);
        // Let go while it coasts, then open the next artist.
        p.drag(LEFT, p.on(0, 600.0), vec2(-300.0, 0.0), 3);
        let scrolled = p.seen().shelf[0];
        assert!(scrolled > 0.0);
        p.key = "shelf-a-next".into();
        p.idle(90);
        assert_eq!((p.seen().shelf[0], p.arrows), (0.0, (false, true)), "the next page's shelf");
        // It scrolls on its own, by arrow and by drag.
        p.nudge = 1;
        p.idle(90);
        assert_eq!(p.arrows, (true, true));
        p.drag(LEFT, p.on(0, 600.0), vec2(-200.0, 0.0), 4);
        p.idle(90);
        assert!(p.seen().shelf[0] > 0.0);
    }

    #[test]
    fn arrows_follow_a_drag() {
        let mut p = Page::new(false);
        p.drag(LEFT, p.on(0, 600.0), vec2(-200.0, 0.0), 4);
        p.idle(90);
        assert_eq!(p.arrows, (true, true));
        for _ in 0..3 {
            p.drag(LEFT, p.on(0, 100.0), vec2(600.0, 0.0), 4);
            p.idle(90);
        }
        assert_eq!(p.arrows, (false, true));
    }

    #[test]
    fn vertical_macos_trackpad_scroll_over_a_shelf_leaves_the_shelf_still() {
        let mut p = Page::new(false);
        let mut glide = super::super::wheel::Glide::macos();
        let over = p.on(0, 300.0);
        p.frame(vec![Event::PointerMoved(over)]);
        let wheel = |x, y, phase, source| Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(x, y),
            phase,
            modifiers: Modifiers::NONE,
            source,
        };
        let seq = [
            wheel(-1.5, -18.0, TouchPhase::Start, egui::MouseWheelSource::Trackpad),
            wheel(-3.0, -28.0, TouchPhase::Move, egui::MouseWheelSource::Trackpad),
            wheel(-3.0, -28.0, TouchPhase::Move, egui::MouseWheelSource::Trackpad),
            wheel(0.0, 0.0, TouchPhase::End, egui::MouseWheelSource::Trackpad),
            wheel(-6.0, -5.0, TouchPhase::Start, egui::MouseWheelSource::Momentum),
            wheel(-4.0, -3.0, TouchPhase::Move, egui::MouseWheelSource::Momentum),
            wheel(0.0, 0.0, TouchPhase::End, egui::MouseWheelSource::Momentum),
        ];
        for ev in seq {
            let mut events = vec![ev];
            glide.filter(&mut events, p.time, 1.0 / 60.0, 600.0);
            p.frame(events);
        }
        p.idle(2);
        let seen = p.seen();
        assert!(seen.page > 40.0, "the page didn't scroll vertically: {seen:?}");
        assert_eq!(seen.shelf, [0.0, 0.0], "the shelf captured horizontal scroll: {seen:?}");
    }
}

#[cfg(test)]
mod wrap_tests {
    use super::wrap_rows;

    /// A letter a point: a word's width is its letter count.
    fn width(s: &str) -> f32 {
        s.chars().count() as f32
    }

    #[test]
    fn rows_break_between_whole_words() {
        // لأغنية has a two-letter ligature; a row's text is still whole words.
        let text = "يُطبَّق بدءاً من الأغنية التالية";
        let rows = wrap_rows(text, 14.0, 9, width);
        assert_eq!(rows, ["يُطبَّق بدءاً", "من الأغنية", "التالية"]);
        assert!(rows.iter().all(|r| width(r) <= 14.0));
        assert_eq!(rows.join(" "), text);
    }

    #[test]
    fn too_many_rows_end_in_an_ellipsis() {
        assert_eq!(wrap_rows("one two three four five", 9.0, 2, width), ["one two", "three…"]);
        assert_eq!(wrap_rows("a\nb\nc", 9.0, 2, width), ["a", "b…"]);
        assert_eq!(wrap_rows("a\nb", 9.0, 2, width), ["a", "b"]);
    }

    #[test]
    fn a_long_word_has_a_row_to_itself() {
        assert_eq!(wrap_rows("hi extraordinarily so", 5.0, 9, width), ["hi", "extraordinarily", "so"]);
    }
}

#[cfg(test)]
mod time_tests {
    #[test]
    fn running_times_keep_their_width() {
        let ctx = egui::Context::default();
        // Inter, the app's own font, whose figures are proportional unless asked otherwise.
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("inter".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf"))));
        fonts.families.insert(egui::FontFamily::Proportional, vec!["inter".into()]);
        ctx.set_fonts(fonts);
        // Nothing paints these frames: their texture uploads are let go on purpose.
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::FontId::proportional(13.0);
            let width = |s: &str| super::time_galley(ui, s, font.clone(), egui::Color32::WHITE).rows[0].row.size.x;
            // Inter's 1 is narrower than its 0, so these differ as plain text.
            let plain = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), egui::Color32::WHITE).size().x;
            assert!((plain("1:11") - plain("0:00")).abs() > 0.5);
            for s in ["1:11", "0:00", "2:47", "9:58", "4:44 / 3:21"] {
                let base = if s.len() > 4 { width("0:00 / 0:00") } else { width("0:00") };
                assert!((width(s) - base).abs() < 0.01, "{s}: {} vs {base}", width(s));
            }
        });
        out.textures_delta.clear();
    }

    /// The sidebar's bars move only while something else has the frame rate up: telling the
    /// pacing about themselves, they'd keep it there.
    #[test]
    fn bars_that_move_along_dont_ask_for_the_frame_rate() {
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::Vec2::splat(16.0));
        for paced in [false, true] {
            for _ in 0..2 {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    if paced {
                        super::equalizer(ui, rect, 0.0, true, egui::Color32::WHITE);
                    } else {
                        super::equalizer_along(ui, rect, 0.0, true, egui::Color32::WHITE);
                    }
                })
                .textures_delta
                .clear();
            }
            assert_eq!(super::equalizer_shown(&ctx), paced);
        }
    }

    #[test]
    fn a_song_row_has_room_for_hours() {
        // Every bundled font: the duration, right-aligned, stays clear of the like button.
        for bytes in [
            &include_bytes!("../../assets/fonts/Inter-Regular.ttf")[..],
            &include_bytes!("../../assets/fonts/DMSans-Regular.ttf")[..],
            &include_bytes!("../../assets/fonts/Figtree-Regular.ttf")[..],
            &include_bytes!("../../assets/fonts/GoogleSansFlex-Regular.ttf")[..],
            &include_bytes!("../../assets/fonts/InstrumentSans-Regular.ttf")[..],
        ] {
            let ctx = egui::Context::default();
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("f".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes.to_vec())));
            fonts.families.insert(egui::FontFamily::Proportional, vec!["f".into()]);
            ctx.set_fonts(fonts);
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let font = egui::FontId::proportional(13.0);
                let width = |s: &str| super::time_galley(ui, s, font.clone(), egui::Color32::WHITE).rows[0].row.size.x;
                for (secs, s) in [(3599, "59:59"), (35_999, "9:59:59"), (36_000, "10:00:00"), (86_399, "23:59:59")] {
                    let room = super::time_col_w(secs);
                    assert!(width(s) + 2.0 <= room, "{s}: {} in {room}", width(s));
                }
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn elided_detects_single_and_multiline_truncation() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::FontId::proportional(13.0);
            let long = "A long setting description that cannot fit in a narrow column without being cut off";
            let cut = super::galley(ui, long, font.clone(), egui::Color32::WHITE, 80.0);
            assert!(super::is_elided(&cut, long));
            let fit = super::galley(ui, "Short", font.clone(), egui::Color32::WHITE, 200.0);
            assert!(!super::is_elided(&fit, "Short"));
            let literal = super::galley(ui, "Wait…", font.clone(), egui::Color32::WHITE, 200.0);
            assert!(!super::is_elided(&literal, "Wait…"));
            let wrap_cut = super::galley_wrapped(ui, long, font.clone(), egui::Color32::WHITE, 80.0, 2);
            assert!(super::is_elided(&wrap_cut, long));
            let wrap_fit = super::galley_wrapped(ui, "Short text", font, egui::Color32::WHITE, 200.0, 2);
            assert!(!super::is_elided(&wrap_fit, "Short text"));
        });
        out.textures_delta.clear();
    }

    /// A long title keeps all its words over a few lines, inside the width it was given
    /// whichever way it's aligned; one that fits, or has one line only, is left to `title_at`.
    #[test]
    fn a_long_title_wraps_only_when_it_has_to_and_can() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::FontId::proportional(28.0);
            let long = "Chopin: 12 Etudes, Op. 10: No. 1 in C Major";
            let wrap = |title: &str, explicit, rows, align| super::title_wrapped(ui, title, explicit, font.clone(), 306.0, rows, align);
            assert!(wrap("Short", false, 3, egui::Align::Min).is_none());
            assert!(wrap(long, false, 1, egui::Align::Min).is_none());
            for (align, from, to) in [(egui::Align::Min, 0.0, 306.0), (egui::Align::Center, -153.0, 153.0), (egui::Align::Max, -306.0, 0.0)] {
                let g = wrap(long, false, 3, align).unwrap();
                assert!(g.rows.len() > 1 && !super::is_elided(&g, long));
                for r in &g.rows {
                    assert!(r.rect().left() >= from - 1.0 && r.rect().right() <= to + 1.0, "{align:?}: {:?}", r.rect());
                }
            }
            // The explicit badge has room after whichever line is last.
            let g = wrap(long, true, 3, egui::Align::Min).unwrap();
            let last = super::title_wrapped_at(ui, egui::Pos2::ZERO, &g, long, true, 28.0, egui::Color32::WHITE);
            assert!(last.right() <= 307.0 && last.bottom() <= g.size().y + 1.0);
            // Still cut, with an ellipsis, past the lines there are.
            assert!(super::is_elided(&wrap(&long.repeat(4), false, 2, egui::Align::Min).unwrap(), long));
        });
        out.textures_delta.clear();
    }

    /// A long title holds still a moment, then scrolls and comes round again a gap after its
    /// end; one that fits doesn't move.
    #[test]
    fn a_long_title_scrolls_after_a_pause_and_wraps_round() {
        use super::{MARQUEE_GAP, MARQUEE_PAUSE, MARQUEE_SPEED, marquee_shift};
        assert_eq!(marquee_shift(5.0, None, 200.0, 200.0), None);
        assert_eq!(marquee_shift(0.0, None, 300.0, 200.0), Some((0.0, 0.0)));
        assert_eq!(marquee_shift(MARQUEE_PAUSE, None, 300.0, 200.0), Some((0.0, 0.0)));
        let (shift, gone) = marquee_shift(MARQUEE_PAUSE + 1.0, None, 300.0, 200.0).unwrap();
        assert!((shift - MARQUEE_SPEED).abs() < 1e-3 && (gone - MARQUEE_SPEED).abs() < 1e-3);
        // Past a round it starts over, and counts on in all (the start's edge stays faded).
        let cycle = 300.0 + MARQUEE_GAP;
        let (shift, gone) = marquee_shift(MARQUEE_PAUSE + (cycle + 10.0) / MARQUEE_SPEED, None, 300.0, 200.0).unwrap();
        assert!((shift - 10.0).abs() < 1e-2 && gone > cycle);
        // A theme's round takes as long as it says, however long the title is.
        let (shift, _) = marquee_shift(MARQUEE_PAUSE + 2.5, Some(10.0), 300.0, 200.0).unwrap();
        assert!((shift - cycle / 4.0).abs() < 1e-2);
    }

    /// The scroll starts over when the pointer leaves and comes back, or the song changes.
    #[test]
    fn a_title_scrolls_from_its_start_each_time_it_is_pointed_at() {
        use super::marquee_since;
        let (a, b) = (egui::Id::unique("a"), egui::Id::unique("b"));
        let since = marquee_since(None, Some(a), 1.0);
        assert_eq!(since, Some((a, 1.0)));
        assert_eq!(marquee_since(since, Some(a), 4.0), Some((a, 1.0)));
        assert_eq!(marquee_since(since, Some(b), 4.0), Some((b, 4.0)));
        assert_eq!(marquee_since(since, None, 4.0), None);
        assert_eq!(marquee_since(marquee_since(since, None, 4.0), Some(a), 6.0), Some((a, 6.0)));
    }

    /// A scrolling title takes the room the cut-short one does, badge and all, so the
    /// buttons after it don't move when it starts or stops.
    #[test]
    fn a_scrolling_title_keeps_the_cut_titles_place() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::FontId::proportional(15.0);
            let long = "Our Lawyer Made Us Change The Name Of This Song So We Wouldn't Get Sued";
            let at = egui::pos2(10.0, 20.0);
            for explicit in [false, true] {
                let (cut, elided) = super::title_at_elided(ui, at, long, explicit, font.clone(), egui::Color32::WHITE, 180.0);
                assert!(elided);
                for secs in [0.0, 2.0, 30.0] {
                    let r = super::title_scrolled_at(ui, at, long, explicit, font.clone(), egui::Color32::WHITE, 180.0, secs, None).unwrap();
                    assert!((r.min - cut.min).length() < 0.01 && (r.max - cut.max).length() < 0.01, "{explicit} {secs}: {r:?} {cut:?}");
                }
            }
            assert!(super::title_scrolled_at(ui, at, "Short", true, font.clone(), egui::Color32::WHITE, 180.0, 2.0, None).is_none());
        });
        out.textures_delta.clear();
    }

    /// Up next in Arabic, too long for its room beside the window buttons, keeps its start.
    #[test]
    fn right_to_left_text_is_cut_at_its_end() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::FontId::proportional(20.0);
            let text = "التالي في الانتظار";
            let full = ui.fonts_mut(|f| f.layout_job(crate::bidi::job(text, font.clone(), egui::Color32::WHITE)).size().x);
            let cut = super::rtl_fit(ui, text, &font, full / 2.0);
            assert!(cut.starts_with("التالي") && cut.ends_with('…'), "{cut}");
        });
        out.textures_delta.clear();
    }
}

#[test]
fn a_wrapped_card_title_leaves_the_whole_menu_inside_the_card() {
    let ctx = egui::Context::default();
    let cl = &crate::preset::active().app.card_look;
    let font = theme::weighted(cl.title_weight, cl.title_px);
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("title".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"))));
    fonts.families.insert(font.family.clone(), vec!["title".into()]);
    ctx.set_fonts(fonts);
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let title = galley_wrapped(ui, "A Summer in the Northern Mountains", font.clone(), egui::Color32::WHITE, 180.0, 2);
        assert_eq!(title.rows.len(), 2);
        let menu_bottom = CARD_SUBTITLE_OFFSET + title.size().y + CARD_SUBTITLE_CENTER + CARD_MENU_SIZE / 2.0;
        assert!(menu_bottom <= card_caption_height(ui));
    }).textures_delta.clear();
}

#[cfg(test)]
mod pointer_on_tests {
    use egui::{Area, CentralPanel, Event, Order, Pos2, RawInput, Rect, Sense, pos2, vec2};

    /// A card on the page, and a thin target on a layer above along its bottom edge, as the
    /// progress line's over the page, at the bottom of the window: (egui's contains_pointer,
    /// `pointer_on`) for the card, and the target's layer's rect.
    fn card_with_pointer_at(y: f32) -> (bool, bool, Rect) {
        let ctx = egui::Context::default();
        let card = Rect::from_min_max(pos2(0.0, 400.0), pos2(200.0, 540.0));
        let strip = Rect::from_min_max(pos2(0.0, 534.0), pos2(800.0, 540.0));
        let (mut seen, mut layer) = ((false, false), Rect::NOTHING);
        for i in 0..5 {
            // Moving a little every frame: egui forgets a pointer that sends nothing.
            let events = if i == 0 { vec![] } else { vec![Event::PointerMoved(pos2(100.0 + i as f32 * 0.1, y))] };
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 560.0))), time: Some(f64::from(i) / 10.0), predicted_dt: 1.0 / 60.0, events, ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                CentralPanel::default().show(ui, |ui| {
                    let resp = ui.interact(card, egui::Id::unique("card"), Sense::click());
                    seen = (resp.contains_pointer(), super::pointer_on(&resp));
                });
                layer = Area::new(egui::Id::unique("strip")).order(Order::Middle).constrain(false).fixed_pos(strip.min).show(ui.ctx(), |ui| ui.allocate_rect(strip, Sense::click_and_drag())).response.rect;
            });
            out.textures_delta.clear();
        }
        (seen.0, seen.1, layer)
    }

    #[test]
    fn a_card_under_a_thin_target_on_top_isnt_pointed_at() {
        // egui alone counts the card as pointed at through the strip.
        assert_eq!(card_with_pointer_at(537.0), (true, false, Rect::from_min_max(pos2(0.0, 534.0), pos2(800.0, 540.0))));
    }

    #[test]
    fn a_card_with_nothing_on_top_is_pointed_at() {
        // Just above the strip too: its area covers only the strip, not as far up as egui
        // would have moved it to keep it on screen.
        for y in [470.0, 531.0] {
            assert!(card_with_pointer_at(y).1, "at {y}");
        }
    }
}

#[cfg(test)]
mod menu_above_tests {
    use egui::{Area, Event, Id, LayerId, Modifiers, Order, PointerButton, PopupCloseBehavior, Pos2, RawInput, Rect, Sense, pos2, vec2};

    /// A row in a `Foreground` area of its own, as in the search box's dropdown, with its
    /// right-click menu, and a frame for each list of events. Returns the layer on top in the
    /// middle of the menu, open after the last frame, and the menu's own.
    fn on_top_of_menu(frames: &[Vec<Event>]) -> (Option<LayerId>, LayerId) {
        let ctx = egui::Context::default();
        let mut menu = Id::NULL;
        for (i, events) in frames.iter().enumerate() {
            // Half a second a frame: a press and a release in two frames are still a click.
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(i as f64 * 0.5), events: events.clone(), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                Area::new(Id::unique("drop")).order(Order::Foreground).fixed_pos(Pos2::ZERO).show(ui.ctx(), |ui| {
                    let (_, row) = ui.allocate_exact_size(vec2(600.0, 400.0), Sense::click());
                    menu = egui::Popup::default_response_id(&row);
                    super::right_click_menu_above(&row, PopupCloseBehavior::CloseOnClickOutside, |ui| ui.label("Play next"));
                });
            });
            out.textures_delta.clear();
        }
        assert!(egui::Popup::is_id_open(&ctx, menu), "the menu is open");
        let rect = ctx.memory(|m| m.area_rect(menu)).unwrap();
        (ctx.layer_id_at(rect.center()), LayerId::new(Order::Foreground, menu))
    }

    /// A click of `button` at `at`. A `tap` presses and lets go in one frame, as a two-finger
    /// tap on a touchpad does.
    fn click(button: PointerButton, at: Pos2, tap: bool) -> Vec<Vec<Event>> {
        let press = |pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE };
        if tap {
            vec![vec![Event::PointerMoved(at), press(true), press(false)], vec![]]
        } else {
            vec![vec![Event::PointerMoved(at), press(true)], vec![press(false)], vec![]]
        }
    }

    /// The area takes its first frame to be placed: nothing in it can be clicked yet.
    fn placed() -> Vec<Vec<Event>> {
        vec![vec![], vec![]]
    }

    #[test]
    fn a_rows_menu_opens_over_its_area() {
        for tap in [false, true] {
            let frames = [placed(), click(PointerButton::Secondary, pos2(100.0, 100.0), tap)].concat();
            let (top, menu) = on_top_of_menu(&frames);
            assert_eq!(top, Some(menu), "tap: {tap}");
        }
    }

    /// A click on the area, away from the menu, closes it and brings the area to the top.
    /// The menu opened again with a tap asks to be on top in the same frame as the area does,
    /// and egui kept the order they had: the menu under the area.
    #[test]
    fn a_rows_menu_opened_again_opens_over_its_area() {
        let at = pos2(100.0, 100.0);
        for tap in [false, true] {
            let frames = [placed(), click(PointerButton::Secondary, at, true), click(PointerButton::Primary, pos2(500.0, 350.0), false), click(PointerButton::Secondary, at, tap)].concat();
            let (top, menu) = on_top_of_menu(&frames);
            assert_eq!(top, Some(menu), "tap: {tap}");
        }
    }
}

#[cfg(test)]
mod not_interested_tests {
    use egui::{Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};

    use super::{NotInterested, card_menu_contents, not_interested_id};
    use crate::model::{Card, Target, Track};
    use crate::ui::Action;

    /// What Not interested sends from `target`'s menu, clicked all the way down, with
    /// `tokens` left by Home (`None`: another page).
    fn sent(target: Target, tokens: Option<&[(&str, &str)]>) -> Vec<(Target, String)> {
        let ctx = egui::Context::default();
        let card = Card { title: "It".into(), subtitle: String::new(), thumbs: vec![], target, round: false, links: vec![], album: None, album_explicit: false };
        let tokens: Option<NotInterested> = tokens.map(|t| std::sync::Arc::new(t.iter().map(|&(k, v)| (k.to_owned(), v.to_owned())).collect()));
        let mut acts = Vec::new();
        let mut time = 0.0;
        let mut frame = |events: Vec<Event>| {
            time += 0.1;
            let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 900.0))), time: Some(time), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                if let Some(tokens) = &tokens {
                    ui.data_mut(|d| d.insert_temp(not_interested_id(), tokens.clone()));
                }
                card_menu_contents(ui, &card, false, None, &mut acts);
            });
            out.textures_delta.clear();
        };
        frame(vec![]);
        for y in 0..100 {
            let at = pos2(60.0, 4.0 + 8.0 * y as f32);
            let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            frame(vec![Event::PointerMoved(at)]);
            frame(vec![button(true)]);
            frame(vec![button(false)]);
        }
        assert!(!acts.is_empty(), "never clicked");
        let mut sent: Vec<_> = acts.into_iter().filter_map(|a| if let Action::NotInterested(t, token) = a { Some((t, token)) } else { None }).collect();
        sent.dedup();
        sent
    }

    #[test]
    fn only_a_home_item_that_carried_it_offers_not_interested() {
        let tokens: &[(&str, &str)] = &[("p:PL1", "list"), ("a:UC1", "artist"), ("v:s1", "song")];
        for (target, token) in [
            (Target::Playlist("PL1".into()), "list"),
            (Target::Artist("UC1".into()), "artist"),
            (Target::Song(Track { id: "s1".into(), ..Default::default() }), "song"),
        ] {
            assert_eq!(sent(target.clone(), Some(tokens)), [(target.clone(), token.to_owned())]);
            assert!(sent(target, None).is_empty(), "off Home");
        }
        assert!(sent(Target::Playlist("PL2".into()), Some(tokens)).is_empty());
    }
}

#[cfg(test)]
mod go_to_album_tests {
    use super::go_to_album;
    use crate::model::{Link, Track};

    #[test]
    fn a_song_naming_its_album_goes_to_it() {
        let t = Track { id: "aBhrEv5Z7uc".into(), album: Some(Link { name: "Odyssey".into(), id: Some("MPREb_83fMW9gQPxu".into()) }), ..Default::default() };
        assert_eq!(go_to_album(&t, None).as_deref(), Some("MPREb_83fMW9gQPxu"));
    }

    #[test]
    fn a_song_card_goes_to_the_album_its_menu_names() {
        let t = Track { id: "ccOWvt_7Xig".into(), ..Default::default() };
        assert_eq!(go_to_album(&t, Some("MPREb_ZVsoTQ0vbS4")).as_deref(), Some("MPREb_ZVsoTQ0vbS4"));
    }

    #[test]
    fn without_an_album_there_is_no_go_to_album() {
        let t = Track { id: "F9apex1lPEw".into(), video: true, ..Default::default() };
        assert_eq!(go_to_album(&t, None), None);
    }
}

#[cfg(test)]
mod shelf_header_tests {
    use super::{HeaderButton, shelf_header_buttons};
    use crate::theme::icon;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    /// `buttons` in the heading of a page `width` wide: which was clicked,
    /// where each is, and where the cards start.
    fn header(ctx: &egui::Context, width: f32, buttons: &[HeaderButton], events: Vec<Event>) -> (Option<usize>, Vec<Rect>, f32) {
        header_scrolling(ctx, width, (false, true), buttons, events)
    }

    /// [`header`], its shelf scrolling left and right as `arrows` say.
    fn header_scrolling(ctx: &egui::Context, width: f32, arrows: (bool, bool), buttons: &[HeaderButton], events: Vec<Event>) -> (Option<usize>, Vec<Rect>, f32) {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 400.0))), events, ..Default::default() };
        let (mut clicked, mut below) = (None, 0.0);
        let mut out = ctx.run_ui(raw, |ui| {
            clicked = shelf_header_buttons(ui, "From your library", None, None, Some(arrows), buttons, None).1;
            below = ui.cursor().top();
        });
        out.textures_delta.clear();
        let nodes = out.platform_output.accesskit_update.unwrap().nodes;
        let rects = buttons.iter().map(|b| {
            let r = nodes.iter().find_map(|(_, n)| (n.label() == Some(b.label)).then(|| n.bounds()).flatten()).unwrap();
            Rect::from_min_max(egui::pos2(r.x0 as f32, r.y0 as f32), egui::pos2(r.x1 as f32, r.y1 as f32))
        });
        (clicked, rects.collect(), below)
    }

    #[test]
    fn a_shelf_s_buttons_are_told_apart_and_keep_its_height() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let buttons = [
            HeaderButton { glyph: Some(icon::PLAY), ..HeaderButton::new("Play") },
            HeaderButton { glyph: Some(icon::SHUFFLE), ..HeaderButton::new("Shuffle") },
            HeaderButton::new("Show all"),
        ];
        let bare = header(&ctx, 900.0, &[], vec![]).2;
        let (_, wide, below) = header(&ctx, 900.0, &buttons, vec![]);
        assert!((below - bare).abs() <= 4.0, "{below} with buttons, {bare} without");
        assert!(wide[0].right() < wide[1].left() && wide[1].right() < wide[2].left(), "{wide:?}");
        for (i, r) in wide.iter().enumerate() {
            let button = |pressed| Event::PointerButton { pos: r.center(), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            header(&ctx, 900.0, &buttons, vec![Event::PointerMoved(r.center()), button(true)]);
            assert_eq!(header(&ctx, 900.0, &buttons, vec![button(false)]).0, Some(i));
        }
        // With no room for the title beside them, only those with an icon lose their label.
        let narrow = header(&ctx, 440.0, &buttons, vec![]).1;
        assert!(narrow[0].width() < wide[0].width() && narrow[1].width() < wide[1].width(), "{narrow:?}");
        assert_eq!(narrow[2].width(), wide[2].width());
    }

    #[test]
    fn a_shelf_with_nowhere_to_scroll_has_its_button_at_the_edge() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let buttons = [HeaderButton::new("Show all")];
        let right = |arrows| header_scrolling(&ctx, 900.0, arrows, &buttons, vec![]).1[0].right();
        let edge = right((false, false));
        assert!((899.0..=900.0).contains(&edge), "{edge}");
        // Left of the arrows, once there are any.
        assert!(right((false, true)) < edge - 60.0);
        assert_eq!(right((true, false)), right((false, true)));
    }
}

#[cfg(test)]
mod menu_width_tests {
    use egui::{CentralPanel, Pos2, RawInput, Rect, vec2};

    /// A 190-wide menu with a row for each of `labels`, opened from a button in the
    /// window's top right corner. For each frame: whether the menu showed (egui's first
    /// is an invisible sizing pass), how wide its rows were, and where it was.
    fn open_menu(labels: &[&str]) -> Vec<(bool, f32, Rect)> {
        let ctx = egui::Context::default();
        let mut frames = Vec::new();
        for i in 0..4 {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
            let (mut seen, mut popup) = ((false, 0.0), egui::Id::NULL);
            ctx.run_ui(raw, |ui| {
                CentralPanel::default().show(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let button = ui.button("⋮");
                        popup = egui::Popup::default_response_id(&button);
                        if i == 0 {
                            egui::Popup::open_id(ui.ctx(), popup);
                        }
                        super::menu_popup(&button).show(|ui| {
                            super::menu_body(ui, 190.0);
                            for label in labels {
                                super::menu_action(ui, None, label);
                            }
                            seen = (!ui.is_sizing_pass(), ui.min_rect().width());
                        });
                    });
                });
            })
            .textures_delta
            .clear();
            frames.push((seen.0, seen.1, ctx.memory(|m| m.area_rect(popup)).unwrap()));
        }
        frames
    }

    #[test]
    fn a_menu_grows_to_its_longest_row_from_the_first_frame_it_shows() {
        let long = "Keep this playlist downloaded on this computer";
        let frames = open_menu(&["Play next", long]);
        let ctx = egui::Context::default();
        ctx.run_ui(RawInput::default(), |_| {}).textures_delta.clear();
        let text = ctx.fonts_mut(|f| f.layout_no_wrap(long.into(), crate::theme::regular(14.0), egui::Color32::WHITE)).size().x;
        assert!(!frames[0].0, "egui sizes a menu first, unseen");
        // Sized in that pass, so it's placed for its full width when it first shows.
        assert_eq!(frames[0].2.size(), frames[1].2.size());
        for &(shown, rows, rect) in &frames[1..] {
            assert!(shown);
            assert!(rows >= text + 56.0, "rows {rows} wide for text {text} wide");
            assert_eq!(rect, frames[1].2, "it never moves");
            assert!(rect.right() <= 800.0, "it stays in the window: {rect:?}");
        }
    }

    #[test]
    fn a_menu_whose_rows_fit_keeps_its_width() {
        for (_, rows, _) in open_menu(&["Play next", "Add to queue"]) {
            assert_eq!(rows, 190.0);
        }
    }
}

#[cfg(test)]
mod menu_look_tests {
    use egui::{CentralPanel, Color32, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, epaint::RectShape, vec2};

    use crate::theme;

    /// egui's own ways to open a menu, which draw it in egui's plain frame rather than the
    /// theme's. The helpers in this file (`menu_popup`, `context_popup`, `menu_submenu`…)
    /// wrap them.
    const RAW: [&str; 13] = [
        ".context_menu(",
        ".container_context_menu(",
        "Popup::menu(",
        "Popup::context_menu(",
        "Popup::new(",
        "Popup::from_response(",
        "Popup::from_toggle_button_response(",
        "SubMenu::new(",
        "MenuButton::",
        "ComboBox::",
        ".menu_button(",
        ".menu_image",
        "color_edit_button",
    ];

    /// The helpers' own calls in this file, the only raw ones there may be.
    const OWN: [&str; 4] = [
        "egui::Popup::menu(resp).frame(theme::menu_frame(&resp.ctx.global_style()))",
        "egui::Popup::menu(resp).open_bool(open).frame(theme::menu_frame(&resp.ctx.global_style()))",
        "egui::Popup::context_menu(resp).frame(theme::menu_frame(&resp.ctx.global_style()))",
        "SubMenu::new().config(config).show(ui, response, contents);",
    ];

    /// The lines of `src` that open a menu egui's way, each with what it used.
    fn raw_menus(src: &str) -> Vec<(usize, &'static str)> {
        src.lines()
            .enumerate()
            .filter(|(_, line)| !line.trim_start().starts_with("//"))
            .flat_map(|(i, line)| RAW.iter().filter(|raw| line.contains(**raw)).map(move |raw| (i + 1, *raw)))
            .collect()
    }

    /// This file with the helpers' own calls and these tests blanked, keeping its line numbers.
    fn without_own(src: &str) -> String {
        let mut here = false;
        let lines = src.lines().map(|line| {
            here |= line == "mod menu_look_tests {";
            let skip = here || OWN.contains(&line.trim());
            here &= line != "}";
            if skip { "" } else { line }
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// A menu opened egui's way shows up as a flat box beside the theme's, as the sidebar's
    /// right-click menu did.
    #[test]
    fn every_menu_goes_through_the_themed_helpers() {
        let (mut found, mut files) = (Vec::new(), 0);
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui"))];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let mut src = std::fs::read_to_string(&path).unwrap();
                    if path.ends_with("ui/widgets.rs") {
                        src = without_own(&src);
                    }
                    found.extend(raw_menus(&src).into_iter().map(|(line, raw)| format!("{}:{line} uses {raw}", path.display())));
                }
            }
        }
        assert!(files > 20, "only {files} files looked at");
        assert!(found.is_empty(), "open these with widgets::menu_popup, context_popup or menu_submenu instead:\n{}", found.join("\n"));
    }

    #[test]
    fn the_guard_sees_the_raw_calls() {
        let hits = |src| raw_menus(src).len();
        assert_eq!(hits("resp.context_menu(|ui| rows(ui));"), 1);
        assert_eq!(hits("egui::Popup::menu(&resp).show(|ui| rows(ui));"), 1);
        assert_eq!(hits("egui::ComboBox::from_label(name)"), 1);
        assert_eq!(hits("ui.menu_button(name, |ui| rows(ui));"), 1);
        assert_eq!(hits("widgets::menu_popup(&resp).show(|ui| rows(ui));\nwidgets::context_popup(&resp).show(|ui| rows(ui));"), 0);
        assert_eq!(hits("egui::widgets::color_picker::color_edit_button_srgba(ui, &mut c, alpha);"), 1);
        assert_eq!(hits("egui::containers::menu::MenuState::from_ui(ui, |state, _| state.open_item)"), 0);
        assert_eq!(hits("// not resp.context_menu(|ui| rows(ui))"), 0);
    }

    /// Every filled box in `shapes`, with those inside groups.
    fn boxes(shape: &Shape, out: &mut Vec<RectShape>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| boxes(s, out)),
            Shape::Rect(r) => out.push(r.clone()),
            _ => {}
        }
    }

    /// Checks that a popup is painted on the frame and shadow of `theme::menu_frame`. `show`
    /// gets the button that a click of `click` opens it from, and returns the popup's id.
    #[track_caller]
    fn painted_as_menu(click: PointerButton, mut show: impl FnMut(&mut egui::Ui, &egui::Response) -> egui::Id) {
        let ctx = egui::Context::default();
        // Unlike the menu's own fill, so a frame that falls back to egui's is caught.
        ctx.all_styles_mut(|s| {
            s.visuals.window_fill = Color32::RED;
            s.visuals.menu_corner_radius = egui::CornerRadius::same(11);
        });
        let mut painted = Vec::new();
        let (mut popup, mut at) = (egui::Id::NULL, Pos2::ZERO);
        for i in 0..6 {
            let button = |pressed| Event::PointerButton { pos: at, button: click, pressed, modifiers: Modifiers::NONE };
            let events = match i {
                1 => vec![Event::PointerMoved(at), button(true)],
                2 => vec![button(false)],
                _ => Vec::new(),
            };
            // Half a second a frame: still a click, and no fade is left by the last one.
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(f64::from(i) * 0.5), events, ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                CentralPanel::default().show(ui, |ui| {
                    let button = ui.button("⋮");
                    at = button.rect.center();
                    popup = show(ui, &button);
                });
            });
            out.textures_delta.clear();
            painted.clear();
            out.shapes.iter().for_each(|s| boxes(&s.shape, &mut painted));
        }
        let rect = ctx.memory(|m| m.area_rect(popup)).expect("it opened");
        let frame = theme::menu_frame(&ctx.global_style());
        let mut want = Vec::new();
        boxes(&frame.paint(rect - frame.inner_margin - egui::epaint::MarginF32::from(frame.stroke.width)), &mut want);
        assert_eq!(want.len(), 2, "a shadow and a frame");
        for w in want {
            assert!(painted.contains(&w), "no {w:?} in {painted:?}");
        }
    }

    #[test]
    fn menus_and_submenus_are_painted_alike() {
        use super::{context_popup, menu_popup, menu_popup_bool, right_click_menu, show_submenu};
        let id = egui::Popup::default_response_id;
        painted_as_menu(PointerButton::Primary, |_, b| {
            menu_popup(b).show(|ui| ui.label("Play next"));
            id(b)
        });
        painted_as_menu(PointerButton::Primary, |_, b| {
            menu_popup_bool(b, &mut true).show(|ui| ui.label("Play next"));
            id(b)
        });
        painted_as_menu(PointerButton::Secondary, |_, b| {
            context_popup(b).show(|ui| ui.label("Play next"));
            id(b)
        });
        painted_as_menu(PointerButton::Secondary, |_, b| {
            right_click_menu(b).show(|ui| ui.label("Play next"));
            id(b)
        });
        painted_as_menu(PointerButton::Primary, |_, b| {
            let mut sub = egui::Id::NULL;
            menu_popup(b).show(|ui| {
                let row = ui.button("Sleep timer");
                sub = egui::containers::menu::SubMenu::id_from_widget_id(row.id);
                egui::containers::menu::MenuState::from_ui(ui, |state, _| state.open_item = Some(sub));
                show_submenu(ui, &row, |ui| {
                    ui.label("30 minutes");
                });
            });
            sub
        });
    }

    #[test]
    fn a_hover_popup_is_painted_as_a_menu_inside_its_rect() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.visuals.window_fill = Color32::RED);
        let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), vec2(140.0, 40.0));
        let mut out = ctx.run_ui(RawInput::default(), |ui| super::menu_panel(ui, rect, 20.0, 1.0));
        out.textures_delta.clear();
        let mut painted = Vec::new();
        out.shapes.iter().for_each(|s| boxes(&s.shape, &mut painted));
        let v = &ctx.global_style().visuals;
        let frame = RectShape::new(rect, 20.0, theme::menu_fill(), v.window_stroke, egui::StrokeKind::Inside);
        for want in [v.popup_shadow.as_shape(rect, 20.0), frame] {
            assert!(painted.contains(&want), "no {want:?} in {painted:?}");
        }
    }
}

#[cfg(test)]
mod credit_tests {
    use super::*;

    fn link(name: &str, id: Option<&str>) -> Link {
        Link { name: name.into(), id: id.map(Into::into) }
    }

    /// The row as shown, and where each credit's name sits in it.
    fn spans(text: &str, links: &[Link]) -> (String, Vec<Option<std::ops::Range<usize>>>) {
        (crate::bidi::visual(text).into_owned(), credit_spans(text, text.len(), crate::bidi::rtl_base(text), links))
    }

    #[test]
    fn a_credit_cut_short_gets_no_span() {
        // Cut to "דנה, Bob…": that Bob is the start of Bobby, not the Bob credit.
        let text = "דנה, Bobby & Bob";
        let kept = "דנה, Bob".len();
        let shown = crate::bidi::visual("דנה, Bob…").into_owned();
        let s = credit_spans(text, kept, true, &[link("דנה", None), link("Bobby", None), link("Bob", Some("UC1"))]);
        let dana = s[0].clone().expect("the name that shows keeps its span");
        assert_eq!(&shown[dana], "דנה");
        assert_eq!(s[1], None, "Bobby is cut short");
        assert_eq!(s[2], None, "Bob isn't shown at all");
    }

    #[test]
    fn namesakes_in_right_to_left_credits_each_get_their_own_place() {
        // Linked first, then an unlinked namesake: shown right to left, the linked one is
        // on the right.
        let text = "דנה ודנה";
        let links = [link("דנה", Some("UC1")), link("דנה", None)];
        let (shown, s) = spans(text, &links);
        assert_eq!(shown, "ודנה דנה");
        let right = shown.rfind("דנה").unwrap();
        assert_eq!(s[0], Some(right..right + "דנה".len()), "linked credit must be the right-hand one");
        let unlinked = s[1].clone().unwrap();
        assert_eq!(&shown[unlinked.clone()], "דנה");
        assert!(unlinked.end <= right, "unlinked credit must not overlap the linked one: {unlinked:?}");

        // The other way round, the linked one is the left-hand namesake.
        let links = [link("דנה", None), link("דנה", Some("UC1"))];
        let (_, s) = spans(text, &links);
        assert_eq!(s[0], Some(right..right + "דנה".len()));
        assert!(s[1].clone().unwrap().end <= right);
    }

    #[test]
    fn identical_right_to_left_names_never_share_a_span() {
        let text = "נועה, נועה";
        for links in [[link("נועה", Some("UC1")), link("נועה", None)], [link("נועה", None), link("נועה", Some("UC1"))]] {
            let (shown, s) = spans(text, &links);
            let (a, b) = (s[0].clone().unwrap(), s[1].clone().unwrap());
            assert_eq!((&shown[a.clone()], &shown[b.clone()]), ("נועה", "נועה"));
            assert!(a.start >= b.end, "first credit reads first, on the right: {a:?} {b:?}");
        }
    }

    #[test]
    fn latin_namesakes_in_a_right_to_left_row_keep_their_order() {
        // The Latin names stay left to right among themselves: the first Bob is on the left.
        let text = "דנה, Bob & Bob";
        let (shown, s) = spans(text, &[link("דנה", None), link("Bob", Some("UC1")), link("Bob", None)]);
        assert_eq!(shown, "Bob & Bob ,דנה");
        assert_eq!(s, vec![Some(11..17), Some(0..3), Some(6..9)]);
        let (_, s) = spans(text, &[link("דנה", None), link("Bob", None), link("Bob", Some("UC1"))]);
        assert_eq!(s, vec![Some(11..17), Some(0..3), Some(6..9)]);

        // Started in Latin, the row reads left to right: the first Bob on the left.
        let text = "Bob, דנה, Bob";
        let (shown, s) = spans(text, &[link("Bob", Some("UC1")), link("דנה", None), link("Bob", None)]);
        assert_eq!(shown, text);
        assert_eq!(s, vec![Some(0..3), Some(5..11), Some(13..16)]);
    }

    #[test]
    fn left_to_right_credits_come_in_order() {
        let (_, s) = spans("Bobby & Bob", &[link("Bobby", None), link("Bob", Some("UC1"))]);
        assert_eq!(s, vec![Some(0..5), Some(8..11)]);
        let (_, s) = spans("Bob & Bob", &[link("Bob", Some("UC1")), link("Bob", None)]);
        assert_eq!(s, vec![Some(0..3), Some(6..9)]);
    }
}

#[cfg(test)]
mod wiki_credit_tests {
    use super::split_credit;

    #[test]
    fn wikipedia_credit_comes_off_the_end_in_pieces() {
        let d = "A singer.\nBorn in 1977.\n\nFrom Wikipedia (https://en.wikipedia.org/wiki/Shakira) under Creative Commons Attribution CC-BY-SA 3.0 (http://creativecommons.org/licenses/by-sa/3.0/legalcode)\n";
        let (body, parts) = split_credit(d);
        assert_eq!(body, "A singer.\nBorn in 1977.");
        assert_eq!(
            parts,
            vec![
                ("From Wikipedia", Some("https://en.wikipedia.org/wiki/Shakira")),
                ("under Creative Commons Attribution CC-BY-SA 3.0", Some("http://creativecommons.org/licenses/by-sa/3.0/legalcode")),
            ]
        );
    }

    #[test]
    fn an_address_with_brackets_stays_whole() {
        let (body, parts) = split_credit("Bio\n\nFrom Wikipedia (https://en.wikipedia.org/wiki/Prince_(musician)) under CC (http://c.org/x).");
        assert_eq!(body, "Bio");
        assert_eq!(parts[0], ("From Wikipedia", Some("https://en.wikipedia.org/wiki/Prince_(musician)")));
        assert_eq!(parts[2], (".", None));
    }

    #[test]
    fn text_without_a_credit_is_left_alone() {
        assert_eq!(split_credit("Shaggy aka Mr. Boombastic O.D."), ("Shaggy aka Mr. Boombastic O.D.", Vec::new()));
        // A link to Wikipedia in someone's own words isn't the credit line.
        let own = "Read more at wikipedia.org/wiki/Me";
        assert_eq!(split_credit(own), (own, Vec::new()));
        // Nor is a line cut off before its address closed.
        let cut = "Bio\nFrom Wikipedia (https://en.wikipedia.org/wiki/Sh";
        assert_eq!(split_credit(cut), (cut, Vec::new()));
    }
}

#[cfg(test)]
mod hidden_song_tests {
    use std::sync::Arc;

    use super::super::hidden::Hidden;
    use super::{artist_hidden, song_hidden};

    /// Every song menu (cards, lists, now playing) reads the same hidden songs: a hidden song's
    /// menu offers Unhide, not Hide again (which would have unhidden it).
    #[test]
    fn song_menus_know_which_songs_are_hidden() {
        let ctx = egui::Context::default();
        assert!(!song_hidden(&ctx, "a"));
        let hidden = Hidden { songs: ["a".to_owned()].into(), artists: [("UC1".to_owned(), ("X".to_owned(), "UC1".to_owned()))].into(), ..Default::default() };
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("hidden-tracks"), Arc::new(hidden)));
        assert!(song_hidden(&ctx, "a"));
        assert!(!song_hidden(&ctx, "b"));
        assert!(artist_hidden(&ctx, "UC1") && !artist_hidden(&ctx, "a"));
    }
}

#[cfg(test)]
mod quick_add_tests {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, vec2};

    use super::{set_quick_add, song_action_icons, song_actions};
    use crate::model::Track;
    use crate::ui::Action;

    /// Clicks what `show` draws at each of `at`: what its Add to playlist did.
    fn click(show: impl Fn(&mut Ui, &mut Vec<Action>), playlist: Option<&str>, modifiers: Modifiers, at: impl Iterator<Item = Pos2>) -> Vec<Action> {
        let ctx = egui::Context::default();
        let mut acts = Vec::new();
        for pos in at {
            for pressed in [None, Some(true), Some(false)] {
                let events = match pressed {
                    None => vec![Event::ModifiersChanged(modifiers), Event::PointerMoved(pos)],
                    Some(pressed) => vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }],
                };
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 900.0))), events, ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    set_quick_add(ui.ctx(), playlist.map(str::to_owned));
                    show(ui, &mut acts);
                });
                output.textures_delta.clear();
            }
        }
        acts.retain(|a| matches!(a, Action::AddToPlaylist(_) | Action::QuickAddToPlaylist(_)));
        acts
    }

    #[test]
    fn only_ctrl_click_with_a_playlist_to_add_to_skips_the_dialog() {
        let t = Track { id: "t1".into(), title: "Song".into(), ..Track::default() };
        // Clicks all over the menu; only what Add to playlist did is kept.
        let row = |playlist, modifiers| click(|ui, acts| song_actions(ui, &t, None, false, None, None, acts), playlist, modifiers, (0..45).map(|y| Pos2::new(60.0, 4.0 + 8.0 * y as f32)));
        let icon = |playlist, modifiers| click(|ui, acts| song_action_icons(ui, &t, false, acts), playlist, modifiers, (0..30).map(|x| Pos2::new(5.0 + 10.0 * x as f32, 20.0)));
        for (playlist, modifiers, quick) in [
            (Some("Chill"), Modifiers::COMMAND, true),
            (Some("Chill"), Modifiers::NONE, false),
            (Some("Chill"), Modifiers::SHIFT, false),
            (None, Modifiers::COMMAND, false),
        ] {
            for acts in [row(playlist, modifiers), icon(playlist, modifiers)] {
                assert!(!acts.is_empty(), "never clicked");
                assert!(acts.iter().all(|a| matches!(a, Action::QuickAddToPlaylist(s) if s.id == "t1") == quick), "{playlist:?} {modifiers:?}");
            }
        }
    }
}

#[cfg(test)]
mod row_cursor_tests {
    use egui::{CursorIcon, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    use super::{double_click_tests::opts, track_row};
    use crate::model::Track;

    /// The cursor asked for in a frame with one song row that can be dragged, and played if
    /// `plays`.
    fn frame(ctx: &egui::Context, time: &mut f64, plays: bool, events: Vec<Event>) -> CursorIcon {
        *time += 0.02;
        let track = Track { id: "t1".into(), title: "Song".into(), ..Track::default() };
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))), time: Some(*time), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            super::super::row_drag::grip(ui, &mut None, egui::Id::unique("list"), 0, &track);
            ui.add_enabled_ui(plays, |ui| track_row(ui, &track, &opts(None), &mut Vec::new()));
        });
        output.textures_delta.clear();
        output.platform_output.cursor_icon
    }

    fn press(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }
    }

    #[test]
    fn a_press_on_a_row_keeps_the_hand() {
        for button in [PointerButton::Primary, PointerButton::Secondary] {
            let (ctx, mut time, at) = (egui::Context::default(), 0.0, Pos2::new(200.0, 30.0));
            frame(&ctx, &mut time, true, vec![Event::PointerMoved(at)]);
            assert_eq!(frame(&ctx, &mut time, true, vec![]), CursorIcon::PointingHand, "over the row");
            for events in [vec![press(at, button, true)], vec![], vec![press(at, button, false)], vec![]] {
                assert_eq!(frame(&ctx, &mut time, true, events), CursorIcon::PointingHand, "{button:?}");
            }
        }
    }

    #[test]
    fn a_song_that_cant_play_gets_no_hand() {
        let (ctx, mut time, at) = (egui::Context::default(), 0.0, Pos2::new(200.0, 30.0));
        frame(&ctx, &mut time, false, vec![Event::PointerMoved(at)]);
        for events in [vec![], vec![press(at, PointerButton::Primary, true)], vec![], vec![press(at, PointerButton::Primary, false)]] {
            assert_ne!(frame(&ctx, &mut time, false, events), CursorIcon::PointingHand);
        }
    }
}

#[cfg(test)]
mod double_click_tests {
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    use super::{Click, RowClick, RowOpts, RowPick, row_activated, row_click, row_click_does, set_double_click_to_play, track_row};
    use crate::model::Track;
    use crate::ui::queue::Picked;
    use crate::ui::{LibTab, Page, Selection};

    pub(super) fn opts(selected: Option<bool>) -> RowOpts {
        RowOpts {
            number: None,
            playlist_number: None,
            show_album: false,
            plays_col: false,
            plays: None,
            dur_w: 52.0,
            current: false,
            playing: false,
            accent: egui::Color32::RED,
            time: 0.0,
            liked: false,
            added: None,
            playlist: None,
            smart_shuffle: false,
            pick: false,
            selected,
            focused: None,
            remove: None,
            queue_remove: None,
            album_artists: false,
            replays: false,
            hidden: false,
            artist_col: false,
        }
    }

    /// One song row in a list that picks into `sel`, as `pages::list` has it, frame by frame.
    struct Harness {
        ctx: egui::Context,
        time: f64,
        page: Page,
        sel: Selection,
        mid: Pos2,
        row: Option<egui::Id>,
    }

    impl Harness {
        fn new(double_to_play: bool) -> Self {
            let ctx = egui::Context::default();
            set_double_click_to_play(&ctx, double_to_play);
            let mut h = Self { ctx, time: 0.0, page: Page::Library(LibTab::Songs), sel: Selection::default(), mid: Pos2::ZERO, row: None };
            h.frame(vec![], false);
            h
        }

        /// A frame with `events`; whether the row played, and with `transfer` a click picks
        /// for a transfer.
        fn frame(&mut self, events: Vec<Event>, transfer: bool) -> bool {
            self.time += 0.05;
            let track = Track { id: "t1".into(), title: "Song".into(), ..Track::default() };
            let (sel, page) = (&mut self.sel, &self.page);
            let (mut mid, mut row, mut played) = (Pos2::ZERO, None, false);
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 200.0))), time: Some(self.time), events, ..Default::default() };
            let mut output = self.ctx.run_ui(input, |ui| {
                mid = ui.cursor().min + vec2(200.0, 24.0);
                let selecting = sel.on(page);
                let mut o = opts(selecting.then(|| sel.rows.contains(&0)));
                o.focused = Some(sel.is_focused(page, 0));
                let resp = track_row(ui, &track, &o, &mut Vec::new());
                row = Some(resp.id);
                let click = row_click(ui, &resp, transfer, selecting, sel.active);
                played = sel.click(page, 0, None, click);
            });
            output.textures_delta.clear();
            (self.mid, self.row) = (mid, row);
            played
        }

        /// Press and let go on the row; whether it played.
        fn click(&mut self, modifiers: Modifiers) -> bool {
            self.click_at(self.mid, modifiers)
        }

        /// Where the checkbox leads the row while picking: the cover's or number's spot.
        fn on_box(&self) -> Pos2 {
            Pos2::new(self.mid.x - 190.0, self.mid.y)
        }

        /// Press and let go at `mid`; whether it played.
        fn click_at(&mut self, mid: Pos2, modifiers: Modifiers) -> bool {
            // Held through the click, as egui reads them.
            let a = self.frame(vec![Event::ModifiersChanged(modifiers), Event::PointerMoved(mid), Event::PointerButton { pos: mid, button: PointerButton::Primary, pressed: true, modifiers }], false);
            let b = self.frame(vec![Event::PointerButton { pos: mid, button: PointerButton::Primary, pressed: false, modifiers }], false);
            a || b
        }
    }

    #[test]
    fn with_double_click_to_play_a_click_highlights_without_selecting_and_a_double_click_plays() {
        let mut h = Harness::new(true);
        assert!(!h.click(Modifiers::NONE), "one click doesn't play");
        assert!(!h.sel.on(&h.page), "a plain click doesn't enter bulk selection mode");
        assert!(h.sel.rows.is_empty());
        assert!(h.sel.is_focused(&h.page, 0), "one click highlights the row");
        assert!(h.click(Modifiers::NONE), "the second click of a double one plays");
        assert!(h.sel.rows.is_empty(), "without selecting the row");
        assert!(!h.sel.is_focused(&h.page, 0), "double-click clears the highlight");
    }

    #[test]
    fn with_double_click_to_play_enter_on_the_row_plays_it() {
        let mut h = Harness::new(true);
        let row = h.row.unwrap();
        h.ctx.memory_mut(|m| m.request_focus(row));
        h.frame(vec![], false);
        let enter = Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        assert!(h.frame(vec![enter], false), "the keyboard has no double click: Enter plays");
        assert!(h.sel.rows.is_empty(), "and doesn't pick");
    }

    #[test]
    fn with_double_click_to_play_a_click_on_the_cover_plays_without_picking() {
        let mut h = Harness::new(true);
        let at = Pos2::new(h.mid.x - 180.0, h.mid.y);
        assert!(h.click_at(at, Modifiers::NONE), "clicking the cover's play icon plays on a single click");
        assert!(h.sel.rows.is_empty(), "and does not enter selection mode");
    }

    #[test]
    fn with_double_click_to_play_a_double_click_on_the_cover_plays_once() {
        let mut h = Harness::new(true);
        let at = Pos2::new(h.mid.x - 180.0, h.mid.y);
        assert!(h.click_at(at, Modifiers::NONE), "the first click plays");
        // A second Play of the song playing would pause it.
        assert!(!h.click_at(at, Modifiers::NONE), "the second click of the double one doesn't play it again");
        assert!(h.sel.rows.is_empty(), "nor picks it");
    }

    #[test]
    fn with_double_click_to_play_ctrl_click_on_the_cover_still_picks() {
        let mut h = Harness::new(true);
        let at = Pos2::new(h.mid.x - 180.0, h.mid.y);
        assert!(!h.click_at(at, Modifiers::COMMAND), "Ctrl-click on the cover still picks");
        assert_eq!(h.sel.rows, [0].into());
    }

    #[test]
    fn with_double_click_to_play_enter_plays_with_the_pointer_on_the_checkbox() {
        let mut h = Harness::new(true);
        assert!(!h.click(Modifiers::COMMAND));
        assert_eq!(h.sel.rows, [0].into());
        // Past the double click's time, with the pointer resting on the checkbox.
        h.time += 1.0;
        let (row, at) = (h.row.unwrap(), h.on_box());
        h.ctx.memory_mut(|m| m.request_focus(row));
        h.frame(vec![Event::ModifiersChanged(Modifiers::NONE), Event::PointerMoved(at)], false);
        let enter = Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        assert!(h.frame(vec![enter], false), "Enter plays, not the checkbox under the pointer");
        assert_eq!(h.sel.rows, [0].into(), "and leaves the picks alone");
    }

    #[test]
    fn with_double_click_to_play_ctrl_click_still_adds_to_the_picks() {
        let mut h = Harness::new(true);
        assert!(!h.click(Modifiers::COMMAND));
        assert_eq!(h.sel.rows, [0].into());
        assert!(!h.click(Modifiers::COMMAND), "Ctrl-click takes it back out");
        assert!(h.sel.rows.is_empty());
    }

    #[test]
    fn choosing_a_transfer_match_a_single_click_picks_it_with_double_click_to_play_on() {
        let mut h = Harness::new(true);
        let mid = h.mid;
        h.frame(vec![Event::PointerMoved(mid), Event::PointerButton { pos: mid, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }], true);
        assert!(h.frame(vec![Event::PointerButton { pos: mid, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }], true));
        assert!(h.sel.rows.is_empty());
    }

    #[test]
    fn without_double_click_to_play_a_click_plays() {
        let mut h = Harness::new(false);
        assert!(h.click(Modifiers::NONE));
        assert!(h.sel.rows.is_empty());
    }

    #[test]
    fn row_activated_waits_for_the_double_click_unless_a_transfer_match_is_being_chosen() {
        let ctx = egui::Context::default();
        set_double_click_to_play(&ctx, true);
        let track = Track { id: "t1".into(), title: "Song".into(), ..Track::default() };
        let mut time = 0.0;
        let mut frame = |events: Vec<Event>| {
            time += 0.05;
            let mut got = (Pos2::ZERO, false, false);
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 200.0))), time: Some(time), events, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                let mid = ui.cursor().min + vec2(200.0, 24.0);
                let resp = track_row(ui, &track, &opts(None), &mut Vec::new());
                got = (mid, row_activated(ui, &resp, false), row_activated(ui, &resp, true));
            });
            output.textures_delta.clear();
            got
        };
        let (mid, ..) = frame(vec![]);
        let press = |pressed| Event::PointerButton { pos: mid, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(vec![Event::PointerMoved(mid), press(true)]);
        assert_eq!(frame(vec![press(false)]), (mid, false, true), "one click: only the transfer pick");
        frame(vec![press(true)]);
        assert!(frame(vec![press(false)]).1, "a double click plays");
    }

    fn mouse() -> Click {
        Click { clicked: true, mouse: true, ..Click::default() }
    }

    #[test]
    fn what_a_click_on_a_row_does() {
        let (only, toggle, range) = (Some(RowPick::Only), Some(RowPick::Toggle), Some(RowPick::Range));
        let double = Click { double: true, ..mouse() };
        let ctrl = Click { command: true, ..mouse() };
        let shift = Click { shift: true, ..mouse() };
        let keyed = Click { clicked: true, ..Click::default() };
        let on_box = Click { on_box: true, ..mouse() };
        let on_play = Click { on_play: true, ..mouse() };
        // Double-click to play: a plain click highlights the row alone (and clears any prior
        // picks) without entering selection mode; a double one plays; clicking the cover's
        // play icon plays on a single click when not selecting.
        assert_eq!(row_click_does(mouse(), true, false, false), RowClick { pick: only, play: false });
        assert_eq!(row_click_does(mouse(), true, true, false), RowClick { pick: only, play: false });
        assert_eq!(row_click_does(double, true, true, false), RowClick { pick: None, play: true });
        assert_eq!(row_click_does(on_play, true, false, false), RowClick { pick: None, play: true });
        assert_eq!(row_click_does(Click { double: true, ..on_play }, true, false, false), RowClick { pick: None, play: false });
        assert_eq!(row_click_does(Click { command: true, ..on_play }, true, false, false), RowClick { pick: toggle, play: false });
        assert_eq!(row_click_does(keyed, true, true, false), RowClick { pick: None, play: true });
        // Ctrl and Shift add to the picks, the checkbox toggles, and the Select button's
        // mode picks with every click, a double one too.
        assert_eq!(row_click_does(ctrl, true, false, false), RowClick { pick: toggle, play: false });
        assert_eq!(row_click_does(shift, true, true, false), RowClick { pick: range, play: false });
        assert_eq!(row_click_does(on_box, true, true, false), RowClick { pick: toggle, play: false });
        assert_eq!(row_click_does(double, true, true, true), RowClick { pick: toggle, play: false });
        // The checkbox doesn't take a double click's second click, nor Enter.
        assert_eq!(row_click_does(Click { double: true, ..on_box }, true, true, false), RowClick { pick: None, play: true });
        assert_eq!(row_click_does(Click { on_box: true, ..keyed }, true, true, false), RowClick { pick: None, play: true });
        // Without it, as before: a click plays, or picks while picking.
        assert_eq!(row_click_does(mouse(), false, false, false), RowClick { pick: None, play: true });
        assert_eq!(row_click_does(keyed, false, false, false), RowClick { pick: None, play: true });
        assert_eq!(row_click_does(mouse(), false, true, false), RowClick { pick: toggle, play: false });
        assert_eq!(row_click_does(ctrl, false, false, false), RowClick { pick: toggle, play: false });
        assert_eq!(row_click_does(Click::default(), true, true, false), RowClick::default());
    }

    #[test]
    fn plain_click_highlights_anchors_shift_click_and_exits_selection() {
        let page = Page::Library(LibTab::Songs);
        let mut sel = Selection::default();
        let click = |pick| RowClick { pick: Some(pick), play: false };
        // Plain click highlights row 2 and anchors Shift-click without entering selection mode.
        sel.click(&page, 2, None, click(RowPick::Only));
        assert!(!sel.on(&page) && sel.rows.is_empty() && sel.is_focused(&page, 2));
        assert!(!sel.is_focused(&Page::Home, 2), "the highlight is the page's own");
        // Shift-click selects everything from 2 to 5 and clears the single-row highlight.
        sel.click(&page, 5, None, click(RowPick::Range));
        assert!(sel.on(&page) && !sel.is_focused(&page, 2));
        assert_eq!(sel.rows, (2..=5).collect());
        sel.click(&page, 8, None, click(RowPick::Toggle));
        assert_eq!(sel.rows, [2, 3, 4, 5, 8].into());
        // Plain click while rows are selected clears the picks and highlights row 3 alone.
        sel.click(&page, 3, None, click(RowPick::Only));
        assert!(!sel.on(&page) && sel.rows.is_empty() && sel.is_focused(&page, 3));
        // Double-click (play) clears the highlight.
        assert!(sel.click(&page, 3, None, RowClick { pick: None, play: true }));
        assert!(!sel.is_focused(&page, 3));
        // Esc and Done clear them.
        sel.click(&page, 1, None, click(RowPick::Only));
        sel.clear();
        assert!(!sel.on(&page) && !sel.is_focused(&page, 1));
    }

    #[test]
    fn in_the_queue_plain_click_highlights_anchors_shift_click_and_exits_selection() {
        let mut q = Picked::default();
        q.click(4, RowPick::Only);
        assert!(!q.on && q.rows.is_empty() && q.is_focused(4));
        q.click(6, RowPick::Range);
        assert!(q.on && !q.is_focused(4) && q.rows == [4, 5, 6].into());
        q.click(1, RowPick::Only);
        assert!(!q.on && q.rows.is_empty() && q.is_focused(1) && q.anchor == Some(1));
        q.start();
        assert!(q.mode && q.rows.is_empty() && !q.is_focused(1));
        q.click(2, RowPick::Toggle);
        q.click(2, RowPick::Toggle);
        assert!(q.rows.is_empty() && q.on);
    }
}

#[cfg(test)]
mod artist_column_tests {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    use super::{RowColumns, RowOpts, plays_galley, row_columns, track_row};
    use crate::model::{Link, Target, Track};
    use crate::ui::Action;

    #[test]
    fn off_the_columns_are_as_they_were() {
        let at = |f: f32| Some(10.0 + 800.0 * f);
        for (show_album, plays_col, title_w, album_x, plays_x) in [
            (true, true, 800.0 * 0.45, at(0.5), at(0.82)),
            (true, false, 800.0 * 0.55, at(0.6), None),
            (false, true, 800.0 * 0.78, None, at(0.82)),
            (false, false, 800.0, None, None),
        ] {
            assert_eq!(row_columns(10.0, 800.0, show_album, plays_col, false), RowColumns { title_w, artist_x: None, album_x, plays_x });
        }
        // Narrow, everything stays under the title, with the setting on or not.
        for (show_album, plays_col) in [(true, true), (true, false), (false, true), (false, false)] {
            let narrow = RowColumns { title_w: 400.0, artist_x: None, album_x: None, plays_x: None };
            assert_eq!(row_columns(10.0, 400.0, show_album, plays_col, false), narrow);
            assert_eq!(row_columns(10.0, 400.0, show_album, plays_col, true), narrow);
        }
    }

    #[test]
    fn on_a_wide_row_the_artists_get_a_column_between_the_title_and_the_rest() {
        let (x, avail) = (10.0, 600.0);
        for (show_album, plays_col) in [(true, true), (true, false), (false, true), (false, false)] {
            let c = row_columns(x, avail, show_album, plays_col, true);
            let ax = c.artist_x.expect("an artist column");
            assert!(x + c.title_w + 10.0 <= ax, "the title runs into the artists: {c:?}");
            assert_eq!(c.album_x.is_some(), show_album, "{c:?}");
            assert_eq!(c.plays_x.is_some(), plays_col, "{c:?}");
            // The next column leaves the artists room, and the album room before the plays.
            let next = c.album_x.or(c.plays_x).unwrap_or(x + avail);
            assert!(next - ax >= 120.0, "{c:?}");
            if let (Some(al), Some(p)) = (c.album_x, c.plays_x) {
                assert!(p - al >= 100.0, "{c:?}");
            }
            // The plays column lines up with rows without the artist column.
            assert_eq!(c.plays_x, row_columns(x, avail, show_album, plays_col, false).plays_x);
        }
    }

    #[test]
    fn a_long_play_count_stops_before_the_heart() {
        let ctx = egui::Context::default();
        // A row's text starts after its cover; the heart's slot starts at `text_right`.
        let x = 100.0;
        for plays in ["986M прослушиваний", "986 млн прослушиваний", "7,1 млрд прослушиваний", "986 مليون استماعاً"] {
            for avail in [530.0, 600.0, 700.0, 900.0] {
                for artist_col in [false, true] {
                    let text_right = x + avail;
                    let px = row_columns(x, avail, true, true, artist_col).plays_x.expect("a plays column");
                    let mut output = ctx.run_ui(RawInput::default(), |ui| {
                        // Before, the whole count was drawn, past the heart on rows this narrow.
                        let whole = ui.painter().layout_no_wrap(plays.to_owned(), crate::theme::regular(13.5), egui::Color32::WHITE);
                        if avail <= 600.0 && plays.starts_with("986 млн") {
                            assert!(px + whole.size().x > text_right, "{plays:?} at {avail}: the count would have fit anyway");
                        }
                        let g = plays_galley(ui, plays, px, text_right, egui::Color32::WHITE);
                        assert!(px + g.size().x <= text_right - 8.0 + 0.5, "{plays:?} at {avail}, artist column {artist_col}: ends at {} past {}", px + g.size().x, text_right - 8.0);
                        // A short one is shown whole.
                        let short = plays_galley(ui, "1M", px, text_right, egui::Color32::WHITE);
                        assert!(!super::is_elided(&short, "1M"));
                    });
                    output.textures_delta.clear();
                }
            }
        }
    }

    /// A click at `x` across the middle of a wide row (1200 points); what it did.
    fn click_at(x: f32, artist_col: bool) -> (bool, bool) {
        let ctx = egui::Context::default();
        let track = Track {
            id: "t1".into(),
            title: "Song".into(),
            artists: vec![Link { name: "Someone".into(), id: Some("UC1".into()) }, Link { name: "Another".into(), id: Some("UC2".into()) }],
            ..Track::default()
        };
        let o = RowOpts { artist_col, ..super::double_click_tests::opts(None) };
        let mut acts = Vec::new();
        // The row's middle, and whether it was clicked.
        let mut frame = |time: f64, events: Vec<Event>| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 200.0))), time: Some(time), events, ..Default::default() };
            let mut got = (0.0, false);
            let mut output = ctx.run_ui(input, |ui| {
                let resp = track_row(ui, &track, &o, &mut acts);
                got = (resp.rect.center().y, resp.clicked());
            });
            output.textures_delta.clear();
            got
        };
        let (cy, _) = frame(0.05, vec![]);
        let at = pos2(x, cy);
        let press = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let (_, a) = frame(0.1, vec![Event::PointerMoved(at), press(true)]);
        let (_, b) = frame(0.15, vec![press(false)]);
        let clicked = a || b;
        let artist = acts.iter().any(|a| matches!(a, Action::Open(Target::Artist(_))));
        (artist, clicked)
    }

    #[test]
    fn the_artist_column_links_and_every_other_click_is_the_rows() {
        let xs = (100..1000).step_by(20).map(|x| x as f32);
        let hits: Vec<(f32, bool, bool)> = xs.clone().map(|x| { let (a, r) = click_at(x, true); (x, a, r) }).collect();
        assert!(hits.iter().any(|&(_, a, _)| a), "no artist link in the column");
        for &(x, artist, row) in &hits {
            // A name opens its artist and not the row; everywhere else the row has the click.
            assert!(artist != row, "at {x}: artist {artist}, row {row}");
            // Not over the title, at the row's start.
            assert!(!artist || x > 1200.0 * 0.3, "an artist link over the title at {x}");
        }
        // Off, the names are under the title, not across the row's middle.
        for x in xs {
            assert_eq!(click_at(x, false), (false, true), "at {x}");
        }
    }

    #[test]
    fn duration_space_is_reserved_only_when_used() {
        assert_eq!(super::row_duration_width(0.0, false), 0.0);
        assert_eq!(super::row_duration_width(52.0, false), 52.0);
        assert_eq!(super::row_duration_width(0.0, true), 52.0);
        assert_eq!(super::row_duration_width(52.0, true), 52.0);
        assert_eq!(super::row_duration_width(64.0, true), 64.0);
    }

    #[test]
    fn a_list_with_some_durations_keeps_its_columns_lined_up() {
        use crate::model::{LiveKind, Track};
        let timed = Track { duration: Some(200), ..Track::default() };
        let untimed = Track { duration: None, ..Track::default() };
        let long = Track { duration: Some(36_000), ..Track::default() };
        let live = Track { live: Some(LiveKind::Live), ..Track::default() };
        let badge_w = |kind| match kind {
            LiveKind::Live => 88.0,
            LiveKind::Station => 72.0,
        };
        // Any song with a duration: every row keeps the space, so the album column lines up.
        assert_eq!(super::list_dur_w_with([&timed, &untimed], badge_w), 52.0);
        assert_eq!(super::list_dur_w_with([&untimed, &timed], badge_w), 52.0);
        // One of ten hours or more: every row gets its wider column, before it or after.
        assert_eq!(super::list_dur_w_with([&timed, &long, &untimed], badge_w), 64.0);
        assert_eq!(super::list_dur_w_with([&long, &timed], badge_w), 64.0);
        // A wider localized live badge after a 10+ hour track is still measured.
        assert_eq!(super::list_dur_w_with([&long, &live], badge_w), 88.0);
        // None has one (the home page's songs with play counts): no row keeps it.
        assert_eq!(super::list_dur_w_with([&untimed, &untimed], badge_w), 0.0);
        assert_eq!(super::list_dur_w_with(std::iter::empty::<&Track>(), badge_w), 0.0);
    }

    #[test]
    fn live_badge_column_fits_rendered_label() {
        use crate::model::{LiveKind, Track};
        let ctx = egui::Context::default();
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 100.0))), ..Default::default() };
        let live = Track { live: Some(LiveKind::Live), ..Track::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            let col = super::list_dur_w(ui, [&live]);
            let pill = super::live_pill_size(ui, LiveKind::Live, super::theme::bold(10.0)).x;
            assert!(col >= pill + 12.0, "col={col}, pill={pill}");
        });
        out.textures_delta.clear();
    }
}

