//! SimpMusic lyrics API adapter. Fixtures here follow the published field names; live
//! responses are currently blocked by the API edge from some networks (403).
use super::{Line, Lyrics, Part, Provider, Query, parse_lrc, parse_plain};
use anyhow::Context;
use reqwest::{Client, StatusCode, header};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

const API: &str = "https://api-lyrics.simpmusic.org";

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Response {
    plain_lyric: Option<String>,
    synced_lyrics: Option<String>,
    rich_sync_lyrics: Option<String>,
    title: Option<String>,
    artist: Option<Value>,
    duration: Option<f64>,
}

fn response(value: Value) -> Vec<Response> {
    match value {
        Value::Array(values) => values
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect(),
        Value::Object(mut o) if o.get("data").is_some_and(Value::is_array) => {
            serde_json::from_value::<Vec<Response>>(o.remove("data").unwrap()).unwrap_or_default()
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

pub(super) async fn fetch(http: &Client, q: &Query<'_>) -> anyhow::Result<Vec<Lyrics>> {
    let base = std::env::var("YTM_SIMPMUSIC_API").unwrap_or_else(|_| API.to_owned());
    let base = base.trim_end_matches('/');
    if !q.video_id.is_empty()
        && let Some(value) = get(http, format!("{base}/v1/{}", urlencoding(q.video_id))).await?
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
    )
    .await?;
    let Some(value) = value else {
        return Ok(vec![]);
    };
    let found = response(value).into_iter().find(|r| matches_query(r, q));
    Ok(found.as_ref().and_then(map).into_iter().collect())
}

async fn get(http: &Client, url: String) -> anyhow::Result<Option<Value>> {
    let response = http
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
        .timeout(Duration::from_secs(8))
        .send()
        .await?;
    match response.status() {
        StatusCode::NOT_FOUND => Ok(None),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            anyhow::bail!("SimpMusic returned {}", response.status())
        }
        status if !status.is_success() => anyhow::bail!("SimpMusic returned {status}"),
        _ => Ok(Some(
            response.json().await.context("invalid SimpMusic JSON")?,
        )),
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
        return Some(Lyrics {
            sync: super::derive_sync(&lines),
            lines,
            provider: Provider::SimpMusic,
            language: None,
            songwriters: vec![],
            unison: None,
        });
    }
    if !empty(&r.plain_lyric) {
        let lines = parse_plain(r.plain_lyric.as_deref()?);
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
    // SimpMusic's parser documents rich sync as `<MM:SS.mm> word ...`, following each
    // line's normal LRC timestamp. See maxrave-dev/SimpMusic RichSyncParser.kt.
    let mut lines = Vec::<Line>::new();
    for raw in value.lines() {
        let (line_start, body) = raw.split_once(']')?;
        let line_start = parse_stamp(line_start.trim_start_matches('['))?;
        let mut entries = Vec::new();
        let mut rest = body;
        while let Some(open) = rest.find('<') {
            let after = &rest[open + 1..];
            let close = after.find('>')?;
            let stamp = parse_stamp(&after[..close])?;
            let next = open + 1 + close + 1;
            let tail = &rest[next..];
            let next_open = tail.find('<').unwrap_or(tail.len());
            let word = tail[..next_open].trim();
            if !word.is_empty() {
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
            let end = entries.get(i + 1).map_or(*start + 500, |x| x.0);
            if !line.text.is_empty() && !text.starts_with(char::is_whitespace) {
                line.text.push(' ');
            }
            line.text.push_str(text);
            line.parts.push(Part {
                start: start - line_start,
                dur: end.saturating_sub(*start),
                text: text.clone(),
                bg: false,
            });
            line.dur = line.dur.max(end - line_start);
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
    Some(m.parse::<i32>().ok()? * 60_000 + sec.parse::<i32>().ok()? * 1_000 + f)
}

fn normalize(s: &str) -> String {
    let s = s.to_lowercase();
    let s = s.split(['(', '[']).next().unwrap_or(&s);
    s.chars().filter(char::is_ascii_alphanumeric).collect()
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
    let title_ok = super::similarity(&normalize(title), &normalize(q.bare_song)) >= 0.65;
    let artist_ok = super::similarity(&normalize(&artist), &normalize(q.main_artist)) >= 0.55;
    let duration_ok = r
        .duration
        .zip(q.duration)
        .is_none_or(|(a, b)| (a - b as f64).abs() <= 5.0);
    title_ok && artist_ok && duration_ok
}

fn urlencoding(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tolerant_shapes_and_mapping() {
        let v: Value =
            serde_json::from_str(r#"{"data":{"plainLyric":"hello\nworld","unknown":true}}"#)
                .unwrap();
        let r = response(v);
        assert_eq!(r.len(), 1);
        assert_eq!(map(&r[0]).unwrap().lines.len(), 2);
    }
    #[test]
    fn synchronized_lrc_maps() {
        let r: Response = serde_json::from_str(r#"{"syncedLyrics":"[00:01.00]hello"}"#).unwrap();
        assert!(map(&r).unwrap().lines[0].start > 0);
    }
    #[test]
    fn rich_timing_maps_words() {
        let words = "[00:01.00]<00:01.00>Hi <00:01.40>there";
        let line = rich_lines(words).unwrap().remove(0);
        assert_eq!(line.parts.len(), 2);
        assert_eq!(line.parts[1].start, 400);
    }
}
