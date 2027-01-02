//! Time-synced lyrics from every source the Better Lyrics extension uses, parsed the way
//! its parsers (`@braccato/parsers`) parse them, so any of them can be shown and the
//! listener can switch between them.
//!
//! - The Better Lyrics API streams its providers as server-sent events: Better Lyrics
//!   (Apple-style TTML), BiniLyrics (TTML), LRCLib (LRC and plain), Legato (KuGou LRC) and
//!   Portato (QQ QRC). It dropped Musixmatch, as the extension did.
//! - Unison, the community lyrics service, answers a plain GET.
//! - YouTube Music's own Lyrics tab, with each line's time and as plain text (see
//!   `ytm::lyrics`).
//! - LRCLib directly, by the song's bare title, for its word-timed lyrics, which the stream
//!   doesn't have, and for the rest when the stream brought nothing from it.
//! - The original's LRCLib lyrics, retimed for a speed edit with no synced lyrics.
//!
//! Better Lyrics is asked through the maintainer's caching proxy, which is for official
//! builds: each sends the access key it was built with (`LYRICS_PROXY_KEY`, see build.rs), and
//! a build without one doesn't ask it. Only with `YTM_LYRICS_DIRECT=1` is the API itself the
//! fallback: it needs a JWT, obtained by exchanging a Cloudflare Turnstile token (see
//! turnstile.rs). JWTs last 24 h and are cached on disk.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

const API: &str = "https://lyrics.api.dacubeking.com/";
/// The maintainer's caching proxy in front of `API`, asked first for the Better Lyrics
/// stream by a build with a key for it. `YTM_LYRICS_SERVER` overrides it (e.g.
/// `http://127.0.0.1:8787/` for `wrangler dev`) and needs no key; empty or `off` skips it, so
/// `API` is used only with `YTM_LYRICS_DIRECT`.
const LYRICS_PROXY: &str = "https://lyrics.aerimusic.app/";
/// The one address the access key is sent to.
const LYRICS_PROXY_STREAM: &str = "https://lyrics.aerimusic.app/v2/lyrics";
const UNISON_API: &str = "https://unison.betterlyrics.org/lyrics";
const LRCLIB_SEARCH: &str = "https://lrclib.net/api/search";
const NETEASE: &str = "https://music.163.com";
static NETEASE_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_netease_enabled(enabled: bool) {
    NETEASE_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn netease_enabled() -> bool {
    NETEASE_ENABLED.load(Ordering::Relaxed)
}

/// One source of lyrics, in the extension's default priority order (its
/// `PROVIDER_CONFIGS`, with YouTube Music's own lyrics last of the synced ones and last of
/// the plain ones instead of its two YouTube sources).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Provider {
    BLyricsRich,
    UnisonRich,
    BinimumRich,
    UnisonWord,
    PortatoRich,
    NeteaseWord,
    LrclibWord,
    BLyricsSynced,
    UnisonSynced,
    BinimumSynced,
    LrclibSynced,
    LegatoSynced,
    NeteaseSynced,
    OriginalRetimed,
    YoutubeSynced,
    UnisonPlain,
    LrclibPlain,
    NeteasePlain,
    YoutubePlain,
    /// Musixmatch lyrics a downloaded song kept from when it was a source. Never asked
    /// for, and not in the listener's order: shown after every source that is.
    #[serde(alias = "MusixmatchRich", alias = "MusixmatchSynced")]
    MusixmatchSaved,
    /// User-loaded local `.lrc` lyrics file (line-synced).
    LocalSynced,
    /// User-loaded local plain-text lyrics file.
    LocalPlain,
}

/// How finely a provider's lyrics are timed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SyncKind {
    Syllable,
    Word,
    Line,
    Unsynced,
}

impl Provider {
    pub const ALL: [Provider; 19] = [
        Provider::BLyricsRich,
        Provider::UnisonRich,
        Provider::BinimumRich,
        Provider::UnisonWord,
        Provider::PortatoRich,
        Provider::NeteaseWord,
        Provider::LrclibWord,
        Provider::BLyricsSynced,
        Provider::UnisonSynced,
        Provider::BinimumSynced,
        Provider::LrclibSynced,
        Provider::LegatoSynced,
        Provider::NeteaseSynced,
        Provider::OriginalRetimed,
        Provider::YoutubeSynced,
        Provider::UnisonPlain,
        Provider::LrclibPlain,
        Provider::NeteasePlain,
        Provider::YoutubePlain,
    ];

    /// The extension's key for it (also how the order is stored).
    pub fn key(self) -> &'static str {
        match self {
            Provider::BLyricsRich => "bLyrics-richsynced",
            Provider::UnisonRich => "unison-richsynced",
            Provider::BinimumRich => "binimum-richsynced",
            Provider::UnisonWord => "unison-wordsynced",
            Provider::PortatoRich => "portato-richsynced",
            Provider::NeteaseWord => "netease-wordsynced",
            Provider::LrclibWord => "lrclib-wordsynced",
            Provider::BLyricsSynced => "bLyrics-synced",
            Provider::UnisonSynced => "unison-synced",
            Provider::BinimumSynced => "binimum-synced",
            Provider::LrclibSynced => "lrclib-synced",
            Provider::LegatoSynced => "legato-synced",
            Provider::NeteaseSynced => "netease-synced",
            Provider::YoutubeSynced => "yt-synced",
            Provider::OriginalRetimed => "original-retimed",
            Provider::UnisonPlain => "unison-plain",
            Provider::LrclibPlain => "lrclib-plain",
            Provider::NeteasePlain => "netease-plain",
            Provider::YoutubePlain => "yt-lyrics",
            Provider::MusixmatchSaved => "musixmatch-saved",
            Provider::LocalSynced => "local-synced",
            Provider::LocalPlain => "local-plain",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }

    /// [`Self::from_key`], also for local-file sources and the saved Musixmatch lyrics a
    /// song was pinned to or timed for, under its key now or either it had as a source.
    pub fn from_pin_key(key: &str) -> Option<Self> {
        Self::from_key(key).or_else(|| match key {
            "local-synced" => Some(Provider::LocalSynced),
            "local-plain" => Some(Provider::LocalPlain),
            _ => Self::saved_key(key).then_some(Provider::MusixmatchSaved),
        })
    }

    /// Whether `key` is the saved Musixmatch lyrics', now or from when it was a source.
    pub fn saved_key(key: &str) -> bool {
        matches!(key, "musixmatch-saved" | "musixmatch-richsync" | "musixmatch-synced")
    }

    pub fn name(self) -> &'static str {
        match self {
            Provider::BLyricsRich | Provider::BLyricsSynced => "Better Lyrics",
            Provider::UnisonRich | Provider::UnisonWord | Provider::UnisonSynced | Provider::UnisonPlain => "Unison",
            Provider::BinimumRich | Provider::BinimumSynced => "BiniLyrics",
            // Named by where they come from, as LRCLib through the same API is: Better
            // Lyrics' names for them don't say it (#507).
            Provider::PortatoRich => "QQ Music (Portato)",
            Provider::LrclibWord | Provider::LrclibSynced | Provider::LrclibPlain => "LRCLib",
            Provider::LegatoSynced => "KuGou (Legato)",
            Provider::NeteaseWord | Provider::NeteaseSynced | Provider::NeteasePlain => "NetEase Cloud Music",
            Provider::OriginalRetimed => crate::tr!("player-lyrics-original-retimed"),
            Provider::YoutubeSynced | Provider::YoutubePlain => "YouTube Music",
            Provider::MusixmatchSaved => "Musixmatch",
            Provider::LocalSynced | Provider::LocalPlain => crate::tr!("lyrics-source-local-file"),
        }
    }

    pub fn is_unison(self) -> bool {
        matches!(self, Provider::UnisonRich | Provider::UnisonWord | Provider::UnisonSynced | Provider::UnisonPlain)
    }

    /// NetEase is only asked while one of these is on; they start off.
    pub fn is_netease(self) -> bool {
        matches!(self, Provider::NeteaseWord | Provider::NeteaseSynced | Provider::NeteasePlain)
    }

    pub fn sync(self) -> SyncKind {
        match self {
            Provider::BLyricsRich | Provider::UnisonRich | Provider::BinimumRich => SyncKind::Syllable,
            Provider::UnisonWord | Provider::PortatoRich | Provider::NeteaseWord | Provider::LrclibWord => SyncKind::Word,
            Provider::BLyricsSynced
            | Provider::UnisonSynced
            | Provider::BinimumSynced
            | Provider::LrclibSynced
            | Provider::LegatoSynced
            | Provider::NeteaseSynced
            | Provider::YoutubeSynced
            | Provider::OriginalRetimed
            | Provider::MusixmatchSaved
            | Provider::LocalSynced => SyncKind::Line,
            Provider::UnisonPlain
            | Provider::LrclibPlain
            | Provider::NeteasePlain
            | Provider::YoutubePlain
            | Provider::LocalPlain => SyncKind::Unsynced,
        }
    }
}

/// How a set of lines is timed, decided from the lines themselves (`deriveSyncType`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Sync {
    None,
    Line,
    Word,
}

/// A timed piece of a line: a syllable, a word or several words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub start: i32,
    pub dur: i32,
    pub text: String,
    /// Background vocals, shown on their own row under the line.
    pub bg: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub start: i32,
    pub dur: i32,
    pub text: String,
    /// Empty for line-synced and plain lyrics.
    pub parts: Vec<Part>,
    /// Singer: `v1`, `v2`, … or `v1000` for everyone.
    pub agent: Option<String>,
    /// A gap of more than five seconds nobody sings over.
    pub instrumental: bool,
    /// Translations shipped with the lyrics, by language.
    pub translations: Vec<(String, String)>,
    /// Romanization shipped with the lyrics, and its timing when it has some.
    pub romanization: Option<String>,
    pub timed_roman: Vec<Part>,
    /// The part of the song it's in, as Apple-style TTML labels it (`songPart`: "Verse",
    /// "Chorus", …), for a preview to start at the chorus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

impl Line {
    pub fn end(&self) -> i32 {
        self.start + self.dur
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    pub sync: Sync,
    pub provider: Provider,
    /// Language the source says the lyrics are in.
    pub language: Option<String>,
    pub songwriters: Vec<String>,
    /// Unison's credit: its song page and who submitted the lyrics.
    #[serde(default)]
    pub unison: Option<UnisonCredit>,
}

/// Unison asks every app to credit it and the lyrics' submitter, both linked.
#[derive(Clone, Debug, PartialEq, Hash, Serialize, Deserialize)]
pub struct UnisonCredit {
    pub video_id: String,
    /// `submitter.displayName` and `submitter.keyId`.
    pub submitter: Option<(String, String)>,
}

impl UnisonCredit {
    pub fn song_url(&self) -> String {
        format!("https://unison.betterlyrics.org/song/{}", self.video_id)
    }

    pub fn submitter_url(key_id: &str) -> String {
        format!("https://unison.betterlyrics.org/curator/{key_id}")
    }
}

impl Lyrics {
    fn new(provider: Provider, lines: Vec<Line>, language: Option<String>, songwriters: Vec<String>) -> Option<Self> {
        if lines.is_empty() {
            return None;
        }
        let sync = derive_sync(&lines);
        Some(Self { lines, sync, provider, language, songwriters, unison: None })
    }
}

/// `deriveSyncType`: richsync if any sung line has a part with a duration.
fn derive_sync(lines: &[Line]) -> Sync {
    if lines.iter().any(|l| !l.instrumental && l.parts.iter().any(|p| p.dur != 0)) {
        Sync::Word
    } else if lines.iter().all(|l| l.start == 0) {
        Sync::None
    } else {
        Sync::Line
    }
}

/// Every source that had lyrics for a song, in default priority order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "SavedSet")]
pub struct LyricsSet {
    pub sources: Vec<Lyrics>,
    /// A source failed to answer (offline, timed out, refused), so a later look may find
    /// more: a download's lyrics saved from it are looked up again, not believed for weeks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub incomplete: bool,
    /// Portato's copy is `garbled`. Worked out as the set is made or read, so ones saved
    /// before have it too.
    #[serde(skip)]
    pub garbled: bool,
}

/// A `LyricsSet` as it's read back.
#[derive(Deserialize)]
struct SavedSet {
    #[serde(deserialize_with = "known_sources")]
    sources: Vec<Lyrics>,
    #[serde(default)]
    incomplete: bool,
}

impl From<SavedSet> for LyricsSet {
    fn from(saved: SavedSet) -> Self {
        Self::new(saved.sources, saved.incomplete)
    }
}

/// A downloaded song's saved lyrics without any source the app can't read: the rest of
/// the song's lyrics still do.
fn known_sources<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Lyrics>, D::Error> {
    let all = Vec::<Value>::deserialize(d)?;
    let mut sources: Vec<Lyrics> = all.into_iter().filter_map(|l| serde_json::from_value(l).ok()).collect();
    // Musixmatch's word and line timed lyrics both read as the one saved source: the first
    // with words sung is kept.
    let saved = |l: &Lyrics| l.provider == Provider::MusixmatchSaved;
    if let Some(keep) = sources.iter().position(|l| saved(l) && usable(l)).or_else(|| sources.iter().position(saved)) {
        let mut i = 0;
        sources.retain(|l| {
            i += 1;
            !saved(l) || i - 1 == keep
        });
    }
    Ok(sources)
}

/// Whether Portato's copy lost its accented letters, by the other `sources`: some of QQ
/// Music's songs come with "ı" and "ş" left out or turned into other letters, or were typed
/// without them. The other copies' plain words are in it then, but not their accented ones.
fn garbled(sources: &[Lyrics]) -> bool {
    let (portato, others): (Vec<_>, Vec<_>) = sources.iter().partition(|l| l.provider == Provider::PortatoRich);
    let Some(portato) = portato.first().map(|l| words(l)) else { return false };
    let found = |of: &[&String]| of.iter().filter(|w| portato.contains_key(**w)).count() as f32 / of.len() as f32;
    let lost: Vec<bool> = others
        .into_iter()
        .filter_map(|l| {
            let all = words(l);
            let accented: Vec<_> = all.keys().filter(|w| w.contains(|c| matches!(c, '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}'))).collect();
            let plain: Vec<_> = all.keys().filter(|w| w.is_ascii()).collect();
            let same = found(&plain);
            // Another song's words, or hardly an accent in them, say nothing of it.
            let tells = same >= 0.5 && 10 * accented.iter().map(|w| all[*w]).sum::<usize>() >= all.values().sum();
            tells.then(|| found(&accented) < same / 2.0)
        })
        .collect();
    !lost.is_empty() && lost.into_iter().all(|lost| lost)
}

/// The words sung, in lower case, and how often each is. Not ones of a letter or two, which
/// are in any song.
fn words(l: &Lyrics) -> HashMap<String, usize> {
    let mut all = HashMap::new();
    for line in l.lines.iter().filter(|l| !l.instrumental) {
        // Some copies have the accent as a character of its own, after the letter.
        let text: String = line.text.to_lowercase().nfc().collect();
        for word in text.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() > 2) {
            *all.entry(word.to_owned()).or_default() += 1;
        }
    }
    all
}

impl LyricsSet {
    pub fn new(sources: Vec<Lyrics>, incomplete: bool) -> Self {
        let garbled = garbled(&sources);
        Self { sources, incomplete, garbled }
    }

    pub fn get(&self, p: Provider) -> Option<&Lyrics> {
        self.sources.iter().find(|l| l.provider == p)
    }

    /// Unison lyrics saved before they carried its credit get one crediting Unison alone,
    /// linked to `video_id`'s page there: who submitted them comes with the next fresh look.
    pub fn credit_unison(&mut self, video_id: &str) {
        for l in self.sources.iter_mut().filter(|l| l.provider.is_unison() && l.unison.is_none()) {
            l.unison = Some(UnisonCredit { video_id: video_id.to_owned(), submitter: None });
        }
    }
}

/// Lyrics worth showing: some line is sung (the extension's `hideInstrumentalOnly`).
pub fn usable(l: &Lyrics) -> bool {
    l.lines.iter().any(|x| !x.instrumental && !x.text.trim().is_empty())
}

/// Sources that have lyrics for a song, in the listener's `order` (switched-off ones
/// left out), then local-file and saved Musixmatch lyrics. A garbled one goes behind the
/// other synced ones, so it's only shown if it's picked, or the song has no others.
pub fn available(order: &[(Provider, bool)], set: &LyricsSet) -> Vec<Provider> {
    let extra = [Provider::LocalSynced, Provider::LocalPlain, Provider::MusixmatchSaved]
        .into_iter()
        .filter(|p| set.get(*p).is_some_and(usable));
    let mut all: Vec<Provider> = order.iter().filter(|(p, on)| *on && set.get(*p).is_some_and(usable)).map(|(p, _)| *p).chain(extra).collect();
    if set.garbled
        && let Some(at) = all.iter().position(|p| *p == Provider::PortatoRich)
    {
        // Not behind the plain ones it was before: the song would lose its synced lyrics.
        let synced = |p| set.get(p).is_some_and(|l| l.sync != Sync::None);
        all[at..].sort_by_key(|&p| (!synced(p), p == Provider::PortatoRich));
    }
    all
}

/// The source a song's lyrics come from: its pick when that has lyrics, else the first
/// in the listener's order that does (`orderByPin`, then fall through on failure).
pub fn choose(order: &[(Provider, bool)], pins: &HashMap<String, Provider>, video_id: &str, set: &LyricsSet) -> Option<Provider> {
    let available = available(order, set);
    pins.get(video_id).filter(|p| available.contains(p)).copied().or_else(|| available.first().copied())
}

/// Parse a user-supplied local `.lrc` or plain-text lyrics file.
pub fn from_local_file(text: &str, song_ms: i32) -> Option<Lyrics> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let has_timestamps = text.lines().any(|line| !line_stamps(line.trim()).is_empty());
    if has_timestamps {
        let lines = parse_lrc(text, song_ms);
        let synced = Lyrics {
            lines,
            sync: Sync::Line,
            provider: Provider::LocalSynced,
            language: None,
            songwriters: lrc_songwriters(text),
            unison: None,
        };
        if usable(&synced) {
            return Some(synced);
        }
    }
    let lines = parse_plain(text);
    let plain = Lyrics {
        lines,
        sync: Sync::None,
        provider: Provider::LocalPlain,
        language: None,
        songwriters: vec![],
        unison: None,
    };
    usable(&plain).then_some(plain)
}

/// Parse user-entered track duration: `mm:ss`, `h:mm:ss`, or raw seconds (`"225"`).
/// Returns `None` for empty, invalid, or zero durations.
pub fn parse_duration_input(input: &str) -> Option<u32> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let parse_part = |p: &str| (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u32>().ok()).flatten();
    let parts: Vec<&str> = s.split(':').collect();
    let total = match parts.as_slice() {
        [secs] => parse_part(secs)?,
        [mins, secs] => {
            let m = parse_part(mins)?;
            let s = parse_part(secs)?;
            if s >= 60 {
                return None;
            }
            m.checked_mul(60)?.checked_add(s)?
        }
        [hours, mins, secs] => {
            let h = parse_part(hours)?;
            let m = parse_part(mins)?;
            let s = parse_part(secs)?;
            if m >= 60 || s >= 60 {
                return None;
            }
            h.checked_mul(3600)?.checked_add(m.checked_mul(60)?)?.checked_add(s)?
        }
        _ => return None,
    };
    // No song is longer than a day, and the milliseconds of one stay in range.
    (1..=86_400).contains(&total).then_some(total)
}

/// Lyrics as LRC, a `[mm:ss.xx]` line each, for players that read timed lyrics from a
/// file's lyrics tag. A break nobody sings over is an empty timed line, so the last
/// line sung doesn't stay up through it. Lyrics without timing are just their words.
/// `shift_ms` is added to every stamp: the song's own timing, as set in the app.
pub fn to_lrc(l: &Lyrics, shift_ms: i32) -> String {
    lrc(l, shift_ms, false)
}

/// `to_lrc` with a `<mm:ss.xx>` before each timed word and where singing stops (enhanced
/// LRC), for readers known to take those: others show them.
pub fn to_word_lrc(l: &Lyrics, shift_ms: i32) -> String {
    lrc(l, shift_ms, true)
}

fn lrc_stamp(ms: i32) -> String {
    let cs = ms.max(0) / 10;
    format!("{:02}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// A line's words, each after its time. Background vocals are left out, since they're sung
/// over the others and the times have to go up. None when the line has no timed words.
fn lrc_words(line: &Line, shift_ms: i32) -> Option<String> {
    let tag = |ms: i32| format!("<{}>", lrc_stamp(ms + shift_ms));
    let mut out = String::new();
    let mut sung_until = None;
    for part in line.parts.iter().filter(|p| !p.bg) {
        let word = part.text.trim();
        if word.is_empty() || part.text.starts_with(char::is_whitespace) {
            // Breaks and indents between words (formatted TTML) are one space.
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            if word.is_empty() {
                continue;
            }
        }
        if let Some(end) = sung_until.filter(|end| *end < part.start) {
            // Held apart from the next word: this one stops before it.
            let space = if out.ends_with(' ') { out.pop() } else { None };
            out.push_str(&tag(end));
            out.extend(space);
        }
        out.push_str(&tag(part.start));
        out.push_str(word);
        if part.text.ends_with(char::is_whitespace) {
            out.push(' ');
        }
        sung_until = Some(part.start + part.dur);
    }
    let end = tag(sung_until?);
    out.truncate(out.trim_end().len());
    Some(out + &end)
}

fn lrc(l: &Lyrics, shift_ms: i32, words: bool) -> String {
    if l.sync == Sync::None {
        return plain_words(l);
    }
    let stamp = |ms: i32| format!("[{}]", lrc_stamp(ms + shift_ms));
    let mut out = Vec::with_capacity(l.lines.len());
    for (i, line) in l.lines.iter().enumerate() {
        if line.instrumental {
            out.push(stamp(line.start));
            continue;
        }
        let text = line.text.trim();
        if text.is_empty() {
            out.push(stamp(line.start));
            continue;
        }
        let timed = words.then(|| lrc_words(line, shift_ms)).flatten();
        out.push(format!("{}{}", stamp(line.start), timed.as_deref().unwrap_or(text)));
        // A long quiet after this line that the lyrics don't mark: clear it at its end.
        let next = l.lines.get(i + 1);
        let quiet = next.map_or(line.dur > 0, |n| !n.instrumental && line.dur > 0 && n.start - line.end() > 5000);
        if quiet {
            out.push(stamp(line.end()));
        }
    }
    out.join("\n")
}

/// The words, a sung line each.
pub fn plain_words(l: &Lyrics) -> String {
    l.lines.iter().filter(|l| !l.instrumental).map(|l| l.text.trim()).collect::<Vec<_>>().join("\n").trim().to_owned()
}

/// A line's words as shown: its timed words joined, then the background vocals sung under
/// it. Lines without timed words are their text. Line breaks and indents between timed
/// words (formatted TTML) show as one space, and copy as one.
pub fn line_words(l: &Line) -> String {
    let joined = |bg: bool| l.parts.iter().filter(|p| p.bg == bg).map(|p| p.text.as_str()).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let main = joined(false);
    if main.is_empty() {
        return l.text.trim().to_owned();
    }
    let bg = joined(true);
    if bg.is_empty() { main } else { format!("{main} {bg}") }
}

/// The lyrics to copy: a line each as shown, without times or the breaks nobody sings over.
pub fn copy_text(l: &Lyrics) -> String {
    l.lines.iter().filter(|l| !l.instrumental).map(line_words).collect::<Vec<_>>().join("\n").trim().to_owned()
}

// ------------------------------------------------------------------- API client

pub struct Client {
    http: reqwest::Client,
    /// One that doesn't follow redirects, for `LYRICS_PROXY`: the access key is for it alone.
    /// Made when that's first asked, so never by a build without a key.
    no_redirects: OnceLock<reqwest::Client>,
    /// This build's access key for `LYRICS_PROXY`, if it has one.
    proxy_key: Option<HeaderValue>,
    jwt_file: PathBuf,
    webview_profile: PathBuf,
    jwt: tokio::sync::Mutex<Option<String>>,
    /// When the Turnstile challenge last failed; it isn't retried for a while, so
    /// every new song doesn't start another WebView2.
    challenge_failed: std::sync::Mutex<Option<std::time::Instant>>,
    /// When the lyrics proxy last failed; it isn't asked again for a while, so a dead one
    /// doesn't add its wait to every song.
    proxy_down: std::sync::Mutex<Option<std::time::Instant>>,
    /// `LYRICS_PROXY` refused this build's key. It would again, so it isn't asked any more
    /// this run.
    key_refused: AtomicBool,
    /// The last few songs' lyrics, for replays and going back.
    recent: std::sync::Mutex<std::collections::VecDeque<(String, bool, LyricsSet)>>,
    /// What's kept between runs, behind `recent`.
    disk: std::sync::Arc<crate::lyrics_cache::DiskCache>,
}

const CHALLENGE_RETRY: Duration = Duration::from_secs(15 * 60);
/// How long a proxy that failed (unreachable, 5xx, 404) isn't asked again: while the API is
/// the fallback (`YTM_LYRICS_DIRECT`) songs go there meanwhile, so it can be long; without
/// it they just have no Better Lyrics, so the proxy is tried again soon.
const PROXY_RETRY_DIRECT: Duration = Duration::from_secs(5 * 60);
const PROXY_RETRY_ALONE: Duration = Duration::from_secs(60);
const RECENT: usize = 8;
/// How long lyrics kept on disk are believed, and a confirmed "no lyrics" (seconds). Kept
/// under the 30 days Spicy Lyrics allows them to be kept.
pub(crate) const CACHE_TTL: u64 = 28 * 24 * 3600;
const _: () = assert!(CACHE_TTL < 30 * 24 * 3600);
const CACHE_TTL_NONE: u64 = 3 * 24 * 3600;

pub struct Query<'a> {
    pub video_id: &'a str,
    pub song: &'a str,
    pub artist: &'a str,
    pub album: Option<&'a str>,
    pub duration: Option<u32>,
    /// The title and artist to match by name alone (LRCLib): see `ytm::lyrics_names`.
    pub bare_song: &'a str,
    pub main_artist: &'a str,
}

/// Whether stale lyrics kept from the disk cache (see `lyrics_cache::DiskCache::load`)
/// should show in place of a fresh look: whenever the look is incomplete, since a
/// partial answer must not show worse lyrics than the kept ones already cover —
/// unless it found usable LRCLib word-timed lyrics, which show for this play even
/// then. Those are not kept: an incomplete look is never stored (`cacheable`), so the
/// stale entry stays on disk for the next play. Judged by the lines' own timing
/// (`sync`) and `usable`, not the provider name alone.
fn keeps_stale_lyrics(fresh: &LyricsSet) -> bool {
    fresh.incomplete
        && !fresh.sources.iter().any(|l| l.provider == Provider::LrclibWord && l.sync == Sync::Word && usable(l))
}

/// `fresh` with the stale entry's sources for providers it did not answer added back,
/// in `Provider::ALL` order as a gathered set is sorted. The fresh source wins where
/// both have one. Keeps `fresh`'s incomplete flag, so the merged set is neither stored
/// nor remembered: supplementing, not replacing, keeps the kept lyrics available for
/// providers this look missed — including when the LRCLib word-timed lyrics that let
/// it show are switched off by the listener and so will not show at all.
fn with_stale_sources(fresh: LyricsSet, stale: &LyricsSet) -> LyricsSet {
    let incomplete = fresh.incomplete;
    let mut sources = fresh.sources;
    let missing: Vec<Lyrics> = stale.sources.iter().filter(|l| !sources.iter().any(|f| f.provider == l.provider)).cloned().collect();
    sources.extend(missing);
    sources.sort_by_key(|l| Provider::ALL.iter().position(|p| *p == l.provider));
    LyricsSet::new(sources, incomplete)
}

impl Client {
    pub fn new(http: reqwest::Client, data_dir: &Path) -> Self {
        let jwt_file = data_dir.join("lyrics_jwt");
        let cached = std::fs::read_to_string(&jwt_file).ok().filter(|t| jwt_seconds_left(t) > 3600);
        let disk = std::sync::Arc::new(crate::lyrics_cache::DiskCache::new(
            data_dir.join("lyrics_cache"),
            data_dir.join("lyrics_custom"),
            CACHE_TTL,
            CACHE_TTL_NONE,
        ));
        disk.sweep_in_background();
        Self {
            http,
            no_redirects: Default::default(),
            proxy_key: built_in_key(),
            jwt_file,
            webview_profile: data_dir.join("webview-lyrics"),
            jwt: tokio::sync::Mutex::new(cached),
            challenge_failed: Default::default(),
            proxy_down: Default::default(),
            key_refused: Default::default(),
            recent: Default::default(),
            disk,
        }
    }

    /// Every source's lyrics for a song: the Better Lyrics stream, Unison, LRCLib and
    /// `youtube` (YouTube Music's own, from `ytm::lyrics`) together.
    pub async fn fetch(&self, q: &Query<'_>, youtube: impl Future<Output = anyhow::Result<(Vec<Lyrics>, bool)>>) -> anyhow::Result<LyricsSet> {
        let netease_on = NETEASE_ENABLED.load(Ordering::Relaxed);
        if let Some((_, _, l)) = self.recent.lock().unwrap().iter().find(|(id, on, _)| id == q.video_id && *on == netease_on) {
            return Ok(l.clone());
        }
        let kept = tokio::task::spawn_blocking({
            let (disk, id) = (self.disk.clone(), q.video_id.to_owned());
            move || disk.load(&id, netease_on, crate::unix_secs())
        })
        .await
        .ok()
        .flatten();
        let mut stale_kept = None;
        if let Some((set, stale)) = kept {
            if !stale {
                log::info!("lyrics cache: hit for {} ({} sources)", q.video_id, set.sources.len());
                self.remember(q.video_id, netease_on, &set);
                return Ok(set);
            }
            // Shown only if the look below does not complete: the entry stays on
            // disk either way, so trying loses nothing.
            log::info!("lyrics cache: stale for {} ({} sources), looking again", q.video_id, set.sources.len());
            stale_kept = Some(set);
        } else {
            log::info!("lyrics cache: miss for {}", q.video_id);
        }
        let netease = async {
            if netease_on { self.fetch_netease(q).await } else { Ok(vec![]) }
        };
        let (stream, unison, youtube, netease, lrclib) = tokio::join!(self.fetch_stream(q), self.fetch_unison(q), youtube, netease, self.fetch_lrclib(q));
        let mut sources = Vec::new();
        // Whether every source answered, a "no lyrics" included: what's kept on disk is
        // only what nothing failed to add to.
        let mut all_ok = true;
        match stream {
            Ok((s, clean)) => {
                all_ok &= clean;
                sources.extend(s);
            }
            Err(e) => {
                all_ok = false;
                log::warn!("better lyrics failed: {e:#}");
            }
        }
        match unison {
            Ok(s) => sources.extend(s),
            Err(e) => {
                all_ok = false;
                log::info!("unison: {e:#}");
            }
        }
        match youtube {
            Ok((s, clean)) => {
                all_ok &= clean;
                sources.extend(s);
            }
            Err(e) => {
                all_ok = false;
                log::info!("youtube lyrics: {e:#}");
            }
        }
        match netease {
            Ok(source) => sources.extend(source),
            Err(err) => {
                all_ok = false;
                log::info!("NetEase lyrics: {err:#}");
            }
        }
        // The stream asks LRCLib by YouTube's own title, which misses "Song (Official
        // Video)" and "Artist - Song"; and when the stream fails, LRCLib still answers.
        let streamed = sources.iter().any(|l| matches!(l.provider, Provider::LrclibSynced | Provider::LrclibPlain));
        match lrclib {
            Ok(s) => sources.extend(s.into_iter().filter(|l| !streamed || l.provider == Provider::LrclibWord)),
            Err(e) => {
                // With its other lyrics here, the rest is still kept: LRCLib being down
                // mustn't send every replay back to the lyrics service.
                all_ok &= streamed;
                log::info!("lrclib: {e:#}");
            }
        }
        if let Some((title, edit, duration)) = original_lookup(q, &sources) {
            match self.search_lrclib(&title, q.main_artist, None).await {
                Ok(hits) => sources.extend(from_lrclib_original(&hits, &title, q.main_artist, edit, duration)),
                Err(e) => {
                    all_ok = false;
                    log::info!("lrclib original: {e:#}");
                }
            }
        }
        sources.sort_by_key(|l| Provider::ALL.iter().position(|p| *p == l.provider));
        let set = LyricsSet::new(sources, !all_ok);
        Ok(self.finish_look(q, netease_on, stale_kept, set))
    }

    /// What a finished look settles: which lyrics show, whether they are kept on disk
    /// and remembered for replays. Split from the network gathering in `fetch` so this
    /// decision can be tested against a real disk cache without asking any source.
    fn finish_look(&self, q: &Query<'_>, netease_on: bool, stale_kept: Option<LyricsSet>, mut set: LyricsSet) -> LyricsSet {
        // An empty stale entry (a kept "no lyrics") has nothing to protect: a fresh
        // look's lyrics, even incomplete ones, show instead of it.
        let stale_kept = stale_kept.filter(|s| !s.sources.is_empty());
        if set.incomplete {
            match stale_kept {
                // An incomplete look keeps the stale lyrics, unless it found usable
                // LRCLib word-timed ones: those show below but are not kept, with the
                // stale sources this look missed supplemented back in (see
                // `keeps_stale_lyrics`), the entry staying on disk for the next play.
                Some(old) if keeps_stale_lyrics(&set) => {
                    log::info!("lyrics cache: look incomplete for {}, keeping the older lyrics", q.video_id);
                    self.remember(q.video_id, netease_on, &old);
                    return old;
                }
                Some(old) => set = with_stale_sources(set, &old),
                None => {}
            }
        }
        if crate::lyrics_cache::cacheable(!set.incomplete, q.duration) {
            let (disk, id, keep) = (self.disk.clone(), q.video_id.to_owned(), set.clone());
            tokio::task::spawn_blocking(move || disk.store(&id, netease_on, &keep, crate::unix_secs()));
        } else {
            log::info!("lyrics cache: not kept for {}, a lyrics source failed or the song's length is unknown", q.video_id);
        }
        self.remember(q.video_id, netease_on, &set);
        set
    }

    /// Keeps a song's lyrics for replays, unless there are none or a source failed: like
    /// what's kept on disk, a partial answer is looked up again on the next play.
    fn remember(&self, video_id: &str, netease_on: bool, set: &LyricsSet) {
        if set.sources.is_empty() || set.incomplete {
            return;
        }
        let mut recent = self.recent.lock().unwrap();
        if recent.len() == RECENT {
            recent.pop_front();
        }
        recent.push_back((video_id.to_owned(), netease_on, set.clone()));
    }

    pub fn invalidate_recent(&self, video_id: &str) {
        self.recent.lock().unwrap().retain(|(id, _, _)| id != video_id);
    }

    pub fn load_custom(&self, video_id: &str) -> Option<LyricsSet> {
        self.disk.load_custom(video_id)
    }

    pub fn has_custom(&self, video_id: &str) -> bool {
        self.disk.has_custom(video_id)
    }

    pub fn save_custom(&self, video_id: &str, set: &LyricsSet) -> anyhow::Result<()> {
        self.disk.save_custom(video_id, set)
    }

    pub fn clear_custom(&self, video_id: &str) -> std::io::Result<()> {
        self.disk.clear_custom(video_id)
    }

    /// Manually search lyrics providers using user-supplied metadata without reading or
    /// writing the automatic `recent` or disk TTL cache.
    pub async fn search_manual(&self, video_id: &str, title: &str, artist: &str, album: Option<&str>, duration: Option<u32>) -> anyhow::Result<LyricsSet> {
        let title = title.trim();
        let artist = artist.trim();
        let album = album.map(str::trim).filter(|a| !a.is_empty());
        let duration = duration.filter(|d| *d > 0);
        let q = Query {
            // Better Lyrics and Unison both need the song's own id: the lyrics server
            // rejects an empty `videoId`, and Unison matches on `v` too.
            video_id,
            song: title,
            artist,
            album,
            duration,
            bare_song: title,
            main_artist: artist,
        };
        let netease_on = NETEASE_ENABLED.load(Ordering::Relaxed);
        let netease = async {
            if netease_on { self.fetch_netease(&q).await } else { Ok(vec![]) }
        };
        let lrclib = async {
            if q.bare_song.is_empty() {
                return anyhow::Ok(vec![]);
            }
            let hits = self.search_lrclib(q.bare_song, q.main_artist, q.album).await?;
            anyhow::Ok(from_lrclib_manual(&hits, q.bare_song, q.duration))
        };
        let (stream, unison, lrclib, netease) = tokio::join!(self.fetch_stream(&q), self.fetch_unison(&q), lrclib, netease);
        let mut sources = Vec::new();
        let mut failures = Vec::new();
        match stream {
            Ok((s, _)) => sources.extend(s),
            Err(e) => {
                log::warn!("manual search: better lyrics failed: {e:#}");
                failures.push(e);
            }
        }
        match unison {
            Ok(s) => sources.extend(s),
            Err(e) => {
                log::info!("manual search: unison: {e:#}");
                failures.push(e);
            }
        }
        match lrclib {
            Ok(s) => sources.extend(s),
            Err(e) => {
                log::info!("manual search: lrclib: {e:#}");
                failures.push(e);
            }
        }
        match netease {
            Ok(s) => sources.extend(s),
            Err(e) => {
                log::info!("manual search: NetEase: {e:#}");
                failures.push(e);
            }
        }
        sources.retain(usable);
        // Nothing found because nothing answered is not the same as nothing found: say so
        // instead of claiming there are no lyrics.
        if sources.is_empty() && !failures.is_empty() {
            let why = failures.iter().map(|e| format!("{e:#}")).collect::<Vec<_>>().join("; ");
            anyhow::bail!("no lyrics source answered: {why}");
        }
        sources.sort_by_key(|l| Provider::ALL.iter().position(|p| *p == l.provider));
        let mut seen = std::collections::HashSet::new();
        sources.retain(|l| seen.insert(l.provider));
        Ok(LyricsSet::new(sources, false))
    }

    /// The stream's lyrics, and whether it was a clean answer (see `stream_clean`): from the
    /// lyrics proxy, and only with `YTM_LYRICS_DIRECT` set, straight from the API when the
    /// proxy can't answer. Without lyrics (and not clean, so not kept on disk) when the
    /// proxy can't answer and there's no direct fallback, or Better Lyrics is switched off or
    /// this build has no key for the proxy.
    async fn fetch_stream(&self, q: &Query<'_>) -> anyhow::Result<(Vec<Lyrics>, bool)> {
        let route = lyrics_route(std::env::var("YTM_LYRICS_SERVER").ok().as_deref(), std::env::var("YTM_LYRICS_DIRECT").ok().as_deref(), self.proxy_key.is_some());
        if route.no_key {
            static NOTE: std::sync::Once = std::sync::Once::new();
            NOTE.call_once(|| log::info!("lyrics proxy: not asked, this build has no key for it (LYRICS_PROXY_KEY)"));
        }
        if route.proxy.is_none() && !route.direct {
            if !route.no_key {
                static NOTE: std::sync::Once = std::sync::Once::new();
                NOTE.call_once(|| log::info!("better lyrics: off (YTM_LYRICS_SERVER is off and YTM_LYRICS_DIRECT isn't set)"));
            }
            return Ok((vec![], false));
        }
        let form = stream_form(q);
        let proxied = match &route.proxy {
            Some(base) => self.fetch_stream_proxy(base, route.direct, &form).await?,
            None => None,
        };
        let body = match proxied {
            Some(body) => body,
            None if route.direct => self.fetch_stream_direct(&form).await?,
            None => return Ok((vec![], false)),
        };
        let clean = stream_clean(&body);
        if !clean {
            log::info!("better lyrics: unclean answer: {}", body.chars().take(200).collect::<String>().replace('\n', " "));
        }
        Ok((from_stream(&body, q), clean))
    }

    /// The stream from the lyrics proxy at `base`, which needs no token, only this build's key
    /// when it's `LYRICS_PROXY`. `None` when the proxy is down, refused the key or couldn't
    /// answer (and, with `direct`, the API should be asked); an error when it refused the
    /// request itself (400), which the API would refuse too.
    async fn fetch_stream_proxy(&self, base: &str, direct: bool, form: &[(&str, String)]) -> anyhow::Result<Option<String>> {
        let url = format!("{base}v2/lyrics");
        let official = is_official(&url);
        if official && self.key_refused.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if self.proxy_down.lock().unwrap().is_some_and(|at| at.elapsed() < proxy_retry(direct)) {
            return Ok(None);
        }
        let next = if direct { "asking the API directly" } else { "no direct fallback" };
        let http = if official { self.no_redirects.get_or_init(crate::proxy::http_no_redirects) } else { &self.http };
        let sent = http.post(&url).header(reqwest::header::USER_AGENT, USER_AGENT).headers(proxy_headers(&url, self.proxy_key.as_ref())).form(form).timeout(Duration::from_secs(20)).send().await;
        let resp = match sent {
            Ok(r) => r,
            Err(e) => {
                log::info!("lyrics proxy: unreachable, {next}: {e}");
                *self.proxy_down.lock().unwrap() = Some(std::time::Instant::now());
                return Ok(None);
            }
        };
        let status = resp.status();
        let cache = resp.headers().get("x-cache").and_then(|v| v.to_str().ok()).unwrap_or("-").to_owned();
        match proxy_answer(status, official) {
            ProxyAnswer::Use => match resp.text().await {
                Ok(body) => {
                    log::debug!("lyrics: via the proxy (x-cache: {cache})");
                    Ok(Some(body))
                }
                Err(e) => {
                    log::info!("lyrics proxy: answer cut off, {next}: {e}");
                    Ok(None)
                }
            },
            ProxyAnswer::Refused => anyhow::bail!("lyrics proxy refused the request ({status})"),
            ProxyAnswer::KeyRefused => {
                // Several songs can be asked for at once: said for the first only.
                if !self.key_refused.swap(true, Ordering::Relaxed) {
                    log::warn!("lyrics proxy: {status}, this build's key was refused: not asked again until a restart, {next}");
                }
                Ok(None)
            }
            ProxyAnswer::Fallback => {
                log::info!("lyrics proxy: {status} (x-cache: {cache}), {next}");
                if proxy_down_for(status) {
                    *self.proxy_down.lock().unwrap() = Some(std::time::Instant::now());
                }
                Ok(None)
            }
        }
    }

    /// The stream from the API itself, with a token from the Turnstile challenge.
    async fn fetch_stream_direct(&self, form: &[(&str, String)]) -> anyhow::Result<String> {
        let mut jwt = self.token(false).await?;
        for attempt in 0..2 {
            let mut form = form.to_vec();
            form.push(("token", jwt.clone()));
            let resp = self.http.post(format!("{API}v2/lyrics")).header(reqwest::header::USER_AGENT, USER_AGENT).form(&form).timeout(Duration::from_secs(20)).send().await?;
            if resp.status() == reqwest::StatusCode::FORBIDDEN && attempt == 0 {
                jwt = self.token(true).await?;
                continue;
            }
            let body = resp.error_for_status()?.text().await?;
            log::debug!("lyrics: from the API directly");
            return Ok(body);
        }
        unreachable!()
    }

    /// NetEase Cloud Music: the recording `netease_matches` picks, then its lyrics in every
    /// timing it has, with its translation and romanization.
    async fn fetch_netease(&self, q: &Query<'_>) -> anyhow::Result<Vec<Lyrics>> {
        let (Some(duration), false) = (q.duration, q.main_artist.trim().is_empty()) else { return Ok(vec![]) };
        let duration = duration.saturating_mul(1000);
        // Searched by the title before its translation: "孤勇者 - Warrior of the Darkness"
        // finds nothing.
        let query = format!("{} {}", title_before_translation(q.bare_song).as_deref().unwrap_or(q.bare_song), q.main_artist);
        let get = |path: &str| self.http.get(format!("{NETEASE}{path}")).header(reqwest::header::REFERER, NETEASE)
            .header(reqwest::header::USER_AGENT, "Mozilla/5.0").timeout(Duration::from_secs(4));
        // `cloudsearch` lists artists' and songs' other names too ("Jay Chou" for 周杰伦).
        let found: Value = get("/api/cloudsearch/pc").query(&[("s", query.as_str()), ("type", "1"), ("limit", "10")])
            .send().await?.error_for_status()?.json().await?;
        let lyrics = |id: u64| async move {
            let lyrics: Value = get("/api/song/lyric/v1").query(&[("id", id.to_string().as_str()), ("lv", "-1"), ("tv", "-1"), ("rv", "-1"), ("yv", "-1")])
                .send().await?.error_for_status()?.json().await?;
            anyhow::Ok(netease_lyrics(&lyrics, duration.min(i32::MAX as u32) as i32))
        };
        let mut ids = netease_matches(&found["result"]["songs"], q.bare_song, q.main_artist, duration).into_iter();
        let Some(id) = ids.next() else { return Ok(vec![]) };
        let mut first = lyrics(id).await?;
        let word = |l: &Lyrics| l.provider == Provider::NeteaseWord;
        // A single can have its lyrics line by line where the album has each word timed
        // ("Lemon"): up to two more releases are asked for those, both at once. Only their
        // word timing is taken, so this release's lines and translation stay.
        if !first.iter().any(word) {
            let (a, b) = (ids.next(), ids.next());
            let ask = |id: Option<u64>| async move { if let Some(id) = id { Some(lyrics(id).await) } else { None } };
            let (a, b) = tokio::join!(ask(a), ask(b));
            for other in [a, b].into_iter().flatten() {
                match other {
                    Ok(other) if other.iter().any(word) => {
                        first.extend(other.into_iter().filter(word));
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => log::info!("NetEase: another release's lyrics: {e:#}"),
                }
            }
        }
        Ok(first)
    }

    async fn fetch_unison(&self, q: &Query<'_>) -> anyhow::Result<Vec<Lyrics>> {
        let mut params = vec![("v", q.video_id.to_owned()), ("song", q.song.to_owned()), ("artist", q.artist.to_owned())];
        params.push(("duration", q.duration.unwrap_or(0).to_string()));
        if let Some(a) = q.album {
            params.push(("album", a.to_owned()));
        }
        let resp = self.http.get(UNISON_API).query(&params).timeout(Duration::from_secs(10)).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(vec![]);
        }
        let v: Value = resp.error_for_status()?.json().await?;
        Ok(from_unison(&v["data"], q.video_id, q.duration.unwrap_or(0) as i32 * 1000))
    }

    /// LRCLib's best match by bare title and first artist: within 3 s of the song's length
    /// (names alone could be a cover's), synced lyrics over plain, then the closest. Its
    /// word-timed lyrics too (`lrclib_words`).
    async fn fetch_lrclib(&self, q: &Query<'_>) -> anyhow::Result<Vec<Lyrics>> {
        if q.bare_song.is_empty() || q.main_artist.is_empty() || q.duration.is_none_or(|d| d == 0) {
            return Ok(vec![]);
        }
        let hits = self.search_lrclib(q.bare_song, q.main_artist, None).await?;
        Ok(from_lrclib(&hits, q.bare_song, q.duration.unwrap_or(0) as i32 * 1000))
    }

    async fn search_lrclib(&self, title: &str, artist: &str, album: Option<&str>) -> anyhow::Result<Vec<Value>> {
        let mut params = vec![("track_name", title)];
        if !artist.is_empty() {
            params.push(("artist_name", artist));
        }
        if let Some(a) = album.filter(|a| !a.is_empty()) {
            params.push(("album_name", a));
        }
        Ok(self.http
            .get(LRCLIB_SEARCH)
            .query(&params)
            // LRCLib asks clients to say who they are.
            .header(reqwest::header::USER_AGENT, concat!("Aeri/", env!("CARGO_PKG_VERSION"), " (https://github.com/grapedjuice/aeri)"))
            .timeout(Duration::from_secs(10))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    /// A valid JWT, from cache or by running the Turnstile challenge.
    async fn token(&self, force_new: bool) -> anyhow::Result<String> {
        let mut slot = self.jwt.lock().await;
        if let Some(t) = slot.as_ref().filter(|t| !force_new && jwt_seconds_left(t) > 60) {
            return Ok(t.clone());
        }
        if self.challenge_failed.lock().unwrap().is_some_and(|at| at.elapsed() < CHALLENGE_RETRY) {
            anyhow::bail!("lyrics verification failed recently; retrying later");
        }
        let profile = self.webview_profile.clone();
        let turnstile = match tokio::task::spawn_blocking(move || crate::turnstile::obtain(profile)).await? {
            Ok(t) => t,
            Err(e) => {
                *self.challenge_failed.lock().unwrap() = Some(std::time::Instant::now());
                return Err(e);
            }
        };
        // A failed token exchange is a failed challenge like any webview error; without
        // stamping the backoff here, every song re-ran the whole popup.
        let jwt = async {
            let resp: Value = self
                .http
                .post(format!("{API}verify-turnstile"))
                .json(&serde_json::json!({ "token": turnstile }))
                .timeout(Duration::from_secs(15))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            anyhow::Ok(resp["jwt"].as_str().ok_or_else(|| anyhow::anyhow!("no JWT in response"))?.to_owned())
        }
        .await
        .inspect_err(|_| *self.challenge_failed.lock().unwrap() = Some(std::time::Instant::now()))?;
        let _ = std::fs::write(&self.jwt_file, &jwt);
        log::info!("lyrics: new access token ({}h)", jwt_seconds_left(&jwt) / 3600);
        *slot = Some(jwt.clone());
        Ok(jwt)
    }
}

/// Still the app's old name: the lyrics API only takes requests from names it knows.
const USER_AGENT: &str = concat!("ytm-rs/", env!("CARGO_PKG_VERSION"), " (+https://github.com/grapedjuice/aeri)");

/// The stream request's form, without its token.
fn stream_form<'a>(q: &Query) -> Vec<(&'a str, String)> {
    let mut form = vec![("videoId", q.video_id.to_owned())];
    if !q.song.is_empty() {
        form.push(("song", q.song.to_owned()));
    }
    if !q.artist.is_empty() {
        form.push(("artist", q.artist.to_owned()));
    }
    if let Some(d) = q.duration.filter(|d| *d > 0) {
        form.push(("duration", d.to_string()));
    }
    if let Some(a) = q.album {
        form.push(("album", a.to_owned()));
    }
    form.push(("alwaysFetchMetadata", "false".to_owned()));
    form
}

/// Where Better Lyrics is asked: the proxy (its base URL, if any) and whether the API itself
/// is the fallback, or the only source with no proxy.
#[derive(Debug, PartialEq, Eq)]
struct LyricsRoute {
    proxy: Option<String>,
    direct: bool,
    /// `LYRICS_PROXY` would be asked, but this build has no key for it.
    no_key: bool,
}

/// The route from `YTM_LYRICS_SERVER` and `YTM_LYRICS_DIRECT` (`1`, `true` or `on`), and
/// whether this build has a key for `LYRICS_PROXY` (`keyed`). Without one it's left out as if
/// there were no proxy, and the API is still asked only when that's switched on.
fn lyrics_route(server: Option<&str>, direct: Option<&str>, keyed: bool) -> LyricsRoute {
    let direct = direct.map(str::trim).is_some_and(|v| ["1", "true", "on"].iter().any(|on| v.eq_ignore_ascii_case(on)));
    let proxy = lyrics_proxy(server);
    let no_key = !keyed && proxy.as_ref().is_some_and(|base| is_official(&format!("{base}v2/lyrics")));
    LyricsRoute { proxy: proxy.filter(|_| !no_key), direct, no_key }
}

/// Whether proxy-backed lyrics sources are unavailable in this build: `LYRICS_PROXY`
/// has no built-in key and neither a custom server nor direct fallback is configured.
pub fn proxy_unavailable() -> bool {
    static UNAVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *UNAVAILABLE.get_or_init(|| {
        let route = lyrics_route(
            std::env::var("YTM_LYRICS_SERVER").ok().as_deref(),
            std::env::var("YTM_LYRICS_DIRECT").ok().as_deref(),
            built_in_key().is_some(),
        );
        route.no_key && route.proxy.is_none() && !route.direct
    })
}

/// Whether a request to `url` goes to `LYRICS_PROXY`'s own address, whichever way it's
/// written: parsed, it has to be `LYRICS_PROXY_STREAM` to the letter, so not over plain
/// HTTP, at another port, or with a login or a query.
fn is_official(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| u.as_str() == LYRICS_PROXY_STREAM)
}

/// The access key this build was given for `LYRICS_PROXY`, unmasked (see build.rs).
fn built_in_key() -> Option<HeaderValue> {
    let masked: Option<(&[u8], &[u8])> = include!(concat!(env!("OUT_DIR"), "/lyrics_key.rs"));
    let (masked, pad) = masked?;
    key_value(&crate::lastfm::unmask_text(masked, std::hint::black_box(pad))?)
}

/// An access key as its header's value, kept out of what's logged of a request.
fn key_value(key: &str) -> Option<HeaderValue> {
    let mut value = HeaderValue::from_str(key).ok()?;
    value.set_sensitive(true);
    Some(value)
}

/// What goes with a request to `url` for `LYRICS_PROXY`: the key, and what this build is, for
/// the proxy's log. Nothing for any other address, or without a key.
fn proxy_headers(url: &str, key: Option<&HeaderValue>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let Some(key) = key.filter(|_| is_official(url)) else { return headers };
    let version = crate::update::build_version();
    headers.insert("x-aeri-key", key.clone());
    headers.insert("x-aeri-client", HeaderValue::from_static("desktop"));
    headers.insert("x-aeri-platform", HeaderValue::from_static(std::env::consts::OS));
    headers.insert("x-aeri-arch", HeaderValue::from_static(std::env::consts::ARCH));
    headers.insert("x-aeri-channel", HeaderValue::from_static(channel(&version, crate::update::release_build())));
    if let Ok(version) = HeaderValue::from_str(&version) {
        headers.insert("x-aeri-version", version);
    }
    headers
}

/// The release channel of a build of `version`. `released`: made by the release workflow.
fn channel(version: &str, released: bool) -> &'static str {
    if crate::update::is_nightly(version) {
        "nightly"
    } else if released {
        "stable"
    } else {
        "dev"
    }
}

fn proxy_retry(direct: bool) -> Duration {
    if direct { PROXY_RETRY_DIRECT } else { PROXY_RETRY_ALONE }
}

/// The lyrics proxy's base URL (ending in `/`), given `YTM_LYRICS_SERVER`'s value: the
/// built-in one when unset, none when empty or `off`.
fn lyrics_proxy(var: Option<&str>) -> Option<String> {
    let url = match var.map(str::trim) {
        None => LYRICS_PROXY,
        Some(v) if v.is_empty() || v.eq_ignore_ascii_case("off") => return None,
        Some(v) => v,
    };
    Some(if url.ends_with('/') { url.to_owned() } else { format!("{url}/") })
}

/// What to do with the lyrics proxy's answer.
#[derive(Debug, PartialEq, Eq)]
enum ProxyAnswer {
    /// The stream.
    Use,
    /// The request itself is bad (400): the API wouldn't take it either.
    Refused,
    /// `LYRICS_PROXY` doesn't take this build's key (401, or 403 from what's in front of it):
    /// ask the API if allowed.
    KeyRefused,
    /// The proxy couldn't give lyrics (404, 429, 5xx, anything else): ask the API if allowed.
    Fallback,
}

/// `official`: it's `LYRICS_PROXY`'s answer. Any other server was sent no key to refuse.
fn proxy_answer(status: reqwest::StatusCode, official: bool) -> ProxyAnswer {
    if status == reqwest::StatusCode::OK {
        ProxyAnswer::Use
    } else if status == reqwest::StatusCode::BAD_REQUEST {
        ProxyAnswer::Refused
    } else if official && matches!(status, reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN) {
        ProxyAnswer::KeyRefused
    } else {
        ProxyAnswer::Fallback
    }
}

/// Whether a proxy that answered `status` is left alone for a while: it's not there (404) or
/// broken (5xx). A 429 only limits that one request, so the next song asks again.
fn proxy_down_for(status: reqwest::StatusCode) -> bool {
    status == reqwest::StatusCode::NOT_FOUND || status.is_server_error()
}

fn jwt_seconds_left(jwt: &str) -> i64 {
    use base64::Engine;
    let Some(payload) = jwt.split('.').nth(1) else { return 0 };
    let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')) else {
        return 0;
    };
    let exp = serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| v["exp"].as_i64()).unwrap_or(0);
    let now = crate::unix_secs() as i64;
    exp - now
}

// ------------------------------------------------------------------- provider results

/// Whether a stream is a clean Better Lyrics answer: one with its `metadata` or `done`
/// event, and no `error` event. An error or rate-limit payload also comes back as a 200,
/// and would read as "no lyrics". Only the lyrics cache goes by this; what the stream
/// holds is shown either way.
fn stream_clean(body: &str) -> bool {
    let (mut answered, mut error) = (false, false);
    for line in body.lines() {
        match line.strip_prefix("event:").map(str::trim) {
            Some("metadata" | "done") => answered = true,
            Some("error") => error = true,
            _ => {}
        }
    }
    answered && !error
}

/// Every provider's lyrics out of a complete SSE response (`processStreamData`).
pub fn from_stream(body: &str, q: &Query) -> Vec<Lyrics> {
    let mut out: Vec<Lyrics> = Vec::new();
    let mut dur_ms = q.duration.unwrap_or(0) as i32 * 1000;
    let (mut title, mut artist) = (q.song.to_owned(), q.artist.to_owned());
    for block in body.split("\n\n").flat_map(|b| b.split("\r\n\r\n")) {
        let mut event = "";
        let mut data = String::new();
        for line in block.lines() {
            if let Some(e) = line.strip_prefix("event:") {
                event = e.trim();
            } else if let Some(d) = line.strip_prefix("data:") {
                data.push_str(d.trim());
            }
        }
        if data.is_empty() || data == "[DONE]" {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&data) else { continue };
        if event == "metadata" {
            if let Some(d) = v["duration"].as_str().and_then(|d| d.parse::<f64>().ok()).or_else(|| v["duration"].as_f64()) {
                dur_ms = (d * 1000.0) as i32;
            }
            if let Some(s) = v["song"].as_str() {
                title = s.to_owned();
            }
            if let Some(a) = v["artist"].as_str() {
                artist = a.to_owned();
            }
            continue;
        }
        let r = &v["results"];
        let s = |k: &str| r[k].as_str().filter(|s| !s.is_empty());
        let mut push = |p: Provider, lines: Vec<Line>, lang: Option<String>, writers: Vec<String>| {
            if let Some(l) = Lyrics::new(p, lines, lang, writers) {
                out.retain(|o| o.provider != p);
                out.push(l);
            }
        };
        match v["provider"].as_str().unwrap_or_default() {
            "lrclib" => {
                if let Some(t) = s("synced") {
                    push(Provider::LrclibSynced, parse_lrc(t, dur_ms), None, lrc_songwriters(t));
                }
                if let Some(t) = s("plain") {
                    push(Provider::LrclibPlain, parse_plain(t), None, vec![]);
                }
            }
            "kugou" => {
                if let Some(t) = s("lyrics").and_then(|t| serde_json::from_str::<Value>(t).ok()).and_then(|j| j["lyrics"].as_str().map(str::to_owned)) {
                    push(Provider::LegatoSynced, parse_lrc(&t, dur_ms), None, lrc_songwriters(&t));
                }
            }
            "qq" => {
                if let Some(t) = s("lyrics").and_then(|t| serde_json::from_str::<Value>(t).ok()).and_then(|j| j["lyrics"].as_str().map(str::to_owned)) {
                    push(Provider::PortatoRich, parse_qrc(&t, dur_ms, Some((&title, &artist))), None, qrc_songwriters(&t));
                }
            }
            "golyrics" => {
                if let Some(raw) = s("lyrics") {
                    let ttml = serde_json::from_str::<Value>(raw).ok().and_then(|j| j["ttml"].as_str().map(str::to_owned)).unwrap_or_else(|| raw.to_owned());
                    let t = parse_ttml(&ttml, dur_ms);
                    let p = if t.word_synced { Provider::BLyricsRich } else { Provider::BLyricsSynced };
                    push(p, t.lines, t.language, t.songwriters);
                }
            }
            "binimum" => {
                if let Some(raw) = s("lyrics") {
                    let t = parse_ttml(raw, dur_ms);
                    let word = match r["timingType"].as_str() {
                        Some("syllable") => true,
                        Some("line") => false,
                        _ => t.word_synced,
                    };
                    let p = if word { Provider::BinimumRich } else { Provider::BinimumSynced };
                    push(p, t.lines, t.language, t.songwriters);
                }
            }
            _ => {}
        }
    }
    out
}

/// A name for comparing: letters and digits only, in one width and case, with "Slowed
/// Down" and "Speed Up" spelt as the shorter forms other releases use.
fn netease_norm(name: &str) -> String {
    let n: String = name.nfkc().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    n.replace("sloweddown", "slowed").replace("speedup", "spedup")
}

/// A NetEase song's or artist's name and its other names, for comparing.
fn netease_names(v: &Value) -> Vec<String> {
    let other = ["alia", "alias", "tns", "transNames"].into_iter().filter_map(|k| v[k].as_array()).flatten().filter_map(Value::as_str);
    v["name"].as_str().into_iter().chain(other).map(netease_norm).filter(|n| !n.is_empty()).collect()
}

/// Latin letters, accented ones too.
fn latin(s: &str) -> bool {
    s.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_ascii() || matches!(c, '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}'))
}

/// The title before its translation: "晴天" for "晴天 (Sunny Day)", "孤勇者" for "孤勇者 -
/// Warrior of the Darkness", and for "孤勇者 (《英雄聯盟》主題曲) - Warrior of the Darkness"
/// too, one at a time from the end. Only a title in another script has one, and a bracket
/// or dash naming a version ("(Live)", "- Slowed") or a guest ("(feat. Someone)") isn't a
/// translation. After a dash it's Latin letters alone, as "A - B" can be all of a title.
/// What's left is as YouTube wrote it, full-width letters and all.
fn title_before_translation(title: &str) -> Option<String> {
    before_translation(title, false)
}

/// The title to scrobble: the song's own, without the romanized or English one YouTube adds
/// after it ("夜に駆ける" for "夜に駆ける (Yoru ni Kakeru)"). A bracket in the title's own
/// script ("(TVサイズ)") is part of it.
pub(crate) fn scrobble_title(title: &str) -> String {
    before_translation(title, true).unwrap_or_else(|| title.to_owned())
}

/// `title_before_translation`, or with `latin_only` taking off only what's in Latin letters.
fn before_translation(title: &str, latin_only: bool) -> Option<String> {
    const VERSION_WORDS: &[&str] =
        &["live", "remix", "mix", "edit", "slowed", "sped", "speed", "nightcore", "daycore", "reverb", "acoustic", "instrumental", "inst", "version", "ver", "cover", "demo", "karaoke", "remaster", "remastered", "piano", "tv", "short", "vocal", "from"];
    const GUEST_WORDS: &[&str] = &["feat", "ft", "featuring", "with", "w", "prod"];
    const OPEN: [char; 5] = ['(', '[', '（', '［', '【'];
    const CLOSE: [char; 5] = [')', ']', '）', '］', '】'];
    // In one width, so "（Ｌｉｖｅ）" reads as "(Live)".
    let fold = |s: &str| s.nfkc().collect::<String>();
    let t = title.trim_end();
    let (base, extra) = match t.rfind(OPEN) {
        Some(open) if t.ends_with(CLOSE) => t.split_at(open),
        _ => [" - ", " – ", " — ", " － "].into_iter().find_map(|dash| t.rsplit_once(dash)).filter(|(_, extra)| extra.chars().any(char::is_alphabetic) && latin(&fold(extra)))?,
    };
    // A bracket inside another ("曲 (Foo (Bar))") isn't cut in two.
    if extra.matches(CLOSE).count() > 1 || base.matches(OPEN).count() != base.matches(CLOSE).count() {
        return None;
    }
    let extra = fold(extra).to_lowercase();
    if latin_only && !(extra.chars().any(char::is_alphabetic) && latin(&extra)) {
        return None;
    }
    let mut words = extra.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let guest = words.clone().next().is_some_and(|w| GUEST_WORDS.contains(&w));
    let version = words.any(|w| VERSION_WORDS.contains(&w)) || ["版", "现场", "現場", "伴奏", "翻唱"].iter().any(|w| extra.contains(w));
    let base = (!guest && !version && base.chars().any(char::is_alphabetic) && !latin(&fold(base))).then(|| base.trim_end().to_owned())?;
    Some(before_translation(&base, latin_only).unwrap_or(base))
}

/// The NetEase recordings that are this song, best first: the same title (or the title
/// before its translation, or one of the hit's other names), an artist going by the
/// artist's name, and a length within 4 s. Slowed and sped-up releases say so in their
/// titles, so they only match their own entry. When YouTube writes the artist in another
/// script ("Kenshi Yonezu" for 米津玄師), the title has to match, the length be within a
/// second, and every such hit be by the same artist. A hit with the whole title beats one
/// with the title before its translation. After the best come its other releases: the same
/// name by the same artists, within a second of its length, whether or not NetEase gives
/// them the artist's other name ("Lemon" on the album isn't by "Kenshi Yonezu").
fn netease_matches(hits: &Value, title: &str, artist: &str, duration: u32) -> Vec<u64> {
    struct Hit<'a> {
        shortened: bool,
        // Only another name of it ("Lemon (Live)", also known as "Lemon") is the title.
        aliased: bool,
        delta: u64,
        id: u64,
        length: u64,
        name: String,
        first: &'a str,
        credits: Vec<String>,
    }
    let titles: Vec<String> = std::iter::once(title.to_owned()).chain(title_before_translation(title)).map(|t| netease_norm(&t)).filter(|t| !t.is_empty()).collect();
    let (artist_latin, artist) = (latin(artist), netease_norm(artist));
    if titles.is_empty() || artist.is_empty() {
        return vec![];
    }
    // Every hit with the title, and which of them are by the artist's name or by length.
    let mut all = Vec::new();
    let mut named = Vec::new();
    let mut by_length = Vec::new();
    for song in hits.as_array().into_iter().flatten() {
        let (Some(id), Some(length)) = (song["id"].as_u64(), song["dt"].as_u64().or_else(|| song["duration"].as_u64())) else { continue };
        let delta = length.abs_diff(u64::from(duration));
        let artists = song["ar"].as_array().or_else(|| song["artists"].as_array()).map(Vec::as_slice).unwrap_or_default();
        let names = netease_names(song);
        if delta > 4000 || !names.iter().any(|n| titles.contains(n)) {
            continue;
        }
        let first = artists.first().and_then(|a| a["name"].as_str()).unwrap_or_default();
        let mut credits: Vec<String> = artists.iter().map(|a| netease_norm(a["name"].as_str().unwrap_or_default())).collect();
        credits.sort();
        let shortened = !names.contains(&titles[0]);
        let name = netease_norm(song["name"].as_str().unwrap_or_default());
        let hit = Hit { shortened, aliased: !titles.contains(&name), delta, id, length, name, first, credits };
        if artists.iter().any(|a| netease_names(a).contains(&artist)) {
            named.push(all.len());
        } else if !first.is_empty() && delta <= 1000 && latin(first) != artist_latin {
            by_length.push(all.len());
        }
        all.push(hit);
    }
    // By length alone, only when every such hit is by one artist.
    let picks = if !named.is_empty() || by_length.windows(2).any(|w| all[w[0]].first != all[w[1]].first) { named } else { by_length };
    let Some(best) = picks.iter().map(|&i| &all[i]).min_by_key(|h| (h.shortened, h.aliased, h.delta, h.id)) else { return vec![] };
    let mut same: Vec<&Hit> = all.iter().filter(|h| h.name == best.name && h.credits == best.credits && h.length.abs_diff(best.length) <= 1000).collect();
    same.sort_by_key(|h| (h.id != best.id, h.delta, h.id));
    same.iter().map(|h| h.id).collect()
}

/// Lines of NetEase's own that aren't lyrics: who holds the rights, and "pure music,
/// enjoy" on instrumentals.
fn netease_notice(t: &str) -> bool {
    t.contains("纯音乐，请欣赏") || split_label(t.trim()).is_some_and(|(label, _)| label.contains("版权"))
}

/// The writers on NetEase's credit lines, which come as JSON (`{"t":0,"c":[{"tx":"作词: "},{"tx":"米津玄師"}]}`)
/// ahead of the timed lines.
fn netease_songwriters(text: &str) -> Vec<String> {
    let credits = text.lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).map(|v| {
        v["c"].as_array().into_iter().flatten().filter_map(|c| c["tx"].as_str()).collect::<String>()
    });
    dedup(credits.flat_map(|c| writers_on(&c)).chain(lrc_songwriters(text)).collect())
}

/// A `yrc` time in ms, if a song could have it (up to a day).
fn yrc_ms(s: &str) -> Option<i32> {
    s.trim().parse().ok().filter(|ms| (0..=86_400_000).contains(ms))
}

/// `(start,dur,0)`: a `yrc` word's timing in ms, and what follows it.
fn yrc_stamp(s: &str) -> Option<(i32, i32, &str)> {
    let (inner, after) = s.strip_prefix('(')?.split_once(')')?;
    let mut n = inner.split(',');
    let (Some(start), Some(dur), Some(flag), None) = (n.next().and_then(yrc_ms), n.next().and_then(yrc_ms), n.next(), n.next()) else { return None };
    flag.trim().parse::<i32>().ok()?;
    Some((start, dur, after))
}

/// NetEase's word-timed `yrc`: `[start,dur](start,dur,0)word(start,dur,0)word…` a line, in ms.
fn parse_yrc(text: &str, song_ms: i32) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let Some((head, mut rest)) = raw.trim().strip_prefix('[').and_then(|r| r.split_once(']')) else { continue };
        let Some((Some(start), Some(dur))) = head.split_once(',').map(|(s, d)| (yrc_ms(s), yrc_ms(d))) else { continue };
        let mut parts: Vec<Part> = Vec::new();
        while let Some(c) = rest.chars().next() {
            if let Some((start, dur, after)) = yrc_stamp(rest) {
                parts.push(Part { start, dur, text: String::new(), bg: false });
                rest = after;
            } else {
                if let Some(p) = parts.last_mut() {
                    p.text.push(c);
                }
                rest = &rest[c.len_utf8()..];
            }
        }
        let text = parts.iter().map(|p| p.text.as_str()).collect::<String>().trim().to_owned();
        if text.is_empty() || is_credit_line(&text) || netease_notice(&text) {
            continue;
        }
        lines.push(Line { start, dur, text, parts, ..Default::default() });
    }
    insert_instrumentals(lines, song_ms)
}

/// A line with words to sing.
fn sung(l: &Line) -> bool {
    !l.instrumental && !l.text.trim().is_empty()
}

/// Puts each line of a translation (or with `roman`, a romanization) on the sung line
/// starting nearest it, within 80 ms. A line takes one, and the nearest line gets it.
fn attach_extras(lines: &mut [Line], extras: &[Line], roman: bool) {
    for e in extras {
        let near = lines.iter().enumerate().filter(|(_, l)| sung(l) && l.start.abs_diff(e.start) <= 80).min_by_key(|(_, l)| l.start.abs_diff(e.start));
        let Some(i) = near.map(|(i, _)| i) else { continue };
        let line = &mut lines[i];
        if line.text == e.text {
            continue;
        }
        if roman {
            line.romanization.get_or_insert_with(|| e.text.clone());
        } else if line.translations.is_empty() {
            line.translations.push(("zh-Hans".to_owned(), e.text.clone()));
        }
    }
}

/// NetEase's lyrics in every timing it has: word-timed (`yrc`), by line (`lrc`), or as
/// plain text when its `lrc` has no times. Its translation (`tlyric`, into Chinese) and
/// romanization (`romalrc`) are LRC tracks of their own, stamped like `lrc`'s lines;
/// `ytlrc` and `yromalrc` are the same, stamped like `yrc`'s.
fn netease_lyrics(value: &Value, song_ms: i32) -> Vec<Lyrics> {
    let text = |k: &str| value[k]["lyric"].as_str().unwrap_or_default();
    // The credit lines are JSON; the rest is LRC.
    let lrc_only = |t: &str| t.lines().filter(|l| !l.trim_start().starts_with('{')).collect::<Vec<_>>().join("\n");
    let extra = |k: &str| parse_lrc(&lrc_only(text(k)), song_ms).into_iter().filter(|l| !l.text.trim().is_empty()).collect::<Vec<_>>();
    let writers = netease_songwriters(&format!("{}\n{}", text("lrc"), text("yrc")));
    let mut lines = parse_lrc(&lrc_only(text("lrc")), song_ms);
    lines.retain(|l| !netease_notice(&l.text));
    attach_extras(&mut lines, &extra("tlyric"), false);
    attach_extras(&mut lines, &extra("romalrc"), true);
    let mut out = Vec::new();
    let mut words = parse_yrc(text("yrc"), song_ms);
    attach_extras(&mut words, &extra("ytlrc"), false);
    attach_extras(&mut words, &extra("yromalrc"), true);
    // Without those, a `yrc` line takes the extras of `lrc`'s line with the same words: in
    // order when both have the same lines, else the nearest within a second, as `yrc` is
    // timed a little differently.
    let same = |a: &Line, b: &Line| netease_norm(&a.text) == netease_norm(&b.text);
    let by_line: Vec<&Line> = lines.iter().filter(|l| sung(l)).collect();
    let word_lines: Vec<&mut Line> = words.iter_mut().filter(|l| sung(l)).collect();
    let in_order = by_line.len() == word_lines.len() && by_line.iter().zip(&word_lines).all(|(a, b)| same(a, b));
    for (i, line) in word_lines.into_iter().enumerate() {
        let near = || by_line.iter().copied().filter(|l| same(l, line) && l.start.abs_diff(line.start) <= 1000).min_by_key(|l| l.start.abs_diff(line.start));
        let Some(from) = (if in_order { Some(by_line[i]) } else { near() }) else { continue };
        if line.translations.is_empty() {
            line.translations = from.translations.clone();
        }
        if line.romanization.is_none() {
            line.romanization = from.romanization.clone();
        }
    }
    out.extend(Lyrics::new(Provider::NeteaseWord, words, None, writers.clone()));
    // An untimed `lrc` comes as bare lines, or every line at one time.
    let starts: Vec<i32> = lines.iter().filter(|l| sung(l)).map(|l| l.start).collect();
    if starts.windows(2).any(|w| w[0] != w[1]) || (starts.len() == 1 && starts[0] > 0) {
        out.extend(Lyrics::new(Provider::NeteaseSynced, lines, None, writers));
    } else {
        let plain = if lines.is_empty() { parse_plain(&lrc_only(text("lrc"))) } else { lines.into_iter().map(|l| Line { text: l.text, ..Default::default() }).collect() };
        let meta = |t: &str| t.starts_with('[') && t.ends_with(']');
        let plain: Vec<Line> = plain.into_iter().filter(|l| !meta(l.text.trim()) && !netease_notice(&l.text) && !is_credit_line(&l.text)).collect();
        out.extend(Lyrics::new(Provider::NeteasePlain, plain, None, writers).filter(usable));
    }
    out
}

/// How far a LRCLib hit's length is from a song's (ms).
fn lrclib_off(h: &Value, dur_ms: i32) -> i32 {
    h["duration"].as_f64().map_or(i32::MAX, |d| ((d * 1000.0) as i32 - dur_ms).abs())
}

/// The closest of LRCLib's word-timed hits for a song `dur_ms` long. The search also finds
/// other versions by part of their title, and these go ahead of line-timed lyrics made for
/// this one, so the whole title has to match.
fn lrclib_words(hits: &[Value], title: &str, dur_ms: i32) -> Option<Lyrics> {
    let title = lrclib_name(title);
    let mut near: Vec<&Value> = hits
        .iter()
        .filter(|h| h["hasWordSync"] == true && lrclib_off(h, dur_ms) <= 3000 && h["trackName"].as_str().is_some_and(|t| lrclib_name(t) == title))
        .collect();
    near.sort_by_key(|h| lrclib_off(h, dur_ms));
    near.into_iter().filter_map(|h| parse_lyricsfile(h["lyricsfile"].as_str()?, dur_ms)).find(|l| l.sync == Sync::Word && usable(l))
}

/// The best of LRCLib's search hits for `title`, `dur_ms` long.
fn from_lrclib(hits: &[Value], title: &str, dur_ms: i32) -> Vec<Lyrics> {
    let off = |h: &Value| lrclib_off(h, dur_ms);
    let text = |h: &Value, k: &str| h[k].as_str().filter(|t| !t.trim().is_empty()).map(str::to_owned);
    let Some(best) = hits
        .iter()
        .filter(|h| h["instrumental"] != true && off(h) <= 3000)
        .min_by_key(|h| (text(h, "syncedLyrics").is_none(), off(h)))
    else {
        return vec![];
    };
    let mut out = Vec::from_iter(lrclib_words(hits, title, dur_ms));
    if let Some(t) = text(best, "syncedLyrics") {
        out.extend(Lyrics::new(Provider::LrclibSynced, parse_lrc(&t, dur_ms), None, lrc_songwriters(&t)));
    }
    if let Some(t) = text(best, "plainLyrics") {
        out.extend(Lyrics::new(Provider::LrclibPlain, parse_plain(&t), None, vec![]));
    }
    out
}

fn from_lrclib_manual(hits: &[Value], title: &str, duration: Option<u32>) -> Vec<Lyrics> {
    if let Some(d) = duration.filter(|d| *d > 0) {
        return from_lrclib(hits, title, d.min(86_400) as i32 * 1000);
    }
    let text = |h: &Value, k: &str| h[k].as_str().filter(|t| !t.trim().is_empty()).map(str::to_owned);
    let Some(best) = hits
        .iter()
        .filter(|h| h["instrumental"] != true && (text(h, "syncedLyrics").is_some() || text(h, "plainLyrics").is_some()))
        .min_by_key(|h| text(h, "syncedLyrics").is_none())
    else {
        return vec![];
    };
    let dur_ms = (best["duration"].as_f64().unwrap_or(0.0) * 1000.0) as i32;
    let mut out = Vec::from_iter(lrclib_words(hits, title, dur_ms));
    if let Some(t) = text(best, "syncedLyrics") {
        out.extend(Lyrics::new(Provider::LrclibSynced, parse_lrc(&t, dur_ms), None, lrc_songwriters(&t)));
    }
    if let Some(t) = text(best, "plainLyrics") {
        out.extend(Lyrics::new(Provider::LrclibPlain, parse_plain(&t), None, vec![]));
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpeedEdit {
    Slowed,
    SpedUp,
}

impl SpeedEdit {
    fn from_marker(marker: &str) -> Option<Self> {
        let marker = lrclib_name(&marker.replace('-', " "));
        let marker = marker.split_once('+').filter(|(_, rest)| rest.trim() == "reverb").map_or(marker.as_str(), |(speed, _)| speed);
        match marker.trim() {
            "slowed down" | "slowed" | "super slowed" | "daycore" => Some(Self::Slowed),
            "sped up" | "speed up" | "nightcore" => Some(Self::SpedUp),
            _ => None,
        }
    }

    fn ratio(self, duration: f64, original: f64) -> Option<f64> {
        let ratio = duration / original;
        let range = match self {
            Self::Slowed => 1.02..=2.0,
            Self::SpedUp => 0.5..=0.98,
        };
        range.contains(&ratio).then_some(ratio)
    }
}

/// A speed marker has its own brackets or is set off at one end of the title.
fn original_title(title: &str) -> Option<(String, SpeedEdit)> {
    const BRACKETS: &[(char, char)] = &[
        ('(', ')'), ('[', ']'), ('{', '}'), ('<', '>'),
        ('（', '）'), ('［', '］'), ('｛', '｝'), ('＜', '＞'),
        ('【', '】'), ('「', '」'), ('『', '』'), ('〈', '〉'), ('《', '》'), ('〔', '〕'), ('⟨', '⟩'),
    ];
    for (i, c) in title.char_indices() {
        if let Some((_, close)) = BRACKETS.iter().find(|(open, _)| *open == c)
            && let Some((marker, after)) = title[i + c.len_utf8()..].split_once(*close)
            && let Some(edit) = SpeedEdit::from_marker(marker)
        {
            let original = [title[..i].trim(), after.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
            return (!original.is_empty()).then_some((original, edit));
        }
    }
    for (i, dash) in title.match_indices(['-', '–', '—']) {
        let (lead, tail) = (title[..i].trim(), title[i + dash.len()..].trim());
        if lead.is_empty() || tail.is_empty() {
            continue;
        }
        if let Some(edit) = SpeedEdit::from_marker(lead) {
            return Some((tail.to_owned(), edit));
        }
        if let Some(edit) = SpeedEdit::from_marker(tail) {
            return Some((lead.to_owned(), edit));
        }
    }
    None
}

/// The original to look for when `q` is a speed edit with no synced lyrics of its own.
/// YouTube Music's don't count: it can give an edit the original's times.
fn original_lookup(q: &Query<'_>, sources: &[Lyrics]) -> Option<(String, SpeedEdit, f64)> {
    let duration = q.duration.filter(|d| *d > 0)?;
    if q.main_artist.trim().is_empty() || sources.iter().any(|l| l.provider != Provider::YoutubeSynced && l.sync != Sync::None && usable(l)) {
        return None;
    }
    let (title, edit) = original_title(q.bare_song)?;
    Some((title, edit, f64::from(duration)))
}

fn lrclib_name(name: &str) -> String {
    let lower: String = name.nfkc().flat_map(char::to_lowercase).collect();
    lower.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn from_lrclib_original(hits: &[Value], title: &str, artist: &str, edit: SpeedEdit, duration: f64) -> Option<Lyrics> {
    let (title, artist) = (lrclib_name(title), lrclib_name(artist));
    let candidates: Vec<_> = hits.iter().filter_map(|h| {
        if h["instrumental"] == true || lrclib_name(h["trackName"].as_str()?) != title || lrclib_name(h["artistName"].as_str()?) != artist {
            return None;
        }
        let length = h["duration"].as_f64().filter(|d| *d > 0.0)?;
        let text = h["syncedLyrics"].as_str()?;
        let lines = parse_lrc(text, (length * 1000.0).round() as i32);
        let lyrics = Lyrics::new(Provider::OriginalRetimed, lines, None, lrc_songwriters(text))?;
        (lyrics.sync != Sync::None && usable(&lyrics)).then_some((length, lyrics))
    }).collect();

    // The most uploads within a second of the same length, then the first sheet in that
    // group. Search order breaks a tie between groups.
    let near = |a: f64, b: f64| (a - b).abs() <= 1.0;
    let (centre, _) = candidates.iter().rev().max_by_key(|(length, _)| candidates.iter().filter(|(d, _)| near(*length, *d)).count())?;
    let centre = *centre;
    let (length, mut lyrics) = candidates.into_iter().find(|(length, _)| near(centre, *length))?;
    scale_timestamps(&mut lyrics.lines, edit.ratio(duration, length)?);
    Some(lyrics)
}

fn scale_timestamps(lines: &mut [Line], ratio: f64) {
    let scale = |ms: i32| (f64::from(ms) * ratio).round() as i32;
    for line in lines {
        line.start = scale(line.start);
        line.dur = scale(line.dur);
        for part in line.parts.iter_mut().chain(&mut line.timed_roman) {
            part.start = scale(part.start);
            part.dur = scale(part.dur);
        }
    }
}

/// YouTube Music's own lyrics for a song `song_ms` long: its Lyrics tab as the mobile app
/// gets it (`innertube::timed_lyrics`), when every line has its time, and the tab's `text`.
pub fn from_youtube(text: &str, tab: &Value, song_ms: i32) -> Vec<Lyrics> {
    let lines = tab["contents"]["elementRenderer"]["newElement"]["type"]["componentType"]["model"]["timedLyricsModel"]["lyricsData"]["timedLyricsData"].as_array();
    let ms = |v: &Value| v.as_str()?.parse::<i32>().ok();
    let timed = lines
        .into_iter()
        .flatten()
        .map(|l| {
            let start = ms(&l["cueRange"]["startTimeMilliseconds"])?;
            let end = ms(&l["cueRange"]["endTimeMilliseconds"])?;
            Some(Line { start, dur: end - start, text: l["lyricLine"].as_str()?.trim().to_owned(), ..Default::default() })
        })
        .collect::<Option<Vec<_>>>()
        // Times past the song's end are another version's, as some sped-up songs have. The
        // song's length is in whole seconds.
        .filter(|t| song_ms == 0 || t.iter().all(|l| l.start < song_ms + 1000));
    // A note stands for a stretch nobody sings over.
    let sung = timed.unwrap_or_default().into_iter().filter(|l| l.text != "♪").collect();
    let synced = Lyrics::new(Provider::YoutubeSynced, insert_instrumentals(sung, song_ms), None, vec![]);
    let plain = Lyrics::new(Provider::YoutubePlain, parse_plain(text), None, vec![]).filter(usable);
    synced.into_iter().chain(plain).collect()
}

/// A Unison answer (`unison.ts`): TTML, LRC or plain text.
fn from_unison(data: &Value, video_id: &str, dur_ms: i32) -> Vec<Lyrics> {
    let (Some(format), Some(text)) = (data["format"].as_str(), data["lyrics"].as_str()) else { return vec![] };
    let lyrics = match format {
        "ttml" => {
            let t = parse_ttml(text, dur_ms);
            let p = if t.word_synced { Provider::UnisonRich } else { Provider::UnisonSynced };
            Lyrics::new(p, t.lines, t.language, t.songwriters)
        }
        "lrc" => {
            let p = if data["syncType"] == "richsync" { Provider::UnisonWord } else { Provider::UnisonSynced };
            Lyrics::new(p, parse_lrc(text, dur_ms), data["language"].as_str().map(str::to_owned), lrc_songwriters(text))
        }
        "plain" => Lyrics::new(Provider::UnisonPlain, parse_plain(text), None, vec![]),
        _ => None,
    };
    let s = |v: &Value| v.as_str().filter(|t| !t.trim().is_empty()).map(str::to_owned);
    let sub = &data["submitter"];
    let credit = UnisonCredit {
        video_id: s(&data["videoId"]).unwrap_or_else(|| video_id.to_owned()),
        submitter: s(&sub["displayName"]).zip(s(&sub["keyId"])),
    };
    lyrics.into_iter().map(|l| Lyrics { unison: Some(credit.clone()), ..l }).collect()
}

// ------------------------------------------------------------------- shared helpers

/// Gaps over this long between sung lines become instrumental lines.
const INSTRUMENTAL_GAP_MS: i32 = 5000;

/// `et`: instrumental lines for long gaps before, between and after the sung lines.
fn insert_instrumentals(mut lines: Vec<Line>, song_ms: i32) -> Vec<Line> {
    if lines.is_empty() {
        return lines;
    }
    // A line that ends before it starts (a TTML line with no `end`, or `end="00:00:00.000"`
    // as on Unison's "Cinderella", #254) runs to the next line, the last to the song's end.
    for i in 0..lines.len() {
        if lines[i].dur < 0 {
            let until = lines.get(i + 1).map_or(song_ms, |n| n.start);
            lines[i].dur = (until - lines[i].start).max(0);
        }
    }
    let gap = |start: i32, dur: i32| Line { start, dur, instrumental: true, ..Default::default() };
    let mut out = Vec::with_capacity(lines.len() + 4);
    if lines[0].start > INSTRUMENTAL_GAP_MS {
        out.push(gap(0, lines[0].start));
    }
    let n = lines.len();
    // The latest end, not the last line's: one with a bad end would otherwise put a
    // break spanning the whole song at the bottom, which the view follows all along.
    let last_end = lines.iter().map(Line::end).max().unwrap_or(0);
    for (i, l) in lines.iter().enumerate() {
        out.push(l.clone());
        if i + 1 < n {
            let end = l.end();
            let f = lines[i + 1].start - end;
            if f > INSTRUMENTAL_GAP_MS {
                out.push(gap(end, f));
            }
        }
    }
    if song_ms - last_end > INSTRUMENTAL_GAP_MS {
        out.push(gap(last_end, song_ms - last_end));
    }
    out
}

// Credit lines ("作词 : …", "Written by: …") that some providers put in the lyrics.
const WRITER_TAGS: &[&str] = &["词", "詞", "作词", "作詞", "曲", "作曲", "词曲", "詞曲", "作词作曲", "作詞作曲", "writtenby", "lyricsby", "composedby", "lyricist", "composer"];
const CREDIT_TAGS: &[&str] = &[
    "编曲", "編曲", "和声", "和聲", "混音", "吉他", "制作人", "製作人", "演唱", "原唱", "翻唱", "后期", "後期", "和音", "录音", "錄音", "策划", "策劃", "伴奏", "美工", "海报", "海報", "旁白", "producedby",
    "arrangedby", "mixing", "mastering", "vocal", "vocals", "guitar", "bass", "drums", "producer", "arranger",
];
const CREDIT_SUFFIXES: &[char] = &['词', '詞', '曲', '声', '聲', '音'];

fn norm_tag(t: &str) -> String {
    t.to_lowercase().split_whitespace().collect()
}

fn is_credit_tag(t: &str) -> bool {
    WRITER_TAGS.contains(&t) || CREDIT_TAGS.contains(&t) || (t.chars().count() <= 4 && t.ends_with(CREDIT_SUFFIXES))
}

fn tag_pieces(n: &str) -> Vec<String> {
    let no_latin: String = n.chars().filter(|c| !c.is_ascii_lowercase()).collect();
    no_latin.split(['/', '&', '、', ',', '，', '・', '·']).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// `X`: a label that only names credits.
fn is_credit_label(t: &str) -> bool {
    let n = norm_tag(t);
    if WRITER_TAGS.contains(&n.as_str()) || CREDIT_TAGS.contains(&n.as_str()) {
        return true;
    }
    let pieces = tag_pieces(&n);
    !pieces.is_empty() && pieces.iter().all(|p| is_credit_tag(p))
}

fn is_writer_label(t: &str) -> bool {
    let n = norm_tag(t);
    WRITER_TAGS.contains(&n.as_str()) || (is_credit_label(t) && tag_pieces(&n).iter().any(|p| WRITER_TAGS.contains(&p.as_str())))
}

fn split_label(t: &str) -> Option<(&str, &str)> {
    let i = t.find([':', '：'])?;
    let sep = t[i..].chars().next()?.len_utf8();
    let (name, rest) = (&t[..i], t[i + sep..].trim_start());
    (!name.is_empty() && !rest.is_empty()).then_some((name, rest))
}

/// `yt`: a "Label: names" credit line rather than a lyric.
fn is_credit_line(t: &str) -> bool {
    split_label(t.trim()).is_some_and(|(name, _)| is_credit_label(name))
}

fn split_names(t: &str) -> Vec<String> {
    t.split(['/', '、', '，', ',']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// `tt`: the writers named on a credit line.
fn writers_on(t: &str) -> Vec<String> {
    match split_label(t.trim()) {
        Some((name, rest)) if is_writer_label(name) => split_names(rest),
        _ => vec![],
    }
}

fn dedup(names: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let n = n.trim().to_owned();
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

// ------------------------------------------------------------------- LRC

/// `V`: an LRC timestamp (`mm:ss.xx`, `h:mm:ss.xx` or seconds) in ms.
fn lrc_time(t: &str) -> i32 {
    let p: Vec<&str> = t.split(':').collect();
    let s = match p.len() {
        1 => p[0].parse::<f64>().unwrap_or(0.0) * 1000.0,
        2 => p[0].parse::<f64>().unwrap_or(0.0).trunc() * 60_000.0 + p[1].parse::<f64>().unwrap_or(0.0) * 1000.0,
        3 => p[0].parse::<f64>().unwrap_or(0.0).trunc() * 3_600_000.0 + p[1].parse::<f64>().unwrap_or(0.0).trunc() * 60_000.0 + p[2].parse::<f64>().unwrap_or(0.0) * 1000.0,
        _ => 0.0,
    };
    s.round() as i32
}

const LRC_META_TAGS: &[&str] = &["ti", "ar", "al", "au", "lr", "length", "by", "offset", "re", "tool", "ve", "#"];

/// `[mm:ss.xx]` tags, and `[mm:ss]` ones in front of the words: (byte range, time text).
fn line_stamps(s: &str) -> Vec<(std::ops::Range<usize>, &str)> {
    stamps(s, '[', ']')
}

/// `<mm:ss.xx>` word stamps.
fn word_stamps(s: &str) -> Vec<(std::ops::Range<usize>, &str)> {
    stamps(s, '<', '>')
}

fn stamps(s: &str, open: char, close: char) -> Vec<(std::ops::Range<usize>, &str)> {
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let mut out: Vec<(std::ops::Range<usize>, &str)> = Vec::new();
    let mut i = 0;
    // Nothing but line stamps so far. Further on, "[12:30]" is one of the words.
    let mut front = open == '[';
    while let Some(o) = s[i..].find(open) {
        let o = i + o;
        let Some(c) = s[o + 1..].find(close) else { break };
        let inner = &s[o + 1..o + 1 + c];
        front &= s[out.last().map_or(0, |(r, _)| r.end)..o].trim().is_empty();
        let parts: Vec<&str> = inner.split(':').collect();
        // Three parts need a fraction: "[00:12:34]" in some files is 12.34
        // seconds, not 12 minutes and 34 seconds.
        let is_time = (2..=3).contains(&parts.len())
            && parts[..parts.len() - 1].iter().all(|p| digits(p))
            && parts[parts.len() - 1]
                .split_once('.')
                .map_or(front && parts.len() == 2 && digits(parts[parts.len() - 1]), |(a, b)| digits(a) && digits(b));
        if is_time {
            out.push((o..o + c + 2, inner));
            i = o + c + 2;
        } else {
            i = o + open.len_utf8();
        }
    }
    out
}

/// Text and stamps alternating, the way JS `split` with a capture group returns them.
fn split_stamps(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    for (r, t) in word_stamps(s) {
        out.push(&s[at..r.start]);
        out.push(t);
        at = r.end;
    }
    out.push(&s[at..]);
    out
}

fn remove_ranges(s: &str, ranges: &[(std::ops::Range<usize>, &str)]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    for (r, _) in ranges {
        out.push_str(&s[at..r.start]);
        at = r.end;
    }
    out.push_str(&s[at..]);
    out
}


/// Singer labels in enhanced LRC ("v1:", "v2:") name who sings. They are not
/// words, so they stay out of the text and the karaoke parts.
fn without_singer_label(s: &str) -> String {
    fn label_end(t: &str) -> Option<usize> {
        let rest = t.strip_prefix(['v', 'V'])?;
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 {
            return None;
        }
        let after = &rest[digits..];
        let colon = after.chars().next().filter(|c| *c == ':' || *c == '：')?;
        Some(t.len() - after.len() + colon.len_utf8())
    }
    let t = s.trim_start();
    if let Some(end) = label_end(t) {
        return t[end..].trim_start().to_owned();
    }
    // The label can also sit just after the first word stamp.
    if let Some((range, _)) = word_stamps(t).first().filter(|(range, _)| range.start == 0) {
        let rest = t[range.end..].trim_start();
        if let Some(end) = label_end(rest) {
            return format!("{}{}", &t[..range.end], rest[end..].trim_start());
        }
    }
    s.to_owned()
}

/// `parseLRC`: line LRC, enhanced (word-by-word) LRC and `[bg: …]` background vocals.
pub fn parse_lrc(text: &str, song_ms: i32) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut meta: HashMap<String, String> = HashMap::new();
    for raw in text.split('\n') {
        let a = raw.trim();
        if let Some(inner) = a.strip_prefix('[').and_then(|r| r.strip_suffix(']'))
            && let Some((tag, val)) = inner.split_once(':')
            && !tag.is_empty()
            && tag.chars().all(|c| c.is_alphanumeric() || c == '_')
            && LRC_META_TAGS.contains(&tag)
        {
            meta.insert(tag.to_owned(), val.to_owned());
            continue;
        }
        let ls = line_stamps(a);
        if ls.is_empty() {
            continue;
        }
        let times: Vec<i32> = ls.iter().map(|(_, t)| lrc_time(t)).collect();
        let (c, u) = (*times.iter().min().unwrap(), *times.iter().max().unwrap());
        let g = remove_ranges(a, &ls).trim().to_owned();
        // `[bg: …]` at the end of the line.
        let (main, bg) = match g.rfind("[bg:") {
            Some(i) if g[i..].trim_end().ends_with(']') => {
                let inner = g[i + 4..].trim_end();
                (g[..i].to_owned(), Some(inner[..inner.len() - 1].to_owned()))
            }
            _ => (g.clone(), None),
        };
        let main = without_singer_label(&main);
        let bg = bg.as_deref().map(without_singer_label);
        let o = split_stamps(&main);
        // Whitespace-only text between two stamps: the words are spaced by their own segments.
        let spaced = o.iter().enumerate().any(|(e, w)| e % 2 == 0 && e > 0 && e < o.len() - 1 && !w.is_empty() && w.trim().is_empty());
        // Words before the first word stamp still need a part, or the karaoke
        // renderer, which shows the parts, drops them. Only on a timed line:
        // a plain line must stay part-free so its repeats are sung at each time.
        let timed = !word_stamps(&main).is_empty() || bg.as_deref().is_some_and(|b| !word_stamps(b).is_empty());
        let mut parts: Vec<Part> = Vec::new();
        // Latest part in each vocal stream, so a stamp closes both in constant time.
        let mut latest: [Option<usize>; 2] = [None; 2];
        let mut b = String::new();
        let walk = |w: &str, is_bg: bool, parts: &mut Vec<Part>, b: &mut String, latest: &mut [Option<usize>; 2]| {
            for (m, seg) in split_stamps(w).into_iter().enumerate() {
                if m % 2 == 0 {
                    let mut d = seg.to_owned();
                    if spaced {
                        let t = d.trim();
                        d = if t.is_empty() && !d.is_empty() { " ".to_owned() } else { t.to_owned() };
                    }
                    b.push_str(&d);
                    // Leading words belong to their own vocal stream. Background
                    // words must not join the main part that came before them.
                    if let Some(last) = parts.last_mut().filter(|last| last.bg == is_bg) {
                        last.text.push_str(&d);
                        latest[is_bg as usize] = Some(parts.len() - 1);
                    } else if timed && !d.trim().is_empty() {
                        parts.push(Part { start: c, dur: 0, text: d, bg: is_bg });
                        latest[is_bg as usize] = Some(parts.len() - 1);
                    }
                } else {
                    let d = lrc_time(seg);
                    // Main and background parts run side by side. A stamp ends
                    // the open part in each stream, not only the last part.
                    for idx in latest.iter().flatten() {
                        let part = &mut parts[*idx];
                        if part.dur == 0 {
                            part.dur = d.saturating_sub(part.start).max(0);
                        }
                    }
                    parts.push(Part { start: d, dur: 0, text: String::new(), bg: is_bg });
                    latest[is_bg as usize] = Some(parts.len() - 1);
                }
            }
        };
        walk(&main, false, &mut parts, &mut b, &mut latest);
        if let Some(bg) = &bg {
            walk(bg, true, &mut parts, &mut b, &mut latest);
        }
        let plain: String = remove_ranges(&main, &word_stamps(&main));
        if is_credit_line(&plain) {
            continue;
        }
        let line = Line { start: c, dur: u - c, text: b.trim().to_owned(), parts, ..Default::default() };
        // Sung at each of its times: a file can write a chorus once, with all of them.
        // A word-timed repeat keeps the words, shifted to that repeat's start.
        lines.extend(times.iter().map(|&start| {
            let mut line = Line { start, dur: 0, ..line.clone() };
            for p in &mut line.parts {
                // A huge word time saturates in `lrc_time`. Shifting it for a
                // repeat must saturate too, not overflow.
                p.start = p.start.saturating_add(start.saturating_sub(c));
            }
            line
        }));
    }
    // Repeats belong further down, and files have the odd time out of order.
    lines.sort_by_key(|l| l.start);
    let n = lines.len();
    for l in 0..n {
        if l + 1 < n {
            let next_start = lines[l + 1].start;
            let a = &mut lines[l];
            if a.dur == 0 {
                a.dur = (next_start - a.start).max(0);
            }
            if !a.parts.is_empty() {
                let mut c = next_start;
                for f in &a.parts {
                    c = c.max(f.start);
                }
                // Each stream's open last part runs to the next line. A part
                // already closed by a stamp keeps its duration.
                let mut done = [false; 2];
                for part in a.parts.iter_mut().rev() {
                    if !done[part.bg as usize] {
                        done[part.bg as usize] = true;
                        if part.dur == 0 {
                            part.dur = (next_start - part.start).max(0);
                        }
                    }
                    if done[0] && done[1] {
                        break;
                    }
                }
                a.dur = (c - a.start).max(0);
            }
        } else {
            let a = &mut lines[l];
            let i = song_ms - a.start;
            if a.dur == 0 && i > 0 {
                a.dur = i;
            }
            let mut done = [false; 2];
            for part in a.parts.iter_mut().rev() {
                if !done[part.bg as usize] {
                    done[part.bg as usize] = true;
                    if part.dur == 0 {
                        let u = song_ms - part.start;
                        if u > 0 {
                            part.dur = u;
                        }
                    }
                }
                if done[0] && done[1] {
                    break;
                }
            }
        }
    }
    if let Some(off) = meta.get("offset") {
        // A cast that saturates and a subtraction that does: a file's offset can be any
        // number, and an absurd one mustn't overflow.
        // A whole number is milliseconds, the tag's own unit; a decimal one is seconds.
        let off = match off.trim().parse::<i64>() {
            Ok(ms) => ms.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
            Err(_) => (off.trim().parse::<f64>().unwrap_or(0.0) * 1000.0) as i32,
        };
        for a in &mut lines {
            a.start = a.start.saturating_sub(off);
            for p in &mut a.parts {
                p.start = p.start.saturating_sub(off);
            }
        }
    }
    lines
}

/// LRCLib's own format, Lyricsfile 1.0 (YAML): only what word-timed lyrics need of it.
#[derive(Deserialize)]
struct Lyricsfile {
    version: String,
    metadata: LyricsfileMeta,
    #[serde(default)]
    lines: Vec<LyricsfileLine>,
}

#[derive(Deserialize)]
struct LyricsfileMeta {
    language: Option<String>,
}

#[derive(Deserialize)]
struct LyricsfileLine {
    #[serde(flatten)]
    cue: LyricsfileCue,
    #[serde(default)]
    words: Vec<LyricsfileCue>,
}

/// A line or a word. Most words have no end, and run to the next one.
#[derive(Deserialize)]
struct LyricsfileCue {
    text: String,
    start_ms: i32,
    end_ms: Option<i32>,
}

impl LyricsfileCue {
    fn dur(&self, until: i32) -> i32 {
        self.end_ms.unwrap_or(until).saturating_sub(self.start_ms).max(0)
    }
}

fn parse_lyricsfile(text: &str, song_ms: i32) -> Option<Lyrics> {
    let mut file: Lyricsfile = serde_yaml_ng::from_str(text).inspect_err(|e| log::info!("lyricsfile: {e}")).ok()?;
    let cues = file.lines.iter().flat_map(|l| l.words.iter().chain([&l.cue]));
    if file.version != "1.0" || cues.into_iter().any(|c| c.start_ms < 0) {
        return None;
    }
    file.lines.sort_by_key(|l| l.cue.start_ms);
    let writers = dedup(file.lines.iter().flat_map(|l| writers_on(&l.cue.text)).collect());
    let mut lines = Vec::with_capacity(file.lines.len());
    for (i, l) in file.lines.iter().enumerate() {
        let text = l.cue.text.trim();
        if text.is_empty() || is_credit_line(text) {
            continue;
        }
        let dur = l.cue.dur(file.lines.get(i + 1).map_or(song_ms, |n| n.cue.start_ms));
        let end = l.cue.start_ms.saturating_add(dur);
        let until = |j: usize| l.words.get(j + 1).map_or(end, |n| n.start_ms);
        let parts = l.words.iter().enumerate().map(|(j, w)| Part { start: w.start_ms, dur: w.dur(until(j)), text: w.text.clone(), bg: false }).collect();
        lines.push(Line { start: l.cue.start_ms, dur, text: text.to_owned(), parts, ..Default::default() });
    }
    Lyrics::new(Provider::LrclibWord, insert_instrumentals(lines, song_ms), file.metadata.language, writers)
}

fn lrc_songwriters(text: &str) -> Vec<String> {
    let mut n = Vec::new();
    for s in text.split('\n') {
        let e = s.trim();
        if let Some(inner) = e.strip_prefix('[').and_then(|r| r.strip_suffix(']'))
            && let Some((tag, val)) = inner.split_once(':')
            && (tag == "au" || tag == "lr")
        {
            n.extend(split_names(val));
            continue;
        }
        let ls = line_stamps(e);
        if !ls.is_empty() {
            let o = remove_ranges(e, &ls);
            let o = match o.rfind("[bg:") {
                Some(i) => o[..i].to_owned(),
                None => o,
            };
            n.extend(writers_on(&remove_ranges(&o, &word_stamps(&o))));
        }
    }
    dedup(n)
}

pub fn parse_plain(text: &str) -> Vec<Line> {
    text.split('\n').map(|s| Line { text: s.to_owned(), ..Default::default() }).collect()
}

// ------------------------------------------------------------------- QRC

struct QrcLine {
    time: i32,
    duration: i32,
    text: String,
    syllables: Vec<(String, i32, i32)>,
    agent: Option<String>,
}

struct Singers {
    aliases: HashMap<String, String>,
    next: u32,
    current: Option<String>,
}

fn qrc_content(t: &str) -> String {
    let Some(i) = t.find("LyricContent=\"") else { return t.to_owned() };
    let rest = &t[i + 14..];
    // Up to the closing quote that ends the attribute (`"/>`, `">` or `" name=`).
    let mut end = None;
    for (j, _) in rest.match_indices('"') {
        let after = rest[j + 1..].trim_start();
        if after.starts_with("/>") || after.starts_with('>') || after.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphabetic())) {
            end = Some(j);
            break;
        }
    }
    let Some(end) = end else { return t.to_owned() };
    rest[..end].replace("&quot;", "\"").replace("&amp;", "&")
}

/// `[start,duration]` at the start of a QRC line.
fn qrc_header(t: &str) -> Option<(i32, i32, &str)> {
    let inner = t.strip_prefix('[')?;
    let close = inner.find(']')?;
    let (a, b) = inner[..close].split_once(',')?;
    Some((a.parse().ok()?, b.parse().ok()?, &inner[close + 1..]))
}

/// `lt`: `text(start,duration)` syllables.
fn qrc_syllables(t: &str) -> Vec<(String, i32, i32)> {
    let mut out = Vec::new();
    let mut s = 0;
    let mut i = 0;
    while let Some(o) = t[i..].find('(') {
        let o = i + o;
        let parsed = t[o + 1..].find(')').and_then(|c| {
            let (a, b) = t[o + 1..o + 1 + c].split_once(',')?;
            let ok = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
            (ok(a) && ok(b)).then(|| (a.parse::<i32>().ok(), b.parse::<i32>().ok(), o + 2 + c))
        });
        match parsed {
            Some((Some(a), Some(b), end)) => {
                out.push((t[s..o].to_owned(), a, b));
                s = end;
                i = end;
            }
            _ => i = o + 1,
        }
    }
    out
}

fn assign_singer(name: &str, line: &mut QrcLine, st: &mut Singers) {
    if !st.aliases.contains_key(name) {
        let up = name.to_uppercase();
        let group = up == "合" || up == "ALL" || up == "合唱";
        let id = if group {
            "v1000".to_owned()
        } else {
            let id = format!("v{}", st.next);
            st.next += 1;
            id
        };
        st.aliases.insert(name.to_owned(), id);
    }
    line.agent = st.aliases.get(name).cloned();
}

fn retime(line: &mut QrcLine) {
    if let (Some(f), Some(l)) = (line.syllables.first(), line.syllables.last()) {
        line.time = f.1;
        line.duration = l.1 + l.2 - f.1;
    }
}

/// `jt`: Sørensen–Dice similarity of character bigrams.
fn similarity(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    if a.len() < 2 || b.len() < 2 {
        return 0.0;
    }
    let mut map: HashMap<(char, char), i32> = HashMap::new();
    for w in a.windows(2) {
        *map.entry((w[0], w[1])).or_default() += 1;
    }
    let mut hits = 0;
    for w in b.windows(2) {
        if let Some(c) = map.get_mut(&(w[0], w[1]))
            && *c > 0
        {
            *c -= 1;
            hits += 1;
        }
    }
    hits as f32 * 2.0 / (a.len() + b.len() - 2) as f32
}

/// `Bt`: keep a QRC line? Drops title/credit lines and pulls "Singer: …" prefixes into agents.
fn keep_qrc_line(t: &mut QrcLine, st: &mut Singers, early: bool, meta: Option<(&str, &str)>) -> bool {
    if t.syllables.is_empty() {
        if let Some(c) = &st.current {
            t.agent = Some(c.clone());
        }
        return true;
    }
    if early {
        if let Some((title, artist)) = meta
            && (!title.is_empty() || !artist.is_empty())
        {
            let b = |p: &str| p.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ('\u{3000}'..='\u{9fff}').contains(c) || ('\u{ac00}'..='\u{d7af}').contains(c)).collect::<String>();
            let (h, tt, r) = (b(&t.text), b(title), b(artist));
            if (!tt.is_empty() && h.contains(&tt) && !r.is_empty() && h.contains(&r))
                || (!tt.is_empty() && h.contains(&tt) && r.is_empty() && h.chars().count() < tt.chars().count() + 15)
                || (!r.is_empty() && h == r)
            {
                return false;
            }
            if similarity(&t.text, &format!("{title} {artist}")) > 0.5 {
                return false;
            }
        }
        if t.syllables.len() > 2 && t.syllables.iter().all(|s| (s.2 - t.syllables[0].2).abs() < 10) {
            return false;
        }
    }
    if let Some(c) = &st.current {
        t.agent = Some(c.clone());
    }
    let mut r = String::new();
    let mut o = 0;
    for p in &t.syllables {
        r.push_str(&p.0);
        o += 1;
        if r.contains(':') || r.contains('：') {
            break;
        }
        if r.chars().count() > 40 {
            return true;
        }
    }
    let colon = r.find([':', '：']);
    let Some(ci) = colon else { return true };
    let name = r[..ci].trim().to_owned();
    let after = &r[ci + r[ci..].chars().next().unwrap().len_utf8()..];
    if name.is_empty() {
        return true;
    }
    if after.trim().is_empty() {
        // "Singer:" on its own.
        if is_credit_label(&name) {
            return false;
        }
        if name.chars().count() <= 30 {
            t.syllables.drain(..o);
            t.text = t.text.get(r.len()..).unwrap_or_default().to_owned();
            assign_singer(&name, t, st);
            st.current = st.aliases.get(&name).cloned();
            retime(t);
        }
        return true;
    }
    if is_credit_label(&name) {
        return false;
    }
    if name.chars().count() > 20 {
        return true;
    }
    let rest = after.trim_start().to_owned();
    let u = o - 1;
    let tail = t.syllables[u].0.find([':', '：']).map(|i| t.syllables[u].0[i..].chars().skip(1).collect::<String>().trim_start().to_owned()).unwrap_or_default();
    if !tail.is_empty() {
        t.syllables[u].0 = tail;
        t.syllables.drain(..u);
    } else {
        t.syllables.drain(..o);
    }
    assign_singer(&name, t, st);
    st.current = st.aliases.get(&name).cloned();
    t.text = rest;
    retime(t);
    true
}

/// `parseQRC`: QQ Music's syllable format.
pub fn parse_qrc(text: &str, song_ms: i32, meta: Option<(&str, &str)>) -> Vec<Line> {
    if text.is_empty() {
        return vec![];
    }
    let content = qrc_content(text);
    let mut r: Vec<QrcLine> = Vec::new();
    let mut st = Singers { aliases: HashMap::new(), next: 1, current: None };
    for a in content.split('\n') {
        let i = a.trim();
        if i.is_empty() || (i.starts_with('[') && i[1..].find(':').is_some_and(|c| c > 0 && i[1..1 + c].chars().all(|ch| ch.is_ascii_alphabetic()))) {
            continue;
        }
        let Some((time, duration, rest)) = qrc_header(i) else { continue };
        let syllables = qrc_syllables(rest);
        let text = syllables.iter().map(|s| s.0.as_str()).collect::<String>();
        let mut g = QrcLine { time, duration, text, syllables, agent: None };
        let early = r.len() < 5;
        if keep_qrc_line(&mut g, &mut st, early, meta) {
            r.push(g);
        }
    }
    if r.is_empty() {
        return vec![];
    }
    let n = r.len();
    let lines = (0..n)
        .map(|i| {
            let a = &r[i];
            let mut parts: Vec<Part> = a.syllables.iter().map(|(t, s, d)| Part { start: *s, dur: *d, text: t.clone(), bg: false }).collect();
            let mut u = a.duration;
            if u == 0 && i + 1 < n {
                u = (r[i + 1].time - a.time).max(0);
            } else if u == 0 {
                u = song_ms - a.time;
            }
            if let Some(f) = parts.last_mut()
                && f.dur == 0
            {
                f.dur = if i + 1 < n { (r[i + 1].time - f.start).max(0) } else { song_ms - f.start };
            }
            Line { start: a.time, dur: u, text: a.text.clone(), parts, agent: a.agent.clone(), ..Default::default() }
        })
        .collect();
    insert_instrumentals(lines, song_ms)
}

fn qrc_songwriters(text: &str) -> Vec<String> {
    let mut n = Vec::new();
    for s in qrc_content(text).split('\n') {
        if let Some((_, _, rest)) = qrc_header(s.trim()) {
            let t: String = qrc_syllables(rest).into_iter().map(|s| s.0).collect();
            n.extend(writers_on(&t));
        }
    }
    dedup(n)
}

// ------------------------------------------------------------------- TTML

pub struct Ttml {
    pub lines: Vec<Line>,
    pub word_synced: bool,
    pub language: Option<String>,
    pub songwriters: Vec<String>,
}

/// `C` (parseTTMLTime): `1.5s` / `2m` / `1h` / `250ms`, or `h:m:s.fff`.
pub fn ttml_time(t: &str) -> i32 {
    let t = t.trim();
    if t.is_empty() {
        return 0;
    }
    for (suffix, mul) in [("ms", 1.0), ("h", 3_600_000.0), ("m", 60_000.0), ("s", 1000.0)] {
        if let Some(n) = t.strip_suffix(suffix)
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return (n.parse::<f64>().unwrap_or(0.0) * mul).round() as i32;
        }
    }
    let s: Vec<f64> = t.split(':').map(|p| p.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse::<f64>().unwrap_or(0.0)).collect();
    let ms = match s.len() {
        1 => s[0] * 1000.0,
        2 => s[0].trunc() * 60_000.0 + s[1] * 1000.0,
        3 => s[0].trunc() * 3_600_000.0 + s[1].trunc() * 60_000.0 + s[2] * 1000.0,
        _ => 0.0,
    };
    ms.round() as i32
}

/// `At`: declare prefixes the file uses without binding (an XML parser refuses them).
fn bind_prefixes(t: &str) -> String {
    let Some(start) = t.find("<tt") else { return t.to_owned() };
    let Some(len) = t[start..].find('>') else { return t.to_owned() };
    let tag = &t[start..start + len + 1];
    let mut declared: Vec<String> = vec!["xml".into(), "xmlns".into()];
    for (i, _) in tag.match_indices("xmlns:") {
        let name: String = tag[i + 6..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-')).collect();
        declared.push(name);
    }
    let mut used: Vec<String> = Vec::new();
    let bytes: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        // `<prefix:` / `</prefix:` and ` prefix:attr=`
        let at_tag = bytes[i] == '<' || (bytes[i] == '/' && i > 0 && bytes[i - 1] == '<');
        let at_attr = bytes[i].is_whitespace();
        if at_tag || at_attr {
            let mut j = i + 1;
            let mut name = String::new();
            while j < bytes.len() && (bytes[j].is_alphanumeric() || matches!(bytes[j], '_' | '.' | '-')) {
                name.push(bytes[j]);
                j += 1;
            }
            if !name.is_empty() && name.starts_with(|c: char| c.is_ascii_alphabetic()) && j < bytes.len() && bytes[j] == ':' {
                let ok = if at_attr {
                    let mut k = j + 1;
                    while k < bytes.len() && (bytes[k].is_alphanumeric() || matches!(bytes[k], '_' | '.' | '-')) {
                        k += 1;
                    }
                    while k < bytes.len() && bytes[k].is_whitespace() {
                        k += 1;
                    }
                    k < bytes.len() && bytes[k] == '='
                } else {
                    true
                };
                if ok && !used.contains(&name) {
                    used.push(name);
                }
            }
        }
        i += 1;
    }
    let missing: Vec<&String> = used.iter().filter(|u| !declared.contains(u)).collect();
    if missing.is_empty() {
        return t.to_owned();
    }
    let extra: String = missing.iter().map(|m| format!(" xmlns:{m}=\"urn:braccato:unbound:{m}\"")).collect();
    let new_tag = format!("{}{}>", &tag[..tag.len() - 1], extra);
    t.replacen(tag, &new_tag, 1)
}

fn attr<'a>(n: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}

/// `D`: text of a node and its spans.
fn span_text(n: roxmltree::Node) -> String {
    let mut s = String::new();
    for c in n.children() {
        if let Some(t) = c.text().filter(|_| c.is_text()) {
            s.push_str(t);
        } else if c.is_element() && c.tag_name().name() == "span" {
            s.push_str(&span_text(c));
        }
    }
    s
}

/// `U`: a paragraph's (or transliteration's) children as parts and text.
fn ttml_parts(node: roxmltree::Node, line_start: i32) -> (Vec<Part>, String, bool) {
    let mut s = String::new();
    let mut e: Vec<Part> = Vec::new();
    let mut timed = false;
    for u in node.children() {
        let bg = u.is_element() && attr(u, "role") == Some("x-bg");
        let group: Vec<roxmltree::Node> = if bg { u.children().collect() } else { vec![u] };
        for m in group {
            if m.is_text() {
                let t = m.text().unwrap_or_default();
                if t.is_empty() {
                    continue;
                }
                s.push_str(t);
                let start = e.last().map_or(line_start, |p| p.start + p.dur);
                e.push(Part { start, dur: 0, text: t.to_owned(), bg });
            } else if m.is_element() && m.tag_name().name() == "span" {
                let p = span_text(m);
                if p.is_empty() {
                    continue;
                }
                let b = ttml_time(attr(m, "begin").unwrap_or_default());
                let h = ttml_time(attr(m, "end").unwrap_or_default());
                e.push(Part { start: b, dur: h - b, text: p.clone(), bg });
                s.push_str(&p);
                timed = true;
            }
        }
    }
    if !timed {
        e.clear();
    }
    (e, s, timed)
}

/// `parseTTMLContent`: Apple-style TTML with agents, background vocals, and the
/// translations and transliterations in its iTunes metadata.
pub fn parse_ttml(text: &str, song_ms: i32) -> Ttml {
    let empty = |language| Ttml { lines: vec![], word_synced: false, language, songwriters: vec![] };
    let src = bind_prefixes(&text.replace("\\\"", "\""));
    let Ok(doc) = roxmltree::Document::parse_with_options(&src, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }) else {
        return empty(None);
    };
    let tt = doc.root_element();
    if tt.tag_name().name() != "tt" {
        return empty(None);
    }
    let body = tt.children().find(|n| n.tag_name().name() == "body");
    let language = attr(tt, "lang").or_else(|| body.and_then(|b| attr(b, "lang"))).map(str::to_owned);
    let Some(body) = body else { return empty(language) };
    let head_meta = tt.children().find(|n| n.tag_name().name() == "head").and_then(|h| h.children().find(|n| n.tag_name().name() == "metadata"));
    // Agents: people and characters are v1, v2, …; anything else sings for everyone.
    let mut agents: HashMap<String, String> = HashMap::new();
    if let Some(m) = head_meta {
        let mut k = 0;
        for a in m.children().filter(|n| n.tag_name().name() == "agent") {
            let Some(id) = attr(a, "id") else { continue };
            let kind = attr(a, "type").unwrap_or_default();
            if kind == "person" || kind == "character" {
                k += 1;
                agents.insert(id.to_owned(), format!("v{k}"));
            } else {
                agents.insert(id.to_owned(), "v1000".to_owned());
            }
        }
    }
    let ps: Vec<(roxmltree::Node, Option<&str>)> = body
        .children()
        .filter(|n| n.tag_name().name() == "div")
        .flat_map(|d| d.children().filter(|n| n.tag_name().name() == "p").map(move |p| (p, attr(d, "songPart"))))
        .collect();
    if ps.is_empty() {
        return empty(language);
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut keys: HashMap<String, Vec<usize>> = HashMap::new();
    let mut word_synced = false;
    for (p, section) in ps {
        let Some(begin) = attr(p, "begin") else { continue };
        let start = ttml_time(begin);
        let end = ttml_time(attr(p, "end").unwrap_or_default());
        let (parts, text, timed) = ttml_parts(p, start);
        word_synced |= timed;
        let agent = attr(p, "agent").map(|a| agents.get(a).cloned().unwrap_or_else(|| a.to_owned()));
        if let Some(k) = attr(p, "key") {
            keys.entry(k.to_owned()).or_default().push(lines.len());
        }
        lines.push(Line { start, dur: end - start, text, parts, agent, section: section.map(str::to_owned), ..Default::default() });
    }
    // Translations and transliterations, matched to lines by key.
    let meta_root = head_meta.and_then(|m| m.descendants().find(|n| n.tag_name().name() == "iTunesMetadata")).or(head_meta);
    if let Some(m) = meta_root {
        if let Some(ts) = m.descendants().find(|n| n.tag_name().name() == "translations") {
            let default_lang = attr(ts, "lang");
            for t in ts.children().filter(|n| n.tag_name().name() == "translation") {
                let lang = attr(t, "lang").or(default_lang);
                for item in t.children().filter(|n| n.is_element()) {
                    let Some(key) = attr(item, "for").or_else(|| attr(t, "for")) else { continue };
                    let txt = span_text(item);
                    let (Some(lang), false) = (lang, txt.is_empty()) else { continue };
                    for &i in keys.get(key).map(Vec::as_slice).unwrap_or_default() {
                        lines[i].translations.push((lang.to_owned(), txt.clone()));
                    }
                }
            }
        }
        if let Some(ts) = m.descendants().find(|n| n.tag_name().name() == "transliterations") {
            for t in ts.children().filter(|n| n.tag_name().name() == "transliteration") {
                for item in t.children().filter(|n| n.is_element()) {
                    let Some(key) = attr(item, "for") else { continue };
                    for &i in keys.get(key).map(Vec::as_slice).unwrap_or_default() {
                        let (parts, text, _) = ttml_parts(item, lines[i].start);
                        if text.is_empty() {
                            continue;
                        }
                        lines[i].romanization = Some(text);
                        lines[i].timed_roman = parts;
                    }
                }
            }
        }
    }
    let song = attr(body, "dur").map(ttml_time).unwrap_or(song_ms);
    let songwriters = {
        let mut n = Vec::new();
        if let Some(m) = head_meta {
            if let Some(sw) = m.descendants().find(|n| n.tag_name().name() == "songwriters") {
                for w in sw.children().filter(|n| n.tag_name().name() == "songwriter") {
                    n.push(span_text(w));
                }
            }
            for meta in m.children().filter(|n| n.tag_name().name() == "meta") {
                if matches!(attr(meta, "key"), Some("songwriter" | "songwriters"))
                    && let Some(v) = attr(meta, "value")
                {
                    n.push(v.to_owned());
                }
            }
        }
        dedup(n)
    };
    Ttml { lines: insert_instrumentals(lines, song), word_synced, language, songwriters }
}

#[cfg(test)]
mod incomplete_tests {
    use super::LyricsSet;

    #[test]
    fn a_set_a_source_failed_to_add_to_says_so_when_saved_and_read() {
        let partial = LyricsSet { incomplete: true, ..Default::default() };
        let json = serde_json::to_string(&partial).unwrap();
        assert!(serde_json::from_str::<LyricsSet>(&json).unwrap().incomplete);
        // A complete one is saved as before, and lyrics saved before the flag read as complete.
        assert_eq!(serde_json::to_string(&LyricsSet::default()).unwrap(), r#"{"sources":[]}"#);
        assert!(!serde_json::from_str::<LyricsSet>(r#"{"sources":[]}"#).unwrap().incomplete);
    }

    #[test]
    fn a_partial_answer_is_not_kept_for_replays() {
        use super::{parse_plain, Client, Lyrics, Provider};
        let dir = std::env::temp_dir().join(format!("ytm-rs-lyrics-recent-{}", std::process::id()));
        let client = Client::new(reqwest::Client::new(), &dir);
        let sources = vec![Lyrics::new(Provider::YoutubePlain, parse_plain("a line"), None, vec![]).unwrap()];
        let kept = |id: &str| client.recent.lock().unwrap().iter().any(|(k, _, _)| k == id);
        client.remember("partial", false, &LyricsSet::new(sources.clone(), true));
        assert!(!kept("partial"), "a source failed: the next play looks again");
        client.remember("none", false, &LyricsSet::default());
        assert!(!kept("none"));
        client.remember("whole", false, &LyricsSet::new(sources, false));
        assert!(kept("whole"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn incomplete_looks_keep_stale_lyrics_unless_they_found_lrclib_word_timed_ones() {
        use super::{keeps_stale_lyrics, parse_plain, Lyrics, Provider, Sync};

        let line = Lyrics::new(Provider::LrclibSynced, parse_plain("a line"), None, vec![]).unwrap();
        // LRCLib word-timed lyrics worth showing: the lines' own timing is word-timed.
        let mut lrclib_word = Lyrics::new(Provider::LrclibWord, parse_plain("a line"), None, vec![]).unwrap();
        lrclib_word.sync = Sync::Word;
        // LRCLib's name alone, with only line-timed lines behind it.
        let mut line_timed_lrclib = Lyrics::new(Provider::LrclibWord, parse_plain("a line"), None, vec![]).unwrap();
        line_timed_lrclib.sync = Sync::Line;
        // Word-timed, but nobody sings the lines.
        let mut unusable_word = lrclib_word.clone();
        unusable_word.lines[0].instrumental = true;
        // Another provider's word-timed lyrics.
        let mut rich_word = Lyrics::new(Provider::BLyricsRich, parse_plain("a line"), None, vec![]).unwrap();
        rich_word.sync = Sync::Word;
        // Complete: the fresh look shows, and may be kept, `cacheable` willing.
        assert!(!keeps_stale_lyrics(&LyricsSet::new(vec![line.clone()], false)));
        assert!(!keeps_stale_lyrics(&LyricsSet::new(vec![lrclib_word.clone()], false)));
        // Incomplete with usable LRCLib word-timed lyrics: those show for this play...
        assert!(!keeps_stale_lyrics(&LyricsSet::new(vec![lrclib_word], true)));
        // ...but are not kept: incomplete (`all_ok` false) is never cacheable, so the
        // stale entry stays on disk for the next play.
        assert!(!crate::lyrics_cache::cacheable(false, Some(200)));
        // Incomplete without them: the stale lyrics show instead.
        assert!(keeps_stale_lyrics(&LyricsSet::new(vec![line], true)));
        assert!(keeps_stale_lyrics(&LyricsSet::new(vec![], true)));
        assert!(keeps_stale_lyrics(&LyricsSet::new(vec![line_timed_lrclib], true)));
        assert!(keeps_stale_lyrics(&LyricsSet::new(vec![unusable_word], true)));
        assert!(keeps_stale_lyrics(&LyricsSet::new(vec![rich_word], true)));
    }

    /// A client with `old` kept in its disk cache: the cache file's path and its bytes
    /// as stored, so a test can say whether a look left the entry alone.
    fn stale_setup(name: &str) -> (super::Client, std::path::PathBuf, std::path::PathBuf, LyricsSet, Vec<u8>) {
        use super::{parse_plain, Lyrics, Provider};
        let dir = std::env::temp_dir().join(format!("ytm-rs-lyrics-finish-{name}-{}", std::process::id()));
        let client = super::Client::new(reqwest::Client::new(), &dir);
        let old = LyricsSet::new(vec![Lyrics::new(Provider::LrclibSynced, parse_plain("old line"), None, vec![]).unwrap()], false);
        client.disk.store("finish-id", false, &old, crate::unix_secs());
        let file = dir.join("lyrics_cache").join("finish-id-0.json.gz");
        let before = std::fs::read(&file).unwrap();
        (client, dir, file, old, before)
    }

    fn finish_query(duration: Option<u32>) -> super::Query<'static> {
        super::Query { video_id: "finish-id", song: "Song", artist: "Artist", album: None, duration, bare_song: "Song", main_artist: "Artist" }
    }

    fn word_timed_lrclib(text: &str) -> super::Lyrics {
        use super::{parse_plain, Lyrics, Provider, Sync};
        let mut l = Lyrics::new(Provider::LrclibWord, parse_plain(text), None, vec![]).unwrap();
        l.sync = Sync::Word;
        l
    }

    fn recent_has(client: &super::Client) -> bool {
        client.recent.lock().unwrap().iter().any(|(k, _, _)| k == "finish-id")
    }

    /// The decision tail of `fetch` (`finish_look`), against a real disk cache: only
    /// the network gathering above it is not exercised here.
    #[tokio::test]
    async fn an_incomplete_look_with_lrclib_word_timed_shows_fresh_but_keeps_the_disk_entry() {
        let (client, dir, file, old, before) = stale_setup("word");
        let fresh = LyricsSet::new(vec![word_timed_lrclib("fresh line")], true);
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(old), fresh);
        assert_eq!(shown.sources[0].lines[0].text, "fresh line");
        assert_eq!(shown.sources[0].provider, super::Provider::LrclibWord);
        assert_eq!(std::fs::read(&file).unwrap(), before, "the disk entry is untouched");
        assert!(!recent_has(&client), "an incomplete look is not remembered");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn an_incomplete_look_without_lrclib_word_timed_shows_and_remembers_the_stale_entry() {
        use super::{parse_plain, Lyrics, Provider};
        let (client, dir, file, old, before) = stale_setup("stale");
        let fresh = LyricsSet::new(vec![Lyrics::new(Provider::LrclibSynced, parse_plain("fresh line"), None, vec![]).unwrap()], true);
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(old), fresh);
        assert_eq!(shown.sources[0].lines[0].text, "old line");
        assert!(recent_has(&client), "the stale entry is remembered for replays");
        assert_eq!(std::fs::read(&file).unwrap(), before, "the disk entry is untouched");
        assert_eq!(client.disk.load("finish-id", false, crate::unix_secs()).unwrap().0.sources[0].lines[0].text, "old line");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_complete_look_shows_fresh_and_stores_it_over_the_stale_entry() {
        let (client, dir, file, old, before) = stale_setup("complete");
        let fresh = LyricsSet::new(vec![word_timed_lrclib("fresh line")], false);
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(old), fresh);
        assert_eq!(shown.sources[0].lines[0].text, "fresh line");
        assert!(recent_has(&client));
        // Storing runs on a blocking thread: poll the disk entry until it is replaced.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if client.disk.load("finish-id", false, crate::unix_secs()).is_some_and(|(got, _)| got.sources[0].lines[0].text == "fresh line") {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the fresh look was not stored");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_ne!(std::fs::read(&file).unwrap(), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Boundary cases of the same decision, against the same real disk cache.
    #[tokio::test]
    async fn an_incomplete_look_with_unusable_lrclib_word_timed_shows_the_stale_entry() {
        let (client, dir, file, old, before) = stale_setup("unusable");
        let mut unusable = word_timed_lrclib("fresh line");
        unusable.lines[0].instrumental = true;
        let fresh = LyricsSet::new(vec![unusable], true);
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(old), fresh);
        assert_eq!(shown.sources[0].lines[0].text, "old line");
        assert!(recent_has(&client), "the stale entry is remembered for replays");
        assert_eq!(std::fs::read(&file).unwrap(), before, "the disk entry is untouched");
        assert_eq!(client.disk.load("finish-id", false, crate::unix_secs()).unwrap().0.sources[0].lines[0].text, "old line");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn an_incomplete_look_with_another_providers_word_timed_shows_the_stale_entry() {
        use super::{parse_plain, Lyrics, Provider, Sync};
        let (client, dir, file, old, before) = stale_setup("other-provider");
        let mut rich = Lyrics::new(Provider::BLyricsRich, parse_plain("fresh line"), None, vec![]).unwrap();
        rich.sync = Sync::Word;
        let fresh = LyricsSet::new(vec![rich], true);
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(old), fresh);
        assert_eq!(shown.sources[0].lines[0].text, "old line");
        assert!(recent_has(&client), "the stale entry is remembered for replays");
        assert_eq!(std::fs::read(&file).unwrap(), before, "the disk entry is untouched");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_complete_look_without_a_length_shows_fresh_but_stores_nothing() {
        let (client, dir, file, old, before) = stale_setup("no-length");
        let fresh = LyricsSet::new(vec![word_timed_lrclib("fresh line")], false);
        // No known length: complete, but not cacheable, so the disk entry stays and
        // only the replay memory takes the fresh lyrics, as `remember` has always done.
        let shown = client.finish_look(&finish_query(None), false, Some(old), fresh);
        assert_eq!(shown.sources[0].lines[0].text, "fresh line");
        assert!(recent_has(&client));
        assert_eq!(std::fs::read(&file).unwrap(), before, "the disk entry is untouched");
        assert_eq!(client.disk.load("finish-id", false, crate::unix_secs()).unwrap().0.sources[0].lines[0].text, "old line");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Review findings on the stale fallback: an incomplete look that shows usable
    /// LRCLib word-timed lyrics supplements them with the stale sources it missed
    /// instead of replacing the whole set, and an empty stale entry never hides a
    /// fresh look's lyrics.
    #[tokio::test]
    async fn an_incomplete_look_with_lrclib_word_timed_supplements_the_stale_sources_it_missed() {
        use super::{parse_plain, Lyrics, Provider, Sync};
        let (client, dir, file, _old, _) = stale_setup("merge");
        let src = |provider: Provider, text: &str| Lyrics::new(provider, parse_plain(text), None, vec![]).unwrap();
        let old = LyricsSet::new(
            vec![src(Provider::NeteaseSynced, "old netease"), src(Provider::LrclibSynced, "old synced"), src(Provider::BLyricsSynced, "old betterlyrics")],
            false,
        );
        client.disk.store("finish-id", false, &old, crate::unix_secs());
        let before = std::fs::read(&file).unwrap();
        let mut word = src(Provider::LrclibWord, "fresh word");
        word.sync = Sync::Word;
        let fresh = LyricsSet::new(vec![word, src(Provider::LrclibSynced, "fresh synced")], true);
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(old), fresh);
        assert!(shown.incomplete, "the merged set stays incomplete, so it is neither stored nor remembered");
        // Provider::ALL order, fresh sources winning where both looks have one, the
        // missed providers supplemented from the stale entry.
        let got: Vec<(Provider, &str)> = shown.sources.iter().map(|l| (l.provider, l.lines[0].text.as_str())).collect();
        assert_eq!(
            got,
            vec![
                (Provider::LrclibWord, "fresh word"),
                (Provider::BLyricsSynced, "old betterlyrics"),
                (Provider::LrclibSynced, "fresh synced"),
                (Provider::NeteaseSynced, "old netease"),
            ]
        );
        assert_eq!(std::fs::read(&file).unwrap(), before, "the disk entry is untouched");
        assert!(!recent_has(&client), "an incomplete merged set is not remembered");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn an_empty_stale_entry_does_not_hide_an_incomplete_looks_lyrics() {
        use super::{parse_plain, Lyrics, Provider};
        let (client, dir, file, _old, _) = stale_setup("empty-stale");
        client.disk.store("finish-id", false, &LyricsSet::default(), crate::unix_secs());
        let before = std::fs::read(&file).unwrap();
        let fresh = LyricsSet::new(vec![Lyrics::new(Provider::LrclibSynced, parse_plain("fresh line"), None, vec![]).unwrap()], true);
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(LyricsSet::default()), fresh);
        assert_eq!(shown.sources[0].lines[0].text, "fresh line");
        assert!(!recent_has(&client), "an incomplete look is not remembered");
        assert_eq!(std::fs::read(&file).unwrap(), before, "the empty disk entry is untouched");
        assert!(client.disk.load("finish-id", false, crate::unix_secs()).unwrap().0.sources.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn an_empty_stale_entry_and_an_empty_incomplete_look_store_and_remember_nothing() {
        let (client, dir, file, _old, _) = stale_setup("empty-both");
        client.disk.store("finish-id", false, &LyricsSet::default(), crate::unix_secs());
        let before = std::fs::read(&file).unwrap();
        let shown = client.finish_look(&finish_query(Some(200)), false, Some(LyricsSet::default()), LyricsSet::new(vec![], true));
        assert!(shown.sources.is_empty() && shown.incomplete);
        assert!(!recent_has(&client), "an empty incomplete look is not remembered");
        assert_eq!(std::fs::read(&file).unwrap(), before, "nothing was stored over the empty entry");
        assert!(client.disk.load("finish-id", false, crate::unix_secs()).unwrap().0.sources.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod accent_tests {
    use super::*;

    const WHOLE: [&str; 6] = [
        "Gökyüzü ışıl ışıl bu gece",
        "Yağmur düşer eski şehrin üstüne",
        "Bir çocuk güler uzakta, değil mi",
        "Kalan yollar seni bana taşır",
        "Sokaklar uyur, lambalar yanar",
        "Gözlerin aklımda, sesin yanımda",
    ];

    /// `lines` with each character of `from` made its counterpart in `to`, or dropped.
    fn with(lines: &[&str], from: &str, to: &str) -> Vec<String> {
        lines
            .iter()
            .map(|l| {
                l.chars()
                    .filter_map(|c| match from.chars().position(|f| f == c) {
                        Some(i) => to.chars().nth(i),
                        None => Some(c),
                    })
                    .collect()
            })
            .collect()
    }

    fn whole(lines: &[&str]) -> Vec<String> {
        with(lines, "", "")
    }

    /// Portato's copy of a song beside the `others`, saved and read back.
    fn beside(portato: &[String], others: &[(Provider, &[String])]) -> LyricsSet {
        let from = |provider: Provider, lines: &[String]| {
            let timed = i32::from(provider.sync() != SyncKind::Unsynced);
            let lines = lines.iter().enumerate().map(|(i, t)| Line { start: timed * 1000 * (i as i32 + 1), dur: timed * 1000, text: t.clone(), ..Default::default() }).collect();
            Lyrics::new(provider, lines, None, vec![]).unwrap()
        };
        let sources = [(Provider::PortatoRich, portato)].iter().chain(others).map(|(p, lines)| from(*p, lines)).collect();
        let set = LyricsSet { sources, ..Default::default() };
        serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap()
    }

    fn saved(portato: &[String], lrclib: &[String]) -> LyricsSet {
        beside(portato, &[(Provider::LrclibSynced, lrclib)])
    }

    fn order() -> Vec<(Provider, bool)> {
        Provider::ALL.iter().map(|p| (*p, true)).collect()
    }

    fn shown(set: &LyricsSet) -> Option<Provider> {
        choose(&order(), &HashMap::new(), "v", set)
    }

    #[test]
    fn a_copy_that_lost_its_accented_letters_comes_after_a_whole_one() {
        let lost = [
            ("left out", with(&WHOLE, "ıİğĞşŞçÇöÖ", "")),
            ("misread", with(&WHOLE, "ıİğĞşŞ", "ýÝðÐþÞ")),
            ("never typed", with(&WHOLE, "ıİğĞşŞçÇöÖüÜ", "iIgGsScCoOuU")),
        ];
        for (how, portato) in lost {
            let set = saved(&portato, &whole(&WHOLE));
            assert_eq!(shown(&set), Some(Provider::LrclibSynced), "{how}: {portato:?}");
            // Still there to pick, and all there is without the other.
            assert_eq!(available(&order(), &set), [Provider::LrclibSynced, Provider::PortatoRich], "{how}");
            assert_eq!(choose(&order(), &HashMap::from([("v".to_owned(), Provider::PortatoRich)]), "v", &set), Some(Provider::PortatoRich), "{how}");
            let off: Vec<_> = order().into_iter().map(|(p, on)| (p, on && p != Provider::LrclibSynced)).collect();
            assert_eq!(choose(&off, &HashMap::new(), "v", &set), Some(Provider::PortatoRich), "{how}");
        }
    }

    /// With letters missing it's still in time with the song, which a plain one isn't.
    #[test]
    fn a_copy_that_lost_its_accented_letters_stays_before_plain_ones() {
        use Provider::{LrclibPlain, LrclibSynced, PortatoRich, YoutubePlain};
        let (portato, others) = (with(&WHOLE, "ıİğĞşŞ", "ýÝðÐþÞ"), whole(&WHOLE));
        let plain = beside(&portato, &[(LrclibPlain, &others), (YoutubePlain, &others)]);
        assert!(plain.garbled);
        assert_eq!(available(&order(), &plain), [PortatoRich, LrclibPlain, YoutubePlain]);
        let both = beside(&portato, &[(LrclibSynced, &others), (LrclibPlain, &others)]);
        assert_eq!(available(&order(), &both), [LrclibSynced, PortatoRich, LrclibPlain]);
        // In an order of the listener's own as well, where a plain one put first stays first.
        let mine = |order: [Provider; 3]| available(&order.map(|p| (p, true)), &both);
        assert_eq!(mine([PortatoRich, LrclibPlain, LrclibSynced]), [LrclibSynced, PortatoRich, LrclibPlain]);
        assert_eq!(mine([LrclibPlain, PortatoRich, LrclibSynced]), [LrclibPlain, LrclibSynced, PortatoRich]);
    }

    #[test]
    fn accents_written_as_characters_of_their_own_arent_missing() {
        let apart = |lines: &[String]| -> Vec<String> { lines.iter().map(|l| l.nfd().collect()).collect() };
        let lines = whole(&WHOLE);
        assert_ne!(apart(&lines), lines);
        assert_eq!(shown(&saved(&apart(&lines), &lines)), Some(Provider::PortatoRich));
        assert_eq!(shown(&saved(&lines, &apart(&lines))), Some(Provider::PortatoRich));
        // Ones that are missing are noticed beside them.
        let typed = with(&WHOLE, "ıİğĞşŞçÇöÖüÜ", "iIgGsScCoOuU");
        assert_eq!(shown(&saved(&typed, &apart(&lines))), Some(Provider::LrclibSynced));
    }

    #[test]
    fn a_whole_copy_keeps_its_place() {
        assert_eq!(shown(&saved(&whole(&WHOLE), &whole(&WHOLE))), Some(Provider::PortatoRich));
        // The other one is the copy without them.
        let typed = with(&WHOLE, "ıİğĞşŞçÇöÖüÜ", "iIgGsScCoOuU");
        assert_eq!(shown(&saved(&whole(&WHOLE), &typed)), Some(Provider::PortatoRich));
        // Another song's words say nothing about these.
        let another = ["Deniz kokar sabah vakti", "Martilar ucar sahilden", "Vapur gelir iskeleye", "Simit alir ihtiyarlar"];
        assert_eq!(shown(&saved(&whole(&another), &whole(&WHOLE))), Some(Provider::PortatoRich));
        // One accent in a song without any isn't worth its timing.
        let english = ["We dance until the morning light", "The band is playing one more song", "And everybody sings along"];
        let with_one: Vec<String> = whole(&english).into_iter().chain(["At the café tonight".to_owned()]).collect();
        let without: Vec<String> = whole(&english).into_iter().chain(["At the cafe tonight".to_owned()]).collect();
        assert_eq!(shown(&saved(&without, &with_one)), Some(Provider::PortatoRich));
    }
}

#[cfg(test)]
mod cache_ttl_tests {
    #[test]
    fn lyrics_are_kept_four_weeks_under_spicy_lyrics_thirty_days() {
        assert_eq!(super::CACHE_TTL, 28 * 24 * 3600);
    }
}

#[cfg(test)]
mod netease_tests {
    use super::*;
    use serde_json::json;

    fn netease_match(hits: &Value, title: &str, artist: &str, duration: u32) -> Option<u64> {
        netease_matches(hits, title, artist, duration).first().copied()
    }

    #[test]
    fn the_title_before_its_translation_keeps_versions_and_guests() {
        for (title, base) in [
            ("夜に駆ける (Yoru ni Kakeru)", "夜に駆ける"),
            ("夜に駆ける（Yoru ni Kakeru）", "夜に駆ける"),
            ("夜に駆ける 【Yoru ni Kakeru】", "夜に駆ける"),
            ("夜に駆ける [Yoru ni Kakeru]", "夜に駆ける"),
            ("孤勇者 - Warrior of the Darkness", "孤勇者"),
            ("夜［Yoru］", "夜"),
            ("夜 － Ｙｏｒｕ", "夜"),
            ("夜 (Yoru)\u{3000} ", "夜"),
            // As it was written, not in one width.
            ("すき！ (Suki!)", "すき！"),
        ] {
            assert_eq!(title_before_translation(title).as_deref(), Some(base), "{title}");
        }
        // A title in Latin letters, a version, a guest, and the translation first stay whole.
        for title in [
            "Lemon",
            "Lemon (Remix)",
            "夜に駆ける (Live)",
            "夜に駆ける（Ｌｉｖｅ）",
            "夜に駆ける (feat. Someone)",
            "夜に駆ける (Feat Someone)",
            "夜に駆ける (featuring Someone)",
            "夜に駆ける (with Someone)",
            "夜に駆ける [Prod. Someone]",
            "夜に駆ける - feat. Someone",
            "アイドル (ft. X)",
            "夜 (w/ Someone)",
            // A bracket inside another, or one that never opened.
            "曲 (Foo (Bar))",
            "曲 [Yoru (Night)]",
            "曲 (Foo [Bar)",
            "夜)",
            "Yoru ni Kakeru (夜に駆ける)",
            "(Yoru ni Kakeru)",
            "",
        ] {
            assert_eq!(title_before_translation(title), None, "{title}");
        }
        // A word that only starts like a guest's isn't one.
        assert_eq!(title_before_translation("夜に駆ける (Feather)").as_deref(), Some("夜に駆ける"));
        // More versions, in a bracket or after a dash.
        for title in [
            "夜に駆ける (Piano)",
            "夜に駆ける (Acoustic)",
            "夜に駆ける (Instrumental)",
            "夜に駆ける (TV Size)",
            "夜に駆ける (Short Ver.)",
            "夜に駆ける (Off Vocal)",
            "夜に駆ける (From THE FIRST TAKE)",
            "夜に駆ける - From THE FIRST TAKE",
        ] {
            assert_eq!(title_before_translation(title), None, "{title}");
            assert_eq!(scrobble_title(title), title);
        }
    }

    #[test]
    fn scrobbles_take_the_title_without_its_romanization() {
        for (title, own) in [
            ("夜に駆ける (Yoru ni Kakeru)", "夜に駆ける"),
            ("夜に駆ける（Yoru ni Kakeru）", "夜に駆ける"),
            ("夜に駆ける 【Yoru ni Kakeru】", "夜に駆ける"),
            ("孤勇者 - Warrior of the Darkness", "孤勇者"),
            // A bracket in the title's own script is part of it, and so is a number.
            ("曲名 (TVサイズ)", "曲名 (TVサイズ)"),
            ("曲名 (弾き語り)", "曲名 (弾き語り)"),
            ("曲名 (2)", "曲名 (2)"),
            ("曲 (Foo (Bar))", "曲 (Foo (Bar))"),
            ("曲 [Yoru (Night)]", "曲 [Yoru (Night)]"),
            ("夜 (w/ Someone)", "夜 (w/ Someone)"),
            ("夜)", "夜)"),
            ("孤勇者 (《英雄聯盟》主題曲) - Warrior of the Darkness", "孤勇者 (《英雄聯盟》主題曲)"),
            ("夜に駆ける (Live)", "夜に駆ける (Live)"),
            ("夜に駆ける (feat. Someone)", "夜に駆ける (feat. Someone)"),
            ("Yoru ni Kakeru (夜に駆ける)", "Yoru ni Kakeru (夜に駆ける)"),
            ("Lemon (Remix)", "Lemon (Remix)"),
            ("Lemon", "Lemon"),
        ] {
            assert_eq!(scrobble_title(title), own, "{title}");
        }
        // For lyrics it comes off too.
        assert_eq!(title_before_translation("曲名 (弾き語り)").as_deref(), Some("曲名"));
    }

    #[test]
    fn netease_searches_and_matches_by_the_title_before_its_translation() {
        let found = json!([
            {"name": "孤勇者", "ar": [{"name": "陈奕迅", "alias": ["Eason Chan"]}], "dt": 256000, "id": 1},
            {"name": "孤勇者 (Live)", "ar": [{"name": "陈奕迅", "alias": ["Eason Chan"]}], "dt": 257000, "id": 2}
        ]);
        // YouTube's own title for it has both.
        for title in ["孤勇者 - Warrior of the Darkness", "孤勇者 – Warrior of the Darkness", "孤勇者 (Warrior of the Darkness)", "孤勇者 (《英雄聯盟:雙城之戰》動畫劇集中文主題曲) - Warrior of the Darkness"] {
            assert_eq!(title_before_translation(title).as_deref(), Some("孤勇者"), "{title}");
            assert_eq!(netease_match(&found, title, "Eason Chan", 256000), Some(1), "{title}");
            // Someone else's of another length isn't this one.
            assert_eq!(netease_match(&found, title, "Someone Else", 258500), None, "{title}");
        }
        // A version, a title in Latin letters, and a dash with more of a title after it stay whole.
        // A number after a dash, or a title in accented Latin letters, too.
        for title in ["孤勇者 - Live", "孤勇者 - Remastered", "Love - Hate", "孤勇者 - 另一条路", "晴天 - 2", "Élan - Part II"] {
            assert_eq!(title_before_translation(title), None, "{title}");
        }
        // Only a translation comes off: a version before it stays.
        assert_eq!(title_before_translation("孤勇者 (Live) - Warrior of the Darkness").as_deref(), Some("孤勇者 (Live)"));
        assert_eq!(netease_match(&found, "孤勇者 - Live", "Eason Chan", 257000), Some(2));
        // The whole title beats the title before its translation, a little closer in length.
        let both = json!([
            {"name": "晴天", "ar": [{"name": "周杰伦", "alias": ["Jay Chou"]}], "dt": 180000, "id": 1},
            {"name": "晴天 (Sunny Day)", "ar": [{"name": "周杰伦", "alias": ["Jay Chou"]}], "dt": 180500, "id": 2}
        ]);
        assert_eq!(netease_match(&both, "晴天 (Sunny Day)", "Jay Chou", 180000), Some(2));
    }

    /// The single's lyrics are line by line and the album's word by word: both are asked
    /// for, the closest first. Another artist's, or another length's, isn't.
    #[test]
    fn netease_lists_other_releases_of_the_same_recording() {
        let found = json!([
            {"name": "Lemon", "ar": [{"name": "米津玄師"}], "dt": 256000, "id": 1},
            {"name": "Lemon", "ar": [{"name": "米津玄師"}], "dt": 255883, "id": 2},
            {"name": "Lemon", "ar": [{"name": "米津玄師"}], "dt": 254800, "id": 3},
            {"name": "Lemon (Live)", "alia": ["Lemon"], "ar": [{"name": "米津玄師"}], "dt": 256100, "id": 4}
        ]);
        assert_eq!(netease_matches(&found, "Lemon", "Kenshi Yonezu", 256000), [1, 2]);
        // As NetEase has it: the album's is 1.1 s off YouTube's length, too far to be matched
        // by length alone, but it's the single's other release all the same.
        assert_eq!(netease_matches(&found, "Lemon", "Kenshi Yonezu", 257000), [1, 2]);
        let named = json!([
            {"name": "Lemon", "ar": [{"name": "米津玄師", "alias": ["Kenshi Yonezu"]}], "dt": 256000, "id": 1},
            {"name": "Lemon", "ar": [{"name": "Other", "alias": ["Kenshi Yonezu"]}], "dt": 256000, "id": 2},
            {"name": "Lemon", "ar": [{"name": "米津玄師", "alias": ["Kenshi Yonezu"]}], "dt": 255500, "id": 3},
            // With someone else as well: another recording.
            {"name": "Lemon", "ar": [{"name": "米津玄師", "alias": ["Kenshi Yonezu"]}, {"name": "Other"}], "dt": 256300, "id": 5}
        ]);
        assert_eq!(netease_matches(&named, "Lemon", "Kenshi Yonezu", 256000), [1, 3]);
    }

    #[test]
    fn netease_matches_title_artist_and_recording_length() {
        let found = json!([
            {"name": "Song", "artists": [{"name": "Cover Artist"}], "duration": 180000, "id": 1},
            {"name": "Song (Live)", "artists": [{"name": "Artist"}], "duration": 180000, "id": 2},
            {"name": "Song", "artists": [{"name": "Artist"}], "duration": 189000, "id": 3},
            {"name": "Ｓｏｎｇ", "artists": [{"name": "Artist"}], "duration": 181000, "id": 4}
        ]);
        assert_eq!(netease_match(&found, "Song", "artist", 180000), Some(4));
        assert_eq!(netease_match(&found, "Song", "Al", 180000), None);
    }

    #[test]
    fn netease_slowed_and_sped_up_releases_match_their_own_entry() {
        // NetEase's own search hits for "Apple Vines" by The Autocollants.
        let found = json!([
            {"name": "Apple Vines", "ar": [{"name": "The Autocollants"}], "dt": 159386, "id": 1},
            {"name": "Apple Vines (Slowed Down)", "ar": [{"name": "The Autocollants"}], "dt": 167775, "id": 2},
            {"name": "Apple Vines (Sped Up)", "ar": [{"name": "The Autocollants"}], "dt": 144896, "id": 3}
        ]);
        assert_eq!(netease_match(&found, "Apple Vines (Slowed Down)", "The Autocollants", 167000), Some(2));
        assert_eq!(netease_match(&found, "Apple Vines (Slowed)", "The Autocollants", 168000), Some(2));
        assert_eq!(netease_match(&found, "Apple Vines (Speed Up)", "The Autocollants", 145000), Some(3));
        assert_eq!(netease_match(&found, "Apple Vines", "The Autocollants", 159000), Some(1));
        // Only the original there: a slowed version doesn't take it, even at about its length.
        assert_eq!(netease_match(&json!([found[0]]), "Apple Vines (Slowed Down)", "The Autocollants", 160000), None);
        assert_eq!(netease_match(&json!([found[0]]), "Apple Vines", "The Autocollants", 167775), None);
    }

    #[test]
    fn netease_matches_chinese_names_by_their_other_names() {
        let found = json!([
            {"name": "晴天", "tns": ["Sunny Day"], "ar": [{"name": "周杰伦", "alias": ["Jay Chou"]}], "dt": 269000, "id": 1},
            {"name": "晴天 (Live)", "ar": [{"name": "周杰伦", "alias": ["Jay Chou"]}], "dt": 270000, "id": 2}
        ]);
        assert_eq!(netease_match(&found, "Sunny Day", "Jay Chou", 269500), Some(1));
        assert_eq!(netease_match(&found, "晴天", "周杰伦", 269500), Some(1));
        assert_eq!(netease_match(&found, "晴天 (Sunny Day)", "Jay Chou", 269500), Some(1));
        assert_eq!(netease_match(&found, "晴天 (Live)", "Jay Chou", 270000), Some(2));
        // Someone else's 晴天 of another length isn't this one.
        assert_eq!(netease_match(&found, "晴天", "Someone Else", 271000), None);
    }

    #[test]
    fn netease_matches_an_artist_written_in_another_script_only_by_title_and_length() {
        let found = json!([
            {"name": "Lemon", "ar": [{"name": "米津玄師"}], "dt": 256000, "id": 1},
            {"name": "Lemon", "ar": [{"name": "米津玄師"}], "dt": 255883, "id": 2},
            {"name": "Lemon", "ar": [{"name": "Raon"}], "dt": 256400, "id": 3}
        ]);
        assert_eq!(netease_match(&found, "Lemon", "Kenshi Yonezu", 256000), Some(1));
        assert_eq!(netease_match(&found, "Lemon", "Kenshi Yonezu", 258000), None);
        // Two artists in that script with a "Lemon" that long: too close to call.
        let mut two = found.as_array().unwrap().clone();
        two.push(json!({"name": "Lemon", "ar": [{"name": "柠檬乐队"}], "dt": 256100, "id": 4}));
        assert_eq!(netease_match(&json!(two), "Lemon", "Kenshi Yonezu", 256000), None);
    }

    #[test]
    fn netease_keeps_translations_on_their_timestamps_even_if_a_line_is_missing() {
        let document = json!({
            "lrc": {"lyric": "{\"t\":0,\"c\":[{\"tx\":\"作词: \"},{\"tx\":\"Writer\"}]}\n[00:01.00]First\n[00:02.00]Second\n[00:03.00]Third"},
            "tlyric": {"lyric": "[by:someone]\n[00:01.02]第一\n[00:03.00]第三"},
            "romalrc": {"lyric": "[00:02.00]sekando"}
        });
        let got = netease_lyrics(&document, 5000);
        assert_eq!(got.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::NeteaseSynced]);
        let lyrics = &got[0];
        assert_eq!(lyrics.songwriters, ["Writer"]);
        assert_eq!(lyrics.lines.len(), 3);
        assert_eq!(lyrics.lines[0].translations[0], ("zh-Hans".into(), "第一".into()));
        assert!(lyrics.lines[1].translations.is_empty());
        assert_eq!(lyrics.lines[1].romanization.as_deref(), Some("sekando"));
        assert_eq!(lyrics.lines[2].translations[0], ("zh-Hans".into(), "第三".into()));
        // Lyrics without a translation are still lyrics.
        assert_eq!(netease_lyrics(&json!({"lrc": document["lrc"]}), 5000)[0].lines.len(), 3);
    }

    #[test]
    fn netease_word_timed_lines_get_the_line_extras() {
        let document = json!({
            "lrc": {"lyric": "[00:01.00]Hello world\n[00:03.00]版权管理方：Somebody\n[00:04.00]Again"},
            "yrc": {"lyric": "{\"t\":0,\"c\":[{\"tx\":\"作曲: \"},{\"tx\":\"Writer\"}]}\n[0,0](0,0,0) 作词 : Writer\n[1100,1500](1100,600,0)Hello (1700,900,0)world\n[4050,800](4050,800,0)(Again)"},
            "tlyric": {"lyric": "[00:01.00]你好世界\n[00:04.00]再一次"}
        });
        let got = netease_lyrics(&document, 6000);
        assert_eq!(got.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::NeteaseWord, Provider::NeteaseSynced]);
        let words = &got[0];
        assert_eq!(words.sync, Sync::Word);
        assert_eq!(words.songwriters, ["Writer"]);
        let sung: Vec<&Line> = words.lines.iter().filter(|l| !l.instrumental).collect();
        assert_eq!(sung.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Hello world", "(Again)"]);
        assert_eq!(sung[0].parts.iter().map(|p| (p.start, p.dur, p.text.as_str())).collect::<Vec<_>>(), [(1100, 600, "Hello "), (1700, 900, "world")]);
        assert_eq!(sung[1].translations[0].1, "再一次");
        // The rights holder's line isn't a lyric.
        assert_eq!(got[1].lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Hello world", "Again"]);
    }

    #[test]
    fn netease_untimed_lyrics_are_plain_and_instrumentals_have_none() {
        let plain = netease_lyrics(&json!({"lrc": {"lyric": "[by:someone]\nFirst line\nSecond line"}}), 5000);
        assert_eq!(plain.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::NeteasePlain]);
        assert_eq!(plain[0].lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["First line", "Second line"]);
        assert!(netease_lyrics(&json!({"lrc": {"lyric": "[00:00.00] 纯音乐，请欣赏\n"}}), 5000).is_empty());
        assert!(netease_lyrics(&json!({"nolyric": true}), 5000).is_empty());
        // A closing empty stamp doesn't make lines all at one time synced.
        let one_time = netease_lyrics(&json!({"lrc": {"lyric": "[00:00.00]First\n[00:00.00]Second\n[00:30.00]"}}), 40000);
        assert_eq!(one_time.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::NeteasePlain]);
    }

    #[test]
    fn netease_versions_and_artists_in_the_same_script_stay_apart() {
        let found = json!([{"name": "晴天", "ar": [{"name": "周杰伦", "alias": ["Jay Chou"]}], "dt": 269000, "id": 1}]);
        assert_eq!(netease_match(&found, "晴天 (Ｓｌｏｗｅｄ)", "Jay Chou", 269000), None);
        assert_eq!(netease_match(&found, "晴天（现场版）", "Jay Chou", 269000), None);
        let lemon = json!([{"name": "Lemon", "ar": [{"name": "Béatrice"}], "dt": 256000, "id": 1}]);
        assert_eq!(netease_match(&lemon, "Lemon", "Alice", 256000), None);
    }

    #[test]
    fn netease_extras_go_on_one_line_each() {
        let document = json!({
            "lrc": {"lyric": "[00:01.000]Yes\n[00:01.060]No\n[00:03.000]Maybe"},
            "tlyric": {"lyric": "[00:01.000]是"}
        });
        let lines = &netease_lyrics(&document, 5000)[0].lines;
        assert_eq!(lines.iter().map(|l| l.translations.len()).collect::<Vec<_>>(), [1, 0, 0]);
    }

    #[test]
    fn netease_word_timed_lines_take_extras_only_from_the_same_line() {
        let document = json!({
            "lrc": {"lyric": "[00:01.00]A\n[00:02.00]B\n[00:03.00]C"},
            "tlyric": {"lyric": "[00:01.00]甲\n[00:02.00]乙\n[00:03.00]丙"},
            "yrc": {"lyric": "[1000,500](1000,500,0)A\n[3000,500](3000,500,0)C\n[4000,500](4000,500,0)D\n[2147483647,1](2147483647,1,0)x"}
        });
        let words = &netease_lyrics(&document, 6000)[0];
        assert_eq!(words.provider, Provider::NeteaseWord);
        let got: Vec<(&str, Option<&str>)> = words.lines.iter().filter(|l| sung(l)).map(|l| (l.text.as_str(), l.translations.first().map(|t| t.1.as_str()))).collect();
        assert_eq!(got, [("A", Some("甲")), ("C", Some("丙")), ("D", None)]);
        // Its own timed translation comes first.
        let mut own = document.clone();
        own["ytlrc"] = json!({"lyric": "[00:01.00]子"});
        assert_eq!(netease_lyrics(&own, 6000)[0].lines.iter().find(|l| l.text == "A").unwrap().translations[0].1, "子");
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_is_clean_with_its_events_and_no_error() {
        assert!(stream_clean("event: metadata\ndata: {\"song\":\"a\"}\n\nevent: done\ndata: {}\n\n"));
        assert!(stream_clean("event: done\ndata: {}\n\n"));
        assert!(!stream_clean("event: error\ndata: {\"message\":\"rate limited\"}\n\n"));
        assert!(!stream_clean("event: metadata\ndata: {}\n\nevent: error\ndata: {}\n\n"));
        assert!(!stream_clean(""));
        assert!(!stream_clean("<html>busy</html>"));
    }

    #[test]
    fn the_lyrics_proxy_comes_from_the_environment() {
        assert_eq!(lyrics_proxy(None).as_deref(), Some(LYRICS_PROXY));
        assert_eq!(lyrics_proxy(Some("http://127.0.0.1:8787")).as_deref(), Some("http://127.0.0.1:8787/"));
        assert_eq!(lyrics_proxy(Some(" http://127.0.0.1:8787/ ")).as_deref(), Some("http://127.0.0.1:8787/"));
        for off in ["", "  ", "off", "OFF", " Off "] {
            assert_eq!(lyrics_proxy(Some(off)), None, "{off:?}");
        }
    }

    #[test]
    fn the_api_is_asked_directly_only_when_switched_on() {
        let built_in = Some(LYRICS_PROXY.to_owned());
        assert_eq!(lyrics_route(None, None, true), LyricsRoute { proxy: built_in.clone(), direct: false, no_key: false });
        for on in ["1", "true", "TRUE", "on", " On "] {
            assert_eq!(lyrics_route(None, Some(on), true), LyricsRoute { proxy: built_in.clone(), direct: true, no_key: false }, "{on:?}");
        }
        for not in ["", "0", "false", "off", "yes"] {
            assert!(!lyrics_route(None, Some(not), true).direct, "{not:?}");
        }
        // With or without a key, no proxy and no switch: Better Lyrics is skipped. With the
        // switch: the API alone. And someone's own server is asked either way.
        for keyed in [true, false] {
            assert_eq!(lyrics_route(Some("off"), None, keyed), LyricsRoute { proxy: None, direct: false, no_key: false });
            assert_eq!(lyrics_route(Some("off"), Some("1"), keyed), LyricsRoute { proxy: None, direct: true, no_key: false });
            for (switch, direct) in [(None, false), (Some("1"), true)] {
                assert_eq!(lyrics_route(Some("http://127.0.0.1:9"), switch, keyed), LyricsRoute { proxy: Some("http://127.0.0.1:9/".to_owned()), direct, no_key: false });
            }
        }
    }

    #[test]
    fn a_build_without_a_key_leaves_out_the_built_in_proxy_and_nothing_else() {
        // Written out, the built-in address is still the built-in proxy.
        for server in [None, Some("https://lyrics.aerimusic.app"), Some(" HTTPS://Lyrics.AeriMusic.app:443/ ")] {
            assert!(lyrics_route(server, None, true).proxy.is_some(), "{server:?}");
            // The API only when switched on: a missing key doesn't turn it on.
            for (switch, direct) in [(None, false), (Some("0"), false), (Some("1"), true)] {
                assert_eq!(lyrics_route(server, switch, false), LyricsRoute { proxy: None, direct, no_key: true }, "{server:?} {switch:?}");
            }
        }
    }

    #[test]
    fn only_the_proxys_own_address_is_official() {
        assert_eq!(LYRICS_PROXY_STREAM, format!("{LYRICS_PROXY}v2/lyrics"));
        for same in [LYRICS_PROXY_STREAM, "https://lyrics.aerimusic.app:443/v2/lyrics", "HTTPS://LYRICS.AERIMUSIC.APP/v2/lyrics"] {
            assert!(is_official(same), "{same}");
        }
        for other in [
            "http://lyrics.aerimusic.app/v2/lyrics",
            "https://lyrics.aerimusic.app:8443/v2/lyrics",
            "https://aerimusic.app/v2/lyrics",
            "https://www.lyrics.aerimusic.app/v2/lyrics",
            "https://lyrics.aerimusic.app./v2/lyrics",
            "https://lyrics.aerimusic.app.evil.test/v2/lyrics",
            "https://evil.test/lyrics.aerimusic.app/v2/lyrics",
            "https://lyrics.aerimusic.app@evil.test/v2/lyrics",
            "https://me@lyrics.aerimusic.app/v2/lyrics",
            "https://me:secret@lyrics.aerimusic.app/v2/lyrics",
            "https://lyrics.aerimusic.app/v2/lyrics/",
            "https://lyrics.aerimusic.app/v2/lyrics/more",
            "https://lyrics.aerimusic.app/V2/lyrics",
            "https://lyrics.aerimusic.app/invalidate",
            "https://lyrics.aerimusic.app/",
            "https://lyrics.aerimusic.app/v2/lyrics?",
            "https://lyrics.aerimusic.app/v2/lyrics?a=b",
            "https://lyrics.aerimusic.app/v2/lyrics#a",
            "https://lyrics.api.dacubeking.com/v2/lyrics",
            "http://127.0.0.1:8787/v2/lyrics",
            "lyrics.aerimusic.app/v2/lyrics",
            "",
        ] {
            assert!(!is_official(other), "{other}");
        }
    }

    /// Made up for these tests.
    const DUMMY_KEY: &str = "dummy-key-for-tests-0000000000000000";

    #[test]
    fn the_key_goes_only_to_the_proxys_own_address() {
        let key = key_value(DUMMY_KEY).unwrap();
        let headers = proxy_headers(LYRICS_PROXY_STREAM, Some(&key));
        let sent = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default();
        assert_eq!(headers.len(), 6);
        assert_eq!(sent("x-aeri-key"), DUMMY_KEY);
        assert_eq!(sent("x-aeri-client"), "desktop");
        assert_eq!(sent("x-aeri-version"), crate::update::build_version());
        assert_eq!((sent("x-aeri-platform"), sent("x-aeri-arch")), (std::env::consts::OS, std::env::consts::ARCH));
        assert!(["stable", "nightly", "dev"].contains(&sent("x-aeri-channel")));
        // Not shown where the request is, in a log or an error.
        assert!(headers["x-aeri-key"].is_sensitive());
        assert!(!format!("{headers:?}").contains(DUMMY_KEY));
        // Without a key, or to the API or another server, none of them go.
        assert!(proxy_headers(LYRICS_PROXY_STREAM, None).is_empty());
        for other in [format!("{API}v2/lyrics"), "http://127.0.0.1:8787/v2/lyrics".to_owned(), "https://lyrics.aerimusic.app.evil.test/v2/lyrics".to_owned()] {
            assert!(proxy_headers(&other, Some(&key)).is_empty(), "{other}");
        }
    }

    #[test]
    fn the_channel_goes_by_the_version_and_who_built_it() {
        assert_eq!(channel("0.5.0", true), "stable");
        assert_eq!(channel("0.5.0", false), "dev");
        for version in ["0.5.1-nightly.20261223", "0.5.1-nightly.20261223.2"] {
            assert_eq!(channel(version, true), "nightly", "{version}");
        }
    }

    /// A server on this machine that answers every request with `response`: its address, and
    /// what each request started with, in lowercase.
    async fn serve(response: &'static str) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (base, asked) = (format!("http://{}/", listener.local_addr().unwrap()), std::sync::Arc::new(std::sync::Mutex::new(Vec::new())));
        let noted = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut conn, _)) = listener.accept().await {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let Ok(byte) = conn.read_u8().await else { break };
                    head.push(byte);
                }
                let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
                // The form too: closing with some of it unread could cut the answer off.
                let len = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
                let _ = conn.read_exact(&mut vec![0u8; len]).await;
                noted.lock().unwrap().push(head);
                let _ = conn.write_all(response.as_bytes()).await;
                let _ = conn.shutdown().await;
            }
        });
        (base, asked)
    }

    /// A client of a build with a key, whichever way the tests were built.
    fn keyed_client(name: &str, http: reqwest::Client) -> (Client, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ytm-rs-lyrics-{name}-{}", std::process::id()));
        let mut client = Client::new(http, &dir);
        client.proxy_key = key_value(DUMMY_KEY);
        (client, dir)
    }

    /// Someone's own server gets no key even from a build that has one, and one that wants a
    /// login is asked again for the next song, as before.
    #[tokio::test]
    async fn another_server_gets_no_key_and_a_401_from_it_is_not_for_good() {
        let (base, asked) = serve("HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        let (client, dir) = keyed_client("own-server", reqwest::Client::builder().no_proxy().build().unwrap());
        assert!(client.proxy_key.is_some());
        for _ in 0..2 {
            assert_eq!(client.fetch_stream_proxy(&base, false, &[("videoId", "v".to_owned())]).await.unwrap(), None);
        }
        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 2);
        assert!(asked.iter().all(|head| head.starts_with("post /v2/lyrics ") && !head.contains("x-aeri-") && !head.contains(DUMMY_KEY)), "{asked:?}");
        assert!(!client.key_refused.load(Ordering::Relaxed));
        // The second client is for the built-in proxy only, so it was never made.
        assert!(client.no_redirects.get().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The built-in proxy is asked with the client that doesn't follow redirects, and not at all
    /// once it has refused the key. Both clients' requests end at a server on this machine: it
    /// stands in for the network's proxy, and connects them to nothing.
    #[tokio::test]
    async fn a_refused_key_is_not_sent_again() {
        const NO: &str = "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let ((usual, usual_asked), (alone, alone_asked)) = (serve(NO).await, serve(NO).await);
        let through = |proxy: &str| reqwest::Client::builder().proxy(reqwest::Proxy::all(proxy).unwrap()).build().unwrap();
        let (client, dir) = keyed_client("refused-key", through(&usual));
        client.no_redirects.set(through(&alone)).unwrap();
        let form = [("videoId", "v".to_owned())];
        assert_eq!(client.fetch_stream_proxy(LYRICS_PROXY, false, &form).await.unwrap(), None);
        assert_eq!(alone_asked.lock().unwrap().len(), 1);
        assert!(alone_asked.lock().unwrap()[0].starts_with("connect lyrics.aerimusic.app:443 "));

        *client.proxy_down.lock().unwrap() = None;
        client.key_refused.store(true, Ordering::Relaxed);
        for direct in [false, true] {
            assert_eq!(client.fetch_stream_proxy(LYRICS_PROXY, direct, &form).await.unwrap(), None);
        }
        assert_eq!(alone_asked.lock().unwrap().len(), 1);
        assert!(usual_asked.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_down_proxy_is_skipped_for_less_time_without_the_api_to_go_to() {
        assert_eq!(proxy_retry(true), Duration::from_secs(300));
        assert_eq!(proxy_retry(false), Duration::from_secs(60));
        use reqwest::StatusCode as S;
        // A bad request or a limited one doesn't mark the proxy down, with or without the API.
        for s in [S::BAD_REQUEST, S::TOO_MANY_REQUESTS, S::FORBIDDEN] {
            assert!(!proxy_down_for(s), "{s}");
        }
        assert_eq!(proxy_answer(S::BAD_REQUEST, true), ProxyAnswer::Refused);
    }

    #[test]
    fn only_a_proxy_stream_is_used_and_a_bad_request_is_not_retried() {
        use reqwest::StatusCode as S;
        for official in [true, false] {
            assert_eq!(proxy_answer(S::OK, official), ProxyAnswer::Use);
            assert_eq!(proxy_answer(S::BAD_REQUEST, official), ProxyAnswer::Refused);
            // A redirect too: the built-in proxy's isn't followed.
            for s in [S::NOT_FOUND, S::TOO_MANY_REQUESTS, S::BAD_GATEWAY, S::SERVICE_UNAVAILABLE, S::INTERNAL_SERVER_ERROR, S::LENGTH_REQUIRED, S::PAYLOAD_TOO_LARGE, S::FOUND, S::PERMANENT_REDIRECT] {
                assert_eq!(proxy_answer(s, official), ProxyAnswer::Fallback, "{s}");
            }
        }
        // Only the built-in proxy is sent a key it can refuse.
        for s in [S::UNAUTHORIZED, S::FORBIDDEN] {
            assert_eq!(proxy_answer(s, true), ProxyAnswer::KeyRefused, "{s}");
            assert_eq!(proxy_answer(s, false), ProxyAnswer::Fallback, "{s}");
        }
        assert!(proxy_down_for(S::NOT_FOUND) && proxy_down_for(S::BAD_GATEWAY) && proxy_down_for(S::SERVICE_UNAVAILABLE));
        assert!(!proxy_down_for(S::TOO_MANY_REQUESTS) && !proxy_down_for(S::OK));
    }

    #[test]
    fn the_stream_form_has_no_token() {
        let q = Query { video_id: "v", song: "s", artist: "", album: Some("al"), duration: Some(200), bare_song: "s", main_artist: "a" };
        let form = stream_form(&q);
        let keys: Vec<_> = form.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["videoId", "song", "duration", "album", "alwaysFetchMetadata"]);
    }

    /// The disk cache keeps what `from_stream` parsed, and the API's `spicy` events (lyrics
    /// that may only be kept 30 days from their `fetchedAt`) aren't parsed, so none is ever
    /// kept. If Spicy lyrics are ever read, the disk cache must expire a set holding them at
    /// `fetchedAt + 30 days` (1 day when `fetchedAt` is missing) before this is changed.
    #[test]
    fn spicy_lyrics_are_never_taken_from_the_stream() {
        let q = Query { video_id: "v", song: "s", artist: "a", album: None, duration: Some(200), bare_song: "s", main_artist: "a" };
        let body = "event: provider\ndata: {\"provider\":\"spicy\",\"results\":{\"lyrics\":\"{}\",\"timingType\":\"line\",\"fetchedAt\":1700000000}}\n\nevent: done\ndata: {}\n\n";
        assert!(from_stream(body, &q).is_empty());
    }

    #[test]
    fn an_unclean_stream_still_shows_its_lyrics() {
        let q = Query { video_id: "v", song: "s", artist: "a", album: None, duration: Some(200), bare_song: "s", main_artist: "a" };
        let body = "event: metadata\ndata: {\"song\":\"s\"}\n\nevent: error\ndata: {\"message\":\"kugou failed\"}\n\nevent: provider\ndata: {\"provider\":\"lrclib\",\"results\":{\"plain\":\"one\\ntwo\"}}\n\n";
        assert!(!stream_clean(body));
        assert!(from_stream(body, &q).iter().any(|l| l.provider == Provider::LrclibPlain));
    }

    fn timed(lines: &[(i32, i32, &str, bool)], sync: Sync) -> Lyrics {
        let lines = lines.iter().map(|&(start, dur, text, instrumental)| Line { start, dur, text: text.into(), instrumental, ..Default::default() }).collect();
        Lyrics { lines, sync, provider: Provider::LrclibSynced, language: None, songwriters: vec![], unison: None }
    }

    #[test]
    fn lrc_has_a_timed_line_each_and_clears_the_quiet() {
        let l = timed(
            &[(1500, 2000, " Hello ", false), (3500, 1000, "world", false), (4500, 8000, "", true), (12500, 1000, "again", false), (61_230, 500, "late", false)],
            Sync::Line,
        );
        assert_eq!(to_lrc(&l, 0), "[00:01.50]Hello
[00:03.50]world
[00:04.50]
[00:12.50]again
[00:13.50]
[01:01.23]late
[01:01.73]");
        // Shown 0.5 s later in the app: so in the file; never before the start.
        assert_eq!(to_lrc(&l, 500).lines().next(), Some("[00:02.00]Hello"));
        assert_eq!(to_lrc(&l, -2000).lines().next(), Some("[00:00.00]Hello"));
        // Word-timed lyrics go in by line: what every LRC reader takes.
        assert_eq!(to_lrc(&timed(&[(0, 900, "Hi", false)], Sync::Word), 0), "[00:00.00]Hi
[00:00.90]");
        // Without timing, just the words.
        assert_eq!(to_lrc(&timed(&[(0, 0, "One", false), (0, 0, "Two", false)], Sync::None), 0), "One
Two");
    }

    #[test]
    fn word_lrc_times_each_word() {
        let part = |start, dur, text: &str, bg| Part { start, dur, text: text.into(), bg };
        let mut l = timed(&[(1000, 2000, "Hold on (oh)", false), (4000, 1000, "No words timed", false)], Sync::Word);
        // "on" is held apart from "Hold", and the backing vocals overlap both.
        l.lines[0].parts = vec![part(1000, 400, "Hold", false), part(1400, 0, "\n  ", false), part(1600, 900, "on ", false), part(1200, 1800, "oh", true)];
        let text = "[00:01.00]<00:01.00>Hold<00:01.40> <00:01.60>on<00:02.50>
[00:04.00]No words timed
[00:05.00]";
        assert_eq!(to_word_lrc(&l, 0), text);
        assert!(to_word_lrc(&l, 500).starts_with("[00:01.50]<00:01.50>Hold<00:01.90> <00:02.10>on<00:03.00>"));
        // Syllables stay together.
        l.lines[0].parts = vec![part(1000, 400, "Hol", false), part(1400, 200, "ding", false)];
        assert_eq!(to_word_lrc(&l, 0).lines().next(), Some("[00:01.00]<00:01.00>Hol<00:01.40>ding<00:01.60>"));
        // It reads back with the same times.
        let back = parse_lrc(text, 5000);
        assert_eq!(back[0].text, "Hold on");
        assert_eq!(back[0].parts.iter().filter(|p| !p.text.trim().is_empty()).map(|p| (p.start, p.text.trim())).collect::<Vec<_>>(), [(1000, "Hold"), (1600, "on")]);
    }

    #[test]
    fn enhanced_lrc_parts() {
        let l = parse_lrc("[00:31.69] <00:31.69> Like <00:35.63>   <00:35.64> the <00:35.69>\n[00:40.00] Next", 60_000);
        assert_eq!(l[0].text, "Like the");
        assert_eq!(l[0].parts[0].start, 31690);
        // Spaced files: word segments are trimmed, spaces get their own parts.
        assert_eq!(l[0].parts[0].text, "Like");
        assert_eq!(l[0].parts[1].text, " ");
        assert_eq!(l[0].parts[0].dur, 3940);
        assert_eq!(l[1].start, 40000);
        // Last line runs to the end of the song.
        assert_eq!(l[1].dur, 20000);
    }

    #[test]
    fn an_lrc_line_with_several_times_is_sung_at_each() {
        let l = parse_lrc("[00:10.00]Verse\n[01:00.00][00:20.00]Chorus\n[00:30.00]Bridge\n[01:10.00]", 80_000);
        let got: Vec<_> = l.iter().map(|l| (l.start, l.dur, l.text.as_str())).collect();
        assert_eq!(got, [(10_000, 10_000, "Verse"), (20_000, 10_000, "Chorus"), (30_000, 30_000, "Bridge"), (60_000, 10_000, "Chorus"), (70_000, 10_000, "")]);
    }

    #[test]
    fn an_lrc_time_out_of_order_does_not_cut_the_line_before_it() {
        // A blank line stamped 3 s in the middle of a song, as NetEase has them.
        let l = parse_lrc("[00:01.00]One\n[01:27.44]Two\n[00:03.00]\n[01:30.76]Three", 100_000);
        let two = l.iter().find(|l| l.text == "Two").unwrap();
        assert_eq!((two.start, two.dur), (87_440, 3_320));
        // Lines at one time stay as the file has them.
        let l = parse_lrc("[00:05.00]Hello\n[00:05.00]你好\n[00:01.00]Before", 10_000);
        assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Before", "Hello", "你好"]);
    }

    #[test]
    fn an_lrc_time_without_hundredths_is_a_time() {
        let l = from_local_file("[00:05]Hello\n[00:07][00:12]World", 15_000).unwrap();
        assert_eq!(l.provider, Provider::LocalSynced);
        assert_eq!(l.lines.iter().map(|l| (l.start, l.text.as_str())).collect::<Vec<_>>(), [(5000, "Hello"), (7000, "World"), (12_000, "World")]);
        // Only in front of a line: a time of day in the words is one of the words.
        let l = parse_lrc("[00:05.00]Meet me at [12:30] sharp", 10_000);
        assert_eq!((l.len(), l[0].start, l[0].text.as_str()), (1, 5000, "Meet me at [12:30] sharp"));
    }

    #[test]
    fn an_lrc_time_with_hours_is_a_time() {
        // `lrc_time` already reads `h:mm:ss.xx`; the stamp gate must let it through,
        // for line stamps and word stamps alike.
        let l = parse_lrc("[1:02:03.04] <1:02:03.04> Hello\n[1:02:05.00]World", 3_800_000);
        assert_eq!(l.iter().map(|l| (l.start, l.text.as_str())).collect::<Vec<_>>(), [(3_723_040, "Hello"), (3_725_000, "World")]);
        // The word stamp makes a part, timed like a minute-form one.
        assert_eq!(l[0].parts.iter().map(|p| (p.start, p.dur, p.text.trim())).collect::<Vec<_>>(), [(3_723_040, 1960, "Hello")]);
    }

    #[test]
    fn an_lrc_time_with_three_parts_needs_a_fraction() {
        // Some files write 12.34 seconds as "[00:12:34]". Without a fraction
        // it is not read as 12 minutes and 34 seconds.
        let l = parse_lrc("[00:12:34]Words\n[00:20.00]Next", 60_000);
        assert_eq!(l.iter().map(|l| (l.start, l.text.as_str())).collect::<Vec<_>>(), [(20_000, "Next")]);
        let l = parse_lrc("[00:12:34.56]Words\n[13:00.00]Next", 900_000);
        assert_eq!(l[0].start, 754_560);
    }

    #[test]
    fn lrc_singer_labels_are_hidden() {
        // "v1:" names the singer. It is not a sung word, before the first
        // word stamp or just after it.
        for line in ["[00:05.00]v1: Hello <00:06.00>world", "[00:05.00]<00:05.00>v1: Hello <00:06.00>world"] {
            let l = parse_lrc(&format!("{line}\n[00:10.00]Next"), 20_000);
            assert_eq!(l[0].text, "Hello world", "{line}");
            assert!(l[0].parts.iter().all(|p| !p.text.contains("v1:")), "{line}");
        }
        let l = parse_lrc("[00:05.00]v2: Hello\n[00:10.00]Next", 20_000);
        assert_eq!(l[0].text, "Hello");
    }

    #[test]
    fn an_lrc_word_timed_line_with_several_times_is_sung_at_each() {
        // The repeats keep their words, shifted to each repeat's start.
        for stamp in ["<00:05.00>", "<0:00:05.00>"] {
            let l = parse_lrc(&format!("[00:05.00][00:10.00]{stamp}One\n[00:15.00]Next"), 20_000);
            let got: Vec<_> = l.iter().map(|l| (l.start, l.text.as_str(), l.parts.first().map(|p| p.start))).collect();
            assert_eq!(got, [(5000, "One", Some(5000)), (10_000, "One", Some(10_000)), (15_000, "Next", None)], "{stamp}");
        }
    }

    #[test]
    fn lrc_words_before_the_first_word_stamp_are_a_part() {
        // The karaoke renderer shows the parts, so the leading words need one,
        // starting with the line and running to the first word stamp.
        for stamp in ["<00:06.00>", "<0:00:06.00>"] {
            let l = parse_lrc(&format!("[00:05.00]Hello {stamp}world\n[00:10.00]Next"), 20_000);
            assert_eq!(l[0].text, "Hello world", "{stamp}");
            let got: Vec<_> = l[0].parts.iter().map(|p| (p.start, p.dur, p.text.as_str())).collect();
            assert_eq!(got, [(5000, 1000, "Hello "), (6000, 4000, "world")], "{stamp}");
        }
    }

    #[test]
    fn lrc_leading_background_words_stay_background() {
        // The main part already exists when the background words are walked.
        // They still need a background part of their own.
        let l = parse_lrc("[00:05.00]Main [bg: before <00:06.00>after]\n[00:10.00]Next", 20_000);
        let got: Vec<_> = l[0].parts.iter().map(|p| (p.start, p.dur, p.text.as_str(), p.bg)).collect();
        assert_eq!(got, [(5000, 1000, "Main ", false), (5000, 1000, " before ", true), (6000, 4000, "after", true)]);
    }

    #[test]
    fn lrc_background_text_keeps_the_main_part_duration() {
        // Background text after unclosed main words: both streams run to the
        // next line, or to the end of the song on the last line.
        for (text, dur) in [("[00:05.00]<00:05.00>Main words [bg: echo]\n[00:10.00]Next", 5000), ("[00:05.00]<00:05.00>Main words [bg: echo]", 15_000)] {
            let l = parse_lrc(text, 20_000);
            let got: Vec<_> = l[0].parts.iter().map(|p| (p.start, p.dur, p.text.as_str(), p.bg)).collect();
            assert_eq!(got, [(5000, dur, "Main words ", false), (5000, dur, " echo", true)], "{text}");
        }
    }

    #[test]
    fn an_lrc_repeat_with_a_huge_word_time_does_not_overflow() {
        // The word time saturates at i32::MAX. The repeat shift saturates too.
        let l = parse_lrc("[00:01.00][00:02.00]<999999:00.00>word", 10_000);
        assert_eq!(l.iter().map(|l| l.parts[0].start).collect::<Vec<_>>(), [i32::MAX, i32::MAX]);
    }

    #[test]
    fn lrc_skips_credits_and_reads_offset() {
        // The extension reads `offset` in seconds.
        let l = parse_lrc("[offset:+0.5]\n[00:01.00]作词 : 野田洋次郎\n[00:05.00]Hello\n[00:07.00]World", 10_000);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].start, 4500);
        assert_eq!(lrc_songwriters("[00:01.00]作词 : 野田洋次郎\n"), vec!["野田洋次郎"]);
    }

    #[test]
    fn saved_lyrics_keep_musixmatch_and_skip_unknown_sources() {
        // A song downloaded while Musixmatch was a source keeps its lyrics from there, after
        // every source still asked; one the app doesn't know is skipped, the rest read.
        let line = r#"{"start":1000,"dur":1000,"text":"la","parts":[],"agent":null,"instrumental":false,"translations":[],"romanization":null,"timed_roman":[]}"#;
        let source = |p: &str| format!(r#"{{"lines":[{line}],"sync":"Line","provider":"{p}","language":null,"songwriters":[]}}"#);
        let saved = format!(r#"{{"sources":[{},{},{}]}}"#, source("MusixmatchRich"), source("Gone"), source("LrclibSynced"));
        let set: LyricsSet = serde_json::from_str(&saved).unwrap();
        assert_eq!(set.sources.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::MusixmatchSaved, Provider::LrclibSynced]);
        let order: Vec<_> = Provider::ALL.iter().map(|p| (*p, true)).collect();
        assert_eq!(available(&order, &set), [Provider::LrclibSynced, Provider::MusixmatchSaved]);
        // Rich and synced both kept: the one with words sung is shown.
        let empty = r#"{"lines":[],"sync":"Line","provider":"MusixmatchRich","language":null,"songwriters":[]}"#;
        let both: LyricsSet = serde_json::from_str(&format!(r#"{{"sources":[{empty},{}]}}"#, source("MusixmatchSynced"))).unwrap();
        assert_eq!(both.sources.len(), 1);
        assert!(usable(&both.sources[0]));
        // A pin on either, or the saved lyrics, still holds.
        for k in ["musixmatch-richsync", "musixmatch-synced", "musixmatch-saved"] {
            assert_eq!(Provider::from_pin_key(k), Some(Provider::MusixmatchSaved));
        }
        assert_eq!(Provider::from_key("musixmatch-saved"), None);
        // Musixmatch alone still shows.
        let only: LyricsSet = serde_json::from_str(&format!(r#"{{"sources":[{}]}}"#, source("MusixmatchSynced"))).unwrap();
        assert_eq!(choose(&order, &HashMap::new(), "v", &only), Some(Provider::MusixmatchSaved));
        // And what's saved reads back as it was written.
        let again: LyricsSet = serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap();
        assert_eq!(again.sources.len(), 2);
    }

    #[test]
    fn qrc_drops_title_and_reads_syllables() {
        let xml = "<Lyric_1 LyricContent=\"[ti:x]\n[0,6350]Song - Artist(0,198)\n[1000,2000]Get(1000,500) (1500,10)Lucky(1510,490)\n\"/>";
        let l = parse_qrc(xml, 3000, Some(("Song", "Artist")));
        let sung: Vec<&Line> = l.iter().filter(|l| !l.instrumental).collect();
        assert_eq!(sung.len(), 1);
        assert_eq!(sung[0].text, "Get Lucky");
        assert_eq!(sung[0].parts[2].start, 1510);
    }

    #[test]
    fn ttml_parts_background_agents_and_extras() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:itunes="http://music.apple.com/lyric-ttml-internal" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xml:lang="ja"><head><metadata><ttm:agent type="person" xml:id="v1"/><ttm:agent type="person" xml:id="v2"/><iTunesMetadata xmlns="http://music.apple.com/lyric-ttml-internal"><translations><translation xml:lang="en"><text for="L1">Hello world</text></translation></translations><songwriters><songwriter>野田洋次郎</songwriter></songwriters><transliterations><transliteration xml:lang="ja-Latn"><text for="L1"><span begin="1.0" end="2.0">kon</span> <span begin="2.0" end="3.0">nichiwa</span></text></transliteration></transliterations></iTunesMetadata></metadata></head><body dur="20.0"><div>
<p begin="1.0" end="3.0" itunes:key="L1" ttm:agent="v1"><span begin="1.0" end="1.5">こん</span><span begin="1.5" end="2.0">に</span> <span begin="2.0" end="3.0">ちは</span><span ttm:role="x-bg"><span begin="2.5" end="3.5">(yeah)</span></span></p>
<p begin="10.0" end="11.0" itunes:key="L2" ttm:agent="v2">Line two</p></div></body></tt>"#;
        let t = parse_ttml(xml, 0);
        assert!(t.word_synced);
        assert_eq!(t.language.as_deref(), Some("ja"));
        assert_eq!(t.songwriters, vec!["野田洋次郎"]);
        let l = &t.lines[0];
        assert_eq!(l.text, "こんに ちは(yeah)");
        assert_eq!(l.parts.len(), 5);
        assert_eq!(l.parts[2], Part { start: 2000, dur: 0, text: " ".into(), bg: false });
        assert!(l.parts[4].bg && l.parts[4].start == 2500);
        assert_eq!(l.agent.as_deref(), Some("v1"));
        assert_eq!(l.translations, vec![("en".to_owned(), "Hello world".to_owned())]);
        assert_eq!(l.romanization.as_deref(), Some("kon nichiwa"));
        assert_eq!(l.timed_roman.len(), 3);
        // A gap of more than five seconds becomes an instrumental line.
        assert!(t.lines[1].instrumental && t.lines[1].start == 3000);
        assert_eq!(t.lines[2].agent.as_deref(), Some("v2"));
        assert!(t.lines[2].parts.is_empty());
        assert!(t.lines.last().unwrap().instrumental);
        // Copied, the timed words are joined with the background vocals after them, and
        // the translation, romanization, times and breaks stay out.
        assert_eq!(line_words(l), "こんに ちは (yeah)");
        let lyrics = Lyrics::new(Provider::UnisonRich, t.lines, None, vec![]).unwrap();
        assert_eq!(copy_text(&lyrics), "こんに ちは (yeah)\nLine two");
    }

    #[test]
    fn copied_lines_are_their_text_without_timed_words() {
        let line = |text: &str| Line { start: 1000, dur: 500, text: text.into(), ..Default::default() };
        assert_eq!(line_words(&line("  Hello there ")), "Hello there");
        // Timed words that carry no text (LRC stamps) leave the line's own text.
        let stamped = Line { parts: vec![Part { start: 1000, dur: 0, text: String::new(), bg: false }], ..line("Stamped") };
        assert_eq!(line_words(&stamped), "Stamped");
        // Formatted TTML: the break and indent between two spans is one space, not a new line.
        let part = |text: &str| Part { start: 1000, dur: 100, text: text.into(), bg: false };
        let formatted = Line { parts: vec![part("Hello"), part("\n      "), part("world ")], ..line("Hello world") };
        assert_eq!(line_words(&formatted), "Hello world");
        let break_ = Line { instrumental: true, ..Default::default() };
        let lyrics = Lyrics::new(Provider::LrclibSynced, vec![line("One"), break_, line(""), line("Two")], None, vec![]).unwrap();
        // A blank line between verses stays, as it's shown.
        assert_eq!(copy_text(&lyrics), "One\n\nTwo");
    }

    #[test]
    fn ttml_line_ending_before_it_starts_runs_to_the_next() {
        // Unison's "Cinderella" (#254) ends on an empty line whose end is 0: the break
        // after the last line must come after it, not span the whole song from 0.
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml"><body dur="00:08:00.000"><div>
<p begin="00:07:48.320" end="00:07:54.200"><span begin="00:07:48.320" end="00:07:54.200">rain</span></p>
<p begin="00:07:54.200"><span begin="00:07:54.200" end="00:07:55.000">la</span></p>
<p begin="00:07:56.000" end="00:00:00.000"></p></div></body></tt>"#;
        let lines = parse_ttml(xml, 0).lines;
        assert!(lines.windows(2).all(|w| w[0].start <= w[1].start), "{lines:?}");
        assert!(lines.iter().all(|l| l.dur >= 0), "{lines:?}");
        // (lines[0] is the break before the first line.) A line without an end runs to
        // the next one, and the empty last line to the song's end.
        assert_eq!((lines[2].start, lines[2].dur), (474_200, 1800));
        assert_eq!((lines[3].start, lines[3].dur), (476_000, 4000));
        assert_eq!(lines.len(), 4);
    }

    #[test]
    fn break_after_the_last_line_follows_the_latest_end() {
        // The last line ends inside the one before it.
        let line = |start, dur| Line { start, dur, text: "x".into(), ..Default::default() };
        let out = insert_instrumentals(vec![line(1000, 20_000), line(2000, 1000)], 60_000);
        let gap = out.last().unwrap();
        assert!(gap.instrumental && gap.start == 21_000 && gap.dur == 39_000, "{out:?}");
    }

    /// A song's Lyrics tab as the mobile app gets it.
    fn youtube_tab(lines: Value) -> Value {
        serde_json::json!({"contents": {"elementRenderer": {"newElement": {"type": {"componentType": {"model": {"timedLyricsModel": {"lyricsData": {"timedLyricsData": lines}}}}}}}}})
    }

    fn cue(text: &str, start: &str, end: &str) -> Value {
        serde_json::json!({"lyricLine": text, "cueRange": {"startTimeMilliseconds": start, "endTimeMilliseconds": end}})
    }

    #[test]
    fn youtube_times_a_songs_lines() {
        let tab = youtube_tab(serde_json::json!([
            cue("♪", "0", "18870"),
            cue("One", "18870", "22850"),
            cue("Two", "22850", "27060"),
            cue("♪", "27060", "30000"),
            cue("Three", "30000", "34000"),
        ]));
        let got = from_youtube("One\nTwo\n\nThree", &tab, 60_000);
        assert_eq!(got.iter().map(|l| (l.provider, l.sync)).collect::<Vec<_>>(), [(Provider::YoutubeSynced, Sync::Line), (Provider::YoutubePlain, Sync::None)]);
        // A note is a stretch nobody sings over: a long one is an instrumental break.
        let lines: Vec<_> = got[0].lines.iter().map(|l| (l.start, l.dur, l.text.as_str(), l.instrumental)).collect();
        assert_eq!(lines, [(0, 18_870, "", true), (18_870, 3_980, "One", false), (22_850, 4_210, "Two", false), (30_000, 4_000, "Three", false), (34_000, 26_000, "", true)]);
    }

    /// A music video's lines mostly come without times, and a song can have no lyrics tab
    /// for the mobile app at all.
    #[test]
    fn youtube_lines_without_times_are_plain_text() {
        for tab in [youtube_tab(serde_json::json!([{"lyricLine": "One"}, {"lyricLine": "Two"}])), Value::Null] {
            let got = from_youtube("One\nTwo", &tab, 60_000);
            assert_eq!(got.iter().map(|l| (l.provider, l.sync, l.lines.len())).collect::<Vec<_>>(), [(Provider::YoutubePlain, Sync::None, 2)]);
        }
        assert!(from_youtube("", &Value::Null, 60_000).is_empty());
    }

    /// Some sped-up songs come with a longer version's times: "Hold the Drama (Sped Up)"
    /// (3JyI190CTN4) is 2:36 long, with a line at 2:50.
    #[test]
    fn youtube_times_past_the_songs_end_are_another_versions() {
        let tab = youtube_tab(serde_json::json!([cue("One", "1000", "4000"), cue("Two", "170500", "174400")]));
        let got = |song_ms| from_youtube("One\nTwo", &tab, song_ms).iter().map(|l| l.provider).collect::<Vec<_>>();
        assert_eq!(got(156_000), [Provider::YoutubePlain]);
        // The length is in whole seconds, and 0 when it isn't known.
        for song_ms in [170_000, 0] {
            assert_eq!(got(song_ms), [Provider::YoutubeSynced, Provider::YoutubePlain]);
        }
    }

    #[test]
    fn lrclib_picks_the_closest_synced_hit() {
        let hits: Vec<Value> = serde_json::from_value(serde_json::json!([
            { "duration": 200.0, "plainLyrics": "far off" },
            { "duration": 181.0, "plainLyrics": "plain only" },
            { "duration": 182.5, "syncedLyrics": "[00:01.00]synced", "plainLyrics": "synced" },
            { "duration": 180.0, "instrumental": true },
        ]))
        .unwrap();
        let got = from_lrclib(&hits, "Song", 180_000);
        assert_eq!(got.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::LrclibSynced, Provider::LrclibPlain]);
        assert_eq!(got[0].lines.iter().find(|l| !l.instrumental).unwrap().text, "synced");
        // Nothing within 3 s: nothing, rather than another song's lyrics.
        assert!(from_lrclib(&hits, "Song", 120_000).is_empty());
    }

    const LYRICSFILE: &str = r#"version: '1.0'
metadata:
  title: Song
  artist: Artist
  duration_ms: 180000
  language: en
lines:
- text: I've been tryna call
  start_ms: 27100
  end_ms: 28198
  words:
  - text: 'I''ve '
    start_ms: 27139
  - text: 'been '
    start_ms: 27528
    end_ms: 27700
  - text: 'tryna '
    start_ms: 27819
  - text: call
    start_ms: 28130
- text: ooh
  start_ms: 29000
plain: |
  I've been tryna call
  ooh
"#;

    #[test]
    fn a_lyricsfile_times_every_word() {
        let l = parse_lyricsfile(LYRICSFILE, 180_000).unwrap();
        assert_eq!((l.provider, l.sync, l.language.as_deref()), (Provider::LrclibWord, Sync::Word, Some("en")));
        // The quiet before the first line comes first.
        assert!(l.lines[0].instrumental);
        let first = &l.lines[1];
        assert_eq!((first.start, first.dur, first.text.as_str()), (27100, 1098, "I've been tryna call"));
        let words: Vec<_> = first.parts.iter().map(|p| (p.start, p.dur, p.text.as_str())).collect();
        // A word without an end runs to the next one, the last to the line's end.
        assert_eq!(words, [(27139, 389, "I've "), (27528, 172, "been "), (27819, 311, "tryna "), (28130, 68, "call")]);
        // A line with neither words nor an end, the last one: to the song's end.
        assert_eq!((l.lines[2].text.as_str(), l.lines[2].end(), l.lines[2].parts.len()), ("ooh", 180_000, 0));
    }

    #[test]
    fn a_lyricsfile_that_cant_be_read_is_no_lyrics() {
        for bad in ["", "not: [yaml", &LYRICSFILE.replace("'1.0'", "'2.0'"), &LYRICSFILE.replace("27100", "soon"), &LYRICSFILE.replace("27139", "-1")] {
            assert!(parse_lyricsfile(bad, 180_000).is_none(), "{bad}");
        }
        // Times no song has, and an end before its start, don't overflow.
        let odd = LYRICSFILE.replace("28198", "2147483647").replace("27700", "1");
        assert!(parse_lyricsfile(&odd, 180_000).unwrap().lines.iter().all(|l| l.dur >= 0 && l.parts.iter().all(|p| p.dur >= 0)));
    }

    #[test]
    fn lrclib_words_are_the_songs_own() {
        let hit = |title: &str, duration: f64, file: &str| serde_json::json!({
            "trackName": title, "duration": duration, "hasWordSync": true, "syncedLyrics": "[00:01.00]la", "lyricsfile": file,
        });
        let marked = |word: &str| LYRICSFILE.replace("ooh", word);
        let hits = [hit("Song (Live)", 180.0, &marked("live")), hit("SONG", 182.0, &marked("further")), hit("Song", 181.0, &marked("closest")), hit("Song", 180.0, "unreadable")];
        let last = |got: &[Lyrics]| got.iter().find(|l| l.provider == Provider::LrclibWord).map(|l| l.lines.last().unwrap().text.clone());
        assert_eq!(last(&from_lrclib(&hits, "Song", 180_000)).as_deref(), Some("closest"));
        // Another version's words aren't this song's; its line-timed lyrics still come.
        let other = from_lrclib(&hits, "Song (Acoustic)", 180_000);
        assert_eq!(other.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::LrclibSynced]);
        assert_eq!(last(&from_lrclib_manual(&hits, "song", None)).as_deref(), Some("closest"));
    }

    #[test]
    fn speed_markers_leave_the_original_title() {
        for (title, original, edit) in [
            ("Apple Vines (Slowed Down)", "Apple Vines", SpeedEdit::Slowed),
            ("Song [SLOWED]", "Song", SpeedEdit::Slowed),
            ("Song { Slowed + Reverb }", "Song", SpeedEdit::Slowed),
            ("Song <Super Slowed>", "Song", SpeedEdit::Slowed),
            ("Song ［Sped Up］", "Song", SpeedEdit::SpedUp),
            ("Song 【Speed UP】", "Song", SpeedEdit::SpedUp),
            ("Song (Nightcore)", "Song", SpeedEdit::SpedUp),
            ("Song (Daycore)", "Song", SpeedEdit::Slowed),
            ("NIGHTCORE - Song", "Song", SpeedEdit::SpedUp),
            ("Song — DAYCORE", "Song", SpeedEdit::Slowed),
            ("Song (slowed) (2009 Remaster)", "Song (2009 Remaster)", SpeedEdit::Slowed),
        ] {
            assert_eq!(original_title(title), Some((original.to_owned(), edit)));
        }
        for title in ["Song (Reverb)", "Song (Remix)", "Song (Nightcore Remix)", "Slow", "Nightcore", "Nightcore Love", "(Slowed)"] {
            assert_eq!(original_title(title), None, "{title}");
        }
    }

    #[test]
    fn original_length_comes_from_the_largest_duration_group() {
        let hit = |title, artist, duration: Option<f64>, line| serde_json::json!({
            "trackName": title, "artistName": artist, "duration": duration, "syncedLyrics": line,
        });
        let durations = [174.0, 159.0, 159.36, 159.0, 159.386, 159.0, 159.381, 190.0, 159.0, 159.0];
        // A wrong-title hit within the cluster precedes the first real hit.
        let mut hits = vec![
            hit("Apple Vines (Paused)", "The Autocollants", Some(159.386), "[00:05.00]Wrong title"),
            hit("Apple Vines", "Other Artist", Some(159.0), "[00:05.00]Wrong artist"),
            hit("Apple Vines", "The Autocollants", None, "[00:05.00]No duration"),
        ];
        hits.extend(durations.into_iter().enumerate().map(|(i, duration)| {
            let line = if i == 1 { "[00:10.00]First sheet" } else { "[00:15.00]Other sheet" };
            hit("apple  vines", "THE AUTOCOLLANTS", Some(duration), line)
        }));
        let l = from_lrclib_original(&hits, "Apple Vines", "The Autocollants", SpeedEdit::Slowed, 167.8).unwrap();
        assert_eq!(l.provider, Provider::OriginalRetimed);
        assert_eq!(l.sync, Sync::Line);
        assert_eq!(l.lines[0].text, "First sheet");
        assert_eq!(l.lines[0].start, 10_553);
        assert_eq!(l.lines[0].end(), 167_800);
        // The 190 s outlier would fit this marker, but the original's duration doesn't.
        assert!(from_lrclib_original(&hits, "Apple Vines", "The Autocollants", SpeedEdit::SpedUp, 167.8).is_none());

        // Fractional lengths count together even when each is unique.
        let hits = [130.0, 130.0, 120.5, 120.0, 119.6].map(|d| hit("Song", "Artist", Some(d), "[00:01.00]la"));
        let l = from_lrclib_original(&hits, "Song", "Artist", SpeedEdit::Slowed, 150.0).unwrap();
        assert_eq!(l.lines[0].start, 1245);
    }

    #[test]
    fn speed_ratio_agrees_with_the_marker_and_changes_timing_enough() {
        for (edit, valid, invalid) in [
            (SpeedEdit::Slowed, [102.0, 130.0, 200.0], [80.0, 100.0, 101.9, 200.1]),
            (SpeedEdit::SpedUp, [50.0, 80.0, 98.0], [49.9, 98.1, 100.0, 120.0]),
        ] {
            for d in valid {
                assert_eq!(edit.ratio(d, 100.0), Some(d / 100.0));
            }
            for d in invalid {
                assert_eq!(edit.ratio(d, 100.0), None);
            }
        }
    }

    #[test]
    fn retiming_scales_lines_parts_and_timed_romanisation() {
        let part = |start, dur| Part { start, dur, text: "la".into(), bg: false };
        let mut lines = [
            Line { start: 1001, dur: 499, parts: vec![part(1100, 399)], timed_roman: vec![part(1099, 250)], ..Default::default() },
            Line { start: 1500, dur: 1000, instrumental: true, ..Default::default() },
        ];
        scale_timestamps(&mut lines, 1.2);
        assert_eq!((lines[0].start, lines[0].dur), (1201, 599));
        assert_eq!(lines[0].parts, vec![part(1320, 479)]);
        assert_eq!(lines[0].timed_roman, vec![part(1319, 300)]);
        assert_eq!((lines[1].start, lines[1].dur), (1800, 1200));
    }

    #[test]
    fn original_lookup_requires_a_speed_edit_without_usable_synced_lyrics() {
        let mut q = Query {
            video_id: "v", song: "Song (Slowed)", artist: "Artist", album: None,
            duration: Some(180), bare_song: "Song (Slowed)", main_artist: "Artist",
        };
        let plain = timed(&[(0, 0, "plain", false)], Sync::None);
        let instrumental = timed(&[(1000, 8000, "", true)], Sync::Line);
        assert!(original_lookup(&q, &[plain, instrumental]).is_some());
        for sync in [Sync::Line, Sync::Word] {
            assert!(original_lookup(&q, &[timed(&[(1000, 500, "exact", false)], sync)]).is_none());
        }
        // YouTube Music's times can be the original's, and the retimed ones go before them.
        let youtube = Lyrics { provider: Provider::YoutubeSynced, ..timed(&[(1000, 500, "original's", false)], Sync::Line) };
        assert!(original_lookup(&q, &[youtube]).is_some());
        let at = |p| Provider::ALL.iter().position(|q| *q == p);
        assert!(at(Provider::OriginalRetimed) < at(Provider::YoutubeSynced));
        q.bare_song = "Song";
        assert!(original_lookup(&q, &[]).is_none());
        q.bare_song = "Song (Slowed)";
        q.duration = None;
        assert!(original_lookup(&q, &[]).is_none());
    }

    #[test]
    fn ttml_times() {
        assert_eq!(ttml_time("1:02.345"), 62345);
        assert_eq!(ttml_time("12.5s"), 12500);
        assert_eq!(ttml_time("250ms"), 250);
        assert_eq!(ttml_time("01:00:01.000"), 3_601_000);
    }

    #[test]
    fn unison_lyrics_saved_without_a_credit_credit_unison_alone() {
        let lyrics = |provider, unison| Lyrics { lines: vec![], sync: Sync::None, provider, language: None, songwriters: vec![], unison };
        let had = UnisonCredit { video_id: "v".into(), submitter: Some(("boidu".into(), "k".into())) };
        let mut set = LyricsSet { sources: vec![lyrics(Provider::UnisonSynced, None), lyrics(Provider::UnisonPlain, Some(had.clone())), lyrics(Provider::LrclibSynced, None)], ..Default::default() };
        set.credit_unison("v");
        assert_eq!(set.sources[0].unison, Some(UnisonCredit { video_id: "v".into(), submitter: None }));
        // One that has its credit keeps it, and other sources get none.
        assert_eq!((set.sources[1].unison.as_ref(), set.sources[2].unison.as_ref()), (Some(&had), None));
    }

    #[test]
    fn unison_credits_the_song_and_submitter() {
        let v: Value = serde_json::from_str(include_str!("testdata/unison-hey-boyyy.json")).unwrap();
        let got = from_unison(&v["data"], "asked", 180_000);
        let c = got[0].unison.as_ref().unwrap();
        assert_eq!(got[0].provider, Provider::UnisonRich);
        assert_eq!(c.song_url(), "https://unison.betterlyrics.org/song/Xk_vH2uOb2c");
        let (name, key) = c.submitter.as_ref().unwrap();
        assert_eq!(name, "boidu");
        assert_eq!(UnisonCredit::submitter_url(key), "https://unison.betterlyrics.org/curator/a80e8e35cf2d400a2d6a52abb66118690f0c81a7bfad4c4a1603d61e85ae6ea2");
        // No submitter or video id: Unison alone, linked to the song asked for.
        let bare = serde_json::json!({ "format": "plain", "lyrics": "la la" });
        let c = from_unison(&bare, "asked", 0)[0].unison.clone().unwrap();
        assert_eq!(c, UnisonCredit { video_id: "asked".into(), submitter: None });
    }

    #[test]
    fn real_stream_parses_every_provider() {
        let Ok(body) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/research/nandemonaiya.sse")) else { return };
        let q = Query { video_id: "n89SKAymNfA", song: "Nandemonaiya - movie ver.", artist: "RADWIMPS", album: None, duration: Some(343), bare_song: "", main_artist: "" };
        let got = from_stream(&body, &q);
        let keys: Vec<&str> = got.iter().map(|l| l.provider.key()).collect();
        assert!(keys.contains(&"bLyrics-richsynced"), "{keys:?}");
        let bl = got.iter().find(|l| l.provider == Provider::BLyricsRich).unwrap();
        assert_eq!(bl.sync, Sync::Word);
        assert!(bl.lines.iter().any(|l| l.timed_roman.len() > 3));
        assert_eq!(bl.songwriters, vec!["野田洋次郎"]);
    }

    #[test]
    fn from_local_file_parses_lrc_bom_plain_and_empty() {
        let lrc = "[00:01.50]First line\n[00:04.00]Second line";
        let got = from_local_file(lrc, 10_000).expect("synced lrc");
        assert_eq!(got.provider, Provider::LocalSynced);
        assert_eq!(got.sync, Sync::Line);
        assert_eq!(got.lines.len(), 2);
        assert_eq!(got.lines[0].start, 1500);
        assert_eq!(got.lines[0].text, "First line");

        let with_bom = format!("\u{feff}{lrc}");
        let got_bom = from_local_file(&with_bom, 10_000).expect("lrc with BOM");
        assert_eq!(got_bom.provider, Provider::LocalSynced);
        assert_eq!(got_bom.sync, Sync::Line);
        assert_eq!(got_bom.lines[0].text, "First line");

        let plain = from_local_file("Just plain\nlyrics text", 0).expect("plain fallback");
        assert_eq!(plain.provider, Provider::LocalPlain);
        assert_eq!(plain.sync, Sync::None);
        assert_eq!(plain.lines.len(), 2);
        assert_eq!(plain.lines[0].text, "Just plain");

        assert!(from_local_file("", 0).is_none());
        assert!(from_local_file("   \n\t  \n", 0).is_none());
        assert!(from_local_file("\u{feff}   ", 0).is_none());
    }

    #[test]
    fn parse_duration_input_handles_valid_and_invalid() {
        assert_eq!(parse_duration_input("3:45"), Some(225));
        assert_eq!(parse_duration_input(" 3:45 "), Some(225));
        assert_eq!(parse_duration_input("1:02:03"), Some(3723));
        assert_eq!(parse_duration_input("225"), Some(225));
        assert_eq!(parse_duration_input(""), None);
        assert_eq!(parse_duration_input("   "), None);
        assert_eq!(parse_duration_input("0"), None);
        assert_eq!(parse_duration_input("0:00"), None);
        assert_eq!(parse_duration_input("abc"), None);
        assert_eq!(parse_duration_input("3:99"), None);
        assert_eq!(parse_duration_input("1:60:00"), None);
        assert_eq!(parse_duration_input("-5"), None);
        // Up to a day; past it is a typo, and its milliseconds wouldn't fit.
        assert_eq!(parse_duration_input("24:00:00"), Some(86_400));
        assert_eq!(parse_duration_input("24:00:01"), None);
        assert_eq!(parse_duration_input("4294967295"), None);
    }

    #[test]
    fn a_whole_number_lrc_offset_is_milliseconds() {
        // The LRC tag's own unit, as `.lrc` files write it; positive shows the words sooner.
        for (off, start) in [("+500", 4500), ("-500", 5500), ("250", 4750), ("0.5", 4500)] {
            let l = from_local_file(&format!("[offset:{off}]\n[00:05.00]Hello\n[00:07.00]World"), 10_000).unwrap();
            assert_eq!(l.lines[0].start, start, "{off}");
        }
    }

    #[test]
    fn an_absurd_lrc_offset_saturates_instead_of_overflowing() {
        for off in ["+99999999999", "-99999999999", "1e300", "-inf"] {
            let l = parse_lrc(&format!("[offset:{off}]\n[00:01.00]<00:01.00>one <00:01.50>two\n[00:05.00]three"), 10_000);
            assert_eq!(l.len(), 2, "{off}");
        }
        let early = parse_lrc("[offset:+99999999999]\n[00:01.00]one", 10_000);
        assert_eq!(early[0].start, 1000 - i32::MAX);
        let late = parse_lrc("[offset:-99999999999]\n[00:01.00]one", 10_000);
        assert_eq!(late[0].start, i32::MAX);
    }

    #[test]
    fn local_providers_work_with_available_choose_and_from_pin_key() {
        assert!(!Provider::ALL.contains(&Provider::LocalSynced));
        assert!(!Provider::ALL.contains(&Provider::LocalPlain));
        assert_eq!(Provider::from_key("local-synced"), None);
        assert_eq!(Provider::from_key("local-plain"), None);
        assert_eq!(Provider::from_pin_key("local-synced"), Some(Provider::LocalSynced));
        assert_eq!(Provider::from_pin_key("local-plain"), Some(Provider::LocalPlain));
        assert_eq!(Provider::LocalSynced.key(), "local-synced");
        assert_eq!(Provider::LocalPlain.key(), "local-plain");
        assert_eq!(Provider::LocalSynced.name(), "Local file");
        assert_eq!(Provider::LocalPlain.name(), "Local file");
        assert_eq!(Provider::LocalSynced.sync(), SyncKind::Line);
        assert_eq!(Provider::LocalPlain.sync(), SyncKind::Unsynced);

        let order: Vec<(Provider, bool)> = Provider::ALL.iter().map(|p| (*p, true)).collect();
        let synced = from_local_file("[00:01.00]Synced", 5000).unwrap();
        let plain = from_local_file("Plain", 0).unwrap();
        let set = LyricsSet::new(vec![synced, plain], false);

        assert_eq!(available(&order, &set), vec![Provider::LocalSynced, Provider::LocalPlain]);
        let empty_pins = HashMap::new();
        assert_eq!(choose(&order, &empty_pins, "v1", &set), Some(Provider::LocalSynced));

        let pins = HashMap::from([("v1".to_owned(), Provider::LocalPlain)]);
        assert_eq!(choose(&order, &pins, "v1", &set), Some(Provider::LocalPlain));
    }
}
