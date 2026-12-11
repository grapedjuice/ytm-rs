//! Romanization and translation of lyric lines, the way the better-lyrics extension gets
//! them (translation.ts): Unison's translate endpoint first, which answers both at once,
//! then Google Translate's keyless `gtx` endpoint for whatever is still missing. Lyrics
//! that ship their own (Apple-style TTML) use those instead; see the renderer.
//! Results are cached on disk per song, source and target language.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const UNISON_TRANSLATE: &str = "https://unison.betterlyrics.org/translate";
/// Same API under two client IDs. Google sometimes answers the first with a 429
/// "automated queries" page for a while; the Chrome dictionary extension's client
/// keeps working when it does.
const ENDPOINTS: [(&str, &str); 2] = [
    ("https://translate.googleapis.com/translate_a/single", "gtx"),
    ("https://clients5.google.com/translate_a/single", "dict-chrome-ex"),
];
const BATCH_SEPARATOR: &str = "\n\n;\n\n";

/// Per-line extras, index-aligned with the lines they were asked for.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Extras {
    pub roman: Vec<Option<String>>,
    pub trans: Vec<Option<String>>,
}

pub struct Client {
    http: reqwest::Client,
    dir: PathBuf,
    simpmusic_unavailable_until: std::sync::Mutex<Option<Instant>>,
}

impl Client {
    pub fn new(http: reqwest::Client, data_dir: &Path) -> Self {
        Self { http, dir: data_dir.join("translations"), simpmusic_unavailable_until: Default::default() }
    }

    /// Prefer SimpMusic's submitted translation when this source is displayed. The API
    /// is alpha and may refuse non-SimpMusic clients; that simply falls through below.
    pub async fn simpmusic_translation(&self, video_id: &str, target: &str, lines: &[String], starts: &[i32]) -> Option<Extras> {
        let base = std::env::var("YTM_SIMPMUSIC_API").unwrap_or_else(|_| "https://api-lyrics.simpmusic.org".into());
        self.simpmusic_translation_at(&base, video_id, target, lines, starts, Instant::now()).await
    }

    async fn simpmusic_translation_at(&self, base: &str, video_id: &str, target: &str, lines: &[String], starts: &[i32], now: Instant) -> Option<Extras> {
        let cache_file = self.simpmusic_translation_cache_file(video_id, target);
        if let Some(text) = std::fs::read(&cache_file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<String>(&bytes).ok())
            && let Some(trans) = align_simpmusic_translation(lines, starts, &crate::lyrics::parse_lrc(&text, 0))
        {
            return Some(Extras { roman: vec![None; lines.len()], trans });
        }
        if translation_backoff_active(*self.simpmusic_unavailable_until.lock().unwrap(), now) {
            return None;
        }
        let base = base.trim_end_matches('/');
        let get = |url: String| self.http.get(url)
            .header(reqwest::header::USER_AGENT, concat!("ytm-rs/", env!("CARGO_PKG_VERSION"), " (https://github.com/grapedjuice/ytm-rs)"))
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(Duration::from_secs(8));
        let id = url::form_urlencoded::byte_serialize(video_id.as_bytes()).collect::<String>();
        let languages_response = get(format!("{base}/v1/translated/{id}")).send().await.ok()?;
        if let Some(until) = translation_retry_until(languages_response.status(), now) {
            *self.simpmusic_unavailable_until.lock().unwrap() = Some(until);
            return None;
        }
        let languages: Value = languages_response.error_for_status().ok()?.json().await.ok()?;
        let language = primary_language(target);
        if !simpmusic_languages(&languages).iter().any(|l| primary_language(l) == language) { return None; }
        let language = url::form_urlencoded::byte_serialize(language.as_bytes()).collect::<String>();
        let translated_response = get(format!("{base}/v1/translated/{id}/{language}")).send().await.ok()?;
        if let Some(until) = translation_retry_until(translated_response.status(), now) {
            *self.simpmusic_unavailable_until.lock().unwrap() = Some(until);
            return None;
        }
        let translated: Value = translated_response.error_for_status().ok()?.json().await.ok()?;
        let text = simpmusic_translation_text(&translated, target)?;
        let mapped = crate::lyrics::parse_lrc(text, 0);
        let trans = align_simpmusic_translation(lines, starts, &mapped)?;
        if let Some(parent) = cache_file.parent()
            && std::fs::create_dir_all(parent).is_ok()
            && let Ok(bytes) = serde_json::to_vec(text)
        {
            let _ = std::fs::write(cache_file, bytes);
        }
        Some(Extras { roman: vec![None; lines.len()], trans })
    }

    fn simpmusic_translation_cache_file(&self, video_id: &str, target: &str) -> PathBuf {
        let key = format!("simpmusic_{video_id}_{target}");
        self.dir.join(format!("{}.json", safe_name(&key)))
    }

    /// Romanization (non-Latin lines only) and translation into `target` for `lines`.
    /// `cache_key` names the song and source; `lang` is the language the lyrics say they're in.
    pub async fn extras(&self, cache_key: &str, lines: &[String], lang: Option<&str>, target: &str) -> Option<Extras> {
        let file = self.dir.join(format!("{}.json", safe_name(&format!("{cache_key}_{target}"))));
        if let Some(e) = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Extras>(&b).ok())
            && e.roman.len() == lines.len()
        {
            return Some(e);
        }
        // Distinct non-empty lines only; choruses repeat.
        let mut uniq: Vec<&str> = Vec::new();
        for l in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && *l != "♪") {
            if !uniq.contains(&l) {
                uniq.push(l);
            }
        }
        if uniq.is_empty() {
            return None;
        }
        let mut roman: Vec<Option<String>> = vec![None; uniq.len()];
        let mut trans: Vec<Option<String>> = vec![None; uniq.len()];
        let mut complete = true;

        match self.unison(&uniq, lang, target).await {
            Ok(rows) => {
                for (i, (t, r)) in rows.into_iter().enumerate() {
                    if let Some(t) = t.filter(|t| !t.eq_ignore_ascii_case(uniq[i])) {
                        trans[i] = Some(t);
                    }
                    if let Some(r) = r.filter(|r| non_latin(uniq[i]) && !r.eq_ignore_ascii_case(uniq[i])) {
                        roman[i] = Some(r);
                    }
                }
            }
            Err(e) => log::info!("unison translate: {e:#}"),
        }

        // Google for the rest.
        let need_roman: Vec<usize> = (0..uniq.len()).filter(|&i| roman[i].is_none() && non_latin(uniq[i])).collect();
        if !need_roman.is_empty() {
            let texts: Vec<&str> = need_roman.iter().map(|&i| uniq[i]).collect();
            let rl = romanization_language(lang, &texts);
            match self.romanize(&texts, &rl).await {
                Ok(out) => {
                    for (k, &i) in need_roman.iter().enumerate() {
                        roman[i] = out.get(k).cloned().flatten().filter(|r| !r.eq_ignore_ascii_case(uniq[i]));
                    }
                }
                Err(e) => {
                    complete = false;
                    log::warn!("romanization failed: {e:#}");
                }
            }
        }
        let need_trans: Vec<usize> = (0..uniq.len()).filter(|&i| trans[i].is_none()).collect();
        if !need_trans.is_empty() && lang.is_none_or(|l| !same_lang(l, target) || need_trans.iter().any(|&i| non_latin(uniq[i]))) {
            // Non-Latin lines first, like the extension, so one language leads detection.
            let mut order = need_trans.clone();
            order.sort_by_key(|&i| !non_latin(uniq[i]));
            let texts: Vec<&str> = order.iter().map(|&i| uniq[i]).collect();
            match self.translate(&texts, target).await {
                Ok(out) => {
                    for (k, &i) in order.iter().enumerate() {
                        trans[i] = out.get(k).cloned().flatten().filter(|t| !t.eq_ignore_ascii_case(uniq[i]));
                    }
                }
                Err(e) => {
                    complete = false;
                    log::warn!("translation failed: {e:#}");
                }
            }
        }

        let pick = |table: &[Option<String>], l: &str| uniq.iter().position(|u| *u == l.trim()).and_then(|i| table[i].clone());
        let e = Extras { roman: lines.iter().map(|l| pick(&roman, l)).collect(), trans: lines.iter().map(|l| pick(&trans, l)).collect() };
        if complete {
            let _ = std::fs::create_dir_all(&self.dir);
            let _ = std::fs::write(&file, serde_json::to_vec(&e).unwrap_or_default());
        }
        Some(e)
    }

    /// Compute only romanization when SimpMusic already supplied every requested translation.
    /// This avoids calling the fallback translation providers while keeping the usual
    /// romanization service and its on-disk cache as the source of romanized lines.
    pub async fn romanization_only(
        &self,
        cache_key: &str,
        lines: &[String],
        lang: Option<&str>,
        target: &str,
    ) -> Option<Extras> {
        let file = self.dir.join(format!("{}.json", safe_name(&format!("{cache_key}_{target}"))));
        let cached = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Extras>(&bytes).ok())
            .filter(|extras| extras.roman.len() == lines.len());
        let mut roman = cached.map_or_else(|| vec![None; lines.len()], |extras| extras.roman);
        let need_roman: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(index, line)| {
                !line.trim().is_empty() && roman[*index].is_none() && non_latin(line)
            })
            .map(|(index, _)| index)
            .collect();
        if !need_roman.is_empty() {
            let texts: Vec<&str> = need_roman.iter().map(|&index| lines[index].trim()).collect();
            let language = romanization_language(lang, &texts);
            if let Ok(output) = self.romanize(&texts, &language).await {
                for (position, &index) in need_roman.iter().enumerate() {
                    roman[index] = output
                        .get(position)
                        .cloned()
                        .flatten()
                        .filter(|value| !value.eq_ignore_ascii_case(lines[index].trim()));
                }
            }
        }
        Some(Extras { roman, trans: vec![None; lines.len()] })
    }

    /// Unison answers translation and romanization for every line in one request.
    async fn unison(&self, lines: &[&str], lang: Option<&str>, target: &str) -> anyhow::Result<Vec<(Option<String>, Option<String>)>> {
        let mut body = serde_json::json!({ "lines": lines, "to": target });
        if let Some(l) = lang {
            body["from"] = l.into();
        }
        let v: Value = self.http.post(UNISON_TRANSLATE).json(&body).timeout(Duration::from_secs(15)).send().await?.error_for_status()?.json().await?;
        let rows = v["lines"].as_array().ok_or_else(|| anyhow::anyhow!("{}", v["error"].as_str().unwrap_or("no lines")))?;
        anyhow::ensure!(rows.len() == lines.len(), "unison answered {} lines for {}", rows.len(), lines.len());
        Ok(rows
            .iter()
            .map(|r| {
                let t = r["translation"].as_str().filter(|_| r["needsTranslation"].as_bool().unwrap_or(true)).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
                let ro = r["romanization"].as_str().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
                (t, ro)
            })
            .collect())
    }

    async fn call(&self, query: &[(&str, &str)], text: &str) -> anyhow::Result<Value> {
        let mut last = None;
        for (url, client) in ENDPOINTS {
            let mut q = vec![("client", client)];
            q.extend_from_slice(query);
            let resp = self.http.post(url).query(&q).form(&[("q", text)]).timeout(Duration::from_secs(15)).send().await?;
            match resp.error_for_status() {
                Ok(r) => return Ok(r.json().await?),
                Err(e) => last = Some(e),
            }
        }
        Err(last.expect("at least one endpoint").into())
    }

    /// Romanization comes back as one run-on string, so lines are joined with a numeric
    /// separator that survives (`romanizeBatch`).
    async fn romanize(&self, lines: &[&str], lang: &str) -> anyhow::Result<Vec<Option<String>>> {
        let mut sep = "0000".to_owned();
        while lines.iter().any(|l| l.contains(&sep)) {
            sep.push('0');
        }
        let latn = format!("{lang}-Latn");
        let v = self.call(&[("sl", lang), ("tl", &latn), ("dt", "t"), ("dt", "rm")], &lines.join(&format!(" {sep} "))).await?;
        let mut full = String::new();
        for part in v[0].as_array().into_iter().flatten() {
            if let Some(r) = part[3].as_str().or_else(|| part[2].as_str()) {
                full.push_str(r);
            }
        }
        let out: Vec<Option<String>> = full.split(sep.as_str()).map(|s| Some(s.trim().to_owned()).filter(|s| !s.is_empty())).collect();
        anyhow::ensure!(out.len() == lines.len(), "romanization split into {} parts, expected {}", out.len(), lines.len());
        Ok(out)
    }

    /// `translateBatch`'s Google pass: lines joined with a separator Google keeps.
    async fn translate(&self, lines: &[&str], target: &str) -> anyhow::Result<Vec<Option<String>>> {
        let v = self.call(&[("sl", "auto"), ("tl", target), ("dt", "t")], &lines.join(BATCH_SEPARATOR)).await?;
        let text: String = v[0].as_array().into_iter().flatten().filter_map(|s| s[0].as_str()).collect();
        let mut out: Vec<String> = text.split(BATCH_SEPARATOR).map(str::to_owned).collect();
        if out.len() < lines.len() {
            let semi: Vec<String> = text.split(';').filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
            let nl: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
            if semi.len() == lines.len() {
                out = semi;
            } else if nl.len() == lines.len() {
                out = nl;
            } else if out.len() == 1 && lines.len() > 1 {
                anyhow::bail!("translation failed to split: expected {}, got 1", lines.len());
            }
        }
        Ok((0..lines.len()).map(|i| out.get(i).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())).collect())
    }
}

/// Keep the existing provider's romanization and use submitted SimpMusic translations
/// where their timestamps line up. Any unmatched rows retain the existing fallback.
pub(crate) fn merge_simpmusic_translation(
    fallback: Option<Extras>,
    simpmusic: Option<Extras>,
    len: usize,
) -> Option<Extras> {
    let mut extras = fallback.or_else(|| simpmusic.clone())?;
    extras.roman.resize(len, None);
    extras.trans.resize(len, None);
    if let Some(simpmusic) = simpmusic {
        for (index, translation) in simpmusic.trans.into_iter().enumerate().take(len) {
            if translation.as_ref().is_some_and(|text| !text.trim().is_empty()) {
                extras.trans[index] = translation;
            }
        }
    }
    Some(extras)
}

/// Whether the fallback translator is needed for any non-instrumental source line.
pub(crate) fn simpmusic_translation_needs_fallback(
    simpmusic: Option<&Extras>,
    lines: &[String],
) -> bool {
    let Some(simpmusic) = simpmusic else {
        return lines.iter().any(|line| !line.trim().is_empty());
    };
    lines.iter().enumerate().any(|(index, line)| {
        !line.trim().is_empty()
            && !simpmusic
                .trans
                .get(index)
                .and_then(Option::as_deref)
                .is_some_and(|text| !text.trim().is_empty())
    })
}

const SIMPMUSIC_ALIGNMENT_TOLERANCE_MS: u32 = 500;

fn align_simpmusic_translation(
    lines: &[String],
    starts: &[i32],
    translated: &[crate::lyrics::Line],
) -> Option<Vec<Option<String>>> {
    let mut matched = false;
    let aligned = lines.iter().enumerate().map(|(index, source)| {
        if source.trim().is_empty() { return None; }
        let start = *starts.get(index)?;
        let best = translated
            .iter()
            .filter(|line| !line.text.trim().is_empty() && line.start.abs_diff(start) <= SIMPMUSIC_ALIGNMENT_TOLERANCE_MS)
            .min_by_key(|line| line.start.abs_diff(start))?;
        matched = true;
        Some(best.text.clone())
    }).collect::<Vec<_>>();
    matched.then_some(aligned)
}

fn simpmusic_translation_text<'a>(value: &'a Value, target: &str) -> Option<&'a str> {
    let data = value.get("data").unwrap_or(value);
    let target = primary_language(target);
    let row = match data {
        Value::Object(_) => Some(data),
        Value::Array(items) => items.iter().find(|x| x.get("language").and_then(Value::as_str).is_some_and(|l| primary_language(l) == target)),
        _ => None,
    }?;
    if row.get("language").and_then(Value::as_str).is_some_and(|l| primary_language(l) != target) { return None; }
    row.get("translatedLyric")?.as_str().filter(|text| !text.trim().is_empty())
}

fn simpmusic_languages(value: &Value) -> Vec<String> {
    let data = value.get("data").unwrap_or(value);
    let items: Vec<&Value> = match data {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![data],
        _ => vec![],
    };
    items.into_iter().filter_map(|item| item.as_str().or_else(|| item.get("language").and_then(Value::as_str)).map(str::to_owned)).collect()
}

fn primary_language(language: &str) -> String {
    language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase()
}

fn translation_retry_until(status: reqwest::StatusCode, now: Instant) -> Option<Instant> {
    matches!(status, reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS)
        .then(|| now + Duration::from_secs(2 * 60))
}

fn translation_backoff_active(until: Option<Instant>, now: Instant) -> bool {
    until.is_some_and(|until| until > now)
}

fn safe_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect()
}

fn same_lang(a: &str, b: &str) -> bool {
    let base = |s: &str| s.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    base(a) == base(b)
}

/// Languages Google romanizes (`ROMANIZATION_LANGUAGES`).
const ROMANIZATION_LANGUAGES: &[&str] = &["ja", "ko", "zh", "ru", "hi", "ar", "th", "el", "he", "bn", "ta", "te", "ml", "kn", "gu", "pa", "si", "my", "ka", "km", "lo", "uk", "bg", "sr", "fa", "ur"];

/// `resolveRomanizationLanguage`: the lyrics' language if Google romanizes it, else
/// the script most lines are written in.
fn romanization_language(lang: Option<&str>, lines: &[&str]) -> String {
    if let Some(l) = lang.filter(|l| ROMANIZATION_LANGUAGES.iter().any(|r| same_lang(l, r))) {
        return l.to_owned();
    }
    let mut tally: Vec<(&str, usize)> = Vec::new();
    for l in lines {
        if let Some(d) = script_language(l) {
            match tally.iter_mut().find(|(k, _)| *k == d) {
                Some((_, n)) => *n += 1,
                None => tally.push((d, 1)),
            }
        }
    }
    tally.into_iter().max_by_key(|(_, n)| *n).map_or("auto".to_owned(), |(k, _)| k.to_owned())
}

/// `detectNonLatinLanguage`: the language a script points to, in the same order.
#[allow(clippy::single_range_in_vec_init)]
pub fn script_language(s: &str) -> Option<&'static str> {
    let has = |r: &[std::ops::RangeInclusive<u32>]| s.chars().any(|c| r.iter().any(|r| r.contains(&(c as u32))));
    let table: &[(&[std::ops::RangeInclusive<u32>], &str)] = &[
        (&[0x3040..=0x309F, 0x30A0..=0x30FF, 0x31F0..=0x31FF, 0xFF66..=0xFF9F], "ja"),
        (&[0xAC00..=0xD7AF, 0x1100..=0x11FF, 0x3130..=0x318F], "ko"),
        (&[0x4E00..=0x9FFF, 0x3400..=0x4DBF, 0xF900..=0xFAFF, 0x20000..=0x2A6DF], "zh"),
        (&[0x0400..=0x04FF, 0x0500..=0x052F], "ru"),
        (&[0x0900..=0x097F], "hi"),
        (&[0x0600..=0x06FF, 0x0750..=0x077F], "ar"),
        (&[0x0E00..=0x0E7F], "th"),
        (&[0x0370..=0x03FF], "el"),
        (&[0x0590..=0x05FF], "he"),
        (&[0x0980..=0x09FF], "bn"),
        (&[0x0B80..=0x0BFF], "ta"),
        (&[0x0C00..=0x0C7F], "te"),
        (&[0x0D00..=0x0D7F], "ml"),
        (&[0x0C80..=0x0CFF], "kn"),
        (&[0x0A80..=0x0AFF], "gu"),
        (&[0x0A00..=0x0A7F], "pa"),
        (&[0x0D80..=0x0DFF], "si"),
        (&[0x1000..=0x109F], "my"),
        (&[0x10A0..=0x10FF], "ka"),
        (&[0x1780..=0x17FF], "km"),
        (&[0x0E80..=0x0EFF], "lo"),
    ];
    table.iter().find(|(r, _)| has(r)).map(|(_, l)| *l)
}

/// Whether a line has letters outside the Latin script (kana, hangul, Cyrillic, ...).
pub fn non_latin(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic() && !matches!(c as u32, 0..=0x024F | 0x1E00..=0x1EFF | 0x2C60..=0x2C7F | 0xA720..=0xA7FF | 0xFF21..=0xFF5A))
}

#[cfg(test)]
mod simpmusic_translation_tests {
    use super::*;

    async fn mock_server(responses: Vec<(u16, String)>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let mut requests = Vec::new();
            for (status, body) in responses {
                let Ok((mut stream, _)) = listener.accept().await else { break };
                let mut request = vec![0; 4096];
                let read = stream.read(&mut request).await.unwrap_or(0);
                requests.push(String::from_utf8_lossy(&request[..read]).to_ascii_lowercase());
                let reason = if status == 200 { "OK" } else { "Unavailable" };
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

    #[test]
    fn translation_envelope_and_missing_language() {
        let value = serde_json::json!({"success": true, "data": [{"language":"vi", "translatedLyric":"[00:01.00]xin chào"}]});
        assert_eq!(simpmusic_translation_text(&value, "VI"), Some("[00:01.00]xin chào"));
        assert_eq!(simpmusic_translation_text(&value, "fr"), None);
        assert_eq!(simpmusic_translation_text(&serde_json::json!({"data":{}}), "vi"), None);
        let envelope = serde_json::json!({"success": true, "data": {"language":"vi-VN", "translatedLyric":"translated"}});
        assert_eq!(simpmusic_translation_text(&envelope, "VI_vn"), Some("translated"));
        assert_eq!(simpmusic_translation_text(&envelope, "fr"), None);
    }

    #[test]
    fn discovers_language_codes_from_wrappers_and_arrays() {
        assert_eq!(simpmusic_languages(&serde_json::json!({"data":[{"language":"vi-VN"}]})), vec!["vi-VN"]);
        assert!(simpmusic_languages(&serde_json::json!({"data":null})).is_empty());
        assert_eq!(primary_language("PT_br"), "pt");
    }

    #[tokio::test]
    async fn discovers_and_fetches_translated_endpoint_envelope() {
        let dir = std::env::temp_dir().join(format!("ytm-simpmusic-envelope-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (base, server) = mock_server(vec![
            (200, r#"{"data":[{"language":"vi-VN"}]}"#.into()),
            (200, r#"{"success":true,"data":{"language":"vi-VN","translatedLyric":"[00:01.00]xin chao"}}"#.into()),
        ]).await;
        let client = Client::new(reqwest::Client::new(), &dir);
        let extras = client
            .simpmusic_translation_at(&base, "video", "VI_vn", &["hello".into()], &[1_000], Instant::now())
            .await
            .unwrap();
        assert_eq!(extras.trans, vec![Some("xin chao".into())]);
        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("get /v1/translated/video "));
        assert!(requests[1].starts_with("get /v1/translated/video/vi "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn successful_simpmusic_translation_is_cached_by_video_and_language() {
        let dir = std::env::temp_dir().join(format!("ytm-simpmusic-translation-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (base, server) = mock_server(vec![
            (200, r#"{"data":[{"language":"vi"}]}"#.into()),
            (200, r#"{"data":{"language":"vi","translatedLyric":"[00:01.00]xin chao"}}"#.into()),
        ]).await;
        let client = Client::new(reqwest::Client::new(), &dir);
        let lines = ["hello".to_owned()];
        let starts = [1_000];
        let first = client.simpmusic_translation_at(&base, "video", "VI_vn", &lines, &starts, Instant::now()).await.unwrap();
        let second = client.simpmusic_translation_at("http://127.0.0.1:9", "video", "VI_vn", &lines, &starts, Instant::now()).await.unwrap();
        assert_eq!(first.trans, second.trans);
        assert!(client.simpmusic_translation_cache_file("video", "VI_vn").exists());
        assert!(!client.simpmusic_translation_cache_file("video", "vi").exists());
        assert_eq!(server.await.unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn missing_translation_and_endpoint_errors_fall_through() {
        let (base, server) = mock_server(vec![(200, r#"{"data":[]}"#.into())]).await;
        let client = Client::new(reqwest::Client::new(), Path::new("unused-simpmusic-test-dir"));
        assert!(client.simpmusic_translation_at(&base, "video", "fr", &["hello".into()], &[1_000], Instant::now()).await.is_none());
        assert_eq!(server.await.unwrap().len(), 1);

        for response in [
            (403, String::new()),
            (429, String::new()),
            (200, "invalid-json".into()),
        ] {
            let (base, server) = mock_server(vec![response]).await;
            let client = Client::new(reqwest::Client::new(), Path::new("unused-simpmusic-test-dir"));
            assert!(client.simpmusic_translation_at(&base, "video", "vi", &["hello".into()], &[1_000], Instant::now()).await.is_none());
            let _ = server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn translation_backoff_prevents_repeated_403_and_429_requests() {
        for status in [403, 429] {
            let (base, server) = mock_server(vec![(status, String::new())]).await;
            let client = Client::new(reqwest::Client::new(), Path::new("unused-simpmusic-test-dir"));
            let now = Instant::now();
            assert!(client.simpmusic_translation_at(&base, "video", "vi", &["hello".into()], &[1_000], now).await.is_none());
            assert!(client.simpmusic_translation_at(&base, "video", "vi", &["hello".into()], &[1_000], now + Duration::from_secs(1)).await.is_none());
            assert_eq!(server.await.unwrap().len(), 1);
            assert!(translation_backoff_active(*client.simpmusic_unavailable_until.lock().unwrap(), now));
        }
    }

    #[tokio::test]
    async fn translated_endpoint_access_limits_also_start_backoff() {
        for status in [403, 429] {
            let (base, server) = mock_server(vec![
                (200, r#"{"data":[{"language":"vi"}]}"#.into()),
                (status, String::new()),
            ]).await;
            let client = Client::new(reqwest::Client::new(), Path::new("unused-simpmusic-test-dir"));
            let now = Instant::now();
            assert!(client.simpmusic_translation_at(&base, "video", "vi", &["hello".into()], &[1_000], now).await.is_none());
            assert!(client.simpmusic_translation_at(&base, "video", "vi", &["hello".into()], &[1_000], now + Duration::from_secs(1)).await.is_none());
            assert_eq!(server.await.unwrap().len(), 2);
            assert!(translation_backoff_active(*client.simpmusic_unavailable_until.lock().unwrap(), now));
        }

        let client = Client::new(reqwest::Client::new(), Path::new("unused-simpmusic-test-dir"));
        assert!(client.simpmusic_translation_at("http://127.0.0.1:9", "video", "vi", &["hello".into()], &[1_000], Instant::now()).await.is_none());
    }

    #[test]
    fn non_lrc_translation_is_not_attached_by_position() {
        let lines = vec!["source".to_owned()];
        let mapped = crate::lyrics::parse_lrc("translation without timestamps", 0);
        assert!(align_simpmusic_translation(&lines, &[1_000], &mapped).is_none());
    }

    #[test]
    fn translations_align_by_time_and_skip_instrumental_lines() {
        let lines = vec![String::new(), "second source".into(), "first source".into()];
        let translated = crate::lyrics::parse_lrc("[00:02.00]second\n[00:01.00]first", 0);
        let aligned = align_simpmusic_translation(&lines, &[0, 2_000, 1_000], &translated).unwrap();
        assert_eq!(aligned, [None, Some("second".into()), Some("first".into())]);
        let too_far = crate::lyrics::parse_lrc("[00:03.00]unmatched", 0);
        assert!(align_simpmusic_translation(&["source".into()], &[1_000], &too_far).is_none());
    }

    #[test]
    fn simpmusic_translation_keeps_fallback_romanization() {
        let fallback = Extras { roman: vec![Some("romaji".into()), None], trans: vec![Some("fallback".into()), None] };
        let simpmusic = Extras { roman: vec![None, None], trans: vec![None, Some("submitted".into())] };
        let merged = merge_simpmusic_translation(Some(fallback), Some(simpmusic), 2).unwrap();
        assert_eq!(merged.roman, [Some("romaji".into()), None]);
        assert_eq!(merged.trans, [Some("fallback".into()), Some("submitted".into())]);
    }

    #[test]
    fn complete_simpmusic_translation_skips_fallback_but_missing_lines_use_it() {
        let lines = vec!["first source".into(), String::new(), "last source".into()];
        let complete = Extras {
            roman: vec![None; 3],
            trans: vec![Some("first translation".into()), None, Some("last translation".into())],
        };
        assert!(!simpmusic_translation_needs_fallback(Some(&complete), &lines));
        assert!(simpmusic_translation_needs_fallback(None, &lines));

        let partial = Extras {
            roman: vec![None; 3],
            trans: vec![Some("first translation".into()), None, None],
        };
        assert!(simpmusic_translation_needs_fallback(Some(&partial), &lines));
        assert!(!simpmusic_translation_needs_fallback(None, &[String::new()]));
    }
}
