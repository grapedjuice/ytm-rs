//! egui loaders for `https://` thumbnails: the download (on the backend runtime), and
//! the textures made from them, kept under a memory budget.
//!
//! Reusing the backend's reqwest client avoids a second HTTP/TLS stack in the binary.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::load::{Bytes, BytesLoadResult, BytesLoader, BytesPoll, ImagePoll, LoadError, SizeHint, SizedTexture, TextureLoadResult, TextureLoader, TexturePoll};
use egui::{TextureHandle, TextureOptions, Vec2};

use crate::backend::Backend;

/// A failed download is tried again when it's next needed after this long.
const RETRY_AFTER: Duration = Duration::from_secs(30);
/// Thumbnails up to this size are also kept on disk, so the next launch shows them at
/// once (the account picture, playlist covers, the home feed).
const DISK_MAX_FILE: usize = 256 * 1024;
/// The disk cache is trimmed to this, oldest first, at launch.
const DISK_BUDGET: u64 = 64 * 1024 * 1024;
/// A page full of covers doesn't ask for them all at once.
const MAX_DOWNLOADS: usize = 8;
/// Downloaded pictures not made into textures yet, kept in memory.
const BYTES_BUDGET: usize = 32 * 1024 * 1024;

enum Entry {
    Pending,
    Ready(Arc<[u8]>, Option<String>),
    Failed(String, Instant),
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
    cache: Arc<Mutex<HashMap<String, Entry>>>,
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

/// A download's outcome, unless `uri` was forgotten while in flight. Pictures that never
/// become a texture (one that can't be decoded) would otherwise stay: past the budget,
/// others go. One still wanted just comes again, mostly from the disk.
fn store(cache: &Mutex<HashMap<String, Entry>>, uri: &str, entry: Entry) {
    let mut cache = cache.lock().unwrap();
    let Some(slot) = cache.get_mut(uri) else { return };
    *slot = entry;
    let mut total: usize = cache.values().map(|e| if let Entry::Ready(b, _) = e { b.len() } else { 0 }).sum();
    if total <= BYTES_BUDGET {
        return;
    }
    cache.retain(|k, e| {
        let Entry::Ready(b, _) = e else { return true };
        if total <= BYTES_BUDGET || k == uri {
            return true;
        }
        total -= b.len();
        false
    });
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
        let mut cache = self.cache.lock().unwrap();
        match cache.get(uri) {
            Some(Entry::Ready(bytes, mime)) => {
                return Ok(BytesPoll::Ready {
                    size: None,
                    bytes: Bytes::Shared(bytes.clone()),
                    mime: mime.clone(),
                });
            }
            Some(Entry::Pending) => return Ok(BytesPoll::Pending { size: None }),
            Some(Entry::Failed(e, at)) if at.elapsed() < RETRY_AFTER => return Err(LoadError::Loading(e.clone())),
            Some(Entry::Failed(..)) | None => {}
        }
        cache.insert(uri.to_owned(), Entry::Pending);
        drop(cache);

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
                store(&cache, &uri, entry);
                backend.wake();
                return;
            }
            if let Ok(bytes) = std::fs::read(&file) {
                // Touch it, so trimming drops pictures that aren't used any more.
                let _ = std::fs::File::options().write(true).open(&file).and_then(|f| f.set_modified(std::time::SystemTime::now()));
                store(&cache, &uri, Entry::Ready(Arc::from(bytes), None));
                backend.wake();
                return;
            }
            let res = async {
                let _turn = turns.acquire().await;
                // A theme's picture as the site's other files are asked for: never followed elsewhere.
                let http = if crate::themes_site::owns(&uri) { crate::themes_site::client(Duration::from_secs(20)).map_err(|e| e.to_string())? } else { http };
                fetch(&http, &uri, MAX_IMAGE_BYTES).await
            }
            .await;
            let entry = match res {
                Ok((bytes, mime)) => {
                    if bytes.len() <= DISK_MAX_FILE {
                        let _ = std::fs::write(&file, &bytes);
                    }
                    Entry::Ready(Arc::from(bytes), mime)
                }
                Err(e) => Entry::Failed(e, Instant::now()),
            };
            store(&cache, &uri, entry);
            backend.wake();
        });
        Ok(BytesPoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().unwrap().remove(uri);
    }

    fn forget_all(&self) {
        self.cache.lock().unwrap().clear();
    }

    fn byte_size(&self) -> usize {
        self.cache
            .lock()
            .unwrap()
            .values()
            .map(|e| match e {
                Entry::Ready(b, _) => b.len(),
                _ => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.cache.lock().unwrap().values().any(|e| matches!(e, Entry::Pending))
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
    drawn: Option<Instant>,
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
                t.drawn = Some(Instant::now());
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
                if let Some(previous) = state.cache.insert(TextureKey::new(uri, size_hint), Texture { handle, options, size, bytes, last_used, drawn: Some(Instant::now()) }) {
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
                let unused_for = t.drawn.map_or(std::time::Duration::MAX, |drawn| drawn.elapsed());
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
        state.cache.insert(key(name), Texture { handle, options: TextureOptions::LINEAR, size, bytes, last_used, drawn: None });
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
        textures.state.lock().unwrap().cache.get_mut(&key("stale-small")).unwrap().drawn = None;
        textures.state.lock().unwrap().cache.get_mut(&key("recent-small")).unwrap().drawn = Some(Instant::now());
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
                black_box(t.drawn.is_some_and(|drawn| drawn.elapsed() < super::BIG_UNUSED));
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
            state.cache.insert(key, Texture { handle, options: TextureOptions::LINEAR, size: Vec2::splat(1.0), bytes: 4, last_used: 0, drawn: Some(Instant::now()) });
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
