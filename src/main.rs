#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// First: its tr! is used everywhere after.
#[macro_use]
mod i18n;
mod appicon;
mod autostart;
mod fullscreen;
mod dash;
mod hls;
mod proxy;
mod quality;
mod raster;
mod recap;
mod renderer;
mod rtss;
mod aerilink;
mod airplay;
mod chromecast;
mod art;
mod audio;
mod awake;
mod backdrop;
mod backend;
mod bidi;
mod audio_cache;
mod cache;
mod canvas;
mod covers;
mod deeplink;
mod destination;
mod discord;
mod dlna;
mod dns;
mod elsewhere;
#[cfg(target_os = "macos")]
mod dock_icon;
mod downloads;
mod hotkeys;
mod images;
mod jam;
mod japanese;
mod innertube;
mod h264;
mod jsc;
mod heatmap;
mod history;
mod hook;
mod lastfm;
mod scrobble_store;
#[cfg(test)]
mod scrobble_tests;
mod login;
mod link;
mod listenbrainz;
mod locale;
mod lookups;
mod lyrics;
mod lyrics_cache;
#[cfg(target_os = "macos")]
mod macos;
mod m4a;
mod mp3;
mod media;
mod model;
mod node;
mod notify;
mod occluded;
mod open;
mod opus;
mod playlist_export;
mod preset;
mod recognize;
mod remote;
mod shader;
mod sing;
mod sources;
mod sponsorblock;
mod stream;
mod theme;
mod themes_site;
mod transfer;
mod translate;
mod tray;
mod trim;
mod turnstile;
mod tv;
mod ui;
mod update;
mod video;
mod waveform;
mod webmusic;
mod ytdlp;
mod ytm;
mod vault;
mod ytmapi;

use std::sync::{Arc, OnceLock};

use crossbeam_channel::unbounded;

/// Window size on first launch, and the smallest it may be (points): half of a screen 1280 wide.
pub const DEFAULT_SIZE: [f32; 2] = [1200.0, 780.0];
pub const MIN_SIZE: [f32; 2] = [640.0, 480.0];

fn main() -> eframe::Result {
    // glibc gives each thread that allocates its own heap (up to 8 per core), and what a
    // song frees in one isn't reused by the next song's threads: on Linux the app grew a
    // few MB with every song. Two heaps keep the freed memory in use. And big blocks (a
    // song's buffer, its pictures) go back to the system as soon as they're freed: glibc
    // otherwise raises that limit past them after the first one and keeps them in its
    // heaps. Before any thread starts; MALLOC_ARENA_MAX and MALLOC_MMAP_THRESHOLD_ still
    // set them.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: only changes allocator settings, while the process is single-threaded.
        if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
            unsafe { libc::mallopt(libc::M_ARENA_MAX, 2) };
        }
        if std::env::var_os("MALLOC_MMAP_THRESHOLD_").is_none() {
            unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024) };
        }
    }
    // Sing's worker (a copy of the app, started by Sing): it never returns.
    sing::worker::run_if_asked();
    // The updater's helper, run from its copy in the updates folder.
    if update::apply_main() {
        return Ok(());
    }
    // A relaunch: let the copy that started this one finish exiting.
    update::wait_for_predecessor();
    // Child-process modes for the webview windows (see login.rs / turnstile.rs).
    let mut args = std::env::args_os().skip(1);
    if let (Some(flag), Some(dir)) = (args.next(), args.next()) {
        if flag == login::FLAG || flag == login::SPOTIFY_FLAG || flag == turnstile::FLAG {
            // The parent hands its proxy setting down through the environment.
            proxy::init(std::path::Path::new(""));
            let language = args.next().and_then(|arg| arg.into_string().ok());
            i18n::init(language.as_deref());
        }
        if flag == login::FLAG {
            login::child_main(login::Site::Google, dir.into());
            return Ok(());
        }
        if flag == login::SPOTIFY_FLAG {
            login::child_main(login::Site::Spotify, dir.into());
            return Ok(());
        }
        if flag == turnstile::FLAG {
            turnstile::child_main(dir.into());
            return Ok(());
        }
    }
    // A link (a jam's, or a song, album, artist or playlist on YouTube Music or YouTube):
    // hand it to the running instance if there is one, else open it once this one is up.
    // Before `init_logging`, which would truncate the running instance's log file.
    if let Some((link, msg)) = deeplink::from_args() {
        if deeplink::forward_to_running(&msg) {
            return Ok(());
        }
        deeplink::push(link);
    } else if deeplink::forward_show() {
        return Ok(());
    }
    init_logging();
    // A folder the user chose is theirs to share.
    #[cfg(unix)]
    if std::env::var_os("YTM_DATA_DIR").is_none() && update::portable_dir().is_none() {
        keep_private(&data_dir());
    }
    settle_window_system();
    trim_heap_periodically();
    trim::watch();
    update::clean_portable();
    stream::init_dev_hooks();
    dns::init(&data_dir());
    proxy::init(&data_dir());
    // The user's own audio sources, read from the credential store: off this thread, so
    // the window doesn't wait for it. A song started before they're read plays from YouTube.
    std::thread::spawn(|| drop(sources::load(&data_dir())));
    // What a run that ended badly left of a download from one of them.
    std::thread::spawn(|| backend::sweep_own_parts(&data_dir()));
    rtss::init(&data_dir());
    // Installed themes, before the saved one is looked up by its id.
    preset::load_installed(&preset::themes_dir(&data_dir()));

    // Dev hook: YTM_BACKGROUND opens the window off-screen, unfocused and off the
    // taskbar, so automated test runs don't pop up over whatever the user is doing.
    let background = std::env::var_os("YTM_BACKGROUND").is_some();
    ui::init_titlebar(&data_dir());
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Aeri")
        .with_app_id("ytm-rs")
        .with_inner_size(DEFAULT_SIZE)
        .with_min_inner_size(MIN_SIZE)
        // Windows, and Linux where the desktop draws none: the app draws its own title
        // bar (see `ui::titlebar`).
        .with_decorations(!ui::custom_titlebar())
        // macOS: its frame, without its title strip; the traffic lights go on the app's
        // top row (see `ui::titlebar`).
        .with_fullsize_content_view(ui::titlebar_inset())
        .with_titlebar_shown(!ui::titlebar_inset())
        .with_title_shown(!ui::titlebar_inset())
        .with_icon(appicon::get(appicon::load(&data_dir())).icon_data().expect("bundled icons decode"));
    if background {
        viewport = viewport.with_position([-4000.0, 0.0]).with_inner_size([1920.0, 1057.0]).with_active(false).with_taskbar(false);
    }
    // Started at sign-in: open without taking focus from whatever the user opened first,
    // also for the moment a start minimized or in the tray shows before it goes there.
    if autostart::launched() {
        viewport = viewport.with_active(false);
    }
    let renderer = renderer::init(&data_dir());
    // Both, so each settles this run's choice.
    if backdrop::init(&data_dir(), renderer) | ui::init_pill(&data_dir(), renderer) {
        viewport = viewport.with_transparent(true);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: match renderer {
            renderer::Renderer::OpenGl => eframe::Renderer::Glow,
            renderer::Renderer::Wgpu => eframe::Renderer::Wgpu,
        },
        persist_window: !background,
        // Settings live with the rest of the data: beside the portable exe, or a
        // YTM_DATA_DIR profile (e.g. a clean signed-out one for screenshots).
        persistence_path: Some(data_dir().join("app.ron")),
        // No MSAA/depth/stencil: egui doesn't need them and they cost VRAM.
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        // Dev hooks: YTM_FPS paces frames itself (see `ui::pace`), so vsync is off;
        // YTM_NO_VSYNC turns it off as a driver forcing it off would.
        glow_options: eframe::egui_glow::GlowConfiguration {
            vsync: std::env::var_os("YTM_FPS").is_none() && std::env::var_os("YTM_NO_VSYNC").is_none(),
            ..Default::default()
        },
        wgpu_options: renderer::wgpu_options(),
        ..Default::default()
    };

    // Set once the window and GPU context are up: a GL error after that (a failed
    // `swap_buffers` an hour in) isn't one at start-up and shouldn't switch renderers.
    let started = std::cell::Cell::new(false);
    let run = eframe::run_native(
        "ytm-rs",
        options,
        Box::new(|cc| {
            started.set(true);
            // The fallback drew: keep it, as a wgpu failure keeps OpenGL, so later launches
            // don't fail on OpenGL first and Settings shows what's in use.
            if renderer::retry() == Some(renderer::Renderer::Wgpu) && cc.wgpu_render_state.is_some() {
                log::info!("renderer: {} works where OpenGL didn't; keeping it", renderer::api_name());
                let _ = renderer::save(&data_dir(), renderer::Renderer::Wgpu);
            }
            let language = cc.storage.and_then(|storage| storage.get_string("language")).filter(|l| !l.is_empty());
            // Set the locale before any background work can format its first message.
            i18n::init(language.as_deref());

            let ctx = cc.egui_ctx.clone();
            theme::install_style(&ctx);
            theme::install_fonts(&ctx, "inter", &[]);
            theme::warm_fonts(&ctx);

            // Background threads wake the UI through this; set once the context exists.
            static CTX: OnceLock<egui::Context> = OnceLock::new();
            let _ = CTX.set(ctx.clone());
            let wake = || {
                if let Some(c) = CTX.get() {
                    c.request_repaint();
                }
            };

            // Links from later launches arrive over a pipe (first instance only).
            deeplink::listen(wake);
            // Before the first frame, which then draws in the desktop's light or dark style.
            #[cfg(target_os = "linux")]
            theme::follow_system_scheme(wake);
            // Whether song notifications can show here (Windows: a Start menu entry).
            notify::look_up();
            // Keep `aeri:` and `ytm-rs:` links pointing at this copy; dev builds leave it alone
            // (even with YTM_UPDATE_FORCE).
            if update::installed() && !cfg!(debug_assertions) {
                deeplink::register_protocol();
            }

            let volume = cc
                .storage
                .and_then(|s| s.get_string("volume"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.8f32);
            // The slider is logarithmic unless turned off. A volume saved before that
            // existed was linear: move it to where it sounds the same.
            let log_setting = cc.storage.and_then(|s| s.get_string("log_volume"));
            let log_volume = log_setting.as_deref().is_none_or(|v| v == "1");
            let volume = if log_setting.is_none() { volume.cbrt() } else { volume };
            // Dev hook: YTM_MUTE starts silent and never persists the volume.
            let volume = if std::env::var_os("YTM_MUTE").is_some() { 0.0 } else { volume };

            let device = destination::Destination::parse(&cc.storage.and_then(|s| s.get_string("output_device")).unwrap_or_default());
            // Before the audio engine, which looks for picked network speakers if it may.
            destination::set_allowed(cc.storage.and_then(|s| s.get_string("local_network")).is_some_and(|v| v == "1"));

            let (audio_tx, audio_rx) = unbounded();
            let audio = audio::spawn(volume, log_volume, device, audio_tx, wake);

            let data_dir = data_dir();
            let (resp_tx, resp_rx) = unbounded();
            let backend = backend::Backend::new(data_dir, resp_tx, audio.clone(), Arc::new(wake))?;

            egui_extras::install_image_loaders(&ctx);
            ctx.add_bytes_loader(Arc::new(images::HttpImages::new(backend.clone())));
            ctx.add_image_loader(Arc::new(images::AsyncImages::new(backend.clone())));

            // Which GL driver this is, for reports of drawing problems (Windows on ARM runs
            // GL through Mesa's D3D12 layer), and for the title bar's driver workaround, which
            // has to tell one Intel chip's driver from another's.
            let gl_vendor = cc.gl.as_ref().map(|gl| {
                use eframe::glow::HasContext;
                // SAFETY: plain string queries on the current context.
                let (vendor, renderer, version) =
                    unsafe { (gl.get_parameter_string(eframe::glow::VENDOR), gl.get_parameter_string(eframe::glow::RENDERER), gl.get_parameter_string(eframe::glow::VERSION)) };
                log::info!("gl: {renderer} ({version}, {vendor})");
                format!("{renderer} ({vendor})")
            });

            let (media_tx, media_rx) = unbounded();
            if let Some(h) = hwnd(cc) {
                appicon::set_hwnd(h);
                fullscreen::set_hwnd(h);
                // Weak: a strong hold kept the window from closing, and eframe ends its loop
                // only once it has, so Quit from the tray left the process running (#153).
                if let Some(window) = cc.winit_window().map(Arc::downgrade) {
                    fullscreen::set_drag(move || window.upgrade().is_some_and(|w| w.has_focus() && w.drag_window().is_ok()));
                }
                ui::set_titlebar_hwnd(h, gl_vendor.as_deref());
                ui::set_mini_hwnd(h);
                if !background {
                    ui::open_on_own_monitor(cc.storage, ctx.zoom_factor());
                }
                backdrop::prepare(h);
                // eframe sets only the small icon; the taskbar button wants the big one.
                appicon::set_window_icon(appicon::get(appicon::load(backend.data_dir())));
            }
            #[cfg(target_os = "linux")]
            if let Some(window) = cc.winit_window().map(Arc::downgrade) {
                fullscreen::set_linux_shape(move |rect| window.upgrade().is_some_and(|w| w.set_input_region(rect).is_ok()));
            }
            #[cfg(not(windows))]
            if let Some(window) = cc.winit_window().map(Arc::downgrade) {
                fullscreen::set_monitors(move || {
                    window
                        .upgrade()
                        .map(|w| {
                            w.available_monitors()
                                .map(|m| {
                                    let p = m.position();
                                    let s = m.size();
                                    let rect = egui::Rect::from_min_size(egui::pos2(p.x as f32, p.y as f32), egui::vec2(s.width as f32, s.height as f32));
                                    (rect, m.scale_factor() as f32)
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                });
            }
            #[cfg(target_os = "macos")]
            if let Ok(h) = raw_window_handle::HasWindowHandle::window_handle(cc)
                && let raw_window_handle::RawWindowHandle::AppKit(h) = h.as_raw()
            {
                ui::set_titlebar_view(h.ns_view.as_ptr());
            }
            // Settings… (⌘,), Close (⌘W), Quit and the Dock icon (see `macos`).
            #[cfg(target_os = "macos")]
            macos::install(wake);
            let media = Some(media::Media::new(hwnd(cc), media_tx, media::Direct::new(audio.clone()), wake));

            if let Some(rs) = &cc.wgpu_render_state {
                let info = rs.adapter.get_info();
                log::info!("wgpu: {} ({:?}, driver {} {})", info.name, info.backend, info.driver, info.driver_info);
            }
            // The animated background needs the GPU context; without it the UI falls back
            // to a flat gradient.
            let shader = std::env::var_os("YTM_NO_SHADER").is_none();
            if let Some(gl) = &cc.gl {
                shader::install_glass(gl);
            }
            let bg = match (&cc.gl, &cc.wgpu_render_state) {
                (Some(gl), _) if shader => shader::Background::new(gl).map_err(|e| log::warn!("background shader unavailable: {e:#}")).ok(),
                (_, Some(rs)) if shader => Some(shader::Background::new_wgpu(rs)),
                _ => None,
            };

            Ok(Box::new(ui::App::new(
                backend,
                audio,
                ui::Channels { resp_rx, audio_rx, media_rx },
                media,
                bg,
                cc.storage,
                language,
            )))
        }),
    );
    // Start a fresh process on the other renderer: eframe's event loop and GPU state
    // cannot be reset after a failed start. Pass on this launch's arguments, such as a
    // jam link waiting to be joined.
    let relaunch_on = |on| {
        let args = renderer::retry_args(std::env::args_os().skip(1), on);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        std::env::current_exe().is_ok_and(|exe| update::start_after_exit_with_args(&exe, &args))
    };
    if let Err(error) = &run {
        match renderer {
            renderer::Renderer::Wgpu if renderer::retry().is_some() => {
                log::error!("renderer: {} fallback failed: {error}", renderer::api_name());
            }
            // A wgpu window that won't open (no adapter, say) would fail the same way at
            // every launch: go back to OpenGL for this one and the next.
            renderer::Renderer::Wgpu if !started.get() && matches!(error, eframe::Error::Wgpu(_)) => {
                log::error!("renderer: {} failed to start ({error}); switching back to OpenGL", renderer::api_name());
                let _ = renderer::save(&data_dir(), renderer::Renderer::OpenGl);
                if relaunch_on(renderer::Renderer::OpenGl) {
                    return Ok(());
                }
            }
            renderer::Renderer::OpenGl if renderer::retry().is_some() => {
                log::error!("renderer: OpenGL fallback failed: {error}");
            }
            renderer::Renderer::OpenGl if !started.get()
                && renderer::retry().is_none()
                && matches!(error, eframe::Error::Glutin(_) | eframe::Error::NoGlutinConfigs(..) | eframe::Error::OpenGL(_))
                && renderer::available() =>
            {
                log::warn!("renderer: OpenGL failed to start ({error}); trying {}", renderer::api_name());
                if relaunch_on(renderer::Renderer::Wgpu) {
                    return Ok(());
                }
            }
            _ => log::error!("failed to start: {error}"),
        }
        log::logger().flush();
        // Only when the window never came up: an error later on (a failed `swap_buffers`
        // an hour in) isn't a start that failed.
        if !started.get() {
            show_startup_error(&error.to_string(), background);
        }
    }
    run
}

fn should_show_startup_dialog(background: bool, display: bool) -> bool {
    !background && display
}

fn has_display() -> bool {
    #[cfg(target_os = "linux")]
    {
        ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY", "YTM_WAYLAND_DISPLAY"]
            .iter()
            .any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

fn startup_error_description(error: &str, log: Option<&std::path::Path>) -> String {
    match log {
        Some(path) => format!("{error}\n\n{}", tr!("window-startup-error-log", path = path.display().to_string())),
        None => error.to_owned(),
    }
}

fn show_startup_error(error: &str, background: bool) {
    if !should_show_startup_dialog(background, has_display()) {
        return;
    }
    // `run_native` may fail before its creation callback initializes localization.
    i18n::init(None);
    let log = log_file_path().filter(|path| path.exists());
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(tr!("window-startup-error-title"))
        .set_description(startup_error_description(error, log.as_deref()))
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

fn log_file_path() -> Option<std::path::PathBuf> {
    if let Some(path) = std::env::var_os("YTM_LOG").filter(|p| !p.is_empty()) {
        return Some(path.into());
    }
    if cfg!(debug_assertions) {
        return None;
    }
    Some(data_dir().join("aeri.log"))
}

#[cfg(windows)]
fn hwnd(cc: &eframe::CreationContext) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

#[cfg(not(windows))]
fn hwnd(_: &eframe::CreationContext) -> Option<*mut std::ffi::c_void> {
    None
}

/// Makes the last run's `aeri.log` in `dir` its `aeri.prev.log`. Versions before the rename
/// to Aeri called them `ytm-rs.log` and `ytm-rs.prev.log`: after an update the last run's is
/// kept under the new name, and what's left of the old ones goes, so a stale one isn't sent
/// with a bug report.
fn keep_last_log(dir: &std::path::Path) {
    let (log, old) = (dir.join("aeri.log"), dir.join("ytm-rs.log"));
    let last = if log.exists() { &log } else { &old };
    let _ = std::fs::rename(last, dir.join("aeri.prev.log"));
    let _ = std::fs::remove_file(&old);
    let _ = std::fs::remove_file(dir.join("ytm-rs.prev.log"));
}

/// Writes what it's given to `to` without what's the user's own: the log is attached to bug
/// reports, which anyone can read. The home folder, often named for its owner, is `~`, and the
/// addresses in network errors, which have the title a lyrics search was for, are left out.
struct Private<W> {
    to: W,
    home: String,
}

impl<W: std::io::Write> std::io::Write for Private<W> {
    /// The logger hands over a whole line at a time.
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut line = ui::without_urls(String::from_utf8_lossy(buf).into_owned());
        // As it is, as `{:?}` writes it, and as a file's address has it. (`/` is no one's.)
        if self.home.len() > 1 {
            for home in [self.home.replace('\\', "\\\\"), self.home.replace('\\', "/"), self.home.clone()] {
                line = line.replace(&home, "~");
            }
        }
        self.to.write_all(line.as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

/// Only the user gets into `dir`, the app's own data folder: the listening history, the
/// settings and the log are in it, and a home folder may be open to the computer's others.
#[cfg(unix)]
fn keep_private(dir: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let set = std::fs::create_dir_all(dir).and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)));
    if let Err(e) = set {
        log::warn!("couldn't keep {} from other users: {e}", dir.display());
    }
}

/// Log to stderr in debug builds; release builds have no console, so log to a file
/// next to the settings (overwritten each launch).
fn init_logging() {
    let mut builder = env_logger::Builder::from_env(
        // A test build can be made more talkative: YTM_DEFAULT_LOG=warn,ytm_rs=debug cargo build.
        // The Discord crate warns on every failed connect, and we retry every 15 s while Discord
        // is closed, which would bury the rest of the log.
        env_logger::Env::default().default_filter_or(option_env!("YTM_DEFAULT_LOG").unwrap_or("warn,ytm_rs=info,discord_rich_presence=error")),
    );
    if let Some(path) = log_file_path() {
        if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(dir);
        }
        // The last run's log too: reopening the app after a problem would otherwise wipe it.
        if std::env::var_os("YTM_LOG").is_none_or(|v| v.is_empty()) {
            keep_last_log(&data_dir());
        }
        if let Ok(file) = std::fs::File::create(&path) {
            let home = directories::BaseDirs::new().map(|d| d.home_dir().to_string_lossy().into_owned());
            builder.target(env_logger::Target::Pipe(Box::new(Private { to: file, home: home.unwrap_or_default() })));
        }
    }
    builder.init();
    // Panics in the log too: the default hook only writes to stderr, which an app opened
    // from the menu doesn't have, and some panics end the app.
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("thread '{}' {info}", std::thread::current().name().unwrap_or("<unnamed>"));
        default(info);
    }));
    #[cfg(windows)]
    log_native_crashes();
}

/// A crash in native code (a graphics or audio driver, a C library) isn't a panic: Windows
/// ends the app, and only Event Viewer says why (#219). This puts the error and the DLL
/// it was in into the log first, then lets Windows carry on as before.
#[cfg(windows)]
fn log_native_crashes() {
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
    use windows::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};
    unsafe extern "system" fn crashed(info: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: Windows hands over valid pointers (or null); the module lookup only reads.
        unsafe {
            if let Some(rec) = info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) {
                let at = rec.ExceptionAddress as usize;
                let mut module = HMODULE::default();
                let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
                let (dll, offset) = if GetModuleHandleExW(flags, windows::core::PCWSTR(at as *const u16), &mut module).is_ok() {
                    let mut name = [0u16; 260];
                    let n = GetModuleFileNameW(Some(module), &mut name) as usize;
                    (String::from_utf16_lossy(&name[..n]), at - module.0 as usize)
                } else {
                    ("unknown module".to_owned(), at)
                };
                log::error!("crash: exception {:#010x} in {dll} at +{offset:#x}", rec.ExceptionCode.0 as u32);
                log::logger().flush();
            }
        }
        // EXCEPTION_CONTINUE_SEARCH: Windows ends the app and records it, as without this.
        0
    }
    // SAFETY: a plain function pointer, set once at startup.
    unsafe { SetUnhandledExceptionFilter(Some(crashed)) };
}

/// Settings, caches and the sign-in: `data` beside the portable build's exe, else the
/// user's app data. Dev hook: YTM_DATA_DIR runs on a separate profile.
/// Whether the desktop session and this run's window use Wayland. The window can use
/// XWayland for desktop features that need X11 window controls.
static WAYLAND: OnceLock<(bool, bool)> = OnceLock::new();

/// The desktop session is Wayland, whatever kind of window the app has: apps can't
/// watch for keys in the background there.
pub fn wayland_session() -> bool {
    WAYLAND.get().is_some_and(|w| w.0)
}

/// Milliseconds since 1970, by the system clock (0 should it be set before then).
pub fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Seconds since 1970, by the system clock.
pub fn unix_secs() -> u64 {
    unix_ms() / 1000
}

/// This run's window is a Wayland one (known before the window exists).
pub fn wayland_window() -> bool {
    WAYLAND.get().is_some_and(|w| w.1)
}

/// Whether to open an X11 window in a Wayland session: with Close to tray or "Keep on top
/// on Wayland" on. A Wayland window can't hide itself, come back when asked or stay above
/// others (winit ignores the window level there); an X11 window (through XWayland) can.
fn use_x11(wayland: bool, x11: bool, wanted: bool, keep_wayland: bool) -> bool {
    wayland && x11 && wanted && !keep_wayland
}

/// Whether the switch `key` was last saved on: read from the settings file itself, since
/// this is decided before the window, and so the settings, exist.
fn saved_on(app_ron: &str, key: &str) -> bool {
    app_ron.split_whitespace().collect::<String>().contains(&format!("\"{key}\":\"1\""))
}

/// Linux: every few minutes, give the system back the memory glibc keeps after it's freed
/// (#107). Two heaps and the early release of big blocks (`main`) leave the small pieces:
/// glibc only shrinks a heap from its end, so a freed page between live ones stays with
/// the app until a trim. A trim is glibc walking its heaps, on its own thread.
fn trim_heap_periodically() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    std::thread::Builder::new()
        .name("heap-trim".into())
        .spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(180));
            trim::heap();
        })
        .ok();
}

/// Linux: note what the session is, and pick the window system for this run. Called
/// first thing, before any thread starts. Dev hook: `YTM_WAYLAND` keeps the Wayland window.
fn settle_window_system() {
    if !cfg!(target_os = "linux") {
        return;
    }
    // A restart starts the new copy with this run's environment, switch included: undo it
    // first, so the new run still knows the session is Wayland and decides afresh.
    if let Some(d) = std::env::var_os("YTM_WAYLAND_DISPLAY") {
        // SAFETY: as below, nothing else is running yet.
        unsafe {
            std::env::set_var("WAYLAND_DISPLAY", d);
            // What the session was before the last run's switch, when it kept that.
            match std::env::var_os(open::ORIG_XDG_SESSION_TYPE) {
                Some(v) => std::env::set_var("XDG_SESSION_TYPE", v),
                None => std::env::set_var("XDG_SESSION_TYPE", "wayland"),
            }
            match std::env::var_os(open::ORIG_GDK_BACKEND) {
                Some(v) => std::env::set_var("GDK_BACKEND", v),
                None => std::env::remove_var("GDK_BACKEND"),
            }
            std::env::remove_var("YTM_WAYLAND_DISPLAY");
            std::env::remove_var(open::ORIG_XDG_SESSION_TYPE);
            std::env::remove_var(open::ORIG_GDK_BACKEND);
        }
    }
    let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    let wayland = set("WAYLAND_DISPLAY") || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland");
    let saved = std::fs::read_to_string(data_dir().join("app.ron")).unwrap_or_default();
    let wanted = saved_on(&saved, "close_to_tray") || saved_on(&saved, "mini_x11");
    let x11 = use_x11(wayland, set("DISPLAY"), wanted, set("YTM_WAYLAND"));
    if x11 {
        log::info!("window: X11 (XWayland), for Close to tray or Keep on top on Wayland");
        // SAFETY: nothing else is running yet (no thread has been started), so nothing
        // reads the environment while it changes. winit picks Wayland whenever
        // WAYLAND_DISPLAY is set; GTK (the sign-in window) goes by GDK_BACKEND.
        unsafe {
            if let Some(d) = std::env::var_os("WAYLAND_DISPLAY") {
                std::env::set_var("YTM_WAYLAND_DISPLAY", d);
            }
            // Kept for what we start to open a link or a file: the opener (a Flatpak browser)
            // needs the session as it was, not ours. Unset stays unset (nothing kept).
            for (key, kept) in [("XDG_SESSION_TYPE", open::ORIG_XDG_SESSION_TYPE), ("GDK_BACKEND", open::ORIG_GDK_BACKEND)] {
                match std::env::var_os(key) {
                    Some(v) => std::env::set_var(kept, v),
                    None => std::env::remove_var(kept),
                }
            }
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("WAYLAND_SOCKET");
            std::env::set_var("XDG_SESSION_TYPE", "x11");
            std::env::set_var("GDK_BACKEND", "x11");
        }
    }
    let _ = WAYLAND.set((wayland, wayland && !x11));
}

pub fn data_dir() -> std::path::PathBuf {
    if let Some(d) = std::env::var_os("YTM_DATA_DIR") {
        return d.into();
    }
    if let Some(dir) = update::portable_dir() {
        return dir.join("data");
    }
    directories::ProjectDirs::from("", "", "ytm-rs").expect("no home directory").data_dir().to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::{Private, keep_last_log, saved_on, should_show_startup_dialog, startup_error_description, use_x11};
    use std::path::Path;

    #[test]
    fn the_log_leaves_out_the_users_home_and_searches() {
        use std::io::Write;
        let logged = |home: &str, line: &str| {
            let mut log = Private { to: Vec::new(), home: home.into() };
            log.write_all(line.as_bytes()).unwrap();
            String::from_utf8(log.to).unwrap()
        };
        let home = r"C:\Users\Zoë";
        assert_eq!(logged(home, "saved C:\\Users\\Zoë\\Music\\a.opus, Zoë\n"), "saved ~\\Music\\a.opus, Zoë\n");
        assert_eq!(logged(home, &format!("{:?}", Path::new(r"C:\Users\Zoë\a"))), r#""~\\a""#);
        assert_eq!(logged(home, "file:///C:/Users/Zoë/a"), "file:///~/a");
        assert_eq!(logged("/home/zoe", "open /home/zoe/.local/share: denied"), "open ~/.local/share: denied");
        assert_eq!(logged("/home/zoe", "lrclib: timed out for url (https://a.example/s?track_name=Song)\n"), "lrclib: timed out\n");
        assert_eq!(logged("/", "a/b"), "a/b");
        assert_eq!(logged("", "a/b"), "a/b");
    }

    #[cfg(unix)]
    #[test]
    fn the_data_folder_is_the_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ytm-rs-test-private-{}", std::process::id()));
        let mode = || std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        // New, and one that was open to others before.
        super::keep_private(&dir);
        assert_eq!(mode(), 0o700);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        super::keep_private(&dir);
        assert_eq!(mode(), 0o700);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_x11_window_on_wayland_only_when_wanted() {
        assert!(use_x11(true, true, true, false));
        // Not without a setting asking for it, without XWayland, off Wayland, or when asked not to.
        assert!(!use_x11(true, true, false, false));
        assert!(!use_x11(true, false, true, false));
        assert!(!use_x11(false, true, true, false));
        assert!(!use_x11(true, true, true, true));
    }

    #[test]
    fn the_saved_settings_are_read_from_the_settings_file() {
        let ron = "{\n    \"play_songs\": \"1\",\n    \"close_to_tray\": \"1\",\n    \"mini_x11\": \"0\",\n}";
        assert!(saved_on(ron, "close_to_tray"));
        assert!(!saved_on(ron, "mini_x11"));
        assert!(saved_on("{\n    \"mini_x11\": \"1\",\n}", "mini_x11"));
        assert!(!saved_on("", "close_to_tray"));
    }

    #[test]
    fn startup_dialog_skips_background_and_headless_launches() {
        assert!(should_show_startup_dialog(false, true));
        assert!(!should_show_startup_dialog(true, true));
        assert!(!should_show_startup_dialog(false, false));
    }

    #[test]
    fn startup_error_description_includes_log_path_only_when_present() {
        assert_eq!(startup_error_description("OpenGL 2.0 required", None), "OpenGL 2.0 required");
        let with_log = startup_error_description("OpenGL 2.0 required", Some(Path::new("/tmp/aeri.log")));
        assert!(with_log.contains("OpenGL 2.0 required"));
        assert!(with_log.contains("/tmp/aeri.log"));
    }

    /// The files in a folder that had `before` in it, once a launch has set the last log aside.
    fn after_keep_last_log(name: &str, before: &[(&str, &str)]) -> Vec<(String, String)> {
        let dir = std::env::temp_dir().join(format!("ytm-last-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, text) in before {
            std::fs::write(dir.join(file), text).unwrap();
        }
        keep_last_log(&dir);
        let mut after: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| (e.file_name().into_string().unwrap(), std::fs::read_to_string(e.path()).unwrap()))
            .collect();
        after.sort();
        let _ = std::fs::remove_dir_all(&dir);
        after
    }

    fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect()
    }

    #[test]
    fn no_last_log_in_a_fresh_folder() {
        assert_eq!(after_keep_last_log("fresh", &[]), files(&[]));
    }

    #[test]
    fn the_last_log_before_the_rename_is_kept_under_the_new_name() {
        let after = after_keep_last_log("old", &[("ytm-rs.log", "last"), ("ytm-rs.prev.log", "before")]);
        assert_eq!(after, files(&[("aeri.prev.log", "last")]));
    }

    #[test]
    fn old_log_names_go_when_there_is_a_new_one() {
        let before = [("aeri.log", "last"), ("aeri.prev.log", "before"), ("ytm-rs.log", "old"), ("ytm-rs.prev.log", "older")];
        assert_eq!(after_keep_last_log("both", &before), files(&[("aeri.prev.log", "last")]));
    }

    #[test]
    fn each_launch_keeps_the_last_log() {
        let after = after_keep_last_log("later", &[("aeri.log", "last"), ("aeri.prev.log", "before")]);
        assert_eq!(after, files(&[("aeri.prev.log", "last")]));
    }

    #[test]
    fn keeping_the_last_log_leaves_other_files_alone() {
        let others = [("app.ron", "settings"), ("worker.log", "sing"), ("ytm-rs.log.txt", "a copy")];
        let after = after_keep_last_log("others", &[others[0], others[1], ("ytm-rs.log", "last"), others[2]]);
        assert_eq!(after, files(&[("aeri.prev.log", "last"), others[0], others[1], others[2]]));
    }
}
