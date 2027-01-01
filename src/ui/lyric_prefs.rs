//! The listener's lyrics settings, the same ones the better-lyrics extension keeps:
//! source order (some switched off) with a per-song pick, translation language, and
//! timing offsets. Also the smoothed clock the lyrics follow.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::lyrics::{Line, LyricsSet, Provider, SyncKind};
use crate::preset::{LyricStyle, Preset, Weight};

/// Offsets are seconds taken off the lyrics clock: positive shows lyrics later.
pub struct Prefs {
    pub order: Vec<(Provider, bool)>,
    pub target: String,
    /// Used when the lyrics are already in `target`.
    pub fallback_target: Option<String>,
    pub skip_romanization: BTreeSet<&'static str>,
    pub skip_translation: BTreeSet<&'static str>,
    pub global_offset: f32,
    pub word_trim: f32,
    pub line_trim: f32,
    /// "videoId|source" → offset.
    pub song_offsets: HashMap<String, f32>,
    /// videoId → source picked for that song.
    pub pins: HashMap<String, Provider>,
    /// Lyrics text size, as a multiple of the theme's own size.
    pub text_scale: f32,
    /// The lines' weight in place of the theme's. `None`: the theme's own.
    pub weight: Option<Weight>,
    /// Translations' and romanizations' size, as a multiple of their own against the line.
    pub deco_scale: f32,
    /// The theme whose lyrics look the lyrics take (its fonts, sweep, glow, blur and
    /// breaks), the rest of the app keeping its own. `None`: the theme in use.
    pub look: Option<String>,
}

/// The range and step of the lyrics text size setting.
pub const TEXT_SCALE: (f32, f32, f32) = (0.6, 1.8, 0.1);
/// … and of the translation size setting.
pub const DECO_SCALE: (f32, f32, f32) = (0.6, 2.0, 0.1);

/// Only skip a language identified by the selected lyrics source.
fn excluded(languages: &BTreeSet<&str>, language: Option<&str>) -> bool {
    language.is_some_and(|tag| {
        let base = base_language(tag);
        languages.iter().any(|code| code.eq_ignore_ascii_case(base))
    })
}

impl Prefs {
    pub fn load(get: &dyn Fn(&str) -> Option<String>) -> Self {
        // Stored like the extension's `preferredProviderList`: keys in order, "d_" = off;
        // sources it doesn't list are merged in next to their default neighbours.
        let mut order = Vec::new();
        for key in get("lyric_providers").unwrap_or_default().split(',') {
            let (key, on) = match key.strip_prefix("d_") {
                Some(key) => (key, false),
                None => (key, true),
            };
            if key == "simpmusic" {
                order.extend([
                    Provider::SimpMusicRichSynced,
                    Provider::SimpMusicSynced,
                    Provider::SimpMusicPlain,
                ].map(|provider| (provider, on)));
            } else if let Some(provider) = Provider::from_key(key) {
                order.push((provider, on));
            }
        }
        let new_words = !order.iter().any(|(p, _)| *p == Provider::LrclibWord);
        for (di, p) in Provider::ALL.iter().enumerate() {
            if order.iter().any(|(q, _)| q == p) {
                continue;
            }
            let at = if *p == Provider::OriginalRetimed {
                order.iter().position(|(q, _)| q.sync() == SyncKind::Unsynced).unwrap_or(order.len())
            } else if *p == Provider::YoutubeSynced {
                // After every other timed source, wherever those are.
                order.iter().rposition(|(q, _)| q.sync() != SyncKind::Unsynced).map_or(0, |i| i + 1)
            } else {
                Provider::ALL[..di]
                    .iter()
                    .rev()
                    .find_map(|prev| order.iter().position(|(q, _)| q == prev).map(|i| i + 1))
                    .or_else(|| Provider::ALL[di + 1..].iter().find_map(|next| order.iter().position(|(q, _)| q == next)))
                    .unwrap_or(order.len())
            };
            // Whoever moved YouTube Music's plain lyrics up wants its lyrics first: the timed
            // ones go in ahead of them.
            let at = match order.iter().position(|s| *s == (Provider::YoutubePlain, true)) {
                Some(plain) if *p == Provider::YoutubeSynced => at.min(plain),
                _ => at,
            };
            order.insert(at, (*p, !p.is_netease() && !p.is_simpmusic()));
        }
        // New to a saved order, LRCLib's word-timed lyrics go with its line-timed ones: ahead
        // of them when they were moved up, and off when they're off. Done last, so no other
        // new source is placed next to them up there.
        let at = |p| order.iter().position(|(q, _)| *q == p);
        if new_words && let (Some(words), Some(lines)) = (at(Provider::LrclibWord), at(Provider::LrclibSynced)) {
            let on = order[lines].1;
            order.remove(words);
            order.insert(if on { words.min(lines) } else { words }, (Provider::LrclibWord, on));
        }
        let num = |k: &str| get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let skipped = |key: &str| {
            let saved = get(key).unwrap_or_default();
            let codes: BTreeSet<_> = saved.split(',').collect();
            source_languages().map(|(base, _)| base).filter(|base| codes.contains(base)).collect()
        };
        Self {
            order,
            target: get("lyric_lang").filter(|l| !l.is_empty()).unwrap_or_else(|| "en".into()),
            fallback_target: get("lyric_fallback_lang").filter(|l| !l.is_empty()),
            skip_romanization: skipped("lyric_skip_romanization"),
            skip_translation: skipped("lyric_skip_languages"),
            global_offset: num("lyric_offset"),
            word_trim: num("lyric_trim_word"),
            line_trim: num("lyric_trim_line"),
            text_scale: get("lyric_scale").and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0).clamp(TEXT_SCALE.0, TEXT_SCALE.1),
            weight: get("lyric_weight").and_then(|v| Weight::from_key(&v)),
            deco_scale: super::shell::load_factor(get("lyric_deco_scale"), DECO_SCALE),
            // Kept when it isn't here (`look_here`): it may be on its way (`theme_restored`).
            look: get("lyric_look").map(|id| crate::preset::current_id(&id).to_owned()).filter(|id| crate::preset::valid_id(id)),
            song_offsets: get("lyric_song_offsets")
                .and_then(|s| serde_json::from_str::<HashMap<String, f32>>(&s).ok())
                .map(|m| m.into_iter().map(|(k, v)| (saved_offset_key(k), v)).collect())
                .unwrap_or_default(),
            pins: get("lyric_pins")
                .and_then(|s| serde_json::from_str::<HashMap<String, String>>(&s).ok())
                .map(|m| m.into_iter().filter_map(|(k, v)| Provider::from_pin_key(&v).map(|p| (k, p))).collect())
                .unwrap_or_default(),
        }
    }

    pub fn skips_translation(&self, language: Option<&str>) -> bool {
        excluded(&self.skip_translation, language)
    }

    pub fn skips_romanization(&self, language: Option<&str>) -> bool {
        excluded(&self.skip_romanization, language)
    }

    /// Translation language for lyrics in `language`: uses `fallback_target` when the source
    /// identifies the same base language as `target`, otherwise `target`.
    pub fn target_for(&self, language: Option<&str>) -> &str {
        if let (Some(fallback), Some(tag)) = (self.fallback_target.as_deref(), language)
            && base_language(tag).eq_ignore_ascii_case(base_language(&self.target))
            && !base_language(fallback).eq_ignore_ascii_case(base_language(&self.target))
        {
            return fallback;
        }
        &self.target
    }

    /// The other of the two languages, to try when the source omitted or misreported its
    /// language and the lyrics turn out to already be in `target_for(language)`. `None`
    /// without a fallback language picked.
    pub fn fallback_for(&self, language: Option<&str>) -> Option<&str> {
        let target = self.target_for(language);
        let fallback = self.fallback_target.as_deref().filter(|fb| !fb.is_empty())?;
        [fallback, self.target.as_str()].into_iter().find(|l| !base_language(l).eq_ignore_ascii_case(base_language(target)))
    }

    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        let order: Vec<String> = self.order.iter().map(|(p, on)| if *on { p.key().to_owned() } else { format!("d_{}", p.key()) }).collect();
        storage.set_string("lyric_providers", order.join(","));
        storage.set_string("lyric_lang", self.target.clone());
        storage.set_string("lyric_fallback_lang", self.fallback_target.clone().unwrap_or_default());
        storage.set_string("lyric_skip_romanization", self.skip_romanization.iter().copied().collect::<Vec<_>>().join(","));
        storage.set_string("lyric_skip_languages", self.skip_translation.iter().copied().collect::<Vec<_>>().join(","));
        storage.set_string("lyric_offset", format!("{:.1}", self.global_offset));
        storage.set_string("lyric_trim_word", format!("{:.1}", self.word_trim));
        storage.set_string("lyric_trim_line", format!("{:.1}", self.line_trim));
        storage.set_string("lyric_scale", format!("{:.2}", self.text_scale));
        storage.set_string("lyric_weight", self.weight.map_or("", Weight::key).to_owned());
        storage.set_string("lyric_deco_scale", format!("{:.2}", self.deco_scale));
        storage.set_string("lyric_look", self.look.clone().unwrap_or_default());
        // Sorted, so the same settings always save as the same text (a `HashMap`'s order
        // changes from run to run, which would rewrite the file with nothing changed).
        let offsets: BTreeMap<&String, &f32> = self.song_offsets.iter().collect();
        storage.set_string("lyric_song_offsets", serde_json::to_string(&offsets).unwrap_or_default());
        let pins: BTreeMap<&String, &str> = self.pins.iter().map(|(k, p)| (k, p.key())).collect();
        storage.set_string("lyric_pins", serde_json::to_string(&pins).unwrap_or_default());
    }

    /// The theme picked for the lyrics look, if one is and it's here.
    pub fn look_here(&self) -> Option<&'static Preset> {
        self.look.as_deref().and_then(crate::preset::find)
    }

    /// The lyrics look: the picked theme's, else `theme`'s own.
    pub fn style(&self, theme: &'static Preset) -> &'static LyricStyle {
        &self.look_here().unwrap_or(theme).lyrics
    }

    /// Sources that have lyrics for this song, in the listener's order (switched-off ones
    /// left out). This is what the source counter counts through.
    pub fn available(&self, set: &LyricsSet) -> Vec<Provider> {
        crate::lyrics::available(&self.order, set)
    }

    /// The source to show: the song's pick when it has lyrics, else the first in the
    /// listener's order that does (`orderByPin`, then fall through on failure).
    pub fn choose(&self, video_id: &str, set: &LyricsSet) -> Option<Provider> {
        crate::lyrics::choose(&self.order, &self.pins, video_id, set)
    }

    /// Pick a source for one song (`pinForPick`: the listener's own first choice needs no pin).
    pub fn pick(&mut self, video_id: &str, set: &LyricsSet, p: Provider) {
        if self.available(set).first() == Some(&p) {
            self.pins.remove(video_id);
        } else {
            self.pins.insert(video_id.to_owned(), p);
        }
        self.share();
    }

    /// Hand the source order, picks and per-song timing to the downloads, whose files'
    /// lyrics follow them. Only the song's own timing: the global offset and trims suit
    /// this setup's playback (Bluetooth delay and the like), not the lyrics themselves.
    pub fn share(&self) {
        crate::lyrics::set_netease_enabled(self.order.iter().any(|(p, on)| p.is_netease() && *on));
        crate::lyrics::set_simpmusic_enabled(self.order.iter().any(|(p, on)| p.is_simpmusic() && *on));
        crate::downloads::set_lyric_choice(self.order.clone(), self.pins.clone(), self.song_offsets.clone());
    }

    pub fn song_offset(&self, video_id: &str, source: Provider) -> f32 {
        self.song_offsets.get(&format!("{video_id}|{}", source.key())).copied().unwrap_or(0.0)
    }

    pub fn set_song_offset(&mut self, video_id: &str, source: Provider, v: f32) {
        let k = format!("{video_id}|{}", source.key());
        let v = (v * 10.0).round() / 10.0;
        if v == 0.0 {
            self.song_offsets.remove(&k);
        } else {
            self.song_offsets.insert(k, v);
        }
        self.share();
        crate::downloads::lyrics_retimed(video_id);
    }

    /// Seconds to take off the clock for this song and source, as the extension does
    /// (`globalLyricOffset + lyricOffset` and the per-sync-type trim).
    pub fn offset(&self, video_id: &str, source: Provider, richsync: bool) -> f64 {
        (self.global_offset + self.song_offset(video_id, source) + if richsync { self.word_trim } else { self.line_trim }) as f64
    }
}

fn base_language(tag: &str) -> &str {
    let base = tag.trim().split(['-', '_']).next().unwrap_or_default();
    match base {
        // YouTube uses the older code for Hebrew, and Google an older one for Filipino.
        b if b.eq_ignore_ascii_case("iw") => "he",
        b if b.eq_ignore_ascii_case("tl") => "fil",
        b => b,
    }
}

/// One choice per language, with a catalog code for its localized name.
pub fn source_languages() -> impl Iterator<Item = (&'static str, &'static str)> {
    let mut seen = BTreeSet::new();
    crate::locale::LANGUAGES.iter().filter_map(move |&(code, _, _)| {
        let base = base_language(code);
        seen.insert(base).then_some((base, code))
    })
}

/// `findBestLanguageMatch`: a translation shipped with the lyrics in the listener's language.
pub fn shipped_translation<'a>(l: &'a Line, target: &str) -> Option<&'a str> {
    l.translations
        .iter()
        .find(|(lang, _)| lang.eq_ignore_ascii_case(target))
        .or_else(|| l.translations.iter().find(|(lang, _)| base_language(lang).eq_ignore_ascii_case(base_language(target))))
        .map(|(_, t)| t.as_str())
}

/// The lyrics clock: the audio position smoothed so it never steps backwards while
/// playing (the output device takes audio in ~40 ms blocks, so the raw position jumps).
#[derive(Default)]
pub struct Clock {
    shown: f64,
    wall: f64,
    playing: bool,
}

impl Clock {
    /// `speed`: how much song goes by each second.
    pub fn tick(&mut self, pos: f64, playing: bool, now: f64, speed: f64) -> f64 {
        if !playing || !self.playing || self.wall == 0.0 {
            self.shown = pos;
        } else {
            let dt = (now - self.wall).max(0.0);
            let predicted = self.shown + dt * speed;
            let err = pos - predicted;
            if err.abs() > 0.25 {
                self.shown = pos;
            } else {
                // Ease toward the audio, never backwards.
                self.shown = (predicted + err * (dt * 6.0).min(1.0)).max(self.shown);
            }
        }
        self.wall = now;
        self.playing = playing;
        self.shown
    }
}

/// A song's timing for Musixmatch lyrics, set when they were a source, kept for the
/// lyrics its download saved.
fn saved_offset_key(k: String) -> String {
    match k.rsplit_once('|') {
        Some((song, "simpmusic")) => format!("{song}|{}", Provider::SimpMusicRichSynced.key()),
        Some((song, source)) if Provider::saved_key(source) => format!("{song}|{}", Provider::MusixmatchSaved.key()),
        _ => k,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings as eframe keeps them: strings by key.
    #[derive(Default)]
    struct Strings(HashMap<String, String>);

    impl eframe::Storage for Strings {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    #[test]
    fn romanization_exceptions_are_independent_of_translation() {
        let mut p = Prefs::load(&|k| (k == "lyric_skip_languages").then(|| "hi".into()));
        assert!(!p.skips_romanization(Some("hi")));
        p.skip_romanization.insert("bn");
        let mut storage = Strings::default();
        p.save(&mut storage);
        let back = Prefs::load(&|k| storage.0.get(k).cloned());
        for lang in ["bn", "BN-BD", "bn_IN"] {
            assert!(back.skips_romanization(Some(lang)));
            assert!(!back.skips_translation(Some(lang)));
        }
        assert!(back.skips_translation(Some("hi")));
        for lang in [None, Some("und"), Some("hi"), Some("bnn")] {
            assert!(!back.skips_romanization(lang));
        }
    }

    #[test]
    fn translation_exceptions_follow_the_source_language_and_survive_a_restart() {
        let mut p = Prefs::load(&|_| None);
        assert!(!p.skips_translation(Some("de")));
        p.skip_translation.extend(["ro", "de", "he", "zh", "fil"]);
        let mut storage = Strings::default();
        p.save(&mut storage);
        let back = Prefs::load(&|k| storage.0.get(k).cloned());
        assert_eq!(back.skip_translation, p.skip_translation);
        for lang in ["ro", "ro_MD", "DE-AT", "iw-IL", "zh-Hant-TW", "tl"] {
            assert!(back.skips_translation(Some(lang)), "{lang}");
        }
        for lang in [None, Some(""), Some("und"), Some("fr"), Some("rom")] {
            assert!(!back.skips_translation(lang));
        }
    }

    #[test]
    fn fallback_target_switches_only_when_lyrics_match_primary_and_survives_restart() {
        let mut p = Prefs::load(&|_| None);
        assert_eq!(p.fallback_target, None);
        p.target = "tr".into();
        assert_eq!(p.target_for(Some("tr")), "tr");

        p.fallback_target = Some("en".into());
        assert_eq!(p.target_for(Some("tr")), "en");
        // Tagged Turkish but found to be English already: Turkish after all.
        assert_eq!(p.fallback_for(Some("tr")), Some("tr"));
        assert_eq!(p.target_for(Some("TR-TR")), "en");
        assert_eq!(p.target_for(Some("en")), "tr");
        assert_eq!(p.fallback_for(Some("en")), Some("en"));
        assert_eq!(p.target_for(Some("ja")), "tr");
        assert_eq!(p.target_for(None), "tr");
        assert_eq!(p.fallback_for(None), Some("en"));

        let mut storage = Strings::default();
        p.save(&mut storage);
        let back = Prefs::load(&|k| storage.0.get(k).cloned());
        assert_eq!(back.fallback_target.as_deref(), Some("en"));
        assert_eq!(back.target_for(Some("tr")), "en");

        // Same base language between primary and fallback keeps the primary target.
        p.target = "en".into();
        p.fallback_target = Some("en-US".into());
        assert_eq!(p.target_for(Some("en-GB")), "en");

        // Older YouTube code for Hebrew matches `he`.
        p.target = "he".into();
        p.fallback_target = Some("en".into());
        assert_eq!(p.target_for(Some("iw-IL")), "en");

        // Clearing fallback saves and restores as None.
        p.fallback_target = None;
        p.save(&mut storage);
        let cleared = Prefs::load(&|k| storage.0.get(k).cloned());
        assert_eq!(cleared.fallback_target, None);
    }

    /// The same picks and offsets save as the same text, however they were put in, and
    /// load back as they were.
    #[test]
    fn unchanged_picks_and_offsets_save_the_same() {
        let saved = |order: &[&str]| {
            let mut p = Prefs::load(&|_| None);
            for (i, id) in order.iter().enumerate() {
                p.pins.insert((*id).to_owned(), Provider::ALL[i % Provider::ALL.len()]);
                p.song_offsets.insert(format!("{id}|x"), i as f32);
            }
            let mut s = Strings::default();
            p.save(&mut s);
            s
        };
        let ids = ["d", "a", "c", "b", "f", "e", "h", "g"];
        let a = saved(&ids);
        let b = saved(&ids);
        assert_eq!(a.0["lyric_pins"], b.0["lyric_pins"]);
        assert_eq!(a.0["lyric_song_offsets"], b.0["lyric_song_offsets"]);
        let back = Prefs::load(&|k| a.0.get(k).cloned());
        assert_eq!(back.pins.len(), ids.len());
        assert_eq!(back.song_offsets.len(), ids.len());
    }

    /// The lyrics look follows the theme until another theme's is picked. One that isn't
    /// here looks like the theme's, and is still the one picked when it's saved again.
    #[test]
    fn the_lyrics_look_is_the_themes_unless_another_is_picked() {
        let dir = std::env::temp_dir().join(format!("ytm-lyric-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let theme = crate::preset::get("classic");
        let other = crate::preset::install(&dir, r#"{"id": "test-lyric-look", "name": "Look", "lyrics": {"font_rem": [[0, 3]]}}"#).unwrap();
        let p = Prefs::load(&|_| None);
        assert!(p.look.is_none() && std::ptr::eq(p.style(theme), &theme.lyrics));
        let p = Prefs::load(&|k| (k == "lyric_look").then(|| "test-lyric-look".to_owned()));
        assert!(std::ptr::eq(p.style(theme), &other.lyrics));
        assert!(crate::preset::remove(&dir, "test-lyric-look"));
        assert!(p.look_here().is_none() && std::ptr::eq(p.style(theme), &theme.lyrics));
        // One the app came with once, and one it never heard of.
        for id in ["spicy-for-ytm", "gone"] {
            let p = Prefs::load(&|k| (k == "lyric_look").then(|| id.to_owned()));
            assert!(p.look_here().is_none() && std::ptr::eq(p.style(theme), &theme.lyrics));
            let mut saved = Strings::default();
            p.save(&mut saved);
            assert_eq!(saved.0["lyric_look"], id);
        }
        // None, as it's saved, and what can't be a theme's id.
        for none in ["", "../x"] {
            assert!(Prefs::load(&|k| (k == "lyric_look").then(|| none.to_owned())).look.is_none());
        }
        // The app's own theme, picked before the app was renamed.
        let p = Prefs::load(&|k| (k == "lyric_look").then(|| "ytm-rs".to_owned()));
        assert_eq!(p.look.as_deref(), Some("aeri"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Unsaved, or saved as anything unreadable, the weight and translation size are the theme's own.
    #[test]
    fn theme_overrides_default_to_the_theme() {
        let p = Prefs::load(&|_| None);
        assert!(p.weight.is_none() && p.deco_scale == 1.0);
        let get = |k: &str| match k {
            "lyric_weight" => Some("extra_bold".to_owned()),
            "lyric_deco_scale" => Some("1.40".to_owned()),
            _ => None,
        };
        let p = Prefs::load(&get);
        assert!(p.weight == Some(Weight::ExtraBold) && p.deco_scale == 1.4);
        let bad = |k: &str| (k != "lyric_providers").then(|| "NaN".to_owned());
        let p = Prefs::load(&bad);
        assert!(p.weight.is_none() && p.deco_scale == 1.0);
    }

    #[test]
    fn stored_order_merges_new_sources_and_keeps_disabled() {
        let get = |k: &str| (k == "lyric_providers").then(|| "lrclib-synced,d_bLyrics-richsynced".to_owned());
        let p = Prefs::load(&get);
        assert_eq!(p.order.len(), Provider::ALL.len());
        let i = |q: Provider| p.order.iter().position(|(x, _)| *x == q).unwrap();
        assert!(i(Provider::LrclibSynced) < i(Provider::BLyricsRich));
        assert!(!p.order[i(Provider::BLyricsRich)].1);
    }

    #[test]
    fn dropped_sources_in_a_stored_order_and_picks_go() {
        // Saved while Musixmatch was a source: it leaves the order, the rest keep theirs. A
        // pick of it holds, for the lyrics a download kept from there.
        let get = |k: &str| match k {
            "lyric_providers" => Some("musixmatch-richsync,lrclib-synced,d_musixmatch-synced,d_bLyrics-richsynced".to_owned()),
            "lyric_pins" => Some(r#"{"a":"musixmatch-synced","b":"lrclib-synced"}"#.to_owned()),
            "lyric_song_offsets" => Some(r#"{"v|simpmusic":1.5}"#.to_owned()),
            _ => None,
        };
        let p = Prefs::load(&get);
        assert_eq!(p.order.len(), Provider::ALL.len());
        assert_eq!(p.order[..2], [(Provider::LrclibWord, true), (Provider::LrclibSynced, true)]);
        assert!(p.order.contains(&(Provider::BLyricsRich, false)));
        assert_eq!(p.pins, HashMap::from([("a".to_owned(), Provider::MusixmatchSaved), ("b".to_owned(), Provider::LrclibSynced)]));
        assert_eq!(p.song_offset("v", Provider::SimpMusicRichSynced), 1.5);
    }

    #[test]
    fn netease_starts_off_whether_or_not_an_order_was_saved() {
        let saved = |k: &str| (k == "lyric_providers").then(|| "lrclib-synced,legato-synced,lrclib-plain".to_owned());
        for p in [Prefs::load(&|_| None), Prefs::load(&saved)] {
            assert!(p.order.iter().filter(|(x, _)| x.is_netease()).count() == 3);
            assert!(p.order.iter().all(|(provider, enabled)| {
                if provider.is_netease() || provider.is_simpmusic() {
                    !*enabled
                } else {
                    *enabled
                }
            }));
        }
    }

    #[test]
    fn simpmusic_variants_start_off_and_legacy_order_migrates() {
        let default = Prefs::load(&|_| None);
        for provider in [
            Provider::SimpMusicRichSynced,
            Provider::SimpMusicSynced,
            Provider::SimpMusicPlain,
        ] {
            assert!(default.order.contains(&(provider, false)));
        }
        let saved = |k: &str| match k {
            "lyric_providers" => Some("unknown-provider,lrclib-synced,simpmusic,d_bLyrics-richsynced".to_owned()),
            "lyric_pins" => Some(r#"{"v":"simpmusic"}"#.to_owned()),
            _ => None,
        };
        let migrated = Prefs::load(&saved);
        assert_eq!(migrated.order.len(), Provider::ALL.len());
        let simpmusic = [
            Provider::SimpMusicRichSynced,
            Provider::SimpMusicSynced,
            Provider::SimpMusicPlain,
        ];
        let positions: Vec<_> = simpmusic.iter().map(|provider| {
            migrated.order.iter().position(|(stored, _)| stored == provider).unwrap()
        }).collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(simpmusic.iter().all(|provider| migrated.order[positions[0]..=positions[2]].contains(&(*provider, true))));
        assert!(!migrated.order.iter().find(|(provider, _)| *provider == Provider::BLyricsRich).unwrap().1);
        assert_eq!(migrated.pins.get("v"), Some(&Provider::SimpMusicRichSynced));
        assert_eq!(Provider::from_pin_key("simpmusic"), Some(Provider::SimpMusicRichSynced));

        let disabled = |k: &str| (k == "lyric_providers").then(|| "d_simpmusic,lrclib-synced".to_owned());
        let disabled = Prefs::load(&disabled);
        assert!(simpmusic.iter().all(|provider| !disabled.order.iter().find(|(stored, _)| stored == provider).unwrap().1));
    }

    #[test]
    fn each_simpmusic_setting_controls_the_shared_fetch() {
        for enabled in [
            Provider::SimpMusicRichSynced,
            Provider::SimpMusicSynced,
            Provider::SimpMusicPlain,
        ] {
            let mut prefs = Prefs::load(&|_| None);
            prefs.order.iter_mut().find(|(provider, _)| *provider == enabled).unwrap().1 = true;
            prefs.share();
            assert!(crate::lyrics::simpmusic_enabled());
            prefs.order.iter_mut().find(|(provider, _)| *provider == enabled).unwrap().1 = false;
            prefs.share();
            assert!(!crate::lyrics::simpmusic_enabled());
        }
    }

    #[test]
    fn retimed_original_is_enabled_between_synced_and_plain_sources() {
        let get = |k: &str| (k == "lyric_providers").then(|| "musixmatch-synced,lrclib-synced,d_yt-lyrics,unison-plain".to_owned());
        for p in [Prefs::load(&|_| None), Prefs::load(&get)] {
            let i = p.order.iter().position(|(q, _)| *q == Provider::OriginalRetimed).unwrap();
            assert!(p.order[i].1);
            assert!(p.order[..i].iter().all(|(q, _)| q.sync() != SyncKind::Unsynced));
            // YouTube Music's times come next: for a speed edit they can be the original's.
            assert_eq!(p.order[i + 1], (Provider::YoutubeSynced, true));
            assert!(p.order[i + 2..].iter().all(|(q, _)| q.sync() == SyncKind::Unsynced));
        }
        let get = |k: &str| (k == "lyric_providers").then(|| "d_original-retimed".to_owned());
        assert!(Prefs::load(&get).order.contains(&(Provider::OriginalRetimed, false)));
    }

    #[test]
    fn youtube_music_moved_up_takes_its_timed_lyrics_along() {
        let s = set(&[Provider::BLyricsRich, Provider::YoutubeSynced, Provider::YoutubePlain]);
        let shown = |order: &str| Prefs::load(&|k: &str| (k == "lyric_providers").then(|| order.to_owned())).choose("v", &s);
        assert_eq!(shown("yt-lyrics,bLyrics-richsynced,lrclib-synced"), Some(Provider::YoutubeSynced));
        // Never moved, or moved but switched off: they go in after the other synced sources.
        assert_eq!(shown("bLyrics-richsynced,lrclib-synced,yt-lyrics"), Some(Provider::BLyricsRich));
        assert_eq!(shown("d_yt-lyrics,bLyrics-richsynced,lrclib-synced"), Some(Provider::BLyricsRich));
    }

    #[test]
    fn lrclib_moved_up_or_switched_off_takes_its_word_timed_lyrics_along() {
        let s = set(&[Provider::BLyricsRich, Provider::LrclibWord, Provider::LrclibSynced, Provider::LegatoSynced]);
        let shown = |order: &str| Prefs::load(&|k: &str| (k == "lyric_providers").then(|| order.to_owned())).choose("v", &s);
        assert_eq!(shown("lrclib-synced,bLyrics-richsynced"), Some(Provider::LrclibWord));
        assert_eq!(shown("bLyrics-richsynced,lrclib-synced"), Some(Provider::BLyricsRich));
        // Ahead of what's timed by the line, wherever it was.
        assert_eq!(shown("d_bLyrics-richsynced,netease-wordsynced,legato-synced,lrclib-synced"), Some(Provider::LrclibWord));
        assert_eq!(shown("d_bLyrics-richsynced,d_lrclib-synced,legato-synced"), Some(Provider::LegatoSynced));
        // Once saved, it stays where the listener has it.
        assert_eq!(shown("lrclib-synced,lrclib-wordsynced"), Some(Provider::LrclibSynced));
    }

    fn set(of: &[Provider]) -> LyricsSet {
        use crate::lyrics::{Lyrics, Sync};
        let line = Line { start: 1000, dur: 1000, text: "la".into(), ..Default::default() };
        LyricsSet { sources: of.iter().map(|p| Lyrics { lines: vec![line.clone()], sync: Sync::Line, provider: *p, language: None, songwriters: vec![], unison: None }).collect(), ..Default::default() }
    }

    #[test]
    fn falls_back_through_the_order() {
        let p = Prefs::load(&|_| None);
        // The best source failed: the next one in order shows.
        let s = set(&[Provider::PortatoRich, Provider::LrclibSynced]);
        assert_eq!(p.choose("v", &s), Some(Provider::PortatoRich));
        // A source switched off is skipped.
        let mut p2 = Prefs::load(&|_| None);
        p2.order.iter_mut().find(|(x, _)| *x == Provider::PortatoRich).unwrap().1 = false;
        assert_eq!(p2.choose("v", &s), Some(Provider::LrclibSynced));
        // Lyrics with nothing sung don't count.
        let mut s2 = set(&[Provider::BLyricsRich, Provider::LrclibSynced]);
        s2.sources[0].lines[0].instrumental = true;
        assert_eq!(p.choose("v", &s2), Some(Provider::LrclibSynced));
        assert_eq!(p.choose("v", &LyricsSet::default()), None);
    }

    #[test]
    fn a_pick_wins_while_it_has_lyrics() {
        let mut p = Prefs::load(&|_| None);
        let s = set(&[Provider::BLyricsRich, Provider::LrclibSynced, Provider::LegatoSynced]);
        p.pick("v", &s, Provider::LegatoSynced);
        assert_eq!(p.choose("v", &s), Some(Provider::LegatoSynced));
        // Picking the first choice again needs no pin.
        p.pick("v", &s, Provider::BLyricsRich);
        assert!(p.pins.is_empty());
        // A pick whose lyrics failed this time falls back.
        p.pick("v", &s, Provider::LegatoSynced);
        let without = set(&[Provider::BLyricsRich, Provider::LrclibSynced]);
        assert_eq!(p.choose("v", &without), Some(Provider::BLyricsRich));
    }

    #[test]
    fn counter_counts_the_shown_source() {
        let mut p = Prefs::load(&|_| None);
        let s = set(&[Provider::BLyricsRich, Provider::PortatoRich, Provider::LrclibSynced]);
        let at = |p: &Prefs| {
            let a = p.available(&s);
            (a.iter().position(|x| Some(*x) == p.choose("v", &s)).unwrap() + 1, a.len())
        };
        assert_eq!(at(&p), (1, 3));
        p.pick("v", &s, Provider::PortatoRich);
        assert_eq!(at(&p), (2, 3));
        p.pick("v", &s, Provider::LrclibSynced);
        assert_eq!(at(&p), (3, 3));
    }

    #[test]
    fn clock_never_steps_back_while_playing() {
        let mut c = Clock::default();
        let a = c.tick(10.0, true, 100.0, 1.0);
        let b = c.tick(10.0, true, 100.016, 1.0);
        let d = c.tick(9.99, true, 100.032, 1.0);
        assert!(b >= a && d >= b);
        // A seek snaps.
        assert_eq!(c.tick(50.0, true, 100.05, 1.0), 50.0);
    }

    #[test]
    fn a_musixmatch_timing_moves_to_the_saved_lyrics() {
        assert_eq!(saved_offset_key("v|musixmatch-richsync".into()), "v|musixmatch-saved");
        assert_eq!(saved_offset_key("v|musixmatch-synced".into()), "v|musixmatch-saved");
        assert_eq!(saved_offset_key("v|lrclib-synced".into()), "v|lrclib-synced");
    }

    #[test]
    fn clock_keeps_up_when_sped_up() {
        let mut c = Clock::default();
        let dt = 1.0 / 60.0;
        let mut shown = 0.0;
        for i in 0..600 {
            let t = i as f64 * dt;
            shown = c.tick(10.0 + t * 2.0, true, 100.0 + t, 2.0);
        }
        let pos = 10.0 + 599.0 * dt * 2.0;
        assert!((pos - shown).abs() < 0.005, "{}", pos - shown);
    }
}
