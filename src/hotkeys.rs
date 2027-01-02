//! Configurable shortcuts, including system-wide media shortcuts that work while
//! another app has the keyboard or the window is minimized or in the tray.
//!
//! The combinations live in `hotkeys.json` in the app data folder, one readable string
//! each (`"shift+alt+KeyP"`).

use std::fs;
use std::path::Path;

use crossbeam_channel::{Receiver, unbounded};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use serde::{Deserialize, Serialize};

const FILE: &str = "hotkeys.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cmd {
    TogglePlay,
    Next,
    Prev,
    VolumeUp,
    VolumeDown,
    Recognize,
    ToggleWindow,
    SwitchDevice,
    SeekForward,
    SeekBack,
    OpenSettings,
}

impl Cmd {
    pub const GLOBAL: [Cmd; 10] = [Self::TogglePlay, Self::Next, Self::Prev, Self::VolumeUp, Self::VolumeDown, Self::Recognize, Self::ToggleWindow, Self::SwitchDevice, Self::SeekForward, Self::SeekBack];

    fn all() -> impl Iterator<Item = Cmd> {
        Self::GLOBAL.into_iter().chain([Self::OpenSettings])
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TogglePlay => crate::tr!("settings-play-pause"),
            Self::Next => crate::tr!("player-next-song"),
            Self::Prev => crate::tr!("player-previous-song"),
            Self::VolumeUp => crate::tr!("window-keyboard-volume-up"),
            Self::VolumeDown => crate::tr!("window-keyboard-volume-down"),
            Self::Recognize => crate::tr!("recognize-song"),
            Self::ToggleWindow => crate::tr!("settings-shortcut-toggle-window"),
            Self::SwitchDevice => crate::tr!("settings-shortcut-device"),
            Self::SeekForward => crate::tr!("settings-shortcut-seek-forward"),
            Self::SeekBack => crate::tr!("settings-shortcut-seek-back"),
            Self::OpenSettings => crate::tr!("settings-shortcut-open-settings"),
        }
    }
}

/// The combination for each command. A file missing one gets the default for it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Bindings {
    play_pause: String,
    next: String,
    prev: String,
    volume_up: String,
    volume_down: String,
    recognize: String,
    toggle_window: String,
    switch_device: String,
    seek_forward: String,
    seek_back: String,
    open_settings: String,
    /// Off: none of them is registered, and each keeps its combination.
    pub enabled: bool,
    /// On: they're let go while another app is in front, so it gets the keys. Show or
    /// hide the window stays, or nothing could bring the window back.
    pub focused_only: bool,
    /// The commands switched off one by one.
    off: Vec<Cmd>,
}

/// The default combination for `key`. On macOS it's Control+Option rather than
/// Shift+Option, since Option+Shift is how characters like "—" (Option+Shift+Minus) and
/// "±" (Option+Shift+Equal) are typed, and a shortcut on it would swallow them system-wide.
fn default_combo(key: &str, mac: bool) -> String {
    if mac {
        format!("control+alt+{key}")
    } else {
        format!("shift+alt+{key}")
    }
}

impl Default for Bindings {
    fn default() -> Self {
        Self::defaults_for(cfg!(target_os = "macos"))
    }
}

impl Bindings {
    /// The defaults as macOS (`mac`) or any other system has them.
    fn defaults_for(mac: bool) -> Self {
        let combo = |key: &str| default_combo(key, mac);
        Self {
            play_pause: combo("KeyP"),
            next: combo("KeyN"),
            prev: combo("KeyB"),
            volume_up: combo("Equal"),
            volume_down: combo("Minus"),
            // None until it's set: a combination taken from every app on upgrade isn't asked for.
            recognize: String::new(),
            toggle_window: String::new(),
            switch_device: String::new(),
            seek_forward: String::new(),
            seek_back: String::new(),
            // The Mac app menu already has Settings… on ⌘,.
            open_settings: if mac { String::new() } else { "control+Comma".to_owned() },
            enabled: true,
            focused_only: false,
            off: Vec::new(),
        }
    }

    pub fn get(&self, cmd: Cmd) -> &str {
        match cmd {
            Cmd::TogglePlay => &self.play_pause,
            Cmd::Next => &self.next,
            Cmd::Prev => &self.prev,
            Cmd::VolumeUp => &self.volume_up,
            Cmd::VolumeDown => &self.volume_down,
            Cmd::Recognize => &self.recognize,
            Cmd::ToggleWindow => &self.toggle_window,
            Cmd::SwitchDevice => &self.switch_device,
            Cmd::SeekForward => &self.seek_forward,
            Cmd::SeekBack => &self.seek_back,
            Cmd::OpenSettings => &self.open_settings,
        }
    }

    pub fn set(&mut self, cmd: Cmd, combo: String) {
        let slot = match cmd {
            Cmd::TogglePlay => &mut self.play_pause,
            Cmd::Next => &mut self.next,
            Cmd::Prev => &mut self.prev,
            Cmd::VolumeUp => &mut self.volume_up,
            Cmd::VolumeDown => &mut self.volume_down,
            Cmd::Recognize => &mut self.recognize,
            Cmd::ToggleWindow => &mut self.toggle_window,
            Cmd::SwitchDevice => &mut self.switch_device,
            Cmd::SeekForward => &mut self.seek_forward,
            Cmd::SeekBack => &mut self.seek_back,
            Cmd::OpenSettings => &mut self.open_settings,
        };
        *slot = combo;
    }

    /// Its own switch, whatever the one for all of them says.
    pub fn is_on(&self, cmd: Cmd) -> bool {
        !self.off.contains(&cmd)
    }

    pub fn set_on(&mut self, cmd: Cmd, on: bool) {
        self.off.retain(|c| *c != cmd);
        if !on {
            self.off.push(cmd);
        }
    }

    /// The other command already on `hotkey`, if any.
    pub fn used_by(&self, hotkey: HotKey, except: Cmd) -> Option<Cmd> {
        Cmd::all().find(|c| *c != except && self.get(*c).parse::<HotKey>().is_ok_and(|h| h.id() == hotkey.id()))
    }

    /// The saved combinations, or the defaults when there's no readable file.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            log::warn!("ignoring unreadable {}: {e}", path.display());
            Self::default()
        })
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Beside it and renamed, so a crash can't leave half a file.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &path)
    }
}

/// Without Ctrl, Alt or the system key, a combination would take a plain key or a
/// capital letter away from every app.
pub fn safe_to_grab(mods: Modifiers) -> bool {
    mods.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META)
}

/// F13 to F24 type nothing, so they can be a shortcut on their own.
pub fn safe_alone(key: Code) -> bool {
    use Code::*;
    matches!(key, F13 | F14 | F15 | F16 | F17 | F18 | F19 | F20 | F21 | F22 | F23 | F24)
}

/// The keycaps for a saved combination (`["Alt", "Shift", "P"]`). One that doesn't
/// parse shows as it's written, so the file's mistake can be found.
pub fn keycaps(combo: &str) -> Vec<String> {
    if combo.is_empty() {
        return Vec::new();
    }
    let Ok(hotkey) = combo.parse::<HotKey>() else {
        return vec![combo.to_owned()];
    };
    let mac = cfg!(target_os = "macos");
    let meta = if mac { "Cmd" } else if cfg!(windows) { "Win" } else { "Super" };
    let mods = [
        (Modifiers::CONTROL, "Ctrl"),
        (Modifiers::ALT, if mac { "Option" } else { "Alt" }),
        (Modifiers::SHIFT, "Shift"),
        (Modifiers::META, meta),
    ];
    let mut caps: Vec<String> = mods.iter().filter(|(m, _)| hotkey.mods.contains(*m)).map(|(_, name)| (*name).to_owned()).collect();
    caps.push(key_name(hotkey.key));
    caps
}

fn key_name(key: Code) -> String {
    #[cfg(windows)]
    if let Some(symbol) = layout::symbol(key, layout::active()) {
        return symbol;
    }
    let symbol = match key {
        Code::Equal => "=",
        Code::Minus => "-",
        Code::Comma => ",",
        Code::Period => ".",
        Code::Semicolon => ";",
        Code::Slash => "/",
        Code::Backslash => "\\",
        Code::BracketLeft => "[",
        Code::BracketRight => "]",
        Code::Backquote => "`",
        Code::Quote => "'",
        Code::ArrowUp => "↑",
        Code::ArrowDown => "↓",
        Code::ArrowLeft => "←",
        Code::ArrowRight => "→",
        _ => "",
    };
    if !symbol.is_empty() {
        return symbol.to_owned();
    }
    let name = key.to_string();
    name.strip_prefix("Key").or_else(|| name.strip_prefix("Digit")).unwrap_or(&name).to_owned()
}

/// On Windows a shortcut is registered by virtual key, and which key has which one depends
/// on the keyboard layout: on Spanish (Latin America) the key right of 0 types `'` and has
/// the one `[` has on US. So keys are picked by the virtual key they have in the layout in
/// use, and punctuation is shown as that layout types it.
#[cfg(windows)]
pub mod layout {
    use global_hotkey::hotkey::Code;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, HKL, MAPVK_VK_TO_CHAR, MAPVK_VSC_TO_VK, MapVirtualKeyExW};

    /// What global-hotkey registers each punctuation code as (its virtual key).
    const OEM: [(Code, u32); 12] = [
        (Code::Semicolon, 0xBA),
        (Code::Equal, 0xBB),
        (Code::Comma, 0xBC),
        (Code::Minus, 0xBD),
        (Code::Period, 0xBE),
        (Code::Slash, 0xBF),
        (Code::Backquote, 0xC0),
        (Code::BracketLeft, 0xDB),
        (Code::Backslash, 0xDC),
        (Code::BracketRight, 0xDD),
        (Code::Quote, 0xDE),
        (Code::IntlBackslash, 0xE2),
    ];

    /// The layout in use for this thread's windows.
    pub fn active() -> HKL {
        unsafe { GetKeyboardLayout(0) }
    }

    /// The code that registers the key at `scan` (a set-1 scan code) under `hkl`. None
    /// for a key whose virtual key no code stands for (`VK_OEM_8`, the UK grave key).
    pub fn code_at(scan: u32, hkl: HKL) -> Option<Code> {
        let vk = unsafe { MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK, Some(hkl)) };
        match char::from_u32(vk)? {
            d @ '0'..='9' => format!("Digit{d}").parse().ok(),
            c @ 'A'..='Z' => format!("Key{c}").parse().ok(),
            _ => OEM.iter().find(|(_, v)| *v == vk).map(|(code, _)| *code),
        }
    }

    /// What the punctuation key `code` stands for types under `hkl`, without Shift.
    pub fn symbol(code: Code, hkl: HKL) -> Option<String> {
        let (_, vk) = OEM.iter().find(|(c, _)| *c == code)?;
        // A dead key (´ on Spanish) comes with the top bit set.
        let ch = char::from_u32(unsafe { MapVirtualKeyExW(*vk, MAPVK_VK_TO_CHAR, Some(hkl)) } & 0xFFFF)?;
        // Upper case unless that's more than one letter (ß, not SS).
        let upper: String = ch.to_uppercase().collect();
        (!ch.is_control()).then(|| if upper.chars().count() == 1 { upper } else { ch.to_string() })
    }
}

pub struct GlobalHotkeys {
    manager: GlobalHotKeyManager,
    events: Receiver<GlobalHotKeyEvent>,
    bound: Vec<(HotKey, Cmd)>,
    failed: Vec<Cmd>,
}

impl GlobalHotkeys {
    /// `wake` runs on every press: egui draws no frames on its own while the window is
    /// minimized or hidden, so nothing would read the press until it was shown again.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Result<Self, global_hotkey::Error> {
        let manager = GlobalHotKeyManager::new()?;
        let (tx, events) = unbounded();
        GlobalHotKeyEvent::set_event_handler(Some(move |event| {
            let _ = tx.send(event);
            wake();
        }));
        Ok(Self { manager, events, bound: Vec::new(), failed: Vec::new() })
    }

    /// Replaces what's registered with `bindings`; `away`, another app is in front with
    /// [`Bindings::focused_only`] on. Another app holding a combination is common: the
    /// others still register, and [`Self::failed`] says which didn't.
    pub fn register(&mut self, bindings: &Bindings, away: bool) {
        self.unregister_all();
        for cmd in Cmd::GLOBAL {
            if !wanted(bindings, cmd, away) {
                continue;
            }
            let combo = bindings.get(cmd);
            let result = combo.parse::<HotKey>().map_err(|e| e.to_string()).and_then(|hotkey| {
                self.manager.register(hotkey).map(|()| hotkey).map_err(|e| e.to_string())
            });
            match result {
                Ok(hotkey) => self.bound.push((hotkey, cmd)),
                Err(e) => {
                    log::warn!("could not register {combo} for {}: {e}", cmd.label());
                    self.failed.push(cmd);
                }
            }
        }
    }

    /// Lets go of every combination, and forgets presses not read yet.
    pub fn unregister_all(&mut self) {
        for (hotkey, _) in self.bound.drain(..) {
            if let Err(e) = self.manager.unregister(hotkey) {
                log::warn!("could not unregister {hotkey}: {e}");
            }
        }
        self.failed.clear();
        while self.events.try_recv().is_ok() {}
    }

    pub fn failed(&self, cmd: Cmd) -> bool {
        self.failed.contains(&cmd)
    }

    /// The commands pressed since the last call, oldest first.
    pub fn pressed(&self) -> Vec<Cmd> {
        self.events
            .try_iter()
            .filter(|e| e.state == HotKeyState::Pressed)
            .filter_map(|e| self.bound.iter().find(|(h, _)| h.id() == e.id).map(|(_, cmd)| *cmd))
            .collect()
    }
}

/// Whether `cmd` is to be registered: not when it's unset or switched off, nor while
/// `away`, apart from Show or hide the window.
fn wanted(bindings: &Bindings, cmd: Cmd, away: bool) -> bool {
    let set = !bindings.get(cmd).is_empty() && bindings.enabled && bindings.is_on(cmd);
    set && (!away || cmd == Cmd::ToggleWindow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_round_trip_through_disk() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-hotkeys-{}", std::process::id()));
        let mut bindings = Bindings::default();
        bindings.set(Cmd::Next, HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyJ).into_string());
        bindings.save(&dir).unwrap();
        assert_eq!(Bindings::load(&dir), bindings);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        assert_eq!(Bindings::load(Path::new("no-such-folder-for-ytm-rs")), Bindings::default());
    }

    #[test]
    fn a_partial_file_keeps_the_defaults_for_the_rest() {
        let bindings: Bindings = serde_json::from_str(r#"{ "next": "control+alt+KeyJ" }"#).unwrap();
        assert_eq!(bindings.get(Cmd::Next), "control+alt+KeyJ");
        assert_eq!(bindings.get(Cmd::Prev), Bindings::default().get(Cmd::Prev));
        assert_eq!(bindings.get(Cmd::OpenSettings), Bindings::default().get(Cmd::OpenSettings));
    }

    #[test]
    fn every_default_is_a_distinct_valid_combination() {
        let d = Bindings::default();
        // Recognize song, showing or hiding the window and seeking start unset.
        for cmd in [Cmd::Recognize, Cmd::ToggleWindow, Cmd::SeekForward, Cmd::SeekBack] {
            assert_eq!(d.get(cmd), "");
            assert!(keycaps(d.get(cmd)).is_empty());
        }
        for cmd in Cmd::all().filter(|c| !d.get(*c).is_empty()) {
            let hotkey: HotKey = d.get(cmd).parse().unwrap();
            assert!(safe_to_grab(hotkey.mods));
            assert_eq!(d.used_by(hotkey, cmd), None);
        }
    }

    #[test]
    fn mac_defaults_use_control_option() {
        assert_eq!(default_combo("Minus", true), "control+alt+Minus");
        assert_eq!(default_combo("Minus", false), "shift+alt+Minus");
        for (mac, mods) in [(true, Modifiers::CONTROL | Modifiers::ALT), (false, Modifiers::SHIFT | Modifiers::ALT)] {
            let d = Bindings::defaults_for(mac);
            for cmd in [Cmd::TogglePlay, Cmd::Next, Cmd::Prev, Cmd::VolumeUp, Cmd::VolumeDown] {
                let hotkey: HotKey = d.get(cmd).parse().unwrap();
                assert_eq!(hotkey.mods, mods, "{cmd:?}");
                // Option+Shift types characters on macOS, so no default there holds Shift.
                assert_eq!(hotkey.mods.contains(Modifiers::SHIFT), !mac, "{cmd:?}");
            }
            assert_eq!(d.get(Cmd::OpenSettings).is_empty(), mac);
        }
    }

    #[test]
    fn a_saved_combination_survives_its_own_string() {
        let hotkey = HotKey::new(Some(Modifiers::SHIFT | Modifiers::ALT), Code::Equal);
        assert_eq!(hotkey.into_string().parse::<HotKey>().unwrap().id(), hotkey.id());
    }

    #[test]
    fn used_by_finds_the_other_command_only() {
        let d = Bindings::default();
        let next: HotKey = d.get(Cmd::Next).parse().unwrap();
        assert_eq!(d.used_by(next, Cmd::Prev), Some(Cmd::Next));
        assert_eq!(d.used_by(next, Cmd::Next), None);
    }

    #[test]
    fn typing_keys_are_not_safe_to_grab() {
        assert!(!safe_to_grab(Modifiers::empty()));
        assert!(!safe_to_grab(Modifiers::SHIFT));
        assert!(safe_to_grab(Modifiers::SHIFT | Modifiers::ALT));
        assert!(safe_to_grab(Modifiers::CONTROL));
        assert!(safe_alone(Code::F13) && safe_alone(Code::F24));
        assert!(!safe_alone(Code::F12) && !safe_alone(Code::KeyP));
    }

    #[test]
    fn away_keeps_only_show_or_hide_the_window() {
        let mut b = Bindings { focused_only: true, ..Bindings::default() };
        b.set(Cmd::ToggleWindow, "shift+alt+KeyY".to_owned());
        assert!(Cmd::GLOBAL.iter().all(|&c| wanted(&b, c, false) == !b.get(c).is_empty()));
        let away: Vec<Cmd> = Cmd::GLOBAL.into_iter().filter(|&c| wanted(&b, c, true)).collect();
        assert_eq!(away, [Cmd::ToggleWindow]);
        // Unset or switched off, it isn't kept either.
        b.set_on(Cmd::ToggleWindow, false);
        assert!(!wanted(&b, Cmd::ToggleWindow, true));
        b.set_on(Cmd::ToggleWindow, true);
        b.enabled = false;
        assert!(Cmd::GLOBAL.iter().all(|&c| !wanted(&b, c, false) && !wanted(&b, c, true)));
        b.enabled = true;
        b.set(Cmd::ToggleWindow, String::new());
        assert!(!wanted(&b, Cmd::ToggleWindow, true));
    }

    #[test]
    fn switches_round_trip_and_an_old_file_has_them_on() {
        let old: Bindings = serde_json::from_str(r#"{ "next": "control+alt+KeyJ" }"#).unwrap();
        assert!(old.enabled && !old.focused_only && Cmd::all().all(|c| old.is_on(c)));
        let mut b = Bindings { enabled: false, focused_only: true, ..Bindings::default() };
        b.set_on(Cmd::Next, false);
        b.set_on(Cmd::Prev, false);
        b.set_on(Cmd::Prev, true);
        let back: Bindings = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(back, b);
        assert!(!back.is_on(Cmd::Next) && back.is_on(Cmd::Prev));
    }

    #[test]
    fn keycaps_read_like_the_keyboard() {
        let alt = if cfg!(target_os = "macos") { "Option" } else { "Alt" };
        assert_eq!(keycaps("shift+alt+KeyP"), [alt, "Shift", "P"]);
        assert_eq!(keycaps("control+Digit7"), ["Ctrl", "7"]);
        // On Windows that one reads as the layout in use has it (see `layout`).
        if !cfg!(windows) {
            assert_eq!(keycaps("alt+Equal"), [alt, "="]);
        }
        assert_eq!(keycaps("alt+F9"), [alt, "F9"]);
        assert_eq!(keycaps("F16"), ["F16"]);
        assert_eq!(keycaps("not a key"), ["not a key"]);
    }

    /// Picked by scan code on a few layouts, keys read and register as that layout has them:
    /// right of 0 on Spanish (Latin America) is `'` and `¿`, not US `-` and `=`; German keeps
    /// `ß` and has `<` beside left Shift; the French digit row stays digits. Ignored: it loads those layouts into this
    /// Windows session for a moment, each one unless it's there already.
    #[cfg(windows)]
    #[test]
    #[ignore = "loads keyboard layouts"]
    fn keys_follow_the_layout() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, KLF_NOTELLSHELL, LoadKeyboardLayoutW, UnloadKeyboardLayout};
        use windows::core::HSTRING;
        let mut had = [Default::default(); 64];
        let n = unsafe { GetKeyboardLayoutList(Some(&mut had)) } as usize;
        let had = &had[..n];
        let read = |id: &str, scans: &[u32]| {
            let hkl = unsafe { LoadKeyboardLayoutW(&HSTRING::from(id), KLF_NOTELLSHELL) }.unwrap();
            let keys: Vec<_> = scans.iter().map(|scan| layout::code_at(*scan, hkl).map(|code| (code, layout::symbol(code, hkl)))).collect();
            if !had.contains(&hkl) {
                unsafe { UnloadKeyboardLayout(hkl) }.expect("the layout loaded for the test stays loaded");
            }
            keys
        };
        let symbols = |keys: &[Option<(Code, Option<String>)>]| keys.iter().map(|k| k.as_ref().and_then(|(_, s)| s.clone())).collect::<Vec<_>>();
        let latam = read("0000080A", &[0x0C, 0x0D]);
        assert_eq!(symbols(&latam), [Some("'".to_owned()), Some("¿".to_owned())]);
        assert!(latam.iter().all(|k| !matches!(k, Some((Code::Minus | Code::Equal, _)))), "{latam:?}");
        let german = read("00000407", &[0x0C, 0x56]);
        assert_eq!(symbols(&german), [Some("ß".to_owned()), Some("<".to_owned())]);
        assert!(matches!(german[1], Some((Code::IntlBackslash, _))), "{german:?}");
        let french = read("0000040C", &[0x05, 0x10]);
        assert_eq!(french.iter().map(|k| k.as_ref().map(|(code, _)| *code)).collect::<Vec<_>>(), [Some(Code::Digit4), Some(Code::KeyA)]);
    }
}
