//! Now playing's Comments panel (Settings › Playback › Show comments): the playing song's
//! YouTube comments, Top or Newest, with their replies opening inline. Signed in, a box to
//! comment in, Reply on each comment, and likes.
//!
//! It all comes from music.youtube.com's own `next` calls: the song's Comments tab holds a
//! token for the first page, and every list ("N replies", "Show more…", Newest) has its own.
//! Comments come as entities (`frameworkUpdates`) that each thread points to by key.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use egui::{Color32, Rect, RichText, Sense, Ui, pos2, vec2};
use serde_json::{Value, json};

use super::App;
use super::widgets::{self, icon_at, text_at};
use crate::backend::Req;
use crate::theme;

const THUMBS_UP: char = '\u{e18a}';
const INDENT: f32 = 44.0;

struct Attachment {
    url: String,
    aspect: f32,
}

struct GifFrame {
    image: Arc<egui::ColorImage>,
    /// Cumulative end time in milliseconds from the start of the loop.
    end_ms: u64,
}

enum Gif {
    Loading,
    /// One frame (a still picture, or an animation with no room for the rest) or more.
    /// Always decoded from the capped download, never fetched again uncapped.
    Shown {
        frames: Vec<GifFrame>,
        total_ms: u64,
        /// What the frames take, against `GIF_TOTAL_BUDGET`.
        bytes: usize,
        texture: Option<egui::TextureHandle>,
        shown: Option<usize>,
        started: Option<f64>,
    },
    /// Too big, not a picture, or no room even for one frame: the placeholder stays.
    Failed,
}

/// An attachment and when it was last on screen: one unseen for `GIF_KEEP` goes.
struct GifSlot {
    gif: Gif,
    seen: Instant,
}

struct Comment {
    id: String,
    author: String,
    avatar: String,
    published: String,
    text: String,
    image: Option<Attachment>,
    likes: String,
    /// The count once liked (YouTube sends both).
    likes_liked: String,
    replies: String,
    creator: bool,
    hearted: bool,
    liked: bool,
    /// Top-level only: the token for its replies.
    replies_token: Option<String>,
    /// Signed in only: what `comment/create_comment_reply` needs to answer it.
    reply_params: Option<String>,
    /// Signed in only: the `comment/perform_comment_action` actions to like and unlike it.
    like_action: Option<String>,
    unlike_action: Option<String>,
    /// Bytes of `text` that are a leading @mention (YouTube shows it as a link, with no
    /// space after it in the text itself).
    mention: usize,
}

enum Node {
    Comment(Box<Comment>, u8),
    /// "Show more": the next page of this list.
    More { token: String, label: String, depth: u8 },
}

#[derive(Default, PartialEq)]
enum Load {
    #[default]
    Loading,
    Ready,
    /// The song has comments turned off.
    Off,
    Failed,
}

#[derive(Default)]
struct State {
    /// The song these are for: another one starts over.
    video: Option<String>,
    load: Load,
    count: String,
    /// Signed in only: what `comment/create_comment` needs.
    create_params: Option<String>,
    /// The tokens for Top and Newest, and which is showing.
    sort: [Option<String>; 2],
    newest: bool,
    /// The sort being fetched: its page replaces the list.
    sorting: Option<String>,
    root: Vec<Node>,
    /// A top-level comment's replies, by its id, once opened.
    threads: HashMap<String, Vec<Node>>,
    open: HashSet<String>,
    pending: HashSet<String>,
    failed: HashSet<String>,
    draft: String,
    reply_to: Option<String>,
    reply_draft: String,
    note: Option<String>,
    /// A comment or reply is on its way to YouTube.
    sending: bool,
    /// Likes clicked here, by comment id, over what YouTube sent.
    liked: HashMap<String, bool>,
    /// Decoded WebP attachments (animated or still) for the current song, by URL.
    gifs: HashMap<String, GifSlot>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// The first string keyed `key` anywhere under `v`.
fn find_str(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Object(m) => m.get(key).and_then(Value::as_str).map(str::to_owned).or_else(|| m.values().find_map(|x| find_str(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_str(x, key)),
        _ => None,
    }
}

fn continuation_items(v: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for ep in v["onResponseReceivedEndpoints"].as_array().into_iter().flatten() {
        for k in ["reloadContinuationItemsCommand", "appendContinuationItemsAction"] {
            out.extend(ep[k]["continuationItems"].as_array().into_iter().flatten().cloned());
        }
    }
    out
}

fn mutations(v: &Value) -> Vec<Value> {
    v["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array().cloned().unwrap_or_default()
}

fn token_of(cir: &Value) -> Option<String> {
    cir["continuationEndpoint"]["continuationCommand"]["token"]
        .as_str()
        .or_else(|| cir["button"]["buttonRenderer"]["command"]["continuationCommand"]["token"].as_str())
        .map(str::to_owned)
}

fn attachment(v: &Value) -> Option<Attachment> {
    let sources = v["image"]["sources"].as_array()?;
    let src = sources.iter().find(|s| s["url"].as_str().is_some_and(|u| !u.is_empty()))?;
    let url = src["url"].as_str()?.to_owned();
    let aspect = v["aspectRatio"]
        .as_f64()
        .filter(|&a| a.is_finite() && a > 0.0)
        .or_else(|| {
            let w = v["width"].as_f64().or_else(|| src["width"].as_f64())?;
            let h = v["height"].as_f64().or_else(|| src["height"].as_f64())?;
            (w > 0.0 && h > 0.0).then_some(w / h)
        })
        .unwrap_or(1.0) as f32;
    Some(Attachment { url, aspect })
}

fn comment(vm: &Value, muts: &[Value], replies_token: Option<String>) -> Option<Comment> {
    if vm["commentKey"].is_null() && !vm["commentViewModel"].is_null() {
        return comment(&vm["commentViewModel"], muts, replies_token);
    }
    let by_key = |k: &Value| k.as_str().and_then(|key| muts.iter().find(|m| m["entityKey"] == key)).map(|m| &m["payload"]);
    let e = &by_key(&vm["commentKey"])?["commentEntityPayload"];
    let state = by_key(&vm["toolbarStateKey"]).map(|t| &t["engagementToolbarStateEntityPayload"]);
    // Signed out, the toolbar's commands are sign-ins; signed in, Reply opens a dialog that
    // carries `createReplyParams`, and like / unlike are comment actions.
    let surface = by_key(&vm["toolbarSurfaceKey"]).map(|p| &p["engagementToolbarSurfaceEntityPayload"]);
    let comment_surface = by_key(&vm["commentSurfaceKey"]).map(|p| &p["commentSurfaceEntityPayload"]);
    let image = comment_surface.and_then(|p| attachment(&p["imageAttachmentViewModel"]["commentImageAttachmentViewModel"]));
    let action = |k: &str| surface.and_then(|p| p[k]["innertubeCommand"]["performCommentActionEndpoint"]["action"].as_str()).map(str::to_owned);
    Some(Comment {
        id: s(&vm["commentId"]),
        author: s(&e["author"]["displayName"]),
        avatar: s(&e["author"]["avatarThumbnailUrl"]),
        published: s(&e["properties"]["publishedTime"]),
        text: s(&e["properties"]["content"]["content"]),
        image,
        likes: s(&e["toolbar"]["likeCountNotliked"]),
        likes_liked: s(&e["toolbar"]["likeCountLiked"]),
        replies: s(&e["toolbar"]["replyCount"]),
        creator: e["author"]["isCreator"].as_bool().unwrap_or(false),
        hearted: state.is_some_and(|t| t["heartState"] == "TOOLBAR_HEART_STATE_HEARTED"),
        liked: state.is_some_and(|t| t["likeState"] == "TOOLBAR_LIKE_STATE_LIKED"),
        replies_token,
        reply_params: surface.and_then(|p| find_str(&p["replyCommand"], "createReplyParams")),
        like_action: action("likeCommand"),
        unlike_action: action("unlikeCommand"),
        mention: 0,
    })
}

/// `items` as rows at `depth`. A top-level thread keeps its replies behind a token; a
/// reply's own replies (YouTube nests one level deeper) come inline.
fn nodes(items: &[Value], muts: &[Value], depth: u8, out: &mut Vec<Node>) {
    for item in items {
        let t = &item["commentThreadRenderer"];
        let more = &item["continuationItemRenderer"];
        if !t.is_null() {
            let subs = t["replies"]["commentRepliesRenderer"]["subThreads"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let token = if depth == 0 { subs.iter().find_map(|x| token_of(&x["continuationItemRenderer"])) } else { None };
            if let Some(c) = comment(&t["commentViewModel"]["commentViewModel"], muts, token) {
                out.push(Node::Comment(Box::new(c), depth));
            }
            if depth > 0 {
                nodes(subs, muts, depth + 1, out);
            }
        } else if !item["commentViewModel"].is_null() {
            if let Some(c) = comment(&item["commentViewModel"], muts, None) {
                out.push(Node::Comment(Box::new(c), depth));
            }
        } else if let Some(token) = token_of(more) {
            let label = more["button"]["buttonRenderer"]["text"]["runs"][0]["text"].as_str().map(str::to_owned);
            let label = label.unwrap_or_else(|| if depth == 0 { crate::tr!("comment-more") } else { crate::tr!("comment-more-replies") }.to_owned());
            out.push(Node::More { token, label, depth });
        }
    }
}

/// Split a reply's leading @mention of someone in the thread off its text.
fn mark_mentions(list: &mut [Node], authors: &[String]) {
    for n in list {
        let Node::Comment(c, d) = n else { continue };
        if *d == 0 || c.mention > 0 {
            continue;
        }
        let text = c.text.trim_start_matches('\u{200b}');
        let Some(m) = authors.iter().filter(|a| a.len() > 1 && text.starts_with(a.as_str())).max_by_key(|a| a.len()) else { continue };
        let rest = text[m.len()..].trim_start();
        c.text = format!("{m} {rest}");
        c.mention = m.len();
    }
}

/// A first page (the song's, or another sort's): it replaces the list.
fn fill(st: &mut State, v: &Value) {
    let items = continuation_items(v);
    for item in &items {
        let h = &item["commentsHeaderRenderer"];
        if let Some(runs) = h["countText"]["runs"].as_array() {
            st.count = runs.iter().filter_map(|r| r["text"].as_str()).collect();
            st.create_params = find_str(&h["createRenderer"], "createCommentParams");
            let subs = h["sortMenu"]["sortFilterSubMenuRenderer"]["subMenuItems"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            for (slot, sub) in st.sort.iter_mut().zip(subs) {
                *slot = find_str(&sub["continuation"], "continuation").or_else(|| find_str(&sub["serviceEndpoint"], "token"));
            }
        }
    }
    st.root.clear();
    nodes(&items, &mutations(v), 0, &mut st.root);
    st.threads.clear();
    st.open.clear();
    st.gifs.clear();
    st.reply_to = None;
    st.load = Load::Ready;
}

fn fetch(st: &mut State, app: &App, token: String) {
    st.failed.remove(&token);
    if st.pending.insert(token.clone()) {
        app.backend.request(Req::CommentsPage { token });
    }
}

/// Decoded frames one attachment may take: past it, it shows still.
const GIF_BYTES_BUDGET: usize = 24 * 1024 * 1024;
/// Decoded frames all attachments may take together. Ones not seen for a second make
/// room; if that isn't enough, the new one shows still.
const GIF_TOTAL_BUDGET: usize = 96 * 1024 * 1024;
/// The largest file fetched.
const GIF_MAX_DOWNLOAD: usize = 8 * 1024 * 1024;
const GIF_MAX_DIM: u32 = 320;
/// A still picture is one frame: kept sharper than an animation's.
const STILL_MAX_DIM: u32 = 640;
/// Attachments fetched and decoded at once: while decoding, frames aren't counted yet
/// against `GIF_TOTAL_BUDGET`, so fast scrolling would otherwise decode many together.
const GIF_FETCHES_AT_ONCE: usize = 2;
static GIF_FETCHES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(GIF_FETCHES_AT_ONCE);
/// Every frame is decoded at the full canvas size before it's scaled down, so a larger
/// canvas (WebP allows 16384 x 16384, 1 GiB a frame) is turned down up front.
const GIF_MAX_CANVAS: u32 = 2048;
/// Tiny frames stay under the byte budget, but each one still costs a texture upload.
const GIF_MAX_FRAMES: usize = 500;
/// Off screen this long (scrolled away, Comments closed, the window hidden), an
/// attachment's frames and texture go. Back on screen, it's fetched again.
const GIF_KEEP: Duration = Duration::from_secs(10);

enum Decoded {
    /// The frames and the loop's length (0 for one frame).
    Frames(Vec<GifFrame>, u64),
    Bad,
}

/// `rgba` scaled down to fit in `max` x `max`.
fn frame_image(rgba: image::RgbaImage, max: u32) -> Arc<egui::ColorImage> {
    use image::imageops::{FilterType, resize};
    let (w, h) = (rgba.width(), rgba.height());
    let rgba = if w > max || h > max {
        let scale = f64::from(max) / f64::from(w.max(h));
        let nw = ((f64::from(w) * scale).round() as u32).max(1);
        let nh = ((f64::from(h) * scale).round() as u32).max(1);
        resize(&rgba, nw, nh, FilterType::Triangle)
    } else {
        rgba
    };
    let size = [rgba.width() as usize, rgba.height() as usize];
    Arc::new(egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
}

fn decode_webp_animation(bytes: &[u8]) -> Decoded {
    use image::codecs::webp::WebPDecoder;
    use image::{AnimationDecoder, ImageDecoder};

    let Ok(decoder) = WebPDecoder::new(std::io::Cursor::new(bytes)) else { return Decoded::Bad };
    let (cw, ch) = decoder.dimensions();
    if cw > GIF_MAX_CANVAS || ch > GIF_MAX_CANVAS {
        return Decoded::Bad;
    }
    if !decoder.has_animation() {
        let Ok(still) = image::DynamicImage::from_decoder(decoder) else { return Decoded::Bad };
        return Decoded::Frames(vec![GifFrame { image: frame_image(still.into_rgba8(), STILL_MAX_DIM), end_ms: 0 }], 0);
    }
    let mut frames = Vec::new();
    let mut total_ms = 0u64;
    let mut decoded_bytes = 0usize;
    for frame in decoder.into_frames().take(GIF_MAX_FRAMES) {
        let Ok(frame) = frame else { return Decoded::Bad };
        let (num, den) = frame.delay().numer_denom_ms();
        let ms = if den == 0 { 100 } else { u64::from(num) / u64::from(den) };
        let ms = if ms < 16 { 100 } else { ms };
        total_ms += ms;
        let image = frame_image(frame.into_buffer(), GIF_MAX_DIM);
        decoded_bytes = decoded_bytes.saturating_add(image.pixels.len() * 4);
        if decoded_bytes > GIF_BYTES_BUDGET {
            break;
        }
        frames.push(GifFrame { image, end_ms: total_ms });
    }
    // Over the budget, or one frame long: it shows still, on its first frame.
    if decoded_bytes > GIF_BYTES_BUDGET || frames.len() < 2 || total_ms == 0 {
        frames.truncate(1);
        total_ms = 0;
    }
    if frames.is_empty() { Decoded::Bad } else { Decoded::Frames(frames, total_ms) }
}

fn frames_bytes(frames: &[GifFrame]) -> usize {
    frames.iter().map(|f| f.image.pixels.len() * 4).sum()
}

/// Make room for `bytes` more of frames under `GIF_TOTAL_BUDGET`, dropping the attachments
/// seen longest ago (not `keep`, nor one seen within the last second: still on screen).
fn make_room(gifs: &mut HashMap<String, GifSlot>, keep: &str, bytes: usize, now: Instant) -> bool {
    let size = |g: &Gif| if let Gif::Shown { bytes, .. } = g { *bytes } else { 0 };
    let mut used: usize = gifs.iter().filter(|(u, _)| u.as_str() != keep).map(|(_, s)| size(&s.gif)).sum();
    let mut old: Vec<(Instant, String, usize)> = gifs
        .iter()
        .filter(|(u, s)| u.as_str() != keep && size(&s.gif) > 0 && now.saturating_duration_since(s.seen) >= Duration::from_secs(1))
        .map(|(u, s)| (s.seen, u.clone(), size(&s.gif)))
        .collect();
    old.sort();
    for (_, url, b) in old {
        if used + bytes <= GIF_TOTAL_BUDGET {
            break;
        }
        gifs.remove(&url);
        used -= b;
    }
    used + bytes <= GIF_TOTAL_BUDGET
}

/// What came back for `url`, unless the song changed (or it went unseen) since.
fn store_gif(gifs: &mut HashMap<String, GifSlot>, url: &str, decoded: Decoded, now: Instant) {
    if !gifs.contains_key(url) {
        return;
    }
    let gif = match decoded {
        Decoded::Frames(mut frames, mut total_ms) => {
            // No room for an animation: its first frame, still.
            if frames.len() > 1 && !make_room(gifs, url, frames_bytes(&frames), now) {
                frames.truncate(1);
                total_ms = 0;
            }
            let bytes = frames_bytes(&frames);
            if make_room(gifs, url, bytes, now) {
                Gif::Shown { frames, total_ms, bytes, texture: None, shown: None, started: None }
            } else {
                Gif::Failed
            }
        }
        Decoded::Bad => Gif::Failed,
    };
    if let Some(slot) = gifs.get_mut(url) {
        slot.gif = gif;
    }
}

/// Drop the attachments not on screen for `GIF_KEEP`.
fn sweep(gifs: &mut HashMap<String, GifSlot>, now: Instant) {
    gifs.retain(|_, s| now.saturating_duration_since(s.seen) < GIF_KEEP);
}

/// Every frame: attachments no longer on screen give their frames and textures back.
pub fn sweep_gifs() {
    let mut st = STATE.lock().unwrap();
    if !st.gifs.is_empty() {
        sweep(&mut st.gifs, Instant::now());
    }
}

/// Drop the decoded attachments (the window stays hidden: `trim_hidden`). Shown again,
/// the ones on screen are fetched anew.
pub fn forget_gifs() {
    STATE.lock().unwrap().gifs.clear();
}

async fn download_capped(http: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let mut resp = http.get(url).send().await.ok()?.error_for_status().ok()?;
    if resp.content_length().is_some_and(|n| n > GIF_MAX_DOWNLOAD as u64) {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await.ok()? {
        if bytes.len() + chunk.len() > GIF_MAX_DOWNLOAD {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

/// `work`, once one of the `GIF_FETCHES_AT_ONCE` turns is free.
async fn in_turn<T>(work: impl std::future::Future<Output = T>) -> T {
    let _turn = GIF_FETCHES.acquire().await.expect("never closed");
    work.await
}

/// Still waiting for its frames: not gone while it waited its turn (off screen too long,
/// the song changed), nor fetched since by another turn.
fn wanted(gifs: &HashMap<String, GifSlot>, url: &str) -> bool {
    gifs.get(url).is_some_and(|s| matches!(s.gif, Gif::Loading))
}

fn fetch_gif(app: &App, url: String) {
    let http = app.backend.http();
    let backend = app.backend.clone();
    app.backend.spawn(async move {
        let decoded = in_turn(async {
            if !wanted(&STATE.lock().unwrap().gifs, &url) {
                return None;
            }
            Some(match download_capped(&http, &url).await {
                Some(bytes) => tokio::task::spawn_blocking(move || decode_webp_animation(&bytes)).await.unwrap_or(Decoded::Bad),
                None => Decoded::Bad,
            })
        })
        .await;
        if let Some(decoded) = decoded {
            store_gif(&mut STATE.lock().unwrap().gifs, &url, decoded, Instant::now());
            backend.wake();
        }
    });
}

fn paint_attachment(ui: &Ui, gifs: &mut HashMap<String, GifSlot>, url: &str, rect: Rect, acts: &mut Vec<Act>) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let seen = Instant::now();
    match gifs.get_mut(url) {
        Some(slot) => slot.seen = seen,
        None => {
            gifs.insert(url.to_owned(), GifSlot { gif: Gif::Loading, seen });
            acts.push(Act::FetchGif(url.to_owned()));
        }
    }
    match gifs.get_mut(url).map(|s| &mut s.gif) {
        Some(Gif::Shown { frames, total_ms, texture, shown, started, .. }) => {
            let mut idx = 0;
            if frames.len() > 1 {
                let now = ui.ctx().input(|i| i.time);
                let t0 = *started.get_or_insert(now);
                let elapsed_ms = (((now - t0).max(0.0) * 1000.0) as u64) % (*total_ms).max(1);
                idx = frames.partition_point(|f| f.end_ms <= elapsed_ms).min(frames.len() - 1);
                let remain_ms = frames[idx].end_ms.saturating_sub(elapsed_ms).max(16);
                ui.ctx().request_repaint_after(Duration::from_millis(remain_ms));
            }
            if *shown != Some(idx) {
                let data = egui::ImageData::Color(frames[idx].image.clone());
                match texture {
                    Some(tex) => tex.set(data, egui::TextureOptions::LINEAR),
                    None => *texture = Some(ui.ctx().load_texture(format!("comment-gif-{url}"), data, egui::TextureOptions::LINEAR)),
                }
                *shown = Some(idx);
            }
            if let Some(tex) = texture {
                egui::Image::from_texture(&*tex).corner_radius(egui::CornerRadius::same(10)).paint_at(ui, rect);
            }
        }
        Some(Gif::Loading | Gif::Failed) | None => {
            ui.painter().rect_filled(rect, 10.0, theme::glass(0.08));
        }
    }
}

fn open_thread(st: &mut State, app: &App, id: &str, token: String) {
    st.open.insert(id.to_owned());
    if !st.threads.contains_key(id) {
        st.threads.insert(id.to_owned(), vec![Node::More { token: token.clone(), label: String::new(), depth: 1 }]);
        fetch(st, app, token);
    }
}

/// What came back for a `Req::Comments`, `Req::CommentsPage` or `Req::CommentAction`, by
/// its tag (`None`: it failed).
pub fn on_page(tag: &str, page: Option<Value>) {
    let mut guard = STATE.lock().unwrap();
    let st = &mut *guard;
    st.pending.remove(tag);
    if let Some(video) = tag.strip_prefix("video:") {
        if st.video.as_deref() == Some(video) {
            match page {
                None => st.load = Load::Failed,
                Some(v) if v["commentsOff"] == true => st.load = Load::Off,
                Some(v) => fill(st, &v),
            }
        }
        return;
    }
    if st.sorting.as_deref() == Some(tag) {
        st.sorting = None;
        match page {
            Some(v) => fill(st, &v),
            None => st.note = Some(crate::tr!("comment-sort-failed").into()),
        }
        return;
    }
    if let Some(rest) = tag.strip_prefix("like:") {
        let (id, _) = rest.rsplit_once(':').unwrap_or((rest, ""));
        if page.is_none() {
            st.liked.remove(id);
            st.note = Some(crate::tr!("comment-like-failed").into());
        }
        return;
    }
    if tag == "posted" || tag.starts_with("replied:") {
        st.sending = false;
        let thread = tag.strip_prefix("replied:");
        let Some(v) = page else {
            st.note = Some(if thread.is_some() { crate::tr!("comment-reply-failed") } else { crate::tr!("comment-post-failed") }.into());
            return;
        };
        // The new comment comes back under actions[].create…Action.contents.
        let items: Vec<Value> = v["actions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .flat_map(|o| o.values())
            .filter(|x| !x["contents"].is_null())
            .map(|x| x["contents"].clone())
            .collect();
        let mut fresh = Vec::new();
        nodes(&items, &mutations(&v), if thread.is_some() { 1 } else { 0 }, &mut fresh);
        if let Some(thread) = thread {
            st.reply_to = None;
            st.reply_draft.clear();
            if let Some(list) = st.threads.get_mut(thread) {
                list.splice(0..0, fresh);
                st.open.insert(thread.to_owned());
            }
            st.note = Some(crate::tr!("comment-reply-posted").into());
        } else {
            st.draft.clear();
            st.root.splice(0..0, fresh);
            st.note = Some(crate::tr!("comment-posted").into());
        }
        return;
    }
    // A "Show more": the page takes its place.
    let Some(v) = page else {
        st.failed.insert(tag.to_owned());
        return;
    };
    let (items, muts) = (continuation_items(&v), mutations(&v));
    let mut authors: Vec<String> = std::iter::once(&st.root)
        .chain(st.threads.values())
        .flatten()
        .filter_map(|n| if let Node::Comment(c, _) = n { Some(c.author.clone()) } else { None })
        .collect();
    for list in std::iter::once(&mut st.root).chain(st.threads.values_mut()) {
        let Some(i) = list.iter().position(|n| matches!(n, Node::More { token, .. } if token == tag)) else { continue };
        let Node::More { depth, .. } = list[i] else { unreachable!() };
        let mut fresh = Vec::new();
        nodes(&items, &muts, depth, &mut fresh);
        authors.extend(fresh.iter().filter_map(|n| if let Node::Comment(c, _) = n { Some(c.author.clone()) } else { None }));
        mark_mentions(&mut fresh, &authors);
        list.splice(i..=i, fresh);
        return;
    }
}

enum Act {
    Toggle(String, Option<String>),
    Fetch(String),
    Sort(bool),
    Reply(String, String),
    CancelReply,
    /// Its params, and the top-level thread it goes under.
    SendReply(Option<String>, String),
    SendComment,
    CancelComment,
    /// The comment, the action to send, and whether it ends up liked.
    Like(String, Option<String>, bool),
    SignIn,
    Retry,
    FetchGif(String),
}

/// The panel: the count and Top / Newest, the comment box, then the comments.
pub fn panel(app: &mut App, ui: &mut Ui) {
    let Some(video) = app.playing_id().map(str::to_owned) else { return };
    let mut guard = STATE.lock().unwrap();
    let st = &mut *guard;
    // Another song: its own comments, asked for only now that the panel shows.
    if st.video.as_deref() != Some(video.as_str()) {
        *st = State { video: Some(video.clone()), ..Default::default() };
        app.backend.request(Req::Comments { video_id: video });
    }
    let mut acts = Vec::new();
    match st.load {
        Load::Loading => {
            ui.label(RichText::new(crate::tr!("comment-loading")).color(theme::text_dim()));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        Load::Off => {
            ui.label(RichText::new(crate::tr!("comment-disabled")).color(theme::text_dim()));
        }
        Load::Failed => {
            ui.label(RichText::new(crate::tr!("comment-load-failed")).color(theme::text_dim()));
            ui.add_space(4.0);
            if link(ui, ui.cursor().min + vec2(6.0, 4.0), crate::tr!("ui-try-again"), None, "comments-retry") {
                acts.push(Act::Retry);
            }
        }
        Load::Ready => list(app, ui, st, &mut acts),
    }
    for a in acts {
        match a {
            Act::Retry => {
                st.load = Load::Loading;
                app.backend.request(Req::Comments { video_id: st.video.clone().unwrap_or_default() });
            }
            Act::Toggle(id, token) => {
                if !st.open.remove(&id)
                    && let Some(token) = token
                {
                    open_thread(st, app, &id, token);
                }
            }
            Act::Fetch(token) => fetch(st, app, token),
            Act::Sort(newest) => {
                if let Some(token) = st.sort[usize::from(newest)].clone()
                    && st.newest != newest
                    && st.sorting.is_none()
                {
                    st.newest = newest;
                    st.sorting = Some(token.clone());
                    app.backend.request(Req::CommentsPage { token });
                }
            }
            Act::Reply(id, prefill) => {
                if st.reply_to.as_deref() != Some(&id) {
                    st.reply_to = Some(id);
                    st.reply_draft = prefill;
                }
            }
            Act::CancelReply => {
                st.reply_to = None;
                st.reply_draft.clear();
            }
            Act::SendReply(params, thread) => match params {
                _ if st.sending => {}
                Some(p) if app.logged_in => {
                    st.sending = true;
                    let body = json!({ "createReplyParams": p, "commentText": st.reply_draft.trim() });
                    app.backend.request(Req::CommentAction { endpoint: "comment/create_comment_reply".into(), body, tag: format!("replied:{thread}") });
                    st.note = Some(crate::tr!("comment-posting-reply").into());
                }
                _ => st.note = Some(crate::tr!("comment-replies-unavailable").into()),
            },
            Act::SendComment => match st.create_params.clone() {
                _ if st.sending => {}
                Some(p) if app.logged_in => {
                    st.sending = true;
                    let body = json!({ "createCommentParams": p, "commentText": st.draft.trim() });
                    app.backend.request(Req::CommentAction { endpoint: "comment/create_comment".into(), body, tag: "posted".into() });
                    st.note = Some(crate::tr!("comment-posting").into());
                }
                _ => st.note = Some(crate::tr!("comment-unavailable").into()),
            },
            Act::CancelComment => st.draft.clear(),
            Act::Like(id, action, on) => match action {
                _ if !app.logged_in => st.note = Some(crate::tr!("comment-sign-in-like").into()),
                Some(a) => {
                    st.liked.insert(id.clone(), on);
                    let body = json!({ "actions": [a] });
                    app.backend.request(Req::CommentAction { endpoint: "comment/perform_comment_action".into(), body, tag: format!("like:{id}:{}", u8::from(on)) });
                }
                None => st.note = Some(crate::tr!("comment-like-unavailable").into()),
            },
            Act::SignIn => app.start_sign_in(ui.ctx()),
            Act::FetchGif(url) => fetch_gif(app, url),
        }
    }
}

/// Only the GIFs and the reply draft change while painting. Borrow them separately
/// so the rows can read each comment and its replies in place.
struct RowState<'a> {
    gifs: &'a mut HashMap<String, GifSlot>,
    reply_draft: &'a mut String,
    reply_to: Option<&'a str>,
    sending: bool,
    liked: &'a HashMap<String, bool>,
    open: &'a HashSet<String>,
    pending: &'a HashSet<String>,
    failed: &'a HashSet<String>,
}

/// The loaded list: header, comment box, comments and their open replies.
fn list(app: &App, ui: &mut Ui, st: &mut State, acts: &mut Vec<Act>) {
    let signed_in = app.logged_in;
    let look = app.look();
    let row = look.app.row_look.clone();
    let accent = app.accent_color();
    ui.horizontal(|ui| {
        ui.label(RichText::new(&st.count).font(theme::semibold(15.0)).color(theme::text()));
        if st.sort.iter().all(Option::is_some) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::default_chip(ui, crate::tr!("comment-newest"), st.newest).clicked() {
                    acts.push(Act::Sort(true));
                }
                if widgets::default_chip(ui, crate::tr!("comment-top"), !st.newest).clicked() {
                    acts.push(Act::Sort(false));
                }
            });
        }
    });
    ui.add_space(10.0);
    // What the list gained below as the player bar left: scrolled to its end, it stays put.
    let gained = app.np_room[1];
    egui::ScrollArea::vertical().id_salt(("np-comments", st.video.clone(), st.newest)).auto_shrink(false).show(ui, |ui| {
        composer(ui, st, signed_in, app.account_avatar.as_deref(), &row, acts);
        if st.sorting.is_some() {
            text_at(ui, ui.cursor().min + vec2(row.pad.max(8.0), 4.0), crate::tr!("comment-loading"), theme::regular(13.0), theme::text_dim(), 240.0);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        if st.root.is_empty() {
            text_at(ui, ui.cursor().min + vec2(row.pad.max(8.0), 4.0), crate::tr!("comment-empty"), theme::regular(13.0), theme::text_dim(), 240.0);
        }
        let mut state = RowState {
            gifs: &mut st.gifs,
            reply_draft: &mut st.reply_draft,
            reply_to: st.reply_to.as_deref(),
            sending: st.sending,
            liked: &st.liked,
            open: &st.open,
            pending: &st.pending,
            failed: &st.failed,
        };
        for (i, n) in st.root.iter().enumerate() {
            match n {
                Node::Comment(c, d) => {
                    comment_row(ui, &mut state, c, &c.id, *d, i > 0, signed_in, &row, accent, acts);
                    if st.open.contains(&c.id) && let Some(replies) = st.threads.get(&c.id) {
                        for n in replies {
                            match n {
                                Node::Comment(r, d) => comment_row(ui, &mut state, r, &c.id, *d, false, signed_in, &row, accent, acts),
                                Node::More { token, label, depth } => more_row(ui, &state, token, label, *depth, &row, acts),
                            }
                        }
                    }
                }
                Node::More { token, label, depth } => more_row(ui, &state, token, label, *depth, &row, acts),
            }
        }
        ui.add_space(24.0 + gained);
    });
}

/// A rounded text field in `rect`.
fn field(ui: &mut Ui, rect: Rect, text: &mut String, hint: &str, salt: &str) -> egui::Response {
    let inner = rect.shrink2(vec2(16.0, 0.0));
    // The fill goes under the text, but how bright it is depends on the field's focus.
    let bg = ui.painter().add(egui::Shape::Noop);
    let edit = ui.put(
        inner,
        egui::TextEdit::singleline(text)
            .id_salt(salt)
            .hint_text(RichText::new(hint).color(theme::text_faint()))
            .font(theme::regular(14.0))
            .text_color(theme::text())
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    );
    let k = theme::anim_bool(ui.ctx(), edit.id.with("f"), edit.has_focus(), 0.15);
    ui.painter().set(bg, egui::Shape::rect_filled(rect, rect.height() / 2.0, theme::glass(0.10 + 0.04 * k)));
    ui.painter().rect_stroke(rect, rect.height() / 2.0, egui::Stroke::new(1.0, theme::glass(0.10 + 0.30 * k)), egui::StrokeKind::Inside);
    edit
}

/// Pills in a row, right-aligned in `rect`: (label, primary, enabled). Which were clicked.
fn pills(ui: &mut Ui, rect: Rect, list: &[(&str, bool, bool)]) -> Vec<bool> {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 8.0;
    let mut clicked: Vec<bool> = list.iter().rev().map(|&(label, primary, on)| child.add_enabled_ui(on, |ui| widgets::pill(ui, label, None, primary)).inner.clicked()).collect();
    clicked.reverse();
    clicked
}

/// The box at the top: signed in, a field to comment in; signed out, a prompt to sign in.
fn composer(ui: &mut Ui, st: &mut State, signed_in: bool, photo: Option<&str>, row: &crate::preset::RowLook, acts: &mut Vec<Act>) {
    let pad = row.pad.max(8.0);
    let left = ui.max_rect().left() + pad;
    let right = ui.max_rect().right() - pad;
    let top = ui.cursor().top();
    let avatar = Rect::from_min_size(pos2(left, top + 4.0), vec2(32.0, 32.0));
    ui.painter().circle_filled(avatar.center(), 16.0, theme::glass(0.14));
    // Signed in: the account's own picture, as beside YouTube's box.
    if let Some(url) = photo.filter(|_| signed_in) {
        widgets::paint_remote(ui, url, avatar, 16.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    let x = avatar.right() + 12.0;
    let mut h = 40.0;
    if !signed_in {
        text_at(ui, pos2(x, top + 11.0), crate::tr!("comment-sign-in"), theme::regular(14.0), theme::text(), right - x - 120.0);
        let r = Rect::from_min_max(pos2(x, top + 1.0), pos2(right, top + 39.0));
        if pills(ui, r, &[(crate::tr!("nav-sign-in"), true, true)])[0] {
            acts.push(Act::SignIn);
        }
    } else if st.create_params.is_some() {
        let f = Rect::from_min_max(pos2(x, top), pos2(right, top + 40.0));
        let edit = field(ui, f, &mut st.draft, crate::tr!("comment-new"), "comment-box");
        if edit.has_focus() || !st.draft.trim().is_empty() {
            let r = Rect::from_min_max(pos2(x, f.bottom() + 8.0), pos2(right, f.bottom() + 46.0));
            let c = pills(ui, r, &[(crate::tr!("ui-cancel"), false, true), (crate::tr!("comment-post"), true, !st.draft.trim().is_empty() && !st.sending)]);
            if c[0] {
                acts.push(Act::CancelComment);
            }
            if c[1] {
                acts.push(Act::SendComment);
            }
            h += 46.0;
        }
    } else {
        text_at(ui, pos2(x, top + 11.0), crate::tr!("comment-compose-disabled"), theme::regular(14.0), theme::text_dim(), right - x);
    }
    if let Some(note) = &st.note {
        text_at(ui, pos2(x, top + h + 8.0), note, theme::regular(12.5), theme::text_dim(), right - x);
        h += 26.0;
    }
    ui.allocate_rect(Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), top + h + 14.0)), Sense::hover());
}

#[allow(clippy::too_many_arguments)]
fn comment_row(ui: &mut Ui, st: &mut RowState<'_>, c: &Comment, thread: &str, depth: u8, separator: bool, signed_in: bool, row: &crate::preset::RowLook, accent: Color32, acts: &mut Vec<Act>) {
    let w = ui.available_width();
    let top = ui.cursor().top();
    let pad = row.pad.max(8.0);
    let indent = INDENT * f32::from(depth.min(2));
    let size = if depth == 0 { 32.0 } else { 24.0 };
    let left = ui.max_rect().left() + indent;
    let avatar = Rect::from_min_size(pos2(left + pad, top + pad), vec2(size, size));
    let x = avatar.right() + 12.0;
    let tw = (ui.max_rect().right() - pad - x).max(60.0);
    let fmt = |font| egui::TextFormat { font_id: font, color: theme::text(), line_height: Some(20.0), ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    job.append(&c.text[..c.mention], 0.0, fmt(theme::semibold(14.0)));
    job.append(&c.text[c.mention..], 0.0, fmt(theme::regular(14.0)));
    job.wrap.max_width = tw;
    job.wrap.max_rows = 6;
    let body = ui.fonts_mut(|f| f.layout_job(job));
    let body_h = if c.text.is_empty() { 0.0 } else { body.size().y };
    let img_size = c.image.as_ref().map(|img| {
        let max_w = tw.min(260.0);
        let max_h = 180.0;
        let aspect = img.aspect.clamp(0.25, 4.0);
        let (mut w, mut h) = (max_h * aspect, max_h);
        if w > max_w {
            w = max_w;
            h = w / aspect;
        }
        vec2(w, h)
    });
    let img_gap = if !c.text.is_empty() && img_size.is_some() { 6.0 } else { 0.0 };
    let content_h = body_h + img_gap + img_size.map_or(0.0, |s| s.y);
    let toggle = depth == 0 && c.replies_token.is_some() && !c.replies.is_empty() && c.replies != "0";
    let h = pad + 18.0 + 4.0 + content_h + 8.0 + 18.0 + if toggle { 30.0 } else { 0.0 } + pad;
    let rect = Rect::from_min_size(pos2(left, top), vec2(w - indent, h));
    let resp = ui.allocate_rect(rect, Sense::hover());
    let hk = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    if hk > 0.0 {
        ui.painter().rect_filled(rect, row.radius, theme::glass(row.hover * hk));
    }
    if row.separator > 0.0 && separator {
        ui.painter().hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, theme::glass(row.separator)));
    }
    ui.painter().circle_filled(avatar.center(), size / 2.0, theme::glass(0.12));
    if !c.avatar.is_empty() {
        widgets::paint_remote(ui, &c.avatar, avatar, size / 2.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    // @handle · time; the uploader's own handle on a pill, as YouTube marks it.
    let y = top + pad;
    let name_font = theme::semibold(13.0);
    let name_r = if c.creator {
        let g = widgets::galley(ui, &c.author, name_font.clone(), theme::on_fill(theme::text_dim()), tw);
        let pill = Rect::from_min_size(pos2(x, y - 1.0), vec2(g.size().x + 12.0, 20.0));
        ui.painter().rect_filled(pill, 10.0, theme::text_dim());
        ui.painter().galley(pill.min + vec2(6.0, (20.0 - g.size().y) / 2.0), g.clone(), Color32::BLACK);
        widgets::tip_if_elided(ui, pill, &g, &c.author);
        pill
    } else {
        text_at(ui, pos2(x, y), &c.author, name_font, theme::text(), tw * 0.7)
    };
    text_at(ui, pos2(name_r.right() + 6.0, y + 1.0), &c.published, theme::regular(12.0), theme::text_dim(), tw * 0.3);
    if !c.text.is_empty() {
        ui.painter().galley(pos2(x, y + 22.0), body.clone(), theme::text());
    }
    if let (Some(img), Some(sz)) = (&c.image, img_size) {
        let img_rect = Rect::from_min_size(pos2(x, y + 22.0 + body_h + img_gap), sz);
        paint_attachment(ui, st.gifs, &img.url, img_rect, acts);
    }
    // The like: the thumb and count are a button. Liked, the thumb is filled and white;
    // hover only brightens it.
    let ty = y + 22.0 + content_h + 8.0;
    let liked = st.liked.get(&c.id).copied().unwrap_or(c.liked);
    let count = if liked && !c.likes_liked.is_empty() { &c.likes_liked } else { &c.likes };
    let cw = widgets::galley(ui, count, theme::regular(12.5), Color32::PLACEHOLDER, 80.0).size().x;
    let hit = Rect::from_min_max(pos2(x - 4.0, ty - 4.0), pos2(x + 22.0 + cw + 8.0, ty + 22.0));
    let like = widgets::named(ui.interact(hit, ui.scope_id().with(("like", &c.id)), Sense::click()), if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") }).on_hover_cursor(egui::CursorIcon::PointingHand);
    let lk = theme::anim_bool(ui.ctx(), like.id.with("h"), like.hovered(), 0.15);
    let col = if liked { theme::text() } else { theme::lerp_color(theme::text_dim(), theme::text(), lk) };
    if like.clicked() {
        acts.push(Act::Like(c.id.clone(), if liked { c.unlike_action.clone() } else { c.like_action.clone() }, !liked));
    }
    if liked {
        thumb_fill(ui, pos2(x + 8.0, ty + 9.0), 15.0, col);
    }
    icon_at(ui, pos2(x + 8.0, ty + 9.0), THUMBS_UP, 15.0, col);
    let lr = text_at(ui, pos2(x + 22.0, ty + 1.0), count, theme::regular(12.5), col, 80.0);
    let mut rx = lr.right() + 16.0;
    if c.hearted {
        icon_at(ui, pos2(rx + 7.0, ty + 9.0), theme::icon::HEART, 14.0, accent);
        rx += 26.0;
    }
    if link(ui, pos2(rx, ty + 1.0), crate::tr!("comment-reply"), None, &format!("reply-{}", c.id)) {
        let prefill = if depth > 0 { format!("{} ", c.author) } else { String::new() };
        acts.push(Act::Reply(c.id.clone(), prefill));
    }
    // "▾ 11 replies" / "▴ Hide replies", white: a cover-sampled accent can be the backdrop's own colour.
    if toggle {
        let open = st.open.contains(&c.id);
        let label = if open {
            crate::tr!("comment-hide-replies").to_owned()
        } else {
            crate::tr!("comment-reply-count", count = c.replies.as_str())
        };
        let glyph = if open { theme::icon::CHEVRON_UP } else { theme::icon::CHEVRON_DOWN };
        if link(ui, pos2(x, ty + 30.0), &label, Some(glyph), &format!("replies-{}", c.id)) {
            acts.push(Act::Toggle(c.id.clone(), c.replies_token.clone()));
        }
    }
    if st.reply_to == Some(c.id.as_str()) {
        reply_box(ui, st, c, thread, x, signed_in, row, acts);
    }
}

/// The inside of Lucide's thumbs-up, to fill under its outline glyph (the icon font has
/// outlines only). Convex pieces of its 24-unit path: the cuff, the hand, the thumb.
fn thumb_fill(ui: &Ui, center: egui::Pos2, size: f32, color: Color32) {
    // Map the path's units the way `icon_at` places the glyph: its ink centred on `center`.
    let g = ui.painter().layout_no_wrap(THUMBS_UP.to_string(), theme::icon_font(size), color);
    let ink = g.mesh_bounds;
    // The stroked path spans x 1..22.75 and y 1..23 (2..21.75 and 2..22, plus a 1-unit stroke).
    let k = if ink.is_positive() { ink.height() / 22.0 } else { size / 24.0 };
    let p = |x: f32, y: f32| center + vec2((x - 11.875) * k, (y - 12.0) * k);
    let pieces: [&[(f32, f32)]; 3] = [
        &[(2.5, 10.5), (7.0, 10.5), (7.0, 21.5), (2.5, 21.5)],
        &[(7.0, 10.0), (19.83, 10.0), (21.4, 11.0), (21.75, 12.56), (19.42, 20.56), (17.5, 22.0), (7.0, 22.0)],
        &[(7.0, 10.0), (12.0, 2.0), (13.5, 2.3), (14.8, 3.5), (15.0, 5.88), (14.0, 10.0)],
    ];
    for piece in pieces {
        let pts = piece.iter().map(|&(x, y)| p(x, y)).collect();
        ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    }
}

/// A clickable bit of text, white and semibold, on a soft pill when hovered. `true`: clicked.
fn link(ui: &mut Ui, at: egui::Pos2, label: &str, glyph: Option<char>, salt: &str) -> bool {
    let gw = if glyph.is_some() { 20.0 } else { 0.0 };
    let g = widgets::galley(ui, label, theme::semibold(12.5), Color32::PLACEHOLDER, 240.0);
    let r = Rect::from_min_size(at - vec2(6.0, 4.0), vec2(g.size().x + gw + 12.0, g.size().y + 8.0));
    let resp = widgets::named(ui.interact(r, ui.scope_id().with(salt), Sense::click()), label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let k = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    if k > 0.0 {
        ui.painter().rect_filled(r, r.height() / 2.0, theme::glass(0.10 * k));
    }
    if let Some(gl) = glyph {
        icon_at(ui, pos2(at.x + 7.0, at.y + g.size().y / 2.0), gl, 14.0, theme::text());
    }
    ui.painter().galley(pos2(at.x + gw, at.y), g, theme::text());
    resp.clicked()
}

/// Under the comment being answered: signed in, a field and Cancel / Reply; signed out, a
/// prompt to sign in.
#[allow(clippy::too_many_arguments)]
fn reply_box(ui: &mut Ui, st: &mut RowState<'_>, c: &Comment, thread: &str, x: f32, signed_in: bool, row: &crate::preset::RowLook, acts: &mut Vec<Act>) {
    let right = ui.max_rect().right() - row.pad.max(8.0);
    let top = ui.cursor().top();
    let h = if signed_in {
        let f = Rect::from_min_max(pos2(x, top), pos2(right, top + 38.0));
        field(ui, f, st.reply_draft, crate::tr!("comment-new-reply"), &format!("reply-box-{}", c.id));
        let r = Rect::from_min_max(pos2(x, f.bottom() + 8.0), pos2(right, f.bottom() + 46.0));
        let b = pills(ui, r, &[(crate::tr!("ui-cancel"), false, true), (crate::tr!("comment-reply"), true, !st.reply_draft.trim().is_empty() && !st.sending)]);
        if b[0] {
            acts.push(Act::CancelReply);
        }
        if b[1] {
            acts.push(Act::SendReply(c.reply_params.clone(), thread.to_owned()));
        }
        38.0 + 46.0
    } else {
        text_at(ui, pos2(x, top + 11.0), crate::tr!("comment-sign-in-reply"), theme::regular(14.0), theme::text(), right - x - 200.0);
        let r = Rect::from_min_max(pos2(x, top + 1.0), pos2(right, top + 39.0));
        let b = pills(ui, r, &[(crate::tr!("ui-cancel"), false, true), (crate::tr!("nav-sign-in"), true, true)]);
        if b[0] {
            acts.push(Act::CancelReply);
        }
        if b[1] {
            acts.push(Act::SignIn);
        }
        40.0
    };
    ui.allocate_rect(Rect::from_min_max(pos2(x, top), pos2(right, top + h + 12.0)), Sense::hover());
}

/// "Show more replies", "Loading replies…", or a retry when it failed.
fn more_row(ui: &mut Ui, st: &RowState<'_>, token: &str, label: &str, depth: u8, row: &crate::preset::RowLook, acts: &mut Vec<Act>) {
    let pad = row.pad.max(8.0);
    let x = ui.max_rect().left() + INDENT * f32::from(depth.min(2)) + pad;
    let top = ui.cursor().top();
    if st.pending.contains(token) {
        let what = if depth == 0 { crate::tr!("comment-loading") } else { crate::tr!("comment-loading-replies") };
        text_at(ui, pos2(x, top + 8.0), what, theme::regular(12.5), theme::text_dim(), 240.0);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    } else if st.failed.contains(token) {
        if link(ui, pos2(x, top + 8.0), crate::tr!("comment-retry"), None, &format!("retry-{token}")) {
            acts.push(Act::Fetch(token.to_owned()));
        }
    } else if link(ui, pos2(x, top + 8.0), if label.is_empty() { crate::tr!("comment-more-replies") } else { label }, Some(theme::icon::CHEVRON_DOWN), &format!("more-{token}")) {
        acts.push(Act::Fetch(token.to_owned()));
    }
    ui.allocate_rect(Rect::from_min_size(pos2(x, top), vec2(200.0, 34.0)), Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_parses_image_attachment_from_surface_entity() {
        let vm = json!({
            "commentId": "c1",
            "commentKey": "k-comment",
            "commentSurfaceKey": "k-surface"
        });
        let muts = vec![
            json!({
                "entityKey": "k-comment",
                "payload": {
                    "commentEntityPayload": {
                        "author": { "displayName": "@user" },
                        "properties": { "content": { "content": "" }, "publishedTime": "1 day ago" },
                        "toolbar": { "likeCountNotliked": "42" }
                    }
                }
            }),
            json!({
                "entityKey": "k-surface",
                "payload": {
                    "commentSurfaceEntityPayload": {
                        "imageAttachmentViewModel": {
                            "commentImageAttachmentViewModel": {
                                "width": 498,
                                "height": 464,
                                "aspectRatio": 1.0732758,
                                "image": {
                                    "sources": [{
                                        "url": "https://i.ytimg.com/c_exp/c1/gif.webp",
                                        "width": 498,
                                        "height": 464
                                    }]
                                }
                            }
                        }
                    }
                }
            }),
        ];
        let c = comment(&vm, &muts, None).expect("comment parsed");
        assert!(c.text.is_empty());
        let img = c.image.expect("attachment parsed");
        assert_eq!(img.url, "https://i.ytimg.com/c_exp/c1/gif.webp");
        assert!((img.aspect - 1.0732758).abs() < 1e-4);
    }

    #[test]
    fn attachment_falls_back_to_source_dimensions_without_aspect_ratio() {
        let v = json!({
            "image": {
                "sources": [{ "url": "https://i.ytimg.com/c_exp/c2/img.webp", "width": 320, "height": 160 }]
            }
        });
        let img = attachment(&v).expect("attachment parsed");
        assert!((img.aspect - 2.0).abs() < 1e-4);
    }

    #[test]
    fn decode_webp_animation_rejects_invalid_bytes() {
        assert!(matches!(decode_webp_animation(b"not a webp"), Decoded::Bad));
    }

    fn animated(bytes: usize, seen: Instant) -> GifSlot {
        GifSlot { gif: Gif::Shown { frames: Vec::new(), total_ms: 100, bytes, texture: None, shown: None, started: None }, seen }
    }

    fn frames(n: usize, side: usize) -> Vec<GifFrame> {
        (0..n).map(|i| GifFrame { image: Arc::new(egui::ColorImage::filled([side, side], Color32::RED)), end_ms: 100 * (i as u64 + 1) }).collect()
    }

    #[test]
    fn a_new_gif_makes_room_by_dropping_the_ones_seen_longest_ago() {
        let now = Instant::now();
        let ago = |s: u64| now.checked_sub(Duration::from_secs(s)).unwrap();
        let mb = 1024 * 1024;
        let mut gifs = HashMap::new();
        gifs.insert("old".to_owned(), animated(40 * mb, ago(8)));
        gifs.insert("older".to_owned(), animated(40 * mb, ago(9)));
        gifs.insert("new".to_owned(), GifSlot { gif: Gif::Loading, seen: now });
        // 40 + 40 + 20 is over 96: the one seen longest ago goes.
        let side = 1024;
        let f = frames(5, side);
        assert_eq!(frames_bytes(&f), 5 * side * side * 4);
        store_gif(&mut gifs, "new", Decoded::Frames(f, 500), now);
        assert!(!gifs.contains_key("older"));
        assert!(gifs.contains_key("old"));
        assert!(matches!(&gifs["new"].gif, Gif::Shown { frames, .. } if frames.len() == 5));
    }

    #[test]
    fn gifs_still_on_screen_are_kept_and_the_new_one_shows_still() {
        let now = Instant::now();
        let mb = 1024 * 1024;
        let mut gifs = HashMap::new();
        gifs.insert("a".to_owned(), animated(50 * mb, now));
        gifs.insert("b".to_owned(), animated(40 * mb, now));
        gifs.insert("new".to_owned(), GifSlot { gif: Gif::Loading, seen: now });
        // 20 more is over 96, but its first frame (4) fits.
        store_gif(&mut gifs, "new", Decoded::Frames(frames(5, 1024), 500), now);
        assert!(gifs.contains_key("a") && gifs.contains_key("b"));
        assert!(matches!(&gifs["new"].gif, Gif::Shown { frames, total_ms: 0, bytes, .. } if frames.len() == 1 && *bytes == 4 * mb));
        // Not even that fits: the placeholder stays, and the picture isn't fetched again
        // some other way.
        gifs.insert("full".to_owned(), animated(4 * mb, now));
        gifs.insert("last".to_owned(), GifSlot { gif: Gif::Loading, seen: now });
        store_gif(&mut gifs, "last", Decoded::Frames(frames(1, 1024), 0), now);
        assert!(matches!(gifs["last"].gif, Gif::Failed));
    }

    fn webp(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let pixels = vec![200u8; (w * h * 4) as usize];
        image::codecs::webp::WebPEncoder::new_lossless(&mut out).encode(&pixels, w, h, image::ExtendedColorType::Rgba8).unwrap();
        out
    }

    #[test]
    fn a_still_picture_is_decoded_from_the_capped_download() {
        // Shown from the bytes fetched, scaled down: never handed to the uncapped loader.
        let Decoded::Frames(frames, 0) = decode_webp_animation(&webp(1200, 600)) else { panic!("not one frame") };
        assert_eq!((frames.len(), frames[0].image.size), (1, [640, 320]));
        // Too big a canvas: the placeholder.
        assert!(matches!(decode_webp_animation(&webp(GIF_MAX_CANVAS + 1, 8)), Decoded::Bad));
    }

    #[test]
    fn a_fetch_waits_for_a_free_turn_and_skips_what_went_meanwhile() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap();
        let (now, most) = (Arc::new(std::sync::atomic::AtomicUsize::new(0)), Arc::new(std::sync::atomic::AtomicUsize::new(0)));
        rt.block_on(async {
            let tasks: Vec<_> = (0..8)
                .map(|_| {
                    let (now, most) = (now.clone(), most.clone());
                    tokio::spawn(in_turn(async move {
                        let n = now.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                        most.fetch_max(n, std::sync::atomic::Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        now.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                    }))
                })
                .collect();
            for t in tasks {
                t.await.unwrap();
            }
        });
        assert_eq!(most.load(std::sync::atomic::Ordering::SeqCst), GIF_FETCHES_AT_ONCE);
        let t = Instant::now();
        let mut gifs = HashMap::new();
        gifs.insert("waiting".to_owned(), GifSlot { gif: Gif::Loading, seen: t });
        gifs.insert("done".to_owned(), animated(1, t));
        assert!(wanted(&gifs, "waiting"));
        assert!(!wanted(&gifs, "done") && !wanted(&gifs, "swept"));
    }

    #[test]
    fn a_gif_for_a_song_left_since_is_not_stored() {
        let mut gifs = HashMap::new();
        store_gif(&mut gifs, "gone", Decoded::Frames(frames(2, 4), 200), Instant::now());
        assert!(gifs.is_empty());
    }

    #[test]
    fn gifs_off_screen_for_a_while_go() {
        let now = Instant::now();
        let mut gifs = HashMap::new();
        gifs.insert("seen".to_owned(), animated(1, now));
        gifs.insert("unseen".to_owned(), animated(1, now.checked_sub(GIF_KEEP).unwrap()));
        gifs.insert("loading".to_owned(), GifSlot { gif: Gif::Loading, seen: now.checked_sub(GIF_KEEP + Duration::from_secs(1)).unwrap() });
        sweep(&mut gifs, now);
        assert_eq!(gifs.keys().collect::<Vec<_>>(), ["seen"]);
    }
}
