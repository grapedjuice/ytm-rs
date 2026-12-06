//! Offline mode: the switch beside the search box. While it's on, nothing leaves the
//! computer: no request to YouTube Music or anyone else, no yt-dlp, no sign-in window,
//! no Listen together, no Discord status. Downloaded songs still play from their files.
//!
//! It is enforced where connections are made, not where features are offered, so a
//! feature that forgets to ask still can't get out:
//!
//! - every client built through `proxy` refuses to open a connection (`gate_layer`);
//! - the main request paths (the API, stream ranges, lyrics, translation) refuse to send
//!   one, so a connection already open in a client's pool isn't reused (`check`);
//! - what doesn't go through reqwest (yt-dlp, the sign-in and bot-check windows, Listen
//!   together's WebSocket, Discord) asks `check` before it starts.
//!
//! The state is kept in `<data dir>/offline` so it holds across restarts, and read before
//! anything goes out. A file that's there but can't be read or says something else
//! counts as on: should it be damaged, the app stays offline rather than going online.
//! Local-network speakers (AirPlay, Chromecast) aren't affected: nothing they're sent
//! leaves the local network.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::OnceLock;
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
        Ok(s) => match s.trim() {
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

/// Written to a temporary file and moved into place, so the file is never half written.
fn save(dir: &Path, on: bool) -> std::io::Result<()> {
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, if on { ON } else { OFF })?;
    std::fs::rename(&tmp, dir.join(FILE))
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
}
