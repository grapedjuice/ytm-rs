//! Where themes are shared: its address, the links to a theme there, and what the app
//! reads from it. Nothing it sends is trusted as it comes: a link gives a theme's id and
//! no more, and every card of the list is checked before it's shown.

use std::time::Duration;

use crate::preset;

/// The site's address. With `None`, nothing is asked of it and what leads there isn't
/// shown. `YTM_THEMES_URL` names a copy of it (one run locally, for testing).
const SITE: Option<&str> = Some("https://themes.aerimusic.app");
/// The address the tests take for the site's.
#[cfg(test)]
pub const TEST_SITE: &str = "https://themes.example";
/// The list's answer is a few dozen themes, each whole and nearly always a few KB, and the
/// versions' is a line for each theme there: far under this.
const MAX_LIST_BYTES: usize = 8 * 1024 * 1024;
/// How many themes a page of a list has, and Settings shows at first. The same for every
/// page, as the site finds one by how many come before it. The app's own two may be among
/// them, and aren't shown.
const PAGE: usize = 30;
/// The longest a card's name and its maker's are shown, and what's new in a version.
const MAX_NAME: usize = 60;
const MAX_OWNER: usize = 40;
const MAX_CHANGELOG: usize = 200;

/// The site's address, without a `/` at its end, if it has one.
pub fn base() -> Option<&'static str> {
    // Not this machine's: the tests are the same wherever they run.
    #[cfg(test)]
    return Some(TEST_SITE);
    #[cfg(not(test))]
    {
        static URL: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        URL.get_or_init(|| base_from(std::env::var("YTM_THEMES_URL").ok().as_deref(), SITE)).as_deref()
    }
}

/// The address set, if it's one, or else the site's own.
fn base_from(set: Option<&str>, site: Option<&str>) -> Option<String> {
    let url = set.map(|u| u.trim().trim_end_matches('/')).filter(|u| u.starts_with("https://") || u.starts_with("http://"));
    url.or(site.map(|u| u.trim_end_matches('/'))).map(str::to_owned)
}

/// The page of every theme, for the browser.
pub fn gallery_url() -> Option<String> {
    Some(format!("{}/", base()?))
}

/// A picture of the site's, from the path a card gives (`valid_image`).
pub fn image_url(path: &str) -> Option<String> {
    Some(format!("{}{path}", base()?))
}

/// The theme a link is to: `aeri://theme/<id>` (or by the old scheme), or the theme's page
/// on the site. Only the id is taken, and only one that can be a theme's: where it's
/// downloaded from is the app's to say, never the link's.
pub fn theme_link(word: &str) -> Option<String> {
    theme_link_at(word, SITE, base())
}

fn theme_link_at(word: &str, site: Option<&str>, base: Option<&str>) -> Option<String> {
    let word = word.trim().trim_matches('"');
    let (scheme, rest) = word.split_once("://")?;
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (host, path) = rest.split_once('/')?;
    let id = if crate::deeplink::own_scheme(scheme) {
        host.eq_ignore_ascii_case("theme").then_some(path)?
    } else {
        // The site itself, or the copy of it in use.
        let ours = [site, base].iter().flatten().filter_map(|b| b.split_once("://")).any(|(s, h)| scheme.eq_ignore_ascii_case(s) && host.eq_ignore_ascii_case(h));
        ours.then_some(path)?.strip_prefix("theme/")?
    };
    let id = id.strip_suffix('/').unwrap_or(id);
    preset::valid_id(id).then(|| id.to_owned())
}

/// Whether `path` is a picture as the site names them: `/media/`, 32 hex digits, and one
/// of its three kinds. Anything else isn't asked for.
pub fn valid_image(path: &str) -> bool {
    let Some((name, kind)) = path.strip_prefix("/media/").and_then(|file| file.split_once('.')) else { return false };
    name.len() == 32 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && matches!(kind, "png" | "jpg" | "webp")
}

/// The site's lists: every theme there, in one order or another.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sort {
    /// The most downloaded first.
    #[default]
    Popular,
    /// The newest first.
    New,
}

/// A page of one of the site's lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub cards: Vec<Card>,
    /// Whether there's another after it.
    pub more: bool,
}

/// A theme in the site's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub slug: String,
    pub name: String,
    /// Who made it.
    pub owner: String,
    /// The path of its picture (`image_url`), its maker's or else the site's own of it, if
    /// it has one.
    pub image: Option<String>,
    pub downloads: u64,
    /// When it was first out, in milliseconds since 1970, if the site says.
    pub published: Option<u64>,
}

/// The path of the picture of a theme as the site describes it: its maker's, or else the
/// site's own of it.
fn image_of(theme: &serde_json::Value) -> Option<String> {
    [&theme["image"], &theme["card"]].into_iter().filter_map(|p| p.as_str()).find(|p| valid_image(p)).map(str::to_owned)
}

/// The picture in the site's answer about the theme `slug` alone.
fn picture_in(json: &str, slug: &str) -> Option<String> {
    let answer = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let theme = &answer["theme"];
    (theme["slug"] == slug).then(|| image_of(theme))?
}

/// The themes in a list's answer that can be shown, a page of them at most: an id a theme may
/// have that isn't a built-in theme's, once each. A card's other fields are cut to size, and
/// a picture that isn't the site's own is left out. `None` if it isn't such an answer.
fn page_in(json: &str) -> Option<Page> {
    let page = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let mut out: Vec<Card> = Vec::new();
    for item in page["items"].as_array()? {
        let Some(slug) = item["slug"].as_str().filter(|s| preset::valid_id(s) && !preset::is_builtin(s)) else { continue };
        if out.iter().any(|c| c.slug == slug) {
            continue;
        }
        let name = Some(shown(item["name"].as_str().unwrap_or(""), MAX_NAME)).filter(|n| !n.is_empty()).unwrap_or_else(|| slug.to_owned());
        // The official themes are all published by the app: whom they're by is in the theme.
        let makers = item["body"]["__creators"].as_array().filter(|_| item["official"] == true).map(|m| m.iter().filter_map(|m| m.as_str()).collect::<Vec<_>>().join(", "));
        let owner = [makers.as_deref(), item["owner"]["name"].as_str(), item["owner"]["login"].as_str()].into_iter().flatten().map(|n| shown(n, MAX_OWNER)).find(|n| !n.is_empty()).unwrap_or_default();
        out.push(Card {
            slug: slug.to_owned(),
            name,
            owner,
            image: image_of(item),
            downloads: item["downloads"].as_u64().unwrap_or(0),
            published: item["publishedAt"].as_u64().filter(|at| *at > 0),
        });
        if out.len() == PAGE {
            break;
        }
    }
    Some(Page { cards: out, more: page["more"] == true })
}

/// The themes in `cards_json`'s text, checked as the site's own answer is.
pub fn cards(json: &str) -> Vec<Card> {
    page_in(json).map(|p| p.cards).unwrap_or_default()
}

/// `cards` as text, for `cards` to read and check again: the list kept on disk.
pub fn cards_json(cards: &[Card]) -> String {
    let items: Vec<_> = cards.iter().map(|c| serde_json::json!({ "slug": c.slug, "name": c.name, "owner": { "name": c.owner }, "image": c.image, "downloads": c.downloads, "publishedAt": c.published })).collect();
    serde_json::json!({ "items": items }).to_string()
}

/// A theme's version out on the site.
#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub slug: String,
    pub version: u64,
    /// The first of the `creators` in its file.
    pub by: String,
    /// What's new in it, as it's shown. May be empty.
    pub changelog: String,
}

/// The versions in the site's answer; `None` if it isn't one.
fn versions_in(json: &str) -> Option<Vec<Version>> {
    let answer = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let read = |item: &serde_json::Value| {
        Some(Version {
            slug: item["slug"].as_str().filter(|s| preset::valid_id(s))?.to_owned(),
            version: item["version"].as_u64()?,
            by: item["by"].as_str()?.to_owned(),
            changelog: shown(item["changelog"].as_str().unwrap_or(""), MAX_CHANGELOG),
        })
    };
    Some(answer["items"].as_array()?.iter().filter_map(read).collect())
}

/// The version of the theme `id` that a file from the site says it is, at the end of its
/// `source`: the theme's page there and "v" and a number. `None` for any other file.
pub fn version_of(source: &str, id: &str) -> Option<u64> {
    let page = source.rsplit(" | ").next()?;
    let url = page.strip_prefix("Aeri themes: ").or_else(|| page.strip_prefix("ytm-rs themes: "))?;
    let (host, path) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?.split_once('/')?;
    let number = path.strip_prefix("theme/")?.strip_prefix(id)?.strip_prefix(" v")?;
    let plain = !host.is_empty() && !host.contains(char::is_whitespace) && !number.starts_with('0') && number.bytes().all(|b| b.is_ascii_digit());
    number.parse().ok().filter(|_| plain)
}

/// Text from the site as it's shown: one line, no longer than `max` letters.
pub fn shown(text: &str, max: usize) -> String {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let mut cut: String = line.chars().take(max - 1).collect();
    cut.push('…');
    cut
}

/// Why the site gave nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FetchError {
    /// Not reached, or it answered with an error.
    Unreachable,
    /// No theme by that id: never there, or taken down.
    NotFound,
    /// More than a theme, or the list, may be.
    TooLarge,
    /// The site has no address: nothing was asked.
    NoSite,
}

/// A theme's file, as `preset::install` takes it. Asking counts as a download there, unless
/// it's for a theme the listener `has` already.
pub async fn download(slug: &str, has: bool) -> Result<String, FetchError> {
    // The id was checked where it came from; again here, as it goes into an address.
    if !preset::valid_id(slug) {
        return Err(FetchError::NotFound);
    }
    let base = base().ok_or(FetchError::NoSite)?;
    let update = if has { "?update=1" } else { "" };
    get(&format!("{base}/api/themes/{slug}/download{update}"), Duration::from_secs(20), preset::MAX_THEME_BYTES).await
}

/// The picture of a theme there, if it has one.
pub async fn picture(slug: &str) -> Option<String> {
    let base = base().filter(|_| preset::valid_id(slug))?;
    let answer = get(&format!("{base}/api/themes/{slug}"), Duration::from_secs(10), MAX_LIST_BYTES).await.ok()?;
    picture_in(&answer, slug)
}

/// A page of a list, from 0. The first is never an empty one, which is no answer.
pub async fn list(sort: Sort, page: usize) -> Result<Page, FetchError> {
    let base = base().ok_or(FetchError::NoSite)?;
    let order = match sort {
        Sort::Popular => "popular",
        Sort::New => "new",
    };
    let url = format!("{base}/api/themes?sort={order}&page={page}&limit={PAGE}");
    page_in(&get(&url, Duration::from_secs(10), MAX_LIST_BYTES).await?).filter(|p| page > 0 || !p.cards.is_empty()).ok_or(FetchError::Unreachable)
}

/// The version of every theme there. All of them, so the site isn't told which are here.
pub async fn versions() -> Result<Vec<Version>, FetchError> {
    let base = base().ok_or(FetchError::NoSite)?;
    versions_in(&get(&format!("{base}/api/versions"), Duration::from_secs(10), MAX_LIST_BYTES).await?).ok_or(FetchError::Unreachable)
}

/// Whether `url` is on the site (or the copy of it in use): its pictures are asked for as
/// its other files are (`client`), not by the client for YouTube Music.
pub fn owns(url: &str) -> bool {
    base().is_some_and(|base| url.strip_prefix(base).is_some_and(|rest| rest.starts_with('/')))
}

/// How the site is asked: as the app and its version, with nothing of the account's, and
/// not followed to anywhere else.
pub fn client(wait: Duration) -> reqwest::Result<reqwest::Client> {
    crate::proxy::apply(reqwest::Client::builder())
        .user_agent(concat!("Aeri/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(wait)
        .redirect(reqwest::redirect::Policy::none())
        .build()
}

/// The text at `url`, read no further than `max` bytes.
async fn get(url: &str, wait: Duration, max: usize) -> Result<String, FetchError> {
    let fetch = async {
        let client = client(wait)?;
        let mut resp = client.get(url).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(Err(FetchError::NotFound));
        }
        if !resp.status().is_success() {
            log::warn!("themes: {url}: {}", resp.status());
            return Ok(Err(FetchError::Unreachable));
        }
        if resp.content_length().is_some_and(|len| len > max as u64) {
            return Ok(Err(FetchError::TooLarge));
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await? {
            if body.len() + chunk.len() > max {
                return Ok(Err(FetchError::TooLarge));
            }
            body.extend_from_slice(&chunk);
        }
        Ok::<_, reqwest::Error>(Ok(String::from_utf8_lossy(&body).into_owned()))
    };
    fetch.await.unwrap_or_else(|e| {
        log::warn!("themes: {url}: {e}");
        Err(FetchError::Unreachable)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL: &str = "http://localhost:8787";

    #[test]
    fn links_to_a_theme() {
        for (link, id) in [
            ("aeri://theme/midnight-drive", "midnight-drive"),
            ("Aeri://Theme/midnight-drive/?from=site#top", "midnight-drive"),
            ("ytm-rs://theme/midnight-drive", "midnight-drive"),
            ("ytm-rs://theme/midnight-drive/", "midnight-drive"),
            ("YTM-RS://Theme/abc", "abc"),
            ("\"ytm-rs://theme/a1b\"", "a1b"),
            ("ytm-rs://theme/midnight-drive?from=site#top", "midnight-drive"),
            ("https://themes.example/theme/midnight-drive", "midnight-drive"),
            ("https://themes.example/theme/midnight-drive/", "midnight-drive"),
            ("HTTPS://Themes.Example/theme/midnight-drive?ref=x&y=1#comments", "midnight-drive"),
            ("http://localhost:8787/theme/midnight-drive", "midnight-drive"),
            ("http://localhost:8787/theme/midnight-drive/?x=1", "midnight-drive"),
        ] {
            assert_eq!(theme_link_at(link, Some(TEST_SITE), Some(LOCAL)).as_deref(), Some(id), "{link}");
        }
        let longest = "a".repeat(40);
        assert_eq!(theme_link_at(&format!("ytm-rs://theme/{longest}"), Some(TEST_SITE), Some(TEST_SITE)), Some(longest));
    }

    #[test]
    fn without_an_address_only_the_apps_own_link_is_a_themes() {
        for link in ["aeri://theme/midnight-drive", "ytm-rs://theme/midnight-drive", "YTM-RS://Theme/midnight-drive/", "ytm-rs://theme/midnight-drive?from=site#top"] {
            assert_eq!(theme_link_at(link, None, None).as_deref(), Some("midnight-drive"), "{link}");
        }
        for link in ["https://themes.example/theme/midnight-drive", "http://localhost:8787/theme/midnight-drive", "https:///theme/midnight-drive", "://theme/midnight-drive", "ytm-rs://theme/.."] {
            assert_eq!(theme_link_at(link, None, None), None, "{link}");
        }
        // A copy in use is one, with or without the site's own.
        assert_eq!(theme_link_at("http://localhost:8787/theme/midnight-drive", None, Some(LOCAL)).as_deref(), Some("midnight-drive"));
        assert_eq!(theme_link_at("https://themes.example/theme/midnight-drive", None, Some(LOCAL)), None);
        assert_eq!(theme_link_at("https://themes.example/theme/midnight-drive", Some(TEST_SITE), None).as_deref(), Some("midnight-drive"));
    }

    #[test]
    fn the_picture_of_one_theme() {
        let (own, card) = ("/media/0123456789abcdef0123456789abcdef.jpg", "/media/fedcba9876543210fedcba9876543210.webp");
        let picture = |image: serde_json::Value, made: serde_json::Value| picture_in(&serde_json::json!({ "theme": { "slug": "lucid", "image": image, "card": made }, "history": [] }).to_string(), "lucid");
        assert_eq!(picture(own.into(), card.into()).as_deref(), Some(own));
        assert_eq!(picture(None::<&str>.into(), card.into()).as_deref(), Some(card));
        assert_eq!(picture("https://evil.example/x.png".into(), card.into()).as_deref(), Some(card));
        assert_eq!(picture("/media/../x.png".into(), 5.into()), None);
        // Another theme's, or no such answer.
        assert_eq!(picture_in(&serde_json::json!({ "theme": { "slug": "other", "image": own } }).to_string(), "lucid"), None);
        for bad in ["", "<html>", "{}", "[]", r#"{ "theme": null }"#] {
            assert_eq!(picture_in(bad, "lucid"), None, "{bad}");
        }
    }

    #[test]
    fn links_that_are_not() {
        let too_long = format!("ytm-rs://theme/{}", "a".repeat(41));
        for link in [
            "",
            "midnight-drive",
            "aeri://theme/",
            "aeri://theme/..",
            "aeri://theme/Midnight-Drive",
            "aeri://themes/midnight-drive",
            "aeri://show",
            "ytm-rs://theme",
            "ytm-rs://theme/",
            "ytm-rs://theme/..",
            "ytm-rs://theme/../midnight-drive",
            "ytm-rs://theme/..%2Fmidnight-drive",
            "ytm-rs://theme/Midnight-Drive",
            "ytm-rs://theme/ab",
            too_long.as_str(),
            "ytm-rs://theme/-abc",
            "ytm-rs://theme/abc-",
            "ytm-rs://theme/a_b_c",
            "ytm-rs://theme/a.b.c",
            "ytm-rs://theme/con",
            "ytm-rs://theme/midnight-drive/download",
            "ytm-rs://theme//midnight-drive",
            "ytm-rs://theme/midnight-drive//",
            "ytm-rs://theme/a\\b",
            "ytm-rs://themes/midnight-drive",
            "ytm-rs://show",
            "ytm-rs://jam/ABC234",
            "ytm-rs://room/ABC234",
            // Only the theme's own page, and only on the site.
            "https://themes.example/",
            "https://themes.example/theme/",
            "https://themes.example/theme/midnight-drive/edit",
            "https://themes.example/api/themes/midnight-drive/download",
            "https://themes.example/x/theme/midnight-drive",
            "http://themes.example/theme/midnight-drive",
            "https://localhost:8787/theme/midnight-drive",
            "http://localhost/theme/midnight-drive",
            "https://evil.example/theme/midnight-drive",
            "https://themes.example.evil.example/theme/midnight-drive",
            "https://themes.example@evil.example/theme/midnight-drive",
            "https://evil.example/themes.example/theme/midnight-drive",
            "https://evil.example/?u=https://themes.example/theme/midnight-drive",
            "ftp://themes.example/theme/midnight-drive",
        ] {
            assert_eq!(theme_link_at(link, Some(TEST_SITE), Some(LOCAL)), None, "{link}");
        }
    }

    #[test]
    fn the_address_is_the_sites_unless_another_is_set() {
        let site = Some(TEST_SITE);
        assert_eq!(base_from(None, site).as_deref(), site);
        assert_eq!(base_from(None, Some("https://themes.example/")).as_deref(), site);
        assert_eq!(base_from(Some("http://localhost:8787/"), site).as_deref(), Some("http://localhost:8787"));
        assert_eq!(base_from(Some(" https://staging.example "), site).as_deref(), Some("https://staging.example"));
        for bad in ["", "localhost:8787", "file:///c:/themes", "ytm-rs://theme"] {
            assert_eq!(base_from(Some(bad), site).as_deref(), site, "{bad}");
        }
    }

    #[test]
    fn the_site_has_an_address() {
        assert_eq!(base_from(None, SITE).as_deref(), Some("https://themes.aerimusic.app"));
        assert_eq!(theme_link_at("https://themes.aerimusic.app/theme/midnight-drive", SITE, None).as_deref(), Some("midnight-drive"));
    }

    #[test]
    fn without_the_sites_there_is_no_address_unless_one_is_set() {
        assert_eq!(base_from(None, None), None);
        for bad in ["", "localhost:8787", "file:///c:/themes", "ytm-rs://theme"] {
            assert_eq!(base_from(Some(bad), None), None, "{bad}");
        }
        assert_eq!(base_from(Some("http://localhost:8787/"), None).as_deref(), Some("http://localhost:8787"));
    }

    #[test]
    fn what_is_on_the_site() {
        assert!(owns("https://themes.example/media/0123456789abcdef0123456789abcdef.png"));
        for url in ["https://themes.example", "https://themes.example.evil.example/media/x.png", "https://themes.examplex/media/x.png", "https://evil.example/https://themes.example/media/x.png", "http://themes.example/media/x.png"] {
            assert!(!owns(url), "{url}");
        }
    }

    #[test]
    fn pictures_are_the_sites_own() {
        assert!(valid_image("/media/0123456789abcdef0123456789abcdef.png"));
        assert!(valid_image("/media/0123456789abcdef0123456789abcdef.jpg"));
        assert!(valid_image("/media/0123456789abcdef0123456789abcdef.webp"));
        for bad in [
            "",
            "/media/",
            "/media/0123456789abcdef0123456789abcdef",
            "/media/0123456789abcdef0123456789abcdef.gif",
            "/media/0123456789abcdef0123456789abcdef.png.exe",
            "/media/0123456789abcdef0123456789abcdef.png?x=1",
            "/media/0123456789ABCDEF0123456789ABCDEF.png",
            "/media/0123456789abcdef0123456789abcde.png",
            "/media/0123456789abcdef0123456789abcdef0.png",
            "/media/../api/0123456789abcdef0123456789ab.png",
            "media/0123456789abcdef0123456789abcdef.png",
            "//evil.example/media/0123456789abcdef0123456789abcdef.png",
            "https://evil.example/media/0123456789abcdef0123456789abcdef.png",
            "@evil.example/media/0123456789abcdef0123456789abcdef.png",
        ] {
            assert!(!valid_image(bad), "{bad}");
        }
    }

    #[test]
    fn cards_are_checked() {
        let json = r##"{ "items": [
            { "slug": "midnight-drive", "name": "  Midnight\n Drive ", "blurb": "x", "tags": ["dark"], "image": "/media/0123456789abcdef0123456789abcdef.webp",
              "body": { "accent": "#fff" }, "official": false, "owner": { "login": "someone", "name": "Some One", "avatar": "https://evil.example/a.png" },
              "downloads": 1234, "rating": 4.5, "ratings": 2, "publishedAt": 1798515650948 },
            { "slug": "no-picture", "name": "", "image": null, "owner": { "login": "someone", "name": "" }, "downloads": -3, "publishedAt": 0 },
            { "slug": "elsewhere", "name": 7, "image": "https://evil.example/x.png", "owner": "nobody", "downloads": "many", "publishedAt": "2026-01-01" },
            { "slug": "midnight-drive", "name": "Twice" },
            { "slug": "../../evil", "name": "Bad id" },
            { "slug": "Upper", "name": "Bad id" },
            { "slug": "classic", "name": "A built-in theme's id" },
            { "slug": "ytm-rs", "name": "The id the app's own theme had" },
            { "name": "No id" },
            { "slug": "official", "name": "Official", "image": null, "card": "/media/00000000000000000000000000000000.webp", "official": true,
              "body": { "__creators": ["one", "two"] }, "owner": { "login": "Aeri", "name": "Aeri" } },
            { "slug": "not-official", "image": "/media/11111111111111111111111111111111.png", "card": "/media/00000000000000000000000000000000.webp",
              "body": { "__creators": ["someone else"] }, "owner": { "login": "who" } },
            { "slug": "only-ours", "image": "https://evil.example/x.png", "card": "https://evil.example/y.png", "publishedAt": -1 },
            "not a card",
            null
        ], "more": true, "page": 0, "extra": 1 }"##;
        let page = page_in(json).unwrap();
        assert!(page.more);
        let got = page.cards;
        assert_eq!(
            got,
            [
                Card { slug: "midnight-drive".into(), name: "Midnight Drive".into(), owner: "Some One".into(), image: Some("/media/0123456789abcdef0123456789abcdef.webp".into()), downloads: 1234, published: Some(1_798_515_650_948) },
                Card { slug: "no-picture".into(), name: "no-picture".into(), owner: "someone".into(), image: None, downloads: 0, published: None },
                Card { slug: "elsewhere".into(), name: "elsewhere".into(), owner: String::new(), image: None, downloads: 0, published: None },
                // By whom its file says, and without a picture of its maker's, the site's.
                Card { slug: "official".into(), name: "Official".into(), owner: "one, two".into(), image: Some("/media/00000000000000000000000000000000.webp".into()), downloads: 0, published: None },
                Card { slug: "not-official".into(), name: "not-official".into(), owner: "who".into(), image: Some("/media/11111111111111111111111111111111.png".into()), downloads: 0, published: None },
                Card { slug: "only-ours".into(), name: "only-ours".into(), owner: String::new(), image: None, downloads: 0, published: None },
            ]
        );
        // Kept on disk and read again, it's the same list.
        assert_eq!(cards(&cards_json(&got)), got);
    }

    #[test]
    fn a_files_version_is_at_the_end_of_its_source() {
        for (source, version) in [
            ("Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v3", 3),
            ("ytm-rs themes: https://old.example/theme/midnight-drive v12", 12),
            ("Aeri themes: http://localhost:8787/theme/midnight-drive v1", 1),
            ("Better Lyrics: someone/midnight 1.4.2 | Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v2", 2),
        ] {
            assert_eq!(version_of(source, "midnight-drive"), Some(version), "{source}");
        }
        for source in [
            "",
            "Aeri",
            "Better Lyrics: someone/midnight-drive 1.4.2",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v0",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v+3",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v3.1",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v3 ",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v3 | mine now",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive v99999999999999999999",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive/ v3",
            "Aeri themes: https://themes.aerimusic.app/x/theme/midnight-drive v3",
            "Aeri themes: https:///theme/midnight-drive v3",
            "Aeri themes: themes.aerimusic.app/theme/midnight-drive v3",
            "https://themes.aerimusic.app/theme/midnight-drive v3",
            // Another theme's.
            "Aeri themes: https://themes.aerimusic.app/theme/midnight v3",
            "Aeri themes: https://themes.aerimusic.app/theme/midnight-drive-2 v3",
        ] {
            assert_eq!(version_of(source, "midnight-drive"), None, "{source}");
        }
    }

    #[test]
    fn versions_are_checked_and_no_answer_is_none() {
        let long = "c".repeat(500);
        let json = format!(
            r#"{{ "items": [
                {{ "slug": "midnight-drive", "version": 3, "name": "Midnight Drive", "by": "someone", "changelog": "Softer\n glow " }},
                {{ "slug": "quiet", "version": 1, "by": "someone", "changelog": null }},
                {{ "slug": "long", "version": 2, "by": "someone", "changelog": "{long}" }},
                {{ "slug": "../evil", "version": 9, "by": "someone" }},
                {{ "slug": "no-number", "version": "9", "by": "someone" }},
                {{ "slug": "minus", "version": -1, "by": "someone" }},
                {{ "slug": "nobodys", "version": 9 }},
                null
            ] }}"#
        );
        let got = versions_in(&json).unwrap();
        let of = |slug: &str, version, changelog: &str| Version { slug: slug.into(), version, by: "someone".into(), changelog: changelog.into() };
        assert_eq!(got[..2], [of("midnight-drive", 3, "Softer glow"), of("quiet", 1, "")]);
        assert_eq!((got.len(), got[2].changelog.chars().count()), (3, MAX_CHANGELOG));
        assert_eq!(versions_in(r#"{ "items": [] }"#), Some(Vec::new()));
        for none in ["", "<html>404</html>", "null", "[]", r#"{ "error": "Not found" }"#, r#"{ "items": 3 }"#] {
            assert_eq!(versions_in(none), None, "{none}");
        }
    }

    #[test]
    fn a_list_is_cut_to_a_page_and_its_text_to_size() {
        let items: Vec<String> = (0..50).map(|i| format!(r#"{{ "slug": "theme-{i}", "name": "{}", "owner": {{ "login": "{}" }} }}"#, "n".repeat(500), "o".repeat(500))).collect();
        let got = cards(&format!(r#"{{ "items": [{}] }}"#, items.join(",")));
        assert_eq!(got.len(), PAGE);
        assert_eq!(got[0].slug, "theme-0");
        assert!(got.iter().all(|c| c.name.chars().count() == MAX_NAME && c.owner.chars().count() == MAX_OWNER));
        assert!(got[0].name.ends_with('…'));
    }

    #[test]
    fn no_list_is_no_cards() {
        for json in ["", "null", "[]", "{}", r#"{ "items": null }"#, r#"{ "items": {} }"#, r#"{ "items": [] }"#, "<html>502</html>"] {
            assert!(cards(json).is_empty(), "{json}");
        }
    }

    #[test]
    fn a_page_says_whether_there_is_another() {
        let more = |json: &str| page_in(json).map(|p| p.more);
        assert_eq!(more(r#"{ "items": [], "more": true, "page": 3 }"#), Some(true));
        assert_eq!(more(r#"{ "items": [], "more": false }"#), Some(false));
        for none in [r#"{ "items": [] }"#, r#"{ "items": [], "more": "yes" }"#, r#"{ "items": [], "more": 1 }"#] {
            assert_eq!(more(none), Some(false), "{none}");
        }
        // Only the app's own on it: a page all the same, and the list goes on.
        assert_eq!(page_in(r#"{ "items": [{ "slug": "classic" }], "more": true }"#), Some(Page { cards: Vec::new(), more: true }));
        for bad in ["", "<html>502</html>", "{}", r#"{ "items": null, "more": true }"#] {
            assert_eq!(page_in(bad), None, "{bad}");
        }
    }
}
