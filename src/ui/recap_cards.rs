//! The Recap's pictures: the share cards and the story's slides. Each is drawn once, in the
//! card's own pixels, onto a [`Canvas`]; the window shows it scaled to fit, with its own
//! fonts and covers, and a PNG is the same drawing at one point to a pixel (`raster`).

use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::{CornerRadius, Mesh, RectShape, Stroke, TextShape, Vertex};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Align2, Color32, FontFamily, FontId, Galley, Pos2, Rect, Shape, TextureId, Vec2, pos2, vec2};

use crate::recap::{self, Period, Source, Stats};

// ------------------------------------------------------------------ what's drawn

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Discord,
    Cassette,
    Poster,
    Mosaic,
    Fingerprint,
}

impl Format {
    pub const ALL: [Self; 5] = [Self::Discord, Self::Cassette, Self::Poster, Self::Mosaic, Self::Fingerprint];

    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Discord => (1600, 900),
            Self::Cassette => (1600, 1007),
            Self::Poster => (1440, 1800),
            Self::Mosaic | Self::Fingerprint => (1600, 1600),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Cassette => "cassette",
            Self::Poster => "poster",
            Self::Mosaic => "mosaic",
            Self::Fingerprint => "fingerprint",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Discord => tr!("recap-format-discord"),
            Self::Cassette => tr!("recap-format-cassette"),
            Self::Poster => tr!("recap-format-poster"),
            Self::Mosaic => tr!("recap-format-mosaic"),
            Self::Fingerprint => tr!("recap-format-fingerprint"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Cover,
    Paper,
    Obsidian,
    Emerald,
}

impl Look {
    pub const ALL: [Self; 4] = [Self::Cover, Self::Paper, Self::Obsidian, Self::Emerald];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cover => tr!("recap-look-cover"),
            Self::Paper => tr!("recap-look-paper"),
            Self::Obsidian => tr!("recap-look-obsidian"),
            Self::Emerald => tr!("recap-look-emerald"),
        }
    }
}

/// The warm amber the Recap wears when no cover has a color to give.
pub const AMBER: Color32 = Color32::from_rgb(217, 163, 95);

/// The covers' colors, by the covers' addresses.
pub type Tints = HashMap<String, Color32>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    look: Look,
    pub bg: Color32,
    /// Darker than the ground (or, on paper, deeper): a panel on it.
    pub bg2: Color32,
    pub ink: Color32,
    pub dim: Color32,
    pub accent: Color32,
}

/// `tint` is the covers' own color ([`lead_tint`]).
pub fn palette(look: Look, tint: Option<Color32>) -> Palette {
    let of = |bg: Color32, bg2: Color32, ink: Color32, accent: Color32| Palette { look, bg, bg2, ink, dim: mix(bg, ink, 0.72), accent };
    match look {
        Look::Cover => {
            let tint = tint.unwrap_or(AMBER);
            of(at(tint, 58.0), at(tint, 34.0), mix(Color32::WHITE, tint, 0.07), at(tint, 178.0))
        }
        Look::Paper => of(Color32::from_rgb(243, 232, 211), Color32::from_rgb(228, 212, 182), Color32::from_rgb(38, 28, 20), Color32::from_rgb(207, 72, 34)),
        Look::Obsidian => of(Color32::from_rgb(12, 12, 13), Color32::from_rgb(28, 28, 30), Color32::from_rgb(245, 245, 243), Color32::from_rgb(245, 245, 243)),
        Look::Emerald => of(Color32::from_rgb(6, 58, 43), Color32::from_rgb(3, 38, 28), Color32::from_rgb(240, 236, 214), Color32::from_rgb(236, 190, 84)),
    }
}

impl Palette {
    /// The `i`th block of color, for a cover of this tint: its own color where the look
    /// takes the covers' colors, a shade of the look's own where it doesn't.
    fn block(&self, tint: Color32, i: usize) -> Color32 {
        // Neighbors of one color still tell apart.
        let step = if i.is_multiple_of(2) { 0.0 } else { 1.0 };
        match self.look {
            Look::Cover => at(tint, 122.0 - 34.0 * step),
            Look::Paper => at(tint, 138.0 - 40.0 * step),
            Look::Obsidian => Color32::from_gray([232, 178, 128, 84, 50][i % 5]),
            Look::Emerald => mix(self.accent, Color32::from_rgb(18, 112, 80), [0.0, 0.35, 0.62, 0.82, 1.0][i % 5]),
        }
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

fn luma(c: Color32) -> f32 {
    0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
}

/// `c` as bright as `target` (0 to 255), as strong a color as it can stay.
fn at(c: Color32, target: f32) -> Color32 {
    let max = c.r().max(c.g()).max(c.b()).max(1) as f32;
    let k = (target / luma(c).max(1.0)).min(255.0 / max);
    let c = Color32::from_rgb((c.r() as f32 * k) as u8, (c.g() as f32 * k) as u8, (c.b() as f32 * k) as u8);
    let l = luma(c);
    if l < target { mix(c, Color32::WHITE, (target - l) / (255.0 - l)) } else { c }
}

/// What to write in on `c`.
fn ink_on(c: Color32) -> Color32 {
    if luma(c) > 132.0 { at(c, 20.0) } else { mix(Color32::WHITE, c, 0.06) }
}

// ------------------------------------------------------------------ canvas

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W {
    Medium,
    Semibold,
    Bold,
    Heavy,
}

impl W {
    fn family(self) -> FontFamily {
        match self {
            Self::Medium => FontFamily::Name("medium".into()),
            Self::Semibold => FontFamily::Name("semibold".into()),
            Self::Bold => FontFamily::Name("bold".into()),
            Self::Heavy => FontFamily::Name("figtree-5".into()),
        }
    }
}

/// How a piece of text is set.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    size: f32,
    w: W,
    color: Color32,
    width: Option<f32>,
    rows: usize,
    spacing: f32,
    line: Option<f32>,
    halign: Align,
}

pub fn st(size: f32, w: W, color: Color32) -> Style {
    Style { size, w, color, width: None, rows: 1, spacing: 0.0, line: None, halign: Align::Min }
}

impl Style {
    /// At most `rows` lines `width` wide, the last cut short with an ellipsis.
    pub fn wrap(self, width: f32, rows: usize) -> Self {
        Self { width: Some(width), rows, ..self }
    }

    /// One line, cut short past `width`.
    pub fn clip(self, width: f32) -> Self {
        self.wrap(width, 1)
    }

    pub fn spaced(self, spacing: f32) -> Self {
        Self { spacing, ..self }
    }

    /// Lines this many times the size apart.
    pub fn leading(self, mult: f32) -> Self {
        Self { line: Some(mult), ..self }
    }
}

pub type Layout<'a> = Box<dyn FnMut(LayoutJob) -> Arc<Galley> + 'a>;
/// A cover's picture, with its size in pixels.
#[derive(Clone, Copy)]
pub enum Cover {
    Here(TextureId, Vec2),
    /// On its way.
    Coming,
    Missing,
}
/// A cover by its address. Asked with the side it's drawn at, for one near that size: a big
/// picture shrunk to a thumbnail as it's drawn comes out grainy.
pub type Covers<'a> = Box<dyn FnMut(&str, f32) -> Cover + 'a>;

pub struct Canvas<'a> {
    pub shapes: Vec<Shape>,
    origin: Pos2,
    scale: f32,
    layout: Layout<'a>,
    covers: Covers<'a>,
    tints: &'a Tints,
    age: f32,
}

impl<'a> Canvas<'a> {
    /// Card pixels are drawn `scale` to a unit from `origin`.
    pub fn new(origin: Pos2, scale: f32, layout: Layout<'a>, covers: Covers<'a>, tints: &'a Tints) -> Self {
        Self { shapes: Vec::new(), origin, scale, layout, covers, tints, age: f32::INFINITY }
    }

    /// Drawn as it is this many seconds after it came up. A canvas is past every entrance
    /// otherwise, as a saved picture has to be.
    pub fn aged(self, age: f32) -> Self {
        Self { age, ..self }
    }

    /// How far in something is, 0 to 1, that comes in `delay` seconds after the picture and
    /// takes `secs`.
    fn enter(&self, delay: f32, secs: f32) -> f32 {
        crate::theme::ease_out((self.age - delay) / secs)
    }

    /// A cover's color; None until it's known, a made-up cover's own for one without a picture.
    fn tint(&self, url: Option<&str>, seed: &str) -> Option<Color32> {
        url.map_or_else(|| Some(made_up(seed).0), |u| self.tints.get(u).copied())
    }

    fn p(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.scale
    }

    fn r(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.p(r.min), self.p(r.max))
    }

    fn radius(&self, radius: f32) -> CornerRadius {
        CornerRadius::same((radius * self.scale).round().clamp(0.0, 255.0) as u8)
    }

    pub fn fill(&mut self, r: Rect, radius: f32, color: Color32) {
        let shape = RectShape::filled(self.r(r), self.radius(radius), color);
        self.shapes.push(shape.into());
    }

    fn quad(&mut self, corners: [Pos2; 4], colors: [Color32; 4], texture: Option<(TextureId, Rect)>) {
        let mut mesh = texture.map_or_else(Mesh::default, |(id, _)| Mesh::with_texture(id));
        let uv = texture.map_or(Rect::ZERO, |t| t.1);
        let uvs = [uv.left_top(), uv.right_top(), uv.right_bottom(), uv.left_bottom()];
        for i in 0..4 {
            let uv = if texture.is_some() { uvs[i] } else { egui::epaint::WHITE_UV };
            mesh.vertices.push(Vertex { pos: self.p(corners[i]), uv, color: colors[i] });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.shapes.push(Shape::mesh(mesh));
    }

    pub fn disc(&mut self, center: Pos2, radius: f32, color: Color32) {
        self.shapes.push(Shape::circle_filled(self.p(center), radius * self.scale, color));
    }

    pub fn ring(&mut self, center: Pos2, radius: f32, width: f32, color: Color32) {
        self.shapes.push(Shape::circle_stroke(self.p(center), radius * self.scale, Stroke::new(width * self.scale, color)));
    }

    pub fn line(&mut self, a: Pos2, b: Pos2, width: f32, color: Color32) {
        self.shapes.push(Shape::line_segment([self.p(a), self.p(b)], Stroke::new(width * self.scale, color)));
    }

    fn job(&self, text: &str, s: Style) -> LayoutJob {
        let format = TextFormat {
            font_id: FontId::new(s.size * self.scale, s.w.family()),
            color: s.color,
            extra_letter_spacing: s.spacing * self.scale,
            line_height: s.line.map(|m| m * s.size * self.scale),
            ..Default::default()
        };
        let mut job = LayoutJob::single_section(text.to_owned(), format);
        if let Some(width) = s.width {
            job.wrap = TextWrapping { max_width: width * self.scale, max_rows: s.rows, break_anywhere: false, overflow_character: Some('…') };
        }
        job.halign = s.halign;
        job
    }

    /// The size `text` takes, in card pixels.
    pub fn measure(&mut self, text: &str, s: Style) -> Vec2 {
        let job = self.job(text, s);
        (self.layout)(job).size() / self.scale
    }

    /// Set `text` with `align`'s point of it at `pos`. Its rectangle, in card pixels.
    pub fn text(&mut self, pos: Pos2, align: Align2, text: &str, s: Style) -> Rect {
        if text.is_empty() {
            return Rect::from_min_size(pos, Vec2::ZERO);
        }
        let job = self.job(text, s);
        let galley = (self.layout)(job);
        let size = galley.size() / self.scale;
        let rect = align.anchor_size(pos, size);
        // A centered paragraph's lines are centered on its origin.
        let origin = if s.halign == Align::Center { pos2(rect.center().x, rect.top()) } else { rect.min };
        let at = self.p(origin);
        self.shapes.push(TextShape::new(at, galley, s.color).into());
        rect
    }

    /// The largest size up to `s`'s that fits `text` on one line `width` wide, down to `min`.
    pub fn fit(&mut self, text: &str, s: Style, width: f32, min: f32) -> Style {
        let mut s = Style { width: None, ..s };
        let w = self.measure(text, s).x;
        if w > width && w > 0.0 {
            s.size = (s.size * width / w).max(min);
        }
        s.clip(width)
    }

    /// Text turned a quarter clockwise, reading down, starting at `pos`.
    pub fn text_down(&mut self, pos: Pos2, text: &str, s: Style) {
        let job = self.job(text, s);
        let galley = (self.layout)(job);
        let at = self.p(pos);
        self.shapes.push(TextShape::new(at, galley, s.color).with_angle(std::f32::consts::FRAC_PI_2).into());
    }

    /// The texture for a cover drawn at `size`, the part of it that fills that shape (the
    /// middle of its square), and what to color it with: plain while it's on its way, so nothing made up flashes by.
    fn picture(&mut self, size: Vec2, url: Option<&str>) -> Option<(TextureId, Rect, Color32)> {
        let url = url.filter(|_| !crate::covers::hidden())?;
        match (self.covers)(url, size.max_elem() * self.scale) {
            Cover::Here(id, px) => {
                let square = crate::model::Thumb { url: String::new(), width: px.x as u32, height: px.y as u32 }.square_uv();
                Some((id, Rect::from_center_size(square.center(), square.size() * size / size.max_elem()), Color32::WHITE))
            }
            Cover::Coming => {
                let color = self.tints.get(url).map_or(Color32::from_black_alpha(60), |&t| at(t, 70.0));
                Some((TextureId::default(), Rect::from_min_max(egui::epaint::WHITE_UV, egui::epaint::WHITE_UV), color))
            }
            Cover::Missing => None,
        }
    }

    /// A cover, cropped to `r`, or a made-up one from `seed` while there's no picture.
    pub fn cover(&mut self, r: Rect, radius: f32, url: Option<&str>, seed: &str) {
        if let Some((id, uv, color)) = self.picture(r.size(), url) {
            let shape = RectShape::filled(self.r(r), self.radius(radius), color).with_texture(id, uv);
            self.shapes.push(shape.into());
            return;
        }
        let (top, bottom) = made_up(seed);
        self.fill(r, radius, mix(top, bottom, 0.5));
        // The gradient over it, in the same rounded shape.
        let radius = radius.min(r.width() / 2.0).min(r.height() / 2.0);
        const ARC: usize = 8;
        let mut mesh = Mesh::default();
        let mut vertex = |c: &Self, p: Pos2| {
            let color = mix(top, bottom, ((p.y - r.top()) / r.height()).clamp(0.0, 1.0));
            mesh.vertices.push(Vertex { pos: c.p(p), uv: egui::epaint::WHITE_UV, color });
        };
        vertex(self, r.center());
        let inner = r.shrink(radius);
        for (k, corner) in [inner.right_bottom(), inner.left_bottom(), inner.left_top(), inner.right_top()].into_iter().enumerate() {
            for i in 0..=ARC {
                let a = (k as f32 + i as f32 / ARC as f32) * std::f32::consts::FRAC_PI_2;
                vertex(self, corner + Vec2::angled(a) * radius);
            }
        }
        let n = mesh.vertices.len() as u32 - 1;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.shapes.push(Shape::mesh(mesh));
        let side = r.width().min(r.height());
        if side >= 60.0 {
            let initial: String = seed.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "♪".into());
            self.text(r.center(), Align2::CENTER_CENTER, &initial, st(side * 0.46, W::Heavy, Color32::from_white_alpha(200)));
        }
    }

    /// A cover as a print with a border, turned by `angle` and laid down with a shadow.
    pub fn print(&mut self, center: Pos2, side: f32, angle: f32, url: Option<&str>, seed: &str, paper: Color32) {
        let turn = egui::emath::Rot2::from_angle(angle);
        let corners = |half: f32| [vec2(-half, -half), vec2(half, -half), vec2(half, half), vec2(-half, half)].map(|v| center + turn * v);
        let sheet = |c: &Self, half: f32, off: Vec2, color: Color32| Shape::convex_polygon(corners(half).map(|p| c.p(p + off)).to_vec(), color, Stroke::NONE);
        // The shadow, in layers: a blurred shape can't be turned.
        for i in 0..10 {
            let shape = sheet(self, side / 2.0 - 16.0 + 6.0 * i as f32, vec2(0.0, 26.0), Color32::from_black_alpha(11));
            self.shapes.push(shape);
        }
        let shape = sheet(self, side / 2.0, Vec2::ZERO, paper);
        self.shapes.push(shape);
        let half = side * 0.465;
        let (top, bottom) = made_up(seed);
        match self.picture(Vec2::splat(half * 2.0), url) {
            Some((id, uv, color)) => self.quad(corners(half), [color; 4], Some((id, uv))),
            None => self.quad(corners(half), [top, top, bottom, bottom], None),
        }
    }

    /// A cover cut round, like a record's label.
    pub fn cover_disc(&mut self, center: Pos2, radius: f32, url: Option<&str>, seed: &str) {
        const STEPS: u32 = 128;
        let picture = self.picture(Vec2::splat(radius * 2.0), url);
        let made_up = made_up(seed);
        let mut mesh = picture.map_or_else(Mesh::default, |p| Mesh::with_texture(p.0));
        let mut vertex = |c: &Self, d: Vec2| {
            let (uv, color) = match picture {
                Some((_, uv, color)) => (uv.center() + d * uv.size() / 2.0, color),
                None => (egui::epaint::WHITE_UV, mix(made_up.0, made_up.1, d.y / 2.0 + 0.5)),
            };
            mesh.vertices.push(Vertex { pos: c.p(center + d * radius), uv, color });
        };
        vertex(self, Vec2::ZERO);
        for i in 0..STEPS {
            vertex(self, Vec2::angled(i as f32 / STEPS as f32 * std::f32::consts::TAU));
        }
        for i in 0..STEPS {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % STEPS);
        }
        self.shapes.push(Shape::mesh(mesh));
    }

    /// A closed ring whose width and color change along it: `at` gives both for a turn
    /// from 0 to 1, from the top and clockwise.
    pub fn ridge(&mut self, center: Pos2, radius: f32, at: impl Fn(f32) -> (f32, Color32)) {
        const STEPS: u32 = 288;
        // Fades out over a pixel at each side: a bare mesh has stepped edges.
        let edge = 0.5 / self.scale;
        let mut mesh = Mesh::default();
        for i in 0..STEPS {
            let turn = i as f32 / STEPS as f32;
            let (width, color) = at(turn);
            let a = turn * std::f32::consts::TAU;
            let dir = vec2(a.sin(), -a.cos());
            let half = width / 2.0;
            for (r, color) in [(half + edge, Color32::TRANSPARENT), (half - edge, color), (edge - half, color), (-half - edge, Color32::TRANSPARENT)] {
                mesh.vertices.push(Vertex { pos: self.p(center + dir * (radius + r)), uv: egui::epaint::WHITE_UV, color });
            }
        }
        for i in 0..STEPS {
            let (a, b) = (i * 4, (i + 1) % STEPS * 4);
            for k in 0..3 {
                mesh.add_triangle(a + k, b + k, a + k + 1);
                mesh.add_triangle(a + k + 1, b + k, b + k + 1);
            }
        }
        self.shapes.push(Shape::mesh(mesh));
    }

    /// "Aeri · aerimusic.app", small, with its right edge at `pos`'s.
    pub fn wordmark(&mut self, pos: Pos2, align: Align2, size: f32, pal: &Palette) {
        let name = self.measure("Aeri", st(size, W::Bold, pal.ink));
        let rest = format!("  ·  {}", SITE);
        let rest_w = self.measure(&rest, st(size, W::Medium, pal.dim)).x;
        let whole = vec2(name.x + rest_w, name.y);
        let r = align.anchor_size(pos, whole);
        self.text(r.left_top(), Align2::LEFT_TOP, "Aeri", st(size, W::Bold, pal.ink));
        self.text(pos2(r.left() + name.x, r.top()), Align2::LEFT_TOP, &rest, st(size, W::Medium, pal.dim));
    }
}

pub const SITE: &str = "aerimusic.app";

/// The colors, top and bottom, of a cover there's no picture for.
fn made_up(seed: &str) -> (Color32, Color32) {
    let hue = hash(seed) as f32 / u32::MAX as f32;
    (egui::ecolor::Hsva::new(hue, 0.55, 0.62, 1.0).into(), egui::ecolor::Hsva::new((hue + 0.12) % 1.0, 0.7, 0.28, 1.0).into())
}

fn hash(s: &str) -> u32 {
    // FNV-1a: the same made-up cover for the same song on every run.
    s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

// ------------------------------------------------------------------ words

/// "4 h 12 m", "38 m".
pub fn hm(ms: u64) -> String {
    let minutes = ms / 60_000;
    let (h, m) = (minutes / 60, minutes % 60);
    if h == 0 { tr!("recap-minutes-short", m = m) } else { tr!("recap-hours-minutes-short", h = h, m = m) }
}

/// "2,596 plays".
pub fn plays(n: u32) -> String {
    tr!("recap-plays", n = n, shown = crate::i18n::grouped(n.into()))
}

/// "142 h 18 m · 1,204 songs · 2,596 plays".
fn story_total(s: &Stats) -> String {
    let songs = tr!("recap-songs", n = s.songs, shown = crate::i18n::grouped(s.songs.into()));
    tr!("recap-story-total", time = hm(s.total.heard_ms), songs = songs, plays = plays(s.total.counted))
}

/// Whole hours, rounded down, as a number: "142".
pub fn hours(ms: u64) -> u64 {
    ms / 3_600_000
}

/// "1,204 hours".
pub fn hours_long(ms: u64) -> String {
    let h = hours(ms);
    tr!("recap-card-hours", hours = h, shown = crate::i18n::grouped(h))
}

pub fn pct(share: f32) -> String {
    tr!("recap-percent", n = (share.clamp(0.0, 1.0) * 100.0).round() as u32)
}

pub fn month(m: u32) -> &'static str {
    match m {
        1 => tr!("recap-month-1"),
        2 => tr!("recap-month-2"),
        3 => tr!("recap-month-3"),
        4 => tr!("recap-month-4"),
        5 => tr!("recap-month-5"),
        6 => tr!("recap-month-6"),
        7 => tr!("recap-month-7"),
        8 => tr!("recap-month-8"),
        9 => tr!("recap-month-9"),
        10 => tr!("recap-month-10"),
        11 => tr!("recap-month-11"),
        _ => tr!("recap-month-12"),
    }
}

/// "Dec 15".
pub fn date(day: i64) -> String {
    let (_, m, d) = recap::civil_from_days(day);
    tr!("recap-date", month = month(m), day = d)
}

/// "Dec 15, 2026".
pub fn date_year(day: i64) -> String {
    let (y, m, d) = recap::civil_from_days(day);
    tr!("recap-date-year", month = month(m), day = d, year = y)
}

/// "Sep 1 – Nov 30, 2026", the year once when both are in it.
pub fn date_range(first: i64, last: i64) -> String {
    if first == last {
        return date_year(last);
    }
    let same_year = recap::civil_from_days(first).0 == recap::civil_from_days(last).0;
    let from = if same_year { date(first) } else { date_year(first) };
    tr!("recap-date-range", from = from, to = date_year(last))
}

/// "11 PM".
pub fn hour(h: usize) -> String {
    let h = h % 24;
    let twelve = if h.is_multiple_of(12) { 12 } else { h % 12 };
    if h < 12 { tr!("recap-hour-am", h = twelve) } else { tr!("recap-hour-pm", h = twelve) }
}

/// The period, as a title: "Last 30 days", "2026", "All time".
pub fn period_title(s: &Stats) -> String {
    match s.period {
        Period::Week => tr!("recap-period-week").to_owned(),
        Period::Month => tr!("recap-period-month").to_owned(),
        Period::Year => recap::civil_from_days(s.last_day).0.to_string(),
        Period::All => tr!("recap-period-all").to_owned(),
    }
}

/// For messages that change with the period: "week", "month", "year", "all".
pub fn period_word(p: Period) -> &'static str {
    match p {
        Period::Week => "week",
        Period::Month => "month",
        Period::Year => "year",
        Period::All => "all",
    }
}

pub fn year(s: &Stats) -> i64 {
    recap::civil_from_days(s.last_day).0
}

pub fn source_name(s: Source) -> &'static str {
    match s {
        Source::Album => tr!("recap-source-album"),
        Source::Playlist => tr!("recap-source-playlist"),
        Source::Artist => tr!("recap-source-artist"),
        Source::Queue => tr!("recap-source-queue"),
        Source::History => tr!("recap-source-history"),
        Source::Downloads => tr!("recap-source-downloads"),
        Source::Uploads => tr!("recap-source-uploads"),
        Source::Other => tr!("recap-source-other"),
    }
}

/// The lead picture: the top album's, else the top artist's, else the top song's.
pub fn lead_art(s: &Stats) -> Option<&str> {
    s.top_albums.first().and_then(|a| a.art.as_deref()).or_else(|| s.top_artists.first().and_then(|a| a.art.as_deref())).or_else(|| s.top_songs.first().and_then(|t| t.song.art.as_deref()))
}

// ------------------------------------------------------------------ what they're made of

/// The different covers of the songs you heard, with each one's heard time, longest first:
/// (address, title to make one up from, time).
fn shares(s: &Stats) -> Vec<(Option<&str>, &str, u64)> {
    let mut out: Vec<(Option<&str>, &str, u64)> = Vec::new();
    for t in &s.top_songs {
        let art = t.song.art.as_deref();
        match out.iter_mut().find(|o| art.is_some() && o.0 == art) {
            Some(o) => o.2 += t.tally.heard_ms,
            None => out.push((art, &t.song.title, t.tally.heard_ms)),
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.2));
    out
}

/// The most covers one picture shows.
const COVERS: usize = 34;

/// Every cover a card or slide shows, for fetching them before it's saved.
pub fn urls(s: &Stats) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if crate::covers::hidden() {
        return out;
    }
    let artists = s.top_artists.iter().take(1).filter_map(|a| a.art.as_deref());
    let songs = s.top_songs.iter().take(5).filter_map(|t| t.song.art.as_deref());
    for u in lead_art(s).into_iter().chain(artists).chain(songs).chain(shares(s).into_iter().take(COVERS).filter_map(|c| c.0)) {
        if !out.iter().any(|o| o == u) {
            out.push(u.to_owned());
        }
    }
    out
}

/// Every cover whose color a card or slide takes.
pub fn tinted(s: &Stats) -> Vec<String> {
    let mut out = urls(s);
    for u in s.leads.iter().flatten().filter_map(|l| l.art.as_deref()) {
        if !out.iter().any(|o| o == u) {
            out.push(u.to_owned());
        }
    }
    out
}

/// The color the pictures wear: the most heard cover's that has one.
pub fn lead_tint(s: &Stats, tints: &Tints) -> Option<Color32> {
    let of = |u: Option<&str>| u.and_then(|u| tints.get(u)).copied();
    let colors: Vec<Color32> = shares(s).into_iter().take(8).filter_map(|c| of(c.0)).collect();
    let colorful = |c: &&Color32| {
        let (max, min) = (c.r().max(c.g()).max(c.b()), c.r().min(c.g()).min(c.b()));
        f32::from(max - min) > 0.28 * f32::from(max)
    };
    colors.iter().find(colorful).or(colors.first()).copied()
}

/// `n` places shared out among the covers: one each while there are places, and the rest to
/// the most heard. Spread, so a cover's places aren't side by side.
fn allot(shares: &[(Option<&str>, &str, u64)], n: usize) -> Vec<usize> {
    if shares.is_empty() || n == 0 {
        return vec![0; n];
    }
    let shown = shares.len().min(n);
    let mut places = vec![1u64; shown];
    for _ in shown..n {
        // The next place goes to whoever has the most time to each of theirs.
        let next = (0..shown).max_by_key(|&i| (shares[i].2 / places[i], std::cmp::Reverse(i))).unwrap_or(0);
        places[next] += 1;
    }
    let list: Vec<usize> = places.iter().enumerate().flat_map(|(i, &p)| std::iter::repeat_n(i, p as usize)).collect();
    let gcd = |mut a: usize, mut b: usize| {
        while b > 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let step = (n * 2 / 5 + 1..).find(|&k| gcd(k, n) == 1).unwrap_or(1);
    (0..n).map(|k| list[k * step % n]).collect()
}

/// A digit in blocks, three across and five down, a row to three bits.
const DIGITS: [u16; 10] = [
    0b111_101_101_101_111,
    0b110_010_010_010_111,
    0b111_001_111_100_111,
    0b111_001_111_001_111,
    0b101_101_111_001_001,
    0b111_100_111_001_111,
    0b111_100_111_101_111,
    0b111_001_001_001_001,
    0b111_101_111_101_111,
    0b111_101_111_001_111,
];

/// A number built out of covers, across the top of `r`. The height it takes.
fn cover_number(c: &mut Canvas, r: Rect, number: u64, s: &Stats) -> f32 {
    let digits: Vec<u16> = number.to_string().bytes().map(|b| DIGITS[usize::from(b - b'0')]).collect();
    let cols = digits.len() * 4 - 1;
    let w = (r.width() / cols as f32).min(210.0);
    // Three digits and more are narrow: taller blocks keep the number big.
    let h = (w * if digits.len() > 2 { 1.4 } else { 1.0 }).min(r.height() / 5.0);
    let gap = (w * 0.05).max(3.0);
    let cells: Vec<Rect> = digits
        .iter()
        .enumerate()
        .flat_map(|(i, bits)| (0..15).filter(move |b| bits >> (14 - b) & 1 == 1).map(move |b| (i * 4 + b % 3, b / 3)))
        .map(|(x, y)| Rect::from_min_size(r.min + vec2(x as f32 * w, y as f32 * h), vec2(w - gap, h - gap)))
        .collect();
    let shares = shares(s);
    let seats = allot(&shares[..shares.len().min(COVERS)], cells.len());
    for (cell, i) in cells.into_iter().zip(seats) {
        let (url, seed, _) = shares.get(i).copied().unwrap_or((None, "♪", 0));
        // In a wave from the top left.
        let off = (cell.min - r.min) / r.size();
        let t = c.enter(0.45 * off.x + 0.35 * off.y, 0.35);
        if t > 0.0 {
            c.cover(Rect::from_center_size(cell.center(), cell.size() * (0.4 + 0.6 * t)), w * 0.07, url, seed);
        }
    }
    h * 5.0
}

/// The period as a skyline along the foot of `r`: a tower a day (a week, a month), in the
/// color of what you heard most that day.
fn skyline(c: &mut Canvas, r: Rect, s: &Stats, pal: &Palette) {
    let n = s.ribbon.len().max(1);
    let max = s.ribbon.iter().map(|b| b.heard_ms).max().unwrap_or(0).max(1);
    let step = r.width() / n as f32;
    let gap = (step * 0.08).min(6.0);
    for (i, b) in s.ribbon.iter().enumerate() {
        if b.heard_ms == 0 {
            continue;
        }
        let tint = s.leads.get(i).and_then(Option::as_ref).and_then(|l| c.tint(l.art.as_deref(), &l.name)).unwrap_or(pal.accent);
        let t = c.enter(0.3 + 0.5 * i as f32 / n as f32, 0.5);
        let top = r.bottom() - (r.height() * b.heard_ms as f32 / max as f32).max(8.0) * t;
        let x = r.left() + step * i as f32;
        c.fill(Rect::from_min_max(pos2(x, top), pos2(x + step - gap, r.bottom())), 0.0, at(tint, 150.0));
    }
}

/// The word or two a line, each line as wide as `width` lets it be: a name as a poster sets
/// it. (Line, size), the whole at most `height` tall.
fn stacked(c: &mut Canvas, name: &str, width: f32, height: f32, max: f32) -> Vec<(String, f32)> {
    let mut lines: Vec<String> = Vec::new();
    for word in name.to_uppercase().split_whitespace() {
        // A short word joins the one before it, rather than towering over the rest.
        match lines.last_mut() {
            Some(l) if l.chars().count() + word.chars().count() < 9 && (word.chars().count() < 4 || l.chars().count() < 4) => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    while lines.len() > 4 {
        // Many words: the shortest neighbors share a line.
        let i = (0..lines.len() - 1).min_by_key(|&i| lines[i].len() + lines[i + 1].len()).unwrap_or(0);
        let next = lines.remove(i + 1);
        lines[i].push(' ');
        lines[i].push_str(&next);
    }
    let mut out: Vec<(String, f32)> = lines
        .into_iter()
        .map(|l| {
            let w = c.measure(&l, st(100.0, W::Heavy, Color32::WHITE).spaced(-2.0)).x.max(1.0);
            let size = (100.0 * width / w).min(max);
            (l, size)
        })
        .collect();
    let tall: f32 = out.iter().map(|l| l.1 * STACK).sum();
    if tall > height {
        out.iter_mut().for_each(|l| l.1 *= height / tall);
    }
    out
}

/// Capitals set this many times their size apart nearly touch.
const STACK: f32 = 0.84;

/// Draw a [`stacked`] name down from `pos`; its foot.
fn draw_stacked(c: &mut Canvas, pos: Pos2, lines: &[(String, f32)], color: Color32) -> f32 {
    let mut y = pos.y;
    for (i, (line, size)) in lines.iter().enumerate() {
        let height = size * STACK;
        let off = (1.0 - c.enter(0.15 + 0.1 * i as f32, 0.45)) * SLIDE.0 as f32;
        c.text(pos2(pos.x - size * 0.05 - off, y + height / 2.0), Align2::LEFT_CENTER, line, st(*size, W::Heavy, color).spaced(-size * 0.02));
        y += height;
    }
    y
}

fn upper_text(c: &mut Canvas, pos: Pos2, align: Align2, text: &str, size: f32, color: Color32) -> Rect {
    c.text(pos, align, &crate::i18n::upper(text), st(size, W::Bold, color).spaced(size * 0.05))
}

// ------------------------------------------------------------------ share cards

pub fn card(c: &mut Canvas, format: Format, s: &Stats, pal: &Palette) {
    let (w, h) = format.size();
    let size = vec2(w as f32, h as f32);
    c.fill(Rect::from_min_size(Pos2::ZERO, size), 0.0, pal.bg);
    match format {
        Format::Discord => slices(c, size, s, pal),
        Format::Cassette => cassette(c, size, s, pal),
        Format::Poster => lineup(c, size, s, pal),
        Format::Mosaic => cover_map(c, size, s, pal),
        Format::Fingerprint => record(c, size, s, pal),
    }
}

/// The big number and its unit: hours, or minutes under an hour.
fn amount(s: &Stats) -> (u64, String) {
    let h = hours(s.total.heard_ms);
    if h > 0 { (h, tr!("recap-hours-unit", n = h)) } else { (s.total.heard_ms / 60_000, tr!("recap-minutes-unit", n = s.total.heard_ms / 60_000)) }
}

/// The number, and the top covers as slices beside it, wider the longer you heard them.
fn slices(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 64.0;
    let split = 640.0;
    let (n, unit) = amount(s);
    upper_text(c, pos2(pad, pad), Align2::LEFT_TOP, &period_title(s), 28.0, pal.dim);
    let number = crate::i18n::grouped(n);
    let big = c.fit(&number, st(440.0, W::Heavy, pal.ink).spaced(-14.0), split - pad - 30.0, 100.0);
    let top = 150.0;
    let height = big.size * 0.80;
    c.text(pos2(pad - big.size * 0.04, top + height / 2.0), Align2::LEFT_CENTER, &number, big);
    let u = c.text(pos2(pad, top + height + 4.0), Align2::LEFT_TOP, &unit, st(96.0, W::Heavy, pal.accent));
    if let Some(a) = s.top_artists.first() {
        let line = tr!("recap-card-led-by", artist = a.name.as_str());
        c.text(pos2(pad, u.bottom() + 18.0), Align2::LEFT_TOP, &line, st(42.0, W::Semibold, pal.ink).wrap(split - pad * 1.7, 3).leading(1.14));
    }
    c.wordmark(pos2(pad, size.y - pad), Align2::LEFT_BOTTOM, 28.0, pal);

    let shares = shares(s);
    let shown = &shares[..shares.len().min(5)];
    // Each at least wide enough for its name.
    let least = 126.0;
    let weight = |ms: u64| (ms as f32).powf(0.8);
    let whole: f32 = shown.iter().map(|x| weight(x.2)).sum::<f32>().max(1.0);
    let spare = size.x - split - least * shown.len() as f32;
    let foot = size.y - 330.0;
    let mut x = split;
    for (i, &(url, title, ms)) in shown.iter().enumerate() {
        let w = least + spare * weight(ms) / whole;
        let right = if i + 1 == shown.len() { size.x } else { x + w };
        c.cover(Rect::from_min_max(pos2(x, 0.0), pos2(right, foot)), 0.0, url, title);
        // Its name on a block of its color, reading down like a record's spine.
        let tint = c.tint(url, title).unwrap_or(pal.accent);
        let block = Rect::from_min_max(pos2(x, foot), pos2(right, size.y));
        let color = pal.block(tint, i);
        c.fill(block, 0.0, color);
        let style = c.fit(title, st((w * 0.42).min(92.0), W::Heavy, ink_on(color)), block.height() - 56.0, 34.0).wrap(block.height() - 56.0, 2).leading(1.02);
        let tall = c.measure(title, style).y;
        c.text_down(pos2(block.center().x + tall / 2.0, block.top() + 28.0), title, style);
        x = right;
    }
}

/// A cassette's paper card laid flat: the back flap, the spine and the front, with the top
/// songs' colors striped across it.
fn cassette(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let flap = Rect::from_min_max(pos2(0.0, 0.0), pos2(420.0, size.y));
    let spine = Rect::from_min_max(pos2(420.0, 0.0), pos2(540.0, size.y));
    let front = Rect::from_min_max(pos2(540.0, 0.0), size.to_pos2());
    let songs: Vec<_> = s.top_songs.iter().take(5).collect();

    // The stripes.
    const STRIPE: f32 = 52.0;
    let top = 178.0;
    for i in 0..5 {
        let tint = songs.get(i).and_then(|t| c.tint(t.song.art.as_deref(), &t.song.title)).unwrap_or(pal.accent);
        c.fill(Rect::from_min_size(pos2(0.0, top + STRIPE * i as f32), vec2(size.x, STRIPE)), 0.0, pal.block(tint, i));
    }
    let foot = top + STRIPE * 5.0;

    // The front: the cover over the stripes, the side's name over them, and its songs.
    let pad = 60.0;
    let art = Rect::from_min_size(pos2(front.right() - pad - 400.0, 64.0), Vec2::splat(400.0));
    let left = front.left() + pad;
    let right = front.right() - pad;
    let title = c.fit(tr!("recap-card-side-a"), st(150.0, W::Heavy, pal.ink).spaced(-3.0), art.left() - left - 40.0, 60.0);
    c.text(pos2(left - 6.0, top - 12.0), Align2::LEFT_BOTTOM, tr!("recap-card-side-a"), Style { line: Some(0.9), ..title });
    c.cover(art, 0.0, lead_art(s), &lead_name(s));
    let heard = tr!("recap-card-heard-in", time = hm(s.total.heard_ms), period = period_title(s));
    c.text(pos2(left, foot + 28.0), Align2::LEFT_TOP, &heard, st(28.0, W::Semibold, pal.dim).clip(art.left() - left - 30.0));
    let mut y = 536.0;
    let step = 78.0;
    for (i, t) in songs.iter().enumerate() {
        let mid = y + step / 2.0;
        c.line(pos2(left, y), pos2(right, y), 2.0, pal.ink.gamma_multiply(0.22));
        c.text(pos2(left, mid), Align2::LEFT_CENTER, &(i + 1).to_string(), st(40.0, W::Heavy, pal.accent));
        let length = t.song.length_ms.map(|ms| super::fmt_time((ms / 1000) as u32)).unwrap_or_default();
        let lw = c.text(pos2(right, mid), Align2::RIGHT_CENTER, &length, st(32.0, W::Semibold, pal.ink)).width();
        let room = right - lw - 40.0 - (left + 64.0);
        let title = c.text(pos2(left + 64.0, mid), Align2::LEFT_CENTER, &t.song.title, st(36.0, W::Bold, pal.ink).clip(room));
        let rest = room - title.width() - 20.0;
        if rest > 120.0 {
            c.text(pos2(title.right() + 20.0, mid + 2.0), Align2::LEFT_CENTER, &t.song.artist_names(), st(30.0, W::Medium, pal.dim).clip(rest));
        }
        y += step;
    }
    if songs.is_empty() {
        c.text(pos2(left, y + 20.0), Align2::LEFT_TOP, tr!("recap-card-blank-tape"), st(36.0, W::Medium, pal.dim));
    }
    c.wordmark(pos2(right, size.y - 28.0), Align2::RIGHT_BOTTOM, 24.0, pal);

    // The spine, reading down.
    c.fill(spine, 0.0, pal.accent);
    let ink = ink_on(pal.accent);
    let (n, unit) = amount(s);
    let text = crate::i18n::upper(&format!("{} {unit}   {}", crate::i18n::grouped(n), period_title(s)));
    let style = c.fit(&text, st(58.0, W::Heavy, ink), size.y - 140.0, 24.0);
    let len = c.measure(&text, style);
    c.text_down(pos2(spine.center().x + len.y / 2.0, 70.0), &text, style);

    // The back flap: the artists are side B.
    let x = flap.left() + 44.0;
    let w = flap.width() - 80.0;
    c.text(pos2(x - 3.0, top - 12.0), Align2::LEFT_BOTTOM, tr!("recap-card-side-b"), Style { line: Some(0.9), ..st(86.0, W::Heavy, pal.ink).spaced(-2.0) });
    let mut y = foot + 36.0;
    for a in &s.top_artists {
        let name = st(34.0, W::Bold, pal.ink).wrap(w, 2).leading(1.08);
        let height = c.measure(&a.name, name).y + 38.0;
        if y + height > size.y - 30.0 {
            break;
        }
        let r = c.text(pos2(x, y), Align2::LEFT_TOP, &a.name, name);
        c.text(pos2(x, r.bottom() + 2.0), Align2::LEFT_TOP, &hm(a.tally.heard_ms), st(26.0, W::Medium, pal.dim));
        y += height + 20.0;
    }
}

/// A festival poster: your artists are the lineup, the biggest name first.
fn lineup(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 84.0;
    let width = size.x - pad * 2.0;
    let mid = size.x / 2.0;
    let (url, seed) = shares(s).first().map_or((None, "♪"), |x| (x.0, x.1));
    let tint = c.tint(url, seed).unwrap_or(pal.accent);

    // The sun: the lead cover, setting behind bands of the ground.
    let sun = pos2(mid, 800.0);
    let radius = 430.0;
    for (i, k) in [1.62, 1.40, 1.19].into_iter().enumerate() {
        c.disc(sun, radius * k, mix(pal.bg, pal.block(tint, 0), 0.16 + 0.17 * i as f32));
    }
    c.cover_disc(sun, radius, url, seed);
    // The ground it sets behind.
    let horizon = sun.y + radius * 0.60;
    for i in 0..5 {
        let y = horizon - 190.0 + 42.0 * i as f32;
        let cut = 5.0 + 5.0 * i as f32;
        c.fill(Rect::from_min_max(pos2(0.0, y), pos2(size.x, y + cut)), 0.0, pal.bg);
    }
    c.fill(Rect::from_min_max(pos2(0.0, horizon), size.to_pos2()), 0.0, pal.bg);

    upper_text(c, pos2(pad, pad - 10.0), Align2::LEFT_TOP, &period_title(s), 32.0, pal.ink);
    upper_text(c, pos2(size.x - pad, pad - 10.0), Align2::RIGHT_TOP, &date_range(s.first_day, s.last_day), 32.0, pal.ink);
    let (n, unit) = amount(s);
    let title = crate::i18n::upper(&format!("{} {unit}", crate::i18n::grouped(n)));
    let style = c.fit(&title, st(330.0, W::Heavy, pal.ink).spaced(-6.0), width + 20.0, 80.0);
    c.text(pos2(mid, 150.0 + style.size * 0.42), Align2::CENTER_CENTER, &title, style);

    let names: Vec<String> = s.top_artists.iter().map(|a| a.name.to_uppercase()).collect();
    let top = horizon + 30.0;
    let foot = size.y - 150.0;
    // Smaller and smaller, more to a row, until the poster is full.
    let sizes = [(1, 170.0, 70.0), (2, 92.0, 52.0), (3, 66.0, 40.0), (4, 50.0, 32.0), (5, 42.0, 30.0)];
    let mut rows: Vec<(String, Style)> = Vec::new();
    let (mut next, mut tall) = (0, 0.0);
    while next < names.len() {
        let i = rows.len();
        let (count, max, min) = sizes[i.min(sizes.len() - 1)];
        let color = if i == 1 { pal.accent } else { pal.ink };
        let mut take = usize::min(count, names.len() - next);
        // As many as fit without getting too small.
        let (text, style) = loop {
            let text = names[next..next + take].join("  •  ");
            let style = c.fit(&text, st(max, W::Heavy, color).spaced(-max * 0.015), width, min);
            if take == 1 || c.measure(&text, Style { width: None, ..style }).x <= width + 1.0 {
                break (text, style);
            }
            take -= 1;
        };
        let height = style.size * 1.06 + 8.0;
        if top + tall + height > foot {
            break;
        }
        tall += height;
        next += take;
        rows.push((text, style));
    }
    // What's left over goes between the rows.
    let gap = ((foot - top - tall) / rows.len().max(1) as f32).min(28.0);
    let mut y = top + gap / 2.0;
    for (text, style) in rows {
        let height = style.size * 1.06 + 8.0;
        c.text(pos2(mid, y + height / 2.0), Align2::CENTER_CENTER, &text, style);
        y += height + gap;
    }
    c.line(pos2(pad, size.y - 122.0), pos2(size.x - pad, size.y - 122.0), 3.0, pal.ink);
    let line = story_total(s);
    c.text(pos2(pad, size.y - 60.0), Align2::LEFT_BOTTOM, &line, st(30.0, W::Semibold, pal.ink));
    c.wordmark(pos2(size.x - pad, size.y - 60.0), Align2::RIGHT_BOTTOM, 30.0, pal);
}

/// Split `r` among `weights` (largest first) into tiles as near square as they'll go.
fn treemap(mut r: Rect, weights: &[f32]) -> Vec<Rect> {
    let mut out = Vec::with_capacity(weights.len());
    let mut rest = weights;
    while !rest.is_empty() {
        let whole: f32 = rest.iter().sum::<f32>().max(f32::MIN_POSITIVE);
        let area = r.width() * r.height();
        let short = r.width().min(r.height());
        // How far from square the worst tile is with the first `n` in one strip.
        let worst = |n: usize| {
            let sum: f32 = rest[..n].iter().sum::<f32>() / whole * area;
            let deep = sum / short;
            rest[..n].iter().map(|w| (w / whole * area / deep / deep).max(1e-6)).map(|a| a.max(1.0 / a)).fold(0.0, f32::max)
        };
        let mut n = 1;
        while n < rest.len() && worst(n + 1) <= worst(n) {
            n += 1;
        }
        let sum: f32 = rest[..n].iter().sum();
        let deep = if n == rest.len() { r.width().max(r.height()) } else { sum / whole * area / short };
        let mut along = 0.0;
        for w in &rest[..n] {
            let len = short * w / sum.max(f32::MIN_POSITIVE);
            let tile = if r.width() >= r.height() { Rect::from_min_size(r.min + vec2(0.0, along), vec2(deep, len)) } else { Rect::from_min_size(r.min + vec2(along, 0.0), vec2(len, deep)) };
            out.push(tile);
            along += len;
        }
        if r.width() >= r.height() { r.min.x += deep } else { r.min.y += deep }
        rest = &rest[n..];
    }
    out
}

/// The covers as a map, the bigger the longer you heard them, with the number among them.
fn cover_map(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let label = Rect::from_min_max(pos2(0.0, 1020.0), pos2(800.0, size.y));
    let over = Rect::from_min_max(Pos2::ZERO, pos2(800.0, label.top()));
    let side = Rect::from_min_max(pos2(800.0, 0.0), size.to_pos2());
    let shares = shares(s);
    let shown = &shares[..shares.len().min(24)];
    // Between the time and its root: true to the order, without one cover taking it all.
    let weight = |ms: u64| (ms.max(1) as f32).powf(0.7);
    // The two parts of the map, each filled to its size.
    let whole: f32 = shown.iter().map(|x| weight(x.2)).sum();
    let mut parts: [Vec<usize>; 2] = Default::default();
    let mut sums = [0.0f32; 2];
    let room = [over.area() / (over.area() + side.area()) * whole, side.area() / (over.area() + side.area()) * whole];
    for (i, x) in shown.iter().enumerate() {
        let to = usize::from(room[1] - sums[1] >= room[0] - sums[0]);
        parts[to].push(i);
        sums[to] += weight(x.2);
    }
    for (r, part) in [over, side].into_iter().zip(&parts) {
        if part.is_empty() {
            c.cover(r, 0.0, None, &lead_name(s));
            continue;
        }
        let weights: Vec<f32> = part.iter().map(|&i| weight(shown[i].2)).collect();
        for (tile, &i) in treemap(r, &weights).into_iter().zip(part) {
            c.cover(tile, 0.0, shown[i].0, shown[i].1);
        }
    }
    c.fill(label, 0.0, pal.bg);
    let pad = 64.0;
    let (n, unit) = amount(s);
    let number = crate::i18n::grouped(n);
    let big = c.fit(&number, st(330.0, W::Heavy, pal.ink).spaced(-10.0), label.width() - pad * 2.0, 100.0);
    let height = big.size * 0.80;
    let top = label.top() + pad - 14.0;
    let r = c.text(pos2(pad - big.size * 0.04, top + height / 2.0), Align2::LEFT_CENTER, &number, big);
    if r.right() + 200.0 < label.right() - pad {
        // Beside it, on the number's own line.
        c.text(pos2(r.right() + 20.0, top + height + 4.0), Align2::LEFT_BOTTOM, &unit, st(72.0, W::Heavy, pal.accent));
    }
    upper_text(c, pos2(label.right() - pad, label.top() + pad), Align2::RIGHT_TOP, &period_title(s), 26.0, pal.dim);
    let style = st(40.0, W::Semibold, pal.ink).wrap(label.width() - pad * 2.0, 2).leading(1.16);
    // As many artists as fit whole, a name broken over two lines only if it has to be.
    let names = |n: usize| s.top_artists.iter().take(n).map(|a| a.name.replace(' ', "\u{a0}")).collect::<Vec<_>>().join(", ");
    let n = [3, 2].into_iter().find(|&n| c.measure(&names(n), Style { rows: 9, ..style }).y <= 40.0 * 1.16 * 2.5).unwrap_or(1);
    c.text(pos2(pad, top + height + 36.0), Align2::LEFT_TOP, &names(n), style);
    c.wordmark(pos2(pad, size.y - pad + 6.0), Align2::LEFT_BOTTOM, 28.0, pal);
}

/// Your listening as a record: a groove for each weekday, Monday outside, a turn of it a
/// day from midnight at the top, thicker where you listened more.
fn record(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 80.0;
    let center = pos2(size.x / 2.0, 690.0);
    let radius = 610.0;
    let vinyl = if luma(pal.bg) > 130.0 { Color32::from_rgb(28, 23, 20) } else { mix(pal.bg, Color32::BLACK, 0.72) };
    c.disc(center, radius, vinyl);
    // Fine grooves under the thick ones.
    let mut r = 236.0;
    while r < radius - 14.0 {
        c.ring(center, r, 1.5, Color32::from_white_alpha(12));
        r += 9.0;
    }
    let max = s.heat_max().max(1) as f32;
    let shares = shares(s);
    const GROOVE: f32 = 50.0;
    for (d, row) in s.heat.iter().enumerate() {
        let at_turn = |turn: f32| {
            // Each hour in the middle of its part of the turn, eased into the next.
            let h = turn * 24.0 + 23.5;
            let (i, f) = (h.floor(), h.fract());
            let v = |i: f32| (row[i as usize % 24].heard_ms as f32 / max).sqrt();
            let f = f * f * (3.0 - 2.0 * f);
            let t = v(i) + (v(i + 1.0) - v(i)) * f;
            // The hour's sky, or the look's own colors, day by day.
            let color = match pal.look {
                Look::Cover | Look::Paper => mix(sky(turn * 24.0), Color32::WHITE, 0.12),
                _ => pal.block(pal.accent, d % 4),
            };
            (3.0 + (GROOVE - 7.0) * t, mix(vinyl, color, 0.4 + 0.6 * t.min(1.0)))
        };
        c.ridge(center, radius - 44.0 - GROOVE * d as f32, at_turn);
    }
    let (url, seed) = shares.first().map_or((None, "♪"), |x| (x.0, x.1));
    c.cover_disc(center, 200.0, url, seed);
    c.disc(center, 17.0, pal.bg);
    for (h, align, off) in [(0, Align2::CENTER_BOTTOM, vec2(0.0, -14.0)), (6, Align2::LEFT_CENTER, vec2(22.0, 0.0)), (12, Align2::CENTER_TOP, vec2(0.0, 14.0)), (18, Align2::RIGHT_CENTER, vec2(-22.0, 0.0))] {
        let a = h as f32 / 24.0 * std::f32::consts::TAU;
        c.text(center + vec2(a.sin(), -a.cos()) * radius + off, align, &hour(h), st(28.0, W::Bold, pal.dim));
    }

    let foot = size.y - 64.0;
    let (n, unit) = amount(s);
    let title = format!("{} {unit}", crate::i18n::grouped(n));
    let t = c.text(pos2(pad - 4.0, foot + 12.0), Align2::LEFT_BOTTOM, &title, st(128.0, W::Heavy, pal.ink).spaced(-3.0));
    upper_text(c, pos2(pad, t.top() + 4.0), Align2::LEFT_BOTTOM, &period_title(s), 28.0, pal.accent);
    let right = size.x - pad;
    c.text(pos2(right, t.top() + 4.0), Align2::RIGHT_BOTTOM, tr!("recap-card-record"), st(28.0, W::Medium, pal.dim).clip(right - pad - 420.0));
    if let Some(h) = s.peak_hour() {
        c.text(pos2(right, t.top() + 24.0), Align2::RIGHT_TOP, &tr!("recap-card-loudest", hour = hour(h)), st(42.0, W::Bold, pal.ink));
    }
    c.wordmark(pos2(right, foot), Align2::RIGHT_BOTTOM, 28.0, pal);
}

fn lead_name(s: &Stats) -> String {
    s.top_artists.first().map(|a| a.name.clone()).unwrap_or_default()
}

// ------------------------------------------------------------------ story

pub const SLIDE: (u32, u32) = (1080, 1860);
pub const SLIDES: usize = 4;

pub fn slide_name(i: usize) -> &'static str {
    match i {
        0 => tr!("recap-slide-time"),
        1 => tr!("recap-slide-artist"),
        2 => tr!("recap-slide-rhythm"),
        _ => tr!("recap-slide-top"),
    }
}

/// A story slide; the progress at the top shows it as `index` of [`SLIDES`].
pub fn slide(c: &mut Canvas, index: usize, s: &Stats, pal: &Palette) {
    let size = vec2(SLIDE.0 as f32, SLIDE.1 as f32);
    c.fill(Rect::from_min_size(Pos2::ZERO, size), 0.0, pal.bg);
    // What to write in at the top and at the foot, on what's there.
    let (top, foot) = match index {
        0 => slide_time(c, size, s, pal),
        1 => slide_artist(c, size, s, pal),
        2 => slide_rhythm(c, size, s),
        _ => slide_top(c, size, s, pal),
    };
    let seg = (size.x - PAD * 2.0 - 12.0 * (SLIDES - 1) as f32) / SLIDES as f32;
    for i in 0..SLIDES {
        let r = Rect::from_min_size(pos2(PAD + i as f32 * (seg + 12.0), 60.0), vec2(seg, 8.0));
        c.fill(r, 4.0, if i <= index { top } else { top.gamma_multiply(0.28) });
    }
    c.text(pos2(PAD, size.y - 60.0), Align2::LEFT_BOTTOM, "Aeri", st(36.0, W::Heavy, foot));
    c.text(pos2(size.x - PAD, size.y - 60.0), Align2::RIGHT_BOTTOM, SITE, st(32.0, W::Semibold, foot));
}

const PAD: f32 = 64.0;

/// The color around a slide in the window: its own ground, darker.
pub fn surround(index: usize, s: &Stats, pal: &Palette, tints: &Tints) -> Color32 {
    match index {
        1 => {
            let tint = s.top_artists.first().and_then(|a| tints.get(a.art.as_deref()?)).copied();
            at(tint.unwrap_or(pal.accent), 64.0)
        }
        2 => Color32::from_rgb(38, 30, 84),
        _ => pal.bg2,
    }
}

/// The hours, built out of the covers you heard, over the period's skyline.
fn slide_time(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) -> (Color32, Color32) {
    let width = size.x - PAD * 2.0;
    let k = c.text(pos2(PAD, 120.0), Align2::LEFT_TOP, &tr!("recap-story-time-kicker", period = period_word(s.period), year = year(s)), st(58.0, W::Bold, pal.ink).wrap(width, 2).leading(1.1));
    let (n, unit) = amount(s);
    let top = k.bottom() + 40.0;
    let tall = cover_number(c, Rect::from_min_max(pos2(PAD, top), pos2(size.x - PAD + 6.0, top + 800.0)), n, s);
    let m = s.total.heard_ms / 60_000 % 60;
    let unit = if hours(s.total.heard_ms) > 0 { tr!("recap-story-hours-and-minutes", h = n, m = m) } else { unit };
    let style = c.fit(&unit, st(98.0, W::Heavy, pal.accent).spaced(-1.5), width, 50.0);
    let rest = c.text(pos2(PAD - 3.0, top + tall + 22.0), Align2::LEFT_TOP, &unit, style);
    let line = tr!("recap-story-time-line", daily = hm(s.daily_average_ms()), active = s.active_days, days = s.days());
    // On one line if it nearly fits, so no word is left alone on a second.
    let style = c.fit(&line, st(42.0, W::Semibold, pal.ink), width, 38.0).wrap(width, 3).leading(1.2);
    let p = c.text(pos2(PAD, rest.bottom() + 12.0), Align2::LEFT_TOP, &line, style);

    let ground = size.y - 150.0;
    let sky = Rect::from_min_max(pos2(0.0, (p.bottom() + 130.0).max(ground - 520.0)), pos2(size.x, ground));
    skyline(c, sky, s, pal);
    c.fill(Rect::from_min_max(pos2(0.0, ground), size.to_pos2()), 0.0, pal.bg2);
    if let Some((i, b)) = s.ribbon.iter().enumerate().max_by_key(|(i, b)| (b.heard_ms, std::cmp::Reverse(*i))).filter(|x| x.1.heard_ms > 0) {
        // Over the tallest tower, kept on the slide.
        let step = sky.width() / s.ribbon.len() as f32;
        let when = if b.start == b.end { date(b.start) } else { date_range(b.start, b.end) };
        let text = format!("{when}  ·  {}", hm(b.heard_ms));
        let style = st(32.0, W::Bold, pal.ink.gamma_multiply(c.enter(1.0, 0.4)));
        let w = c.measure(&text, style).x;
        let x = (step * (i as f32 + 0.5) - w / 2.0).clamp(PAD, (size.x - PAD - w).max(PAD));
        c.text(pos2(x, sky.top() - 14.0), Align2::LEFT_BOTTOM, &text, style);
    }
    (pal.ink, pal.ink)
}

/// The top artist, as their gig poster.
fn slide_artist(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) -> (Color32, Color32) {
    let width = size.x - PAD * 2.0;
    let Some(a) = s.top_artists.first() else {
        c.text(pos2(PAD, 140.0), Align2::LEFT_TOP, tr!("recap-story-no-artist"), st(80.0, W::Heavy, pal.ink).wrap(width, 5).leading(1.06));
        return (pal.ink, pal.ink);
    };
    let tint = c.tint(a.art.as_deref(), &a.name).unwrap_or(pal.accent);
    let ground = at(tint, 150.0);
    let ink = at(tint, 20.0);
    c.fill(Rect::from_min_size(Pos2::ZERO, size), 0.0, ground);

    // Their name all over the wall behind.
    let style = st(196.0, W::Heavy, mix(ground, ink, 0.13)).spaced(-4.0);
    let name = a.name.to_uppercase() + "  ";
    let one = c.measure(&name, style).x.max(60.0);
    let wall = name.repeat((size.x * 2.0 / one).ceil() as usize + 1);
    for row in 0..8 {
        let off = (row as f32 * 0.37 * one) % one;
        c.text(pos2(-off, 60.0 + 162.0 * row as f32), Align2::LEFT_CENTER, &wall, style);
    }

    let foot = size.y - 372.0;
    c.fill(Rect::from_min_max(pos2(0.0, foot), size.to_pos2()), 0.0, ink);
    let lines = stacked(c, &a.name, width, 560.0, 330.0);
    let tall: f32 = lines.iter().map(|l| l.1 * STACK).sum();
    let name_top = foot - 40.0 - tall;
    let side = (name_top - 170.0 + 60.0).clamp(420.0, 860.0);
    let middle = pos2(size.x / 2.0, 150.0 + side / 2.0 + 14.0);
    let t = c.enter(0.0, 0.4);
    c.print(middle, side * (1.3 - 0.3 * t), -0.075 - 0.22 * (1.0 - t), a.art.as_deref(), &a.name, Color32::from_rgb(250, 247, 240));
    // The number one, stuck on its corner.
    let badge = middle + vec2(side * 0.46, -side * 0.36);
    let t = c.enter(0.4, 0.25);
    c.disc(badge, 104.0 * t, ink);
    c.text(badge, Align2::CENTER_CENTER, "#1", st(104.0, W::Heavy, ground.gamma_multiply(t * t)).spaced(-3.0));
    draw_stacked(c, pos2(PAD, name_top), &lines, ink);

    let line = tr!("recap-story-artist-share", share = pct(s.top_artist_share()), period = period_word(s.period), year = year(s));
    let p = c.text(pos2(PAD, foot + 44.0), Align2::LEFT_TOP, &line, st(50.0, W::Bold, ground).wrap(width, 2).leading(1.1));
    let song = a.top_song.as_ref().map(|(title, plays)| tr!("recap-story-top-song", title = title.as_str(), plays = *plays)).unwrap_or_default();
    c.text(pos2(PAD, p.bottom() + 16.0), Align2::LEFT_TOP, &song, st(38.0, W::Medium, mix(ink, ground, 0.8)).wrap(width, 2).leading(1.15));
    (ink, ground)
}

/// The sky's color through the day, at these hours.
const SKY: [(f32, [u8; 3]); 14] = [
    (0.0, [52, 58, 168]),
    (3.0, [58, 48, 150]),
    (5.0, [142, 72, 172]),
    (6.0, [232, 104, 128]),
    (7.0, [250, 150, 106]),
    (9.0, [253, 208, 112]),
    (12.0, [126, 208, 240]),
    (15.0, [98, 186, 238]),
    (17.0, [253, 200, 92]),
    (18.0, [250, 146, 72]),
    (19.0, [240, 92, 92]),
    (20.0, [204, 66, 132]),
    (22.0, [116, 64, 178]),
    (24.0, [52, 58, 168]),
];

fn sky(h: f32) -> Color32 {
    let i = SKY.iter().rposition(|k| k.0 <= h).unwrap_or(0).min(SKY.len() - 2);
    let ((a, from), (b, to)) = (SKY[i], SKY[i + 1]);
    let c = |v: [u8; 3]| Color32::from_rgb(v[0], v[1], v[2]);
    mix(c(from), c(to), (h - a) / (b - a))
}

/// The hours of the day as beams in the color of their sky, from sunrise to sunrise.
fn slide_rhythm(c: &mut Canvas, size: Vec2, s: &Stats) -> (Color32, Color32) {
    let night = Color32::from_rgb(16, 13, 38);
    let ink = Color32::from_rgb(255, 248, 238);
    c.fill(Rect::from_min_size(Pos2::ZERO, size), 0.0, night);
    let width = size.x - PAD * 2.0;
    let Some(peak) = s.peak_hour() else {
        c.text(pos2(PAD, 140.0), Align2::LEFT_TOP, tr!("recap-story-no-rhythm"), st(80.0, W::Heavy, ink).wrap(width, 5).leading(1.06));
        return (ink, ink);
    };
    let h = c.text(pos2(PAD, 112.0), Align2::LEFT_TOP, tr!("recap-story-stride"), st(58.0, W::Bold, ink).clip(width));
    let time = hour(peak);
    let big = c.fit(&time, st(270.0, W::Heavy, mix(sky(peak as f32), Color32::WHITE, 0.25)).spaced(-8.0), width, 100.0);
    c.text(pos2(PAD - 10.0, h.bottom() + big.size * 0.46), Align2::LEFT_CENTER, &time, big);

    let chart = Rect::from_min_max(pos2(0.0, h.bottom() + big.size * 0.92 + 26.0), pos2(size.x, size.y - 420.0));
    let max = s.hours.iter().copied().max().unwrap_or(0).max(1) as f32;
    let step = chart.height() / 24.0;
    // Room at the right for the hours' names.
    let reach = size.x - 190.0;
    for row in 0..24 {
        let h = (row + 6) % 24;
        let y = chart.top() + step * row as f32;
        let color = sky(h as f32);
        c.fill(Rect::from_min_size(pos2(0.0, y), vec2(size.x, step + 0.5)), 0.0, mix(night, color, 0.13));
        if s.hours[h] > 0 {
            let len = (reach * s.hours[h] as f32 / max).max(14.0) * c.enter(0.1 + 0.02 * row as f32, 0.55);
            c.fill(Rect::from_min_max(pos2(0.0, y), pos2(len, y + step + 0.5)), 0.0, color);
        }
        if h.is_multiple_of(3) {
            c.text(pos2(size.x - PAD, y + step / 2.0), Align2::RIGHT_CENTER, &hour(h), st(30.0, W::Bold, mix(color, Color32::WHITE, 0.35)));
        }
    }

    let y = chart.bottom() + 34.0;
    let col = width / 3.0;
    let cells = [(s.late_share(), tr!("recap-story-late"), 23.0), (s.day_share(), tr!("recap-story-daytime"), 12.0), (s.finish_rate(), tr!("recap-card-heard-to-end"), 17.0)];
    for (i, (share, label, h)) in cells.into_iter().enumerate() {
        let x = PAD + col * i as f32;
        let v = c.text(pos2(x, y), Align2::LEFT_TOP, &pct(share), st(92.0, W::Heavy, mix(sky(h), Color32::WHITE, 0.25)).spaced(-2.0));
        c.text(pos2(x, v.bottom() - 4.0), Align2::LEFT_TOP, label, st(32.0, W::Semibold, ink).wrap(col - 24.0, 2).leading(1.15));
    }
    (ink, ink)
}

/// The top five as the spines of a stack of records.
fn slide_top(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) -> (Color32, Color32) {
    let width = size.x - PAD * 2.0;
    let title = tr!("recap-story-in-full", period = period_word(s.period), year = year(s));
    let style = c.fit(&title, st(124.0, W::Heavy, pal.ink).spaced(-3.0), width, 60.0);
    let head = c.text(pos2(PAD - 5.0, 106.0), Align2::LEFT_TOP, &title, style);
    let mut y = head.bottom() + 26.0;
    for (i, (t, height)) in s.top_songs.iter().zip([400.0, 248.0, 212.0, 184.0, 164.0]).enumerate() {
        // Counted down: the first comes in last.
        let off = (1.0 - c.enter(0.13 * (4 - i) as f32, 0.45)) * size.x;
        let r = Rect::from_min_size(pos2(off, y), vec2(size.x, height));
        let art = t.song.art.as_deref();
        let tint = c.tint(art, &t.song.title).unwrap_or(pal.accent);
        let color = pal.block(tint, i);
        let ink = ink_on(color);
        c.fill(r, 0.0, color);
        c.cover(Rect::from_min_max(pos2(r.right() - height, r.top()), r.max), 0.0, art, &t.song.title);
        let rank = height * 0.62;
        let n = c.text(pos2(r.left() + PAD - rank * 0.05, r.center().y), Align2::LEFT_CENTER, &(i + 1).to_string(), st(rank, W::Heavy, ink));
        let x = n.right().max(r.left() + PAD + 104.0) + 26.0;
        let room = r.right() - height - x - 30.0;
        let big = [68.0, 50.0, 46.0, 42.0, 40.0][i];
        let title = st(big, W::Heavy, ink).wrap(room, if i < 2 { 3 - i } else { 1 }).leading(1.04);
        let sub = st(if i == 0 { 36.0 } else { 30.0 }, W::Semibold, mix(color, ink, 0.82));
        let count = plays(t.tally.counted);
        let artist = t.song.artist_names();
        // The first has the height for the plays on a line of their own; the others' artist
        // is cut short before the plays are.
        let (artist, count) = if i == 0 { (artist, count) } else { (artist, format!("  ·  {count}")) };
        let count_w = if i == 0 { 0.0 } else { c.measure(&count, sub).x };
        let (th, sh) = (c.measure(&t.song.title, title).y, c.measure(&count, sub).y);
        let top = r.center().y - (th + 6.0 + sh * if i == 0 { 2.0 } else { 1.0 }) / 2.0;
        c.text(pos2(x, top), Align2::LEFT_TOP, &t.song.title, title);
        let a = c.text(pos2(x, top + th + 6.0), Align2::LEFT_TOP, &artist, sub.clip(room - count_w));
        c.text(if i == 0 { pos2(x, a.bottom()) } else { a.right_top() }, Align2::LEFT_TOP, &count, sub);
        y += height;
    }
    let names: Vec<&str> = s.top_artists.iter().take(3).map(|a| a.name.as_str()).collect();
    let line = match names.as_slice() {
        [] => String::new(),
        [a] => tr!("recap-card-led-by", artist = *a),
        [a, b] => tr!("recap-story-with-2", a = *a, b = *b),
        [a, b, d, ..] => tr!("recap-story-with-3", a = *a, b = *b, c = *d),
    };
    let p = c.text(pos2(PAD, y + 38.0), Align2::LEFT_TOP, &line, st(42.0, W::Bold, pal.ink).wrap(width, 2).leading(1.14));
    let total = story_total(s);
    c.text(pos2(PAD, p.bottom() + 12.0), Align2::LEFT_TOP, &total, st(34.0, W::Medium, pal.dim).clip(width));
    (pal.ink, pal.ink)
}

// ------------------------------------------------------------------ saving

/// What's needed to draw a picture off the window: the app's fonts and the covers' bytes.
pub struct Export {
    pub fonts: egui::FontDefinitions,
    pub covers: Vec<(String, Arc<[u8]>)>,
    pub tints: Tints,
    pub stats: Arc<Stats>,
    pub pal: Palette,
    pub what: Picture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Card(Format),
    Slide(usize),
}

impl Picture {
    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Card(f) => f.size(),
            Self::Slide(_) => SLIDE,
        }
    }
}

/// Draw the picture at its full size. Slow (a fraction of a second): not on the UI thread.
pub fn render(e: &Export) -> image::RgbaImage {
    let (w, h) = e.what.size();
    let mut fonts = egui::epaint::text::Fonts::new(egui::epaint::text::TextOptions { max_texture_side: 8192, ..Default::default() }, e.fonts.clone());
    let mut textures = HashMap::new();
    let mut sizes = HashMap::new();
    for (url, bytes) in &e.covers {
        let Ok(img) = image::load_from_memory(bytes) else { continue };
        let mut img = img.to_rgba8();
        // And halved again and again, for where it's drawn small.
        let mut halves = Vec::new();
        loop {
            let (w, h) = img.dimensions();
            let id = TextureId::User(textures.len() as u64 + 1);
            textures.insert(id, egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()));
            halves.push((id, vec2(w as f32, h as f32)));
            if w.min(h) < 48 {
                break;
            }
            img = image::imageops::thumbnail(&img, w / 2, h / 2);
        }
        sizes.insert(url.clone(), halves);
    }
    let shapes = {
        let fonts = &mut fonts;
        let layout: Layout = Box::new(move |job| fonts.with_pixels_per_point(1.0).layout_job(job));
        let covers: Covers = Box::new(|url, side| {
            let halves: &[(TextureId, Vec2)] = sizes.get(url).map_or(&[], Vec::as_slice);
            halves.iter().rev().find(|h| h.1.min_elem() >= side).or(halves.first()).map_or(Cover::Missing, |h| Cover::Here(h.0, h.1))
        });
        let mut c = Canvas::new(Pos2::ZERO, 1.0, layout, covers, &e.tints);
        match e.what {
            Picture::Card(f) => card(&mut c, f, &e.stats, &e.pal),
            Picture::Slide(i) => slide(&mut c, i, &e.stats, &e.pal),
        }
        c.shapes
    };
    // Laid out first: the glyphs are in the atlas now.
    textures.insert(TextureId::default(), fonts.image());
    crate::raster::render(w, h, e.pal.bg, shapes, &textures, Some(fonts.texture_atlas()))
}

/// A PNG of `img`.
pub fn png(img: &image::RgbaImage) -> anyhow::Result<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

/// "aeri-2026-discord.png".
pub fn file_name(s: &Stats, what: Picture) -> String {
    let period = match s.period {
        Period::Year => year(s).to_string(),
        p => p.key().to_owned(),
    };
    match what {
        Picture::Card(f) => format!("aeri-{period}-{}.png", f.key()),
        Picture::Slide(i) => format!("aeri-{period}-story-{}.png", i + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recap::{Ended, Play, Scope, SongInfo};

    fn stats(plays: usize) -> Stats {
        let today = recap::days_from_civil(2026, 12, 19);
        let songs: Vec<SongInfo> = (0..6)
            .map(|i| SongInfo {
                id: format!("s{i}"),
                title: format!("Song number {i} with a rather long title"),
                artists: vec![(Some(format!("UC{}", i % 3)), format!("Artist {}", i % 3))],
                album: Some((Some(format!("MP{}", i % 2)), format!("Album {}", i % 2))),
                length_ms: Some(180_000 + i as u64 * 10_000),
                art: Some(format!("https://example.com/{i}.jpg")),
                hidden: false,
            })
            .collect();
        let plays: Vec<Play> = (0..plays)
            .map(|i| Play {
                song: i % 6,
                started_ms: (today - (i as i64 % 25)) * recap::DAY_MS + (i as i64 * 7 % 24) * 3_600_000,
                offset_min: 0,
                heard_ms: 150_000 + (i as u64 % 5) * 10_000,
                length_ms: Some(180_000),
                ended: if i % 4 == 0 { Ended::Changed } else { Ended::Done },
                source: if i % 2 == 0 { Source::Album } else { Source::Playlist },
            })
            .collect();
        recap::compute(&songs, &plays, Period::Month, Scope::Account, today)
    }

    fn export(stats: Stats, what: Picture, look: Look) -> Export {
        // A real cover for the first song, so a picture goes through too.
        let mut cover = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(64, 48, image::Rgba([200, 30, 30, 255])).write_to(&mut cover, image::ImageFormat::Png).unwrap();
        Export {
            fonts: egui::FontDefinitions::default(),
            covers: vec![("https://example.com/0.jpg".into(), Arc::from(cover.into_inner()))],
            tints: Tints::from([("https://example.com/0.jpg".into(), Color32::from_rgb(200, 30, 30))]),
            stats: Arc::new(stats),
            pal: palette(look, Some(Color32::from_rgb(40, 90, 200))),
            what,
        }
    }

    #[test]
    fn every_card_and_slide_renders_at_its_size() {
        let s = stats(120);
        for (i, f) in Format::ALL.into_iter().enumerate() {
            let img = render(&export(s.clone(), Picture::Card(f), Look::ALL[i % 4]));
            assert_eq!(img.dimensions(), f.size(), "{f:?}");
            // Not one flat color: something was drawn.
            let first = img.get_pixel(0, 0);
            assert!(img.pixels().any(|p| p != first), "{f:?} is blank");
            assert!(img.pixels().all(|p| p.0[3] == 255), "{f:?} has see-through pixels");
            let bytes = png(&img).unwrap();
            assert_eq!(&bytes[1..4], b"PNG");
        }
        for i in 0..SLIDES {
            let img = render(&export(s.clone(), Picture::Slide(i), Look::Cover));
            assert_eq!(img.dimensions(), SLIDE);
        }
    }

    #[test]
    fn an_empty_history_still_makes_every_picture() {
        let s = recap::compute(&[], &[], Period::Week, Scope::Account, 20_000);
        for f in Format::ALL {
            assert_eq!(render(&export(s.clone(), Picture::Card(f), Look::Paper)).dimensions(), f.size());
        }
        for i in 0..SLIDES {
            assert_eq!(render(&export(s.clone(), Picture::Slide(i), Look::Obsidian)).dimensions(), SLIDE);
        }
    }

    #[test]
    fn words_for_times_and_dates() {
        assert_eq!(hm(0), "0 m");
        assert_eq!(hm(3_600_000 * 142 + 18 * 60_000 + 59_000), "142 h 18 m");
        assert_eq!(hour(0), "12 AM");
        assert_eq!(hour(23), "11 PM");
        assert_eq!(hour(12), "12 PM");
        let d = |y, m, d| recap::days_from_civil(y, m, d);
        assert_eq!(date_range(d(2026, 9, 1), d(2026, 11, 30)), "Sep 1 – Nov 30, 2026");
        assert_eq!(date_range(d(2025, 12, 20), d(2026, 1, 2)), "Dec 20, 2025 – Jan 2, 2026");
        assert_eq!(pct(0.644), "64%");
        assert_eq!(story_total(&stats(1)), "2 m · 1 song · 1 play");
        assert_eq!(story_total(&Stats { songs: 1_204, ..stats(1_200) }), "56 h 40 m · 1,204 songs · 1,200 plays");
    }

    #[test]
    fn file_names_say_what_and_when() {
        let s = stats(10);
        assert_eq!(file_name(&s, Picture::Card(Format::Discord)), "aeri-30-days-discord.png");
        assert_eq!(file_name(&s, Picture::Slide(0)), "aeri-30-days-story-1.png");
    }
}
