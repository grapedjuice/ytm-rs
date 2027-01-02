//! A theme's own icons: SVG path data, filled or stroked and drawn into a texture once per size.

use crate::preset::{IconMove, MoveKind};
use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};

/// Paths as closed polygons in the path's own units.
#[cfg(test)]
fn flatten(d: &str) -> Vec<Vec<[f32; 2]>> {
    flatten_paths(d, false)
}

/// `close_ends`: a path that closes ends on its first point, for a stroke to go all the way round.
fn flatten_paths(d: &str, close_ends: bool) -> Vec<Vec<[f32; 2]>> {
    let mut tokens = Tokens { s: d.as_bytes(), i: 0 };
    let mut polys: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut start_x, mut start_y) = (0.0f32, 0.0f32);
    // The last control point, for S and T.
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let mut cmd = b'M';
    let mut last = b' ';
    while let Some(next) = tokens.command_or_number() {
        if let Some(c) = next {
            cmd = c;
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            b'Z' => {
                // Z takes no numbers: one after it belongs to nothing, and would be read here for ever.
                if next.is_none() {
                    break;
                }
                if !cur.is_empty() {
                    if close_ends {
                        cur.push([start_x, start_y]);
                    }
                    polys.push(std::mem::take(&mut cur));
                }
                x = start_x;
                y = start_y;
            }
            b'M' => {
                let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else { break };
                if !cur.is_empty() {
                    polys.push(std::mem::take(&mut cur));
                }
                x = a + ox;
                y = b + oy;
                start_x = x;
                start_y = y;
                cur.push([x, y]);
                // More pairs after a move are lines.
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else { break };
                x = a + ox;
                y = b + oy;
                cur.push([x, y]);
            }
            b'H' => {
                let Some(a) = tokens.number() else { break };
                x = a + ox;
                cur.push([x, y]);
            }
            b'V' => {
                let Some(a) = tokens.number() else { break };
                y = a + oy;
                cur.push([x, y]);
            }
            b'C' | b'S' => {
                let smooth = cmd.eq_ignore_ascii_case(&b'S');
                let (x1, y1) = if smooth {
                    if matches!(last.to_ascii_uppercase(), b'C' | b'S') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) }
                } else {
                    let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else { break };
                    (a + ox, b + oy)
                };
                let (Some(a), Some(b), Some(e), Some(f)) = (tokens.number(), tokens.number(), tokens.number(), tokens.number()) else { break };
                let (x2, y2, ex, ey) = (a + ox, b + oy, e + ox, f + oy);
                for k in 1..=12 {
                    let t = k as f32 / 12.0;
                    let u = 1.0 - t;
                    cur.push([u * u * u * x + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * ex, u * u * u * y + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * ey]);
                }
                cx = x2;
                cy = y2;
                x = ex;
                y = ey;
            }
            b'Q' | b'T' => {
                let smooth = cmd.eq_ignore_ascii_case(&b'T');
                let (x1, y1) = if smooth {
                    if matches!(last.to_ascii_uppercase(), b'Q' | b'T') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) }
                } else {
                    let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else { break };
                    (a + ox, b + oy)
                };
                let (Some(e), Some(f)) = (tokens.number(), tokens.number()) else { break };
                let (ex, ey) = (e + ox, f + oy);
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let u = 1.0 - t;
                    cur.push([u * u * x + 2.0 * u * t * x1 + t * t * ex, u * u * y + 2.0 * u * t * y1 + t * t * ey]);
                }
                cx = x1;
                cy = y1;
                x = ex;
                y = ey;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(e), Some(f)) = (tokens.number(), tokens.number(), tokens.number(), tokens.flag(), tokens.flag(), tokens.number(), tokens.number()) else { break };
                let (ex, ey) = (e + ox, f + oy);
                arc(&mut cur, [x, y], [ex, ey], rx, ry, rot, large, sweep);
                x = ex;
                y = ey;
            }
            _ => break,
        }
        last = cmd;
    }
    if !cur.is_empty() {
        polys.push(cur);
    }
    polys
}

struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
}

impl Tokens<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',') {
            self.i += 1;
        }
    }
    /// `Some(Some(c))` a command, `Some(None)` a number comes next (the command repeats), `None` the end.
    fn command_or_number(&mut self) -> Option<Option<u8>> {
        self.skip();
        let c = *self.s.get(self.i)?;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            Some(Some(c))
        } else {
            Some(None)
        }
    }
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        Some(c == b'1')
    }
    fn number(&mut self) -> Option<f32> {
        self.skip();
        let begin = self.i;
        let (mut dot, mut digits) = (false, false);
        while let Some(&c) = self.s.get(self.i) {
            let at_start = self.i == begin;
            match c {
                b'+' | b'-' if at_start => {}
                b'+' | b'-' if matches!(self.s[self.i - 1], b'e' | b'E') => {}
                b'0'..=b'9' => digits = true,
                b'.' if !dot => dot = true,
                b'e' | b'E' if digits => {}
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.s[begin..self.i]).ok()?.parse().ok()
    }
}

/// An elliptical arc as line segments (the SVG spec's endpoint-to-centre conversion).
#[allow(clippy::too_many_arguments)]
fn arc(out: &mut Vec<[f32; 2]>, from: [f32; 2], to: [f32; 2], rx: f32, ry: f32, rot: f32, large: bool, sweep: bool) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        out.push(to);
        return;
    }
    let (sin, cos) = rot.to_radians().sin_cos();
    let (dx, dy) = ((from[0] - to[0]) / 2.0, (from[1] - to[1]) / 2.0);
    let (x1, y1) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let k = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if k > 1.0 {
        rx *= k.sqrt();
        ry *= k.sqrt();
    }
    let num = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let co = (num / den).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cxp, cyp) = (co * rx * y1 / ry, -co * ry * x1 / rx);
    let (cx, cy) = (cos * cxp - sin * cyp + (from[0] + to[0]) / 2.0, sin * cxp + cos * cyp + (from[1] + to[1]) / 2.0);
    let a0 = ((y1 - cyp) / ry).atan2((x1 - cxp) / rx);
    let a1 = ((-y1 - cyp) / ry).atan2((-x1 - cxp) / rx);
    let mut delta = a1 - a0;
    if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    } else if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    }
    let steps = ((delta.abs() / 0.2).ceil() as usize).clamp(2, 40);
    for i in 1..=steps {
        let a = a0 + delta * i as f32 / steps as f32;
        let (s, c) = a.sin_cos();
        out.push([cos * rx * c - sin * ry * s + cx, sin * rx * c + cos * ry * s + cy]);
    }
}

/// The outline of lines this wide with round ends and joins, as polygons all wound the same
/// way, so where they overlap the non-zero rule keeps them one shape.
fn stroke_outline(lines: &[Vec<[f32; 2]>], width: f32) -> Vec<Vec<[f32; 2]>> {
    const ROUND: usize = 16;
    let r = width / 2.0;
    let mut out = Vec::new();
    for line in lines {
        for (i, a) in line.iter().enumerate() {
            out.push((0..ROUND).map(|k| {
                let (s, c) = (-(k as f32) / ROUND as f32 * std::f32::consts::TAU).sin_cos();
                [a[0] + c * r, a[1] + s * r]
            }).collect());
            let Some(b) = line.get(i + 1) else { continue };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            if len > 0.0 {
                let (nx, ny) = (-dy / len * r, dx / len * r);
                out.push(vec![[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]]);
            }
        }
    }
    out
}

/// How much of each pixel the polygons cover, by the non-zero rule, on four lines a pixel.
fn coverage(polys: &[Vec<[f32; 2]>], w: usize, h: usize) -> Vec<f32> {
    const LINES: usize = 4;
    let mut cover = vec![0.0f32; w * h];
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for row in 0..h * LINES {
        let y = (row as f32 + 0.5) / LINES as f32;
        crossings.clear();
        for poly in polys {
            for (i, a) in poly.iter().enumerate() {
                let b = &poly[(i + 1) % poly.len()];
                if (a[1] <= y) != (b[1] <= y) {
                    crossings.push((a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]), if b[1] > a[1] { 1 } else { -1 }));
                }
            }
        }
        crossings.sort_by(|p, q| p.0.total_cmp(&q.0));
        let line = &mut cover[(row / LINES) * w..(row / LINES + 1) * w];
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding == 0 {
                continue;
            }
            let (from, to) = (pair[0].0.max(0.0), pair[1].0.min(w as f32));
            if to <= from {
                continue;
            }
            for (x, c) in line.iter_mut().enumerate().take(to.ceil() as usize).skip(from.floor() as usize) {
                let span = (x as f32 + 1.0).min(to) - (x as f32).max(from);
                *c += span.max(0.0) / LINES as f32;
            }
        }
    }
    cover
}

/// `px` wide and tall, the path fitted inside and centred.
fn rasterize(icon: &crate::preset::VectorIcon, px: usize) -> ColorImage {
    let [vw, vh] = icon.view;
    let [ox, oy] = icon.origin;
    let scale = px as f32 / vw.max(vh).max(1.0);
    let (dx, dy) = ((px as f32 - vw * scale) / 2.0 - ox * scale, (px as f32 - vh * scale) / 2.0 - oy * scale);
    let mut polys = flatten_paths(&icon.d, icon.stroke > 0.0);
    for p in polys.iter_mut().flatten() {
        let x = p[0] * scale + dx;
        *p = [if icon.flip { px as f32 - x } else { x }, p[1] * scale + dy];
    }
    if icon.stroke > 0.0 {
        polys = stroke_outline(&polys, icon.stroke * scale);
    }
    let cover = coverage(&polys, px, px);
    let pixels = cover.iter().map(|c| Color32::from_white_alpha((c.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    ColorImage { size: [px, px], source_size: Vec2::splat(px as f32), pixels }
}

/// Lucide's thumbs-down (ISC, the licence of the icon font the app ships, whose glyph the
/// song menu shows): the line across its cuff, and the hand.
const DISLIKE_CUFF: &str = "M17 14V2";
const DISLIKE_HAND: &str = "M9 18.12 10 14H4.17a2 2 0 0 1-1.92-2.56l2.33-8A2 2 0 0 1 6.5 2H20a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2.76a2 2 0 0 0-1.79 1.11L12 22a3.13 3.13 0 0 1-3-3.88Z";

/// The thumbs-down, `filled` once the song is disliked, as the heart fills once it's liked.
pub fn dislike(ui: &Ui, center: Pos2, size: f32, filled: bool, color: Color32) {
    use std::sync::OnceLock;

    if paint_rating(ui, "dislike", center, size * 1.1, color, filled.then(|| color.gamma_multiply(0.45)), filled) {
        return;
    }

    static OUTLINE: OnceLock<crate::preset::VectorIcon> = OnceLock::new();
    static FILL: OnceLock<crate::preset::VectorIcon> = OnceLock::new();
    let icon = |d: String, stroke| crate::preset::VectorIcon { view: [24.0, 24.0], origin: [0.0, 0.0], d, flip: false, stroke, moves: Vec::new(), burst: false };
    if filled {
        let fill = FILL.get_or_init(|| icon(DISLIKE_HAND.to_owned(), 0.0));
        paint_icon(ui, "thumbs-down-fill", fill, center, size, color);
    }
    let outline = OUTLINE.get_or_init(|| icon(format!("{DISLIKE_CUFF}{DISLIKE_HAND}"), 2.0));
    paint_icon(ui, "thumbs-down", outline, center, size, color);
}

/// The heart's curve, x = 16 sin³ t, y = 13 cos t − 5 cos 2t − 2 cos 3t − cos 4t, in a box
/// 34 units wide with its middle at 0, y flipped for the screen.
fn heart_curve() -> &'static [[f32; 2]] {
    static CURVE: std::sync::OnceLock<Vec<[f32; 2]>> = std::sync::OnceLock::new();
    CURVE.get_or_init(|| {
        (0..64)
            .map(|i| {
                let t = i as f32 / 64.0 * std::f32::consts::TAU;
                let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                [16.0 * t.sin().powi(3), -y - 2.5]
            })
            .collect()
    })
}

/// How much bigger than the heart its texture is: the outline lies on the curve, and half
/// of it would be cut off at the widest point.
const HEART_ROOM: f32 = 1.25;

/// The heart in a texture `px` wide, its inside or its outline `line` pixels wide.
fn heart_image(px: usize, filled: bool, line: f32) -> ColorImage {
    let s = px as f32 / HEART_ROOM / 34.0;
    let mut pts: Vec<[f32; 2]> = heart_curve().iter().map(|p| [p[0] * s + px as f32 / 2.0, p[1] * s + px as f32 / 2.0]).collect();
    let polys = if filled {
        vec![pts]
    } else {
        pts.push(pts[0]);
        stroke_outline(&[pts], line)
    };
    let pixels = coverage(&polys, px, px).iter().map(|c| Color32::from_white_alpha((c.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    ColorImage { size: [px, px], source_size: Vec2::splat(px as f32), pixels }
}

/// The heart, its inside or its 1.7-point outline. Drawn into a texture like the icons above:
/// as egui lines, each of its 64 pieces was smoothed on its own and the edge came out soft (#505).
pub fn heart(ui: &Ui, center: Pos2, size: f32, filled: bool, color: Color32) {
    let ppp = ui.ctx().pixels_per_point();
    let side = size * HEART_ROOM;
    // Sizes in steps of two pixels, so a growing heart doesn't make a texture every frame.
    let px = (((side * ppp) as usize + 1) & !1).clamp(8, 320);
    let key = egui::Id::unique(("vector-heart", filled, px, (ppp * 100.0) as u32));
    let tex = ui.ctx().data_mut(|d| d.get_temp::<TextureHandle>(key)).unwrap_or_else(|| {
        let tex = ui.ctx().load_texture(format!("icon-heart-{px}"), heart_image(px, filled, 1.7 * ppp), TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    // One texel on one screen pixel: anywhere in between, the smoothing blurs the line again.
    let min = ((center.to_vec2() * ppp - Vec2::splat(px as f32 / 2.0)).round() / ppp).to_pos2();
    let rect = Rect::from_min_size(min, Vec2::splat(px as f32 / ppp));
    ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
}

/// Lucide's pencil (ISC, like the thumbs-down above): its body, and the line across it.
const PENCIL: &str = "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zm-6.174-1.812 4 4";

/// The pencil over a playlist's own cover, for editing it. The icon font's subset
/// doesn't have it.
pub fn pencil(ui: &Ui, center: Pos2, size: f32, color: Color32) {
    lucide(ui, PENCIL, center, size, color);
}

/// Lucide 0.460's sliders-horizontal (ISC): the player bar's speed and effects button,
/// told apart from the equalizer's upright sliders.
pub const SLIDERS_HORIZONTAL: &str = "M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4";

/// Lucide's wifi-off (ISC): over a page that can't load while offline.
pub const WIFI_OFF: &str = "M12 20h.01M8.5 16.429a5 5 0 0 1 7 0M5 12.859a10 10 0 0 1 5.17-2.69M19 12.859a10 10 0 0 0-2.007-1.523M2 8.82a15 15 0 0 1 4.177-2.643M22 8.82a15 15 0 0 0-11.288-3.764M2 2l20 20";

/// Lucide's chart-no-axes-column (ISC): the Recap's.
pub const CHART: &str = "M18 20V10M12 20V4M6 20v-6";

/// Lucide's bookmark (ISC): outlined when unsaved, filled when in the library.
const BOOKMARK: &str = "M19 21l-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z";

/// Bookmark icon, outlined (`filled == false`) or solid (`filled == true`).
pub fn bookmark(ui: &Ui, center: Pos2, size: f32, filled: bool, color: Color32) {
    use std::sync::OnceLock;
    static OUTLINE: OnceLock<crate::preset::VectorIcon> = OnceLock::new();
    static FILL: OnceLock<crate::preset::VectorIcon> = OnceLock::new();
    let make = |stroke| crate::preset::VectorIcon { view: [24.0, 24.0], origin: [0.0, 0.0], d: BOOKMARK.to_owned(), flip: false, stroke, moves: Vec::new(), burst: false };
    if filled {
        paint_icon(ui, "bookmark-fill", FILL.get_or_init(|| make(0.0)), center, size, color);
    }
    paint_icon(ui, "bookmark", OUTLINE.get_or_init(|| make(2.0)), center, size, color);
}

/// Lucide's ban (ISC): Not interested's circle with a slash.
pub const BAN: &str = "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0M4.929 4.929l14.142 14.142";

/// Lucide's eye (ISC): keep controls visible in mini card lyrics mode.
pub const EYE: &str = "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0";

/// Lucide's eye-off (ISC): auto-hide controls in mini card lyrics mode.
pub const EYE_OFF: &str = "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49M14.084 14.158a3 3 0 0 1-4.242-4.242M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143M2 2l20 20";

/// Lucide's mic-vocal with a slash (ISC): synced lyrics unavailable in the mini player.
pub const MIC_VOCAL_OFF: &str = "m11 7.601-5.994 8.19a1 1 0 0 0 .1 1.298l.817.818a1 1 0 0 0 1.314.087L15.09 12M16.5 21.174C15.5 20.5 14.372 20 13 20c-2.058 0-3.928 2.356-6 2-2.072-.356-2.775-3.369-1.5-4.5M11 7a5 5 0 1 0 10 0a5 5 0 1 0 -10 0M2 2l20 20";

/// Lucide's arrow-up-down (ISC): the compact Sort button in a list's header.
pub const ARROW_UP_DOWN: &str = "M21 16l-4 4-4-4M17 20V4M3 8l4-4 4 4M7 4v16";

/// Shuffle arrows paired with a small four-point sparkle to mark Smart shuffle.
pub const SMART_SHUFFLE: &str = "M2 18h1.4c1.3 0 2.5-.6 3.3-1.7l6.1-8.6c.7-1.1 2-1.7 3.3-1.7H22M18 2l4 4-4 4M22 18h-5.9c-1.3 0-2.6-.7-3.3-1.8l-.5-.8M18 14l4 4-4 4M5.5 3.2v6.6M2.2 6.5h6.6";

/// Lucide's radio-tower (ISC): the artist page's Station button, told apart from Radio.
pub const RADIO_TOWER: &str = "M4.9 16.1C1 12.2 1 5.8 4.9 1.9M7.8 4.7a6.14 6.14 0 0 0-.8 7.5M10 9a2 2 0 1 0 4 0a2 2 0 1 0 -4 0M16.2 4.8c2 2 2.26 5.11.8 7.47M19.1 1.9a9.96 9.96 0 0 1 0 14.1M9.5 18h5M8 22l4-11 4 11";

/// A Lucide icon (ISC) the icon font hasn't got, by its path data, stroked as the font's are.
pub fn lucide(ui: &Ui, d: &'static str, center: Pos2, size: f32, color: Color32) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    static ICONS: OnceLock<Mutex<HashMap<&'static str, &'static crate::preset::VectorIcon>>> = OnceLock::new();
    let icon = *ICONS.get_or_init(Mutex::default).lock().unwrap().entry(d).or_insert_with(|| {
        Box::leak(Box::new(crate::preset::VectorIcon { view: [24.0, 24.0], origin: [0.0, 0.0], d: d.to_owned(), flip: false, stroke: 2.0, moves: Vec::new(), burst: false }))
    });
    paint_icon(ui, "lucide", icon, center, size, color);
}

fn paint_icon(ui: &Ui, name: &str, icon: &crate::preset::VectorIcon, center: Pos2, size: f32, color: Color32) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(icon_texture(ui, name, icon, size), Rect::from_center_size(center, vec2(size, size)), uv, color);
}

fn icon_texture(ui: &Ui, name: &str, icon: &crate::preset::VectorIcon, size: f32) -> egui::TextureId {
    let ppp = ui.ctx().pixels_per_point();
    // Sizes in steps of two pixels, so a growing icon doesn't make a texture every frame.
    let px = (((size * ppp) as usize + 1) & !1).clamp(8, 256);
    let key = egui::Id::unique(("vector-icon", icon.d.as_ptr() as usize, icon.d.len(), px));
    let tex = ui.ctx().data_mut(|d| d.get_temp::<TextureHandle>(key)).unwrap_or_else(|| {
        let tex = ui.ctx().load_texture(format!("icon-{name}-{px}"), rasterize(icon, px), TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
        tex
    });
    tex.id()
}

impl IconMove {
    fn at(&self, t: f32) -> f32 {
        let Some(last) = self.keys.len().checked_sub(1) else { return self.how.rest() };
        let x = ((t - self.delay) / self.secs.max(0.01)).clamp(0.0, 1.0) * last as f32;
        let i = (x as usize).min(last.saturating_sub(1));
        egui::lerp(self.keys[i]..=self.keys[(i + 1).min(last)], crate::theme::ease_in_out(x - i as f32))
    }
}

/// The longest a theme's gesture plays, in seconds: an icon is never left moving.
const LONGEST: f32 = 3.0;

/// The most pieces an icon is cut into, each with a texture of its own. One with more is a
/// single piece.
const MAX_PIECES: usize = 16;

/// An icon as its gesture draws it.
struct Parts {
    /// Its pieces, each with the number a theme's moves know it by.
    pieces: Vec<(usize, crate::preset::VectorIcon)>,
    /// The inside of its first shape, for a rating that's been given.
    inside: Option<crate::preset::VectorIcon>,
}

/// Cuts an icon at each move (`M` or `m`) of its path. In a filled one a hole stays with the
/// shape it's in: drawn apart, it would be a solid shape over it.
fn parts(icon: &crate::preset::VectorIcon) -> Parts {
    let lines = icon.stroke > 0.0;
    let shapes = flatten_paths(&icon.d, lines);
    if shapes.len() > MAX_PIECES {
        let inside = if lines { shape_icon(icon, [&shapes[0]], 0.0) } else { icon.clone() };
        return Parts { pieces: vec![(0, icon.clone())], inside: Some(inside) };
    }
    // A line has no inside to be a hole, unless it ends where it starts.
    let open = |s: &[[f32; 2]]| s.first().zip(s.last()).is_none_or(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) > 0.01);
    let hole_in: Vec<Option<usize>> = (0..shapes.len()).map(|i| if lines && open(&shapes[i]) { None } else { hole_in(&shapes, i) }).collect();
    let with_holes = |i: usize| shapes.iter().enumerate().filter(move |&(j, _)| j == i).chain(shapes.iter().enumerate().filter(|&(j, _)| hole_in[j] == Some(i))).map(|(_, s)| s).collect::<Vec<_>>();
    let inside = (!shapes.is_empty()).then(|| shape_icon(icon, with_holes(0), 0.0));
    let pieces = if icon.moves.iter().all(|m| m.pieces.is_empty()) {
        vec![(0, icon.clone())]
    } else if lines {
        shapes.iter().enumerate().map(|(i, s)| (i, shape_icon(icon, [s], icon.stroke))).collect()
    } else {
        (0..shapes.len()).filter(|&i| hole_in[i].is_none()).map(|i| (i, shape_icon(icon, with_holes(i), 0.0))).collect()
    };
    Parts { pieces, inside }
}

/// An icon of only these of `icon`'s shapes.
fn shape_icon<'a>(icon: &crate::preset::VectorIcon, shapes: impl IntoIterator<Item = &'a Vec<[f32; 2]>>, stroke: f32) -> crate::preset::VectorIcon {
    use std::fmt::Write;

    let mut d = String::new();
    for shape in shapes {
        for (i, [x, y]) in shape.iter().enumerate() {
            let _ = write!(d, "{}{x} {y}", if i == 0 { 'M' } else { 'L' });
        }
    }
    crate::preset::VectorIcon { d, stroke, moves: Vec::new(), ..icon.clone() }
}

/// The shape that `shapes[i]` is a hole in, if it's one: the smallest round it that goes the
/// other way, where the two cancel out.
fn hole_in(shapes: &[Vec<[f32; 2]>], i: usize) -> Option<usize> {
    let at = *shapes[i].first()?;
    let own = area(&shapes[i]);
    let turn = if own > 0.0 { 1 } else { -1 };
    let around: Vec<(usize, i32)> = (0..shapes.len()).filter(|&j| j != i && area(&shapes[j]).abs() > own.abs()).map(|j| (j, winding(&shapes[j], at))).collect();
    if own == 0.0 || turn + around.iter().map(|&(_, w)| w).sum::<i32>() != 0 {
        return None;
    }
    around.iter().filter(|&&(_, w)| w * turn < 0).map(|&(j, _)| j).min_by(|&a, &b| area(&shapes[a]).abs().total_cmp(&area(&shapes[b]).abs()))
}

/// A shape's area, negative when it goes round the other way.
fn area(shape: &[[f32; 2]]) -> f32 {
    shape.iter().zip(shape.iter().cycle().skip(1)).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>() / 2.0
}

/// How many times a shape goes round a point, with the sign of its [`area`].
fn winding(shape: &[[f32; 2]], [x, y]: [f32; 2]) -> i32 {
    let side = |a: &[f32; 2], b: &[f32; 2]| (b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1]);
    shape
        .iter()
        .zip(shape.iter().cycle().skip(1))
        .map(|(a, b)| match (a[1] <= y, b[1] <= y) {
            (true, false) if side(a, b) > 0.0 => 1,
            (false, true) if side(a, b) < 0.0 => -1,
            _ => 0,
        })
        .sum()
}

/// The theme's own icon by this name. A playlist without one takes the queue's, as the two
/// share an icon everywhere else.
fn themed<'a>(icons: &'a std::collections::HashMap<String, crate::preset::VectorIcon>, name: &str) -> Option<&'a crate::preset::VectorIcon> {
    icons.get(name).or_else(|| icons.get("up_next").filter(|_| name == "playlist"))
}

/// Draws the theme's own icon for this glyph, if it has one, which plays its gesture when `go`
/// turns on (the pointer comes over its row). `id` keeps when it did.
pub fn paint_living(ui: &Ui, id: egui::Id, go: bool, glyph: char, center: Pos2, size: f32, color: Color32) -> bool {
    let Some(name) = name_of(glyph) else { return false };
    let Some(icon) = themed(&crate::preset::active().app.icons, name) else { return false };
    let now = ui.input(|i| i.time);
    let id = id.with("gesture");
    let (was, mut start) = ui.ctx().data(|d| d.get_temp::<(bool, f64)>(id)).unwrap_or((false, f64::NEG_INFINITY));
    if go && !was && gesture_over(&icon.moves, now - start) {
        start = now;
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, (go, start)));
    draw_living(ui, name, icon, now - start, center, size, color, None);
    true
}

/// An icon the pointer is on, or was until its gesture ends.
#[derive(Clone)]
struct Living {
    name: String,
    center: Pos2,
    start: f64,
    moves: std::sync::Arc<[IconMove]>,
    /// The last frame the pointer was on it.
    frame: u64,
}

/// Draws the theme's own icon by this name, if it has one, which plays its gesture when the
/// pointer comes over it. `fill`: the inside of its first shape in this color. `rated`: it's a
/// rating that's been given, which a fill alone doesn't say: a song row's empty heart fills
/// under the pointer.
#[allow(clippy::too_many_arguments)]
pub fn paint_rating(ui: &Ui, name: &str, center: Pos2, size: f32, color: Color32, fill: Option<Color32>, rated: bool) -> bool {
    let Some(icon) = themed(&crate::preset::active().app.icons, name) else { return false };
    paint_rated(ui, name, icon, center, size, color, fill, rated);
    true
}

#[allow(clippy::too_many_arguments)]
fn paint_rated(ui: &Ui, name: &str, icon: &crate::preset::VectorIcon, center: Pos2, size: f32, color: Color32, fill: Option<Color32>, rated: bool) {
    let (now, frame) = (ui.input(|i| i.time), ui.ctx().cumulative_frame_nr());
    let on = ui.rect_contains_pointer(Rect::from_center_size(center, Vec2::splat(size + 14.0)));
    if icon.moves.is_empty() && !icon.burst && fill.is_none() {
        paint_icon(ui, name, icon, center, size, color);
        return;
    }
    let clicked = on && ui.input(|i| i.pointer.primary_clicked());
    let id = egui::Id::unique("living-icons");
    let since = ui.ctx().data_mut(|d| {
        let all = d.get_temp_mut_or_default::<Vec<Living>>(id);
        all.retain(|l| frame.saturating_sub(l.frame) < 2 || !gesture_over(&l.moves, now - l.start));
        // It may have moved a little since: a button grows, a row slides.
        let mine = all.iter_mut().find(|l| l.name == name && l.center.distance(center) < 12.0);
        match mine {
            Some(l) => {
                if on {
                    if clicked || frame.saturating_sub(l.frame) > 1 && gesture_over(&l.moves, now - l.start) {
                        l.start = now;
                    }
                    l.frame = frame;
                }
                l.center = center;
                now - l.start
            }
            None if on => {
                all.push(Living { name: name.to_owned(), center, start: now, moves: icon.moves.clone().into(), frame });
                0.0
            }
            None => f64::INFINITY,
        }
    });
    draw_living(ui, name, icon, since, center, size, color, fill);
    if icon.burst {
        // Only once the rating shows: signed out, a click leaves the icon empty. And only on
        // the way in: taking one back isn't a party.
        let asked_id = egui::Id::unique(("rating-asked", name != "dislike"));
        if clicked {
            let asked = (!rated).then_some((center, now));
            ui.ctx().data_mut(|d| d.insert_temp(asked_id, asked));
        }
        let asked = ui.ctx().data(|d| d.get_temp::<Option<(Pos2, f64)>>(asked_id)).flatten();
        let landed = rating_landed(asked, center, now, rated);
        if landed {
            ui.ctx().data_mut(|d| d.insert_temp(asked_id, None::<(Pos2, f64)>));
        }
        burst(ui, name != "dislike", landed, center, size, now);
    }
}

/// [`paint_rating`] for an icon that isn't one.
pub fn paint_hovered(ui: &Ui, name: &str, center: Pos2, size: f32, color: Color32) -> bool {
    paint_rating(ui, name, center, size, color, None, false)
}

/// Whether the rating `asked` for with a click on the icon at `center` now shows there
/// (`rated`): soon after, or it's another song's.
fn rating_landed(asked: Option<(Pos2, f64)>, center: Pos2, now: f64, rated: bool) -> bool {
    rated && asked.is_some_and(|(at, t)| at.distance(center) <= 12.0 && now - t <= 2.0)
}

/// How long a rating's burst takes, in seconds.
const BURST: f32 = 1.1;

/// What flies off a rating's button as it's clicked: confetti for a like, and for a dislike
/// the pieces of a heart, falling.
fn burst(ui: &Ui, like: bool, go: bool, center: Pos2, size: f32, now: f64) {
    let id = egui::Id::unique(("rating-burst", like));
    if go && !crate::theme::anim_off() {
        ui.ctx().data_mut(|d| d.insert_temp(id, (center, now)));
    }
    let Some((at, start)) = ui.ctx().data(|d| d.get_temp::<(Pos2, f64)>(id)) else { return };
    let t = (now - start) as f32 * crate::theme::anim_speed() / BURST;
    if !(0.0..1.0).contains(&t) || at.distance(center) > 12.0 {
        return;
    }
    ui.ctx().request_repaint();
    // Over everything: the player bar would cut it off.
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, id));
    let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(crate::theme::RED);
    let gray = Color32::from_gray(150);
    let colors = if like { [accent, Color32::from_rgb(255, 197, 107), Color32::from_rgb(95, 234, 217), Color32::WHITE] } else { [gray, accent, gray, Color32::from_gray(210)] };
    let fade = ((1.0 - t) * 1.6).min(0.85);
    let out = crate::theme::ease_out(t);
    if like && t < 0.5 {
        painter.circle_stroke(at, size * (0.5 + 0.7 * crate::theme::ease_out(t * 2.0)), egui::Stroke::new(1.5 * (1.0 - t * 2.0), accent));
    }
    let n = if like { 12 } else { 6 };
    for i in 0..n {
        // The same scatter every time, uneven enough to look thrown.
        let odd = (i * 7 % 5) as f32 / 4.0;
        let turn = i as f32 / n as f32;
        let (away, drop) = if like {
            let a = turn * std::f32::consts::TAU + odd * 0.3;
            (vec2(a.cos(), a.sin()) * size * (1.0 + 0.9 * odd) * out, size * t * t)
        } else {
            (vec2((turn - 0.45) * 2.4, -0.5 * odd * (1.0 - t)) * size * out, size * (1.4 + odd) * t * t)
        };
        let c = at + away + vec2(0.0, drop);
        let side = egui::emath::Rot2::from_angle(turn * 9.0 + t * (5.0 + 4.0 * odd));
        let (w, h) = (size * 0.09, size * if i % 3 == 0 { 0.09 } else { 0.17 });
        let corners = [vec2(-w, -h), vec2(w, -h), vec2(w, h), vec2(-w, h)];
        // A dislike's are shards: three corners, not four.
        let pts = corners[..if like { 4 } else { 3 }].iter().map(|&p| c + side * p).collect();
        painter.add(egui::Shape::convex_polygon(pts, colors[i % 4].gamma_multiply(fade), egui::Stroke::NONE));
    }
}

/// Whether the gesture that started `since` seconds ago has ended.
fn gesture_over(moves: &[IconMove], since: f64) -> bool {
    let t = since as f32 * crate::theme::anim_speed();
    crate::theme::anim_off() || t >= LONGEST || moves.iter().all(|k| t >= k.secs + k.delay)
}

/// Draws an icon as its gesture has it `since` seconds from its start.
#[allow(clippy::too_many_arguments)]
fn draw_living(ui: &Ui, name: &str, icon: &crate::preset::VectorIcon, since: f64, center: Pos2, size: f32, color: Color32, fill: Option<Color32>) {
    use std::sync::Arc;

    let over = gesture_over(&icon.moves, since);
    if over && fill.is_none() {
        paint_icon(ui, name, icon, center, size, color);
        return;
    }
    if !over {
        ui.ctx().request_repaint();
    }
    let key = egui::Id::unique(("icon-parts", icon.d.as_ptr() as usize, icon.d.len()));
    let parts = ui.ctx().data(|d| d.get_temp::<Arc<Parts>>(key)).unwrap_or_else(|| {
        let parts = Arc::new(parts(icon));
        ui.ctx().data_mut(|d| d.insert_temp(key, parts.clone()));
        parts
    });
    let t = since as f32 * crate::theme::anim_speed();
    let mut drawn: Vec<(usize, &crate::preset::VectorIcon, Color32)> = Vec::new();
    if over {
        drawn.push((0, icon, color));
    } else {
        drawn.extend(parts.pieces.iter().map(|(i, p)| (*i, p, color)));
    }
    if let (Some(inside), Some(fill)) = (&parts.inside, fill) {
        // Under the lines of an icon that's drawn in lines, and over one that's solid already.
        let at = if icon.stroke > 0.0 { 0 } else { drawn.len() };
        drawn.insert(at, (0, inside, fill));
    }
    for (i, part, color) in drawn {
        let mut corners = [[0.0f32, 0.0f32], [24.0, 0.0], [24.0, 24.0], [0.0, 24.0]];
        let mut shown = 1.0;
        // The last ones first: an eye blinks, then tilts with its mask.
        for k in icon.moves.iter().rev().filter(|k| !over && (k.pieces.is_empty() || k.pieces.contains(&i))) {
            let v = k.at(t);
            for c in &mut corners {
                let (x, y) = (c[0] - k.around[0], c[1] - k.around[1]);
                let (x, y) = match k.how {
                    MoveKind::Turn => {
                        let (s, c) = v.to_radians().sin_cos();
                        (x * c - y * s, x * s + y * c)
                    }
                    MoveKind::Wave => (x, y + x * v.to_radians().tan()),
                    MoveKind::Slide => (x + v, y),
                    MoveKind::Lift => (x, y + v),
                    MoveKind::Tall => (x, y * v),
                    MoveKind::Grow => (x * v, y * v),
                    MoveKind::Show => (x, y),
                };
                *c = [x + k.around[0], y + k.around[1]];
            }
            if matches!(k.how, MoveKind::Show) {
                shown *= v;
            }
        }
        let mut mesh = egui::Mesh::with_texture(icon_texture(ui, name, part, size));
        for (c, uv) in corners.into_iter().zip([pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)]) {
            let pos = center + vec2(c[0] - 12.0, c[1] - 12.0) * (size / 24.0);
            mesh.vertices.push(egui::epaint::Vertex { pos, uv, color: color.gamma_multiply(shown) });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        ui.painter().add(mesh);
    }
}

/// The name a theme gives the icon drawn for this glyph.
pub fn name_of(glyph: char) -> Option<&'static str> {
    use crate::theme::icon;
    Some(match glyph {
        icon::HOUSE => "home",
        icon::COMPASS => "explore",
        icon::LIBRARY => "library",
        icon::USERS => "listen_together",
        icon::CHART => "recap",
        icon::SEARCH => "search",
        icon::SETTINGS => "settings",
        icon::PLAY => "play",
        icon::PAUSE => "pause",
        icon::SHUFFLE => "shuffle",
        icon::REPEAT => "repeat",
        icon::REPEAT_1 => "repeat_one",
        icon::VOLUME_2 => "volume",
        icon::VOLUME_1 => "volume_low",
        icon::VOLUME_X => "mute",
        icon::HEART => "like",
        icon::THUMBS_DOWN => "dislike",
        icon::MUSIC => "song",
        icon::USER => "artist",
        icon::DISC_3 => "album",
        icon::RADIO => "mix",
        icon::DOWNLOAD => "download",
        icon::LIST_PLUS => "add",
        icon::PLAYLIST => "playlist",
        icon::SKIP_BACK => "previous",
        icon::SKIP_FORWARD => "next",
        icon::LIST_MUSIC => "up_next",
        icon::MIC_VOCAL => "lyrics",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A move goes through its values in order, waits for its delay, and with none does nothing.
    #[test]
    fn a_move_goes_through_its_values() {
        let m: IconMove = serde_json::from_str(r#"{"how": "turn", "keys": [0, 20, 0], "secs": 1, "delay": 0.5}"#).unwrap();
        assert_eq!([0.0, 0.5, 1.0, 1.5, 9.0].map(|t| m.at(t)), [0.0, 0.0, 20.0, 0.0, 0.0]);
        let none: IconMove = serde_json::from_str(r#"{"how": "grow", "keys": [], "secs": 0}"#).unwrap();
        assert_eq!(none.at(0.3), 1.0);
    }

    /// Confetti comes with a rating that was clicked and shows, not with a click alone, a liked
    /// song coming on, or another row's.
    #[test]
    fn a_burst_waits_for_the_rating() {
        let at = pos2(50.0, 50.0);
        assert!(rating_landed(Some((at, 1.0)), at, 1.1, true));
        assert!(!rating_landed(Some((at, 1.0)), at, 1.1, false));
        assert!(!rating_landed(None, at, 1.1, true));
        assert!(!rating_landed(Some((at, 1.0)), at, 9.0, true));
        assert!(!rating_landed(Some((at, 1.0)), pos2(50.0, 90.0), 1.1, true));
    }

    /// An icon that moves its first piece.
    fn moving(d: &str, stroke: f32) -> crate::preset::VectorIcon {
        let moves = serde_json::from_str(r#"[{"pieces": [0], "how": "turn", "keys": [0, 9, 0], "secs": 1}]"#).unwrap();
        crate::preset::VectorIcon { stroke, moves, ..icon(d) }
    }

    /// How much of the middle of an icon 10 wide is covered.
    fn middle(icon: &crate::preset::VectorIcon) -> u8 {
        rasterize(icon, 20).pixels[10 * 20 + 10].a()
    }

    /// A path of thousands of shapes isn't thousands of textures.
    #[test]
    fn an_icon_is_cut_into_a_few_pieces_at_most() {
        assert_eq!(parts(&moving(&"M1 1H2".repeat(MAX_PIECES), 1.0)).pieces.len(), MAX_PIECES);
        for stroke in [0.0, 1.0] {
            let many = parts(&moving(&"M1 1H2V2Z".repeat(2_000), stroke));
            assert_eq!(many.pieces.len(), 1);
            assert!(many.inside.is_some());
        }
        // And its holes stay.
        let ring = parts(&moving(&format!("M0 0H10V10H0ZM3 3V7H7V3Z{}", "M1 1H2V2Z".repeat(MAX_PIECES)), 0.0));
        assert_eq!(middle(ring.inside.as_ref().unwrap()), 0);
    }

    /// A hole stays one while its icon moves, and once it's filled for a rating.
    #[test]
    fn a_hole_stays_with_its_shape() {
        let ring = "M0 0H10V10H0ZM3 3V7H7V3Z";
        let cut = parts(&moving(&format!("{ring}M1 1H2V2Z"), 0.0));
        // The last one goes round the same way as the outside, so it's solid and no hole.
        assert_eq!(cut.pieces.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 2]);
        assert_eq!(middle(&cut.pieces[0].1), 0);
        assert_eq!(middle(cut.inside.as_ref().unwrap()), 0);
        // Drawn in lines, its pieces are its lines, and only the inside has the hole.
        let cut = parts(&moving(ring, 1.0));
        assert_eq!(cut.pieces.len(), 2);
        assert_eq!(middle(cut.inside.as_ref().unwrap()), 0);
        // A dot in a hole is a shape of its own.
        let target = parts(&moving("M0 0H10V10H0ZM2 2V8H8V2ZM4 4H6V6H4Z", 0.0));
        assert_eq!(target.pieces.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 2]);
    }

    /// A line across a shape is no hole in it.
    #[test]
    fn a_line_over_a_shape_leaves_its_inside_whole() {
        let cut = parts(&moving("M0 0H10V10H0ZM5 1L3 5H7L5 9", 1.0));
        assert_eq!(middle(cut.inside.as_ref().unwrap()), 255);
    }

    /// Relative moves cut a path as absolute ones do, from the first.
    #[test]
    fn a_path_of_relative_moves_is_cut_and_filled() {
        for (relative, absolute) in [("m1 1h8v8h-8z", "M1 1H9V9H1Z"), ("m1 1h8v8h-8zm2 2v2h2z", "M1 1H9V9H1ZM3 3V5H5Z")] {
            let (a, b) = (parts(&moving(relative, 1.0)), parts(&moving(absolute, 1.0)));
            let paths = |p: &Parts| p.pieces.iter().map(|(i, p)| (*i, p.d.clone())).collect::<Vec<_>>();
            assert_eq!(paths(&a), paths(&b));
            assert_eq!(a.inside.unwrap().d, b.inside.unwrap().d);
        }
        assert_eq!(middle(parts(&moving("m1 1h8v8h-8z", 1.0)).inside.as_ref().unwrap()), 255);
    }

    /// A song row's empty heart fills under the pointer: clicked there, it still gets its
    /// confetti once the like shows. One that was liked already gets none.
    #[test]
    fn a_heart_filled_on_hover_still_bursts_once_liked() {
        use egui::{Event, Modifiers, PointerButton, RawInput};

        let heart = crate::preset::VectorIcon { burst: true, ..icon("M0 0H10V10H0Z") };
        let at = pos2(50.0, 50.0);
        let click = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for liked_before in [false, true] {
            let ctx = egui::Context::default();
            let mut time = 0.0;
            let mut frame = |events, rated| {
                time += 0.1;
                let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(200.0))), time: Some(time), events, ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| paint_rated(ui, "like", &heart, at, 16.0, Color32::WHITE, Some(Color32::GRAY), rated));
                out.textures_delta.clear();
                out.shapes.iter().filter(|s| matches!(s.shape, egui::Shape::Path(_))).count()
            };
            frame(vec![Event::PointerMoved(at)], liked_before);
            frame(vec![click(true)], liked_before);
            assert_eq!(frame(vec![click(false)], liked_before), 0);
            frame(vec![], true);
            assert_eq!(frame(vec![], true) > 0, !liked_before);
        }
    }

    /// An icon with no moves is still, and one with a move that never ends stops anyway.
    #[test]
    fn a_gesture_always_ends() {
        assert!(gesture_over(&[], 0.0));
        let long: IconMove = serde_json::from_str(r#"{"how": "turn", "keys": [0, 360], "secs": 1e9}"#).unwrap();
        assert!(!gesture_over(std::slice::from_ref(&long), 0.1));
        assert!(gesture_over(&[long], 600.0));
    }

    /// A theme that only has the queue's icon keeps it on playlists, and nowhere else.
    #[test]
    fn a_playlist_falls_back_to_the_queues_icon() {
        let mut icons = std::collections::HashMap::from([("up_next".to_owned(), icon("M1 1H2"))]);
        let d = |icons: &_, name| themed(icons, name).map(|i| i.d.clone());
        assert_eq!(d(&icons, "playlist").as_deref(), Some("M1 1H2"));
        assert_eq!(d(&icons, "album"), None);
        icons.insert("playlist".into(), icon("M3 3H4"));
        assert_eq!(d(&icons, "playlist").as_deref(), Some("M3 3H4"));
    }

    /// Every page in the sidebar takes the theme's own icon.
    #[test]
    fn a_theme_names_each_sidebar_page() {
        use crate::theme::icon;
        let names = [icon::HOUSE, icon::COMPASS, icon::LIBRARY, icon::USERS, icon::CHART].map(name_of);
        assert_eq!(names, ["home", "explore", "library", "listen_together", "recap"].map(Some));
    }

    /// The pencil reads as its body and the line across it, all inside Lucide's 24×24.
    #[test]
    fn the_pencil_is_its_body_and_a_line() {
        let polys = flatten(PENCIL);
        assert_eq!(polys.len(), 2, "{polys:?}");
        assert!(polys.iter().flatten().all(|p| (0.0..=24.0).contains(&p[0]) && (0.0..=24.0).contains(&p[1])));
        // The line across it, from (15, 5) to (19, 9).
        let line = &polys[1];
        assert!((line[0][0] - 15.0).abs() < 0.01 && (line[0][1] - 5.0).abs() < 0.01, "{line:?}");
        assert!((line[line.len() - 1][0] - 19.0).abs() < 0.01 && (line[line.len() - 1][1] - 9.0).abs() < 0.01, "{line:?}");
    }

    fn icon(d: &str) -> crate::preset::VectorIcon {
        crate::preset::VectorIcon { view: [10.0, 10.0], origin: [0.0, 0.0], d: d.into(), flip: false, stroke: 0.0, moves: Vec::new(), burst: false }
    }

    #[test]
    fn compact_numbers_and_implicit_lines_parse() {
        let polys = flatten("M1-1.5.5 2zm1 1h1v1z");
        assert_eq!(polys.len(), 2);
        assert_eq!(polys[0], vec![[1.0, -1.5], [0.5, 2.0]]);
        assert_eq!(polys[0].len(), 2);
    }

    #[test]
    fn the_thumbs_down_fills_its_box_like_the_heart_beside_it() {
        let points: Vec<[f32; 2]> = flatten(DISLIKE_HAND).into_iter().flatten().collect();
        let (min_x, max_x) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
        let (min_y, max_y) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        // Lucide's 24-unit box with its 2-unit margin, the shape centred in it.
        assert!((2.0..2.5).contains(&min_x) && (21.9..22.1).contains(&max_x), "x {min_x}..{max_x}");
        assert!((1.9..2.1).contains(&min_y) && (21.9..22.1).contains(&max_y), "y {min_y}..{max_y}");
        let cover: f32 = rasterize(&crate::preset::VectorIcon { view: [24.0, 24.0], origin: [0.0, 0.0], d: DISLIKE_HAND.into(), flip: false, stroke: 0.0, moves: Vec::new(), burst: false }, 24).pixels.iter().map(|p| f32::from(p.a()) / 255.0).sum();
        // A hand, not a sliver or the whole box.
        assert!((150.0..300.0).contains(&cover), "covers {cover} of 576 px");
    }

    /// The heart's outline fits in its texture with room to spare, and its line is solid
    /// somewhere: a soft edge all the way round never reaches full cover (#505).
    #[test]
    fn the_heart_outline_is_whole_and_solid() {
        for px in [18, 24, 48] {
            let img = heart_image(px, false, 1.7);
            let a = |x: usize, y: usize| img.pixels[y * px + x].a();
            assert!((0..px).all(|i| a(i, 0) == 0 && a(i, px - 1) == 0 && a(0, i) == 0 && a(px - 1, i) == 0), "touches the edge at {px} px");
            assert!(img.pixels.iter().any(|p| p.a() == 255), "no solid pixel at {px} px");
            // The middle is empty, the inside drawn separately fills it.
            assert_eq!(a(px / 2, px / 2), 0);
            assert_eq!(heart_image(px, true, 1.7).pixels[px / 2 * px + px / 2].a(), 255);
        }
    }

    #[test]
    fn a_filled_square_covers_what_it_should() {
        let img = rasterize(&icon("M0 0H5V10H0Z"), 10);
        assert_eq!(img.pixels[0].a(), 255);
        assert_eq!(img.pixels[4].a(), 255);
        assert_eq!(img.pixels[5].a(), 0);
    }

    #[test]
    fn an_opposite_winding_hole_stays_filled_only_when_it_should() {
        // Same direction: non-zero fills the inside. Opposite: a hole.
        let same = rasterize(&icon("M0 0H10V10H0ZM3 3H7V7H3Z"), 10);
        let hole = rasterize(&icon("M0 0H10V10H0ZM3 3V7H7V3Z"), 10);
        assert_eq!(same.pixels[55].a(), 255);
        assert_eq!(hole.pixels[55].a(), 0);
    }

    #[test]
    fn a_stroke_draws_the_line_and_keeps_its_overlaps() {
        let img = rasterize(&crate::preset::VectorIcon { stroke: 2.0, ..icon("M2 5H8M5 2V8") }, 10);
        // On each line, and where they cross (the windings add, they don't cancel).
        assert_eq!(img.pixels[5 * 10 + 3].a(), 255);
        assert_eq!(img.pixels[3 * 10 + 5].a(), 255);
        assert_eq!(img.pixels[5 * 10 + 5].a(), 255);
        // Round ends reach past the end, and the corners stay empty.
        assert!(img.pixels[5 * 10 + 1].a() > 100);
        assert_eq!(img.pixels[0].a(), 0);
    }

    #[test]
    fn a_stroke_goes_all_the_way_round_a_closed_path() {
        let img = rasterize(&crate::preset::VectorIcon { stroke: 1.0, ..icon("M2 2H8V8H2Z") }, 10);
        // The closing side, and the inside stays empty.
        assert!(img.pixels[5 * 10 + 2].a() > 100);
        assert_eq!(img.pixels[5 * 10 + 5].a(), 0);
    }

    #[test]
    fn arcs_end_where_they_say() {
        let polys = flatten("M0 5A5 5 0 0 1 10 5Z");
        let last = polys[0].last().unwrap();
        assert!((last[0] - 10.0).abs() < 0.01 && (last[1] - 5.0).abs() < 0.01);
        // Sweeps through the top.
        assert!(polys[0].iter().any(|p| p[1] < 0.5));
    }
}
