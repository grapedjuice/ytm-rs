//! ytm-rs lyrics proxy. Sits in front of the Better Lyrics API: clients call this
//! worker, which answers from its caches (memory, the edge, and an R2 bucket) and only calls
//! the API on a miss. See README.md.

use futures_util::future::join_all;
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use worker::url::form_urlencoded;
use worker::wasm_bindgen::JsCast;
use worker::*;

const DEFAULT_UPSTREAM: &str = "https://lyrics.api.dacubeking.com";
const DEFAULT_TTL_SECS: u64 = 30 * 24 * 60 * 60;
/// How long a Cloudflare location keeps its own copy of found lyrics in the edge cache
/// (`EDGE_TTL_SECS`). An `/invalidate` only reaches the location it lands on, so this is also
/// how long other locations may keep serving an invalidated answer. 0 turns the edge cache off.
const DEFAULT_EDGE_TTL_SECS: u64 = 24 * 60 * 60;
/// The longest `EDGE_TTL_SECS` honored.
const MAX_EDGE_TTL_SECS: u64 = 24 * 60 * 60;
/// How long an isolate keeps an answer in its own memory (`MEM_TTL_SECS`). An `/invalidate`
/// only reaches the isolate it lands on, so this is also how long other isolates may keep
/// serving an invalidated answer. 0 turns the memory cache off.
const DEFAULT_MEM_TTL_SECS: u64 = 30 * 60;
/// The longest `MEM_TTL_SECS` honored.
const MAX_MEM_TTL_SECS: u64 = 24 * 60 * 60;
/// The most bytes (keys plus gzipped answers) one isolate's memory cache holds, well inside an
/// isolate's 128 MiB.
const MEM_CACHE_MAX_BYTES: usize = 16 * 1024 * 1024;
/// The longest a clean "no lyrics" is kept. It is kept only in an isolate's memory: never in the
/// edge cache and never in the bucket.
const EMPTY_MEM_TTL_SECS: u64 = 30 * 60;
/// Stale entries the memory cache's use queue may hold beyond twice its live entries before it is
/// compacted.
const MEM_QUEUE_SLACK: usize = 64;
/// The edge cache only takes GET URLs, and `/v2/lyrics` is a POST, so each cache key gets a
/// made-up URL of its slot under this origin (`edge_url`). `.internal` is reserved and never
/// resolves, so no real site's cache entry can match it.
const EDGE_CACHE_ORIGIN: &str = "https://lyrics-cache.internal";
/// The least time left that is worth storing an answer for (KV, the first store, refused less).
const MIN_TTL_SECS: u64 = 60;
const MAX_LYRICS_BODY: usize = 4 * 1024;
const MAX_INVALIDATE_BODY: usize = 64 * 1024;
/// The most ids one `/invalidate` call may carry. The operator sends at most 100 per call
/// (see `README.md`); the cap is looser than that so a bigger batch is still handled, but only
/// about 100 ids are guaranteed to fit in one invocation's storage operation budget.
const MAX_INVALIDATE_IDS: usize = 500;
/// The longest video id `/invalidate` accepts (the API's own pattern is `[A-Za-z0-9_-]{1,64}`).
const MAX_INVALIDATE_ID_LEN: usize = 64;
/// The most keys one R2 delete call takes.
const R2_DELETE_MAX: usize = 1000;
/// Videos listed, and deletes in flight, at once.
const DELETE_CHUNK: usize = 50;
/// Storage operations (every list page and every delete by `delete_variants`, in the bucket and in
/// the old KV namespace together) one invocation may make. This is Cloudflare's documented "operations per
/// Worker invocation" cap for KV, kept for both stores; going past it fails the call, so
/// `/invalidate` stops here and reports a partial result instead.
const STORE_OPS_PER_CALL: usize = 1000;
/// Longest song length (seconds) whose answer is shared through the cache.
const MAX_DURATION_SECS: u32 = 7200;
const DEFAULT_RETRY_AFTER: &str = "60";
/// The longest wait (seconds) passed on from an upstream `Retry-After`.
const MAX_RETRY_AFTER_SECS: u64 = 3600;
/// The upstream only accepts keyed requests whose User-Agent starts with this.
const USER_AGENT_PREFIX: &str = "ytm-rs/";
/// Sent upstream when the client's own User-Agent isn't a `ytm-rs/` one.
const FALLBACK_USER_AGENT: &str = concat!("ytm-rs/lyrics-proxy-", env!("CARGO_PKG_VERSION"), " (+https://github.com/grapedjuice/ytm-rs)");
const MAX_USER_AGENT_LEN: usize = 200;
/// Spicy Lyrics' terms allow keeping its lyrics for 30 days from the upstream's fetch of them.
const SPICY_MAX_AGE_SECS: u64 = 30 * 24 * 60 * 60;

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, ctx: Context) -> Result<Response> {
    let path = req.url()?.path().to_owned();
    match (req.method(), path.as_str()) {
        (Method::Get, "/") => Response::ok("Aeri lyrics proxy"),
        (Method::Post, "/v2/lyrics") => lyrics(&mut req, &env, &ctx).await,
        (Method::Post, "/invalidate") => invalidate(&mut req, &env).await,
        _ => Response::error("not found", 404),
    }
}

// ------------------------------------------------------------------------- /v2/lyrics

async fn lyrics(req: &mut Request, env: &Env, ctx: &Context) -> Result<Response> {
    // First, before the body is read or a store is touched, so a limited request costs nothing but
    // this check. It counts every request (hits too), unlike `MISS_LIMIT` below, which only
    // counts what reaches the upstream. `/invalidate` is deliberately not limited: only the
    // API operator calls it, from their own IPs, and it already needs the bearer secret. `GET /`
    // is a static string and stays unlimited too.
    if all_requests_limited(req, env).await? {
        return limited_response();
    }
    if let Some(refused) = check_length(req, MAX_LYRICS_BODY, text_error)? {
        return Ok(refused);
    }
    let body = req.bytes().await?;
    if body.len() > MAX_LYRICS_BODY {
        return Response::error("request too large", 413);
    }
    let content_type = req.headers().get("content-type")?.unwrap_or_default();
    if !content_type.to_ascii_lowercase().starts_with("application/x-www-form-urlencoded") {
        return Response::error("expected a form body", 415);
    }
    let fields = parse_form(&body);
    let Some(video_id) = field(&fields, "videoId").filter(|v| valid_video_id(v)) else {
        return Response::error("bad videoId", 400);
    };
    let bucket = env.bucket(BUCKET_BINDING)?;
    // The KV namespace that held the cache before the bucket. Only read, and only if it is still
    // bound: what it holds is served until it expires there.
    let old_kv = env.kv(OLD_KV_BINDING).ok();
    let cache_ttl = ttl_var(env, "CACHE_TTL_SECS", DEFAULT_TTL_SECS);
    // What is keyed, stored and sent upstream is this one canonical form.
    let details = Details::from_fields(&fields);
    let key = cache_key(video_id, &details);
    let mem_max = mem_ttl_var(env);
    let edge_max = edge_ttl_var(env);
    let slot = slot_name(video_id, &key, BUCKET_SLOTS);
    let edge_key = edge_url(&slot_name(video_id, &key, EDGE_SLOTS));
    let gzip_ok = takes_gzip(req);
    // Taken before any lookup: if an `/invalidate` lands in this isolate while this request is
    // looking things up, what it found may be what was invalidated, so it is not kept.
    let generation = mem_generation();

    // Every copy below carries an expiry that was worked out from the answer when it was stored (Spicy
    // lyrics' 30 days included, and Unison is never stored), so a hit only looks at that time and
    // sends the stored bytes on without unpacking them.

    // This isolate's own memory first: free, and it works on `*.workers.dev`, where the edge
    // cache does nothing.
    if mem_max > 0 {
        if let Some(packed) = MEM_CACHE.with(|mem| mem.borrow_mut().get(&key, now_secs())) {
            if let Some(resp) = send_packed(&packed, "mem-hit", gzip_ok)? {
                console_log!("lyrics: mem hit");
                return Ok(resp);
            }
            MEM_CACHE.with(|mem| mem.borrow_mut().remove(&key));
            console_log!("lyrics: memory copy unreadable, dropped");
        }
    }

    // Then the location's own edge cache: it is free too, and a hit there costs no bucket read.
    // Anything wrong with the edge cache is a miss there and the request goes on to the bucket, and
    // what is found then replaces the edge copy.
    if edge_max > 0 {
        if let Some((packed, expires_at)) = edge_get(&edge_key, &key).await {
            let now = now_secs();
            if now < expires_at {
                if let Some(resp) = send_packed(&packed, "edge-hit", gzip_ok)? {
                    console_log!("lyrics: edge hit");
                    // Never kept in memory past the edge copy's own expiry.
                    remember_packed(&key, packed, now, Some(mem_max.min(expires_at - now)), generation);
                    return Ok(resp);
                }
            }
            console_log!("lyrics: edge copy expired or unreadable, treated as a miss");
        }
    }

    // Then the bucket: the slot, and until `V1_KEYS_UNTIL` the name used before slots. A failed read
    // is a miss: the request still gets its answer from the API. Logs a fixed string only, never the
    // key or the id.
    let old_name = v1_keys_in_use(env).then_some(key.as_str());
    for name in [Some(slot.as_str()), old_name].into_iter().flatten() {
        match bucket_get(&bucket, name, &key, now_secs()).await {
            Lookup::Found(packed, expires_at) => {
                if let Some(resp) = send_packed(&packed, "hit", gzip_ok)? {
                    console_log!("lyrics: hit");
                    let now = now_secs();
                    let left = expires_at.saturating_sub(now);
                    remember_packed(&key, packed.clone(), now, Some(mem_max.min(left)), generation);
                    let edge_ttl = edge_max.min(left);
                    if edge_ttl > 0 {
                        edge_put_later(ctx, edge_key, key.clone(), packed, edge_ttl, generation);
                    }
                    return Ok(resp);
                }
                let _ = bucket.delete(name).await;
                console_log!("lyrics: stored answer unreadable, dropped and treated as a miss");
            }
            // The bucket has no expiry of its own per object (its lifecycle rule only sweeps up), so
            // an object past its time is dropped here. Deleting from R2 is free.
            Lookup::Stale => {
                let _ = bucket.delete(name).await;
                console_log!("lyrics: stored answer expired or unreadable, dropped and treated as a miss");
            }
            Lookup::Missing => {}
            Lookup::Failed => console_log!("lyrics: bucket read failed, treated as a miss"),
        }
    }

    // Not in the bucket: what the old KV namespace still holds from before the move.
    if let Some(kv) = &old_kv {
        match kv.get(&key).bytes().await.map(|found| found.map(|bytes| unpack(&bytes))) {
            // Not readable as an answer (it should not happen): the fresh answer below replaces it.
            Ok(Some(None)) => console_log!("lyrics: stored answer unreadable, treated as a miss"),
            Ok(Some(Some(stored))) => {
                let now = now_secs();
                if servable(&stored, now) {
                    if stream_has_lyrics(&stored) {
                        console_log!("lyrics: hit (old KV entry)");
                        let packed = pack(&stored);
                        remember_packed(&key, packed.clone(), now, mem_ttl(&stored, now, mem_max), generation);
                        if let Some(ttl) = edge_ttl(&stored, now, edge_max) {
                            edge_put_later(ctx, edge_key, key, packed, ttl, generation);
                        }
                    } else {
                        // A "no lyrics" stored in KV by an older build. Served until its KV TTL
                        // runs out, but never copied into memory or the edge, so it can't outlive it.
                        console_log!("lyrics: hit, empty (old KV entry, not copied)");
                    }
                    return sse(stored, "hit");
                }
                // Spicy lyrics past their 30 days (the TTL should have removed them already).
                let _ = kv.delete(&key).await;
                console_log!("lyrics: stored answer past its expiry, dropped and treated as a miss");
            }
            Ok(None) => {}
            Err(_) => console_log!("lyrics: kv read failed, treated as a miss"),
        }
    }

    // Past this point the request costs the upstream something.
    let api_key = env.secret("BL_API_KEY").map(|s| s.to_string()).ok().filter(|k| !k.trim().is_empty());
    let Some(api_key) = api_key else {
        console_log!("lyrics: error, BL_API_KEY is not set");
        return Response::error("proxy is not configured", 503);
    };
    // Cloudflare always sets this header in production. Without it (local runs) there is
    // no one to tell apart, and a shared bucket would limit everybody together, so skip.
    if let Some(ip) = req.headers().get("cf-connecting-ip")? {
        if over_limit(env, "MISS_LIMIT", ip).await {
            console_log!("lyrics: limited");
            return limited_response();
        }
    }

    let form = upstream_form(&details, video_id);
    let upstream = env.var("UPSTREAM").map(|v| v.to_string()).unwrap_or_else(|_| DEFAULT_UPSTREAM.to_owned());
    let user_agent = upstream_user_agent(req.headers().get("user-agent")?.as_deref());
    let answer = match ask_upstream(&upstream, &api_key, &user_agent, &form).await {
        Ok(answer) => answer,
        Err(_) => {
            console_log!("lyrics: error, upstream unreachable");
            return bypass(Response::error("upstream unreachable", 502)?);
        }
    };
    if answer.status != 200 {
        return failed_upstream(answer);
    }
    let text = answer.body;
    let now = now_secs();
    let (bucket_ttl, mem_ttl, edge_ttl) = match keep(&text, details.storable(), now, cache_ttl, mem_max, edge_max) {
        Keep::Bypass(why) => {
            console_log!("{why}");
            return sse(text, "bypass");
        }
        Keep::Store { bucket_ttl, mem_ttl, edge_ttl } => (bucket_ttl, mem_ttl, edge_ttl),
    };
    let packed = pack(&text);
    remember_packed(&key, packed.clone(), now, mem_ttl, generation);
    if let Some(ttl) = edge_ttl {
        edge_put_later(ctx, edge_key, key.clone(), packed.clone(), ttl, generation);
    }
    // A clean "no lyrics": only in this isolate's memory, never in the edge cache or the bucket.
    let Some(bucket_ttl) = bucket_ttl else {
        console_log!("lyrics: miss, empty (memory cache)");
        return sse(text, "miss");
    };
    // An `/invalidate` landed here while the API was asked: the answer may be the old one, so it
    // isn't stored (the next request asks again).
    if mem_generation() != generation {
        console_log!("lyrics: miss, not stored (invalidated meanwhile)");
        return sse(text, "miss");
    }
    // A failed write only costs the next request another miss.
    let meta = HashMap::from([(EXPIRES_META.to_owned(), now.saturating_add(bucket_ttl).to_string()), (KEY_META.to_owned(), key)]);
    match bucket.put(slot.as_str(), packed).custom_metadata(meta).execute().await {
        // An `/invalidate` ran here while the write was under way, so it may have landed after
        // the invalidation's delete: deleted again rather than kept for `CACHE_TTL_SECS`. If a
        // newer request stored a fresh answer meanwhile, that goes too, which only costs one
        // more miss.
        Ok(_) if mem_generation() != generation => {
            let _ = bucket.delete(slot.as_str()).await;
            console_log!("lyrics: miss, dropped after late invalidation");
        }
        Ok(_) => console_log!("lyrics: miss, stored"),
        Err(_) => console_log!("lyrics: miss, not stored"),
    }
    sse(text, "miss")
}

/// The R2 bucket that holds found lyrics.
const BUCKET_BINDING: &str = "LYRICS_BUCKET";
/// The KV namespace that held them before. Optional (see `lyrics`).
const OLD_KV_BINDING: &str = "LYRICS";
/// Custom metadata of a stored object: when it stops being served, in seconds since the epoch.
const EXPIRES_META: &str = "expires";
/// Custom metadata of a stored object: the cache key it answers, since several keys share a slot.
const KEY_META: &str = "key";
/// How many names a video's answers can be stored under in the bucket (at most 256, see `slot_name`).
/// They are fixed so `/invalidate` can delete all of them without listing the bucket first: R2 bills a
/// list like a write, a delete is free. Two sets of details that land in the same slot replace each
/// other, and every time that costs an API call and a write, so there are far more slots than a video
/// usually has sets of details.
const BUCKET_SLOTS: u32 = 64;
/// The same for a location's edge cache. Fewer, because `/invalidate` deletes these one call each and
/// Cloudflare allows 1000 Cache API calls per invocation. Sharing one only costs a bucket read.
const EDGE_SLOTS: u32 = 8;

/// The slot a cache key is stored in, out of `slots`: `v2:{videoId}:{n}`, from the last two digits of
/// the key's digest.
fn slot_name(video_id: &str, key: &str, slots: u32) -> String {
    let end = key.len().checked_sub(2).and_then(|at| key.get(at..)).and_then(|hex| u32::from_str_radix(hex, 16).ok()).unwrap_or(0);
    format!("v2:{video_id}:{}", end % slots)
}

/// Every slot of these videos, `slots` for each.
fn slots_of(ids: &[String], slots: u32) -> Vec<String> {
    ids.iter().flat_map(|id| (0..slots).map(move |n| format!("v2:{id}:{n}"))).collect()
}

/// Whether objects named by their whole cache key (`v1:...`), as they were stored before slots, are
/// still read and invalidated: until `V1_KEYS_UNTIL` (Unix seconds), or never without it.
fn v1_keys_in_use(env: &Env) -> bool {
    now_secs() < parse_time(env.var("V1_KEYS_UNTIL").ok().map(|v| v.to_string()).as_deref())
}

/// A time in Unix seconds, or 0 (long past) when missing or not a whole number.
fn parse_time(value: Option<&str>) -> u64 {
    value.and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

/// What the bucket has for a key.
enum Lookup {
    /// The packed answer, and when it expires (Unix seconds).
    Found(Vec<u8>, u64),
    /// There is an object, but it is past its expiry or isn't a packed answer.
    Stale,
    Missing,
    Failed,
}

/// The answer for `key` stored under `name`, unless it has expired.
async fn bucket_get(bucket: &Bucket, name: &str, key: &str, now: u64) -> Lookup {
    let object = match bucket.get(name).execute().await {
        Ok(Some(object)) => object,
        Ok(None) => return Lookup::Missing,
        Err(_) => return Lookup::Failed,
    };
    let Ok(meta) = object.custom_metadata() else { return Lookup::Failed };
    // The slot holds an answer for other song details. Objects from before slots don't say their
    // key: it is their name.
    if meta.get(KEY_META).map_or(name, String::as_str) != key {
        return Lookup::Missing;
    }
    let expires_at = parse_time(meta.get(EXPIRES_META).map(String::as_str));
    if now >= expires_at {
        return Lookup::Stale;
    }
    let Some(body) = object.body() else { return Lookup::Failed };
    match body.bytes().await {
        Ok(packed) if packed.starts_with(&GZIP_MAGIC) => Lookup::Found(packed, expires_at),
        Ok(_) => Lookup::Stale,
        Err(_) => Lookup::Failed,
    }
}

/// What to do with a 200 answer from the API.
#[derive(Debug, PartialEq)]
enum Keep {
    /// Return it with `x-cache: bypass` and store nothing. The text is the fixed log line.
    Bypass(&'static str),
    /// Return it with `x-cache: miss` and store it, for each TTL that is set: in the bucket and the edge
    /// cache (found lyrics only), and in this isolate's memory.
    Store { bucket_ttl: Option<u64>, mem_ttl: Option<u64>, edge_ttl: Option<u64> },
}

/// Whether, and for how long, an answer from the API is kept. `storable` is whether the request
/// carried the details the API needs (`Details::storable`); `bucket_ttl` is `CACHE_TTL_SECS`,
/// `mem_max` is `MEM_TTL_SECS` and `edge_max` is `EDGE_TTL_SECS`.
///
/// A clean "no lyrics" answer never goes to the bucket: every app caches it on its own for 3
/// days, so a write (the costliest storage operation) would save other users very little. Nor does it go to
/// the edge cache. It is kept in this isolate's memory only, for at most `EMPTY_MEM_TTL_SECS`, so
/// repeats of it don't reach the API; with the memory cache off it is not stored at all.
fn keep(text: &str, storable: bool, now: u64, bucket_ttl: u64, mem_max: u64, edge_max: u64) -> Keep {
    if !stream_clean(text) || !storable {
        return Keep::Bypass("lyrics: bypass, not stored");
    }
    // Spicy lyrics may be kept only until fetchedAt + 30 days; Unison events are never kept,
    // in any cache.
    let Some(bucket_ttl) = store_ttl(text, now, bucket_ttl) else {
        return Keep::Bypass("lyrics: bypass, not stored (spicy expiry or unison)");
    };
    let (mem_ttl, edge_ttl) = (mem_ttl(text, now, mem_max), edge_ttl(text, now, edge_max));
    if stream_has_lyrics(text) {
        return Keep::Store { bucket_ttl: Some(bucket_ttl), mem_ttl, edge_ttl };
    }
    if mem_ttl.is_none() {
        return Keep::Bypass("lyrics: miss, empty (not stored)");
    }
    Keep::Store { bucket_ttl: None, mem_ttl, edge_ttl: None }
}

/// How long a free cache (memory or edge) may keep this answer, or `None` to not put it there:
/// the cache is off (`max` 0), or the bucket couldn't keep it either (Unison, or Spicy lyrics with
/// under 60 seconds left or no usable `fetchedAt`). Otherwise `max`, at most
/// `EMPTY_MEM_TTL_SECS` for an answer without lyrics (only the memory cache keeps those), and cut
/// to what is left of Spicy lyrics' 30 days.
fn free_ttl(body: &str, now: u64, max: u64) -> Option<u64> {
    if max == 0 {
        return None;
    }
    let max = if stream_has_lyrics(body) { max } else { max.min(EMPTY_MEM_TTL_SECS) };
    store_ttl(body, now, max)
}

/// `MEM_TTL_SECS` / `EDGE_TTL_SECS`: the default when missing or not a whole number, at most
/// `max`, 0 for off.
fn parse_ttl_setting(value: Option<&str>, default: u64, max: u64) -> u64 {
    value.and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(default).min(max)
}

// ------------------------------------------------------------------------- memory cache

thread_local! {
    /// This isolate's memory cache. An isolate is single-threaded, and no borrow of it is held
    /// across an `.await`, so requests running in the same isolate never borrow it at once.
    static MEM_CACHE: RefCell<MemCache> = RefCell::new(MemCache::new(MEM_CACHE_MAX_BYTES));
}

/// How long this isolate's memory may keep this answer (see `free_ttl`), at most a day.
fn mem_ttl(body: &str, now: u64, max: u64) -> Option<u64> {
    free_ttl(body, now, max.min(MAX_MEM_TTL_SECS))
}

/// `MEM_TTL_SECS`: the default when missing or not a whole number, at most a day, 0 for off.
fn mem_ttl_var(env: &Env) -> u64 {
    parse_mem_ttl(env.var("MEM_TTL_SECS").ok().map(|v| v.to_string()).as_deref())
}

fn parse_mem_ttl(value: Option<&str>) -> u64 {
    parse_ttl_setting(value, DEFAULT_MEM_TTL_SECS, MAX_MEM_TTL_SECS)
}

/// This isolate's invalidation generation (`MemCache::generation`).
fn mem_generation() -> u64 {
    MEM_CACHE.with(|mem| mem.borrow().generation)
}

/// Keeps a packed answer in this isolate's memory for `ttl` seconds, when set and not 0, unless an
/// `/invalidate` ran here since `generation` was taken.
fn remember_packed(key: &str, packed: Vec<u8>, now: u64, ttl: Option<u64>, generation: u64) {
    if let Some(ttl) = ttl.filter(|t| *t > 0) {
        MEM_CACHE.with(|mem| mem.borrow_mut().put_if_generation(key, packed, now.saturating_add(ttl), generation));
    }
}

/// The video id of a cache key `v1:{videoId}:{digest}`.
fn key_video(key: &str) -> Option<&str> {
    key.strip_prefix(KEY_VERSION)?.strip_prefix(':')?.rsplit_once(':').map(|(video, _)| video)
}

/// One answer in an isolate's memory.
struct MemEntry {
    /// The stream as `pack` makes it (about a fifth of the text). A boxed slice has no spare
    /// capacity, so the heap it holds is exactly the `len()` the cache counts.
    packed: Box<[u8]>,
    /// Unix seconds; from then on it is gone.
    expires_at: u64,
    /// The use number of its last put or hit. A queue pair with another number is stale.
    used: u64,
}

/// A small least-recently-used cache of answers, one per isolate, bounded by the bytes of its
/// keys and packed answers (`bytes` is exactly their sum). Recency is a queue of
/// (use number, key): every put or hit pushes a pair, eviction pops from the front and skips
/// pairs whose number no longer matches the entry, and the queue is rebuilt from the entries
/// once stale pairs outnumber live ones, so it never grows without bound.
struct MemCache {
    entries: HashMap<Rc<str>, MemEntry>,
    queue: VecDeque<(u64, Rc<str>)>,
    bytes: usize,
    max_bytes: usize,
    uses: u64,
    /// Goes up on every invalidation (`forget_videos`). A request takes it before its lookups and
    /// only keeps what it found if it is unchanged (`put_if_generation`), so a lookup that
    /// overlapped an `/invalidate` can't put the invalidated answer back.
    generation: u64,
}

impl MemCache {
    fn new(max_bytes: usize) -> MemCache {
        MemCache { entries: HashMap::new(), queue: VecDeque::new(), bytes: 0, max_bytes, uses: 0, generation: 0 }
    }

    /// The packed answer under `key`, if it hasn't expired; an expired one is dropped. A hit
    /// makes it the most recently used.
    fn get(&mut self, key: &str, now: u64) -> Option<Vec<u8>> {
        let (name, entry) = self.entries.get_key_value(key)?;
        if now >= entry.expires_at {
            self.remove(key);
            return None;
        }
        let name = Rc::clone(name);
        self.uses += 1;
        let uses = self.uses;
        let entry = self.entries.get_mut(key)?;
        entry.used = uses;
        let packed = entry.packed.to_vec();
        self.mark_used(uses, name);
        Some(packed)
    }

    /// Stores `packed` under `key` until `expires_at`, replacing what was there and evicting
    /// the least recently used entries to make room. An entry bigger than the whole cache is
    /// not stored (and the old one under its key is dropped). Returns whether it was stored.
    fn put(&mut self, key: &str, packed: Vec<u8>, expires_at: u64) -> bool {
        // Drops any spare capacity, so what is kept is exactly what is counted.
        let packed = packed.into_boxed_slice();
        self.remove(key);
        let size = key.len() + packed.len();
        if size > self.max_bytes {
            return false;
        }
        while self.bytes + size > self.max_bytes && self.evict_oldest() {}
        self.uses += 1;
        let name: Rc<str> = Rc::from(key);
        self.entries.insert(Rc::clone(&name), MemEntry { packed, expires_at, used: self.uses });
        self.bytes += size;
        self.mark_used(self.uses, name);
        true
    }

    /// `put`, unless an invalidation ran since `generation` was taken. Returns whether it was
    /// stored.
    fn put_if_generation(&mut self, key: &str, packed: Vec<u8>, expires_at: u64, generation: u64) -> bool {
        generation == self.generation && self.put(key, packed, expires_at)
    }

    /// Drops the entry under `key`. Returns whether there was one.
    fn remove(&mut self, key: &str) -> bool {
        match self.entries.remove_entry(key) {
            Some((name, entry)) => {
                self.bytes -= name.len() + entry.packed.len();
                self.compact_if_stale();
                true
            }
            None => false,
        }
    }

    /// Drops every entry of these videos (keys `v1:{videoId}:...`) and starts a new generation,
    /// so lookups already under way don't put them back. Returns how many there were.
    fn forget_videos(&mut self, video_ids: &[String]) -> usize {
        self.generation += 1;
        let ids: HashSet<&str> = video_ids.iter().map(String::as_str).collect();
        let (before, mut freed) = (self.entries.len(), 0);
        self.entries.retain(|name, entry| {
            let gone = key_video(name).is_some_and(|video| ids.contains(video));
            if gone {
                freed += name.len() + entry.packed.len();
            }
            !gone
        });
        self.bytes -= freed;
        self.compact_if_stale();
        before - self.entries.len()
    }

    /// Evicts the least recently used entry. Returns false when there is none.
    fn evict_oldest(&mut self) -> bool {
        while let Some((used, name)) = self.queue.pop_front() {
            if self.entries.get(&name).is_some_and(|entry| entry.used == used) {
                self.remove(&name);
                return true;
            }
        }
        false
    }

    fn mark_used(&mut self, used: u64, name: Rc<str>) {
        self.queue.push_back((used, name));
        self.compact_if_stale();
    }

    /// Rebuilds the queue from the live entries once it holds more stale pairs than live ones
    /// (plus some slack), so the rebuild's cost is spread over the pushes that made it stale.
    fn compact_if_stale(&mut self) {
        if self.queue.len() <= 2 * self.entries.len() + MEM_QUEUE_SLACK {
            return;
        }
        let mut live: Vec<(u64, Rc<str>)> = self.entries.iter().map(|(name, entry)| (entry.used, Rc::clone(name))).collect();
        live.sort_unstable_by_key(|(used, _)| *used);
        self.queue = live.into();
    }
}

// ------------------------------------------------------------------------- edge cache

/// The made-up GET URL a slot is kept under in the edge cache. Its slots are `v2:{videoId}:{0-7}`,
/// all URL-safe, so the colons become path separators and nothing needs escaping.
fn edge_url(slot: &str) -> String {
    format!("{EDGE_CACHE_ORIGIN}/{}", slot.replace(':', "/"))
}

/// How long the edge cache may keep this answer (see `free_ttl`), at most a day. `None` for an
/// answer without lyrics.
fn edge_ttl(body: &str, now: u64, max: u64) -> Option<u64> {
    if !stream_has_lyrics(body) {
        return None;
    }
    free_ttl(body, now, max.min(MAX_EDGE_TTL_SECS))
}

/// `EDGE_TTL_SECS`: the default when missing or not a whole number, at most a day, 0 for off.
fn edge_ttl_var(env: &Env) -> u64 {
    parse_edge_ttl(env.var("EDGE_TTL_SECS").ok().map(|v| v.to_string()).as_deref())
}

fn parse_edge_ttl(value: Option<&str>) -> u64 {
    parse_ttl_setting(value, DEFAULT_EDGE_TTL_SECS, MAX_EDGE_TTL_SECS)
}

/// The header an edge copy carries its cache key in, since several keys share a slot.
const EDGE_KEY_HEADER: &str = "x-lyrics-key";

/// The header an edge copy carries its expiry in (Unix seconds), so a copy taken from it into
/// memory never outlives it.
const EDGE_EXPIRES_HEADER: &str = "x-lyrics-expires-at";

/// The header an edge copy carries its writer in, `{isolate}:{generation}` (see `edge_writer`),
/// so a late cleanup can tell its own copy from a newer one. Like `EDGE_EXPIRES_HEADER` it never
/// reaches a client: `sse` builds a new response.
const EDGE_GEN_HEADER: &str = "x-lyrics-gen";

thread_local! {
    /// A random id for this isolate. Generations count per isolate while the edge cache is
    /// shared by every isolate of the location, so a generation only means something next to it.
    static ISOLATE_ID: u64 = (js_sys::Math::random() * (1u64 << 53) as f64) as u64;
}

/// `EDGE_GEN_HEADER` for a copy this isolate writes at `generation`.
fn edge_writer(generation: u64) -> String {
    format!("{}:{generation}", ISOLATE_ID.with(|id| *id))
}

/// The generation in an `EDGE_GEN_HEADER` value, if `isolate` wrote it. A copy from another
/// isolate (or without a readable value) gives `None`: its generation can't be compared.
fn edge_writer_generation(value: Option<&str>, isolate: u64) -> Option<u64> {
    let (writer, generation) = value?.trim().split_once(':')?;
    if writer.parse::<u64>().ok()? != isolate {
        return None;
    }
    generation.parse().ok()
}

/// Whether a late cleanup deletes the edge copy now stored, after this isolate wrote one at
/// `written` and an `/invalidate` ran meanwhile. `stored` is the stored copy's generation from
/// `edge_writer_generation`. Only a copy this isolate wrote after a later invalidation is
/// known to be fresh and kept; anything else may be the stale one and goes, which at worst
/// costs one more miss.
fn should_drop_edge_copy(stored: Option<u64>, written: u64) -> bool {
    !matches!(stored, Some(stored) if stored > written)
}

/// The `Cache-Control` an edge copy is stored with: the edge cache drops it after `ttl` seconds.
fn edge_cache_control(ttl: u64) -> String {
    format!("public, max-age={ttl}")
}

/// The location's default cache, or `None` where the runtime has none. `Cache::default()`
/// panics without `caches.default`, which would trap the whole worker, so it is checked first.
fn edge_cache() -> Option<Cache> {
    let get = |target: &js_sys::Object, name: &str| js_sys::Reflect::get(target, &name.into()).ok().filter(|v| v.is_object());
    let caches = get(&js_sys::global(), "caches")?;
    get(caches.unchecked_ref(), "default")?;
    Some(Cache::default())
}

/// The packed edge copy at `url`, if there is one for `key`, with the Unix time it expires at. Any
/// failure counts as none.
async fn edge_get(url: &str, key: &str) -> Option<(Vec<u8>, u64)> {
    let cache = edge_cache()?;
    match cache.get(url, false).await {
        Ok(Some(mut resp)) if resp.status_code() == 200 => {
            let header = |name: &str| resp.headers().get(name).ok().flatten();
            if header(EDGE_KEY_HEADER).as_deref() != Some(key) {
                return None;
            }
            let expires_at = parse_time(header(EDGE_EXPIRES_HEADER).as_deref());
            resp.bytes().await.ok().map(|packed| (packed, expires_at))
        }
        Ok(_) => None,
        Err(_) => {
            console_log!("lyrics: edge cache read failed, treated as a miss");
            None
        }
    }
}

/// Puts an edge copy after the answer has gone out, unless an `/invalidate` ran in this isolate
/// since `generation` was taken; if one runs while the put is under way, the copy is deleted
/// again, unless a newer request of this isolate has already replaced it
/// (`should_drop_edge_copy`). Failures are only logged.
fn edge_put_later(ctx: &Context, url: String, key: String, packed: Vec<u8>, ttl: u64, generation: u64) {
    let expires_at = now_secs().saturating_add(ttl);
    ctx.wait_until(async move {
        if mem_generation() != generation {
            return;
        }
        let Some(cache) = edge_cache() else { return };
        let copy = Response::from_bytes(packed).and_then(|mut resp| {
            // Plain bytes to the edge cache (no `content-encoding`), so nothing unpacks them on the way.
            resp.headers_mut().set("content-type", "application/octet-stream")?;
            resp.headers_mut().set("cache-control", &edge_cache_control(ttl))?;
            resp.headers_mut().set(EDGE_KEY_HEADER, &key)?;
            resp.headers_mut().set(EDGE_EXPIRES_HEADER, &expires_at.to_string())?;
            resp.headers_mut().set(EDGE_GEN_HEADER, &edge_writer(generation))?;
            Ok(resp)
        });
        let stored = match copy {
            Ok(copy) => cache.put(url.as_str(), copy).await,
            Err(e) => Err(e),
        };
        if stored.is_err() {
            console_log!("lyrics: edge cache write failed, ignored");
        } else if mem_generation() != generation
            && should_drop_edge_copy(edge_stored_generation(&cache, &url).await, generation)
            && cache.delete(url.as_str(), false).await.is_err()
        {
            console_log!("edge cache: an invalidated copy's delete failed, ignored");
        }
    });
}

/// The generation of the edge copy at `url` if this isolate wrote it (`edge_writer_generation`);
/// `None` for none, another isolate's, or a failed read.
async fn edge_stored_generation(cache: &Cache, url: &str) -> Option<u64> {
    let resp = cache.get(url, false).await.ok().flatten()?;
    let value = resp.headers().get(EDGE_GEN_HEADER).ok().flatten();
    edge_writer_generation(value.as_deref(), ISOLATE_ID.with(|id| *id))
}

/// Deletes edge copies, in this location only. Failures are only logged.
async fn edge_delete(urls: Vec<String>) {
    let Some(cache) = edge_cache() else { return };
    let mut failed = 0;
    for batch in urls.chunks(DELETE_CHUNK) {
        failed += join_all(batch.iter().map(|url| cache.delete(url, false))).await.iter().filter(|r| r.is_err()).count();
    }
    if failed > 0 {
        console_log!("edge cache: {failed} deletes failed, ignored");
    }
}

/// The first two bytes of a gzip stream. A stored answer is text that starts with `event:` or
/// `data:`, so these bytes tell a packed value from one stored as plain text.
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// A stream as it is stored: gzipped, about a fifth of its size. If compressing fails (it
/// writes to memory, so it should not), the plain text is stored, which `unpack` reads too.
fn pack(text: &str) -> Vec<u8> {
    use std::io::Write;
    let mut gz = flate2::write::GzEncoder::new(Vec::with_capacity(text.len() / 4), flate2::Compression::default());
    match gz.write_all(text.as_bytes()).and_then(|()| gz.finish()) {
        Ok(packed) => packed,
        Err(_) => text.as_bytes().to_vec(),
    }
}

/// A stored value back as its stream: gzip from `pack`, or the plain text that was stored
/// before answers were packed. `None` if it is neither.
fn unpack(stored: &[u8]) -> Option<String> {
    if !stored.starts_with(&GZIP_MAGIC) {
        return String::from_utf8(stored.to_vec()).ok();
    }
    use std::io::Read;
    let mut text = String::new();
    flate2::read::GzDecoder::new(stored).read_to_string(&mut text).ok()?;
    Some(text)
}

/// Whether the caller is over the per-IP limit on all `/v2/lyrics` requests (`ALL_LIMIT`).
/// Skipped without a `cf-connecting-ip` header (see the `MISS_LIMIT` check). Fails open: if the
/// limiter itself errors the request is allowed, since this limit only guards cost and must not
/// take lyrics down. Logs a fixed string only, never the IP.
async fn all_requests_limited(req: &Request, env: &Env) -> Result<bool> {
    let Some(ip) = req.headers().get("cf-connecting-ip")? else {
        return Ok(false);
    };
    let limited = over_limit(env, "ALL_LIMIT", ip).await;
    if limited {
        console_log!("lyrics: limited (all requests)");
    }
    Ok(limited)
}

/// Whether `ip` is over the limit of the rate limiter bound as `binding`. Fails open: if the
/// limiter itself errors the request is allowed, since these limits only guard cost and must not
/// take lyrics down (the app treats a 5xx as "proxy down"). Logs a fixed string only, never the IP.
async fn over_limit(env: &Env, binding: &str, ip: String) -> bool {
    let outcome = match env.rate_limiter(binding) {
        Ok(limiter) => limiter.limit(ip).await,
        Err(e) => Err(e),
    };
    match outcome {
        Ok(outcome) => !outcome.success,
        Err(_) => {
            console_log!("lyrics: limiter failed, allowed");
            false
        }
    }
}

/// The 429 for a caller over a rate limit.
fn limited_response() -> Result<Response> {
    let mut resp = Response::error("too many requests", 429)?;
    resp.headers_mut().set("retry-after", DEFAULT_RETRY_AFTER)?;
    resp.headers_mut().set("x-cache", "limited")?;
    Ok(resp)
}

/// The answer to send for an upstream status other than 200.
fn failed_upstream(answer: Upstream) -> Result<Response> {
    match classify_status(answer.status) {
        StatusOutcome::AuthRejected => {
            // Our key was refused. Not passed on: the app would take a 403 for an expired
            // token and run its old token refresh.
            console_log!("lyrics: error, upstream auth rejected");
            bypass(Response::error("lyrics service unavailable", 503)?)
        }
        StatusOutcome::RateLimited => {
            console_log!("lyrics: bypass, upstream rate limited");
            let wait = retry_after_value(answer.retry_after.as_deref());
            let mut resp = Response::error("too many requests", 429)?;
            resp.headers_mut().set("retry-after", &wait)?;
            bypass(resp)
        }
        StatusOutcome::Pass(status) => {
            console_log!("lyrics: bypass, upstream status {status}");
            let mut resp = Response::ok(answer.body)?.with_status(status);
            resp.headers_mut().set("content-type", "text/event-stream")?;
            bypass(resp)
        }
        StatusOutcome::BadGateway => {
            console_log!("lyrics: error, upstream status {}", answer.status);
            bypass(Response::error("bad answer from upstream", 502)?)
        }
    }
}

/// The `Retry-After` to send for an upstream 429: the upstream's own number of seconds,
/// capped at `MAX_RETRY_AFTER_SECS`, or the default when it is missing or not a number.
fn retry_after_value(upstream: Option<&str>) -> String {
    match upstream.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(secs) => secs.min(MAX_RETRY_AFTER_SECS).to_string(),
        None => DEFAULT_RETRY_AFTER.to_owned(),
    }
}

fn bypass(mut resp: Response) -> Result<Response> {
    resp.headers_mut().set("x-cache", "bypass")?;
    Ok(resp)
}

/// A plain-text error answer.
fn text_error(message: &str, status: u16) -> Result<Response> {
    Response::error(message, status)
}

/// 411 without a Content-Length (the app's form posts always send one), 413 over the limit.
/// `refuse` builds the answer (plain text, or JSON for `/invalidate`).
fn check_length(req: &Request, max: usize, refuse: fn(&str, u16) -> Result<Response>) -> Result<Option<Response>> {
    match req.headers().get("content-length")?.and_then(|n| n.parse::<usize>().ok()) {
        None => Ok(Some(refuse("length required", 411)?)),
        Some(n) if n > max => Ok(Some(refuse("request too large", 413)?)),
        Some(_) => Ok(None),
    }
}

fn sse(body: String, cache: &str) -> Result<Response> {
    let mut resp = Response::ok(body)?;
    resp.headers_mut().set("content-type", "text/event-stream")?;
    resp.headers_mut().set("cache-control", "no-store")?;
    resp.headers_mut().set("x-cache", cache)?;
    Ok(resp)
}

/// Whether the client takes a gzipped answer. Read from `request.cf.clientAcceptEncoding`:
/// Cloudflare replaces the `accept-encoding` header with its own. Without it, no.
fn takes_gzip(req: &Request) -> bool {
    let get = |target: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(target, &name.into()).ok();
    let sent = get(req.inner().as_ref(), "cf").filter(|cf| cf.is_object()).and_then(|cf| get(&cf, "clientAcceptEncoding"));
    accepts_gzip(&sent.and_then(|v| v.as_string()).unwrap_or_default())
}

/// Whether an `Accept-Encoding` value names gzip without refusing it (`gzip;q=0`).
fn accepts_gzip(value: &str) -> bool {
    value.split(',').any(|item| {
        let mut parts = item.split(';').map(str::trim);
        let named = parts.next().is_some_and(|name| name.eq_ignore_ascii_case("gzip"));
        let weight = parts.find_map(|p| p.strip_prefix("q=").or_else(|| p.strip_prefix("Q=")));
        named && weight.is_none_or(|q| q.trim().parse::<f32>().is_ok_and(|q| q > 0.0))
    })
}

/// The answer for a packed copy: its bytes as they are, or the text for a client that doesn't take
/// gzip. `None` when the copy can't be read.
fn send_packed(packed: &[u8], cache: &str, gzip_ok: bool) -> Result<Option<Response>> {
    if !gzip_ok || !packed.starts_with(&GZIP_MAGIC) {
        return unpack(packed).map(|text| sse(text, cache)).transpose();
    }
    let resp = ResponseBuilder::new()
        .with_header("content-type", "text/event-stream")?
        .with_header("cache-control", "no-store")?
        .with_header("content-encoding", "gzip")?
        .with_header("x-cache", cache)?
        // Already gzipped: the runtime must not zip it again.
        .with_encode_body(EncodeBody::Manual)
        .fixed(packed.to_vec());
    Ok(Some(resp))
}

struct Upstream {
    status: u16,
    body: String,
    retry_after: Option<String>,
}

async fn ask_upstream(upstream: &str, api_key: &str, user_agent: &str, form: &[(&str, &str)]) -> Result<Upstream> {
    let headers = Headers::new();
    headers.set("content-type", "application/x-www-form-urlencoded")?;
    headers.set("user-agent", user_agent)?;
    attach_api_key(&headers, api_key)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_body(Some(encode_form(form).into()));
    let url = format!("{}/v2/lyrics", upstream.trim_end_matches('/'));
    let mut resp = Fetch::Request(Request::new_with_init(&url, &init)?).send().await?;
    let status = resp.status_code();
    let retry_after = resp.headers().get("retry-after")?;
    Ok(Upstream { status, body: resp.text().await?, retry_after })
}

/// The header that carries the API key upstream: the partner key header of the upstream's
/// `/v2/lyrics` (plain key, no `Bearer` prefix). No `Authorization` header is sent.
const API_KEY_HEADER: &str = "x-api-key";

fn attach_api_key(headers: &Headers, api_key: &str) -> Result<()> {
    headers.set(API_KEY_HEADER, api_key)
}

/// Seconds since the Unix epoch.
fn now_secs() -> u64 {
    Date::now().as_millis() / 1000
}

fn ttl_var(env: &Env, name: &str, default: u64) -> u64 {
    let ttl = env.var(name).ok().and_then(|v| v.to_string().parse().ok()).unwrap_or(default);
    ttl.max(MIN_TTL_SECS)
}

// ------------------------------------------------------------------------- /invalidate

/// A JSON answer in the shape of the API's `/unison/invalidate` errors.
fn invalidate_error(message: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&serde_json::json!({ "success": false, "error": message }))?.with_status(status))
}

/// The callback of the upstream's partner keys, in the format of its `/unison/invalidate`:
/// 403 for a bad or missing bearer secret, 400 for a bad body, and
/// `{"success": true, "invalidated": N}` (a 2xx is all the sender checks) where N is the
/// number of distinct valid ids sent.
/// Our cache holds several entries per video (one per set of song details), so every slot of the
/// video is deleted. A failed or cut-short batch answers 502 with
/// `{"success": false, "invalidated": <ids fully done>}`; resend the whole batch.
async fn invalidate(req: &mut Request, env: &Env) -> Result<Response> {
    let secret = env.secret("INVALIDATE_SECRET").map(|s| s.to_string()).unwrap_or_default();
    let sent = req.headers().get("authorization")?.unwrap_or_default();
    let sent = sent.strip_prefix("Bearer ").map_or("", str::trim);
    // An unset secret never matches, so the endpoint stays shut until it is set.
    if secret.is_empty() || !constant_time_eq(sent.as_bytes(), secret.as_bytes()) {
        return invalidate_error("Unauthorized", 403);
    }
    if let Some(refused) = check_length(req, MAX_INVALIDATE_BODY, invalidate_error)? {
        return Ok(refused);
    }
    let body = req.bytes().await?;
    if body.len() > MAX_INVALIDATE_BODY {
        return invalidate_error("request too large", 413);
    }
    let Some(ids) = parse_invalidate(&body) else {
        return invalidate_error(&format!("videoIds must be an array of at most {MAX_INVALIDATE_IDS} ids"), 400);
    };
    let bucket = env.bucket(BUCKET_BINDING)?;
    let old_kv = env.kv(OLD_KV_BINDING).ok();
    // This isolate's memory copies of every entry of the videos. Each `forget_videos` also starts
    // a new generation, so a request whose lookups overlap any step below doesn't keep what it
    // found: first so nothing here serves them any more, again after the stored copies are deleted, and last
    // after the edge deletes, so a request that read an edge copy before it was gone can't put
    // it back. Other isolates keep theirs until `MEM_TTL_SECS` runs out.
    let mut forgotten = forget_videos(&ids);
    let (mut done, mut complete) = (ids.len(), true);
    for batch in slots_of(&ids, BUCKET_SLOTS).chunks(R2_DELETE_MAX) {
        if bucket.delete_multiple(batch.to_vec()).await.is_err() {
            (done, complete) = (0, false);
        }
    }
    // What is still stored from before slots, in the bucket and in the old KV namespace, has to be
    // listed. Both share one operation budget.
    let mut ops = 0;
    let old_bucket = v1_keys_in_use(env).then_some(Storage::Bucket(&bucket));
    for store in [old_bucket, old_kv.as_ref().map(Storage::Kv)].into_iter().flatten() {
        let (store_done, store_complete, store_ops) = delete_variants(&store, &ids, ops).await;
        done = done.min(store_done);
        complete &= store_complete;
        ops = store_ops;
    }
    console_log!("invalidate: {done} of {} ids done", ids.len());
    forgotten += forget_videos(&ids);
    console_log!("invalidate: {forgotten} memory copies dropped");
    // The edge copies, in this location only, awaited before the answer: the edge cache has no
    // worldwide delete, so other locations keep theirs until `EDGE_TTL_SECS` runs out.
    edge_delete(slots_of(&ids, EDGE_SLOTS).iter().map(|slot| edge_url(slot)).collect()).await;
    forget_videos(&ids);
    if complete {
        Ok(Response::from_json(&serde_json::json!({ "success": true, "invalidated": ids.len() }))?)
    } else {
        Ok(Response::from_json(&serde_json::json!({ "success": false, "invalidated": done }))?.with_status(502))
    }
}

/// `MemCache::forget_videos` on this isolate's memory cache.
fn forget_videos(ids: &[String]) -> usize {
    MEM_CACHE.with(|mem| mem.borrow_mut().forget_videos(ids))
}

/// Where answers named by their whole cache key (`v1:...`) are: the bucket, as stored before slots,
/// or the KV namespace from before it.
enum Storage<'a> {
    Bucket(&'a Bucket),
    Kv(&'a kv::KvStore),
}

impl Storage<'_> {
    /// One page of the keys under `prefix`, and the cursor of the next page if there is one.
    async fn list_page(&self, prefix: &str, cursor: Option<String>) -> std::result::Result<(Vec<String>, Option<String>), ()> {
        match self {
            Storage::Bucket(bucket) => {
                let mut list = bucket.list().prefix(prefix);
                if let Some(c) = cursor {
                    list = list.cursor(c);
                }
                let page = list.execute().await.map_err(|_| ())?;
                let next = if page.truncated() { page.cursor() } else { None };
                Ok((page.objects().iter().map(|object| object.key()).collect(), next))
            }
            Storage::Kv(kv) => {
                let mut list = kv.list().prefix(prefix.to_owned());
                if let Some(c) = cursor {
                    list = list.cursor(c);
                }
                let page = list.execute().await.map_err(|_| ())?;
                let next = if page.list_complete { None } else { page.cursor };
                Ok((page.keys.into_iter().map(|k| k.name).collect(), next))
            }
        }
    }

    async fn delete(&self, key: &str) -> std::result::Result<(), ()> {
        match self {
            Storage::Bucket(bucket) => bucket.delete(key).await.map_err(|_| ()),
            Storage::Kv(kv) => kv.delete(key).await.map_err(|_| ()),
        }
    }
}

/// Deletes every entry of the given videos from one store. `ops` is the number of storage
/// operations the invocation has already made. Returns how many ids are fully done, whether all
/// of them are, and the operations made so far. Stops at the first failed list or delete, or when
/// the operation budget of one invocation runs out; the caller retries the batch.
async fn delete_variants(store: &Storage<'_>, ids: &[String], mut ops: usize) -> (usize, bool, usize) {
    let mut done = 0;
    for chunk in ids.chunks(DELETE_CHUNK) {
        // At least one list call per id.
        if ops + chunk.len() > STORE_OPS_PER_CALL {
            return (done, false, ops);
        }
        let list_ops = Cell::new(0);
        let listed = join_all(chunk.iter().map(|id| list_keys(store, id, ops, &list_ops))).await;
        ops += list_ops.get();
        let mut chunk_ok = true;
        let mut keys = Vec::new();
        for result in listed {
            match result {
                Ok(found) => keys.extend(found),
                Err(()) => chunk_ok = false,
            }
        }
        // Delete what the budget allows even when the chunk can't finish, so a retry gets further.
        let allowed = STORE_OPS_PER_CALL.saturating_sub(ops);
        if keys.len() > allowed {
            keys.truncate(allowed);
            chunk_ok = false;
        }
        for batch in keys.chunks(DELETE_CHUNK) {
            ops += batch.len();
            if join_all(batch.iter().map(|key| store.delete(key))).await.iter().any(|r| r.is_err()) {
                chunk_ok = false;
            }
        }
        if !chunk_ok {
            return (done, false, ops);
        }
        done += chunk.len();
    }
    (done, true, ops)
}

/// Every key of one video in a store, following the list cursor to the end. `spent` is the
/// number of storage operations already used before this chunk; `used` counts the list pages of
/// the chunk. Errs when a page fails or the operation budget is gone.
async fn list_keys(store: &Storage<'_>, video_id: &str, spent: usize, used: &Cell<usize>) -> std::result::Result<Vec<String>, ()> {
    let prefix = format!("{KEY_VERSION}:{video_id}:");
    let mut names = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        if spent + used.get() >= STORE_OPS_PER_CALL {
            return Err(());
        }
        used.set(used.get() + 1);
        let (page, next) = store.list_page(&prefix, cursor.take()).await?;
        names.extend(page);
        match next {
            Some(next) => cursor = Some(next),
            None => return Ok(names),
        }
    }
}

// ------------------------------------------------------------------------- pure logic

const KEY_VERSION: &str = "v1";
/// Joins the key's fields. Canonical text has no control characters, so it never appears in a field.
const FIELD_SEP: char = '\u{1f}';

/// The song details of a request in the one form that is keyed, stored under and sent upstream.
/// The stored answer must be a function of exactly what the upstream was asked, so the cache key
/// and the upstream form are both built from this and never from the raw client strings.
struct Details {
    /// Trimmed, whitespace and control characters collapsed to single spaces; case kept (the
    /// providers may be case-sensitive). `None` when the client sent no such field.
    song: Option<String>,
    artist: Option<String>,
    /// `None` when absent or empty once canonical: then it is neither sent nor keyed.
    album: Option<String>,
    /// Plain ASCII digits without leading zeros (`0215` becomes `215`) when `duration_plain`.
    /// Anything else (`2.15e2`, `+215`, `215.`, `215.0`, inner spaces) is forwarded as the
    /// client sent it, only trimmed, so odd clients behave as before, but is never stored:
    /// no other spelling may share the key of the normal one.
    duration: Option<String>,
    duration_plain: bool,
}

impl Details {
    fn from_fields(fields: &[(String, String)]) -> Details {
        let text = |name: &str| field(fields, name).map(canonical_text);
        let duration = field(fields, "duration");
        let duration_plain = duration.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
        let duration = duration.map(|d| if duration_plain { strip_leading_zeros(d) } else { d.trim().to_owned() });
        Details { song: text("song"), artist: text("artist"), album: text("album").filter(|a| !a.is_empty()), duration, duration_plain }
    }

    /// Whether an answer may be stored. The request must have carried what the API needs to
    /// find the right song: a length from 1 second to 2 hours as plain digits (without it the
    /// API only finds plain lyrics, as the app's own cache rule says), a song and an artist.
    fn storable(&self) -> bool {
        let named = |v: &Option<String>| v.as_deref().is_some_and(|v| !v.is_empty());
        let seconds = self.duration.as_deref().and_then(|d| d.parse::<u32>().ok());
        self.duration_plain && seconds.is_some_and(|s| (1..=MAX_DURATION_SECS).contains(&s)) && named(&self.song) && named(&self.artist)
    }
}

/// The one place the cache key is built: `v1:{videoId}:{sha256 of the canonical details}`.
/// The upstream picks lyrics by song, artist, album and length (not by video id), and its own
/// cache is keyed by the same fields. So the key has to be too: with the video alone, one
/// client's wrong details for a video would be served to every other client. The video id
/// stays a readable prefix so every entry of a video can be found. The bucket and the edge cache
/// keep an answer under its slot instead (`slot_name`).
fn cache_key(video_id: &str, details: &Details) -> String {
    let get = |v: &Option<String>| v.clone().unwrap_or_default();
    let parts = [get(&details.song), get(&details.artist), get(&details.album), get(&details.duration)];
    let digest = Sha256::digest(parts.join(&FIELD_SEP.to_string()).as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("{KEY_VERSION}:{video_id}:{hex}")
}

/// Trimmed, every run of whitespace or control characters (U+001F included) collapsed to one
/// ASCII space. The case is kept.
fn canonical_text(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Digits without leading zeros; "0" stays "0".
fn strip_leading_zeros(digits: &str) -> String {
    let stripped = digits.trim_start_matches('0');
    if stripped.is_empty() { "0".to_owned() } else { stripped.to_owned() }
}

fn valid_video_id(id: &str) -> bool {
    valid_id_up_to(id, 32)
}

fn valid_id_up_to(id: &str, max_len: usize) -> bool {
    (1..=max_len).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn parse_form(body: &[u8]) -> Vec<(String, String)> {
    form_urlencoded::parse(body).into_owned().collect()
}

/// The first value of a field.
fn field<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
    fields.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// The form sent upstream: the canonical details (the same values the cache key hashes), the
/// already-checked video id, and `alwaysFetchMetadata` always false, as the app sends it.
/// Fields the client didn't send, and an empty album, are left out.
fn upstream_form<'a>(details: &'a Details, video_id: &'a str) -> Vec<(&'static str, &'a str)> {
    let mut form = vec![("videoId", video_id)];
    let optional = [("song", &details.song), ("artist", &details.artist), ("duration", &details.duration), ("album", &details.album)];
    form.extend(optional.into_iter().filter_map(|(name, value)| value.as_deref().map(|v| (name, v))));
    form.push(("alwaysFetchMetadata", "false"));
    form
}

fn encode_form(fields: &[(&str, &str)]) -> String {
    form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish()
}

/// What to do with an upstream status other than 200.
#[derive(Debug, PartialEq)]
enum StatusOutcome {
    /// 401 or 403: our API key was refused.
    AuthRejected,
    /// 429.
    RateLimited,
    /// Another error status, passed on with its body.
    Pass(u16),
    /// A status that can't be passed on: one without a body (204, 205, 304) or not an error.
    BadGateway,
}

fn classify_status(status: u16) -> StatusOutcome {
    match status {
        401 | 403 => StatusOutcome::AuthRejected,
        429 => StatusOutcome::RateLimited,
        400..=599 => StatusOutcome::Pass(status),
        _ => StatusOutcome::BadGateway,
    }
}

/// The User-Agent sent upstream: the client's own when it starts with `ytm-rs/` (the upstream
/// requires that), cleaned up and capped; otherwise the proxy's own.
fn upstream_user_agent(incoming: Option<&str>) -> String {
    let cleaned: String = incoming.unwrap_or_default().chars().filter(|c| matches!(c, ' '..='~')).take(MAX_USER_AGENT_LEN).collect();
    let cleaned = cleaned.trim();
    if cleaned.starts_with(USER_AGENT_PREFIX) { cleaned.to_owned() } else { FALLBACK_USER_AGENT.to_owned() }
}

/// What a stream says about Spicy lyrics.
#[derive(Debug, PartialEq)]
enum SpicyFetch {
    /// No Spicy lyrics in the stream.
    None,
    /// Spicy lyrics, fetched upstream at this Unix time (seconds). The oldest, if several.
    At(u64),
    /// Spicy lyrics without a usable `fetchedAt`.
    Unknown,
}

fn spicy_fetch(body: &str) -> SpicyFetch {
    let mut found = SpicyFetch::None;
    for (event, data) in events(body) {
        if event != "provider" || data.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&data) else { continue };
        if !v["provider"].as_str().is_some_and(|p| p.eq_ignore_ascii_case("spicy")) {
            continue;
        }
        let results = &v["results"];
        // No `results`, or no/empty lyrics, means no Spicy lyrics. Any other shape (an object, an
        // array, a number) still counts as Spicy, so an unexpected format can't dodge the expiry.
        let no_lyrics = match &results["lyrics"] {
            serde_json::Value::Null => true,
            serde_json::Value::String(s) => s.trim().is_empty(),
            _ => false,
        };
        if no_lyrics {
            continue;
        }
        // Seconds, as the upstream sends it. Not a positive whole number: unknown.
        let at = results["fetchedAt"].as_u64().filter(|t| *t > 0);
        found = match (found, at) {
            (SpicyFetch::Unknown, _) | (_, None) => SpicyFetch::Unknown,
            (SpicyFetch::At(old), Some(t)) => SpicyFetch::At(old.min(t)),
            (SpicyFetch::None, Some(t)) => SpicyFetch::At(t),
        };
    }
    found
}

/// Whether the stream has a `unison` provider event. The upstream's callbacks don't cover those
/// (they can be personal to a caller), so such an answer is never stored.
fn has_unison(body: &str) -> bool {
    events(body).any(|(event, data)| {
        event == "provider" && serde_json::from_str::<serde_json::Value>(&data).is_ok_and(|v| v["provider"].as_str().is_some_and(|p| p.eq_ignore_ascii_case("unison")))
    })
}

/// How long the bucket should keep a clean answer, or `None` to not store it. `normal_ttl` is the
/// regular TTL. Spicy lyrics cap it at `fetchedAt + 30 days - now`; with no usable `fetchedAt`
/// (so the age is unknown), already expired, or under `MIN_TTL_SECS` left, nothing is
/// stored. A fetch time in the future counts as now.
fn store_ttl(body: &str, now: u64, normal_ttl: u64) -> Option<u64> {
    if has_unison(body) {
        return None;
    }
    match spicy_fetch(body) {
        SpicyFetch::None => Some(normal_ttl),
        SpicyFetch::Unknown => None,
        SpicyFetch::At(fetched) => {
            let left = fetched.min(now).saturating_add(SPICY_MAX_AGE_SECS).saturating_sub(now);
            (left >= MIN_TTL_SECS).then_some(normal_ttl.min(left))
        }
    }
}

/// Whether a stored answer may still be served (the same rule as when it was stored).
fn servable(body: &str, now: u64) -> bool {
    store_ttl(body, now, MIN_TTL_SECS).is_some()
}

/// The (event, data) pairs of a stream, split like the app's parser does.
fn events(body: &str) -> impl Iterator<Item = (&str, String)> {
    body.split("\n\n").flat_map(|b| b.split("\r\n\r\n")).map(|block| {
        let mut event = "";
        let mut data = String::new();
        for line in block.lines() {
            if let Some(e) = line.strip_prefix("event:") {
                event = e.trim();
            } else if let Some(d) = line.strip_prefix("data:") {
                data.push_str(d.trim());
            }
        }
        (event, data)
    })
}

/// Whether a stream is a clean Better Lyrics answer: one with its `metadata` or `done`
/// event, and no `error` event. An error or rate-limit payload also comes back as a 200.
/// (The same rule as `stream_clean` in the app's `src/lyrics.rs`.)
fn stream_clean(body: &str) -> bool {
    let (mut answered, mut error) = (false, false);
    for line in body.lines() {
        match line.strip_prefix("event:").map(str::trim) {
            Some("metadata" | "done") => answered = true,
            Some("error") => error = true,
            _ => {}
        }
    }
    answered && !error
}

/// Whether a clean stream carries any lyrics: a provider event whose `results` holds
/// non-empty text under `synced`, `plain` or `lyrics` (what the app reads). A stream
/// with only metadata is a confirmed "no lyrics".
fn stream_has_lyrics(body: &str) -> bool {
    events(body).any(|(event, data)| {
        if matches!(event, "metadata" | "done" | "error") || data.is_empty() {
            return false;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&data) else { return false };
        ["synced", "plain", "lyrics"].iter().any(|k| v["results"][k].as_str().is_some_and(|s| !s.trim().is_empty()))
    })
}

/// The distinct valid video ids of an invalidate body (first occurrence order), or None if
/// the body isn't a JSON object with a `videoIds` array of at most 500 entries. As in the
/// API, entries that aren't valid ids are skipped, not an error.
fn parse_invalidate(body: &[u8]) -> Option<Vec<String>> {
    let parsed: serde_json::Value = serde_json::from_slice(body).ok()?;
    let ids = parsed.get("videoIds")?.as_array()?;
    if ids.len() > MAX_INVALIDATE_IDS {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    Some(ids.iter().filter_map(|v| v.as_str()).filter(|id| valid_id_up_to(id, MAX_INVALIDATE_ID_LEN)).filter(|id| seen.insert(*id)).map(str::to_owned).collect())
}

/// Compares without stopping at the first difference.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_goes_in_the_upstream_key_header() {
        assert_eq!(API_KEY_HEADER, "x-api-key");
    }

    #[test]
    fn user_agent_is_forwarded_only_when_it_is_ours() {
        assert_eq!(upstream_user_agent(Some("ytm-rs/2.0.2 (windows)")), "ytm-rs/2.0.2 (windows)");
        assert_eq!(upstream_user_agent(Some("  ytm-rs/1.0  ")), "ytm-rs/1.0");
        assert_eq!(upstream_user_agent(Some("ytm-rs/1.0\r\nx-evil: 1\u{7}")), "ytm-rs/1.0x-evil: 1");
        assert_eq!(upstream_user_agent(Some("ytm-rs/1.0 \u{e9}")), "ytm-rs/1.0");
        let long = format!("ytm-rs/{}", "a".repeat(500));
        assert_eq!(upstream_user_agent(Some(&long)).len(), MAX_USER_AGENT_LEN);
        for other in [None, Some(""), Some("curl/8"), Some("Mozilla/5.0 ytm-rs/1"), Some("ytm-rs"), Some("YTM-RS/1"), Some("ytm-rs-lyrics-proxy/0.1.0")] {
            assert_eq!(upstream_user_agent(other), FALLBACK_USER_AGENT, "{other:?}");
        }
        assert!(FALLBACK_USER_AGENT.starts_with("ytm-rs/"));
    }

    fn spicy_stream(fetched_at: &str) -> String {
        format!("event: metadata\ndata: {{}}\n\nevent: provider\ndata: {{\"provider\":\"spicy\",\"results\":{{\"lyrics\":\"<tt/>\",\"timingType\":\"line\",\"attribution\":null,\"fetchedAt\":{fetched_at}}}}}\n\nevent: done\ndata: {{}}\n\n")
    }

    const NOW: u64 = 1_800_000_000;
    const DAY: u64 = 24 * 60 * 60;

    #[test]
    fn a_time_that_is_missing_or_unreadable_is_long_past() {
        assert_eq!(parse_time(Some(" 1800000100 ")), 1_800_000_100);
        for bad in [None, Some(""), Some("soon"), Some("-5"), Some("1.5")] {
            assert_eq!(parse_time(bad), 0, "{bad:?}");
        }
    }

    #[test]
    fn a_key_is_stored_in_one_of_its_videos_slots() {
        let ids = ["a_b-C".to_owned(), "x".to_owned()];
        let edge = slots_of(&ids, EDGE_SLOTS);
        assert_eq!(edge.len(), 16);
        assert_eq!((edge[0].as_str(), edge[7].as_str(), edge[8].as_str()), ("v2:a_b-C:0", "v2:a_b-C:7", "v2:x:0"));
        // Whatever the details, `/invalidate` deletes the slot they went to, in the bucket and at the edge.
        for slots in [BUCKET_SLOTS, EDGE_SLOTS] {
            let used: HashSet<String> = (1..2000).map(|n| slot_name("a_b-C", &key("a_b-C", "s", "a", "", &n.to_string()), slots)).collect();
            assert_eq!(used, slots_of(&ids[..1], slots).into_iter().collect());
        }
        assert_eq!(slot_name("abc", "v1:abc:002f", BUCKET_SLOTS), "v2:abc:47");
        assert_eq!(slot_name("abc", "v1:abc:002f", EDGE_SLOTS), "v2:abc:7");
    }

    #[test]
    fn gzip_is_only_sent_to_clients_that_take_it() {
        for yes in ["gzip", "gzip, br", "br, GZIP", "deflate;q=0.5, gzip;q=0.8", "gzip; q=1"] {
            assert!(accepts_gzip(yes), "{yes}");
        }
        for no in ["", "br", "identity", "gzip;q=0", "gzip; q=0.0, br", "notgzip", "gzip;q=x"] {
            assert!(!accepts_gzip(no), "{no}");
        }
    }

    #[test]
    fn packed_answers_unpack_to_the_same_stream() {
        for stream in [LRCLIB.to_owned(), spicy_stream("1700000000"), String::new(), "event: done\ndata: {}\n\n".repeat(5000), "na\u{ef}ve \u{6b4c}\u{8a5e} \u{1f3b5}\r\n".repeat(50)] {
            let packed = pack(&stream);
            assert!(packed.starts_with(&GZIP_MAGIC));
            assert_eq!(unpack(&packed).as_deref(), Some(stream.as_str()));
        }
        // Repetitive text, like lyrics markup, shrinks a lot.
        assert!(pack(&"event: done\ndata: {}\n\n".repeat(5000)).len() < 1000);
    }

    #[test]
    fn answers_stored_as_plain_text_are_still_read() {
        assert_eq!(unpack(LRCLIB.as_bytes()).as_deref(), Some(LRCLIB));
        assert_eq!(unpack(b"").as_deref(), Some(""));
    }

    #[test]
    fn a_damaged_stored_answer_is_not_served() {
        let packed = pack(LRCLIB);
        assert_eq!(unpack(&packed[..packed.len() / 2]), None);
        assert_eq!(unpack(&[0x1f, 0x8b, 0xff, 0x00]), None);
        assert_eq!(unpack(&[0xff, 0xfe, 0x00]), None);
        // Gzip of bytes that are not UTF-8.
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&[0xff, 0xfe]).unwrap();
        assert_eq!(unpack(&gz.finish().unwrap()), None);
    }

    #[test]
    fn no_spicy_keeps_the_normal_ttl() {
        assert_eq!(store_ttl(LRCLIB, NOW, 2_592_000), Some(2_592_000));
        assert_eq!(spicy_fetch(LRCLIB), SpicyFetch::None);
        // Spicy named but without lyrics: nothing to expire.
        let empty = "event: metadata\ndata: {}\n\nevent: provider\ndata: {\"provider\":\"spicy\",\"results\":{\"lyrics\":null,\"fetchedAt\":null}}\n\nevent: done\ndata: {}\n\n";
        assert_eq!(store_ttl(empty, NOW, 100), Some(100));
        // An empty string, or no `results` at all, is the same.
        let blank = "event: provider\ndata: {\"provider\":\"spicy\",\"results\":{\"lyrics\":\"\",\"fetchedAt\":null}}\n\nevent: done\ndata: {}\n\n";
        assert_eq!(spicy_fetch(blank), SpicyFetch::None);
        let no_results = "event: provider\ndata: {\"provider\":\"spicy\",\"results\":null}\n\nevent: done\ndata: {}\n\n";
        assert_eq!(spicy_fetch(no_results), SpicyFetch::None);
    }

    #[test]
    fn spicy_lyrics_of_an_unexpected_shape_still_count() {
        for lyrics in ["{\"lines\":[]}", "[]", "[\"a\"]", "5", "true"] {
            let body = format!("event: provider\ndata: {{\"provider\":\"spicy\",\"results\":{{\"lyrics\":{lyrics},\"fetchedAt\":null}}}}\n\nevent: done\ndata: {{}}\n\n");
            assert_eq!(spicy_fetch(&body), SpicyFetch::Unknown, "{lyrics}");
            assert_eq!(store_ttl(&body, NOW, 30 * DAY), None, "{lyrics}");
            // With a fresh fetch time they go through the 30-day rule.
            let fresh = body.replace("\"fetchedAt\":null", &format!("\"fetchedAt\":{NOW}"));
            assert_eq!(store_ttl(&fresh, NOW, 40 * DAY), Some(30 * DAY), "{lyrics}");
        }
    }

    #[test]
    fn fresh_spicy_shortens_the_ttl() {
        // Fetched 10 days ago: 20 days left.
        let body = spicy_stream(&(NOW - 10 * DAY).to_string());
        assert_eq!(spicy_fetch(&body), SpicyFetch::At(NOW - 10 * DAY));
        assert_eq!(store_ttl(&body, NOW, 30 * DAY), Some(20 * DAY));
        // A shorter normal TTL wins.
        assert_eq!(store_ttl(&body, NOW, 3 * DAY), Some(3 * DAY));
        // Fetched just now: the full 30 days.
        assert_eq!(store_ttl(&spicy_stream(&NOW.to_string()), NOW, 40 * DAY), Some(30 * DAY));
        // A fetch time in the future counts as now.
        assert_eq!(store_ttl(&spicy_stream(&(NOW + 5 * DAY).to_string()), NOW, 40 * DAY), Some(30 * DAY));
        // The oldest of several Spicy events decides.
        let two = format!("{}{}", spicy_stream(&(NOW - DAY).to_string()), spicy_stream(&(NOW - 20 * DAY).to_string()));
        assert_eq!(store_ttl(&two, NOW, 30 * DAY), Some(10 * DAY));
    }

    #[test]
    fn expired_or_nearly_expired_spicy_is_not_stored() {
        assert_eq!(store_ttl(&spicy_stream(&(NOW - 30 * DAY).to_string()), NOW, 30 * DAY), None);
        assert_eq!(store_ttl(&spicy_stream(&(NOW - 31 * DAY).to_string()), NOW, 30 * DAY), None);
        // Under the 60 s minimum left.
        assert_eq!(store_ttl(&spicy_stream(&(NOW - 30 * DAY + 59).to_string()), NOW, 30 * DAY), None);
        assert_eq!(store_ttl(&spicy_stream(&(NOW - 30 * DAY + 60).to_string()), NOW, 30 * DAY), Some(60));
    }

    #[test]
    fn spicy_without_a_usable_fetch_time_is_not_stored() {
        for bad in ["null", "\"1700000000\"", "-5", "0", "1.5", "\"soon\"", "true"] {
            assert_eq!(spicy_fetch(&spicy_stream(bad)), SpicyFetch::Unknown, "{bad}");
            assert_eq!(store_ttl(&spicy_stream(bad), NOW, 30 * DAY), None, "{bad}");
        }
        let missing = "event: provider\ndata: {\"provider\":\"spicy\",\"results\":{\"lyrics\":\"x\"}}\n\nevent: done\ndata: {}\n\n";
        assert_eq!(store_ttl(missing, NOW, 30 * DAY), None);
        // One good and one bad Spicy event: unknown wins.
        let mixed = format!("{}{}", spicy_stream(&NOW.to_string()), spicy_stream("null"));
        assert_eq!(store_ttl(&mixed, NOW, 30 * DAY), None);
    }

    #[test]
    fn stored_spicy_answers_are_dropped_on_a_hit_once_expired() {
        let body = spicy_stream(&(NOW - 29 * DAY).to_string());
        assert!(servable(&body, NOW));
        assert!(!servable(&body, NOW + 2 * DAY));
        assert!(servable(LRCLIB, NOW + 400 * DAY));
        assert!(!servable(&spicy_stream("null"), NOW));
    }

    #[test]
    fn unison_answers_are_never_stored() {
        let unison = format!("{LRCLIB}event: provider\ndata: {{\"provider\":\"unison\",\"results\":{{\"synced\":\"[00:01.00]x\"}}}}\n\n");
        assert!(stream_clean(&unison));
        assert_eq!(store_ttl(&unison, NOW, 100), None);
        assert!(!servable(&unison, NOW));
        assert!(!has_unison(LRCLIB));
    }

    #[test]
    fn unison_fields_are_never_forwarded() {
        assert_eq!(sent(b"videoId=abc&song=s&artist=a&duration=200&unison=1&unisonKeyId=k"), "videoId=abc&song=s&artist=a&duration=200&alwaysFetchMetadata=false");
    }

    const LRCLIB: &str = "event: metadata\ndata: {\"song\":\"a\"}\n\nevent: result\ndata: {\"provider\":\"lrclib\",\"results\":{\"synced\":\"[00:01.00]hi\",\"plain\":\"\"}}\n\nevent: done\ndata: {}\n\n";

    fn details(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn key(video: &str, song: &str, artist: &str, album: &str, duration: &str) -> String {
        cache_key(video, &Details::from_fields(&details(&[("song", song), ("artist", artist), ("album", album), ("duration", duration)])))
    }

    #[test]
    fn keys_have_the_video_as_a_prefix_and_a_sha256() {
        let k = key("dQw4w9WgXcQ", "Song", "Artist", "Album", "215");
        let (prefix, digest) = k.rsplit_once(':').unwrap();
        assert_eq!(prefix, "v1:dQw4w9WgXcQ");
        assert_eq!(digest.len(), 64);
        assert!(digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    }

    #[test]
    fn the_same_canonical_details_give_the_same_key() {
        let base = key("abc", "Hello World", "The Artist", "Greatest Hits", "215");
        assert_eq!(base, key("abc", "  Hello   World ", "The\tArtist", "Greatest Hits\n", "215"));
        assert_eq!(base, key("abc", "Hello\u{1f}World", "The Artist", "Greatest\u{a0}Hits", "215"));
        assert_eq!(base, key("abc", "Hello World", "The Artist", "Greatest Hits", "0215"));
        assert_eq!(base, key("abc", "Hello World", "The Artist", "Greatest Hits", "000215"));
        // A missing album is an empty one.
        let without_album = cache_key("abc", &Details::from_fields(&details(&[("song", "s"), ("artist", "a"), ("duration", "10")])));
        assert_eq!(without_album, key("abc", "s", "a", "", "10"));
        assert_eq!(without_album, key("abc", "s", "a", "  ", "10"));
    }

    #[test]
    fn case_is_kept_so_case_variants_have_their_own_keys() {
        let base = key("abc", "Hello World", "The Artist", "Greatest Hits", "215");
        assert_ne!(base, key("abc", "hello world", "The Artist", "Greatest Hits", "215"));
        assert_ne!(base, key("abc", "Hello World", "the artist", "Greatest Hits", "215"));
        assert_ne!(base, key("abc", "Hello World", "The Artist", "GREATEST HITS", "215"));
        assert_ne!(key("abc", "\u{c9}COLE", "a", "", "10"), key("abc", "\u{e9}cole", "a", "", "10"));
    }

    #[test]
    fn different_details_give_different_keys() {
        let base = key("abc", "Song", "Artist", "Album", "215");
        assert_ne!(base, key("abc", "Other", "Artist", "Album", "215"));
        assert_ne!(base, key("abc", "Song", "Other", "Album", "215"));
        assert_ne!(base, key("abc", "Song", "Artist", "Other", "215"));
        assert_ne!(base, key("abc", "Song", "Artist", "", "215"));
        assert_ne!(base, key("abc", "Song", "Artist", "Album", "216"));
        assert_ne!(base, key("abc", "Song", "Artist", "Album", ""));
        assert_ne!(base, key("abd", "Song", "Artist", "Album", "215"));
        assert!(key("abd", "Song", "Artist", "Album", "215").starts_with("v1:abd:"));
        // Moving text across fields doesn't give the same key.
        assert_ne!(key("abc", "a b", "c", "", "1"), key("abc", "a", "b c", "", "1"));
        assert_ne!(key("abc", "a\u{1f}b", "c", "", "1"), key("abc", "a", "b\u{1f}c", "", "1"));
    }

    #[test]
    fn a_repeated_field_uses_its_first_value() {
        let repeated = details(&[("song", "one"), ("artist", "a"), ("song", "two"), ("duration", "9")]);
        assert_eq!(cache_key("abc", &Details::from_fields(&repeated)), key("abc", "one", "a", "", "9"));
    }

    #[test]
    fn video_ids() {
        assert!(valid_video_id("dQw4w9WgXcQ"));
        assert!(valid_video_id("a_b-C"));
        assert!(!valid_video_id(""));
        assert!(!valid_video_id(&"a".repeat(33)));
        assert!(valid_video_id(&"a".repeat(32)));
        assert!(!valid_video_id("abc def"));
        assert!(!valid_video_id("a/b"));
        assert!(!valid_video_id("v1:abc"));
        assert!(!valid_video_id("é"));
        assert!(valid_id_up_to(&"a".repeat(64), 64));
        assert!(!valid_id_up_to(&"a".repeat(65), 64));
    }

    #[test]
    fn clean_streams() {
        assert!(stream_clean(LRCLIB));
        assert!(stream_clean("event: done\ndata: {}\n\n"));
        assert!(!stream_clean("event: error\ndata: {\"message\":\"rate limited\"}\n\n"));
        assert!(!stream_clean("event: metadata\ndata: {}\n\nevent: error\ndata: {}\n\n"));
        assert!(!stream_clean(""));
        assert!(!stream_clean("<html>busy</html>"));
    }

    #[test]
    fn lyrics_or_none() {
        assert!(stream_has_lyrics(LRCLIB));
        assert!(!stream_has_lyrics("event: metadata\ndata: {\"song\":\"a\"}\n\nevent: done\ndata: {}\n\n"));
        let blank = "event: metadata\ndata: {}\n\nevent: result\ndata: {\"provider\":\"lrclib\",\"results\":{\"synced\":\"\",\"plain\":\" \"}}\n\nevent: done\ndata: {}\n\n";
        assert!(!stream_has_lyrics(blank));
        let crlf = LRCLIB.replace('\n', "\r\n");
        assert!(stream_has_lyrics(&crlf));
    }

    const EMPTY: &str = "event: metadata\ndata: {\"song\":\"a\"}\n\nevent: provider\ndata: {\"provider\":\"lrclib\",\"results\":{\"synced\":\"\",\"plain\":\"\"}}\n\nevent: done\ndata: {}\n\n";

    #[test]
    fn found_lyrics_go_to_every_cache() {
        assert_eq!(keep(LRCLIB, true, NOW, 30 * DAY, 1800, 3600), Keep::Store { bucket_ttl: Some(30 * DAY), mem_ttl: Some(1800), edge_ttl: Some(3600) });
        assert_eq!(keep(LRCLIB, true, NOW, 30 * DAY, 0, 0), Keep::Store { bucket_ttl: Some(30 * DAY), mem_ttl: None, edge_ttl: None });
        // The memory cache is capped at a day, like the edge.
        assert_eq!(keep(LRCLIB, true, NOW, 30 * DAY, 10 * DAY, 10 * DAY), Keep::Store { bucket_ttl: Some(30 * DAY), mem_ttl: Some(DAY), edge_ttl: Some(DAY) });
    }

    #[test]
    fn empty_answers_go_to_memory_only() {
        assert!(stream_clean(EMPTY) && !stream_has_lyrics(EMPTY));
        // Never the bucket or the edge, and never past EMPTY_MEM_TTL_SECS in memory.
        assert_eq!(keep(EMPTY, true, NOW, 30 * DAY, 1800, 3600), Keep::Store { bucket_ttl: None, mem_ttl: Some(1800), edge_ttl: None });
        assert_eq!(keep(EMPTY, true, NOW, 30 * DAY, DAY, DAY), Keep::Store { bucket_ttl: None, mem_ttl: Some(EMPTY_MEM_TTL_SECS), edge_ttl: None });
        assert_eq!(keep(EMPTY, true, NOW, 30 * DAY, 600, 0), Keep::Store { bucket_ttl: None, mem_ttl: Some(600), edge_ttl: None });
        // The memory cache off: stored nowhere, even with the edge cache on.
        assert_eq!(keep(EMPTY, true, NOW, 30 * DAY, 0, 120), Keep::Bypass("lyrics: miss, empty (not stored)"));
        assert_eq!(keep(EMPTY, true, NOW, 30 * DAY, 0, 0), Keep::Bypass("lyrics: miss, empty (not stored)"));
        let metadata_only = "event: metadata\ndata: {}\n\nevent: done\ndata: {}\n\n";
        assert_eq!(keep(metadata_only, true, NOW, 30 * DAY, 1800, 3600), Keep::Store { bucket_ttl: None, mem_ttl: Some(1800), edge_ttl: None });
        // Spicy named but without lyrics is empty too, not an expiry case.
        let spicy_empty = "event: metadata\ndata: {}\n\nevent: provider\ndata: {\"provider\":\"spicy\",\"results\":{\"lyrics\":null,\"fetchedAt\":null}}\n\nevent: done\ndata: {}\n\n";
        assert_eq!(keep(spicy_empty, true, NOW, 30 * DAY, 1800, 3600), Keep::Store { bucket_ttl: None, mem_ttl: Some(1800), edge_ttl: None });
        assert_eq!(mem_ttl(EMPTY, NOW, DAY), Some(EMPTY_MEM_TTL_SECS));
        // Nor in the edge cache, whatever its TTL.
        assert_eq!(edge_ttl(EMPTY, NOW, DAY), None);
        assert_eq!(edge_ttl(metadata_only, NOW, 3600), None);
        assert!(servable(EMPTY, NOW));
    }

    #[test]
    fn empty_answers_with_unison_or_undatable_spicy_are_not_stored_anywhere() {
        // Spicy lyrics of an odd shape read as "no lyrics", but still can't be dated.
        let odd_spicy = "event: metadata\ndata: {}\n\nevent: provider\ndata: {\"provider\":\"spicy\",\"results\":{\"lyrics\":{\"lines\":[]},\"fetchedAt\":null}}\n\nevent: done\ndata: {}\n\n";
        assert!(stream_clean(odd_spicy) && !stream_has_lyrics(odd_spicy));
        let unison_empty = format!("{EMPTY}event: provider\ndata: {{\"provider\":\"unison\",\"results\":{{\"synced\":\"\"}}}}\n\n");
        assert!(stream_clean(&unison_empty) && !stream_has_lyrics(&unison_empty));
        for body in [odd_spicy, unison_empty.as_str()] {
            assert_eq!(keep(body, true, NOW, 30 * DAY, 1800, 3600), Keep::Bypass("lyrics: bypass, not stored (spicy expiry or unison)"));
            assert_eq!(mem_ttl(body, NOW, 1800), None);
            assert_eq!(edge_ttl(body, NOW, 3600), None);
        }
    }

    #[test]
    fn unclean_or_unstorable_answers_are_not_stored() {
        assert_eq!(keep(LRCLIB, false, NOW, 30 * DAY, 1800, 3600), Keep::Bypass("lyrics: bypass, not stored"));
        assert_eq!(keep(EMPTY, false, NOW, 30 * DAY, 1800, 3600), Keep::Bypass("lyrics: bypass, not stored"));
        let error = format!("{LRCLIB}event: error\ndata: {{}}\n\n");
        assert_eq!(keep(&error, true, NOW, 30 * DAY, 1800, 3600), Keep::Bypass("lyrics: bypass, not stored"));
        let empty_error = format!("{EMPTY}event: error\ndata: {{}}\n\n");
        assert_eq!(keep(&empty_error, true, NOW, 30 * DAY, 1800, 3600), Keep::Bypass("lyrics: bypass, not stored"));
    }

    #[test]
    fn spicy_and_unison_rules_hold_for_every_cache() {
        // 10 days left: the bucket keeps them 10 days, memory and the edge their usual time.
        let fresh = spicy_stream(&(NOW - 20 * DAY).to_string());
        assert_eq!(keep(&fresh, true, NOW, 30 * DAY, 1800, 3600), Keep::Store { bucket_ttl: Some(10 * DAY), mem_ttl: Some(1800), edge_ttl: Some(3600) });
        // 10 minutes left: none keeps them past that.
        let nearly = spicy_stream(&(NOW - 30 * DAY + 600).to_string());
        assert_eq!(keep(&nearly, true, NOW, 30 * DAY, 1800, 3600), Keep::Store { bucket_ttl: Some(600), mem_ttl: Some(600), edge_ttl: Some(600) });
        for gone in [spicy_stream(&(NOW - 30 * DAY).to_string()), spicy_stream("null")] {
            assert_eq!(keep(&gone, true, NOW, 30 * DAY, 1800, 3600), Keep::Bypass("lyrics: bypass, not stored (spicy expiry or unison)"));
            assert_eq!(mem_ttl(&gone, NOW, 1800), None);
            assert_eq!(edge_ttl(&gone, NOW, 3600), None);
        }
        let unison = format!("{LRCLIB}event: provider\ndata: {{\"provider\":\"unison\",\"results\":{{\"synced\":\"[00:01.00]x\"}}}}\n\n");
        assert_eq!(keep(&unison, true, NOW, 30 * DAY, 1800, 3600), Keep::Bypass("lyrics: bypass, not stored (spicy expiry or unison)"));
        assert_eq!(mem_ttl(&unison, NOW, 1800), None);
        assert_eq!(edge_ttl(&unison, NOW, 3600), None);
    }

    #[test]
    fn mem_ttl_is_capped_at_a_day_and_by_spicy_expiry() {
        assert_eq!(mem_ttl(LRCLIB, NOW, 1800), Some(1800));
        assert_eq!(mem_ttl(LRCLIB, NOW, 10 * DAY), Some(DAY));
        assert_eq!(mem_ttl(LRCLIB, NOW, 0), None);
        let two_hours = spicy_stream(&(NOW - 30 * DAY + 7200).to_string());
        assert_eq!(mem_ttl(&two_hours, NOW, DAY), Some(7200));
        assert_eq!(mem_ttl(&two_hours, NOW, 1800), Some(1800));
    }

    #[test]
    fn mem_ttl_setting() {
        assert_eq!(parse_mem_ttl(None), DEFAULT_MEM_TTL_SECS);
        assert_eq!(DEFAULT_MEM_TTL_SECS, 1800);
        assert_eq!(parse_mem_ttl(Some(" 600 ")), 600);
        assert_eq!(parse_mem_ttl(Some("0")), 0);
        assert_eq!(parse_mem_ttl(Some("999999")), MAX_MEM_TTL_SECS);
        for bad in ["", "-1", "30m", "1800.0"] {
            assert_eq!(parse_mem_ttl(Some(bad)), DEFAULT_MEM_TTL_SECS, "{bad}");
        }
    }

    /// `bytes` is exactly the keys plus packed answers, never over the cap, and the queue stays
    /// bounded.
    fn check_accounting(mem: &MemCache) {
        let sum: usize = mem.entries.iter().map(|(name, entry)| name.len() + entry.packed.len()).sum();
        assert_eq!(mem.bytes, sum);
        assert!(mem.bytes <= mem.max_bytes);
        assert!(mem.queue.len() <= 2 * mem.entries.len() + MEM_QUEUE_SLACK + 1, "queue {} for {} entries", mem.queue.len(), mem.entries.len());
    }

    fn mem_key(video: &str, n: u32) -> String {
        format!("v1:{video}:{n:064x}")
    }

    #[test]
    fn mem_cache_hits_and_misses() {
        let mut mem = MemCache::new(MEM_CACHE_MAX_BYTES);
        let k = mem_key("abc", 1);
        assert_eq!(mem.get(&k, NOW), None);
        assert!(mem.put(&k, pack(LRCLIB), NOW + 60));
        assert_eq!(mem.get(&k, NOW).and_then(|p| unpack(&p)).as_deref(), Some(LRCLIB));
        assert_eq!(mem.get(&mem_key("abc", 2), NOW), None);
        assert_eq!(mem.bytes, k.len() + pack(LRCLIB).len());
        check_accounting(&mem);
        assert!(mem.remove(&k));
        assert!(!mem.remove(&k));
        assert_eq!((mem.bytes, mem.entries.len()), (0, 0));
    }

    #[test]
    fn mem_cache_overwrites_keep_exact_bytes() {
        let mut mem = MemCache::new(MEM_CACHE_MAX_BYTES);
        let k = mem_key("abc", 1);
        mem.put(&k, vec![1; 100], NOW + 60);
        assert_eq!(mem.bytes, k.len() + 100);
        mem.put(&k, vec![2; 30], NOW + 60);
        assert_eq!(mem.bytes, k.len() + 30);
        assert_eq!(mem.entries.len(), 1);
        assert_eq!(mem.get(&k, NOW), Some(vec![2; 30]));
        mem.put(&k, vec![3; 500], NOW + 60);
        assert_eq!(mem.bytes, k.len() + 500);
        check_accounting(&mem);
    }

    #[test]
    fn mem_cache_keeps_no_spare_capacity() {
        // Very compressible text packs far below the capacity `pack` starts its buffer with.
        let text = "event: done\ndata: {}\n\n".repeat(20_000);
        let packed = pack(&text);
        assert!(packed.capacity() > packed.len(), "the case this guards against");
        let len = packed.len();
        let k = mem_key("abc", 1);
        let mut mem = MemCache::new(k.len() + len);
        assert!(mem.put(&k, packed, NOW + 60));
        let entry = &mem.entries[k.as_str()];
        // The heap the entry holds is exactly what is counted.
        assert_eq!(std::mem::size_of_val(&*entry.packed), len);
        assert_eq!(mem.bytes, k.len() + len);
        assert_eq!(mem.bytes, mem.max_bytes);
        check_accounting(&mem);
        // A spare-capacity Vec from a caller is trimmed too.
        let mut roomy = Vec::with_capacity(4096);
        roomy.extend_from_slice(&[7; 10]);
        assert!(mem.put(&k, roomy, NOW + 60));
        assert_eq!(std::mem::size_of_val(&*mem.entries[k.as_str()].packed), 10);
        assert_eq!(mem.get(&k, NOW), Some(vec![7; 10]));
        check_accounting(&mem);
    }

    #[test]
    fn a_put_from_before_an_invalidation_is_ignored() {
        let mut mem = MemCache::new(MEM_CACHE_MAX_BYTES);
        let k = mem_key("abc", 1);
        // A request takes the generation, then an `/invalidate` for the video runs meanwhile.
        let before = mem.generation;
        assert!(mem.put_if_generation(&k, pack(LRCLIB), NOW + 60, before));
        mem.forget_videos(&["abc".to_owned()]);
        assert!(!mem.put_if_generation(&k, pack(LRCLIB), NOW + 60, before));
        assert_eq!(mem.get(&k, NOW), None);
        assert_eq!((mem.bytes, mem.entries.len()), (0, 0));
        // Every invalidation starts a new one, even of other videos or of nothing cached.
        let after = mem.generation;
        assert_ne!(after, before);
        mem.forget_videos(&["other".to_owned()]);
        assert!(!mem.put_if_generation(&k, pack(LRCLIB), NOW + 60, after));
        // A request that starts after the invalidation keeps what it found.
        assert!(mem.put_if_generation(&k, pack(LRCLIB), NOW + 60, mem.generation));
        assert!(mem.get(&k, NOW).is_some());
        check_accounting(&mem);
    }

    #[test]
    fn mem_cache_evicts_the_least_recently_used() {
        let key_len = mem_key("abc", 0).len();
        // Room for exactly three 10-byte entries.
        let mut mem = MemCache::new(3 * (key_len + 10));
        let (a, b, c, d, e) = (mem_key("abc", 1), mem_key("abc", 2), mem_key("abc", 3), mem_key("abc", 4), mem_key("abc", 5));
        for k in [&a, &b, &c] {
            assert!(mem.put(k, vec![0; 10], NOW + 60));
        }
        assert_eq!(mem.bytes, mem.max_bytes);
        // A hit on `a` makes `b` the oldest.
        assert!(mem.get(&a, NOW).is_some());
        mem.put(&d, vec![0; 10], NOW + 60);
        assert!(!mem.entries.contains_key(b.as_str()));
        assert!([&a, &c, &d].iter().all(|k| mem.entries.contains_key(k.as_str())));
        mem.put(&e, vec![0; 10], NOW + 60);
        assert!(!mem.entries.contains_key(c.as_str()));
        assert!([&a, &d, &e].iter().all(|k| mem.entries.contains_key(k.as_str())));
        check_accounting(&mem);
        // A big entry evicts as many as it needs, oldest first.
        mem.put(&b, vec![0; key_len + 20], NOW + 60);
        assert!(!mem.entries.contains_key(a.as_str()) && !mem.entries.contains_key(d.as_str()));
        assert!(mem.entries.contains_key(e.as_str()) && mem.entries.contains_key(b.as_str()));
        check_accounting(&mem);
    }

    #[test]
    fn mem_cache_eviction_skips_stale_queue_pairs() {
        let key_len = mem_key("abc", 0).len();
        let mut mem = MemCache::new(2 * (key_len + 10));
        let (a, b, c) = (mem_key("abc", 1), mem_key("abc", 2), mem_key("abc", 3));
        mem.put(&a, vec![0; 10], NOW + 60);
        mem.put(&b, vec![0; 10], NOW + 60);
        // Many hits on `a` leave stale pairs for it at the front of the queue.
        for _ in 0..10 {
            mem.get(&a, NOW);
        }
        mem.put(&c, vec![0; 10], NOW + 60);
        assert!(mem.entries.contains_key(a.as_str()) && mem.entries.contains_key(c.as_str()));
        assert!(!mem.entries.contains_key(b.as_str()));
        check_accounting(&mem);
    }

    #[test]
    fn mem_cache_entries_expire() {
        let mut mem = MemCache::new(MEM_CACHE_MAX_BYTES);
        let k = mem_key("abc", 1);
        mem.put(&k, pack(LRCLIB), NOW + 10);
        assert!(mem.get(&k, NOW + 9).is_some());
        assert_eq!(mem.get(&k, NOW + 10), None);
        assert_eq!((mem.bytes, mem.entries.len()), (0, 0));
        assert_eq!(mem.get(&k, NOW), None, "gone, not just hidden");
    }

    #[test]
    fn mem_cache_refuses_an_entry_bigger_than_itself() {
        let k = mem_key("abc", 1);
        let mut mem = MemCache::new(k.len() + 100);
        assert!(mem.put(&k, vec![0; 100], NOW + 60));
        assert!(!mem.put(&k, vec![0; 101], NOW + 60));
        // The older answer under the key is dropped too, and nothing else was evicted for it.
        assert_eq!((mem.bytes, mem.entries.len()), (0, 0));
        let other = mem_key("abc", 2);
        mem.put(&other, vec![0; 50], NOW + 60);
        assert!(!mem.put(&k, vec![0; MEM_CACHE_MAX_BYTES], NOW + 60));
        assert!(mem.entries.contains_key(other.as_str()));
        check_accounting(&mem);
    }

    #[test]
    fn mem_cache_forgets_every_entry_of_invalidated_videos() {
        let mut mem = MemCache::new(MEM_CACHE_MAX_BYTES);
        for k in [mem_key("abc", 1), mem_key("abc", 2), mem_key("abcd", 3), mem_key("ab", 4), mem_key("x-y_z", 5)] {
            mem.put(&k, vec![0; 10], NOW + 60);
        }
        assert_eq!(mem.forget_videos(&["abc".to_owned(), "x-y_z".to_owned(), "nothing".to_owned()]), 3);
        // Only exact video ids, not ids that start the same.
        let mut left: Vec<&str> = mem.entries.keys().map(|k| key_video(k).unwrap()).collect();
        left.sort_unstable();
        assert_eq!(left, ["ab", "abcd"]);
        check_accounting(&mem);
        assert_eq!(mem.forget_videos(&[]), 0);
        assert_eq!(key_video(&key("dQw4w9WgXcQ", "s", "a", "", "1")), Some("dQw4w9WgXcQ"));
        assert_eq!(key_video("v2:abc:00"), None);
        assert_eq!(key_video("v1:abc"), None);
    }

    #[test]
    fn mem_cache_queue_stays_bounded() {
        let mut mem = MemCache::new(MEM_CACHE_MAX_BYTES);
        let k = mem_key("abc", 1);
        mem.put(&k, vec![0; 10], NOW + 60);
        for _ in 0..10_000 {
            mem.get(&k, NOW);
            check_accounting(&mem);
        }
        for n in 0..10_000 {
            let k = mem_key("abc", n % 7);
            mem.put(&k, vec![0; 10], NOW + 60);
            mem.remove(&mem_key("abc", (n + 3) % 7));
            check_accounting(&mem);
        }
    }

    #[test]
    fn mem_cache_accounting_holds_under_mixed_use() {
        let mut mem = MemCache::new(4096);
        let mut seed: u64 = 12345;
        let mut next = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for step in 0..20_000 {
            let video = ["a", "b", "c", "d"][next(4) as usize];
            let k = mem_key(video, next(40) as u32);
            let now = NOW + step / 10;
            match next(6) {
                0..=2 => {
                    mem.put(&k, vec![0; next(600) as usize], now + next(100));
                }
                3 => {
                    mem.get(&k, now);
                }
                4 => {
                    mem.remove(&k);
                }
                _ => {
                    mem.forget_videos(&[video.to_owned()]);
                }
            }
            check_accounting(&mem);
        }
    }

    #[test]
    fn remember_uses_this_isolates_cache() {
        let k = mem_key("remember", 1);
        let generation = mem_generation();
        remember_packed(&k, pack(EMPTY), NOW, Some(0), generation);
        remember_packed(&k, pack(EMPTY), NOW, None, generation);
        assert_eq!(MEM_CACHE.with(|mem| mem.borrow_mut().get(&k, NOW)), None);
        remember_packed(&k, pack(EMPTY), NOW, Some(60), generation);
        let stored = MEM_CACHE.with(|mem| mem.borrow_mut().get(&k, NOW + 59));
        assert_eq!(stored.and_then(|p| unpack(&p)).as_deref(), Some(EMPTY));
        assert_eq!(MEM_CACHE.with(|mem| mem.borrow_mut().get(&k, NOW + 60)), None);
        remember_packed(&k, pack(LRCLIB), NOW, Some(60), generation);
        assert_eq!(forget_videos(&["remember".to_owned()]), 1);
        // A request that started before that invalidation doesn't put it back.
        assert_ne!(mem_generation(), generation);
        remember_packed(&k, pack(LRCLIB), NOW, Some(60), generation);
        assert_eq!(MEM_CACHE.with(|mem| mem.borrow_mut().get(&k, NOW)), None);
    }

    #[test]
    fn edge_ttl_is_capped_at_a_day_and_by_spicy_expiry() {
        assert_eq!(edge_ttl(LRCLIB, NOW, 3600), Some(3600));
        assert_eq!(edge_ttl(LRCLIB, NOW, 10 * DAY), Some(DAY));
        assert_eq!(edge_ttl(LRCLIB, NOW, 0), None);
        // Under the bucket's 60-second minimum is fine for the edge, which has none.
        assert_eq!(edge_ttl(LRCLIB, NOW, 30), Some(30));
        // Spicy with 2 hours left: never past fetchedAt + 30 days.
        let two_hours = spicy_stream(&(NOW - 30 * DAY + 7200).to_string());
        assert_eq!(edge_ttl(&two_hours, NOW, DAY), Some(7200));
        assert_eq!(edge_ttl(&two_hours, NOW, 3600), Some(3600));
        // An edge copy taken from a bucket hit expires with the Spicy lyrics too.
        let at_hit = NOW + 2 * 3600 - 90;
        assert!(servable(&two_hours, at_hit));
        assert_eq!(edge_ttl(&two_hours, at_hit, DAY), Some(90));
        assert!(!servable(&two_hours, NOW + 2 * 3600));
    }

    #[test]
    fn edge_ttl_setting() {
        assert_eq!(parse_edge_ttl(None), DEFAULT_EDGE_TTL_SECS);
        assert_eq!(parse_edge_ttl(Some("21600")), 21600);
        assert_eq!(parse_edge_ttl(Some(" 600 ")), 600);
        assert_eq!(parse_edge_ttl(Some("0")), 0);
        assert_eq!(parse_edge_ttl(Some("999999")), MAX_EDGE_TTL_SECS);
        for bad in ["", "-1", "1h", "3600.0"] {
            assert_eq!(parse_edge_ttl(Some(bad)), DEFAULT_EDGE_TTL_SECS, "{bad}");
        }
        assert_eq!(edge_cache_control(3600), "public, max-age=3600");
    }

    #[test]
    fn late_edge_cleanup_keeps_only_a_newer_copy() {
        // Our own stale copy, or an older one: dropped.
        assert!(should_drop_edge_copy(Some(4), 4));
        assert!(should_drop_edge_copy(Some(3), 4));
        // Nothing readable, or another isolate's copy: can't be told fresh, dropped.
        assert!(should_drop_edge_copy(None, 4));
        // A newer request of this isolate replaced it after the invalidation: kept.
        assert!(!should_drop_edge_copy(Some(5), 4));
    }

    #[test]
    fn edge_writer_generation_is_only_read_for_this_isolate() {
        assert_eq!(edge_writer_generation(Some("42:7"), 42), Some(7));
        assert_eq!(edge_writer_generation(Some(" 42:7 "), 42), Some(7));
        assert_eq!(edge_writer_generation(Some("41:7"), 42), None);
        for bad in [None, Some(""), Some("7"), Some("42:"), Some(":7"), Some("42:x"), Some("42:-1")] {
            assert_eq!(edge_writer_generation(bad, 42), None, "{bad:?}");
        }
    }

    #[test]
    fn edge_urls_are_one_per_slot() {
        let url = edge_url("v2:a_b-C:7");
        assert_eq!(url, "https://lyrics-cache.internal/v2/a_b-C/7");
        let parsed = Url::parse(&url).unwrap();
        assert_eq!(parsed.as_str(), url, "already in canonical form");
        assert_eq!((parsed.host_str(), parsed.query(), parsed.fragment()), (Some("lyrics-cache.internal"), None, None));
    }

    #[test]
    fn invalidate_bodies() {
        assert_eq!(parse_invalidate(br#"{"videoIds":["a","b-c"]}"#), Some(vec!["a".to_owned(), "b-c".to_owned()]));
        assert_eq!(parse_invalidate(br#"{"videoIds":[]}"#), Some(vec![]));
        // Entries that aren't valid ids are skipped, as in the API.
        assert_eq!(parse_invalidate(br#"{"videoIds":["bad id","ok",5,null,"v1:x",""]}"#), Some(vec!["ok".to_owned()]));
        let long = "a".repeat(64);
        let too_long = "a".repeat(65);
        let body = format!(r#"{{"videoIds":["{long}","{too_long}"]}}"#);
        assert_eq!(parse_invalidate(body.as_bytes()), Some(vec![long]));
        assert_eq!(parse_invalidate(br#"{"videoIds":"a"}"#), None);
        assert_eq!(parse_invalidate(br#"{"ids":["a"]}"#), None);
        assert_eq!(parse_invalidate(br#"["a"]"#), None);
        assert_eq!(parse_invalidate(b"null"), None);
        assert_eq!(parse_invalidate(b"nope"), None);
        let many = format!(r#"{{"videoIds":[{}]}}"#, vec![r#""a""#; 501].join(","));
        assert_eq!(parse_invalidate(many.as_bytes()), None);
        let ids: Vec<String> = (0..500).map(|i| format!("\"id{i}\"")).collect();
        let max = format!(r#"{{"videoIds":[{}]}}"#, ids.join(","));
        assert_eq!(parse_invalidate(max.as_bytes()).map(|v| v.len()), Some(500));
    }

    fn sent(body: &[u8]) -> String {
        let fields = parse_form(body);
        encode_form(&upstream_form(&Details::from_fields(&fields), field(&fields, "videoId").unwrap_or("abc")))
    }

    #[test]
    fn form_round_trip_drops_the_token() {
        let fields = parse_form(b"videoId=abc&song=A+B%26C&token=secret&artist=%C3%A9&junk=1&duration=200&alwaysFetchMetadata=true");
        assert_eq!(field(&fields, "videoId"), Some("abc"));
        assert_eq!(field(&fields, "song"), Some("A B&C"));
        assert_eq!(sent(b"videoId=abc&song=A+B%26C&token=secret&artist=%C3%A9&junk=1&duration=200&alwaysFetchMetadata=true"), "videoId=abc&song=A+B%26C&artist=%C3%A9&duration=200&alwaysFetchMetadata=false");
    }

    #[test]
    fn upstream_form_sends_one_value_per_field() {
        assert_eq!(sent(b"videoId=AAA&song=one&videoId=BBB&song=two&artist=x&artist=y&duration=100&duration=200"), "videoId=AAA&song=one&artist=x&duration=100&alwaysFetchMetadata=false");
    }

    #[test]
    fn upstream_form_sends_the_canonical_values() {
        // Whitespace collapsed, case kept, leading zeros stripped, album in the API's order.
        assert_eq!(
            sent(b"videoId=abc&song=++Hello%20%20WORLD+&artist=%09The%1FArtist&album=+Big++Album&duration=0215"),
            "videoId=abc&song=Hello+WORLD&artist=The+Artist&duration=215&album=Big+Album&alwaysFetchMetadata=false"
        );
        // An empty album is left out.
        assert_eq!(sent(b"videoId=abc&song=s&artist=a&album=+%20&duration=0"), "videoId=abc&song=s&artist=a&duration=0&alwaysFetchMetadata=false");
        // An odd duration is forwarded as sent (trimmed), but never stored.
        assert_eq!(sent(b"videoId=abc&song=s&artist=a&duration=+2.15e2+"), "videoId=abc&song=s&artist=a&duration=2.15e2&alwaysFetchMetadata=false");
    }

    #[test]
    fn missing_fields_are_left_out_but_metadata_is_always_false() {
        assert_eq!(sent(b"videoId=abc"), "videoId=abc&alwaysFetchMetadata=false");
    }

    fn storable(duration: &str, song: &str, artist: &str) -> bool {
        Details::from_fields(&details(&[("song", song), ("artist", artist), ("duration", duration)])).storable()
    }

    #[test]
    fn storable_needs_a_sane_plain_duration() {
        assert!(storable("215", "s", "a"));
        assert!(storable("0215", "s", "a"));
        assert!(storable("1", "s", "a"));
        assert!(storable("7200", "s", "a"));
        assert!(!storable("", "s", "a"));
        assert!(!storable("0", "s", "a"));
        assert!(!storable("000", "s", "a"));
        assert!(!storable("7201", "s", "a"));
        assert!(!storable("99999999999999999999", "s", "a"));
        assert!(!storable("-5", "s", "a"));
        assert!(!storable("abc", "s", "a"));
        assert!(!storable("NaN", "s", "a"));
        // Spellings the key would otherwise share with "215" are never stored.
        assert!(!storable("2.15e2", "s", "a"));
        assert!(!storable("+215", "s", "a"));
        assert!(!storable("215.", "s", "a"));
        assert!(!storable("215.0", "s", "a"));
        assert!(!storable(" 215", "s", "a"));
        assert!(!storable("2 15", "s", "a"));
        assert!(!Details::from_fields(&details(&[("song", "s"), ("artist", "a")])).storable());
    }

    #[test]
    fn storable_needs_song_and_artist() {
        assert!(!storable("200", "", "a"));
        assert!(!storable("200", "s", ""));
        assert!(!storable("200", "  ", "a"));
        assert!(!storable("200", "s", " \t"));
        assert!(!storable("200", "\u{1f}", "a"));
        assert!(!storable("200", "s", "\u{1f}\u{7}"));
        assert!(!Details::from_fields(&details(&[("duration", "200")])).storable());
    }

    #[test]
    fn retry_after_is_passed_on_but_capped() {
        assert_eq!(retry_after_value(Some("30")), "30");
        assert_eq!(retry_after_value(Some(" 30 ")), "30");
        assert_eq!(retry_after_value(Some("3600")), "3600");
        assert_eq!(retry_after_value(Some("3601")), "3600");
        assert_eq!(retry_after_value(Some("99999999999")), "3600");
        assert_eq!(retry_after_value(Some("Wed, 21 Oct 2026 07:28:00 GMT")), "60");
        assert_eq!(retry_after_value(Some("-5")), "60");
        assert_eq!(retry_after_value(None), "60");
    }

    #[test]
    fn status_mapping() {
        assert_eq!(classify_status(401), StatusOutcome::AuthRejected);
        assert_eq!(classify_status(403), StatusOutcome::AuthRejected);
        assert_eq!(classify_status(429), StatusOutcome::RateLimited);
        assert_eq!(classify_status(400), StatusOutcome::Pass(400));
        assert_eq!(classify_status(404), StatusOutcome::Pass(404));
        assert_eq!(classify_status(500), StatusOutcome::Pass(500));
        assert_eq!(classify_status(599), StatusOutcome::Pass(599));
        for status in [100, 201, 204, 205, 206, 304, 302, 399, 600] {
            assert_eq!(classify_status(status), StatusOutcome::BadGateway, "{status}");
        }
    }

    #[test]
    fn invalidate_ids_are_deduped_in_order() {
        assert_eq!(parse_invalidate(br#"{"videoIds":["a","b","a","c","b"]}"#), Some(vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]));
    }

    #[test]
    fn constant_time_compare() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secreT"));
        assert!(!constant_time_eq(b"secret", b"secret2"));
        assert!(!constant_time_eq(b"", b"x"));
    }
}
