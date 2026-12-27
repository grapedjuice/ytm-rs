//! Settings › Appearance › App icon: alternative icons for the window, the tray and the Start menu,
//! desktop and pinned taskbar shortcuts that launch this exe. The exe's own embedded
//! icon (Explorer's file view) stays the classic one. On Linux, the app's menu entry
//! (its .desktop file), where the desktop takes the icon from. On macOS, the `.app`
//! bundle's custom icon, which the Dock shows once the app quits.
//!
//! The choice lives in `<data dir>/app_icon` as plain text, so `main` can read it
//! before the window opens.

use std::path::{Path, PathBuf};

pub struct Variant {
    pub id: &'static str,
    /// Its name in the app's language; looked up when shown, once the language is picked.
    label: fn() -> &'static str,
    /// An ICO with entries from 16 to 256 px. Those up to 48 px are plain bitmaps with a mask
    /// and the larger ones PNGs: on some PCs the taskbar showed the small sizes with black
    /// patches, and a plain bitmap is the form every reader of icons handles.
    ico: &'static [u8],
    /// A 128 px square of it filled to the edges, for a badge cut to a circle (Discord's
    /// card): the website serves the same file, at [`Variant::badge_url`].
    pub badge: &'static [u8],
}

macro_rules! variant {
    ($id:literal, $label:expr) => {
        Variant { id: $id, label: $label, ico: include_bytes!(concat!("../assets/icon/variants/", $id, ".ico")), badge: include_bytes!(concat!("../site/badge/", $id, ".png")) }
    };
}

pub const CLASSIC: &str = "classic";

pub static ALL: &[Variant] = &[
    Variant { id: CLASSIC, label: || crate::tr!("settings-app-icon-classic"), ico: include_bytes!("../assets/icon/icon.ico"), badge: include_bytes!("../site/badge/classic.png") },
    variant!("official", || "YT Music"),
    variant!("smilering", || crate::tr!("settings-app-icon-smile-ring")),
    variant!("gear", || crate::tr!("settings-app-icon-rust-gear")),
    variant!("wave", || crate::tr!("settings-app-icon-waveform")),
    variant!("vinyl", || crate::tr!("settings-app-icon-record")),
    variant!("lyrics", || crate::tr!("settings-app-icon-lit-line")),
    variant!("duet", || crate::tr!("settings-app-icon-duet")),
    variant!("kawarp", || crate::tr!("settings-app-icon-warp")),
    variant!("fluent", || "Fluent"),
];

/// Where the website serves the icons' badges (`site/badge`).
const BADGE_BASE: &str = "https://aerimusic.app/badge/";
/// Discord keeps its copy of a picture by address: raise this whenever a file in
/// `site/badge` changes.
const BADGE_VERSION: u32 = 2;

pub fn get(id: &str) -> &'static Variant {
    ALL.iter().find(|v| v.id == id).unwrap_or(&ALL[0])
}

impl Variant {
    pub fn name(&self) -> &'static str {
        (self.label)()
    }

    pub fn badge_url(&self) -> String {
        format!("{BADGE_BASE}{}.png?v={BADGE_VERSION}", self.id)
    }

    /// The icon whose badge is at `url`.
    pub fn by_badge_url(url: &str) -> Option<&'static Self> {
        ALL.iter().find(|v| v.badge_url() == url)
    }

    /// The smallest entry at least `size` px wide (else the largest), as it is in the ICO:
    /// a bitmap up to 48 px, a PNG above.
    pub fn entry(&self, size: u32) -> &'static [u8] {
        self.pick(size).1
    }

    /// How wide [`Variant::entry`] is, in px.
    pub fn entry_width(&self, size: u32) -> u32 {
        self.pick(size).0
    }

    fn pick(&self, size: u32) -> (u32, &'static [u8]) {
        let entries = ico_entries(self.ico);
        entries
            .iter()
            .filter(|(w, _)| *w >= size)
            .min_by_key(|(w, _)| *w)
            .or_else(|| entries.iter().max_by_key(|(w, _)| *w))
            .map_or((0, &[][..]), |e| *e)
    }

    /// The 256 px entry, which is a PNG.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn png(&self) -> &'static [u8] {
        self.entry(ICON_CANVAS)
    }

    /// The pixels of [`Variant::entry`], at the entry's own size.
    pub fn pixels(&self, size: u32) -> Option<image::RgbaImage> {
        let entry = self.entry(size);
        if entry.starts_with(PNG) {
            return Some(image::load_from_memory(entry).ok()?.into_rgba8());
        }
        // A bitmap: a 40-byte header, then rows of BGRA from the bottom up (the mask after
        // them only repeats where alpha is 0).
        let w = u32::from_le_bytes(entry.get(4..8)?.try_into().ok()?);
        let rows = entry.get(40..40 + (w * w * 4) as usize)?;
        Some(image::RgbaImage::from_fn(w, w, |x, y| {
            let i = (((w - 1 - y) * w + x) * 4) as usize;
            image::Rgba([rows[i + 2], rows[i + 1], rows[i], rows[i + 3]])
        }))
    }

    /// Pixels at `size` px, for the window and tray icons.
    pub fn rgba(&self, size: u32) -> Option<image::RgbaImage> {
        let img = self.pixels(size)?;
        if img.width() == size {
            return Some(img);
        }
        let mut img = image::imageops::resize(&img, size, size, image::imageops::FilterType::Lanczos3);
        // Resizing overshoots next to sharp edges, down to the 0 the red icons keep out of
        // green and blue (see `the_red_icons_have_no_zero_green_or_blue`).
        for p in img.pixels_mut() {
            p[1] = p[1].max(1);
            p[2] = p[2].max(1);
        }
        Some(img)
    }

    /// The window icon at its full size. On macOS the Dock fits the whole canvas into its tile,
    /// so the artwork is shrunk to match the icons around it.
    pub fn icon_data(&self) -> Option<egui::IconData> {
        let img = self.rgba(ICON_CANVAS)?;
        let img = if cfg!(target_os = "macos") { inset(&img, self.dock_body()) } else { img };
        Some(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
    }

    /// Side, in px of the 256 px canvas, of the square the artwork is shrunk to for the Dock.
    fn dock_body(&self) -> u32 {
        if self.id == CLASSIC { CLASSIC_BODY } else { DOCK_BODY }
    }
}

const ICON_CANVAS: u32 = 256;
/// How a PNG entry starts.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Apple's icon grid puts the body at about 80% of the canvas (824 of 1024 px); the other icons
/// are full-bleed squares, so they shrink to this.
const DOCK_BODY: u32 = 208;
/// The classic icon's ghost is already padded inside its canvas (about 242 px of 256 wide), so it
/// shrinks by 0.85 to land at the same visible width as the others.
const CLASSIC_BODY: u32 = 218;

/// `img` shrunk to `body` px square and centered on a transparent canvas of its own size.
fn inset(img: &image::RgbaImage, body: u32) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let small = image::imageops::resize(img, body, body, image::imageops::FilterType::Lanczos3);
    let mut canvas = image::RgbaImage::new(w, h);
    image::imageops::replace(&mut canvas, &small, i64::from((w - body) / 2), i64::from((h - body) / 2));
    canvas
}

/// (width, bytes) of each entry. A width byte of 0 means 256.
fn ico_entries(ico: &'static [u8]) -> Vec<(u32, &'static [u8])> {
    let u16_at = |i: usize| ico.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |i: usize| ico.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let n = u16_at(4).unwrap_or(0);
    (0..n)
        .filter_map(|i| {
            let e = 6 + 16 * i;
            let w = match *ico.get(e)? {
                0 => 256,
                w => w as u32,
            };
            let (len, off) = (u32_at(e + 8)?, u32_at(e + 12)?);
            Some((w, ico.get(off..off + len)?))
        })
        .collect()
}

pub fn load(data_dir: &Path) -> &'static str {
    let id = std::fs::read_to_string(data_dir.join("app_icon")).unwrap_or_default();
    get(id.trim()).id
}

pub fn save(data_dir: &Path, id: &str) {
    if let Err(e) = std::fs::write(data_dir.join("app_icon"), id) {
        log::warn!("couldn't save the app icon choice: {e}");
    }
}

/// Show `v` on the window: its title bar (small icon) and taskbar button (big icon).
/// egui's icon command only sets the small one, so the taskbar kept the old icon.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn set_window_icon(v: &Variant) {
    #[cfg(windows)]
    window::set(v);
}

/// The main window's handle, from `main`.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn set_hwnd(hwnd: *mut std::ffi::c_void) {
    #[cfg(windows)]
    let _ = window::WINDOW.set(hwnd as usize);
}

#[cfg(windows)]
mod window {
    use std::sync::{Mutex, OnceLock};

    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
    };

    use super::Variant;

    pub static WINDOW: OnceLock<usize> = OnceLock::new();
    /// The icons set last (as raw handles), destroyed once replaced.
    static OURS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    pub fn set(v: &Variant) {
        let Some(&h) = WINDOW.get() else { return };
        let hwnd = HWND(h as *mut _);
        let mut made = Vec::new();
        // SAFETY: the handle is the app's own window; each icon is created here and
        // destroyed only after the window has switched away from it.
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
                let px = GetSystemMetricsForDpi(metric, dpi).max(16);
                match CreateIconFromResourceEx(v.entry(px as u32), true, 0x0003_0000, px, px, LR_DEFAULTCOLOR) {
                    Ok(icon) => {
                        SendMessageW(hwnd, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(icon.0 as isize)));
                        made.push(icon.0 as usize);
                    }
                    Err(e) => log::warn!("app icon {}: {e}", v.id),
                }
            }
            for old in std::mem::replace(&mut *OURS.lock().unwrap(), made) {
                let _ = DestroyIcon(HICON(old as *mut _));
            }
        }
    }
}

/// Whether the last look at the shortcuts found one on the all-users desktop that
/// launches this exe and can't take the chosen icon, for Settings to say so.
pub fn desktop_shortcut_stuck() -> bool {
    DESKTOP_STUCK.load(std::sync::atomic::Ordering::Relaxed)
}

static DESKTOP_STUCK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Point every shortcut to this exe at the chosen icon, in the background.
pub fn sync_shortcuts(id: &'static str, data_dir: &Path) {
    spawn_sync(id, data_dir, false);
}

/// [`sync_shortcuts`] at launch: updates reinstall the shortcuts, with the icon of whoever
/// ran the installer. On Linux they leave install.sh's menu entry as it was, so this brings
/// it up to date. On macOS nothing changes Classic's behind the app's back.
pub fn sync_shortcuts_at_launch(id: &'static str, data_dir: &Path) {
    if cfg!(any(windows, target_os = "linux")) || id != CLASSIC {
        spawn_sync(id, data_dir, true);
    }
}

#[cfg_attr(not(any(windows, target_os = "linux")), allow(unused_variables))]
fn spawn_sync(id: &'static str, data_dir: &Path, launch: bool) {
    let data_dir = data_dir.to_owned();
    std::thread::Builder::new()
        .name("app-icon".into())
        .spawn(move || {
            #[cfg(any(windows, target_os = "linux"))]
            let result = shortcuts::sync(get(id), &data_dir, launch);
            #[cfg(not(any(windows, target_os = "linux")))]
            let result = shortcuts::sync(get(id), &data_dir);
            match result {
                Ok(0) => log::debug!("app icon {id}: shortcuts already up to date"),
                Ok(n) => log::info!("app icon {id}: updated {n} shortcut(s)"),
                Err(e) => log::warn!("app icon {id}: couldn't update shortcuts: {e:#}"),
            }
        })
        .ok();
}

/// The shortcuts' icon file. The installer puts the icons in `icons` beside the exe, where
/// every user can read them, and gives the shortcuts it makes the chosen one, so an update
/// keeps it: that one when it's there. Else (a portable copy) one next to the settings.
#[cfg_attr(not(windows), allow(dead_code))]
fn icon_file(v: &Variant, exe: &Path, data_dir: &Path) -> anyhow::Result<PathBuf> {
    let installed = exe.with_file_name("icons").join(format!("{}.ico", v.id));
    if std::fs::read(&installed).ok().as_deref() == Some(v.ico) {
        return Ok(installed);
    }
    let dir = data_dir.join("icons");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.ico", v.id));
    if std::fs::read(&path).ok().as_deref() != Some(v.ico) {
        std::fs::write(&path, v.ico)?;
    }
    Ok(path)
}

#[cfg(windows)]
mod shortcuts {
    use std::path::{Path, PathBuf};

    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::{
        FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop, IShellLinkW, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM,
        SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify, SHGetKnownFolderPath, ShellLink,
    };
    use windows::core::{GUID, HSTRING, Interface, PCWSTR};

    use super::Variant;

    /// How many shortcuts were changed.
    pub fn sync(v: &Variant, data_dir: &Path, launch: bool) -> anyhow::Result<usize> {
        let exe = std::env::current_exe()?;
        let icon = if v.id == super::CLASSIC { exe.clone() } else { super::icon_file(v, &exe, data_dir)? };
        // SAFETY: COM on this thread only, for the shell link objects below.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        let public_desktop = known_folder(&FOLDERID_PublicDesktop);
        let start_menus = known_folder(&FOLDERID_Programs).zip(known_folder(&FOLDERID_CommonPrograms));
        let mut changed = Vec::new();
        // Classic at launch: the installer's shortcuts are Classic unless an all-users
        // install gave them another user's icon. Then this user needs a Start menu copy of
        // their own, and only then a look at the rest, so most launches only read the
        // all-users Start menu and desktop shortcuts.
        let only_all_users = launch && v.id == super::CLASSIC;
        if only_all_users {
            if let Some((user, common)) = &start_menus {
                per_user_copies(user, common, &exe, &icon, &mut changed);
            }
            if changed.is_empty() {
                let mut desktop = Vec::new();
                if let Some(d) = &public_desktop {
                    collect(d, 2, &mut desktop);
                }
                let stuck = update_all(desktop, v, &exe, &icon, public_desktop.as_deref(), &mut changed);
                super::DESKTOP_STUCK.store(stuck, std::sync::atomic::Ordering::Relaxed);
            }
        }
        if !only_all_users || !changed.is_empty() {
            let stuck = update_all(shortcut_files(), v, &exe, &icon, public_desktop.as_deref(), &mut changed);
            super::DESKTOP_STUCK.store(stuck, std::sync::atomic::Ordering::Relaxed);
            if let Some((user, common)) = &start_menus {
                per_user_copies(user, common, &exe, &icon, &mut changed);
            }
        }
        changed.sort();
        changed.dedup();
        if !changed.is_empty() {
            // SAFETY: plain notifications; the path strings outlive the calls.
            unsafe {
                for lnk in &changed {
                    let p = HSTRING::from(lnk.as_os_str());
                    SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(p.as_ptr().cast()), None);
                }
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
            }
        }
        Ok(changed.len())
    }

    /// [`update`] each of `lnks`. Whether one on the all-users desktop couldn't change.
    fn update_all(lnks: Vec<PathBuf>, v: &Variant, exe: &Path, icon: &Path, public_desktop: Option<&Path>, changed: &mut Vec<PathBuf>) -> bool {
        let mut desktop_stuck = false;
        for lnk in lnks {
            match update(&lnk, exe, icon) {
                Ok(Update::Changed) => changed.push(lnk),
                Ok(Update::None) => {}
                // All-users shortcuts need admin rights; the rest still change.
                Ok(Update::Stuck(e)) => {
                    log::info!("app icon {}: couldn't change {} (an all-users shortcut needs admin rights): {e}", v.id, lnk.display());
                    desktop_stuck |= public_desktop.is_some_and(|d| lnk.starts_with(d));
                }
                Err(e) => log::debug!("{}: {e}", lnk.display()),
            }
        }
        desktop_stuck
    }

    enum Update {
        /// Not a shortcut to this exe, or one that shows the icon already.
        None,
        Changed,
        /// A shortcut to this exe that couldn't be written.
        Stuck(windows::core::Error),
    }

    /// Set `lnk`'s icon if it launches `exe` and doesn't show `icon` yet.
    fn update(lnk: &Path, exe: &Path, icon: &Path) -> anyhow::Result<Update> {
        let (link, file) = open(lnk)?;
        if !launches(&link, exe)? || shows(&link, exe, icon)? {
            return Ok(Update::None);
        }
        // SAFETY: COM calls on objects this function owns.
        let saved = unsafe { link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0).and_then(|()| file.Save(PCWSTR::null(), true)) };
        Ok(saved.map_or_else(Update::Stuck, |()| Update::Changed))
    }

    /// Without admin rights an all-users Start menu shortcut can't change, and Windows
    /// shows its icon on the taskbar over the window's. A shortcut at the same place in
    /// the user's own Start menu takes its place, so give that one the icon, and remove
    /// it again once the all-users one shows the right icon. With an all-users install
    /// that's the icon of whoever ran the installer, so a Classic user gets a copy too.
    /// Only a copy this made ([`COPY_MARK`], the all-users one's arguments) changes or
    /// goes; one the user made there, or a per-user install's, is left as it is. Copies from
    /// before the app was renamed go too ([`remove_old_copies`]).
    fn per_user_copies(user: &Path, common: &Path, exe: &Path, icon: &Path, changed: &mut Vec<PathBuf>) {
        let mut shared = Vec::new();
        collect(common, 2, &mut shared);
        for lnk in shared {
            let Ok(rel) = lnk.strip_prefix(common) else { continue };
            let own = user.join(rel);
            let mut app_args = None;
            let result = open(&lnk).and_then(|(link, file)| {
                if !launches(&link, exe)? {
                    return Ok(false);
                }
                let args = &*app_args.insert(arguments(&link)?);
                if own.exists() && !is_copy(&own, exe, args)? {
                    return Ok(false);
                }
                if shows(&link, exe, icon)? {
                    return remove_copy(&own);
                }
                if own.exists() {
                    return Ok(matches!(update(&own, exe, icon)?, Update::Changed));
                }
                if let Some(dir) = own.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                // SAFETY: COM calls on objects this closure owns.
                unsafe {
                    link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)?;
                    link.SetDescription(&HSTRING::from(COPY_MARK))?;
                    file.Save(&HSTRING::from(own.as_os_str()), true)?;
                }
                Ok(true)
            });
            match result {
                Ok(made) => {
                    if let Some(args) = app_args
                        && let Err(e) = remove_old_copies(user, common, &own, exe, &args, changed)
                    {
                        log::warn!("app icon: removing the shortcut by the app's old name: {e:#}");
                    }
                    if made {
                        changed.push(own);
                    }
                }
                Err(e) => log::warn!("app icon: no shortcut of your own for {}: {e:#}", lnk.display()),
            }
        }
    }

    /// Remove the copies [`per_user_copies`] made of the all-users shortcut when it still had
    /// the app's old name: the installer has replaced that one, so they'd stay as a second
    /// entry. In its folder then, or beside `own`, where one ends up after going back to a
    /// version from before the rename.
    fn remove_old_copies(user: &Path, common: &Path, own: &Path, exe: &Path, args: &str, changed: &mut Vec<PathBuf>) -> anyhow::Result<()> {
        for old in [user.join(OLD_NAME).join(OLD_LNK), own.with_file_name(OLD_LNK)] {
            let replaced = old.strip_prefix(user).is_ok_and(|rel| !common.join(rel).exists());
            if replaced && old.exists() && is_copy(&old, exe, args)? && remove_copy(&old)? {
                changed.push(old);
            }
        }
        Ok(())
    }

    /// The Start menu folder and shortcut from before the app was renamed.
    const OLD_NAME: &str = "ytm-rs";
    const OLD_LNK: &str = "ytm-rs.lnk";

    /// The comment on the Start menu copies [`per_user_copies`] makes, so it knows its own.
    const COPY_MARK: &str = "ytm-rs (a copy for this user's app icon)";

    /// Whether `own` is a copy [`per_user_copies`] made of a shortcut with `args`. Older
    /// versions left no mark: theirs have no comment and one of the app's icons, from an
    /// `icons` folder.
    fn is_copy(own: &Path, exe: &Path, args: &str) -> anyhow::Result<bool> {
        let (link, _) = open(own)?;
        if !launches(&link, exe)? || arguments(&link)? != args {
            return Ok(false);
        }
        let mut buf = [0u16; 1024];
        // SAFETY: the buffer outlives the call, which is told its length.
        unsafe { link.GetDescription(&mut buf)? };
        let description = from_wide(&buf);
        if description.as_os_str() == COPY_MARK {
            return Ok(true);
        }
        let mut index = 0;
        // SAFETY: as above.
        unsafe { link.GetIconLocation(&mut buf, &mut index)? };
        let icon = from_wide(&buf);
        let app_icon = icon.parent().and_then(Path::file_name).is_some_and(|d| d == "icons")
            && icon.extension().is_some_and(|x| x == "ico")
            && icon.file_stem().and_then(|s| s.to_str()).is_some_and(|id| super::ALL.iter().any(|v| v.id == id));
        Ok(description.as_os_str().is_empty() && index == 0 && app_icon)
    }

    fn arguments(link: &IShellLinkW) -> anyhow::Result<String> {
        let mut buf = [0u16; 1024];
        // SAFETY: the buffer outlives the call, which is told its length.
        unsafe { link.GetArguments(&mut buf)? };
        Ok(from_wide(&buf).to_string_lossy().into_owned())
    }

    /// Remove our copy, if there is one, and its folder if that leaves it empty.
    fn remove_copy(own: &Path) -> anyhow::Result<bool> {
        if !own.exists() {
            return Ok(false);
        }
        std::fs::remove_file(own)?;
        if let Some(dir) = own.parent() {
            let _ = std::fs::remove_dir(dir);
        }
        Ok(true)
    }

    fn open(lnk: &Path) -> anyhow::Result<(IShellLinkW, IPersistFile)> {
        // SAFETY: COM calls on an object this function creates.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ)?;
            Ok((link, file))
        }
    }

    fn launches(link: &IShellLinkW, exe: &Path) -> anyhow::Result<bool> {
        let mut buf = [0u16; 1024];
        // SAFETY: the buffer outlives the call, which is told its length.
        unsafe { link.GetPath(&mut buf, std::ptr::null_mut(), 0)? };
        Ok(same_file(&from_wide(&buf), exe))
    }

    fn shows(link: &IShellLinkW, exe: &Path, icon: &Path) -> anyhow::Result<bool> {
        let (mut buf, mut index) = ([0u16; 1024], 0);
        // SAFETY: the buffer outlives the call, which is told its length.
        unsafe { link.GetIconLocation(&mut buf, &mut index)? };
        let current = from_wide(&buf);
        // No icon of its own means the exe's, which is the classic one.
        let showing = if current.as_os_str().is_empty() { exe.to_owned() } else { current };
        Ok(same_file(&showing, icon) && index == 0)
    }

    fn shortcut_files() -> Vec<PathBuf> {
        let mut dirs: Vec<(PathBuf, usize)> = [FOLDERID_Programs, FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_PublicDesktop]
            .iter()
            .filter_map(known_folder)
            .map(|d| (d, 2))
            .collect();
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let pinned = PathBuf::from(appdata).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned");
            dirs.push((pinned.join("TaskBar"), 1));
            dirs.push((pinned.join("StartMenu"), 1));
        }
        // Dev hook: YTM_SHORTCUT_DIR also looks for shortcuts in that folder, so tests
        // can check this without touching real shortcuts.
        if let Some(d) = std::env::var_os("YTM_SHORTCUT_DIR") {
            dirs.push((PathBuf::from(d), 1));
        }
        let mut out = Vec::new();
        for (dir, depth) in dirs {
            collect(&dir, depth, &mut out);
        }
        out
    }

    fn collect(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth > 1 {
                    collect(&p, depth - 1, out);
                }
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                out.push(p);
            }
        }
    }

    fn known_folder(id: &GUID) -> Option<PathBuf> {
        // SAFETY: the returned string is copied, then freed with CoTaskMemFree.
        unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let path = PathBuf::from(p.to_string().ok()?);
            CoTaskMemFree(Some(p.0 as *const _));
            Some(path)
        }
    }

    fn from_wide(buf: &[u16]) -> PathBuf {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        PathBuf::from(String::from_utf16_lossy(&buf[..n]))
    }

    fn same_file(a: &Path, b: &Path) -> bool {
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
        canon(a).to_string_lossy().eq_ignore_ascii_case(&canon(b).to_string_lossy())
    }

    #[cfg(test)]
    mod tests {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

        use super::*;

        fn make_link(lnk: &Path, target: &Path) {
            make_link_showing(lnk, target, None);
        }

        fn make_link_showing(lnk: &Path, target: &Path, icon: Option<&Path>) {
            make_link_with(lnk, target, icon, None, None);
        }

        fn make_link_with(lnk: &Path, target: &Path, icon: Option<&Path>, args: Option<&str>, description: Option<&str>) {
            std::fs::create_dir_all(lnk.parent().unwrap()).unwrap();
            // SAFETY: COM on this test's thread, on an object it owns.
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.SetPath(&HSTRING::from(target.as_os_str())).unwrap();
                if let Some(icon) = icon {
                    link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0).unwrap();
                }
                if let Some(args) = args {
                    link.SetArguments(&HSTRING::from(args)).unwrap();
                }
                if let Some(description) = description {
                    link.SetDescription(&HSTRING::from(description)).unwrap();
                }
                link.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(lnk.as_os_str()), true).unwrap();
            }
        }

        fn shows_icon(lnk: &Path, exe: &Path, icon: &Path) -> bool {
            let (link, _) = open(lnk).unwrap();
            launches(&link, exe).unwrap() && shows(&link, exe, icon).unwrap()
        }

        fn scratch(name: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("ytm-appicon-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        #[test]
        fn a_stuck_all_users_shortcut_gets_a_copy_until_classic_is_back() {
            let dir = scratch("copy");
            let (user, common) = (dir.join("user"), dir.join("common"));
            let (exe, icon) = (std::env::current_exe().unwrap(), dir.join("wave.ico"));
            std::fs::write(&icon, b"icon").unwrap();
            let shared = common.join("ytm-rs").join("ytm-rs.lnk");
            let own = user.join("ytm-rs").join("ytm-rs.lnk");
            make_link(&shared, &exe);

            let mut changed = Vec::new();
            per_user_copies(&user, &common, &exe, &icon, &mut changed);
            assert_eq!(changed, std::slice::from_ref(&own));
            let (link, _) = open(&own).unwrap();
            assert!(launches(&link, &exe).unwrap() && shows(&link, &exe, &icon).unwrap());

            // Run again: nothing more to do.
            changed.clear();
            per_user_copies(&user, &common, &exe, &icon, &mut changed);
            assert!(changed.is_empty());

            // Classic: the all-users shortcut is right again, so the copy goes.
            per_user_copies(&user, &common, &exe, &exe, &mut changed);
            assert_eq!(changed, std::slice::from_ref(&own));
            assert!(!own.exists() && !own.parent().unwrap().exists());
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn a_classic_user_gets_a_copy_when_the_all_users_shortcut_has_another_icon() {
            let dir = scratch("classic");
            let (user, common) = (dir.join("user"), dir.join("common"));
            let (exe, wave) = (std::env::current_exe().unwrap(), dir.join("wave.ico"));
            std::fs::write(&wave, b"icon").unwrap();
            let shared = common.join("ytm-rs").join("ytm-rs.lnk");
            let own = user.join("ytm-rs").join("ytm-rs.lnk");
            // Installed for all users by someone who picked another icon.
            make_link_showing(&shared, &exe, Some(&wave));

            let mut changed = Vec::new();
            per_user_copies(&user, &common, &exe, &exe, &mut changed);
            assert_eq!(changed, std::slice::from_ref(&own));
            assert!(shows_icon(&own, &exe, &exe) && shows_icon(&shared, &exe, &wave));

            // Run again: nothing more to do.
            changed.clear();
            per_user_copies(&user, &common, &exe, &exe, &mut changed);
            assert!(changed.is_empty() && own.exists());

            // A copy left with another icon gets Classic back.
            make_link_with(&own, &exe, Some(&wave), None, Some(COPY_MARK));
            per_user_copies(&user, &common, &exe, &exe, &mut changed);
            assert_eq!(changed, std::slice::from_ref(&own));
            assert!(shows_icon(&own, &exe, &exe));

            // Reinstalled by a Classic user: both are Classic, so the copy goes.
            changed.clear();
            make_link(&shared, &exe);
            per_user_copies(&user, &common, &exe, &exe, &mut changed);
            assert_eq!(changed, std::slice::from_ref(&own));
            assert!(!own.exists() && !own.parent().unwrap().exists());
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn a_shortcut_the_user_made_in_their_start_menu_is_left_alone() {
            let dir = scratch("mine");
            let (user, common) = (dir.join("user"), dir.join("common"));
            let (exe, wave) = (std::env::current_exe().unwrap(), dir.join("wave.ico"));
            std::fs::write(&wave, b"icon").unwrap();
            let shared = common.join("ytm-rs").join("ytm-rs.lnk");
            let own = user.join("ytm-rs").join("ytm-rs.lnk");
            let made = [(Some("--flag"), None), (None, Some("My player")), (None, None), (Some("--flag"), Some(COPY_MARK))];
            for (args, description) in made {
                make_link_with(&own, &exe, Some(&wave), args, description);
                let before = std::fs::read(&own).unwrap();
                // The all-users shortcut already shows the icon (Classic), and shows another.
                for shared_icon in [None, Some(wave.as_path())] {
                    make_link_showing(&shared, &exe, shared_icon);
                    let mut changed = Vec::new();
                    per_user_copies(&user, &common, &exe, &exe, &mut changed);
                    assert!(changed.is_empty(), "{args:?} {description:?} {shared_icon:?}");
                    assert_eq!(std::fs::read(&own).unwrap(), before, "{args:?} {description:?} {shared_icon:?}");
                }
            }

            // An older version's copy, without the mark, still goes once it's not needed.
            let old_icon = dir.join("data").join("icons").join("wave.ico");
            std::fs::create_dir_all(old_icon.parent().unwrap()).unwrap();
            std::fs::write(&old_icon, b"icon").unwrap();
            make_link_showing(&own, &exe, Some(&old_icon));
            make_link(&shared, &exe);
            let mut changed = Vec::new();
            per_user_copies(&user, &common, &exe, &exe, &mut changed);
            assert_eq!(changed, std::slice::from_ref(&own));
            assert!(!own.exists());
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn a_copy_by_the_apps_old_name_goes_and_its_icon_stays() {
            let dir = scratch("renamed");
            let (user, common) = (dir.join("user"), dir.join("common"));
            let (exe, wave) = (std::env::current_exe().unwrap(), dir.join("wave.ico"));
            std::fs::write(&wave, b"icon").unwrap();
            let shared = common.join("Aeri").join("Aeri.lnk");
            let own = user.join("Aeri").join("Aeri.lnk");
            let old = user.join("ytm-rs").join("ytm-rs.lnk");
            let run = || {
                let mut changed = Vec::new();
                per_user_copies(&user, &common, &exe, &wave, &mut changed);
                changed.sort();
                changed
            };

            // A per-user install's own, with no all-users one.
            make_link_with(&old, &exe, Some(&wave), None, Some(COPY_MARK));
            assert!(run().is_empty() && old.exists());

            // The installer gave the renamed all-users one the icon: that one is enough.
            make_link_showing(&shared, &exe, Some(&wave));
            assert_eq!(run(), std::slice::from_ref(&old));
            assert!(!old.parent().unwrap().exists() && !own.exists());
            assert!(run().is_empty());

            // It has another user's icon: a copy by the new name takes over.
            make_link(&shared, &exe);
            make_link_with(&old, &exe, Some(&wave), None, Some(COPY_MARK));
            assert_eq!(run(), [own.clone(), old.clone()]);
            assert!(shows_icon(&own, &exe, &wave) && !old.parent().unwrap().exists());
            assert!(run().is_empty());

            // Back on an older version and forward again: the old name in the new folder.
            let beside = own.with_file_name("ytm-rs.lnk");
            make_link_with(&beside, &exe, Some(&wave), None, Some(COPY_MARK));
            assert_eq!(run(), std::slice::from_ref(&beside));
            assert!(!beside.exists() && shows_icon(&own, &exe, &wave));

            // One the user made there stays.
            make_link_with(&old, &exe, Some(&wave), None, Some("My player"));
            assert!(run().is_empty() && old.exists());
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn a_shortcut_to_another_copy_of_the_app_is_left_alone() {
            let dir = scratch("other");
            let (user, common) = (dir.join("user"), dir.join("common"));
            let (exe, icon) = (std::env::current_exe().unwrap(), dir.join("wave.ico"));
            let other = dir.join("other.ico");
            std::fs::write(&icon, b"icon").unwrap();
            std::fs::write(&other, b"not this exe").unwrap();
            let own = user.join("ytm-rs").join("ytm-rs.lnk");
            make_link(&common.join("ytm-rs").join("ytm-rs.lnk"), &exe);
            make_link(&own, &other);

            let mut changed = Vec::new();
            per_user_copies(&user, &common, &exe, &icon, &mut changed);
            assert!(changed.is_empty());
            per_user_copies(&user, &common, &exe, &exe, &mut changed);
            assert!(changed.is_empty() && own.exists());
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}

#[cfg(target_os = "linux")]
mod shortcuts {
    pub use super::desktop::sync;
}

/// macOS: once the app quits, the Dock shows the icon of its `.app` bundle, so the chosen
/// icon goes on the bundle as a custom icon (Classic takes it away). An update puts a new
/// bundle in place without it, so this also runs at launch.
#[cfg(target_os = "macos")]
mod shortcuts {
    use std::path::Path;

    use super::Variant;

    /// Finder's file for a folder's custom icon; the bundle has it while one is set.
    const CUSTOM_ICON: &str = "Icon\r";
    /// In the data dir: the icon last put on the bundle, so a launch doesn't set it again.
    const MARK: &str = "bundle_icon";

    /// How many bundles were changed (0 or 1).
    pub fn sync(v: &Variant, data_dir: &Path) -> anyhow::Result<usize> {
        let exe = std::env::current_exe()?;
        // Not from a bundle: a development build.
        let Some(bundle) = crate::update::bundle_of(&exe) else { return Ok(0) };
        let has_custom = bundle.join(CUSTOM_ICON).exists();
        let mark = data_dir.join(MARK);
        if v.id == super::CLASSIC {
            if !has_custom {
                return Ok(0);
            }
            anyhow::ensure!(crate::dock_icon::set_bundle(None, bundle), "macOS kept the custom icon of {}", bundle.display());
            let _ = std::fs::remove_file(&mark);
            return Ok(1);
        }
        if has_custom && std::fs::read_to_string(&mark).is_ok_and(|m| m == v.id) {
            return Ok(0);
        }
        let icon = v.icon_data().ok_or_else(|| anyhow::anyhow!("no pixels for icon {}", v.id))?;
        anyhow::ensure!(crate::dock_icon::set_bundle(Some(&icon), bundle), "macOS didn't set the icon of {}", bundle.display());
        std::fs::write(&mark, v.id)?;
        Ok(1)
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod shortcuts {
    pub fn sync(_: &super::Variant, _: &std::path::Path) -> anyhow::Result<usize> {
        Ok(0)
    }
}

/// Linux: GNOME and KDE show the icon of the app's .desktop file, not the window's
/// (a Wayland window has none), so the chosen icon goes there (#146): into the user's
/// own ytm-rs.desktop, install.sh's, or else a copy of the system's (the .deb's, the
/// .rpm's, the Arch package's) that goes again for Classic. Only an entry that launches
/// this exe. An update replaces only the binary, so what else install.sh's entry says is
/// brought up to date here too (`up_to_date`).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod desktop {
    use std::path::{Path, PathBuf};

    use super::Variant;

    const FILE: &str = "ytm-rs.desktop";
    /// The icon the entry comes with: the theme's ytm-rs, the classic one.
    const CLASSIC_ICON: &str = "ytm-rs";
    /// What install.sh's entry says the app's window is, which tells it from one the user made.
    const WM_CLASS: &str = "ytm-rs";
    /// What the entry called the app before it was renamed.
    const OLD_NAME: &str = "YT Music";
    /// Marks a copy of the system's entry as ours, so Classic removes it again.
    const COPY: &str = "X-ytm-rs-Icon-Copy=true";

    /// How many entries were changed (0 or 1).
    pub fn sync(v: &Variant, data_dir: &Path, launch: bool) -> anyhow::Result<usize> {
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
        let Some(data_home) = data_home else { return Ok(0) };
        let apps = data_home.join("applications");
        if crate::update::appimage() {
            let Some(image) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_absolute()) else { return Ok(0) };
            // Leave the integrated icon alone at startup if there is no custom choice.
            if launch && v.id == super::CLASSIC {
                return Ok(0);
            }
            let icon = icon_png(v, data_dir)?;
            let changed = sync_appimage_at(&icon, &apps, &image)?;
            if changed > 0 {
                update_mime_cache(&apps);
            }
            return Ok(changed);
        }
        let exe = std::env::current_exe()?;
        // Classic at launch: the icon stays as it is, as the user may have given it another.
        if launch && v.id == super::CLASSIC {
            let changed = refresh_at(&apps, &exe)?;
            if changed {
                update_mime_cache(&apps);
            }
            return Ok(changed as usize);
        }
        let dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let system: Vec<PathBuf> = dirs.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join("applications")).collect();
        let icon = if v.id == super::CLASSIC { None } else { Some(icon_png(v, data_dir)?) };
        let changed = sync_at(icon.as_deref(), &apps, &system, &exe)?;
        if changed {
            update_mime_cache(&apps);
        }
        Ok(changed as usize)
    }

    /// GLib finds the handler of the app's links in the MIME cache of the entry's own
    /// folder, and a copy here hides the system's entry along with its cache line.
    fn update_mime_cache(apps: &Path) {
        let _ = std::process::Command::new("update-desktop-database").arg("-q").arg(apps).status();
    }

    /// The icon as a PNG next to the settings, a file per icon so the desktop doesn't
    /// show one it has cached.
    fn icon_png(v: &Variant, data_dir: &Path) -> anyhow::Result<PathBuf> {
        let dir = data_dir.join("icons");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.png", v.id));
        let png = v.png();
        if std::fs::read(&path).ok().as_deref() != Some(png) {
            std::fs::write(&path, png)?;
        }
        Ok(path)
    }

    /// An integrator can name the entry after the downloaded image. Match the
    /// outer image in Exec, since the binary runs from a temporary mount.
    fn sync_appimage_at(icon: &Path, user_dir: &Path, image: &Path) -> std::io::Result<usize> {
        let entries = match std::fs::read_dir(user_dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(err) => return Err(err),
        };
        let icon = icon.to_string_lossy();
        let mut changed = 0;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "desktop") || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let Ok(desktop) = std::fs::read_to_string(&path) else { continue };
            if launches(&desktop, image) {
                let updated = with_icon(&desktop, &icon, is_copy(&desktop));
                if updated != desktop {
                    write_entry(&path, &updated)?;
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    /// Give the user's entry in `user_dir` the `icon` (`None`: classic). Whether it changed.
    fn sync_at(icon: Option<&Path>, user_dir: &Path, system_dirs: &[PathBuf], exe: &Path) -> anyhow::Result<bool> {
        let user = user_dir.join(FILE);
        let own = std::fs::read_to_string(&user).ok();
        let system = system_dirs.iter().find_map(|d| std::fs::read_to_string(d.join(FILE)).ok());
        let value = icon.map_or_else(|| CLASSIC_ICON.to_owned(), |p| p.display().to_string());
        let new = if let Some(f) = own.as_deref().filter(|f| !is_copy(f)) {
            // install.sh's (or one the user made): the icon changes in place.
            if !launches(f, exe) {
                return Ok(false);
            }
            with_icon(&up_to_date(f), &value, false)
        } else if let Some(s) = system.as_deref().filter(|s| icon.is_some() && launches(s, exe)) {
            // Made afresh from the system's each time, so it keeps up with the package's.
            with_icon(s, &value, true)
        } else if own.as_deref().is_some_and(|f| launches(f, exe)) {
            // Our copy, no longer needed: the system's entry has the classic icon.
            std::fs::remove_file(&user)?;
            return Ok(true);
        } else {
            return Ok(false);
        };
        if own.as_deref() == Some(new.as_str()) {
            return Ok(false);
        }
        std::fs::create_dir_all(user_dir)?;
        write_entry(&user, &new)?;
        Ok(true)
    }

    /// Bring the user's own entry in `user_dir` up to date, its icon left as it is. Whether
    /// it changed. Not a copy of the system's: that one is made afresh with the chosen icon.
    fn refresh_at(user_dir: &Path, exe: &Path) -> anyhow::Result<bool> {
        let user = user_dir.join(FILE);
        // A link is to a file kept elsewhere (a dotfiles folder), not the app's to replace.
        if user.is_symlink() {
            return Ok(false);
        }
        let Ok(own) = std::fs::read_to_string(&user) else { return Ok(false) };
        if is_copy(&own) || !launches(&own, exe) {
            return Ok(false);
        }
        let new = up_to_date(&own);
        if new == own {
            return Ok(false);
        }
        write_entry(&user, &new)?;
        Ok(true)
    }

    /// Whole or not at all: the desktop watches this folder.
    fn write_entry(path: &Path, entry: &str) -> std::io::Result<()> {
        let mut tmp_name = std::ffi::OsString::from(".");
        tmp_name.push(path.file_name().unwrap_or_default());
        tmp_name.push(".tmp");
        let tmp = path.with_file_name(tmp_name);
        std::fs::write(&tmp, entry)?;
        std::fs::rename(&tmp, path)
    }

    /// install.sh's entry with the app's name, and opening all of its links
    /// (`deeplink::SCHEMES`; the first entries opened none). A name the user gave it stays,
    /// as does every other line, and so does an entry that isn't from install.sh.
    fn up_to_date(desktop: &str) -> String {
        let value = |key: &str| main_group(desktop).find(|l| key_is(l, key)).and_then(|l| l.split_once('=')).map(|(_, v)| v.trim());
        let (old_name, types) = (value("Name") == Some(OLD_NAME), value("MimeType"));
        let listed: Vec<&str> = types.unwrap_or("").split(';').map(str::trim).filter(|t| !t.is_empty()).collect();
        let missing: Vec<String> = crate::deeplink::SCHEMES.iter().map(|s| format!("x-scheme-handler/{s}")).filter(|t| !listed.contains(&t.as_str())).collect();
        if value("StartupWMClass") != Some(WM_CLASS) || (!old_name && missing.is_empty()) {
            return desktop.to_owned();
        }
        let types_line = format!("MimeType={};", listed.into_iter().chain(missing.iter().map(String::as_str)).collect::<Vec<_>>().join(";"));
        let mut out: Vec<String> = Vec::new();
        let mut in_main = false;
        for line in desktop.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                in_main = t == "[Desktop Entry]";
                out.push(line.to_owned());
            } else if in_main && old_name && key_is(line, "Name") {
                out.push("Name=Aeri".to_owned());
            } else if in_main && key_is(line, "MimeType") {
                out.push(types_line.clone());
            } else if in_main && types.is_none() && key_is(line, "Exec") {
                // Without a field code, a link would open the app but not reach it.
                let takes_links = ["%u", "%U", "%f", "%F"].iter().any(|c| line.contains(c));
                out.push(if takes_links { line.to_owned() } else { format!("{} %u", line.trim_end()) });
                out.push(types_line.clone());
            } else {
                out.push(line.to_owned());
            }
        }
        let mut s = out.join("\n");
        s.push('\n');
        s
    }

    fn is_copy(desktop: &str) -> bool {
        main_group(desktop).any(|l| l.trim() == COPY)
    }

    /// The lines of the [Desktop Entry] group (the others are its actions).
    fn main_group(desktop: &str) -> impl Iterator<Item = &str> {
        desktop.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1).take_while(|l| !l.trim_start().starts_with('['))
    }

    fn key_is(line: &str, key: &str) -> bool {
        line.split_once('=').is_some_and(|(k, _)| k.trim() == key)
    }

    /// Whether the entry's Exec runs `exe` (found on PATH when it's a bare name).
    fn launches(desktop: &str, exe: &Path) -> bool {
        let Some(exec) = main_group(desktop).find(|l| key_is(l, "Exec")).and_then(|l| l.split_once('=')).map(|(_, v)| v.trim()) else {
            return false;
        };
        let mut exec = exec;
        let Some(mut program) = exec_word(&mut exec) else { return false };
        if program == "env" || program == "/usr/bin/env" || program == "/bin/env" {
            loop {
                let Some(word) = exec_word(&mut exec) else { return false };
                if !env_assignment(&word) {
                    program = word;
                    break;
                }
            }
        }
        let path = Path::new(&program);
        let found = if path.is_absolute() || program.contains('/') {
            Some(path.to_owned())
        } else {
            std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(path)).find(|p| p.is_file()))
        };
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
        found.is_some_and(|f| canon(&f) == canon(exe))
    }

    fn env_assignment(word: &str) -> bool {
        word.split_once('=').is_some_and(|(name, _)| {
            let mut chars = name.chars();
            chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    }

    /// Read one Exec argument. Single quotes also occur in integrated launchers.
    fn exec_word(exec: &mut &str) -> Option<String> {
        let input = exec.trim_start();
        let mut chars = input.char_indices();
        let mut word = String::new();
        let mut quote = None;
        while let Some((index, ch)) = chars.next() {
            match ch {
                ch if Some(ch) == quote => quote = None,
                '\'' | '"' if quote.is_none() => quote = Some(ch),
                '\\' if quote != Some('\'') => {
                    let (_, next) = chars.next()?;
                    if quote == Some('"') && !matches!(next, '"' | '\\' | '$' | '\u{60}') {
                        word.push('\\');
                    }
                    word.push(next);
                }
                ch if quote.is_none() && ch.is_whitespace() => {
                    *exec = &input[index..];
                    return Some(word);
                }
                ch => word.push(ch),
            }
        }
        *exec = "";
        (quote.is_none() && !input.is_empty()).then_some(word)
    }

    /// The entry with Icon= set to `icon` in its main group, marked as our copy or not.
    fn with_icon(desktop: &str, icon: &str, copy: bool) -> String {
        let has_icon = main_group(desktop).any(|l| key_is(l, "Icon"));
        let mut out: Vec<String> = Vec::new();
        let mut in_main = false;
        let place = |out: &mut Vec<String>| {
            out.push(format!("Icon={icon}"));
            if copy {
                out.push(COPY.to_owned());
            }
        };
        for line in desktop.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                in_main = t == "[Desktop Entry]";
                out.push(line.to_owned());
                if in_main && !has_icon {
                    place(&mut out);
                }
            } else if in_main && t == COPY {
                // Placed again with the icon, if at all.
            } else if in_main && key_is(line, "Icon") {
                place(&mut out);
            } else {
                out.push(line.to_owned());
            }
        }
        let mut s = out.join("\n");
        s.push('\n');
        s
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const ENTRY: &str = "[Desktop Entry]\nType=Application\nName=Aeri\nExec=EXE\nIcon=ytm-rs\nStartupWMClass=ytm-rs\nMimeType=x-scheme-handler/ytm-rs;x-scheme-handler/aeri;\n\n[Desktop Action x]\nIcon=other\n";
        /// The one install.sh wrote before the app was renamed.
        const OLD_ENTRY: &str = "[Desktop Entry]\nType=Application\nName=YT Music\nExec=EXE\nIcon=ytm-rs\nStartupWMClass=ytm-rs\nMimeType=x-scheme-handler/ytm-rs;\n\n[Desktop Action x]\nIcon=other\n";

        fn scratch(name: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("ytm-desktop-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn entry(exe: &Path) -> String {
            ENTRY.replace("EXE", &format!("\"{}\" %u", exe.display()))
        }

        fn icon_line(f: &str) -> String {
            main_group(f).find(|l| key_is(l, "Icon")).unwrap().to_owned()
        }

        #[test]
        fn only_the_main_groups_icon_changes() {
            let f = with_icon(ENTRY, "/d/icons/wave.png", true);
            assert_eq!(icon_line(&f), "Icon=/d/icons/wave.png");
            assert!(is_copy(&f) && f.ends_with("[Desktop Action x]\nIcon=other\n"));
            // Back again: as it was.
            assert_eq!(with_icon(&f, "ytm-rs", false), ENTRY);
            assert_eq!(icon_line(&with_icon("[Desktop Entry]\nName=x\n", "a.png", false)), "Icon=a.png");
        }

        #[test]
        fn launches_matches_env_and_quoted_executables() {
            let image = Path::new("/home/listener/AppImages/YT Music=vinyl.appimage");
            for exec in [
                "env DESKTOPINTEGRATION=1 /home/listener/AppImages/yt_music.appimage %u",
                "/home/listener/AppImages/yt_music.appimage %u",
            ] {
                let desktop = ENTRY.replace("EXE", exec);
                assert!(launches(&desktop, Path::new("/home/listener/AppImages/yt_music.appimage")));
            }
            for exec in [
                "'/home/listener/AppImages/YT Music=vinyl.appimage' %u",
                "env DESKTOPINTEGRATION=1 EXTRA='two words' '/home/listener/AppImages/YT Music=vinyl.appimage' %u",
                "env DESKTOPINTEGRATION=1 \"/home/listener/AppImages/YT Music=vinyl.appimage\" %u",
            ] {
                assert!(launches(&ENTRY.replace("EXE", exec), image));
            }
            for exec in [
                "env DESKTOPINTEGRATION=1",
                "env DESKTOPINTEGRATION=1 '/home/listener/AppImages/YT Music=vinyl.appimage",
                "env DESKTOPINTEGRATION=1 /home/listener/AppImages/other.appimage '/home/listener/AppImages/YT Music=vinyl.appimage'",
            ] {
                assert!(!launches(&ENTRY.replace("EXE", exec), image));
            }
        }

        #[cfg(unix)]
        #[test]
        fn appimage_icon_updates_entries_that_launch_the_same_image() {
            let dir = scratch("appimage");
            let apps = dir.join("applications");
            let image = dir.join("YT Music.AppImage");
            let other = dir.join("Other.AppImage");
            std::fs::create_dir(&apps).unwrap();
            let launcher = apps.join("yt_music.desktop");
            let unrelated = apps.join(FILE);
            let linked = apps.join("linked.desktop");
            let link_target = dir.join("linked.desktop");
            let exec = format!("env DESKTOPINTEGRATION=1 '{}' %u", image.display());
            let original = ENTRY.replace("EXE", &exec).replace("Icon=ytm-rs", "Icon=/d/extracted.png");
            std::fs::write(&launcher, &original).unwrap();
            std::fs::write(&unrelated, entry(&other)).unwrap();
            std::fs::write(&link_target, &original).unwrap();
            std::os::unix::fs::symlink(&link_target, &linked).unwrap();

            let vinyl = Path::new("/d/icons/vinyl.png");
            assert_eq!(sync_appimage_at(vinyl, &apps, &image).unwrap(), 1);
            assert_eq!(std::fs::read_to_string(&launcher).unwrap(), original.replace("Icon=/d/extracted.png", "Icon=/d/icons/vinyl.png"));
            assert_eq!(std::fs::read_to_string(&unrelated).unwrap(), entry(&other));
            assert_eq!(std::fs::read_to_string(&link_target).unwrap(), original);
            assert_eq!(sync_appimage_at(vinyl, &apps, &image).unwrap(), 0);

            // Reintegrating can restore the packaged icon in the same entry.
            std::fs::write(&launcher, &original).unwrap();
            assert_eq!(sync_appimage_at(vinyl, &apps, &image).unwrap(), 1);
            let classic = Path::new("/d/icons/classic.png");
            assert_eq!(sync_appimage_at(classic, &apps, &image).unwrap(), 1);
            assert_eq!(icon_line(&std::fs::read_to_string(&launcher).unwrap()), "Icon=/d/icons/classic.png");
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn an_old_entry_gets_the_name_and_both_links() {
            assert_eq!(up_to_date(OLD_ENTRY), ENTRY);
            assert_eq!(up_to_date(ENTRY), ENTRY);
            // The first ones took no links at all.
            let first = "[Desktop Entry]\nName=YT Music\nComment=c\nExec=/h/ytm-rs\nIcon=ytm-rs\nStartupWMClass=ytm-rs\n";
            let now = "[Desktop Entry]\nName=Aeri\nComment=c\nExec=/h/ytm-rs %u\nMimeType=x-scheme-handler/aeri;x-scheme-handler/ytm-rs;\nIcon=ytm-rs\nStartupWMClass=ytm-rs\n";
            assert_eq!(up_to_date(first), now);
            assert_eq!(up_to_date(now), now);
        }

        /// An entry installed before the rename comes out as the one shipped now.
        #[test]
        fn an_old_entry_becomes_the_one_shipped_now() {
            let shipped = include_str!("../linux/ytm-rs.desktop").replace("\r\n", "\n");
            let old = shipped.replace("Name=Aeri\n", "Name=YT Music\n").replace("x-scheme-handler/aeri;", "");
            assert_ne!(old, shipped);
            assert_eq!(up_to_date(&old), shipped);
            assert_eq!(up_to_date(&shipped), shipped);
        }

        #[test]
        fn what_the_user_changed_in_the_entry_stays() {
            // Their name, icon, other types and lines, and the names of its actions.
            let theirs = "# mine\n[Desktop Entry]\nName=Tunes\nName[de]=YT Music\nIcon=/d/icons/wave.png\nExec=env A=1 /h/ytm-rs %U\nStartupWMClass=ytm-rs\nMimeType=audio/ogg;x-scheme-handler/ytm-rs\nX-Own=1\n\n[Desktop Action x]\nName=YT Music\n";
            assert_eq!(up_to_date(theirs), theirs.replace("handler/ytm-rs\n", "handler/ytm-rs;x-scheme-handler/aeri;\n"));
            // Nothing to change: not a byte of it, its last line's end too.
            let fine = ENTRY.trim_end();
            assert_eq!(up_to_date(fine), fine);
            // An entry that isn't from install.sh.
            let other = OLD_ENTRY.replace("StartupWMClass=ytm-rs\n", "");
            assert_eq!(up_to_date(&other), other);
        }

        #[test]
        fn a_launch_brings_only_the_users_own_entry_up_to_date() {
            let dir = scratch("refresh");
            let (user, exe) = (dir.join("user"), std::env::current_exe().unwrap());
            std::fs::create_dir_all(&user).unwrap();
            let file = user.join(FILE);
            let old = |exe: &Path| OLD_ENTRY.replace("EXE", &format!("\"{}\" %u", exe.display()));
            // None there, and none made.
            assert!(!refresh_at(&user, &exe).unwrap() && !file.exists());
            // The icon stays, one the user gave it too.
            std::fs::write(&file, with_icon(&old(&exe), "/mine.png", false)).unwrap();
            assert!(refresh_at(&user, &exe).unwrap());
            assert_eq!(std::fs::read_to_string(&file).unwrap(), with_icon(&entry(&exe), "/mine.png", false));
            assert!(!refresh_at(&user, &exe).unwrap());
            // Neither another copy of the app's, nor a copy of the system's.
            let other = dir.join("ytm-rs");
            std::fs::write(&other, b"not this exe").unwrap();
            for left in [old(&other), with_icon(&old(&exe), "/x.png", true)] {
                std::fs::write(&file, &left).unwrap();
                assert!(!refresh_at(&user, &exe).unwrap());
                assert_eq!(std::fs::read_to_string(&file).unwrap(), left);
            }
            // With a chosen icon, both at once.
            std::fs::write(&file, old(&exe)).unwrap();
            assert!(sync_at(Some(Path::new("/d/wave.png")), &user, &[], &exe).unwrap());
            assert_eq!(std::fs::read_to_string(&file).unwrap(), with_icon(&entry(&exe), "/d/wave.png", false));
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn install_sh_entry_changes_in_place() {
            let dir = scratch("own");
            let (user, exe) = (dir.join("user"), std::env::current_exe().unwrap());
            std::fs::create_dir_all(&user).unwrap();
            std::fs::write(user.join(FILE), entry(&exe)).unwrap();
            let icon = dir.join("wave.png");
            assert!(sync_at(Some(&icon), &user, &[], &exe).unwrap());
            let f = std::fs::read_to_string(user.join(FILE)).unwrap();
            assert_eq!(icon_line(&f), format!("Icon={}", icon.display()));
            assert!(!is_copy(&f));
            assert!(!sync_at(Some(&icon), &user, &[], &exe).unwrap());
            // Classic puts the theme's icon back, and the entry stays.
            assert!(sync_at(None, &user, &[], &exe).unwrap());
            assert_eq!(std::fs::read_to_string(user.join(FILE)).unwrap(), entry(&exe));
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn a_package_entry_gets_a_copy_until_classic() {
            let dir = scratch("copy");
            let (user, system, exe) = (dir.join("user"), dir.join("system"), std::env::current_exe().unwrap());
            std::fs::create_dir_all(&system).unwrap();
            std::fs::write(system.join(FILE), entry(&exe)).unwrap();
            let icon = dir.join("vinyl.png");
            let dirs = [dir.join("none"), system.clone()];
            assert!(sync_at(Some(&icon), &user, &dirs, &exe).unwrap());
            let f = std::fs::read_to_string(user.join(FILE)).unwrap();
            assert!(is_copy(&f) && icon_line(&f) == format!("Icon={}", icon.display()));
            assert!(!sync_at(Some(&icon), &user, &dirs, &exe).unwrap());
            assert!(sync_at(None, &user, &dirs, &exe).unwrap());
            assert!(!user.join(FILE).exists());
            assert!(!sync_at(None, &user, &dirs, &exe).unwrap());
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn another_copy_of_the_apps_entry_is_left_alone() {
            let dir = scratch("other");
            let (user, system, exe) = (dir.join("user"), dir.join("system"), std::env::current_exe().unwrap());
            let other = dir.join("ytm-rs");
            std::fs::write(&other, b"not this exe").unwrap();
            for d in [&user, &system] {
                std::fs::create_dir_all(d).unwrap();
            }
            std::fs::write(system.join(FILE), entry(&other)).unwrap();
            let icon = dir.join("wave.png");
            // No entry of its own made for a package that runs another copy...
            assert!(!sync_at(Some(&icon), &user, std::slice::from_ref(&system), &exe).unwrap());
            assert!(!user.join(FILE).exists());
            // ...and neither another copy's entry nor its icon copy touched.
            std::fs::write(user.join(FILE), with_icon(&entry(&other), "/x.png", true)).unwrap();
            assert!(!sync_at(None, &user, std::slice::from_ref(&system), &exe).unwrap());
            assert!(user.join(FILE).exists());
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_every_size() {
        for v in ALL {
            let sizes: Vec<u32> = ico_entries(v.ico).iter().map(|(w, _)| *w).collect();
            assert!(sizes.contains(&16) && sizes.contains(&32) && sizes.contains(&256), "{}: {sizes:?}", v.id);
            for size in [16, 24, 32, 56, 256] {
                let img = v.rgba(size).unwrap_or_else(|| panic!("{} doesn't decode at {size}", v.id));
                assert_eq!(img.dimensions(), (size, size), "{}", v.id);
            }
        }
    }

    #[test]
    fn the_installer_knows_every_icon() {
        let ids: Vec<_> = ALL.iter().filter(|v| v.id != CLASSIC).map(|v| v.id).collect();
        let list = format!("IconVariants = ',{},';", ids.join(","));
        assert!(include_str!("../installer/ytm-rs.iss").contains(&list), "installer/ytm-rs.iss should have {list}");
    }

    #[test]
    fn shortcuts_use_the_installers_icon_when_it_is_the_same() {
        let dir = std::env::temp_dir().join(format!("ytm-appicon-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (app, data) = (dir.join("app"), dir.join("data"));
        let (exe, v) = (app.join("ytm-rs.exe"), get("wave"));
        // A portable copy: one in the data folder.
        assert_eq!(icon_file(v, &exe, &data).unwrap(), data.join("icons").join("wave.ico"));
        // The installer's, once it's there.
        let installed = app.join("icons").join("wave.ico");
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, v.ico).unwrap();
        assert_eq!(icon_file(v, &exe, &data).unwrap(), installed);
        // Not one from another version of the icon.
        std::fs::write(&installed, b"older").unwrap();
        assert_eq!(icon_file(v, &exe, &data).unwrap(), data.join("icons").join("wave.ico"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn picks_the_smallest_entry_that_fits() {
        let v = get("gear");
        let w = |size| v.pixels(size).unwrap().width();
        assert_eq!(w(16), 16);
        assert_eq!(w(50), 64);
        assert_eq!(w(300), 256);
        assert_eq!(get("nonsense").id, CLASSIC);
    }

    #[test]
    fn small_entries_are_bitmaps_with_a_mask_and_large_ones_pngs() {
        for v in ALL {
            for (w, entry) in ico_entries(v.ico) {
                if w > 48 {
                    assert!(entry.starts_with(PNG), "{} {w}", v.id);
                    continue;
                }
                let at = |i: usize| u32::from_le_bytes(entry[i..i + 4].try_into().unwrap());
                // A 40-byte header, both bitmaps' heights in one, 1 plane of 32 bits, not compressed.
                assert_eq!((at(0), at(4), at(8), at(12), at(16)), (40, w, 2 * w, 1 | (32 << 16), 0), "{} {w}", v.id);
                let (colors, stride) = ((w * w * 4) as usize, w.div_ceil(32) as usize * 4);
                let mask = &entry[40 + colors..];
                assert_eq!(mask.len(), stride * w as usize, "{} {w}", v.id);
                let img = v.pixels(w).unwrap();
                assert_eq!(img.dimensions(), (w, w), "{}", v.id);
                // Rows from the bottom up, each padded to 32 bits; a set bit is a transparent pixel.
                for (y, row) in mask.chunks_exact(stride).rev().enumerate() {
                    for x in 0..stride * 8 {
                        let clear = (x as u32) < w && img.get_pixel(x as u32, y as u32)[3] == 0;
                        assert_eq!(row[x / 8] & (0x80 >> (x % 8)) != 0, clear, "{} {w} ({x}, {y})", v.id);
                    }
                }
            }
            for size in [16, 20, 24, 32, 48, 64, 256] {
                let img = v.rgba(size).unwrap_or_else(|| panic!("{} doesn't decode at {size}", v.id));
                assert_eq!(img.dimensions(), (size, size), "{}", v.id);
            }
            assert!(v.png().starts_with(PNG), "{}", v.id);
        }
    }

    /// The red icons have no pixel whose green or blue is 0, transparent ones included, in
    /// any entry or in what the tray is given: where a small icon came out with black
    /// patches, they followed such pixels.
    #[test]
    fn the_red_icons_have_no_zero_green_or_blue() {
        for v in [CLASSIC, "official", "smilering"].map(get) {
            for (w, _) in ico_entries(v.ico) {
                let img = v.pixels(w).unwrap();
                assert_eq!(img.width(), w, "{}", v.id);
                assert!(img.pixels().all(|p| p[1] >= 1 && p[2] >= 1), "{} {w}", v.id);
            }
            // 32 px on Linux and macOS; on Windows the taskbar's size, from 100% to 400%.
            for size in [16, 20, 24, 28, 32, 36, 40, 48, 56, 64] {
                assert!(v.rgba(size).unwrap().pixels().all(|p| p[1] >= 1 && p[2] >= 1), "{} tray {size}", v.id);
            }
        }
    }

    /// Width of the part of `img` that isn't transparent.
    fn visible_width(img: &image::RgbaImage) -> u32 {
        let xs = || img.enumerate_pixels().filter(|(_, _, p)| p[3] > 8).map(|(x, _, _)| x);
        xs().max().unwrap_or(0) + 1 - xs().min().unwrap_or(0)
    }

    #[test]
    fn the_dock_inset_keeps_the_size_and_centers_the_art() {
        let full = image::RgbaImage::from_pixel(256, 256, image::Rgba([200, 30, 30, 255]));
        let out = inset(&full, DOCK_BODY);
        assert_eq!(out.dimensions(), (256, 256));
        for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255), (10, 128)] {
            assert_eq!(out.get_pixel(x, y)[3], 0, "({x}, {y})");
        }
        assert_eq!(out.get_pixel(128, 128)[3], 255);
        assert_eq!(visible_width(&out), DOCK_BODY);
    }

    #[test]
    fn classic_and_the_others_are_about_as_wide_in_the_dock() {
        let width = |id| visible_width(&inset(&get(id).rgba(256).unwrap(), get(id).dock_body()));
        let (classic, official) = (width(CLASSIC), width("official"));
        assert!(classic.abs_diff(official) <= 8, "classic {classic}, official {official}");
    }

    const MACOS_ICON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon/icon-macos.png");

    fn macos_icon() -> image::RgbaImage {
        inset(&get(CLASSIC).rgba(ICON_CANVAS).unwrap(), CLASSIC_BODY)
    }

    /// The app bundle's icon (macos/bundle.sh) is the classic icon shrunk for the Dock, drawn
    /// ahead of time because `sips` can't be trusted to pad with transparency.
    #[test]
    fn the_bundle_icon_is_the_classic_icon_inset_for_the_dock() {
        const REGENERATE: &str = "run `cargo test --locked -- --ignored regenerate_the_bundle_icon`";
        let made = image::open(MACOS_ICON).unwrap_or_else(|e| panic!("assets/icon/icon-macos.png: {e}; {REGENERATE}")).into_rgba8();
        let want = macos_icon();
        assert_eq!(made.dimensions(), want.dimensions(), "assets/icon/icon-macos.png is out of date; {REGENERATE}");
        // Off by one at most: the resize's sine comes from the platform's libm, which can differ by an ulp.
        let off = made.enumerate_pixels().zip(want.pixels()).find(|((_, _, a), b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 1));
        if let Some(((x, y, a), b)) = off {
            panic!("assets/icon/icon-macos.png is out of date at ({x}, {y}): {:?} against {:?}; {REGENERATE}", a.0, b.0);
        }
    }

    /// The same icon at 16 px, which macos/bundle.sh copies instead of shrinking icon-macos.png.
    #[test]
    fn the_small_bundle_icon_is_clear_around_the_ghost() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon/icon-macos-16.png");
        let img = image::open(path).unwrap_or_else(|e| panic!("assets/icon/icon-macos-16.png: {e}")).into_rgba8();
        assert_eq!(img.dimensions(), (16, 16));
        for (x, y) in [(0, 0), (15, 0), (0, 15), (15, 15)] {
            assert_eq!(img.get_pixel(x, y)[3], 0, "({x}, {y})");
        }
        // Like the other red icons (see `the_red_icons_have_no_zero_green_or_blue`).
        assert!(img.pixels().all(|p| p[1] >= 1 && p[2] >= 1));
    }

    #[test]
    #[ignore = "rewrites assets/icon/icon-macos.png"]
    fn regenerate_the_bundle_icon() {
        macos_icon().save(MACOS_ICON).unwrap();
    }
}
