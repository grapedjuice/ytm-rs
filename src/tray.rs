//! System tray icon, shown while "Close to tray" is on.
//!
//! On Windows and macOS the icon is created on the UI thread (it owns the platform
//! message window), so the app creates and drops it from `logic`. Clicks arrive on
//! that thread's loop; they are queued here and the UI is woken to handle them.
//!
//! On Linux the icon is a StatusNotifierItem (ksni) on D-Bus. A thread of its own makes
//! it, changes it and takes it away, so a slow bus can't hold up the UI. The desktop may
//! have no tray, or get one later: `visible` says whether the icon has one to be in.
//!
//! The menu shows the song and has play/pause, next and previous, which do what the
//! media keys do, and Recognize song. On Linux and macOS scrolling over the icon sets the volume.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// A left click on the icon: shows or hides the window, or plays/pauses if the setting says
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

/// How far a notch of the wheel over the icon moves the volume, in percent (Settings › Sound).
#[cfg(not(windows))]
pub static VOLUME_STEP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How soon a second click makes a double-click: the system's on Windows, macOS's default there.
pub fn double_click_time() -> std::time::Duration {
    #[cfg(windows)]
    // SAFETY: no arguments; it only reads a setting.
    return std::time::Duration::from_millis(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }.into());
    #[cfg(not(windows))]
    std::time::Duration::from_millis(500)
}

/// How wide the icon is made, in px: what the taskbar shows (16 at 100%, 24 at 150%), so Windows
/// doesn't shrink a larger one and blur it.
#[cfg(windows)]
fn icon_size() -> u32 {
    use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SM_CXSMICON};
    // SAFETY: plain lookups; the taskbar's window is only asked for its DPI, which is 0 if it's gone.
    let px = unsafe {
        // No taskbar yet (signing in): the system's DPI.
        let dpi = FindWindowW(windows::core::w!("Shell_TrayWnd"), None).map_or(0, |h| GetDpiForWindow(h));
        GetSystemMetricsForDpi(SM_CXSMICON, if dpi == 0 { GetDpiForSystem() } else { dpi })
    };
    px.max(16) as u32
}

#[cfg(not(windows))]
fn icon_size() -> u32 {
    32
}

/// The tray can't work on this system (Linux: the desktop has none, or there's no D-Bus):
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
    /// Hears scrolls over the icon until dropped.
    #[cfg(target_os = "macos")]
    _scroll: Option<scroll::Monitor>,
    #[cfg(not(target_os = "linux"))]
    icon: Icon,
    /// Changes for the icon's thread to make. Dropped, the thread takes the icon away.
    #[cfg(target_os = "linux")]
    changes: std::sync::mpsc::Sender<Change>,
    /// Whether the desktop has a tray now.
    #[cfg(target_os = "linux")]
    online: std::sync::Arc<AtomicBool>,
    /// What the "Show"/"Hide" item says now: true for "Hide".
    shown: bool,
    /// The song the menu and tooltip show now, and whether it says "Pause".
    now: Now,
}

impl Tray {
    /// `wake` is called (from the UI thread's message loop / tray thread) after each click.
    /// `turn` (Linux and macOS) moves the volume by that much as the scroll comes, on Linux on
    /// the tray's own thread: a hidden window's next frame can be a second away.
    /// `wait` (Linux): with no tray yet, keep the icon ready for when there is one, as at
    /// sign-in, where the app can start before the desktop's tray does. Without it that's
    /// `Unsupported`.
    #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
    pub fn new(icon: &crate::appicon::Variant, wait: bool, wake: impl Fn() + Send + Sync + Clone + 'static, turn: impl Fn(f32) + Send + Sync + 'static) -> anyhow::Result<Self> {
        let size = icon_size();
        let png = icon.rgba(size).ok_or_else(|| anyhow::anyhow!("icon doesn't decode"))?;
        log::debug!("tray icon: {} at {size} px", icon.id);
        #[cfg(not(target_os = "linux"))]
        {
            let icon = build(png, wake)?;
            Ok(Self {
                #[cfg(target_os = "macos")]
                _scroll: icon.status_item().and_then(|item| scroll::Monitor::new(item, turn)),
                icon,
                shown: false,
                now: Now::default(),
            })
        }
        #[cfg(target_os = "linux")]
        {
            use std::sync::mpsc::{RecvTimeoutError, channel};
            // ksni only says when the tray goes and comes back, so it's there until it says not.
            let online = std::sync::Arc::new(AtomicBool::new(true));
            let tray = LinuxTray::new(png, online.clone(), wake, turn);
            let (changes, to_make) = channel::<Change>();
            let (tx, made) = channel();
            std::thread::Builder::new().name("tray".into()).spawn(move || {
                use ksni::blocking::TrayMethods;
                // A Flatpak may not own the icon's usual D-Bus name: the sandbox refuses it,
                // and the tray takes the connection's own name as well.
                let handle = match tray.disable_dbus_name(crate::update::flatpak()).assume_sni_available(wait).spawn() {
                    Ok(handle) => handle,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                let _ = tx.send(Ok(()));
                // Ends when the `Tray` is dropped: at once if `new` had already given up.
                for change in to_make {
                    handle.update(change);
                }
                handle.shutdown().wait();
            })?;
            match made.recv_timeout(std::time::Duration::from_secs(5)) {
                Ok(Ok(())) => Ok(Self { changes, online, shown: false, now: Now::default() }),
                Ok(Err(e)) => Err(failed(e, wait)),
                Err(RecvTimeoutError::Timeout) => Err(anyhow::anyhow!("D-Bus didn't take the icon within 5 s")),
                Err(RecvTimeoutError::Disconnected) => Err(anyhow::anyhow!("making the icon panicked")),
            }
        }
    }

    /// Whether there's an icon to bring the window back with. On Linux there isn't while
    /// the desktop has no tray (not started yet, turned off or restarting).
    pub fn visible(&self) -> bool {
        #[cfg(not(target_os = "linux"))]
        return true;
        #[cfg(target_os = "linux")]
        self.online.load(Ordering::Relaxed)
    }

    /// Say "Hide Aeri" while the window is on screen, else "Show Aeri".
    pub fn set_shown(&mut self, shown: bool) {
        if shown == self.shown {
            return;
        }
        self.shown = shown;
        #[cfg(not(target_os = "linux"))]
        self.icon.set_shown(shown);
        #[cfg(target_os = "linux")]
        let _ = self.changes.send(Box::new(move |t| t.shown = shown));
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
        let _ = self.changes.send(Box::new(move |t| t.set_now(now)));
    }
}

#[cfg(target_os = "linux")]
type Change = Box<dyn FnOnce(&mut LinuxTray) + Send>;

/// Why there's no icon. Someone turning the setting on is told it can't work here; with
/// `wait` it was on already, and one launch without D-Bus shouldn't turn it off.
#[cfg(target_os = "linux")]
fn failed(e: ksni::Error, wait: bool) -> anyhow::Error {
    if wait {
        return e.into();
    }
    log::warn!("tray: {e}");
    Unsupported(crate::tr!("settings-tray-no-host").to_owned()).into()
}

/// The song for a tooltip that may read it as markup. Only one with a "<" is escaped:
/// KDE shows the rest as plain text, where "&amp;" would stay "&amp;".
#[cfg(target_os = "linux")]
fn tooltip_song(song: &str) -> String {
    if !song.contains('<') {
        return song.to_owned();
    }
    song.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// "Aeri", with the song under it, on Windows and macOS. Windows cuts a tooltip off at
/// 127 characters (UTF-16 ones), so a long one ends in "…" there instead.
#[cfg(any(not(target_os = "linux"), test))]
fn tooltip(song: Option<&str>) -> String {
    let Some(song) = song else { return "Aeri".to_owned() };
    cut(&format!("Aeri\n{song}"), 127, |g| g.encode_utf16().count())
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

/// Add a small, opaque play/pause badge without changing the selected app icon underneath it.
/// The badge is drawn into the bitmap so Windows, macOS and Linux show the same state.
fn state_badge(mut image: image::RgbaImage, playing: bool) -> image::RgbaImage {
    let side = image.width().min(image.height());
    if side < 8 {
        return image;
    }
    let cx = image.width() as f32 * 0.76;
    let cy = image.height() as f32 * 0.76;
    let radius = side as f32 * 0.235;
    let blend = |dst: &mut image::Rgba<u8>, src: [u8; 4]| {
        let sa = src[3] as f32 / 255.0;
        let da = dst[3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a == 0.0 {
            *dst = image::Rgba([0, 0, 0, 0]);
            return;
        }
        for i in 0..3 {
            dst[i] = (((src[i] as f32 * sa) + (dst[i] as f32 * da * (1.0 - sa))) / out_a).round() as u8;
        }
        dst[3] = (out_a * 255.0).round() as u8;
    };
    for y in 0..image.height() {
        for x in 0..image.width() {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= radius * radius {
                blend(image.get_pixel_mut(x, y), [20, 20, 20, 235]);
            }
        }
    }
    // Kept well inside the disc, so a dark ring shows around the glyph.
    let half_h = side as f32 * 0.14;
    let top = (cy - half_h).round().max(0.0) as u32;
    let bottom = (cy + half_h).round().min(image.height() as f32) as u32;
    if playing {
        // Whole pixels, so both bars come out the same width at every size.
        let bar = (side as f32 * 0.09).round().max(1.0) as u32;
        let gap = (side as f32 * 0.105).round().max(1.0) as u32;
        let left = (cx - (2 * bar + gap) as f32 / 2.0).round().max(0.0) as u32;
        for bar_left in [left, left + bar + gap] {
            for y in top..bottom {
                for x in bar_left..(bar_left + bar).min(image.width()) {
                    blend(image.get_pixel_mut(x, y), [255, 255, 255, 255]);
                }
            }
        }
    } else {
        // Sits a little right of centre, where a play triangle looks centred.
        let left = (cx - side as f32 * 0.09).round().max(0.0) as u32;
        let length = side as f32 * 0.27;
        let mid = (top + bottom) as f32 / 2.0;
        let half = (bottom - top) as f32 / 2.0;
        for y in top..bottom {
            let fy = (y as f32 + 0.5 - mid).abs();
            let to = left + (length * (1.0 - fy / half)).round() as u32;
            for x in left..to.min(image.width()) {
                blend(image.get_pixel_mut(x, y), [255, 255, 255, 255]);
            }
        }
    }
    image
}

fn tray_image(image: image::RgbaImage, now: &Now) -> image::RgbaImage {
    if now.song.is_some() {
        state_badge(image, now.playing)
    } else {
        image
    }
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

    use super::{Cmd, Now, interact, menu_song, push, tooltip, tray_image};

    /// The icon and the menu items that change.
    pub struct Icon {
        icon: TrayIcon,
        png: image::RgbaImage,
        song: MenuItem,
        play: MenuItem,
        next: MenuItem,
        prev: MenuItem,
        toggle: MenuItem,
    }

    impl Icon {
        #[cfg(target_os = "macos")]
        pub fn status_item(&self) -> Option<objc2::rc::Retained<objc2_app_kit::NSStatusItem>> {
            self.icon.ns_status_item()
        }

        pub fn set_shown(&self, shown: bool) {
            self.toggle.set_text(if shown { crate::tr!("window-tray-hide") } else { crate::tr!("window-tray-show") });
        }

        pub fn set_now(&self, now: &Now) {
            let (w, h) = self.png.dimensions();
            match tray_icon::Icon::from_rgba(tray_image(self.png.clone(), now).into_raw(), w, h) {
                Ok(icon) => {
                    if let Err(e) = self.icon.set_icon(Some(icon)) {
                        log::warn!("tray: couldn't update play/pause badge: {e}");
                    }
                }
                Err(e) => log::warn!("tray: couldn't build play/pause badge: {e}"),
            }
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
            .with_icon(tray_icon::Icon::from_rgba(png.clone().into_raw(), w, h)?)
            .with_tooltip("Aeri")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        Ok(Icon { icon, png, song, play, next, prev, toggle })
    }
}

#[cfg(not(target_os = "linux"))]
use desktop::{Icon, build};

/// Scrolls over the menu bar icon, which `tray_icon` doesn't pass on.
#[cfg(target_os = "macos")]
mod scroll {
    use std::ptr::NonNull;
    use std::sync::atomic::Ordering;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventPhase, NSStatusItem};

    /// How far two fingers move for a notch, in points.
    const SWIPE_NOTCH: f64 = 20.0;

    pub struct Monitor(Retained<AnyObject>);

    impl Monitor {
        /// `turn` moves the volume by that much, on the UI thread as the scroll comes.
        pub fn new(item: Retained<NSStatusItem>, turn: impl Fn(f32) + 'static) -> Option<Self> {
            let mtm = MainThreadMarker::new()?;
            let heard = block2::RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
                // SAFETY: AppKit lends the event for the call.
                let e = unsafe { event.as_ref() };
                let icon = item.button(mtm).and_then(|b| b.window()).map(|w| w.windowNumber());
                // What's left of a swipe once the fingers are off doesn't count, so it can't run on.
                if icon == Some(e.windowNumber()) && e.momentumPhase() == NSEventPhase::None {
                    let up = notches(e.scrollingDeltaY(), e.hasPreciseScrollingDeltas(), e.isDirectionInvertedFromDevice());
                    if up != 0.0 {
                        turn(up * super::VOLUME_STEP.load(Ordering::Relaxed) as f32 / 100.0);
                    }
                }
                event.as_ptr()
            });
            // SAFETY: the block returns the event it was given.
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::ScrollWheel, &heard) }.map(Self)
        }
    }

    impl Drop for Monitor {
        fn drop(&mut self) {
            // SAFETY: what adding the monitor gave back.
            unsafe { NSEvent::removeMonitor(&self.0) };
        }
    }

    /// How many notches up a scroll is. Up is louder whichever way the system scrolls
    /// (`inverted` is natural scrolling). A wheel's delta grows with its speed, so an event of
    /// it is one notch; a touchpad's (`precise`) is a distance.
    pub fn notches(delta: f64, precise: bool, inverted: bool) -> f32 {
        let up = if inverted { -delta } else { delta };
        if precise {
            (up / SWIPE_NOTCH) as f32
        } else if up == 0.0 {
            0.0
        } else {
            up.signum() as f32
        }
    }
}

#[cfg(target_os = "linux")]
struct LinuxTray {
    icon: ksni::Icon,
    png: image::RgbaImage,
    shown: bool,
    now: Now,
    online: std::sync::Arc<AtomicBool>,
    wake: Box<dyn Fn() + Send + Sync>,
    turn: Box<dyn Fn(f32) + Send + Sync>,
    wheel: Wheel,
}

/// Reads the desktop's scrolls over the icon.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Wheel {
    /// Whether they are Qt's (see `notches`).
    qt: bool,
    /// When the last one came, and when the last one that counted did.
    last: Option<(std::time::Instant, std::time::Instant)>,
}

#[cfg(target_os = "linux")]
impl Wheel {
    /// Scrolls closer together than this are a touchpad's: it sends one a frame, and a wheel
    /// turned by hand is slower.
    const SWIPE: std::time::Duration = std::time::Duration::from_millis(30);
    /// How often a swipe counts as a notch.
    const SWIPE_NOTCH: std::time::Duration = std::time::Duration::from_millis(150);

    /// How many notches up a scroll at `now` is. Desktops don't agree on it: the Qt ones
    /// (KDE, LXQt) pass on Qt's 120 a notch, up positive, and a touchpad's or a fine wheel's
    /// share of that; the others (Waybar, Sway, GNOME's extension) 1 a notch, up negative.
    /// `qt` starts as what the desktop is, and a delta too large for the others settles it.
    ///
    /// GNOME's extension rounds a touchpad's slightest move up to a whole notch, dozens a
    /// swipe, so outside Qt a swipe counts one now and then.
    fn notches(&mut self, delta: i32, now: std::time::Instant) -> f32 {
        self.qt |= delta.unsigned_abs() >= 15;
        if self.qt {
            return delta as f32 / 120.0;
        }
        // The extension rounds a slight move down to 0: part of the swipe, but not its notch.
        if delta == 0 {
            self.last = self.last.map(|(_, counted)| (now, counted));
            return 0.0;
        }
        let up = -(delta as f32);
        let Some((came, counted)) = self.last else {
            self.last = Some((now, now));
            return up;
        };
        let swipe = now.duration_since(came) < Self::SWIPE;
        if swipe && now.duration_since(counted) < Self::SWIPE_NOTCH {
            self.last = Some((now, counted));
            return 0.0;
        }
        self.last = Some((now, now));
        if swipe { up.clamp(-1.0, 1.0) } else { up }
    }
}

#[cfg(target_os = "linux")]
impl LinuxTray {
    fn new(
        png: image::RgbaImage,
        online: std::sync::Arc<AtomicBool>,
        wake: impl Fn() + Send + Sync + 'static,
        turn: impl Fn(f32) + Send + Sync + 'static,
    ) -> Self {
        let (width, height) = png.dimensions();
        // ksni expects ARGB32 in network byte order.
        let mut argb = Vec::with_capacity((width * height * 4) as usize);
        for p in png.pixels() {
            let [r, g, b, a] = p.0;
            argb.extend_from_slice(&[a, r, g, b]);
        }
        Self {
            icon: ksni::Icon { width: width as i32, height: height as i32, data: argb },
            png,
            shown: false,
            now: Now::default(),
            online,
            wake: Box::new(wake),
            turn: Box::new(turn),
            wheel: Wheel {
                qt: std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|d| d == "KDE" || d == "LXQt")),
                last: None,
            },
        }
    }

    fn push(&self, cmd: Cmd) {
        push(cmd, &self.wake);
    }

    fn set_now(&mut self, now: Now) {
        self.now = now.clone();
        let image = tray_image(self.png.clone(), &now);
        self.icon.data.clear();
        for p in image.pixels() {
            let [r, g, b, a] = p.0;
            self.icon.data.extend_from_slice(&[a, r, g, b]);
        }
    }
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "ytm-rs".to_owned()
    }

    fn title(&self) -> String {
        "Aeri".to_owned()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "Aeri".to_owned(),
            description: self.now.song.as_deref().map(tooltip_song).unwrap_or_default(),
            ..Default::default()
        }
    }

    fn watcher_online(&self) {
        log::info!("tray: the desktop has one now");
        self.online.store(true, Ordering::Relaxed);
        (self.wake)();
    }

    /// True: keep the icon ready for when the tray is (back) there.
    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        log::info!("tray: the desktop has none now ({reason:?})");
        self.online.store(false, Ordering::Relaxed);
        (self.wake)();
        true
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.push(Cmd::Click);
    }

    fn scroll(&mut self, delta: i32, orientation: ksni::Orientation) {
        if orientation == ksni::Orientation::Vertical {
            (self.turn)(self.wheel.notches(delta, std::time::Instant::now()) * VOLUME_STEP.load(Ordering::Relaxed) as f32 / 100.0);
        }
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
        assert_eq!(tooltip(None), "Aeri");
        assert_eq!(tooltip(Some("Song — Artist")), "Aeri\nSong — Artist");
        // Just fits under the name and its line break: left as it is.
        let fits = "a".repeat(127 - 5);
        assert_eq!(tooltip(Some(&fits)), format!("Aeri\n{fits}"));
        assert_eq!(tooltip(Some(&"a".repeat(200))), format!("Aeri\n{}…", "a".repeat(121)));
        // Cut between characters, never inside one (an emoji is two UTF-16 ones).
        let emoji = tooltip(Some(&"😀".repeat(100)));
        assert_eq!(emoji, format!("Aeri\n{}…", "😀".repeat(60)));
        assert!(emoji.encode_utf16().count() <= 127);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn no_tray_turns_the_setting_off_only_when_it_was_just_turned_on() {
        assert!(failed(ksni::Error::WontShow, false).downcast_ref::<Unsupported>().is_some());
        assert!(failed(ksni::Error::WontShow, true).downcast_ref::<Unsupported>().is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_icon_follows_the_desktops_tray() {
        use ksni::Tray as _;
        let online = std::sync::Arc::new(AtomicBool::new(true));
        let tray = LinuxTray::new(image::RgbaImage::new(1, 1), online.clone(), || {}, |_| {});
        // Stays ready for the tray to come back.
        assert!(tray.watcher_offline(ksni::OfflineReason::No));
        assert!(!online.load(Ordering::Relaxed));
        tray.watcher_online();
        assert!(online.load(Ordering::Relaxed));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_tooltip_has_the_name_once_and_the_song_as_written() {
        use ksni::Tray as _;
        let mut tray = LinuxTray::new(image::RgbaImage::new(1, 1), Default::default(), || {}, |_| {});
        assert_eq!((tray.tool_tip().title.as_str(), tray.tool_tip().description.as_str()), ("Aeri", ""));
        tray.now.song = Some("This & That — Artist".to_owned());
        assert_eq!(tray.tool_tip().description, "This & That — Artist");
        tray.now.song = Some("<b>This</b> & That — Artist".to_owned());
        assert_eq!(tray.tool_tip().description, "&lt;b&gt;This&lt;/b&gt; &amp; That — Artist");
    }

    /// What `deltas`, that many ms apart, come to in notches up.
    #[cfg(target_os = "linux")]
    fn turned(qt: bool, apart: u64, deltas: &[i32]) -> Vec<f32> {
        let mut wheel = Wheel { qt, last: None };
        let start = std::time::Instant::now();
        let at = |i: usize| start + std::time::Duration::from_millis(apart * i as u64);
        deltas.iter().enumerate().map(|(i, d)| wheel.notches(*d, at(i))).collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_notch_over_the_icon_is_one_whichever_way_the_desktop_counts() {
        // Waybar and Sway: up is -1, and two notches can come as one.
        assert_eq!(turned(false, 40, &[-1, 1, -2]), [1.0, -1.0, 2.0]);
        // KDE: up is 120, a touchpad's part of it a part of a notch, however fast they come.
        assert_eq!(turned(true, 8, &[120, -120, 12]), [1.0, -1.0, 0.1]);
        // A Qt panel on another desktop is known by its first notch.
        assert_eq!(turned(false, 8, &[120, 12]), [1.0, 0.1]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_light_swipe_over_the_icon_is_a_few_notches_and_a_wheel_keeps_all_of_its() {
        let sum = |apart, delta| turned(false, apart, &[delta; 20]).iter().sum::<f32>();
        // GNOME's extension sends a whole notch for each frame of a swipe.
        assert_eq!(sum(16, -1), 2.0);
        assert_eq!(sum(8, -1), 2.0);
        // A quicker swipe's are larger, and only its first is taken as sent.
        assert_eq!(sum(16, -3), 4.0);
        // A wheel turned briskly.
        assert_eq!(sum(40, -1), 20.0);
        assert_eq!(sum(40, 1), -20.0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_swipe_down_over_the_icon_counts_though_its_slight_moves_come_as_0() {
        let sum = |apart, deltas: &[i32]| turned(false, apart, deltas).iter().sum::<f32>();
        // A quick one, slight at both ends.
        let quick = [0, 0, 1, 1, 1, 1, 1, 1, 0, 0];
        assert_eq!(sum(8, &quick), -1.0);
        assert_eq!(sum(16, &quick), -1.0);
        // The 0s in a longer one don't stop it from counting on, nor make a wheel of it.
        let long = [&[0, 0][..], &[1, 0].repeat(14), &[0]].concat();
        assert_eq!(sum(8, &long), -2.0);
        assert_eq!(sum(8, &[0; 20]), 0.0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_notch_over_the_icon_is_a_step_of_the_volume_and_sideways_none() {
        use ksni::{Orientation, Tray as _};
        let turned = std::sync::Arc::new(Mutex::new(Vec::new()));
        let t = turned.clone();
        let mut tray = LinuxTray::new(image::RgbaImage::new(1, 1), Default::default(), || {}, move |by| t.lock().unwrap().push(by));
        VOLUME_STEP.store(5, Ordering::Relaxed);
        tray.scroll(120, Orientation::Horizontal);
        tray.scroll(120, Orientation::Vertical);
        assert_eq!(*turned.lock().unwrap(), [0.05]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn up_over_the_icon_is_louder_for_a_wheel_and_a_swipe() {
        use super::scroll::notches;
        // A fast wheel sends a larger delta, and is still a notch an event.
        assert_eq!([0.1, 7.0, -3.0, 0.0].map(|d| notches(d, false, false)), [1.0, 1.0, -1.0, 0.0]);
        assert_eq!([10.0, -40.0].map(|d| notches(d, true, false)), [0.5, -2.0]);
        // Natural scrolling turns the deltas around, not what the hand does.
        assert_eq!(notches(-1.0, false, true), 1.0);
        assert_eq!(notches(-20.0, true, true), 1.0);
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

    #[test]
    fn state_badge_has_separate_pause_bars_and_a_pointed_play_triangle() {
        let base = image::RgbaImage::from_pixel(32, 32, image::Rgba([0, 120, 80, 255]));
        let paused = state_badge(base.clone(), true);
        let play = state_badge(base, false);
        let white = |image: &image::RgbaImage, x, y| image.get_pixel(x, y).0 == [255, 255, 255, 255];

        // The gap between the bars remains the dark badge at the glyph's centre.
        assert!(!white(&paused, 24, 24));
        assert!(white(&paused, 21, 24));
        assert!(white(&paused, 27, 24));

        // The play glyph keeps a straight left edge and narrows only on the right.
        assert!(white(&play, 21, 20));
        assert!(white(&play, 21, 24));
        assert!(!white(&play, 20, 24));
        assert!(!white(&play, 26, 22));
        assert_eq!(paused.dimensions(), play.dimensions());

        // Both glyphs stay inside the dark disc at the tray's sizes.
        for side in [16, 24, 32] {
            let base = image::RgbaImage::from_pixel(side, side, image::Rgba([0, 120, 80, 255]));
            let (centre, radius) = (side as f32 * 0.76, side as f32 * 0.235);
            for playing in [true, false] {
                let badge = state_badge(base.clone(), playing);
                let mut drawn = 0;
                for (x, y, _) in badge.enumerate_pixels().filter(|(x, y, _)| white(&badge, *x, *y)) {
                    let (dx, dy) = (x as f32 + 0.5 - centre, y as f32 + 0.5 - centre);
                    assert!(dx * dx + dy * dy <= radius * radius, "{side} px, playing {playing}: ({x}, {y}) is outside the disc");
                    drawn += 1;
                }
                assert!(drawn > 0);
            }
        }
    }

    #[test]
    fn tray_badge_is_hidden_without_a_loaded_song() {
        let base = image::RgbaImage::from_pixel(32, 32, image::Rgba([0, 120, 80, 255]));
        assert_eq!(tray_image(base.clone(), &Now::default()), base);
        assert_ne!(tray_image(base, &Now { song: Some("Song".to_owned()), playing: false }), image::RgbaImage::from_pixel(32, 32, image::Rgba([0, 120, 80, 255])));
    }
}
