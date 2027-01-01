//! Romanization and translation of lyric lines, the way the better-lyrics extension gets
//! them (translation.ts): Unison's translate endpoint first, which answers both at once,
//! then Google Translate's keyless `gtx` endpoint for whatever is still missing. Lyrics
//! that ship their own (Apple-style TTML) use those instead; see the renderer. Japanese
//! lines are romanized on this computer when the dictionary for it is here (japanese.rs),
//! and go online only when it can't read them.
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
    /// Source language detected while translating (for fallback target selection and the
    /// languages left untranslated, when the lyrics provider omitted or misreported its
    /// language metadata).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_lang: Option<String>,
}

impl Extras {
    /// What's missing here comes from `had`, made from the same lines.
    fn fill_from(&mut self, had: Extras) {
        for (now, had) in self.roman.iter_mut().zip(had.roman).chain(self.trans.iter_mut().zip(had.trans)) {
            *now = now.take().or(had);
        }
    }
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
    data_dir: PathBuf,
    writes: AtomicU32,
}

impl Client {
    pub fn new(http: reqwest::Client, data_dir: &Path) -> Self {
        let dir = data_dir.join("translations");
        let startup = dir.clone();
        std::thread::spawn(move || sweep(&startup, SystemTime::now(), CAP));
        Self { http, dir, simpmusic_unavailable: Default::default(), data_dir: data_dir.to_owned(), writes: AtomicU32::new(0) }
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
    /// When `fallback_target` is set and the lyrics turn out to already be in `target`
    /// (even if `lang` is missing or wrong), retries with `fallback_target` and returns
    /// the language actually used alongside the extras. `detect`: the listener goes by the
    /// detected language, so an entry cached before it was kept is asked for again.
    #[allow(clippy::too_many_arguments)]
    pub async fn extras(&self, cache_key: &str, lines: &[String], lang: Option<&str>, target: &str, fallback_target: Option<&str>, roman: bool, translate: bool, detect: bool) -> Option<(String, Extras)> {
        let fallback = translate.then_some(fallback_target).flatten().filter(|fb| !fb.is_empty() && !same_lang(fb, target));
        let first = self.extras_once(cache_key, lines, lang, target, fallback.is_some(), roman, translate, detect).await?;
        if let Some(fb) = fallback
            && first.detected_lang.as_deref().is_some_and(|d| same_lang(d, target))
        {
            let retry_lang = first.detected_lang.as_deref().or(lang);
            // One that came back without a translation (offline, say) doesn't take away what
            // the first found, nor does one without the romanization.
            if let Some(mut second) = self.extras_once(cache_key, lines, retry_lang, fb, false, roman, translate, false).await
                && second.trans.iter().any(Option::is_some)
            {
                for (r, had) in second.roman.iter_mut().zip(first.roman) {
                    *r = r.take().or(had);
                }
                second.detected_lang = second.detected_lang.or(first.detected_lang);
                return Some((fb.to_owned(), second));
            }
        }
        Some((target.to_owned(), first))
    }

    #[allow(clippy::too_many_arguments)]
    async fn extras_once(&self, cache_key: &str, lines: &[String], lang: Option<&str>, target: &str, redetect: bool, roman: bool, translate: bool, detect: bool) -> Option<Extras> {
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
        let ja = crate::japanese::japanese_lines(lang, &uniq);
        let local = self.japanese(&uniq, &ja, roman).await;
        let pick = |table: &[Option<String>], l: &str| uniq.iter().position(|u| *u == l.trim()).and_then(|i| table[i].clone());
        // A result with only one of the two must not satisfy a later request for both.
        let suffix = match (roman, translate) {
            (true, true) => "",
            (_, false) => "_roman_only",
            (false, true) => "_trans_only",
        };
        let file = self.dir.join(format!("{}.json", safe_name(&format!("{cache_key}_{target}{suffix}"))));
        let hash = lines_hash(lines);
        let mut cached = self.load(&file, hash, lines.len(), SystemTime::now());
        if let Some(e) = &mut cached {
            // Entries cached before detected_lang existed have no way to say whether empty
            // translations meant the lyrics were already in `target`.
            let stale = translate && e.detected_lang.is_none() && (detect || (redetect && e.trans.iter().all(Option::is_none)));
            if !stale {
                // Over what an older version (or a run without the dictionary) got online.
                for (r, l) in e.roman.iter_mut().zip(lines) {
                    if let Some(j) = pick(&local, l) {
                        *r = Some(j);
                    }
                }
                return cached;
            }
        }
        let romanize = roman;
        let mut roman: Vec<Option<String>> = local;
        let mut trans: Vec<Option<String>> = vec![None; uniq.len()];
        let mut detected_lang: Option<String> = None;
        let mut unison_unneeded = false;
        let mut complete = true;

        // Without a translation, only the lines that weren't read here go online.
        let ask: Vec<usize> = (0..uniq.len()).filter(|&i| translate || (roman[i].is_none() && non_latin(uniq[i]))).collect();
        if !ask.is_empty() {
            let texts: Vec<&str> = ask.iter().map(|&i| uniq[i]).collect();
            match self.unison(&texts, lang, target).await {
                Ok((rows, all_unneeded, named)) => {
                    unison_unneeded = translate && all_unneeded;
                    // Naming `target` while some lines did need translating doesn't settle it.
                    detected_lang = named.filter(|l| translate && !same_lang(l, target));
                    for (&i, (t, r)) in ask.iter().zip(rows) {
                        if let Some(t) = t.filter(|t| !t.eq_ignore_ascii_case(uniq[i])) {
                            trans[i] = Some(t);
                        }
                        if let Some(r) = r.filter(|r| roman[i].is_none() && non_latin(uniq[i]) && !r.eq_ignore_ascii_case(uniq[i])) {
                            roman[i] = Some(r);
                        }
                    }
                }
                Err(e) => log::info!("unison translate: {e:#}"),
            }
        }

        // Google for the rest.
        let need_roman: Vec<usize> = (0..uniq.len()).filter(|&i| roman[i].is_none() && non_latin(uniq[i])).collect();
        if romanize && !need_roman.is_empty() {
            let texts: Vec<&str> = need_roman.iter().map(|&i| uniq[i]).collect();
            // Kanji alone looks Chinese; the rest of the song says it's Japanese.
            let rl = if need_roman.iter().all(|&i| ja[i]) { "ja".to_owned() } else { romanization_language(lang, &texts) };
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
        if unison_unneeded && trans.iter().all(Option::is_none) {
            detected_lang = Some(target.to_owned());
        } else if translate && !need_trans.is_empty() && lang.is_none_or(|l| !same_lang(l, target) || need_trans.iter().any(|&i| non_latin(uniq[i]))) {
            // Non-Latin lines first, like the extension, so one language leads detection.
            let mut order = need_trans.clone();
            order.sort_by_key(|&i| !non_latin(uniq[i]));
            let texts: Vec<&str> = order.iter().map(|&i| uniq[i]).collect();
            match self.translate(&texts, target).await {
                Ok((out, detected)) => {
                    // A few lines Unison left as they are (names, "la la") don't say what
                    // the song is in.
                    detected_lang = detected.filter(|_| speaks_for_song(need_trans.len(), uniq.len())).or(detected_lang);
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

        let mut e = Extras {
            roman: lines.iter().map(|l| pick(&roman, l)).collect(),
            trans: lines.iter().map(|l| pick(&trans, l)).collect(),
            lines_hash: hash,
            detected_lang,
        };
        if complete {
            self.store(&file, &e, SystemTime::now());
        } else if let Some(had) = cached {
            // Offline, say: what was cached is better than nothing.
            e.fill_from(had);
        }
        Some(e)
    }

    /// Submitted translations from SimpMusic, aligned to the source by start time.
    pub async fn simpmusic(&self, video_id: &str, target: &str, lines: &[String], starts: &[i32]) -> Option<Extras> {
        let base = std::env::var("YTM_SIMPMUSIC_API").unwrap_or_else(|_| SIMPMUSIC_API.to_owned());
        self.simpmusic_at(video_id, target, lines, starts, &base).await
    }

    async fn simpmusic_at(&self, video_id: &str, target: &str, lines: &[String], starts: &[i32], base: &str) -> Option<Extras> {
        if video_id.is_empty() || lines.is_empty() {
            return None;
        }
        let target = target.split(['-', '_']).next().unwrap_or(target).to_lowercase();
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

        let user_agent = crate::lyrics::SIMPMUSIC_USER_AGENT;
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
        let extras = Extras { roman: vec![None; lines.len()], trans, lines_hash: hash, detected_lang: None };
        self.store(&file, &extras, SystemTime::now());
        Some(extras)
    }

    /// Rōmaji for the Japanese lines (`ja`), read on this computer; `None` for the rest,
    /// and for all of them while the dictionary isn't here.
    async fn japanese(&self, lines: &[&str], ja: &[bool], fetch: bool) -> Vec<Option<String>> {
        let reader = if ja.contains(&true) { crate::japanese::reader(&self.http, &self.data_dir, fetch).await } else { None };
        let Some(reader) = reader else { return vec![None; lines.len()] };
        lines.iter().zip(ja).map(|(l, &ja)| ja.then(|| reader.romanize(l)).flatten().filter(|r| !r.eq_ignore_ascii_case(l))).collect()
    }

    /// Unison answers translation and romanization for every line in one request.
    async fn unison(&self, lines: &[&str], lang: Option<&str>, target: &str) -> anyhow::Result<(Vec<UnisonRow>, bool, Option<String>)> {
        let mut body = serde_json::json!({ "lines": lines, "to": target });
        if let Some(l) = lang {
            body["from"] = l.into();
        }
        let v: Value = self.http.post(UNISON_TRANSLATE).json(&body).timeout(Duration::from_secs(15)).send().await?.error_for_status()?.json().await?;
        let (rows, all_unneeded) = parse_unison_rows(&v, lines.len())?;
        Ok((rows, all_unneeded, named_lang(&v["detectedLang"])))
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
    async fn translate(&self, lines: &[&str], target: &str) -> anyhow::Result<(Vec<Option<String>>, Option<String>)> {
        let v = self.call(&[("sl", "auto"), ("tl", target), ("dt", "t")], &lines.join(BATCH_SEPARATOR)).await?;
        parse_google_translate(&v, lines.len())
    }
}

/// Whether the language found in `asked` of a song's `all` lines is the song's: they're most of it.
fn speaks_for_song(asked: usize, all: usize) -> bool {
    asked * 2 > all
}

type UnisonRow = (Option<String>, Option<String>);

/// The source language a service names in its answer, if it does.
fn named_lang(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto")).map(str::to_owned)
}

fn parse_unison_rows(v: &Value, expected: usize) -> anyhow::Result<(Vec<UnisonRow>, bool)> {
    let rows = v["lines"].as_array().ok_or_else(|| anyhow::anyhow!("{}", v["error"].as_str().unwrap_or("no lines")))?;
    anyhow::ensure!(rows.len() == expected, "unison answered {} lines for {}", rows.len(), expected);
    let all_unneeded = !rows.is_empty() && rows.iter().all(|r| r["needsTranslation"].as_bool() == Some(false));
    let parsed = rows
        .iter()
        .map(|r| {
            let t = r["translation"].as_str().filter(|_| r["needsTranslation"].as_bool().unwrap_or(true)).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
            let ro = r["romanization"].as_str().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
            (t, ro)
        })
        .collect();
    Ok((parsed, all_unneeded))
}

fn parse_google_translate(v: &Value, expected: usize) -> anyhow::Result<(Vec<Option<String>>, Option<String>)> {
    let text: String = v[0].as_array().into_iter().flatten().filter_map(|s| s[0].as_str()).collect();
    let mut out: Vec<String> = text.split(BATCH_SEPARATOR).map(str::to_owned).collect();
    if out.len() < expected {
        let semi: Vec<String> = text.split(';').filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
        let nl: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
        if semi.len() == expected {
            out = semi;
        } else if nl.len() == expected {
            out = nl;
        } else if out.len() == 1 && expected > 1 {
            anyhow::bail!("translation failed to split: expected {}, got 1", expected);
        }
    }
    Ok(((0..expected).map(|i| out.get(i).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())).collect(), named_lang(&v[2])))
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

/// The script most lines are written in, when any line uses a script `script_language` knows.
pub fn dominant_script_language<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    let mut tally: Vec<(&str, usize)> = Vec::new();
    for l in lines {
        if let Some(d) = script_language(l) {
            match tally.iter_mut().find(|(k, _)| *k == d) {
                Some((_, n)) => *n += 1,
                None => tally.push((d, 1)),
            }
        }
    }
    tally.into_iter().max_by_key(|(_, n)| *n).map(|(k, _)| k)
}

/// `resolveRomanizationLanguage`: the lyrics' language if Google romanizes it, else
/// the script most lines are written in.
fn romanization_language(lang: Option<&str>, lines: &[&str]) -> String {
    if let Some(l) = lang.filter(|l| ROMANIZATION_LANGUAGES.iter().any(|r| same_lang(l, r))) {
        return l.to_owned();
    }
    dominant_script_language(lines.iter().copied()).unwrap_or("auto").to_owned()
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
        Client { http: reqwest::Client::new(), dir: dir.clone(), data_dir: dir, simpmusic_unavailable: Default::default(), writes: AtomicU32::new(0) }
    }

    async fn simpmusic_server(responses: &[&'static str]) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let responses = responses.to_vec();
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for body in responses {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = vec![0; 4096];
                let size = socket.read(&mut bytes).await.unwrap();
                requests.push(String::from_utf8_lossy(&bytes[..size]).into_owned());
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        (format!("http://{address}"), server)
    }

    #[tokio::test]
    async fn simpmusic_translation_requests_use_required_user_agent() {
        let (base, server) = simpmusic_server(&[
            r#"{"data":[{"language":"es"}]}"#,
            r#"{"data":{"translatedLyric":"[00:00.00]hola"}}"#,
        ]).await;
        let client = client(&format!("simpmusic-ua-{}", std::process::id()));
        let result = client
            .simpmusic_at("video", "es", &["hello".to_owned()], &[0], &base)
            .await
            .unwrap();
        assert_eq!(result.trans, [Some("hola".to_owned())]);
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].to_ascii_lowercase().contains("get /v1/translated/video "));
        assert!(requests[1].to_ascii_lowercase().contains("get /v1/translated/video/es "));
        assert!(requests.iter().all(|request| request.contains("user-agent: SimpMusicLyrics/1.0\r\n")));
    }

    fn extras(lines: &[String]) -> Extras {
        Extras { roman: vec![None; lines.len()], trans: lines.iter().map(|l| Some(format!("{l}!"))).collect(), lines_hash: lines_hash(lines), detected_lang: None }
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

    #[test]
    fn unison_reports_when_every_line_skips_translation() {
        let same_lang = serde_json::json!({
            "lines": [
                { "translation": "Hallo", "needsTranslation": false },
                { "translation": "Welt", "needsTranslation": false }
            ]
        });
        let (rows, all_unneeded) = parse_unison_rows(&same_lang, 2).unwrap();
        assert!(all_unneeded);
        assert!(rows.iter().all(|(t, _)| t.is_none()));

        let mixed = serde_json::json!({
            "lines": [
                { "translation": "Hello", "needsTranslation": true },
                { "translation": "Welt", "needsTranslation": false }
            ]
        });
        let (rows, all_unneeded) = parse_unison_rows(&mixed, 2).unwrap();
        assert!(!all_unneeded);
        assert_eq!(rows[0].0.as_deref(), Some("Hello"));
    }

    #[test]
    fn a_fallback_that_fails_keeps_what_the_first_pass_found() {
        let c = client("fallback-fails");
        std::fs::create_dir_all(&c.dir).unwrap();
        let lines = vec!["Привет".to_owned(), "Hello".to_owned()];
        let store = |lang: &str, roman: Option<&str>, trans: Option<&str>| {
            let e = Extras { roman: vec![roman.map(Into::into), None], trans: vec![None, trans.map(Into::into)], lines_hash: lines_hash(&lines), detected_lang: Some("ru".into()) };
            c.store(&c.dir.join(format!("{}.json", safe_name(&format!("s_{lang}")))), &e, SystemTime::now());
        };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let ask = || rt.block_on(c.extras("s", &lines, Some("ru"), "ru", Some("en"), true, true, false)).unwrap();

        store("ru", Some("Privet"), Some("Привет"));
        store("en", None, None);
        let (used, got) = ask();
        assert_eq!((used.as_str(), got.roman[0].as_deref(), got.trans[1].as_deref()), ("ru", Some("Privet"), Some("Привет")));

        store("en", None, Some("Hi"));
        let (used, got) = ask();
        assert_eq!((used.as_str(), got.roman[0].as_deref(), got.trans[1].as_deref()), ("en", Some("Privet"), Some("Hi")));
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn a_few_leftover_lines_dont_say_what_the_song_is_in() {
        // An English song put into German, two lines left that read the same in both.
        assert!(!speaks_for_song(2, 30));
        assert!(!speaks_for_song(15, 30));
        // A German song with an English line or two, or Unison not answering at all.
        assert!(speaks_for_song(28, 30));
        assert!(speaks_for_song(1, 1));
    }

    #[test]
    fn google_translate_returns_detected_source_language() {
        let resp = serde_json::json!([
            [["Ich liebe dich\n\n;\n\nUnd du"]],
            null,
            "de"
        ]);
        let (out, detected) = parse_google_translate(&resp, 2).unwrap();
        assert_eq!(out, [Some("Ich liebe dich".to_owned()), Some("Und du".to_owned())]);
        assert_eq!(detected.as_deref(), Some("de"));

        let auto = serde_json::json!([[["Hello"]], null, "auto"]);
        let (_, detected) = parse_google_translate(&auto, 1).unwrap();
        assert_eq!(detected, None);
    }

    #[test]
    fn cached_extras_without_detected_lang_still_load_and_switch_when_detected() {
        let c = client("detected");
        let lines = vec!["Ich liebe dich".to_owned()];
        let legacy = serde_json::json!({
            "roman": [null],
            "trans": [null],
            "lines_hash": lines_hash(&lines)
        });
        let de_file = c.dir.join(format!("{}.json", safe_name("song1_src_de_trans_only")));
        std::fs::create_dir_all(&c.dir).unwrap();
        std::fs::write(&de_file, serde_json::to_vec(&legacy).unwrap()).unwrap();
        assert_eq!(c.load(&de_file, lines_hash(&lines), 1, SystemTime::now()).unwrap().detected_lang, None);

        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // When both primary and fallback caches exist, detected_lang on the primary entry
        // switches straight to the fallback translation without hitting the network.
        let mut de = Extras { roman: vec![None], trans: vec![None], lines_hash: lines_hash(&lines), detected_lang: Some("de".into()) };
        c.store(&de_file, &de, SystemTime::now());
        let en_file = c.dir.join(format!("{}.json", safe_name("song1_src_en_trans_only")));
        let en = Extras { roman: vec![None], trans: vec![Some("I love you".into())], lines_hash: lines_hash(&lines), detected_lang: Some("de".into()) };
        c.store(&en_file, &en, SystemTime::now());

        let (used, got) = rt.block_on(c.extras("song1_src", &lines, None, "de", Some("en"), false, true, false)).unwrap();
        assert_eq!(used, "en");
        assert_eq!(got.trans[0].as_deref(), Some("I love you"));

        // Without a fallback target, the primary result is kept as-is.
        let (used, got) = rt.block_on(c.extras("song1_src", &lines, None, "de", None, false, true, false)).unwrap();
        assert_eq!(used, "de");
        assert_eq!(got.trans[0], None);

        // Wrong provider metadata is still overridden when detected_lang matches primary.
        let (used, got) = rt.block_on(c.extras("song1_src", &lines, Some("fr"), "de", Some("en"), false, true, false)).unwrap();
        assert_eq!(used, "en");
        assert_eq!(got.trans[0].as_deref(), Some("I love you"));

        // A detected language different from primary keeps primary.
        de.detected_lang = Some("fr".into());
        c.store(&de_file, &de, SystemTime::now());
        let (used, _) = rt.block_on(c.extras("song1_src", &lines, None, "de", Some("en"), false, true, false)).unwrap();
        assert_eq!(used, "de");

        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn unison_names_the_source_language() {
        let answer = serde_json::json!({
            "lines": [{ "translation": "I'm waiting for you", "romanization": null, "needsTranslation": true }],
            "detectedLang": "de",
            "provider": "google-lyrics-translate",
            "cached": false
        });
        assert_eq!(named_lang(&answer["detectedLang"]).as_deref(), Some("de"));
        for none in [serde_json::json!(null), serde_json::json!(""), serde_json::json!("auto")] {
            assert_eq!(named_lang(&none), None);
        }
    }

    #[test]
    fn a_translation_cached_without_its_language_is_kept_when_asking_again_fails() {
        // A proxy nothing listens on: every request fails at once.
        let mut c = client("detect-offline");
        c.http = reqwest::Client::builder().proxy(reqwest::Proxy::all("http://127.0.0.1:9").unwrap()).build().unwrap();
        std::fs::create_dir_all(&c.dir).unwrap();
        let lines = vec!["Ich liebe dich".to_owned()];
        let old = Extras { roman: vec![None], trans: vec![Some("I love you".into())], lines_hash: lines_hash(&lines), detected_lang: None };
        c.store(&c.dir.join(format!("{}.json", safe_name("s_en_trans_only"))), &old, SystemTime::now());
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let (used, got) = rt.block_on(c.extras("s", &lines, None, "en", None, false, true, true)).unwrap();
        assert_eq!((used.as_str(), got.trans[0].as_deref()), ("en", Some("I love you")));
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn a_partial_answer_keeps_the_cached_lines_it_lacks() {
        let some = |s: &str| Some(s.to_owned());
        let mut e = Extras { roman: vec![None, some("new")], trans: vec![some("new"), None], lines_hash: 1, detected_lang: some("de") };
        e.fill_from(Extras { roman: vec![some("old"), some("old")], trans: vec![some("old"), some("old")], lines_hash: 1, detected_lang: None });
        assert_eq!((e.roman, e.trans), (vec![some("old"), some("new")], vec![some("new"), some("old")]));
        assert_eq!(e.detected_lang.as_deref(), Some("de"));
    }

    #[test]
    fn dominant_script_language_picks_most_common_non_latin_script() {
        assert_eq!(dominant_script_language(["hello", "world"]), None);
        assert_eq!(dominant_script_language(["আমি বাংলায় গান গাই", "hello", "ভালোবাসা"]), Some("bn"));
        assert_eq!(dominant_script_language(["नमस्ते दुनिया", "मैं ठीक हूँ", "hello"]), Some("hi"));
        assert_eq!(dominant_script_language(["안녕하세요", "사랑해"]), Some("ko"));
        assert_eq!(dominant_script_language(std::iter::empty::<&str>()), None);
    }
}
