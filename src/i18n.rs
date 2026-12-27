//! The app's own text in the listener's language. English (`locales/en-US`) is the
//! source; each other language is a folder of the same files beside it, built into the
//! app. A message a language hasn't translated yet shows in English. The language is
//! picked once, at start (the interface isn't laid out again for it), so a change in
//! Settings applies from the next start.
//!
//! `tr!("id")` is a message; `tr!("id", count = n, name = s)` one with variables, for
//! the language to place and to pick its plural by.
//!
//! What YouTube Music sends (titles, names, its shelves) isn't the app's own, and stays
//! as it comes.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use fluent_templates::fluent_bundle::concurrent::FluentBundle;
use fluent_templates::fluent_bundle::{FluentArgs, FluentResource, FluentValue};

/// Every language's percent translated, and its files as written (see build.rs).
static FILES: &[(&str, u32, &[&str])] = include!(concat!(env!("OUT_DIR"), "/locales.rs"));

/// `lang`'s messages, read the first time they're asked for. A run reads only its own
/// language and English: each language read keeps over a megabyte.
fn bundle(lang: &str) -> Option<&'static FluentBundle<FluentResource>> {
    static BUNDLES: [OnceLock<FluentBundle<FluentResource>>; FILES.len()] = [const { OnceLock::new() }; FILES.len()];
    let i = FILES.iter().position(|(l, ..)| *l == lang)?;
    Some(BUNDLES[i].get_or_init(|| {
        let mut bundle = FluentBundle::new_concurrent(vec![lang.parse().unwrap_or_default()]);
        // The marks Fluent puts around a variable keep it in order in right-to-left text,
        // which the interface's text already lays out by itself; drawn, they'd show as boxes.
        bundle.set_use_isolating(false);
        if lang == "ro-RO" {
            // intl_pluralrules 7 checks only 2..=19, missing counts like 101 and 112.
            // Romanian uses the last two digits for integer counts other than 0 and 1.
            bundle.add_function("RO_PLURAL", |args, _| {
                let [FluentValue::Number(n)] = args else { return FluentValue::Error };
                match n.value as u64 {
                    1 => "one",
                    n if n == 0 || (1..=19).contains(&(n % 100)) => "few",
                    _ => "other",
                }.into()
            }).unwrap();
        }
        for src in FILES[i].2 {
            // A test checks every file reads cleanly; a mistake still keeps the messages around it.
            let resource = FluentResource::try_new((*src).to_owned()).unwrap_or_else(|(resource, _)| resource);
            let _ = bundle.add_resource(resource);
        }
        bundle
    }))
}

/// The message `id` in `lang`, else in English.
fn lookup(lang: &str, id: &str, args: Option<&FluentArgs>) -> String {
    [lang, "en-US"].into_iter().filter_map(bundle).find_map(|bundle| {
        let pattern = bundle.get_message(id)?.value()?;
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, args, &mut errors);
        errors.is_empty().then(|| text.into_owned())
    }).unwrap_or_else(|| format!("Unknown localization key: {id:?}"))
}

pub struct Language {
    pub locale: &'static str,
    pub lyrics: &'static str,
}

const fn language(locale: &'static str, lyrics: &'static str) -> Language {
    Language { locale, lyrics }
}

/// Both settings pickers use this order. Lyrics keep the codes expected by the
/// translation providers and stored in existing preferences.
pub const LANGUAGES: &[Language] = &[
    language("en-US", "en"),
    language("es-ES", "es"),
    language("de-DE", "de"),
    language("ja-JP", "ja"),
    language("fr-FR", "fr"),
    language("pt-BR", "pt"),
    language("pt-PT", "pt-PT"),
    language("ru-RU", "ru"),
    language("it-IT", "it"),
    language("nl-NL", "nl"),
    language("pl-PL", "pl"),
    language("ro-RO", "ro"),
    language("uk-UA", "uk"),
    language("tr-TR", "tr"),
    language("ar", "ar"),
    language("he-IL", "he"),
    language("hi-IN", "hi"),
    language("id-ID", "id"),
    language("vi-VN", "vi"),
    language("th-TH", "th"),
    language("ko-KR", "ko"),
    language("zh-CN", "zh-CN"),
    language("zh-TW", "zh-TW"),
];

/// Dev hook: YTM_PSEUDO_LOCALE=1 shows every message accented, bracketed and a good deal
/// longer, the way a translation can be. Text still plain is text not yet translatable;
/// text cut off has too little room.
const PSEUDO: &str = "YTM_PSEUDO_LOCALE";

struct Active {
    lang: &'static str,
    pseudo: bool,
}

static ACTIVE: OnceLock<Active> = OnceLock::new();

/// Picks this run's language: the one picked in Settings if it's offered, else the
/// system's nearest, else English. Only the first call counts.
pub fn init(picked: Option<&str>) {
    let lang = resolve(picked);
    log::info!("language: {lang}");
    let _ = ACTIVE.set(Active { lang, pseudo: std::env::var_os(PSEUDO).is_some() });
}

/// The language a start with `picked` shows (see [`init`]).
pub fn resolve(picked: Option<&str>) -> &'static str {
    choose(picked, &sys_locale::get_locales().collect::<Vec<_>>())
}

fn active() -> &'static Active {
    ACTIVE.get_or_init(|| Active { lang: "en-US", pseudo: false })
}

/// The language this run shows (one of [`LANGUAGES`]).
pub fn current() -> String {
    active().lang.to_owned()
}

/// Whether this run's language reads right to left: its sentences do, even one that
/// starts with a Latin name ("YouTube Premium …").
pub fn rtl() -> bool {
    matches!(primary(), "ar" | "fa" | "he" | "ur" | "ps" | "sd" | "ug" | "ckb" | "dv" | "yi")
}

/// The app's own `text` in capitals, as this run's language writes them. Not for text that
/// isn't the app's, such as an artist's name: "Linkin Park" has no dotted capitals in Turkish.
pub fn upper(text: &str) -> String {
    upper_in(primary(), text)
}

fn upper_in(language: &str, text: &str) -> String {
    // Turkish has two letters: i is İ in capitals, and I is the capital of ı.
    if language != "tr" {
        return text.to_uppercase();
    }
    // The services' names in it aren't Turkish.
    for name in ["Spotify", "YouTube Music"] {
        if let Some((before, after)) = text.split_once(name) {
            return format!("{}{}{}", upper_in(language, before), name.to_uppercase(), upper_in(language, after));
        }
    }
    text.replace('i', "İ").to_uppercase()
}

/// `n`, written with a decimal point ("1.5", "1.2M"), with this run's language's decimal
/// mark: "1,5" in German. Fluent prints numbers with a point whatever the language.
pub fn decimal(n: &str) -> String {
    decimal_in(primary(), n)
}

/// How `locale` shortens a large count: each unit's size and what's written after the
/// number, smallest first (CLDR's short forms). Below the first unit a count is written
/// in full. English's K, M and B mean other sizes elsewhere: "M" is a billion in
/// Indonesian, "B" a thousand in Turkish (#845).
fn count_units(locale: &str) -> &'static [(f64, &'static str)] {
    match locale {
        "zh-TW" => return &[(1e4, "萬"), (1e8, "億"), (1e12, "兆")],
        "pt-PT" => return &[(1e3, " mil"), (1e6, " M"), (1e9, " mM")],
        _ => {}
    }
    match locale.split('-').next().unwrap_or_default() {
        "ar" => &[(1e3, " ألف"), (1e6, " مليون"), (1e9, " مليار")],
        "de" => &[(1e3, " Tsd."), (1e6, " Mio."), (1e9, " Mrd.")],
        "es" => &[(1e3, " mil"), (1e6, " M"), (1e9, " mil M")],
        "fr" => &[(1e3, " k"), (1e6, " M"), (1e9, " Md")],
        "hi" => &[(1e3, " हज़ार"), (1e5, " लाख"), (1e7, " क॰"), (1e9, " अ॰")],
        "id" => &[(1e3, " rb"), (1e6, " jt"), (1e9, " M")],
        "it" => &[(1e6, " Mln"), (1e9, " Mrd")],
        "ja" => &[(1e4, "万"), (1e8, "億"), (1e12, "兆")],
        "ko" => &[(1e3, "천"), (1e4, "만"), (1e8, "억"), (1e12, "조")],
        "nl" => &[(1e3, "K"), (1e6, " mln."), (1e9, " mld.")],
        "pl" => &[(1e3, " tys."), (1e6, " mln"), (1e9, " mld")],
        "pt" => &[(1e3, " mil"), (1e6, " mi"), (1e9, " bi")],
        "ro" => &[(1e3, " K"), (1e6, " mil."), (1e9, " mld.")],
        "ru" => &[(1e3, " тыс."), (1e6, " млн"), (1e9, " млрд")],
        "tr" => &[(1e3, " B"), (1e6, " Mn"), (1e9, " Mr")],
        "uk" => &[(1e3, " тис."), (1e6, " млн"), (1e9, " млрд")],
        "vi" => &[(1e3, " N"), (1e6, " Tr"), (1e9, " T")],
        "zh" => &[(1e4, "万"), (1e8, "亿")],
        // English, and the languages that write it the same way (Hebrew, Thai).
        _ => &[(1e3, "K"), (1e6, "M"), (1e9, "B")],
    }
}

/// `n` shortened as this run's language writes it: "1.3K", "1,3 Mio.", "55 jt", "37億".
pub fn count(n: u64) -> String {
    count_in(active().lang, n)
}

fn count_in(locale: &str, n: u64) -> String {
    let language = locale.split('-').next().unwrap_or_default();
    let units = count_units(locale);
    // The largest unit it reaches; none, and it's written in full.
    let Some(mut at) = units.iter().rposition(|u| n as f64 >= u.0) else {
        return full_in(language, n);
    };
    let rounded = |at: usize| {
        let v = n as f64 / units[at].0;
        // "6M", not "6.0M"; three significant figures and up need no decimal.
        if v >= 99.95 { format!("{v:.0}") } else { format!("{v:.1}") }
    };
    let mut s = rounded(at);
    // The unit the number rounds into: 999,950 is "1M", not "1000K".
    if at + 1 < units.len() && s.parse::<f64>().is_ok_and(|v| v * units[at].0 >= units[at + 1].0) {
        at += 1;
        s = rounded(at);
    }
    format!("{}{}", decimal_in(language, s.strip_suffix(".0").unwrap_or(&s)), units[at].1)
}

/// `n` written in full as this run's language does: "2,764", "2.764".
pub fn grouped(n: u64) -> String {
    full_in(primary(), n)
}

/// `n` written in full, its thousands grouped as `language` does: "6,950,622", "6.950.622"
/// in German.
fn full_in(language: &str, n: u64) -> String {
    // "12.345" in Italian, "9,999" in Japanese.
    let digits = n.to_string();
    let mark = if decimal_in(language, ".") == "," { '.' } else { ',' };
    let mut s = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            s.push(mark);
        }
        s.push(c);
    }
    s
}

/// This run's language without its region: "de" for "de-DE".
fn primary() -> &'static str {
    active().lang.split('-').next().unwrap_or_default()
}

fn decimal_in(language: &str, n: &str) -> String {
    // The languages offered that write a decimal comma (CLDR); Arabic here uses Western digits and a point.
    if matches!(language, "de" | "es" | "fr" | "id" | "it" | "nl" | "pl" | "pt" | "ro" | "ru" | "tr" | "uk" | "vi") { n.replace('.', ",") } else { n.to_owned() }
}

/// Of [`LANGUAGES`]: `picked`, else the first of the system's languages offered (its
/// region's own if there is one, else the same language's), else English.
fn choose(picked: Option<&str>, system: &[String]) -> &'static str {
    let locales = || LANGUAGES.iter().map(|lang| lang.locale);
    let offered = |tag: &str| locales().find(|l| l.eq_ignore_ascii_case(tag));
    if let Some(l) = picked.and_then(offered) {
        return l;
    }
    let base = |tag: &str| tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    for want in system {
        // Some systems say pt_BR, or add an encoding (en_US.UTF-8).
        let want = want.split('.').next().unwrap_or_default().replace('_', "-");
        if let Some(l) = offered(&want) {
            return l;
        }
        let primary = base(&want);
        if primary == "zh" {
            // A script subtag takes priority. Without one, Hong Kong and Macau use
            // the same Traditional Chinese catalog as Taiwan.
            let second = want.split('-').nth(1).unwrap_or_default().to_ascii_lowercase();
            return match second.as_str() {
                "hant" | "tw" | "hk" | "mo" => "zh-TW",
                _ => "zh-CN",
            };
        }
        if let Some(l) = locales().find(|l| base(l) == primary) {
            return l;
        }
    }
    "en-US"
}

/// A language's own name for itself, for the picker. Found by its line in the files, so
/// listing every language doesn't read them all.
pub fn name(lang: &str) -> String {
    let files = FILES.iter().find(|(l, ..)| *l == lang).map_or(&[][..], |(.., files)| *files);
    files.iter().flat_map(|src| src.lines()).find_map(|line| line.strip_prefix("language-name ="))
        .map_or_else(|| lookup("en-US", "language-name", None), |name| name.trim().to_owned())
}

/// How much of the app `lang` has in its own words, in percent; the rest shows in English.
pub fn translated(lang: &str) -> u32 {
    FILES.iter().find(|(l, ..)| *l == lang).map_or(0, |(_, percent, _)| *percent)
}

/// The same name in the lyrics picker and the player's translation tooltip.
pub fn lyrics_name(code: &str) -> Cow<'_, str> {
    LANGUAGES.iter().find(|lang| lang.lyrics == code)
        .map_or(Cow::Borrowed(code), |lang| Cow::Owned(name(lang.locale)))
}

/// Names in the Song info pickers, in the interface language.
pub fn content_language_name(code: &str) -> String {
    shown(lookup(active().lang, &format!("content-language-{}", code.to_ascii_lowercase()), None))
}

pub fn country_name(code: &str) -> String {
    shown(lookup(active().lang, &format!("content-country-{}", code.to_ascii_lowercase()), None))
}

/// The message `id`. Each is looked up once a run and kept, so it's cheap every frame.
pub fn text(id: &'static str) -> &'static str {
    static KEPT: Mutex<Option<HashMap<&'static str, &'static str>>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some(t) = kept.get(id) {
        return t;
    }
    let t: &'static str = Box::leak(shown(lookup(active().lang, id, None)).into_boxed_str());
    kept.insert(id, t);
    t
}

/// The message `id` with its variables filled in.
pub fn format(id: &'static str, args: &[(&'static str, FluentValue<'_>)]) -> String {
    let args: FluentArgs = args.iter().map(|(k, v)| (*k, v.clone())).collect();
    shown(lookup(active().lang, id, Some(&args)))
}

/// For `tr!`: a variable's value.
pub fn arg<'a>(v: impl Into<FluentValue<'a>>) -> FluentValue<'a> {
    v.into()
}

fn shown(t: String) -> String {
    if active().pseudo { pseudo(&t) } else { t }
}

/// "Keep on top" as "[Ķééƥ ŏñ ţŏƥ ~~~~]": a translation is often this much longer.
fn pseudo(t: &str) -> String {
    const FROM: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const TO: &str = "ȧƀçđéƒĝĥîĵķĺɱñŏƥǫŕšţûṽŵẋýžÅƁÇĐÉƑĜĤÎĴĶĹṀÑÖƤǪŔŠŢÛṼŴẊÝŽ";
    let body: String = t.chars().map(|c| FROM.find(c).and_then(|i| TO.chars().nth(i)).unwrap_or(c)).collect();
    let pad = "~".repeat((t.chars().count() * 2 / 5).max(1));
    format!("[{body} {pad}]")
}

/// A message, by id: see the module's notes.
#[macro_export]
macro_rules! tr {
    ($id:literal) => {
        $crate::i18n::text($id)
    };
    ($id:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::format($id, &[$((stringify!($name), $crate::i18n::arg($value))),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every id in `src` that `tr!` asks for, with where.
    fn used_ids() -> Vec<(String, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                    let src = std::fs::read_to_string(&p).unwrap();
                    for (i, _) in src.match_indices("tr!(\"") {
                        // Not include_str!( and the like.
                        if src[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                            continue;
                        }
                        let rest = &src[i + 5..];
                        let id = &rest[..rest.find('"').unwrap()];
                        out.push((id.to_owned(), p.display().to_string()));
                    }
                }
            }
        }
        let mut out = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
        // The Song info pickers construct their IDs from the offered service codes.
        out.extend(crate::locale::LANGUAGES.iter().map(|l| (format!("content-language-{}", l.0.to_ascii_lowercase()), "src/locale.rs".to_owned())));
        out.extend(crate::locale::COUNTRIES.iter().map(|c| (format!("content-country-{}", c.0.to_ascii_lowercase()), "src/locale.rs".to_owned())));
        out
    }

    /// The ids a language's files define.
    fn defined_ids(lang: &str) -> Vec<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("locales").join(lang);
        let mut ids = Vec::new();
        for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
            let src = std::fs::read_to_string(e.path()).unwrap();
            // A message starts a line with its id; its value's other lines are indented.
            for line in src.lines() {
                if let Some((id, _)) = line.split_once(" =")
                    && line.starts_with(|c: char| c.is_ascii_alphabetic())
                {
                    ids.push(id.trim().to_owned());
                }
            }
        }
        ids
    }

    #[test]
    fn every_id_used_is_in_english_and_every_english_id_is_used() {
        let used = used_ids();
        let english = defined_ids("en-US");
        let missing: Vec<_> = used.iter().filter(|(id, _)| !english.contains(id)).collect();
        assert!(missing.is_empty(), "not in locales/en-US: {missing:?}");
        let unused: Vec<_> = english.iter().filter(|id| *id != "language-name" && !used.iter().any(|(u, _)| u == *id)).collect();
        assert!(unused.is_empty(), "in locales/en-US but not used: {unused:?}");
        let mut seen = std::collections::HashSet::new();
        let twice: Vec<_> = english.iter().filter(|id| !seen.insert(*id)).collect();
        assert!(twice.is_empty(), "defined twice in locales/en-US: {twice:?}");
    }

    #[test]
    fn every_languages_files_read_as_written() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
        for lang in std::fs::read_dir(&root).unwrap().flatten() {
            for file in std::fs::read_dir(lang.path()).unwrap().flatten() {
                let src = std::fs::read_to_string(file.path()).unwrap();
                if let Err((_, errors)) = fluent_templates::fluent_bundle::FluentResource::try_new(src) {
                    panic!("{}: {errors:?}", file.path().display());
                }
            }
        }
        // And loaded: a message with no variables, in English.
        assert_eq!(lookup("en-US", "settings-language", None), "Language");
    }

    #[test]
    fn offered_languages_have_unique_codes_and_names() {
        use std::collections::HashSet;

        let english = defined_ids("en-US").into_iter().collect::<HashSet<_>>();
        let mut locales = HashSet::new();
        let mut lyrics = HashSet::new();
        let mut names = HashSet::new();
        for language in LANGUAGES {
            let lang = language.locale;
            assert!(locales.insert(lang), "duplicate locale {lang}");
            assert!(lyrics.insert(language.lyrics), "duplicate lyrics code {}", language.lyrics);
            let ids = defined_ids(lang);
            let distinct = ids.iter().cloned().collect::<HashSet<_>>();
            assert_eq!(ids.len(), distinct.len(), "{lang} has duplicate messages");
            let extra: Vec<_> = distinct.difference(&english).collect();
            // A contributor can land a partial catalog. Missing messages fall back to English.
            assert!(extra.is_empty(), "{lang}: unknown messages {extra:?}");
            // The picker's quick read of the name matches Fluent's.
            let bundle = bundle(lang).unwrap();
            let pattern = bundle.get_message("language-name").and_then(|m| m.value()).unwrap_or_else(|| panic!("{lang}: no language-name"));
            let label = bundle.format_pattern(pattern, None, &mut Vec::new()).into_owned();
            assert!(!label.is_empty(), "{lang} has an empty picker label");
            assert_eq!(name(lang), label);
            assert_eq!(lyrics_name(language.lyrics), label);
            assert!(names.insert(label), "{lang} has a duplicate picker label");
            assert_eq!(choose(Some(lang), &[]), lang);
        }
    }

    /// build.rs counts the messages by itself.
    #[test]
    fn percent_translated_is_of_the_english_messages() {
        let english = defined_ids("en-US");
        assert_eq!(translated("en-US"), 100);
        for Language { locale, .. } in LANGUAGES {
            let ids = defined_ids(locale);
            let have = english.iter().filter(|id| ids.contains(id)).count();
            assert_eq!(translated(locale) as usize, have * 100 / english.len(), "{locale}");
        }
    }

    #[test]
    fn the_language_is_the_picked_one_else_the_systems_else_english() {
        let sys = |s: &[&str]| s.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(choose(Some("en-US"), &sys(&["fr-FR"])), "en-US");
        assert_eq!(choose(Some("uk-UA"), &sys(&["pl-PL"])), "uk-UA");
        assert_eq!(choose(Some("xx-XX"), &sys(&["fr_CA.UTF-8"])), "fr-FR");
        assert_eq!(choose(None, &sys(&["sv-SE", "nl-BE", "en-US"])), "nl-NL");
        assert_eq!(choose(None, &sys(&["pt-PT"])), "pt-PT");
        assert_eq!(choose(None, &sys(&["ro_MD.UTF-8"])), "ro-RO");
        assert_eq!(choose(None, &sys(&["pt"])), "pt-BR");
        assert_eq!(choose(None, &sys(&["sv-SE"])), "en-US");
        assert_eq!(choose(None, &sys(&["id"])), "id-ID");
        assert_eq!(choose(None, &sys(&["ar-EG"])), "ar");
        assert_eq!(choose(None, &sys(&["zh-Hant-HK"])), "zh-TW");
        assert_eq!(choose(None, &sys(&["zh_HK.UTF-8"])), "zh-TW");
        assert_eq!(choose(None, &sys(&["zh-Hans-SG"])), "zh-CN");
        assert_eq!(choose(Some("zh-CN"), &sys(&["zh-TW"])), "zh-CN");
    }

    #[test]
    fn variables_and_plurals_fill_in() {
        assert_eq!(format("likes-removed", &[("count", arg(1))]), "Removed 1 like");
        assert_eq!(format("likes-removed", &[("count", arg(3))]), "Removed 3 likes");

        for (count, expected) in [
            (1, "Cofnięto 1 polubienie"),
            (2, "Cofnięto 2 polubienia"),
            (5, "Cofnięto 5 polubień"),
        ] {
            let args = FluentArgs::from_iter([("count", arg(count))]);
            assert_eq!(lookup("pl-PL", "likes-removed", Some(&args)), expected);
        }

        for (count, expected) in [
            (0, "0 piese adăugate"), (1, "1 piesă adăugată"), (2, "2 piese adăugate"), (20, "20 de piese adăugate"),
            (100, "100 de piese adăugate"), (101, "101 piese adăugate"), (119, "119 piese adăugate"), (120, "120 de piese adăugate"),
        ] {
            let args = FluentArgs::from_iter([("count", arg(count))]);
            assert_eq!(lookup("ro-RO", "sync-added", Some(&args)), expected);
        }
    }

    /// What's said once the downloads have moved is right for any count in every language.
    #[test]
    fn files_left_behind_are_counted_in_every_language() {
        for Language { locale, .. } in LANGUAGES {
            let of = |lang, n: usize| lookup(lang, "status-downloads-moved-but", Some(&FluentArgs::from_iter([("count", arg(n))])));
            for n in [1, 2, 3, 11, 21, 100] {
                assert!(*locale == "en-US" || of(locale, n) != of("en-US", n), "{locale} fell back to English for {n}");
                assert!(n < 3 || of(locale, n).contains(&n.to_string()), "{locale}: {}", of(locale, n));
            }
        }
    }

    /// The plural follows the count, not its short form, which Fluent can't read as a number.
    #[test]
    fn a_short_count_still_picks_its_plural() {
        for (count, shown, expected) in [(1_u64, "1", "1 Wiedergabe"), (5, "5", "5 Wiedergaben"), (1_500, "1,5K", "1,5K Wiedergaben")] {
            let args = FluentArgs::from_iter([("count", arg(count)), ("shown", arg(shown))]);
            assert_eq!(lookup("de-DE", "status-plays", Some(&args)), expected);
        }
        let args = FluentArgs::from_iter([("count", arg(1_u64)), ("shown", arg("1"))]);
        assert_eq!(lookup("en-US", "status-subscribers", Some(&args)), "1 subscriber");
    }

    #[test]
    fn indonesian_counts_use_the_other_form() {
        for (id, expected) in [("status-plays", "1 pemutaran"), ("status-plays", "5 pemutaran"), ("status-subscribers", "1 pengikut"), ("status-subscribers", "5 pengikut")] {
            let (count, shown) = if expected.starts_with('1') { (1_u64, "1") } else { (5_u64, "5") };
            let args = FluentArgs::from_iter([("count", arg(count)), ("shown", arg(shown))]);
            assert_eq!(lookup("id-ID", id, Some(&args)), expected, "{id} for {count}");
        }
    }

    #[test]
    fn decimals_take_the_languages_mark() {
        assert_eq!(decimal_in("de", "1.5"), "1,5");
        assert_eq!(decimal_in("fr", "2.4M"), "2,4M");
        assert_eq!(decimal_in("en", "1.5"), "1.5");
        assert_eq!(decimal_in("ja", "1.5"), "1.5");
        assert_eq!(decimal_in("de", "12"), "12");
    }

    /// Turkish's own i in capitals, but not in the services' names; the rest as ever.
    #[test]
    fn capitals_are_the_languages_own() {
        assert_eq!(upper_in("tr", "Oynatma listesi"), "OYNATMA LİSTESİ");
        assert_eq!(upper_in("tr", "Şarkı"), "ŞARKI");
        assert_eq!(upper_in("tr", "Spotify'de · 3"), "SPOTIFY'DE · 3");
        assert_eq!(upper_in("tr", "YouTube Music'de doğru olanı seçin"), "YOUTUBE MUSIC'DE DOĞRU OLANI SEÇİN");
        assert_eq!(upper_in("en", "Playlist"), "PLAYLIST");
        assert_eq!(upper_in("de", "Schließen"), "SCHLIESSEN");
    }

    /// Recap hands over an hour of the 12-hour clock; Turkish writes the 24-hour one.
    #[test]
    fn turkish_hours_are_of_the_24_hour_clock() {
        for (id, h, expected) in [("recap-hour-am", 12, "00:00"), ("recap-hour-am", 9, "09:00"), ("recap-hour-am", 10, "10:00"), ("recap-hour-pm", 12, "12:00"), ("recap-hour-pm", 1, "13:00"), ("recap-hour-pm", 11, "23:00")] {
            assert_eq!(lookup("tr-TR", id, Some(&FluentArgs::from_iter([("h", arg(h))]))), expected);
        }
    }

    #[test]
    fn indonesian_hours_are_of_the_24_hour_clock() {
        for (id, h, expected) in [("recap-hour-am", 12, "00:00"), ("recap-hour-am", 9, "09:00"), ("recap-hour-am", 10, "10:00"), ("recap-hour-pm", 12, "12:00"), ("recap-hour-pm", 1, "13:00"), ("recap-hour-pm", 11, "23:00")] {
            assert_eq!(lookup("id-ID", id, Some(&FluentArgs::from_iter([("h", arg(h))]))), expected);
        }
    }

    /// French writes the 24-hour clock too, and counts zero in the singular.
    #[test]
    fn french_hours_and_zero_are_written_the_french_way() {
        for (id, h, expected) in [("recap-hour-am", 12, "0\u{a0}h"), ("recap-hour-am", 9, "9\u{a0}h"), ("recap-hour-pm", 12, "12\u{a0}h"), ("recap-hour-pm", 1, "13\u{a0}h"), ("recap-hour-pm", 11, "23\u{a0}h")] {
            assert_eq!(lookup("fr-FR", id, Some(&FluentArgs::from_iter([("h", arg(h))]))), expected);
        }
        for (n, expected) in [(0, "0 jour"), (1, "1 jour"), (2, "2 jours")] {
            assert_eq!(lookup("fr-FR", "recap-days", Some(&FluentArgs::from_iter([("n", arg(n))]))), expected);
        }
    }

    #[test]
    fn counts_round_into_the_next_unit() {
        let en = |n| count_in("en-US", n);
        assert_eq!(en(999), "999");
        assert_eq!(en(1_000), "1K");
        assert_eq!(en(1_260), "1.3K");
        assert_eq!(en(99_960), "100K");
        assert_eq!(en(123_456), "123K");
        assert_eq!(en(999_499), "999K");
        assert_eq!(en(999_500), "1M");
        assert_eq!(en(999_950), "1M");
        assert_eq!(en(6_000_000), "6M");
        assert_eq!(en(999_960_000), "1B");
        assert_eq!(en(3_600_000_000), "3.6B");
        assert_eq!(en(1_234_000_000_000), "1234B");
    }

    #[test]
    fn counts_take_the_languages_units() {
        // The two that English's letters got wrong (#845).
        assert_eq!(count_in("id-ID", 55_000_000), "55 jt");
        assert_eq!(count_in("tr-TR", 3_700_000_000), "3,7 Mr");
        assert_eq!(count_in("tr-TR", 3_700), "3,7 B");
        // The decimal mark changes, the unit's own full stop doesn't.
        assert_eq!(count_in("de-DE", 1_500_000), "1,5 Mio.");
        assert_eq!(count_in("ru-RU", 1_500), "1,5 тыс.");
        assert_eq!(count_in("ro-RO", 1_500_000), "1,5 mil.");
        assert_eq!(count_in("fr-FR", 2_400_000), "2,4 M");
        // Brazil's and Portugal's differ, and so do the two Chinese scripts.
        assert_eq!(count_in("pt-BR", 2_000_000), "2 mi");
        assert_eq!(count_in("pt-PT", 2_000_000), "2 M");
        assert_eq!(count_in("zh-CN", 3_700_000_000), "37亿");
        assert_eq!(count_in("zh-TW", 3_700_000_000), "37億");
    }

    #[test]
    fn counts_group_by_ten_thousands_where_the_language_does() {
        assert_eq!(count_in("ja-JP", 9_999), "9,999");
        assert_eq!(count_in("ja-JP", 15_000), "1.5万");
        assert_eq!(count_in("ja-JP", 99_960_000), "9996万");
        assert_eq!(count_in("ja-JP", 99_996_000), "1億");
        assert_eq!(count_in("ja-JP", 3_700_000_000), "37億");
        assert_eq!(count_in("ko-KR", 1_500), "1.5천");
        assert_eq!(count_in("ko-KR", 9_960), "1만");
        assert_eq!(count_in("hi-IN", 99_960), "1 लाख");
        assert_eq!(count_in("hi-IN", 25_000_000), "2.5 क॰");
        // Italian has no short word for thousands: they're written in full.
        assert_eq!(count_in("it-IT", 12_345), "12.345");
        assert_eq!(count_in("it-IT", 1_500_000), "1,5 Mln");
    }

    #[test]
    fn full_counts_group_thousands_with_the_languages_mark() {
        assert_eq!(full_in("en", 0), "0");
        assert_eq!(full_in("en", 999), "999");
        assert_eq!(full_in("en", 1_000), "1,000");
        assert_eq!(full_in("en", 6_950_622), "6,950,622");
        assert_eq!(full_in("de", 6_950_622), "6.950.622");
        assert_eq!(full_in("ja", 1_234_567_890), "1,234,567,890");
    }

    #[test]
    fn likes_read_as_one_line_with_the_short_count() {
        let likes = |n: u64| {
            let args = FluentArgs::from_iter([("shown", arg(count_in("en-US", n)))]);
            lookup("en-US", "player-likes", Some(&args))
        };
        assert_eq!(likes(69_749), "Likes · 69.7K");
        assert_eq!(likes(6_950_622), "Likes · 7M");
        assert_eq!(likes(1), "Likes · 1");
    }

    #[test]
    fn pseudo_is_longer_and_bracketed() {
        let p = pseudo("Keep on top");
        assert!(p.starts_with('[') && p.ends_with(']') && p.chars().count() > "Keep on top".len() + 4, "{p}");
        assert!(!p.contains('K'));
    }
}
