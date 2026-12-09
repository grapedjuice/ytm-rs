//! Spectrum settings and drawing shared by Now playing and the Mini player.

use std::collections::BTreeMap;
use std::time::Duration;

use egui::{Color32, Id, Painter, Rect, Stroke, Ui, pos2};
use serde::{Deserialize, Serialize};

use super::pages::{divider, setting_row, setting_row_wide, toggle};
use super::widgets::pill;
use super::App;
use crate::audio::spectrum::BARS;
use crate::theme;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
enum Channels {
    #[default]
    Mono,
    Stereo,
    Maximum,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Profile {
    width: f32,
    gap: f32,
    segment_gap: f32,
    segmented: bool,
    gain: f32,
    fall: f32,
    peaks: bool,
    peak_fall: f32,
    channels: Channels,
    reverse: bool,
    mirror: bool,
    grid: bool,
    flash: f32,
    color: Option<[u8; 3]>,
    gradient: Option<[u8; 3]>,
    peak_color: Option<[u8; 3]>,
    flash_color: Option<[u8; 3]>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            width: 1.0, gap: 4.0, segment_gap: 2.0, segmented: false, gain: 1.0, fall: 7.5,
            peaks: false, peak_fall: 1.2, channels: Channels::Mono, reverse: false, mirror: false,
            grid: false, flash: 0.0, color: None, gradient: None, peak_color: None, flash_color: None,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub mini_on: bool,
    separate: bool,
    now: Profile,
    mini: Profile,
    named: BTreeMap<String, Profile>,
    #[serde(skip)]
    edit_mini: bool,
    #[serde(skip)]
    name: String,
}

impl Settings {
    pub fn load(json: Option<String>) -> Self {
        json.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    fn profile(&self, mini: bool) -> &Profile {
        if mini && self.separate { &self.mini } else { &self.now }
    }

    pub(super) fn separate_channels(&self, mini: bool) -> bool {
        self.profile(mini).channels != Channels::Mono
    }
}

fn choices() -> [(&'static str, Profile); 3] {
    [
        (tr!("visualizer-classic"), Profile::default()),
        (tr!("visualizer-segmented"), Profile { segmented: true, peaks: true, grid: true, ..Profile::default() }),
        (tr!("visualizer-compact"), Profile { gap: 1.0, width: 0.85, ..Profile::default() }),
    ]
}

pub(super) fn settings(app: &mut App, ui: &mut Ui) {
    let accent = app.accent_color();
    let settings = &mut app.spectrum;
    divider(ui);
    setting_row(ui, tr!("visualizer-mini"), None, |ui| {
        toggle(ui, &mut settings.mini_on, tr!("visualizer-mini"));
    });
    if app.visualizer || settings.mini_on {
        if super::pages::filtering() {
            customize(settings, ui, accent);
        } else {
            egui::CollapsingHeader::new(tr!("visualizer-customize")).id_salt("visualizer-customize")
                .show(ui, |ui| customize(settings, ui, accent));
        }
    }
}

fn customize(settings: &mut Settings, ui: &mut Ui, accent: Color32) {
    if settings.mini_on {
        divider(ui);
        setting_row(ui, tr!("visualizer-separate"), None, |ui| {
            toggle(ui, &mut settings.separate, tr!("visualizer-separate"));
        });
    }
    ui.add_space(10.0);
    if settings.separate && settings.mini_on {
        ui.horizontal(|ui| {
            if super::widgets::chip(ui, tr!("ui-now-playing"), !settings.edit_mini).clicked() {
                settings.edit_mini = false;
            }
            if super::widgets::chip(ui, tr!("settings-mini-player"), settings.edit_mini).clicked() {
                settings.edit_mini = true;
            }
        });
    }
    let p = if settings.separate && settings.mini_on && settings.edit_mini { &mut settings.mini } else { &mut settings.now };
    setting_row_wide(ui, tr!("visualizer-presets"), None, 260.0, |ui| {
        egui::ComboBox::from_id_salt("spectrum-presets").selected_text(tr!("visualizer-load-preset")).show_ui(ui, |ui| {
            for (name, profile) in choices() {
                if ui.button(name).clicked() {
                    *p = profile;
                    settings.name.clear();
                    ui.close();
                }
            }
            for (name, profile) in &settings.named {
                if ui.button(name).clicked() {
                    *p = profile.clone();
                    settings.name.clone_from(name);
                    ui.close();
                }
            }
        });
    });
    setting_row_wide(ui, tr!("visualizer-preset-name"), None, 260.0, |ui| {
        ui.add(egui::TextEdit::singleline(&mut settings.name).char_limit(48).desired_width(105.0));
        let name = settings.name.trim();
        ui.add_enabled_ui(!name.is_empty(), |ui| {
            if pill(ui, tr!("settings-save"), None, true).clicked() {
                settings.named.insert(name.to_owned(), p.clone());
            }
        });
        ui.add_enabled_ui(settings.named.contains_key(name), |ui| {
            if pill(ui, tr!("ui-delete"), None, false).clicked() {
                settings.named.remove(name);
            }
        });
    });
    for (label, value) in [
        (tr!("visualizer-segments"), &mut p.segmented),
        (tr!("visualizer-peaks"), &mut p.peaks),
        (tr!("visualizer-grid"), &mut p.grid),
        (tr!("visualizer-mirror"), &mut p.mirror),
    ] {
        setting_row(ui, label, None, |ui| { toggle(ui, value, label); });
    }
    setting_row(ui, tr!("visualizer-channels"), None, |ui| {
        let label = |mode| match mode {
            Channels::Mono => tr!("visualizer-mono"),
            Channels::Stereo => tr!("visualizer-stereo"),
            Channels::Maximum => tr!("visualizer-maximum"),
        };
        egui::ComboBox::from_id_salt("spectrum-channels").selected_text(label(p.channels)).show_ui(ui, |ui| {
            for mode in [Channels::Mono, Channels::Stereo, Channels::Maximum] {
                ui.selectable_value(&mut p.channels, mode, label(mode));
            }
        });
    });
    if p.channels == Channels::Stereo {
        setting_row(ui, tr!("visualizer-reverse"), None, |ui| { toggle(ui, &mut p.reverse, tr!("visualizer-reverse")); });
    }
    for (label, value, range) in [
        (tr!("visualizer-width"), &mut p.width, 0.2..=1.0),
        (tr!("visualizer-gap"), &mut p.gap, 0.0..=12.0),
        (tr!("visualizer-sensitivity"), &mut p.gain, 0.2..=2.5),
        (tr!("visualizer-falloff"), &mut p.fall, 0.5..=18.0),
        (tr!("visualizer-flash"), &mut p.flash, 0.0..=0.35),
    ] {
        slider(ui, label, value, range);
    }
    if p.segmented {
        slider(ui, tr!("visualizer-segment-gap"), &mut p.segment_gap, 0.0..=5.0);
    }
    if p.peaks {
        slider(ui, tr!("visualizer-peak-falloff"), &mut p.peak_fall, 0.2..=4.0);
    }
    for (label, value) in [
        (tr!("visualizer-bar-color"), &mut p.color),
        (tr!("visualizer-gradient-color"), &mut p.gradient),
        (tr!("visualizer-peak-color"), &mut p.peak_color),
        (tr!("visualizer-flash-color"), &mut p.flash_color),
    ] {
        setting_row(ui, label, None, |ui| {
            let mut shown = color(*value, accent);
            super::colorpick::button(ui, &mut shown, label);
            if shown != color(*value, accent) {
                *value = Some([shown.r(), shown.g(), shown.b()]);
            }
            if value.is_some() && pill(ui, tr!("extra-reset"), None, false).clicked() {
                *value = None;
            }
        });
    }
}

fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    setting_row_wide(ui, label, None, 165.0, |ui| {
        ui.add(egui::Slider::new(value, range).max_decimals(2));
    });
}

fn color(rgb: Option<[u8; 3]>, default: Color32) -> Color32 {
    rgb.map_or(default, |[r, g, b]| Color32::from_rgb(r, g, b))
}

#[derive(Clone, Copy, Default)]
struct Band {
    level: f32,
    peak: f32,
    hold: f64,
}

impl Band {
    fn step(&mut self, input: f32, p: &Profile, elapsed: f32, now: f64) {
        let target = (input * p.gain).clamp(0.0, 1.0);
        let rate = if target > self.level { 40.0 } else { p.fall };
        self.level += (target - self.level) * (1.0 - (-rate * elapsed).exp());
        if self.level >= self.peak {
            self.peak = self.level;
            self.hold = now + 0.28;
        } else if now > self.hold {
            self.peak = (self.peak - p.peak_fall * elapsed).max(self.level);
        }
    }
}

#[derive(Clone, Default)]
struct Display {
    previous: Option<f64>,
    bands: [[Band; BARS]; 2],
}

pub(super) fn paint(app: &App, painter: &Painter, rect: Rect, mini: bool) {
    if !app.playing() || app.buffering || rect.width() <= 4.0 || rect.height() <= 2.0 {
        return;
    }
    if if mini { !app.spectrum.mini_on } else { !app.visualizer } {
        return;
    }
    let ctx = painter.ctx();
    let p = app.spectrum.profile(mini);
    let id = Id::unique(("spectrum-display", mini));
    let now = ctx.input(|i| i.time);
    let mut display: Display = ctx.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    let elapsed = display.previous.map_or(0.033, |previous| (now - previous).clamp(0.001, 0.1)) as f32;
    if display.previous.is_some_and(|t| now - t > 0.4) {
        display.bands = Default::default();
    }
    display.previous = Some(now);
    let samples = app.audio.status.spectrum();
    let stereo = p.channels == Channels::Stereo;
    for side in 0..=usize::from(stereo) {
        let input = match p.channels {
            Channels::Stereo => samples[side ^ usize::from(p.reverse)],
            Channels::Mono => samples[0],
            Channels::Maximum => std::array::from_fn(|i| samples[0][i].max(samples[1][i])),
        };
        for (band, input) in display.bands[side].iter_mut().zip(input) {
            band.step(input, p, elapsed, now);
        }
    }
    let accent = app.accent_color();
    let painter = painter.with_clip_rect(rect);
    let alpha = if mini { 0.45 } else { 0.35 };
    if p.grid {
        for i in 1..=4 {
            let y = rect.top() + rect.height() * (i as f32 / 5.0);
            painter.hline(rect.x_range(), y, Stroke::new(1.0, theme::with_alpha(accent, alpha * 0.35)));
        }
    }
    if p.flash > 0.0 {
        let intensity = samples[..if p.channels == Channels::Mono { 1 } else { 2 }].iter().flat_map(|ch| &ch[..6]).copied().fold(0.0f32, f32::max);
        painter.rect_filled(rect, 0.0, theme::with_alpha(color(p.flash_color, accent), p.flash * intensity.powi(3)));
    }
    let start = theme::with_alpha(color(p.color, accent), alpha);
    let end = p.gradient.map(|rgb| theme::with_alpha(color(Some(rgb), accent), alpha));
    let peak = theme::with_alpha(color(p.peak_color, accent), (alpha * 1.8).min(1.0));
    let half = if p.mirror { rect.height() * 0.5 } else { rect.height() };
    let axis = if p.mirror { rect.center().y } else { rect.bottom() };
    let count = BARS * if stereo { 2 } else { 1 };
    let stride = rect.width() / count as f32;
    let gap = if mini { p.gap * 0.45 } else { p.gap };
    let width = (stride - gap.min(stride * 0.8)).max(0.4) * p.width;
    for i in 0..count {
        let side = i / BARS;
        let bin = i % BARS;
        let band = display.bands[side][if stereo && side == 0 { BARS - 1 - bin } else { bin }];
        let x = rect.left() + i as f32 * stride + (stride - width) * 0.5;
        let height = (band.level * half).max(1.0);
        let bar = Rect::from_min_max(pos2(x, axis - height), pos2(x + width, axis));
        if p.segmented {
            let cell = (half / 14.0).max(2.0);
            let gap = p.segment_gap.min(cell - 0.7);
            for n in 0..(height / cell).ceil() as usize {
                let bottom = axis - n as f32 * cell;
                let segment = Rect::from_min_max(pos2(x, (bottom - cell + gap).max(axis - height)), pos2(x + width, bottom));
                let fill = end.map_or(start, |end| theme::lerp_color(start, end, (axis - bottom) / half));
                painter.rect_filled(segment, 0.0, fill);
                if p.mirror {
                    painter.rect_filled(reflect(segment, axis), 0.0, fill.gamma_multiply(0.55));
                }
            }
        } else {
            gradient_bar(&painter, bar, start, end);
            if p.mirror {
                let near = start.gamma_multiply(0.55);
                let far = end.map(|c| c.gamma_multiply(0.55));
                gradient_bar(&painter, reflect(bar, axis), far.unwrap_or(near), far.map(|_| near));
            }
        }
        if p.peaks && band.peak > 0.01 {
            let y = axis - band.peak * half;
            painter.line_segment([pos2(x, y), pos2(x + width, y)], Stroke::new(1.5, peak));
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, display));
    ctx.request_repaint_after(Duration::from_millis(33));
}

fn reflect(rect: Rect, axis: f32) -> Rect {
    Rect::from_min_max(pos2(rect.left(), 2.0 * axis - rect.bottom()), pos2(rect.right(), 2.0 * axis - rect.top()))
}

fn gradient_bar(painter: &Painter, rect: Rect, bottom: Color32, top: Option<Color32>) {
    let Some(top) = top else {
        painter.rect_filled(rect, rect.width().min(6.0) / 2.0, bottom);
        return;
    };
    let mut mesh = egui::Mesh::default();
    for (point, color) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_round_trip_and_mini_can_follow_now_playing() {
        let mut settings = Settings::load(None);
        settings.now.gain = 1.3;
        settings.mini.gain = 0.8;
        settings.named.insert("My bars".into(), settings.now.clone());
        assert_eq!(settings.profile(true).gain, 1.3);
        settings.separate = true;
        let saved = Settings::load(Some(settings.save()));
        assert_eq!(saved.profile(true).gain, 0.8);
        assert_eq!(saved.named["My bars"].gain, 1.3);
    }

    #[test]
    fn falloff_and_peak_hold_are_independent() {
        let mut band = Band::default();
        let p = Profile::default();
        band.step(1.0, &p, 0.1, 0.1);
        let peak = band.peak;
        band.step(0.0, &p, 0.1, 0.2);
        assert!(band.level < peak);
        assert_eq!(band.peak, peak);
        band.step(0.0, &p, 0.1, 0.5);
        assert!(band.peak < peak && band.peak >= band.level);
    }
}
