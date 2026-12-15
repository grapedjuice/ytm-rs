//! Audio sources of the user's own: add-ons they run or were given the address of, asked
//! for a song's audio before YouTube is. ytm-rs comes with none and knows of none.
//!
//! An add-on is an address that answers three GETs with JSON; nothing it sends is ever run:
//! - `{base}/manifest.json`: what it's called and what it can do
//! - `{base}/search?q=&title=&artist=`: the tracks it has for a song
//! - `{base}/stream/{id}`: where one of them is, as a plain audio file
//!
//! The address can hold a private token (in its path or its query), so the list is kept
//! in the credential store, and logs and errors only ever name a source, never its address.
//!
//! What a source may make the app fetch:
//! - `https` anywhere; plain `http` only on this computer, the home network (private
//!   addresses) and `.local` names. Never link-local addresses, never another scheme.
//! - A source on the internet can't send the app to this computer or the home network,
//!   by the audio's address or by a redirect. One that's itself local may.
//! - The address the user gave is theirs to give: an `https` name that leads to this
//!   computer or the home network (a name of one's own for a server at home) is a local
//!   source. Not through a proxy that looks names up itself: the name is the proxy's then.
//! - Names are looked up by the app itself and only addresses of the allowed kind are
//!   connected to. Through a proxy that resolves names itself (HTTP, `socks5h`) the
//!   proxy does the lookup, and only the name and literal addresses are checked here.
//!   The proxy's own name is looked up as it is (it's the user's, and on this computer
//!   as often as not), and is no name a source's address or its audio's may have.
//! - Local addresses are reached directly; everything else goes by the proxy setting.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime};

use reqwest::header::HeaderMap;
use serde_json::Value;
use url::Url;

use crate::model::Track;
use crate::transfer::{VARIANTS, norm};

const VAULT: &str = "sources";
/// How long all sources together may take before playback goes on without them.
const BUDGET: Duration = Duration::from_secs(6);
/// How long one answer may take, so a source that hangs leaves time for the next.
const REQUEST: Duration = Duration::from_secs(4);
/// How long adding a source waits for its manifest.
const ADDING: Duration = Duration::from_secs(10);
const CONNECT: Duration = Duration::from_secs(4);
/// A source that couldn't be reached isn't asked again for this long.
const COOL_OFF: Duration = Duration::from_secs(60);
/// How long a source that declines what it's asked is left out.
const DECLINED_FOR: Duration = Duration::from_secs(10 * 60);
/// The longest a download waits for a source that can't answer just now.
const WAITED: Duration = Duration::from_secs(60);
/// How long a download leaves be a source that said it can't answer just now, and not
/// for how long (`backend::download_from` goes by what its file's server says).
pub const REST: Duration = if cfg!(test) { Duration::from_millis(200) } else { Duration::from_secs(5) };
/// How long downloads don't wait for a source that two downloads, one after the other,
/// found unavailable.
const GIVEN_UP: Duration = Duration::from_secs(10 * 60);
/// The search an address is tried with before it's added: a fixed one, of a work long
/// in the public domain, and none of the user's songs.
const TRIAL: (&str, &str) = ("Clair de Lune", "Claude Debussy");
/// How long a manifest, and what a search found, are remembered.
const REMEMBER: Duration = Duration::from_secs(10 * 60);
/// How long an audio address is used at most; less when the source says it expires sooner.
const STREAM_FOR: Duration = Duration::from_secs(5 * 60);
/// The most JSON read from a source.
const BODY_CAP: usize = 2 * 1024 * 1024;
const REDIRECTS: usize = 3;

/// One source in the user's list.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UserSource {
    /// Its address, without `/manifest.json`. May hold a token: never shown or logged.
    pub url: String,
    /// What it calls itself.
    pub name: String,
    /// Its own id, made safe to show and to name things by.
    pub id: String,
    #[serde(default)]
    pub enabled: bool,
    /// Whether songs saved for offline may come from it.
    #[serde(default)]
    pub allow_downloads: bool,
}

impl UserSource {
    /// The host it's on, which is as much of the address as is ever shown.
    pub fn host(&self) -> String {
        Url::parse(&self.url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default()
    }
}

impl std::fmt::Debug for UserSource {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("UserSource")
            .field("name", &self.name)
            .field("id", &self.id)
            .field("host", &self.host())
            .field("enabled", &self.enabled)
            .field("allow_downloads", &self.allow_downloads)
            .finish_non_exhaustive()
    }
}

/// Why an address couldn't be added, for the settings page to say in the app's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddError {
    /// Not an address, or one of a kind that's never asked.
    BadAddress,
    /// Plain `http` to somewhere on the internet.
    Insecure,
    /// Nothing answered there.
    Unreachable,
    /// Something answered, but not as an add-on does.
    NotAddOn,
    /// An add-on that can't look songs up.
    NoSearch,
    /// An add-on that turns the app's requests away (HTTP 401 or 403).
    Declined,
}

/// A song as the sources are asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    pub title: String,
    pub artists: Vec<String>,
    /// Seconds.
    pub duration: Option<u32>,
}

/// `t` as the sources are asked for it, or `None` for what they're never asked for: a
/// video (which plays YouTube's own sound, in step with its picture), a podcast episode,
/// one of the user's uploads, and a song whose title or artist isn't known. An episode is
/// told as the rest of the app tells one: by its show's page, which it names where a song
/// names its artist (a `Track` says nothing else of what kind of thing it is).
pub fn song(t: &Track) -> Option<Song> {
    let ids = || t.artists.iter().filter_map(|a| a.id.as_deref()).chain(t.album.as_ref().and_then(|a| a.id.as_deref()));
    if t.has_video() || ids().any(|id| crate::ytm::uploaded(id) || crate::ytm::is_show(id)) {
        return None;
    }
    let artists: Vec<String> = t.artists.iter().map(|a| a.name.trim().to_owned()).filter(|a| !a.is_empty()).collect();
    let title = t.title.trim();
    (!title.is_empty() && !artists.is_empty()).then(|| Song { title: title.to_owned(), artists, duration: t.duration.filter(|&d| d > 0) })
}

/// Whether there's a source to ask: with none, playback is what it is without this.
pub fn enabled() -> bool {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|list| list.iter().any(|s| s.enabled))
}

/// Whether downloads come from the user's sources too (off unless they switch it on).
static DOWNLOADS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a song being downloaded is asked of the user's sources first, and saved as
/// the file a source gives. Off, a download asks no source anything.
pub fn downloads() -> bool {
    DOWNLOADS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_downloads(on: bool) {
    DOWNLOADS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// What the audio is wanted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Play,
    /// Saving for offline, which a source can refuse.
    Download,
}

/// A song's audio at one of the sources.
#[derive(Clone)]
pub struct Found {
    /// The source's name.
    pub source: String,
    /// The source's id (see `UserSource::id`).
    pub source_id: String,
    /// The audio file. May hold a token: never shown or logged.
    pub url: String,
    /// Whether the source is a local one, which `get` needs to know to fetch `url`.
    pub local: bool,
    /// How long the source says the track runs (seconds): what its file is held to.
    pub duration: Option<u32>,
    /// What the source says the audio is. Hints only: what's shown comes from the file.
    pub codec: Option<String>,
    pub container: Option<String>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    /// kbps.
    pub bitrate: Option<u32>,
    /// Where this is remembered (the search, the audio address), for `forget`.
    keys: (String, String),
    /// The source's own address, for `cool_off`.
    base: String,
}

impl Found {
    /// Which of the sources it came from (`mark`).
    pub fn mark(&self) -> u64 {
        mark(&self.base)
    }
}

/// A source, told from the others by a number that gives nothing of its address away
/// (which may hold a token): what a song's file being no use at one is noted by.
fn mark(url: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    hasher.finish()
}

impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Found")
            .field("source", &self.source)
            .field("source_id", &self.source_id)
            .field("codec", &self.codec)
            .field("container", &self.container)
            .field("sample_rate", &self.sample_rate)
            .field("bit_depth", &self.bit_depth)
            .field("bitrate", &self.bitrate)
            .finish_non_exhaustive()
    }
}

// ---- the list ----

/// The list in use, read by playback without touching the credential store.
static CURRENT: RwLock<Option<Arc<[UserSource]>>> = RwLock::new(None);

/// The list as last loaded or saved.
pub fn current() -> Arc<[UserSource]> {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| Arc::from([]))
}

/// Whether the saved list has been read (`load`): until then it isn't known what a
/// change to it would be made to.
pub fn loaded() -> bool {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).is_some()
}

fn set_current(list: &[UserSource]) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(list.into());
    STATE.clear();
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
}

/// How many times the list in use has been put to use (`set_current`).
static CHANGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What's asked of the sources has changed without the list changing (a jam, which
/// asks none): as `changes` sees it, the list has.
pub fn touch() {
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
}

/// Which list of sources is in use: changed whenever it's loaded or saved. A stream
/// opened for one song ahead under an older list was found by that list, and is dropped.
pub fn changes() -> u64 {
    CHANGES.load(std::sync::atomic::Ordering::Acquire)
}

/// Read the saved list and put it to use. One that's missing or damaged is an empty list.
pub fn load(data_dir: &Path) -> Vec<UserSource> {
    let list = read(data_dir);
    set_current(&list);
    list
}

/// Save the list, in the user's order, and put it to use.
pub fn save(data_dir: &Path, list: &[UserSource]) -> anyhow::Result<()> {
    store(data_dir, list)?;
    set_current(list);
    Ok(())
}

fn read(data_dir: &Path) -> Vec<UserSource> {
    let Some(bytes) = crate::vault::get(VAULT, data_dir) else { return Vec::new() };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        log::warn!("sources: the saved list can't be read, starting with none");
        Vec::new()
    })
}

/// An empty list too is saved as one (`[]`), not by deleting what was: a delete the
/// credential store failed would leave the old list there, to come back on the next start.
fn store(data_dir: &Path, list: &[UserSource]) -> anyhow::Result<()> {
    crate::vault::set(VAULT, data_dir, &serde_json::to_vec(list)?)
}

// ---- what may be fetched ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    /// This computer, the home network, a `.local` name.
    Local,
    Public,
    /// Link-local and other addresses nothing is ever fetched from.
    Never,
}

fn class_of_ip(ip: IpAddr) -> Class {
    match ip {
        // 100.64.0.0/10 too: the addresses a private network between one's own devices gives them.
        IpAddr::V4(v4) if v4.is_loopback() || v4.is_private() || (v4.octets()[0] == 100 && v4.octets()[1] & 0xc0 == 64) => Class::Local,
        IpAddr::V4(v4) if v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast() || v4.is_multicast() => Class::Never,
        IpAddr::V4(_) => Class::Public,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => class_of_ip(IpAddr::V4(v4)),
            None if v6.is_loopback() || v6.segments()[0] & 0xfe00 == 0xfc00 => Class::Local,
            None if v6.segments()[0] & 0xffc0 == 0xfe80 || v6.is_unspecified() || v6.is_multicast() => Class::Never,
            None => Class::Public,
        },
    }
}

fn class_of(url: &Url) -> Class {
    match url.host() {
        Some(url::Host::Ipv4(ip)) => class_of_ip(ip.into()),
        Some(url::Host::Ipv6(ip)) => class_of_ip(ip.into()),
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            let under = |tld: &str| name == tld || name.ends_with(&format!(".{tld}"));
            if name.is_empty() {
                Class::Never
            } else if under("localhost") || under("local") {
                Class::Local
            } else {
                Class::Public
            }
        }
        None => Class::Never,
    }
}

/// What a name's addresses make of it: local when it leads to this computer or the home
/// network and nowhere on the internet (addresses nothing is fetched from don't count,
/// and are never connected to).
fn class_of_addrs(addrs: impl IntoIterator<Item = IpAddr>) -> Class {
    let classes: Vec<Class> = addrs.into_iter().map(class_of_ip).collect();
    if classes.contains(&Class::Public) || classes.is_empty() {
        Class::Public
    } else if classes.contains(&Class::Local) {
        Class::Local
    } else {
        Class::Never
    }
}

/// `class_of`, and for an `https` name that says nothing of where it is, what it leads
/// to (`class_of_addrs`), remembered a while. Only for an address the user gave, or one
/// a local source did: what a source on the internet points at is never looked up to be
/// let in. Nor through a proxy, which looks names up itself.
async fn place(state: &State, url: &Url) -> Class {
    let class = class_of(url);
    let (Class::Public, "https", Some(url::Host::Domain(name)), false) = (class, url.scheme(), url.host(), crate::proxy::in_use()) else { return class };
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    if let Some(known) = fresh(&state.inner().places, &name) {
        return known;
    }
    let found = match tokio::time::timeout(CONNECT, tokio::net::lookup_host((name.as_str(), 0))).await {
        Ok(Ok(addrs)) => class_of_addrs(addrs.map(|a| a.ip())),
        // Not found, or not in time: the request that follows says so.
        _ => return Class::Public,
    };
    keep(&mut state.inner().places, &name, Instant::now() + REMEMBER, found);
    found
}

/// Whether `url` may be fetched for a source that's local (`from_local`) or on the
/// internet: the rule for a source's own address, for the audio it points at and for
/// every redirect on the way.
fn permitted(url: &Url, from_local: bool) -> Result<Class, Fail> {
    let class = class_of(url);
    let ok = match (url.scheme(), class) {
        (_, Class::Never) => false,
        ("http" | "https", Class::Local) => from_local,
        ("https", Class::Public) => true,
        _ => false,
    };
    if ok { Ok(class) } else { Err(Fail::Refused) }
}

/// The address a user pasted, as it's kept: without `/manifest.json` and any fragment,
/// with its query (a token can be there as well as in the path).
fn normalize(pasted: &str) -> Result<Url, AddError> {
    let s = pasted.trim();
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return Err(AddError::BadAddress);
    }
    let full = if s.contains("://") { s.to_owned() } else { format!("https://{s}") };
    let mut u = Url::parse(&full).map_err(|_| AddError::BadAddress)?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err(AddError::BadAddress);
    }
    u.set_fragment(None);
    let path = u.path().trim_end_matches('/');
    let path = path.strip_suffix("/manifest.json").unwrap_or(path).trim_end_matches('/').to_owned();
    u.set_path(&path);
    match (class_of(&u), u.scheme()) {
        (Class::Never, _) => Err(AddError::BadAddress),
        (Class::Public, "http") => Err(AddError::Insecure),
        _ => Ok(u),
    }
}

/// `{base}/{segments}`, each segment a single one whatever it holds ("/" and "?"
/// included), with the base's own query kept and `query` after it.
fn endpoint(base: &Url, segments: &[&str], query: &[(&str, &str)]) -> Result<Url, Fail> {
    let mut u = base.clone();
    u.path_segments_mut().map_err(|()| Fail::Refused)?.pop_if_empty().extend(segments);
    if !query.is_empty() {
        u.query_pairs_mut().extend_pairs(query);
    }
    Ok(u)
}

// ---- requests ----

/// Why a source gave nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fail {
    /// An address the rules above don't allow, or too many redirects.
    Refused,
    /// No connection, or no answer in time.
    Unreachable,
    /// An answer that isn't an add-on's: an error status, too much, not the JSON expected.
    Unusable,
    /// Turned away: HTTP 401 or 403.
    Declined,
    /// Not now: HTTP 429, or an error of the server's own (5xx).
    Busy,
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Fail::Refused => "the source pointed somewhere it may not",
            Fail::Unreachable => "the source didn't answer",
            Fail::Unusable => "the source's answer can't be used",
            Fail::Declined => "the source declined the request",
            Fail::Busy => "the source can't answer just now",
        })
    }
}

impl std::error::Error for Fail {}

/// Whether `e` is a source that couldn't be reached, or didn't answer in time: it may
/// another time, which isn't so of an address it may not point at.
pub fn unreachable(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Fail>() == Some(&Fail::Unreachable)
}

/// A host name as names are compared: without the dot it may end in, in small letters.
fn tidy(name: &str) -> String {
    name.trim_end_matches('.').to_ascii_lowercase()
}

/// The name of the proxy requests go by (Settings › Network), when it's given by name
/// and not by address. The client looks it up as it does every name (`Only`).
fn proxy_name() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| match crate::proxy::active().resolve()?.host()? {
        url::Host::Domain(name) => Some(tidy(name)),
        _ => None,
    })
    .as_deref()
}

/// Whether `url` is on the host the proxy is: the one name `Only` lets lead anywhere,
/// which is the proxy's to have and never a source's.
fn on_proxy(url: &Url, proxy: Option<&str>) -> bool {
    matches!(url.host(), Some(url::Host::Domain(name)) if proxy == Some(tidy(name).as_str()))
}

/// Looks names up and keeps only the addresses of one kind, so what's connected to is
/// what was checked. Not for `proxy`, the name of the proxy the requests go by: that is
/// the user's own setting, not anything a source said, and is on this computer or the
/// home network as often as not (`fetch` sees that no source is asked for at that name).
struct Only {
    kind: Class,
    proxy: Option<String>,
}

impl reqwest::dns::Resolve for Only {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let kind = self.kind;
        let any = self.proxy.as_deref() == Some(tidy(name.as_str()).as_str());
        Box::pin(async move {
            let found: Vec<SocketAddr> = if kind == Class::Public
                && !any
                && crate::proxy::dns_active()
                && let Some(r) = crate::dns::resolver()
            {
                r.lookup(name.as_str())
                    .await
                    .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?
                    .into_iter()
                    .map(|ip| SocketAddr::new(ip, 0))
                    .collect()
            } else {
                tokio::net::lookup_host((name.as_str(), 0)).await?.collect()
            };
            let addrs: Vec<SocketAddr> = found.into_iter().filter(|a| any || class_of_ip(a.ip()) == kind).collect();
            if addrs.is_empty() {
                return Err("no address a source may use".into());
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// The client for local addresses (direct) or for the internet (by the proxy setting).
/// Neither follows redirects by itself, keeps cookies or sends anything of YouTube's.
fn client(class: Class) -> Option<reqwest::Client> {
    static LOCAL: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    static PUBLIC: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    let local = class == Class::Local;
    let cell = if local { &LOCAL } else { &PUBLIC };
    cell.get_or_init(|| {
        let b = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT)
            .read_timeout(Duration::from_secs(30))
            .user_agent(concat!("ytm-rs/", env!("CARGO_PKG_VERSION")));
        let b = if local { b.no_proxy() } else { crate::proxy::apply(b) };
        // Set after `proxy::apply` so DoH doesn't replace `Only`'s address-class guard;
        // `Only` itself consults DoH for public sources when DoH is active.
        let b = b.dns_resolver(Arc::new(Only { kind: class, proxy: proxy_name().filter(|_| !local).map(str::to_owned) }));
        // Each test has a runtime of its own, which a kept connection wouldn't outlive.
        let b = if cfg!(test) { b.pool_max_idle_per_host(0) } else { b };
        b.build().ok()
    })
    .clone()
}

async fn fetch(mut url: Url, from_local: bool, headers: &HeaderMap) -> Result<reqwest::Response, Fail> {
    for _ in 0..=REDIRECTS {
        let class = permitted(&url, from_local)?;
        // A local source's own name, or one it points at, may lead home (`place`).
        let class = if from_local && class == Class::Public { place(&STATE, &url).await } else { class };
        if class == Class::Never || (class == Class::Public && on_proxy(&url, proxy_name())) {
            return Err(Fail::Refused);
        }
        let http = client(class).ok_or(Fail::Unreachable)?;
        let resp = http.get(url.clone()).headers(headers.clone()).send().await.map_err(|_| Fail::Unreachable)?;
        if !resp.status().is_redirection() {
            return Ok(resp);
        }
        let to = resp.headers().get(reqwest::header::LOCATION).and_then(|v| v.to_str().ok()).and_then(|to| url.join(to).ok());
        url = to.ok_or(Fail::Unusable)?;
    }
    Err(Fail::Refused)
}

/// GET something a source pointed at (`Found::url`), for the audio itself: the rules
/// for where a source may send the app hold at every redirect, of which three are
/// followed. `from_local` is `Found::local`. The answer's status is the caller's to check.
pub async fn get(url: &str, from_local: bool, headers: HeaderMap) -> anyhow::Result<reqwest::Response> {
    let url = Url::parse(url).map_err(|_| Fail::Refused)?;
    Ok(fetch(url, from_local, &headers).await?)
}

/// A source's JSON answer, read up to `BODY_CAP` and no further.
async fn json(url: Url, from_local: bool, wait: Duration) -> Result<Value, Fail> {
    let answer = async {
        let mut headers = HeaderMap::new();
        headers.insert(reqwest::header::ACCEPT, reqwest::header::HeaderValue::from_static("application/json"));
        let mut resp = fetch(url, from_local, &headers).await?;
        match resp.status().as_u16() {
            401 | 403 => return Err(Fail::Declined),
            429 | 500..=599 => return Err(Fail::Busy),
            _ => {}
        }
        if !resp.status().is_success() || resp.content_length().is_some_and(|n| n > BODY_CAP as u64) {
            return Err(Fail::Unusable);
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|_| Fail::Unreachable)? {
            if body.len() + chunk.len() > BODY_CAP {
                return Err(Fail::Unusable);
            }
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&body).map_err(|_| Fail::Unusable)
    };
    tokio::time::timeout(wait, answer).await.unwrap_or(Err(Fail::Unreachable))
}

// ---- what a source says ----

#[derive(Clone, Debug, PartialEq)]
struct Manifest {
    id: String,
    name: String,
    /// Whether it gives audio addresses at `/stream`: unsaid counts as yes.
    stream: bool,
    /// Its settings and their defaults, which go along with a search.
    settings: Vec<(String, String)>,
    allow_downloads: bool,
}

/// Text, or a number where text was meant.
fn text(v: &Value, key: &str) -> Option<String> {
    let s = match v.get(key)? {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

/// A positive number, written as one or as text. Zero is how sources say "unknown".
fn num(v: &Value, key: &str) -> Option<u32> {
    let n = match v.get(key)? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    (1.0..=u32::MAX as f64).contains(&n).then_some(n as u32)
}

/// Yes or no, written as true/false, 1/0 or either as text.
fn flag(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_f64()? != 0.0),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" => Some(true),
            "0" | "false" | "no" | "" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// A name a source gave, fit to show: no control characters, none that turn the text
/// around it the other way, not endless.
fn shown(s: &str, most: usize) -> String {
    let turns = |c: char| matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    s.chars().filter(|&c| !c.is_control() && !turns(c)).collect::<String>().trim().chars().take(most).collect()
}

/// A short word for a codec or container ("flac"), or nothing if it isn't one.
fn hint(s: Option<String>) -> Option<String> {
    let s = s?.to_ascii_lowercase();
    (s.len() <= 16 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))).then_some(s)
}

fn parse_manifest(v: &Value) -> Result<Manifest, AddError> {
    let id: String = text(v, "id").ok_or(AddError::NotAddOn)?.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).take(64).collect();
    let resources: Vec<String> = v
        .get("resources")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(|r| r.as_str().map(str::to_owned).or_else(|| text(r, "name"))).map(|r| r.trim().to_ascii_lowercase()).collect())
        .unwrap_or_default();
    let has = |what: &str| resources.is_empty() || resources.iter().any(|r| r == what);
    if !has("search") {
        return Err(AddError::NoSearch);
    }
    let settings = v
        .get("settings")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(|s| Some((text(s, "key")?, text(s, "default")?))).filter(|(k, _)| !matches!(k.as_str(), "q" | "title" | "artist")).take(16).collect())
        .unwrap_or_default();
    let allow_downloads = match v.get("allowDownloads") {
        None | Some(Value::Null) => true,
        Some(said) => flag(said).unwrap_or(false),
    };
    let name = Some(shown(&text(v, "name").unwrap_or_default(), 60)).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
    Ok(Manifest { id, name, stream: has("stream"), settings, allow_downloads })
}

/// The song being looked for.
struct Want<'a> {
    title: &'a str,
    artists: &'a [String],
    duration: Option<u32>,
}

/// What a search of the source at `url` for `want` is remembered by: the song as it's
/// asked for, every character of it. Not as it's compared (`norm`), which takes a title
/// of symbols alone ("+", "÷") to nothing, so that one song's hit would be another's
/// without its match being checked.
fn search_key(url: &str, want: &Want) -> String {
    format!("{url}\n{:?}\n{:?}\n{:?}", want.title, want.artists, want.duration)
}

/// The version words in a title, as whole words: "Alive" isn't live.
fn versions(title: &str) -> Vec<&'static str> {
    let plain: String = title.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let words = format!(" {} ", plain.split_whitespace().collect::<Vec<_>>().join(" "));
    VARIANTS.iter().copied().filter(|v| words.contains(&format!(" {v} "))).collect()
}

/// A title's main part, and what it adds to it in brackets and after " - " (and the
/// dashes written for it). A title that starts with brackets keeps them: "(Sittin' On)
/// the Dock of the Bay".
fn take_apart(title: &str) -> (String, Vec<String>) {
    let title = title.trim().replace(" \u{2013} ", " - ").replace(" \u{2014} ", " - ");
    let kept = if title.starts_with(['(', '[']) { title.find([')', ']']).map_or(title.len(), |i| i + 1) } else { 0 };
    let (mut main, mut added, mut inside) = (title[..kept].to_owned(), Vec::new(), None::<String>);
    for c in title[kept..].chars() {
        match (&mut inside, c) {
            (None, '(' | '[') => inside = Some(String::new()),
            (Some(text), ')' | ']') => {
                added.push(std::mem::take(text));
                inside = None;
            }
            (Some(text), c) => text.push(c),
            (None, c) => main.push(c),
        }
    }
    // A bracket never closed: the rest of the title.
    added.extend(inside);
    let mut parts = main.split(" - ").map(str::to_owned);
    let main = parts.next().unwrap_or_default();
    added.extend(parts);
    // "Title feat. Someone", written without brackets.
    let lower = main.to_ascii_lowercase();
    let cut = [" feat. ", " feat ", " ft. ", " ft ", " featuring "].iter().filter_map(|said| lower.find(said)).min();
    (cut.map_or(main.clone(), |i| main[..i].to_owned()), added)
}

/// What a title adds (`take_apart`) in small letters, a word at a time.
fn words_of(added: &str) -> Vec<String> {
    let plain: String = added.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    plain.split_whitespace().map(str::to_owned).collect()
}

/// Who an addition says is on the song too, if that's what it says: "feat. Someone",
/// "with Someone & Another". `with`: whether it says so by "with", which may as well be
/// about what's played on it ("with Orchestra").
fn guests(added: &str) -> Option<(bool, &str)> {
    let added = added.trim();
    let word = added.split(|c: char| c.is_whitespace()).next()?;
    let rest = added[word.len()..].trim();
    let with = match word.trim_end_matches('.').to_lowercase().as_str() {
        "feat" | "ft" | "featuring" => false,
        "with" => true,
        _ => return None,
    };
    (!rest.is_empty()).then_some((with, rest))
}

/// Whether what a title adds (`take_apart`) says nothing of which recording it is, so
/// one side may have it and the other not: who's featured on it, that it was remastered
/// (and when), that it's the explicit one, the album's, the single's or the original, or
/// that it came with a deluxe edition. Anything else ("Clean", "Demo", "Acapella",
/// "Reprise", "Re-Recorded", "Pt. 2", "Radio Edit", "Mono", a movement's name) has to be
/// on both sides, the same. So does "with Someone", unless the other side credits them
/// (`same_title`): "with Strings" is another recording.
fn benign(added: &str) -> bool {
    if let Some((with, _)) = guests(added) {
        return !with;
    }
    let words = words_of(added);
    let year = |w: &str| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit());
    let years = words.iter().filter(|w| year(w)).count();
    let rest = words.iter().map(String::as_str).filter(|w| !year(w)).collect::<Vec<_>>().join(" ");
    const REMASTER: &[&str] = &["remaster", "remastered", "remaster version", "remastered version", "digital remaster", "digitally remastered"];
    const SAME: &[&str] = &["explicit", "explicit version", "album version", "original", "original mix", "original version", "single version", "deluxe", "deluxe edition", "deluxe version", "bonus", "bonus track"];
    // A year goes with a remaster, and with nothing else.
    REMASTER.contains(&rest.as_str()) || (years == 0 && SAME.contains(&rest.as_str()))
}

/// `norm`, or for text that's nothing but symbols (which `norm` leaves nothing of) the
/// text itself.
fn key(s: &str) -> String {
    let plain = norm(s);
    if plain.is_empty() { format!("\0{}", s.trim().to_lowercase()) } else { plain }
}

/// One side of a comparison: a title, and who the song is by on that side (the
/// artists as YouTube Music lists them, or a source's artist line).
struct Side<'a> {
    title: &'a str,
    by: &'a [&'a str],
}

impl Side<'_> {
    /// Everyone this side credits: its artists, each whole and by the names it lists,
    /// and whoever its title says is on the song.
    fn credited(&self, added: &[String]) -> Vec<String> {
        let said = added.iter().filter_map(|text| guests(text)).map(|(_, who)| who);
        self.by.iter().copied().chain(said).flat_map(listed).collect()
    }
}

/// Whether a source's title is the wanted one: the same main part (as `norm` has it:
/// capitals, accents, punctuation, apostrophes and "&" for "and" aside, and not a letter
/// more or less), the same version words, and the same additions, less the ones that
/// say nothing of the recording (`benign`), and less a "with Someone" whose someone the
/// other side credits, as an artist or in its own title. Titles that are nothing but
/// symbols ("÷", "+") have to be written the same.
fn same_title(got: &Side, want: &Side) -> bool {
    let ((got_main, got_added), (want_main, want_added)) = (take_apart(got.title), take_apart(want.title));
    let (a, b) = (norm(&got_main), norm(&want_main));
    if a.is_empty() || b.is_empty() {
        return got.title.trim() == want.title.trim() && !got.title.trim().is_empty();
    }
    if a != b {
        return false;
    }
    let kept = |added: &[String], others: &[String]| {
        let credited = |text: &str| guests(text).is_some_and(|(_, who)| others.contains(&name(who)) || split(who).iter().all(|name| others.contains(name)));
        let mut kept: Vec<String> = added.iter().map(|text| text.trim()).filter(|text| !text.is_empty() && !benign(text) && !credited(text)).map(key).collect();
        kept.sort();
        kept
    };
    let (got_kept, want_kept) = (kept(&got_added, &want.credited(&want_added)), kept(&want_added, &got.credited(&got_added)));
    // Version words in the main part itself ("Song Live") count as they did.
    got_kept == want_kept && versions(&got_main) == versions(&want_main)
}

/// A name as names are compared: as `norm` has it, less a leading "The".
fn name(s: &str) -> String {
    let s = s.trim();
    key(s.get(..4).filter(|p| p.eq_ignore_ascii_case("the ")).map_or(s, |_| &s[4..]))
}

/// Where an artist line is joined, as lines of several artists are: at commas, "&",
/// "/", ";", "feat.", "and", "x", "with", "vs". Each as where it starts and ends in
/// the line; ones that share a space overlap. No more than the first 24: a line of
/// more names than that is nobody's credit.
fn joins(line: &str) -> Vec<(usize, usize)> {
    const WORDS: &[&str] = &[" feat. ", " feat ", " ft. ", " ft ", " featuring ", " and ", " x ", " with ", " vs. ", " vs "];
    let lower = line.to_ascii_lowercase();
    let mut out: Vec<(usize, usize)> = lower.match_indices([',', '&', '/', ';']).map(|(at, mark)| (at, at + mark.len())).collect();
    for word in WORDS {
        // (One may start at the space another ends with: "Lil Nas X x Someone".)
        let mut from = 0;
        while let Some(at) = lower[from..].find(word).map(|at| from + at) {
            out.push((at, at + word.len()));
            from = at + 1;
        }
    }
    out.sort();
    out.truncate(24);
    out
}

/// The names an artist line lists, one by one: what's between its `joins`.
fn split(line: &str) -> Vec<String> {
    let (mut out, mut from) = (Vec::new(), 0);
    for (start, end) in joins(line).into_iter().chain([(line.len(), line.len())]) {
        if start >= from {
            out.push(&line[from..start]);
        }
        from = from.max(end);
    }
    out.into_iter().filter(|part| !part.trim().is_empty()).map(name).collect()
}

/// Every name a source's artist line may be crediting: the line as it is, and each
/// stretch of it from one of its `joins` (or its start) to another (or its end), with
/// whatever joins are between left in. A name may have any of them in it ("Earth, Wind
/// & Fire", "Tyler, The Creator", "Lil Nas X" before an "&"), and the line doesn't say
/// which of its commas are whose; but a name never starts or ends partway through a
/// word of the line.
fn listed(line: &str) -> Vec<String> {
    let joins = joins(line);
    let starts: Vec<usize> = std::iter::once(0).chain(joins.iter().map(|(_, end)| *end)).collect();
    let ends: Vec<usize> = joins.iter().map(|(start, _)| *start).chain([line.len()]).collect();
    let stretches = starts.iter().flat_map(|from| ends.iter().filter(move |to| *to > from).map(move |to| &line[*from..*to]));
    let mut out: Vec<String> = std::iter::once(name(line)).chain(stretches.filter(|s| !s.trim().is_empty()).map(name)).collect();
    out.sort();
    out.dedup();
    out
}

/// Whether a source's artist line credits this artist, as YouTube Music names them: the
/// line is that name, or has it among others (`listed`; who else it has doesn't
/// matter). By the whole name, give or take "The": never by a name that only holds it
/// ("Queen" isn't "The Queen Tribute Band"), and never by a part of the wanted name,
/// which is one artist's however it's written ("Earth" isn't "Earth, Wind & Fire", nor
/// "Tyler" "Tyler, The Creator").
fn same_artist(got: &str, want: &str) -> bool {
    listed(got).contains(&name(want))
}

/// The shortest a track may be when it's the source alone that says how long the song
/// is: a preview isn't the song.
const SHORTEST: u32 = 60;

/// Whether a source's track is the song, and how near its length is (higher is
/// nearer). No rather than maybe: the title (`same_title`), one of its artists
/// (`same_artist`) and the length to 3 s. Where only one side says how long it is, the
/// artist has to be the same outright, not one among others, and a length the source
/// gives has to be a song's (`SHORTEST`); the file is then held to whichever length there
/// is (`Found::duration`). Where neither does, no.
fn accepts(want: &Want, title: &str, artist: &str, duration: Option<u32>) -> Option<u32> {
    let by: Vec<&str> = want.artists.iter().map(String::as_str).collect();
    if !same_title(&Side { title, by: &[artist] }, &Side { title: want.title, by: &by }) {
        return None;
    }
    if !want.artists.iter().any(|a| same_artist(artist, a)) {
        return None;
    }
    match (want.duration, duration) {
        (Some(a), Some(b)) => (a.abs_diff(b) <= 3).then(|| 3 - a.abs_diff(b)),
        (None, None) => None,
        (None, Some(b)) if b < SHORTEST => None,
        _ => {
            let got = norm(artist);
            let same = want.artists.iter().any(|a| norm(a) == got) || norm(&want.artists.join(", ")) == got;
            same.then_some(0)
        }
    }
}

/// The track a search found for the song.
#[derive(Clone, Debug, PartialEq)]
struct Hit {
    id: String,
    /// The audio's address, when the search gave it outright.
    inline: Option<String>,
    format: Option<String>,
    /// How long the source says it runs (seconds).
    duration: Option<u32>,
}

/// The best of a search's tracks that is the song, the source's order deciding ties.
fn parse_search(v: &Value, want: &Want) -> Option<Hit> {
    let mut best: Option<(u32, Hit)> = None;
    for t in v.get("tracks")?.as_array()?.iter().take(50) {
        let (Some(id), Some(title)) = (text(t, "id"), text(t, "title")) else { continue };
        let duration = num(t, "duration");
        let Some(fit) = accepts(want, &title, &text(t, "artist").unwrap_or_default(), duration) else { continue };
        if best.as_ref().is_none_or(|(b, _)| fit > *b) {
            best = Some((fit, Hit { id, inline: text(t, "streamURL"), format: hint(text(t, "format")), duration }));
        }
    }
    best.map(|(_, hit)| hit)
}

/// Where a track's audio is, and what the source says about it.
#[derive(Clone, PartialEq)]
struct Audio {
    url: String,
    codec: Option<String>,
    container: Option<String>,
    sample_rate: Option<u32>,
    bit_depth: Option<u32>,
    bitrate: Option<u32>,
    expires: Option<SystemTime>,
}

/// An audio address a source gave, if it's one the app may fetch.
fn audio_url(s: &str, from_local: bool) -> Option<String> {
    let u = Url::parse(s.trim()).ok()?;
    permitted(&u, from_local).ok()?;
    Some(u.into())
}

/// A `/stream` answer, unless it's something that can't be played as a plain file:
/// encrypted, a playlist of segments, an error, or no address.
fn parse_stream(v: &Value, from_local: bool) -> Option<Audio> {
    let encrypted = match v.get("encrypted") {
        None | Some(Value::Null) => false,
        Some(said) => flag(said) != Some(false),
    };
    let plain = text(v, "manifest").is_none_or(|m| m.eq_ignore_ascii_case("none"));
    if encrypted || !plain || text(v, "error").is_some() {
        return None;
    }
    let format = hint(text(v, "format"));
    // Seconds since 1970; some write milliseconds.
    let expires = v.get("expiresAt").and_then(|e| e.as_f64().or_else(|| e.as_str()?.trim().parse().ok())).filter(|e| e.is_finite() && *e >= 1.0).map(|e| if e > 1e11 { e / 1000.0 } else { e });
    Some(Audio {
        url: audio_url(&text(v, "url")?, from_local)?,
        codec: hint(text(v, "codec")).or_else(|| format.clone()),
        container: hint(text(v, "container")).or(format),
        sample_rate: num(v, "sampleRate"),
        bit_depth: num(v, "bitDepth"),
        bitrate: num(v, "bitrate"),
        expires: expires.and_then(|e| SystemTime::UNIX_EPOCH.checked_add(Duration::try_from_secs_f64(e).ok()?)),
    })
}

// ---- asking ----

/// What's remembered between songs. Nothing of it is saved.
#[derive(Default)]
struct State {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// By source address; each with when it stops counting.
    manifests: HashMap<String, (Instant, Manifest)>,
    /// By source and song: the track found, or that there was none.
    searches: HashMap<String, (Instant, Option<Hit>)>,
    /// By source and track.
    streams: HashMap<String, (Instant, Audio)>,
    /// Sources that couldn't be reached, or declined, and until when they're skipped.
    cooling: HashMap<String, Instant>,
    /// The ones of those that declined: not for a download to wait out.
    turned_away: HashMap<String, Instant>,
    /// For downloads alone, by source: until when one that asked for time (`REST`, or
    /// what its server said) is left be.
    resting: HashMap<String, Instant>,
    /// By source: how many downloads running found it unavailable, and when the last did.
    strikes: HashMap<String, (u32, Instant)>,
    /// By source: until when downloads don't wait for it (`GIVEN_UP`).
    given_up: HashMap<String, Instant>,
    /// By source and song: a failure there that the log has had already (`first_said`).
    said: HashMap<String, (Instant, ())>,
    /// By name: where an `https` name leads (`place`).
    places: HashMap<String, (Instant, Class)>,
}

static STATE: LazyLock<Arc<State>> = LazyLock::new(Arc::default);

impl State {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn clear(&self) {
        *self.inner() = Inner::default();
    }

    fn cooling(&self, s: &UserSource) -> bool {
        self.inner().cooling.get(&s.url).is_some_and(|until| *until > Instant::now())
    }

    fn cool_off(&self, s: &UserSource) {
        self.cool_off_at(&s.url, &s.name);
    }

    /// `cool_off`, by a source's address and name.
    fn cool_off_at(&self, url: &str, name: &str) {
        log::info!("source {name}: can't be reached, left out for a minute");
        self.inner().cooling.insert(url.to_owned(), Instant::now() + COOL_OFF);
    }

    /// A source that turns the app away isn't asked again for every song.
    fn declined(&self, s: &UserSource) {
        log::info!("source {}: declined the request, left out for ten minutes", s.name);
        let mut inner = self.inner();
        inner.cooling.insert(s.url.clone(), Instant::now() + DECLINED_FOR);
        inner.turned_away.insert(s.url.clone(), Instant::now() + DECLINED_FOR);
    }

    /// Whether downloads are leaving the source at `url` be for now (`rest`).
    fn resting(&self, url: &str) -> bool {
        self.inner().resting.get(url).is_some_and(|until| *until > Instant::now())
    }

    /// Downloads leave the source at `url` be for `wait`; playing from it goes on.
    fn rest(&self, url: &str, wait: Duration) {
        self.inner().resting.insert(url.to_owned(), Instant::now() + wait.min(WAITED));
    }

    /// A download found the source at `url` unavailable, at its second go, which it
    /// `started` on then. Two running, and downloads stop waiting for it for ten
    /// minutes. One that started before the last was counted ran into the same trouble
    /// that one did (songs download several at once), and isn't counted again.
    fn struck(&self, url: &str, name: &str, started: Instant) {
        let mut inner = self.inner();
        let now = Instant::now();
        let (songs, last) = inner.strikes.entry(url.to_owned()).or_insert((0, started));
        if *songs > 0 && started <= *last {
            return;
        }
        (*songs, *last) = (*songs + 1, now);
        if *songs >= 2 {
            log::info!("source {name}: unavailable for two downloads running, not waited for for ten minutes");
            inner.given_up.insert(url.to_owned(), Instant::now() + GIVEN_UP);
        }
    }

    /// A download got what it asked of the source at `url`: it's waited for again.
    fn answered(&self, url: &str) {
        let mut inner = self.inner();
        inner.strikes.remove(url);
        inner.given_up.remove(url);
    }

    /// Until when a download does well to wait before asking the sources of `list` that
    /// `skip` doesn't leave out: the latest that one of them is left out for a while
    /// (not one that declined) or left be, `WAITED` at most. `None`: there's nothing to
    /// wait for, or only sources that downloads have stopped waiting for.
    fn back_at(&self, list: &[UserSource], skip: &dyn Fn(u64) -> bool) -> Option<Instant> {
        let (inner, now) = (self.inner(), Instant::now());
        let later = |map: &HashMap<String, Instant>, url: &str| map.get(url).copied().filter(|until| *until > now);
        list.iter()
            .filter(|s| s.enabled && s.allow_downloads && !skip(mark(&s.url)) && later(&inner.given_up, &s.url).is_none())
            .filter_map(|s| later(&inner.cooling, &s.url).filter(|_| later(&inner.turned_away, &s.url).is_none()).max(later(&inner.resting, &s.url)))
            .max()
            .map(|until| until.min(now + WAITED))
    }

    /// The names of the sources of `list` a download isn't asking just now, though it
    /// would: left out, left be, or turned away.
    fn out(&self, list: &[UserSource], skip: &dyn Fn(u64) -> bool) -> Vec<String> {
        list.iter().filter(|s| s.enabled && s.allow_downloads && !skip(mark(&s.url)) && (self.cooling(s) || self.resting(&s.url))).map(|s| s.name.clone()).collect()
    }

    /// Whether this is the first time lately that `s` is said to have failed at the
    /// song `title`: said once, not for its prefetch, its play and its handoff each.
    fn first_said(&self, s: &UserSource, title: &str) -> bool {
        let key = format!("{}\n{}", s.url, norm(title));
        let mut inner = self.inner();
        let first = fresh(&inner.said, &key).is_none();
        if first {
            keep(&mut inner.said, &key, Instant::now() + REMEMBER, ());
        }
        first
    }
}

/// What's kept under `key`, if it still counts.
fn fresh<T: Clone>(map: &HashMap<String, (Instant, T)>, key: &str) -> Option<T> {
    map.get(key).filter(|(until, _)| *until > Instant::now()).map(|(_, v)| v.clone())
}

/// Keep `value` under `key` until `until`, and drop what no longer counts.
fn keep<T>(map: &mut HashMap<String, (Instant, T)>, key: &str, until: Instant, value: T) {
    let now = Instant::now();
    map.retain(|_, (until, _)| *until > now);
    map.insert(key.to_owned(), (until, value));
}

async fn manifest(state: &State, base: &Url, local: bool, wait: Duration) -> Result<Manifest, Fail> {
    if let Some(m) = fresh(&state.inner().manifests, base.as_str()) {
        return Ok(m);
    }
    let v = json(endpoint(base, &["manifest.json"], &[])?, local, wait).await?;
    let m = parse_manifest(&v).map_err(|_| Fail::Unusable)?;
    keep(&mut state.inner().manifests, base.as_str(), Instant::now() + REMEMBER, m.clone());
    Ok(m)
}

/// One search of a source, as every one is made: the title and the artist, and the
/// source's own settings at what it says they default to.
async fn search(base: &Url, local: bool, m: &Manifest, title: &str, artist: &str, wait: Duration) -> Result<Value, Fail> {
    let q = format!("{title} {artist}");
    let mut query = vec![("q", q.trim()), ("title", title), ("artist", artist)];
    query.extend(m.settings.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    json(endpoint(base, &["search"], &query)?, local, wait).await
}

/// Ask one source for the song.
async fn ask(state: &State, s: &UserSource, want: &Want<'_>, purpose: Purpose, id: Option<&str>) -> Result<Option<Found>, Fail> {
    let base = Url::parse(&s.url).map_err(|_| Fail::Refused)?;
    permitted(&base, true)?;
    let local = match place(state, &base).await {
        Class::Never => return Err(Fail::Refused),
        class => class == Class::Local,
    };
    let m = manifest(state, &base, local, REQUEST).await?;
    if purpose == Purpose::Download && !m.allow_downloads {
        return Ok(None);
    }
    let artist = want.artists.first().map_or("", String::as_str);
    let search_key = search_key(&s.url, want);
    // Twice at most: an address that came with a search, and has since run out, means searching again.
    for _ in 0..2 {
        let remembered = fresh(&state.inner().searches, &search_key);
        let asked = remembered.is_none();
        let hit = match remembered {
            Some(hit) => hit,
            None => {
                let v = search(&base, local, &m, want.title, artist, REQUEST).await?;
                let hit = parse_search(&v, want);
                if hit.is_none() {
                    log::info!("source {}: no match for {}", s.name, id.unwrap_or("the song"));
                }
                keep(&mut state.inner().searches, &search_key, Instant::now() + REMEMBER, hit.clone());
                hit
            }
        };
        let Some(hit) = hit else { return Ok(None) };
        let stream_key = format!("{}\n{}", s.url, hit.id);
        let remembered = fresh(&state.inner().streams, &stream_key);
        let audio = match (remembered, &hit.inline) {
            (Some(audio), _) => audio,
            (None, Some(url)) if asked => {
                let Some(url) = audio_url(url, local) else { return Ok(None) };
                Audio { url, codec: hit.format.clone(), container: hit.format.clone(), sample_rate: None, bit_depth: None, bitrate: None, expires: None }
            }
            (None, Some(_)) => {
                state.inner().searches.remove(&search_key);
                continue;
            }
            // "." and ".." wouldn't stay a segment of their own.
            (None, None) if !m.stream || matches!(hit.id.as_str(), "." | "..") => return Ok(None),
            (None, None) => {
                let v = json(endpoint(&base, &["stream", &hit.id], &[])?, local, REQUEST).await?;
                let Some(mut audio) = parse_stream(&v, local) else { return Ok(None) };
                audio.codec = audio.codec.or_else(|| hit.format.clone());
                audio.container = audio.container.or_else(|| hit.format.clone());
                audio
            }
        };
        let left = audio.expires.map_or(STREAM_FOR, |at| at.duration_since(SystemTime::now()).unwrap_or_default().min(STREAM_FOR));
        if !left.is_zero() {
            keep(&mut state.inner().streams, &stream_key, Instant::now() + left, audio.clone());
        }
        return Ok(Some(Found {
            source: s.name.clone(),
            source_id: s.id.clone(),
            url: audio.url,
            local,
            duration: hit.duration,
            codec: audio.codec,
            container: audio.container,
            sample_rate: audio.sample_rate,
            bit_depth: audio.bit_depth,
            bitrate: audio.bitrate,
            keys: (search_key, stream_key),
            base: s.url.clone(),
        }));
    }
    Ok(None)
}

/// A download's go at the sources (`find_in`): when it started on it, and the sources
/// (by `mark`) that couldn't answer it, or give it the file, once already; one that
/// couldn't answer it a second time is there twice, and the download is through with it.
pub struct Go<'a> {
    pub started: Instant,
    pub again: &'a Mutex<Vec<u64>>,
}

/// `go`: a download's asking. A source that can't answer just now (it can't be
/// reached, or says so) is left be for `REST` and no more the first time, for the
/// download to ask it once more; the second time it's left out as a play leaves it,
/// and counted against it (`State::struck`).
async fn find_in(state: &State, list: &[UserSource], want: &Want<'_>, purpose: Purpose, skip: &(dyn Fn(u64) -> bool + Sync), id: Option<&str>, go: Option<&Go<'_>>) -> Option<Found> {
    // The source being asked when time runs out is one that didn't answer.
    let asking = Mutex::new(None);
    let saving = go.is_some();
    // `s` couldn't be reached, or (`busy`) said it can't answer just now.
    let not_now = |s: &UserSource, busy: bool| {
        let Some(go) = go else {
            if !busy {
                state.cool_off(s);
            }
            return;
        };
        let mut again = go.again.lock().unwrap_or_else(|e| e.into_inner());
        if !again.contains(&mark(&s.url)) {
            again.push(mark(&s.url));
            return state.rest(&s.url, REST);
        }
        again.push(mark(&s.url));
        if busy { state.rest(&s.url, REST) } else { state.cool_off(s) }
        state.struck(&s.url, &s.name, go.started);
    };
    let all = async {
        for s in list.iter().filter(|s| s.enabled && (purpose == Purpose::Play || s.allow_downloads)) {
            if skip(mark(&s.url)) || state.cooling(s) || (saving && state.resting(&s.url)) {
                continue;
            }
            *asking.lock().unwrap() = Some(s);
            match ask(state, s, want, purpose, id).await {
                Ok(Some(found)) => return Some(found),
                Ok(None) if saving => state.answered(&s.url),
                Ok(None) => {}
                Err(Fail::Unreachable) => not_now(s, false),
                // A download asks once more in a while; a play goes on to the next.
                Err(Fail::Busy) if saving => not_now(s, true),
                Err(Fail::Declined) => state.declined(s),
                Err(_) if state.first_said(s, want.title) => log::info!("source {}: its answer can't be used", s.name),
                Err(_) => {}
            }
            *asking.lock().unwrap() = None;
        }
        None
    };
    match tokio::time::timeout(BUDGET, all).await {
        Ok(found) => found,
        Err(_) => {
            if let Some(s) = asking.lock().unwrap().take() {
                not_now(s, false);
            }
            None
        }
    }
}

/// The song's audio at the first of the user's sources that has it, in their order, or
/// `None` (within six seconds) when none does: a source that fails is passed over, with
/// a line in the log. `Purpose::Download` leaves out sources that don't allow saving.
/// With no sources nothing is asked or read. Dropping the future stops the asking.
/// `skip` leaves sources out (by `Found::mark`): what's asked is the next in line, for
/// a song whose file at an earlier one was no use. `id` is what the log calls the song
/// (its video id), never its title.
pub async fn find_but(title: &str, artists: &[String], duration_secs: Option<u32>, purpose: Purpose, skip: impl Fn(u64) -> bool + Sync, id: Option<&str>) -> Option<Found> {
    let list = CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone().filter(|l| !l.is_empty())?;
    find_in(&STATE, &list, &Want { title, artists, duration: duration_secs }, purpose, &skip, id, None).await
}

/// How many sources a song would still be asked of for playing (`find_but`): the ones
/// switched on that `skip` doesn't leave out and that aren't being left out for a while.
pub fn left(skip: impl Fn(u64) -> bool) -> usize {
    let list = CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone();
    list.map_or(0, |list| left_in(&STATE, &list, skip))
}

fn left_in(state: &State, list: &[UserSource], skip: impl Fn(u64) -> bool) -> usize {
    list.iter().filter(|s| s.enabled && !skip(mark(&s.url)) && !state.cooling(s)).count()
}

/// `left` among sources of a test's own.
#[cfg(test)]
pub fn left_among(list: &[UserSource], skip: impl Fn(u64) -> bool) -> usize {
    left_in(&State::default(), list, skip)
}

/// `find_but` among sources of a test's own, apart from the list in use and what's remembered.
#[cfg(test)]
pub async fn find_among(list: &[UserSource], song: &Song) -> Option<Found> {
    find_among_but(list, song, |_| false).await
}

/// `find_among`, less the sources `skip` leaves out.
#[cfg(test)]
pub async fn find_among_but(list: &[UserSource], song: &Song, skip: impl Fn(u64) -> bool + Sync) -> Option<Found> {
    find_among_for(list, song, Purpose::Play, skip).await
}

/// `find_among_but`, for a play or for a download.
#[cfg(test)]
pub async fn find_among_for(list: &[UserSource], song: &Song, purpose: Purpose, skip: impl Fn(u64) -> bool + Sync) -> Option<Found> {
    find_in(&State::default(), list, &Want { title: &song.title, artists: &song.artists, duration: song.duration }, purpose, &skip, None, None).await
}

/// The user's sources as a download asks them. A play passes over a source that can't
/// answer just now, and YouTube's audio plays; a download would then keep YouTube's
/// file for good, so it waits a little for the source instead (`wait_out`, `rest`),
/// unless that's gone on for two downloads running (`failed`).
pub struct ForDownload {
    state: Arc<State>,
    /// The sources it may ask, read again each time it asks or waits: one removed or
    /// switched off meanwhile, or downloads from sources switched off, isn't asked again.
    list: Box<dyn Fn() -> Arc<[UserSource]> + Send + Sync>,
}

/// The sources switched on, for a download: the list in use whenever it's asked
/// (`current`), none once downloads don't come from sources (`downloads`).
pub fn for_download() -> ForDownload {
    ForDownload { state: STATE.clone(), list: Box::new(|| if downloads() { current() } else { Arc::from([]) }) }
}

impl ForDownload {
    /// Sources of a test's own, apart from the list in use and what's remembered.
    #[cfg(test)]
    pub fn among(list: &[UserSource]) -> Self {
        let list: Arc<[UserSource]> = list.into();
        Self::changing(move || list.clone())
    }

    /// `among`, with a list that may change as it goes, for tests.
    #[cfg(test)]
    pub fn changing(list: impl Fn() -> Arc<[UserSource]> + Send + Sync + 'static) -> Self {
        Self { state: Arc::default(), list: Box::new(list) }
    }

    /// `find_but`, for a download, at this `go` of it.
    /// Each source is looked up in the list as it is just before it's asked: one removed
    /// or switched off while others were being asked isn't.
    pub async fn find(&self, song: &Song, skip: impl Fn(u64) -> bool + Sync, id: Option<&str>, go: &Go<'_>) -> Option<Found> {
        let gone = |m| !(self.list)().iter().any(|s| mark(&s.url) == m && s.enabled && s.allow_downloads);
        find_in(&self.state, &(self.list)(), &Want { title: &song.title, artists: &song.artists, duration: song.duration }, Purpose::Download, &|m| skip(m) || gone(m), id, Some(go)).await
    }

    /// Wait for the sources `skip` doesn't leave out that are left out for a while or
    /// left be to be asked again: a minute at most, and not at all for one that
    /// declined or that downloads have stopped waiting for. Dropped, it stops waiting.
    pub async fn wait_out(&self, skip: &(dyn Fn(u64) -> bool + Sync)) {
        if let Some(until) = self.state.back_at(&(self.list)(), skip) {
            tokio::time::sleep(until.saturating_duration_since(Instant::now())).await;
        }
    }

    /// Whether `wait_out` would wait.
    pub fn due_back(&self, skip: &(dyn Fn(u64) -> bool + Sync)) -> bool {
        self.state.back_at(&(self.list)(), skip).is_some()
    }

    /// The source `found` came from couldn't give the song's file just now: downloads
    /// leave it be for `wait` (a minute at most), then ask again.
    pub fn rest(&self, found: &Found, wait: Duration) {
        self.state.rest(&found.base, wait);
    }

    /// A song couldn't be had from `found`'s source, asked twice, the second time from
    /// `started`, though it may be another time.
    pub fn failed(&self, found: &Found, started: Instant) {
        self.state.struck(&found.base, &found.source, started);
    }

    /// The song was downloaded from `found`'s source.
    pub fn worked(&self, found: &Found) {
        self.state.answered(&found.base);
    }

    /// `forget`, here.
    pub fn forget(&self, found: &Found) {
        forget_in(&self.state, found);
    }

    /// `cool_off`, here.
    pub fn cool_off(&self, found: &Found) {
        cool_off_in(&self.state, found);
    }

    /// The names of the sources a download would ask and can't just now.
    pub fn unavailable(&self, skip: &(dyn Fn(u64) -> bool + Sync)) -> Vec<String> {
        self.state.out(&(self.list)(), skip)
    }

    /// Whether `found`'s source is being left out for a while, for tests.
    #[cfg(test)]
    pub fn left_out(&self, found: &Found) -> bool {
        self.state.inner().cooling.get(&found.base).is_some_and(|until| *until > Instant::now())
    }

    /// Whether downloads have stopped waiting for `found`'s source, for tests.
    #[cfg(test)]
    pub fn given_up(&self, found: &Found) -> bool {
        self.given_up_on(&found.base)
    }

    /// `given_up`, of the source at `url`.
    #[cfg(test)]
    pub fn given_up_on(&self, url: &str) -> bool {
        self.state.inner().given_up.get(url).is_some_and(|until| *until > Instant::now())
    }
}

/// Forget where a song's audio was (after a 403, or when it ran out), so the next
/// `find_but` asks its source again.
pub fn forget(found: &Found) {
    forget_in(&STATE, found);
}

fn forget_in(state: &State, found: &Found) {
    let mut inner = state.inner();
    inner.searches.remove(&found.keys.0);
    inner.streams.remove(&found.keys.1);
}

/// Leave the source `found` came from out for a minute, as one that didn't answer is:
/// the server its file is on couldn't be reached, or went quiet, and the next song's
/// file would be asked of it too. (A file refused, or not the song, is that song's
/// matter alone.)
pub fn cool_off(found: &Found) {
    cool_off_in(&STATE, found);
}

fn cool_off_in(state: &State, found: &Found) {
    state.cool_off_at(&found.base, &found.source);
}

/// Whether the source `found` came from is being left out (`cool_off`), for other
/// modules' tests.
#[cfg(test)]
pub fn left_out(found: &Found) -> bool {
    STATE.inner().cooling.get(&found.base).is_some_and(|until| *until > Instant::now())
}

/// Check an address the user pasted, by asking it for its manifest: the source to add
/// to the list (switched on), or why it can't be one.
pub async fn check(pasted: &str) -> Result<UserSource, AddError> {
    check_in(&STATE, pasted).await
}

async fn check_in(state: &State, pasted: &str) -> Result<UserSource, AddError> {
    let base = normalize(pasted)?;
    let local = match place(state, &base).await {
        Class::Never => return Err(AddError::BadAddress),
        class => class == Class::Local,
    };
    state.inner().manifests.remove(base.as_str());
    // Not now (429, 5xx) is said as not reached: it may answer another time.
    let why = |why| match why {
        Fail::Unreachable | Fail::Busy => AddError::Unreachable,
        Fail::Declined => AddError::Declined,
        Fail::Refused | Fail::Unusable => AddError::NotAddOn,
    };
    let until = Instant::now() + ADDING;
    let v = json(endpoint(&base, &["manifest.json"], &[]).map_err(|_| AddError::BadAddress)?, local, ADDING).await.map_err(why)?;
    let m = parse_manifest(&v)?;
    // One that describes itself and then answers no search would leave every song to
    // YouTube without a word: it's tried with one, in the time that's left of the wait.
    let v = search(&base, local, &m, TRIAL.0, TRIAL.1, until.saturating_duration_since(Instant::now())).await.map_err(why)?;
    if !v.get("tracks").is_some_and(Value::is_array) {
        return Err(AddError::NotAddOn);
    }
    keep(&mut state.inner().manifests, base.as_str(), Instant::now() + REMEMBER, m.clone());
    Ok(UserSource { url: base.into(), name: m.name, id: m.id, enabled: true, allow_downloads: m.allow_downloads })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    enum Reply {
        Json(String),
        /// A status and what's said with it, which isn't an add-on's answer.
        Said(u16, &'static str),
        Status(u16),
        Redirect(String),
        /// More than the app reads, with no length given.
        Endless,
        /// Takes the request and never answers.
        Hang,
    }

    /// An add-on on 127.0.0.1, which notes every request it's sent.
    struct Mock {
        addr: SocketAddr,
        seen: Arc<Mutex<Vec<String>>>,
    }

    impl Mock {
        fn start(route: impl Fn(&str) -> Reply + Send + 'static) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let seen: Arc<Mutex<Vec<String>>> = Arc::default();
            let log = seen.clone();
            std::thread::spawn(move || {
                let mut held = Vec::new();
                for conn in listener.incoming() {
                    let Ok(mut conn) = conn else { continue };
                    let (mut head, mut byte) = (Vec::new(), [0u8]);
                    while !head.ends_with(b"\r\n\r\n") && conn.read(&mut byte).unwrap_or(0) == 1 {
                        head.push(byte[0]);
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let target = head.split_whitespace().nth(1).unwrap_or_default().to_owned();
                    if target.is_empty() {
                        continue;
                    }
                    log.lock().unwrap().push(head);
                    let _ = match route(&target) {
                        Reply::Json(body) => conn.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()),
                        Reply::Said(code, body) => conn.write_all(format!("HTTP/1.1 {code} Said\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()),
                        Reply::Status(code) => conn.write_all(format!("HTTP/1.1 {code} No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()),
                        Reply::Redirect(to) => conn.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()),
                        Reply::Endless => conn.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").and_then(|()| conn.write_all(&vec![b' '; BODY_CAP + (1 << 20)])),
                        Reply::Hang => {
                            held.push(conn);
                            Ok(())
                        }
                    };
                }
            });
            Mock { addr, seen }
        }

        /// What was asked for, in order: each request's path and query.
        fn targets(&self) -> Vec<String> {
            self.seen.lock().unwrap().iter().map(|head| head.split_whitespace().nth(1).unwrap_or_default().to_owned()).collect()
        }

        fn source(&self, path: &str) -> UserSource {
            UserSource { url: format!("http://{}/{path}", self.addr), name: format!("Mock {path}"), id: "mock".into(), enabled: true, allow_downloads: true }
        }
    }

    const MANIFEST: &str = r#"{"id":"mock","name":"Mock","version":"1","resources":["search","stream"],"settings":[{"key":"quality","default":"lossless","options":[{"value":"lossless","label":"Lossless"}]}],"allowDownloads":1}"#;
    const TRACKS: &str = r#"{"tracks":[{"id":"a/b?c","title":"Blue Monday","artist":"New Order","album":"Substance","duration":"448","format":"FLAC"}]}"#;
    const STREAM: &str = r#"{"url":"https://example.com/audio/secret-token.flac","codec":"flac","container":"flac","manifest":"none","encrypted":false,"sampleRate":"44100","bitDepth":16,"bitrate":0,"expiresAt":0,"error":""}"#;

    /// An add-on that answers as one should, with these tracks and this `/stream` answer.
    fn addon(manifest: &'static str, tracks: &'static str, stream: &'static str) -> Mock {
        Mock::start(move |target| match target {
            t if t.contains("/manifest.json") => Reply::Json(manifest.into()),
            t if t.contains("/search") => Reply::Json(tracks.into()),
            t if t.contains("/stream/") => Reply::Json(stream.into()),
            _ => Reply::Status(404),
        })
    }

    fn artists(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    async fn blue_monday(state: &State, list: &[UserSource], purpose: Purpose) -> Option<Found> {
        let by = artists(&["New Order"]);
        find_in(state, list, &Want { title: "Blue Monday", artists: &by, duration: Some(447) }, purpose, &|_| false, None, None).await
    }

    /// An address nothing listens at.
    fn nowhere() -> SocketAddr {
        std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()
    }

    /// Songs whose titles are symbols alone, which compare as nothing, are searched for
    /// apart: a hit remembered for "+" isn't taken for "÷" unchecked.
    #[test]
    fn songs_of_symbols_alone_are_remembered_apart() {
        let artists = ["Ed Sheeran".to_owned()];
        let want = |title| Want { title, artists: &artists, duration: Some(240) };
        assert_eq!(norm("+"), norm("÷"), "the titles compare the same");
        assert_ne!(search_key("http://127.0.0.1/", &want("+")), search_key("http://127.0.0.1/", &want("÷")));
        // Nor do artists run together.
        let (two, one) = (["A".to_owned(), "B".to_owned()], ["A, B".to_owned()]);
        let by = |artists| search_key("u", &Want { title: "T", artists, duration: None });
        assert_ne!(by(&two[..]), by(&one[..]));
        assert_eq!(search_key("u", &want("+")), search_key("u", &want("+")));
    }

    #[test]
    fn pasted_addresses_are_normalized() {
        let kept = |s: &str| normalize(s).map(String::from);
        assert_eq!(kept(" https://example.com/t0ken/abc/manifest.json?key=s3cret#top ").unwrap(), "https://example.com/t0ken/abc?key=s3cret");
        assert_eq!(kept("https://example.com/t0ken/").unwrap(), "https://example.com/t0ken");
        assert_eq!(kept("example.com/manifest.json").unwrap(), "https://example.com/");
        assert_eq!(kept("http://127.0.0.1:8080/manifest.json").unwrap(), "http://127.0.0.1:8080/");
        for local in ["http://localhost:9000/x", "http://192.168.1.5/a", "http://10.1.2.3", "http://172.16.0.9", "http://nas.local/a", "http://[fd00::1]/a", "http://[::1]:9/"] {
            assert!(kept(local).is_ok(), "{local}");
        }
        assert_eq!(kept("http://example.com/x"), Err(AddError::Insecure));
        assert_eq!(kept("http://172.32.0.1/x"), Err(AddError::Insecure));
        for bad in ["", "not an address", "ftp://example.com/x", "file:///C:/x", "http://169.254.1.1/x", "https://169.254.1.1/x", "http://[fe80::1]/", "https://0.0.0.0/", "https://"] {
            assert_eq!(kept(bad), Err(AddError::BadAddress), "{bad}");
        }
    }

    #[test]
    fn endpoints_keep_the_token_and_the_query() {
        let base = normalize("https://example.com/t0ken/manifest.json?key=s3cret").unwrap();
        assert_eq!(endpoint(&base, &["manifest.json"], &[]).unwrap().as_str(), "https://example.com/t0ken/manifest.json?key=s3cret");
        // An id is one segment, whatever is in it.
        assert_eq!(endpoint(&base, &["stream", "a/b?c #d%"], &[]).unwrap().as_str(), "https://example.com/t0ken/stream/a%2Fb%3Fc%20%23d%25?key=s3cret");
        assert_eq!(endpoint(&base, &["search"], &[("q", "a b&c")]).unwrap().as_str(), "https://example.com/t0ken/search?key=s3cret&q=a+b%26c");
        let bare = normalize("http://127.0.0.1:8080").unwrap();
        assert_eq!(endpoint(&bare, &["search"], &[("q", "x")]).unwrap().as_str(), "http://127.0.0.1:8080/search?q=x");
    }

    #[test]
    fn where_a_source_may_send_the_app() {
        let may = |url: &str, from_local: bool| permitted(&Url::parse(url).unwrap(), from_local);
        assert_eq!(may("https://example.com/a.flac", false), Ok(Class::Public));
        assert_eq!(may("https://example.com/a.flac", true), Ok(Class::Public));
        assert_eq!(may("http://192.168.1.5/a.flac", true), Ok(Class::Local));
        assert_eq!(may("https://nas.local/a.flac", true), Ok(Class::Local));
        // Plain http is for local addresses only, whoever asks.
        assert_eq!(may("http://example.com/a.flac", false), Err(Fail::Refused));
        assert_eq!(may("http://example.com/a.flac", true), Err(Fail::Refused));
        // A source on the internet can't point at this computer or the home network.
        for inside in ["http://127.0.0.1/a", "https://127.0.0.1/a", "http://localhost/a", "https://10.0.0.1/a", "http://192.168.0.1:8096/a", "http://[::1]/a", "http://[fd00::1]/a", "http://[::ffff:127.0.0.1]/a", "http://router.local/a", "http://2130706433/a"] {
            assert_eq!(may(inside, false), Err(Fail::Refused), "{inside}");
            assert_eq!(may(inside, true), Ok(Class::Local), "{inside}");
        }
        // Never, even for a local source.
        for never in ["http://169.254.169.254/a", "https://169.254.1.1/a", "http://[fe80::1]/a", "http://0.0.0.0/a", "ftp://example.com/a", "file:///etc/passwd", "data:text/plain,a"] {
            assert_eq!(may(never, true), Err(Fail::Refused), "{never}");
            assert_eq!(may(never, false), Err(Fail::Refused), "{never}");
        }
    }

    #[test]
    fn names_resolve_only_to_addresses_of_their_kind() {
        let ip = |s: &str| class_of_ip(s.parse().unwrap());
        assert_eq!(ip("93.184.216.34"), Class::Public);
        assert_eq!(ip("2001:db8::1"), Class::Public);
        for local in ["127.0.0.1", "10.0.0.1", "172.31.255.255", "192.168.1.1", "::1", "fd12::1", "::ffff:10.0.0.1", "100.64.0.1", "100.100.20.3", "100.127.255.255", "::ffff:100.64.0.1"] {
            assert_eq!(ip(local), Class::Local, "{local}");
        }
        // Either side of 100.64.0.0/10 is the internet.
        assert_eq!([ip("100.63.255.255"), ip("100.128.0.0")], [Class::Public; 2]);
        for never in ["169.254.169.254", "fe80::1", "0.0.0.0", "::", "224.0.0.1", "255.255.255.255", "::ffff:169.254.1.1"] {
            assert_eq!(ip(never), Class::Never, "{never}");
        }
    }

    #[tokio::test]
    async fn a_name_of_the_users_own_that_leads_home_is_local() {
        let leads = |addrs: &[&str]| class_of_addrs(addrs.iter().map(|a| a.parse::<IpAddr>().unwrap()));
        assert_eq!(leads(&["192.168.1.5"]), Class::Local);
        assert_eq!(leads(&["127.0.0.1", "::1"]), Class::Local);
        assert_eq!(leads(&["100.101.102.103"]), Class::Local);
        // Its link-local address beside the one it's reached at, as a computer's own name gives.
        assert_eq!(leads(&["fe80::1", "10.0.0.7"]), Class::Local);
        // On the internet too: that's where it is, and nothing at home is connected to.
        assert_eq!(leads(&["93.184.216.34", "192.168.1.5"]), Class::Public);
        assert_eq!(leads(&["2001:db8::1"]), Class::Public);
        assert_eq!(leads(&[]), Class::Public);
        // Link-local alone stays refused.
        assert_eq!(leads(&["169.254.169.254"]), Class::Never);
        assert_eq!(leads(&["fe80::1", "169.254.1.1"]), Class::Never);

        // Looked up once, then remembered: a name known to lead home makes a local source.
        let state = State::default();
        let url = Url::parse("https://music.example.com/t0ken").unwrap();
        keep(&mut state.inner().places, "music.example.com", Instant::now() + REMEMBER, Class::Local);
        // (Through a proxy the name is the proxy's to look up, and nothing is local by it.)
        assert_eq!(place(&state, &url).await, if crate::proxy::in_use() { Class::Public } else { Class::Local });
        // What says where it is isn't looked up, and plain http never is.
        assert_eq!(place(&state, &Url::parse("https://192.168.1.5/a").unwrap()).await, Class::Local);
        assert_eq!(place(&state, &Url::parse("https://8.8.8.8/a").unwrap()).await, Class::Public);
        assert_eq!(place(&state, &Url::parse("https://169.254.1.1/a").unwrap()).await, Class::Never);
        assert_eq!(place(&state, &Url::parse("http://music.example.com/a").unwrap()).await, Class::Public);
        // What a source on the internet points at still isn't let in, wherever it leads.
        assert_eq!(permitted(&Url::parse("https://127.0.0.1/a").unwrap(), false), Err(Fail::Refused));
        assert!(parse_stream(&serde_json::from_str(r#"{"url":"http://192.168.1.5/a.flac"}"#).unwrap(), false).is_none());
    }

    #[test]
    fn only_ordinary_songs_are_asked_of_sources() {
        use crate::model::Link;
        let link = |name: &str, id: Option<&str>| Link { name: name.into(), id: id.map(str::to_owned) };
        let plain = Track { id: "v".into(), title: " Blue Monday ".into(), artists: vec![link("New Order", Some("UC1")), link("", None)], album: Some(link("Substance", Some("MPREb_1"))), duration: Some(447), ..Default::default() };
        assert_eq!(song(&plain), Some(Song { title: "Blue Monday".into(), artists: vec!["New Order".into()], duration: Some(447) }));
        // A length not known yet is none, not zero.
        assert_eq!(song(&Track { duration: Some(0), ..plain.clone() }).unwrap().duration, None);
        assert_eq!(song(&Track { duration: None, ..plain.clone() }).unwrap().duration, None);
        // A music video, any other video.
        assert_eq!(song(&Track { music_video: true, ..plain.clone() }), None);
        assert_eq!(song(&Track { video: true, ..plain.clone() }), None);
        // A podcast episode: its show stands where the artist does.
        assert_eq!(song(&Track { artists: vec![link("Radiolab", Some("MPSPPL1"))], album: None, ..plain.clone() }), None);
        // The user's own uploads, by the artist's page or the album's.
        assert_eq!(song(&Track { artists: vec![link("Coldplay", Some("FEmusic_library_privately_owned_artist_detaila_po_C1"))], ..plain.clone() }), None);
        assert_eq!(song(&Track { album: Some(link("Ghost Stories", Some("FEmusic_library_privately_owned_release_detailb_po_C1"))), ..plain.clone() }), None);
        // Nothing to look for it by.
        assert_eq!(song(&Track { title: "  ".into(), ..plain.clone() }), None);
        assert_eq!(song(&Track { artists: vec![], ..plain.clone() }), None);
        assert_eq!(song(&Track { artists: vec![link(" ", Some("UC1"))], ..plain }), None);
    }

    #[test]
    fn numbers_and_flags_are_read_leniently() {
        let v: Value = serde_json::from_str(r#"{"a":44100,"b":"44100","c":" 16 ","d":0,"e":"","f":"x","g":320.0,"h":-1,"i":null}"#).unwrap();
        assert_eq!([num(&v, "a"), num(&v, "b"), num(&v, "c"), num(&v, "g")], [Some(44100), Some(44100), Some(16), Some(320)]);
        assert_eq!([num(&v, "d"), num(&v, "e"), num(&v, "f"), num(&v, "h"), num(&v, "i"), num(&v, "none")], [None; 6]);
        let yes = |s: &str| flag(&serde_json::from_str(s).unwrap());
        assert_eq!([yes("true"), yes("1"), yes(r#""1""#), yes(r#""TRUE""#)], [Some(true); 4]);
        assert_eq!([yes("false"), yes("0"), yes(r#""0""#), yes(r#""false""#)], [Some(false); 4]);
        assert_eq!(yes(r#""maybe""#), None);

        let m = parse_manifest(&serde_json::from_str(MANIFEST).unwrap()).unwrap();
        assert_eq!(m, Manifest { id: "mock".into(), name: "Mock".into(), stream: true, settings: vec![("quality".into(), "lossless".into())], allow_downloads: true });
        // Resources as objects, downloads refused in words, an id that isn't safe as it is.
        let m = parse_manifest(&serde_json::from_str(r#"{"id":"my add/on?","resources":[{"name":"Search"}],"allowDownloads":"false","extra":[1,2]}"#).unwrap()).unwrap();
        assert_eq!(m, Manifest { id: "my_add_on_".into(), name: "my_add_on_".into(), stream: false, settings: vec![], allow_downloads: false });
        let m = |s: &str| parse_manifest(&serde_json::from_str(s).unwrap());
        assert!(m(r#"{"id":7}"#).unwrap().allow_downloads);
        assert!(!m(r#"{"id":"a","allowDownloads":0}"#).unwrap().allow_downloads);
        assert_eq!(m(r#"{"id":"  ","resources":["search"]}"#), Err(AddError::NotAddOn));
        assert_eq!(m(r#"{"name":"No id"}"#), Err(AddError::NotAddOn));
        assert_eq!(m(r#"[1,2]"#), Err(AddError::NotAddOn));
        assert_eq!(m(r#"{"id":"a","resources":["stream","lyrics"]}"#), Err(AddError::NoSearch));
        // A name is shown as plain text: nothing in it turns the row around, or goes on forever.
        assert_eq!(m(r#"{"id":"a","name":" My\u202e \u2066server\u0007\n\u200f "}"#).unwrap().name, "My server");
        assert_eq!(m(&format!(r#"{{"id":"a","name":"{}"}}"#, "x".repeat(500))).unwrap().name.chars().count(), 60);

        let a = parse_stream(&serde_json::from_str(r#"{"url":"https://example.com/a","format":"FLAC","sampleRate":"96000","bitDepth":"24","bitrate":"0","expiresAt":"1900000000","encrypted":"false","new":{}}"#).unwrap(), false).unwrap();
        assert_eq!((a.codec.as_deref(), a.container.as_deref(), a.sample_rate, a.bit_depth, a.bitrate), (Some("flac"), Some("flac"), Some(96000), Some(24), None));
        assert_eq!(a.expires, Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000)));
        let ms = parse_stream(&serde_json::from_str(r#"{"url":"https://example.com/a","expiresAt":1900000000000}"#).unwrap(), false).unwrap();
        assert_eq!(ms.expires, a.expires);
    }

    #[test]
    fn audio_that_cant_be_played_as_a_file_is_refused() {
        let stream = |s: &str, from_local: bool| parse_stream(&serde_json::from_str(s).unwrap(), from_local);
        assert!(stream(r#"{"url":"https://example.com/a"}"#, false).is_some());
        assert!(stream(r#"{"url":"https://example.com/a","encrypted":0,"manifest":"NONE","error":""}"#, false).is_some());
        for refused in [
            r#"{"url":"https://example.com/a","encrypted":true}"#,
            r#"{"url":"https://example.com/a","encrypted":1}"#,
            r#"{"url":"https://example.com/a","encrypted":"yes"}"#,
            r#"{"url":"https://example.com/a","encrypted":"widevine"}"#,
            r#"{"url":"https://example.com/a","encrypted":{}}"#,
            r#"{"url":"https://example.com/a.m3u8","manifest":"hls"}"#,
            r#"{"url":"https://example.com/a.mpd","manifest":"DASH"}"#,
            r#"{"url":"https://example.com/a","error":"not available"}"#,
            r#"{"url":"","codec":"flac"}"#,
            r#"{"codec":"flac"}"#,
            r#"{"url":"/relative/a.flac"}"#,
            r#"{"url":"http://example.com/a.flac"}"#,
            r#"{"url":"http://127.0.0.1:9/a.flac"}"#,
            r#"{"url":"file:///C:/a.flac"}"#,
        ] {
            assert!(stream(refused, false).is_none(), "{refused}");
        }
        // A local source may give a local address, but still no link-local one.
        assert!(stream(r#"{"url":"http://127.0.0.1:9/a.flac"}"#, true).is_some());
        assert!(stream(r#"{"url":"http://169.254.1.1/a.flac"}"#, true).is_none());
    }

    #[test]
    fn only_the_same_recording_matches() {
        let by = artists(&["New Order"]);
        let want = Want { title: "Blue Monday", artists: &by, duration: Some(447) };
        let is = |title: &str, artist: &str, secs: Option<u32>| accepts(&want, title, artist, secs).is_some();
        assert!(is("Blue Monday", "New Order", Some(448)));
        assert!(is("Blue Monday (2016 Remaster)", "New Order", Some(450)));
        assert!(is("blue monday", "NEW ORDER, Someone Else", Some(444)));
        // Another take, someone else's, another length.
        assert!(!is("Blue Monday (Live)", "New Order", Some(447)));
        assert!(!is("Blue Monday - Instrumental", "New Order", Some(447)));
        assert!(!is("Blue Monday", "Orgy", Some(447)));
        assert!(!is("Blue Monday", "", Some(447)));
        assert!(!is("Blue Monday", "New Order", Some(457)));
        assert!(!is("Blue Monday '88", "New Order", Some(447)));
        assert!(!is("True Faith", "New Order", Some(447)));
        // No length given: the title and the artist exactly, or nothing.
        assert!(is("Blue Monday", "New Order", None));
        assert!(!is("Blue Mondays", "New Order", None));
        assert!(!is("Blue Monday", "New Order & Friends", None));
        assert!(!is("Blue Monday (Live)", "New Order", None));
        // The length isn't known here: the same, and what the source says has to be a
        // song's length, not a preview's.
        let unknown = Want { title: "Blue Monday", artists: &by, duration: None };
        assert!(accepts(&unknown, "Blue Monday", "New Order", Some(448)).is_some());
        assert!(accepts(&unknown, "Blue Mondays", "New Order", Some(448)).is_none());
        assert!(accepts(&unknown, "Blue Monday", "New Order", Some(60)).is_some());
        assert!(accepts(&unknown, "Blue Monday", "New Order", Some(59)).is_none());
        assert!(accepts(&unknown, "Blue Monday", "New Order", Some(30)).is_none());
        // Nobody says how long it is: nothing to hold the file to, so no.
        assert!(accepts(&unknown, "Blue Monday", "New Order", None).is_none());

        // A live take wanted finds the live take, and "Alive" isn't one.
        let by = artists(&["Daft Punk"]);
        let live = Want { title: "Around the World (Live)", artists: &by, duration: Some(300) };
        assert!(accepts(&live, "Around the World - Live", "Daft Punk", Some(301)).is_some());
        assert!(accepts(&live, "Around the World", "Daft Punk", Some(300)).is_none());
        let alive = Want { title: "Alive", artists: &by, duration: Some(300) };
        assert!(accepts(&alive, "Alive", "Daft Punk", Some(300)).is_some());
        assert!(accepts(&alive, "Alive (Live)", "Daft Punk", Some(300)).is_none());
        assert_eq!(versions("Alive (Sped Up) [Karaoke Version]"), ["karaoke", "sped up", "version"]);
        // Nobody to compare with: no.
        assert!(accepts(&Want { title: "Alive", artists: &[], duration: Some(300) }, "Alive", "Daft Punk", Some(300)).is_none());
    }

    /// Whether a source's `got` is taken for the song `want`, each a title and an artist,
    /// both four minutes long.
    fn taken(want: (&str, &str), got: (&str, &str)) -> bool {
        let by = artists(&[want.1]);
        accepts(&Want { title: want.0, artists: &by, duration: Some(240) }, got.0, got.1, Some(240)).is_some()
    }

    #[test]
    fn what_a_title_adds_has_to_be_the_same_unless_it_says_nothing() {
        let is = |want: &str, got: &str| taken((want, "New Order"), (got, "New Order"));
        // Who else is on it, a remaster, the explicit, album, single or original one, a
        // deluxe edition's: the same recording, said on either side or neither.
        for added in [
            "(feat. Someone)", "[ft. Someone]", "(Featuring Someone & Another)", "feat. Someone", "ft. Someone Else",
            "(Remastered)", "(2016 Remaster)", "- Remastered 2011", "- 2009 Remastered Version", "(Digital Remaster)", "[2015 Digitally Remastered]",
            "(Explicit)", "[Explicit Version]", "(Album Version)", "(Original Mix)", "- Original Version", "(Single Version)", "(Deluxe Edition)", "[Deluxe]", "(Bonus Track)",
        ] {
            assert!(is("Blue Monday", &format!("Blue Monday {added}")), "the source's has {added}");
            assert!(is(&format!("Blue Monday {added}"), "Blue Monday"), "the wanted one has {added}");
        }
        assert!(is("Blue Monday (2016 Remaster)", "Blue Monday - Remastered 2011"));
        assert!(is("Blue Monday (feat. Someone) [Explicit]", "Blue Monday"));
        // Anything else says which recording it is: on one side only, it's another.
        for added in [
            "(Clean)", "(Demo)", "- Demo", "(Acapella)", "(A Cappella)", "(Reprise)", "(Re-Recorded)", "(Re-Recorded Version)", "(Somebody's Version)", "(Pt. 2)", "- Part II", "(Vol. 3)",
            "(Radio Edit)", "- Radio Edit", "(Mono)", "- Mono", "(Stereo)", "(Live)", "- Live at the Hall", "(Instrumental)", "(Someone Remix)", "- Extended Mix", "(Sped Up)", "(Acoustic)",
            "- I. Allegro con brio", "(From the Film)", "(Interlude)", "(Edit)", "(1988)", "(Mono; 2014 Remaster)", "(Bonus Track Demo)", "(Explicit 2011)",
        ] {
            assert!(!is("Blue Monday", &format!("Blue Monday {added}")), "the source's has {added}");
            assert!(!is(&format!("Blue Monday {added}"), "Blue Monday"), "the wanted one has {added}");
        }
        // On both sides, the same however it's written; different, another.
        assert!(is("Blue Monday (Demo)", "Blue Monday - Demo"));
        assert!(is("Blue Monday (Radio Edit)", "Blue Monday [Radio Edit] (2016 Remaster)"));
        assert!(is("Blue Monday \u{2013} Live", "Blue Monday (Live)"));
        assert!(!is("Blue Monday (Demo)", "Blue Monday (Live)"));
        assert!(!is("Blue Monday (Pt. 1)", "Blue Monday (Pt. 2)"));
        assert!(!is("Blue Monday (Part I)", "Blue Monday (Part II)"));
        assert!(!is("Blue Monday (Vol. 1)", "Blue Monday (Vol. 2)"));
        assert!(!is("Symphony No. 5 - I. Allegro con brio", "Symphony No. 5 - II. Andante con moto"));
        assert!(!is("Symphony No. 5 - I. Allegro con brio", "Symphony No. 5: I. Allegro con brio"), "a movement written another way isn't guessed at");
        assert!(is("Symphony No. 5 - II. Andante con moto", "Symphony No. 5 (II. Andante con moto)"));
        assert!(!is("Blue Monday (Someone Remix)", "Blue Monday (Another Remix)"));
        // A title that starts with brackets keeps them.
        assert!(is("(Sittin' On) The Dock of the Bay", "(Sittin' On) The Dock of the Bay (2020 Remaster)"));
        assert!(!is("(Sittin' On) The Dock of the Bay", "The Dock of the Bay"));
    }

    #[test]
    fn a_title_a_letter_off_is_another_title() {
        let is = |want: &str, got: &str| taken((want, "New Order"), (got, "New Order"));
        // No typo is let by, in a word or in a number,
        assert!(!is("Mas Que Nada", "Mais Que Nada"));
        assert!(!is("Interlud 2", "Interlude 2"));
        assert!(!is("Blue Monday", "Blue Mondays"));
        assert!(!is("Interlude 1", "Interlude 2"));
        assert!(!is("Interlude 2", "Interlude 12"));
        assert!(!is("Blue Monday II", "Blue Monday III"));
        assert!(!is("Blue Monday", "Blue Monday 2"));
        // but how it's written is: capitals, accents, punctuation, apostrophes, "&".
        assert!(is("Interlude 2", "interlude 2"));
        assert!(is("Blue Monday II", "blue monday ii"));
        assert!(is("D\u{e9}j\u{e0} Vu", "Deja Vu"));
        assert!(is("Don't Stop Me Now", "Don\u{2019}t Stop Me Now") && is("Don't Stop Me Now", "Dont Stop Me Now"));
        assert!(is("Mr. Brightside", "Mr Brightside") && is("Help!", "Help"));
        assert!(is("You & Me", "You and Me"));
        // Nor does a number in what says nothing matter ("2011 Remaster").
        assert!(is("Interlude 2 (2011 Remaster)", "Interlude 2 (2016 Remaster)"));
    }

    /// "with Someone" is who else is on it only if the other side says they are: it may
    /// as well be what it's played with.
    #[test]
    fn with_someone_counts_when_the_other_side_credits_them() {
        let song = |title: &'static str, by: &'static [&'static str]| (title, by);
        let is = |want: (&str, &[&str]), got: (&str, &str)| {
            let by = artists(want.1);
            accepts(&Want { title: want.0, artists: &by, duration: Some(240) }, got.0, got.1, Some(240)).is_some()
        };
        // On one side only, and nobody credited: another recording.
        assert!(!is(song("Blue Monday", &["New Order"]), ("Blue Monday (with Someone)", "New Order")));
        assert!(!is(song("Blue Monday (with Someone)", &["New Order"]), ("Blue Monday", "New Order")));
        assert!(!is(song("Blue Monday", &["New Order"]), ("Blue Monday (with Strings)", "New Order")));
        assert!(!is(song("Blue Monday", &["New Order"]), ("Blue Monday - With Orchestra", "New Order")));
        // Credited by the other side, as an artist or in its title: the same.
        assert!(is(song("Blue Monday", &["New Order", "Someone"]), ("Blue Monday (with Someone)", "New Order")));
        assert!(is(song("Blue Monday (with Someone)", &["New Order"]), ("Blue Monday", "New Order, Someone")));
        assert!(is(song("Blue Monday (with Someone)", &["New Order"]), ("Blue Monday", "New Order & Someone")));
        assert!(is(song("Blue Monday (feat. Someone)", &["New Order"]), ("Blue Monday (with Someone)", "New Order")));
        assert!(is(song("Blue Monday (with Someone)", &["New Order"]), ("Blue Monday [with Someone]", "New Order")));
        assert!(is(song("Blue Monday (with Someone & Another)", &["New Order"]), ("Blue Monday", "New Order, Another, Someone")));
        // All of them, not one of two; and not someone else.
        assert!(!is(song("Blue Monday (with Someone & Another)", &["New Order"]), ("Blue Monday", "New Order, Someone")));
        assert!(!is(song("Blue Monday (with Someone)", &["New Order"]), ("Blue Monday (with Another)", "New Order")));
        // "feat." says nothing of the recording, on either side or both.
        assert!(is(song("Blue Monday", &["New Order"]), ("Blue Monday (feat. Someone)", "New Order")));
        assert!(is(song("Blue Monday (feat. Someone)", &["New Order"]), ("Blue Monday", "New Order")));
        assert!(is(song("Blue Monday feat. Someone", &["New Order"]), ("Blue Monday (ft. Another)", "New Order")));
        // A title that only starts with the word isn't about who's on it.
        assert!(!is(song("Blue Monday", &["New Order"]), ("Blue Monday (Without You)", "New Order")));
        assert_eq!((guests("with Someone"), guests("Feat. A & B"), guests("with"), guests("Within")), (Some((true, "Someone")), Some((false, "A & B")), None, None));
    }

    /// Songs as YouTube Music lists them against tracks as a source may: which are taken
    /// for the same recording and which aren't. `true`: taken. The ones marked "strict"
    /// are the same song written another way, which is not guessed at.
    #[test]
    fn real_titles_and_artists_are_told_apart() {
        #[rustfmt::skip]
        // (the wanted song's title and artists, a source's title and artist line, taken)
        type Pair = ((&'static str, &'static [&'static str]), (&'static str, &'static str), bool);
        let pairs: &[Pair] = &[
            // Remasters, editions, who's featured: the same recording.
            (("Blue Monday", &["New Order"]), ("Blue Monday - 2011 Remaster", "New Order"), true),
            (("Bohemian Rhapsody - Remastered 2011", &["Queen"]), ("Bohemian Rhapsody", "Queen"), true),
            (("Hotel California (2013 Remaster)", &["Eagles"]), ("Hotel California", "The Eagles"), true),
            (("Yesterday - Remastered 2009", &["The Beatles"]), ("Yesterday", "Beatles"), true),
            (("Rock 'n' Roll Star", &["Oasis"]), ("Rock 'N' Roll Star - Remastered", "Oasis"), true),
            (("Beat It", &["Michael Jackson"]), ("Beat It - Single Version", "Michael Jackson"), true),
            (("Under Pressure", &["Queen", "David Bowie"]), ("Under Pressure - Remastered 2011", "Queen & David Bowie"), true),
            (("Levitating (feat. DaBaby)", &["Dua Lipa"]), ("Levitating", "Dua Lipa"), true),
            (("Empire State of Mind (feat. Alicia Keys)", &["JAY-Z"]), ("Empire State Of Mind", "JAY-Z, Alicia Keys"), true),
            (("Starboy", &["The Weeknd", "Daft Punk"]), ("Starboy (feat. Daft Punk)", "The Weeknd"), true),
            (("See You Again (feat. Kali Uchis)", &["Tyler, The Creator"]), ("See You Again", "Tyler, The Creator, Kali Uchis"), true),
            (("Old Town Road - Remix", &["Lil Nas X", "Billy Ray Cyrus"]), ("Old Town Road (feat. Billy Ray Cyrus) [Remix]", "Lil Nas X"), true),
            // "with": the same when the other side credits them, another when it doesn't.
            (("Stuck with U (with Justin Bieber)", &["Ariana Grande", "Justin Bieber"]), ("Stuck with U", "Ariana Grande & Justin Bieber"), true),
            (("Stuck with U", &["Ariana Grande", "Justin Bieber"]), ("Stuck with U (with Justin Bieber)", "Ariana Grande"), true),
            (("bad guy", &["Billie Eilish"]), ("bad guy (with Justin Bieber)", "Billie Eilish, Justin Bieber"), false),
            (("Nothing Else Matters", &["Metallica"]), ("Nothing Else Matters (with the San Francisco Symphony)", "Metallica"), false),
            // How it's written: capitals, accents, apostrophes, punctuation, "&".
            (("Easy On Me", &["Adele"]), ("Easy on Me", "ADELE"), true),
            (("Se\u{f1}orita", &["Shawn Mendes", "Camila Cabello"]), ("Senorita", "Shawn Mendes & Camila Cabello"), true),
            (("Je te laisserai des mots", &["Patrick Watson"]), ("Je Te Laisserai Des Mots", "Patrick Watson"), true),
            (("Don't Stop Believin'", &["Journey"]), ("Don\u{2019}t Stop Believin\u{2019}", "Journey"), true),
            (("Sweet Child O' Mine", &["Guns N' Roses"]), ("Sweet Child O\u{2019} Mine", "Guns N\u{2019} Roses"), true),
            (("Rock and Roll", &["Led Zeppelin"]), ("Rock & Roll", "Led Zeppelin"), true),
            (("\"Heroes\" - 2017 Remaster", &["David Bowie"]), ("Heroes", "David Bowie"), true),
            (("Paint It, Black", &["The Rolling Stones"]), ("Paint It Black", "Rolling Stones"), true),
            (("HUMBLE.", &["Kendrick Lamar"]), ("Humble", "Kendrick Lamar"), true),
            (("N.Y. State of Mind", &["Nas"]), ("NY State of Mind", "Nas"), true),
            (("99 Problems", &["JAY-Z"]), ("99 Problems", "Jay Z"), true),
            (("Back In Black", &["AC/DC"]), ("Back in Black", "AC/DC"), true),
            (("Gymnop\u{e9}die No. 1", &["Erik Satie"]), ("Gymnopedie No. 1", "Erik Satie"), true),
            (("F\u{fc}r Elise", &["Ludwig van Beethoven"]), ("Fur Elise", "Ludwig van Beethoven"), true),
            (("My Heart Will Go On (Love Theme from \"Titanic\")", &["C\u{e9}line Dion"]), ("My Heart Will Go On - Love Theme from \"Titanic\"", "Celine Dion"), true),
            (("Sunflower (Spider-Man: Into the Spider-Verse)", &["Post Malone", "Swae Lee"]), ("Sunflower - Spider-Man: Into the Spider-Verse", "Post Malone, Swae Lee"), true),
            // Not in Latin letters.
            (("\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", &["YOASOBI"]), ("\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", "YOASOBI"), true),
            (("\u{bd04}\u{b0a0}", &["BTS"]), ("\u{bd04}\u{b0a0}", "BTS"), true),
            (("\u{41a}\u{443}\u{43a}\u{43b}\u{430} \u{43a}\u{43e}\u{43b}\u{434}\u{443}\u{43d}\u{430}", &["\u{41a}\u{43e}\u{440}\u{43e}\u{43b}\u{44c} \u{438} \u{428}\u{443}\u{442}"]), ("\u{41a}\u{443}\u{43a}\u{43b}\u{430} \u{41a}\u{43e}\u{43b}\u{434}\u{443}\u{43d}\u{430}", "\u{41a}\u{43e}\u{440}\u{43e}\u{43b}\u{44c} \u{438} \u{428}\u{443}\u{442}"), true),
            (("\u{611b}\u{306b}\u{3067}\u{304d}\u{308b}\u{3053}\u{3068}\u{306f}\u{307e}\u{3060}\u{3042}\u{308b}\u{304b}\u{3044}", &["RADWIMPS"]), ("\u{611b}\u{306b}\u{3067}\u{304d}\u{308b}\u{3053}\u{3068}\u{306f}\u{307e}\u{3060}\u{3042}\u{308b}\u{304b}\u{3044} (Movie edit)", "RADWIMPS"), false),
            (("\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", &["YOASOBI"]), ("Yoru ni Kakeru", "YOASOBI"), false), // strict: another alphabet
            (("\u{30a2}\u{30a4}\u{30c9}\u{30eb}", &["YOASOBI"]), ("\u{30a2}\u{30a4}\u{30c9}\u{30eb} (Idol)", "YOASOBI"), false), // strict: a translation added
            (("Dynamite", &["BTS"]), ("Dynamite", "\u{bc29}\u{d0c4}\u{c18c}\u{b144}\u{b2e8}"), false), // strict: the artist in another script
            // Other takes: live, edits, mixes, acoustic, mono.
            (("Bohemian Rhapsody", &["Queen"]), ("Bohemian Rhapsody (Live Aid)", "Queen"), false),
            (("Smells Like Teen Spirit", &["Nirvana"]), ("Smells Like Teen Spirit (Live at Reading)", "Nirvana"), false),
            (("Wish You Were Here", &["Pink Floyd"]), ("Wish You Were Here (Live)", "Pink Floyd"), false),
            (("Hotel California (Live)", &["Eagles"]), ("Hotel California - Live", "Eagles"), true),
            (("Hotel California (Live)", &["Eagles"]), ("Hotel California - Live On MTV, 1994", "Eagles"), false),
            (("Blinding Lights", &["The Weeknd"]), ("Blinding Lights - Radio Edit", "The Weeknd"), false),
            (("Blinding Lights (Radio Edit)", &["The Weeknd"]), ("Blinding Lights - Radio Edit", "The Weeknd"), true),
            (("One More Time (Radio Edit)", &["Daft Punk"]), ("One More Time", "Daft Punk"), false),
            (("Thriller", &["Michael Jackson"]), ("Thriller - 2003 Edit", "Michael Jackson"), false),
            (("Come Together", &["The Beatles"]), ("Come Together - 2019 Mix", "The Beatles"), false),
            (("Paint It, Black - Mono", &["The Rolling Stones"]), ("Paint It, Black", "The Rolling Stones"), false),
            (("I Like Me Better", &["Lauv"]), ("I Like Me Better (Acoustic)", "Lauv"), false),
            (("Chandelier", &["Sia"]), ("Chandelier (Piano Version)", "Sia"), false),
            (("The Sound of Silence", &["Simon & Garfunkel"]), ("The Sound of Silence - Acoustic Version", "Simon and Garfunkel"), false),
            (("Despacito - Remix", &["Luis Fonsi", "Daddy Yankee", "Justin Bieber"]), ("Despacito", "Luis Fonsi, Daddy Yankee"), false),
            // Parts and movements.
            (("Another Brick in the Wall, Pt. 2", &["Pink Floyd"]), ("Another Brick In The Wall, Pt. 2", "Pink Floyd"), true),
            (("Another Brick in the Wall, Pt. 2", &["Pink Floyd"]), ("Another Brick in the Wall, Pt. 1", "Pink Floyd"), false),
            (("Shine On You Crazy Diamond (Pts. 1-5)", &["Pink Floyd"]), ("Shine On You Crazy Diamond (Pts. 6-9)", "Pink Floyd"), false),
            (("Shine On You Crazy Diamond (Pts. 1-5)", &["Pink Floyd"]), ("Shine On You Crazy Diamond [Pts. 1-5]", "Pink Floyd"), true),
            (("Gymnop\u{e9}die No. 1", &["Erik Satie"]), ("Gymnop\u{e9}die No. 3", "Erik Satie"), false),
            (("Symphony No. 5 in C Minor, Op. 67: I. Allegro con brio", &["Ludwig van Beethoven", "Berliner Philharmoniker", "Herbert von Karajan"]), ("Symphony No. 5 in C Minor, Op. 67: I. Allegro con brio", "Berliner Philharmoniker, Herbert von Karajan"), true),
            (("Symphony No. 5 in C Minor, Op. 67: I. Allegro con brio", &["Ludwig van Beethoven"]), ("Symphony No. 5 in C Minor, Op. 67: II. Andante con moto", "Ludwig van Beethoven"), false),
            (("The Four Seasons, Violin Concerto in E Major, RV 269 \"Spring\": I. Allegro", &["Antonio Vivaldi"]), ("The Four Seasons, Violin Concerto in E Major, RV 269 \"Spring\": III. Allegro", "Antonio Vivaldi"), false),
            (("Another Brick in the Wall, Pt. 2", &["Pink Floyd"]), ("Another Brick in the Wall (Part 2)", "Pink Floyd"), false), // strict: a part written another way
            (("Shine On You Crazy Diamond (Pts. 1-5)", &["Pink Floyd"]), ("Shine On You Crazy Diamond (Parts I-V)", "Pink Floyd"), false), // strict
            (("Clair de Lune", &["Claude Debussy"]), ("Suite bergamasque, L. 75: III. Clair de lune", "Claude Debussy"), false), // strict: the work's full name
            // A letter off, a word off, a subtitle on one side only.
            (("Don't Stop Believin'", &["Journey"]), ("Dont Stop Believing", "Journey"), false), // strict
            (("The Sound of Silence", &["Simon & Garfunkel"]), ("The Sounds of Silence", "Simon & Garfunkel"), false), // strict
            (("Rock and Roll", &["Led Zeppelin"]), ("Rock 'n' Roll", "Led Zeppelin"), false), // strict
            (("Ni**as In Paris", &["JAY-Z", "Kanye West"]), ("Niggas In Paris", "JAY-Z & Kanye West"), false), // strict: censored on one side
            (("Sunflower", &["Post Malone", "Swae Lee"]), ("Sunflower (Spider-Man: Into the Spider-Verse)", "Post Malone, Swae Lee"), false), // strict
            (("Shallow", &["Lady Gaga", "Bradley Cooper"]), ("Shallow (From A Star Is Born Soundtrack)", "Lady Gaga, Bradley Cooper"), false), // strict
            (("MONTERO (Call Me By Your Name)", &["Lil Nas X"]), ("MONTERO", "Lil Nas X"), false), // strict
            (("Mrs. Robinson - From \"The Graduate\" Soundtrack", &["Simon & Garfunkel"]), ("Mrs. Robinson", "Simon & Garfunkel"), false), // strict
            // Artists: whole names, others beside them, and what isn't the same name.
            (("September", &["Earth, Wind & Fire"]), ("September", "Earth, Wind & Fire"), true),
            (("September", &["Earth, Wind & Fire"]), ("September", "Earth Wind and Fire"), true),
            (("September", &["Earth, Wind & Fire"]), ("September", "Earth"), false),
            (("EARFQUAKE", &["Tyler, The Creator"]), ("EARFQUAKE", "Tyler, The Creator"), true),
            (("EARFQUAKE", &["Tyler, The Creator"]), ("EARFQUAKE", "Tyler"), false),
            (("EARFQUAKE", &["Tyler"]), ("EARFQUAKE", "Tyler, The Creator"), true), // can't be told from a list of two
            (("Save Your Tears (Remix)", &["The Weeknd", "Ariana Grande"]), ("Save Your Tears - Remix", "Ariana Grande, The Weeknd"), true),
            (("Save Your Tears (Remix)", &["The Weeknd"]), ("Save Your Tears (Remix)", "Ariana Grande, The Weeknd"), true),
            (("Something Just Like This", &["The Chainsmokers", "Coldplay"]), ("Something Just Like This", "Coldplay, The Chainsmokers"), true),
            (("Something Just Like This", &["The Chainsmokers"]), ("Something Just Like This", "Coldplay, The Chainsmokers"), true),
            (("Old Town Road (Remix)", &["Lil Nas X"]), ("Old Town Road - Remix", "Lil Nas X & Billy Ray Cyrus"), true),
            (("Old Town Road (Remix)", &["Billy Ray Cyrus"]), ("Old Town Road - Remix", "Lil Nas X & Billy Ray Cyrus"), true),
            (("Can't Hold Us (feat. Ray Dalton)", &["Macklemore & Ryan Lewis"]), ("Can't Hold Us", "Macklemore & Ryan Lewis, Ray Dalton"), true),
            (("Can't Hold Us (feat. Ray Dalton)", &["Macklemore & Ryan Lewis"]), ("Can't Hold Us (feat. Ray Dalton)", "Macklemore & Ryan Lewis"), true),
            (("Can't Hold Us", &["Macklemore"]), ("Can't Hold Us", "Macklemore & Ryan Lewis, Ray Dalton"), true),
            (("Can't Hold Us", &["Macklemore & Ryan Lewis"]), ("Can't Hold Us", "Macklemore"), false),
            (("Best of My Love", &["The Emotions"]), ("Best of My Love", "Earth, Wind & Fire, The Emotions"), true),
            (("Boogie Wonderland", &["Earth, Wind & Fire", "The Emotions"]), ("Boogie Wonderland", "Earth, Wind & Fire with The Emotions"), true),
            (("Bohemian Rhapsody", &["Queen"]), ("Bohemian Rhapsody", "Someone & The Queen Tribute Band"), false),
            (("Stuck with U (with Earth, Wind & Fire)", &["Someone"]), ("Stuck with U", "Someone, Earth, Wind & Fire"), true),
            (("The Sound of Silence", &["Simon & Garfunkel"]), ("The Sound of Silence", "Simon and Garfunkel"), true),
            (("Sicko Mode", &["Travis Scott"]), ("SICKO MODE", "Travis Scott, Drake"), true),
            (("Leave The Door Open", &["Bruno Mars", "Anderson .Paak", "Silk Sonic"]), ("Leave the Door Open", "Silk Sonic"), true),
            (("Die With A Smile", &["Lady Gaga", "Bruno Mars"]), ("Die With A Smile", "Lady Gaga, Bruno Mars"), true),
            (("Blue Monday", &["New Order"]), ("Blue Monday", "Orgy"), false),
            (("Bohemian Rhapsody", &["Queen"]), ("Bohemian Rhapsody", "The Queen Tribute Band"), false),
            (("Mr. Blue Sky", &["Electric Light Orchestra"]), ("Mr. Blue Sky", "ELO"), false), // strict: a short name
            (("Take Five", &["The Dave Brubeck Quartet"]), ("Take Five", "Dave Brubeck"), false), // strict: the band and its leader
            (("Rich Girl", &["Daryl Hall & John Oates"]), ("Rich Girl", "Hall & Oates"), false), // strict
        ];
        assert!(pairs.len() >= 60);
        let wrong: Vec<String> = pairs
            .iter()
            .filter(|((title, by), got, taken)| {
                let by = artists(by);
                accepts(&Want { title, artists: &by, duration: Some(240) }, got.0, got.1, Some(240)).is_some() != *taken
            })
            .map(|((title, by), got, taken)| format!("{title:?} by {by:?} and {:?} by {:?} should{} match", got.0, got.1, if *taken { "" } else { "n't" }))
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn titles_of_symbols_alone_have_to_be_written_the_same() {
        let is = |want: &str, got: &str| taken((want, "New Order"), (got, "New Order"));
        assert!(is("\u{f7}", "\u{f7}"));
        assert!(is(" + ", "+"));
        assert!(is("...", "..."));
        assert!(!is("\u{f7}", "+"));
        assert!(!is("...", "."));
        assert!(!is("!!!", "???"));
        assert!(!is("+", "+ (Live)"));
        assert!(!is("+", "Plus"));
        assert!(!is("", ""));
    }

    #[test]
    fn an_artist_is_one_by_a_whole_name() {
        let is = |want: &str, got: &str| taken(("Blue Monday", want), ("Blue Monday", got));
        assert!(is("New Order", "new order"));
        assert!(is("The Beatles", "Beatles") && is("Beatles", "The Beatles"));
        assert!(is("Beyonc\u{e9}", "Beyonce"));
        // A name that only holds the other isn't it.
        assert!(!is("Queen", "The Queen Tribute Band"));
        assert!(!is("The Queen Tribute Band", "Queen"));
        assert!(!is("Eve", "Stevie Wonder"));
        assert!(!is("Stevie Wonder", "Eve"));
        assert!(!is("Low", "Flo Rida"));
        assert!(!is("New Order", "New Order Tribute"));
        assert!(!is("New Order", "Order"));
        // One of several in the source's line, however they're listed: who else it
        // lists doesn't matter. The wanted artist is never taken apart: it's one name.
        for line in ["New Order, Someone", "Someone & New Order", "Someone feat. New Order", "Someone ft. New Order", "Someone x New Order", "Someone X New Order", "Someone and New Order", "Someone/New Order", "Someone / New Order & Another", "Someone; New Order", "Someone with New Order", "Someone vs. New Order"] {
            assert!(is("New Order", line), "{line}");
            assert!(!is(line, "New Order"), "{line}");
            assert!(is(line, line), "{line}");
            assert!(!is("Orgy", line), "{line}");
        }
        assert!(!is("Earth, Wind & Fire", "Earth") && !is("Earth, Wind & Fire", "Wind") && !is("Earth, Wind & Fire", "Fire"));
        assert!(is("Earth, Wind & Fire", "Earth, Wind & Fire") && is("Earth, Wind & Fire", "Earth Wind and Fire"));
        assert!(!is("Tyler, The Creator", "Tyler"));
        assert!(is("Tyler, The Creator", "Tyler, the Creator") && is("Tyler, The Creator", "Tyler The Creator"));
        // A name with what lines are joined with in it is found in a line of several,
        // whole: the line is read every way its joins let it be.
        assert!(is("Tyler, The Creator", "Someone, Tyler, The Creator & Another") && is("Someone", "Someone, Tyler, The Creator & Another"));
        assert!(is("Macklemore & Ryan Lewis", "Macklemore & Ryan Lewis, Ray Dalton") && is("Ray Dalton", "Macklemore & Ryan Lewis, Ray Dalton"));
        assert!(is("Earth, Wind & Fire", "Earth, Wind & Fire, The Emotions") && is("The Emotions", "Earth, Wind & Fire, The Emotions"));
        assert!(is("Florence + the Machine", "Calvin Harris, Florence + The Machine"));
        // "The" after a comma starts a name as often as it's in the middle of one.
        assert!(is("The Weeknd", "Ariana Grande, The Weeknd") && is("Ariana Grande", "Ariana Grande, The Weeknd"));
        assert!(is("The Chainsmokers", "Coldplay, The Chainsmokers") && is("Coldplay", "Coldplay, The Chainsmokers"));
        // A name that ends in what lines are joined with isn't cut there.
        assert!(!is("Lil Nas", "Lil Nas X") && is("Lil Nas X", "Lil Nas X"));
        assert!(is("Lil Nas X", "Lil Nas X & Billy Ray Cyrus") && is("Billy Ray Cyrus", "Lil Nas X & Billy Ray Cyrus"));
        assert!(is("Lil Nas X", "Lil Nas X x Someone") && is("Someone", "Lil Nas X x Someone") && is("Lil Nas X", "Someone x Lil Nas X, Another"));
        // Never from the middle of a word, or of a name between two joins.
        assert!(!is("Nas", "Lil Nas X & Billy Ray Cyrus") && !is("Ryan", "Macklemore & Ryan Lewis, Ray Dalton") && !is("Order", "New Order, Someone"));
        assert_eq!(split("Lil Nas X & Billy Ray Cyrus, The Band"), ["lilnas", "billyraycyrus", "band"]);
        assert_eq!(split("A x and B"), ["a", "b"]);
        // What can't be told: a source's line that lists names can't be told from one
        // name written with the same marks, so a part of it is taken for credited.
        assert!(is("Earth", "Earth, Wind & Fire") && is("Tyler", "Tyler, The Creator"));
        // A line of a great many names is read as far as its first two dozen joins.
        assert!(is("New Order", &format!("New Order{}", ", Someone".repeat(200))));
        // A name with one of those in it is still itself, as a whole.
        assert!(is("Simon & Garfunkel", "Simon and Garfunkel"));
        assert!(is("AC/DC", "ac/dc") && is("AC/DC", "ACDC"));
        assert!(is("Florence + the Machine", "Florence + The Machine"));
        assert!(!is("Simon & Garfunkel", "Paul Simon"));
        // Names of symbols alone, by how they're written.
        assert!(is("!!!", "!!!") && !is("!!!", "???"));
        // The wanted song's other artists count too.
        let by = artists(&["Someone", "New Order"]);
        let want = Want { title: "Blue Monday", artists: &by, duration: Some(240) };
        assert!(accepts(&want, "Blue Monday", "New Order", Some(240)).is_some());
        assert!(accepts(&want, "Blue Monday", "Orgy", Some(240)).is_none());
    }

    #[test]
    fn the_closest_of_a_searchs_tracks_is_taken() {
        let by = artists(&["New Order"]);
        let want = Want { title: "Blue Monday", artists: &by, duration: Some(447) };
        let v = serde_json::from_str(
            r#"{"tracks":[
                {"id":"live","title":"Blue Monday (Live)","artist":"New Order","duration":447},
                {"id":"near","title":"Blue Monday","artist":"New Order","duration":450},
                {"id":7,"title":"Blue Monday","artist":"New Order","duration":447,"streamURL":"https://example.com/7","format":"flac"},
                {"title":"Blue Monday","artist":"New Order","duration":447}
            ]}"#,
        )
        .unwrap();
        assert_eq!(parse_search(&v, &want), Some(Hit { id: "7".into(), inline: Some("https://example.com/7".into()), format: Some("flac".into()), duration: Some(447) }));
        assert_eq!(parse_search(&serde_json::from_str(r#"{"tracks":[]}"#).unwrap(), &want), None);
        assert_eq!(parse_search(&serde_json::from_str(r#"{"tracks":"none"}"#).unwrap(), &want), None);
    }

    #[tokio::test]
    async fn adding_asks_for_the_manifest() {
        let mock = addon(MANIFEST, TRACKS, STREAM);
        let state = State::default();
        let s = check_in(&state, &format!("http://{}/t0ken/manifest.json?key=s3cret", mock.addr)).await.unwrap();
        assert_eq!(s, UserSource { url: format!("http://{}/t0ken?key=s3cret", mock.addr), name: "Mock".into(), id: "mock".into(), enabled: true, allow_downloads: true });
        // Its manifest, then one search: a fixed one, as any search is made.
        assert_eq!(mock.targets(), ["/t0ken/manifest.json?key=s3cret", "/t0ken/search?key=s3cret&q=Clair+de+Lune+Claude+Debussy&title=Clair+de+Lune&artist=Claude+Debussy&quality=lossless"]);
        // Nothing of YouTube's goes along.
        for head in mock.seen.lock().unwrap().iter().map(|head| head.to_lowercase()) {
            for header in ["cookie", "authorization", "x-goog", "x-youtube", "x-origin", "referer"] {
                assert!(!head.contains(header), "{header} sent to a source");
            }
        }

        let not_one = Mock::start(|_| Reply::Json(r#"{"hello":"world"}"#.into()));
        assert_eq!(check_in(&state, &format!("http://{}", not_one.addr)).await, Err(AddError::NotAddOn));
        let page = Mock::start(|_| Reply::Json("<html>".into()));
        assert_eq!(check_in(&state, &format!("http://{}", page.addr)).await, Err(AddError::NotAddOn));
        let missing = Mock::start(|_| Reply::Status(404));
        assert_eq!(check_in(&state, &format!("http://{}", missing.addr)).await, Err(AddError::NotAddOn));
        let no_search = Mock::start(|_| Reply::Json(r#"{"id":"x","resources":["stream"]}"#.into()));
        assert_eq!(check_in(&state, &format!("http://{}", no_search.addr)).await, Err(AddError::NoSearch));
        assert_eq!(check_in(&state, &format!("http://{}", nowhere())).await, Err(AddError::Unreachable));
        // Refused before anything is asked.
        assert_eq!(check_in(&state, "http://example.com/manifest.json").await, Err(AddError::Insecure));
        assert_eq!(check_in(&state, "http://169.254.1.1/manifest.json").await, Err(AddError::BadAddress));
    }

    #[tokio::test]
    async fn a_song_is_searched_for_then_its_audio_asked() {
        let mock = addon(MANIFEST, TRACKS, STREAM);
        let state = State::default();
        let list = [mock.source("t0ken?key=s3cret")];
        let found = blue_monday(&state, &list, Purpose::Play).await.unwrap();
        assert_eq!((found.source.as_str(), found.source_id.as_str(), found.url.as_str(), found.local), ("Mock t0ken?key=s3cret", "mock", "https://example.com/audio/secret-token.flac", true));
        // What the source says the track runs, which its file is held to.
        assert_eq!(found.duration, Some(448));
        assert_eq!((found.codec.as_deref(), found.container.as_deref(), found.sample_rate, found.bit_depth, found.bitrate), (Some("flac"), Some("flac"), Some(44100), Some(16), None));
        assert_eq!(
            mock.targets(),
            [
                "/t0ken/manifest.json?key=s3cret",
                "/t0ken/search?key=s3cret&q=Blue+Monday+New+Order&title=Blue+Monday&artist=New+Order&quality=lossless",
                // The id "a/b?c", as one segment.
                "/t0ken/stream/a%2Fb%3Fc?key=s3cret",
            ]
        );
        // All of it is remembered: the same song again asks nothing.
        assert_eq!(blue_monday(&state, &list, Purpose::Download).await.unwrap().url, found.url);
        assert_eq!(mock.targets().len(), 3);
        // After a 403 the address is forgotten and asked for again; the manifest isn't.
        forget_in(&state, &found);
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_some());
        assert_eq!(mock.targets().len(), 5);
        assert!(mock.targets()[3].starts_with("/t0ken/search?") && mock.targets()[4].starts_with("/t0ken/stream/"));
        // An address that ran out by itself is asked for again too, without a new search.
        state.inner().streams.values_mut().for_each(|(until, _)| *until = Instant::now());
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_some());
        assert_eq!(mock.targets().len(), 6);
        assert!(mock.targets()[5].starts_with("/t0ken/stream/"));
    }

    #[tokio::test]
    async fn an_address_given_with_the_search_is_used_as_it_is() {
        const INLINE: &str = r#"{"tracks":[{"id":"1","title":"Blue Monday","artist":"New Order","duration":447,"format":"flac","streamURL":"https://example.com/inline.flac"}]}"#;
        let mock = addon(MANIFEST, INLINE, STREAM);
        let state = State::default();
        let list = [mock.source("a")];
        let found = blue_monday(&state, &list, Purpose::Play).await.unwrap();
        assert_eq!((found.url.as_str(), found.codec.as_deref()), ("https://example.com/inline.flac", Some("flac")));
        assert_eq!(mock.targets().len(), 2, "{:?}", mock.targets());
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_some());
        assert_eq!(mock.targets().len(), 2);
        // Once it has run out, the search that gave it is made again.
        state.inner().streams.clear();
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_some());
        assert_eq!(mock.targets().len(), 3);
        assert!(!mock.targets().iter().any(|t| t.contains("/stream/")));

        // One a source on the internet couldn't give is no match, wherever it's written.
        const BAD: &str = r#"{"tracks":[{"id":"1","title":"Blue Monday","artist":"New Order","duration":447,"streamURL":"http://169.254.1.1/a.flac"}]}"#;
        let mock = addon(MANIFEST, BAD, STREAM);
        assert!(blue_monday(&State::default(), &[mock.source("a")], Purpose::Play).await.is_none());
    }

    #[tokio::test]
    async fn sources_are_asked_in_order_until_one_has_the_song() {
        const OTHER: &str = r#"{"tracks":[{"id":"1","title":"Blue Monday (Live)","artist":"New Order","duration":447},{"id":"2","title":"Blue Monday","artist":"Orgy","duration":447}]}"#;
        const REFUSED: &str = r#"{"url":"https://example.com/a.m3u8","manifest":"hls"}"#;
        let (without, playlist, broken, first, second) = (addon(MANIFEST, OTHER, STREAM), addon(MANIFEST, TRACKS, REFUSED), Mock::start(|_| Reply::Status(500)), addon(MANIFEST, TRACKS, STREAM), addon(MANIFEST, TRACKS, STREAM));
        let state = State::default();
        let mut off = first.source("off");
        off.enabled = false;
        let list = [off, without.source("without"), playlist.source("playlist"), broken.source("broken"), first.source("first"), second.source("second")];
        let found = blue_monday(&state, &list, Purpose::Play).await.unwrap();
        assert_eq!(found.source, "Mock first");
        // The ones before it were asked and passed over; the one after never was.
        assert_eq!(without.targets().len(), 2);
        assert_eq!(playlist.targets().len(), 3);
        assert_eq!(broken.targets().len(), 1);
        assert!(first.targets().iter().all(|t| t.starts_with("/first/")), "a source that's off was asked");
        assert!(second.targets().is_empty());
        // That one had nothing is remembered too.
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_some());
        assert_eq!(without.targets().len(), 2);
        // An error isn't a reason to leave a source out.
        assert!(!state.cooling(&list[3]));
    }

    #[tokio::test]
    async fn downloads_only_come_from_sources_that_allow_them() {
        const NO_DOWNLOADS: &str = r#"{"id":"mock","resources":["search","stream"],"allowDownloads":"0"}"#;
        let (unticked, changed, allowed) = (addon(MANIFEST, TRACKS, STREAM), addon(NO_DOWNLOADS, TRACKS, STREAM), addon(MANIFEST, TRACKS, STREAM));
        let state = State::default();
        let mut first = unticked.source("unticked");
        first.allow_downloads = false;
        // The second allowed them when it was added and has stopped since.
        let list = [first, changed.source("changed"), allowed.source("allowed")];
        assert_eq!(blue_monday(&state, &list, Purpose::Download).await.unwrap().source, "Mock allowed");
        assert!(unticked.targets().is_empty());
        assert_eq!(changed.targets(), ["/changed/manifest.json"]);
        assert!(blue_monday(&state, &list[..2], Purpose::Download).await.is_none());
        // Playing is another matter.
        assert_eq!(blue_monday(&state, &list, Purpose::Play).await.unwrap().source, "Mock unticked");
    }

    #[tokio::test]
    async fn an_answer_too_long_is_cut_off() {
        let huge = Mock::start(|_| Reply::Endless);
        let state = State::default();
        let url = Url::parse(&format!("http://{}/manifest.json", huge.addr)).unwrap();
        assert_eq!(json(url, true, ADDING).await, Err(Fail::Unusable));
        assert_eq!(check_in(&state, &format!("http://{}", huge.addr)).await, Err(AddError::NotAddOn));
        let second = addon(MANIFEST, TRACKS, STREAM);
        let list = [huge.source("huge"), second.source("second")];
        assert_eq!(blue_monday(&state, &list, Purpose::Play).await.unwrap().source, "Mock second");
    }

    #[tokio::test]
    async fn redirects_are_held_to_the_same_rules() {
        let mock = Mock::start(|target| match target {
            "/moved/manifest.json" => Reply::Redirect("/here/manifest.json".into()),
            "/here/manifest.json" => Reply::Json(MANIFEST.into()),
            "/out/manifest.json" => Reply::Redirect("http://example.com/manifest.json".into()),
            "/metadata/manifest.json" => Reply::Redirect("http://169.254.169.254/latest".into()),
            "/file/manifest.json" => Reply::Redirect("file:///etc/passwd".into()),
            t if t.starts_with("/loop/") => Reply::Redirect(format!("{t}x")),
            _ => Reply::Status(404),
        });
        let ask = |path: &str| json(Url::parse(&format!("http://{}/{path}/manifest.json", mock.addr)).unwrap(), true, ADDING);
        assert!(ask("moved").await.is_ok());
        assert_eq!(ask("out").await, Err(Fail::Refused));
        assert_eq!(ask("metadata").await, Err(Fail::Refused));
        assert_eq!(ask("file").await, Err(Fail::Refused));
        let before = mock.targets().len();
        assert_eq!(ask("loop").await, Err(Fail::Refused));
        assert_eq!(mock.targets().len() - before, REDIRECTS + 1, "three redirects are followed, no more");
        // The same for the audio itself, and a source on the internet never gets here at all.
        let audio = format!("http://{}/moved/manifest.json", mock.addr);
        assert!(get(&audio, true, HeaderMap::new()).await.unwrap().status().is_success());
        let before = mock.targets().len();
        assert!(get(&audio, false, HeaderMap::new()).await.is_err());
        assert_eq!(mock.targets().len(), before);
    }

    /// Two sources that take the request and never answer. Time is paused, so the waits
    /// are instant.
    #[tokio::test(start_paused = true)]
    async fn sources_that_hang_cost_six_seconds_once() {
        let (a, b) = (Mock::start(|_| Reply::Hang), Mock::start(|_| Reply::Hang));
        let state = State::default();
        let list = [a.source("a"), b.source("b")];
        let t0 = tokio::time::Instant::now();
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_none());
        // The first gave up on after four seconds, the second when the six were up.
        assert_eq!(t0.elapsed(), BUDGET);
        assert!(state.cooling(&list[0]) && state.cooling(&list[1]));
        // For the next minute neither is asked at all.
        let t0 = tokio::time::Instant::now();
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_none());
        assert_eq!(t0.elapsed(), Duration::ZERO);
    }

    #[tokio::test]
    async fn a_source_that_cant_be_reached_is_left_out_for_a_minute() {
        let second = addon(MANIFEST, TRACKS, STREAM);
        let state = State::default();
        let gone = UserSource { url: format!("http://{}/gone", nowhere()), name: "Gone".into(), id: "gone".into(), enabled: true, allow_downloads: true };
        let list = [gone, second.source("second")];
        assert_eq!(blue_monday(&state, &list, Purpose::Play).await.unwrap().source, "Mock second");
        assert!(state.cooling(&list[0]) && !state.cooling(&list[1]));
        let until = state.inner().cooling[&list[0].url];
        assert!(until > Instant::now() + COOL_OFF - Duration::from_secs(5) && until <= Instant::now() + COOL_OFF);
        // Once the minute is over it's asked again.
        state.inner().cooling.insert(list[0].url.clone(), Instant::now());
        assert!(!state.cooling(&list[0]));
    }

    /// The server a source's file is on can't be reached, or goes quiet: the source is
    /// left out for a minute, as one that didn't answer itself is.
    #[tokio::test]
    async fn a_source_whose_files_cant_be_reached_is_left_out_for_a_minute() {
        let (first, second) = (addon(MANIFEST, TRACKS, STREAM), addon(MANIFEST, TRACKS, STREAM));
        let state = State::default();
        let list = [first.source("first"), second.source("second")];
        let found = blue_monday(&state, &list, Purpose::Play).await.unwrap();
        assert_eq!(found.source, "Mock first");
        assert!(!state.cooling(&list[0]));
        cool_off_in(&state, &found);
        assert!(state.cooling(&list[0]) && !state.cooling(&list[1]));
        // The next song, whichever it is, isn't asked of it: the one after it has it.
        let asked = first.targets().len();
        assert_eq!(blue_monday(&state, &list, Purpose::Play).await.unwrap().source, "Mock second");
        assert_eq!(first.targets().len(), asked);
        // A song's file that's only forgotten (it was refused, or wasn't the song) leaves
        // its source in.
        let state = State::default();
        let found = blue_monday(&state, &list, Purpose::Play).await.unwrap();
        forget_in(&state, &found);
        assert!(!state.cooling(&list[0]));
        assert_eq!(blue_monday(&state, &list, Purpose::Play).await.unwrap().source, "Mock first");
    }

    /// A proxy given by name is looked up as it is, wherever it leads: on this computer,
    /// mostly. No other name is, and no source may be asked for at the proxy's.
    #[tokio::test]
    async fn the_proxys_own_name_may_lead_home() {
        use reqwest::dns::Resolve;
        let lookup = |only: Only, name: &str| only.resolve(name.parse().unwrap());
        let found = lookup(Only { kind: Class::Public, proxy: Some("localhost".into()) }, "localhost").await.expect("the proxy's name wasn't looked up");
        let addrs: Vec<SocketAddr> = found.collect();
        assert!(!addrs.is_empty() && addrs.iter().all(|a| a.ip().is_loopback()), "{addrs:?}");
        assert!(lookup(Only { kind: Class::Public, proxy: Some("localhost".into()) }, "LocalHost.").await.is_ok());
        // Without a proxy of that name, a name that leads home is no address for the internet's client,
        assert!(lookup(Only { kind: Class::Public, proxy: None }, "localhost").await.is_err());
        assert!(lookup(Only { kind: Class::Public, proxy: Some("proxy.example.com".into()) }, "localhost").await.is_err());
        // and the local one keeps to local addresses as ever.
        assert!(lookup(Only { kind: Class::Local, proxy: None }, "localhost").await.is_ok());

        // The proxy's name is never a source's, or its audio's: nothing is fetched there.
        let on = |url: &str, proxy: Option<&str>| on_proxy(&Url::parse(url).unwrap(), proxy);
        assert!(on("https://proxy.example.com/audio.flac", Some("proxy.example.com")));
        assert!(on("https://Proxy.Example.com./t0ken/manifest.json", Some("proxy.example.com")));
        assert!(!on("https://example.com/audio.flac", Some("proxy.example.com")));
        assert!(!on("https://sub.proxy.example.com/a", Some("proxy.example.com")));
        assert!(!on("https://proxy.example.com/a", None));
        assert!(!on("https://127.0.0.1/a", Some("127.0.0.1")));
    }

    #[test]
    fn with_no_sources_nothing_is_asked() {
        use futures_util::FutureExt;
        // At once: not one await that has to wait for anything.
        assert!(matches!(find_but("Blue Monday", &artists(&["New Order"]), Some(447), Purpose::Play, |_| false, None).now_or_never(), Some(None)));
        assert!(current().is_empty());
        assert!(!enabled());
    }

    /// An add-on whose manifest is there for anyone, and whose searches are answered by `search`.
    fn answers_searches_with(search: fn() -> Reply) -> Mock {
        Mock::start(move |target| match target {
            t if t.contains("/manifest.json") => Reply::Json(MANIFEST.into()),
            t if t.contains("/search") => search(),
            _ => Reply::Status(404),
        })
    }

    /// A manifest anyone may read says nothing of whether searches are answered: an
    /// address is added only once one is.
    #[tokio::test]
    async fn an_address_is_tried_with_a_search_before_its_added() {
        type Case = (fn() -> Reply, Result<(), AddError>);
        let cases: [Case; 8] = [
            (|| Reply::Said(401, r#"{"error":"unauthorized","message":"not for t0ken"}"#), Err(AddError::Declined)),
            (|| Reply::Said(403, "<html><body>Blocked</body></html>"), Err(AddError::Declined)),
            (|| Reply::Said(200, "<html><body>Hello</body></html>"), Err(AddError::NotAddOn)),
            (|| Reply::Json(r#"{"error":"no","message":"no"}"#.into()), Err(AddError::NotAddOn)),
            (|| Reply::Json(r#"{"tracks":"none"}"#.into()), Err(AddError::NotAddOn)),
            (|| Reply::Status(404), Err(AddError::NotAddOn)),
            // Not now isn't never: said as an address that couldn't be reached.
            (|| Reply::Status(429), Err(AddError::Unreachable)),
            (|| Reply::Status(500), Err(AddError::Unreachable)),
        ];
        for (i, (search, wanted)) in cases.into_iter().enumerate() {
            let (mock, state) = (answers_searches_with(search), State::default());
            let got = check_in(&state, &format!("http://{}/t0ken", mock.addr)).await;
            assert_eq!(got.as_ref().map(|_| ()).map_err(|e| *e), wanted, "case {i}");
            // One search, and the same again adds nothing either.
            assert_eq!(mock.targets().iter().filter(|t| t.contains("/search")).count(), 1, "case {i}");
            assert!(!format!("{got:?}").contains("t0ken"), "{got:?}");
        }
        // Nothing found is an answer: the search works.
        let (empty, state) = (answers_searches_with(|| Reply::Json(r#"{"tracks":[]}"#.into())), State::default());
        assert_eq!(check_in(&state, &format!("http://{}", empty.addr)).await.map(|s| s.name), Ok("Mock".to_owned()));
        // A search never answered: the wait for adding is ten seconds in all.
        assert_eq!(ADDING, Duration::from_secs(10));
        let (hangs, started) = (answers_searches_with(|| Reply::Hang), Instant::now());
        assert_eq!(check_in(&State::default(), &format!("http://{}", hangs.addr)).await, Err(AddError::Unreachable));
        assert!(started.elapsed() >= Duration::from_secs(9) && started.elapsed() < Duration::from_secs(12), "{:?}", started.elapsed());
    }

    /// A download waits for a source that can't answer just now, where a play goes on
    /// without it: for one left out for a while or that said to come back, a minute at
    /// most, but not for one that declined, nor one two songs running couldn't be had from.
    #[tokio::test]
    async fn a_download_waits_for_a_source_thats_out_for_now() {
        assert_eq!((WAITED, GIVEN_UP), (Duration::from_secs(60), Duration::from_secs(600)));
        let busy = Mock::start(|target| match target {
            t if t.contains("/manifest.json") => Reply::Json(MANIFEST.into()),
            _ => Reply::Said(429, "{}"),
        });
        let (second, state) = (addon(MANIFEST, TRACKS, STREAM), State::default());
        let list = [busy.source("busy"), second.source("second")];
        let all = |_: u64| false;
        let by = artists(&["New Order"]);
        let want = Want { title: "Blue Monday", artists: &by, duration: Some(447) };
        assert_eq!(state.back_at(&list, &all), None);
        // A play of the song goes to the next source, and nothing is held against the first.
        assert_eq!(blue_monday(&state, &list, Purpose::Play).await.unwrap().source, "Mock second");
        assert_eq!((state.back_at(&list, &all), state.resting(&list[0].url)), (None, false));
        // A download does too, this once; but the first is to be asked again shortly,
        // and until then a download leaves it be while a play still asks it.
        let again = Mutex::new(Vec::new());
        let go = Go { started: Instant::now(), again: &again };
        assert_eq!(find_in(&state, &list, &want, Purpose::Download, &all, Some("v1"), Some(&go)).await.unwrap().source, "Mock second");
        assert_eq!(*again.lock().unwrap(), [mark(&list[0].url)]);
        assert!(!state.inner().strikes.contains_key(&list[0].url), "not counted against it the first time");
        assert!(state.inner().resting[&list[0].url] <= Instant::now() + REST && !state.cooling(&list[0]));
        // (For longer than that from here on, so that what follows doesn't go by how
        // fast this runs.)
        let long = Duration::from_secs(30);
        state.rest(&list[0].url, long);
        let back = state.back_at(&list, &all).expect("to be asked again");
        assert!(back > Instant::now() && back <= Instant::now() + long);
        assert!(state.resting(&list[0].url));
        assert_eq!(state.out(&list, &all), ["Mock busy"]);
        let asked = busy.targets().len();
        assert!(find_in(&state, &list, &want, Purpose::Download, &all, Some("v1"), Some(&go)).await.is_some());
        assert_eq!(busy.targets().len(), asked, "left be");
        // Passed over for the song, it isn't waited for.
        assert_eq!(state.back_at(&list, &|source| source == mark(&list[0].url)), None);
        // Asked again once it's rested, and busy still: now it counts against it.
        state.inner().resting.remove(&list[0].url);
        let started = Instant::now();
        assert!(find_in(&state, &list, &want, Purpose::Download, &all, Some("v1"), Some(&Go { started, again: &again })).await.is_some());
        assert!(busy.targets().len() > asked);
        assert_eq!(*again.lock().unwrap(), [mark(&list[0].url); 2], "and the download is through with it");
        state.rest(&list[0].url, long);
        assert_eq!(state.inner().strikes[&list[0].url].0, 1);
        assert!(state.back_at(&list, &all).is_some());
        // Downloads that were at it when that one was (songs download several at once)
        // ran into the same trouble: not counted again. One that set out after it is,
        // and downloads stop waiting for the source, for ten minutes.
        state.struck(&list[0].url, "Mock busy", started);
        state.struck(&list[0].url, "Mock busy", started - Duration::from_secs(1));
        assert_eq!(state.inner().strikes[&list[0].url].0, 1);
        assert!(state.back_at(&list, &all).is_some());
        state.struck(&list[0].url, "Mock busy", Instant::now());
        assert_eq!(state.back_at(&list, &all), None);
        assert!(state.inner().given_up[&list[0].url] > Instant::now() + GIVEN_UP - Duration::from_secs(5));
        // Until a download gets an answer from it.
        state.answered(&list[0].url);
        assert!(state.back_at(&list, &all).is_some());

        // One left out for a minute is waited for that long and no longer; one that
        // declined isn't waited for at all.
        let state = State::default();
        state.cool_off(&list[0]);
        let back = state.back_at(&list, &all).unwrap();
        assert!(back > Instant::now() + COOL_OFF - Duration::from_secs(5) && back <= Instant::now() + WAITED);
        state.rest(&list[1].url, Duration::from_secs(3600));
        assert!(state.back_at(&list, &all).unwrap() <= Instant::now() + WAITED);
        let state = State::default();
        state.declined(&list[0]);
        assert_eq!(state.back_at(&list, &all), None);
        assert_eq!(state.out(&list, &all), ["Mock busy"]);
        // Nor one that doesn't let its files be downloaded, or is switched off.
        let state = State::default();
        let mut list = list;
        state.cool_off(&list[0]);
        list[0].allow_downloads = false;
        assert_eq!(state.back_at(&list, &all), None);
    }

    /// A source that turns a search away is asked once, and left out for ten minutes:
    /// the next one in line is asked all the same, for this song and the next.
    #[tokio::test]
    async fn a_source_that_declines_is_left_out_for_ten_minutes() {
        assert_eq!(DECLINED_FOR, Duration::from_secs(600));
        for said in [401, 403] {
            let declines = Mock::start(move |target| match target {
                t if t.contains("/manifest.json") => Reply::Json(MANIFEST.into()),
                _ => Reply::Said(said, r#"{"error":"forbidden","message":"s3cret"}"#),
            });
            let (second, state) = (addon(MANIFEST, TRACKS, STREAM), State::default());
            let list = [declines.source("t0ken"), second.source("second")];
            let found = blue_monday(&state, &list, Purpose::Play).await.unwrap();
            assert_eq!(found.source, "Mock second");
            assert_eq!(declines.targets().len(), 2, "its manifest and one search");
            // Left out, for longer than one that couldn't be reached is.
            assert!(state.cooling(&list[0]) && !state.cooling(&list[1]));
            assert!(state.inner().cooling[&list[0].url] > Instant::now() + COOL_OFF);
            // The next song: not asked, and the other one is.
            let by = artists(&["New Order"]);
            let next = Want { title: "True Faith", artists: &by, duration: Some(350) };
            assert!(find_in(&state, &list, &next, Purpose::Play, &|_| false, Some("v1de0"), None).await.is_none());
            assert_eq!(declines.targets().len(), 2);
            assert!(second.targets().iter().any(|t| t.contains("True+Faith")));
        }
        // An answer that can't be used is another matter: asked again for the next song.
        let state = State::default();
        let broken = Mock::start(|_| Reply::Status(404));
        let list = [broken.source("broken")];
        assert!(blue_monday(&state, &list, Purpose::Play).await.is_none());
        assert!(!state.cooling(&list[0]));
        // Said once for a song, however often it's asked for.
        assert!(!state.first_said(&list[0], "Blue Monday") && state.first_said(&list[0], "True Faith"));
    }

    #[test]
    fn addresses_stay_out_of_what_gets_printed() {
        let s = UserSource { url: "https://user:hunter2@example.com/t0ken/abc?key=s3cret".into(), name: "Mine".into(), id: "mine".into(), enabled: true, allow_downloads: false };
        let printed = format!("{s:?} {:#?} {:?}", std::slice::from_ref(&s), Some(&s));
        assert!(printed.contains("Mine") && printed.contains("example.com"), "{printed}");
        let found = Found {
            source: "Mine".into(),
            source_id: "mine".into(),
            url: "https://example.com/audio/t0ken.flac?sig=s3cret".into(),
            local: false,
            duration: Some(447),
            codec: Some("flac".into()),
            container: None,
            sample_rate: Some(44100),
            bit_depth: Some(16),
            bitrate: None,
            keys: (format!("{}\nbluemonday", s.url), format!("{}\n1", s.url)),
            base: s.url.clone(),
        };
        let printed = format!("{printed} {found:?} {:#?} {} {} {} {} {} {:?}", Some(&found), Fail::Refused, Fail::Unreachable, Fail::Unusable, Fail::Declined, Fail::Busy, AddError::Declined);
        for secret in ["t0ken", "s3cret", "hunter2", "abc", "sig=", "audio"] {
            assert!(!printed.contains(secret), "{secret} in {printed}");
        }
        assert_eq!(s.host(), "example.com");
    }

    #[test]
    fn the_list_is_saved_in_order_and_survives_damage() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-sources-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read(&dir).is_empty(), "nothing saved yet");
        let list = vec![
            UserSource { url: "https://example.com/t0ken?key=s3cret".into(), name: "Second, listed first".into(), id: "b".into(), enabled: false, allow_downloads: true },
            UserSource { url: "http://127.0.0.1:8080/".into(), name: "First".into(), id: "a".into(), enabled: true, allow_downloads: false },
        ];
        store(&dir, &list).unwrap();
        assert_eq!(read(&dir), list);
        // Not in a file anyone else could read the token from. Where the vault keeps
        // it in a file (tests leave the desktop's keyring alone, `vault`), that's one
        // only this user can read: by its mode, or on Windows, where files have none,
        // encrypted to the user.
        for file in std::fs::read_dir(&dir).unwrap() {
            let path = file.unwrap().path();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path).unwrap().permissions().mode();
                assert_eq!(mode & 0o077, 0, "{} can be read by others (mode {mode:o})", path.display());
            }
            #[cfg(windows)]
            assert!(!std::fs::read(&path).unwrap().windows(5).any(|w| w == b"t0ken"), "the address is saved in plain text");
            #[cfg(not(any(unix, windows)))]
            let _ = path;
        }
        for damaged in [&b"not json"[..], b"{\"url\":1}", b"[{\"name\":\"no url\"}]", b"\xff\xfe", b""] {
            crate::vault::set(VAULT, &dir, damaged).unwrap();
            assert!(read(&dir).is_empty());
        }
        store(&dir, &list[..1]).unwrap();
        assert_eq!(read(&dir), &list[..1]);
        store(&dir, &[]).unwrap();
        // Saved as an empty list, not left to a delete that may not take.
        assert_eq!(crate::vault::get(VAULT, &dir).as_deref(), Some(&b"[]"[..]), "an empty list is saved as one");
        assert!(read(&dir).is_empty());
        crate::vault::delete(VAULT, &dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
