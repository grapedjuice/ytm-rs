//! Resolve public track, album, and playlist links from external music platforms
//! (Spotify, Apple Music, Deezer, SoundCloud, Tidal, Bandcamp) into `(title, artist)`
//! queries that can be matched on YouTube Music.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, RwLock};
use std::time::Duration;

use serde_json::Value;

use crate::link::ExternalPlatform;
use crate::webmusic::UA;

/// Maximum tracks pulled from an external playlist/album per import (YouTube Music's playlist cap).
pub const MAX_EXTERNAL_TRACKS: usize = 5_000;

/// Cached SoundCloud public `client_id` extracted from its web bundle (used to hydrate playlist stub tracks).
static SC_CLIENT_ID: LazyLock<RwLock<Option<String>>> = LazyLock::new(Default::default);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalTrack {
    pub title: String,
    pub artist: String,
}

impl ExternalTrack {
    pub fn search_query(&self) -> String {
        if self.artist.is_empty() {
            self.title.clone()
        } else {
            format!("{} {}", self.title, self.artist)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalCollection {
    pub title: String,
    pub tracks: Vec<ExternalTrack>,
}

/// Fetch track metadata from an external music platform URL.
pub async fn fetch(http: &reqwest::Client, data_dir: &Path, url: &str, platform: ExternalPlatform) -> anyhow::Result<ExternalCollection> {
    let final_url = resolve_shortlink(http, url, platform).await;
    let col = match platform {
        ExternalPlatform::Deezer => fetch_deezer(http, &final_url).await?,
        ExternalPlatform::Spotify => fetch_spotify(http, data_dir, &final_url).await?,
        ExternalPlatform::SoundCloud => fetch_soundcloud(http, &final_url).await?,
        ExternalPlatform::AppleMusic | ExternalPlatform::Tidal | ExternalPlatform::Bandcamp => {
            fetch_html_metadata(http, &final_url, platform).await?
        }
    };
    anyhow::ensure!(!col.tracks.is_empty(), "{}", crate::tr!("link-no-songs"));
    Ok(col)
}

async fn resolve_shortlink(http: &reqwest::Client, url: &str, platform: ExternalPlatform) -> String {
    let is_short = matches!(
        platform,
        ExternalPlatform::Spotify | ExternalPlatform::Deezer | ExternalPlatform::SoundCloud
    ) && (url.contains("spotify.link/")
        || url.contains("spoti.fi/")
        || url.contains("deezer.page.link/")
        || url.contains("link.deezer.com/")
        || url.contains("on.soundcloud.com/"));
    if !is_short {
        return url.to_owned();
    }
    match http.get(url).header("User-Agent", UA).timeout(Duration::from_secs(10)).send().await {
        Ok(resp) => resp.url().as_str().to_owned(),
        Err(_) => url.to_owned(),
    }
}

async fn fetch_deezer(http: &reqwest::Client, url: &str) -> anyhow::Result<ExternalCollection> {
    let parsed = url::Url::parse(url)?;
    let parts: Vec<&str> = parsed.path_segments().map(|s| s.filter(|p| !p.is_empty()).collect()).unwrap_or_default();
    let (kind, id) = parts
        .windows(2)
        .find_map(|w| matches!(w[0], "playlist" | "album" | "track").then_some((w[0], w[1])))
        .ok_or_else(|| anyhow::anyhow!("{}", crate::tr!("link-not-found")))?;
    let api_url = format!("https://api.deezer.com/{kind}/{id}");
    let v: Value = http
        .get(&api_url)
        .header("User-Agent", UA)
        .timeout(Duration::from_secs(12))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut col = parse_deezer_json(kind, &v)?;
    // Large Deezer playlists paginate `tracks.next` (usually 400 per page).
    if kind != "track" && col.tracks.len() < MAX_EXTERNAL_TRACKS {
        let fallback_artist = v["artist"]["name"].as_str().unwrap_or("").trim().to_owned();
        let mut next = v["tracks"]["next"].as_str().map(str::to_owned);
        while let Some(next_url) = next.take()
            && col.tracks.len() < MAX_EXTERNAL_TRACKS
        {
            let Ok(resp) = http.get(&next_url).header("User-Agent", UA).timeout(Duration::from_secs(12)).send().await else { break };
            let Ok(page) = resp.json::<Value>().await else { break };
            let Some(arr) = page["data"].as_array() else { break };
            for item in arr {
                if col.tracks.len() >= MAX_EXTERNAL_TRACKS {
                    break;
                }
                let Some(t) = item["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) else { continue };
                let artist = item["artist"]["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&fallback_artist);
                col.tracks.push(ExternalTrack { title: t.to_owned(), artist: artist.to_owned() });
            }
            next = page["next"].as_str().map(str::to_owned);
        }
    }
    Ok(col)
}

fn parse_deezer_json(kind: &str, v: &Value) -> anyhow::Result<ExternalCollection> {
    if v["error"].is_object() {
        anyhow::bail!("{}", v["error"]["message"].as_str().unwrap_or("Deezer returned an error"));
    }
    let title = v["title"].as_str().unwrap_or("Deezer").trim().to_owned();
    let mut tracks = Vec::new();
    if kind == "track" {
        let artist = v["artist"]["name"].as_str().unwrap_or("").trim().to_owned();
        if !title.is_empty() {
            tracks.push(ExternalTrack { title: title.clone(), artist });
        }
    } else if let Some(arr) = v["tracks"]["data"].as_array() {
        let fallback_artist = v["artist"]["name"].as_str().unwrap_or("").trim();
        for item in arr.iter().take(MAX_EXTERNAL_TRACKS) {
            let Some(t) = item["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) else { continue };
            let artist = item["artist"]["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(fallback_artist);
            tracks.push(ExternalTrack { title: t.to_owned(), artist: artist.to_owned() });
        }
    }
    Ok(ExternalCollection { title, tracks })
}

async fn fetch_spotify(http: &reqwest::Client, data_dir: &Path, url: &str) -> anyhow::Result<ExternalCollection> {
    let parsed = url::Url::parse(url)?;
    let parts: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty() && !p.starts_with("intl-")).collect())
        .unwrap_or_default();
    let (kind, id) = parts
        .windows(2)
        .find_map(|w| matches!(w[0], "track" | "album" | "playlist").then_some((w[0], w[1])))
        .ok_or_else(|| anyhow::anyhow!("{}", crate::tr!("link-not-found")))?;
    let embed_url = format!("https://open.spotify.com/embed/{kind}/{id}");
    let html = http
        .get(&embed_url)
        .header("User-Agent", UA)
        .timeout(Duration::from_secs(12))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let embed_col = parse_spotify_embed_html(&html)?;
    // Spotify's public embed caps `trackList` at 100 entries. When a playlist hits that cap,
    // fetch the full tracklist anonymously through Spotify's web-player client (zero sign-in).
    if kind == "playlist" && embed_col.tracks.len() >= 100 {
        match fetch_spotify_full_playlist(id, data_dir).await {
            Ok(full) if full.tracks.len() > embed_col.tracks.len() => return Ok(full),
            Ok(_) => {}
            Err(e) => log::warn!("spotify full playlist fallback for {id}: {e:#}"),
        }
    }
    Ok(embed_col)
}

async fn fetch_spotify_full_playlist(id: &str, data_dir: &Path) -> anyhow::Result<ExternalCollection> {
    let client = crate::transfer::spotify::Client::connect(None, data_dir).await?;
    let pl = client.playlist(id, |_, _| {}).await?;
    let tracks: Vec<ExternalTrack> = pl
        .tracks
        .into_iter()
        .take(MAX_EXTERNAL_TRACKS)
        .map(|t| ExternalTrack { artist: t.artist_line(), title: t.name })
        .collect();
    Ok(ExternalCollection { title: pl.name, tracks })
}

fn parse_spotify_embed_html(html: &str) -> anyhow::Result<ExternalCollection> {
    let start_tag = r#"<script id="__NEXT_DATA__" type="application/json">"#;
    let start = html.find(start_tag).ok_or_else(|| anyhow::anyhow!("{}", crate::tr!("link-not-found")))? + start_tag.len();
    let end = html[start..].find("</script>").ok_or_else(|| anyhow::anyhow!("{}", crate::tr!("link-not-found")))?;
    let root: Value = serde_json::from_str(&html[start..start + end])?;
    let ent = &root["props"]["pageProps"]["state"]["data"]["entity"];
    let title = ent["name"].as_str().or_else(|| ent["title"].as_str()).unwrap_or("Spotify").trim().to_owned();
    let mut tracks = Vec::new();
    if let Some(list) = ent["trackList"].as_array().filter(|a| !a.is_empty()) {
        for item in list.iter().take(MAX_EXTERNAL_TRACKS) {
            let Some(t) = item["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) else { continue };
            let artist = item["subtitle"].as_str().unwrap_or("").replace('\u{a0}', " ").trim().to_owned();
            tracks.push(ExternalTrack { title: t.to_owned(), artist });
        }
    } else if !title.is_empty() {
        let artists: Vec<&str> = ent["artists"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a["name"].as_str().map(str::trim).filter(|s| !s.is_empty()))
            .collect();
        tracks.push(ExternalTrack { title: title.clone(), artist: artists.join(", ") });
    }
    Ok(ExternalCollection { title, tracks })
}

async fn fetch_soundcloud(http: &reqwest::Client, url: &str) -> anyhow::Result<ExternalCollection> {
    // Fetch HTML once so we can hydrate full multi-track sets/playlists (resolving stub IDs
    // via SoundCloud's public api-v2 tracks endpoint) before falling back to JSON-LD / oEmbed.
    if let Ok(resp) = http
        .get(url)
        .header("User-Agent", UA)
        .header("Accept-Language", "en-US,en;q=0.9")
        .timeout(Duration::from_secs(12))
        .send()
        .await
        && let Ok(resp) = resp.error_for_status()
        && let Ok(html) = resp.text().await
    {
        if let Some(parsed) = parse_soundcloud_hydration_slots(&html) {
            let tracks = resolve_soundcloud_slots(http, &html, parsed.slots, &parsed.owner).await;
            if !tracks.is_empty() {
                return Ok(ExternalCollection { title: parsed.title, tracks });
            }
        }
        if let Ok(col) = parse_html_metadata(&html, ExternalPlatform::SoundCloud)
            && !col.tracks.is_empty()
        {
            return Ok(col);
        }
    }
    let oembed = format!("https://soundcloud.com/oembed?format=json&url={}", url::form_urlencoded::byte_serialize(url.as_bytes()).collect::<String>());
    let v: Value = http
        .get(&oembed)
        .header("User-Agent", UA)
        .timeout(Duration::from_secs(10))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let raw_title = v["title"].as_str().unwrap_or("").trim();
    let author = v["author_name"].as_str().unwrap_or("").trim();
    let title = raw_title.strip_suffix(&format!(" by {author}")).unwrap_or(raw_title).trim().to_owned();
    let tracks = if title.is_empty() {
        Vec::new()
    } else {
        vec![ExternalTrack { title: title.clone(), artist: author.to_owned() }]
    };
    Ok(ExternalCollection { title, tracks })
}

async fn fetch_html_metadata(http: &reqwest::Client, url: &str, platform: ExternalPlatform) -> anyhow::Result<ExternalCollection> {
    let html = http
        .get(url)
        .header("User-Agent", UA)
        .header("Accept-Language", "en-US,en;q=0.9")
        .timeout(Duration::from_secs(12))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    parse_html_metadata(&html, platform)
}

fn parse_html_metadata(html: &str, platform: ExternalPlatform) -> anyhow::Result<ExternalCollection> {
    // 1. JSON-LD blocks (Apple Music, Bandcamp, Tidal, SoundCloud).
    for block in extract_json_ld_blocks(html) {
        if let Ok(v) = serde_json::from_str::<Value>(block)
            && let Some(col) = parse_json_ld_value(&v)
            && !col.tracks.is_empty()
        {
            return Ok(col);
        }
    }
    // 2. SoundCloud hydration payload (multi-track sets/playlists).
    if platform == ExternalPlatform::SoundCloud
        && let Some(col) = parse_soundcloud_hydration(html)
        && !col.tracks.is_empty()
    {
        return Ok(col);
    }
    // 3. OpenGraph / <title> fallback for single tracks.
    let og_title = meta_content(html, "property=\"og:title\"")
        .or_else(|| meta_content(html, "name=\"og:title\""))
        .or_else(|| html_tag_text(html, "title"))
        .map(|s| clean_platform_title(&decode_entities(&s), platform))
        .unwrap_or_default();
    let og_desc = meta_content(html, "property=\"og:description\"")
        .or_else(|| meta_content(html, "name=\"description\""))
        .map(|s| decode_entities(&s))
        .unwrap_or_default();
    if og_title.is_empty() {
        anyhow::bail!("{}", crate::tr!("link-not-found"));
    }
    let (title, artist) = split_title_and_artist(&og_title, &og_desc);
    Ok(ExternalCollection {
        title: title.clone(),
        tracks: vec![ExternalTrack { title, artist }],
    })
}

fn extract_json_ld_blocks(html: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find("application/ld+json") {
        let after = &rest[pos..];
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        let Some(end) = body.find("</script>") else { break };
        let json = body[..end].trim();
        if !json.is_empty() {
            out.push(json);
        }
        rest = &body[end + 9..];
    }
    out
}

fn parse_json_ld_value(v: &Value) -> Option<ExternalCollection> {
    if let Some(arr) = v.as_array() {
        return arr.iter().find_map(parse_json_ld_value);
    }
    if let Some(graph) = v["@graph"].as_array() {
        return graph.iter().find_map(parse_json_ld_value);
    }
    let kind = v["@type"].as_str()?;
    let title = decode_entities(v["name"].as_str().unwrap_or("")).trim().to_owned();
    let default_artist = extract_artist_name(&v["byArtist"]).or_else(|| extract_artist_name(&v["author"])).unwrap_or_default();
    match kind {
        "MusicPlaylist" | "MusicAlbum" => {
            let mut tracks = Vec::new();
            let list = v["track"]
                .as_array()
                .or_else(|| v["tracks"].as_array())
                .or_else(|| v["track"]["itemListElement"].as_array())
                .or_else(|| v["tracks"]["itemListElement"].as_array());
            if let Some(items) = list {
                for entry in items.iter().take(MAX_EXTERNAL_TRACKS) {
                    let item = if entry["item"].is_object() { &entry["item"] } else { entry };
                    let Some(name) = item["name"].as_str().map(decode_entities) else { continue };
                    let name = name.trim().to_owned();
                    if name.is_empty() {
                        continue;
                    }
                    let artist = extract_artist_name(&item["byArtist"])
                        .or_else(|| extract_artist_name(&item["author"]))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| default_artist.clone());
                    tracks.push(ExternalTrack { title: name, artist });
                }
            }
            (!tracks.is_empty()).then_some(ExternalCollection { title, tracks })
        }
        "MusicRecording" => {
            (!title.is_empty()).then(|| ExternalCollection {
                title: title.clone(),
                tracks: vec![ExternalTrack { title, artist: default_artist }],
            })
        }
        _ => None,
    }
}

fn extract_artist_name(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        let s = decode_entities(s).trim().to_owned();
        return (!s.is_empty()).then_some(s);
    }
    if let Some(s) = v["name"].as_str() {
        let s = decode_entities(s).trim().to_owned();
        return (!s.is_empty()).then_some(s);
    }
    if let Some(arr) = v.as_array() {
        let names: Vec<String> = arr.iter().filter_map(extract_artist_name).collect();
        if !names.is_empty() {
            return Some(names.join(", "));
        }
    }
    None
}

enum SoundCloudSlot {
    Resolved(ExternalTrack),
    Stub(u64),
}

struct SoundCloudParsed {
    title: String,
    owner: String,
    slots: Vec<SoundCloudSlot>,
}

fn parse_soundcloud_hydration_slots(html: &str) -> Option<SoundCloudParsed> {
    let marker = "window.__sc_hydration = ";
    let start = html.find(marker)? + marker.len();
    let end = html[start..].find(";</script>")?;
    let items: Value = serde_json::from_str(&html[start..start + end]).ok()?;
    for entry in items.as_array()? {
        let kind = entry["hydratable"].as_str().unwrap_or("");
        let data = &entry["data"];
        if matches!(kind, "playlist" | "systemPlaylist") {
            let title = data["title"].as_str().unwrap_or("SoundCloud").trim().to_owned();
            let owner = data["user"]["username"].as_str().unwrap_or("").trim().to_owned();
            let mut slots = Vec::new();
            for t in data["tracks"].as_array().into_iter().flatten().take(MAX_EXTERNAL_TRACKS) {
                if let Some(name) = t["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    let artist = t["user"]["username"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&owner);
                    slots.push(SoundCloudSlot::Resolved(ExternalTrack { title: name.to_owned(), artist: artist.to_owned() }));
                } else if let Some(id) = t["id"].as_u64() {
                    slots.push(SoundCloudSlot::Stub(id));
                }
            }
            if !slots.is_empty() {
                return Some(SoundCloudParsed { title, owner, slots });
            }
        } else if kind == "sound"
            && let Some(name) = data["title"].as_str().map(str::trim).filter(|s| !s.is_empty())
        {
            let artist = data["user"]["username"].as_str().unwrap_or("").trim().to_owned();
            return Some(SoundCloudParsed {
                title: name.to_owned(),
                owner: artist.clone(),
                slots: vec![SoundCloudSlot::Resolved(ExternalTrack { title: name.to_owned(), artist })],
            });
        }
    }
    None
}

fn parse_soundcloud_hydration(html: &str) -> Option<ExternalCollection> {
    let parsed = parse_soundcloud_hydration_slots(html)?;
    let tracks: Vec<ExternalTrack> = parsed
        .slots
        .into_iter()
        .filter_map(|s| match s {
            SoundCloudSlot::Resolved(t) => Some(t),
            SoundCloudSlot::Stub(_) => None,
        })
        .collect();
    (!tracks.is_empty()).then_some(ExternalCollection { title: parsed.title, tracks })
}

/// Extract SoundCloud's public web `client_id` from a JS asset bundle snippet.
fn extract_soundcloud_client_id(js: &str) -> Option<String> {
    for needle in ["client_id:\"", "client_id=\"", "client_id='"] {
        let mut rest = js;
        while let Some(pos) = rest.find(needle) {
            let after = &rest[pos + needle.len()..];
            let quote = needle.as_bytes()[needle.len() - 1] as char;
            if let Some(end) = after.find(quote) {
                let candidate = &after[..end];
                if candidate.len() == 32 && candidate.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    return Some(candidate.to_owned());
                }
            }
            rest = after;
        }
    }
    None
}

fn soundcloud_script_urls(html: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find("https://a-v2.sndcdn.com/assets/") {
        let after = &rest[pos..];
        let Some(end) = after.find('"') else { break };
        let url = &after[..end];
        if url.ends_with(".js") && !urls.iter().any(|u| u == url) {
            urls.push(url.to_owned());
        }
        rest = &after[end..];
    }
    urls
}

async fn soundcloud_client_id(http: &reqwest::Client, html: &str, force_refresh: bool) -> Option<String> {
    if !force_refresh
        && let Some(cached) = SC_CLIENT_ID.read().unwrap_or_else(|e| e.into_inner()).clone()
    {
        return Some(cached);
    }
    // Scan in reverse order: SoundCloud's client_id consistently lives in the last few app chunks.
    for script_url in soundcloud_script_urls(html).into_iter().rev() {
        let Ok(resp) = http.get(&script_url).header("User-Agent", UA).timeout(Duration::from_secs(10)).send().await else { continue };
        let Ok(js) = resp.text().await else { continue };
        if let Some(cid) = extract_soundcloud_client_id(&js) {
            *SC_CLIENT_ID.write().unwrap_or_else(|e| e.into_inner()) = Some(cid.clone());
            return Some(cid);
        }
    }
    None
}

async fn fetch_soundcloud_track_batch(http: &reqwest::Client, ids: &[u64], client_id: &str, owner: &str) -> Result<HashMap<u64, ExternalTrack>, reqwest::StatusCode> {
    let joined: String = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let url = format!("https://api-v2.soundcloud.com/tracks?ids={joined}&client_id={client_id}");
    let Ok(resp) = http.get(&url).header("User-Agent", UA).timeout(Duration::from_secs(12)).send().await else {
        return Err(reqwest::StatusCode::SERVICE_UNAVAILABLE);
    };
    if !resp.status().is_success() {
        return Err(resp.status());
    }
    let Ok(arr) = resp.json::<Vec<Value>>().await else {
        return Ok(HashMap::new());
    };
    let mut map = HashMap::with_capacity(arr.len());
    for t in arr {
        let Some(id) = t["id"].as_u64() else { continue };
        let Some(name) = t["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) else { continue };
        let artist = t["user"]["username"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(owner);
        map.insert(id, ExternalTrack { title: name.to_owned(), artist: artist.to_owned() });
    }
    Ok(map)
}

async fn resolve_soundcloud_slots(http: &reqwest::Client, html: &str, slots: Vec<SoundCloudSlot>, owner: &str) -> Vec<ExternalTrack> {
    let stub_ids: Vec<u64> = slots
        .iter()
        .filter_map(|s| match s {
            SoundCloudSlot::Stub(id) => Some(*id),
            SoundCloudSlot::Resolved(_) => None,
        })
        .collect();
    let mut resolved_map: HashMap<u64, ExternalTrack> = HashMap::new();
    if !stub_ids.is_empty()
        && let Some(cid) = soundcloud_client_id(http, html, false).await
    {
        // Fetch stub IDs in parallel chunks of 50 (SoundCloud api-v2 max per batch), bounded to 6 concurrent calls.
        let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
        let chunks: Vec<Vec<u64>> = stub_ids.chunks(50).map(|c| c.to_vec()).collect();
        let mut handles = Vec::with_capacity(chunks.len());
        for chunk in &chunks {
            let (http, chunk, cid, owner, sem) = (http.clone(), chunk.clone(), cid.clone(), owner.to_owned(), sem.clone());
            handles.push(tokio::spawn(async move {
                let _permit = sem.acquire_owned().await;
                fetch_soundcloud_track_batch(&http, &chunk, &cid, &owner).await
            }));
        }
        let mut auth_failed = false;
        for h in handles {
            match h.await {
                Ok(Ok(m)) => resolved_map.extend(m),
                Ok(Err(reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN)) => {
                    auth_failed = true;
                }
                _ => {}
            }
        }
        // If the cached client_id expired, extract a fresh one and retry missing stubs once.
        if auth_failed
            && let Some(fresh) = soundcloud_client_id(http, html, true).await
        {
            let remaining: Vec<u64> = stub_ids.into_iter().filter(|id| !resolved_map.contains_key(id)).collect();
            for chunk in remaining.chunks(50) {
                if let Ok(m) = fetch_soundcloud_track_batch(http, chunk, &fresh, owner).await {
                    resolved_map.extend(m);
                }
            }
        }
    }
    let mut out = Vec::with_capacity(slots.len());
    for slot in slots {
        match slot {
            SoundCloudSlot::Resolved(t) => out.push(t),
            SoundCloudSlot::Stub(id) => {
                if let Some(t) = resolved_map.remove(&id) {
                    out.push(t);
                }
            }
        }
    }
    out
}

fn meta_content(html: &str, needle: &str) -> Option<String> {
    let pos = html.find(needle)?;
    let tag_start = html[..pos].rfind('<')?;
    let tag_end = pos + html[pos..].find('>')?;
    let tag = &html[tag_start..tag_end];
    let cpos = tag.find("content=\"")? + 9;
    let cend = tag[cpos..].find('"')?;
    let val = tag[cpos..cpos + cend].trim();
    (!val.is_empty()).then(|| val.to_owned())
}

fn html_tag_text(html: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = html.find(&open)? + open.len();
    let end = html[start..].find(&close)?;
    let val = html[start..start + end].trim();
    (!val.is_empty()).then(|| val.to_owned())
}

fn clean_platform_title(raw: &str, platform: ExternalPlatform) -> String {
    let suffixes: &[&str] = match platform {
        ExternalPlatform::AppleMusic => &[" on Apple Music", " - Apple Music", " — Apple Music"],
        ExternalPlatform::Spotify => &[" | Spotify", " - song and lyrics by ", " - Single by "],
        ExternalPlatform::Deezer => &[" - Deezer", " | Deezer"],
        ExternalPlatform::SoundCloud => &[" | Listen online for free on SoundCloud", " on SoundCloud"],
        ExternalPlatform::Tidal => &[" on TIDAL", " | TIDAL", " - TIDAL"],
        ExternalPlatform::Bandcamp => &[" | Bandcamp"],
    };
    let mut s = raw.trim();
    for suf in suffixes {
        if let Some(stripped) = s.strip_suffix(suf) {
            s = stripped.trim();
        }
    }
    s.to_owned()
}

fn split_title_and_artist(title: &str, desc: &str) -> (String, String) {
    for sep in [" by ", " - ", " — ", " – ", " | "] {
        if let Some((a, b)) = title.split_once(sep) {
            let (a, b) = (a.trim(), b.trim());
            if !a.is_empty() && !b.is_empty() {
                return (a.to_owned(), b.to_owned());
            }
        }
    }
    // Fall back to artist hints in og:description (e.g. "Listen to X by Artist").
    if let Some((_, rest)) = desc.split_once(" by ") {
        let artist = rest.split(['.', '·', '|', '\n']).next().unwrap_or("").trim();
        if !artist.is_empty() && artist.len() < 80 {
            return (title.to_owned(), artist.to_owned());
        }
    }
    (title.to_owned(), String::new())
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_deezer_playlist_and_track() {
        let pl = serde_json::json!({
            "title": "Road Trip",
            "tracks": {"data": [
                {"title": "Hey Jude", "artist": {"name": "The Beatles"}},
                {"title": "Dreams", "artist": {"name": "Fleetwood Mac"}}
            ]}
        });
        let col = parse_deezer_json("playlist", &pl).unwrap();
        assert_eq!(col.title, "Road Trip");
        assert_eq!(col.tracks.len(), 2);
        assert_eq!(col.tracks[0], ExternalTrack { title: "Hey Jude".into(), artist: "The Beatles".into() });

        let tr = serde_json::json!({"title": "Time", "artist": {"name": "Pink Floyd"}});
        let single = parse_deezer_json("track", &tr).unwrap();
        assert_eq!(single.tracks, vec![ExternalTrack { title: "Time".into(), artist: "Pink Floyd".into() }]);
    }

    #[test]
    fn parses_spotify_embed_track_and_album() {
        let track_html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Never Gonna Give You Up","artists":[{"name":"Rick Astley"}]}}}}}}</script></html>"#;
        let col = parse_spotify_embed_html(track_html).unwrap();
        assert_eq!(col.title, "Never Gonna Give You Up");
        assert_eq!(col.tracks, vec![ExternalTrack { title: "Never Gonna Give You Up".into(), artist: "Rick Astley".into() }]);

        let album_html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Dark Side","trackList":[{"title":"Speak to Me","subtitle":"Pink Floyd"},{"title":"Time","subtitle":"Pink Floyd"}]}}}}}}</script></html>"#;
        let col = parse_spotify_embed_html(album_html).unwrap();
        assert_eq!(col.title, "Dark Side");
        assert_eq!(col.tracks.len(), 2);
        assert_eq!(col.tracks[1].search_query(), "Time Pink Floyd");
    }

    #[test]
    fn parses_apple_music_and_bandcamp_json_ld() {
        let am_album = r#"<html><script type="application/ld+json">{"@type":"MusicAlbum","name":"Dark Side","byArtist":{"name":"Pink Floyd"},"tracks":[{"@type":"MusicRecording","name":"Speak to Me"},{"@type":"MusicRecording","name":"Time"}]}</script></html>"#;
        let col = parse_html_metadata(am_album, ExternalPlatform::AppleMusic).unwrap();
        assert_eq!(col.title, "Dark Side");
        assert_eq!(col.tracks, vec![
            ExternalTrack { title: "Speak to Me".into(), artist: "Pink Floyd".into() },
            ExternalTrack { title: "Time".into(), artist: "Pink Floyd".into() },
        ]);

        let bc_album = r#"<html><script type="application/ld+json">{"@type":"MusicAlbum","name":"Demo &amp; Live","byArtist":{"name":"Artist"},"track":{"itemListElement":[{"item":{"name":"Intro"}},{"item":{"name":"Outro"}}]}}</script></html>"#;
        let col = parse_html_metadata(bc_album, ExternalPlatform::Bandcamp).unwrap();
        assert_eq!(col.title, "Demo & Live");
        assert_eq!(col.tracks.len(), 2);
        assert_eq!(col.tracks[0].artist, "Artist");
    }

    #[test]
    fn falls_back_to_open_graph_metadata() {
        let html = r#"<html><head><meta property="og:title" content="Blinding Lights by The Weeknd on Apple Music"></head></html>"#;
        let col = parse_html_metadata(html, ExternalPlatform::AppleMusic).unwrap();
        assert_eq!(col.tracks, vec![ExternalTrack { title: "Blinding Lights".into(), artist: "The Weeknd".into() }]);
    }

    #[test]
    fn parses_soundcloud_hydration_stubs_and_client_id() {
        let html = r#"<script>window.__sc_hydration = [{"hydratable":"playlist","data":{"title":"My Mix","user":{"username":"DJ"},"tracks":[{"title":"Track 1","user":{"username":"A"}},{"id":123456},{"id":789012}]}}];</script>"#;
        let parsed = parse_soundcloud_hydration_slots(html).unwrap();
        assert_eq!(parsed.title, "My Mix");
        assert_eq!(parsed.owner, "DJ");
        assert_eq!(parsed.slots.len(), 3);
        assert!(matches!(&parsed.slots[0], SoundCloudSlot::Resolved(t) if t.title == "Track 1" && t.artist == "A"));
        assert!(matches!(parsed.slots[1], SoundCloudSlot::Stub(123456)));
        assert!(matches!(parsed.slots[2], SoundCloudSlot::Stub(789012)));

        let js = r#"foo({client_id:"UVaQ1shLsXatQAVOd94oAtUavs4sH2H6",bar:1})"#;
        assert_eq!(extract_soundcloud_client_id(js).as_deref(), Some("UVaQ1shLsXatQAVOd94oAtUavs4sH2H6"));
    }
}
