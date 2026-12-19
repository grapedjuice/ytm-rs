//! The Recap's pictures: the share cards and the story's slides. Each is drawn once, in the
//! card's own pixels, onto a [`Canvas`]; the window shows it scaled to fit, with its own
//! fonts and covers, and a PNG is the same drawing at one point to a pixel (`raster`).

use std::sync::Arc;

use egui::epaint::{CornerRadius, Mesh, RectShape, Stroke, StrokeKind, TextShape, Vertex};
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

    /// Its shape, as people know it.
    pub fn ratio(self) -> &'static str {
        match self {
            Self::Discord => "16:9",
            Self::Cassette => tr!("recap-format-cassette-ratio"),
            Self::Poster => "4:5",
            Self::Mosaic | Self::Fingerprint => "1:1",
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

/// The warm amber the Recap wears when the cover has no color to give.
pub const AMBER: Color32 = Color32::from_rgb(217, 163, 95);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Color32,
    pub bg2: Color32,
    pub ink: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    /// A quiet surface on the background.
    pub panel: Color32,
    pub line: Color32,
    /// The cover's blurred picture shows behind it all.
    pub wash: bool,
}

pub fn palette(look: Look, cover_accent: Option<Color32>) -> Palette {
    let light = |ink: Color32, a: f32| ink.gamma_multiply(a);
    match look {
        Look::Cover => {
            let accent = lift(cover_accent.unwrap_or(AMBER));
            let ink = Color32::from_rgb(247, 242, 235);
            Palette {
                bg: mix(Color32::from_rgb(12, 11, 12), accent, 0.20),
                bg2: mix(Color32::from_rgb(8, 8, 9), accent, 0.05),
                ink,
                dim: light(ink, 0.66),
                faint: light(ink, 0.36),
                accent,
                panel: Color32::from_white_alpha(14),
                line: Color32::from_white_alpha(28),
                wash: true,
            }
        }
        Look::Paper => {
            let ink = Color32::from_rgb(43, 33, 23);
            Palette {
                bg: Color32::from_rgb(245, 237, 222),
                bg2: Color32::from_rgb(233, 220, 196),
                ink,
                dim: light(ink, 0.68),
                faint: light(ink, 0.38),
                accent: Color32::from_rgb(182, 84, 44),
                panel: Color32::from_black_alpha(12),
                line: Color32::from_black_alpha(34),
                wash: false,
            }
        }
        Look::Obsidian => {
            let ink = Color32::from_rgb(244, 244, 245);
            Palette {
                bg: Color32::from_rgb(22, 22, 24),
                bg2: Color32::from_rgb(6, 6, 7),
                ink,
                dim: light(ink, 0.6),
                faint: light(ink, 0.3),
                accent: Color32::from_rgb(236, 236, 238),
                panel: Color32::from_white_alpha(12),
                line: Color32::from_white_alpha(26),
                wash: false,
            }
        }
        Look::Emerald => {
            let ink = Color32::from_rgb(236, 246, 240);
            Palette {
                bg: Color32::from_rgb(12, 62, 48),
                bg2: Color32::from_rgb(4, 30, 24),
                ink,
                dim: light(ink, 0.66),
                faint: light(ink, 0.36),
                accent: Color32::from_rgb(233, 197, 110),
                panel: Color32::from_white_alpha(14),
                line: Color32::from_white_alpha(30),
                wash: false,
            }
        }
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Bright enough to read on the dark cards.
fn lift(c: Color32) -> Color32 {
    let luma = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
    if luma >= 120.0 { c } else { mix(c, Color32::WHITE, ((120.0 - luma) / 255.0 * 1.6).min(0.6)) }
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
            Self::Heavy => FontFamily::Name("extrabold".into()),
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
/// A cover's picture by its address, with its size in pixels; None while it isn't there.
pub type Covers<'a> = Box<dyn FnMut(&str) -> Option<(TextureId, Vec2)> + 'a>;

pub struct Canvas<'a> {
    pub shapes: Vec<Shape>,
    origin: Pos2,
    scale: f32,
    layout: Layout<'a>,
    covers: Covers<'a>,
    /// The lead cover, blurred, for the cover look's wash.
    ambient: Option<TextureId>,
}

impl<'a> Canvas<'a> {
    /// Card pixels are drawn `scale` to a unit from `origin`.
    pub fn new(origin: Pos2, scale: f32, layout: Layout<'a>, covers: Covers<'a>, ambient: Option<TextureId>) -> Self {
        Self { shapes: Vec::new(), origin, scale, layout, covers, ambient }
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

    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, color: Color32) {
        let shape = RectShape::stroke(self.r(r), self.radius(radius), Stroke::new(width * self.scale, color), StrokeKind::Inside);
        self.shapes.push(shape.into());
    }

    /// A soft shadow under `r`.
    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, color: Color32) {
        let shape = RectShape::filled(self.r(r), self.radius(radius), color).with_blur_width(blur * self.scale);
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

    pub fn vgradient(&mut self, r: Rect, top: Color32, bottom: Color32) {
        self.quad([r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], [top, top, bottom, bottom], None);
    }

    /// A round glow, `color` in the middle fading out at `radius`.
    pub fn glow(&mut self, center: Pos2, radius: f32, color: Color32) {
        const STEPS: usize = 64;
        const RINGS: usize = 6;
        let mut mesh = Mesh::default();
        mesh.vertices.push(Vertex { pos: self.p(center), uv: egui::epaint::WHITE_UV, color });
        for ring in 1..=RINGS {
            let t = ring as f32 / RINGS as f32;
            // Smooth falloff, without a visible edge.
            let fade = (1.0 - t).powi(2);
            for i in 0..STEPS {
                let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
                let p = center + Vec2::angled(a) * radius * t;
                mesh.vertices.push(Vertex { pos: self.p(p), uv: egui::epaint::WHITE_UV, color: color.gamma_multiply(fade) });
            }
        }
        for i in 0..STEPS as u32 {
            let j = (i + 1) % STEPS as u32;
            mesh.add_triangle(0, 1 + i, 1 + j);
            for ring in 0..(RINGS - 1) as u32 {
                let (a, b) = (1 + ring * STEPS as u32, 1 + (ring + 1) * STEPS as u32);
                mesh.add_triangle(a + i, b + i, a + j);
                mesh.add_triangle(a + j, b + i, b + j);
            }
        }
        self.shapes.push(Shape::mesh(mesh));
    }

    pub fn circle(&mut self, center: Pos2, radius: f32, color: Color32) {
        self.shapes.push(Shape::circle_filled(self.p(center), radius * self.scale, color));
    }

    pub fn ring(&mut self, center: Pos2, radius: f32, width: f32, color: Color32) {
        self.shapes.push(Shape::circle_stroke(self.p(center), radius * self.scale, Stroke::new(width * self.scale, color)));
    }

    pub fn line(&mut self, a: Pos2, b: Pos2, width: f32, color: Color32) {
        self.shapes.push(Shape::line_segment([self.p(a), self.p(b)], Stroke::new(width * self.scale, color)));
    }

    /// A bar from the middle of a dial outward: from `inner` to `outer` along `angle`
    /// (0 is up, clockwise), `width` wide.
    pub fn spoke(&mut self, center: Pos2, angle: f32, inner: f32, outer: f32, width: f32, color: Color32) {
        let dir = vec2(angle.sin(), -angle.cos());
        let side = vec2(dir.y, -dir.x) * width * 0.5;
        let (a, b) = (center + dir * inner, center + dir * outer);
        self.quad([a - side, a + side, b + side, b - side], [color; 4], None);
        // Rounded at the far end.
        self.circle(b, width * 0.5, color);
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

    /// A cover, square-cropped, or a made-up one from `seed` while there's no picture.
    pub fn cover(&mut self, r: Rect, radius: f32, url: Option<&str>, seed: &str) {
        if let Some((id, size)) = url.and_then(|u| (self.covers)(u)) {
            let uv = crate::model::Thumb { url: String::new(), width: size.x as u32, height: size.y as u32 }.square_uv();
            let shape = RectShape::filled(self.r(r), self.radius(radius), Color32::WHITE).with_texture(id, uv);
            self.shapes.push(shape.into());
            return;
        }
        self.made_up_cover(r, radius, seed);
    }

    fn made_up_cover(&mut self, r: Rect, radius: f32, seed: &str) {
        let hue = hash(seed) as f32 / u32::MAX as f32;
        let a: Color32 = egui::ecolor::Hsva::new(hue, 0.55, 0.62, 1.0).into();
        let b: Color32 = egui::ecolor::Hsva::new((hue + 0.12) % 1.0, 0.7, 0.28, 1.0).into();
        self.fill(r, radius, b);
        // The gradient inside the rounding: a corner glow does it without a clip.
        self.glow(r.left_top() + r.size() * 0.25, r.width() * 0.95, a);
        self.glow(r.right_bottom() - r.size() * 0.1, r.width() * 0.5, b.gamma_multiply(0.8));
        let initial: String = seed.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "♪".into());
        self.text(r.center(), Align2::CENTER_CENTER, &initial, st(r.height() * 0.46, W::Heavy, Color32::from_white_alpha(200)));
    }

    /// The card's ground: its colors, a glow of its accent and, in the cover look, the
    /// cover's blurred picture.
    pub fn ground(&mut self, size: Vec2, pal: &Palette) {
        let r = Rect::from_min_size(Pos2::ZERO, size);
        self.vgradient(r, pal.bg, pal.bg2);
        if pal.wash
            && let Some(id) = self.ambient
        {
            // The middle of the blurred cover, stretched over the card.
            let aspect = size.x / size.y;
            let uv = if aspect > 1.0 {
                let h = 1.0 / aspect;
                Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
            } else {
                Rect::from_min_max(pos2(0.5 - aspect / 2.0, 0.0), pos2(0.5 + aspect / 2.0, 1.0))
            };
            let tint = Color32::from_white_alpha(150);
            self.quad([r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], [tint; 4], Some((id, uv)));
            self.vgradient(r, pal.bg.gamma_multiply(0.35), pal.bg2.gamma_multiply(0.92));
        }
        let span = size.x.max(size.y);
        self.glow(pos2(size.x * 0.12, size.y * 0.08), span * 0.7, pal.accent.gamma_multiply(if pal.wash { 0.16 } else { 0.10 }));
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

/// Whole hours, rounded down, as a number: "142".
pub fn hours(ms: u64) -> u64 {
    ms / 3_600_000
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

/// "3:41", "1:02:05".
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// The lead picture: the top album's, else the top artist's, else the top song's.
pub fn lead_art(s: &Stats) -> Option<&str> {
    s.top_albums.first().and_then(|a| a.art.as_deref()).or_else(|| s.top_artists.first().and_then(|a| a.art.as_deref())).or_else(|| s.top_songs.first().and_then(|t| t.song.art.as_deref()))
}

/// Up to `n` different covers from the top songs, most played first.
pub fn covers(s: &Stats, n: usize) -> Vec<(Option<&str>, &str)> {
    let mut out: Vec<(Option<&str>, &str)> = Vec::new();
    for t in &s.top_songs {
        let art = t.song.art.as_deref();
        if art.is_some() && out.iter().any(|o| o.0 == art) {
            continue;
        }
        out.push((art, &t.song.title));
        if out.len() == n {
            break;
        }
    }
    out
}

/// Every cover a card or slide shows, for fetching them before it's saved.
pub fn urls(s: &Stats) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |u: Option<&str>| {
        if let Some(u) = u
            && !out.iter().any(|o| o == u)
        {
            out.push(u.to_owned());
        }
    };
    add(lead_art(s));
    s.top_artists.iter().take(3).for_each(|a| add(a.art.as_deref()));
    s.top_songs.iter().take(8).for_each(|t| add(t.song.art.as_deref()));
    out
}

// ------------------------------------------------------------------ share cards

pub fn card(c: &mut Canvas, format: Format, s: &Stats, pal: &Palette) {
    let (w, h) = format.size();
    let size = vec2(w as f32, h as f32);
    c.ground(size, pal);
    match format {
        Format::Discord => discord(c, size, s, pal),
        Format::Cassette => cassette(c, size, s, pal),
        Format::Poster => poster(c, size, s, pal),
        Format::Mosaic => mosaic(c, size, s, pal),
        Format::Fingerprint => fingerprint(c, size, s, pal),
    }
}

fn kicker(c: &mut Canvas, pos: Pos2, align: Align2, text: &str, size: f32, color: Color32) -> Rect {
    c.text(pos, align, &text.to_uppercase(), st(size, W::Bold, color).spaced(size * 0.16))
}

/// A cover lifted off the card.
fn sleeve(c: &mut Canvas, r: Rect, radius: f32, url: Option<&str>, seed: &str) {
    c.shadow(r.translate(vec2(0.0, r.height() * 0.04)), radius, r.width() * 0.12, Color32::from_black_alpha(130));
    c.cover(r, radius, url, seed);
}

fn lead_name(s: &Stats) -> String {
    s.top_artists.first().map(|a| a.name.clone()).unwrap_or_default()
}

/// Bars of the listening ribbon in `r`, the busiest in the accent.
fn ribbon_bars(c: &mut Canvas, r: Rect, s: &Stats, pal: &Palette, max_bars: usize) {
    let buckets: Vec<u64> = squeeze(&s.ribbon.iter().map(|b| b.heard_ms).collect::<Vec<_>>(), max_bars);
    let max = buckets.iter().copied().max().unwrap_or(0).max(1);
    let n = buckets.len().max(1) as f32;
    let step = r.width() / n;
    let bar = (step * 0.62).max(2.0);
    let busiest = buckets.iter().enumerate().max_by_key(|(i, v)| (**v, std::cmp::Reverse(*i))).map(|(i, _)| i);
    for (i, &v) in buckets.iter().enumerate() {
        let hgt = (v as f32 / max as f32 * r.height()).max(r.height() * 0.03);
        let x = r.left() + step * i as f32 + (step - bar) / 2.0;
        let color = if Some(i) == busiest && v > 0 { pal.accent } else { pal.ink.gamma_multiply(if v > 0 { 0.32 } else { 0.12 }) };
        c.fill(Rect::from_min_max(pos2(x, r.bottom() - hgt), pos2(x + bar, r.bottom())), bar.min(12.0) / 2.0, color);
    }
}

/// `v` added up into at most `n` bars.
fn squeeze(v: &[u64], n: usize) -> Vec<u64> {
    if v.len() <= n || n == 0 {
        return v.to_vec();
    }
    let per = v.len().div_ceil(n);
    v.chunks(per).map(|c| c.iter().sum()).collect()
}

fn stat(c: &mut Canvas, pos: Pos2, value: &str, label: &str, size: f32, pal: &Palette, width: f32) {
    let v = c.text(pos, Align2::LEFT_TOP, value, st(size, W::Heavy, pal.ink).clip(width));
    c.text(pos2(pos.x, v.bottom() + size * 0.12), Align2::LEFT_TOP, label, st(size * 0.46, W::Medium, pal.dim).wrap(width, 2));
}

fn discord(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let art = Rect::from_min_size(pos2(90.0, 150.0), Vec2::splat(560.0));
    let lead = s.top_artists.first();
    sleeve(c, art, 30.0, lead.and_then(|a| a.art.as_deref()).or_else(|| lead_art(s)), &lead_name(s));
    let x = 730.0;
    let width = size.x - x - 90.0;
    let k = kicker(c, pos2(x, 150.0), Align2::LEFT_TOP, &tr!("recap-card-on-aeri", period = period_title(s)), 26.0, pal.accent);
    let headline = match lead {
        Some(a) => tr!("recap-card-hours-led-by", hours = hours(s.total.heard_ms), artist = a.name.as_str()),
        None => tr!("recap-card-hours", hours = hours(s.total.heard_ms)),
    };
    let hl = c.text(pos2(x, k.bottom() + 22.0), Align2::LEFT_TOP, &headline, st(82.0, W::Heavy, pal.ink).wrap(width, 3).leading(1.04));
    let y = hl.bottom().max(430.0) + 40.0;
    let col = width / 3.0;
    stat(c, pos2(x, y), &hm(s.daily_average_ms()), tr!("recap-card-a-day"), 52.0, pal, col - 20.0);
    stat(c, pos2(x + col, y), &tr!("recap-days", n = s.longest.days), tr!("recap-card-longest-run"), 52.0, pal, col - 20.0);
    stat(c, pos2(x + col * 2.0, y), &pct(s.finish_rate()), tr!("recap-card-finished"), 52.0, pal, col - 20.0);
    ribbon_bars(c, Rect::from_min_max(pos2(x, 650.0), pos2(size.x - 90.0, 730.0)), s, pal, 60);
    c.wordmark(pos2(size.x - 90.0, size.y - 60.0), Align2::RIGHT_BOTTOM, 26.0, pal);
    c.text(pos2(90.0, size.y - 60.0), Align2::LEFT_BOTTOM, &date_range(s.first_day, s.last_day), st(26.0, W::Medium, pal.dim));
}

fn cassette(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    // A J-card laid flat: the back flap, the spine, the front.
    let flap = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, size.y));
    let spine = Rect::from_min_max(pos2(400.0, 0.0), pos2(520.0, size.y));
    let front = Rect::from_min_max(pos2(520.0, 0.0), pos2(size.x, size.y));
    c.fill(flap, 0.0, pal.panel);
    c.fill(spine, 0.0, pal.accent.gamma_multiply(0.85));
    for x in [spine.left(), spine.right()] {
        c.line(pos2(x, 0.0), pos2(x, size.y), 2.0, pal.line);
    }

    // Front: the cover band, then side A.
    let pad = 70.0;
    let band = Rect::from_min_max(front.left_top() + vec2(pad, pad), pos2(front.right() - pad, pad + 300.0));
    c.fill(band, 18.0, pal.panel);
    let art = Rect::from_min_size(band.left_top(), Vec2::splat(band.height()));
    c.cover(art, 18.0, lead_art(s), &lead_name(s));
    let tx = art.right() + 40.0;
    let tw = band.right() - tx - 30.0;
    let side = c.text(pos2(tx, band.top() + 34.0), Align2::LEFT_TOP, tr!("recap-card-side-a"), st(92.0, W::Heavy, pal.ink));
    let minutes = s.top5_length_ms().div_ceil(60_000);
    let label = tr!("recap-card-tape", minutes = minutes, range = date_range(s.first_day, s.last_day));
    c.text(pos2(tx, side.bottom() + 12.0), Align2::LEFT_TOP, &label, st(30.0, W::Medium, pal.dim).clip(tw));
    c.text(pos2(tx, band.bottom() - 34.0), Align2::LEFT_BOTTOM, &tr!("recap-card-heard-in", time = hm(s.total.heard_ms), period = period_title(s)), st(32.0, W::Semibold, pal.accent).clip(tw));

    let mut y = band.bottom() + 50.0;
    let lx = front.left() + pad;
    let rx = front.right() - pad;
    for (i, t) in s.top_songs.iter().take(5).enumerate() {
        let n = c.text(pos2(lx, y), Align2::LEFT_TOP, &format!("A{}", i + 1), st(34.0, W::Heavy, pal.accent));
        let len = t.song.length_ms.map(clock).unwrap_or_else(|| "–".into());
        let lw = c.text(pos2(rx, y), Align2::RIGHT_TOP, &len, st(34.0, W::Semibold, pal.ink)).width();
        let line = format!("{}  ·  {}", t.song.title, t.song.artist_names());
        let room = rx - lw - 40.0 - (n.right() + 24.0);
        let tr = c.text(pos2(n.right() + 24.0, y), Align2::LEFT_TOP, &line, st(34.0, W::Medium, pal.ink).clip(room));
        // Dotted leader to the length.
        let mut dx = tr.right() + 16.0;
        while dx < rx - lw - 18.0 {
            c.circle(pos2(dx, y + 26.0), 2.0, pal.faint);
            dx += 12.0;
        }
        y += 66.0;
    }
    if s.top_songs.is_empty() {
        c.text(pos2(lx, y), Align2::LEFT_TOP, tr!("recap-card-blank-tape"), st(34.0, W::Medium, pal.dim));
    }
    c.line(pos2(lx, size.y - 120.0), pos2(rx, size.y - 120.0), 2.0, pal.line);
    c.text(pos2(lx, size.y - 70.0), Align2::LEFT_BOTTOM, &tr!("recap-card-side-a-length", length = clock(s.top5_length_ms())), st(30.0, W::Bold, pal.ink));
    c.wordmark(pos2(rx, size.y - 70.0), Align2::RIGHT_BOTTOM, 26.0, pal);

    // Spine, reading down.
    let on_accent = if luma(pal.accent) > 150.0 { Color32::from_rgb(24, 20, 16) } else { Color32::WHITE };
    let spine_text = tr!("recap-card-spine", period = period_title(s), plays = crate::i18n::grouped(u64::from(s.total.counted)));
    let st_spine = st(40.0, W::Heavy, on_accent).spaced(4.0);
    let len = c.measure(&spine_text, st_spine);
    c.text_down(pos2(spine.center().x + len.y / 2.0, (size.y - len.x).max(40.0) / 2.0), &spine_text, st_spine.clip(size.y - 80.0));

    // Back flap: side B is the top artists.
    let bx = flap.left() + 50.0;
    let bw = flap.width() - 100.0;
    let b = c.text(pos2(bx, 70.0), Align2::LEFT_TOP, tr!("recap-card-side-b"), st(64.0, W::Heavy, pal.ink));
    let mut y = b.bottom() + 40.0;
    for (i, a) in s.top_artists.iter().take(5).enumerate() {
        c.text(pos2(bx, y), Align2::LEFT_TOP, &format!("B{}", i + 1), st(28.0, W::Heavy, pal.accent));
        c.text(pos2(bx + 56.0, y), Align2::LEFT_TOP, &a.name, st(30.0, W::Semibold, pal.ink).clip(bw - 56.0));
        c.text(pos2(bx + 56.0, y + 40.0), Align2::LEFT_TOP, &hm(a.tally.heard_ms), st(24.0, W::Medium, pal.dim));
        y += 104.0;
    }
    // Two tape reels at the foot.
    for cx in [bx + 70.0, bx + bw - 70.0] {
        let cy = size.y - 140.0;
        c.ring(pos2(cx, cy), 58.0, 6.0, pal.line);
        c.circle(pos2(cx, cy), 22.0, pal.panel);
        for k in 0..6 {
            let a = k as f32 / 6.0 * std::f32::consts::TAU;
            c.spoke(pos2(cx, cy), a, 24.0, 40.0, 6.0, pal.faint);
        }
    }
}

fn luma(c: Color32) -> f32 {
    0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
}

/// "Caribou, Jamie xx and Four Tet carried my year, mostly around 11 PM."
fn carried(s: &Stats) -> String {
    let names: Vec<&str> = s.top_artists.iter().take(3).map(|a| a.name.as_str()).collect();
    let period = period_word(s.period);
    let when = s.peak_window().map(|h| hour((h + 1) % 24)).unwrap_or_default();
    match names.as_slice() {
        [] => tr!("recap-card-carried-none", period = period, year = year(s)),
        [a] => tr!("recap-card-carried-1", a = *a, period = period, year = year(s), hour = when),
        [a, b] => tr!("recap-card-carried-2", a = *a, b = *b, period = period, year = year(s), hour = when),
        [a, b, c, ..] => tr!("recap-card-carried-3", a = *a, b = *b, c = *c, period = period, year = year(s), hour = when),
    }
}

fn poster(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 90.0;
    let art = Rect::from_min_size(pos2(pad, pad), vec2(size.x - pad * 2.0, 760.0));
    c.shadow(art.translate(vec2(0.0, 24.0)), 28.0, 90.0, Color32::from_black_alpha(110));
    c.fill(art, 28.0, pal.panel);
    // The four top covers in a row under the big one's edge would crowd it: one, wide.
    let sq = Rect::from_center_size(art.center(), Vec2::splat(art.height()));
    c.cover(sq, 24.0, lead_art(s), &lead_name(s));
    let side_l = Rect::from_min_max(art.left_top(), pos2(sq.left() - 24.0, art.bottom()));
    let side_r = Rect::from_min_max(pos2(sq.right() + 24.0, art.top()), art.right_bottom());
    let extra = covers(s, 3);
    for (r, cover) in [side_l, side_r].into_iter().zip(extra.iter().skip(1)) {
        if r.width() > 40.0 {
            let tile = Rect::from_center_size(r.center(), Vec2::splat(r.width().min(r.height())));
            c.cover(tile, 18.0, cover.0, cover.1);
        }
    }
    let k = kicker(c, pos2(pad, art.bottom() + 70.0), Align2::LEFT_TOP, &period_title(s), 30.0, pal.accent);
    let big = c.text(pos2(pad - 6.0, k.bottom() + 6.0), Align2::LEFT_TOP, &tr!("recap-card-hours", hours = hours(s.total.heard_ms)), st(210.0, W::Heavy, pal.ink).clip(size.x - pad * 2.0));
    let line = c.text(pos2(pad, big.bottom() + 16.0), Align2::LEFT_TOP, &carried(s), st(48.0, W::Medium, pal.ink).wrap(size.x - pad * 2.0, 3).leading(1.18));
    let mut y = line.bottom() + 46.0;
    for a in s.top_artists.iter().take(3) {
        c.line(pos2(pad, y), pos2(size.x - pad, y), 2.0, pal.line);
        y += 22.0;
        let hw = c.text(pos2(size.x - pad, y), Align2::RIGHT_TOP, &hm(a.tally.heard_ms), st(36.0, W::Semibold, pal.dim)).width();
        c.text(pos2(pad, y), Align2::LEFT_TOP, &a.name, st(36.0, W::Bold, pal.ink).clip(size.x - pad * 2.0 - hw - 30.0));
        y += 64.0;
    }
    c.wordmark(pos2(size.x - pad, size.y - 64.0), Align2::RIGHT_BOTTOM, 28.0, pal);
    c.text(pos2(pad, size.y - 64.0), Align2::LEFT_BOTTOM, &date_range(s.first_day, s.last_day), st(28.0, W::Medium, pal.dim));
}

fn mosaic(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let tiles = covers(s, 4);
    let half = size.x / 2.0;
    for i in 0..4 {
        let r = Rect::from_min_size(pos2((i % 2) as f32 * half, (i / 2) as f32 * half), Vec2::splat(half));
        match tiles.get(i) {
            Some((url, seed)) => c.cover(r, 0.0, *url, seed),
            None => c.cover(r, 0.0, None, &format!("{}{i}", lead_name(s))),
        }
    }
    // Frosted glass over the lower half.
    let glass = Rect::from_min_max(pos2(70.0, size.y - 640.0), pos2(size.x - 70.0, size.y - 70.0));
    c.vgradient(Rect::from_min_max(pos2(0.0, size.y * 0.45), size.to_pos2()), Color32::TRANSPARENT, pal.bg2.gamma_multiply(0.9));
    c.shadow(glass.translate(vec2(0.0, 20.0)), 40.0, 80.0, Color32::from_black_alpha(120));
    c.fill(glass, 40.0, pal.bg.gamma_multiply(0.78));
    c.outline(glass, 40.0, 2.0, Color32::from_white_alpha(40));
    let pad = 70.0;
    let left = glass.left() + pad;
    let k = kicker(c, pos2(left, glass.top() + pad), Align2::LEFT_TOP, &period_title(s), 28.0, pal.accent);
    let big = c.text(pos2(left - 4.0, k.bottom() + 10.0), Align2::LEFT_TOP, &tr!("recap-card-hours-short", hours = hours(s.total.heard_ms)), st(190.0, W::Heavy, pal.ink));
    c.text(pos2(left, big.bottom() + 4.0), Align2::LEFT_TOP, tr!("recap-card-heard"), st(40.0, W::Medium, pal.dim));
    let cx = glass.center().x + 40.0;
    let cw = glass.right() - pad - cx;
    let mut y = glass.top() + pad + 6.0;
    kicker(c, pos2(cx, y), Align2::LEFT_TOP, tr!("recap-top-artists"), 26.0, pal.dim);
    y += 64.0;
    for (i, a) in s.top_artists.iter().take(3).enumerate() {
        c.text(pos2(cx, y), Align2::LEFT_TOP, &format!("{}", i + 1), st(40.0, W::Heavy, pal.accent));
        c.text(pos2(cx + 52.0, y), Align2::LEFT_TOP, &a.name, st(40.0, W::Bold, pal.ink).clip(cw - 52.0));
        c.text(pos2(cx + 52.0, y + 50.0), Align2::LEFT_TOP, &hm(a.tally.heard_ms), st(28.0, W::Medium, pal.dim));
        y += 110.0;
    }
    c.wordmark(pos2(glass.right() - pad, glass.bottom() - 50.0), Align2::RIGHT_BOTTOM, 26.0, pal);
}

fn fingerprint(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 90.0;
    let k = kicker(c, pos2(pad, pad), Align2::LEFT_TOP, &period_title(s), 28.0, pal.accent);
    c.text(pos2(pad, k.bottom() + 14.0), Align2::LEFT_TOP, &tr!("recap-card-hour-by-hour", period = period_word(s.period), year = year(s)), st(60.0, W::Heavy, pal.ink).clip(size.x - pad * 2.0));

    // Sized so the hour labels clear the title above and the habits below.
    let center = pos2(size.x / 2.0, 730.0);
    let (inner, outer) = (165.0, 400.0);
    let max = s.hours.iter().copied().max().unwrap_or(0).max(1);
    let peak = s.peak_hour();
    c.glow(center, outer * 1.1, pal.accent.gamma_multiply(0.10));
    for r in [inner, (inner + outer) / 2.0, outer] {
        c.ring(center, r, 2.0, pal.line);
    }
    for h in 0..24 {
        let a = h as f32 / 24.0 * std::f32::consts::TAU;
        let t = s.hours[h] as f32 / max as f32;
        let len = inner + 14.0 + (outer - inner - 14.0) * t.sqrt();
        let color = if Some(h) == peak { pal.accent } else { pal.ink.gamma_multiply(0.25 + 0.5 * t) };
        if s.hours[h] > 0 {
            c.spoke(center, a, inner + 10.0, len, 30.0, color);
        } else {
            c.circle(center + vec2(a.sin(), -a.cos()) * (inner + 18.0), 5.0, pal.faint);
        }
    }
    for (h, align) in [(0, Align2::CENTER_BOTTOM), (6, Align2::LEFT_CENTER), (12, Align2::CENTER_TOP), (18, Align2::RIGHT_CENTER)] {
        let a = h as f32 / 24.0 * std::f32::consts::TAU;
        let p = center + vec2(a.sin(), -a.cos()) * (outer + 30.0);
        c.text(p, align, &hour(h), st(28.0, W::Semibold, pal.dim));
    }
    c.text(center - vec2(0.0, 18.0), Align2::CENTER_BOTTOM, tr!("recap-card-busiest-at"), st(30.0, W::Medium, pal.dim));
    let peak_text = peak.map(hour).unwrap_or_else(|| "–".into());
    c.text(center - vec2(0.0, 10.0), Align2::CENTER_TOP, &peak_text, st(96.0, W::Heavy, pal.ink));

    // The habits underneath.
    let card = Rect::from_min_max(pos2(pad, 1236.0), pos2(size.x - pad, size.y - 130.0));
    c.fill(card, 30.0, pal.panel);
    c.outline(card, 30.0, 2.0, pal.line);
    let col = card.width() / 3.0;
    let (top_source, top_share) = s.sources.iter().find(|x| x.0 != Source::Other).map_or((Source::Playlist, 0.0), |x| (x.0, s.source_share(x.0)));
    let cells = [
        (s.loyalty().to_string(), tr!("recap-card-loyalist").to_owned()),
        (pct(s.finish_rate()), tr!("recap-card-heard-to-end").to_owned()),
        (pct(top_share), tr!("recap-card-started-from", source = source_name(top_source))),
    ];
    for (i, (value, label)) in cells.iter().enumerate() {
        let x = card.left() + col * i as f32 + 44.0;
        let v = c.text(pos2(x, card.top() + 36.0), Align2::LEFT_TOP, value, st(76.0, W::Heavy, if i == 0 { pal.accent } else { pal.ink }));
        c.text(pos2(x, v.bottom() + 4.0), Align2::LEFT_TOP, label, st(28.0, W::Medium, pal.dim).wrap(col - 70.0, 2));
        if i > 0 {
            let lx = card.left() + col * i as f32;
            c.line(pos2(lx, card.top() + 36.0), pos2(lx, card.bottom() - 36.0), 2.0, pal.line);
        }
    }
    let foot = format!("{}  ·  {}", hm(s.total.heard_ms), date_range(s.first_day, s.last_day));
    c.text(pos2(pad, size.y - 60.0), Align2::LEFT_BOTTOM, &foot, st(28.0, W::Medium, pal.dim));
    c.wordmark(pos2(size.x - pad, size.y - 60.0), Align2::RIGHT_BOTTOM, 28.0, pal);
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
    c.ground(size, pal);
    let pad = 80.0;
    let seg = (size.x - pad * 2.0 - 12.0 * (SLIDES - 1) as f32) / SLIDES as f32;
    for i in 0..SLIDES {
        let r = Rect::from_min_size(pos2(pad + i as f32 * (seg + 12.0), 70.0), vec2(seg, 8.0));
        c.fill(r, 4.0, if i <= index { pal.ink } else { pal.ink.gamma_multiply(0.22) });
    }
    match index {
        0 => slide_time(c, size, s, pal),
        1 => slide_artist(c, size, s, pal),
        2 => slide_rhythm(c, size, s, pal),
        _ => slide_top(c, size, s, pal),
    }
    c.text(pos2(pad, size.y - 80.0), Align2::LEFT_BOTTOM, "Aeri", st(34.0, W::Heavy, pal.ink));
    c.text(pos2(size.x - pad, size.y - 80.0), Align2::RIGHT_BOTTOM, SITE, st(30.0, W::Medium, pal.dim));
}

fn slide_time(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 80.0;
    let width = size.x - pad * 2.0;
    let k = c.text(pos2(pad, 190.0), Align2::LEFT_TOP, &tr!("recap-story-time-kicker", period = period_word(s.period), year = year(s)), st(46.0, W::Semibold, pal.dim).wrap(width, 2));
    let big = c.text(pos2(pad - 10.0, k.bottom() + 10.0), Align2::LEFT_TOP, &hours(s.total.heard_ms).to_string(), st(330.0, W::Heavy, pal.ink));
    let m = (s.total.heard_ms / 60_000 % 60) as u32;
    let rest = c.text(pos2(pad, big.bottom() - 10.0), Align2::LEFT_TOP, &tr!("recap-story-hours-and-minutes", h = hours(s.total.heard_ms), m = m), st(56.0, W::Bold, pal.accent));
    let line = tr!("recap-story-time-line", daily = hm(s.daily_average_ms()), active = s.active_days, days = s.days());
    let p = c.text(pos2(pad, rest.bottom() + 50.0), Align2::LEFT_TOP, &line, st(44.0, W::Medium, pal.ink).wrap(width, 4).leading(1.25));

    // A dot for each day, by week: the latest 53 weeks at most.
    let top = p.bottom() + 70.0;
    let days: Vec<(i64, u64)> = (s.first_day..=s.last_day).map(|d| (d, s.daily[(d - s.first_day) as usize])).collect();
    let shown = &days[days.len().saturating_sub(7 * 53)..];
    calendar(c, Rect::from_min_size(pos2(pad, top), vec2(width, size.y - top - 400.0)), shown, pal);

    let run = if s.longest.days > 0 {
        let end = s.longest.start + i64::from(s.longest.days) - 1;
        tr!("recap-story-longest-run", days = s.longest.days, range = date_range(s.longest.start, end))
    } else {
        tr!("recap-story-no-run").to_owned()
    };
    c.text(pos2(pad, size.y - 230.0), Align2::LEFT_BOTTOM, &run, st(40.0, W::Semibold, pal.ink).wrap(width, 2));
}

/// Days as dots in weeks, Monday on top; heard time as their brightness.
fn calendar(c: &mut Canvas, r: Rect, days: &[(i64, u64)], pal: &Palette) {
    let Some(&(first, _)) = days.first() else { return };
    let weeks = ((recap::weekday(first) + days.len()).div_ceil(7)).max(1);
    let cell = (r.width() / weeks as f32).min(r.height() / 7.0).min(110.0);
    let dot = cell * 0.72;
    let max = days.iter().map(|d| d.1).max().unwrap_or(0).max(1);
    let x0 = r.left() + (r.width() - cell * weeks as f32) / 2.0;
    for (i, &(_, ms)) in days.iter().enumerate() {
        let slot = recap::weekday(first) + i;
        let (col, row) = (slot / 7, slot % 7);
        let center = pos2(x0 + (col as f32 + 0.5) * cell, r.top() + (row as f32 + 0.5) * cell);
        let color = if ms == 0 { pal.ink.gamma_multiply(0.10) } else { mix(pal.accent.gamma_multiply(0.35), pal.accent, (ms as f32 / max as f32).sqrt()) };
        c.fill(Rect::from_center_size(center, Vec2::splat(dot)), dot * 0.3, color);
    }
}

fn slide_artist(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 80.0;
    let width = size.x - pad * 2.0;
    kicker(c, pos2(pad, 180.0), Align2::LEFT_TOP, tr!("recap-story-number-one"), 34.0, pal.accent);
    let Some(a) = s.top_artists.first() else {
        c.text(pos2(pad, 260.0), Align2::LEFT_TOP, tr!("recap-story-no-artist"), st(60.0, W::Bold, pal.ink).wrap(width, 4));
        return;
    };
    let art = Rect::from_min_size(pos2(pad, 260.0), Vec2::splat(width));
    sleeve(c, art, 36.0, a.art.as_deref(), &a.name);
    let name_style = c.fit(&a.name, st(104.0, W::Heavy, pal.ink), width, 56.0);
    let name = c.text(pos2(pad, art.bottom() + 50.0), Align2::LEFT_TOP, &a.name, name_style);
    let line = tr!("recap-story-artist-share", share = pct(s.top_artist_share()), period = period_word(s.period), year = year(s));
    let p = c.text(pos2(pad, name.bottom() + 20.0), Align2::LEFT_TOP, &line, st(42.0, W::Medium, pal.dim).wrap(width, 3).leading(1.2));
    let y = p.bottom() + 50.0;
    let col = width / 3.0;
    let top_song = a.top_song.as_ref().map(|t| t.0.clone()).unwrap_or_default();
    let top_label = a.top_song.as_ref().map(|t| tr!("recap-story-top-song-plays", plays = t.1)).unwrap_or_default();
    let cells: [(&str, String, String); 3] = [
        (tr!("recap-story-heard"), hm(a.tally.heard_ms), String::new()),
        (tr!("recap-story-top-song"), top_song, top_label),
        (tr!("recap-story-to-the-end"), pct(a.tally.finish_rate()), String::new()),
    ];
    for (i, (label, value, sub)) in cells.iter().enumerate() {
        let x = pad + col * i as f32;
        let l = c.text(pos2(x, y), Align2::LEFT_TOP, &label.to_uppercase(), st(24.0, W::Bold, pal.faint).spaced(3.0).clip(col - 24.0));
        let v = c.text(pos2(x, l.bottom() + 12.0), Align2::LEFT_TOP, value, st(46.0, W::Heavy, pal.ink).wrap(col - 24.0, 2).leading(1.05));
        c.text(pos2(x, v.bottom() + 6.0), Align2::LEFT_TOP, sub, st(28.0, W::Medium, pal.dim).clip(col - 24.0));
    }
}

fn slide_rhythm(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 80.0;
    let width = size.x - pad * 2.0;
    kicker(c, pos2(pad, 180.0), Align2::LEFT_TOP, tr!("recap-slide-rhythm"), 34.0, pal.accent);
    let head = match s.peak_hour() {
        Some(h) => tr!("recap-story-stride", hour = hour(h)),
        None => tr!("recap-story-no-rhythm").to_owned(),
    };
    let h = c.text(pos2(pad, 240.0), Align2::LEFT_TOP, &head, st(92.0, W::Heavy, pal.ink).wrap(width, 3).leading(1.04));

    // The day's 24 hours as bars.
    let chart = Rect::from_min_size(pos2(pad, h.bottom() + 80.0), vec2(width, 400.0));
    let max = s.hours.iter().copied().max().unwrap_or(0).max(1);
    let step = chart.width() / 24.0;
    let peak = s.peak_hour();
    for (i, &ms) in s.hours.iter().enumerate() {
        let t = ms as f32 / max as f32;
        let bh = (chart.height() * t).max(8.0);
        let x = chart.left() + step * i as f32 + step * 0.15;
        let color = if Some(i) == peak { pal.accent } else { pal.ink.gamma_multiply(0.18 + 0.4 * t) };
        c.fill(Rect::from_min_max(pos2(x, chart.bottom() - bh), pos2(x + step * 0.7, chart.bottom())), step * 0.2, color);
    }
    for hr in [0, 6, 12, 18] {
        c.text(pos2(chart.left() + step * hr as f32, chart.bottom() + 16.0), Align2::LEFT_TOP, &hour(hr), st(26.0, W::Semibold, pal.dim));
    }

    let y = chart.bottom() + 110.0;
    let col = width / 2.0;
    for (i, (share, label)) in [(s.late_share(), tr!("recap-story-late")), (s.day_share(), tr!("recap-story-daytime"))].into_iter().enumerate() {
        let x = pad + col * i as f32;
        let v = c.text(pos2(x, y), Align2::LEFT_TOP, &pct(share), st(84.0, W::Heavy, pal.ink));
        c.text(pos2(x, v.bottom() + 4.0), Align2::LEFT_TOP, label, st(32.0, W::Medium, pal.dim).wrap(col - 30.0, 2));
    }

    // How songs end.
    let y = y + 260.0;
    kicker(c, pos2(pad, y), Align2::LEFT_TOP, tr!("recap-story-how-songs-end"), 28.0, pal.dim);
    let bar = Rect::from_min_size(pos2(pad, y + 60.0), vec2(width, 34.0));
    let parts = [(s.finish_rate(), pal.accent, tr!("recap-story-finished")), (s.moved_on_rate(), pal.ink.gamma_multiply(0.55), tr!("recap-story-moved-on")), (s.skip_rate(), pal.ink.gamma_multiply(0.22), tr!("recap-story-skipped"))];
    c.fill(bar, 17.0, pal.ink.gamma_multiply(0.08));
    let mut x = bar.left();
    for (share, color, _) in parts {
        let w = bar.width() * share;
        if w > 0.5 {
            c.fill(Rect::from_min_max(pos2(x, bar.top()), pos2(x + w, bar.bottom())), 0.0, color);
        }
        x += w;
    }
    let mut ly = bar.bottom() + 34.0;
    for (share, color, label) in parts {
        c.circle(pos2(pad + 14.0, ly + 20.0), 12.0, color);
        c.text(pos2(pad + 44.0, ly), Align2::LEFT_TOP, &format!("{}  {}", pct(share), label), st(34.0, W::Medium, pal.ink).clip(width - 44.0));
        ly += 56.0;
    }
}

fn slide_top(c: &mut Canvas, size: Vec2, s: &Stats, pal: &Palette) {
    let pad = 80.0;
    let width = size.x - pad * 2.0;
    let head = c.text(pos2(pad, 180.0), Align2::LEFT_TOP, &tr!("recap-story-in-full", period = period_word(s.period), year = year(s)), st(84.0, W::Heavy, pal.ink).wrap(width, 2).leading(1.04));
    let mut y = head.bottom() + 60.0;
    kicker(c, pos2(pad, y), Align2::LEFT_TOP, tr!("recap-top-songs"), 28.0, pal.accent);
    y += 60.0;
    for (i, t) in s.top_songs.iter().take(5).enumerate() {
        let cover = Rect::from_min_size(pos2(pad + 64.0, y), Vec2::splat(120.0));
        c.text(pos2(pad, y + 60.0), Align2::LEFT_CENTER, &(i + 1).to_string(), st(48.0, W::Heavy, if i == 0 { pal.accent } else { pal.dim }));
        c.cover(cover, 14.0, t.song.art.as_deref(), &t.song.title);
        let tx = cover.right() + 30.0;
        let plays = tr!("recap-plays", n = t.tally.counted);
        let pw = c.text(pos2(size.x - pad, y + 60.0), Align2::RIGHT_CENTER, &plays, st(30.0, W::Semibold, pal.dim)).width();
        let room = size.x - pad - pw - 24.0 - tx;
        c.text(pos2(tx, y + 18.0), Align2::LEFT_TOP, &t.song.title, st(40.0, W::Bold, pal.ink).clip(room));
        c.text(pos2(tx, y + 70.0), Align2::LEFT_TOP, &t.song.artist_names(), st(30.0, W::Medium, pal.dim).clip(room));
        y += 148.0;
    }
    y += 30.0;
    kicker(c, pos2(pad, y), Align2::LEFT_TOP, tr!("recap-top-artists"), 28.0, pal.accent);
    y += 60.0;
    for (i, a) in s.top_artists.iter().take(3).enumerate() {
        let hw = c.text(pos2(size.x - pad, y), Align2::RIGHT_TOP, &hm(a.tally.heard_ms), st(34.0, W::Semibold, pal.dim)).width();
        c.text(pos2(pad, y), Align2::LEFT_TOP, &format!("{}   {}", i + 1, a.name), st(40.0, W::Bold, pal.ink).clip(width - hw - 30.0));
        y += 70.0;
    }
    let total = tr!("recap-story-total", time = hm(s.total.heard_ms), songs = crate::i18n::grouped(u64::from(s.songs)), plays = crate::i18n::grouped(u64::from(s.total.counted)));
    c.text(pos2(pad, size.y - 180.0), Align2::LEFT_BOTTOM, &total, st(36.0, W::Medium, pal.ink).wrap(width, 3).leading(1.25));
}

// ------------------------------------------------------------------ saving

/// What's needed to draw a picture off the window: the app's fonts and the covers' bytes.
pub struct Export {
    pub fonts: egui::FontDefinitions,
    pub covers: Vec<(String, Arc<[u8]>)>,
    /// The cover look's blurred picture, RGBA, its side long.
    pub ambient: Option<(Vec<u8>, usize)>,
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
    let mut textures = std::collections::HashMap::new();
    let mut sizes = std::collections::HashMap::new();
    for (i, (url, bytes)) in e.covers.iter().enumerate() {
        let Ok(img) = image::load_from_memory(bytes) else { continue };
        let img = img.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let id = TextureId::User(i as u64 + 1);
        textures.insert(id, egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()));
        sizes.insert(url.clone(), (id, vec2(size[0] as f32, size[1] as f32)));
    }
    let ambient = e.ambient.as_ref().map(|(rgba, side)| {
        let id = TextureId::User(u64::MAX);
        textures.insert(id, egui::ColorImage::from_rgba_unmultiplied([*side, *side], rgba));
        id
    });
    let shapes = {
        let fonts = &mut fonts;
        let layout: Layout = Box::new(move |job| fonts.with_pixels_per_point(1.0).layout_job(job));
        let covers: Covers = Box::new(|url| sizes.get(url).copied());
        let mut c = Canvas::new(Pos2::ZERO, 1.0, layout, covers, ambient);
        match e.what {
            Picture::Card(f) => card(&mut c, f, &e.stats, &e.pal),
            Picture::Slide(i) => slide(&mut c, i, &e.stats, &e.pal),
        }
        c.shapes
    };
    // Laid out first: the glyphs are in the atlas now.
    textures.insert(TextureId::default(), fonts.image());
    crate::raster::render(w, h, e.pal.bg2, shapes, &textures, Some(fonts.texture_atlas()))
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
            ambient: Some((vec![90; 4 * 4 * 4], 4)),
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
        assert_eq!(clock(24 * 60_000 + 43_000), "24:43");
        assert_eq!(clock(3_725_000), "1:02:05");
        assert_eq!(hour(0), "12 AM");
        assert_eq!(hour(23), "11 PM");
        assert_eq!(hour(12), "12 PM");
        let d = |y, m, d| recap::days_from_civil(y, m, d);
        assert_eq!(date_range(d(2026, 9, 1), d(2026, 11, 30)), "Sep 1 – Nov 30, 2026");
        assert_eq!(date_range(d(2025, 12, 20), d(2026, 1, 2)), "Dec 20, 2025 – Jan 2, 2026");
        assert_eq!(pct(0.644), "64%");
        assert_eq!(squeeze(&[1, 2, 3, 4, 5], 2), vec![6, 9]);
    }

    #[test]
    fn file_names_say_what_and_when() {
        let s = stats(10);
        assert_eq!(file_name(&s, Picture::Card(Format::Discord)), "aeri-30-days-discord.png");
        assert_eq!(file_name(&s, Picture::Slide(0)), "aeri-30-days-story-1.png");
    }
}
