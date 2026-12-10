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

/// Every language's files, as written (see build.rs).
static FILES: &[(&str, &[&str])] = include!(concat!(env!("OUT_DIR"), "/locales.rs"));

/// `lang`'s messages, read the first time they're asked for. A run reads only its own
/// language and English: each language read keeps over a megabyte.
fn bundle(lang: &str) -> Option<&'static FluentBundle<FluentResource>> {
    static BUNDLES: [OnceLock<FluentBundle<FluentResource>>; FILES.len()] = [const { OnceLock::new() }; FILES.len()];
    let i = FILES.iter().position(|(l, _)| *l == lang)?;
    Some(BUNDLES[i].get_or_init(|| {
        let mut bundle = FluentBundle::new_concurrent(vec![lang.parse().unwrap_or_default()]);
        // The marks Fluent puts around a variable keep it in order in right-to-left text,
        // which the interface's text already lays out by itself; drawn, they'd show as boxes.
        bundle.set_use_isolating(false);
        for src in FILES[i].1 {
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

/// `n`, written with a decimal point ("1.5", "1.2M"), with this run's language's decimal
/// mark: "1,5" in German. Fluent prints numbers with a point whatever the language.
pub fn decimal(n: &str) -> String {
    decimal_in(primary(), n)
}

/// This run's language without its region: "de" for "de-DE".
fn primary() -> &'static str {
    active().lang.split('-').next().unwrap_or_default()
}

fn decimal_in(language: &str, n: &str) -> String {
    // The languages offered that write a decimal comma (CLDR); Arabic here uses Western digits and a point.
    if matches!(language, "de" | "es" | "fr" | "id" | "it" | "nl" | "pl" | "pt" | "ru" | "tr" | "uk" | "vi") { n.replace('.', ",") } else { n.to_owned() }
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
    let files = FILES.iter().find(|(l, _)| *l == lang).map_or(&[][..], |(_, files)| *files);
    files.iter().flat_map(|src| src.lines()).find_map(|line| line.strip_prefix("language-name ="))
        .map_or_else(|| lookup("en-US", "language-name", None), |name| name.trim().to_owned())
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

    #[test]
    fn the_language_is_the_picked_one_else_the_systems_else_english() {
        let sys = |s: &[&str]| s.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(choose(Some("en-US"), &sys(&["fr-FR"])), "en-US");
        assert_eq!(choose(Some("uk-UA"), &sys(&["pl-PL"])), "uk-UA");
        assert_eq!(choose(Some("xx-XX"), &sys(&["fr_CA.UTF-8"])), "fr-FR");
        assert_eq!(choose(None, &sys(&["sv-SE", "nl-BE", "en-US"])), "nl-NL");
        assert_eq!(choose(None, &sys(&["pt-PT"])), "pt-PT");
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
    fn decimals_take_the_languages_mark() {
        assert_eq!(decimal_in("de", "1.5"), "1,5");
        assert_eq!(decimal_in("fr", "2.4M"), "2,4M");
        assert_eq!(decimal_in("en", "1.5"), "1.5");
        assert_eq!(decimal_in("ja", "1.5"), "1.5");
        assert_eq!(decimal_in("de", "12"), "12");
    }

    #[test]
    fn pseudo_is_longer_and_bracketed() {
        let p = pseudo("Keep on top");
        assert!(p.starts_with('[') && p.ends_with(']') && p.chars().count() > "Keep on top".len() + 4, "{p}");
        assert!(!p.contains('K'));
    }
}
