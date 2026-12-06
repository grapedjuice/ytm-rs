//! Offline mode: the switch beside the search box. While it's on, nothing leaves the
//! computer: no request to YouTube Music or anyone else, no yt-dlp, no sign-in window,
//! no Listen together, no Discord status. Downloaded songs still play from their files.
//!
//! It is enforced where connections are made, not where features are offered, so a
//! feature that forgets to ask still can't get out:
//!
//! - every client built through `proxy` refuses to open a connection (`gate_layer`);
//! - each function that sends a request asks `check` first, so a connection already open
//!   in a client's pool isn't reused;
//! - what doesn't go through reqwest (yt-dlp, the sign-in and bot-check windows, Listen
//!   together's WebSocket, Discord) asks `check` before it starts, and what's already
//!   running when the switch turns on is stopped (`stop_when_on`, `App::set_offline_mode`).
//!
//! The state is kept in `<data dir>/offline` so it holds across restarts, and read before
//! anything goes out. A file that's there but can't be read or says something else
//! counts as on: should it be damaged, the app stays offline rather than going online.
//! Local-network speakers (AirPlay, Chromecast) aren't affected: nothing they're sent
//! leaves the local network.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};

const FILE: &str = "offline";
const ON: &str = "on";
const OFF: &str = "off";

#[cfg(not(test))]
static ENABLED: AtomicBool = AtomicBool::new(false);
// Tests run side by side: a switch of each thread's own, so a test turning it on doesn't
// refuse another test's connections.
#[cfg(test)]
thread_local! {
    static ENABLED: AtomicBool = const { AtomicBool::new(false) };
}
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

fn store(on: bool) {
    #[cfg(not(test))]
    ENABLED.store(on, Ordering::SeqCst);
    #[cfg(test)]
    ENABLED.with(|e| e.store(on, Ordering::SeqCst));
}

fn load() -> bool {
    #[cfg(not(test))]
    return ENABLED.load(Ordering::SeqCst);
    #[cfg(test)]
    ENABLED.with(|e| e.load(Ordering::SeqCst))
}

/// What a request refused by offline mode fails with. `backend::unreachable` sees it, so
/// a page that couldn't load says it's offline rather than showing an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blocked;

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("offline mode is on")
    }
}

impl std::error::Error for Blocked {}

/// Read the saved state, once at launch and before anything is fetched.
pub fn init(data_dir: &Path) {
    let on = parse(read(data_dir));
    store(on);
    let _ = DATA_DIR.set(data_dir.to_owned());
    if on {
        log::info!("offline mode: on");
    }
}

fn read(data_dir: &Path) -> std::io::Result<String> {
    use std::io::Read;
    // Only the first bytes: the file is a word, and a huge one isn't ours.
    let mut s = String::new();
    std::fs::File::open(data_dir.join(FILE))?.take(16).read_to_string(&mut s)?;
    Ok(s)
}

/// The saved state: on when it says so, off when it says so or there's no file, and on
/// for anything else (unreadable, or not what this app writes).
fn parse(saved: std::io::Result<String>) -> bool {
    match saved {
        // Notepad starts what it saves with a byte-order mark.
        Ok(s) => match s.trim_start_matches('\u{feff}').trim() {
            ON => true,
            OFF => false,
            _ => {
                log::warn!("offline mode: the saved state isn't one this app writes; staying offline");
                true
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => {
            log::warn!("offline mode: couldn't read the saved state ({e}); staying offline");
            true
        }
    }
}

/// Whether offline mode is on.
pub fn is_on() -> bool {
    load()
}

/// `Err(Blocked)` while offline mode is on: asked before anything goes out.
pub fn check() -> Result<(), Blocked> {
    if is_on() { Err(Blocked) } else { Ok(()) }
}

/// Turn offline mode on or off, and save it. It takes effect at once, even if saving
/// fails (that only loses it at the next launch, and is returned to say so).
pub fn set(on: bool) -> std::io::Result<()> {
    store(on);
    if on {
        // The shared client's pooled connections go with it.
        crate::proxy::reset_shared();
    }
    log::info!("offline mode: {}", if on { ON } else { OFF });
    match DATA_DIR.get() {
        Some(dir) => save(dir, on),
        None => Ok(()),
    }
}

/// Written to a temporary file, flushed to disk and moved into place, so the file is
/// never half written, even after a power cut.
fn save(dir: &Path, on: bool) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = dir.join(format!("{FILE}.tmp"));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(if on { ON } else { OFF }.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, dir.join(FILE))
}

/// Calls `stop` once offline mode turns on, unless `done` is set first. For what runs
/// outside reqwest and was started while online (yt-dlp, a sign-in or bot-check
/// window): it ends then, rather than carrying on.
pub fn stop_when_on(done: Arc<AtomicBool>, stop: impl FnOnce() + Send + 'static) {
    let spawned = std::thread::Builder::new().name("offline-watch".into()).spawn(move || watch(&done, is_on, stop));
    if let Err(e) = spawned {
        log::warn!("offline mode: couldn't watch a child process: {e}");
    }
}

/// Ends child process `pid` and what it started: its whole tree on Windows; elsewhere
/// its process group when it leads one (`own_group`), or else just it, which a webview's
/// helper processes follow.
pub fn end_tree(pid: u32, own_group: bool) {
    #[cfg(windows)]
    {
        let _ = own_group;
        use std::os::windows::process::CommandExt;
        let mut kill = std::process::Command::new("taskkill");
        kill.args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        kill.creation_flags(0x0800_0000);
        let _ = kill.status();
    }
    #[cfg(unix)]
    unsafe {
        if own_group {
            libc::killpg(pid as libc::pid_t, libc::SIGKILL);
        } else {
            libc::kill(pid as libc::pid_t, libc::SIGKILL);
        }
    }
}

fn watch(done: &AtomicBool, on: impl Fn() -> bool, stop: impl FnOnce()) {
    while !done.load(Ordering::Relaxed) {
        if on() {
            stop();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

// ---------------------------------------------------------------------------- the gate

/// Added to every client `proxy` builds: each new connection asks first, so none opens
/// while offline mode is on, whichever feature asked for it.
#[derive(Clone, Copy)]
pub struct GateLayer;

pub fn gate_layer() -> GateLayer {
    GateLayer
}

impl<S> tower_layer::Layer<S> for GateLayer {
    type Service = Gate<S>;

    fn layer(&self, inner: S) -> Gate<S> {
        Gate { inner }
    }
}

#[derive(Clone)]
pub struct Gate<S> {
    inner: S,
}

type BoxError = Box<dyn std::error::Error + Send + Sync>;

impl<S, R> tower_service::Service<R> for Gate<S>
where
    S: tower_service::Service<R>,
    S::Response: Send + 'static,
    S::Error: From<BoxError> + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<S::Response, S::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: R) -> Self::Future {
        // Asked as the connection is made, not when the client was built: the switch
        // applies to clients that already exist.
        if let Err(blocked) = check() {
            let e: BoxError = Box::new(blocked);
            return Box::pin(std::future::ready(Err(S::Error::from(e))));
        }
        Box::pin(self.inner.call(req))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn the_saved_state_fails_closed() {
        assert!(parse(Ok("on".into())));
        assert!(parse(Ok("on\n".into())));
        // Saved by hand in Notepad, which adds a byte-order mark.
        assert!(!parse(Ok("\u{feff}off".into())));
        assert!(parse(Ok("\u{feff}on\r\n".into())));
        assert!(!parse(Ok("off".into())));
        assert!(!parse(Err(Error::from(ErrorKind::NotFound))));
        // Damaged, empty or unreadable: offline, not online.
        assert!(parse(Ok(String::new())));
        assert!(parse(Ok("yes".into())));
        assert!(parse(Ok("\u{0}\u{0}".into())));
        assert!(parse(Err(Error::from(ErrorKind::PermissionDenied))));
    }

    #[test]
    fn saving_round_trips_and_replaces_the_file() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-offline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, true).unwrap();
        assert!(parse(read(&dir)));
        save(&dir, false).unwrap();
        assert!(!parse(read(&dir)));
        assert!(!dir.join("offline.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The switch is global, so one test flips it and checks everything that reads it,
    // rather than tests racing each other over it.
    #[tokio::test]
    async fn no_connection_opens_while_it_is_on() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let accepted = std::sync::Arc::new(AtomicBool::new(false));
        let seen = accepted.clone();
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut s, _)) = listener.accept().await {
                seen.store(true, Ordering::SeqCst);
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").await;
            }
        });
        let http = reqwest::Client::builder().no_proxy().connector_layer(gate_layer()).build().unwrap();
        let url = format!("http://{addr}/");

        store(true);
        assert_eq!(check(), Err(Blocked));
        let e = http.get(&url).send().await.unwrap_err();
        // A connection error, which the app already treats as offline.
        assert!(e.is_connect(), "{e:?}");
        let mut source: Option<&(dyn std::error::Error + 'static)> = Some(&e);
        let mut found = false;
        while let Some(s) = source {
            found |= s.is::<Blocked>();
            source = s.source();
        }
        assert!(found, "Blocked isn't in the error's chain: {e:?}");
        assert!(crate::proxy::connect(&addr.ip().to_string(), addr.port()).await.is_err());
        assert!(!accepted.load(Ordering::SeqCst), "a connection was made while offline");

        store(false);
        assert_eq!(check(), Ok(()));
        assert!(http.get(&url).send().await.unwrap().status().is_success());
        assert!(accepted.load(Ordering::SeqCst));
    }

    // The gate only sees new connections: a request helper must refuse before reusing
    // one left open in the pool from before the switch turned on.
    #[tokio::test]
    async fn a_pooled_connection_is_not_reused_once_it_is_on() {
        use std::sync::atomic::AtomicUsize;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (accepts, requests) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (a, r) = (accepts.clone(), requests.clone());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                a.fetch_add(1, Ordering::SeqCst);
                let r = r.clone();
                // Keep-alive: answers each request on the same connection until it closes.
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut buf = [0u8; 4096];
                    while matches!(s.read(&mut buf).await, Ok(n) if n > 0) {
                        r.fetch_add(1, Ordering::SeqCst);
                        if s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n[]").await.is_err() {
                            break;
                        }
                    }
                });
            }
        });
        let http = reqwest::Client::builder().no_proxy().connector_layer(gate_layer()).build().unwrap();
        let url = format!("http://{addr}/");

        store(false);
        // Read to its end, so the connection goes back to the pool.
        crate::update::github_api(&http, &url).await.unwrap().bytes().await.unwrap();
        assert_eq!((accepts.load(Ordering::SeqCst), requests.load(Ordering::SeqCst)), (1, 1));

        store(true);
        let e = crate::update::github_api(&http, &url).await.unwrap_err();
        assert!(e.is::<Blocked>(), "{e:?}");
        assert_eq!(requests.load(Ordering::SeqCst), 1, "a request went out while offline");

        // Without the helper's check the pooled connection would carry it: this is what
        // the check is for, and shows the connection above really was pooled.
        assert!(http.get(&url).send().await.unwrap().status().is_success());
        assert_eq!((accepts.load(Ordering::SeqCst), requests.load(Ordering::SeqCst)), (1, 2));
        store(false);
    }

    #[test]
    fn a_running_child_is_stopped_when_it_turns_on() {
        let (done, on, stopped) = (AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false));
        std::thread::scope(|s| {
            s.spawn(|| watch(&done, || on.load(Ordering::SeqCst), || stopped.store(true, Ordering::SeqCst)));
            std::thread::sleep(std::time::Duration::from_millis(300));
            assert!(!stopped.load(Ordering::SeqCst));
            on.store(true, Ordering::SeqCst);
        });
        assert!(stopped.load(Ordering::SeqCst));

        // Finished before it turned on: left alone.
        let (done, stopped) = (AtomicBool::new(true), AtomicBool::new(false));
        watch(&done, || true, || stopped.store(true, Ordering::SeqCst));
        assert!(!stopped.load(Ordering::SeqCst));
    }
}
