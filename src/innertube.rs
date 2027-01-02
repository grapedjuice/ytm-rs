//! Direct InnerTube `/player` call using the visionOS client.
//!
//! As of Oct 2026 this client returns plain (unciphered) stream URLs that need neither
//! signature deobfuscation nor a PO token, and googlevideo serves every byte range for
//! them; the web clients' streams need a PO token or get cut off after 1 MiB, so this
//! is the path for everyone except signed-in Premium accounts (see `webmusic.rs`).
//! About one in three of the visitor IDs YouTube gives out gets this client's file URLs cut
//! off at 1 MiB too (Dec 2026): another ID plays them (`MadeFor`), and its HLS segments play
//! with any (`hls_audio`, `hls.rs`).
//! Mirrors yt-dlp's `visionos` client definition; update together if YouTube changes it.

use serde_json::{Value, json};

use crate::locale::ENGLISH;
use crate::proxy::Over;

pub const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
pub const IOS_PRODUCER_UA: &str = "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";

/// The audio format a stream is picked in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// To play: whichever sounds best, Opus or AAC.
    Play,
    /// A download saved as .m4a: AAC only.
    Aac,
    /// A download saved as .opus: Opus first, AAC where the song has none.
    Opus,
}

pub struct Stream {
    pub url: String,
    pub size: u64,
    pub duration_ms: u64,
    /// dB above YouTube's -14 LUFS loudness target (positive = louder).
    pub loudness_db: Option<f32>,
    /// Opus in WebM; otherwise AAC in MP4.
    pub opus: bool,
    pub itag: u32,
    /// What the format's metadata gives as its bitrate (bps), average first.
    pub bitrate: Option<u64>,
}

/// What the URL of a visionOS file was made for. YouTube refuses the file past its first
/// minute or so to some of the visitor IDs it gives out: the same ones each time, for nearly
/// every song.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeFor {
    pub visitor: String,
    /// The way out (`proxy::exit`): from another address the URL is refused.
    exit: u32,
    /// When it stops working (Unix time, s).
    expires: Option<u64>,
}

impl MadeFor {
    /// For a `url` YouTube just gave `visitor`, over the way out in use now.
    pub fn new(visitor: String, url: &str) -> Self {
        Self { visitor, exit: crate::proxy::exit(), expires: crate::ytdlp::expires(url) }
    }

    /// Whether a 403 at `now` (Unix time, s), with `exit` the way out, is for the visitor ID:
    /// the URL hasn't run out, and is still this address's.
    pub fn visitor_refused(&self, now: u64, exit: u32) -> bool {
        self.exit == exit && self.expires.is_none_or(|at| now < at)
    }
}

/// A format's bitrate (bps) by its metadata: the average one where it gives that.
pub fn bitrate(format: &Value) -> Option<u64> {
    format["averageBitrate"].as_u64().or(format["bitrate"].as_u64()).filter(|&b| b > 0)
}

/// A format's loudness relative to YouTube's target, falling back to the track-level
/// figure in `playerConfig.audioConfig`.
pub fn loudness(resp: &Value, format: &Value) -> Option<f32> {
    format["loudnessDb"].as_f64().map(|v| v as f32).or_else(|| {
        let a = &resp["playerConfig"]["audioConfig"];
        let track = a["trackAbsoluteLoudnessLkfs"].as_f64().or_else(|| a["perceptualLoudnessDb"].as_f64())?;
        Some((track - a["loudnessTargetLkfs"].as_f64().unwrap_or(-14.0)) as f32)
    })
}

/// The audio format with `itag`, in the video's own language. A video with dubbed audio
/// lists each itag once for every language, the dubs first (Arabic leads, alphabetically).
/// The original track says so in its `xtags`; failing that, the default one.
pub fn audio_format(formats: &[Value], itag: u64) -> Option<&Value> {
    let same = || formats.iter().filter(move |f| f["itag"] == itag);
    same().find(|f| f["xtags"].as_str().is_some_and(is_original)).or_else(|| same().find(|f| f["audioTrack"]["audioIsDefault"] == true)).or_else(|| same().next())
}

/// `xtags` (URL-safe base64 of a protobuf of key/value pairs) holds `acont=original` for a
/// video's original audio track, where a dub has `acont=dubbed` or `acont=dubbed-auto`.
fn is_original(xtags: &str) -> bool {
    use base64::Engine;
    // The pair's key and value, each after its field tag and length.
    const PAIR: &[u8] = b"\x05acont\x12\x08original";
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(xtags.trim_end_matches('=')).is_ok_and(|b| b.windows(PAIR.len()).any(|w| w == PAIR))
}

/// A request to `endpoint` as the Android VR client, with its context added to `body`.
fn android_vr(http: &reqwest::Client, endpoint: &str, mut body: Value) -> reqwest::RequestBuilder {
    const VERSION: &str = "1.73.21";
    body["context"] = json!({"client": {
        "clientName": "ANDROID_VR",
        "clientVersion": VERSION,
        "deviceMake": "Pico",
        "deviceModel": "A8110",
        "osName": "Android",
        "osVersion": "10",
        "androidSdkVersion": 29,
        // English whatever Settings › Song info says, so an album's playlist is titled
        // "Album - …" (`album_songs` reads it).
        "hl": ENGLISH.hl,
        "gl": ENGLISH.gl,
    }});
    http.post(format!("https://youtubei.googleapis.com/youtubei/v1/{endpoint}"))
        .query(&[("prettyPrint", "false")])
        .header("User-Agent", format!("com.google.android.apps.youtube.vr.pico/{VERSION} (Linux; U; Android 10; A8110 Build/QKQ1) gzip"))
        .header("X-YouTube-Client-Name", "28")
        .header("X-YouTube-Client-Version", VERSION)
        .json(&body)
}

/// The Android VR client's queue for an album's playlist (`OLAK5uy_…`). Unlike the web
/// clients, which list a track's music video when it has one, it lists the album's songs.
/// Needs no sign-in or PO token. Mirrors Morphe's "Play albums songs" patch
/// (github.com/MorpheApp/morphe-patches, `PlaylistRequest.java`); update together.
pub async fn album_queue(http: &reqwest::Client, playlist_id: &str) -> anyhow::Result<Value> {
    let body = json!({"playlistId": playlist_id, "contentCheckOk": true, "racyCheckOk": true});
    Ok(android_vr(http, "next", body).timeout(std::time::Duration::from_secs(8)).send().await?.error_for_status()?.json().await?)
}

/// These videos as the Android VR client would queue them: one it won't play says why in
/// `unplayableText`. Needs no sign-in. `Null`: one of them was deleted (404) or is private
/// (403), and YouTube then says nothing of the others either.
pub async fn queue_videos(http: &reqwest::Client, ids: &[String]) -> anyhow::Result<Value> {
    const PLAYS: &str = "queueDatas/content/playlistPanelVideoRenderer(videoId,unplayableText)";
    let request = android_vr(http, "music/get_queue", json!({"videoIds": ids})).query(&[("fields", PLAYS)]);
    let answer = request.timeout(std::time::Duration::from_secs(4)).send().await?;
    if matches!(answer.status(), reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::FORBIDDEN) {
        return Ok(Value::Null);
    }
    Ok(answer.error_for_status()?.json().await?)
}

/// A song's Lyrics tab (`MPLY…`) as the Android app gets it: each line with its time, which
/// the web player's page leaves out. A music video's lines mostly come without theirs.
/// Needs no sign-in. `Null`: YouTube no longer answers this version of the app (400, as
/// 5.28 gets). That's an answer too, so the song's other lyrics are still kept on disk.
pub async fn timed_lyrics(http: &reqwest::Client, browse_id: &str) -> anyhow::Result<Value> {
    const VERSION: &str = "9.50.51";
    // Only the lines: the whole answer is over 600 KB, nearly all of it the tab's layout.
    const LINES: &str = "contents/elementRenderer/newElement/type/componentType/model/timedLyricsModel/lyricsData/timedLyricsData(lyricLine,cueRange)";
    let body = json!({
        "context": {"client": {"clientName": "ANDROID_MUSIC", "clientVersion": VERSION, "hl": ENGLISH.hl, "gl": ENGLISH.gl}},
        "browseId": browse_id,
    });
    let answer = http
        .post("https://music.youtube.com/youtubei/v1/browse")
        .query(&[("prettyPrint", "false"), ("fields", LINES)])
        .header("User-Agent", format!("com.google.android.apps.youtube.music/{VERSION} (Linux; U; Android 14) gzip"))
        .header("X-YouTube-Client-Name", "21")
        .header("X-YouTube-Client-Version", VERSION)
        .timeout(std::time::Duration::from_secs(8))
        .json(&body)
        .send()
        .await?;
    if answer.status() == reqwest::StatusCode::BAD_REQUEST {
        return Ok(Value::Null);
    }
    Ok(answer.error_for_status()?.json().await?)
}

/// The day a video was uploaded, in days since 1970-01-01 (`None`: YouTube doesn't say).
/// In music.youtube.com's player answer, also for a video it won't play. Needs no
/// sign-in.
pub async fn upload_date(http: &reqwest::Client, video_id: &str) -> anyhow::Result<Option<i64>> {
    use crate::webmusic::{UA, VERSION};
    let body = json!({
        "context": {"client": {"clientName": "WEB_REMIX", "clientVersion": VERSION, "hl": ENGLISH.hl, "gl": ENGLISH.gl}},
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let answer: Value = http
        .post("https://music.youtube.com/youtubei/v1/player")
        .query(&[("prettyPrint", "false"), ("fields", "microformat/microformatDataRenderer(uploadDate,publishDate)")])
        .header("User-Agent", UA)
        .header("X-YouTube-Client-Name", "67")
        .header("X-YouTube-Client-Version", VERSION)
        .header("Origin", "https://music.youtube.com")
        .timeout(std::time::Duration::from_secs(8))
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(parse_upload_date(&answer))
}

fn parse_upload_date(answer: &Value) -> Option<i64> {
    let dates = &answer["microformat"]["microformatDataRenderer"];
    ["uploadDate", "publishDate"].iter().find_map(|k| calendar_day(dates[k].as_str()?))
}

/// "2009-10-24" or "2009-10-24T23:57:33-07:00" as a day since 1970-01-01: the date as
/// written, whatever its time zone.
fn calendar_day(date: &str) -> Option<i64> {
    let date = date.split('T').next()?;
    let mut parts = date.split('-').map(|p| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse::<u32>().ok())?);
    let (y, m, d) = (i64::from(parts.next()??), parts.next()??, parts.next()??);
    let day = crate::recap::days_from_civil(y, m, d);
    // A month 13 or a February 30 comes back as another date.
    (date.len() == 10 && parts.next().is_none() && crate::recap::civil_from_days(day) == (y, m, d)).then_some(day)
}

/// Opus (itag 251, about 130-160 kbps) when the song has it and `want` takes it, else AAC.
pub async fn audio_stream(http: &reqwest::Client, video_id: &str, visitor_data: &str, want: Want) -> anyhow::Result<Stream> {
    let resp = player_with(http, video_id, visitor_data, &VISIONOS).await?;
    pick_audio(&resp, video_id, want, "visionOS")
}

/// [`audio_stream`] as iOS Producer, for a Made for Kids song (see [`IOS_PRODUCER`]).
pub async fn ios_producer_audio_stream(http: &reqwest::Client, video_id: &str, visitor_data: &str) -> anyhow::Result<Stream> {
    let resp = player_with(http, video_id, visitor_data, &IOS_PRODUCER).await?;
    pick_audio(&resp, video_id, Want::Aac, "iOS Producer")
}

fn pick_audio(resp: &Value, video_id: &str, want: Want, client_label: &str) -> anyhow::Result<Stream> {
    // Opus in WebM (251) when it's wanted; AAC-LC in MP4 (140), HE-AAC (139) as fallbacks.
    let formats = resp["streamingData"]["adaptiveFormats"].as_array().map(Vec::as_slice).unwrap_or_default();
    let itags: &[u64] = if want == Want::Aac { &[140, 139] } else { &[251, 140, 139] };
    itags
        .iter()
        .find_map(|itag| {
            let f = audio_format(formats, *itag)?;
            log::info!("{client_label}: {video_id} itag {itag} ({} kbps)", f["averageBitrate"].as_u64().or(f["bitrate"].as_u64()).unwrap_or(0) / 1000);
            Some(Stream {
                url: f["url"].as_str()?.to_owned(),
                size: f["contentLength"].as_str()?.parse().ok()?,
                duration_ms: f["approxDurationMs"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0),
                loudness_db: loudness(resp, f),
                opus: *itag == 251,
                itag: *itag as u32,
                bitrate: bitrate(f),
            })
        })
        .ok_or_else(|| {
            // A broadcast still running has no file to it yet, only its playlist.
            if resp["videoDetails"]["isLive"] == true { OnlyLive.into() } else { anyhow::anyhow!("no audio stream in {client_label} player response") }
        })
}

/// It's a live stream, which `hls_audio` plays.
#[derive(Debug)]
pub struct OnlyLive;

impl std::fmt::Display for OnlyLive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a live stream, not a file")
    }
}

impl std::error::Error for OnlyLive {}

/// Metadata for a live HLS audio stream whose media playlist keeps growing.
#[derive(Clone, Debug, PartialEq)]
pub struct HlsLive {
    pub media_url: String,
    /// Media sequence number of the first segment in `HlsStream::segments`.
    pub media_sequence: u64,
    pub target_duration_s: f64,
    /// True when the playlist comes from a muxed MPEG-TS variant rather than audio-only ADTS.
    pub transport_stream: bool,
}

/// The AAC stream as HLS segments: what plays where YouTube cuts the visionOS player's
/// progressive URLs off at 1 MiB with each visitor ID tried (see `hls.rs`), or for live broadcasts.
pub struct HlsStream {
    /// Each segment's start (s) and URL.
    pub segments: Vec<(f64, String)>,
    pub duration_ms: u64,
    pub loudness_db: Option<f32>,
    pub live: Option<HlsLive>,
}

/// Parsed HLS media playlist metadata and segments.
#[derive(Debug, PartialEq)]
pub(crate) struct HlsPlaylist {
    pub segments: Vec<(f64, String)>,
    pub duration_s: f64,
    pub media_sequence: u64,
    pub target_duration_s: f64,
    pub ended: bool,
}

/// HLS audio: itag 234, the AAC-LC of itag 140. (233, HE-AAC, needs SBR, which
/// Symphonia's decoder doesn't do.) Falls back to the lowest-bandwidth muxed variant
/// for live streams that don't list a separate audio rendition.
pub async fn hls_audio(http: &reqwest::Client, video_id: &str, visitor_data: &str) -> anyhow::Result<HlsStream> {
    let resp = player(http, video_id, visitor_data).await?;
    let master_url = resp["streamingData"]["hlsManifestUrl"].as_str().ok_or_else(|| anyhow::anyhow!("no HLS manifest in visionOS player response"))?;
    let get = |url: String| async move {
        let r = http.get(url).header("User-Agent", UA).timeout(std::time::Duration::from_secs(8)).send().await?.error_for_status()?;
        anyhow::Ok(r.text().await?)
    };
    let formats = resp["streamingData"]["adaptiveFormats"].as_array().map(Vec::as_slice).unwrap_or_default();
    let aac = audio_format(formats, 140);
    let track = aac.and_then(|f| f["audioTrack"]["id"].as_str());
    let master = get(master_url.to_owned()).await?;
    let (media_url, transport_stream) = match hls_audio_playlist(&master, "234", track) {
        Some(url) => (url, false),
        None => (hls_muxed_playlist(&master).ok_or_else(|| anyhow::anyhow!("no AAC audio (234) in the HLS manifest"))?, true),
    };
    let playlist = hls_playlist(&get(media_url.clone()).await?);
    anyhow::ensure!(!playlist.segments.is_empty(), "empty HLS audio playlist");
    let loudness_db = loudness(&resp, aac.unwrap_or(&Value::Null));
    if !playlist.ended {
        // Start near the live edge (last 3 segments) so playback begins immediately without
        // trailing far behind the broadcast, while keeping enough buffer to ride out jitter.
        let keep = playlist.segments.len().min(3);
        let skip = playlist.segments.len() - keep;
        let segments = playlist.segments.into_iter().skip(skip).collect::<Vec<_>>();
        let media_sequence = playlist.media_sequence + skip as u64;
        log::info!("visionOS: {video_id} live HLS (seq {media_sequence}, {} initial segments, ts={transport_stream})", segments.len());
        return Ok(HlsStream {
            segments,
            duration_ms: 0,
            loudness_db,
            live: Some(HlsLive {
                media_url,
                media_sequence,
                target_duration_s: playlist.target_duration_s,
                transport_stream,
            }),
        });
    }
    anyhow::ensure!(!transport_stream, "no AAC audio (234) in the HLS manifest");
    let duration_ms = aac.and_then(|f| f["approxDurationMs"].as_str()?.parse().ok()).unwrap_or((playlist.duration_s * 1000.0) as u64);
    log::info!("visionOS: {video_id} HLS itag 234 ({} segments)", playlist.segments.len());
    Ok(HlsStream { segments: playlist.segments, duration_ms, loudness_db, live: None })
}

/// The URI of an HLS master playlist's audio rendition in `group`: the one of `track`
/// (an `audioTrack` id, see [`audio_format`]) when the video has dubs, which the group
/// lists too, and none of them marked default.
fn hls_audio_playlist(master: &str, group: &str, track: Option<&str>) -> Option<String> {
    let group = format!("GROUP-ID=\"{group}\"");
    // A rendition without a URI plays from the video variants: of no use here.
    let renditions = || master.lines().filter(|l| l.starts_with("#EXT-X-MEDIA:") && l.contains("TYPE=AUDIO") && l.contains(&group) && l.contains("URI=\""));
    let wanted = track.map(|t| format!("YT-EXT-AUDIO-CONTENT-ID=\"{t}\""));
    let l = wanted.and_then(|w| renditions().find(|l| l.contains(&w))).or_else(|| renditions().next())?;
    let uri = &l[l.find("URI=\"")? + 5..];
    Some(uri[..uri.find('"')?].to_owned())
}

/// The lowest-bandwidth `#EXT-X-STREAM-INF` variant URI in a master playlist.
fn hls_muxed_playlist(master: &str) -> Option<String> {
    let mut best: Option<(u64, String)> = None;
    let mut pending_bw: Option<u64> = None;
    for line in master.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let bw = rest
                .split(',')
                .find_map(|p| p.trim().strip_prefix("BANDWIDTH="))
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(u64::MAX);
            pending_bw = Some(bw);
        } else if !line.is_empty() && !line.starts_with('#') && let Some(bw) = pending_bw.take()
            && best.as_ref().is_none_or(|(b, _)| bw < *b)
        {
            best = Some((bw, line.to_owned()));
        }
    }
    best.map(|(_, url)| url)
}

/// Parses an HLS media playlist, including sequence number, target duration, and `#EXT-X-ENDLIST`.
pub(crate) fn hls_playlist(media: &str) -> HlsPlaylist {
    let (mut segments, mut at, mut dur) = (Vec::new(), 0.0, 0.0);
    let mut media_sequence = 0;
    let mut target_duration_s = 5.0;
    let mut ended = false;
    for line in media.lines().map(str::trim) {
        if let Some(seq) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            media_sequence = seq.trim().parse().unwrap_or(0);
        } else if let Some(td) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            if let Ok(v) = td.trim().parse::<f64>() && v.is_finite() && v > 0.0 {
                target_duration_s = v;
            }
        } else if line == "#EXT-X-ENDLIST" {
            ended = true;
        } else if let Some(d) = line.strip_prefix("#EXTINF:") {
            dur = d.split(',').next().and_then(|d| d.trim().parse().ok()).unwrap_or(0.0);
        } else if !line.is_empty() && !line.starts_with('#') {
            segments.push((at, line.to_owned()));
            at += dur;
            dur = 0.0;
        }
    }
    HlsPlaylist { segments, duration_s: at, media_sequence, target_duration_s, ended }
}

/// A media playlist's segments, each one's start (s, the `#EXTINF` durations before it)
/// and URL, and their length in all.
#[cfg(test)]
fn hls_segments(media: &str) -> (Vec<(f64, String)>, f64) {
    let p = hls_playlist(media);
    (p.segments, p.duration_s)
}

/// A video's H.264 in fragmented MP4 (or live HLS MPEG-TS), the only video this app decodes.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoStream {
    pub url: String,
    pub itag: u32,
    /// Bytes in the whole file, when the player says.
    pub size: Option<u64>,
    pub width: u32,
    pub height: u32,
    /// Last byte of the header.
    pub init_end: u64,
    /// First and last byte of the fragment index.
    pub index: (u64, u64),
    /// The one its URL was made for.
    pub user_agent: String,
    /// The player's HLS master playlist, where the file's URL is refused partway (see
    /// [`hls_video`]) or for live broadcasts; `None` for a stream from elsewhere.
    pub hls: Option<String>,
    /// What its URL was made for; `None` for a stream from elsewhere.
    pub made_for: Option<std::sync::Arc<MadeFor>>,
    /// True when `url` is a live HLS media playlist (`#EXT-X-MEDIA-SEQUENCE`) rather than a file.
    pub live: bool,
}

/// The player plays the video, but has no H.264 of it.
#[derive(Debug)]
pub struct NoH264;

impl std::fmt::Display for NoH264 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no H.264 video in visionOS player response")
    }
}

impl std::error::Error for NoH264 {}

/// The best of `formats` at most `max_height` tall. Of two as tall, the lower frame rate:
/// a 60 fps video takes twice the decoding, which 720p already can't keep up with.
fn pick_video(formats: &[Value], max_height: u64) -> Option<VideoStream> {
    let range = |v: &Value| Some((v["start"].as_str()?.parse().ok()?, v["end"].as_str()?.parse().ok()?));
    formats
        .iter()
        .filter(|f| f["mimeType"].as_str().is_some_and(|m| m.starts_with("video/mp4") && m.contains("avc1")))
        .filter(|f| f["height"].as_u64().is_some_and(|h| h <= max_height))
        .max_by_key(|f| (f["height"].as_u64(), std::cmp::Reverse(f["fps"].as_u64())))
        .and_then(|f| {
            let (_, init_end) = range(&f["initRange"])?;
            Some(VideoStream { url: f["url"].as_str()?.to_owned(), itag: f["itag"].as_u64()? as u32, size: f["contentLength"].as_str().and_then(|n| n.parse().ok()), width: f["width"].as_u64()? as u32, height: f["height"].as_u64()? as u32, init_end, index: range(&f["indexRange"])?, user_agent: UA.to_owned(), hls: None, made_for: None, live: false })
        })
}

pub(crate) fn resolve_hls_playlist(base: &reqwest::Url, media: &str) -> anyhow::Result<HlsPlaylist> {
    let mut playlist = hls_playlist(media);
    for (_, url) in &mut playlist.segments {
        let resolved = base.join(url)?;
        anyhow::ensure!(matches!(resolved.scheme(), "http" | "https"), "unsupported HLS segment URL");
        *url = resolved.into();
    }
    Ok(playlist)
}

pub(crate) async fn hls_live_playlist(http: &reqwest::Client, media_url: &str, user_agent: &str) -> anyhow::Result<HlsPlaylist> {
    let r = http
        .get(media_url)
        .header("User-Agent", user_agent)
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(reqwest::Error::without_url)?;
    let base = r.url().clone();
    let media = r.text().await.map_err(reqwest::Error::without_url)?;
    resolve_hls_playlist(&base, &media)
}

pub async fn video_stream(http: &reqwest::Client, video_id: &str, visitor_data: &str, max_height: u64) -> anyhow::Result<VideoStream> {
    video_stream_with(http, video_id, visitor_data, max_height, &VISIONOS, "visionOS").await
}

/// [`video_stream`] as iOS Producer, for live stations or Made for Kids streams visionOS refuses.
pub async fn ios_producer_video_stream(http: &reqwest::Client, video_id: &str, visitor_data: &str, max_height: u64) -> anyhow::Result<VideoStream> {
    video_stream_with(http, video_id, visitor_data, max_height, &IOS_PRODUCER, "iOS Producer").await
}

async fn video_stream_with(
    http: &reqwest::Client,
    video_id: &str,
    visitor_data: &str,
    max_height: u64,
    client: &Client,
    client_label: &str,
) -> anyhow::Result<VideoStream> {
    let resp = player_with(http, video_id, visitor_data, client).await?;
    let formats = resp["streamingData"]["adaptiveFormats"].as_array().map(Vec::as_slice).unwrap_or_default();
    if let Some(mut stream) = pick_video(formats, max_height) {
        stream.user_agent = client.ua.to_owned();
        stream.hls = resp["streamingData"]["hlsManifestUrl"].as_str().map(str::to_owned);
        return Ok(stream);
    }
    if resp["videoDetails"]["isLive"] == true
        && let Some(master_url) = resp["streamingData"]["hlsManifestUrl"].as_str()
    {
        let r = http
            .get(master_url)
            .header("User-Agent", client.ua)
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(reqwest::Error::without_url)?;
        let base = r.url().clone();
        let master = r.text().await.map_err(reqwest::Error::without_url)?;
        let (uri, width, height) = hls_video_variant_dims(&master, max_height as u32).ok_or(NoH264)?;
        let media_url = base.join(&uri)?.into();
        log::info!("{client_label}: {video_id} live HLS video {width}x{height}");
        return Ok(VideoStream {
            url: media_url,
            itag: 0,
            size: None,
            width,
            height,
            init_end: 0,
            index: (0, 0),
            user_agent: client.ua.to_owned(),
            hls: Some(master_url.to_owned()),
            made_for: None,
            live: true,
        });
    }
    Err(NoH264.into())
}

/// The video's H.264 as HLS segments, each one's start (s) and URL: what plays where
/// YouTube refuses the file's URL past its first minute or so. The variant as tall as the
/// file (`height`), whose segments are the file's fragments, or else the tallest under it.
pub async fn hls_video(http: &reqwest::Client, master_url: &str, user_agent: &str, height: u32) -> anyhow::Result<Vec<(f64, String)>> {
    let get = |url: String| async move {
        let r = http.get(url).header("User-Agent", user_agent).timeout(std::time::Duration::from_secs(8)).send().await.and_then(reqwest::Response::error_for_status).map_err(reqwest::Error::without_url)?;
        let base = r.url().clone();
        anyhow::Ok((base, r.text().await.map_err(reqwest::Error::without_url)?))
    };
    let (base, master) = get(master_url.to_owned()).await?;
    let (uri, tall) = hls_video_variant(&master, height).ok_or_else(|| anyhow::anyhow!("no H.264 video in the HLS manifest"))?;
    let (base, media) = get(base.join(&uri)?.into()).await?;
    let playlist = crate::hls::media_playlist(&base, &media)?;
    log::info!("video: HLS {tall}p, {} segments", playlist.segments.len());
    Ok(playlist.segments)
}

/// The URI and dimensions `(uri, width, height)` of the H.264 variant in an HLS master playlist
/// that's `height` tall, or else the tallest under it; of two as tall, the lower frame rate (as
/// [`pick_video`]).
fn hls_video_variant_dims(master: &str, height: u32) -> Option<(String, u32, u32)> {
    let attr = |l: &str, name: &str| {
        let v = &l[l.find(&format!("{name}="))? + name.len() + 1..];
        Some(v.split(',').next()?.trim_matches('"').to_owned())
    };
    let mut lines = master.lines().map(str::trim);
    let mut best: Option<(u32, std::cmp::Reverse<u32>, u32, u32, String)> = None;
    while let Some(l) = lines.next() {
        let Some(inf) = l.strip_prefix("#EXT-X-STREAM-INF:") else { continue };
        let Some(uri) = lines.next().filter(|u| !u.is_empty() && !u.starts_with('#')) else { continue };
        // CODECS lists the audio after a comma inside its quotes.
        let codecs = inf.find("CODECS=\"").map(|at| &inf[at + 8..]).and_then(|c| c.split('"').next()).unwrap_or_default();
        if !codecs.split(',').any(|c| c.starts_with("avc1")) {
            continue;
        }
        let Some((w, h)) = attr(inf, "RESOLUTION")
            .and_then(|r| r.split_once('x').map(|(w, h)| (w.parse::<u32>().ok(), h.parse::<u32>().ok())))
            .and_then(|(w, h)| w.zip(h))
            .filter(|&(_, h)| h <= height)
        else {
            continue;
        };
        let fps = attr(inf, "FRAME-RATE").and_then(|f| f.parse::<f64>().ok()).map_or(0, |f| f.round() as u32);
        // The file's own height first, then the tallest; of the same, the lower frame rate.
        let key = (if h == height { u32::MAX } else { h }, std::cmp::Reverse(fps));
        if best.as_ref().is_none_or(|(bh, bf, ..)| key > (*bh, *bf)) {
            best = Some((key.0, key.1, w, h, uri.to_owned()));
        }
    }
    best.map(|(_, _, w, h, uri)| (uri, w, h))
}

/// The URI of the H.264 variant in an HLS master playlist that's `height` tall, or else the
/// tallest under it; of two as tall, the lower frame rate (as [`pick_video`]). With its height.
fn hls_video_variant(master: &str, height: u32) -> Option<(String, u32)> {
    hls_video_variant_dims(master, height).map(|(uri, _, h)| (uri, h))
}

/// A client the player is asked as, with the profile yt-dlp uses for it
/// (`yt_dlp/extractor/youtube/_base.py`).
struct Client {
    name: &'static str,
    /// `X-YouTube-Client-Name`.
    id: &'static str,
    version: &'static str,
    ua: &'static str,
    model: &'static str,
    os: &'static str,
    os_version: &'static str,
}

const VISIONOS: Client = Client { name: "VISIONOS", id: "101", version: "1.02", ua: UA, model: "RealityDevice17,1", os: "visionOS", os_version: "26.5.23O471" };

/// What plays Made for Kids songs, which visionOS says aren't available (#497): direct
/// AAC files, with no PO token or cipher.
const IOS_PRODUCER: Client = Client { name: "IOS_PRODUCER", id: "92", version: "0.147.945", ua: IOS_PRODUCER_UA, model: "iPhone16,2", os: "iPhone", os_version: "18.3.2.22D82" };

async fn player(http: &reqwest::Client, video_id: &str, visitor_data: &str) -> anyhow::Result<Value> {
    player_with(http, video_id, visitor_data, &VISIONOS).await
}

async fn player_with(http: &reqwest::Client, video_id: &str, visitor_data: &str, client: &Client) -> anyhow::Result<Value> {
    let body = json!({
        "context": {"client": {
            "clientName": client.name,
            "clientVersion": client.version,
            "deviceMake": "Apple",
            "deviceModel": client.model,
            "userAgent": client.ua,
            "osName": client.os,
            "osVersion": client.os_version,
            // English: why a song can't play is matched as English text (`ui::responses`).
            "hl": ENGLISH.hl,
            "gl": ENGLISH.gl,
            "visitorData": visitor_data,
        }},
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let sent = http
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", client.ua)
        .header("X-YouTube-Client-Name", client.id)
        .header("X-YouTube-Client-Version", client.version)
        .header("X-Goog-Visitor-Id", visitor_data)
        .header("Origin", "https://www.youtube.com")
        .timeout(std::time::Duration::from_secs(8))
        .json(&body)
        .send()
        .await;
    let over = Over::of(sent.as_ref().ok().and_then(reqwest::Response::remote_addr));
    let failed = |e: reqwest::Error| {
        let e = anyhow::Error::from(Failed { over, error: e.without_url() });
        log::info!("{} player: {video_id} failed ({over}): {e:#}", client.name);
        e
    };
    let answer = sent.map_err(failed)?;
    if let Err(e) = answer.error_for_status_ref() {
        let kind = answer.headers().get("content-type").map_or("no content type", |t| content_type(t.to_str().unwrap_or_default())).to_owned();
        let said = error_page(&answer.text().await.unwrap_or_default());
        log::info!("{} player: {video_id} HTTP {} ({over}), {kind}: {said}", client.name, e.status().map_or(0, |s| s.as_u16()));
        return Err(Failed { over, error: e.without_url() }.into());
    }
    let resp: Value = answer.json().await.map_err(failed)?;

    let status = &resp["playabilityStatus"];
    if status["status"] != "OK" {
        let refused = Refused {
            status: status["status"].as_str().unwrap_or("UNPLAYABLE").to_owned(),
            reason: status["reason"].as_str().unwrap_or("no reason given").to_owned(),
            over,
        };
        log::info!("{} player: {video_id} {refused} ({over})", client.name);
        return Err(refused.into());
    }
    log::info!("{} player: {video_id} OK ({over})", client.name);
    Ok(resp)
}

/// A `Content-Type` header, for the log: its `type/subtype`, or "other" for what isn't one.
fn content_type(header: &str) -> &str {
    let kind = header.split(';').next().unwrap_or_default().trim();
    let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b));
    if kind.len() <= 40 && kind.split_once('/').is_some_and(|(a, b)| plain(a) && plain(b)) { kind } else { "other" }
}

/// An error page, for the log: how long it is, and the API's own name for the error if it
/// gives one, such as PERMISSION_DENIED. None of its text, which may repeat the request's
/// address or cookies.
fn error_page(body: &str) -> String {
    let json = serde_json::from_str::<Value>(body).unwrap_or_default();
    let status = json["error"]["status"].as_str().filter(|s| (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'));
    format!("{}{} bytes", status.map(|s| format!("{s}, ")).unwrap_or_default(), body.len())
}

/// The player's request got no answer, or an HTTP error for one. `over`: what it went over.
#[derive(Debug)]
pub struct Failed {
    pub over: Over,
    pub error: reqwest::Error,
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.error.status().is_some() { "YouTube's player answered with an error" } else { "YouTube's player didn't answer" })
    }
}

impl std::error::Error for Failed {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// The player's `playabilityStatus` when it won't play the video: `status` is
/// LOGIN_REQUIRED, UNPLAYABLE, ERROR and so on, `reason` the words it gives, `over` what
/// the answer came over.
#[derive(Debug)]
pub struct Refused {
    pub status: String,
    pub reason: String,
    pub over: Over,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.status, self.reason)
    }
}

impl std::error::Error for Refused {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_dates_are_the_day_as_written() {
        let day = crate::recap::days_from_civil(2009, 10, 24);
        assert_eq!(calendar_day("2009-10-24T23:57:33-07:00"), Some(day));
        assert_eq!(calendar_day("2009-10-24"), Some(day));
        assert!(calendar_day("2024-02-29").is_some());
        for bad in ["", "T", "2009", "2009-10", "2009-13-01", "2009-00-10", "2009-10-00", "2023-02-29", "2009-1-2", "2009-10-24-1", "2009-+1-24", "-009-10-24", "Oct 24, 2009", "4294967295-10-24"] {
            assert_eq!(calendar_day(bad), None, "{bad}");
        }

        let answer = |dates: Value| json!({"microformat": {"microformatDataRenderer": dates}});
        assert_eq!(parse_upload_date(&answer(json!({"uploadDate": "2009-10-24T23:57:33-07:00", "publishDate": "2010-01-01"}))), Some(day));
        assert_eq!(parse_upload_date(&answer(json!({"uploadDate": "soon", "publishDate": "2009-10-24"}))), Some(day));
        assert_eq!(parse_upload_date(&answer(json!({"uploadDate": 20091024}))), None);
        // A video that's gone.
        assert_eq!(parse_upload_date(&json!({})), None);
    }

    #[test]
    fn no_text_of_an_error_page_is_logged() {
        let denied = r#"{"error": {"code": 403, "message": "Your IP 203.0.113.7", "status": "PERMISSION_DENIED"}}"#;
        assert_eq!(error_page(denied), format!("PERMISSION_DENIED, {} bytes", denied.len()));
        for body in [
            "<title>Sorry 203.0.113.7</title>",
            r#"{"error": {"status": "Your IP 203.0.113.7"}}"#,
            r#"{"error": {"status": "SID=ABCDEF"}}"#,
            r#"{"error": {"status": ""}}"#,
            r#"{"error": "DENIED"}"#,
            "[1]",
            "",
        ] {
            assert_eq!(error_page(body), format!("{} bytes", body.len()));
        }
        assert_eq!(content_type("text/html; charset=utf-8"), "text/html");
        assert_eq!(content_type("application/vnd.api+json;ip=203.0.113.7"), "application/vnd.api+json");
        for header in ["", "text", "text/", "a/b/c", "SID=AbCdEf/x", "text/html 203.0.113.7", "2001:db8::17/x", &format!("text/{}", "x".repeat(40))] {
            assert_eq!(content_type(header), "other", "{header}");
        }
    }

    #[test]
    fn hls_audio_rendition_and_segments() {
        let master = "#EXTM3U\n\
            #EXT-X-MEDIA:URI=\"https://m/itag/233/index.m3u8\",TYPE=AUDIO,GROUP-ID=\"233\",NAME=\"Default\"\n\
            #EXT-X-MEDIA:URI=\"https://m/itag/234/index.m3u8\",TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Default\",DEFAULT=YES\n\
            #EXT-X-STREAM-INF:BANDWIDTH=149344,CODECS=\"avc1.4D400C,mp4a.40.2\",AUDIO=\"234\"\n\
            https://m/video.m3u8\n";
        assert_eq!(hls_audio_playlist(master, "234", None).as_deref(), Some("https://m/itag/234/index.m3u8"));
        // A track the manifest doesn't name: the group's first.
        assert_eq!(hls_audio_playlist(master, "234", Some("en.4")).as_deref(), Some("https://m/itag/234/index.m3u8"));
        assert_eq!(hls_audio_playlist(master, "140", None), None);
        let media = "#EXTM3U\n#EXT-X-TARGETDURATION:7\n#EXTINF:7.0,\nhttps://s/0\n#EXTINF:7.0,\nhttps://s/1\n#EXTINF:5.04,\nhttps://s/2\n#EXT-X-ENDLIST\n";
        assert_eq!(hls_segments(media), (vec![(0.0, "https://s/0".to_owned()), (7.0, "https://s/1".to_owned()), (14.0, "https://s/2".to_owned())], 19.04));
        // A duration that doesn't read counts as 0 s: the song still plays.
        let odd = "#EXTM3U\n#EXTINF:7.0,\nhttps://s/0\n#EXTINF:abc,\nhttps://s/1\n#EXTINF:5.0,\nhttps://s/2\n#EXT-X-ENDLIST\n";
        assert_eq!(hls_segments(odd), (vec![(0.0, "https://s/0".to_owned()), (7.0, "https://s/1".to_owned()), (7.0, "https://s/2".to_owned())], 12.0));
        let live = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:42\n#EXTINF:5.0,\nhttps://s/42\n#EXTINF:5.0,\nhttps://s/43\n";
        let parsed = hls_playlist(live);
        assert_eq!((parsed.media_sequence, parsed.target_duration_s, parsed.ended), (42, 6.0, false));
        assert_eq!(parsed.segments.len(), 2);
        assert_eq!(hls_muxed_playlist(master).as_deref(), Some("https://m/video.m3u8"));
    }

    #[test]
    fn video_is_the_tallest_h264_within_the_limit() {
        let format = |itag: u64, mime: &str, height: u64| json!({"itag": itag, "mimeType": mime, "height": height, "width": height * 16 / 9, "url": format!("u{itag}"), "contentLength": "90000", "initRange": {"start": "0", "end": "740"}, "indexRange": {"start": "741", "end": "2000"}});
        let formats = [format(137, "video/mp4; codecs=\"avc1.640028\"", 1080), format(136, "video/mp4; codecs=\"avc1.4D401F\"", 720), format(135, "video/mp4; codecs=\"avc1.4D401E\"", 480), format(247, "video/webm; codecs=\"vp9\"", 720), format(398, "video/mp4; codecs=\"av01.0.05M.08\"", 720)];
        let v = pick_video(&formats, 720).unwrap();
        assert_eq!((v.url.as_str(), v.height, v.init_end, v.index), ("u136", 720, 740, (741, 2000)));
        assert_eq!((v.itag, v.size), (136, Some(90000)));
        assert_eq!(pick_video(&formats, 480).unwrap().url, "u135");
        assert_eq!(pick_video(&formats, 100), None);
        assert_eq!(pick_video(&formats[3..], 1080), None);
        // The 30 fps one of the same height, whichever comes first.
        let at = |itag: u64, fps: u64| {
            let mut f = format(itag, "video/mp4; codecs=\"avc1.4D401F\"", 720);
            f["fps"] = json!(fps);
            f
        };
        assert_eq!(pick_video(&[at(298, 60), at(136, 30)], 720).unwrap().url, "u136");
        assert_eq!(pick_video(&[at(136, 30), at(298, 60)], 720).unwrap().url, "u136");
    }

    #[test]
    fn hls_video_is_the_files_height_in_h264() {
        // Shaped as D8VEhcPeSlc's manifest has it: H.264 then VP9, one height twice.
        let master = "#EXTM3U\n\
            #EXT-X-STREAM-INF:BANDWIDTH=248387,CODECS=\"avc1.4D400D,mp4a.40.5\",RESOLUTION=426x182,FRAME-RATE=24,AUDIO=\"233\"\n\
            https://m/182a\n\
            #EXT-X-STREAM-INF:BANDWIDTH=332946,CODECS=\"avc1.4D400D,mp4a.40.2\",RESOLUTION=426x182,FRAME-RATE=24,AUDIO=\"234\"\n\
            https://m/182b\n\
            #EXT-X-STREAM-INF:BANDWIDTH=1058465,CODECS=\"avc1.4D401E,mp4a.40.2\",RESOLUTION=854x364,FRAME-RATE=24,AUDIO=\"234\"\n\
            https://m/364\n\
            #EXT-X-STREAM-INF:BANDWIDTH=1506662,CODECS=\"avc1.4D401F,mp4a.40.2\",RESOLUTION=1280x544,FRAME-RATE=60,AUDIO=\"234\"\n\
            https://m/544-60\n\
            #EXT-X-STREAM-INF:BANDWIDTH=1506662,CODECS=\"avc1.4D401F,mp4a.40.2\",RESOLUTION=1280x544,FRAME-RATE=24,AUDIO=\"234\"\n\
            https://m/544\n\
            #EXT-X-STREAM-INF:BANDWIDTH=1304800,CODECS=\"vp09.00.31.08,mp4a.40.2\",RESOLUTION=1280x720,FRAME-RATE=24,AUDIO=\"234\"\n\
            https://m/vp9\n";
        assert_eq!(hls_video_variant(master, 544), Some(("https://m/544".to_owned(), 544)));
        assert_eq!(hls_video_variant(master, 364), Some(("https://m/364".to_owned(), 364)));
        // No variant that tall: the tallest under it, never VP9's.
        assert_eq!(hls_video_variant(master, 720), Some(("https://m/544".to_owned(), 544)));
        assert_eq!(hls_video_variant(master, 200), Some(("https://m/182a".to_owned(), 182)));
        assert_eq!(hls_video_variant(master, 100), None);
    }

    #[test]
    fn live_hls_variant_dims_and_playlist_resolution() {
        let master = "#EXTM3U\n\
            #EXT-X-MEDIA:URI=\"https://m/234/index.m3u8\",TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Default\",DEFAULT=YES\n\
            #EXT-X-STREAM-INF:BANDWIDTH=630239,CODECS=\"avc1.4D4015,mp4a.40.2\",RESOLUTION=426x240,FRAME-RATE=30,AUDIO=\"234\"\n\
            variants/240.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=1209862,CODECS=\"avc1.4D401E,mp4a.40.2\",RESOLUTION=640x360,FRAME-RATE=30,AUDIO=\"234\"\n\
            variants/360.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=2969452,CODECS=\"avc1.4D401F,mp4a.40.2\",RESOLUTION=1280x720,FRAME-RATE=30,AUDIO=\"234\"\n\
            variants/720.m3u8\n";
        assert_eq!(hls_video_variant_dims(master, 720), Some(("variants/720.m3u8".to_owned(), 1280, 720)));
        assert_eq!(hls_video_variant_dims(master, 480), Some(("variants/360.m3u8".to_owned(), 640, 360)));

        let base = reqwest::Url::parse("https://manifest.example/live/index.m3u8").unwrap();
        let media = "#EXTM3U\n\
            #EXT-X-TARGETDURATION:5\n\
            #EXT-X-MEDIA-SEQUENCE:42\n\
            #EXTINF:5.0,\n\
            seg42.ts\n\
            #EXTINF:5.0,\n\
            https://cdn.example/seg43.ts\n";
        let resolved = resolve_hls_playlist(&base, media).unwrap();
        assert_eq!(resolved.media_sequence, 42);
        assert_eq!(resolved.target_duration_s, 5.0);
        assert!(!resolved.ended);
        assert_eq!(
            resolved.segments,
            vec![
                (0.0, "https://manifest.example/live/seg42.ts".to_owned()),
                (5.0, "https://cdn.example/seg43.ts".to_owned()),
            ]
        );
    }

    #[test]
    fn a_dubbed_videos_hls_plays_its_own_track() {
        // Shaped as a dubbed video's manifest has it (0e3GPea1Tyg): the dubs first, none default.
        let master = "#EXTM3U\n\
            #EXT-X-MEDIA:URI=\"https://m/234/ar\",TYPE=AUDIO,GROUP-ID=\"234\",LANGUAGE=\"ar\",NAME=\"Arabic - dubbed\",YT-EXT-AUDIO-CONTENT-ID=\"ar.3\",DEFAULT=NO\n\
            #EXT-X-MEDIA:URI=\"https://m/234/en\",TYPE=AUDIO,GROUP-ID=\"234\",LANGUAGE=\"en-US\",NAME=\"American English - original\",YT-EXT-AUDIO-CONTENT-ID=\"en-US.4\",DEFAULT=NO\n";
        assert_eq!(hls_audio_playlist(master, "234", Some("en-US.4")).as_deref(), Some("https://m/234/en"));
        assert_eq!(hls_audio_playlist(master, "234", None).as_deref(), Some("https://m/234/ar"));
        // One without a URI, first: skipped.
        let uriless = format!("#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Muxed\"\n{master}");
        assert_eq!(hls_audio_playlist(&uriless, "234", None).as_deref(), Some("https://m/234/ar"));
    }

    #[test]
    fn a_dubbed_video_plays_its_original_track() {
        // xtags as YouTube sends them for 0e3GPea1Tyg: acont=dubbed:lang=ar, acont=original:lang=en-US.
        let (dub, original) = ("Cg8KBWFjb250EgZkdWJiZWQKCgoEbGFuZxICYXI", "ChEKBWFjb250EghvcmlnaW5hbAoNCgRsYW5nEgVlbi1VUw");
        assert!(is_original(original) && !is_original(dub) && !is_original("not base64!"));
        let f = |itag: u64, xtags: Option<&str>, id: &str, default: bool| {
            let mut f = json!({"itag": itag, "url": format!("https://a/{itag}/{id}"), "audioTrack": {"id": id, "audioIsDefault": default}});
            if let Some(x) = xtags {
                f["xtags"] = json!(x);
            }
            f
        };
        let dubbed = [f(140, Some(dub), "ar.3", false), f(140, Some(original), "en-US.4", true), f(251, Some(dub), "ar.3", true), f(251, Some(original), "en-US.4", false)];
        assert_eq!(audio_format(&dubbed, 140).unwrap()["url"], "https://a/140/en-US.4");
        // The original even where a dub is marked default.
        assert_eq!(audio_format(&dubbed, 251).unwrap()["url"], "https://a/251/en-US.4");
        // Without xtags, the default track.
        let untagged = [f(140, None, "ar.3", false), f(140, None, "en.4", true)];
        assert_eq!(audio_format(&untagged, 140).unwrap()["url"], "https://a/140/en.4");
        // A song with one track: its only format, as before.
        let song = [json!({"itag": 140, "url": "https://a/140"})];
        assert_eq!(audio_format(&song, 140).unwrap()["url"], "https://a/140");
        assert_eq!(audio_format(&song, 251), None);
    }

    #[test]
    fn pick_audio_prefers_opus_then_aac() {
        let resp = json!({
            "streamingData": {
                "adaptiveFormats": [
                    {"itag": 139, "url": "https://a/139", "contentLength": "1126625", "approxDurationMs": "182000"},
                    {"itag": 251, "url": "https://a/251", "contentLength": "2200000", "approxDurationMs": "182000"}
                ]
            }
        });
        let opus = pick_audio(&resp, "seTbuUPzwFw", Want::Play, "visionOS").unwrap();
        assert_eq!((opus.url.as_str(), opus.size, opus.opus), ("https://a/251", 2_200_000, true));
        let aac = pick_audio(&resp, "seTbuUPzwFw", Want::Aac, "iOS Producer").unwrap();
        assert_eq!((aac.url.as_str(), aac.size, aac.opus), ("https://a/139", 1_126_625, false));
    }
}
