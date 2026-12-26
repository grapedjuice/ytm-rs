//! Romanization and translation of lyric lines, the way the better-lyrics extension gets
//! them (translation.ts): Unison's translate endpoint first, which answers both at once,
//! then Google Translate's keyless `gtx` endpoint for whatever is still missing. Lyrics
//! that ship their own (Apple-style TTML) use those instead; see the renderer.
//! Results are cached on disk per song, source and target language, in `translations/`:
//! the least recently used go when the folder passes `CAP`, and any left unused for `TTL`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const UNISON_TRANSLATE: &str = "https://unison.betterlyrics.org/translate";
const SIMPMUSIC_API: &str = "https://api-lyrics.simpmusic.org";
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
    /// Fingerprint of the lines these were made from. The same song can be shown from a
    /// different source (a custom pick) with the same number of lines, and that source's
    /// translation must not be served in its place.
    #[serde(default)]
    pub lines_hash: u64,
}

/// The folder's size, past which the least recently used entries go.
const CAP: u64 = 25 * 1024 * 1024;
/// An entry unused this long goes (seconds).
const TTL: u64 = 28 * 24 * 60 * 60;
/// The folder is trimmed after this many writes, and when the app starts.
const SWEEP_EVERY: u32 = 25;

pub struct Client {
    http: reqwest::Client,
    dir: PathBuf,
    simpmusic_unavailable: std::sync::Mutex<Option<Instant>>,
    writes: AtomicU32,
}

impl Client {
    pub fn new(http: reqwest::Client, data_dir: &Path) -> Self {
        let dir = data_dir.join("translations");
        let startup = dir.clone();
        std::thread::spawn(move || sweep(&startup, SystemTime::now(), CAP));
        Self { http, dir, simpmusic_unavailable: Default::default(), writes: AtomicU32::new(0) }
    }

    /// The kept extras in `file` if they were made from these lines, marking it as used.
    /// One unused for `TTL` is deleted instead.
    fn load(&self, file: &Path, hash: u64, len: usize, now: SystemTime) -> Option<Extras> {
        if expired(&std::fs::metadata(file).ok()?, now) {
            let _ = std::fs::remove_file(file);
            return None;
        }
        let e = serde_json::from_slice::<Extras>(&std::fs::read(file).ok()?).ok()?;
        if e.roman.len() != len || e.lines_hash != hash {
            return None;
        }
        crate::cache::touch(file);
        Some(e)
    }

    fn store(&self, file: &Path, e: &Extras, now: SystemTime) {
        if let Err(err) = crate::cache::write_atomic(file, &serde_json::to_vec(e).unwrap_or_default()) {
            log::warn!("translations: couldn't write {}: {err}", file.display());
        }
        if self.writes.fetch_add(1, Ordering::Relaxed) % SWEEP_EVERY == SWEEP_EVERY - 1 {
            sweep(&self.dir, now, CAP);
        }
    }

    /// Romanization (non-Latin lines only) and translation into `target` for `lines`.
    /// `cache_key` names the song and source; `lang` is the language the lyrics say they're in.
    pub async fn extras(&self, cache_key: &str, lines: &[String], lang: Option<&str>, target: &str, translate: bool) -> Option<Extras> {
        // A romanization-only result must not satisfy a later request for translations.
        let suffix = if translate { "" } else { "_roman_only" };
        let file = self.dir.join(format!("{}.json", safe_name(&format!("{cache_key}_{target}{suffix}"))));
        let hash = lines_hash(lines);
        if let Some(e) = self.load(&file, hash, lines.len(), SystemTime::now()) {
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
        if translate && !need_trans.is_empty() && lang.is_none_or(|l| !same_lang(l, target) || need_trans.iter().any(|&i| non_latin(uniq[i]))) {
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
        let e = Extras {
            roman: lines.iter().map(|l| pick(&roman, l)).collect(),
            trans: lines.iter().map(|l| pick(&trans, l)).collect(),
            lines_hash: hash,
        };
        if complete {
            self.store(&file, &e, SystemTime::now());
        }
        Some(e)
    }

    /// Submitted translations from SimpMusic, aligned to the source by start time.
    pub async fn simpmusic(&self, video_id: &str, target: &str, lines: &[String], starts: &[i32]) -> Option<Extras> {
        if video_id.is_empty() || lines.is_empty() {
            return None;
        }
        let target = target.split(['-', '_']).next().unwrap_or(target).to_lowercase();
        let base = std::env::var("YTM_SIMPMUSIC_API").unwrap_or_else(|_| SIMPMUSIC_API.to_owned());
        let now = Instant::now();
        if self.simpmusic_unavailable.lock().unwrap().is_some_and(|until| until > now) {
            return None;
        }
        let key = format!("simpmusic_{video_id}_{target}");
        let file = self.dir.join(format!("{}.json", safe_name(&key)));
        let hash = lines_hash(lines);
        if let Some(extras) = self.load(&file, hash, lines.len(), SystemTime::now()) {
            return Some(extras);
        }

        let user_agent = concat!("ytm-rs/", env!("CARGO_PKG_VERSION"), " (https://github.com/grapedjuice/ytm-rs)");
        let languages: Value = match self.http
            .get(format!("{}/v1/translated/{}", base.trim_end_matches('/'), video_id))
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(Duration::from_secs(3))
            .send()
            .await
        {
            Ok(response) => {
                if matches!(response.status(), reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS) {
                    *self.simpmusic_unavailable.lock().unwrap() = Some(now + Duration::from_secs(2 * 60));
                    return None;
                }
                match response.error_for_status() {
                    Ok(response) => match response.json::<Value>().await {
                        Ok(value) => value,
                        Err(_) => return None,
                    },
                    Err(_) => return None,
                }
            }
            Err(_) => return None,
        };
        let available = envelope_items(&languages)
            .iter()
            .filter_map(|item| item.get("language").and_then(Value::as_str))
            .any(|language| same_lang(language, &target));
        if !available {
            return None;
        }

        let translated: Value = match self.http
            .get(format!("{}/v1/translated/{}/{}", base.trim_end_matches('/'), video_id, target))
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(Duration::from_secs(3))
            .send()
            .await
        {
            Ok(response) => {
                if matches!(response.status(), reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS) {
                    *self.simpmusic_unavailable.lock().unwrap() = Some(now + Duration::from_secs(2 * 60));
                    return None;
                }
                match response.error_for_status() {
                    Ok(response) => match response.json::<Value>().await {
                        Ok(value) => value,
                        Err(_) => return None,
                    },
                    Err(_) => return None,
                }
            }
            Err(_) => return None,
        };
        let text = envelope_object(&translated)
            .and_then(|object| object.get("translatedLyric").and_then(Value::as_str))?;
        let translated = crate::lyrics::parse_lrc(text, 0);
        let mut trans = vec![None; lines.len()];
        for (index, line) in lines.iter().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let start = starts.get(index).copied().unwrap_or(0);
            let translation = translated.iter().find(|candidate| {
                candidate.start.abs_diff(start) <= 500
                    && !candidate.text.trim().is_empty()
            }).map(|candidate| candidate.text.trim().to_owned());
            trans[index] = translation;
        }
        let extras = Extras { roman: vec![None; lines.len()], trans, lines_hash: hash };
        self.store(&file, &extras, SystemTime::now());
        Some(extras)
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

/// Whether an entry last used at its modified time has gone unused for `TTL`.
fn expired(meta: &std::fs::Metadata, now: SystemTime) -> bool {
    meta.modified().ok().and_then(|m| now.duration_since(m).ok()).is_some_and(|age| age.as_secs() >= TTL)
}

/// Delete entries unused for `TTL`, then the least recently used until the folder is within `cap`.
fn sweep(dir: &Path, now: SystemTime, cap: u64) {
    let (evicted, total) = crate::cache::trim(dir, ".json", cap, |_, meta| expired(meta, now));
    if evicted > 0 {
        log::info!("translations: evicted {evicted} least recently used entries, {total} bytes left");
    }
}

fn safe_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect()
}

/// A fingerprint of the exact lines extras were made from, so a cached set is only ever
/// reused for the same lyrics.
fn lines_hash(lines: &[String]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lines.len().hash(&mut h);
    for l in lines {
        l.hash(&mut h);
    }
    h.finish()
}

fn same_lang(a: &str, b: &str) -> bool {
    let base = |s: &str| s.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    base(a) == base(b)
}

fn envelope_items(value: &Value) -> Vec<&Value> {
    value.get("data").and_then(Value::as_array).into_iter().flatten().collect()
}

fn envelope_object(value: &Value) -> Option<&serde_json::Map<String, Value>> {
    value.get("data").and_then(Value::as_object)
        .or_else(|| value.as_object())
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
mod tests {
    use super::*;

    fn client(name: &str) -> Client {
        let dir = std::env::temp_dir().join(format!("ytm-rs-translations-test-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        Client { http: reqwest::Client::new(), dir, simpmusic_unavailable: Default::default(), writes: AtomicU32::new(0) }
    }

    fn extras(lines: &[String]) -> Extras {
        Extras { roman: vec![None; lines.len()], trans: lines.iter().map(|l| Some(format!("{l}!"))).collect(), lines_hash: lines_hash(lines) }
    }

    fn used_at(path: &Path, secs_ago: u64) {
        let f = std::fs::File::options().write(true).open(path).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(secs_ago)).unwrap();
    }

    #[test]
    fn a_write_lands_whole_and_leaves_no_spare() {
        let c = client("atomic");
        let lines = vec!["la".to_owned()];
        let file = c.dir.join("song.json");
        c.store(&file, &extras(&lines), SystemTime::now());
        // A leftover of a write that never finished goes at the next sweep, once it's old.
        let spare = c.dir.join("old.json.123.4.tmp");
        std::fs::write(&spare, b"half").unwrap();
        used_at(&spare, 10 * 60);
        sweep(&c.dir, SystemTime::now(), CAP);
        let names: Vec<String> = std::fs::read_dir(&c.dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["song.json"]);
        assert_eq!(c.load(&file, lines_hash(&lines), 1, SystemTime::now()).unwrap().trans[0].as_deref(), Some("la!"));
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn entries_unused_for_the_ttl_go() {
        let c = client("ttl");
        let lines = vec!["la".to_owned()];
        let (old, fresh) = (c.dir.join("old.json"), c.dir.join("fresh.json"));
        c.store(&old, &extras(&lines), SystemTime::now());
        c.store(&fresh, &extras(&lines), SystemTime::now());
        used_at(&old, TTL + 60);
        used_at(&fresh, TTL - 60);
        sweep(&c.dir, SystemTime::now(), CAP);
        assert!(!old.exists() && fresh.exists());
        // Met on a read before a sweep, an expired one is a miss and is deleted.
        used_at(&fresh, TTL + 60);
        assert!(c.load(&fresh, lines_hash(&lines), 1, SystemTime::now()).is_none());
        assert!(!fresh.exists());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn a_read_keeps_an_entry_from_being_evicted() {
        let c = client("lru");
        let lines = vec!["la".repeat(500)];
        let files: Vec<PathBuf> = ["a", "b", "c"].iter().map(|n| c.dir.join(format!("{n}.json"))).collect();
        for (i, f) in files.iter().enumerate() {
            c.store(f, &extras(&lines), SystemTime::now());
            // Used an hour apart: a first, c last.
            used_at(f, 3600 * (3 - i as u64));
        }
        // Reading a makes it the most recently used.
        assert!(c.load(&files[0], lines_hash(&lines), 1, SystemTime::now()).is_some());
        let one = std::fs::metadata(&files[0]).unwrap().len();
        // Room for two: b, now the least recently used, goes.
        sweep(&c.dir, SystemTime::now(), 2 * one);
        assert!(files[0].exists() && !files[1].exists() && files[2].exists());
        // Room for one: then c.
        sweep(&c.dir, SystemTime::now(), one);
        assert!(files[0].exists() && !files[2].exists());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn writes_trim_the_folder_every_so_often() {
        let c = client("every");
        let lines = vec!["la".to_owned()];
        let stale = c.dir.join("stale.json");
        c.store(&stale, &extras(&lines), SystemTime::now());
        used_at(&stale, TTL + 60);
        for i in 1..SWEEP_EVERY - 1 {
            c.store(&c.dir.join(format!("{i}.json")), &extras(&lines), SystemTime::now());
        }
        assert!(stale.exists());
        c.store(&c.dir.join("last.json"), &extras(&lines), SystemTime::now());
        assert!(!stale.exists());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn a_cache_entry_only_matches_the_lines_it_was_made_from() {
        let a = vec!["one".to_owned(), "two".to_owned()];
        let b = vec!["một".to_owned(), "hai".to_owned()];
        assert_eq!(lines_hash(&a), lines_hash(&a.clone()));
        // Same line count, different lyrics (another source for the same song): not the same.
        assert_ne!(lines_hash(&a), lines_hash(&b));
        // Same lyrics with one line moved: not the same either.
        let swapped = vec!["two".to_owned(), "one".to_owned()];
        assert_ne!(lines_hash(&a), lines_hash(&swapped));
    }
}
