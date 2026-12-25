//! Signed-in `/player` call as YouTube's TV app, for accounts without Premium: YouTube
//! answers it where it asks the visionOS client to sign in, its stream URLs need no PO
//! token, and it takes a fraction of a second where yt-dlp takes several.
//!
//! The URLs carry the challenges [`crate::jsc`] solves, with the TV clients' own player
//! script. Without Premium they come with the ads the TV app would play first, and
//! googlevideo refuses them (403) until those would be over: `Found::available_at`.
//! Mirrors yt-dlp's `tv_downgraded` and `tv_samsung` clients; update together if YouTube
//! changes them.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::innertube::{Refused, Stream, Want};
use crate::jsc::{Player, Solver};
use crate::locale::ENGLISH;
use crate::webmusic::{self, Session};

const ORIGIN: &str = "https://www.youtube.com";
const VERSION: &str = "5.20260707";

/// A TV the request is made as.
struct Tv {
    name: &'static str,
    user_agent: &'static str,
    device: &'static [(&'static str, &'static str)],
}

/// Asked in turn: the second when the first is answered with nothing to play.
const TVS: [Tv; 2] = [
    Tv { name: "Cobalt", user_agent: "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/Version", device: &[] },
    Tv {
        name: "Samsung",
        user_agent: "Mozilla/5.0 (SMART-TV; Linux; Tizen 2.4.0) AppleWebKit/538.1 (KHTML, like Gecko) Version/2.4.0 TV Safari/538.1",
        device: &[("deviceMake", "Samsung"), ("deviceModel", "UKS9800"), ("osName", "Tizen"), ("osVersion", "2.4.0")],
    },
];

pub struct Found {
    pub stream: Stream,
    /// The one its URL was made for.
    pub user_agent: &'static str,
    /// When the stream may be fetched (Unix time, s), after the ads before the song.
    pub available_at: Option<f64>,
}

/// The audio of `video_id` for `want`. `player`: the TV script's (`Script::Tv`).
pub async fn audio_stream(http: &reqwest::Client, session: &Session, visitor: &str, solver: &Solver, player: &Player, video_id: &str, want: Want) -> anyhow::Result<Found> {
    let mut last = None;
    for tv in &TVS {
        let t = Instant::now();
        let resp = ask(http, session, visitor, tv, video_id, player.sts).await?;
        let asked = t.elapsed();
        let ads = ads(&resp);
        let available_at = (ads > 0.0).then(|| SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64().ceil() + ads);
        let format = match playable(&resp, want) {
            Ok(f) => f,
            Err(e) => {
                log::info!("TV ({}): {video_id}: {e:#} (asked in {} ms)", tv.name, asked.as_millis());
                last = Some(e);
                continue;
            }
        };
        let t = Instant::now();
        let stream = webmusic::solved(solver, player, &resp, &format).await?;
        log::info!("TV ({}): {video_id} itag {} ({} kbps), asked in {} ms, solved in {} ms, {ads:.1} s of ads first", tv.name, stream.itag, stream.bitrate.unwrap_or(0) / 1000, asked.as_millis(), t.elapsed().as_millis());
        return Ok(Found { stream, user_agent: tv.user_agent, available_at });
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("no TV to ask")))
}

async fn ask(http: &reqwest::Client, session: &Session, visitor: &str, tv: &Tv, video_id: &str, sts: u32) -> anyhow::Result<Value> {
    let req = http
        .post(format!("{ORIGIN}/youtubei/v1/player?prettyPrint=false"))
        .header("User-Agent", tv.user_agent)
        .header("X-YouTube-Client-Name", "7")
        .header("X-YouTube-Client-Version", VERSION)
        .header("X-Goog-Visitor-Id", visitor)
        .header("Origin", ORIGIN)
        .header("X-Origin", ORIGIN);
    // (The caller has the time limit: solving counts too.)
    let resp = session.sign(req, ORIGIN)?.json(&body(tv, visitor, video_id, sts)).send().await?;
    session.note_replaced(resp.headers());
    Ok(resp.error_for_status()?.json().await?)
}

/// `sts`: the TV script's signature timestamp. With the web script's, the first TV is told
/// "The page needs to be reloaded", and the second's URLs don't open.
fn body(tv: &Tv, visitor: &str, video_id: &str, sts: u32) -> Value {
    let mut client = json!({"clientName": "TVHTML5", "clientVersion": VERSION, "userAgent": tv.user_agent, "hl": ENGLISH.hl, "gl": ENGLISH.gl, "visitorData": visitor});
    for (k, v) in tv.device {
        client[*k] = json!(v);
    }
    json!({
        "context": {"client": client},
        "videoId": video_id,
        "playbackContext": {"contentPlaybackContext": {"html5Preference": "HTML5_PREF_WANTS", "signatureTimestamp": sts}},
        "contentCheckOk": true,
        "racyCheckOk": true,
    })
}

/// The format to play from an answer, if there's one with a URL and without DRM.
fn playable(resp: &Value, want: Want) -> anyhow::Result<Value> {
    let status = &resp["playabilityStatus"];
    if status["status"] != "OK" {
        return Err(Refused {
            status: status["status"].as_str().unwrap_or("UNPLAYABLE").to_owned(),
            reason: status["reason"].as_str().unwrap_or("no reason given").to_owned(),
            over: crate::proxy::Over::Unknown,
        }
        .into());
    }
    let sd = &resp["streamingData"];
    let formats = sd["adaptiveFormats"].as_array().map(Vec::as_slice).unwrap_or_default();
    anyhow::ensure!(webmusic::pick_format(formats, want).is_some(), "no audio in the answer");
    let open: Vec<Value> = formats.iter().filter(|f| f["drmFamilies"].is_null()).cloned().collect();
    anyhow::ensure!(webmusic::pick_format(&open, want).is_some(), "only audio with DRM");
    let with_url: Vec<Value> = open.into_iter().filter(|f| f["url"].is_string() || f["signatureCipher"].is_string()).collect();
    webmusic::pick_format(&with_url, want).cloned().ok_or_else(|| anyhow::anyhow!("audio without URLs{}", if sd["serverAbrStreamingUrl"].is_string() { " (SABR only)" } else { "" }))
}

/// How long the ads before the song run (s), until they can be skipped where they can.
fn ads(resp: &Value) -> f64 {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut ads = Vec::new();
    for p in list(&resp["adPlacements"]) {
        let p = &p["adPlacementRenderer"];
        if p["config"]["adPlacementConfig"]["kind"] == "AD_PLACEMENT_KIND_START" {
            ads.push(p["renderer"]["instreamVideoAdRenderer"].clone());
        }
    }
    for s in list(&resp["adSlots"]) {
        let s = &s["adSlotRenderer"];
        if s["adSlotMetadata"]["triggerEvent"] == "SLOT_TRIGGER_EVENT_BEFORE_CONTENT" {
            let shown = &s["fulfillmentContent"]["fulfilledLayout"]["playerBytesAdLayoutRenderer"]["renderingContent"];
            ads.push(shown["instreamVideoAdRenderer"].clone());
            for l in list(&shown["playerBytesSequentialLayoutRenderer"]["sequentialLayouts"]) {
                ads.push(l["playerBytesAdLayoutRenderer"]["renderingContent"]["instreamVideoAdRenderer"].clone());
            }
        }
    }
    ads.iter()
        .filter_map(|ad| {
            if let Some(ms) = ad["skipOffsetMilliseconds"].as_f64() {
                return Some(ms / 1000.0);
            }
            let vars = reqwest::Url::parse(&format!("http://x/?{}", ad["playerVars"].as_str()?)).ok()?;
            vars.query_pairs().find(|(k, _)| k == "length_seconds")?.1.parse::<f64>().ok()
        })
        .filter(|s| s.is_finite() && *s > 0.0)
        .fold(0.0, |all, s| all + s)
}

/// Whether googlevideo gives the file at `url` to its end: its last byte is asked for. Some
/// clients' files are refused past the first MiB, which would otherwise show only once the
/// song plays. No answer at all isn't a no: the download has its own retries.
pub async fn opens(http: &reqwest::Client, url: &str, user_agent: &str, size: u64) -> anyhow::Result<()> {
    let last = size.saturating_sub(1);
    let get = http.get(url).header("User-Agent", user_agent).header(reqwest::header::RANGE, format!("bytes={last}-{last}")).timeout(Duration::from_secs(3));
    match get.send().await {
        Ok(r) if !r.status().is_success() => Err(FileRefused(r.status().as_u16()).into()),
        _ => Ok(()),
    }
}

/// A fresh URL that doesn't open, and the HTTP status it's answered with.
#[derive(Debug)]
struct FileRefused(u16);

impl std::fmt::Display for FileRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "its file is refused (HTTP {})", self.0)
    }
}

impl std::error::Error for FileRefused {}

/// No stream within the time a song waits for one.
#[derive(Debug)]
pub struct TimedOut(pub Duration);

impl std::fmt::Display for TimedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no stream within {} s", self.0.as_secs())
    }
}

impl std::error::Error for TimedOut {}

/// Whether YouTube answers here at all: if not, a `TimedOut` was the network's.
pub async fn online(http: &reqwest::Client) -> bool {
    answers(http, &format!("{ORIGIN}/generate_204"), Duration::from_secs(3)).await
}

async fn answers(http: &reqwest::Client, url: &str, limit: Duration) -> bool {
    http.get(url).timeout(limit).send().await.is_ok()
}

/// Whether `e` says YouTube turns the TV player itself away here: a fresh URL that doesn't
/// open (after a wait for its ads), the bot check, the account not taken, or the request
/// refused. Any other failure is the song's own (UNPLAYABLE, private, age-restricted) or
/// the network's; a `TimedOut` may be either's (`online`).
pub fn turned_away(e: &anyhow::Error) -> bool {
    if e.is::<FileRefused>() {
        return true;
    }
    if let Some(r) = e.downcast_ref::<Refused>() {
        let reason = r.reason.to_ascii_lowercase();
        return r.status == "LOGIN_REQUIRED" && (reason.contains("not a bot") || reason.starts_with("please sign in"));
    }
    e.downcast_ref::<reqwest::Error>().and_then(reqwest::Error::status).is_some_and(|s| matches!(s.as_u16(), 401 | 403 | 429))
}

/// How many songs in a row the TV player is turned away on (`turned_away`), or times out
/// on, before it's left out for `REST`.
const REFUSALS: u32 = 3;

/// How long it's left out then: failing for this account or network altogether, every
/// song would wait for it, ads and all, before yt-dlp.
const REST: Duration = Duration::from_secs(10 * 60);

/// How the TV player has done lately, for every song together.
#[derive(Default)]
pub struct Record {
    refusals: u32,
    rests_from: Option<Instant>,
}

impl Record {
    /// It gave a song asked for at `asked`. One from before a rest, or a playing stream's
    /// fresh URL during it, doesn't end that.
    pub fn worked(&mut self, asked: Instant) {
        if self.rests_from.is_none_or(|at| asked.saturating_duration_since(at) >= REST) {
            *self = Self::default();
        }
    }

    /// It was turned away, or timed out. `cut_off`: its stream was as it played, on a fresh URL too,
    /// which counts as `REFUSALS` do.
    pub fn refused(&mut self, cut_off: bool, now: Instant) {
        self.refusals = if cut_off { REFUSALS } else { self.refusals + 1 };
        if self.refusals >= REFUSALS {
            self.rests_from = Some(now);
        }
    }

    /// After a rest it gets one song to do better with.
    pub fn resting(&self, now: Instant) -> bool {
        self.rests_from.is_some_and(|at| now.duration_since(at) < REST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tv_is_asked_for_with_its_scripts_timestamp() {
        let b = body(&TVS[0], "visitor", "M77cW_SUPm4", 20802001);
        assert_eq!(b["videoId"], "M77cW_SUPm4");
        assert_eq!(b["playbackContext"]["contentPlaybackContext"]["signatureTimestamp"], 20802001);
        assert_eq!((b["context"]["client"]["clientName"].as_str(), b["context"]["client"]["deviceMake"].as_str()), (Some("TVHTML5"), None));
        assert_eq!(body(&TVS[1], "visitor", "M77cW_SUPm4", 1)["context"]["client"]["deviceMake"], "Samsung");
    }

    #[test]
    fn only_a_format_with_a_url_and_no_drm_is_taken() {
        let ok = |formats: Value| json!({"playabilityStatus": {"status": "OK"}, "streamingData": {"adaptiveFormats": formats, "serverAbrStreamingUrl": "https://a/"}});
        let why = |resp: &Value| playable(resp, Want::Play).unwrap_err().to_string();
        let both = ok(json!([{"itag": 140, "url": "https://a/140"}, {"itag": 251, "signatureCipher": "s=1"}]));
        assert_eq!(playable(&both, Want::Play).unwrap()["itag"], 251);
        assert_eq!(playable(&both, Want::Aac).unwrap()["itag"], 140);
        // The better one can't be fetched: the other.
        assert_eq!(playable(&ok(json!([{"itag": 140, "url": "https://a/140"}, {"itag": 251}])), Want::Play).unwrap()["itag"], 140);
        assert_eq!(playable(&ok(json!([{"itag": 140, "url": "https://a/140"}, {"itag": 251, "url": "https://a/251", "drmFamilies": ["WIDEVINE"]}])), Want::Play).unwrap()["itag"], 140);
        assert!(why(&ok(json!([{"itag": 251}]))).contains("SABR only"));
        assert!(why(&ok(json!([{"itag": 251, "url": "https://a/", "drmFamilies": ["WIDEVINE"]}]))).contains("DRM"));
        assert!(why(&ok(json!([]))).contains("no audio"));
        let refused = json!({"playabilityStatus": {"status": "UNPLAYABLE", "reason": "The page needs to be reloaded."}});
        assert!(playable(&refused, Want::Play).unwrap_err().is::<Refused>());
    }

    #[test]
    fn the_wait_is_for_the_ads_before_the_song() {
        let ad = |v: Value| json!({"instreamVideoAdRenderer": v});
        let placed = |kind: &str, v: Value| json!({"adPlacementRenderer": {"config": {"adPlacementConfig": {"kind": kind}}, "renderer": ad(v)}});
        let slot = |when: &str, shown: Value| json!({"adSlotRenderer": {"adSlotMetadata": {"triggerEvent": when}, "fulfillmentContent": {"fulfilledLayout": {"playerBytesAdLayoutRenderer": {"renderingContent": shown}}}}});
        assert_eq!(ads(&json!({})), 0.0);
        // One that can be skipped after 5 s, one of 6 s that can't; not one midway.
        let resp = json!({"adPlacements": [
            placed("AD_PLACEMENT_KIND_START", json!({"skipOffsetMilliseconds": 5000, "playerVars": "length_seconds=30"})),
            placed("AD_PLACEMENT_KIND_START", json!({"playerVars": "a=b&length_seconds=6"})),
            placed("AD_PLACEMENT_KIND_MILLISECONDS", json!({"skipOffsetMilliseconds": 5000})),
        ]});
        assert_eq!(ads(&resp), 11.0);
        let two = json!({"playerBytesSequentialLayoutRenderer": {"sequentialLayouts": [
            {"playerBytesAdLayoutRenderer": {"renderingContent": ad(json!({"playerVars": "length_seconds=15"}))}},
            {"playerBytesAdLayoutRenderer": {"renderingContent": ad(json!({"skipOffsetMilliseconds": 5500}))}},
        ]}});
        let resp = json!({"adSlots": [
            slot("SLOT_TRIGGER_EVENT_BEFORE_CONTENT", two),
            slot("SLOT_TRIGGER_EVENT_BEFORE_CONTENT", ad(json!({"skipOffsetMilliseconds": 1000}))),
            slot("SLOT_TRIGGER_EVENT_PLAYER_BYTES", ad(json!({"skipOffsetMilliseconds": 9000}))),
        ]});
        assert_eq!(ads(&resp), 21.5);
    }

    #[test]
    fn it_rests_after_a_few_refusals_in_a_row_or_a_stream_cut_off() {
        let (mut r, t) = (Record::default(), Instant::now());
        r.refused(false, t);
        r.refused(false, t);
        assert!(!r.resting(t));
        r.worked(t);
        r.refused(false, t);
        r.refused(false, t);
        assert!(!r.resting(t));
        r.refused(false, t);
        assert!(r.resting(t) && r.resting(t + REST - Duration::from_secs(1)));
        // One song after the rest, and it rests again should that be refused.
        assert!(!r.resting(t + REST));
        r.refused(false, t + REST);
        assert!(r.resting(t + REST));
        let mut r = Record::default();
        r.refused(true, t);
        assert!(r.resting(t));
    }

    #[test]
    fn only_a_song_asked_for_after_a_rest_ends_it() {
        let (mut r, t) = (Record::default(), Instant::now());
        let rest = t + Duration::from_secs(10);
        r.refused(true, rest);
        // Asked before it, and during it (a playing stream's fresh URL).
        r.worked(t);
        r.worked(rest + Duration::from_secs(5));
        assert!(r.resting(rest + Duration::from_secs(5)));
        r.worked(rest + REST);
        // For good: it takes as many refusals as at first.
        r.refused(false, rest + REST);
        assert!(!r.resting(rest + REST));
    }

    #[test]
    fn a_songs_own_failure_or_the_networks_isnt_the_players() {
        let said = |status: &str, reason: &str| anyhow::Error::from(Refused { status: status.into(), reason: reason.into(), over: crate::proxy::Over::Unknown });
        for its in [said("LOGIN_REQUIRED", "Sign in to confirm you’re not a bot"), said("LOGIN_REQUIRED", "Please sign in"), FileRefused(403).into(), FileRefused(404).into(), FileRefused(503).into()] {
            assert!(turned_away(&its), "{its}");
        }
        for not_its in [
            said("LOGIN_REQUIRED", "Sign in to confirm your age"),
            said("LOGIN_REQUIRED", "This is a private video. Please sign in to verify that you may see it."),
            said("UNPLAYABLE", "This video is not available"),
            said("ERROR", "This video is unavailable"),
            TimedOut(Duration::from_secs(5)).into(),
            anyhow::anyhow!("only audio with DRM"),
        ] {
            assert!(!turned_away(&not_its), "{not_its}");
        }
    }

    /// A server that answers, one that takes the request and doesn't, and none at all.
    #[tokio::test]
    async fn a_timeout_is_the_networks_when_youtube_doesnt_answer() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let limit = Duration::from_millis(500);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        assert!(!answers(&http, &url, limit).await);
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let _ = socket.read(&mut [0; 1024]).await;
                let _ = socket.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n").await;
            }
        });
        assert!(answers(&http, &url, Duration::from_secs(5)).await);
        server.abort();
        let _ = server.await;
        assert!(!answers(&http, &url, limit).await);
    }
}
