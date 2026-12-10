//! Links to YouTube Music and YouTube, pasted into the app.

use crate::model::Target;

/// Supported external music platforms whose public song/album/playlist links can be matched on YouTube Music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalPlatform {
    Spotify,
    AppleMusic,
    Deezer,
    SoundCloud,
    Tidal,
    Bandcamp,
}

impl ExternalPlatform {
    pub fn name(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::AppleMusic => "Apple Music",
            Self::Deezer => "Deezer",
            Self::SoundCloud => "SoundCloud",
            Self::Tidal => "Tidal",
            Self::Bandcamp => "Bandcamp",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// A song or video, perhaps as one of a playlist's; `start`: the seconds in it starts at.
    Song { id: String, list: Option<String>, start: Option<u32> },
    Page(Target),
    /// Only YouTube Music knows what this address stands for (`ytm::resolve`).
    Resolve(String),
    /// A jam's code.
    Jam(String),
    /// A song, album, or playlist link on another music platform to match on YouTube Music.
    External { url: String, platform: ExternalPlatform },
}

/// The first link in `text`.
pub fn parse(text: &str) -> Option<Link> {
    text.split_whitespace().find_map(parse_one)
}

/// Extract a playlist/album/external link from `text`, keeping `list=RD…` radio/mix lists
/// even on `watch?v=…&list=RD…` URLs and falling back to a song's `RD<id>` mix if needed.
pub fn playlist_from_url(text: &str) -> Option<Link> {
    for word in text.split_whitespace() {
        if let Some(link) = extract_youtube_list(word) {
            return Some(link);
        }
    }
    match parse(text)? {
        Link::Song { list: Some(list_id), .. } => Some(playlist(&list_id)),
        Link::Song { id, list: None, .. } => Some(playlist(&format!("RD{id}"))),
        other => Some(other),
    }
}

/// Extract any `list=` query parameter from a YouTube / YouTube Music / youtu.be URL,
/// including dynamic `RD…` mixes on `watch?v=…&list=RD…&start_radio=1`.
fn extract_youtube_list(word: &str) -> Option<Link> {
    let word = word.trim_matches(['<', '>', '(', ')', '"', '\'', ',', '.', '!', ';']);
    let rest = match word.split_once("://") {
        Some((scheme, rest)) => (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")).then_some(rest)?,
        None => word,
    };
    let rest = rest.split('#').next()?;
    let (address, query) = rest.split_once('?')?;
    let (host, _) = address.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").or(host.strip_prefix("m.")).unwrap_or(&host);
    if !matches!(host, "youtube.com" | "music.youtube.com" | "youtu.be") {
        return None;
    }
    let list = query.split('&').find_map(|p| p.strip_prefix("list=")).filter(|id| is_id(id))?;
    Some(playlist(list))
}

/// The first link pasted among `events`.
pub fn pasted(events: &[egui::Event]) -> Option<Link> {
    events.iter().find_map(|e| if let egui::Event::Paste(text) = e { parse(text) } else { None })
}

fn parse_one(word: &str) -> Option<Link> {
    let word = word.trim_matches(['<', '>', '(', ')', '"', '\'', ',', '.', '!', ';']);
    if let Some(code) = crate::deeplink::parse(word) {
        return Some(Link::Jam(code));
    }
    if let Some(id) = word.strip_prefix("spotify:playlist:").filter(|id| is_id(id)) {
        return Some(Link::External { url: format!("https://open.spotify.com/playlist/{id}"), platform: ExternalPlatform::Spotify });
    }
    if let Some(id) = word.strip_prefix("spotify:track:").filter(|id| is_id(id)) {
        return Some(Link::External { url: format!("https://open.spotify.com/track/{id}"), platform: ExternalPlatform::Spotify });
    }
    if let Some(id) = word.strip_prefix("spotify:album:").filter(|id| is_id(id)) {
        return Some(Link::External { url: format!("https://open.spotify.com/album/{id}"), platform: ExternalPlatform::Spotify });
    }
    let rest = match word.split_once("://") {
        Some((scheme, rest)) => (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")).then_some(rest)?,
        None => word,
    };
    let rest = rest.split('#').next()?;
    let (address, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = address.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").or(host.strip_prefix("m.")).unwrap_or(&host);
    if let Some(ext) = parse_external(host, path, rest) {
        return Some(ext);
    }
    let mut path = path.split('/');
    let (first, second) = (path.next()?, path.next().unwrap_or(""));
    let param = |name: &str| query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='));
    let list = param("list").filter(|id| is_id(id));
    let start = param("t").and_then(seconds);
    match (host, first) {
        ("youtu.be", id) => song(id, list, start),
        ("youtube.com" | "music.youtube.com", "watch") if param("v").is_some() => song(param("v")?, list, start),
        ("youtube.com" | "music.youtube.com", "watch" | "playlist") => list.map(playlist),
        ("youtube.com" | "music.youtube.com", "shorts" | "live" | "embed") => song(second, None, start),
        ("youtube.com" | "music.youtube.com", "browse" | "channel") => page(second).map(Link::Page),
        ("youtube.com" | "music.youtube.com", handle) if handle.len() > 1 && handle.starts_with('@') => Some(Link::Resolve(format!("https://music.youtube.com/{handle}"))),
        _ => None,
    }
}

/// The page of a browse id.
pub fn page(id: &str) -> Option<Target> {
    if !is_id(id) {
        return None;
    }
    let owned = id.to_owned();
    match id {
        _ if id.starts_with("MPRE") => Some(Target::Album(owned)),
        _ if id.starts_with("UC") => Some(Target::Artist(owned)),
        _ if id.starts_with("MPSP") => Some(Target::Playlist(owned)),
        _ => id.strip_prefix("VL").map(|list| Target::Playlist(list.to_owned())),
    }
}

/// What a playlist's id is a link to.
pub fn playlist(id: &str) -> Link {
    // An album's own list.
    if id.starts_with("OLAK5uy_") {
        return Link::Resolve(format!("https://music.youtube.com/playlist?list={id}"));
    }
    Link::Page(Target::Playlist(id.strip_prefix("VL").unwrap_or(id).to_owned()))
}

/// A link's start time, as YouTube writes it: `90`, `90s`, `1m30s`, `1h2m3s`.
fn seconds(t: &str) -> Option<u32> {
    let (mut rest, mut total) = (t, 0u32);
    for (unit, scale) in [('h', 3600), ('m', 60), ('s', 1)] {
        if let Some((n, after)) = rest.split_once(unit) {
            total = total.checked_add(n.parse::<u32>().ok()?.checked_mul(scale)?)?;
            rest = after;
        }
    }
    if !rest.is_empty() {
        total = total.checked_add(rest.parse().ok()?)?;
    }
    (total > 0).then_some(total)
}

fn song(id: &str, list: Option<&str>, start: Option<u32>) -> Option<Link> {
    // Radios and mixes (other RD lists) and Liked Music are whoever's copied the link.
    let list = list.filter(|l| ["PL", "OLAK5uy_", "RDCLAK5uy_"].iter().any(|kind| l.starts_with(kind)));
    (id.len() == 11 && is_id(id)).then(|| Link::Song { id: id.to_owned(), list: list.map(str::to_owned), start })
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn parse_external(host: &str, path: &str, rest: &str) -> Option<Link> {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    let https = || format!("https://{rest}");
    match host {
        "open.spotify.com" => {
            let trimmed: Vec<&str> = parts.into_iter().filter(|p| !p.starts_with("intl-")).collect();
            match trimmed[..] {
                ["playlist", id] if is_id(id) => Some(Link::External { url: format!("https://open.spotify.com/playlist/{id}"), platform: ExternalPlatform::Spotify }),
                ["track", id] if is_id(id) => Some(Link::External { url: format!("https://open.spotify.com/track/{id}"), platform: ExternalPlatform::Spotify }),
                ["album", id] if is_id(id) => Some(Link::External { url: format!("https://open.spotify.com/album/{id}"), platform: ExternalPlatform::Spotify }),
                _ => None,
            }
        }
        "spotify.link" | "spoti.fi" => Some(Link::External { url: https(), platform: ExternalPlatform::Spotify }),
        "music.apple.com" | "itunes.apple.com" => {
            let has_kind = parts.iter().any(|p| matches!(*p, "playlist" | "album" | "song"));
            has_kind.then(|| Link::External { url: https(), platform: ExternalPlatform::AppleMusic })
        }
        "deezer.com" | "deezer.page.link" | "link.deezer.com" => {
            let ok = host != "deezer.com" || parts.iter().any(|p| matches!(*p, "playlist" | "album" | "track"));
            ok.then(|| Link::External { url: https(), platform: ExternalPlatform::Deezer })
        }
        "soundcloud.com" | "on.soundcloud.com" => {
            // Skip top-level site pages like /discover, /search, /stream, /you.
            let ok = host == "on.soundcloud.com"
                || (parts.len() >= 2 && !matches!(parts[0], "discover" | "search" | "stream" | "you" | "settings" | "upload"));
            ok.then(|| Link::External { url: https(), platform: ExternalPlatform::SoundCloud })
        }
        "tidal.com" | "listen.tidal.com" => {
            let has_kind = parts.iter().any(|p| matches!(*p, "playlist" | "album" | "track"));
            has_kind.then(|| Link::External { url: https(), platform: ExternalPlatform::Tidal })
        }
        h if h.ends_with(".bandcamp.com") && h.len() > ".bandcamp.com".len() => {
            let ok = matches!(parts.first().copied(), Some("album" | "track")) && parts.len() >= 2;
            ok.then(|| Link::External { url: https(), platform: ExternalPlatform::Bandcamp })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song_link(id: &str, list: Option<&str>) -> Option<Link> {
        Some(Link::Song { id: id.into(), list: list.map(str::to_owned), start: None })
    }

    #[test]
    fn songs_and_videos() {
        for url in [
            "https://music.youtube.com/watch?v=lYBUbBu4W08",
            "https://music.youtube.com/watch?si=abc&v=lYBUbBu4W08&feature=share#x",
            "http://www.youtube.com/watch?v=lYBUbBu4W08&t=",
            "HTTPS://M.YouTube.com/watch?v=lYBUbBu4W08",
            "youtu.be/lYBUbBu4W08?si=abc",
            "https://www.youtube.com/shorts/lYBUbBu4W08",
            "https://youtube.com/live/lYBUbBu4W08?feature=share",
            "  <https://youtu.be/lYBUbBu4W08>\n",
            "listen to this: https://youtu.be/lYBUbBu4W08, it's good",
        ] {
            assert_eq!(parse(url), song_link("lYBUbBu4W08", None), "{url}");
        }
    }

    #[test]
    fn a_song_keeps_the_playlist_its_link_names_but_not_a_radio() {
        assert_eq!(parse("https://music.youtube.com/watch?v=lYBUbBu4W08&list=PLabc_-1"), song_link("lYBUbBu4W08", Some("PLabc_-1")));
        assert_eq!(parse("https://youtu.be/lYBUbBu4W08?list=OLAK5uy_abc"), song_link("lYBUbBu4W08", Some("OLAK5uy_abc")));
        for list in ["RDAMVMlYBUbBu4W08", "RDMM", "LM", "PL%2F..", ""] {
            assert_eq!(parse(&format!("https://music.youtube.com/watch?v=lYBUbBu4W08&list={list}")), song_link("lYBUbBu4W08", None), "{list}");
        }
    }

    #[test]
    fn a_song_starts_where_its_link_says() {
        let at = |url: &str| match parse(url) {
            Some(Link::Song { start, .. }) => start,
            other => panic!("{url}: {other:?}"),
        };
        assert_eq!(at("https://youtu.be/lYBUbBu4W08?t=90"), Some(90));
        assert_eq!(at("https://youtu.be/lYBUbBu4W08?si=abc&t=90s"), Some(90));
        assert_eq!(at("https://music.youtube.com/watch?v=lYBUbBu4W08&t=1m30s"), Some(90));
        assert_eq!(at("https://www.youtube.com/watch?v=lYBUbBu4W08&t=1h2m3s&list=PLabc"), Some(3723));
        assert_eq!(at("https://www.youtube.com/shorts/lYBUbBu4W08?t=5"), Some(5));
        for t in ["", "0", "0s", "abc", "1x", "1s1m", "m", "-5", "99999999999"] {
            assert_eq!(at(&format!("https://youtu.be/lYBUbBu4W08?t={t}")), None, "{t}");
        }
    }

    #[test]
    fn pages() {
        let page = |t| Some(Link::Page(t));
        assert_eq!(parse("https://music.youtube.com/playlist?list=PLabc&si=x"), page(Target::Playlist("PLabc".into())));
        assert_eq!(parse("https://music.youtube.com/playlist?list=VLPLabc"), page(Target::Playlist("PLabc".into())));
        assert_eq!(parse("https://www.youtube.com/watch?list=PLabc"), page(Target::Playlist("PLabc".into())));
        assert_eq!(parse("https://music.youtube.com/browse/VLPLabc"), page(Target::Playlist("PLabc".into())));
        assert_eq!(parse("https://music.youtube.com/browse/MPREb_abc"), page(Target::Album("MPREb_abc".into())));
        assert_eq!(parse("https://music.youtube.com/channel/UCabc"), page(Target::Artist("UCabc".into())));
    }

    #[test]
    fn addresses_to_resolve() {
        let resolve = |s: &str| Some(Link::Resolve(s.into()));
        assert_eq!(parse("https://www.youtube.com/@RickAstleyYT/videos"), resolve("https://music.youtube.com/@RickAstleyYT"));
        assert_eq!(parse("https://music.youtube.com/playlist?list=OLAK5uy_abc"), resolve("https://music.youtube.com/playlist?list=OLAK5uy_abc"));
    }

    #[test]
    fn jams() {
        assert_eq!(parse("ytm-rs://jam/ABC234"), Some(Link::Jam("ABC234".into())));
        assert_eq!(parse("https://grapedjuice.github.io/ytm-rs/jam/?c=abc234"), Some(Link::Jam("ABC234".into())));
    }

    #[test]
    fn spotify_playlists() {
        let expected = Some(Link::External {
            url: "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M".into(),
            platform: ExternalPlatform::Spotify,
        });
        for url in [
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M",
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc123",
            "https://open.spotify.com/intl-de/playlist/37i9dQZF1DXcBWIGoYBM5M",
            "open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M",
            "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
        ] {
            assert_eq!(parse(url), expected, "{url}");
        }
        assert_eq!(
            parse("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT"),
            Some(Link::External { url: "https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT".into(), platform: ExternalPlatform::Spotify })
        );
        assert_eq!(
            parse("https://open.spotify.com/album/4LH4d3cOWNNsVw41Gqt2kv"),
            Some(Link::External { url: "https://open.spotify.com/album/4LH4d3cOWNNsVw41Gqt2kv".into(), platform: ExternalPlatform::Spotify })
        );
    }

    #[test]
    fn external_platforms_and_watch_radio_playlist_urls() {
        assert_eq!(
            playlist_from_url("https://www.youtube.com/watch?v=5dPwBWvmcbQ&list=RD5dPwBWvmcbQ&start_radio=1"),
            Some(Link::Page(Target::Playlist("RD5dPwBWvmcbQ".into())))
        );
        assert_eq!(
            playlist_from_url("https://youtu.be/5dPwBWvmcbQ?list=PLabc123"),
            Some(Link::Page(Target::Playlist("PLabc123".into())))
        );
        assert_eq!(
            playlist_from_url("https://www.youtube.com/watch?v=5dPwBWvmcbQ"),
            Some(Link::Page(Target::Playlist("RD5dPwBWvmcbQ".into())))
        );
        assert_eq!(
            parse("https://music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb"),
            Some(Link::External {
                url: "https://music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb".into(),
                platform: ExternalPlatform::AppleMusic,
            })
        );
        assert_eq!(
            parse("https://www.deezer.com/en/playlist/908622995"),
            Some(Link::External { url: "https://www.deezer.com/en/playlist/908622995".into(), platform: ExternalPlatform::Deezer })
        );
        assert_eq!(
            parse("https://soundcloud.com/rick-astley-official/never-gonna-give-you-up-4"),
            Some(Link::External {
                url: "https://soundcloud.com/rick-astley-official/never-gonna-give-you-up-4".into(),
                platform: ExternalPlatform::SoundCloud,
            })
        );
        assert_eq!(
            parse("https://tidal.com/browse/album/123456"),
            Some(Link::External { url: "https://tidal.com/browse/album/123456".into(), platform: ExternalPlatform::Tidal })
        );
        assert_eq!(
            parse("https://artist.bandcamp.com/album/demo"),
            Some(Link::External { url: "https://artist.bandcamp.com/album/demo".into(), platform: ExternalPlatform::Bandcamp })
        );
    }

    #[test]
    fn a_link_among_what_was_pasted() {
        let paste = |t: &str| egui::Event::Paste(t.into());
        assert_eq!(pasted(&[paste("some words"), egui::Event::Copy, paste("see youtu.be/lYBUbBu4W08")]), song_link("lYBUbBu4W08", None));
        assert_eq!(pasted(&[paste("some words"), egui::Event::Text("youtu.be/lYBUbBu4W08".into())]), None);
        assert_eq!(parse("listen to this: https://youtu.be/lYBUbBu4W08!"), song_link("lYBUbBu4W08", None));
    }

    #[test]
    fn anything_else_is_a_search() {
        for text in [
            "",
            "never gonna give you up",
            "youtube.com",
            "https://music.youtube.com/",
            "https://music.youtube.com/watch?v=tooshort",
            "https://music.youtube.com/watch?v=lYBUbBu4W0%2F",
            "https://music.youtube.com/browse/FEmusic_home",
            "https://music.youtube.com/channel/UC../x",
            "https://music.youtube.com/@",
            "https://youtube.com.evil.example/watch?v=lYBUbBu4W08",
            "https://evil.example/music.youtube.com/watch?v=lYBUbBu4W08",
            "https://user@evil.example/watch?v=lYBUbBu4W08",
            "ftp://music.youtube.com/watch?v=lYBUbBu4W08",
            "file:///music.youtube.com/watch?v=lYBUbBu4W08",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
