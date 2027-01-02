//! YouTube Music pages and actions, read from the InnerTube responses music.youtube.com
//! itself gets (see `ytmapi.rs` for the transport): home feed, search, albums,
//! playlists, artists, radio, charts, the library, and edits to it.

use std::collections::HashSet;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use serde_json::{Value, json};

use crate::backend::{ArtistPage, ArtistReleaseLoad, ArtistReleasePage, ArtistReleaseShelf, ArtistReleaseSource, Collection};
use crate::model::{BrowseLink, Card, Chip, Link, RadioChip, Shelf, ShelfKind, Target, Thumb, Track};
use crate::ytmapi::Api;
use crate::webmusic::Session;

pub struct HomePage {
    pub chips: Vec<Chip>,
    pub shelves: Vec<Shelf>,
    pub continuation: Option<String>,
    /// Parsed with music videos kept in (Show music videos on Home), so one asked for
    /// before the switch changed is told apart.
    pub videos: bool,
}

/// `videos`: Show music videos on Home as it was when Home was asked for, so the page is
/// told apart from one asked for after the switch changed.
pub async fn home(api: &Api, params: Option<&str>, auth: bool, videos: bool) -> anyhow::Result<HomePage> {
    let mut body = json!({ "browseId": "FEmusic_home" });
    if let Some(p) = params {
        body["params"] = json!(p);
    }
    Ok(parse_home_with(&api.call("browse", body, auth).await?, videos))
}

/// Whether podcasts are shown (Settings › Playback › Show podcasts). Off, the app is as
/// it was before it knew of them: no Podcasts chip on Home, and shows and episodes are
/// left out wherever YouTube Music lists them.
static PODCASTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_podcasts(on: bool) {
    PODCASTS.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn podcasts() -> bool {
    PODCASTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// A podcast show's page id is "MPSP" and its playlist's id. It's kept whole as the
/// playlist's id here, since the show's page is what lists its episodes; this is the
/// playlist id itself, for what YouTube takes that by (saving it, sharing it).
pub fn list_id(id: &str) -> &str {
    id.strip_prefix(SHOW_PREFIX).unwrap_or(id)
}

const SHOW_PREFIX: &str = "MPSP";

/// A podcast show's page: what an episode names where a song names its artist.
pub fn is_show(id: &str) -> bool {
    id.starts_with(SHOW_PREFIX)
}

/// A podcast episode: its show stands where a song's artist does.
pub fn is_episode(t: &Track) -> bool {
    t.artists.iter().any(|a| a.id.as_deref().is_some_and(is_show))
}

fn parse_home_with(v: &Value, include_videos: bool) -> HomePage {
    let sec = &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"];
    let chips = arr(&sec["header"]["chipCloudRenderer"]["chips"])
        .iter()
        .map(|c| &c["chipCloudChipRenderer"])
        .filter(|c| podcasts() || !podcasts_chip(c))
        .filter_map(|c| {
            let selected = c["isSelected"].as_bool().unwrap_or(false);
            // A selected chip's own endpoint re-selects it; deselecting returns to the default feed.
            let ep = if selected { &c["onDeselectedCommand"] } else { &c["navigationEndpoint"] };
            Some(Chip { title: text(&c["text"])?, params: ep["browseEndpoint"]["params"].as_str().map(str::to_owned), selected })
        })
        .collect();
    HomePage { chips, shelves: shelves(&sec["contents"], include_videos), continuation: continuation(sec), videos: include_videos }
}

/// Home's Podcasts chip: by its title in English, and in any language by what it selects.
/// Its params are `ggNC` and then one 6-byte entry a chip, in base64 8 characters each:
/// `SgQIDBAD` is chip 12, Podcasts, selected.
fn podcasts_chip(c: &Value) -> bool {
    let params = c["navigationEndpoint"]["browseEndpoint"]["params"].as_str().unwrap_or_default();
    text(&c["text"]).as_deref() == Some("Podcasts") || params.strip_prefix("ggNC").is_some_and(|p| p.as_bytes().chunks(8).any(|e| e == b"SgQIDBAD"))
}

/// `videos` as for [`home`]: as it was when the next page was asked for.
pub async fn home_more(api: &Api, token: &str, auth: bool, videos: bool) -> anyhow::Result<HomePage> {
    Ok(parse_home_more(&api.call("browse", json!({ "continuation": token }), auth).await?, videos))
}

fn parse_home_more(v: &Value, videos: bool) -> HomePage {
    let sec = &v["continuationContents"]["sectionListContinuation"];
    HomePage { chips: vec![], shelves: shelves(&sec["contents"], videos), continuation: continuation(sec), videos }
}

// --------------------------------------------------------------- listen again

/// The page the Listen again shelf's More button opens, whatever its title's language.
pub const LISTEN_AGAIN: &str = "FEmusic_listen_again";

/// Listen again's own page: the longer list of songs, albums and playlists its Home shelf's
/// More button opens, a page at a time.
pub struct ListenAgainPage {
    pub cards: Vec<Card>,
    pub continuation: Option<String>,
}

/// Listen again's first page. `params`: the ones its More link carries, if any.
pub async fn listen_again(api: &Api, params: Option<&str>, auth: bool) -> anyhow::Result<ListenAgainPage> {
    let mut body = json!({ "browseId": LISTEN_AGAIN });
    if let Some(params) = params {
        body["params"] = json!(params);
    }
    parse_listen_again(&api.call("browse", body, auth).await?)
}

/// The page after `token` of Listen again's own page.
pub async fn listen_again_more(api: &Api, token: &str, auth: bool) -> anyhow::Result<ListenAgainPage> {
    let v = api.call("browse", json!({ "continuation": token }), auth).await?;
    let (items, continuation) = grid_continuation_items(&v).unwrap_or_default();
    Ok(ListenAgainPage { cards: listen_again_cards(items), continuation })
}

/// Listen again's list is one grid of cards (songs, albums and playlists) in the page's
/// section list. Its next page is the grid's continuation. The grid can come in either form
/// its Home shelf does (see [`shelf_with`] and [`grid_shelf`]). A page in neither is an
/// error, not an empty list.
fn parse_listen_again(v: &Value) -> anyhow::Result<ListenAgainPage> {
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let mut page = ListenAgainPage { cards: Vec::new(), continuation: None };
    let mut empty = false;
    // A section can be wrapped, as the note on an empty page is.
    for s in sections.iter().flat_map(|s| std::iter::once(s).chain(arr(&s["itemSectionRenderer"]["contents"]))) {
        empty |= !s["messageRenderer"].is_null();
        for (grid, items) in [("gridRenderer", "items"), ("musicGridCarouselShelfViewModel", "contents"), ("musicCarouselShelfRenderer", "contents")] {
            let Some(items) = s[grid][items].as_array() else { continue };
            empty |= items.is_empty();
            page.cards.extend(listen_again_cards(items));
            page.continuation = page.continuation.or_else(|| continuation(&s[grid])).or_else(|| item_token(items));
        }
    }
    anyhow::ensure!(empty || !page.cards.is_empty() || page.continuation.is_some(), "Listen again came in a form that can't be read");
    Ok(page)
}

/// Listen again's cards, in either form YouTube Music sends them.
fn listen_again_cards(items: &[Value]) -> Vec<Card> {
    items.iter().filter_map(|i| two_row(&i["musicTwoRowItemRenderer"]).or_else(|| lockup_card(&i["lockupViewModel"]))).collect()
}

// --------------------------------------------------------------- moods & genres

/// A group of Explore's Moods & genres ("Moods & moments", "Genres").
pub struct MoodGroup {
    pub title: String,
    pub moods: Vec<Mood>,
}

/// One of its categories: its browse params, and the colour of its stripe (ARGB).
pub struct Mood {
    pub title: String,
    pub params: String,
    pub color: u32,
}

/// A category's page: shelves of playlists.
pub struct MoodPage {
    pub params: String,
    pub title: String,
    pub shelves: Vec<Shelf>,
}

pub async fn moods(api: &Api, auth: bool) -> anyhow::Result<Vec<MoodGroup>> {
    Ok(parse_moods(&api.call("browse", json!({ "browseId": "FEmusic_moods_and_genres" }), auth).await?))
}

fn parse_moods(v: &Value) -> Vec<MoodGroup> {
    let sec = &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"];
    arr(&sec["contents"])
        .iter()
        .filter_map(|s| {
            let g = &s["gridRenderer"];
            let title = text(&g["header"]["gridHeaderRenderer"]["title"])?;
            let moods: Vec<Mood> = arr(&g["items"])
                .iter()
                .filter_map(|i| {
                    let b = &i["musicNavigationButtonRenderer"];
                    let params = b["clickCommand"]["browseEndpoint"]["params"].as_str()?.to_owned();
                    Some(Mood { title: text(&b["buttonText"])?, params, color: b["solid"]["leftStripeColor"].as_u64().unwrap_or(0) as u32 })
                })
                .collect();
            (!moods.is_empty()).then_some(MoodGroup { title, moods })
        })
        .collect()
}

pub async fn mood(api: &Api, params: &str, auth: bool) -> anyhow::Result<MoodPage> {
    let v = api.call("browse", json!({ "browseId": "FEmusic_moods_and_genres_category", "params": params }), auth).await?;
    Ok(parse_mood(&v, params))
}

fn parse_mood(v: &Value, params: &str) -> MoodPage {
    let sec = &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"];
    MoodPage { params: params.to_owned(), title: text(&v["header"]["musicHeaderRenderer"]["title"]).unwrap_or_default(), shelves: shelves(&sec["contents"], false) }
}

// ----------------------------------------------------------------------- search

/// `search` filters, as the chips on music.youtube.com's results set them.
pub enum Filter {
    Songs,
    Albums,
    Artists,
    /// Playlists made by YouTube Music (not the community ones).
    Playlists,
    /// Playlists made by YouTube Music's listeners, which the site keeps on their own
    /// shelf.
    Community,
    Videos,
    /// Podcast shows.
    Podcasts,
    /// Podcast episodes.
    Episodes,
}

impl Filter {
    fn params(&self) -> &'static str {
        match self {
            Filter::Songs => "EgWKAQIIAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Albums => "EgWKAQIYAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Artists => "EgWKAQIgAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Playlists => "EgeKAQQoADgBahIQAxAEEAkQDhAKEAUQERAQEBU%3D",
            Filter::Community => "EgeKAQQoAEABahIQAxAEEAkQDhAKEAUQERAQEBU%3D",
            Filter::Videos => "EgWKAQIQAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Podcasts => "EgWKAQJQAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Episodes => "EgWKAQJIAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
        }
    }
}

async fn search_as(api: &Api, query: &str, filter: Filter, auth: bool) -> anyhow::Result<Vec<Value>> {
    Ok(search_page_rows(&api.call("search", json!({ "query": query, "params": filter.params() }), auth).await?).0)
}

/// One page of a filtered search: its rows and the token for the page after it.
#[derive(Default)]
pub struct SearchPage {
    pub tracks: Vec<Track>,
    pub continuation: Option<String>,
}

/// A search answer's rows and next-page token. Filtered searches put their rows in one
/// shelf; a continuation comes back either as that shelf (`continuationContents`) or as
/// items to append to it, with the next token on its last item.
fn search_page_rows(v: &Value) -> (Vec<Value>, Option<String>) {
    let mut rows = Vec::new();
    let mut token = None;
    let sections = arr(&v["contents"]["tabbedSearchResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    if !sections.is_empty() {
        for s in sections {
            let shelf = &s["musicShelfRenderer"];
            if shelf.is_null() {
                continue;
            }
            let items = arr(&shelf["contents"]);
            rows.extend(items.iter().cloned());
            token = token.or_else(|| continuation(shelf)).or_else(|| item_token(items));
        }
        return (rows, token);
    }
    let appended = arr(&v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"]);
    if !appended.is_empty() {
        rows.extend(appended.iter().cloned());
        return (rows, item_token(appended));
    }
    let shelf = &v["continuationContents"]["musicShelfContinuation"];
    if !shelf.is_null() {
        let items = arr(&shelf["contents"]);
        rows.extend(items.iter().cloned());
        return (rows, continuation(shelf).or_else(|| item_token(items)));
    }
    // A continuation of a whole section, as the library's searches come back.
    let sec = &v["continuationContents"]["sectionListContinuation"];
    for s in arr(&sec["contents"]) {
        let shelf = &s["musicShelfRenderer"];
        let items = arr(&shelf["contents"]);
        rows.extend(items.iter().cloned());
        token = token.or_else(|| continuation(shelf)).or_else(|| item_token(items));
    }
    (rows, token.or_else(|| continuation(sec)))
}

fn search_rows(v: &Value) -> Vec<Value> {
    search_page_rows(v).0
}

fn track_page(v: &Value) -> SearchPage {
    let (rows, continuation) = search_page_rows(v);
    SearchPage { tracks: rows.iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"])).collect(), continuation }
}

/// The songs for a search, with the token for its next page.
pub async fn search_songs_page(api: &Api, query: &str, auth: bool) -> anyhow::Result<SearchPage> {
    Ok(track_page(&api.call("search", json!({ "query": query, "params": Filter::Songs.params() }), auth).await?))
}

/// The videos for a search, with the token for its next page.
pub async fn search_videos_page(api: &Api, query: &str, auth: bool) -> anyhow::Result<SearchPage> {
    Ok(track_page(&api.call("search", json!({ "query": query, "params": Filter::Videos.params() }), auth).await?))
}

/// The page after `token`: the songs or videos a filtered search listed next.
pub async fn search_more(api: &Api, token: &str, auth: bool) -> anyhow::Result<SearchPage> {
    Ok(track_page(&api.call("search", json!({ "continuation": token }), auth).await?))
}

/// What a search answers about the words typed, when it took them for a misspelling.
#[derive(Clone, Debug, PartialEq)]
pub enum Spelling {
    /// The results are for these words instead.
    ShowingFor(String),
    /// The results are for the words typed; these may have been meant.
    DidYouMean(String),
}

/// A search's own answer, before the searches of each kind: its Top result (what the words
/// most likely mean), the spelling it went by, and the artists, albums and playlists it
/// ranked for them, which a search of one kind alone only matches by name.
#[derive(Default)]
pub struct SearchLead {
    pub top: Option<Card>,
    pub spelling: Option<Spelling>,
    pub artists: Vec<Card>,
    pub albums: Vec<Card>,
    pub playlists: Vec<Card>,
}

/// The unfiltered search for `query`, for what leads it. `auth`: as the signed-in account.
pub async fn search_lead(api: &Api, query: &str, auth: bool) -> anyhow::Result<SearchLead> {
    Ok(parse_lead(&api.call("search", json!({ "query": query }), auth).await?))
}

fn parse_lead(v: &Value) -> SearchLead {
    let mut out = SearchLead::default();
    let tabs = arr(&v["contents"]["tabbedSearchResultsRenderer"]["tabs"]);
    let picked = tabs.iter().map(|t| &t["tabRenderer"]).find(|t| t["selected"] == true);
    let Some(tab) = picked.or_else(|| tabs.first().map(|t| &t["tabRenderer"])) else { return out };
    for s in arr(&tab["content"]["sectionListRenderer"]["contents"]) {
        if out.top.is_none() {
            out.top = top_card(&s["musicCardShelfRenderer"]);
        }
        for i in arr(&s["itemSectionRenderer"]["contents"]) {
            if let Some(q) = text(&i["showingResultsForRenderer"]["correctedQuery"]) {
                out.spelling = Some(Spelling::ShowingFor(q));
            } else if let Some(q) = text(&i["didYouMeanRenderer"]["correctedQuery"]) {
                out.spelling = Some(Spelling::DidYouMean(q));
            }
            // Its rows are of every kind, in the order it ranks them. The ones that open a
            // page go to their shelves; a listener's profile and a podcast show have none.
            let row = &i["musicResponsiveListItemRenderer"];
            let shelf = match page_type(row) {
                Some("MUSIC_PAGE_TYPE_ARTIST") => &mut out.artists,
                Some("MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_AUDIOBOOK") => &mut out.albums,
                Some("MUSIC_PAGE_TYPE_PLAYLIST") => &mut out.playlists,
                _ => continue,
            };
            shelf.extend(list_card(row));
        }
    }
    out
}

/// The Top result card: its title says where it goes (a song or video plays, anything
/// else opens), its subtitle what it is ("Album • Pink Floyd • 1973").
fn top_card(r: &Value) -> Option<Card> {
    let title = text(&r["title"])?;
    let nav = match &r["title"]["runs"][0]["navigationEndpoint"] {
        Value::Null => &r["onTap"],
        nav => nav,
    };
    let sub = &r["subtitle"];
    let thumbs = thumbs(&r["thumbnail"]["musicThumbnailRenderer"]);
    let target = match nav["watchEndpoint"]["videoId"].as_str() {
        Some(id) => {
            note_library_toggle(id, &r["menu"]);
            Target::Song(Track {
                id: id.to_owned(),
                title: title.clone(),
                artists: artists_or_show(sub),
                duration: runs(sub).filter_map(|run| run["text"].as_str()).filter(|s| looks_like_duration(s)).find_map(parse_duration),
                thumbs: thumbs.clone(),
                music_video: music_video(&[nav]),
                video: has_video(&[nav]),
                explicit: explicit(&r["subtitleBadges"]),
                live: live_badge(&r["subtitleBadges"]),
                ..Default::default()
            })
        }
        None => target(nav)?,
    };
    if let Target::Album(id) = &target {
        note_album_playlist(id, &r["menu"]);
    }
    let album = matches!(target, Target::Song(_)).then(|| menu_album(&r["menu"])).flatten();
    let round = matches!(target, Target::Artist(_));
    let album_explicit = matches!(target, Target::Album(_)) && explicit(&r["subtitleBadges"]);
    Some(Card { title, subtitle: text(sub).unwrap_or_default(), thumbs, target, round, links: artists_or_show(sub), album, album_explicit })
}

/// `auth`: as the signed-in account, which adds the query to its search history.
pub async fn search_songs(api: &Api, query: &str, auth: bool) -> anyhow::Result<Vec<Track>> {
    Ok(search_songs_page(api, query, auth).await?.tracks)
}

/// Like [`search_songs`], in English whatever Settings › Song info says: for matching
/// against titles and names that aren't translated (a video's, an imported playlist's), which "スターボーイ"
/// by "ザ・ウィークエンド" wouldn't.
pub async fn search_songs_in_english(api: &Api, query: &str, auth: bool) -> anyhow::Result<Vec<Track>> {
    let v = api.call_in_english("search", json!({ "query": query, "params": Filter::Songs.params() }), auth).await?;
    Ok(search_rows(&v).iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"])).collect())
}

/// Videos for a search: music videos and plain uploads, which song results leave out.
pub async fn search_videos(api: &Api, query: &str, auth: bool) -> anyhow::Result<Vec<Track>> {
    Ok(search_videos_page(api, query, auth).await?.tracks)
}

/// A song's plays as YouTube Music counts them, which some lists (album pages) leave
/// out: from a song search for it, signed out so it stays out of the account's search
/// history. `None` when the song isn't among the results.
pub async fn song_plays(api: &Api, t: &Track) -> anyhow::Result<Option<u64>> {
    let query = format!("{} {}", t.artist_line(), t.title);
    Ok(search_songs(api, query.trim(), false).await?.into_iter().find(|s| s.id == t.id).and_then(|s| s.plays))
}

/// Song or video rows, searched as the signed-in account: signed-out searches miss
/// some major-label releases entirely (the Spotify transfer needs those).
pub async fn search_tracks_signed_in(api: &Api, query: &str, filter: Filter) -> anyhow::Result<Vec<Track>> {
    Ok(search_as(api, query, filter, true).await?.iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"])).collect())
}

/// Podcast episodes for a search.
pub async fn search_episodes(api: &Api, query: &str, auth: bool) -> anyhow::Result<Vec<Track>> {
    Ok(search_as(api, query, Filter::Episodes, auth).await?.iter().filter_map(|i| episode_row(&i["musicResponsiveListItemRenderer"])).collect())
}

pub async fn search_cards(api: &Api, query: &str, filter: Filter, auth: bool) -> anyhow::Result<Vec<Card>> {
    Ok(search_as(api, query, filter, auth).await?.iter().filter_map(|i| list_card(&i["musicResponsiveListItemRenderer"])).collect())
}

/// Where a search looks, as the tabs over music.youtube.com's results do: all of YouTube
/// Music, or only the signed-in account's library or its uploads.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scope {
    #[default]
    Everywhere,
    Library,
    Uploads,
}

/// What a search of your library or your uploads found: rows that play (episodes apart,
/// with podcasts shown) and the pages it can open.
#[derive(Default)]
pub struct ScopedResults {
    pub tracks: Vec<Track>,
    pub episodes: Vec<Track>,
    pub cards: Vec<Card>,
}

/// Search only your library or only your uploads, as the account (so the query goes into
/// its search history, as on the website).
pub async fn search_in(api: &Api, query: &str, scope: Scope) -> anyhow::Result<ScopedResults> {
    let params = match scope {
        Scope::Everywhere => anyhow::bail!("not a search of your own music"),
        Scope::Library => "agIYBA%3D%3D",
        Scope::Uploads => "agIYAw%3D%3D",
    };
    let v = api.call_signed_in("search", json!({ "query": query, "params": params })).await?;
    Ok(parse_scoped(&v))
}

fn parse_scoped(v: &Value) -> ScopedResults {
    let mut out = ScopedResults::default();
    // Only the picked tab holds results; the others are links to their own search.
    let tabs = arr(&v["contents"]["tabbedSearchResultsRenderer"]["tabs"]);
    let Some(tab) = tabs.iter().map(|t| &t["tabRenderer"]).find(|t| t["selected"] == true) else { return out };
    let sections = arr(&tab["content"]["sectionListRenderer"]["contents"]);
    for r in sections.iter().flat_map(|s| arr(&s["musicShelfRenderer"]["contents"])).map(|i| &i["musicResponsiveListItemRenderer"]) {
        if !r["navigationEndpoint"].is_null() {
            out.cards.extend(list_card(r));
        } else if video_type(&[&r["overlay"], &r["flexColumns"][0]]) == Some("MUSIC_VIDEO_TYPE_PODCAST_EPISODE") {
            out.episodes.extend(episode_row(r).filter(|_| podcasts()));
        } else {
            out.tracks.extend(list_item(r));
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub text: String,
    /// A past search of the signed-in account: the token that removes it from the
    /// account's search history. Signed out, the search itself, kept on this computer.
    pub forget: Option<String>,
}

/// Search terms for `input`, and the songs, videos, artists and albums it most likely
/// means. Signed in, the account's matching past searches come first, and an empty
/// `input` gives just those (its recent searches).
pub async fn suggestions(api: &Api, input: &str, auth: bool) -> anyhow::Result<(Vec<Suggestion>, Vec<Card>)> {
    let v = api.call("music/get_search_suggestions", json!({ "input": input }), auth).await?;
    Ok((parse_suggestions(&v), parse_suggested_hits(&v)))
}

fn suggestion_items(v: &Value) -> Vec<&Value> {
    let mut items = Vec::new();
    for section in arr(&v["contents"]) {
        items.extend(arr(&section["searchSuggestionsSectionRenderer"]["contents"]));
        for child in arr(&section["sectionListRenderer"]["contents"]) {
            items.extend(arr(&child["musicShelfRenderer"]["contents"]));
        }
    }
    items
}

fn parse_suggested_hits(v: &Value) -> Vec<Card> {
    parse_suggested_hits_with(v, podcasts())
}

/// [`parse_suggested_hits`], with podcasts shown or not.
fn parse_suggested_hits_with(v: &Value, podcasts: bool) -> Vec<Card> {
    suggestion_items(v).into_iter().filter_map(|i| suggested_hit(&i["musicResponsiveListItemRenderer"], podcasts)).collect()
}

/// An artist or album opens its page; a song, video or episode plays. Episodes only
/// with podcasts shown, by their show as search results have them.
fn suggested_hit(r: &Value, podcasts: bool) -> Option<Card> {
    if let Some(c) = list_card(r) {
        return Some(c);
    }
    let detail = &r["flexColumns"][1]["musicResponsiveListItemFlexColumnRenderer"]["text"];
    let subtitle = || runs(detail).filter_map(|r| r["text"].as_str()).collect::<String>();
    // An episode names its show where a song names its artists.
    if !show_links(detail).is_empty() {
        let t = episode_row(r).filter(|_| podcasts)?;
        return Some(Card { title: t.title.clone(), subtitle: subtitle(), thumbs: t.thumbs.clone(), round: false, links: t.artists.clone(), target: Target::Song(t), album: None, album_explicit: false });
    }
    let mut t = list_item(r)?;
    // These rows lead with their kind ("Song • Daft Punk • 401M plays"), in the language
    // asked for: not an artist, whatever it's called.
    let mut lead = runs(detail);
    if let (Some(kind), Some(dot)) = (lead.next(), lead.next())
        && kind["navigationEndpoint"].is_null()
        && dot["text"].as_str().is_some_and(|s| s.trim() == "•")
    {
        let kind = kind["text"].as_str().unwrap_or_default();
        if t.artists.first().is_some_and(|a| a.id.is_none() && a.name == kind) {
            t.artists.remove(0);
        }
    }
    Some(Card { title: t.title.clone(), subtitle: subtitle(), thumbs: t.thumbs.clone(), round: false, links: t.artists.clone(), target: Target::Song(t), album: None, album_explicit: false })
}

fn parse_suggestions(v: &Value) -> Vec<Suggestion> {
    suggestion_items(v)
        .into_iter()
        .filter_map(|i| {
            let past = &i["historySuggestionRenderer"];
            let r = if past.is_null() { &i["searchSuggestionRenderer"] } else { past };
            Some(Suggestion {
                text: text(&r["suggestion"])?,
                forget: past["serviceEndpoint"]["feedbackEndpoint"]["feedbackToken"].as_str().map(str::to_owned),
            })
        })
        .collect()
}

/// Remove a past search from the account's search history.
pub async fn forget_search(api: &Api, token: &str) -> anyhow::Result<()> {
    let v = api.call_signed_in("feedback", json!({ "feedbackTokens": [token] })).await?;
    anyhow::ensure!(v["feedbackResponses"][0]["isProcessed"] == true, "YouTube Music didn't remove it");
    Ok(())
}

// ------------------------------------------------------------- albums, playlists

pub async fn album(api: &Api, id: &str) -> anyhow::Result<Collection> {
    if uploaded(id) {
        return upload_album(api, id).await;
    }
    let v = api.call("browse", json!({ "browseId": id }), false).await?;
    let (mut a, videos) = parse_album(&v, id).ok_or_else(|| anyhow::anyhow!("YouTube Music returned an empty album"))?;
    if !videos.is_empty() {
        // The song list it's matched against is in English whatever Settings › Song info
        // says ("Starboy" for "スターボーイ"): so are the titles it's matched by.
        let english = if api.locale().hl == crate::locale::ENGLISH.hl {
            None
        } else {
            let v = api.call_in_english("browse", json!({ "browseId": id }), false).await;
            v.ok().and_then(|v| parse_album(&v, id)).map(|(e, _)| e.tracks.into_iter().map(|t| t.title).collect::<Vec<_>>()).filter(|t| t.len() == a.tracks.len())
        };
        songs_for_videos(&mut a, &videos, english.as_deref()).await;
    }
    Ok(a)
}

// ------------------------------------------------------------- song versions

/// The song version of a music video from YouTube's own pair: for Premium accounts, the
/// queue wraps a music video together with its song (`counterpart`). Other accounts get
/// no pairs, so this is `None` for them.
pub async fn paired_song(api: &Api, video_id: &str) -> anyhow::Result<Option<Track>> {
    let body = json!({"videoId": video_id, "isAudioOnly": true, "enablePersistentPlaylistPanel": true});
    let v = api.call_signed_in("next", body).await?;
    Ok(parse_paired_song(&v, video_id))
}

fn parse_paired_song(v: &Value, video_id: &str) -> Option<Track> {
    counterparts(v, video_id).map(half).find(|r| video_type(&[&r["navigationEndpoint"]]) == Some("MUSIC_VIDEO_TYPE_ATV")).and_then(panel_item)
}

/// A song's music video, and where the song's start comes in it.
#[derive(Clone, Debug, PartialEq)]
pub struct MusicVideo {
    pub video: Track,
    /// The video's place at the song's start, in milliseconds: later for an intro before
    /// the song, earlier for a song that opens with what the video cut. 0 when not known.
    pub offset_ms: i64,
}

/// The music video of a song from YouTube's own pair, as [`paired_song`] the other way
/// round: Premium accounts only, `None` for others.
pub async fn paired_video(api: &Api, song_id: &str) -> anyhow::Result<Option<MusicVideo>> {
    let body = json!({"videoId": song_id, "isAudioOnly": true, "enablePersistentPlaylistPanel": true});
    let v = api.call_signed_in("next", body).await?;
    Ok(parse_paired_video(&v, song_id))
}

fn parse_paired_video(v: &Value, song_id: &str) -> Option<MusicVideo> {
    let c = counterparts(v, song_id).find(|c| music_video(&[&half(c)["navigationEndpoint"]]))?;
    let video = panel_item(half(c))?;
    // The pair lines the two up: this far into the song is that far into the video.
    let seg = &c["segmentMap"]["segment"][0];
    let ms = |key: &str| seg[key].as_str().and_then(|n| n.parse::<i64>().ok());
    let offset_ms = ms("counterpartVideoStartTimeMilliseconds").zip(ms("primaryVideoStartTimeMilliseconds")).map_or(0, |(video, song)| video - song);
    Some(MusicVideo { video, offset_ms })
}

/// The paired upload's ID if the pending unlike may touch it.
fn parse_other_half(v: &Value, video_id: &str, keep: &HashSet<String>) -> Option<String> {
    counterparts(v, video_id)
        .find_map(|c| half(c)["videoId"].as_str())
        .filter(|id| !keep.contains(*id))
        .map(str::to_owned)
}

/// The other version itself, in a pair from [`counterparts`].
fn half(counterpart: &Value) -> &Value {
    &counterpart["counterpartRenderer"]["playlistPanelVideoRenderer"]
}

/// What a `next` answer pairs with `video_id`: its other version, on Premium accounts,
/// with the `segmentMap` that lines the two up.
fn counterparts<'a>(v: &'a Value, video_id: &str) -> impl Iterator<Item = &'a Value> {
    let panel = &v["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]
        ["tabRenderer"]["content"]["musicQueueRenderer"]["content"]["playlistPanelRenderer"];
    let id = video_id.to_owned();
    arr(&panel["contents"])
        .iter()
        .map(|i| &i["playlistPanelVideoWrapperRenderer"])
        .filter(move |w| w["primaryRenderer"]["playlistPanelVideoRenderer"]["videoId"] == id.as_str())
        .flat_map(|w| arr(&w["counterpart"]))
}

/// The song version of a music video, by a signed-out search (a signed-in one would
/// land in the account's search history). Only a sure match counts: [`same_song`], and with
/// `clean` only one that isn't explicit (an album's clean edit is often among the hits).
pub async fn searched_song(api: &Api, video: &Track, clean: bool) -> anyhow::Result<Option<Track>> {
    let title = without_artist(&song_title(&video.title), video);
    let query = match video.artists.first() {
        Some(a) => format!("{title} {}", a.name),
        None => return Ok(None),
    };
    let hits = search_songs_in_english(api, &query, false).await?;
    Ok(hits.into_iter().take(5).find(|h| same_song(video, h) && !(clean && h.explicit)))
}

/// The song Shazam heard (its title, and its artists in one line), by a signed-out search in
/// English: Shazam's titles aren't translated. A sure match ([`heard_as`]) if there is one,
/// else the top hit (`Err`), if any.
pub async fn recognized_song(api: &Api, title: &str, artist: &str) -> anyhow::Result<Result<Track, Option<Track>>> {
    let mut hits = search_songs_in_english(api, &format!("{title} {artist}"), false).await?;
    Ok(match hits.iter().take(5).position(|h| heard_as(title, artist, h)) {
        Some(i) => Ok(hits.swap_remove(i)),
        None => Err(hits.into_iter().next()),
    })
}

/// Whether `hit` is the song Shazam calls `title` by `artist`: [`same_song`]'s checks on the
/// title, and the song's lead artist credited in Shazam's line ("Calvin Harris feat.
/// Rihanna"): a guest alone could be on another song of that name. Not its length check:
/// Shazam doesn't say how long the song is.
fn heard_as(title: &str, artist: &str, hit: &Track) -> bool {
    let base = base_title(title);
    let credit = Link { name: artist.to_owned(), id: None };
    !hit.music_video
        && !base.is_empty()
        && base == base_title(&hit.title)
        && variants(title) == variants(&hit.title)
        && qualifiers_agree(title, &hit.title)
        && hit.artists.first().is_some_and(|a| same_artist(a, &credit))
}

/// The music video of a song, by a signed-out videos search (signed in, it would land in
/// the account's search history). Only an official music video that's a sure match
/// counts: [`same_song`], the other way round.
pub async fn searched_video(api: &Api, song: &Track) -> anyhow::Result<Option<Track>> {
    let Some(artist) = song.artists.first().filter(|_| song.duration.is_some() && !song.has_video()) else { return Ok(None) };
    let hits = search_videos(api, &format!("{} {}", song.title, artist.name), false).await?;
    Ok(sure_video(song, hits))
}

/// Among the first few hits only: further down, a match is more likely another recording.
fn sure_video(song: &Track, hits: Vec<Track>) -> Option<Track> {
    hits.into_iter().take(5).find(|h| h.music_video && same_song(h, song))
}

/// Whether `hit` (a song from a search) is the song of the music video `video`: the same
/// title once the video's own markings are off, the same kind of recording (no live,
/// remix, cover, clean… on one side only), everyone on the video credited on the song,
/// and a length that fits. A video can run longer (an intro, a skit), and often shorter:
/// many are cut down from the song.
fn same_song(video: &Track, hit: &Track) -> bool {
    let title = without_artist(&song_title(&video.title), video);
    let base = base_title(&title);
    let fits = match (video.duration, hit.duration) {
        (Some(v), Some(s)) => s + 30.max(v / 5) >= v && s <= v * 2,
        _ => false,
    };
    !hit.music_video
        && !base.is_empty()
        && base == base_title(&hit.title)
        // The whole title: "Song | Acoustic Version" says what the cut-off part is.
        && variants(&video.title) == variants(&hit.title)
        && qualifiers_agree(&title, &hit.title)
        && !video.artists.is_empty()
        && video.artists.iter().all(|a| hit.artists.iter().any(|b| same_artist(a, b)))
        && fits
}

/// Bracketed parts on one title only must be ones that don't change the recording: a
/// featured artist, where it's from, a remaster. "(Clean)" against "(Explicit)", "(A Deal
/// With God)" or "(7" Mix)" on one side only: not sure enough.
fn qualifiers_agree(a: &str, b: &str) -> bool {
    let harmless = |q: &String| {
        let w: Vec<&str> = q.split(' ').collect();
        // A guest as other languages credit one too ("avec Justice", "con Bad Bunny").
        matches!(w.first(), Some(&("feat" | "ft" | "featuring" | "with" | "from" | "avec" | "con" | "mit" | "com")))
            || w.iter().any(|w| w.starts_with("remaster"))
            || w.iter().all(|w| w.bytes().all(|c| c.is_ascii_digit()))
    };
    let (qa, qb) = (qualifiers(a), qualifiers(b));
    qa.iter().filter(|q| !qb.contains(q)).chain(qb.iter().filter(|q| !qa.contains(q))).all(harmless)
}

/// The words of each bracketed part of a title.
fn qualifiers(title: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut part) = (0u32, String::new());
    for c in title.chars() {
        match c {
            '(' | '[' => {
                if depth == 0 {
                    part.clear();
                }
                depth += 1;
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    out.push(words(&part));
                }
            }
            _ if depth > 0 => part.push(c),
            _ => {}
        }
    }
    out
}

/// A title without the "Artist - " some music videos lead with.
fn without_artist(title: &str, video: &Track) -> String {
    let Some((lead, rest)) = title.split_once(" - ") else { return title.to_owned() };
    let lead = words(lead);
    if !rest.trim().is_empty() && video.artists.iter().any(|a| words(&a.name) == lead) { rest.trim().to_owned() } else { title.to_owned() }
}

/// The same artist: the same artist page, or the same name, also as one of the names
/// in an unlinked credit ("Asha Bhosle | Bhupinder"). Not a name inside a longer one
/// ("Queen Tribute Band").
fn same_artist(a: &Link, b: &Link) -> bool {
    if a.id.is_some() && a.id == b.id {
        return true;
    }
    let name = words(&a.name);
    let lower = b.name.to_lowercase();
    let parts = [" | ", " & ", ", ", " x ", " feat. ", " ft. ", " and ", " with "].iter().fold(vec![lower.as_str()], |parts, sep| parts.iter().flat_map(|p| p.split(sep)).collect());
    // The whole credit too: "Simon & Garfunkel" is one artist.
    !name.is_empty() && std::iter::once(lower.as_str()).chain(parts).any(|p| words(p) == name)
}

/// A music video's title without what marks it as a video: "(Official Video)", "[4K]",
/// "| Lyric Video", "Official Music Video" at the end.
fn song_title(title: &str) -> String {
    const VIDEO_WORDS: &[&str] = &[
        "official", "video", "music", "lyric", "lyrics", "lyrical", "audio", "visualizer", "visualiser", "hd", "4k", "hq", "mv", "clip", "videoclip",
        "officiel", "full", "song", "with",
    ];
    const TRAILING: &[&str] = &["official music video", "official lyric video", "official video", "official audio", "official visualizer", "music video", "lyric video", "lyrical video", "video song", "full video"];
    let mut t = title.split(" | ").next().unwrap_or(title).to_owned();
    // Bracketed parts only about the video ("(Remix Official Video)" says more: it stays).
    let mut out = String::new();
    let mut rest = t.as_str();
    while let Some(open) = rest.find(['(', '[']) {
        let close = if rest[open..].starts_with('(') { ')' } else { ']' };
        let Some(len) = rest[open..].find(close) else { break };
        let inner = &rest[open + 1..open + len];
        out.push_str(&rest[..open]);
        if !words(inner).split(' ').all(|w| VIDEO_WORDS.contains(&w)) {
            out.push_str(&rest[open..=open + len]);
        }
        rest = &rest[open + len + 1..];
    }
    out.push_str(rest);
    t = out.trim().to_owned();
    loop {
        let ends_with = |p: &&str| t.len() >= p.len() && t.is_char_boundary(t.len() - p.len()) && t[t.len() - p.len()..].eq_ignore_ascii_case(p);
        let Some(cut) = TRAILING.iter().find(|p| ends_with(p)).map(|p| t.len() - p.len()) else { break };
        let shorter = t[..cut].trim_end_matches(|c: char| c.is_whitespace() || "-–|:\"'".contains(c)).to_owned();
        if shorter.is_empty() {
            break;
        }
        t = shorter;
    }
    t
}

/// The title's words without anything in brackets ("(feat. X)", "(2009 Remaster)").
fn base_title(title: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in title.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    words(&out)
}

/// Words that make a recording something other than the song itself.
fn variants(title: &str) -> Vec<String> {
    const VARIANTS: &[&str] = &[
        "live", "acoustic", "remix", "remixed", "cover", "instrumental", "karaoke", "sped", "slowed", "reverb", "nightcore", "8d", "demo",
        "unplugged", "orchestral", "extended", "version", "mashup", "rehearsal", "edit", "mix", "rework", "bootleg",
    ];
    let mut found: Vec<String> = words(title).split(' ').filter(|w| VARIANTS.contains(w)).map(str::to_owned).collect();
    found.sort();
    found.dedup();
    found
}

/// Lowercase words, punctuation dropped ("Don't" = "dont").
fn words(s: &str) -> String {
    let kept: String = s.to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Some albums list music videos where the album has the songs too (all of Tame
/// Impala's Currents does): swap in the album's song at the same position. The Android
/// VR client lists an album's playlist as the album's songs, in album order, without a
/// sign-in; one request for the whole album.
/// `english`: the album's titles in English, row for row, when the page came in another language.
async fn songs_for_videos(a: &mut Collection, videos: &[usize], english: Option<&[String]>) {
    let Some(list) = a.save_id.clone().filter(|l| l.starts_with("OLAK")) else { return };
    let songs = match crate::innertube::album_queue(&crate::proxy::http(), &list).await {
        Ok(q) => album_songs(&q),
        Err(e) => {
            log::debug!("album {}: Android VR song list failed: {e:#}", a.id);
            None
        }
    };
    // All or nothing on the count: a row the page leaves out would shift every pair after it.
    let Some(songs) = songs.filter(|s| s.len() == a.tracks.len()) else {
        log::info!("album {}: no song list that lines up with its {} rows; playing as listed", a.id, a.tracks.len());
        return;
    };
    let swapped = swap_songs(a, videos, &songs, english);
    log::info!("album {}: {swapped} of {} music videos swapped for the songs", a.id, videos.len());
}

/// A song of an album, as the Android VR client lists it.
#[derive(Debug, PartialEq)]
struct AlbumSong {
    id: String,
    title: String,
    duration: Option<u32>,
}

/// The songs of an album in album order, from [`crate::innertube::album_queue`]. `None`
/// unless every entry reads: they're matched to the page's rows by position.
fn album_songs(v: &Value) -> Option<Vec<AlbumSong>> {
    let list = &v["contents"]["singleColumnWatchNextResults"]["playlist"]["playlist"];
    // The same id also opens the album artist's Top Songs ("Song - …").
    if !list["title"].as_str()?.starts_with("Album") {
        return None;
    }
    arr(&list["contents"])
        .iter()
        .map(|e| {
            let r = &e["playlistPanelVideoRenderer"];
            Some(AlbumSong {
                id: r["videoId"].as_str()?.to_owned(),
                title: text(&r["title"])?,
                duration: text(&r["lengthText"]).and_then(|l| parse_duration(&l)),
            })
        })
        .collect()
}

/// Swaps each music video row (`videos`) for the song at its position in `songs` (one
/// per row), when the titles agree (`english`'s, when given). Returns how many changed.
fn swap_songs(a: &mut Collection, videos: &[usize], songs: &[AlbumSong], english: Option<&[String]>) -> usize {
    let mut swapped = 0;
    for &i in videos {
        let (Some(t), Some(s)) = (a.tracks.get_mut(i), songs.get(i)) else { continue };
        let title = english.and_then(|e| e.get(i)).unwrap_or(&t.title);
        if t.id != s.id && same_title(title, &s.title) {
            let original_video = std::mem::replace(&mut t.id, s.id.clone());
            if a.album_credit_videos.len() <= i {
                a.album_credit_videos.resize(i + 1, None);
            }
            a.album_credit_videos[i] = Some(original_video);
            t.duration = s.duration.or(t.duration);
            (t.music_video, t.video) = (false, false);
            swapped += 1;
        }
    }
    swapped
}

/// Titles equal but for case, punctuation ("Don't" = "Dont"), spacing and the guests: the
/// song list leaves out "(feat. …)" ("Levitating" for "Levitating (feat. DaBaby)").
fn same_title(a: &str, b: &str) -> bool {
    let (a, b) = (words(without_guests(a)), words(without_guests(b)));
    !a.is_empty() && a == b
}

/// The title without a closing "(feat. …)", "(ft. …)" or "[featuring …]".
fn without_guests(s: &str) -> &str {
    let s = s.trim_end();
    if let Some(open) = s.rfind(['(', '['])
        && s.ends_with([')', ']'])
    {
        let inner = s[open + 1..].to_lowercase();
        if ["feat", "ft."].iter().any(|p| inner.starts_with(p)) {
            return s[..open].trim_end();
        }
    }
    s
}

/// The album, and which of its rows are music videos rather than songs.
fn parse_album(v: &Value, id: &str) -> Option<(Collection, Vec<usize>)> {
    let two = &v["contents"]["twoColumnBrowseResultsRenderer"];
    let h = header(two)?;
    let title = text(&h["title"])?;
    let words: Vec<String> = runs(&h["subtitle"]).filter_map(|r| r["text"].as_str()).filter(|t| t.trim() != "•").map(str::to_owned).collect();
    let kind = words.first().cloned().unwrap_or_else(|| "Album".into());
    let year = words.iter().rev().find(|w| is_year(w)).cloned();
    let artists = links(&h["straplineTextOne"]);
    let names = artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
    let track_year = year.as_deref().and_then(parse_year);
    let subtitle = [Some(kind), (!names.is_empty()).then_some(names), year].into_iter().flatten().collect::<Vec<_>>().join(" • ");
    let thumbs = thumbs(&h["thumbnail"]["musicThumbnailRenderer"]);
    let link = Link { name: title.clone(), id: Some(id.to_owned()) };
    let sections = arr(&two["secondaryContents"]["sectionListRenderer"]["contents"]);
    let rows = sections.iter().flat_map(|s| arr(&s["musicShelfRenderer"]["contents"]));
    let rows: Vec<(Track, bool)> = rows.filter_map(|i| Some((list_item(&i["musicResponsiveListItemRenderer"])?, is_video(i)))).collect();
    let videos = rows.iter().enumerate().filter(|(_, (_, video))| *video).map(|(i, _)| i).collect();
    let tracks = rows.into_iter().map(|(t, _)| album_song(t, &thumbs, &artists, &link, track_year)).collect();
    // The album's playlist ID, which saving it to the library needs.
    let save_id = arr(&h["buttons"]).iter().find_map(|b| {
        let play = &b["musicPlayButtonRenderer"]["playNavigationEndpoint"];
        [&play["watchPlaylistEndpoint"], &play["watchEndpoint"], &b["downloadButtonRenderer"]["command"]["offlinePlaylistEndpoint"]]
            .iter()
            .find_map(|e| e["playlistId"].as_str())
            .map(str::to_owned)
    });
    if let Some(list) = &save_id {
        remember_album_playlist(id, list);
    }
    let a = Collection {
        id: id.to_owned(),
        is_album: true,
        album_explicit: explicit(&h["subtitleBadge"]),
        save_id,
        mix: mix(h),
        title,
        subtitle,
        artists,
        description: text(&h["description"]["musicDescriptionShelfRenderer"]["description"]),
        thumbs,
        tracks,
        album_credit_videos: Vec::new(),
        other_versions: other_album_versions(sections),
        set_ids: Vec::new(),
        count: None,
        owned: false,
        sorts: Vec::new(),
        suggestions_token: None,
    };
    Some((a, videos))
}

/// Other versions uses medium cards; releases recommended for the listener use small ones.
fn other_album_versions(sections: &[Value]) -> Vec<Card> {
    sections.iter()
        .map(|s| &s["musicCarouselShelfRenderer"])
        .filter(|r| r["itemSize"].as_str() == Some("COLLECTION_STYLE_ITEM_SIZE_MEDIUM"))
        .flat_map(|r| two_rows(arr(&r["contents"])))
        .collect()
}

/// An album's row, with what it leaves out because the header already says it.
fn album_song(mut t: Track, thumbs: &[Thumb], artists: &[Link], album: &Link, year: Option<u16>) -> Track {
    if t.thumbs.is_empty() {
        t.thumbs = thumbs.to_vec();
    }
    if t.artists.is_empty() {
        t.artists = artists.to_vec();
    } else {
        fill_artist_profiles(&mut t.artists, artists);
    }
    t.album.get_or_insert_with(|| album.clone());
    if t.year.is_none() {
        t.year = year;
    }
    t
}

fn fill_artist_profiles(artists: &mut [Link], profiles: &[Link]) {
    // A name the row also credits with a profile may be someone else of that name.
    let linked: Vec<String> = artists.iter().filter(|a| a.id.is_some()).map(|a| credit_name(&a.name)).collect();
    for artist in artists.iter_mut().filter(|artist| artist.id.is_none()) {
        if !linked.contains(&credit_name(&artist.name)) {
            artist.id = artist_profile(&artist.name, profiles).map(str::to_owned);
        }
    }
}

/// The profile credits of `name` link to, when they all name the same one. None when any
/// credit of that name has no profile: it may be another artist of the same name.
fn artist_profile<'a>(name: &str, profiles: &'a [Link]) -> Option<&'a str> {
    let name = credit_name(name);
    let mut ids = profiles.iter().filter(|profile| credit_name(&profile.name) == name).map(|profile| profile.id.as_deref());
    let first = ids.next()??;
    ids.all(|id| id == Some(first)).then_some(first)
}

/// A credited name as compared: case and spacing aside.
fn credit_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A playlist (including mixes and Liked Music), with up to `limit` tracks (`None`: all of them).
pub async fn playlist(api: &Api, id: &str, auth: bool, limit: Option<usize>) -> anyhow::Result<Collection> {
    let (mut pl, mut token, limit) = playlist_start(api, id, auth, limit).await?;
    let show = pl.show();
    while pl.tracks.len() < limit {
        let Some(t) = token.take() else { break };
        let (more, ids, next) = playlist_more(api, &t, auth, show.as_ref()).await?;
        if more.is_empty() {
            break;
        }
        pl.tracks.extend(more);
        pl.set_ids.extend(ids);
        token = next;
    }
    pl.tracks.truncate(limit);
    pl.set_ids.truncate(limit);
    Ok(pl)
}

/// The songs saved to the library, as Library › Songs lists them on the website: liked
/// ones, and the songs of albums and playlists saved there too. Loaded and kept like a
/// playlist, under this id.
pub const LIBRARY_SONGS: &str = "FEmusic_liked_videos";

/// Whether playlist `id` is an artist's songs in the account's library: "MPLA" and their
/// channel, the page behind "From your library" on theirs. Opened and played as a
/// playlist, but not one that can be saved, shared or kept downloaded.
pub fn library_artist(id: &str) -> bool {
    id.starts_with("MPLA")
}

/// YouTube answered for a playlist with a bare page, no contents at all: the playlist
/// doesn't exist, or was made a moment ago and this server doesn't know of it yet (#641).
#[derive(Debug)]
pub struct NoPlaylist;

impl std::fmt::Display for NoPlaylist {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("YouTube Music returned an empty playlist")
    }
}

impl std::error::Error for NoPlaylist {}

/// A playlist's first page (about 100 songs), the next page's token, and how many
/// songs to stop at: `limit` (`None`: all), or fewer when a mix's header says so.
pub async fn playlist_start(api: &Api, id: &str, auth: bool, limit: Option<usize>) -> anyhow::Result<(Collection, Option<String>, usize)> {
    playlist_start_as(api, id, api.account().as_deref(), auth, limit).await
}

/// Like [`playlist_start`], as `account`, the account signed in when it was asked for
/// (`None`: signed out), not whoever is signed in by now.
pub async fn playlist_start_as(api: &Api, id: &str, account: Option<&Session>, auth: bool, limit: Option<usize>) -> anyhow::Result<(Collection, Option<String>, usize)> {
    if id == LIBRARY_SONGS {
        let account = account.ok_or_else(|| anyhow::anyhow!("sign in first"))?;
        let v = list_browse(api, json!({ "browseId": LIBRARY_SONGS }), Some(account)).await?;
        let (c, token) = parse_library_songs(&v);
        return Ok((c, token, limit.unwrap_or(usize::MAX)));
    }
    if library_artist(id) {
        let account = account.ok_or_else(|| anyhow::anyhow!("sign in first"))?;
        let v = list_browse(api, json!({ "browseId": id }), Some(account)).await?;
        let (c, token) = parse_library_artist(&v, id);
        return Ok((c, token, limit.unwrap_or(usize::MAX)));
    }
    // A podcast show's own page lists its episodes; a playlist's is "VL" and its id.
    let browse = if id.starts_with(SHOW_PREFIX) { id.to_owned() } else { format!("VL{id}") };
    let v = list_browse(api, json!({ "browseId": browse }), account.filter(|_| auth)).await?;
    let Some((mut pl, token, count)) = parse_playlist(&v, id) else {
        // A session Google has revoked still gets answers, just signed-out ones.
        anyhow::ensure!(!(auth && account.is_some() && crate::ytmapi::logged_out(&v)), "Your YouTube sign-in has expired");
        if v["contents"].is_null() {
            return Err(NoPlaylist.into());
        }
        anyhow::bail!("YouTube Music returned an empty playlist");
    };
    // Mixes (RD…) continue without end: stop at the length the header gives, or at 500.
    // Other lists end, and their header lags behind an edit: it would cut off a song just
    // added, or liked.
    let all = if id.starts_with("RD") { count.map_or(500, |c| c as usize) } else { usize::MAX };
    let limit = limit.map_or(all, |l| l.min(all));
    pl.tracks.truncate(limit);
    pl.set_ids.truncate(limit);
    Ok((pl, token, limit))
}

/// Library › Songs' first page (a "Shuffle all" row, then the songs) and the next page's
/// token; the later pages continue as a playlist's do. None saved yet: no songs.
fn parse_library_songs(v: &Value) -> (Collection, Option<String>) {
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let shelf = sections.iter().map(|s| &s["musicShelfRenderer"]).find(|s| !s.is_null());
    let (tracks, set_ids, token) = shelf.map(|s| list_page(arr(&s["contents"]))).unwrap_or_default();
    let token = token.or_else(|| shelf.and_then(continuation));
    let c = Collection {
        id: LIBRARY_SONGS.to_owned(),
        is_album: false,
        album_explicit: false,
        save_id: None,
        mix: None,
        title: String::new(),
        subtitle: String::new(),
        artists: Vec::new(),
        description: None,
        thumbs: Vec::new(),
        tracks,
        album_credit_videos: Vec::new(),
        other_versions: Vec::new(),
        set_ids,
        count: None,
        owned: false,
        sorts: Vec::new(),
        suggestions_token: None,
    };
    (c, token)
}

/// An artist's songs in the library, laid out as Library › Songs is, under their name.
fn parse_library_artist(v: &Value, id: &str) -> (Collection, Option<String>) {
    let (c, token) = parse_library_songs(v);
    let title = text(&v["header"]["musicHeaderRenderer"]["title"]).unwrap_or_default();
    // The page has no picture of its own.
    let thumbs = c.tracks.first().map(|t| t.thumbs.clone()).unwrap_or_default();
    (Collection { id: id.to_owned(), title, subtitle: crate::tr!("nav-from-library").to_owned(), thumbs, ..c }, token)
}

/// The playlist page after `token`: its songs, their entry ids, and the next token.
/// Each page names the next, so they can only be read one after another. `show`: the
/// podcast show whose list it is ([`Collection::show`]), which only the first page names.
pub async fn playlist_more(api: &Api, token: &str, auth: bool, show: Option<&Link>) -> anyhow::Result<(Vec<Track>, Vec<Option<String>>, Option<String>)> {
    playlist_more_as(api, token, api.account().filter(|_| auth).as_deref(), show).await
}

/// Like [`playlist_more`], as `account` (`None`: anonymously).
pub async fn playlist_more_as(api: &Api, token: &str, account: Option<&Session>, show: Option<&Link>) -> anyhow::Result<(Vec<Track>, Vec<Option<String>>, Option<String>)> {
    let v = list_browse(api, json!({ "continuation": token }), account).await?;
    // Taken for the end, a page of another shape would cut the list short.
    playlist_continuation(&v, show).ok_or_else(|| anyhow::anyhow!("a playlist page with no songs list"))
}

/// The page, the next page's token, and the song count from the header.
fn parse_playlist(v: &Value, id: &str) -> Option<(Collection, Option<String>, Option<u64>)> {
    let two = &v["contents"]["twoColumnBrowseResultsRenderer"];
    let h = header(two)?;
    let shelf = &two["secondaryContents"]["sectionListRenderer"]["contents"][0];
    let shelf = if shelf["musicPlaylistShelfRenderer"].is_null() { &shelf["musicShelfRenderer"] } else { &shelf["musicPlaylistShelfRenderer"] };
    let (tracks, set_ids, token) = list_page(arr(&shelf["contents"]));
    let token = token.or_else(|| continuation(shelf));
    // The owner: a channel avatar row on newer pages, a strapline on older ones.
    let face = &h["facepile"]["avatarStackViewModel"];
    let owner = face["text"]["content"].as_str().map(|name| Link {
        name: name.to_owned(),
        id: face["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"]["browseEndpoint"]["browseId"].as_str().map(str::to_owned),
    });
    let owners: Vec<Link> = owner.into_iter().chain(links(&h["straplineTextOne"])).collect();
    let count = song_count(&h["secondSubtitle"]);
    let sub: Vec<String> = owners.first().map(|o| o.name.clone()).into_iter().collect();
    let count = count.or(Some(tracks.len() as u64));
    let thumb = &h["thumbnail"];
    let thumb = if thumb["musicThumbnailRenderer"].is_null() { &thumb["croppedSquareThumbnailRenderer"] } else { &thumb["musicThumbnailRenderer"] };
    let mut c = Collection {
        id: id.to_owned(),
        is_album: false,
        album_explicit: false,
        save_id: None,
        mix: mix(h),
        title: text(&h["title"])?,
        subtitle: sub.join(" • "),
        count,
        artists: owners.into_iter().filter(|o| o.id.is_some()).collect(),
        description: text(&h["description"]["musicDescriptionShelfRenderer"]["description"]),
        thumbs: thumbs(thumb),
        tracks,
        album_credit_videos: Vec::new(),
        other_versions: Vec::new(),
        set_ids,
        owned: owned(two),
        sorts: sorts(shelf),
        suggestions_token: suggestions_token(v),
    };
    let show = c.show();
    name_show(&mut c.tracks, show.as_ref());
    Some((c, token, count))
}

/// Your own playlist's sort menu, with what each order sends to save it. Other lists'
/// menus (Liked Music's, others' playlists') can't be saved, so they're left out.
fn sorts(shelf: &Value) -> Vec<crate::backend::PlaylistSort> {
    let menu = &shelf["header"]["musicSideAlignedItemRenderer"]["startItems"][0]["sortFilterSubMenuRenderer"]["subMenuItems"];
    arr(menu)
        .iter()
        .filter_map(|item| {
            let actions = &item["serviceEndpoint"]["playlistEditEndpoint"]["actions"];
            Some(crate::backend::PlaylistSort {
                name: item["title"].as_str()?.to_owned(),
                on: item["selected"].as_bool() == Some(true),
                manual: actions[0]["playlistVideoOrder"] == 0,
                actions: actions.is_array().then(|| actions.clone())?,
            })
        })
        .collect()
}

/// Save one of a playlist's sort orders to it (see [`crate::backend::PlaylistSort`]).
pub async fn sort_playlist(api: &Api, id: &str, actions: Value) -> anyhow::Result<()> {
    let answer = write(api, "browse/edit_playlist", json!({"playlistId": id, "actions": actions})).await?;
    anyhow::ensure!(answer["status"].as_str().is_some_and(|s| s.contains("SUCCEEDED")), "YouTube Music didn't confirm the order");
    Ok(())
}

/// The header of an album or playlist page; your own playlists wrap it in an editable one.
fn header(two: &Value) -> Option<&Value> {
    let c = &two["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0];
    [&c["musicResponsiveHeaderRenderer"], &c["musicEditablePlaylistDetailHeaderRenderer"]["header"]["musicResponsiveHeaderRenderer"]]
        .into_iter()
        .find(|h| !h.is_null())
}

/// The list's own mix from its header's menu (Start mix: "RDAMPL" and the list's id),
/// found by its id rather than its label, which is in the app's language. Liked Music,
/// Library › Songs and uploads have none.
fn mix(h: &Value) -> Option<String> {
    arr(&h["buttons"]).iter().flat_map(|b| arr(&b["menuRenderer"]["items"])).find_map(|i| {
        let id = i["menuNavigationItemRenderer"]["navigationEndpoint"]["watchPlaylistEndpoint"]["playlistId"].as_str()?;
        id.starts_with("RDAMPL").then(|| id.to_owned())
    })
}

/// Your own playlists have the editable header.
fn owned(two: &Value) -> bool {
    !two["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0]["musicEditablePlaylistDetailHeaderRenderer"].is_null()
}

/// Songs YouTube Music suggests for one of your own playlists, and the token that asks for
/// the next batch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SuggestedSongs {
    pub tracks: Vec<Track>,
    pub next: Option<String>,
}

/// A batch of an own playlist's suggestions. The playlist's page, loaded to show it, names
/// the token of its extra sections ([`Collection::suggestions_token`]); with that, at most
/// two asks: the sections hold a Suggestions shelf, usually empty, with a reload token,
/// and the reload token brings the songs and the next one. With `refresh`, `token` is
/// such a reload token, for the next batch: one ask.
pub async fn playlist_suggestions(api: &Api, token: &str, refresh: bool) -> anyhow::Result<SuggestedSongs> {
    if refresh {
        return suggestions_batch(api, token).await;
    }
    let v = api.call_signed_in("browse", json!({ "continuation": token })).await?;
    let first = parse_suggested_section(&v["continuationContents"]["sectionListContinuation"]["contents"]);
    match first.next.as_deref() {
        Some(next) if first.tracks.is_empty() => suggestions_batch(api, next).await,
        _ => Ok(first),
    }
}

async fn suggestions_batch(api: &Api, token: &str) -> anyhow::Result<SuggestedSongs> {
    let v = api.call_signed_in("browse", json!({ "continuation": token })).await?;
    let shelf = &v["continuationContents"]["musicShelfContinuation"];
    anyhow::ensure!(!shelf.is_null(), "no suggestions page");
    Ok(suggested_songs(shelf))
}

/// The token of an own playlist's extra sections; other pages have none.
fn suggestions_token(page: &Value) -> Option<String> {
    let two = &page["contents"]["twoColumnBrowseResultsRenderer"];
    owned(two).then(|| continuation(&two["secondaryContents"]["sectionListRenderer"]))?
}

/// The Suggestions shelf of the extra sections: any songs it already holds, and its token.
fn parse_suggested_section(sections: &Value) -> SuggestedSongs {
    let shelf = arr(sections).iter().map(|s| &s["musicShelfRenderer"]).find(|s| !s.is_null());
    shelf.map(suggested_songs).unwrap_or_default()
}

fn suggested_songs(shelf: &Value) -> SuggestedSongs {
    let c = &shelf["continuations"][0];
    let next = c["reloadContinuationData"]["continuation"].as_str().or_else(|| c["nextContinuationData"]["continuation"].as_str());
    let tracks = arr(&shelf["contents"])
        .iter()
        .map(|i| &i["musicResponsiveListItemRenderer"])
        .filter(|r| r["musicItemRendererDisplayPolicy"].as_str() != Some("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT"))
        .filter_map(list_item)
        .collect();
    SuggestedSongs { tracks, next: next.map(str::to_owned) }
}

/// A page of a list's songs: the songs, their entry ids, and the next page's token.
type ListPage = (Vec<Track>, Vec<Option<String>>, Option<String>);

/// A podcast show's own page names the show in its header, not on each episode: they get it
/// here, as they have it everywhere else.
fn name_show(tracks: &mut [Track], show: Option<&Link>) {
    let Some(show) = show else { return };
    for t in tracks.iter_mut().filter(|t| t.artists.is_empty()) {
        t.artists.push(show.clone());
    }
}

/// A next page's songs; none when it isn't a page of songs. `show` as for [`playlist_more`].
fn playlist_continuation(v: &Value, show: Option<&Link>) -> Option<ListPage> {
    let items = &v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"];
    if !items.is_null() {
        let (mut tracks, ids, token) = list_page(arr(items));
        name_show(&mut tracks, show);
        return Some((tracks, ids, token));
    }
    let cont = &v["continuationContents"];
    // A podcast show's episodes continue as a plain shelf.
    let shelf = if cont["musicPlaylistShelfContinuation"].is_null() { &cont["musicShelfContinuation"] } else { &cont["musicPlaylistShelfContinuation"] };
    if shelf.is_null() {
        return None;
    }
    let (mut tracks, ids, token) = list_page(arr(&shelf["contents"]));
    name_show(&mut tracks, show);
    Some((tracks, ids, token.or_else(|| continuation(shelf))))
}

/// A row YouTube Music shows greyed out: a video that was hidden, made private or deleted,
/// one this account or country can't have, or one only its own site won't play. The row
/// doesn't say which (see [`keep_playable`]).
fn greyed_out(row: &Value) -> bool {
    row["musicItemRendererDisplayPolicy"].as_str() == Some("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT")
}

/// A page of a playlist's songs, or the library's, with its greyed out rows looked into.
async fn list_browse(api: &Api, body: Value, account: Option<&Session>) -> anyhow::Result<Value> {
    let mut page = api.call_with("browse", body, account).await?;
    let ask = |ids: Vec<String>| async move { crate::innertube::queue_videos(&crate::proxy::http(), &ids).await };
    if !keep_playable(&mut page, api.restricted(), ask).await {
        crate::downloads::hold_cleanup();
    }
    Ok(page)
}

/// Takes the mark off a page's greyed out rows that YouTube does play, so they're listed.
/// The page waits on this, so it gets 4 seconds; those not checked by then stay hidden.
/// Returns whether all were checked. `ask` is [`crate::innertube::queue_videos`], which a
/// page with none of them doesn't call, nor one in Restricted Mode (`restricted`): the
/// answer would bring back videos that greyed out.
async fn keep_playable<F: Future<Output = anyhow::Result<Value>>>(page: &mut Value, restricted: bool, ask: impl Fn(Vec<String>) -> F) -> bool {
    let mut ids = Vec::new();
    each_greyed(page, &mut |row| ids.extend(row["playlistItemData"]["videoId"].as_str().map(str::to_owned)));
    if ids.is_empty() || restricted {
        return ids.is_empty();
    }
    let greyed = ids.len();
    let (mut playable, mut unchecked) = (HashSet::new(), greyed);
    // Out of time, what's confirmed by then still counts.
    let _ = tokio::time::timeout(std::time::Duration::from_secs(4), which_play(ids, &mut playable, &mut unchecked, ask)).await;
    if unchecked > 0 {
        log::warn!("playlist: couldn't check {unchecked} of {greyed} greyed out rows, leaving them out");
    }
    let mut kept = 0;
    each_greyed(page, &mut |row| {
        if !row["playlistItemData"]["videoId"].as_str().is_some_and(|id| playable.contains(id)) {
            return;
        }
        kept += 1;
        row["musicItemRendererDisplayPolicy"] = Value::Null;
        // Greyed out, a row has no link to say what it plays: a video, unless it names an
        // album. It's told as a channel's upload is.
        if text(&row["flexColumns"][2]["musicResponsiveListItemFlexColumnRenderer"]["text"]).is_none() {
            row["overlay"] = json!({"musicVideoType": "MUSIC_VIDEO_TYPE_UGC"});
        }
    });
    log::info!("playlist: {kept} of {greyed} greyed out rows play");
    unchecked == 0
}

/// Calls `f` with each greyed out song row on a page.
fn each_greyed(v: &mut Value, f: &mut dyn FnMut(&mut Value)) {
    match v {
        Value::Object(m) => match m.get_mut("musicResponsiveListItemRenderer") {
            Some(row) if greyed_out(row) => f(row),
            Some(_) => {}
            None => m.values_mut().for_each(|v| each_greyed(v, f)),
        },
        Value::Array(a) => a.iter_mut().for_each(|v| each_greyed(v, f)),
        _ => {}
    }
}

/// The most requests to check one page's greyed out rows: enough to find two deleted
/// videos among a hundred (27 at worst). With more of them, those not reached stay hidden.
const CHECKS_MAX: usize = 32;

/// Adds those of these videos that play to `playable`, and takes each one YouTube answered
/// for off `unchecked`. One that's gone refuses the whole lot (`ask` gives `Null`), so a lot
/// is asked again in halves, until the one is alone. A lot that fails is left unchecked.
async fn which_play<F: Future<Output = anyhow::Result<Value>>>(ids: Vec<String>, playable: &mut HashSet<String>, unchecked: &mut usize, ask: impl Fn(Vec<String>) -> F) {
    let (mut lots, mut left) = (vec![ids], CHECKS_MAX);
    while !lots.is_empty() && left > 0 {
        lots.truncate(left);
        left -= lots.len();
        // Each as it comes, so a slow one doesn't lose the others to the time limit.
        let ask = |lot: Vec<String>| {
            let answer = ask(lot.clone());
            async { (answer.await, lot) }
        };
        let mut asked: FuturesUnordered<_> = lots.drain(..).map(ask).collect();
        while let Some((answer, lot)) = asked.next().await {
            match answer {
                Ok(Value::Null) if lot.len() > 1 => {
                    let (a, b) = lot.split_at(lot.len() / 2);
                    lots.extend([a.to_vec(), b.to_vec()]);
                }
                Ok(Value::Null) => *unchecked -= 1,
                Ok(answer) => {
                    let queued: Vec<&Value> = arr(&answer["queueDatas"]).iter().map(|q| &q["content"]["playlistPanelVideoRenderer"]).filter(|r| r["videoId"].is_string()).collect();
                    *unchecked -= queued.len().min(lot.len());
                    playable.extend(queued.iter().filter(|r| r["unplayableText"].is_null()).filter_map(|r| r["videoId"].as_str().map(str::to_owned)));
                }
                Err(e) => log::debug!("checking greyed out rows: {e:#}"),
            }
        }
    }
}

/// Song rows, each one's playlist entry id (`setVideoId`, what removing it takes), and the
/// token for the next page when the list continues. Greyed out rows are left out, as
/// YouTube hides them: queued, each one failed and was skipped (#713). Those that do play
/// have lost the mark by now ([`keep_playable`]).
fn list_page(items: &[Value]) -> (Vec<Track>, Vec<Option<String>>, Option<String>) {
    let (tracks, ids) = items
        .iter()
        .filter_map(|i| {
            let r = &i["musicResponsiveListItemRenderer"];
            if r.is_null() {
                // A podcast show's page lists its episodes this way.
                return Some((episode(&i["musicMultiRowListItemRenderer"])?, None));
            }
            if greyed_out(r) {
                return None;
            }
            Some((list_item(r)?, r["playlistItemData"]["playlistSetVideoId"].as_str().map(str::to_owned)))
        })
        .unzip();
    (tracks, ids, item_token(items))
}

// ----------------------------------------------------------------------- artists

/// `auth`: ask as the account, so the page says whether it's subscribed.
pub async fn artist(api: &Api, id: &str, auth: bool) -> anyhow::Result<ArtistPage> {
    if uploaded(id) {
        return upload_artist(api, id).await;
    }
    let asked = std::time::Instant::now();
    let body = json!({ "browseId": id });
    // The page is anyone's to see: a session YouTube turns away gets it signed out, the
    // way a revoked one is answered anyway.
    let (v, fell_back) = match api.call("browse", body.clone(), auth).await {
        Err(e) if auth && api.account().is_some() && crate::ytmapi::session_refused(&e) => {
            log::warn!("artist {id} signed in: {e:#}; asking signed out");
            (api.call("browse", body, false).await?, true)
        }
        r => (r?, false),
    };
    let mut page = parse_artist(&v, id).ok_or_else(|| anyhow::anyhow!("YouTube Music returned an empty artist page"))?;
    page.asked = asked;
    if auth && api.account().is_some() && answered_signed_out(fell_back, &v) {
        unknown_subscription(&mut page);
    }
    Ok(page)
}

/// A signed-in ask answered as no one: by the fallback, or a session Google revoked.
fn answered_signed_out(fell_back: bool, v: &Value) -> bool {
    fell_back || crate::ytmapi::logged_out(v)
}

/// Whether the account subscribes isn't known: no pill, rather than a Subscribe that
/// would only fail.
fn unknown_subscription(page: &mut ArtistPage) {
    page.subscribed = false;
    page.channel_id = None;
}

fn parse_artist(v: &Value, id: &str) -> Option<ArtistPage> {
    let h = ["musicImmersiveHeaderRenderer", "musicVisualHeaderRenderer"].iter().map(|k| &v["header"][*k]).find(|h| !h.is_null())?;
    let name = text(&h["title"])?;
    let sub = &h["subscriptionButton"]["subscribeButtonRenderer"];
    let subscribers = text(&sub["subscriberCountText"]).or_else(|| text(&sub["shortSubscriberCountText"])).and_then(|t| count(&t));
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let me = Link { name: name.clone(), id: Some(id.to_owned()) };
    let mut page = ArtistPage {
        id: id.to_owned(),
        banner: thumbs(&h["thumbnail"]["musicThumbnailRenderer"]),
        subscribers,
        monthly_audience: text(&h["monthlyListenerCount"]).and_then(|t| count(&t)),
        subscribed: sub["subscribed"].as_bool().unwrap_or(false),
        channel_id: sub["channelId"].as_str().map(str::to_owned),
        mix: h["startRadioButton"]["buttonRenderer"]["navigationEndpoint"]["watchEndpoint"]["playlistId"].as_str().map(str::to_owned),
        asked: std::time::Instant::now(),
        description: description(&h["description"]),
        top: Vec::new(),
        top_playlist: None,
        releases: Vec::new(),
        videos: Vec::new(),
        library: Vec::new(),
        library_list: None,
        playlists: Vec::new(),
        similar: Vec::new(),
        stations: Vec::new(),
        name,
    };
    for s in sections {
        let shelf = &s["musicShelfRenderer"];
        if !shelf.is_null() && page.top.is_empty() {
            page.top = arr(&shelf["contents"]).iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"])).collect();
            let ep = if shelf["bottomEndpoint"].is_null() { &shelf["title"]["runs"][0]["navigationEndpoint"] } else { &shelf["bottomEndpoint"] };
            page.top_playlist = ep["browseEndpoint"]["browseId"].as_str().map(|b| b.strip_prefix("VL").unwrap_or(b).to_owned());
            continue;
        }
        if page.description.is_none() {
            page.description = description(&s["musicDescriptionShelfRenderer"]["description"]);
        }
        let carousel = &s["musicCarouselShelfRenderer"];
        let header = &carousel["header"]["musicCarouselShelfBasicHeaderRenderer"];
        // "From your library": its title leads to the artist's songs in your library ("MPLA"
        // and their channel), whatever language it's in.
        if let Some(list) = header["title"]["runs"][0]["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str().filter(|b| library_artist(b)) {
            page.library_list = Some(list.to_owned());
            page.library = arr(&carousel["contents"]).iter().filter_map(|i| two_row(&i["musicTwoRowItemRenderer"])).collect();
            continue;
        }
        let title = text(&header["title"]).unwrap_or_default();
        // Release cards list the year, singles their kind before it ("Single • 2026", in
        // the language asked for); spell out the kind for albums too. Not the artist: the
        // page is theirs, and the name would push the year off the card.
        let cards = two_rows(arr(&carousel["contents"]));
        let single = title.starts_with("Single");
        let mut releases = Vec::new();
        for card in cards {
            match card.target {
                Target::Album(_) => releases.push(artist_release_card(card, &me, single)),
                Target::Playlist(_) => page.playlists.push(card),
                Target::Artist(_) => page.similar.push(card),
                Target::Song(_) => page.videos.push(card),
            }
        }
        if !releases.is_empty() {
            let source = artist_release_source(header, single);
            let existing = source.as_ref().and_then(|source| page.releases.iter_mut().find(|shelf| {
                matches!(&shelf.load, ArtistReleaseLoad::Ready(existing) if existing == source)
            }));
            if let Some(shelf) = existing {
                shelf.cards.extend(releases);
            } else {
                let load = source.map_or(ArtistReleaseLoad::Exhausted, ArtistReleaseLoad::Ready);
                page.releases.push(ArtistReleaseShelf { title, cards: releases, load });
            }
        }
    }
    Some(page)
}

fn artist_release_source(header: &Value, single: bool) -> Option<ArtistReleaseSource> {
    let endpoints = [
        &header["moreContentButton"]["buttonRenderer"]["navigationEndpoint"],
        &header["title"]["runs"][0]["navigationEndpoint"],
    ];
    endpoints.iter().find_map(|ep| {
        let ep = &ep["browseEndpoint"];
        Some(ArtistReleaseSource {
            browse_id: ep["browseId"].as_str()?.to_owned(),
            params: ep["params"].as_str()?.to_owned(),
            continuation: None,
            single,
        })
    })
}

pub fn artist_release_card(mut card: Card, artist: &Link, single: bool) -> Card {
    let fallback = if single { "Single" } else { "Album" };
    let (kind, rest) = card.subtitle.split_once(" • ").unwrap_or((fallback, &card.subtitle));
    card.subtitle = [kind, rest].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • ");
    if card.links.is_empty() {
        card.links = vec![artist.clone()];
    }
    card
}

pub async fn artist_releases(api: &Api, source: &ArtistReleaseSource, auth: bool) -> anyhow::Result<ArtistReleasePage> {
    let mut body = json!({ "browseId": source.browse_id, "params": source.params });
    if let Some(token) = &source.continuation {
        body["continuation"] = json!(token);
    }
    let v = match api.call("browse", body.clone(), auth).await {
        Err(err) if auth && crate::ytmapi::session_refused(&err) => api.call("browse", body, false).await?,
        result => result?,
    };
    parse_artist_releases(&v, source.continuation.as_deref())
}

fn parse_artist_releases(v: &Value, current: Option<&str>) -> anyhow::Result<ArtistReleasePage> {
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let mut pages: Vec<_> = if current.is_some() {
        grid_continuation_items(v).into_iter().collect()
    } else {
        sections.iter().filter_map(|s| {
            let grid = &s["gridRenderer"];
            Some((grid["items"].as_array()?.as_slice(), grid_next(grid)))
        }).collect()
    };
    let mut cards: Vec<Card> = pages.iter().flat_map(|(items, _)| two_rows(items)).collect();
    if current.is_none() && cards.is_empty() {
        for items in sections.iter().filter_map(|s| s["musicCarouselShelfRenderer"]["contents"].as_array()) {
            cards.extend(two_rows(items));
            pages.push((items.as_slice(), item_token(items)));
        }
    }
    let next = pages.iter_mut().find_map(|(_, next)| next.take());
    cards.retain(|c| matches!(c.target, Target::Album(_)));
    let empty = !pages.is_empty() && pages.iter().all(|(items, _)| items.is_empty());
    anyhow::ensure!(empty || !cards.is_empty() || next.is_some(), "unrecognised artist releases page");
    anyhow::ensure!(!next.as_deref().is_some_and(|token| token.is_empty() || Some(token) == current), "invalid artist releases continuation");
    Ok((cards, next))
}

/// Live broadcasts and artist stations belonging to `artist_id`.
/// YouTube Music's artist `browse` omits stations, so we search Videos in English for
/// `"<artist> station"` (signed out) and keep only live items linked to `artist_id`.
pub async fn artist_stations(api: &Api, artist_id: &str, artist_name: &str) -> anyhow::Result<Vec<Track>> {
    if uploaded(artist_id) || artist_name.trim().is_empty() {
        return Ok(Vec::new());
    }
    let query = format!("{} station", artist_name.trim());
    let v = api.call_in_english("search", json!({ "query": query, "params": Filter::Videos.params() }), false).await?;
    let rows = search_rows(&v);
    let tracks = rows.iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"]));
    Ok(filter_artist_stations(tracks, artist_id))
}

fn filter_artist_stations(tracks: impl IntoIterator<Item = Track>, artist_id: &str) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<Track> = tracks
        .into_iter()
        .filter(|t| t.live.is_some() && t.artists.iter().any(|l| l.id.as_deref() == Some(artist_id)))
        .filter(|t| seen.insert(t.id.clone()))
        .collect();
    out.sort_by_key(|t| matches!(t.live, Some(crate::model::LiveKind::Live)));
    out
}

// ------------------------------------------------------------- radio and explore

/// Songs to play after `video_id` (its radio), at least `limit` when there are enough.
/// A music video's radio is music videos only (a song's is songs): then those, rather
/// than nothing. Its song's radio is the one to ask for.
/// A song's first page of comments: its Comments tab (Up next, Lyrics, Comments, Related)
/// holds the token for it. `None`: the song has comments turned off (the tab is then just
/// a message) or has no such tab.
pub async fn comments(api: &Api, video_id: &str, auth: bool) -> anyhow::Result<Option<Value>> {
    let watch = api.call("next", json!({ "videoId": video_id }), auth).await?;
    let tabs = &watch["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"];
    let mut tabs = tabs.as_array().into_iter().flatten();
    // By its title in English; in another language by its content: Up next holds the
    // queue, Lyrics and Related are pages of their own, Comments a list loaded later.
    let tab = tabs.clone().find(|t| t["tabRenderer"]["title"] == "Comments").or_else(|| tabs.find(|t| !t["tabRenderer"]["content"]["sectionListRenderer"].is_null()));
    let Some(token) = tab.and_then(|t| first_string(&t["tabRenderer"]["content"], "continuation")) else { return Ok(None) };
    api.call("next", json!({ "continuation": token }), auth).await.map(Some)
}

/// The lyrics YouTube Music shows on a song's Lyrics tab (licensed from Musixmatch or
/// LyricFind), and whether every request for them was answered. The web player's page has
/// them as plain text, the mobile app's with each line's time. Signed out, so looking them
/// up leaves no trace on the account.
pub async fn lyrics(api: &Api, video_id: &str, song_ms: i32) -> anyhow::Result<(Vec<crate::lyrics::Lyrics>, bool)> {
    let watch = api.call("next", json!({ "videoId": video_id }), false).await?;
    let tabs = &watch["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"];
    // The Lyrics tab by its page (`MPLY…`), whatever language the tab's title is in.
    let Some(id) = arr(tabs).iter().filter_map(|t| t["tabRenderer"]["endpoint"]["browseEndpoint"]["browseId"].as_str()).find(|id| id.starts_with("MPLY")) else { return Ok((vec![], true)) };
    let http = crate::proxy::http();
    let (page, timed) = tokio::join!(api.call("browse", json!({ "browseId": id }), false), crate::innertube::timed_lyrics(&http, id));
    Ok(tab_lyrics(page, timed, song_ms))
}

/// The lyrics in a Lyrics tab's web page and in the mobile app's (`timed`), and whether
/// both answered.
fn tab_lyrics(page: anyhow::Result<Value>, timed: anyhow::Result<Value>, song_ms: i32) -> (Vec<crate::lyrics::Lyrics>, bool) {
    let answered = page.is_ok() && timed.is_ok();
    let [page, timed] = [page, timed].map(|r| {
        r.unwrap_or_else(|e| {
            log::info!("youtube lyrics: {e:#}");
            Value::Null
        })
    });
    let text: String = arr(&page["contents"]["sectionListRenderer"]["contents"])
        .iter()
        .flat_map(|s| arr(&s["musicDescriptionShelfRenderer"]["description"]["runs"]))
        .filter_map(|r| r["text"].as_str())
        .collect();
    (crate::lyrics::from_youtube(&text, &timed, song_ms), answered)
}

/// The `browseId` of a song's Related tab (`MPTR…`) from a `next` response.
fn related_browse_id(watch: &Value) -> Option<&str> {
    let tabs = arr(&watch["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"]);
    tabs.iter()
        .filter_map(|t| {
            let tr = &t["tabRenderer"];
            let id = tr["endpoint"]["browseEndpoint"]["browseId"].as_str()?;
            (id.starts_with("MPTR") || tr["title"] == "Related").then_some(id)
        })
        .next()
}

/// Parses shelves from a `browse` response for a song's Related tab.
fn parse_related(page: &Value) -> Vec<Shelf> {
    shelves(&page["contents"]["sectionListRenderer"]["contents"], false)
}

/// Related songs, playlists, and artists for `video_id`, from its Related tab (`MPTR…`).
pub async fn related(api: &Api, video_id: &str, auth: bool) -> anyhow::Result<Vec<Shelf>> {
    let watch = api.call("next", json!({ "videoId": video_id }), auth).await?;
    let Some(id) = related_browse_id(&watch) else { return Ok(Vec::new()) };
    let page = api.call("browse", json!({ "browseId": id }), auth).await?;
    Ok(parse_related(&page))
}

/// The songs of a Related tab's first shelf of them ("You might also like"), told by what it
/// holds, as its title comes in the language asked for.
pub fn related_songs(shelves: Vec<Shelf>) -> Vec<Track> {
    shelves.into_iter().find_map(|s| match s.kind {
        ShelfKind::Songs { tracks, episodes: false, .. } if !tracks.is_empty() => Some(tracks),
        _ => None,
    }).unwrap_or_default()
}

/// What to look a song's lyrics up by where only names match (LRCLib): its title without
/// what marks a music video, a leading "Artist - " or a closing "(feat. …)", and its first
/// artist.
pub fn lyrics_names(t: &Track) -> (String, String) {
    let title = without_artist(&song_title(&t.title), t);
    (without_guests(&title).to_owned(), t.artists.first().map(|a| a.name.clone()).unwrap_or_default())
}

/// How many songs a playlist header's second subtitle says it has: "[views •] 39 songs
/// [• duration]". In English by the word, in another language by where it stands.
fn song_count(subtitle: &Value) -> Option<u64> {
    let parts: Vec<&str> = runs(subtitle).filter_map(|r| r["text"].as_str()).filter(|t| t.trim() != "•").collect();
    let part = parts
        .iter()
        .find(|t| ["song", "track", "episode", "video"].iter().any(|w| t.contains(w)))
        .or(parts.get(if parts.len() == 3 { 1 } else { 0 }))?;
    // Some languages put words first ("عدد الأغاني: 125").
    leading_int(&part[part.find(|c: char| c.is_ascii_digit())?..])
}

/// The whole number `s` starts with, its digits grouped by commas, dots or spaces as a
/// language writes them ("1,046", "1.046", "1 046"); `None` when it doesn't start with one.
fn leading_int(s: &str) -> Option<u64> {
    let mut digits = String::new();
    let mut chars = s.trim_start().chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if digits.is_empty() || !matches!(c, ',' | '.' | ' ' | '\u{a0}' | '\u{202f}') || !chars.peek().is_some_and(char::is_ascii_digit) {
            break;
        }
    }
    digits.parse().ok()
}

/// A song or video by its id alone, as the queue lists it. `None`: there's no such thing.
pub async fn song(api: &Api, video_id: &str, auth: bool) -> anyhow::Result<Option<Track>> {
    let v = api.call("next", song_body(video_id), auth).await?;
    Ok(panel_page(song_panel(&v)).0.into_iter().map(|(t, _)| t).find(|t| t.id == video_id))
}

fn song_body(video_id: &str) -> Value {
    json!({"videoId": video_id, "isAudioOnly": true, "enablePersistentPlaylistPanel": true})
}

fn song_panel(v: &Value) -> &Value {
    &v["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]
        ["musicQueueRenderer"]["content"]["playlistPanelRenderer"]
}

/// Resolve an unlinked credit when the listener clicks it. The song's own credits
/// can link an artist the album only names, without looking up artists by name alone.
pub async fn song_artist(api: &Api, video_id: &str, name: &str, auth: bool) -> anyhow::Result<Option<String>> {
    let v = api.call("next", song_body(video_id), auth).await?;
    Ok(song_artist_in(&v, video_id, name))
}

/// `song_artist` in a `next` answer: the profile the song's byline links `name` to, if
/// every credit of that name links that one.
fn song_artist_in(v: &Value, video_id: &str, name: &str) -> Option<String> {
    let r = arr(&song_panel(v)["contents"]).iter().find_map(|i| {
        let wrapped = &i["playlistPanelVideoWrapperRenderer"]["primaryRenderer"]["playlistPanelVideoRenderer"];
        let r = if wrapped.is_null() { &i["playlistPanelVideoRenderer"] } else { wrapped };
        (r["videoId"].as_str() == Some(video_id)).then_some(r)
    })?;
    artist_profile(name, &byline_credits(&r["longBylineText"])).map(str::to_owned)
}

/// A watch panel byline's credits, before its first "•": the linked artists and the names
/// it leaves unlinked, not the album or the year after.
fn byline_credits(byline: &Value) -> Vec<Link> {
    let all = arr(&byline["runs"]);
    let end = all.iter().position(|r| r["text"].as_str().is_some_and(|t| t.trim() == "\u{2022}")).unwrap_or(all.len());
    let all = &all[..end];
    let artist = |r: &Value| r["navigationEndpoint"].is_null() || matches!(upload_page(r).or_else(|| page_type(r)), Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL"));
    (0..all.len())
        .filter(|&i| !joins_names(all, i) && artist(&all[i]))
        .filter_map(|i| Some(Link { name: all[i]["text"].as_str()?.trim().to_owned(), id: browse_id(&all[i]) }))
        .collect()
}

/// The page a music.youtube.com address stands for: an artist's `@handle`, an album's list.
pub async fn resolve(api: &Api, url: &str) -> anyhow::Result<Option<Target>> {
    let v = api.call("navigation/resolve_url", json!({ "url": url }), false).await?;
    Ok(v["endpoint"]["browseEndpoint"]["browseId"].as_str().and_then(crate::link::page))
}

/// The first string keyed `key` anywhere under `v`.
fn first_string(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Object(m) => m.get(key).and_then(Value::as_str).map(str::to_owned).or_else(|| m.values().find_map(|x| first_string(x, key))),
        Value::Array(a) => a.iter().find_map(|x| first_string(x, key)),
        _ => None,
    }
}

/// One line of a song's credits: a role as YouTube Music names it ("Written by", in the
/// song info language) and who.
#[derive(Clone, Debug, PartialEq)]
pub struct Credit {
    pub role: String,
    pub names: Vec<String>,
}

/// A song's credits, as YouTube Music's "View song credits" shows them. Empty when it has
/// none: music videos and other uploads don't, only songs.
pub async fn credits(api: &Api, video_id: &str) -> anyhow::Result<Vec<Credit>> {
    match api.call("browse", json!({ "browseId": format!("MPTC{video_id}") }), false).await {
        // What it has no credits page for, YouTube Music says isn't there.
        Err(e) if e.downcast_ref::<crate::ytmapi::ApiError>().is_some_and(|a| a.status == 404) => Ok(Vec::new()),
        r => Ok(parse_credits(&r?)),
    }
}

/// The credits dialog's sections, each a role and its names, one per line.
fn parse_credits(v: &Value) -> Vec<Credit> {
    let Some(dialog) = find_key(v, "dismissableDialogRenderer") else { return Vec::new() };
    arr(&dialog["sections"])
        .iter()
        .filter_map(|s| {
            let s = &s["dismissableDialogContentSectionRenderer"];
            let names: Vec<String> = text(&s["subtitle"])?.lines().map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned).collect();
            (!names.is_empty()).then(|| Credit { role: text(&s["title"]).unwrap_or_default(), names })
        })
        .collect()
}

/// A radio's songs, and the chips for other mixes from the same song.
#[derive(Default)]
pub struct Radio {
    pub tracks: Vec<Track>,
    pub chips: Vec<RadioChip>,
}

/// A song's radio, or with `mix` a list's own (an album's, playlist's or artist's, from
/// its page), as YouTube Music's Start mix plays it, or a chip's (`RadioChip`).
pub async fn radio(api: &Api, video_id: &str, mix: Option<&str>, auth: bool, limit: usize) -> anyhow::Result<Radio> {
    let body = match mix {
        Some(mix) => json!({ "playlistId": mix, "params": "wAEB", "enablePersistentPlaylistPanel": true, "isAudioOnly": true }),
        None => json!({
            "playlistId": format!("RDAMVM{video_id}"),
            "params": "wAEB8gECeAE%3D",
            "enablePersistentPlaylistPanel": true,
            "isAudioOnly": true,
            "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
        }),
    };
    let v = api.call("next", body, auth).await?;
    let queue = &v["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]
        ["tabRenderer"]["content"]["musicQueueRenderer"];
    let (mut items, mut token) = panel_page(&queue["content"]["playlistPanelRenderer"]);
    // A chip's first page is enough: its next ones are mostly the same songs again.
    let chip = mix.is_some_and(is_chip_mix);
    while !chip && radio_tracks(&items, chip).count() < limit {
        let Some(t) = token.take() else { break };
        let body = json!({ "continuation": t, "enablePersistentPlaylistPanel": true, "isAudioOnly": true });
        let v = api.call("next", body, auth).await?;
        let (more, next) = panel_page(&v["continuationContents"]["playlistPanelContinuation"]);
        if more.is_empty() {
            break;
        }
        items.extend(more);
        token = next;
    }
    Ok(Radio { tracks: radio_tracks(&items, chip).cloned().collect(), chips: radio_chips(queue) })
}

/// The chips over a radio's songs (its `musicQueueRenderer`), without any that play no mix.
fn radio_chips(queue: &Value) -> Vec<RadioChip> {
    arr(&queue["subHeaderChipCloud"]["chipCloudRenderer"]["chips"])
        .iter()
        .map(|c| &c["chipCloudChipRenderer"])
        .filter_map(|c| {
            let mix = c["navigationEndpoint"]["queueUpdateCommand"]["fetchContentsCommand"]["watchEndpoint"]["playlistId"].as_str()?;
            Some(RadioChip { title: text(&c["text"])?, mix: mix.to_owned(), selected: c["isSelected"].as_bool().unwrap_or(false) })
        })
        .collect()
}

/// Whether a mix is a chip's other than All, whose mix is the song's radio.
fn is_chip_mix(id: &str) -> bool {
    id.starts_with("RDAT")
}

/// A radio's songs, without its videos (`is_video`); all of it when it's videos only, or a
/// chip's (`chip`), which is mostly videos: each plays as its song, as anywhere else.
fn radio_tracks(items: &[(Track, bool)], chip: bool) -> impl Iterator<Item = &Track> {
    let songs = !chip && items.iter().any(|(_, video)| !video);
    items.iter().filter(move |(_, video)| !songs || !video).map(|(t, _)| t)
}

/// The queue YouTube Music keeps for the account across devices: what the phone (or
/// the web player) last played, the way music.youtube.com picks it up when it opens.
/// Only Premium accounts have one; others get `None`.
pub async fn server_queue(api: &Api) -> anyhow::Result<Option<ServerQueue>> {
    let body = json!({"watchNextType": "WATCH_NEXT_TYPE_GET_QUEUE", "queueContextParams": "", "enablePersistentPlaylistPanel": true, "isAudioOnly": true});
    let v = api.call_signed_in("next", body).await?;
    Ok(parse_server_queue(&v))
}

pub struct ServerQueue {
    pub tracks: Vec<Track>,
    /// The song that was playing.
    pub index: usize,
    /// When it was last listened to, in unix seconds (0 if YouTube didn't say).
    pub watched_at: u64,
}

fn parse_server_queue(v: &Value) -> Option<ServerQueue> {
    let queue = &v["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["musicQueueRenderer"];
    let (mut tracks, mut index) = (Vec::new(), None);
    for i in arr(&queue["content"]["playlistPanelRenderer"]["contents"]) {
        let wrapped = &i["playlistPanelVideoWrapperRenderer"]["primaryRenderer"]["playlistPanelVideoRenderer"];
        let r = if wrapped.is_null() { &i["playlistPanelVideoRenderer"] } else { wrapped };
        let Some(t) = panel_item(r) else { continue };
        if r["selected"].as_bool() == Some(true) {
            index = Some(tracks.len());
        }
        tracks.push(t);
    }
    let watched_at = queue["musicQueueConfig"]["musicQueueRestorationInfo"]["lastWatchTimestamp"]["seconds"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(ServerQueue { index: index?, tracks, watched_at })
}

/// A radio page's tracks, each with whether it's a video (`is_video`).
fn panel_page(panel: &Value) -> (Vec<(Track, bool)>, Option<String>) {
    let tracks = arr(&panel["contents"])
        .iter()
        .filter_map(|i| {
            let wrapped = &i["playlistPanelVideoWrapperRenderer"]["primaryRenderer"]["playlistPanelVideoRenderer"];
            let r = if wrapped.is_null() { &i["playlistPanelVideoRenderer"] } else { wrapped };
            Some((panel_item(r)?, is_video(r)))
        })
        .collect();
    let token = panel["continuations"][0]["nextRadioContinuationData"]["continuation"].as_str().map(str::to_owned);
    (tracks, token)
}

pub struct Charts {
    /// Most played songs, when the chart page has a songs shelf.
    pub top: Vec<Track>,
    pub playlists: Vec<Card>,
    /// Channel IDs of the chart's top artists.
    pub artists: Vec<String>,
    /// The countries with charts of their own, and [`GLOBAL`], each with whether these are its.
    pub countries: Vec<(String, bool)>,
}

/// The code of the charts for the whole world.
pub const GLOBAL: &str = "ZZ";

/// Charts for `country`, else the one in Settings › Song info, or the global ones where
/// YouTube Music has none for it.
pub async fn charts(api: &Api, country: Option<&str>) -> anyhow::Result<Charts> {
    let body = json!({ "browseId": "FEmusic_charts", "params": "sgYPRkVtdXNpY19leHBsb3Jl", "formData": { "selectedValues": [country.unwrap_or(api.locale().gl)] } });
    Ok(parse_charts(&api.call("browse", body, false).await?))
}

fn parse_charts(v: &Value) -> Charts {
    let countries = arr(&v["frameworkUpdates"]["entityBatchUpdate"]["mutations"])
        .iter()
        .map(|m| &m["payload"]["musicFormBooleanChoice"])
        .filter_map(|c| Some((c["opaqueToken"].as_str()?.to_owned(), c["selected"] == true)))
        // Only those the app has a name for.
        .filter(|(code, _)| code == GLOBAL || crate::locale::country(code).is_some())
        .collect();
    let mut c = Charts { top: Vec::new(), playlists: Vec::new(), artists: Vec::new(), countries };
    let sections = &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"];
    for s in arr(sections) {
        for i in arr(&s["musicCarouselShelfRenderer"]["contents"]).iter().filter(|i| !is_video(i)) {
            if let Some(card) = two_row(&i["musicTwoRowItemRenderer"]) {
                if matches!(card.target, Target::Playlist(_)) {
                    c.playlists.push(card);
                }
                continue;
            }
            let r = &i["musicResponsiveListItemRenderer"];
            if let Some(Card { target: Target::Artist(id), .. }) = list_card(r) {
                c.artists.push(id);
            } else if c.top.len() < 100
                && let Some(t) = list_item(r)
            {
                c.top.push(t);
            }
        }
    }
    c
}

/// New albums and singles (personalised when signed in).
pub async fn new_albums(api: &Api, auth: bool) -> anyhow::Result<Vec<Card>> {
    let v = api.call("browse", json!({ "browseId": "FEmusic_new_releases_albums" }), auth).await?;
    let sections = &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"];
    Ok(grid_cards(arr(sections)))
}

fn grid_cards(sections: &[Value]) -> Vec<Card> {
    sections
        .iter()
        .flat_map(|s| arr(&s["gridRenderer"]["items"]))
        .filter_map(|i| two_row(&i["musicTwoRowItemRenderer"]))
        .collect()
}

// ------------------------------------------------------------------------ library

/// Saved playlists or albums: a library page, opened with its fixed continuation token
/// (that's how music.youtube.com sorts it by recent activity), then every following page.
/// `true` second: every page loaded, so a list it lacks really isn't in the library.
async fn saved(api: &Api, token: &str) -> anyhow::Result<(Vec<Card>, bool)> {
    let v = api.call_signed_in("browse", json!({ "continuation": token })).await?;
    // Not a library grid we can read (no contents list, or another layout): leaves the rest unknown.
    let Some(sections) = library_sections(&v) else {
        return Ok((Vec::new(), false));
    };
    let mut complete = true;
    let mut cards = grid_cards(sections);
    let mut token = sections.iter().find_map(|s| grid_next(&s["gridRenderer"]));
    for page in 0..100 {
        let Some(t) = token.take() else { break };
        // A later page failing keeps the pages already loaded.
        let v = match api.call_signed_in("browse", json!({ "continuation": t })).await {
            Ok(v) => v,
            Err(e) => {
                log::warn!("library page: {e}");
                complete = false;
                break;
            }
        };
        // A page that isn't a grid (or only a bare token) leaves the rest unread: not complete.
        let Some((items, next)) = grid_continuation_items(&v) else {
            complete = false;
            break;
        };
        cards.extend(two_rows(items));
        token = next;
        if page == 99 {
            complete = false;
        }
    }
    Ok((cards, complete))
}

/// A saved-library page's sections, when its response is one we can read: a contents list of
/// grids (an empty one is a library with nothing saved). `None` for anything else.
fn library_sections(v: &Value) -> Option<&[Value]> {
    let sections = v["continuationContents"]["sectionListContinuation"]["contents"].as_array()?;
    sections.iter().all(|s| s.get("gridRenderer").is_some()).then_some(sections.as_slice())
}

/// The cards of a grid's next page, and the token for the page after it.
fn grid_continuation(v: &Value) -> (Vec<Card>, Option<String>) {
    grid_continuation_items(v).map(|(items, next)| (two_rows(items), next)).unwrap_or_default()
}

fn grid_continuation_items(v: &Value) -> Option<(&[Value], Option<String>)> {
    let items = &v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"];
    if let Some(items) = items.as_array() {
        return Some((items, item_token(items)));
    }
    let grid = &v["continuationContents"]["gridContinuation"];
    Some((grid["items"].as_array()?.as_slice(), grid_next(grid)))
}

/// A grid's next-page token: in its continuations, or as a trailing continuation item.
fn grid_next(grid: &Value) -> Option<String> {
    continuation(grid).or_else(|| item_token(arr(&grid["items"])))
}

fn two_rows(items: &[Value]) -> Vec<Card> {
    items.iter().filter_map(|i| two_row(&i["musicTwoRowItemRenderer"])).collect()
}

/// The token of a trailing "load more" item: its command, or one of several. A playlist
/// sorted by votes also refreshes a popup there for someone who can vote (#1074).
fn item_token(items: &[Value]) -> Option<String> {
    items.iter().find_map(|i| {
        let more = &i["continuationItemRenderer"]["continuationEndpoint"];
        let commands = arr(&more["commandExecutorCommand"]["commands"]);
        std::iter::once(more).chain(commands).find_map(|c| c["continuationCommand"]["token"].as_str()).map(str::to_owned)
    })
}

pub async fn saved_playlists(api: &Api) -> anyhow::Result<(Vec<Card>, bool)> {
    saved(api, "4qmFsgIrEhdGRW11c2ljX2xpa2VkX3BsYXlsaXN0cxoQZ2dNR0tnUUlBQkFCb0FZQg%3D%3D").await
}

/// The podcast shows saved to the library, with its own lists (New episodes, Episodes
/// for later) first, as YouTube Music has them.
pub async fn saved_podcasts(api: &Api) -> anyhow::Result<Vec<Card>> {
    let v = api.call_signed_in("browse", json!({ "browseId": "FEmusic_library_non_music_audio_list" })).await?;
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let mut cards = grid_cards(sections);
    let mut token = sections.iter().find_map(|s| grid_next(&s["gridRenderer"]));
    for _ in 0..100 {
        let Some(t) = token.take() else { break };
        let Ok(v) = api.call_signed_in("browse", json!({ "continuation": t })).await else { break };
        let (more, next) = grid_continuation(&v);
        if more.is_empty() {
            break;
        }
        cards.extend(more);
        token = next;
    }
    Ok(cards)
}

pub async fn saved_albums(api: &Api) -> anyhow::Result<(Vec<Card>, bool)> {
    saved(api, "4qmFsgIoEhRGRW11c2ljX2xpa2VkX2FsYnVtcxoQZ2dNR0tnUUlBQkFCb0FZQg%3D%3D").await
}

/// The artists the account subscribes to, as Library › Artists lists them.
pub async fn subscribed_artists(api: &Api) -> anyhow::Result<Vec<Card>> {
    let v = api.call_signed_in("browse", json!({ "browseId": "FEmusic_library_corpus_artists" })).await?;
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    // None subscribed: a message stands where the list would.
    let Some(shelf) = sections.iter().map(|s| &s["musicShelfRenderer"]).find(|s| !s.is_null()) else { return Ok(Vec::new()) };
    let mut cards = list_cards(arr(&shelf["contents"]));
    let mut token = continuation(shelf).or_else(|| item_token(arr(&shelf["contents"])));
    for _ in 0..100 {
        let Some(t) = token.take() else { break };
        // A later page failing keeps the pages already loaded.
        let v = match api.call_signed_in("browse", json!({ "continuation": t })).await {
            Ok(v) => v,
            Err(e) => {
                log::warn!("subscribed artists page: {e}");
                break;
            }
        };
        let (more, next) = shelf_continuation(&v);
        if more.is_empty() {
            break;
        }
        cards.extend(more);
        token = next;
    }
    Ok(cards)
}

/// A following page of a list shelf: its rows, and the token for the page after.
fn shelf_continuation(v: &Value) -> (Vec<Card>, Option<String>) {
    let appended = arr(&v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"]);
    if !appended.is_empty() {
        return (list_cards(appended), item_token(appended));
    }
    let more = &v["continuationContents"]["musicShelfContinuation"];
    (list_cards(arr(&more["contents"])), continuation(more))
}

fn list_cards(items: &[Value]) -> Vec<Card> {
    items.iter().filter_map(|i| list_card(&i["musicResponsiveListItemRenderer"])).collect()
}

/// The signed-in account's name and photo, as its account menu shows them (for a brand
/// account, the channel's).
pub async fn account(api: &Api) -> anyhow::Result<(Option<String>, Option<String>)> {
    let v = api.call_signed_in("account/account_menu", json!({})).await?;
    let h = find_key(&v, "activeAccountHeaderRenderer").ok_or_else(|| anyhow::anyhow!("no account header"))?;
    let name = text(&h["accountName"]);
    let photo = arr(&h["accountPhoto"]["thumbnails"]).last().and_then(|t| t["url"].as_str()).map(str::to_owned);
    log::info!("account menu: name {}, photo {}", name.is_some(), photo.is_some());
    Ok((name, photo))
}

/// One of the signed-in Google account's channels: its own, or a brand channel it manages.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub name: String,
    pub handle: Option<String>,
    /// The Google account itself may have no YouTube channel ("No channel" in the
    /// switcher); it still has a library of its own.
    pub has_channel: bool,
    /// `None` for the Google account's own channel.
    pub page_id: Option<String>,
}

/// The channels the app can act as, the Google account's own first, from its account
/// switcher. Asked as the account's own channel, so a brand channel that no longer
/// works can't hide the list.
pub async fn channels(api: &Api) -> anyhow::Result<Vec<Channel>> {
    let v = api.call_as_google_account("account/accounts_list", json!({})).await?;
    let list = parse_channels(&v);
    log::info!("account switcher: {} channel(s)", list.len());
    anyhow::ensure!(!list.is_empty(), "the account switcher listed no channels");
    Ok(list)
}

fn parse_channels(v: &Value) -> Vec<Channel> {
    fn items<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => m.iter().for_each(|(k, x)| if k == "accountItem" { out.push(x) } else { items(x, out) }),
            Value::Array(a) => a.iter().for_each(|x| items(x, out)),
            _ => {}
        }
    }
    let plain = |v: &Value| v["simpleText"].as_str().map(str::to_owned).or_else(|| text(v)).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let mut found = Vec::new();
    items(v, &mut found);
    // (selected, the sign-in the item belongs to, the channel)
    let listed: Vec<(bool, Option<String>, Channel)> = found
        .into_iter()
        .filter_map(|i| {
            let tokens = arr(&i["serviceEndpoint"]["selectActiveIdentityEndpoint"]["supportedTokens"]);
            // "<page>||<manager>" for a brand channel, "<account>||" for an account's own.
            let datasync = tokens.iter().find_map(|t| t["datasyncIdToken"]["datasyncIdToken"].as_str()).and_then(|d| d.split_once("||"));
            let page_id = tokens.iter().find_map(|t| t["pageIdToken"]["pageId"].as_str()).map(str::to_owned);
            let login = datasync.map(|(a, b)| if b.is_empty() { a } else { b }).filter(|l| !l.is_empty()).map(str::to_owned);
            let handle = plain(&i["channelHandle"]).or_else(|| plain(&i["accountByline"]).filter(|b| b.starts_with('@')));
            let has_channel = i["hasChannel"].as_bool().or_else(|| tokens.iter().find_map(|t| t["accountStateToken"]["hasChannel"].as_bool())).unwrap_or(true);
            let channel = Channel { name: plain(&i["accountName"])?, handle, has_channel, page_id };
            Some((i["isSelected"].as_bool().unwrap_or(false), login, channel))
        })
        .collect();
    // Asked as the account's own channel, that's the selected item without a page. Other
    // items without one are other Google accounts signed in in the same browser, which
    // a page id can't act as; brand channels go with the account that manages them.
    // Nothing is guessed: without the selected one there's no list, and a brand channel
    // whose account isn't known is listed only when no other account is.
    let Some(own) = listed.iter().position(|(sel, _, c)| *sel && c.page_id.is_none()) else {
        return Vec::new();
    };
    let login = listed[own].1.clone();
    let alone = listed.iter().filter(|(_, _, c)| c.page_id.is_none()).count() == 1;
    let mut out = vec![listed[own].2.clone()];
    for (_, l, c) in listed {
        let theirs = match (&login, &l) {
            (Some(own), Some(l)) => own == l,
            _ => alone,
        };
        if c.page_id.is_some() && theirs && !out.iter().any(|o| o.page_id == c.page_id) {
            out.push(c);
        }
    }
    out
}

/// The first value under `key`, anywhere in `v`.
fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find_key(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

/// A page of listening history (`Library > History`), with the token for older plays.
pub struct HistoryPage {
    pub tracks: Vec<Track>,
    pub continuation: Option<String>,
}

/// Recently played, newest first, each song once.
pub async fn history(api: &Api) -> anyhow::Result<HistoryPage> {
    let v = api.call_signed_in("browse", json!({ "browseId": "FEmusic_history", "params": "oggECgIIAQ%3D%3D" })).await?;
    Ok(parse_history_page(&v))
}

/// The next page of listening history, from `token`.
pub async fn history_more(api: &Api, token: &str) -> anyhow::Result<HistoryPage> {
    let v = api.call_signed_in("browse", json!({ "continuation": token })).await?;
    Ok(parse_history_page(&v))
}

/// Reads a page of history in any form it comes in: the first page's groups (Today,
/// Yesterday...), the next ones', or rows alone. Every group's songs count, whichever of them
/// has the token.
fn parse_history_page(v: &Value) -> HistoryPage {
    let first = &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"];
    let next = &v["continuationContents"]["sectionListContinuation"];
    let lone = &v["continuationContents"]["musicShelfContinuation"];
    let appended = arr(&v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"]);
    let sections = || arr(&first["contents"]).iter().chain(arr(&next["contents"])).chain(appended);
    let shelves = || sections().map(|s| &s["musicShelfRenderer"]).chain([lone]);
    let mut seen = std::collections::HashSet::new();
    let tracks = shelves()
        .flat_map(|s| arr(&s["contents"]))
        .chain(appended)
        .filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"]))
        .filter(|t| seen.insert(t.id.clone()))
        .collect();
    // The list's own token goes on with the groups after these; a group's, only with that one.
    let continuation = [first, next]
        .into_iter()
        .find_map(|list| continuation(list).or_else(|| item_token(arr(&list["contents"]))))
        .or_else(|| item_token(appended))
        .or_else(|| shelves().filter_map(|s| continuation(s).or_else(|| item_token(arr(&s["contents"])))).next_back());
    HistoryPage { tracks, continuation }
}

/// Songs the account uploaded (Library > Uploads on music.youtube.com).
pub async fn uploads(api: &Api) -> anyhow::Result<Vec<Track>> {
    let v = api.call_signed_in("browse", json!({ "browseId": format!("{UPLOADS}tracks") })).await?;
    let Some(shelf) = upload_shelf(&v) else { return Ok(Vec::new()) };
    let mut tracks = upload_rows(shelf);
    tracks.extend(more_uploads(api, continuation(shelf)).await?);
    Ok(tracks)
}

/// One of your uploaded albums (opened from its songs, or a search of your uploads). Only
/// the account sees it, so it's asked for as the account.
async fn upload_album(api: &Api, id: &str) -> anyhow::Result<Collection> {
    let v = api.call_signed_in("browse", json!({ "browseId": id })).await?;
    let (mut a, year, token) = parse_upload_album(&v, id).ok_or_else(|| anyhow::anyhow!("YouTube Music returned an empty album"))?;
    let link = Link { name: a.title.clone(), id: Some(id.to_owned()) };
    for t in more_uploads(api, token).await? {
        let t = album_song(t, &a.thumbs, &a.artists, &link, year);
        a.tracks.push(t);
    }
    Ok(a)
}

/// One of your uploads' artists: the page lists your songs by them, as on the website.
async fn upload_artist(api: &Api, id: &str) -> anyhow::Result<ArtistPage> {
    let v = api.call_signed_in("browse", json!({ "browseId": id })).await?;
    let (mut page, token) = parse_upload_artist(&v, id).ok_or_else(|| anyhow::anyhow!("YouTube Music returned an empty artist page"))?;
    page.top.extend(more_uploads(api, token).await?);
    Ok(page)
}

/// The songs after `token` on a page of your uploads, every page of them.
async fn more_uploads(api: &Api, mut token: Option<String>) -> anyhow::Result<Vec<Track>> {
    let mut tracks = Vec::new();
    while let Some(t) = token.take() {
        let v = api.call_signed_in("browse", json!({ "continuation": t })).await?;
        let more = &v["continuationContents"]["musicShelfContinuation"];
        let rows = upload_rows(more);
        // An empty page ends the list, as a playlist's does, so a token leading nowhere can't loop.
        if rows.is_empty() {
            break;
        }
        tracks.extend(rows);
        token = continuation(more);
    }
    Ok(tracks)
}

/// The songs shelf of a page of your uploads: Library › Uploads, an uploaded artist's or
/// album's. In one column (as ytmusicapi reads them), or beside the header as other albums now are.
fn upload_shelf(v: &Value) -> Option<&Value> {
    let single = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"]).iter().flat_map(|t| arr(&t["tabRenderer"]["content"]["sectionListRenderer"]["contents"]));
    let beside = arr(&v["contents"]["twoColumnBrowseResultsRenderer"]["secondaryContents"]["sectionListRenderer"]["contents"]);
    single.chain(beside).map(|c| &c["musicShelfRenderer"]).find(|s| !s.is_null())
}

fn upload_rows(shelf: &Value) -> Vec<Track> {
    arr(&shelf["contents"]).iter().filter_map(|i| upload_row(&i["musicResponsiveListItemRenderer"])).collect()
}

/// An uploaded song's row. Some may name the song only in their menu (Play next, Add to
/// queue), which is where ytmusicapi reads it from.
fn upload_row(r: &Value) -> Option<Track> {
    let t = list_item(r).or_else(|| {
        let id = arr(&r["menu"]["menuRenderer"]["items"]).iter().find_map(|i| {
            let queued = &i["menuServiceItemRenderer"]["serviceEndpoint"]["queueAddEndpoint"]["queueTarget"]["videoId"];
            queued.as_str().or_else(|| i["menuNavigationItemRenderer"]["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str())
        })?;
        let mut r = r.clone();
        r["playlistItemData"] = json!({ "videoId": id });
        list_item(&r)
    })?;
    // The menu's Delete asks first, then deletes it by this.
    let entity = arr(&r["menu"]["menuRenderer"]["items"]).iter().find_map(|i| {
        let confirm = &i["menuNavigationItemRenderer"]["navigationEndpoint"]["confirmDialogEndpoint"]["content"]["confirmDialogRenderer"];
        confirm["confirmButton"]["buttonRenderer"]["command"]["musicDeletePrivatelyOwnedEntityCommand"]["entityId"].as_str()
    });
    if let Some(e) = entity {
        UPLOAD_ENTITIES.lock().unwrap().insert(t.id.clone(), e.to_owned());
    }
    Some(t)
}

/// What deletes each uploaded song from the account (video ID → its entity), as the
/// uploads last listed them.
static UPLOAD_ENTITIES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::LazyLock::new(Default::default);

/// What deletes `video_id` from the account's uploads, if it's one of them.
pub fn upload_entity(video_id: &str) -> Option<String> {
    UPLOAD_ENTITIES.lock().unwrap().get(video_id).cloned()
}

/// "2020", or with the mark some languages write after it ("2020年", "2020년").
fn is_year(s: &str) -> bool {
    parse_year(s).is_some()
}

fn parse_year(s: &str) -> Option<u16> {
    let digits = s.get(..4).filter(|y| y.bytes().all(|b| b.is_ascii_digit()))?;
    matches!(&s[4..], "" | "年" | "년").then(|| digits.parse().ok()).flatten()
}

/// An uploaded album and the token for more of its songs. Its header is the one albums had
/// before 2024 ("Album • Artist • 2020" under the title), or the one they have now.
fn parse_upload_album(v: &Value, id: &str) -> Option<(Collection, Option<u16>, Option<String>)> {
    let h = std::iter::once(&v["header"]["musicDetailHeaderRenderer"]).chain(header(&v["contents"]["twoColumnBrowseResultsRenderer"])).find(|h| !h.is_null())?;
    let title = text(&h["title"])?;
    let mut parts = links(&h["subtitle"]);
    let kind = match parts.first() {
        Some(p) if p.id.is_none() && !is_year(&p.name) => parts.remove(0).name,
        _ => "Album".to_owned(),
    };
    let year = parts.iter().rposition(|p| p.id.is_none() && is_year(&p.name)).map(|i| parts.remove(i).name);
    let strapline = links(&h["straplineTextOne"]);
    let artists = if strapline.is_empty() { parts } else { strapline };
    let names = artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
    let track_year = year.as_deref().and_then(parse_year);
    let subtitle = [Some(kind), (!names.is_empty()).then_some(names), year].into_iter().flatten().collect::<Vec<_>>().join(" • ");
    let thumb = &h["thumbnail"];
    let thumbs = thumbs(if thumb["croppedSquareThumbnailRenderer"].is_null() { &thumb["musicThumbnailRenderer"] } else { &thumb["croppedSquareThumbnailRenderer"] });
    let link = Link { name: title.clone(), id: Some(id.to_owned()) };
    let shelf = upload_shelf(v);
    let tracks = shelf.map(upload_rows).unwrap_or_default().into_iter().map(|t| album_song(t, &thumbs, &artists, &link, track_year)).collect();
    let a = Collection {
        id: id.to_owned(),
        is_album: true,
        album_explicit: false,
        // Not one to save to the library: it's in your uploads.
        save_id: None,
        mix: None,
        title,
        subtitle,
        artists,
        description: text(&h["description"]).or_else(|| text(&h["description"]["musicDescriptionShelfRenderer"]["description"])),
        thumbs,
        tracks,
        album_credit_videos: Vec::new(),
        other_versions: Vec::new(),
        set_ids: Vec::new(),
        count: None,
        owned: false,
        sorts: Vec::new(),
        suggestions_token: None,
    };
    Some((a, track_year, shelf.and_then(continuation)))
}

/// An uploaded artist's page and the token for more of its songs: their name, and your
/// songs by them.
fn parse_upload_artist(v: &Value, id: &str) -> Option<(ArtistPage, Option<String>)> {
    let shelf = upload_shelf(v);
    let top = shelf.map(upload_rows).unwrap_or_default();
    // The header's title, or the name the songs give the artist.
    let name = v["header"]
        .as_object()
        .and_then(|h| h.values().find_map(|h| text(&h["title"])))
        .or_else(|| top.iter().flat_map(|t| &t.artists).find(|a| a.id.as_deref() == Some(id)).map(|a| a.name.clone()))
        .or_else(|| top.first()?.artists.first().map(|a| a.name.clone()))?;
    let page = ArtistPage {
        id: id.to_owned(),
        name,
        banner: Vec::new(),
        subscribers: None,
        monthly_audience: None,
        subscribed: false,
        channel_id: None,
        mix: None,
        asked: std::time::Instant::now(),
        description: None,
        top,
        top_playlist: None,
        releases: Vec::new(),
        videos: Vec::new(),
        library: Vec::new(),
        library_list: None,
        playlists: Vec::new(),
        similar: Vec::new(),
        stations: Vec::new(),
    };
    Some((page, shelf.and_then(continuation)))
}

// -------------------------------------------------------------------------- edits

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SongRating {
    Like,
    Dislike,
    Indifferent,
}

impl SongRating {
    fn from_status(status: &Value) -> Option<Self> {
        match status.as_str()? {
            "DISLIKE" => Some(Self::Dislike),
            "LIKE" => Some(Self::Like),
            "INDIFFERENT" => Some(Self::Indifferent),
            _ => None,
        }
    }
}

/// The signed-in account's current rating of the requested upload, if supplied.
pub async fn song_rating(api: &Api, video_id: &str) -> anyhow::Result<Option<SongRating>> {
    let body = json!({"videoId": video_id, "isAudioOnly": true});
    let v = api.call_signed_in("next", body).await?;
    Ok(parse_song_rating(&v, video_id))
}

fn parse_song_rating(v: &Value, video_id: &str) -> Option<SongRating> {
    let overlay = &v["playerOverlays"]["playerOverlayRenderer"];
    // The segmented player buttons use the current upload's rating entity.
    if v["currentVideoEndpoint"]["watchEndpoint"]["videoId"].as_str() == Some(video_id)
        && let Some(rating) = arr(&overlay["videoActionBar"]["videoActionBarViewModel"]["buttons"]).iter().find_map(|button| {
            let button = button.get("buttonViewModel").unwrap_or(button);
            let like = &button["segmentedLikeDislikeButtonViewModel"]["likeButtonViewModel"];
            let like = like.get("likeButtonViewModel").unwrap_or(like);
            let entity = &like["likeStatusEntity"];
            let updated = like["likeStatusEntityKey"].as_str().or_else(|| entity["key"].as_str()).and_then(|key| {
                arr(&v["frameworkUpdates"]["entityBatchUpdate"]["mutations"]).iter().rev().find_map(|mutation| {
                    let rating = &mutation["payload"]["likeStatusEntity"];
                    (rating["key"].as_str() == Some(key)).then(|| SongRating::from_status(&rating["likeStatus"])).flatten()
                })
            });
            updated.or_else(|| SongRating::from_status(&entity["likeStatus"]))
        })
    {
        return Some(rating);
    }

    // Older player overlays carry the target and rating directly.
    arr(&overlay["actions"]).iter().find_map(|a| {
        let button = &a["likeButtonRenderer"];
        (button["target"]["videoId"].as_str() == Some(video_id)).then(|| SongRating::from_status(&button["likeStatus"])).flatten()
    })
}

/// Like or un-like a song for the signed-in account.
pub async fn set_like(api: &Api, video_id: &str, like: bool) -> anyhow::Result<()> {
    let endpoint = if like { "like/like" } else { "like/removelike" };
    write(api, endpoint, json!({ "target": { "videoId": video_id } })).await?;
    Ok(())
}

/// After taking a song's like away, its other half's. A music video and its song are
/// liked separately, but with Premium, Liked Music lists a liked music video as its song,
/// so the song shown may not be the one holding the like. `epoch`: the account and channel
/// when the like was taken away; after a change the other half isn't theirs to touch.
/// Only a liked other half loses its like (see [`takes_like_away`]). Returns the other
/// half when its like was taken away too.
pub async fn remove_other_half_like(api: &Api, video_id: &str, epoch: u64, keep: &HashSet<String>) -> anyhow::Result<Option<String>> {
    if api.epoch() != epoch {
        return Ok(None);
    }
    let body = json!({"videoId": video_id, "isAudioOnly": true, "enablePersistentPlaylistPanel": true});
    let v = api.call_signed_in("next", body).await?;
    let Some(other) = parse_other_half(&v, video_id, keep) else { return Ok(None) };
    if !takes_like_away(&Ok(song_rating(api, &other).await?)) {
        return Ok(None);
    }
    tokio::time::sleep(crate::backend::LIKE_GAP).await;
    if api.epoch() != epoch {
        return Ok(None);
    }
    set_like(api, &other, false).await?;
    Ok(Some(other))
}

/// Whether another version's like is taken away along with one's, by its rating as read
/// (`song_rating`): only when it's confirmed liked. Taking a like away takes a dislike
/// with it, so a disliked one, one with no rating, and one that couldn't be read are all
/// left as they are.
pub fn takes_like_away(read: &anyhow::Result<Option<SongRating>>) -> bool {
    matches!(read, Ok(Some(SongRating::Like)))
}

pub async fn dislike(api: &Api, video_id: &str) -> anyhow::Result<()> {
    write(api, "like/dislike", json!({"target": {"videoId": video_id}})).await?;
    Ok(())
}

/// Tell YouTube the account played a song, so it lands in watch history (and from
/// there in Recap, recommendations and "Listen again"), the way music.youtube.com does:
/// the signed-in player response carries a stats URL that the web player pings once
/// playback starts. Streams come from other clients, so this asks for the player
/// response only to get that URL. What it returns then reports how much of the song
/// was heard ([`report_watchtime`]), as the web player does while it plays.
///
/// `sts` is the current player's signatureTimestamp. Without it YouTube answers
/// UNPLAYABLE ("The page needs to be reloaded") and leaves the stats URL out.
pub async fn report_play(api: &Api, video_id: &str, sts: Option<u32>) -> anyhow::Result<Watchtime> {
    let player = api.call_signed_in("player", report_play_body(video_id, sts)).await?;
    let tracking = &player["playbackTracking"];
    let url = tracking["videostatsPlaybackUrl"]["baseUrl"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("no playback tracking URL ({})", player["playabilityStatus"]["status"].as_str().unwrap_or("?")))?;
    let cpn = cpn();
    api.get_signed_in(url, &[("ver", "2"), ("c", "WEB_REMIX"), ("cpn", &cpn)]).await?;
    Ok(Watchtime {
        url: tracking["videostatsWatchtimeUrl"]["baseUrl"].as_str().map(str::to_owned),
        cpn,
        flush_at: arr(&tracking["videostatsScheduledFlushWalltimeSeconds"]).iter().filter_map(Value::as_u64).collect(),
        flush_every: tracking["videostatsDefaultFlushIntervalSeconds"].as_u64().filter(|&s| s > 0).unwrap_or(40),
    })
}

fn report_play_body(video_id: &str, sts: Option<u32>) -> Value {
    let mut body = json!({"videoId": video_id, "contentCheckOk": true, "racyCheckOk": true});
    if let Some(sts) = sts {
        body["playbackContext"] = json!({"contentPlaybackContext": {"signatureTimestamp": sts}});
    }
    body
}

/// One play's listening-time reports: where they go and when the web player sends them.
pub struct Watchtime {
    url: Option<String>,
    cpn: String,
    /// Seconds after the start for the first reports (10, 20, 30), then one every `flush_every`.
    pub flush_at: Vec<u64>,
    pub flush_every: u64,
}

/// Report the stretch of the song played since the last report, `from`..`to` seconds
/// in, like the web player's periodic pings; `last` once the song ends or is left.
pub async fn report_watchtime(api: &Api, w: &Watchtime, from: f64, to: f64, elapsed: f64, last: bool) -> anyhow::Result<()> {
    let Some(url) = &w.url else { return Ok(()) };
    let (st, et, rt) = (format!("{from:.3}"), format!("{to:.3}"), format!("{elapsed:.3}"));
    let mut query = vec![("ver", "2"), ("c", "WEB_REMIX"), ("cpn", w.cpn.as_str()), ("cmt", et.as_str()), ("st", st.as_str()), ("et", et.as_str()), ("rt", rt.as_str()), ("state", if last { "paused" } else { "playing" })];
    if last {
        query.push(("final", "1"));
    }
    api.get_signed_in(url, &query).await
}

/// A client playback nonce: 16 characters from the web player's alphabet.
fn cpn() -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64) | 1;
    (0..16)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ALPHABET[(x & 63) as usize] as char
        })
        .collect()
}

/// Check the response here so a rejected edit never looks successful in the UI.
async fn write(api: &Api, endpoint: &str, body: Value) -> anyhow::Result<Value> {
    let value = api.call_signed_in(endpoint, body).await?;
    if value["status"].as_str().is_some_and(|s| !s.contains("SUCCEEDED")) {
        anyhow::bail!("YouTube Music rejected the change");
    }
    Ok(value)
}

pub async fn create_playlist(api: &Api, title: &str, video_id: Option<&str>) -> anyhow::Result<String> {
    let mut body = json!({"title": title, "description": "", "privacyStatus": "PRIVATE"});
    if let Some(id) = video_id {
        body["videoIds"] = json!([id]);
    }
    let value = write(api, "playlist/create", body).await?;
    value["playlistId"].as_str().map(str::to_owned).ok_or_else(|| anyhow::anyhow!("YouTube Music did not return a playlist"))
}

/// Create a private playlist holding `video_ids` (a few hundred at most; add more with [`add_videos`]).
pub async fn create_playlist_with(api: &Api, title: &str, video_ids: &[String]) -> anyhow::Result<String> {
    // YouTube Music errors out on titles containing these.
    let title: String = title.chars().filter(|c| !matches!(c, '<' | '>')).collect();
    let value = write(api, "playlist/create", json!({"title": title, "description": "", "privacyStatus": "PRIVATE", "videoIds": video_ids})).await?;
    value["playlistId"].as_str().map(str::to_owned).ok_or_else(|| anyhow::anyhow!("YouTube Music did not return a playlist"))
}

/// What an add does with songs the playlist has already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duplicates {
    /// Add nothing if any are there, and say so.
    Ask,
    /// Add only the songs it doesn't have.
    Skip,
    /// Add them all, a second time for some.
    Add,
}

/// Add songs to a playlist in one request: `Ok(false)` when [`Duplicates::Ask`] found
/// some there already, and none went in.
pub async fn add_videos(api: &Api, playlist_id: &str, video_ids: &[String], duplicates: Duplicates) -> anyhow::Result<bool> {
    // DEDUPE_OPTION_SKIP skips the check, not the songs: it's the one that adds twice.
    let option = match duplicates {
        Duplicates::Ask => "DEDUPE_OPTION_CHECK",
        Duplicates::Skip => "DEDUPE_OPTION_DROP_DUPLICATE",
        Duplicates::Add => "DEDUPE_OPTION_SKIP",
    };
    let actions: Vec<Value> = video_ids.iter().map(|v| json!({"action": "ACTION_ADD_VIDEO", "addedVideoId": v, "dedupeOption": option})).collect();
    let value = api.call_signed_in("browse/edit_playlist", json!({"playlistId": playlist_id, "actions": actions})).await?;
    if duplicates == Duplicates::Ask && asks_about_duplicates(&value) {
        return Ok(false);
    }
    anyhow::ensure!(!value["status"].as_str().is_some_and(|s| !s.contains("SUCCEEDED")), "YouTube Music rejected the change");
    Ok(true)
}

/// The account's playlists that have the song, as youtube.com's "Save to playlist" ticks
/// them: one request for all of them. YouTube Music's own answer lists the playlists but
/// not which have the song; youtube.com's says, for the same account and playlists. It
/// catches up with an edit some seconds after it's made.
pub async fn playlists_with(api: &Api, video_id: &str) -> anyhow::Result<HashSet<String>> {
    let body = json!({"videoIds": [video_id], "excludeWatchLater": true});
    let value = api.call_youtube_signed_in("playlist/get_add_to_playlist", body).await?;
    playlists_holding(&value).ok_or_else(|| anyhow::anyhow!("YouTube didn't list the playlists"))
}

/// The playlists `playlist/get_add_to_playlist` ticks, by id (no "VL"); `None` when it
/// lists none at all, which is no answer.
fn playlists_holding(value: &Value) -> Option<HashSet<String>> {
    fn options<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => match m.get("playlistAddToOptionRenderer") {
                Some(o) => out.push(o),
                None => m.values().for_each(|x| options(x, out)),
            },
            Value::Array(a) => a.iter().for_each(|x| options(x, out)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    options(value, &mut found);
    if found.is_empty() {
        return None;
    }
    Some(
        found
            .into_iter()
            .filter(|o| o["containsSelectedVideos"].as_str() == Some("ALL"))
            .filter_map(|o| o["playlistId"].as_str())
            .map(|id| id.strip_prefix("VL").unwrap_or(id).to_owned())
            .collect(),
    )
}

/// A refused add that offers to add the songs anyway (a toast for one, a dialog for
/// more): that offer is the same add with the check skipped, in any language.
fn asks_about_duplicates(answer: &Value) -> bool {
    answer["status"].as_str().is_some_and(|s| !s.contains("SUCCEEDED")) && answer["actions"].to_string().contains("DEDUPE_OPTION_SKIP")
}

pub async fn edit_playlist(api: &Api, id: &str, title: &str, description: &str, privacy: Option<&str>) -> anyhow::Result<()> {
    let mut actions = vec![
        json!({"action": "ACTION_SET_PLAYLIST_NAME", "playlistName": title}),
        json!({"action": "ACTION_SET_PLAYLIST_DESCRIPTION", "playlistDescription": description}),
    ];
    if let Some(privacy) = privacy {
        actions.push(json!({"action": "ACTION_SET_PLAYLIST_PRIVACY", "playlistPrivacy": privacy}));
    }
    write(api, "browse/edit_playlist", json!({"playlistId": id, "actions": actions})).await?;
    Ok(())
}

/// Make an uploaded picture (`Session::upload_playlist_cover`'s id) a playlist's cover.
pub async fn set_playlist_cover(api: &Api, id: &str, blob: &str) -> anyhow::Result<()> {
    let image = json!({"imageKey": {"type": "PLAYLIST_IMAGE_TYPE_CUSTOM_THUMBNAIL", "name": "studio_square_thumbnail"}, "playlistScottyEncryptedBlobId": blob});
    write(api, "browse/edit_playlist", json!({"playlistId": id, "actions": [{"action": "ACTION_SET_CUSTOM_THUMBNAIL", "addedCustomThumbnail": image}]})).await?;
    Ok(())
}

/// Take a playlist's own picture off, back to YouTube Music's cover.
pub async fn remove_playlist_cover(api: &Api, id: &str) -> anyhow::Result<()> {
    let image = json!({"type": "PLAYLIST_IMAGE_TYPE_CUSTOM_THUMBNAIL", "name": "studio_square_thumbnail"});
    write(api, "browse/edit_playlist", json!({"playlistId": id, "actions": [{"action": "ACTION_REMOVE_CUSTOM_THUMBNAIL", "deletedCustomThumbnail": image}]})).await?;
    Ok(())
}

/// Take entries out of a playlist, `(videoId, setVideoId)` pairs, in one request. Without
/// a setVideoId (an empty one), the song goes, wherever it is in the playlist.
pub async fn remove_videos(api: &Api, playlist_id: &str, items: &[(String, String)]) -> anyhow::Result<()> {
    let actions: Vec<Value> = items
        .iter()
        .map(|(v, set)| match set.is_empty() {
            true => json!({"action": "ACTION_REMOVE_VIDEO_BY_VIDEO_ID", "removedVideoId": v}),
            false => json!({"action": "ACTION_REMOVE_VIDEO", "removedVideoId": v, "setVideoId": set}),
        })
        .collect();
    write(api, "browse/edit_playlist", json!({"playlistId": playlist_id, "actions": actions})).await?;
    Ok(())
}

/// Move a playlist's entry `set_id` to just before the entry `before`, or to the end.
pub async fn move_video(api: &Api, playlist_id: &str, set_id: &str, before: Option<&str>) -> anyhow::Result<()> {
    let answer = write(api, "browse/edit_playlist", json!({"playlistId": playlist_id, "actions": [move_action(set_id, before)]})).await?;
    // No reload follows, so nothing else would notice a move that didn't happen.
    anyhow::ensure!(answer["status"].as_str().is_some_and(|s| s.contains("SUCCEEDED")), "YouTube Music didn't confirm the move");
    Ok(())
}

fn move_action(set_id: &str, before: Option<&str>) -> Value {
    let mut action = json!({"action": "ACTION_MOVE_VIDEO_BEFORE", "setVideoId": set_id});
    if let Some(next) = before {
        action["movedSetVideoIdSuccessor"] = next.into();
    }
    action
}

/// Delete an uploaded song from the account (`Track::upload`).
pub async fn delete_upload(api: &Api, entity: &str) -> anyhow::Result<()> {
    write(api, "music/delete_privately_owned_entity", json!({"entityId": entity})).await?;
    Ok(())
}

pub async fn delete_playlist(api: &Api, id: &str) -> anyhow::Result<()> {
    let response = write(api, "playlist/delete", json!({"playlistId": id})).await?;
    let deleted_id = arr(&response["command"]["commandExecutorCommand"]["commands"])
        .iter()
        .find_map(|command| command["handlePlaylistDeletionCommand"]["playlistId"].as_str());
    anyhow::ensure!(deleted_id == Some(id), "YouTube Music did not confirm playlist deletion");
    Ok(())
}

/// Subscribe to an artist's channel, or unsubscribe.
pub async fn set_subscribed(api: &Api, channel_id: &str, on: bool) -> anyhow::Result<()> {
    let endpoint = if on { "subscription/subscribe" } else { "subscription/unsubscribe" };
    write(api, endpoint, json!({"channelIds": [channel_id]})).await?;
    Ok(())
}

pub async fn save_collection(api: &Api, playlist_id: &str, save: bool) -> anyhow::Result<()> {
    let endpoint = if save { "like/like" } else { "like/removelike" };
    write(api, endpoint, json!({"target": {"playlistId": list_id(playlist_id)}})).await?;
    Ok(())
}

/// An album's playlist (`OLAK…`), which [`save_collection`] saves it by, from its page.
pub async fn album_playlist(api: &Api, id: &str) -> anyhow::Result<String> {
    let v = api.call("browse", json!({ "browseId": id }), false).await?;
    parse_album(&v, id).and_then(|(a, _)| a.save_id).ok_or_else(|| anyhow::anyhow!("YouTube Music didn't name the album's playlist"))
}

/// A song's Save to library toggle, as its menu carries it: whether the song is saved, and
/// the feedback tokens that save it and that remove it.
#[derive(Clone, Debug, PartialEq)]
struct LibraryToggle {
    saved: bool,
    add: String,
    remove: String,
}

/// The toggles of the songs listed so far, by video id, for the account signed in now. A
/// song whose menu carries none (an upload, an episode) can't be saved, and its menu offers
/// no Save to library, as music.youtube.com's doesn't. A signed-out answer's rows never
/// carry one: see [`SAVABLE_SONGS`].
static LIBRARY_TOGGLES: std::sync::LazyLock<std::sync::RwLock<std::collections::HashMap<String, LibraryToggle>>> = std::sync::LazyLock::new(Default::default);

fn library_toggles() -> std::sync::RwLockWriteGuard<'static, std::collections::HashMap<String, LibraryToggle>> {
    LIBRARY_TOGGLES.write().unwrap_or_else(|e| e.into_inner())
}

/// Songs a search sent signed out listed while signed in: the account can save them, but no
/// list has shown their toggle yet, so [`save_song`] looks it up.
static SAVABLE_SONGS: std::sync::LazyLock<std::sync::RwLock<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);

/// Whether the song is in the library, as the last list that showed it signed in said. One
/// only a signed-out search has shown counts as not saved; `None`: it can't be saved, or
/// nothing says it can.
pub fn in_library(video_id: &str) -> Option<bool> {
    let known = LIBRARY_TOGGLES.read().unwrap_or_else(|e| e.into_inner()).get(video_id).map(|t| t.saved);
    known.or_else(|| SAVABLE_SONGS.read().unwrap_or_else(|e| e.into_inner()).contains(video_id).then_some(false))
}

/// Forget every toggle, and the songs still without one: they're the account's, and another
/// one (or none) is signed in.
pub fn forget_library_toggles() {
    library_toggles().clear();
    SAVABLE_SONGS.write().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Offer Save to library for songs a signed-out search listed, for the account signed in
/// now. Not for videos, episodes and uploads. `current`: whether that's still the account
/// the search was for, asked under the lock: one that changes after it forgets these.
pub fn note_savable<'a>(tracks: impl IntoIterator<Item = &'a Track>, current: impl FnOnce() -> bool) {
    let songs = tracks.into_iter().filter(|t| !t.has_video() && !is_episode(t) && !is_upload(t)).map(|t| t.id.clone());
    let mut savable = SAVABLE_SONGS.write().unwrap_or_else(|e| e.into_inner());
    if current() {
        savable.extend(songs);
    }
}

/// Keep a song row's toggle, if its menu carries one. One without leaves what an earlier
/// list said: a signed-out answer carries none.
fn note_library_toggle(video_id: &str, menu: &Value) {
    if let Some(t) = parse_library_toggle(menu) {
        library_toggles().insert(video_id.to_owned(), t);
    }
}

/// An album's own playlist (`OLAK…`), by the album's browse id, as the cards and pages that
/// showed it carried it. It's the album's same playlist on youtube.com, which Copy link
/// turns into a plain link.
static ALBUM_PLAYLISTS: std::sync::LazyLock<std::sync::RwLock<std::collections::HashMap<String, String>>> = std::sync::LazyLock::new(Default::default);

/// The album's playlist on youtube.com, as the last card or page that showed it said.
pub fn album_playlist_id(album_id: &str) -> Option<String> {
    ALBUM_PLAYLISTS.read().unwrap_or_else(|e| e.into_inner()).get(album_id).cloned()
}

/// Keep an album's playlist, which Copy link uses for its plain link.
pub(crate) fn remember_album_playlist(album_id: &str, playlist_id: &str) {
    ALBUM_PLAYLISTS.write().unwrap_or_else(|e| e.into_inner()).insert(album_id.to_owned(), playlist_id.to_owned());
}

/// Read an album card's playlist from its menu. The Shuffle row carries it; the mix row
/// after it carries `RDAMPL` and the album's own id, which isn't it.
fn note_album_playlist(album_id: &str, menu: &Value) {
    let list = arr(&menu["menuRenderer"]["items"])
        .iter()
        .filter_map(|i| i["menuNavigationItemRenderer"]["navigationEndpoint"]["watchPlaylistEndpoint"]["playlistId"].as_str())
        .find(|id| id.starts_with("OLAK"));
    if let Some(list) = list {
        remember_album_playlist(album_id, list);
    }
}

/// A song menu's Save to library toggle. YouTube Music marks it with a bookmark now
/// (`BOOKMARK_BORDER`, `isToggled` when saved; or `BOOKMARK`: saved, the default action
/// removes it); older answers with `LIBRARY_ADD` and `LIBRARY_SAVED`/`LIBRARY_REMOVE`.
fn parse_library_toggle(menu: &Value) -> Option<LibraryToggle> {
    arr(&menu["menuRenderer"]["items"]).iter().find_map(|i| {
        let t = &i["toggleMenuServiceItemRenderer"];
        let token = |endpoint: &str| t[endpoint]["feedbackEndpoint"]["feedbackToken"].as_str().map(str::to_owned);
        let (default, toggled) = (token("defaultServiceEndpoint")?, token("toggledServiceEndpoint")?);
        let saved = match t["defaultIcon"]["iconType"].as_str()? {
            // The default icon stays the Save one; `isToggled` says it's saved.
            "BOOKMARK_BORDER" | "LIBRARY_ADD" => t["isToggled"] == true,
            // The default action is Remove.
            "BOOKMARK" | "LIBRARY_SAVED" | "LIBRARY_REMOVE" => return Some(LibraryToggle { saved: true, add: toggled, remove: default }),
            _ => return None,
        };
        Some(LibraryToggle { saved, add: default, remove: toggled })
    })
}

/// Save a song to the library (Library › Songs), or remove it, by the toggle its row's menu
/// carried. Already as asked: nothing to do.
pub async fn save_song(api: &Api, video_id: &str, save: bool) -> anyhow::Result<()> {
    let known = LIBRARY_TOGGLES.read().unwrap_or_else(|e| e.into_inner()).get(video_id).cloned();
    let toggle = match known {
        Some(t) => t,
        // Not listed signed in yet (a song from before a restart, or that only a signed-out
        // search found): its menu in the player.
        None => {
            let epoch = api.epoch();
            let body = json!({"videoId": video_id, "isAudioOnly": true, "enablePersistentPlaylistPanel": true});
            let v = api.call_signed_in("next", body).await?;
            let toggle = panel_menus(&v)
                .find_map(|(id, menu)| (id == video_id).then(|| parse_library_toggle(menu)).flatten())
                .ok_or_else(|| anyhow::anyhow!("YouTube Music offers no Save to library for this song"))?;
            // Kept, so its menu says what this leaves it as. Not once signed out or on
            // another channel: it's the last one's. Checked under the lock, so a change
            // after it forgets this one too.
            {
                let mut toggles = library_toggles();
                if api.epoch() == epoch {
                    toggles.insert(video_id.to_owned(), toggle.clone());
                }
            }
            toggle
        }
    };
    if toggle.saved != save {
        let token = if save { &toggle.add } else { &toggle.remove };
        let v = api.call_signed_in("feedback", json!({ "feedbackTokens": [token] })).await?;
        anyhow::ensure!(v["feedbackResponses"][0]["isProcessed"] == true, "YouTube Music didn't take the change");
    }
    // Only a toggle still kept: signing out or switching channel meanwhile forgot them all.
    if let Some(t) = library_toggles().get_mut(video_id) {
        t.saved = save;
    }
    Ok(())
}

/// A Listen again card's pin toggle, as its menu carries it: whether the item is pinned to
/// Listen again, and the feedback tokens that pin it and unpin it.
#[derive(Clone, Debug, PartialEq)]
struct SpeedDial {
    pinned: bool,
    pin: String,
    unpin: String,
}

/// The pin toggles of the cards listed so far, by target, for the account signed in now.
/// Only a Listen again card carries one; another card of the item leaves what it said.
static SPEED_DIAL: std::sync::LazyLock<std::sync::RwLock<std::collections::HashMap<String, SpeedDial>>> = std::sync::LazyLock::new(Default::default);

fn speed_dials() -> std::sync::RwLockWriteGuard<'static, std::collections::HashMap<String, SpeedDial>> {
    SPEED_DIAL.write().unwrap_or_else(|e| e.into_inner())
}

/// The key a card's pin toggle or Not interested is kept under: its target, whose kind tells
/// apart the ids that could repeat.
pub fn target_key(target: &Target) -> String {
    match target {
        Target::Song(t) => format!("v:{}", t.id),
        Target::Album(id) => format!("b:{id}"),
        Target::Playlist(id) => format!("p:{id}"),
        Target::Artist(id) => format!("a:{id}"),
    }
}

/// Whether the item is pinned to the Speed dial, as the last Listen again card that showed
/// it said; `None`: no card has carried a pin toggle for it, so its menu offers none.
pub fn speed_dial(target: &Target) -> Option<bool> {
    SPEED_DIAL.read().unwrap_or_else(|e| e.into_inner()).get(&target_key(target)).map(|t| t.pinned)
}

/// [`speed_dial`] for a song's menu, which knows the song by its id.
pub fn speed_dial_song(video_id: &str) -> Option<bool> {
    SPEED_DIAL.read().unwrap_or_else(|e| e.into_inner()).get(&format!("v:{video_id}")).map(|t| t.pinned)
}

/// Forget every pin: they're the account's, and another one (or none) is signed in.
pub fn forget_speed_dial() {
    speed_dials().clear();
}

/// Keep a card's pin toggle, if its menu carries one: only Listen again's do.
fn note_speed_dial(target: &Target, menu: &Value) {
    if let Some(t) = parse_speed_dial(menu) {
        speed_dials().insert(target_key(target), t);
    }
}

/// A card menu's Pin to Listen again toggle, which is the Speed dial's. YouTube Music marks
/// it with `KEEP` (`KEEP_OFF` when the default action is Unpin), apart from the bookmark
/// that saves a song or a list to the library.
fn parse_speed_dial(menu: &Value) -> Option<SpeedDial> {
    arr(&menu["menuRenderer"]["items"]).iter().find_map(|i| {
        let t = &i["toggleMenuServiceItemRenderer"];
        let token = |endpoint: &str| t[endpoint]["feedbackEndpoint"]["feedbackToken"].as_str().map(str::to_owned);
        let (default, toggled) = (token("defaultServiceEndpoint")?, token("toggledServiceEndpoint")?);
        match t["defaultIcon"]["iconType"].as_str()? {
            // The default action pins it; `isToggled` says it's pinned already.
            "KEEP" => Some(SpeedDial { pinned: t["isToggled"] == true, pin: default, unpin: toggled }),
            // The default action unpins it.
            "KEEP_OFF" => Some(SpeedDial { pinned: true, pin: toggled, unpin: default }),
            _ => None,
        }
    })
}

/// Pin a Listen again item to the Speed dial, or unpin it, by the toggle its card's menu
/// carried. Already as asked: nothing to do.
pub async fn set_speed_dial(api: &Api, target: &Target, pinned: bool) -> anyhow::Result<()> {
    let key = target_key(target);
    let (toggle, token) = {
        let toggles = SPEED_DIAL.read().unwrap_or_else(|e| e.into_inner());
        let toggle = toggles.get(&key).ok_or_else(|| anyhow::anyhow!("YouTube Music offers no Speed dial pin for this item"))?;
        if toggle.pinned == pinned {
            return Ok(());
        }
        (toggle.clone(), if pinned { toggle.pin.clone() } else { toggle.unpin.clone() })
    };
    let v = api.call_signed_in("feedback", json!({ "feedbackTokens": [token] })).await?;
    anyhow::ensure!(v["feedbackResponses"][0]["isProcessed"] == true, "YouTube Music didn't take the change");
    // Only the very toggle that was sent: signing out or switching channel meanwhile cleared
    // these, and another account's card of the same item may have taken its place since.
    if let Some(t) = speed_dials().get_mut(&key)
        && *t == toggle
    {
        t.pinned = pinned;
    }
    Ok(())
}

/// The token behind Not interested among a menu's `items`. It's told by its icon: its name
/// comes in the language asked for.
fn not_interested_token(items: &Value) -> Option<String> {
    let entry = arr(items).iter().map(|i| &i["menuServiceItemRenderer"]).find(|i| i["icon"]["iconType"] == "NOT_INTERESTED")?;
    entry["serviceEndpoint"]["feedbackEndpoint"]["feedbackToken"].as_str().map(str::to_owned)
}

/// Tell YouTube Music to stop recommending the item whose menu carried `token`.
pub async fn send_not_interested(api: &Api, token: &str) -> anyhow::Result<()> {
    let v = api.call_signed_in("feedback", json!({ "feedbackTokens": [token] })).await?;
    anyhow::ensure!(v["feedbackResponses"][0]["isProcessed"] == true, "YouTube Music didn't take the change");
    Ok(())
}

/// Each song in a `next` answer's panel, with its menu: the song itself and, on Premium,
/// the other version paired with it.
fn panel_menus(v: &Value) -> impl Iterator<Item = (&str, &Value)> {
    let panel = &v["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]
        ["tabRenderer"]["content"]["musicQueueRenderer"]["content"]["playlistPanelRenderer"];
    arr(&panel["contents"])
        .iter()
        .flat_map(|i| {
            let w = &i["playlistPanelVideoWrapperRenderer"];
            std::iter::once(&i["playlistPanelVideoRenderer"]).chain([&w["primaryRenderer"]["playlistPanelVideoRenderer"]]).chain(arr(&w["counterpart"]).iter().map(half))
        })
        .filter_map(|r| Some((r["videoId"].as_str()?, &r["menu"])))
}

/// A playlist's collaboration settings, as music.youtube.com's Collaborate panel shows
/// them. YouTube adds collaborators by invite link only: whoever opens the link while
/// "Allow new collaborators" is on can add songs.
#[derive(Clone)]
pub struct Collaboration {
    pub playlist_id: String,
    /// Private playlists can't be collaborative.
    pub private: bool,
    pub on: bool,
    pub allow_new: bool,
    pub invite_link: Option<String>,
    pub collaborators: Vec<String>,
    /// The panel's own edits for each switch (`browse/edit_playlist` bodies).
    turn_on: Option<Value>,
    turn_off: Option<Value>,
    allow: Option<Value>,
    revoke: Option<Value>,
}

pub enum CollabChange {
    Collaborate(bool),
    AllowNew(bool),
}

pub async fn collaboration(api: &Api, playlist_id: &str) -> anyhow::Result<Collaboration> {
    let page = api.call_signed_in("browse", json!({"browseId": format!("VL{playlist_id}")})).await?;
    let header = find_key(&page, "musicPlaylistEditHeaderRenderer").ok_or_else(|| anyhow::anyhow!("only your own playlists can be shared for collaboration"))?;
    let private = header["privacy"].as_str() == Some("PRIVATE");
    let Some(params) = header["collaborationSettingsCommand"]["showEngagementPanelEndpoint"]["globalConfiguration"]["params"].as_str() else {
        // A private playlist has no panel until it's made visible: collaboration is off,
        // and turning it on goes through the plain edits.
        anyhow::ensure!(private, "YouTube Music doesn't offer collaboration on this playlist");
        return Ok(Collaboration { playlist_id: playlist_id.to_owned(), private, on: false, allow_new: false, invite_link: None, collaborators: Vec::new(), turn_on: None, turn_off: None, allow: None, revoke: None });
    };
    let panel = api.call_signed_in("get_panel", json!({"panelId": "PAplaylist_collaborate", "params": params})).await?;
    parse_collaboration(playlist_id, private, &panel).ok_or_else(|| anyhow::anyhow!("couldn't read the playlist's collaboration settings"))
}

fn parse_collaboration(playlist_id: &str, private: bool, panel: &Value) -> Option<Collaboration> {
    let vm = find_key(panel, "playlistCollaborationViewModel")?;
    let values = &vm["playlistCollaborationFormSchema"]["initialValues"];
    let switch = |key: &str| &vm[key]["switchListItemViewModel"];
    // A switch's command: the edit itself, or inside a parallel command beside closing the dialog.
    let edit = |cmd: &Value| find_key(cmd, "playlistEditEndpoint").filter(|e| e["actions"].is_array()).cloned();
    let collaborate = switch("collaboratePlaylistCollaborationSetting");
    let allow_new = switch("allowNewCollaboratorsPlaylistCollaborationSetting");
    let link = find_key(&vm["copyLinkButton"], "copyLinkCommand").and_then(|c| c["shortUrl"].as_str()).filter(|u| !u.is_empty());
    // Each collaborator is a list item; its title is the name.
    let mut collaborators = Vec::new();
    collect_titles(&vm["playlistCollaborators"], &mut collaborators);
    Some(Collaboration {
        playlist_id: playlist_id.to_owned(),
        private,
        on: values["isCollaborationEnabled"].as_bool().or(collaborate["switchedOnByDefault"].as_bool()).unwrap_or(false),
        allow_new: values["isAllowNewCollaboratorsEnabled"].as_bool().or(allow_new["switchedOnByDefault"].as_bool()).unwrap_or(false),
        invite_link: link.map(str::to_owned),
        collaborators,
        turn_on: edit(&collaborate["switchOnCommand"]),
        turn_off: edit(&collaborate["switchOffCommand"]),
        allow: edit(&allow_new["switchOnCommand"]),
        revoke: edit(&allow_new["switchOffCommand"]),
    })
}

fn collect_titles(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let Some(t) = m.get("title").and_then(|t| t["content"].as_str()) {
                out.push(t.to_owned());
                return;
            }
            m.values().for_each(|x| collect_titles(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| collect_titles(x, out)),
        _ => {}
    }
}

/// Switch collaboration (or new collaborators) on or off with the panel's own edit.
/// Turning it on for a private playlist first makes it unlisted, as it must be.
pub async fn set_collaboration(api: &Api, c: &Collaboration, change: CollabChange) -> anyhow::Result<()> {
    let id = c.playlist_id.as_str();
    let fallback = |action: Value| json!({"playlistId": id, "actions": [action]});
    let body = match change {
        CollabChange::Collaborate(true) if c.private => {
            write(api, "browse/edit_playlist", fallback(json!({"action": "ACTION_SET_PLAYLIST_PRIVACY", "playlistPrivacy": "UNLISTED"}))).await?;
            // For several seconds after that, YouTube still sees it as private and
            // refuses the invite link ("Precondition check failed").
            let invite = fallback(json!({"action": "ACTION_CREATE_COLLABORATION_INVITE_LINK"}));
            for _ in 0..8 {
                match write(api, "browse/edit_playlist", invite.clone()).await {
                    Err(e) if e.downcast_ref::<crate::ytmapi::ApiError>().is_some_and(|a| a.status == 400) => tokio::time::sleep(std::time::Duration::from_secs(2)).await,
                    r => return r.map(drop),
                }
            }
            invite
        }
        CollabChange::Collaborate(true) => c.turn_on.clone().unwrap_or_else(|| fallback(json!({"action": "ACTION_CREATE_COLLABORATION_INVITE_LINK"}))),
        CollabChange::Collaborate(false) => c.turn_off.clone().unwrap_or_else(|| fallback(json!({"action": "ACTION_SET_CLOSED_TO_CONTRIBUTIONS", "closedToContributions": true}))),
        CollabChange::AllowNew(true) => c.allow.clone().unwrap_or_else(|| fallback(json!({"action": "ACTION_CREATE_COLLABORATION_INVITE_LINK"}))),
        CollabChange::AllowNew(false) => c.revoke.clone().unwrap_or_else(|| fallback(json!({"action": "ACTION_REVOKE_COLLABORATION_TOKENS"}))),
    };
    write(api, "browse/edit_playlist", body).await?;
    Ok(())
}

// ------------------------------------------------------------------------ parsing

fn continuation(sec: &Value) -> Option<String> {
    sec["continuations"][0]["nextContinuationData"]["continuation"].as_str().map(str::to_owned)
}

fn shelves(contents: &Value, include_videos: bool) -> Vec<Shelf> {
    // YouTube Music can send the Speed dial in both its old carousel and the newer
    // grid while it rolls the grid out; one shelf is kept, the grid's. The carousel stays
    // when the grid holds nothing that could be read.
    let parsed: Vec<(bool, Shelf)> = arr(contents)
        .iter()
        .filter_map(|s| {
            let g = &s["musicGridCarouselShelfViewModel"];
            let grid = g.is_object();
            let shelf = if grid { grid_shelf(g, include_videos) } else { shelf(s, include_videos) };
            shelf.map(|shelf| (grid, shelf))
        })
        .collect();
    let grid_speed_dial = parsed.iter().any(|(grid, shelf)| *grid && shelf.speed_dial);
    parsed.into_iter().filter(|(grid, shelf)| *grid || !(grid_speed_dial && shelf.speed_dial)).map(|(_, shelf)| shelf).collect()
}

/// Whether a `musicGridCarouselShelfViewModel` is the Speed dial: its headline says so
/// (in the feed's language) or its items are typed as Speed dial entries.
fn grid_is_speed_dial(g: &Value) -> bool {
    let headline = g["header"]["sectionHeaderViewModel"]["headline"]["content"]
        .as_str()
        .unwrap_or_default();
    headline.eq_ignore_ascii_case("speed dial")
        || arr(&g["contents"]).iter().any(|i| {
            i["lockupViewModel"]["contentType"].as_str() == Some("LOCKUP_CONTENT_TYPE_SPEED_DIAL")
        })
}

/// A shelf YouTube Music sends in its view-model form (`musicGridCarouselShelfViewModel`),
/// which the web client uses for the Speed dial: a title above lockup cards whose tap
/// command names the song, album, playlist or artist. Read as card shelves like the old
/// carousels, with the same music-video filter.
fn grid_shelf(g: &Value, include_videos: bool) -> Option<Shelf> {
    let more = browse_link(&g["headerTrailingButton"]["buttonViewModel"]["onTap"]["innertubeCommand"]);
    let speed_dial = grid_is_speed_dial(g) || more.as_ref().is_some_and(|more| more.id == LISTEN_AGAIN);
    let headline = g["header"]["sectionHeaderViewModel"]["headline"]["content"]
        .as_str()
        .filter(|t| !t.is_empty());
    let title = headline
        .unwrap_or(if speed_dial {
            "Speed dial"
        } else {
            return None;
        })
        .to_owned();
    let mut not_interested = std::collections::HashMap::new();
    let cards: Vec<Card> = arr(&g["contents"])
        .iter()
        .filter_map(|i| {
            let r = &i["lockupViewModel"];
            let card = lockup_card(r)?;
            // A lockup's menu is the popup its ⋮ button opens.
            let menu = &r["metadata"]["lockupMetadataViewModel"]["menuButton"]["buttonViewModel"]["onTap"]["innertubeCommand"]["openPopupAction"]["popup"]["menuPopupRenderer"];
            if let Some(token) = not_interested_token(&menu["items"]) {
                not_interested.insert(target_key(&card.target), token);
            }
            Some(card)
        })
        .collect();
    let cards = if include_videos {
        cards
    } else {
        let kept: Vec<Card> = cards
            .iter()
            .filter(|c| !matches!(&c.target, Target::Song(t) if t.has_video()))
            .cloned()
            .collect();
        // Like Listen again's carousel: videos stay when nothing else would be left.
        if !kept.is_empty() || !speed_dial {
            kept
        } else {
            cards
        }
    };
    (!cards.is_empty()).then_some(Shelf {
        title,
        strapline: None,
        strap_thumb: None,
        own: false,
        speed_dial,
        more,
        not_interested: not_interested.into(),
        kind: ShelfKind::Cards(cards),
    })
}

/// A lockup view model as a card: its title, the metadata line beneath (and the artist
/// links in it), its thumbnails, and the page or song its tap command opens.
fn lockup_card(r: &Value) -> Option<Card> {
    let title = r["metadata"]["lockupMetadataViewModel"]["title"]["content"]
        .as_str()
        .filter(|t| !t.is_empty())?;
    let tap = &r["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"];
    if tap.is_null() {
        return None;
    }
    let parts: Vec<&Value> = arr(&r["metadata"]["lockupMetadataViewModel"]["metadata"]["contentMetadataViewModel"]["metadataRows"])
        .iter()
        .flat_map(|row| arr(&row["metadataParts"]))
        .collect();
    let subtitle = parts
        .iter()
        .filter_map(|p| p["text"]["content"].as_str())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" • ");
    let links: Vec<Link> = parts.iter().flat_map(|p| lockup_links(&p["text"])).collect();
    let thumbs = lockup_thumbs(r);
    let explicit = lockup_explicit(&r["metadata"]);
    let target = lockup_target(tap, title, &thumbs, &links, explicit)?;
    if let Target::Song(t) = &target {
        note_library_toggle(&t.id, &r["menu"]);
    }
    note_speed_dial(&target, &r["menu"]);
    let round = matches!(target, Target::Artist(_));
    let album_explicit = matches!(target, Target::Album(_)) && explicit;
    Some(Card {
        title: title.to_owned(),
        subtitle,
        thumbs,
        target,
        round,
        links,
        album: None,
        album_explicit,
    })
}

/// The artists linked in a lockup's text ("A & B"), each named by the part of it their
/// command covers.
fn lockup_links(text: &Value) -> Vec<Link> {
    let Some(content) = text["content"].as_str() else { return Vec::new() };
    let runs = arr(&text["commandRuns"]);
    runs.iter()
        .filter_map(|run| {
            let be = &run["onTap"]["innertubeCommand"]["browseEndpoint"];
            let pt = be["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str();
            if !matches!(pt, Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL")) {
                return None;
            }
            // Without a usable range, a lone command is the whole text's.
            let name = run_text(content, run).or_else(|| (runs.len() == 1).then(|| content.to_owned()))?;
            Some(Link { name, id: be["browseId"].as_str().map(str::to_owned) })
        })
        .collect()
}

/// The part of `content` a command run covers. Its range counts UTF-16 code units.
fn run_text(content: &str, run: &Value) -> Option<String> {
    let at = |key: &str| run[key].as_u64().and_then(|n| usize::try_from(n).ok());
    let start = at("startIndex")?;
    let end = start.checked_add(at("length")?)?;
    let units: Vec<u16> = content.encode_utf16().collect();
    String::from_utf16(units.get(start..end)?).ok().filter(|name| !name.is_empty())
}

/// Whether a lockup's metadata carries the explicit badge, wherever in it that sits.
fn lockup_explicit(metadata: &Value) -> bool {
    match metadata {
        Value::String(s) => s == "MUSIC_EXPLICIT_BADGE",
        Value::Object(m) => m.values().any(lockup_explicit),
        Value::Array(a) => a.iter().any(lockup_explicit),
        _ => false,
    }
}

fn lockup_thumbs(r: &Value) -> Vec<Thumb> {
    let image = &r["contentImage"];
    let sources = image["thumbnailViewModel"]["image"]["sources"]
        .as_array()
        .or_else(|| {
            image["collectionThumbnailViewModel"]["primaryThumbnail"]["thumbnailViewModel"]["image"]
                ["sources"]
                .as_array()
        });
    sources
        .into_iter()
        .flatten()
        .filter_map(|t| {
            Some(Thumb {
                url: t["url"].as_str()?.to_owned(),
                width: t["width"].as_u64().unwrap_or(0) as u32,
                height: t["height"].as_u64().unwrap_or(0) as u32,
            })
        })
        .collect()
}

fn lockup_target(tap: &Value, title: &str, thumbs: &[Thumb], artists: &[Link], explicit: bool) -> Option<Target> {
    if let Some(id) = tap["watchEndpoint"]["videoId"]
        .as_str()
        .filter(|id| !id.is_empty())
    {
        return Some(Target::Song(Track {
            id: id.to_owned(),
            title: title.to_owned(),
            artists: artists.to_vec(),
            album: None,
            year: None,
            duration: None,
            thumbs: thumbs.to_vec(),
            track_nr: None,
            plays: None,
            music_video: music_video(&[tap]),
            video: has_video(&[tap]),
            explicit,
            live: None,
            stands_for: None,
        }));
    }
    if let Some(id) = tap["watchPlaylistEndpoint"]["playlistId"]
        .as_str()
        .filter(|id| !id.is_empty())
    {
        return Some(Target::Playlist(id.to_owned()));
    }
    target(tap)
}

fn shelf(s: &Value, include_videos: bool) -> Option<Shelf> {
    shelf_with(s, include_videos, podcasts())
}

fn shelf_with(s: &Value, include_videos: bool, show_podcasts: bool) -> Option<Shelf> {
    let r = &s["musicCarouselShelfRenderer"];
    if r.is_null() {
        return None;
    }
    let h = &r["header"]["musicCarouselShelfBasicHeaderRenderer"];
    let title = text(&h["title"])?;
    let strapline = text(&h["strapline"]);
    let strap_thumb = thumbs(&h["thumbnail"]["musicThumbnailRenderer"]).into_iter().next().map(|t| t.url);
    let own = page_type(&h["thumbnail"]["musicThumbnailRenderer"]["onTap"]) == Some("MUSIC_PAGE_TYPE_USER_CHANNEL");
    // The speed dial opens Listen again from its More button, and sometimes from its title.
    // The title is translated, so the id is what tells it apart. It carries the account's
    // own channel as its thumbnail (`own`) too, which is how it is told when neither link
    // is sent.
    let more = browse_link(&h["moreContentButton"]["buttonRenderer"]["navigationEndpoint"])
        .or_else(|| browse_link(&h["title"]["runs"][0]["navigationEndpoint"]));
    let speed_dial = own || more.as_ref().is_some_and(|more| more.id == LISTEN_AGAIN);
    // Music videos stay out of the feed while "Show music videos on Home" is off, which
    // empties a shelf of nothing but videos. Listen again still hides its videos when songs
    // remain, and keeps them only when filtering would leave it empty (#1048).
    // Quick picks and Recommended songs hold song rows that YouTube Music types as videos (a
    // channel's cover, a music video). They play as audio like any song, so only the video
    // cards are dropped.
    let raw = arr(&r["contents"]);
    let mut items: Vec<&Value> = raw.iter().filter(|i| include_videos || !is_video(i) || !i["musicResponsiveListItemRenderer"].is_null()).collect();
    if items.is_empty() && speed_dial {
        items = raw.iter().collect();
    }
    let mut not_interested = std::collections::HashMap::new();
    let mut note = |target: &Target, r: &Value| {
        if let Some(token) = not_interested_token(&r["menu"]["menuRenderer"]["items"]) {
            not_interested.insert(target_key(target), token);
        }
    };
    let mut song = |r: &Value, read: fn(&Value) -> Option<Track>| {
        let t = read(r)?;
        note(&Target::Song(t.clone()), r);
        Some(t)
    };
    let kind = if show_podcasts && items.iter().any(|i| !i["musicMultiRowListItemRenderer"].is_null()) {
        let tracks: Vec<Track> = items.iter().filter_map(|i| song(&i["musicMultiRowListItemRenderer"], episode)).collect();
        let rows = r["numItemsPerColumn"].as_str().and_then(|n| n.parse().ok()).unwrap_or(3);
        ShelfKind::Songs { tracks, rows, episodes: true }
    } else if items.iter().any(|i| !i["musicResponsiveListItemRenderer"].is_null()) {
        let tracks: Vec<Track> = items.iter().filter_map(|i| song(&i["musicResponsiveListItemRenderer"], list_item)).collect();
        let rows = r["numItemsPerColumn"].as_str().and_then(|n| n.parse().ok()).unwrap_or(4);
        ShelfKind::Songs { tracks, rows, episodes: false }
    } else {
        let cards = items.iter().filter_map(|i| {
            let r = &i["musicTwoRowItemRenderer"];
            let card = two_row(r)?;
            note(&card.target, r);
            Some(card)
        });
        ShelfKind::Cards(cards.collect())
    };
    let empty = match &kind {
        ShelfKind::Cards(c) => c.is_empty(),
        ShelfKind::Songs { tracks, .. } => tracks.is_empty(),
    };
    // Only a card shelf is drawn in two rows, so the flag says what is drawn.
    let speed_dial = speed_dial && matches!(&kind, ShelfKind::Cards(_));
    (!empty).then_some(Shelf { title, strapline, strap_thumb, own, speed_dial, more, not_interested: not_interested.into(), kind })
}

/// The browse page a navigation endpoint opens, when it opens one.
fn browse_link(nav: &Value) -> Option<BrowseLink> {
    let browse = &nav["browseEndpoint"];
    let id = browse["browseId"].as_str().filter(|id| !id.is_empty())?;
    Some(BrowseLink { id: id.to_owned(), params: browse["params"].as_str().filter(|p| !p.is_empty()).map(str::to_owned) })
}

/// The album a menu's Go to album opens: a song card's only mention of its album.
fn menu_album(menu: &Value) -> Option<String> {
    // Read as a row's album link is: the item carries its navigation as a text run does.
    // The first album item with an id wins, so a broken one ahead of it doesn't hide it.
    arr(&menu["menuRenderer"]["items"])
        .iter()
        .map(|i| &i["menuNavigationItemRenderer"])
        .filter(|i| page_type(i) == Some("MUSIC_PAGE_TYPE_ALBUM"))
        .find_map(|i| browse_id(i).filter(|id| !id.is_empty()))
}

/// A square/round card (album, playlist, artist, or a song shown as a card).
fn two_row(r: &Value) -> Option<Card> {
    let title = text(&r["title"])?;
    let subtitle = text(&r["subtitle"]).unwrap_or_default();
    let thumbs = thumbs(&r["thumbnailRenderer"]["musicThumbnailRenderer"]);
    let nav = &r["navigationEndpoint"];
    let target = if let Some(video_id) = nav["watchEndpoint"]["videoId"].as_str() {
        Target::Song(Track {
            id: video_id.to_owned(),
            title: title.clone(),
            artists: artists_or_show(&r["subtitle"]),
            album: None,
            year: None,
            duration: None,
            thumbs: thumbs.clone(),
            track_nr: None,
            plays: None,
            music_video: music_video(&[nav]),
            video: has_video(&[nav]),
            explicit: explicit(&r["subtitleBadges"]),
            live: live_badge(&r["subtitleBadges"]),
            stands_for: None,
        })
    } else if let Some(playlist) = nav["watchPlaylistEndpoint"]["playlistId"].as_str() {
        Target::Playlist(playlist.to_owned())
    } else {
        target(nav)?
    };
    if let Target::Song(t) = &target {
        note_library_toggle(&t.id, &r["menu"]);
    }
    note_speed_dial(&target, &r["menu"]);
    if let Target::Album(id) = &target {
        note_album_playlist(id, &r["menu"]);
    }
    let round = matches!(target, Target::Artist(_));
    let album = matches!(target, Target::Song(_)).then(|| menu_album(&r["menu"])).flatten();
    let album_explicit = matches!(target, Target::Album(_)) && explicit(&r["subtitleBadges"]);
    Some(Card { title, subtitle, thumbs, target, round, links: artists_or_show(&r["subtitle"]), album, album_explicit })
}

/// What a browse endpoint opens.
fn target(nav: &Value) -> Option<Target> {
    let id = nav["browseEndpoint"]["browseId"].as_str()?.to_owned();
    // Your uploads' own artist and album pages, whatever page type their links carry; Library
    // › Uploads' own tabs open another way.
    if id.starts_with(UPLOADS) {
        return match upload_kind(&id)? {
            "MUSIC_PAGE_TYPE_ALBUM" => Some(Target::Album(id)),
            _ => Some(Target::Artist(id)),
        };
    }
    Some(match page_type(nav)? {
        "MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_AUDIOBOOK" => Target::Album(id),
        "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" => Target::Artist(id),
        // An artist's songs in your library ("MPLA" and their channel): their own page opens.
        "MUSIC_PAGE_TYPE_LIBRARY_ARTIST" => Target::Artist(id.strip_prefix("MPLA").unwrap_or(&id).to_owned()),
        "MUSIC_PAGE_TYPE_PLAYLIST" => Target::Playlist(id.strip_prefix("VL").unwrap_or(&id).to_owned()),
        // A show opens as the playlist it is, by its own page (see `list_id`).
        "MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE" if podcasts() => Target::Playlist(id),
        _ => return None,
    })
}

/// A list row that opens a page rather than playing (search results, chart artists).
fn list_card(r: &Value) -> Option<Card> {
    let target = target(&r["navigationEndpoint"])?;
    let col = |i: usize| &r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"];
    let title = text(col(0))?;
    let detail = col(1);
    let line: String = runs(detail).filter_map(|r| r["text"].as_str()).collect();
    let mut parts: Vec<&str> = line.split(" • ").filter(|p| !p.is_empty()).collect();
    // Search rows lead with the kind ("Artist • 239M monthly audience", "アーティスト • …"),
    // unlinked and in the language asked for; a card shows it already.
    let unlinked_first = runs(detail).next().is_some_and(|r| r["navigationEndpoint"].is_null());
    if matches!(target, Target::Artist(_)) && parts.len() >= 2 && unlinked_first {
        parts.remove(0);
    }
    let subtitle = match &target {
        Target::Playlist(_) => std::iter::once("Playlist").chain(parts.iter().copied().filter(|p| *p != "Playlist")).collect::<Vec<_>>().join(" • "),
        Target::Artist(_) if parts.is_empty() => "Artist".into(),
        _ => parts.join(" • "),
    };
    let round = matches!(target, Target::Artist(_));
    let album_explicit = matches!(target, Target::Album(_)) && explicit(&r["badges"]);
    Some(Card { title, subtitle, thumbs: thumbs(&r["thumbnail"]["musicThumbnailRenderer"]), target, round, links: artist_links(detail), album: None, album_explicit })
}

/// A podcast episode as Home's Podcasts feed and a show's page list it: its show stands
/// where a song's artist does, linked to the show's page.
fn episode(r: &Value) -> Option<Track> {
    let id = r["onTap"]["watchEndpoint"]["videoId"].as_str()?.to_owned();
    let length = runs(&r["playbackProgress"]["musicPlaybackProgressRenderer"]["durationText"]).filter_map(|run| run["text"].as_str()).find_map(spoken_duration);
    Some(Track { id, title: text(&r["title"])?, artists: show_links(&r["secondTitle"]), duration: length, thumbs: thumbs(&r["thumbnail"]["musicThumbnailRenderer"]), ..Default::default() })
}

/// An episode in search results: "Episode • Dec 28, 2025 • <its show>" where a song has
/// its artists, which is what `list_item` would take the date for. Episodes show no plays.
fn episode_row(r: &Value) -> Option<Track> {
    let mut t = list_item(r)?;
    t.artists = show_links(&r["flexColumns"][1]["musicResponsiveListItemFlexColumnRenderer"]["text"]);
    t.album = None;
    t.plays = None;
    Some(t)
}

/// The podcast shows named in a line of text, each linked to its page.
fn show_links(v: &Value) -> Vec<Link> {
    runs(v)
        .filter(|run| page_type(run) == Some("MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE"))
        .map(|run| Link { name: run["text"].as_str().unwrap_or_default().to_owned(), id: browse_id(run) })
        .collect()
}

/// "3 hr 36 min", "49 min", "1 hr", "45 sec", and as some other languages write them
/// ("7 分 49 秒", "1 Std. 5 Min.") → seconds.
fn spoken_duration(s: &str) -> Option<u32> {
    let mut words = s.split_whitespace().peekable();
    let (mut total, mut any) = (0u32, false);
    // Every word has to belong to a pair: a trailing number or word on its own
    // ("1 hr 30", "1 hr junk") is not a length this can read whole.
    while words.peek().is_some() {
        let (Some(n), Some(unit)) = (words.next(), words.next()) else { return None };
        let n: u32 = n.parse().ok()?;
        total = total.checked_add(n.checked_mul(match unit.trim_end_matches('.') {
            "hr" | "hrs" | "hour" | "hours" | "h" | "Std" | "時間" | "시간" | "ч" => 3600,
            "min" | "mins" | "Min" | "分" | "분" | "мин" => 60,
            "sec" | "secs" | "s" | "Sek" | "秒" | "초" | "сек" => 1,
            _ => return None,
        })?)?;
        any = true;
    }
    any.then_some(total)
}

/// A song row (playlists, search, history, album tracks, Quick picks).
/// Music videos and other uploaded videos (not songs). Feeds, charts and radios drop them;
/// your own playlists, likes and history keep what you put there.
fn is_video(item: &Value) -> bool {
    // Only where the item itself plays: a playlist card can hold its first video's type too.
    let (two, row) = (&item["musicTwoRowItemRenderer"], &item["musicResponsiveListItemRenderer"]);
    let own = [&two["navigationEndpoint"], &row["overlay"], &row["flexColumns"][0], &item["navigationEndpoint"]];
    has_video(&own)
}

/// A video of any kind (an official music video, a channel's upload), not a song.
fn has_video(parts: &[&Value]) -> bool {
    matches!(video_type(parts), Some("MUSIC_VIDEO_TYPE_OMV" | "MUSIC_VIDEO_TYPE_UGC" | "MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_MUSIC"))
}

/// The first `musicVideoType` under these parts of an item.
fn video_type<'a>(parts: &[&'a Value]) -> Option<&'a str> {
    fn find(v: &Value) -> Option<&str> {
        match v {
            Value::Object(m) => m.get("musicVideoType").and_then(Value::as_str).or_else(|| m.values().find_map(find)),
            Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    parts.iter().find_map(|p| find(p))
}

/// An official music video (the label's upload of a song with its video), not the song
/// itself, a user upload or a cover.
fn music_video(parts: &[&Value]) -> bool {
    video_type(parts) == Some("MUSIC_VIDEO_TYPE_OMV")
}

/// Marked explicit: an "E" among the item's badges (rows' `badges`, cards' `subtitleBadges`).
fn explicit(badges: &Value) -> bool {
    arr(badges).iter().any(|b| b["musicInlineBadgeRenderer"]["icon"]["iconType"] == "MUSIC_EXPLICIT_BADGE")
}

/// Live broadcast or artist station badge (`liveBadgeRenderer`) among `badges` or `subtitleBadges`.
/// YouTube Music sends localized label text (`"STATION"` in English, `"STASIUN"` in Indonesian, etc.)
/// with the same `watchEndpoint` shape as regular live streams.
fn live_badge(badges: &Value) -> Option<crate::model::LiveKind> {
    for b in arr(badges) {
        let r = &b["liveBadgeRenderer"];
        if r.is_null() {
            continue;
        }
        let up = text(&r["label"]).unwrap_or_default().trim().to_uppercase();
        if up.contains("STATION") || up.contains("STASIUN") || up.contains("STAZIONE") || up.contains("ESTACIÓN") || up.contains("ESTACAO") || up.contains("ESTAÇÃO") {
            return Some(crate::model::LiveKind::Station);
        }
        return Some(crate::model::LiveKind::Live);
    }
    None
}

fn list_item(r: &Value) -> Option<Track> {
    let cols = arr(&r["flexColumns"]);
    let col = |i: usize| cols.get(i).map(|c| &c["musicResponsiveListItemFlexColumnRenderer"]["text"]);
    let title = text(col(0)?)?;
    let id = r["playlistItemData"]["videoId"]
        .as_str()
        .or_else(|| runs(col(0)?).find_map(|run| run["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str()))?
        .to_owned();
    // The second column starts with the artists ("A & B", linked or not), then on
    // search rows " • Album • 3:22"; the rest hold plays, album and so on.
    let mut artists = Vec::new();
    let mut album = None;
    let mut duration = None;
    let mut plays = None;
    let mut in_artists = true;
    let parts = [&r["overlay"], &r["flexColumns"][0]];
    let (music_video, video) = (music_video(&parts), has_video(&parts));
    for c in 1..cols.len() {
        let column = arr(&col(c)?["runs"]);
        for (i, run) in column.iter().enumerate() {
            let name = run["text"].as_str().unwrap_or_default();
            // Uploads link their artist and album to the account's own pages of them.
            let (kind, id) = (upload_page(run).or_else(|| page_type(run)), browse_id(run));
            if c == 1 && in_artists {
                match name.trim() {
                    "•" => in_artists = false,
                    _ if joins_names(column, i) => {}
                    "Song" | "Video" | "Episode" if i == 0 => {}
                    n if kind.is_none_or(|k| k == "MUSIC_PAGE_TYPE_ARTIST" || k == "MUSIC_PAGE_TYPE_USER_CHANNEL") && !looks_like_duration(n) && !ends_with_plays(n) => {
                        artists.push(Link { name: n.to_owned(), id: id.clone() })
                    }
                    _ => {}
                }
                if in_artists {
                    continue;
                }
            }
            match kind {
                Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL") => {
                    if let Some(known) = artists.iter_mut().find(|artist| artist.name == name && artist.id.is_none()) {
                        known.id = id;
                    } else if !artists.iter().any(|artist| artist.name == name && artist.id == id) {
                        artists.push(Link { name: name.to_owned(), id });
                    }
                }
                Some("MUSIC_PAGE_TYPE_ALBUM") => album = Some(Link { name: name.to_owned(), id }),
                // Search rows put the length in the text ("Artist • Album • 3:22").
                _ if duration.is_none() && looks_like_duration(name) => duration = parse_duration(name),
                _ if ends_with_plays(name) => plays = count(name),
                // In another language ("再生回数 966万 回"): an unlinked count in a column
                // of its own, or after the artists on a song's row (a video's is its views).
                // Not a date ("Dec 28, 2025", "2025/12/28"), which holds more than one number.
                None if plays.is_none() && id.is_none() && (c >= 2 || !video) => plays = lone_count(name),
                _ => {}
            }
        }
        in_artists = false;
    }
    // An episode names its show where a song names its artists, sometimes after its date.
    let shows = col(1).map(show_links).unwrap_or_default();
    if !shows.is_empty() {
        artists = shows;
    }
    // Playlist rows carry the length ("3:45") in a fixed column.
    if let Some(d) = r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]["runs"][0]["text"].as_str().and_then(parse_duration) {
        duration = Some(d);
    }
    let track_nr = text(&r["index"]).and_then(|n| n.parse().ok());
    let stands_for = like_target(&r["menu"]).filter(|v| *v != id);
    note_library_toggle(&id, &r["menu"]);
    Some(Track { id, title, artists, album, year: None, duration, thumbs: thumbs(&r["thumbnail"]["musicThumbnailRenderer"]), track_nr, plays, music_video, video, explicit: explicit(&r["badges"]), live: live_badge(&r["badges"]), stands_for })
}

/// The video a row's menu likes or unlikes. In Liked Music, a video liked on YouTube is
/// listed as the song YouTube Music matched it to, and its menu still points at the video.
fn like_target(menu: &Value) -> Option<String> {
    fn find(v: &Value) -> Option<&str> {
        match v {
            Value::Object(m) => m.get("likeEndpoint").and_then(|e| e["target"]["videoId"].as_str()).or_else(|| m.values().find_map(find)),
            Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    find(menu).map(str::to_owned)
}

/// A song in a radio / up-next panel.
fn panel_item(r: &Value) -> Option<Track> {
    let id = r["videoId"].as_str()?.to_owned();
    let title = text(&r["title"])?;
    let byline = &r["longBylineText"];
    let mut artists = artists_or_show(byline);
    if artists.is_empty()
        && let Some(name) = runs(byline).next().and_then(|r| r["text"].as_str())
    {
        artists.push(Link { name: name.to_owned(), id: None });
    }
    let album = runs(byline)
        .find(|run| page_type(run) == Some("MUSIC_PAGE_TYPE_ALBUM"))
        .map(|run| Link { name: run["text"].as_str().unwrap_or_default().to_owned(), id: browse_id(run) });
    let year = byline_year(byline);
    note_library_toggle(&id, &r["menu"]);
    Some(Track {
        id,
        title,
        artists,
        album,
        year,
        duration: text(&r["lengthText"]).as_deref().and_then(parse_duration),
        thumbs: thumbs(r),
        track_nr: None,
        plays: None,
        music_video: music_video(&[&r["navigationEndpoint"]]),
        video: has_video(&[&r["navigationEndpoint"]]),
        explicit: explicit(&r["badges"]),
        live: live_badge(&r["badges"]),
        stands_for: None,
    })
}

/// Release year from a watch panel byline ("Artist • Album • 2022"), after the first "•"
/// and unlinked so an artist or album named like a year is not taken for one.
fn byline_year(byline: &Value) -> Option<u16> {
    let all = arr(&byline["runs"]);
    let after = all.iter().position(|r| r["text"].as_str().is_some_and(|t| t.trim() == "\u{2022}"))?;
    all[after + 1..]
        .iter()
        .rev()
        .filter(|r| r["navigationEndpoint"].is_null())
        .filter_map(|r| r["text"].as_str().map(str::trim))
        .find_map(parse_year)
}

/// The artists linked in a line of text, or the show when there are none: an episode names
/// it there, and is told apart by it.
fn artists_or_show(v: &Value) -> Vec<Link> {
    let artists = artist_links(v);
    if artists.is_empty() { show_links(v) } else { artists }
}

fn artist_links(v: &Value) -> Vec<Link> {
    runs(v)
        .filter(|run| matches!(upload_page(run).or_else(|| page_type(run)), Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL")))
        .map(|run| Link { name: run["text"].as_str().unwrap_or_default().to_owned(), id: browse_id(run) })
        .collect()
}

/// Names in a header strapline, linked when they are.
fn links(v: &Value) -> Vec<Link> {
    let all = arr(&v["runs"]);
    (0..all.len())
        .filter(|&i| !joins_names(all, i))
        .filter_map(|i| Some(Link { name: all[i]["text"].as_str()?.trim().to_owned(), id: browse_id(&all[i]) }))
        .collect()
}

/// The run at `i` goes between names rather than being one, in any language: unlinked, and
/// no letters or digits (",", "&", "•", "、"), or a word between two linked names ("und", "et", "및").
fn joins_names(all: &[Value], i: usize) -> bool {
    let linked = |j: usize| all.get(j).is_some_and(|r| !r["navigationEndpoint"].is_null());
    let text = all[i]["text"].as_str().unwrap_or_default();
    // Italian album credits can send the final name as plain text, after a padded "e".
    let italian = text.trim() == "e" && text.starts_with(char::is_whitespace) && text.ends_with(char::is_whitespace);
    !linked(i) && (!text.chars().any(char::is_alphanumeric)
        || i > 0 && (linked(i - 1) && linked(i + 1) || italian && i + 1 < all.len()))
}

fn ends_with_plays(s: &str) -> bool {
    s.strip_suffix("plays").is_some_and(|head| head.ends_with(char::is_whitespace))
}

fn is_bidi(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn looks_like_duration(s: &str) -> bool {
    s.contains(':') && s.split(':').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn parse_duration(s: &str) -> Option<u32> {
    s.split(':').try_fold(0u32, |acc, p| acc.checked_mul(60)?.checked_add(p.trim().parse::<u32>().ok()?))
}

/// "3.6B plays", "40.1M", "12K subscribers", and as other languages write them ("再生回数
/// 966万 回", "1,2 Mio. Aufrufe") → the number. A comma or dot before three digits groups
/// thousands, before fewer it's the decimal point. A fraction without a unit after it isn't
/// a count: `None`, rather than one off by the unit.
pub(crate) fn count(s: &str) -> Option<u64> {
    count_and_rest(s).map(|(n, _)| n)
}

/// [`count`], when `s` holds no other number: "2025年12月28日" and "28.12.2025" are dates.
fn lone_count(s: &str) -> Option<u64> {
    count_and_rest(s).filter(|(_, rest)| !rest.contains(|c: char| c.is_ascii_digit())).map(|(n, _)| n)
}

/// [`count`], and the text after its number.
fn count_and_rest(orig: &str) -> Option<(u64, &str)> {
    let start = orig.find(|c: char| c.is_ascii_digit())?;
    let (prefix, s) = orig.split_at(start);
    let (mut num, mut fraction, mut i) = (String::new(), false, 0);
    while let Some(c) = s[i..].chars().next() {
        let next = i + c.len_utf8();
        let digits_after = s[next..].bytes().take_while(|d| d.is_ascii_digit()).count();
        match c {
            '0'..='9' => num.push(c),
            ',' | '.' | '\u{a0}' | '\u{202f}' if !fraction && digits_after == 3 => {}
            ',' | '.' if !fraction && digits_after > 0 => {
                fraction = true;
                num.push('.');
            }
            _ => break,
        }
        i = next;
    }
    let unit = s[i..].trim_start_matches(|c: char| c.is_whitespace() || is_bidi(c));
    // Split on whitespace and bidi marks only so "mil." (1e6) stays distinct from "mil" (1e3).
    let mut words = unit.split(|c: char| c.is_whitespace() || is_bidi(c)).filter(|w| !w.is_empty());
    let raw_word = words.next().unwrap_or_default();
    let next_word = words.next();
    let word = raw_word.trim_end_matches(['.', '॰']);
    let mult = match unit.chars().next() {
        Some('万' | '萬' | '만') => 1e4,
        Some('億' | '亿' | '억') => 1e8,
        _ if raw_word == "mil." => 1e6,
        _ if raw_word == "t." => 1e3,
        _ => match word {
            // Spanish billions: "3,4 mil M".
            "mil" if next_word == Some("M") => 1e9,
            // Assamese billions: "3.7 শঃ কোঃ".
            "শঃ" if next_word == Some("কোঃ") => 1e9,
            // Indonesian billions: "1,2 M pemutaran" / "1,2 M x ditonton" (M = miliar).
            "M" if matches!(next_word, Some("pemutaran" | "ditonton" | "kali" | "x" | "pendengar" | "subscriber" | "audiens")) => 1e9,
            // Turkish thousands: "221 B dinlenme", "3,89 B", "Aylık kitle: 254 B" (B = bin).
            "B" if matches!(next_word, Some("dinlenme" | "görüntüleme" | "abone" | "izleyici")) || prefix.contains("kitle") || s[..i].contains(',') => 1e3,
            "K" | "k" | "Tsd" | "mil" | "mila" | "tys" | "тыс" | "тис" | "rb" | "Rb" | "tis" | "hilj" | "хил" | "хиљ" | "илј" | "tuh" | "χιλ" | "E" | "հզր" | "þ" | "ათ" | "м" | "миң" | "tūkst" | "мян" | "mijë" | "ming" | "N" | "ሺ" | "ألف" | "هزار" | "ہزار" | "हज़ार" | "हजार" | "ह" | "হাজাৰ" | "হা" | "હજાર" | "ਹਜ਼ਾਰ" | "ពាន់" | "ພັນ" | "พัน" | "ହ" => 1e3,
            "หมื่น" | "သောင်း" => 1e4,
            "lakh" | "लाख" | "লাখ" | "লা" | "લાખ" | "ಲಕ್ಷ" | "ലക്ഷം" | "ਲੱਖ" | "லட்சம்" | "లక్షలు" | "لاکھ" | "แสน" | "သိန်း" => 1e5,
            "M" | "m" | "Mio" | "mio" | "mi" | "Mln" | "mln" | "млн" | "jt" | "Jt" | "milj" | "mill" | "mn" | "Mn" | "мил" | "εκ" | "մլն" | "მლნ" | "сая" | "J" | "Tr" | "ሚ" | "مليون" | "میلیون" | "নিযুত" | "លាន" | "ລ້ານ" | "ล้าน" | "ନି" => 1e6,
            "crore" | "क" | "करोड" | "कोटी" | "কো" | "કરોડ" | "ಕೋಟಿ" | "കോടി" | "ਕਰੋੜ" | "கோடி" | "కోట్లు" | "کروڑ" | "ကုဋေ" | "ဋေ" => 1e7,
            "B" | "bn" | "Mrd" | "mrd" | "Md" | "md" | "bi" | "Mld" | "mld" | "млрд" | "mlr" | "Mlr" | "mjd" | "mlrd" | "mia" | "δισ" | "G" | "մլրդ" | "ma" | "მლრდ" | "млд" | "mljrd" | "милј" | "тэрбум" | "mM" | "Mr" | "T" | "ቢ" | "مليار" | "میلیارد" | "अ" | "અબજ" | "अब्ज" | "अरब" | "ਅਰਬ" | "ارب" | "ប៊ីលាន" | "ຕື້" | "พันล้าน" | "ବି" => 1e9,
            _ => {
                // Prefix units (Swahili "elfu 221", Sinhala "ද221ක්" / "මි55ක්" / "බි3.7ක්").
                let pre = prefix.trim_end_matches(|c: char| c.is_whitespace() || is_bidi(c));
                if pre.ends_with("elfu") || pre.ends_with('ද') {
                    1e3
                } else if pre.ends_with("මි") {
                    1e6
                } else if pre.ends_with("බි") {
                    1e9
                } else if fraction {
                    return None;
                } else {
                    1.0
                }
            }
        },
    };
    Some(((num.parse::<f64>().ok()? * mult).round() as u64, &s[i..]))
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn runs(v: &Value) -> impl Iterator<Item = &Value> {
    arr(&v["runs"]).iter()
}

fn text(v: &Value) -> Option<String> {
    let s: String = runs(v).filter_map(|r| r["text"].as_str()).collect();
    (!s.is_empty()).then_some(s)
}

/// Like [`text`], for an artist's description: an address YouTube Music shortened for show
/// ("https://en.wikipedia.org/wiki/Justin_...") becomes the whole one its run links to, so the
/// Wikipedia and license credits open the right pages. Whole addresses are left as they are.
fn description(v: &Value) -> Option<String> {
    let s: String = runs(v)
        .filter_map(|r| {
            let t = r["text"].as_str()?;
            let shortened = (t.starts_with("https://") || t.starts_with("http://")) && (t.ends_with("...") || t.ends_with('…'));
            let full = shortened.then(|| link_target(r)).flatten();
            Some(full.unwrap_or_else(|| t.to_owned()))
        })
        .collect();
    (!s.is_empty()).then_some(s)
}

/// The web address a run links to, out of YouTube's "leaving YouTube" redirect if it's
/// wrapped in one. Only http(s) addresses.
fn link_target(run: &Value) -> Option<String> {
    let mut url = url::Url::parse(run["navigationEndpoint"]["urlEndpoint"]["url"].as_str()?).ok()?;
    let youtube = url.host_str().is_some_and(|h| h == "youtube.com" || h.ends_with(".youtube.com"));
    if youtube && url.path() == "/redirect" {
        let q = url.query_pairs().find(|(k, _)| k == "q")?.1.into_owned();
        url = url::Url::parse(&q).ok()?;
    }
    matches!(url.scheme(), "http" | "https").then(|| url.into())
}

fn thumbs(r: &Value) -> Vec<Thumb> {
    arr(&r["thumbnail"]["thumbnails"])
        .iter()
        .filter_map(|t| {
            Some(Thumb {
                url: t["url"].as_str()?.to_owned(),
                width: t["width"].as_u64().unwrap_or(0) as u32,
                height: t["height"].as_u64().unwrap_or(0) as u32,
            })
        })
        .collect()
}

fn page_type(v: &Value) -> Option<&str> {
    let nav = if v["navigationEndpoint"].is_null() { v } else { &v["navigationEndpoint"] };
    nav["browseEndpoint"]["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str()
}

fn browse_id(run: &Value) -> Option<String> {
    run["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str().map(str::to_owned)
}

/// The account's uploads pages: Library › Uploads and its tabs, and an uploaded artist's
/// or album's own page.
const UPLOADS: &str = "FEmusic_library_privately_owned_";

/// Which of your uploads' pages a browse id opens: an uploaded artist's
/// ("FEmusic_library_privately_owned_artist_detail…") or album's ("…_release_detail…"),
/// as the page type their links should carry. They don't always (an artist's is often
/// UNKNOWN).
fn upload_kind(id: &str) -> Option<&'static str> {
    let rest = id.strip_prefix(UPLOADS)?;
    if rest.starts_with("artist_detail") {
        Some("MUSIC_PAGE_TYPE_ARTIST")
    } else if rest.starts_with("release_detail") {
        Some("MUSIC_PAGE_TYPE_ALBUM")
    } else {
        None
    }
}

/// An uploaded artist's or album's page, which only the account that uploaded it can see.
pub fn uploaded(id: &str) -> bool {
    upload_kind(id).is_some()
}

/// One of the account's uploaded songs: its artist or album link opens an uploads page,
/// or the uploads last listed have it. A song's video ID alone doesn't tell.
pub fn is_upload(t: &Track) -> bool {
    let ids = || t.artists.iter().filter_map(|a| a.id.as_deref()).chain(t.album.as_ref().and_then(|a| a.id.as_deref()));
    ids().any(uploaded) || upload_entity(&t.id).is_some()
}

/// An uploaded song's artist or album run, read as the artist or album it names.
fn upload_page(run: &Value) -> Option<&'static str> {
    upload_kind(run["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Provider;

    /// A description in runs as YouTube Music sends an artist's (Justin Hayward's, 2026-12-18):
    /// the addresses shortened for show, the whole ones in the runs' links.
    fn wiki_description(shown: &str, link: &str) -> Value {
        json!({"runs": [
            {"text": "A singer.\n\nFrom Wikipedia ("},
            {"text": shown, "navigationEndpoint": {"urlEndpoint": {"url": link}}},
            {"text": ") under Creative Commons Attribution CC-BY-SA 3.0 ("},
            {"text": "http://creativecommons.org/licenses/b...", "navigationEndpoint": {"urlEndpoint": {"url": "http://creativecommons.org/licenses/by-sa/3.0/legalcode"}}},
            {"text": ")"},
        ]})
    }

    #[test]
    fn a_shortened_wikipedia_address_is_made_whole() {
        let d = description(&wiki_description("https://en.wikipedia.org/wiki/Justin_...", "https://en.wikipedia.org/wiki/Justin_Hayward")).unwrap();
        assert_eq!(d, "A singer.\n\nFrom Wikipedia (https://en.wikipedia.org/wiki/Justin_Hayward) under Creative Commons Attribution CC-BY-SA 3.0 (http://creativecommons.org/licenses/by-sa/3.0/legalcode)");
    }

    #[test]
    fn a_redirect_link_gives_the_address_inside() {
        let link = "https://www.youtube.com/redirect?event=channel_description&redir_token=abc&q=https%3A%2F%2Fen.wikipedia.org%2Fwiki%2FPrince_%28musician%29";
        let d = description(&wiki_description("https://en.wikipedia.org/wiki/Prince_...", link)).unwrap();
        assert!(d.contains("(https://en.wikipedia.org/wiki/Prince_(musician))"), "{d}");
        // The single-character ellipsis counts as shortened too.
        let d = description(&wiki_description("https://en.wikipedia.org/wiki/Prince_…", link)).unwrap();
        assert!(d.contains("(https://en.wikipedia.org/wiki/Prince_(musician))"), "{d}");
    }

    #[test]
    fn only_web_links_replace_the_shown_address() {
        let shown = "https://en.wikipedia.org/wiki/Justin_...";
        for link in ["javascript:alert(1)", "file:///C:/x", "https://www.youtube.com/redirect?q=javascript%3Aalert(1)", "https://www.youtube.com/redirect?event=x", "not a url"] {
            let d = description(&wiki_description(shown, link)).unwrap();
            assert!(d.contains(&format!("({shown})")), "{link}: {d}");
        }
        // A whole address stays as shown, even if its link differs.
        let v = json!({"runs": [{"text": "https://en.wikipedia.org/wiki/Sia", "navigationEndpoint": {"urlEndpoint": {"url": "https://www.youtube.com/redirect?q=https%3A%2F%2Fexample.com%2F"}}}]});
        assert_eq!(description(&v).as_deref(), Some("https://en.wikipedia.org/wiki/Sia"));
        // A link on ordinary words doesn't replace the words.
        let v = json!({"runs": [{"text": "Wikipedia", "navigationEndpoint": {"urlEndpoint": {"url": "https://en.wikipedia.org/wiki/X"}}}]});
        assert_eq!(description(&v).as_deref(), Some("Wikipedia"));
        // Runs without links come through as they are.
        assert_eq!(description(&json!({"runs": [{"text": "Just "}, {"text": "words"}]})).as_deref(), Some("Just words"));
        assert_eq!(description(&json!({})), None);
    }

    /// A song row or a video card, typed as `kind`.
    fn home_item(renderer: &str, id: &str, kind: &str) -> Value {
        let watch = json!({"videoId": id, "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": kind}}});
        match renderer {
            "musicResponsiveListItemRenderer" => json!({renderer: {
                "flexColumns": [
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": format!("Song {id}"), "navigationEndpoint": {"watchEndpoint": watch}}]}}},
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Some Artist"}]}}},
                ],
                "playlistItemData": {"videoId": id},
            }}),
            _ => json!({renderer: {"title": {"runs": [{"text": format!("Video {id}")}]}, "navigationEndpoint": {"watchEndpoint": watch}}}),
        }
    }

    fn home_shelf(title: &str, items: Vec<Value>) -> Shelf {
        home_shelf_with(title, items, false)
    }

    fn home_shelf_with(title: &str, items: Vec<Value>, videos: bool) -> Shelf {
        let header = json!({"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": title}]}}});
        shelf(&json!({"musicCarouselShelfRenderer": {"header": header, "contents": items}}), videos).expect("a shelf")
    }

    #[test]
    fn home_song_shelf_keeps_rows_typed_as_videos() {
        let row = "musicResponsiveListItemRenderer";
        let items = vec![
            home_item(row, "aaaaaaaaaaa", "MUSIC_VIDEO_TYPE_ATV"),
            home_item(row, "bbbbbbbbbbb", "MUSIC_VIDEO_TYPE_UGC"),
            home_item(row, "ccccccccccc", "MUSIC_VIDEO_TYPE_OMV"),
        ];
        let ShelfKind::Songs { tracks, .. } = home_shelf("Quick picks", items).kind else { panic!("not a song shelf") };
        let ids: Vec<&str> = tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc"]);
    }

    #[test]
    fn home_cards_for_videos_are_still_dropped() {
        let card = "musicTwoRowItemRenderer";
        let items = vec![home_item(card, "aaaaaaaaaaa", "MUSIC_VIDEO_TYPE_ATV"), home_item(card, "bbbbbbbbbbb", "MUSIC_VIDEO_TYPE_UGC")];
        let ShelfKind::Cards(cards) = home_shelf("Trending", items).kind else { panic!("not a card shelf") };
        assert_eq!(cards.len(), 1);
    }

    #[test]
    fn show_music_videos_on_home_keeps_the_cards_too() {
        let card = "musicTwoRowItemRenderer";
        let items = vec![home_item(card, "aaaaaaaaaaa", "MUSIC_VIDEO_TYPE_ATV"), home_item(card, "bbbbbbbbbbb", "MUSIC_VIDEO_TYPE_UGC")];
        let ShelfKind::Cards(cards) = home_shelf_with("Trending", items, true).kind else { panic!("not a card shelf") };
        assert_eq!(cards.len(), 2);
    }

    #[test]
    fn only_a_confirmed_like_goes_with_the_other_version() {
        assert!(takes_like_away(&Ok(Some(SongRating::Like))));
        // A dislike would go with it; nothing to take, or nothing known: left alone.
        assert!(!takes_like_away(&Ok(Some(SongRating::Dislike))));
        assert!(!takes_like_away(&Ok(Some(SongRating::Indifferent))));
        assert!(!takes_like_away(&Ok(None)));
        assert!(!takes_like_away(&Err(anyhow::anyhow!("couldn't read it"))));
    }

    #[test]
    fn a_refused_add_offering_add_anyway_is_about_duplicates() {
        // Trimmed from YouTube Music's answers (November 2026): one song, then two.
        let add = |opt: &str| json!({"playlistEditEndpoint": {"actions": [{"action": "ACTION_ADD_VIDEO", "addedVideoId": "a", "dedupeOption": opt}]}});
        let toast = json!({"status": "STATUS_FAILED", "actions": [{"addToToastAction": {"item": {"notificationActionRenderer": {"actionButton": {"buttonRenderer": {"command": add("DEDUPE_OPTION_SKIP")}}}}}}]});
        let dialog = json!({"status": "STATUS_FAILED", "actions": [{"confirmDialogEndpoint": {"content": {"confirmDialogRenderer": {
            "cancelButton": {"buttonRenderer": {"command": add("DEDUPE_OPTION_DROP_DUPLICATE")}},
            "confirmButton": {"buttonRenderer": {"command": add("DEDUPE_OPTION_SKIP")}},
        }}}}]});
        assert!(asks_about_duplicates(&toast));
        assert!(asks_about_duplicates(&dialog));
        assert!(!asks_about_duplicates(&json!({"status": "STATUS_FAILED", "actions": []})));
        assert!(!asks_about_duplicates(&json!({"status": "STATUS_SUCCEEDED", "actions": [{"addToToastAction": {}}]})));
    }

    #[test]
    fn the_playlists_ticked_for_a_song_are_the_ones_holding_it() {
        let option = |id: &str, has: &str| json!({"playlistAddToOptionRenderer": {"playlistId": id, "containsSelectedVideos": has}});
        let answer = json!({"contents": [{"addToPlaylistRenderer": {"playlists": [option("PLa", "ALL"), option("VLPLb", "ALL"), option("PLc", "NONE")]}}]});
        assert_eq!(playlists_holding(&answer), Some(HashSet::from(["PLa".to_owned(), "PLb".to_owned()])));
        // Listing none at all isn't an answer: the dialog can't tell which to tick.
        assert_eq!(playlists_holding(&json!({"contents": []})), None);
    }

    #[test]
    fn song_rating_comes_from_the_requested_player_button() {
        let mut response = json!({
            "playerOverlays": {"playerOverlayRenderer": {"actions": [
                {"likeButtonRenderer": {"target": {"videoId": "another"}, "likeStatus": "DISLIKE"}},
                {"likeButtonRenderer": {"target": {"videoId": "song"}, "likeStatus": "INDIFFERENT"}}
            ]}},
            "contents": {"likeEndpoint": {"target": {"videoId": "song"}, "status": "DISLIKE"}}
        });
        assert_eq!(parse_song_rating(&response, "song"), Some(SongRating::Indifferent));
        assert_eq!(parse_song_rating(&response, "another"), Some(SongRating::Dislike));
        assert_eq!(parse_song_rating(&response, "missing"), None);
        let status = &mut response["playerOverlays"]["playerOverlayRenderer"]["actions"][1]["likeButtonRenderer"]["likeStatus"];
        *status = json!("LIKE");
        assert_eq!(parse_song_rating(&response, "song"), Some(SongRating::Like));
    }

    #[test]
    fn song_rating_reads_the_signed_in_players_entity() {
        let mut response = json!({
            "currentVideoEndpoint": {"watchEndpoint": {"videoId": "song"}},
            "playerOverlays": {"playerOverlayRenderer": {"videoActionBar": {"videoActionBarViewModel": {"buttons": [
                {"buttonViewModel": {"segmentedLikeDislikeButtonViewModel": {
                    "likeButtonViewModel": {"likeButtonViewModel": {
                        "likeStatusEntityKey": "song-rating",
                        "likeStatusEntity": {"key": "song-rating", "likeStatus": "DISLIKE"}
                    }}
                }}}
            ]}}}},
            "frameworkUpdates": {"entityBatchUpdate": {"mutations": [
                {"payload": {"likeStatusEntity": {"key": "another-rating", "likeStatus": "LIKE"}}}
            ]}}
        });
        assert_eq!(parse_song_rating(&response, "song"), Some(SongRating::Dislike));
        assert_eq!(parse_song_rating(&response, "another"), None);
        response["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array_mut().unwrap().push(
            json!({"payload": {"likeStatusEntity": {"key": "song-rating", "likeStatus": "INDIFFERENT"}}}),
        );
        assert_eq!(parse_song_rating(&response, "song"), Some(SongRating::Indifferent));
    }

    #[test]
    fn play_report_asks_with_the_signature_timestamp() {
        let body = report_play_body("gIhejm0k3dU", Some(20767));
        assert_eq!(body["videoId"], "gIhejm0k3dU");
        assert_eq!(body["playbackContext"]["contentPlaybackContext"]["signatureTimestamp"], 20767);
        // Without a prepared player it asks as before rather than not at all.
        let body = report_play_body("gIhejm0k3dU", None);
        assert!(body.get("playbackContext").is_none());
        assert_eq!(body["contentCheckOk"], true);
    }

    #[test]
    fn own_playlist_sorts_come_from_the_menu() {
        let item = |title: &str, on: bool, action: Value| json!({"title": title, "selected": on, "serviceEndpoint": {"playlistEditEndpoint": {"playlistId": "PL1", "actions": [action]}}});
        let shelf = json!({"header": {"musicSideAlignedItemRenderer": {"startItems": [{"sortFilterSubMenuRenderer": {"subMenuItems": [
            item("Manual ordering", false, json!({"action": "ACTION_SET_PLAYLIST_VIDEO_ORDER", "playlistVideoOrder": 0})),
            item("Newest first", true, json!({"action": "ACTION_SET_PLAYLIST_VIDEO_ORDER", "playlistVideoOrder": 1})),
            item("Title", false, json!({"action": "ACTION_SET_PLAYLIST_DYNAMIC_SORT_PREFERENCE", "playlistDynamicSortPreference": 1})),
        ]}}]}}});
        let s = sorts(&shelf);
        let got: Vec<(&str, bool, bool)> = s.iter().map(|s| (s.name.as_str(), s.on, s.manual)).collect();
        assert_eq!(got, [("Manual ordering", false, true), ("Newest first", true, false), ("Title", false, false)]);
        assert_eq!(s[1].actions[0]["playlistVideoOrder"], 1);
        // Liked Music's menu has nothing to send: no Sort of YouTube Music's there.
        let liked = json!({"header": {"musicSideAlignedItemRenderer": {"startItems": [{"sortFilterSubMenuRenderer": {"subMenuItems": [{"title": "Newest first", "selected": true}]}}]}}});
        assert!(sorts(&liked).is_empty());
    }

    #[test]
    fn charts_list_the_countries_that_have_them() {
        let choice = |code: &str, on: bool| json!({"payload": {"musicFormBooleanChoice": {"opaqueToken": code, "selected": on}}});
        let page = json!({"frameworkUpdates": {"entityBatchUpdate": {"mutations": [
            {"payload": {"musicForm": {"id": "menu"}}}, choice("VN", true), choice("ZZ", false), choice("JP", false), choice("??", false)
        ]}}});
        assert_eq!(parse_charts(&page).countries, [("VN".to_owned(), true), (GLOBAL.to_owned(), false), ("JP".to_owned(), false)]);
        assert!(parse_charts(&json!({})).countries.is_empty());
    }

    #[test]
    fn moods_and_genres_are_read_with_their_categories() {
        let button = |name: &str, params: &str| json!({"musicNavigationButtonRenderer": {"buttonText": {"runs": [{"text": name}]}, "solid": {"leftStripeColor": 4288988671u64},
            "clickCommand": {"browseEndpoint": {"browseId": "FEmusic_moods_and_genres_category", "params": params}}}});
        let grid = |title: &str, items: Vec<Value>| json!({"gridRenderer": {"header": {"gridHeaderRenderer": {"title": {"runs": [{"text": title}]}}}, "items": items}});
        let v = json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
            grid("Moods & moments", vec![button("Chill", "p1"), button("Focus", "p2")]),
            grid("Genres", vec![button("Rock", "p3")]),
            grid("Empty", vec![]),
        ]}}}}]}}});
        let groups = super::parse_moods(&v);
        assert_eq!(groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["Moods & moments", "Genres"]);
        assert_eq!((groups[0].moods[1].title.as_str(), groups[0].moods[1].params.as_str(), groups[0].moods[1].color), ("Focus", "p2", 0xFFA4_C5FF));
        let page = json!({"header": {"musicHeaderRenderer": {"title": {"runs": [{"text": "Chill"}]}}},
            "contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
                {"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Coffee shop blends"}]}}},
                    "contents": [{"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Mellow"}]}, "navigationEndpoint": {"browseEndpoint": {"browseId": "VLRDCLAK5uy_x", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}}}]}}
            ]}}}}]}}});
        let m = super::parse_mood(&page, "p1");
        assert_eq!((m.title.as_str(), m.shelves.len(), m.shelves[0].title.as_str()), ("Chill", 1, "Coffee shop blends"));
    }

    /// An `accountItem` as the account switcher lists it.
    fn account_item(name: &str, handle: Option<&str>, selected: bool, page: Option<&str>, datasync: &str) -> Value {
        let mut tokens = vec![json!({"accountStateToken": {"hasChannel": true}}), json!({"datasyncIdToken": {"datasyncIdToken": datasync}})];
        if let Some(p) = page {
            tokens.push(json!({"pageIdToken": {"pageId": p}}));
        }
        let mut item = json!({
            "accountName": {"runs": [{"text": name}]},
            "isSelected": selected,
            "serviceEndpoint": {"selectActiveIdentityEndpoint": {"supportedTokens": tokens}},
        });
        if let Some(h) = handle {
            item["channelHandle"] = json!({"simpleText": h});
        }
        json!({"accountItem": item})
    }

    fn switcher(sections: Vec<Vec<Value>>) -> Value {
        let sections: Vec<Value> = sections
            .into_iter()
            .map(|items| json!({"accountSectionListRenderer": {"contents": [{"accountItemSectionRenderer": {"contents": items}}]}}))
            .collect();
        json!({"actions": [{"getMultiPageMenuAction": {"menu": {"multiPageMenuRenderer": {"sections": sections}}}}]})
    }

    #[test]
    fn channels_are_the_accounts_own_then_its_brand_channels() {
        let v = switcher(vec![
            vec![
                account_item("Ada", Some("@ada"), true, None, "111||"),
                account_item("Ada Records", Some("@adarecords"), false, Some("900"), "900||111"),
                account_item("Ada Live", None, false, Some("901"), "901||111"),
            ],
            // Another Google account signed in in the same browser, and its brand channel.
            vec![account_item("Bob", Some("@bob"), false, None, "222||"), account_item("Bob's Band", None, false, Some("902"), "902||222")],
        ]);
        let list = parse_channels(&v);
        let ids: Vec<_> = list.iter().map(|c| (c.name.as_str(), c.page_id.as_deref())).collect();
        assert_eq!(ids, [("Ada", None), ("Ada Records", Some("900")), ("Ada Live", Some("901"))]);
        assert_eq!(list[0].handle.as_deref(), Some("@ada"));
        assert!(list.iter().all(|c| c.has_channel));
    }

    /// The signed-in account's channels, as Settings lists them.
    /// `YTM_DATA_DIR=<profile> cargo test --release -- --ignored channels_live --nocapture`
    #[tokio::test]
    #[ignore]
    async fn channels_live() {
        let api = Api::new(&std::path::PathBuf::from(std::env::var("YTM_DATA_DIR").unwrap()));
        let current = api.account().expect("no session in the vault").channel().map(str::to_owned);
        for c in channels(&api).await.unwrap() {
            let mark = if c.page_id == current { "*" } else { " " };
            println!("{mark} {} {:?} channel {} page {:?}", c.name, c.handle, c.has_channel, c.page_id);
        }
    }

    #[test]
    fn a_google_account_without_a_channel_is_listed_as_such() {
        let mut own = account_item("Ada", None, true, None, "111||");
        own["accountItem"]["hasChannel"] = json!(false);
        own["accountItem"]["accountByline"] = json!({"runs": [{"text": "No channel"}]});
        let v = switcher(vec![vec![own, account_item("Ada", Some("@ada5564"), false, Some("900"), "900||111")]]);
        let list = parse_channels(&v);
        assert_eq!(list.iter().map(|c| (c.has_channel, c.handle.as_deref())).collect::<Vec<_>>(), [(false, None), (true, Some("@ada5564"))]);
    }

    #[test]
    fn a_switcher_without_the_accounts_own_channel_lists_nothing() {
        assert!(parse_channels(&json!({"actions": []})).is_empty());
        let only_brand = switcher(vec![vec![account_item("Ada Records", None, true, Some("900"), "900||111")]]);
        assert!(parse_channels(&only_brand).is_empty());
        // None selected: which account is this one's isn't guessed.
        let unselected = switcher(vec![vec![account_item("Ada", None, false, None, "111||"), account_item("Ada Records", None, false, Some("900"), "900||111")]]);
        assert!(parse_channels(&unselected).is_empty());
    }

    #[test]
    fn brand_channels_of_an_unknown_account_are_left_out_beside_other_accounts() {
        let pages = |v: &Value| parse_channels(v).into_iter().map(|c| c.page_id).collect::<Vec<_>>();
        // No datasync id on a brand channel: whose it is is unknown.
        let mut brand = account_item("Bob's Band", None, false, Some("902"), "");
        brand["accountItem"]["serviceEndpoint"]["selectActiveIdentityEndpoint"]["supportedTokens"] = json!([{"pageIdToken": {"pageId": "902"}}]);
        let two_accounts = switcher(vec![vec![account_item("Ada", None, true, None, "111||"), account_item("Bob", None, false, None, "222||"), brand.clone()]]);
        assert_eq!(pages(&two_accounts), [None]);
        // With only this account in the switcher, it can only be this one's.
        let one_account = switcher(vec![vec![account_item("Ada", None, true, None, "111||"), brand]]);
        assert_eq!(pages(&one_account), [None, Some("902".to_owned())]);
    }

    #[test]
    fn past_searches_come_with_their_remove_token() {
        // Trimmed from a signed-in get_search_suggestions answer (October 2026).
        let terms = json!([
            {"historySuggestionRenderer": {"suggestion": {"runs": [{"text": "lo", "bold": true}, {"text": "fi beats"}]},
                "serviceEndpoint": {"feedbackEndpoint": {"feedbackToken": "tok"}},
                "navigationEndpoint": {"searchEndpoint": {"query": "lofi beats"}}}},
            {"searchSuggestionRenderer": {"suggestion": {"runs": [{"text": "lo"}, {"text": "ve songs"}]}}}
        ]);
        let old = json!({"contents": [
            {"searchSuggestionsSectionRenderer": {"contents": terms.clone()}},
            {"searchSuggestionsSectionRenderer": {"contents": [{"musicResponsiveListItemRenderer": {}}]}}
        ]});
        let new = json!({"contents": [{"sectionListRenderer": {"contents": [{"musicShelfRenderer": {
            "contents": [terms[0].clone(), {"musicResponsiveListItemRenderer": {}}, terms[1].clone()]
        }}]}}]});
        let expected = [
            Suggestion { text: "lofi beats".into(), forget: Some("tok".into()) },
            Suggestion { text: "love songs".into(), forget: None },
        ];
        assert_eq!(parse_suggestions(&old), expected);
        assert_eq!(parse_suggestions(&new), expected);
    }

    /// A playlist's row as YouTube Music sends it; a greyed out one says nothing of what it plays.
    fn playlist_row(id: &str, title: &str, greyed: bool) -> Value {
        let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let mut r = json!({
            "flexColumns": [col(json!([{"text": title}])), col(json!([{"text": "Someone"}])), {"musicResponsiveListItemFlexColumnRenderer": {"text": {}}}],
            "overlay": {"musicItemThumbnailOverlayRenderer": {}},
            "playlistItemData": {"videoId": id, "playlistSetVideoId": format!("set-{id}")},
        });
        if greyed {
            r["musicItemRendererDisplayPolicy"] = json!("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT");
        } else {
            let watch = json!({"videoId": id, "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_UGC"}}});
            r["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]["musicPlayButtonRenderer"]["playNavigationEndpoint"]["watchEndpoint"] = watch;
        }
        json!({"musicResponsiveListItemRenderer": r})
    }

    /// A get_queue answer listing these videos, each with whether it plays.
    fn queue_answer(videos: &[(&str, bool)]) -> Value {
        let queued = videos.iter().map(|(id, plays)| {
            let mut r = json!({"videoId": id});
            if !plays {
                r["unplayableText"] = json!({"runs": [{"text": "Video unavailable"}]});
            }
            json!({"content": {"playlistPanelVideoRenderer": r}})
        });
        json!({"queueDatas": queued.collect::<Vec<_>>()})
    }

    #[tokio::test]
    async fn a_playlists_greyed_out_rows_are_left_out_unless_they_play() {
        // A hidden video still has its id, so it used to be listed and queued.
        let rows = json!([
            playlist_row("aaaaaaaaaaa", "Plays", false),
            playlist_row("bbbbbbbbbbb", "Hidden", true),
            playlist_row("ccccccccccc", "Greyed but plays", true),
            playlist_row("ddddddddddd", "Not in the answer", true),
            playlist_row("eeeeeeeeeee", "Plays too", false),
        ]);
        let answer = |ids: Vec<String>| async move {
            assert_eq!(ids, ["bbbbbbbbbbb", "ccccccccccc", "ddddddddddd"]);
            Ok(queue_answer(&[("bbbbbbbbbbb", false), ("ccccccccccc", true)]))
        };
        let titles = |tracks: &[Track]| tracks.iter().map(|t| t.title.clone()).collect::<Vec<_>>();
        let mut page = rows.clone();
        // YouTube said nothing of one.
        assert!(!keep_playable(&mut page, false, answer).await);
        let (tracks, set_ids, _) = list_page(arr(&page));
        assert_eq!(titles(&tracks), ["Plays", "Greyed but plays", "Plays too"]);
        // Each song left keeps its own entry id.
        assert_eq!(set_ids, ["aaaaaaaaaaa", "ccccccccccc", "eeeeeeeeeee"].map(|id| Some(format!("set-{id}"))));
        // The one that plays is a video, as the rows around it are.
        assert!(tracks.iter().all(|t| t.video && !t.music_video));
        // A later page's too.
        let mut more = json!({"continuationContents": {"musicPlaylistShelfContinuation": {"contents": rows}}});
        keep_playable(&mut more, false, answer).await;
        let (tracks, set_ids, _) = playlist_continuation(&more, None).unwrap();
        assert_eq!((titles(&tracks), set_ids.len()), (vec!["Plays".to_owned(), "Greyed but plays".to_owned(), "Plays too".to_owned()], 3));
        // One that names its album is a song.
        let mut song = json!([playlist_row("ccccccccccc", "A song", true)]);
        song[0]["musicResponsiveListItemRenderer"]["flexColumns"][2]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"] = json!([{"text": "Its album"}]);
        assert!(keep_playable(&mut song, false, |_| async { Ok(queue_answer(&[("ccccccccccc", true)])) }).await);
        assert!(!list_page(arr(&song)).0[0].video);
        // No answer, or one that can't be read: none of them.
        for failed in [None, Some(json!({})), Some(json!({"queueDatas": "?"}))] {
            let mut page = rows.clone();
            assert!(!keep_playable(&mut page, false, |_| std::future::ready(failed.clone().ok_or_else(|| anyhow::anyhow!("503")))).await);
            assert_eq!(titles(&list_page(arr(&page)).0), ["Plays", "Plays too"]);
        }
        // Told that they don't play, or refused alone as a deleted video is, a row is checked.
        for said in [queue_answer(&[("bbbbbbbbbbb", false)]), Value::Null] {
            let mut page = json!([playlist_row("bbbbbbbbbbb", "Hidden", true)]);
            assert!(keep_playable(&mut page, false, |_| std::future::ready(Ok(said.clone()))).await);
            assert!(list_page(arr(&page)).0.is_empty());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn greyed_out_rows_are_only_asked_about_when_there_are_any_and_not_for_long() {
        let mut page = json!([playlist_row("aaaaaaaaaaa", "Plays", false)]);
        let before = page.clone();
        for restricted in [false, true] {
            assert!(keep_playable(&mut page, restricted, |_| async { panic!("asked about a page with no greyed out rows") }).await);
        }
        assert_eq!(page, before);
        let mut page = json!([playlist_row("aaaaaaaaaaa", "Plays", false), playlist_row("bbbbbbbbbbb", "Greyed", true)]);
        // Restricted Mode may be what greyed it out.
        assert!(!keep_playable(&mut page, true, |_| async { panic!("asked in Restricted Mode") }).await);
        assert_eq!(list_page(arr(&page)).0.len(), 1);
        let asked = tokio::time::Instant::now();
        assert!(!keep_playable(&mut page, false, |_| std::future::pending()).await);
        assert_eq!(asked.elapsed().as_secs(), 4);
        assert_eq!(list_page(arr(&page)).0.len(), 1);
    }

    #[tokio::test]
    async fn a_deleted_video_doesnt_hide_the_ones_asked_about_with_it() {
        let ids: Vec<String> = (0..100).map(|i| format!("video{i:06}")).collect();
        let asked = std::cell::Cell::new(0);
        let check = async |gone: &[usize]| {
            asked.set(0);
            let ask = |lot: Vec<String>| {
                asked.set(asked.get() + 1);
                let refused = gone.iter().any(|&g| lot.contains(&ids[g]));
                let videos: Vec<(&str, bool)> = lot.iter().map(|id| (id.as_str(), true)).collect();
                std::future::ready(Ok(if refused { Value::Null } else { queue_answer(&videos) }))
            };
            let (mut playable, mut unchecked) = (HashSet::new(), ids.len());
            which_play(ids.clone(), &mut playable, &mut unchecked, ask).await;
            (playable, unchecked)
        };
        assert_eq!((check(&[]).await.0.len(), asked.get()), (100, 1));
        for gone in [&[0][..], &[63], &[99], &[0, 99], &[37, 62]] {
            let (playable, unchecked) = check(gone).await;
            assert_eq!((playable.len(), unchecked), (100 - gone.len(), 0));
            assert!(gone.iter().all(|&g| !playable.contains(&ids[g])));
            assert!(asked.get() <= 27, "{} requests", asked.get());
        }
        // All of them gone: it gives up rather than ask for each.
        let (playable, unchecked) = check(&(0..100).collect::<Vec<_>>()).await;
        assert_eq!((playable.len(), unchecked, asked.get()), (0, 100, CHECKS_MAX));
    }

    #[tokio::test(start_paused = true)]
    async fn the_rows_confirmed_stay_when_the_others_checks_fail_or_take_too_long() {
        let rows = json!([playlist_row("aaaaaaaaaaa", "First", true), playlist_row("bbbbbbbbbbb", "Second", true)]);
        for slow in [false, true] {
            // Refused together, then one plays and the other's answer doesn't come.
            let ask = |lot: Vec<String>| async move {
                match lot[..] {
                    [_, _] => Ok(Value::Null),
                    _ if lot[0] == "aaaaaaaaaaa" => Ok(queue_answer(&[("aaaaaaaaaaa", true)])),
                    _ if slow => std::future::pending().await,
                    _ => Err(anyhow::anyhow!("503")),
                }
            };
            let mut page = rows.clone();
            assert!(!keep_playable(&mut page, false, ask).await);
            assert_eq!(list_page(arr(&page)).0.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["First"]);
        }
    }

    #[test]
    fn library_songs_list_the_songs_saved_there() {
        // Shaped like a signed-in FEmusic_liked_videos answer (November 2026): a "Shuffle
        // all" row before the songs, and the next page's token on the shelf.
        let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let browse = |id: &str, kind: &str| json!({"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": kind}}}});
        let watch = json!({"watchEndpoint": {"videoId": "JhulBGMA7G4", "playlistId": "MLCT", "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}});
        let song = json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [
                col(json!([{"text": "Harder, Better, Faster, Stronger", "navigationEndpoint": watch}])),
                col(json!([{"text": "Daft Punk", "navigationEndpoint": browse("UC_kRDKYrUlrbtrSiyu5Tflg", "MUSIC_PAGE_TYPE_ARTIST")}])),
                col(json!([{"text": "Discovery", "navigationEndpoint": browse("MPREb_GDfJeO4t1sl", "MUSIC_PAGE_TYPE_ALBUM")}])),
            ],
            "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": "3:45"}]}}}],
        }});
        let shuffle = json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [col(json!([{"text": "Shuffle all"}]))],
            "navigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "MLCT", "params": "wAEB8gECKAE%3D"}},
        }});
        let page = |shelf: Value| json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [shelf]}}}}]}}});
        let v = page(json!({"musicShelfRenderer": {"contents": [shuffle, song], "continuations": [{"nextContinuationData": {"continuation": "next-page"}}]}}));
        // An artist's songs saved there come the same way, under the artist's name.
        let mut theirs = v.clone();
        theirs["header"] = json!({"musicHeaderRenderer": {"title": {"runs": [{"text": "Daft Punk"}]}}});
        let (c, token) = parse_library_artist(&theirs, "MPLAUC_kRDKYrUlrbtrSiyu5Tflg");
        assert_eq!((c.id.as_str(), c.title.as_str(), c.tracks.len()), ("MPLAUC_kRDKYrUlrbtrSiyu5Tflg", "Daft Punk", 1));
        assert!(!c.owned && !c.is_album);
        assert_eq!(token.as_deref(), Some("next-page"));
        let (c, token) = parse_library_songs(&v);
        assert_eq!(c.id, LIBRARY_SONGS);
        assert!(!c.owned && !c.is_album);
        assert_eq!(c.tracks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Harder, Better, Faster, Stronger"]);
        let t = &c.tracks[0];
        assert_eq!((t.id.as_str(), t.artist_line().as_str(), t.duration), ("JhulBGMA7G4", "Daft Punk", Some(225)));
        assert_eq!(t.album.as_ref().map(|a| a.name.as_str()), Some("Discovery"));
        assert_eq!(c.set_ids.len(), c.tracks.len());
        assert_eq!(token.as_deref(), Some("next-page"));
        // The later pages continue as a playlist's do.
        let more = json!({"continuationContents": {"musicShelfContinuation": {"contents": [song]}}});
        let (tracks, _, next) = playlist_continuation(&more, None).unwrap();
        assert_eq!((tracks.len(), next), (1, None));
        // A page of some other shape isn't taken for the end of the list.
        assert!(playlist_continuation(&json!({"responseContext": {}}), None).is_none());
        // Nothing saved yet: a message where the shelf would be, and no songs.
        let (c, token) = parse_library_songs(&page(json!({"itemSectionRenderer": {"contents": [{"messageRenderer": {}}]}})));
        assert!(c.tracks.is_empty() && token.is_none());
    }

    #[test]
    fn suggestions_offer_the_songs_artists_and_albums_they_mean() {
        // Trimmed from get_search_suggestions answers to "daft punk" and "random access
        // memories" (November 2026).
        let browse = |id: &str, kind: &str| json!({"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": kind}}}});
        let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let thumb = json!({"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://lh3.googleusercontent.com/qLhu6P", "width": 60, "height": 60}]}}});
        let daft = browse("UCRr1xG_2WIDs18a6cIiCxeA", "MUSIC_PAGE_TYPE_ARTIST");
        let artist = json!({"musicResponsiveListItemRenderer": {"thumbnail": thumb, "navigationEndpoint": daft,
            "flexColumns": [col(json!([{"text": "Daft Punk"}])), col(json!([{"text": "65.2M monthly audience"}]))]}});
        let song = |kind: &str, id: &str, title: &str, count: &str| {
            let watch = json!({"watchEndpoint": {"videoId": id, "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}});
            json!({"musicResponsiveListItemRenderer": {"thumbnail": thumb, "navigationEndpoint": watch, "playlistItemData": {"videoId": id},
                "flexColumns": [col(json!([{"text": title, "navigationEndpoint": watch}])),
                    col(json!([{"text": kind}, {"text": " • "}, {"text": "Daft Punk", "navigationEndpoint": daft}, {"text": " • "}, {"text": count}]))]}})
        };
        let album = json!({"musicResponsiveListItemRenderer": {"thumbnail": thumb, "navigationEndpoint": browse("MPREb_ram", "MUSIC_PAGE_TYPE_ALBUM"),
            "flexColumns": [col(json!([{"text": "Random Access Memories"}])),
                col(json!([{"text": "Album"}, {"text": " • "}, {"text": "Daft Punk", "navigationEndpoint": daft}, {"text": " • "}, {"text": "2013"}]))]}});
        let term = json!({"searchSuggestionRenderer": {"suggestion": {"runs": [{"text": "daft punk"}]}}});
        let answer = |rows: Vec<Value>| json!({"contents": [
            {"searchSuggestionsSectionRenderer": {"contents": [term.clone()]}},
            {"searchSuggestionsSectionRenderer": {"contents": rows}}
        ]});
        let shelf = |rows: Vec<Value>| {
            let mut items = vec![term.clone()];
            items.extend(rows);
            json!({"contents": [{"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"contents": items}}]}}]})
        };
        let rows = vec![artist, song("Song", "JhulBGMA7G4", "Harder, Better, Faster, Stronger", "401M plays"), album];
        let old = answer(rows.clone());
        let new = shelf(rows);
        let hits = parse_suggested_hits(&old);
        assert_eq!(parse_suggested_hits(&new), hits);
        assert_eq!(parse_suggestions(&old), parse_suggestions(&new));
        assert_eq!(parse_suggestions(&new), [Suggestion { text: "daft punk".into(), forget: None }]);
        let shown: Vec<_> = hits.iter().map(|c| (c.title.as_str(), c.subtitle.as_str(), c.round)).collect();
        assert_eq!(
            shown,
            [("Daft Punk", "65.2M monthly audience", true), ("Harder, Better, Faster, Stronger", "Song • Daft Punk • 401M plays", false), ("Random Access Memories", "Album • Daft Punk • 2013", false)]
        );
        assert!(matches!(&hits[0].target, Target::Artist(id) if id == "UCRr1xG_2WIDs18a6cIiCxeA"));
        assert!(matches!(&hits[2].target, Target::Album(id) if id == "MPREb_ram"));
        let Target::Song(t) = &hits[1].target else { panic!("a song plays") };
        assert_eq!((t.id.as_str(), t.artist_line().as_str()), ("JhulBGMA7G4", "Daft Punk"));
        assert!(!hits[0].thumbs.is_empty() && !t.thumbs.is_empty());
        // In another language the kind is no artist either.
        let hits = parse_suggested_hits(&answer(vec![song("Canción", "wU26xVT_vBU", "One More Time", "860 M de reproducciones")]));
        let Target::Song(t) = &hits[0].target else { panic!("a song plays") };
        assert_eq!(t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Daft Punk"]);
        // An episode plays by its show, and only with podcasts shown.
        let show = browse("MPSPPL1", "MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE");
        let watch = json!({"watchEndpoint": {"videoId": "xjZ31IKfu4Q"}});
        let episode = json!({"musicResponsiveListItemRenderer": {"thumbnail": thumb, "navigationEndpoint": watch, "playlistItemData": {"videoId": "xjZ31IKfu4Q"},
            "flexColumns": [col(json!([{"text": "The Buried Bodies Case", "navigationEndpoint": watch}])),
                col(json!([{"text": "Episode"}, {"text": " • "}, {"text": "Dec 28, 2025"}, {"text": " • "}, {"text": "Radiolab", "navigationEndpoint": show}]))]}});
        let rows = || answer(vec![episode.clone(), song("Song", "JhulBGMA7G4", "Harder, Better, Faster, Stronger", "401M plays")]);
        let off = parse_suggested_hits_with(&rows(), false);
        assert_eq!(off.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Harder, Better, Faster, Stronger"]);
        let on = parse_suggested_hits_with(&rows(), true);
        assert_eq!(on.len(), 2);
        let Target::Song(t) = &on[0].target else { panic!("an episode plays") };
        assert_eq!((t.id.as_str(), t.artist_line().as_str()), ("xjZ31IKfu4Q", "Radiolab"));
        // Recent searches, with nothing typed, have no second section.
        assert!(parse_suggested_hits(&json!({"contents": [{"searchSuggestionsSectionRenderer": {"contents": []}}]})).is_empty());
    }

    #[test]
    fn a_playlist_just_created_has_no_contents_until_its_page_has_a_header() {
        // Trimmed from a playlist's page asked for right after it was created (December 2026):
        // no contents at all, which `playlist_start` reads as `NoPlaylist`, so it's asked for
        // again (#641).
        let fresh = json!({
            "microformat": {"microformatDataRenderer": {"noindex": true}},
            "responseContext": {"serviceTrackingParams": [{"service": "GFEEDBACK", "params": [{"key": "logged_in", "value": "1"}]}]},
        });
        assert!(parse_playlist(&fresh, "PLx").is_none() && fresh["contents"].is_null());
        // A moment later it has a header, and no songs yet: that loads, so a new empty
        // playlist opens without waiting.
        let listed = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "New playlist"}]}
            }}]}}}}]
        }}});
        let (p, token, _) = parse_playlist(&listed, "PLx").unwrap();
        assert!(p.tracks.is_empty() && token.is_none());
    }

    #[test]
    fn revoked_session_reads_as_logged_out() {
        // Trimmed from Liked Music as answered to a revoked session (October 2026).
        let v = json!({
            "contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
                {"itemSectionRenderer": {"contents": [{"messageRenderer": {"text": {"runs": [{"text": "Looking for what you’ve liked?"}]}}}]}}
            ]}}}}]}},
            "responseContext": {"serviceTrackingParams": [{"service": "GFEEDBACK", "params": [{"key": "logged_in", "value": "0"}]}]},
        });
        assert!(parse_playlist(&v, "LM").is_none());
        assert!(crate::ytmapi::logged_out(&v));
        assert!(!crate::ytmapi::logged_out(&json!({"responseContext": {"serviceTrackingParams": [{"params": [{"key": "logged_in", "value": "1"}]}]}})));
    }

    // Trimmed from real music.youtube.com responses (October 2026).
    const SEARCH_ROW: &str = r#"{"musicResponsiveListItemRenderer":{"thumbnail":{"musicThumbnailRenderer":{"thumbnail":{"thumbnails":[{"url":"https://yt3.googleusercontent.com/JzRduI","width":60,"height":60}]}}},"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Blinding Lights","navigationEndpoint":{"watchEndpoint":{"videoId":"_l3v7ZyJZUI"}}}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Emily Dawn","navigationEndpoint":{"browseEndpoint":{"browseId":"UCpTBon3nXs5Y4OuFVr2q6Ug","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}},{"text":", "},{"text":"Vive","navigationEndpoint":{"browseEndpoint":{"browseId":"UCZOyQvwe70uoAMFSoUyWJWw","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}},{"text":" & "},{"text":"Sandy Beach","navigationEndpoint":{"browseEndpoint":{"browseId":"UCgWx_rcbegYfQuvrkwqKdEw","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}},{"text":" • "},{"text":"Blinding Lights","navigationEndpoint":{"browseEndpoint":{"browseId":"MPREb_91LK9pVGLhy","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}}}}},{"text":" • "},{"text":"2:52"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"2.8K plays"}]}}}],"playlistItemData":{"videoId":"_l3v7ZyJZUI"}}}"#;
    const PLAYLIST_ROW: &str = r#"{"musicResponsiveListItemRenderer":{"thumbnail":{"musicThumbnailRenderer":{"thumbnail":{"thumbnails":[{"url":"https://yt3.googleusercontent.com/Xl4q7A","width":60,"height":60}]}}},"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Universe...","navigationEndpoint":{"watchEndpoint":{"videoId":"F9apex1lPEw","playlistId":"RDCLAK5uy_mPolD_J22gS1SKxufARWcTZd1UrAH_0ZI"}}}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"R3HAB","navigationEndpoint":{"browseEndpoint":{"browseId":"UCjpBcfMn2g8afa3XIZmS3mw","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}},{"text":" & "},{"text":"Jason Stephenson"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"259K plays"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Dream inside a dream…","navigationEndpoint":{"browseEndpoint":{"browseId":"MPREb_t6uDCi8Ljsr","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}}}}}]}}}],"fixedColumns":[{"musicResponsiveListItemFixedColumnRenderer":{"text":{"runs":[{"text":"1:52"}]}}}],"playlistItemData":{"videoId":"F9apex1lPEw"}}}"#;
    const ALBUM_ROW: &str = r#"{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Alone Again","navigationEndpoint":{"watchEndpoint":{"videoId":"JH398xAYpZA","playlistId":"OLAK5uy_l4UqNJCpAF3kNaV37LHdRc_A07MmVdiSU"}}}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"54M plays"}]}}}],"fixedColumns":[{"musicResponsiveListItemFixedColumnRenderer":{"text":{"runs":[{"text":"4:11"}]}}}],"playlistItemData":{"videoId":"JH398xAYpZA"},"index":{"runs":[{"text":"1"}]}}}"#;
    const QUICK_PICK: &str = r#"{"musicResponsiveListItemRenderer":{"thumbnail":{"musicThumbnailRenderer":{"thumbnail":{"thumbnails":[{"url":"https://yt3.googleusercontent.com/r6AM19","width":60,"height":60}]}}},"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"地味な色 - Sober Color","navigationEndpoint":{"watchEndpoint":{"videoId":"ccOWvt_7Xig","playlistId":"RDAMVMccOWvt_7Xig"}}}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"mei ehara","navigationEndpoint":{"browseEndpoint":{"browseId":"UC6E1po8d95GkLmZD2azY9Ig","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}},{"text":" • "},{"text":"37K plays"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Sway","navigationEndpoint":{"browseEndpoint":{"browseId":"MPREb_ZVsoTQ0vbS4","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}}}}}]}}}],"playlistItemData":{"videoId":"ccOWvt_7Xig"}}}"#;
    const PANEL_ITEM: &str = r#"{"playlistPanelVideoRenderer":{"title":{"runs":[{"text":"Resonance"}]},"longBylineText":{"runs":[{"text":"Home","navigationEndpoint":{"browseEndpoint":{"browseId":"UCfWnoT0YX8RfjFaXmg2Eq5g","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}},{"text":" • "},{"text":"Odyssey","navigationEndpoint":{"browseEndpoint":{"browseId":"MPREb_83fMW9gQPxu","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}}}}},{"text":" • "},{"text":"2014"}]},"thumbnail":{"thumbnails":[{"url":"https://yt3.googleusercontent.com/S6e6T4","width":60,"height":60}]},"lengthText":{"runs":[{"text":"3:33"}]},"navigationEndpoint":{"watchEndpoint":{"videoId":"aBhrEv5Z7uc","playlistId":"RDAMVMJ7p4bzqLvCw","index":3}},"videoId":"aBhrEv5Z7uc"}}"#;
    const ARTIST_ROW: &str = r#"{"musicResponsiveListItemRenderer":{"thumbnail":{"musicThumbnailRenderer":{"thumbnail":{"thumbnails":[{"url":"https://lh3.googleusercontent.com/U-SAmN","width":60,"height":60}]}}},"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"The Weeknd"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Artist"},{"text":" • "},{"text":"239M monthly audience"}]}}}],"navigationEndpoint":{"browseEndpoint":{"browseId":"UClYV6hHlupm_S_ObS1W-DYw","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}}}"#;

    fn row(s: &str) -> Value {
        serde_json::from_str::<Value>(s).unwrap()["musicResponsiveListItemRenderer"].clone()
    }

    fn names(t: &Track) -> Vec<&str> {
        t.artists.iter().map(|a| a.name.as_str()).collect()
    }

    #[test]
    fn search_row_has_artists_album_length_and_plays() {
        let t = list_item(&row(SEARCH_ROW)).unwrap();
        assert_eq!(names(&t), ["Emily Dawn", "Vive", "Sandy Beach"]);
        assert!(t.artists.iter().all(|a| a.id.is_some()));
        assert_eq!(t.album.as_ref().map(|a| a.name.as_str()), Some("Blinding Lights"));
        assert_eq!(t.duration, Some(172));
        assert_eq!(t.plays, Some(2_800));
    }

    /// The unfiltered answer leads with the spelling it went by and its Top result; the
    /// rows of every kind after them are left to the searches of each kind.
    #[test]
    fn a_search_leads_with_its_spelling_and_top_result() {
        let browse = |id: &str, page: &str| json!({"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": page}}}});
        let artist = json!({"text": "Pink Floyd", "navigationEndpoint": browse("UCfloyd", "MUSIC_PAGE_TYPE_ARTIST")});
        let answer = |card: Value| json!({"contents": {"tabbedSearchResultsRenderer": {"tabs": [{"tabRenderer": {"selected": true, "content": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": [{"showingResultsForRenderer": {"correctedQuery": {"runs": [{"text": "dark side of the "}, {"text": "moon", "italics": true}]}}}]}},
            {"musicCardShelfRenderer": card},
            {"itemSectionRenderer": {"contents": [{"musicResponsiveListItemRenderer": {}}]}},
        ]}}}}]}}});
        // An album opens.
        let lead = parse_lead(&answer(json!({
            "title": {"runs": [{"text": "The Dark Side of the Moon", "navigationEndpoint": browse("MPREb_dsotm", "MUSIC_PAGE_TYPE_ALBUM")}]},
            "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, artist, {"text": " • "}, {"text": "1973"}]},
        })));
        assert_eq!(lead.spelling, Some(Spelling::ShowingFor("dark side of the moon".into())));
        let top = lead.top.unwrap();
        assert_eq!((top.title.as_str(), top.subtitle.as_str(), &top.target, top.round), ("The Dark Side of the Moon", "Album • Pink Floyd • 1973", &Target::Album("MPREb_dsotm".into()), false));
        assert_eq!(top.links, [Link { name: "Pink Floyd".into(), id: Some("UCfloyd".into()) }]);
        // A song plays; its artists and length are in its subtitle.
        let lead = parse_lead(&answer(json!({
            "title": {"runs": [{"text": "Money", "navigationEndpoint": {"watchEndpoint": {"videoId": "vid"}}}]},
            "subtitle": {"runs": [{"text": "Song"}, {"text": " • "}, artist, {"text": " • "}, {"text": "6:23"}]},
        })));
        assert!(matches!(&lead.top.unwrap().target, Target::Song(t) if t.id == "vid" && t.duration == Some(383) && names(t) == ["Pink Floyd"] && !t.video));
        // An artist is round.
        let lead = parse_lead(&answer(json!({
            "title": {"runs": [{"text": "Pink Floyd"}]},
            "subtitle": {"runs": [{"text": "Artist"}, {"text": " • "}, {"text": "40M monthly audience"}]},
            "onTap": browse("UCfloyd", "MUSIC_PAGE_TYPE_ARTIST"),
        })));
        let top = lead.top.unwrap();
        assert!(top.round && top.target == Target::Artist("UCfloyd".into()));
        // An answer with neither says nothing.
        let none = parse_lead(&json!({"contents": {"tabbedSearchResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"contents": []}}]}}}}]}}}));
        assert!(none.top.is_none() && none.spelling.is_none());
    }

    /// The answer's rows that open a page go to their shelves in the order it ranks them:
    /// a single with the albums, and neither a listener's profile nor a song anywhere.
    #[test]
    fn a_search_answer_shelves_its_artists_albums_and_playlists() {
        let row = |title: &str, kind: &str, id: &str, page: &str| {
            let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
            json!({"itemSectionRenderer": {"contents": [{"musicResponsiveListItemRenderer": {
                "navigationEndpoint": {"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": page}}}},
                "flexColumns": [col(json!([{"text": title}])), col(json!([{"text": kind}, {"text": " • "}, {"text": "more"}]))],
            }}]}})
        };
        let song = json!({"itemSectionRenderer": {"contents": [{"musicResponsiveListItemRenderer": {"flexColumns": [], "playlistItemData": {"videoId": "vid"}}}]}});
        let lead = parse_lead(&json!({"contents": {"tabbedSearchResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
            song,
            row("GNX", "Album", "MPREb_gnx", "MUSIC_PAGE_TYPE_ALBUM"),
            row("SZA", "Artist", "UCsza", "MUSIC_PAGE_TYPE_ARTIST"),
            row("Fan", "Profile", "UCfan", "MUSIC_PAGE_TYPE_USER_CHANNEL"),
            row("luther", "Single", "MPREb_luther", "MUSIC_PAGE_TYPE_ALBUM"),
            row("Presenting", "Playlist", "VLRDCLAK", "MUSIC_PAGE_TYPE_PLAYLIST"),
            row("J. Cole", "Artist", "UCcole", "MUSIC_PAGE_TYPE_ARTIST"),
        ]}}}}]}}}));
        let titles = |cards: &[Card]| cards.iter().map(|c| c.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles(&lead.artists), ["SZA", "J. Cole"]);
        assert_eq!(titles(&lead.albums), ["GNX", "luther"]);
        assert_eq!(titles(&lead.playlists), ["Presenting"]);
        assert_eq!(lead.playlists[0].target, Target::Playlist("RDCLAK".into()));
        assert!(lead.top.is_none());
    }

    #[test]
    fn search_pages_carry_their_rows_and_the_next_token() {
        let item = || json!({"musicResponsiveListItemRenderer": row(SEARCH_ROW)});
        // Filtered searches put their rows in one shelf, with the next token on it.
        let first = json!({"contents": {"tabbedSearchResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {
            "contents": [item(), item()],
            "continuations": [{"nextContinuationData": {"continuation": "P2"}}],
        }}]}}}}]}}});
        let page = track_page(&first);
        assert_eq!(page.tracks.len(), 2);
        assert_eq!(page.continuation.as_deref(), Some("P2"));
        // The website answers with the shelf continued...
        let more = json!({"continuationContents": {"musicShelfContinuation": {
            "contents": [item()],
            "continuations": [{"nextContinuationData": {"continuation": "P3"}}],
        }}});
        let page = track_page(&more);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.continuation.as_deref(), Some("P3"));
        // ...and sometimes with items to append, the token on the last one.
        let appended = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [
            item(),
            {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "P4"}}}},
        ]}}]});
        let page = track_page(&appended);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.continuation.as_deref(), Some("P4"));
        // The last page has no token.
        let last = json!({"continuationContents": {"musicShelfContinuation": {"contents": [item()]}}});
        let page = track_page(&last);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.continuation, None);
    }

    #[test]
    fn playlist_row_keeps_unlinked_artists() {
        let t = list_item(&row(PLAYLIST_ROW)).unwrap();
        assert_eq!(names(&t), ["R3HAB", "Jason Stephenson"]);
        assert_eq!(t.artists[0].id.as_deref(), Some("UCjpBcfMn2g8afa3XIZmS3mw"));
        assert_eq!(t.artists[1].id, None);
        assert_eq!(t.album.as_ref().and_then(|a| a.id.as_deref()), Some("MPREb_t6uDCi8Ljsr"));
        assert_eq!((t.duration, t.plays), (Some(112), Some(259_000)));
    }

    #[test]
    fn album_row_has_number_and_no_artists() {
        let t = list_item(&row(ALBUM_ROW)).unwrap();
        assert_eq!((t.title.as_str(), t.track_nr, t.duration), ("Alone Again", Some(1), Some(251)));
        assert!(t.artists.is_empty());
    }

    /// A Liked Music row as YouTube Music sends it (November 2026) for a video liked on
    /// YouTube: the song it matched the video to, whose menu likes the video itself.
    fn liked_row(id: &str, liked: &str) -> Value {
        let watch = json!({"watchEndpoint": {"videoId": id, "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}});
        let unlike = json!({"menuServiceItemRenderer": {"text": {"runs": [{"text": "Remove from playlist"}]}, "serviceEndpoint": {"likeEndpoint": {"status": "INDIFFERENT", "target": {"videoId": liked}}}}});
        json!({
            "playlistItemData": {"videoId": id, "playlistSetVideoId": "56B44F6D10557CC6"},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Теплая ночь", "navigationEndpoint": watch}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Гиксекот"}]}}}
            ],
            "overlay": {"musicItemThumbnailOverlayRenderer": {"content": {"musicPlayButtonRenderer": {"playNavigationEndpoint": watch}}}},
            "menu": {"menuRenderer": {"items": [unlike]}}
        })
    }

    #[test]
    fn a_liked_video_listed_as_its_song_knows_its_video() {
        let t = list_item(&liked_row("R5Wv-eZD1l8", "u6Pr452s_2s")).unwrap();
        assert_eq!((t.id.as_str(), t.stands_for.as_deref()), ("R5Wv-eZD1l8", Some("u6Pr452s_2s")));
        // Still the song: it plays as one, with the video a switch away.
        assert!(!t.has_video());
    }

    #[test]
    fn a_liked_song_stands_for_nothing_else() {
        assert_eq!(list_item(&liked_row("R5Wv-eZD1l8", "R5Wv-eZD1l8")).unwrap().stands_for, None);
    }

    // Library › Uploads row, shaped like a real answer (November 2026): the artist and album lead
    // to the account's uploads, the artist's page type UNKNOWN and the album's ALBUM.
    const UPLOAD_ROW: &str = r#"{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"A Sky Full Of Stars","navigationEndpoint":{"watchEndpoint":{"videoId":"FDpg6FxVQZU"}}}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Coldplay","navigationEndpoint":{"browseEndpoint":{"browseId":"FEmusic_library_privately_owned_artist_detaila_po_CICr2crg7OWpchIIY29sZHBsYXk","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_UNKNOWN"}}}}}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Ghost Stories","navigationEndpoint":{"browseEndpoint":{"browseId":"FEmusic_library_privately_owned_release_detailb_po_CICr2crg7OWpchIOZ2hvc3Qgc3Rvcmllcw","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}}}}}]}}}],"fixedColumns":[{"musicResponsiveListItemFixedColumnRenderer":{"text":{"runs":[{"text":"4:28"}]}}}]}}"#;

    #[test]
    fn upload_row_links_its_artist_and_album_to_their_uploads_pages() {
        const ARTIST: &str = "FEmusic_library_privately_owned_artist_detaila_po_CICr2crg7OWpchIIY29sZHBsYXk";
        const ALBUM: &str = "FEmusic_library_privately_owned_release_detailb_po_CICr2crg7OWpchIOZ2hvc3Qgc3Rvcmllcw";
        let t = list_item(&row(UPLOAD_ROW)).unwrap();
        assert_eq!(names(&t), ["Coldplay"]);
        assert_eq!(t.artists[0].id.as_deref(), Some(ARTIST));
        assert_eq!(t.album.as_ref().map(|a| (a.name.as_str(), a.id.as_deref())), Some(("Ghost Stories", Some(ALBUM))));
        assert_eq!(t.duration, Some(268));
        // Whatever page type the run carries: none, or a plain artist's.
        let bare = UPLOAD_ROW.replace(r#","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_UNKNOWN"}}"#, "");
        assert_eq!(list_item(&row(&bare)).unwrap().artists, t.artists);
        let plain = UPLOAD_ROW.replace("MUSIC_PAGE_TYPE_UNKNOWN", "MUSIC_PAGE_TYPE_ARTIST");
        assert_eq!(list_item(&row(&plain)).unwrap().artists, t.artists);
        // Those pages open in the app; Library › Uploads' own tabs aren't one of them.
        assert!(uploaded(ARTIST) && uploaded(ALBUM));
        assert!(!uploaded("FEmusic_library_privately_owned_tracks") && !uploaded("MPREb_54uxDZG0XOp"));
    }

    #[test]
    fn an_uploaded_song_knows_what_deletes_it() {
        // Its menu's Delete, as the uploads page has it (checked against a live answer).
        let mut row: Value = serde_json::from_str(UPLOAD_ROW).unwrap();
        row["musicResponsiveListItemRenderer"]["menu"] = json!({"menuRenderer": {"items": [
            {"menuNavigationItemRenderer": {"text": {"runs": [{"text": "Go to artist"}]}}},
            {"menuNavigationItemRenderer": {"icon": {"iconType": "DELETE"}, "navigationEndpoint": {"confirmDialogEndpoint": {"content": {"confirmDialogRenderer": {
                "confirmButton": {"buttonRenderer": {"command": {"musicDeletePrivatelyOwnedEntityCommand": {"entityId": "t_po_CL-T5LKR7Zrq4QEQ2fetwwY"}}}}
            }}}}}},
        ]}});
        row["musicResponsiveListItemRenderer"]["flexColumns"][0]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"][0]["navigationEndpoint"]["watchEndpoint"]["videoId"] = json!("delete_test");
        let t = upload_row(&row["musicResponsiveListItemRenderer"]).unwrap();
        assert_eq!(t.id, "delete_test");
        assert_eq!(upload_entity("delete_test").as_deref(), Some("t_po_CL-T5LKR7Zrq4QEQ2fetwwY"));
        // Without one, nothing to delete it by.
        assert_eq!(upload_entity("not_uploaded"), None);
    }

    #[test]
    fn an_upload_is_told_by_its_links_or_the_uploads_list() {
        let t = list_item(&row(UPLOAD_ROW)).unwrap();
        assert!(is_upload(&t));
        // Its album's link alone, as one saved with only that has it.
        assert!(is_upload(&Track { artists: vec![Link { name: "Coldplay".into(), id: None }], ..t.clone() }));
        // Listed in Library › Uploads, though no link says so.
        UPLOAD_ENTITIES.lock().unwrap().insert("listed_upload".into(), "t_po_X".into());
        assert!(is_upload(&Track { id: "listed_upload".into(), ..Default::default() }));
        // A song like any other, gone or not: its links lead to YouTube Music's own pages.
        let song = Track { id: "not_an_upload".into(), artists: vec![Link { name: "Coldplay".into(), id: Some("UCDPM_n1atn2ijUwHd0NNRQw".into()) }], album: Some(Link { name: "Ghost Stories".into(), id: Some("MPREb_54uxDZG0XOp".into()) }), ..Default::default() };
        assert!(!is_upload(&song));
        assert!(!is_upload(&Track { id: "bare".into(), ..Default::default() }));
    }

    // An uploaded album's page as ytmusicapi reads one (not checked against a live answer):
    // the header albums had before 2024, then the songs in one column.
    fn upload_album_page() -> Value {
        let row: Value = serde_json::from_str(UPLOAD_ROW).unwrap();
        // A row that names its song only in its menu, and one with no song (Shuffle all).
        let menu_only = json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Midnight City"}]}}}],
            "menu": {"menuRenderer": {"items": [{"menuServiceItemRenderer": {"serviceEndpoint": {"queueAddEndpoint": {"queueTarget": {"videoId": "dX3k_QDnzHE"}}}}}]}},
        }});
        let shuffle = json!({"musicResponsiveListItemRenderer": {"flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Shuffle all"}]}}}]}});
        json!({
            "header": {"musicDetailHeaderRenderer": {
                "title": {"runs": [{"text": "Ghost Stories"}]},
                "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, {"text": "Coldplay", "navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_library_privately_owned_artist_detaila_po_CICr2crg7OWpchIIY29sZHBsYXk"}}}, {"text": " • "}, {"text": "2014"}]},
                "thumbnail": {"croppedSquareThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://lh3.googleusercontent.com/gs=w226-h226", "width": 226, "height": 226}]}}},
            }},
            "contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {
                "contents": [shuffle, row, menu_only],
                "continuations": [{"nextContinuationData": {"continuation": "more"}}],
            }}]}}}}]}},
        })
    }

    #[test]
    fn uploaded_album_page_lists_its_songs() {
        let id = "FEmusic_library_privately_owned_release_detailb_po_CICr2crg7OWpchIOZ2hvc3Qgc3Rvcmllcw";
        let (a, year, token) = parse_upload_album(&upload_album_page(), id).unwrap();
        assert_eq!(year, Some(2014));
        assert_eq!((a.title.as_str(), a.subtitle.as_str(), a.is_album, a.save_id.as_deref()), ("Ghost Stories", "Album • Coldplay • 2014", true, None));
        assert_eq!(a.artists[0].id.as_deref(), Some("FEmusic_library_privately_owned_artist_detaila_po_CICr2crg7OWpchIIY29sZHBsYXk"));
        assert_eq!(a.thumbs.len(), 1);
        assert_eq!(a.tracks.iter().map(|t| (t.id.as_str(), t.title.as_str())).collect::<Vec<_>>(), [("FDpg6FxVQZU", "A Sky Full Of Stars"), ("dX3k_QDnzHE", "Midnight City")]);
        // What a row leaves out, the header says.
        let last = &a.tracks[1];
        assert_eq!((names(last), last.album.as_ref().and_then(|l| l.id.as_deref()), last.thumbs.len()), (vec!["Coldplay"], Some(id), 1));
        assert_eq!(token.as_deref(), Some("more"));
    }

    #[test]
    fn uploaded_album_page_reads_the_newer_header_too() {
        let v = upload_album_page();
        let shelf = v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0].clone();
        let v = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "Ghost Stories"}]},
                "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, {"text": "2014"}]},
                "straplineTextOne": {"runs": [{"text": "Coldplay"}]},
            }}]}}}}],
            "secondaryContents": {"sectionListRenderer": {"contents": [shelf]}},
        }}});
        let (a, year, _) = parse_upload_album(&v, "FEmusic_library_privately_owned_release_detailb").unwrap();
        assert_eq!((a.subtitle.as_str(), year, a.tracks.len()), ("Album • Coldplay • 2014", Some(2014), 2));
    }

    #[test]
    fn uploaded_album_does_not_mistake_numeric_artist_for_year() {
        let mut old = upload_album_page();
        old["header"]["musicDetailHeaderRenderer"]["subtitle"]["runs"] = json!([
            {"text": "Album"},
            {"text": " • "},
            {"text": "1975", "navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_library_privately_owned_artist_detaila_1975"}}},
            {"text": " • "},
            {"text": "2022"}
        ]);
        let (a, year, _) = parse_upload_album(&old, "FEmusic_library_privately_owned_release_detailb_old").unwrap();
        assert_eq!(year, Some(2022));
        assert!(a.tracks.iter().all(|t| t.year == Some(2022)));

        let shelf = old["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0].clone();
        let newer = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "No Year"}]},
                "subtitle": {"runs": [{"text": "Album"}]},
                "straplineTextOne": {"runs": [{"text": "1975"}]},
            }}]}}}}],
            "secondaryContents": {"sectionListRenderer": {"contents": [shelf]}},
        }}});
        let (a, year, _) = parse_upload_album(&newer, "FEmusic_library_privately_owned_release_detailb_new").unwrap();
        assert_eq!(year, None);
        assert!(a.tracks.iter().all(|t| t.year.is_none()));
    }

    #[test]
    fn uploaded_artist_page_lists_all_your_songs_by_them() {
        let id = "FEmusic_library_privately_owned_artist_detaila_po_CICr2crg7OWpchIIY29sZHBsYXk";
        let mut v = upload_album_page();
        v["header"] = Value::Null;
        let (page, token) = parse_upload_artist(&v, id).unwrap();
        // No header: the name its songs give it.
        assert_eq!((page.id.as_str(), page.name.as_str(), page.top.len(), page.channel_id.as_deref()), (id, "Coldplay", 2, None));
        assert_eq!(token.as_deref(), Some("more"));
        v["header"] = json!({"musicHeaderRenderer": {"title": {"runs": [{"text": "Coldplay (uploads)"}]}}});
        assert_eq!(parse_upload_artist(&v, id).unwrap().0.name, "Coldplay (uploads)");
        assert!(parse_upload_artist(&json!({}), id).is_none());
    }

    // A search of your uploads and one of your library, trimmed from real answers (November
    // 2026). Only the picked tab holds results. Uploads come in one untitled shelf: your
    // uploads' artist and album (leading to pages of your own), then the songs.
    const UPLOADS_SEARCH: &str = r#"{"contents":{"tabbedSearchResultsRenderer":{"tabs":[{"tabRenderer":{"title":"YT Music","selected":false,"endpoint":{"searchEndpoint":{"params":"agIYAQ%3D%3D","query":"kaede"}}}},{"tabRenderer":{"title":"Library","selected":false,"endpoint":{"searchEndpoint":{"params":"agIYBA%3D%3D","query":"kaede"}}}},{"tabRenderer":{"title":"Uploads","selected":true,"content":{"sectionListRenderer":{"contents":[{"musicShelfRenderer":{"contents":[{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Kaede"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{}}}],"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}},"browseId":"FEmusic_library_privately_owned_artist_detaila_po_CJD2uP34k9CPgQESBWthZWRl"}}}},{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Stardust in Blue"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Album"},{"text":" • "},{"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_UNKNOWN"}},"browseId":"FEmusic_library_privately_owned_artist_detaila_po_CJD2uP34k9CPgQESBWthZWRl"}},"text":"Kaede"}]}}}],"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}},"browseId":"FEmusic_library_privately_owned_release_detailb_po_CJD2uP34k9CPgQESEHN0YXJkdXN0IGluIGJsdWUaBWthZWRlIg1odHRwIHVwbG9hZGVy"}}}},{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"navigationEndpoint":{"watchEndpoint":{"videoId":"pQlgsq6hpWE","watchEndpointMusicSupportedConfigs":{"watchEndpointMusicConfig":{"musicVideoType":"MUSIC_VIDEO_TYPE_PRIVATELY_OWNED_TRACK"}}}},"text":"さよならはハート仕掛け - Farewell Is A Heartwork"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_UNKNOWN"}},"browseId":"FEmusic_library_privately_owned_artist_detaila_po_CJD2uP34k9CPgQESBWthZWRl"}},"text":"Kaede"},{"text":" • "},{"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}},"browseId":"FEmusic_library_privately_owned_release_detailb_po_CJD2uP34k9CPgQESEHN0YXJkdXN0IGluIGJsdWUaBWthZWRlIg1odHRwIHVwbG9hZGVy"}},"text":"Stardust in Blue"}]}}}],"playlistItemData":{"videoId":"pQlgsq6hpWE"}}}]}}]}}}}]}}}"#;
    // Library results come in titled shelves; its artists lead to "MPLA" and their channel.
    const LIBRARY_SEARCH: &str = r#"{"contents":{"tabbedSearchResultsRenderer":{"tabs":[{"tabRenderer":{"title":"YT Music","selected":false,"endpoint":{"searchEndpoint":{"params":"agIYAQ%3D%3D","query":"kaede"}}}},{"tabRenderer":{"title":"Library","selected":true,"content":{"sectionListRenderer":{"contents":[{"musicShelfRenderer":{"title":{"runs":[{"text":"Artists"}]},"contents":[{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Kaede"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"3.8K subscribers"}]}}}],"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_LIBRARY_ARTIST"}},"browseId":"MPLAUCMJIUyOLyBdal5XpZW3-96w"}}}}]}},{"musicShelfRenderer":{"title":{"runs":[{"text":"Albums"}]},"contents":[{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Stardust in Blue"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Album"},{"text":" • "},{"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}},"browseId":"UCMJIUyOLyBdal5XpZW3-96w"}},"text":"Kaede"},{"text":" & "},{"text":"Lamp"},{"text":" • "},{"text":"2020"}]}}}],"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}},"browseId":"MPREb_54uxDZG0XOp"}}}}]}},{"musicShelfRenderer":{"title":{"runs":[{"text":"Songs"}]},"contents":[{"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"navigationEndpoint":{"watchEndpoint":{"videoId":"G0BLtNsvMP8","watchEndpointMusicSupportedConfigs":{"watchEndpointMusicConfig":{"musicVideoType":"MUSIC_VIDEO_TYPE_ATV"}}}},"text":"When We Were Young"}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}},"browseId":"UCMJIUyOLyBdal5XpZW3-96w"}},"text":"Kaede"},{"text":" & "},{"text":"Lamp"},{"text":" • "},{"navigationEndpoint":{"browseEndpoint":{"browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}},"browseId":"MPREb_54uxDZG0XOp"}},"text":"Stardust in Blue"}]}}}],"playlistItemData":{"videoId":"G0BLtNsvMP8"}}}]}}]}}}},{"tabRenderer":{"title":"Uploads","selected":false,"endpoint":{"searchEndpoint":{"params":"agIYAw%3D%3D","query":"kaede"}}}}]}}}"#;

    #[test]
    fn uploads_search_finds_your_songs_albums_and_artists() {
        let r = parse_scoped(&serde_json::from_str(UPLOADS_SEARCH).unwrap());
        let cards: Vec<_> = r.cards.iter().map(|c| (c.title.as_str(), c.subtitle.as_str(), &c.target, c.round)).collect();
        assert_eq!(
            cards,
            [
                ("Kaede", "Artist", &Target::Artist("FEmusic_library_privately_owned_artist_detaila_po_CJD2uP34k9CPgQESBWthZWRl".into()), true),
                (
                    "Stardust in Blue",
                    "Album • Kaede",
                    &Target::Album("FEmusic_library_privately_owned_release_detailb_po_CJD2uP34k9CPgQESEHN0YXJkdXN0IGluIGJsdWUaBWthZWRlIg1odHRwIHVwbG9hZGVy".into()),
                    false
                ),
            ]
        );
        // The album's artist leads to their uploads page, whatever its page type.
        assert_eq!(r.cards[1].links, [Link { name: "Kaede".into(), id: Some("FEmusic_library_privately_owned_artist_detaila_po_CJD2uP34k9CPgQESBWthZWRl".into()) }]);
        // Library › Uploads' own tabs aren't pages to open.
        assert_eq!(target(&json!({"browseEndpoint": {"browseId": "FEmusic_library_privately_owned_releases"}})), None);
        assert_eq!(r.tracks.len(), 1);
        let t = &r.tracks[0];
        assert_eq!((t.id.as_str(), t.title.as_str()), ("pQlgsq6hpWE", "さよならはハート仕掛け - Farewell Is A Heartwork"));
        assert_eq!(names(t), ["Kaede"]);
        assert_eq!(t.artists[0].id.as_deref(), Some("FEmusic_library_privately_owned_artist_detaila_po_CJD2uP34k9CPgQESBWthZWRl"));
        let album = "FEmusic_library_privately_owned_release_detailb_po_CJD2uP34k9CPgQESEHN0YXJkdXN0IGluIGJsdWUaBWthZWRlIg1odHRwIHVwbG9hZGVy";
        assert_eq!(t.album.as_ref().map(|a| (a.name.as_str(), a.id.as_deref())), Some(("Stardust in Blue", Some(album))));
        assert!(!t.video);
    }

    #[test]
    fn library_search_opens_its_artists_and_albums() {
        let r = parse_scoped(&serde_json::from_str(LIBRARY_SEARCH).unwrap());
        let cards: Vec<_> = r.cards.iter().map(|c| (c.title.as_str(), c.subtitle.as_str(), &c.target)).collect();
        assert_eq!(
            cards,
            [
                ("Kaede", "3.8K subscribers", &Target::Artist("UCMJIUyOLyBdal5XpZW3-96w".into())),
                ("Stardust in Blue", "Album • Kaede & Lamp • 2020", &Target::Album("MPREb_54uxDZG0XOp".into())),
            ]
        );
        assert_eq!(r.tracks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["When We Were Young"]);
        assert_eq!(r.tracks[0].album.as_ref().and_then(|a| a.id.as_deref()), Some("MPREb_54uxDZG0XOp"));
    }

    #[test]
    fn a_search_without_a_picked_tab_finds_nothing() {
        let v = json!({"contents": {"tabbedSearchResultsRenderer": {"tabs": [{"tabRenderer": {"title": "Library"}}]}}});
        let r = parse_scoped(&v);
        assert!(r.tracks.is_empty() && r.cards.is_empty());
    }

    #[test]
    fn quick_pick_artist_is_not_its_play_count() {
        let t = list_item(&row(QUICK_PICK)).unwrap();
        assert_eq!(names(&t), ["mei ehara"]);
        assert_eq!(t.plays, Some(37_000));
        assert_eq!(t.album.as_ref().map(|a| a.name.as_str()), Some("Sway"));
    }

    #[test]
    fn a_radios_chips_each_name_their_mix() {
        let chip = |title: &str, selected: bool, command: Value| json!({"chipCloudChipRenderer": {"text": {"runs": [{"text": title}]}, "isSelected": selected, "navigationEndpoint": command}});
        let plays = |mix: &str| json!({"queueUpdateCommand": {"fetchContentsCommand": {"watchEndpoint": {"playlistId": mix, "params": "ggU4"}}}});
        let queue = json!({"subHeaderChipCloud": {"chipCloudRenderer": {"chips": [
            chip("All", true, plays("RDAMVMdQw4w9WgXcQ")),
            chip("Discover", false, plays("RDATiXvdQw4w9WgXcQ")),
            chip("Not a mix", false, json!({"browseEndpoint": {"browseId": "FEmusic_home"}})),
        ]}}});
        let chips = radio_chips(&queue);
        let shown: Vec<_> = chips.iter().map(|c| (c.title.as_str(), c.mix.as_str(), c.selected)).collect();
        assert_eq!(shown, [("All", "RDAMVMdQw4w9WgXcQ", true), ("Discover", "RDATiXvdQw4w9WgXcQ", false)]);
        assert!(radio_chips(&json!({"content": {}})).is_empty());
    }

    #[test]
    fn radio_item() {
        let v: Value = serde_json::from_str(PANEL_ITEM).unwrap();
        let t = panel_item(&v["playlistPanelVideoRenderer"]).unwrap();
        assert!(!t.id.is_empty() && !t.title.is_empty());
        assert!(!t.artists.is_empty() && t.album.is_some() && t.duration.is_some());
        assert_eq!(t.year, Some(2014));
    }

    #[test]
    fn byline_year_handles_linked_titles_and_suffixes() {
        let byline = |runs: Value| json!({ "runs": runs });
        let linked_album = |name: &str| json!({
            "text": name,
            "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREb_test", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}}}
        });
        assert_eq!(
            byline_year(&byline(json!([{"text": "MIN"}, {"text": " • "}, linked_album("50/50"), {"text": " • "}, {"text": "2022"}]))),
            Some(2022)
        );
        assert_eq!(
            byline_year(&byline(json!([{"text": "Taylor Swift"}, {"text": " • "}, linked_album("1989")]))),
            None
        );
        assert_eq!(
            byline_year(&byline(json!([{"text": "Taylor Swift"}, {"text": " • "}, linked_album("1989"), {"text": " • "}, {"text": "2014"}]))),
            Some(2014)
        );
        assert_eq!(byline_year(&byline(json!([{"text": "1975"}]))), None);
        assert_eq!(byline_year(&byline(json!([{"text": "Artist"}, {"text": " • "}, {"text": "2022"}]))), Some(2022));
        assert_eq!(byline_year(&byline(json!([{"text": "Artist"}, {"text": " • "}, {"text": "Album"}, {"text": " • "}, {"text": "2022年"}]))), Some(2022));
        assert_eq!(byline_year(&byline(json!([{"text": "Artist"}, {"text": " • "}, {"text": "Album"}, {"text": " • "}, {"text": "2022년"}]))), Some(2022));
    }

    #[test]
    fn album_page_sets_year_on_tracks() {
        let v = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "50/50"}]},
                "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, {"text": "2022"}]},
                "straplineTextOne": {"runs": [{"text": "MIN", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCmin"}}}]}
            }}]}}}}],
            "secondaryContents": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"contents": [
                {"musicResponsiveListItemRenderer": {"flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Anh Qua Đây Đi", "navigationEndpoint": {"watchEndpoint": {"videoId": "Ro6L28szwWY"}}}]}}}], "playlistItemData": {"videoId": "Ro6L28szwWY"}}}
            ]}}]}}
        }}});
        let (album, _) = parse_album(&v, "MPREb_5050").unwrap();
        assert_eq!(album.tracks.len(), 1);
        assert_eq!(album.tracks[0].year, Some(2022));
    }

    #[test]
    fn artist_search_row_becomes_a_round_card() {
        let c = list_card(&row(ARTIST_ROW)).unwrap();
        assert_eq!(c.target, Target::Artist("UClYV6hHlupm_S_ObS1W-DYw".into()));
        assert_eq!((c.title.as_str(), c.subtitle.as_str(), c.round), ("The Weeknd", "239M monthly audience", true));
    }

    #[test]
    fn album_header() {
        let v = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "After Hours"}]},
                "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, {"text": "2020"}]},
                "straplineTextOne": {"runs": [{"text": "The Weeknd", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCw"}}}]},
                "buttons": [{"musicPlayButtonRenderer": {"playNavigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "OLAK5uy_x"}}}},
                    {"menuRenderer": {"items": [{"menuNavigationItemRenderer": {"navigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "RDAMPLOLAK5uy_x"}}}}]}}]
            }}]}}}}],
            "secondaryContents": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"contents": [serde_json::from_str::<Value>(ALBUM_ROW).unwrap()]}}]}}
        }}});
        let (a, videos) = parse_album(&v, "MPREb_x").unwrap();
        assert!(videos.is_empty());
        assert_eq!(a.subtitle, "Album • The Weeknd • 2020");
        assert_eq!(a.save_id.as_deref(), Some("OLAK5uy_x"));
        assert_eq!(a.mix.as_deref(), Some("RDAMPLOLAK5uy_x"));
        // The page keeps its playlist for Copy link's plain link.
        assert_eq!(album_playlist_id("MPREb_x").as_deref(), Some("OLAK5uy_x"));
        let t = &a.tracks[0];
        assert_eq!(t.artists[0].name, "The Weeknd");
        assert_eq!(t.album.as_ref().and_then(|l| l.id.as_deref()), Some("MPREb_x"));
    }

    #[test]
    fn album_card_menu_names_its_youtube_playlist() {
        let card = json!({"musicTwoRowItemRenderer": {
            "title": {"runs": [{"text": "Even In Arcadia"}]},
            "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREbMENU",
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}
            }},
            "menu": {"menuRenderer": {"items": [
                {"menuNavigationItemRenderer": {"navigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "RDAMPLOLAK5uy_mix"}}}},
                {"menuNavigationItemRenderer": {"navigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "OLAK5uy_album"}}}}
            ]}}
        }});
        assert_eq!(two_row(&card["musicTwoRowItemRenderer"]).unwrap().target, Target::Album("MPREbMENU".into()));
        assert_eq!(album_playlist_id("MPREbMENU").as_deref(), Some("OLAK5uy_album"));
    }

    /// An album row as the web album page lists it (trimmed); `kind` is its musicVideoType.
    fn album_row(id: &str, title: &str, kind: &str) -> Value {
        let watch = json!({"watchEndpoint": {"videoId": id, "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": kind}}}});
        json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": title, "navigationEndpoint": watch}]}}}],
            "playlistItemData": {"videoId": id},
        }})
    }

    /// An album page (trimmed) with these rows (id, title, musicVideoType).
    fn album_page(rows: &[(&str, &str, &str)]) -> Value {
        let rows: Vec<Value> = rows.iter().map(|(id, title, kind)| album_row(id, title, kind)).collect();
        json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "Whenever You Need Somebody"}]},
                "buttons": [{"musicPlayButtonRenderer": {"playNavigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "OLAK5uy_x"}}}}]
            }}]}}}}],
            "secondaryContents": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"contents": rows}}]}}
        }}})
    }

    fn album_version_shelf(title: &str, size: &str, albums: &[(&str, &str)]) -> Value {
        let cards = albums.iter().map(|(id, name)| json!({
            "musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": name}]},
                "subtitle": {"runs": [{"text": "Album"}]},
                "navigationEndpoint": {"browseEndpoint": {
                    "browseId": id,
                    "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}
                }}
            }
        })).collect::<Vec<_>>();
        json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": title}]}}},
            "contents": cards,
            "itemSize": size
        }})
    }

    fn add_album_shelf(page: &mut Value, shelf: Value) {
        page["contents"]["twoColumnBrowseResultsRenderer"]["secondaryContents"]
            ["sectionListRenderer"]["contents"].as_array_mut().unwrap().push(shelf);
    }

    #[test]
    fn album_other_versions_are_not_recommendations() {
        let mut page = album_page(&[("song", "Track", "MUSIC_VIDEO_TYPE_ATV")]);
        add_album_shelf(&mut page, album_version_shelf("Releases for you", "COLLECTION_STYLE_ITEM_SIZE_SMALL", &[("MPREb_recommended", "Unrelated")]));
        add_album_shelf(&mut page, album_version_shelf("Other versions", "COLLECTION_STYLE_ITEM_SIZE_MEDIUM", &[
            ("MPREb_deluxe", "Deluxe"),
            ("MPREb_clean", "Clean"),
        ]));
        let (album, _) = parse_album(&page, "MPREb_current").unwrap();
        assert_eq!(album.tracks.len(), 1);
        assert_eq!(album.other_versions.iter().map(|c| &c.target).collect::<Vec<_>>(),
            vec![&Target::Album("MPREb_deluxe".into()), &Target::Album("MPREb_clean".into())]);
    }

    #[test]
    fn album_other_versions_absent_when_only_recommendations() {
        let mut page = album_page(&[("song", "Track", "MUSIC_VIDEO_TYPE_ATV")]);
        add_album_shelf(&mut page, album_version_shelf("Releases for you", "COLLECTION_STYLE_ITEM_SIZE_SMALL", &[("MPREb_recommended", "Unrelated")]));
        assert!(parse_album(&page, "MPREb_current").unwrap().0.other_versions.is_empty());
    }

    #[test]
    fn album_other_versions_with_localized_title() {
        let mut page = album_page(&[("song", "Track", "MUSIC_VIDEO_TYPE_ATV")]);
        add_album_shelf(&mut page, album_version_shelf("Sorties pour vous", "COLLECTION_STYLE_ITEM_SIZE_SMALL", &[("MPREb_recommended", "Unrelated")]));
        add_album_shelf(&mut page, album_version_shelf("Autres versions", "COLLECTION_STYLE_ITEM_SIZE_MEDIUM", &[("MPREb_deluxe", "Édition deluxe")]));
        let (album, _) = parse_album(&page, "MPREb_current").unwrap();
        assert_eq!(album.other_versions.len(), 1);
        assert_eq!(album.other_versions[0].target, Target::Album("MPREb_deluxe".into()));
        assert_eq!(album.other_versions[0].title, "Édition deluxe");
    }

    #[test]
    fn album_track_keeps_each_artist_profile() {
        let mut page = album_page(&[("song", "Collaboration", "MUSIC_VIDEO_TYPE_ATV")]);
        let track = &mut page["contents"]["twoColumnBrowseResultsRenderer"]["secondaryContents"]
            ["sectionListRenderer"]["contents"][0]["musicShelfRenderer"]["contents"][0]
            ["musicResponsiveListItemRenderer"];
        let column = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let artist = |name: &str, id: &str| json!({
            "text": name,
            "navigationEndpoint": {"browseEndpoint": {
                "browseId": id,
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}
            }}
        });
        let columns = track["flexColumns"].as_array_mut().unwrap();
        columns.push(column(json!([artist("Lead", "UC_lead"), {"text": " & "}, {"text": "Guest"}])));
        columns.push(column(json!([artist("Guest", "UC_guest")])));

        let (album, _) = parse_album(&page, "MPREb_test").unwrap();
        let profiles: Vec<_> = album.tracks[0].artists.iter()
            .map(|artist| (artist.name.as_str(), artist.id.as_deref()))
            .collect();
        assert_eq!(profiles, [("Lead", Some("UC_lead")), ("Guest", Some("UC_guest"))]);
    }

    #[test]
    fn italian_album_credit_accepts_an_unlinked_guest_after_e() {
        let mut item = album_row("song", "Collaboration", "MUSIC_VIDEO_TYPE_ATV");
        let row = &mut item["musicResponsiveListItemRenderer"];
        row["flexColumns"].as_array_mut().unwrap().push(json!({
            "musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [
                {"text": "Lead", "navigationEndpoint": {"browseEndpoint": {
                    "browseId": "UC_lead", "browseEndpointContextSupportedConfigs": {
                        "browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}
                    }
                }}},
                {"text": " e "},
                {"text": "Guest"}
            ]}}
        }));
        let mut track = list_item(row).unwrap();
        assert_eq!(track.artist_line(), "Lead, Guest");
        assert_eq!(track.artists[1].id, None);
        let profile = |name: &str, id: &str| Link { name: name.into(), id: Some(id.into()) };
        fill_artist_profiles(&mut track.artists, &[profile("Guest", "UC_a"), profile("Guest", "UC_b")]);
        assert_eq!(track.artists[1].id, None);
        fill_artist_profiles(&mut track.artists, &[profile("LEAD", "UC_other"), profile("GUEST", "UC_guest")]);
        assert_eq!(track.artists[0].id.as_deref(), Some("UC_lead"));
        assert_eq!(track.artists[1].id.as_deref(), Some("UC_guest"));
        assert_eq!(track.artist_line(), "Lead, Guest");
    }

    #[tokio::test]
    #[ignore = "queries public YouTube Music metadata"]
    async fn italian_album_artist_links_live() {
        let api = Api::new(&std::env::temp_dir().join("ytm-rs-italian-album-test"));
        api.set_locale(crate::locale::Locale { hl: "it", gl: "IT" });
        let album = album(&api, "MPREb_S3QMLFaNCP5").await.unwrap();
        // Each song links the album's own artist; a guest after "e" is named, not dropped
        // (it's only linked where the album sends a link for it).
        for (title, guest) in [("Purosangue", None), ("Ti ricordi", Some("Ghali")), ("Victory Lap", Some("Geolier"))] {
            let track = album.tracks.iter().find(|track| track.title == title).unwrap();
            assert!(!track.artists.iter().any(|entry| entry.name == "e"), "{title}: {:?}", track.artists);
            assert!(track.artists.iter().any(|entry| entry.name == "Sfera Ebbasta" && entry.id.as_deref() == Some("UC7-K3cpctiu-1pUllHQqkvg")),
                "{title}: {:?}", track.artists);
            if let Some(guest) = guest {
                assert!(track.artists.iter().any(|entry| entry.name == guest), "{title}: {:?}", track.artists);
            }
        }
    }

    /// The Android VR client's album queue (trimmed from a real answer, November 2026).
    fn vr_album(title: &str, songs: &[(&str, &str, &str)]) -> Value {
        let contents: Vec<Value> = songs
            .iter()
            .map(|(id, t, len)| json!({"playlistPanelVideoRenderer": {"videoId": id, "title": {"runs": [{"text": t}]}, "lengthText": {"runs": [{"text": len}]}}}))
            .collect();
        json!({"contents": {"singleColumnWatchNextResults": {"playlist": {"playlist": {"title": title, "contents": contents}}}}})
    }

    #[tokio::test]
    #[ignore = "queries public YouTube Music metadata"]
    async fn off_season_artist_links_live() {
        let api = Api::new(&std::env::temp_dir().join("ytm-rs-off-season-album-test"));
        api.set_locale(crate::locale::Locale { hl: "it", gl: "IT" });
        let album = album(&api, "MPREb_Bz9AW81qtsl").await.unwrap();
        let solo = album.tracks.iter().find(|track| track.title == "a m a r i").unwrap();
        assert_eq!(solo.artist_line(), "J. Cole");

        let (row, track) = album.tracks.iter().enumerate().find(|(_, track)| track.title == "m y . l i f e").unwrap();
        let guest = track.artists.iter().find(|artist| artist.name == "21 Savage").unwrap();
        let profile = "UCoC_a7lWbj2v7rt4ujp4n2A";
        assert!(guest.id.as_deref().is_none_or(|id| id == profile), "{guest:?}");
        let video_id = album.artist_credit_video(row, &track.id);
        let resolved = song_artist(&api, video_id, &guest.name, false).await.unwrap();
        assert_eq!(resolved.as_deref(), Some(profile));
        assert_eq!(artist(&api, profile, false).await.unwrap().name, "21 Savage");
    }

    const RICK_ROWS: [(&str, &str, &str); 3] = [
        ("dQw4w9WgXcQ", "Never Gonna Give You Up", "MUSIC_VIDEO_TYPE_OMV"),
        ("BeyEGebJ1l4", "Whenever You Need Somebody", "MUSIC_VIDEO_TYPE_OMV"),
        ("d0t04zd918U", "The Love Has Gone", "MUSIC_VIDEO_TYPE_ATV"),
    ];
    const RICK_SONGS: [(&str, &str, &str); 3] = [("lYBUbBu4W08", "Never Gonna Give You Up", "3:34"), ("raBobo3GZYA", "Whenever You Need Somebody", "3:54"), ("d0t04zd918U", "The Love Has Gone", "4:21")];

    /// The album's track ids after swapping in `vr`'s songs, the way `album` does.
    fn swapped(rows: &[(&str, &str, &str)], vr: &Value) -> Vec<String> {
        let (mut a, videos) = parse_album(&album_page(rows), "MPREb_x").unwrap();
        if let Some(songs) = album_songs(vr).filter(|s| s.len() == a.tracks.len()) {
            swap_songs(&mut a, &videos, &songs, None);
        }
        a.tracks.into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn album_music_videos_become_the_albums_songs() {
        let (mut a, videos) = parse_album(&album_page(&RICK_ROWS), "MPREb_x").unwrap();
        assert_eq!(videos, [0, 1]);
        let songs = album_songs(&vr_album("Album - Whenever You Need Somebody", &RICK_SONGS)).unwrap();
        assert_eq!(swap_songs(&mut a, &videos, &songs, None), 2);
        assert_eq!(a.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["lYBUbBu4W08", "raBobo3GZYA", "d0t04zd918U"]);
        // The song's own length; the album's title.
        assert_eq!((a.tracks[1].title.as_str(), a.tracks[1].duration), ("Whenever You Need Somebody", Some(234)));
    }

    /// Two rows that play one song each link their credits through their own music video.
    #[test]
    fn album_rows_playing_one_song_keep_their_own_credit_videos() {
        let rows = [("vidAAAAAAAA", "Song", "MUSIC_VIDEO_TYPE_OMV"), ("vidBBBBBBBB", "Song", "MUSIC_VIDEO_TYPE_OMV"), ("d0t04zd918U", "Other", "MUSIC_VIDEO_TYPE_ATV")];
        let (mut a, videos) = parse_album(&album_page(&rows), "MPREb_x").unwrap();
        let songs = album_songs(&vr_album("Album - X", &[("songAAAAAAA", "Song", "3:00"), ("songAAAAAAA", "Song", "3:00"), ("d0t04zd918U", "Other", "4:21")])).unwrap();
        assert_eq!(swap_songs(&mut a, &videos, &songs, None), 2);
        assert_eq!((a.tracks[0].id.as_str(), a.tracks[1].id.as_str()), ("songAAAAAAA", "songAAAAAAA"));
        assert_eq!(a.artist_credit_video(0, "songAAAAAAA"), "vidAAAAAAAA");
        assert_eq!(a.artist_credit_video(1, "songAAAAAAA"), "vidBBBBBBBB");
        // Not swapped, or past the rows: the song's own.
        assert_eq!(a.artist_credit_video(2, "d0t04zd918U"), "d0t04zd918U");
        assert_eq!(a.artist_credit_video(9, "songAAAAAAA"), "songAAAAAAA");
    }

    /// A credit takes a profile only when every credit of its name (case and spacing
    /// aside) links that one: not on conflicting profiles, nor beside an unlinked namesake.
    #[test]
    fn a_credit_links_only_a_profile_its_namesakes_agree_on() {
        let linked = |name: &str, id: &str| Link { name: name.into(), id: Some(id.into()) };
        let named = |name: &str| Link { name: name.into(), id: None };
        assert_eq!(artist_profile("Guest", &[linked("Guest", "UC_a"), linked("Lead", "UC_l")]), Some("UC_a"));
        assert_eq!(artist_profile("  guest ", &[linked("GUEST", "UC_a")]), Some("UC_a"));
        assert_eq!(artist_profile("Lil  Baby", &[linked("lil baby", "UC_lb")]), Some("UC_lb"));
        assert_eq!(artist_profile("Guest", &[linked("Guest", "UC_a"), linked("guest", "UC_b")]), None, "conflicting profiles");
        assert_eq!(artist_profile("Guest", &[linked("Guest", "UC_a"), named("GUEST")]), None, "an unlinked namesake");
        assert_eq!(artist_profile("Guest", &[named("Guest")]), None, "unresolved");
        assert_eq!(artist_profile("Morray", &[linked("Guest", "UC_a")]), None, "not credited");
        // A row crediting a name both with and without a profile leaves the unlinked one be.
        let mut row = vec![linked("Nova", "UC_a"), named("nova")];
        fill_artist_profiles(&mut row, &[linked("Nova", "UC_a")]);
        assert_eq!(row[1].id, None);
    }

    /// A clicked credit resolves through the song's own byline, unlinked names included.
    #[test]
    fn a_songs_byline_resolves_a_credit_only_when_unambiguous() {
        let artist = |name: &str, id: &str| json!({"text": name, "navigationEndpoint": {"browseEndpoint": {
            "browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}});
        let album = json!({"text": "The Off-Season", "navigationEndpoint": {"browseEndpoint": {
            "browseId": "MPREb_x", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}}}});
        let next = |runs: Value| json!({"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": [
            {"tabRenderer": {"content": {"musicQueueRenderer": {"content": {"playlistPanelRenderer": {"contents": [
                {"playlistPanelVideoRenderer": {"videoId": "vid", "title": {"runs": [{"text": "my.life"}]}, "longBylineText": {"runs": runs}}}
            ]}}}}}}
        ]}}}}});
        let clear = next(json!([artist("J. Cole", "UC_cole"), {"text": ", "}, artist("21 Savage", "UC_21"), {"text": " & "}, {"text": "Morray"}, {"text": " • "}, album, {"text": " • "}, {"text": "2021"}]));
        assert_eq!(song_artist_in(&clear, "vid", "21  savage").as_deref(), Some("UC_21"));
        assert_eq!(song_artist_in(&clear, "vid", "Morray"), None, "named, but linked nowhere");
        assert_eq!(song_artist_in(&clear, "vid", "The Off-Season"), None, "the album isn't a credit");
        assert_eq!(song_artist_in(&clear, "other", "21 Savage"), None, "another song");
        let twice = next(json!([artist("21 Savage", "UC_21"), {"text": " & "}, {"text": "21 Savage"}, {"text": " • "}, album]));
        assert_eq!(song_artist_in(&twice, "vid", "21 Savage"), None, "linked and unlinked namesakes");
    }

    #[test]
    fn album_in_another_language_is_matched_by_its_english_titles() {
        let rows = [("34Na4j8AVgA", "スターボーイ（feat. ダフト・パンク）", "MUSIC_VIDEO_TYPE_OMV"), ("diW6jXhLE0E", "パーティー・モンスター", "MUSIC_VIDEO_TYPE_OMV")];
        let songs = album_songs(&vr_album("Album - Starboy", &[("aaaaaaaaaaa", "Starboy", "3:50"), ("bbbbbbbbbbb", "Party Monster", "4:09")])).unwrap();
        let (mut a, videos) = parse_album(&album_page(&rows), "MPREb_x").unwrap();
        assert_eq!(swap_songs(&mut a, &videos, &songs, None), 0);
        let english = ["Starboy (feat. Daft Punk)".to_owned(), "Party Monster".to_owned()];
        assert_eq!(swap_songs(&mut a, &videos, &songs, Some(&english)), 2);
        // The page's own titles stay.
        assert_eq!((a.tracks[0].id.as_str(), a.tracks[0].title.as_str()), ("aaaaaaaaaaa", "スターボーイ（feat. ダフト・パンク）"));
    }

    #[test]
    fn album_songs_change_nothing_unless_they_line_up() {
        let vr = vr_album("Album - Whenever You Need Somebody", &RICK_SONGS);
        let listed = ["dQw4w9WgXcQ", "BeyEGebJ1l4", "d0t04zd918U"];
        // A row the page leaves out (or one more song) would shift every pair after it.
        assert_eq!(swapped(&RICK_ROWS[..2], &vr), listed[..2]);
        // A title that doesn't match keeps its music video; the others still change.
        let mut renamed = RICK_ROWS;
        renamed[1].1 = "Whenever You Need Somebody (Radio Edit)";
        assert_eq!(swapped(&renamed, &vr), ["lYBUbBu4W08", "BeyEGebJ1l4", "d0t04zd918U"]);
        // A song row stays as listed even when the song list says otherwise.
        let mut other = RICK_SONGS;
        other[2].0 = "elsewhere";
        assert_eq!(swapped(&RICK_ROWS, &vr_album("Album - Whenever You Need Somebody", &other))[2], "d0t04zd918U");
        // The same id opens the artist's Top Songs, which is no album.
        let top = vr_album("Song - Rick Astley", &RICK_SONGS);
        assert_eq!(album_songs(&top), None);
        assert_eq!(swapped(&RICK_ROWS, &top), listed);
        // An entry that doesn't read makes the positions unreliable.
        let mut broken = vr.clone();
        broken["contents"]["singleColumnWatchNextResults"]["playlist"]["playlist"]["contents"][1] = json!({"automixPreviewVideoRenderer": {}});
        assert_eq!(album_songs(&broken), None);
    }

    #[test]
    fn titles_match_but_for_case_and_punctuation() {
        assert!(same_title("The Less I Know The Better", "The Less I Know the Better"));
        assert!(same_title("Don't Say Goodbye", "dont say goodbye"));
        assert!(same_title("Für Elise", "für  elise"));
        assert!(same_title("Levitating (feat. DaBaby)", "Levitating"));
        assert!(same_title("Stan [Featuring Dido]", "stan"));
        assert!(same_title("LOYALTY. (ft. Rihanna)", "LOYALTY."));
        assert!(!same_title("Levitating (Remix)", "Levitating"));
        assert!(!same_title("Mitwa", "Tere Mere Honthon Pe - Mitwa"));
        assert!(!same_title("", ""));
    }

    #[test]
    fn a_guest_credited_in_another_language_is_harmless() {
        assert!(qualifiers_agree("Wake Me Up (avec Justice)", "Wake Me Up"));
        assert!(qualifiers_agree("Tití Me Preguntó (con Bad Bunny)", "Tití Me Preguntó"));
        assert!(!qualifiers_agree("Wake Me Up (Remix)", "Wake Me Up"));
        assert!(!qualifiers_agree("Song (Part 2)", "Song") && !qualifiers_agree("Song (Part 1)", "Song (Part 2)"));
    }

    /// Looks up the plays of a real song an album page lists without them. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::song_plays_live --exact --nocapture`
    #[tokio::test]
    #[ignore]
    async fn song_plays_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-song-plays-test"));
        let artist = |name: &str| vec![Link { name: name.into(), id: None }];
        let song = |id: &str, title: &str, by: &str| Track { id: id.into(), title: title.into(), artists: artist(by), ..Default::default() };
        for t in [song("L3XPdkm2F9Q", "独り言 - Hitori Goto", "Asagaya Romantics")] {
            let plays = song_plays(&api, &t).await.unwrap();
            println!("{} {}: {plays:?}", t.id, t.title);
            assert!(plays.is_some_and(|n| n > 0), "{} should have plays", t.title);
        }
    }

    /// What a song's id, an artist's handle and an album's list stand for, signed out. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::links_live --exact`
    #[tokio::test]
    #[ignore]
    async fn links_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-links-test"));
        assert_eq!(super::song(&api, "lYBUbBu4W08", false).await.unwrap().unwrap().title, "Never Gonna Give You Up");
        assert_eq!(super::song(&api, "zzzzzzzzzzz", false).await.unwrap(), None);
        assert_eq!(resolve(&api, "https://music.youtube.com/@RickAstleyYT").await.unwrap(), Some(Target::Artist("UCuAXFkgsw1L7xaCfnd5JJOw".into())));
        let album = "https://music.youtube.com/playlist?list=OLAK5uy_nmDUsWOMoEcz0SsVqUwir0oxu-k1oUyXE";
        assert_eq!(resolve(&api, album).await.unwrap(), Some(Target::Album("MPREb_dcYZhAh5urI".into())));
        assert_eq!(resolve(&api, "https://music.youtube.com/@doesnotexist123456789xyz").await.unwrap(), None);
    }

    /// A song's Lyrics tab, signed out. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::lyrics_live --exact`
    #[tokio::test]
    #[ignore]
    async fn lyrics_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-lyrics-test"));
        let (got, answered) = lyrics(&api, "BSTsnWoslP4", 355_000).await.unwrap();
        assert!(answered);
        let first = |l: &crate::lyrics::Lyrics| l.lines.iter().find(|l| !l.instrumental).map(|l| l.text.clone()).unwrap_or_default();
        assert_eq!(got.iter().map(|l| l.provider).collect::<Vec<_>>(), [Provider::YoutubeSynced, Provider::YoutubePlain]);
        assert!(got.iter().all(|l| first(l).starts_with("Is this the real life?")), "{got:?}");
    }

    /// A Lyrics tab request that failed leaves what the other one found, and says one
    /// didn't answer, so the song is looked up again rather than kept without it.
    #[test]
    fn a_failed_lyrics_request_leaves_the_other_ones_lyrics() {
        let page = || json!({"contents": {"sectionListRenderer": {"contents": [{"musicDescriptionShelfRenderer": {"description": {"runs": [{"text": "One\nTwo"}]}}}]}}});
        let line = json!([{"lyricLine": "One", "cueRange": {"startTimeMilliseconds": "1000", "endTimeMilliseconds": "2000"}}]);
        let timed = || json!({"contents": {"elementRenderer": {"newElement": {"type": {"componentType": {"model": {"timedLyricsModel": {"lyricsData": {"timedLyricsData": line}}}}}}}}});
        let failed = || Err(anyhow::anyhow!("timed out"));
        let found = |page, timed| {
            let (got, answered) = tab_lyrics(page, timed, 3000);
            (got.iter().map(|l| l.provider).collect::<Vec<_>>(), answered)
        };
        assert_eq!(found(Ok(page()), Ok(timed())), (vec![Provider::YoutubeSynced, Provider::YoutubePlain], true));
        assert_eq!(found(Ok(page()), failed()), (vec![Provider::YoutubePlain], false));
        assert_eq!(found(failed(), Ok(timed())), (vec![Provider::YoutubeSynced], false));
        assert_eq!(found(Ok(page()), Ok(Value::Null)), (vec![Provider::YoutubePlain], true));
    }

    /// Asks the Android VR client for a real album (no sign-in). Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::album_songs_live --exact`
    #[tokio::test]
    #[ignore]
    async fn album_songs_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-album-songs-test"));
        let a = album(&api, "MPREb_dcYZhAh5urI").await.unwrap();
        println!("{:?}", a.tracks.iter().map(|t| (&t.id, &t.title, t.duration)).collect::<Vec<_>>());
        assert_eq!(a.tracks[0].id, "lYBUbBu4W08", "Never Gonna Give You Up should be the song, not the music video");
    }

    #[test]
    fn playlist_header_owner_count_and_next_page() {
        let v = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "Official Videos"}]},
                "secondSubtitle": {"runs": [{"text": "22M views"}, {"text": " • "}, {"text": "1,046 tracks"}]},
                "facepile": {"avatarStackViewModel": {"text": {"content": "The Weeknd"}, "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UC0"}}}}}}}
            }}]}}}}],
            "secondaryContents": {"sectionListRenderer": {"contents": [{"musicPlaylistShelfRenderer": {"contents": [
                serde_json::from_str::<Value>(PLAYLIST_ROW).unwrap(),
                {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "NEXT"}}}}
            ]}}]}}
        }}});
        let (p, token, count) = parse_playlist(&v, "PLx").unwrap();
        assert_eq!(count, Some(1046));
        assert_eq!(p.byline(), "The Weeknd • 1046 songs");
        assert_eq!(p.artists[0].id.as_deref(), Some("UC0"));
        assert_eq!(p.tracks.len(), 1);
        assert_eq!(token.as_deref(), Some("NEXT"));
    }

    /// How a playlist sorted by votes names its next page to someone who can vote.
    #[test]
    fn a_next_page_token_among_other_commands() {
        let song: Value = serde_json::from_str(PLAYLIST_ROW).unwrap();
        let more = |commands: Value| json!({"continuationItemRenderer": {"continuationEndpoint": {"commandExecutorCommand": {"commands": commands}}}});
        let next = json!({"continuationCommand": {"token": "NEXT", "request": "CONTINUATION_REQUEST_TYPE_BROWSE"}});
        let votes = json!({"playlistVotingRefreshPopupCommand": {}});

        for commands in [json!([votes, next]), json!([next, votes])] {
            let (tracks, _, token) = list_page(&[song.clone(), more(commands)]);
            assert_eq!(tracks.len(), 1);
            assert_eq!(token.as_deref(), Some("NEXT"));
        }
        assert_eq!(list_page(&[song, more(json!([votes]))]).2, None);
    }

    fn release_grid_card(id: &str) -> Value {
        json!({"musicTwoRowItemRenderer": {
            "title": {"runs": [{"text": id}]},
            "navigationEndpoint": {"browseEndpoint": {"browseId": id,
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}
            }}
        }})
    }

    fn release_carousel(title: &str, params: &str, id: &str) -> Value {
        json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {
                "title": {"runs": [{"text": title}]},
                "moreContentButton": {"buttonRenderer": {"navigationEndpoint": {
                    "browseEndpoint": {"browseId": "UCartist", "params": params}
                }}}
            }},
            "contents": [release_grid_card(id)]
        }})
    }

    fn release_sections(sections: Vec<Value>) -> Value {
        json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [
            {"tabRenderer": {"content": {"sectionListRenderer": {"contents": sections}}}}
        ]}}})
    }

    fn release_artist() -> ArtistPage {
        let mut artist = release_sections(vec![
            release_carousel("Albums", "albums-params", "MPREbALBUM"),
            release_carousel("Singles & EPs", "singles-params", "MPREbSINGLE"),
        ]);
        artist["header"] = json!({"musicImmersiveHeaderRenderer": {"title": {"runs": [{"text": "Artist"}]}}});
        parse_artist(&artist, "UCartist").unwrap()
    }

    #[test]
    fn artist_release_cards_show_the_kind_and_year_without_the_artist() {
        let me = Link { name: "Dream Theater".into(), id: Some("UCartist".into()) };
        let card = |subtitle: &str, single| {
            let card = Card { title: "Release".into(), subtitle: subtitle.into(), thumbs: vec![], target: Target::Album("MPREbALBUM".into()), round: false, links: vec![], album: None, album_explicit: false };
            artist_release_card(card, &me, single)
        };
        assert_eq!(card("2019", false).subtitle, "Album • 2019");
        assert_eq!(card("Single • 2026", true).subtitle, "Single • 2026");
        assert_eq!(card("EP • 2021", true).subtitle, "EP • 2021");
        assert_eq!(card("2019", false).links, vec![me.clone()]);
    }

    #[test]
    fn artist_release_shelf_keeps_the_browse_endpoint_and_pages_the_grid() {
        let mut artist = release_artist();
        let source = artist.releases[1].start().unwrap();
        assert_eq!((source.browse_id.as_str(), source.params.as_str(), source.single), ("UCartist", "singles-params", true));

        let first = release_sections(vec![json!({"gridRenderer": {"items": [release_grid_card("MPREbSECOND")],
            "continuations": [{"nextContinuationData": {"continuation": "PAGE2"}}]
        }})]);
        let (cards, next) = parse_artist_releases(&first, None).unwrap();
        assert!(matches!(&cards[..], [Card { target: Target::Album(id), .. }] if id == "MPREbSECOND"));
        assert_eq!(next.as_deref(), Some("PAGE2"));
        let carousel = release_sections(vec![json!({"gridRenderer": {"items": []}}),
            release_carousel("Singles & EPs", "singles-params", "MPREbSECOND")]);
        let (cards, end) = parse_artist_releases(&carousel, None).unwrap();
        assert!(matches!(&cards[..], [Card { target: Target::Album(id), .. }] if id == "MPREbSECOND"));
        assert_eq!(end, None);
        let mut next_response = json!({"continuationContents": {"gridContinuation": {"items": [release_grid_card("MPREbTHIRD")]}}});
        let (cards, end) = parse_artist_releases(&next_response, next.as_deref()).unwrap();
        assert!(matches!(&cards[..], [Card { target: Target::Album(id), .. }] if id == "MPREbTHIRD"));
        assert_eq!(end, None);
        next_response["continuationContents"]["gridContinuation"]["continuations"] = json!([
            {"nextContinuationData": {"continuation": "PAGE2"}}
        ]);
        assert!(parse_artist_releases(&next_response, next.as_deref()).is_err());
    }

    #[test]
    fn a_failed_album_page_does_not_block_singles_or_a_retry() {
        let mut artist = release_artist();
        let link = Link { name: artist.name.clone(), id: Some(artist.id.clone()) };
        let albums = artist.releases[0].start().unwrap();
        assert!(artist.releases[0].start().is_none());
        let singles = artist.releases[1].start().unwrap();
        assert_ne!(albums.params, singles.params);
        artist.releases[0].finish(None, &link);
        assert!(matches!(artist.releases[0].load, ArtistReleaseLoad::Failed(_)));
        assert!(matches!(artist.releases[1].load, ArtistReleaseLoad::Loading(_)));

        let singles_page = release_sections(vec![json!({"gridRenderer": {"items": [
            release_grid_card("MPREbSINGLE"), release_grid_card("MPREbANOTHER")
        ]}})]);
        artist.releases[1].finish(Some(parse_artist_releases(&singles_page, None).unwrap()), &link);
        assert!(matches!(&artist.releases[1].cards[..], [_, Card { target: Target::Album(id), .. }] if id == "MPREbANOTHER"));
        assert!(artist.releases[1].start().is_none());
        assert_eq!(artist.releases[0].cards.len(), 1);
        assert_eq!(artist.releases[0].start(), Some(albums));
    }

    #[test]
    fn an_unrecognised_release_response_keeps_the_same_page_retryable() {
        let mut artist = release_artist();
        let link = Link { name: artist.name.clone(), id: Some(artist.id.clone()) };
        let shelf = &mut artist.releases[0];
        let initial = shelf.start().unwrap();
        let unexpected = json!({"responseContext": {}});
        let reply = parse_artist_releases(&unexpected, None);
        assert!(reply.is_err());
        shelf.finish(reply.ok(), &link);
        assert_eq!(shelf.start(), Some(initial));

        shelf.finish(Some((Vec::new(), Some("PAGE2".to_owned()))), &link);
        let continuation = shelf.start().unwrap();
        let unexpected = json!({"continuationContents": {"gridContinuation": {"items": [{}]}}});
        let reply = parse_artist_releases(&unexpected, continuation.continuation.as_deref());
        assert!(reply.is_err());
        shelf.finish(reply.ok(), &link);
        assert_eq!(shelf.start(), Some(continuation));

        let last = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": []}}]});
        shelf.finish(Some(parse_artist_releases(&last, Some("PAGE2")).unwrap()), &link);
        assert!(matches!(shelf.load, ArtistReleaseLoad::Exhausted));
        assert!(shelf.start().is_none());
    }

    #[test]
    fn song_credits() {
        let section = |title: &str, names: &[&str]| {
            let mut runs = Vec::new();
            for (i, n) in names.iter().enumerate() {
                if i > 0 {
                    runs.push(json!({"text": "\n"}));
                }
                runs.push(json!({"text": n}));
            }
            json!({"dismissableDialogContentSectionRenderer": {"title": {"runs": [{"text": title}]}, "subtitle": {"runs": runs}}})
        };
        let v = json!({"onResponseReceivedActions": [{"openPopupAction": {"popup": {"dismissableDialogRenderer": {
            "title": "Song credits",
            "metadata": {"musicMultiRowListItemRenderer": {"title": {"runs": [{"text": "Hello"}]}}},
            "sections": [section("Performed by", &["Oasis"]), section("Written by", &["Gary Glitter", "Mike Leander", "Noel Gallagher"]), section("Empty", &[])]
        }}}}]});
        assert_eq!(parse_credits(&v), vec![
            Credit { role: "Performed by".into(), names: vec!["Oasis".into()] },
            Credit { role: "Written by".into(), names: vec!["Gary Glitter".into(), "Mike Leander".into(), "Noel Gallagher".into()] },
        ]);
        // A music video's dialog: the video, and no sections.
        let video = json!({"onResponseReceivedActions": [{"openPopupAction": {"popup": {"dismissableDialogRenderer": {"title": "Song credits"}}}}]});
        assert!(parse_credits(&video).is_empty());
        assert!(parse_credits(&json!({})).is_empty());
    }

    #[test]
    fn lists_and_artists_have_their_own_mix() {
        // A playlist's or album's header menu: Shuffle play (the list itself), Share, Start mix.
        let item = |list: Option<&str>| json!({"menuNavigationItemRenderer": {"navigationEndpoint": match list {
            Some(l) => json!({"watchPlaylistEndpoint": {"playlistId": l, "params": "wAEB"}}),
            None => json!({"shareEntityEndpoint": {}}),
        }}});
        let buttons = json!([
            {"musicPlayButtonRenderer": {"playNavigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "PLx"}}}},
            {"menuRenderer": {"items": [item(Some("PLx")), item(None), item(Some("RDAMPLPLx"))]}}
        ]);
        assert_eq!(mix(&json!({"buttons": buttons})).as_deref(), Some("RDAMPLPLx"));
        // Liked Music's has no Start mix.
        assert_eq!(mix(&json!({"buttons": [{"menuRenderer": {"items": [item(Some("LM"))]}}]})), None);
        assert_eq!(mix(&json!({})), None);

        let page = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "Mix"}]}, "buttons": buttons
            }}]}}}}]
        }}});
        assert_eq!(parse_playlist(&page, "PLx").unwrap().0.mix.as_deref(), Some("RDAMPLPLx"));

        let artist = |button: Value| json!({"header": {"musicImmersiveHeaderRenderer": {"title": {"runs": [{"text": "Metallica"}]}, "startRadioButton": button}}});
        let radio = json!({"buttonRenderer": {"navigationEndpoint": {"watchEndpoint": {"playlistId": "RDEMx", "videoId": "v", "params": "wAEB"}}}});
        assert_eq!(parse_artist(&artist(radio), "UCa").unwrap().mix.as_deref(), Some("RDEMx"));
        assert_eq!(parse_artist(&artist(Value::Null), "UCa").unwrap().mix, None);
    }

    #[test]
    fn a_library_page_is_read_only_when_it_is_grids() {
        let grid = json!({"gridRenderer": {"items": []}});
        let page = |sections: Value| json!({"continuationContents": {"sectionListContinuation": {"contents": sections}}});
        // Grids, or an empty list of them: a library we can read (and know is complete).
        assert!(library_sections(&page(json!([grid.clone()]))).is_some());
        assert!(library_sections(&page(json!([]))).is_some());
        // No contents list, or a section that isn't a grid: not one we can read.
        assert!(library_sections(&json!({"continuationContents": {}})).is_none());
        assert!(library_sections(&page(json!([{"musicShelfRenderer": {"contents": []}}]))).is_none());
        assert!(library_sections(&page(json!([grid.clone(), {"musicShelfRenderer": {}}]))).is_none());
    }

    #[test]
    fn library_grid_pages() {
        let card = |id: &str| json!({"musicTwoRowItemRenderer": {"title": {"runs": [{"text": id}]}, "navigationEndpoint": {"browseEndpoint": {"browseId": id,
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}}});
        let first = json!({"gridRenderer": {"items": [card("VLa")], "continuations": [{"nextContinuationData": {"continuation": "P2"}}]}});
        assert_eq!(grid_next(&first["gridRenderer"]).as_deref(), Some("P2"));

        let old = json!({"continuationContents": {"gridContinuation": {"items": [card("VLb"), card("VLc")], "continuations": [{"nextContinuationData": {"continuation": "P3"}}]}}});
        let (cards, next) = grid_continuation(&old);
        assert_eq!(cards.len(), 2);
        assert_eq!(next.as_deref(), Some("P3"));

        let new = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [
            card("VLd"),
            {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "P4"}}}}
        ]}}]});
        let (cards, next) = grid_continuation(&new);
        assert_eq!(cards.len(), 1);
        assert_eq!(next.as_deref(), Some("P4"));

        let last = json!({"continuationContents": {"gridContinuation": {"items": [card("VLe")]}}});
        assert_eq!(grid_continuation(&last).1, None);
    }

    #[test]
    fn subscribed_artist_pages() {
        let artist: Value = serde_json::from_str(ARTIST_ROW).unwrap();
        let old = json!({"continuationContents": {"musicShelfContinuation": {"contents": [artist], "continuations": [{"nextContinuationData": {"continuation": "P2"}}]}}});
        let (cards, next) = shelf_continuation(&old);
        assert!(matches!(&cards[..], [Card { target: Target::Artist(id), .. }] if id == "UClYV6hHlupm_S_ObS1W-DYw"));
        assert_eq!(next.as_deref(), Some("P2"));

        let new = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [
            artist,
            {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "P3"}}}}
        ]}}]});
        let (cards, next) = shelf_continuation(&new);
        assert_eq!(cards.len(), 1);
        assert_eq!(next.as_deref(), Some("P3"));

        assert_eq!(shelf_continuation(&json!({})), (Vec::new(), None));
    }

    #[test]
    fn artist_numbers() {
        let v = json!({"header": {"musicImmersiveHeaderRenderer": {
            "title": {"runs": [{"text": "Daft Punk"}]},
            "subscriptionButton": {"subscribeButtonRenderer": {"subscriberCountText": {"runs": [{"text": "7.23M"}]}}},
            "monthlyListenerCount": {"runs": [{"text": "68.5M monthly audience"}]}
        }}});
        let page = parse_artist(&v, "UCa").unwrap();
        assert_eq!(page.subscribers, Some(7_230_000));
        assert_eq!(page.monthly_audience, Some(68_500_000));
    }

    #[test]
    fn artist_subscription() {
        let page = |button: Value| json!({"header": {"musicImmersiveHeaderRenderer": {"title": {"runs": [{"text": "Alex G"}]}, "subscriptionButton": button}}});
        let followed = parse_artist(&page(json!({"subscribeButtonRenderer": {"subscribed": true, "channelId": "UCx"}})), "UCa").unwrap();
        assert!(followed.subscribed);
        assert_eq!(followed.channel_id.as_deref(), Some("UCx"));
        // No button (signed out, or not a channel one can subscribe to): no pill.
        let none = parse_artist(&page(Value::Null), "UCa").unwrap();
        assert!(!none.subscribed);
        assert_eq!(none.channel_id, None);
        assert_eq!(none.monthly_audience, None);

        // Asked signed in, answered signed out: whether it's followed isn't known.
        let signed_out = json!({"responseContext": {"serviceTrackingParams": [{"params": [{"key": "logged_in", "value": "0"}]}]}});
        assert!(answered_signed_out(false, &signed_out));
        assert!(answered_signed_out(true, &json!({})));
        assert!(!answered_signed_out(false, &json!({})));
        let mut p = followed;
        unknown_subscription(&mut p);
        assert!(!p.subscribed);
        assert_eq!(p.channel_id, None);
    }

    #[test]
    fn artist_songs_from_your_library() {
        let song = |id: &str, title: &str| json!({"musicTwoRowItemRenderer": {
            "title": {"runs": [{"text": title}]},
            "subtitle": {"runs": [{"text": "Song"}, {"text": " • "}, {"text": "Ashe", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCa",
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}}]},
            "navigationEndpoint": {"watchEndpoint": {"videoId": id, "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}}
        }});
        let shelf = |title: Value, items: Vec<Value>| json!({"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {"title": title}}, "contents": items}});
        // Its title leads to the account's library page for the artist, in any language.
        let library = json!({"runs": [{"text": "Aus deiner Mediathek", "navigationEndpoint": {"browseEndpoint": {"browseId": "MPLAUCa", "params": "ggMCCAI%3D"}}}]});
        let v = json!({
            "header": {"musicImmersiveHeaderRenderer": {"title": {"runs": [{"text": "Ashe"}]}}},
            "contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
                shelf(json!({"runs": [{"text": "Videos"}]}), vec![song("vvvvvvvvvvv", "A video")]),
                shelf(library, vec![song("aaaaaaaaaaa", "Moral of the Story"), song("bbbbbbbbbbb", "Till Forever Falls Apart")]),
            ]}}}}]}}
        });
        let page = parse_artist(&v, "UCa").unwrap();
        let ids: Vec<&str> = page.library.iter().filter_map(|c| if let Target::Song(t) = &c.target { Some(t.id.as_str()) } else { None }).collect();
        assert_eq!(ids, ["aaaaaaaaaaa", "bbbbbbbbbbb"]);
        assert_eq!(page.library[0].title, "Moral of the Story");
        assert_eq!(page.library_list.as_deref(), Some("MPLAUCa"), "the rest of them are behind its title");
        assert_eq!(page.library[0].links.first().and_then(|l| l.id.as_deref()), Some("UCa"));
        // Video shelves land in `videos`, leaving library/albums/playlists/similar separate.
        assert_eq!(page.videos.len(), 1);
        assert_eq!(page.videos[0].title, "A video");
        assert!(page.releases.is_empty() && page.playlists.is_empty() && page.similar.is_empty());
        // Signed out there's no such shelf.
        let mut out = v.clone();
        out["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"].as_array_mut().unwrap().pop();
        let out = parse_artist(&out, "UCa").unwrap();
        assert!(out.library.is_empty() && out.library_list.is_none());
    }

    #[test]
    fn counts_and_lengths() {
        assert_eq!(count("3.6B plays"), Some(3_600_000_000));
        assert_eq!(count("40.1M"), Some(40_100_000));
        assert_eq!(count("1,234 views"), Some(1_234));
        assert_eq!(parse_duration("1:02:03"), Some(3723));
        // An absurd length is refused. It does not wrap to a short one.
        assert_eq!(parse_duration("99999999:00"), None);
        assert_eq!(parse_duration("71582788:16"), None);
        assert!(!looks_like_duration("Blinding Lights"));
    }

    // Settings › Song info: what's told apart without the English words.

    #[test]
    fn counts_in_other_languages() {
        assert_eq!(count("再生回数 966万 回"), Some(9_660_000));
        assert_eq!(count("月間視聴者数: 1.56億 人"), Some(156_000_000));
        assert_eq!(count("1968回視聴"), Some(1_968));
        assert_eq!(count("조회수 3.2만회"), Some(32_000));
        assert_eq!(count("1,2 Mio. Aufrufe"), Some(1_200_000));
        assert_eq!(count("12.345 Aufrufe"), Some(12_345));
        assert_eq!(count("3,4 Md lectures"), Some(3_400_000_000));
        assert_eq!(count("Tocou 13 mi vezes"), Some(13_000_000));
        assert_eq!(count("3,82 тыс."), Some(3_820));
        assert_eq!(count("2,5 mil M reproducciones"), Some(2_500_000_000));
        assert_eq!(count("12 mil reproducciones"), Some(12_000));
        assert_eq!(count("103 rb subscriber"), Some(103_000));
        assert_eq!(count("7,22\u{a0}jt"), Some(7_220_000));
        assert_eq!(count("1,2 jt kali ditonton"), Some(1_200_000));
        assert_eq!(count("1,2\u{a0}M pemutaran"), Some(1_200_000_000));
        assert_eq!(count("1,8\u{a0}M x ditonton"), Some(1_800_000_000));
        assert_eq!(count("2,5 mlr kali ditonton"), Some(2_500_000_000));
        // English (UK) and English (India)
        assert_eq!(count("1.7k\u{a0}plays"), Some(1_700));
        assert_eq!(count("10m\u{a0}plays"), Some(10_000_000));
        assert_eq!(count("3.7m\u{a0}plays"), Some(3_700_000));
        assert_eq!(count("1m"), Some(1_000_000));
        assert_eq!(count("40.4m"), Some(40_400_000));
        assert_eq!(count("254m monthly audience"), Some(254_000_000));
        assert_eq!(count("1bn\u{a0}plays"), Some(1_000_000_000));
        assert_eq!(count("3.7bn\u{a0}plays"), Some(3_700_000_000));
        assert_eq!(count("10K\u{a0}plays"), Some(10_000));
        assert_eq!(count("2.2\u{a0}lakh\u{a0}plays"), Some(220_000));
        assert_eq!(count("5.5\u{a0}crore\u{a0}plays"), Some(55_000_000));
        assert_eq!(count("373\u{a0}crore\u{a0}plays"), Some(3_730_000_000));
        // Disambiguations: mil vs mil., Turkish B vs English B, Kazakh Cyrillic м vs Latin m.
        assert_eq!(count("55\u{a0}mil.\u{a0}přehrání"), Some(55_000_000));
        assert_eq!(count("221\u{a0}mil reproduções"), Some(221_000));
        assert_eq!(count("221\u{a0}B dinlenme"), Some(221_000));
        assert_eq!(count("3,89\u{a0}B"), Some(3_890));
        assert_eq!(count("Aylık kitle: 254\u{a0}B"), Some(254_000));
        assert_eq!(count("55\u{a0}Mn dinlenme"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}Mr dinlenme"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}м. рет ойнатылды."), Some(221_000));
        assert_eq!(count("55\u{a0}m. spilanir"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}mjd. kere gespeel"), Some(3_700_000_000));
        assert_eq!(count("3,7\u{a0}ma. spilanir"), Some(3_700_000_000));
        // Bidi marks (Hebrew, Urdu) and space-grouped thousands (Swedish, Galician).
        assert_eq!(count("\u{202b}221K\u{200f}\u{202c} הפעלות"), Some(221_000));
        assert_eq!(count("\u{202b}55M\u{200f}\u{202c} הפעלות"), Some(55_000_000));
        assert_eq!(count("\u{202b}3.7B\u{200f}\u{202c} הפעלות"), Some(3_700_000_000));
        assert_eq!(count("\u{202b}2.2\u{a0}لاکھ بار چلائے گئے"), Some(220_000));
        assert_eq!(count("\u{202b}5.5\u{a0}کروڑ بار چلائے گئے"), Some(55_000_000));
        assert_eq!(count("\u{202b}3.7\u{a0}ارب بار چلائے گئے"), Some(3_700_000_000));
        assert_eq!(lone_count("221\u{a0}259 uppspelningar"), Some(221_259));
        assert_eq!(lone_count("221\u{a0}259\u{a0}reproducións"), Some(221_259));
        // Prefix units (Swahili, Sinhala) and multi-word / Devanagari abbreviation sign.
        assert_eq!(count("Umechezwa mara elfu\u{a0}221"), Some(221_000));
        assert_eq!(count("වාදන ද221ක්"), Some(221_000));
        assert_eq!(count("වාදන මි55ක්"), Some(55_000_000));
        assert_eq!(count("වාදන බි3.7ක්"), Some(3_700_000_000));
        assert_eq!(count("3.7\u{a0}শঃ\u{a0}কোঃ বাৰ প্লে’ কৰা হৈছে"), Some(3_700_000_000));
        assert_eq!(count("5.5\u{a0}क॰ बार चलाया गया"), Some(55_000_000));
        assert_eq!(count("3.7\u{a0}अ॰ बार चलाया गया"), Some(3_700_000_000));
        // Additional locales across YouTube's content languages.
        assert_eq!(count("3,7\u{a0}G\u{a0}écoutes"), Some(3_700_000_000));
        assert_eq!(count("3,7\u{a0}mM reproduções"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}тис. відтворень"), Some(221_000));
        assert_eq!(count("221\u{a0}ألف عملية تشغيل"), Some(221_000));
        assert_eq!(count("55\u{a0}مليون عملية تشغيل"), Some(55_000_000));
        assert_eq!(count("3.7\u{a0}مليار عملية تشغيل"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}N lượt phát"), Some(221_000));
        assert_eq!(count("55\u{a0}Tr lượt phát"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}T lượt phát"), Some(3_700_000_000));
        assert_eq!(count("3.89 พัน"), Some(3_890));
        assert_eq!(count("เล่น 1 หมื่น ครั้ง"), Some(10_000));
        assert_eq!(count("เล่น 2.2 แสน ครั้ง"), Some(220_000));
        assert_eq!(count("เล่น 55 ล้าน ครั้ง"), Some(55_000_000));
        assert_eq!(count("เล่น 3.7 พันล้าน ครั้ง"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}t. toistoa"), Some(221_000));
        assert_eq!(count("55\u{a0}milj. toistoa"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}mrd. toistoa"), Some(3_700_000_000));
        assert_eq!(count("55\u{a0}mn uppspelningar"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}md uppspelningar"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}χιλ. αναπαραγωγές"), Some(221_000));
        assert_eq!(count("55\u{a0}εκ. αναπαραγωγές"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}δισ. αναπαραγωγές"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}E lejátszás"), Some(221_000));
        assert_eq!(count("Dimainkan 55J kali"), Some(55_000_000));
        assert_eq!(count("55\u{a0}mio. afspilninger"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}mia. afspilninger"), Some(3_700_000_000));
        assert_eq!(count("55\u{a0}mill. avspillinger"), Some(55_000_000));
        assert_eq!(count("221\u{a0}хил. възпроизвеждания"), Some(221_000));
        assert_eq!(count("221\u{a0}хиљ. пуштања"), Some(221_000));
        assert_eq!(count("3,7\u{a0}милј. пуштања"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}هزار بار پخش"), Some(221_000));
        assert_eq!(count("55\u{a0}میلیون بار پخش"), Some(55_000_000));
        assert_eq!(count("3.7\u{a0}میلیارد بار پخش"), Some(3_700_000_000));
        assert_eq!(count("ការចាក់ 221\u{a0}ពាន់ ដង"), Some(221_000));
        assert_eq!(count("ការចាក់ 55\u{a0}លាន ដង"), Some(55_000_000));
        assert_eq!(count("ការចាក់ 3.7\u{a0}ប៊ីលាន ដង"), Some(3_700_000_000));
        assert_eq!(count("ຫຼິ້ນ 221\u{a0}ພັນ ຄັ້ງ"), Some(221_000));
        assert_eq!(count("ຫຼິ້ນ 55\u{a0}ລ້ານ ຄັ້ງ"), Some(55_000_000));
        assert_eq!(count("ຫຼິ້ນ 3,7\u{a0}ຕື້ ຄັ້ງ"), Some(3_700_000_000));
        assert_eq!(count("2.1\u{a0}သောင်း ကြိမ်ဖွင့်သည်"), Some(21_000));
        assert_eq!(count("2.2\u{a0}သိန်း ကြိမ်ဖွင့်သည်"), Some(220_000));
        assert_eq!(count("5.5\u{a0}ကုဋေ ကြိမ်ဖွင့်သည်"), Some(55_000_000));
        assert_eq!(count("373\u{a0}ဋေ ကြိမ်ဖွင့်သည်"), Some(3_730_000_000));
        assert_eq!(count("221ହ ଥର ପ୍ଲେ କରାଯାଇଛି"), Some(221_000));
        assert_eq!(count("55ନି ଥର ପ୍ଲେ କରାଯାଇଛି"), Some(55_000_000));
        assert_eq!(count("3.7ବି ଥର ପ୍ଲେ କରାଯାଇଛି"), Some(3_700_000_000));
        assert_eq!(count("2.2\u{a0}ലക്ഷം പ്ലേ ചെയ്യലുകൾ"), Some(220_000));
        assert_eq!(count("5.5\u{a0}കോടി പ്ലേ ചെയ്യലുകൾ"), Some(55_000_000));
        assert_eq!(count("2.2\u{a0}লা বার চালানো হয়েছে"), Some(220_000));
        assert_eq!(count("5.5\u{a0}কো বার চালানো হয়েছে"), Some(55_000_000));
        assert_eq!(count("221\u{a0}հզր նվագարկում"), Some(221_000));
        assert_eq!(count("55\u{a0}մլն նվագարկում"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}մլրդ նվագարկում"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}ათ. დაკვრა"), Some(221_000));
        assert_eq!(count("55\u{a0}მლნ. დაკვრა"), Some(55_000_000));
        assert_eq!(count("3,7\u{a0}მლრდ. დაკვრა"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}мян тоглуулсан"), Some(221_000));
        assert_eq!(count("55\u{a0}сая тоглуулсан"), Some(55_000_000));
        assert_eq!(count("3.7\u{a0}тэрбум тоглуулсан"), Some(3_700_000_000));
        assert_eq!(count("Paleista 221\u{a0}tūkst. kartų"), Some(221_000));
        assert_eq!(count("3,7\u{a0}mljrd.\u{a0}atskaņošanas reizes"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}mijë luajtje"), Some(221_000));
        assert_eq!(count("221\u{a0}ming marta"), Some(221_000));
        assert_eq!(count("221\u{a0}миң жолу коюлду"), Some(221_000));
        assert_eq!(count("3,7\u{a0}млд жолу коюлду"), Some(3_700_000_000));
        assert_eq!(count("221\u{a0}tuh esituskorda"), Some(221_000));
        assert_eq!(count("221\u{a0}ሺ ማጫወቶች"), Some(221_000));
        assert_eq!(count("55\u{a0}ሚ ማጫወቶች"), Some(55_000_000));
        assert_eq!(count("3.7\u{a0}ቢ ማጫወቶች"), Some(3_700_000_000));
        assert_eq!(count("55\u{a0}নিযুত বাৰ প্লে’ কৰা হৈছে"), Some(55_000_000));
        assert_eq!(count("2.2\u{a0}ಲಕ್ಷ ಪ್ಲೇಗಳು"), Some(220_000));
        assert_eq!(count("5.5\u{a0}ಕೋಟಿ ಪ್ಲೇಗಳು"), Some(55_000_000));
        assert_eq!(count("2.2\u{a0}લાખ વખત ચલાવ્યાં"), Some(220_000));
        assert_eq!(count("3.7\u{a0}અબજ વખત ચલાવ્યાં"), Some(3_700_000_000));
        assert_eq!(count("2.2\u{a0}ਲੱਖ ਵਾਰ ਚਲਾਇਆ ਗਿਆ"), Some(220_000));
        assert_eq!(count("3.7\u{a0}ਅਰਬ ਵਾਰ ਚਲਾਇਆ ਗਿਆ"), Some(3_700_000_000));
        assert_eq!(count("2.2\u{a0}லட்சம் முறை பிளே செய்யப்பட்டது"), Some(220_000));
        assert_eq!(count("5.5\u{a0}கோடி முறை பிளே செய்யப்பட்டது"), Some(55_000_000));
        assert_eq!(count("2.2\u{a0}లక్షలు సార్లు ప్లే అయింది"), Some(220_000));
        assert_eq!(count("5.5\u{a0}కోట్లు సార్లు ప్లే అయింది"), Some(55_000_000));
        assert_eq!(count("3.7\u{a0}अब्ज वेळा प्ले केले आहे"), Some(3_700_000_000));
        assert_eq!(count("3.7\u{a0}अरब पटक प्ले गरिएको"), Some(3_700_000_000));
        // A fraction with no unit is no count.
        assert_eq!(count("1.5"), None);
    }

    #[test]
    fn years_and_song_counts_in_other_languages() {
        assert!(is_year("2020") && is_year("2024年") && is_year("2024년"));
        assert!(!is_year("20245") && !is_year("2020s") && !is_year("3:05") && !is_year("2024!"));
        let subtitle = |parts: &[&str]| json!({"runs": parts.iter().map(|t| json!({"text": t})).collect::<Vec<_>>()});
        assert_eq!(song_count(&subtitle(&["39 曲", " • ", "2 時間 28 分"])), Some(39));
        assert_eq!(song_count(&subtitle(&["1.2K views", " • ", "39 songs", " • ", "2+ hours"])), Some(39));
        assert_eq!(song_count(&subtitle(&["12 k vues", " • ", "1 234 titres", " • ", "3 heures"])), Some(1_234));
        assert_eq!(song_count(&subtitle(&["عدد الأغاني: 125", " • ", "أكثر من 6 ساعة"])), Some(125));
    }

    #[test]
    fn artists_joined_by_a_word_in_another_language() {
        let artist = |name: &str| json!({"text": name, "navigationEndpoint": {"browseEndpoint": {"browseId": format!("UC{name}"),
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}});
        let names = |v: Vec<Link>| v.into_iter().map(|l| l.name).collect::<Vec<_>>();
        for joiner in [" und ", " et ", " 및 ", "、", " & "] {
            let strap = json!({"runs": [artist("A"), {"text": joiner}, artist("B")]});
            assert_eq!(names(links(&strap)), ["A", "B"], "{joiner}");
        }
        // An unlinked artist is still one.
        assert_eq!(names(links(&json!({"runs": [artist("A"), {"text": ", "}, {"text": "B"}, {"text": " & "}, artist("C")]}))), ["A", "B", "C"]);
    }

    #[test]
    fn podcast_lengths_in_other_languages() {
        assert_eq!(spoken_duration("7 分 49 秒"), Some(469));
        assert_eq!(spoken_duration("1 Std. 5 Min."), Some(3_900));
        assert_eq!(spoken_duration("2 시간"), Some(7_200));
    }

    #[test]
    fn podcasts_chip_is_told_by_its_params() {
        let chip = |params: &str| json!({"navigationEndpoint": {"browseEndpoint": {"params": params}}});
        assert!(podcasts_chip(&chip("ggNCSgQIDBADSgQIBBABSgQICRAB")));
        assert!(!podcasts_chip(&chip("ggNCSgQIDBABSgQIBBADSgQICRAB")));
        assert!(!podcasts_chip(&chip("")));
        // In English, by its title too.
        assert!(podcasts_chip(&json!({"text": {"runs": [{"text": "Podcasts"}]}})));
    }

    #[test]
    fn british_song_row_has_its_plays() {
        for (raw, expected) in [("10m\u{a0}plays", 10_000_000), ("3.7bn\u{a0}plays", 3_700_000_000)] {
            let r = row(&ALBUM_ROW.replace("54M plays", raw));
            assert_eq!(list_item(&r).unwrap().plays, Some(expected), "{raw}");
        }
    }

    #[test]
    fn japanese_song_row_has_its_plays() {
        let r = json!({
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "咲き誇れ", "navigationEndpoint": {"watchEndpoint": {"videoId": "aaaaaaaaaaa",
                    "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}}}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "LE SSERAFIM", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCx",
                    "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}}, {"text": "、"}, {"text": "YOASOBI", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCy",
                    "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "再生回数 966万 回"}]}}}
            ]
        });
        let t = list_item(&r).unwrap();
        assert_eq!(names(&t), ["LE SSERAFIM", "YOASOBI"]);
        assert_eq!(t.plays, Some(9_660_000));
    }

    #[test]
    fn japanese_artist_search_row_drops_its_kind() {
        let r = row(&ARTIST_ROW.replace("\"Artist\"", "\"アーティスト\"").replace("239M monthly audience", "月間視聴者数: 4260万 人"));
        assert_eq!(list_card(&r).unwrap().subtitle, "月間視聴者数: 4260万 人");
    }

    #[test]
    fn listen_again_is_told_by_the_accounts_channel() {
        let card = json!({"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Mellow"}]}, "navigationEndpoint": {"browseEndpoint": {"browseId": "VLRDCLAK5uy_x",
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}}});
        let shelf_with = |on_tap: Value| json!({"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": {
            "title": {"runs": [{"text": "もう一度聴く"}]}, "thumbnail": {"musicThumbnailRenderer": {"onTap": on_tap}}}}, "contents": [card.clone()]}});
        let channel = json!({"browseEndpoint": {"browseId": "UCme", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_USER_CHANNEL"}}}});
        let channeled = shelf(&shelf_with(channel), false).unwrap();
        assert!(channeled.own && channeled.speed_dial);
        assert!(!shelf(&shelf_with(Value::Null), false).unwrap().own);
    }

    #[test]
    fn speed_dial_is_told_by_its_more_button_or_title() {
        let card = json!({"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Mellow"}]}, "navigationEndpoint": {"browseEndpoint": {"browseId": "VLRDCLAK5uy_x",
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}}});
        let shelf_with = |header: Value| json!({"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": header}, "contents": [card.clone()]}});
        let plain = json!({"title": {"runs": [{"text": "Listen again"}]}});
        // More opens Listen again: its language-independent id.
        let more = json!({"title": {"runs": [{"text": "Listen again"}]},
            "moreContentButton": {"buttonRenderer": {"navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_listen_again"}}}}});
        assert!(shelf(&shelf_with(more), false).unwrap().speed_dial);
        // So does the title when it is the one linked there.
        let linked = json!({"title": {"runs": [{"text": "Listen again",
            "navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_listen_again"}}}]}});
        assert!(shelf(&shelf_with(linked), false).unwrap().speed_dial);
        // A plain carousel, or one whose More goes elsewhere, keeps one row.
        assert!(!shelf(&shelf_with(plain), false).unwrap().speed_dial);
        let elsewhere = json!({"title": {"runs": [{"text": "Listen again"}]},
            "moreContentButton": {"buttonRenderer": {"navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_liked_playlists"}}}}});
        assert!(!shelf(&shelf_with(elsewhere), false).unwrap().speed_dial);
    }

    #[test]
    fn a_shelf_keeps_the_page_its_more_button_opens() {
        let card = json!({"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Mellow"}]}, "navigationEndpoint": {"browseEndpoint": {"browseId": "VLRDCLAK5uy_x",
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}}});
        let shelf_with = |header: Value| json!({"musicCarouselShelfRenderer": {"header": {"musicCarouselShelfBasicHeaderRenderer": header}, "contents": [card.clone()]}});
        let more = json!({"title": {"runs": [{"text": "Listen again"}]},
            "moreContentButton": {"buttonRenderer": {"navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_listen_again", "params": "ggMCCAI%3D"}}}}});
        assert_eq!(
            shelf(&shelf_with(more), false).unwrap().more,
            Some(BrowseLink { id: "FEmusic_listen_again".into(), params: Some("ggMCCAI%3D".into()) })
        );
        // Without a More button, the title's link is kept instead.
        let linked = json!({"title": {"runs": [{"text": "Listen again",
            "navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_listen_again"}}}]}});
        assert_eq!(shelf(&shelf_with(linked), false).unwrap().more, Some(BrowseLink { id: "FEmusic_listen_again".into(), params: None }));
        // One that only plays the shelf opens no page.
        let play = json!({"title": {"runs": [{"text": "Quick picks"}]},
            "moreContentButton": {"buttonRenderer": {"navigationEndpoint": {"watchEndpoint": {"videoId": "abc"}}}}});
        assert_eq!(shelf(&shelf_with(play), false).unwrap().more, None);
    }

    #[test]
    fn a_grid_shelf_keeps_the_page_its_trailing_button_opens() {
        let grid = json!({"musicGridCarouselShelfViewModel": {
            "header": {"sectionHeaderViewModel": {"headline": {"content": "Speed dial"}}},
            "headerTrailingButton": {"buttonViewModel": {"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "FEmusic_listen_again", "params": "p"}}}}},
            "contents": [{"lockupViewModel": {
                "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
                "metadata": {"lockupMetadataViewModel": {"title": {"content": "Mix"}}},
                "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchPlaylistEndpoint": {"playlistId": "RD1"}}}}}
            }}]
        }});
        let parsed = grid_shelf(&grid["musicGridCarouselShelfViewModel"], false).unwrap();
        assert_eq!(parsed.more, Some(BrowseLink { id: "FEmusic_listen_again".into(), params: Some("p".into()) }));
    }

    #[test]
    fn listen_again_page_reads_its_grid_and_its_next_page() {
        let playlist = json!({"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Mellow"}]},
            "navigationEndpoint": {"browseEndpoint": {"browseId": "VLRDCLAK5uy_x", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}}});
        let song = json!({"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Song One"}]},
            "navigationEndpoint": {"watchEndpoint": {"videoId": "abc123", "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}}}});
        let page = json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
            {"gridRenderer": {"items": [playlist, song], "continuations": [{"nextContinuationData": {"continuation": "page-2"}}]}}
        ]}}}}]}}});
        let parsed = parse_listen_again(&page).unwrap();
        assert_eq!(parsed.cards.len(), 2);
        assert_eq!(parsed.cards[0].target, Target::Playlist("RDCLAK5uy_x".into()));
        assert!(matches!(&parsed.cards[1].target, Target::Song(t) if t.id == "abc123"));
        assert_eq!(parsed.continuation.as_deref(), Some("page-2"));
        // A page with no more to list has no token.
        let last = json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"gridRenderer": {"items": []}}]}}}}]}}});
        let parsed = parse_listen_again(&last).unwrap();
        assert!(parsed.cards.is_empty() && parsed.continuation.is_none());
    }

    #[test]
    fn listen_again_page_reads_speed_dial_cards_and_isnt_empty_when_unread() {
        let page = |section: Value| json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [section]}}}}]}}});
        let mix = json!({"lockupViewModel": {
            "metadata": {"lockupMetadataViewModel": {"title": {"content": "Mix"}}},
            "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchPlaylistEndpoint": {"playlistId": "RD1"}}}}}
        }});
        let more = json!({"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "page-2"}}}});
        for section in [
            json!({"gridRenderer": {"items": [mix, more]}}),
            json!({"musicGridCarouselShelfViewModel": {"contents": [mix, more]}}),
            json!({"itemSectionRenderer": {"contents": [{"gridRenderer": {"items": [mix, more]}}]}}),
        ] {
            let parsed = parse_listen_again(&page(section)).unwrap();
            assert_eq!(parsed.cards.len(), 1);
            assert_eq!(parsed.cards[0].title, "Mix");
            assert_eq!(parsed.continuation.as_deref(), Some("page-2"));
        }
        let note = parse_listen_again(&page(json!({"itemSectionRenderer": {"contents": [{"messageRenderer": {}}]}}))).unwrap();
        assert!(note.cards.is_empty());
        assert!(parse_listen_again(&page(json!({"newRenderer": {}}))).is_err());
        assert!(parse_listen_again(&page(json!({"gridRenderer": {"items": [{"newCard": {}}]}}))).is_err());
        assert!(parse_listen_again(&json!({})).is_err());
    }

    #[test]
    fn speed_dial_grid_is_parsed_from_lockups() {
        let artist = |name: &str| {
            json!({"text": {"content": name, "commandRuns": [{"onTap": {"innertubeCommand": {"browseEndpoint": {
                "browseId": "UCartist1",
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}
            }}}}]}})
        };
        let thumb = |url: &str, width: u32, height: u32| json!({"url": url, "width": width, "height": height});
        let grid = json!({"musicGridCarouselShelfViewModel": {
            "header": {"sectionHeaderViewModel": {"headline": {"content": "Speed dial"}}},
            "contents": [
                {"lockupViewModel": {
                    "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
                    "metadata": {"lockupMetadataViewModel": {
                        "title": {"content": "Song One"},
                        "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [
                            {"text": {"content": "Song"}}, artist("Artist One"), {"text": {"content": "2026"}}
                        ]}]}}
                    }},
                    "contentImage": {"thumbnailViewModel": {"image": {"sources": [
                        thumb("https://i.ytimg.com/vi/abc123/hqdefault.jpg", 360, 202),
                        thumb("https://i.ytimg.com/vi/abc123/maxresdefault.jpg", 1280, 720)
                    ]}}},
                    "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchEndpoint": {
                        "videoId": "abc123",
                        "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}
                    }}}}}
                }},
                {"lockupViewModel": {
                    "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
                    "metadata": {"lockupMetadataViewModel": {"title": {"content": "Album One"}}},
                    "contentImage": {"collectionThumbnailViewModel": {"primaryThumbnail": {"thumbnailViewModel": {"image": {"sources": [
                        thumb("https://example.test/album.jpg", 400, 400)
                    ]}}}}},
                    "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"browseEndpoint": {
                        "browseId": "MPREALBUM1",
                        "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}
                    }}}}}
                }},
                {"lockupViewModel": {
                    "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
                    "metadata": {"lockupMetadataViewModel": {"title": {"content": "Archive Mix"}}},
                    "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchPlaylistEndpoint": {"playlistId": "RDTMAKarchive"}}}}}
                }},
                {"lockupViewModel": {
                    "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
                    "metadata": {"lockupMetadataViewModel": {"title": {"content": "Artist One"}}},
                    "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"browseEndpoint": {
                        "browseId": "UCartist1",
                        "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}
                    }}}}}
                }}
            ]
        }});
        let parsed = grid_shelf(&grid["musicGridCarouselShelfViewModel"], false).unwrap();
        assert_eq!(parsed.title, "Speed dial");
        assert!(parsed.speed_dial);
        let ShelfKind::Cards(cards) = &parsed.kind else {
            panic!("expected cards")
        };
        assert_eq!(cards.len(), 4);
        assert_eq!(cards[0].subtitle, "Song • Artist One • 2026");
        assert_eq!(
            cards[0].links,
            [Link {
                name: "Artist One".into(),
                id: Some("UCartist1".into())
            }]
        );
        assert_eq!(
            cards[0].thumbs[1].url,
            "https://i.ytimg.com/vi/abc123/maxresdefault.jpg"
        );
        let Target::Song(track) = &cards[0].target else {
            panic!("expected song")
        };
        assert_eq!(track.id, "abc123");
        assert_eq!(track.artists, cards[0].links);
        assert!(!track.has_video());
        assert_eq!(cards[1].target, Target::Album("MPREALBUM1".into()));
        assert_eq!(cards[1].thumbs[0].url, "https://example.test/album.jpg");
        assert_eq!(cards[2].target, Target::Playlist("RDTMAKarchive".into()));
        assert!(cards[3].round);
        assert_eq!(cards[3].target, Target::Artist("UCartist1".into()));
    }

    #[test]
    fn speed_dial_grid_keeps_one_shelf_and_needs_no_headline() {
        let grid = json!({"musicGridCarouselShelfViewModel": {"contents": [{"lockupViewModel": {
            "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
            "metadata": {"lockupMetadataViewModel": {"title": {"content": "Mix"}}},
            "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchPlaylistEndpoint": {"playlistId": "RD1"}}}}}
        }}]}});
        let legacy = json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {
                "title": {"runs": [{"text": "Listen again"}]},
                "moreContentButton": {"buttonRenderer": {"navigationEndpoint": {"browseEndpoint": {"browseId": "FEmusic_listen_again"}}}}
            }},
            "contents": [{"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Old"}]}, "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREOLD",
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}}}}}]
        }});
        let parsed = shelves(&json!([legacy, grid]), false);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].title, "Speed dial");
        assert!(parsed[0].speed_dial);
    }

    #[test]
    fn speed_dial_grid_replaces_the_carousel_only_when_it_can_be_read() {
        let lockup = |tap: Value| json!({"musicGridCarouselShelfViewModel": {
            "header": {"sectionHeaderViewModel": {"headline": {"content": "Speed dial"}}},
            "contents": [{"lockupViewModel": {
                "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
                "metadata": {"lockupMetadataViewModel": {"title": {"content": "Mix"}}},
                "rendererContext": {"commandContext": {"onTap": tap}}
            }}]
        }});
        let carousel = |title: &str, more: &str| json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {
                "title": {"runs": [{"text": title}]},
                "moreContentButton": {"buttonRenderer": {"navigationEndpoint": {"browseEndpoint": {"browseId": more}}}}
            }},
            "contents": [{"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Old"}]}, "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREOLD",
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}}}}}]
        }});
        let (old, other) = (carousel("Listen again", "FEmusic_listen_again"), carousel("Covers", "FEmusic_covers"));
        let titles = |contents: Value| shelves(&contents, false).into_iter().map(|s| s.title).collect::<Vec<_>>();
        // No tap command: the grid holds no cards, so the old shelf stays.
        let unread = lockup(Value::Null);
        assert_eq!(titles(json!([old, other, unread])), ["Listen again", "Covers"]);
        assert_eq!(titles(json!([unread, other, old])), ["Covers", "Listen again"]);
        // Read, it takes the old one's place, whichever comes first.
        let read = lockup(json!({"innertubeCommand": {"watchPlaylistEndpoint": {"playlistId": "RD1"}}}));
        assert_eq!(titles(json!([old, other, read])), ["Covers", "Speed dial"]);
        assert_eq!(titles(json!([read, other, old])), ["Speed dial", "Covers"]);
    }

    #[test]
    fn lockup_links_name_each_artist_by_their_part_of_the_text() {
        let run = |id: &str, range: Value| {
            let mut run = json!({"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": id,
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}}}});
            for (k, v) in range.as_object().unwrap() {
                run[k] = v.clone();
            }
            run
        };
        let link = |name: &str, id: &str| Link { name: name.into(), id: Some(id.into()) };
        // "🎸" is two UTF-16 code units and four bytes, "é" one unit and two bytes.
        let both = json!({"content": "Zoé 🎸 & Björk", "commandRuns": [
            run("UCa", json!({"startIndex": 0, "length": 6})), run("UCb", json!({"startIndex": 9, "length": 5}))]});
        assert_eq!(lockup_links(&both), [link("Zoé 🎸", "UCa"), link("Björk", "UCb")]);
        // A run among several with no range, or one that can't be cut, is skipped.
        let bad = json!({"content": "Zoé 🎸 & Björk", "commandRuns": [
            run("UCa", json!({})),
            run("UCb", json!({"startIndex": 9, "length": 50})),
            run("UCc", json!({"startIndex": u64::MAX, "length": 2})),
            run("UCd", json!({"startIndex": -1, "length": 2})),
            run("UCe", json!({"startIndex": 0, "length": 5})),
            run("UCf", json!({"startIndex": 9, "length": 5}))]});
        assert_eq!(lockup_links(&bad), [link("Björk", "UCf")]);
        // Alone, it names the whole text.
        assert_eq!(lockup_links(&json!({"content": "Björk", "commandRuns": [run("UCb", json!({}))]})), [link("Björk", "UCb")]);
    }

    #[test]
    fn lockup_songs_are_marked_explicit_by_their_badge() {
        let song = |icon: &str| {
            let card = lockup_card(&json!({
                "metadata": {"lockupMetadataViewModel": {
                    "title": {"content": "Song"},
                    "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [
                        {"badge": {"icon": {"iconType": icon}}}, {"text": {"content": "Song"}}
                    ]}]}}
                }},
                "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchEndpoint": {"videoId": "x"}}}}}
            }));
            let Target::Song(track) = card.unwrap().target else { panic!("expected song") };
            track
        };
        assert!(song("MUSIC_EXPLICIT_BADGE").explicit);
        assert!(!song("OFFLINE_PIN").explicit);
    }

    #[test]
    fn song_shelves_are_told_apart_from_podcast_episode_shelves() {
        let songs = json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Song mixes"}]}}},
            "contents": [serde_json::from_str::<Value>(QUICK_PICK).unwrap()],
        }});
        let parsed = shelf_with(&songs, false, true).unwrap();
        assert!(matches!(parsed.kind, ShelfKind::Songs { episodes: false, rows: 4, ref tracks } if tracks.len() == 1));

        let episodes = json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "History"}]}}},
            "contents": [{"musicMultiRowListItemRenderer": {
                "title": {"runs": [{"text": "Episode 1"}]},
                "onTap": {"watchEndpoint": {"videoId": "ep1"}},
            }}],
        }});
        let parsed = shelf_with(&episodes, false, true).unwrap();
        assert!(matches!(parsed.kind, ShelfKind::Songs { episodes: true, rows: 3, ref tracks } if tracks.len() == 1));
    }

    #[test]
    fn server_queue_picks_the_selected_song() {
        let v: Value = serde_json::from_str(r#"{"contents":{"singleColumnMusicWatchNextResultsRenderer":{"tabbedRenderer":{"watchNextTabbedResultsRenderer":{"tabs":[{"tabRenderer":{"content":{"musicQueueRenderer":{
            "content":{"playlistPanelRenderer":{"contents":[
                {"playlistPanelVideoRenderer":{"title":{"runs":[{"text":"Before"}]},"videoId":"aaaaaaaaaaa","lengthText":{"runs":[{"text":"3:00"}]}}},
                {"playlistPanelVideoRenderer":{"title":{"runs":[{"text":"Spring Lovers"}]},"videoId":"Q-IaNDsZXDE","selected":true,"lengthText":{"runs":[{"text":"2:50"}]}}},
                {"automixPreviewVideoRenderer":{"content":{}}}]}},
            "musicQueueConfig":{"musicQueueRestorationInfo":{"lastWatchTimestamp":{"nanos":546492000,"seconds":"1793133616"}}}}}}}]}}}}}"#).unwrap();
        let q = parse_server_queue(&v).unwrap();
        assert_eq!(q.tracks.len(), 2);
        assert_eq!(q.index, 1);
        assert_eq!(q.tracks[1].id, "Q-IaNDsZXDE");
        assert_eq!(q.tracks[1].duration, Some(170));
        assert_eq!(q.watched_at, 1_793_133_616);
        // Signed out, or no queue: nothing playing anywhere.
        assert!(parse_server_queue(&json!({})).is_none());
    }

    #[test]
    fn collaboration_panel() {
        // Trimmed from a real Collaborate panel (get_panel), collaboration off.
        let edit = |action: &str| json!({"innertubeCommand": {"playlistEditEndpoint": {"actions": [{"action": action}], "playlistId": "PLx"}}});
        let v = json!({"content": {"engagementPanelSectionListRenderer": {"content": {"playlistCollaborationViewModel": {
            "allowNewCollaboratorsPlaylistCollaborationSetting": {"switchListItemViewModel": {"switchOffCommand": edit("ACTION_REVOKE_COLLABORATION_TOKENS"), "switchOnCommand": edit("ACTION_CREATE_COLLABORATION_INVITE_LINK"), "switchedOnByDefault": false}},
            "collaboratePlaylistCollaborationSetting": {"switchListItemViewModel": {
                "switchOffCommand": {"parallelCommand": {"commands": [{"dismissDialogCommand": {"hack": true}}, {"innertubeCommand": {"playlistEditEndpoint": {"actions": [{"action": "ACTION_SET_CLOSED_TO_CONTRIBUTIONS", "closedToContributions": true}], "playlistId": "PLx"}}}]}},
                "switchOnCommand": edit("ACTION_CREATE_COLLABORATION_INVITE_LINK"), "switchedOnByDefault": false}},
            "copyLinkButton": {"buttonViewModel": {"onTap": {"innertubeCommand": {"copyLinkCommand": {"id": "PLx", "shortUrl": ""}}}}},
            "playlistCollaborationFormSchema": {"initialValues": {"isAllowNewCollaboratorsEnabled": false, "isCollaborationEnabled": false}}}}}}});
        let c = parse_collaboration("PLx", false, &v).unwrap();
        assert!(!c.on && !c.allow_new);
        assert_eq!(c.invite_link, None);
        assert_eq!(c.turn_off.unwrap()["actions"][0]["closedToContributions"], true);
        assert_eq!(c.revoke.unwrap()["actions"][0]["action"], "ACTION_REVOKE_COLLABORATION_TOKENS");
        assert!(c.turn_on.is_some() && c.allow.is_some());
    }
    fn song(title: &str, artists: &[&str], secs: u32) -> Track {
        Track {
            id: title.into(),
            title: title.into(),
            artists: artists.iter().map(|a| Link { name: a.to_string(), id: None }).collect(),
            duration: Some(secs),
            ..Default::default()
        }
    }

    fn video(title: &str, artists: &[&str], secs: u32) -> Track {
        Track { music_video: true, ..song(title, artists, secs) }
    }

    #[test]
    fn lyrics_are_looked_up_by_the_bare_title_and_first_artist() {
        let v = video("Dua Lipa - Levitating (feat. DaBaby) (Official Music Video)", &["Dua Lipa", "DaBaby"], 203);
        assert_eq!(lyrics_names(&v), ("Levitating".to_owned(), "Dua Lipa".to_owned()));
        // A song's own qualifiers stay: they're part of its name on LRCLib too.
        assert_eq!(lyrics_names(&song("Together Forever (2022 Remaster)", &["Rick Astley"], 200)).0, "Together Forever (2022 Remaster)");
    }

    #[test]
    fn a_recognized_song_is_found_by_a_sure_match_only() {
        // What Shazam answered for downloaded songs (November 2026).
        assert!(heard_as("Glue Song", "beabadoobee", &song("Glue Song", &["beabadoobee"], 135)));
        assert!(heard_as("Hit #2", "125 Rue Montmartre", &song("Hit #2", &["125 Rue Montmartre"], 200)));
        assert!(heard_as("This Is What You Came For (feat. Rihanna)", "Calvin Harris", &song("This Is What You Came For", &["Calvin Harris", "Rihanna"], 222)));
        assert!(heard_as("We Found Love", "Rihanna Feat. Calvin Harris", &song("We Found Love (feat. Calvin Harris)", &["Rihanna"], 215)));
        // An artist named with a separator, credited alone.
        assert!(heard_as("The Boxer", "Simon & Garfunkel", &song("The Boxer", &["Simon & Garfunkel"], 308)));
        for (hit, why) in [
            (song("Take On Me (Live)", &["a-ha"], 240), "a live recording"),
            (song("Take On Me", &["Weezer"], 244), "a cover"),
            (song("Take On Me (Acoustic Version)", &["a-ha"], 244), "an acoustic version"),
            (video("Take On Me", &["a-ha"], 244), "a music video"),
            (song("Take", &["a-ha"], 244), "a shorter title"),
            (song("Take On Me", &["Weezer", "a-ha"], 244), "another lead artist's"),
        ] {
            assert!(!heard_as("Take On Me", "a-ha", &hit), "{why} isn't the song");
        }
    }

    #[test]
    fn a_music_video_title_loses_its_video_markings() {
        assert_eq!(song_title("Ghostbusters (Official HD Video)"), "Ghostbusters");
        assert_eq!(song_title("Take On Me (Official Video) [4K]"), "Take On Me");
        assert_eq!(song_title("Bad Guy | Official Lyric Video"), "Bad Guy");
        assert_eq!(song_title("\"Jaan-E-Zigar Jaaneman\" Lyrical Video"), "\"Jaan-E-Zigar Jaaneman");
        assert_eq!(song_title("Hothon Se Chhu Lo Tum (From \"Prem Geet\")"), "Hothon Se Chhu Lo Tum (From \"Prem Geet\")");
        assert_eq!(song_title("Together Forever (2022 Remaster)"), "Together Forever (2022 Remaster)");
        // Nothing left once the markings are off: keep the title.
        assert_eq!(song_title("Official Video"), "Official Video");
        assert_eq!(song_title("Ça Plane Pour Moi (Clip Officiel)"), "Ça Plane Pour Moi");
    }

    #[test]
    fn the_song_of_a_music_video_is_found_by_a_sure_match_only() {
        // Pairs YouTube Music itself makes for Premium (November 2026).
        assert!(same_song(&video("Never Gonna Give You Up", &["Rick Astley"], 214), &song("Never Gonna Give You Up", &["Rick Astley"], 214)));
        assert!(same_song(&video("Kisi Nazar Ko Tera Intezar", &["Asha Bhosle"], 452), &song("Kisi Nazar Ko Tera Intezar", &["Asha Bhosle", "Bhupinder Singh"], 404)));
        assert!(same_song(&video("Saagar Jaisi Aankhonwali (From \"Saagar\")", &["Kishore Kumar"], 270), &song("Saagar Jaisi Aankhonwali (From \"Saagar\")", &["Kishore Kumar", "R. D. Burman"], 304)));
        assert!(same_song(&video("Ghostbusters (Official HD Video)", &["Ray Parker Jr."], 246), &song("Ghostbusters", &["Ray Parker Jr."], 240)));
        // A remaster of the same recording is still the song.
        assert!(same_song(&video("Together Forever", &["Rick Astley"], 204), &song("Together Forever (2022 Remaster)", &["Rick Astley"], 206)));
        // YouTube pairs "Mitwa" with "Tere Mere Honthon Pe - Mitwa"; a search can't be that sure.
        assert!(!same_song(&video("Mitwa", &["Lata Mangeshkar"], 289), &song("Tere Mere Honthon Pe - Mitwa", &["Lata Mangeshkar"], 334)));

        let take_on_me = video("Take On Me (Official Video)", &["a-ha"], 244);
        for (hit, why) in [
            (song("Take On Me (Live)", &["a-ha"], 240), "a live recording"),
            (song("Take On Me - Live from MTV Unplugged", &["a-ha"], 240), "an unplugged one"),
            (song("Take On Me (Remix)", &["a-ha"], 244), "a remix"),
            (song("Take On Me", &["Weezer"], 244), "a cover"),
            (song("Take On Me (Acoustic Version)", &["a-ha"], 244), "an acoustic version"),
            (song("Take On Me", &["a-ha"], 500), "a much longer recording"),
            (song("Take On Me", &["a-ha"], 190), "a much shorter one"),
            (Track { duration: None, ..song("Take On Me", &["a-ha"], 0) }, "an unknown length"),
            (video("Take On Me", &["a-ha"], 244), "another music video"),
            (song("Take", &["a-ha"], 244), "a shorter title"),
        ] {
            assert!(!same_song(&take_on_me, &hit), "{why} isn't the song");
        }
        assert!(!same_song(&video("Love Story", &["Taylor Swift"], 236), &song("Love Story (Taylor's Version)", &["Taylor Swift"], 235)), "a re-recording isn't the song");
        // An edit named past a "|" is another cut of it.
        assert!(!same_song(&video("Take On Me | Radio Edit", &["a-ha"], 225), &song("Take On Me", &["a-ha"], 226)), "a radio edit isn't the song");
        assert!(!same_song(&video("Take On Me", &[], 244), &song("Take On Me", &["a-ha"], 244)), "no artist to compare");
        // Cut down for the video: the song runs longer.
        assert!(same_song(&video("Funky Town", &["Lipps Inc."], 237), &song("Funky Town", &["Lipps Inc."], 471)));
        // A much longer song by other singers is another recording.
        assert!(!same_song(&video("Ae Mere Humsafar", &["Alka Yagnik", "Udit Narayan"], 314), &song("Ae Mere Humsafar", &["Vinod Rathod", "Alka Yagnik"], 454)));
        // "Artist - Title" videos.
        assert!(same_song(&video("Michael Sembello - Maniac (From \"Flashdance\") (Official Audio)", &["Michael Sembello"], 245), &song("Maniac", &["Michael Sembello"], 245)));
        assert!(!same_song(&video("Daft Punk - Maniac", &["Michael Sembello"], 245), &song("Maniac", &["Michael Sembello"], 245)), "a lead that isn't the artist stays");
        // Clean and explicit, or a remix in the video's own markings, are other recordings.
        assert!(!same_song(&video("Song | Acoustic Version", &["A"], 200), &song("Song", &["A"], 200)));
        assert!(!same_song(&video("Song (Official Acoustic Video)", &["A"], 200), &song("Song", &["A"], 200)));
        assert!(!same_song(&video("Song (Foo Remix)", &["A"], 200), &song("Song (Bar Remix)", &["A"], 200)));
        assert!(!same_song(&video("Bad Guy (Remix Official Video)", &["Billie Eilish"], 207), &song("Bad Guy", &["Billie Eilish"], 195)));
        assert!(!same_song(&video("WAP (Clean)", &["Cardi B"], 187), &song("WAP (Explicit)", &["Cardi B"], 187)));
        assert!(!same_song(&video("Running Up That Hill", &["Kate Bush"], 296), &song("Running Up That Hill (A Deal With God)", &["Kate Bush"], 299)));
        // A tribute band, or the same song with other singers.
        assert!(!same_song(&video("Bohemian Rhapsody", &["Queen"], 355), &song("Bohemian Rhapsody", &["Queen Tribute Band"], 355)));
        assert!(!same_song(&video("Duet", &["Singer A", "Singer B"], 200), &song("Duet", &["Singer A", "Singer C"], 200)));
        // The same artist page counts whatever the name says.
        let linked = |name: &str| Link { name: name.into(), id: Some("UCx".into()) };
        assert!(same_song(&Track { artists: vec![linked("Ray Parker Jr.")], ..video("Ghostbusters", &[], 246) }, &Track { artists: vec![linked("Ray Parker, Jr.")], ..song("Ghostbusters", &[], 240) }));
        // An unlinked credit comes as one name.
        assert!(same_song(&video("Kisi Nazar Ko Tera Intezar", &["Asha Bhosle"], 452), &song("Kisi Nazar Ko Tera Intezar", &["Asha Bhosle | Bhupinder"], 405)));
        assert!(!same_song(&video("Take On Me", &["a"], 244), &song("Take On Me", &["a-ha"], 244)), "only whole names count");
    }

    #[test]
    fn premium_queues_pair_a_music_video_with_its_song() {
        // Trimmed from a Premium account's `next` answer (November 2026).
        let item = |id: &str, title: &str, kind: &str| {
            json!({"playlistPanelVideoRenderer": {"videoId": id, "title": {"runs": [{"text": title}]}, "lengthText": {"runs": [{"text": "3:34"}]},
                "longBylineText": {"runs": [{"text": "Rick Astley"}]},
                "navigationEndpoint": {"watchEndpoint": {"videoId": id, "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": kind}}}}}})
        };
        let wrap = |primary: Value, counterpart: Value| {
            json!({"playlistPanelVideoWrapperRenderer": {"primaryRenderer": primary, "counterpart": [{"counterpartRenderer": counterpart,
                "segmentMap": {"segment": [{"primaryVideoStartTimeMilliseconds": "0", "counterpartVideoStartTimeMilliseconds": "927", "durationMilliseconds": "212500"}]}}]}})
        };
        let v = json!({"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"musicQueueRenderer": {"content": {"playlistPanelRenderer": {"contents": [
            wrap(item("raBobo3GZYA", "Whenever You Need Somebody", "MUSIC_VIDEO_TYPE_ATV"), item("BeyEGebJ1l4", "Whenever You Need Somebody", "MUSIC_VIDEO_TYPE_OMV")),
            wrap(item("dQw4w9WgXcQ", "Never Gonna Give You Up", "MUSIC_VIDEO_TYPE_OMV"), item("lYBUbBu4W08", "Never Gonna Give You Up", "MUSIC_VIDEO_TYPE_ATV")),
        ]}}}}}}]}}}}});
        // Both ways round, for taking a like away.
        let keep = HashSet::new();
        assert_eq!(parse_other_half(&v, "dQw4w9WgXcQ", &keep).as_deref(), Some("lYBUbBu4W08"));
        assert_eq!(parse_other_half(&v, "raBobo3GZYA", &keep).as_deref(), Some("BeyEGebJ1l4"));
        assert_eq!(parse_other_half(&v, "not-in-the-queue", &keep), None);
        assert_eq!(parse_other_half(&json!({}), "dQw4w9WgXcQ", &keep), None);
        // Unliking the remaining uploads must preserve a new rating on either version.
        let keep = HashSet::from(["lYBUbBu4W08".to_owned()]);
        assert_eq!(parse_other_half(&v, "dQw4w9WgXcQ", &keep), None);
        assert_eq!(parse_other_half(&v, "raBobo3GZYA", &keep).as_deref(), Some("BeyEGebJ1l4"));
        let keep = HashSet::from(["BeyEGebJ1l4".to_owned()]);
        assert_eq!(parse_other_half(&v, "raBobo3GZYA", &keep), None);
        let found = parse_paired_song(&v, "dQw4w9WgXcQ").unwrap();
        assert_eq!((found.id.as_str(), found.duration, found.music_video), ("lYBUbBu4W08", Some(214), false));
        // A song's counterpart is its video: no song version of a song.
        assert_eq!(parse_paired_song(&v, "raBobo3GZYA"), None);
        // Not in the queue (or a free account's queue, which has no pairs).
        assert_eq!(parse_paired_song(&v, "BeyEGebJ1l4"), None);
        // A song's music video, lined up with it: the song's start is 0.927 s into the video.
        let found = parse_paired_video(&v, "raBobo3GZYA").unwrap();
        assert_eq!((found.video.id.as_str(), found.video.music_video, found.offset_ms), ("BeyEGebJ1l4", true, 927));
        // A music video's counterpart is its song: no music video of a music video.
        assert_eq!(parse_paired_video(&v, "dQw4w9WgXcQ"), None);
        assert_eq!(parse_paired_video(&v, "not-in-the-queue"), None);
        // Without the map, the two start together.
        let mut bare = v.clone();
        let pair = &mut bare["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]
            ["musicQueueRenderer"]["content"]["playlistPanelRenderer"]["contents"][0]["playlistPanelVideoWrapperRenderer"]["counterpart"][0];
        pair.as_object_mut().unwrap().remove("segmentMap");
        assert_eq!(parse_paired_video(&bare, "raBobo3GZYA").map(|m| m.offset_ms), Some(0));
    }

    #[test]
    fn a_songs_library_toggle_is_read_from_its_menu() {
        let menu = |icon: &str, toggled: bool| {
            json!({"menuRenderer": {"items": [
                {"menuServiceItemRenderer": {"icon": {"iconType": "ADD_TO_REMOTE_QUEUE"}}},
                {"toggleMenuServiceItemRenderer": {"defaultIcon": {"iconType": icon}, "isToggled": toggled,
                    "defaultServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "default"}},
                    "toggledServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "toggled"}}}},
            ]}})
        };
        let toggle = |saved: bool, add: &str, remove: &str| Some(LibraryToggle { saved, add: add.into(), remove: remove.into() });
        // As YouTube Music answers now: the bookmark, toggled when saved.
        assert_eq!(parse_library_toggle(&menu("BOOKMARK_BORDER", false)), toggle(false, "default", "toggled"));
        assert_eq!(parse_library_toggle(&menu("BOOKMARK_BORDER", true)), toggle(true, "default", "toggled"));
        assert_eq!(parse_library_toggle(&menu("BOOKMARK", false)), toggle(true, "toggled", "default"));
        // As it answered before.
        assert_eq!(parse_library_toggle(&menu("LIBRARY_ADD", false)), toggle(false, "default", "toggled"));
        assert_eq!(parse_library_toggle(&menu("LIBRARY_SAVED", false)), toggle(true, "toggled", "default"));
        // Another toggle (Pin to Listen again), or none: the song can't be saved.
        assert_eq!(parse_library_toggle(&menu("KEEP", false)), None);
        assert_eq!(parse_library_toggle(&json!({"menuRenderer": {"items": []}})), None);
    }

    #[test]
    fn a_song_rows_toggle_is_kept_by_its_id() {
        let row = json!({
            "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Song"}]}}}],
            "playlistItemData": {"videoId": "togglerow01"},
            "menu": {"menuRenderer": {"items": [{"toggleMenuServiceItemRenderer": {"defaultIcon": {"iconType": "BOOKMARK_BORDER"}, "isToggled": true,
                "defaultServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "a"}},
                "toggledServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "r"}}}}]}},
        });
        assert!(list_item(&row).is_some());
        assert_eq!(in_library("togglerow01"), Some(true));
        // A row of the same song signed out (no toggle) leaves it.
        let mut signed_out = row.clone();
        signed_out["menu"] = json!({"menuRenderer": {"items": []}});
        list_item(&signed_out);
        assert_eq!(in_library("togglerow01"), Some(true));
        assert_eq!(in_library("nevershown01"), None);
    }

    /// Not that forgetting clears them: the other tests' songs are kept in the same place.
    #[test]
    fn a_song_found_signed_out_can_be_saved_until_its_toggle_says_more() {
        let song = |id: &str| Track { id: id.into(), ..Default::default() };
        let video = Track { video: true, ..song("savablevid1") };
        let upload = Track { artists: vec![Link { name: "Me".into(), id: Some(format!("{UPLOADS}artist_detail1")) }], ..song("savableupl1") };
        let episode = Track { artists: vec![Link { name: "Show".into(), id: Some("MPSPPLshow".into()) }], ..song("savableepi1") };
        assert_eq!(in_library("savable0001"), None);
        // Another account by now.
        note_savable(&[song("savable0001")], || false);
        assert_eq!(in_library("savable0001"), None);
        note_savable(&[song("savable0001"), video, upload, episode], || true);
        assert_eq!(in_library("savable0001"), Some(false));
        for id in ["savablevid1", "savableupl1", "savableepi1"] {
            assert_eq!(in_library(id), None, "{id}");
        }
        // A list that shows it signed in knows better, whichever came first.
        library_toggles().insert("savable0001".into(), LibraryToggle { saved: true, add: "a".into(), remove: "r".into() });
        note_savable(&[song("savable0001")], || true);
        assert_eq!(in_library("savable0001"), Some(true));
    }

    /// A Listen again card's menu, trimmed to what the pin is read from: the bookmark that
    /// saves it, and the `KEEP` toggle that pins it (its own answer, November 2026).
    fn pin_menu(icon: &str, is_toggled: Value) -> Value {
        json!({"menuRenderer": {"items": [
            {"toggleMenuServiceItemRenderer": {"defaultIcon": {"iconType": "BOOKMARK_BORDER"},
                "defaultServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "save"}},
                "toggledServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "remove"}}}},
            {"toggleMenuServiceItemRenderer": {"defaultIcon": {"iconType": icon}, "isToggled": is_toggled,
                "defaultText": {"runs": [{"text": "Pin to Listen again"}]},
                "defaultServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "pin"}},
                "toggledText": {"runs": [{"text": "Unpin from Listen again"}]},
                "toggledServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "unpin"}}}},
        ]}})
    }

    #[test]
    fn a_listen_again_cards_pin_toggle_is_read_from_its_menu() {
        let toggle = |pinned: bool| Some(SpeedDial { pinned, pin: "pin".into(), unpin: "unpin".into() });
        // Not pinned: the pin is the default action, and the menu doesn't say `isToggled`.
        assert_eq!(parse_speed_dial(&pin_menu("KEEP", Value::Null)), toggle(false));
        assert_eq!(parse_speed_dial(&pin_menu("KEEP", json!(false))), toggle(false));
        assert_eq!(parse_speed_dial(&pin_menu("KEEP", json!(true))), toggle(true));
        // Pinned already, with Unpin as the default action.
        assert_eq!(parse_speed_dial(&pin_menu("KEEP_OFF", Value::Null)), Some(SpeedDial { pinned: true, pin: "unpin".into(), unpin: "pin".into() }));
        // The bookmark that saves it to the library isn't the pin.
        let bookmark = json!({"menuRenderer": {"items": [{"toggleMenuServiceItemRenderer": {"defaultIcon": {"iconType": "BOOKMARK_BORDER"},
            "defaultServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "save"}},
            "toggledServiceEndpoint": {"feedbackEndpoint": {"feedbackToken": "remove"}}}}]}});
        assert_eq!(parse_speed_dial(&bookmark), None);
        assert_eq!(parse_speed_dial(&json!({"menuRenderer": {"items": []}})), None);
    }

    #[test]
    fn only_a_card_whose_menu_carries_the_pin_toggle_offers_it() {
        let card = |title: &str, nav: Value, menu: Value| json!({"title": {"runs": [{"text": title}]}, "navigationEndpoint": nav, "menu": menu});
        let song = json!({"watchEndpoint": {"videoId": "speedpin001"}});
        let artist = json!({"browseEndpoint": {"browseId": "UCspeedpin01",
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}}}});
        two_row(&card("Pinned song", song.clone(), pin_menu("KEEP", Value::Null))).unwrap();
        two_row(&card("Pinned artist", artist.clone(), pin_menu("KEEP", json!(true)))).unwrap();
        assert_eq!(speed_dial(&Target::Song(Track { id: "speedpin001".into(), ..Default::default() })), Some(false));
        assert_eq!(speed_dial(&Target::Artist("UCspeedpin01".into())), Some(true));
        assert_eq!(speed_dial_song("speedpin001"), Some(false));
        // A card without the toggle, or a song that never had one, offers no pin.
        two_row(&card("No pin", song, pin_menu("BOOKMARK_BORDER", json!(true)))).unwrap();
        assert_eq!(speed_dial(&Target::Artist("UCspeedpin02".into())), None);
        assert_eq!(speed_dial_song("speedpin002"), None);
        assert_eq!(speed_dial(&Target::Album("MPREb_nopin".into())), None);
    }

    /// Not interested in a Home item's menu, after the pin toggle and before the artist's own
    /// entry, with the Undo its toast carries.
    fn not_interested_items(token: &str) -> Value {
        let mut items = pin_menu("KEEP", Value::Null)["menuRenderer"]["items"].take();
        items.as_array_mut().unwrap().extend([
            json!({"menuServiceItemRenderer": {"icon": {"iconType": "NOT_INTERESTED"}, "text": {"runs": [{"text": "Kein Interesse"}]},
                "serviceEndpoint": {"feedbackEndpoint": {"feedbackToken": token, "actions": [{"openPopupAction": {"popup": {"notificationActionRenderer": {
                    "actionButton": {"buttonRenderer": {"command": {"feedbackEndpoint": {"feedbackToken": "undo"}}}}}}}}]}}}}),
            json!({"menuServiceItemRenderer": {"icon": {"iconType": "REMOVE_CIRCLE"},
                "serviceEndpoint": {"feedbackEndpoint": {"feedbackToken": "artist"}}}}),
        ]);
        items
    }

    #[test]
    fn not_interested_is_told_by_its_icon_among_a_menus_items() {
        assert_eq!(not_interested_token(&not_interested_items("tok")).as_deref(), Some("tok"));
        // Neither the pin, the bookmark nor the artist's entry is it.
        assert_eq!(not_interested_token(&pin_menu("KEEP", Value::Null)["menuRenderer"]["items"]), None);
        let mut others = not_interested_items("tok");
        others.as_array_mut().unwrap().remove(2);
        assert_eq!(not_interested_token(&others), None);
        // One without a token does nothing, so it isn't offered.
        assert_eq!(not_interested_token(&json!([{"menuServiceItemRenderer": {"icon": {"iconType": "NOT_INTERESTED"}}}])), None);
        assert_eq!(not_interested_token(&Value::Null), None);
    }

    #[test]
    fn a_home_shelf_keeps_not_interested_for_the_items_that_carry_it() {
        let carousel = |items: Value| json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Shelf"}]}}}, "contents": items}});
        let menu = |token: &str| json!({"menuRenderer": {"items": not_interested_items(token)}});
        let page = |id: &str, kind: &str| json!({"browseEndpoint": {"browseId": id,
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": kind}}}});
        let card = |nav: Value, menu: Value| json!({"musicTwoRowItemRenderer": {"title": {"runs": [{"text": "Card"}]}, "navigationEndpoint": nav, "menu": menu}});
        let parsed = shelf(&carousel(json!([
            card(page("VLPLother", "MUSIC_PAGE_TYPE_PLAYLIST"), menu("playlist")),
            card(page("MPREb_a", "MUSIC_PAGE_TYPE_ALBUM"), menu("album")),
            card(page("UCa", "MUSIC_PAGE_TYPE_ARTIST"), menu("artist card")),
            card(json!({"watchEndpoint": {"videoId": "songcard001"}}), menu("song")),
            // Your own playlist's menu has no such entry.
            card(page("VLPLown", "MUSIC_PAGE_TYPE_PLAYLIST"), pin_menu("KEEP", Value::Null)),
        ])), true).unwrap();
        let token = |t: Target| parsed.not_interested.get(&target_key(&t)).map(String::as_str);
        assert_eq!(token(Target::Playlist("PLother".into())), Some("playlist"));
        assert_eq!(token(Target::Album("MPREb_a".into())), Some("album"));
        assert_eq!(token(Target::Artist("UCa".into())), Some("artist card"));
        assert_eq!(token(Target::Song(Track { id: "songcard001".into(), ..Default::default() })), Some("song"));
        assert_eq!(token(Target::Playlist("PLown".into())), None);
        assert_eq!(parsed.not_interested.len(), 4);
        // The account's, so not in the Home kept on disk.
        let kept: Shelf = serde_json::from_str(&serde_json::to_string(&parsed).unwrap()).unwrap();
        assert!(kept.not_interested.is_empty());

        // Quick picks' rows.
        let mut r = row(QUICK_PICK);
        r["menu"] = menu("row");
        let id = list_item(&r).unwrap().id;
        let picks = shelf(&carousel(json!([{"musicResponsiveListItemRenderer": r}])), true).unwrap();
        assert_eq!(picks.not_interested.get(&format!("v:{id}")).map(String::as_str), Some("row"));

        // The Speed dial's lockups, whose menu is a popup behind their ⋮.
        let grid = json!({"contents": [{"lockupViewModel": {
            "contentType": "LOCKUP_CONTENT_TYPE_SPEED_DIAL",
            "metadata": {"lockupMetadataViewModel": {"title": {"content": "Mix"}, "menuButton": {"buttonViewModel": {"onTap": {"innertubeCommand": {
                "openPopupAction": {"popup": {"menuPopupRenderer": {"items": not_interested_items("lockup")}}}}}}}}},
            "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchPlaylistEndpoint": {"playlistId": "RD1"}}}}}
        }}]});
        assert_eq!(grid_shelf(&grid, true).unwrap().not_interested.get("p:RD1").map(String::as_str), Some("lockup"));
    }

    #[test]
    fn the_music_video_of_a_song_is_found_by_a_sure_match_only() {
        let song_of = song("Take On Me", &["a-ha"], 226);
        let official = video("a-ha - Take On Me (Official Video) [4K]", &["a-ha"], 244);
        let not_official = Track { music_video: false, video: true, ..official.clone() };
        assert_eq!(sure_video(&song_of, vec![not_official.clone(), official.clone()]).map(|v| v.id), Some(official.id.clone()));
        // A fan's upload of the same song isn't its music video.
        assert_eq!(sure_video(&song_of, vec![not_official]), None);
        // Nor is a live video, another song's, or one past the first few hits.
        assert_eq!(sure_video(&song_of, vec![video("Take On Me (Live From MTV Unplugged)", &["a-ha"], 240)]), None);
        assert_eq!(sure_video(&song_of, vec![video("The Sun Always Shines on T.V.", &["a-ha"], 300)]), None);
        let others = (0..5).map(|i| video(&format!("Other {i}"), &["a-ha"], 244));
        assert_eq!(sure_video(&song_of, others.chain([official]).collect()), None);
        // Everyone on the video is on the song too.
        assert_eq!(sure_video(&song("Duet", &["Singer A"], 200), vec![video("Duet", &["Singer A", "Singer B"], 200)]), None);
        assert!(sure_video(&song("Duet", &["Singer A", "Singer B"], 200), vec![video("Duet", &["Singer A"], 200)]).is_some());
    }

    #[test]
    fn a_radio_is_its_songs_or_its_videos_when_it_has_only_those() {
        let t = |id: &str| Track { id: id.into(), title: id.into(), artists: Vec::new(), ..Default::default() };
        let ids = |items: &[(Track, bool)]| radio_tracks(items, false).map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&[(t("a"), false), (t("v"), true), (t("b"), false)]), ["a", "b"]);
        // A music video's radio: music videos only, kept rather than nothing.
        assert_eq!(ids(&[(t("v1"), true), (t("v2"), true)]), ["v1", "v2"]);
        assert!(ids(&[]).is_empty());
        // A chip's mix keeps its videos among the songs. All's is the song's radio, and an
        // album's or a playlist's own isn't a chip's.
        assert_eq!(radio_tracks(&[(t("a"), false), (t("v"), true)], true).count(), 2);
        assert!(is_chip_mix("RDATiXvdQw4w9WgXcQ") && !is_chip_mix("RDAMVMdQw4w9WgXcQ") && !is_chip_mix("RDAMPLPL1"));
    }

    #[test]
    fn a_move_names_the_entry_after_it_except_at_the_end() {
        assert_eq!(move_action("a", Some("b")), json!({"action": "ACTION_MOVE_VIDEO_BEFORE", "setVideoId": "a", "movedSetVideoIdSuccessor": "b"}));
        assert_eq!(move_action("a", None), json!({"action": "ACTION_MOVE_VIDEO_BEFORE", "setVideoId": "a"}));
    }

    #[test]
    fn list_rows_say_whether_they_are_music_videos() {
        let row = |kind: &str| list_item(&album_row("x", "Song", kind)["musicResponsiveListItemRenderer"]).unwrap().music_video;
        assert!(row("MUSIC_VIDEO_TYPE_OMV"));
        assert!(!row("MUSIC_VIDEO_TYPE_ATV"));
        // User uploads and covers have no song version to look for.
        assert!(!row("MUSIC_VIDEO_TYPE_UGC"));
        // They're still videos to show.
        let video = |kind: &str| list_item(&album_row("x", "Song", kind)["musicResponsiveListItemRenderer"]).unwrap().video;
        assert!(video("MUSIC_VIDEO_TYPE_OMV") && video("MUSIC_VIDEO_TYPE_UGC") && !video("MUSIC_VIDEO_TYPE_ATV"));
    }

    #[test]
    fn explicit_songs_are_marked_in_rows_radio_and_cards() {
        let badge = |icon: &str| json!([{"musicInlineBadgeRenderer": {"icon": {"iconType": icon}}}]);
        let mut r = album_row("x", "Song", "MUSIC_VIDEO_TYPE_ATV")["musicResponsiveListItemRenderer"].clone();
        assert!(!list_item(&r).unwrap().explicit);
        r["badges"] = badge("MUSIC_EXPLICIT_BADGE");
        assert!(list_item(&r).unwrap().explicit);
        // Another badge isn't it.
        r["badges"] = badge("OFFLINE_PIN");
        assert!(!list_item(&r).unwrap().explicit);
        let mut p = serde_json::from_str::<Value>(PANEL_ITEM).unwrap()["playlistPanelVideoRenderer"].clone();
        assert!(!panel_item(&p).unwrap().explicit);
        p["badges"] = badge("MUSIC_EXPLICIT_BADGE");
        assert!(panel_item(&p).unwrap().explicit);
        let card = json!({"title": {"runs": [{"text": "Song"}]}, "navigationEndpoint": {"watchEndpoint": {"videoId": "x"}}, "subtitleBadges": badge("MUSIC_EXPLICIT_BADGE")});
        assert!(matches!(two_row(&card).unwrap().target, Target::Song(t) if t.explicit));
    }

    #[test]
    fn an_albums_header_has_its_own_explicit_badge() {
        let mut page = album_page(&[("song", "Track", "MUSIC_VIDEO_TYPE_ATV")]);
        assert!(!parse_album(&page, "MPREb_album").unwrap().0.album_explicit);
        page["contents"]["twoColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]
            ["sectionListRenderer"]["contents"][0]["musicResponsiveHeaderRenderer"]["subtitleBadge"] =
            json!([{"musicInlineBadgeRenderer": {"icon": {"iconType": "MUSIC_EXPLICIT_BADGE"}}}]);
        assert!(parse_album(&page, "MPREb_album").unwrap().0.album_explicit);
    }

    #[test]
    fn explicit_albums_are_marked_in_cards_and_rows() {
        let nav = |kind: &str| json!({"browseEndpoint": {"browseId": "MPREbALBUM", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": kind}}}});
        let badge = |icon: &str| json!([{"musicInlineBadgeRenderer": {"icon": {"iconType": icon}}}]);
        let mut card = json!({"title": {"runs": [{"text": "Album"}]}, "navigationEndpoint": nav("MUSIC_PAGE_TYPE_ALBUM")});
        assert!(!two_row(&card).unwrap().album_explicit);
        card["subtitleBadges"] = badge("MUSIC_EXPLICIT_BADGE");
        assert!(two_row(&card).unwrap().album_explicit);
        card["onTap"] = nav("MUSIC_PAGE_TYPE_ALBUM");
        assert!(top_card(&card).unwrap().album_explicit);
        card["subtitleBadges"] = badge("OFFLINE_PIN");
        assert!(!two_row(&card).unwrap().album_explicit);
        card["subtitleBadges"] = badge("MUSIC_EXPLICIT_BADGE");
        card["navigationEndpoint"] = nav("MUSIC_PAGE_TYPE_PLAYLIST");
        assert!(!two_row(&card).unwrap().album_explicit);
        let mut row = json!({"navigationEndpoint": nav("MUSIC_PAGE_TYPE_ALBUM"), "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Album"}]}}}]});
        assert!(!list_card(&row).unwrap().album_explicit);
        row["badges"] = badge("MUSIC_EXPLICIT_BADGE");
        assert!(list_card(&row).unwrap().album_explicit);
        let mut lockup = json!({
            "metadata": {"lockupMetadataViewModel": {"title": {"content": "Album"}}},
            "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": nav("MUSIC_PAGE_TYPE_ALBUM")}}}
        });
        assert!(!lockup_card(&lockup).unwrap().album_explicit);
        lockup["metadata"]["lockupMetadataViewModel"]["metadata"] = json!({"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [{"badge": {"icon": {"iconType": "MUSIC_EXPLICIT_BADGE"}}}]}]}});
        let card = lockup_card(&lockup).unwrap();
        assert!(card.album_explicit);
        let mut saved = serde_json::to_value(&card).unwrap();
        saved.as_object_mut().unwrap().remove("album_explicit");
        let old = serde_json::from_value::<Card>(saved).unwrap();
        assert!(!old.album_explicit);
        assert!(serde_json::to_value(old).unwrap().get("album_explicit").is_none());
    }

    #[test]
    fn live_and_station_badges_are_parsed_from_rows_panel_and_cards() {
        let live_badge_json = |label: &str| json!([{"liveBadgeRenderer": {"label": {"runs": [{"text": label}]}}}]);
        let mut r = serde_json::from_str::<Value>(PLAYLIST_ROW).unwrap()["musicResponsiveListItemRenderer"].clone();
        assert_eq!(list_item(&r).unwrap().live, None);
        r["badges"] = live_badge_json("Live");
        assert_eq!(list_item(&r).unwrap().live, Some(crate::model::LiveKind::Live));
        r["badges"] = live_badge_json("STATION");
        assert_eq!(list_item(&r).unwrap().live, Some(crate::model::LiveKind::Station));
        r["badges"] = live_badge_json("STASIUN");
        assert_eq!(list_item(&r).unwrap().live, Some(crate::model::LiveKind::Station));
        r["badges"] = live_badge_json("Estación");
        assert_eq!(list_item(&r).unwrap().live, Some(crate::model::LiveKind::Station));
        r["badges"] = live_badge_json("Estação");
        assert_eq!(list_item(&r).unwrap().live, Some(crate::model::LiveKind::Station));

        let mut p = serde_json::from_str::<Value>(PANEL_ITEM).unwrap()["playlistPanelVideoRenderer"].clone();
        assert_eq!(panel_item(&p).unwrap().live, None);
        p["badges"] = live_badge_json("STATION");
        assert_eq!(panel_item(&p).unwrap().live, Some(crate::model::LiveKind::Station));

        let card = json!({"title": {"runs": [{"text": "Radio"}]}, "navigationEndpoint": {"watchEndpoint": {"videoId": "x"}}, "subtitleBadges": live_badge_json("Live")});
        assert!(matches!(two_row(&card).unwrap().target, Target::Song(t) if t.live == Some(crate::model::LiveKind::Live)));

        let top = json!({
            "title": {"runs": [{"text": "the olivia rodrigo station"}]},
            "onTap": {"watchEndpoint": {"videoId": "liqwjH623lA"}},
            "subtitle": {"runs": [{"text": "Olivia Rodrigo"}]},
            "subtitleBadges": live_badge_json("STATION"),
        });
        assert!(matches!(top_card(&top).unwrap().target, Target::Song(t) if t.live == Some(crate::model::LiveKind::Station)));
    }

    #[test]
    fn filter_artist_stations_keeps_only_artists_own_live_items_with_stations_first() {
        let mk = |id: &str, artist_id: &str, live: Option<crate::model::LiveKind>| Track {
            id: id.into(),
            artists: vec![Link { name: "A".into(), id: Some(artist_id.into()) }],
            live,
            ..Track::default()
        };
        let got = filter_artist_stations(
            [
                mk("non-live", "UCme", None),
                mk("other-station", "UCother", Some(crate::model::LiveKind::Station)),
                mk("my-live", "UCme", Some(crate::model::LiveKind::Live)),
                mk("my-station", "UCme", Some(crate::model::LiveKind::Station)),
                mk("my-station", "UCme", Some(crate::model::LiveKind::Station)),
            ],
            "UCme",
        );
        let ids: Vec<&str> = got.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["my-station", "my-live"]);
    }

    /// Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::artist_stations_live --exact --nocapture`
    #[tokio::test]
    #[ignore]
    async fn artist_stations_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-artist-stations-test"));
        for (id, name, expect_id) in [
            ("UCy3zgWom-5AGypGX_FVTKpg", "Olivia Rodrigo", Some("liqwjH623lA")),
            ("UCoUM-UJ7rirJYP8CQ0EIaHA", "Bruno Mars", Some("4J41KdZ3JR8")),
        ] {
            let got = artist_stations(&api, id, name).await.unwrap();
            println!("{name}: {:?}", got.iter().map(|t| (&t.id, &t.title, t.live)).collect::<Vec<_>>());
            if let Some(want) = expect_id {
                assert!(got.iter().any(|t| t.id == want && t.live == Some(crate::model::LiveKind::Station)), "{name} missing {want}: {got:?}");
            }
        }
        let fan_only = artist_stations(&api, "UC0VOyT2OCBKdQhF3BAbZ-1g", "Ariana Grande").await.unwrap();
        assert!(fan_only.is_empty(), "third-party fan station leaked: {fan_only:?}");
    }

    /// What leads a few signed-out searches, as answered. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::search_lead_live --exact --nocapture`
    #[tokio::test]
    #[ignore]
    async fn search_lead_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-album-songs-test"));
        for q in ["dark side of the moon", "daft punk", "blinding lights", "daft pnuk harder beter"] {
            let lead = search_lead(&api, q, false).await.unwrap();
            let top = lead.top.expect("no top result");
            println!("{q}: {:?} ({}) -> {:?}; spelling {:?}", top.title, top.subtitle, std::mem::discriminant(&top.target), lead.spelling);
            let titles = |cards: &[Card]| cards.iter().map(|c| c.title.as_str()).collect::<Vec<_>>().join(" | ");
            println!("  artists: {}\n  albums: {}\n  playlists: {}", titles(&lead.artists), titles(&lead.albums), titles(&lead.playlists));
        }
    }

    /// A signed-out search for the songs of a few music videos. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::searched_song_live --exact --nocapture`
    #[tokio::test]
    #[ignore]
    async fn searched_song_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-album-songs-test"));
        for v in [
            video("Never Gonna Give You Up", &["Rick Astley"], 214),
            video("Take On Me (Official Video)", &["a-ha"], 244),
            video("Kisi Nazar Ko Tera Intezar", &["Asha Bhosle"], 452),
            video("Bad Guy", &["Billie Eilish"], 207),
        ] {
            let found = searched_song(&api, &v, false).await.unwrap();
            println!("{} -> {:?}", v.title, found.as_ref().map(|s| (&s.id, &s.title, s.artist_line(), s.duration)));
        }
    }

    /// A song card names its artists but not its album: the album is in its menu's Go to
    /// album, as signed-in Home sends it.
    #[test]
    fn a_song_card_takes_its_album_from_its_menu() {
        let nav = |text: &str, id: &str, page: &str| json!({"menuNavigationItemRenderer": {"text": {"runs": [{"text": text}]},
            "navigationEndpoint": {"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": page}}}}}});
        let mut card = json!({"title": {"runs": [{"text": "Dragonborn"}]}, "subtitle": {"runs": [{"text": "Song"}, {"text": " • "}, {"text": "Some Artist"}]},
            "navigationEndpoint": {"watchEndpoint": {"videoId": "x"}},
            "menu": {"menuRenderer": {"items": [
                {"menuNavigationItemRenderer": {"text": {"runs": [{"text": "Start mix"}]}, "navigationEndpoint": {"watchEndpoint": {"videoId": "x"}}}},
                nav("Go to album", "MPREb_D32wLKu0KkV", "MUSIC_PAGE_TYPE_ALBUM"),
                nav("Go to artist", "UCX2o_n4Jq2zLqlKDGga2ANw", "MUSIC_PAGE_TYPE_ARTIST"),
                nav("View song credits", "MPTCrjFF6Jzb0A4", "MUSIC_PAGE_TYPE_TRACK_CREDITS"),
            ]}}});
        let c = two_row(&card).unwrap();
        assert_eq!(c.album.as_deref(), Some("MPREb_D32wLKu0KkV"));
        // The song itself still names no album: there's no name for it.
        assert!(matches!(&c.target, Target::Song(t) if t.album.is_none()));
        // A video's menu has no Go to album.
        card["menu"]["menuRenderer"]["items"].as_array_mut().unwrap().remove(1);
        assert_eq!(two_row(&card).unwrap().album, None);
    }

    /// An album item with no id, or an empty one, doesn't hide a good one after it.
    #[test]
    fn a_menu_album_skips_a_broken_album_item() {
        let album = |id: Value| json!({"menuNavigationItemRenderer": {"navigationEndpoint": {"browseEndpoint": {"browseId": id,
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}}}}}});
        let menu = |items: Vec<Value>| json!({"menuRenderer": {"items": items}});
        assert_eq!(menu_album(&menu(vec![album(json!("")), album(json!("MPREb_good"))])).as_deref(), Some("MPREb_good"));
        assert_eq!(menu_album(&menu(vec![album(Value::Null), album(json!("MPREb_good"))])).as_deref(), Some("MPREb_good"));
        assert_eq!(menu_album(&menu(vec![album(json!(""))])), None);
    }

    /// A signed-out search for the music videos of a few songs. Run alone:
    /// `cargo test --bin ytm-rs -- --ignored ytm::tests::searched_video_live --exact --nocapture`
    #[tokio::test]
    #[ignore]
    async fn searched_video_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-album-songs-test"));
        for s in [
            song("Never Gonna Give You Up", &["Rick Astley"], 214),
            song("Take On Me", &["a-ha"], 226),
            song("bad guy", &["Billie Eilish"], 195),
            song("Bohemian Rhapsody", &["Queen"], 355),
        ] {
            let found = searched_video(&api, &s).await.unwrap();
            println!("{} -> {:?}", s.title, found.as_ref().map(|v| (&v.id, &v.title, v.artist_line(), v.duration)));
        }
    }

    fn suggestion_row(id: &str) -> Value {
        json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": format!("Song {id}"), "navigationEndpoint": {"watchEndpoint": {"videoId": id}}}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Some Artist"}]}}},
            ],
            "playlistItemData": {"videoId": id},
        }})
    }

    fn playlist_page(header: Option<&str>) -> Value {
        let head = header.map_or(json!({}), |h| json!({h: {}}));
        json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [head]}}}}],
            "secondaryContents": {"sectionListRenderer": {"continuations": [{"nextContinuationData": {"continuation": "SECTIONS"}}]}},
        }}})
    }

    #[test]
    fn only_your_own_playlist_names_a_suggestions_token() {
        let own = playlist_page(Some("musicEditablePlaylistDetailHeaderRenderer"));
        assert_eq!(suggestions_token(&own).as_deref(), Some("SECTIONS"));
        assert_eq!(suggestions_token(&playlist_page(Some("musicResponsiveHeaderRenderer"))), None);
    }

    #[test]
    fn your_own_playlist_page_keeps_its_suggestions_token_apart_from_its_next_page() {
        let page = |header: Value| {
            json!({"contents": {"twoColumnBrowseResultsRenderer": {
                "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [header]}}}}],
                "secondaryContents": {"sectionListRenderer": {
                    "contents": [{"musicPlaylistShelfRenderer": {"contents": [
                        serde_json::from_str::<Value>(PLAYLIST_ROW).unwrap(),
                        {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "NEXT"}}}}
                    ]}}],
                    "continuations": [{"nextContinuationData": {"continuation": "SECTIONS"}}],
                }},
            }}})
        };
        let head = json!({"musicResponsiveHeaderRenderer": {"title": {"runs": [{"text": "Mine"}]}}});
        let (own, next, _) = parse_playlist(&page(json!({"musicEditablePlaylistDetailHeaderRenderer": {"header": head.clone()}})), "PLx").unwrap();
        assert!(own.owned);
        assert_eq!(own.suggestions_token.as_deref(), Some("SECTIONS"));
        assert_eq!(next.as_deref(), Some("NEXT"), "the songs' next page is another token");
        // Someone else's playlist: no suggestions to ask for, whatever its page holds.
        let (theirs, _, _) = parse_playlist(&page(head), "PLx").unwrap();
        assert!(!theirs.owned && theirs.suggestions_token.is_none());
    }

    #[test]
    fn suggestions_shelf_gives_its_songs_and_the_reload_token() {
        let empty = json!([{"musicShelfRenderer": {"contents": [], "continuations": [{"reloadContinuationData": {"continuation": "RELOAD1"}}]}}]);
        let first = parse_suggested_section(&empty);
        assert!(first.tracks.is_empty());
        assert_eq!(first.next.as_deref(), Some("RELOAD1"));

        let grey = json!({"musicResponsiveListItemRenderer": {"musicItemRendererDisplayPolicy": "MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT"}});
        let batch = json!({"contents": [suggestion_row("aaaaaaaaaaa"), grey, suggestion_row("bbbbbbbbbbb")], "continuations": [{"reloadContinuationData": {"continuation": "RELOAD2"}}]});
        let got = suggested_songs(&batch);
        let ids: Vec<&str> = got.tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["aaaaaaaaaaa", "bbbbbbbbbbb"]);
        assert_eq!(got.next.as_deref(), Some("RELOAD2"));
    }
}

#[cfg(test)]
mod podcast_tests {
    use super::*;

    fn show_run(name: &str, id: &str) -> Value {
        json!({"text": name, "navigationEndpoint": {"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE"}}}}})
    }

    #[test]
    fn episodes_read_like_songs_by_their_show() {
        let r = json!({
            "title": {"runs": [{"text": "The Good Show"}]},
            "secondTitle": {"runs": [show_run("Radiolab", "MPSPPL1")]},
            "onTap": {"watchEndpoint": {"videoId": "gjhnOKvSeXA"}},
            "playbackProgress": {"musicPlaybackProgressRenderer": {"durationText": {"runs": [{"text": " • "}, {"text": "1 hr 3 min"}]}}},
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "u", "width": 120, "height": 120}]}}},
        });
        let t = episode(&r).unwrap();
        assert_eq!((t.id.as_str(), t.title.as_str(), t.duration), ("gjhnOKvSeXA", "The Good Show", Some(3780)));
        assert_eq!(t.artists, [Link { name: "Radiolab".into(), id: Some("MPSPPL1".into()) }]);
        assert_eq!(t.thumbs.len(), 1);
        assert!(is_episode(&t));
        assert!(!is_episode(&Track { artists: vec![Link { name: "New Order".into(), id: Some("UC1".into()) }], ..t.clone() }));
        // Nothing to play: not an episode.
        assert!(episode(&json!({"title": {"runs": [{"text": "x"}]}})).is_none());
    }

    /// A show's own page names it in the header only, and its rows have no `secondTitle`.
    #[test]
    fn a_shows_own_page_names_it_on_every_episode() {
        let row = |id: &str| json!({"musicMultiRowListItemRenderer": {
            "title": {"runs": [{"text": "The Good Show"}]},
            "subtitle": {"runs": [{"text": "2d ago"}]},
            "onTap": {"watchEndpoint": {"videoId": id}},
            "playbackProgress": {"musicPlaybackProgressRenderer": {"durationText": {"runs": [{"text": "49 min"}]}}},
        }});
        let page = json!({"contents": {"twoColumnBrowseResultsRenderer": {
            "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [{"musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "Radiolab"}]},
                "straplineTextOne": {"runs": [{"text": "WNYC Studios", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC1"}}}]},
            }}]}}}}],
            "secondaryContents": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {
                "contents": [row("aaaaaaaaaaa"), row("bbbbbbbbbbb")],
                "continuations": [{"nextContinuationData": {"continuation": "NEXT"}}],
            }}]}},
        }}});
        let radiolab = Link { name: "Radiolab".into(), id: Some("MPSPPL1".into()) };
        let (c, token, _) = parse_playlist(&page, "MPSPPL1").unwrap();
        assert_eq!((c.tracks.len(), token.as_deref()), (2, Some("NEXT")));
        assert!(c.tracks.iter().all(|t| t.artists == [radiolab.clone()] && is_episode(t)));
        assert_eq!(c.artists[0].name, "WNYC Studios", "the page is still by its channel");
        // The later pages have no header: the show comes from the first one.
        let shelf = json!({"continuationContents": {"musicShelfContinuation": {"contents": [row("ccccccccccc")]}}});
        let items = json!({"onResponseReceivedActions": [{"appendContinuationItemsAction": {"continuationItems": [row("ccccccccccc")]}}]});
        for more in [shelf, items] {
            let (tracks, ..) = playlist_continuation(&more, c.show().as_ref()).unwrap();
            assert_eq!(tracks.iter().map(|t| t.artists.clone()).collect::<Vec<_>>(), [[radiolab.clone()]]);
            assert!(is_episode(&tracks[0]));
        }
        // An ordinary playlist isn't who its rows are by.
        let (c, ..) = parse_playlist(&page, "PL1").unwrap();
        assert_eq!((c.show(), c.tracks.len()), (None, 2));
        assert!(c.tracks.iter().all(|t| t.artists.is_empty()));
    }

    #[test]
    fn an_episode_in_a_playlist_is_by_its_show() {
        let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let dated = json!([{"text": "2d ago"}, {"text": " • "}, show_run("Radiolab", "MPSPPL1")]);
        for by in [json!([show_run("Radiolab", "MPSPPL1")]), dated] {
            let r = json!({
                "playlistItemData": {"videoId": "xjZ31IKfu4Q"},
                "flexColumns": [col(json!([{"text": "The Buried Bodies Case"}])), col(by), col(json!([{"text": "Dec 19, 2026"}]))],
            });
            let t = list_item(&r).unwrap();
            assert_eq!(t.artists, [Link { name: "Radiolab".into(), id: Some("MPSPPL1".into()) }]);
            assert!(is_episode(&t));
            assert_eq!((t.album, t.plays), (None, None));
        }
    }

    #[test]
    fn an_episodes_card_names_its_show() {
        let radiolab = [Link { name: "Radiolab".into(), id: Some("MPSPPL1".into()) }];
        let watch = json!({"watchEndpoint": {"videoId": "xjZ31IKfu4Q"}});
        let title = json!({"runs": [{"text": "The Buried Bodies Case"}]});
        let sub = json!({"runs": [{"text": "Episode"}, {"text": " • "}, show_run("Radiolab", "MPSPPL1")]});
        let card = two_row(&json!({"title": title, "subtitle": sub, "navigationEndpoint": watch})).unwrap();
        let top = top_card(&json!({"title": title, "subtitle": sub, "onTap": watch})).unwrap();
        for c in [card, top] {
            assert_eq!(c.links, radiolab);
            assert!(matches!(c.target, Target::Song(t) if t.artists == radiolab && is_episode(&t)));
        }
    }

    #[test]
    fn an_episode_in_the_queue_keeps_its_show() {
        let r = json!({
            "videoId": "kTLtj4DGwug",
            "title": {"runs": [{"text": "The Almost Perfect Match"}]},
            "longBylineText": {"runs": [show_run("Radiolab", "MPSPPL1"), {"text": " • "}, {"text": "2025"}]},
        });
        let t = panel_item(&r).unwrap();
        assert_eq!(t.artists, [Link { name: "Radiolab".into(), id: Some("MPSPPL1".into()) }]);
        assert!(is_episode(&t));
    }

    #[test]
    fn a_search_episode_is_by_its_show_not_its_date() {
        let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let r = json!({
            "playlistItemData": {"videoId": "xjZ31IKfu4Q"},
            "flexColumns": [col(json!([{"text": "The Buried Bodies Case"}])), col(json!([{"text": "2d ago"}, {"text": " • "}, show_run("Radiolab", "MPSPPL1")]))],
        });
        let t = episode_row(&r).unwrap();
        assert_eq!(t.title, "The Buried Bodies Case");
        assert_eq!(t.artists, [Link { name: "Radiolab".into(), id: Some("MPSPPL1".into()) }]);
    }

    #[test]
    fn a_search_episode_dated_has_no_plays() {
        let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let r = json!({
            "playlistItemData": {"videoId": "xjZ31IKfu4Q"},
            "flexColumns": [col(json!([{"text": "The Buried Bodies Case"}])), col(json!([{"text": "Episode"}, {"text": " • "}, {"text": "Dec 28, 2025"}, {"text": " • "}, show_run("Radiolab", "MPSPPL1")]))],
        });
        assert_eq!(list_item(&r).unwrap().plays, None);
        let t = episode_row(&r).unwrap();
        assert_eq!((t.plays, t.artists.len()), (None, 1));
        // A date in any language holds more than one number; a count holds one.
        for date in ["Dec 28, 2025", "2025/12/28", "28.12.2025", "2025年12月28日", "28 déc. 2025"] {
            assert_eq!(lone_count(date), None, "{date}");
        }
        assert_eq!(lone_count("再生回数 966万 回"), Some(9_660_000));
        assert_eq!(lone_count("1,2 Mio. Aufrufe"), Some(1_200_000));
    }

    #[test]
    fn spoken_lengths() {
        assert_eq!(spoken_duration("3 hr 36 min"), Some(12_960));
        assert_eq!(spoken_duration("49 min"), Some(2_940));
        assert_eq!(spoken_duration("1 hr"), Some(3_600));
        assert_eq!(spoken_duration("45 sec"), Some(45));
        assert_eq!(spoken_duration(" • "), None);
        assert_eq!(spoken_duration("Aug 19"), None);
        assert_eq!(spoken_duration("1193047 hr"), None);
        assert_eq!(spoken_duration("1193046 hr 29 min"), None);
        assert_eq!(spoken_duration("1 hr 30"), None);
        assert_eq!(spoken_duration("1 hr junk"), None);
    }

    #[test]
    fn a_show_is_saved_and_shared_by_its_playlist_id() {
        assert_eq!(list_id("MPSPPLLHAUHF-RPhlA7"), "PLLHAUHF-RPhlA7");
        assert_eq!(list_id("PLabc"), "PLabc");
        assert_eq!(list_id("LM"), "LM");
    }

    /// Signed out: Home's Podcasts feed, a search for shows and episodes, and a show's
    /// page with its second page. Alone (it switches podcasts on for the process):
    /// `cargo test -- --ignored podcasts_live --nocapture`
    #[tokio::test]
    #[ignore]
    async fn podcasts_live() {
        set_podcasts(true);
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-podcasts-test"));
        let page = home(&api, None, false, false).await.unwrap();
        let chip = page.chips.iter().find(|c| c.title == "Podcasts").expect("no Podcasts chip on Home");
        let feed = home(&api, chip.params.as_deref(), false, false).await.unwrap();
        let episodes: usize = feed.shelves.iter().map(|s| if let ShelfKind::Songs { tracks, .. } = &s.kind { tracks.len() } else { 0 }).sum();
        println!("podcasts feed: {} shelves, {episodes} episodes", feed.shelves.len());
        assert!(episodes > 0, "no episodes in Home's Podcasts feed");
        let shows = search_cards(&api, "radiolab", Filter::Podcasts, false).await.unwrap();
        let eps = search_episodes(&api, "radiolab", false).await.unwrap();
        println!("search: {} shows, {} episodes; first {:?} / {:?} by {:?}", shows.len(), eps.len(), shows.first().map(|c| &c.title), eps.first().map(|t| &t.title), eps.first().map(Track::artist_line));
        assert!(!eps.is_empty() && eps.iter().all(|t| t.artists.iter().all(|a| a.id.as_deref().is_some_and(|id| id.starts_with(SHOW_PREFIX)))));
        let Some(Target::Playlist(id)) = shows.first().map(|c| c.target.clone()) else { panic!("no show in the search") };
        assert!(id.starts_with(SHOW_PREFIX));
        let show = playlist(&api, &id, false, Some(150)).await.unwrap();
        println!("show {:?} by {:?}: {} episodes, first {:?} {:?} s", show.title, show.subtitle, show.tracks.len(), show.tracks[0].title, show.tracks[0].duration);
        assert!(show.tracks.len() > 20, "the show's second page didn't load");
        assert!(show.tracks.iter().all(|t| t.duration.is_some()));
        println!("its last episode is by {:?}", show.tracks.last().map(|t| &t.artists));
        assert!(show.tracks.iter().all(is_episode), "an episode on the show's page doesn't name it");
        set_podcasts(false);
        assert!(home(&api, None, false, false).await.unwrap().chips.iter().all(|c| c.title != "Podcasts"));
    }

    #[test]
    fn related_tab_finds_mptr_browse_id_regardless_of_language() {
        let watch = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [
                                {"tabRenderer": {"title": "Up next", "content": {"musicQueueRenderer": {}}}},
                                {"tabRenderer": {"title": "Paroles", "endpoint": {"browseEndpoint": {"browseId": "MPLYt_abc"}}}},
                                {"tabRenderer": {"title": "Similaires", "endpoint": {"browseEndpoint": {"browseId": "MPTRt_xyz"}}}}
                            ]
                        }
                    }
                }
            }
        });
        assert_eq!(related_browse_id(&watch), Some("MPTRt_xyz"));
    }

    #[test]
    fn parse_related_extracts_song_playlist_and_artist_shelves() {
        let page = json!({
            "contents": {
                "sectionListRenderer": {
                    "contents": [
                        {
                            "musicCarouselShelfRenderer": {
                                "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "You might also like"}]}}},
                                "contents": [
                                    {
                                        "musicResponsiveListItemRenderer": {
                                            "playlistItemData": {"videoId": "vid1"},
                                            "flexColumns": [
                                                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Track One"}]}}},
                                                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist A", "navigationEndpoint": {"browseEndpoint": {"browseId": "UCartistA"}}}]}}}
                                            ]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "musicCarouselShelfRenderer": {
                                "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Recommended playlists"}]}}},
                                "contents": [
                                    {
                                        "musicTwoRowItemRenderer": {
                                            "title": {"runs": [{"text": "Chill Mix"}]},
                                            "subtitle": {"runs": [{"text": "YouTube Music"}]},
                                            "navigationEndpoint": {
                                                "browseEndpoint": {
                                                    "browseId": "VLPL123",
                                                    "browseEndpointContextSupportedConfigs": {
                                                        "browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "musicCarouselShelfRenderer": {
                                "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Similar artists"}]}}},
                                "contents": [
                                    {
                                        "musicTwoRowItemRenderer": {
                                            "title": {"runs": [{"text": "Artist B"}]},
                                            "subtitle": {"runs": [{"text": "1.2M monthly audience"}]},
                                            "navigationEndpoint": {
                                                "browseEndpoint": {
                                                    "browseId": "UCartistB",
                                                    "browseEndpointContextSupportedConfigs": {
                                                        "browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ARTIST"}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        });
        let shelves = parse_related(&page);
        assert_eq!(shelves.len(), 3);
        assert_eq!(shelves[0].title, "You might also like");
        assert!(matches!(&shelves[0].kind, ShelfKind::Songs { tracks, .. } if tracks.len() == 1 && tracks[0].id == "vid1"));
        assert_eq!(shelves[1].title, "Recommended playlists");
        assert!(matches!(&shelves[1].kind, ShelfKind::Cards(c) if c.len() == 1 && c[0].title == "Chill Mix"));
        assert_eq!(shelves[2].title, "Similar artists");
        assert!(matches!(&shelves[2].kind, ShelfKind::Cards(c) if c.len() == 1 && c[0].title == "Artist B"));
        // Autoplay's songs, wherever their shelf is; none without one.
        let ids = |shelves| related_songs(shelves).into_iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids(shelves.iter().rev().cloned().collect()), ["vid1"]);
        assert!(ids(shelves[1..].to_vec()).is_empty());
    }

    #[test]
    fn parse_home_keeps_videos_only_when_requested() {
        let card = |id: &str, title: &str, vtype: &str| json!({
            "musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": title}]},
                "subtitle": {"runs": [{"text": "Artist"}]},
                "navigationEndpoint": {
                    "watchEndpoint": {
                        "videoId": id,
                        "watchEndpointMusicSupportedConfigs": {
                            "watchEndpointMusicConfig": {"musicVideoType": vtype}
                        }
                    }
                }
            }
        });
        let home = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "musicCarouselShelfRenderer": {
                                                "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Listen again"}]}}},
                                                "contents": [
                                                    card("song1", "Album Song", "MUSIC_VIDEO_TYPE_ATV"),
                                                    card("vid1", "Live Video", "MUSIC_VIDEO_TYPE_UGC")
                                                ]
                                            }
                                        },
                                        {
                                            "musicCarouselShelfRenderer": {
                                                "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Music videos for you"}]}}},
                                                "contents": [
                                                    card("vid2", "Official MV", "MUSIC_VIDEO_TYPE_OMV")
                                                ]
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let hidden = super::parse_home_with(&home, false);
        assert!(!hidden.videos);
        assert_eq!(hidden.shelves.len(), 1);
        assert_eq!(hidden.shelves[0].title, "Listen again");
        assert!(matches!(&hidden.shelves[0].kind, ShelfKind::Cards(c) if c.len() == 1 && c[0].title == "Album Song"));

        let shown = super::parse_home_with(&home, true);
        assert!(shown.videos);
        assert_eq!(shown.shelves.len(), 2);
        assert!(matches!(&shown.shelves[0].kind, ShelfKind::Cards(c) if c.len() == 2));
        assert_eq!(shown.shelves[1].title, "Music videos for you");
        assert!(matches!(
            &shown.shelves[1].kind,
            ShelfKind::Cards(c) if matches!(&c[0].target, Target::Song(t) if t.has_video())
        ));

        // A next page keeps to the setting it was asked with, not the one at its reply.
        let sec = &home["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"];
        let more = json!({ "continuationContents": { "sectionListContinuation": { "contents": sec["contents"].clone() } } });
        let hidden = super::parse_home_more(&more, false);
        assert!(!hidden.videos);
        assert_eq!(hidden.shelves.len(), 1);
        let shown = super::parse_home_more(&more, true);
        assert!(shown.videos);
        assert_eq!(shown.shelves.len(), 2);
    }

    #[test]
    fn listen_again_keeps_its_videos_when_home_videos_are_off() {
        let card = |id: &str, title: &str, vtype: &str| json!({
            "musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": title}]},
                "subtitle": {"runs": [{"text": "Artist"}]},
                "navigationEndpoint": {
                    "watchEndpoint": {
                        "videoId": id,
                        "watchEndpointMusicSupportedConfigs": {
                            "watchEndpointMusicConfig": {"musicVideoType": vtype}
                        }
                    }
                }
            }
        });
        // Listen again as it arrives now: no More button, its thumbnail the account's channel.
        let own_thumb = json!({"musicThumbnailRenderer": {"onTap": {"browseEndpoint": {"browseId": "UCme",
            "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_USER_CHANNEL"}}}}}});
        let home = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "musicCarouselShelfRenderer": {
                                                "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Listen again"}]}, "thumbnail": own_thumb.clone()}},
                                                "contents": [
                                                    card("vid1", "Cover Video", "MUSIC_VIDEO_TYPE_UGC"),
                                                    card("vid2", "Official MV", "MUSIC_VIDEO_TYPE_OMV")
                                                ]
                                            }
                                        },
                                        {
                                            "musicCarouselShelfRenderer": {
                                                "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Music videos for you"}]}}},
                                                "contents": [card("vid3", "Official MV", "MUSIC_VIDEO_TYPE_OMV")]
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });

        // Videos off: a history of only videos still leaves Listen again, drawn as the speed
        // dial, while the shelf of nothing but videos goes as it did.
        let hidden = super::parse_home_with(&home, false);
        assert_eq!(hidden.shelves.len(), 1);
        assert_eq!(hidden.shelves[0].title, "Listen again");
        assert!(hidden.shelves[0].speed_dial);
        assert!(matches!(&hidden.shelves[0].kind, ShelfKind::Cards(c) if c.len() == 2));

        let shown = super::parse_home_with(&home, true);
        assert_eq!(shown.shelves.len(), 2);

        // Mixed Listen again: videos still stay out while "Show music videos on Home" is off.
        let mixed = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicCarouselShelfRenderer": {
                                            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Listen again"}]}, "thumbnail": own_thumb}},
                                            "contents": [
                                                card("song1", "Album Song", "MUSIC_VIDEO_TYPE_ATV"),
                                                card("vid1", "Official MV", "MUSIC_VIDEO_TYPE_OMV")
                                            ]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let mixed_hidden = super::parse_home_with(&mixed, false);
        assert_eq!(mixed_hidden.shelves.len(), 1);
        assert!(mixed_hidden.shelves[0].speed_dial);
        assert!(matches!(&mixed_hidden.shelves[0].kind, ShelfKind::Cards(c) if c.len() == 1 && c[0].title == "Album Song"));
        let mixed_shown = super::parse_home_with(&mixed, true);
        assert!(matches!(&mixed_shown.shelves[0].kind, ShelfKind::Cards(c) if c.len() == 2));
    }

    #[test]
    fn history_pages_read_tracks_and_continuation() {
        let row = |id: &str| {
            json!({
                "musicResponsiveListItemRenderer": {
                    "playlistItemData": {"videoId": id},
                    "flexColumns": [
                        {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": format!("Song {id}")}]}}},
                        {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist"}]}}}
                    ]
                }
            })
        };

        let first = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {"musicShelfRenderer": {"contents": [row("aaaaaaaaaaa"), row("bbbbbbbbbbb")]}},
                                        {"musicShelfRenderer": {"contents": [row("aaaaaaaaaaa"), row("ccccccccccc")]}}
                                    ],
                                    "continuations": [{"nextContinuationData": {"continuation": "HIST_P2"}}]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let page1 = super::parse_history_page(&first);
        let ids1: Vec<&str> = page1.tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids1, ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc"]);
        assert_eq!(page1.continuation.as_deref(), Some("HIST_P2"));

        let sec_cont = json!({
            "continuationContents": {
                "sectionListContinuation": {
                    "contents": [
                        {"musicShelfRenderer": {"contents": [row("ddddddddddd")]}},
                        {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "HIST_P3"}}}}
                    ]
                }
            }
        });
        let page2 = super::parse_history_page(&sec_cont);
        assert_eq!(page2.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["ddddddddddd"]);
        assert_eq!(page2.continuation.as_deref(), Some("HIST_P3"));

        let shelf_cont = json!({
            "continuationContents": {
                "musicShelfContinuation": {
                    "contents": [row("eeeeeeeeeee")],
                    "continuations": [{"nextContinuationData": {"continuation": "HIST_P4"}}]
                }
            }
        });
        let page3 = super::parse_history_page(&shelf_cont);
        assert_eq!(page3.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["eeeeeeeeeee"]);
        assert_eq!(page3.continuation.as_deref(), Some("HIST_P4"));

        let appended = json!({
            "onResponseReceivedActions": [{
                "appendContinuationItemsAction": {
                    "continuationItems": [
                        {"musicShelfRenderer": {"contents": [row("fffffffffff")]}},
                        {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "HIST_P5"}}}}
                    ]
                }
            }]
        });
        let page4 = super::parse_history_page(&appended);
        assert_eq!(page4.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["fffffffffff"]);
        assert_eq!(page4.continuation.as_deref(), Some("HIST_P5"));

        let last = json!({
            "continuationContents": {
                "sectionListContinuation": {
                    "contents": [{"musicShelfRenderer": {"contents": [row("ggggggggggg")]}}]
                }
            }
        });
        let page5 = super::parse_history_page(&last);
        assert_eq!(page5.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["ggggggggggg"]);
        assert_eq!(page5.continuation, None);

        // A group with a token of its own doesn't hide the songs of those after it, and the
        // list's token is the one that goes on.
        let mut groups = first.clone();
        let list = &mut groups["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"];
        list["contents"][0]["musicShelfRenderer"]["continuations"] = json!([{"nextContinuationData": {"continuation": "TODAY_P2"}}]);
        let page = super::parse_history_page(&groups);
        assert_eq!(page.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc"]);
        assert_eq!(page.continuation.as_deref(), Some("HIST_P2"));
    }
}
