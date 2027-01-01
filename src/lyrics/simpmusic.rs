//! SimpMusic Lyrics provider.
//!
//! Reads by YouTube video ID first, then falls back to a strict title/artist/duration
//! match for search results. Requests use the provider's required User-Agent and no
//! application credentials.

use super::{Line, Lyrics, Part, Provider, Query, Sync, parse_lrc, parse_plain, usable};
use anyhow::Context;
use reqwest::{Client, StatusCode, header};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use unicode_normalization::UnicodeNormalization;

const API: &str = "https://api-lyrics.simpmusic.org";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
const FETCH_DEADLINE: Duration = Duration::from_secs(5);
const UNAVAILABLE_RETRY: Duration = Duration::from_secs(2 * 60);
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_RICH_LINES: usize = 4096;
const MAX_RICH_WORDS: usize = 65_536;
const MAX_TIMESTAMP_MS: i32 = 24 * 60 * 60 * 1000;

#[derive(Debug)]
struct StatusFailure(StatusCode);

impl std::fmt::Display for StatusFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SimpMusic returned HTTP {}", self.0)
    }
}

impl std::error::Error for StatusFailure {}

#[derive(Debug)]
struct BackoffActive;

impl std::fmt::Display for BackoffActive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SimpMusic temporarily unavailable (backoff active)")
    }
}

impl std::error::Error for BackoffActive {}

pub(super) fn unavailable_status(error: &anyhow::Error) -> Option<StatusCode> {
    error
        .downcast_ref::<StatusFailure>()
        .map(|failure| failure.0)
}

/// Any failed request leaves the provider's result unknown, so a partial set cannot be
/// cached as a complete answer.
pub(super) fn invalidates_cache(_error: &anyhow::Error) -> bool {
    true
}

fn retry_until(status: StatusCode, now: Instant) -> Option<Instant> {
    matches!(
        status,
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    )
    .then(|| now + UNAVAILABLE_RETRY)
}

fn backoff_active(until: Option<Instant>, now: Instant) -> bool {
    until.is_some_and(|until| until > now)
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Response {
    #[serde(alias = "plainLyrics")]
    plain_lyric: Option<String>,
    synced_lyrics: Option<String>,
    rich_sync_lyrics: Option<String>,
    #[serde(alias = "songTitle")]
    title: Option<String>,
    #[serde(alias = "artistName")]
    artist: Option<Value>,
    #[serde(alias = "durationSeconds")]
    #[serde(alias = "duration")]
    duration_seconds: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct RichLine {
    ts: f64,
    te: f64,
    l: Option<Vec<RichWord>>,
    x: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RichWord {
    c: String,
    o: f64,
}

fn records(value: Value) -> Vec<Response> {
    match value {
        Value::Array(values) => values
            .into_iter()
            .filter_map(|value| serde_json::from_value(value).ok())
            .collect(),
        Value::Object(mut object) if object.get("data").is_some_and(Value::is_array) => {
            records(object.remove("data").unwrap())
        }
        Value::Object(mut object) if object.get("data").is_some_and(Value::is_object) => {
            records(object.remove("data").unwrap())
        }
        Value::Object(mut object) if object.get("lyrics").is_some_and(Value::is_object) => {
            records(object.remove("lyrics").unwrap())
        }
        value => serde_json::from_value(value).ok().into_iter().collect(),
    }
}

pub(super) async fn fetch_with_backoff(
    http: &Client,
    q: &Query<'_>,
    unavailable: &Mutex<Option<Instant>>,
    now: Instant,
) -> anyhow::Result<Vec<Lyrics>> {
    let base = std::env::var("YTM_SIMPMUSIC_API").unwrap_or_else(|_| API.to_owned());
    fetch_backoff_at(
        http,
        q,
        &base,
        unavailable,
        now,
        REQUEST_TIMEOUT,
        FETCH_DEADLINE,
    )
    .await
}

async fn fetch_backoff_at(
    http: &Client,
    q: &Query<'_>,
    base: &str,
    unavailable: &Mutex<Option<Instant>>,
    now: Instant,
    request_timeout: Duration,
    overall_timeout: Duration,
) -> anyhow::Result<Vec<Lyrics>> {
    if backoff_active(*unavailable.lock().unwrap(), now) {
        return Err(anyhow::Error::new(BackoffActive));
    }
    let result = tokio::time::timeout(overall_timeout, fetch_at(http, q, base, request_timeout))
        .await
        .context("SimpMusic fetch exceeded its overall deadline")?;
    if let Err(error) = &result
        && let Some(status) = unavailable_status(error)
        && let Some(until) = retry_until(status, now)
    {
        *unavailable.lock().unwrap() = Some(until);
    }
    result
}

async fn fetch_at(
    http: &Client,
    q: &Query<'_>,
    base: &str,
    timeout: Duration,
) -> anyhow::Result<Vec<Lyrics>> {
    let base = base.trim_end_matches('/');
    if !q.video_id.is_empty()
        && let Some(value) = get(
            http,
            format!("{base}/v1/{}", urlencoding(q.video_id)),
            timeout,
        )
        .await?
        && let Some(results) = records(value)
            .into_iter()
            .map(|record| map(&record, q.duration))
            .find(|results| !results.is_empty())
    {
        return Ok(results);
    }

    let query = format!("{} {}", q.bare_song, q.main_artist)
        .trim()
        .to_owned();
    if query.is_empty() {
        return Ok(vec![]);
    }
    let Some(value) = get(
        http,
        format!("{base}/v1/search?q={}", urlencoding(&query)),
        timeout,
    )
    .await?
    else {
        return Ok(vec![]);
    };
    let found = records(value)
        .into_iter()
        .filter(|record| matches_query(record, q))
        .map(|record| map(&record, q.duration))
        .find(|results| !results.is_empty())
        .unwrap_or_default();
    Ok(found)
}

async fn get(http: &Client, url: String, timeout: Duration) -> anyhow::Result<Option<Value>> {
    let mut response = http
        .get(url)
        .header(header::USER_AGENT, super::SIMPMUSIC_USER_AGENT)
        .header(header::ACCEPT, "application/json")
        .timeout(timeout)
        .send()
        .await?;
    match response.status() {
        StatusCode::NOT_FOUND => Ok(None),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            Err(anyhow::Error::new(StatusFailure(response.status())))
        }
        status if !status.is_success() => Err(anyhow::Error::new(StatusFailure(status))),
        _ => {
            if response
                .content_length()
                .is_some_and(|size| size > MAX_RESPONSE_BYTES as u64)
            {
                anyhow::bail!("SimpMusic response exceeds 1 MB");
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .context("reading SimpMusic response")?
            {
                if bytes
                    .len()
                    .checked_add(chunk.len())
                    .is_none_or(|size| size > MAX_RESPONSE_BYTES)
                {
                    anyhow::bail!("SimpMusic response exceeds 1 MB");
                }
                bytes.extend_from_slice(&chunk);
            }
            Ok(Some(
                serde_json::from_slice(&bytes).context("invalid SimpMusic JSON")?,
            ))
        }
    }
}

fn map(record: &Response, query_duration: Option<u32>) -> Vec<Lyrics> {
    let mut found = Vec::new();
    if let Some(rich) = record.rich_sync_lyrics.as_deref()
        && let Some((lines, sync)) = rich_lines(
            rich,
            record
                .duration_seconds
                .filter(|duration| duration.is_finite() && *duration > 0.0)
                .or_else(|| query_duration.map(f64::from)),
        )
    {
        let lyrics = Lyrics {
            lines,
            sync,
            provider: Provider::SimpMusicRichSynced,
            language: None,
            songwriters: vec![],
            unison: None,
        };
        if usable(&lyrics) {
            found.push(lyrics);
        }
    }
    if let Some(synced) = record.synced_lyrics.as_deref()
        && !synced.trim().is_empty()
    {
        let lines = parse_lrc(synced, 0);
        let lyrics = Lyrics {
            lines,
            sync: Sync::Line,
            provider: Provider::SimpMusicSynced,
            language: None,
            songwriters: vec![],
            unison: None,
        };
        if usable(&lyrics) {
            found.push(lyrics);
        }
    }
    if let Some(plain) = record.plain_lyric.as_deref()
        && !plain.trim().is_empty()
    {
        let lines = parse_plain(plain)
            .into_iter()
            .filter(|line| !line.text.trim().is_empty())
            .collect::<Vec<_>>();
        let lyrics = Lyrics {
            lines,
            sync: Sync::None,
            provider: Provider::SimpMusicPlain,
            language: None,
            songwriters: vec![],
            unison: None,
        };
        if usable(&lyrics) {
            found.push(lyrics);
        }
    }
    found
}

fn rich_lines(value: &str, duration_seconds: Option<f64>) -> Option<(Vec<Line>, Sync)> {
    if value.len() > MAX_RESPONSE_BYTES {
        return None;
    }
    let raw_lines = serde_json::from_str::<Vec<RichLine>>(value).ok()?;
    if raw_lines.is_empty() || raw_lines.len() > MAX_RICH_LINES {
        return None;
    }

    let mut lines = Vec::with_capacity(raw_lines.len());
    let mut previous_line_start = None;
    let mut words = 0usize;
    let mut word_timed = false;
    for raw in raw_lines {
        let line_start = timestamp_ms(raw.ts, duration_seconds)?;
        let line_end = timestamp_ms(raw.te, duration_seconds)?;
        if line_end <= line_start || previous_line_start.is_some_and(|previous| line_start < previous) {
            return None;
        }
        previous_line_start = Some(line_start);
        let raw_words = raw.l.unwrap_or_default();
        words = words.checked_add(raw_words.len())?;
        if words > MAX_RICH_WORDS {
            return None;
        }
        let entries = raw_words
            .into_iter()
            .filter(|word| !word.c.trim().is_empty())
            .map(|word| Some((word_start(line_start, line_end, timestamp_ms(word.o, duration_seconds)?)?, word.c)))
            .collect::<Option<Vec<_>>>()?;
        if entries.windows(2).any(|pair| pair[1].0 < pair[0].0) {
            return None;
        }
        let mut line = Line {
            start: line_start,
            dur: line_end.checked_sub(line_start)?,
            text: raw.x.filter(|text| !text.trim().is_empty()).unwrap_or_default(),
            parts: vec![],
            agent: None,
            instrumental: false,
            translations: vec![],
            romanization: None,
            timed_roman: vec![],
            section: None,
        };
        if line.text.is_empty() {
            line.text = entries.iter().map(|(_, text)| text.trim()).collect::<Vec<_>>().join(" ");
        }
        for (index, (start, text)) in entries.iter().enumerate() {
            if *start < line_start || *start > line_end {
                return None;
            }
            let end = entries
                .get(index + 1)
                .map(|(next, _)| *next)
                .unwrap_or(line_end)
                .min(line_end);
            line.parts.push(Part {
                start: *start - line_start,
                dur: end.checked_sub(*start)?,
                text: text.trim().to_owned(),
                bg: false,
            });
        }
        word_timed |= !line.parts.is_empty();
        lines.push(line);
    }
    Some((lines, if word_timed { Sync::Word } else { Sync::Line }))
}

fn timestamp_ms(value: f64, duration_seconds: Option<f64>) -> Option<i32> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let milliseconds = if value > 1_000.0 || duration_seconds.is_some_and(|duration| value > duration) {
        value
    } else {
        value * 1_000.0
    };
    if milliseconds > f64::from(MAX_TIMESTAMP_MS) {
        return None;
    }
    Some(milliseconds.round() as i32)
}

fn word_start(line_start: i32, line_end: i32, offset: i32) -> Option<i32> {
    let lower = line_start.saturating_sub(1000);
    let upper = line_end.saturating_add(1000);
    let absolute = if (lower..=upper).contains(&offset) {
        offset
    } else {
        line_start.checked_add(offset)?
    };
    Some(absolute.clamp(line_start, line_end))
}

fn normalize(value: &str) -> String {
    value
        .nfkd()
        .filter(|character| !unicode_normalization::char::is_combining_mark(*character))
        .flat_map(char::to_lowercase)
        .filter(|character| character.is_alphanumeric())
        .collect()
}

fn matches_query(record: &Response, q: &Query<'_>) -> bool {
    let (Some(title), Some(artist)) = (&record.title, &record.artist) else {
        return false;
    };
    let artist = artist
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            artist.as_array().map(|artists| {
                artists
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        })
        .unwrap_or_default();
    let title_key = normalize(title);
    let query_title_key = normalize(q.bare_song);
    let artist_key = normalize(&artist);
    let query_artist_key = normalize(q.main_artist);
    if title_key.is_empty()
        || query_title_key.is_empty()
        || artist_key.is_empty()
        || query_artist_key.is_empty()
    {
        return false;
    }
    let duration_ok = record
        .duration_seconds
        .zip(q.duration)
        .is_none_or(|(seconds, duration)| {
            seconds.is_finite() && seconds >= 0.0 && (seconds - f64::from(duration)).abs() <= 5.0
        });
    title_key == query_title_key && artist_key == query_artist_key && duration_ok
}

fn urlencoding(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MULTI_FORMAT_RESPONSE: &str = r#"{
        "data": [{
            "songTitle": "Never Gonna Give You Up",
            "artistName": "Rick Astley",
            "durationSeconds": 213,
            "plainLyric": "Never gonna give you up\nNever gonna let you down",
            "syncedLyrics": "[00:01.00]Never gonna give you up\n[00:04.25]Never gonna let you down",
            "richSyncLyrics": "[{\"ts\":1,\"te\":2.7,\"x\":\"Never gonna give you up\",\"l\":[{\"c\":\"Never\",\"o\":1},{\"c\":\"gonna give you up\",\"o\":1.4}]},{\"ts\":4.25,\"te\":6,\"x\":\"Never gonna let you down\",\"l\":[{\"c\":\"Never\",\"o\":4.25},{\"c\":\"gonna let you down\",\"o\":4.55}]}]"
        }]
    }"#;

    async fn mock_api(
        responses: Vec<(u16, &'static str)>,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for (status, body) in responses {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = vec![0; 4096];
                let size = socket.read(&mut bytes).await.unwrap();
                requests.push(String::from_utf8_lossy(&bytes[..size]).into_owned());
                let reason = if status == 404 { "Not Found" } else { "OK" };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        (format!("http://{address}"), server)
    }

    fn query() -> Query<'static> {
        Query {
            video_id: "video",
            song: "Song",
            artist: "Artist",
            album: None,
            duration: Some(180),
            bare_song: "Song",
            main_artist: "Artist",
        }
    }

    #[test]
    fn response_fixture_preserves_all_formats_and_timing() {
        let value: Value = serde_json::from_str(MULTI_FORMAT_RESPONSE).unwrap();
        let found = records(value);
        assert_eq!(found.len(), 1);
        let mapped = map(&found[0], Some(213));
        assert_eq!(
            mapped.iter().map(|lyrics| lyrics.provider).collect::<Vec<_>>(),
            [
                Provider::SimpMusicRichSynced,
                Provider::SimpMusicSynced,
                Provider::SimpMusicPlain,
            ]
        );

        let rich = &mapped[0];
        assert_eq!(rich.sync, Sync::Word);
        assert_eq!(rich.sync_kind(), super::super::SyncKind::Word);
        assert_eq!(rich.display_name(), "SimpMusic (word)");
        assert_eq!(rich.lines[0].text, "Never gonna give you up");
        assert_eq!(
            rich.lines[0].parts.iter().map(|part| (part.start, part.dur, part.text.as_str())).collect::<Vec<_>>(),
            [(0, 400, "Never"), (400, 1300, "gonna give you up")]
        );

        let synced = &mapped[1];
        assert_eq!(synced.sync, Sync::Line);
        assert_eq!(synced.sync_kind(), super::super::SyncKind::Line);
        assert_eq!(synced.display_name(), "SimpMusic (line)");
        assert_eq!(synced.lines.iter().map(|line| line.start).collect::<Vec<_>>(), [1000, 4250]);

        let plain = &mapped[2];
        assert_eq!(plain.sync, Sync::None);
        assert_eq!(plain.sync_kind(), super::super::SyncKind::Unsynced);
        assert_eq!(plain.display_name(), "SimpMusic (plain)");
        assert_eq!(plain.lines[1].text, "Never gonna let you down");
    }

    #[test]
    fn empty_and_malformed_lyrics_are_not_found() {
        for record in [
            Response {
                plain_lyric: Some("  ".into()),
                synced_lyrics: None,
                rich_sync_lyrics: None,
                ..Response::default()
            },
            Response {
                plain_lyric: None,
                synced_lyrics: Some("not an LRC".into()),
                rich_sync_lyrics: None,
                ..Response::default()
            },
        ] {
            assert!(map(&record, Some(180)).is_empty());
        }
    }

    #[test]
    fn malformed_or_unusable_formats_do_not_hide_usable_fallbacks() {
        let malformed_rich = Response {
            rich_sync_lyrics: Some("[broken]".into()),
            synced_lyrics: Some("[00:01.00]line".into()),
            plain_lyric: Some("plain".into()),
            ..Response::default()
        };
        let mapped = map(&malformed_rich, Some(180));
        assert_eq!(
            mapped.iter().map(|lyrics| lyrics.provider).collect::<Vec<_>>(),
            [Provider::SimpMusicSynced, Provider::SimpMusicPlain]
        );

        let instrumental_only = Response {
            synced_lyrics: Some("[00:00.00]".into()),
            plain_lyric: Some(" \n ".into()),
            ..Response::default()
        };
        assert!(map(&instrumental_only, Some(180)).is_empty());
    }

    #[test]
    fn search_match_is_strict() {
        let mut record = Response {
            title: Some("Never Gonna Give You Up".into()),
            artist: Some(Value::String("Rick Astley".into())),
            duration_seconds: Some(213.0),
            ..Response::default()
        };
        let q = Query {
            video_id: "lYBUbBu4W08",
            song: "Never Gonna Give You Up",
            artist: "Rick Astley",
            album: None,
            duration: Some(213),
            bare_song: "Never Gonna Give You Up",
            main_artist: "Rick Astley",
        };
        assert!(matches_query(&record, &q));
        record.duration_seconds = Some(218.0);
        assert!(matches_query(&record, &q));
        record.duration_seconds = Some(218.01);
        assert!(!matches_query(&record, &q));
        record.duration_seconds = Some(213.0);
        record.title = Some("Never Gonna Give You Down".into());
        assert!(!matches_query(&record, &q));
        record.title = Some("Never Gonna Give You Up".into());
        record.artist = Some(Value::String("Rick Astley Jr.".into()));
        assert!(!matches_query(&record, &q));
    }

    #[test]
    fn rich_sync_maps_word_parts() {
        let (lines, sync) = rich_lines(
            r#"[{"ts":1,"te":2,"x":"Never gonna","l":[{"c":"Never","o":1},{"c":"gonna","o":1.4}]}]"#,
            Some(180.0),
        )
        .unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(sync, Sync::Word);
        assert_eq!(lines[0].text, "Never gonna");
        assert_eq!(lines[0].parts.len(), 2);
        assert_eq!(lines[0].parts[0].start, 0);
        assert_eq!(lines[0].parts[1].start, 400);
    }

    #[test]
    fn rich_sync_without_word_offsets_is_line_synced() {
        let (lines, sync) = rich_lines(
            r#"[{"ts":1,"te":2,"x":"line without word offsets"}]"#,
            Some(180.0),
        )
        .unwrap();
        assert_eq!(sync, Sync::Line);
        assert_eq!(lines[0].text, "line without word offsets");
    }

    #[test]
    fn plural_plain_lyrics_field_is_supported() {
        let value: Value = serde_json::from_str(r#"{"data":[{"plainLyrics":"plain text"}]}"#).unwrap();
        let record = records(value).pop().unwrap();
        let mapped = map(&record, None);
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].provider, Provider::SimpMusicPlain);
        assert_eq!(mapped[0].lines[0].text, "plain text");
    }

    #[test]
    fn lrc_at_zero_is_still_line_synced() {
        let record = Response {
            synced_lyrics: Some("[00:00.00]first\n[00:03.00]second".into()),
            ..Response::default()
        };
        let mapped = map(&record, Some(180));
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].sync, Sync::Line);
        assert_eq!(mapped[0].lines[0].start, 0);
    }

    #[test]
    fn unavailable_statuses_back_off_but_not_found_does_not() {
        let now = Instant::now();
        assert!(retry_until(StatusCode::FORBIDDEN, now).is_some());
        assert!(retry_until(StatusCode::TOO_MANY_REQUESTS, now).is_some());
        assert!(retry_until(StatusCode::NOT_FOUND, now).is_none());
        assert!(invalidates_cache(&anyhow::Error::new(StatusFailure(StatusCode::FORBIDDEN))));
        assert!(invalidates_cache(&anyhow::Error::new(BackoffActive)));
    }

    #[tokio::test]
    async fn direct_lookup_falls_back_to_search_and_uses_required_user_agent() {
        let body = r#"{"data":[{"songTitle":"Song","artistName":"Artist","durationSeconds":180,"plainLyric":"line"}]}"#;
        let (base, server) = mock_api(vec![(404, ""), (200, body)]).await;
        let http = Client::new();
        let result = fetch_at(&http, &query(), &base, Duration::from_secs(1))
            .await
            .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].provider, Provider::SimpMusicPlain);
        assert_eq!(result[0].lines[0].text, "line");
        let requests = server.await.unwrap();
        assert!(requests[0].contains("user-agent: SimpMusicLyrics/1.0\r\n"));
        assert!(requests[1].to_ascii_lowercase().contains("/v1/search?q=song+artist"));
        assert!(requests[1].contains("user-agent: SimpMusicLyrics/1.0\r\n"));
    }

    #[tokio::test]
    async fn direct_lookup_returns_matching_lyrics_without_search() {
        let body = r#"{"data":{"plainLyric":"direct lyric"}}"#;
        let (base, server) = mock_api(vec![(200, body)]).await;
        let result = fetch_at(&Client::new(), &query(), &base, Duration::from_secs(1))
            .await
            .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].provider, Provider::SimpMusicPlain);
        assert_eq!(result[0].lines[0].text, "direct lyric");
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].to_ascii_lowercase().contains("get /v1/video "));
        assert!(requests[0].contains("user-agent: SimpMusicLyrics/1.0\r\n"));
    }

    #[tokio::test]
    async fn forbidden_response_backs_off_then_retries_and_returns_lyrics() {
        let body = r#"{"data":{"plainLyric":"lyrics after retry"}}"#;
        let (base, server) = mock_api(vec![(403, ""), (200, body)]).await;
        let http = Client::new();
        let unavailable = Mutex::new(None);
        let started = Instant::now();

        let first = fetch_backoff_at(
            &http,
            &query(),
            &base,
            &unavailable,
            started,
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .await
        .unwrap_err();
        assert_eq!(unavailable_status(&first), Some(StatusCode::FORBIDDEN));
        assert!(invalidates_cache(&first));

        let during_backoff = fetch_backoff_at(
            &http,
            &query(),
            &base,
            &unavailable,
            started + Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .await
        .unwrap_err();
        assert!(during_backoff.downcast_ref::<BackoffActive>().is_some());
        assert!(invalidates_cache(&during_backoff));

        let retried = fetch_backoff_at(
            &http,
            &query(),
            &base,
            &unavailable,
            started + UNAVAILABLE_RETRY,
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .await
        .unwrap();
        assert_eq!(retried[0].provider, Provider::SimpMusicPlain);
        assert_eq!(retried[0].lines[0].text, "lyrics after retry");
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|request| request.contains("user-agent: SimpMusicLyrics/1.0\r\n")));
    }

    #[tokio::test]
    async fn forbidden_result_is_not_cached_and_same_song_fetches_simp_music_again() {
        use super::super::{Client as LyricsClient, LyricsSet};

        let body = r#"{"data":{"plainLyric":"new SimpMusic lyrics"}}"#;
        let (base, server) = mock_api(vec![(403, ""), (200, body)]).await;
        let dir = std::env::temp_dir().join(format!("ytm-rs-simpmusic-retry-{}", std::process::id()));
        let client = LyricsClient::new(Client::new(), &dir);
        let unavailable = Mutex::new(None);
        let started = Instant::now();

        let error = fetch_backoff_at(
            &client.http,
            &query(),
            &base,
            &unavailable,
            started,
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .await
        .unwrap_err();
        let mut all_ok = true;
        all_ok &= !invalidates_cache(&error);
        let partial = LyricsSet::new(
            vec![Lyrics::new(Provider::YoutubePlain, parse_plain("other lyrics"), None, vec![]).unwrap()],
            !all_ok,
        );
        client.disk.store("video", false, true, &partial, 10);
        client.remember("video", false, true, &partial);
        assert!(client.disk.load("video", false, true, 20).is_none());
        assert!(client.recent.lock().unwrap().is_empty());

        let fresh = fetch_backoff_at(
            &client.http,
            &query(),
            &base,
            &unavailable,
            started + UNAVAILABLE_RETRY,
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .await
        .unwrap();
        let complete = LyricsSet::new(fresh, false);
        client.disk.store("video", false, true, &complete, 20);
        client.remember("video", false, true, &complete);
        assert_eq!(client.disk.load("video", false, true, 30).unwrap().sources[0].lines[0].text, "new SimpMusic lyrics");
        assert!(client.recent.lock().unwrap().iter().any(|(id, _, _, _)| id == "video"));
        assert_eq!(server.await.unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
