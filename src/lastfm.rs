//! Last.fm scrobbling: "now playing" when a song starts, and a scrobble once it has
//! played half its length or 4 minutes (Last.fm's rule; songs under 30 s don't count).
//!
//! Sign-in is Last.fm's desktop flow: get a token, let the user allow ytm-rs in the
//! browser, then trade the token for a session key (kept in Credential Manager).
//! Scrobbles that can't be sent (offline, Last.fm down) wait in `lastfm_queue.json`
//! and go out with the next one.
//!
//! Last.fm needs YTM_LASTFM_API_KEY/SECRET at build time; without them it's off. build.rs
//! masks them so neither is a plain string in the binary.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use crate::scrobble_store::{Credentials, QueueFile, SEPARATOR, Vault, load_login};

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The API key and secret this build was given, unmasked (see build.rs).
static API: LazyLock<Option<(String, String)>> = LazyLock::new(|| {
    let masked: Option<(&[u8], &[u8])> = include!(concat!(env!("OUT_DIR"), "/lastfm_key.rs"));
    let (masked, pad) = masked?;
    unmask(masked, std::hint::black_box(pad))
});

const ROOT: &str = "https://ws.audioscrobbler.com/2.0/";
const VAULT: &str = "lastfm";
/// Last.fm takes up to 50 scrobbles per request.
const BATCH: usize = 50;
/// How long to wait for the user to allow access in the browser.
const SIGN_IN_WAIT: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scrobble {
    pub artist: String,
    pub track: String,
    pub album: Option<String>,
    /// Seconds.
    pub duration: Option<u32>,
    /// Unix seconds when the song started playing.
    pub timestamp: i64,
}

struct Session {
    name: String,
    key: String,
}

struct State {
    session: Option<Arc<Session>>,
    data_dir: PathBuf,
    queue: Vec<Scrobble>,
    credentials: Arc<dyn Credentials>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { session: None, data_dir: PathBuf::new(), queue: Vec::new(), credentials: Arc::new(Vault) }));
/// One send at a time, so a queued scrobble never goes out twice.
static SENDING: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);

/// Set when Last.fm turned the saved session down, until the UI picks it up.
static REVOKED: AtomicBool = AtomicBool::new(false);

/// Text that build.rs masked.
pub(crate) fn unmask_text(masked: &[u8], pad: &[u8]) -> Option<String> {
    String::from_utf8(masked.iter().zip(pad).map(|(a, b)| a ^ b).collect()).ok()
}

fn unmask(masked: &[u8], pad: &[u8]) -> Option<(String, String)> {
    let plain = unmask_text(masked, pad)?;
    let (key, secret) = plain.split_once('\n')?;
    Some((key.to_owned(), secret.to_owned()))
}

/// Whether this build has an API key, so Last.fm can be used at all.
pub fn available() -> bool {
    API.is_some()
}

/// Whether Last.fm signed the user out since the last call: their session was revoked,
/// or belongs to an older API key.
pub fn take_revoked() -> bool {
    REVOKED.swap(false, Ordering::Relaxed)
}

/// Load the saved session and any scrobbles still waiting to be sent. A build without
/// an API key leaves them alone, signed out.
pub fn init(data_dir: &Path) {
    if available() {
        *STATE.lock().unwrap() = load_state(data_dir, Arc::new(Vault));
    }
}

fn load_state(data_dir: &Path, credentials: Arc<dyn Credentials>) -> State {
    let session = load_login(credentials.as_ref(), VAULT, data_dir).and_then(|s| {
        let (name, key) = s.split_once(SEPARATOR)?;
        if name.trim().is_empty() || key.trim().is_empty() {
            return None;
        }
        Some(Arc::new(Session { name: name.to_owned(), key: key.to_owned() }))
    });
    let queue = match QueueFile(data_dir.join("lastfm_queue.json")).restore(session.as_ref().map(|s| s.name.as_str())) {
        Ok(queue) => queue,
        Err(e) => {
            log::warn!("last.fm: couldn't restore queued plays: {e:#}");
            Vec::new()
        }
    };
    State { session, data_dir: data_dir.to_owned(), queue, credentials }
}

/// The signed-in Last.fm user.
pub fn user() -> Option<String> {
    STATE.lock().unwrap().session.as_ref().map(|s| s.name.clone())
}

pub fn sign_out() {
    disconnect(&mut STATE.lock().unwrap());
}

fn disconnect(st: &mut State) {
    st.queue.clear();
    persist_queue(st);
    st.session = None;
    st.credentials.delete(VAULT, &st.data_dir);
}

/// Save a new login and return its queue. Runs without `STATE` held, since the keyring
/// can wait on an unlock prompt.
fn save_session(data_dir: &Path, credentials: &dyn Credentials, session: &Session) -> anyhow::Result<Vec<Scrobble>> {
    anyhow::ensure!(!session.name.trim().is_empty() && !session.key.trim().is_empty(), "last.fm: incomplete session");
    // Drop any ownerless queue before startup could recover it with the new credentials.
    let queue = QueueFile(data_dir.join("lastfm_queue.json")).prepare(&session.name)?;
    credentials.set(VAULT, data_dir, format!("{}{SEPARATOR}{}", session.name, session.key).as_bytes())?;
    Ok(queue)
}

fn use_session(st: &mut State, session: Session, queue: Vec<Scrobble>) {
    // A same-account reconnect keeps the live queue, including unsaved changes.
    if st.session.as_ref().is_none_or(|old| old.name != session.name) {
        st.queue = queue;
    }
    st.session = Some(Arc::new(session));
}

fn is_current(st: &State, session: &Arc<Session>) -> bool {
    st.session.as_ref().is_some_and(|current| Arc::ptr_eq(current, session))
}

/// Ask the user to allow ytm-rs on last.fm (in their browser) and wait until they do.
/// Returns the account name.
pub async fn sign_in(http: &reqwest::Client) -> anyhow::Result<String> {
    let token = call(http, "auth.getToken", &[], None, false).await?;
    let token = token["token"].as_str().ok_or_else(|| anyhow::anyhow!("no token from Last.fm"))?.to_owned();
    let (key, _) = api()?;
    open_browser(&format!("https://www.last.fm/api/auth/?api_key={key}&token={token}"));
    let t0 = std::time::Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        match call(http, "auth.getSession", &[("token", &token)], None, false).await {
            Ok(v) => {
                let name = v["session"]["name"].as_str().unwrap_or_default().to_owned();
                let key = v["session"]["key"].as_str().ok_or_else(|| anyhow::anyhow!("no session key from Last.fm"))?.to_owned();
                let session = Session { name: name.clone(), key };
                let (data_dir, credentials) = {
                    let st = STATE.lock().unwrap();
                    (st.data_dir.clone(), st.credentials.clone())
                };
                let queue = save_session(&data_dir, credentials.as_ref(), &session)?;
                use_session(&mut STATE.lock().unwrap(), session, queue);
                log::info!("last.fm: signed in");
                return Ok(name);
            }
            // 14: not allowed yet.
            Err(e) if code(&e) == Some(14) && t0.elapsed() < SIGN_IN_WAIT => {}
            Err(e) if code(&e) == Some(14) => anyhow::bail!(crate::tr!("settings-lastfm-not-allowed")),
            Err(e) => return Err(e),
        }
    }
}

pub fn now_playing(http: &reqwest::Client, s: &Scrobble) -> impl Future<Output = ()> + Send + 'static {
    let (http, s) = (http.clone(), s.clone());
    now_playing_with(&STATE, move |session| async move { send_now_playing(&http, &s, &session).await })
}

fn now_playing_with<F: Future<Output = anyhow::Result<()>> + Send>(state: &Mutex<State>, send: impl FnOnce(Arc<Session>) -> F + Send) -> impl Future<Output = ()> + Send {
    let session = state.lock().unwrap().session.clone();
    async move {
        let Some(session) = session else { return };
        if !is_current(&state.lock().unwrap(), &session) {
            log::debug!("last.fm: skipping now playing from a replaced session");
            return;
        }
        let result = send(session.clone()).await;
        match result {
            Ok(()) => log::debug!("last.fm: now playing sent"),
            Err(e) if code(&e) == Some(9) => revoked(&mut state.lock().unwrap(), &session),
            Err(e) => log::warn!("last.fm: now playing failed: {e:#}"),
        }
    }
}

async fn send_now_playing(http: &reqwest::Client, s: &Scrobble, session: &Session) -> anyhow::Result<()> {
    let duration = s.duration.filter(|&d| d > 0).map(|d| d.to_string());
    let mut params = vec![("artist", s.artist.as_str()), ("track", s.track.as_str())];
    if let Some(album) = &s.album {
        params.push(("album", album));
    }
    if let Some(d) = &duration {
        params.push(("duration", d));
    }
    call(http, "track.updateNowPlaying", &params, Some(&session.key), true).await.map(|_| ())
}

/// Scrobble `s`, along with any earlier ones still waiting.
pub fn scrobble(http: &reqwest::Client, s: Scrobble) -> impl Future<Output = ()> + Send + 'static {
    let http = http.clone();
    scrobble_with(&STATE, &SENDING, s, move |batch, session| {
        let http = http.clone();
        async move { send_batch(&http, &batch, &session.key).await }
    })
}

/// Capture the session now, before the returned future is spawned or waits its turn.
fn scrobble_with<F: Future<Output = anyhow::Result<Value>> + Send>(
    state: &Mutex<State>,
    sending: &tokio::sync::Mutex<()>,
    s: Scrobble,
    mut send: impl FnMut(Vec<Scrobble>, Arc<Session>) -> F + Send,
) -> impl Future<Output = ()> + Send {
    let session = state.lock().unwrap().session.clone();
    async move {
        let Some(session) = session else { return };
        {
            let mut st = state.lock().unwrap();
            if !is_current(&st, &session) {
                log::debug!("last.fm: ignoring work from a replaced session");
                return;
            }
            st.queue.push(s);
            persist_queue(&st);
        }
        // Persist even while another request owns the transport lock.
        let _sending = sending.lock().await;
        loop {
            let batch: Vec<Scrobble> = {
                let st = state.lock().unwrap();
                if !is_current(&st, &session) {
                    log::debug!("last.fm: skipping queued work from a replaced session");
                    return;
                }
                st.queue.iter().take(BATCH).cloned().collect()
            };
            if batch.is_empty() {
                break;
            }
            let count = batch.len();
            let result = send(batch, session.clone()).await;
            let mut st = state.lock().unwrap();
            // Check and apply the result under one lock, including revoked keys.
            if !is_current(&st, &session) {
                log::debug!("last.fm: ignoring a response from a replaced session");
                return;
            }
            match result {
                Ok(v) => {
                    let accepted = v["scrobbles"]["@attr"]["accepted"].as_u64().unwrap_or(0);
                    log::info!("last.fm: scrobbled {accepted} of {count}");
                    st.queue.drain(..count);
                    persist_queue(&st);
                }
                Err(e) if code(&e) == Some(9) => {
                    revoked(&mut st, &session);
                    break;
                }
                // Offline or Last.fm trouble (11, 16, 29): keep them for next time.
                Err(e) => {
                    log::warn!("last.fm: scrobble failed, keeping {count} for later: {e:#}");
                    break;
                }
            }
        }
    }
}

fn batch_fields(batch: &[Scrobble]) -> Vec<(String, String)> {
    batch
        .iter()
        .enumerate()
        .flat_map(|(i, s)| {
            let mut f = vec![(format!("artist[{i}]"), s.artist.clone()), (format!("track[{i}]"), s.track.clone()), (format!("timestamp[{i}]"), s.timestamp.to_string())];
            if let Some(album) = &s.album {
                f.push((format!("album[{i}]"), album.clone()));
            }
            if let Some(d) = s.duration.filter(|&d| d > 0) {
                f.push((format!("duration[{i}]"), d.to_string()));
            }
            f
        })
        .collect()
}

async fn send_batch(http: &reqwest::Client, batch: &[Scrobble], sk: &str) -> anyhow::Result<Value> {
    let fields = batch_fields(batch);
    let params: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    call(http, "track.scrobble", &params, Some(sk), true).await
}

fn persist_queue(st: &State) {
    if let Some(session) = &st.session
        && let Err(e) = QueueFile(st.data_dir.join("lastfm_queue.json")).save(&session.name, &st.queue)
    {
        log::warn!("last.fm: couldn't save queued plays: {e:#}");
    }
}

/// Error 9: the session was revoked on last.fm, or was made with an older API key. Sign
/// out and tell the UI, unless a newer session took its place meanwhile. Unlike signing
/// out by hand, the queue file stays: it names the account, so signing in again as it
/// sends the plays, and signing in as someone else discards them.
fn revoked(st: &mut State, session: &Arc<Session>) {
    if is_current(st, session) {
        log::warn!("last.fm: session no longer valid; signing out");
        persist_queue(st);
        st.queue.clear();
        st.session = None;
        st.credentials.delete(VAULT, &st.data_dir);
        REVOKED.store(true, Ordering::Relaxed);
    }
}

fn api() -> anyhow::Result<&'static (String, String)> {
    API.as_ref().ok_or_else(|| anyhow::anyhow!(crate::tr!("settings-lastfm-unavailable")))
}

/// Last.fm's error number, from an error `call` returned.
fn code(e: &anyhow::Error) -> Option<u64> {
    e.downcast_ref::<ApiError>().map(|e| e.0)
}

#[derive(Debug)]
struct ApiError(u64, String);

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Last.fm error {}: {}", self.0, self.1)
    }
}

impl std::error::Error for ApiError {}

/// md5 of every parameter as name+value, sorted by name, then the secret.
fn signature(params: &[(&str, &str)], secret: &str) -> String {
    let mut sorted = params.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let mut h = Md5::new();
    for (k, v) in sorted {
        h.update(k.as_bytes());
        h.update(v.as_bytes());
    }
    h.update(secret.as_bytes());
    format!("{:x}", h.finalize())
}

async fn call(http: &reqwest::Client, method: &str, params: &[(&str, &str)], sk: Option<&str>, post: bool) -> anyhow::Result<Value> {
    let (key, secret) = api()?;
    let mut all = vec![("method", method), ("api_key", key.as_str())];
    all.extend_from_slice(params);
    if let Some(sk) = sk {
        all.push(("sk", sk));
    }
    let sig = signature(&all, secret);
    all.push(("api_sig", &sig));
    all.push(("format", "json"));
    let req = if post { http.post(ROOT).form(&all) } else { http.get(ROOT).query(&all) };
    let v: Value = req.timeout(Duration::from_secs(20)).send().await?.json().await?;
    if let Some(code) = v["error"].as_u64() {
        return Err(ApiError(code, v["message"].as_str().unwrap_or_default().to_owned()).into());
    }
    Ok(v)
}

fn open_browser(url: &str) {
    if crate::open::blocked() {
        return;
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, w};
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Err(e) = crate::open::url(url) {
        log::warn!("Last.fm: couldn't open the browser: {e}");
    }
}

#[cfg(test)]
mod race_tests {
    crate::scrobble_tests::service_tests!(scrobble_with, key, "lastfm_queue.json", 9, Value::Null, false,
        Scrobble {}
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_sorts_params_and_appends_the_secret() {
        let sig = signature(&[("method", "auth.getToken"), ("api_key", "key")], "secret");
        let mut h = Md5::new();
        h.update("api_keykeymethodauth.getTokensecret");
        let want = format!("{:x}", h.finalize());
        assert_eq!(sig, want);
    }

    #[tokio::test]
    async fn a_revoked_session_keeps_its_plays_for_the_same_account() {
        use crate::scrobble_tests::{MemoryCredentials, Profile};
        let play = Scrobble { artist: "Artist".into(), track: "Track".into(), album: None, duration: None, timestamp: 1 };
        for (again, kept) in [("alice", true), ("bob", false)] {
            let profile = Profile::new();
            let credentials = Arc::new(MemoryCredentials::default());
            let mut st = load_state(&profile.0, credentials.clone());
            let login = |st: &mut State, name: &str| {
                let session = Session { name: name.into(), key: "k".into() };
                let queue = save_session(&st.data_dir, st.credentials.as_ref(), &session).unwrap();
                use_session(st, session, queue);
            };
            login(&mut st, "alice");
            let state = Mutex::new(st);
            scrobble_with(&state, &tokio::sync::Mutex::new(()), play.clone(), |_, _| {
                std::future::ready(Err(ApiError(9, "Invalid session key".into()).into()))
            })
            .await;
            let mut st = state.into_inner().unwrap();
            assert!(st.session.is_none() && credentials.get(VAULT, &profile.0).is_none());
            login(&mut st, again);
            assert_eq!(st.queue, if kept { vec![play.clone()] } else { vec![] });
        }
    }

    #[test]
    fn a_login_is_saved_without_line_breaks_and_an_older_one_is_saved_again() {
        use crate::scrobble_tests::{MemoryCredentials, Profile};
        let profile = Profile::new();
        let credentials = Arc::new(MemoryCredentials::default());
        let loaded = || load_state(&profile.0, credentials.clone()).session.map(|s| (s.name.clone(), s.key.clone()));
        let saved = || String::from_utf8(credentials.get(VAULT, &profile.0).unwrap()).unwrap();
        let alice = Some(("alice".to_owned(), "k".to_owned()));
        save_session(&profile.0, credentials.as_ref(), &Session { name: "alice".into(), key: "k".into() }).unwrap();
        assert!(!saved().contains('\n'));
        assert_eq!(loaded(), alice);
        credentials.set(VAULT, &profile.0, b"alice\nk").unwrap();
        assert_eq!(loaded(), alice);
        assert!(!saved().contains('\n'));
        assert_eq!(loaded(), alice);
    }

    #[test]
    fn unmask_undoes_the_build_scripts_xor() {
        let pad = [7u8, 200, 13, 99, 1, 42, 250, 0, 31];
        let masked: Vec<u8> = b"abc\ndef12".iter().zip(&pad).map(|(a, b)| a ^ b).collect();
        assert_eq!(unmask(&masked, &pad), Some(("abc".into(), "def12".into())));
    }

    #[test]
    fn zero_duration_is_left_out() {
        let zero = Scrobble { artist: "Artist".into(), track: "Track".into(), album: None, duration: Some(0), timestamp: 1 };
        let normal = Scrobble { duration: Some(180), ..zero.clone() };
        let fields = batch_fields(&[zero, normal]);
        assert!(fields.iter().all(|(k, _)| k != "duration[0]"), "{fields:?}");
        assert!(fields.iter().any(|(k, v)| k == "duration[1]" && v == "180"), "{fields:?}");
    }
}
