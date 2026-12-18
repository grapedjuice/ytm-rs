//! Last-resort stream resolution through yt-dlp: age-restricted songs on accounts
//! without Premium (whose signed-in web streams need a PO token), or when the native
//! signed-in path in `webmusic` breaks. yt-dlp solves the URL challenges with Node or
//! Deno, which it can't get the audio without; where neither is installed, with the
//! Node fetched for it (`node`), and with QuickJS while that's on its way.
//!
//! yt-dlp is downloaded into the app's data folder on first use and refreshed
//! weekly; QuickJS likewise, only where there's no Node or Deno, and monthly. Both come
//! from their latest GitHub release and must match the SHA-256 its API gives. The signed-in session is passed as a Netscape cookies file that exists
//! only for the duration of the call.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use sha2::{Digest, Sha256};

#[cfg(windows)]
const BIN: &str = "yt-dlp.exe";
#[cfg(not(windows))]
const BIN: &str = "yt-dlp";
#[cfg(all(windows, not(target_arch = "aarch64")))]
const ASSET: &str = "yt-dlp.exe";
#[cfg(all(windows, target_arch = "aarch64"))]
const ASSET: &str = "yt-dlp_arm64.exe";
#[cfg(target_os = "macos")]
const ASSET: &str = "yt-dlp_macos";
#[cfg(all(unix, not(target_os = "macos")))]
const ASSET: &str = "yt-dlp_linux";

const REPO: &str = "yt-dlp/yt-dlp";

const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

/// QuickJS-ng's interpreter, for yt-dlp to solve the challenges with when there's no Node
/// or Deno. No build for Windows on Arm: the x64 one runs there.
#[cfg(windows)]
const QJS: &str = "qjs.exe";
#[cfg(not(windows))]
const QJS: &str = "qjs";
#[cfg(all(windows, target_arch = "x86"))]
const QJS_ASSET: &str = "qjs-windows-x86.exe";
#[cfg(all(windows, not(target_arch = "x86")))]
const QJS_ASSET: &str = "qjs-windows-x86_64.exe";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const QJS_ASSET: &str = "qjs-darwin-arm64";
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const QJS_ASSET: &str = "qjs-darwin-x86_64";
#[cfg(all(unix, not(target_os = "macos"), target_arch = "aarch64"))]
const QJS_ASSET: &str = "qjs-linux-aarch64";
#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "aarch64")))]
const QJS_ASSET: &str = "qjs-linux-x86_64";

const QJS_REPO: &str = "quickjs-ng/quickjs";

const QJS_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// The AAC file (140).
    File,
    /// The Opus file (251), for a download saved as .opus; the AAC file where there's none.
    Opus,
    SafariHls,
}

pub struct Stream {
    pub url: String,
    pub size: u64,
    pub duration_ms: u64,
    pub user_agent: String,
    /// youtube.com cookies yt-dlp saved changed, as `Set-Cookie` lines.
    pub replaced: Vec<String>,
    /// When the stream may be fetched (Unix time, s). The TV player's URLs come with
    /// the length of the ad before the song, and googlevideo refuses them (403) until
    /// it would have played.
    pub available_at: Option<f64>,
    /// Opus in WebM, not AAC in MP4.
    pub opus: bool,
    /// YouTube's format number (its `format_id`, "140-1" for a dub's).
    pub itag: Option<u32>,
    /// The bitrate yt-dlp gives (bps).
    pub bitrate: Option<u64>,
}

/// The longest wait for a stream's `available_at` (a 30 s ad, and some): one asking
/// for more is passed over.
const MAX_WAIT: Duration = Duration::from_secs(45);

/// How long to wait at `now` (Unix time, s) before a stream that's `available_at` can
/// be fetched.
fn wait_for(available_at: Option<f64>, now: f64) -> anyhow::Result<Duration> {
    let secs = available_at.map_or(0.0, |at| at - now);
    if !secs.is_finite() || secs <= 0.0 {
        return Ok(Duration::ZERO);
    }
    anyhow::ensure!(secs <= MAX_WAIT.as_secs_f64(), "YouTube holds this stream back for {secs:.0} s");
    Ok(Duration::from_secs_f64(secs))
}

/// How often a held-back stream is asked whether it's open yet.
const PROBE_EVERY: Duration = Duration::from_millis(250);

/// What googlevideo's answer to a probe (`status`; `None` when it failed) means, `left`
/// before the stream's `available_at`: `None` when it's open, else how long to wait
/// before going on. It holds the stream back with 403s only, and opens it 2–4 s before
/// `available_at` (yt-dlp rounds up, and counts from its own clock; #1020).
fn after_probe(status: Option<u16>, left: Duration) -> Option<Duration> {
    match status {
        Some(200 | 206) => None,
        Some(403) => Some(left.min(PROBE_EVERY)),
        // Not the hold: the rest of the wait, as before.
        _ => Some(left),
    }
}

/// Asked during a wait for a stream: whether what it's for is moot now (the song was
/// skipped), so the wait ends without another request.
pub type Cancel<'a> = &'a (dyn Fn() -> bool + Send + Sync);

/// A wait for a stream ended early: what it was for is moot.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no longer wanted")
    }
}

impl std::error::Error for Cancelled {}

/// Sleeps `d`, looking at `cancel` every `PROBE_EVERY`.
async fn pause(d: Duration, cancel: Cancel<'_>) -> Result<(), Cancelled> {
    let until = tokio::time::Instant::now() + d;
    loop {
        if cancel() {
            return Err(Cancelled);
        }
        let left = until.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        tokio::time::sleep(left.min(PROBE_EVERY)).await;
    }
}

/// Waits until googlevideo lets the File stream be fetched: at most until `until`, which
/// is yt-dlp's `available_at`, asking for its first byte every `PROBE_EVERY` meanwhile.
/// `probe` gets what's left of the wait as its timeout, and answers with the status.
async fn wait_until_open<F: Future<Output = Option<u16>>>(until: tokio::time::Instant, cancel: Cancel<'_>, mut probe: impl FnMut(Duration) -> F) -> Result<(), Cancelled> {
    loop {
        if cancel() {
            return Err(Cancelled);
        }
        let left = until.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        let status = probe(left).await;
        // What's left after the probe, which may have taken most of it.
        let left = until.saturating_duration_since(tokio::time::Instant::now());
        match after_probe(status, left) {
            Some(d) => pause(d, cancel).await?,
            None => {
                log::info!("the stream opened {:.1} s early", left.as_secs_f64());
                return Ok(());
            }
        }
    }
}

/// Path to an up-to-date `name` in the data folder, downloading `asset` from the latest
/// release of GitHub's `repo` if it's missing or older than `max_age`. When a newer one
/// can't be fetched, the one there goes on being used, and the next song tries again.
async fn ensure(http: &reqwest::Client, data_dir: &Path, name: &str, repo: &str, asset: &str, max_age: Duration) -> anyhow::Result<PathBuf> {
    let bin = data_dir.join(name);
    let fresh = std::fs::metadata(&bin)
        .and_then(|m| m.modified())
        .is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < max_age);
    if fresh {
        return Ok(bin);
    }
    match fetch(http, &bin, repo, asset).await {
        Err(e) if bin.is_file() => {
            let days = std::fs::metadata(&bin).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|d| d.as_secs() / 86400);
            let age = days.map_or_else(String::new, |d| format!(", {d} days old"));
            let version = if name == BIN {
                let bin = bin.clone();
                tokio::task::spawn_blocking(move || version_of(&bin)).await.ok().flatten().map(|v| format!(" {v}"))
            } else {
                None
            };
            log::warn!("couldn't fetch a newer {name}, using the one here ({name}{}{age}): {e:#}", version.unwrap_or_default());
        }
        r => r?,
    }
    Ok(bin)
}

/// yt-dlp's version, asked of the binary once and remembered until the file changes
/// (a refresh), so a song doesn't start another process for it.
fn version_of(bin: &Path) -> Option<String> {
    static CACHE: std::sync::Mutex<Option<(SystemTime, String)>> = std::sync::Mutex::new(None);
    let modified = std::fs::metadata(bin).and_then(|m| m.modified()).ok()?;
    if let Some((at, v)) = CACHE.lock().ok()?.as_ref()
        && *at == modified
    {
        return Some(v.clone());
    }
    let mut cmd = Command::new(bin);
    cmd.arg("--version").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok().filter(|o| o.status.success())?;
    let v = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if v.is_empty() || v.len() > 40 {
        return None;
    }
    *CACHE.lock().ok()? = Some((modified, v.clone()));
    Some(v)
}

/// Downloads `asset` from `repo`'s latest release to `bin`, checked against the SHA-256
/// GitHub's API gives for it: it's a program this app runs, with the session's cookies.
async fn fetch(http: &reqwest::Client, bin: &Path, repo: &str, asset: &str) -> anyhow::Result<()> {
    let get = |url: String, secs: u64| async move { http.get(url).timeout(Duration::from_secs(secs)).send().await?.error_for_status() };
    let release: Value = crate::update::github_api(http, &format!("https://api.github.com/repos/{repo}/releases/latest")).await?.json().await?;
    let (url, want) = download_of(&release, asset).ok_or_else(|| anyhow::anyhow!("{repo}'s latest release has no {asset} with a SHA-256"))?;
    log::info!("downloading {asset}");
    let bytes = get(url, 120).await?.bytes().await?;
    let got = format!("{:x}", Sha256::digest(&bytes));
    anyhow::ensure!(got == want, "{asset}'s SHA-256 is {got}, not {want}");
    let tmp = bin.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&tmp, bin)?;
    Ok(())
}

/// Where a release has `asset`, and its SHA-256.
fn download_of(release: &Value, asset: &str) -> Option<(String, String)> {
    let a = release["assets"].as_array()?.iter().find(|a| a["name"] == asset)?;
    Some((a["browser_download_url"].as_str()?.to_owned(), crate::update::asset_sha256(a)?))
}

/// Cookie files a crash left behind, with the session in them: nothing's using them at launch.
pub fn remove_leftover_cookies(data_dir: &Path) {
    let Ok(files) = std::fs::read_dir(data_dir) else { return };
    for f in files.flatten() {
        let name = f.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("cookies-") && name.ends_with(".txt") {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// Whether yt-dlp will find a JavaScript runtime of its own: Node or Deno on the `PATH`.
fn has_runtime() -> bool {
    let exe = |name: &str| if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() };
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|dir| ["node", "deno"].iter().any(|n| dir.join(exe(n)).is_file()))
}

/// `cancel`: the stream isn't wanted any more, so a wait for it ends (`Cancelled`).
pub async fn resolve(http: &reqwest::Client, data_dir: &Path, cookie: &str, video_id: &str, format: Format, cancel: Cancel<'_>) -> anyhow::Result<Stream> {
    let bin = ensure(http, data_dir, BIN, REPO, ASSET, MAX_AGE).await?;
    // Signed in, yt-dlp can't get at the audio without solving YouTube's challenges: with
    // Node or Deno installed, or the Node fetched for it. Until that's here, QuickJS, at
    // about twice the time a song.
    let runtime = if has_runtime() {
        None
    } else if let Some(node) = crate::node::installed(http, data_dir) {
        Some(format!("node:{}", node.display()))
    } else {
        crate::node::fetch_later(http, data_dir);
        match ensure(http, data_dir, QJS, QJS_REPO, QJS_ASSET, QJS_MAX_AGE).await {
            Ok(p) => Some(format!("quickjs:{}", p.display())),
            Err(e) => {
                log::warn!("no Node or Deno, and QuickJS couldn't be fetched: {e:#}");
                None
            }
        }
    };
    let data_dir = data_dir.to_owned();
    let (cookie, video_id) = (cookie.to_owned(), video_id.to_owned());
    let mut s = tokio::task::spawn_blocking(move || {
        let version = version_of(&bin);
        let with = match runtime.as_deref() {
            None if has_runtime() => "node or deno (PATH)",
            None => "no runtime",
            Some(r) if r.starts_with("node:") => "node (app)",
            Some(_) => "quickjs",
        };
        log::info!("yt-dlp: {} with {with}", version.as_deref().unwrap_or("unknown version"));
        run(&bin, version.as_deref(), runtime.as_deref(), &data_dir, &video_id, &cookie, format)
    })
    .await??;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let wait = wait_for(s.available_at, now)?;
    if !wait.is_zero() {
        log::info!("waiting up to {:.1} s for the stream, as YouTube asks", wait.as_secs_f64());
        match format {
            Format::SafariHls => pause(wait, cancel).await?,
            Format::File | Format::Opus => {
                let probe = |left| {
                    let get = http.get(&s.url).header("User-Agent", &s.user_agent).header(reqwest::header::RANGE, "bytes=0-0").timeout(left);
                    async move { get.send().await.ok().map(|r| r.status().as_u16()) }
                };
                wait_until_open(tokio::time::Instant::now() + wait, cancel, probe).await?;
            }
        }
    }
    // The range downloader needs the exact size; yt-dlp sometimes only estimates it.
    if format != Format::SafariHls && s.size == 0 {
        // Errors leave the URL out: it carries the client's IP address and signatures (logs).
        let head = http.head(&s.url).header("User-Agent", &s.user_agent).send().await.and_then(reqwest::Response::error_for_status).map_err(reqwest::Error::without_url)?;
        // Not `content_length()`: for a HEAD response that reports the empty body.
        let len = head.headers().get(reqwest::header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        s.size = len.filter(|&n| n > 0).ok_or_else(|| anyhow::anyhow!("unknown stream size"))?;
    }
    Ok(s)
}

// Cookie contents must be private from creation, even with a permissive umask.
// Exclusive creation also rejects an existing file or symlink without touching it.
fn create_cookie_file(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// The one `--extractor-args` value: builds older than 2026.11.23 default to a player
/// script they can't solve, so they're asked for the `tv` one. Newer builds choose a
/// solvable one themselves (2026.12.06 picks `tv` or `tcl` by the player), and forcing
/// `tv` fails a signed-in song there (`KeyError('tv')`); they're asked for their default,
/// even if a yt-dlp config file asks for another. Up to 2026.12.06 an empty variant
/// means that. From 2026.12.12 an empty one is an invalid name that leaves the player
/// unsolved, and the word is `default`, which older builds don't know. A build whose
/// version can't be read is taken for a current one. Kept in a single value, as that's
/// what yt-dlp merges.
fn extractor_args(format: Format, version: Option<&str>) -> String {
    // Versions are dates (`2026.11.23`, nightlies add a time), so they sort as text.
    let variant = match version {
        Some(v) if v < "2026.11.23" => "tv",
        Some(v) if v < "2026.12.12" => "",
        _ => "default",
    };
    match format {
        Format::File | Format::Opus => format!("youtube:player_js_variant={variant}"),
        Format::SafariHls => format!("youtube:player_client=web_safari;player_js_variant={variant}"),
    }
}

/// `version`: the binary's own (`version_of`). `runtime`: a JavaScript runtime yt-dlp is
/// told about (`node:<path>`, `quickjs:<path>`) when there's no Node or Deno on the `PATH`
/// for it to find.
fn run(bin: &Path, version: Option<&str>, runtime: Option<&str>, data_dir: &Path, video_id: &str, cookie: &str, format: Format) -> anyhow::Result<Stream> {
    struct Remove<'a>(&'a Path);
    impl Drop for Remove<'_> {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(self.0);
        }
    }
    let mut txt = String::from("# Netscape HTTP Cookie File\n");
    for kv in cookie.split(';') {
        if let Some((k, v)) = kv.trim().split_once('=') {
            txt.push_str(&format!(".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{k}\t{v}\n"));
        }
    }
    use std::io::Write;
    // Unique name per call (clock, process and a counter, retried on a clash); removed on
    // every exit path by the guard below.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (jar, mut file) = loop {
        let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let jar = data_dir.join(format!("cookies-{nonce}-{}-{}.txt", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        match create_cookie_file(&jar) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            result => break (jar, result?),
        }
    };
    // Only remove a file this call created, never a colliding file or symlink.
    let _guard = Remove(&jar);
    let written = file.write_all(txt.as_bytes());
    drop(file);
    written?;

    let mut cmd = Command::new(bin);
    let selector = selector(format);
    cmd.args(["--extractor-args", &extractor_args(format, version)]);
    // No colours, even if its own config asks for them: `warnings` reads its stderr.
    cmd.args(["--js-runtimes", "node", "--no-playlist", "--no-cache-dir", "--color", "never", "-f", &selector, "-j", "--cookies"])
        .arg(&jar)
        .args(runtime.into_iter().flat_map(|r| ["--js-runtimes", r]))
        .args(crate::proxy::ytdlp_args())
        .arg(format!("https://music.youtube.com/watch?v={video_id}"));
    crate::proxy::ytdlp_env(&mut cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    // Its own process group, so the whole tree (the onefile binary unpacks into a child,
    // plus Node) can be ended together.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    // A stuck run (yt-dlp or its Node child hung on the network) would leave the song
    // buffering for good: give it a minute and a half, then end its process tree.
    let child = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn()?;
    let (pid, done) = (child.id(), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
    let watch = done.clone();
    std::thread::spawn(move || {
        for _ in 0..90 {
            std::thread::sleep(Duration::from_secs(1));
            if watch.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
        }
        log::warn!("yt-dlp took too long; stopping it");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let mut kill = Command::new("taskkill");
            kill.args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            kill.creation_flags(0x0800_0000);
            let _ = kill.status();
        }
        // The process group it leads (see `process_group` above).
        #[cfg(unix)]
        unsafe {
            libc::killpg(pid as libc::pid_t, libc::SIGKILL);
        }
    });
    let out = child.wait_with_output();
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let out = out?;
    let err = String::from_utf8_lossy(&out.stderr);
    // What yt-dlp warns about goes in the log: a sign-in it doesn't accept is only a
    // warning, and then it carries on signed out, so a song of the account's own then
    // reads as unavailable (#455).
    for w in warnings(&err) {
        log::info!("yt-dlp: {w}");
    }
    for e in solver_errors(&err) {
        log::info!("yt-dlp: {e}");
    }
    if !out.status.success() {
        let line = error(&err);
        // No runtime to solve the challenges with: only the video's preview images were left.
        if line.contains("Requested format is not available") && runtime.is_none() && !has_runtime() {
            anyhow::bail!("this song needs Node.js (nodejs.org) installed to play");
        }
        anyhow::bail!("{}", line.trim());
    }
    let v: Value = serde_json::from_slice(&out.stdout)?;
    // yt-dlp writes the cookies back, with any Google replaced while it ran.
    let replaced = std::fs::read_to_string(&jar)
        .unwrap_or_default()
        .lines()
        // HttpOnly cookies (the session ones) may be written as `#HttpOnly_.youtube.com…`.
        .map(|l| l.strip_prefix("#HttpOnly_").unwrap_or(l))
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 7 && f[0].trim_start_matches('.').eq_ignore_ascii_case("youtube.com")).then(|| format!("{}={}; Domain=.youtube.com", f[5], f[6]))
        })
        .collect();
    Ok(Stream {
        replaced,
        url: v["url"].as_str().ok_or_else(|| anyhow::anyhow!("yt-dlp returned no URL"))?.to_owned(),
        size: v["filesize"].as_u64().unwrap_or(0),
        duration_ms: v["duration"].as_f64().map_or(0, |d| (d * 1000.0) as u64),
        user_agent: v["http_headers"]["User-Agent"].as_str().unwrap_or_default().to_owned(),
        available_at: v["available_at"].as_f64(),
        opus: is_opus(&v),
        itag: v["format_id"].as_str().and_then(|f| f.split('-').next()?.parse().ok()),
        bitrate: v["abr"].as_f64().or(v["tbr"].as_f64()).filter(|&k| k > 0.0).map(|k| (k * 1000.0) as u64),
    })
}

/// yt-dlp's `-f` for `format`.
fn selector(format: Format) -> String {
    // A video with dubbed audio has no plain "140" or "251" (it's 140-0, 140-1, …), and
    // `bestaudio` puts its original track first.
    const AAC: &str = "140/bestaudio[ext=m4a]";
    match format {
        Format::File => AAC.to_owned(),
        Format::Opus => format!("251/bestaudio[acodec=opus]/{AAC}"),
        Format::SafariHls => {
            // The smallest video rendition with AAC-LC. Lower ones use HE-AAC. `worst` would
            // also take the least wanted language, a dub: the original track (10) or the
            // default one (5) first.
            let hls = "worst[protocol^=m3u8][acodec=mp4a.40.2]";
            format!("{hls}[language_preference>=10]/{hls}[language_preference>0]/{hls}")
        }
    }
}

/// Whether the format yt-dlp picked (its `-j` output) is Opus: `Format::Opus` falls back
/// to AAC for a song without it.
fn is_opus(v: &Value) -> bool {
    v["acodec"].as_str() == Some("opus")
}

/// yt-dlp's last error line in its stderr, without its "ERROR: " prefix. Only its own:
/// a warning can quote a secret, "ERROR" and all.
fn error(stderr: &str) -> &str {
    stderr.lines().rev().find_map(|l| l.strip_prefix("ERROR: ")).unwrap_or("yt-dlp failed")
}

/// What yt-dlp warns about a song not playing, in its words. A warning is logged as the
/// one of these it has, never as itself: any of them can quote a secret from its config
/// or the cookie file (a skipped cookie line, a po_token, a .netrc password).
const TOLD: [&str; 13] = [
    "The provided YouTube account cookies are no longer valid",
    "Login with password is not supported",
    "No supported JavaScript runtime could be found",
    "n challenge solving failed",
    "Signature solving failed",
    "Invalid player JS variant",
    "Unknown STS suffix",
    "require a GVS PO Token which was not provided",
    "Unable to fetch GVS PO Token",
    "but missing Data Sync ID for account",
    "formats have been skipped as they are DRM protected",
    "formats have been skipped as they are missing a URL",
    "formats are possibly damaged",
];

/// For each warning in what yt-dlp wrote to stderr, the `TOLD` it has, then how many
/// others there were.
fn warnings(stderr: &str) -> Vec<String> {
    let all = stderr.lines().filter_map(|l| l.strip_prefix("WARNING: "));
    let (mut out, mut others) = (Vec::new(), 0);
    for w in all {
        match TOLD.iter().find(|t| w.contains(*t)) {
            Some(t) => out.push(format!("…{t}…")),
            None => others += 1,
        }
    }
    if others > 0 {
        out.push(format!("{others} other warning(s), not shown: they can quote a secret"));
    }
    out
}

/// The first line of each `[jsc]` error the challenge solver printed (never its stack
/// trace), cut short. A line that mentions a URL or a cookie is left out: they carry
/// the session.
fn solver_errors(stderr: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in stderr.lines() {
        let l = l.strip_prefix("WARNING: ").or_else(|| l.strip_prefix("ERROR: ")).unwrap_or(l);
        let l = l.strip_prefix("[youtube] ").unwrap_or(l);
        let lower = l.to_ascii_lowercase();
        if !l.starts_with("[jsc") || !lower.contains("error") || lower.contains("://") || lower.contains("cookie") {
            continue;
        }
        let line: String = l.trim().chars().take(200).collect();
        if !out.contains(&line) && out.len() < 3 {
            out.push(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_build_is_asked_for_a_player_script_in_its_own_words() {
        for old in [Some("2026.11.22"), Some("2025.10.22.234019")] {
            assert_eq!(extractor_args(Format::File, old), "youtube:player_js_variant=tv");
            assert_eq!(extractor_args(Format::SafariHls, old), "youtube:player_client=web_safari;player_js_variant=tv");
        }
        for empty in [Some("2026.11.23"), Some("2026.12.06"), Some("2026.12.06.233000"), Some("2026.12.11.233000")] {
            assert_eq!(extractor_args(Format::File, empty), "youtube:player_js_variant=");
            assert_eq!(extractor_args(Format::SafariHls, empty), "youtube:player_client=web_safari;player_js_variant=");
        }
        for new in [Some("2026.12.12"), Some("2026.12.12.090000"), Some("2026.12.20"), None] {
            assert_eq!(extractor_args(Format::File, new), "youtube:player_js_variant=default");
            assert_eq!(extractor_args(Format::SafariHls, new), "youtube:player_client=web_safari;player_js_variant=default");
        }
    }

    #[test]
    fn opus_is_asked_for_first_only_for_an_opus_download() {
        assert_eq!(selector(Format::File), "140/bestaudio[ext=m4a]");
        // Dubbed songs' 251-0, 251-1… are only `bestaudio`, which puts the original first.
        assert_eq!(selector(Format::Opus), "251/bestaudio[acodec=opus]/140/bestaudio[ext=m4a]");
        assert!(selector(Format::SafariHls).starts_with("worst[protocol^=m3u8][acodec=mp4a.40.2][language_preference>=10]/"));
    }

    #[test]
    fn the_format_it_picked_says_if_its_opus() {
        let opus = serde_json::json!({ "format_id": "251-1", "acodec": "opus", "ext": "webm", "url": "https://example.invalid/a" });
        let aac = serde_json::json!({ "format_id": "140", "acodec": "mp4a.40.2", "ext": "m4a", "url": "https://example.invalid/a" });
        assert!(is_opus(&opus));
        assert!(!is_opus(&aac));
        assert!(!is_opus(&serde_json::json!({ "url": "https://example.invalid/a" })));
    }

    #[test]
    fn a_solver_error_is_logged_by_its_first_line_only() {
        let stderr = "WARNING: [youtube] [jsc:node] Error solving challenge: TypeError: a.addOnDisposeCallback is not a function
    at foo (player.js:1:2)
WARNING: [youtube] n challenge solving failed
[jsc] Error from https://x/y?sig=secret
";
        assert_eq!(solver_errors(stderr), ["[jsc:node] Error solving challenge: TypeError: a.addOnDisposeCallback is not a function"]);
        assert!(solver_errors("").is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn the_file_stream_keeps_when_it_may_be_fetched() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ytm-ytdlp-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("fake-ytdlp");
        std::fs::write(&bin, "#!/bin/sh\nprintf '%s\\n' '{\"url\":\"https://example.invalid/audio\",\"filesize\":123,\"duration\":1,\"available_at\":1796321737.5}'\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o700)).unwrap();
        let stream = run(&bin, None, None, &dir, "video", "test_cookie=value", Format::File).unwrap();
        assert_eq!(stream.size, 123);
        assert_eq!(stream.available_at, Some(1796321737.5));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_stream_waits_until_it_is_available_and_no_longer_than_max_wait() {
        let now = 1_796_321_720.25;
        // No ad, or its time is past (yt-dlp gives whole seconds then).
        assert_eq!(wait_for(None, now).unwrap(), Duration::ZERO);
        assert_eq!(wait_for(Some(1_796_321_720.0), now).unwrap(), Duration::ZERO);
        // A 5.5 s skippable ad: fractions count.
        assert_eq!(wait_for(Some(now + 5.5), now).unwrap(), Duration::from_millis(5500));
        // A 30 s ad.
        assert_eq!(wait_for(Some(now + 30.0), now).unwrap(), Duration::from_secs(30));
        assert_eq!(wait_for(Some(now + MAX_WAIT.as_secs_f64()), now).unwrap(), MAX_WAIT);
        // Longer: this stream is passed over, not waited for.
        assert!(wait_for(Some(now + MAX_WAIT.as_secs_f64() + 1.0), now).is_err());
        assert_eq!(wait_for(Some(f64::NAN), now).unwrap(), Duration::ZERO);
    }

    #[test]
    fn a_held_back_stream_is_asked_again_until_it_opens() {
        let left = Duration::from_millis(4600);
        // Open: no more waiting, whatever yt-dlp said.
        assert_eq!(after_probe(Some(206), left), None);
        assert_eq!(after_probe(Some(200), left), None);
        // Still held back: asked again soon, but not past `available_at`.
        assert_eq!(after_probe(Some(403), left), Some(PROBE_EVERY));
        assert_eq!(after_probe(Some(403), Duration::from_millis(100)), Some(Duration::from_millis(100)));
        // Some other answer, or none: the rest of the wait, as before probing.
        assert_eq!(after_probe(Some(500), left), Some(left));
        assert_eq!(after_probe(None, left), Some(left));
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_probe_does_not_make_the_wait_longer() {
        let start = tokio::time::Instant::now();
        let until = start + Duration::from_secs(5);
        let probes = std::sync::atomic::AtomicUsize::new(0);
        // A probe that times out (all it's given: what's left), with no answer.
        let probe = |left| {
            probes.fetch_add(1, Ordering::Relaxed);
            async move {
                tokio::time::sleep(left).await;
                None
            }
        };
        wait_until_open(until, &|| false, probe).await.unwrap();
        // Done at `available_at`, not after another 5 s.
        assert_eq!(tokio::time::Instant::now(), until);
        assert_eq!(probes.load(Ordering::Relaxed), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_skipped_song_stops_the_wait_without_another_probe() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize};
        let start = tokio::time::Instant::now();
        let skipped = Arc::new(AtomicBool::new(false));
        let probes = AtomicUsize::new(0);
        // Held back (403), and skipped as the first answer comes.
        let probe = |_| {
            probes.fetch_add(1, Ordering::Relaxed);
            skipped.store(true, Ordering::Relaxed);
            async { Some(403) }
        };
        let cancel = || skipped.load(Ordering::Relaxed);
        assert!(wait_until_open(start + Duration::from_secs(30), &cancel, probe).await.is_err());
        assert_eq!(probes.load(Ordering::Relaxed), 1);
        assert_eq!(tokio::time::Instant::now(), start);

        // Skipped during the rest of a wait (a probe that failed): it ends within a step.
        let start = tokio::time::Instant::now();
        let skipped = Arc::new(AtomicBool::new(false));
        let later = skipped.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            later.store(true, Ordering::Relaxed);
        });
        let probes = AtomicUsize::new(0);
        let probe = |_| {
            probes.fetch_add(1, Ordering::Relaxed);
            async { None }
        };
        let cancel = || skipped.load(Ordering::Relaxed);
        assert!(wait_until_open(start + Duration::from_secs(30), &cancel, probe).await.is_err());
        assert_eq!(probes.load(Ordering::Relaxed), 1);
        assert!(tokio::time::Instant::now() - start <= Duration::from_secs(1) + PROBE_EVERY);
        // The Safari HLS wait, which doesn't probe, ends too.
        let start = tokio::time::Instant::now();
        assert!(pause(Duration::from_secs(30), &|| true).await.is_err());
        assert_eq!(tokio::time::Instant::now(), start);
    }

    #[test]
    fn its_warnings_are_picked_out_of_stderr() {
        let stderr = "[youtube] Extracting URL\nWARNING: [youtube] The provided YouTube account cookies are no longer valid.\nERROR: [youtube] x: Video unavailable\n";
        assert_eq!(warnings(stderr), ["…The provided YouTube account cookies are no longer valid…"]);
        assert!(warnings("").is_empty());
        let challenge = "WARNING: [youtube] abc: n challenge solving failed: Some formats may be missing. Ensure you have a supported JavaScript runtime\n";
        assert_eq!(warnings(challenge), ["…n challenge solving failed…"]);
        // A value that quotes one is logged as that, and no more.
        let netrc = "WARNING: [youtube] parsing .netrc: bad follower token 'n challenge solving failed secret' (/home/u/.netrc, line 3)\n";
        assert_eq!(warnings(netrc), ["…n challenge solving failed…"]);
        // What can quote a secret is only counted: a skipped cookie line, a po_token,
        // a .netrc password, a storyboard's signature, and a value's second line.
        let secrets = concat!(
            "WARNING: skipping cookie file entry due to invalid length 8: '.youtube.com\\tTRUE\\t/\\tTRUE\\t0\\tSAPISID\\tsecret\\n'\n",
            "WARNING: [youtube] Invalid po_token configuration format. Expected \"CLIENT.CONTEXT+PO_TOKEN\", got \"x=\"&pot=secret\"\n",
            "secret\"\n",
            "WARNING: [youtube] parsing .netrc: bad follower token 'pa\\'!ss\"secret' (/home/u/.netrc, line 3)\n",
            "WARNING: [youtube] Malformed storyboard 1: 48#27#100#10#10#0#default#rs$secret\n",
        );
        assert_eq!(warnings(secrets), ["4 other warning(s), not shown: they can quote a secret"]);
        // The error is its own line, not a warning that quotes "ERROR".
        assert_eq!(error(stderr), "[youtube] x: Video unavailable");
        assert_eq!(error("WARNING: parsing .netrc: bad follower token 'ERROR secret'\n"), "yt-dlp failed");
    }

    #[test]
    fn a_release_says_where_its_asset_is_and_its_hash() {
        let release = serde_json::json!({ "assets": [
            { "name": "yt-dlp", "browser_download_url": "https://example.com/yt-dlp", "digest": "sha256:11" },
            { "name": "yt-dlp_linux", "browser_download_url": "https://example.com/yt-dlp_linux", "digest": "sha256:AB12" },
            { "name": "yt-dlp_macos", "browser_download_url": "https://example.com/yt-dlp_macos", "digest": null },
        ] });
        assert_eq!(download_of(&release, "yt-dlp_linux"), Some(("https://example.com/yt-dlp_linux".to_owned(), "ab12".to_owned())));
        // Without a hash to check it against, it isn't downloaded.
        assert_eq!(download_of(&release, "yt-dlp_macos"), None);
        assert_eq!(download_of(&release, "yt-dlp.exe"), None);
    }

    /// The real downloads, into an empty folder: both land there, checked, and run.
    /// `cargo test -- --ignored ytdlp_and_quickjs_fetch --nocapture`
    #[test]
    #[ignore]
    fn ytdlp_and_quickjs_fetch() {
        let dir = std::env::temp_dir().join("ytm-rs-ytdlp-fetch-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let http = reqwest::Client::builder().user_agent("ytm-rs").build().unwrap();
            for (name, repo, asset, flag) in [(BIN, REPO, ASSET, "--version"), (QJS, QJS_REPO, QJS_ASSET, "--help")] {
                let bin = ensure(&http, &dir, name, repo, asset, MAX_AGE).await.unwrap();
                let out = std::process::Command::new(&bin).arg(flag).output().unwrap();
                println!("{name}: {}", String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or_default());
                assert!(!out.stdout.is_empty(), "{name} didn't run");
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod cookie_file_tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("ytm-cookie-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn an_existing_cookie_file_is_left_untouched() {
        let dir = scratch("collision");
        let path = dir.join("cookies.txt");
        std::fs::write(&path, b"original").unwrap();
        assert_eq!(create_cookie_file(&path).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_cookie_file_is_private_from_creation() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("permissions");
        let path = dir.join("cookies.txt");
        let file = create_cookie_file(&path).unwrap();
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        drop(file);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_existing_cookie_symlink_is_not_followed() {
        let dir = scratch("symlink");
        let target = dir.join("target");
        let path = dir.join("cookies.txt");
        std::fs::write(&target, b"original").unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        assert_eq!(create_cookie_file(&path).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert!(path.is_symlink());
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn cookie_files_are_removed_after_success_and_failure() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("cleanup");
        let bin = dir.join("fake-yt-dlp");
        for success in [true, false] {
            let script = if success {
                "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do\nif [ \"$1\" = --cookies ]; then test -r \"$2\" || exit 2; fi\nshift\ndone\nprintf '%s' '{\"url\":\"https://example.com/audio\",\"filesize\":1,\"duration\":1}'\n"
            } else {
                "#!/bin/sh\nexit 1\n"
            };
            std::fs::write(&bin, script).unwrap();
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o700)).unwrap();
            let result = run(&bin, None, None, &dir, "dQw4w9WgXcQ", "SID=synthetic-only", Format::File);
            assert_eq!(result.is_ok(), success);
            assert!(!std::fs::read_dir(&dir).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().starts_with("cookies-")));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
