# Aeri lyrics proxy

A caching proxy in front of the Better Lyrics API. It's a Cloudflare Worker written in Rust
with [workers-rs](https://github.com/cloudflare/workers-rs). Clients call this worker, which
answers from its own memory, the location's edge cache or an R2 bucket and only calls the API when
it has nothing stored. It sends the API
our key, so clients don't need the API's token. It is a separate worker from the Jam relay
(`server/`), so the two deploy and fail on their own.

The response body is the API's own `text/event-stream` text, unchanged, so the client's
parser needs no change. A cached answer goes to a client that accepts gzip as the gzipped bytes it
is stored as (`content-encoding: gzip`), so a hit costs no unpacking and zipping. Other clients get
the plain text.

It needs the Workers **Paid** plan, with R2 turned on for the account. The free plan's daily
request limit is far below what the app's users send. When a write to the bucket fails the worker
only logs it and goes on, so on an account where writes are refused the caching would silently stop.

## Endpoints

- `GET /` is a plain-text health line.
- `POST /v2/lyrics` takes the same form body as the API (`application/x-www-form-urlencoded`,
  at most 4 KB, with a `Content-Length`: 411 without one, 413 over the limit): `videoId`
  (required, `[A-Za-z0-9_-]`, 1 to 32 characters, else 400), and optionally `song`, `artist`,
  `duration`, `album` and `alwaysFetchMetadata`. Any other field, `token` included, is
  ignored and never forwarded (`unison` and `unisonKeyId` too: see "Unison" below). If a field is repeated, only its first value is used.
  `song`, `artist` and `album` are forwarded canonicalized (see below), and an empty `album`
  is left out. `alwaysFetchMetadata` is always sent to the API as `false`. The answer carries an
  `x-cache` header (the app only logs it):
  - `mem-hit`: served from the memory of the worker isolate that took the request. Neither the
    edge cache, the bucket nor the API is called. See "Memory cache" below.
  - `edge-hit`: served from this Cloudflare location's edge cache. Neither the bucket nor the API is
    called. See "Edge cache" below.
  - `hit`: served from the R2 bucket (or, while it is still bound, from the old KV namespace: see
    "Moving from KV"). The API isn't called.
  - `miss`: fetched from the API and stored: found lyrics in the bucket, the memory cache and the edge
    cache, a clean "no lyrics" in the memory cache only (see below).
  - `bypass`: fetched from the API (or failed trying) and **not** stored anywhere, so asking
    again reaches the API again. See below.
  - `limited`: an IP over the all-requests limit, or a miss from an IP over the miss limit. This is a 429 with `Retry-After`.
- `POST /invalidate` removes cached lyrics. See below.

If `BL_API_KEY` isn't set (or is blank), a miss returns 503 and the API is never called.

What a `bypass` answer is:

| The API answered | The worker answers |
|---|---|
| 200 with a clean stream that isn't safe to share (see below), or an unclean stream | 200, the API's body |
| 401 or 403 (our key was refused) | 503, a short text body. Logged as "upstream auth rejected". The body isn't passed on, so the app doesn't take it for an expired token |
| 429 | 429 with the API's `Retry-After` in seconds, capped at 3600 (60 if it sent none, or not as a number of seconds) |
| Another 4xx or 5xx | The same status and body |
| 204, 205, 304, or any status that isn't an error | 502 |
| No answer (network failure) | 502 |

### What is cached

The value is the answer's stream, gzipped (`pack` in `src/lib.rs`): lyrics markup shrinks to about a
fifth. The app gets the same bytes either way. The first builds stored plain text in KV; `unpack`
tells the two apart by gzip's first two bytes and reads both.

Each video and set of song details has its own cache key, `v1:{videoId}:{digest}`. The
stored answer is a function of exactly what the worker sent to the API, so the key and the
request to the API are built from the same canonical values (`Details` in `src/lib.rs`):

- `song`, `artist`, `album`: trimmed, every run of whitespace or control characters collapsed
  to one ASCII space. The case is kept, because the API's providers may be case-sensitive (the
  app sends the same case for the same track). An album that is empty after this is left out
  of the API request and is empty in the key;
- `duration`: only plain ASCII digits (`[0-9]+`) count, with leading zeros stripped (`0215` is
  `215`). Any other spelling (`215.0`, `215.`, `+215`, `2.15e2`, spaces inside) is still
  forwarded as sent (trimmed) so odd clients behave as before, but its answer is never stored,
  so it can't land under the key of the normal spelling.

The digest is the lowercase hex SHA-256 of those canonical song, artist, album and duration
strings, joined by U+001F (which canonical text never contains). The API picks lyrics by
those fields, not by video id, and its own cache is keyed by them too. If our key were the
video alone, one client's wrong details for a video would be served to everybody else. A
request is a hit only when its canonical details match an entry (so `Song` and `song` are two
entries). The bucket and the edge cache keep the answer under one of the video's slots (see
"Storage").

A clean answer with lyrics is kept in the bucket for `CACHE_TTL_SECS`. A clean answer with no lyrics at
all (a provider event with empty `synced`, `plain` and `lyrics`, or none) **never goes to the bucket**:
the app already keeps a "no lyrics" for 3 days on its own (`src/lyrics_cache.rs`), and a write
is the costliest storage operation. It never goes to the edge cache either. It is kept only in the memory cache (below), for at most
30 minutes (`EMPTY_MEM_TTL_SECS`, and never longer than `MEM_TTL_SECS`), so a burst of requests for
the same song without lyrics reaches the API once per isolate. It is returned with `x-cache: miss`
and logged as "miss, empty (memory cache)". With `MEM_TTL_SECS=0` it is stored nowhere, returned
with `x-cache: bypass` and logged as "miss, empty (not stored)".
Empty answers stored in KV by older builds are still served, as `x-cache: hit` (logged as "hit,
empty (old KV entry, not copied)"), until their own 3-day KV TTL runs out, and are never copied
into the memory or edge cache, so they can't outlive it. The Spicy and Unison rules below apply to every cache,
empty answers included.

**Spicy lyrics expire at `fetchedAt` + 30 days.** Spicy Lyrics' terms don't allow keeping its
lyrics longer than that. The API's `spicy` provider event carries `results.fetchedAt`, the Unix
time in seconds when the API fetched those lyrics. When an answer is stored (`store_ttl` in
`src/lib.rs`):

- no Spicy lyrics: the normal TTL;
- Spicy lyrics with a `fetchedAt`: the TTL is the smaller of the normal TTL and
  `fetchedAt + 30 days - now` (a `fetchedAt` in the future counts as now);
- nothing is stored (`x-cache: bypass`) when that leaves under 60 seconds, or when
  the Spicy lyrics have no usable `fetchedAt` (missing, null, not a positive whole number). The
  age is unknown then, so the safe choice is not to keep them.

The expiry is stored with the answer in the bucket and the edge cache and carried into memory, so a
hit only compares it with the clock: past it, the copy isn't served and the request goes on as a
miss. (An entry from the old KV namespace has no such time, so its stream is checked again.) The API
also calls `/invalidate` when it removes Spicy lyrics.

**Unison.** The API can add Unison lyrics to a stream when the form has `unison=1`. Its
`/invalidate` callbacks don't cover those, so they must never be cached. This worker never
forwards `unison` (or `unisonKeyId`) to the API, so the API never sends Unison events. As a second
guard, an answer that has a `unison` provider event anyway is returned with `x-cache: bypass` and
never stored. The app gets Unison lyrics from Unison's own
public API, not through this proxy.

An answer is stored only if the request carried what the API needs to find the right song
(`storable` in `src/lib.rs`):

- a `duration` of plain digits from 1 to 7200 seconds (`215`, or `0215`; not `215.0`).
  Without the song's length the API only finds plain lyrics. This is the same rule as the
  app's own cache, plus the plain-digits form;
- a `song` and an `artist` that aren't blank once canonicalized.

Otherwise the answer is still returned, with `x-cache: bypass`, and nothing is stored. (The
API's `metadata` event repeats the song details the client sent, so it can't be used to
check them; there is no such check.)

### Storage

Found lyrics are objects in an R2 bucket (`LYRICS_BUCKET` in `wrangler.jsonc`).
R2 bills stored data at a small fraction of KV's price, which is why the cache moved there.

**Slots.** An object's name is `v2:{videoId}:{0-63}`: the last two digits of the cache key's digest pick
one of 64 slots (`slot_name` in `src/lib.rs`). The names of a video are therefore known in advance, and
`/invalidate` deletes all 64 without listing the bucket first (R2 bills a list like a write, while a
delete is free). The object's custom metadata `key` holds the whole cache key, and an object with
another key is a miss, so one set of song details is never answered with another's lyrics. If
two sets of details of a video share a slot, the last one fetched replaces the other, and each time
that costs an API call and a write. With 64 slots that is rare: about a 5% chance for a video with 3
sets of details. The edge cache has only 8 slots per video (see "Edge cache").

R2 has no expiry per object, so each object carries its own: custom metadata `expires`, the Unix
time in seconds after which it is no longer served (`CACHE_TTL_SECS` after the write, less for
Spicy lyrics). On a read, an object past that time, or without a readable one, is deleted (deletes
are free on R2) and the request is a miss. A
lifecycle rule on the bucket (see "Deploy") deletes the objects nobody asks for again.

**Moving to slots.** Before slots, an object was named by its whole cache key (`v1:{videoId}:{digest}`).
Until the time in `V1_KEYS_UNTIL`, a request that isn't in its slot is also looked up under that name,
and `/invalidate` also lists and deletes those names, so nothing stored earlier has to be fetched
again. Nothing is written under them any more. 30 days after the first deploy with slots they have
all expired and both stop at that time: remove the variable then. A build from before
slots doesn't read them, so rolling back to one only loses what was stored since. It doesn't
invalidate them either, so after a rollback change the `v2` in `slot_name` and `slots_of` before
deploying slots again.

**Moving from KV.** Before the bucket, the cache was a KV namespace (`LYRICS`). While that binding
is still in `wrangler.jsonc`, a request that isn't in the bucket is looked up there, and a hit is
served as before (`x-cache: hit`). Nothing is written to KV any more and nothing is copied across:
a song is fetched again, into the bucket, once its KV entry has expired. `/invalidate` deletes from
both. 30 days after the first deploy with the bucket (the longest KV TTL) the namespace is empty:
remove the `kv_namespaces` block, deploy, and delete the namespace. A build from before the move
doesn't read the bucket, so rolling back to one only loses what was stored since.

### Memory cache

In front of everything sits a small cache in the memory of each worker isolate (`MemCache` in
`src/lib.rs`). It is free, needs no binding, and works on `*.workers.dev`, where the edge cache
does nothing. Cloudflare runs many isolates and starts and stops them as it likes, so each one has
its own copy, starting empty.

- A request looks there first. An entry is served (`x-cache: mem-hit`) only if it hasn't expired;
  otherwise it is dropped and the request goes on to the edge cache.
- After an edge hit, a bucket hit with lyrics, or a miss that was stored, the answer is kept there for
  `MEM_TTL_SECS` (default 1800, at most 86400), cut to what is left of any Spicy lyrics' 30 days,
  and for a "no lyrics" from the API to at most 30 minutes. A copy taken from the edge cache or the
  bucket never outlives the one it was taken from. Answers the bucket
  wouldn't keep (Unison, undatable or nearly expired Spicy) never go there.
- A request that was still looking things up when an `/invalidate` ran in the same isolate doesn't
  keep what it found (in memory, the edge cache or the bucket), since it may be the invalidated answer.
- Entries are kept gzipped like in the bucket, with no spare buffer room, and the whole cache holds at most
  16 MiB of keys and answers per isolate (isolates have 128 MiB). Past that, the least recently
  used entries are dropped. `MEM_TTL_SECS=0` turns it off.

### Edge cache

Between the memory cache and the bucket sits Cloudflare's free Cache API (`caches.default`), which each location keeps
on its own. It holds only GET URLs, so each slot `v2:{videoId}:{0-7}` gets a made-up URL,
`https://lyrics-cache.internal/v2/{videoId}/{0-7}` (`edge_url` in `src/lib.rs`; `.internal`
never resolves, so it can't clash with a real site). The copy is the gzipped answer, with its cache
key and its expiry in the headers `x-lyrics-key` and `x-lyrics-expires-at`. There are 8 slots here and
not 64 because `/invalidate` deletes edge copies one call at a time. Two sets of details that share
one replace each other's copy, which only costs a bucket read.

- A request looks there after a memory miss. A copy is served (`x-cache: edge-hit`) only if it is for
  the same cache key and hasn't expired; otherwise the request goes on to the bucket, and what is
  found then replaces the copy. An edge hit costs no bucket read.
- After a bucket hit or a stored miss with lyrics, the answer is copied into the edge cache in
  the background, once the answer has gone out. The copy lives `EDGE_TTL_SECS` (default and at most
  86400), cut to what is left of any Spicy lyrics' 30 days. A "no lyrics" never goes there
  (see "What is cached"), and neither do answers the bucket wouldn't keep (Unison, undatable or nearly
  expired Spicy).
- The edge cache fails open: if it is missing, errors or doesn't store anything, the request
  goes on to the bucket as before. `EDGE_TTL_SECS=0` turns it off.
- The body served from the edge is the same text as from the bucket, with the same headers.

The Cache API does nothing on `*.workers.dev`: puts are dropped and every read is a miss, so
`edge-hit` never shows up there and the memory cache above is the only free layer. Serving the
worker from a custom domain turns the edge cache on.

### Consistency

- The memory cache is per isolate: an `/invalidate` only clears the isolate it lands on, and
  other isolates (at that location and elsewhere) may serve an invalidated answer for up to
  `MEM_TTL_SECS` (30 minutes by default). A copy taken from an edge copy expires with it, so
  together the two caches still serve an invalidated answer for at most the longer of the two
  TTLs. Spicy expiry is exact here too.
- The edge cache is per location: each location fills its own on its first bucket hit, and an
  `/invalidate` only deletes the copies in the location it lands on (the Cache API has no
  worldwide delete). Other locations may serve an invalidated answer for up to `EDGE_TTL_SECS`
  (1 day by default). Spicy expiry is still exact everywhere, because every edge copy carries it.
- R2 is strongly consistent: a write or a delete shows everywhere at once. The old KV namespace
  is eventually consistent, so while it is bound an entry deleted there may still be served for
  about a minute (or more) from a location that hasn't caught up.
- Concurrent misses for the same video aren't coalesced: each one calls the API, and the last
  write wins.
- The rate limiter is per Cloudflare location and approximate, not a global count. Without
  a `cf-connecting-ip` header (Cloudflare sets it in production) the limiter is skipped.

### Invalidation

`POST /invalidate` is the callback the API's operator calls when lyrics it already served for a
video change (a provider refetch finds different lyrics, a provider finds lyrics where it had
none, a manual cache delete, or Spicy lyrics expiring). It has the same format as the API's own
`POST /unison/invalidate`. The operator batches changes and calls every 10 minutes, with at most
100 ids per call; anything but a 2xx is retried every 10 minutes for up to a day (Spicy changes
until delivered):

```
POST /invalidate
Authorization: Bearer <INVALIDATE_SECRET>
Content-Type: application/json

{"videoIds": ["dQw4w9WgXcQ", "..."]}
```

- Auth: `Authorization: Bearer <secret>`, compared in constant time. A wrong or missing
  secret is 403 `{"success": false, "error": "Unauthorized"}`. With `INVALIDATE_SECRET` unset
  the endpoint stays shut.
- Body: a JSON object whose `videoIds` is an array of at most 500 entries (the operator sends at
  most 100; see the budget below), else 400
  `{"success": false, "error": "videoIds must be an array of at most 500 ids"}`. Entries that
  aren't valid ids (`[A-Za-z0-9_-]{1,64}`) are skipped, not an error, and repeated ids count
  once. A missing `Content-Length` is 411 and a body over 64 KB is 413, both as JSON
  `{"success": false, "error": "..."}`.
- Answer: 200 `{"success": true, "invalidated": N}`, where N is the number of distinct valid
  ids in the request (as in the API: it doesn't say whether anything was cached). A video with
  nothing cached counts as done. The answer is a 2xx only when every id was handled.
- Every entry of a video is deleted: the worker deletes all 64 slots of each id from the bucket, up
  to 1000 names per call, without listing anything. Every
  memory entry of the videos (keys starting `v1:{videoId}:`, "no lyrics" answers that never were
  in the bucket included) is dropped too, but only in the isolate the call landed on. Before the answer,
  the edge copies of the same videos are deleted, but only in the location the call landed on.
  Until `V1_KEYS_UNTIL` the bucket's keys with the prefix `v1:{videoId}:` are listed (following the
  list cursor to the end) and deleted too, and while the old KV namespace is bound, so are the same
  keys there.
  The memory is cleared again after the stored copies and the edge copies are deleted, and requests that were already
  under way in this isolate don't store what they found, so they can't put an invalidated answer
  back. The edge deletes don't count against the operation budget below and never change the answer.
- If a list or delete fails, or the call runs out of storage operations (below), the answer is 502
  `{"success": false, "invalidated": <ids fully done>}`. Resend the whole batch: deletes are
  idempotent, so a retry gets further.

Deleting the slots takes 7 bucket calls for a full 100-id batch. The rest is only for the two older stores
(until `V1_KEYS_UNTIL`, and while the KV namespace is bound). There the worker stops at 1000 storage
operations (every list page and every delete) per invocation. That is KV's own cap, on the Workers
Paid plan too, and it is kept for both stores together. A full 100-id batch costs 100 list calls plus
one delete per cached entry in each (typically 1 to 3 per video), so it fits. A batch that needs more
answers 502 with the ids it finished, and the operator's retry completes the rest.

Cloudflare allows 1000 Cache API calls per invocation, and a 100-id batch makes 800 for the edge
copies. They come last, so a call that does go over a limit there has already deleted everything
stored; the edge copies it missed run out on their own like those in other locations.

## Limits and privacy

There are two per-IP limits (per location, approximately), both through the Workers
[Rate Limiting](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/)
bindings in `wrangler.jsonc` (change the numbers there; each needs its own `namespace_id`, and
`period` must be 10 or 60):

- `ALL_LIMIT`: 300 per 60 seconds on every `POST /v2/lyrics`, hits included, so one machine
  can't flood cheap cache hits and run up Worker request and storage read costs. It is checked first,
  before the body is read and before any store, so a limited request costs no read.
- `MISS_LIMIT`: 60 per 60 seconds on cache misses, the only requests that spend the API's quota.

If either limiter itself errors, the request is allowed and a fixed line is logged (never the
IP), so a limiter outage never turns into a 5xx the app would read as "proxy down".

Over either limit the answer is 429 with `Retry-After: 60` and `x-cache: limited`. The app
shows no Better Lyrics for that song on a 429 (it calls Better Lyrics directly only with `YTM_LYRICS_DIRECT=1`). `GET /` and `POST /invalidate` aren't
limited: the first is a static string, the second is called only by the API operator and needs
the bearer secret.

The worker never logs IPs, video ids or song names. It logs only the outcome of each request
(`mem hit`, `edge hit`, `hit`, `miss`, `bypass`, `limited`, `error`). `/invalidate` also logs counts (never ids). `wrangler.jsonc` also turns off Cloudflare's
automatic per-request invocation logs (`observability.logs.invocation_logs`), which record
request metadata; the worker's own console logs stay on.

## Configuration

Variables (in `wrangler.jsonc`):

| Name | Default | Meaning |
|---|---|---|
| `UPSTREAM` | `https://lyrics.api.dacubeking.com` | Base URL of the API. Point it at a mock to test. |
| `CACHE_TTL_SECS` | `2592000` (30 days) | How long the bucket keeps found lyrics. |
| `MEM_TTL_SECS` | `1800` (30 minutes) | How long each isolate keeps an answer in its own memory, at most `86400`. `0` turns the memory cache off. It is also how long other isolates may still serve an invalidated answer. |
| `EDGE_TTL_SECS` | `86400` (1 day) | How long each location's edge cache keeps a copy of found lyrics, at most `86400`. `0` turns the edge cache off. It is also how long other locations may still serve an invalidated answer. |
| `V1_KEYS_UNTIL` | unset (off) | Until this Unix time, answers stored under the names used before slots are still read and invalidated. See "Moving to slots". |

A `CACHE_TTL_SECS` under 60 is raised to 60. A confirmed "no
lyrics" is never stored in the bucket (`EMPTY_TTL_SECS` is gone) or the edge cache; the memory cache keeps
it for at most 30 minutes.

Secrets:

| Name | Meaning |
|---|---|
| `BL_API_KEY` | The API key the operator gave us. Sent upstream as `x-api-key`. |
| `INVALIDATE_SECRET` | The second secret the operator gave us: the bearer token their `/invalidate` callbacks send. |

The API key is sent upstream in a plain `x-api-key: <key>` header on `POST /v2/lyrics` (no
`Bearer` prefix, no `Authorization` header). It is set in `attach_api_key` in `src/lib.rs`. A
keyed request skips the API's own edge cache, so this worker's memory cache, edge cache and bucket are
the only cache layers. The API
limits a key per minute and per day and answers 429 with `Retry-After` over either; that is passed
on (capped at 3600 seconds). If the API refuses the key (401 or 403), the worker answers 503 and
logs "upstream auth rejected".

User-Agent: the API requires a `ytm-rs/...` one. If the client's `User-Agent` starts with
`ytm-rs/`, it is forwarded (printable ASCII only, at most 200 characters). Otherwise the worker
sends `ytm-rs/lyrics-proxy-<version> (+https://github.com/grapedjuice/ytm-rs)`
(`upstream_user_agent` in `src/lib.rs`).

## Deploy (going live)

You need Rust with the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`)
and Node (for `npx`). Wrangler runs the build for you through `worker-build`.

```sh
cd lyrics-server
npx wrangler login                          # once
npx wrangler r2 bucket create ytm-rs-lyrics # the bucket_name in wrangler.jsonc
npx wrangler r2 bucket lifecycle add ytm-rs-lyrics expire-old --expire-days 31 --force
npx wrangler secret put BL_API_KEY          # the API key from the operator, sent as x-api-key
npx wrangler secret put INVALIDATE_SECRET   # the operator's second secret
npx wrangler deploy
```

The lifecycle rule deletes an object 31 days after it was written. The worker already stops
serving an object at its own expiry and deletes it when it is asked for again; the rule removes
the ones nobody asks for again, so the bucket doesn't grow without end. Keep it at least a day
longer than `CACHE_TTL_SECS`.

A fork deploying its own copy picks its own bucket name in `wrangler.jsonc` and removes the
`kv_namespaces` block (it holds the production namespace the cache is moving out of) and
`V1_KEYS_UNTIL`.

The worker (`ytm-rs-lyrics`) comes up at `https://ytm-rs-lyrics.<your-subdomain>.workers.dev`.
Then send the operator the invalidate URL, `https://<worker>.<subdomain>.workers.dev/invalidate`
(here `https://ytm-rs-lyrics.<your-subdomain>.workers.dev/invalidate`).

The production deploy also answers at the custom domain `lyrics.aerimusic.app` (the `routes`
entry in `wrangler.jsonc`), which is the address the app uses. A fork removes or changes that
entry before deploying.

## Develop and test

Unit tests cover the pure logic (cache key and the canonical details, video ids, clean and empty
streams, which answers may be stored and that empty ones reach neither the bucket nor the edge cache, the slots, which clients get gzip, packing and unpacking, Spicy expiry, Unison, the
memory cache (hits, expiry, byte accounting with no spare capacity, least-recently-used eviction, per-video invalidation, and that a fill begun before an invalidation is ignored), the edge cache's URLs and
lifetimes, the upstream User-Agent, the status mapping, the invalidate body, form re-encoding) and run
natively. The edge cache, bucket and KV calls themselves only run in the Workers runtime, so try those with `wrangler dev` below:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

To try the whole worker locally, with no account, run a small mock of the API (anything that
answers `POST /v2/lyrics` with an SSE body, counts its requests, and expects `x-api-key: testkey` and a `ytm-rs/` User-Agent), put dummy values in
`.dev.vars` (it is gitignored), and start wrangler (the rate limit bindings work locally too):

```
BL_API_KEY=testkey
INVALIDATE_SECRET=adminpw
UPSTREAM=http://127.0.0.1:9911
```

```sh
npx wrangler dev --local --port 8799
curl -i -d "videoId=abc123&song=Hello+World&artist=A&duration=200" http://127.0.0.1:8799/v2/lyrics     # x-cache: miss, the mock sees 1 request
curl -i -d "videoId=abc123&song=++Hello%20%20World&artist=A&duration=0200" http://127.0.0.1:8799/v2/lyrics  # x-cache: mem-hit (same canonical details), still 1
curl -i -d "videoId=abc123&song=hello+world&artist=A&duration=200" http://127.0.0.1:8799/v2/lyrics     # x-cache: miss (the case differs, so it is its own entry), 2 requests
curl -i -d "videoId=abc123&song=Hello+World&artist=A&duration=2.15e2" http://127.0.0.1:8799/v2/lyrics  # x-cache: bypass, never stored: asking again reaches the mock again
curl -i -d "videoId=abc123&song=Other&artist=A&duration=200" http://127.0.0.1:8799/v2/lyrics            # x-cache: miss (another song for the same video)
curl -i -X POST -H "authorization: Bearer adminpw" -d '{"videoIds":["abc123"]}' http://127.0.0.1:8799/invalidate
# 200 {"success":true,"invalidated":1}; all the entries of the video are gone, so the requests above miss again
curl -i -X POST -H "authorization: Bearer wrong" -d '{"videoIds":["abc123"]}' http://127.0.0.1:8799/invalidate   # 403
```

For the answer to be stored, the request needs a `song`, an `artist` and a plain-digits
`duration` from 1 to 7200, and the answer needs lyrics; otherwise the answer is `x-cache: bypass`.
With `MEM_TTL_SECS=0` in `.dev.vars` a repeat is an `edge-hit` instead of a `mem-hit`, and with
`EDGE_TTL_SECS=0` as well, a bucket `hit`. A song the mock answers without lyrics is a `miss` that
leaves the bucket empty, and its repeat a `mem-hit`. Add `--compressed` to a repeat to get the gzipped
answer (`content-encoding: gzip`). The limits apply locally too (300 requests
and 60 misses per minute), so a script that sends hundreds of requests gets `x-cache: limited`.

The local bucket and KV live in `.wrangler/`, which is also gitignored.
