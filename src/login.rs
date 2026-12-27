//! "Sign in with Google" and "Sign in to Spotify" windows.
//!
//! Opens the service's normal sign-in page in the system webview (WebView2 on Windows,
//! WKWebView on macOS, WebKitGTK on Linux), waits until the flow lands on the app's
//! site, then hands the session cookies (HttpOnly ones included) to the app.
//!
//! The window runs in a child process (`ytm-rs --login <dir>`): tao and winit crash
//! when both pump windows in one process (STATUS_FATAL_USER_CALLBACK_EXCEPTION), and a
//! separate process also returns all webview memory to the OS once sign-in ends.

use std::path::PathBuf;

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::window::WindowBuilder;
use wry::{PageLoadEvent, WebContext, WebViewBuilder};

/// Which sign-in.
#[derive(Clone, Copy)]
pub enum Site {
    /// youtube.com, for YouTube Music.
    Google,
    /// open.spotify.com, for the Spotify transfer.
    Spotify,
}

impl Site {
    fn flag(self) -> &'static str {
        match self {
            Site::Google => FLAG,
            Site::Spotify => SPOTIFY_FLAG,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Site::Google => crate::tr!("login-youtube"),
            Site::Spotify => crate::tr!("transfer-sign-in-spotify"),
        }
    }

    fn start(self) -> &'static str {
        match self {
            Site::Google => "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F",
            Site::Spotify => "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
        }
    }

    /// Where the flow lands once signed in.
    fn home(self) -> &'static str {
        match self {
            Site::Google => "https://music.youtube.com/",
            Site::Spotify => "https://open.spotify.com/",
        }
    }

    /// The cookie that only a signed-in session has.
    fn session_cookie(self) -> &'static str {
        match self {
            Site::Google => "SAPISID",
            Site::Spotify => "sp_dc",
        }
    }
}

pub enum Outcome {
    /// Google: the `Cookie` header value for youtube.com. Spotify: the `sp_dc` cookie's value.
    Cookie(String),
    Cancelled,
    Failed(String),
}

/// Safari's user agent (macOS always reports 10_15_7 here, whatever the version).
#[cfg(target_os = "macos")]
const SAFARI_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// Command-line flags that make the binary run only a sign-in window.
pub const FLAG: &str = "--login";
pub const SPOTIFY_FLAG: &str = "--login-spotify";

/// Show the sign-in window in a child process; `done` is called exactly once.
pub fn spawn(site: Site, profile_dir: PathBuf, done: impl FnOnce(Outcome) + Send + 'static) {
    std::thread::Builder::new()
        .name("login".into())
        .spawn(move || {
            let res = std::env::current_exe().and_then(|exe| {
                let mut cmd = std::process::Command::new(exe);
                crate::proxy::pass_to(&mut cmd);
                webkit_env(&mut cmd);
                cmd.arg(site.flag())
                    .arg(&profile_dir)
                    .arg(crate::i18n::current())
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped());
                let mut child = cmd.spawn()?;
                if let Some(stderr) = child.stderr.take() {
                    log_stderr("sign-in window", stderr);
                }
                child.wait_with_output()
            });
            done(match res {
                Err(e) => Outcome::Failed(format!("could not start sign-in window: {e}")),
                Ok(out) => {
                    let text = String::from_utf8_lossy(&out.stdout);
                    let line = text.lines().last().unwrap_or_default();
                    if let Some(c) = line.strip_prefix("cookie ") {
                        Outcome::Cookie(c.to_owned())
                    } else if let Some(e) = line.strip_prefix("failed ") {
                        Outcome::Failed(e.to_owned())
                    } else if line == "cancelled" {
                        Outcome::Cancelled
                    } else {
                        Outcome::Failed(format!("sign-in window exited unexpectedly ({})", out.status))
                    }
                }
            })
        })
        .expect("spawn login thread");
}

/// What a webview window's process writes to stderr, in the log as it comes: WebKitGTK,
/// GTK and GStreamer say there why a page hangs or stays blank ("GStreamer element
/// autoaudiosink not found", #625), which nothing else shows. Read on its own thread, so
/// the window's outcome never waits for its helpers to let go of stderr.
pub fn log_stderr(window: &'static str, stderr: impl std::io::Read + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("window-stderr".into())
        .spawn(move || watch_stderr(stderr, |m| log::info!("{window}: {m}")));
    if let Err(e) = spawned {
        log::debug!("{window}: stderr not read: {e}");
    }
}

/// Reads stderr to its end, a line at a time and only its start, and hands on each
/// diagnostic it knows, once. Anything else can quote the page's addresses, cookies or
/// account, so it's only counted.
fn watch_stderr(stderr: impl std::io::Read, mut log: impl FnMut(&str)) {
    use std::io::{BufRead, Read};
    const LONGEST: u64 = 1024;
    const MOST: usize = 20;
    let mut r = std::io::BufReader::new(stderr);
    let mut line = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut other = 0;
    loop {
        line.clear();
        match (&mut r).take(LONGEST).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        // A longer line: the rest of it goes unread.
        if line.last() != Some(&b'\n') && r.skip_until(b'\n').is_err() {
            break;
        }
        let text = String::from_utf8_lossy(&line);
        if text.trim().is_empty() {
            continue;
        }
        match diagnostic(text.trim()) {
            Some(d) if seen.contains(&d) => {}
            Some(d) if seen.len() < MOST => {
                log(&d);
                seen.push(d);
            }
            _ => other += 1,
        }
    }
    if other > 0 {
        log(&format!("{other} other line(s) not shown: they can quote the page's addresses, cookies or account"));
    }
}

/// A stderr line we know, in words that can't carry anything from the page: names are
/// only repeated when they're on these lists.
fn diagnostic(line: &str) -> Option<String> {
    const ELEMENTS: &[&str] = &[
        "autoaudiosink", "autovideosink", "pulsesink", "pipewiresink", "alsasink", "fakesink", "fakeaudiosink", "fakevideosink",
        "appsink", "appsrc", "playbin", "playbin3", "decodebin", "decodebin3", "uridecodebin", "uridecodebin3",
        "audioconvert", "audioresample", "volume", "videoconvert", "videoscale",
    ];
    const PROCESSES: &[&str] = &["WebKitWebProcess", "WebKitNetworkProcess", "WebKitGPUProcess", "ytm-rs"];
    const DOMAINS: &[&str] = &["GLib", "GLib-GObject", "GLib-GIO", "GLib-Net", "Gtk", "Gdk", "GStreamer", "WebKit", "libsoup", "Pango", "Atk", "dconf"];
    if let Some((_, rest)) = line.split_once("GStreamer element ") {
        let element = rest.split_once(" not found")?.0;
        let element = if ELEMENTS.contains(&element) { element } else { "(name not shown)" };
        return Some(format!("GStreamer element {element} not found: a GStreamer plugins package is missing (autoaudiosink is in gst-plugins-good)"));
    }
    if line.contains("Failed to create GBM buffer") {
        return Some("WebKit couldn't create a GBM buffer; WEBKIT_DISABLE_DMABUF_RENDERER=1 may help".into());
    }
    if line.contains("EGL display") {
        return Some("WebKit couldn't open an EGL display".into());
    }
    if line.contains("Error 71 (Protocol error)") {
        return Some("Wayland protocol error 71: the window lost its connection to the compositor".into());
    }
    // GLib's own form, "(WebKitWebProcess:6120): GLib-GObject-CRITICAL **: …": who and how
    // bad, not what.
    let (who, rest) = line.strip_prefix('(')?.split_once("): ")?;
    let (process, _) = who.split_once(':')?;
    let (domain, level) = rest.split_once(" **")?.0.rsplit_once('-')?;
    (PROCESSES.contains(&process) && DOMAINS.contains(&domain) && matches!(level, "CRITICAL" | "WARNING" | "ERROR"))
        .then(|| format!("{process}: {domain} {level} (what it said isn't shown)"))
}

/// For a webview window's process. WebKitGTK's DMA-BUF renderer draws nothing at all
/// with NVIDIA's own driver on many cards, so the window stays blank: there it draws
/// the older way. `WEBKIT_DISABLE_DMABUF_RENDERER=0` keeps it.
pub fn webkit_env(cmd: &mut std::process::Command) {
    const VAR: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    if cfg!(target_os = "linux") && std::env::var_os(VAR).is_none() && std::path::Path::new("/proc/driver/nvidia/version").exists() {
        cmd.env(VAR, "1");
    }
}

/// Entry point of the child process: run the window and report on stdout.
pub fn child_main(site: Site, profile_dir: PathBuf) {
    match run(site, profile_dir) {
        Ok(Outcome::Cookie(c)) => println!("cookie {c}"),
        Ok(Outcome::Cancelled) => println!("cancelled"),
        Ok(Outcome::Failed(e)) => println!("failed {e}"),
        Err(e) => println!("failed {e:#}"),
    }
}

/// Put the webview in its window. On Linux it goes in the GTK box tao made for it:
/// wry's plain `build` only works with an X11 window that already exists, and these
/// start hidden (and Wayland has no such window at all).
pub fn build_in<'a>(builder: WebViewBuilder<'a>, window: &'a tao::window::Window) -> wry::Result<wry::WebView> {
    #[cfg(target_os = "linux")]
    {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("tao makes a vbox by default"))
    }
    #[cfg(not(target_os = "linux"))]
    builder.build(window)
}

/// The cookies the browser would send to `url`.
#[cfg(not(target_os = "macos"))]
fn cookies_for(webview: &wry::WebView, url: &str) -> wry::Result<Vec<wry::cookie::Cookie<'static>>> {
    webview.cookies_for_url(url)
}

/// On macOS wry's `cookies_for_url` keeps only cookies set for exactly the page's host, so
/// Google's, set for `.youtube.com`, never came back and signing in never finished.
#[cfg(target_os = "macos")]
fn cookies_for(webview: &wry::WebView, url: &str) -> wry::Result<Vec<wry::cookie::Cookie<'static>>> {
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
    Ok(webview.cookies()?.into_iter().filter(|c| c.domain().is_some_and(|d| domain_matches(&host, d))).collect())
}

/// Whether a cookie for `domain` (".youtube.com", "youtube.com", "music.youtube.com")
/// goes to `host`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn domain_matches(host: &str, domain: &str) -> bool {
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    !domain.is_empty() && (host == domain || host.ends_with(&format!(".{domain}")))
}

/// Delete the webview profile so the next sign-in starts fresh (on sign-out, and after
/// signing in). The browser processes can hold its files for a moment after the
/// window closes, so it tries again for a few seconds; blocks meanwhile.
pub fn forget(profile_dir: &std::path::Path) {
    for tries in 1..=10 {
        match std::fs::remove_dir_all(profile_dir) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) if tries == 10 => log::warn!("couldn't delete the sign-in window's profile {}: {e}", profile_dir.display()),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(500)),
        }
    }
}

/// WKWebView has no profile folder (wry ignores the context's on macOS), so each
/// profile gets a data store of its own (macOS 14+; older ones share the default),
/// named by an id kept in the folder. `forget` deletes the folder, so the next sign-in
/// starts from a fresh store.
#[cfg(target_os = "macos")]
fn store_id(profile_dir: &std::path::Path) -> [u8; 16] {
    use sha1::Digest;
    let file = profile_dir.join("store-id");
    if let Ok(saved) = std::fs::read(&file)
        && let Ok(id) = <[u8; 16]>::try_from(saved.as_slice())
    {
        return id;
    }
    let seed = format!("{} {:?} {}", profile_dir.display(), std::time::SystemTime::now(), std::process::id());
    let mut id = [0u8; 16];
    id.copy_from_slice(&sha1::Sha1::digest(seed)[..16]);
    let _ = std::fs::create_dir_all(profile_dir);
    let _ = std::fs::write(&file, id);
    id
}

/// The sign-in process's menu bar: an Edit menu, so the standard editing shortcuts reach
/// the page, and ⌘W to close the window. Kept alive by the caller for as long as it runs.
#[cfg(target_os = "macos")]
fn edit_menu() -> Option<tray_icon::menu::Menu> {
    use tray_icon::menu::{Menu, PredefinedMenuItem as Item, Submenu};
    // macOS titles the first menu with the app's name, whatever it's given.
    let app = Submenu::with_items("", true, &[&Item::close_window(None)]).ok()?;
    let edit = Submenu::with_items(
        crate::tr!("login-menu-edit"),
        true,
        &[
            &Item::undo(None),
            &Item::redo(None),
            &Item::separator(),
            &Item::cut(None),
            &Item::copy(None),
            &Item::paste(None),
            &Item::select_all(None),
        ],
    )
    .ok()?;
    let menu = Menu::with_items(&[&app, &edit]).ok()?;
    menu.init_for_nsapp();
    Some(menu)
}

fn run(site: Site, profile_dir: PathBuf) -> anyhow::Result<Outcome> {
    let mut event_loop = EventLoopBuilder::<()>::with_user_event().build();

    let window = WindowBuilder::new()
        .with_title(site.title())
        .with_inner_size(tao::dpi::LogicalSize::new(480.0, 720.0))
        .build(&event_loop)?;
    // macOS hands ⌘V, ⌘C, ⌘X, ⌘A and ⌘Z to a web view only through the app's Edit
    // menu, and this process had none, so an email or password couldn't be pasted.
    #[cfg(target_os = "macos")]
    let _menu = edit_menu();

    let proxy = event_loop.create_proxy();
    #[cfg(target_os = "macos")]
    let store = store_id(&profile_dir);
    let mut context = WebContext::new(Some(profile_dir));
    let builder = WebViewBuilder::new_with_web_context(&mut context);
    #[cfg(target_os = "macos")]
    let builder = {
        use wry::WebViewBuilderExtDarwin;
        // WKWebView's own user agent has no "Version/… Safari/…", so YouTube Music takes it
        // for an unknown browser and shows "not optimized for your browser" instead of the
        // site. Say it's Safari, which is the engine it is.
        builder.with_data_store_identifier(store).with_user_agent(SAFARI_UA)
    };
    // Google binds a sign-in from a browser that offers device-bound sessions to a key
    // only that browser holds (`__Secure-1PSIDRTS`, renewed every 10 minutes), so the
    // copy the app takes stops working after some hours. Without them Google signs in
    // the way it does Firefox and Safari, and the copy lasts.
    let webview = build_in(
        crate::proxy::webview(builder, matches!(site, Site::Google))
            .with_url(site.start())
            .with_on_page_load_handler(move |ev, url| {
                if matches!(ev, PageLoadEvent::Finished) && url.starts_with(site.home()) {
                    let _ = proxy.send_event(());
                }
            }),
        &window,
    )?;

    let mut outcome = Outcome::Cancelled;
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(()) => match cookies_for(&webview, site.home()) {
                Ok(cookies) => {
                    // Landing there while signed out also fires this; only a signed-in
                    // session has the session cookie (SAPISID, sp_dc).
                    if let Some(c) = cookies.iter().find(|c| c.name() == site.session_cookie()) {
                        outcome = Outcome::Cookie(match site {
                            Site::Spotify => c.value().to_owned(),
                            Site::Google => cookies.iter().map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; "),
                        });
                        *flow = ControlFlow::Exit;
                    }
                }
                Err(e) => {
                    outcome = Outcome::Failed(format!("could not read cookies: {e}"));
                    *flow = ControlFlow::Exit;
                }
            },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
    drop(webview);
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::domain_matches;

    #[test]
    fn only_known_window_errors_reach_the_log_and_in_our_words() {
        let long = "x".repeat(5000);
        let mut stderr = format!(
            "GStreamer element autoaudiosink not found. Please install it\n\n\
            (WebKitWebProcess:6120): GLib-GObject-CRITICAL **: 22:29:05.005: invalid (NULL) pointer instance\n\
            (WebKitWebProcess:6121): GLib-GObject-CRITICAL **: 22:29:05.006: SAPISID=secret\n\
            {long}GStreamer element secret not found\n\
            GStreamer element pulsesink not found\n\
            GStreamer element 0123456789abcdef0123456789abcdef not found\n\
            Cookie: SAPISID=secret; SID=secret\n\
            (x:1): SAPISID=secret-WARNING **: token\n\
            (secret:1): GLib-WARNING **: token\n\
            (WebKitWebProcess:1): secret-WARNING **: token\n\
            GStreamer element autoaudiosink not found. Please install it\n"
        )
        .into_bytes();
        stderr.extend_from_slice(b"\xff\xfe SID=\xc3 secret\n");
        stderr.extend_from_slice(b"Failed to create GBM buffer of size 480x720: Invalid argument");
        let mut logged = Vec::new();
        super::watch_stderr(&stderr[..], |m| logged.push(m.to_owned()));
        assert_eq!(
            logged,
            [
                "GStreamer element autoaudiosink not found: a GStreamer plugins package is missing (autoaudiosink is in gst-plugins-good)",
                "WebKitWebProcess: GLib-GObject CRITICAL (what it said isn't shown)",
                "GStreamer element pulsesink not found: a GStreamer plugins package is missing (autoaudiosink is in gst-plugins-good)",
                "GStreamer element (name not shown) not found: a GStreamer plugins package is missing (autoaudiosink is in gst-plugins-good)",
                "WebKit couldn't create a GBM buffer; WEBKIT_DISABLE_DMABUF_RENDERER=1 may help",
                "6 other line(s) not shown: they can quote the page's addresses, cookies or account",
            ]
        );
        let mut none = Vec::new();
        super::watch_stderr(&b""[..], |m| none.push(m.to_owned()));
        assert!(none.is_empty());
    }

    #[test]
    fn parent_domain_cookies_go_to_subdomains() {
        assert!(domain_matches("music.youtube.com", ".youtube.com"));
        assert!(domain_matches("music.youtube.com", "youtube.com"));
        assert!(domain_matches("music.youtube.com", "music.youtube.com"));
        assert!(!domain_matches("music.youtube.com", "accounts.google.com"));
        assert!(!domain_matches("music.youtube.com", "tube.com"));
        assert!(!domain_matches("evilyoutube.com", ".youtube.com"));
    }
}
