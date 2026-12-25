//! Last-resort stream resolution through yt-dlp: age-restricted songs on accounts
//! without Premium (whose signed-in web streams need a PO token), or when the native
//! signed-in path in `webmusic` breaks. yt-dlp solves the URL challenges with Node or
//! Deno, which it can't get the audio without; where neither is installed, with the
//! Node fetched for it (`node`), and with QuickJS while that's on its way.
//!
//! yt-dlp is downloaded into the app's data folder on first use and refreshed
//! weekly; QuickJS likewise, only where there's no Node or Deno, and monthly. Both come
//! from their latest GitHub release and must match the SHA-256 its API gives. A refresh
//! goes on in the background, while songs play with the copy that's here. The signed-in
//! session is passed as a Netscape cookies file that exists only for the duration of the
//! call.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard, TryLockError, mpsc};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tokio::time::Instant;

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
const ASSET: &str = match (cfg!(target_env = "musl"), cfg!(target_arch = "aarch64")) {
    (false, false) => "yt-dlp_linux",
    (false, true) => "yt-dlp_linux_aarch64",
    (true, false) => "yt-dlp_musllinux",
    (true, true) => "yt-dlp_musllinux_aarch64",
};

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

/// A program kept in the data folder as `name`: `asset` of the latest release of GitHub's
/// `repo`, with a newer one looked for once it's older than `max_age`.
#[derive(Clone, Copy)]
struct Tool {
    name: &'static str,
    repo: &'static str,
    asset: &'static str,
    max_age: Duration,
}

const YTDLP: Tool = Tool { name: BIN, repo: REPO, asset: ASSET, max_age: MAX_AGE };
const QUICKJS: Tool = Tool { name: QJS, repo: QJS_REPO, asset: QJS_ASSET, max_age: QJS_MAX_AGE };

/// The longest a song waits, in all, for programs that are being downloaded. The downloads
/// go on without it, for the next one.
const FETCH_WAIT: Duration = Duration::from_secs(180);

/// The longest a download may take: slow connections included, as a song's own wait for
/// it ends at `FETCH_WAIT`.
const FETCH_LIMIT: Duration = Duration::from_secs(900);

/// A stuck run (yt-dlp or its Node child hung on the network) would leave the song
/// buffering for good: it gets a minute and a half, then its process tree is ended.
const RUN_LIMIT: Duration = Duration::from_secs(90);

/// The longest yt-dlp may take to say its version: songs go on without it.
const VERSION_LIMIT: Duration = Duration::from_secs(15);

/// How often a wait for a download or for yt-dlp looks at `cancel`.
const LOOK_EVERY: Duration = Duration::from_millis(100);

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
    /// The song's videos among the formats this run listed. Only those of a `File` or `Opus`
    /// run are kept for later: `SafariHls` asks another client.
    pub videos: Vec<Video>,
}

/// A video without sound that yt-dlp lists: H.264 in a direct MP4 file, which is what the
/// player here takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub url: String,
    pub itag: u32,
    /// Bytes in the whole file, when they're known exactly.
    pub size: Option<u64>,
    pub width: u32,
    pub height: u32,
    fps: Option<u64>,
    pub user_agent: String,
    pub available_at: Option<f64>,
}

impl Video {
    /// When the URL stops working (Unix time, s).
    pub fn expires(&self) -> Option<u64> {
        expires(&self.url)
    }
}

/// When a googlevideo `url` stops working (Unix time, s): its `expire`.
pub fn expires(url: &str) -> Option<u64> {
    let url = url::Url::parse(url).ok()?;
    url.query_pairs().find(|(k, _)| k == "expire")?.1.parse().ok()
}

/// The videos in yt-dlp's `-j` output.
fn videos(v: &Value) -> Vec<Video> {
    let h264 = |f: &Value| {
        let is = |key: &str, what: &str| f[key].as_str() == Some(what);
        // "https" is a plain file: HLS and DASH fragments are other protocols.
        is("protocol", "https") && is("ext", "mp4") && is("acodec", "none") && f["vcodec"].as_str().is_some_and(|c| c.starts_with("avc1")) && f["has_drm"].as_bool() != Some(true)
    };
    let video = |f: &Value| {
        Some(Video {
            // Ranges are asked for in the query.
            url: f["url"].as_str().filter(|u| u.starts_with("https://") && u.contains('?'))?.to_owned(),
            itag: f["format_id"].as_str()?.split('-').next()?.parse().ok()?,
            // Not `filesize_approx`, an estimate.
            size: f["filesize"].as_u64(),
            width: f["width"].as_u64()?.try_into().ok()?,
            height: f["height"].as_u64()?.try_into().ok()?,
            fps: f["fps"].as_f64().map(|n| n as u64),
            user_agent: f["http_headers"]["User-Agent"].as_str().unwrap_or_default().to_owned(),
            available_at: f["available_at"].as_f64(),
        })
    };
    v["formats"].as_array().map(Vec::as_slice).unwrap_or_default().iter().filter(|f| h264(f)).filter_map(video).collect()
}

/// The best of `videos` at most `max_height` tall, chosen as `innertube` does: of two as
/// tall, the lower frame rate.
pub fn pick_video(videos: &[Video], max_height: u32) -> Option<&Video> {
    videos.iter().filter(|v| v.height <= max_height).max_by_key(|v| (v.height, std::cmp::Reverse(v.fps)))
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
        // Held back, or the request got no answer (a dropped connection): asked again.
        Some(403) | None => Some(left.min(PROBE_EVERY)),
        // Not the hold: the rest of the wait, as before.
        Some(_) => Some(left),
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

/// How long is left of a stream's `available_at`.
fn held_back(available_at: Option<f64>) -> anyhow::Result<Duration> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let wait = wait_for(available_at, now)?;
    if !wait.is_zero() {
        log::info!("waiting up to {:.1} s for the stream, as YouTube asks", wait.as_secs_f64());
    }
    Ok(wait)
}

/// Waits until the file at `url` may be fetched.
pub async fn wait_for_file(http: &reqwest::Client, url: &str, user_agent: &str, available_at: Option<f64>, cancel: Cancel<'_>) -> anyhow::Result<()> {
    let wait = held_back(available_at)?;
    if !wait.is_zero() {
        let probe = |left| {
            let get = http.get(url).header("User-Agent", user_agent).header(reqwest::header::RANGE, "bytes=0-0").timeout(left);
            async move { get.send().await.ok().map(|r| r.status().as_u16()) }
        };
        wait_until_open(Instant::now() + wait, cancel, probe).await?;
    }
    Ok(())
}

/// When `bin` was put there.
fn modified(bin: &Path) -> Option<SystemTime> {
    std::fs::metadata(bin).and_then(|m| m.modified()).ok()
}

/// Why a download failed, for each song that waited for it.
#[derive(Clone, Debug)]
struct FetchFailed(&'static str, Arc<anyhow::Error>);

impl std::fmt::Display for FetchFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", crate::tr!("backend-tool-failed", name = self.0))
    }
}

impl std::error::Error for FetchFailed {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&**self.1)
    }
}

/// A download under way, shared by the songs that want it. It says, once it's done,
/// whether it brought another file than was there. It runs on a task of its own: a song
/// that stops waiting leaves it be.
#[derive(Clone)]
struct Fetch(&'static str, watch::Receiver<Option<Result<bool, FetchFailed>>>);

impl Fetch {
    /// Not once it has ended, a panic included (which drops the sender).
    fn going(&self) -> bool {
        self.1.borrow().is_none() && self.1.has_changed().is_ok()
    }

    /// Its result, waited for until `until` or `cancel`.
    async fn wait(mut self, until: Instant, cancel: Cancel<'_>) -> anyhow::Result<bool> {
        loop {
            if cancel() {
                return Err(Cancelled.into());
            }
            let ended = self.1.borrow_and_update().clone();
            if let Some(r) = ended {
                return Ok(r?);
            }
            let left = until.saturating_duration_since(Instant::now());
            anyhow::ensure!(!left.is_zero(), "{}", crate::tr!("backend-tool-downloading", name = self.0));
            tokio::select! {
                changed = self.1.changed() => anyhow::ensure!(changed.is_ok() || self.1.borrow().is_some(), "{}", crate::tr!("backend-tool-failed", name = self.0)),
                () = tokio::time::sleep(left.min(LOOK_EVERY)) => {}
            }
        }
    }
}

/// Whether `bin` (called `name`) is there, and the download of a newer one when it's
/// missing or older than `max_age`: the one under way, or else `fetch`, started now. One
/// at a time for each file, whatever asks. A failed one is gone from here, so the next
/// song starts another.
fn look<F: Future<Output = anyhow::Result<bool>> + Send + 'static>(name: &'static str, bin: &Path, max_age: Duration, fetch: impl FnOnce() -> F) -> (bool, Option<Fetch>) {
    static FETCHES: Mutex<Vec<(PathBuf, Fetch)>> = Mutex::new(Vec::new());
    let mut fetches = FETCHES.lock().unwrap_or_else(|e| e.into_inner());
    // Looked at with the list held, so a download that has just ended isn't followed by
    // another.
    let at = modified(bin);
    if at.is_some_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < max_age) {
        return (true, None);
    }
    fetches.retain(|(_, f)| f.going());
    if let Some((_, f)) = fetches.iter().find(|(b, _)| b == bin) {
        return (at.is_some(), Some(f.clone()));
    }
    let (tx, rx) = watch::channel(None);
    let going = Fetch(name, rx);
    fetches.push((bin.to_owned(), going.clone()));
    let fetch = fetch();
    tokio::spawn(async move {
        let r = fetch.await.map_err(|e| FetchFailed(name, Arc::new(e)));
        tx.send_replace(Some(r));
    });
    (at.is_some(), Some(going))
}

/// Path to `tool` in the data folder. One that's missing is downloaded first, waited for
/// until `until` or `cancel`. One past its age is used as it is, with the download of a
/// newer one that's under way; when that fails, the next song tries again.
async fn ensure(http: &reqwest::Client, data_dir: &Path, tool: Tool, until: Instant, cancel: Cancel<'_>) -> anyhow::Result<(PathBuf, Option<Fetch>)> {
    let bin = data_dir.join(tool.name);
    #[cfg(windows)]
    tidy(&bin);
    let (here, newer) = look(tool.name, &bin, tool.max_age, || {
        let (http, bin) = (http.clone(), bin.clone());
        async move {
            let r = fetch(&http, &bin, tool.repo, tool.asset).await;
            if let Err(e) = &r {
                not_fetched(tool.name, bin, e).await;
            }
            r
        }
    });
    match newer {
        Some(fetch) if !here => {
            fetch.wait(until, cancel).await?;
            Ok((bin, None))
        }
        newer => Ok((bin, newer)),
    }
}

/// Logs that `name` couldn't be downloaded, and what's used instead.
async fn not_fetched(name: &str, bin: PathBuf, e: &anyhow::Error) {
    let Some(at) = modified(&bin) else { return log::warn!("couldn't fetch {name}: {e:#}") };
    let age = SystemTime::now().duration_since(at).map_or_else(|_| String::new(), |d| format!(", {} days old", d.as_secs() / 86400));
    let version = if name == BIN {
        let asked = tokio::task::spawn_blocking(move || {
            let stop = AtomicBool::new(false);
            let _in_place = in_place(&stop).ok()?;
            version_of(&bin, &stop)
        });
        asked.await.ok().flatten().map(|v| format!(" {v}"))
    } else {
        None
    };
    log::warn!("couldn't fetch a newer {name}, using the one here ({name}{}{age}): {e:#}", version.unwrap_or_default());
}

/// Held for reading from when yt-dlp's version is asked until it has started, and for
/// writing while a newer file takes an older one's place: the version a run goes by is
/// the version it runs.
static SWAP: RwLock<()> = RwLock::new(());

/// How many newer files are waiting for `SWAP`.
static SWAPPING: AtomicUsize = AtomicUsize::new(0);

/// How many newer files have taken an older one's place this session.
static SWAPPED: AtomicU64 = AtomicU64::new(0);

/// Goes up each time a newer yt-dlp (or another program fetched as it is) takes an
/// older one's place: what the older one answered is not reused after that.
pub fn swapped() -> u64 {
    SWAPPED.load(Ordering::Relaxed)
}

/// `SWAP` for reading, waited for until `stop` is set.
fn in_place(stop: &AtomicBool) -> Result<RwLockReadGuard<'static, ()>, Cancelled> {
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        if let Some(held) = try_in_place() {
            return Ok(held);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// `SWAP` for reading, if it's free. Not while a newer file waits for it: songs that keep
/// asking would hold it off for good.
fn try_in_place() -> Option<RwLockReadGuard<'static, ()>> {
    if SWAPPING.load(Ordering::SeqCst) > 0 {
        return None;
    }
    match SWAP.try_read() {
        Ok(held) => Some(held),
        Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// yt-dlp's version, asked of the binary once and remembered until the file changes
/// (a refresh), so a song doesn't start another process for it. `None` too when `stop`
/// is set before it answers.
fn version_of(bin: &Path, stop: &AtomicBool) -> Option<String> {
    static CACHE: Mutex<Option<(PathBuf, SystemTime, String)>> = Mutex::new(None);
    let modified = modified(bin)?;
    if let Some((of, at, v)) = CACHE.lock().ok()?.as_ref()
        && of == bin
        && *at == modified
    {
        return Some(v.clone());
    }
    let mut cmd = Command::new(bin);
    // As in `run`: `bin` is in the data folder.
    cmd.arg("--version").current_dir(bin.parent()?);
    let out = Running::start(&mut cmd).ok()?.finish(VERSION_LIMIT, stop).ok()?.filter(|o| o.status.success())?;
    let v = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if v.is_empty() || v.len() > 40 {
        return None;
    }
    *CACHE.lock().ok()? = Some((bin.to_owned(), modified, v.clone()));
    Some(v)
}

/// Downloads `asset` from `repo`'s latest release to `bin`, checked against the SHA-256
/// GitHub's API gives for it: it's a program this app runs, with the session's cookies.
/// Returns whether it's another file than was there.
async fn fetch(http: &reqwest::Client, bin: &Path, repo: &str, asset: &str) -> anyhow::Result<bool> {
    // Errors leave the URL out: the one a download redirects to is signed.
    let api = crate::update::github_api(http, &format!("https://api.github.com/repos/{repo}/releases/latest")).await;
    let api = api.map_err(|e| e.downcast::<reqwest::Error>().map_or_else(|e| e, |e| e.without_url().into()))?;
    let release: Value = api.json().await.map_err(reqwest::Error::without_url)?;
    let (url, want) = download_of(&release, asset).ok_or_else(|| anyhow::anyhow!("{repo}'s latest release has no {asset} with a SHA-256"))?;
    log::info!("downloading {asset}");
    let get = async { http.get(url).timeout(FETCH_LIMIT).send().await?.error_for_status()?.bytes().await };
    let bytes = get.await.map_err(reqwest::Error::without_url)?;
    let got = format!("{:x}", Sha256::digest(&bytes));
    anyhow::ensure!(got == want, "{asset}'s SHA-256 is {got}, not {want}");
    let bin = bin.to_owned();
    let changed = tokio::task::spawn_blocking(move || install(&bin, &bytes)).await??;
    log::info!("{asset} ready");
    Ok(changed)
}

/// Writes `bytes` as the program `bin`, in the place of the one there. Returns whether
/// that was another file.
fn install(bin: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    let same = std::fs::read(bin).is_ok_and(|old| old == bytes);
    let tmp = bin.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    swap(&tmp, bin)?;
    Ok(!same)
}

/// Moves `tmp` to `bin`. Should that fail, the `bin` there was stays.
fn swap(tmp: &Path, bin: &Path) -> std::io::Result<()> {
    SWAPPING.fetch_add(1, Ordering::SeqCst);
    let _alone = SWAP.write().unwrap_or_else(|e| e.into_inner());
    SWAPPING.fetch_sub(1, Ordering::SeqCst);
    #[cfg(windows)]
    if bin.exists() {
        let old = replaced(bin);
        let _ = std::fs::remove_file(&old);
        std::fs::rename(bin, &old)?;
        std::fs::rename(tmp, bin).inspect_err(|_| {
            let _ = std::fs::rename(&old, bin);
        })?;
        // Still there if a song is running it: `tidy` has it later.
        let _ = std::fs::remove_file(&old);
        SWAPPED.fetch_add(1, Ordering::Relaxed);
        return Ok(());
    }
    std::fs::rename(tmp, bin)?;
    SWAPPED.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// Where Windows has the program a newer one replaced: it can't be overwritten while a
/// song runs it, but it can be moved.
#[cfg(windows)]
fn replaced(bin: &Path) -> PathBuf {
    bin.with_extension("old.exe")
}

/// Removes the program a newer one replaced, once it's let go; or puts it back, if the app
/// was closed before the newer one took its place.
#[cfg(windows)]
fn tidy(bin: &Path) {
    let old = replaced(bin);
    // (While one is being replaced, there's nothing to tidy yet.)
    if old.exists()
        && let Ok(_alone) = SWAP.try_write()
    {
        let _ = if bin.exists() { std::fs::remove_file(&old) } else { std::fs::rename(&old, bin) };
    }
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

/// What each run's own temporary folder (`Unpacked`) is called, before its number.
const UNPACKED: &str = "ytm-ytdlp-";

/// Temporary folders of runs that were cut short with the app, removed in the background.
/// Only those a day old: another copy of the app may be running yt-dlp in a newer one.
pub fn remove_leftover_unpacked() {
    let _ = std::thread::Builder::new().name("ytdlp-leftovers".into()).spawn(|| remove_unpacked(&std::env::temp_dir(), Duration::from_secs(24 * 3600)));
}

fn remove_unpacked(temp: &Path, min_age: Duration) {
    let Ok(files) = std::fs::read_dir(temp) else { return };
    for f in files.flatten() {
        // (Neither looks past a symlink, which isn't a folder then.)
        let (Ok(kind), Ok(meta)) = (f.file_type(), f.metadata()) else { continue };
        let old = meta.modified().is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() >= min_age);
        if kind.is_dir() && old && f.file_name().to_string_lossy().starts_with(UNPACKED) {
            let _ = std::fs::remove_dir_all(f.path());
        }
    }
}

/// Whether yt-dlp will find a JavaScript runtime of its own: Node or Deno on the `PATH`.
fn has_runtime() -> bool {
    let exe = |name: &str| if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() };
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|dir| ["node", "deno"].iter().any(|n| dir.join(exe(n)).is_file()))
}

/// `work`, on a thread where it may block, with a flag that's set once `cancel` says what
/// it's for is moot, or once this is dropped: it's to end soon after.
async fn while_wanted<T: Send + 'static>(cancel: Cancel<'_>, work: impl FnOnce(&AtomicBool) -> T + Send + 'static) -> Result<T, tokio::task::JoinError> {
    struct StopOnDrop(Arc<AtomicBool>);
    impl Drop for StopOnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let stop = StopOnDrop(Arc::default());
    let flag = stop.0.clone();
    let task = tokio::task::spawn_blocking(move || work(&flag));
    tokio::pin!(task);
    loop {
        if cancel() {
            stop.0.store(true, Ordering::Relaxed);
        }
        tokio::select! {
            r = &mut task => return r,
            () = tokio::time::sleep(LOOK_EVERY) => {}
        }
    }
}

/// `attempt`'s answer. Should it fail with a copy of yt-dlp past its age, being outdated
/// may be why: the `newer` one on its way is waited for, until `until` or `cancel`, and
/// it's tried once more if that's another file. `attempt` also says when the `bin` it ran
/// was put there: one that ran the newer one already isn't repeated.
async fn with_newer<T, F: Future<Output = (Option<SystemTime>, anyhow::Result<T>)>>(bin: &Path, newer: Option<Fetch>, until: Instant, cancel: Cancel<'_>, mut attempt: impl FnMut() -> F) -> anyhow::Result<T> {
    let (ran, result) = attempt().await;
    let Some(newer) = newer.filter(|_| result.as_ref().is_err_and(|e| !e.is::<Cancelled>())) else { return result };
    if newer.going() {
        log::info!("an outdated yt-dlp failed; waiting for the newer one");
    }
    match newer.wait(until, cancel).await {
        Ok(true) if modified(bin) != ran => {
            log::info!("trying once more with the newer yt-dlp");
            attempt().await.1
        }
        Err(e) if e.is::<Cancelled>() => Err(e),
        _ => result,
    }
}

/// `cancel`: the stream isn't wanted any more, so a wait for it, or for yt-dlp, ends
/// (`Cancelled`).
pub async fn resolve(http: &reqwest::Client, data_dir: &Path, cookie: &str, video_id: &str, format: Format, cancel: Cancel<'_>) -> anyhow::Result<Stream> {
    // `YTM_DATA_DIR` may be relative, and yt-dlp runs in another folder than this app.
    let data_dir = &std::path::absolute(data_dir)?;
    let until = Instant::now() + FETCH_WAIT;
    let (bin, newer) = ensure(http, data_dir, YTDLP, until, cancel).await?;
    // Signed in, yt-dlp can't get at the audio without solving YouTube's challenges: with
    // Node or Deno installed, or the Node fetched for it. Until that's here, QuickJS, at
    // about twice the time a song.
    let runtime = if has_runtime() {
        None
    } else if let Some(node) = crate::node::installed(http, data_dir) {
        Some(format!("node:{}", node.display()))
    } else {
        crate::node::fetch_later(http, data_dir);
        match ensure(http, data_dir, QUICKJS, until, cancel).await {
            Ok((p, _)) => Some(format!("quickjs:{}", p.display())),
            Err(e) if e.is::<Cancelled>() => return Err(e),
            Err(e) => {
                log::warn!("no Node or Deno, and QuickJS couldn't be fetched: {e:#}");
                None
            }
        }
    };
    let ask = Arc::new(Ask { runtime, data_dir: data_dir.to_owned(), video_id: video_id.to_owned(), cookie: cookie.to_owned(), format });
    let attempt = || {
        let (bin, ask) = (bin.clone(), ask.clone());
        let ran = while_wanted(cancel, move |stop| {
            let in_place = match in_place(stop) {
                Ok(held) => held,
                Err(e) => return (None, Err(e.into())),
            };
            let at = modified(&bin);
            let version = version_of(&bin, stop);
            let with = match ask.runtime.as_deref() {
                None if has_runtime() => "node or deno (PATH)",
                None => "no runtime",
                Some(r) if r.starts_with("node:") => "node (app)",
                Some(_) => "quickjs",
            };
            if !stop.load(Ordering::Relaxed) {
                log::info!("yt-dlp: {} with {with}", version.as_deref().unwrap_or("unknown version"));
            }
            (at, run(&bin, version.as_deref(), &ask, in_place, stop))
        });
        async move { ran.await.unwrap_or_else(|e| (None, Err(e.into()))) }
    };
    let mut s = with_newer(&bin, newer, until, cancel, attempt).await?;
    match format {
        Format::SafariHls => {
            let wait = held_back(s.available_at)?;
            if !wait.is_zero() {
                pause(wait, cancel).await?;
            }
        }
        Format::File | Format::Opus => wait_for_file(http, &s.url, &s.user_agent, s.available_at, cancel).await?,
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

/// What a run of yt-dlp is for.
struct Ask {
    /// A JavaScript runtime yt-dlp is told about (`node:<path>`, `quickjs:<path>`) when
    /// there's no Node or Deno on the `PATH` for it to find.
    runtime: Option<String>,
    data_dir: PathBuf,
    video_id: String,
    cookie: String,
    format: Format,
}

/// A folder for one run's temporary files, which go with it: the onefile binary unpacks
/// itself (tens of MB) into one, and leaves that behind when it's ended halfway. None if
/// it can't be made: then they go where the system has them.
struct Unpacked(Option<PathBuf>);

impl Unpacked {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let temp = std::env::temp_dir();
        // Not relative: yt-dlp runs in another folder than this app.
        let temp = std::path::absolute(&temp).unwrap_or(temp);
        let dir = temp.join(format!("{UNPACKED}{nonce}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        #[cfg(unix)]
        let made = {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&dir)
        };
        #[cfg(not(unix))]
        let made = std::fs::create_dir(&dir);
        Self(made.is_ok().then_some(dir))
    }
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        let Some(dir) = self.0.take() else { return };
        let gone = move || std::fs::remove_dir_all(&dir).is_ok() || !dir.exists();
        if !gone() {
            // What was just ended may hold on to its files for a moment.
            std::thread::spawn(move || {
                for _ in 0..20 {
                    std::thread::sleep(Duration::from_millis(250));
                    if gone() {
                        return;
                    }
                }
            });
        }
    }
}

/// A yt-dlp that has started, and what it writes: `true` with its stdout, `false` with its
/// stderr, each when it ends.
struct Running {
    child: Child,
    written: mpsc::Receiver<(bool, Vec<u8>)>,
    _unpacked: Unpacked,
}

impl Running {
    fn start(cmd: &mut Command) -> std::io::Result<Self> {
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
        let unpacked = Unpacked::new();
        if let Some(dir) = &unpacked.0 {
            cmd.envs(["TMPDIR", "TEMP", "TMP"].map(|name| (name, dir)));
        }
        let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let (tx, written) = mpsc::channel();
        let read = |mut from: Box<dyn std::io::Read + Send>, stdout: bool| {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut all = Vec::new();
                let _ = from.read_to_end(&mut all);
                let _ = tx.send((stdout, all));
            });
        };
        if let Some(out) = child.stdout.take() {
            read(Box::new(out), true);
        }
        if let Some(err) = child.stderr.take() {
            read(Box::new(err), false);
        }
        Ok(Self { child, written, _unpacked: unpacked })
    }

    /// What it wrote and how it ended, its process tree ended for it at `limit`. `None` when
    /// `stop` was set before it was done: the tree is ended then too.
    fn finish(&mut self, limit: Duration, stop: &AtomicBool) -> std::io::Result<Option<Output>> {
        const POLL: Duration = Duration::from_millis(50);
        let until = std::time::Instant::now() + limit;
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let mut keep = |(is_stdout, all)| if is_stdout { stdout = all } else { stderr = all };
        let mut open = 2;
        let status = loop {
            // Nothing has waited for the child before this, or found it ended: until then
            // its process ID (and group) can't be another's, and may be ended below.
            if open == 0
                && let Some(status) = self.child.try_wait()?
            {
                break status;
            }
            if stop.load(Ordering::Relaxed) {
                self.end()?;
                return Ok(None);
            }
            if std::time::Instant::now() >= until {
                log::warn!("yt-dlp took too long; stopping it");
                let status = self.end()?;
                // What it wrote until then, for the log.
                while open > 0
                    && let Ok(w) = self.written.recv_timeout(Duration::from_secs(1))
                {
                    keep(w);
                    open -= 1;
                }
                break status;
            }
            if open == 0 {
                std::thread::sleep(Duration::from_millis(10));
            } else if let Ok(w) = self.written.recv_timeout(POLL) {
                keep(w);
                open -= 1;
            }
        };
        Ok(Some(Output { status, stdout, stderr }))
    }

    /// Ends its process tree. Only for a child that hasn't been waited for.
    fn end(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let pid = self.child.id();
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let mut kill = Command::new("taskkill");
            kill.args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null());
            kill.creation_flags(0x0800_0000);
            let _ = kill.status();
        }
        // The process group it leads (see `process_group` above).
        #[cfg(unix)]
        unsafe {
            libc::killpg(pid as libc::pid_t, libc::SIGKILL);
        }
        // Itself at least, should that have failed.
        let _ = self.child.kill();
        self.child.wait()
    }
}

/// `version`: the binary's own (`version_of`). `in_place` keeps it that until it has
/// started. `stop`: set when the stream isn't wanted any more, which ends the run
/// (`Cancelled`).
fn run(bin: &Path, version: Option<&str>, ask: &Ask, in_place: RwLockReadGuard<'_, ()>, stop: &AtomicBool) -> anyhow::Result<Stream> {
    struct Remove<'a>(&'a Path);
    impl Drop for Remove<'_> {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(self.0);
        }
    }
    if stop.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }
    let Ask { runtime, data_dir, video_id, cookie, format } = ask;
    let (runtime, format) = (runtime.as_deref(), *format);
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
    // yt-dlp takes a config file, whose options can run commands, and on Windows Node or
    // Deno too, from the folder it's started in: not the one this app was started from.
    cmd.current_dir(data_dir);
    let selector = selector(format);
    cmd.args(["--extractor-args", &extractor_args(format, version)]);
    // No colours, even if its own config asks for them: `warnings` reads its stderr.
    cmd.args(["--js-runtimes", "node", "--no-playlist", "--no-cache-dir", "--color", "never", "-f", &selector, "-j", "--cookies"])
        .arg(&jar)
        .args(runtime.into_iter().flat_map(|r| ["--js-runtimes", r]))
        .args(crate::proxy::ytdlp_args())
        .arg(format!("https://music.youtube.com/watch?v={video_id}"));
    crate::proxy::ytdlp_env(&mut cmd);
    let mut running = Running::start(&mut cmd)?;
    drop(in_place);
    // Ended halfway, it hasn't written its cookies back: the session keeps the ones it has.
    let Some(out) = running.finish(RUN_LIMIT, stop)? else { return Err(Cancelled.into()) };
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
        videos: videos(&v),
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
pub(crate) mod tests {
    use super::*;

    /// A video at `url`, for what keeps them.
    pub(crate) fn video_at(url: &str) -> Vec<Video> {
        vec![Video { url: url.to_owned(), itag: 136, size: None, width: 1280, height: 720, fps: Some(30), user_agent: String::new(), available_at: None }]
    }

    pub(super) fn ask(dir: &Path, video_id: &str, cookie: &str) -> Ask {
        Ask { runtime: None, data_dir: dir.to_owned(), video_id: video_id.to_owned(), cookie: cookie.to_owned(), format: Format::File }
    }

    /// A new folder of a test's own, gone with it.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos();
            let dir = std::env::temp_dir().join(format!("ytm-ytdlp-{name}-{}-{nonce}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        /// A program's path here, and what's in it: `sh`, or `cmd` on Windows.
        fn program(&self, sh: &str, cmd: &str) -> (PathBuf, Vec<u8>) {
            if cfg!(windows) { (self.0.join("fake.cmd"), format!("@echo off\r\n{cmd}\r\n").into_bytes()) } else { (self.0.join("fake"), format!("#!/bin/sh\n{sh}\n").into_bytes()) }
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn set_age(bin: &Path, age: Duration) {
        std::fs::File::options().write(true).open(bin).unwrap().set_modified(SystemTime::now() - age).unwrap();
    }

    const OLD: Duration = Duration::from_secs(8 * 24 * 3600);

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    #[tokio::test(start_paused = true)]
    async fn songs_share_one_download_and_one_skipped_leaves_it_going() {
        let dir = Dir::new("shared");
        let bin = dir.0.join("tool");
        let started = Arc::new(AtomicUsize::new(0));
        let song = || {
            look("tool", &bin, MAX_AGE, || {
                let (started, bin) = (started.clone(), bin.clone());
                async move {
                    started.fetch_add(1, Ordering::Relaxed);
                    tokio::time::sleep(Duration::from_secs(20)).await;
                    std::fs::write(&bin, "tool")?;
                    Ok(true)
                }
            })
        };
        let ((here, a), (_, b), (_, c), (_, d)) = (song(), song(), song(), song());
        assert!(!here);
        let t = Instant::now();
        // Skipped at once, and one that has waited long enough: both end, the download doesn't.
        assert!(a.unwrap().wait(soon(), &|| true).await.unwrap_err().is::<Cancelled>());
        assert!(!b.unwrap().wait(t + Duration::from_secs(5), &|| false).await.unwrap_err().is::<Cancelled>());
        assert_eq!(t.elapsed(), Duration::from_secs(5));
        // Skipped while it waits: within a look.
        let skip = || t.elapsed() >= Duration::from_secs(6);
        assert!(song().1.unwrap().wait(soon(), &skip).await.unwrap_err().is::<Cancelled>());
        assert!(t.elapsed() <= Duration::from_secs(6) + LOOK_EVERY);
        // The others get its result.
        assert!(c.unwrap().wait(soon(), &|| false).await.unwrap());
        assert!(d.unwrap().wait(soon(), &|| false).await.unwrap());
        assert_eq!(started.load(Ordering::Relaxed), 1);
        // Here and new: nothing more to download.
        let (here, newer) = song();
        assert!(here && newer.is_none());
    }

    /// A first song may need yt-dlp, then QuickJS.
    #[tokio::test(start_paused = true)]
    async fn two_downloads_share_one_wait() {
        let dir = Dir::new("both");
        let t = Instant::now();
        let until = t + FETCH_WAIT;
        let (_, first) = look("first", &dir.0.join("first"), MAX_AGE, || async {
            tokio::time::sleep(Duration::from_secs(100)).await;
            Ok(true)
        });
        assert!(first.clone().unwrap().wait(until, &|| false).await.unwrap());
        let (_, second) = look("second", &dir.0.join("second"), MAX_AGE, std::future::pending);
        // Given up on, not skipped: the song goes on without it.
        assert!(!second.unwrap().wait(until, &|| false).await.unwrap_err().is::<Cancelled>());
        assert_eq!(t.elapsed(), FETCH_WAIT);
        // One that's done is taken even then.
        assert!(first.unwrap().wait(until, &|| false).await.unwrap());
    }

    #[test]
    fn a_skipped_song_stops_waiting_for_a_newer_file_which_goes_first() {
        let dir = Dir::new("lock");
        let stop = AtomicBool::new(false);
        let held = in_place(&stop).unwrap();
        std::thread::scope(|s| {
            // A newer file waits for the run that's starting.
            let newer = s.spawn(|| swap(&dir.0.join("missing.part"), &dir.0.join("tool")));
            while SWAPPING.load(Ordering::SeqCst) == 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
            // No other run starts before it.
            assert!(try_in_place().is_none());
            let song = s.spawn(|| in_place(&stop).is_err());
            stop.store(true, Ordering::Relaxed);
            assert!(song.join().unwrap());
            drop(held);
            assert!(newer.join().unwrap().is_err());
        });
        assert!(in_place(&AtomicBool::new(false)).is_ok());
    }

    #[test]
    fn only_old_folders_of_runs_are_removed() {
        let dir = Dir::new("leftovers");
        let (run, other, file) = (dir.0.join("ytm-ytdlp-1-2-3"), dir.0.join("ytm-other"), dir.0.join("ytm-ytdlp-file"));
        std::fs::create_dir_all(run.join("_MEI1")).unwrap();
        std::fs::write(run.join("_MEI1").join("x"), "x").unwrap();
        std::fs::create_dir(&other).unwrap();
        std::fs::write(&file, "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&other, dir.0.join("ytm-ytdlp-link")).unwrap();
        remove_unpacked(&dir.0, Duration::from_secs(24 * 3600));
        assert!(run.exists());
        remove_unpacked(&dir.0, Duration::ZERO);
        assert!(!run.exists() && other.exists() && file.exists());
        #[cfg(unix)]
        assert!(dir.0.join("ytm-ytdlp-link").is_symlink());
    }

    #[tokio::test(start_paused = true)]
    async fn an_old_copy_is_used_at_once() {
        let dir = Dir::new("old");
        let bin = dir.0.join("tool");
        std::fs::write(&bin, "tool").unwrap();
        set_age(&bin, OLD);
        let (here, newer) = look("tool", &bin, MAX_AGE, std::future::pending);
        assert!(here && newer.as_ref().is_some_and(Fetch::going));
        // And by the next song, which starts no other download.
        let other = AtomicBool::new(false);
        let (here, newer) = look("tool", &bin, MAX_AGE, || {
            other.store(true, Ordering::Relaxed);
            std::future::pending()
        });
        assert!(here && newer.is_some() && !other.load(Ordering::Relaxed));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_download_is_tried_again_by_a_later_song() {
        let dir = Dir::new("failed");
        let bin = dir.0.join("tool");
        let (_, failed) = look("tool", &bin, MAX_AGE, || async { anyhow::bail!("no network") });
        let e = failed.unwrap().wait(soon(), &|| false).await.unwrap_err();
        assert!(e.chain().any(|c| c.to_string() == "no network"));
        // One that panics leaves nothing stuck either.
        let (_, panicked) = look("tool", &bin, MAX_AGE, || async { panic!("a panic this test is about") });
        assert!(panicked.unwrap().wait(soon(), &|| false).await.is_err());
        let (_, works) = look("tool", &bin, MAX_AGE, || async { Ok(true) });
        assert!(works.unwrap().wait(soon(), &|| false).await.unwrap());
    }

    /// How many times a song runs yt-dlp when each run fails, with `newer` on its way, and
    /// whether it ended as skipped. The file is replaced between the runs if `replaced`.
    async fn runs(newer: Option<Result<bool, ()>>, replaced: bool, skipped: bool) -> (usize, bool) {
        let dir = Dir::new("runs");
        let bin = dir.0.join("tool");
        std::fs::write(&bin, "tool").unwrap();
        set_age(&bin, OLD);
        let newer = newer.map(|r| {
            let (tx, rx) = watch::channel(None);
            let bin = bin.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(20)).await;
                if replaced {
                    set_age(&bin, Duration::ZERO);
                }
                tx.send_replace(Some(r.map_err(|()| FetchFailed("tool", Arc::new(anyhow::anyhow!("no network"))))));
            });
            Fetch("tool", rx)
        });
        let count = AtomicUsize::new(0);
        let attempt = || {
            count.fetch_add(1, Ordering::Relaxed);
            let at = modified(&bin);
            async move { (at, Err::<(), _>(if skipped { Cancelled.into() } else { anyhow::anyhow!("yt-dlp failed") })) }
        };
        let e = with_newer(&bin, newer, soon(), &|| false, attempt).await.unwrap_err();
        (count.load(Ordering::Relaxed), e.is::<Cancelled>())
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_with_an_old_copy_is_tried_once_more_with_the_newer_one() {
        assert_eq!(runs(Some(Ok(true)), true, false).await, (2, false));
        // Not when it was fresh, nothing newer came, or that run was the newer one's already.
        assert_eq!(runs(None, false, false).await, (1, false));
        assert_eq!(runs(Some(Err(())), false, false).await, (1, false));
        assert_eq!(runs(Some(Ok(false)), true, false).await, (1, false));
        assert_eq!(runs(Some(Ok(true)), false, false).await, (1, false));
        // Nor for a song that was skipped.
        let t = Instant::now();
        assert_eq!(runs(Some(Ok(true)), true, true).await, (1, true));
        assert_eq!(t.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_skip_ends_the_wait_for_a_newer_copy() {
        let (_tx, rx) = watch::channel(None);
        let t = Instant::now();
        let skip = || t.elapsed() >= Duration::from_secs(2);
        let attempt = || async { (None, Err::<(), _>(anyhow::anyhow!("yt-dlp failed"))) };
        let e = with_newer(Path::new("tool"), Some(Fetch("tool", rx)), soon(), &skip, attempt).await.unwrap_err();
        assert!(e.is::<Cancelled>());
        assert!(t.elapsed() <= Duration::from_secs(2) + LOOK_EVERY);
    }

    /// Installs a program that says it has started (by making the file returned with it),
    /// then has a child of its own run for a minute.
    fn long(dir: &Dir) -> (PathBuf, PathBuf) {
        let started = dir.0.join("started");
        let says = format!("echo x > \"{}\"", started.display());
        let (bin, script) = dir.program(&format!("{says}\nsleep 60 &\nwait"), &format!("{says}\r\nping -n 60 127.0.0.1"));
        install(&bin, &script).unwrap();
        (bin, started)
    }

    fn start_long(dir: &Dir) -> Running {
        let (bin, started) = long(dir);
        let running = Running::start(&mut Command::new(&bin)).unwrap();
        let t = std::time::Instant::now();
        while !started.exists() {
            assert!(t.elapsed() < Duration::from_secs(30), "the program didn't start");
            std::thread::sleep(Duration::from_millis(10));
        }
        running
    }

    #[test]
    fn a_stopped_run_ends_with_its_whole_tree() {
        let dir = Dir::new("stopped");
        let mut running = start_long(&dir);
        let unpacked = running._unpacked.0.clone().unwrap();
        std::fs::write(unpacked.join("unpacked"), "x").unwrap();
        let t = std::time::Instant::now();
        assert!(running.finish(RUN_LIMIT, &AtomicBool::new(true)).unwrap().is_none());
        assert!(running.child.try_wait().unwrap().is_some());
        // Its child had the same stdout and stderr: they only end once that's gone too.
        for _ in 0..2 {
            running.written.recv_timeout(Duration::from_secs(20)).expect("its child goes on");
        }
        assert!(t.elapsed() < Duration::from_secs(40));
        println!("ended in {:?}", t.elapsed());
        drop(running);
        let t = std::time::Instant::now();
        while unpacked.exists() {
            assert!(t.elapsed() < Duration::from_secs(10), "what it unpacked stays");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_run_past_its_limit_is_ended_as_a_failure() {
        let dir = Dir::new("limit");
        let mut running = start_long(&dir);
        let out = running.finish(Duration::from_millis(100), &AtomicBool::new(false)).unwrap().expect("not a skip");
        assert!(!out.status.success());
        assert!(running.child.try_wait().unwrap().is_some());
    }

    #[tokio::test]
    async fn a_skipped_song_ends_its_run_and_removes_its_cookies() {
        let dir = Dir::new("skipped");
        let (bin, started) = long(&dir);
        let cookies = || std::fs::read_dir(&dir.0).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("cookies-")).count();
        let (a, b) = (bin.clone(), ask(&dir.0, "video", "SID=synthetic-only"));
        let skip = || started.exists();
        let t = std::time::Instant::now();
        let song = while_wanted(&skip, move |stop| run(&a, None, &b, in_place(stop)?, stop)).await.unwrap();
        assert!(song.err().unwrap().is::<Cancelled>());
        assert!(t.elapsed() < Duration::from_secs(40));
        assert_eq!(cookies(), 0);

        // Given up on altogether, as a stopped stream's URL refresh is.
        std::fs::remove_file(&started).unwrap();
        let b = ask(&dir.0, "video", "SID=synthetic-only");
        let running = async {
            while !started.exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::select! {
            _ = while_wanted(&|| false, move |stop| run(&bin, None, &b, in_place(stop)?, stop)) => panic!("it ended by itself"),
            () = running => {}
        }
        let t = std::time::Instant::now();
        while cookies() > 0 {
            assert!(t.elapsed() < Duration::from_secs(40), "the run goes on");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    #[test]
    fn a_replaced_binary_is_asked_its_version_again() {
        let dir = Dir::new("version");
        let of = |v: &str| dir.program(&format!("echo {v}"), &format!("echo {v}"));
        let (bin, first) = of("2026.11.22");
        assert!(install(&bin, &first).unwrap());
        set_age(&bin, OLD);
        let version = || version_of(&bin, &AtomicBool::new(false));
        assert_eq!(version().as_deref(), Some("2026.11.22"));
        // The same file again is no newer one.
        assert!(!install(&bin, &first).unwrap());
        assert!(install(&bin, &of("2026.12.12").1).unwrap());
        assert_eq!(version().as_deref(), Some("2026.12.12"));
    }

    /// Each prints a file it finds only in the folder it's started in.
    #[test]
    fn ytdlp_is_started_in_the_data_folder() {
        let dir = Dir::new("folder");
        let (bin, script) = dir.program("cat answer", "type answer");
        install(&bin, &script).unwrap();
        let stop = AtomicBool::new(false);
        std::fs::write(dir.0.join("answer"), "2026.12.20").unwrap();
        assert_eq!(version_of(&bin, &stop).as_deref(), Some("2026.12.20"));
        std::fs::write(dir.0.join("answer"), r#"{"url":"https://example.invalid/audio","filesize":123}"#).unwrap();
        let stream = run(&bin, None, &ask(&dir.0, "video", ""), in_place(&stop).unwrap(), &stop).unwrap();
        assert_eq!(stream.size, 123);
    }

    /// Unix only: there a script can pass for yt-dlp under its own name.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_relative_data_folder_is_made_absolute_for_ytdlp() {
        let dir = Dir::new("relative");
        // It answers only if it's told of a cookie file, and of the Node here if there's no
        // other, by their whole paths.
        let script = r#"#!/bin/sh
[ "$1" = --version ] && echo 2026.12.20 && exit
while [ $# -gt 0 ]; do
    case "$1 $2" in
        "--cookies /"*) [ -f "$2" ] && cat answer;;
        "--js-runtimes node:/"*) ;;
        "--js-runtimes node:"*) exit 1;;
    esac
    shift
done
"#;
        install(&dir.0.join(BIN), script.as_bytes()).unwrap();
        std::fs::write(dir.0.join("answer"), r#"{"url":"https://example.invalid/audio","filesize":123}"#).unwrap();
        // A fresh Node, so none is downloaded.
        std::fs::create_dir(dir.0.join("node")).unwrap();
        std::fs::write(dir.0.join("node/node"), "").unwrap();
        std::fs::write(dir.0.join("node/version"), "").unwrap();
        let up: PathBuf = std::env::current_dir().unwrap().components().skip(1).map(|_| "..").collect();
        let relative = up.join(dir.0.strip_prefix("/").unwrap());
        assert!(relative.is_relative());
        let stream = resolve(&reqwest::Client::new(), &relative, "", "video", Format::File, &|| false).await.unwrap();
        assert_eq!(stream.size, 123);
    }

    #[test]
    fn a_copy_that_cant_be_replaced_stays() {
        let dir = Dir::new("stays");
        let bin = dir.0.join("tool.exe");
        std::fs::write(&bin, "old").unwrap();
        assert!(swap(&dir.0.join("missing.part"), &bin).is_err());
        assert_eq!(std::fs::read(&bin).unwrap(), b"old");
    }

    #[cfg(windows)]
    #[test]
    fn a_running_copy_is_replaced_and_removed_later() {
        let dir = Dir::new("running");
        let bin = dir.0.join("yt-dlp.exe");
        std::fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/cmd.exe"), &bin).unwrap();
        let mut running = Running::start(Command::new(&bin).args(["/C", "ping -n 60 127.0.0.1"])).unwrap();
        assert!(install(&bin, b"newer").unwrap());
        assert_eq!(std::fs::read(&bin).unwrap(), b"newer");
        assert!(replaced(&bin).exists());
        running.end().unwrap();
        // It's let go a moment after it ends, and isn't tidied while another test starts a run.
        let tidied = |done: &dyn Fn() -> bool| {
            let t = std::time::Instant::now();
            while !done() {
                assert!(t.elapsed() < Duration::from_secs(20), "not tidied");
                tidy(&bin);
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        tidied(&|| !replaced(&bin).exists());
        // Closed between the two moves: the old one is put back.
        std::fs::rename(&bin, replaced(&bin)).unwrap();
        tidied(&|| bin.exists());
        assert_eq!(std::fs::read(&bin).unwrap(), b"newer");
    }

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
    fn the_video_is_the_tallest_h264_file_within_the_limit() {
        let format = |id: &str, vcodec: &str, height: u64, fps: f64| {
            serde_json::json!({ "format_id": id, "ext": "mp4", "vcodec": vcodec, "acodec": "none", "protocol": "https", "width": height * 16 / 9, "height": height, "fps": fps,
                "url": format!("https://example.invalid/videoplayback?expire=1797728251&itag={id}"), "available_at": 1796321737.5, "http_headers": { "User-Agent": "its own" } })
        };
        let but = |mut f: Value, key: &str, value: Value| {
            f[key] = value;
            f
        };
        let of = |formats: &[Value]| videos(&serde_json::json!({ "url": "https://example.invalid/audio", "formats": formats }));
        let listed = of(&[format("135", "avc1.4D401E", 480, 30.0), format("136-1", "avc1.4D401F", 720, 30.0), format("298", "avc1.4D4020", 720, 60.0), format("137", "avc1.640028", 1080, 30.0)]);
        let best = |max| pick_video(&listed, max).map(|v| v.itag);
        assert_eq!((best(1080), best(720), best(719), best(144)), (Some(137), Some(136), Some(135), None));
        let v = pick_video(&listed, 720).unwrap();
        assert_eq!((v.width, v.height, v.user_agent.as_str(), v.available_at, v.expires()), (1280, 720, "its own", Some(1796321737.5), Some(1797728251)));
        // The exact size only.
        let size = |key: &str| of(&[but(format("136", "avc1.4D401F", 720, 30.0), key, 90000.into())])[0].size;
        assert_eq!((size("filesize"), size("filesize_approx")), (Some(90000), None));
        // Codecs the decoder doesn't do, fragments, sound in it, and what can't be fetched.
        let h264 = || format("136", "avc1.4D401F", 720, 30.0);
        for other in [
            format("398", "av01.0.05M.08", 720, 30.0),
            format("247", "vp9", 720, 30.0),
            format("x", "hev1.1.6.L93", 720, 30.0),
            but(h264(), "protocol", "m3u8_native".into()),
            but(h264(), "protocol", "http_dash_segments".into()),
            but(h264(), "acodec", "mp4a.40.2".into()),
            but(h264(), "has_drm", true.into()),
            but(h264(), "url", "http://example.invalid/v?a=1".into()),
            but(h264(), "url", Value::Null),
            but(h264(), "height", Value::Null),
            but(h264(), "width", u64::MAX.into()),
        ] {
            assert_eq!(of(std::slice::from_ref(&other)), [], "{other}");
        }
        assert_eq!(videos(&serde_json::json!({ "url": "https://example.invalid/audio" })), []);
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
        let stream = run(&bin, None, &ask(&dir, "video", "test_cookie=value"), in_place(&AtomicBool::new(false)).unwrap(), &AtomicBool::new(false)).unwrap();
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
        // A connection dropped says nothing: asked again as well.
        assert_eq!(after_probe(None, left), Some(PROBE_EVERY));
        // Some other answer: the rest of the wait, as before probing.
        assert_eq!(after_probe(Some(500), left), Some(left));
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

        // Skipped during the rest of a wait (a server error): it ends within a step.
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
            async { Some(500) }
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
            for (tool, flag) in [(YTDLP, "--version"), (QUICKJS, "--help")] {
                let name = tool.name;
                let (bin, _) = ensure(&http, &dir, tool, Instant::now() + FETCH_WAIT, &|| false).await.unwrap();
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
            let result = run(&bin, None, &tests::ask(&dir, "dQw4w9WgXcQ", "SID=synthetic-only"), in_place(&AtomicBool::new(false)).unwrap(), &AtomicBool::new(false));
            assert_eq!(result.is_ok(), success);
            assert!(!std::fs::read_dir(&dir).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().starts_with("cookies-")));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
