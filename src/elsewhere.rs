//! Songs and albums linked from Spotify, Apple Music, Shazam and TikTok, played from
//! YouTube Music. The link is read for the song's title, artists and length, which are
//! searched for the way a Spotify transfer finds a song (`transfer::search_song`). When
//! no result is surely the song, its search opens instead. A Spotify playlist's link
//! opens the transfer.
//!
//! Only those services' own addresses are asked, over HTTPS, with a short timeout and a
//! cap on how much is read. A redirect anywhere else is refused. Without a proxy, an
//! address that leads to this computer or its local network is refused too; with one,
//! the proxy looks the address up, and it may well be on this computer itself.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

use crate::backend::LinkTo;
use crate::link::Link;
use crate::transfer::spotify::Track;
use crate::ytmapi::Api;

/// What a link to another music service names.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    SpotifyTrack(String),
    SpotifyAlbum(String),
    /// `country`: the store the link is from, as ids can differ between them.
    AppleSong { id: String, country: String },
    AppleAlbum { id: String, country: String },
    Shazam(String),
    TikTokVideo { user: String, id: String },
    /// A TikTok sound, by the name in its link: its page doesn't say more without a browser.
    TikTokSound(String),
    /// A short link, which only says what it stands for when it's asked.
    Short(String),
}

impl Item {
    pub fn album(&self) -> bool {
        matches!(self, Self::SpotifyAlbum(_) | Self::AppleAlbum { .. })
    }
}

/// The link in `host`, `path` and `query` (`link::parse` has checked the scheme and
/// dropped "www." and "m." from the host), if it's one of these services'.
pub fn parse(host: &str, path: &str, query: &str) -> Option<Link> {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let param = |name: &str| query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='));
    let item = match host {
        "open.spotify.com" => {
            let parts: Vec<&str> = parts.into_iter().filter(|p| !p.starts_with("intl-") && *p != "embed").collect();
            match parts[..] {
                ["track", id] if spotify_id(id) => Item::SpotifyTrack(id.to_owned()),
                ["album", id] if spotify_id(id) => Item::SpotifyAlbum(id.to_owned()),
                ["playlist", id] if spotify_id(id) => return Some(Link::SpotifyPlaylist(id.to_owned())),
                _ => return None,
            }
        }
        "spotify.link" => match parts[..] {
            [code] if short_code(code) => Item::Short(format!("https://spotify.link/{code}")),
            _ => return None,
        },
        "music.apple.com" | "geo.music.apple.com" => {
            let (country, rest) = match parts.split_first() {
                Some((cc, rest)) if cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_alphabetic()) => (cc.to_ascii_lowercase(), rest),
                _ => ("us".to_owned(), &parts[..]),
            };
            // `album/<name>/<id>` or `album/<id>`, the same for `song`.
            let id = rest.last().filter(|id| digits(id) && rest.len() <= 3)?.to_string();
            match *rest.first()? {
                "song" => Item::AppleSong { id, country },
                "album" => match param("i").filter(|i| digits(i)) {
                    Some(song) => Item::AppleSong { id: song.to_owned(), country },
                    None => Item::AppleAlbum { id, country },
                },
                _ => return None,
            }
        }
        "shazam.com" => {
            // Perhaps after a language: `/de-de/song/<id>/<name>`.
            let rest = match parts.split_first() {
                Some((lang, rest)) if !matches!(*lang, "song" | "track") && lang.len() <= 5 && lang.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') => rest,
                _ => &parts[..],
            };
            match rest {
                [kind, id, ..] if matches!(*kind, "song" | "track") && digits(id) => Item::Shazam((*id).to_owned()),
                _ => return None,
            }
        }
        "tiktok.com" => match parts[..] {
            [user, "video", id] if user.strip_prefix('@').is_some_and(handle) && digits(id) => {
                Item::TikTokVideo { user: user[1..].to_owned(), id: id.to_owned() }
            }
            ["music", slug] => Item::TikTokSound(sound_name(slug)?),
            ["t", code] if short_code(code) => Item::Short(format!("https://www.tiktok.com/t/{code}/")),
            _ => return None,
        },
        "vm.tiktok.com" | "vt.tiktok.com" => match parts[..] {
            [code] if short_code(code) => Item::Short(format!("https://{host}/{code}/")),
            _ => return None,
        },
        _ => return None,
    };
    Some(Link::Elsewhere(item))
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit())
}

fn spotify_id(s: &str) -> bool {
    s.len() == 22 && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn short_code(s: &str) -> bool {
    (4..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn handle(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

/// A TikTok sound's name from its link's `Never-Gonna-Give-You-Up-6705100960446122754`.
fn sound_name(slug: &str) -> Option<String> {
    let (name, id) = slug.rsplit_once('-')?;
    if !digits(id) {
        return None;
    }
    // Percent-decoded, as non-Latin names come copied.
    let (name, _) = url::form_urlencoded::parse(name.as_bytes()).next()?;
    let name = name.replace('-', " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

// ---------------------------------------------------------------------------- reading

const HOSTS: &[&str] = &["open.spotify.com", "spotify.link", "itunes.apple.com", "amp.shazam.com", "www.tiktok.com", "m.tiktok.com", "vm.tiktok.com", "vt.tiktok.com"];
/// TikTok answers a browser with the video's details, and a client it doesn't know without.
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
/// A TikTok page is about 450 KB; the rest are far smaller.
const MAX_BYTES: usize = 2 << 20;

fn allowed(url: &reqwest::Url) -> bool {
    url.scheme() == "https" && url.port().is_none() && url.username().is_empty() && url.host_str().is_some_and(|h| HOSTS.contains(&h))
}

/// Whether `ip` is on the internet, not this computer or a local network.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            !(v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast() || v4.is_multicast() || a == 0 || (a == 100 && (64..128).contains(&b)))
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => public(IpAddr::V4(v4)),
            None => {
                let first = v6.segments()[0];
                !(v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80)
            }
        },
    }
}

/// The system's lookup (or DoH when enabled), without the addresses `public` turns down.
struct PublicDns;

impl reqwest::dns::Resolve for PublicDns {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = if crate::proxy::dns_active()
                && let Some(r) = crate::dns::resolver()
            {
                r.lookup(name.as_str())
                    .await
                    .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?
                    .into_iter()
                    .map(|ip| SocketAddr::new(ip, 0))
                    .collect()
            } else {
                tokio::net::lookup_host((name.as_str(), 0)).await?.collect()
            };
            let addrs: Vec<SocketAddr> = found.into_iter().filter(|a| public(a.ip())).collect();
            if addrs.is_empty() {
                return Err(format!("{} has no public address", name.as_str()).into());
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

fn client() -> Result<reqwest::Client> {
    let redirects = reqwest::redirect::Policy::custom(|a| match () {
        _ if a.previous().len() >= 5 => a.error("too many redirects"),
        _ if allowed(a.url()) => a.follow(),
        _ => a.error("redirected away from the music service"),
    });
    let b = crate::proxy::apply(reqwest::Client::builder())
        .user_agent(UA)
        .https_only(true)
        .redirect(redirects)
        .connect_timeout(crate::proxy::CONNECT)
        .timeout(Duration::from_secs(10));
    // A proxy is often on this computer or the local network (Clash, an SSH tunnel), and
    // looks the service up itself, so only a direct connection checks the address.
    let b = if crate::proxy::in_use() { b } else { b.dns_resolver(Arc::new(PublicDns)) };
    Ok(b.build()?)
}

/// The page at `url`, and the address it ended up at.
async fn get(http: &reqwest::Client, url: &str) -> Result<(reqwest::Url, String)> {
    let url = reqwest::Url::parse(url)?;
    ensure!(allowed(&url), "not a music service's address");
    let mut resp = http.get(url).send().await?.error_for_status()?;
    ensure!(resp.status() != reqwest::StatusCode::NO_CONTENT, "nothing there");
    let at = resp.url().clone();
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        ensure!(body.len() + chunk.len() <= MAX_BYTES, "the page is too big");
        body.extend_from_slice(&chunk);
    }
    Ok((at, String::from_utf8_lossy(&body).into_owned()))
}

/// What a link was found to stand for.
#[derive(Debug, PartialEq)]
enum Found {
    Song(Track),
    Album { title: String, artist: String },
    /// Only a name to search for.
    Search(String),
    Playlist(String),
    /// A TikTok's own sound, which no service knows as a song.
    NotASong,
}

async fn read(http: &reqwest::Client, item: &Item) -> Result<Found> {
    // A short link's page, kept for when it's the page wanted (a TikTok video's).
    let (item, mut page) = match item {
        Item::Short(url) => {
            let (at, page) = get(http, url).await?;
            match crate::link::parse(at.as_str()) {
                Some(Link::Elsewhere(item)) if !matches!(item, Item::Short(_)) => (item, Some(page)),
                Some(Link::SpotifyPlaylist(id)) => return Ok(Found::Playlist(id)),
                _ => bail!("the short link led nowhere known"),
            }
        }
        item => (item.clone(), None),
    };
    Ok(match item {
        Item::SpotifyTrack(id) => Found::Song(spotify_song(http, &id).await?),
        Item::SpotifyAlbum(id) => {
            let page = get(http, &format!("https://open.spotify.com/embed/album/{id}")).await?.1;
            spotify_album(&spotify_entity(&page)?).context("no album in Spotify's page")?
        }
        Item::AppleSong { id, country } | Item::AppleAlbum { id, country } => apple(&apple_lookup(http, &id, &country).await?).context("Apple has no such song or album")?,
        Item::Shazam(id) => {
            let v: Value = serde_json::from_str(&get(http, &format!("https://amp.shazam.com/discovery/v5/en/US/web/-/track/{id}")).await?.1)?;
            // Apple's details have the length, which makes the match surer.
            let from_apple = match v["trackadamid"].as_str().filter(|a| digits(a)) {
                Some(adam) => apple_lookup(http, adam, "us").await.ok().and_then(|v| apple(&v)),
                None => None,
            };
            match from_apple {
                Some(found @ Found::Song(_)) => found,
                _ => Found::Song(shazam_song(&v).context("no song in Shazam's answer")?),
            }
        }
        Item::TikTokVideo { user, id } => {
            let page = match page.take() {
                Some(p) => p,
                None => get(http, &format!("https://www.tiktok.com/@{user}/video/{id}")).await?.1,
            };
            match tiktok_music(&page).context("no sound in TikTok's page")? {
                TikTokMusic::Apple(id) => apple(&apple_lookup(http, &id, "us").await?).context("Apple has no such song")?,
                TikTokMusic::Spotify(id) => Found::Song(spotify_song(http, &id).await?),
                TikTokMusic::Song(t) => Found::Song(t),
                TikTokMusic::Own => Found::NotASong,
            }
        }
        Item::TikTokSound(name) if is_own_sound(&name) => Found::NotASong,
        Item::TikTokSound(name) => Found::Search(name),
        Item::Short(_) => unreachable!("expanded above"),
    })
}

async fn spotify_song(http: &reqwest::Client, id: &str) -> Result<Track> {
    let page = get(http, &format!("https://open.spotify.com/embed/track/{id}")).await?.1;
    spotify_track(&spotify_entity(&page)?).context("no song in Spotify's page")
}

async fn apple_lookup(http: &reqwest::Client, id: &str, country: &str) -> Result<Value> {
    Ok(serde_json::from_str(&get(http, &format!("https://itunes.apple.com/lookup?id={id}&country={country}")).await?.1)?)
}

/// What Spotify's embed page shows, from its page data.
fn spotify_entity(html: &str) -> Result<Value> {
    let json = crate::ytmapi::between(html, r#"<script id="__NEXT_DATA__" type="application/json">"#, "</script>").context("Spotify's page has no data")?;
    let mut v: Value = serde_json::from_str(json)?;
    Ok(v.pointer_mut("/props/pageProps/state/data/entity").context("Spotify's page has no entity")?.take())
}

fn spotify_track(e: &Value) -> Option<Track> {
    let name = e["name"].as_str().or(e["title"].as_str())?.trim();
    let artists: Vec<String> = e["artists"].as_array()?.iter().filter_map(|a| a["name"].as_str()).map(str::trim).filter(|a| !a.is_empty()).map(str::to_owned).collect();
    let duration = e["duration"].as_u64().map(secs);
    let uri = e["uri"].as_str().map(str::to_owned);
    song(name, artists, duration, uri)
}

fn spotify_album(e: &Value) -> Option<Found> {
    let title = e["name"].as_str().or(e["title"].as_str())?.trim();
    let artist = e["subtitle"].as_str()?.trim();
    (!title.is_empty() && !artist.is_empty()).then(|| Found::Album { title: title.to_owned(), artist: artist.to_owned() })
}

/// The song or album in an iTunes Lookup answer.
fn apple(v: &Value) -> Option<Found> {
    let r = v["results"].as_array()?.first()?;
    let artist = r["artistName"].as_str()?.trim();
    match r["wrapperType"].as_str()? {
        "track" => {
            let duration = r["trackTimeMillis"].as_u64().map(secs);
            song(r["trackName"].as_str()?, vec![artist.to_owned()], duration, None).map(Found::Song)
        }
        "collection" => {
            let title = r["collectionName"].as_str()?.trim();
            (!title.is_empty() && !artist.is_empty()).then(|| Found::Album { title: title.to_owned(), artist: artist.to_owned() })
        }
        _ => None,
    }
}

/// Milliseconds to the nearest second, held to what fits.
fn secs(ms: u64) -> u32 {
    u32::try_from(ms.saturating_add(500) / 1000).unwrap_or(u32::MAX)
}

fn shazam_song(v: &Value) -> Option<Track> {
    song(v["title"].as_str()?, vec![v["subtitle"].as_str()?.to_owned()], None, None)
}

enum TikTokMusic {
    /// The song TikTok heard in it, by its id on Apple Music or Spotify.
    Apple(String),
    Spotify(String),
    Song(Track),
    Own,
}

/// The sound a TikTok video's page names.
fn tiktok_music(html: &str) -> Option<TikTokMusic> {
    let json = crate::ytmapi::between(html, r#"<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">"#, "</script>")?;
    let v: Value = serde_json::from_str(json).ok()?;
    let music = &v["__DEFAULT_SCOPE__"]["webapp.video-detail"]["itemInfo"]["itemStruct"]["music"];
    let ids = music["tt2dsp"]["tt_to_dsp_song_infos"].as_array().into_iter().flatten().filter_map(|i| i["SongId"].as_str());
    let mut spotify = None;
    for id in ids {
        if digits(id) {
            return Some(TikTokMusic::Apple(id.to_owned()));
        }
        if spotify_id(id) {
            spotify.get_or_insert_with(|| id.to_owned());
        }
    }
    if let Some(id) = spotify {
        return Some(TikTokMusic::Spotify(id));
    }
    let title = music["title"].as_str()?;
    if music["original"] == true || is_own_sound(title) {
        return Some(TikTokMusic::Own);
    }
    let duration = music["duration"].as_u64().map(|d| u32::try_from(d).unwrap_or(u32::MAX));
    song(title, vec![music["authorName"].as_str()?.to_owned()], duration, None).map(TikTokMusic::Song)
}

fn is_own_sound(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    name.starts_with("original sound") || name.starts_with("son original") || name.starts_with("sonido original")
}

fn song(name: &str, artists: Vec<String>, duration: Option<u32>, uri: Option<String>) -> Option<Track> {
    let name = name.trim();
    let artists: Vec<String> = artists.into_iter().filter(|a| !a.trim().is_empty()).collect();
    (!name.is_empty() && !artists.is_empty()).then(|| Track { name: name.to_owned(), artists, local: false, art: None, duration, uri })
}

// ---------------------------------------------------------------------------- finding

/// What `item` is on YouTube Music: the song or album when one surely is, else a search
/// for it. `None` when the link can't be read or names no song.
pub async fn find(api: &Api, item: &Item, me: bool) -> Result<Option<LinkTo>> {
    let found = match read(&client()?, item).await {
        Ok(found) => found,
        // Offline: said as for any other link.
        Err(e) if e.chain().any(|c| c.downcast_ref::<reqwest::Error>().is_some_and(|r| r.is_connect() || r.is_timeout())) => return Err(e),
        Err(e) => {
            log::info!("music link {item:?}: {e:#}");
            return Ok(None);
        }
    };
    log::info!("music link {item:?}: {found:?}");
    Ok(Some(match found {
        Found::Song(t) => match crate::transfer::search_song(api, &t).await? {
            // In the account's language, as a YouTube Music link's song is.
            Some((hit, true)) => LinkTo::Song(crate::ytm::song(api, &hit.id, me).await.ok().flatten().unwrap_or(hit)),
            _ => LinkTo::Search(crate::transfer::queries(&t).swap_remove(0)),
        },
        Found::Album { title, artist } => {
            let q = format!("{title} {artist}");
            let cards = crate::ytm::search_cards(api, &q, crate::ytm::Filter::Albums, false).await.unwrap_or_default();
            match cards.into_iter().find(|c| same_album(&c.title, &c.subtitle, &title, &artist)) {
                Some(c) => LinkTo::Page(c.target),
                None => LinkTo::Search(q),
            }
        }
        Found::Search(q) => LinkTo::Search(q),
        Found::Playlist(id) => LinkTo::Transfer(id),
        Found::NotASong => return Ok(None),
    }))
}

/// An album result with the title, credited to the artist. Another edition, or a credit
/// that only has the artist's name in it ("Rick Astley Tribute Band"), searches.
fn same_album(hit_title: &str, hit_subtitle: &str, title: &str, artist: &str) -> bool {
    use crate::transfer::norm;
    let (title, artist) = (norm(title), norm(artist));
    if title.is_empty() || artist.is_empty() || norm(hit_title) != title {
        return false;
    }
    // "Album • Rick Astley • 1987": the parts between the dots, one of them the credit as
    // a whole ("Tyler, The Creator & Kali Uchis") or the artist alone in it.
    hit_subtitle.split('•').any(|part| norm(part) == artist || credits(part).any(|a| norm(a) == artist))
}

/// The artists in a credit like "A, B & C" (a name with a comma in it is matched whole above).
fn credits(credit: &str) -> impl Iterator<Item = &str> {
    credit.split([',', '&']).flat_map(|a| a.split(" and ")).flat_map(|a| a.split(" x ")).map(str::trim).filter(|a| !a.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(url: &str) -> Option<Item> {
        match crate::link::parse(url) {
            Some(Link::Elsewhere(i)) => Some(i),
            _ => None,
        }
    }

    #[test]
    fn spotify_links() {
        let track = Some(Item::SpotifyTrack("4PTG3Z6ehGkBFwjybzWkR8".into()));
        for url in [
            "https://open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8",
            "https://open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8?si=1a2b3c4d5e6f",
            "https://open.spotify.com/intl-de/track/4PTG3Z6ehGkBFwjybzWkR8?si=x&context=y",
            "http://open.spotify.com/embed/track/4PTG3Z6ehGkBFwjybzWkR8",
            "open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8",
            "listen: <https://open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8>!",
        ] {
            assert_eq!(item(url), track, "{url}");
        }
        assert_eq!(item("https://open.spotify.com/album/6eUW0wxWtzkFdaEFsTJto6?si=abc"), Some(Item::SpotifyAlbum("6eUW0wxWtzkFdaEFsTJto6".into())));
        assert_eq!(crate::link::parse("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc"), Some(Link::SpotifyPlaylist("37i9dQZF1DXcBWIGoYBM5M".into())));
        assert_eq!(crate::link::parse("https://open.spotify.com/intl-fr/playlist/37i9dQZF1DXcBWIGoYBM5M"), Some(Link::SpotifyPlaylist("37i9dQZF1DXcBWIGoYBM5M".into())));
        assert_eq!(item("https://spotify.link/ZcVGq9dB2Mb"), Some(Item::Short("https://spotify.link/ZcVGq9dB2Mb".into())));
    }

    #[test]
    fn apple_music_links() {
        let song = |id: &str, cc: &str| Some(Item::AppleSong { id: id.into(), country: cc.into() });
        assert_eq!(item("https://music.apple.com/us/album/never-gonna-give-you-up/1559523357?i=1559523359"), song("1559523359", "us"));
        assert_eq!(item("https://music.apple.com/DE/album/never-gonna-give-you-up/1559523357?l=en&i=1559523359"), song("1559523359", "de"));
        assert_eq!(item("https://music.apple.com/gb/song/never-gonna-give-you-up/1559523359"), song("1559523359", "gb"));
        assert_eq!(item("https://music.apple.com/jp/song/1559523359"), song("1559523359", "jp"));
        assert_eq!(item("https://geo.music.apple.com/album/never-gonna-give-you-up/1559523357?i=1559523359&app=music"), song("1559523359", "us"));
        assert_eq!(item("https://music.apple.com/us/album/3-originals/1559523357"), Some(Item::AppleAlbum { id: "1559523357".into(), country: "us".into() }));
        assert_eq!(item("https://music.apple.com/us/album/3-originals/1559523357?i=abc"), Some(Item::AppleAlbum { id: "1559523357".into(), country: "us".into() }));
    }

    #[test]
    fn shazam_links() {
        let shazam = Some(Item::Shazam("5933917".into()));
        assert_eq!(item("https://www.shazam.com/song/5933917/never-gonna-give-you-up"), shazam);
        assert_eq!(item("https://www.shazam.com/track/5933917/never-gonna-give-you-up?referrer=share"), shazam);
        assert_eq!(item("https://shazam.com/de-de/song/5933917/never-gonna-give-you-up"), shazam);
        assert_eq!(item("https://www.shazam.com/en/track/5933917"), shazam);
    }

    #[test]
    fn tiktok_links() {
        assert_eq!(item("https://www.tiktok.com/@scout2015/video/6718335390845095173?is_from_webapp=1&sender_device=pc"), Some(Item::TikTokVideo { user: "scout2015".into(), id: "6718335390845095173".into() }));
        assert_eq!(item("https://m.tiktok.com/@some.one_2/video/6718335390845095173"), Some(Item::TikTokVideo { user: "some.one_2".into(), id: "6718335390845095173".into() }));
        assert_eq!(item("https://www.tiktok.com/music/Never-Gonna-Give-You-Up-6705100960446122754?lang=en"), Some(Item::TikTokSound("Never Gonna Give You Up".into())));
        assert_eq!(item("https://www.tiktok.com/music/%E5%A4%9C%E3%81%AB%E9%A7%86%E3%81%91%E3%82%8B-6812345678901234567"), Some(Item::TikTokSound("夜に駆ける".into())));
        assert_eq!(item("https://vm.tiktok.com/ZMabc123/"), Some(Item::Short("https://vm.tiktok.com/ZMabc123/".into())));
        assert_eq!(item("https://vt.tiktok.com/ZSabc123"), Some(Item::Short("https://vt.tiktok.com/ZSabc123/".into())));
        assert_eq!(item("https://www.tiktok.com/t/ZTabc123/"), Some(Item::Short("https://www.tiktok.com/t/ZTabc123/".into())));
    }

    #[test]
    fn lookalikes_and_other_pages_are_not_links() {
        for url in [
            "https://evil-spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8",
            "https://open.spotify.com.evil.example/track/4PTG3Z6ehGkBFwjybzWkR8",
            "https://evil.example/open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8",
            "https://user@open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8",
            "https://open.spotify.com:8443/track/4PTG3Z6ehGkBFwjybzWkR8",
            "ftp://open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8",
            "spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8",
            "https://open.spotify.com/track/short",
            "https://open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8/extra",
            "https://open.spotify.com/artist/0gxyHStUsqpMadRV0Di1Qt",
            "https://open.spotify.com/",
            "https://spotify.link/",
            "https://spotify.link/a/b",
            "https://music.apple.com.evil.example/us/song/x/1559523359",
            "https://notmusic.apple.com/us/song/x/1559523359",
            "https://music.apple.com/us/artist/rick-astley/669771",
            "https://music.apple.com/us/song/x/notanid",
            "https://music.apple.com/us/album/a/b/c/1559523357",
            "https://evilshazam.com/song/5933917/x",
            "https://www.shazam.com/artist/5933917/x",
            "https://www.shazam.com/song/abc/x",
            "https://tiktok.com.evil.example/@a/video/6718335390845095173",
            "https://www.tiktok.com/@a/video/notanid",
            "https://www.tiktok.com/@/video/6718335390845095173",
            "https://www.tiktok.com/music/no-id",
            "https://www.tiktok.com/foryou",
            "https://vm.tiktok.com/",
            "https://vm.tiktok.com/../../etc",
            "https://evil.tiktok.com/ZMabc123/",
        ] {
            assert_eq!(item(url), None, "{url}");
        }
    }

    #[test]
    fn only_the_services_are_asked() {
        let ok = |u: &str| allowed(&reqwest::Url::parse(u).unwrap());
        assert!(ok("https://open.spotify.com/embed/track/4PTG3Z6ehGkBFwjybzWkR8"));
        assert!(ok("https://itunes.apple.com/lookup?id=1"));
        assert!(ok("https://www.tiktok.com/@a/video/1"));
        for u in ["http://open.spotify.com/", "https://open.spotify.com:444/", "https://a@open.spotify.com/", "https://spotify.com/", "https://127.0.0.1/", "https://localhost/", "https://open.spotify.com.evil.example/"] {
            assert!(!ok(u), "{u}");
        }
        for ip in ["127.0.0.1", "10.1.2.3", "192.168.0.1", "172.16.5.4", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "fd00::1", "fe80::1", "::ffff:192.168.0.1"] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["151.101.1.1", "17.253.144.10", "2a04:4e42::1"] {
            assert!(public(ip.parse().unwrap()), "{ip}");
        }
    }

    fn track(name: &str, artists: &[&str], duration: Option<u32>) -> Track {
        Track { name: name.into(), artists: artists.iter().map(|a| a.to_string()).collect(), local: false, art: None, duration, uri: None }
    }

    #[test]
    fn spotify_pages() {
        let page = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"type":"track","name":"Never Gonna Give You Up","uri":"spotify:track:4PTG3Z6ehGkBFwjybzWkR8","title":"Never Gonna Give You Up","artists":[{"name":"Rick Astley","uri":"spotify:artist:0gxyHStUsqpMadRV0Di1Qt"}],"duration":213573}}}}}}</script></html>"#;
        let mut want = track("Never Gonna Give You Up", &["Rick Astley"], Some(214));
        want.uri = Some("spotify:track:4PTG3Z6ehGkBFwjybzWkR8".into());
        let got = spotify_track(&spotify_entity(page).unwrap()).unwrap();
        assert_eq!((got.name, got.artists, got.duration, got.uri), (want.name, want.artists, want.duration, want.uri));

        let album = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"type":"album","name":"Whenever You Need Somebody","subtitle":"Rick Astley","trackList":[]}}}}}}</script>"#;
        assert_eq!(spotify_album(&spotify_entity(album).unwrap()), Some(Found::Album { title: "Whenever You Need Somebody".into(), artist: "Rick Astley".into() }));
        assert!(spotify_entity("<html>Page not found</html>").is_err());
        // Data in another shape is an error, not a panic.
        for data in ["[1]", r#"{"props":"x"}"#, r#"{"props":{"pageProps":{"state":{"data":null}}}}"#] {
            assert!(spotify_entity(&format!(r#"<script id="__NEXT_DATA__" type="application/json">{data}</script>"#)).is_err(), "{data}");
        }
        assert_eq!((secs(213_573), secs(499), secs(u64::MAX)), (214, 0, u32::MAX));
        assert!(spotify_track(&serde_json::json!({"name": "x", "artists": []})).is_none());
    }

    #[test]
    fn apple_answers() {
        let song: Value = serde_json::from_str(r#"{"resultCount":1,"results":[{"wrapperType":"track","kind":"song","artistName":"Rick Astley","collectionName":"3 Originals","trackName":"Never Gonna Give You Up","trackTimeMillis":213573}]}"#).unwrap();
        match apple(&song) {
            Some(Found::Song(t)) => assert_eq!((t.name.as_str(), t.artists, t.duration), ("Never Gonna Give You Up", vec!["Rick Astley".to_owned()], Some(214))),
            other => panic!("{other:?}"),
        }
        let album: Value = serde_json::from_str(r#"{"resultCount":1,"results":[{"wrapperType":"collection","collectionType":"Album","artistName":"Rick Astley","collectionName":"3 Originals"}]}"#).unwrap();
        assert_eq!(apple(&album), Some(Found::Album { title: "3 Originals".into(), artist: "Rick Astley".into() }));
        assert_eq!(apple(&serde_json::json!({"resultCount": 0, "results": []})), None);
    }

    #[test]
    fn shazam_answers() {
        let v = serde_json::json!({"key": "5198480", "title": "Stairway to Heaven", "subtitle": "Led Zeppelin", "trackadamid": "580708180"});
        let t = shazam_song(&v).unwrap();
        assert_eq!((t.name.as_str(), t.artists), ("Stairway to Heaven", vec!["Led Zeppelin".to_owned()]));
        assert!(shazam_song(&serde_json::json!({})).is_none());
    }

    fn tiktok_page(music: Value) -> String {
        let data = serde_json::json!({"__DEFAULT_SCOPE__": {"webapp.app-context": {}, "webapp.video-detail": {"itemInfo": {"itemStruct": {"id": "1", "music": music}}}}});
        format!(r#"<html><script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">{data}</script></html>"#)
    }

    #[test]
    fn tiktok_pages() {
        // What TikTok heard comes first, even under an "original sound".
        let heard = serde_json::json!({"id": "6689804660171082501", "title": "original sound", "authorName": "tiff", "original": true, "duration": 10,
            "tt2dsp": {"tt_to_dsp_song_infos": [{"Platform": 3, "SongId": "0pDm4yIa48J2C8pEP7XWJO"}, {"Platform": 1, "SongId": "1196431693"}]}});
        assert!(matches!(tiktok_music(&tiktok_page(heard)), Some(TikTokMusic::Apple(id)) if id == "1196431693"));
        let spotify_only = serde_json::json!({"title": "x", "authorName": "y", "tt2dsp": {"tt_to_dsp_song_infos": [{"SongId": "0pDm4yIa48J2C8pEP7XWJO"}]}});
        assert!(matches!(tiktok_music(&tiktok_page(spotify_only)), Some(TikTokMusic::Spotify(id)) if id == "0pDm4yIa48J2C8pEP7XWJO"));
        let named = serde_json::json!({"title": "Never Gonna Give You Up", "authorName": "Rick Astley", "original": false, "duration": 60});
        match tiktok_music(&tiktok_page(named)) {
            Some(TikTokMusic::Song(t)) => assert_eq!((t.name.as_str(), t.artists, t.duration), ("Never Gonna Give You Up", vec!["Rick Astley".to_owned()], Some(60))),
            _ => panic!("no song"),
        }
        let own = serde_json::json!({"title": "original sound - tiff", "authorName": "tiff", "original": true});
        assert!(matches!(tiktok_music(&tiktok_page(own)), Some(TikTokMusic::Own)));
        assert!(tiktok_music("<html><title>TikTok - Make Your Day</title></html>").is_none());
        assert!(is_own_sound("Original Sound - someone") && !is_own_sound("Originally"));
    }

    #[test]
    fn albums_found_by_title_and_artist() {
        assert!(same_album("Whenever You Need Somebody", "Album • Rick Astley • 1987", "Whenever You Need Somebody", "Rick Astley"));
        assert!(same_album("RŮDE", "Album • Tyler, The Creator & Kali Uchis", "Rude", "Tyler, The Creator & Kali Uchis"));
        assert!(!same_album("Whenever You Need Somebody (Deluxe)", "Album • Rick Astley", "Whenever You Need Somebody", "Rick Astley"));
        assert!(!same_album("Whenever You Need Somebody", "Album • Rick Astley Tribute Band", "Whenever You Need Somebody", "Someone Else"));
        assert!(!same_album("Whenever You Need Somebody", "Album • Rick Astley Tribute Band • 2020", "Whenever You Need Somebody", "Rick Astley"));
        assert!(!same_album("Whenever You Need Somebody", "Album • The Rick Astley Experience", "Whenever You Need Somebody", "Rick Astley"));
        assert!(same_album("Whenever You Need Somebody", "Album • Rick Astley & Friends • 2020", "Whenever You Need Somebody", "Rick Astley"));
        assert!(same_album("Collab", "EP • Rick Astley, Someone", "Collab", "Someone"));
    }

    /// Each service's real link, read and matched: `cargo test -- --ignored music_links_live --nocapture`
    #[tokio::test]
    #[ignore]
    async fn music_links_live() {
        let dir = std::env::temp_dir().join("ytm-music-links-live");
        let api = Api::new(&dir);
        for url in [
            "https://open.spotify.com/track/4PTG3Z6ehGkBFwjybzWkR8?si=abc",
            "https://open.spotify.com/intl-de/album/6eUW0wxWtzkFdaEFsTJto6",
            "https://music.apple.com/us/album/never-gonna-give-you-up/1559523357?i=1559523359",
            "https://music.apple.com/us/album/3-originals/1559523357",
            "https://www.shazam.com/track/5933917/stairway-to-heaven",
            "https://www.tiktok.com/@scout2015/video/6718335390845095173",
            "https://www.tiktok.com/music/Never-Gonna-Give-You-Up-6705100960446122754",
            "https://spotify.link/ZcVGq9dB2Mb",
        ] {
            let Some(Link::Elsewhere(item)) = crate::link::parse(url) else { panic!("{url}") };
            let read = read(&client().unwrap(), &item).await;
            let found = find(&api, &item, false).await;
            let found = match found {
                Ok(Some(LinkTo::Song(t))) => format!("song {} - {} ({})", t.title, t.artist_line(), t.id),
                Ok(Some(LinkTo::Page(target))) => format!("page {target:?}"),
                Ok(Some(LinkTo::Search(q))) => format!("search {q:?}"),
                Ok(Some(LinkTo::Transfer(id))) => format!("transfer {id}"),
                Ok(Some(LinkTo::InList(..))) => "in list".to_owned(),
                Ok(None) => "nothing".to_owned(),
                Err(e) => format!("error {e:#}"),
            };
            println!("{url}\n  read: {read:?}\n  -> {found}");
        }
    }
}
