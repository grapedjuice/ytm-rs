# ytm-rs lyrics proxy

A caching proxy in front of the Better Lyrics API. It's a Cloudflare Worker written in Rust
with [workers-rs](https://github.com/cloudflare/workers-rs). Clients call this worker, which
answers from Workers KV and only calls the API when it has nothing stored. It sends the API
our key, so clients don't need the API's token. It is a separate worker from the Jam relay
(`server/`), so the two deploy and fail on their own.

The response body is the API's own `text/event-stream` text, unchanged, so the client's
parser needs no change.

It needs the Workers **Paid** plan. The free KV plan allows only 100,000 reads and 1,000
writes per day, far below what the app's users would send. When a KV write fails the worker
only logs it and goes on, so on a plan that is too small the caching would silently stop.

## Endpoints

- `GET /` is a plain-text health line.
- `POST /v2/lyrics` takes the same form body as the API (`application/x-www-form-urlencoded`,
  at most 4 KB, with a `Content-Length`: 411 without one, 413 over the limit): `videoId`
  (required, `[A-Za-z0-9_-]`, 1 to 32 characters, else 400), and optionally `song`, `artist`,
  `duration`, `album` and `alwaysFetchMetadata`. Any other field, `token` included, is
  ignored and never forwarded. If a field is repeated, only its first value is used.
  `song`, `artist` and `album` are forwarded canonicalized (see below), and an empty `album`
  is left out. `alwaysFetchMetadata` is always sent to the API as `false`. The answer carries an
  `x-cache` header:
  - `hit`: served from KV. The API isn't called.
  - `miss`: fetched from the API and stored.
  - `bypass`: fetched from the API (or failed trying) and **not** stored. See below.
  - `limited`: a miss from an IP over the miss limit. This is a 429 with `Retry-After`.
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

One KV entry per video and set of song details, under the key `v1:{videoId}:{digest}`. The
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
entries). The video id stays a readable prefix so `/invalidate` can find every entry of a
video.

A clean answer with lyrics is kept for `CACHE_TTL_SECS`. A clean answer with no lyrics at all
(a provider event with empty `synced`, `plain` and `lyrics`, or none) is kept for the shorter
`EMPTY_TTL_SECS`.

An answer is stored only if the request carried what the API needs to find the right song
(`storable` in `src/lib.rs`):

- a `duration` of plain digits from 1 to 7200 seconds (`215`, or `0215`; not `215.0`).
  Without the song's length the API only finds plain lyrics. This is the same rule as the
  app's own cache, plus the plain-digits form;
- a `song` and an `artist` that aren't blank once canonicalized.

Otherwise the answer is still returned, with `x-cache: bypass`, and nothing is stored. (The
API's `metadata` event repeats the song details the client sent, so it can't be used to
check them; there is no such check.)

### Consistency

- KV is eventually consistent. A write or an invalidation can take up to about a minute (or
  more) to show at other Cloudflare locations, so a deleted video may still be served from a
  location that hasn't caught up.
- Concurrent misses for the same video aren't coalesced: each one calls the API, and the last
  write wins.
- The rate limiter is per Cloudflare location and approximate, not a global count. Without
  a `cf-connecting-ip` header (Cloudflare sets it in production) the limiter is skipped.

### Invalidation

`POST /invalidate` mirrors the API's own `POST /unison/invalidate`, so its operator can send
the same callback to both:

```
POST /invalidate
Authorization: Bearer <INVALIDATE_SECRET>
Content-Type: application/json

{"videoIds": ["dQw4w9WgXcQ", "..."]}
```

- Auth: `Authorization: Bearer <secret>`, compared in constant time. A wrong or missing
  secret is 403 `{"success": false, "error": "Unauthorized"}`. With `INVALIDATE_SECRET` unset
  the endpoint stays shut.
- Body: a JSON object whose `videoIds` is an array of at most 500 entries, else 400
  `{"success": false, "error": "videoIds must be an array of at most 500 ids"}`. Entries that
  aren't valid ids (`[A-Za-z0-9_-]{1,64}`) are skipped, not an error, and repeated ids count
  once. A missing `Content-Length` is 411 and a body over 64 KB is 413, both as JSON
  `{"success": false, "error": "..."}`.
- Answer: 200 `{"success": true, "invalidated": N}`, where N is the number of distinct valid
  ids in the request (as in the API: it doesn't say whether anything was cached).
- Every entry of a video is deleted: for each id the worker lists the KV keys with the prefix
  `v1:{videoId}:` (following the list cursor to the end) and deletes them, 50 at a time.
- If a list or delete fails, or the call runs out of KV operations (below), the answer is 502
  `{"success": false, "invalidated": <ids fully done>}`. Resend the whole batch: deletes are
  idempotent, and ids already done cost only one list call, so a retry gets further.

KV allows 1000 operations (every list page and every delete) per invocation, on the Workers
Paid plan too, and the worker stops at that number. 500 ids need at least 500 list calls, so
a full batch of 500 videos with at most one entry each just fits; videos with several entries
use more. A batch that needs more answers 502 with the ids it finished, and resending it
completes the rest. The Workers Paid limit of 10,000 subrequests per invocation is not the
tighter one. To avoid retries, send batches of about 100 videos or fewer.

## Limits and privacy

Only misses spend the API's quota, so only misses are rate limited: 60 per 60 seconds per IP
(per location, approximately), through the Workers [Rate Limiting](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/)
binding `MISS_LIMIT` (change the numbers in `wrangler.jsonc`). Hits aren't limited.

The worker never logs IPs, video ids or song names. It logs only the outcome of each request
(`hit`, `miss`, `bypass`, `limited`, `error`). `/invalidate` also logs counts (never ids). `wrangler.jsonc` also turns off Cloudflare's
automatic per-request invocation logs (`observability.logs.invocation_logs`), which record
request metadata; the worker's own console logs stay on.

## Configuration

Variables (in `wrangler.jsonc`):

| Name | Default | Meaning |
|---|---|---|
| `UPSTREAM` | `https://lyrics.api.dacubeking.com` | Base URL of the API. Point it at a mock to test. |
| `CACHE_TTL_SECS` | `2592000` (30 days) | How long found lyrics are kept. |
| `EMPTY_TTL_SECS` | `259200` (3 days) | How long a confirmed "no lyrics" is kept. |

KV refuses a TTL under 60 seconds, so smaller values are raised to 60.

Secrets:

| Name | Meaning |
|---|---|
| `BL_API_KEY` | The API key the operator gives us. |
| `INVALIDATE_SECRET` | The bearer token the operator's callbacks must send. |

The API key is sent upstream in a plain `x-admin-key: <key>` header (no `Bearer` prefix, and
no `Authorization` header). That matches the upstream's existing key header, which it checks
against its `ADMIN_KEYS`. The header is set in `attach_api_key` in `src/lib.rs`.

Note: the upstream's `/v2/lyrics` does not accept a key yet. The operator has to enable it
before a key is checked there.

## Deploy

You need Rust with the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`)
and Node (for `npx`). Wrangler runs the build for you through `worker-build`.

```sh
cd lyrics-server
npx wrangler login
npx wrangler kv namespace create LYRICS     # paste the id it prints into wrangler.jsonc
npx wrangler secret put BL_API_KEY
npx wrangler secret put INVALIDATE_SECRET
npx wrangler deploy
```

The worker comes up at `https://ytm-rs-lyrics.<your-subdomain>.workers.dev`.

## Develop and test

Unit tests cover the pure logic (cache key and the canonical details, video ids, clean and empty
streams, which answers may be stored, the status mapping, the invalidate body, form
re-encoding) and run natively:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

To try the whole worker locally, with no account, run a small mock of the API (anything that
answers `POST /v2/lyrics` with an SSE body, counts its requests, and expects `x-admin-key: testkey`), put dummy values in
`.dev.vars` (it is gitignored), and start wrangler:

```
BL_API_KEY=testkey
INVALIDATE_SECRET=adminpw
UPSTREAM=http://127.0.0.1:9911
```

```sh
npx wrangler dev --local --port 8799
curl -i -d "videoId=abc123&song=Hello+World&artist=A&duration=200" http://127.0.0.1:8799/v2/lyrics     # x-cache: miss, the mock sees 1 request
curl -i -d "videoId=abc123&song=++Hello%20%20World&artist=A&duration=0200" http://127.0.0.1:8799/v2/lyrics  # x-cache: hit (same canonical details), still 1
curl -i -d "videoId=abc123&song=hello+world&artist=A&duration=200" http://127.0.0.1:8799/v2/lyrics     # x-cache: miss (the case differs, so it is its own entry), 2 requests
curl -i -d "videoId=abc123&song=Hello+World&artist=A&duration=2.15e2" http://127.0.0.1:8799/v2/lyrics  # x-cache: bypass, never stored: asking again reaches the mock again
curl -i -d "videoId=abc123&song=Other&artist=A&duration=200" http://127.0.0.1:8799/v2/lyrics            # x-cache: miss (another song for the same video)
curl -i -X POST -H "authorization: Bearer adminpw" -d '{"videoIds":["abc123"]}' http://127.0.0.1:8799/invalidate
# 200 {"success":true,"invalidated":1}; all the entries of the video are gone, so the requests above miss again
curl -i -X POST -H "authorization: Bearer wrong" -d '{"videoIds":["abc123"]}' http://127.0.0.1:8799/invalidate   # 403
```

For the answer to be stored, the request needs a `song`, an `artist` and a plain-digits
`duration` from 1 to 7200; otherwise the answer is `x-cache: bypass`. The miss limit applies locally too (60 per
minute), so a script that sends hundreds of misses gets `x-cache: limited`.

Local KV lives in `.wrangler/` and is also gitignored.
