//! SimpMusic Lyrics provider.
//!
//! Reads by YouTube video ID first, then falls back to a strict title/artist/duration
//! match for search results. Requests keep ytm-rs's own identity; no application
//! credential or official-client User-Agent is used.

use super::{Line, Lyrics, Part, Provider, Query, parse_lrc, parse_plain};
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

/// 403/429 do not make other providers' answers incomplete. Backoff, malformed JSON,
/// network failures, and server errors can invalidate a cache entry.
pub(super) fn invalidates_cache(error: &anyhow::Error) -> bool {
    if error.downcast_ref::<BackoffActive>().is_some() {
        return false;
    }
    match unavailable_status(error) {
        Some(StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS) => false,
        Some(_) => true,
        None => true,
    }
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
        && let Some(result) = records(value).iter().find_map(map)
    {
        return Ok(vec![result]);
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
        .find_map(|record| map(&record));
    Ok(found.into_iter().collect())
}

async fn get(http: &Client, url: String, timeout: Duration) -> anyhow::Result<Option<Value>> {
    let mut response = http
        .get(url)
        .header(
            header::USER_AGENT,
            concat!(
                "ytm-rs/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/grapedjuice/ytm-rs)"
            ),
        )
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

fn map(record: &Response) -> Option<Lyrics> {
    if let Some(rich) = record.rich_sync_lyrics.as_deref()
        && let Some(lines) = rich_lines(rich)
    {
        let sync = super::derive_sync(&lines);
        return Some(Lyrics {
            lines,
            sync,
            provider: Provider::SimpMusic,
            language: None,
            songwriters: vec![],
            unison: None,
        });
    }
    if let Some(synced) = record.synced_lyrics.as_deref()
        && !synced.trim().is_empty()
    {
        let lines = parse_lrc(synced, 0);
        if let Some(lyrics) = Lyrics::new(Provider::SimpMusic, lines, None, vec![]) {
            return Some(lyrics);
        }
    }
    if let Some(plain) = record.plain_lyric.as_deref()
        && !plain.trim().is_empty()
    {
        let lines = parse_plain(plain)
            .into_iter()
            .filter(|line| !line.text.trim().is_empty())
            .collect::<Vec<_>>();
        if let Some(lyrics) = Lyrics::new(Provider::SimpMusic, lines, None, vec![]) {
            return Some(lyrics);
        }
    }
    None
}

fn rich_lines(value: &str) -> Option<Vec<Line>> {
    if value.len() > MAX_RESPONSE_BYTES {
        return None;
    }
    let raw_lines = value
        .lines()
        .filter(|raw| !raw.trim().is_empty())
        .take(MAX_RICH_LINES + 1)
        .collect::<Vec<_>>();
    if raw_lines.len() > MAX_RICH_LINES {
        return None;
    }

    let mut parsed = Vec::with_capacity(raw_lines.len());
    let mut previous = None;
    for raw in raw_lines {
        let (stamp, body) = raw.split_once(']')?;
        let line_start = parse_stamp(stamp.trim_start_matches('['))?;
        if previous.is_some_and(|previous| line_start < previous) {
            return None;
        }
        previous = Some(line_start);
        parsed.push((line_start, body));
    }

    let mut words = 0usize;
    let mut lines = Vec::<Line>::new();
    for (line_index, (line_start, body)) in parsed.iter().enumerate() {
        let line_start = *line_start;
        let next_line_start = parsed.get(line_index + 1).map(|(start, _)| *start);
        let mut entries = Vec::new();
        let mut rest = *body;
        while let Some(open) = rest.find('<') {
            let after = &rest[open + 1..];
            let close = after.find('>')?;
            let stamp = parse_stamp(&after[..close])?;
            let tail_start = open + 1 + close + 1;
            let tail = &rest[tail_start..];
            let next_open = tail.find('<').unwrap_or(tail.len());
            let word = &tail[..next_open];
            if !word.is_empty() {
                words = words.checked_add(1)?;
                if words > MAX_RICH_WORDS {
                    return None;
                }
                if !word.trim().is_empty() {
                    entries.push((stamp, word.to_owned()));
                }
            }
            rest = &tail[next_open..];
        }
        if entries.is_empty() {
            continue;
        }
        let mut line = Line {
            start: line_start,
            dur: 0,
            text: String::new(),
            parts: vec![],
            agent: None,
            instrumental: false,
            translations: vec![],
            romanization: None,
            timed_roman: vec![],
        };
        for (index, (start, text)) in entries.iter().enumerate() {
            if *start < line_start
                || entries.get(index + 1).is_some_and(|next| next.0 < *start)
                || next_line_start.is_some_and(|next| next < *start)
            {
                return None;
            }
            let end = entries
                .get(index + 1)
                .map(|(next, _)| *next)
                .unwrap_or_else(|| {
                    start
                        .saturating_add(500)
                        .min(next_line_start.unwrap_or(i32::MAX))
                });
            line.text.push_str(text);
            line.parts.push(Part {
                start: *start - line_start,
                dur: end.checked_sub(*start)?,
                text: text.to_owned(),
                bg: false,
            });
            line.dur = line.dur.max(end.checked_sub(line_start)?);
        }
        lines.push(line);
    }
    (!lines.is_empty()).then_some(lines)
}

fn parse_stamp(stamp: &str) -> Option<i32> {
    let (minutes, rest) = stamp.split_once(':')?;
    let (seconds, fraction) = rest.split_once('.')?;
    if !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let fraction = match fraction.len() {
        2 => fraction.parse::<i32>().ok()? * 10,
        3 => fraction.parse::<i32>().ok()?,
        _ => return None,
    };
    let minutes = minutes.parse::<i32>().ok()?;
    let seconds = seconds.parse::<i32>().ok()?;
    if minutes < 0 || !(0..60).contains(&seconds) || !(0..1_000).contains(&fraction) {
        return None;
    }
    let timestamp = minutes
        .checked_mul(60_000)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(fraction)?;
    (timestamp <= MAX_TIMESTAMP_MS).then_some(timestamp)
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
                requests.push(String::from_utf8_lossy(&bytes[..size]).to_lowercase());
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
    fn response_envelope_is_tolerant() {
        let value = serde_json::json!({
            "data": [{
                "songTitle": "Never Gonna Give You Up",
                "artistName": "Rick Astley",
                "durationSeconds": 213,
                "plainLyric": "Never gonna give you up",
                "syncedLyrics": "[00:01.00]Never gonna give you up",
                "richSyncLyrics": "[00:01.00]<00:01.00>Never <00:01.40>gonna"
            }]
        });
        let found = records(value);
        assert_eq!(found.len(), 1);
        assert!(map(&found[0]).is_some());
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
            assert!(map(&record).is_none());
        }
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
        let lines = rich_lines("[00:01.00]<00:01.00>Never <00:01.40>gonna").unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Never gonna");
        assert_eq!(lines[0].parts.len(), 2);
        assert_eq!(lines[0].parts[0].start, 0);
        assert_eq!(lines[0].parts[1].start, 400);
    }

    #[test]
    fn unavailable_statuses_back_off_but_not_found_does_not() {
        let now = Instant::now();
        assert!(retry_until(StatusCode::FORBIDDEN, now).is_some());
        assert!(retry_until(StatusCode::TOO_MANY_REQUESTS, now).is_some());
        assert!(retry_until(StatusCode::NOT_FOUND, now).is_none());
        assert!(!invalidates_cache(&anyhow::Error::new(StatusFailure(
            StatusCode::FORBIDDEN
        ))));
    }

    #[tokio::test]
    async fn direct_lookup_falls_back_to_search_and_uses_ytm_user_agent() {
        let body = r#"{"data":[{"songTitle":"Song","artistName":"Artist","durationSeconds":180,"plainLyric":"line"}]}"#;
        let (base, server) = mock_api(vec![(404, ""), (200, body)]).await;
        let http = Client::new();
        let result = fetch_at(&http, &query(), &base, Duration::from_secs(1))
            .await
            .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].lines[0].text, "line");
        let requests = server.await.unwrap();
        assert!(requests[0].contains("user-agent: ytm-rs/"));
        assert!(requests[1].contains("/v1/search?q=song+artist"));
    }

    #[tokio::test]
    async fn direct_lookup_returns_matching_lyrics_without_search() {
        let body = r#"{"data":{"plainLyric":"direct lyric"}}"#;
        let (base, server) = mock_api(vec![(200, body)]).await;
        let result = fetch_at(&Client::new(), &query(), &base, Duration::from_secs(1))
            .await
            .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].lines[0].text, "direct lyric");
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].contains("get /v1/video "));
    }
}
