//! Now Playing's Sing chip and its card: first what Sing needs to download, then the
//! vocal's level. Sing itself is in `crate::sing`.

use std::sync::Mutex;
use std::time::Duration;

use egui::{Color32, Rect, Sense, Ui, pos2, vec2};

use super::{App, theme, widgets};
use crate::sing;

/// What the Sing card starts at, and its Reset.
pub const DEFAULT_LEVEL: u8 = 30;

/// The Sing chip, with its card under it (none where Sing can't run). Whether it has focus.
pub(super) fn chip(app: &mut App, ui: &mut Ui, compact: bool) -> bool {
    if !sing::supported() {
        return false;
    }
    let on = sing::on();
    let ok = sing::track_ok();
    let label = crate::tr!("sing");
    let resp = ui
        .scope(|ui| {
            if !ok {
                ui.disable();
                ui.multiply_opacity(0.45);
            }
            let r = if compact { super::titlebar::notch_chip(ui, label, on && ok) } else { widgets::default_chip(ui, label, on && ok) };
            r.on_disabled_hover_text(crate::tr!("sing-unavailable"))
        })
        .inner;
    let resp = if ok && !egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) { resp.on_hover_text(crate::tr!("sing-tip")) } else { resp };
    // Still getting the vocal ready: a dot on the chip, breathing.
    if on && ok && sing::preparing() {
        let t = ui.input(|i| i.time) as f32;
        let a = 0.35 + 0.45 * (0.5 + 0.5 * (t * std::f32::consts::TAU / 1.4).sin());
        let r = resp.rect;
        ui.painter().circle_filled(pos2(r.right() - 5.0, r.top() + 5.0), 3.0, theme::with_alpha(accent(ui), a));
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
    let popup = widgets::menu_popup(&resp).align(egui::RectAlign::BOTTOM_END).align_alternatives(&[egui::RectAlign::TOP_END]);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| card(app, ui));
    // The card open keeps the header's buttons out, as focus does.
    resp.has_focus() || open
}

fn accent(ui: &Ui) -> Color32 {
    ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED)
}

const PAD: f32 = 12.0;

/// A wrapped line of the card's text.
fn text(ui: &mut Ui, s: &str, size: f32, color: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(s).font(theme::regular(size)).color(color)).wrap());
}

fn card(app: &mut App, ui: &mut Ui) {
    widgets::menu_body(ui, 290.0);
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(PAD as i8, 8)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        card_inner(app, ui);
    });
}

fn card_inner(app: &mut App, ui: &mut Ui) {
    // Back from downloading with the card open: Sing goes on, as Download was asked for.
    let installed = sing::install::installed();
    let want_on = egui::Id::unique("sing-on-when-installed");
    if installed && ui.ctx().data_mut(|d| d.remove_temp::<bool>(want_on)).unwrap_or(false) {
        sing::set_on(true);
    }
    if installed { controls(app, ui) } else { prompt(app, ui, want_on) }
}

/// Before the download: what it is, what it takes, and the button.
fn prompt(app: &mut App, ui: &mut Ui, want_on: egui::Id) {
    text(ui, crate::tr!("sing-intro"), 13.5, theme::text());
    // While it downloads, the whole of it (what's left shrinks as each file lands).
    let size = if sing::install::running() { sing::install::progress().1 } else { sing::install::download_size() };
    let size = crate::cache::size_text(size);
    text(ui, &crate::tr!("sing-download", size = size), 12.5, theme::text_dim());
    text(ui, crate::tr!("sing-local"), 12.5, theme::text_dim());
    text(ui, crate::tr!("sing-off-idle"), 12.5, theme::text_dim());
    ui.add_space(4.0);
    if sing::install::running() {
        let (done, total) = sing::install::progress();
        let f = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
        ui.painter().rect_filled(bar, 3.0, theme::glass(0.14));
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f, bar.height())), 3.0, accent(ui));
        let line = crate::tr!("sing-downloading", done = crate::cache::size_text(done), total = crate::cache::size_text(total));
        text(ui, &line, 12.5, theme::text_dim());
        ui.horizontal(|ui| {
            if widgets::pill(ui, crate::tr!("sing-cancel"), None, false).clicked() {
                sing::install::cancel();
                ui.ctx().data_mut(|d| d.remove_temp::<bool>(want_on));
            }
        });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        return;
    }
    if let Some(e) = sing::install::error() {
        text(ui, &crate::tr!("sing-install-failed", error = e), 12.5, theme::RED);
    }
    ui.horizontal(|ui| {
        if widgets::pill(ui, crate::tr!("sing-install"), None, true).clicked() && sing::install::begin() {
            ui.ctx().data_mut(|d| d.insert_temp(want_on, true));
            let http = app.backend.http();
            app.backend.spawn(async move { sing::install::run(http).await });
        }
    });
}

/// Installed: on and off, and how much of the vocal is kept.
fn controls(app: &mut App, ui: &mut Ui) {
    let on = sing::on();
    if on {
        let value = format!("{}%", app.sing_level);
        let name = crate::tr!("sing-vocals");
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(name).font(theme::semibold(13.5)).color(theme::text()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(value).font(theme::regular(13.0)).color(theme::text_dim()));
            });
        });
        let mut v = app.sing_level as f32;
        let w = ui.available_width();
        super::pages::slider_track_home(ui, &mut v, (0.0, 100.0, 5.0), Some(0.0), Some(DEFAULT_LEVEL as f32), w, name);
        app.sing_level = v.round().clamp(0.0, 100.0) as u8;
        sing::set_level(app.sing_level as f32 / 100.0);
        let status = if let Some(e) = sing::failed() {
            Some((crate::tr!("sing-failed", error = e), theme::RED))
        } else if !sing::track_ok() {
            Some((crate::tr!("sing-unavailable").to_owned(), theme::text_dim()))
        } else if app.sing_level >= 100 {
            Some((crate::tr!("sing-full").to_owned(), theme::text_dim()))
        } else if sing::preparing() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
            Some((crate::tr!("sing-preparing").to_owned(), theme::text_dim()))
        } else {
            None
        };
        if let Some((s, color)) = status {
            text(ui, &s, 12.5, color);
        }
        if app.jam.active() {
            text(ui, crate::tr!("sing-jam"), 12.5, theme::text_dim());
        }
        ui.horizontal(|ui| {
            if widgets::pill(ui, crate::tr!("sing-turn-off"), None, false).clicked() {
                sing::set_on(false);
            }
            ui.add_enabled_ui(app.sing_level != DEFAULT_LEVEL, |ui| {
                if widgets::pill(ui, crate::tr!("sing-reset"), None, false).clicked() {
                    app.sing_level = DEFAULT_LEVEL;
                    sing::set_level(DEFAULT_LEVEL as f32 / 100.0);
                }
            });
        });
    } else {
        text(ui, crate::tr!("sing-intro"), 13.5, theme::text());
        text(ui, crate::tr!("sing-off-idle"), 12.5, theme::text_dim());
        ui.horizontal(|ui| {
            if widgets::pill(ui, crate::tr!("sing-turn-on"), None, true).clicked() {
                sing::set_level(app.sing_level as f32 / 100.0);
                sing::set_on(true);
            }
        });
    }
}

/// Removing Sing's download: `None` while it runs, then how it went (for the toast).
static REMOVING: Mutex<Option<Option<Result<(), String>>>> = Mutex::new(None);

/// Settings › Storage's row for Sing's download: its size, and Remove.
pub(super) fn storage_row(app: &mut App, ui: &mut Ui) {
    if !sing::supported() {
        return;
    }
    let removing = {
        let mut r = REMOVING.lock().unwrap();
        match r.as_ref() {
            Some(Some(_)) => {
                match r.take().flatten() {
                    Some(Ok(())) => app.toast(crate::tr!("settings-sing-removed")),
                    Some(Err(e)) => app.toast(crate::tr!("settings-sing-remove-failed", error = e)),
                    None => {}
                }
                false
            }
            Some(None) => true,
            None => false,
        }
    };
    // Looked at every couple of seconds, not every frame.
    let id = egui::Id::unique("sing-disk-size");
    let now = ui.input(|i| i.time);
    let size = match ui.ctx().data(|d| d.get_temp::<(f64, u64)>(id)) {
        Some((at, n)) if now - at < 2.0 && !sing::install::running() => n,
        _ => {
            let n = sing::disk_size();
            ui.ctx().data_mut(|d| d.insert_temp(id, (now, n)));
            n
        }
    };
    let desc = if size > 0 { crate::tr!("settings-sing-desc", size = crate::cache::size_text(size)) } else { crate::tr!("settings-sing-none").to_owned() };
    super::pages::divider(ui);
    super::pages::setting_row(ui, crate::tr!("sing"), Some(&desc), |ui| {
        if size > 0 && !removing && widgets::pill(ui, crate::tr!("settings-sing-remove"), None, false).clicked() {
            *REMOVING.lock().unwrap() = Some(None);
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let res = sing::uninstall().map_err(|e| {
                    log::warn!("sing: couldn't remove it all: {e}");
                    e.to_string()
                });
                *REMOVING.lock().unwrap() = Some(Some(res));
                ctx.data_mut(|d| d.remove_temp::<(f64, u64)>(id));
                ctx.request_repaint();
            });
        }
    });
}
