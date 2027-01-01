//! YouTube Music's own InnerTube API, as music.youtube.com calls it (the `WEB_REMIX`
//! client): request context, signed-in or anonymous headers, visitor data and the
//! current client version. Parsing lives in `ytm.rs`.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde_json::{Value, json};

use crate::locale::Locale;
use crate::proxy::{BotCheck, Over};
use crate::webmusic::{self, Session};

const ORIGIN: &str = "https://music.youtube.com";
/// Used until the live version is read from music.youtube.com.
const FALLBACK_VERSION: &str = "1.20261006.10.00";
/// How long a scraped client version (and visitor ID) is trusted before re-reading it.
const REFRESH: Duration = Duration::from_secs(24 * 3600);
/// How soon the page is read again after a visitor ID was kept from an answer instead, in seconds.
const KEPT_VISITOR_RETRY: u64 = 10 * 60;
/// Accepts YouTube's cookie consent, so anonymous requests get content, not a consent page.
const CONSENT: &str = "SOCS=CAISAiAD";

/// Client version and visitor ID read from music.youtube.com, cached on disk.
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Web {
    version: String,
    visitor_data: String,
    /// Unix seconds when read.
    at: u64,
}

/// Which visitor ID a request can go with (`Api::web`).
#[derive(Clone, Copy)]
enum Visitor<'a> {
    /// The one kept, for the day it's trusted.
    Kept,
    /// One read just now: a request was refused with the one kept.
    Fresh,
    /// Any but this one, which YouTube refuses files to.
    Not(&'a str),
}

pub struct Api {
    file: PathBuf,
    /// Where the page is read: `ORIGIN`, or a test's server.
    page: &'static str,
    web: tokio::sync::Mutex<Option<Web>>,
    account: RwLock<Option<Arc<Session>>>,
    /// See [`Api::epoch`].
    epoch: std::sync::atomic::AtomicU64,
    /// IANA time zone and its current UTC offset in minutes.
    tz: (String, i32),
    /// Through a proxy, where it connects from was checked this run (a cached visitor
    /// ID may be from another address), and whether YouTube Music is offered there.
    checked: std::sync::atomic::AtomicBool,
    unavailable: std::sync::atomic::AtomicBool,
    /// When reading the page last failed (unix seconds): offline, every call would
    /// otherwise fetch it again first.
    failed_at: std::sync::atomic::AtomicU64,
    /// The last page read failed at a page in the app's place (a short page or Google's
    /// bot check), not the network: an anonymous API request may still be answered.
    page_failed: std::sync::atomic::AtomicBool,
    /// When the page was last asked for over IPv6, for one refused over IPv4 (unix
    /// seconds, see `offered_over_ipv6`).
    ipv6_asked: std::sync::atomic::AtomicU64,
    /// A signed-in request was answered as signed out (see `take_signed_out`).
    signed_out: std::sync::atomic::AtomicBool,
    /// YouTube refuses the odd signed-in request (403) and takes it when sent again a
    /// moment later; each request retries on its own (`retry_signed_in`). Only a run of
    /// refusals with nothing taken in between means it's limiting the account: then every
    /// signed-in request waits until this (unix ms).
    paused_until: std::sync::atomic::AtomicU64,
    /// Signed-in refusals since the last request YouTube took.
    refusals: std::sync::atomic::AtomicU64,
    /// When the session cookies were last rotated (unix ms).
    rotated_at: std::sync::atomic::AtomicU64,
    /// YouTube's Restricted Mode, asked for in every request.
    restricted: std::sync::atomic::AtomicBool,
    /// The language and country titles and names come in (Settings › Song info).
    locale: RwLock<Locale>,
}

/// music.youtube.com's "not available in your area" page, served to addresses in a
/// country without YouTube Music (most Tor exits): the API then answers with no songs.
#[derive(Debug)]
struct Unavailable;

impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The proxy only when there is one: without, it's this connection's own country.
        f.write_str(if crate::proxy::active().resolve().is_some() { crate::tr!("backend-proxy-region") } else { crate::tr!("backend-region") })
    }
}

/// A request's error, as [`BotCheck`] when Google stopped it with its bot check. reqwest's
/// own message would carry the check's link, whose token shouldn't reach the log.
fn sent(e: reqwest::Error) -> anyhow::Error {
    if crate::proxy::hit_bot_check(&e) { anyhow::Error::new(BotCheck) } else { e.into() }
}

/// Why music.youtube.com sent a short page without its region (`html`, from a `consent`
/// host or not). The "not available in your area" stub is one, but so are Google's bot
/// check and an empty answer, which say nothing about the region (#1100). Only the stub's
/// own words count as [`Unavailable`]; any other page is [`ShortPage`], which blocks
/// nothing: a proxy's or network's own page in between isn't the region's answer (#1224).
fn short_page(html: &str, consent: bool) -> anyhow::Error {
    let lower = html.to_ascii_lowercase();
    if ["google.com/sorry", "unusual traffic", "recaptcha"].iter().any(|m| lower.contains(m)) {
        anyhow::Error::new(BotCheck)
    } else if consent {
        anyhow::anyhow!("music.youtube.com asked to accept its cookies first")
    } else if html.trim().is_empty() {
        anyhow::anyhow!("music.youtube.com sent an empty page")
    } else if is_region_stub(html) {
        anyhow::Error::new(Unavailable)
    } else {
        anyhow::Error::new(ShortPage)
    }
}

/// How long the page read is trusted, in seconds. Tor changes exit every ten minutes or
/// so, so it's checked about as often there.
fn refresh_secs() -> u64 {
    if crate::proxy::can_switch_exit() { 9 * 60 } else { REFRESH.as_secs() }
}

/// Whether `html` is the "not available in your area" stub, by its own words. The pages
/// are asked for in English (`Accept-Language: en`), so the stub says them in English.
/// Only the words after "isn't": HTML may write its apostrophe as `&#39;` or `’`. Asked
/// of short pages only, never the app's own.
fn is_region_stub(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    ["available in your country", "available in your area"].iter().any(|m| lower.contains(m))
}

impl std::error::Error for Unavailable {}

/// music.youtube.com answered with a short page that isn't the app, and isn't one the app
/// recognises either: it says nothing sure about the region.
#[derive(Debug)]
struct ShortPage;

impl std::fmt::Display for ShortPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not the app, nor a page the app knows")
    }
}

impl std::error::Error for ShortPage {}

/// The visitor ID InnerTube gave an anonymous request (`responseContext.visitorData`).
fn response_visitor(v: &Value) -> Option<&str> {
    v["responseContext"]["visitorData"].as_str().filter(|s| !s.is_empty())
}

/// The account's `datasyncId` from InnerTube's `responseContext`, when present.
fn response_datasync(v: &Value) -> Option<&str> {
    v["responseContext"]["datasyncId"].as_str().filter(|s| !s.is_empty())
}

/// What a page's `<title>` says, trimmed and cut to 120 characters.
fn page_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let open = start + lower[start..].find('>')? + 1;
    let end = open + lower[open..].find("</title")?;
    let title = html[open..end].split_whitespace().collect::<Vec<_>>().join(" ");
    (!title.is_empty()).then(|| title.chars().take(120).collect())
}

impl Api {
    pub fn new(data_dir: &Path) -> Self {
        let file = data_dir.join("ytmapi.json");
        let web = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Web>(&b).ok());
        Self {
            file,
            page: ORIGIN,
            web: tokio::sync::Mutex::new(web),
            account: RwLock::new(Session::load(data_dir).map(Arc::new)),
            epoch: Default::default(),
            tz: local_tz(),
            checked: Default::default(),
            unavailable: Default::default(),
            failed_at: Default::default(),
            page_failed: Default::default(),
            ipv6_asked: Default::default(),
            signed_out: Default::default(),
            paused_until: Default::default(),
            refusals: Default::default(),
            rotated_at: Default::default(),
            restricted: Default::default(),
            locale: Default::default(),
        }
    }

    /// Restricted Mode: YouTube leaves out explicit songs and what else it finds mature.
    pub fn set_restricted(&self, on: bool) {
        self.restricted.store(on, Relaxed);
    }

    pub fn restricted(&self) -> bool {
        self.restricted.load(Relaxed)
    }

    pub fn set_locale(&self, locale: Locale) {
        *self.locale.write().unwrap() = locale;
    }

    pub fn locale(&self) -> Locale {
        *self.locale.read().unwrap()
    }

    pub fn account(&self) -> Option<Arc<Session>> {
        self.account.read().unwrap().clone()
    }

    /// Which sign-in and channel requests go as: changes with each sign-in, sign-out
    /// and channel switch, so an answer asked for before one can be told apart.
    pub fn epoch(&self) -> u64 {
        self.epoch.load(Relaxed)
    }

    /// Sign in: save the session and use it. Under the session's lock, like every
    /// save, so an older copy can't be saved over it. False when it couldn't be saved.
    pub fn sign_in(&self, s: Session) -> bool {
        let mut slot = self.account.write().unwrap();
        let saved = self.file.parent().is_some_and(|dir| s.save(dir));
        *slot = Some(Arc::new(s));
        self.reset_session_state();
        self.epoch.fetch_add(1, Relaxed);
        saved
    }

    /// Sign out: forget the session, saved copy included, under its lock.
    pub fn sign_out(&self) {
        self.forget(self.account.write().unwrap());
    }

    /// Sign out only while `login` is still the signed-in account, checked under the
    /// session's lock: a check that found it signed out mustn't sign out a new sign-in.
    pub fn sign_out_of(&self, login: &Session) -> bool {
        let slot = self.account.write().unwrap();
        let same = slot.as_ref().is_some_and(|a| a.same_login(login));
        if same {
            self.forget(slot);
        }
        same
    }

    fn forget(&self, mut slot: std::sync::RwLockWriteGuard<'_, Option<Arc<Session>>>) {
        if let Some(dir) = self.file.parent() {
            Session::remove(dir);
        }
        *slot = None;
        self.reset_session_state();
        self.epoch.fetch_add(1, Relaxed);
    }

    /// Clear transient auth/throttle flags that belonged to the previous session.
    fn reset_session_state(&self) {
        self.signed_out.store(false, Relaxed);
        self.rotated_at.store(0, Relaxed);
        self.refusals.store(0, Relaxed);
        self.paused_until.store(0, Relaxed);
    }

    /// Whether a signed-in request came back signed out since the last call: Google
    /// may have revoked the session.
    pub fn take_signed_out(&self) -> bool {
        self.signed_out.swap(false, Relaxed)
    }

    /// Fetch fresh session cookies, as an open YouTube tab does. Fails with
    /// [`webmusic::Revoked`] when Google has signed the session out.
    pub async fn rotate(&self) -> anyhow::Result<()> {
        let Some(account) = self.account() else { return Ok(()) };
        // Not twice within a minute (the session check right after the 10-minute one):
        // Google answers that with 429, as Gemini-API notes, and the cookies are fresh.
        let now = crate::unix_ms();
        if now.saturating_sub(self.rotated_at.load(Relaxed)) < 60_000 {
            return Ok(());
        }
        self.take_in_replaced();
        let account = self.account().unwrap_or(account);
        self.rotated_at.store(now, Relaxed);
        let set = account.rotate(&crate::proxy::http()).await?;
        self.keep(&account, set.iter().map(String::as_str));
        Ok(())
    }

    /// Take in the cookies Google replaced while answering requests made outside the API
    /// (the Premium check, the web player).
    fn take_in_replaced(&self) {
        let Some(account) = self.account() else { return };
        let lines = account.take_replaced();
        if !lines.is_empty() {
            self.keep(&account, lines.iter().map(String::as_str));
        }
    }

    /// Fill in the signed-in browser's visitor ID and the account's ID for a session from
    /// before they were kept.
    pub async fn ensure_visitor(&self) {
        let Some(account) = self.account().filter(|a| a.visitor_data.is_none() || a.user.is_none()) else { return };
        match self.session_from_cookie(&account.cookie).await {
            Ok(fresh) => {
                let mut slot = self.account.write().unwrap();
                if let Some(cur) = slot.as_ref().filter(|s| s.same_login(&account)) {
                    let mut next = (**cur).clone();
                    next.visitor_data = next.visitor_data.take().or(fresh.visitor_data);
                    next.user = next.user.take().or(fresh.user);
                    if let Some(dir) = self.file.parent() {
                        next.save(dir);
                    }
                    *slot = Some(Arc::new(next));
                }
            }
            Err(e) => log::info!("couldn't read the account's visitor ID: {e:#}"),
        }
    }

    /// Wait out a pause YouTube's refusals started (see `paused_until`).
    async fn wait_if_paused(&self) {
        // Until it's over: a refusal meanwhile makes it longer.
        loop {
            let (until, now) = (self.paused_until.load(Relaxed), crate::unix_ms());
            if until <= now {
                return;
            }
            tokio::time::sleep(Duration::from_millis(until - now)).await;
        }
    }

    /// A signed-in request was refused. A few in a row are normal (each is sent again);
    /// a long run pauses them all, longer while it goes on (5 s, doubling up to 40 s).
    /// Pausing on every refusal made one stray 403 hold up the whole app for seconds.
    fn refused(&self, endpoint: &str) {
        const RUN: u64 = 6;
        let n = self.refusals.fetch_add(1, Relaxed) + 1;
        if n < RUN {
            return;
        }
        let ms = 5_000 << (n - RUN).min(3);
        let until = crate::unix_ms() + ms;
        if self.paused_until.fetch_max(until, Relaxed) < until {
            log::info!("{endpoint}: YouTube Music keeps refusing signed-in requests (HTTP 403), whether for the account or for this connection; pausing them for {} s", ms / 1000);
        }
    }

    /// Whether signed-in requests are paused because YouTube is limiting the account.
    pub fn limited(&self) -> bool {
        self.paused_until.load(Relaxed) > crate::unix_ms()
    }

    /// Keep the cookies Google replaced while answering a request made as `used`.
    pub fn keep<'a>(&self, used: &Session, set_cookies: impl IntoIterator<Item = &'a str>) {
        let mut slot = self.account.write().unwrap();
        // Onto the current session: another request may have updated it meanwhile.
        let Some(new) = slot.as_ref().filter(|s| s.same_login(used)).and_then(|s| s.updated(set_cookies)) else { return };
        // Saved before the lock goes, so saves land in the order the session changed.
        if let Some(dir) = self.file.parent() {
            new.save(dir);
        }
        *slot = Some(Arc::new(new));
    }

    /// The cached client version and visitor ID, read from music.youtube.com when
    /// missing, a day old, or not the `visitor` asked for.
    async fn web(&self, visitor: Visitor<'_>) -> Web {
        let mut slot = self.web.lock().await;
        // Told under the lock: of two streams refused at once, the second gets what the first read.
        let refused = match visitor {
            Visitor::Kept => false,
            Visitor::Fresh => true,
            Visitor::Not(id) => slot.as_ref().is_some_and(|w| w.visitor_data == id),
        };
        let now = crate::unix_secs();
        let refresh = refresh_secs();
        let unchecked = crate::proxy::active().resolve().is_some() && !self.checked.load(Relaxed);
        let due = unchecked || slot.as_ref().is_none_or(|w| now.saturating_sub(w.at) > refresh || w.visitor_data.is_empty());
        let only_for_a_file = !due && matches!(visitor, Visitor::Not(_));
        let backing_off = now.saturating_sub(self.failed_at.load(Relaxed)) < 30;
        if (due || refused) && !(backing_off && !unchecked) {
            let mut switched = false;
            loop {
                let mut over = Over::Unknown;
                let read = self.read_web(&mut over).await;
                if let Err(e) = &read
                    && (e.is::<Unavailable>() || e.is::<BotCheck>())
                    && self.offered_over_ipv6(over).await
                {
                    log::info!("{e:#}; over IPv6 it's the app's own page");
                    continue;
                }
                match read {
                    Ok(w) => {
                        let _ = std::fs::write(&self.file, serde_json::to_vec(&w).unwrap_or_default());
                        *slot = Some(w);
                        self.page_failed.store(false, Relaxed);
                        self.unavailable.store(false, Relaxed);
                    }
                    // Through Tor, any short page is worth another exit: most exits get the
                    // stub, and one whose page is something else may be stopped some other way.
                    Err(e) if e.is::<Unavailable>() || e.is::<ShortPage>() => {
                        // Once per check: a working exit that fails again right away won't be fixed by more.
                        if !std::mem::replace(&mut switched, true) && crate::proxy::new_circuit(offered_through).await {
                            continue;
                        }
                        log::warn!("{e:#}");
                        if e.is::<Unavailable>() {
                            self.page_failed.store(false, Relaxed);
                            // A refused file alone doesn't stop every other request: they'd
                            // stay stopped until the page is due again, up to a day.
                            if !only_for_a_file {
                                self.unavailable.store(true, Relaxed);
                            }
                        } else {
                            // Says nothing sure of the region: requests go ahead (#1224).
                            self.read_failed(&mut slot, true);
                            self.unavailable.store(false, Relaxed);
                        }
                    }
                    Err(e) => {
                        log::warn!("couldn't read music.youtube.com: {e:#}");
                        self.read_failed(&mut slot, e.is::<BotCheck>());
                        // Google's bot check says nothing of the region: an earlier verdict
                        // would show in its place.
                        if e.is::<BotCheck>() {
                            self.unavailable.store(false, Relaxed);
                        }
                    }
                }
                break;
            }
            self.checked.store(true, Relaxed);
        }
        slot.clone().unwrap_or_else(|| Web { version: FALLBACK_VERSION.into(), ..Default::default() })
    }

    /// Whether the page is the app's own over IPv6, where it was the "not available" stub or
    /// the bot check `over` IPv4: those are the address's, which behind a VPN many people
    /// share. The app goes that way from here on then. Asked once in about ten minutes:
    /// where YouTube Music isn't offered, the stub is the honest answer over both.
    async fn offered_over_ipv6(&self, over: Over) -> bool {
        let now = crate::unix_secs();
        if !matches!(over, Over::V4 | Over::Unknown) || now.saturating_sub(self.ipv6_asked.load(Relaxed)) < KEPT_VISITOR_RETRY {
            return false;
        }
        let Some(ipv6) = crate::proxy::ways().try_ipv6().await else { return false };
        self.ipv6_asked.store(now, Relaxed);
        let offered = offered_through(&ipv6.client()).await;
        if offered {
            ipv6.keep();
        }
        offered
    }

    /// Reading the page failed just now; `page`: at a page in the app's place, not the
    /// network. Tried again in 30 s, or with a visitor ID kept, in about ten minutes:
    /// sooner, a page that keeps failing would hold every request up every 30 s.
    fn read_failed(&self, slot: &mut Option<Web>, page: bool) {
        // Timed from the end of the read: through Tor, reading again on another exit can
        // take longer than the backoff itself.
        self.failed_at.store(crate::unix_secs(), Relaxed);
        self.page_failed.store(page, Relaxed);
        if let Some(w) = slot.take_if(|w| !w.visitor_data.is_empty()) {
            self.keep_for_retry(slot, w);
        }
    }

    /// Put `w` in `slot` and save it, counted as read long enough ago that the page is
    /// read again in about ten minutes (never sooner than `w` was due). Never counted as
    /// read later than now: through Tor, checked every nine minutes, that would be in the
    /// future, and still be once Tor is left and the page is trusted for a day.
    fn keep_for_retry(&self, slot: &mut Option<Web>, mut w: Web) {
        let now = crate::unix_secs();
        w.at = w.at.max((now + KEPT_VISITOR_RETRY).saturating_sub(refresh_secs())).min(now);
        let _ = std::fs::write(&self.file, serde_json::to_vec(&w).unwrap_or_default());
        *slot = Some(w);
    }

    /// `over`: set to what the page came over.
    async fn read_web(&self, over: &mut Over) -> anyhow::Result<Web> {
        let resp = crate::proxy::http()
            .get(self.page)
            .header("User-Agent", webmusic::UA)
            .header("Cookie", CONSENT)
            // In English whatever the exit's country, so the "not available" stub is told.
            .header("Accept-Language", "en")
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(sent)?;
        *over = Over::of(resp.remote_addr());
        let resp = resp.error_for_status()?;
        let consent = resp.url().host_str().is_some_and(|h| h.starts_with("consent."));
        // For the log: where the page came from, without its query (it may carry tokens).
        let (status, host, path) = (resp.status(), resp.url().host_str().unwrap_or_default().to_owned(), resp.url().path().to_owned());
        // The visitor ID also arrives as a cookie; the page's ytcfg has it too.
        let cookie = resp.headers().get_all("set-cookie").iter().find_map(|c| {
            let v = c.to_str().ok()?.strip_prefix("__Secure-YEC=")?.split(';').next()?;
            (!v.is_empty()).then(|| v.to_owned())
        });
        let html = resp.text().await?;
        // The full page carries its region; the "not available" one is a short stub.
        if !html.contains("\"INNERTUBE_CONTEXT_GL\"") && html.len() < 100_000 {
            let e = short_page(&html, consent);
            if e.is::<BotCheck>() {
                return Err(e);
            }
            // Logged once, by `web`, with where it came from.
            let title = page_title(&html).map(|t| format!(", title {t:?}")).unwrap_or_default();
            return Err(e.context(format!("music.youtube.com sent a short page: {status} from {host}{path}, {} bytes{title}", html.len())));
        }
        let visitor_data = cookie
            .or_else(|| between(&html, "\"VISITOR_DATA\":\"", "\"").map(str::to_owned))
            .ok_or_else(|| anyhow::anyhow!("no visitor data on the page"))?;
        let version = between(&html, "\"INNERTUBE_CLIENT_VERSION\":\"", "\"")
            .or_else(|| between(&html, "\"INNERTUBE_CONTEXT_CLIENT_VERSION\":\"", "\""))
            .unwrap_or(FALLBACK_VERSION)
            .to_owned();
        log::info!("music.youtube.com client {version}");
        Ok(Web { version, visitor_data, at: crate::unix_secs() })
    }

    /// An anonymous visitor ID (the visionOS player needs one too).
    pub async fn visitor_data(&self, fresh: bool) -> anyhow::Result<String> {
        self.visitor(if fresh { Visitor::Fresh } else { Visitor::Kept }).await
    }

    /// A visitor ID in place of `refused`, kept from now on: the one that has taken its place
    /// already, or else a new one. `refused` itself where there's no other to be had now.
    pub async fn other_visitor(&self, refused: &str) -> String {
        self.visitor(Visitor::Not(refused)).await.unwrap_or_else(|_| refused.to_owned())
    }

    async fn visitor(&self, visitor: Visitor<'_>) -> anyhow::Result<String> {
        let mut w = self.web(visitor).await;
        // Only when a page stood in the app's (a challenge or a proxy's own): the network
        // failing would fail this too, only slower, after its retries.
        let page_failed = self.page_failed.load(Relaxed);
        // The one kept was refused and the page can't give another: asked for without it,
        // the answer brings a new one, kept in its place (`keep_visitor`).
        let unwanted = match visitor {
            Visitor::Kept => false,
            Visitor::Fresh => true,
            Visitor::Not(id) => w.visitor_data == id,
        };
        let refused = unwanted && page_failed && !w.visitor_data.is_empty();
        if (w.visitor_data.is_empty() || refused) && page_failed {
            let old = std::mem::take(&mut w.visitor_data);
            if refused && let Some(s) = self.web.lock().await.as_mut() {
                if s.visitor_data == old {
                    s.visitor_data.clear();
                } else if !s.visitor_data.is_empty() {
                    // Another read put a new one in its place meanwhile.
                    return Ok(s.visitor_data.clone());
                }
            }
            // The page didn't give one: any anonymous request gives one too, and a search
            // suggestion for nothing is small.
            let got = self.call("music/get_search_suggestions", json!({ "input": "" }), false).await.map(|v| response_visitor(&v).unwrap_or_default().to_owned());
            match got {
                Ok(v) if !v.is_empty() => w.visitor_data = v,
                got => {
                    if refused {
                        // None new: the refused one stays rather than none, and is returned.
                        if let Some(s) = self.web.lock().await.as_mut().filter(|s| s.visitor_data.is_empty()) {
                            s.visitor_data = old.clone();
                        }
                        if let Err(e) = got {
                            log::warn!("no new YouTube visitor ID, keeping the old one: {e:#}");
                        }
                    } else {
                        got.map_err(|e| e.context("couldn't get a YouTube visitor ID"))?;
                    }
                    w.visitor_data = old;
                }
            }
        }
        anyhow::ensure!(!w.visitor_data.is_empty(), "couldn't get a YouTube visitor ID");
        Ok(w.visitor_data)
    }

    /// Keep the visitor ID an anonymous request was given when the page gave none, cached
    /// as the page's is. It counts as read long enough ago that the page is tried again in
    /// about ten minutes: sooner, a proxy that always challenges the page would hold every
    /// request up while it's read again every 30 s.
    async fn keep_visitor(&self, visitor_data: &str) {
        let mut slot = self.web.lock().await;
        if slot.as_ref().is_some_and(|w| !w.visitor_data.is_empty()) {
            return;
        }
        let version = slot.as_ref().map(|w| w.version.clone()).filter(|v| !v.is_empty()).unwrap_or_else(|| FALLBACK_VERSION.into());
        self.keep_for_retry(&mut slot, Web { version, visitor_data: visitor_data.to_owned(), at: 0 });
    }

    /// POST `body` to `/youtubei/v1/<endpoint>`. `auth`: as the signed-in account, when
    /// there is one; otherwise anonymously as the visitor.
    pub async fn call(&self, endpoint: &str, body: Value, auth: bool) -> anyhow::Result<Value> {
        let account = if auth { self.account() } else { None };
        self.call_with(endpoint, body, account.as_deref()).await
    }

    /// Like `call`, as `account` (`None`: anonymously) whoever is signed in by now.
    pub async fn call_with(&self, endpoint: &str, body: Value, account: Option<&Session>) -> anyhow::Result<Value> {
        match self.call_once(endpoint, &body, account, false).await {
            Err(e) if account.is_none() && is_retryable(&e) => self.retry_anonymous(endpoint, &body, e).await,
            Err(e) if account.is_some() && is_signed_in_retryable(&e) => self.retry_signed_in(endpoint, &body, account, e).await,
            r => r,
        }
    }

    /// The signed-in account (`None`: signed out), only while requests still go as at
    /// `epoch`. Read with the epoch under the session's lock, which every sign-in,
    /// sign-out and channel switch holds to change it: requests sent as what this gives
    /// can't go as an account or channel picked after the check.
    pub fn account_at(&self, epoch: u64) -> anyhow::Result<Option<Arc<Session>>> {
        let slot = self.account.read().unwrap();
        anyhow::ensure!(self.epoch() == epoch, "signed in as someone else");
        Ok(slot.clone())
    }

    /// Like `call`, in English whatever Settings › Song info says (its country stays).
    pub async fn call_in_english(&self, endpoint: &str, mut body: Value, auth: bool) -> anyhow::Result<Value> {
        body["context"] = json!({ "client": { "hl": crate::locale::ENGLISH.hl } });
        self.call(endpoint, body, auth).await
    }

    /// Like `call`, but a signed-in account is required.
    pub async fn call_signed_in(&self, endpoint: &str, body: Value) -> anyhow::Result<Value> {
        let account = self.account().ok_or_else(|| anyhow::anyhow!("sign in first"))?;
        self.call_as(endpoint, body, &account).await
    }

    /// Like `call_signed_in`, as the Google account's own channel whichever channel the
    /// app acts as.
    pub async fn call_as_google_account(&self, endpoint: &str, body: Value) -> anyhow::Result<Value> {
        let account = self.account().ok_or_else(|| anyhow::anyhow!("sign in first"))?;
        self.call_as(endpoint, body, &account.on_channel(None)).await
    }

    async fn call_as(&self, endpoint: &str, body: Value, account: &Session) -> anyhow::Result<Value> {
        match self.call_once(endpoint, &body, Some(account), false).await {
            Err(e) if is_signed_in_retryable(&e) => self.retry_signed_in(endpoint, &body, Some(account), e).await,
            r => r,
        }
    }

    /// Act as another of the signed-in account's channels from now on (`None`: its own),
    /// and save that. Only if requests still go as at `epoch`, when the channel was picked:
    /// another sign-in since has other channels. The new epoch.
    pub fn switch_channel(&self, page_id: Option<String>, epoch: u64) -> anyhow::Result<u64> {
        let mut slot = self.account.write().unwrap();
        anyhow::ensure!(self.epoch() == epoch, crate::tr!("backend-channel-account-changed"));
        let next = slot.as_ref().ok_or_else(|| anyhow::anyhow!("sign in first"))?.on_channel(page_id);
        // Not switched unless it's kept: the next launch would be on the old channel.
        anyhow::ensure!(self.file.parent().is_some_and(|dir| next.save(dir)), crate::tr!("backend-channel-not-saved"));
        *slot = Some(Arc::new(next));
        Ok(self.epoch.fetch_add(1, Relaxed) + 1)
    }

    /// YouTube refuses the odd anonymous request (403) too, at random: the same one goes
    /// through a moment later, with the same visitor ID (a new one is refused as often).
    /// So send it again shortly, up to three times, and read music.youtube.com for a
    /// fresh visitor ID and client version only when the request itself looks stale
    /// (400) or for the last try. Reading the page (about 1 MB, one at a time) for every
    /// refusal held a whole transfer up.
    async fn retry_anonymous(&self, endpoint: &str, body: &Value, e: anyhow::Error) -> anyhow::Result<Value> {
        let mut last = e;
        for (i, wait) in [500, 1_500, 3_000].into_iter().enumerate() {
            let stale = last.downcast_ref::<ApiError>().is_some_and(|a| a.status == 400);
            let fresh = stale || i == 2;
            log::debug!("{endpoint}: {last:#}; trying again{}", if fresh { " with a fresh visitor ID" } else { "" });
            tokio::time::sleep(Duration::from_millis(wait + crate::unix_ms() % 300)).await;
            match self.call_once(endpoint, body, None, fresh).await {
                Err(e) if is_retryable(&e) => last = e,
                r => return r,
            }
        }
        Err(last)
    }

    /// YouTube refuses the odd signed-in request (403) and takes the same one a moment
    /// later. A refused request changed nothing, so it's safe to send again: up to three
    /// more times, 0.7, 2 and 4 s apart (a little jitter so parallel ones don't line up),
    /// as yt-dlp retries; longer only if they're all being refused (`refused`). The same
    /// goes for a 502, 503 or 504 (the service briefly unavailable), which isn't a refusal
    /// and counts for nothing there.
    async fn retry_signed_in(&self, endpoint: &str, body: &Value, account: Option<&Session>, e: anyhow::Error) -> anyhow::Result<Value> {
        let mut last = e;
        for wait in [700, 2_000, 4_000] {
            log::debug!("{endpoint}: {last:#}; trying again");
            tokio::time::sleep(Duration::from_millis(wait + crate::unix_ms() % 300)).await;
            match self.call_once(endpoint, body, account, false).await {
                Err(e) if is_signed_in_retryable(&e) => last = e,
                r => return r,
            }
        }
        Err(last)
    }

    async fn call_once(&self, endpoint: &str, body: &Value, account: Option<&Session>, fresh: bool) -> anyhow::Result<Value> {
        let mut web = self.web(if fresh { Visitor::Fresh } else { Visitor::Kept }).await;
        if account.is_some() {
            self.wait_if_paused().await;
            self.take_in_replaced();
        }
        // The current cookies (another request may have taken new ones since), acting as
        // the channel this request was made for.
        let current = account.and_then(|a| {
            let c = self.account().filter(|c| c.same_login(a))?;
            Some(if c.channel() == a.channel() { c } else { Arc::new(c.on_channel(a.channel().map(str::to_owned))) })
        });
        let account = current.as_deref().or(account);
        // Signed in, the account's own visitor ID, as the site sends.
        if let Some(v) = account.and_then(|a| a.visitor_data.clone()) {
            web.visitor_data = v;
        }
        anyhow::ensure!(!self.unavailable.load(Relaxed), Unavailable);
        let mut payload = body.clone();
        // Settings › Song info, unless the request names its own (`call_in_english`).
        let shared = self.locale();
        let named = |key: &str| body["context"]["client"][key].as_str().map(str::to_owned);
        let (hl, gl) = (named("hl").unwrap_or_else(|| shared.hl.to_owned()), named("gl").unwrap_or_else(|| shared.gl.to_owned()));
        payload["context"] = json!({
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": web.version,
                "platform": "DESKTOP",
                "originalUrl": ORIGIN,
                "visitorData": web.visitor_data,
                "hl": hl,
                "gl": gl,
                "timeZone": self.tz.0,
                "utcOffsetMinutes": self.tz.1,
            },
            "request": {"useSsl": true},
            "user": {"lockedSafetyMode": false},
        });
        if self.restricted() {
            payload["context"]["user"]["enableSafetyMode"] = true.into();
        }
        let mut req = crate::proxy::http()
            .post(format!("{ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false"))
            .header("User-Agent", webmusic::UA)
            .header("Origin", ORIGIN)
            .header("X-Origin", ORIGIN)
            .header("Referer", ORIGIN)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", &web.version)
            .timeout(Duration::from_secs(15));
        if !web.visitor_data.is_empty() {
            req = req.header("X-Goog-Visitor-Id", &web.visitor_data);
        }
        req = match account {
            Some(a) => a.sign(req, ORIGIN)?,
            None => req.header("Cookie", CONSENT),
        };
        let resp = req.json(&payload).send().await.map_err(sent)?;
        if let Some(a) = account {
            self.keep(a, resp.headers().get_all("set-cookie").iter().filter_map(|c| c.to_str().ok()));
        }
        let status = resp.status();
        let text = resp.text().await?;
        if status.is_success() {
            if account.is_some() {
                self.refusals.store(0, Relaxed);
            }
        } else {
            let msg = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_owned));
            let e = ApiError { status: status.as_u16(), msg: msg.unwrap_or_default() };
            if account.is_some() && is_throttled(&e) {
                self.refused(endpoint);
            }
            anyhow::bail!(e);
        }
        let v: Value = serde_json::from_str(&text)?;
        if account.is_none()
            && web.visitor_data.is_empty()
            && let Some(visitor) = response_visitor(&v)
        {
            self.keep_visitor(visitor).await;
        }
        if let Some(a) = account
            && logged_out(&v)
            && self.account().is_some_and(|cur| cur.same_login(a))
        {
            log::warn!("{endpoint}: signed-in request answered as signed out");
            self.signed_out.store(true, Relaxed);
        }
        Ok(v)
    }

    /// POST `body` to youtube.com's `/youtubei/v1/<endpoint>` as the signed-in account, the
    /// way its web client does: for what only youtube.com answers.
    pub async fn call_youtube_signed_in(&self, endpoint: &str, mut body: Value) -> anyhow::Result<Value> {
        const YOUTUBE: &str = "https://www.youtube.com";
        const VERSION: &str = "2.20251120.01.00";
        anyhow::ensure!(!self.unavailable.load(Relaxed), Unavailable);
        self.wait_if_paused().await;
        self.take_in_replaced();
        let account = self.account().ok_or_else(|| anyhow::anyhow!("sign in first"))?;
        let locale = self.locale();
        body["context"] = json!({ "client": { "clientName": "WEB", "clientVersion": VERSION, "hl": locale.hl, "gl": locale.gl } });
        let req = crate::proxy::http()
            .post(format!("{YOUTUBE}/youtubei/v1/{endpoint}?prettyPrint=false"))
            .header("User-Agent", webmusic::UA)
            .header("Origin", YOUTUBE)
            .header("X-Origin", YOUTUBE)
            .header("Referer", format!("{YOUTUBE}/"))
            .header("X-YouTube-Client-Name", "1")
            .header("X-YouTube-Client-Version", VERSION)
            .timeout(Duration::from_secs(15));
        let resp = account.sign(req, YOUTUBE)?.json(&body).send().await.map_err(sent)?;
        self.keep(&account, resp.headers().get_all("set-cookie").iter().filter_map(|c| c.to_str().ok()));
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            let msg = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_owned));
            anyhow::bail!(ApiError { status: status.as_u16(), msg: msg.unwrap_or_default() });
        }
        Ok(serde_json::from_str(&text)?)
    }

    /// GET `url` as the signed-in account, the way the web player sends its stats pings.
    pub async fn get_signed_in(&self, url: &str, query: &[(&str, &str)]) -> anyhow::Result<()> {
        let account = self.account().ok_or_else(|| anyhow::anyhow!("sign in first"))?;
        let req = crate::proxy::http()
            .get(url)
            .query(query)
            .header("User-Agent", webmusic::UA)
            .header("Origin", ORIGIN)
            .header("X-Origin", ORIGIN)
            .header("Referer", ORIGIN)
            .timeout(Duration::from_secs(15));
        let resp = account.sign(req, ORIGIN)?.send().await?;
        self.keep(&account, resp.headers().get_all("set-cookie").iter().filter_map(|c| c.to_str().ok()));
        resp.error_for_status()?;
        Ok(())
    }

    /// Check a signed-in cookie with YouTube and read which account/channel it is for.
    pub async fn session_from_cookie(&self, cookie: &str) -> anyhow::Result<Session> {
        let resp = crate::proxy::http()
            .get("https://www.youtube.com/results?search_query=")
            .header("User-Agent", webmusic::UA)
            .header("Cookie", cookie)
            .timeout(Duration::from_secs(15))
            .send()
            .await?;
        let set_cookies: Vec<String> = resp.headers().get_all("set-cookie").iter().filter_map(|c| c.to_str().ok().map(str::to_owned)).collect();
        // Checking the current session: keep what Google replaced while answering.
        let checking = self.account().filter(|a| a.cookie == cookie);
        if let Some(a) = &checking {
            self.keep(a, set_cookies.iter().map(String::as_str));
        }
        let html = resp.error_for_status()?.text().await?;
        let has_marker = html.contains("\"USER_SESSION_ID\":\"");
        let html_datasync = between(&html, "\"datasyncId\":\"", "\"");
        let (page_id, user) = html_datasync.map(parse_datasync_id).unwrap_or((None, None));
        let session_index = between(&html, "\"SESSION_INDEX\":\"", "\"").and_then(|s| s.parse().ok()).unwrap_or(0);
        let html_visitor = between(&html, "\"VISITOR_DATA\":\"", "\"").filter(|v| !v.is_empty()).map(str::to_owned);
        let mut session = Session::new(cookie.to_owned(), session_index, page_id);
        session.visitor_data = html_visitor;
        session.user = user;
        let (menu_check, menu_visitor, menu_datasync, menu_error) = if has_marker {
            (None, None, None, None)
        } else {
            // The results page doesn't always carry `USER_SESSION_ID` for a signed-in
            // session (#1352); ask YouTube Music's account menu before rejecting it.
            if let Some(updated) = session.updated(set_cookies.iter().map(String::as_str)) {
                session = updated;
            }
            let (check, visitor, datasync, error) = check_menu(&session, &crate::proxy::http()).await;
            (Some(check), visitor, datasync, error)
        };
        let menu_cookies = session.take_replaced();
        if let Some(a) = &checking
            && !menu_cookies.is_empty()
        {
            self.keep(a, menu_cookies.iter().map(String::as_str));
        }
        match cookie_check(has_marker, menu_check) {
            CookieCheck::ResultsPage => {
                // Keep any cookies Google rotated in this response on a brand-new sign-in too.
                if let Some(updated) = session.updated(set_cookies.iter().map(String::as_str)) {
                    session = updated;
                }
            }
            CookieCheck::AccountMenu => {
                if let Some(updated) = session.updated(menu_cookies.iter().map(String::as_str)) {
                    session = updated;
                }
                session.visitor_data = session.visitor_data.or(menu_visitor);
                if session.user.is_none() {
                    let (page_id, user) = merge_datasync(html_datasync, menu_datasync.as_deref());
                    if user.is_some() {
                        session = session.on_channel(page_id);
                        session.user = user;
                    }
                }
                log::info!("results page had no USER_SESSION_ID; confirmed sign-in via account menu");
            }
            CookieCheck::NotSignedIn => anyhow::bail!(NotSignedIn),
            CookieCheck::Error => match menu_error {
                Some(e) => return Err(e),
                None => anyhow::bail!("account menu fallback returned no account menu"),
            },
        }
        anyhow::ensure!(session.has_auth_cookie(), crate::tr!("backend-cookie-no-sapisid"));
        Ok(session)
    }
}

/// Parse YouTube's `datasyncId` (`"<page>||<user>"` for a brand channel, `"<user>||"`
/// for the account's own channel) into `(page_id, user)`. Requests for a brand channel
/// name it in `X-Goog-PageId`.
fn parse_datasync_id(raw: &str) -> (Option<String>, Option<String>) {
    let Some((page, user)) = raw.split_once("||") else {
        return (None, None);
    };
    let page_id = (!user.is_empty()).then(|| page.to_owned());
    let user = Some(if user.is_empty() { page } else { user }).filter(|u| !u.is_empty()).map(str::to_owned);
    (page_id, user)
}

/// Prefer the results page's `datasyncId`; fall back to the account menu's
/// `responseContext.datasyncId` when the results page had none.
fn merge_datasync(html_raw: Option<&str>, menu_raw: Option<&str>) -> (Option<String>, Option<String>) {
    let html = html_raw.map(parse_datasync_id).unwrap_or((None, None));
    if html.1.is_some() {
        html
    } else {
        menu_raw.map(parse_datasync_id).unwrap_or((None, None))
    }
}

/// Outcome of the fallback `account/account_menu` request when the results page lacked
/// `USER_SESSION_ID`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuCheck {
    /// The account menu carried `activeAccountHeaderRenderer`.
    SignedIn,
    /// The account menu had no `activeAccountHeaderRenderer`.
    SignedOut,
    /// The reply wasn't an account menu at all.
    NotAnAccountMenu,
    /// The request was rejected with HTTP 401.
    Unauthorized,
    /// The cookies have no SAPISID, so the menu can't be asked.
    NoAuthCookie,
    /// Any other request failure (timeout, 429, 5xx, network error).
    Failed,
}

/// Ask YouTube Music's account menu whether `session` is signed in: the outcome, the
/// reply's visitor data and raw `datasyncId`, and the error if the request failed.
async fn check_menu(session: &Session, http: &reqwest::Client) -> (MenuCheck, Option<String>, Option<String>, Option<anyhow::Error>) {
    if !session.has_auth_cookie() {
        return (MenuCheck::NoAuthCookie, None, None, None);
    }
    match session.account_menu(http).await {
        Ok(menu) => {
            let check = match webmusic::menu_signed_in(&menu) {
                Some(true) => MenuCheck::SignedIn,
                Some(false) => MenuCheck::SignedOut,
                None => MenuCheck::NotAnAccountMenu,
            };
            (check, response_visitor(&menu).map(str::to_owned), response_datasync(&menu).map(str::to_owned), None)
        }
        Err(e) => (menu_error_kind(&e), None, None, Some(e)),
    }
}

/// Classify a failed `account/account_menu` request: only HTTP 401 means signed out.
fn menu_error_kind(e: &anyhow::Error) -> MenuCheck {
    if e.downcast_ref::<reqwest::Error>().and_then(reqwest::Error::status) == Some(reqwest::StatusCode::UNAUTHORIZED) {
        MenuCheck::Unauthorized
    } else {
        MenuCheck::Failed
    }
}

/// How [`Api::session_from_cookie`] decided whether a cookie is signed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CookieCheck {
    /// The youtube.com results page carried `USER_SESSION_ID`.
    ResultsPage,
    /// The results page lacked `USER_SESSION_ID`, but YouTube Music's account menu confirmed sign-in.
    AccountMenu,
    /// Confirmed signed out (signed-out menu, HTTP 401 or cookies without SAPISID).
    NotSignedIn,
    /// Fallback couldn't decide; propagate as an ordinary error so `check_session` won't sign out.
    Error,
}

/// The results page's own marker is enough; only when it's missing does YouTube Music's
/// account menu decide. A failed or unrecognized reply is an error, not proof of sign-out.
fn cookie_check(has_marker: bool, menu: Option<MenuCheck>) -> CookieCheck {
    if has_marker {
        CookieCheck::ResultsPage
    } else {
        match menu {
            Some(MenuCheck::SignedIn) => CookieCheck::AccountMenu,
            Some(MenuCheck::SignedOut | MenuCheck::Unauthorized | MenuCheck::NoAuthCookie) => CookieCheck::NotSignedIn,
            Some(MenuCheck::NotAnAccountMenu | MenuCheck::Failed) | None => CookieCheck::Error,
        }
    }
}

/// youtube.com, loaded with the cookies, didn't show a signed-in page.
#[derive(Debug)]
pub struct NotSignedIn;

impl std::fmt::Display for NotSignedIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("YouTube didn't recognise a signed-in session in those cookies")
    }
}

impl std::error::Error for NotSignedIn {}

/// Whether YouTube answered as signed out.
pub fn logged_out(v: &Value) -> bool {
    v["responseContext"]["serviceTrackingParams"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["params"].as_array().into_iter().flatten())
        .any(|p| p["key"] == "logged_in" && p["value"] == "0")
}

#[derive(Debug)]
pub struct ApiError {
    pub status: u16,
    pub msg: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.status, self.msg.is_empty()) {
            (401, _) => f.write_str(crate::tr!("backend-signed-out")),
            // A string, so it isn't written as a number of the language (with separators).
            (_, true) => f.write_str(&crate::tr!("backend-http-status", status = self.status.to_string())),
            (_, false) => f.write_str(&crate::tr!("backend-http-status-message", status = self.status.to_string(), message = self.msg.as_str())),
        }
    }
}

impl std::error::Error for ApiError {}

fn is_retryable(e: &anyhow::Error) -> bool {
    match e.downcast_ref::<ApiError>() {
        Some(a) => a.status == 400 || a.status == 403 || a.status == 429 || a.status >= 500,
        // Not a failed connect: offline, every try fails the same way and only holds the
        // page up (about 15 s on Windows, where each refused connect takes 2 s). The page
        // says so at once, and reloads by itself once YouTube Music answers again.
        None => e.downcast_ref::<reqwest::Error>().is_some_and(reqwest::Error::is_timeout),
    }
}

/// Whether music.youtube.com answers at all through `http`, whatever it says: what
/// `Req::Reachable` asks. Offline, the connect fails at once; a slow line gets as long
/// as any request has to reach it, or the page would never come back by itself (#777).
pub async fn reachable(http: &reqwest::Client) -> bool {
    http.head(ORIGIN).timeout(crate::proxy::CONNECT + Duration::from_secs(5)).send().await.is_ok()
}

/// Whether music.youtube.com is offered through `http`: its "not available in your
/// area" stub is a couple of KB, so a few KB of the page tell. An exit is picked for the
/// app's page, so one whose answer says nothing sure isn't picked either.
pub async fn offered_through(http: &reqwest::Client) -> bool {
    offered(http).await.ok().flatten().unwrap_or(false)
}

/// Whether music.youtube.com is offered through `http`: `Some(false)` only for the "not
/// available" stub itself, `None` when the answer says nothing sure (it failed, or is a
/// short page that isn't the stub, a proxy's own say: #1224). Fails with [`BotCheck`] when
/// Google's bot check stopped it: that isn't the region's answer either.
pub async fn offered(http: &reqwest::Client) -> anyhow::Result<Option<bool>> {
    let req = http.get(ORIGIN).header("User-Agent", webmusic::UA).header("Cookie", CONSENT).header("Accept-Language", "en");
    let mut resp = match req.timeout(Duration::from_secs(15)).send().await {
        Ok(resp) => resp,
        Err(e) if crate::proxy::hit_bot_check(&e) => anyhow::bail!(BotCheck),
        Err(_) => return Ok(None),
    };
    let mut head = Vec::new();
    let mut whole = false;
    while head.len() < 16 * 1024 {
        match resp.chunk().await {
            Ok(Some(b)) => head.extend_from_slice(&b),
            Ok(None) => {
                whole = true;
                break;
            }
            Err(_) => return Ok(None),
        }
    }
    Ok(page_offered(&String::from_utf8_lossy(&head), whole, resp.status().is_success()))
}

/// What the first few KB of music.youtube.com's answer say (see [`offered`]): `whole`, it
/// ended there; `ok`, it came with a success status. More than a few KB is the app's page.
fn page_offered(head: &str, whole: bool, ok: bool) -> Option<bool> {
    if whole && is_region_stub(head) {
        Some(false)
    } else if !whole && ok {
        Some(true)
    } else {
        None
    }
}

/// The text between `start` and the next `end`.
/// The signed-in session itself was turned away (signed out, or refused even after the
/// retries): a page anyone can see may still come asked signed out.
pub fn session_refused(e: &anyhow::Error) -> bool {
    e.downcast_ref::<ApiError>().is_some_and(|a| a.status == 401 || a.status == 403)
}

fn is_refused(e: &anyhow::Error) -> bool {
    e.downcast_ref::<ApiError>().is_some_and(is_throttled)
}

/// The service answered that it can't take requests just now (502, 503, 504). Not 500:
/// that one may have got part-way through a request that changes something.
fn is_server_unavailable(e: &anyhow::Error) -> bool {
    e.downcast_ref::<ApiError>().is_some_and(|a| matches!(a.status, 502..=504))
}

/// What a signed-in request is sent again for.
fn is_signed_in_retryable(e: &anyhow::Error) -> bool {
    is_refused(e) || is_server_unavailable(e)
}

/// A 403 while YouTube limits requests comes with no message; one that says the caller
/// lacks permission (someone else's playlist, say) won't change by waiting.
fn is_throttled(e: &ApiError) -> bool {
    e.status == 403 && !e.msg.to_ascii_lowercase().contains("permission")
}

pub fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)?;
    Some(&s[i..i + j])
}

/// The system's IANA time zone and current UTC offset, sent with every request the
/// way the web client does (YouTube Music uses them for "Today", history and charts).
fn local_tz() -> (String, i32) {
    let name = localzone::get_local_zone().unwrap_or_else(|| "UTC".into());
    (name, utc_offset_minutes())
}

#[cfg(windows)]
pub(crate) fn utc_offset_minutes() -> i32 {
    #[repr(C)]
    struct SystemTime([u16; 8]);
    #[repr(C)]
    struct TimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SystemTime,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SystemTime,
        daylight_bias: i32,
    }
    unsafe extern "system" {
        fn GetTimeZoneInformation(info: *mut TimeZoneInformation) -> u32;
    }
    // SAFETY: a plain out-parameter struct with the documented layout.
    unsafe {
        let mut info: TimeZoneInformation = std::mem::zeroed();
        match GetTimeZoneInformation(&mut info) {
            1 => -(info.bias + info.standard_bias),
            2 => -(info.bias + info.daylight_bias),
            0 => -info.bias,
            _ => 0,
        }
    }
}

#[cfg(unix)]
pub(crate) fn utc_offset_minutes() -> i32 {
    // SAFETY: localtime_r fills the out-parameter from a valid time_t.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() { 0 } else { (tm.tm_gmtoff / 60) as i32 }
    }
}

/// music.youtube.com's page on this machine: each read gives a new visitor ID ("id-1", "id-2"
/// and so on), or an error while it's `down`, or the "not available" stub while it's a `stub`.
#[cfg(test)]
pub struct TestPage {
    reads: std::sync::atomic::AtomicU32,
    down: std::sync::atomic::AtomicBool,
    stub: std::sync::atomic::AtomicBool,
    dir: PathBuf,
}

#[cfg(test)]
impl TestPage {
    /// An `Api` that reads it, with nothing kept yet.
    pub async fn api() -> (Api, Arc<Self>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = std::env::temp_dir().join(format!("ytm-rs-visitor-page-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = Api { page: format!("http://{}/", listener.local_addr().unwrap()).leak(), ..Api::new(&dir) };
        let page = Arc::new(Self { reads: Default::default(), down: Default::default(), stub: Default::default(), dir });
        let this = Arc::downgrade(&page);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let _ = socket.read(&mut [0; 4096]).await;
                let Some(this) = this.upgrade() else { return };
                let read = this.reads.fetch_add(1, Relaxed) + 1;
                let (status, body) = if this.down.load(Relaxed) {
                    ("500 Internal Server Error", String::new())
                } else if this.stub.load(Relaxed) {
                    ("200 OK", "<html><body>YouTube Music is not available in your area</body></html>".to_owned())
                } else {
                    ("200 OK", format!(r#"{{"INNERTUBE_CONTEXT_GL":"US","VISITOR_DATA":"id-{read}"}}"#))
                };
                let _ = socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
            }
        });
        (api, page)
    }

    /// How often it was read.
    pub fn reads(&self) -> u32 {
        self.reads.load(Relaxed)
    }
}

#[cfg(test)]
impl Drop for TestPage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a short page that is none of the others counts as the region's "not available"
    /// stub: not Google's bot check, a consent page or an empty answer (#1100).
    #[test]
    fn short_pages_are_told_apart() {
        let kind = |html: &str, consent: bool| {
            let e = short_page(html, consent);
            (e.is::<BotCheck>(), e.is::<Unavailable>())
        };
        assert_eq!(kind("<html><body>YouTube Music isn't available in your country</body></html>", false), (false, true));
        assert_eq!(kind(r#"<form action="https://www.google.com/sorry/index" method="get">"#, false), (true, false));
        assert_eq!(kind("Our systems have detected Unusual Traffic from your computer network.", false), (true, false));
        assert_eq!(kind(r#"<div class="g-recaptcha"></div>"#, false), (true, false));
        assert_eq!(kind("<html><body>Before you continue to YouTube</body></html>", true), (false, false));
        assert_eq!(kind(" \n", false), (false, false));
        assert_eq!(kind("<html><body>YouTube Music is not available in your area</body></html>", false), (false, true));
    }

    /// A short page the app doesn't recognise (a proxy's own page, a challenge in another
    /// form) isn't the region's answer: it doesn't stop every request (#1224).
    #[test]
    fn an_unrecognised_short_page_blocks_nothing() {
        for html in ["<html><head><title>Redirecting</title></head><body>Please wait</body></html>", "<html><body>403 Forbidden</body></html>"] {
            let e = short_page(html, false);
            assert!(e.is::<ShortPage>(), "{html}");
            assert!(!e.is::<Unavailable>() && !e.is::<BotCheck>(), "{html}");
        }
        // Google's bot check is still told as one.
        assert!(short_page(r#"<a href="https://www.google.com/sorry/index">"#, false).is::<BotCheck>());
        // Told apart through the detail the log adds.
        let e = short_page("<html><body>YouTube Music is not available in your area</body></html>", false).context("music.youtube.com sent a short page");
        assert!(e.is::<Unavailable>());
    }

    #[test]
    fn the_region_stub_by_its_words() {
        assert!(is_region_stub("<html><body>YouTube Music isn't available in your country</body></html>"));
        assert!(is_region_stub("<p>YouTube Music is NOT available in your country.</p>"));
        assert!(is_region_stub("<p>Not available in your area</p>"));
        // However the page writes its apostrophe.
        assert!(is_region_stub("<p>YouTube Music isn&#39;t available in your country</p>"));
        assert!(is_region_stub("<p>YouTube Music isn&#x27;t available in your country</p>"));
        assert!(is_region_stub("<p>YouTube Music isn\u{2019}t available in your country</p>"));
        assert!(!is_region_stub("<html><body>Access denied by your network administrator</body></html>"));
        assert!(!is_region_stub("<html><head><title>Redirecting</title></head><body>Please wait</body></html>"));
        assert!(!is_region_stub(""));
    }

    /// Settings › Network's test says a proxy's country lacks YouTube Music only on the stub
    /// itself: a page of the proxy's own isn't that answer (#1224).
    #[test]
    fn what_the_head_of_the_page_says() {
        let stub = "<html><body>YouTube Music is not available in your area</body></html>";
        assert_eq!(page_offered(stub, true, true), Some(false));
        assert_eq!(page_offered(stub, true, false), Some(false));
        assert_eq!(page_offered("<html><body>Proxy error</body></html>", true, true), None);
        assert_eq!(page_offered("", true, true), None);
        // More than a few KB: the app's page.
        assert_eq!(page_offered("<!DOCTYPE html><html>", false, true), Some(true));
        assert_eq!(page_offered("<!DOCTYPE html><html>", false, false), None);
    }

    #[test]
    fn page_titles_for_the_log() {
        assert_eq!(page_title("<html><head><TITLE lang=en>\n  Access  denied </title></head>").as_deref(), Some("Access denied"));
        assert_eq!(page_title("<html><title></title></html>"), None);
        assert_eq!(page_title("<html><body>no title</body></html>"), None);
        assert_eq!(page_title(&format!("<title>{}</title>", "x".repeat(300))).map(|t| t.len()), Some(120));
    }

    #[test]
    fn visitor_data_from_an_innertube_answer() {
        let v = json!({"responseContext": {"visitorData": "CgtBQkNERUZHSElKSyiAgICABg%3D%3D", "serviceTrackingParams": []}, "contents": []});
        assert_eq!(response_visitor(&v), Some("CgtBQkNERUZHSElKSyiAgICABg%3D%3D"));
        assert_eq!(response_visitor(&json!({"responseContext": {"visitorData": ""}})), None);
        assert_eq!(response_visitor(&json!({"responseContext": {}})), None);
    }

    /// When a visitor ID kept at `now` counts as read: about ten minutes before the page
    /// is due again, never later than `now`.
    fn retry_at(now: u64) -> u64 {
        (now + KEPT_VISITOR_RETRY).saturating_sub(refresh_secs()).min(now)
    }

    /// A visitor ID from an answer is kept and saved when the page gave none, never over
    /// the page's own.
    #[tokio::test]
    async fn a_visitor_id_from_an_answer_is_kept() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-keep-visitor-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let api = Api::new(&dir);
        let before = crate::unix_secs();
        api.keep_visitor("from-answer").await;
        let after = crate::unix_secs();
        let kept = api.web.lock().await.clone().unwrap();
        assert_eq!((kept.visitor_data.as_str(), kept.version.as_str()), ("from-answer", FALLBACK_VERSION));
        // The page is read again in about ten minutes, not at the next 30 s backoff's end,
        // and never counted as read in the future.
        assert!((retry_at(before)..=retry_at(after)).contains(&kept.at), "{}", kept.at);
        assert!(kept.at <= after, "{}", kept.at);
        assert_eq!(Api::new(&dir).web.lock().await.as_ref().map(|w| w.visitor_data.clone()).as_deref(), Some("from-answer"));
        api.keep_visitor("another").await;
        assert_eq!(api.web.lock().await.as_ref().unwrap().visitor_data, "from-answer");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A page read that fails with a visitor ID kept is tried again in about ten minutes,
    /// not every 30 s; without one, only the 30 s backoff holds it.
    #[tokio::test]
    async fn a_failed_read_with_a_visitor_id_waits_ten_minutes() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-read-failed-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let api = Api::new(&dir);
        let before = crate::unix_secs();
        let mut slot = None;
        api.read_failed(&mut slot, false);
        assert!(slot.is_none() && !dir.join("ytmapi.json").exists());
        // Timed when the read failed, not when it began.
        assert!((before..=crate::unix_secs()).contains(&api.failed_at.load(Relaxed)));
        assert!(!api.page_failed.load(Relaxed));
        let mut slot = Some(Web { version: "1.2".into(), visitor_data: "kept".into(), at: 0 });
        let before = crate::unix_secs();
        api.read_failed(&mut slot, true);
        let after = crate::unix_secs();
        assert!(api.page_failed.load(Relaxed));
        let w = slot.unwrap();
        assert_eq!((w.version.as_str(), w.visitor_data.as_str()), ("1.2", "kept"));
        assert!((retry_at(before)..=retry_at(after)).contains(&w.at), "{}", w.at);
        assert!(w.at <= after, "{}", w.at);
        // Saved as it's kept.
        let saved = Api::new(&dir).web.lock().await.clone();
        assert_eq!(saved.map(|s| (s.visitor_data, s.at)), Some(("kept".to_owned(), w.at)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two streams refused with the same visitor ID at once, the audio and the video say:
    /// the page is read once, and both get the ID it gave, which is kept.
    #[tokio::test]
    async fn a_refused_visitor_id_is_replaced_once() {
        let (api, page) = TestPage::api().await;
        assert_eq!(api.visitor_data(false).await.unwrap(), "id-1");
        let (audio, video) = tokio::join!(api.other_visitor("id-1"), api.other_visitor("id-1"));
        assert_eq!((audio.as_str(), video.as_str(), page.reads()), ("id-2", "id-2", 2));
        // One refused later, made with the old one still, takes the new one too.
        assert_eq!((api.other_visitor("id-1").await.as_str(), page.reads()), ("id-2", 2));
        assert_eq!(Api::new(&page.dir).visitor_data(false).await.unwrap(), "id-2");
        // That one refused in its turn is another matter.
        assert_eq!((api.other_visitor("id-2").await.as_str(), page.reads()), ("id-3", 3));
    }

    #[tokio::test]
    async fn a_refused_visitor_id_stays_where_theres_no_other() {
        let (api, page) = TestPage::api().await;
        api.visitor_data(false).await.unwrap();
        page.down.store(true, Relaxed);
        assert_eq!((api.other_visitor("id-1").await.as_str(), page.reads()), ("id-1", 2));
        // Nor is the page read for each try while it was only just found down.
        assert_eq!((api.other_visitor("id-1").await.as_str(), page.reads()), ("id-1", 2));
        assert_eq!(api.visitor_data(false).await.unwrap(), "id-1");
    }

    /// A file refused where the page is the "not available" stub by now stops nothing else;
    /// the stub read for any other reason does, as ever.
    #[tokio::test]
    async fn a_page_read_for_a_refused_file_doesnt_stop_the_app() {
        let (api, page) = TestPage::api().await;
        api.visitor_data(false).await.unwrap();
        page.stub.store(true, Relaxed);
        // As if asked over IPv6 just now, so it isn't here: that's the real YouTube.
        api.ipv6_asked.store(crate::unix_secs(), Relaxed);
        assert_eq!((api.other_visitor("id-1").await.as_str(), page.reads()), ("id-1", 2));
        assert!(!api.unavailable.load(Relaxed));
        // It was taken for the stub: any other failed read is backed off from.
        assert_eq!(api.failed_at.load(Relaxed), 0);
        assert_eq!((api.visitor_data(true).await.unwrap().as_str(), page.reads()), ("id-1", 3));
        assert!(api.unavailable.swap(false, Relaxed));
        // The page was due anyway.
        api.web.lock().await.as_mut().unwrap().at = 0;
        assert_eq!((api.other_visitor("id-1").await.as_str(), page.reads()), ("id-1", 4));
        assert!(api.unavailable.load(Relaxed));
    }

    #[test]
    fn session_refusals() {
        let api = |status| anyhow::Error::new(ApiError { status, msg: String::new() });
        assert!(session_refused(&api(401)));
        assert!(session_refused(&api(403)));
        // Not about the session: asking signed out wouldn't help.
        assert!(!session_refused(&api(400)));
        assert!(!session_refused(&api(500)));
        assert!(!session_refused(&anyhow::anyhow!("YouTube Music returned an empty artist page")));
    }

    #[test]
    fn signed_in_requests_retry_when_the_service_is_unavailable() {
        let api = |status| anyhow::Error::new(ApiError { status, msg: String::new() });
        for status in [502, 503, 504] {
            assert!(is_server_unavailable(&api(status)), "{status}");
            assert!(is_signed_in_retryable(&api(status)), "{status}");
        }
        // 500 may have changed something already; the others aren't about availability.
        for status in [400, 401, 403, 429, 500, 501] {
            assert!(!is_server_unavailable(&api(status)), "{status}");
        }
        assert!(!is_signed_in_retryable(&api(500)));
        assert!(!is_signed_in_retryable(&api(400)));
        assert!(!is_signed_in_retryable(&api(429)));
        // A throttling 403 still is, and an unavailable service isn't a refusal.
        assert!(is_signed_in_retryable(&api(403)));
        assert!(!is_refused(&api(503)));
        assert!(!is_server_unavailable(&anyhow::anyhow!("connection reset")));
    }

    #[test]
    fn an_account_taken_at_an_old_epoch_is_refused() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-account-at-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let api = Api::new(&dir);
        let epoch = api.epoch();
        assert!(api.account_at(epoch).unwrap().is_none(), "signed out, nothing to go as");
        api.sign_out();
        assert!(api.account_at(epoch).is_err(), "a sign-in or channel switch since refuses it");
        assert!(api.account_at(api.epoch()).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stray_refusals_dont_pause_everything() {
        let api = Api::new(&std::env::temp_dir().join("ytm-rs-pause-test"));
        for _ in 0..5 {
            api.refused("search");
        }
        assert!(!api.limited(), "a few refusals only retry the requests refused");
        api.refused("search");
        assert!(api.limited(), "a long run pauses them all");
        let wait = api.paused_until.load(Relaxed) - crate::unix_ms();
        assert!((4_000..=5_000).contains(&wait), "{wait}");
        // Nothing past 40 s, however long it goes on.
        for _ in 0..10 {
            api.refused("search");
        }
        assert!(api.paused_until.load(Relaxed) - crate::unix_ms() <= 40_000);
        // Not permission errors.
        assert!(!is_throttled(&ApiError { status: 403, msg: "The caller does not have permission".into() }));
        assert!(is_throttled(&ApiError { status: 403, msg: String::new() }));
    }

    #[test]
    fn between_finds_ytcfg_values() {
        let html = r#"ytcfg.set({"INNERTUBE_CLIENT_VERSION":"1.20261006.10.00","VISITOR_DATA":"Cgt4eXo%3D"});"#;
        assert_eq!(between(html, "\"INNERTUBE_CLIENT_VERSION\":\"", "\""), Some("1.20261006.10.00"));
        assert_eq!(between(html, "\"VISITOR_DATA\":\"", "\""), Some("Cgt4eXo%3D"));
        assert_eq!(between(html, "\"MISSING\":\"", "\""), None);
    }

    async fn menu_status_error(status: u16) -> anyhow::Error {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let _ = stream.read(&mut buf).await;
            let resp = format!("HTTP/1.1 {status} Test\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(resp.as_bytes()).await;
        });
        let err = reqwest::Client::new()
            .get(format!("http://{addr}/"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap_err();
        server.await.unwrap();
        anyhow::Error::new(err)
    }

    #[test]
    fn cookie_check_keeps_results_page_marker() {
        assert_eq!(cookie_check(true, None), CookieCheck::ResultsPage);
        assert_eq!(cookie_check(true, Some(MenuCheck::SignedOut)), CookieCheck::ResultsPage);
        assert_eq!(cookie_check(true, Some(MenuCheck::Unauthorized)), CookieCheck::ResultsPage);
        assert_eq!(cookie_check(true, Some(MenuCheck::Failed)), CookieCheck::ResultsPage);
    }

    #[test]
    fn cookie_check_menu_signed_in() {
        assert_eq!(cookie_check(false, Some(MenuCheck::SignedIn)), CookieCheck::AccountMenu);
    }

    #[test]
    fn cookie_check_menu_signed_out() {
        assert_eq!(cookie_check(false, Some(MenuCheck::SignedOut)), CookieCheck::NotSignedIn);
    }

    #[test]
    fn cookie_check_menu_not_an_account_menu() {
        assert_eq!(cookie_check(false, Some(MenuCheck::NotAnAccountMenu)), CookieCheck::Error);
        assert_eq!(cookie_check(false, None), CookieCheck::Error);
    }

    #[tokio::test]
    async fn cookie_check_menu_unauthorized() {
        let err = menu_status_error(401).await;
        let kind = menu_error_kind(&err);
        assert_eq!(kind, MenuCheck::Unauthorized);
        assert_eq!(cookie_check(false, Some(kind)), CookieCheck::NotSignedIn);
    }

    #[tokio::test]
    async fn cookie_check_menu_no_auth_cookie() {
        let session = Session::new("SID=x; HSID=y".to_owned(), 0, None);
        let (check, _, _, error) = check_menu(&session, &reqwest::Client::new()).await;
        assert_eq!(check, MenuCheck::NoAuthCookie);
        assert!(error.is_none());
        assert_eq!(cookie_check(false, Some(check)), CookieCheck::NotSignedIn);
    }

    #[tokio::test]
    async fn cookie_check_menu_other_failure() {
        for status in [429, 500, 503] {
            let err = menu_status_error(status).await;
            let kind = menu_error_kind(&err);
            assert_eq!(kind, MenuCheck::Failed, "status {status}");
            assert_eq!(cookie_check(false, Some(kind)), CookieCheck::Error, "status {status}");
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            if let Ok((_stream, _)) = listener.accept().await {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
        let err = anyhow::Error::new(
            reqwest::Client::new()
                .get(format!("http://{addr}/"))
                .timeout(Duration::from_millis(100))
                .send()
                .await
                .unwrap_err(),
        );
        assert!(err.downcast_ref::<reqwest::Error>().is_some_and(reqwest::Error::is_timeout));
        let kind = menu_error_kind(&err);
        assert_eq!(kind, MenuCheck::Failed);
        assert_eq!(cookie_check(false, Some(kind)), CookieCheck::Error);
        server.abort();
    }

    #[test]
    fn datasync_id_parsing_and_merge_precedence() {
        assert_eq!(parse_datasync_id("111||222"), (Some("111".into()), Some("222".into())));
        assert_eq!(parse_datasync_id("222||"), (None, Some("222".into())));
        assert_eq!(parse_datasync_id("no-separator"), (None, None));
        assert_eq!(parse_datasync_id("||"), (None, None));
        assert_eq!(parse_datasync_id(""), (None, None));

        // Results page wins when it has a valid datasyncId (even own channel with no page_id).
        assert_eq!(merge_datasync(Some("111||222"), Some("333||444")), (Some("111".into()), Some("222".into())));
        assert_eq!(merge_datasync(Some("222||"), Some("333||444")), (None, Some("222".into())));
        // Account menu fills in when the results page has none or an unusable value.
        assert_eq!(merge_datasync(None, Some("333||444")), (Some("333".into()), Some("444".into())));
        assert_eq!(merge_datasync(None, Some("444||")), (None, Some("444".into())));
        assert_eq!(merge_datasync(Some("invalid"), Some("333||444")), (Some("333".into()), Some("444".into())));
        assert_eq!(merge_datasync(None, None), (None, None));

        let v = json!({"responseContext": {"datasyncId": "333||444"}});
        assert_eq!(response_datasync(&v), Some("333||444"));
        assert_eq!(response_datasync(&json!({"responseContext": {"datasyncId": ""}})), None);
        assert_eq!(response_datasync(&json!({"responseContext": {}})), None);
    }

    #[test]
    fn sign_in_and_out_reset_session_state() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-reset-session-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let api = Api::new(&dir);
        api.signed_out.store(true, Relaxed);
        api.rotated_at.store(123_456, Relaxed);
        api.refusals.store(7, Relaxed);
        api.paused_until.store(u64::MAX, Relaxed);
        api.sign_out();
        assert!(!api.take_signed_out());
        assert_eq!(api.rotated_at.load(Relaxed), 0);
        assert_eq!(api.refusals.load(Relaxed), 0);
        assert!(!api.limited());

        api.signed_out.store(true, Relaxed);
        api.rotated_at.store(999_999, Relaxed);
        api.sign_in(Session::new("SAPISID=abc".into(), 0, None));
        assert!(!api.take_signed_out());
        assert_eq!(api.rotated_at.load(Relaxed), 0);
        api.sign_out();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
