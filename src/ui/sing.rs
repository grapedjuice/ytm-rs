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
    if popup.close_behavior(card_close(ui.ctx())).show(|ui| card(app, ui)).is_none() {
        ui.ctx().data_mut(|d| d.remove::<bool>(dropdown_id()));
    }
    // The card open keeps the header's buttons out, as focus does.
    resp.has_focus() || open
}

/// A plain microphone: the karaoke one means lyrics everywhere else.
const MIC: &str = "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3M19 10v2a7 7 0 0 1-14 0v-2M12 19v3";

/// Sing as a part of Now playing's Lyrics tab: a microphone at `mic` that turns it on and off,
/// and the singer's level coming out of it, `open` of its `width`. The microphone opens the
/// card while there's something to download first, the level's number after that. With no room
/// for the level (`width` 0) it's the microphone's again while Sing is on. It's one card
/// whichever opened it, so choosing vocals that aren't downloaded yet only changes what's in it.
pub(super) fn in_tab(app: &mut App, ui: &mut Ui, mic: Rect, width: f32, open: f32) {
    let (on, ok, installed) = (sing::on(), sing::track_ok(), sing::install::installed());
    let resp = ui.interact(mic, egui::Id::unique("np-sing"), if ok { Sense::click() } else { Sense::hover() });
    let resp = widgets::named(resp, crate::tr!("sing"));
    let resp = if ok { resp.on_hover_text(crate::tr!("sing-tip")).on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_text(crate::tr!("sing-unavailable")) };
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() && ok, 0.12);
    let lit = theme::anim_bool(ui.ctx(), resp.id.with("on"), on && ok, 0.2);
    ui.painter().circle_filled(mic.center(), 12.0, theme::with_alpha(Color32::WHITE, 0.16 * h * (1.0 - lit)));
    ui.painter().circle_filled(mic.center(), 12.0, theme::with_alpha(Color32::WHITE, lit));
    // Its own part of the tab.
    ui.painter().vline(mic.left(), mic.center().y - 7.0..=mic.center().y + 7.0, egui::Stroke::new(1.0, theme::with_alpha(Color32::WHITE, 0.2 * (1.0 - lit))));
    let ink = if ok { theme::with_alpha(Color32::WHITE, 0.86 + 0.14 * h) } else { theme::with_alpha(Color32::WHITE, 0.28) };
    super::vector::lucide(ui, MIC, mic.center(), 16.0, theme::lerp_color(ink, Color32::from_gray(15), lit));
    widgets::focus_ring(ui, &resp, mic.shrink(4.0), 13.0);
    // Still getting the vocal ready: a ring round it, breathing.
    if on && ok && sing::preparing() {
        let t = ui.input(|i| i.time) as f32;
        let a = 0.25 + 0.5 * (0.5 + 0.5 * (t * std::f32::consts::TAU / 1.4).sin());
        ui.painter().circle_stroke(mic.center(), 14.5, egui::Stroke::new(1.5, theme::with_alpha(Color32::WHITE, a)));
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
    // The card opened on a download stays when vocals that are here are chosen in it.
    let kept_id = resp.id.with("card-kept");
    let kept = ui.ctx().data(|d| d.get_temp::<bool>(kept_id)).unwrap_or(false);
    // With no level beside it, the card has the slider, and turns Sing off.
    let opens_card = installed && on && width <= 0.0;
    if installed && resp.clicked() && !opens_card {
        if on {
            sing::set_on(false);
        } else {
            sing::set_level(app.sing_level as f32 / 100.0);
            sing::set_on(true);
        }
    }
    let number = (width * open > 0.01).then(|| level(app, ui, mic, width, open));
    if installed && number.is_none() && !kept && !opens_card {
        ui.ctx().data_mut(|d| d.remove::<bool>(kept_id));
        return;
    }
    // Under the number, and with it back to the microphone as the level goes in.
    let at = number.as_ref().map_or(mic, |n| mic.lerp_towards(&n.rect, open));
    let by = number.as_ref().filter(|_| installed).unwrap_or(&resp);
    card_under(app, ui, &resp, by, at);
    let up = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let kept = up && (!installed || (kept && !opens_card && (!on || number.is_none())));
    ui.ctx().data_mut(|d| d.insert_temp(kept_id, kept));
}

/// The singer's level coming out of the microphone at `mic`, `open` of its `width`: a slider,
/// and its number, which opens the card.
fn level(app: &mut App, ui: &mut Ui, mic: Rect, width: f32, open: f32) -> egui::Response {
    let slot = Rect::from_min_size(mic.right_top() + vec2(2.0, 0.0), vec2(width * open, mic.height()));
    let mut ui = ui.new_child(egui::UiBuilder::new().scope_id(egui::Id::unique("np-sing-level")).max_rect(slot));
    ui.set_clip_rect(slot.intersect(ui.clip_rect()));
    ui.multiply_opacity(open);
    let track = Rect::from_min_size(pos2(slot.left() + 6.0, slot.center().y - 2.0), vec2(width - 62.0, 4.0));
    let bar = ui.interact(track.expand2(vec2(6.0, 13.0)), egui::Id::unique("np-sing-slider"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if bar.double_clicked() {
        app.sing_level = DEFAULT_LEVEL;
    } else if let Some(p) = bar.interact_pointer_pos()
        && (bar.dragged() || bar.clicked())
    {
        let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        app.sing_level = ((t * 20.0).round() * 5.0) as u8;
    }
    sing::set_level(app.sing_level as f32 / 100.0);
    let level = app.sing_level;
    bar.widget_info(|| egui::WidgetInfo::slider(true, f64::from(level), crate::tr!("sing-vocals")));
    let bar = bar.on_hover_text(crate::tr!("sing-vocals"));
    let grab = theme::anim_bool(ui.ctx(), bar.id.with("h"), bar.hovered() || bar.dragged(), 0.12);
    let x = egui::lerp(track.x_range(), f32::from(level) / 100.0);
    ui.painter().rect_filled(track, 2.0, theme::with_alpha(Color32::WHITE, 0.24));
    ui.painter().rect_filled(track.with_max_x(x), 2.0, Color32::WHITE);
    ui.painter().circle_filled(pos2(x, track.center().y), 5.5 + grab, Color32::WHITE);
    // The number opens the rest: which vocals, and what's going on.
    let r = Rect::from_min_max(pos2(track.right() + 10.0, slot.top() + 4.0), pos2(slot.left() + width - 10.0, slot.bottom() - 4.0));
    let more = widgets::named(ui.interact(r, egui::Id::unique("np-sing-more"), Sense::click()), crate::tr!("sing-model")).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), more.id.with("h"), more.hovered(), 0.12);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{level}%"), theme::semibold(12.0), theme::with_alpha(Color32::WHITE, 0.72 + 0.28 * h));
    more
}

/// Download was asked for: Sing goes on once it's there.
fn want_on_id() -> egui::Id {
    egui::Id::unique("sing-on-when-installed")
}

/// Every frame, whatever is drawn: once the download asked for has ended, Sing goes on, or not.
pub(super) fn settle_download(app: &App, ctx: &egui::Context, np_shown: bool) {
    if !ctx.data(|d| d.get_temp::<bool>(want_on_id())).unwrap_or(false) {
        return;
    }
    if let Some(on) = after_download(sing::install::running(), sing::install::installed(), np_shown) {
        ctx.data_mut(|d| d.remove_temp::<bool>(want_on_id()));
        if on {
            sing::set_level(app.sing_level as f32 / 100.0);
            sing::set_on(true);
        }
    }
}

/// Whether Sing goes on after the download asked for: if it worked, and Now playing is still up.
/// `None` while it's `running`.
fn after_download(running: bool, installed: bool, np_shown: bool) -> Option<bool> {
    (!running).then_some(installed && np_shown)
}

/// Sing's card, the microphone's (`mic`): under `at`, opened by a click on `by`.
fn card_under(app: &mut App, ui: &Ui, mic: &egui::Response, by: &egui::Response, at: Rect) {
    let popup = widgets::menu_popup(mic).open_memory(by.clicked().then_some(egui::SetOpenCommand::Toggle)).anchor(at).anchor_widget(by.id);
    let popup = popup.align(egui::RectAlign::BOTTOM_END).align_alternatives(&[egui::RectAlign::TOP_END]);
    if popup.close_behavior(card_close(ui.ctx())).show(|ui| card(app, ui)).is_none() {
        ui.ctx().data_mut(|d| d.remove::<bool>(dropdown_id()));
    }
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
    if sing::install::installed() { controls(app, ui) } else { prompt(app, ui) }
}

/// Before the download: what it is, what it takes, and the button.
fn prompt(app: &mut App, ui: &mut Ui) {
    text(ui, crate::tr!("sing-intro"), 13.5, theme::text());
    // Which one to download (not while one is coming).
    ui.add_enabled_ui(!sing::install::running(), model_picker);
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
                ui.ctx().data_mut(|d| d.remove_temp::<bool>(want_on_id()));
            }
        });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        return;
    }
    if let Some(e) = sing::install::error() {
        text(ui, &crate::tr!("sing-install-failed", error = e), 12.5, theme::RED);
    } else if sing::install::damaged() {
        text(ui, crate::tr!("sing-damaged"), 12.5, theme::RED);
    }
    ui.horizontal(|ui| {
        if widgets::pill(ui, crate::tr!("sing-install"), None, true).clicked() && sing::install::begin() {
            ui.ctx().data_mut(|d| d.insert_temp(want_on_id(), true));
            let (http, ctx) = (app.backend.http(), ui.ctx().clone());
            app.backend.spawn(async move {
                sing::install::run(http).await;
                // For `settle_download`: nothing else may be drawing by then.
                ctx.request_repaint();
            });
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
        } else if sing::out_of_step() {
            Some((crate::tr!("sing-out-of-step").to_owned(), theme::text_dim()))
        } else if sing::preparing() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
            Some((crate::tr!("sing-preparing").to_owned(), theme::text_dim()))
        } else {
            None
        };
        if let Some((s, color)) = status {
            text(ui, &s, 12.5, color);
        }
        if sing::on_cpu_after_failure() {
            if sing::failed().is_none() {
                text(ui, crate::tr!("sing-on-cpu"), 12.5, theme::text_dim());
            }
            if widgets::pill(ui, crate::tr!("sing-try-gpu"), None, false).clicked() {
                sing::try_gpu_again();
            }
        }
        model_picker(ui);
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
        model_picker(ui);
        text(ui, crate::tr!("sing-off-idle"), 12.5, theme::text_dim());
        ui.horizontal(|ui| {
            if widgets::pill(ui, crate::tr!("sing-turn-on"), None, true).clicked() {
                sing::set_level(app.sing_level as f32 / 100.0);
                sing::set_on(true);
            }
        });
    }
}

/// Which vocals Sing takes out (its model), and what that means. A choice not downloaded yet
/// turns Sing off and shows its download.
fn model_picker(ui: &mut Ui) {
    let label = |m: &sing::Model| if m.id == "kara_2" { crate::tr!("sing-model-lead") } else { crate::tr!("sing-model-all") };
    let cur = sing::current_model();
    // All vocals first: it works on every song.
    let models: Vec<&sing::Model> = sing::MODELS.iter().rev().collect();
    let options: Vec<(&str, bool)> = models.iter().map(|m| (label(m), m.id == cur.id)).collect();
    if let Some(i) = dropdown(ui, label(cur), crate::tr!("sing-model"), &options) {
        sing::set_model(models[i].id);
        if sing::on() && !sing::install::installed() {
            sing::set_on(false);
        }
        ui.ctx().request_repaint();
    }
    let desc = if cur.id == "kara_2" { crate::tr!("sing-model-lead-desc") } else { crate::tr!("sing-model-all-desc") };
    text(ui, desc, 12.5, theme::text_dim());
}

/// Whether the card's dropdown is open.
fn dropdown_id() -> egui::Id {
    egui::Id::unique("sing-model-dropdown")
}

/// The card stays open through clicks while its dropdown is: a click on the dropdown's
/// rows lands outside the card, and would close it.
fn card_close(ctx: &egui::Context) -> egui::PopupCloseBehavior {
    if ctx.data(|d| d.get_temp::<bool>(dropdown_id())).unwrap_or(false) {
        egui::PopupCloseBehavior::IgnoreClicks
    } else {
        egui::PopupCloseBehavior::CloseOnClickOutside
    }
}

/// A dropdown inside the card, full width: which of `options` (label, picked) was clicked.
fn dropdown(ui: &mut Ui, value: &str, name: &str, options: &[(&str, bool)]) -> Option<usize> {
    let w = ui.available_width();
    let btn = super::pages::dropdown_button(ui, value, w, name);
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(dropdown_id())).unwrap_or(false);
    if btn.clicked() {
        open = !open;
    }
    let mut picked = None;
    widgets::menu_popup_bool(&btn, &mut open).show(|ui| {
        widgets::menu_body(ui, w);
        for (i, &(label, on)) in options.iter().enumerate() {
            if super::pages::option_row(ui, label, on).clicked() {
                picked = Some(i);
                ui.close();
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(dropdown_id(), open));
    picked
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
    let button = if size > 0 { crate::tr!("settings-sing-remove") } else { "" };
    super::pages::setting_row_buttons(ui, crate::tr!("sing"), Some(&desc), &[button], |ui| {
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

#[cfg(test)]
mod download_tests {
    use super::after_download;

    #[test]
    fn sing_goes_on_only_after_a_download_that_worked_with_now_playing_open() {
        for (installed, np_shown) in [(false, false), (false, true), (true, false), (true, true)] {
            assert_eq!(after_download(true, installed, np_shown), None, "still going");
            assert_eq!(after_download(false, installed, np_shown), Some(installed && np_shown));
        }
    }
}

#[cfg(test)]
mod dropdown_tests {
    use egui::{CentralPanel, Event, PointerButton, Pos2, RawInput, Rect, vec2};

    /// What a frame showed: the card, the dropdown, and where its button was.
    struct Seen {
        card: bool,
        menu: bool,
        button: Rect,
    }

    /// The card's popup with the dropdown in it, as `chip` and `card` show them.
    fn frame(ctx: &egui::Context, events: Vec<Event>, open_card: bool, picked: &mut Vec<usize>) -> Seen {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let (mut card, mut button) = (false, Rect::NOTHING);
        ctx.run_ui(raw, |ui| {
            CentralPanel::default().show(ui, |ui| {
                let chip = ui.button("Sing");
                let id = egui::Popup::default_response_id(&chip);
                if open_card {
                    egui::Popup::open_id(ui.ctx(), id);
                }
                let shown = super::widgets::menu_popup(&chip).close_behavior(super::card_close(ui.ctx())).show(|ui| {
                    ui.set_width(280.0);
                    ui.label("card");
                    let at = ui.next_widget_position();
                    if let Some(i) = super::dropdown(ui, "All vocals", "Which vocals", &[("All vocals", true), ("Lead vocal only", false)]) {
                        picked.push(i);
                    }
                    button = Rect::from_min_size(at, vec2(ui.available_width(), 36.0));
                    ui.label("more of the card");
                });
                if shown.is_none() {
                    ui.ctx().data_mut(|d| d.remove::<bool>(super::dropdown_id()));
                }
                card = egui::Popup::is_id_open(ui.ctx(), id);
            });
        })
        .textures_delta
        .clear();
        let menu = ctx.data(|d| d.get_temp::<bool>(super::dropdown_id())).unwrap_or(false);
        Seen { card, menu, button }
    }

    fn settle(ctx: &egui::Context, picked: &mut Vec<usize>) -> Seen {
        (0..3).map(|_| frame(ctx, vec![], false, picked)).last().unwrap()
    }

    fn click(ctx: &egui::Context, p: Pos2, picked: &mut Vec<usize>) -> Seen {
        let press = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(ctx, vec![Event::PointerMoved(p)], false, picked);
        frame(ctx, vec![press(true)], false, picked);
        frame(ctx, vec![press(false)], false, picked);
        settle(ctx, picked)
    }

    /// The middle of the open dropdown's second (last) row: the menu on top is the dropdown.
    fn second_row(ctx: &egui::Context) -> Pos2 {
        let menu = ctx.memory(|m| {
            let top = m.areas().top_layer_id(egui::Order::Foreground).expect("a menu is open");
            m.area_rect(top.id).unwrap()
        });
        Pos2::new(menu.center().x, menu.top() + menu.height() * 0.72)
    }

    #[test]
    fn the_dropdown_picks_inside_the_card_and_the_card_stays_open() {
        let ctx = egui::Context::default();
        let mut picked = Vec::new();
        frame(&ctx, vec![], true, &mut picked);
        let s = settle(&ctx, &mut picked);
        assert!(s.card && !s.menu, "the card opens, its dropdown closed");

        let s = click(&ctx, s.button.center(), &mut picked);
        assert!(s.card, "opening the dropdown keeps the card open");
        assert!(s.menu, "the dropdown opens");

        let s = click(&ctx, second_row(&ctx), &mut picked);
        assert_eq!(picked, [1], "the second row was picked");
        assert!(!s.menu, "picking closes the dropdown");
        assert!(s.card, "picking keeps the card open");

        // Opened again, then a click away from both: the dropdown closes, the card stays.
        let s = click(&ctx, s.button.center(), &mut picked);
        assert!(s.menu);
        let s = click(&ctx, Pos2::new(780.0, 580.0), &mut picked);
        assert!(!s.menu && s.card, "a click outside closes the dropdown first");
        let s = click(&ctx, Pos2::new(780.0, 580.0), &mut picked);
        assert!(!s.card, "then the card");
        assert_eq!(picked, [1]);
    }
}
