//! egui loaders for `https://` thumbnails: the download (on the backend runtime), and
//! the textures made from them, kept under a memory budget.
//!
//! Reusing the backend's reqwest client avoids a second HTTP/TLS stack in the binary.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::load::{Bytes, BytesLoadResult, BytesLoader, BytesPoll, ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint, SizedTexture, TextureLoadResult, TextureLoader, TexturePoll};
use egui::{ColorImage, TextureHandle, TextureOptions, Vec2};

use crate::backend::Backend;

/// A failed download is tried again when it's next needed after this long.
const RETRY_AFTER: Duration = Duration::from_secs(30);
/// Thumbnails up to this size are also kept on disk, so the next launch shows them at
/// once (the account picture, playlist covers, the home feed).
const DISK_MAX_FILE: usize = 256 * 1024;
/// The disk cache is trimmed to this, oldest first, at launch.
const DISK_BUDGET: u64 = 64 * 1024 * 1024;
/// A page full of covers doesn't ask for them all at once.
const MAX_DOWNLOADS: usize = 16;
/// Cap parallel raster decodes so fast scrolls stay smooth without saturating CPU cores.
const MAX_DECODES: usize = 4;
/// Downloaded pictures not made into textures yet, kept in memory.
const BYTES_BUDGET: usize = 32 * 1024 * 1024;
/// Decoded RGBA buffers waiting for GPU upload, kept in memory.
const DECODED_BUDGET: usize = 32 * 1024 * 1024;

enum Entry {
    Pending(u64),
    Ready(Arc<[u8]>, Option<String>),
    Failed(String, Instant),
}

#[derive(Default)]
struct BytesState {
    next_token: u64,
    entries: HashMap<String, Entry>,
}

fn is_http(uri: &str) -> bool {
    uri.starts_with("https://") || uri.starts_with("http://")
}

/// The most a picture may be: far over any cover or theme picture, and short of what an
/// answer that never ends would take of memory.
const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;

/// The picture at `uri` and its type, read no further than `max` bytes.
async fn fetch(http: &reqwest::Client, uri: &str, max: usize) -> Result<(Vec<u8>, Option<String>), String> {
    let mut resp = http.get(uri).send().await.map_err(|e| e.to_string())?;
    // Not 2xx, a redirect included where the client doesn't follow them.
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let mime = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let too_large = || format!("larger than {max} bytes");
    if resp.content_length().is_some_and(|len| len > max as u64) {
        return Err(too_large());
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > max {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, mime))
}

/// A downloaded song's cover, read from its file: this and the song's id.
pub const FILE_COVER: &str = "song-cover://";

pub struct HttpImages {
    backend: Backend,
    cache: Arc<Mutex<BytesState>>,
    dir: std::path::PathBuf,
    /// Downloads wait for one of these.
    turns: Arc<tokio::sync::Semaphore>,
}

impl HttpImages {
    pub fn new(backend: Backend) -> Self {
        let dir = backend.data_dir().join("thumbs");
        let _ = std::fs::create_dir_all(&dir);
        trim(&dir);
        Self { backend, cache: Default::default(), dir, turns: Arc::new(tokio::sync::Semaphore::new(MAX_DOWNLOADS)) }
    }
}

/// A download's outcome, unless `uri` was forgotten or superseded while in flight.
/// Pictures that never become a texture (one that can't be decoded) would otherwise stay:
/// past the budget, others go. One still wanted just comes again, mostly from the disk.
fn store(cache: &Mutex<BytesState>, uri: &str, token: u64, entry: Entry) -> bool {
    let mut state = cache.lock().unwrap();
    if !matches!(state.entries.get(uri), Some(Entry::Pending(t)) if *t == token) {
        return false;
    }
    state.entries.insert(uri.to_owned(), entry);
    let mut total: usize = state.entries.values().map(|e| if let Entry::Ready(b, _) = e { b.len() } else { 0 }).sum();
    if total <= BYTES_BUDGET {
        return true;
    }
    state.entries.retain(|k, e| {
        let Entry::Ready(b, _) = e else { return true };
        if total <= BYTES_BUDGET || k == uri {
            return true;
        }
        total -= b.len();
        false
    });
    true
}

/// Where `uri` is kept on disk. Thumbnail URLs change when the picture does.
fn disk_path(dir: &std::path::Path, uri: &str) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    uri.hash(&mut h);
    dir.join(format!("{:016x}", h.finish()))
}

/// Keep the disk cache under its budget, dropping the least recently used files.
fn trim(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<_> = rd
        .flatten()
        .filter_map(|f| {
            let m = f.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), f.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, path) in files {
        if total <= DISK_BUDGET {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= len;
        }
    }
}

impl BytesLoader for HttpImages {
    fn id(&self) -> &str {
        egui::generate_loader_id!(HttpImages)
    }

    fn load(&self, _ctx: &egui::Context, uri: &str) -> BytesLoadResult {
        if !is_http(uri) && !uri.starts_with(FILE_COVER) {
            return Err(LoadError::NotSupported);
        }
        let mut state = self.cache.lock().unwrap();
        match state.entries.get(uri) {
            Some(Entry::Ready(bytes, mime)) => {
                return Ok(BytesPoll::Ready {
                    size: None,
                    bytes: Bytes::Shared(bytes.clone()),
                    mime: mime.clone(),
                });
            }
            Some(Entry::Pending(_)) => return Ok(BytesPoll::Pending { size: None }),
            Some(Entry::Failed(e, at)) if at.elapsed() < RETRY_AFTER => return Err(LoadError::Loading(e.clone())),
            Some(Entry::Failed(..)) | None => {}
        }
        state.next_token += 1;
        let token = state.next_token;
        state.entries.insert(uri.to_owned(), Entry::Pending(token));
        drop(state);

        let (http, cache, uri, backend) =
            (self.backend.http(), self.cache.clone(), uri.to_owned(), self.backend.clone());
        let turns = self.turns.clone();
        let file = disk_path(&self.dir, &uri);
        self.backend.spawn(async move {
            // From the song's file, which is kept anyway: not copied to the disk cache.
            if let Some(id) = uri.strip_prefix(FILE_COVER).map(str::to_owned) {
                let entry = match tokio::task::spawn_blocking(move || crate::downloads::cover(&id)).await {
                    Ok(Some(bytes)) => Entry::Ready(Arc::from(bytes), None),
                    _ => Entry::Failed("no cover in the file".into(), Instant::now()),
                };
                if store(&cache, &uri, token, entry) {
                    backend.wake();
                }
                return;
            }
            let disk_read = tokio::task::spawn_blocking({
                let file = file.clone();
                move || -> Option<Vec<u8>> {
                    let bytes = std::fs::read(&file).ok()?;
                    // Touch it, so trimming drops pictures that aren't used any more.
                    let _ = std::fs::File::options().write(true).open(&file).and_then(|f| f.set_modified(std::time::SystemTime::now()));
                    Some(bytes)
                }
            })
            .await;
            if let Ok(Some(bytes)) = disk_read {
                if store(&cache, &uri, token, Entry::Ready(Arc::from(bytes), None)) {
                    backend.wake();
                }
                return;
            }
            let res = async {
                let _turn = turns.acquire().await;
                // A theme's picture as the site's other files are asked for: never followed elsewhere.
                let http = if crate::themes_site::owns(&uri) { crate::themes_site::client(Duration::from_secs(20)).map_err(|e| e.to_string())? } else { http };
                fetch(&http, &uri, MAX_IMAGE_BYTES).await
            }
            .await;
            let mut to_disk = None;
            let entry = match res {
                Ok((bytes, mime)) => {
                    if bytes.len() <= DISK_MAX_FILE {
                        to_disk = Some(bytes.clone());
                    }
                    Entry::Ready(Arc::from(bytes), mime)
                }
                Err(e) => Entry::Failed(e, Instant::now()),
            };
            if store(&cache, &uri, token, entry) {
                backend.wake();
            }
            if let Some(bytes) = to_disk {
                tokio::task::spawn_blocking(move || {
                    let _ = std::fs::write(&file, &bytes);
                });
            }
        });
        Ok(BytesPoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().unwrap().entries.remove(uri);
    }

    fn forget_all(&self) {
        self.cache.lock().unwrap().entries.clear();
    }

    fn byte_size(&self) -> usize {
        self.cache
            .lock()
            .unwrap()
            .entries
            .values()
            .map(|e| match e {
                Entry::Ready(b, _) => b.len(),
                _ => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.cache.lock().unwrap().entries.values().any(|e| matches!(e, Entry::Pending(_)))
    }
}

type SpawnFn = Arc<dyn Fn(std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>) + Send + Sync>;

enum DecodedEntry {
    Pending(u64),
    Ready { image: Arc<ColorImage>, bytes: usize, seq: u64 },
    Failed(String, Instant),
}

#[derive(Default)]
struct DecodeState {
    next_token: u64,
    seq: u64,
    total_bytes: usize,
    entries: HashMap<String, DecodedEntry>,
}

/// Decodes `https://` and `song-cover://` images on tokio's blocking thread pool instead
/// of spawning an OS thread per cover on the UI scroll path, keeping decoded buffers under
/// [`DECODED_BUDGET`] until [`Textures`] uploads and forgets them.
pub struct AsyncImages {
    spawn: SpawnFn,
    wake: Arc<dyn Fn() + Send + Sync>,
    cache: Arc<Mutex<DecodeState>>,
    turns: Arc<tokio::sync::Semaphore>,
}

impl AsyncImages {
    pub fn new(backend: Backend) -> Self {
        let spawn_backend = backend.clone();
        Self::with_hooks(
            Arc::new(move |fut| spawn_backend.spawn(fut)),
            Arc::new(move || backend.wake()),
        )
    }

    fn with_hooks(spawn: SpawnFn, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            spawn,
            wake,
            cache: Default::default(),
            turns: Arc::new(tokio::sync::Semaphore::new(MAX_DECODES)),
        }
    }
}

fn normalize_uri(uri: &str) -> &str {
    egui::decode_animated_image_uri(uri).map_or(uri, |(base, _)| base)
}

fn decode_image(bytes: &[u8]) -> Result<Arc<ColorImage>, String> {
    egui_extras::image::load_image_bytes(bytes)
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

fn evict_decoded(state: &mut DecodeState, keep_uri: &str) {
    if state.total_bytes <= DECODED_BUDGET {
        return;
    }
    let mut old: Vec<(u64, String)> = state
        .entries
        .iter()
        .filter_map(|(k, e)| match e {
            DecodedEntry::Ready { seq, .. } if k != keep_uri => Some((*seq, k.clone())),
            _ => None,
        })
        .collect();
    old.sort_unstable();
    for (_, key) in old {
        if state.total_bytes <= DECODED_BUDGET {
            break;
        }
        if let Some(DecodedEntry::Ready { bytes, .. }) = state.entries.remove(&key) {
            state.total_bytes -= bytes;
        }
    }
}

fn store_decoded(state: &Mutex<DecodeState>, uri: &str, token: u64, result: Result<Arc<ColorImage>, String>) -> bool {
    let mut state = state.lock().unwrap();
    if !matches!(state.entries.get(uri), Some(DecodedEntry::Pending(t)) if *t == token) {
        return false;
    }
    state.entries.retain(|_, e| !matches!(e, DecodedEntry::Failed(_, at) if at.elapsed() >= RETRY_AFTER));
    match result {
        Ok(image) => {
            let bytes = image.pixels.len() * std::mem::size_of::<egui::Color32>();
            state.seq += 1;
            let seq = state.seq;
            state.entries.insert(uri.to_owned(), DecodedEntry::Ready { image, bytes, seq });
            state.total_bytes += bytes;
            evict_decoded(&mut state, uri);
        }
        Err(err) => {
            state.entries.insert(uri.to_owned(), DecodedEntry::Failed(err, Instant::now()));
        }
    }
    true
}

impl ImageLoader for AsyncImages {
    fn id(&self) -> &str {
        egui::generate_loader_id!(AsyncImages)
    }

    fn load(&self, ctx: &egui::Context, uri: &str, _size_hint: SizeHint) -> ImageLoadResult {
        let uri = normalize_uri(uri);
        if !is_http(uri) && !uri.starts_with(FILE_COVER) {
            return Err(LoadError::NotSupported);
        }
        {
            let mut state = self.cache.lock().unwrap();
            let next_seq = state.seq + 1;
            match state.entries.get_mut(uri) {
                Some(DecodedEntry::Ready { image, seq, .. }) => {
                    *seq = next_seq;
                    let image = image.clone();
                    state.seq = next_seq;
                    return Ok(ImagePoll::Ready { image });
                }
                Some(DecodedEntry::Pending(_)) => return Ok(ImagePoll::Pending { size: None }),
                Some(DecodedEntry::Failed(e, at)) if at.elapsed() < RETRY_AFTER => {
                    return Err(LoadError::Loading(e.clone()));
                }
                Some(DecodedEntry::Failed(..)) | None => {}
            }
        }
        let bytes = match ctx.try_load_bytes(uri)? {
            BytesPoll::Ready { bytes, .. } => bytes,
            BytesPoll::Pending { size } => return Ok(ImagePoll::Pending { size }),
        };
        let token = {
            let mut state = self.cache.lock().unwrap();
            let next_seq = state.seq + 1;
            match state.entries.get_mut(uri) {
                Some(DecodedEntry::Ready { image, seq, .. }) => {
                    *seq = next_seq;
                    let image = image.clone();
                    state.seq = next_seq;
                    return Ok(ImagePoll::Ready { image });
                }
                Some(DecodedEntry::Pending(_)) => return Ok(ImagePoll::Pending { size: None }),
                Some(DecodedEntry::Failed(..)) | None => {
                    state.next_token += 1;
                    let token = state.next_token;
                    state.entries.insert(uri.to_owned(), DecodedEntry::Pending(token));
                    token
                }
            }
        };

        let (cache, uri, wake, turns) =
            (self.cache.clone(), uri.to_owned(), self.wake.clone(), self.turns.clone());
        (self.spawn)(Box::pin(async move {
            let _turn = turns.acquire().await;
            let res = tokio::task::spawn_blocking(move || decode_image(&bytes))
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            if store_decoded(&cache, &uri, token, res) {
                wake();
            }
        }));
        Ok(ImagePoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        let uri = normalize_uri(uri);
        let mut state = self.cache.lock().unwrap();
        if let Some(DecodedEntry::Ready { bytes, .. }) = state.entries.remove(uri) {
            state.total_bytes -= bytes;
        }
    }

    fn forget_all(&self) {
        let mut state = self.cache.lock().unwrap();
        state.entries.clear();
        state.total_bytes = 0;
    }

    fn byte_size(&self) -> usize {
        self.cache.lock().unwrap().total_bytes
    }

    fn has_pending(&self) -> bool {
        self.cache.lock().unwrap().entries.values().any(|e| matches!(e, DecodedEntry::Pending(_)))
    }
}

/// GPU memory the thumbnails may keep before the least recently drawn are dropped.
const TEXTURE_BUDGET: usize = 64 * 1024 * 1024;
/// A big picture (now playing's cover, a banner: 3.5 MB at 960 px) not drawn for this
/// long is dropped even under the budget: one per song played would otherwise pile up
/// until it. It comes back from the disk cache when it's next shown.
const BIG: usize = 1024 * 1024;
const BIG_UNUSED: Duration = Duration::from_secs(30);
/// Small covers also become stale after a few minutes without being drawn.
const UNUSED: Duration = Duration::from_secs(4 * 60);

struct Texture {
    handle: TextureHandle,
    options: TextureOptions,
    size: Vec2,
    bytes: usize,
    last_used: u64,
    /// When it was last drawn.
    drawn: Instant,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct TextureKey {
    uri: String,
    size_hint: Option<SizeHint>,
}

impl TextureKey {
    fn new(uri: &str, size_hint: SizeHint) -> Self {
        Self { uri: uri.to_owned(), size_hint: uri.starts_with(FILE_COVER).then_some(size_hint) }
    }
}

#[derive(Default)]
struct TextureState {
    pass: u64,
    total_bytes: usize,
    cache: HashMap<TextureKey, Texture>,
}

/// Run age-based cleanup once a second; ordinary passes only check the cached byte total.
const TEXTURE_SWEEP_PASSES: u64 = 60;

/// Texture loader for `https://` images (and bundled previews). Unlike egui's default one it drops the
/// downloaded and decoded copies once the texture exists (only the GPU copy is
/// needed), and it keeps the textures under [`TEXTURE_BUDGET`] by evicting the ones
/// not drawn for longest, so browsing for hours doesn't grow without bound and nothing
/// on screen is ever thrown away.
#[derive(Default)]
pub struct Textures {
    state: Mutex<TextureState>,
}

impl TextureLoader for Textures {
    fn id(&self) -> &str {
        egui::generate_loader_id!(Textures)
    }

    fn load(&self, ctx: &egui::Context, uri: &str, options: TextureOptions, size_hint: SizeHint) -> TextureLoadResult {
        // Also the bundled icon and theme pictures: egui's own loader would keep each one decoded, as
        // well as its texture, until the app closes.
        if !is_http(uri) && !uri.starts_with(FILE_COVER) && !uri.starts_with("bytes://app-icon/") && !uri.starts_with("bytes://theme/") {
            return Err(LoadError::NotSupported);
        }
        {
            let mut state = self.state.lock().unwrap();
            let pass = state.pass;
            let key = TextureKey::new(uri, size_hint);
            if let Some(t) = state.cache.get_mut(&key).filter(|t| t.options == options) {
                t.last_used = pass;
                t.drawn = Instant::now();
                return Ok(TexturePoll::Ready { texture: SizedTexture::new(t.handle.id(), t.size) });
            }
        }
        match ctx.try_load_image(uri, size_hint)? {
            ImagePoll::Pending { size } => Ok(TexturePoll::Pending { size }),
            ImagePoll::Ready { image } => {
                let image = if uri.starts_with(FILE_COVER) {
                    match downscaled_size(image.size, size_hint) {
                        Some(size) => Arc::new(downscale_cover(&image, size)),
                        None => image,
                    }
                } else {
                    image
                };
                let size = image.source_size;
                let handle = ctx.load_texture(uri, image, options);
                let texture = SizedTexture::new(handle.id(), size);
                let bytes = handle.byte_size();
                let loaders = ctx.loaders();
                for l in loaders.bytes.lock().iter() {
                    l.forget(uri);
                }
                for l in loaders.image.lock().iter() {
                    l.forget(uri);
                }
                let mut state = self.state.lock().unwrap();
                let last_used = state.pass;
                if let Some(previous) = state.cache.insert(TextureKey::new(uri, size_hint), Texture { handle, options, size, bytes, last_used, drawn: Instant::now() }) {
                    state.total_bytes -= previous.bytes;
                }
                state.total_bytes += bytes;
                Ok(TexturePoll::Ready { texture })
            }
        }
    }

    fn forget(&self, uri: &str) {
        let mut state = self.state.lock().unwrap();
        let mut removed = 0;
        state.cache.retain(|key, t| {
            let keep = key.uri != uri;
            if !keep {
                removed += t.bytes;
            }
            keep
        });
        state.total_bytes -= removed;
    }

    fn forget_all(&self) {
        let mut state = self.state.lock().unwrap();
        state.cache.clear();
        state.total_bytes = 0;
    }

    fn end_pass(&self, pass_index: u64) {
        let mut state = self.state.lock().unwrap();
        state.pass = pass_index;
        if pass_index.is_multiple_of(TEXTURE_SWEEP_PASSES) {
            let mut removed = 0usize;
            state.cache.retain(|_, t| {
                let unused_for = t.drawn.elapsed();
                let keep = if t.bytes >= BIG { unused_for < BIG_UNUSED } else { unused_for < UNUSED };
                if !keep { removed += t.bytes; }
                keep
            });
            state.total_bytes -= removed;
        }
        if state.total_bytes <= TEXTURE_BUDGET {
            return;
        }
        // Oldest first; anything drawn in the last couple of frames stays.
        let mut old: Vec<(u64, TextureKey)> = state.cache.iter().filter(|(_, t)| t.last_used + 2 < pass_index).map(|(k, t)| (t.last_used, k.clone())).collect();
        old.sort_unstable();
        for (_, key) in old {
            if state.total_bytes <= TEXTURE_BUDGET * 3 / 4 {
                break;
            }
            if let Some(t) = state.cache.remove(&key) {
                state.total_bytes -= t.bytes;
            }
        }
    }

    fn byte_size(&self) -> usize {
        self.state.lock().unwrap().total_bytes
    }
}

#[cfg(test)]
mod cache_tests {
    use super::{BIG, TEXTURE_BUDGET, Texture, TextureKey, TextureLoader, Textures};
    use egui::load::SizeHint;
    use egui::{Color32, ColorImage, TextureOptions};
    use std::time::Instant;

    fn key(name: &str) -> TextureKey {
        TextureKey::new(name, SizeHint::default())
    }

    fn insert(textures: &Textures, ctx: &egui::Context, name: &str, bytes: usize, last_used: u64) {
        let handle = ctx.load_texture(name, ColorImage::filled([1, 1], Color32::WHITE), TextureOptions::LINEAR);
        let size = egui::Vec2::splat(1.0);
        let mut state = textures.state.lock().unwrap();
        state.total_bytes += bytes;
        state.cache.insert(key(name), Texture { handle, options: TextureOptions::LINEAR, size, bytes, last_used, drawn: Instant::now() - super::BIG_UNUSED - std::time::Duration::from_secs(1) });
    }

    #[test]
    fn byte_total_tracks_forget_and_eviction() {
        let ctx = egui::Context::default();
        let textures = Textures::default();
        insert(&textures, &ctx, "first", BIG, 0);
        insert(&textures, &ctx, "second", BIG, 0);
        assert_eq!(TextureLoader::byte_size(&textures), BIG * 2);
        TextureLoader::forget(&textures, "first");
        assert_eq!(TextureLoader::byte_size(&textures), BIG);
        TextureLoader::forget_all(&textures);
        assert_eq!(TextureLoader::byte_size(&textures), 0);

        insert(&textures, &ctx, "old-a", TEXTURE_BUDGET / 2, 0);
        insert(&textures, &ctx, "old-b", TEXTURE_BUDGET / 2, 1);
        insert(&textures, &ctx, "current", TEXTURE_BUDGET / 4, 99);
        TextureLoader::end_pass(&textures, 100);
        assert!(TextureLoader::byte_size(&textures) <= TEXTURE_BUDGET * 3 / 4);
        assert!(textures.state.lock().unwrap().cache.contains_key(&key("current")));
    }

    #[test]
    fn periodic_sweep_evicts_stale_small_textures_and_tracks_bytes() {
        let ctx = egui::Context::default();
        let textures = Textures::default();
        insert(&textures, &ctx, "stale-small", 32 * 32 * 4, 0);
        insert(&textures, &ctx, "recent-small", 32 * 32 * 4, 59);
        textures.state.lock().unwrap().cache.get_mut(&key("stale-small")).unwrap().drawn =
            Instant::now() - super::UNUSED - std::time::Duration::from_secs(1);
        let expected = 2 * 32 * 32 * 4;
        assert_eq!(TextureLoader::byte_size(&textures), expected);

        TextureLoader::end_pass(&textures, super::TEXTURE_SWEEP_PASSES);

        assert!(!textures.state.lock().unwrap().cache.contains_key(&key("stale-small")));
        assert!(textures.state.lock().unwrap().cache.contains_key(&key("recent-small")));
        assert_eq!(TextureLoader::byte_size(&textures), 32 * 32 * 4);
    }

    #[test]
    #[ignore = "manual release-mode performance baseline"]
    fn end_pass_large_cache_baseline() {
        use std::hint::black_box;
        use std::time::Instant;

        let ctx = egui::Context::default();
        let textures = Textures::default();
        for i in 0..10_000 {
            insert(&textures, &ctx, &format!("texture-{i}"), 4, 0);
        }
        let start = Instant::now();
        for pass in 1..=1_000 {
            // Avoid periodic sweeps and budget eviction to isolate the within-budget path.
            TextureLoader::end_pass(&textures, pass * 60 + 1);
            black_box(TextureLoader::byte_size(&textures));
        }
        let cached = start.elapsed();
        let start = Instant::now();
        for _ in 0..1_000 {
            let state = textures.state.lock().unwrap();
            let total = state.cache.values().map(|t| {
                black_box(t.drawn.elapsed() < super::BIG_UNUSED);
                black_box(t.handle.byte_size())
            }).sum::<usize>();
            black_box(total);
        }
        eprintln!("images::end_pass cache=10k passes=1k: cached={cached:?}, legacy full scan={:?}", start.elapsed());
    }
}

/// Return a smaller pixel size only when the hint actually shrinks the source image.
fn downscaled_size([width, height]: [usize; 2], hint: SizeHint) -> Option<[usize; 2]> {
    if width == 0 || height == 0 {
        return None;
    }
    let scale = match hint {
        SizeHint::Scale(scale) => scale.0.min(1.0),
        SizeHint::Width(w) => (w as f32 / width as f32).min(1.0),
        SizeHint::Height(h) => (h as f32 / height as f32).min(1.0),
        SizeHint::Size { width: w, height: h, .. } => (w as f32 / width as f32).min(h as f32 / height as f32).min(1.0),
    };
    if scale >= 1.0 {
        return None;
    }
    let size = [((width as f32 * scale).round() as usize).max(1), ((height as f32 * scale).round() as usize).max(1)];
    (size[0] < width || size[1] < height).then_some(size)
}

/// Raster decoders don't necessarily honor `SizeHint`; keep song files' embedded covers
/// small when a row only asks to display a thumbnail.
fn downscale_cover(image: &egui::ColorImage, [new_width, new_height]: [usize; 2]) -> egui::ColorImage {
    let [width, height] = image.size;
    let rgba = image::RgbaImage::from_fn(width as u32, height as u32, |x, y| {
        image::Rgba(image.pixels[y as usize * width + x as usize].to_srgba_unmultiplied())
    });
    let resized = image::imageops::resize(&rgba, new_width as u32, new_height as u32, image::imageops::FilterType::Lanczos3);
    egui::ColorImage::new(
        [new_width, new_height],
        resized.pixels().map(|p| egui::Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect(),
    )
}

#[cfg(test)]
mod downscale_tests {
    use super::{downscale_cover, downscaled_size, Texture, TextureKey, TextureLoader, Textures, FILE_COVER};
    use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, SizeHint, TexturePoll};
    use egui::{Color32, ColorImage, TextureOptions, Vec2};
    use std::sync::Arc;
    use std::time::Instant;

    struct Covers(ColorImage);

    impl ImageLoader for Covers {
        fn id(&self) -> &str { "images::downscale_tests::Covers" }
        fn load(&self, _ctx: &egui::Context, uri: &str, _hint: SizeHint) -> ImageLoadResult {
            if uri.starts_with(FILE_COVER) { Ok(ImagePoll::Ready { image: Arc::new(self.0.clone()) }) } else { Err(egui::load::LoadError::NotSupported) }
        }
        fn forget(&self, _uri: &str) {}
        fn forget_all(&self) {}
        fn byte_size(&self) -> usize { 0 }
    }

    fn load_size(loader: &Textures, ctx: &egui::Context, uri: &str, hint: SizeHint) -> Vec2 {
        match TextureLoader::load(loader, ctx, uri, TextureOptions::LINEAR, hint).unwrap() {
            TexturePoll::Ready { texture } => texture.size,
            TexturePoll::Pending { .. } => panic!("test image should be ready"),
        }
    }

    #[test]
    fn small_song_cover_texture_does_not_shadow_larger_view() {
        let ctx = egui::Context::default();
        ctx.add_image_loader(Arc::new(Covers(ColorImage::filled([128, 128], Color32::WHITE))));
        let loader = Textures::default();
        let uri = format!("{FILE_COVER}track-id");

        assert_eq!(load_size(&loader, &ctx, &uri, SizeHint::Width(32)), Vec2::splat(32.0));
        assert_eq!(load_size(&loader, &ctx, &uri, SizeHint::Width(96)), Vec2::splat(96.0));
        assert_eq!(loader.state.lock().unwrap().cache.len(), 2);
    }

    #[test]
    fn downscaling_never_upscales_or_resizes_when_target_is_large_enough() {
        assert_eq!(downscaled_size([128, 64], SizeHint::Width(32)), Some([32, 16]));
        assert_eq!(downscaled_size([128, 64], SizeHint::Width(128)), None);
        assert_eq!(downscaled_size([128, 64], SizeHint::Width(256)), None);
        let image = ColorImage::filled([128, 64], Color32::WHITE);
        assert_eq!(downscale_cover(&image, [32, 16]).size, [32, 16]);
        assert_eq!(image.size, [128, 64]);
    }

    #[test]
    fn forget_removes_every_size_variant_for_only_that_uri() {
        let loader = Textures::default();
        let ctx = egui::Context::default();
        let mut state = loader.state.lock().unwrap();
        for (uri, hint) in [("song-cover://one", SizeHint::Width(32)), ("song-cover://one", SizeHint::Width(96)), ("song-cover://two", SizeHint::Width(32))] {
            let key = TextureKey::new(uri, hint);
            let handle = ctx.load_texture(uri, ColorImage::filled([1, 1], Color32::WHITE), TextureOptions::LINEAR);
            state.total_bytes += 4;
            state.cache.insert(key, Texture { handle, options: TextureOptions::LINEAR, size: Vec2::splat(1.0), bytes: 4, last_used: 0, drawn: Instant::now() });
        }
        drop(state);

        TextureLoader::forget(&loader, "song-cover://one");

        let state = loader.state.lock().unwrap();
        assert_eq!(state.cache.len(), 1);
        assert!(state.cache.keys().all(|key| key.uri == "song-cover://two"));
        assert_eq!(state.total_bytes, 4);
    }
}

#[cfg(test)]
mod async_tests {
    use super::{AsyncImages, DECODED_BUDGET, DecodeState, DecodedEntry, store_decoded};
    use egui::load::{Bytes, BytesLoadResult, BytesLoader, BytesPoll, ImageLoader, ImagePoll, LoadError, SizeHint};
    use egui::{Color32, ColorImage};
    use std::io::Cursor;
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    struct StaticBytes(Arc<[u8]>);

    impl BytesLoader for StaticBytes {
        fn id(&self) -> &str { "images::async_tests::StaticBytes" }
        fn load(&self, _ctx: &egui::Context, uri: &str) -> BytesLoadResult {
            if uri.starts_with("https://") {
                Ok(BytesPoll::Ready { size: None, bytes: Bytes::Shared(self.0.clone()), mime: None })
            } else {
                Err(LoadError::NotSupported)
            }
        }
        fn forget(&self, _uri: &str) {}
        fn forget_all(&self) {}
        fn byte_size(&self) -> usize { 0 }
    }

    fn png_bytes(w: u32, h: u32) -> Arc<[u8]> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255]));
        let mut buf = Vec::new();
        img.write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png).unwrap();
        Arc::from(buf)
    }

    fn test_loader() -> (tokio::runtime::Runtime, Arc<AtomicUsize>, AsyncImages) {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let handle = rt.handle().clone();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_flag = wakes.clone();
        let loader = AsyncImages::with_hooks(
            Arc::new(move |fut| { handle.spawn(fut); }),
            Arc::new(move || { wakes_flag.fetch_add(1, Ordering::SeqCst); }),
        );
        (rt, wakes, loader)
    }

    fn wait_wakes(wakes: &AtomicUsize, target: usize) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while wakes.load(Ordering::SeqCst) < target {
            assert!(Instant::now() < deadline, "timed out waiting for background decode");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn decodes_valid_image_off_thread_and_forget_frees_bytes() {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let handle = rt.handle().clone();
        let gate = Arc::new(tokio::sync::Notify::new());
        let gate_spawn = gate.clone();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_flag = wakes.clone();
        let loader = AsyncImages::with_hooks(
            Arc::new(move |fut| {
                let gate = gate_spawn.clone();
                handle.spawn(async move {
                    gate.notified().await;
                    fut.await;
                });
            }),
            Arc::new(move || { wakes_flag.fetch_add(1, Ordering::SeqCst); }),
        );
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(StaticBytes(png_bytes(4, 3))));
        let uri = "https://example.com/cover.png";

        assert!(matches!(loader.load(&ctx, uri, SizeHint::default()), Ok(ImagePoll::Pending { .. })));
        assert!(loader.has_pending());
        gate.notify_one();
        wait_wakes(&wakes, 1);
        assert!(!loader.has_pending());

        match loader.load(&ctx, uri, SizeHint::default()) {
            Ok(ImagePoll::Ready { image }) => assert_eq!(image.size, [4, 3]),
            Ok(ImagePoll::Pending { .. }) => panic!("expected ready image, got pending"),
            Err(err) => panic!("expected ready image, got error: {err:?}"),
        }
        assert_eq!(loader.byte_size(), 4 * 3 * std::mem::size_of::<Color32>());

        loader.forget(uri);
        assert_eq!(loader.byte_size(), 0);
        assert!(matches!(loader.load(&ctx, "bytes://theme-cover/default.jpg", SizeHint::default()), Err(LoadError::NotSupported)));
    }

    #[test]
    fn corrupt_bytes_return_loading_error_without_panicking() {
        let (_rt, wakes, loader) = test_loader();
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(StaticBytes(Arc::from(b"not an image".as_slice()))));
        let uri = "https://example.com/broken.jpg";

        assert!(matches!(loader.load(&ctx, uri, SizeHint::default()), Ok(ImagePoll::Pending { .. })));
        wait_wakes(&wakes, 1);
        assert!(matches!(loader.load(&ctx, uri, SizeHint::default()), Err(LoadError::Loading(_))));
        assert_eq!(loader.byte_size(), 0);
    }

    #[test]
    fn decoded_budget_evicts_oldest_entries() {
        let state = Mutex::new(DecodeState::default());
        // Each 2048x2048 RGBA image is 16 MiB; inserting 3 exceeds the 32 MiB budget.
        let big = Arc::new(ColorImage::filled([2048, 2048], Color32::WHITE));
        for (i, uri) in ["https://example.com/1", "https://example.com/2", "https://example.com/3"].into_iter().enumerate() {
            let token = (i + 1) as u64;
            state.lock().unwrap().entries.insert(uri.into(), DecodedEntry::Pending(token));
            assert!(store_decoded(&state, uri, token, Ok(big.clone())));
        }
        let guard = state.lock().unwrap();
        assert!(guard.total_bytes <= DECODED_BUDGET);
        assert!(!guard.entries.contains_key("https://example.com/1"));
        assert!(guard.entries.contains_key("https://example.com/2"));
        assert!(guard.entries.contains_key("https://example.com/3"));
    }

    #[test]
    fn stale_completion_after_forget_and_reload_is_ignored() {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let handle = rt.handle().clone();
        let gates = Arc::new(Mutex::new(Vec::<Arc<tokio::sync::Notify>>::new()));
        let gates_spawn = gates.clone();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_flag = wakes.clone();
        let loader = AsyncImages::with_hooks(
            Arc::new(move |fut| {
                let gate = Arc::new(tokio::sync::Notify::new());
                gates_spawn.lock().unwrap().push(gate.clone());
                handle.spawn(async move {
                    gate.notified().await;
                    fut.await;
                });
            }),
            Arc::new(move || { wakes_flag.fetch_add(1, Ordering::SeqCst); }),
        );
        let bytes = Arc::new(Mutex::new(png_bytes(2, 2)));
        struct SwapBytes(Arc<Mutex<Arc<[u8]>>>);
        impl BytesLoader for SwapBytes {
            fn id(&self) -> &str { "images::async_tests::SwapBytes" }
            fn load(&self, _ctx: &egui::Context, uri: &str) -> BytesLoadResult {
                if uri.starts_with("https://") {
                    Ok(BytesPoll::Ready { size: None, bytes: Bytes::Shared(self.0.lock().unwrap().clone()), mime: None })
                } else {
                    Err(LoadError::NotSupported)
                }
            }
            fn forget(&self, _uri: &str) {}
            fn forget_all(&self) {}
            fn byte_size(&self) -> usize { 0 }
        }
        let ctx = egui::Context::default();
        ctx.add_bytes_loader(Arc::new(SwapBytes(bytes.clone())));
        let uri = "https://example.com/race.png";

        assert!(matches!(loader.load(&ctx, uri, SizeHint::default()), Ok(ImagePoll::Pending { .. })));
        loader.forget(uri);
        *bytes.lock().unwrap() = png_bytes(5, 6);
        assert!(matches!(loader.load(&ctx, uri, SizeHint::default()), Ok(ImagePoll::Pending { .. })));
        assert_eq!(gates.lock().unwrap().len(), 2);

        // Release the first (stale) decode first; it must not overwrite the second request.
        gates.lock().unwrap()[0].notify_one();
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(50)).await });
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        assert!(matches!(loader.load(&ctx, uri, SizeHint::default()), Ok(ImagePoll::Pending { .. })));

        gates.lock().unwrap()[1].notify_one();
        wait_wakes(&wakes, 1);
        match loader.load(&ctx, uri, SizeHint::default()) {
            Ok(ImagePoll::Ready { image }) => assert_eq!(image.size, [5, 6]),
            Ok(ImagePoll::Pending { .. }) => panic!("expected ready image, got pending"),
            Err(err) => panic!("expected ready image, got error: {err:?}"),
        }
    }
}

#[cfg(test)]
mod fetch_tests {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A server on this machine that answers each path as `answer` says, and notes the paths asked for.
    async fn serve(answer: fn(&str) -> Vec<u8>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (base, asked) = (format!("http://{}", listener.local_addr().unwrap()), Arc::new(Mutex::new(Vec::new())));
        let noted = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut conn, _)) = listener.accept().await {
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && conn.read(&mut byte).await.is_ok_and(|n| n == 1) {
                    head.push(byte[0]);
                }
                let path = String::from_utf8_lossy(&head).split(' ').nth(1).unwrap_or_default().to_owned();
                noted.lock().unwrap().push(path.clone());
                let _ = conn.write_all(&answer(&path)).await;
                let _ = conn.shutdown().await;
            }
        });
        (base, asked)
    }

    fn answer(path: &str) -> Vec<u8> {
        let body = |len: usize| vec![b'x'; len];
        let mut out = match path {
            "/small" => b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 100\r\n\r\n".to_vec(),
            // No length given: only reading it tells.
            "/endless" => b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec(),
            "/says-large" => b"HTTP/1.1 200 OK\r\nContent-Length: 5000\r\n\r\n".to_vec(),
            "/moved" => return b"HTTP/1.1 302 Found\r\nLocation: /small\r\nContent-Length: 0\r\n\r\n".to_vec(),
            _ => return b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
        };
        out.extend(body(if path == "/small" { 100 } else { 5000 }));
        out
    }

    #[tokio::test]
    async fn a_picture_is_read_no_further_than_its_cap() {
        let (base, _) = serve(answer).await;
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let (bytes, mime) = super::fetch(&http, &format!("{base}/small"), 1000).await.unwrap();
        assert_eq!((bytes.len(), mime.as_deref()), (100, Some("image/png")));
        for path in ["/endless", "/says-large"] {
            assert!(super::fetch(&http, &format!("{base}{path}"), 1000).await.is_err(), "{path}");
        }
        assert!(super::fetch(&http, &format!("{base}/none"), 1000).await.is_err());
    }

    #[tokio::test]
    async fn a_redirect_not_followed_is_no_picture() {
        let (base, asked) = serve(answer).await;
        let http = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).build().unwrap();
        assert!(super::fetch(&http, &format!("{base}/moved"), 1000).await.is_err());
        assert_eq!(*asked.lock().unwrap(), ["/moved"]);
    }
}
