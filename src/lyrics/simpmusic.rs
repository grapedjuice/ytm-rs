//! SimpMusic lyrics API adapter. Fixtures here follow the published field names; live
//! responses are currently blocked by the API edge from some networks (403).
use super::{Line, Lyrics, Part, Provider, Query, parse_lrc, parse_plain};
use anyhow::Context;
use reqwest::{Client, StatusCode, header};
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const API: &str = "https://api-lyrics.simpmusic.org";
const MAX_RESPONSE_BYTES: usize = 1_000_000;
const MAX_RICH_LINES: usize = 5_000;
const MAX_RICH_WORDS: usize = 50_000;
const MAX_TIMESTAMP_MS: i32 = 24 * 60 * 60 * 1_000;
const UNAVAILABLE_RETRY: Duration = Duration::from_secs(2 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
const FETCH_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub(super) struct StatusFailure(StatusCode);

impl std::fmt::Display for StatusFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SimpMusic returned {}", self.0)
    }
}

impl std::error::Error for StatusFailure {}

#[derive(Debug)]
pub(super) struct BackoffActive;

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

/// Whether a SimpMusic failure makes this combined provider result incomplete enough
/// that it should not be stored as a complete lyrics set. A 403/429 or backoff means
/// SimpMusic is unavailable, but the other providers' successful results remain useful.
pub(super) fn invalidates_cache(error: &anyhow::Error) -> bool {
    if error.downcast_ref::<BackoffActive>().is_some() {
        return false;
    }
    if let Some(status) = unavailable_status(error) {
        return status.is_server_error();
    }
    true
}

pub(super) fn prevents_empty_cache(error: &anyhow::Error) -> bool {
    error.downcast_ref::<BackoffActive>().is_some()
        || matches!(
            unavailable_status(error),
            Some(StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS)
        )
}

pub(super) fn should_cache_result(
    all_ok: bool,
    duration: Option<u32>,
    has_lyrics: bool,
    blocked: bool,
) -> bool {
    crate::lyrics_cache::cacheable(all_ok, duration) && (!blocked || has_lyrics)
}

pub(super) fn retry_until(status: StatusCode, now: Instant) -> Option<Instant> {
    matches!(
        status,
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    )
    .then(|| now + UNAVAILABLE_RETRY)
}

pub(super) fn backoff_active(until: Option<Instant>, now: Instant) -> bool {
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

fn response(value: Value) -> Vec<Response> {
    match value {
        Value::Array(values) => values
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect(),
        Value::Object(mut o) if o.get("data").is_some_and(Value::is_array) => {
            response(o.remove("data").unwrap())
        }
        Value::Object(mut o) if o.get("data").is_some_and(Value::is_object) => {
            response(o.remove("data").unwrap())
        }
        Value::Object(mut o) if o.get("lyrics").is_some_and(Value::is_object) => {
            response(o.remove("lyrics").unwrap())
        }
        v => serde_json::from_value(v).ok().into_iter().collect(),
    }
}

pub(super) async fn fetch_with_backoff(
    http: &Client,
    q: &Query<'_>,
    unavailable_until: &std::sync::Mutex<Option<Instant>>,
    now: Instant,
) -> anyhow::Result<Vec<Lyrics>> {
    let base = std::env::var("YTM_SIMPMUSIC_API").unwrap_or_else(|_| API.to_owned());
    fetch_backoff_at(
        http,
        q,
        &base,
        unavailable_until,
        now,
        REQUEST_TIMEOUT,
        FETCH_DEADLINE,
    )
    .await
}

pub(super) async fn fetch_if_enabled(
    enabled: bool,
    http: &Client,
    q: &Query<'_>,
    unavailable_until: &std::sync::Mutex<Option<Instant>>,
    now: Instant,
) -> anyhow::Result<Vec<Lyrics>> {
    if enabled {
        fetch_with_backoff(http, q, unavailable_until, now).await
    } else {
        Ok(vec![])
    }
}

async fn fetch_backoff_at(
    http: &Client,
    q: &Query<'_>,
    base: &str,
    unavailable_until: &std::sync::Mutex<Option<Instant>>,
    now: Instant,
    request_timeout: Duration,
    overall_timeout: Duration,
) -> anyhow::Result<Vec<Lyrics>> {
    let until = *unavailable_until.lock().unwrap();
    if backoff_active(until, now) {
        return Err(anyhow::Error::new(BackoffActive));
    }
    let result = tokio::time::timeout(overall_timeout, fetch_at(http, q, base, request_timeout))
        .await
        .context("SimpMusic fetch exceeded its overall deadline")?;
    let result = result;
    if let Err(error) = &result
        && let Some(status) = unavailable_status(error)
        && let Some(until) = retry_until(status, now)
    {
        *unavailable_until.lock().unwrap() = Some(until);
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
    {
        let records = response(value);
        let result = records.iter().find_map(map);
        if result.is_some() {
            return Ok(result.into_iter().collect());
        }
    }
    let value = get(
        http,
        format!(
            "{base}/v1/search?q={}",
            urlencoding(&format!("{} {}", q.bare_song, q.main_artist))
        ),
        timeout,
    )
    .await?;
    let Some(value) = value else {
        return Ok(vec![]);
    };
    let found = response(value)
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

fn map(r: &Response) -> Option<Lyrics> {
    let empty = |s: &Option<String>| s.as_deref().is_none_or(|s| s.trim().is_empty());
    if let Some(rich) = &r.rich_sync_lyrics
        && let Some(lines) = rich_lines(rich)
        && !lines.is_empty()
    {
        return Some(Lyrics {
            sync: super::derive_sync(&lines),
            lines,
            provider: Provider::SimpMusic,
            language: None,
            songwriters: vec![],
            unison: None,
        });
    }
    if !empty(&r.synced_lyrics) {
        let lines = parse_lrc(r.synced_lyrics.as_deref()?, 0);
        if !lines.is_empty() {
            return Some(Lyrics {
                sync: super::derive_sync(&lines),
                lines,
                provider: Provider::SimpMusic,
                language: None,
                songwriters: vec![],
                unison: None,
            });
        }
    }
    if !empty(&r.plain_lyric) {
        let lines: Vec<_> = parse_plain(r.plain_lyric.as_deref()?)
            .into_iter()
            .filter(|line| !line.text.trim().is_empty())
            .collect();
        if lines.is_empty() {
            return None;
        }
        return Some(Lyrics {
            lines,
            sync: super::Sync::None,
            provider: Provider::SimpMusic,
            language: None,
            songwriters: vec![],
            unison: None,
        });
    }
    None
}

fn rich_lines(value: &str) -> Option<Vec<Line>> {
    // DTO and envelope shapes follow diegochiang25-oss/lyrics at
    // a803af41f7cf22d4f4cedb4a9b9f029a19cded66:
    // src/main/kotlin/org/simpmusic/lyrics/application/dto/response/LyricResponseDTO.kt
    // and src/main/kotlin/org/simpmusic/lyrics/presentation/controller/LyricController.kt.
    // Rich token format follows maxrave-dev/SimpMusic RichSyncParser.kt.
    if value.len() > MAX_RESPONSE_BYTES {
        return None;
    }
    if value
        .lines()
        .filter(|raw| !raw.trim().is_empty())
        .take(MAX_RICH_LINES + 1)
        .count()
        > MAX_RICH_LINES
    {
        return None;
    }
    let raw_lines = value
        .lines()
        .filter(|raw| !raw.trim().is_empty())
        .collect::<Vec<_>>();
    let mut parsed_lines = Vec::with_capacity(raw_lines.len());
    let mut previous_line_start = None;
    for raw in raw_lines {
        let (stamp, body) = raw.split_once(']')?;
        let line_start = parse_stamp(stamp.trim_start_matches('['))?;
        if previous_line_start.is_some_and(|previous| line_start < previous) {
            return None;
        }
        previous_line_start = Some(line_start);
        parsed_lines.push((line_start, body));
    }
    let mut words = 0usize;
    let mut lines = Vec::<Line>::new();
    for (line_index, (line_start, body)) in parsed_lines.iter().enumerate() {
        let line_start = *line_start;
        let next_line_start = parsed_lines.get(line_index + 1).map(|(start, _)| *start);
        let mut entries = Vec::new();
        let mut rest = *body;
        while let Some(open) = rest.find('<') {
            let after = &rest[open + 1..];
            let close = after.find('>')?;
            let stamp = parse_stamp(&after[..close])?;
            let next = open + 1 + close + 1;
            let tail = &rest[next..];
            let next_open = tail.find('<').unwrap_or(tail.len());
            let word = &tail[..next_open];
            if !word.is_empty() {
                words = words.checked_add(1)?;
                if words > MAX_RICH_WORDS {
                    return None;
                }
                if word.trim().is_empty() {
                    rest = &tail[next_open..];
                    continue;
                }
                entries.push((stamp, word.to_owned()));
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
        for (i, (start, text)) in entries.iter().enumerate() {
            if *start < line_start || entries.get(i + 1).is_some_and(|x| x.0 < *start) {
                return None;
            }
            if next_line_start.is_some_and(|next| next < *start) {
                return None;
            }
            let end = if let Some(next) = entries.get(i + 1) {
                next.0
            } else {
                start
                    .checked_add(500)?
                    .min(next_line_start.unwrap_or(i32::MAX))
            };
            line.text.push_str(text);
            line.parts.push(Part {
                start: start - line_start,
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

fn parse_stamp(s: &str) -> Option<i32> {
    let (m, rest) = s.split_once(':')?;
    let (sec, fraction) = rest.split_once('.')?;
    let f = match fraction.len() {
        2 => fraction.parse::<i32>().ok()? * 10,
        3 => fraction.parse().ok()?,
        _ => return None,
    };
    let minutes = m.parse::<i32>().ok()?;
    let seconds = sec.parse::<i32>().ok()?;
    if minutes < 0
        || !(0..60).contains(&seconds)
        || !(0..1_000).contains(&f)
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let timestamp = minutes
        .checked_mul(60_000)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(f)?;
    (timestamp <= MAX_TIMESTAMP_MS).then_some(timestamp)
}

fn normalize(s: &str) -> String {
    s.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn matches_query(r: &Response, q: &Query<'_>) -> bool {
    let (Some(title), Some(artist)) = (&r.title, &r.artist) else {
        return false;
    };
    let artist = artist
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            artist.as_array().map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        })
        .unwrap_or_default();
    let title_key = normalize(title);
    let query_key = normalize(q.bare_song);
    let artist_key = normalize(&artist);
    let query_artist_key = normalize(q.main_artist);
    if title_key.is_empty()
        || query_key.is_empty()
        || artist_key.is_empty()
        || query_artist_key.is_empty()
    {
        return false;
    }
    let title_ok = title_key == query_key;
    let artist_ok = artist_key == query_artist_key;
    let duration_ok = r
        .duration_seconds
        .zip(q.duration)
        .is_none_or(|(seconds, millis)| {
            seconds.is_finite()
                && seconds >= 0.0
                && ((seconds * 1000.0) - millis as f64).abs() <= 5_000.0
        });
    title_ok && artist_ok && duration_ok
}

fn urlencoding(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn mock_server(
        responses: Vec<(u16, String, Duration)>,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let mut requests = Vec::new();
            for (status, body, delay) in responses {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut request = vec![0; 4096];
                let read = stream.read(&mut request).await.unwrap_or(0);
                requests.push(String::from_utf8_lossy(&request[..read]).to_ascii_lowercase());
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                let reason = match status {
                    200 => "OK",
                    403 => "Forbidden",
                    404 => "Not Found",
                    429 => "Too Many Requests",
                    _ => "Error",
                };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
            requests
        });
        (format!("http://{address}"), task)
    }

    fn test_query<'a>(video_id: &'a str) -> Query<'a> {
        Query {
            video_id,
            song: "Song",
            artist: "Artist",
            album: None,
            duration: Some(180_000),
            bare_song: "Song",
            main_artist: "Artist",
        }
    }

    #[test]
    fn tolerant_shapes_and_mapping() {
        assert!(include_str!("fixtures/simpmusic_lyric.json").ends_with('\n'));
        let v: Value = serde_json::from_str(include_str!("fixtures/simpmusic_lyric.json")).unwrap();
        let r = response(v);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].title.as_deref(), Some("Fixture Song"));
        assert_eq!(r[0].duration_seconds, Some(180.0));
        assert_eq!(map(&r[0]).unwrap().lines.len(), 2);
    }

    #[test]
    fn one_bad_record_does_not_drop_other_array_records() {
        let value = serde_json::json!({
            "data": [
                {"songTitle": "first", "plainLyric": "first lyric"},
                {"songTitle": [], "plainLyric": "bad record"},
                {"songTitle": "last", "plainLyric": "last lyric"}
            ]
        });
        let records = response(value);
        assert_eq!(records.len(), 2);
        assert_eq!(map(&records[0]).unwrap().lines[0].text, "first lyric");
        assert_eq!(map(&records[1]).unwrap().lines[0].text, "last lyric");
    }
    #[test]
    fn synchronized_lrc_maps() {
        let r: Response = serde_json::from_str(r#"{"syncedLyrics":"[00:01.00]hello"}"#).unwrap();
        assert!(map(&r).unwrap().lines[0].start > 0);
    }
    #[test]
    fn empty_or_unparseable_lyrics_are_not_found() {
        for value in [
            r#"{"plainLyric":"  ","syncedLyrics":""}"#,
            r#"{"syncedLyrics":"not an LRC"}"#,
            r#"{"plainLyric":"\n  \n"}"#,
        ] {
            let parsed: Response = serde_json::from_str(value).unwrap();
            assert!(map(&parsed).is_none());
        }
    }

    #[test]
    fn mapping_falls_back_from_rich_to_synced_to_plain() {
        let rich_bad = Response {
            rich_sync_lyrics: Some("malformed".into()),
            synced_lyrics: Some("[00:01.00]synced".into()),
            plain_lyric: Some("plain".into()),
            ..Default::default()
        };
        assert_eq!(map(&rich_bad).unwrap().lines[0].text, "synced");
        let synced_bad = Response {
            synced_lyrics: Some("not lrc".into()),
            plain_lyric: Some("plain".into()),
            ..Default::default()
        };
        assert_eq!(map(&synced_bad).unwrap().lines[0].text, "plain");
    }
    #[test]
    fn rich_timing_maps_words() {
        let words = "[00:01.00]<00:01.00>Hi <00:01.40>there";
        let line = rich_lines(words).unwrap().remove(0);
        assert_eq!(line.parts.len(), 2);
        assert_eq!(line.parts[1].start, 400);
    }

    #[test]
    fn rich_timing_rejects_bad_order_overlaps_and_out_of_range_values() {
        for value in [
            "[00:02.00]<00:02.00>later\n[00:01.00]<00:01.00>earlier",
            "[00:01.00]<00:01.50>one <00:01.40>out of order",
            "[00:01.00]<00:01.50>one\n[00:01.20]<00:01.20>overlap",
            "[00:01.00]<99:99.00>invalid seconds",
            "[00:01.00]<999999999999999999999999:00.00>overflow",
            "[00:01.00]<00:01.9999>invalid fraction",
            "[00:01.00]<00:01.-01>negative fraction",
        ] {
            assert!(rich_lines(value).is_none(), "accepted {value:?}");
        }
    }

    #[test]
    fn rich_timing_bounds_large_inputs() {
        assert!(rich_lines(&"[00:01.00]<00:01.00>x\n".repeat(MAX_RICH_LINES + 1)).is_none());
        assert!(
            rich_lines(&format!(
                "[00:01.00]<00:01.00>{}",
                "x".repeat(MAX_RESPONSE_BYTES + 1)
            ))
            .is_none()
        );
    }

    #[test]
    fn rich_timing_skips_blank_lines_clamps_last_word_and_keeps_raw_tokens() {
        let line =
            rich_lines("\n[00:01.00]<00:01.80>last word \n\n[00:02.00]<00:02.00>next\n").unwrap();
        assert_eq!(line[0].dur, 1_000);
        assert_eq!(line[0].parts[0].dur, 200);
        assert_eq!(line[0].parts[0].text, "last word ");
        assert_eq!(line.len(), 2);
        assert_eq!(line[1].parts[0].dur, 500);
    }

    #[test]
    fn rich_timing_accepts_equal_consecutive_word_timestamps() {
        let lines = rich_lines("[00:01.00]<00:01.00>one<00:01.00>two").unwrap();
        assert_eq!(lines[0].parts.len(), 2);
        assert_eq!(lines[0].parts[0].dur, 0);
        assert_eq!(lines[0].text, "onetwo");
    }

    #[test]
    fn search_match_is_exact_and_version_aware() {
        let query = Query {
            video_id: "",
            song: "Song",
            artist: "Artist",
            album: None,
            duration: Some(180_000),
            bare_song: "Song",
            main_artist: "Artist",
        };
        let record = |title: &str, artist: &str, duration| Response {
            title: Some(title.into()),
            artist: Some(Value::String(artist.into())),
            duration_seconds: duration,
            ..Default::default()
        };
        assert!(matches_query(
            &record("sOnG!", "ARTIST", Some(182.0)),
            &query
        ));
        for title in [
            "Song (Cover)",
            "Song Remix",
            "Song feat. Guest",
            "Song (Live)",
        ] {
            assert!(
                !matches_query(&record(title, "Artist", Some(180.0)), &query),
                "matched {title}"
            );
        }
        assert!(!matches_query(
            &record("Song", "Different Artist", Some(180.0)),
            &query
        ));
        assert!(!matches_query(
            &record("Song", "Artist", Some(186.0)),
            &query
        ));
        assert!(matches_query(&record("Song", "Artist", None), &query));
    }

    #[test]
    fn search_normalization_preserves_unicode_identity_and_folds_vietnamese_marks() {
        let record = |title: &str, artist: &str| Response {
            title: Some(title.into()),
            artist: Some(Value::String(artist.into())),
            ..Default::default()
        };
        let vietnamese = Query {
            video_id: "",
            song: "Em Của Ngày Hôm Qua",
            artist: "Sơn Tùng M-TP",
            album: None,
            duration: None,
            bare_song: "Em Của Ngày Hôm Qua",
            main_artist: "Sơn Tùng M-TP",
        };
        assert!(matches_query(
            &record("Em Cua Ngay Hom Qua", "Son Tung MTP"),
            &vietnamese
        ));

        let cjk = Query {
            video_id: "",
            song: "晴天",
            artist: "周杰倫",
            album: None,
            duration: None,
            bare_song: "晴天",
            main_artist: "周杰倫",
        };
        assert!(matches_query(&record("晴天", "周杰倫"), &cjk));
        assert!(!matches_query(&record("稻香", "周杰倫"), &cjk));
    }

    #[test]
    fn search_rejects_empty_normalized_title_or_artist_keys() {
        let record = |title: &str, artist: &str| Response {
            title: Some(title.into()),
            artist: Some(Value::String(artist.into())),
            ..Default::default()
        };
        for (title, artist, bare_song, main_artist) in [
            ("!!!", "Artist", "!!!", "Artist"),
            ("Song", "!!!", "Song", "!!!"),
            ("Song", "Artist", "!!!", "Artist"),
            ("Song", "Artist", "Song", "!!!"),
        ] {
            let query = Query {
                video_id: "",
                song: bare_song,
                artist: main_artist,
                album: None,
                duration: None,
                bare_song,
                main_artist,
            };
            assert!(!matches_query(&record(title, artist), &query));
        }
    }

    #[test]
    fn unavailable_backoff_is_short_and_status_specific() {
        let now = Instant::now();
        for status in [StatusCode::FORBIDDEN, StatusCode::TOO_MANY_REQUESTS] {
            let until = retry_until(status, now).unwrap();
            assert!(backoff_active(Some(until), now));
            assert!(!backoff_active(Some(until), until));
            assert!(until.duration_since(now) <= Duration::from_secs(2 * 60));
        }
        assert!(retry_until(StatusCode::NOT_FOUND, now).is_none());
    }

    #[test]
    fn unavailable_simp_music_does_not_prevent_other_sources_from_being_cached() {
        let mut all_ok = true;
        for error in [
            anyhow::Error::new(StatusFailure(StatusCode::FORBIDDEN)),
            anyhow::Error::new(StatusFailure(StatusCode::TOO_MANY_REQUESTS)),
            anyhow::Error::new(BackoffActive),
        ] {
            all_ok &= !invalidates_cache(&error);
            assert!(prevents_empty_cache(&error));
        }
        assert!(crate::lyrics_cache::cacheable(all_ok, Some(180)));
        assert!(invalidates_cache(&anyhow::anyhow!("invalid JSON")));
        assert!(invalidates_cache(&anyhow::Error::new(StatusFailure(
            StatusCode::SERVICE_UNAVAILABLE
        ))));
        assert!(!prevents_empty_cache(&anyhow::Error::new(StatusFailure(
            StatusCode::SERVICE_UNAVAILABLE
        ))));
        assert!(should_cache_result(all_ok, Some(180), true, true));
        assert!(!should_cache_result(all_ok, Some(180), false, true));
        assert!(should_cache_result(all_ok, Some(180), false, false));
    }

    #[tokio::test]
    async fn direct_not_found_falls_back_to_a_strictly_matched_search_result() {
        let (base, server) = mock_server(vec![
            (404, "".into(), Duration::ZERO),
            (200, r#"{"data":[{"songTitle":"Song","artistName":"Artist","durationSeconds":180,"plainLyric":" "},{"songTitle":"Song","artistName":"Artist","durationSeconds":180,"plainLyric":"line"}]}"#.into(), Duration::ZERO),
        ]).await;
        let http = Client::new();
        let result = fetch_at(&http, &test_query("video"), &base, Duration::from_secs(1))
            .await
            .unwrap();
        let requests = server.await.unwrap();
        assert_eq!(result.len(), 1);
        assert!(requests[0].starts_with("get /v1/video "));
        assert!(requests[1].starts_with("get /v1/search?q=song+artist "));
        assert!(requests[0].contains("user-agent: ytm-rs/"));
        assert!(requests[0].contains("accept: application/json"));
    }

    #[tokio::test]
    async fn direct_lookup_and_search_share_one_overall_deadline() {
        let (base, server) = mock_server(vec![
            (404, String::new(), Duration::from_millis(80)),
            (200, "[]".into(), Duration::from_millis(80)),
        ])
        .await;
        let error = fetch_backoff_at(
            &Client::new(),
            &test_query("video"),
            &base,
            &std::sync::Mutex::new(None),
            Instant::now(),
            Duration::from_secs(1),
            Duration::from_millis(120),
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("overall deadline"));
        assert_eq!(server.await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn blocked_statuses_are_errors_and_do_not_trigger_search() {
        for status in [StatusCode::FORBIDDEN, StatusCode::TOO_MANY_REQUESTS] {
            let (base, server) =
                mock_server(vec![(status.as_u16(), String::new(), Duration::ZERO)]).await;
            let error = fetch_at(
                &Client::new(),
                &test_query("video"),
                &base,
                Duration::from_secs(1),
            )
            .await
            .unwrap_err();
            assert_eq!(unavailable_status(&error), Some(status));
            assert_eq!(server.await.unwrap().len(), 1);
        }
    }

    #[tokio::test]
    async fn blocked_provider_is_not_called_again_during_backoff() {
        let (base, server) = mock_server(vec![(403, String::new(), Duration::ZERO)]).await;
        let unavailable = std::sync::Mutex::new(None);
        let now = Instant::now();
        let error = fetch_backoff_at(
            &Client::new(),
            &test_query("video"),
            &base,
            &unavailable,
            now,
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .await
        .unwrap_err();
        assert_eq!(unavailable_status(&error), Some(StatusCode::FORBIDDEN));
        let second = fetch_backoff_at(
            &Client::new(),
            &test_query("video"),
            &base,
            &unavailable,
            now + Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .await
        .unwrap_err();
        assert!(second.downcast_ref::<BackoffActive>().is_some());
        assert_eq!(server.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn disabled_provider_returns_without_network_access() {
        let result = fetch_if_enabled(
            false,
            &Client::new(),
            &test_query("video"),
            &std::sync::Mutex::new(None),
            Instant::now(),
        )
        .await
        .unwrap();
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn malformed_response_is_an_error() {
        let (base, server) = mock_server(vec![(200, "not-json".into(), Duration::ZERO)]).await;
        assert!(
            fetch_at(
                &Client::new(),
                &test_query("video"),
                &base,
                Duration::from_secs(1)
            )
            .await
            .is_err()
        );
        assert_eq!(server.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn oversized_response_is_rejected_before_json_parsing() {
        let body = format!("{{\"plainLyric\":\"{}\"}}", "x".repeat(MAX_RESPONSE_BYTES));
        let (base, server) = mock_server(vec![(200, body, Duration::ZERO)]).await;
        let error = fetch_at(
            &Client::new(),
            &test_query("video"),
            &base,
            Duration::from_secs(1),
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("exceeds 1 MB"));
        let _ = server.await;
    }

    #[tokio::test]
    async fn timeout_and_network_errors_are_reported_without_panics() {
        let (base, server) =
            mock_server(vec![(200, "{}".into(), Duration::from_millis(100))]).await;
        assert!(
            fetch_at(
                &Client::new(),
                &test_query("video"),
                &base,
                Duration::from_millis(20)
            )
            .await
            .is_err()
        );
        let _ = server.await;
        assert!(
            fetch_at(
                &Client::new(),
                &test_query("video"),
                "http://127.0.0.1:9",
                Duration::from_millis(100)
            )
            .await
            .is_err()
        );
    }

    #[tokio::test]
    async fn not_found_and_wrong_search_matches_return_no_lyrics() {
        let (base, server) = mock_server(vec![
            (404, String::new(), Duration::ZERO),
            (200, r#"{"data":[{"songTitle":"Song Remix","artistName":"Artist","durationSeconds":180,"plainLyric":"wrong"}]}"#.into(), Duration::ZERO),
        ]).await;
        assert!(
            fetch_at(
                &Client::new(),
                &test_query("video"),
                &base,
                Duration::from_secs(1)
            )
            .await
            .unwrap()
            .is_empty()
        );
        let _ = server.await.unwrap();

        let (base, server) = mock_server(vec![
            (404, String::new(), Duration::ZERO),
            (404, String::new(), Duration::ZERO),
        ])
        .await;
        assert!(
            fetch_at(
                &Client::new(),
                &test_query("video"),
                &base,
                Duration::from_secs(1)
            )
            .await
            .unwrap()
            .is_empty()
        );
        assert_eq!(server.await.unwrap().len(), 2);
    }
}
