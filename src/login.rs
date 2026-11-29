//! "Sign in with Google" and "Sign in to Spotify" windows, plus TV LAN companion sign-in.
//!
//! On desktop, opens the service's normal sign-in page in the system webview (WebView2 on
//! Windows, WKWebView on macOS, WebKitGTK on Linux), waits until the flow lands on the
//! app's site, then hands the session cookies (HttpOnly ones included) to the app.
//!
//! On webOS TV (where no desktop webview exists), runs a local companion listener and
//! announces itself on the LAN so a nearby desktop `ytm-rs` instance can run the real
//! sign-in window for the TV — or the user can scan the TV's QR code to import cookies.

use std::path::{Path, PathBuf};

#[cfg(feature = "desktop")]
use tao::event::{Event, WindowEvent};
#[cfg(feature = "desktop")]
use tao::event_loop::{ControlFlow, EventLoopBuilder};
#[cfg(feature = "desktop")]
use tao::platform::run_return::EventLoopExtRunReturn;
#[cfg(feature = "desktop")]
use tao::window::WindowBuilder;
#[cfg(feature = "desktop")]
use wry::{PageLoadEvent, WebContext, WebViewBuilder};

/// Which sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// youtube.com, for YouTube Music.
    Google,
    /// open.spotify.com, for the Spotify transfer.
    Spotify,
}

impl Site {
    #[cfg(feature = "desktop")]
    fn flag(self) -> &'static str {
        match self {
            Site::Google => FLAG,
            Site::Spotify => SPOTIFY_FLAG,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Site::Google => crate::tr!("login-youtube"),
            Site::Spotify => crate::tr!("transfer-sign-in-spotify"),
        }
    }

    #[cfg(any(feature = "desktop", target_os = "ios"))]
    fn start(self) -> &'static str {
        match self {
            Site::Google => "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F",
            Site::Spotify => "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
        }
    }

    /// Where the flow lands once signed in.
    #[cfg(any(feature = "desktop", target_os = "ios"))]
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

    #[cfg_attr(feature = "desktop", allow(dead_code))]
    fn key(self) -> &'static str {
        match self {
            Site::Google => "google",
            Site::Spotify => "spotify",
        }
    }

    #[cfg(feature = "desktop")]
    fn from_key(s: &str) -> Option<Self> {
        match s {
            "google" => Some(Site::Google),
            "spotify" => Some(Site::Spotify),
            _ => None,
        }
    }
}

pub enum Outcome {
    /// Google: the `Cookie` header value for youtube.com. Spotify: the `sp_dc` cookie's value.
    Cookie(String),
    Cancelled,
    Failed(String),
}

/// A TV on the local network currently showing the sign-in QR modal.
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TvWaiting {
    pub addr: String,
    pub site: Site,
}

/// Safari's user agent (macOS always reports 10_15_7 here, whatever the version).
#[cfg(all(feature = "desktop", target_os = "macos"))]
const SAFARI_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// Command-line flags that make the binary run only a sign-in window.
pub const FLAG: &str = "--login";
pub const SPOTIFY_FLAG: &str = "--login-spotify";
pub const TV_FLAG: &str = "--login-tv";

pub const TV_PORT: u16 = 26541;
#[allow(dead_code)]
const DISCOVERY_PREFIX: &str = "YTM_RS_TV_V1";
#[allow(dead_code)]
const DISCOVERY_PING: &str = "YTM_RS_TV_PING";

/// Whether a cookie for `domain` (".youtube.com", "youtube.com", "music.youtube.com")
/// goes to `host`.
pub fn domain_matches(host: &str, domain: &str) -> bool {
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    !domain.is_empty() && (host == domain || host.ends_with(&format!(".{domain}")))
}

/// Normalize a user-typed TV address (e.g. `"192.168.1.8"`, `"http://192.168.1.8:26541/"`)
/// into `host:port`.
#[allow(dead_code)]
pub fn normalize_tv_addr(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    for prefix in ["http://", "https://"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
        }
    }
    if let Some((host_part, _)) = s.split_once('/') {
        s = host_part;
    }
    s = s.trim();
    if s.is_empty() || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let has_port = if s.starts_with('[') {
        s.contains("]:")
    } else {
        s.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok())
    };
    if has_port {
        Some(s.to_owned())
    } else {
        Some(format!("{s}:{TV_PORT}"))
    }
}

/// Parse user-supplied cookies from any common format:
/// 1. Netscape `cookies.txt` (tab-separated, `# Netscape HTTP Cookie File`)
/// 2. JSON array (`[{"name": ..., "value": ..., "domain": ...}]`)
/// 3. cURL (`-H 'cookie: ...'`, `-b '...'`) or fetch (`"cookie": "..."`)
/// 4. Raw `Cookie:` header (`SAPISID=...; SID=...`) or Spotify `sp_dc` value
#[cfg_attr(all(any(feature = "desktop", target_os = "ios"), not(test)), allow(dead_code))]
pub fn parse_cookie_input(site: Site, raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Please paste or import cookies before submitting.");
    }
    let target_host = match site {
        Site::Google => "music.youtube.com",
        Site::Spotify => "open.spotify.com",
    };

    // 1. JSON array export (Cookie-Editor, EditThisCookie, etc.).
    let cookie = if trimmed.starts_with('[') {
        let items: Vec<serde_json::Value> = serde_json::from_str(trimmed).map_err(|_| "Could not parse the JSON cookie export.")?;
        let mut pairs = Vec::new();
        for item in items {
            let Some(name) = item["name"].as_str() else { continue };
            let Some(value) = item["value"].as_str() else { continue };
            if let Some(domain) = item["domain"].as_str()
                && !domain_matches(target_host, domain)
            {
                continue;
            }
            if !name.is_empty() {
                pairs.push(format!("{name}={value}"));
            }
        }
        format_pairs(site, &pairs)?
    } else if looks_like_netscape(trimmed) {
        // 2. Netscape cookies.txt (7 tab-separated columns).
        let mut pairs = Vec::new();
        for line in trimmed.lines() {
            let line = line.strip_prefix("#HttpOnly_").unwrap_or(line).trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() >= 7 && domain_matches(target_host, cols[0]) && !cols[5].is_empty() {
                pairs.push(format!("{}={}", cols[5].trim(), cols[6].trim()));
            }
        }
        format_pairs(site, &pairs)?
    } else {
        // 3. cURL / fetch / Cookie: header / raw pairs.
        let extracted = extract_from_curl_or_header(trimmed);
        match site {
            Site::Google => extracted,
            Site::Spotify => {
                if let Some(sp_dc) = find_cookie_value(&extracted, "sp_dc") {
                    sp_dc.to_owned()
                } else if !extracted.contains(';') && !extracted.contains('=') && !extracted.contains(' ') {
                    extracted.trim_end_matches(';').to_owned()
                } else {
                    return Err("Missing sp_dc cookie in the pasted text.");
                }
            }
        }
    };

    if matches!(site, Site::Google) && find_cookie_value(&cookie, site.session_cookie()).is_none() {
        return Err("Missing SAPISID cookie. Use the desktop ytm-rs sign-in window or export signed-in YouTube Music cookies.");
    }
    if matches!(site, Site::Spotify) && cookie.is_empty() {
        return Err("Missing sp_dc cookie value.");
    }
    Ok(cookie)
}

#[cfg_attr(all(any(feature = "desktop", target_os = "ios"), not(test)), allow(dead_code))]
fn looks_like_netscape(s: &str) -> bool {
    s.contains("# Netscape HTTP Cookie File")
        || s.contains("#HttpOnly_")
        || s.lines().any(|l| !l.trim_start().starts_with('#') && l.split('\t').count() >= 7)
}

#[cfg_attr(all(any(feature = "desktop", target_os = "ios"), not(test)), allow(dead_code))]
fn format_pairs(site: Site, pairs: &[String]) -> Result<String, &'static str> {
    if pairs.is_empty() {
        return Err(match site {
            Site::Google => "No youtube.com cookies found in the imported file.",
            Site::Spotify => "No spotify.com cookies found in the imported file.",
        });
    }
    match site {
        Site::Google => Ok(pairs.join("; ")),
        Site::Spotify => pairs
            .iter()
            .find_map(|p| p.strip_prefix("sp_dc=").map(str::to_owned))
            .ok_or("Missing sp_dc cookie in the imported cookies."),
    }
}

#[cfg_attr(all(any(feature = "desktop", target_os = "ios"), not(test)), allow(dead_code))]
fn find_cookie_value<'a>(cookie: &'a str, name: &str) -> Option<&'a str> {
    cookie.split(';').find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        (k.trim() == name && !v.trim().is_empty()).then_some(v.trim())
    })
}

#[cfg_attr(all(any(feature = "desktop", target_os = "ios"), not(test)), allow(dead_code))]
fn extract_from_curl_or_header(raw: &str) -> String {
    let trimmed = raw.trim();
    // Search for `-H 'cookie: ...'`, `-b '...'`, or `"cookie": "..."` inside cURL / fetch snippets.
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("curl ") || lower.starts_with("fetch(") {
        for needle in ["cookie:", "cookie\":", "-b "] {
            let mut pos = 0;
            while let Some(idx) = lower[pos..].find(needle) {
                let match_start = pos + idx;
                let start = match_start + needle.len();
                let rest = trimmed[start..].trim_start();
                let preceding = trimmed[..match_start].trim_end().chars().next_back();
                let value = if let Some(after) = rest.strip_prefix('\'') {
                    after.split('\'').next().unwrap_or("")
                } else if let Some(after) = rest.strip_prefix('"') {
                    after.split('"').next().unwrap_or("")
                } else if let Some(q @ ('\'' | '"')) = preceding {
                    rest.split(q).next().unwrap_or("")
                } else {
                    rest.lines().next().unwrap_or("").trim()
                };
                if value.contains('=') {
                    return value.trim().to_owned();
                }
                pos = start;
            }
        }
    }
    trimmed
        .strip_prefix("Cookie:")
        .or_else(|| trimmed.strip_prefix("cookie:"))
        .unwrap_or(trimmed)
        .trim()
        .to_owned()
}

/// Delete the webview profile so the next sign-in starts fresh (on sign-out, and after
/// signing in). The browser processes can hold its files for a moment after the
/// window closes, so it tries again for a few seconds; blocks meanwhile.
pub fn forget(profile_dir: &Path) {
    for tries in 1..=10 {
        match std::fs::remove_dir_all(profile_dir) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) if tries == 10 => log::warn!("couldn't delete the sign-in window's profile {}: {e}", profile_dir.display()),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(500)),
        }
    }
}

// ------------------------------------------------------------------ desktop

/// Show the sign-in window in a child process; `done` is called exactly once.
#[cfg(feature = "desktop")]
pub fn spawn(site: Site, profile_dir: PathBuf, done: impl FnOnce(Outcome) + Send + 'static) {
    std::thread::Builder::new()
        .name("login".into())
        .spawn(move || {
            done(run_child(site, &profile_dir));
        })
        .expect("spawn login thread");
}

#[cfg(feature = "desktop")]
fn run_child(site: Site, profile_dir: &Path) -> Outcome {
    let res = std::env::current_exe().and_then(|exe| {
        let mut cmd = std::process::Command::new(exe);
        crate::proxy::pass_to(&mut cmd);
        webkit_env(&mut cmd);
        cmd.arg(site.flag())
            .arg(profile_dir)
            .arg(crate::i18n::current())
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
    });
    match res {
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
    }
}

/// Sign in on a TV (`tv_addr`, e.g. `"192.168.1.8:26541"`) by opening the desktop
/// Google/Spotify sign-in window cleanly in an isolated profile and pushing the session.
/// Calls `done(Ok(true))` when sent, `done(Ok(false))` if cancelled, or `done(Err(...))`.
#[cfg(feature = "desktop")]
pub fn spawn_for_tv(site: Site, tv_addr: String, data_dir: PathBuf, done: impl FnOnce(Result<bool, String>) + Send + 'static) {
    std::thread::Builder::new()
        .name("tv-login".into())
        .spawn(move || {
            let Some(addr) = normalize_tv_addr(&tv_addr) else {
                done(Err("Enter the TV's IP address (for example 192.168.1.8).".to_owned()));
                return;
            };
            let profile = data_dir.join("tv-login-profile");
            forget(&profile);
            let outcome = run_child(site, &profile);
            forget(&profile);
            let res = match outcome {
                Outcome::Cookie(c) => send_cookie_to_tv(&addr, &c).map(|()| true),
                Outcome::Cancelled => Ok(false),
                Outcome::Failed(e) => Err(e),
            };
            done(res);
        })
        .expect("spawn tv-login thread");
}

#[cfg(feature = "desktop")]
fn send_cookie_to_tv(addr: &str, cookie: &str) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;

    let mut addrs = addr.to_socket_addrs().map_err(|e| format!("Could not resolve {addr}: {e}"))?;
    let sock_addr = addrs.next().ok_or_else(|| format!("Could not resolve {addr}"))?;
    let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(5))
        .map_err(|e| format!("Could not reach TV at {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let req = format!(
        "POST /submit HTTP/1.1\r\nHost: {addr}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cookie}",
        cookie.len()
    );
    stream.write_all(req.as_bytes()).map_err(|e| format!("Failed sending sign-in to TV: {e}"))?;
    let _ = stream.flush();
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    let status = resp.lines().next().unwrap_or_default();
    if status.contains(" 200 ") {
        Ok(())
    } else if status.is_empty() {
        Err("TV closed the sign-in connection without answering.".to_owned())
    } else {
        Err(format!("TV rejected sign-in ({status})"))
    }
}

#[cfg(feature = "desktop")]
mod discovery {
    use std::net::{SocketAddr, UdpSocket};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use super::{DISCOVERY_PING, DISCOVERY_PREFIX, Site, TV_PORT, TvWaiting};

    const TTL: Duration = Duration::from_secs(7);

    struct State {
        tv: Option<(TvWaiting, Instant)>,
        last_ping: Option<Instant>,
    }

    static STATE: Mutex<State> = Mutex::new(State { tv: None, last_ping: None });
    static STARTED: OnceLock<()> = OnceLock::new();

    fn ensure_started() {
        STARTED.get_or_init(|| {
            let _ = std::thread::Builder::new().name("tv-discover".into()).spawn(listen);
        });
    }

    fn listen() {
        let sock = bind_discovery_socket();
        let Ok(sock) = sock else { return };
        let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
        let _ = sock.set_broadcast(true);
        let _ = sock.send_to(DISCOVERY_PING.as_bytes(), ("255.255.255.255", TV_PORT));
        let mut buf = [0u8; 256];
        loop {
            match sock.recv_from(&mut buf) {
                Ok((n, src)) => parse_packet(&buf[..n], src),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(500)),
            }
        }
    }

    fn bind_discovery_socket() -> std::io::Result<UdpSocket> {
        // Bind to 0.0.0.0:TV_PORT when free so periodic TV broadcasts are heard immediately;
        // otherwise fall back to an ephemeral port that receives replies to pings.
        UdpSocket::bind(("0.0.0.0", TV_PORT)).or_else(|_| UdpSocket::bind(("0.0.0.0", 0)))
    }

    fn parse_packet(bytes: &[u8], src: SocketAddr) {
        let Ok(msg) = std::str::from_utf8(bytes) else { return };
        let mut parts = msg.split_whitespace();
        if parts.next() != Some(DISCOVERY_PREFIX) {
            return;
        }
        let Some(port) = parts.next().and_then(|p| p.parse::<u16>().ok()) else { return };
        let Some(site) = parts.next().and_then(Site::from_key) else { return };
        let addr = format!("{}:{port}", src.ip());
        STATE.lock().unwrap().tv = Some((TvWaiting { addr, site }, Instant::now()));
    }

    pub fn discovered_tv() -> Option<TvWaiting> {
        ensure_started();
        let mut guard = STATE.lock().unwrap();
        let (tv, at) = guard.tv.as_ref()?;
        if at.elapsed() > TTL {
            guard.tv = None;
            return None;
        }
        Some(tv.clone())
    }

    pub fn ping_tv_lan() {
        ensure_started();
        {
            let mut guard = STATE.lock().unwrap();
            if guard.last_ping.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
                return;
            }
            guard.last_ping = Some(Instant::now());
        }
        if let Ok(sock) = UdpSocket::bind(("0.0.0.0", 0)) {
            let _ = sock.set_broadcast(true);
            let _ = sock.send_to(DISCOVERY_PING.as_bytes(), ("255.255.255.255", TV_PORT));
        }
    }
}

#[cfg(feature = "desktop")]
pub use discovery::{discovered_tv, ping_tv_lan};

/// For a webview window's process. WebKitGTK's DMA-BUF renderer draws nothing at all
/// with NVIDIA's own driver on many cards, so the window stays blank: there it draws
/// the older way. `WEBKIT_DISABLE_DMABUF_RENDERER=0` keeps it.
#[cfg(feature = "desktop")]
pub fn webkit_env(cmd: &mut std::process::Command) {
    const VAR: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    if cfg!(target_os = "linux") && std::env::var_os(VAR).is_none() && std::path::Path::new("/proc/driver/nvidia/version").exists() {
        cmd.env(VAR, "1");
    }
}

/// Entry point of the child process: run the window and report on stdout.
#[cfg(feature = "desktop")]
pub fn child_main(site: Site, profile_dir: PathBuf) {
    match run(site, profile_dir) {
        Ok(Outcome::Cookie(c)) => println!("cookie {c}"),
        Ok(Outcome::Cancelled) => println!("cancelled"),
        Ok(Outcome::Failed(e)) => println!("failed {e}"),
        Err(e) => println!("failed {e:#}"),
    }
}

#[cfg(not(feature = "desktop"))]
#[allow(dead_code)]
pub fn child_main(_site: Site, _profile_dir: PathBuf) {
    println!("failed sign-in window is not available on webOS TV");
}

/// Entry point for `--login-tv <tv_addr>`: signs in via Google and pushes the session directly to the TV.
#[cfg(feature = "desktop")]
pub fn tv_child_main(tv_addr: &str, data_dir: &Path) {
    let Some(addr) = normalize_tv_addr(tv_addr) else {
        eprintln!("Invalid TV address: {tv_addr}");
        return;
    };
    let profile = data_dir.join("tv-login-profile");
    forget(&profile);
    let res = run(Site::Google, profile.clone());
    forget(&profile);
    match res {
        Ok(Outcome::Cookie(c)) => match send_cookie_to_tv(&addr, &c) {
            Ok(()) => println!("signed in on TV at {addr}"),
            Err(e) => eprintln!("failed to send sign-in to {addr}: {e}"),
        },
        Ok(Outcome::Cancelled) => println!("cancelled"),
        Ok(Outcome::Failed(e)) => eprintln!("failed: {e}"),
        Err(e) => eprintln!("failed: {e:#}"),
    }
}

#[cfg(not(feature = "desktop"))]
#[allow(dead_code)]
pub fn tv_child_main(_tv_addr: &str, _data_dir: &Path) {
    eprintln!("TV companion login window is only available on desktop.");
}

/// Put the webview in its window. On Linux it goes in the GTK box tao made for it:
/// wry's plain `build` only works with an X11 window that already exists, and these
/// start hidden (and Wayland has no such window at all).
#[cfg(feature = "desktop")]
pub fn build_in<'a>(builder: WebViewBuilder<'a>, window: &'a tao::window::Window) -> wry::Result<wry::WebView> {
    #[cfg(target_os = "linux")]
    {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("tao makes a vbox by default"))
    }
    #[cfg(not(target_os = "linux"))]
    self_build(builder, window)
}

#[cfg(all(feature = "desktop", not(target_os = "linux")))]
fn self_build<'a>(builder: WebViewBuilder<'a>, window: &'a tao::window::Window) -> wry::Result<wry::WebView> {
    builder.build(window)
}

/// The cookies the browser would send to `url`.
#[cfg(all(feature = "desktop", not(target_os = "macos")))]
fn cookies_for(webview: &wry::WebView, url: &str) -> wry::Result<Vec<wry::cookie::Cookie<'static>>> {
    webview.cookies_for_url(url)
}

/// On macOS wry's `cookies_for_url` keeps only cookies set for exactly the page's host, so
/// Google's, set for `.youtube.com`, never came back and signing in never finished.
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn cookies_for(webview: &wry::WebView, url: &str) -> wry::Result<Vec<wry::cookie::Cookie<'static>>> {
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
    Ok(webview.cookies()?.into_iter().filter(|c| c.domain().is_some_and(|d| domain_matches(&host, d))).collect())
}

/// WKWebView has no profile folder (wry ignores the context's on macOS), so each
/// profile gets a data store of its own (macOS 14+; older ones share the default),
/// named by an id kept in the folder. `forget` deletes the folder, so the next sign-in
/// starts from a fresh store.
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn store_id(profile_dir: &Path) -> [u8; 16] {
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

#[cfg(feature = "desktop")]
fn run(site: Site, profile_dir: PathBuf) -> anyhow::Result<Outcome> {
    let mut event_loop = EventLoopBuilder::<()>::with_user_event().build();

    let window = WindowBuilder::new()
        .with_title(site.title())
        .with_inner_size(tao::dpi::LogicalSize::new(480.0, 720.0))
        .build(&event_loop)?;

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

#[cfg(feature = "desktop")]
pub fn active_lan() -> Option<(Site, String)> {
    None
}

#[cfg(feature = "desktop")]
#[allow(dead_code)]
pub fn cancel() {}

#[cfg(feature = "desktop")]
#[allow(dead_code)]
pub fn submit_local(_raw: &str) -> Result<(), String> {
    Err("Local sign-in submission is unavailable in desktop mode.".to_owned())
}

// ------------------------------------------------------------------ QR encoder (Versions 1..=4, ECC L, Byte mode)

/// Generate a QR code square matrix (`(side, modules)` in row-major order, `true` = dark)
/// for short URLs up to 78 UTF-8 bytes.
#[allow(dead_code)]
pub fn qr_matrix(text: &str) -> Option<(usize, Vec<bool>)> {
    let bytes = text.as_bytes();
    // Versions 1..=4 at ECC Level L: (version, total_codewords, data_codewords, ec_codewords).
    const SPECS: [(usize, usize, usize, usize); 4] = [
        (1, 26, 19, 7),
        (2, 44, 34, 10),
        (3, 70, 55, 15),
        (4, 100, 80, 20),
    ];
    let &(ver, _total_cw, data_cw, ec_cw) = SPECS.iter().find(|&&(_, _, d, _)| (d * 8 - 12) / 8 >= bytes.len())?;

    // Bit buffer: mode=0100 (4b), count (8b), payload bytes, 4b terminator, pad bytes 0xEC/0x11.
    let mut bits = Vec::with_capacity(data_cw * 8);
    let push_bits = |buf: &mut Vec<bool>, val: usize, len: usize| {
        for shift in (0..len).rev() {
            buf.push(((val >> shift) & 1) != 0);
        }
    };
    push_bits(&mut bits, 0b0100, 4);
    push_bits(&mut bits, bytes.len(), 8);
    for &b in bytes {
        push_bits(&mut bits, b as usize, 8);
    }
    let cap = data_cw * 8;
    let term = 4.min(cap - bits.len());
    bits.resize(bits.len() + term, false);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut data = Vec::with_capacity(data_cw + ec_cw);
    for chunk in bits.as_chunks::<8>().0 {
        let mut b = 0u8;
        for &bit in chunk {
            b = (b << 1) | u8::from(bit);
        }
        data.push(b);
    }
    for i in 0..(data_cw - data.len()) {
        data.push(if i % 2 == 0 { 0xEC } else { 0x11 });
    }
    let ecc = rs_remainder(&data, ec_cw);
    data.extend_from_slice(&ecc);

    let size = 17 + 4 * ver;
    let mut best_score = i32::MAX;
    let mut best_modules = Vec::new();
    for mask in 0u8..8 {
        let (modules, is_func) = build_base_qr(ver, size);
        let mut grid = modules;
        place_codewords(&mut grid, &is_func, size, &data);
        apply_qr_mask(&mut grid, &is_func, size, mask);
        draw_qr_format(&mut grid, size, mask);
        let score = qr_penalty(&grid, size);
        if score < best_score {
            best_score = score;
            best_modules = grid;
        }
    }
    Some((size, best_modules))
}

#[allow(dead_code)]
fn gf_mul(mut x: u8, mut y: u8) -> u8 {
    let mut z = 0u8;
    for _ in 0..8 {
        if (y & 1) != 0 {
            z ^= x;
        }
        let hi = (x & 0x80) != 0;
        x <<= 1;
        if hi {
            x ^= 0x1D;
        }
        y >>= 1;
    }
    z
}

#[allow(dead_code)]
fn rs_remainder(data: &[u8], ec_len: usize) -> Vec<u8> {
    let mut divisor = vec![0u8; ec_len];
    divisor[ec_len - 1] = 1;
    let mut root = 1u8;
    for _ in 0..ec_len {
        for j in 0..ec_len {
            divisor[j] = gf_mul(divisor[j], root);
            if j + 1 < ec_len {
                divisor[j] ^= divisor[j + 1];
            }
        }
        root = gf_mul(root, 2);
    }
    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.copy_within(1..ec_len, 0);
        rem[ec_len - 1] = 0;
        for j in 0..ec_len {
            rem[j] ^= gf_mul(divisor[j], factor);
        }
    }
    rem
}

#[allow(dead_code)]
fn build_base_qr(ver: usize, size: usize) -> (Vec<bool>, Vec<bool>) {
    let mut m = vec![false; size * size];
    let mut f = vec![false; size * size];
    let set = |m: &mut [bool], f: &mut [bool], x: i32, y: i32, dark: bool| {
        if x >= 0 && y >= 0 && (x as usize) < size && (y as usize) < size {
            let idx = y as usize * size + x as usize;
            m[idx] = dark;
            f[idx] = true;
        }
    };
    let s = size as i32;
    // Timing patterns first (overwritten cleanly at finder separators).
    for i in 0..s {
        set(&mut m, &mut f, 6, i, i % 2 == 0);
        set(&mut m, &mut f, i, 6, i % 2 == 0);
    }
    // Three finder patterns + 1-module white separator.
    for (cx, cy) in [(3, 3), (s - 4, 3), (3, s - 4)] {
        for dy in -4i32..=4 {
            for dx in -4i32..=4 {
                let dist = dx.abs().max(dy.abs());
                set(&mut m, &mut f, cx + dx, cy + dy, dist != 2 && dist != 4);
            }
        }
    }
    // Alignment pattern for Versions 2..=4.
    if ver >= 2 {
        let pos = s - 7;
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                set(&mut m, &mut f, pos + dx, pos + dy, dx.abs().max(dy.abs()) != 1);
            }
        }
    }
    // Reserve format bit locations before placing data bits.
    for i in 0..=8 {
        if i != 6 {
            set(&mut m, &mut f, 8, i, false);
            set(&mut m, &mut f, i, 8, false);
        }
    }
    for i in 0..8 {
        set(&mut m, &mut f, s - 1 - i, 8, false);
        if i < 7 {
            set(&mut m, &mut f, 8, s - 1 - i, false);
        }
    }
    set(&mut m, &mut f, 8, s - 8, true);
    (m, f)
}

#[allow(dead_code)]
fn place_codewords(grid: &mut [bool], is_func: &[bool], size: usize, data: &[u8]) {
    let s = size as i32;
    let mut bit_idx = 0usize;
    let total_bits = data.len() * 8;
    let mut right = s - 1;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for vert in 0..s {
            for j in 0..2 {
                let x = right - j;
                let upward = ((right + 1) & 2) == 0;
                let y = if upward { s - 1 - vert } else { vert };
                let idx = y as usize * size + x as usize;
                if !is_func[idx] && bit_idx < total_bits {
                    grid[idx] = ((data[bit_idx >> 3] >> (7 - (bit_idx & 7))) & 1) != 0;
                    bit_idx += 1;
                }
            }
        }
        right -= 2;
    }
}

#[allow(dead_code)]
fn apply_qr_mask(grid: &mut [bool], is_func: &[bool], size: usize, mask: u8) {
    for y in 0..size {
        for x in 0..size {
            let idx = y * size + x;
            if is_func[idx] {
                continue;
            }
            let inv = match mask {
                0 => (x + y).is_multiple_of(2),
                1 => y.is_multiple_of(2),
                2 => x.is_multiple_of(3),
                3 => (x + y).is_multiple_of(3),
                4 => (x / 3 + y / 2).is_multiple_of(2),
                5 => (x * y) % 2 + (x * y) % 3 == 0,
                6 => ((x * y) % 2 + (x * y) % 3).is_multiple_of(2),
                7 => ((x + y) % 2 + (x * y) % 3).is_multiple_of(2),
                _ => false,
            };
            grid[idx] ^= inv;
        }
    }
}

#[allow(dead_code)]
fn draw_qr_format(grid: &mut [bool], size: usize, mask: u8) {
    // ECC Level L format indicator = 0b01.
    let data = (0b01u32 << 3) | u32::from(mask);
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    let bits = ((data << 10) | rem) ^ 0x5412;
    let bit = |i: usize| ((bits >> i) & 1) != 0;
    for i in 0..6 {
        grid[i * size + 8] = bit(i);
    }
    grid[7 * size + 8] = bit(6);
    grid[8 * size + 8] = bit(7);
    grid[8 * size + 7] = bit(8);
    for i in 9..15 {
        grid[8 * size + (14 - i)] = bit(i);
    }
    for i in 0..8 {
        grid[8 * size + (size - 1 - i)] = bit(i);
    }
    for i in 8..15 {
        grid[(size - 15 + i) * size + 8] = bit(i);
    }
    grid[(size - 8) * size + 8] = true;
}

#[allow(dead_code)]
fn qr_penalty(grid: &[bool], size: usize) -> i32 {
    let mut score = 0i32;
    let mut dark_count = 0i32;
    for y in 0..size {
        let mut run_col = false;
        let mut run_len = 0i32;
        for x in 0..size {
            let c = grid[y * size + x];
            if c {
                dark_count += 1;
            }
            if c == run_col {
                run_len += 1;
                if run_len == 5 {
                    score += 3;
                } else if run_len > 5 {
                    score += 1;
                }
            } else {
                run_col = c;
                run_len = 1;
            }
        }
    }
    for x in 0..size {
        let mut run_col = false;
        let mut run_len = 0i32;
        for y in 0..size {
            let c = grid[y * size + x];
            if c == run_col {
                run_len += 1;
                if run_len == 5 {
                    score += 3;
                } else if run_len > 5 {
                    score += 1;
                }
            } else {
                run_col = c;
                run_len = 1;
            }
        }
    }
    for y in 0..size - 1 {
        for x in 0..size - 1 {
            let c = grid[y * size + x];
            if c == grid[y * size + x + 1] && c == grid[(y + 1) * size + x] && c == grid[(y + 1) * size + x + 1] {
                score += 3;
            }
        }
    }
    let total = (size * size) as i32;
    let k = ((dark_count * 20 - total * 10).abs() / total).max(0);
    score + k * 10
}

// ------------------------------------------------------------------ iOS native WKWebView sheet

#[cfg(all(not(feature = "desktop"), target_os = "ios"))]
mod ios_webview {
    use std::cell::OnceCell;
    use std::path::PathBuf;
    use std::ptr::NonNull;
    use std::sync::Mutex;

    use block2::RcBlock;
    use dispatch2::{DispatchQueue, MainThreadBound};
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
    use objc2::{ClassType, DeclaredClass, MainThreadOnly, Message, define_class, extern_class, extern_methods, msg_send, sel};
    use objc2_core_foundation::CGRect;
    use objc2_foundation::{MainThreadMarker, NSArray, NSHTTPCookie, NSObjectProtocol, NSString, NSURL, NSURLRequest};
    use objc2_ui_kit::{
        UIAdaptivePresentationControllerDelegate, UIApplication, UIBarButtonItem, UIBarButtonSystemItem, UIColor, UINavigationController,
        UIPresentationController, UIResponder, UIView, UIViewAutoresizing, UIViewController, UIWindowScene,
    };
    use objc2_web_kit::{WKNavigation, WKNavigationDelegate, WKWebViewConfiguration, WKWebsiteDataStore};

    use super::{Outcome, Site, domain_matches};

    #[link(name = "WebKit", kind = "framework")]
    unsafe extern "C" {}

    /// Mobile Safari user agent so Google renders its mobile sign-in flow cleanly without
    /// embedded-webview rejections or Chrome device-bound session credentials.
    const MOBILE_SAFARI_UA: &str =
        "Mozilla/5.0 (iPhone; CPU iPhone OS 18_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.4 Mobile/15E148 Safari/604.1";

    extern_class!(
        #[unsafe(super(UIView, UIResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[derive(Debug, PartialEq, Eq, Hash)]
        pub struct WKWebView;
    );

    unsafe impl NSObjectProtocol for WKWebView {}

    #[allow(non_snake_case)]
    impl WKWebView {
        extern_methods!(
            #[unsafe(method(initWithFrame:configuration:))]
            #[unsafe(method_family = init)]
            pub unsafe fn initWithFrame_configuration(
                this: Allocated<Self>,
                frame: CGRect,
                configuration: &WKWebViewConfiguration,
            ) -> Retained<Self>;

            #[unsafe(method(configuration))]
            #[unsafe(method_family = none)]
            pub unsafe fn configuration(&self) -> Retained<WKWebViewConfiguration>;

            #[unsafe(method(setNavigationDelegate:))]
            #[unsafe(method_family = none)]
            pub unsafe fn setNavigationDelegate(&self, navigation_delegate: Option<&ProtocolObject<dyn WKNavigationDelegate>>);

            #[unsafe(method(loadRequest:))]
            #[unsafe(method_family = none)]
            pub unsafe fn loadRequest(&self, request: &NSURLRequest) -> Option<Retained<WKNavigation>>;

            #[unsafe(method(URL))]
            #[unsafe(method_family = none)]
            pub unsafe fn URL(&self) -> Option<Retained<NSURL>>;

            #[unsafe(method(setCustomUserAgent:))]
            #[unsafe(method_family = none)]
            pub unsafe fn setCustomUserAgent(&self, custom_user_agent: Option<&NSString>);

            #[unsafe(method(setAllowsBackForwardNavigationGestures:))]
            #[unsafe(method_family = none)]
            pub unsafe fn setAllowsBackForwardNavigationGestures(&self, value: bool);
        );
    }

    type DoneCb = Box<dyn FnOnce(Outcome) + Send + 'static>;

    struct LoginIvars {
        site: Site,
        done: Mutex<Option<DoneCb>>,
        webview: OnceCell<Retained<WKWebView>>,
    }

    define_class!(
        #[unsafe(super(UIViewController, UIResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = LoginIvars]
        struct YtmLoginController;

        unsafe impl NSObjectProtocol for YtmLoginController {}

        unsafe impl WKNavigationDelegate for YtmLoginController {}

        unsafe impl UIAdaptivePresentationControllerDelegate for YtmLoginController {
            #[unsafe(method(presentationControllerDidDismiss:))]
            fn presentation_controller_did_dismiss(&self, _controller: &UIPresentationController) {
                self.finish(Outcome::Cancelled, false);
            }
        }

        impl YtmLoginController {
            #[unsafe(method(onCancel:))]
            fn on_cancel(&self, _sender: Option<&AnyObject>) {
                self.finish(Outcome::Cancelled, true);
            }

            #[unsafe(method(webView:didCommitNavigation:))]
            fn did_commit_navigation(&self, webview: &WKWebView, _navigation: Option<&WKNavigation>) {
                self.maybe_check_cookies(webview);
            }

            #[unsafe(method(webView:didFinishNavigation:))]
            fn did_finish_navigation(&self, webview: &WKWebView, _navigation: Option<&WKNavigation>) {
                self.maybe_check_cookies(webview);
            }
        }
    );

    static ACTIVE: Mutex<Option<MainThreadBound<Retained<YtmLoginController>>>> = Mutex::new(None);

    impl YtmLoginController {
        fn new(site: Site, done: DoneCb, mtm: MainThreadMarker) -> Retained<Self> {
            let this = mtm.alloc::<Self>().set_ivars(LoginIvars {
                site,
                done: Mutex::new(Some(done)),
                webview: OnceCell::new(),
            });
            // SAFETY: `UIViewController::init` is the standard designated initializer when no nib is used.
            unsafe { msg_send![super(this), init] }
        }

        fn finish(&self, outcome: Outcome, dismiss: bool) {
            let cb = self.ivars().done.lock().unwrap().take();
            if cb.is_none() {
                return;
            }
            *ACTIVE.lock().unwrap() = None;
            if let Some(wv) = self.ivars().webview.get() {
                // SAFETY: clearing weak delegate before dismissal.
                unsafe { wv.setNavigationDelegate(None) };
            }
            if dismiss {
                self.dismissViewControllerAnimated_completion(true, None);
            }
            if let Some(cb) = cb {
                cb(outcome);
            }
        }

        fn maybe_check_cookies(&self, webview: &WKWebView) {
            if self.ivars().done.lock().unwrap().is_none() {
                return;
            }
            // SAFETY: `URL` is a standard WKWebView getter on the main thread.
            let url = unsafe { webview.URL() }
                .and_then(|u| u.absoluteString())
                .map(|s| s.to_string())
                .unwrap_or_default();
            let site = self.ivars().site;
            let on_home = match site {
                Site::Google => {
                    url.starts_with(site.home())
                        || url.starts_with("https://m.youtube.com")
                        || url.starts_with("https://www.youtube.com")
                }
                Site::Spotify => url.starts_with(site.home()),
            };
            if !on_home {
                return;
            }
            let vc = self.retain();
            let block = RcBlock::new(move |cookies_ptr: NonNull<NSArray<NSHTTPCookie>>| {
                let target_host = match site {
                    Site::Google => "music.youtube.com",
                    Site::Spotify => "open.spotify.com",
                };
                // SAFETY: WebKit invokes the completion handler on the main thread with a valid NSArray.
                let cookies = unsafe { cookies_ptr.as_ref() };
                let mut matched = Vec::new();
                for cookie in cookies.iter() {
                    let domain = cookie.domain().to_string();
                    if domain_matches(target_host, &domain) {
                        let name = cookie.name().to_string();
                        let value = cookie.value().to_string();
                        if !name.is_empty() {
                            matched.push((name, value));
                        }
                    }
                }
                if let Some((_, session_val)) = matched.iter().find(|(k, v)| k == site.session_cookie() && !v.is_empty()) {
                    let cookie_out = match site {
                        Site::Spotify => session_val.clone(),
                        Site::Google => matched
                            .iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join("; "),
                    };
                    vc.finish(Outcome::Cookie(cookie_out), true);
                }
            });
            // SAFETY: reading cookies from the webview's non-persistent cookie store on the main thread.
            unsafe {
                webview.configuration().websiteDataStore().httpCookieStore().getAllCookies(&block);
            }
        }
    }

    fn top_view_controller(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
        let app = UIApplication::sharedApplication(mtm);
        let mut root: Option<Retained<UIViewController>> = None;
        #[allow(deprecated)]
        if let Some(w) = app.keyWindow() {
            root = w.rootViewController();
        }
        if root.is_none() {
            for scene in app.connectedScenes() {
                if scene.isKindOfClass(UIWindowScene::class()) {
                    // SAFETY: `isKindOfClass` verified `scene` is a `UIWindowScene`.
                    let ws = unsafe { Retained::cast_unchecked::<UIWindowScene>(scene) };
                    if let Some(w) = ws.keyWindow()
                        && let Some(r) = w.rootViewController()
                    {
                        root = Some(r);
                        break;
                    }
                    for w in ws.windows() {
                        if let Some(r) = w.rootViewController() {
                            root = Some(r);
                            break;
                        }
                    }
                    if root.is_some() {
                        break;
                    }
                }
            }
        }
        #[allow(deprecated)]
        if root.is_none() {
            for w in app.windows() {
                if let Some(r) = w.rootViewController() {
                    root = Some(r);
                    break;
                }
            }
        }
        let mut presenter = root?;
        while let Some(next) = presenter.presentedViewController() {
            presenter = next;
        }
        Some(presenter)
    }

    pub fn spawn(site: Site, _profile_dir: PathBuf, done: impl FnOnce(Outcome) + Send + 'static) {
        let done: DoneCb = Box::new(done);
        DispatchQueue::main().exec_async(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                done(Outcome::Failed("iOS sign-in must run on the main thread.".to_owned()));
                return;
            };
            let Some(presenter) = top_view_controller(mtm) else {
                done(Outcome::Failed("No active iOS window for sign-in.".to_owned()));
                return;
            };
            let Some(start_url) = NSURL::URLWithString(&NSString::from_str(site.start())) else {
                done(Outcome::Failed("Invalid sign-in URL.".to_owned()));
                return;
            };

            let vc = YtmLoginController::new(site, done, mtm);
            vc.setTitle(Some(&NSString::from_str(site.title())));

            let cancel_btn = unsafe {
                UIBarButtonItem::initWithBarButtonSystemItem_target_action(
                    mtm.alloc(),
                    UIBarButtonSystemItem::Cancel,
                    Some(vc.as_ref()),
                    Some(sel!(onCancel:)),
                )
            };
            vc.navigationItem().setLeftBarButtonItem(Some(&cancel_btn));

            let Some(view) = vc.view() else {
                vc.finish(Outcome::Failed("Could not create sign-in view.".to_owned()), false);
                return;
            };
            view.setBackgroundColor(Some(&UIColor::blackColor()));

            // SAFETY: configuring an ephemeral WKWebView on the main thread.
            let webview = unsafe {
                let config = WKWebViewConfiguration::new(mtm);
                let data_store = WKWebsiteDataStore::nonPersistentDataStore(mtm);
                config.setWebsiteDataStore(&data_store);
                let wv = WKWebView::initWithFrame_configuration(mtm.alloc(), view.bounds(), &config);
                wv.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight);
                wv.setAllowsBackForwardNavigationGestures(true);
                wv.setCustomUserAgent(Some(&NSString::from_str(MOBILE_SAFARI_UA)));
                wv.setNavigationDelegate(Some(ProtocolObject::from_ref(&*vc)));
                view.addSubview(&wv);
                let req = NSURLRequest::requestWithURL(&start_url);
                let _ = wv.loadRequest(&req);
                wv
            };
            let _ = vc.ivars().webview.set(webview);

            let nav = UINavigationController::initWithRootViewController(mtm.alloc(), &vc);
            if let Some(pc) = nav.presentationController() {
                // SAFETY: `vc` implements `UIAdaptivePresentationControllerDelegate` and is retained by `nav`.
                unsafe { pc.setDelegate(Some(ProtocolObject::from_ref(&*vc))) };
            }
            *ACTIVE.lock().unwrap() = Some(MainThreadBound::new(vc.clone(), mtm));
            presenter.presentViewController_animated_completion(&nav, true, None);
        });
    }

    pub fn active_lan() -> Option<(Site, String)> {
        None
    }

    #[allow(dead_code)]
    pub fn cancel() {
        DispatchQueue::main().exec_async(|| {
            let Some(mtm) = MainThreadMarker::new() else { return };
            let active = ACTIVE.lock().unwrap().take();
            if let Some(bound) = active {
                bound.into_inner(mtm).finish(Outcome::Cancelled, true);
            }
        });
    }

    #[allow(dead_code)]
    pub fn submit_local(_raw: &str) -> Result<(), String> {
        Err("Sign-in uses the built-in WebView on iOS.".to_owned())
    }
}

#[cfg(all(not(feature = "desktop"), target_os = "ios"))]
pub use ios_webview::{active_lan, cancel, spawn, submit_local};

// ------------------------------------------------------------------ webOS TV / Android LAN companion

#[cfg(all(not(feature = "desktop"), not(target_os = "ios")))]
mod lan {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream, UdpSocket};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::{DISCOVERY_PING, DISCOVERY_PREFIX, Outcome, Site, TV_PORT, parse_cookie_input};

    const TIMEOUT: Duration = Duration::from_secs(600);

    struct Active {
        site: Site,
        url: String,
        cancel: Arc<AtomicBool>,
        pending: Arc<Mutex<Option<String>>>,
    }

    static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

    pub fn active_lan() -> Option<(Site, String)> {
        ACTIVE.lock().unwrap().as_ref().map(|a| (a.site, a.url.clone()))
    }

    pub fn cancel() {
        if let Some(a) = ACTIVE.lock().unwrap().as_ref() {
            a.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn submit_local(raw: &str) -> Result<(), String> {
        let (site, pending) = {
            let guard = ACTIVE.lock().unwrap();
            let active = guard.as_ref().ok_or_else(|| "Sign-in prompt is no longer active.".to_owned())?;
            (active.site, Arc::clone(&active.pending))
        };
        let cookie = parse_cookie_input(site, raw).map_err(str::to_owned)?;
        *pending.lock().unwrap() = Some(cookie);
        Ok(())
    }

    pub fn spawn(site: Site, _profile_dir: PathBuf, done: impl FnOnce(Outcome) + Send + 'static) {
        let listener = match TcpListener::bind(("0.0.0.0", TV_PORT)).or_else(|_| TcpListener::bind(("0.0.0.0", 0))) {
            Ok(l) => l,
            Err(e) => {
                done(Outcome::Failed(format!("could not start LAN sign-in server: {e}")));
                return;
            }
        };
        let port = listener.local_addr().map_or(TV_PORT, |a| a.port());
        let ip = local_ip().unwrap_or_else(|| "127.0.0.1".to_owned());
        let url = format!("http://{ip}:{port}/");
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let pending = Arc::new(Mutex::new(None));
        *ACTIVE.lock().unwrap() = Some(Active {
            site,
            url: url.clone(),
            cancel: cancel_flag.clone(),
            pending: Arc::clone(&pending),
        });
        log::info!("TV LAN sign-in ({}) listening at {url}", site.title());

        let done = Arc::new(Mutex::new(Some(done)));
        let done_thread = done.clone();
        let spawned = std::thread::Builder::new().name("login".into()).spawn(move || {
            let outcome = serve(listener, site, port, &ip, &cancel_flag, &pending);
            *ACTIVE.lock().unwrap() = None;
            if let Some(d) = done_thread.lock().unwrap().take() {
                d(outcome);
            }
        });
        if let Err(e) = spawned {
            *ACTIVE.lock().unwrap() = None;
            log::warn!("failed to spawn LAN sign-in thread: {e}");
            if let Some(d) = done.lock().unwrap().take() {
                d(Outcome::Failed(format!("failed to start sign-in listener: {e}")));
            }
        }
    }

    fn local_ip() -> Option<String> {
        let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
        sock.connect("8.8.8.8:80").ok()?;
        Some(sock.local_addr().ok()?.ip().to_string())
    }

    fn serve(listener: TcpListener, site: Site, port: u16, ip: &str, cancel: &AtomicBool, pending: &Mutex<Option<String>>) -> Outcome {
        if listener.set_nonblocking(true).is_err() {
            return Outcome::Failed("LAN sign-in socket error".to_owned());
        }
        let udp = UdpSocket::bind(("0.0.0.0", TV_PORT)).or_else(|_| UdpSocket::bind(("0.0.0.0", 0))).ok();
        if let Some(u) = &udp {
            let _ = u.set_nonblocking(true);
            let _ = u.set_broadcast(true);
        }
        let announce = format!("{DISCOVERY_PREFIX} {port} {}", site.key());
        let mut last_bcast = Instant::now() - Duration::from_secs(10);
        let mut udp_buf = [0u8; 64];
        let host_port = format!("{ip}:{port}");
        let deadline = Instant::now() + TIMEOUT;

        while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
            if let Some(cookie) = pending.lock().unwrap().take() {
                return Outcome::Cookie(cookie);
            }
            if let Some(u) = &udp {
                if last_bcast.elapsed() >= Duration::from_secs(2) {
                    let _ = u.send_to(announce.as_bytes(), ("255.255.255.255", TV_PORT));
                    last_bcast = Instant::now();
                }
                while let Ok((n, src)) = u.recv_from(&mut udp_buf) {
                    if udp_buf[..n].starts_with(DISCOVERY_PING.as_bytes()) {
                        let _ = u.send_to(announce.as_bytes(), src);
                    }
                }
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    if let Some(outcome) = handle_client(&mut stream, site, &host_port) {
                        return outcome;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Outcome::Failed(format!("LAN sign-in error: {e}")),
            }
        }
        Outcome::Cancelled
    }

    fn handle_client(stream: &mut TcpStream, site: Site, host_port: &str) -> Option<Outcome> {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let mut header_end = None;
        let mut content_len = 0usize;
        let mut is_form = false;
        loop {
            let n = stream.read(&mut chunk).ok()?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if header_end.is_none()
                && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
            {
                let end = pos + 4;
                header_end = Some(end);
                let head = String::from_utf8_lossy(&buf[..end]);
                for line in head.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0).min(256 * 1024);
                        } else if k.trim().eq_ignore_ascii_case("content-type") && v.to_ascii_lowercase().contains("application/x-www-form-urlencoded") {
                            is_form = true;
                        }
                    }
                }
            }
            if let Some(end) = header_end
                && buf.len() >= end + content_len
            {
                break;
            }
            if buf.len() >= 256 * 1024 {
                break;
            }
        }
        let end = header_end?;
        let head = String::from_utf8_lossy(&buf[..end]);
        let request_line = head.lines().next().unwrap_or_default();
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or_default();
        let path = parts.next().unwrap_or("/");
        let body = String::from_utf8_lossy(&buf[end..buf.len().min(end + content_len)]);

        if method == "GET" && path == "/status" {
            write_resp(stream, "200 OK", "application/json", br#"{"active":true}"#);
            return None;
        }
        if method == "POST" && path == "/cancel" {
            write_resp(stream, "200 OK", "text/html; charset=utf-8", status_page("Cancelled", "Sign-in was cancelled on the TV.").as_bytes());
            return Some(Outcome::Cancelled);
        }
        if method == "POST" && path == "/submit" {
            let raw = if is_form {
                form_param(&body, "cookie").unwrap_or_else(|| body.into_owned())
            } else {
                body.into_owned()
            };
            match parse_cookie_input(site, &raw) {
                Ok(cookie) => {
                    write_resp(stream, "200 OK", "text/html; charset=utf-8", status_page("Signed in", "You can close this page and return to your TV.").as_bytes());
                    return Some(Outcome::Cookie(cookie));
                }
                Err(err) => {
                    if is_form {
                        write_resp(stream, "400 Bad Request", "text/html; charset=utf-8", login_page(site, host_port, Some(err)).as_bytes());
                    } else {
                        write_resp(stream, "400 Bad Request", "text/plain; charset=utf-8", err.as_bytes());
                    }
                    return None;
                }
            }
        }
        write_resp(stream, "200 OK", "text/html; charset=utf-8", login_page(site, host_port, None).as_bytes());
        None
    }

    fn form_param(body: &str, key: &str) -> Option<String> {
        url::form_urlencoded::parse(body.as_bytes()).find(|(k, _)| k == key).map(|(_, v)| v.into_owned())
    }

    fn write_resp(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(body);
        let _ = stream.flush();
    }

    fn status_page(title: &str, msg: &str) -> String {
        format!(
            "<!doctype html><html><head><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>{title}</title>\
            <style>body{{font-family:system-ui,-apple-system,sans-serif;background:#121212;color:#f5f5f5;margin:0;padding:32px 16px;display:flex;justify-content:center}}\
            main{{max-width:480px;width:100%;background:#1e1e1e;border-radius:16px;padding:24px;border:1px solid #303030}}</style></head>\
            <body><main><h2>{title}</h2><p>{msg}</p></main></body></html>"
        )
    }

    fn login_page(site: Site, host_port: &str, error: Option<&str>) -> String {
        let title = site.title();
        let (accept_hint, paste_placeholder) = match site {
            Site::Google => (
                "Supports <code>cookies.txt</code>, Cookie-Editor JSON, cURL command, or a raw <code>Cookie:</code> header from Firefox/Safari.",
                "Paste cookies.txt, JSON export, cURL command, or Cookie header...",
            ),
            Site::Spotify => (
                "Supports <code>cookies.txt</code>, Cookie-Editor JSON, or your <code>sp_dc</code> cookie value.",
                "Paste cookies.txt, JSON export, or sp_dc value...",
            ),
        };
        let err_html = error.map_or_else(String::new, |e| format!("<p style='color:#ff8080;background:#321717;padding:10px 12px;border-radius:8px;margin:0 0 12px'>{e}</p>"));
        format!(
            "<!doctype html><html><head><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>{title}</title>\
            <style>body{{font-family:system-ui,-apple-system,sans-serif;background:#121212;color:#f5f5f5;margin:0;padding:20px 16px;display:flex;justify-content:center}}\
            .wrap{{max-width:520px;width:100%;display:flex;flex-direction:column;gap:14px}}\
            .card{{background:#1c1c1e;border-radius:16px;padding:20px;border:1px solid #2e2e32}}\
            h2{{margin:0 0 8px;font-size:20px}}h3{{margin:0 0 8px;font-size:16px}}\
            p{{color:#b8b8be;line-height:1.5;margin:0 0 12px;font-size:14px}}\
            code,pre{{background:#28282c;border-radius:6px;padding:2px 6px;font-size:13px;color:#eee}}\
            pre{{padding:10px 12px;overflow-x:auto;margin:8px 0 0}}\
            textarea{{width:100%;box-sizing:border-box;min-height:105px;background:#111;color:#fff;border:1px solid #3c3c42;border-radius:10px;padding:12px;font-size:13px;font-family:ui-monospace,monospace}}\
            input[type=file]{{display:block;width:100%;margin-bottom:10px;color:#ccc;font-size:13px}}\
            button{{border:0;border-radius:999px;padding:12px 20px;font-size:15px;font-weight:600;cursor:pointer}}\
            .primary{{background:#ff4e45;color:#fff;width:100%;margin-top:12px}}.cancel{{background:#2c2c30;color:#ddd;width:100%;margin-top:8px}}</style></head>\
            <body><div class=wrap><div class=card><h2>{title}</h2>\
            <p><b>Easiest way (Desktop ytm-rs):</b> Open <b>ytm-rs</b> on a computer on the same Wi-Fi and click <b>Sign in on TV</b> — the standard sign-in window opens and finishes TV login automatically.</p>\
            <pre>ytm-rs --login-tv {host_port}</pre></div>\
            <div class=card><h3>Or import browser cookies</h3><p>{accept_hint}</p>{err_html}\
            <form id=f method=post action=/submit><input id=file type=file accept='.txt,.json,text/plain,application/json'>\
            <textarea id=box name=cookie placeholder='{paste_placeholder}' required></textarea>\
            <button class=primary type=submit>Sign in on TV</button></form>\
            <form method=post action=/cancel><button class=cancel type=submit>Cancel</button></form></div></div>\
            <script>\
            var f=document.getElementById('f'),box=document.getElementById('box'),fi=document.getElementById('file');\
            fi.onchange=function(){{var file=fi.files[0];if(!file)return;var r=new FileReader();r.onload=function(){{box.value=r.result;f.submit();}};r.readAsText(file);}};\
            setInterval(function(){{fetch('/status').then(function(r){{if(!r.ok)throw 0;}}).catch(function(){{document.body.innerHTML='<main style=\\'max-width:480px;margin:32px auto;background:#1c1c1e;border-radius:16px;padding:24px\\'><h2>Signed in</h2><p>You can close this page and return to your TV.</p></main>';}});}},1500);\
            </script></body></html>"
        )
    }
}

#[cfg(all(not(feature = "desktop"), not(target_os = "ios")))]
pub use lan::{active_lan, cancel, spawn, submit_local};

#[cfg(test)]
mod tests {
    use super::{Site, domain_matches, normalize_tv_addr, parse_cookie_input, qr_matrix};

    #[test]
    fn parent_domain_cookies_go_to_subdomains() {
        assert!(domain_matches("music.youtube.com", ".youtube.com"));
        assert!(domain_matches("music.youtube.com", "youtube.com"));
        assert!(domain_matches("music.youtube.com", "music.youtube.com"));
        assert!(!domain_matches("music.youtube.com", "accounts.google.com"));
        assert!(!domain_matches("music.youtube.com", "tube.com"));
        assert!(!domain_matches("evilyoutube.com", ".youtube.com"));
    }

    #[test]
    fn parses_raw_netscape_json_and_curl_cookies() {
        let raw = "Cookie: SID=abc; SAPISID=xyz123; HSID=def";
        assert_eq!(parse_cookie_input(Site::Google, raw).unwrap(), "SID=abc; SAPISID=xyz123; HSID=def");

        let netscape = "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tSAPISID\txyz\n.google.com\tTRUE\t/\tTRUE\t0\tOTHER\t1\n.youtube.com\tTRUE\t/\tTRUE\t0\tSID\ts1\n";
        assert_eq!(parse_cookie_input(Site::Google, netscape).unwrap(), "SAPISID=xyz; SID=s1");

        let json = r#"[{"name":"SAPISID","value":"v1","domain":".youtube.com"},{"name":"SKIP","value":"v2","domain":".example.com"}]"#;
        assert_eq!(parse_cookie_input(Site::Google, json).unwrap(), "SAPISID=v1");

        let curl = "curl 'https://music.youtube.com/api' -H 'cookie: SID=1; SAPISID=2'";
        assert_eq!(parse_cookie_input(Site::Google, curl).unwrap(), "SID=1; SAPISID=2");

        assert_eq!(parse_cookie_input(Site::Spotify, "tok123").unwrap(), "tok123");
        assert!(parse_cookie_input(Site::Google, "SID=only_sid").is_err());
    }

    #[test]
    fn normalizes_tv_addresses() {
        assert_eq!(normalize_tv_addr("192.168.1.8").as_deref(), Some("192.168.1.8:26541"));
        assert_eq!(normalize_tv_addr("http://192.168.1.8:26541/").as_deref(), Some("192.168.1.8:26541"));
        assert_eq!(normalize_tv_addr("   "), None);
    }

    #[test]
    fn qr_matrix_builds_valid_finder_and_sizes() {
        let (s1, m1) = qr_matrix("http://192.168.1.8:26541/").unwrap();
        assert_eq!(s1, 25); // 27 bytes fits Version 2 (32 byte capacity at ECC L)
        assert_eq!(m1.len(), s1 * s1);
        // Center of top-left finder (3, 3) and bottom-left dark module (s-8, 8) are dark.
        assert!(m1[3 * s1 + 3]);
        assert!(m1[(s1 - 8) * s1 + 8]);
        // Version 4 supports up to 78 bytes.
        let (s4, _) = qr_matrix(&"a".repeat(78)).unwrap();
        assert_eq!(s4, 33);
        assert!(qr_matrix(&"a".repeat(79)).is_none());
    }
}
