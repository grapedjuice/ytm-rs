//! System tray icon, shown while "Close to tray" is on.
//!
//! On Windows and macOS the icon is created on the UI thread (it owns the platform
//! message window), so the app creates and drops it from `logic`. Clicks arrive on
//! that thread's loop; they are queued here and the UI is woken to handle them.
//!
//! On Linux the icon is a StatusNotifierItem (ksni) on its own D-Bus service thread;
//! the app creates and drops it from `logic`.
//!
//! The menu shows the song and has play/pause, next and previous, which do what the
//! media keys do, and Recognize song.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// A left click on the icon: brings the window back, or plays/pauses if the setting says
    /// so. A double-click is two of these (on Windows, its own event between them is ignored).
    Click,
    /// The menu's "Show"/"Hide" item: whichever it says.
    Toggle,
    PlayPause,
    Next,
    Prev,
    Recognize,
    Quit,
}

static PENDING: Mutex<Vec<Cmd>> = Mutex::new(Vec::new());
static INTERACTING: AtomicBool = AtomicBool::new(false);

/// How soon a second click makes a double-click: the system's on Windows, macOS's default there.
pub fn double_click_time() -> std::time::Duration {
    #[cfg(windows)]
    // SAFETY: no arguments; it only reads a setting.
    return std::time::Duration::from_millis(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }.into());
    #[cfg(not(windows))]
    std::time::Duration::from_millis(500)
}

/// The tray can't work on this system (no StatusNotifier host, or D-Bus won't start):
/// the setting turns itself off and says why under it.
#[derive(Debug)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub struct Unsupported(pub String);

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unsupported {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Now {
    /// "Title — Artist", or None when nothing's playing.
    song: Option<String>,
    playing: bool,
}

pub struct Tray {
    #[cfg(not(target_os = "linux"))]
    icon: Icon,
    #[cfg(target_os = "linux")]
    handle: ksni::Handle<LinuxTray>,
    /// What the "Show"/"Hide" item says now: true for "Hide".
    shown: bool,
    /// The song the menu and tooltip show now, and whether it says "Pause".
    now: Now,
}

impl Tray {
    /// `wake` is called (from the UI thread's message loop / tray thread) after each click.
    pub fn new(icon: &crate::appicon::Variant, wake: impl Fn() + Send + Sync + Clone + 'static) -> anyhow::Result<Self> {
        let png = icon.rgba(32).ok_or_else(|| anyhow::anyhow!("icon doesn't decode"))?;
        #[cfg(not(target_os = "linux"))]
        return Ok(Self { icon: build(png, wake)?, shown: false, now: Now::default() });
        #[cfg(target_os = "linux")]
        {
            let tray = LinuxTray::new(png, wake);
            let service = ksni::TrayService::new(tray);
            let handle = service.handle();
            service.spawn();
            Ok(Self { handle, shown: false, now: Now::default() })
        }
    }

    /// Say "Hide YT Music" while the window is on screen, else "Show YT Music".
    pub fn set_shown(&mut self, shown: bool) {
        if shown == self.shown {
            return;
        }
        self.shown = shown;
        #[cfg(not(target_os = "linux"))]
        self.icon.set_shown(shown);
        #[cfg(target_os = "linux")]
        self.handle.update(|t| t.shown = shown);
    }

    /// The song (title and artists) in the menu and the tooltip, and "Pause" while it plays.
    pub fn set_now(&mut self, song: Option<(&str, &str)>, playing: bool) {
        let song = song.map(|(title, artist)| if artist.is_empty() { title.to_owned() } else { format!("{title} — {artist}") });
        let now = Now { song, playing };
        if now == self.now {
            return;
        }
        self.now = now.clone();
        #[cfg(not(target_os = "linux"))]
        self.icon.set_now(&now);
        #[cfg(target_os = "linux")]
        self.handle.update(|t| t.now = now);
    }
}

#[cfg(target_os = "linux")]
impl Drop for Tray {
    fn drop(&mut self) {
        self.handle.shutdown();
    }
}

/// "YT Music", with the song under it. Windows cuts a tooltip off at 127 characters
/// (UTF-16 ones), so a long one ends in "…" there instead.
fn tooltip(song: Option<&str>) -> String {
    let Some(song) = song else { return "YT Music".to_owned() };
    cut(&format!("YT Music\n{song}"), 127, |g| g.encode_utf16().count())
}

/// The song line at the top of the menu. The menu is as wide as its widest item, so a
/// long title would stretch it across the screen; past 60 letters it ends in "…".
fn menu_song(song: &str) -> String {
    cut(song, 60, |_| 1)
}

/// `s`, or as much of it as fits in `max` with a "…" after, where `len` measures each
/// letter. It's cut between letters as a reader sees them (an accent or an emoji made
/// of several characters stays whole).
fn cut(s: &str, max: usize, len: impl Fn(&str) -> usize) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    if s.graphemes(true).map(&len).sum::<usize>() <= max {
        return s.to_owned();
    }
    let mut out = String::new();
    let mut used = len("…");
    for g in s.graphemes(true) {
        used += len(g);
        if used > max {
            break;
        }
        out.push_str(g);
    }
    // No space before the "…".
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

fn push(cmd: Cmd, wake: &impl Fn()) {
    INTERACTING.store(true, Ordering::Relaxed);
    PENDING.lock().unwrap().push(cmd);
    wake();
}

#[cfg(not(target_os = "linux"))]
fn interact(wake: &impl Fn()) {
    INTERACTING.store(true, Ordering::Relaxed);
    wake();
}

/// Clicks since the last call.
pub fn take() -> Vec<Cmd> {
    std::mem::take(&mut *PENDING.lock().unwrap())
}

/// The UI may be losing focus because a tray icon or menu is being used.
pub fn interacting() -> bool {
    INTERACTING.load(Ordering::Relaxed)
}

/// The frame that saw the tray interaction has now handled focus and tray commands.
pub fn finish_interaction() {
    INTERACTING.store(false, Ordering::Relaxed);
}

#[cfg(not(target_os = "linux"))]
mod desktop {
    use std::sync::Once;

    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    use super::{Cmd, Now, interact, menu_song, push, tooltip};

    /// The icon and the menu items that change.
    pub struct Icon {
        icon: TrayIcon,
        song: MenuItem,
        play: MenuItem,
        next: MenuItem,
        prev: MenuItem,
        toggle: MenuItem,
    }

    impl Icon {
        pub fn set_shown(&self, shown: bool) {
            self.toggle.set_text(if shown { crate::tr!("window-tray-hide") } else { crate::tr!("window-tray-show") });
        }

        pub fn set_now(&self, now: &Now) {
            self.song.set_text(now.song.as_deref().map_or_else(|| crate::tr!("player-nothing-playing").to_owned(), menu_song));
            self.play.set_text(if now.playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
            // Nothing to play, skip or go back to.
            for item in [&self.play, &self.next, &self.prev] {
                item.set_enabled(now.song.is_some());
            }
            let _ = self.icon.set_tooltip(Some(tooltip(now.song.as_deref())));
        }
    }

    pub fn build(png: image::RgbaImage, wake: impl Fn() + Send + Sync + Clone + 'static) -> anyhow::Result<Icon> {
        // The handlers are process-wide and can only be set once.
        static HANDLERS: Once = Once::new();
        HANDLERS.call_once(|| {
            let w = wake.clone();
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                match e {
                    TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
                        push(Cmd::Click, &w);
                    }
                    TrayIconEvent::Click { .. } | TrayIconEvent::DoubleClick { .. } => interact(&w),
                    _ => {}
                }
            }));
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| match e.id.as_ref() {
                "play" => push(Cmd::PlayPause, &wake),
                "next" => push(Cmd::Next, &wake),
                "prev" => push(Cmd::Prev, &wake),
                "recognize" => push(Cmd::Recognize, &wake),
                "toggle" => push(Cmd::Toggle, &wake),
                "quit" => push(Cmd::Quit, &wake),
                _ => {}
            }));
        });

        let song = MenuItem::with_id("song", crate::tr!("player-nothing-playing"), false, None);
        let play = MenuItem::with_id("play", crate::tr!("ui-play"), false, None);
        let next = MenuItem::with_id("next", crate::tr!("ui-next"), false, None);
        let prev = MenuItem::with_id("prev", crate::tr!("ui-previous"), false, None);
        let toggle = MenuItem::with_id("toggle", crate::tr!("window-tray-show"), true, None);
        let menu = Menu::with_items(&[
            &song,
            &play,
            &next,
            &prev,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("recognize", crate::tr!("recognize-song"), true, None),
            &toggle,
            &MenuItem::with_id("quit", crate::tr!("window-quit"), true, None),
        ])?;
        let (w, h) = png.dimensions();
        let icon = TrayIconBuilder::new()
            .with_icon(tray_icon::Icon::from_rgba(png.into_raw(), w, h)?)
            .with_tooltip("YT Music")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        Ok(Icon { icon, song, play, next, prev, toggle })
    }
}

#[cfg(not(target_os = "linux"))]
use desktop::{Icon, build};

#[cfg(target_os = "linux")]
struct LinuxTray {
    icon: ksni::Icon,
    shown: bool,
    now: Now,
    wake: Box<dyn Fn() + Send + Sync>,
}

#[cfg(target_os = "linux")]
impl LinuxTray {
    fn new(png: image::RgbaImage, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (width, height) = png.dimensions();
        // ksni expects ARGB32 in network byte order.
        let mut argb = Vec::with_capacity((width * height * 4) as usize);
        for p in png.pixels() {
            let [r, g, b, a] = p.0;
            argb.extend_from_slice(&[a, r, g, b]);
        }
        Self {
            icon: ksni::Icon { width: width as i32, height: height as i32, data: argb },
            shown: false,
            now: Now::default(),
            wake: Box::new(wake),
        }
    }

    fn push(&self, cmd: Cmd) {
        push(cmd, &self.wake);
    }
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "ytm-rs".to_owned()
    }

    fn title(&self) -> String {
        "YT Music".to_owned()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let description = tooltip(self.now.song.as_deref());
        ksni::ToolTip {
            title: "YT Music".to_owned(),
            description,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.push(Cmd::Click);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let has_song = self.now.song.is_some();
        let song_label = self.now.song.as_deref().map_or_else(|| crate::tr!("player-nothing-playing").to_owned(), menu_song);
        let play_label = if self.now.playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") }.to_owned();
        let toggle_label = if self.shown { crate::tr!("window-tray-hide") } else { crate::tr!("window-tray-show") }.to_owned();

        vec![
            StandardItem {
                label: song_label,
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: play_label,
                enabled: has_song,
                activate: Box::new(|t: &mut Self| t.push(Cmd::PlayPause)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: crate::tr!("ui-next").to_owned(),
                enabled: has_song,
                activate: Box::new(|t: &mut Self| t.push(Cmd::Next)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: crate::tr!("ui-previous").to_owned(),
                enabled: has_song,
                activate: Box::new(|t: &mut Self| t.push(Cmd::Prev)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: crate::tr!("recognize-song").to_owned(),
                activate: Box::new(|t: &mut Self| t.push(Cmd::Recognize)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: toggle_label,
                activate: Box::new(|t: &mut Self| t.push(Cmd::Toggle)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: crate::tr!("window-quit").to_owned(),
                activate: Box::new(|t: &mut Self| t.push(Cmd::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_fits_windows() {
        assert_eq!(tooltip(None), "YT Music");
        assert_eq!(tooltip(Some("Song — Artist")), "YT Music\nSong — Artist");
        // Just fits: left as it is.
        let fits = "a".repeat(127 - 9);
        assert_eq!(tooltip(Some(&fits)), format!("YT Music\n{fits}"));
        assert_eq!(tooltip(Some(&"a".repeat(200))), format!("YT Music\n{}…", "a".repeat(117)));
        // Cut between characters, never inside one (an emoji is two UTF-16 ones).
        let emoji = tooltip(Some(&"😀".repeat(100)));
        assert_eq!(emoji, format!("YT Music\n{}…", "😀".repeat(58)));
        assert!(emoji.encode_utf16().count() <= 127);
    }

    #[test]
    fn menu_song_stays_narrow() {
        assert_eq!(menu_song("Song — Artist"), "Song — Artist");
        let fits = "a".repeat(60);
        assert_eq!(menu_song(&fits), fits);
        assert_eq!(menu_song(&"a".repeat(200)), format!("{}…", "a".repeat(59)));
        // An emoji made of several characters, and a letter with its accent apart, stay whole.
        let family = "👨‍👩‍👧";
        assert_eq!(menu_song(&family.repeat(100)), format!("{}…", family.repeat(59)));
        let e = "e\u{301}";
        assert_eq!(menu_song(&e.repeat(100)), format!("{}…", e.repeat(59)));
        // No space left hanging before the "…".
        assert_eq!(menu_song(&format!("{} b{}", "a".repeat(58), "c".repeat(50))), format!("{}…", "a".repeat(58)));
    }
}
