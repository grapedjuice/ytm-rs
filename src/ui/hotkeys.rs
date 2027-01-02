//! Settings › Keyboard shortcuts: configuring and running the shortcuts.

use std::path::Path;

use egui::{Align2, Sense, Ui, pos2, vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};

use crate::hotkeys::{Bindings, Cmd, GlobalHotkeys, keycaps, safe_alone, safe_to_grab};
use crate::theme;

use super::{App, integrations, notes, pages, widgets};

/// A combination being picked for `cmd`.
struct Capture {
    cmd: Cmd,
    error: Option<String>,
    /// Ctrl, Alt or the system key is down, so a key may be on its way.
    armed: bool,
}

pub(super) struct State {
    bindings: Bindings,
    started: bool,
    wayland: bool,
    /// `None` until started, and where shortcuts can't work.
    active: Option<GlobalHotkeys>,
    capture: Option<Capture>,
    /// Another app is in front with "Only while this window is in front" on: the keys are
    /// let go, apart from Show or hide the window.
    away: bool,
}

impl State {
    pub(super) fn new(data_dir: &Path) -> Self {
        Self { bindings: Bindings::load(data_dir), started: false, wayland: false, active: None, capture: None, away: false }
    }

    /// Picking a combination: the player's own keys leave it alone.
    pub(super) fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    pub(super) fn take_open_settings(&self, ctx: &egui::Context) -> bool {
        self.bindings.is_on(Cmd::OpenSettings) && ctx.input_mut(|input| take_shortcut(input, self.bindings.get(Cmd::OpenSettings)))
    }
}

fn take_shortcut(input: &mut egui::InputState, combo: &str) -> bool {
    if !input.focused || input.events.is_empty() {
        return false;
    }
    let Ok(hotkey) = combo.parse::<HotKey>() else { return false };
    let mut pressed = false;
    input.events.retain(|event| {
        let egui::Event::Key { key, physical_key, modifiers, pressed: true, repeat } = event else { return true };
        let code = press_code(*key, *physical_key);
        let matches = code.is_some_and(|code| hotkey.matches(mods_of(*modifiers), code));
        pressed |= matches && !repeat;
        !matches
    });
    pressed
}

/// Runs every frame, the hidden ones included.
pub(super) fn poll(app: &mut App, ctx: &egui::Context, frame: &eframe::Frame) {
    let away = app.hotkeys.bindings.focused_only && ctx.input(|i| i.viewport().focused != Some(true));
    let moved = std::mem::replace(&mut app.hotkeys.away, away) != away;
    // Waits for the first frame: it takes the window to know if this is Wayland, where
    // the X11 grab would "succeed" and only ever fire over other X11 windows. That goes
    // for an X11 window of ours in a Wayland session too (Close to tray opens one).
    if !std::mem::replace(&mut app.hotkeys.started, true) {
        app.hotkeys.wayland = integrations::is_wayland(frame) || crate::wayland_session();
        if !app.hotkeys.wayland {
            let wake = ctx.clone();
            match GlobalHotkeys::new(move || wake.request_repaint()) {
                Ok(keys) => {
                    app.hotkeys.active = Some(keys);
                    register(app);
                }
                Err(e) => log::warn!("system-wide shortcuts unavailable: {e}"),
            }
        }
    }
    // Ctrl + = would zoom instead of being picked. Otherwise, as ever.
    let capturing = app.hotkeys.capturing();
    // Picking a combination holds them all off; the dialog puts them back.
    if moved && !capturing {
        register(app);
    }
    ctx.options_mut(|o| o.zoom_with_keyboard = !capturing);
    let Some(keys) = &app.hotkeys.active else { return };
    for cmd in keys.pressed() {
        match cmd {
            // These go to the host in a jam, as the buttons do.
            Cmd::TogglePlay => app.toggle(),
            Cmd::Next => app.next(),
            Cmd::Prev => app.prev(),
            Cmd::VolumeUp => app.nudge_volume(true),
            Cmd::VolumeDown => app.nudge_volume(false),
            Cmd::Recognize => super::recognize::toggle(app),
            Cmd::ToggleWindow => app.toggle_window(ctx),
            Cmd::SwitchDevice => app.toggle_pinned_device(),
            // A press seeks 5 seconds, as the in-window arrows do. The seek goes through
            // the same path, so a jam guest without control, a played-out queue or a drag
            // on the seek bar leaves it alone.
            Cmd::SeekForward => app.seek_by_key(ctx, false, false),
            Cmd::SeekBack => app.seek_by_key(ctx, true, false),
            Cmd::OpenSettings => {}
        }
    }
}

fn register(app: &mut App) {
    let App { hotkeys, .. } = app;
    if let Some(keys) = &mut hotkeys.active {
        keys.register(&hotkeys.bindings, hotkeys.away);
    }
}

/// Saves `combo` and puts it to work at once.
fn set(app: &mut App, cmd: Cmd, combo: String) {
    app.hotkeys.bindings.set(cmd, combo);
    app.hotkeys.capture = None;
    save(app);
}

/// Saves the bindings and the switches, and puts them to work at once.
fn save(app: &mut App) {
    if let Err(e) = app.hotkeys.bindings.save(app.backend.data_dir()) {
        log::warn!("could not save the shortcuts: {e}");
        app.toast(crate::tr!("extra-shortcut-failed"));
    }
    register(app);
}

fn cancel(app: &mut App) {
    app.hotkeys.capture = None;
    register(app);
}

/// The dialog that takes the new combination.
pub(super) fn capture_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(capture) = &app.hotkeys.capture else { return };
    let cmd = capture.cmd;
    // Gone to another app: its shortcuts shouldn't stay off behind this dialog.
    if ctx.input(|i| i.viewport().focused == Some(false)) {
        return cancel(app);
    }
    let (events, held) = ctx.input(|i| (i.events.clone(), i.modifiers));
    // The system hands a combination another app holds straight to that app, so all
    // that shows here is the modifiers going down and coming up with nothing between.
    if let Some(capture) = &mut app.hotkeys.capture {
        let down = safe_to_grab(mods_of(held));
        if down != capture.armed {
            capture.armed = down;
            if down {
                capture.error = None;
            } else if capture.error.is_none() {
                capture.error = Some(crate::tr!("extra-shortcut-missing").to_owned());
            }
        }
    }
    for event in events {
        let egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers } = event else { continue };
        if key == egui::Key::Escape {
            return cancel(app);
        }
        // Backspace alone clears it, as the Clear button does. With Ctrl or Alt it's a combination.
        if key == egui::Key::Backspace && modifiers.is_none() {
            return set(app, cmd, String::new());
        }
        let Some(code) = press_code(key, physical_key) else { continue };
        let mods = mods_of(modifiers);
        let hotkey = HotKey::new(Some(mods), code);
        let error = if !safe_to_grab(mods) && !safe_alone(code) {
            Some(crate::tr!("extra-shortcut-hold", keys = if cfg!(target_os = "macos") { "Cmd / Ctrl / Option" } else { "Ctrl / Alt" }))
        } else {
            app.hotkeys.bindings.used_by(hotkey, cmd).map(|other| crate::tr!("extra-shortcut-occupied", command = other.label()))
        };
        if let Some(capture) = &mut app.hotkeys.capture
            && error.is_some()
        {
            capture.error = error;
            continue;
        }
        return set(app, cmd, hotkey.into_string());
    }
    let error = app.hotkeys.capture.as_ref().and_then(|c| c.error.clone());
    let mut cancelled = false;
    let mut cleared = false;
    egui::Modal::new(egui::Id::unique("hotkey-capture")).frame(notes::surface()).backdrop_color(theme::shade(0.55)).show(ctx, |ui| {
        ui.set_width(400.0_f32.min(ctx.content_rect().width() - 48.0));
        egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.label(egui::RichText::new(cmd.label()).font(theme::bold(22.0)).color(theme::text()));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(crate::tr!("extra-shortcut-press")).font(theme::regular(13.0)).color(theme::text_dim()));
            ui.add_space(16.0);
            let held = held_names(held);
            let text = if held.is_empty() { crate::tr!("extra-shortcut-wait").to_owned() } else { format!("{held} + …") };
            ui.label(egui::RichText::new(text).font(theme::semibold(17.0)).color(theme::text()));
            if let Some(error) = error {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(error).font(theme::regular(12.5)).color(theme::RED));
            }
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                cancelled = widgets::pill(ui, crate::tr!("ui-cancel"), None, false).clicked();
                ui.add_space(8.0);
                cleared = widgets::pill(ui, crate::tr!("extra-shortcut-clear"), None, false).clicked();
            });
        });
    });
    if cancelled {
        cancel(app);
    } else if cleared {
        set(app, cmd, String::new());
    }
}

/// The section above the in-window shortcuts.
pub(super) fn settings_section(app: &mut App, ui: &mut Ui) {
    pages::settings_section(ui, crate::tr!("extra-system-shortcuts"), None, Some(crate::tr!("extra-system-shortcuts-desc")), |ui| {
        if app.hotkeys.wayland || app.hotkeys.active.is_none() {
            let why = if app.hotkeys.wayland {
                crate::tr!("extra-shortcuts-wayland")
            } else {
                crate::tr!("extra-shortcuts-blocked")
            };
            pages::setting_row(ui, crate::tr!("extra-unavailable-here"), Some(why), |_| {});
            return;
        }
        let mut all_on = app.hotkeys.bindings.enabled;
        pages::setting_row(ui, crate::tr!("extra-shortcuts-on"), None, |ui| {
            if pages::toggle(ui, &mut all_on, crate::tr!("extra-shortcuts-on")).changed() {
                app.hotkeys.bindings.enabled = all_on;
                save(app);
            }
        });
        pages::divider(ui);
        // Off: the rows stay, so what's set can still be seen, and wait dimmed.
        if !all_on {
            ui.disable();
        }
        let mut focused_only = app.hotkeys.bindings.focused_only;
        pages::setting_row(ui, crate::tr!("extra-shortcuts-focused"), Some(crate::tr!("extra-shortcuts-focused-desc")), |ui| {
            if pages::toggle(ui, &mut focused_only, crate::tr!("extra-shortcuts-focused")).changed() {
                app.hotkeys.bindings.focused_only = focused_only;
                save(app);
            }
        });
        pages::divider(ui);
        settings_rows(app, ui, &Cmd::GLOBAL);
    });
}

/// Editable shortcuts in either the system-wide or in-window section.
pub(super) fn settings_rows(app: &mut App, ui: &mut Ui, commands: &[Cmd]) {
    let mut change = None;
    let mut reset = None;
    let mut switched = None;
    let defaults = Bindings::default();
    for (i, &cmd) in commands.iter().enumerate() {
        let caps = keycaps(app.hotkeys.bindings.get(cmd));
        if !pages::filter_show(ui, &format!("{} {} {}", cmd.label(), caps.join(" "), caps.join("+"))) {
            continue;
        }
        if i > 0 {
            pages::divider(ui);
        }
        let refused = app.hotkeys.active.as_ref().is_some_and(|k| k.failed(cmd));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let mid = rect.center().y;
        // Reset goes under the name, so the keys and Change hold still when it appears.
        let customized = app.hotkeys.bindings.get(cmd) != defaults.get(cmd);
        let label_y = if refused || customized { mid - 9.0 } else { mid };
        ui.painter().text(pos2(rect.left(), label_y), Align2::LEFT_CENTER, cmd.label(), theme::regular(14.0), theme::text());
        let mut detail_x = rect.left();
        if refused {
            let text = ui.painter().text(pos2(detail_x, mid + 10.0), Align2::LEFT_CENTER, crate::tr!("extra-shortcut-app-conflict"), theme::regular(12.5), theme::RED);
            detail_x = text.right() + 10.0;
        }
        if customized {
            let size = ui.painter().layout_no_wrap(crate::tr!("extra-reset").to_owned(), theme::regular(12.5), theme::text_dim()).size();
            let area = Align2::LEFT_CENTER.anchor_size(pos2(detail_x, mid + 10.0), size);
            let link = ui.interact(area.expand(3.0), ui.scope_id().with(("hotkey-reset", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let color = if link.hovered() { theme::text() } else { theme::text_dim() };
            ui.painter().text(area.left_center(), Align2::LEFT_CENTER, crate::tr!("extra-reset"), theme::regular(12.5), color);
            if link.clicked() {
                reset = Some(cmd);
            }
        }
        let mut controls = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let mut on = app.hotkeys.bindings.is_on(cmd);
        if pages::toggle(&mut controls, &mut on, cmd.label()).changed() {
            switched = Some((cmd, on));
        }
        controls.add_space(12.0);
        if widgets::pill(&mut controls, crate::tr!("settings-change"), None, false).clicked() {
            change = Some(cmd);
        }
        let mut x = controls.cursor().right() - 14.0;
        for (j, key) in caps.iter().enumerate().rev() {
            x = pages::keycap(ui, pos2(x, mid), key) - 6.0;
            if j > 0 {
                let plus = ui.painter().text(pos2(x, mid), Align2::RIGHT_CENTER, "+", theme::regular(13.0), theme::text_dim());
                x = plus.left() - 6.0;
            }
        }
    }
    if let Some(cmd) = reset {
        set(app, cmd, defaults.get(cmd).to_owned());
    }
    if let Some((cmd, on)) = switched {
        app.hotkeys.bindings.set_on(cmd, on);
        save(app);
    }
    if let Some(cmd) = change {
        // Let go first: pressing a combination still held would never reach the window.
        if let Some(keys) = &mut app.hotkeys.active {
            keys.unregister_all();
        }
        app.hotkeys.capture = Some(Capture { cmd, error: None, armed: false });
    }
}

fn mods_of(m: egui::Modifiers) -> Modifiers {
    let mut out = Modifiers::empty();
    out.set(Modifiers::CONTROL, m.ctrl);
    out.set(Modifiers::ALT, m.alt);
    out.set(Modifiers::SHIFT, m.shift);
    // egui only reports this key on macOS.
    out.set(Modifiers::META, m.mac_cmd);
    out
}

fn held_names(m: egui::Modifiers) -> String {
    let names = [(m.ctrl, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (m.mac_cmd, "Cmd")];
    names.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect::<Vec<_>>().join(" + ")
}

/// The code a press is picked and matched as. On Windows a key of the typing block goes by
/// its virtual key in the layout in use (see `crate::hotkeys::layout`), and is refused when
/// no code stands for it. Otherwise it's the key as typed, or where it is for one that reads
/// as something else with Shift (`!`, not 1).
fn press_code(key: egui::Key, physical: Option<egui::Key>) -> Option<Code> {
    #[cfg(windows)]
    {
        use crate::hotkeys::layout;
        use egui::Key::*;
        // The keypad sends these with Num Lock off, from where egui puts the digits. They keep
        // the key they send, and 5 (Clear) has no code, so it's refused rather than saved as 5.
        if matches!(key, Home | End | PageUp | PageDown | ArrowUp | ArrowDown | ArrowLeft | ArrowRight | Insert | Delete | Clear) {
            return key_code(key);
        }
        if let Some(scan) = physical.and_then(scan_code) {
            return layout::code_at(scan, layout::active());
        }
    }
    key_code(key).or_else(|| physical.and_then(key_code))
}

/// The set-1 scan code of a key of the typing block, by where it sits on a US keyboard.
#[cfg(windows)]
fn scan_code(key: egui::Key) -> Option<u32> {
    use egui::Key::*;
    const ROWS: [&[egui::Key]; 4] = [
        &[Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0, Minus, Equals],
        &[Q, W, E, R, T, Y, U, I, O, P, OpenBracket, CloseBracket],
        &[A, S, D, F, G, H, J, K, L, Semicolon, Quote, Backtick],
        &[Backslash, Z, X, C, V, B, N, M, Comma, Period, Slash],
    ];
    if key == IntlBackslash {
        return Some(0x56);
    }
    // Each row's scan codes run on from its first key's.
    let first = [0x02, 0x10, 0x1E, 0x2B];
    ROWS.iter().zip(first).find_map(|(row, first)| row.iter().position(|k| *k == key).map(|i| first + i as u32))
}

/// The keys that can be picked for a shortcut.
fn key_code(key: egui::Key) -> Option<Code> {
    use egui::Key;
    Some(match key {
        Key::A => Code::KeyA,
        Key::B => Code::KeyB,
        Key::C => Code::KeyC,
        Key::D => Code::KeyD,
        Key::E => Code::KeyE,
        Key::F => Code::KeyF,
        Key::G => Code::KeyG,
        Key::H => Code::KeyH,
        Key::I => Code::KeyI,
        Key::J => Code::KeyJ,
        Key::K => Code::KeyK,
        Key::L => Code::KeyL,
        Key::M => Code::KeyM,
        Key::N => Code::KeyN,
        Key::O => Code::KeyO,
        Key::P => Code::KeyP,
        Key::Q => Code::KeyQ,
        Key::R => Code::KeyR,
        Key::S => Code::KeyS,
        Key::T => Code::KeyT,
        Key::U => Code::KeyU,
        Key::V => Code::KeyV,
        Key::W => Code::KeyW,
        Key::X => Code::KeyX,
        Key::Y => Code::KeyY,
        Key::Z => Code::KeyZ,
        Key::Num0 => Code::Digit0,
        Key::Num1 => Code::Digit1,
        Key::Num2 => Code::Digit2,
        Key::Num3 => Code::Digit3,
        Key::Num4 => Code::Digit4,
        Key::Num5 => Code::Digit5,
        Key::Num6 => Code::Digit6,
        Key::Num7 => Code::Digit7,
        Key::Num8 => Code::Digit8,
        Key::Num9 => Code::Digit9,
        Key::F1 => Code::F1,
        Key::F2 => Code::F2,
        Key::F3 => Code::F3,
        Key::F4 => Code::F4,
        Key::F5 => Code::F5,
        Key::F6 => Code::F6,
        Key::F7 => Code::F7,
        Key::F8 => Code::F8,
        Key::F9 => Code::F9,
        Key::F10 => Code::F10,
        Key::F11 => Code::F11,
        Key::F12 => Code::F12,
        Key::F13 => Code::F13,
        Key::F14 => Code::F14,
        Key::F15 => Code::F15,
        Key::F16 => Code::F16,
        Key::F17 => Code::F17,
        Key::F18 => Code::F18,
        Key::F19 => Code::F19,
        Key::F20 => Code::F20,
        Key::F21 => Code::F21,
        Key::F22 => Code::F22,
        Key::F23 => Code::F23,
        Key::F24 => Code::F24,
        Key::ArrowUp => Code::ArrowUp,
        Key::ArrowDown => Code::ArrowDown,
        Key::ArrowLeft => Code::ArrowLeft,
        Key::ArrowRight => Code::ArrowRight,
        Key::Space => Code::Space,
        Key::Enter => Code::Enter,
        Key::Tab => Code::Tab,
        Key::Backspace => Code::Backspace,
        Key::Delete => Code::Delete,
        Key::Insert => Code::Insert,
        Key::Home => Code::Home,
        Key::End => Code::End,
        Key::PageUp => Code::PageUp,
        Key::PageDown => Code::PageDown,
        Key::Minus => Code::Minus,
        Key::Plus | Key::Equals => Code::Equal,
        Key::Comma => Code::Comma,
        Key::Period => Code::Period,
        Key::Semicolon => Code::Semicolon,
        Key::Slash => Code::Slash,
        Key::Backslash => Code::Backslash,
        Key::OpenBracket => Code::BracketLeft,
        Key::CloseBracket => Code::BracketRight,
        Key::Backtick => Code::Backquote,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, RawInput};

    #[test]
    fn keypad_with_num_lock_off_keeps_the_key_it_sends() {
        assert_eq!(press_code(Key::End, Some(Key::Num1)), Some(Code::End));
        assert_eq!(press_code(Key::ArrowUp, Some(Key::Num8)), Some(Code::ArrowUp));
        if cfg!(windows) {
            assert_eq!(press_code(Key::Clear, Some(Key::Num5)), None);
        }
    }

    #[test]
    fn settings_shortcut_needs_focus_and_the_exact_combination() {
        let combo = "control+Comma";
        let ctrl = egui::Modifiers::CTRL;
        let command = egui::Modifiers::MAC_CMD;
        for (focused, modifiers, opens) in [(true, ctrl, true), (false, ctrl, false), (true, command, false), (true, ctrl | command, false)] {
            let input = RawInput {
                focused,
                // No physical key, so it reads the same on any Windows layout.
                events: vec![Event::Key { key: Key::Comma, physical_key: None, pressed: true, repeat: false, modifiers }],
                ..Default::default()
            };
            let mut state = egui::InputState::default().begin_pass(input.clone(), false, 1.0, Default::default());
            assert_eq!(take_shortcut(&mut state, combo), opens);
            if opens {
                let mut state = state.begin_pass(input, false, 1.0, Default::default());
                assert!(!take_shortcut(&mut state, combo), "holding the shortcut must not open settings again");
            }
        }
    }
}
