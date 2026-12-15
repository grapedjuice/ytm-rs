//! Settings › Network › DNS: DNS-over-HTTPS (RFC 8484) resolution.
//!
//! When enabled (and no external proxy is active), ytm-rs resolves hostnames through the
//! chosen DoH provider instead of the OS resolver: HTTP clients (`reqwest`), Listen
//! together's WebSocket, and (via `proxy`'s loopback CONNECT relay) the sign-in webview
//! windows and `yt-dlp`.
//!
//! Fallback policy: fail visibly both at startup and at runtime. If a DoH setting is
//! enabled and the resolver cannot initialize or the DoH server cannot answer, lookups
//! return an error rather than silently falling back to the OS resolver. Only IP
//! literals, `localhost`, and `.local` (mDNS/AirPlay) names bypass DoH.
//!
//! Presets carry bootstrap IP addresses so reaching the DoH server itself never depends
//! on the system resolver. The setting is read once at launch; a change applies after a
//! restart, and the Network page's connection test tries the selected setting before
//! restarting.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail, ensure};

/// DNS wire-format constants (RFC 1035 / RFC 8484).
const TYPE_A: u16 = 1;
const TYPE_CNAME: u16 = 5;
const TYPE_AAAA: u16 = 28;
const CLASS_IN: u16 = 1;
const DOH_MIME: &str = "application/dns-message";
const VAULT: &str = "dns";

/// Maximum DoH response body size accepted (64 KiB, RFC 1035 message limit).
const MAX_DOH_RESPONSE: usize = 64 * 1024;
const MAX_REDIRECTS: usize = 5;
const MAX_CNAME_HOPS: usize = 16;

/// TTL bounds and cache cap so memory stays small over long sessions.
const MIN_TTL: u64 = 30;
const MAX_TTL: u64 = 3600;
const DEFAULT_TTL: u64 = 300;
const MAX_CACHE_ENTRIES: usize = 512;

/// Timeouts for a single DoH lookup.
const DOH_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const DOH_TIMEOUT: Duration = Duration::from_secs(8);

const CLOUDFLARE_URL: &str = "https://cloudflare-dns.com/dns-query";
const CLOUDFLARE_BOOTSTRAP: &[IpAddr] = &[
    IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
    IpAddr::V4(Ipv4Addr::new(1, 0, 0, 1)),
    IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111)),
    IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1001)),
];

const GOOGLE_URL: &str = "https://dns.google/dns-query";
const GOOGLE_BOOTSTRAP: &[IpAddr] = &[
    IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
    IpAddr::V4(Ipv4Addr::new(8, 8, 4, 4)),
    IpAddr::V6(Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888)),
    IpAddr::V6(Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8844)),
];

const QUAD9_URL: &str = "https://dns.quad9.net/dns-query";
const QUAD9_BOOTSTRAP: &[IpAddr] = &[
    IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
    IpAddr::V4(Ipv4Addr::new(149, 112, 112, 112)),
    IpAddr::V6(Ipv6Addr::new(0x2620, 0x00fe, 0, 0, 0, 0, 0, 0x00fe)),
    IpAddr::V6(Ipv6Addr::new(0x2620, 0x00fe, 0, 0, 0, 0, 0, 0x0009)),
];

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Setting {
    #[default]
    System,
    Cloudflare,
    Google,
    Quad9,
    Custom(String),
}

impl Setting {
    pub fn label(&self) -> &'static str {
        match self {
            Setting::System => crate::tr!("settings-dns-system"),
            Setting::Cloudflare => crate::tr!("settings-dns-cloudflare"),
            Setting::Google => crate::tr!("settings-dns-google"),
            Setting::Quad9 => crate::tr!("settings-dns-quad9"),
            Setting::Custom(_) => crate::tr!("settings-custom"),
        }
    }

    /// All choices shown in Settings › Network › DNS.
    pub fn choices() -> [Setting; 5] {
        [
            Setting::System,
            Setting::Cloudflare,
            Setting::Google,
            Setting::Quad9,
            Setting::Custom(String::new()),
        ]
    }

    /// The DoH endpoint this setting uses, or `None` for the OS resolver.
    pub fn endpoint(&self) -> Option<Endpoint> {
        match self {
            Setting::System => None,
            Setting::Cloudflare => Some(Endpoint {
                url: url::Url::parse(CLOUDFLARE_URL).expect("valid preset DoH URL"),
                bootstrap: CLOUDFLARE_BOOTSTRAP,
            }),
            Setting::Google => Some(Endpoint {
                url: url::Url::parse(GOOGLE_URL).expect("valid preset DoH URL"),
                bootstrap: GOOGLE_BOOTSTRAP,
            }),
            Setting::Quad9 => Some(Endpoint {
                url: url::Url::parse(QUAD9_URL).expect("valid preset DoH URL"),
                bootstrap: QUAD9_BOOTSTRAP,
            }),
            Setting::Custom(u) => parse(u).ok().map(|url| Endpoint { url, bootstrap: &[] }),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Endpoint {
    pub url: url::Url,
    pub bootstrap: &'static [IpAddr],
}

/// Format a DoH URL for logs without its path, query, or fragment (custom providers
/// such as NextDNS or Control D embed account tokens in the path).
pub fn redact(u: &url::Url) -> String {
    let host = u.host_str().unwrap_or_default();
    match u.port() {
        Some(port) => format!("{}://{host}:{port}", u.scheme()),
        None => format!("{}://{host}", u.scheme()),
    }
}

static ACTIVE: OnceLock<Setting> = OnceLock::new();
static RESOLVER: OnceLock<Option<Resolver>> = OnceLock::new();

/// Read the DNS setting once at launch. Call before `proxy::init` so HTTP clients pick it up.
pub fn init(data_dir: &Path) {
    let s = load(data_dir);
    if let Some(ep) = s.endpoint() {
        log::info!("dns: DoH ({})", redact(&ep.url));
    }
    let _ = ACTIVE.set(s);
}

/// The setting in effect for this run.
pub fn active() -> &'static Setting {
    ACTIVE.get_or_init(Setting::default)
}

/// Whether this run has a DoH setting configured (as opposed to system DNS).
pub fn in_use() -> bool {
    !matches!(active(), Setting::System)
}

/// The shared DoH resolver for this run, or `None` when using system DNS.
/// If initialization fails, returns a resolver that fails every lookup visibly rather
/// than silently falling back to the OS resolver.
pub fn resolver() -> Option<Resolver> {
    RESOLVER
        .get_or_init(|| match active() {
            Setting::System => None,
            s => match resolver_for(s) {
                Ok(r) => r,
                Err(e) => {
                    let msg = format!("{e:#}");
                    log::warn!("dns: DoH resolver failed to initialize: {msg}");
                    Some(Resolver::failed(msg))
                }
            },
        })
        .clone()
}

/// Build a one-off resolver for `s` (used by the Settings › Network connection test).
pub fn resolver_for(s: &Setting) -> anyhow::Result<Option<Resolver>> {
    if let Setting::Custom(u) = s {
        parse(u)?;
    }
    let Some(ep) = s.endpoint() else {
        return Ok(None);
    };
    Ok(Some(Resolver::new(ep)?))
}

pub fn load(data_dir: &Path) -> Setting {
    let text = std::fs::read_to_string(data_dir.join("dns")).unwrap_or_default();
    let mut lines = text.lines();
    match lines.next().unwrap_or_default().trim() {
        "cloudflare" => Setting::Cloudflare,
        "google" => Setting::Google,
        "quad9" => Setting::Quad9,
        "custom" => {
            // Custom DoH URLs can carry account tokens in the path, so they live in the
            // OS credential store (with a read fallback for any plain line saved earlier).
            let url = crate::vault::get(VAULT, data_dir)
                .and_then(|b| String::from_utf8(b).ok())
                .or_else(|| lines.next().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()))
                .unwrap_or_default();
            if parse(&url).is_err() {
                log::warn!("dns: saved custom DoH setting is invalid or missing from the credential store");
            }
            Setting::Custom(url)
        }
        _ => Setting::System,
    }
}

pub fn save(data_dir: &Path, s: &Setting) -> anyhow::Result<()> {
    let mode = match s {
        Setting::System => "system",
        Setting::Cloudflare => "cloudflare",
        Setting::Google => "google",
        Setting::Quad9 => "quad9",
        Setting::Custom(u) => {
            let u = u.trim();
            parse(u)?;
            crate::vault::set(VAULT, data_dir, u.as_bytes())?;
            "custom"
        }
    };
    if !matches!(s, Setting::Custom(_)) {
        crate::vault::delete(VAULT, data_dir);
    }
    std::fs::write(data_dir.join("dns"), mode)?;
    Ok(())
}

/// Check a custom DoH URL: must be `https://` with a host and no embedded credentials.
pub fn parse(s: &str) -> anyhow::Result<url::Url> {
    let s = s.trim();
    anyhow::ensure!(!s.is_empty(), BadAddress::NotOne);
    let u = url::Url::parse(s).map_err(|_| BadAddress::NotOne)?;
    anyhow::ensure!(u.scheme() == "https", BadAddress::Scheme);
    anyhow::ensure!(u.host_str().is_some_and(|h| !h.is_empty()), BadAddress::NoHost);
    anyhow::ensure!(u.username().is_empty() && u.password().is_none(), BadAddress::NotOne);
    Ok(u)
}

/// Why a custom DoH address is invalid, formatted in the active language only when shown.
#[derive(Debug, PartialEq)]
pub enum BadAddress {
    NotOne,
    Scheme,
    NoHost,
}

impl std::fmt::Display for BadAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotOne => crate::tr!("settings-dns-not-an-address"),
            Self::Scheme => crate::tr!("settings-dns-scheme"),
            Self::NoHost => crate::tr!("settings-dns-no-host"),
        })
    }
}

impl std::error::Error for BadAddress {}

struct CacheEntry {
    ips: Vec<IpAddr>,
    expires: Instant,
}

struct Inner {
    endpoint: Endpoint,
    http: reqwest::Client,
    cache: Mutex<HashMap<String, CacheEntry>>,
}

enum State {
    Ready(Arc<Inner>),
    Failed(Arc<str>),
}

/// A DNS-over-HTTPS resolver with an in-memory TTL cache. Cheaply cloneable.
#[derive(Clone)]
pub struct Resolver(State);

impl Clone for State {
    fn clone(&self) -> Self {
        match self {
            Self::Ready(inner) => Self::Ready(Arc::clone(inner)),
            Self::Failed(msg) => Self::Failed(Arc::clone(msg)),
        }
    }
}

impl Resolver {
    pub fn new(endpoint: Endpoint) -> anyhow::Result<Self> {
        let mut b = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(DOH_CONNECT_TIMEOUT)
            .timeout(DOH_TIMEOUT)
            .pool_idle_timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= MAX_REDIRECTS {
                    attempt.error("DoH server redirected too many times")
                } else if attempt.url().scheme() != "https" {
                    attempt.error("DoH redirect to non-HTTPS URL refused")
                } else {
                    attempt.follow()
                }
            }));
        if !endpoint.bootstrap.is_empty()
            && let Some(host) = endpoint.url.host_str()
        {
            let port = endpoint.url.port_or_known_default().unwrap_or(443);
            let addrs: Vec<SocketAddr> = endpoint.bootstrap.iter().map(|&ip| SocketAddr::new(ip, port)).collect();
            b = b.resolve_to_addrs(host, &addrs);
        }
        let http = b.build().context("building DoH HTTP client")?;
        Ok(Self(State::Ready(Arc::new(Inner {
            endpoint,
            http,
            cache: Mutex::new(HashMap::new()),
        }))))
    }

    fn failed(reason: String) -> Self {
        Self(State::Failed(Arc::from(reason)))
    }

    /// Resolve `host` to one or more IP addresses (IPv4 first, then IPv6).
    pub async fn lookup(&self, host: &str) -> anyhow::Result<Vec<IpAddr>> {
        let clean = normalize_host(host);
        if clean.is_empty() {
            bail!("empty hostname");
        }
        if let Ok(ip) = clean.parse::<IpAddr>() {
            return Ok(vec![ip]);
        }
        if clean == "localhost" {
            return Ok(vec![IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)]);
        }
        // Local-network names (mDNS / AirPlay) can only be answered locally.
        if clean.ends_with(".local") {
            let addrs: Vec<IpAddr> = tokio::net::lookup_host((clean.as_str(), 0)).await?.map(|a| a.ip()).collect();
            ensure!(!addrs.is_empty(), "no local addresses found for {clean}");
            return Ok(addrs);
        }

        let inner = match &self.0 {
            State::Ready(inner) => inner,
            State::Failed(msg) => bail!("DNS-over-HTTPS is unavailable: {msg}"),
        };

        let now = Instant::now();
        if let Some(ips) = Self::cached(inner, &clean, now) {
            return Ok(ips);
        }

        let (v4, v6) = tokio::join!(Self::query(inner, &clean, TYPE_A), Self::query(inner, &clean, TYPE_AAAA));
        let mut ips = Vec::new();
        let mut ttl = MAX_TTL;
        let mut first_err = None;

        for (kind, res) in [("A", v4), ("AAAA", v6)] {
            match res {
                Ok((addrs, t)) => {
                    if !addrs.is_empty() {
                        ttl = ttl.min(t);
                        ips.extend(addrs);
                    }
                }
                Err(e) => {
                    log::debug!("dns: {kind} lookup for {clean} failed: {e:#}");
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }

        if ips.is_empty() {
            if let Some(e) = first_err {
                return Err(e);
            }
            bail!("no DNS records found for {clean}");
        }

        // Only cache a complete answer: if A failed and only AAAA came back, caching it
        // for up to MAX_TTL would break IPv4-only networks until the entry expired.
        if first_err.is_none() {
            let ttl = ttl.clamp(MIN_TTL, MAX_TTL);
            Self::insert_cache(inner, clean, ips.clone(), now + Duration::from_secs(ttl));
        }
        Ok(ips)
    }

    fn cached(inner: &Inner, host: &str, now: Instant) -> Option<Vec<IpAddr>> {
        let guard = inner.cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(host).filter(|e| e.expires > now).map(|e| e.ips.clone())
    }

    fn insert_cache(inner: &Inner, host: String, ips: Vec<IpAddr>, expires: Instant) {
        let mut guard = inner.cache.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if guard.len() >= MAX_CACHE_ENTRIES {
            guard.retain(|_, v| v.expires > now);
            if guard.len() >= MAX_CACHE_ENTRIES
                && let Some(oldest) = guard.iter().min_by_key(|(_, v)| v.expires).map(|(k, _)| k.clone())
            {
                guard.remove(&oldest);
            }
        }
        guard.insert(host, CacheEntry { ips, expires });
    }

    async fn query(inner: &Inner, host: &str, qtype: u16) -> anyhow::Result<(Vec<IpAddr>, u64)> {
        let wire = encode_query(host, qtype)?;
        let mut resp = inner
            .http
            .post(inner.endpoint.url.clone())
            .header(reqwest::header::CONTENT_TYPE, DOH_MIME)
            .header(reqwest::header::ACCEPT, DOH_MIME)
            .body(wire)
            .send()
            .await
            .map_err(reqwest::Error::without_url)
            .context("DoH request failed")?
            .error_for_status()
            .map_err(reqwest::Error::without_url)
            .context("DoH server returned an HTTP error")?;

        if let Some(ct) = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()) {
            let media = ct.split(';').next().unwrap_or_default().trim();
            ensure!(media.eq_ignore_ascii_case(DOH_MIME), "DoH server returned unexpected content type {media:?}");
        }
        if let Some(len) = resp.content_length() {
            ensure!(len <= MAX_DOH_RESPONSE as u64, "DoH response exceeded {MAX_DOH_RESPONSE} bytes");
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(reqwest::Error::without_url).context("reading DoH response")? {
            ensure!(bytes.len() + chunk.len() <= MAX_DOH_RESPONSE, "DoH response exceeded {MAX_DOH_RESPONSE} bytes");
            bytes.extend_from_slice(&chunk);
        }
        decode_response(&bytes, host, qtype)
    }
}

impl reqwest::dns::Resolve for Resolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let resolver = self.clone();
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let ips = resolver.lookup(&host).await.map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
            let addrs: reqwest::dns::Addrs = Box::new(ips.into_iter().map(|ip| SocketAddr::new(ip, 0)));
            Ok(addrs)
        })
    }
}

fn normalize_host(host: &str) -> String {
    host.trim().trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_ascii_lowercase()
}

/// Encode a single-question RFC 1035 DNS query for `(host, qtype)`.
fn encode_query(host: &str, qtype: u16) -> anyhow::Result<Vec<u8>> {
    let host = host.trim_end_matches('.');
    ensure!(!host.is_empty(), "empty hostname");
    // 12-byte header + labels + root NUL + QTYPE(2) + QCLASS(2).
    let mut out = Vec::with_capacity(12 + host.len() + 6);
    // ID = 0 (recommended by RFC 8484 §4.1), Flags = 0x0100 (RD = 1), QDCOUNT = 1.
    out.extend_from_slice(&[0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    let name_start = out.len();
    for label in host.split('.') {
        let b = label.as_bytes();
        ensure!(!b.is_empty() && b.len() <= 63, "invalid DNS label in {host:?}");
        ensure!(b.is_ascii(), "non-ASCII DNS label in {host:?}");
        out.push(b.len() as u8);
        out.extend_from_slice(b);
    }
    out.push(0x00);
    ensure!(out.len() - name_start <= 255, "DNS name too long: {host:?}");
    out.extend_from_slice(&qtype.to_be_bytes());
    out.extend_from_slice(&CLASS_IN.to_be_bytes());
    Ok(out)
}

/// Decode a DNS domain name starting at `start`, following RFC 1035 compression pointers
/// safely. Returns `(lowercase_name, next_offset_in_wire)`.
fn read_name(buf: &[u8], start: usize) -> anyhow::Result<(String, usize)> {
    const MAX_JUMPS: usize = 32;
    const MAX_LABELS: usize = 128;
    const MAX_NAME_LEN: usize = 255;

    let mut labels: Vec<String> = Vec::new();
    let mut total_len = 0usize;
    let mut off = start;
    let mut end_off = None;
    let mut jumps = 0usize;
    let mut visited = HashSet::new();

    for _ in 0..MAX_LABELS {
        let len = *buf.get(off).ok_or_else(|| anyhow!("truncated DNS name"))?;
        if len == 0 {
            let next = end_off.unwrap_or(off + 1);
            return Ok((labels.join("."), next));
        }
        match len & 0xC0 {
            0x00 => {
                let n = len as usize;
                let data_start = off + 1;
                let data_end = data_start.checked_add(n).ok_or_else(|| anyhow!("DNS name overflow"))?;
                let slice = buf.get(data_start..data_end).ok_or_else(|| anyhow!("truncated DNS label"))?;
                ensure!(slice.is_ascii(), "non-ASCII label in DNS response");
                total_len += n + 1;
                ensure!(total_len <= MAX_NAME_LEN, "DNS name too long");
                labels.push(std::str::from_utf8(slice)?.to_ascii_lowercase());
                off = data_end;
            }
            0xC0 => {
                let b2 = *buf.get(off + 1).ok_or_else(|| anyhow!("truncated DNS compression pointer"))?;
                let ptr = (((len & 0x3F) as usize) << 8) | (b2 as usize);
                ensure!(ptr < buf.len(), "out-of-bounds DNS compression pointer");
                ensure!(visited.insert(ptr), "DNS compression pointer loop");
                jumps += 1;
                ensure!(jumps <= MAX_JUMPS, "too many DNS compression pointers");
                if end_off.is_none() {
                    end_off = Some(off + 2);
                }
                off = ptr;
            }
            _ => bail!("invalid DNS label tag 0x{len:02x}"),
        }
    }
    bail!("DNS name exceeded maximum label count")
}

/// Decode and validate an RFC 1035 DNS wire-format response against `expected_host` and
/// `expected_qtype`. Returns `(addresses, min_ttl_secs)`.
fn decode_response(buf: &[u8], expected_host: &str, expected_qtype: u16) -> anyhow::Result<(Vec<IpAddr>, u64)> {
    ensure!(buf.len() >= 12, "truncated DNS header");
    ensure!((buf[2] & 0x80) != 0, "DNS message is not a response");
    let rcode = buf[3] & 0x0F;
    if rcode == 3 {
        // NXDOMAIN: valid negative answer, no addresses.
        return Ok((Vec::new(), MIN_TTL));
    }
    ensure!(rcode == 0, "DNS server returned error code {rcode}");
    let qdcount = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let ancount = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    ensure!(qdcount == 1, "unexpected DNS question count {qdcount}");

    let want_host = normalize_host(expected_host);
    let mut off = 12;
    let (qname, next) = read_name(buf, off)?;
    off = next;
    ensure!(off + 4 <= buf.len(), "truncated DNS question");
    let qtype = u16::from_be_bytes([buf[off], buf[off + 1]]);
    let qclass = u16::from_be_bytes([buf[off + 2], buf[off + 3]]);
    off += 4;
    ensure!(qname == want_host && qtype == expected_qtype && qclass == CLASS_IN, "DNS response question mismatch");

    let mut cnames: HashMap<String, String> = HashMap::new();
    let mut records: Vec<(String, u16, u64, IpAddr)> = Vec::new();

    for _ in 0..ancount {
        let (owner, next) = read_name(buf, off)?;
        off = next;
        ensure!(off + 10 <= buf.len(), "truncated DNS answer header");
        let rtype = u16::from_be_bytes([buf[off], buf[off + 1]]);
        let rclass = u16::from_be_bytes([buf[off + 2], buf[off + 3]]);
        let ttl = u32::from_be_bytes([buf[off + 4], buf[off + 5], buf[off + 6], buf[off + 7]]) as u64;
        let rdlen = u16::from_be_bytes([buf[off + 8], buf[off + 9]]) as usize;
        off += 10;
        let rdata_start = off;
        ensure!(off + rdlen <= buf.len(), "truncated DNS answer data");
        let rdata = &buf[off..off + rdlen];
        off += rdlen;

        if rclass != CLASS_IN {
            continue;
        }
        if rtype == TYPE_CNAME {
            let (target, consumed_end) = read_name(buf, rdata_start)?;
            ensure!(consumed_end == rdata_start + rdlen, "trailing bytes in CNAME record");
            cnames.entry(owner).or_insert(target);
        } else if rtype == expected_qtype {
            match (rtype, rdata.len()) {
                (TYPE_A, 4) => {
                    records.push((owner, rtype, ttl, IpAddr::V4(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]))));
                }
                (TYPE_AAAA, 16) => {
                    let octets: [u8; 16] = rdata.try_into().expect("checked 16 bytes");
                    records.push((owner, rtype, ttl, IpAddr::V6(Ipv6Addr::from(octets))));
                }
                _ => {}
            }
        }
    }

    // Follow the CNAME chain from the queried host; only accept records owned by a name
    // on that verified chain.
    let mut allowed = HashSet::new();
    let mut cur = want_host;
    allowed.insert(cur.clone());
    for _ in 0..MAX_CNAME_HOPS {
        let Some(next_name) = cnames.get(&cur) else { break };
        if !allowed.insert(next_name.clone()) {
            break;
        }
        cur = next_name.clone();
    }

    let mut ips = Vec::new();
    let mut min_ttl: Option<u64> = None;
    for (owner, _, ttl, ip) in records {
        if allowed.contains(&owner) {
            ips.push(ip);
            min_ttl = Some(min_ttl.map_or(ttl, |m| m.min(ttl)));
        }
    }

    Ok((ips, min_ttl.unwrap_or(DEFAULT_TTL)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_doh_urls() {
        assert_eq!(parse("https://1.1.1.1/dns-query").unwrap().as_str(), "https://1.1.1.1/dns-query");
        assert_eq!(parse("  https://dns.google/dns-query  ").unwrap().as_str(), "https://dns.google/dns-query");
        assert_eq!(parse("").unwrap_err().downcast::<BadAddress>().unwrap(), BadAddress::NotOne);
        assert_eq!(parse("http://1.1.1.1/dns-query").unwrap_err().downcast::<BadAddress>().unwrap(), BadAddress::Scheme);
        assert_eq!(parse("1.1.1.1").unwrap_err().downcast::<BadAddress>().unwrap(), BadAddress::NotOne);
        assert_eq!(parse("https://user:pass@dns.example.com/dns-query").unwrap_err().downcast::<BadAddress>().unwrap(), BadAddress::NotOne);
    }

    #[test]
    fn redacts_custom_doh_urls() {
        let u = parse("https://dns.nextdns.io/secret123/device?token=abc").unwrap();
        assert_eq!(redact(&u), "https://dns.nextdns.io");
        let with_port = parse("https://dns.example.com:8443/private/path").unwrap();
        assert_eq!(redact(&with_port), "https://dns.example.com:8443");
    }

    #[test]
    fn encodes_a_and_aaaa_queries() {
        let q = encode_query("music.youtube.com", TYPE_A).unwrap();
        // Header (12) + "\x05music\x07youtube\x03com\x00" (19) + QTYPE(2) + QCLASS(2) = 35
        assert_eq!(q.len(), 35);
        assert_eq!(&q[0..12], &[0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&q[12..31], b"\x05music\x07youtube\x03com\x00");
        assert_eq!(&q[31..35], &[0, 1, 0, 1]);

        let q6 = encode_query("music.youtube.com.", TYPE_AAAA).unwrap();
        assert_eq!(&q6[31..35], &[0, 28, 0, 1]);

        assert!(encode_query("", TYPE_A).is_err());
        assert!(encode_query("a..b", TYPE_A).is_err());
    }

    #[test]
    fn decodes_verified_cname_chain_and_rejects_mismatched_records() {
        // Query: example.com A IN
        // Answers:
        //   1. example.com CNAME a.example.com (TTL 600)
        //   2. a.example.com A 93.184.216.34 (TTL 120)       -> accepted
        //   3. a.example.com AAAA 2606:2800:... (TTL 90)     -> ignored (wrong qtype for A query)
        //   4. evil.com A 198.51.100.9 (TTL 60)              -> ignored (unrelated owner)
        let mut resp = vec![
            0x00, 0x00, // ID
            0x81, 0x80, // QR=1, RD=1, RA=1, RCODE=0
            0x00, 0x01, // QDCOUNT=1
            0x00, 0x04, // ANCOUNT=4
            0x00, 0x00, // NSCOUNT=0
            0x00, 0x00, // ARCOUNT=0
        ];
        // Question at offset 12: example.com A IN
        resp.extend_from_slice(b"\x07example\x03com\x00\x00\x01\x00\x01");
        // Answer 1: example.com -> CNAME a.example.com (rdata starts at offset 41)
        resp.extend_from_slice(&[0xC0, 0x0C, 0x00, 0x05, 0x00, 0x01, 0x00, 0x00, 0x02, 0x58, 0x00, 0x04]);
        let cname_target_off = resp.len();
        resp.extend_from_slice(&[0x01, b'a', 0xC0, 0x0C]);
        // Answer 2: a.example.com -> A 93.184.216.34
        resp.extend_from_slice(&[0xC0, cname_target_off as u8, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x78, 0x00, 0x04, 93, 184, 216, 34]);
        // Answer 3: a.example.com -> AAAA (must be ignored for an A query)
        let v6 = Ipv6Addr::new(0x2606, 0x2800, 0x0220, 0x0001, 0x0248, 0x1893, 0x25c8, 0x1946);
        resp.extend_from_slice(&[0xC0, cname_target_off as u8, 0x00, 0x1C, 0x00, 0x01, 0x00, 0x00, 0x00, 0x5A, 0x00, 0x10]);
        resp.extend_from_slice(&v6.octets());
        // Answer 4: evil.com -> A 198.51.100.9 (must be ignored: owner not on CNAME chain)
        resp.extend_from_slice(b"\x04evil\x03com\x00");
        resp.extend_from_slice(&[0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x04, 198, 51, 100, 9]);

        let (ips, ttl) = decode_response(&resp, "example.com", TYPE_A).unwrap();
        assert_eq!(ips, vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))]);
        assert_eq!(ttl, 120);

        // Wrong expected host or qtype fails validation.
        assert!(decode_response(&resp, "other.com", TYPE_A).is_err());
        assert!(decode_response(&resp, "example.com", TYPE_AAAA).is_err());

        // NXDOMAIN (RCODE = 3) returns empty without error.
        let nx = [0x00, 0x00, 0x81, 0x83, 0, 0, 0, 0, 0, 0, 0, 0];
        let (ips, _) = decode_response(&nx, "example.com", TYPE_A).unwrap();
        assert!(ips.is_empty());

        // SERVFAIL (RCODE = 2) returns an error.
        let sf = [0x00, 0x00, 0x81, 0x82, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(decode_response(&sf, "example.com", TYPE_A).is_err());
    }

    #[test]
    fn rejects_compression_pointer_loop() {
        // Offset 12 points back to offset 12.
        let mut msg = vec![0x00, 0x00, 0x81, 0x80, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        msg.extend_from_slice(&[0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01]);
        assert!(decode_response(&msg, "example.com", TYPE_A).is_err());
    }

    #[test]
    fn saves_and_loads_settings() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-dns-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(load(&dir), Setting::System);
        for s in [
            Setting::Cloudflare,
            Setting::Google,
            Setting::Quad9,
            Setting::Custom("https://dns.nextdns.io/secret-token".into()),
            Setting::System,
        ] {
            save(&dir, &s).unwrap();
            if matches!(s, Setting::Custom(_)) {
                // The custom URL goes to the vault, never plain text in the `dns` file.
                let plain = std::fs::read_to_string(dir.join("dns")).unwrap();
                assert_eq!(plain.trim(), "custom");
                assert!(!plain.contains("secret-token"));
            }
            assert_eq!(load(&dir), s);
        }
        assert!(save(&dir, &Setting::Custom("http://insecure/dns-query".into())).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn resolver_handles_ip_literals_and_localhost_without_network() {
        let r = Resolver::new(Setting::Cloudflare.endpoint().unwrap()).unwrap();
        assert_eq!(r.lookup("127.0.0.1").await.unwrap(), vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
        assert_eq!(r.lookup("[::1]").await.unwrap(), vec![IpAddr::V6(Ipv6Addr::LOCALHOST)]);
        assert_eq!(
            r.lookup("localhost").await.unwrap(),
            vec![IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)]
        );
    }

    #[tokio::test]
    async fn failed_resolver_fails_visibly() {
        let r = Resolver::failed("init boom".into());
        let err = r.lookup("music.youtube.test").await.unwrap_err().to_string();
        assert!(err.contains("init boom"), "{err}");
    }

    #[test]
    fn invalid_saved_custom_stays_custom_instead_of_falling_back_to_system() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-dns-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("dns"), "custom\nhttp://insecure.example/dns-query").unwrap();
        let loaded = load(&dir);
        assert_eq!(loaded, Setting::Custom("http://insecure.example/dns-query".into()));
        assert!(resolver_for(&loaded).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn resolver_queries_doh_and_caches_results() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&hits);

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut s, _) = listener.accept().await.unwrap();
                server_hits.fetch_add(1, Ordering::SeqCst);
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                loop {
                    let n = s.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    req.extend_from_slice(&buf[..n]);
                    if let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&req[..pos]);
                        let cl: usize = head
                            .lines()
                            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()))
                            .unwrap_or(0);
                        if req.len() >= pos + 4 + cl {
                            let body = &req[pos + 4..pos + 4 + cl];
                            let qtype = u16::from_be_bytes([body[body.len() - 4], body[body.len() - 3]]);
                            let mut wire = vec![0, 0, 0x81, 0x80, 0, 1, 0, if qtype == TYPE_A { 1 } else { 0 }, 0, 0, 0, 0];
                            wire.extend_from_slice(&body[12..]);
                            if qtype == TYPE_A {
                                wire.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 203, 0, 113, 7]);
                            }
                            let reply = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                wire.len()
                            );
                            s.write_all(reply.as_bytes()).await.unwrap();
                            s.write_all(&wire).await.unwrap();
                            break;
                        }
                    }
                }
            }
        });

        let ep = Endpoint {
            url: url::Url::parse(&format!("http://{addr}/dns-query")).unwrap(),
            bootstrap: &[],
        };
        let r = Resolver::new(ep).unwrap();
        let ips = r.lookup("music.youtube.test").await.unwrap();
        assert_eq!(ips, vec![IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))]);
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        // Second lookup comes from the TTL cache without hitting the server again.
        let cached = r.lookup("music.youtube.test").await.unwrap();
        assert_eq!(cached, ips);
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        server.await.unwrap();
    }

    #[tokio::test]
    async fn rejects_oversized_doh_response() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let Ok((mut s, _)) = listener.accept().await else { break };
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let big = vec![0u8; MAX_DOH_RESPONSE + 1024];
                let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", big.len());
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&big).await;
            }
        });

        let ep = Endpoint {
            url: url::Url::parse(&format!("http://{addr}/dns-query")).unwrap(),
            bootstrap: &[],
        };
        let r = Resolver::new(ep).unwrap();
        let err = r.lookup("music.youtube.test").await.unwrap_err().to_string();
        assert!(err.contains("exceeded"), "{err}");
        server.abort();
    }

    #[tokio::test]
    async fn refuses_non_https_redirect() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let Ok((mut s, _)) = listener.accept().await else { break };
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let reply = format!("HTTP/1.1 302 Found\r\nLocation: http://{addr}/downgraded\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                let _ = s.write_all(reply.as_bytes()).await;
            }
        });

        let ep = Endpoint {
            url: url::Url::parse(&format!("http://{addr}/dns-query")).unwrap(),
            bootstrap: &[],
        };
        let r = Resolver::new(ep).unwrap();
        let err = format!("{:#}", r.lookup("music.youtube.test").await.unwrap_err());
        assert!(err.contains("non-HTTPS"), "{err}");
        server.abort();
    }

    #[tokio::test]
    async fn partial_failure_is_not_cached() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&hits);

        // Fail A queries with HTTP 500 while answering AAAA with an IPv6 address.
        let server = tokio::spawn(async move {
            for _ in 0..4 {
                let (mut s, _) = listener.accept().await.unwrap();
                server_hits.fetch_add(1, Ordering::SeqCst);
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                loop {
                    let n = s.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    req.extend_from_slice(&buf[..n]);
                    if let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&req[..pos]);
                        let cl: usize = head
                            .lines()
                            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()))
                            .unwrap_or(0);
                        if req.len() >= pos + 4 + cl {
                            let body = &req[pos + 4..pos + 4 + cl];
                            let qtype = u16::from_be_bytes([body[body.len() - 4], body[body.len() - 3]]);
                            if qtype == TYPE_A {
                                s.write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
                            } else {
                                let v6 = Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1);
                                let mut wire = vec![0, 0, 0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0];
                                wire.extend_from_slice(&body[12..]);
                                wire.extend_from_slice(&[0xC0, 0x0C, 0, 28, 0, 1, 0, 0, 0x0E, 0x10, 0, 16]);
                                wire.extend_from_slice(&v6.octets());
                                let reply = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    wire.len()
                                );
                                s.write_all(reply.as_bytes()).await.unwrap();
                                s.write_all(&wire).await.unwrap();
                            }
                            break;
                        }
                    }
                }
            }
        });

        let ep = Endpoint {
            url: url::Url::parse(&format!("http://{addr}/dns-query")).unwrap(),
            bootstrap: &[],
        };
        let r = Resolver::new(ep).unwrap();
        let ips1 = r.lookup("partial.youtube.test").await.unwrap();
        assert_eq!(ips1, vec![IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1))]);
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        // Must NOT be cached, so a second lookup queries the server again.
        let ips2 = r.lookup("partial.youtube.test").await.unwrap();
        assert_eq!(ips2, ips1);
        assert_eq!(hits.load(Ordering::SeqCst), 4);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn empty_answer_with_error_returns_the_error() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        // Fail A with HTTP 500, and return an empty NOERROR for AAAA.
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut s, _) = listener.accept().await.unwrap();
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                loop {
                    let n = s.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    req.extend_from_slice(&buf[..n]);
                    if let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&req[..pos]);
                        let cl: usize = head
                            .lines()
                            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()))
                            .unwrap_or(0);
                        if req.len() >= pos + 4 + cl {
                            let body = &req[pos + 4..pos + 4 + cl];
                            let qtype = u16::from_be_bytes([body[body.len() - 4], body[body.len() - 3]]);
                            if qtype == TYPE_A {
                                s.write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
                            } else {
                                let mut wire = vec![0, 0, 0x81, 0x80, 0, 1, 0, 0, 0, 0, 0, 0];
                                wire.extend_from_slice(&body[12..]);
                                let reply = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    wire.len()
                                );
                                s.write_all(reply.as_bytes()).await.unwrap();
                                s.write_all(&wire).await.unwrap();
                            }
                            break;
                        }
                    }
                }
            }
        });

        let ep = Endpoint {
            url: url::Url::parse(&format!("http://{addr}/dns-query")).unwrap(),
            bootstrap: &[],
        };
        let r = Resolver::new(ep).unwrap();
        let err = format!("{:#}", r.lookup("v4only.youtube.test").await.unwrap_err());
        assert!(err.contains("HTTP error"), "{err}");
        server.await.unwrap();
    }

    #[tokio::test]
    async fn rejects_non_doh_content_type() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let Ok((mut s, _)) = listener.accept().await else { break };
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf).await;
                let body = b"<html>captive portal</html>";
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(reply.as_bytes()).await;
                let _ = s.write_all(body).await;
            }
        });

        let ep = Endpoint {
            url: url::Url::parse(&format!("http://{addr}/dns-query")).unwrap(),
            bootstrap: &[],
        };
        let r = Resolver::new(ep).unwrap();
        let err = format!("{:#}", r.lookup("portal.youtube.test").await.unwrap_err());
        assert!(err.contains("content type"), "{err}");
        server.abort();
    }
}
