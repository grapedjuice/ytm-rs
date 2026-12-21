//! Settings › Network › Proxy. Everything ytm-rs fetches goes through one setting:
//! the API and song streams, lyrics, translation, updates, the Spotify transfer,
//! yt-dlp, the sign-in windows and Listen together.
//!
//! - System: whatever Windows is set to (Settings › Network › Proxy), else the
//!   `HTTPS_PROXY`/`ALL_PROXY`/`HTTP_PROXY` environment variables, else direct. On
//!   Linux and macOS, just those variables.
//! - Off: always direct.
//! - Custom: `http://host:port` or `socks5://host:port`, optionally `user:pass@`.
//!
//! Streams and the requests that resolve them must leave from the same address (a
//! stream URL is tied to the IP that asked for it), which one setting for everything
//! guarantees. The setting is read once at launch; a change applies after a restart.
//! The mode lives in `<data dir>/proxy`; a custom URL can carry a password, so it's
//! kept in the credential store.

use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Setting {
    #[default]
    System,
    Off,
    Custom(String),
}

impl Setting {
    pub fn label(&self) -> &'static str {
        match self {
            Setting::System if cfg!(windows) => crate::tr!("settings-proxy-use-system"),
            Setting::System => crate::tr!("settings-proxy-use-system-system"),
            Setting::Off => crate::tr!("settings-proxy-off"),
            Setting::Custom(_) => crate::tr!("settings-custom"),
        }
    }

    /// The proxy this setting sends traffic through right now, if any.
    pub fn resolve(&self) -> Option<url::Url> {
        match self {
            Setting::Off => None,
            Setting::Custom(u) => parse(u).ok(),
            Setting::System => system(),
        }
    }
}

/// Environment variable that hands the setting to child processes (sign-in windows).
const CHILD_ENV: &str = "YTM_PROXY_CHILD";
const VAULT: &str = "proxy";

static ACTIVE: OnceLock<Setting> = OnceLock::new();

/// Read the setting once at launch (child processes take their parent's).
pub fn init(data_dir: &Path) {
    let s = match std::env::var(CHILD_ENV) {
        Ok(v) if v == "off" => Setting::Off,
        Ok(v) if v == "system" => Setting::System,
        Ok(v) => Setting::Custom(v),
        Err(_) => load(data_dir),
    };
    if let Some(p) = s.resolve() {
        // Not `label`: the language isn't picked yet, and a message looked up now would
        // pick English for the whole run.
        let mode = if matches!(s, Setting::Custom(_)) { "custom" } else { "system" };
        log::info!("proxy: {mode} ({})", redact(&p));
    }
    let _ = ACTIVE.set(s);
}

/// The setting in effect for this run.
pub fn active() -> &'static Setting {
    ACTIVE.get_or_init(Setting::default)
}

/// Whether `s` routes traffic through an external proxy: a custom address, Windows'
/// proxy setting, or `HTTPS_PROXY`/`HTTP_PROXY`/`ALL_PROXY` in the environment.
fn has_proxy(s: &Setting) -> bool {
    match s {
        Setting::Off => false,
        Setting::Custom(_) => s.resolve().is_some(),
        Setting::System => s.resolve().is_some() || env_proxy_any().is_some(),
    }
}

/// Whether requests go through a proxy this run: one set here, or the system's.
pub fn in_use() -> bool {
    match active() {
        Setting::Custom(_) => true,
        Setting::System => system().is_some(),
        Setting::Off => false,
    }
}

/// Whether custom DNS-over-HTTPS is in effect this run (enabled and not superseded by
/// an external proxy).
pub fn dns_active() -> bool {
    !has_proxy(active()) && crate::dns::in_use()
}

pub fn load(data_dir: &Path) -> Setting {
    match std::fs::read_to_string(data_dir.join("proxy")).unwrap_or_default().trim() {
        "off" => Setting::Off,
        "custom" => crate::vault::get(VAULT, data_dir).and_then(|b| String::from_utf8(b).ok()).map_or(Setting::System, Setting::Custom),
        _ => Setting::System,
    }
}

pub fn save(data_dir: &Path, s: &Setting) -> anyhow::Result<()> {
    let mode = match s {
        Setting::System => "system",
        Setting::Off => "off",
        Setting::Custom(u) => {
            parse(u)?;
            crate::vault::set(VAULT, data_dir, u.trim().as_bytes())?;
            "custom"
        }
    };
    if !matches!(s, Setting::Custom(_)) {
        crate::vault::delete(VAULT, data_dir);
    }
    std::fs::write(data_dir.join("proxy"), mode)?;
    Ok(())
}

/// Check a custom proxy URL: scheme, host and port.
pub fn parse(s: &str) -> anyhow::Result<url::Url> {
    let s = s.trim();
    // "host:port" alone means an HTTP proxy, as Windows writes it.
    let full = if s.contains("://") { s.to_owned() } else { format!("http://{s}") };
    let u = url::Url::parse(&full).map_err(|_| BadAddress::NotOne)?;
    anyhow::ensure!(matches!(u.scheme(), "http" | "https" | "socks5" | "socks5h"), BadAddress::Scheme);
    anyhow::ensure!(u.host_str().is_some_and(|h| !h.is_empty()), BadAddress::NoHost);
    anyhow::ensure!(u.port_or_known_default().is_some(), BadAddress::NoPort);
    Ok(u)
}

/// Why an address isn't a proxy's, said in the app's language only once it's shown:
/// `parse` also runs at launch (`init`, and the environment's proxy), before the language
/// is picked, and a message looked up then would pick English for the whole run.
#[derive(Debug, PartialEq)]
pub enum BadAddress {
    NotOne,
    Scheme,
    NoHost,
    NoPort,
}

impl std::fmt::Display for BadAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotOne => crate::tr!("settings-proxy-not-an-address"),
            Self::Scheme => crate::tr!("settings-proxy-scheme"),
            Self::NoHost => crate::tr!("settings-proxy-no-host"),
            Self::NoPort => crate::tr!("settings-proxy-no-port"),
        })
    }
}

impl std::error::Error for BadAddress {}

/// The URL with any password hidden, for logs and the settings page.
pub fn redact(u: &url::Url) -> String {
    let host = u.host_str().unwrap_or_default();
    let port = u.port_or_known_default().map(|p| format!(":{p}")).unwrap_or_default();
    let user = match (u.username(), u.password()) {
        ("", _) => String::new(),
        (name, Some(_)) => format!("{}:•••@", percent(name)),
        (name, None) => format!("{}@", percent(name)),
    };
    format!("{}://{user}{host}{port}", u.scheme())
}

/// Route a client through the active proxy and DNS settings.
pub fn apply(b: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    apply_with(b, active(), crate::dns::resolver())
}

/// The client of `http`, and how it was built to go out: through which exit of which proxy.
struct Shared {
    client: reqwest::Client,
    circuit: u32,
    via: Option<url::Url>,
}

impl Shared {
    fn new(circuit: u32) -> Self {
        let via = active().resolve();
        Self { client: build_for(circuit, via.clone()), circuit, via }
    }
}

/// Tor gives each SOCKS username a circuit of its own, so a new name is a new exit.
/// 0 = no name (the proxy's own choice).
static CIRCUIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static HTTP: std::sync::RwLock<Option<Shared>> = std::sync::RwLock::new(None);

/// Which exit is in use: it changes with each switch (`new_circuit`).
pub fn circuit() -> u32 {
    CIRCUIT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The client for YouTube Music and its streams. It's rebuilt when `new_circuit`
/// picks another exit: pooled connections would otherwise stay on the old one.
pub fn http() -> reqwest::Client {
    shared(|s| s.client.clone())
}

fn shared<T>(get: impl FnOnce(&Shared) -> T) -> T {
    if let Some(s) = HTTP.read().unwrap().as_ref() {
        return get(s);
    }
    get(HTTP.write().unwrap().get_or_insert_with(|| Shared::new(circuit())))
}

/// One like `http`, with connections of its own: for a thread that only drives them while
/// it waits on them. In the shared client's pool, the next request to take one up, a
/// song's perhaps, would get no answer until then. It goes out as `http` does, even if the
/// system's proxy has changed since: a stream's URL is tied to the address it was made for.
pub fn http_alone() -> reqwest::Client {
    let (circuit, via) = shared(|s| (s.circuit, s.via.clone()));
    build_for(circuit, via)
}

/// How long finding and reaching YouTube's servers may take, proxy or not. On a slow
/// line the first contact alone takes about 5 s, the name lookup included (#777).
pub const CONNECT: Duration = Duration::from_secs(15);

/// How long the client for YouTube Music waits.
fn waits(b: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    b.connect_timeout(CONNECT)
        .pool_idle_timeout(Duration::from_secs(30))
        // A server that stops sending mid-response; streams have their own, tighter check.
        .read_timeout(Duration::from_secs(30))
}

/// Google's "unusual traffic" check (`google.com/sorry/…`), where it sends an address it
/// flags. Followed without its cookies, it only redirects back and forth until the
/// redirect limit (#1100), so the client stops there and says what it is.
#[derive(Debug)]
pub struct BotCheck;

impl std::fmt::Display for BotCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::tr!("backend-bot-check"))
    }
}

impl std::error::Error for BotCheck {}

/// Whether `u` is Google's bot check (see [`BotCheck`]).
fn is_bot_check(u: &url::Url) -> bool {
    let host = u.host_str().unwrap_or_default();
    (host == "google.com" || host.ends_with(".google.com")) && (u.path() == "/sorry" || u.path().starts_with("/sorry/"))
}

/// Whether a request failed at Google's bot check: `e` or what it came from is [`BotCheck`].
pub fn hit_bot_check(e: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(e), |e| e.source()).any(|e| e.is::<BotCheck>())
}

/// reqwest's own redirects (up to 10), except into the bot check.
fn redirects() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|a| if is_bot_check(a.url()) { a.error(BotCheck) } else { reqwest::redirect::Policy::default().redirect(a) })
}

/// `via`: the proxy the active setting resolved to.
fn build_for(n: u32, via: Option<url::Url>) -> reqwest::Client {
    let apply = |via| apply_via(reqwest::Client::builder(), active(), via, crate::dns::resolver());
    let b = match (n, via) {
        (1.., Some(plain)) => {
            let mut p = plain.clone();
            let _ = p.set_username(&format!("ytm-rs-{n}"));
            let _ = p.set_password(Some("x"));
            reqwest::Proxy::all(p.as_str()).map_or_else(|_| apply(Some(plain)), |p| reqwest::Client::builder().proxy(p))
        }
        (_, via) => apply(via),
    };
    waits(b)
        .redirect(redirects())
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36")
        .build()
        .unwrap_or_default()
}

/// Whether the proxy can be asked for another exit: a SOCKS proxy without a sign-in
/// of its own, i.e. Tor (which isolates circuits by username).
pub fn can_switch_exit() -> bool {
    active().resolve().is_some_and(|p| p.scheme().starts_with("socks") && p.username().is_empty())
}

/// Move to an exit where YouTube Music is offered (it isn't where the current one
/// is). Asks for a few circuits at once and keeps the first that works; false when
/// the proxy can't switch or none of them did.
pub async fn new_circuit(available: impl AsyncFn(&reqwest::Client) -> bool) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    const AT_ONCE: u32 = 4;
    const ROUNDS: u32 = 3;
    if !can_switch_exit() {
        return false;
    }
    let base = CIRCUIT.load(Relaxed);
    for round in 0..ROUNDS {
        let tries = (1..=AT_ONCE).map(|i| base + round * AT_ONCE + i).map(|n| {
            let available = &available;
            async move {
                let s = Shared::new(n);
                anyhow::ensure!(available(&s.client).await, "no");
                anyhow::Ok(s)
            }
        });
        if let Ok((s, _)) = futures_util::future::select_ok(tries.map(Box::pin)).await {
            log::info!("proxy: switched to another exit (circuit {})", s.circuit);
            CIRCUIT.store(s.circuit, Relaxed);
            *HTTP.write().unwrap() = Some(s);
            return true;
        }
    }
    false
}

fn apply_with(b: reqwest::ClientBuilder, s: &Setting, dns: Option<crate::dns::Resolver>) -> reqwest::ClientBuilder {
    apply_via(b, s, s.resolve(), dns)
}

/// `apply_with`, once `s` is resolved: to `via`.
fn apply_via(b: reqwest::ClientBuilder, s: &Setting, via: Option<url::Url>, dns: Option<crate::dns::Resolver>) -> reqwest::ClientBuilder {
    let b = match (s, via) {
        // Outside Windows that's the environment, which reqwest reads by itself (NO_PROXY too).
        (Setting::System, _) if cfg!(not(windows)) => b,
        (_, Some(p)) => match reqwest::Proxy::all(p.as_str()) {
            Ok(proxy) => b.proxy(proxy),
            Err(e) => {
                log::warn!("proxy {}: {e}", redact(&p));
                b
            }
        },
        (Setting::Off, None) => b.no_proxy(),
        // System with nothing set in Windows: reqwest still honours HTTPS_PROXY & co.
        _ => b,
    };
    // When an external proxy is active, the proxy resolves target hostnames itself;
    // otherwise attach our custom DoH resolver if one is configured.
    if !has_proxy(s)
        && let Some(r) = dns
    {
        b.dns_resolver(std::sync::Arc::new(r))
    } else {
        b
    }
}

/// Hand the active setting to a child process (the sign-in windows). A proxy the
/// webview can't use itself, or a custom DNS resolver, goes through the local relay instead.
pub fn pass_to(cmd: &mut std::process::Command) {
    let v = match (active(), RELAY.get()) {
        (_, Some(port)) if needs_relay() => format!("http://127.0.0.1:{port}"),
        (Setting::Off, _) => "off".to_owned(),
        (Setting::Custom(u), _) => u.clone(),
        (Setting::System, _) => "system".to_owned(),
    };
    cmd.env(CHILD_ENV, v);
}

static RELAY: OnceLock<u16> = OnceLock::new();

/// Whether the sign-in windows (or yt-dlp) need the local CONNECT relay: Chromium can't
/// sign in to a SOCKS proxy at all, and for an HTTP one it would ask in a box of its own;
/// WebKitGTK is only told a host and port. When custom DNS is active without an external
/// proxy, the relay also lets the webview and yt-dlp resolve through it.
pub fn needs_relay() -> bool {
    let p = match active() {
        Setting::Custom(_) => active().resolve(),
        _ if cfg!(target_os = "linux") => webkit_proxy(),
        _ => None,
    };
    p.is_some_and(|p| !p.username().is_empty() || p.scheme().starts_with("socks") || p.scheme() == "https") || dns_active()
}

/// The proxy a WebKitGTK window is told. A system one that's `https://`, or that
/// `NO_PROXY` skips for Google, is left to WebKit, which reads those variables itself.
fn webkit_proxy() -> Option<url::Url> {
    match active() {
        Setting::System => system().filter(|p| p.scheme() != "https" && !no_proxy("accounts.google.com")),
        s => s.resolve(),
    }
}

/// Whether `NO_PROXY` sends `host` direct.
fn no_proxy(host: &str) -> bool {
    let list = ["NO_PROXY", "no_proxy"].iter().find_map(|k| std::env::var(k).ok()).unwrap_or_default();
    list.trim() == "*" || list.split(',').map(|e| e.trim().trim_start_matches('*').trim_start_matches('.')).any(|e| !e.is_empty() && (host == e || host.ends_with(&format!(".{e}"))))
}

/// A local, password-free HTTP proxy (CONNECT only) on a random loopback port that
/// forwards through the custom proxy with its credentials. Runs on the caller's
/// tokio runtime for the life of the app.
pub async fn start_relay() -> anyhow::Result<u16> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    tokio::spawn(async move {
        loop {
            let Ok((mut client, _)) = listener.accept().await else { continue };
            tokio::spawn(async move {
                if let Err(e) = relay_one(&mut client).await {
                    log::debug!("proxy relay: {e:#}");
                }
            });
        }
    });
    let _ = RELAY.set(port);
    log::info!("proxy: sign-in windows go through a local relay on port {port}");
    Ok(port)
}

async fn relay_one(client: &mut TcpStream) -> anyhow::Result<()> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        anyhow::ensure!(head.len() < 8192, "oversized request");
        head.push(client.read_u8().await?);
    }
    let text = String::from_utf8_lossy(&head);
    let mut first = text.lines().next().unwrap_or_default().split_whitespace();
    let (method, target) = (first.next().unwrap_or_default(), first.next().unwrap_or_default());
    if method != "CONNECT" {
        client.write_all(b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n").await?;
        anyhow::bail!("{method} isn't CONNECT");
    }
    let (host, port) = target.rsplit_once(':').ok_or_else(|| anyhow::anyhow!("bad target {target}"))?;
    let mut upstream = match connect(host, port.parse()?).await {
        Ok(s) => s,
        Err(e) => {
            client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n").await?;
            return Err(e);
        }
    };
    client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
    tokio::io::copy_bidirectional(client, &mut upstream).await?;
    Ok(())
}

/// A sign-in window's webview. WebView2 follows Windows' proxy by itself, so only a
/// custom proxy, or none at all, needs saying. (Chromium takes no password here: an
/// authenticated proxy asks for it in the window.) WebKitGTK goes by the desktop's
/// proxy settings, which outside GNOME and KDE are usually none: it's told whichever
/// proxy is in effect. `unbound`: no device-bound sessions (see `login::run`).
pub fn webview(b: wry::WebViewBuilder<'_>, unbound: bool) -> wry::WebViewBuilder<'_> {
    #[cfg(windows)]
    {
        use wry::WebViewBuilderExtWindows;
        // wry's own defaults, which these arguments replace.
        const DEFAULT: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
        let features = if unbound { format!("{DEFAULT},DeviceBoundSessions,EnableBoundSessionCredentials") } else { DEFAULT.to_owned() };
        match (active(), active().resolve()) {
            (Setting::Off, _) => return b.with_additional_browser_args(format!("{features} --no-proxy-server")),
            (Setting::Custom(_), Some(p)) => {
                let scheme = if p.scheme().starts_with("socks") { "socks5" } else { p.scheme() };
                let (host, port) = (p.host_str().unwrap_or_default(), p.port_or_known_default().unwrap_or(8080));
                return b.with_additional_browser_args(format!("{features} --proxy-server={scheme}://{host}:{port}"));
            }
            _ if unbound => return b.with_additional_browser_args(features),
            _ => {}
        }
    }
    #[cfg(not(windows))]
    let _ = unbound;
    #[cfg(target_os = "linux")]
    if let Some(p) = webkit_proxy() {
        let endpoint = wry::ProxyEndpoint { host: p.host_str().unwrap_or_default().to_owned(), port: p.port_or_known_default().unwrap_or(8080).to_string() };
        return b.with_proxy_config(if p.scheme().starts_with("socks") { wry::ProxyConfig::Socks5(endpoint) } else { wry::ProxyConfig::Http(endpoint) });
    }
    b
}

/// For yt-dlp: `--proxy <url>`, or `--proxy ""` (direct) when the proxy is off. One with
/// a password goes by `ytdlp_env` instead: other programs can read a command line.
/// When custom DNS is active without an external proxy, route through the local relay.
pub fn ytdlp_args() -> Vec<String> {
    match (active(), active().resolve()) {
        (_, Some(p)) if !has_login(&p) => vec!["--proxy".into(), p.to_string()],
        (_, None) if dns_active() => match RELAY.get() {
            Some(port) => vec!["--proxy".into(), format!("http://127.0.0.1:{port}")],
            None if matches!(active(), Setting::Off) => vec!["--proxy".into(), String::new()],
            None => vec![],
        },
        (Setting::Off, None) => vec!["--proxy".into(), String::new()],
        _ => vec![],
    }
}

/// A proxy with a login, in the environment yt-dlp reads when it isn't given `--proxy`.
pub fn ytdlp_env(cmd: &mut std::process::Command) {
    let Some(p) = active().resolve().filter(has_login) else { return };
    let url = p.to_string();
    // Lowercase wins on Unix; on Windows these are the same variables.
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"] {
        cmd.env(name, &url);
    }
    // Like `--proxy`, for everything.
    cmd.env_remove("NO_PROXY").env_remove("no_proxy");
}

fn has_login(p: &url::Url) -> bool {
    !p.username().is_empty() || p.password().is_some()
}

/// A TCP connection to `host:port`, through the active proxy (or custom DNS resolver)
/// when one is set. Used for Listen together's WebSocket and the local CONNECT relay.
pub async fn connect(host: &str, port: u16) -> anyhow::Result<TcpStream> {
    let Some(p) = active().resolve().or_else(env_proxy) else {
        if let Some(r) = crate::dns::resolver() {
            let ips = r.lookup(host).await?;
            let mut last_err = None;
            for ip in ips {
                match TcpStream::connect(std::net::SocketAddr::new(ip, port)).await {
                    Ok(s) => return Ok(s),
                    Err(e) => last_err = Some(e),
                }
            }
            return Err(last_err.map(anyhow::Error::from).unwrap_or_else(|| anyhow::anyhow!("no reachable address for {host}")));
        }
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        return Ok(TcpStream::connect((bare, port)).await?);
    };
    let (ph, pp) = (p.host_str().unwrap_or_default().to_owned(), p.port_or_known_default().unwrap_or(8080));
    let mut s = TcpStream::connect((ph.as_str(), pp)).await?;
    match p.scheme() {
        "socks5" | "socks5h" => socks5(&mut s, &p, host, port).await?,
        "http" => http_connect(&mut s, &p, host, port).await?,
        other => anyhow::bail!("can't tunnel through a {other}:// proxy"),
    }
    Ok(s)
}

async fn http_connect(s: &mut TcpStream, p: &url::Url, host: &str, port: u16) -> anyhow::Result<()> {
    let mut req = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if !p.username().is_empty() {
        use base64::Engine;
        let user = percent(p.username());
        let pass = percent(p.password().unwrap_or_default());
        req += &format!("Proxy-Authorization: Basic {}\r\n", base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}")));
    }
    req += "\r\n";
    s.write_all(req.as_bytes()).await?;
    // Read the response head byte by byte, so nothing past it is consumed.
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        anyhow::ensure!(head.len() < 8192, "proxy sent an oversized response");
        head.push(s.read_u8().await?);
    }
    let status = String::from_utf8_lossy(&head);
    let line = status.lines().next().unwrap_or_default();
    anyhow::ensure!(line.split_whitespace().nth(1) == Some("200"), "proxy refused the connection: {line}");
    Ok(())
}

async fn socks5(s: &mut TcpStream, p: &url::Url, host: &str, port: u16) -> anyhow::Result<()> {
    let auth = !p.username().is_empty();
    s.write_all(if auth { &[5, 2, 0, 2] } else { &[5, 1, 0] }).await?;
    let mut reply = [0u8; 2];
    s.read_exact(&mut reply).await?;
    match reply {
        [5, 0] => {}
        [5, 2] => {
            let (user, pass) = (percent(p.username()), percent(p.password().unwrap_or_default()));
            let mut msg = vec![1, user.len() as u8];
            msg.extend(user.as_bytes());
            msg.push(pass.len() as u8);
            msg.extend(pass.as_bytes());
            s.write_all(&msg).await?;
            s.read_exact(&mut reply).await?;
            anyhow::ensure!(reply[1] == 0, "the SOCKS proxy rejected the username or password");
        }
        _ => anyhow::bail!("the SOCKS proxy wants a sign-in Aeri doesn't support"),
    }
    s.write_all(&socks5_connect(host, port)).await?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await?;
    anyhow::ensure!(head[1] == 0, "the SOCKS proxy couldn't connect (code {})", head[1]);
    // Skip the bound address it reports.
    let skip = match head[3] {
        1 => 4,
        4 => 16,
        3 => s.read_u8().await? as usize,
        _ => anyhow::bail!("unexpected SOCKS reply"),
    };
    let mut rest = vec![0u8; skip + 2];
    s.read_exact(&mut rest).await?;
    Ok(())
}

/// The SOCKS5 CONNECT request for `host:port`: an IP address as one (IPv4 or IPv6, with or
/// without its brackets), anything else as a name for the proxy to resolve.
fn socks5_connect(host: &str, port: u16) -> Vec<u8> {
    let mut req = vec![5, 1, 0];
    match host.trim_start_matches('[').trim_end_matches(']').parse() {
        Ok(std::net::IpAddr::V4(ip)) => {
            req.push(1);
            req.extend(ip.octets());
        }
        Ok(std::net::IpAddr::V6(ip)) => {
            req.push(4);
            req.extend(ip.octets());
        }
        Err(_) => {
            req.extend([3, host.len() as u8]);
            req.extend(host.as_bytes());
        }
    }
    req.extend(port.to_be_bytes());
    req
}

fn percent(s: &str) -> String {
    url::form_urlencoded::parse(format!("x={s}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default()
}

/// `HTTPS_PROXY`/`HTTP_PROXY`/`ALL_PROXY`, which reqwest honours by itself; Listen together
/// and `has_proxy` read them here.
fn env_proxy() -> Option<url::Url> {
    if matches!(active(), Setting::Off) {
        return None;
    }
    env_proxy_any()
}

fn env_proxy_any() -> Option<url::Url> {
    env_var(&["HTTPS_PROXY", "https_proxy"]).or_else(|| env_var(&["HTTP_PROXY", "http_proxy"])).or_else(|| env_var(&["ALL_PROXY", "all_proxy"]))
}

/// The first of `names` that's set, even to nothing, as reqwest reads them.
fn env_var(names: &[&str]) -> Option<url::Url> {
    names.iter().find_map(|k| std::env::var(k).ok()).and_then(|v| parse(&v).ok())
}

/// The proxy Windows is set to use (Settings › Network › Proxy › Manual), if on.
/// Setup scripts (PAC) aren't read. Elsewhere, the one the environment sets for
/// https, as reqwest picks it.
pub fn system() -> Option<url::Url> {
    #[cfg(windows)]
    {
        let (enabled, server) = windows_proxy()?;
        if !enabled || server.trim().is_empty() {
            return None;
        }
        // "host:port", or per protocol: "http=h:p;https=h:p;socks=h:p".
        let pick = |key: &str| server.split(';').find_map(|part| part.trim().strip_prefix(key).map(str::to_owned));
        let addr = if server.contains('=') {
            pick("https=").or_else(|| pick("http=")).map(|a| format!("http://{a}")).or_else(|| pick("socks=").map(|a| format!("socks5://{a}")))?
        } else {
            format!("http://{}", server.trim())
        };
        parse(&addr).ok()
    }
    #[cfg(not(windows))]
    env_var(&["HTTPS_PROXY", "https_proxy"]).or_else(|| env_var(&["ALL_PROXY", "all_proxy"]))
}

#[cfg(windows)]
fn windows_proxy() -> Option<(bool, String)> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings");
    // SAFETY: out-buffers sized to what we pass; the strings are static.
    unsafe {
        let mut enabled = 0u32;
        let mut size = 4u32;
        let ok = RegGetValueW(HKEY_CURRENT_USER, key, w!("ProxyEnable"), RRF_RT_REG_DWORD, None, Some(&mut enabled as *mut u32 as *mut _), Some(&mut size));
        if ok.is_err() {
            return Some((false, String::new()));
        }
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let ok = RegGetValueW(HKEY_CURRENT_USER, key, w!("ProxyServer"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size));
        let server = if ok.is_ok() { String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]) } else { String::new() };
        Some((enabled != 0, server))
    }
}

/// Try a proxy and DNS setting before saving: one request through them to YouTube Music.
pub async fn test(s: &Setting, dns: &crate::dns::Setting) -> anyhow::Result<Duration> {
    if let Setting::Custom(u) = s {
        parse(u)?;
    }
    let effective_proxy = s.resolve().or_else(|| matches!(s, Setting::System).then(env_proxy_any).flatten());
    let resolver = if effective_proxy.is_some() { None } else { crate::dns::resolver_for(dns)? };
    // As long as the app itself would wait, so a slow line that works isn't failed here.
    let testing_dns = resolver.is_some();
    let http = apply_with(reqwest::Client::builder().connect_timeout(CONNECT).timeout(CONNECT + Duration::from_secs(5)).redirect(redirects()), s, resolver).build()?;
    let t0 = Instant::now();
    if let Err(e) = http.get("https://music.youtube.com/generate_204").send().await.and_then(|r| r.error_for_status()) {
        anyhow::ensure!(!hit_bot_check(&e), BotCheck);
        anyhow::bail!(plain(e.without_url(), s.resolve().as_ref(), testing_dns));
    }
    let took = t0.elapsed();
    // Reaching YouTube isn't enough: where the proxy comes out, YouTube Music must be offered.
    if !crate::ytmapi::offered(&http).await? {
        let tor = s.resolve().is_some_and(|p| p.scheme().starts_with("socks") && p.username().is_empty());
        anyhow::ensure!(tor, "it connects, but YouTube Music isn't available where this proxy comes out. Try a server in another country.");
        log::info!("proxy test: this exit isn't offered YouTube Music; the app switches exits by itself");
    }
    Ok(took)
}

/// The usual ways a proxy (or DoH) test fails, said plainly.
fn plain(e: reqwest::Error, proxy: Option<&url::Url>, testing_dns: bool) -> String {
    let mut chain = e.to_string();
    let mut src = std::error::Error::source(&e);
    while let Some(s) = src {
        chain += &format!(": {s}");
        src = s.source();
    }
    let lower = chain.to_lowercase();
    if testing_dns
        && (lower.contains("doh")
            || lower.contains("dns-over-https")
            || lower.contains("dns server")
            || lower.contains("dns response")
            || lower.contains("no dns records")
            || lower.contains("non-https"))
    {
        return chain;
    }
    let at = proxy.map(|p| format!("{}:{}", p.host_str().unwrap_or_default(), p.port_or_known_default().unwrap_or(0))).unwrap_or_default();
    if lower.contains("10061") || lower.contains("refused") {
        crate::tr!("settings-proxy-not-answering", address = at)
    } else if e.is_timeout() || lower.contains("timed out") {
        crate::tr!("settings-proxy-timed-out").to_owned()
    } else if lower.contains("407") || lower.contains("authentication") || lower.contains("auth") {
        crate::tr!("settings-proxy-sign-in-refused").to_owned()
    } else if lower.contains("dns") || lower.contains("resolve") || lower.contains("11001") {
        crate::tr!("settings-proxy-not-found").to_owned()
    } else {
        e.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line where finding YouTube's servers takes 6 s (#777): the client waits for it
    /// rather than give up on the first contact. Time is paused, so the wait is instant.
    #[tokio::test(start_paused = true)]
    async fn a_slow_first_contact_is_waited_for() {
        struct Slow;
        impl reqwest::dns::Resolve for Slow {
            fn resolve(&self, _: reqwest::dns::Name) -> reqwest::dns::Resolving {
                Box::pin(async {
                    tokio::time::sleep(Duration::from_secs(6)).await;
                    Err("looked up".into())
                })
            }
        }
        let http = waits(reqwest::Client::builder().no_proxy().dns_resolver(std::sync::Arc::new(Slow))).build().unwrap();
        let e = http.get("http://music.youtube.test/").send().await.unwrap_err();
        let chain = format!("{:?}", anyhow::Error::new(e));
        assert!(chain.contains("looked up"), "{chain}");
    }

    #[test]
    fn knows_googles_bot_check() {
        let check = |u: &str| is_bot_check(&url::Url::parse(u).unwrap());
        assert!(check("https://www.google.com/sorry/index?continue=https://music.youtube.com/&q=x"));
        assert!(check("https://google.com/sorry"));
        assert!(check("https://ipv4.google.com/sorry/index"));
        // Not the check: other paths, other hosts, hosts dressed up as Google.
        assert!(!check("https://www.google.com/search?q=sorry"));
        assert!(!check("https://www.google.com/sorrynotsorry"));
        assert!(!check("https://music.youtube.com/sorry/index"));
        assert!(!check("https://google.com.example.org/sorry/index"));
        assert!(!check("https://notgoogle.com/sorry/index"));
    }

    /// One answer from a server on this machine: `response`, whatever is asked.
    async fn serve_once(response: &'static str) -> std::net::SocketAddr {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut buf = [0; 4096];
            let _ = s.read(&mut buf).await;
            let _ = s.write_all(response.as_bytes()).await;
        });
        addr
    }

    /// A redirect into the bot check stops there as a [`BotCheck`] (#1100), without
    /// asking Google; other redirects are followed as before.
    #[tokio::test]
    async fn stops_at_the_bot_check() {
        let client = || reqwest::Client::builder().no_proxy().redirect(redirects()).build().unwrap();
        let addr = serve_once("HTTP/1.1 302 Found\r\nLocation: https://www.google.com/sorry/index?continue=https://music.youtube.com/&q=token\r\nContent-Length: 0\r\n\r\n").await;
        let e = client().get(format!("http://{addr}/")).send().await.unwrap_err();
        assert!(hit_bot_check(&e), "{e:?}");

        let end = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await;
        let to_end: &'static str = format!("HTTP/1.1 302 Found\r\nLocation: http://{end}/\r\nContent-Length: 0\r\n\r\n").leak();
        let addr = serve_once(to_end).await;
        let resp = client().get(format!("http://{addr}/")).send().await.unwrap();
        assert_eq!(resp.text().await.unwrap(), "ok");
    }

    /// A client goes through the proxy it's given, not what the setting says by now.
    #[tokio::test]
    async fn a_client_keeps_to_the_proxy_its_given() {
        const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
        let now = Setting::Custom("http://127.0.0.1:0".into());
        for n in [0, 1] {
            let via = parse(&serve_once(OK).await.to_string()).ok();
            let client = if n == 0 { apply_via(reqwest::Client::builder(), &now, via, None).build().unwrap() } else { build_for(n, via) };
            // A name only the proxy would take.
            assert_eq!(client.get("http://example.invalid/").send().await.unwrap().text().await.unwrap(), "ok");
        }
    }

    #[test]
    fn parses_proxy_addresses() {
        assert_eq!(parse("127.0.0.1:8080").unwrap().as_str(), "http://127.0.0.1:8080/");
        assert_eq!(parse("socks5://u:p@10.0.0.2:1080").unwrap().username(), "u");
        let why = |s: &str| parse(s).unwrap_err().downcast::<BadAddress>().unwrap();
        assert_eq!(why("ftp://x:1"), BadAddress::Scheme);
        assert_eq!(why("http://"), BadAddress::NotOne);
        assert_eq!(why("not a url at all"), BadAddress::NotOne);
        assert_eq!(why("socks5://"), BadAddress::NoHost);
        let u = parse("http://me:secret@host:3128").unwrap();
        assert_eq!(redact(&u), "http://me:•••@host:3128");
    }

    #[test]
    fn socks5_sends_ip_addresses_as_addresses() {
        assert_eq!(socks5_connect("10.0.0.2", 443), [5, 1, 0, 1, 10, 0, 0, 2, 1, 187]);
        let v6 = [5, 1, 0, 4, 0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 187];
        assert_eq!(socks5_connect("2001:db8::1", 443), v6);
        assert_eq!(socks5_connect("[2001:db8::1]", 443), v6);
        let mut name = vec![5, 1, 0, 3, 11];
        name.extend(b"example.com");
        name.extend([1, 187]);
        assert_eq!(socks5_connect("example.com", 443), name);
    }
}
