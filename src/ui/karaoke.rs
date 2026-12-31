//! Synced lyrics, ported from Better Lyrics' renderer (`@braccato/core` 1.16: engine.js,
//! inject.js, instrumental.js, lyrics.css, variables.css) to egui.
//!
//! What is the same as the extension, by construction:
//! - Timing: the clock is shown 150 ms ahead for word-synced lyrics and 115 ms for
//!   line-synced ones, and the view scrolls 0.5 s ahead of that.
//! - Words: every provider part is split on whitespace with its time pro-rated by
//!   characters; words between spaces form groups that never wrap unless longer than 20
//!   characters.
//! - Karaoke: each word has a lit copy over the dim one, revealed by a linear gradient
//!   (soft edge one tenth of the word wide) that runs from -0.2..-0.1 to 1.4..1.5 over 1.6×
//!   the word's duration, 10 % ahead of it. With letters split (the default "letter
//!   wave"), the gradient advances letter by letter in index space, each letter floats up
//!   as it is lit, and the word group gives a small sideways pop.
//! - Glow: `drop-shadow(0 0 0.8rem glow-color)` on the lit copy, decaying to nothing over
//!   max(1.2×, 1.2 s) with `ease`: a Gaussian blur of the lit glyph pixels only (never a box).
//! - Lines: scale 0.95 → 1 over 166 ms when they start, back when they end; lit words
//!   fade back to dim over 0.5 s once the next line starts.
//! - Scrolling: the view jumps to the new position and every line eases from where it was,
//!   lines further down taking a little longer (cubic-bezier(0.86, 0, 0.2, 1), 750 ms +).

use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::Vertex;
use egui::epaint::text::FontsView;
use egui::layers::ShapeIdx;
use egui::{Color32, ColorImage, FontId, Galley, Mesh, Pos2, Rect, Shape, TextureHandle, TextureId, TextureOptions, Vec2, pos2, vec2};

use crate::lyrics::{Line, Lyrics, Part, Sync, UnisonCredit};
use crate::preset::{AgentAlign, Fill, Instrumental, LetterWave, LyricStyle, Timing, Weight, WordBounce};
use crate::theme;

use super::edge_fade::EdgeFade;

// ------------------------------------------------------------------ easing

/// A CSS `cubic-bezier()` timing function.
#[derive(Clone, Copy, Debug)]
pub struct Bezier(pub f32, pub f32, pub f32, pub f32);

impl Bezier {
    pub fn at(self, x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let Bezier(x1, y1, x2, y2) = self;
        let curve = |t: f32, a: f32, b: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        let slope = |t: f32, a: f32, b: f32| {
            let u = 1.0 - t;
            3.0 * u * u * a + 6.0 * u * t * (b - a) + 3.0 * t * t * (1.0 - b)
        };
        let mut t = x;
        for _ in 0..8 {
            let e = curve(t, x1, x2) - x;
            if e.abs() < 1e-6 {
                return curve(t, y1, y2);
            }
            let d = slope(t, x1, x2);
            if d.abs() < 1e-6 {
                break;
            }
            t = (t - e / d).clamp(0.0, 1.0);
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        t = x;
        for _ in 0..40 {
            let v = curve(t, x1, x2);
            if (v - x).abs() < 1e-6 {
                break;
            }
            if v < x {
                lo = t;
            } else {
                hi = t;
            }
            t = (lo + hi) * 0.5;
        }
        curve(t, y1, y2)
    }
}

pub const EASE: Bezier = Bezier(0.25, 0.1, 0.25, 1.0);
pub const EASE_IN: Bezier = Bezier(0.42, 0.0, 1.0, 1.0);
pub const EASE_OUT: Bezier = Bezier(0.0, 0.0, 0.58, 1.0);
pub const EASE_IN_OUT: Bezier = Bezier(0.42, 0.0, 0.58, 1.0);
/// `blyrics-decoration-in`.
const DECO_EASE: Bezier = Bezier(0.25, 1.0, 0.5, 1.0);
/// `--blyrics-lyric-scroll-timing-function` when a theme doesn't set its own.
const SCROLL_EASE: Bezier = Bezier(0.86, 0.0, 0.2, 1.0);

// ------------------------------------------------------------------ theme values

/// `--blyrics-richsync-timing-offset` / `--blyrics-timing-offset`.
pub const RICHSYNC_OFFSET: f64 = 0.150;
pub const LINE_OFFSET: f64 = 0.115;
/// `blyrics-lyric-ending-threshold-s`.
const ENDING_THRESHOLD: f64 = 0.5;
const TIME_JUMP: f64 = 0.5;
/// `blyrics-swipe-lead-ratio`, `blyrics-swipe-duration-ratio` and the swipe ramp.
const SWIPE_LEAD: f64 = 0.1;
const SWIPE_DURATION: f64 = 1.6;
const SWIPE_START: (f32, f32) = (-0.2, 1.4);
const SWIPE_END: (f32, f32) = (-0.1, 1.5);
const GLOW_RATIO: f64 = 1.2;
const GLOW_MIN: f64 = 1.2;
const FADE_OUT: f64 = 0.5;
const LETTER_WAVE_CREST: f32 = 0.4;
/// `blyrics-long-word-threshold` (ms → s): held words swell their letters.
const LONG_WORD: f64 = 1.5;
/// `blyrics-line-synced-animation-delay`.
#[cfg(test)]
const LINE_SYNC_DELAY: f64 = 0.05;
/// Word groups longer than twice `blyrics-long-word-wrap-threshold` may break.
const LONG_GROUP_CHARS: usize = 20;
const USER_SCROLL_RESUME: f64 = 25.0;
const DECO_ENTRY: f64 = 0.35;
/// Romanization's and translation's usual size, in `deco_rem`s.
const ROMAN_REM: f32 = 1.6;
const TRANS_REM: f32 = 2.0;

/// A blurred line is one picture, a blur of how much of each pixel is covered, tinted like
/// the line. That holds no colours: what a theme gives a colour of its own (a pill's fill
/// or outline, the romanization's text, the translation's) is blurred apart from the rest,
/// as a picture of its own in that colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Layer {
    Line,
    PillFill,
    PillLine,
    Roman,
    Trans,
}

impl Layer {
    const ALL: [Layer; 5] = [Layer::Line, Layer::PillFill, Layer::PillLine, Layer::Roman, Layer::Trans];
}

/// Resolved look for one frame: the theme's values, at this window's size.
#[derive(Clone)]
struct Cfg {
    font: String,
    /// The listener's lyrics font for the lines (empty: none), read with the fonts'
    /// generation, which a new choice bumps.
    lyric_font: String,
    weight: Weight,
    size: f32,
    /// The listener's translation size, against the theme's.
    deco_scale: f32,
    /// Romanization's and translation's own look: colour, alpha and size against the usual.
    roman: (Color32, f32, f32),
    trans: (Color32, f32, f32),
    /// Which of them sit in a pill, and its fill and outline: (colour, alpha) each.
    roman_pill: bool,
    trans_pill: bool,
    pill_fill: (Color32, f32),
    pill_line: (Color32, f32),
    /// Whether the theme gives the romanization and the translation a colour of their own;
    /// if not, they're the line's wherever the line is tinted whole.
    deco_own: [bool; 2],
    /// One CSS rem in points.
    rem: f32,
    active: Color32,
    /// A fixed ink for a compact view, over the theme's sung (and unsung) colours.
    ink: Option<Color32>,
    /// Alpha of unsung words, before their line's opacity.
    dim_alpha: f32,
    glow: Color32,
    glow_rem: f32,
    scale: f32,
    active_scale: f32,
    scale_secs: f64,
    hover_scale: Option<f32>,
    hover_reveal: bool,
    padding: f32,
    line_height: f32,
    /// `letter-spacing` in points.
    spacing: f32,
    target_ratio: f32,
    agent_align: AgentAlign,
    centered: bool,
    fill: Fill,
    /// Only the row being sung can light, filling word by word (the pill).
    active_row: bool,
    wave: LetterWave,
    wobble: bool,
    wobble_secs: f64,
    bounce: Option<WordBounce>,
    rise_px: f32,
    rise_secs: f64,
    reveal_dim: Option<f32>,
    line_fade: f64,
    sung_fade: Option<[f32; 2]>,
    /// By distance from the active line: (opacity, blur).
    past: Vec<[f32; 2]>,
    upcoming: Vec<[f32; 2]>,
    past_lines: Vec<[f32; 2]>,
    upcoming_lines: Vec<[f32; 2]>,
    past_dim: Option<f32>,
    past_color: Option<Color32>,
    opacity_t: Timing,
    blur_t: Timing,
    scroll_opacity: f32,
    agent_colors: Vec<Color32>,
    dim_from_agent: bool,
    band: Vec<Color32>,
    band_width: f32,
    stroke: Option<(f32, Color32)>,
    bg_em: f32,
    instrumental: Instrumental,
    aura: Option<[f32; 2]>,
    marker: Option<[f32; 4]>,
    line_exit: Option<[f32; 2]>,
    scroll_secs: f64,
    scroll_ease: Bezier,
    scroll_offset: f64,
    early_scroll: f64,
    /// `.blyrics-container` inline padding (start, end).
    pad: (f32, f32),
    /// `--blyrics-glow-color` alpha on the container and on held words.
    glow_alpha: f32,
    long_glow_alpha: f32,
    line_ease: Option<Bezier>,
    past_op_t: Option<Timing>,
    past_blur_t: Option<Timing>,
    active_op_t: Option<Timing>,
    active_blur_t: Option<Timing>,
    pre_sharp: f64,
    active_op_lines: f32,
    scroll_scale: Option<f32>,
    hover_op: Option<f32>,
    hover_box: Option<[f32; 2]>,
    scale_ease: Bezier,
    scale_exit_ease: Bezier,
    line_enter: Option<[f32; 2]>,
    word_rest_scale: f32,
    word_gap: f32,
    word_shadow: Option<[f32; 2]>,
    sweep_lead: f64,
    sweep_ratio: f64,
    glow_ratio: f64,
    glow_min: f64,
    bg_alpha: f32,
    bg_weight: Weight,
    inst_rem: Option<f32>,
    breathe: Option<[f32; 3]>,
    inst_chip: Option<f32>,
    credits_alpha: [f32; 2],
    edge_fade: [f32; 2],
    balance: bool,
    exit_fade: (f64, f64),
    agent_glow: Vec<Color32>,
    aura_colors: Vec<Color32>,
    marker_colors: Vec<Color32>,
    active_glow: Option<[f32; 2]>,
    active_glow_colors: Vec<Color32>,
    hover_glow: Option<[f32; 2]>,
    rest_saturate: f32,
    scroll_curve: Option<[f32; 5]>,
    line_stagger: f64,
    sweep_soft: Option<f32>,
    sweep_end: (f32, f32),
    hover_dim: Option<f32>,
    hover_box_line: f32,
    hover_box_pop: Option<[f32; 2]>,
    marker_hover: f32,
    glow_ease: Bezier,
    glow_fade: f64,
    bg_gap: f32,
    bg_sung: Option<f32>,
    hover_unsung: Option<f32>,
    hover_glow_sung: bool,
    panel_reveal: bool,
    bg_lit: Option<f32>,
    exit_by_side: bool,
    blur_from: Option<f32>,
    marker_alt: Vec<Color32>,
    saturate_far: Option<f32>,
    shadow_blur: f32,
    shadow_unsung: bool,
    padding_top: f32,
    credits_center: bool,
    credits_weight: Weight,
    credits_margin: f32,
    inst_glow: f32,
    dot_em: Option<[f32; 2]>,
    ring_wave: bool,
    scroll_t: Option<Timing>,
    scroll_op_t: Option<Timing>,
    rise_ratio: f64,
    rest_em: f32,
}

/// `GLOW_INVISIBLE_ALPHA`: a glow colour this faint renders nothing and is skipped.
const GLOW_INVISIBLE: f32 = 0.5 / 255.0;

/// `[opacity, blur]` at `dist` lines away (1: the next one), the last entry going on.
fn ladder(table: &[[f32; 2]], dist: usize) -> (f32, f32) {
    table.get(dist.saturating_sub(1)).or(table.last()).map_or((1.0, 0.0), |e| (e[0], e[1]))
}

impl Cfg {
    /// The most a line is scaled up: while sung, or under a theme's hover scale.
    fn max_scale(&self) -> f32 {
        self.active_scale.max(self.hover_scale.unwrap_or(1.0)).max(1.0)
    }

    /// The mini card's neighbors: readable, but softly out of focus. The active line is
    /// untouched, and the theme's own (often heavier) blur is replaced here only.
    fn soften_neighbors(&mut self) {
        // [opacity, blur px] by distance from the line being sung: light enough that
        // words are still there to read.
        let ladder = vec![[0.86, 1.1], [0.6, 2.0], [0.38, 3.0], [0.22, 4.0]];
        self.past = ladder.clone();
        self.upcoming = ladder.clone();
        self.past_lines = ladder.clone();
        self.upcoming_lines = ladder;
        // The mini card's one-line window keeps the active line in the middle.
        self.target_ratio = 0.5;
    }

    /// `width`: the lyrics panel; `viewport`: the window (the theme's media queries).
    #[allow(clippy::too_many_arguments)]
    fn new(s: &LyricStyle, accent: Color32, width: f32, viewport: f32, viewport_h: f32, centered: bool, own: Own, fullscreen: bool) -> Self {
        let mut rem = s.rem;
        let steps = s.font_rem.iter().filter(|st| viewport >= st[0]).map(|st| st[1]).next_back();
        let vw_step = s.font_vw_steps.iter().find(|st| viewport < st[0]).map(|st| [st[1], st[2], st[3]]).or(s.font_vw);
        let full_vw = s.font_vw_full.filter(|_| fullscreen);
        let step = match full_vw.or(vw_step) {
            Some([lo, vw, hi]) => (viewport * vw / 100.0 / rem).clamp(lo, hi),
            None => steps.or(s.font_rem.first().map(|st| st[1])).unwrap_or(3.0),
        };
        let mut size = step * rem * if fullscreen && full_vw.is_none() { s.fullscreen_scale } else { 1.0 };
        // Kept to about a dozen CJK characters per row on narrow windows.
        let cap = (width / 12.0).max(22.0);
        if size > cap {
            rem *= cap / size;
            size = cap;
        }
        // A compact view pins its own size, keeping the theme's proportions in rem.
        if let Some(fixed) = own.size {
            let fixed = fixed.round().max(1.0);
            rem *= fixed / size.max(0.001);
            size = fixed;
        }
        // The listener's text size goes on top, everything in rem along with it
        // (romanization, translation, spacing), so the theme keeps its proportions.
        // Whole points: every new size fills the font atlas again (it never shrinks),
        // and resizing the window would otherwise make one per pixel of width.
        let rounded = (size * own.scale).round().max(1.0);
        rem *= rounded / size;
        size = rounded;
        let padding = match s.line_padding_vh {
            Some([lo, vh, hi]) => (viewport_h * vh / 100.0).clamp(lo, hi),
            None => rem * if fullscreen { s.fullscreen_padding_rem.unwrap_or(s.line_padding_rem) } else { s.line_padding_rem },
        };
        let colour = |c: &str| crate::preset::colour_or(c, accent);
        let ink = own.ink;
        Self {
            font: theme::effective_font(&s.font),
            lyric_font: theme::lyric_font_choice(),
            weight: own.weight.unwrap_or(s.weight),
            size,
            deco_scale: own.deco_scale,
            roman: (ink.unwrap_or_else(|| crate::preset::paint(&s.roman_color, accent)), s.roman_alpha.clamp(0.0, 1.0), s.roman_scale.max(0.1)),
            trans: (ink.unwrap_or_else(|| crate::preset::paint(&s.trans_color, accent)), s.trans_alpha.clamp(0.0, 1.0), s.trans_scale.max(0.1)),
            roman_pill: s.roman_pill,
            trans_pill: s.trans_pill,
            pill_fill: (ink.unwrap_or_else(|| crate::preset::paint(&s.pill_color, accent)), s.pill_alpha.clamp(0.0, 1.0)),
            pill_line: (ink.unwrap_or_else(|| crate::preset::paint(&s.pill_line_color, accent)), s.pill_line_alpha.clamp(0.0, 1.0)),
            deco_own: [ink.is_none() && !s.roman_color.is_empty(), ink.is_none() && !s.trans_color.is_empty()],
            rem,
            active: ink.unwrap_or_else(|| theme::with_alpha(crate::preset::paint(&s.sung_color, accent), s.active_alpha)),
            ink,
            dim_alpha: s.dim_alpha,
            glow: ink.unwrap_or_else(|| crate::preset::paint(&s.glow_color, accent)),
            glow_rem: s.glow_rem,
            scale: s.rest_scale,
            active_scale: s.active_scale.max(0.1),
            scale_secs: s.scale_secs.max(0.001) as f64,
            hover_scale: s.hover_scale,
            hover_reveal: s.hover_reveal,
            padding: own.padding.unwrap_or(padding),
            line_height: s.line_height,
            spacing: s.letter_spacing_em * size,
            target_ratio: own.anchor.unwrap_or(s.anchor).clamp(0.1, 0.7),
            agent_align: s.agent_align,
            centered,
            fill: s.fill,
            active_row: own.active_row,
            wave: s.letter_wave,
            wobble: s.wobble,
            wobble_secs: s.wobble_secs.max(0.001) as f64,
            bounce: s.word_bounce,
            rise_px: s.word_rise_px * rem / s.rem.max(0.1),
            rise_secs: s.word_rise_secs.max(0.01) as f64,
            reveal_dim: s.reveal_dim_alpha,
            line_fade: s.line_fade_secs.max(0.01) as f64,
            sung_fade: s.sung_fade,
            past: s.past.clone(),
            upcoming: s.upcoming.clone(),
            past_lines: if s.past_line_synced.is_empty() { s.past.clone() } else { s.past_line_synced.clone() },
            upcoming_lines: if s.upcoming_line_synced.is_empty() { s.upcoming.clone() } else { s.upcoming_line_synced.clone() },
            past_dim: s.past_dim_alpha,
            past_color: ink.or_else(|| colour(&s.past_color)),
            opacity_t: s.opacity_transition,
            blur_t: s.blur_transition,
            scroll_opacity: s.scroll_opacity,
            agent_colors: match ink {
                Some(c) => vec![c; s.agent_colors.len()],
                None => s.agent_colors.iter().map(|c| crate::preset::paint(c, accent)).collect(),
            },
            dim_from_agent: s.dim_from_agent,
            band: match ink {
                Some(c) => vec![c; s.sweep_band.len()],
                None => s.sweep_band.iter().map(|c| crate::preset::paint(c, accent)).collect(),
            },
            band_width: s.sweep_band_width,
            stroke: (s.stroke_em > 0.0).then(|| (s.stroke_em * size, ink.unwrap_or_else(|| crate::preset::paint(&s.stroke_color, accent)))),
            bg_em: s.background_em,
            instrumental: s.instrumental,
            aura: s.aura,
            marker: s.marker_px,
            line_exit: s.line_exit,
            scroll_secs: s.scroll_secs as f64,
            scroll_ease: Bezier(s.scroll_ease[0], s.scroll_ease[1], s.scroll_ease[2], s.scroll_ease[3]),
            scroll_offset: s.scroll_offset as f64,
            early_scroll: s.early_scroll as f64,
            pad: match (s.fullscreen_inline.filter(|_| fullscreen), s.padding_vw) {
                (Some([a, b]), _) => (a, b),
                (None, Some([lo, vw, hi])) => {
                    let p = (viewport * vw / 100.0).clamp(lo, hi);
                    (p, p)
                }
                _ => (s.padding_inline[0] * rem / 10.0, s.padding_inline[1] * rem / 10.0),
            },
            glow_alpha: s.glow_alpha,
            long_glow_alpha: s.long_glow_alpha,
            line_ease: s.line_ease.map(|e| Bezier(e[0], e[1], e[2], e[3])),
            past_op_t: s.past_opacity_transition,
            past_blur_t: s.past_blur_transition,
            active_op_t: s.active_opacity_transition,
            active_blur_t: s.active_blur_transition,
            pre_sharp: s.pre_sharp_secs as f64,
            active_op_lines: s.active_opacity_line_synced.unwrap_or(1.0),
            scroll_scale: s.scroll_scale,
            hover_op: s.hover_opacity,
            hover_box: s.hover_box,
            scale_ease: s.scale_ease.map_or(EASE, |e| Bezier(e[0], e[1], e[2], e[3])),
            scale_exit_ease: s.scale_exit_ease.or(s.scale_ease).map_or(EASE, |e| Bezier(e[0], e[1], e[2], e[3])),
            line_enter: s.line_enter,
            word_rest_scale: s.word_rest_scale,
            word_gap: s.word_gap_em * size,
            word_shadow: s.word_shadow,
            sweep_lead: s.sweep_lead as f64,
            sweep_ratio: s.sweep_ratio.max(0.01) as f64,
            glow_ratio: s.glow_ratio as f64,
            glow_min: s.glow_min_secs as f64,
            bg_alpha: s.background_alpha,
            bg_weight: own.weight.unwrap_or(s.background_weight),
            inst_rem: s.instrumental_rem,
            breathe: s.instrumental_breathe,
            inst_chip: s.instrumental_chip,
            credits_alpha: s.credits_alpha,
            edge_fade: s.edge_fade,
            balance: s.balance,
            exit_fade: s.exit_fade.map_or((FADE_OUT, 0.0), |[secs, delay]| (secs.max(0.01) as f64, delay as f64)),
            agent_glow: match ink {
                Some(c) => vec![c; s.agent_glow.len()],
                None => s.agent_glow.iter().map(|c| crate::preset::paint(c, accent)).collect(),
            },
            aura_colors: match ink {
                Some(c) => vec![c; s.aura_colors.len()],
                None => s.aura_colors.iter().map(|c| crate::preset::paint(c, accent)).collect(),
            },
            marker_colors: match ink {
                Some(c) => vec![c; s.marker_colors.len()],
                None => s.marker_colors.iter().map(|c| crate::preset::paint(c, accent)).collect(),
            },
            active_glow: s.active_glow,
            active_glow_colors: match ink {
                Some(c) => vec![c; s.active_glow_colors.len()],
                None => s.active_glow_colors.iter().map(|c| crate::preset::paint(c, accent)).collect(),
            },
            hover_glow: s.hover_glow,
            rest_saturate: s.rest_saturate,
            scroll_curve: s.scroll_curve,
            line_stagger: s.line_stagger as f64,
            sweep_soft: s.sweep_soft,
            sweep_end: s.sweep_end.map_or((SWIPE_START.1, SWIPE_END.1), |e| (e[0], e[1])),
            hover_dim: s.hover_dim_alpha,
            hover_box_line: s.hover_box_line,
            hover_box_pop: s.hover_box_pop,
            marker_hover: s.marker_hover,
            glow_ease: s.glow_ease.map_or(EASE, |e| Bezier(e[0], e[1], e[2], e[3])),
            glow_fade: s.glow_fade_secs as f64,
            bg_gap: s.background_gap_em,
            bg_sung: s.background_sung_alpha,
            hover_unsung: s.hover_unsung_alpha,
            hover_glow_sung: s.hover_glow_sung_only,
            panel_reveal: s.panel_reveal,
            bg_lit: s.background_lit_alpha,
            exit_by_side: s.line_exit_by_side,
            blur_from: s.active_blur_from,
            marker_alt: s.marker_colors_alt.iter().map(|c| crate::preset::paint(c, accent)).collect(),
            saturate_far: s.rest_saturate_far,
            shadow_blur: s.word_shadow_blur,
            shadow_unsung: s.word_shadow_unsung,
            padding_top: s.padding_top,
            credits_center: s.credits_center,
            credits_weight: s.credits_weight,
            credits_margin: s.credits_margin_rem * rem,
            inst_glow: s.instrumental_glow,
            dot_em: s.dot_em,
            ring_wave: s.ring_wave,
            scroll_t: s.scroll_transition,
            scroll_op_t: s.scroll_opacity_transition,
            rise_ratio: s.word_rise_ratio as f64,
            rest_em: s.word_rest_em,
        }
    }
    /// The unit romanization and translation are sized in: a third of the line, as in the
    /// default look, so they keep the same proportion to it whatever the theme's own rem.
    fn deco_rem(&self) -> f32 {
        self.size / 3.0 * self.deco_scale
    }
    /// `deco_rem` for the romanization or the translation, at its own size.
    fn deco_unit(&self, roman: bool) -> f32 {
        self.deco_rem() * if roman { self.roman.2 } else { self.trans.2 }
    }
    /// What of the romanization's and translation's look a line's picture depends on: their
    /// sizes and pills, which lay it out, and what's blurred into it, their alphas and which
    /// parts are pictures of their own. Not the colours those are then tinted.
    fn deco_key(&self) -> u64 {
        let looks = [self.roman.1, self.roman.2, self.trans.1, self.trans.2].map(f32::to_bits);
        hash((looks, self.roman_pill, self.trans_pill, self.deco_own, Layer::ALL.map(|l| self.pill_alphas(l).map(f32::to_bits))))
    }
    /// Space between a pill's outline and its text.
    fn pill_pad(&self, roman: bool) -> Vec2 {
        let u = self.deco_unit(roman);
        vec2(u * 0.75, u * 0.25)
    }
    /// The picture of a blurred line that a decoration's own text is in.
    fn text_layer(&self, roman: bool) -> Layer {
        match roman {
            true if self.deco_own[0] => Layer::Roman,
            false if self.deco_own[1] => Layer::Trans,
            _ => Layer::Line,
        }
    }
    /// A pill's fill and outline in that picture: the alpha of each, 0 for one that's in
    /// another. White, as pills are unless a theme says otherwise, is the line's; but an
    /// outline in a picture of its own lies over the fill, so the fill is in one under it
    /// then, whatever its colour.
    fn pill_alphas(&self, layer: Layer) -> [f32; 2] {
        let (fill, line) = (self.pill_fill, self.pill_line);
        let line_own = self.own_colour(line.0);
        let fill_apart = self.own_colour(fill.0) || (line_own && line.1 > 0.0);
        match layer {
            Layer::Line => [if fill_apart { 0.0 } else { fill.1 }, if line_own { 0.0 } else { line.1 }],
            Layer::PillFill if fill_apart => [fill.1, 0.0],
            Layer::PillLine if line_own => [0.0, line.1],
            _ => [0.0, 0.0],
        }
    }
    /// Whether a part in this colour is tinted apart from the line: not white, nor the mini
    /// card's ink.
    fn own_colour(&self, c: Color32) -> bool {
        self.ink.is_none() && c != Color32::WHITE
    }
    /// The pictures a blurred line with these decorations is drawn as, the lowest first, and
    /// the colour of each: `None` for the line's. Only ever the one unless the theme has
    /// given a pill or a decoration's text its own colour. A pill's fill, its outline, then
    /// the text, as on a sharp line: a white fill under an outline of another colour is still
    /// tinted like the line.
    fn blur_layers(&self, decos: &[Deco]) -> impl Iterator<Item = (Layer, Option<Color32>)> + use<> {
        let pill = decos.iter().any(|d| d.pill);
        let text = |roman: bool| decos.iter().any(|d| d.roman == roman && matches!(d.body, DecoBody::Text(..)));
        [
            (Layer::PillFill, self.own_colour(self.pill_fill.0).then_some(self.pill_fill.0), pill && self.pill_alphas(Layer::PillFill)[0] > 0.0),
            (Layer::PillLine, Some(self.pill_line.0), pill && self.pill_alphas(Layer::PillLine)[1] > 0.0),
            (Layer::Line, None, true),
            (Layer::Roman, Some(self.roman.0), self.deco_own[0] && text(true)),
            (Layer::Trans, Some(self.trans.0), self.deco_own[1] && text(false)),
        ]
        .into_iter()
        .filter_map(|(layer, colour, shown)| shown.then_some((layer, colour)))
    }
    fn rem(&self) -> f32 {
        self.rem
    }
    /// The break's icon, across.
    fn inst_em(&self) -> f32 {
        self.inst_rem.map_or(self.size, |r| r * self.rem)
    }
    fn line_h(&self) -> f32 {
        self.size * self.line_height
    }
    /// The colours a singer's words use: (lit, unsung tint).
    fn agent_color(&self, agent: Option<&str>) -> (Color32, Color32) {
        if let Some(ink) = self.ink {
            return (ink, ink);
        }
        let c = agent.and_then(|a| a.strip_prefix('v')?.parse::<usize>().ok()).and_then(|n| self.agent_colors.get(n.checked_sub(1)?).copied());
        match c {
            Some(c) => (c, if self.dim_from_agent { c } else { Color32::WHITE }),
            None => (self.active, Color32::WHITE),
        }
    }
    // Each takes the text it sets, so a line in a script the font lacks is all Inter.
    // A romanization sung in a line's place keeps the app font, as Settings
    // says romanizations do.
    fn main_font(&self, text: &str, romanized: bool) -> FontId {
        self.line_font(self.weight, self.size, text, romanized)
    }
    fn bg_font(&self, text: &str, romanized: bool) -> FontId {
        self.line_font(self.bg_weight, self.size * self.bg_em, text, romanized)
    }
    fn line_font(&self, weight: Weight, size: f32, text: &str, romanized: bool) -> FontId {
        if romanized { theme::lyric_font_for(&self.font, weight, size, text) } else { theme::lyric_line_font_with(&self.lyric_font, &self.font, weight, size, text) }
    }
    fn roman_font(&self, text: &str) -> FontId {
        theme::lyric_font_for(&self.font, Weight::Semibold, self.deco_unit(true) * ROMAN_REM, text)
    }
    fn trans_font(&self, text: &str) -> FontId {
        theme::lyric_font_for(&self.font, Weight::Semibold, self.deco_unit(false) * TRANS_REM, text)
    }
}

// ------------------------------------------------------------------ layout

/// One animated word (`.blyrics--word`), relative to its line's content box.
#[derive(Clone)]
struct Word {
    text: String,
    font: FontId,
    start: f64,
    dur: f64,
    /// Zero-duration (line-synced) word: fades in instead of sweeping.
    line_synced: bool,
    bg: bool,
    /// Held longer than `LONG_WORD`: letters swell as they crest.
    long: bool,
    pos: Pos2,
    w: f32,
    h: f32,
    group: usize,
    letters: bool,
    /// Right-to-left letters: lit from the right.
    rtl: bool,
    /// `letter-spacing`, points.
    spacing: f32,
    /// Its text laid out, kept from frame to frame (see `View::forget_galleys`).
    galley: std::sync::OnceLock<Arc<Galley>>,
}

impl Word {
    /// Its text laid out, kept from frame to frame.
    fn galley(&self, ctx: &egui::Context) -> Arc<Galley> {
        self.galley.get_or_init(|| ctx.fonts_mut(|fv| fv.layout_no_wrap(self.text.clone(), self.font.clone(), Color32::WHITE))).clone()
    }
}

/// A word group (`.blyrics-word-group`): what wobbles, driven by its first word.
#[derive(Clone)]
struct Group {
    first: usize,
    words: std::ops::Range<usize>,
    /// Inline (long) groups can't be transformed.
    wobbles: bool,
}

#[derive(Clone)]
enum DecoBody {
    Timed { words: Vec<Word>, groups: Vec<Group> },
    Text(String, FontId),
}

#[derive(Clone)]
struct Deco {
    body: DecoBody,
    /// Box relative to the line's content origin (the pill, or the translation's text box).
    rect: Rect,
    pill: bool,
    /// Romanization, not a translation.
    roman: bool,
    /// Where its text starts inside `rect`: the pill's padding and outline, if it has one.
    inset: Vec2,
    /// The pill's corner radius.
    radius: f32,
    /// Identifies what was shown, so a new decoration can animate in.
    id: u64,
    /// The width its text was measured at: drawn at any other it could wrap differently.
    wrap: f32,
}

#[derive(Clone)]
struct Block {
    /// Index into the lyrics' lines (`None` for the credits).
    line: Option<usize>,
    start: f64,
    dur: f64,
    instrumental: bool,
    /// `v2`/`v3` sing on the right, `v1000` (everyone) in the middle.
    align: Align,
    /// This singer's lit colour and unsung tint.
    colors: (Color32, Color32),
    top: f32,
    height: f32,
    words: Vec<Word>,
    groups: Vec<Group>,
    decos: Vec<Deco>,
    /// Songwriter credits text.
    credits: Option<(String, FontId)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Right,
    Center,
}

struct Layout {
    key: u64,
    width: f32,
    blocks: Vec<Block>,
    pad_top: f32,
    content_h: f32,
    richsync: bool,
}

/// A whitespace run or a piece of a part (`splitPartIntoTokens`).
#[derive(Clone)]
struct Tok {
    text: String,
    start: f64,
    dur: f64,
    bg: bool,
    space: bool,
}

fn split_part(p: &Part) -> Vec<Tok> {
    let mut chunks: Vec<(String, bool)> = Vec::new();
    for c in p.text.chars() {
        let ws = c.is_whitespace();
        match chunks.last_mut() {
            Some((s, w)) if *w == ws => s.push(c),
            _ => chunks.push((c.to_string(), ws)),
        }
    }
    let total: usize = chunks.iter().filter(|(_, w)| !*w).map(|(s, _)| s.chars().count()).sum();
    let mut cursor = 0usize;
    chunks
        .into_iter()
        .map(|(text, space)| {
            if space {
                return Tok { text, start: 0.0, dur: 0.0, bg: p.bg, space: true };
            }
            let n = text.chars().count();
            let (start_ms, end_ms) = if total == 0 {
                (p.start as f64, p.start as f64)
            } else {
                (
                    p.start as f64 + (p.dur as f64 * cursor as f64 / total as f64).round(),
                    p.start as f64 + (p.dur as f64 * (cursor + n) as f64 / total as f64).round(),
                )
            };
            cursor += n;
            Tok { text, start: start_ms / 1000.0, dur: (end_ms - start_ms) / 1000.0, bg: p.bg, space: false }
        })
        .collect()
}

/// `buildLineSyncedParts`: a line without timed parts becomes zero-duration words, each
/// 50 ms after the one before.
#[cfg(test)]
fn line_synced_parts(l: &Line) -> Vec<Part> {
    line_synced_parts_with(l, LINE_SYNC_DELAY)
}

/// Words of a line with no word timing, `delay` seconds apart.
fn line_synced_parts_with(l: &Line, delay: f64) -> Vec<Part> {
    let mut out = Vec::new();
    let mut word = 0;
    let mut chunks: Vec<(String, bool)> = Vec::new();
    for c in l.text.chars() {
        let ws = c.is_whitespace();
        match chunks.last_mut() {
            Some((s, w)) if *w == ws => s.push(c),
            _ => chunks.push((c.to_string(), ws)),
        }
    }
    for (text, ws) in chunks {
        let start = l.start + (word as f64 * delay * 1000.0) as i32;
        out.push(Part { start, dur: 0, text, bg: false });
        if !ws {
            word += 1;
        }
    }
    out
}

/// Joining scripts (Arabic and friends) keep whole-word sweeps, as in the extension.
fn joining_script(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0600..=0x06FF | 0x0700..=0x074F | 0x0750..=0x077F | 0x0780..=0x07BF | 0x0840..=0x085F | 0x08A0..=0x08FF | 0x1800..=0x18AF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF))
}

/// Telugu writes a consonant's vowel sign and the consonants joined to it over and under it.
/// Lifted and lit glyph by glyph they'd come apart, so its words sweep whole too.
fn stacking_script(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{0C00}'..='\u{0C7F}'))
}

struct Flow {
    words: Vec<Word>,
    groups: Vec<Group>,
    height: f32,
    width: f32,
}

/// Lay out tokens the way inline formatting does it in the extension: groups between
/// spaces don't break (unless long), spaces do.
fn text_size(fonts: &mut FontsView<'_>, s: &str, font: &FontId) -> Vec2 {
    fonts.layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size()
}

/// `rtl`: the line reads right to left, so each row is laid out from the right.
#[allow(clippy::too_many_arguments)]
fn flow(fonts: &mut FontsView<'_>, toks: Vec<Tok>, font: &FontId, max_w: f32, line_h: f32, align: Align, rtl: bool, spacing: f32, gap: f32) -> Flow {
    use unicode_segmentation::UnicodeSegmentation;
    // `groupTokensByWord`
    enum Item {
        Space,
        Group(Vec<Tok>),
    }
    let mut items: Vec<Item> = Vec::new();
    // A single piece wider than the line (a line-synced CJK phrase arrives as one, with no
    // spaces to break at) is split into its letters, sharing its time, so it can wrap. Whole
    // letters: a vowel sign laid out without its consonant is drawn on a dotted circle.
    let toks = toks.into_iter().flat_map(|t| {
        // Not right-to-left words either: their letters, laid out one by one, would read backwards.
        if t.space || joining_script(&t.text) || crate::bidi::has_rtl(&t.text) || t.text.chars().count() < 2 || text_size(fonts, &t.text, font).x <= max_w {
            return vec![t];
        }
        let n = t.text.graphemes(true).count();
        t.text
            .graphemes(true)
            .enumerate()
            .map(|(i, g)| Tok { text: g.to_owned(), start: t.start + t.dur * i as f64 / n as f64, dur: t.dur / n as f64, bg: t.bg, space: false })
            .collect()
    });
    for t in toks {
        if t.space {
            items.push(Item::Space);
            continue;
        }
        match items.last_mut() {
            Some(Item::Group(g)) if g[0].bg == t.bg => g.push(t),
            _ => items.push(Item::Group(vec![t])),
        }
    }
    let space_w = text_size(fonts, " ", font).x.max(font.size * 0.25) + gap;
    let mut words: Vec<Word> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    let mut rows: Vec<(usize, f32)> = vec![(0, 0.0)]; // (first word index, width)
    let (mut x, mut row) = (0.0f32, 0usize);
    let mut pending_space = false;
    for item in items {
        match item {
            Item::Space => pending_space = !words.is_empty(),
            Item::Group(toks) => {
                let text: String = toks.iter().map(|t| t.text.as_str()).collect();
                let long = text.chars().count() > LONG_GROUP_CHARS;
                let rtl_group = crate::bidi::has_rtl(&text);
                let letters = !joining_script(&text) && !stacking_script(&text) && !rtl_group;
                let sizes: Vec<Vec2> = toks.iter().map(|t| text_size(fonts, &t.text, font) + vec2(spacing * t.text.chars().count() as f32, 0.0)).collect();
                let w: f32 = sizes.iter().map(|s| s.x).sum();
                let sp = if pending_space { space_w } else { 0.0 };
                pending_space = false;
                // A group that can't fit even on a row of its own breaks between its parts
                // rather than running off the side (the extension lets it overflow).
                let breakable = long || w > max_w;
                if x > 0.0 && x + sp + w > max_w && !breakable {
                    row += 1;
                    x = 0.0;
                    rows.push((words.len(), 0.0));
                } else {
                    x += sp;
                }
                let gi = groups.len();
                let first = words.len();
                for (t, size) in toks.iter().zip(sizes) {
                    if breakable && x > 0.0 && x + size.x > max_w {
                        row += 1;
                        x = 0.0;
                        rows.push((words.len(), 0.0));
                    }
                    words.push(Word {
                        text: t.text.clone(),
                        font: font.clone(),
                        start: t.start,
                        dur: t.dur,
                        line_synced: t.dur <= 0.0,
                        bg: t.bg,
                        long: t.dur > LONG_WORD,
                        pos: pos2(x, row as f32 * line_h + (line_h - size.y) * 0.5),
                        w: size.x,
                        h: size.y,
                        group: gi,
                        letters,
                        rtl: crate::bidi::has_rtl(&t.text),
                        spacing,
                        galley: std::sync::OnceLock::new(),
                    });
                    x += size.x;
                    rows[row].1 = x;
                }
                groups.push(Group { first, words: first..words.len(), wobbles: !long });
            }
        }
    }
    // Right to left: words go from the right of each row, except runs of left-to-right
    // ones (Latin, numbers), which keep their order; in a left-to-right line, the other
    // way round.
    for (r, &(first, rw)) in rows.iter().enumerate() {
        let end = rows.get(r + 1).map_or(words.len(), |n| n.0);
        let row = &mut words[first..end];
        if rtl {
            for w in row.iter_mut() {
                w.pos.x = rw - w.pos.x - w.w;
            }
        }
        let mut i = 0;
        while i < row.len() {
            let mut j = i;
            while j < row.len() && row[j].rtl != rtl {
                j += 1;
            }
            if j > i + 1 {
                let lo = row[i..j].iter().map(|w| w.pos.x).fold(f32::INFINITY, f32::min);
                let hi = row[i..j].iter().map(|w| w.pos.x + w.w).fold(f32::NEG_INFINITY, f32::max);
                for w in &mut row[i..j] {
                    w.pos.x = lo + hi - w.pos.x - w.w;
                }
            }
            i = j.max(i + 1);
        }
    }
    // Align rows to the right or centre.
    if align != Align::Left {
        for (r, &(first, rw)) in rows.iter().enumerate() {
            let end = rows.get(r + 1).map_or(words.len(), |n| n.0);
            let shift = if align == Align::Right { max_w - rw } else { (max_w - rw) * 0.5 };
            for w in &mut words[first..end] {
                w.pos.x += shift.max(0.0);
            }
        }
    }
    let width = rows.iter().map(|r| r.1).fold(0.0, f32::max);
    let height = if words.is_empty() { 0.0 } else { (row + 1) as f32 * line_h };
    Flow { words, groups, height, width }
}

/// Romanization for a line: timed (from the lyrics) or plain text.
#[derive(Clone, Copy)]
pub enum Roman<'a> {
    Timed(&'a [Part], &'a str),
    Text(&'a str),
}

impl<'a> Roman<'a> {
    pub(super) fn text(self) -> &'a str {
        match self {
            Self::Timed(_, text) | Self::Text(text) => text,
        }
    }
}

/// A replacement for layout only. Seeking, copying and saved lyrics keep the source.
pub(super) fn main_line(line: &Line, roman: Option<Roman<'_>>, only: bool) -> Option<Line> {
    if !only || line.instrumental {
        return None;
    }
    let (text, parts) = match roman? {
        Roman::Timed(parts, text) => (text, parts.to_vec()),
        Roman::Text(text) => {
            // Keep a line sweep for line-synced sources. For word sync, share the
            // original line's duration across the new words.
            let parts = if line.parts.is_empty() { Vec::new() } else { spread(text, line.start, line.dur) };
            (text, parts)
        }
    };
    Some(Line { start: line.start, dur: line.dur, text: text.to_owned(), parts, ..Default::default() })
}

/// `text`'s words as parts sharing `dur` from `start` by their length. Spaces take no
/// time: they go with the word before them (or, at the start, the first word).
fn spread(text: &str, start: i32, dur: i32) -> Vec<crate::lyrics::Part> {
    let mut words: Vec<String> = Vec::new();
    for w in text.split_inclusive(char::is_whitespace) {
        match words.last_mut() {
            Some(last) if w.trim().is_empty() || last.trim().is_empty() => last.push_str(w),
            _ => words.push(w.to_owned()),
        }
    }
    let weight = |w: &str| w.trim().chars().count() as i64;
    let total: i64 = words.iter().map(|w| weight(w)).sum();
    let at = |done: i64| start + (dur.max(0) as i64 * done / total.max(1)) as i32;
    let mut done = 0;
    words
        .into_iter()
        .map(|w| {
            let from = at(done);
            done += weight(&w);
            crate::lyrics::Part { start: from, dur: at(done) - from, text: w, bg: false }
        })
        .collect()
}

fn hash<T: std::hash::Hash>(v: T) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// `text-wrap: balance`: as narrow as the line goes in the same number of rows. Only when
/// a line is laid out, so it costs nothing per frame.
#[allow(clippy::too_many_arguments)]
fn balanced(fonts: &mut FontsView<'_>, toks: Vec<Tok>, font: &FontId, max_w: f32, line_h: f32, align: Align, rtl: bool, cfg: &Cfg) -> Flow {
    let full = flow(fonts, toks.clone(), font, max_w, line_h, align, rtl, cfg.spacing, cfg.word_gap);
    let rows = (full.height / line_h.max(1.0)).round() as i32;
    if rows < 2 {
        return full;
    }
    let (mut lo, mut hi, mut best) = (max_w / rows as f32, max_w, None);
    for _ in 0..6 {
        let mid = (lo + hi) * 0.5;
        let f = flow(fonts, toks.clone(), font, mid, line_h, align, rtl, cfg.spacing, cfg.word_gap);
        if (f.height / line_h.max(1.0)).round() as i32 == rows {
            hi = mid;
            best = Some((f, mid));
        } else {
            lo = mid;
        }
    }
    let Some((mut f, w)) = best else { return full };
    // Laid out in the narrower measure: back to the column's edge or centre.
    let dx = match align {
        Align::Left => 0.0,
        Align::Right => max_w - w,
        Align::Center => (max_w - w) * 0.5,
    };
    for word in &mut f.words {
        word.pos.x += dx;
    }
    f
}

/// A piece of Unison's credit: its text, place and link.
type CreditPart = (Arc<Galley>, Pos2, Option<String>);

/// Space between the songwriters and Unison's credit under them.
fn credit_gap(writers: &str, font: &FontId) -> f32 {
    if writers.is_empty() { 0.0 } else { font.size * 0.4 }
}

/// Unison's credit, a footnote to the songwriters: smaller and lighter than them.
fn unison_font(writers: &FontId) -> FontId {
    theme::regular((writers.size * 0.7).max(11.0))
}

/// How much dimmer Unison's credit is than the songwriters, till a link in it is hovered.
const UNISON_DIM: f32 = 0.6;

/// Unison's credit (its terms ask every app for it): "Lyrics from Unison", linked to the
/// song's page there, and who submitted them, linked to theirs. One row when it fits,
/// else a row each. Each part with its place under the songwriters and link; the height.
fn unison_credit(fonts: &mut FontsView<'_>, c: &UnisonCredit, font: &FontId, wrap: f32, align: Align) -> (Vec<CreditPart>, f32) {
    let font = unison_font(font);
    let parts: Vec<_> = unison_parts(c).into_iter().map(|(t, url)| (deco_galley(fonts, t, font.clone(), wrap, align), url)).collect();
    let rows = if parts.iter().map(|(g, _)| g.size().x).sum::<f32>() <= wrap { vec![parts] } else { parts.into_iter().filter(|(_, url)| url.is_some()).map(|p| vec![p]).collect() };
    let (mut out, mut y) = (Vec::new(), 0.0);
    for row in rows {
        let w: f32 = row.iter().map(|(g, _)| g.size().x).sum();
        let mut x = match align {
            Align::Left => 0.0,
            Align::Center => (wrap - w).max(0.0) * 0.5,
            Align::Right => (wrap - w).max(0.0),
        };
        let h = row.iter().map(|(g, _)| g.size().y).fold(0.0, f32::max);
        for (g, url) in row {
            let gw = g.size().x;
            out.push((g, pos2(x, y), url));
            x += gw;
        }
        y += h;
    }
    (out, y)
}

/// Unison's credit in its parts, each with its link: "Lyrics from Unison", linked to the
/// song's page there, and who submitted them, linked to theirs. What every view of it shows.
pub fn unison_parts(c: &UnisonCredit) -> Vec<(String, Option<String>)> {
    let mut parts = vec![(crate::tr!("player-lyrics-from-unison").to_owned(), Some(c.song_url()))];
    if let Some((name, key)) = &c.submitter {
        parts.push((" · ".to_owned(), None));
        parts.push((crate::tr!("player-lyrics-submitted-by", name = name.as_str()), Some(UnisonCredit::submitter_url(key))));
    }
    parts
}

/// Romanization, translation or credits, its rows set to `align` within the galley's width.
fn deco_galley(fonts: &mut FontsView<'_>, text: String, font: FontId, wrap: f32, align: Align) -> Arc<Galley> {
    let g = fonts.layout(text.clone(), font.clone(), Color32::WHITE, wrap);
    if !crate::bidi::has_rtl(&text) {
        return align_rows(g, align);
    }
    // As `widgets::galley_wrapped`: wrapped in reading order, then each row put in
    // display order on its own.
    let mut chars = text.chars();
    let rows: Vec<String> = g.rows.iter().map(|row| chars.by_ref().take(row.char_count_including_newline().0).collect::<String>().trim_end().to_owned()).collect();
    align_rows(fonts.layout_job(crate::bidi::job(&rows.join("\n"), font, Color32::WHITE)), align)
}

/// A wrapped text's shorter rows moved to the right or centre of its widest.
fn align_rows(mut g: Arc<Galley>, align: Align) -> Arc<Galley> {
    if align == Align::Left || g.rows.len() < 2 {
        return g;
    }
    let width = g.size().x;
    for row in &mut Arc::make_mut(&mut g).rows {
        let used = row.row.glyphs.iter().rev().find(|gl| !gl.chr.is_whitespace()).map_or(0.0, |gl| gl.pos.x + gl.advance_width);
        let gap = (width - used).max(0.0);
        row.pos.x += if align == Align::Right { gap } else { gap * 0.5 };
    }
    g
}

#[allow(clippy::too_many_arguments)]
fn build_block(fonts: &mut FontsView<'_>, cfg: &Cfg, l: &Line, index: usize, width: f32, roman: Option<Roman>, trans: Option<&str>, agent: Option<&str>, romanized: bool) -> Block {
    let em = cfg.size;
    let rtl = crate::bidi::rtl_base(&l.text);
    let own = if cfg.centered { Align::Center } else { Align::Left };
    let align = match (cfg.agent_align, agent) {
        (AgentAlign::Stock, Some("v2" | "v3")) => Align::Right,
        (AgentAlign::Stock, Some("v1000")) => Align::Center,
        (AgentAlign::OnlyV1Left, Some("v1") | None) => Align::Left,
        (AgentAlign::OnlyV1Left, Some(_)) => Align::Right,
        _ => own,
    };
    // Right-to-left lines start on the right (and the second singer's on the left).
    let align = match align {
        Align::Left if rtl => Align::Right,
        Align::Right if rtl => Align::Left,
        a => a,
    };
    // Wrapped to fit at the line's largest scale (sung, or a theme's hover), which grows
    // it about its aligned edge: wrapped at full width, a sung line ran off the side.
    let full_w = (width - em * 0.5).max(40.0);
    let content_w = (full_w / cfg.max_scale()).max(40.0);
    let line_h = cfg.line_h();
    let mut y = cfg.padding;
    let mut block = Block {
        line: Some(index),
        start: l.start as f64 / 1000.0,
        dur: l.dur.max(0) as f64 / 1000.0,
        instrumental: l.instrumental,
        align,
        colors: cfg.agent_color(agent),
        top: 0.0,
        height: 0.0,
        words: vec![],
        groups: vec![],
        decos: vec![],
        credits: None,
    };
    if l.instrumental {
        block.height = cfg.padding * 2.0 + line_h;
        return block;
    }
    let parts = if l.parts.is_empty() { line_synced_parts_with(l, cfg.line_stagger) } else { l.parts.clone() };
    let toks: Vec<Tok> = parts.iter().flat_map(split_part).collect();
    let (main, bg): (Vec<Tok>, Vec<Tok>) = toks.into_iter().partition(|t| !t.bg);
    let joined = |toks: &[Tok]| toks.iter().map(|t| t.text.as_str()).collect::<String>();
    let font = cfg.main_font(&joined(&main), romanized);
    let f = if cfg.balance { balanced(fonts, main, &font, content_w, line_h, align, rtl, cfg) } else { flow(fonts, main, &font, content_w, line_h, align, rtl, cfg.spacing, cfg.word_gap) };
    for w in f.words {
        block.words.push(Word { pos: w.pos + vec2(0.0, y), ..w });
    }
    block.groups = f.groups;
    y += f.height;
    if bg.iter().any(|t| !t.space) {
        y += em * cfg.bg_gap;
        let base = block.words.len();
        let g0 = block.groups.len();
        let font = cfg.bg_font(&joined(&bg), romanized);
        let f = flow(fonts, bg, &font, content_w, line_h, align, rtl, cfg.spacing * cfg.bg_em, cfg.word_gap * cfg.bg_em);
        for w in f.words {
            block.words.push(Word { pos: w.pos + vec2(0.0, y), group: w.group + g0, ..w });
        }
        block.groups.extend(f.groups.into_iter().map(|g| Group { first: g.first + base, words: g.words.start + base..g.words.end + base, ..g }));
        y += f.height;
    }
    let gap = em / 6.0; // margin-top: 8px at 48 px
    if let Some(r) = roman {
        y += gap;
        let pill = cfg.roman_pill;
        // A pill's padding, and its 1 px outline on each side.
        let (pad, edge) = if pill { (cfg.pill_pad(true), 1.0) } else { (Vec2::ZERO, 0.0) };
        let inner_w = content_w - pad.x * 2.0 - edge * 2.0;
        let (body, inner, id) = match r {
            Roman::Timed(parts, text) => {
                let toks: Vec<Tok> = parts.iter().flat_map(split_part).collect();
                let font = cfg.roman_font(text);
                let lh = fonts.row_height(&font);
                let f = flow(fonts, toks, &font, inner_w, lh, Align::Left, false, 0.0, 0.0);
                (DecoBody::Timed { words: f.words, groups: f.groups }, vec2(f.width, f.height), hash(("rt", text)))
            }
            Roman::Text(t) => {
                let font = cfg.roman_font(t);
                let g = deco_galley(fonts, t.to_owned(), font.clone(), inner_w, align);
                (DecoBody::Text(t.to_owned(), font), g.size(), hash(("r", t)))
            }
        };
        let size = inner + pad * 2.0 + Vec2::splat(edge * 2.0);
        let x = match align {
            Align::Left => 0.0,
            Align::Right => content_w - size.x,
            Align::Center => (content_w - size.x) * 0.5,
        };
        let rect = Rect::from_min_size(pos2(x, y), size);
        // Timed words sit inside the pill's padding.
        let body = match body {
            DecoBody::Timed { words, groups } => DecoBody::Timed { words: words.into_iter().map(|w| Word { pos: w.pos + rect.min.to_vec2() + pad + Vec2::splat(edge), ..w }).collect(), groups },
            b => b,
        };
        block.decos.push(Deco { body, rect, pill, roman: true, inset: pad + Vec2::splat(edge), radius: cfg.deco_unit(true), id, wrap: inner_w });
        y += size.y;
    }
    if let Some(t) = trans {
        y += gap;
        let pill = cfg.trans_pill;
        let (pad, edge) = if pill { (cfg.pill_pad(false), 1.0) } else { (Vec2::ZERO, 0.0) };
        let inner_w = content_w - pad.x * 2.0 - edge * 2.0;
        let font = cfg.trans_font(t);
        let g = deco_galley(fonts, t.to_owned(), font.clone(), inner_w, align);
        let size = g.size() + pad * 2.0 + Vec2::splat(edge * 2.0);
        let x = match align {
            Align::Left => 0.0,
            Align::Right => content_w - size.x,
            Align::Center => (content_w - size.x) * 0.5,
        };
        block.decos.push(Deco { body: DecoBody::Text(t.to_owned(), font), rect: Rect::from_min_size(pos2(x, y), size), pill, roman: false, inset: pad + Vec2::splat(edge), radius: cfg.deco_unit(false), id: hash(("t", t)), wrap: inner_w });
        y += size.y;
    }
    block.height = y + cfg.padding;
    if !cfg.wave.on {
        for w in &mut block.words {
            w.letters = false;
        }
    }
    for w in &mut block.words {
        w.long = w.dur > cfg.wave.long_secs as f64;
    }
    if cfg.wave.min_secs > 0.0 || cfg.wave.max_letters > 0 {
        for w in &mut block.words {
            w.letters &= w.dur >= cfg.wave.min_secs as f64 && (cfg.wave.max_letters == 0 || w.text.chars().count() <= cfg.wave.max_letters);
        }
    }
    // Back to the column's edge or centre, which the narrower wrap moved.
    let inset = match align {
        Align::Left => 0.0,
        Align::Right => full_w - content_w,
        Align::Center => (full_w - content_w) * 0.5,
    };
    if inset > 0.0 {
        let dx = vec2(inset, 0.0);
        for w in &mut block.words {
            w.pos += dx;
        }
        for d in &mut block.decos {
            d.rect = d.rect.translate(dx);
            if let DecoBody::Timed { words, .. } = &mut d.body {
                for w in words {
                    w.pos += dx;
                }
            }
        }
    }
    block
}

// ------------------------------------------------------------------ state

/// One scroll: every line eases from `delta` above/below its new place.
#[derive(Clone, Copy)]
struct ScrollAnim {
    start: f64,
    delta: f32,
    active: usize,
}

/// A line shifted by a relayout (a translation or romanization arriving).
#[derive(Clone, Copy)]
struct Shift {
    start: f64,
    delta: f32,
}

/// A CSS transition on one value: eases from where it was to the new target, after a delay.
#[derive(Clone, Copy, Default)]
struct Trans {
    from: f32,
    to: f32,
    start: f64,
    dur: f64,
    delay: f64,
    init: bool,
    /// The theme's curve; `None`: CSS `ease`.
    ease: Option<Bezier>,
}

impl Trans {
    fn value(&self, now: f64) -> f32 {
        if !self.init {
            return self.to;
        }
        let p = ((now - self.start - self.delay) / self.dur.max(1e-3)).clamp(0.0, 1.0) as f32;
        lerp(self.from, self.to, self.ease.unwrap_or(EASE).at(p))
    }

    fn set(&mut self, to: f32, now: f64, dur: f64, delay: f64, ease: Option<Bezier>) {
        if !self.init {
            *self = Trans { from: to, to, start: now, dur, delay, init: true, ease };
        } else if (to - self.to).abs() > 1e-4 {
            let from = self.value(now);
            *self = Trans { from, to, start: now, dur, delay, init: true, ease };
        }
    }

    fn moving(&self, now: f64) -> bool {
        self.init && (self.from - self.to).abs() > 1e-4 && now < self.start + self.delay + self.dur
    }
}

#[derive(Clone, Copy, Default)]
struct LineState {
    /// Whole-line opacity and blur (the theme's line-state rules).
    opacity: Trans,
    blur: Trans,
    selected: bool,
    /// Wall time the exit animations started (line scale back, lit words fading).
    exit: Option<f64>,
    /// Song time at exit: which words had started.
    exit_t: f64,
}

/// The lyrics view's state between frames.
#[derive(Default)]
pub struct View {
    layout: Option<Layout>,
    states: Vec<LineState>,
    scroll_top: f32,
    scroll_set: bool,
    /// The mini card's height last frame: its chrome slides, so the view's height changes
    /// under the line being sung and the scroll follows it by half of each change.
    soft_h: f32,
    scrolls: Vec<ScrollAnim>,
    shifts: Vec<Vec<Shift>>,
    last_scroll: Vec<usize>,
    /// The line taller than the view being sung, and its row: the view pages down with it.
    page: Option<(usize, i32)>,
    /// The upcoming line, if the mini player has room to preview it.
    preview: Option<usize>,
    /// First and last of the lines the mini player's next-line view shows whole.
    shown: Option<(usize, usize)>,
    /// Active line centred in the mini card when `shown` falls back to `None`.
    soft_anchor: Option<usize>,
    last_t: f64,
    last_wall: f64,
    /// Whether the song was playing last frame: its time and the clock only agree if so.
    last_playing: bool,
    /// The font atlas's fill last frame: egui empties the atlas when it fills up or the
    /// fonts change, and nothing laid out or copied from it before that is valid.
    atlas_fill: f32,
    /// A text laid out each frame: egui laying it out afresh means it emptied its laid-out
    /// texts (new fonts, scale or atlas), and the words' kept ones go too.
    galley_probe: Option<Arc<Galley>>,
    user_until: f64,
    /// A finger's flick coasting on after it let go, points per second (down positive).
    coast: f32,
    /// Reader scrolling was on last frame: when it ends, scroll back to the current line.
    was_user: bool,
    /// A line's copy menu was open last frame, and the frame before: the view holds still
    /// under it, then goes back to the current line.
    menu_open: bool,
    menu_held: bool,
    deco_born: HashMap<u64, f64>,
    glow: Glow,
    /// The look as last resolved, and what it was resolved from: it's only built again
    /// when one of those changes, not on every frame.
    cfg: Option<(CfgKey, String, Arc<Cfg>)>,
    credits_focused: bool,
    /// The frame (`cumulative_pass_nr`) the view was last drawn in; 0 once its textures
    /// are freed.
    shown_pass: u64,
    /// Per-word glyph buffers reused while painting this view.
    word_scratch: Vec<WordScratch>,
    active_scratch: Vec<usize>,
    sung_scratch: Vec<usize>,
}

/// Everything `Cfg::new` reads besides the listener's font, which is kept beside it.
#[derive(Clone, Copy, PartialEq)]
struct CfgKey {
    /// The theme's style, by address: it lives as long as the app does.
    style: usize,
    accent: Color32,
    /// Panel width, window width and height, text scale, translation size.
    sizes: [u32; 5],
    /// A fixed text size, anchor and line padding over the theme's, when the view sets them.
    fixed_size: Option<u32>,
    anchor: Option<u32>,
    line_padding: Option<u32>,
    ink: Option<Color32>,
    active_row: bool,
    weight: Option<Weight>,
    centered: bool,
    fullscreen: bool,
    soft: bool,
    fonts: u32,
}

pub struct Frame<'a> {
    pub lyrics: &'a Lyrics,
    /// Identifies the song, source, decorations and settings the layout depends on.
    pub key: u64,
    pub roman: Vec<Option<Roman<'a>>>,
    pub trans: Vec<Option<&'a str>>,
    /// Sing the romanization as the main line when available.
    pub roman_only: bool,
    /// Audible song position (s), already corrected for output latency and the
    /// listener's offsets.
    pub t: f64,
    pub playing: bool,
    pub now: f64,
    pub rect: Rect,
    pub style: &'static LyricStyle,
    pub accent: Color32,
    pub centered: bool,
    /// The listener's settings over the theme's look.
    pub own: Own,
    pub fullscreen: bool,
    /// The break's chip frosts what's behind it.
    pub glass_chip: Option<[f32; 3]>,
    /// "Quick line changes": lines scroll the extension's own way, not the theme's.
    pub quick_scroll: bool,
    /// The mini card's look: neighbor lines are dimmed and softly blurred, still readable.
    pub soft: bool,
    /// A right-click on a line offers to copy it or the whole lyrics.
    pub copy_menu: bool,
}

/// Settings › Lyrics over the theme's own look.
#[derive(Clone, Copy, PartialEq)]
pub struct Own {
    /// Text size, a multiple of the theme's.
    pub scale: f32,
    /// The lines' weight in place of the theme's.
    pub weight: Option<Weight>,
    /// Translations' and romanizations' size, a multiple of the theme's.
    pub deco_scale: f32,
    /// A fixed text size in points in place of the theme's, for a compact view.
    pub size: Option<f32>,
    /// A fixed anchor for the line being sung (0.5: the middle), in place of the theme's.
    pub anchor: Option<f32>,
    /// A fixed line padding in points in place of the theme's (0: lines packed close).
    pub padding: Option<f32>,
    /// A fixed ink for a compact view, over the theme's sung and unsung colours.
    pub ink: Option<Color32>,
    /// Keep the row containing the latest sung word at the anchor, scrolling the line
    /// through a one-line window as it is sung (the pill's compact karaoke).
    pub follow: bool,
    /// Light only the row being sung, with its words filling as they are sung (the pill).
    pub active_row: bool,
    pub next_line: bool,
    /// Lines are seen this far above and below the view too, which stays laid out as it is.
    pub room: [f32; 2],
}

impl Default for Own {
    fn default() -> Self {
        Self { scale: 1.0, weight: None, deco_scale: 1.0, size: None, anchor: None, padding: None, ink: None, follow: false, active_row: false, next_line: false, room: [0.0; 2] }
    }
}

pub struct Out {
    pub seek: Option<f64>,
    /// Something is moving: keep drawing frames.
    pub animating: bool,
    /// The reader scrolled away; a "resume" control can bring the view back.
    pub user_scrolling: bool,
    /// Height of the lines being sung and any next-line preview in the mini player.
    pub active_h: f32,
    /// Something was copied from a line's right-click menu.
    pub copied: Option<Copied>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Copied {
    Line,
    Lyrics,
}

/// A lyric line's right-click menu: copy the line, or all the lyrics, as plain text
/// without times. A translation or romanization under the line isn't copied.
pub fn copy_menu(resp: &egui::Response, lyrics: &Lyrics, li: usize) -> Option<Copied> {
    let mut copied = None;
    super::widgets::context_popup(resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        super::widgets::menu_body(ui, crate::preset::active().app.menu_look.min_px);
        let line = lyrics.lines.get(li).filter(|l| !l.instrumental).map(crate::lyrics::line_words).filter(|w| !w.is_empty());
        if let Some(line) = line
            && super::widgets::menu_action(ui, Some(theme::icon::COPY), crate::tr!("player-copy-lyric-line"))
        {
            ui.ctx().copy_text(line);
            copied = Some(Copied::Line);
        }
        if super::widgets::menu_action(ui, Some(theme::icon::COPY), crate::tr!("player-copy-lyrics")) {
            ui.ctx().copy_text(crate::lyrics::copy_text(lyrics));
            copied = Some(Copied::Lyrics);
        }
    });
    copied
}

impl View {
    pub fn reset(&mut self) {
        *self = Self { glow: std::mem::take(&mut self.glow), ..Default::default() };
    }

    /// Called every frame: once the view isn't drawn (another tab or page), its glows,
    /// blurred lines and atlas copy go; they're rebuilt as it comes back.
    pub fn release_hidden(&mut self, pass: u64) {
        if self.shown_pass != 0 && self.shown_pass + 1 < pass {
            self.glow = Glow::default();
            self.shown_pass = 0;
        }
    }

    pub fn resume(&mut self) {
        self.user_until = 0.0;
        self.coast = 0.0;
    }

    /// CSS `text-shadow: 0 0 <blur>` for a laid-out text at `at`: the same Gaussian the
    /// lyric glow uses (σ = blur / 2), as a white mask to tint when painting.
    pub fn text_glow(&mut self, ctx: &egui::Context, g: Arc<Galley>, at: Pos2, blur: f32) -> Option<(TextureId, Rect, Rect)> {
        let atlas = ctx.fonts(|fv| fv.font_image_size());
        let ppp = ctx.pixels_per_point();
        // Cached per position, so a moved or resized view re-renders it.
        let key = (hash(("text-glow", at.x.round() as i32, at.y.round() as i32, g.job.text.as_str())), usize::MAX);
        self.glow.blurred_line(ctx, key, blur / 2.0, &[], &[(g, at, 1.0)], &[], 1.0, atlas, ppp)
    }

    /// Drops the words' laid-out texts: they're laid out again when next drawn.
    fn forget_galleys(&mut self) {
        for b in self.layout.iter_mut().flat_map(|l| &mut l.blocks) {
            let decos = b.decos.iter_mut().filter_map(|d| match &mut d.body {
                DecoBody::Timed { words, .. } => Some(words),
                DecoBody::Text(..) => None,
            });
            for w in b.words.iter_mut().chain(decos.flatten()) {
                w.galley.take();
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, f: Frame) -> Out {
        let rect = f.rect;
        let ctx = ui.ctx().clone();
        self.shown_pass = ctx.cumulative_pass_nr();
        let fill = ctx.fonts(|fv| fv.font_atlas_fill_ratio());
        if fill < self.atlas_fill {
            self.layout = None;
            self.glow.atlas = None;
            self.glow.lines.clear();
        }
        self.atlas_fill = fill;
        let probe = ctx.fonts_mut(|fv| fv.layout_no_wrap("Aa".into(), FontId::proportional(12.0), Color32::WHITE));
        if !self.galley_probe.as_ref().is_some_and(|p| Arc::ptr_eq(p, &probe)) {
            self.forget_galleys();
        }
        self.galley_probe = Some(probe);
        let (viewport, viewport_h) = (ctx.content_rect().width(), ctx.content_rect().height());
        let cfg_key = CfgKey {
            style: std::ptr::from_ref(f.style) as usize,
            accent: f.accent,
            sizes: [rect.width().to_bits(), viewport.to_bits(), viewport_h.to_bits(), f.own.scale.to_bits(), f.own.deco_scale.to_bits()],
            fixed_size: f.own.size.map(f32::to_bits),
            anchor: f.own.anchor.map(f32::to_bits),
            line_padding: f.own.padding.map(f32::to_bits),
            ink: f.own.ink,
            active_row: f.own.active_row,
            weight: f.own.weight,
            centered: f.centered,
            fullscreen: f.fullscreen,
            soft: f.soft,
            fonts: theme::fonts_generation(),
        };
        let cfg = match &self.cfg {
            Some((key, font, cfg)) if *key == cfg_key && theme::font_choice_is(font) => cfg.clone(),
            _ => {
                let mut soft = Cfg::new(f.style, f.accent, rect.width(), viewport, viewport_h, f.centered, f.own, f.fullscreen);
                if f.soft {
                    soft.soften_neighbors();
                }
                let cfg = Arc::new(soft);
                self.cfg = Some((cfg_key, theme::font_choice(), cfg.clone()));
                cfg
            }
        };
        // What a line's own picture depends on. The view's height isn't in it: that only moves
        // the lines, and a new blurred image per line for every step of a resize piled up.
        let image_key = hash((f.key, rect.width().round() as i32, (cfg.size.to_bits(), cfg.deco_scale.to_bits()), (cfg.padding.to_bits(), cfg.max_scale().to_bits(), cfg.centered, cfg.ink.map(|c| c.to_array())), &cfg.font, (cfg.weight as u8, cfg.bg_weight as u8), cfg.spacing.to_bits(), cfg.line_height.to_bits(), (cfg.agent_align as u8, cfg.wave.on), theme::fonts_generation(), cfg.deco_key()));
        // The mini card's lyrics area changes height as its chrome slides. In soft mode the
        // view simply centres the line being sung, so the height isn't part of its layout:
        // rebuilding the lines for every step of the slide only made them jitter.
        let layout_key = hash((image_key, if f.soft { 0 } else { rect.height().round() as i32 }, cfg.target_ratio.to_bits()));
        if self.layout.as_ref().is_none_or(|l| l.key != layout_key) {
            self.relayout(ui, &cfg, &f, layout_key, rect);
        }
        let layout = self.layout.as_ref().unwrap();
        let richsync = layout.richsync;
        // Lines that aren't credits.
        let lines_n = layout.blocks.iter().filter(|b| b.line.is_some()).count();

        // Clock: the extension shows lyrics this far ahead of the media time.
        let t = f.t + if richsync { RICHSYNC_OFFSET } else { LINE_OFFSET };
        // Paused (or just resumed) the wall clock runs on alone: only the song's time says it jumped.
        let drift = if f.playing && self.last_playing { t - self.last_t - (f.now - self.last_wall) } else { t - self.last_t };
        let jumped = drift.abs() > TIME_JUMP || self.last_wall == 0.0;
        self.last_playing = f.playing;
        self.last_t = t;
        self.last_wall = f.now;

        // ---- selection and exits (tickView's per-line loop)
        let early = if f.playing { 2.0 } else { 0.0 };
        let mut animating = false;
        let mut active_h = 0.0;
        for i in 0..lines_n {
            let b = &layout.blocks[i];
            let next = layout.blocks.get(i + 1).filter(|n| n.line.is_some()).map_or(f64::INFINITY, |n| n.start);
            let end = next.max(b.start + b.dur + 0.05);
            let st = &mut self.states[i];
            let selected = t + early >= b.start && t < end;
            if selected && !st.selected {
                st.selected = true;
                st.exit = None;
            } else if !selected && st.selected {
                st.selected = false;
                let stale = end + FADE_OUT + 0.05;
                st.exit = if (f.playing || jumped) && t <= stale { Some(f.now) } else { None };
                st.exit_t = t;
            } else if !selected && jumped {
                st.exit = None;
            }
            if st.exit.is_some_and(|e| f.now - e > (cfg.exit_fade.0 + cfg.exit_fade.1).max(cfg.scale_secs).max(cfg.line_exit.map_or(0.0, |x| x[1] as f64))) {
                st.exit = None;
            }
            animating |= st.exit.is_some();
        }

        // ---- scrolling
        let view_h = rect.height();
        // The pill shows a line whole when it fits with the margin its clip band keeps
        // (`pill_lyrics`) clear of the edge fade; a taller one pages through it row by row.
        let fits = |h: f32| f.own.follow && h + (12.0 - cfg.padding * 2.0).max(0.0) <= view_h;
        if f.soft {
            // The line being sung stays at the centre of the view: a height change moves
            // that centre by half of it, so the scroll moves by the same half.
            if self.scroll_set && self.soft_h > 0.0 {
                let d = view_h - self.soft_h;
                if d.abs() > 0.01 {
                    self.scroll_top -= d * 0.5;
                }
            }
            self.soft_h = view_h;
        } else {
            self.soft_h = 0.0;
        }
        let scroll_time = if f.own.next_line { t } else { t + cfg.scroll_offset };
        let user = f.now < self.user_until;
        let mut active = std::mem::take(&mut self.active_scratch);
        active.clear();
        // Leaving reader scrolling (the button, or the timeout) returns to the current line now.
        let mut new_lyric = jumped || (self.was_user && !user);
        self.was_user = user;
        let held = self.menu_open;
        new_lyric |= self.menu_held && !held;
        self.menu_held = held;
        for i in 0..lines_n {
            let b = &layout.blocks[i];
            let next = layout.blocks.get(i + 1).filter(|n| n.line.is_some()).map_or(f64::INFINITY, |n| n.start);
            if scroll_time >= b.start - cfg.early_scroll && (scroll_time < next || scroll_time < b.start + b.dur) {
                active.push(i);
                if !self.last_scroll.contains(&i) && scroll_time >= b.start {
                    new_lyric = true;
                }
            }
        }
        let active_real = !active.is_empty();
        let last_sung = (0..lines_n).rev().find(|&i| !layout.blocks[i].instrumental);
        let credits = layout.blocks.iter().position(|b| b.credits.is_some());
        let credits_focused = credits.is_some() && last_sung.is_some_and(|i| scroll_time >= layout.blocks[i].start + layout.blocks[i].dur);
        if credits_focused != self.credits_focused {
            self.credits_focused = credits_focused;
            new_lyric = true;
        }
        // How far down its line the singing is: the latest sung word's row, or for a
        // line-synced line, as far as its time has gone. `pad` is the padding above and below
        // the text to leave out of that.
        let line_h = cfg.line_h();
        let row_y = |i: usize, time: f64, pad: f32| -> Option<f32> {
            let b = &layout.blocks[i];
            if time < b.start {
                return None;
            }
            let mut timed = row_words(&b.words).peekable();
            Some(if timed.peek().is_none() {
                // At its end a line-synced line is on its last row, not one past it.
                let text_h = b.height - pad * 2.0;
                pad + (text_h * ((time - b.start) / b.dur.max(0.001)).clamp(0.0, 1.0) as f32).min((text_h - line_h).max(0.0))
            } else {
                timed
                    .filter(|w| w.start <= time)
                    .max_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.bg.cmp(&b.bg).reverse()))
                    .map_or(pad, |w| w.pos.y)
            })
        };
        // A line taller than the view pages down with the singing.
        let sung_y = |i: usize| -> Option<f32> {
            let b = &layout.blocks[i];
            if b.height <= view_h { None } else { row_y(i, scroll_time, 0.0) }
        };
        // The pill's window moves on to a row once it is lit, not ahead of the highlight,
        // so the row still being sung isn't scrolled out of it. A line that fits the
        // pill whole (two rows, say) stays whole instead, with no row half cut off.
        let follow_y = |i: usize| if fits(layout.blocks[i].height) { 0.0 } else { row_y(i, t, cfg.padding).unwrap_or(cfg.padding) };
        // In the pill, a line taller than it pages through its rows: one row at a time normally,
        // or a two-row sliding window (active row + next row) when next-line preview is on.
        let follow_span = |i: usize| -> (f32, f32, f32) {
            let b = &layout.blocks[i];
            let y = follow_y(i);
            let one_band = b.height.min(line_h + cfg.padding * 2.0);
            if !f.own.next_line {
                return (y, line_h, one_band);
            }
            let row = ((y - cfg.padding * 0.9999).max(0.0) / line_h).floor();
            let y = if fits(b.height) { y } else { cfg.padding + row * line_h };
            let max_two = (2.0 * line_h).min((view_h - 12.0 - cfg.padding * 2.0).max(line_h));
            let rem = (b.height - cfg.padding - y).max(0.0);
            let text_h = rem.min(max_two).max(line_h.min(rem));
            (y, text_h, (text_h + cfg.padding * 2.0).min(b.height))
        };
        // The pill follows the sung row so the active part stays in the middle of its
        // window; the bigger views keep the whole line centred.
        let follow_line = if f.own.follow { active.iter().copied().rev().find(|&i| layout.blocks[i].start <= scroll_time) } else { None };
        let page = if let Some(i) = follow_line {
            // Counted from the text's top, a hair early: with the padding taken off again, a
            // row's own top can round to just above it.
            Some((i, ((follow_y(i) - cfg.padding * 0.9999) / line_h) as i32))
        } else {
            active.last().and_then(|&i| sung_y(i).map(|y| (i, (y / line_h) as i32)))
        };
        if page != self.page {
            self.page = page;
            new_lyric |= page.is_some();
        }
        // Measure the rendered lines, including wrapped rows, romanization and translation.
        // What is being sung gets priority over the next line whenever they would clip.
        let one_row_h = line_h + cfg.padding * 2.0;
        let shown = if f.own.next_line && !user && !credits_focused {
            active.iter().rev().copied().find(|&i| layout.blocks[i].start <= t).and_then(|i| {
                let current = &layout.blocks[i];
                // An earlier line sung on over this one stays in the card, unless it's as good
                // as done. The pill follows the latest line alone.
                let sung_on = |j: &usize| {
                    let b = &layout.blocks[*j];
                    !f.own.follow && active.contains(j) && !b.instrumental && b.start + b.dur - current.start > ENDING_THRESHOLD
                };
                let first = (0..i).find(sung_on).unwrap_or(i);
                let next = layout.blocks.get(i + 1).is_some_and(|n| n.line.is_some() && !current.instrumental && !n.instrumental && n.start > t);
                let last = if next { i + 1 } else { i };
                // Everything, else as many of the sung lines as fit, else the latest and the next.
                // If the next line wraps onto multiple rows and doesn't fit whole, fall back to
                // previewing its first row so the preview stays consistent.
                let sung = (first..i).filter(sung_on).map(|a| (a, i));
                let full_fit = std::iter::once((first, last)).chain(sung).chain([(i, last)]).filter(|(a, b)| a < b).find_map(|(a, b)| {
                    let height = layout.blocks[a..=b].iter().map(|b| b.height).sum::<f32>();
                    (height + 12.0 <= view_h).then_some((a, b, height, (b > i).then_some((b, false))))
                });
                full_fit.or_else(|| {
                    if !next {
                        return None;
                    }
                    let next_b = &layout.blocks[i + 1];
                    let preview_h = one_row_h.min(next_b.height);
                    if preview_h >= next_b.height - 0.5 {
                        return None;
                    }
                    let height = current.height + preview_h;
                    (height + 12.0 <= view_h).then_some((i, i + 1, height, Some((i + 1, true))))
                })
            })
        } else {
            None
        };
        let preview_clipped = shown.and_then(|(.., p)| p).is_some_and(|(_, clipped)| clipped);
        self.preview = shown.and_then(|(.., p)| p.map(|(idx, _)| idx));
        // The card can gain or lose room as its controls slide away mid-line.
        let lines = shown.map(|(a, b, ..)| (a, b));
        new_lyric |= self.shown != lines;
        self.shown = lines;
        // When `shown` falls back to `None` in the mini card, recenter as soon as a
        // later overlapping line actually starts singing (even if `early_scroll` had
        // already added it to `last_scroll`).
        let soft_anchor = (f.soft && shown.is_none()).then(|| active.iter().rev().copied().find(|&i| layout.blocks[i].start <= scroll_time)).flatten();
        new_lyric |= self.soft_anchor != soft_anchor;
        self.soft_anchor = soft_anchor;
        let pos = |i: usize| layout.pad_top + layout.blocks[i].top;
        let max_scroll = (layout.content_h - view_h).max(0.0);
        // The mini card gives the renderer just the line being sung: put it exactly in the
        // middle, whatever anchor the theme uses for its multi-line view.
        let single = f.soft && lines_n == 1 && !credits_focused;
        if single {
            let b = &layout.blocks[0];
            let centre = layout.pad_top + b.top + b.height / 2.0;
            self.scroll_top = centre - view_h / 2.0;
            self.scroll_set = true;
            self.scrolls.clear();
            self.coast = 0.0;
            self.user_until = 0.0;
            self.last_scroll.clone_from(&active);
        } else if !user && !held && (new_lyric || !self.scroll_set) && lines_n > 0 {
            if active.is_empty() {
                active.push(0);
            }
            let offset = view_h * cfg.target_ratio;
            let last = *active.last().unwrap();
            let mut sung = std::mem::take(&mut self.sung_scratch);
            sung.clear();
            sung.extend(active.iter().copied().enumerate().filter(|&(k, i)| scroll_time < layout.blocks[i].start + layout.blocks[i].dur - ENDING_THRESHOLD || k == active.len() - 1).map(|(_, i)| i));
            let anchor = sung
                .iter()
                .rev()
                .find(|&&i| layout.blocks[i].start <= scroll_time && scroll_time < layout.blocks[i].start + layout.blocks[i].dur)
                .or_else(|| sung.iter().rev().find(|&&i| layout.blocks[i].start <= scroll_time))
                .copied()
                .unwrap_or(sung[0]);
            // `computeActiveLinesScrollTop`
            let (first, lastl) = (sung[0], *sung.last().unwrap());
            let centre = sung.iter().map(|&i| pos(i) + layout.blocks[i].height / 2.0).sum::<f32>() / sung.len() as f32;
            let h = |i: usize| layout.blocks[i].height;
            let mut top = centre - offset;
            top = top.max(pos(lastl) + h(lastl) - view_h);
            top = top.min(pos(lastl)).min(pos(first));
            top = top.max(pos(anchor) + h(anchor) - view_h);
            top = top.min(pos(anchor));
            if let Some(y) = sung_y(anchor) {
                // Keep the row being sung, and the one after it, in view.
                top = top.max(pos(anchor) + y + line_h * 2.0 - view_h);
            }
            if credits_focused && let (Some(c), Some(ls)) = (credits, last_sung) {
                top = (pos(c) + h(c) / 2.0 - offset).min(pos(ls));
            }
            let top = if let Some((first, _, height, _)) = shown {
                pos(first) + (height - view_h) / 2.0
            } else if let Some(i) = follow_line {
                // The pill: keep a line that fits in the middle whole, and a taller one's
                // active span (one row, or two with next-line preview) in the middle.
                if fits(h(i)) {
                    pos(i) + h(i) / 2.0 - offset
                } else {
                    let (y, text_h, _) = follow_span(i);
                    pos(i) + y + text_h * 0.5 - offset
                }
            } else if f.soft && credits_focused && let Some(c) = credits {
                // The mini card opens its band to the credits once the song is sung: centre them.
                pos(c) + h(c) / 2.0 - offset
            } else if f.soft || f.own.anchor.is_some() {
                // The mini card and the pill: centre the line being sung even when it is
                // the first or last one, where the normal view stops at the lyrics' edge.
                // In the card when `shown` is `None`, `active_h` is the last started active
                // line's height (`soft_anchor`): centre on it so the clip band frames that
                // line cleanly instead of straddling two lines or pairing a different line
                // with its height.
                if let Some(i) = soft_anchor {
                    pos(i) + h(i) / 2.0 - offset
                } else {
                    centre - offset
                }
            } else {
                top.clamp(0.0, max_scroll)
            };
            if !self.scroll_set {
                self.scroll_top = top;
                self.scroll_set = true;
            } else if (top - self.scroll_top).abs() > 2.0 {
                self.scrolls.push(ScrollAnim { start: f.now, delta: top - self.scroll_top, active: last });
                self.scroll_top = top;
            }
            self.last_scroll.clone_from(&active);
            self.sung_scratch = sung;
        }

        // Reader scrolling.
        // Where lines are seen, and scrolled and clicked: past the view's own ends where there's
        // room to spare.
        let [above, below] = f.own.room;
        let seen = Rect::from_min_max(rect.min - vec2(0.0, above), rect.max + vec2(0.0, below));
        let hovered = ui.rect_contains_pointer(seen);
        let mut wheel = if hovered && !single { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        // Taken here, as a scroll area takes it, so nothing under it scrolls too and a
        // middle-click autoscroll sees it scrolls.
        if wheel != 0.0 && max_scroll > 0.0 {
            ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        }
        // A finger drags them too, as egui's scroll areas let it, and a flick coasts on.
        // Under the lines, which take only taps: a tap still jumps to its line.
        if !single && ui.input(|i| i.has_touch_screen()) {
            let drag = ui.interact(seen, ui.scope_id().with("lyr-drag"), egui::Sense::DRAG);
            if drag.dragged() {
                wheel += ui.input(|i| i.pointer.delta().y);
                self.coast = 0.0;
            }
            if drag.drag_stopped() {
                self.coast = ui.input(|i| i.pointer.velocity().y).clamp(-6000.0, 6000.0);
            }
        }
        if !single && self.coast != 0.0 {
            let dt = ui.input(|i| i.stable_dt).min(0.1);
            wheel += self.coast * dt;
            // Slowing to a stop in about a second, like a scroll area's coast.
            self.coast *= (1.0 - 3.0 * dt).max(0.0);
            if self.coast.abs() < 20.0 || self.scroll_top - wheel <= 0.0 || self.scroll_top - wheel >= max_scroll {
                self.coast = 0.0;
            }
            animating = true;
        }
        // Not for a nudge too small to see, an autoscroll asking whether this scrolls: it's
        // taken above, and the lines stay put (centred credits past the end too).
        if wheel != 0.0 && !super::autoscroll::probing(ui.ctx()) {
            self.scroll_top = (self.scroll_top - wheel).clamp(0.0, max_scroll);
            self.user_until = f.now + if f.soft { 5.0 } else { USER_SCROLL_RESUME };
            self.scrolls.clear();
        }
        let user = f.now < self.user_until;

        // Scroll animations: per line, eased from where it was.
        self.scrolls.retain(|a| f.now - a.start < 2.0);
        animating |= !self.scrolls.is_empty();
        for s in &mut self.shifts {
            s.retain(|a| f.now - a.start < DECO_ENTRY);
            animating |= !s.is_empty();
        }

        // ---- paint
        let painter = ui.painter_at(seen);
        let origin_y = rect.top() - self.scroll_top + layout.pad_top;
        let x0 = rect.left() + cfg.pad.0;
        let line_w = rect.width() - cfg.pad.0 - cfg.pad.1;
        let atlas = ctx.fonts(|fv| fv.font_image_size());
        let ppp = ctx.pixels_per_point();
        let mut seek = None;
        let mut copied = None;
        let mut menu_open = false;
        let first_active = active.first().copied().filter(|_| active_real);
        // The latest line being sung: `active` runs ahead of the song for scrolling.
        let last_sung_now = (0..lines_n).rev().find(|&k| self.states[k].selected && t >= layout.blocks[k].start);
        let mut glow_work: Vec<GlowJob> = Vec::new();
        let mut word_scratch = std::mem::take(&mut self.word_scratch);
        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| seen.contains(*p));

        for o in &f.style.column_overlays {
            super::shell::overlay_light(&painter, rect, o, [0.0, 0.0], f.accent);
        }
        // From here on, what `fade_edges` dims: the lines, not the overlays under them.
        let first_shape = ctx.graphics(|g| g.get(painter.layer_id()).map_or(ShapeIdx(0), |l| l.next_idx()));
        let scroll_ease = if f.quick_scroll { SCROLL_EASE } else { cfg.scroll_ease };
        for (i, b) in layout.blocks.iter().enumerate() {
            let mut dy = 0.0;
            for a in &self.scrolls {
                let rel = i as isize - a.active as isize;
                let d = match cfg.scroll_curve {
                    _ if f.quick_scroll => scroll_duration(rel, a.delta),
                    Some(curve) => curve_duration(rel, a.delta, curve),
                    None => scroll_duration(rel, a.delta) + cfg.scroll_secs - 0.75,
                };
                let p = ((f.now - a.start) / d.max(0.01)).clamp(0.0, 1.0) as f32;
                dy += a.delta * (1.0 - scroll_ease.at(p));
            }
            if let Some(shifts) = self.shifts.get(i) {
                for s in shifts {
                    let p = ((f.now - s.start) / DECO_ENTRY).clamp(0.0, 1.0) as f32;
                    dy += s.delta * (1.0 - DECO_EASE.at(p));
                }
            }
            let top = origin_y + b.top + dy;
            if top > seen.bottom() + 40.0 || top + b.height < seen.top() - 40.0 {
                continue;
            }
            let block_rect = Rect::from_min_size(pos2(x0, top), vec2(line_w, b.height));
            let content = pos2(x0 + cfg.size * 0.25, top);

            if let Some((text, font)) = &b.credits {
                let focus = usize::from(credits_focused);
                let theme_a = cfg.credits_alpha[focus];
                // A theme can hide the songwriters, never Unison's credit: that dims as the default theme's.
                let a = match (theme_a < 0.0, &f.lyrics.unison) {
                    (false, _) => theme_a,
                    (true, Some(_)) => [0.2, 0.85][focus],
                    (true, None) => continue,
                };
                let a = theme::anim_song(&ctx, ("lyr-credits", f.key), a, 0.35);
                // The mini card's own ink (black on a light card); white everywhere else.
                let ink = cfg.ink.unwrap_or(Color32::WHITE);
                let color = theme::with_alpha(ink, a);
                let o = transform_origin(block_rect, b.align, content.x);
                let wrap = line_w - cfg.size * 0.5;
                let xf = Xf { origin: o, scale: cfg.scale, content };
                let mut y = cfg.padding + cfg.credits_margin;
                if !text.is_empty() && theme_a >= 0.0 {
                    let g = ctx.fonts_mut(|fv| deco_galley(fv, text.clone(), font.clone(), wrap, b.align));
                    let at_x = if b.align == Align::Center { (wrap - g.size().x).max(0.0) * 0.5 } else { 0.0 };
                    paint_galley(&painter, &g, pos2(at_x, y), &xf, color, atlas);
                    y += g.size().y + credit_gap(text, font);
                }
                if let Some(c) = &f.lyrics.unison {
                    let (parts, _) = ctx.fonts_mut(|fv| unison_credit(fv, c, font, wrap, b.align));
                    for (n, (g, at, url)) in parts.iter().enumerate() {
                        let at = pos2(at.x, y + at.y);
                        let dim = theme::with_alpha(ink, a * UNISON_DIM);
                        let r = xf.rect(Rect::from_min_size(at, g.size())).intersect(seen);
                        let Some(url) = url.as_ref().filter(|_| r.is_positive()) else {
                            paint_galley(&painter, g, at, &xf, dim, atlas);
                            continue;
                        };
                        let resp = ui.interact(r, ui.scope_id().with(("lyr-unison", f.key, n)), egui::Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, g.text()));
                        paint_galley(&painter, g, at, &xf, if resp.hovered() { color } else { dim }, atlas);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            let base = at.y + g.size().y;
                            painter.line_segment([xf.point(pos2(at.x, base)), xf.point(pos2(at.x + g.size().x, base))], egui::Stroke::new(1.0, color));
                        }
                        if resp.clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                    }
                }
                continue;
            }
            let li = b.line.unwrap();
            let hovered = pointer.is_some_and(|p| block_rect.contains(p));
            let st = self.states[i];
            let sung_now = st.selected && t >= b.start;

            // Whole-line opacity and blur by state, as the themes' `.blyrics--active` rules.
            let on = sung_now;
            if on {
                // The pill shows a line that fits it whole; a taller one scrolls through
                // its window (one row, or two with next-line preview).
                active_h = if f.own.follow && !fits(b.height) { follow_span(i).2 } else { b.height };
            }
            let (past_t, up_t) = if richsync { (&cfg.past, &cfg.upcoming) } else { (&cfg.past_lines, &cfg.upcoming_lines) };
            let is_past = match first_active {
                Some(a) => i < a,
                None => lines_n > 0 && t >= layout.blocks[0].start,
            };
            let line_timed = !richsync;
            let pre = cfg.pre_sharp > 0.0 && !on && t < b.start && t >= b.start - cfg.pre_sharp;
            // With next-line preview on, keep a clear visual hierarchy:
            // sung words (1.0) > unsung words on the current line >= 0.45 > next-line preview.
            let active_unsung = if f.own.next_line { cfg.dim_alpha.max(0.45) } else { cfg.dim_alpha };
            let target = if on {
                (if line_timed { cfg.active_op_lines } else { 1.0 }, 0.0)
            } else if self.preview == Some(i) {
                ((active_unsung * 0.55).clamp(0.20, 0.38), 0.0)
            } else if (hovered && cfg.hover_reveal) || pre {
                (1.0, 0.0)
            } else if user || (cfg.panel_reveal && pointer.is_some_and(|p| rect.contains(p))) {
                (cfg.scroll_opacity, 0.0)
            } else {
                match (first_active, last_sung_now) {
                    (Some(a), _) if i < a => ladder(past_t, a - i),
                    (_, Some(l)) if i > l => ladder(up_t, i - l),
                    (None, _) if is_past => ladder(past_t, lines_n.saturating_sub(i)),
                    // Nothing sung yet, though the view may already be scrolling to it.
                    (_, None) => ladder(up_t, i + 1),
                    _ => (1.0, 0.0),
                }
            };
            // A hovered line's opacity alone: its blur stays.
            let target = match cfg.hover_op {
                Some(o) if hovered && !on => (o, target.1),
                _ => target,
            };
            let line_s = b.dur as f32;
            let (op_t, blur_t) = if hovered && cfg.hover_reveal {
                // `:hover { transition: all 0.3s ease }`
                ((0.3, 0.0), (0.3, 0.0))
            } else {
                let timing = |x: Timing| ((line_s * x.frac + x.secs) as f64, x.delay as f64);
                // A theme may time lines turning active and turning past on their own.
                let (o, b) = if on {
                    (cfg.active_op_t, cfg.active_blur_t)
                } else if is_past {
                    (cfg.past_op_t, cfg.past_blur_t)
                } else {
                    (None, None)
                };
                match cfg.scroll_t.filter(|_| user) {
                    Some(x) => (timing(cfg.scroll_op_t.unwrap_or(x)), timing(x)),
                    None => (timing(o.unwrap_or(cfg.opacity_t)), timing(b.unwrap_or(cfg.blur_t))),
                }
            };
            let s = &mut self.states[i];
            s.opacity.set(target.0, f.now, op_t.0, op_t.1, cfg.line_ease);
            // Lit words and their fade are only drawn sharp: a line blurs once they're done.
            s.blur.set(if st.exit.is_some() { 0.0 } else { target.1 }, f.now, blur_t.0, blur_t.1, cfg.line_ease);
            animating |= s.opacity.moving(f.now) || s.blur.moving(f.now);
            let (opacity, blur) = (s.opacity.value(f.now), s.blur.value(f.now));
            let blur = match cfg.blur_from {
                Some(from) if sung_now && t < b.start + blur_t.0.max(0.01) => {
                    animating |= f.playing;
                    lerp(from, 0.0, EASE.at(((t - b.start) / blur_t.0.max(0.01)) as f32))
                }
                _ => blur,
            };
            // Fading out toward the view's edges.
            let edge_y = top + b.height * 0.5;
            let opacity = opacity
                * if cfg.edge_fade[0] > 0.0 { ((edge_y - seen.top()) / (rect.height() * cfg.edge_fade[0])).clamp(0.0, 1.0) } else { 1.0 }
                * if cfg.edge_fade[1] > 0.0 { ((seen.bottom() - edge_y) / (rect.height() * cfg.edge_fade[1])).clamp(0.0, 1.0) } else { 1.0 };
            let dim = match (cfg.reveal_dim, cfg.past_dim) {
                // The preview already has reduced opacity. Dimming unsung words again
                // would make the line nearly invisible on some themes.
                _ if self.preview == Some(i) => 1.0,
                _ if on && f.own.next_line => active_unsung,
                _ if hovered && !on && cfg.hover_dim.is_some() => cfg.hover_dim.unwrap_or(cfg.dim_alpha),
                _ if hovered && on && cfg.hover_unsung.is_some() => cfg.hover_unsung.unwrap_or(cfg.dim_alpha),
                (Some(d), _) if user || hovered || (cfg.panel_reveal && pointer.is_some_and(|p| rect.contains(p))) => d,
                (_, Some(d)) if is_past && !on => d,
                _ => cfg.dim_alpha,
            };
            let dim_tint = match cfg.past_color {
                Some(c) if is_past && !on => c,
                _ => b.colors.1,
            };
            let rest_sat = match (cfg.saturate_far, first_active) {
                (Some(far), Some(a)) => lerp(cfg.rest_saturate, far, ((a.abs_diff(i).max(1) - 1) as f32 / 3.0).min(1.0)),
                _ => cfg.rest_saturate,
            };
            let dim_tint = if rest_sat < 1.0 && !on { desaturate(dim_tint, rest_sat) } else { dim_tint };

            // Line scale: 0.95 at rest, 1 while sung (enter at its start, exit when it ends);
            // a theme's hover scale on lines not being sung.
            let mut scale = cfg.scale;
            if st.selected && t >= b.start {
                scale = lerp(cfg.scale, cfg.active_scale, cfg.scale_ease.at(((t - b.start) / cfg.scale_secs) as f32));
            } else if let Some(e) = st.exit {
                scale = lerp(cfg.active_scale, cfg.scale, cfg.scale_exit_ease.at(((f.now - e) / cfg.scale_secs) as f32));
            } else if let Some(h) = cfg.hover_scale {
                let k = theme::anim_bool(&ctx, ("lyr-hover", i), hovered, 0.3);
                scale = lerp(cfg.scale, h, EASE.at(k));
            } else if let Some(ss) = cfg.scroll_scale.filter(|_| user) {
                scale = ss;
            }
            if st.selected && t >= b.start && t < b.start + cfg.scale_secs {
                animating |= f.playing;
            }
            let origin = transform_origin(block_rect, b.align, content.x);
            // A sung line sliding away.
            let content = match (cfg.line_exit, st.exit) {
                (Some([rem, secs]), Some(e)) => content + vec2(if cfg.exit_by_side && b.align == Align::Right { -rem } else { rem } * cfg.rem() * EASE.at(((f.now - e) / secs.max(0.01) as f64) as f32), 0.0),
                _ => content,
            };
            // A line becoming active sliding in, other singers' from the other side.
            let content = match cfg.line_enter {
                Some([rem, secs]) if st.selected && t >= b.start && t < b.start + secs as f64 => {
                    animating |= f.playing;
                    let k = 1.0 - EASE.at(((t - b.start) / secs.max(0.01) as f64) as f32);
                    let side = if b.align == Align::Right { 1.0 } else { -1.0 };
                    content + vec2(side * rem * cfg.rem() * k, 0.0)
                }
                _ => content,
            };
            let xf = Xf { origin, scale, content };
            if let Some([a, r]) = cfg.hover_box {
                let k = theme::anim_bool(&ctx, ("lyr-hover-box", i), hovered && !on, 0.2);
                if k > 0.0 {
                    let radius = r * cfg.rem() / 10.0;
                    let mut boxed = block_rect.shrink2(vec2(0.0, cfg.padding * 0.4));
                    if let Some([from, secs]) = cfg.hover_box_pop {
                        let pop = theme::anim_bool_timed(&ctx, ("lyr-hover-pop", i), hovered && !on, secs);
                        boxed = Rect::from_center_size(boxed.center(), boxed.size() * lerp(from, 1.0, Bezier(0.34, 1.56, 0.64, 1.0).at(pop)));
                    }
                    painter.rect_filled(boxed, radius, theme::glass(a * k));
                    if cfg.hover_box_line > 0.0 {
                        painter.rect_stroke(boxed, radius, egui::Stroke::new(1.0, theme::glass(cfg.hover_box_line * k)), egui::StrokeKind::Inside);
                    }
                }
            }
            if on && !b.instrumental {
                let px = cfg.rem() / 10.0;
                if let Some([a, bleed]) = cfg.aura {
                    let whole = block_rect.expand2(vec2(bleed * px, bleed * 0.4 * px));
                    if cfg.aura_colors.is_empty() {
                        painter.add(aura_mesh(whole, theme::with_alpha(cfg.active, a * opacity)));
                    } else {
                        // Soft pools of each colour, overlapping along the line.
                        let n = cfg.aura_colors.len() as f32;
                        for (k, c) in cfg.aura_colors.iter().enumerate() {
                            let w = whole.width() * 1.5 / n;
                            let x = whole.left() + whole.width() * k as f32 / n - whole.width() * 0.1;
                            painter.add(aura_mesh(Rect::from_min_size(pos2(x, whole.top()), vec2(w, whole.height())), theme::with_alpha(*c, a * opacity)));
                        }
                    }
                }
                if let Some([w, h, a, left]) = cfg.marker {
                    paint_marker(&painter, &cfg, pos2(block_rect.left() - left * px, block_rect.center().y), vec2(w, h) * px, a * opacity, b.align == Align::Right);
                }
            } else if hovered && cfg.marker_hover > 0.0 && !b.instrumental
                && let Some([w, h, _, left]) = cfg.marker
            {
                let px = cfg.rem() / 10.0;
                paint_marker(&painter, &cfg, pos2(block_rect.left() - left * px, block_rect.center().y), vec2(w, h) * px, cfg.marker_hover * opacity, b.align == Align::Right);
            }
            // The whole line's own glow, under its words; a soft copy of the line, made once.
            let line_glow = if hovered && cfg.hover_glow.is_some() && (on || !cfg.hover_glow_sung) { cfg.hover_glow } else if on { cfg.active_glow } else { None };
            // Fading out once the line stops glowing, so it's asked for on those frames too. A glow
            // only the pointer lit follows Animation speed, out as well as in; a sung line's keeps the song's pace.
            let k = if cfg.active_glow.is_some() || cfg.hover_glow.is_some() {
                let pointer_lit = ctx.data_mut(|d| {
                    let lit = d.get_temp_mut_or(egui::Id::unique(("lyr-line-glow-pointer", i)), false);
                    if line_glow.is_some() {
                        *lit = !on;
                    }
                    *lit
                });
                let (id, lit) = (("lyr-line-glow", i), line_glow.is_some());
                if pointer_lit { theme::anim_bool(&ctx, id, lit, 0.3) } else { theme::anim_bool_song(&ctx, id, lit, 0.3) }
            } else {
                0.0
            };
            if let Some([radius, a]) = line_glow.or(cfg.active_glow).or(cfg.hover_glow).filter(|_| k > 0.0 && !b.instrumental && blur <= 0.05) {
                let colors: &[Color32] = if (on || line_glow.is_none()) && !cfg.active_glow_colors.is_empty() { &cfg.active_glow_colors } else { std::slice::from_ref(&cfg.glow) };
                for (ci, c) in colors.iter().enumerate() {
                    let r = ((radius * cfg.rem() / 10.0 * (1.0 + ci as f32) * 4.0).round() / 4.0).max(1.0);
                    let key = (hash((image_key, ppp.to_bits())) ^ 0x6c69_6e65, i * 8 + ci);
                    // The line's words are only gathered when its image has to be made.
                    let made = self.glow.cached_line(&ctx, key, r, scale).or_else(|| {
                        let words: Vec<(&Word, f32)> = b.words.iter().map(|w| (w, 1.0)).collect();
                        self.glow.blurred_line(&ctx, key, r, &words, &[], &[], scale, atlas, ppp)
                    });
                    if let Some((tex, rr, uv)) = made {
                        let to = xf.rect(rr);
                        let snapped = (to.min.to_vec2() * ppp).round() / ppp;
                        painter.image(tex, to.translate(snapped - to.min.to_vec2()), uv, theme::with_alpha(*c, a * k * opacity / colors.len() as f32 * 2.0));
                    }
                }
            }

            if b.instrumental {
                let em = cfg.inst_em();
                // The note's middle is 1/3 em from the edge (see `paint_instrumental`).
                let inset = if cfg.instrumental == Instrumental::Note { em / 3.0 } else { em * 0.5 };
                let ix = match b.align {
                    Align::Left => inset,
                    Align::Right => line_w - cfg.size * 0.5 - inset,
                    Align::Center => (line_w - cfg.size * 0.5) * 0.5,
                };
                let at = pos2(ix, cfg.padding + cfg.line_h() * 0.5);
                if let Some(a) = cfg.inst_chip {
                    let c = xf.point(at);
                    if let Some(g) = f.glass_chip {
                        let side = em * 1.9 * scale;
                        crate::shader::frost(&painter, Rect::from_center_size(c, Vec2::splat(side)), crate::shader::Frost { look: g, radius: side / 2.0, opacity, fade: 0.0 });
                    }
                    painter.circle_filled(c, em * 0.95 * scale, theme::glass(a * opacity));
                    painter.circle_stroke(c, em * 0.95 * scale, egui::Stroke::new(1.0, theme::glass(a * opacity)));
                }
                // Breathing, about its own middle.
                let bxf = match cfg.breathe.filter(|_| on) {
                    Some([lo, hi, secs]) => {
                        animating |= f.playing;
                        let k = lerp(lo, hi, 0.5 - 0.5 * (f.now as f32 * std::f32::consts::TAU / secs.max(0.1)).cos());
                        let c = xf.point(at);
                        Xf { origin: pos2(c.x + (xf.origin.x - c.x) * k, c.y + (xf.origin.y - c.y) * k), scale: scale * k, content }
                    }
                    None => xf,
                };
                animating |= paint_instrumental(&painter, &mut self.glow, &ctx, &cfg, b, &bxf, t, f.now, st, dim * opacity, line_w - cfg.size * 0.5, blur) && (f.playing || st.exit.is_some());
            } else {
                // A line being sung comes in sharp over its blurred copy as that clears: the copy
                // can't show words lit, and they'd all turn up at once when the blur ran out.
                let sharp = if blur <= 0.05 {
                    1.0
                } else if on {
                    // Against the most it can have been blurred by: as the next line, the last one, or the theme's own start.
                    let from = [cfg.blur_from, up_t.first().map(|u| u[1]), past_t.first().map(|u| u[1])].into_iter().flatten().fold(0.05, f32::max);
                    1.0 - (blur / from).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if blur > 0.05 {
                    // `filter: blur()` on the whole line: its text, romanization and translation.
                    let r = (blur * 4.0).round() / 4.0;
                    // Shown from here without an entrance when the line goes sharp.
                    for d in &b.decos {
                        self.deco_born.entry(d.id).or_insert(f.now - 10.0);
                    }
                    // What the image shows besides the radius and scale `blurred_line` checks: the
                    // line's wrap and text size, and the alpha baked into it, in steps.
                    let line_key = hash((image_key, ((dim * 64.0).round() / 64.0).to_bits(), ppp.to_bits()));
                    // One picture, tinted like the line, and one more for each part a theme has
                    // given a colour of its own. Those hold none of the words, so none of the
                    // alpha baked in with them: they're kept as that changes.
                    for (layer, own) in cfg.blur_layers(&b.decos) {
                        let whole = layer == Layer::Line;
                        let key = (if whole { line_key } else { hash((image_key, ppp.to_bits(), layer)) }, i);
                        // What goes in the image is only gathered when it has to be made.
                        let made = self.glow.cached_line(&ctx, key, r, scale).or_else(|| {
                            let deco_words: Vec<(&Word, f32)> = b
                                .decos
                                .iter()
                                .filter(|_| whole)
                                .flat_map(|d| match &d.body {
                                    DecoBody::Timed { words, .. } => words.iter().map(|w| (w, dim)).collect::<Vec<_>>(),
                                    DecoBody::Text(..) => vec![],
                                })
                                .collect();
                            let texts: Vec<(Arc<Galley>, Pos2, f32)> = b
                                .decos
                                .iter()
                                .filter(|d| cfg.text_layer(d.roman) == layer)
                                .filter_map(|d| match &d.body {
                                    DecoBody::Text(text, font) => {
                                        let g = ctx.fonts_mut(|fv| deco_galley(fv, text.clone(), font.clone(), d.wrap, b.align));
                                        Some((g, d.rect.min + d.inset, if d.roman { cfg.roman.1 } else { cfg.trans.1 }))
                                    }
                                    DecoBody::Timed { .. } => None,
                                })
                                .collect();
                            let words: Vec<(&Word, f32)> = b.words.iter().filter(|_| whole).map(|w| (w, if w.bg { dim * cfg.bg_alpha } else { dim })).chain(deco_words).collect();
                            // The romanization pill is part of the line, so it's blurred with it.
                            let alphas = cfg.pill_alphas(layer);
                            let pills: Vec<(Rect, f32, [f32; 2])> = b.decos.iter().filter(|d| d.pill && alphas != [0.0, 0.0]).map(|d| (d.rect, d.radius, alphas)).collect();
                            self.glow.blurred_line(&ctx, key, r, &words, &texts, &pills, scale, atlas, ppp)
                        });
                        if let Some((tex, rr, uv)) = made {
                            // Rendered at the line's scale; snapped so it lands 1:1 on screen pixels.
                            let to = xf.rect(rr);
                            let snapped = (to.min.to_vec2() * ppp).round() / ppp;
                            painter.image(tex, to.translate(snapped - to.min.to_vec2()), uv, theme::with_alpha(own.unwrap_or(dim_tint), opacity * (1.0 - sharp)));
                        }
                    }
                    animating |= st.exit.is_some();
                }
                if sharp > 0.0 {
                    let opacity = opacity * sharp;
                    let mut lit = LitState::new(&cfg, st, t, f.now, sung_now || st.selected, b.start);
                    // A line the pill shows whole keeps its sung rows lit, as any other view does.
                    lit.rows &= !fits(b.height);
                    if let Some(c) = f.lyrics.lines[li].agent.as_deref().and_then(|a| a.strip_prefix('v')?.parse::<usize>().ok()).and_then(|n| cfg.agent_glow.get(n.checked_sub(1)?)) {
                        lit.glow = *c;
                    }
                    let tints = (b.colors.0, dim_tint);
                    let clip_preview = self.preview == Some(i) && preview_clipped;
                    let row_limit = clip_preview.then(|| {
                        let first_y = b.words.iter().filter(|w| !w.bg).map(|w| w.pos.y).fold(f32::INFINITY, f32::min);
                        if first_y.is_finite() { first_y + 0.5 } else { f32::INFINITY }
                    });
                    paint_words(&painter, &ctx, &cfg, &b.words, &b.groups, &xf, &lit, dim, opacity, tints, atlas, &mut glow_work, &mut word_scratch, (f.key, i, 0), row_limit);
                    for (k, d) in b.decos.iter().enumerate() {
                        if clip_preview {
                            continue;
                        }
                        let born = *self.deco_born.entry(d.id).or_insert(f.now);
                        let enter = ((f.now - born) / DECO_ENTRY).clamp(0.0, 1.0) as f32;
                        let e = DECO_EASE.at(enter);
                        if enter < 1.0 {
                            animating = true;
                        }
                        // `blyrics-decoration-in`: fades in from 0.4em above.
                        let font_size = match &d.body {
                            DecoBody::Text(_, f) => f.size,
                            DecoBody::Timed { words, .. } => words.first().map_or(cfg.deco_unit(true) * ROMAN_REM, |w| w.font.size),
                        };
                        let dxf = Xf { content: xf.content + vec2(0.0, -0.4 * font_size * (1.0 - e)), ..xf };
                        // Unsung words' alpha hides a decoration only on lines not being sung.
                        let a = e * opacity * if on { 1.0 } else { (dim / 0.05).min(1.0) };
                        if d.pill {
                            let r = dxf.rect(d.rect);
                            let radius = (d.radius * scale).min(255.0) as u8;
                            let (fill, line) = (cfg.pill_fill, cfg.pill_line);
                            painter.rect(r, radius, theme::with_alpha(fill.0, fill.1 * a), egui::Stroke::new(1.0, theme::with_alpha(line.0, line.1 * a)), egui::StrokeKind::Inside);
                        }
                        match &d.body {
                            DecoBody::Timed { words, groups } => {
                                paint_words(&painter, &ctx, &cfg, words, groups, &dxf, &lit, dim, a, tints, atlas, &mut glow_work, &mut word_scratch, (f.key, i, k as u32 + 1), None);
                            }
                            DecoBody::Text(text, font) => {
                                let g = ctx.fonts_mut(|fv| deco_galley(fv, text.clone(), font.clone(), d.wrap, b.align));
                                // `--blyrics-translated-color`, or the theme's own; the mini card's ink
                                // when it has one. Drawn through the line's transform at the one
                                // laid-out size.
                                let (colour, alpha, _) = if d.roman { cfg.roman } else { cfg.trans };
                                paint_galley(&painter, &g, d.rect.min + d.inset, &dxf, theme::with_alpha(colour, alpha * a), atlas);
                            }
                        }
                    }
                    animating |= lit.animating(b, t) && (f.playing || lit.exit.is_some());
                }
            }

            // Click a line to seek to it (the extension seeks to the line's time).
            let hit = block_rect.intersect(seen);
            if hit.is_positive() {
                let resp = ui.interact(hit, ui.scope_id().with(("lyr-line", f.key, i)), egui::Sense::click());
                if resp.clicked() && f.lyrics.sync != Sync::None {
                    seek = Some(f.lyrics.lines[li].start as f64 / 1000.0);
                }
                if f.copy_menu {
                    copied = copy_menu(&resp, f.lyrics, li).or(copied);
                    menu_open |= egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }
        // Once the last line is sung, the credits block is what the one-line mini views
        // should open to: otherwise the songwriters and Unison credit are clipped.
        if credits_focused && let Some(c) = credits {
            active_h = layout.blocks[c].height;
        }
        // Glows (drop-shadows of the lit text) were queued while painting; draw them under
        // the lit text they belong to by inserting at the recorded positions.
        self.glow.finish(&ctx, &painter, glow_work, atlas, ppp);
        fade_edges(&ctx, painter.layer_id(), first_shape, seen, cfg.size);
        self.word_scratch = word_scratch;
        self.active_scratch = active;
        self.menu_open = menu_open;
        let active_h = shown.map_or(active_h, |(_, _, height, _)| height);
        Out { seek, animating, user_scrolling: user, active_h, copied }
    }

    fn relayout(&mut self, ui: &mut egui::Ui, cfg: &Cfg, f: &Frame, key: u64, rect: Rect) {
        let width = rect.width() - cfg.pad.0 - cfg.pad.1;
        let lyrics = f.lyrics;
        let mut blocks: Vec<Block> = ui.ctx().fonts_mut(|fonts| {
            lyrics
                .lines
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let agent = if l.instrumental { nearest_agent(lyrics, i) } else { l.agent.clone() };
                    let roman = f.roman.get(i).copied().flatten();
                    let trans = f.trans.get(i).copied().flatten();
                    if let Some(main) = main_line(l, roman, f.roman_only) {
                        build_block(fonts, cfg, &main, i, width, None, trans, agent.as_deref(), true)
                    } else {
                        build_block(fonts, cfg, l, i, width, roman, trans, agent.as_deref(), false)
                    }
                })
                .collect()
        });
        if !lyrics.songwriters.is_empty() || lyrics.unison.is_some() {
            let names = &lyrics.songwriters;
            let text = match names.len() {
                0 => String::new(),
                1 => crate::tr!("player-lyrics-written-by", name = names[0].as_str()),
                n => crate::tr!("player-lyrics-written-by-several", names = names[..n - 1].join(", "), last = names[n - 1].as_str()),
            };
            let font = theme::weighted(cfg.credits_weight, (cfg.size * 0.4).max(12.0));
            let wrap = width - cfg.size * 0.5;
            let h = ui.ctx().fonts_mut(|fv| {
                let writers = if text.is_empty() { 0.0 } else { deco_galley(fv, text.clone(), font.clone(), wrap, Align::Left).size().y };
                writers + lyrics.unison.as_ref().map_or(0.0, |c| credit_gap(&text, &font) + unison_credit(fv, c, &font, wrap, Align::Left).1)
            }) + cfg.credits_margin;
            blocks.push(Block {
                line: None,
                start: 0.0,
                dur: 0.0,
                instrumental: false,
                align: if cfg.centered || cfg.credits_center { Align::Center } else { Align::Left },
                colors: (cfg.active, Color32::WHITE),
                top: 0.0,
                height: h + cfg.padding * 2.0,
                words: vec![],
                groups: vec![],
                decos: vec![],
                credits: Some((text, font)),
            });
        }
        let mut y = 0.0;
        for b in &mut blocks {
            b.top = y;
            y += b.height;
        }
        let view_h = rect.height();
        // `computeScrollPadding`
        let first_h = blocks.first().map_or(0.0, |b| b.height);
        let pad_top = (view_h * cfg.target_ratio - first_h / 2.0).max(cfg.padding_top);
        let last_centre = blocks.iter().rev().find(|b| b.line.is_some()).map(|b| b.top + b.height / 2.0);
        let last_h = blocks.iter().rev().find(|b| b.line.is_some()).map_or(0.0, |b| b.height);
        let content = y;
        let trailing = blocks.last().filter(|b| b.credits.is_some()).map_or(0.0, |b| b.height) + last_h / 2.0;
        let want = last_centre.map_or(view_h, |c| c + view_h * (1.0 - cfg.target_ratio));
        let pad_bottom = (want - content).max(view_h - content).max(view_h * (1.0 - cfg.target_ratio) - trailing).max(0.0);
        let richsync = lyrics.sync == Sync::Word;
        let same_song = self.layout.as_ref().is_some_and(|l| l.blocks.len() == blocks.len() && self.states.len() == blocks.len() && l.richsync == richsync && same_lines(l, &blocks));
        if same_song {
            // Decorations arrived (or the window resized): lines slide to their new places,
            // and the view scrolls again to the current line, wherever that now is.
            self.last_scroll.clear();
            let old = self.layout.as_ref().unwrap();
            let now = ui.input(|i| i.time);
            self.shifts.resize_with(blocks.len(), Vec::new);
            for (i, b) in blocks.iter().enumerate() {
                let delta = (old.pad_top + old.blocks[i].top) - (pad_top + b.top);
                if delta.abs() > 0.5 && (old.width - width).abs() < 1.0 {
                    self.shifts[i].push(Shift { start: now, delta });
                }
            }
        } else {
            let glow = std::mem::take(&mut self.glow);
            *self = Self { glow, ..Default::default() };
            self.states = vec![LineState::default(); blocks.len()];
            self.shifts = vec![Vec::new(); blocks.len()];
        }
        self.layout = Some(Layout { key, width, blocks, pad_top, content_h: pad_top + content + pad_bottom, richsync });
    }
}

fn same_lines(l: &Layout, blocks: &[Block]) -> bool {
    l.blocks.iter().zip(blocks).all(|(a, b)| a.line == b.line && a.start == b.start && a.words.len() == b.words.len())
}

/// `findNearestAgent`: an instrumental break takes the side of the singer nearest it.
fn nearest_agent(l: &Lyrics, i: usize) -> Option<String> {
    l.lines[i + 1..].iter().chain(l.lines[..i].iter().rev()).find(|x| !x.instrumental && x.agent.is_some()).and_then(|x| x.agent.clone())
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Duration of one line's part in a scroll, by its distance from the active line
/// (`LINE_SCROLL_AFTER_FUNCTION` and the `above` variant).
/// Whether a line sits on the side the scroll is coming from.
fn is_above(rel: isize, delta: f32) -> bool {
    let up = delta < 0.0;
    (rel < 0 && !up) || (rel > 0 && up)
}

/// A theme's `scroll_curve`: seconds for a line `rel` lines from the sung one.
fn curve_duration(rel: isize, delta: f32, [above, above_log, below, below_log, below_step]: [f32; 5]) -> f64 {
    let i = rel.unsigned_abs() as f64;
    let log = (i + 1.0).ln();
    (if is_above(rel, delta) { above as f64 + log * above_log as f64 } else { below as f64 + log * below_log as f64 + i * below_step as f64 }) / 1000.0
}

fn scroll_duration(rel: isize, delta: f32) -> f64 {
    let above = is_above(rel, delta);
    let i = rel.unsigned_abs() as f64;
    if above { (750.0 + i.min(6.0) * 20.0) / 1000.0 } else { (750.0 + (i + 2.0).ln() * 80.0 + (i + 1.0) * 20.0) / 1000.0 }
}

fn transform_origin(block: Rect, align: Align, content_left: f32) -> Pos2 {
    match align {
        Align::Left => pos2(block.left(), block.center().y),
        Align::Right => pos2(block.right(), block.center().y),
        Align::Center => pos2(block.center().x.max(content_left), block.center().y),
    }
}

/// The line's transform: content-relative positions → screen, scaled about `origin`.
#[derive(Clone, Copy)]
struct Xf {
    origin: Pos2,
    scale: f32,
    content: Pos2,
}

impl Xf {
    fn point(&self, p: Pos2) -> Pos2 {
        let s = self.content + p.to_vec2();
        self.origin + (s - self.origin) * self.scale
    }
    fn rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.point(r.min), self.point(r.max))
    }
}

/// Lines fade out over the top and bottom edges of the view instead of being cut off there.
fn fade_edges(ctx: &egui::Context, layer: egui::LayerId, from: ShapeIdx, rect: Rect, size: f32) {
    let zone = (size * 1.6).min(rect.height() * 0.15).max(1.0);
    let edge = EdgeFade { axis: 1, range: [rect.top(), rect.bottom()], zones: [zone; 2], band: 2.0 };
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        for i in from.0..list.next_idx().0 {
            list.mutate_shape(ShapeIdx(i), |c| fade_shape(&edge, &mut c.shape));
        }
    });
}

fn fade_shape(edge: &EdgeFade, shape: &mut Shape) {
    match shape {
        Shape::Mesh(m) => {
            let (top, bottom) = (edge.range[0] + edge.zones[0], edge.range[1] - edge.zones[1]);
            if m.vertices.iter().any(|v| v.pos.y < top || v.pos.y > bottom) {
                *m = Arc::new(edge.mesh(m));
            }
        }
        Shape::Rect(r) => {
            let f = edge.k(r.rect.center().y);
            r.fill = r.fill.gamma_multiply(f);
            r.stroke.color = r.stroke.color.gamma_multiply(f);
        }
        Shape::Text(t) => t.opacity_factor *= edge.k(t.pos.y + t.galley.size().y / 2.0),
        Shape::Vec(v) => v.iter_mut().for_each(|s| fade_shape(edge, s)),
        _ => {}
    }
}

/// A laid-out galley drawn through a line transform, as glyph quads on the font texture.
fn paint_galley(painter: &egui::Painter, g: &Galley, at: Pos2, xf: &Xf, color: Color32, atlas: [usize; 2]) {
    let mut mesh = Mesh::with_texture(TextureId::default());
    let none: [f32; 0] = [];
    for row in &g.rows {
        for gl in &row.row.glyphs {
            let uv = gl.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let r = Rect::from_min_size(at + row.pos.to_vec2() + gl.pos.to_vec2() + uv.offset, uv.size);
            let uvr = Rect::from_min_max(
                pos2(uv.min[0] as f32 / atlas[0] as f32, uv.min[1] as f32 / atlas[1] as f32),
                pos2(uv.max[0] as f32 / atlas[0] as f32, uv.max[1] as f32 / atlas[1] as f32),
            );
            push_quad(&mut mesh, xf.rect(r), uvr, color, |_| 1.0, &none);
        }
    }
    painter.add(Shape::mesh(mesh));
}

// ------------------------------------------------------------------ words

/// Where a line's highlight animations are this frame.
struct LitState {
    /// Line still running its animations (song time drives them).
    live: bool,
    /// Exit: wall time since it started, and the song time it happened at.
    exit: Option<(f32, f64)>,
    t: f64,
    /// When the line starts, song time.
    line_start: f64,
    fill: Fill,
    /// This line's glow colour.
    glow: Color32,
    /// Only the row being sung lights: the pill, paging through a line taller than it.
    rows: bool,
}

impl LitState {
    fn new(cfg: &Cfg, st: LineState, t: f64, now: f64, live: bool, line_start: f64) -> Self {
        Self { live: live && st.exit.is_none(), exit: st.exit.map(|e| ((now - e) as f32, st.exit_t)), t, line_start, fill: cfg.fill, glow: cfg.glow, rows: cfg.active_row }
    }

    fn animating(&self, b: &Block, t: f64) -> bool {
        if self.exit.is_some() {
            return true;
        }
        self.live && b.words.iter().any(|w| t >= w.start - 0.5 && t < w.start + w.dur.max(0.0) * SWIPE_DURATION + GLOW_MIN.max(w.dur * GLOW_RATIO) + 1.0)
    }
}

/// What a word looks like this frame.
struct WordLook {
    /// Lit layer opacity.
    opacity: f32,
    /// Gradient start/end, as fractions of the word (or letter-index space).
    start: f32,
    end: f32,
    /// Glow radius in points (0 = none).
    glow: f32,
    /// Alpha of this word's `--blyrics-glow-color`.
    glow_alpha: f32,
}

/// The words that say which row of its line is being sung: its own, and the background vocals
/// from its last word on. Ones sung over the line would have the view jump back and forth.
fn row_words(words: &[Word]) -> impl Iterator<Item = &Word> {
    let last = words.iter().filter(|w| !w.line_synced && !w.bg).map(|w| w.start).fold(f64::NEG_INFINITY, f64::max);
    words.iter().filter(move |w| !w.line_synced && (!w.bg || w.start >= last))
}

fn word_look(w: &Word, lit: &LitState, cfg: &Cfg) -> WordLook {
    let glow_alpha = if w.long { cfg.long_glow_alpha } else { cfg.glow_alpha };
    let none = WordLook { opacity: 0.0, start: SWIPE_START.0, end: SWIPE_END.0, glow: 0.0, glow_alpha };
    let full = |opacity: f32| WordLook { opacity, start: SWIPE_START.1, end: SWIPE_END.1, glow: 0.0, glow_alpha };
    if let Some((since, exit_t)) = lit.exit {
        // Words already sung fade back over 0.5 s; the rest were reset.
        if exit_t < w.start {
            return none;
        }
        let end = cfg.sung_fade.map_or(0.0, |f| f[0]);
        let p = ((since as f64 - cfg.exit_fade.1).max(0.0) / cfg.exit_fade.0) as f32;
        let mut look = full(lerp(1.0, end, EASE.at(p)).min(1.0));
        // The glow running out instead of stopping with the line.
        if cfg.glow_fade > 0.0 && glow_alpha >= GLOW_INVISIBLE {
            let gone = (exit_t - w.start) + since as f64;
            look.glow = glow_radius(gone, (w.dur.max(0.0) * cfg.glow_ratio).max(cfg.glow_min).min(cfg.glow_fade + (exit_t - w.start)), cfg.glow_rem * cfg.rem(), cfg.glow_ease);
        }
        return look;
    }
    if !lit.live {
        return none;
    }
    // The whole line lights at once, whatever its words' timing.
    let e = lit.t - if lit.fill == Fill::Line { lit.line_start } else { w.start };
    if e < 0.0 {
        return none;
    }
    // `resolveLineGlowSuppression`: a glow colour too faint to see isn't animated at all.
    let glow_rem = if glow_alpha < GLOW_INVISIBLE { 0.0 } else if w.letters && cfg.wave.glow_rem > 0.0 { cfg.wave.glow_rem * cfg.rem() } else { cfg.glow_rem * cfg.rem() };
    // Sung words settling to their resting alpha.
    let rest = |look: WordLook| match cfg.sung_fade {
        Some([alpha, secs]) if e > w.dur.max(0.0) => WordLook { opacity: lerp(look.opacity, alpha, EASE.at(((e - w.dur.max(0.0)) / secs.max(0.01) as f64) as f32)), ..look },
        _ => look,
    };
    // Background vocals dimming once they've been sung.
    let rest = |look: WordLook| match cfg.bg_sung.filter(|_| w.bg && e > w.dur.max(0.0)) {
        Some(alpha) => WordLook { opacity: lerp(look.opacity, alpha, EASE.at(((e - w.dur.max(0.0)) / 0.3) as f32)), ..rest(look) },
        None => rest(look),
    };
    // Background vocals held back while they're being sung.
    let rest = |look: WordLook| match cfg.bg_lit.filter(|_| w.bg && e <= w.dur.max(0.0)) {
        Some(alpha) => {
            let r = rest(look);
            WordLook { opacity: r.opacity * alpha, ..r }
        }
        None => rest(look),
    };
    // Coming up from faint as the word's bump starts.
    let rest = |look: WordLook| match cfg.bounce.filter(|b| b.from_alpha > 0.0) {
        Some(b) => {
            let k = EASE.at((e / bounce_secs(&b, w) as f64) as f32);
            let r = rest(look);
            WordLook { opacity: r.opacity * lerp(b.from_alpha, 1.0, k), ..r }
        }
        None => rest(look),
    };
    rest(match lit.fill {
        Fill::Line | Fill::Word => {
            // Word: a colour flip with a short transition (`data-word-state`);
            // Line: the line-synced fade.
            let d = if lit.fill == Fill::Word { 0.18 } else { cfg.line_fade };
            let p = EASE.at((e / d) as f32);
            WordLook { glow: glow_radius(e, cfg.glow_min, glow_rem, cfg.glow_ease), ..full(p) }
        }
        Fill::Sweep if w.line_synced => {
            let p = EASE.at((e / cfg.line_fade) as f32);
            WordLook { glow: glow_radius(e, cfg.glow_min, glow_rem, cfg.glow_ease), ..full(p) }
        }
        Fill::Sweep => {
            let d = w.dur.max(0.0);
            let sd = d * cfg.sweep_ratio;
            let p = if sd <= 0.0 { 1.0 } else { ((e + d * cfg.sweep_lead) / sd).clamp(0.0, 1.0) as f32 };
            WordLook {
                opacity: 1.0,
                start: lerp(SWIPE_START.0, cfg.sweep_end.0, p),
                end: match cfg.sweep_soft {
                    Some(soft) => lerp(SWIPE_START.0, cfg.sweep_end.0, p) + soft,
                    None => lerp(SWIPE_END.0, cfg.sweep_end.1, p),
                },
                glow: glow_radius(e, (d * cfg.glow_ratio).max(cfg.glow_min), glow_rem, cfg.glow_ease),
                glow_alpha,
            }
        }
    })
}

/// `drop-shadow` radius: 0.8rem → 0 with `ease`, then gone.
fn glow_radius(e: f64, dur: f64, from: f32, ease: Bezier) -> f32 {
    if e < 0.0 || e >= dur {
        return 0.0;
    }
    from * (1.0 - ease.at((e / dur) as f32))
}

/// A word's bump lasts this long.
fn bounce_secs(b: &WordBounce, w: &Word) -> f32 {
    b.secs + w.dur.max(0.0) as f32 * b.dur_ratio
}

/// Colour in `c` against grey.
fn desaturate(c: Color32, k: f32) -> Color32 {
    let gray = (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) as u8;
    theme::lerp_color(Color32::from_rgba_premultiplied(gray, gray, gray, c.a()), c, k)
}

/// The bar beside the sung line, in the theme's colours.
fn paint_marker(painter: &egui::Painter, cfg: &Cfg, center: Pos2, size: Vec2, alpha: f32, other_singer: bool) {
    let bar = Rect::from_center_size(center, size);
    let colors = if other_singer && !cfg.marker_alt.is_empty() { &cfg.marker_alt } else { &cfg.marker_colors };
    if colors.len() < 2 {
        let c = colors.first().copied().unwrap_or(cfg.active);
        painter.rect_filled(bar, size.x / 2.0, theme::with_alpha(c, alpha));
        return;
    }
    let n = colors.len() - 1;
    for i in 0..n {
        let top = bar.top() + bar.height() * i as f32 / n as f32;
        let bottom = bar.top() + bar.height() * (i + 1) as f32 / n as f32;
        super::shell::vgradient(painter, Rect::from_x_y_ranges(bar.x_range(), top..=bottom), theme::with_alpha(colors[i], alpha), theme::with_alpha(colors[i + 1], alpha));
    }
}

/// `planLetterWave` on the default swipe ramp: (delay, duration) per letter, seconds.
fn letter_waves(n: usize, d: f64, float: f64) -> Vec<(f64, f64)> {
    let sd = d * SWIPE_DURATION;
    let lead = d * SWIPE_LEAD;
    let rise = float * LETTER_WAVE_CREST as f64;
    (0..n)
        .map(|i| {
            if sd <= 0.0 {
                return (0.0, float);
            }
            let (sf, st) = (SWIPE_START.0 as f64, SWIPE_START.1 as f64);
            let (ef, et) = (SWIPE_END.0 as f64, SWIPE_END.1 as f64);
            let begin = (sd * (i as f64 / n as f64 - ef) / (et - ef)).clamp(0.0, sd);
            let finish = (sd * ((i + 1) as f64 / n as f64 - sf) / (st - sf)).clamp(0.0, sd);
            let dur = (finish - begin).max(0.001);
            let touched = begin - lead;
            let lit = touched + dur;
            if lit - rise > touched { (touched, (lit - touched) / LETTER_WAVE_CREST as f64) } else { (lit - rise, float) }
        })
        .collect()
}

/// A letter's float this frame: (lift in em, scale).
fn letter_float(e: f64, wave: (f64, f64), long: bool, cfg: &Cfg) -> (f32, f32) {
    let p = (e - wave.0) / wave.1;
    if p < 0.0 {
        return (0.0, cfg.wave.rest_scale);
    }
    let p = p.min(1.0) as f32;
    let peak = if long { cfg.wave.emphasis } else { 1.0 };
    if p < LETTER_WAVE_CREST {
        let k = EASE_IN_OUT.at(p / LETTER_WAVE_CREST);
        (cfg.wave.crest * k, lerp(cfg.wave.rest_scale, peak, k))
    } else {
        let k = EASE_OUT.at((p - LETTER_WAVE_CREST) / (1.0 - LETTER_WAVE_CREST));
        (lerp(cfg.wave.crest, cfg.wave.settle, k), lerp(peak, 1.0, k))
    }
}

/// The group's sideways pop: (translateX in em, scaleX).
fn wobble(e: f64, secs: f64) -> (f32, f32) {
    if !(0.0..secs).contains(&e) {
        return (0.0, 1.0);
    }
    let p = EASE.at((e / secs) as f32);
    let peak = (0.05, 1.025);
    if p < 0.125 {
        let k = p / 0.125;
        (peak.0 * k, lerp(1.0, peak.1, k))
    } else if p < 0.75 {
        let k = EASE_IN_OUT.at((p - 0.125) / 0.625);
        (lerp(peak.0, 0.0, k), lerp(peak.1, 1.0, k))
    } else {
        (0.0, 1.0)
    }
}

/// A word's bump this frame: (lift in em, scale).
fn word_bounce(e: f64, b: &WordBounce, secs: f32) -> (f32, f32) {
    if e < 0.0 {
        return (0.0, 1.0);
    }
    let p = (e / secs.max(0.01) as f64).min(1.0) as f32;
    if p >= 1.0 {
        return (b.settle, 1.0);
    }
    // Up and back; a spring passes its resting point once on the way down.
    let shape = if b.spring { (p * std::f32::consts::PI * 1.5).sin() * (1.0 - p) * 1.4 } else { (p * std::f32::consts::PI).sin() };
    (b.settle * p + b.lift * shape, lerp(1.0, b.scale.max(0.1), shape.max(0.0)))
}

/// One glyph of a word, positioned for this frame.
struct GlyphQuad {
    rect: Rect,
    uv: Rect,
    /// Letter index and count, for the letter-space gradient.
    letter: usize,
    letters: usize,
}

type WordWobble = (f32, f32, f32);
type WordScratch = (Vec<GlyphQuad>, Option<WordWobble>);

/// A word's glyphs this frame, in content coordinates (before the line transform):
/// letter floats applied, then the group's wobble. Laid out once, at the font's size,
/// and scaled with the line: a second size would put a second copy of every glyph in
/// the shared font atlas, which only ever grows.
fn word_glyphs(ctx: &egui::Context, w: &Word, lit: &LitState, cfg: &Cfg, wob: Option<(f32, f32, f32)>, atlas: [usize; 2], out: &mut Vec<GlyphQuad>) {
    let g = w.galley(ctx);
    let n: usize = g.rows.iter().map(|r| r.row.glyphs.len()).sum();
    // From the line's start: until then its letters aren't at their resting scale yet.
    let waves = if w.letters && lit.live && lit.exit.is_none() && lit.t >= lit.line_start { Some(letter_waves(n, w.dur.max(0.0), cfg.wave.secs as f64)) } else { None };
    let e = lit.t - w.start;
    let em = w.font.size;
    // Resting low until sung, then gliding up.
    let rise_secs = cfg.rise_secs + w.dur.max(0.0) * cfg.rise_ratio;
    let rise = if (cfg.rise_px > 0.0 || cfg.rest_em != 0.0) && !w.line_synced { (cfg.rise_px + cfg.rest_em * em) * (1.0 - EASE.at((e.max(0.0) / rise_secs) as f32)) } else { 0.0 };
    // Resting a little small until sung.
    let rest = if cfg.word_rest_scale < 1.0 && !w.line_synced { lerp(cfg.word_rest_scale, 1.0, EASE.at((e.max(0.0) / cfg.rise_secs) as f32)) } else { 1.0 };
    let bounce = cfg.bounce.filter(|_| lit.live && lit.exit.is_none() && !w.line_synced).map(|b| (word_bounce(e, &b, bounce_secs(&b, w)), b.side_em * ((e as f32 / bounce_secs(&b, w).max(0.01)).clamp(0.0, 1.0) * std::f32::consts::PI).sin()));
    out.clear();
    out.reserve(n);
    let mut k = 0;
    for row in &g.rows {
        for gl in &row.row.glyphs {
            let idx = k;
            k += 1;
            let uv = gl.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let mut r = Rect::from_min_size(w.pos + row.pos.to_vec2() + gl.pos.to_vec2() + uv.offset + vec2(w.spacing * idx as f32, rise), uv.size);
            if rest < 1.0 {
                let c = pos2(w.pos.x + w.w * 0.5, w.pos.y + w.h * 0.5);
                r = Rect::from_min_max(c + (r.min - c) * rest, c + (r.max - c) * rest);
            }
            if let Some((b, side)) = bounce {
                // The word moves as one, about its centre.
                let c = pos2(w.pos.x + w.w * 0.5, w.pos.y + w.h * 0.5);
                r = Rect::from_min_max(c + (r.min - c) * b.1, c + (r.max - c) * b.1).translate(vec2(side * em, -b.0 * em));
            }
            if let Some(waves) = &waves {
                let (lift, s) = letter_float(e, waves[idx], w.long, cfg);
                // Letters scale about their own centre (`.blyrics--letter` box).
                let c = pos2(w.pos.x + row.pos.x + gl.pos.x + gl.advance_width * 0.5, r.center().y);
                r = Rect::from_min_max(c + (r.min - c) * s, c + (r.max - c) * s).translate(vec2(0.0, -lift * em));
            }
            if let Some((cx, tx, sx)) = wob {
                let f = |x: f32| cx + (x - cx) * sx + tx;
                r = Rect::from_x_y_ranges(f(r.left())..=f(r.right()), r.y_range());
            }
            let uvr = Rect::from_min_max(
                pos2(uv.min[0] as f32 / atlas[0] as f32, uv.min[1] as f32 / atlas[1] as f32),
                pos2(uv.max[0] as f32 / atlas[0] as f32, uv.max[1] as f32 / atlas[1] as f32),
            );
            out.push(GlyphQuad { rect: r, uv: uvr, letter: idx, letters: n });
        }
    }
}

/// Draw a glyph quad, alpha following the lit gradient: 1 left of `a`, 0 right of `b`
/// (screen x), linear between, so the soft edge is exact and never a box.
/// At most three `cuts` (the band's); the stops are kept on the stack, as this runs for
/// every glyph of every line each frame.
fn push_quad(mesh: &mut Mesh, r: Rect, uv: Rect, color: Color32, alpha: impl Fn(f32) -> f32, cuts: &[f32]) {
    debug_assert!(cuts.len() <= MAX_CUTS);
    let mut stops = [0.0f32; MAX_CUTS + 2];
    stops[0] = r.left();
    let mut n = 1;
    for &c in cuts.iter().take(MAX_CUTS) {
        if c > r.left() && c < r.right() {
            stops[n] = c;
            n += 1;
        }
    }
    stops[n] = r.right();
    let xs = &stops[..=n];
    for s in xs.windows(2) {
        let (x0, x1) = (s[0], s[1]);
        if x1 - x0 <= 0.0 {
            continue;
        }
        let (a0, a1) = (alpha(x0), alpha(x1));
        if a0 <= 0.0 && a1 <= 0.0 {
            continue;
        }
        let u = |x: f32| uv.left() + (x - r.left()) / r.width().max(1e-6) * uv.width();
        let base = mesh.vertices.len() as u32;
        let c = |a: f32| theme::with_alpha(color, a);
        mesh.vertices.push(Vertex { pos: pos2(x0, r.top()), uv: pos2(u(x0), uv.top()), color: c(a0) });
        mesh.vertices.push(Vertex { pos: pos2(x1, r.top()), uv: pos2(u(x1), uv.top()), color: c(a1) });
        mesh.vertices.push(Vertex { pos: pos2(x1, r.bottom()), uv: pos2(u(x1), uv.bottom()), color: c(a1) });
        mesh.vertices.push(Vertex { pos: pos2(x0, r.bottom()), uv: pos2(u(x0), uv.bottom()), color: c(a0) });
        mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// A glyph quad's most cut points ([`push_quad`]): the colour band's three.
const MAX_CUTS: usize = 3;

/// The lit gradient over a glyph, in screen x: 1 on the lit side of `lo`..`hi`, 0 on the
/// other, linear between. A plain value, so working it out for every glyph allocates nothing.
#[derive(Clone, Copy, Debug)]
struct Ramp {
    lo: f32,
    hi: f32,
    /// Lit from the right (a right-to-left word): 1 past `hi`, 0 before `lo`.
    from_right: bool,
}

impl Ramp {
    fn at(&self, x: f32) -> f32 {
        let (lo, hi) = (self.lo, self.hi);
        if self.from_right {
            if x >= hi { 1.0 } else if x <= lo { 0.0 } else { 1.0 - (hi - x) / (hi - lo) }
        } else if x <= lo {
            1.0
        } else if x >= hi {
            0.0
        } else {
            1.0 - (x - lo) / (hi - lo)
        }
    }

    /// Where its slope starts and ends: a quad is split there so the edge is exact.
    fn cuts(&self) -> [f32; 2] {
        [self.lo, self.hi]
    }
}

/// The lit gradient over one glyph, in screen x.
/// Letter mode follows the per-letter masks (index space); otherwise the word box.
/// `rtl`: the word reads right to left, so it's lit from the right.
fn lit_gradient(q: &Rect, letter: usize, letters: usize, word: Rect, look: &WordLook, by_letter: bool, rtl: bool) -> Ramp {
    let (s, e) = (look.start, look.end);
    if rtl && !by_letter {
        let xs = word.right() - word.width() * s;
        let xe = word.right() - word.width() * e - 1.0;
        return Ramp { lo: xe, hi: xs, from_right: true };
    }
    if by_letter {
        let n = letters.max(1) as f32;
        // In letter units across this glyph: X = letter + (x - left) / width.
        let (l, w) = (q.left(), q.width().max(1e-6));
        let i = letter as f32;
        let x_at = |v: f32| l + (v * n - i) * w; // where X/n == v
        Ramp { lo: x_at(s), hi: x_at(e) + 1.0, from_right: false }
    } else {
        Ramp { lo: word.left() + word.width() * s, hi: word.left() + word.width() * e + 1.0, from_right: false }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_words(
    painter: &egui::Painter,
    ctx: &egui::Context,
    cfg: &Cfg,
    words: &[Word],
    groups: &[Group],
    xf: &Xf,
    lit: &LitState,
    dim: f32,
    opacity: f32,
    tints: (Color32, Color32),
    atlas: [usize; 2],
    glow: &mut Vec<GlowJob>,
    scratch: &mut Vec<WordScratch>,
    key: (u64, usize, u32),
    row_limit: Option<f32>,
) {
    let no_cut: [f32; 0] = [];
    let mut base = Mesh::with_texture(TextureId::default());
    if scratch.len() < words.len() {
        scratch.resize_with(words.len(), || (Vec::new(), None));
    }
    for (wi, w) in words.iter().enumerate() {
        if row_limit.is_some_and(|y| w.pos.y > y) {
            scratch[wi].0.clear();
            scratch[wi].1 = None;
            continue;
        }
        let gr = &groups[w.group];
        // Wobble: the group pops with its first word's timing (transform-origin: centre).
        let wob = if cfg.wobble && gr.wobbles && lit.live && lit.exit.is_none() {
            let first = &words[gr.first];
            let (tx, sx) = wobble(lit.t - first.start, cfg.wobble_secs);
            let ws = &words[gr.words.clone()];
            let l = ws.iter().map(|w| w.pos.x).fold(f32::INFINITY, f32::min);
            let r = ws.iter().map(|w| w.pos.x + w.w).fold(f32::NEG_INFINITY, f32::max);
            ((sx - 1.0).abs() > 1e-4 || tx.abs() > 1e-4).then_some(((l + r) * 0.5, tx * first.font.size, sx))
        } else {
            None
        };
        scratch[wi].1 = wob;
        word_glyphs(ctx, w, lit, cfg, wob, atlas, &mut scratch[wi].0);
        let quads = &scratch[wi].0;
        let dim_c = if w.bg { dim * cfg.bg_alpha } else { dim } * opacity;
        // A soft shadow: two faint copies, so it's no more than a little extra geometry.
        // On words not yet lit, in a theme that keeps it off lit ones.
        let shadowed = !cfg.shadow_unsung || lit.t < w.start || !lit.live;
        if let Some([down, a]) = cfg.word_shadow.filter(|_| shadowed) {
            let k = cfg.rem() / 10.0;
            for (d, part) in [(down * (1.0 - 0.4 * cfg.shadow_blur), 0.6), (down * (1.0 + 0.2 * cfg.shadow_blur), 0.4)] {
                for q in quads {
                    push_quad(&mut base, xf.rect(q.rect.translate(vec2(0.0, d * k))), q.uv, theme::shade(a * part * opacity), |_| 1.0, &no_cut);
                }
            }
        }
        for q in quads {
            push_quad(&mut base, xf.rect(q.rect), q.uv, theme::with_alpha(tints.1, dim_c), |_| 1.0, &no_cut);
        }
    }
    // The dim run, then the highlight run over it (`.blyrics-highlight-run`, z-index 1):
    // each word's drop-shadow, then its lit text.
    painter.add(Shape::mesh(base));
    // In the compact pill, paging through a line taller than it, only the row being sung
    // may light. Its words still fill in turn through the normal sweep; the row it leaves
    // fades out instead of cutting.
    const ROW_FADE: f64 = 0.3;
    let row_t = lit.exit.map_or(lit.t, |(_, exit_t)| exit_t);
    let active_row = if lit.rows && key.2 == 0 && lit.fill == Fill::Sweep {
        row_words(words)
            .filter(|w| w.start <= row_t)
            .max_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.bg.cmp(&b.bg).reverse()))
            .map(|w| w.pos.y)
    } else {
        None
    };
    let next_start = active_row
        .filter(|_| lit.exit.is_none())
        .map(|row| {
            row_words(words).filter(|w| (w.pos.y - row).abs() <= 0.5).map(|w| w.start).fold(f64::INFINITY, f64::min)
        })
        .filter(|start| start.is_finite());
    for (wi, (w, (quads, wob))) in words.iter().zip(scratch.iter()).enumerate() {
        if row_limit.is_some_and(|y| w.pos.y > y) {
            continue;
        }
        let wob = *wob;
        let look = word_look(w, lit, cfg);
        let look = if lit.rows && key.2 == 0 && lit.fill == Fill::Sweep && !w.line_synced {
            match active_row {
                Some(row) if (w.pos.y - row).abs() <= 0.5 => look,
                Some(row) if lit.exit.is_none() && w.pos.y < row => {
                    // The row above was active until the next row's first word: fade it down.
                    let p = next_start.map_or(1.0, |start| ((lit.t - start) / ROW_FADE).clamp(0.0, 1.0)) as f32;
                    WordLook { opacity: look.opacity * (1.0 - p), ..look }
                }
                Some(_) => WordLook { opacity: 0.0, ..look },
                None => look,
            }
        } else {
            look
        };
        if look.opacity <= 0.0 || look.end <= 0.0 {
            continue;
        }
        let word_box = {
            let (cx, tx, sx) = wob.unwrap_or((0.0, 0.0, 1.0));
            let f = |x: f32| cx + (x - cx) * sx + tx;
            xf.rect(Rect::from_min_size(pos2(f(w.pos.x), w.pos.y), vec2(w.w * sx, w.h)))
        };
        let mut m = Mesh::with_texture(TextureId::default());
        let color = theme::with_alpha(tints.0, look.opacity * opacity);
        let mut screen_quads = Vec::with_capacity(quads.len());
        for q in quads {
            let r = xf.rect(q.rect);
            let ramp = lit_gradient(&r, q.letter, q.letters, word_box, &look, w.letters, w.rtl);
            let (alpha, cuts) = (|x: f32| ramp.at(x), ramp.cuts());
            if let Some((width, stroke)) = cfg.stroke {
                // A text stroke: the lit glyph in the stroke's colour around itself.
                let c = theme::with_alpha(stroke, look.opacity * opacity);
                for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
                    push_quad(&mut m, r.translate(d * width), q.uv, c, alpha, &cuts);
                }
            }
            push_quad(&mut m, r, q.uv, color, alpha, &cuts);
            // A coloured band behind the sweep's edge, one stop after another.
            let stops = cfg.band.len();
            if stops > 0 && look.start < cfg.sweep_end.0 - 1e-3 && lit.exit.is_none() && !w.line_synced {
                let step = cfg.band_width / stops as f32 * word_box.width();
                let lead = word_box.left() + word_box.width() * look.start;
                for (si, stop) in cfg.band.iter().enumerate() {
                    let hi = lead - step * si as f32;
                    let lo = hi - step;
                    let band = move |x: f32| if x > hi || x < lo { 0.0 } else { 1.0 - (x - (lo + hi) / 2.0).abs() / (step / 2.0).max(1e-3) };
                    push_quad(&mut m, r, q.uv, theme::with_alpha(*stop, look.opacity * opacity), band, &[lo, (lo + hi) / 2.0, hi]);
                }
            }
            screen_quads.push((r, q.uv, q.letter, q.letters, 1.0));
        }
        if look.glow > 0.05 && look.glow_alpha >= GLOW_INVISIBLE && !dev_off("glow") {
            glow.push(GlowJob {
                key: (key.0, key.1, key.2, wi as u32),
                quads: screen_quads,
                word: word_box,
                by_letter: w.letters,
                rtl: w.rtl,
                // In steps, so a fading glow's image can be kept between them.
                radius: ((look.glow * xf.scale * 4.0).round() / 4.0).max(0.25),
                pills: Vec::new(),
                color: theme::with_alpha(lit.glow, look.glow_alpha * look.opacity * opacity),
                look,
                layer: painter.add(Shape::Noop),
            });
        }
        if !m.is_empty() {
            painter.add(Shape::mesh(m));
        }
    }
}

/// An instrumental break in a theme's own style: three dots filling in turn, or a ring closing.
#[allow(clippy::too_many_arguments)]
fn paint_break(painter: &egui::Painter, cfg: &Cfg, b: &Block, xf: &Xf, t: f64, now: f64, st: LineState, dim: f32, content_w: f32, blur: f32) -> bool {
    let e = t - b.start;
    let d = b.dur.max(0.001);
    let p = (e / d).clamp(0.0, 1.0) as f32;
    let mut lit = if st.selected && e >= 0.0 { EASE.at((e / 0.15) as f32) } else { 0.0 };
    if let Some(x) = st.exit {
        lit = 1.0 - EASE.at(((now - x) / FADE_OUT) as f32);
    }
    let em = cfg.inst_em();
    let (r, spacing) = cfg.dot_em.map_or((em * 0.14, 2.5), |[size, gap]| (em * size * 0.5, (size + gap) / (size * 0.5).max(0.01)));
    let total = r * (2.0 + 2.0 * spacing);
    let x0 = match b.align {
        Align::Left => r,
        Align::Right => content_w - total,
        Align::Center => (content_w - total) * 0.5,
    };
    let cy = cfg.padding + cfg.line_h() * 0.5;
    match cfg.instrumental {
        Instrumental::Hidden | Instrumental::Note => {}
        Instrumental::Glyph => {
            let c = xf.point(pos2(x0 + em * 0.3, cy));
            if cfg.inst_glow > 0.0 {
                let s = egui::epaint::Shadow { offset: [0, 0], blur: (em * 0.8).min(255.0) as u8, spread: 0, color: theme::with_alpha(cfg.active, cfg.inst_glow * (dim + lit).min(1.0)) };
                painter.add(s.as_shape(Rect::from_center_size(c, Vec2::splat(em * 0.5)), egui::CornerRadius::same((em * 0.25) as u8)));
            }
            // One laid-out size, through the transform: a breathing size would add new
            // glyphs to the font atlas every frame until egui has to empty it.
            let color = theme::with_alpha(cfg.active, dim + (1.0 - dim) * lit);
            let g = painter.layout_no_wrap(crate::theme::icon::MUSIC.to_string(),crate::theme::icon_font(em * 0.8), color);
            let atlas = painter.ctx().fonts(|f| f.font_image_size());
            paint_galley(painter, &g, pos2(x0 + em * 0.3, cy) - g.size() * 0.5, xf, color, atlas);
        }
        Instrumental::Dots => {
            for i in 0..3 {
                let c = xf.point(pos2(x0 + r * (1.0 + spacing * i as f32), cy));
                let fill = ((p * 3.0 - i as f32).clamp(0.0, 1.0) * lit).max(0.0);
                let col = theme::with_alpha(cfg.active, dim + (1.0 - dim) * fill);
                let rad = r * xf.scale;
                // Upcoming (and past) lines blur as a whole; the dots take the same radius.
                if blur > 0.05 {
                    let s = egui::epaint::Shadow { offset: [0, 0], blur: blur.round().clamp(1.0, 255.0) as u8, spread: 0, color: col };
                    painter.add(s.as_shape(Rect::from_center_size(c, Vec2::splat(rad * 2.0)), egui::CornerRadius::same(rad.ceil().min(255.0) as u8)));
                } else {
                    painter.circle_filled(c, rad, col);
                }
            }
        }
        Instrumental::Ring => {
            let c = xf.point(pos2(x0 + em * 0.4, cy));
            let radius = em * 0.36 * xf.scale;
            // The ring's edge at an angle: a theme's ring ripples as it goes.
            let wavy = |a: f32| radius * if cfg.ring_wave { 1.0 + 0.07 * (a * 8.0 + now as f32 * 3.0).sin() } else { 1.0 };
            if cfg.ring_wave {
                let round: Vec<Pos2> = (0..=96).map(|i| {
                    let a = i as f32 / 96.0 * std::f32::consts::TAU;
                    c + vec2(a.cos(), a.sin()) * wavy(a)
                }).collect();
                painter.add(Shape::line(round, egui::Stroke::new(em * 0.08, theme::with_alpha(cfg.active, dim))));
            } else {
                painter.circle_stroke(c, radius, egui::Stroke::new(em * 0.08, theme::with_alpha(cfg.active, dim)));
            }
            let n = 48;
            let arc: Vec<Pos2> = (0..=n).map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * p * std::f32::consts::TAU;
                c + vec2(a.cos(), a.sin()) * wavy(a)
            }).collect();
            painter.add(Shape::line(arc, egui::Stroke::new(em * 0.08, theme::with_alpha(cfg.active, lit))));
        }
    }
    (st.selected && e >= 0.0 && e <= d) || st.exit.is_some()
}

// ------------------------------------------------------------------ glow

/// A word's drop-shadow to rasterize once this frame's glyphs are known.
pub struct GlowJob {
    key: (u64, usize, u32, u32),
    quads: Vec<(Rect, Rect, usize, usize, f32)>,
    word: Rect,
    look: WordLook,
    by_letter: bool,
    rtl: bool,
    /// Blur radius in points (CSS: std deviation = radius / 2).
    radius: f32,
    /// Pills under the romanization or translation (box, corner radius, alpha of the fill and
    /// of its 1px outline): `rgba(255,255,255,.05)` and `.1` unless the theme says otherwise.
    pills: Vec<(Rect, f32, [f32; 2])>,
    color: Color32,
    /// Placeholder in the paint list, under the word's lit text.
    layer: ShapeIdx,
}

/// A GL texture sized in 64 px steps. A new image that fits is written into it in place
/// (`glTexSubImage2D`); a new texture or a new size makes the driver allocate, and at 144
/// frames a second it kept over 100 MB of those allocations (a new texture per blur step of
/// every line was the bulk of it).
struct Slot {
    tex: TextureHandle,
    size: [usize; 2],
    /// The part the current image covers.
    used: [usize; 2],
    /// Of the current image: an unchanged one (a glow that has stopped moving) isn't sent again.
    hash: u64,
    /// What a word's glow was drawn from (`glow_source`): the same again isn't drawn again.
    source: u64,
}

const SLOT_STEP: usize = 64;
/// Unused slots kept for the next glow or line to write into.
const SPARE_SLOTS: usize = 8;

impl Slot {
    fn uv(&self) -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(self.used[0] as f32 / self.size[0] as f32, self.used[1] as f32 / self.size[1] as f32))
    }
}

/// A blurred line's radius in 1/4 px and scale in 1/1000.
type LineStep = (i32, i32);

/// What a blurred line's image is kept for. Its scale only matters as far as the blur can
/// show it: a soft glow is drawn again for each 5% and a slight blur for each 1%, so a line
/// easing to its new size isn't blurred afresh on every frame on the way.
fn line_step(radius: f32, scale: f32) -> LineStep {
    let per = if radius >= 8.0 { 20.0 } else if radius >= 1.0 { 100.0 } else { 1000.0 };
    ((radius * 4.0) as i32, ((scale * per).round() / per * 1000.0).round() as i32)
}

#[derive(Default)]
struct Glow {
    /// A copy of the font atlas, refreshed when glyphs we need aren't in it yet.
    atlas: Option<Arc<Coverage>>,
    textures: HashMap<(u64, usize, u32, u32), (Slot, f64)>,
    /// Per line: its blurred image, the radius (in 1/4 px) and scale (in 1/1000) it was
    /// drawn at, where it goes.
    lines: HashMap<(u64, usize), (Slot, LineStep, Rect, f64)>,
    spare: Vec<Slot>,
    /// The buffers a blur works in, kept from one to the next.
    scratch: Scratch,
    note: Option<(usize, Arc<Vec<f32>>)>,
    note_tex: Option<(usize, TextureHandle)>,
    /// What the note's fill and glow textures show: size, progress and wave, in steps.
    note_fill: Option<(usize, u32, u32)>,
}

impl Glow {
    fn atlas(&mut self, ctx: &egui::Context, size: [usize; 2], need: &[Rect]) -> Arc<Coverage> {
        let stale = match &self.atlas {
            None => true,
            Some(a) => a.size != size || need.iter().any(|uv| glyph_blank(a, *uv)),
        };
        if stale {
            // Only the coverage (alpha) is kept: a quarter of the RGBA image egui hands out.
            let img = ctx.fonts(|f| f.image());
            self.atlas = Some(Arc::new(Coverage { size: img.size, alpha: img.pixels.iter().map(|p| p.a()).collect() }));
        }
        self.atlas.clone().unwrap()
    }

    /// Puts `img` in a texture: `old` if it fits, else a spare one that does, else a new one.
    fn upload(&mut self, ctx: &egui::Context, old: Option<Slot>, img: ColorImage, name: &str) -> Slot {
        let used = img.size;
        let image_hash = hash((used, &img.pixels));
        if let Some(s) = &old
            && s.used == used
            && s.hash == image_hash
        {
            return old.unwrap();
        }
        // The image plus a transparent column and row, so filtering at its edge reads what it
        // did on a texture of its own; whatever an earlier, bigger image left past them is
        // never sampled.
        let (w, h) = (used[0] + 1, used[1] + 1);
        let bucket = [w.next_multiple_of(SLOT_STEP), h.next_multiple_of(SLOT_STEP)];
        let fits = |s: &Slot| s.size[0] >= w && s.size[1] >= h && s.size[0] * s.size[1] <= 2 * bucket[0] * bucket[1];
        let slot = match old {
            Some(s) if fits(&s) => Some(s),
            Some(s) => {
                self.recycle(s);
                None
            }
            None => None,
        };
        let slot = slot.or_else(|| self.spare.iter().position(fits).map(|k| self.spare.swap_remove(k)));
        let size = slot.as_ref().map_or(bucket, |s| s.size);
        // A new texture gets its full size; an old one only the part being drawn.
        let (pw, ph) = if slot.is_some() { (w, h) } else { (size[0], size[1]) };
        let mut pixels = vec![Color32::TRANSPARENT; pw * ph];
        for (y, row) in img.pixels.chunks_exact(used[0]).enumerate() {
            pixels[y * pw..y * pw + used[0]].copy_from_slice(row);
        }
        let img = ColorImage { size: [pw, ph], source_size: vec2(pw as f32, ph as f32), pixels };
        match slot {
            Some(mut s) => {
                s.tex.set_partial([0, 0], img, TextureOptions::LINEAR);
                s.used = used;
                s.hash = image_hash;
                s
            }
            None => Slot { tex: ctx.load_texture(name, img, TextureOptions::LINEAR), size, used, hash: image_hash, source: 0 },
        }
    }

    fn recycle(&mut self, s: Slot) {
        if self.spare.len() >= SPARE_SLOTS {
            self.spare.remove(0);
        }
        self.spare.push(s);
    }

    fn finish(&mut self, ctx: &egui::Context, painter: &egui::Painter, jobs: Vec<GlowJob>, atlas_size: [usize; 2], ppp: f32) {
        let now = ctx.input(|i| i.time);
        if !jobs.is_empty() {
            let uvs: Vec<Rect> = jobs.iter().flat_map(|j| j.quads.iter().map(|q| q.1)).collect();
            let atlas = self.atlas(ctx, atlas_size, &uvs);
            for j in jobs {
                let bounds = j.quads.iter().fold(Rect::NOTHING, |a, q| a.union(q.0));
                let source = glow_source(&j, bounds, ppp);
                let (slot, rect) = match self.textures.remove(&j.key) {
                    // The same picture, wherever the word has moved to.
                    Some((s, _)) if s.source == source => {
                        let pad = ((j.radius * 0.5 * ppp).max(0.3) * 3.0).ceil() + 2.0;
                        let rect = Rect::from_min_size(bounds.min - Vec2::splat(pad / ppp), vec2(s.used[0] as f32, s.used[1] as f32) / ppp);
                        (s, rect)
                    }
                    old => {
                        let Some((img, rect)) = rasterize_glow(&atlas, &j, ppp, &mut self.scratch) else {
                            if let Some(o) = old {
                                self.textures.insert(j.key, o);
                            }
                            continue;
                        };
                        let mut s = self.upload(ctx, old.map(|(s, _)| s), img, "lyric-glow");
                        s.source = source;
                        (s, rect)
                    }
                };
                let mut mesh = Mesh::with_texture(slot.tex.id());
                mesh.add_rect_with_uv(rect, slot.uv(), j.color);
                self.textures.insert(j.key, (slot, now));
                painter.set(j.layer, Shape::mesh(mesh));
            }
        }
        let gone: Vec<Slot> = (self.textures.extract_if(|_, (_, used)| now - *used >= 1.0).map(|(_, (s, _))| s))
            .chain(self.lines.extract_if(|_, (.., used)| now - *used >= 4.0).map(|(_, (s, ..))| s))
            .collect();
        for s in gone {
            self.recycle(s);
        }
    }

    /// The image `blurred_line` made for `key`, if it's still at this radius and scale.
    fn cached_line(&mut self, ctx: &egui::Context, key: (u64, usize), radius: f32, scale: f32) -> Option<(TextureId, Rect, Rect)> {
        let (s, r, rect, used) = self.lines.get_mut(&key)?;
        if *r != line_step(radius, scale) {
            return None;
        }
        *used = ctx.input(|i| i.time);
        Some((s.tex.id(), *rect, s.uv()))
    }

    /// A whole line blurred (`filter: blur()`): its words, each at its own alpha, its text
    /// decorations and pills, in content coordinates, rendered at the line's `scale` so the
    /// image isn't resampled on screen. Cached per line at its latest radius and scale.
    #[allow(clippy::too_many_arguments)]
    fn blurred_line(
        &mut self,
        ctx: &egui::Context,
        key: (u64, usize),
        radius: f32,
        words: &[(&Word, f32)],
        texts: &[(Arc<Galley>, Pos2, f32)],
        pills: &[(Rect, f32, [f32; 2])],
        scale: f32,
        atlas_size: [usize; 2],
        ppp: f32,
    ) -> Option<(TextureId, Rect, Rect)> {
        if dev_off("blur") {
            return None;
        }
        if let Some(hit) = self.cached_line(ctx, key, radius, scale) {
            return Some(hit);
        }
        let now = ctx.input(|i| i.time);
        let step = line_step(radius, scale);
        let uv_of = |min: [u16; 2], max: [u16; 2]| {
            Rect::from_min_max(
                pos2(min[0] as f32 / atlas_size[0] as f32, min[1] as f32 / atlas_size[1] as f32),
                pos2(max[0] as f32 / atlas_size[0] as f32, max[1] as f32 / atlas_size[1] as f32),
            )
        };
        let mut quads = Vec::new();
        let push_galley = |g: &Galley, origin: Pos2, spacing: f32, weight: f32, quads: &mut Vec<(Rect, Rect, usize, usize, f32)>| {
            let mut k = 0;
            for row in &g.rows {
                for gl in &row.row.glyphs {
                    let idx = k;
                    k += 1;
                    let uv = gl.uv_rect;
                    if uv.is_nothing() {
                        continue;
                    }
                    let r = Rect::from_min_size(origin + row.pos.to_vec2() + gl.pos.to_vec2() + uv.offset + vec2(spacing * idx as f32, 0.0), uv.size);
                    quads.push((r, uv_of(uv.min, uv.max), 0, 1, weight));
                }
            }
        };
        for (w, weight) in words {
            push_galley(&w.galley(ctx), w.pos, w.spacing, *weight, &mut quads);
        }
        for (g, at, weight) in texts {
            push_galley(g, *at, 0.0, *weight, &mut quads);
        }
        // A pill alone is a picture when its colour is its own; not one made of nothing.
        if quads.is_empty() && pills.is_empty() {
            return None;
        }
        let uvs: Vec<Rect> = quads.iter().map(|q| q.1).collect();
        let atlas = self.atlas(ctx, atlas_size, &uvs);
        let bounds = quads.iter().fold(Rect::NOTHING, |a, q| a.union(q.0));
        let job = GlowJob {
            key: (0, 0, 0, 0),
            quads,
            word: bounds,
            look: WordLook { opacity: 1.0, start: 2.0, end: 3.0, glow: 0.0, glow_alpha: 0.0 },
            by_letter: false,
            rtl: false,
            // CSS `blur(r)` is a Gaussian with σ = r.
            radius: radius * 2.0,
            pills: pills.to_vec(),
            color: Color32::WHITE,
            layer: ShapeIdx(0),
        };
        let (img, content_rect) = rasterize_glow(&atlas, &job, ppp * scale, &mut self.scratch)?;
        let old = self.lines.remove(&key).map(|(s, ..)| s);
        let slot = self.upload(ctx, old, img, "lyric-blur");
        let out = (slot.tex.id(), content_rect, slot.uv());
        self.lines.insert(key, (slot, step, content_rect, now));
        Some(out)
    }
}

/// The diffuse light behind the active line: an ellipse brightest towards the line's start,
/// fading out before the edges of `r`.
fn aura_mesh(r: Rect, color: Color32) -> egui::Mesh {
    const STEPS: usize = 48;
    const RINGS: [(f32, f32); 5] = [(0.0, 1.0), (0.32, 0.57), (0.59, 0.27), (0.76, 0.1), (1.0, 0.0)];
    let c = pos2(r.left() + r.width() * 0.16, r.center().y);
    let (left, right, ry) = (r.width() * 0.16, r.width() * 0.84, r.height() * 0.5);
    let mut m = egui::Mesh::default();
    for &(t, a) in &RINGS {
        for i in 0..STEPS {
            let (sin, cos) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            let x = cos * if cos < 0.0 { left } else { right };
            m.colored_vertex(c + vec2(x, sin * ry) * t, color.gamma_multiply(a));
        }
    }
    let at = |ring: usize, i: usize| (ring * STEPS + i % STEPS) as u32;
    for ring in 0..RINGS.len() - 1 {
        for i in 0..STEPS {
            m.add_triangle(at(ring, i), at(ring, i + 1), at(ring + 1, i));
            m.add_triangle(at(ring, i + 1), at(ring + 1, i + 1), at(ring + 1, i));
        }
    }
    m
}

/// Whether a glyph's texels are all empty in our atlas copy (it was added since).
/// The font atlas's coverage, one byte per texel.
struct Coverage {
    size: [usize; 2],
    alpha: Vec<u8>,
}

fn glyph_blank(a: &Coverage, uv: Rect) -> bool {
    let (w, h) = (a.size[0] as f32, a.size[1] as f32);
    let (x0, y0, x1, y1) = ((uv.left() * w) as usize, (uv.top() * h) as usize, (uv.right() * w) as usize, (uv.bottom() * h) as usize);
    if x1 <= x0 || y1 <= y0 || x1 > a.size[0] || y1 > a.size[1] {
        return true;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            if a.alpha[y * a.size[0] + x] > 0 {
                return false;
            }
        }
    }
    true
}

/// The lit glyph pixels (coverage × gradient) blurred: CSS `drop-shadow(0 0 r color)`
/// is a Gaussian with σ = r / 2 of the element's alpha, drawn under it. `ppp`: bitmap
/// pixels per unit of the quads' coordinates.
fn rasterize_glow(atlas: &Coverage, j: &GlowJob, ppp: f32, work: &mut Scratch) -> Option<(ColorImage, Rect)> {
    let sigma = (j.radius * 0.5 * ppp).max(0.3);
    let pad = (sigma * 3.0).ceil() + 2.0;
    let bounds = j.quads.iter().map(|q| q.0).chain(j.pills.iter().map(|p| p.0)).fold(Rect::NOTHING, |a, r| a.union(r));
    if !bounds.is_positive() {
        return None;
    }
    let origin = bounds.min - Vec2::splat(pad / ppp);
    let w = (bounds.width() * ppp + pad * 2.0).ceil() as usize;
    let h = (bounds.height() * ppp + pad * 2.0).ceil() as usize;
    if w == 0 || h == 0 || w * h > 4_000_000 {
        return None;
    }
    let Scratch { img: scratch, blur } = work;
    scratch.clear();
    scratch.resize(w * h, 0.0);
    for &(r, radius, alphas) in &j.pills {
        paint_pill(scratch, w, h, Rect::from_min_size(((r.min - origin) * ppp).to_pos2(), r.size() * ppp), radius * ppp, ppp, alphas);
    }
    let (aw, ah) = (atlas.size[0] as f32, atlas.size[1] as f32);
    for &(r, uv, letter, letters, weight) in &j.quads {
        let ramp = lit_gradient(&r, letter, letters, j.word, &j.look, j.by_letter, j.rtl);
        let tx0 = (uv.left() * aw).round() as isize;
        let ty0 = (uv.top() * ah).round() as isize;
        let tw = ((uv.right() - uv.left()) * aw).round() as isize;
        let th = ((uv.bottom() - uv.top()) * ah).round() as isize;
        if tw <= 0 || th <= 0 {
            continue;
        }
        // Destination box in bitmap pixels (glyphs may be scaled a little by the line).
        let dx0 = (r.left() - origin.x) * ppp;
        let dy0 = (r.top() - origin.y) * ppp;
        let dw = r.width() * ppp;
        let dh = r.height() * ppp;
        let (ix0, iy0) = (dx0.floor().max(0.0) as usize, dy0.floor().max(0.0) as usize);
        let (ix1, iy1) = (((dx0 + dw).ceil() as usize).min(w), ((dy0 + dh).ceil() as usize).min(h));
        // Bilinear, with nothing outside the glyph's own texels: at another scale than the
        // atlas's, nearest-texel picks drop or double rows and the edges go jagged.
        let texel = |x: isize, y: isize| -> f32 {
            if x < 0 || y < 0 || x >= tw || y >= th {
                return 0.0;
            }
            atlas.alpha.get((ty0 + y) as usize * atlas.size[0] + (tx0 + x) as usize).map_or(0.0, |&p| p as f32 / 255.0)
        };
        for y in iy0..iy1 {
            let fy = (y as f32 + 0.5 - dy0) / dh * th as f32 - 0.5;
            let (sy, ky) = (fy.floor() as isize, fy - fy.floor());
            for x in ix0..ix1 {
                let fx = (x as f32 + 0.5 - dx0) / dw * tw as f32 - 0.5;
                let (sx, kx) = (fx.floor() as isize, fx - fx.floor());
                let top = texel(sx, sy) * (1.0 - kx) + texel(sx + 1, sy) * kx;
                let bottom = texel(sx, sy + 1) * (1.0 - kx) + texel(sx + 1, sy + 1) * kx;
                let cov = top * (1.0 - ky) + bottom * ky;
                if cov <= 0.0 {
                    continue;
                }
                let screen_x = origin.x + (x as f32 + 0.5) / ppp;
                let a = cov * ramp.at(screen_x) * weight;
                let d = &mut scratch[y * w + x];
                *d = (*d + a - *d * a).min(1.0);
            }
        }
    }
    gaussian(scratch, w, h, sigma, blur);
    let pixels = scratch
        .iter()
        .map(|v| {
            let a = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            Color32::from_rgba_premultiplied(a, a, a, a)
        })
        .collect();
    let img = ColorImage { size: [w, h], source_size: vec2(w as f32, h as f32), pixels };
    Some((img, Rect::from_min_size(origin, vec2(w as f32, h as f32) / ppp)))
}

/// What a word's glow image depends on, in steps too small to see through the blur: its
/// glyphs' places within the word, the gradient and the radius. Not where the word is.
fn glow_source(j: &GlowJob, bounds: Rect, ppp: f32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let step = |v: f32| (v * 4.0).round() as i32;
    for r in j.quads.iter().map(|q| q.0).chain(std::iter::once(j.word)) {
        [step(r.left() - bounds.left()), step(r.top() - bounds.top()), step(r.right() - bounds.left()), step(r.bottom() - bounds.top())].hash(&mut h);
    }
    // The glyphs too: another weight can set the same boxes.
    for q in &j.quads {
        [q.1.min.x, q.1.min.y, q.1.max.x, q.1.max.y].map(f32::to_bits).hash(&mut h);
    }
    let gradient = |v: f32| (v * 64.0).round() as i32;
    (gradient(j.look.start), gradient(j.look.end), j.radius.to_bits(), ppp.to_bits(), j.by_letter, j.rtl).hash(&mut h);
    h.finish().max(1)
}

/// The buffers [`rasterize_glow`] and [`gaussian`] work in: kept in [`Glow`], so a line
/// blurred again reuses them instead of asking for a new screenful of floats each time.
#[derive(Default)]
struct Scratch {
    /// The coverage being blurred.
    img: Vec<f32>,
    blur: Blur,
}

/// [`gaussian`]'s own buffers: the other half of each pass, the smaller copy a wide blur is
/// worked out on, and a row of running sums.
#[derive(Default)]
struct Blur {
    tmp: Vec<f32>,
    small: Vec<f32>,
    acc: Vec<f32>,
}

/// How much smaller a blur of `sigma` pixels is worked out: a wide one has no detail a
/// half- or quarter-size copy loses, and that's a quarter or a sixteenth of the pixels.
/// From where the result stays within about 2/255 of the full-size one: narrower, the
/// box sizes at half size round too differently (up to 6/255 at σ 5.5).
fn blur_shrink(sigma: f32) -> usize {
    if sigma >= 16.0 {
        4
    } else if sigma >= 8.0 {
        2
    } else {
        1
    }
}

/// Gaussian blur, zero past the edges. A wide one (σ of 8 pixels and up) is worked out on a
/// copy 2 or 4 times smaller ([`blur_shrink`]), each of its pixels the average of the ones
/// it covers, then read back with bilinear filtering; the σ there is taken in by what the
/// averaging and filtering add (about f/2), so the whole comes out as wide as asked.
fn gaussian(buf: &mut [f32], w: usize, h: usize, sigma: f32, s: &mut Blur) {
    let f = blur_shrink(sigma);
    if f == 1 || w < 2 * f || h < 2 * f {
        return gaussian_at(buf, w, h, sigma, &mut s.tmp, &mut s.acc);
    }
    let (sw, sh) = (w.div_ceil(f), h.div_ceil(f));
    let mut small = std::mem::take(&mut s.small);
    small.clear();
    small.resize(sw * sh, 0.0);
    for (y, row) in buf.chunks_exact(w).enumerate() {
        let out = &mut small[(y / f) * sw..(y / f + 1) * sw];
        for (x, v) in row.iter().enumerate() {
            out[x / f] += v;
        }
    }
    let norm = 1.0 / (f * f) as f32;
    small.iter_mut().for_each(|v| *v *= norm);
    let fs = f as f32;
    gaussian_at(&mut small, sw, sh, (sigma * sigma - fs * fs / 4.0).max(0.0).sqrt() / fs, &mut s.tmp, &mut s.acc);
    // Back up: each pixel between the four small ones nearest its centre, the edge ones held.
    let at = |i: usize, n: usize| {
        let v = ((i as f32 + 0.5) / fs - 0.5).clamp(0.0, (n - 1) as f32);
        let a = v.floor() as usize;
        (a, (a + 1).min(n - 1), v - a as f32)
    };
    for (y, row) in buf.chunks_exact_mut(w).enumerate() {
        let (y0, y1, ky) = at(y, sh);
        let (r0, r1) = (&small[y0 * sw..(y0 + 1) * sw], &small[y1 * sw..(y1 + 1) * sw]);
        for (x, v) in row.iter_mut().enumerate() {
            let (x0, x1, kx) = at(x, sw);
            let top = r0[x0] + (r0[x1] - r0[x0]) * kx;
            let bottom = r1[x0] + (r1[x1] - r1[x0]) * kx;
            *v = top + (bottom - top) * ky;
        }
    }
    s.small = small;
}

/// Gaussian blur at full size: a true kernel for small σ (Skia's cut-off is 2), else three
/// box passes per axis (what browsers use for large blurs). Boxes for a σ under 1 come out
/// as one 3-tap box, which looks blocky instead of soft.
fn gaussian_at(buf: &mut [f32], w: usize, h: usize, sigma: f32, tmp: &mut Vec<f32>, acc: &mut Vec<f32>) {
    if tmp.len() < buf.len() {
        tmp.resize(buf.len(), 0.0);
    }
    let tmp = &mut tmp[..buf.len()];
    if sigma < 2.0 {
        let r = (sigma * 3.0).ceil() as usize;
        let mut k: Vec<f32> = (0..=2 * r).map(|i| (-(i as f32 - r as f32).powi(2) / (2.0 * sigma * sigma)).exp()).collect();
        let sum: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= sum);
        convolve(buf, tmp, w, h, &k, true);
        convolve(tmp, buf, w, h, &k, false);
        return;
    }
    // Box sizes for n = 3 (W3C filter effects / "boxes for gauss").
    let n = 3.0f32;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = ideal.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let m_ideal = (12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0);
    let m = m_ideal.round() as i32;
    for i in 0..3 {
        let size = if i < m { wl } else { wu };
        let r = ((size - 1) / 2).max(0) as usize;
        if r == 0 {
            continue;
        }
        box_pass(buf, tmp, w, h, r, true, acc);
        box_pass(tmp, buf, w, h, r, false, acc);
    }
}

/// One axis of a separable kernel (odd length, centred), zero past the edges. Down the
/// columns it goes a row at a time, each output row summed from whole input rows, so the
/// memory is read in order; every pixel adds the same terms in the same order either way.
fn convolve(src: &[f32], dst: &mut [f32], w: usize, h: usize, k: &[f32], horizontal: bool) {
    let r = (k.len() / 2) as isize;
    if horizontal {
        for (line, out) in src.chunks_exact(w).zip(dst.chunks_exact_mut(w)) {
            for (i, d) in out.iter_mut().enumerate() {
                let mut acc = 0.0;
                for (j, kv) in k.iter().enumerate() {
                    let s = i as isize + j as isize - r;
                    if s >= 0 && (s as usize) < w {
                        acc += line[s as usize] * kv;
                    }
                }
                *d = acc;
            }
        }
        return;
    }
    for (i, out) in dst.chunks_exact_mut(w).enumerate() {
        out.fill(0.0);
        for (j, kv) in k.iter().enumerate() {
            let s = i as isize + j as isize - r;
            if s >= 0 && (s as usize) < h {
                let line = &src[s as usize * w..(s as usize + 1) * w];
                for (d, v) in out.iter_mut().zip(line) {
                    *d += v * kv;
                }
            }
        }
    }
}

/// A romanization pill into an alpha bitmap, anti-aliased like egui's rect: the 5% fill
/// with its 1-point 10% border inside (`min`/`size`/`radius` in bitmap pixels).
/// `area` in the buffer's pixels; `alphas`: the fill's and the outline's.
fn paint_pill(buf: &mut [f32], w: usize, h: usize, area: Rect, radius: f32, ppp: f32, [fill, line]: [f32; 2]) {
    let (min, size) = (area.min.to_vec2(), area.size());
    let radius = radius.min(size.x * 0.5).min(size.y * 0.5);
    let half = size * 0.5;
    let centre = min + half;
    let (x0, y0) = (min.x.floor().max(0.0) as usize, min.y.floor().max(0.0) as usize);
    let (x1, y1) = (((min.x + size.x).ceil() as usize).min(w), ((min.y + size.y).ceil() as usize).min(h));
    let over = |d: &mut f32, a: f32| *d = (*d + a - *d * a).min(1.0);
    for y in y0..y1 {
        for x in x0..x1 {
            // Signed distance to the rounded box, negative inside.
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) - centre;
            let q = vec2(p.x.abs(), p.y.abs()) - half + Vec2::splat(radius);
            let d = vec2(q.x.max(0.0), q.y.max(0.0)).length() + q.x.max(q.y).min(0.0) - radius;
            let inside = (0.5 - d).clamp(0.0, 1.0);
            let border = inside - (0.5 - (d + ppp)).clamp(0.0, 1.0);
            let px = &mut buf[y * w + x];
            over(px, fill * inside);
            over(px, line * border);
        }
    }
}

/// One axis of a box blur of radius `r` (a running sum), zero past the edges. Down the
/// columns it keeps a running sum per column and goes a row at a time, so the memory is
/// read in order; each column's sum takes the same steps either way.
fn box_pass(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, horizontal: bool, acc: &mut Vec<f32>) {
    let norm = 1.0 / (2 * r + 1) as f32;
    if horizontal {
        for (line, out) in src.chunks_exact(w).zip(dst.chunks_exact_mut(w)) {
            let mut acc = 0.0;
            for v in &line[..=r.min(w - 1)] {
                acc += v;
            }
            for (i, o) in out.iter_mut().enumerate() {
                *o = acc * norm;
                if i + r + 1 < w {
                    acc += line[i + r + 1];
                }
                if i >= r {
                    acc -= line[i - r];
                }
            }
        }
        return;
    }
    acc.clear();
    acc.resize(w, 0.0);
    let row = |i: usize| &src[i * w..(i + 1) * w];
    for i in 0..=r.min(h - 1) {
        for (a, v) in acc.iter_mut().zip(row(i)) {
            *a += v;
        }
    }
    for i in 0..h {
        for (d, a) in dst[i * w..(i + 1) * w].iter_mut().zip(acc.iter()) {
            *d = a * norm;
        }
        if i + r + 1 < h {
            for (a, v) in acc.iter_mut().zip(row(i + r + 1)) {
                *a += v;
            }
        }
        if i >= r {
            for (a, v) in acc.iter_mut().zip(row(i - r)) {
                *a -= v;
            }
        }
    }
}

// ------------------------------------------------------------------ instrumental

/// The music note (Material Symbols `music_note`, 24-unit viewBox) as a polygon.
fn note_polygon() -> &'static [Pos2] {
    static NOTE: std::sync::OnceLock<Vec<Pos2>> = std::sync::OnceLock::new();
    NOTE.get_or_init(|| svg_path("M10 21q-1.65 0-2.825-1.175T6 17t1.175-2.825T10 13q.575 0 1.063.138t.937.412V4q0-.425.288-.712T13 3h4q.425 0 .713.288T18 4v2q0 .425-.288.713T17 7h-3v10q0 1.65-1.175 2.825T10 21"))
}

/// A minimal SVG path reader (M L H V Q T Z, absolute and relative) into a polyline.
fn svg_path(d: &str) -> Vec<Pos2> {
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, toks: &mut Vec<String>| {
        if !cur.is_empty() {
            toks.push(std::mem::take(cur));
        }
    };
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            flush(&mut cur, &mut toks);
            toks.push(c.to_string());
        } else if (c == '-' && !cur.is_empty() && !cur.ends_with('e')) || (c == '.' && cur.contains('.')) {
            // A sign, or a second decimal point, starts the next number.
            flush(&mut cur, &mut toks);
            cur.push(c);
        } else if c == ' ' || c == ',' {
            flush(&mut cur, &mut toks);
        } else {
            cur.push(c);
        }
    }
    flush(&mut cur, &mut toks);
    let mut out = Vec::new();
    let (mut p, mut start) = (pos2(0.0, 0.0), pos2(0.0, 0.0));
    let mut ctrl: Option<Pos2> = None;
    let mut i = 0;
    let mut cmd = 'M';
    let num = |toks: &[String], i: &mut usize| -> f32 {
        let v = toks.get(*i).and_then(|t| t.parse().ok()).unwrap_or(0.0);
        *i += 1;
        v
    };
    let quad = |out: &mut Vec<Pos2>, a: Pos2, c: Pos2, b: Pos2| {
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            let u = 1.0 - t;
            out.push(pos2(u * u * a.x + 2.0 * u * t * c.x + t * t * b.x, u * u * a.y + 2.0 * u * t * c.y + t * t * b.y));
        }
    };
    while i < toks.len() {
        if toks[i].chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            cmd = toks[i].chars().next().unwrap();
            i += 1;
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { p.to_vec2() } else { Vec2::ZERO };
        match cmd.to_ascii_uppercase() {
            'M' => {
                p = pos2(num(&toks, &mut i), num(&toks, &mut i)) + base;
                start = p;
                out.push(p);
                cmd = if rel { 'l' } else { 'L' };
                ctrl = None;
            }
            'L' => {
                p = pos2(num(&toks, &mut i), num(&toks, &mut i)) + base;
                out.push(p);
                ctrl = None;
            }
            'H' => {
                let x = num(&toks, &mut i);
                p = pos2(if rel { p.x + x } else { x }, p.y);
                out.push(p);
                ctrl = None;
            }
            'V' => {
                let y = num(&toks, &mut i);
                p = pos2(p.x, if rel { p.y + y } else { y });
                out.push(p);
                ctrl = None;
            }
            'Q' => {
                let c = pos2(num(&toks, &mut i), num(&toks, &mut i)) + base;
                let b = pos2(num(&toks, &mut i), num(&toks, &mut i)) + base;
                quad(&mut out, p, c, b);
                ctrl = Some(c);
                p = b;
            }
            'T' => {
                let c = ctrl.map_or(p, |c| p + (p - c));
                let b = pos2(num(&toks, &mut i), num(&toks, &mut i)) + base;
                quad(&mut out, p, c, b);
                ctrl = Some(c);
                p = b;
            }
            'Z' => {
                p = start;
                out.push(p);
                ctrl = None;
            }
            _ => i += 1,
        }
    }
    out
}

fn point_in_polygon(poly: &[Pos2], p: Pos2) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// The wave's top edge at viewBox x, morphing between the two paths (`m`: 0 high, 1 low)
/// and flattened toward its base (y = 4) by `flatten`.
fn wave_y(x: f32, m: f32, flatten: f32) -> f32 {
    // `M -4 3 Q 1 2 5 3 Q 10 4 14 3 Q 18 2 22 3 Q 26 4 30 3`; the low path mirrors the
    // control points around y = 3. Matching command lists interpolate point by point.
    let segs: [(f32, f32, f32, f32); 4] = [(-4.0, 1.0, 5.0, 2.0), (5.0, 10.0, 14.0, 4.0), (14.0, 18.0, 22.0, 2.0), (22.0, 26.0, 30.0, 4.0)];
    let (a, c, b, high) = *segs.iter().find(|s| x <= s.2).unwrap_or(&segs[3]);
    // x(t) = (1-t)^2 a + 2(1-t)t c + t^2 b; solve for t in [0, 1].
    let qa = a - 2.0 * c + b;
    let qb = 2.0 * (c - a);
    let qc = a - x;
    let t = if qa.abs() < 1e-6 {
        -qc / qb
    } else {
        let disc = (qb * qb - 4.0 * qa * qc).max(0.0).sqrt();
        let t1 = (-qb + disc) / (2.0 * qa);
        let t2 = (-qb - disc) / (2.0 * qa);
        if (0.0..=1.0).contains(&t1) { t1 } else { t2 }
    }
    .clamp(0.0, 1.0);
    let cy = lerp(high, 6.0 - high, m);
    let y = (1.0 - t) * (1.0 - t) * 3.0 + 2.0 * (1.0 - t) * t * cy + t * t * 3.0;
    4.0 - (4.0 - y) * flatten
}

#[allow(clippy::too_many_arguments)]
fn paint_instrumental(painter: &egui::Painter, glow: &mut Glow, ctx: &egui::Context, cfg: &Cfg, b: &Block, xf: &Xf, t: f64, now: f64, st: LineState, dim: f32, content_w: f32, blur: f32) -> bool {
    let em = cfg.inst_em();
    if cfg.instrumental != Instrumental::Note {
        return paint_break(painter, cfg, b, xf, t, now, st, dim, content_w, blur);
    }
    // The icon: one em tall, 4/3 em wide, pulled 1/3 em toward the edge; viewBox 24 centred in it.
    let box_x = match b.align {
        Align::Left => -em / 3.0,
        Align::Right => content_w - em,
        Align::Center => (content_w - em * 4.0 / 3.0) * 0.5,
    };
    let row_h = cfg.line_h();
    let top = cfg.padding + (row_h - em) * 0.5;
    let unit = em / 24.0;
    let vb_origin = pos2(box_x + (em * 4.0 / 3.0 - em) * 0.5, top);
    let to_screen = |p: Pos2| xf.point(vb_origin + p.to_vec2() * unit);
    let e = t - b.start;
    let d = b.dur.max(0.001);
    // Fill opacity: in over 150 ms from the start, out over 0.5 s after the line.
    let mut fill_a = if st.selected && e >= 0.0 { EASE.at((e / 0.15) as f32) } else { 0.0 };
    if let Some(x) = st.exit {
        fill_a = 1.0 - EASE.at(((now - x) / FADE_OUT) as f32);
    }
    // In steps of a fraction of a pixel: between them the textures below are kept.
    let p = ((e / d).clamp(0.0, 1.0) as f32 * 128.0).round() / 128.0;
    // Clip: translateY(78%) -> translateY(-4%) of the 24-unit box, linear; the wave
    // flattens (scaleY 1.2 -> 0, ease-in) and morphs high <-> low every 1.25 s.
    let travel = lerp(0.78, -0.04, p) * 24.0;
    let flatten = lerp(1.2, 0.0, EASE_IN.at(p));
    let phase = ((e.max(0.0) % 1.25) / 1.25) as f32;
    let m = (EASE_IN_OUT.at(if phase < 0.5 { phase * 2.0 } else { (1.0 - phase) * 2.0 }) * 8.0).round() / 8.0;
    let sz =(em * ctx.pixels_per_point()).ceil() as usize + 2;
    let rect = Rect::from_min_max(to_screen(pos2(0.0, 0.0)), to_screen(pos2(24.0, 24.0)));
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let note_tex = glow.note_texture(ctx, sz);
    painter.image(note_tex, rect, full, theme::with_alpha(Color32::WHITE, dim));
    if fill_a > 0.0 {
        // `feGaussianBlur stdDeviation=5` (viewBox units) at 0.6 under the fill.
        let sigma = 5.0 * sz as f32 / 24.0;
        let pad = (sigma * 3.0).ceil() as usize;
        let gpad = pad as f32 / sz as f32 * 24.0;
        let grect = Rect::from_min_max(to_screen(pos2(-gpad, -gpad)), to_screen(pos2(24.0 + gpad, 24.0 + gpad)));
        let key = (sz, (p * 128.0).round() as u32, (m * 8.0).round() as u32);
        let ((gt, guv), (ft, fuv)) = match glow.note_images(ctx, key) {
            Some(images) => images,
            None => {
                let mask = glow.note_mask(sz);
                let mut fill = vec![0.0f32; sz * sz];
                for y in 0..sz {
                    for x in 0..sz {
                        let v = mask[y * sz + x];
                        if v <= 0.0 {
                            continue;
                        }
                        let q = pos2((x as f32 + 0.5) / sz as f32 * 24.0, (y as f32 + 0.5) / sz as f32 * 24.0);
                        // The clip is the wave shape plus the rect under it (y >= 3.9), moved down.
                        if q.y >= wave_y(q.x, m, flatten).min(3.9) + travel {
                            fill[y * sz + x] = v;
                        }
                    }
                }
                let gw = sz + pad * 2;
                let mut g = vec![0.0f32; gw * gw];
                for y in 0..sz {
                    for x in 0..sz {
                        g[(y + pad) * gw + x + pad] = fill[y * sz + x];
                    }
                }
                gaussian(&mut g, gw, gw, sigma, &mut glow.scratch.blur);
                let under = glow.set_tex(ctx, 1, mask_image(&g, gw, 0.6));
                let over = glow.set_tex(ctx, 2, mask_image(&fill, sz, 1.0));
                glow.note_fill = Some(key);
                (under, over)
            }
        };
        painter.image(gt, grect, guv, theme::with_alpha(cfg.active, fill_a));
        painter.image(ft, rect, fuv, theme::with_alpha(cfg.active, fill_a));
    }
    (st.selected && e >= 0.0 && e <= d) || st.exit.is_some()
}

fn mask_image(v: &[f32], w: usize, a: f32) -> ColorImage {
    ColorImage {
        size: [w, v.len() / w],
        source_size: vec2(w as f32, (v.len() / w) as f32),
        pixels: v
            .iter()
            .map(|v| {
                let q = ((v * a).clamp(0.0, 1.0) * 255.0).round() as u8;
                Color32::from_rgba_premultiplied(q, q, q, q)
            })
            .collect(),
    }
}

impl Glow {
    /// The note's coverage at `sz` pixels square (2x2 supersampled), cached.
    fn note_mask(&mut self, sz: usize) -> Arc<Vec<f32>> {
        if let Some((s, m)) = &self.note
            && *s == sz
        {
            return m.clone();
        }
        let poly = note_polygon();
        let mut out = vec![0.0f32; sz * sz];
        for y in 0..sz {
            for x in 0..sz {
                let mut c = 0;
                for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let q = pos2((x as f32 + ox) / sz as f32 * 24.0, (y as f32 + oy) / sz as f32 * 24.0);
                    if point_in_polygon(poly, q) {
                        c += 1;
                    }
                }
                out[y * sz + x] = c as f32 / 4.0;
            }
        }
        let m = Arc::new(out);
        self.note = Some((sz, m.clone()));
        m
    }

    fn note_texture(&mut self, ctx: &egui::Context, sz: usize) -> TextureId {
        if let Some((s, t)) = &self.note_tex
            && *s == sz
        {
            return t.id();
        }
        let mask = self.note_mask(sz);
        let t = ctx.load_texture("lyric-note", mask_image(&mask, sz, 1.0), TextureOptions::LINEAR);
        let id = t.id();
        self.note_tex = Some((sz, t));
        id
    }

    /// The note's glow and fill as last drawn, if that's what `key` asks for.
    fn note_images(&mut self, ctx: &egui::Context, key: (usize, u32, u32)) -> Option<((TextureId, Rect), (TextureId, Rect))> {
        if self.note_fill != Some(key) {
            return None;
        }
        let now = ctx.input(|i| i.time);
        let mut kept = |slot: u32| {
            self.textures.get_mut(&(u64::MAX, usize::MAX, slot, 0)).map(|(s, used)| {
                *used = now;
                (s.tex.id(), s.uv())
            })
        };
        Some((kept(1)?, kept(2)?))
    }

    /// The instrumental note's fill or glow this frame, and the part of the texture it covers.
    fn set_tex(&mut self, ctx: &egui::Context, slot: u32, img: ColorImage) -> (TextureId, Rect) {
        let key = (u64::MAX, usize::MAX, slot, 0);
        let now = ctx.input(|i| i.time);
        let old = self.textures.remove(&key).map(|(s, _)| s);
        let s = self.upload(ctx, old, img, "lyric-instrumental");
        let out = (s.tex.id(), s.uv());
        self.textures.insert(key, (s, now));
        out
    }
}

/// Dev hook: YTM_LYR_OFF=glow,blur,view leaves those parts out (memory breakdowns).
pub fn dev_off(what: &str) -> bool {
    static OFF: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    OFF.get_or_init(|| std::env::var("YTM_LYR_OFF").unwrap_or_default()).split(',').any(|x| x == what)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn romanized_lines_keep_timing_and_fall_back_to_the_original() {
        use crate::lyrics::{Line, Lyrics, Part, Provider, Sync};
        let part = |start, text: &str| Part { start, dur: 400, text: text.to_owned(), bg: false };
        let lines = vec![
            // Shipped with its own timing.
            Line { start: 0, dur: 800, text: "君に".into(), parts: vec![part(0, "君"), part(400, "に")], romanization: Some("kimi ni".into()), timed_roman: vec![part(0, "kimi "), part(400, "ni")], ..Default::default() },
            // Only the translation service's, untimed.
            Line { start: 1000, dur: 800, text: "会いたい".into(), parts: vec![part(1000, "会い"), part(1400, "たい")], ..Default::default() },
            Line { start: 2000, dur: 800, text: "hello".into(), parts: vec![part(2000, "hello")], ..Default::default() },
        ];
        let lyrics = Lyrics { lines, sync: Sync::Word, provider: Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
        let extras = crate::translate::Extras { roman: vec![None, Some("ai tai".into()), Some("hello".into())], trans: vec![], detected_lang: None, lines_hash: 0 };
        let extras = super::super::LyricsExtras {
            video_id: "v".to_owned(),
            source: Provider::BLyricsRich.key().to_owned(),
            asked_target: "en".to_owned(),
            target: "en".to_owned(),
            extras,
            generation: 1,
        };
        let (roman, _) = super::super::nowplaying::decorations(true, false, "en", Some(&extras), "v", &lyrics);
        let displayed = |i: usize, only| main_line(&lyrics.lines[i], roman[i], only);
        assert!(displayed(0, false).is_none());
        let timed = displayed(0, true).unwrap();
        assert_eq!(timed.text, "kimi ni");
        assert_eq!(timed.parts, lyrics.lines[0].timed_roman);
        let untimed = displayed(1, true).unwrap();
        assert_eq!(untimed.text, "ai tai");
        let word = |start, dur, text: &str| Part { start, dur, text: text.to_owned(), bg: false };
        assert_eq!(untimed.parts, vec![word(1000, 320, "ai "), word(1320, 480, "tai")]);
        assert!(displayed(2, true).is_none());
        let (off, _) = super::super::nowplaying::decorations(false, false, "en", Some(&extras), "v", &lyrics);
        assert!(main_line(&lyrics.lines[0], off[0], true).is_none());
        assert_eq!(lyrics.lines[0].text, "君に");
    }

    #[test]
    fn spread_romanization_spaces_take_no_singing_time() {
        let part = |start, dur, text: &str| crate::lyrics::Part { start, dur, text: text.to_owned(), bg: false };
        assert_eq!(spread(" ai  tai", 0, 500), vec![part(0, 200, " ai  "), part(200, 300, "tai")]);
    }

    #[test]
    fn romanized_only_keeps_missing_blank_and_instrumental_lines() {
        let mut lyrics = Lyrics {
            lines: vec![
                Line { text: "朝".into(), romanization: Some("asa".into()), start: 500, dur: 700, ..Default::default() },
                Line { text: "夜".into(), romanization: Some("  ".into()), ..Default::default() },
                Line { instrumental: true, romanization: Some("music".into()), ..Default::default() },
            ],
            sync: Sync::Line, provider: crate::lyrics::Provider::BLyricsSynced, language: None, songwriters: vec![], unison: None,
        };
        let (roman, _) = super::super::nowplaying::decorations(true, false, "en", None, "v", &lyrics);
        let line = main_line(&lyrics.lines[0], roman[0], true).unwrap();
        assert_eq!((line.text.as_str(), line.start, line.dur), ("asa", 500, 700));
        assert!(line.parts.is_empty());
        assert!(roman[1].is_none() && roman[2].is_none());
        lyrics.lines[0].romanization = None;
        let (roman, _) = super::super::nowplaying::decorations(true, false, "en", None, "v", &lyrics);
        assert!(main_line(&lyrics.lines[0], roman[0], true).is_none());
    }

    #[test]
    fn romanized_lyrics_have_one_text_per_line() {
        let part = |start, text: &str| crate::lyrics::Part { start, dur: 400, text: text.to_owned(), bg: false };
        let shipped = Line { start: 1000, dur: 800, text: "君に".into(), parts: vec![part(1000, "君"), part(1400, "に")], romanization: Some("kimi ni".into()), timed_roman: vec![part(1000, "kimi "), part(1400, "ni")], ..Default::default() };
        let line = |start, text: &str| Line { start, dur: 500, text: text.into(), ..Default::default() };
        let lines = vec![shipped, line(2000, "会いたい"), line(2500, "夜"), line(3000, "hello")];
        let lyrics = Lyrics { lines, sync: Sync::Word, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
        let extras = crate::translate::Extras { roman: vec![None, Some("ai tai".into()), None, Some("hello".into())], trans: vec![], detected_lang: None, lines_hash: 0 };
        let romanized = super::super::nowplaying::romanized(&lyrics, Some(&extras));
        // The words the lyrics came with keep their times, and a line without a
        // romanization its own text.
        let sent = "[00:01.00]<00:01.00>kimi <00:01.40>ni<00:01.80>\n[00:02.00]ai tai\n[00:02.50]夜\n[00:03.00]hello\n[00:03.50]";
        assert_eq!(crate::lyrics::to_word_lrc(&romanized, 0), sent);
        assert_eq!(lyrics.lines[0].text, "君に");
    }

    /// When a romanization replaces a line it keeps the app font, as
    /// Settings promises for romanizations, while lyric lines take the lyrics font.
    #[test]
    fn a_romanization_sung_in_place_keeps_the_app_font() {
        let mut cfg = Cfg::new(&LyricStyle::default(), Color32::WHITE, 600.0, 600.0, 500.0, false, Own::default(), false);
        (cfg.font, cfg.lyric_font) = ("DM Sans".into(), "Figtree".into());
        let family = |f: FontId| match f.family {
            egui::FontFamily::Name(n) => n.to_string(),
            _ => String::new(),
        };
        let lyric = family(cfg.main_font("kimi ni", false));
        let roman = family(cfg.main_font("kimi ni", true));
        assert!(lyric.starts_with("figtree-"), "{lyric}");
        assert!(roman.starts_with("dmsans-"), "{roman}");
        assert!(family(cfg.bg_font("ai tai", true)).starts_with("dmsans-"));
        assert!(family(cfg.bg_font("ai tai", false)).starts_with("figtree-"));
    }

    #[test]
    fn slots_are_rewritten_in_place() {
        let ctx = egui::Context::default();
        let img = |w: usize, h: usize| ColorImage::filled([w, h], Color32::WHITE);
        let mut g = Glow::default();
        let a = g.upload(&ctx, None, img(100, 40), "t");
        assert_eq!(a.size, [128, 64]);
        let id = a.tex.id();
        // Smaller, and a little bigger within the slot: the same texture, drawn in part.
        let b = g.upload(&ctx, Some(a), img(60, 30), "t");
        assert_eq!((b.tex.id(), b.used), (id, [60, 30]));
        assert_eq!(b.uv().max, pos2(60.0 / 128.0, 30.0 / 64.0));
        let c = g.upload(&ctx, Some(b), img(120, 60), "t");
        assert_eq!(c.tex.id(), id);
        // Outgrown: a new texture; the old one is kept for the next image that fits it.
        let d = g.upload(&ctx, Some(c), img(300, 40), "t");
        assert_ne!(d.tex.id(), id);
        assert_eq!(g.spare.len(), 1);
        let e = g.upload(&ctx, None, img(90, 50), "t");
        assert_eq!(e.tex.id(), id);
        // Far too big for a small image: not reused.
        let f = g.upload(&ctx, Some(d), img(10, 10), "t");
        assert_eq!(f.size, [64, 64]);
    }

    #[test]
    fn word_glyph_scratch_reuse_drops_old_glyphs_and_positions() {
        let ctx = shot_ctx();
        let cfg = Cfg::new(&LyricStyle::default(), Color32::WHITE, 600.0, 600.0, 500.0, false, Own::default(), false);
        let lit = LitState::new(&cfg, LineState::default(), 0.5, 0.5, false, 0.0);
        let make_word = |text: &str, pos| Word {
            text: text.into(),
            font: FontId::proportional(20.0),
            start: 0.0,
            dur: 1.0,
            line_synced: false,
            bg: false,
            long: false,
            pos,
            w: 100.0,
            h: 24.0,
            group: 0,
            letters: true,
            rtl: false,
            spacing: 0.0,
            galley: std::sync::OnceLock::new(),
        };
        let word_quads = |quads: &[GlyphQuad]| quads.iter().map(|q| (q.rect, q.uv, q.letter, q.letters)).collect::<Vec<_>>();
        ctx.run_ui(Default::default(), |ui| {
            let long = make_word("MMMMMMMM", Pos2::ZERO);
            let short = make_word("i", pos2(123.0, 45.0));
            let _ = long.galley(ui.ctx());
            let _ = short.galley(ui.ctx());
            let atlas = ui.ctx().fonts(|fv| fv.font_image_size());
            let mut scratch = Vec::new();
            word_glyphs(ui.ctx(), &long, &lit, &cfg, None, atlas, &mut scratch);
            let old = word_quads(&scratch);
            let mut fresh = Vec::new();
            word_glyphs(ui.ctx(), &short, &lit, &cfg, None, atlas, &mut fresh);
            word_glyphs(ui.ctx(), &short, &lit, &cfg, None, atlas, &mut scratch);
            assert!(old.len() > fresh.len());
            assert_ne!(scratch[0].rect, old[0].0);
            assert_eq!(word_quads(&scratch), word_quads(&fresh));
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn bezier_matches_css_ease() {
        // Reference values of CSS `ease` (cubic-bezier(0.25, 0.1, 0.25, 1)).
        assert!((EASE.at(0.5) - 0.8024).abs() < 0.002);
        assert!((EASE.at(0.25) - 0.4094).abs() < 0.002);
        assert!((EASE_IN.at(0.5) - 0.3153).abs() < 0.002);
        assert_eq!(EASE.at(0.0), 0.0);
        assert_eq!(EASE.at(1.0), 1.0);
    }

    #[test]
    fn parts_split_on_spaces_with_prorated_time() {
        let p = Part { start: 1000, dur: 1000, text: "ab cd".into(), bg: false };
        let t = split_part(&p);
        assert_eq!(t.len(), 3);
        assert!((t[0].start - 1.0).abs() < 1e-9 && (t[0].dur - 0.5).abs() < 1e-9);
        assert!(t[1].space);
        assert!((t[2].start - 1.5).abs() < 1e-9);
    }

    #[test]
    fn rtl_lines_run_from_the_right() {
        let mut fonts = egui::epaint::text::Fonts::new(Default::default(), egui::FontDefinitions::default());
        let mut fv = fonts.with_pixels_per_point(1.0);
        let font = FontId::proportional(20.0);
        let line = |text: &str| line_synced_parts(&Line { start: 0, dur: 1000, text: text.into(), ..Default::default() }).iter().flat_map(split_part).collect::<Vec<_>>();
        let x = |f: &Flow, word: &str| f.words.iter().find(|w| w.text == word).unwrap().pos.x;
        // Hebrew reads from the right; the English inside it keeps its order.
        let f = flow(&mut fv, line("שלום עולם hello world"), &font, 1000.0, 27.0, Align::Right, true, 0.0, 0.0);
        assert!(x(&f, "שלום") > x(&f, "עולם"));
        assert!(x(&f, "עולם") > x(&f, "world"));
        assert!(x(&f, "world") > x(&f, "hello"));
        // An English line with a Hebrew phrase: only the phrase turns around.
        let f = flow(&mut fv, line("my song שלום עולם remix"), &font, 1000.0, 27.0, Align::Left, false, 0.0, 0.0);
        assert!(x(&f, "song") < x(&f, "עולם") && x(&f, "עולם") < x(&f, "שלום") && x(&f, "שלום") < x(&f, "remix"));
        // A long line wraps instead of running past the edge.
        let f = flow(&mut fv, line(&"word ".repeat(40)), &font, 300.0, 27.0, Align::Left, false, 0.0, 0.0);
        assert!(f.height > 27.0 && f.words.iter().all(|w| w.pos.x + w.w <= 300.0 + 0.5));
    }

    /// A vowel sign or a joined consonant laid out by itself is drawn on a dotted circle.
    #[test]
    fn a_word_too_wide_breaks_between_whole_letters() {
        let mut fonts = egui::epaint::text::Fonts::new(Default::default(), egui::FontDefinitions::default());
        let mut fv = fonts.with_pixels_per_point(1.0);
        let mut words = |text: &str| -> Vec<String> {
            let toks = split_part(&Part { start: 0, dur: 1000, text: text.into(), bg: false });
            let f = flow(&mut fv, toks, &FontId::proportional(20.0), 1.0, 27.0, Align::Left, false, 0.0, 0.0);
            assert!((f.words.iter().map(|w| w.dur).sum::<f64>() - 1.0).abs() < 1e-9, "{text}: its letters share its time");
            f.words.into_iter().map(|w| w.text).collect()
        };
        assert_eq!(words("ప్రేమించు"), ["ప్రే", "మిం", "చు"]);
        assert_eq!(words("లక్ష్మి"), ["ల", "క్ష్మి"]);
        assert_eq!(words("世界"), ["世", "界"]);
    }

    #[test]
    fn telugu_words_light_up_whole() {
        let mut fonts = egui::epaint::text::Fonts::new(Default::default(), egui::FontDefinitions::default());
        let mut fv = fonts.with_pixels_per_point(1.0);
        let mut by_letter = |text: &str| {
            let toks = split_part(&Part { start: 0, dur: 1000, text: text.into(), bg: false });
            flow(&mut fv, toks, &FontId::proportional(20.0), 1000.0, 27.0, Align::Left, false, 0.0, 0.0).words[0].letters
        };
        assert!(!by_letter("లక్ష్మి"));
        assert!(by_letter("love") && by_letter("世界"));
    }

    /// Where each word of a two-word RTL phrase lands, laid out as before and as now, with
    /// the app's fonts: the first word belongs on the right (the old layout put it left).
    /// Needs the system fonts the app falls back to for Hebrew and Arabic.
    /// `cargo test --release -- --ignored rtl_word_positions --nocapture`
    #[test]
    #[ignore]
    fn rtl_word_positions() {
        let ctx = shot_ctx();
        let font = crate::theme::semibold(26.0);
        for (a, b) in [("אבג", "דהו"), ("عمر", "دياب")] {
            let text = format!("{a} {b}");
            let mean = |g: &Galley, w: &str| {
                let xs: Vec<f32> = g.rows.iter().flat_map(|r| r.row.glyphs.iter()).filter(|gl| w.contains(gl.chr)).map(|gl| gl.pos.x).collect();
                xs.iter().sum::<f32>() / xs.len().max(1) as f32
            };
            let (before, after) = ctx.fonts_mut(|f| (f.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE), f.layout_job(crate::bidi::job(&text, font.clone(), Color32::WHITE))));
            println!("{text}: before first word x {:.0}, second {:.0} | after first {:.0}, second {:.0}", mean(&before, a), mean(&before, b), mean(&after, a), mean(&after, b));
            assert!(mean(&after, a) > mean(&after, b), "{text}: the first word should be on the right");
        }
    }

    /// A theme's romanized and translated lines: as before unless it says otherwise, then in
    /// its colours, at its sizes, with or without the pill.
    #[test]
    fn romanization_and_translation_take_the_themes_look() {
        let ctx = shot_ctx();
        let line = Line { start: 0, dur: 2000, text: "こんにちは 世界".into(), ..Default::default() };
        let block = |s: &LyricStyle| {
            let cfg = Cfg::new(s, Color32::RED, 800.0, 800.0, 800.0, false, Own::default(), false);
            let b = ctx.fonts_mut(|fv| build_block(fv, &cfg, &line, 0, 800.0, Some(Roman::Text("konnichiwa sekai")), Some("hello world"), None, false));
            (cfg, b)
        };
        let size = |d: &Deco| match &d.body {
            DecoBody::Text(_, f) => f.size,
            DecoBody::Timed { .. } => unreachable!(),
        };

        let plain = LyricStyle::default();
        let (cfg, b) = block(&plain);
        assert_eq!((cfg.roman, cfg.trans), ((Color32::WHITE, 0.6, 1.0), (Color32::WHITE, 0.6, 1.0)));
        assert_eq!((cfg.pill_fill.1, cfg.pill_line.1), (0.05, 0.1));
        let (roman, trans) = (&b.decos[0], &b.decos[1]);
        assert!(roman.roman && roman.pill && roman.inset.x > 1.0);
        assert!(!trans.roman && !trans.pill && trans.inset == Vec2::ZERO);
        let (roman_size, trans_size) = (size(roman), size(trans));
        // Blurred, the line is one picture tinted whole, pill and all, as it always was.
        assert_eq!(cfg.blur_layers(&b.decos).collect::<Vec<_>>(), [(Layer::Line, None)]);
        assert_eq!(cfg.pill_alphas(Layer::Line), [0.05, 0.1]);
        assert_eq!((cfg.text_layer(true), cfg.text_layer(false)), (Layer::Line, Layer::Line));
        let plain_key = cfg.deco_key();

        let styled = LyricStyle {
            roman_color: "accent".into(),
            roman_alpha: 0.9,
            trans_color: "#00ff00".into(),
            trans_scale: 1.5,
            roman_pill: false,
            trans_pill: true,
            pill_color: "#0000ff".into(),
            ..LyricStyle::default()
        };
        let (cfg, b) = block(&styled);
        assert_eq!(cfg.roman, (Color32::RED, 0.9, 1.0));
        assert_eq!(cfg.trans.0, Color32::from_rgb(0, 255, 0));
        assert_eq!(cfg.pill_fill.0, Color32::from_rgb(0, 0, 255));
        let (roman, trans) = (&b.decos[0], &b.decos[1]);
        assert!(!roman.pill && roman.inset == Vec2::ZERO && size(roman) == roman_size);
        assert!(trans.pill && trans.inset.x > 1.0);
        assert!((size(trans) - trans_size * 1.5).abs() < 0.01);
        // The pill's text sits inside it, and the pill around it.
        assert!(trans.rect.width() > trans.inset.x * 2.0);

        // Blurred, what has a colour of its own is a picture of its own in that colour, under
        // or over the line's; the outline, still white, stays in the line's.
        let (blue, green) = (Color32::from_rgb(0, 0, 255), Color32::from_rgb(0, 255, 0));
        assert_eq!(cfg.blur_layers(&b.decos).collect::<Vec<_>>(), [(Layer::PillFill, Some(blue)), (Layer::Line, None), (Layer::Roman, Some(Color32::RED)), (Layer::Trans, Some(green))]);
        assert_eq!((cfg.text_layer(true), cfg.text_layer(false)), (Layer::Roman, Layer::Trans));
        assert_eq!((cfg.pill_alphas(Layer::PillFill), cfg.pill_alphas(Layer::Line), cfg.pill_alphas(Layer::PillLine)), ([0.05, 0.0], [0.0, 0.1], [0.0, 0.0]));
        // And those pictures aren't the ones kept from the plain look.
        assert_ne!(cfg.deco_key(), plain_key);
        for other in [LyricStyle { trans_scale: 1.5, ..LyricStyle::default() }, LyricStyle { pill_alpha: 0.8, ..LyricStyle::default() }, LyricStyle { roman_alpha: 0.9, ..LyricStyle::default() }, LyricStyle { roman_pill: false, ..LyricStyle::default() }] {
            assert_ne!(block(&other).0.deco_key(), plain_key);
        }
        // A line with nothing of the kind has no picture for it.
        let bare = ctx.fonts_mut(|fv| build_block(fv, &cfg, &line, 0, 800.0, None, None, None, false));
        assert_eq!(cfg.blur_layers(&bare.decos).collect::<Vec<_>>(), [(Layer::Line, None)]);
        // The mini card's ink is every part's colour: one picture again.
        let inked = Cfg::new(&styled, Color32::RED, 800.0, 800.0, 800.0, false, Own { ink: Some(Color32::BLACK), ..Own::default() }, false);
        assert_eq!(inked.blur_layers(&b.decos).collect::<Vec<_>>(), [(Layer::Line, None)]);
        assert_eq!(inked.pill_alphas(Layer::Line), [0.05, 0.1]);

        // An outline of its own colour is over the fill, as on a sharp line: the fill, white
        // and tinted like the line still, is a picture under it, out of the line's.
        let (cfg, b) = block(&LyricStyle { pill_alpha: 0.9, pill_line_color: "#ff0000".into(), pill_line_alpha: 1.0, ..LyricStyle::default() });
        assert_eq!(cfg.blur_layers(&b.decos).collect::<Vec<_>>(), [(Layer::PillFill, None), (Layer::PillLine, Some(Color32::RED)), (Layer::Line, None)]);
        assert_eq!((cfg.pill_alphas(Layer::PillFill), cfg.pill_alphas(Layer::PillLine), cfg.pill_alphas(Layer::Line)), ([0.9, 0.0], [0.0, 1.0], [0.0, 0.0]));
        // One that isn't drawn takes nothing out of the line's.
        let (cfg, b) = block(&LyricStyle { pill_line_color: "#ff0000".into(), pill_line_alpha: 0.0, ..LyricStyle::default() });
        assert_eq!(cfg.blur_layers(&b.decos).collect::<Vec<_>>(), [(Layer::Line, None)]);
        assert_eq!(cfg.pill_alphas(Layer::Line), [0.05, 0.0]);
        // A fill of its own colour alone: under the line's picture, which has the outline.
        let (cfg, b) = block(&LyricStyle { pill_color: "#0000ff".into(), ..LyricStyle::default() });
        assert_eq!(cfg.blur_layers(&b.decos).collect::<Vec<_>>(), [(Layer::PillFill, Some(blue)), (Layer::Line, None)]);
        assert_eq!((cfg.pill_alphas(Layer::PillFill), cfg.pill_alphas(Layer::PillLine), cfg.pill_alphas(Layer::Line)), ([0.05, 0.0], [0.0, 0.0], [0.0, 0.1]));
        // Both: the fill, the outline, then the line.
        let (cfg, b) = block(&LyricStyle { pill_color: "#0000ff".into(), pill_line_color: "#ff0000".into(), ..LyricStyle::default() });
        assert_eq!(cfg.blur_layers(&b.decos).collect::<Vec<_>>(), [(Layer::PillFill, Some(blue)), (Layer::PillLine, Some(Color32::RED)), (Layer::Line, None)]);

        // A pill's fill alone comes out as a picture: the fill's alpha, no outline's.
        let job = |alphas| GlowJob {
            key: (0, 0, 0, 0),
            quads: Vec::new(),
            word: Rect::NOTHING,
            look: WordLook { opacity: 1.0, start: 2.0, end: 3.0, glow: 0.0, glow_alpha: 0.0 },
            by_letter: false,
            rtl: false,
            radius: 1.0,
            pills: vec![(Rect::from_min_size(pos2(0.0, 0.0), vec2(80.0, 40.0)), 8.0, alphas)],
            color: Color32::WHITE,
            layer: ShapeIdx(0),
        };
        let none = Coverage { size: [1, 1], alpha: vec![0] };
        let middle = |alphas| {
            let (img, _) = rasterize_glow(&none, &job(alphas), 1.0, &mut Scratch::default()).unwrap();
            img.pixels[img.size[1] / 2 * img.size[0] + img.size[0] / 2].a()
        };
        assert_eq!((middle([0.8, 0.0]), middle([0.0, 0.5])), (204, 0));
    }

    /// Paused, the view settles and then asks for no frames, however long the gaps
    /// between the frames something else wakes it for.
    #[test]
    fn paused_lyrics_stop_asking_for_frames() {
        let ctx = shot_ctx();
        let words = |at: i32| (0..4).map(|k| Part { start: at + k * 1000, dur: 900, text: format!("word{k} "), bg: false }).collect::<Vec<_>>();
        let lines: Vec<Line> = (0..6).map(|i| Line { start: i * 4000, dur: 3900, text: "word0 word1 word2 word3".into(), parts: words(i * 4000), ..Default::default() }).collect();
        let lyrics = Lyrics { lines, sync: Sync::Word, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle::default()));
        let mut view = View::default();
        // (frame time, song time, playing) → whether it asked for another frame soon.
        let mut frame = |now: f64, t: f64, playing: bool| {
            let input = egui::RawInput { time: Some(now), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
            let mut animating = false;
            let mut out = ctx.run_ui(input, |ui| {
                let n = lyrics.lines.len();
                let f = Frame { lyrics: &lyrics, key: 1, roman: (0..n).map(|_| None).collect(), trans: vec![None; n], roman_only: false, t, playing, now, rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 500.0)), style, accent: Color32::RED, centered: false, own: Own::default(), fullscreen: false, glass_chip: None, quick_scroll: false, soft: false, copy_menu: false };
                animating = view.show(ui, f).animating;
            });
            out.textures_delta.clear();
            let delay = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(std::time::Duration::MAX, |v| v.repaint_delay);
            animating || delay < std::time::Duration::from_millis(500)
        };
        // Playing into the middle of a word, then paused there.
        let (mut now, t) = (100.0, 5.45);
        for k in 0..90 {
            frame(now, 4.0 + k as f64 / 60.0, true);
            now += 1.0 / 60.0;
        }
        let mut busy = true;
        for _ in 0..240 {
            busy = frame(now, t, false);
            now += 1.0 / 60.0;
        }
        assert!(!busy, "still asking for frames 4 s after pausing");
        // Woken now and then (a timer elsewhere, the pointer): each time, nothing to animate.
        for gap in [0.7, 2.0, 2.0, 5.0, 0.3, 2.0] {
            now += gap;
            assert!(!frame(now, t, false), "a frame {gap} s after the last one started animating again");
        }
    }

    /// The pill shows a line that wraps onto two rows whole, centred, for as long as it is
    /// sung; a line too tall to sit clear of its edges still rolls through it a row at a time.
    #[test]
    fn the_pill_shows_a_two_row_line_whole() {
        let ctx = shot_ctx();
        let words = |at: i32, n: i32| (0..n).map(|k| Part { start: at + k * 300, dur: 280, text: format!("word{k} "), bg: false }).collect::<Vec<_>>();
        let line = |at: i32, n: i32| {
            let parts = words(at, n);
            Line { start: at, dur: n * 300, text: parts.iter().map(|p| p.text.as_str()).collect::<String>().trim_end().into(), parts, ..Default::default() }
        };
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle::default()));
        let own = Own { size: Some(13.0), anchor: Some(0.5), padding: Some(0.0), follow: true, active_row: true, ..Own::default() };
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(245.0, 54.0));
        let line_h = 13.0 * style.line_height;
        // Frames at song times `ts`: the sung line's height and the scroll at each.
        let run_with_preview = |lyrics: &Lyrics, ts: &[f64], next_line: bool| {
            let own = Own { next_line, ..own };
            let mut view = View::default();
            let mut now = 100.0;
            ts.iter()
                .map(|&t| {
                    let input = egui::RawInput { time: Some(now), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
                    now += 1.0 / 60.0;
                    let mut active_h = 0.0;
                    let mut out = ctx.run_ui(input, |ui| {
                        let n = lyrics.lines.len();
                        let f = Frame { lyrics, key: 1, roman: (0..n).map(|_| None).collect(), trans: vec![None; n], roman_only: true, t, playing: true, now, rect, style, accent: Color32::RED, centered: false, own, fullscreen: false, glass_chip: None, quick_scroll: false, soft: false, copy_menu: false };
                        active_h = view.show(ui, f).active_h;
                    });
                    out.textures_delta.clear();
                    (active_h, view.scroll_top)
                })
                .collect::<Vec<_>>()
        };
        let run = |lyrics: &Lyrics, ts: &[f64]| run_with_preview(lyrics, ts, false);
        let lyr = |n: i32| Lyrics { lines: vec![line(1000, n)], sync: Sync::Word, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
        let mut pair = lyr(1);
        pair.lines.push(line(3000, 1));
        let seen = run_with_preview(&pair, &[1.05, 3.05], true);
        assert!((seen[0].0 - 2.0 * line_h).abs() < 0.5);
        assert!((seen[1].0 - line_h).abs() < 0.5);
        assert!(seen[1].1 > seen[0].1);
        assert!((run(&pair, &[1.05])[0].0 - line_h).abs() < 0.5);
        pair.lines[1] = line(3000, 40);
        // A multi-row upcoming line still previews its first row beneath a single-row current line.
        assert!((run_with_preview(&pair, &[1.05], true)[0].0 - 2.0 * line_h).abs() < 0.5);
        // The fewest words that wrap onto a second row with the fonts loaded: how many fit a
        // row depends on them, so it's found rather than assumed.
        let two_n = (2..40).find(|&n| run(&lyr(n), &[1.05])[0].0 > line_h * 1.5).expect("the pill never showed a two-row line whole");
        // Sung from its first word to its last, it shows whole and doesn't move.
        let end = 1.0 + two_n as f64 * 0.3;
        let seen = run(&lyr(two_n), &[1.05, (1.0 + end) / 2.0, end - 0.1]);
        let (h, top) = seen[0];
        assert!(h + 12.0 <= rect.height(), "a two-row line too tall for the pill: {h} (row {line_h})");
        for &(h2, top2) in &seen[1..] {
            assert_eq!(h2, h, "the whole line stopped showing");
            assert!((top2 - top).abs() < 0.5, "the two-row line scrolled: {top} → {top2}");
        }
        // Twice as many words make three rows or more, reaching the pill's faded edges: they
        // still page, a row at a time.
        let seen = run(&lyr(two_n * 2), &[1.05]);
        assert!((seen[0].0 - line_h).abs() < 0.5, "a three-row line should show a row at a time: {}", seen[0].0);
        // Too tall for the pill: the window shows one row and moves down with the singing.
        let long = lyr(40);
        let seen = run(&long, &[1.05, 12.5]);
        assert!((seen[0].0 - line_h).abs() < 0.5, "a tall line should show a row at a time: {}", seen[0].0);
        assert!(seen[1].1 > seen[0].1 + line_h, "a tall line didn't roll on: {} → {}", seen[0].1, seen[1].1);

        // Line-synced tall line with next-line preview on: the 2-row window must stay 2 rows
        // tall across the whole second-to-last row rather than shrinking mid-row as `row_y`
        // moves continuously, and only drop to 1 row once the last row is reached.
        let mut line_sync = lyr(two_n * 2);
        line_sync.sync = Sync::Line;
        line_sync.lines[0].parts.clear();
        let dur = line_sync.lines[0].dur as f64 / 1000.0;
        let samples: Vec<f64> = (1..40).map(|k| 1.0 + dur * (k as f64 / 40.0)).collect();
        let seen = run_with_preview(&line_sync, &samples, true);
        let two_row_frames = seen.iter().filter(|&&(h, _)| (h - 2.0 * line_h).abs() < 0.5).count();
        let one_row_frames = seen.iter().filter(|&&(h, _)| (h - line_h).abs() < 0.5).count();
        assert!(two_row_frames > 0, "line-synced tall line never showed a 2-row window");
        assert!(one_row_frames > 0, "line-synced tall line never reached its final 1-row window");
        assert_eq!(
            two_row_frames + one_row_frames,
            seen.len(),
            "line-synced tall line shrank to a fractional height mid-row: {:?}",
            seen.iter().map(|&(h, _)| h).collect::<Vec<_>>()
        );
    }

    /// The pill's line padding moves nothing it scrolls through: a line too tall for it turns
    /// to the same row at the same time as without, with the row being sung in the middle.
    #[test]
    fn the_pill_centers_the_sung_row_of_a_padded_tall_line() {
        let ctx = shot_ctx();
        let style = crate::preset::pill_lyrics();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(245.0, 54.0));
        let line_h = 13.0 * style.line_height;
        // Frames from just before a line of `n` words 0.3 s apart, starting at 1 s, to its end:
        // its rows, each word's, and at each frame the height shown and the middle of the view,
        // from the top of the line's text.
        let run = |n: i32, sync: Sync, padding: f32| {
            let words: Vec<Part> = (0..n).map(|k| Part { start: 1000 + k * 300, dur: 280, text: format!("word{k} "), bg: false }).collect();
            let text = words.iter().map(|p| p.text.as_str()).collect::<String>().trim_end().to_owned();
            let parts = if sync == Sync::Word { words } else { vec![] };
            let lyrics = Lyrics { lines: vec![Line { start: 1000, dur: n * 300, text, parts, ..Default::default() }], sync, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
            let own = Own { size: Some(13.0), anchor: Some(0.5), padding: Some(padding), follow: true, active_row: true, next_line: false, ..Own::default() };
            // The view runs this far ahead of the song.
            let ahead = if sync == Sync::Word { RICHSYNC_OFFSET } else { LINE_OFFSET };
            let mut view = View::default();
            let seen: Vec<(f64, f32, f32)> = (0..n * 18 + 30)
                .map(|k| {
                    let t = 0.5 + (k as f64 + 0.5) / 60.0;
                    let input = egui::RawInput { time: Some(100.0 + t), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
                    let mut active_h = 0.0;
                    let mut out = ctx.run_ui(input, |ui| {
                        let f = Frame { lyrics: &lyrics, key: 1, roman: vec![None], trans: vec![None], roman_only: true, t: t - ahead, playing: true, now: 100.0 + t, rect, style, accent: Color32::RED, centered: false, own, fullscreen: false, glass_chip: None, quick_scroll: false, soft: false, copy_menu: false };
                        active_h = view.show(ui, f).active_h;
                    });
                    out.textures_delta.clear();
                    let layout = view.layout.as_ref().unwrap();
                    (t, active_h, view.scroll_top + rect.height() * 0.5 - layout.pad_top - layout.blocks[0].top - padding)
                })
                .collect();
            let b = &view.layout.as_ref().unwrap().blocks[0];
            // When each word starts, and its row.
            let rows: Vec<(f64, f32)> = b.words.iter().map(|w| (w.start, ((w.pos.y - padding) / line_h).round())).collect();
            (((b.height - padding * 2.0) / line_h).round(), rows, seen)
        };
        for sync in [Sync::Word, Sync::Line] {
            let (rows, word_rows, seen) = run(40, sync, 6.0);
            let (_, _, bare) = run(40, sync, 0.0);
            assert!(rows >= 3.0, "{sync:?}: only {rows} rows");
            for (&(t, h, mid), &(_, _, bare_mid)) in seen.iter().zip(&bare) {
                assert!(t < 1.0 || (h - line_h - 12.0).abs() < 0.5, "{sync:?}: a tall line should show a row at a time: {h}");
                let row = if sync == Sync::Word { word_rows.iter().rfind(|w| w.0 <= t).map_or(0.0, |w| w.1) } else { ((t - 1.0) / 12.0 * rows as f64).floor().max(0.0) as f32 };
                let want = (row + 0.5) * line_h;
                // A word's box can sit part of a pixel off the middle of its row.
                assert!((mid - want).abs() < 1.0, "{sync:?} at {t:.2} s: row {row} is {} px off the middle", want - mid);
                assert!((mid - bare_mid).abs() < 0.5, "{sync:?} at {t:.2} s: {mid} with padding, {bare_mid} without");
            }
        }
        // Two rows and their padding still fit: shown whole and centered from start to end.
        let two = (2..40).find(|&n| run(n, Sync::Word, 6.0).0 == 2.0).expect("no line of two rows");
        for sync in [Sync::Word, Sync::Line] {
            for (t, h, mid) in run(two, sync, 6.0).2 {
                assert!((t < 1.0 || (h - 2.0 * line_h - 12.0).abs() < 0.5) && (mid - line_h).abs() < 0.5, "{sync:?} at {t:.2} s: {h} px shown, the middle at {mid}");
            }
        }
    }

    /// Background vocals after a tall line turn the pill to their own row. Ones sung over the
    /// line don't: the pill stays with the line's words instead of jumping between the two.
    #[test]
    fn the_pill_turns_to_background_vocals_only_after_the_lines_own_words() {
        let ctx = shot_ctx();
        let style = crate::preset::pill_lyrics();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(245.0, 54.0));
        // The rows the pill turned to, one after another, with background words from `at` ms.
        let rows = |at: i32| {
            let word = |start: i32, text: String, bg: bool| Part { start, dur: 280, text, bg };
            let mut parts: Vec<Part> = (0..40).map(|k| word(1000 + k * 300, format!("word{k} "), false)).collect();
            parts.extend((0..4).map(|k| word(at + k * 300, format!("ooh{k} "), true)));
            let text = parts.iter().map(|p| p.text.as_str()).collect::<String>().trim_end().to_owned();
            let lyrics = Lyrics { lines: vec![Line { start: 1000, dur: 14_000, text, parts, ..Default::default() }], sync: Sync::Word, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
            let own = Own { size: Some(13.0), anchor: Some(0.5), padding: Some(6.0), follow: true, active_row: true, next_line: false, ..Own::default() };
            let mut view = View::default();
            let mut turned: Vec<i32> = Vec::new();
            for k in 0..14 * 60 {
                let t = 1.0 + k as f64 / 60.0;
                let input = egui::RawInput { time: Some(100.0 + t), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let f = Frame { lyrics: &lyrics, key: 1, roman: vec![None], trans: vec![None], roman_only: true, t: t - RICHSYNC_OFFSET, playing: true, now: 100.0 + t, rect, style, accent: Color32::RED, centered: false, own, fullscreen: false, glass_chip: None, quick_scroll: false, soft: false, copy_menu: false };
                    view.show(ui, f);
                });
                out.textures_delta.clear();
                if let Some((_, row)) = view.page
                    && turned.last() != Some(&row)
                {
                    turned.push(row);
                }
            }
            turned
        };
        let (after, over) = (rows(13_000), rows(3_000));
        assert!(after.windows(2).all(|r| r[0] < r[1]) && over.windows(2).all(|r| r[0] < r[1]), "only ever down: {after:?}, {over:?}");
        assert!(after.last() > over.last(), "their row is shown once the line's words are over: {after:?}, {over:?}");
    }

    /// With the next line previewed, the mini card keeps an earlier line in view while it is
    /// still sung over the current one, before it makes room for the next.
    #[test]
    fn the_next_line_preview_keeps_overlapping_lines_in_the_card() {
        let ctx = shot_ctx();
        let line = |start: i32, dur: i32, text: &str| Line { start, dur, text: text.into(), parts: vec![Part { start, dur, text: text.into(), bg: false }], ..Default::default() };
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle::default()));
        let own = Own { size: Some(13.0), padding: Some(0.0), next_line: true, ..Own::default() };
        // The lines shown, the previewed one, and the height asked for, at song time `t`.
        let at = |lines: Vec<Line>, rows: f32, own: Own, t: f64| {
            let lyrics = Lyrics { lines, sync: Sync::Word, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
            let n = lyrics.lines.len();
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(300.0, rows * 13.0 * style.line_height + 13.0));
            let mut view = View::default();
            let mut active_h = 0.0;
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let f = Frame { lyrics: &lyrics, key: 1, roman: (0..n).map(|_| None).collect(), trans: vec![None; n], roman_only: false, t, playing: true, now: 100.0, rect, style, accent: Color32::RED, centered: true, own, fullscreen: false, glass_chip: None, quick_scroll: false, soft: true, copy_menu: false };
                active_h = view.show(ui, f).active_h;
            });
            out.textures_delta.clear();
            let b = &view.layout.as_ref().unwrap().blocks;
            if let Some((first, last)) = view.shown {
                assert!((active_h - b[first..=last].iter().map(|b| b.height).sum::<f32>()).abs() < 0.5);
            }
            (view.shown, view.preview)
        };
        let song = || vec![line(1000, 5000, "Hold on"), line(3000, 2000, "Oh oh"), line(7000, 1000, "Let go")];
        assert_eq!(at(song(), 3.0, own, 1.5), (Some((0, 1)), Some(1)));
        // Both are sung: both show, with the next line only where there's room.
        assert_eq!(at(song(), 3.0, own, 3.5), (Some((0, 2)), Some(2)));
        assert_eq!(at(song(), 2.0, own, 3.5), (Some((0, 1)), None));
        // The earlier line is over, or was as good as over when this one began.
        assert_eq!(at(song(), 3.0, own, 6.0), (Some((1, 2)), Some(2)));
        let brief = vec![line(1000, 2300, "Hold on"), line(3000, 2000, "Oh oh"), line(7000, 1000, "Let go")];
        assert_eq!(at(brief, 3.0, own, 3.05), (Some((1, 2)), Some(2)));
        // Three at once, with room for two: the latest two, not the next line.
        let three = vec![line(1000, 5000, "Hold on"), line(2000, 4000, "Hey hey"), line(3000, 2000, "Oh oh"), line(7000, 1000, "Let go")];
        assert_eq!(at(three, 2.0, own, 3.5), (Some((1, 2)), None));
        // The last two lines of a song, with nothing after them.
        assert_eq!(at(song()[..2].to_vec(), 3.0, own, 3.5), (Some((0, 1)), None));
        // The pill follows the latest line.
        assert_eq!(at(song(), 3.0, Own { follow: true, ..own }, 3.5), (Some((1, 2)), Some(2)));
    }

    /// When overlapping lines in the mini card don't fit together (`shown` is `None`),
    /// scroll centers on the active line alone so `active_h` frames it without slicing
    /// the earlier line in half.
    #[test]
    fn overlapping_lines_that_do_not_fit_center_on_the_active_line() {
        let ctx = shot_ctx();
        let line = |start: i32, dur: i32, text: &str| Line { start, dur, text: text.into(), parts: vec![Part { start, dur, text: text.into(), bg: false }], ..Default::default() };
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle::default()));
        let own = Own { size: Some(13.0), padding: Some(4.0), next_line: true, ..Own::default() };
        let lyrics = Lyrics {
            lines: vec![
                line(1000, 6000, "The old neighborhood was so alive and full of light"),
                line(3000, 4000, "And every kid on the whole damn street was gonna make it big"),
                line(8000, 4000, "Now the neighborhood is cracked and torn"),
            ],
            sync: Sync::Word,
            provider: crate::lyrics::Provider::BLyricsRich,
            language: None,
            songwriters: vec![],
            unison: None,
        };
        // Short card area where even line 0 + a one-row preview of line 1 do not fit (`shown` stays `None`).
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 76.0));
        let mut view = View::default();
        let run = |view: &mut View, t: f64, now: f64| {
            let mut h = 0.0;
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let f = Frame { lyrics: &lyrics, key: 1, roman: vec![None; 3], trans: vec![None; 3], roman_only: false, t, playing: true, now, rect, style, accent: Color32::RED, centered: true, own, fullscreen: false, glass_chip: None, quick_scroll: false, soft: true, copy_menu: false };
                h = view.show(ui, f).active_h;
            });
            out.textures_delta.clear();
            h
        };
        // First open at t = 2.5 (inside `early_scroll` before line 1 starts at 3.0):
        // `shown` is already `None`, so advancing to t = 3.5 must recenter via `soft_anchor`
        // rather than staying stuck on line 0.
        run(&mut view, 2.5, 100.0);
        assert_eq!(view.shown, None);
        let out_h = run(&mut view, 3.5, 101.0);
        assert_eq!(view.shown, None);
        let layout = view.layout.as_ref().unwrap();
        let active_block = &layout.blocks[1];
        assert!((out_h - active_block.height).abs() < 0.5);
        // `scroll_top` puts the center of block 1 (not block 0 or their midpoint)
        // at the center of `rect`.
        let expected = layout.pad_top + active_block.top + active_block.height / 2.0 - rect.height() * 0.5;
        assert!((view.scroll_top - expected).abs() < 1.0, "scroll_top {} != expected {}", view.scroll_top, expected);
    }

    /// When a short second overlapping line ends while the first line is still going,
    /// opening the card (or seeking) centers on `soft_anchor` (the line whose height
    /// `active_h` measures) rather than `anchor` (the earlier line).
    #[test]
    fn short_overlapping_line_ending_before_first_centers_on_soft_anchor() {
        let ctx = shot_ctx();
        let line = |start: i32, dur: i32, text: &str| Line { start, dur, text: text.into(), parts: vec![Part { start, dur, text: text.into(), bg: false }], ..Default::default() };
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle::default()));
        let own = Own { size: Some(13.0), padding: Some(4.0), next_line: true, ..Own::default() };
        let lyrics = Lyrics {
            lines: vec![
                line(1000, 8000, "The old neighborhood was so alive and full of light"),
                line(3000, 1000, "Yeah"),
            ],
            sync: Sync::Word,
            provider: crate::lyrics::Provider::BLyricsRich,
            language: None,
            songwriters: vec![],
            unison: None,
        };
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 76.0));
        let mut view = View::default();
        let mut out_h = 0.0;
        // Open at t = 5.0: line 1 ended at 4.0 while line 0 runs until 9.0, so both are
        // active and `active_h` measures line 1.
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let f = Frame { lyrics: &lyrics, key: 1, roman: vec![None; 2], trans: vec![None; 2], roman_only: false, t: 5.0, playing: true, now: 100.0, rect, style, accent: Color32::RED, centered: true, own, fullscreen: false, glass_chip: None, quick_scroll: false, soft: true, copy_menu: false };
            out_h = view.show(ui, f).active_h;
        });
        out.textures_delta.clear();
        assert_eq!(view.shown, None);
        let layout = view.layout.as_ref().unwrap();
        let b1 = &layout.blocks[1];
        assert!((out_h - b1.height).abs() < 0.5);
        let expected = layout.pad_top + b1.top + b1.height / 2.0 - rect.height() * 0.5;
        assert!((view.scroll_top - expected).abs() < 1.0, "scroll_top {} != expected {}", view.scroll_top, expected);
    }

    /// A finger on a touch screen scrolls the lyrics and a flick coasts on, while a tap on
    /// a line still jumps to it.
    #[test]
    fn a_finger_scrolls_the_lyrics_and_a_tap_still_seeks() {
        use egui::{Event, Modifiers, PointerButton, TouchDeviceId, TouchId, TouchPhase};
        let ctx = shot_ctx();
        let lines: Vec<Line> = (0..30).map(|i| Line { start: i * 4000, dur: 3900, text: format!("line {i}"), ..Default::default() }).collect();
        let lyrics = Lyrics { lines, sync: Sync::Line, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle::default()));
        let mut view = View::default();
        let mut now = 100.0;
        let touch = |phase, pos| Event::Touch { device_id: TouchDeviceId(1), id: TouchId(1), phase, pos, force: None };
        let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        // One frame, paused at the start; returns where it'd seek.
        let mut frame = |view: &mut View, events: Vec<Event>| {
            let input = egui::RawInput { time: Some(now), predicted_dt: 1.0 / 60.0, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
            now += 1.0 / 60.0;
            let mut seek = None;
            let mut out = ctx.run_ui(input, |ui| {
                let n = lyrics.lines.len();
                let f = Frame { lyrics: &lyrics, key: 1, roman: (0..n).map(|_| None).collect(), trans: vec![None; n], roman_only: false, t: 0.5, playing: false, now, rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 500.0)), style, accent: Color32::RED, centered: false, own: Own::default(), fullscreen: false, glass_chip: None, quick_scroll: false, soft: false, copy_menu: false };
                seek = view.show(ui, f).seek;
            });
            out.textures_delta.clear();
            seek
        };
        // A touch first, so it knows there's a touch screen.
        frame(&mut view, vec![touch(TouchPhase::Start, pos2(700.0, 550.0)), touch(TouchPhase::End, pos2(700.0, 550.0))]);
        frame(&mut view, vec![]);
        let top = view.scroll_top;
        // Up 200 points, quickly, and let go.
        let mut at = pos2(300.0, 400.0);
        frame(&mut view, vec![touch(TouchPhase::Start, at), Event::PointerMoved(at), press(at, true)]);
        for _ in 0..10 {
            at.y -= 20.0;
            frame(&mut view, vec![touch(TouchPhase::Move, at), Event::PointerMoved(at)]);
        }
        let dragged = view.scroll_top - top;
        assert!((150.0..=210.0).contains(&dragged), "dragged {dragged}");
        frame(&mut view, vec![press(at, false), touch(TouchPhase::End, at), Event::PointerGone]);
        let let_go = view.scroll_top;
        for _ in 0..10 {
            frame(&mut view, vec![]);
        }
        assert!(view.scroll_top > let_go + 10.0, "didn't coast: {let_go} → {}", view.scroll_top);
        for _ in 0..120 {
            frame(&mut view, vec![]);
        }
        assert_eq!(view.coast, 0.0, "still coasting");
        // A tap on a line on screen jumps there.
        let tap = pos2(100.0, 250.0);
        frame(&mut view, vec![touch(TouchPhase::Start, tap), Event::PointerMoved(tap), press(tap, true)]);
        let seek = frame(&mut view, vec![press(tap, false), touch(TouchPhase::End, tap)]);
        assert!(seek.is_some(), "a tap didn't seek");
    }

    /// A right-click on a line opens its menu: Copy line copies the line clicked (the one a
    /// left-click there seeks to), Copy lyrics all of them, a line each, without times.
    #[test]
    fn a_right_click_copies_the_line_or_the_lyrics() {
        use egui::{Event, Modifiers, PointerButton};
        let ctx = shot_ctx();
        let lines: Vec<Line> = (0..30).map(|i| Line { start: i * 4000, dur: 3900, text: format!("line {i}"), ..Default::default() }).collect();
        let lyrics = Lyrics { lines, sync: Sync::Line, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle::default()));
        let mut view = View::default();
        let mut now = 100.0;
        let click = |pos, button, pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
        // One frame, paused at the start: where it'd seek, what was copied and its text.
        let mut frame = |view: &mut View, events: Vec<Event>| {
            let input = egui::RawInput { time: Some(now), predicted_dt: 1.0 / 60.0, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
            now += 1.0 / 60.0;
            let (mut seek, mut copied) = (None, None);
            let mut out = ctx.run_ui(input, |ui| {
                let n = lyrics.lines.len();
                let f = Frame { lyrics: &lyrics, key: 1, roman: (0..n).map(|_| None).collect(), trans: vec![None; n], roman_only: false, t: 0.5, playing: false, now, rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 500.0)), style, accent: Color32::RED, centered: false, own: Own::default(), fullscreen: false, glass_chip: None, quick_scroll: false, soft: false, copy_menu: true };
                let out = view.show(ui, f);
                (seek, copied) = (out.seek, out.copied);
            });
            out.textures_delta.clear();
            let text = out.platform_output.commands.into_iter().find_map(|c| match c {
                egui::OutputCommand::CopyText(t) => Some(t),
                _ => None,
            });
            (seek, copied, text)
        };
        for _ in 0..30 {
            frame(&mut view, vec![]);
        }
        let at = pos2(100.0, 250.0);
        let mut press = |view: &mut View, at: Pos2, button| {
            frame(view, vec![Event::PointerMoved(at), click(at, button, true)]);
            let r = frame(view, vec![click(at, button, false)]);
            for _ in 0..5 {
                frame(view, vec![]);
            }
            r
        };
        let Some(s) = press(&mut view, at, PointerButton::Primary).0 else { panic!("a click didn't seek") };
        let clicked = format!("line {}", (s / 4.0).round());
        // The menu opens at the pointer: its first row is Copy line, the second Copy lyrics.
        let (seek, copied, _) = press(&mut view, at, PointerButton::Secondary);
        assert_eq!((seek, copied), (None, None), "a right-click seeks or copies by itself");
        let (_, copied, text) = press(&mut view, at + vec2(40.0, 20.0), PointerButton::Primary);
        assert_eq!(copied, Some(Copied::Line));
        assert_eq!(text.as_deref(), Some(clicked.as_str()));
        press(&mut view, at, PointerButton::Secondary);
        let (_, copied, text) = press(&mut view, at + vec2(40.0, 50.0), PointerButton::Primary);
        assert_eq!(copied, Some(Copied::Lyrics));
        let all = (0..30).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        assert_eq!(text.as_deref(), Some(all.as_str()));
    }

    /// The app's fonts in a headless egui, for the pictures below.
    fn shot_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, "Inter", &[]);
        for _ in 0..2 {
            ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        }
        ctx
    }

    /// Draw a galley's glyphs from the font atlas into `img`, only between `clip` (y).
    fn blit(img: &mut image::RgbaImage, atlas: &ColorImage, at: Pos2, g: &Galley, rgb: [u8; 3], clip: (f32, f32)) {
        let (w, h) = (img.width() as i64, img.height() as i64);
        for row in &g.rows {
            for gl in &row.row.glyphs {
                let uv = gl.uv_rect;
                if uv.is_nothing() {
                    continue;
                }
                let o = at + row.pos.to_vec2() + gl.pos.to_vec2() + uv.offset;
                for (dy, ty) in (uv.min[1]..uv.max[1]).enumerate() {
                    for (dx, tx) in (uv.min[0]..uv.max[0]).enumerate() {
                        let a = atlas.pixels[ty as usize * atlas.size[0] + tx as usize].a() as f32 / 255.0;
                        let (x, y) = ((o.x + dx as f32).round() as i64, (o.y + dy as f32).round() as i64);
                        if a <= 0.0 || x < 0 || y < 0 || x >= w || y >= h || (y as f32) < clip.0 || (y as f32) >= clip.1 {
                            continue;
                        }
                        let p = img.get_pixel_mut(x as u32, y as u32);
                        for c in 0..3 {
                            p[c] = (p[c] as f32 * (1.0 - a) + rgb[c] as f32 * a) as u8;
                        }
                    }
                }
            }
        }
    }

    /// A PC whose fallback list has no font for the script: the system's fallback finds one.
    /// Needs a Devanagari font installed.
    /// `cargo test -- --ignored system_fonts_cover_scripts_the_list_lacks --nocapture`
    #[test]
    #[ignore]
    fn system_fonts_cover_scripts_the_list_lacks() {
        let font = FontId::proportional(30.0);
        let text = "हिजोमै";
        let without = egui::Context::default();
        without.run_ui(Default::default(), |_| {}).textures_delta.clear();
        assert!(!without.fonts_mut(|f| f.has_glyphs(&font, text)), "egui's own fonts have no Devanagari");
        let with = egui::Context::default();
        with.add_font_provider(Arc::new(egui_system_font_provider::SystemFontProvider::new()));
        with.run_ui(Default::default(), |_| {}).textures_delta.clear();
        let g = with.fonts_mut(|f| f.layout_no_wrap(text.into(), font.clone(), Color32::WHITE));
        assert!(with.fonts_mut(|f| f.has_glyphs(&font, text)), "the system's fallback found no font");
        println!("laid out {} wide", g.size().x);
    }

    /// A Devanagari lyric in each bundled lyric font and weight, as the lines are laid out.
    /// `YTM_SHOT=<file.png> cargo test --release -- --ignored devanagari_png --nocapture`
    #[test]
    #[ignore]
    fn devanagari_png() {
        use crate::preset::Weight;
        let ctx = shot_ctx();
        let lyric = "एक त हिजोमै खेर गइगो, आज नि अबेर भइसक्यो";
        let mut rows = Vec::new();
        for name in ["Inter", "DM Sans", "Google Sans Flex", "Figtree", "Instrument Sans", "Segoe UI Variable"] {
            for weight in [Weight::Regular, Weight::Semibold, Weight::Bold] {
                let font = crate::theme::lyric_font_for(name, weight, 30.0, lyric);
                let g = ctx.fonts_mut(|f| f.layout_no_wrap(lyric.into(), font.clone(), Color32::WHITE));
                let glyphs = g.rows.iter().map(|r| r.row.glyphs.len()).sum::<usize>();
                let has = ctx.fonts_mut(|f| f.has_glyphs(&font, "एकतहिजोमैखेरगइ"));
                println!("{name}: family {:?}, {} wide, {glyphs} glyphs, has_glyphs {has}", font.family, g.size().x);
                rows.push(g);
            }
        }
        let atlas = ctx.fonts(|f| f.image());
        let mut img = image::RgbaImage::from_pixel(1000, 50 * rows.len() as u32 + 20, image::Rgba([24, 22, 30, 255]));
        let h = img.height() as f32;
        for (i, g) in rows.iter().enumerate() {
            blit(&mut img, &atlas, pos2(20.0, 10.0 + 50.0 * i as f32), g, [242, 240, 245], (0.0, h));
        }
        img.save(std::env::var("YTM_SHOT").unwrap_or_else(|_| "devanagari.png".into())).unwrap();
    }

    /// Before/after picture of a lyric line taller than the view, while its 6th row is
    /// sung: the old view stayed at the line's top; the new one pages down with it. The
    /// view positions are the scroll code's (the line's top, then the paging rule).
    /// `YTM_SHOT=<file.png> cargo test --release -- --ignored paging_before_after_png`
    #[test]
    #[ignore]
    fn paging_before_after_png() {
        let ctx = shot_ctx();
        let lyric = "And I keep on running down the same old road that takes me back to you every single night, \
            through the rain and the lights of a city that never learned your name, and I still hear you calling out to me";
        let (width, view_h, font) = (470.0, 230.0, crate::theme::lyric_font_for("Inter", crate::preset::Weight::Bold, 30.0, lyric));
        let lh = 30.0 * 1.333;
        let toks = line_synced_parts(&Line { start: 0, dur: 1000, text: lyric.into(), ..Default::default() }).iter().flat_map(split_part).collect();
        let (words, galleys) = ctx.fonts_mut(|f| {
            let fl = flow(f, toks, &font, width, lh, Align::Left, false, 0.0, 0.0);
            let gs: Vec<Arc<Galley>> = fl.words.iter().map(|w| f.layout_no_wrap(w.text.clone(), font.clone(), Color32::WHITE)).collect();
            (fl.words, gs)
        });
        let labels = ctx.fonts_mut(|f| {
            ["Before (0.2.28): the 6th row is being sung, off the bottom", "After: the view pages down with it"].map(|t| f.layout_no_wrap(t.into(), crate::theme::semibold(16.0), Color32::WHITE))
        });
        let atlas = ctx.fonts(|f| f.image());
        let sung_row = 5.0;
        let y_row = sung_row * lh;
        // Old: the line's top. New: the sung row and the one after it in view.
        let tops = [0.0f32, (y_row + lh * 2.0 - view_h).max(0.0)];
        let (col, pad) = (width + 70.0, 30.0);
        let (iw, ih) = ((col * 2.0) as u32, (view_h + 110.0) as u32);
        let mut img = image::RgbaImage::from_pixel(iw, ih, image::Rgba([24, 22, 30, 255]));
        for (k, top) in tops.iter().enumerate() {
            let x0 = pad + col * k as f32;
            let (v0, v1) = (60.0, 60.0 + view_h);
            blit(&mut img, &atlas, pos2(x0, 20.0), &labels[k], [200, 196, 210], (0.0, ih as f32));
            // The view's frame.
            for x in (x0 - 10.0) as u32..(x0 + width + 10.0) as u32 {
                for y in [v0 as u32 - 1, v1 as u32] {
                    img.put_pixel(x, y, image::Rgba([90, 84, 104, 255]));
                }
            }
            for (w, g) in words.iter().zip(&galleys) {
                let row = (w.pos.y / lh).floor();
                let rgb = if row < sung_row { [242, 240, 245] } else if row == sung_row { [196, 160, 255] } else { [110, 106, 120] };
                blit(&mut img, &atlas, pos2(x0 + w.pos.x, v0 + w.pos.y - top), g, rgb, (v0, v1));
            }
        }
        let out = std::env::var("YTM_SHOT").unwrap_or_else(|_| "paging-before-after.png".into());
        img.save(&out).unwrap();
        println!("wrote {out}");
    }

    /// Before/after picture of right-to-left text with the app's fonts (#29), to a PNG.
    /// `YTM_SHOT=<file.png> cargo test --release -- --ignored rtl_before_after_png`
    #[test]
    #[ignore]
    fn rtl_before_after_png() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, "Inter", &[]);
        for _ in 0..2 {
            ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        }
        let titles = ["عمرو دياب - تملي معاك", "עומר אדם - תגידו לה", "Fairuz - نسم علينا الهوى (Live)"];
        let lyric = "يا ليل الصب متى غده أقيام الساعة موعده رقد السمار فأرقه أسف للبين يردده";
        let (col, width) = (560.0, 470.0);
        let title_font = crate::theme::semibold(26.0);
        let lyric_font = crate::theme::lyric_font_for("Inter", crate::preset::Weight::Bold, 30.0, lyric);
        // (position, galley) for everything drawn.
        let mut draw: Vec<(Pos2, Arc<Galley>)> = Vec::new();
        ctx.fonts_mut(|f| {
            for (i, label) in ["Before (0.2.28)", "After"].into_iter().enumerate() {
                draw.push((pos2(30.0 + col * i as f32, 20.0), f.layout_no_wrap(label.into(), crate::theme::bold(20.0), Color32::WHITE)));
            }
            for (k, t) in titles.iter().enumerate() {
                let y = 70.0 + k as f32 * 50.0;
                draw.push((pos2(30.0, y), f.layout_no_wrap(t.to_string(), title_font.clone(), Color32::WHITE)));
                draw.push((pos2(30.0 + col, y), f.layout_job(crate::bidi::job(t, title_font.clone(), Color32::WHITE))));
            }
            // Lyrics: the old view put the words left to right, wrapping at the width; the
            // new one from the right.
            let y = 240.0;
            let (lh, space) = (30.0 * 1.333, text_size(f, " ", &lyric_font).x);
            let mut at = vec2(0.0, 0.0);
            for word in lyric.split(' ') {
                let g = f.layout_no_wrap(word.into(), lyric_font.clone(), Color32::WHITE);
                if at.x > 0.0 && at.x + g.size().x > width {
                    at = vec2(0.0, at.y + lh);
                }
                let w = g.size().x;
                draw.push((pos2(30.0, y) + at, g));
                at.x += w + space;
            }
            let toks = line_synced_parts(&Line { start: 0, dur: 1000, text: lyric.into(), ..Default::default() }).iter().flat_map(split_part).collect();
            let fl = flow(f, toks, &lyric_font, width, 30.0 * 1.333, Align::Right, true, 0.0, 0.0);
            for w in fl.words {
                draw.push((pos2(30.0 + col, y) + w.pos.to_vec2(), f.layout_no_wrap(w.text.clone(), lyric_font.clone(), Color32::WHITE)));
            }
        });
        let atlas = ctx.fonts(|f| f.image());
        let (w, h) = ((col * 2.0) as u32, 470u32);
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([24, 22, 30, 255]));
        // The column divider.
        for y in 0..h {
            img.put_pixel(col as u32 - 15, y, image::Rgba([70, 66, 80, 255]));
        }
        for (at, g) in &draw {
            blit(&mut img, &atlas, *at, g, [242, 240, 245], (0.0, h as f32));
        }
        let out = std::env::var("YTM_SHOT").unwrap_or_else(|_| "rtl-before-after.png".into());
        img.save(&out).unwrap();
        println!("wrote {out}");
    }

    #[test]
    fn line_synced_words_are_staggered() {
        let l = Line { start: 2000, dur: 3000, text: "one two  three".into(), ..Default::default() };
        let p = line_synced_parts(&l);
        let words: Vec<_> = p.iter().filter(|p| !p.text.trim().is_empty()).collect();
        assert_eq!(words[1].start, 2050);
        assert_eq!(words[2].start, 2100);
    }

    #[test]
    fn letter_waves_crest_when_lit() {
        // A 1 s word with 4 letters: the last letter starts later than the first.
        let w = letter_waves(4, 1.0, 0.9);
        assert!(w[0].0 < w[3].0);
        // Zero-duration words float all letters together.
        assert!(letter_waves(3, 0.0, 0.9).iter().all(|w| w.0 == 0.0 && (w.1 - 0.9).abs() < 1e-9));
    }

    #[test]
    fn a_soft_blur_isnt_redrawn_for_a_small_change_of_size() {
        assert_eq!(line_step(26.0, 1.004), line_step(26.0, 1.012));
        assert_ne!(line_step(26.0, 0.94), line_step(26.0, 1.012));
        assert_eq!(line_step(2.0, 1.001), line_step(2.0, 1.004));
        assert_ne!(line_step(2.0, 1.0), line_step(2.0, 1.012));
        // Barely blurred, it stays exact.
        assert_ne!(line_step(0.5, 1.001), line_step(0.5, 1.002));
    }

    #[test]
    fn a_scroll_curve_grows_with_distance() {
        let curve = [620.0, 16.0, 650.0, 58.0, 12.0];
        // The sung line itself: below, with nothing added.
        assert!((curve_duration(0, 10.0, curve) - 0.650).abs() < 1e-6);
        assert!((curve_duration(-3, 10.0, curve) - (0.620 + 4f64.ln() * 0.016)).abs() < 1e-6);
        assert!((curve_duration(3, 10.0, curve) - (0.650 + 4f64.ln() * 0.058 + 0.036)).abs() < 1e-6);
    }

    #[test]
    fn scroll_durations_follow_the_extension() {
        assert!((scroll_duration(0, 10.0) - (0.750 + 2f64.ln() * 0.08 + 0.02)).abs() < 1e-9);
        assert!((scroll_duration(-3, 10.0) - 0.810).abs() < 1e-9);
        assert!((scroll_duration(2, 10.0) - (0.750 + 4f64.ln() * 0.08 + 0.06)).abs() < 1e-9);
    }

    #[test]
    fn gradient_is_soft_and_never_a_box() {
        let look = WordLook { opacity: 1.0, start: 0.5, end: 0.6, glow: 0.0, glow_alpha: 0.5 };
        let word = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 40.0));
        let ramp = lit_gradient(&word, 0, 1, word, &look, false, false);
        let f = |x: f32| ramp.at(x);
        assert_eq!(f(10.0), 1.0);
        assert!(f(55.0) > 0.0 && f(55.0) < 1.0);
        assert_eq!(f(70.0), 0.0);
        let [lo, hi] = ramp.cuts();
        assert!((lo - 50.0).abs() < 1e-3 && (hi - 61.0).abs() < 1e-3);
        // Right to left, it's lit from the right.
        let rtl = lit_gradient(&word, 0, 1, word, &look, false, true);
        assert_eq!(rtl.at(90.0), 1.0);
        assert!(rtl.at(45.0) > 0.0 && rtl.at(45.0) < 1.0);
        assert_eq!(rtl.at(30.0), 0.0);
    }

    /// A line's coverage as `rasterize_glow` lays it out: a few glyph-like strokes, a dot,
    /// and the padding a blur of `sigma` gets around them.
    fn test_line(sigma: f32) -> (Vec<f32>, usize, usize) {
        let pad = (sigma * 3.0).ceil() as usize + 2;
        let (cw, ch) = (180, 40);
        let (w, h) = (cw + pad * 2, ch + pad * 2);
        let mut buf = vec![0.0f32; w * h];
        for (x0, y0, x1, y1, a) in [(0, 0, 6, 40, 1.0), (14, 10, 40, 16, 0.8), (50, 5, 53, 38, 1.0), (60, 20, 120, 22, 0.5), (150, 30, 151, 31, 1.0), (160, 0, 180, 40, 0.3)] {
            for y in y0..y1 {
                for x in x0..x1 {
                    buf[(y + pad) * w + x + pad] = a;
                }
            }
        }
        (buf, w, h)
    }

    #[test]
    fn a_wide_blur_on_a_smaller_copy_matches_the_full_size_one() {
        let mut s = Blur::default();
        // The worst cases of a sweep in 1/4 steps, and both sizes' first.
        for sigma in [8.0, 8.25, 9.5, 12.0, 15.75, 16.0, 16.25, 24.0, 40.0] {
            assert!(blur_shrink(sigma) > 1);
            let (src, w, h) = test_line(sigma);
            let mut full = src.clone();
            gaussian_at(&mut full, w, h, sigma, &mut Vec::new(), &mut Vec::new());
            let mut small = src.clone();
            gaussian(&mut small, w, h, sigma, &mut s);
            let peak = full.iter().copied().fold(0.0, f32::max);
            let err = full.iter().zip(&small).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            // About two steps of the 8-bit image it becomes: less than a quarter pixel more
            // blur already changes it by (2.2-3/255 here; `line_step` keeps a line's image
            // for that), and the box sizes' own rounding moves it twice as much.
            assert!(err < 2.5 / 255.0, "σ {sigma}: off by {err} (peak {peak})");
            // Nothing lost or added: the line is as bright, overall, as it was.
            let (a, b): (f32, f32) = (full.iter().sum(), small.iter().sum());
            assert!((a - b).abs() < a * 0.01, "σ {sigma}: {a} vs {b}");
        }
        // A narrow one is blurred at full size, as before.
        assert_eq!(blur_shrink(7.9), 1);
        let (src, w, h) = test_line(7.0);
        let (mut a, mut b) = (src.clone(), src);
        gaussian_at(&mut a, w, h, 7.0, &mut Vec::new(), &mut Vec::new());
        gaussian(&mut b, w, h, 7.0, &mut s);
        assert_eq!(a, b);
    }

    #[test]
    fn passes_down_the_columns_add_up_as_before() {
        // The passes as they were, a column at a time.
        fn convolve_by_column(src: &[f32], dst: &mut [f32], w: usize, h: usize, k: &[f32]) {
            let r = (k.len() / 2) as isize;
            for line in 0..w {
                for i in 0..h {
                    let mut acc = 0.0;
                    for (j, kv) in k.iter().enumerate() {
                        let s = i as isize + j as isize - r;
                        if s >= 0 && (s as usize) < h {
                            acc += src[s as usize * w + line] * kv;
                        }
                    }
                    dst[i * w + line] = acc;
                }
            }
        }
        fn box_by_column(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
            let norm = 1.0 / (2 * r + 1) as f32;
            for line in 0..w {
                let mut acc = 0.0;
                for i in 0..=r.min(h - 1) {
                    acc += src[i * w + line];
                }
                for i in 0..h {
                    dst[i * w + line] = acc * norm;
                    if i + r + 1 < h {
                        acc += src[(i + r + 1) * w + line];
                    }
                    if i >= r {
                        acc -= src[(i - r) * w + line];
                    }
                }
            }
        }
        let (src, w, h) = test_line(6.0);
        // Not just ones and zeros: sums of these round differently in another order.
        let src: Vec<f32> = src.iter().enumerate().map(|(i, v)| v * (0.3 + (i % 17) as f32 * 0.037)).collect();
        let k = [0.05, 0.2, 0.5, 0.2, 0.05];
        let (mut a, mut b) = (vec![0.0; w * h], vec![1.0; w * h]);
        convolve_by_column(&src, &mut a, w, h, &k);
        convolve(&src, &mut b, w, h, &k, false);
        assert_eq!(a, b);
        let mut acc = Vec::new();
        for r in [1, 4, 30, h + 5] {
            box_by_column(&src, &mut a, w, h, r);
            box_pass(&src, &mut b, w, h, r, false, &mut acc);
            assert_eq!(a, b, "radius {r}");
        }
    }

    #[test]
    fn a_words_layout_is_kept_until_egui_drops_its_own() {
        let ctx = egui::Context::default();
        let font = FontId::proportional(20.0);
        let w = Word {
            text: "hello".into(),
            font: font.clone(),
            start: 0.0,
            dur: 1.0,
            line_synced: false,
            bg: false,
            long: false,
            pos: Pos2::ZERO,
            w: 0.0,
            h: 0.0,
            group: 0,
            letters: true,
            rtl: false,
            spacing: 0.0,
            galley: std::sync::OnceLock::new(),
        };
        let probe = |ctx: &egui::Context| ctx.fonts_mut(|fv| fv.layout_no_wrap("Aa".into(), FontId::proportional(12.0), Color32::WHITE));
        let mut seen = None;
        ctx.run_ui(Default::default(), |ui| {
            let g = w.galley(ui.ctx());
            assert!(Arc::ptr_eq(&g, &w.galley(ui.ctx())), "laid out once");
            let fresh = ui.ctx().fonts_mut(|fv| fv.layout_no_wrap(w.text.clone(), font.clone(), Color32::WHITE));
            assert_eq!(g.rect, fresh.rect, "the same as laying it out now");
            seen = Some(probe(ui.ctx()));
        })
        .textures_delta
        .clear();
        let seen = seen.unwrap();
        ctx.run_ui(Default::default(), |ui| assert!(Arc::ptr_eq(&seen, &probe(ui.ctx())), "egui keeps a text laid out every frame")).textures_delta.clear();
        // A screen of another scale: egui lays its texts out afresh, and the view sees it.
        ctx.set_pixels_per_point(2.0);
        ctx.run_ui(Default::default(), |ui| assert!(!Arc::ptr_eq(&seen, &probe(ui.ctx())), "a new scale shows in the probe")).textures_delta.clear();
    }

    #[test]
    fn blur_buffers_are_kept_from_one_blur_to_the_next() {
        let mut s = Blur::default();
        let (src, w, h) = test_line(10.0);
        let mut buf = src.clone();
        gaussian(&mut buf, w, h, 10.0, &mut s);
        let kept = (s.tmp.as_ptr(), s.small.as_ptr(), s.acc.as_ptr());
        assert!(!s.tmp.is_empty() && !s.small.is_empty() && !s.acc.is_empty());
        let first = buf;
        let mut buf = src;
        gaussian(&mut buf, w, h, 10.0, &mut s);
        // Same buffers, not new ones; and what they held before doesn't leak into the next.
        assert_eq!(kept, (s.tmp.as_ptr(), s.small.as_ptr(), s.acc.as_ptr()));
        assert_eq!(first, buf);
    }

    #[test]
    fn note_path_is_closed() {
        let p = note_polygon();
        assert!(p.len() > 20);
        assert!(point_in_polygon(p, pos2(10.0, 17.0)));
        assert!(!point_in_polygon(p, pos2(2.0, 2.0)));
    }

    /// Upcoming instrumental dots take the line's blur, like neighboring lyric lines.
    #[test]
    fn upcoming_instrumental_dots_blur_with_the_line() {
        let ctx = shot_ctx();
        let style: &'static LyricStyle = Box::leak(Box::new(LyricStyle {
            instrumental: Instrumental::Dots,
            upcoming: vec![[0.55, 4.0], [0.4, 6.0]],
            blur_transition: Timing { frac: 0.0, secs: 0.0, delay: 0.0 },
            opacity_transition: Timing { frac: 0.0, secs: 0.0, delay: 0.0 },
            ..LyricStyle::default()
        }));
        let lines = vec![
            Line { start: 0, dur: 2000, text: "now singing".into(), ..Default::default() },
            Line { start: 2000, dur: 4000, instrumental: true, ..Default::default() },
            Line { start: 6000, dur: 2000, text: "next line".into(), ..Default::default() },
        ];
        let lyrics = Lyrics { lines, sync: Sync::Line, provider: crate::lyrics::Provider::BLyricsRich, language: None, songwriters: vec![], unison: None };

        let shapes_at = |t: f64| {
            let mut view = View::default();
            let mut now = 100.0;
            let mut last = Vec::new();
            for _ in 0..8 {
                let input = egui::RawInput { time: Some(now), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
                now += 1.0 / 60.0;
                let mut out = ctx.run_ui(input, |ui| {
                    let n = lyrics.lines.len();
                    let f = Frame { lyrics: &lyrics, key: 1, roman: (0..n).map(|_| None).collect(), trans: vec![None; n], roman_only: false, t, playing: true, now, rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 500.0)), style, accent: Color32::RED, centered: false, own: Own::default(), fullscreen: false, glass_chip: None, quick_scroll: false, soft: false, copy_menu: false };
                    view.show(ui, f);
                });
                last = out.shapes;
                out.textures_delta.clear();
            }
            last
        };

        let counts = |shapes: &[egui::epaint::ClippedShape]| {
            fn walk(shape: &Shape, circles: &mut usize, blurred: &mut usize) {
                match shape {
                    Shape::Vec(v) => v.iter().for_each(|s| walk(s, circles, blurred)),
                    Shape::Circle(c) if c.fill.a() > 0 && c.stroke.is_empty() => *circles += 1,
                    Shape::Rect(r) if r.blur_width > 0.0 && (r.rect.width() - r.rect.height()).abs() < 0.5 => *blurred += 1,
                    _ => {}
                }
            }
            let (mut circles, mut blurred) = (0, 0);
            for clipped in shapes {
                walk(&clipped.shape, &mut circles, &mut blurred);
            }
            (circles, blurred)
        };

        // The break being sung stays sharp.
        let (sung_circles, _) = counts(&shapes_at(3.0));
        assert!(sung_circles >= 3, "the sung break still draws three sharp dots, got {sung_circles} circles");

        // The same break, still upcoming, takes the line's blur.
        let (up_circles, up_blurred) = counts(&shapes_at(0.5));
        assert_eq!(up_circles, 0, "upcoming dots should not stay sharp circles, got {up_circles}");
        assert!(up_blurred >= 3, "upcoming dots should be drawn blurred, got {up_blurred}");
    }
}
