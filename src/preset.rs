//! Themes. Each is one file, a complete description of the app's look over a base of stock YouTube Music and Better Lyrics: a field a theme leaves
//! out looks stock, never like another theme. Better Lyrics community themes
//! (github.com/better-lyrics/themes) are ported from their stylesheets, in YouTube Music's
//! units (1 rem = 10 px). No code may branch on a theme's id: everything a theme can do is a
//! field here, available to all of them. The app comes with the two in
//! `assets/themes/presets/<id>.json`; the rest are installed from where they're shared.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{OnceLock, RwLock};

use egui::Color32;
use serde::Deserialize;

/// Id of the app's own look, used when a saved theme no longer exists.
pub const DEFAULT_ID: &str = "aeri";
/// The id it had before the app was renamed: still in saved settings, files and links.
const OLD_DEFAULT_ID: &str = "ytm-rs";

/// The id a theme has now, given that one or the one it had before.
pub fn current_id(id: &str) -> &str {
    if id == OLD_DEFAULT_ID { DEFAULT_ID } else { id }
}

/// The themes the app came with until they were only had from the site, by their ids there:
/// one still in someone's settings is fetched again (`is_retired`).
const RETIRED: &[&str] = &[
    "ad-nextgen", "apple-music-v3", "apple-music", "burn", "clarity-theme", "colorful-vocals", "darky", "dynamic-background", "eblp", "expressive",
    "fluent", "glassy-blur", "lucid", "lyric-glow", "material3", "minimal", "minimalism-music", "modern-player", "opacity-based-karaoke",
    "recover-theme", "spicy-for-ytm", "spinning-record", "spotifont", "spotlight", "sustain", "thejosueps-equal-tweaks-id", "wolfthee-theme-bytm",
    "youtube-tv-theme",
];

/// Whether `id` is a theme the app came with once, and doesn't now.
pub fn is_retired(id: &str) -> bool {
    RETIRED.contains(&id)
}

// ------------------------------------------------------------------ background

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BgMode {
    /// Animated warped, blurred cover (`shaderType: kawarp`).
    Kawarp,
    /// Blurred cover, no motion: stock Better Lyrics' now playing, at a quarter brightness.
    #[default]
    CoverStatic,
    /// Flat dark with a soft gradient in the cover's colour.
    AccentGradient,
    /// One colour.
    Solid,
    /// Now playing: the cover itself fills the screen behind a scrim.
    CoverFullbleed,
}

/// A second, unwarped blurred cover under everything, as themes draw with `::before`.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverLayer {
    pub opacity: f32,
    /// Seconds per scale pulse (0: none) and how much it swells.
    pub pulse_secs: f32,
    pub pulse: f32,
    /// Seconds per full turn. 0: it doesn't turn.
    pub rotate_secs: f32,
    /// Its own brightness and saturation, in place of the background's.
    pub brightness: Option<f32>,
    pub saturate: Option<f32>,
}

/// A soft ellipse of colour, placed in fractions of the view.
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overlay {
    pub color: String,
    pub alpha: f32,
    pub x: f32,
    pub y: f32,
    pub rx: f32,
    pub ry: f32,
    /// How far it floats to each side of its place, in fractions of the view: `[x, y]`.
    /// Now playing's only: the lyrics' column's stay still.
    pub drift: [f32; 2],
    /// Seconds to float up and back down. 0: it stays still.
    pub drift_secs: f32,
}

impl Default for Overlay {
    fn default() -> Self {
        Self { color: "white".into(), alpha: 0.1, x: 0.5, y: 0.5, rx: 0.5, ry: 0.5, drift: [0.0, 0.0], drift_secs: 0.0 }
    }
}

impl Overlay {
    pub fn drifts(&self) -> bool {
        self.drift_secs > 0.0 && self.drift != [0.0, 0.0]
    }

    /// How far it is from its place at `t` seconds, in fractions of the view. `i` is its
    /// place in the list: each starts elsewhere on its way, so they don't move as one.
    pub fn drift_at(&self, i: usize, t: f64) -> [f32; 2] {
        if !self.drifts() {
            return [0.0, 0.0];
        }
        // Steps of the golden ratio spread any number of them evenly.
        let turn = t / self.drift_secs as f64 + i as f64 * 0.618_033_988_75;
        // Sideways at half the pace, so it wanders rather than going back and forth on a line.
        let wave = |turns: f64| (turns.fract() * std::f64::consts::TAU).sin() as f32;
        [self.drift[0] * wave(turn / 2.0), self.drift[1] * wave(turn)]
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Background {
    pub mode: BgMode,
    pub solid: String,
    /// `solid` in light mode; left empty, derived from `solid`.
    pub solid_light: String,
    /// The shader values are for now playing; pages use a calmer version.
    pub intensity: f32,
    pub saturation: f32,
    pub speed: f32,
    pub scale: f32,
    pub np_dim: f32,
    pub page_dim: f32,
    pub reactive: f32,
    /// `audioSpeedMultiplier`: how much louder music speeds the warp up. 0: not at all.
    pub audio_speed: f32,
    /// Darkening over now playing's background (0.3 was the app's old default).
    pub scrim: f32,
    pub layer: Option<CoverLayer>,
    /// A gradient over now playing in place of the flat scrim: `[start alpha, end alpha]`, in black.
    pub scrim_gradient: Option<[f32; 2]>,
    /// It runs left to right rather than top to bottom.
    pub scrim_across: bool,
    /// Soft coloured light over now playing's background (`radial-gradient`s).
    pub overlays: Vec<Overlay>,
    /// How long new art takes to fade in.
    pub crossfade_secs: f32,
    /// How long new art waits before that fade starts.
    pub crossfade_delay: f32,
    /// Audio below this level doesn't move the background (`audioBeatThreshold`).
    pub beat_threshold: f32,
    /// Bright art is darkened by up to this much (`autoDimBrightArtwork`).
    pub auto_dim: f32,
    /// Art this bright or darker isn't dimmed; `auto_dim` is reached at pure white.
    pub auto_dim_from: f32,
    /// Noise that hides banding, in fractions of full brightness (`dithering`).
    pub dither: f32,
    /// How many times the art is blurred (`blurPasses`). The app's own art is about 6.
    pub blur_passes: u32,
    /// While a video plays, the background follows the picture (`videoEnabled`).
    pub video_backdrop: bool,
    /// `lyrics_only` over a fullbleed cover: the fade across the cover's square, as
    /// fractions of its width where it starts and where it's gone.
    pub fade: [f32; 2],
    /// Now playing's contrast.
    pub np_contrast: f32,
    /// A fullbleed cover crossfades to the next by `crossfade_secs`, after `crossfade_delay`.
    pub fullbleed_fade: bool,
    /// The background's own values while a video drives it, where they differ from the art's.
    pub video: VideoBackdrop,
    /// In full screen only, the cover fills the screen as `cover_fullbleed` does, at this
    /// brightness, over this background.
    pub fullscreen_fullbleed: Option<f32>,
    /// `fullscreen_fullbleed` in a window too: Now playing's Poster look, not a theme's to set.
    #[serde(skip)]
    pub fullbleed_windowed: bool,
}

impl Background {
    /// How bright the cover filling the screen over this background is, where one does.
    pub fn fullbleed_over(&self, fullscreen: bool) -> Option<f32> {
        self.fullscreen_fullbleed.filter(|_| fullscreen || self.fullbleed_windowed)
    }

    /// Now playing's cover fills the screen behind it.
    pub fn fullbleed(&self, fullscreen: bool) -> bool {
        self.mode == BgMode::CoverFullbleed || self.fullbleed_over(fullscreen).is_some()
    }
}

/// What `video_backdrop` draws with, each falling back to the same setting for the art.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VideoBackdrop {
    /// `videoSaturation`.
    pub saturation: Option<f32>,
    /// `videoDithering`.
    pub dither: Option<f32>,
    /// `videoDimStrength`: bright pictures are darkened by up to this much.
    pub auto_dim: Option<f32>,
    /// `videoBlurPasses`.
    pub blur_passes: Option<u32>,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            mode: BgMode::CoverStatic,
            solid: "#030303".into(),
            solid_light: String::new(),
            intensity: 1.0,
            saturation: 1.5,
            speed: 1.0,
            scale: 1.2,
            np_dim: 0.25,
            page_dim: 0.5,
            reactive: 1.0,
            audio_speed: 0.0,
            scrim: 0.0,
            layer: None,
            scrim_gradient: None,
            scrim_across: false,
            overlays: Vec::new(),
            crossfade_secs: 1.4,
            crossfade_delay: 0.0,
            beat_threshold: 0.0,
            auto_dim: 0.0,
            auto_dim_from: 0.0,
            dither: 0.006,
            blur_passes: 6,
            video_backdrop: false,
            fade: [0.4, 1.0],
            np_contrast: 1.0,
            fullbleed_fade: false,
            video: VideoBackdrop::default(),
            fullscreen_fullbleed: None,
            fullbleed_windowed: false,
        }
    }
}

// ------------------------------------------------------------------ lyrics

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Where other singers' lines go.
#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentAlign {
    /// v2 and v3 on the right, v1000 (everyone) in the middle.
    #[default]
    Stock,
    /// Everyone on `align`.
    Same,
    /// v1 on the left, everyone else on the right.
    OnlyV1Left,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weight {
    Regular,
    Semibold,
    #[default]
    Bold,
    /// 500: halfway between Regular and Semibold.
    Medium,
    /// 250. Latin in the interface's own face; other faces draw it as Regular.
    Light,
    /// Weight 800. Inter's and Figtree's bold already is; an installed font gets its own instance,
    /// and the other bundled fonts draw their bold, the heaviest they have.
    ExtraBold,
}

impl Weight {
    /// Lightest first, as Settings › Lyrics › Line weight lists them.
    pub const ALL: [Weight; 6] = [Weight::Light, Weight::Regular, Weight::Medium, Weight::Semibold, Weight::Bold, Weight::ExtraBold];

    /// Its name in the theme files, and in the settings.
    pub fn key(self) -> &'static str {
        match self {
            Weight::Light => "light",
            Weight::Regular => "regular",
            Weight::Medium => "medium",
            Weight::Semibold => "semibold",
            Weight::Bold => "bold",
            Weight::ExtraBold => "extra_bold",
        }
    }

    pub fn from_key(key: &str) -> Option<Weight> {
        Weight::ALL.into_iter().find(|w| w.key() == key)
    }
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    /// Soft per-character karaoke wipe on word-timed lyrics. Line-timed ones fade in whole.
    #[default]
    Sweep,
    /// Each word lights fully when it starts.
    Word,
    /// The whole line lights at once, word timing or not (richsync off).
    Line,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Instrumental {
    /// Better Lyrics' music note filling with a wave.
    #[default]
    Note,
    /// Apple Music's three dots filling in turn.
    Dots,
    /// A ring that closes as the break passes.
    Ring,
    /// A note glyph, pulsing.
    Glyph,
    /// Nothing: the break is empty.
    Hidden,
}

/// A transition: `frac` of the line's length plus `secs`, after `delay`.
#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Timing {
    pub frac: f32,
    pub secs: f32,
    pub delay: f32,
}

impl Default for Timing {
    fn default() -> Self {
        Self { frac: 0.0, secs: 0.2, delay: 0.0 }
    }
}

/// A word's transient bump while it's sung (`@keyframes` on `.blyrics--word`).
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WordBounce {
    /// Peak lift in em.
    pub lift: f32,
    /// Peak scale.
    pub scale: f32,
    pub secs: f32,
    /// Where it rests afterwards, in em above the line.
    pub settle: f32,
    /// Overshoots like a spring rather than easing.
    pub spring: bool,
    /// Longer on longer words: this much of the word's length, on top of `secs`.
    pub dur_ratio: f32,
    /// A sideways shift at its peak, em.
    pub side_em: f32,
    /// The word's lit opacity as it starts. 0: full from the start.
    pub from_alpha: f32,
}

/// `--blyrics-letter-wave-*`.
#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LetterWave {
    pub on: bool,
    /// Crest and settle in em.
    pub crest: f32,
    pub settle: f32,
    pub secs: f32,
    /// How much held words' letters swell.
    pub emphasis: f32,
    /// A word held this long swells by `emphasis`.
    pub long_secs: f32,
    /// Only words held at least this long, and of at most this many letters (0: any), wave.
    pub min_secs: f32,
    pub max_letters: usize,
    /// Letters' scale before they're sung.
    pub rest_scale: f32,
    /// The glow on waving words, rem, in place of `glow_rem`.
    pub glow_rem: f32,
}

impl Default for LetterWave {
    fn default() -> Self {
        Self { on: true, crest: 0.05, settle: 0.02, secs: 0.9, emphasis: 1.11, long_secs: 1.5, min_secs: 0.0, max_letters: 0, rest_scale: 1.0, glow_rem: 0.0 }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LyricStyle {
    pub agent_align: AgentAlign,
    pub weight: Weight,
    pub font: String,
    /// Points per rem. Always YouTube Music's 10 unless a theme is the app's own design.
    pub rem: f32,
    /// `--blyrics-font-size` in rem by window width: `[[min_width_px, rem], ...]`.
    pub font_rem: Vec<[f32; 2]>,
    /// `clamp(min rem, vw %, max rem)`; replaces `font_rem` when set.
    pub font_vw: Option<[f32; 3]>,
    /// Lyrics this much bigger in full screen.
    pub fullscreen_scale: f32,
    pub line_height: f32,
    pub letter_spacing_em: f32,
    /// Space above and below each line, rem.
    pub line_padding_rem: f32,
    /// `.blyrics-container { padding-inline: start end }`, px.
    pub padding_inline: [f32; 2],
    /// Where the active line sits, a fraction down the view.
    pub anchor: f32,
    pub fill: Fill,
    /// `--blyrics-lyric-inactive-color`'s alpha: unsung words, before their line's opacity.
    pub dim_alpha: f32,
    pub sung_color: String,
    /// Colours per singer, v1 first; replaces `sung_color` for those who have one.
    pub agent_colors: Vec<String>,
    /// Unsung words in their singer's colour, not white.
    pub dim_from_agent: bool,
    /// Lines already sung, `[opacity, blur px]` by distance from the active line. The last
    /// entry goes on for the rest. Empty: `[1, 0]`.
    pub past: Vec<[f32; 2]>,
    /// … and lines still to come.
    pub upcoming: Vec<[f32; 2]>,
    /// The same two for line-timed lyrics, when a theme styles them differently.
    pub past_line_synced: Vec<[f32; 2]>,
    pub upcoming_line_synced: Vec<[f32; 2]>,
    /// Past lines' text alpha and colour in place of `dim_alpha` and white.
    pub past_dim_alpha: Option<f32>,
    pub past_color: String,
    pub opacity_transition: Timing,
    pub blur_transition: Timing,
    /// The same two for lines turning past and turning active, when they differ.
    /// Curve of line transitions, `cubic-bezier(a, b, c, d)`.
    pub line_ease: Option<[f32; 4]>,
    pub past_opacity_transition: Option<Timing>,
    pub past_blur_transition: Option<Timing>,
    pub active_opacity_transition: Option<Timing>,
    pub active_blur_transition: Option<Timing>,
    /// The next line goes sharp and full this long before it's sung (`.blyrics--pre-animating`).
    pub pre_sharp_secs: f32,
    /// The sung line's opacity on line-timed lyrics (word-timed ones are fully opaque).
    pub active_opacity_line_synced: Option<f32>,
    /// Line opacity while the reader scrolls.
    pub scroll_opacity: f32,
    /// Line scale while the reader scrolls.
    pub scroll_scale: Option<f32>,
    /// A hovered line's opacity; its blur stays unless `hover_reveal` is on.
    pub hover_opacity: Option<f32>,
    /// A box behind the hovered line: `[white alpha, radius px]`.
    pub hover_box: Option<[f32; 2]>,
    /// Text alpha while the reader scrolls or hovers a line, for themes whose unsung text is hidden.
    pub reveal_dim_alpha: Option<f32>,
    /// How long a line-timed line takes to fade in.
    pub line_fade_secs: f32,
    /// Hovering a line brings it to full opacity with no blur.
    pub hover_reveal: bool,
    /// `--blyrics-hover-scale`.
    pub hover_scale: Option<f32>,
    /// `--blyrics-scale` and `--blyrics-active-scale`.
    pub rest_scale: f32,
    pub active_scale: f32,
    pub scale_secs: f32,
    /// Curves of the line growing and shrinking, `cubic-bezier(a, b, c, d)`.
    pub scale_ease: Option<[f32; 4]>,
    pub scale_exit_ease: Option<[f32; 4]>,
    /// A line becoming active slides in: `[rem from the side, secs]`. Other singers' from the other side.
    pub line_enter: Option<[f32; 2]>,
    pub letter_wave: LetterWave,
    pub wobble: bool,
    pub wobble_secs: f32,
    pub word_bounce: Option<WordBounce>,
    /// Unsung words rest this many px low and glide up as they're sung, over `word_rise_secs`.
    pub word_rise_px: f32,
    pub word_rise_secs: f32,
    /// Unsung words' scale, growing to full as they're sung.
    pub word_rest_scale: f32,
    /// Extra space between words, em.
    pub word_gap_em: f32,
    /// A soft shadow under words: `[px down, alpha]`.
    pub word_shadow: Option<[f32; 2]>,
    /// The sung colour's alpha.
    pub active_alpha: f32,
    /// Sweep timing: seconds it starts early, and its length against the word's.
    pub sweep_lead: f32,
    pub sweep_ratio: f32,
    /// Glow timing: its length against the word's, and its shortest, seconds.
    pub glow_ratio: f32,
    pub glow_min_secs: f32,
    /// Sung words settle to this alpha after this many seconds: `[alpha, secs]`.
    pub sung_fade: Option<[f32; 2]>,
    pub glow_color: String,
    /// `--blyrics-glow-color`'s alpha on words, and on held words.
    pub glow_alpha: f32,
    pub long_glow_alpha: f32,
    pub glow_rem: f32,
    /// A coloured band at the sweep's edge: stops from the edge back, band width in words.
    pub sweep_band: Vec<String>,
    pub sweep_band_width: f32,
    /// Outline of sung text: `[width em]` in `stroke_color`.
    pub stroke_em: f32,
    pub stroke_color: String,
    /// `.blyrics-background-lyric` font size (em).
    pub background_em: f32,
    /// Background vocals' opacity against the line, and their weight.
    pub background_alpha: f32,
    pub background_weight: Weight,
    /// The romanized line under a line not in Latin letters: its colour, its alpha, and its
    /// size against the usual (a third of the line's, times 1.6). Romanization timed word by
    /// word is sung in the line's own colours.
    pub roman_color: String,
    pub roman_alpha: f32,
    pub roman_scale: f32,
    /// The translated line: the same, its usual size a third of the line's, times 2.
    pub trans_color: String,
    pub trans_alpha: f32,
    pub trans_scale: f32,
    /// Which of the two sit in a pill: filled with `pill_color` at `pill_alpha`, outlined in
    /// `pill_line_color` at `pill_line_alpha`.
    pub roman_pill: bool,
    pub trans_pill: bool,
    pub pill_color: String,
    pub pill_alpha: f32,
    pub pill_line_color: String,
    pub pill_line_alpha: f32,
    pub instrumental: Instrumental,
    /// The break's icon, rem across.
    pub instrumental_rem: Option<f32>,
    /// It breathes: `[smallest, largest, secs]`.
    pub instrumental_breathe: Option<[f32; 3]>,
    /// In a glass chip of this white alpha.
    pub instrumental_chip: Option<f32>,
    /// Credits' alpha: `[at rest, focused]`. Below zero: hidden.
    pub credits_alpha: [f32; 2],
    /// Lines fade out at the view's edges, in fractions of it: `[top, bottom]`.
    pub edge_fade: [f32; 2],
    /// Wrapped lines come out about even (`text-wrap: balance`).
    pub balance: bool,
    /// `font_vw` by window width, `[below px, min rem, vw, max rem]`, narrowest first.
    pub font_vw_steps: Vec<[f32; 4]>,
    /// Space above and below lines in full screen, rem.
    pub fullscreen_padding_rem: Option<f32>,
    /// The light behind the active line: `[alpha, px it reaches past the line]`.
    pub aura: Option<[f32; 2]>,
    /// A short bar beside the active line: `[width, height, alpha, px left of it]`.
    pub marker_px: Option<[f32; 4]>,
    /// Sung lines slide away: `[distance rem (negative: left), secs]`.
    pub line_exit: Option<[f32; 2]>,
    /// Lit words fading back when their line ends: `[secs, delay]`.
    pub exit_fade: Option<[f32; 2]>,
    /// A glow colour per singer, v1 first.
    pub agent_glow: Vec<String>,
    /// Colours of the aura, side by side along the line, in place of the sung colour.
    pub aura_colors: Vec<String>,
    /// Colours down the marker bar, in place of the sung colour.
    pub marker_colors: Vec<String>,
    /// A glow around the whole sung line (`text-shadow`): `[px, alpha]`, in these colours, wider each.
    pub active_glow: Option<[f32; 2]>,
    pub active_glow_colors: Vec<String>,
    /// The same on a hovered line.
    pub hover_glow: Option<[f32; 2]>,
    /// Soft colour behind the lyrics' column.
    pub column_overlays: Vec<Overlay>,
    /// Colour in lines not being sung, against full (`filter: saturate`).
    pub rest_saturate: f32,
    /// How long each line takes to scroll by how far it is from the sung one `i`, in ms:
    /// `[above, above log, below, below log, below step]`, as `above + ln(i + 1) * above log`
    /// and `below + ln(i + 1) * below log + i * below step`. Replaces `scroll_secs`.
    pub scroll_curve: Option<[f32; 5]>,
    /// Line-timed lyrics: each word this much after the last, seconds.
    pub line_stagger: f32,
    /// Songs whose lyrics are nothing but an instrumental break show as having none.
    pub hide_instrumental_only: bool,
    /// The sweep's soft edge, in words, and where its two ends finish.
    pub sweep_soft: Option<f32>,
    pub sweep_end: Option<[f32; 2]>,
    /// Unsung text's alpha on a hovered line.
    pub hover_dim_alpha: Option<f32>,
    /// The hover box: white alpha of its outline, and how it pops in `[scale, secs]`.
    pub hover_box_line: f32,
    pub hover_box_pop: Option<[f32; 2]>,
    /// The marker on a hovered line, this alpha.
    pub marker_hover: f32,
    /// The glow's curve, and it finishing over this many seconds after its line ends.
    pub glow_ease: Option<[f32; 4]>,
    pub glow_fade_secs: f32,
    /// Background vocals: em above them, and their lit alpha after they're sung.
    pub background_gap_em: f32,
    pub background_sung_alpha: Option<f32>,
    /// The word shadow's spread against the usual; none on words already lit.
    pub word_shadow_blur: f32,
    pub word_shadow_unsung: bool,
    /// `padding-inline: clamp(min px, vw %, max px)`, in place of `padding_inline`.
    pub padding_vw: Option<[f32; 3]>,
    /// `padding-block: clamp(min px, vh %, max px)` on lines, in place of `line_padding_rem`.
    pub line_padding_vh: Option<[f32; 3]>,
    /// Space above the first line, px.
    pub padding_top: f32,
    /// `padding_inline` in full screen.
    pub fullscreen_inline: Option<[f32; 2]>,
    /// `font_vw` in full screen, in place of `fullscreen_scale`.
    pub font_vw_full: Option<[f32; 3]>,
    /// Credits: in the middle, how heavy, and rem above them.
    pub credits_center: bool,
    pub credits_weight: Weight,
    pub credits_margin_rem: f32,
    /// A soft glow behind the break's glyph, white alpha.
    pub instrumental_glow: f32,
    /// Dots' `[size, gap]`, em.
    pub dot_em: Option<[f32; 2]>,
    /// The ring waves as it closes.
    pub ring_wave: bool,
    /// The Resume Autoscroll button: `[radius px, white fill, white outline]`.
    pub resume_look: [f32; 3],
    /// How long lines take to change while the reader scrolls.
    pub scroll_transition: Option<Timing>,
    /// Opacity's own time while the reader scrolls, when it differs from `scroll_transition`.
    pub scroll_opacity_transition: Option<Timing>,
    /// How much of a word's length unsung words take to rise, on top of `word_rise_secs`.
    pub word_rise_ratio: f32,
    /// Unsung words rest this many em low.
    pub word_rest_em: f32,
    /// The sung line's unsung words' alpha under the pointer.
    pub hover_unsung_alpha: Option<f32>,
    /// `hover_glow` only on the line being sung.
    pub hover_glow_sung_only: bool,
    /// Hovering the panel at all reveals every line, as scrolling does.
    pub panel_reveal: bool,
    /// Background vocals while they're being sung, against the line's: alpha.
    pub background_lit_alpha: Option<f32>,
    /// A sung line leaving goes toward its own side.
    pub line_exit_by_side: bool,
    /// A line turning active sharpens from this blur, in place of its resting one.
    pub active_blur_from: Option<f32>,
    /// The bar beside other singers' lines.
    pub marker_colors_alt: Vec<String>,
    /// `rest_saturate` four lines away and more.
    pub rest_saturate_far: Option<f32>,
    /// The resume button: height, text, black fill, shadow `[px down, blur, alpha]`, moved by `[x, y]` px.
    pub resume_height: Option<f32>,
    pub resume_text_px: Option<f32>,
    pub resume_black: bool,
    pub resume_shadow: Option<[f32; 3]>,
    /// In full screen, the Resume Autoscroll button's own spot: `[px from the lyrics' left,
    /// fraction of their height down]`.
    pub resume_fullscreen: Option<[f32; 2]>,
    /// `--blyrics-scroll-*`.
    pub scroll_secs: f32,
    pub scroll_ease: [f32; 4],
    pub scroll_offset: f32,
    pub early_scroll: f32,
}

impl Default for LyricStyle {
    fn default() -> Self {
        Self {
            agent_align: AgentAlign::Stock,
            weight: Weight::Bold,
            font: "inter".into(),
            rem: 10.0,
            font_rem: vec![[0.0, 3.0]],
            font_vw: None,
            fullscreen_scale: 1.0,
            line_height: 1.333,
            letter_spacing_em: 0.0,
            line_padding_rem: 2.0,
            padding_inline: [0.0, 0.0],
            anchor: 0.37,
            fill: Fill::Sweep,
            dim_alpha: 0.3,
            sung_color: "white".into(),
            agent_colors: Vec::new(),
            dim_from_agent: false,
            past: Vec::new(),
            upcoming: Vec::new(),
            past_line_synced: Vec::new(),
            upcoming_line_synced: Vec::new(),
            past_dim_alpha: None,
            past_color: String::new(),
            opacity_transition: Timing::default(),
            blur_transition: Timing::default(),
            line_ease: None,
            past_opacity_transition: None,
            past_blur_transition: None,
            active_opacity_transition: None,
            active_blur_transition: None,
            pre_sharp_secs: 0.0,
            active_opacity_line_synced: None,
            scroll_opacity: 1.0,
            scroll_scale: None,
            hover_opacity: None,
            hover_box: None,
            reveal_dim_alpha: None,
            line_fade_secs: 0.33,
            hover_reveal: false,
            hover_scale: None,
            rest_scale: 0.95,
            active_scale: 1.0,
            scale_secs: 0.166,
            scale_ease: None,
            scale_exit_ease: None,
            line_enter: None,
            letter_wave: LetterWave::default(),
            wobble: true,
            wobble_secs: 1.0,
            word_bounce: None,
            word_rise_px: 0.0,
            word_rise_secs: 0.4,
            word_rest_scale: 1.0,
            word_gap_em: 0.0,
            word_shadow: None,
            active_alpha: 1.0,
            sweep_lead: 0.1,
            sweep_ratio: 1.6,
            glow_ratio: 1.2,
            glow_min_secs: 1.2,
            sung_fade: None,
            glow_color: "white".into(),
            glow_alpha: 0.5,
            long_glow_alpha: 0.5,
            glow_rem: 0.8,
            sweep_band: Vec::new(),
            sweep_band_width: 0.6,
            stroke_em: 0.0,
            stroke_color: String::new(),
            background_em: 0.75,
            background_alpha: 0.78,
            background_weight: Weight::Semibold,
            roman_color: String::new(),
            roman_alpha: 0.6,
            roman_scale: 1.0,
            trans_color: String::new(),
            trans_alpha: 0.6,
            trans_scale: 1.0,
            roman_pill: true,
            trans_pill: false,
            pill_color: "white".into(),
            pill_alpha: 0.05,
            pill_line_color: "white".into(),
            pill_line_alpha: 0.1,
            instrumental: Instrumental::Note,
            instrumental_rem: None,
            instrumental_breathe: None,
            instrumental_chip: None,
            credits_alpha: [0.2, 0.85],
            edge_fade: [0.0, 0.0],
            balance: false,
            font_vw_steps: Vec::new(),
            fullscreen_padding_rem: None,
            aura: None,
            marker_px: None,
            line_exit: None,
            exit_fade: None,
            agent_glow: Vec::new(),
            aura_colors: Vec::new(),
            marker_colors: Vec::new(),
            active_glow: None,
            active_glow_colors: Vec::new(),
            hover_glow: None,
            column_overlays: Vec::new(),
            rest_saturate: 1.0,
            scroll_curve: None,
            line_stagger: 0.05,
            hide_instrumental_only: false,
            sweep_soft: None,
            sweep_end: None,
            hover_dim_alpha: None,
            hover_box_line: 0.0,
            hover_box_pop: None,
            marker_hover: 0.0,
            glow_ease: None,
            glow_fade_secs: 0.0,
            background_gap_em: 0.1,
            background_sung_alpha: None,
            word_shadow_blur: 1.0,
            word_shadow_unsung: false,
            padding_vw: None,
            line_padding_vh: None,
            padding_top: 0.0,
            fullscreen_inline: None,
            font_vw_full: None,
            credits_center: false,
            credits_weight: Weight::Regular,
            credits_margin_rem: 0.0,
            instrumental_glow: 0.0,
            dot_em: None,
            ring_wave: false,
            resume_look: [10.0, 0.10, 0.2],
            scroll_transition: None,
            scroll_opacity_transition: None,
            word_rise_ratio: 0.0,
            word_rest_em: 0.0,
            hover_unsung_alpha: None,
            hover_glow_sung_only: false,
            panel_reveal: false,
            background_lit_alpha: None,
            line_exit_by_side: false,
            active_blur_from: None,
            marker_colors_alt: Vec::new(),
            rest_saturate_far: None,
            resume_height: None,
            resume_text_px: None,
            resume_black: false,
            resume_shadow: None,
            resume_fullscreen: None,
            scroll_secs: 0.75,
            scroll_ease: [0.86, 0.0, 0.2, 1.0],
            scroll_offset: 0.5,
            early_scroll: 0.54,
        }
    }
}

impl LyricStyle {
    /// The size of unsynced lyrics: a little under the synced ones.
    pub fn plain_size(&self) -> f32 {
        self.font_rem.first().map_or(3.0, |s| s[1]) * self.rem * 0.66
    }
}

// ------------------------------------------------------------------ cover and now playing

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Split,
    LyricsOnly,
    CoverHero,
    /// A small cover in the bottom corner with the title beside it, lyrics above.
    Corner,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Rounded,
    Circle,
    /// A disc that spins slowly while playing.
    Record,
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverStyle {
    pub layout: Layout,
    pub side: Side,
    pub shape: Shape,
    pub radius: f32,
    /// Radius as a fraction of the cover's side, in place of `radius`.
    pub radius_pct: Option<f32>,
    pub spin_secs: f32,
    pub spin_when_paused: bool,
    /// Grooves and a spindle hole on `record`.
    pub record_details: bool,
    pub brightness: f32,
    pub size: f32,
    /// Side as a fraction of the window's height, in place of `size`.
    pub size_vh: Option<f32>,
    /// Largest side in points.
    pub max_px: Option<f32>,
    /// Moved by this much of the window's height: `[x, y]`. It may run off the window.
    pub offset_vh: [f32; 2],
    pub shadow: f32,
    pub shadow_blur: f32,
    pub shadow_offset: f32,
    /// `[px, white alpha]`.
    pub outline: [f32; 2],
    /// The cover's own opacity.
    pub opacity: f32,
    /// Widest, as a fraction of its column.
    pub max_frac: Option<f32>,
    /// A second, wider shadow: `[px down, blur, alpha]`.
    pub shadow2: Option<[f32; 3]>,
    /// A third.
    pub shadow3: Option<[f32; 3]>,
    /// And a fourth and fifth; `y` can be negative, for one that falls upward.
    pub shadow4: Option<[f32; 3]>,
    pub shadow5: Option<[f32; 3]>,
    /// Opening, it also slides in from this share of its side, and fades in.
    pub open_slide: f32,
    pub open_fade: bool,
    /// A gradient over the cover: `[top, bottom]` black alpha.
    pub overlay_gradient: Option<[f32; 2]>,
    /// What changes in full screen.
    pub fullscreen: Option<CoverFullscreen>,
    /// Opening now playing, the cover grows from this scale.
    pub open_scale: f32,
    /// How long that takes.
    pub open_secs: f32,
    /// Largest side by window width: `[[min width, px], ...]`, in place of `max_px`.
    pub size_steps: Vec<[f32; 2]>,
    /// Only the top corners are round, joined to a card under it.
    pub top_only: bool,
    /// Moved inside its column, px: `[x, y]`.
    pub padding: [f32; 2],
    /// A disc slides out of its sleeve when playing and back on pause: seconds.
    pub disc_slide_secs: f32,
    /// Dims this much while the pointer is over it, on top of the theme's brightness.
    pub hover_dim: f32,
}

/// `@media (fullscreen)` rules on the cover.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverFullscreen {
    pub radius: Option<f32>,
    pub size_vh: Option<f32>,
    pub max_px: Option<f32>,
    pub no_outline: bool,
    /// The side as a fraction of its column.
    pub width_frac: Option<f32>,
    /// A disc or circle is a plain rounded cover here.
    pub plain_shape: bool,
    /// Moved inside its column, px.
    pub padding: Option<[f32; 2]>,
    /// Grows from this scale on going full screen, over this long: `[scale, secs]`.
    pub enter: Option<[f32; 2]>,
    /// Settles from this scale on leaving full screen: `[scale, secs]`.
    pub leave: Option<[f32; 2]>,
    /// Where `enter` starts from, down by this fraction of the window's height.
    pub enter_shift_vh: f32,
    /// And `leave`.
    pub leave_shift_vh: f32,
    /// `enter` and `leave` also fade in, over this much of their time.
    pub settle_fade: f32,
    /// Its shadow and brightness here.
    pub shadow: Option<f32>,
    pub brightness: Option<f32>,
    /// The cover small at the bottom left with the title beside it, the lyrics on the right.
    pub corner_layout: bool,
    /// The cover's side and the layout here, in place of the usual.
    pub side: Option<Side>,
    pub layout: Option<Layout>,
    /// Its radius as a fraction of its side, when `radius` isn't set.
    pub radius_pct: Option<f32>,
    /// Only the top corners are round here.
    pub top_only: bool,
}

impl CoverStyle {
    /// The layout, with what full screen changes.
    pub fn layout_in(&self, fullscreen: bool) -> Layout {
        self.fullscreen.filter(|_| fullscreen).and_then(|f| f.layout).unwrap_or(self.layout)
    }
}

impl Default for CoverStyle {
    fn default() -> Self {
        Self {
            layout: Layout::Split,
            side: Side::Left,
            shape: Shape::Rounded,
            radius: 3.0,
            radius_pct: None,
            spin_secs: 60.0,
            spin_when_paused: false,
            record_details: false,
            brightness: 1.0,
            size: 1.0,
            size_vh: None,
            max_px: None,
            offset_vh: [0.0, 0.0],
            shadow: 0.0,
            shadow_blur: 60.0,
            shadow_offset: 0.0,
            outline: [0.0, 0.0],
            opacity: 1.0,
            max_frac: None,
            shadow2: None,
            shadow3: None,
            shadow4: None,
            shadow5: None,
            open_slide: 0.0,
            open_fade: false,
            overlay_gradient: None,
            fullscreen: None,
            open_scale: 1.0,
            open_secs: 0.6,
            size_steps: Vec::new(),
            top_only: false,
            padding: [0.0, 0.0],
            disc_slide_secs: 0.0,
            hover_dim: 0.28,
        }
    }
}

/// The song's title block and what surrounds the cover in now playing.
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NowPlayingStyle {
    pub title_align: Align,
    pub title_px: f32,
    pub artist_px: f32,
    /// The title block in the lyrics' font rather than the interface's.
    pub title_lyric_font: bool,
    pub show_title: bool,
    /// A translucent card in the corner with the song, in place of the title under the cover.
    pub info_card: bool,
    /// The card holds only the text, as wide as that, and stays over a `cover_fullbleed`
    /// cover beside the lyrics in full screen.
    pub info_card_text_only: bool,
    /// Song and Video switch in the header.
    pub show_video_switch: bool,
    /// Corner radius of the video (the cover's when unset).
    pub video_radius: Option<f32>,
    /// Song and Video switch.
    pub switch: SwitchLook,
    /// Title and artist: opacity and weight.
    pub title_alpha: f32,
    pub artist_alpha: f32,
    pub title_weight: Weight,
    pub artist_weight: Weight,
    /// A card around the title block under the cover.
    pub title_card: Option<TitleCard>,
    /// The corner card's look when `info_card` is on: `[black alpha, radius]`.
    pub info_card_look: [f32; 2],
    /// The cover column's share of the view: `[windowed, full screen]`.
    pub panel_frac: Option<[f32; 2]>,
    /// Hovering the cover shows the transport on it.
    pub cover_controls: bool,
    /// Video mode keeps the lyrics beside the video.
    pub video_lyrics: bool,
    /// The video's widest in full screen, as a fraction of the view.
    pub video_max_frac: Option<f32>,
    /// What a song without lyrics says.
    pub no_lyrics_text: String,
    /// How it looks saying it.
    pub no_lyrics: NoLyrics,
    /// Lyrics beside a video: the video's share of the view `[windowed, full screen]`.
    pub video_panel_frac: Option<[f32; 2]>,
    /// The sung line under a video, in a small pill.
    pub video_pill: bool,
    /// The title block's widest, px, and whether it's as wide as the cover.
    pub title_max_px: Option<f32>,
    /// A soft shadow under the title: `[px down, alpha]`.
    pub title_shadow: Option<[f32; 2]>,
    /// Buttons on the cover: `[px, black alpha, hover scale]`.
    pub cover_buttons: [f32; 3],
    /// In full screen, previous and next on the cover when the pointer's over it, as
    /// `[px, black alpha, hover scale]`, whether `cover_controls` is on or not. Only on a
    /// cover too small to be full screen's player (under 280px).
    pub fullscreen_cover_buttons: Option<[f32; 3]>,
    /// The lyrics' panel in full screen, of the view, and its side padding.
    pub fullscreen_panel_frac: Option<f32>,
    /// Padding around everything in full screen, px, in place of the usual.
    pub fullscreen_padding: Option<[f32; 2]>,
    /// In full screen the header slides away as it fades, until the pointer moves.
    pub header_autohide: bool,
    /// The cover's play button: its size, and a bare glyph with no disc.
    pub cover_play_px: f32,
    pub cover_play_bare: bool,
    /// Hovering the cover also shows a capsule with the position and times on it.
    pub cover_progress: bool,
    /// Full screen has a seek bar along the bottom this tall, times on it. 0: none.
    pub fullscreen_progress_px: f32,
    /// The ends of a title too long for its width fade, px.
    pub title_edge_fade: f32,
    /// The corner card at the top, this far from the corner, with these weights: `[title, artist]`.
    pub info_card_top: bool,
    pub info_card_margin: f32,
    pub info_card_weights: Option<[Weight; 2]>,
    /// The title's weight in full screen.
    pub fullscreen_title_weight: Option<Weight>,
    /// The lyrics panel in full screen, from the view's top and bottom, px. Can be negative.
    pub fullscreen_panel_inset: Option<[f32; 2]>,
    /// Full screen's seek bar's corners.
    pub fullscreen_progress_radius: f32,
    /// A cover's play button grows this much under the pointer.
    pub cover_play_hover: f32,
    /// `info_card` only in full screen: elsewhere the usual title block.
    pub info_card_fullscreen_only: bool,
    /// `show_title` in full screen, when it differs.
    pub fullscreen_show_title: Option<bool>,
    /// `[title_px, artist_px]` under the cover in full screen, when they differ.
    pub fullscreen_text_px: Option<[f32; 2]>,
    /// `title_card` in full screen, in place of the usual.
    pub fullscreen_title_card: Option<TitleCard>,
}

impl NowPlayingStyle {
    pub fn shows_title(&self, fullscreen: bool) -> bool {
        self.fullscreen_show_title.filter(|_| fullscreen).unwrap_or(self.show_title)
    }

    /// The song's card in the corner, in place of the title under the cover.
    pub fn shows_info_card(&self, fullscreen: bool) -> bool {
        self.info_card && (fullscreen || !self.info_card_fullscreen_only)
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoLyrics {
    /// The message's size, rem.
    pub rem: f32,
    /// A note over it.
    pub icon: bool,
    /// The cover slides to the middle after this many seconds. Below zero: it stays.
    pub center_after: f32,
    /// It stays up instead of fading out after a few seconds.
    pub stays: bool,
}

impl Default for NoLyrics {
    fn default() -> Self {
        Self { rem: 1.4, icon: false, center_after: -1.0, stays: false }
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SwitchLook {
    /// White alpha behind it and behind the selected side.
    pub back: Option<f32>,
    pub selected: Option<f32>,
    pub radius: Option<f32>,
    /// White alpha of its outline.
    pub stroke: f32,
    /// Black instead of white behind it.
    pub back_black: bool,
    /// `[px down, blur, alpha]`.
    pub shadow: Option<[f32; 3]>,
    /// In the bottom corner rather than in the header.
    pub at_corner: bool,
    /// In the corner, the right one.
    pub at_right: bool,
    /// Song and Video as plain words, the selected one over `selected`.
    pub plain: bool,
    /// Moved down in full screen, px.
    pub y_offset_full: Option<f32>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TitleCard {
    pub fill: f32,
    pub stroke: f32,
    pub radius: f32,
    pub dashed: bool,
    /// `[px down, blur, alpha]`.
    pub shadow: Option<[f32; 3]>,
    /// Joined to the cover above it: no gap, and square top corners.
    pub attached: bool,
    /// Space between its edges and the text, px.
    pub pad: f32,
}

impl Default for NowPlayingStyle {
    fn default() -> Self {
        Self { title_align: Align::Center, title_px: 24.0, artist_px: 16.0, title_lyric_font: false, show_title: true, info_card: false, info_card_text_only: false, show_video_switch: true, video_radius: None, switch: SwitchLook::default(), title_alpha: 1.0, artist_alpha: 1.0, title_weight: Weight::Bold, artist_weight: Weight::Regular, title_card: None, info_card_look: [0.45, 14.0], panel_frac: None, cover_controls: false, video_lyrics: false, video_max_frac: None, no_lyrics_text: String::new(), no_lyrics: NoLyrics::default(), video_panel_frac: None, video_pill: false, title_max_px: None, title_shadow: None, cover_buttons: [44.0, 0.5, 1.0], fullscreen_cover_buttons: None, fullscreen_panel_frac: None, fullscreen_padding: None, header_autohide: false, cover_play_px: 76.0, cover_play_bare: false, cover_progress: false, fullscreen_progress_px: 0.0, title_edge_fade: 0.0, info_card_top: false, info_card_margin: 0.0, info_card_weights: None, fullscreen_title_weight: None, fullscreen_panel_inset: None, fullscreen_progress_radius: 0.0, cover_play_hover: 1.0, info_card_fullscreen_only: false, fullscreen_show_title: None, fullscreen_text_px: None, fullscreen_title_card: None }
    }
}

// ------------------------------------------------------------------ player bar

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerBar {
    #[default]
    Docked,
    Floating,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarAlign {
    /// The middle of the window, moved over where the sidebar is in the way.
    #[default]
    Window,
    /// The middle of what's beside the sidebar.
    Content,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressAt {
    /// Along the bar's top edge.
    #[default]
    Top,
    /// Along its bottom edge.
    Bottom,
    /// Centred above the transport.
    AboveTransport,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayButton {
    /// White disc, dark glyph.
    #[default]
    Disc,
    /// The glyph alone.
    Bare,
    /// White at 10% with a thin outline.
    Ghost,
    /// Filled with the accent.
    Accent,
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Chrome {
    pub glass: f32,
    pub radius: f32,
    pub player_bar: PlayerBar,
    pub bar_height: f32,
    /// A floating bar's corner radius (full pill past half its height).
    pub bar_radius: f32,
    /// Bar colour under `app.bar_alpha`; empty: black, or white in light mode.
    pub bar_color: String,
    /// `[sides, bottom]` of a floating bar.
    pub bar_margin: [f32; 2],
    /// A floating bar's widest, points.
    pub bar_max_px: Option<f32>,
    /// What a floating bar is centered on, with `app.sidebar_full_height`.
    pub bar_align: BarAlign,
    pub progress_at: ProgressAt,
    pub progress_px: f32,
    /// "accent", "white" or "#rrggbb".
    pub progress_color: String,
    pub progress_radius: f32,
    /// A knob on hover.
    pub progress_thumb: bool,
    pub play_button: PlayButton,
    pub hide_volume: bool,
    /// A disc spinning behind the bar's thumbnail, seconds per turn.
    pub disc_secs: Option<f32>,
    /// The thumbnail itself is a spinning disc, seconds per turn.
    pub thumb_disc_secs: Option<f32>,
    /// Bar thumbnail: side and radius.
    pub thumb_px: Option<f32>,
    pub thumb_radius: Option<f32>,
    /// Title and byline.
    pub bar_title_px: f32,
    pub bar_title_weight: Weight,
    pub bar_byline_px: f32,
    pub bar_byline_alpha: f32,
    /// `[px down, blur, alpha]`.
    pub bar_shadow: Option<[f32; 3]>,
    /// White alpha of the bar's outline, in place of the default.
    pub bar_border_alpha: Option<f32>,
    /// Bar buttons: scale and resting opacity. Kept usable: at least 0.75 and 0.5.
    pub icon_scale: f32,
    pub icon_alpha: f32,
    pub progress_alpha: f32,
    pub progress_track: f32,
    /// A gradient along the filled part, in place of `progress_color`.
    pub progress_gradient: Vec<String>,
    pub time_weight: Weight,
    pub time_alpha: f32,
    /// Where the transport and the song go.
    pub bar_layout: BarLayout,
    /// The bar's fill over now playing, when it differs: black alpha.
    pub bar_np_alpha: Option<f32>,
    /// The cover shows through the bar at this opacity while now playing is closed.
    pub bar_cover_alpha: f32,
    /// The volume slider folds into its icon until hovered.
    pub volume_on_hover: bool,
    /// A byline too long for the bar scrolls while hovered.
    pub byline_marquee: bool,
    /// Its edges fade rather than cut: px.
    pub marquee_fade: f32,
    /// The bar's insides: `[sides, top]` px.
    pub bar_pad: Option<[f32; 2]>,
    /// The transport's spacing and its smaller buttons' size against the usual; the play button's size.
    pub transport_gap: f32,
    pub transport_scale: f32,
    pub play_scale: f32,
    /// Previous and next at rest.
    pub side_alpha: f32,
    /// The transport moved along the bar, px.
    pub transport_shift: f32,
    /// A block behind the song: `[white alpha, radius]`.
    pub track_block: Option<[f32; 2]>,
    /// Where the time goes.
    pub time_at: TimeAt,
    /// The heart shows only while the pointer is on the song. Right click there has the song's whole menu.
    pub like_on_hover: bool,
    pub like_hover_scale: f32,
    /// The progress line kept this far from the bar's sides, and its knob: radius and a dot in it.
    pub progress_inset: f32,
    pub progress_thumb_px: f32,
    pub progress_thumb_dot: bool,
    /// The docked bar's outline over now playing too.
    pub bar_np_border: bool,
    /// A floating bar has no outline over now playing.
    pub bar_np_no_edge: bool,
    /// A tint across the bar, left to right, in `bar_tint_alpha`.
    pub bar_tint: Vec<String>,
    pub bar_tint_alpha: f32,
    /// The outline's colour in place of white, and only along the docked bar's top.
    pub bar_edge_color: String,
    pub bar_edge_top: bool,
    /// A docked bar's shadow up over the page: `[px, alpha]`.
    pub bar_docked_shadow: Option<[f32; 2]>,
    /// A glow around the bar's thumbnail: `[blur px, alpha]`, in `thumb_glow_color`.
    pub thumb_glow: Option<[f32; 2]>,
    pub thumb_glow_color: String,
    /// The seek tip's fill and text.
    pub tip_fill: String,
    pub tip_text: String,
    /// A progress line over the transport: its width as a fraction of the bar.
    pub progress_width_frac: Option<f32>,
    /// The knob's colour, its dot's colour, and the dot against the knob.
    pub progress_thumb_color: String,
    pub progress_thumb_dot_color: String,
    pub progress_thumb_dot_frac: f32,
    /// The knob as a pill, `[width, height]`.
    pub progress_thumb_pill: Option<[f32; 2]>,
    /// A scrolling byline goes round in this many seconds, in place of a fixed speed.
    pub marquee_secs: Option<f32>,
    /// The transport moved along the bar, as a fraction of its width.
    pub transport_shift_frac: f32,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeAt {
    /// By the volume.
    #[default]
    Right,
    /// Under the transport.
    UnderTransport,
    /// Over the progress line, with `progress_at` `above_transport`.
    AboveProgress,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarLayout {
    /// The song on the left, the transport in the middle.
    #[default]
    SongLeft,
    /// The transport on the left, the song in the middle: stock YouTube Music.
    SongMiddle,
}

impl Default for Chrome {
    fn default() -> Self {
        Self {
            glass: 1.0,
            radius: 18.0,
            player_bar: PlayerBar::Docked,
            bar_height: 72.0,
            bar_radius: 18.0,
            bar_color: String::new(),
            bar_margin: [14.0, 14.0],
            bar_max_px: None,
            bar_align: BarAlign::Window,
            progress_at: ProgressAt::Top,
            progress_px: 3.0,
            progress_color: "accent".into(),
            progress_radius: 0.0,
            progress_thumb: true,
            play_button: PlayButton::Disc,
            hide_volume: false,
            disc_secs: None,
            thumb_disc_secs: None,
            thumb_px: None,
            thumb_radius: None,
            bar_title_px: 15.0,
            bar_title_weight: Weight::Semibold,
            bar_byline_px: 13.5,
            bar_byline_alpha: 1.0,
            bar_shadow: None,
            bar_border_alpha: None,
            icon_scale: 1.0,
            icon_alpha: 1.0,
            progress_alpha: 1.0,
            progress_track: 0.12,
            progress_gradient: Vec::new(),
            time_weight: Weight::Regular,
            time_alpha: 1.0,
            bar_layout: BarLayout::SongLeft,
            bar_np_alpha: None,
            bar_cover_alpha: 0.0,
            volume_on_hover: false,
            byline_marquee: false,
            marquee_fade: 0.0,
            bar_pad: None,
            transport_gap: 1.0,
            transport_scale: 1.0,
            play_scale: 1.0,
            side_alpha: 1.0,
            transport_shift: 0.0,
            track_block: None,
            time_at: TimeAt::Right,
            like_on_hover: false,
            like_hover_scale: 1.0,
            progress_inset: 0.0,
            progress_thumb_px: 7.0,
            progress_thumb_dot: false,
            bar_np_border: true,
            bar_np_no_edge: false,
            bar_tint: Vec::new(),
            bar_tint_alpha: 0.0,
            bar_edge_color: String::new(),
            bar_edge_top: false,
            bar_docked_shadow: None,
            thumb_glow: None,
            thumb_glow_color: String::new(),
            tip_fill: String::new(),
            tip_text: String::new(),
            progress_width_frac: None,
            progress_thumb_color: String::new(),
            progress_thumb_dot_color: String::new(),
            progress_thumb_dot_frac: 0.4,
            progress_thumb_pill: None,
            marquee_secs: None,
            transport_shift_frac: 0.0,
        }
    }
}

// ------------------------------------------------------------------ the rest of the app

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageBg {
    /// Whatever the background mode shows in now playing.
    Same,
    /// Blurred cover, no motion.
    Static,
    /// Dark with a soft gradient in the cover's colour.
    Accent,
    /// The preset's solid colour.
    #[default]
    Solid,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarStyle {
    Glass,
    #[default]
    Transparent,
    Solid,
    /// A rounded glass card inset from the window edges.
    Floating,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavStyle {
    /// Light translucent pill.
    #[default]
    Pill,
    /// Pill tinted with the accent, accent icon.
    Accent,
    /// Accent bar at the left edge, no fill.
    Bar,
    /// No fill: the item's text and icon take the accent.
    Text,
    /// A white block with dark text.
    Inverse,
}

#[derive(Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChipStyle {
    /// Translucent; selected is the text colour.
    #[default]
    Pill,
    Outline,
    /// Selected is the accent.
    Accent,
    /// Selected is translucent with accent text.
    Tonal,
    /// White at 10% with a thin outline, also when selected.
    Ghost,
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppStyle {
    pub font: String,
    pub page_bg: PageBg,
    pub page_dim: Option<f32>,
    pub sidebar: SidebarStyle,
    pub sidebar_alpha: f32,
    pub sidebar_border: f32,
    /// Down to the window's bottom edge, beside a floating bar instead of above it.
    pub sidebar_full_height: bool,
    pub bar_alpha: f32,
    pub bar_border: bool,
    pub nav: NavStyle,
    pub chip: ChipStyle,
    pub chip_radius: Option<f32>,
    pub card_radius: f32,
    /// White fill and outline alpha behind cards' art and rows.
    pub card_fill: f32,
    pub card_stroke: f32,
    pub thumb_radius: f32,
    pub panel_radius: f32,
    /// Menus and popups, when they differ from `panel_radius`.
    pub menu_radius: Option<f32>,
    /// White outline alpha on menus and dialogs.
    pub menu_border: f32,
    /// Menu colour; empty: the app's own.
    pub menu_color: String,
    pub hover: f32,
    pub text_dim: String,
    pub search_radius: f32,
    pub search_alpha: f32,
    pub search_border: f32,
    pub hide_scrollbars: bool,
    /// The accent also on the play button, sliders and toggles.
    pub accent_controls: bool,
    /// Pages sit on a layered sheet over the background: its white alpha and top-left radius.
    pub sheet: Option<[f32; 2]>,
    /// Every weight of interface text in bold.
    pub all_bold: bool,
    pub controls: Controls,
    pub nav_item: NavItem,
    pub chip_look: ChipLook,
    pub card_look: CardLook,
    pub row_look: RowLook,
    pub menu_look: MenuLook,
    pub search_look: SearchLook,
    pub top_bar: TopBarLook,
    pub toast_look: ToastLook,
    pub toggle_look: ToggleLook,
    /// Scrollbars: `[width px, white alpha]`.
    pub scrollbar: Option<[f32; 2]>,
    /// Section headings: px and weight, and the strapline's opacity.
    pub heading_px: f32,
    pub heading_weight: Weight,
    pub strap_alpha: f32,
    /// A wash down from the top of the pages: `[colour alpha, px]`, in `page_wash_color`.
    pub page_wash: Option<[f32; 2]>,
    pub page_wash_color: String,
    /// New pages rise this many px as they fade in.
    pub page_rise_px: f32,
    /// Album and playlist pages open under their art, at this opacity, fading out down the header.
    pub immersive_header: Option<f32>,
    /// Their title's size.
    pub header_title_px: f32,
    /// What really frosts what's behind it (OpenGL; elsewhere the plain tint stands in).
    pub glass: GlassLook,
    /// Things loading show a shape morphing, not a spinner.
    pub morph_loader: bool,
    /// Corners on the cover, search box, rows, menus and toasts are squircles (`corner-shape: superellipse(2)`).
    pub squircle: bool,
    /// Scrollbars' colour in place of white, and none on Home.
    pub scrollbar_color: String,
    pub scrollbar_home_hidden: bool,
    /// Section headings' letter spacing, em.
    pub heading_tracking_em: f32,
    pub header_title_weight: Weight,
    /// Artist and album headers: their picture's opacity in place of the default, and a wash down them
    /// from this black alpha to this one.
    pub header_image_alpha: Option<f32>,
    pub header_gradient: Option<[f32; 2]>,
    /// Text boxes outside the top row.
    pub input: Option<InputLook>,
    /// Dialogs have only a line along their bottom.
    pub dialog_bottom_line: bool,
    /// Up next: heading in capitals, on a card of the cover.
    pub queue_upper: bool,
    pub queue_card: bool,
    /// Now playing's flat colour when it differs from the pages'.
    pub np_solid: String,
    /// Durations in even-width digits.
    pub tabular_digits: bool,
    /// The pages' background: saturation, contrast and zoom in place of now playing's.
    pub page_saturation: Option<f32>,
    pub page_contrast: f32,
    pub page_scale: Option<f32>,
    /// New pages slide up from this far on opening now playing... and a plain fade if 0.
    pub np_open_secs: f32,
    /// The main text colour on dark pages.
    pub text_color: String,
    /// How long the interface's small fades take: hovers, presses, selections.
    pub ui_fade_secs: Option<f32>,
    /// A playlist's art: its shadow `[px down, blur, alpha]` and its growth under the pointer.
    pub header_art_shadow: Option<[f32; 3]>,
    pub header_art_hover: f32,
    /// A playlist's Play button's shadow, in the accent: `[px down, blur, alpha]`.
    pub header_play_shadow: Option<[f32; 3]>,
    /// The queue's rows, where they differ.
    pub queue_look: QueueLook,
    /// An artist's top songs in this many columns, on a wide page.
    pub top_songs_cols: u32,
    /// The theme's own icons, by name: home, explore, library, listen_together, recap, search, settings, previous, play, pause, next, shuffle, repeat, repeat_one, up_next, lyrics, song, video, volume, volume_low, mute, like, dislike, playlist, artist, album, mix, download, add, timer.
    pub icons: std::collections::HashMap<String, VectorIcon>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputLook {
    pub fill: f32,
    pub radius: f32,
    /// A ring on the focused box, in the accent.
    pub focus_px: f32,
    /// The ring in white at this alpha, in place of the accent.
    pub focus_white: Option<f32>,
}

impl Default for InputLook {
    fn default() -> Self {
        Self { fill: 0.08, radius: 8.0, focus_px: 0.0, focus_white: None }
    }
}

/// The ring on whatever has keyboard focus.
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FocusRing {
    pub color: String,
    pub px: f32,
    /// A dark line inside it, px.
    pub inner_px: f32,
}

impl Default for FocusRing {
    fn default() -> Self {
        Self { color: "white".into(), px: 2.0, inner_px: 0.0 }
    }
}

/// `backdrop-filter`s: `[blur px, saturation, contrast]`.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GlassLook {
    /// The top row. The page scrolls under it.
    pub top_bar: Option<[f32; 3]>,
    /// A floating player bar. The page scrolls under it.
    pub bar: Option<[f32; 3]>,
    pub menu: Option<[f32; 3]>,
    pub search_drop: Option<[f32; 3]>,
    pub toast: Option<[f32; 3]>,
    pub dialog: Option<[f32; 3]>,
    /// The play button on a card's art.
    pub card_play: Option<[f32; 3]>,
    /// Over the cover and the background in now playing.
    pub title_card: Option<[f32; 3]>,
    pub tabs: Option<[f32; 3]>,
    pub switch: Option<[f32; 3]>,
    pub resume: Option<[f32; 3]>,
    pub instrumental: Option<[f32; 3]>,
    /// The search box itself.
    pub search: Option<[f32; 3]>,
}

/// Buttons in general.
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Controls {
    /// Opacity of sidebar items, icons, the search box and tabs at rest. Kept readable: at least 0.5.
    pub idle_alpha: f32,
    /// White alpha of a 1 px outline on ghost fills.
    pub ghost_outline: f32,
    pub press_scale: f32,
    pub hover_scale: f32,
    /// A shelf's scroll arrows on hover: `[scale, degrees turned]`.
    pub arrow_hover: Option<[f32; 2]>,
    /// White alpha of a button, added on hover.
    pub button_fill: f32,
    pub button_hover: f32,
    /// The Play pill in the accent.
    pub accent_primary: bool,
    /// White alpha of an outline on hover, and of a fill while pressed.
    pub hover_border: f32,
    pub press_fill: f32,
    /// `[px down, blur, alpha]` under buttons.
    pub shadow: Option<[f32; 3]>,
    /// Pressing a card, chip or row shrinks it to this.
    pub press_cards: f32,
    pub press_chips: f32,
    pub press_rows: f32,
    /// The bar's play button on hover.
    pub play_hover_scale: f32,
    /// How keyboard focus shows.
    pub focus: Option<FocusRing>,
    /// Interface motion overshoots slightly.
    pub spring: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self { idle_alpha: 1.0, ghost_outline: 0.0, press_scale: 0.9, hover_scale: 1.0, arrow_hover: None, button_fill: 0.10, button_hover: 0.08, accent_primary: false, hover_border: 0.0, press_fill: 0.0, shadow: None, press_cards: 1.0, press_chips: 1.0, press_rows: 1.0, play_hover_scale: 1.05, focus: None, spring: false }
    }
}

/// Sidebar entries.
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NavItem {
    pub radius: Option<f32>,
    pub height: f32,
    pub hover: f32,
    pub selected: f32,
    /// Px an entry slides on hover.
    pub slide: f32,
    /// Starts as an icon rail; the menu button still opens it.
    pub rail: bool,
    pub rail_px: f32,
    /// Labels under the rail's icons.
    pub rail_labels: bool,
    /// The sidebar's width, px, in place of the usual.
    pub width: Option<f32>,
    /// White alpha while pressed.
    pub press: f32,
    /// No line between the top entries and the playlists.
    pub hide_divider: bool,
    /// The sidebar's fill only once the page has scrolled.
    pub scroll_fill: bool,
    /// `selected` on now playing's bar... and over a page, as it differs.
    pub side_margin: f32,
    /// A heading over the playlists, in place of PLAYLISTS, and whether it has a + for a new
    /// one (it does unless the theme says `false`; never on the rail).
    pub playlists_label: String,
    pub playlists_plus: bool,
    /// The sidebar's top shows the blurred cover, fading out: `[alpha, px]`.
    pub cover_tint: Option<[f32; 2]>,
    /// The selected entry's fill in this colour, at `selected`'s alpha.
    pub selected_fill: String,
    /// The Bar style's bar, px tall.
    pub bar_px: f32,
    /// Entries' height on the rail, in place of `height`.
    pub rail_height: Option<f32>,
    /// A hovered entry's fill grows by this.
    pub hover_zoom: f32,
}

impl Default for NavItem {
    fn default() -> Self {
        Self { radius: None, height: 42.0, hover: 0.05, selected: 0.10, slide: 0.0, rail: false, rail_px: 76.0, rail_labels: false, width: None, press: 0.0, hide_divider: false, scroll_fill: false, side_margin: 0.0, playlists_label: String::new(), playlists_plus: true, cover_tint: None, selected_fill: String::new(), bar_px: 20.0, rail_height: None, hover_zoom: 1.0 }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChipLook {
    pub height: f32,
    /// White alpha at rest and added on hover, in place of the chip style's.
    pub fill: Option<f32>,
    pub hover: Option<f32>,
    /// Selected fill ("white", "accent", "#rrggbb", or empty for the style's) and its alpha.
    pub selected_fill: String,
    pub selected_alpha: f32,
    pub selected_text: String,
    pub weight: Weight,
    /// White alpha of its outline, and its weight when selected.
    pub border: f32,
    pub selected_weight: Option<Weight>,
    /// Joined in a row like a segmented control: `[outer radius, inner radius, gap]`.
    pub segmented: Option<[f32; 3]>,
    /// A hovered chip rises this far, px; text colour of unselected chips.
    pub hover_lift: f32,
    pub text_color: String,
}

impl Default for ChipLook {
    fn default() -> Self {
        Self { height: 34.0, fill: None, hover: None, selected_fill: String::new(), selected_alpha: 1.0, selected_text: String::new(), weight: Weight::Semibold, border: 0.0, selected_weight: None, segmented: None, hover_lift: 0.0, text_color: String::new() }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardLook {
    /// The whole art's scale on hover.
    pub hover_scale: f32,
    /// `[px down, blur, alpha]` on hover.
    pub shadow: Option<[f32; 3]>,
    pub title_px: f32,
    pub title_weight: Weight,
    pub subtitle_alpha: f32,
    /// The picture's zoom inside the art on hover, and how much it dims.
    pub image_zoom: f32,
    pub image_dim: f32,
    /// White alpha of a 1 px outline on every picture.
    pub image_outline: f32,
    /// Play button on the art: side px, black alpha, and whether hover turns it the accent.
    pub play_px: f32,
    pub play_alpha: f32,
    pub play_hover_accent: bool,
    /// The shadow shows at rest too, and the card lifts this many px on hover.
    pub shadow_rest: bool,
    pub lift_px: f32,
    /// The play button's inner ring in white alpha, and its scale on hover.
    pub play_ring: f32,
    pub play_hover_scale: f32,
    /// The ⋮ button lights up in the accent on hover.
    pub menu_hover_accent: bool,
    /// The play button: in the art's middle, a bare glyph with no disc, its colours, its fill under the pointer, the glyph's size.
    pub play_center: bool,
    pub play_bare: bool,
    pub play_color: String,
    pub play_glyph_color: String,
    pub play_hover_alpha: Option<f32>,
    pub play_glyph_px: f32,
}

impl Default for CardLook {
    fn default() -> Self {
        Self { hover_scale: 1.0, shadow: None, title_px: 14.5, title_weight: Weight::Semibold, subtitle_alpha: 1.0, image_zoom: 0.06, image_dim: 0.28, image_outline: 0.0, play_px: 44.0, play_alpha: 0.62, play_hover_accent: false, shadow_rest: false, lift_px: 0.0, play_ring: 0.0, play_hover_scale: 1.0, menu_hover_accent: false, play_center: false, play_bare: false, play_color: String::new(), play_glyph_color: String::new(), play_hover_alpha: None, play_glyph_px: 10.0 }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RowLook {
    pub height: f32,
    pub thumb_px: f32,
    pub radius: f32,
    pub hover: f32,
    pub current: f32,
    /// The playing row's tint in place of white, with its alpha in `current`.
    pub current_color: String,
    /// A bar at the playing row's left edge, px.
    pub current_bar: f32,
    /// A white line between rows, this alpha.
    pub separator: f32,
    /// The ⋮ button shows only on hover. Right click still opens the same menu.
    pub hover_menu: bool,
    /// Its dots run across rather than down.
    pub menu_dots_across: bool,
    /// A hovered row: its scale and an outline in white alpha.
    pub hover_scale: f32,
    pub hover_border: f32,
    /// Its picture: corner radius in place of the app's, zoom and how much it dims on hover.
    pub thumb_radius: Option<f32>,
    pub image_zoom: f32,
    pub image_dim: f32,
    /// Space inside the row's left and right, px.
    pub pad: f32,
    /// Artists, plays and durations: their alpha.
    pub byline_alpha: f32,
    /// A hovered row rises this far, px.
    pub hover_lift: f32,
}

/// An icon as SVG path data, filled.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VectorIcon {
    /// `[width, height]` of the path's box, and `[x, y]` of its corner when that isn't zero.
    pub view: [f32; 2],
    #[serde(default)]
    pub origin: [f32; 2],
    pub d: String,
    /// Mirrored left to right.
    #[serde(default)]
    pub flip: bool,
    /// Drawn as a line this wide with round ends, in the path's units, instead of filled.
    #[serde(default)]
    pub stroke: f32,
    /// What it does when the pointer comes over it. None: it stays still.
    #[serde(default)]
    pub moves: Vec<IconMove>,
    /// On `like` and `dislike`: pieces fly off it as it's clicked.
    #[serde(default)]
    pub burst: bool,
}

/// One movement of an icon's gesture, once through its values.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IconMove {
    /// Which of its pieces move: each `M` or `m` of the path starts one, in order from 0. None:
    /// all of them. In a filled icon a hole goes with the shape it's in, and an icon of more than
    /// 16 pieces is a single one.
    #[serde(default)]
    pub pieces: Vec<usize>,
    /// The point they move around, in a box of 24.
    #[serde(default = "icon_middle")]
    pub around: [f32; 2],
    pub how: MoveKind,
    /// The values it goes through, evenly spaced.
    pub keys: Vec<f32>,
    /// How long it takes, and how long it waits first.
    pub secs: f32,
    #[serde(default)]
    pub delay: f32,
}

fn icon_middle() -> [f32; 2] {
    [12.0, 12.0]
}

/// How an icon's pieces move, and what its values are.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    /// Turns, in degrees.
    Turn,
    /// Waves like a flag, in degrees.
    Wave,
    /// Moves sideways, in a box of 24.
    Slide,
    /// Moves down, in a box of 24.
    Lift,
    /// Stretches up and down, as a factor.
    Tall,
    /// Grows, as a factor.
    Grow,
    /// Fades, as an opacity.
    Show,
}

impl MoveKind {
    /// The value that leaves a piece as it is.
    pub fn rest(self) -> f32 {
        match self {
            Self::Turn | Self::Wave | Self::Slide | Self::Lift => 0.0,
            Self::Tall | Self::Grow | Self::Show => 1.0,
        }
    }
}

/// The queue's rows, where they differ from every other list's.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueueLook {
    pub thumb_radius: Option<f32>,
    pub radius: Option<f32>,
    pub pad: Option<f32>,
    pub hover_border: Option<f32>,
    pub image_zoom: Option<f32>,
    pub image_dim: Option<f32>,
    /// The panel's own space at its sides, px.
    pub side_pad: f32,
    /// Space under the current song's row, px.
    pub current_gap: f32,
}

impl Default for RowLook {
    fn default() -> Self {
        Self { height: 56.0, thumb_px: 40.0, radius: 8.0, hover: 0.07, current: 0.07, current_color: String::new(), current_bar: 0.0, separator: 0.0, hover_menu: false, menu_dots_across: false, hover_scale: 1.0, hover_border: 0.0, thumb_radius: None, image_zoom: 0.0, image_dim: 0.5, pad: 10.0, byline_alpha: 1.0, hover_lift: 0.0 }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MenuLook {
    pub row_px: f32,
    pub hover: f32,
    /// `menu_color`'s alpha.
    pub alpha: f32,
    /// The icon on the row's right.
    pub icon_right: bool,
    /// `[px down, blur, alpha]`.
    pub shadow: Option<[f32; 3]>,
    /// A hovered row's corner radius; left out, the menu's less its inset, so the two
    /// curves nest.
    pub row_radius: Option<f32>,
    /// Opens from this scale, over this many seconds: `[scale, secs]`.
    pub pop: Option<[f32; 2]>,
    /// Rows slide this far in as the menu opens.
    pub item_slide: f32,
    /// White alpha of a line between rows.
    pub separator: f32,
    /// Narrowest, px.
    pub min_px: f32,
    /// Hovered rows' icon and text slide this far, px.
    pub row_slide: f32,
    /// Dialogs' alpha, where it differs from a menu's.
    pub dialog_alpha: Option<f32>,
}

impl Default for MenuLook {
    fn default() -> Self {
        Self { row_px: 36.0, hover: 0.12, alpha: 1.0, icon_right: false, shadow: None, row_radius: None, pop: None, item_slide: 0.0, separator: 0.0, min_px: 260.0, row_slide: 0.0, dialog_alpha: None }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SearchLook {
    pub height: f32,
    pub max_px: f32,
    /// In place of white at `search_alpha`, with that alpha.
    pub color: String,
    /// Focused: this colour outlines it, with a ring of `focus_ring` px.
    pub focus_color: String,
    pub focus_ring: f32,
    pub drop_radius: Option<f32>,
    /// Accent on its icon.
    pub accent_icon: bool,
    /// Its colour while its suggestions are open, and its bottom corners square then, with them attached.
    pub open_color: String,
    pub attached: bool,
    /// Focused: a line along its bottom in `focus_color` rather than an outline.
    pub underline: bool,
    /// The list's outline in white alpha, and its rows' radius.
    pub drop_ring: f32,
    pub item_radius: f32,
    /// The list opens downward from nothing.
    pub drop_grow: bool,
    /// The list's alpha, where it differs from a menu's.
    pub drop_alpha: Option<f32>,
}

impl Default for SearchLook {
    fn default() -> Self {
        Self { height: 42.0, max_px: 560.0, color: String::new(), focus_color: String::new(), focus_ring: 0.0, drop_radius: None, accent_icon: false, open_color: String::new(), attached: false, underline: false, drop_ring: 0.0, item_radius: 8.0, drop_grow: false, drop_alpha: None }
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TopBarLook {
    /// A pill around the row, this wide at most.
    pub capsule_px: Option<f32>,
    /// Its fill: `[black alpha, radius]`.
    pub capsule: [f32; 2],
    /// A band behind the row, fading out below it: `[black alpha, px]`.
    pub band: Option<[f32; 2]>,
    /// Its colour in place of black, and whether it only comes once the page has scrolled.
    pub band_color: String,
    pub band_on_scroll: bool,
    /// The name's last word in this colour, and the name at the start of this row too.
    pub logo_color2: String,
    pub logo_in_bar: bool,
    /// A name in place of the sidebar's logo, in `logo_color`.
    pub logo_text: String,
    pub logo_color: String,
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToastLook {
    pub color: String,
    pub alpha: f32,
    /// White alpha of its outline, and how wide.
    pub border: [f32; 2],
    pub radius: f32,
    pub secs: f32,
    pub text_color: String,
}

impl Default for ToastLook {
    fn default() -> Self {
        Self { color: String::new(), alpha: 1.0, border: [0.0, 0.0], radius: 12.0, secs: 4.1, text_color: String::new() }
    }
}

/// Settings' toggles.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToggleLook {
    /// `[width, height]`.
    pub size: Option<[f32; 2]>,
    pub knob: Option<f32>,
    /// Off is an outline, not a fill.
    pub outline: bool,
    /// On is too, in white.
    pub on_outline: bool,
    /// Off's outline: `[px, white alpha]`, in place of a thin line in the dim colour.
    pub off_outline: Option<[f32; 2]>,
}

impl Default for AppStyle {
    fn default() -> Self {
        Self {
            font: "inter".into(),
            page_bg: PageBg::Solid,
            page_dim: None,
            sidebar: SidebarStyle::Transparent,
            sidebar_alpha: 0.28,
            sidebar_border: 0.0,
            sidebar_full_height: false,
            bar_alpha: 1.0,
            bar_border: false,
            nav: NavStyle::Pill,
            chip: ChipStyle::Pill,
            chip_radius: None,
            card_radius: 3.0,
            card_fill: 0.0,
            card_stroke: 0.0,
            thumb_radius: 2.0,
            panel_radius: 8.0,
            menu_radius: None,
            menu_border: 0.0,
            menu_color: String::new(),
            hover: 1.0,
            text_dim: "#aaaaaa".into(),
            search_radius: 8.0,
            search_alpha: 0.09,
            search_border: 0.0,
            hide_scrollbars: false,
            accent_controls: false,
            sheet: None,
            all_bold: false,
            controls: Controls::default(),
            nav_item: NavItem::default(),
            chip_look: ChipLook::default(),
            card_look: CardLook::default(),
            row_look: RowLook::default(),
            menu_look: MenuLook::default(),
            search_look: SearchLook::default(),
            top_bar: TopBarLook::default(),
            toast_look: ToastLook::default(),
            toggle_look: ToggleLook::default(),
            scrollbar: None,
            heading_px: 24.0,
            heading_weight: Weight::Bold,
            strap_alpha: 1.0,
            page_wash: None,
            page_wash_color: String::new(),
            page_rise_px: 0.0,
            immersive_header: None,
            header_title_px: 40.0,
            glass: GlassLook::default(),
            morph_loader: false,
            squircle: false,
            scrollbar_color: String::new(),
            scrollbar_home_hidden: false,
            heading_tracking_em: 0.0,
            header_title_weight: Weight::Bold,
            header_image_alpha: None,
            header_gradient: None,
            input: None,
            dialog_bottom_line: false,
            queue_upper: false,
            queue_card: false,
            np_solid: String::new(),
            tabular_digits: false,
            page_saturation: None,
            page_contrast: 1.0,
            page_scale: None,
            np_open_secs: 0.42,
            text_color: String::new(),
            ui_fade_secs: None,
            header_art_shadow: None,
            header_art_hover: 1.0,
            header_play_shadow: None,
            queue_look: QueueLook::default(),
            top_songs_cols: 1,
            icons: Default::default(),
        }
    }
}

// ------------------------------------------------------------------ a theme

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub creators: Vec<String>,
    pub blurb: String,
    /// What this was ported from, and which version.
    pub source: String,
    pub background: Background,
    /// "cover" (sampled from the art), "system" (the Windows accent colour, else the
    /// cover's), or a fixed "#rrggbb".
    pub accent: String,
    pub lyrics: LyricStyle,
    pub cover: CoverStyle,
    pub now_playing: NowPlayingStyle,
    pub chrome: Chrome,
    pub app: AppStyle,
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            creators: Vec::new(),
            blurb: String::new(),
            source: String::new(),
            background: Background::default(),
            accent: "#ff0033".into(),
            lyrics: LyricStyle::default(),
            cover: CoverStyle::default(),
            now_playing: NowPlayingStyle::default(),
            chrome: Chrome::default(),
            app: AppStyle::default(),
        }
    }
}

impl Preset {
    /// The accent to use given the one sampled from the current cover.
    pub fn accent(&self, from_cover: Color32) -> Color32 {
        if self.accent == "system" {
            return crate::theme::system_accent().unwrap_or(from_cover);
        }
        hex(&self.accent).unwrap_or(from_cover)
    }

    /// The page colour: the theme's, or in light mode its own or one derived from it.
    pub fn solid(&self) -> Color32 {
        let dark = colour(&self.background.solid).unwrap_or(crate::theme::bg());
        if !crate::theme::light() {
            return dark;
        }
        colour(&self.background.solid_light).unwrap_or_else(|| derived_light(dark))
    }
}

/// A theme with no light colour of its own: near-white, keeping a trace of its dark one's hue.
fn derived_light(dark: Color32) -> Color32 {
    let tint = |c: u8| 243 + (c as u32 * 9 / 255) as u8;
    Color32::from_rgb(tint(dark.r()), tint(dark.g()), tint(dark.b()))
}

/// Resolve a colour name from the presets: "white", "black", "accent"/"cover", or "#rrggbb".
pub fn paint(name: &str, accent: Color32) -> Color32 {
    match name {
        "accent" | "cover" => accent,
        "white" | "" => Color32::WHITE,
        "black" => Color32::BLACK,
        s => hex(s).unwrap_or(Color32::WHITE),
    }
}

/// A theme's colour where leaving it out means something of its own (the stock look, a
/// colour worked out from others): "white", "black" or "#rrggbb", else `None`.
pub fn colour(name: &str) -> Option<Color32> {
    match name {
        "white" => Some(Color32::WHITE),
        "black" => Some(Color32::BLACK),
        s => hex(s),
    }
}

/// `colour`, where the accent is at hand: "accent"/"cover" too.
pub fn colour_or(name: &str, accent: Color32) -> Option<Color32> {
    match name {
        "accent" | "cover" => Some(accent),
        s => colour(s),
    }
}

/// "#rrggbb" as a colour.
pub fn hex(s: &str) -> Option<Color32> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/theme_presets.rs"));

/// Every built-in theme: the app's own, then Classic.
pub fn all() -> &'static [Preset] {
    static ALL: OnceLock<Vec<Preset>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<Preset> = FILES
            .iter()
            .filter_map(|(file, json)| match serde_json::from_str::<Preset>(json) {
                Ok(p) => Some(p),
                Err(e) => {
                    log::error!("theme {file}: {e}");
                    None
                }
            })
            .collect();
        v.sort_by_key(|p| p.id != DEFAULT_ID);
        v
    })
}

/// The theme by this id: a built-in one, else an installed one, else the app's own.
pub fn get(id: &str) -> &'static Preset {
    find(id).unwrap_or(&all()[0])
}

/// The theme by this id, if it's here.
pub fn find(id: &str) -> Option<&'static Preset> {
    let id = current_id(id);
    all().iter().find(|p| p.id == id).or_else(|| registry().iter().copied().find(|p| p.id == id))
}

/// The pill mini player's lyrics, in any theme: as the theme Lucid, by drago-oo, had them
/// when it came with the app. No theme, so it's in no list.
pub fn pill_lyrics() -> &'static LyricStyle {
    static PILL: OnceLock<LyricStyle> = OnceLock::new();
    PILL.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/themes/pill-lyrics.json")).unwrap_or_else(|e| {
            log::error!("pill lyrics: {e}");
            LyricStyle::default()
        })
    })
}

/// The theme in use. Null is the app's own, so nothing has to be set up before the first read.
/// Only ever holds a built-in theme or a registered one, both of which live for good.
static ACTIVE: AtomicPtr<Preset> = AtomicPtr::new(std::ptr::null_mut());

/// Make `id` the preset that widgets without access to the app read from.
pub fn set_active(id: &str) {
    ACTIVE.store(std::ptr::from_ref(get(id)).cast_mut(), Ordering::Release);
}

/// The theme in use. Read dozens of times a frame: one atomic load, no lock.
pub fn active() -> &'static Preset {
    let p = ACTIVE.load(Ordering::Acquire);
    if p.is_null() {
        return &all()[0];
    }
    // SAFETY: `ACTIVE` is only ever given a `&'static Preset` (`set_active`, `register`), and
    // nothing writes through it. Stored with `Release` and loaded with `Acquire`, so a theme
    // just registered on another thread is whole by the time its address is read here.
    unsafe { &*p }
}

// ------------------------------------------------------------------ installed themes

/// The largest theme file taken. Where themes are shared, a theme's own values are capped at
/// 200,000 bytes written without spaces, and its id, name, creators, blurb and source are
/// added to the file it hands out: this is well over twice that, so the largest theme there
/// still fits when its file was laid out by hand or by an older download, indented.
pub const MAX_THEME_BYTES: usize = 512 * 1024;

/// Themes added to the built-in ones while the app runs, each from a file in `themes_dir`.
/// A theme registered is leaked, so that it is `'static` like the built-in ones: replacing
/// or removing one leaves the old copy behind, a few kilobytes each time.
static INSTALLED: RwLock<Vec<&'static Preset>> = RwLock::new(Vec::new());

fn registry() -> std::sync::RwLockReadGuard<'static, Vec<&'static Preset>> {
    INSTALLED.read().unwrap_or_else(|e| e.into_inner())
}

/// Why a theme was not installed.
#[derive(Debug, Clone, PartialEq)]
pub enum InstallError {
    /// Over `MAX_THEME_BYTES`.
    TooLarge,
    /// A theme, but with a field or a choice this build does not know: made for a newer one.
    NewerFormat,
    /// Not a theme: not JSON, a value of the wrong kind or far out of range, or an id that
    /// cannot be a theme's. Says which.
    Invalid(String),
    /// Its id is a built-in theme's, which it cannot replace. Nothing was written.
    BuiltIn,
    /// The file could not be written.
    Io(String),
}

/// Where installed themes are kept: one `<id>.json` each.
pub fn themes_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("themes")
}

/// Whether `id` is one of the themes the app comes with: no other theme takes it.
pub fn is_builtin(id: &str) -> bool {
    let id = current_id(id);
    all().iter().any(|p| p.id == id)
}

/// Whether `id` is a theme installed on top of them.
pub fn is_installed(id: &str) -> bool {
    registry().iter().any(|p| p.id == id)
}

/// The installed themes, by name.
pub fn installed() -> Vec<&'static Preset> {
    let mut v = registry().clone();
    v.sort_by_key(|p| (p.name.to_lowercase(), p.id.clone()));
    v
}

/// Registers every theme file in `dir`, at startup, before the saved theme is looked up. A
/// file that cannot be used is left where it is and skipped; no folder means no themes.
pub fn load_installed(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let loaded = (|| {
            if std::fs::metadata(&path).map_err(|e| InstallError::Io(e.to_string()))?.len() > MAX_THEME_BYTES as u64 {
                return Err(InstallError::TooLarge);
            }
            let p = parse(&std::fs::read_to_string(&path).map_err(|e| InstallError::Io(e.to_string()))?)?;
            // `remove` deletes the file named after the id, so no other name is taken.
            if path.file_stem().and_then(|s| s.to_str()) != Some(p.id.as_str()) {
                return Err(InstallError::Invalid(format!("id {} differs from the file name", p.id)));
            }
            if is_builtin(&p.id) {
                return Err(InstallError::BuiltIn);
            }
            Ok(p)
        })();
        match loaded {
            Ok(p) => {
                register(p);
            }
            Err(e) => log::warn!("theme {} skipped: {e:?}", path.display()),
        }
    }
}

/// Installs the theme in `json`: checked, written to `<dir>/<id>.json` and registered, so
/// `get` and `set_active` find it at once. One already installed under the same id is
/// replaced, and stays the theme in use if it was.
pub fn install(dir: &Path, json: &str) -> Result<&'static Preset, InstallError> {
    let p = parse(json)?;
    if is_builtin(&p.id) {
        return Err(InstallError::BuiltIn);
    }
    let io = |e: std::io::Error| InstallError::Io(e.to_string());
    std::fs::create_dir_all(dir).map_err(io)?;
    // Written beside it and moved over it, so a crash half way leaves the old file or none.
    // Not `.json`, so `load_installed` never reads a half-written one.
    let (file, part) = (dir.join(format!("{}.json", p.id)), dir.join(format!("{}.json.part", p.id)));
    std::fs::write(&part, json).and_then(|()| std::fs::rename(&part, &file)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        io(e)
    })?;
    Ok(register(p))
}

/// Removes an installed theme and its file. If it was in use, the app's own theme is. False
/// for a built-in theme, one not installed, or a file that would not go.
pub fn remove(dir: &Path, id: &str) -> bool {
    if is_builtin(id) || !valid_id(id) {
        return false;
    }
    match std::fs::remove_file(dir.join(format!("{id}.json"))) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            log::warn!("theme {id} not removed: {e}");
            return false;
        }
    }
    let mut list = INSTALLED.write().unwrap_or_else(|e| e.into_inner());
    let Some(at) = list.iter().position(|p| p.id == id) else { return false };
    let gone = list.remove(at);
    // Still under the lock, so a theme installed again meanwhile is not the one dropped.
    let _ = ACTIVE.compare_exchange(std::ptr::from_ref(gone).cast_mut(), std::ptr::null_mut(), Ordering::Release, Ordering::Acquire);
    true
}

/// Adds a checked theme to the installed ones, in place of one with its id.
fn register(p: Preset) -> &'static Preset {
    let p: &'static Preset = Box::leak(Box::new(p));
    let mut list = INSTALLED.write().unwrap_or_else(|e| e.into_inner());
    match list.iter().position(|q| q.id == p.id) {
        Some(at) => {
            let old = std::mem::replace(&mut list[at], p);
            // The theme in use stays in use, as its new self.
            let _ = ACTIVE.compare_exchange(std::ptr::from_ref(old).cast_mut(), std::ptr::from_ref(p).cast_mut(), Ordering::Release, Ordering::Acquire);
        }
        None => list.push(p),
    }
    p
}

/// A theme file from outside the app as a theme safe to draw, or why it is not one.
fn parse(json: &str) -> Result<Preset, InstallError> {
    if json.len() > MAX_THEME_BYTES {
        return Err(InstallError::TooLarge);
    }
    let mut p: Preset = serde_json::from_str(json).map_err(|e| {
        // serde has no kind for these two, only its wording.
        let text = e.to_string();
        if e.classify() == serde_json::error::Category::Data && (text.starts_with("unknown field") || text.starts_with("unknown variant")) { InstallError::NewerFormat } else { InstallError::Invalid(text) }
    })?;
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| InstallError::Invalid(e.to_string()))?;
    within_limits(&value).map_err(|e| InstallError::Invalid(e.to_owned()))?;
    if !valid_id(&p.id) {
        return Err(InstallError::Invalid("id".into()));
    }
    let fixed = sanitize(&mut p);
    if fixed > 0 {
        log::info!("theme {}: {fixed} values out of range brought back in", p.id);
    }
    Ok(p)
}

/// An id as themes are published under: 3 to 40 of a-z, 0-9 and "-", not starting or ending
/// with the "-". Also what makes `<id>.json` a safe file name: no separators, no dots, and
/// none of the names Windows keeps for devices.
pub fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    let device = matches!(id, "con" | "prn" | "aux" | "nul") || (b.len() == 4 && (id.starts_with("com") || id.starts_with("lpt")) && b[3].is_ascii_digit());
    (3..=40).contains(&b.len()) && plain(b[0]) && plain(b[b.len() - 1]) && b.iter().all(|&c| plain(c) || c == b'-') && !device
}

/// What every value of a shared theme keeps to: numbers within a million either way, lists
/// of 64 at most, text no longer than an icon's path may be. So no number comes out of the
/// file infinite, and nothing is drawn thousands of times over.
fn within_limits(v: &serde_json::Value) -> Result<(), &'static str> {
    use serde_json::Value;
    match v {
        Value::Number(n) if !n.as_f64().is_some_and(|f| f.abs() <= 1e6) => Err("a number is far too large"),
        Value::String(s) if s.len() > 20_000 => Err("a text is far too long"),
        Value::Array(a) if a.len() > 64 => Err("a list has more than 64 entries"),
        Value::Array(a) => a.iter().try_for_each(within_limits),
        Value::Object(o) => o.values().try_for_each(within_limits),
        _ => Ok(()),
    }
}

/// Counts what `sanitize` changed.
struct Fix(usize);

impl Fix {
    /// `v` within `lo..=hi`; `or` if it is not a number at all.
    fn range(&mut self, v: &mut f32, lo: f32, hi: f32, or: f32) {
        let to = if v.is_finite() { v.clamp(lo, hi) } else { or };
        if to.to_bits() != v.to_bits() {
            *v = to;
            self.0 += 1;
        }
    }
    fn opt(&mut self, v: &mut Option<f32>, lo: f32, hi: f32) {
        if let Some(x) = v {
            self.range(x, lo, hi, lo);
        }
    }
    /// A pair used as `clamp(lo, hi)`, which panics on one the wrong way round.
    fn span(&mut self, lo: &mut f32, hi: &mut f32, least: f32, most: f32) {
        self.range(lo, least, most, least);
        let from = *lo;
        self.range(hi, from, most, most);
    }
    /// A list no longer than `max`.
    fn list<T>(&mut self, v: &mut Vec<T>, max: usize) {
        if v.len() > max {
            v.truncate(max);
            self.0 += 1;
        }
    }
    /// Text shown as it is: one line, no longer than `max` characters.
    fn text(&mut self, s: &mut String, max: usize) {
        if s.chars().count() > max || s.chars().any(char::is_control) {
            *s = s.chars().filter(|c| !c.is_control()).take(max).collect();
            self.0 += 1;
        }
    }
}

/// Brings a theme from outside the app within what the app can draw, and says how many
/// values it had to change: none in any built-in theme. `within_limits` has already kept
/// every number finite and every list short; this is for the values that, though finite,
/// would crash or freeze the app:
/// - the bounds of a `clamp`, which panics on a pair the wrong way round;
/// - what text is sized by: a font too large for the glyph texture panics, and the lyric
///   size is divided by, so one of zero turns every measure after it into NaN;
/// - what a blur is as wide as, since its cost grows with it;
/// - the height of a row, which lists divide by to find the rows in view.
///
/// Left as they are: alphas, colours, radii, offsets, margins, shadows and durations, which
/// are clamped or guarded where they are read, or at worst draw something odd.
pub fn sanitize(p: &mut Preset) -> usize {
    let d = Preset::default();
    let mut fix = Fix(0);

    // What the theme's card shows.
    fix.text(&mut p.name, 200);
    fix.text(&mut p.blurb, 600);
    fix.text(&mut p.source, 200);
    p.creators.iter_mut().for_each(|c| fix.text(c, 200));
    if p.name.trim().is_empty() {
        p.name = p.id.clone();
        fix.0 += 1;
    }
    // Text laid out every frame it's on show: as long as where themes are shared lets any
    // text but an icon's path be. A colour of any length is only ever read as a colour, and
    // one that isn't is the default.
    for text in [&mut p.lyrics.font, &mut p.app.font, &mut p.now_playing.no_lyrics_text, &mut p.app.nav_item.playlists_label, &mut p.app.top_bar.logo_text] {
        fix.text(text, 200);
    }

    // Gone through for every piece, every frame of an icon's gesture.
    for icon in p.app.icons.values_mut() {
        fix.list(&mut icon.moves, 16);
        for m in &mut icon.moves {
            fix.list(&mut m.pieces, 16);
            fix.list(&mut m.keys, 16);
        }
    }

    let l = &mut p.lyrics;
    fix.range(&mut l.rem, 4.0, 64.0, d.lyrics.rem);
    l.font_rem.iter_mut().for_each(|st| fix.range(&mut st[1], 0.5, 40.0, 3.0));
    for [lo, _, hi] in [&mut l.font_vw, &mut l.font_vw_full].into_iter().flatten() {
        fix.span(lo, hi, 0.5, 40.0);
    }
    for [_, lo, _, hi] in &mut l.font_vw_steps {
        fix.span(lo, hi, 0.5, 40.0);
    }
    for [lo, _, hi] in [&mut l.padding_vw, &mut l.line_padding_vh].into_iter().flatten() {
        fix.span(lo, hi, 0.0, 4000.0);
    }
    fix.range(&mut l.fullscreen_scale, 0.25, 8.0, d.lyrics.fullscreen_scale);
    fix.range(&mut l.line_height, 0.5, 4.0, d.lyrics.line_height);
    fix.range(&mut l.line_padding_rem, 0.0, 50.0, d.lyrics.line_padding_rem);
    fix.opt(&mut l.fullscreen_padding_rem, 0.0, 50.0);
    fix.range(&mut l.background_em, 0.1, 4.0, d.lyrics.background_em);
    fix.range(&mut l.roman_scale, 0.1, 4.0, d.lyrics.roman_scale);
    fix.range(&mut l.trans_scale, 0.1, 4.0, d.lyrics.trans_scale);
    fix.range(&mut l.rest_scale, 0.1, 4.0, d.lyrics.rest_scale);
    fix.range(&mut l.active_scale, 0.1, 4.0, d.lyrics.active_scale);
    fix.opt(&mut l.hover_scale, 0.1, 4.0);
    fix.opt(&mut l.scroll_scale, 0.1, 4.0);
    fix.opt(&mut l.instrumental_rem, 0.5, 40.0);
    fix.opt(&mut l.resume_text_px, 1.0, 200.0);
    fix.range(&mut l.stroke_em, 0.0, 0.5, d.lyrics.stroke_em);
    fix.range(&mut l.glow_rem, 0.0, 20.0, d.lyrics.glow_rem);
    fix.range(&mut l.letter_wave.glow_rem, 0.0, 20.0, d.lyrics.letter_wave.glow_rem);
    fix.opt(&mut l.active_blur_from, 0.0, 64.0);
    for st in [&mut l.past, &mut l.upcoming, &mut l.past_line_synced, &mut l.upcoming_line_synced].into_iter().flatten() {
        fix.range(&mut st[1], 0.0, 64.0, 0.0);
    }

    let n = &mut p.now_playing;
    fix.range(&mut n.title_px, 1.0, 400.0, d.now_playing.title_px);
    fix.range(&mut n.artist_px, 1.0, 400.0, d.now_playing.artist_px);
    n.fullscreen_text_px.iter_mut().flatten().for_each(|px| fix.range(px, 1.0, 400.0, 16.0));
    fix.range(&mut n.no_lyrics.rem, 0.1, 40.0, d.now_playing.no_lyrics.rem);
    fix.range(&mut n.cover_play_px, 1.0, 1000.0, d.now_playing.cover_play_px);

    let c = &mut p.chrome;
    fix.range(&mut c.bar_title_px, 1.0, 400.0, d.chrome.bar_title_px);
    fix.range(&mut c.bar_byline_px, 1.0, 400.0, d.chrome.bar_byline_px);
    fix.range(&mut c.icon_scale, 0.1, 8.0, d.chrome.icon_scale);
    fix.range(&mut c.transport_scale, 0.1, 8.0, d.chrome.transport_scale);
    fix.range(&mut c.play_scale, 0.1, 8.0, d.chrome.play_scale);

    let a = &mut p.app;
    fix.range(&mut a.heading_px, 1.0, 400.0, d.app.heading_px);
    fix.range(&mut a.header_title_px, 1.0, 400.0, d.app.header_title_px);
    fix.range(&mut a.card_look.title_px, 1.0, 400.0, d.app.card_look.title_px);
    fix.range(&mut a.card_look.play_glyph_px, 1.0, 400.0, d.app.card_look.play_glyph_px);
    fix.range(&mut a.card_look.play_px, 1.0, 1000.0, d.app.card_look.play_px);
    fix.range(&mut a.row_look.height, 8.0, 1000.0, d.app.row_look.height);

    fix.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A theme's lights stay put unless it says they float, and then keep near their place,
    /// each on its own way.
    #[test]
    fn overlays_float_only_when_a_theme_says_so() {
        let overlay = |json: &str| serde_json::from_str::<Overlay>(json).unwrap();
        for still in ["{}", r#"{"drift": [0.1, 0.1]}"#, r#"{"drift_secs": 8}"#, r#"{"drift": [0.1, 0.1], "drift_secs": -8}"#] {
            let o = overlay(still);
            assert!(!o.drifts() && (0..50).all(|t| o.drift_at(3, t as f64) == [0.0, 0.0]), "{still}");
        }
        let o = overlay(r#"{"drift": [0.02, 0.05], "drift_secs": 8}"#);
        let at = |i, t: f64| o.drift_at(i, t);
        let (mut most, mut last) = ([0.0f32; 2], at(0, 0.0));
        for step in 0..1600 {
            let [x, y] = at(0, step as f64 / 100.0);
            assert!(x.abs() <= 0.02 && y.abs() <= 0.05);
            // No jumps, where the turn starts over either.
            assert!((x - last[0]).abs() < 0.001 && (y - last[1]).abs() < 0.001, "jumps at {step}");
            most = [most[0].max(x.abs()), most[1].max(y.abs())];
            last = [x, y];
        }
        assert!(most[0] > 0.019 && most[1] > 0.049, "{most:?}");
        assert!((at(0, 1.0)[1] - at(1, 1.0)[1]).abs() > 0.01, "two move as one");
    }

    /// Every theme file parses (unknown fields are refused), is named after its id and
    /// says what it comes from.
    #[test]
    fn themes_are_complete() {
        let mut ids = std::collections::HashSet::new();
        for (file, json) in FILES {
            let p: Preset = serde_json::from_str(json).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert_eq!(p.id, *file, "{file}: id differs from the file name");
            assert!(ids.insert(p.id.clone()), "duplicate id {}", p.id);
            assert!(!p.name.is_empty() && !p.creators.is_empty() && !p.blurb.is_empty() && !p.source.is_empty(), "{file} lacks name/creators/blurb/source");
            assert!(matches!(p.accent.as_str(), "cover" | "system") || hex(&p.accent).is_some(), "{file} accent {}", p.accent);
            for c in [&p.background.solid, &p.app.text_dim] {
                assert!(hex(c).is_some(), "{file}: bad colour {c}");
            }
            let l = &p.lyrics;
            assert!(l.font_rem.windows(2).all(|w| w[0][0] < w[1][0]), "{file}: font_rem out of order");
            assert!(!l.font_rem.is_empty() || l.font_vw.is_some(), "{file}: no lyric size");
            assert!(p.cover.spin_secs > 0.0 && l.rem > 0.0, "{file}: zero rem or spin");
        }
        assert_eq!(all().len(), FILES.len());
        assert_eq!(get("nope").id, DEFAULT_ID);
        assert_eq!(all()[0].id, DEFAULT_ID);
        assert_eq!(all()[1].id, "classic");
    }

    /// The playlists' heading has its + unless a theme turns it off.
    #[test]
    fn playlists_plus_is_on_unless_a_theme_says_false() {
        assert!(NavItem::default().playlists_plus);
        let set = |json: &str| serde_json::from_str::<NavItem>(json).unwrap().playlists_plus;
        assert!(set("{}"));
        assert!(set(r#"{"playlists_plus": true}"#));
        assert!(!set(r#"{"playlists_plus": false}"#));
        assert!(all().iter().all(|p| p.app.nav_item.playlists_plus), "a built-in theme hides the +");
    }

    /// The sidebar ends above a floating bar unless a theme says otherwise, and the bar then
    /// keeps to the middle of the window.
    #[test]
    fn a_full_height_sidebar_is_off_unless_a_theme_says_so() {
        assert!(!AppStyle::default().sidebar_full_height && Chrome::default().bar_align == BarAlign::Window);
        let app = |json: &str| serde_json::from_str::<AppStyle>(json).unwrap().sidebar_full_height;
        assert!(!app("{}"));
        assert!(app(r#"{"sidebar_full_height": true}"#));
        let chrome = |json: &str| serde_json::from_str::<Chrome>(json).unwrap().bar_align;
        assert!(chrome("{}") == BarAlign::Window);
        assert!(chrome(r#"{"bar_align": "window"}"#) == BarAlign::Window);
        assert!(chrome(r#"{"bar_align": "content"}"#) == BarAlign::Content);
        // One this version doesn't know is refused, as with the bar's other named values.
        for json in [r#"{"bar_align": "left"}"#, r#"{"player_bar": "left"}"#] {
            assert!(matches!(parse(&format!(r#"{{"id": "test-bar-align", "chrome": {json}}}"#)), Err(InstallError::NewerFormat)), "{json}");
        }
        assert!(all().iter().all(|p| !p.app.sidebar_full_height && p.chrome.bar_align == BarAlign::Window), "a built-in theme changed");
    }

    /// Only the app's own two come with it. The ones that did are for anyone to install, by
    /// the ids they had.
    #[test]
    fn the_app_comes_with_two_themes() {
        let ids: Vec<&str> = all().iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["aeri", "classic"]);
        assert_eq!(RETIRED.len(), 28);
        for id in RETIRED {
            assert!(valid_id(id) && !is_builtin(id) && is_retired(id), "{id}");
        }
        assert!(["aeri", "classic", "ytm-rs", "midnight-drive", ""].iter().all(|id| !is_retired(id)));
    }

    /// The pill's lyrics are read from their file, and are no theme's.
    #[test]
    fn the_pill_has_its_own_lyrics() {
        let style: Result<LyricStyle, _> = serde_json::from_str(include_str!("../assets/themes/pill-lyrics.json"));
        assert!(style.is_ok(), "{:?}", style.err());
        let l = pill_lyrics();
        assert!(matches!(l.agent_align, AgentAlign::Same));
        assert_eq!((l.font.as_str(), l.dim_alpha, l.rest_scale, l.long_glow_alpha, l.early_scroll), ("SF Pro Display", 0.2, 0.95, 1.0, 0.67));
        assert_eq!(l.upcoming.len(), 6);
        assert!(find("lucid").is_none() && !is_builtin("lucid"));
    }

    /// No theme gets a feature by name: nothing outside this file's tests looks at an id.
    #[test]
    fn nothing_branches_on_a_theme() {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut stack = vec![std::path::PathBuf::from(src)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let path = e.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|x| x == "rs") && !path.ends_with("preset.rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for id in FILES.iter().map(|(id, _)| id).chain(RETIRED) {
                        assert!(!text.contains(&format!("id == \"{id}\"")), "{} branches on the theme {id}", path.display());
                    }
                    assert!(!text.contains("has_light"), "{} has a per-theme switch", path.display());
                    assert!(!text.contains("default_theme") || path.parent().is_some_and(|d| d.ends_with("ui")) && path.ends_with("mod.rs"), "{} has a per-theme switch", path.display());
                }
            }
        }
    }

    /// A weight's settings key reads back as the same weight, and as the theme files spell it.
    #[test]
    fn weight_keys_round_trip() {
        for w in Weight::ALL {
            assert!(Weight::from_key(w.key()) == Some(w));
            assert!(serde_json::from_str::<Weight>(&format!("\"{}\"", w.key())).ok() == Some(w));
        }
        assert!(Weight::from_key("").is_none());
    }

    #[test]
    fn a_light_colour_is_derived_when_a_theme_has_none() {
        let l = derived_light(Color32::from_rgb(0, 0, 0));
        assert!(l.r() >= 243 && l.g() >= 243 && l.b() >= 243);
        assert_eq!(hex("#ff0000"), Some(Color32::from_rgb(255, 0, 0)));
    }

    /// "black" is a colour everywhere "white" is, and both where only "#rrggbb" was.
    #[test]
    fn white_and_black_are_colours_by_name() {
        assert_eq!(paint("black", Color32::RED), Color32::BLACK);
        assert_eq!(paint("white", Color32::RED), Color32::WHITE);
        assert_eq!(paint("cover", Color32::RED), Color32::RED);
        assert_eq!(colour("black"), Some(Color32::BLACK));
        assert_eq!(colour("white"), Some(Color32::WHITE));
        assert_eq!(colour("#0000ff"), Some(Color32::from_rgb(0, 0, 255)));
        // Left out, or the accent where there is none to give: the field's own default.
        assert_eq!((colour(""), colour("accent")), (None, None));
        assert_eq!(colour_or("accent", Color32::RED), Some(Color32::RED));
        assert_eq!(colour_or("black", Color32::RED), Some(Color32::BLACK));
        assert_eq!(colour_or("", Color32::RED), None);
    }

    /// The tests that change the theme in use, one at a time.
    static IN_USE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A folder of its own for one test's theme files.
    fn theme_dir(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ytm-themes-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// The app's own theme under another id: other tests running meanwhile read the theme
    /// in use, and with this one in use they see the look they expect.
    fn theme_json(id: &str, name: &str) -> String {
        let own = FILES.iter().find(|(file, _)| *file == DEFAULT_ID).unwrap().1;
        let mut v: serde_json::Value = serde_json::from_str(own).unwrap();
        v["id"] = id.into();
        v["name"] = name.into();
        v.to_string()
    }

    /// An installed theme is found by its id, can be the one in use, stays so when it is
    /// installed again, and gives way to the app's own when it is removed.
    #[test]
    fn an_installed_theme_is_used_replaced_and_removed() {
        let _one = IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = theme_dir("install");
        let id = "test-install-one";
        assert_eq!(get(id).id, DEFAULT_ID);
        assert!(!is_installed(id) && !is_builtin(id) && is_builtin("classic"));

        let first = install(&dir, &theme_json(id, "Zebra")).unwrap();
        assert!(dir.join(format!("{id}.json")).is_file() && !dir.join(format!("{id}.json.part")).exists());
        assert!(is_installed(id) && !is_builtin(id));
        assert!(std::ptr::eq(get(id), first) && first.name == "Zebra");
        assert!(installed().iter().any(|p| p.id == id));
        // Not one of the built-in themes.
        assert!(all().iter().all(|p| p.id != id));

        set_active(id);
        assert_eq!(active().id, id);
        let second = install(&dir, &theme_json(id, "Aardvark")).unwrap();
        assert!(std::ptr::eq(active(), second) && active().name == "Aardvark");
        assert_eq!(installed().iter().filter(|p| p.id == id).count(), 1);

        assert!(remove(&dir, id));
        assert_eq!(active().id, DEFAULT_ID);
        assert!(!is_installed(id) && !dir.join(format!("{id}.json")).exists());
        assert_eq!(get(id).id, DEFAULT_ID);
        assert!(!remove(&dir, id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Removing a theme that isn't the one in use leaves the one in use alone.
    #[test]
    fn removing_another_theme_keeps_the_one_in_use() {
        let _one = IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = theme_dir("remove-other");
        install(&dir, &theme_json("test-kept", "Kept")).unwrap();
        install(&dir, &theme_json("test-dropped", "Dropped")).unwrap();
        set_active("test-kept");
        assert!(remove(&dir, "test-dropped"));
        assert_eq!(active().id, "test-kept");
        // By name, whatever order they were installed in.
        install(&dir, &theme_json("test-first", "A first")).unwrap();
        let names: Vec<&str> = installed().iter().filter(|p| ["test-kept", "test-first"].contains(&p.id.as_str())).map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["A first", "Kept"]);
        assert!(remove(&dir, "test-kept") && remove(&dir, "test-first"));
        assert_eq!(active().id, DEFAULT_ID);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A built-in theme is never replaced or removed, and nothing is written for one.
    #[test]
    fn built_in_themes_win() {
        let dir = theme_dir("builtin");
        assert_eq!(install(&dir, &theme_json("classic", "Mine")).err(), Some(InstallError::BuiltIn));
        assert_eq!(install(&dir, &theme_json(DEFAULT_ID, "Mine")).err(), Some(InstallError::BuiltIn));
        assert!(!dir.exists());
        assert!(!remove(&dir, "classic"));
        assert!(get("classic").name != "Mine" && !is_installed("classic"));
    }

    /// The app's own theme goes by the id it had before the app was renamed too, and no theme
    /// from a file takes that id.
    #[test]
    fn the_apps_own_theme_answers_to_its_old_id() {
        let dir = theme_dir("old-id");
        assert_eq!((DEFAULT_ID, current_id("ytm-rs"), current_id("aeri"), current_id("classic")), ("aeri", "aeri", "aeri", "classic"));
        assert!(std::ptr::eq(get("ytm-rs"), &all()[0]) && get("ytm-rs").name == "Aeri");
        assert!(is_builtin("ytm-rs") && all().iter().all(|p| p.id != "ytm-rs"));
        assert_eq!(install(&dir, &theme_json("ytm-rs", "Mine")).err(), Some(InstallError::BuiltIn));
        assert!(!dir.exists() && !remove(&dir, "ytm-rs"));
        // Nor one already in the folder.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ytm-rs.json"), theme_json("ytm-rs", "Mine")).unwrap();
        load_installed(&dir);
        assert!(!is_installed("ytm-rs") && get("ytm-rs").name == "Aeri");
        // One that only says it's from the app, by its old name, is like any other.
        let mut v: serde_json::Value = serde_json::from_str(&theme_json("test-old-source", "Theirs")).unwrap();
        (v["source"], v["creators"]) = ("ytm-rs".into(), serde_json::json!(["ytm-rs"]));
        std::fs::write(dir.join("test-old-source.json"), v.to_string()).unwrap();
        load_installed(&dir);
        assert_eq!(get("test-old-source").source, "ytm-rs");
        assert!(remove(&dir, "test-old-source"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An id is a published theme's, and so a safe file name: nothing with a path in it, a
    /// dot, a capital, or a name Windows keeps for a device.
    #[test]
    fn ids_that_are_not_file_names_are_refused() {
        let dir = theme_dir("ids");
        let long = "a".repeat(41);
        for id in ["", "ab", "../x", "..", "a/b", "a\\b", "a.b", "CON", "con", "nul", "com1", "lpt9", "Abc", "-abc", "abc-", "a b c", "abc\u{e9}", long.as_str()] {
            assert!(matches!(install(&dir, &theme_json(id, "x")), Err(InstallError::Invalid(_))), "{id:?} was taken");
            assert!(!valid_id(id), "{id:?}");
        }
        assert!(!dir.exists(), "something was written");
        for id in ["abc", "a-b", "my-theme-2", "com10", "console", "a".repeat(40).as_str()] {
            assert!(valid_id(id), "{id:?}");
        }
        // A file is only ever deleted under a name a theme can have.
        assert!(!remove(&dir, "../x") && !remove(&dir, ""));
    }

    /// A field or a choice this build doesn't know is a newer build's theme; anything else
    /// wrong is not a theme.
    #[test]
    fn a_newer_themes_file_is_told_from_a_broken_one() {
        let dir = theme_dir("newer");
        let err = |json: &str| install(&dir, json).err();
        assert_eq!(err(r#"{"id": "test-newer", "from_the_future": 1}"#), Some(InstallError::NewerFormat));
        assert_eq!(err(r#"{"id": "test-newer", "lyrics": {"from_the_future": 1}}"#), Some(InstallError::NewerFormat));
        assert_eq!(err(r#"{"id": "test-newer", "lyrics": {"fill": "from_the_future"}}"#), Some(InstallError::NewerFormat));
        assert!(matches!(err(r#"{"id": "test-newer", "lyrics": {"rem": "ten"}}"#), Some(InstallError::Invalid(_))));
        assert!(matches!(err(r#"{"id": "test-newer""#), Some(InstallError::Invalid(_))));
        assert!(matches!(err("[]"), Some(InstallError::Invalid(_))));
        assert!(matches!(err(""), Some(InstallError::Invalid(_))));
        assert!(!dir.exists() && !is_installed("test-newer"));
    }

    /// A file over the size themes are shared at, or with a value past what they hold, is
    /// refused whole.
    #[test]
    fn oversized_themes_are_refused() {
        let dir = theme_dir("large");
        let big = format!(r#"{{"id": "test-large", "blurb": "{}"}}"#, "a".repeat(MAX_THEME_BYTES));
        assert_eq!(install(&dir, &big).err(), Some(InstallError::TooLarge));
        // 1e39 is a number in JSON and infinite as an f32.
        for json in [r#"{"id": "test-large", "lyrics": {"rem": 1e39}}"#, r#"{"id": "test-large", "lyrics": {"rem": 1000001}}"#, r#"{"id": "test-large", "lyrics": {"dim_alpha": -1e7}}"#] {
            assert!(matches!(install(&dir, json), Err(InstallError::Invalid(_))), "{json}");
        }
        let many = format!(r#"{{"id": "test-large", "lyrics": {{"agent_colors": [{}]}}}}"#, vec!["\"white\""; 65].join(","));
        assert!(matches!(install(&dir, &many), Err(InstallError::Invalid(_))));
        let path = format!(r#"{{"id": "test-large", "app": {{"icons": {{"play": {{"d": "{}"}}}}}}}}"#, "M".repeat(20_001));
        assert!(matches!(install(&dir, &path), Err(InstallError::Invalid(_))));
        assert!(!dir.exists() && !is_installed("test-large"));
    }

    /// The numbers a shared theme may hold (anything up to a million either way) come out
    /// as ones the app can draw with.
    #[test]
    fn hostile_numbers_come_out_safe() {
        let parsed = |lyrics: &str, rest: &str| parse(&format!(r#"{{"id": "test-hostile", "lyrics": {lyrics}{rest}}}"#)).unwrap();
        for v in ["0", "-1000000", "1000000"] {
            let p = parsed(
                &format!(
                    r#"{{"rem": {v}, "font_rem": [[0, {v}]], "fullscreen_scale": {v}, "line_height": {v}, "background_em": {v}, "roman_scale": {v}, "trans_scale": {v},
                    "rest_scale": {v}, "active_scale": {v}, "hover_scale": {v}, "glow_rem": {v}, "stroke_em": {v}, "instrumental_rem": {v}, "line_padding_rem": {v},
                    "past": [[0.5, {v}]], "upcoming": [[0.5, {v}]], "letter_wave": {{"glow_rem": {v}}}}}"#
                ),
                &format!(r#", "now_playing": {{"title_px": {v}, "artist_px": {v}, "fullscreen_text_px": [{v}, {v}], "no_lyrics": {{"rem": {v}}}}}, "chrome": {{"bar_title_px": {v}, "icon_scale": {v}}}, "app": {{"heading_px": {v}, "row_look": {{"height": {v}}}, "card_look": {{"title_px": {v}}}}}"#),
            );
            let l = &p.lyrics;
            assert!((4.0..=64.0).contains(&l.rem) && (0.5..=40.0).contains(&l.font_rem[0][1]), "{v}");
            for (what, scale) in [("fullscreen", l.fullscreen_scale), ("line height", l.line_height), ("background", l.background_em), ("roman", l.roman_scale), ("trans", l.trans_scale), ("rest", l.rest_scale), ("active", l.active_scale), ("hover", l.hover_scale.unwrap())] {
                assert!((0.1..=8.0).contains(&scale), "{what} {scale} from {v}");
            }
            for (what, blur) in [("glow", l.glow_rem), ("wave glow", l.letter_wave.glow_rem), ("past", l.past[0][1]), ("upcoming", l.upcoming[0][1])] {
                assert!((0.0..=64.0).contains(&blur), "{what} {blur} from {v}");
            }
            assert!((0.0..=0.5).contains(&l.stroke_em) && (0.5..=40.0).contains(&l.instrumental_rem.unwrap()) && (0.0..=50.0).contains(&l.line_padding_rem));
            let px = [p.now_playing.title_px, p.now_playing.artist_px, p.now_playing.fullscreen_text_px.unwrap()[0], p.now_playing.fullscreen_text_px.unwrap()[1], p.chrome.bar_title_px, p.app.heading_px, p.app.card_look.title_px];
            assert!(px.iter().all(|px| (1.0..=400.0).contains(px)), "{px:?} from {v}");
            assert!((0.1..=40.0).contains(&p.now_playing.no_lyrics.rem) && (0.1..=8.0).contains(&p.chrome.icon_scale) && (8.0..=1000.0).contains(&p.app.row_look.height));
        }

        // Sizes given as least, share of the window, most: `clamp` panics on least above most.
        let p = parsed(r#"{"font_vw": [9, 3, 2], "font_vw_full": [-5, 3, 1000000], "font_vw_steps": [[900, 30, 3, 0]], "padding_vw": [58, 3, 34], "line_padding_vh": [21, 1.5, -14]}"#, "");
        let l = &p.lyrics;
        for [lo, _, hi] in [l.font_vw.unwrap(), l.font_vw_full.unwrap(), l.padding_vw.unwrap(), l.line_padding_vh.unwrap(), [l.font_vw_steps[0][1], 0.0, l.font_vw_steps[0][3]]] {
            assert!(lo <= hi && lo >= 0.0 && hi <= 4000.0, "{lo} {hi}");
            let _ = 5.0f32.clamp(lo, hi);
        }
        assert!(l.font_vw.unwrap()[2] <= 40.0 && l.font_vw_full.unwrap()[0] >= 0.5 && l.font_vw_full.unwrap()[2] <= 40.0);

        // What the card shows: a name at least, on one line, of a length that fits.
        let p = parse(&format!(r#"{{"id": "test-hostile", "name": " ", "blurb": "{}", "creators": ["a\tb", "{}"]}}"#, "b".repeat(700), "c".repeat(300))).unwrap();
        assert_eq!((p.name.as_str(), p.blurb.len(), p.creators[0].as_str(), p.creators[1].len()), ("test-hostile", 600, "ab", 200));
        // Text drawn every frame is no longer than text is where themes are shared, cut
        // between characters; a colour of any length is just not a colour.
        let (long, wide) = ("x".repeat(20_000), "é".repeat(300));
        let p = parse(&format!(
            r#"{{"id": "test-hostile", "accent": "{long}", "lyrics": {{"font": "{long}", "sung_color": "{long}"}}, "now_playing": {{"no_lyrics_text": "{wide}"}},
            "app": {{"font": "{long}", "text_color": "{long}", "nav_item": {{"playlists_label": "{long}"}}, "top_bar": {{"logo_text": "{long}"}}}}}}"#
        ))
        .unwrap();
        for text in [&p.lyrics.font, &p.app.font, &p.now_playing.no_lyrics_text, &p.app.nav_item.playlists_label, &p.app.top_bar.logo_text] {
            assert_eq!(text.chars().count(), 200);
        }
        assert_eq!(p.now_playing.no_lyrics_text.len(), 400);
        assert_eq!((p.lyrics.sung_color.len(), hex(&p.lyrics.sung_color), paint(&p.lyrics.sung_color, Color32::RED), colour(&p.app.text_color)), (20_000, None, Color32::WHITE, None));
        // Not a number at all, which no file can say but a sum could: the default.
        let mut p = Preset::default();
        p.lyrics.rem = f32::NAN;
        p.lyrics.roman_scale = f32::INFINITY;
        p.lyrics.hover_scale = Some(f32::NAN);
        assert_eq!(sanitize(&mut p), 4, "three numbers and the missing name");
        assert_eq!((p.lyrics.rem, p.lyrics.roman_scale, p.lyrics.hover_scale), (LyricStyle::default().rem, 1.0, Some(0.1)));
    }

    /// An icon's gesture is gone through every frame: its lists are short ones.
    #[test]
    fn a_gesture_has_only_so_many_moves_and_keys() {
        let list = |v: &str| vec![v; 40].join(",");
        let one = format!(r#"{{"how": "turn", "secs": 1, "pieces": [{0}], "keys": [{0}]}}"#, list("1"));
        let mut p: Preset = serde_json::from_str(&format!(r#"{{"id": "test-moves", "name": "Moves", "app": {{"icons": {{"play": {{"view": [24, 24], "d": "M1 1H2", "moves": [{}]}}}}}}}}"#, list(&one))).unwrap();
        assert!(sanitize(&mut p) > 0);
        let moves = &p.app.icons["play"].moves;
        assert_eq!((moves.len(), moves[0].pieces.len(), moves[0].keys.len()), (16, 16, 16));
    }

    /// Nothing a built-in theme says is out of the range an installed one is kept to: an
    /// installed copy of one looks the same.
    #[test]
    fn built_in_themes_are_left_as_they_are() {
        for p in all() {
            let mut copy = p.clone();
            assert_eq!(sanitize(&mut copy), 0, "{} would be changed", p.id);
        }
        // And each is within what a file may hold.
        for (file, json) in FILES {
            assert!(json.len() <= MAX_THEME_BYTES, "{file} is too large to share");
            within_limits(&serde_json::from_str(json).unwrap()).unwrap_or_else(|e| panic!("{file}: {e}"));
        }
        let mut plain = Preset { id: "plain".into(), name: "Plain".into(), ..Preset::default() };
        assert_eq!(sanitize(&mut plain), 0, "a theme of defaults would be changed");
    }

    /// At startup every good file in the folder is a theme; a broken one, one named after
    /// another id and a copy of a built-in one are passed over.
    #[test]
    fn installed_themes_are_loaded_and_broken_files_skipped() {
        let dir = theme_dir("load");
        // No folder: no themes, no error.
        load_installed(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("test-load-good.json"), theme_json("test-load-good", "Good")).unwrap();
        std::fs::write(dir.join("test-load-broken.json"), "{ not json").unwrap();
        std::fs::write(dir.join("test-load-newer.json"), r#"{"id": "test-load-newer", "from_the_future": 1}"#).unwrap();
        std::fs::write(dir.join("test-load-renamed.json"), theme_json("test-load-other", "Renamed")).unwrap();
        std::fs::write(dir.join("classic.json"), theme_json("classic", "Mine")).unwrap();
        std::fs::write(dir.join("test-load-part.json.part"), theme_json("test-load-part", "Half")).unwrap();
        std::fs::write(dir.join("test-load-big.json"), format!(r#"{{"id": "test-load-big", "blurb": "{}"}}"#, "a".repeat(MAX_THEME_BYTES))).unwrap();
        load_installed(&dir);
        assert!(is_installed("test-load-good") && get("test-load-good").name == "Good");
        for id in ["test-load-broken", "test-load-newer", "test-load-renamed", "test-load-other", "test-load-part", "test-load-big"] {
            assert!(!is_installed(id), "{id} was loaded");
        }
        assert!(!is_installed("classic") && get("classic").name != "Mine");
        // The files passed over are still there to be looked at.
        assert!(dir.join("test-load-broken.json").is_file());
        assert!(remove(&dir, "test-load-good"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
