//! App-side data types, parsed from YouTube Music's responses in `ytm.rs`.

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Thumb {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

impl Thumb {
    /// UV rect that shows a centred square of this image, trimming the letterboxing of
    /// 4:3 video thumbnails and the sides of 16:9 ones.
    pub fn square_uv(&self) -> egui::Rect {
        use egui::{pos2, Rect};
        let ratio = if self.height > 0 { self.width as f32 / self.height as f32 } else { 1.0 };
        if ratio > 1.6 {
            let w = 1.0 / ratio;
            Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
        } else if ratio > 1.2 {
            // 16:9 picture inside a 4:3 frame: content is the middle 75% vertically.
            let w = 0.75 / ratio;
            Rect::from_min_max(pos2(0.5 - w / 2.0, 0.125), pos2(0.5 + w / 2.0, 0.875))
        } else {
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
        }
    }

    /// UV rect of the centered 16:9 part of an image `width × height` pixels, from its own
    /// shape: a 4:3 video thumbnail loses its letterbox bars (the middle 75%), a 3:2 one
    /// its middle 84%, a square cover its top and bottom, a wider image its sides. Never
    /// stretched.
    pub fn wide_uv_for(width: u32, height: u32) -> egui::Rect {
        use egui::{pos2, Rect};
        const TARGET: f32 = 16.0 / 9.0;
        let ratio = if width > 0 && height > 0 { width as f32 / height as f32 } else { TARGET };
        if ratio > TARGET {
            let w = TARGET / ratio;
            Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
        } else {
            let h = ratio / TARGET;
            Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
        }
    }

    /// [`Thumb::wide_uv_for`] using this thumbnail's listed pixel dimensions.
    pub fn wide_uv(&self) -> egui::Rect {
        Self::wide_uv_for(self.width, self.height)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub name: String,
    /// Browse id (artist channel / album) when the name is clickable.
    pub id: Option<String>,
}

/// Broadcast kind carried by a live stream or artist station (`liveBadgeRenderer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveKind {
    Live,
    Station,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artists: Vec<Link>,
    pub album: Option<Link>,
    /// Seconds; unknown for some home-feed items until playback reports it.
    pub duration: Option<u32>,
    pub thumbs: Vec<Thumb>,
    pub track_nr: Option<u16>,
    /// Play count, as YouTube Music shows it on artist pages and in search.
    pub plays: Option<u64>,
    /// An official music video (not the song), which plays its song version instead
    /// when one is found and that's switched on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub music_video: bool,
    /// A video to show, not a song: an official music video or any other upload (a
    /// channel's own video of a song, a live performance).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub video: bool,
    /// Marked explicit (the "E" badge), which can be hidden.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explicit: bool,
    /// Marked as a live broadcast or artist station (`liveBadgeRenderer`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<LiveKind>,
    /// The video this song stands in for: a video liked on YouTube shows in Liked Music
    /// as the song YouTube Music matched it to, and the like is the video's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands_for: Option<String>,
}

impl Track {
    pub fn artist_line(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// Whether there's a video to show. Saved before `video` was, an official music video
    /// only says `music_video`.
    pub fn has_video(&self) -> bool {
        self.video || self.music_video
    }

    pub fn first_artist_id(&self) -> Option<&str> {
        self.artists.iter().find_map(|a| a.id.as_deref())
    }
}

/// Smallest thumbnail at least `min_px` wide (falls back to the largest). `None` while covers
/// are hidden, so every caller draws the tile it already keeps under a cover and fetches
/// nothing.
pub fn pick_thumb(thumbs: &[Thumb], min_px: u32) -> Option<&Thumb> {
    if crate::covers::hidden() { None } else { best_thumb(thumbs, min_px) }
}

fn best_thumb(thumbs: &[Thumb], min_px: u32) -> Option<&Thumb> {
    let square_side = |t: &&Thumb| square_crop_px(t.width, t.height).map_or(t.width, |(_, _, side)| side);
    thumbs.iter().filter(|t| square_side(t) >= min_px).min_by_key(square_side).or_else(|| thumbs.iter().max_by_key(square_side))
}

/// The square region of a `w × h` image that [`Thumb::square_uv`] shows, as
/// `(x, y, side)` in pixels: `None` when the image already is that square (or close
/// enough that nothing shows). Image work that doesn't run through a texture's UV —
/// the backdrop's colours — crops with this first, so what it reads matches the
/// sleeve the sleeve crops in flight.
pub fn square_crop_px(w: u32, h: u32) -> Option<(u32, u32, u32)> {
    let ratio = if h > 0 { w as f32 / h as f32 } else { 1.0 };
    let side = if ratio > 1.6 {
        // A 16:9 picture: its middle square, the sides off.
        h
    } else if ratio > 1.2 {
        // 16:9 picture inside a 4:3 frame: content is the middle 75% vertically.
        (h as f32 * 0.75) as u32
    } else {
        return None;
    };
    Some(((w - side) / 2, (h - side) / 2, side.max(1)))
}

/// The URL of the thumbnail [`pick_thumb`] picks, hidden covers' too: for what's saved or
/// sent elsewhere. Anything that shows it in the app asks `covers::hidden` first.
pub fn pick(thumbs: &[Thumb], min_px: u32) -> Option<&str> {
    best_thumb(thumbs, min_px).map(|t| t.url.as_str())
}

/// A YouTube video thumbnail's largest size (1280×720), for one listed smaller. Not every
/// video has one that big: it fails to load, and the one listed stays.
pub fn ytimg_max(url: &str) -> Option<String> {
    let id = url.split_once("i.ytimg.com/vi/")?.1.split('/').next().filter(|id| !id.is_empty())?;
    Some(format!("https://i.ytimg.com/vi/{id}/maxresdefault.jpg"))
}

/// Ask Google's image CDN for a specific size (`=w226-h226…` / `=s120` suffixes), so
/// thumbnails are sharp at the size drawn without downloading huge originals.
pub fn sized(url: &str, px: u32) -> String {
    sized_for(url, px, false)
}

/// [`sized`], omitting `-p` square cropping when `wide` so landscape images on Google's
/// host keep their aspect ratio instead of being returned cropped square.
pub fn sized_for(url: &str, px: u32, wide: bool) -> String {
    if (url.contains("googleusercontent.com") || url.contains("ggpht.com"))
        && let Some(i) = url.rfind('=')
    {
        // A square one that asked to be cropped to fill (`-p`, `-c`; artist photos are
        // often portrait) keeps that unless a widescreen card wants the original frame.
        let crop = !wide && square_crop(&url[i + 1..]);
        return format!("{}=w{px}-h{px}{}-l90-rj", &url[..i], if crop { "-p" } else { "" });
    }
    url.to_owned()
}

/// Whether image options like `w120-h120-p-l90-rj` or `s120-c-k-no` ask for a square crop.
fn square_crop(opts: &str) -> bool {
    let parts: Vec<&str> = opts.split('-').collect();
    if !parts.iter().any(|p| *p == "p" || *p == "c") {
        return false;
    }
    let num = |prefix: char| parts.iter().find_map(|p| p.strip_prefix(prefix)?.parse::<u32>().ok());
    parts.iter().any(|p| p.strip_prefix('s').is_some_and(|n| n.parse::<u32>().is_ok())) || matches!((num('w'), num('h')), (Some(w), Some(h)) if w == h)
}

#[cfg(test)]
mod sized_tests {
    use super::{Thumb, pick_thumb, sized, sized_for, ytimg_max};

    /// The part shown, in pixels, is always 16:9 and centered, whatever the image's shape.
    #[test]
    fn wide_uv_is_an_exact_centered_16_9_crop() {
        let shown = |w: u32, h: u32| {
            let uv = Thumb::wide_uv_for(w, h);
            assert!((uv.center().x - 0.5).abs() < 1e-4 && (uv.center().y - 0.5).abs() < 1e-4, "{w}x{h} off center");
            assert!(uv.min.x >= 0.0 && uv.min.y >= 0.0 && uv.max.x <= 1.0 && uv.max.y <= 1.0, "{w}x{h} outside the image");
            let (pw, ph) = (uv.width() * w as f32, uv.height() * h as f32);
            assert!((pw / ph - 16.0 / 9.0).abs() < 1e-3, "{w}x{h} shows {pw}x{ph}");
            uv
        };
        // 16:9: all of it.
        let hd = shown(1280, 720);
        assert!((hd.width() - 1.0).abs() < 1e-4 && (hd.height() - 1.0).abs() < 1e-4);
        // 4:3 YouTube thumbnail (480x360): its letterbox bars, 12.5% top and bottom, go.
        let hq = shown(480, 360);
        assert!((hq.width() - 1.0).abs() < 1e-4);
        assert!((hq.min.y - 0.125).abs() < 1e-4 && (hq.max.y - 0.875).abs() < 1e-4);
        // 3:2: the middle 27/32 of its height, not the 4:3 frame's 75%, which would stretch it.
        let three_two = shown(600, 400);
        assert!((three_two.width() - 1.0).abs() < 1e-4);
        assert!((three_two.height() - 27.0 / 32.0).abs() < 1e-4);
        // 1:1 cover: the middle 9/16 of its height.
        let sq = shown(544, 544);
        assert!((sq.width() - 1.0).abs() < 1e-4);
        assert!((sq.height() - 9.0 / 16.0).abs() < 1e-4);
        // Wider than 16:9: its sides go instead.
        let banner = shown(1440, 600);
        assert!((banner.height() - 1.0).abs() < 1e-4 && banner.width() < 1.0);
        // An image with no size known yet is drawn whole.
        assert_eq!(Thumb::wide_uv_for(0, 0), Thumb::wide_uv_for(16, 9));
    }

    #[test]
    fn wide_requests_omit_square_crop_on_google_hosts() {
        let base = "https://yt3.ggpht.com/abc";
        assert_eq!(sized_for(&format!("{base}=w120-h120-p-l90-rj"), 360, true), format!("{base}=w360-h360-l90-rj"));
        assert_eq!(sized_for(&format!("{base}=s88-c-k-c0x00ffffff-no-rj"), 360, true), format!("{base}=w360-h360-l90-rj"));
    }

    #[test]
    fn pick_thumb_uses_the_square_crop_size() {
        let thumbs = [
            Thumb { url: "small-square".into(), width: 480, height: 480 },
            Thumb { url: "large-wide".into(), width: 1280, height: 720 },
        ];
        assert_eq!(pick_thumb(&thumbs, 600).map(|t| t.url.as_str()), Some("large-wide"));
    }

    #[test]
    fn a_video_thumbnail_has_a_biggest_size() {
        let listed = "https://i.ytimg.com/vi/3JBKp0YbSEc/hq720.jpg?sqp=-oaymwEKCNUGEN8DIABIWg&rs=AMzJL3mWm";
        assert_eq!(ytimg_max(listed).as_deref(), Some("https://i.ytimg.com/vi/3JBKp0YbSEc/maxresdefault.jpg"));
        assert_eq!(ytimg_max("https://lh3.googleusercontent.com/abc=w544-h544"), None);
    }

    #[test]
    fn square_crops_stay_cropped() {
        let base = "https://yt3.ggpht.com/abc";
        assert_eq!(sized(&format!("{base}=w120-h120-p-l90-rj"), 544), format!("{base}=w544-h544-p-l90-rj"));
        assert_eq!(sized(&format!("{base}=s88-c-k-c0x00ffffff-no-rj"), 544), format!("{base}=w544-h544-p-l90-rj"));
        // Album art doesn't ask, and a wide banner isn't squared.
        assert_eq!(sized("https://lh3.googleusercontent.com/x=w120-h120-l90-rj", 544), "https://lh3.googleusercontent.com/x=w544-h544-l90-rj");
        assert_eq!(sized("https://lh3.googleusercontent.com/x=w1440-h600-p-l90-rj", 544), "https://lh3.googleusercontent.com/x=w544-h544-l90-rj");
    }
}

/// What a card or shelf item opens.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    Song(Track),
    Album(String),
    Playlist(String),
    Artist(String),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Card {
    pub title: String,
    pub subtitle: String,
    pub thumbs: Vec<Thumb>,
    pub target: Target,
    /// Artists are shown as circles.
    pub round: bool,
    /// Artists named in the subtitle; clicking one opens their page.
    pub links: Vec<Link>,
    /// A song card's album, from its menu: the card's own text doesn't name it, so its
    /// song doesn't have it (an album without a name would show blank wherever it went).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// An album's own E badge; a song card keeps its badge on the track.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub album_explicit: bool,
}

impl Card {
    /// The card's icon thumbnail, at least 120 pixels wide.
    pub fn icon_url(&self) -> Option<&str> {
        pick_thumb(&self.thumbs, 120).map(|t| t.url.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ShelfKind {
    /// Square/round cards in one horizontal row.
    Cards(Vec<Card>),
    /// Song rows laid out in columns of `rows` (Quick picks).
    Songs {
        tracks: Vec<Track>,
        rows: usize,
        /// Podcast episodes (Home › Podcasts), which don't queue together as Play all.
        #[serde(default)]
        episodes: bool,
    },
}

/// A YouTube Music browse page: its id and the params that pick its part, as a shelf's
/// More button carries them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BrowseLink {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Shelf {
    pub title: String,
    /// Small line above the title ("GRAPE JUICE" on Listen again).
    pub strapline: Option<String>,
    pub strap_thumb: Option<String>,
    /// Listen again: its thumbnail is the account's own channel. Told by that, not the
    /// title, which comes in the language asked for.
    #[serde(default)]
    pub own: bool,
    /// The speed dial shelf (Listen again): told by its More button or its title opening
    /// `FEmusic_listen_again`, or by its thumbnail being the account's own channel (`own`),
    /// not the title, which comes translated. Drawn in two rows when it arrives as cards.
    #[serde(default)]
    pub speed_dial: bool,
    /// The page the header's More button opens. Listen again's is its longer list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<BrowseLink>,
    /// The token behind each item's Not interested, for those whose menu here carries one, by
    /// `ytm::target_key`. They're this account's and this answer's: never kept on disk.
    #[serde(skip)]
    pub not_interested: std::sync::Arc<std::collections::HashMap<String, String>>,
    pub kind: ShelfKind,
}

/// Which of Home's shelves is Quick picks: by its title in English (`hl`, Settings › Song
/// info), and in another language ("Schnellauswahl", "曲のミックス") as the first shelf of song rows.
pub fn quick_picks(shelves: &[Shelf], hl: &str) -> Option<usize> {
    let rows = |s: &Shelf| matches!(s.kind, ShelfKind::Songs { .. });
    if hl == crate::locale::ENGLISH.hl {
        return shelves.iter().position(|s| s.title == "Quick picks");
    }
    shelves.iter().position(rows)
}

#[cfg(test)]
mod quick_picks_tests {
    use super::{quick_picks, Shelf, ShelfKind};

    fn shelf(title: &str, songs: bool) -> Shelf {
        let kind = if songs { ShelfKind::Songs { tracks: vec![], rows: 4, episodes: false } } else { ShelfKind::Cards(vec![]) };
        Shelf { title: title.into(), strapline: None, strap_thumb: None, own: false, speed_dial: false, more: None, not_interested: Default::default(), kind }
    }

    #[test]
    fn quick_picks_by_title_or_else_the_first_song_rows() {
        assert_eq!(quick_picks(&[shelf("Listen again", false), shelf("Covers", true), shelf("Quick picks", true)], "en"), Some(2));
        // In English, song rows by another name aren't it.
        assert_eq!(quick_picks(&[shelf("Listen again", false), shelf("Covers", true)], "en"), None);
        assert_eq!(quick_picks(&[shelf("もう一度聴く", false), shelf("曲のミックス", true), shelf("カバー", true)], "ja"), Some(1));
        assert_eq!(quick_picks(&[shelf("Mixed for you", false)], "ja"), None);
    }

    #[test]
    fn older_cached_song_shelves_default_to_songs() {
        let json = r#"{"title":"Song mixes","strapline":null,"strap_thumb":null,"kind":{"Songs":{"tracks":[],"rows":4}}}"#;
        let parsed: Shelf = serde_json::from_str(json).unwrap();
        assert!(matches!(parsed.kind, ShelfKind::Songs { episodes: false, rows: 4, .. }));
        assert!(parsed.more.is_none());
    }
}

/// A chip over a radio's songs ("Familiar", "Discover", "1980s"), named in the song info
/// language.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioChip {
    pub title: String,
    /// The mix it plays (see `ytm::radio`).
    pub mix: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Chip {
    pub title: String,
    /// Browse params selecting this mood; `None` clears the filter.
    pub params: Option<String>,
    pub selected: bool,
}
