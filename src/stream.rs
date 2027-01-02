//! Parallel, seek-aware HTTP audio buffer.
//!
//! The file is split into fixed blocks fetched by a few concurrent range requests.
//! Workers always claim the first missing block at or after the one a reader is
//! waiting on, so playback start and seeks are served first and the rest fills in
//! around them. Reads of a missing block block until it arrives (or the download fails).
//!
//! An HLS stream (`Media::Segments`) is buffered the same way, a segment per block, and so
//! is a DASH stream of one of the user's own sources (`Media::Fragments`).
//!
//! Several readers may share one buffer (the audio engine opens a second, seekable
//! decoder when the user seeks); the download stops once the last reader is dropped.

use std::future::Future;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use bytes::Bytes;

const BLOCK: u64 = 256 * 1024;
/// The first block is smaller: a decoder opens after a few hundred bytes, so playback
/// waits on this one alone, and it still holds seconds of audio while the next arrive.
const FIRST: u64 = 64 * 1024;
const WORKERS: usize = 4;
/// Tries per block before the download gives up, waiting a little longer each time
/// (about half a minute in all): long enough to ride out a dropped connection.
const RETRIES: u32 = 6;
/// A response that delivers nothing for this long is dead; a slow one that keeps
/// delivering is fine, however long the block takes.
const STALL: Duration = Duration::from_secs(20);
/// For a file of one of the user's own sources, fewer tries and a shorter wait: one whose
/// server dies or goes quiet mid-song is given up on in about ten seconds (two tries of
/// five), and the song goes on from YouTube, which has it too, where it was.
const SOURCE_RETRIES: u32 = 1;
const SOURCE_STALL: Duration = Duration::from_secs(5);
/// The largest file of a source's that's opened. The buffer's bookkeeping is sized by
/// what the server says the file's size is, before a byte of it is read.
pub const SOURCE_MAX: u64 = 2 * 1024 * 1024 * 1024;
/// How much of a source's file is read to tell what it is (`probe_source`): an Ogg says
/// what it holds 28 bytes in.
const SOURCE_HEAD: usize = 64;
/// The largest segment of a source's DASH stream: ten seconds and more of stereo at 24 bits
/// and 192 kHz that wouldn't compress at all.
const FRAGMENT_MAX: usize = 16 * 1024 * 1024;
/// The largest init segment of one: what it says of the audio takes a kilobyte or two.
const INIT_MAX: usize = 256 * 1024;
/// googlevideo occasionally starts rejecting a URL partway through (HTTP 403);
/// a freshly resolved URL for the same video resumes the download.
pub(crate) const MAX_REFRESHES: u32 = 2;
/// The same for a visionOS file, whose fresh URL is made with a new visitor ID where there's
/// one to be had: YouTube refuses the file to about one ID in three, so two would leave one
/// listener in thirty without it.
pub(crate) const VISIONOS_REFRESHES: u32 = 4;
/// A prefetch only fetches this much (~10 s of audio at 256 kbps, two HLS segments)
/// until playback actually opens it: enough to start at once, without holding a whole
/// extra song in memory.
const HEAD_BLOCKS: usize = 2;
/// Blocks past a prefetch's start that a peeking reader (`warm_at`) may have fetched. A
/// seek by the file's index needs one or two; one without (a WebM with no `Cues`) scans
/// forward block by block, and would fetch nearly the whole song for a Play that may not
/// come: past this, the peek gives up.
const PEEK_BLOCKS: usize = 3;
/// Files larger than this (about 20 minutes at 256 kbps: long mixes, whole albums in
/// one video) aren't kept whole. Each reader keeps a window around where it reads,
/// `AHEAD` blocks forward (about 5 minutes at 256 kbps) and `BEHIND` back; the rest is dropped and
/// fetched again if a seek goes back to it.
pub const WINDOWED_FROM: u64 = 40 * 1024 * 1024;
const AHEAD: usize = 40;
const BEHIND: usize = 8;

/// Block `idx`'s first byte in a file.
fn block_start(idx: usize) -> u64 {
    if idx == 0 { 0 } else { FIRST + (idx as u64 - 1) * BLOCK }
}

/// The block holding byte `pos` of a file.
fn block_of(pos: u64) -> usize {
    if pos < FIRST { 0 } else { 1 + ((pos - FIRST) / BLOCK) as usize }
}

/// How many blocks a file of `total` bytes takes.
fn block_count(total: u64) -> usize {
    if total == 0 { 0 } else { block_of(total - 1) + 1 }
}

/// What a download fetches.
#[derive(Clone)]
pub enum Media {
    /// One file, in ranges: `FIRST` bytes, then `BLOCK`s.
    File(String),
    /// A podcast feed's file on its own server: the same ranges, asked for in a
    /// `Range` header (googlevideo's `&range=` means nothing there).
    Feed(String),
    /// A file one of the user's own sources pointed at (`sources::Found`), `local` when
    /// the source is: the same ranges in a `Range` header, asked as `sources::get` asks,
    /// with nothing of YouTube's sent along.
    Source { url: String, local: bool },
    /// An HLS playlist's segments, one block each.
    Segments(Vec<String>),
    /// HLS segments carrying audio and video in MPEG-TS. Only the AAC is buffered.
    TransportStream(Vec<String>),
    /// A live HLS playlist whose segments keep arriving over time.
    LiveHls(Box<LiveHls>),
/// The segments of a DASH stream one of the user's own sources pointed at, one block
/// each, asked for as `Source` is.
    Fragments { urls: Vec<String>, local: bool },
}

/// Parameters for [`Media::LiveHls`].
#[derive(Clone)]
pub struct LiveHls {
    pub media_url: String,
    pub media_sequence: u64,
    pub target_duration_s: f64,
    pub initial_segments: Vec<String>,
    pub transport_stream: bool,
}

/// Resolves fresh URLs for the same video and format.
pub type Refresh = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = anyhow::Result<Media>> + Send>> + Send + Sync>;

/// Hears that a download was refused, and whether on every fresh URL too.
type OnRefused = Box<dyn FnOnce(bool) + Send>;

pub struct DownloadFailure {
    pub reason: String,
    pub offer_backup: bool,
}

struct Inner {
    blocks: Vec<Option<Bytes>>,
    in_flight: Vec<bool>,
    /// Block a reader most recently needed; workers prioritize from here.
    want: usize,
    error: Option<String>,
    /// The download stopped on HTTP 403s that fresh URLs didn't get past.
    refused: bool,
    after_bot_check: bool,
    readers: usize,
    /// Set once a reader existed and all were dropped.
    cancelled: bool,
    /// Blocks the workers may fetch; lifted to all of them when a reader opens.
    limit: usize,
    /// Each open reader's id and the block it last read (windowed files keep only
    /// what's near these).
    wants: Vec<(u64, usize)>,
    windowed: bool,
    /// How many blocks around a reader a windowed file keeps (`AHEAD`, `BEHIND`; less of a
    /// source's large segments, `take_in`).
    ahead: usize,
    behind: usize,
    /// A source's segments: how many bytes of them came, and the largest there was.
    came: u64,
    largest: u64,
    /// Blocks fetched at least once, and how many: the download counts as finished
    /// once each was, even if a windowed file has dropped some since.
    ever: Vec<bool>,
    fetched: usize,
    /// `limit` as it began, which it goes back to after a look at a file nothing plays yet.
    head: usize,
    /// A reader that plays it has opened it.
    played: bool,
    /// Blocks past `limit` a peeking reader read (`StreamReader::peeking`), which the
    /// workers fetch too.
    peeked: Vec<usize>,
}

impl Inner {
    /// Whether block `i` belongs in memory now.
    fn in_window(&self, i: usize) -> bool {
        !self.windowed || self.wants.is_empty() || self.wants.iter().any(|&(_, w)| i + self.behind >= w && i < w + self.ahead)
    }
}

enum Claim {
    Block(usize),
    /// Everything allowed so far is fetched or in flight; wait for the limit to lift.
    Wait,
    Done,
}

/// Stream buffers alive, for the `YTM_MEM` dev log.
pub static LIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Drop for Shared {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Live HLS segments held at most (about a minute): a paused stream stops downloading there.
pub(crate) const MAX_LIVE_SEGMENTS: usize = 12;

/// How long a live playlist may go without listing anything new before it counts as failing.
const LIVE_QUIET: Duration = if cfg!(test) { Duration::from_secs(1) } else { Duration::from_secs(60) };

/// Where live audio playback is on the HLS broadcast timeline, for lip-syncing live video.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveSync {
    pub seq: u64,
    pub audio_pos: f64,
    pub media_ts: Option<f64>,
}

pub(crate) struct LiveSegment {
    pub seq: u64,
    pub data: Bytes,
    pub pts: Option<f64>,
}

/// Bounded queue of live HLS audio segments pushed by the playlist poller and consumed by `HlsSource`.
pub struct LiveBuffer {
    inner: Mutex<LiveInner>,
    ready: Condvar,
}

struct LiveInner {
    queue: std::collections::VecDeque<LiveSegment>,
    sync: Option<LiveSync>,
    ended: bool,
    cancelled: bool,
    error: Option<String>,
}

impl LiveBuffer {
    fn new() -> Self {
        Self {
            inner: Mutex::new(LiveInner {
                queue: std::collections::VecDeque::new(),
                sync: None,
                ended: false,
                cancelled: false,
                error: None,
            }),
            ready: Condvar::new(),
        }
    }

    pub(crate) fn push_segment(&self, seq: u64, data: Bytes, pts: Option<f64>) {
        let mut inner = self.inner.lock().unwrap();
        if inner.cancelled || inner.ended {
            return;
        }
        inner.queue.push_back(LiveSegment { seq, data, pts });
        self.ready.notify_all();
    }

    #[cfg(test)]
    pub(crate) fn push(&self, data: Bytes) {
        self.push_segment(0, data, None);
    }

    pub(crate) fn set_sync(&self, sync: LiveSync) {
        self.inner.lock().unwrap().sync = Some(sync);
    }

    pub fn sync(&self) -> Option<LiveSync> {
        self.inner.lock().unwrap().sync
    }

    /// Holds all it should until some of it is played.
    fn full(&self) -> bool {
        self.inner.lock().unwrap().queue.len() >= MAX_LIVE_SEGMENTS
    }

    pub(crate) fn finish(&self) {
        self.inner.lock().unwrap().ended = true;
        self.ready.notify_all();
    }

    fn fail(&self, reason: String) {
        self.inner.lock().unwrap().error = Some(reason);
        self.ready.notify_all();
    }

    fn cancel(&self) {
        self.inner.lock().unwrap().cancelled = true;
        self.ready.notify_all();
    }

    /// Waits for and returns the next segment, `Ok(None)` when the broadcast ends, or `Err` on failure/cancel.
    pub(crate) fn pop_segment(&self) -> anyhow::Result<Option<LiveSegment>> {
        let mut inner = self.inner.lock().unwrap();
        loop {
            if inner.cancelled {
                anyhow::bail!("cancelled");
            }
            if let Some(seg) = inner.queue.pop_front() {
                return Ok(Some(seg));
            }
            if let Some(err) = &inner.error {
                anyhow::bail!("{err}");
            }
            if inner.ended {
                return Ok(None);
            }
            inner = self.ready.wait(inner).unwrap();
        }
    }

    /// Waits for and returns the next segment's bytes, `Ok(None)` when the broadcast ends, or `Err` on failure/cancel.
    #[cfg(test)]
    pub fn pop(&self) -> anyhow::Result<Option<Bytes>> {
        self.pop_segment().map(|o| o.map(|s| s.data))
    }
}

pub struct Shared {
    inner: Mutex<Inner>,
    ready: Condvar,
    pub total: u64,
    /// Track length reported by the stream metadata (0 if unknown).
    pub duration_ms: u64,
    /// YouTube's loudness for this stream, in dB above its -14 LUFS target.
    pub loudness_db: Option<f32>,
    /// That of the stream this one took over from (`carry_loudness`).
    carried: std::sync::OnceLock<f32>,
    /// Opus in WebM (or Ogg, a saved .opus); otherwise AAC in MP4, ADTS in HLS segments, or
    /// a saved .mp3.
    pub opus: bool,
    /// A podcast feed's file (`Media::Feed`): MP3 mostly, which seeks by estimate,
    /// since an exact seek in MP3 reads every frame before the spot.
    pub feed: bool,
    /// Audio of one of the user's own sources (`Media::Source`, `Media::Fragments`): what it is (FLAC, ALAC or
    /// AAC in an MP4, WAV, MP3) is told by its start, never by what the source said of it.
    pub own: bool,
    /// How long the audio runs by the file itself, where that was read (`set_length`).
    length: std::sync::OnceLock<u64>,
    /// What the file's start shows it to be, where that's not what it was taken for (`saw`).
    seen: std::sync::OnceLock<crate::quality::Codec>,
    /// A source's file whose download stopped because its server wasn't reached, or went
    /// quiet: not for what the server said of this file.
    unreached: std::sync::atomic::AtomicBool,
    /// Not to be played from again (`retire`).
    retired: std::sync::atomic::AtomicBool,
    /// A visionOS file (`mark_visionos_file`): what YouTube may refuse past its start.
    visionos_file: std::sync::atomic::AtomicBool,
    /// `gives_way`.
    gives_way: std::sync::atomic::AtomicBool,
    /// Which of the user's sources its file is from (`set_from`).
    from: std::sync::OnceLock<u64>,
    /// HLS, and a source's DASH: each segment's start (s). Its blocks are the segments.
    pub segments: Option<Arc<[f64]>>,
    /// Live HLS: unbounded stream of segments arriving in order.
    pub live: Option<Arc<LiveBuffer>>,
    /// A source's DASH stream (`own`, with `segments`): what its init segment says of it.
    /// Without this, `segments` are YouTube's HLS.
    fragments: Option<Arc<crate::dash::Track>>,
    /// Flips to true once the download task has stopped (complete, failed or cancelled).
    done: tokio::sync::watch::Sender<bool>,
    /// Wakes waiting workers: `limit` lifted, a reader moved or left, or stopped.
    changed: tokio::sync::Notify,
    /// Set when the download fails, for lock-free checks on the audio callback thread.
    failed: Arc<std::sync::atomic::AtomicBool>,
    /// Told once when the download fails on HTTP 403s that fresh URLs didn't get past. Held
    /// while it runs: no other worker's failure is heard before it's done.
    on_refused: Mutex<Option<OnRefused>>,
    /// Told once when the download fails, whatever the cause, before a reader hears of it.
    /// Held while it runs, as `on_refused` is.
    on_failed: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// `on_refused` was told.
    refusal_told: std::sync::atomic::AtomicBool,
    /// What the audio is and where it came from, for Song info.
    info: std::sync::OnceLock<crate::quality::StreamInfo>,
}

impl Shared {
    /// A buffer for `total` bytes. `head_only` (a prefetch) fetches just the start until
    /// a reader opens it.
    pub fn new(total: u64, duration_ms: u64, loudness_db: Option<f32>, opus: bool, head_only: bool) -> Arc<Self> {
        Self::build(block_count(total), total, total > WINDOWED_FROM, duration_ms, loudness_db, opus, false, false, None, None, None, head_only)
    }

    /// A buffer for a podcast feed's file of `total` bytes.
    pub fn feed(total: u64, duration_ms: u64, head_only: bool) -> Arc<Self> {
        Self::build(block_count(total), total, total > WINDOWED_FROM, duration_ms, None, false, true, false, None, None, None, head_only)
    }

    /// A buffer for a file of `total` bytes from one of the user's own sources. Its length
    /// isn't known before it's looked at (`look`, `set_length`), and nothing says how loud
    /// it is, so normalization leaves it as it is.
    pub fn source(total: u64, opus: bool, head_only: bool) -> Arc<Self> {
        Self::build(block_count(total), total, total > WINDOWED_FROM, 0, None, opus, false, true, None, None, None, head_only)
    }

    /// A buffer for an HLS stream's segments, starting at `starts` (s).
    pub fn segmented(starts: Vec<f64>, duration_ms: u64, loudness_db: Option<f32>, head_only: bool) -> Arc<Self> {
        // About as many segments (~7 s) as a windowed file has blocks (~8 s at 256 kbps).
        let windowed = starts.len() as u64 > WINDOWED_FROM / BLOCK;
        Self::build(starts.len(), 0, windowed, duration_ms, loudness_db, false, false, false, Some(starts.into()), None, None, head_only)
    }

    /// A buffer for a live HLS stream whose segments arrive continuously.
    pub fn live(loudness_db: Option<f32>) -> Arc<Self> {
        Self::build(0, 0, false, 0, loudness_db, false, false, false, None, Some(Arc::new(LiveBuffer::new())), None, false)
    }

    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    /// A buffer for the segments of a source's DASH stream, starting at `starts` (s). Kept
    /// whole until they turn out to be too much for that (`take_in`).
    pub fn fragmented(starts: Vec<f64>, length: Duration, track: Arc<crate::dash::Track>, head_only: bool) -> Arc<Self> {
        Self::build(starts.len(), 0, false, length.as_millis() as u64, None, false, false, true, Some(starts.into()), None, Some(track), head_only)
    }

    #[allow(clippy::too_many_arguments)]
    fn build(n: usize, total: u64, windowed: bool, duration_ms: u64, loudness_db: Option<f32>, opus: bool, feed: bool, own: bool, segments: Option<Arc<[f64]>>, live: Option<Arc<LiveBuffer>>, fragments: Option<Arc<crate::dash::Track>>, head_only: bool) -> Arc<Self> {

        let limit = if head_only { HEAD_BLOCKS.min(n) } else { n };
        LIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Arc::new(Self {
            inner: Mutex::new(Inner {
                blocks: vec![None; n],
                in_flight: vec![false; n],
                want: 0,
                error: None,
                refused: false,
                after_bot_check: false,
                readers: 0,
                cancelled: false,
                limit,
                wants: Vec::new(),
                windowed,
                ahead: AHEAD,
                behind: BEHIND,
                came: 0,
                largest: 0,
                ever: vec![false; n],
                fetched: 0,
                head: limit,
                played: false,
                peeked: Vec::new(),
            }),
            ready: Condvar::new(),
            total,
            duration_ms,
            loudness_db,
            carried: std::sync::OnceLock::new(),
            opus,
            feed,
            own,
            length: std::sync::OnceLock::new(),
            seen: std::sync::OnceLock::new(),
            unreached: std::sync::atomic::AtomicBool::new(false),
            retired: std::sync::atomic::AtomicBool::new(false),
            visionos_file: std::sync::atomic::AtomicBool::new(false),
            gives_way: std::sync::atomic::AtomicBool::new(false),
            from: std::sync::OnceLock::new(),
            segments,
            live,
            fragments,
            done: tokio::sync::watch::Sender::new(false),
            changed: tokio::sync::Notify::new(),
            failed: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            on_refused: Mutex::new(None),
            on_failed: Mutex::new(None),
            refusal_told: std::sync::atomic::AtomicBool::new(false),
            info: std::sync::OnceLock::new(),
        })
    }

    /// Says how long the audio runs, once, as the file itself has it.
    pub fn set_length(&self, ms: u64) {
        let _ = self.length.set(ms);
    }

    /// The track's length: the file's own where it was read (`set_length`), else what
    /// the stream's metadata said (0 if unknown).
    pub fn length_ms(&self) -> u64 {
        self.length.get().copied().unwrap_or(self.duration_ms)
    }

    /// Says what the file's start shows it to be, once: a podcast's file, which was taken
    /// for what its address ends in before any of it was read.
    fn saw(&self, codec: crate::quality::Codec) {
        let _ = self.seen.set(codec);
    }

    /// What the file's start showed it to be (`saw`), once a decoder has opened it.
    pub fn seen(&self) -> Option<crate::quality::Codec> {
        self.seen.get().copied()
    }

    /// A source's file whose download stopped because its server wasn't reached, or went
    /// quiet, so it's the source that's left out for a while and not only this song.
    pub fn unreached(&self) -> bool {
        self.unreached.load(std::sync::atomic::Ordering::Acquire)
    }

    /// What plays from it goes on, but the song isn't played from it again (a replay, a
    /// repeat): where its audio comes from has changed since it was opened.
    pub fn retire(&self) {
        self.retired.store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn retired(&self) -> bool {
        self.retired.load(std::sync::atomic::Ordering::Acquire)
    }

    /// It's the visionOS player's file, not its HLS or another source's stream.
    pub fn mark_visionos_file(&self) {
        self.visionos_file.store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn visionos_file(&self) -> bool {
        self.visionos_file.load(std::sync::atomic::Ordering::Acquire)
    }

    /// There's a slower source behind this one that does as well: the download gets one
    /// fresh URL, and goes on record however it fails (`on_refused`), so the song goes on
    /// from there.
    pub fn gives_way(&self) {
        self.gives_way.store(true, std::sync::atomic::Ordering::Release);
    }

    /// Which of the user's sources the file is from (`sources::Found::mark`), so a file
    /// that's no use is held against that source alone.
    pub fn set_from(&self, source: u64) {
        let _ = self.from.set(source);
    }

    pub fn from(&self) -> Option<u64> {
        self.from.get().copied()
    }

    /// A source's file goes on with a song that played from another stream, whose loudness
    /// was `db`: it's the same recording, and is brought to the same level.
    pub fn carry_loudness(&self, db: f32) {
        let _ = self.carried.set(db);
    }

    /// How loud the song is for normalization: by YouTube's figure for this stream, or for
    /// the one it took over from.
    pub fn loudness(&self) -> Option<f32> {
        self.loudness_db.or_else(|| self.carried.get().copied())
    }

    /// Says what the audio is, once.
    pub fn set_info(&self, info: crate::quality::StreamInfo) {
        let _ = self.info.set(info);
    }

    pub fn info(&self) -> Option<&crate::quality::StreamInfo> {
        self.info.get()
    }

    /// A buffer that already holds the whole file (a downloaded song).
    pub fn from_bytes(data: Vec<u8>, duration_ms: u64, loudness_db: Option<f32>) -> Arc<Self> {
        let total = data.len() as u64;
        let data = Bytes::from(data);
        // A saved song is AAC in an .m4a, MP3, or Opus: an .opus (Ogg), or WebM as YouTube
        // sent it. The decoder tells MP3 from AAC by the file's start.
        // (An Ogg may hold FLAC instead, saved from one of the user's sources.)
        let opus = opus_container(&data);
        let shared = Self::new(total, duration_ms, loudness_db, opus, false);
        let n = shared.inner.lock().unwrap().blocks.len();
        let blocks: Vec<Option<Bytes>> = (0..n).map(|i| Some(data.slice(block_start(i) as usize..block_start(i + 1).min(total) as usize))).collect();
        {
            let mut inner = shared.inner.lock().unwrap();
            inner.blocks = blocks;
            inner.windowed = false;
            inner.ever = vec![true; n];
            inner.fetched = n;
        }
        shared.done.send_replace(true);
        shared
    }

    /// The whole file, once every block has arrived (a download nobody's reading).
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let inner = self.inner.lock().unwrap();
        let mut out = Vec::with_capacity(self.total as usize);
        for b in &inner.blocks {
            out.extend_from_slice(b.as_ref()?);
        }
        Some(out)
    }

    /// Every block is in memory: readers never wait and the buffer can be replayed.
    pub fn is_complete(&self) -> bool {
        self.inner.lock().unwrap().blocks.iter().all(Option::is_some)
    }

    /// How much of the song's start is in memory, unbroken: reading that far won't wait
    /// on the download. (Estimated from its bytes, outside HLS.)
    pub fn head_in_memory(&self) -> Duration {
        let inner = self.inner.lock().unwrap();
        let n = inner.blocks.iter().take_while(|b| b.is_some()).count();
        let secs = match &self.segments {
            _ if n == inner.blocks.len() => self.length_ms() as f64 / 1000.0,
            Some(starts) => starts.get(n).copied().unwrap_or(0.0),
            None => block_start(n) as f64 / self.total.max(1) as f64 * self.length_ms() as f64 / 1000.0,
        };
        Duration::from_secs_f64(secs.max(0.0))
    }

    /// How much of the song from `at` on is in memory, unbroken, as `head_in_memory` has it
    /// from the start. `at` is where the last reader to read was placed: in a file, that
    /// says which block it's in.
    pub fn in_memory_from(&self, at: Duration) -> Duration {
        let inner = self.inner.lock().unwrap();
        let first = match &self.segments {
            Some(starts) => starts.partition_point(|&s| s <= at.as_secs_f64()).saturating_sub(1),
            None => inner.want,
        };
        let n = inner.blocks.iter().skip(first).take_while(|b| b.is_some()).count();
        let (length, end) = (Duration::from_millis(self.length_ms()), first + n);
        if n == 0 {
            return Duration::ZERO;
        }
        if end >= inner.blocks.len() {
            return length.saturating_sub(at);
        }
        match &self.segments {
            Some(starts) => Duration::from_secs_f64((starts[end] - at.as_secs_f64()).max(0.0)),
            // Less the block it's in, which it may be at the end of.
            None => length.mul_f64((block_start(end) - block_start(first + 1)) as f64 / self.total.max(1) as f64),
        }
    }

    /// Wait up to `max_wait` for the first `HEAD_BLOCKS` (~320 KB / ~10 s at 256 kbps, or
    /// two HLS segments) to land in memory, so a staged gapless track doesn't stall the
    /// audio callback on the network right after handoff.
    pub fn warm_head(&self, max_wait: Duration) {
        let deadline = std::time::Instant::now() + max_wait;
        let mut inner = self.inner.lock().unwrap();
        let need = HEAD_BLOCKS.min(inner.blocks.len());
        while !inner.cancelled && inner.error.is_none() && (0..need).any(|i| inner.blocks[i].is_none()) {
            let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) else {
                break;
            };
            let (guard, res) = self.ready.wait_timeout(inner, left).unwrap();
            inner = guard;
            if res.timed_out() {
                break;
            }
        }
    }

    /// Wait until the download stops, however it ends.
    pub async fn finished(&self) {
        let _ = self.done.subscribe().wait_for(|d| *d).await;
    }

    /// Why the download stopped early, if it failed.
    pub fn error(&self) -> Option<String> {
        self.inner.lock().unwrap().error.clone()
    }

    /// The download failed on an HTTP 403, whether or not fresh URLs were refused too.
    #[cfg(test)]
    pub fn refused(&self) -> bool {
        self.inner.lock().unwrap().refused
    }

    /// Runs `f` when the download fails on HTTP 403s that fresh URLs didn't get past, as
    /// it fails: before a reader hears of it. One that `gives_way` tells of any failure,
    /// and `f` hears whether it was that.
    pub fn on_refused(&self, f: impl FnOnce(bool) + Send + 'static) {
        *self.on_refused.lock().unwrap() = Some(Box::new(f));
    }

    /// Runs `f` when the download fails, as it fails: before a reader hears of it.
    pub fn on_failed(&self, f: impl FnOnce() + Send + 'static) {
        *self.on_failed.lock().unwrap() = Some(Box::new(f));
    }

    /// `on_refused` was told: this download's refusal is on record.
    pub fn refusal_told(&self) -> bool {
        self.refusal_told.load(std::sync::atomic::Ordering::Acquire)
    }

    pub fn mark_after_bot_check(&self) {
        self.inner.lock().unwrap().after_bot_check = true;
    }

    pub fn failure(&self) -> Option<DownloadFailure> {
        let inner = self.inner.lock().unwrap();
        Some(DownloadFailure {
            reason: inner.error.as_ref()?.clone(),
            offer_backup: inner.after_bot_check && inner.refused,
        })
    }

    /// A block a reader may need now is still to come (a windowed file counts only its
    /// window): downloads in the background make way for it.
    pub fn filling(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        !inner.cancelled && inner.error.is_none() && (0..inner.limit).any(|i| inner.blocks[i].is_none() && inner.in_window(i))
    }

    /// Stopped with `cancel`: skipped, or a prefetch that was superseded.
    pub fn cancelled(&self) -> bool {
        self.inner.lock().unwrap().cancelled
    }

    /// Stop downloading (e.g. a prefetch that was superseded).
    pub fn cancel(&self) {
        self.inner.lock().unwrap().cancelled = true;
        if let Some(live) = &self.live {
            live.cancel();
        }
        self.ready.notify_all();
        self.changed.notify_waiters();
    }

    /// Interrupt all the workers, including requests and retries already in progress.
    async fn stopped(&self) {
        loop {
            // Register before checking, so a stop between the check and await is seen.
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            {
                let inner = self.inner.lock().unwrap();
                if inner.cancelled || inner.error.is_some() {
                    return;
                }
            }
            changed.await;
        }
    }

    /// The next block to fetch. A source's DASH stream gets its first segment alone, with all
    /// the bandwidth there is, until that has come (`put`): whether it plays from there is
    /// told by that one (`look`), in the time there is for it, and one in hi-res is large.
    fn claim(&self) -> Claim {
        let mut inner = self.inner.lock().unwrap();
        if inner.cancelled || inner.error.is_some() {
            return Claim::Done;
        }
        let n = inner.blocks.len();
        let start = inner.want.min(n.saturating_sub(1));
        let mut missing = false;
        let first_alone = self.fragments.is_some() && !inner.ever[0];
        for i in (start..n).chain(0..start) {
            if inner.blocks[i].is_some() || inner.in_flight[i] {
                continue;
            }
            missing = true;
            if first_alone && i > 0 {
                continue;
            }
            if (i < inner.limit || inner.peeked.contains(&i)) && inner.in_window(i) {
                inner.in_flight[i] = true;
                return Claim::Block(i);
            }
        }
        // A windowed file may need dropped blocks again while it's being read.
        if missing || (inner.windowed && inner.readers > 0) { Claim::Wait } else { Claim::Done }
    }

    /// Segment `idx` of a source's DASH stream, of `size` bytes, is about to be put here. What
    /// they come to is only known as they come: past `SOURCE_MAX` in all is an error, as a
    /// file that large is, and once they'd be more than is kept whole of a file (as many as
    /// there are, of the largest so far), only those near a reader are kept.
    fn take_in(&self, idx: usize, size: usize) -> anyhow::Result<()> {
        let mut inner = self.inner.lock().unwrap();
        if !inner.ever[idx] {
            inner.came += size as u64;
        }
        anyhow::ensure!(inner.came <= SOURCE_MAX, "the source's audio is too large (over {} MB)", SOURCE_MAX / (1024 * 1024));
        inner.largest = inner.largest.max(size as u64);
        let fit = (WINDOWED_FROM / inner.largest.max(1)) as usize;
        if inner.blocks.len() > fit {
            inner.windowed = true;
            inner.ahead = (fit * 5 / 6).clamp(2, AHEAD);
            inner.behind = (fit / 6).clamp(1, BEHIND);
        }
        Ok(())
    }

    fn put(&self, idx: usize, data: Bytes) {
        let mut inner = self.inner.lock().unwrap();
        if idx == 0 && self.fragments.is_some() && !inner.ever[0] {
            // The workers that waited for it (`claim`) see to the others now.
            self.changed.notify_waiters();
        }
        inner.blocks[idx] = Some(data);
        inner.in_flight[idx] = false;
        if !std::mem::replace(&mut inner.ever[idx], true) {
            inner.fetched += 1;
            if inner.fetched == inner.blocks.len() {
                self.done.send_replace(true);
            }
        }
        if inner.windowed && !inner.wants.is_empty() {
            // The first stays: a seek's new decoder opens on it, and shouldn't have to fetch it
            // again. (Not a source's DASH: its segments can be large.)
            for i in usize::from(self.fragments.is_none())..inner.blocks.len() {
                if inner.blocks[i].is_some() && !inner.in_window(i) {
                    inner.blocks[i] = None;
                }
            }
        }
        self.ready.notify_all();
    }

    /// Lock-free flag that flips to true if this download fails partway through.
    pub fn failed_flag(&self) -> Arc<std::sync::atomic::AtomicBool> {
        self.failed.clone()
    }

    /// `for_good`: refused on every fresh URL too, which `on_refused` hears of.
    fn fail(&self, err: String, refused: bool, for_good: bool) {
        log::error!("download failed: {err}");
        // Told first, and any other worker's failure waits for it: the song may be reopened
        // as soon as its reader hears.
        let mut hook = self.on_refused.lock().unwrap();
        if (for_good || self.gives_way.load(std::sync::atomic::Ordering::Acquire)) && let Some(tell) = hook.take() {
            tell(for_good);
            self.refusal_told.store(true, std::sync::atomic::Ordering::Release);
        }
        drop(hook);
        let mut hook = self.on_failed.lock().unwrap();
        if let Some(tell) = hook.take() {
            tell();
        }
        drop(hook);
        FAIL_FROM.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
        self.failed.store(true, std::sync::atomic::Ordering::Release);
        let mut inner = self.inner.lock().unwrap();
        inner.error = Some(err);
        inner.refused = refused;
        drop(inner);
        self.ready.notify_all();
        self.changed.notify_waiters();
    }

    /// How much of the file is in memory, for other modules' tests.
    #[cfg(test)]
    pub fn held_bytes(&self) -> u64 {
        self.inner.lock().unwrap().blocks.iter().flatten().map(|b| b.len() as u64).sum()
    }

    /// `put`, for other modules' tests.
    #[cfg(test)]
    pub fn put_for_test(&self, idx: usize, data: Bytes) {
        self.put(idx, data);
    }

    /// `data`, the whole file, in the blocks it comes in, for other modules' tests.
    #[cfg(test)]
    pub fn split_for_test(&self, data: &[u8]) -> Vec<Bytes> {
        let n = self.inner.lock().unwrap().blocks.len();
        (0..n).map(|i| Bytes::copy_from_slice(&data[block_start(i) as usize..(block_start(i + 1) as usize).min(data.len())])).collect()
    }

    /// `fail`, for other modules' tests.
    #[cfg(test)]
    pub fn fail_for_test(&self, err: &str, refused: bool, for_good: bool) {
        self.fail(err.into(), refused, for_good);
    }

    fn range(&self, idx: usize) -> (u64, u64) {
        (block_start(idx), block_start(idx + 1).min(self.total) - 1)
    }
}

/// The current URLs plus how many times they have been replaced.
struct UrlSlot {
    url: tokio::sync::Mutex<(Media, u32)>,
    refresh: Option<Refresh>,
    /// Segments the buffer has: fresh ones must be the same.
    segments: Option<usize>,
    /// How many times it may be replaced.
    most: u32,
}

impl UrlSlot {
    /// Replace the URL if `seen` is still current; returns false when out of refreshes.
    async fn renew(&self, seen: u32) -> bool {
        let mut slot = self.url.lock().await;
        if slot.1 != seen {
            return true; // another worker already refreshed it
        }
        let Some(refresh) = self.refresh.as_ref() else { return false };
        if slot.1 >= self.most {
            log::warn!("stream URL still refused after {} refresh(es)", self.most);
            return false;
        }
        match refresh().await {
            // The buffer is laid out for the stream it started with.
            Ok(Media::Segments(urls) | Media::TransportStream(urls) | Media::Fragments { urls, .. }) if Some(urls.len()) != self.segments => {
                log::warn!("stream URL refresh: {} segments for a buffer of {:?}", urls.len(), self.segments);
                false
            }
            Ok(media) if std::mem::discriminant(&media) != std::mem::discriminant(&slot.0) => {
                log::warn!("stream URL refresh: the media type changed");
                false
            }
            Ok(media) => {
                log::info!("stream URL refreshed after 403");
                *slot = (media, slot.1 + 1);
                true
            }
            Err(e) => {
                log::warn!("stream URL refresh failed: {e:#}");
                false
            }
        }
    }

    /// Moves a stream that `tried_host` couldn't be reached on, or that sent nothing from
    /// there, to the other host its URLs name (`second_host`): a file's URL, or all of an
    /// HLS stream's segments. True when it's on another host now, by this or another
    /// worker's doing; false when there's none left to try.
    async fn fall_back(&self, tried_host: &str) -> bool {
        let mut slot = self.url.lock().await;
        let urls: &mut [String] = match &mut slot.0 {
            Media::File(url) => std::slice::from_mut(url),
            Media::Segments(urls) | Media::TransportStream(urls) => urls,
            Media::Feed(_) | Media::Source { .. } | Media::Fragments { .. } | Media::LiveHls(_) => return false,
        };
        if !urls.iter().any(|u| host_of(u) == Some(tried_host)) {
            return true;
        }
        // All of them or none: segments on two hosts would be two streams to keep track of.
        let Some(next) = urls.iter().map(|u| second_host(u)).collect::<Option<Vec<String>>>() else { return false };
        log::warn!("stream host unreachable or not answering, trying the other one YouTube named");
        urls.clone_from_slice(&next);
        true
    }
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    rest.split(['/', ':', '?']).next()
}

/// The same googlevideo URL on the second host YouTube names for it (#342), as its web
/// player falls back to: `mn` lists the server cluster of the host the URL is on and a
/// second one, `fvip` which server of that second one ("rr{fvip}---{mn[1]}"). `None` for
/// any other URL, and for one already there.
pub(crate) fn second_host(url: &str) -> Option<String> {
    let host = host_of(url)?;
    if !host.ends_with(".googlevideo.com") {
        return None;
    }
    // In the query ("&mn=…"), or in the path as HLS segments have them ("/mn/…/").
    let param = |name: &str| {
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).or_else(|| {
            let mut parts = path.split('/');
            parts.find(|p| *p == name)?;
            parts.next()
        })
    };
    // Commas come percent-encoded too ("sn-a%2Csn-b").
    let mn = param("mn")?.replace("%2C", ",").replace("%2c", ",");
    let cluster = mn.split(',').nth(1)?;
    let server = param("fvip")?;
    let fits = |s: &str, ok: fn(char) -> bool| !s.is_empty() && s.chars().all(ok);
    if !cluster.starts_with("sn-") || !fits(cluster, |c| c.is_ascii_alphanumeric() || c == '-') || !fits(server, |c| c.is_ascii_digit()) {
        return None;
    }
    let next = format!("rr{server}---{cluster}.googlevideo.com");
    (next != host).then(|| url.replacen(&format!("//{host}"), &format!("//{next}"), 1))
}

/// A host that can't be reached, or that took the request and sent nothing for `STALL`
/// (a broken cache, a blackholed address): the second host is worth a try at once.
fn unresponsive(e: &anyhow::Error) -> bool {
    e.is::<Stalled>() || e.downcast_ref::<reqwest::Error>().is_some_and(reqwest::Error::is_connect)
}

/// Nothing came for this long (`STALL`, or `SOURCE_STALL` from one of the user's sources).
#[derive(Debug)]
struct Stalled(Duration);

impl std::fmt::Display for Stalled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "no data for {} s", self.0.as_secs())
    }
}

impl std::error::Error for Stalled {}

/// The buffer a background download makes way for (the playing song's), if any.
pub type Ahead = Arc<dyn Fn() -> Option<Arc<Shared>> + Send + Sync>;

/// Download into `shared` with parallel range requests; returns when complete,
/// failed, or every reader was dropped.
pub async fn download(http: reqwest::Client, media: Media, ua: String, shared: Arc<Shared>, refresh: Option<Refresh>) {
    download_behind(http, media, ua, shared, refresh, None).await;
}

/// `download`, but before each block it waits while `ahead`'s buffer still has blocks
/// to come that a reader may need: the playing song gets the bandwidth first.
pub async fn download_behind(http: reqwest::Client, media: Media, ua: String, shared: Arc<Shared>, refresh: Option<Refresh>, ahead: Option<Ahead>) {
    run(Some(http), media, ua, shared, refresh, ahead).await;
}

/// `download`, for a file of one of the user's own sources: every request for it goes
/// through `sources::get`, so no client of the app's, and nothing it sends YouTube, is
/// part of it.
pub async fn download_source(url: String, local: bool, shared: Arc<Shared>, refresh: Option<Refresh>) {
    run(None, Media::Source { url, local }, String::new(), shared, refresh, None).await;
}

/// `download_source`, for the segments of a DASH stream.
pub async fn download_fragments(urls: Vec<String>, local: bool, shared: Arc<Shared>, refresh: Option<Refresh>) {
    run(None, Media::Fragments { urls, local }, String::new(), shared, refresh, None).await;
}

/// `http`: the client the stream's URLs were resolved with (none for a source's audio).
async fn run(http: Option<reqwest::Client>, media: Media, ua: String, shared: Arc<Shared>, refresh: Option<Refresh>, ahead: Option<Ahead>) {
    if let Media::LiveHls(live_hls) = media {
        if let (Some(http), Some(live)) = (http, shared.live.clone()) {
            run_live_hls(http, *live_hls, ua, shared, live, refresh).await;
        }
        return;
    }
    let segments = shared.segments.as_ref().map(|s| s.len());
    let transport_stream = matches!(&media, Media::TransportStream(_));
    // YouTube sometimes ends a Safari playlist with an empty segment shorter
    // than one AAC frame (e.g. 2 ms).
    let short_tail = transport_stream && shared.segments.as_ref().and_then(|starts| starts.last())
        .is_some_and(|&start| (shared.duration_ms as f64 - start * 1000.0) < 10.0);
    // A source's file that stops for good is one the song isn't opened from again for a
    // while (`on_refused`), whatever stopped it: YouTube has the song too.
    let own = matches!(&media, Media::Source { .. } | Media::Fragments { .. });
    let retries = if own { SOURCE_RETRIES } else { RETRIES };
    let gives_way = shared.gives_way.load(std::sync::atomic::Ordering::Acquire);
    let most = if gives_way {
        1
    } else if shared.visionos_file() {
        VISIONOS_REFRESHES
    } else {
        MAX_REFRESHES
    };
    let slot = Arc::new(UrlSlot { url: tokio::sync::Mutex::new((media, 0)), refresh, segments, most });
    let mut set = tokio::task::JoinSet::new();
    for _ in 0..WORKERS {
        let (http, ua, shared, slot, ahead) = (http.clone(), ua.clone(), shared.clone(), slot.clone(), ahead.clone());
        set.spawn(async move {
            loop {
                if let Some(ahead) = &ahead {
                    while ahead().is_some_and(|s| !Arc::ptr_eq(&s, &shared) && s.filling()) {
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }
                }
                // Registered before claiming, so a change in between isn't missed.
                let changed = shared.changed.notified();
                tokio::pin!(changed);
                changed.as_mut().enable();
                let idx = match shared.claim() {
                    Claim::Block(idx) => idx,
                    Claim::Wait => {
                        changed.await;
                        continue;
                    }
                    Claim::Done => break,
                };
                let (a, b) = if segments.is_none() { shared.range(idx) } else { (0, 0) };
                let what = if segments.is_some() { format!("segment {idx}") } else { format!("range {a}-{b}") };
                let mut attempt = 0;
                loop {
                    let (url, range, version, local) = {
                        let slot = slot.url.lock().await;
                        match &slot.0 {
                            Media::File(url) => (format!("{url}&range={a}-{b}"), Range::Param(a, b), slot.1, None),
                            Media::Feed(url) => (url.clone(), Range::Header(a, b), slot.1, None),
                            Media::Source { url, local } => (url.clone(), Range::Header(a, b), slot.1, Some(*local)),
                            Media::Segments(urls) | Media::TransportStream(urls) => (urls[idx].clone(), Range::Whole, slot.1, None),
                            Media::LiveHls(_) => unreachable!("live HLS uses run_live_hls"),
                            Media::Fragments { urls, local } => (urls[idx].clone(), Range::Whole, slot.1, Some(*local)),
                        }
                    };
                    let res = if idx >= FAIL_FROM.load(std::sync::atomic::Ordering::Relaxed) {
                        Err(anyhow::anyhow!("simulated network failure"))
                    } else if segments.is_none() && idx >= REFUSE_FROM.load(std::sync::atomic::Ordering::Relaxed) {
                        Err(anyhow::Error::new(SimulatedRefusal))
                    } else if let (Some(local), Some(track)) = (local, &shared.fragments) {
                        fetch_fragment(&url, local, idx, track, &shared).await
                    } else if let Some(local) = local {
                        fetch_source(&url, local, a, b, shared.total).await
                    } else {
                        // A refreshed URL is tied to the address that resolved it, which is the
                        // current shared client's (a proxy may have switched exits since).
                        let client = http.clone().filter(|_| version == 0).unwrap_or_else(crate::proxy::http);
                        fetch(&client, &url, &ua, range).await.and_then(|data| {
                            let empty_tail = short_tail && Some(idx + 1) == segments && data.is_empty();
                            if transport_stream && !empty_tail {
                                crate::hls::unpack_audio(&data)
                            } else {
                                Ok(data)
                            }
                        })
                    };
                    match res {
                        Ok(data) => {
                            shared.put(idx, data);
                            break;
                        }
                        Err(e) if is_forbidden(&e) && slot.renew(version).await => {}
                        // A host that can't be reached (one blocked by name) or that sends
                        // nothing (a broken ISP cache) won't do better on a retry: its URL's
                        // second host, at once.
                        Err(e) if unresponsive(&e) && slot.fall_back(host_of(&url).unwrap_or_default()).await => {
                            log::warn!("{what}: {e:#}");
                        }
                        // Told no, one that gives way soon does. A lost connection is waited
                        // out as ever: the source behind it needs that too.
                        Err(e) if attempt < if gives_way && answered(&e) { SOURCE_RETRIES } else { retries } && !is_forbidden(&e) => {
                            attempt += 1;
                            log::warn!("{what}: {e:#} (retry {attempt})");
                            tokio::time::sleep(Duration::from_millis(400 * (attempt * attempt) as u64)).await;
                        }
                        Err(e) => {
                            // How many fresh URLs were tried tells a URL that keeps being
                            // refused (the player's URLs, the address) from a one-off.
                            let refreshed = slot.url.lock().await.1;
                            let refused = is_forbidden(&e);
                            let tail = if refused { format!(" after {refreshed} URL refresh(es)") } else { String::new() };
                            // One of the user's sources whose server wasn't reached is left out
                            // altogether for a while (`Shared::unreached`), said before the
                            // failure is.
                            if own && unreached(&e) {
                                shared.unreached.store(true, std::sync::atomic::Ordering::Release);
                            }
                            // Only a source whose every fresh URL was refused too goes on record:
                            // a refresh that failed or came back different says nothing of it.
                            shared.fail(format!("{what}: {e:#}{tail}"), refused, own || (refused && refreshed >= most));
                            return;
                        }
                    }
                }
            }
        });
    }
    let stopped = shared.stopped();
    tokio::pin!(stopped);
    loop {
        tokio::select! {
            _ = &mut stopped => {
                // Waiting for the workers to finish by themselves can keep a skipped
                // song alive indefinitely (a server trickling data, a URL refresh).
                // Drain them before reporting completion, releasing their buffers too.
                set.shutdown().await;
                break;
            }
            next = set.join_next() => {
                if next.is_none() {
                    break;
                }
            }
        }
    }
    shared.done.send_replace(true);
}

/// Polls a live HLS media playlist and pushes newly appearing segments into `live`.
async fn run_live_hls(
    mut http: reqwest::Client,
    live_hls: LiveHls,
    ua: String,
    shared: Arc<Shared>,
    live: Arc<LiveBuffer>,
    refresh: Option<Refresh>,
) {
    let LiveHls { mut media_url, media_sequence, mut target_duration_s, initial_segments, mut transport_stream } = live_hls;
    let fetch_seg = |client: reqwest::Client, url: String, ua: String, ts: bool| async move {
        let data = fetch(&client, &url, &ua, Range::Whole).await?;
        if ts { crate::hls::unpack_audio_with_pts(&data) } else { Ok((data, None)) }
    };
    let mut next_seq = media_sequence;
    for url in initial_segments {
        let res = tokio::select! {
            _ = shared.stopped() => break,
            r = fetch_seg(http.clone(), url, ua.clone(), transport_stream) => r,
        };
        match res {
            Ok((data, pts)) => {
                live.push_segment(next_seq, data, pts);
                next_seq += 1;
            }
            // Asked for again below.
            Err(e) => {
                log::warn!("live HLS segment {next_seq} failed ({e:#}); retrying on next poll");
                break;
            }
        }
    }
    let mut consecutive_playlist_failures = 0u32;
    let mut consecutive_seg_failures = 0u32;
    let mut listed_new = std::time::Instant::now();
    'poll: loop {
        let poll = Duration::from_secs_f64((target_duration_s * 0.5).clamp(1.5, 5.0));
        tokio::select! {
            _ = shared.stopped() => {
                live.cancel();
                break;
            }
            _ = tokio::time::sleep(poll) => {}
        }
        // Paused: it goes on from here, or from the oldest the playlist still has by then.
        if live.full() {
            listed_new = std::time::Instant::now();
            continue;
        }
        let text = tokio::select! {
            _ = shared.stopped() => {
                live.cancel();
                break;
            }
            r = async {
                http.get(&media_url)
                    .header("User-Agent", &ua)
                    .timeout(Duration::from_secs(8))
                    .send()
                    .await
                    .and_then(reqwest::Response::error_for_status)
                    .map_err(reqwest::Error::without_url)?
                    .text()
                    .await
                    .map_err(reqwest::Error::without_url)
            } => r,
        };
        let playlist = text.map_err(anyhow::Error::from).and_then(|text| {
            let playlist = crate::innertube::hls_playlist(&text);
            let len = playlist.segments.len() as u64;
            next_seq = resumes_at(next_seq, playlist.media_sequence, len);
            if playlist.ended || (len > 0 && playlist.media_sequence + len > next_seq) {
                listed_new = std::time::Instant::now();
            }
            anyhow::ensure!(listed_new.elapsed() < LIVE_QUIET, "nothing new for {} s", listed_new.elapsed().as_secs());
            Ok(playlist)
        });
        let playlist = match playlist {
            Ok(p) => {
                consecutive_playlist_failures = 0;
                p
            }
            Err(e) => {
                consecutive_playlist_failures += 1;
                // Only what comes after a refresh says whether it helped.
                if (2..4).contains(&consecutive_playlist_failures)
                    && let Some(refresher) = &refresh
                {
                    let refreshed = tokio::select! {
                        _ = shared.stopped() => {
                            live.cancel();
                            break 'poll;
                        }
                        r = refresher() => r,
                    };
                    match refreshed {
                        Ok(Media::LiveHls(fresh)) => {
                            media_url = fresh.media_url;
                            target_duration_s = fresh.target_duration_s;
                            transport_stream = fresh.transport_stream;
                            http = crate::proxy::http();
                            continue;
                        }
                        // It's a recording by now: the broadcast is over.
                        Ok(_) => {
                            live.finish();
                            break;
                        }
                        Err(_) => {}
                    }
                }
                if consecutive_playlist_failures >= 4 {
                    let msg = format!("live HLS playlist failed: {e:#}");
                    // The reader last: it asks `shared` why as soon as it hears.
                    shared.fail(msg.clone(), false, false);
                    live.fail(msg);
                    break;
                }
                continue;
            }
        };
        target_duration_s = playlist.target_duration_s;
        let mut caught_up = true;
        for (i, (_, url)) in playlist.segments.into_iter().enumerate() {
            let seq = playlist.media_sequence + i as u64;
            if seq < next_seq {
                continue;
            }
            if live.full() {
                caught_up = false;
                break;
            }
            let res = tokio::select! {
                _ = shared.stopped() => {
                    live.cancel();
                    shared.done.send_replace(true);
                    return;
                }
                r = fetch_seg(http.clone(), url.clone(), ua.clone(), transport_stream) => r,
            };
            match res {
                Ok((data, pts)) => {
                    consecutive_seg_failures = 0;
                    live.push_segment(seq, data, pts);
                    next_seq = seq + 1;
                }
                Err(e) => {
                    caught_up = false;
                    consecutive_seg_failures += 1;
                    log::warn!("live HLS segment {seq} failed ({e:#}); retrying on next poll");
                    if (3..6).contains(&consecutive_seg_failures)
                        && let Some(refresher) = &refresh
                    {
                        let refreshed = tokio::select! {
                            _ = shared.stopped() => {
                                live.cancel();
                                break 'poll;
                            }
                            r = refresher() => r,
                        };
                        match refreshed {
                            Ok(Media::LiveHls(fresh)) => {
                                media_url = fresh.media_url;
                                target_duration_s = fresh.target_duration_s;
                                transport_stream = fresh.transport_stream;
                                http = crate::proxy::http();
                                break;
                            }
                            // It's a recording by now: the broadcast is over.
                            Ok(_) => {
                                live.finish();
                                break 'poll;
                            }
                            Err(_) => {}
                        }
                    }
                    if consecutive_seg_failures >= 6 {
                        let msg = format!("live HLS segment failed: {e:#}");
                        shared.fail(msg.clone(), false, false);
                        live.fail(msg);
                        break 'poll;
                    }
                    break;
                }
            }
        }
        if playlist.ended && caught_up {
            live.finish();
            break;
        }
    }
    shared.done.send_replace(true);
}

/// The segment to go on from, `next` so far, where a live playlist now lists `len` from
/// `first`. A broadcast that restarts counts from the beginning again: its last few then.
pub(crate) fn resumes_at(next: u64, first: u64, len: u64) -> u64 {
    let end = first + len;
    // One that's only a little behind is an older copy of the same playlist, and one
    // without any says nothing.
    if len > 0 && end + MAX_LIVE_SEGMENTS as u64 <= next { end - len.min(3) } else { next }
}

/// A server's answer (a 404, a 503), rather than none.
fn answered(e: &anyhow::Error) -> bool {
    e.downcast_ref::<reqwest::Error>().is_some_and(|e| e.status().is_some())
}

pub(crate) fn is_forbidden(e: &anyhow::Error) -> bool {
    e.is::<SimulatedRefusal>()
        || e.is::<RanOut>()
        || e.downcast_ref::<reqwest::Error>()
            .and_then(reqwest::Error::status)
            .is_some_and(|s| s == reqwest::StatusCode::FORBIDDEN)
}

/// `YTM_STREAM_REFUSE`'s answer: what googlevideo says to a range it won't serve.
#[derive(Debug)]
struct SimulatedRefusal;

impl std::fmt::Display for SimulatedRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("HTTP status client error (403 Forbidden) (simulated)")
    }
}

impl std::error::Error for SimulatedRefusal {}

/// Dev hook: YTM_STREAM_FAIL=<block> makes the first download fail from that block on,
/// as if the connection died mid-song; later downloads work.
static FAIL_FROM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

/// Dev hook: YTM_STREAM_REFUSE=<block> answers every file stream's ranges from that
/// block on with HTTP 403, fresh URLs too, as YouTube does past 1 MiB (in block 4) for the
/// visionOS player's URLs with some visitor IDs. HLS segments get through.
static REFUSE_FROM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

pub fn init_dev_hooks() {
    if let Some(b) = std::env::var("YTM_STREAM_FAIL").ok().and_then(|v| v.parse().ok()) {
        FAIL_FROM.store(b, std::sync::atomic::Ordering::Relaxed);
    }
    if let Some(b) = std::env::var("YTM_STREAM_REFUSE").ok().and_then(|v| v.parse().ok()) {
        REFUSE_FROM.store(b, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The bytes `a`-`b` a request asks for, and how.
#[derive(Clone, Copy)]
enum Range {
    /// googlevideo's `&range=a-b`, already in the URL.
    Param(u64, u64),
    /// An HTTP `Range` header, which the server must honor (206).
    Header(u64, u64),
    /// A whole segment, its length unknown.
    Whole,
}

/// A range comes back with exactly its length; a segment's isn't known.
async fn fetch(http: &reqwest::Client, url: &str, ua: &str, range: Range) -> anyhow::Result<Bytes> {
    let stalled = || anyhow::Error::new(Stalled(STALL));
    let mut req = http.get(url).header("User-Agent", ua);
    if let Range::Header(a, b) = range {
        req = req.header("Range", format!("bytes={a}-{b}"));
    }
    // Errors leave the URL out: it carries the client's IP address and signatures (logs).
    let mut resp = tokio::time::timeout(STALL, req.send())
        .await
        .map_err(|_| stalled())?
        .and_then(reqwest::Response::error_for_status)
        .map_err(reqwest::Error::without_url)?;
    if matches!(range, Range::Header(..)) {
        anyhow::ensure!(resp.status() == reqwest::StatusCode::PARTIAL_CONTENT, "the server sent the whole file, not a range");
    }
    let expect = match range {
        Range::Param(a, b) | Range::Header(a, b) => Some(b - a + 1),
        Range::Whole => None,
    };
    let mut buf = bytes::BytesMut::with_capacity(expect.or(resp.content_length()).unwrap_or(0) as usize);
    while let Some(chunk) = tokio::time::timeout(STALL, resp.chunk()).await.map_err(|_| stalled())?.map_err(reqwest::Error::without_url)? {
        buf.extend_from_slice(&chunk);
    }
    if let Some(expect) = expect {
        anyhow::ensure!(buf.len() as u64 == expect, "short read: {} of {expect} bytes", buf.len());
    }
    Ok(buf.freeze())
}

/// A source's address that doesn't answer for its file any more (it ran out, mostly):
/// a fresh one is asked for, as after YouTube's 403.
#[derive(Debug)]
struct RanOut(reqwest::StatusCode);

impl std::fmt::Display for RanOut {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "HTTP {}", self.0.as_u16())
    }
}

impl std::error::Error for RanOut {}

fn ran_out(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 401 | 403 | 404 | 410)
}

/// Whether a source's file failed at the connection (its server wasn't reached, sent
/// nothing, or was cut off), as against by what the server answered for this file.
pub fn unreached(e: &anyhow::Error) -> bool {
    e.is::<Stalled>() || e.is::<Unreached>() || e.is::<ComeBack>() || crate::sources::unreachable(e) || e.downcast_ref::<reqwest::Error>().is_some_and(|e| e.status().is_none())
}

/// Bytes `a`-`b` of a file of one of the user's sources, through `sources::get`: its
/// rules for where a source may send the app hold for every request, and nothing of
/// YouTube's goes along. Errors leave the address out, which may hold a token.
/// It's bytes `a`-`b` of a file `total` long, as the source said when it was opened, or
/// an error: a server that sends another range, or another file's, would have the wrong
/// bytes played as these.
async fn fetch_source(url: &str, local: bool, a: u64, b: u64, total: u64) -> anyhow::Result<Bytes> {
    let stalled = || anyhow::Error::new(Stalled(SOURCE_STALL));
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(reqwest::header::RANGE, format!("bytes={a}-{b}").parse()?);
    let mut resp = tokio::time::timeout(SOURCE_STALL, crate::sources::get(url, local, headers)).await.map_err(|_| stalled())??;
    let status = resp.status();
    if ran_out(status) {
        return Err(RanOut(status).into());
    }
    anyhow::ensure!(status == reqwest::StatusCode::PARTIAL_CONTENT, "the source answered HTTP {} for a range", status.as_u16());
    anyhow::ensure!(content_range(resp.headers()) == Some((a, b, total)), "the source sent another range than the one asked for");
    let expect = (b - a + 1) as usize;
    anyhow::ensure!(resp.content_length().is_none_or(|n| n <= expect as u64), "the source sent more than the range asked for");
    let mut buf = bytes::BytesMut::with_capacity(expect);
    while let Some(chunk) = tokio::time::timeout(SOURCE_STALL, resp.chunk()).await.map_err(|_| stalled())?.map_err(reqwest::Error::without_url)? {
        anyhow::ensure!(buf.len() + chunk.len() <= expect, "the source sent more than the range asked for");
        buf.extend_from_slice(&chunk);
    }
    anyhow::ensure!(buf.len() == expect, "short read: {} of {expect} bytes", buf.len());
    Ok(buf.freeze())
}

/// All of what one of the user's sources points at at `url`, asked for as `fetch_source`
/// asks, where `most` bytes is all it may be whatever its server says of it; and where it
/// was after redirects.
async fn fetch_whole(url: &str, local: bool, most: usize) -> anyhow::Result<(reqwest::Url, Bytes)> {
    let stalled = || anyhow::Error::new(Stalled(SOURCE_STALL));
    let mut resp = tokio::time::timeout(SOURCE_STALL, crate::sources::get(url, local, reqwest::header::HeaderMap::new())).await.map_err(|_| stalled())??;
    let status = resp.status();
    if ran_out(status) {
        return Err(RanOut(status).into());
    }
    if status != reqwest::StatusCode::OK {
        return Err(NotNow(format!("the source's file wasn't served (HTTP {})", status.as_u16())).into());
    }
    let too_large = || anyhow::anyhow!("the source sent more than a part of a song can be");
    let said = resp.content_length().unwrap_or(0);
    anyhow::ensure!(said <= most as u64, too_large());
    let mut buf = bytes::BytesMut::with_capacity(said as usize);
    while let Some(chunk) = tokio::time::timeout(SOURCE_STALL, resp.chunk()).await.map_err(|_| stalled())?.map_err(reqwest::Error::without_url)? {
        anyhow::ensure!(buf.len() + chunk.len() <= most, too_large());
        buf.extend_from_slice(&chunk);
    }
    Ok((resp.url().clone(), buf.freeze()))
}

/// Segment `idx` of a source's DASH stream, seen to be the track's FLAC: a page that says
/// why it isn't there is an error here, not a hole in the song.
async fn fetch_fragment(url: &str, local: bool, idx: usize, track: &crate::dash::Track, shared: &Shared) -> anyhow::Result<Bytes> {
    let (_, data) = fetch_whole(url, local, FRAGMENT_MAX).await?;
    let fragment = track.fragment(&data)?;
    if idx == 0 {
        track.begins(&fragment);
    }
    shared.take_in(idx, data.len())?;
    Ok(data)
}

/// A DASH stream one of the user's sources pointed at, before any of it is played.
pub struct Dash {
    /// Each segment's address, and its start (s).
    pub urls: Vec<String>,
    pub starts: Vec<f64>,
    /// The init segment as it came, and what it says.
    init: Bytes,
    pub track: Arc<crate::dash::Track>,
    pub length: Duration,
}

impl Dash {
    /// Whether this is the same audio as `other`, cut up the same: what's in the buffer from
    /// the one goes with what's fetched from the other.
    pub fn same(&self, other: &Dash) -> bool {
        self.starts == other.starts && self.length == other.length && self.init == other.init
    }
}

/// `probe_source`, for a DASH manifest: what it lists (`dash::parse`), with the init segment
/// fetched. The manifest, that and every segment are asked for through `sources::get`, and
/// where they may be is seen to here already, so one that leads where it may not is refused
/// before any of it plays.
pub async fn probe_dash(url: &str, local: bool) -> anyhow::Result<Dash> {
    // One that ran out already is no more the file's own doing than any other error.
    let served = |e: anyhow::Error| if e.is::<RanOut>() { NotNow(format!("the source's file wasn't served ({e})")).into() } else { e };
    let (at, xml) = fetch_whole(url, local, crate::sources::BODY_CAP).await.map_err(served)?;
    let xml = std::str::from_utf8(&xml).map_err(|_| anyhow::anyhow!("its manifest can't be read"))?;
    let manifest = crate::dash::parse(xml, &at, &|url| crate::sources::may_fetch(url, local))?;
    let (_, init) = fetch_whole(manifest.init.as_str(), local, INIT_MAX).await.map_err(served)?;
    let track = crate::dash::Track::new(&init)?;
    let length = manifest.length(&track)?;
    let (starts, urls) = manifest.segments.into_iter().unzip();
    Ok(Dash { urls, starts, init, track: Arc::new(track), length })
}

/// Why a file of one of the user's sources couldn't be had just now, though it may be
/// another time: as against a file that's no use whenever it's asked for (it isn't
/// audio, isn't the song, isn't served in ranges).
#[derive(Debug)]
pub struct NotNow(pub String);

impl std::fmt::Display for NotNow {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NotNow {}

/// `NotNow`, because the file's server wasn't reached or went quiet (it didn't open in
/// time, its download stalled): then it's the source that's left out for a while, and
/// not only this song.
#[derive(Debug)]
pub struct Unreached(pub String);

impl std::fmt::Display for Unreached {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unreached {}

/// `Unreached`, by a server that said so itself (HTTP 429, or an error of its own), and
/// perhaps for how long it wants to be left alone.
#[derive(Debug)]
pub struct ComeBack {
    status: u16,
    after: Option<Duration>,
}

impl std::fmt::Display for ComeBack {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "the source's file wasn't served (HTTP {})", self.status)
    }
}

impl std::error::Error for ComeBack {}

/// How long the server a source's file is on asked to be left alone, if `e` is it
/// saying so (`ComeBack`).
pub fn retry_after(e: &anyhow::Error) -> Option<Duration> {
    e.downcast_ref::<ComeBack>()?.after
}

/// How long an answer asks to be left alone for (`Retry-After`), if it says.
pub fn asked_for(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    headers.get(reqwest::header::RETRY_AFTER).and_then(|v| v.to_str().ok()).and_then(|v| retry_after_of(v, std::time::SystemTime::now()))
}

/// What a `Retry-After` header asks for at the time `now`: a number of seconds, or a
/// date (as HTTP writes one: "Wed, 21 Oct 2015 07:28:00 GMT") to wait until. `None`
/// for anything else.
fn retry_after_of(value: &str, now: std::time::SystemTime) -> Option<Duration> {
    let value = value.trim();
    if let Ok(secs) = value.parse::<u64>() {
        return Some(Duration::from_secs(secs));
    }
    let mut parts = value.split_once(", ")?.1.split(' ');
    let (day, month, year, time) = (parts.next()?.parse::<i64>().ok()?, parts.next()?, parts.next()?.parse::<i64>().ok()?, parts.next()?);
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == month)? as i64 + 1;
    let mut clock = time.split(':').map(|n| n.parse::<i64>().ok());
    let (h, m, s) = (clock.next()??, clock.next()??, clock.next()??);
    // A server may write any number there: one no date has isn't reckoned with.
    if !(1..=31).contains(&day) || !(1970..=9999).contains(&year) || [h, m, s].iter().any(|n| !(0..=60).contains(n)) {
        return None;
    }
    // Days since 1970, counting years from March so a leap day is a year's last.
    let (y, m3) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let days = y.div_euclid(400) * 146_097 + (y.rem_euclid(400) * 365 + y.rem_euclid(400) / 4 - y.rem_euclid(400) / 100) + (153 * m3 + 2) / 5 + day - 1 - 719_468;
    let at = u64::try_from(days * 86_400 + h * 3_600 + m * 60 + s).ok()?;
    let now = now.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(Duration::from_secs(at.saturating_sub(now)))
}

/// A file one of the user's sources pointed at, before any of it is played: where it
/// ends up after its redirects (so they aren't followed again for every range), its size
/// and its first bytes. Asked with a small range, which also shows the server serves
/// ranges: one that doesn't is no use here (the song plays from YouTube), since a file
/// read from its start alone can't be seeked in or kept in memory in part. The size is
/// the server's word, and the buffer is laid out by it: none, zero, one that isn't a
/// number that fits, or more than `SOURCE_MAX` is refused.
pub async fn probe_source(url: &str, local: bool) -> anyhow::Result<(String, u64, Bytes)> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(reqwest::header::RANGE, format!("bytes=0-{}", SOURCE_HEAD - 1).parse()?);
    let mut resp = crate::sources::get(url, local, headers).await?;
    let status = resp.status();
    // An error (its server's, an address that ran out) isn't the file's own doing.
    if !status.is_success() {
        return Err(NotNow(format!("the source's file wasn't served (HTTP {})", status.as_u16())).into());
    }
    anyhow::ensure!(status == reqwest::StatusCode::PARTIAL_CONTENT, "the source's file isn't served in ranges (HTTP {})", status.as_u16());
    let (from, to, total) = content_range(resp.headers()).ok_or_else(|| anyhow::anyhow!("the source didn't give the file's size"))?;
    anyhow::ensure!(total >= SOURCE_HEAD as u64, "the source's file is too short to be audio");
    anyhow::ensure!(total <= SOURCE_MAX, "the source's file is too large ({} MB)", total / (1024 * 1024));
    anyhow::ensure!((from, to) == (0, SOURCE_HEAD as u64 - 1), "the source sent another range than the one asked for");
    anyhow::ensure!(resp.content_length().is_none_or(|n| n <= SOURCE_HEAD as u64), "the source sent more than the range asked for");
    let at = resp.url().to_string();
    let mut head = bytes::BytesMut::with_capacity(SOURCE_HEAD);
    while let Some(chunk) = resp.chunk().await.map_err(reqwest::Error::without_url)? {
        anyhow::ensure!(head.len() + chunk.len() <= SOURCE_HEAD, "the source sent more than the range asked for");
        head.extend_from_slice(&chunk);
    }
    anyhow::ensure!(head.len() == SOURCE_HEAD, "the source's file is too short to be audio");
    Ok((at, total, head.freeze()))
}

/// What a `Content-Range` header says was sent: `bytes a-b/total`, as three numbers.
/// `None` for anything else, a total that isn't known ("*") too, or a range that
/// doesn't lie within the file.
fn content_range(headers: &reqwest::header::HeaderMap) -> Option<(u64, u64, u64)> {
    parse_content_range(headers.get(reqwest::header::CONTENT_RANGE)?.to_str().ok()?)
}

fn parse_content_range(value: &str) -> Option<(u64, u64, u64)> {
    // The unit's name is any case (RFC 9110).
    let value = value.trim();
    value.get(..6).filter(|unit| unit.eq_ignore_ascii_case("bytes "))?;
    let (range, total) = value[6..].split_once('/')?;
    let (a, b) = range.split_once('-')?;
    let number = |n: &str| n.trim().parse::<u64>().ok();
    let (a, b, total) = (number(a)?, number(b)?, number(total)?);
    (a <= b && b < total).then_some((a, b, total))
}

/// Whether a file starting with `head` is Opus as this app plays it: in WebM (where what
/// it holds isn't told this early: one that isn't Opus doesn't open), or in an Ogg whose
/// first packet says so. An Ogg holding something else (FLAC) is for the decoder to tell.
pub fn opus_container(head: &[u8]) -> bool {
    if head.starts_with(b"OggS") {
        return head.get(26).and_then(|&n| head.get(27 + n as usize..)).is_some_and(|packet| packet.starts_with(b"OpusHead"));
    }
    head.starts_with(&[0x1a, 0x45, 0xdf, 0xa3])
}

/// Where a podcast feed's file ends up after its redirects (trackers, mostly), and its
/// size: asked with a one-byte range, which also shows the server serves ranges.
pub async fn probe_feed(http: &reqwest::Client, url: &str, ua: &str) -> anyhow::Result<(String, u64)> {
    let resp = tokio::time::timeout(STALL, http.get(url).header("User-Agent", ua).header("Range", "bytes=0-0").send())
        .await
        .map_err(|_| anyhow::anyhow!("the podcast's server didn't answer"))?
        .and_then(reqwest::Response::error_for_status)
        .map_err(reqwest::Error::without_url)?;
    anyhow::ensure!(resp.status() == reqwest::StatusCode::PARTIAL_CONTENT, "the podcast's server doesn't serve ranges ({})", resp.status());
    let total = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit_once('/'))
        .and_then(|(_, t)| t.parse().ok())
        .ok_or_else(|| anyhow::anyhow!("the podcast's server didn't give the file's size"))?;
    Ok((resp.url().to_string(), total))
}

pub struct StreamReader {
    shared: Arc<Shared>,
    pos: u64,
    id: u64,
    /// The block this reader last read.
    block: usize,
    /// Only looking the file over (`looking`).
    looking: bool,
    /// Fetches just the blocks it reads (`peeking`).
    peeking: bool,
    /// Reads only what's in memory, and leaves the download be (`decoder_in_memory`).
    in_memory: bool,
}

impl StreamReader {
    pub fn new(shared: Arc<Shared>) -> Self {
        Self::open(shared, false)
    }

    /// A reader that looks a file over before anything plays it (`look`): it reads
    /// whatever it needs, and once it's done the download neither stops nor, for a
    /// prefetch, goes on past the start it was fetching.
    fn looking(shared: Arc<Shared>) -> Self {
        Self::open(shared, true)
    }

    /// A looking reader that doesn't lift the prefetch's limit: of what lies past it, the
    /// workers fetch only the blocks this reads (`warm_at`), and nothing after them.
    fn peeking(shared: Arc<Shared>) -> Self {
        let id = Self::next_id();
        {
            let mut inner = shared.inner.lock().unwrap();
            inner.readers += 1;
            inner.wants.push((id, 0));
        }
        Self { shared, pos: 0, id, block: 0, looking: true, peeking: true, in_memory: false }
    }

    /// A reader that reads what's in memory and nothing more: a block that isn't is an
    /// error, not a wait. It isn't one of the stream's readers, so where it reads says
    /// nothing to the download.
    fn in_memory(shared: Arc<Shared>) -> Self {
        Self { shared, pos: 0, id: Self::next_id(), block: 0, looking: true, peeking: false, in_memory: true }
    }

    fn next_id() -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn open(shared: Arc<Shared>, looking: bool) -> Self {
        let id = Self::next_id();
        {
            let mut inner = shared.inner.lock().unwrap();
            inner.readers += 1;
            inner.limit = inner.blocks.len();
            inner.played |= !looking;
            inner.wants.push((id, 0));
        }
        shared.changed.notify_waiters();
        Self { shared, pos: 0, id, block: 0, looking, peeking: false, in_memory: false }
    }
}

impl Drop for StreamReader {
    fn drop(&mut self) {
        if self.in_memory {
            return;
        }
        let mut inner = self.shared.inner.lock().unwrap();
        inner.readers -= 1;
        inner.wants.retain(|&(id, _)| id != self.id);
        if inner.readers == 0 {
            // Played, the last reader to leave stops the workers once their current request
            // finishes, whichever it is: a peek that outlasted playback too.
            if !self.looking || inner.played {
                inner.cancelled = true;
            } else {
                inner.limit = inner.head;
            }
        }
        self.shared.changed.notify_waiters();
    }
}

impl StreamReader {
    /// Stops the download as one that fails for good does, for audio that came and is no use
    /// (`Shared::fail`): whoever plays it hears of it the same way.
    pub fn give_up(&self, why: &str) {
        self.shared.fail(why.into(), false, true);
    }

    /// Block `idx`, once it's here; an error if the download failed or stopped first.
    pub fn block_at(&mut self, idx: usize) -> io::Result<Bytes> {
        let mut inner = self.shared.inner.lock().unwrap();
        if self.in_memory {
            return inner.blocks.get(idx).cloned().flatten().ok_or_else(|| io::Error::other("not in memory"));
        }
        inner.want = idx;
        if idx != self.block {
            self.block = idx;
            if let Some(w) = inner.wants.iter_mut().find(|(id, _)| *id == self.id) {
                w.1 = idx;
            }
            if inner.windowed {
                self.shared.changed.notify_waiters();
            }
        }
        if self.peeking && idx >= inner.limit && inner.blocks[idx].is_none() && !inner.peeked.contains(&idx) {
            if inner.peeked.len() >= PEEK_BLOCKS {
                return Err(io::Error::other("peeked past its budget"));
            }
            inner.peeked.push(idx);
            self.shared.changed.notify_waiters();
        }
        loop {
            if let Some(b) = &inner.blocks[idx] {
                return Ok(b.clone());
            }
            if let Some(e) = &inner.error {
                return Err(io::Error::other(e.clone()));
            }
            if inner.cancelled {
                return Err(io::Error::other("download cancelled"));
            }
            inner = self.shared.ready.wait(inner).unwrap();
        }
    }
}

impl Read for StreamReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.pos >= self.shared.total {
            return Ok(0);
        }
        let idx = block_of(self.pos);
        let block = self.block_at(idx)?;
        let off = (self.pos - block_start(idx)) as usize;
        let n = out.len().min(block.len() - off);
        out[..n].copy_from_slice(&block[off..off + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for StreamReader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let total = self.shared.total as i64;
        let new = match to {
            SeekFrom::Start(p) => p as i64,
            SeekFrom::End(off) => total + off,
            SeekFrom::Current(off) => self.pos as i64 + off,
        };
        if new < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "seek before start"));
        }
        self.pos = new as u64;
        Ok(self.pos)
    }
}

/// Open a decoder over `shared`. Non-seekable AAC decoders start after the first
/// fragment; seekable ones index every fragment first (i.e. effectively wait for the
/// download). Opus ones are always seekable: WebM's index is at the start.
pub fn decoder(shared: Arc<Shared>, seekable: bool) -> anyhow::Result<TrackDecoder> {
    decoder_over(StreamReader::new(shared), seekable)
}

/// What reading a stretch of a stream from memory alone (`decoder_in_memory`) takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InMemory {
    /// What's there of it, as it is.
    Now,
    /// All of it: an MP4 (AAC) is read whole before it can be sought in, as its decoder
    /// goes over every fragment of it first.
    Whole,
    /// It can't be: an MP4 too long to be kept whole (`WINDOWED_FROM`).
    Never,
}

impl Shared {
    /// See `InMemory`.
    pub fn in_memory_reads(&self) -> InMemory {
        if self.opus || self.feed || self.segments.is_some() || self.is_complete() {
            return InMemory::Now;
        }
        let inner = self.inner.lock().unwrap();
        // (Without its start, nothing can be read of it anyway.)
        let Some(head) = inner.blocks.first().cloned().flatten() else { return InMemory::Now };
        // As `decoder_over` reads it: what isn't MP3, FLAC, WAV nor Ogg is read as an MP4.
        let mp4 = !crate::mp3::is_mp3(&head) && !head.starts_with(b"OggS") && !matches!(container(&head), Some(Container::Flac | Container::Wav));
        match (mp4, inner.windowed) {
            (false, _) => InMemory::Now,
            (true, false) => InMemory::Whole,
            (true, true) => InMemory::Never,
        }
    }
}

/// A seekable decoder over what of `shared` is in memory, for a look at a stretch of it
/// that's there: it never waits on the download, nor moves it (`StreamReader::in_memory`).
pub fn decoder_in_memory(shared: Arc<Shared>) -> anyhow::Result<TrackDecoder> {
    decoder_over(StreamReader::in_memory(shared), true)
}

/// What a file is, by its first bytes: for a file of one of the user's sources, which
/// could be any of these whatever the source called it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Container {
    Flac,
    Wav,
    Mp3,
    Mp4,
}

fn container(head: &[u8]) -> Option<Container> {
    if head.starts_with(b"fLaC") {
        Some(Container::Flac)
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WAVE") {
        Some(Container::Wav)
    } else if head.get(4..8) == Some(b"ftyp") {
        Some(Container::Mp4)
    } else {
        crate::mp3::is_mp3(head).then_some(Container::Mp3)
    }
}

/// Whether an MP4 that starts with `head` keeps its index (`moov`) after its audio
/// (`mdat`), where only a reader that can go back gets to it before the audio.
fn index_follows_audio(head: &[u8]) -> bool {
    let mut at = 0usize;
    while let Some(b) = head.get(at..at + 8) {
        match &b[4..] {
            b"moov" => return false,
            b"mdat" => return true,
            _ => {}
        }
        // (A box of size 0 or 1 runs to the end of the file, or is larger than this reads.)
        match u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize {
            size if size >= 8 => at = at.saturating_add(size),
            _ => return false,
        }
    }
    false
}

fn decoder_over(mut reader: StreamReader, seekable: bool) -> anyhow::Result<TrackDecoder> {
    let shared = reader.shared.clone();
    if let Some(live) = shared.live.clone() {
        return Ok(TrackDecoder::Hls(Box::new(crate::hls::HlsSource::new_live(reader, live)?)));
    }
    if let Some(starts) = shared.segments.clone() {
        let duration_ms = shared.duration_ms;
        if let Some(track) = shared.fragments.clone() {
            return Ok(TrackDecoder::Dash(Box::new(crate::dash::FlacSource::new(reader, track, starts, Duration::from_millis(duration_ms), seekable)?)));
        }
        return Ok(TrackDecoder::Hls(Box::new(crate::hls::HlsSource::new(reader, starts, duration_ms)?)));
    }
    let size = shared.total;
    if shared.opus {
        let duration_ms = shared.length_ms();
        return Ok(TrackDecoder::Opus(Box::new(crate::opus::OpusSource::new(reader, size, duration_ms)?)));
    }
    let (feed, own) = (shared.feed, shared.own);
    // A feed's file is probed for what it is: MP3, or AAC in an MP4 whose index may
    // follow the audio (only a seekable reader gets to it). Without a VBR header, an
    // MP3's length is guessed from its first frames, and gapless trimming would cut
    // whatever runs past the guess.
    // Symphonia's ISO-MP4 demuxer ignores the `elst` edit list, leaving ~36 ms of leading
    // AAC priming silence and ~5-20 ms of trailing padding on YouTube's fragmented MP4s
    // (itag 140/141, including uploads and downloads). Read `elst` from `moov` so `Mp4Trim`
    // trims both ends to exact sample boundaries.
    let head = if feed { None } else { reader.block_at(0).ok() };
    // A feed's file was called by what its address ends in, before any of it was read:
    // its start says what it is (an MP4 there holds AAC).
    if feed && let Some(kind) = reader.block_at(0).ok().as_deref().and_then(container) {
        use crate::quality::Codec;
        shared.saw(match kind {
            Container::Mp3 => Codec::Mp3,
            Container::Mp4 => Codec::Aac,
            Container::Flac => Codec::Flac,
            Container::Wav => Codec::Wav,
        });
    }
    // A song downloaded as .mp3: its Info tag gives the length and the gapless trim, so it
    // seeks exactly and keeps gapless on, unlike a feed's.
    let mp3 = head.as_deref().is_some_and(crate::mp3::is_mp3);
    // A source's file: FLAC or WAV (which seek to the sample: FLAC by its seek table, or
    // without one by halving the file, which needs a reader that can go back), or an MP4
    // whose index may follow the audio. Gapless stays on; every sample comes as it is,
    // however many bits it has.
    // One of those saved to disk is FLAC or WAV still; nothing of YouTube's ever is.
    let kind = head.as_deref().and_then(container).filter(|kind| own || matches!(kind, Container::Flac | Container::Wav));
    // A source's file saved as it came may be FLAC in an Ogg, or an MP4 that keeps its
    // index after the audio: like FLAC and WAV, read by a reader that can go back, which
    // a file that's all here always allows.
    let ogg = head.as_deref().is_some_and(|b| b.starts_with(b"OggS"));
    let index_last = head.as_deref().is_some_and(index_follows_audio);
    let whole = shared.is_complete() && (kind.is_some() || ogg || index_last);
    let elst = head.filter(|_| !mp3).and_then(|b| parse_mp4_elst(&b));
    let builder = rodio::Decoder::builder().with_data(reader).with_byte_len(size).with_seekable(seekable || feed || own || whole);
    let builder = match (feed, mp3, kind) {
        (true, ..) => builder.with_coarse_seek(true).with_gapless(false),
        (false, true, _) => builder.with_mime_type("audio/mpeg").with_hint("mp3"),
        (false, false, Some(Container::Flac)) => builder.with_mime_type("audio/flac").with_hint("flac"),
        (false, false, Some(Container::Wav)) => builder.with_mime_type("audio/wav").with_hint("wav"),
        // One that's none of these is for the decoder to tell, or to refuse.
        (false, false, None) if own || ogg => builder,
        (false, false, _) => builder.with_mime_type("audio/mp4").with_hint("m4a"),
    };
    let dec = builder.build()?;
    Ok(TrackDecoder::Aac(Mp4Trim::new(dec, elst)))
}

/// What a file says of itself (`look`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looked {
    pub codec: crate::quality::Codec,
    /// Bits a sample, for the codecs that keep every one of them (FLAC, ALAC, WAV) as a
    /// whole number: a WAV of floating-point samples has none to speak of.
    pub bit_depth: Option<u32>,
    /// What it decodes at.
    pub sample_rate: u32,
    pub duration: Option<Duration>,
}

/// `StreamReader`, as Symphonia reads a file it may seek in.
struct Seekable(StreamReader, u64);

impl Read for Seekable {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.0.read(out)
    }
}

impl Seek for Seekable {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.0.seek(to)
    }
}

impl symphonia::core::io::MediaSource for Seekable {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.1)
    }
}

/// Fetches the part of a prefetched stream that playing it from `at` reads first, by
/// seeking there just as playback will, through a reader that fetches only what it reads
/// (`StreamReader::peeking`). Only for Opus and what comes in segments, whose seek needs nothing else: an
/// MP4's seekable decoder would read every fragment's header, nearly the whole file.
pub fn warm_at(shared: &Arc<Shared>, at: Duration) -> anyhow::Result<()> {
    if !shared.opus && shared.segments.is_none() {
        return Ok(());
    }
    // The seek reads up to the packet it lands on: what playing from there reads first.
    let mut d = decoder_over(StreamReader::peeking(shared.clone()), true)?;
    rodio::Source::try_seek(&mut d, at).map_err(|e| anyhow::anyhow!("seek: {e}"))
}

/// Looks over a file one of the user's sources pointed at, before it's taken for the
/// song: that it's audio, read by what's in it and not by what the source called it;
/// what it says of itself; and that it decodes, opened just as playback opens it. Waits
/// on the download for as much of the file as that takes (its start; an MP4's index,
/// wherever it is), and leaves the download as it was (`StreamReader::looking`).
pub fn look(shared: &Arc<Shared>) -> anyhow::Result<Looked> {
    use symphonia::core::codecs::CODEC_TYPE_NULL;
    if let Some(track) = &shared.fragments {
        return look_fragments(shared, track);
    }
    let mut reader = StreamReader::looking(shared.clone());
    let head = reader.block_at(0)?;
    not_rf64(&head)?;
    let wav = container(&head) == Some(Container::Wav);
    let mss = symphonia::core::io::MediaSourceStream::new(Box::new(Seekable(reader, shared.total)), Default::default());
    let probed = symphonia::default::get_probe().format(&Default::default(), mss, &Default::default(), &Default::default())?;
    let track = probed.format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or_else(|| anyhow::anyhow!("no audio in it"))?;
    let (codec, bit_depth, duration) = told(&track.codec_params, wav);
    let mut d = decoder_over(StreamReader::looking(shared.clone()), true)?;
    let sample_rate = rodio::Source::sample_rate(&d).get();
    anyhow::ensure!(d.by_ref().take(4096).count() > 0, "nothing in it decodes");
    Ok(Looked { codec, bit_depth, sample_rate, duration: duration.or_else(|| rodio::Source::total_duration(&d)) })
}

/// `look`, for a source's DASH stream: its first segment says all there is to know, and a
/// prefetch fetches no more for it than it would anyway.
fn look_fragments(shared: &Arc<Shared>, track: &crate::dash::Track) -> anyhow::Result<Looked> {
    let duration = Duration::from_millis(shared.duration_ms);
    // How long the song runs is the manifest's word (the FLAC needn't say): its first segment
    // at least is held to it, and can't be much shorter than half of what's listed (segments
    // needn't be cut just where that says). A longer one is no preview, and is let be.
    let listed = shared.segments.as_ref().and_then(|s| s.get(1)).copied().unwrap_or(duration.as_secs_f64());
    let first = track.fragment(&StreamReader::peeking(shared.clone()).block_at(0)?)?.samples as f64 / track.rate as f64;
    anyhow::ensure!(first >= listed / 2.0 - 0.1, "its first segment holds {first:.1} s, not the {listed:.1} s its manifest says");
    let mut d = decoder_over(StreamReader::peeking(shared.clone()), false)?;
    anyhow::ensure!(d.by_ref().take(4096).count() > 0, "nothing in it decodes");
    Ok(Looked { codec: crate::quality::Codec::Flac, bit_depth: Some(track.bits), sample_rate: track.rate, duration: Some(duration).filter(|d| !d.is_zero()) })
}

/// What a file's audio track says it is (`wav`: in a WAV file), how many bits a sample
/// has, and how long it runs.
fn told(p: &symphonia::core::codecs::CodecParameters, wav: bool) -> (crate::quality::Codec, Option<u32>, Option<Duration>) {
    use crate::quality::Codec;
    use symphonia::core::codecs::{CODEC_TYPE_AAC, CODEC_TYPE_ALAC, CODEC_TYPE_FLAC, CODEC_TYPE_MP3, CODEC_TYPE_OPUS, CODEC_TYPE_PCM_F32BE, CODEC_TYPE_PCM_F32LE, CODEC_TYPE_PCM_F64BE, CODEC_TYPE_PCM_F64LE};
    let codec = match p.codec {
        CODEC_TYPE_FLAC => Codec::Flac,
        CODEC_TYPE_ALAC => Codec::Alac,
        CODEC_TYPE_AAC => Codec::Aac,
        CODEC_TYPE_MP3 => Codec::Mp3,
        CODEC_TYPE_OPUS => Codec::Opus,
        _ if wav => Codec::Wav,
        _ => Codec::Unknown,
    };
    // What it holds is the codec its track names, wherever the track is: FLAC in an Ogg
    // is FLAC, ALAC in an MP4 isn't AAC, and what has no name here (Vorbis) gets none,
    // and doesn't open below.
    let float = matches!(p.codec, CODEC_TYPE_PCM_F32LE | CODEC_TYPE_PCM_F32BE | CODEC_TYPE_PCM_F64LE | CODEC_TYPE_PCM_F64BE);
    let bit_depth = match codec {
        Codec::Wav if float => None,
        Codec::Flac | Codec::Wav => p.bits_per_sample,
        // Its settings as the file carries them (the "magic cookie"): the bit depth is
        // their sixth byte. Some files put 24 bytes of two box headers before them.
        Codec::Alac => p.extra_data.as_deref().and_then(|c| c.get(c.len().checked_sub(24)? + 5)).map(|&b| b as u32),
        _ => None,
    }
    .filter(|&b| b > 0);
    let duration = p.n_frames.zip(p.time_base).map(|(frames, base)| Duration::from(base.calc_time(frames))).filter(|d| !d.is_zero());
    (codec, bit_depth, duration)
}

/// A file, read as if it ended at `end`.
pub struct Upto {
    file: std::fs::File,
    at: u64,
    end: u64,
}

impl Read for Upto {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let most = usize::try_from(self.end.saturating_sub(self.at)).unwrap_or(usize::MAX).min(buf.len());
        let n = self.file.read(&mut buf[..most])?;
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Upto {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let to = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.end.checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        };
        let to = to.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "a seek to before the file"))?;
        self.at = self.file.seek(SeekFrom::Start(to))?;
        Ok(self.at)
    }
}

impl symphonia::core::io::MediaSource for Upto {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.end)
    }
}

/// How many of a file's last packets `look_file` decodes.
const LAST_DECODED: usize = 8;

/// A WAV too large for one (RF64, BW64) isn't played or kept: refused by how it starts,
/// before a decoder that doesn't know it says so once for every part it tries.
fn not_rf64(head: &[u8]) -> anyhow::Result<()> {
    anyhow::ensure!(!head.starts_with(b"RF64") && !head.starts_with(b"BW64"), "a WAV of the kind made for files over 4 GB, which isn't played here");
    Ok(())
}

/// What follows the ID3v2 tag `head` starts with, if it does and that's in `head`: a
/// FLAC file may come with one in front.
fn past_id3(head: &[u8]) -> &[u8] {
    let size = |b: &[u8]| b[6..10].iter().fold(0usize, |n, b| n << 7 | usize::from(b & 0x7f)) + if b[5] & 0x10 != 0 { 20 } else { 10 };
    match head.get(..10) {
        Some(b) if b.starts_with(b"ID3") => head.get(size(b)..).unwrap_or(head),
        _ => head,
    }
}

/// A decoder over a file on disk, as `decoder` is one over a song in memory: the same
/// samples, read as they're asked for, so a long file takes no more memory than a
/// short one. Not for Opus, which the app's own decoder plays from memory.
pub fn file_decoder(path: &Path) -> anyhow::Result<Mp4Trim<rodio::Decoder<io::BufReader<Upto>>>> {
    let mut file = std::fs::File::open(path)?;
    // (As far as its audio goes, as `look_file` reads it.)
    let (_, end) = crate::downloads::audio_span(&mut file)?;
    let mut head = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    (&mut file).take(BLOCK).read_to_end(&mut head)?;
    file.seek(SeekFrom::Start(0))?;
    not_rf64(&head)?;
    let builder = rodio::Decoder::builder().with_data(io::BufReader::new(Upto { file, at: 0, end })).with_byte_len(end).with_seekable(true);
    let ogg = head.starts_with(b"OggS");
    let (builder, elst) = match container(past_id3(&head)) {
        Some(Container::Flac) => (builder.with_mime_type("audio/flac").with_hint("flac"), None),
        Some(Container::Wav) => (builder.with_mime_type("audio/wav").with_hint("wav"), None),
        Some(Container::Mp3) => (builder.with_mime_type("audio/mpeg").with_hint("mp3"), None),
        None if ogg => (builder, None),
        _ => (builder.with_mime_type("audio/mp4").with_hint("m4a"), parse_mp4_elst(&head)),
    };
    Ok(Mp4Trim::new(builder.build()?, elst))
}

/// `look`, for a file of one of the user's sources fetched whole to disk, before it's
/// saved for good: what it is by what's in it, that it starts to decode, and that it
/// runs to its end, every packet read through (not decoded: that would take as long as
/// converting it) and adding up to the length it gives. Read from the disk as it goes,
/// so a large file takes no more memory than a small one. (Opus, which a decoder of
/// the app's own plays, is a few megabytes, and is looked over as `look` does.)
pub fn look_file(path: &Path) -> anyhow::Result<Looked> {
    use symphonia::core::codecs::CODEC_TYPE_NULL;
    let mut head = Vec::new();
    std::fs::File::open(path)?.take(BLOCK).read_to_end(&mut head)?;
    if opus_container(&head) {
        // Read whole only up to `WHOLE_MOST`: a WebM or Ogg file of gigabytes isn't Opus
        // as a song comes, and would take that much memory, each download at once.
        anyhow::ensure!(std::fs::metadata(path)?.len() <= crate::downloads::WHOLE_MOST, "too large an Opus file");
        return look(&Shared::from_bytes(std::fs::read(path)?, 0, None));
    }
    not_rf64(&head)?;
    let wav = container(past_id3(&head)) == Some(Container::Wav);
    // Read as far as its audio goes: a tag of another kind stuck on after it (which
    // isn't kept when it's saved) would be taken for part of its last frame.
    let mut file = std::fs::File::open(path)?;
    let (_, end) = crate::downloads::audio_span(&mut file)?;
    file.seek(SeekFrom::Start(0))?;
    let mss = symphonia::core::io::MediaSourceStream::new(Box::new(Upto { file, at: 0, end }), Default::default());
    let mut probed = symphonia::default::get_probe().format(&Default::default(), mss, &Default::default(), &Default::default())?;
    let track = probed.format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or_else(|| anyhow::anyhow!("no audio in it"))?;
    let (id, p) = (track.id, track.codec_params.clone());
    let (codec, bit_depth, duration) = told(&p, wav);
    anyhow::ensure!(codec != crate::quality::Codec::Unknown, "not a kind of audio that plays here");
    // Its last packets are kept, to be decoded: a file cut inside its last frame has
    // every packet but a whole one there.
    let (mut frames, mut longest, mut last) = (0u64, 0u64, std::collections::VecDeque::with_capacity(LAST_DECODED + 1));
    loop {
        match probed.format.next_packet() {
            Ok(packet) if packet.track_id() == id => {
                frames += packet.dur;
                longest = longest.max(packet.dur);
                last.push_back(packet);
                if last.len() > LAST_DECODED {
                    last.pop_front();
                }
            }
            Ok(_) => {}
            // How Symphonia says a file has ended.
            Err(symphonia::core::errors::Error::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => anyhow::bail!("it stops being audio partway: {e}"),
        }
    }
    let read = p.time_base.map(|base| Duration::from(base.calc_time(frames)));
    // A codec that keeps every sample says exactly how many there are; another's count
    // may be off by what its encoder pads, which is less than a packet.
    if let Some(said) = p.n_frames {
        let spare = if codec.lossless() { 0 } else { longest / 2 };
        anyhow::ensure!(frames + spare >= said, "it says it holds {said} samples and holds {frames}");
    }
    // The ones before the last are only there for it to lean on (as an MP3's frame
    // leans on the ones before): what they come to isn't the file's doing.
    let mut decoder = symphonia::default::get_codecs().make(&p, &Default::default())?;
    let ends = last.iter().map(|packet| decoder.decode(packet).map(|_| ())).last();
    match ends {
        Some(Ok(())) => {}
        Some(Err(e)) => anyhow::bail!("its end doesn't decode: {e}"),
        None => anyhow::bail!("no audio in it"),
    }
    let file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let mut d = rodio::Decoder::builder().with_data(std::io::BufReader::new(file)).with_byte_len(len).with_seekable(true).build()?;
    let sample_rate = rodio::Source::sample_rate(&d).get();
    anyhow::ensure!(d.by_ref().take(4096).count() > 0, "nothing in it decodes");
    Ok(Looked { codec, bit_depth, sample_rate, duration: duration.or(read).filter(|d| !d.is_zero()) })
}

/// The whole of a file one of the user's sources pointed at, written to `to` as it
/// comes (never held in memory), for a download: asked through `sources::get`, as every
/// request for a source's file is. An error, and no file, unless all of it came: as
/// many bytes as its server said. One whose server asks to be left alone for now (HTTP
/// 429) or fails is the source's doing, not the file's (`unreached`).
pub async fn fetch_source_file(url: &str, local: bool, to: &Path) -> anyhow::Result<u64> {
    let fetched = fetch_source_to(url, local, to).await;
    if fetched.is_err() {
        let _ = std::fs::remove_file(to);
    }
    fetched
}

async fn fetch_source_to(url: &str, local: bool, to: &Path) -> anyhow::Result<u64> {
    use std::io::Write;
    let stalled = || anyhow::Error::new(Stalled(SOURCE_STALL));
    let mut resp = tokio::time::timeout(SOURCE_STALL, crate::sources::get(url, local, reqwest::header::HeaderMap::new())).await.map_err(|_| stalled())??;
    let status = resp.status();
    if status.as_u16() == 429 || status.is_server_error() {
        return Err(ComeBack { status: status.as_u16(), after: asked_for(resp.headers()) }.into());
    }
    if status != reqwest::StatusCode::OK {
        return Err(NotNow(format!("the source's file wasn't served (HTTP {})", status.as_u16())).into());
    }
    let said = resp.content_length();
    anyhow::ensure!(said.is_none_or(|n| n <= SOURCE_MAX), "the source's file is too large ({} MB)", said.unwrap_or_default() / (1024 * 1024));
    let mut file = std::io::BufWriter::new(std::fs::File::create(to)?);
    let mut got = 0u64;
    while let Some(chunk) = tokio::time::timeout(SOURCE_STALL, resp.chunk()).await.map_err(|_| stalled())?.map_err(reqwest::Error::without_url)? {
        got += chunk.len() as u64;
        anyhow::ensure!(got <= said.unwrap_or(SOURCE_MAX), "the source sent more than the file it said");
        file.write_all(&chunk)?;
    }
    if let Some(said) = said.filter(|&n| n != got) {
        return Err(NotNow(format!("the source's file was cut short: {got} of {said} bytes")).into());
    }
    anyhow::ensure!(got >= SOURCE_HEAD as u64, "the source's file is too short to be audio");
    file.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(got)
}

/// Gapless trim points from an MP4 `moov` atom's `elst` edit list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mp4Elst {
    movie_timescale: u32,
    media_timescale: u32,
    segment_duration: u64,
    media_time: u64,
}

/// Trims leading AAC priming samples and trailing padding from an MP4 decoder using its
/// `elst` edit list, keeping `try_seek` and `current_span_len` aligned to the trimmed timeline.
pub struct Mp4Trim<S> {
    inner: S,
    channels: usize,
    rate: u32,
    lead_samples: usize,
    total_samples: Option<usize>,
    skip: usize,
    remaining: Option<usize>,
}

impl<S: rodio::Source> Mp4Trim<S> {
    fn new(inner: S, elst: Option<Mp4Elst>) -> Self {
        let (channels, rate) = (inner.channels().get() as usize, inner.sample_rate().get());
        let scale = |v: u64, ts: u32| ((v as u128 * rate as u128 + ts as u128 / 2) / ts as u128) as usize;
        let (lead_samples, total_samples) = match elst {
            Some(e) if e.media_timescale > 0 && e.movie_timescale > 0 => {
                let lead = scale(e.media_time, e.media_timescale);
                // Ignore non-gapless edit lists that skip deep into a track.
                if lead <= rate as usize {
                    let total = (e.segment_duration > 0).then(|| scale(e.segment_duration, e.movie_timescale) * channels);
                    (lead * channels, total)
                } else {
                    (0, None)
                }
            }
            _ => (0, None),
        };
        Self { inner, channels, rate, lead_samples, total_samples, skip: lead_samples, remaining: total_samples }
    }

    fn samples_to_dur(&self, samples: usize) -> Duration {
        Duration::from_secs_f64(samples as f64 / (self.channels.max(1) as f64 * self.rate.max(1) as f64))
    }
}

impl<S: rodio::Source> Iterator for Mp4Trim<S> {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<rodio::Sample> {
        while self.skip > 0 {
            self.inner.next()?;
            self.skip -= 1;
        }
        if let Some(rem) = &mut self.remaining {
            if *rem == 0 {
                return None;
            }
            *rem -= 1;
        }
        self.inner.next()
    }
}

impl<S: rodio::Source> rodio::Source for Mp4Trim<S> {
    fn current_span_len(&self) -> Option<usize> {
        match (self.inner.current_span_len(), self.remaining) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.total_samples.map(|s| self.samples_to_dur(s)).or_else(|| self.inner.total_duration())
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        if pos.is_zero() {
            self.inner.try_seek(Duration::ZERO)?;
            self.skip = self.lead_samples;
            self.remaining = self.total_samples;
            return Ok(());
        }
        self.inner.try_seek(pos + self.samples_to_dur(self.lead_samples))?;
        self.skip = 0;
        let at_samples = (pos.as_secs_f64() * self.rate as f64).round() as usize * self.channels;
        self.remaining = self.total_samples.map(|t| t.saturating_sub(at_samples));
        Ok(())
    }
}

/// Reads the timescale from an `mvhd` or `mdhd` fullbox body (version 0 or 1).
fn mp4_timescale(body: &[u8]) -> Option<u32> {
    match *body.first()? {
        0 => crate::video::be32(body, 12),
        1 => crate::video::be32(body, 20),
        _ => None,
    }
}

/// Parses a single-entry normal-rate `elst` fullbox body: `(segment_duration, media_time)`.
fn mp4_elst_entry(body: &[u8]) -> Option<(u64, u64)> {
    if crate::video::be32(body, 4)? != 1 {
        return None;
    }
    let (dur, mt, rate_off) = match *body.first()? {
        0 => (crate::video::be32(body, 8)? as u64, crate::video::be32(body, 12)? as i32 as i64, 16),
        1 => (crate::video::be64(body, 8)?, crate::video::be64(body, 16)? as i64, 24),
        _ => return None,
    };
    (crate::video::be32(body, rate_off)? == 0x0001_0000 && mt >= 0).then_some((dur, mt as u64))
}

/// The boxes of `b`, the last one as much of it as there is: a box cut off by the end of
/// block 0 still has its first children.
fn mp4_children_clipped(mut b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let size = crate::video::be32(b, 0)? as usize;
        let kind = b.get(4..8)?;
        if size < 8 {
            return None;
        }
        let body = &b[8..size.min(b.len())];
        b = b.get(size..).unwrap_or_default();
        Some((kind, body))
    })
}

/// Extracts `elst` from block 0's MP4 header, tolerating `moov` cut off after `trak`
/// (e.g. when embedded cover art in `udta` runs past the first 64 KB), or in `trak`,
/// after its `edts` and `mdhd` (a plain file's sample table runs past it for a long song).
fn parse_mp4_elst(mut head: &[u8]) -> Option<Mp4Elst> {
    let moov = loop {
        let raw = crate::video::be32(head, 0)? as u64;
        let kind = head.get(4..8)?;
        let (hdr, size) = match raw {
            0 => (8, head.len() as u64),
            1 => (16, crate::video::be64(head, 8)?),
            n => (8, n),
        };
        if size < hdr as u64 {
            return None;
        }
        if kind == b"moov" {
            let end = usize::try_from(size).unwrap_or(head.len()).min(head.len());
            break &head[hdr..end];
        }
        head = head.get(usize::try_from(size).ok()?..)?;
    };
    let movie_timescale = mp4_timescale(crate::video::find(moov, &["mvhd"])?)?;
    fn child<'a>(b: &'a [u8], kind: &[u8]) -> Option<&'a [u8]> {
        mp4_children_clipped(b).find(|(k, _)| *k == kind).map(|(_, body)| body)
    }
    mp4_children_clipped(moov).filter(|(k, _)| *k == b"trak").find_map(|(_, trak)| {
        let (segment_duration, media_time) = mp4_elst_entry(crate::video::find(trak, &["edts", "elst"])?)?;
        let media_timescale = mp4_timescale(child(child(trak, b"mdia")?, b"mdhd")?)?;
        Some(Mp4Elst { movie_timescale, media_timescale, segment_duration, media_time })
    })
}

/// A song's decoder: rodio's own (AAC, a downloaded .mp3, a podcast feed's MP3, or a file
/// of one of the user's sources: FLAC, ALAC, WAV) or Opus.
pub enum TrackDecoder {
    Aac(Mp4Trim<rodio::Decoder<StreamReader>>),
    /// Boxed: its decoder state is about 11 KB.
    Opus(Box<crate::opus::OpusSource>),
    /// AAC from HLS segments.
    Hls(Box<crate::hls::HlsSource>),
    /// FLAC from a source's DASH segments.
    Dash(Box<crate::dash::FlacSource>),
}

impl Iterator for TrackDecoder {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<rodio::Sample> {
        match self {
            Self::Aac(d) => d.next(),
            Self::Opus(d) => d.next(),
            Self::Hls(d) => d.next(),
            Self::Dash(d) => d.next(),
        }
    }
}

impl rodio::Source for TrackDecoder {
    fn current_span_len(&self) -> Option<usize> {
        match self {
            Self::Aac(d) => d.current_span_len(),
            Self::Opus(d) => d.current_span_len(),
            Self::Hls(d) => d.current_span_len(),
            Self::Dash(d) => d.current_span_len(),
        }
    }
    fn channels(&self) -> rodio::ChannelCount {
        match self {
            Self::Aac(d) => d.channels(),
            Self::Opus(d) => d.channels(),
            Self::Hls(d) => d.channels(),
            Self::Dash(d) => d.channels(),
        }
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        match self {
            Self::Aac(d) => d.sample_rate(),
            Self::Opus(d) => d.sample_rate(),
            Self::Hls(d) => d.sample_rate(),
            Self::Dash(d) => d.sample_rate(),
        }
    }
    fn total_duration(&self) -> Option<Duration> {
        match self {
            Self::Aac(d) => d.total_duration(),
            Self::Opus(d) => d.total_duration(),
            Self::Hls(d) => d.total_duration(),
            Self::Dash(d) => d.total_duration(),
        }
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        match self {
            Self::Aac(d) => d.try_seek(pos),
            Self::Opus(d) => d.try_seek(pos),
            Self::Hls(d) => d.try_seek(pos),
            Self::Dash(d) => d.try_seek(pos),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use rodio::Source;

    /// One response, with the socket kept open so an incomplete body really stalls.
    async fn serve(response: &'static [u8]) -> (String, tokio::sync::oneshot::Receiver<()>, tokio::task::JoinHandle<()>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio?test=1", listener.local_addr().unwrap());
        let (started, waiting) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut chunk = [0; 1024];
                let n = socket.read(&mut chunk).await.unwrap();
                assert!(n > 0, "connection closed before the request headers arrived");
                request.extend_from_slice(&chunk[..n]);
            }
            socket.write_all(response).await.unwrap();
            let _ = started.send(());
            std::future::pending::<()>().await;
        });
        (url, waiting, server)
    }

    #[test]
    fn a_googlevideo_url_has_a_second_host() {
        // As YouTube hands them out: on the first host `mn` names, `mvi` its server.
        let url = "https://rr1---sn-u15hn5-5n.googlevideo.com/videoplayback?expire=1&mvi=1&mn=sn-u15hn5-5n%2Csn-oj5hn5-5g&fvip=3&sig=AB";
        let next = "https://rr3---sn-oj5hn5-5g.googlevideo.com/videoplayback?expire=1&mvi=1&mn=sn-u15hn5-5n%2Csn-oj5hn5-5g&fvip=3&sig=AB";
        assert_eq!(super::second_host(url).as_deref(), Some(next));
        // Once there, there's no other.
        assert_eq!(super::second_host(next), None);
        assert_eq!(super::second_host("http://rr4---sn-a.googlevideo.com:8080/videoplayback?mn=sn-a,sn-b&fvip=2").as_deref(), Some("http://rr2---sn-b.googlevideo.com:8080/videoplayback?mn=sn-a,sn-b&fvip=2"));
        for none in [
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,sn-b",
            "https://example.com/videoplayback?mn=sn-a,sn-b&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,sn-b.evil.com/x&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,evil&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,sn-b&fvip=3@evil",
        ] {
            assert_eq!(super::second_host(none), None, "{none}");
        }
    }

    #[test]
    fn an_hls_segment_has_a_second_host_in_its_path() {
        // As YouTube lists them: the parameters in the path, and hls_chunk_host signed
        // with the rest, so only the URL's own host may change.
        let url = "https://rr1---sn-u15hn5-5h.googlevideo.com/videoplayback/id/x/itag/234/hls_chunk_host/rr1---sn-u15hn5-5h.googlevideo.com/mn/sn-u15hn5-5h%2Csn-aj4g55-52/fvip/2/sig/AB/file/seg.ts";
        let next = "https://rr2---sn-aj4g55-52.googlevideo.com/videoplayback/id/x/itag/234/hls_chunk_host/rr1---sn-u15hn5-5h.googlevideo.com/mn/sn-u15hn5-5h%2Csn-aj4g55-52/fvip/2/sig/AB/file/seg.ts";
        assert_eq!(super::second_host(url).as_deref(), Some(next));
        assert_eq!(super::second_host(next), None);
    }

    /// An HLS stream's segments all move to the second host together.
    #[tokio::test]
    async fn an_hls_streams_segments_fall_back_together() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let _ = socket.read(&mut [0; 4096]).await;
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
            }
        });
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "[::1]:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .build()
            .unwrap();
        let segment = |i: usize| format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback/mn/sn-first%2Csn-second/fvip/2/seg/{i}");
        let shared = super::Shared::segmented(vec![0.0, 1.0], 2000, None, false);
        let download = super::download(http, super::Media::Segments(vec![segment(0), segment(1)]), String::new(), shared.clone(), None);
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the download hung");
        server.abort();
        assert_eq!(shared.error(), None);
        assert!(shared.is_complete());
    }

    /// A host that takes the request and sends nothing (a broken cache): after `STALL`,
    /// the download goes on from the second host, rather than waiting it out again there.
    /// Not on macOS: its loopback has no 127.0.0.2, and on ::1 instead paused time runs
    /// out the stall before the socket answers. The fallback is the same code everywhere.
    #[tokio::test(start_paused = true)]
    #[cfg_attr(target_os = "macos", ignore)]
    async fn a_host_that_sends_nothing_falls_back_to_the_second_one() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = silent.local_addr().unwrap().port();
        let answers = tokio::net::TcpListener::bind(("127.0.0.2", port)).await.unwrap();
        // How many times the first host was asked.
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let held = tokio::spawn({
            let asked = asked.clone();
            async move {
                let mut kept = Vec::new();
                while let Ok((socket, _)) = silent.accept().await {
                    asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    kept.push(socket);
                }
            }
        });
        let served = tokio::spawn(async move {
            loop {
                let (mut socket, _) = answers.accept().await.unwrap();
                let _ = socket.read(&mut [0; 4096]).await;
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
            }
        });
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.2:0".parse().unwrap())
            .build()
            .unwrap();
        let url = format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback?mn=sn-first,sn-second&fvip=2");
        let shared = super::Shared::new(1, 0, None, false, true);
        super::download(http, super::Media::File(url), String::new(), shared.clone(), None).await;
        held.abort();
        served.abort();
        assert_eq!(shared.error(), None);
        assert_eq!(shared.bytes().as_deref(), Some(&b"x"[..]));
        // Asked once, and left: retried there, it would be asked once per try. (Not timed:
        // paused time can count a wait for the second host as a stall too.)
        assert_eq!(asked.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    /// A host that refuses the connection: the download goes on from the URL's second
    /// host (#342). Retried on the first, it never would.
    #[tokio::test]
    async fn an_unreachable_host_falls_back_to_the_second_one() {
        let (served, _, server) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
        let port = served.split(':').nth(2).and_then(|p| p.split('/').next()).unwrap().to_owned();
        let shared = super::Shared::new(1, 0, None, false, true);
        // The first host's address listens on nothing; the second's is the server.
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "[::1]:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .build()
            .unwrap();
        let url = format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback?mn=sn-first,sn-second&fvip=2");
        let download = super::download(http, super::Media::File(url), String::new(), shared.clone(), None);
        // Windows takes about 2 s to give up on a refused connection.
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the download hung");
        server.abort();
        assert_eq!(shared.error(), None);
        assert_eq!(shared.bytes().as_deref(), Some(&b"x"[..]));
    }

    /// Skipping a song must release its buffer even if the server stops mid-block.
    #[tokio::test]
    async fn dropping_last_reader_stops_a_stalled_download() {
        let (url, waiting, server) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 262144\r\n\r\nx").await;
        let shared = super::Shared::new(super::FIRST + super::BLOCK, 0, None, false, false);
        shared.put(0, bytes::Bytes::from(vec![0; super::FIRST as usize]));
        let reader = super::StreamReader::new(shared.clone());
        let weak = std::sync::Arc::downgrade(&shared);
        let mut download = tokio::spawn(super::download(
            reqwest::Client::builder().no_proxy().build().unwrap(),
            super::Media::File(url), String::new(), shared.clone(), None,
        ));
        tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap().unwrap();
        drop(reader);
        drop(shared);
        let stopped = tokio::time::timeout(Duration::from_secs(1), &mut download).await;
        server.abort();
        if stopped.is_err() {
            download.abort();
        }
        stopped.expect("a skipped song kept its stalled download alive").unwrap();
        assert!(weak.upgrade().is_none(), "the old song's buffer is still held");
    }

    #[tokio::test]
    async fn cancelling_a_prefetch_interrupts_url_refresh() {
        use std::sync::Arc;

        let (url, _, server) = serve(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").await;
        let entered = Arc::new(tokio::sync::Notify::new());
        let refresh: super::Refresh = Arc::new({
            let entered = entered.clone();
            move || {
                entered.notify_one();
                Box::pin(std::future::pending())
            }
        });
        let shared = super::Shared::new(1, 0, None, false, true);
        let weak = Arc::downgrade(&shared);
        let mut download = tokio::spawn(super::download(
            reqwest::Client::builder().no_proxy().build().unwrap(),
            super::Media::File(url), String::new(), shared.clone(), Some(refresh),
        ));
        tokio::time::timeout(Duration::from_secs(5), entered.notified()).await.unwrap();
        shared.cancel();
        drop(shared);
        let stopped = tokio::time::timeout(Duration::from_secs(1), &mut download).await;
        server.abort();
        if stopped.is_err() {
            download.abort();
        }
        stopped.expect("a cancelled prefetch kept refreshing its URL").unwrap();
        assert!(weak.upgrade().is_none(), "the prefetch buffer is still held");
    }

    #[tokio::test]
    async fn cancelled_background_download_stops_waiting_for_playback() {
        use std::sync::Arc;

        let playing = super::Shared::new(1, 0, None, false, false);
        let shared = super::Shared::new(1, 0, None, false, true);
        let entered = Arc::new(tokio::sync::Notify::new());
        let ahead: super::Ahead = Arc::new({
            let entered = entered.clone();
            move || {
                entered.notify_one();
                Some(playing.clone())
            }
        });
        let weak = Arc::downgrade(&shared);
        let mut download = tokio::spawn(super::download_behind(
            reqwest::Client::new(), super::Media::File(String::new()), String::new(),
            shared.clone(), None, Some(ahead),
        ));
        tokio::time::timeout(Duration::from_secs(5), entered.notified()).await.unwrap();
        shared.cancel();
        drop(shared);
        let stopped = tokio::time::timeout(Duration::from_secs(1), &mut download).await;
        if stopped.is_err() {
            download.abort();
        }
        stopped.expect("a cancelled download kept waiting for the playing song").unwrap();
        assert!(weak.upgrade().is_none(), "the cancelled buffer is still held");
    }

    #[tokio::test]
    async fn failure_stops_workers_waiting_on_the_prefetch_limit() {
        let shared = super::Shared::new(super::FIRST + 2 * super::BLOCK, 0, None, false, true);
        shared.put(0, bytes::Bytes::from_static(b"head"));
        shared.put(1, bytes::Bytes::from_static(b"head"));
        let mut download = tokio::spawn(super::download(
            reqwest::Client::new(), super::Media::File(String::new()), String::new(), shared.clone(), None,
        ));
        // Poll the coordinator until it is waiting, then fail the buffer as a worker would.
        assert!(tokio::time::timeout(Duration::from_millis(50), &mut download).await.is_err());
        shared.fail("test download failed".into(), true, true);
        tokio::time::timeout(Duration::from_secs(1), download).await.expect("workers slept through failure").unwrap();
        shared.finished().await;
        assert!(shared.refused());
        assert_eq!(shared.error().as_deref(), Some("test download failed"));
    }

    #[tokio::test]
    async fn a_download_refused_past_its_url_refreshes_tells_once() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        // Every request refused, fresh URLs too.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio?test=1", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let mut chunk = [0; 1024];
                        match socket.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => request.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let _ = socket.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                });
            }
        });
        let refreshes = Arc::new(AtomicUsize::new(0));
        let refresh: super::Refresh = Arc::new({
            let (refreshes, url) = (refreshes.clone(), url.clone());
            move || {
                refreshes.fetch_add(1, Ordering::Relaxed);
                let url = url.clone();
                Box::pin(async move { Ok(super::Media::File(url)) })
            }
        });
        let told = Arc::new(AtomicUsize::new(0));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        // A visionOS file gets more fresh URLs than others: each may come with a new visitor ID.
        for (visionos, most) in [(true, super::VISIONOS_REFRESHES), (false, super::MAX_REFRESHES)] {
            refreshes.store(0, Ordering::Relaxed);
            told.store(0, Ordering::Relaxed);
            let shared = super::Shared::new(1, 0, None, false, false);
            if visionos {
                shared.mark_visionos_file();
            }
            shared.on_refused({
                let told = told.clone();
                move |for_good| {
                    assert!(for_good);
                    told.fetch_add(1, Ordering::Relaxed);
                }
            });
            let download = super::download(client.clone(), super::Media::File(url.clone()), String::new(), shared.clone(), Some(refresh.clone()));
            tokio::time::timeout(Duration::from_secs(10), download).await.expect("the refused download didn't stop");
            assert!(shared.refused() && shared.refusal_told());
            assert_eq!(refreshes.load(Ordering::Relaxed), most as usize);
            assert_eq!(told.load(Ordering::Relaxed), 1);
        }

        // A refresh that fails says nothing of the source: refused, but not on record.
        let failing: super::Refresh = Arc::new(|| Box::pin(async { Err(anyhow::anyhow!("resolver timed out")) }));
        for gives_way in [false, true] {
            let shared = super::Shared::new(1, 0, None, false, false);
            shared.on_refused({
                let told = told.clone();
                move |for_good| {
                    assert!(!for_good);
                    told.fetch_add(1, Ordering::Relaxed);
                }
            });
            // Unless another source is there to take over.
            if gives_way {
                shared.gives_way();
            }
            let download = super::download(client.clone(), super::Media::File(url.clone()), String::new(), shared.clone(), Some(failing.clone()));
            tokio::time::timeout(Duration::from_secs(10), download).await.expect("the refused download didn't stop");
            assert!(shared.refused());
            assert_eq!(shared.refusal_told(), gives_way);
            assert_eq!(told.load(Ordering::Relaxed), 1 + usize::from(gives_way));
        }

        // That one is given a single fresh URL, refused too here.
        let heard = Arc::new(super::Mutex::new(None));
        let shared = super::Shared::new(1, 0, None, false, false);
        shared.gives_way();
        shared.on_refused({
            let heard = heard.clone();
            move |for_good| *heard.lock().unwrap() = Some(for_good)
        });
        refreshes.store(0, Ordering::Relaxed);
        let download = super::download(client, super::Media::File(url), String::new(), shared.clone(), Some(refresh));
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the refused download didn't stop");
        server.abort();
        assert_eq!((refreshes.load(Ordering::Relaxed), *heard.lock().unwrap()), (1, Some(true)));
    }

    /// A server's answer other than a 403 is asked for once more, not for half a minute.
    #[tokio::test]
    async fn a_stream_that_gives_way_does_so_soon() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio?test=1", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut chunk = [0; 1024];
                    let n = socket.read(&mut chunk).await.unwrap();
                    request.extend_from_slice(&chunk[..n]);
                }
                let _ = socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            }
        });
        let shared = super::Shared::new(1, 0, None, false, false);
        shared.gives_way();
        shared.on_refused(|for_good| assert!(!for_good));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let download = super::download(client, super::Media::File(url), String::new(), shared.clone(), None);
        tokio::time::timeout(Duration::from_secs(5), download).await.expect("the download went on trying");
        server.abort();
        assert!(shared.refusal_told() && !shared.refused());
    }

    /// Whatever stops one that gives way (a 404, a server error, the network), it's on
    /// record; any other's is only its own failure.
    #[test]
    fn a_stream_that_gives_way_tells_of_any_failure() {
        for gives_way in [false, true] {
            let heard = std::sync::Arc::new(super::Mutex::new(None));
            let shared = super::Shared::new(1, 0, None, false, false);
            if gives_way {
                shared.gives_way();
            }
            shared.on_refused({
                let heard = heard.clone();
                move |for_good| *heard.lock().unwrap() = Some(for_good)
            });
            shared.fail("HTTP 404".into(), false, false);
            assert_eq!(shared.refusal_told(), gives_way);
            assert_eq!(*heard.lock().unwrap(), gives_way.then_some(false));
        }
    }

    #[tokio::test]
    async fn stopping_before_download_starts_is_not_missed() {
        let playing = super::Shared::new(1, 0, None, false, false);
        let ahead: super::Ahead = std::sync::Arc::new(move || Some(playing.clone()));
        for fail in [false, true] {
            let shared = super::Shared::new(1, 0, None, false, true);
            if fail {
                shared.fail("test download failed".into(), false, false);
            } else {
                shared.cancel();
            }
            tokio::time::timeout(Duration::from_secs(1), super::download_behind(
                reqwest::Client::new(), super::Media::File(String::new()), String::new(), shared.clone(), None, Some(ahead.clone()),
            )).await.expect("a stop before registration was missed");
            shared.finished().await;
            assert_eq!(shared.error().is_some(), fail);
        }
    }

    #[tokio::test]
    async fn completed_download_can_be_read_again() {
        let (url, _, server) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
        let shared = super::Shared::new(1, 0, None, false, false);
        tokio::time::timeout(Duration::from_secs(5), super::download(
            reqwest::Client::builder().no_proxy().build().unwrap(),
            super::Media::File(url), String::new(), shared.clone(), None,
        )).await.expect("a successful download didn't finish");
        server.abort();
        assert!(shared.is_complete());
        assert!(shared.error().is_none());
        for _ in 0..2 {
            assert_eq!(super::StreamReader::new(shared.clone()).block_at(0).unwrap(), b"x"[..]);
        }
    }

    #[test]
    fn a_long_song_keeps_its_start_for_the_next_seeks_decoder() {
        let shared = super::Shared::segmented((0..200).map(|i| i as f64 * 7.0).collect(), 1_400_000, None, false);
        let mut reader = super::StreamReader::new(shared.clone());
        for i in 0..100 {
            shared.put(i, bytes::Bytes::from_static(b"x"));
            reader.block_at(i).unwrap();
        }
        let held: Vec<usize> = shared.inner.lock().unwrap().blocks.iter().enumerate().filter(|(_, b)| b.is_some()).map(|(i, _)| i).collect();
        assert_eq!(held[0], 0);
        assert!(held[1] > 80, "only what's near the reader is kept besides: {held:?}");
    }

    #[tokio::test]
    async fn windowed_download_keeps_workers_until_last_reader_leaves() {
        let shared = super::Shared::build(1, 1, true, 0, None, false, false, false, None, None, None, false);
        let reader = super::StreamReader::new(shared.clone());
        shared.put(0, bytes::Bytes::from_static(b"x"));
        // Fetching every block once signals finished, but seeks may need evicted blocks again.
        shared.finished().await;
        let mut download = tokio::spawn(super::download(
            reqwest::Client::new(), super::Media::File(String::new()), String::new(), shared.clone(), None,
        ));
        assert!(tokio::time::timeout(Duration::from_millis(50), &mut download).await.is_err());
        drop(reader);
        tokio::time::timeout(Duration::from_secs(1), download).await.expect("the windowed download stayed alive").unwrap();
        assert!(shared.error().is_none());
    }

    #[test]
    fn backup_offer_requires_both_a_bot_check_and_a_refused_stream() {
        let shared = || super::Shared::new(1, 0, None, false, false);
        let ordinary = shared();
        ordinary.fail("403".into(), true, true);
        assert!(!ordinary.failure().unwrap().offer_backup);

        let interrupted = shared();
        interrupted.mark_after_bot_check();
        assert!(interrupted.failure().is_none());
        interrupted.fail("connection lost".into(), false, false);
        assert!(!interrupted.failure().unwrap().offer_backup);

        let refused = shared();
        refused.mark_after_bot_check();
        refused.fail("403".into(), true, true);
        assert!(refused.failure().unwrap().offer_backup);
    }

    #[test]
    fn mp4_elst_parses_and_trims_leading_and_trailing_padding() {
        use std::num::NonZero;
        fn box_bytes(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
            let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
            out.extend_from_slice(kind);
            out.extend_from_slice(body);
            out
        }
        // Minimal ftyp + moov (mvhd + trak{edts/elst + mdia/mdhd}) matching YouTube AAC.
        let mut mvhd = vec![0u8; 20];
        mvhd[12..16].copy_from_slice(&44_100u32.to_be_bytes());
        let mut mdhd = vec![0u8; 20];
        mdhd[12..16].copy_from_slice(&44_100u32.to_be_bytes());
        let mut elst = vec![0u8; 20];
        elst[4..8].copy_from_slice(&1u32.to_be_bytes()); // entry_count = 1
        elst[8..12].copy_from_slice(&100u32.to_be_bytes()); // segment_duration = 100 frames
        elst[12..16].copy_from_slice(&16u32.to_be_bytes()); // media_time = 16 frames
        elst[16..18].copy_from_slice(&1i16.to_be_bytes()); // media_rate = 1.0
        let edts = box_bytes(b"edts", &box_bytes(b"elst", &elst));
        let mdia = box_bytes(b"mdia", &box_bytes(b"mdhd", &mdhd));
        let mut trak_body = edts;
        trak_body.extend_from_slice(&mdia);
        let mut moov_body = box_bytes(b"mvhd", &mvhd);
        moov_body.extend_from_slice(&box_bytes(b"trak", &trak_body));
        let mut mp4 = box_bytes(b"ftyp", b"dash\0\0\0\0");
        mp4.extend_from_slice(&box_bytes(b"moov", &moov_body));

        let parsed = super::parse_mp4_elst(&mp4).unwrap();
        assert_eq!(parsed, super::Mp4Elst { movie_timescale: 44_100, media_timescale: 44_100, segment_duration: 100, media_time: 16 });

        // Large embedded cover art in `udta` pushing `moov` past the 64 KB first block still parses.
        let mut big_moov_body = moov_body;
        big_moov_body.extend_from_slice(&box_bytes(b"udta", &vec![0u8; 80_000]));
        let mut big_mp4 = box_bytes(b"ftyp", b"dash\0\0\0\0");
        big_mp4.extend_from_slice(&box_bytes(b"moov", &big_moov_body));
        assert_eq!(super::parse_mp4_elst(&big_mp4[..65_536]), Some(parsed));

        // So does a long song laid out plain, its sample table in `trak` past the first block.
        let mdia = box_bytes(b"mdia", &[box_bytes(b"mdhd", &mdhd), box_bytes(b"minf", &box_bytes(b"stbl", &vec![0u8; 80_000]))].concat());
        let trak = box_bytes(b"trak", &[box_bytes(b"edts", &box_bytes(b"elst", &elst)), mdia].concat());
        let long_mp4 = [box_bytes(b"ftyp", b"M4A \0\0\0\0"), box_bytes(b"moov", &[box_bytes(b"mvhd", &mvhd), trak].concat())].concat();
        assert_eq!(super::parse_mp4_elst(&long_mp4[..65_536]), Some(parsed));

        // Stereo stream of 140 frames: 16 leading zeros, 100 ones, 24 trailing zeros.
        let mut samples = vec![0.0f32; 16 * 2];
        samples.extend(std::iter::repeat_n(1.0f32, 100 * 2));
        samples.extend(std::iter::repeat_n(0.0f32, 24 * 2));
        let src = rodio::buffer::SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap(), samples);
        let trimmed: Vec<f32> = super::Mp4Trim::new(src, Some(parsed)).collect();
        assert_eq!(trimmed.len(), 100 * 2);
        assert!(trimmed.iter().all(|&s| s == 1.0));
    }

    /// A file of one of the user's sources, all of it here already.
    /// A file on disk is looked over as one in memory is, and to its end besides: one
    /// that stops before the length it gives isn't taken, nor one that isn't audio.
    #[test]
    fn a_file_on_disk_is_looked_over_to_its_end() {
        use crate::quality::Codec;
        let dir = std::env::temp_dir().join(format!("ytm-rs-look-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("file");
        let files: [(&str, &[u8], Codec, u32); 4] = [
            ("FLAC", include_bytes!("testdata/ramp-24-96.flac"), Codec::Flac, 96_000),
            ("FLAC 16/44", include_bytes!("testdata/ramp-16-44.flac"), Codec::Flac, 44_100),
            ("ALAC", include_bytes!("testdata/ramp-24-48.m4a"), Codec::Alac, 48_000),
            ("Ogg FLAC", include_bytes!("testdata/flac-16-44.oga"), Codec::Flac, 44_100),
        ];
        for (name, data, codec, rate) in files {
            std::fs::write(&file, data).unwrap();
            let looked = super::look_file(&file).unwrap_or_else(|e| panic!("{name}: {e:#}"));
            assert_eq!((looked.codec, looked.sample_rate), (codec, rate), "{name}");
            let whole = super::look(&own(data)).unwrap();
            assert_eq!((looked.bit_depth, looked.duration), (whole.bit_depth, whole.duration), "{name}");
            assert!(looked.duration.is_some_and(|d| !d.is_zero()), "{name}");
            std::fs::write(&file, &data[..data.len() / 2]).unwrap();
            assert!(super::look_file(&file).is_err(), "{name}, cut short");
            // Cut inside its last frame, it's all there but that: refused as well.
            for less in [1, 7, 40] {
                std::fs::write(&file, &data[..data.len() - less]).unwrap();
                assert!(super::look_file(&file).is_err(), "{name}, {less} bytes short");
            }
        }
        // What's stuck on after the audio does no harm: a tag of another kind, or nothing much.
        let flac = include_bytes!("testdata/ramp-16-44.flac");
        let whole = super::look(&own(flac)).unwrap();
        for (name, more) in [("an ID3v1 tag", [&b"TAG"[..], &[b' '; 125]].concat()), ("zeros", vec![0; 300])] {
            std::fs::write(&file, [&flac[..], &more].concat()).unwrap();
            let looked = super::look_file(&file).unwrap_or_else(|e| panic!("with {name} after it: {e:#}"));
            assert_eq!((looked.codec, looked.duration), (Codec::Flac, whole.duration), "with {name} after it");
        }
        // Nor does an ID3 tag in front of a FLAC file: it's FLAC still.
        let tag = [&b"ID3\x04\0\0\0\0\x02\x00"[..], &[0; 256]].concat();
        std::fs::write(&file, [&tag[..], flac].concat()).unwrap();
        let looked = super::look_file(&file).unwrap();
        assert_eq!((looked.codec, looked.bit_depth, looked.duration), (Codec::Flac, whole.bit_depth, whole.duration));
        let samples: Vec<f32> = super::file_decoder(&file).unwrap().collect();
        assert!(samples == super::decoder(super::Shared::from_bytes(flac.to_vec(), 0, None), true).unwrap().collect::<Vec<f32>>() && !samples.is_empty());
        // A WAV of the kind made for files over 4 GB is refused by its first bytes.
        for kind in [b"RF64", b"BW64"] {
            std::fs::write(&file, [&kind[..], &[0xff; 4], b"WAVEds64", &[0; 200_000]].concat()).unwrap();
            let e = super::look_file(&file).unwrap_err();
            assert!(format!("{e:#}").contains("over 4 GB"), "{e:#}");
            assert!(super::file_decoder(&file).is_err());
        }
        std::fs::write(&file, include_bytes!("testdata/opus.webm")).unwrap();
        assert_eq!(super::look_file(&file).unwrap().codec, Codec::Opus);
        std::fs::write(&file, vec![b'x'; 200_000]).unwrap();
        assert!(super::look_file(&file).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// When a server asks to be asked again: in seconds, or at a time of day.
    #[test]
    fn retry_after_is_read_as_seconds_or_a_date() {
        use std::time::{Duration, UNIX_EPOCH};
        let now = UNIX_EPOCH + Duration::from_secs(1_445_412_480);
        assert_eq!(super::retry_after_of("120", now), Some(Duration::from_secs(120)));
        assert_eq!(super::retry_after_of(" 0 ", now), Some(Duration::ZERO));
        // 07:28:00 that day is `now`.
        assert_eq!(super::retry_after_of("Wed, 21 Oct 2015 07:28:30 GMT", now), Some(Duration::from_secs(30)));
        assert_eq!(super::retry_after_of("Wed, 21 Oct 2015 07:28:00 GMT", now), Some(Duration::ZERO));
        assert_eq!(super::retry_after_of("Wed, 21 Oct 2015 07:00:00 GMT", now), Some(Duration::ZERO));
        assert_eq!(super::retry_after_of("Thu, 22 Oct 2015 07:28:00 GMT", now), Some(Duration::from_secs(86_400)));
        assert_eq!(super::retry_after_of("Tue, 01 Mar 2016 00:00:00 GMT", UNIX_EPOCH + Duration::from_secs(1_456_704_000)), Some(Duration::from_secs(86_400)));
        for not in ["", "soon", "-5", "99999999999999999999", "Wed, 21 Okt 2015 07:28:00 GMT", "Wed, 21 Oct 2015", "Wed, 21 Oct 9223372036854775807 07:28:00 GMT", "Wed, 9223372036854775807 Oct 2015 07:28:00 GMT", "Wed, 21 Oct 2015 9223372036854775807:28:00 GMT"] {
            assert_eq!(super::retry_after_of(not, now), None, "{not:?}");
        }
        let e = anyhow::Error::new(super::ComeBack { status: 429, after: Some(Duration::from_secs(7)) });
        assert_eq!(super::retry_after(&e), Some(Duration::from_secs(7)));
        assert!(super::unreached(&e) && !format!("{e:#}").contains("://"));
        assert_eq!(super::retry_after(&anyhow::anyhow!("no")), None);
    }

    fn own(data: &[u8]) -> std::sync::Arc<super::Shared> {
        let shared = super::Shared::source(data.len() as u64, super::opus_container(data), false);
        for i in 0..super::block_count(data.len() as u64) {
            let (a, b) = shared.range(i);
            shared.put(i, bytes::Bytes::copy_from_slice(&data[a as usize..=b as usize]));
        }
        shared
    }

    /// A mono WAV of 24-bit samples.
    fn wav24(rate: u32, samples: impl ExactSizeIterator<Item = i32>) -> Vec<u8> {
        let bytes = samples.len() as u32 * 3;
        let mut out = Vec::with_capacity(44 + bytes as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + bytes).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        // PCM, one channel.
        out.extend_from_slice(&[1, 0, 1, 0]);
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 3).to_le_bytes());
        out.extend_from_slice(&[3, 0, 24, 0]);
        out.extend_from_slice(b"data");
        out.extend_from_slice(&bytes.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes()[..3]);
        }
        out
    }

    /// The fixtures (ffmpeg's) and the WAV made here are ramps: sample `n` is `n - zero`
    /// steps of the smallest one its bit depth has, so any sample says where it is and
    /// whether a bit of it was lost.
    struct Ramp {
        name: &'static str,
        data: Vec<u8>,
        codec: crate::quality::Codec,
        bits: u32,
        rate: u32,
        frames: usize,
        zero: i32,
    }

    impl Ramp {
        fn at(&self, n: usize) -> f32 {
            (n as i32 - self.zero) as f32 / (1u32 << (self.bits - 1)) as f32
        }

        /// Which sample `value` is.
        fn frame_of(&self, value: f32) -> i64 {
            (value as f64 * (1u64 << (self.bits - 1)) as f64).round() as i64 + self.zero as i64
        }
    }

    fn ramps() -> Vec<Ramp> {
        use crate::quality::Codec;
        vec![
            Ramp { name: "FLAC 16/44.1", data: include_bytes!("testdata/ramp-16-44.flac").to_vec(), codec: Codec::Flac, bits: 16, rate: 44_100, frames: 26_460, zero: 16_384 },
            Ramp { name: "FLAC 24/96", data: include_bytes!("testdata/ramp-24-96.flac").to_vec(), codec: Codec::Flac, bits: 24, rate: 96_000, frames: 24_000, zero: 24_000 },
            Ramp { name: "ALAC 24/48", data: include_bytes!("testdata/ramp-24-48.m4a").to_vec(), codec: Codec::Alac, bits: 24, rate: 48_000, frames: 24_000, zero: 12_000 },
            Ramp { name: "WAV 24/48", data: wav24(48_000, (0..24_000).map(|n| n - 12_000)), codec: Codec::Wav, bits: 24, rate: 48_000, frames: 24_000, zero: 12_000 },
        ]
    }

    #[test]
    fn lossless_files_decode_to_the_sample_and_say_what_they_are() {
        for r in ramps() {
            let shared = own(&r.data);
            let looked = super::look(&shared).unwrap_or_else(|e| panic!("{}: {e:#}", r.name));
            assert_eq!((looked.codec, looked.bit_depth, looked.sample_rate), (r.codec, Some(r.bits), r.rate), "{}", r.name);
            assert_eq!(looked.duration, Some(Duration::from_secs_f64(r.frames as f64 / r.rate as f64)), "{}", r.name);
            // Looked at only: nothing stopped, and it plays after.
            assert!(!shared.cancelled(), "{}", r.name);
            let d = super::decoder(shared, false).unwrap();
            assert_eq!((d.channels().get(), d.sample_rate().get()), (1, r.rate), "{}", r.name);
            let samples: Vec<f32> = d.collect();
            assert_eq!(samples.len(), r.frames, "{}", r.name);
            // Every sample as it was encoded, to its last bit: nothing cut down to 16.
            for n in [0, 1, 2, r.frames / 3, r.frames - 1] {
                assert_eq!(samples[n], r.at(n), "{}: sample {n}", r.name);
            }
        }
    }

    #[test]
    fn lossless_files_seek_to_the_sample() {
        for r in ramps() {
            let shared = own(&r.data);
            // Opened as playback opens it from the top (not asked to seek), then sought in.
            let mut d = super::decoder(shared, false).unwrap();
            for to in [r.frames / 2, r.frames / 7, r.frames - 100, 0, r.frames * 3 / 4] {
                d.try_seek(Duration::from_secs_f64(to as f64 / r.rate as f64)).unwrap_or_else(|e| panic!("{}: seek to {to}: {e}", r.name));
                let got = r.frame_of(d.next().unwrap());
                // (The fast-forward to the spot counts in 32-bit seconds: a sample out at most.)
                assert!((got - to as i64).abs() <= 1, "{}: sought {to}, at {got}", r.name);
            }
        }
    }

    /// Large segments of a source's DASH stream are kept around the reader alone, as a large
    /// file's blocks are, by what they come to; small ones all stay. What they add up to has
    /// an end, as a file's size has.
    #[test]
    fn a_dash_streams_segments_are_kept_by_their_size() {
        let song = crate::dash::made::Made { rate: 8000, channels: 1, bits: 16, block: 500, frames: 50_000, per: 500, total: false, timed: true, seed: 1 };
        let buffer = |size: usize| {
            let track = std::sync::Arc::new(crate::dash::Track::new(&song.init()).unwrap());
            let shared = super::Shared::fragmented(song.starts(), Duration::from_millis(6250), track, false);
            let mut reader = super::StreamReader::new(shared.clone());
            for i in 0..100 {
                shared.take_in(i, size).unwrap();
                shared.put(i, bytes::Bytes::from_static(b"x"));
                reader.block_at(i).unwrap();
            }
            let held: Vec<usize> = shared.inner.lock().unwrap().blocks.iter().enumerate().filter(|(_, b)| b.is_some()).map(|(i, _)| i).collect();
            held
        };
        assert_eq!(buffer(100_000).len(), 100);
        // 10 MB each: four fit. (They go when the next one comes.)
        assert_eq!(buffer(10 * 1024 * 1024), [97, 98, 99]);
        assert_eq!(buffer(2 * 1024 * 1024), (95..100).collect::<Vec<_>>());

        let track = std::sync::Arc::new(crate::dash::Track::new(&song.init()).unwrap());
        let shared = super::Shared::fragmented(vec![0.0; 200], Duration::from_secs(200), track, false);
        for i in 0..128 {
            shared.take_in(i, super::FRAGMENT_MAX).unwrap();
            shared.put(i, bytes::Bytes::new());
            // (Fetched again after a seek back, it's no more audio than it was.)
            shared.take_in(i, super::FRAGMENT_MAX).unwrap();
        }
        assert!(shared.take_in(128, 1).is_err());
    }

    /// With segments so large that only those around the reader are kept, a song still plays
    /// to its end, and from anywhere after a seek, back to what was let go of too.
    #[tokio::test]
    async fn a_dash_stream_of_large_segments_plays_from_anywhere() {
        let song = crate::dash::made::Made { rate: 8000, channels: 1, bits: 16, block: 500, frames: 50_000, per: 1000, total: false, timed: true, seed: 3 };
        let on = crate::dash::made::Server::start(move |target, _| song.answer(&target[1..]));
        let dash = super::probe_dash(&format!("http://{}/song.mpd", on.addr), true).await.unwrap();
        let shared = super::Shared::fragmented(dash.starts.clone(), dash.length, dash.track.clone(), false);
        // As if one of 10 MB had come.
        shared.inner.lock().unwrap().largest = 10 * 1024 * 1024;
        tokio::spawn(super::download_fragments(dash.urls, true, shared.clone(), None));
        tokio::task::spawn_blocking(move || {
            let mut d = super::decoder(shared.clone(), false).unwrap();
            assert!(d.by_ref().eq(song.samples(0)));
            for to in [0, 30_250, 12_000, 49_999] {
                d.try_seek(Duration::from_secs_f64(to as f64 / 8000.0)).unwrap();
                assert!(d.by_ref().eq(song.samples(to)), "from {to}");
                assert!(shared.inner.lock().unwrap().blocks.iter().flatten().count() <= 5);
            }
            // Opened anew to seek, as playback does when its output changes.
            let mut d = super::decoder(shared, true).unwrap();
            d.try_seek(Duration::from_secs(4)).unwrap();
            assert!(d.eq(song.samples(32_000)));
        })
        .await
        .unwrap();
    }

    /// A segment, a manifest or an init segment larger than one can be is given up on as it's
    /// read, whatever its server says of its size.
    #[tokio::test]
    async fn a_dash_streams_parts_have_a_most_they_can_be() {
        use crate::dash::made::{Answer, Server};
        let on = Server::start(|target, _| Answer { endless: target == "/endless", ..Answer::ok(vec![b' '; 5000]) });
        let url = |path: &str| format!("http://{}{path}", on.addr);
        assert_eq!(super::fetch_whole(&url("/a"), true, 5000).await.unwrap().1.len(), 5000);
        for path in ["/a", "/endless"] {
            let e = super::fetch_whole(&url(path), true, 4999).await.unwrap_err();
            assert!(e.to_string().contains("more than") && !e.to_string().contains("127.0.0.1"), "{e:#}");
        }
    }

    #[test]
    fn the_flac_fixtures_have_no_seek_table() {
        for name in ["FLAC 16/44.1", "FLAC 24/96"] {
            let data = ramps().into_iter().find(|r| r.name == name).unwrap().data;
            let mut at = 4;
            loop {
                let (kind, len) = (data[at], u32::from_be_bytes([0, data[at + 1], data[at + 2], data[at + 3]]) as usize);
                assert_ne!(kind & 0x7f, 3, "{name} has a seek table");
                at += 4 + len;
                if kind & 0x80 != 0 {
                    break;
                }
            }
        }
    }

    #[test]
    fn what_isnt_audio_is_refused_whatever_it_is_called() {
        let page = [b"<!doctype html><html><body>Not found</body></html>".as_slice(), &[b' '; 4096]].concat();
        assert!(super::look(&own(&page)).is_err());
        assert!(super::look(&own(br#"{"error":"not available"}"#)).is_err());
        // A FLAC's first bytes and nothing after them.
        let cut = &include_bytes!("testdata/ramp-16-44.flac")[..42];
        assert!(super::look(&own(cut)).is_err());
        // Told by what's in it: the same bytes are FLAC, MP4 or WAV whatever their name was.
        assert_eq!(super::container(include_bytes!("testdata/ramp-16-44.flac")), Some(super::Container::Flac));
        assert_eq!(super::container(include_bytes!("testdata/ramp-24-48.m4a")), Some(super::Container::Mp4));
        assert_eq!(super::container(&wav24(48_000, 0..4)), Some(super::Container::Wav));
        assert_eq!(super::container(b"ID3\x04\0\0\0\0\0\0"), Some(super::Container::Mp3));
        assert_eq!(super::container(&page), None);
    }

    /// A `Content-Range` is taken only as `bytes a-b/total`, the range within the file.
    #[test]
    fn content_ranges_are_read_strictly() {
        use super::parse_content_range as read;
        assert_eq!(read("bytes 0-63/1000"), Some((0, 63, 1000)));
        assert_eq!(read(" bytes 64-999/1000 "), Some((64, 999, 1000)));
        assert_eq!(read("Bytes 0-63/1000"), Some((0, 63, 1000)), "the unit in any case");
        assert_eq!(read("BYTES 0-63/1000"), Some((0, 63, 1000)));
        for wrong in ["bytes 0-63/*", "bytes */1000", "bytes 0-1000/1000", "bytes 9-8/1000", "items 0-63/1000", "0-63/1000", "bytes 0-63", "bytes -1-63/1000", ""] {
            assert_eq!(read(wrong), None, "{wrong:?}");
        }
    }

    /// What a file holds is what its track says, wherever the track is: FLAC in an Ogg is
    /// FLAC and plays; Vorbis, in an Ogg or a WebM, isn't Opus, and isn't taken at all.
    #[test]
    fn a_file_is_what_it_holds_not_what_holds_it() {
        use crate::quality::Codec;
        let flac = include_bytes!("testdata/flac-16-44.oga");
        assert!(!super::opus_container(flac));
        let shared = own(flac);
        assert!(!shared.opus);
        let looked = super::look(&shared).unwrap();
        assert_eq!((looked.codec, looked.bit_depth, looked.sample_rate), (Codec::Flac, Some(16), 44_100));
        assert!(looked.duration.is_some_and(|d| d.abs_diff(Duration::from_millis(200)) < Duration::from_millis(5)), "{:?}", looked.duration);
        let d = super::decoder(shared, false).unwrap();
        assert_eq!((d.channels().get(), d.sample_rate().get()), (1, 44_100));
        assert_eq!(d.count(), 8_820);

        for (name, vorbis) in [("Ogg", &include_bytes!("testdata/vorbis.ogg")[..]), ("WebM", include_bytes!("testdata/vorbis.webm"))] {
            let shared = own(vorbis);
            assert!(super::look(&shared).is_err(), "Vorbis in {name} was taken");
            assert!(super::decoder(shared, false).is_err(), "Vorbis in {name} was opened");
        }
        assert!(!super::opus_container(include_bytes!("testdata/vorbis.ogg")));

        // Opus is Opus in either, as ever.
        let webm = include_bytes!("testdata/opus.webm");
        let ogg = crate::opus::webm_to_ogg(webm).unwrap();
        assert!(super::opus_container(webm) && super::opus_container(&ogg) && super::opus_container(&ogg[..64]));
        for opus in [&webm[..], &ogg] {
            let looked = super::look(&own(opus)).unwrap();
            assert_eq!((looked.codec, looked.bit_depth), (Codec::Opus, None));
        }
        // Too little of an Ogg to tell: not Opus by its being an Ogg.
        assert!(!super::opus_container(b"OggS\0\x02\0\0\0\0\0\0\0\0\0\0"));
        // ALAC in an MP4 isn't the AAC an MP4 mostly holds.
        assert_eq!(super::look(&own(include_bytes!("testdata/ramp-24-48.m4a"))).unwrap().codec, Codec::Alac);
    }

    /// A WAV of floating-point samples plays, and claims no bit depth: its 32 bits
    /// aren't a 32-bit file's.
    #[test]
    fn a_wav_of_floats_has_no_bit_depth() {
        let mut wav = b"RIFF".to_vec();
        let samples: Vec<u8> = (0..4_800).flat_map(|n| (n as f32 / 9_600.0).to_le_bytes()).collect();
        wav.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
        // Format 3 (floating point), one channel, 48 kHz, 4 bytes a sample.
        wav.extend_from_slice(b"WAVEfmt \x10\0\0\0\x03\0\x01\0");
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&192_000u32.to_le_bytes());
        wav.extend_from_slice(b"\x04\0\x20\0data");
        wav.extend_from_slice(&(samples.len() as u32).to_le_bytes());
        wav.extend_from_slice(&samples);
        let shared = own(&wav);
        let looked = super::look(&shared).unwrap();
        assert_eq!((looked.codec, looked.bit_depth, looked.sample_rate), (crate::quality::Codec::Wav, None, 48_000));
        assert_eq!(looked.duration, Some(Duration::from_millis(100)));
        let samples: Vec<f32> = super::decoder(shared, false).unwrap().collect();
        assert_eq!((samples.len(), samples[0], samples[2_400]), (4_800, 0.0, 0.25));
        // Whole-number samples of as many bits do say so.
        let looked = super::look(&own(&wav24(48_000, 0..4_800))).unwrap();
        assert_eq!((looked.codec, looked.bit_depth), (crate::quality::Codec::Wav, Some(24)));
    }

    /// A podcast's file is called by what its address ends in before any of it is read;
    /// once it's opened, by what it is.
    #[test]
    fn a_feeds_file_says_what_it_is_once_opened() {
        let data = include_bytes!("testdata/ramp-16-44.flac");
        let shared = super::Shared::feed(data.len() as u64, 600, false);
        for i in 0..super::block_count(data.len() as u64) {
            let (a, b) = shared.range(i);
            shared.put(i, bytes::Bytes::copy_from_slice(&data[a as usize..=b as usize]));
        }
        assert_eq!(shared.seen(), None);
        assert!(super::decoder(shared.clone(), false).is_ok());
        assert_eq!(shared.seen(), Some(crate::quality::Codec::Flac));
        // Only a feed's: any other was read before it was called anything.
        let shared = own(data);
        super::decoder(shared.clone(), false).unwrap();
        assert_eq!(shared.seen(), None);
    }

    /// A prefetch fetches a file's start; looking the file over reads what it needs and
    /// leaves the prefetch as it was: not stopped, and not fetching the rest.
    #[test]
    fn looking_a_file_over_leaves_its_prefetch_as_it_was() {
        let data = wav24(48_000, (0..400_000).map(|n| n % 1000));
        let shared = super::Shared::source(data.len() as u64, false, true);
        let n = super::block_count(data.len() as u64);
        assert!(n > super::HEAD_BLOCKS + 1);
        for i in 0..super::HEAD_BLOCKS {
            let (a, b) = shared.range(i);
            shared.put(i, bytes::Bytes::copy_from_slice(&data[a as usize..=b as usize]));
        }
        assert!(matches!(shared.claim(), super::Claim::Wait));
        let looked = super::look(&shared).unwrap();
        assert_eq!((looked.codec, looked.bit_depth), (crate::quality::Codec::Wav, Some(24)));
        assert!(!shared.cancelled());
        assert!(matches!(shared.claim(), super::Claim::Wait), "the rest is fetched before anything plays it");
        // Once it plays, the rest is fetched, and its reader leaving stops it as ever.
        let reader = super::StreamReader::new(shared.clone());
        assert!(matches!(shared.claim(), super::Claim::Block(i) if i == super::HEAD_BLOCKS));
        drop(reader);
        assert!(shared.cancelled());
    }

    /// A restored song's prefetch, paused partway in (`warm_at`): a peeking reader gets the
    /// block it reads past the prefetch's start, and that block only. Nothing more is
    /// fetched until it plays, and its leaving stops nothing.
    #[test]
    fn a_peek_past_a_prefetch_fetches_only_what_it_reads() {
        use std::io::{Read, Seek, SeekFrom};
        let n = super::HEAD_BLOCKS + 6;
        let total = super::FIRST + super::BLOCK * (n as u64 - 1);
        let shared = super::Shared::new(total, 0, None, false, true);
        for i in 0..super::HEAD_BLOCKS {
            let (a, b) = shared.range(i);
            shared.put(i, bytes::Bytes::from(vec![0; (b - a + 1) as usize]));
        }
        assert!(matches!(shared.claim(), super::Claim::Wait));
        let far = super::HEAD_BLOCKS + 3;
        let peek = std::thread::spawn({
            let shared = shared.clone();
            move || {
                let mut reader = super::StreamReader::peeking(shared.clone());
                reader.seek(SeekFrom::Start(shared.range(far).0)).unwrap();
                let mut byte = [0];
                reader.read_exact(&mut byte).unwrap();
                byte[0]
            }
        });
        let claimed = loop {
            match shared.claim() {
                super::Claim::Wait => std::thread::yield_now(),
                c => break c,
            }
        };
        assert!(matches!(claimed, super::Claim::Block(i) if i == far), "fetched another block than the one read");
        assert!(matches!(shared.claim(), super::Claim::Wait), "fetching more than the block read");
        let (a, b) = shared.range(far);
        shared.put(far, bytes::Bytes::from(vec![7; (b - a + 1) as usize]));
        assert_eq!(peek.join().unwrap(), 7);
        assert!(!shared.cancelled());
        assert!(matches!(shared.claim(), super::Claim::Wait), "fetching on after the peek");
        // Played, the rest comes, on from where it was paused.
        let _reader = super::StreamReader::new(shared.clone());
        assert!(matches!(shared.claim(), super::Claim::Block(i) if i == far + 1));
    }

    /// A peek that reads on and on past a prefetch's start, as a seek in a WebM with no
    /// index (`Cues`) scans forward: it gives up past its budget, having had only that many
    /// blocks fetched, and not the rest of the song.
    #[test]
    fn a_peek_scanning_forward_stops_at_its_budget() {
        use std::io::{Read, Seek, SeekFrom};
        let n = super::HEAD_BLOCKS + super::PEEK_BLOCKS + 10;
        let total = super::FIRST + super::BLOCK * (n as u64 - 1);
        let shared = super::Shared::new(total, 0, None, false, true);
        for i in 0..super::HEAD_BLOCKS {
            let (a, b) = shared.range(i);
            shared.put(i, bytes::Bytes::from(vec![0; (b - a + 1) as usize]));
        }
        let scan = std::thread::spawn({
            let shared = shared.clone();
            move || {
                let mut reader = super::StreamReader::peeking(shared.clone());
                reader.seek(SeekFrom::Start(shared.range(super::HEAD_BLOCKS).0)).unwrap();
                let mut out = Vec::new();
                reader.read_to_end(&mut out)
            }
        });
        let mut fetched = Vec::new();
        loop {
            match shared.claim() {
                super::Claim::Block(i) => {
                    let (a, b) = shared.range(i);
                    shared.put(i, bytes::Bytes::from(vec![1; (b - a + 1) as usize]));
                    fetched.push(i);
                }
                super::Claim::Wait if !scan.is_finished() => std::thread::yield_now(),
                _ => break,
            }
        }
        assert!(scan.join().unwrap().is_err(), "the scan read the whole song");
        let budget: Vec<usize> = (super::HEAD_BLOCKS..super::HEAD_BLOCKS + super::PEEK_BLOCKS).collect();
        assert_eq!(fetched, budget, "fetched past the peek's budget");
        assert!(matches!(shared.claim(), super::Claim::Wait), "fetching on after the peek gave up");
        assert!(!shared.cancelled());
    }

    /// Play opened a prefetch while a peek was still on it, and stopped (a skip) before
    /// the peek ended: the peek, the last reader to leave, stops the download.
    #[test]
    fn a_peek_outlasting_playback_stops_the_download() {
        let shared = super::Shared::new(super::FIRST + super::BLOCK * 8, 0, None, false, true);
        let peek = super::StreamReader::peeking(shared.clone());
        let play = super::StreamReader::new(shared.clone());
        drop(play);
        assert!(!shared.cancelled(), "stopped while the peek still reads");
        drop(peek);
        assert!(shared.cancelled(), "a peek left last kept the download going");
    }

    /// An HLS song's prefetch, paused at 0:30, gets the segment 0:30 is in, and only that.
    #[test]
    fn warming_an_hls_prefetch_at_its_position_fetches_that_segment() {
        // An ADTS frame: AAC-LC, 44.1 kHz stereo.
        let frame = |payload: usize| {
            let len = payload + 7;
            let mut f = vec![0xFF, 0xF1, (1 << 6) | (4 << 2), (2 << 6) | ((len >> 11) & 3) as u8, ((len >> 3) & 0xFF) as u8, (((len & 7) << 5) as u8) | 0x1F, 0xFC];
            f.resize(len, 0x21);
            f
        };
        let segment = bytes::Bytes::from(frame(100).repeat(4));
        let starts: Vec<f64> = (0..8).map(|k| k as f64 * 7.0).collect();
        let shared = super::Shared::segmented(starts, 56_000, None, true);
        for i in 0..super::HEAD_BLOCKS {
            shared.put(i, segment.clone());
        }
        let warm = std::thread::spawn({
            let shared = shared.clone();
            move || super::warm_at(&shared, Duration::from_secs(30))
        });
        let claimed = loop {
            match shared.claim() {
                super::Claim::Wait if !warm.is_finished() => std::thread::yield_now(),
                c => break c,
            }
        };
        assert!(matches!(claimed, super::Claim::Block(4)), "0:30 is in the segment from 0:28");
        shared.put(4, segment);
        warm.join().unwrap().unwrap();
        assert!(matches!(shared.claim(), super::Claim::Wait), "fetching more than that segment");
        assert!(!shared.cancelled());
    }

    /// Nor is anything fetched for a format whose seek would read most of the file.
    #[test]
    fn warming_an_mp4_prefetch_fetches_nothing() {
        let shared = super::Shared::new(super::FIRST + super::BLOCK * 8, 0, None, false, true);
        super::warm_at(&shared, Duration::from_secs(30)).unwrap();
        assert!(matches!(shared.claim(), super::Claim::Block(0)));
        assert!(matches!(shared.claim(), super::Claim::Block(1)));
        assert!(matches!(shared.claim(), super::Claim::Wait));
    }

    /// Paused, a live stream stops downloading once a minute of it is here, and goes on from
    /// there afterwards, skipping nothing.
    #[tokio::test]
    async fn a_paused_live_stream_stops_downloading() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        const LISTED: usize = 30;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let server = tokio::spawn({
            let (base, asked) = (base.clone(), asked.clone());
            async move {
                loop {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        request.push(socket.read_u8().await.unwrap());
                    }
                    let path = String::from_utf8_lossy(&request).split(' ').nth(1).unwrap()[1..].to_owned();
                    let body = if path == "list" {
                        let segments: String = (0..LISTED).map(|i| format!("#EXTINF:1.0,\n{base}/{i}\n")).collect();
                        format!("#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:0\n{segments}#EXT-X-ENDLIST\n")
                    } else {
                        asked.fetch_add(1, Ordering::Relaxed);
                        path
                    };
                    let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    let _ = socket.write_all(answer.as_bytes()).await;
                }
            }
        });
        let shared = super::Shared::live(None);
        let live = shared.live.clone().unwrap();
        let media = super::Media::LiveHls(Box::new(super::LiveHls {
            media_url: format!("{base}/list"),
            media_sequence: 0,
            target_duration_s: 1.0,
            initial_segments: (0..3).map(|i| format!("{base}/{i}")).collect(),
            transport_stream: false,
        }));
        let download = tokio::spawn(super::download(reqwest::Client::builder().no_proxy().build().unwrap(), media, String::new(), shared, None));
        tokio::time::sleep(Duration::from_millis(4000)).await;
        assert_eq!(asked.load(Ordering::Relaxed), super::MAX_LIVE_SEGMENTS, "it downloaded on while paused");
        let played = tokio::task::spawn_blocking(move || {
            let mut out = Vec::new();
            while let Some(seg) = live.pop().unwrap() {
                out.push(String::from_utf8_lossy(&seg).into_owned());
            }
            out
        });
        let played = tokio::time::timeout(Duration::from_secs(15), played).await.expect("it didn't play through").unwrap();
        assert_eq!(played, (0..LISTED).map(|i| i.to_string()).collect::<Vec<_>>());
        download.await.unwrap();
        server.abort();
    }

    #[test]
    fn a_live_stream_that_starts_over_is_followed() {
        // Nothing new, new ones, and ones missed while paused.
        assert_eq!(super::resumes_at(100, 90, 10), 100);
        assert_eq!(super::resumes_at(100, 95, 10), 100);
        assert_eq!(super::resumes_at(100, 400, 10), 100);
        // An older copy of the playlist, then one counting from the beginning again.
        assert_eq!(super::resumes_at(100, 85, 10), 100);
        assert_eq!(super::resumes_at(100, 0, 10), 7);
        assert_eq!(super::resumes_at(100, 0, 0), 100);
    }

    /// Plays a broadcast whose playlist keeps answering but stops moving, `refreshed` being
    /// what looking it up afresh gives: how it went, and how often it was looked up.
    async fn play_standing_still(refreshed: fn() -> anyhow::Result<super::Media>) -> (std::sync::Arc<super::Shared>, usize) {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn({
            let base = base.clone();
            async move {
                loop {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        request.push(socket.read_u8().await.unwrap());
                    }
                    let body = format!("#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:0\n#EXTINF:1.0,\n{base}/0\n");
                    let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    let _ = socket.write_all(answer.as_bytes()).await;
                }
            }
        });
        let shared = super::Shared::live(None);
        let media = super::Media::LiveHls(Box::new(super::LiveHls {
            media_url: format!("{base}/list"),
            media_sequence: 0,
            target_duration_s: 1.0,
            initial_segments: vec![format!("{base}/0")],
            transport_stream: false,
        }));
        let asked = Arc::new(AtomicUsize::new(0));
        let refresh: super::Refresh = Arc::new({
            let asked = asked.clone();
            move || {
                asked.fetch_add(1, Ordering::Relaxed);
                Box::pin(async move { refreshed() })
            }
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let download = super::download(client, media, String::new(), shared.clone(), Some(refresh));
        tokio::time::timeout(Duration::from_secs(30), download).await.expect("it waited on");
        server.abort();
        (shared, asked.load(Ordering::Relaxed))
    }

    /// One that stops moving is looked up afresh, and fails if that doesn't help, rather than
    /// leave the player waiting for good.
    #[tokio::test]
    async fn a_live_playlist_that_stands_still_fails() {
        let (shared, asked) = play_standing_still(|| anyhow::bail!("no other")).await;
        let live = shared.live.clone().unwrap();
        assert_eq!(asked, 2);
        assert!(live.pop().unwrap().is_some(), "what had come still plays");
        assert!(live.pop().is_err());
        assert!(shared.error().is_some_and(|e| e.contains("nothing new")));
    }

    /// Looked up afresh, it's a recording: the broadcast is over, which is no failure.
    #[tokio::test]
    async fn a_broadcast_thats_a_recording_by_now_ends() {
        let (shared, asked) = play_standing_still(|| Ok(super::Media::File(String::new()))).await;
        let live = shared.live.clone().unwrap();
        assert_eq!(asked, 1);
        assert!(live.pop().unwrap().is_some(), "what had come still plays");
        assert!(live.pop().unwrap().is_none());
        assert!(shared.error().is_none());
    }

    /// A restored song's prefetch can wait hours for Play, past its URL's expiry: it asks
    /// nothing more meanwhile, and once it plays, the rest comes from a fresh URL.
    #[tokio::test]
    async fn a_prefetch_held_past_its_url_expiry_plays_from_a_fresh_one() {
        use std::io::Read;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let total = super::FIRST + super::BLOCK * 3;
        let data: Arc<Vec<u8>> = Arc::new((0..total).map(|i| (i % 251) as u8).collect());
        let asked = Arc::new(AtomicUsize::new(0));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn({
            let (data, asked) = (data.clone(), asked.clone());
            async move {
                loop {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let (data, asked) = (data.clone(), asked.clone());
                    tokio::spawn(async move {
                        let mut request = Vec::new();
                        while !request.ends_with(b"\r\n\r\n") {
                            let mut chunk = [0; 1024];
                            match socket.read(&mut chunk).await {
                                Ok(0) | Err(_) => return,
                                Ok(n) => request.extend_from_slice(&chunk[..n]),
                            }
                        }
                        asked.fetch_add(1, Ordering::Relaxed);
                        let line = String::from_utf8_lossy(&request).lines().next().unwrap_or_default().to_owned();
                        // The old URL has expired; the fresh one serves the asked range.
                        let range = line.split("range=").nth(1).and_then(|r| r.split_whitespace().next()).and_then(|r| r.split_once('-'));
                        let body = match range.filter(|_| line.contains("/fresh")) {
                            Some((a, b)) => data[a.parse::<usize>().unwrap()..=b.parse::<usize>().unwrap()].to_vec(),
                            None => {
                                let _ = socket.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                                return;
                            }
                        };
                        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                        let _ = socket.write_all(head.as_bytes()).await;
                        let _ = socket.write_all(&body).await;
                    });
                }
            }
        });
        let refreshes = Arc::new(AtomicUsize::new(0));
        let refresh: super::Refresh = Arc::new({
            let (refreshes, fresh) = (refreshes.clone(), format!("{base}/fresh?test=1"));
            move || {
                refreshes.fetch_add(1, Ordering::Relaxed);
                let fresh = fresh.clone();
                Box::pin(async move { Ok(super::Media::File(fresh)) })
            }
        });
        // Its start, fetched at launch.
        let shared = super::Shared::new(total, 0, None, false, true);
        for i in 0..super::HEAD_BLOCKS {
            let (a, b) = shared.range(i);
            shared.put(i, bytes::Bytes::copy_from_slice(&data[a as usize..=b as usize]));
        }
        let download = tokio::spawn(super::download(
            reqwest::Client::builder().no_proxy().build().unwrap(),
            super::Media::File(format!("{base}/old?test=1")), String::new(), shared.clone(), Some(refresh),
        ));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(asked.load(Ordering::Relaxed), 0, "a held prefetch asked for more");
        let played = tokio::task::spawn_blocking({
            let shared = shared.clone();
            move || {
                let mut out = Vec::new();
                super::StreamReader::new(shared).read_to_end(&mut out).map(|_| out)
            }
        });
        let played = tokio::time::timeout(Duration::from_secs(10), played).await.expect("it didn't play through").unwrap().unwrap();
        server.abort();
        download.abort();
        assert!(played == *data, "it played other bytes than the file's");
        assert!(refreshes.load(Ordering::Relaxed) >= 1);
    }

    /// A real podcast's newest episode played the way an RSS episode is: found past its
    /// tracking redirects, downloaded in `Range` requests, decoded as MP3, seeked.
    /// `cargo test --release -- --ignored feed_file_live --nocapture`
    #[tokio::test]
    #[ignore]
    async fn feed_file_live() {
        let (http, ua) = (reqwest::Client::new(), crate::webmusic::UA);
        let rss = http.get("https://feeds.npr.org/510289/podcast.xml").header("User-Agent", ua).send().await.unwrap().text().await.unwrap();
        let tag = &rss[rss.find("<enclosure").unwrap()..];
        let url = tag[tag.find(" url=\"").unwrap() + 6..].split('"').next().unwrap().replace("&amp;", "&");
        let (file, size) = super::probe_feed(&http, &url, ua).await.unwrap();
        println!("{url}\n  -> {file}: {size} bytes");
        let shared = super::Shared::feed(size, 0, false);
        let t = Instant::now();
        super::download(http, super::Media::Feed(file), ua.to_owned(), shared.clone(), None).await;
        assert!(shared.error().is_none(), "{:?}", shared.error());
        println!("  downloaded in {:?}", t.elapsed());
        let mut d = super::decoder(shared.clone(), true).unwrap();
        let (ch, rate) = (d.channels().get() as usize, d.sample_rate().get() as usize);
        let secs = d.by_ref().count() as f64 / (ch * rate) as f64;
        println!("  {ch} ch {rate} Hz, {secs:.1} s");
        assert!(secs > 60.0, "too short: {secs} s");
        let mut d = super::decoder(shared, true).unwrap();
        let half = Duration::from_secs_f64(secs / 2.0);
        let t = Instant::now();
        d.try_seek(half).unwrap();
        println!("  seek to {:.1} s took {:?}", half.as_secs_f64(), t.elapsed());
        let left = d.count() as f64 / (ch * rate) as f64;
        println!("  {left:.1} s left");
        // Coarse: an estimate from the bitrate.
        assert!((left - (secs - half.as_secs_f64())).abs() < 5.0, "seek off");
    }
}
