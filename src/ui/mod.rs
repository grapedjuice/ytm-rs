//! The application UI: state, playback logic and the per-frame layout.
//!
//! Layout: animated album-art background (shader.rs) → sidebar, top bar and page
//! content → player bar → now-playing overlay (slides up) → toasts.

mod ab_loop;
mod account;
mod actions;
mod aerilink;
mod arrive;
mod autoscroll;
mod bar_swipe;
mod collections;
mod colorpick;
mod comments;
mod cover_fade;
mod related;
mod suggested;
mod theme_store;
mod theme_updates;
mod dev;
mod dialogs;
mod edge_fade;
mod find;
mod hidden;
mod history_pages;
mod hotkeys;
mod integrations;
mod jam;
mod karaoke;
mod lists;
mod lyric_prefs;
mod lyrics_ask;
mod mini;
mod move_downloads;
mod notes;
mod presence;
mod np_controls;
mod nowplaying;
mod offline_playlists;
mod pace;
mod pages;
mod palette;
mod playback;
mod pointer_hide;
mod queue;
mod ratings;
mod recap;
mod recap_cards;
mod recap_share;
mod responses;
mod resume;
mod row_drag;
mod saved;
mod settings_file;
mod seek_wheel;
mod shell;
mod shuffle;
mod sing;
mod titlebar;
mod volume_wheel;
pub use titlebar::{custom as custom_titlebar, init as init_titlebar, inset as titlebar_inset, set_hwnd as set_titlebar_hwnd};
#[cfg(target_os = "macos")]
pub use titlebar::set_view as set_titlebar_view;
mod transfer;
mod recognize;
mod recognized;
mod hook_preview;
mod song_sound;
mod undo;
mod vector;
mod wheel;
mod widgets;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crossbeam_channel::Receiver;
use egui::{Color32, Ui};
use souvlaki::MediaControlEvent;

use crate::audio::{AudioEvent, AudioHandle};
use crate::backend::{ArtistPage, Backend, Explore, Library, Req, Resp, SearchResults};
use crate::link::Link;
use crate::lyrics::LyricsSet;
use crate::media::Media;
use crate::model::{Card, Chip, Shelf, Target, Track};
use crate::shader::Background;
use crate::theme;
use crate::ytm::Scope;
use history_pages::HistoryPages;
use lists::{LIBRARY_SONGS, LIKED_MUSIC, Lists};
use queue::Queue;
use shuffle::{ShuffleMode, shuffle_to_play, shuffle_with_mode};
use dev::{dev_screenshot, dev_var};
use dialogs::text_field;
pub use queue::Repeat;

#[derive(Clone, PartialEq, Hash, Debug)]
pub enum Page {
    Home,
    Explore,
    /// Explore's Show all for new releases: every new album and single.
    NewReleases,
    /// A Moods & genres category, by its browse params.
    Mood(String),
    Library(LibTab),
    Search(String),
    Album(String),
    Playlist(String),
    Artist(String),
    Settings,
    /// Transfer from Spotify.
    Transfer,
    /// Listen together.
    Jam,
    /// Listen again's own page: its longer list, by the browse params its More link carried.
    ListenAgain(Option<String>),
    /// Recap: listening stats from the history on this computer.
    Recap,
}

#[derive(Clone, Copy, PartialEq, Hash, Debug)]
pub enum LibTab {
    Playlists,
    /// Every song saved to the library (`LIBRARY_SONGS`), as the website's Songs.
    Saved,
    /// Liked songs: the Liked Music playlist.
    Songs,
    Albums,
    /// Subscribed artists.
    Artists,
    /// Saved podcast shows (with Settings › Playback › Show podcasts on).
    Podcasts,
    History,
    Uploads,
    /// Songs saved on this computer: played from their files, so offline and signed out too.
    Downloads,
    /// The songs kept on disk as they played (with Settings › Storage › Keep played songs on
    /// disk on), which play offline and signed out too.
    Cached,
    /// What Recognize song found, kept on this computer.
    Recognized,
}

impl LibTab {
    pub(super) const ALL: [Self; 11] = [
        Self::Playlists, Self::Saved, Self::Songs, Self::Albums, Self::Artists,
        Self::Podcasts, Self::History, Self::Uploads, Self::Downloads, Self::Cached,
        Self::Recognized,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Playlists => crate::tr!("nav-playlists"),
            Self::Saved => crate::tr!("nav-songs"),
            Self::Songs => crate::tr!("nav-liked-songs"),
            Self::Albums => crate::tr!("nav-albums"),
            Self::Artists => crate::tr!("nav-artists"),
            Self::Podcasts => crate::tr!("nav-podcasts"),
            Self::History => crate::tr!("nav-history"),
            Self::Uploads => crate::tr!("nav-uploads"),
            Self::Downloads => crate::tr!("settings-downloads"),
            Self::Cached => crate::tr!("nav-cached"),
            Self::Recognized => crate::tr!("nav-recognized"),
        }
    }

    /// It lists what's kept here, and needs no account.
    pub(super) fn on_this_computer(self) -> bool {
        matches!(self, Self::Downloads | Self::Cached | Self::Recognized)
    }

    /// Whether the Library shows it, with podcasts shown and played songs kept or not.
    pub(super) fn offered(self, podcasts: bool, kept: bool) -> bool {
        match self {
            Self::Podcasts => podcasts,
            Self::Cached => kept,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum LibrarySource {
    #[default]
    All,
    Library,
    Uploads,
}

impl LibrarySource {
    pub(super) const ALL: [Self; 3] = [Self::All, Self::Library, Self::Uploads];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::All => crate::tr!("ui-all"),
            Self::Library => crate::tr!("nav-library"),
            Self::Uploads => crate::tr!("nav-uploads"),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum NpTab {
    Lyrics,
    UpNext,
    Related,
    Comments,
    /// Neither panel: just the artwork.
    Art,
}

pub use mini::{init_pill, set_hwnd as set_mini_hwnd};

/// Settings › General › Window › Open on: the pages the app can start on, as saved and
/// as listed.
pub(super) const START_PAGES: [(&str, Page); 13] = [
    ("home", Page::Home),
    ("explore", Page::Explore),
    ("library", Page::Library(LibTab::Playlists)),
    ("songs", Page::Library(LibTab::Saved)),
    ("liked", Page::Library(LibTab::Songs)),
    ("albums", Page::Library(LibTab::Albums)),
    ("artists", Page::Library(LibTab::Artists)),
    ("podcasts", Page::Library(LibTab::Podcasts)),
    ("history", Page::Library(LibTab::History)),
    ("uploads", Page::Library(LibTab::Uploads)),
    ("downloads", Page::Library(LibTab::Downloads)),
    ("cached", Page::Library(LibTab::Cached)),
    ("recognized", Page::Library(LibTab::Recognized)),
];

fn start_page_label(page: &Page) -> String {
    match page {
        Page::Explore => crate::tr!("nav-explore").to_owned(),
        Page::Library(tab) => crate::tr!("nav-library-section", tab = tab.label()),
        _ => crate::tr!("settings-home").to_owned(),
    }
}

pub(super) struct SavedAllCache {
    pub(super) saved: find::ListKey,
    pub(super) uploads: find::ListKey,
    pub(super) tracks: Vec<Track>,
}

/// Settings › Appearance › Artist column in song lists, from its saved key: off unless turned on.
fn artist_column(saved: Option<&str>) -> bool {
    saved == Some("1")
}

/// The page picked to open on, from the saved `start_page` key (Home for anything unknown).
fn start_choice(saved: &str) -> Page {
    START_PAGES.into_iter().find(|(k, ..)| *k == saved).map_or(Page::Home, |(.., p)| p)
}

/// The page the app opens on: the one picked, or Home when it can't show this time (the
/// account's Library signed out, Podcasts hidden, no songs `kept`). The pick itself stays for
/// next time.
fn start_page(choice: &Page, logged_in: bool, podcasts: bool, kept: bool) -> Page {
    match choice {
        Page::Library(t) if !t.offered(podcasts, kept) || !(logged_in || t.on_this_computer()) => Page::Home,
        p => p.clone(),
    }
}

/// Where the accent colour comes from (Settings › Appearance › Accent colour).
#[derive(Clone, Copy, PartialEq)]
pub enum AccentSource {
    /// The theme's own: a fixed colour, the cover's, or the system's.
    Theme,
    /// The system accent colour, whatever the theme.
    System,
    /// `theme.conf` (every colour) or `accent.txt` (just this one) in the data folder, for
    /// wallust, pywal and the like to write.
    File,
    Custom(Color32),
}

impl AccentSource {
    /// Saved as "" (theme), "system", "file" or "#rrggbb"; older versions read "system"
    /// and "file" as the theme's.
    fn from_key(v: &str) -> Self {
        match v {
            "system" => Self::System,
            "file" => Self::File,
            v => crate::preset::hex(v).map_or(Self::Theme, Self::Custom),
        }
    }

    fn key(self) -> String {
        match self {
            Self::Theme => String::new(),
            Self::System => "system".into(),
            Self::File => "file".into(),
            Self::Custom(c) => egui::ecolor::HexColor::Hex6(c).to_string(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Theme => crate::tr!("ui-theme"),
            Self::System => crate::tr!("ui-system"),
            Self::File => crate::tr!("ui-from-file"),
            Self::Custom(_) => crate::tr!("settings-custom"),
        }
    }
}

/// The narrow window's queue, floating over the page: the player bar's seek strip goes
/// above it.
pub(super) fn queue_float_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Middle, egui::Id::unique("queue-float"))
}

/// Where the current queue was started from, for the "Playing from" header link.
#[derive(Clone, PartialEq)]
pub enum PlayingOrigin {
    Target(Target),
    Page(Page),
    OfflinePlaylist(String),
}

/// The 3-state shuffle control state on playlist headers and the player bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShuffleState {
    Off,
    On,
    Smart,
}

/// User intents collected while drawing; applied after the frame's UI pass.
pub enum Action {
    OpenPlayingFrom(PlayingOrigin),
    /// Shuffle a collection's tracks, optionally turning Smart shuffle on (`smart`).
    ShuffleWithMode(Vec<Track>, bool),
    /// Set the active queue's shuffle state (Off / On / Smart).
    SetShuffleMode(ShuffleState),
    /// Re-shuffle the upcoming songs in the queue without turning shuffle off.
    Reshuffle,
    Play(Vec<Track>, usize),
    /// The songs a list was narrowed to: they stay the whole queue, however much more of
    /// the list comes in.
    PlayFound(Vec<Track>, usize),
    PlayOffline(Vec<Track>, usize),
    /// A song shelf's Play all button: its visible songs in order, replacing the queue.
    PlayAll(Vec<Track>),
    /// A page's Shuffle button: its songs shuffled, with shuffle on.
    Shuffle(Vec<Track>),
    PlayCollection(Target, bool),
    /// An album's or playlist's songs after the current one (`true`), or at the end of the queue.
    QueueCollection(Target, bool),
    /// Click on a card: songs start a radio, everything else opens its page.
    Open(Target),
    /// A pasted link: a song plays (with true, it goes to the queue's end), the rest opens.
    OpenLink(Link, bool),
    PlayNext(Track),
    Enqueue(Track),
    Radio(Track),
    /// An album's, playlist's or artist's own mix: its first song, then the mix.
    Mix(Track, String),
    /// Its length and credits, in a dialog.
    SongInfo(Track),
    /// An album's or playlist's whole description (`.1`), titled with its name, in a dialog.
    Description(String, String),
    PreviewAlbumCover(Vec<crate::model::Thumb>),
    Go(Page),
    QueueJump(usize),
    QueueRemove(usize),
    /// The songs the picking in the queue picked out, the one playing staying.
    QueueRemoveMany(Vec<usize>),
    /// A song in the queue moves to just after the one playing.
    QueueNext(usize),
    /// Everything in the queue but the song playing goes.
    QueueClear,
    /// A chip over Up next: its mix, for the radio songs still to come.
    RadioChip(String),
    /// Take back what the toast up now says was done.
    Undo,
    /// A song in the queue dragged to the gap between songs (see `Queue::move_track`), if the
    /// song and its room occurrence, if any, are still at `from`.
    QueueMove { from: usize, gap: usize, id: String, entry: Option<String> },
    /// A song dragged in from another list, let go at the gap between songs `gap` (see
    /// `Queue::insert_at`).
    QueueInsert { gap: usize, track: Track },
    Seek(f32),
    /// A-B repeat: the playing song's loop starts, or ends, at this many seconds.
    LoopStart(f32),
    LoopEnd(f32),
    LoopClear,
    /// Moving video or the picture, for music videos.
    ToggleVideo,
    /// The Song/Video switch on a song: its music video in its place (`true`), or the
    /// song again.
    SongVideo(bool),
    Like(Track, bool),
    /// The heart of what's playing, in the player bar, the mini player and Now playing's menu.
    LikeHeard { like: bool, video_id: String, generation: u64 },
    /// Like (or unlike) a selection of songs.
    LikeMany(Vec<Track>, bool),
    Dislike(Track),
    RemoveLike(Track),
    RemoveDislike(String),
    /// A song's Hide song (true) or Unhide song (false).
    Hide(Track, bool),
    /// Hide artist (true) or Unhide artist (false), by the ids known (`hidden::artist_ids`).
    HideArtist { ids: Vec<String>, name: String, hide: bool },
    Share(Target),
    /// Keep a playlist at the top of the sidebar and Library › Playlists (true), or not.
    Pin(String, bool),
    /// Leave a playlist out of the sidebar (true), or show it there again. Only in the app:
    /// the account keeps it.
    HideInSidebar(String, bool),
    /// Pin a Listen again card to the Speed dial (true), or unpin it.
    SpeedDial(Target, bool),
    /// Stop recommending a Home item, by the token its menu carried.
    NotInterested(Target, String),
    /// Ask which playlists to add songs to.
    AddToPlaylist(Vec<Track>),
    /// Add a song to the playlist picked last, without asking.
    QuickAddToPlaylist(Track),
    /// Rows (indices into the open playlist) to take out of it.
    RemoveFromPlaylist(Vec<usize>),
    /// The playlist row a queued song was played from, to take out of that playlist.
    RemoveQueuedFromPlaylist(std::sync::Arc<queue::Row>),
    /// Songs, by id, to take out of Library › Recognized.
    RemoveRecognized(Vec<String>),
    /// A song of your own playlist dragged to the gap between rows, if `id` is still at `from`.
    PlaylistMove { from: usize, gap: usize, id: String },
    Download(Track),
    /// Download an album or playlist (fetched whole when the songs are `None`), or a
    /// selection (no target), by its name.
    DownloadMany(Option<Target>, String, Option<Vec<Track>>),
    /// Save a playlist's songs to a file, picked in the Save dialog first.
    ExportPlaylist { id: String, title: String, format: crate::playlist_export::Format },
    /// Take a song's file out of the downloads folder.
    DeleteDownload(Track),
    /// Stop a download of many songs, by its `DownloadRun::key`.
    CancelDownload(String),
    /// Keep a playlist downloaded (its songs, and those that join it), or stop.
    KeepDownloaded(String, bool),
    NewPlaylist(Vec<Track>),
    EditPlaylist,
    /// Save one of your playlist's sort orders to it: (playlist id, what to send).
    SortPlaylist(String, serde_json::Value),
    /// The open playlist's collaboration settings.
    Collaborate,
    DeletePlaylist,
    /// Delete an uploaded song from the account, after asking.
    DeleteUpload(Track),
    /// A song (to Library › Songs), an album or someone else's playlist: saved (true) or removed.
    SaveToLibrary(Target, bool),
    /// Subscribe to the open artist (true), or unsubscribe.
    Subscribe(bool),
    HomeChip(Option<String>),
    OpenNowPlaying(bool),
    /// Into the mini player (true) or back to the full window.
    Mini(bool),
    /// Play/pause what's already loaded (a card's button on the playing item).
    TogglePlay,
    /// A song chosen on the search page as the Spotify transfer's match.
    TransferPick(Track),
}

/// Giving memory back while the window stays hidden (`trim_hidden`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Trim {
    /// Not yet.
    No,
    /// Pictures forgotten; one frame is painted so their textures go now.
    Paint,
    /// Painted: what's no longer used can be paged out.
    Page,
    /// Done, until the window is shown again.
    Done,
}

enum Unlike {
    Track(Track),
    Versions(Track, Track),
    Selection(Vec<Track>),
    Rating(Track),
}

/// Edit playlist's picture, changed.
enum NewCover {
    /// A picture picked, with its image URI and the JPEG to send.
    Picked(String, Arc<[u8]>),
    /// Back to YouTube Music's own cover.
    Removed,
}

enum Dialog {
    /// `query` narrows the list down to the playlists whose names have its words.
    PickPlaylist { tracks: Vec<Track>, query: String, ticks: dialogs::Ticks },
    NewPlaylist { title: String, tracks: Vec<Track> },
    /// `thumbs`: its cover now; `cover`: what Save does to it.
    EditPlaylist { id: String, title: String, description: String, privacy: Option<String>, thumbs: Vec<crate::model::Thumb>, cover: Option<NewCover> },
    ConfirmDelete { id: String, title: String },
    /// Deleting an uploaded song (`Track::upload`), asked about first.
    ConfirmDeleteUpload { entity: String, title: String },
    /// Clearing the cache (Settings › Storage), asked about first.
    ConfirmClearCache,
    /// Clearing the listening history (Settings › Storage), asked about first.
    ConfirmClearHistory,
    /// Clearing Library › Recognized, asked about first.
    ConfirmClearRecognized,
    /// The code to pair a phone by (Settings › Connections › Aeri on your phone).
    PairPhone,
    /// Adding one of the user's own audio sources (Settings › Playback › Sources), each
    /// asked about first.
    ConfirmSource(crate::sources::UserSource),
    /// Installing or switching to the theme of this id, which came by a link, asked about
    /// first. Settings › Themes doesn't ask.
    ConfirmTheme(String),
    /// Installed themes with a newer version, asked about once after a launch.
    ThemeUpdates(Vec<theme_updates::Update>),
    /// An add YouTube Music refused, as some of `tracks` are in the playlist already:
    /// add them anyway, skip those, or not. `duplicates` names them, by title, when known.
    ConfirmAddDuplicates { playlist_id: String, playlist_title: String, tracks: Vec<Track>, duplicates: Vec<String> },
    /// `info` until it loads; `busy` while a change is on its way; `confirm_off` asks
    /// before turning collaboration off (that removes the collaborators).
    Collaborate { id: String, info: Option<crate::ytm::Collaboration>, busy: bool, confirm_off: bool },
    /// A song's length, how many times it played (once known), the day it was uploaded
    /// (since 1970-01-01, once known) and credits (`track`).
    SongInfo { track: Track, uploaded: Option<i64>, plays: Option<u64>, credits: SongCredits },
    /// An album's or playlist's description, in full under its `title`.
    Description { title: String, text: String },
    /// Manual lyrics search and local file import for a track.
    ManualLyrics(dialogs::ManualLyrics),
    AlbumCover(dialogs::AlbumCover),
}

/// Song info's credits: none to ask for (an upload), on their way, or as they came.
enum SongCredits {
    None,
    Loading,
    Loaded(Vec<crate::ytm::Credit>),
    Failed,
}

#[derive(Default, PartialEq, Eq)]
enum BackupPrompt {
    #[default]
    Hidden,
    Open,
    Dismissed,
}

/// Songs picked in a list for a batch action: Ctrl-click toggles one, Shift-click a range,
/// or the Select button makes every click pick.
#[derive(Default)]
pub struct Selection {
    /// The page the picks belong to; on any other page there are none.
    pub page: Option<Page>,
    /// Row indices into that page's list.
    pub rows: std::collections::BTreeSet<usize>,
    pub anchor: Option<usize>,
    /// Single-clicked row highlighted when Double-click to play is on (without entering selection mode).
    pub focused: Option<usize>,
    /// Select mode: a plain click picks instead of playing.
    pub active: bool,
}

impl Selection {
    pub fn on(&self, page: &Page) -> bool {
        self.page.as_ref() == Some(page) && (self.active || !self.rows.is_empty())
    }

    pub fn is_focused(&self, page: &Page, i: usize) -> bool {
        self.page.as_ref() == Some(page) && self.focused == Some(i) && self.rows.is_empty() && !self.active
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Start select mode on `page` with nothing picked yet.
    pub fn start(&mut self, page: &Page) {
        *self = Self { page: Some(page.clone()), active: true, ..Self::default() };
    }

    /// Highlight row `i` alone and anchor Shift-click ranges without entering selection mode,
    /// clearing any existing picks.
    pub fn only(&mut self, page: &Page, i: usize) {
        *self = Self { page: Some(page.clone()), anchor: Some(i), focused: Some(i), ..Self::default() };
    }

    /// Toggle row `i`, or with `range` pick every row from the last one toggled to it, as
    /// they're `shown` (a list found in or sorted; `None` is the whole list in its order).
    pub fn pick(&mut self, page: &Page, i: usize, range: bool, shown: Option<&[usize]>) {
        if self.page.as_ref() != Some(page) {
            *self = Self { page: Some(page.clone()), ..Self::default() };
        }
        self.focused = None;
        match self.anchor.filter(|_| range) {
            Some(a) => self.rows.extend(find::run(shown, a, i)),
            None => {
                if !self.rows.remove(&i) {
                    self.rows.insert(i);
                }
                self.anchor = Some(i);
            }
        }
    }

    /// Do what a click on row `i` was for (`widgets::row_click`): `true` when it plays.
    pub fn click(&mut self, page: &Page, i: usize, shown: Option<&[usize]>, click: widgets::RowClick) -> bool {
        match click.pick {
            Some(widgets::RowPick::Only) => self.only(page, i),
            Some(p) => self.pick(page, i, p == widgets::RowPick::Range, shown),
            None if click.play => self.focused = None,
            None => {}
        }
        click.play
    }

    /// Keep picked, anchored, and focused rows on the same songs when a list changes.
    pub fn remap(&mut self, old: &[Track], new: &[Track]) {
        if old.iter().map(|t| &t.id).eq(new.iter().map(|t| &t.id)) {
            return;
        }
        let id = |i: usize| old.get(i).map(|t| t.id.as_str());
        let at = |id: &str| new.iter().position(|t| t.id == id);
        let picked: HashSet<&str> = self.rows.iter().filter_map(|&i| id(i)).collect();
        self.rows = new.iter().enumerate().filter(|(_, t)| picked.contains(t.id.as_str())).map(|(i, _)| i).collect();
        self.anchor = self.anchor.and_then(id).and_then(at);
        self.focused = self.focused.and_then(id).and_then(at);
    }
}

pub struct HomeState {
    pub chips: Vec<Chip>,
    pub shelves: Vec<Shelf>,
    pub continuation: Option<String>,
    /// When the next shelves were requested (app time, s), while they load.
    pub loading_more: Option<f64>,
    pub picks_loading: bool,
    pub picks_expanded: bool,
}

pub(super) const HISTORY_LIST: &str = "FEmusic_history";

/// How many songs a queue started from the history still has to come when it asks for more.
const HISTORY_AHEAD: usize = 50;

/// The History tab: the songs loaded so far, and its place in the pages.
pub struct HistoryState {
    pub tracks: Vec<Track>,
    pub pages: HistoryPages,
}

/// Listen again's own page: the cards loaded so far, the token for the page after them,
/// and whether that page is on its way.
pub struct ListenAgainState {
    /// The browse params the page was asked with: a page for other params isn't this one.
    pub params: Option<String>,
    pub cards: Vec<Card>,
    pub continuation: Option<String>,
    /// The tokens asked for so far: one that comes back again ends the list.
    pub used: HashSet<String>,
    pub loading_more: bool,
}

pub struct Channels {
    pub resp_rx: Receiver<Resp>,
    pub audio_rx: Receiver<AudioEvent>,
    pub media_rx: Receiver<MediaControlEvent>,
}

/// Settings › Network's connection test: not run (`None`), running (`Some(None)`), or
/// its answer (works, message).
type ProxyTest = Option<Option<(bool, String)>>;
/// A check of a source's address: `Some(None)` while it runs, then what it found.
type SourceCheck = Option<Option<Result<crate::sources::UserSource, crate::sources::AddError>>>;
/// A test of one of the saved sources: its address, which tells it from the others and is
/// never shown, and what came of it (`None` while it runs).
type SourceTest = Option<(String, Option<Result<(), crate::sources::AddError>>)>;
type PickedCover = (String, anyhow::Result<Vec<u8>>);

pub struct App {
    backend: Backend,
    audio: AudioHandle,
    ch: Channels,
    media: Option<Media>,
    /// Keeps the computer awake while playing.
    awake: Option<crate::awake::Awake>,
    discord: Option<crate::discord::Discord>,
    discord_enabled: bool,
    /// Last state sent to Discord, to send only real changes.
    discord_sent: Option<crate::discord::Card>,
    /// How the card looks: Settings › Connections › Discord.
    discord_prefs: crate::discord::Prefs,
    /// Artists' pictures for the card's badge, by artist id; `None` while asked or when
    /// there's none.
    artist_pics: HashMap<String, Option<crate::discord::Badge>>,
    /// Local WebSocket for a Stream Deck plugin. Off until Connections enables it.
    remote: crate::remote::Remote,
    remote_enabled: bool,
    /// Separate opt-in allowing remote clients to list and add to editable playlists.
    remote_playlists_enabled: bool,
    /// Aeri Link, the paired phones' connection. Off until Connections enables it.
    phones: aerilink::Phones,
    link_enabled: bool,
    /// The Last.fm account scrobbles go to; a sign-in in progress and its outcome.
    lastfm_user: Option<String>,
    lastfm_busy: Arc<AtomicBool>,
    lastfm_result: Arc<std::sync::Mutex<Option<Result<String, String>>>>,
    /// The ListenBrainz account listens go to; the token being typed, a check of it in
    /// progress and its outcome.
    listenbrainz_user: Option<String>,
    listenbrainz_token: String,
    /// The server typed in Settings; starts as the connected one, so a reconnect keeps it.
    listenbrainz_server: String,
    listenbrainz_busy: Arc<AtomicBool>,
    listenbrainz_result: Arc<std::sync::Mutex<Option<Result<String, String>>>>,
    /// The play generation Last.fm and ListenBrainz last heard about, and whether it was
    /// scrobbled.
    scrobble: Option<(u64, bool)>,
    /// Last session's song, restored paused: Play starts it from here.
    resume_at: Option<Duration>,
    /// The next play goes on from a phone: since when it's been where that starts from, and at
    /// what speed.
    joining: Option<(std::time::Instant, f32)>,
    /// That song came from another device's queue, so playing it here is a new play.
    resume_counts: bool,
    /// Song picked on a music video's switch while it was paused: Play starts its song
    /// version, as the switch does while it plays.
    resume_as_song: bool,
    /// When something last played here (unix seconds), to tell whether another
    /// device has played since. When the cross-device queue was last asked for (`now`).
    listened_at: u64,
    queue_checked: Option<f64>,
    pick_up_queue: bool,
    /// Settings › Playback: last session's song plays on from where it stopped when the
    /// app opens. Pending until the first frame has taken the links it was opened with.
    resume_on_open: bool,
    resume_on_open_pending: bool,
    /// Settings › Mini player: shrink the full window while another application is in
    /// front, and expand it again when the application itself is activated.
    auto_mini_on_focus_loss: bool,
    /// The mini player was opened automatically and should expand on application
    /// activation, unless the user interacted with the mini player to focus it.
    focus_mini_active: bool,
    focus_mini_interacted: bool,
    focus_mini_restore_at: Option<f64>,
    /// Focus went elsewhere: when to turn into the mini player if it hasn't come back.
    focus_mini_switch_at: Option<f64>,
    was_focused: bool,
    /// Album / playlist / artist the queue was started from, so its card shows pause.
    queue_source: Option<Target>,
    /// The list the queue was started from (see `QueueList`), kept across launches.
    queue_list: Option<queue::QueueList>,
    /// The name of a source played straight from its card, which isn't kept (see `playing_from`).
    played_title: Option<(Target, String)>,
    played_search: Option<String>,
    played_radio: Option<String>,
    /// Song id to scroll into view once its list is drawn (e.g. after clicking "Playing from"),
    /// paired with the destination page so it can never jump another page.
    scroll_to_song: Option<(Page, String)>,
    /// Asked to play (shuffled?) before its songs are here: a playlist's first page, or
    /// an album's or artist's songs (`Req::PlayCollection`).
    play_pending: Option<(Target, bool)>,
    /// The playlist asked to play didn't load. The error that follows shows, though a
    /// playlist's load is otherwise only something to show (`Req::browses`).
    play_failed: bool,
    /// Albums and playlists asked to go next (`true`) or into the queue before their songs
    /// are here (`Req::PlayCollection`), in the order asked.
    queue_pending: Vec<(Target, bool)>,
    /// The last link to play or open whose answer (`Req::Link`) isn't here yet.
    link_pending: Option<Link>,
    /// Clicks on unlinked artist credits so far, to number each one's lookup.
    link_asks: u64,
    /// The song a link is playing and where in it the link starts it, while it's started
    /// (`play_from_link`).
    link_start: Option<(String, Duration)>,
    /// The last song link in the search box that was looked up: its song, or why there's none.
    link_preview: Option<(Link, Result<Track, String>)>,
    bg: Option<Background>,

    // navigation
    page: Page,
    /// Settings › General › Window › Open on: the page the app starts on.
    start_page: Page,
    back: Vec<Page>,
    forward: Vec<Page>,
    page_changed: f64,
    /// Room the page leaves at its top and bottom for glass it scrolls under.
    page_insets: [f32; 2],
    /// When a video's picture last went to the background, and the cover to go back to.
    video_art_at: f64,
    track_art: Option<crate::art::Art>,
    /// How far the page is scrolled.
    page_scrolled: f32,
    loading: bool,
    /// The current page's request failed with nothing cached: show a retry, not a skeleton.
    load_failed: bool,
    /// It failed because YouTube Music can't be reached: the retry says so, and offers
    /// Downloads, which play without it.
    offline: bool,
    /// The last load number handed out: the page shown's request is `page_load`, the last
    /// Home request `home_load`, so a failure for a page left meanwhile is told apart.
    loads: u64,
    page_load: u64,
    home_load: u64,
    /// When to next ask whether it can be reached again (`Req::Reachable`), while it says
    /// so: `None` until the page has said so a while.
    online_check: Option<f64>,
    /// How long until the check after that, doubling each time up to [`ONLINE_WAIT_MOST`].
    online_wait: f64,
    search_text: String,
    /// Searches made signed out, the last one first. Signed in, the account keeps its own.
    recent_searches: Vec<String>,
    /// What was typed, the search terms for it, and the songs, artists and albums it
    /// most likely means.
    suggestions: (String, Vec<crate::ytm::Suggestion>, Vec<Card>),
    /// The suggestion picked with the arrow keys, which Enter searches (or, past the
    /// terms, plays or opens).
    suggest_sel: Option<usize>,
    /// Bumped when a past search is removed or the account changes: suggestions
    /// requested before that are dropped when they arrive, rather than bring it back.
    suggest_round: u64,
    /// Removals sent and not yet confirmed: the list is asked for again once they're done.
    forgets_pending: u32,
    suggest_due: Option<f64>,

    // page data
    home: Option<HomeState>,
    home_loading: bool,
    /// Home is asked for on the next visit: none has arrived yet, the last request
    /// failed, or something changed it.
    home_stale: bool,
    /// The Home last asked for is a mood's, not the plain feed (kept for the next launch).
    home_mood: bool,
    not_interested: actions::NotInterested,
    explore: Option<Explore>,
    /// The country picked for Explore's charts, until the app closes. None: Settings' own.
    charts_country: Option<String>,
    /// The Moods & genres category last opened.
    mood: Option<crate::ytm::MoodPage>,
    search: Option<SearchResults>,
    /// The search tab picked (YT Music, Library, Uploads) and the search it was picked on:
    /// another search starts on YT Music.
    search_scope: (String, Scope),
    /// Library and Uploads results for the search shown, each loaded when its tab is first picked.
    scoped: Vec<SearchResults>,
    /// A search's Show all, and the search it was opened on: its full song or video list,
    /// loading more as it's scrolled. Back closes it; another search starts without it.
    search_all: Option<(String, Scope, crate::backend::SearchSection)>,
    /// Albums and playlists opened lately, so going back to one shows it at once (and
    /// refreshes it quietly), and their loads under way.
    lists: Lists,
    /// Playlists a sort was asked of, until they load in that order (or it fails).
    sorting: HashMap<String, lists::SortWait>,
    artist: Option<ArtistPage>,
    /// Subscribes and unsubscribes: the one under way, and what they settled.
    subscriptions: actions::Subscriptions,
    library: Option<Library>,
    /// Playlists made here lately, with when: YouTube Music's own list takes a few
    /// seconds to have one, so a library loaded meanwhile is shown with them (#974).
    made_playlists: Vec<(Card, std::time::Instant)>,
    /// When the library was last requested; the sidebar spinner gives up after a while.
    library_requested: std::time::Instant,
    history: Option<HistoryState>,
    /// The place in the history of the queue started from it, with that queue's fill.
    history_queue: Option<(u64, HistoryPages)>,
    /// The pages of it on their way: the tab and the queue can want the same one.
    history_asked: HashSet<String>,
    listen_again: Option<ListenAgainState>,
    /// The last request for it: an earlier one's late answer is dropped.
    listen_again_asked: u64,
    uploads: Option<Vec<Track>>,
    saved_all: Option<SavedAllCache>,
    library_source: LibrarySource,
    upload_albums: Option<Vec<Card>>,
    upload_albums_asked: u64,
    upload_artists: Option<Vec<Card>>,
    upload_artists_asked: u64,
    /// Library › Downloads, read from the download index when the tab opens.
    downloads: Option<Vec<Track>>,
    /// Library › Cached, read from the folder when the tab opens.
    cached: Option<Vec<Track>>,
    /// The play, song and title last noted for it (`name_kept_song`).
    kept_named: Option<(u64, String, String)>,
    /// How many of this session's saves `downloads` has (`downloads::saved_since`).
    downloads_seen: usize,
    offline_playlists: offline_playlists::Snapshots,
    offline_playlist_scope: Option<(String, String)>,
    offline_playlist: Option<String>,
    offline_play_pending: Option<offline_playlists::PendingPlay>,
    /// Albums, playlists and selections downloading now.
    download_runs: Vec<crate::backend::DownloadRun>,
    /// Page snapshots reused by every frame; rebuilt only when their source data changes.
    download_progress_snapshot: Arc<Vec<(String, f32)>>,
    kept_downloaded_snapshot: Arc<Vec<String>>,
    /// Songs a playlist kept downloaded couldn't download as it caught up, this session:
    /// said once, not each time it tries them again.
    kept_failed: HashSet<String>,
    /// Whether a collection's songs are all downloaded, by its id, as its page last
    /// found (with how many songs it had then); cleared when a download finishes.
    all_downloaded: HashMap<String, (u64, bool)>,
    /// Files chosen in the upload dialog, handed over from its thread.
    picked_uploads: Arc<std::sync::Mutex<Option<Vec<std::path::PathBuf>>>>,
    /// A picture chosen for Edit playlist, made a cover (`art::playlist_cover`) on the
    /// picker's thread, with the playlist it's for.
    picked_cover: Arc<std::sync::Mutex<Option<PickedCover>>>,
    /// Settings › Advanced › Export or Import: the file picked, handed over from its thread.
    settings_file: Arc<std::sync::Mutex<Option<settings_file::Picked>>>,
    /// Themes installed from where they're shared, or from a file.
    themes: theme_store::Themes,
    /// Preferences just imported, saved again over the ones in use as the app restarts.
    imported: Option<std::collections::BTreeMap<String, String>>,
    liked: HashSet<String>,
    /// Settings › Downloads › Download liked songs: Liked Music kept downloaded.
    download_liked: bool,
    /// Settings › Downloads › Keep downloaded playlists synced: Download on a playlist also turns on Keep downloaded.
    keep_downloaded_playlists: bool,
    /// The other playlists kept downloaded (their page's More › Keep downloaded): songs
    /// that join them are downloaded too.
    kept_downloaded: Vec<String>,
    /// Kept downloads being checked or waiting for confirmation.
    kept_pending: HashMap<String, crate::backend::KeptDownload>,
    /// Songs added while the list's check or confirmation was pending.
    kept_followup: HashMap<String, Vec<Track>>,
    /// Playlists just turned on, kept once their first download is checked (and, when
    /// it's large, confirmed): until then they aren't saved as kept.
    kept_asking: HashSet<String>,
    ratings: ratings::Ratings,
    rating_settings: ratings::Settings,
    selection: Selection,
    find: find::ListFind,
    account_name: Option<String>,
    account_avatar: Option<String>,
    /// The signed-in account's channels and which one is used, once Settings asked.
    channels: Option<crate::backend::Channels>,
    /// When they were last asked for (`ui.input` time).
    channels_asked: Option<f64>,
    /// The channel being switched to, named for the toast once it's done.
    switching_to: Option<String>,
    /// Last launch's playlists, shown in the sidebar until the library arrives.
    sidebar_cache: Option<Vec<Card>>,
    /// Playlists kept at the top of the sidebar and Library › Playlists, last pinned first.
    pinned: Vec<String>,
    /// Playlists left out of the sidebar, still in Library › Playlists to show again.
    hidden: Vec<String>,
    /// The playlist last picked to add songs to: Ctrl+click on Add to playlist adds to it.
    last_add_playlist: collections::LastPicked,
    /// Such adds YouTube Music hasn't answered yet.
    quick_adds: collections::QuickAdds,

    // playback
    /// Where long tracks (podcast episodes, mixes) were left, to pick up from there.
    resume: resume::Points,
    /// The song each playlist was played up to, for its Resume.
    left_lists: resume::Lists,
    /// The track playing, once it has started, for where it's left to be noted when another starts.
    left_from: Option<String>,
    /// The track about to start was picked (clicked, a list played, one jumped to in the
    /// queue), rather than come to by Next, the queue running on or radio: only then
    /// does a long one pick up where it was left.
    picked: bool,
    queue: Queue,
    generation: u64,
    /// Monotonic counter for assigning play and staged-gapless generation numbers without collisions.
    gen_counter: u64,
    /// Next song staged into the audio engine ahead of the current track's end for gapless playback.
    staged: Option<StagedNext>,
    buffering: bool,
    /// Where the song still loading (`buffering`) is to start: the player has no position for it yet.
    starting_at: Duration,
    /// Unplayable songs skipped in a row; a run of them stops playback instead of
    /// racing through the queue.
    skip_streak: u32,
    /// Times the current song was reopened after its download failed.
    recoveries: u32,
    autoplay: bool,
    /// Settings › Playback › Double-click to play songs: single click selects a song row, double-click plays it.
    double_click_to_play: bool,
    queue_up_next: bool,
    keep_queued_on_play: bool,
    hide_disconnected_outputs: bool,
    /// The level volume normalization brings songs to.
    normalize: crate::audio::Normalize,
    log_volume: bool,
    /// How far a notch of the wheel, or Volume up / down, moves the volume, in percent.
    volume_step: u32,
    /// Pausing and playing again fade, rather than cut off and start at once.
    pause_fade: bool,
    /// Songs end where they go silent for good.
    skip_silence: bool,
    /// Music keeps the screen on and unlocked too, not only a video.
    keep_screen_on: bool,
    high_quality: bool,
    backup_stream: bool,
    /// Settings › Account: the account counts as having YouTube Music Premium, for when
    /// the check misses it (#1220).
    music_premium: bool,
    /// Settings › Storage › Keep played songs on disk, and the size it's kept to (GB).
    audio_cache: bool,
    audio_cache_gb: u32,
    /// Settings › Storage › Keep listening history, and the history itself.
    listening_on: bool,
    listening: crate::history::History,
    /// Settings › Playback › Find speakers on your network, which network speakers need.
    local_network: bool,
    backup_prompt: BackupPrompt,
    reveal_backup_setting: bool,
    backup_setting_highlight_until: f64,
    /// Play an official music video as its song version when one is found.
    play_songs: bool,
    /// Show music videos moving, playing their own audio to stay in time.
    show_video: bool,
    /// The tallest a music video plays at, one of [`VIDEO_QUALITIES`].
    video_quality: u32,
    /// The video on show or on its way, by id. Its lookup goes on while the `Arc` is here.
    video: Option<(String, Option<crate::video::Player>, std::sync::Arc<()>)>,
    video_frame: Option<egui::TextureHandle>,
    /// The size of the latest video looked up, by id: its place has the video's shape before
    /// the first picture is here, and when it's switched back to.
    video_size: Option<(String, egui::Vec2)>,
    /// Full screen fills the screen with the video, past the black bars that came with it.
    video_fill: bool,
    /// The video's picture inside those bars, as a fraction of the frame, widened frame by
    /// frame, and when it was last looked at.
    video_content: Option<egui::Rect>,
    video_content_at: f64,
    /// The glow around a video, from its colours.
    ambient_light: bool,
    glow: Option<nowplaying::Glow>,
    /// Animated covers in Now playing, where Apple Music has one for the song.
    animated_covers: bool,
    /// The song's animated cover: looked up, then playing.
    cover_clip: Option<nowplaying::CoverClip>,
    /// The song whose album was last asked for (`ask_album`): once a play.
    album_asked: Option<String>,
    /// The colours of the animated cover's first frame (and its song's): the accent and
    /// background while it's on screen.
    clip_art: Option<(String, crate::art::Art)>,
    hide_search_videos: bool,
    /// Show music videos and video shelves in the Home feed.
    home_videos: bool,
    /// Render Home music video cards in 16:9 widescreen instead of 1:1 square.
    home_video_widescreen: bool,
    /// Leave explicit songs out of lists and the queue.
    hide_explicit: bool,
    /// Podcast shows and episodes on Home, in search and in the library.
    show_podcasts: bool,
    /// Now playing's Comments panel. Off by default.
    show_comments: bool,
    /// With them, ask YouTube for its Restricted Mode too.
    restricted_mode: bool,
    /// Settings › Song info: the language and country titles and names come in.
    locale: crate::locale::Locale,
    /// The song version playing in place of the current music video, or the music video
    /// playing in place of the current song.
    playing_as: Option<PlayingAs>,
    /// The play (its generation) whose music video is still being looked up as a song:
    /// whether a song version or the video plays isn't known yet.
    song_lookup: Option<u64>,
    /// The Song/Video switch's choice for the current play, apart from the "Show music
    /// videos" setting and the remembered choice for the queue.
    video_choice: Option<VideoChoice>,
    /// The Song/Video side picked by hand for this queue: songs after it start the same
    /// way (Video where a music video is available), until a new queue or the setting.
    video_pref: Option<bool>,
    /// Songs' music videos, for the Song/Video switch: looked up once each (`None`: it has
    /// none, or the answer hasn't come yet).
    music_videos: std::collections::HashMap<String, Option<crate::ytm::MusicVideo>>,
    /// Where the music plays ("Play on"), and its name, for when it's not there; and the
    /// sound cards last listed there.
    destination: crate::destination::Destination,
    destination_name: String,
    output_devices: Vec<crate::audio::OutputDevice>,
    /// When speakers were last wanted here (the "Play on" menu up, or the setting turned on):
    /// with the music playing on this computer, looking for them stops a while after.
    speakers_wanted: Option<std::time::Instant>,
    /// The two devices the switch shortcut jumps between (Settings > Playback pins them; the
    /// shortcut is unset until it's picked). Sound cards alone, never the same one twice, and
    /// these belong to this computer like the picked device does.
    pinned_a: Option<Pin>,
    pinned_b: Option<Pin>,
    /// The sound cards the pin pickers offer, listed when one opens. Kept apart from
    /// `output_devices`, which is listed around the device playing.
    pin_devices: Vec<crate::audio::OutputDevice>,
    /// The language picked in Settings (`None`: the system's), saved; this run shows
    /// [`crate::i18n::current`] until the next start.
    language: Option<String>,
    /// The radio asked for and not answered yet, by its ask (`Req::Radio`). An answer for
    /// any other is for a queue since replaced.
    radio_pending: Option<u64>,
    /// How many radios have been asked for: the last one's ask.
    radio_asks: u64,
    /// The last radio asked for by Autoplay at the queue's end (`top_up`), rather than by
    /// Start radio: unchecking Autoplay before it comes drops it (#648).
    radio_top_up: Option<u64>,
    /// The radio asked for by a chip over Up next, and the chip's mix (`pick_radio_chip`).
    radio_chip: Option<(u64, String)>,
    /// Smart shuffle (Settings › Playback): songs from a radio mixed in while shuffled; and
    /// the song whose radio is on its way for it.
    smart_shuffle: bool,
    shuffle_mode: ShuffleMode,
    smart_shuffle_enabled: bool,
    smart_shuffle_every: u8,
    shuffle_unplayed_albums: bool,
    smart_seed: Option<String>,
    /// The last song ended with nothing after it: radio carries on from there.
    ended: bool,
    seek_drag: Option<f32>,
    /// The mouse wheel over a seek bar: where it's seeking to until it rests.
    seek_wheel: seek_wheel::SeekWheel,
    /// The mouse wheel over a cover, which sets the volume.
    volume_wheel: volume_wheel::VolumeWheel,

    // visuals
    art_key: Option<String>,
    /// `art_key`'s song got no cover: asked again next time, in case it was the network.
    art_uncovered: bool,
    art_changed: f64,
    art_brightness: f32,
    /// The art the background is fading out from (see `art_blend_at`): each cover is
    /// dimmed for its own brightness until the fade is over.
    art_prev: FadingArt,
    accent: Color32,
    /// The cover accent being faded out from, as `accent` comes in with the background.
    accent_from: Color32,
    /// `art_blend_at` for this frame.
    art_blend: f32,
    /// Selected theme (see `preset.rs`).
    theme_id: String,
    /// Preset whose chrome (glass, corner radius) is installed in the egui style.
    chrome_applied: Option<String>,
    /// Light or dark pages (the app's own theme's; see `light_pages`).
    appearance: theme::Appearance,
    /// The theme's accent colour, the system's or the listener's own.
    accent_source: AccentSource,
    /// The play button and volume slider in the accent colour, like the progress line.
    accent_controls: bool,
    anim_bg: bool,
    /// The animated background's speed and brightness, as multiples of the theme's.
    bg_speed: f32,
    bg_brightness: f32,
    /// How fast the interface animates, as a multiple of the theme's.
    anim_speed: f32,
    /// One colour behind the pages and Now playing, instead of the album art or gradient.
    flat_bg: bool,
    /// The colour, once picked. None uses the theme's own flat colour.
    flat_color: Option<egui::Color32>,
    /// Panels frost what's behind them, in themes that have them do so.
    glass_on: bool,
    /// The app's own title bar: the window buttons square along the top right, not in a notch.
    classic_titlebar: bool,
    /// Now playing can show Up next in a column beside the lyrics.
    np_queue_beside: bool,
    np_playlist: bool,
    /// The player bar leaves while now playing shows lyrics (`nowplaying::tuck_bar`), how far
    /// out of the window it is (0..1), and when something last held it there.
    lyrics_hide_bar: bool,
    bar_away: f32,
    bar_held: f64,
    /// How Now playing shows the song, as picked, and as shown: it goes over to a new one
    /// through a fade (`np_controls::settle_look`), this far through it.
    np_look: np_controls::Look,
    np_look_shown: np_controls::Look,
    np_look_fade: f32,
    /// Settings › Appearance: Now playing's controls leave once nothing moves.
    np_rest: bool,
    /// How much of them shows (`np_controls::rest`).
    np_controls: f32,
    /// The same with full screen's own way counted in: what its header, and the buttons over
    /// its lists, fade by (`nowplaying::body`).
    np_shown: f32,
    /// The room they leave above and below the panel, as they go.
    np_room: [f32; 2],
    /// Where its tabs are, over the panel. `None`: there's no room for them there, and they're
    /// among the header's buttons.
    np_tabs: Option<egui::Rect>,
    /// Now playing's cover goes without the song's title and artist while lyrics show.
    lyrics_hide_title: bool,
    /// Now playing has the room for that, open or not, as of the last frame.
    np_beside_fits: bool,
    reactive_bg: bool,
    /// Bars along the bottom of now playing that move with the music (off unless switched on).
    visualizer: bool,
    /// Whether spectrum DSP is currently useful on a visible, playing surface.
    spectrum_running: bool,
    /// Last visualizer preference seen by the visibility sync, including settings changes.
    spectrum_setting: bool,
    /// Bright album art is darkened behind now playing and the pages, for the text over it.
    dim_bright: bool,
    /// Whether a mouse wheel's notches glide (#447). Touchpads scroll as before.
    smooth_scroll: bool,
    always_show_scrollbars: bool,
    compact_collection_actions: bool,
    /// Playback and animations run at the screen's refresh rate, not 10 to 60 fps.
    high_refresh: bool,
    /// Whether scrolling with the trackpad pulls a page past its ends and springs it back (macOS only).
    rubber_band: bool,
    /// The progress line's knob shown all the time, not only on hover.
    seek_knob_always: bool,
    /// Seek bars show the song's shape (see `waveform`).
    waveform_seek_bar: bool,
    /// The quality pill beside the playing song's name, rather than only in Now playing's
    /// header.
    quality_badge: bool,
    /// Center the search box in the top bar when there is room.
    centered_search_bar: bool,
    /// On a wide song list, the artists in a column of their own instead of under the title.
    artist_column: bool,
    playlist_track_numbers: bool,
    /// Leave every cover as the neutral tile and fetch none (see `crate::covers`).
    hide_covers: bool,
    /// The time left in place of the song's length beside a running time (click the time).
    time_left: bool,
    /// Skip the parts of music videos SponsorBlock marks as not music.
    sponsorblock: bool,
    /// Play consecutive songs without a pause between them (Settings › Playback).
    gapless: bool,
    /// Crossfade between songs, and over how many seconds.
    crossfade: bool,
    crossfade_secs: u32,
    crossfade_style: crate::audio::CrossfadeStyle,
    /// Also crossfade when skipping or picking a song.
    crossfade_skips: bool,
    /// The equalizer: whether it's on, its bands (dB) and whether it keeps clear of clipping.
    eq_on: bool,
    eq_gains: crate::audio::eq::Gains,
    eq_no_clip: bool,
    /// Crossfeed, mono and balance.
    stereo: crate::audio::stereo::Settings,
    /// Playback speed: whether it's on (saved, and it puts a button in the player bar),
    /// and the speed (not saved: 1× each launch).
    tempo_on: bool,
    speed: f32,
    /// Speed changes the tempo only, not the pitch (saved; on unless switched off).
    keep_pitch: bool,
    /// Transpose, in semitones, from the speed button's card: the pitch without the
    /// tempo (not saved: 0 each launch, like the speed).
    transpose: i32,
    /// The reverb, 0 (off) to 100: not saved either, so it's never left on unnoticed
    /// for every song. Its room is saved, as a taste.
    reverb: u8,
    reverb_room: crate::audio::reverb::RoomSize,
    /// The bass boost, 0 (off) to 100: not saved, like the reverb.
    bass: u8,
    /// The pitch goes with the speed for now, whatever `keep_pitch` says (not saved).
    pitch_follows: bool,
    /// Songs with a sound of their own. While one plays, the equalizer and the speed's
    /// fields above are that song's, and the usual ones wait in here.
    song_sound: song_sound::SongSound,
    /// Sing's vocal level, in percent: how much of the singer is kept while Sing is on.
    sing_level: u8,
    /// The next song starts because this one is ending: crossfade into it.
    handoff: bool,
    /// The sleep timer, when it's set (not saved).
    sleep: Option<Sleep>,
    /// SponsorBlock segments for a video, and when one was last skipped.
    segments: Option<(String, Vec<crate::sponsorblock::Segment>)>,
    segment_skipped: Option<std::time::Instant>,
    /// YouTube's "Most replayed" graphs this run, for what played and the hearts pointed at,
    /// by video id: `None` while one is on its way, or when the video has none.
    heatmaps: HashMap<String, Option<crate::heatmap::Heatmap>>,
    /// The shapes of the songs played this run, by video id (`None`: the song has none), and
    /// the play one was last asked for in: one that didn't come is asked for again in the next.
    waveforms: HashMap<String, Option<crate::waveform::Waveform>>,
    waveform_asked: Option<u64>,
    /// The same videos' public like counts, from the same answers: `None` while on their
    /// way, or when they're hidden.
    likes: HashMap<String, Option<u64>>,
    /// A-B repeat's stretch, and when it last went back to its start.
    ab_loop: Option<ab_loop::AbLoop>,
    loop_sought: Option<std::time::Instant>,
    /// The system-wide media shortcuts.
    hotkeys: hotkeys::State,
    /// Background animation clock: advances only while music plays, so pausing
    /// freezes the motion instead of jumping when resumed.
    bg_time: f64,
    /// Clock of a theme's turning or pulsing cover, at Background speed.
    layer_time: f64,
    /// Clock of a theme's floating lights, at Background speed. Frozen while paused, as `bg_time`.
    drift_time: f64,
    last_frame: f64,
    search_rect: Option<egui::Rect>,
    search_focused: bool,
    /// Give the search box its focus back (removing a past search takes it away).
    search_refocus: bool,
    /// A past search was removed during the current press: the rows below slide up
    /// under the held pointer, and must not go too.
    forget_held: bool,
    /// A suggested song's or album's menu is open over the dropdown, which stays for it.
    search_menu: bool,
    /// The past search being removed (its token) and when: it folds away first.
    forgetting: Option<(String, f64)>,
    /// Smooth scrolling: wheel distance still to be scrolled, or a touchpad coast.
    wheel: wheel::Glide,
    /// Middle-click autoscroll (#478).
    autoscroll: autoscroll::Autoscroll,

    // now playing
    np_open: bool,
    np_tab: NpTab,
    related: related::State,
    suggested: suggested::State,
    /// Settings › Content: the suggested songs under your own playlists.
    playlist_suggestions: bool,
    queue_open: bool,
    /// The side Up next's width, as its left edge was last dragged to.
    queue_w: f32,
    /// Where the queue floats over the page in a narrow window, as last drawn.
    queue_float: Option<egui::Rect>,
    /// A song row being dragged.
    row_drag: Option<row_drag::RowDrag>,
    /// Settings: open (a sheet over the page), the category on show, and what its search
    /// box is looking for.
    settings_open: bool,
    settings_tab: pages::SettingsTab,
    settings_query: String,
    /// In a narrow window, a category rather than the list of them.
    settings_page: bool,
    palette: palette::Palette,
    fullscreen: bool,
    /// Full screen is the video alone, its controls showing while the pointer moves.
    video_full: bool,
    /// The mini player: the window shrunk to a strip.
    mini: mini::Mini,
    /// Every source's lyrics for the current song (by video ID).
    lyrics: Option<(String, LyricsSet)>,
    /// Whether the current song's lyrics were manually chosen or imported by the user.
    lyrics_custom: bool,
    /// Monotonic counter for matching manual lyrics search responses.
    manual_lyrics_gen: u64,
    /// Custom-lyrics saves and resets per song, so a late answer doesn't undo a newer one.
    lyric_edits: lyrics_ask::LyricEdits,
    /// Romanization/translation for one source's lines.
    lyrics_extras: Option<LyricsExtras>,
    /// Which extras are in hand or not needed for the shown lyrics, so each is requested once.
    extras_asked: Option<playback::ExtrasAsked>,
    /// Bumped by every extras request, and when the shown lyrics change under one still on
    /// its way (a custom pick, a reset), so only the latest request's answer is shown.
    lyrics_extras_gen: u64,
    /// When the playing song's lyrics are asked for (`ask_lyrics`).
    lyrics_ask: lyrics_ask::LyricsAsk,
    show_roman: bool,
    roman_only: bool,
    show_trans: bool,
    /// Lines move on quickly, the extension's way, whatever the theme's timing.
    quick_lyric_scroll: bool,
    /// Synced lyrics animate at the screen's refresh rate rather than 60 fps.
    lyrics_full_rate: bool,
    /// The last frame's lyrics asked for the next at the screen's rate: `frame_pace` doesn't hold it.
    full_rate_frame: bool,
    /// A song plays and something on screen has the window past a still page's frame rate:
    /// the sidebar's bars move along, without asking for that rate themselves.
    quick_frames: bool,
    lyric_prefs: lyric_prefs::Prefs,
    lyric_view: karaoke::View,
    lyric_clock: lyric_prefs::Clock,
    /// Rotation of a "record" cover (radians); advances only while playing.
    record_angle: f64,

    // account / misc
    logged_in: bool,
    /// The Spotify transfer, running on the network runtime.
    transfer: Arc<crate::transfer::Transfer>,
    xfer: transfer::Setup,
    /// Recognize song (Shazam): what it's doing or found.
    recognize: Arc<crate::recognize::Recognizer>,
    /// It paused our playback to listen; play again once it has.
    recognizing: recognize::Recognizing,
    recognized: recognized::Recognized,
    /// Alt over a song row: the preview of its hook it's playing.
    hook_preview: hook_preview::HookPreview,
    /// Listen together: the room we're in, if any.
    jam: jam::Session,
    /// The Recap page, its story and share cards.
    recap: recap::Recap,
    signing_in: Arc<AtomicBool>,
    cookie_import_open: bool,
    cookie_input: String,
    toast: Option<(String, f64)>,
    toast_after_unlike: Option<String>,
    /// What the toast up now can undo.
    undo: Option<undo::Undo>,
    /// Removals from the library sent and not answered yet.
    library_removals: undo::LibraryRemovals,
    /// The folder a toast's Open folder opens, with the toast it's for (an export's).
    toast_folder: Option<(String, std::path::PathBuf)>,
    /// Whether the downloads move to the folder by the app's new name.
    move_downloads: move_downloads::MoveDownloads,

    // updates
    updater: Option<crate::update::Updater>,
    /// The cache Settings › Storage measures and clears.
    storage: crate::cache::Storage,
    auto_update: bool,
    /// Updates from the nightly channel rather than stable.
    update_nightly: bool,
    /// When the last automatic update check ran (app time, s).
    update_checked: Option<f64>,
    update_announced: bool,
    /// The last version a packaged copy said was out, so it says so once per version.
    update_seen: Option<String>,
    /// Update version dismissed for the rest of this session (hides the sidebar banner).
    update_dismissed: Option<String>,
    /// Release notes dialog (update ready, or "See all notes").
    notes_dialog: Option<notes::NotesDialog>,
    /// Version whose "Updated to" card is showing, on the first launch after an update.
    whats_new: Option<String>,
    /// The user picked "Restart to update": install on exit, then relaunch.
    restart_for_update: bool,
    /// Settings › Network: the saved proxy setting (`proxy::active()` is this run's),
    /// the mode picked on the page, the custom address being typed, its error, and
    /// the last connection test (`Some(None)` while one runs).
    proxy_saved: crate::proxy::Setting,
    proxy_mode: crate::proxy::Setting,
    proxy_url: String,
    proxy_error: Option<String>,
    proxy_test: Arc<std::sync::Mutex<ProxyTest>>,
    /// Settings › Playback › Sources: the address being typed, the check of it, and what
    /// there is to say of the last change (an error when `false`); and the test of one
    /// that's saved.
    source_url: String,
    source_check: Arc<std::sync::Mutex<SourceCheck>>,
    source_note: Option<(bool, String)>,
    /// Settings › Network › DNS: the saved DNS-over-HTTPS setting (`dns::active()` is this
    /// run's), the mode picked on the page, the custom DoH URL being typed, and its error.
    dns_saved: crate::dns::Setting,
    dns_mode: crate::dns::Setting,
    dns_url: String,
    dns_error: Option<String>,
    source_test: Arc<std::sync::Mutex<SourceTest>>,
    /// Close and start again (the proxy changed).
    restart_app: bool,
    /// The media controls' cover as a local file (video id, `file://` path), fetched
    /// through the proxy: Windows would otherwise download the URL itself, directly.
    media_cover: Arc<std::sync::Mutex<Option<(String, String)>>>,

    // window
    /// Clicking × hides the window to the tray instead of quitting.
    close_to_tray: bool,
    /// Settings › General › Open when you sign in.
    autostart: crate::autostart::Start,
    /// Why the system's list of apps to start couldn't be changed, shown under the setting.
    autostart_error: Option<String>,
    /// A launch at sign-in that opens minimized or in the tray, until the first frame does it.
    start_hidden: Option<crate::autostart::Start>,
    /// A left click on the tray icon plays or pauses instead of bringing the window back
    /// (on some Linux desktops a click opens the icon's menu instead).
    tray_click_plays: bool,
    /// Settings › Window › Keep the window on top: the full window's, not the mini player's.
    window_on_top: bool,
    /// When a tray click that plays or pauses came, while it may still turn out a double-click.
    tray_click: Option<std::time::Instant>,
    /// When a tray click last showed or hid the window, so a double-click does it only once.
    tray_toggled: Option<std::time::Instant>,
    /// Linux, Wayland session: an X11 window from the next start, so the mini player can
    /// stay above other windows.
    mini_x11: bool,
    /// Settings › Advanced: draw with wgpu (Vulkan) from the next start (renderer.rs).
    pub(super) wgpu_renderer: bool,
    /// Settings › Advanced: opt out of RivaTuner Statistics Server overlay on Windows (rtss.rs).
    pub(super) disable_rtss: bool,
    /// The title bar, mini player and window material saved for the next start. Kept here,
    /// as Settings compares them with this run's in every frame.
    titlebar_saved: titlebar::Choice,
    pill_saved: bool,
    backdrop_saved: crate::backdrop::Backdrop,
    /// Settings › Appearance › App icon (`appicon::ALL` id).
    app_icon: &'static str,
    /// The tray icon, while "Close to tray" is on.
    tray: Option<crate::tray::Tray>,
    /// The window's title as last set (`sync_title`).
    window_title: String,
    /// Settings › Window: a notification for each new song while the window is in the background.
    song_notifications: bool,
    /// Settings › Window: the song in the OS's media controls, which take play and pause from there.
    media_controls: bool,
    /// Made when first needed.
    notifier: Option<crate::notify::Notifier>,
    /// The playback generation last looked at for a notification, and its song.
    notified: Option<(u64, String)>,
    /// The tray icon couldn't be made (e.g. no D-Bus at launch): don't try again, × quits.
    tray_failed: bool,
    /// Close to tray was on when the app opened, or has had its icon since: a desktop with
    /// no tray (Linux) doesn't turn it off then, as the tray may only be late or restarting.
    tray_wait: bool,
    /// Why the tray can't work on this system (`tray::Unsupported`), shown under the
    /// setting, which turned itself off.
    tray_error: Option<String>,
    /// × has hidden the window behind the tray icon.
    in_tray: bool,
    /// Wayland: the minimized window has lost focus, so focus means it's back.
    tray_left_focus: bool,
    /// Closing for real (Quit from the tray, restart to update): don't hide.
    exiting: bool,
    /// Minimized, hidden in the tray, or out of sight behind other windows (`occluded`):
    /// nothing is drawn.
    window_hidden: bool,
    /// The full window is up but can't be seen: other windows cover it, or it's on
    /// another virtual desktop. Its geometry is still worth saving.
    occluded: bool,
    /// Tells winit when the window gets covered or uncovered, where the OS doesn't (Windows).
    occlusion: crate::occluded::Watch,
    /// When the app last saved (`save_hidden`).
    last_saved: std::time::Instant,
    /// When the window was last hidden (`trim_hidden`).
    hidden_since: Option<std::time::Instant>,
    /// How far giving memory back has got while hidden.
    trim: Trim,
    /// eframe's saved window geometry ("window") from the last time it was visible.
    good_window: Option<String>,
    /// The sidebar is a narrow icon rail.
    sidebar_collapsed: bool,
    actions: Vec<Action>,
    dialog: Option<Dialog>,
    /// What the Add to playlist dialog's Done sent, until YouTube Music answers.
    done_adds: dialogs::DoneAdds,
    download_confirmations: dialogs::DownloadConfirmations,
    /// Settings › General › Sharing: copy and share links as youtube.com rather than
    /// music.youtube.com.
    youtube_links: bool,
    /// Home sections hidden from their ⋮ menu, by their title as shown.
    hidden_home: Vec<String>,
    /// Songs and artists hidden from their menus: the queue skips their songs. Shared with
    /// the menus (`widgets::song_hidden`, `widgets::artist_hidden`).
    pub hiding: Arc<hidden::Hidden>,
    share_pending: Option<String>,
    smoke: Option<String>,
    /// The one part of egui's memory that's saved (see `save`).
    zoom: f32,
}

/// Longest crossfade offered, in seconds.
pub(super) const CROSSFADE_MAX: u32 = 12;

/// A pinned device: where it plays, and its name as it was picked.
pub(super) type Pin = (crate::destination::Destination, String);

/// A pinned device from its saved keys: where it plays and its name together, an empty
/// id meaning nothing pinned.
fn pinned(id: Option<String>, name: Option<String>) -> Option<Pin> {
    let id = id.filter(|i| !i.is_empty())?;
    Some((crate::destination::Destination::parse(&id), name.unwrap_or_default()))
}

/// The two pins as saved, the second let go when it's the first again: switching between
/// them would go nowhere, and its picker doesn't offer the other pin's device.
fn distinct_pins(a: Option<Pin>, b: Option<Pin>) -> (Option<Pin>, Option<Pin>) {
    let b = b.filter(|b| a.as_ref().is_none_or(|a| a.0 != b.0));
    (a, b)
}

/// The theme to open with: `set` (a dev hook) if there's one, else the saved one, by the id
/// it has now.
fn saved_theme(set: Option<String>, get: &dyn Fn(&str) -> Option<String>) -> String {
    // The old "Classic theme" switch is the Classic theme now.
    let id = set.or_else(|| get("default_theme").filter(|v| v == "1").map(|_| "classic".to_owned())).or_else(|| get("theme"));
    crate::preset::current_id(id.as_deref().unwrap_or(crate::preset::DEFAULT_ID)).to_owned()
}

/// The equalizer's bands as saved: ten comma-separated dB values.
fn parse_gains(s: &str) -> Option<crate::audio::eq::Gains> {
    let mut out = [0.0; 10];
    let mut parts = s.split(',');
    for g in &mut out {
        *g = parts.next()?.trim().parse::<f32>().ok().filter(|v| v.is_finite())?.clamp(-crate::audio::eq::MAX_DB, crate::audio::eq::MAX_DB);
    }
    parts.next().is_none().then_some(out)
}

/// How many searches made signed out are kept: as many as the account's list shows.
const RECENT_SEARCHES: usize = 8;

/// Notes a search made signed out, the last one first.
fn remember_search(searches: &mut Vec<String>, query: &str) {
    let query = query.trim();
    if query.is_empty() {
        return;
    }
    searches.retain(|q| q != query);
    searches.insert(0, query.to_owned());
    searches.truncate(RECENT_SEARCHES);
}

#[cfg(test)]
mod recent_search_tests {
    use super::{RECENT_SEARCHES, remember_search};

    #[test]
    fn a_search_made_again_moves_up_and_the_oldest_go() {
        let mut searches = Vec::new();
        for q in ["  first ", "second", " first", "   "] {
            remember_search(&mut searches, q);
        }
        assert_eq!(searches, ["first", "second"]);
        for n in 0..RECENT_SEARCHES {
            remember_search(&mut searches, &n.to_string());
        }
        assert_eq!(searches.len(), RECENT_SEARCHES);
        assert_eq!(searches[0], (RECENT_SEARCHES - 1).to_string());
        assert!(!searches.contains(&"first".to_owned()));
    }
}

struct LyricsExtras {
    video_id: String,
    source: String,
    asked_target: String,
    target: String,
    extras: crate::translate::Extras,
}

impl App {
    /// While the window is hidden, when the next thing that goes by the clock is due.
    /// `None`: nothing is, and only an event (the audio thread's, a click on the tray)
    /// wakes it.
    fn hidden_wait(&self, playing: bool) -> Option<Duration> {
        let sleep = match self.sleep {
            Some(Sleep::At(at)) => Some(at.saturating_duration_since(std::time::Instant::now())),
            _ => None,
        };
        // A song loading: its stalls and retries are timed by frames.
        let buffering = self.buffering.then_some(Duration::from_secs(1));
        // A jam keeps in step with the others' positions.
        let jam = self.jam.active().then_some(Duration::from_secs(1));
        // MPRIS widgets count the position on themselves: now and then, it's checked for
        // drift (`media.rs`, `sync`). Windows and macOS keep it themselves.
        let mpris = (cfg!(all(unix, not(target_os = "macos"))) && playing && self.media.is_some() && !self.is_live())
            .then_some(Duration::from_secs(5));
        [self.scrobble_wait(), sleep, buffering, jam, mpris].into_iter().flatten().min()
    }

    /// Keep the audio thread's spectrum work tied to the one surface that shows it: now
    /// playing's visualizer. The playing row's bars are drawn without it.
    fn sync_spectrum(&mut self) {
        let running = !self.window_hidden
            && !self.mini.busy()
            && self.playing()
            && self.np_open
            && self.current().is_some()
            && self.visualizer
            && !self.phone_plays()
            && self.shown_video().is_none();
        if running != self.spectrum_running || self.visualizer != self.spectrum_setting {
            self.audio.set_spectrum(running);
            self.spectrum_running = running;
            self.spectrum_setting = self.visualizer;
        }
    }

    pub fn new(
        backend: Backend,
        audio: AudioHandle,
        ch: Channels,
        media: Option<Media>,
        bg: Option<Background>,
        storage: Option<&dyn eframe::Storage>,
        language: Option<String>,
    ) -> Self {
        let get = |k: &str| storage.and_then(|s| s.get_string(k));
        // Dev hook: YTM_FONT=<font name> tries a font without saving it.
        theme::set_font_choice(&dev_var("YTM_FONT").map(str::to_owned).or_else(|| get("font")).unwrap_or_default());
        theme::set_lyric_font_choice(&get("lyric_font").unwrap_or_default());
        let discord_enabled = get("discord_enabled").is_none_or(|v| v == "1");
        let remote_enabled = get("remote_enabled").is_some_and(|v| v == "1");
        let remote_playlists_enabled = get("remote_playlists_enabled").is_some_and(|v| v == "1");
        let link_enabled = get("link_enabled").is_some_and(|v| v == "1");
        let link_stamp = get(crate::aerilink::STAMP).and_then(|v| v.parse().ok()).unwrap_or(0);
        let sing_on = get("sing_on").is_some_and(|v| v == "1");
        let sing_model = get("sing_model");
        let app_icon = crate::appicon::load(backend.data_dir());
        let offline_playlist_scope = backend.playlist_cache_scope();
        let offline_playlists = offline_playlists::Snapshots::load(backend.data_dir(), offline_playlist_scope.as_ref());
        let wgpu_renderer = crate::renderer::load(backend.data_dir()) == crate::renderer::Renderer::Wgpu;
        let disable_rtss = crate::rtss::load(backend.data_dir());
        let titlebar_saved = titlebar::Choice::load(backend.data_dir());
        let pill_saved = mini::pill_saved(backend.data_dir());
        let backdrop_saved = crate::backdrop::load(backend.data_dir());
        // Updates reinstall the shortcuts. The installer gives them the chosen icon, but
        // one from before it did, or run as another (admin) account, doesn't, and an
        // all-users install gives them the icon of whoever ran it.
        crate::appicon::sync_shortcuts_at_launch(app_icon, backend.data_dir());
        crate::downloads::init(
            backend.data_dir(),
            &get("download_dir").unwrap_or_default(),
            &get("download_default").unwrap_or_default(),
            get("download_folder_per_list").is_some_and(|v| v == "1"),
            crate::downloads::FileLyrics::from_key(&get("download_lyrics").unwrap_or_default()),
            crate::downloads::FileFormat::from_key(&get("download_format").unwrap_or_default()),
            get("download_opus_only").is_some_and(|v| v == "1"),
        );
        crate::downloads::set_per_artist(get("download_folder_per_artist").is_some_and(|v| v == "1"));
        crate::downloads::set_opus_as_ogg(get("download_opus_as_ogg").is_some_and(|v| v == "1"));
        crate::downloads::set_cleanup(get("kept_cleanup").is_some_and(|v| v == "1"));
        crate::sources::set_downloads(get("sources_downloads").is_some_and(|v| v == "1"));
        crate::lastfm::init(backend.data_dir());
        let logged_in = backend.is_logged_in();
        saved::reset(logged_in);
        // Before any request: a song started at launch (dev hooks) must see this setting.
        backend.set_high_quality(get("high_quality").is_none_or(|v| v == "1"));
        let backup_stream = get("backup_stream").is_some_and(|v| v == "1");
        backend.set_backup_stream(backup_stream);
        let music_premium = get("music_premium").is_some_and(|v| v == "1");
        backend.set_music_premium(music_premium);
        // On unless turned off: it's only shared with a phone that's switched on for it. Test instances keep nothing.
        let listening_on = get("listening_history").is_none_or(|v| v == "1");
        let listening = crate::history::History::start(backend.data_dir(), audio.status.clone(), listening_on && crate::backend::reports_plays());
        let audio_cache = get("audio_cache").is_some_and(|v| v == "1");
        let audio_cache_gb = get("audio_cache_gb").and_then(|v| v.parse().ok()).filter(|g| crate::audio_cache::CAPS_GB.contains(g)).unwrap_or(crate::audio_cache::DEFAULT_GB);
        backend.set_audio_cache(if audio_cache { crate::audio_cache::cap_bytes(audio_cache_gb) } else { 0 });
        let shuffle_mode = get("shuffle_mode").map_or_else(Default::default, |v| ShuffleMode::from_key(&v));
        let hide_explicit = get("hide_explicit").is_some_and(|v| v == "1");
        crate::listenbrainz::init(backend.data_dir());
        let restricted_mode = get("restricted_mode").is_some_and(|v| v == "1");
        backend.set_hide_explicit(hide_explicit, restricted_mode);
        // Until one is saved, the computer's own country.
        let country = get("content_country").or_else(|| crate::locale::system_country().map(str::to_owned));
        let locale = crate::locale::Locale::from_codes(get("content_language").as_deref(), country.as_deref());
        backend.set_locale(locale);
        let show_podcasts = get("podcasts").is_some_and(|v| v == "1");
        let show_comments = get("comments").is_some_and(|v| v == "1");
        let home_videos = get("home_videos").is_some_and(|v| v == "1");
        crate::ytm::set_podcasts(show_podcasts);
        // Load 1, which Home waits for (`home_load`).
        backend.request_load(Req::Home(None, home_videos), 1);
        let start_choice = start_choice(&get("start_page").unwrap_or_default());
        let start = start_page(&start_choice, logged_in, show_podcasts, get("audio_cache").is_some_and(|v| v == "1"));
        // Opening on the Library asks for it below, as visiting the page does.
        let start_asks_library = matches!(start, Page::Library(LibTab::Playlists | LibTab::Albums | LibTab::Artists | LibTab::Podcasts));
        if logged_in {
            if !start_asks_library {
                backend.request(Req::Library);
            }
            backend.request(Req::Account);
            backend.warm_signed_in();
        }
        let transfer_handle = {
            let b = backend.clone();
            crate::transfer::Transfer::new(backend.data_dir(), Arc::new(move || b.wake()))
        };
        let hotkeys = hotkeys::State::new(backend.data_dir());
        let recap = recap::Recap::new(backend.data_dir());
        let recognized = recognized::Recognized::load(backend.data_dir());
        let (pinned_a, pinned_b) = distinct_pins(pinned(get("pinned_a"), get("pinned_a_name")), pinned(get("pinned_b"), get("pinned_b_name")));
        let mut app = Self {
            song_sound: song_sound::SongSound::load(backend.data_dir(), get("podcast_speed").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(crate::audio::tempo::MIN_SPEED, crate::audio::tempo::MAX_SPEED)),
            backend,
            audio,
            ch,
            media,
            awake: crate::awake::Awake::spawn(),
            discord: discord_enabled.then(crate::discord::Discord::spawn).flatten(),
            discord_enabled,
            discord_sent: None,
            discord_prefs: get("discord").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            artist_pics: HashMap::new(),
            remote: crate::remote::Remote::new(),
            remote_enabled,
            remote_playlists_enabled,
            phones: aerilink::Phones::new(link_stamp),
            link_enabled,
            lastfm_user: crate::lastfm::user(),
            lastfm_busy: Default::default(),
            lastfm_result: Default::default(),
            scrobble: None,
            resume_at: None,
            joining: None,
            resume_counts: false,
            resume_as_song: false,
            listened_at: 0,
            listenbrainz_user: crate::listenbrainz::user(),
            listenbrainz_token: String::new(),
            listenbrainz_server: crate::listenbrainz::server().unwrap_or_default(),
            listenbrainz_busy: Default::default(),
            listenbrainz_result: Default::default(),
            queue_checked: None,
            pick_up_queue: get("pick_up_queue").is_none_or(|v| v == "1"),
            resume_on_open: get("resume_on_open").is_some_and(|v| v == "1"),
            resume_on_open_pending: false,
            auto_mini_on_focus_loss: get("auto_mini_on_focus_loss").is_some_and(|v| v == "1"),
            focus_mini_active: false,
            focus_mini_interacted: false,
            focus_mini_restore_at: None,
            focus_mini_switch_at: None,
            was_focused: false,
            queue_source: None,
            queue_list: None,
            played_title: None,
            played_search: None,
            played_radio: None,
            scroll_to_song: None,
            play_pending: None,
            play_failed: false,
            queue_pending: Vec::new(),
            link_pending: None,
            link_asks: 0,
            link_start: None,
            link_preview: None,
            bg,
            page: Page::Home,
            start_page: start_choice,
            back: Vec::new(),
            forward: Vec::new(),
            page_changed: 0.0,
            page_insets: [0.0, 0.0],
            page_scrolled: 0.0,
            video_art_at: 0.0,
            track_art: None,
            loading: false,
            load_failed: false,
            offline: false,
            loads: 1,
            page_load: 0,
            home_load: 1,
            online_check: None,
            online_wait: ONLINE_WAIT_FIRST,
            search_text: String::new(),
            recent_searches: get("recent_searches").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            suggestions: Default::default(),
            suggest_sel: None,
            suggest_round: 0,
            forgets_pending: 0,
            suggest_due: None,
            home: None,
            home_loading: true,
            home_stale: true,
            explore: None,
            charts_country: None,
            mood: None,
            search: None,
            search_scope: Default::default(),
            scoped: Vec::new(),
            search_all: None,
            lists: Lists::default(),
            sorting: HashMap::new(),
            artist: None,
            subscriptions: actions::Subscriptions::default(),
            library: None,
            made_playlists: Vec::new(),
            library_requested: std::time::Instant::now(),
            history: None,
            history_queue: None,
            history_asked: Default::default(),
            listen_again: None,
            listen_again_asked: 0,
            uploads: None,
            saved_all: None,
            library_source: LibrarySource::default(),
            upload_albums: None,
            upload_albums_asked: 0,
            upload_artists: None,
            upload_artists_asked: 0,
            downloads: None,
            cached: None,
            kept_named: None,
            downloads_seen: 0,
            offline_playlists,
            offline_playlist_scope,
            offline_playlist: None,
            offline_play_pending: None,
            download_runs: Vec::new(),
            download_progress_snapshot: Arc::new(Vec::new()),
            kept_downloaded_snapshot: Arc::new(Vec::new()),
            kept_failed: HashSet::new(),
            all_downloaded: HashMap::new(),
            picked_uploads: Default::default(),
            picked_cover: Default::default(),
            settings_file: Default::default(),
            themes: theme_store::Themes::new(theme_updates::Updates::load(get("theme_updates_seen")), get("new_themes_seen").and_then(|v| v.parse().ok())),
            imported: None,
            liked: HashSet::new(),
            download_liked: get("download_liked").is_some_and(|v| v == "1"),
            keep_downloaded_playlists: get("keep_downloaded_playlists").is_some_and(|v| v == "1"),
            kept_downloaded: get("kept_downloaded").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(),
            kept_pending: HashMap::new(),
            kept_followup: HashMap::new(),
            kept_asking: HashSet::new(),
            ratings: Default::default(),
            rating_settings: ratings::Settings::load(get),
            selection: Selection::default(),
            find: Default::default(),
            account_name: None,
            account_avatar: None,
            channels: None,
            channels_asked: None,
            switching_to: None,
            sidebar_cache: None,
            pinned: get("pinned_playlists").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(),
            hidden: get("hidden_playlists").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(),
            last_add_playlist: collections::LastPicked::new(get("last_add_playlist")),
            quick_adds: Default::default(),
            resume: get("resume_points").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(),
            left_lists: get("playlist_left_at").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(),
            left_from: None,
            picked: false,
            queue: Queue::new(match get("repeat").as_deref() {
                Some("all") => Repeat::All,
                Some("one") => Repeat::One,
                _ => Repeat::Off,
            }),
            generation: 0,
            gen_counter: 0,
            staged: None,
            buffering: false,
            starting_at: Duration::ZERO,
            skip_streak: 0,
            recoveries: 0,
            autoplay: get("autoplay").is_none_or(|v| v == "1"),
            double_click_to_play: get("double_click_to_play").is_some_and(|v| v == "1"),
            queue_up_next: get("queue_up_next").is_some_and(|v| v == "1"),
            keep_queued_on_play: get("keep_queued_on_play").is_some_and(|v| v == "1"),
            hide_disconnected_outputs: get("hide_disconnected_outputs").is_some_and(|v| v == "1"),
            normalize: get("normalize").map_or_else(Default::default, |v| crate::audio::Normalize::from_key(&v)),
            log_volume: get("log_volume").is_none_or(|v| v == "1"),
            volume_step: get("volume_step").and_then(|v| v.parse().ok()).filter(|s| volume_wheel::STEPS.contains(s)).unwrap_or(volume_wheel::DEFAULT_STEP),
            pause_fade: get("pause_fade").is_none_or(|v| v == "1"),
            skip_silence: get("skip_silence").is_some_and(|v| v == "1"),
            keep_screen_on: get("keep_screen_on").is_some_and(|v| v == "1"),
            high_quality: get("high_quality").is_none_or(|v| v == "1"),
            backup_stream,
            music_premium,
            audio_cache,
            audio_cache_gb,
            listening_on,
            listening,
            local_network: get("local_network").is_some_and(|v| v == "1"),
            backup_prompt: BackupPrompt::default(),
            reveal_backup_setting: false,
            backup_setting_highlight_until: 0.0,
            play_songs: get("play_songs").is_none_or(|v| v == "1"),
            show_video: dev_var("YTM_VIDEO").is_some() || get("show_video").is_some_and(|v| v == "1"),
            video_quality: get("video_quality").and_then(|v| v.parse().ok()).filter(|h| VIDEO_QUALITIES.contains(h)).unwrap_or(720),
            video: None,
            video_frame: None,
            video_size: None,
            video_fill: get("video_fill").is_some_and(|v| v == "1"),
            video_content: None,
            video_content_at: 0.0,
            ambient_light: get("ambient_light").is_none_or(|v| v == "1"),
            glow: None,
            animated_covers: std::env::var_os("YTM_CANVAS").is_some() || get("animated_covers").is_some_and(|v| v == "1"),
            cover_clip: None,
            album_asked: None,
            clip_art: None,
            hide_search_videos: get("hide_search_videos").is_some_and(|v| v == "1"),
            home_videos,
            home_video_widescreen: get("home_video_widescreen").is_some_and(|v| v == "1"),
            hide_explicit,
            show_podcasts,
            show_comments,
            restricted_mode,
            locale,
            playing_as: None,
            song_lookup: None,
            video_choice: None,
            video_pref: None,
            music_videos: Default::default(),
            destination: crate::destination::Destination::parse(&get("output_device").unwrap_or_default()),
            destination_name: get("output_device_name").unwrap_or_default(),
            output_devices: Vec::new(),
            speakers_wanted: None,
            pinned_a,
            pinned_b,
            pin_devices: Vec::new(),
            language,
            updater: None,
            storage: Default::default(),
            auto_update: get("auto_update").is_none_or(|v| v == "1"),
            update_nightly: crate::update::launch_nightly(
                get("update_channel").as_deref(),
                get("last_version").as_deref(),
                &crate::update::build_version(),
                crate::update::flatpak(),
            ),
            close_to_tray: get("close_to_tray").is_some_and(|v| v == "1"),
            autostart: crate::autostart::Start::from_key(&get("autostart").unwrap_or_default()),
            autostart_error: None,
            start_hidden: Some(crate::autostart::Start::from_key(&get("autostart").unwrap_or_default()))
                .filter(|s| crate::autostart::launched() && matches!(s, crate::autostart::Start::Minimized | crate::autostart::Start::Tray)),
            tray_click_plays: get("tray_click_plays").is_some_and(|v| v == "1"),
            window_on_top: get("window_on_top").is_some_and(|v| v == "1"),
            tray_click: None,
            tray_toggled: None,
            mini_x11: get("mini_x11").is_some_and(|v| v == "1"),
            wgpu_renderer,
            disable_rtss,
            titlebar_saved,
            pill_saved,
            backdrop_saved,
            app_icon,
            tray: None,
            window_title: "Aeri".to_owned(),
            song_notifications: get("song_notifications").is_some_and(|v| v == "1"),
            media_controls: get("media_controls").is_none_or(|v| v == "1"),
            notifier: None,
            notified: None,
            tray_failed: false,
            tray_wait: get("close_to_tray").is_some_and(|v| v == "1"),
            tray_error: None,
            in_tray: false,
            tray_left_focus: false,
            exiting: false,
            window_hidden: false,
            occluded: false,
            occlusion: crate::occluded::Watch::new(),
            last_saved: std::time::Instant::now(),
            hidden_since: None,
            trim: Trim::No,
            good_window: get("window"),
            sidebar_collapsed: get("sidebar_collapsed").is_some_and(|v| v == "1"),
            update_checked: None,
            update_announced: false,
            update_seen: get("update_seen"),
            update_dismissed: None,
            notes_dialog: None,
            // First launch of a newer version than last time: show what changed.
            // YTM_WHATS_NEW=1 shows the card for this version regardless.
            whats_new: {
                let current = crate::update::current_version();
                let last = get("last_version");
                (std::env::var_os("YTM_WHATS_NEW").is_some() || last.is_some_and(|v| crate::update::newer(&current, &v))).then_some(current)
            },
            restart_for_update: false,
            proxy_saved: crate::proxy::active().clone(),
            proxy_mode: crate::proxy::active().clone(),
            proxy_url: match crate::proxy::active() {
                crate::proxy::Setting::Custom(u) => u.clone(),
                _ => String::new(),
            },
            proxy_error: None,
            proxy_test: Default::default(),
            source_url: String::new(),
            source_check: Default::default(),
            source_note: None,
            dns_saved: crate::dns::active().clone(),
            dns_mode: crate::dns::active().clone(),
            dns_url: match crate::dns::active() {
                crate::dns::Setting::Custom(u) => u.clone(),
                _ => String::new(),
            },
            dns_error: None,
            source_test: Default::default(),
            restart_app: false,
            media_cover: Default::default(),
            radio_pending: None,
            radio_asks: 0,
            radio_top_up: None,
            radio_chip: None,
            smart_shuffle: get("smart_shuffle").is_some_and(|v| v == "1"),
            shuffle_mode,
            smart_shuffle_enabled: get("smart_shuffle_enabled").is_none_or(|v| v == "1"),
            smart_shuffle_every: get("smart_shuffle_every").and_then(|v| v.parse::<u8>().ok()).map_or(3, |n| n.clamp(1, 10)),
            shuffle_unplayed_albums: get("shuffle_unplayed_albums").is_some_and(|v| v == "1"),
            smart_seed: None,
            ended: false,
            seek_drag: None,
            seek_wheel: seek_wheel::SeekWheel::default(),
            volume_wheel: volume_wheel::VolumeWheel::default(),
            art_key: None,
            art_uncovered: false,
            art_changed: -10.0,
            art_brightness: 0.0,
            art_prev: FadingArt::default(),
            accent: theme::RED,
            accent_from: theme::RED,
            art_blend: 1.0,
            // Dev hook: YTM_THEME=<preset id> tries a theme without saving it.
            theme_id: saved_theme(std::env::var("YTM_THEME").ok(), &get),
            chrome_applied: None,
            // Dev hook: YTM_APPEARANCE=light|dark|system tries a mode without saving it.
            appearance: theme::Appearance::from_key(&dev_var("YTM_APPEARANCE").map(str::to_owned).or_else(|| get("appearance")).unwrap_or_default()),
            accent_source: AccentSource::from_key(&get("custom_accent").unwrap_or_default()),
            accent_controls: get("accent_controls").is_some_and(|v| v == "1"),
            anim_bg: get("anim_bg").is_none_or(|v| v == "1"),
            bg_speed: shell::load_factor(get("bg_speed"), shell::BG_SPEED),
            bg_brightness: shell::load_factor(get("bg_brightness"), shell::BG_BRIGHTNESS),
            anim_speed: shell::load_anim_speed(get("anim_speed")),
            flat_bg: get("flat_bg").is_some_and(|v| v == "1"),
            flat_color: get("flat_color").as_deref().and_then(crate::preset::hex),
            glass_on: get("glass_on").is_none_or(|v| v == "1"),
            classic_titlebar: get("classic_titlebar").is_some_and(|v| v == "1"),
            np_queue_beside: get("np_queue_beside").is_some_and(|v| v == "1"),
            np_playlist: get("np_playlist").is_some_and(|v| v == "1"),
            lyrics_hide_bar: get("lyrics_hide_bar").is_some_and(|v| v == "1"),
            np_look: get("np_look").map(|k| np_controls::Look::from_key(&k)).unwrap_or_default(),
            np_look_shown: get("np_look").map(|k| np_controls::Look::from_key(&k)).unwrap_or_default(),
            np_look_fade: 1.0,
            np_rest: get("np_rest").is_none_or(|v| v == "1"),
            np_controls: 1.0,
            np_shown: 1.0,
            np_room: [0.0; 2],
            np_tabs: None,
            bar_away: 0.0,
            bar_held: 0.0,
            lyrics_hide_title: get("lyrics_hide_title").is_some_and(|v| v == "1"),
            np_beside_fits: true,
            reactive_bg: get("reactive_bg").is_none_or(|v| v == "1"),
            visualizer: get("visualizer").is_some_and(|v| v == "1"),
            spectrum_running: false,
            spectrum_setting: get("visualizer").is_some_and(|v| v == "1"),
            dim_bright: get("dim_bright").is_none_or(|v| v == "1"),
            high_refresh: get("high_refresh").is_some_and(|v| v == "1"),
            smooth_scroll: get("smooth_scroll").is_none_or(|v| v == "1"),
            always_show_scrollbars: get("always_show_scrollbars").is_some_and(|v| v == "1"),
            compact_collection_actions: get("compact_collection_actions").is_some_and(|v| v == "1"),
            rubber_band: get("rubber_band").is_none_or(|v| v == "1"),
            seek_knob_always: get("seek_knob_always").is_some_and(|v| v == "1"),
            waveform_seek_bar: get("waveform_seek_bar").is_some_and(|v| v == "1"),
            quality_badge: get("quality_badge").is_some_and(|v| v == "1"),
            centered_search_bar: get("centered_search_bar").is_some_and(|v| v == "1"),
            artist_column: artist_column(get("artist_column").as_deref()),
            playlist_track_numbers: get("playlist_track_numbers").is_some_and(|v| v == "1"),
            hide_covers: get("hide_covers").is_some_and(|v| v == "1"),
            time_left: get("time_left").is_some_and(|v| v == "1"),
            sponsorblock: get("sponsorblock").is_some_and(|v| v == "1"),
            gapless: get("gapless").is_none_or(|v| v == "1"),
            crossfade: get("crossfade").is_some_and(|v| v == "1"),
            handoff: false,
            sleep: None,
            crossfade_skips: get("crossfade_skips").is_some_and(|v| v == "1"),
            crossfade_secs: get("crossfade_secs").and_then(|v| v.parse().ok()).unwrap_or(5).clamp(1, CROSSFADE_MAX),
            crossfade_style: get("crossfade_style").as_deref().map(crate::audio::CrossfadeStyle::from_key).unwrap_or_default(),
            eq_on: get("eq").is_some_and(|v| v == "1"),
            eq_gains: get("eq_gains").and_then(|v| parse_gains(&v)).unwrap_or_default(),
            eq_no_clip: get("eq_no_clip").is_none_or(|v| v == "1"),
            stereo: crate::audio::stereo::Settings {
                crossfeed: get("crossfeed").map(|v| crate::audio::stereo::Crossfeed::from_key(&v)).unwrap_or_default(),
                mono: get("mono").is_some_and(|v| v == "1"),
                balance: get("balance").and_then(|v| v.parse::<i8>().ok()).unwrap_or(0).clamp(-100, 100),
            },
            tempo_on: get("tempo").is_some_and(|v| v == "1"),
            speed: 1.0,
            keep_pitch: get("keep_pitch").is_none_or(|v| v == "1"),
            transpose: 0,
            reverb: 0,
            reverb_room: get("reverb_room").map(|v| crate::audio::reverb::RoomSize::from_key(&v)).unwrap_or_default(),
            bass: 0,
            pitch_follows: false,
            sing_level: get("sing_level").and_then(|v| v.parse::<u8>().ok()).unwrap_or(sing::DEFAULT_LEVEL).min(100),
            segments: None,
            heatmaps: HashMap::new(),
            waveforms: HashMap::new(),
            waveform_asked: None,
            likes: HashMap::new(),
            segment_skipped: None,
            ab_loop: None,
            loop_sought: None,
            hotkeys,
            bg_time: 0.0,
            layer_time: 0.0,
            drift_time: 0.0,
            last_frame: 0.0,
            search_rect: None,
            search_focused: false,
            search_refocus: false,
            forget_held: false,
            search_menu: false,
            forgetting: None,
            wheel: wheel::Glide::default(),
            autoscroll: autoscroll::Autoscroll::default(),
            np_open: false,
            np_tab: if get("np_art").is_some_and(|v| v == "1") { NpTab::Art } else { NpTab::Lyrics },
            related: Default::default(),
            queue_open: get("queue_open").is_some_and(|v| v == "1"),
            suggested: Default::default(),
            playlist_suggestions: get("playlist_suggestions").is_none_or(|v| v == "1"),
            queue_w: shell::load_queue_w(get("queue_width")),
            queue_float: None,
            row_drag: None,
            settings_open: false,
            settings_tab: Default::default(),
            settings_query: String::new(),
            settings_page: false,
            palette: Default::default(),
            // Dev hook: the full screen layout, leaving the window where it is.
            fullscreen: dev_var("YTM_FAKE_FULLSCREEN").is_some(),
            video_full: false,
            mini: mini::Mini::load(get),
            lyrics: None,
            lyrics_custom: false,
            manual_lyrics_gen: 0,
            lyric_edits: lyrics_ask::LyricEdits::default(),
            lyrics_extras: None,
            extras_asked: None,
            lyrics_extras_gen: 0,
            lyrics_ask: Default::default(),
            roman_only: get("roman_only").is_some_and(|v| v == "1"),
            show_roman: get("show_roman").is_none_or(|v| v == "1"),
            show_trans: get("show_trans").is_none_or(|v| v == "1"),
            quick_lyric_scroll: get("quick_lyric_scroll").is_some_and(|v| v == "1"),
            lyrics_full_rate: get("lyrics_full_rate").is_some_and(|v| v == "1"),
            full_rate_frame: false,
            quick_frames: false,
            lyric_prefs: {
                // Downloaded files' lyrics follow the same source order and picks.
                let p = lyric_prefs::Prefs::load(&get);
                p.share();
                p
            },
            lyric_view: Default::default(),
            lyric_clock: Default::default(),
            record_angle: 0.0,
            logged_in,
            signing_in: Default::default(),
            cookie_import_open: false,
            cookie_input: String::new(),
            transfer: transfer_handle,
            xfer: Default::default(),
            recognize: crate::recognize::Recognizer::new(),
            recognizing: Default::default(),
            recognized,
            hook_preview: Default::default(),
            jam: Default::default(),
            recap,
            toast: None,
            toast_after_unlike: None,
            undo: None,
            library_removals: Default::default(),
            toast_folder: None,
            move_downloads: move_downloads::MoveDownloads::new(get(move_downloads::ASKED_KEY)),
            actions: Vec::new(),
            dialog: None,
            done_adds: Default::default(),
            download_confirmations: Default::default(),
            youtube_links: get("youtube_links").is_some_and(|v| v == "1"),
            hidden_home: get("hidden_home_sections").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(),
            hiding: Arc::new(hidden::Hidden::load(get("hidden_tracks"), get("hidden_song_titles"), get("hidden_artists"))),
            share_pending: None,
            smoke: None,
            zoom: 1.0,
            home_mood: false,
            not_interested: actions::NotInterested::default(),
        };
        app.queue.hide_explicit = hide_explicit;
        app.queue.shuffle_mode = shuffle_mode;
        app.find.hide_explicit = hide_explicit;
        app.find.hiding = Arc::clone(&app.hiding);
        app.find.sorts = get("list_sorts").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
        app.request_liked(false);
        app.load_kept_downloaded();
        // Settings › Open on: in place, not a visit (nothing to go back to), and without
        // the page transition.
        if start != Page::Home {
            app.page = start;
            app.page_loaded();
            app.page_changed = 0.0;
        }
        // Dev hooks: YTM_SMOKE="query" searches and plays the first song ("id:<videoId>[,<videoId>…]"
        // plays that video; with YTM_VIDEO, shown as a video); YTM_SEARCH
        // only searches; YTM_PAGE opens a page; YTM_NOWPLAYING opens the overlay.
        if let Some(s) = get(SESSION_KEY).filter(|_| std::env::var_os("YTM_SMOKE").is_none()) {
            app.restore_session(&s);
            app.resume_on_open_pending = app.resume_on_open && app.resume_at.is_some();
            // Playing on by itself, it opens the stream anyway.
            if !app.resume_on_open_pending {
                app.prefetch_restored();
            }
        }
        let smoke = std::env::var("YTM_SMOKE").ok().filter(|q| !q.is_empty());
        if let Some(ids) = smoke.as_deref().and_then(|q| q.strip_prefix("id:")) {
            // "id:a,b,c" queues several.
            let track = |id: &str| Track { id: id.to_owned(), title: id.to_owned(), music_video: dev_var("YTM_VIDEO").is_some(), ..Default::default() };
            app.play_list(ids.split(',').map(track).collect(), 0);
        } else if let Some(q) = smoke {
            app.go(Page::Search(q.clone()));
            app.smoke = Some(q);
        } else if let Some(q) = std::env::var("YTM_SEARCH").ok().filter(|q| !q.is_empty()) {
            app.go(Page::Search(q));
        }
        match std::env::var("YTM_PAGE").as_deref() {
            Ok("home") => app.go(Page::Home),
            Ok("explore") => app.go(Page::Explore),
            Ok("new-releases") => app.go(Page::NewReleases),
            Ok("library") => app.go(Page::Library(LibTab::Playlists)),
            Ok("artists") => app.go(Page::Library(LibTab::Artists)),
            Ok("uploads") => app.go(Page::Library(LibTab::Uploads)),
            Ok("songs") => app.go(Page::Library(LibTab::Saved)),
            Ok("liked") => app.go(Page::Library(LibTab::Songs)),
            Ok("history") => app.go(Page::Library(LibTab::History)),
            Ok("listen-again") => app.go(Page::ListenAgain(None)),
            Ok("downloads") => app.go(Page::Library(LibTab::Downloads)),
            Ok("recognized") => app.go(Page::Library(LibTab::Recognized)),
            Ok("settings") => app.go(Page::Settings),
            Ok("transfer") => app.go(Page::Transfer),
            Ok("jam") => app.go(Page::Jam),
            Ok("recap") => app.go(Page::Recap),
            Ok(p) if p.starts_with("album:") => app.go(Page::Album(p[6..].to_owned())),
            Ok(p) if p.starts_with("mood:") => app.go(Page::Mood(p[5..].to_owned())),
            Ok(p) if p.starts_with("artist:") => app.go(Page::Artist(p[7..].to_owned())),
            Ok(p) if p.starts_with("playlist:") => app.go(Page::Playlist(p[9..].to_owned())),
            Ok(p) if p.starts_with("search:") => app.go(Page::Search(p[7..].to_owned())),
            _ => {}
        }
        // YTM_UPLOAD=<file>[|<file>…] uploads those files as if they had been picked together.
        if let Some(f) = std::env::var("YTM_UPLOAD").ok().filter(|f| !f.is_empty()) {
            *app.picked_uploads.lock().unwrap() = Some(f.split('|').map(Into::into).collect());
        }
        // Dev hooks: YTM_EXPORT_SETTINGS=<file> and YTM_IMPORT_SETTINGS=<file> act as if that
        // file had been picked in Settings › Advanced; not again in the copy an import restarts.
        let restarted = std::env::args().any(|a| a.starts_with("--after="));
        if let Some(f) = dev_var("YTM_EXPORT_SETTINGS") {
            *app.settings_file.lock().unwrap() = Some(settings_file::Picked::Export(f.into()));
        } else if let Some(f) = dev_var("YTM_IMPORT_SETTINGS").filter(|_| !restarted) {
            *app.settings_file.lock().unwrap() = Some(settings_file::Picked::Import(settings_file::read(f.as_ref())));
        }
        // Dev hook: YTM_PROXY_INPUT=<address> opens Settings › Network on Custom with it typed in.
        if let Some(v) = dev_var("YTM_PROXY_INPUT") {
            app.settings_tab = pages::SettingsTab::Advanced;
            app.settings_page = true;
            app.proxy_mode = crate::proxy::Setting::Custom(String::new());
            app.proxy_url = v.to_owned();
        }
        if std::env::var("YTM_NOWPLAYING").is_ok() {
            app.np_open = true;
        }
        // Dev hook: YTM_NP_TAB=comments|upnext|art opens that panel.
        match std::env::var("YTM_NP_TAB").as_deref() {
            Ok("comments") => app.np_tab = NpTab::Comments,
            Ok("related") => app.np_tab = NpTab::Related,
            Ok("upnext") => app.np_tab = NpTab::UpNext,
            Ok("art") => app.np_tab = NpTab::Art,
            _ => {}
        }
        app.jam.name = get("jam_name").unwrap_or_default();
        // Last launch's name, picture and playlists, so they show at once; the account
        // menu and the library replace them when they arrive.
        if app.logged_in
            && let Some(c) = get("account_cache").and_then(|j| serde_json::from_str::<AccountCache>(&j).ok())
        {
            app.account_name = c.name;
            app.account_avatar = c.avatar;
            app.sidebar_cache = Some(c.playlists).filter(|p| !p.is_empty());
        }
        // Last launch's Home, so it shows at once; the request above replaces it.
        if let Some(c) = HomeCache::load(app.backend.data_dir())
            .filter(|c| c.logged_in == app.logged_in && c.hl == app.locale.hl && c.gl == app.locale.gl && c.videos == app.home_videos && !c.shelves.is_empty())
        {
            app.home = Some(HomeState { chips: c.chips, shelves: c.shelves, continuation: None, loading_more: None, picks_loading: false, picks_expanded: false });
        }
        // Dev hook: YTM_QUEUE opens the queue drawer.
        if std::env::var_os("YTM_QUEUE").is_some() {
            app.queue_open = true;
        }
        jam::dev_hooks(&mut app);
        // Sing as it was left; its worker only starts with the first song that needs it.
        crate::sing::set_level(app.sing_level as f32 / 100.0);
        if let Some(m) = &sing_model {
            crate::sing::set_model(m);
        }
        if sing_on && crate::sing::install::installed() {
            crate::sing::set_on(true);
        }
        app.audio.set_normalize(app.normalize);
        crate::covers::set_hidden(app.hide_covers);
        app.set_gapless();
        app.audio.set_spectrum(false);
        app.set_crossfade();
        app.audio.set_crossfade_style(app.crossfade_style);
        app.audio.set_pause_fade(app.pause_fade);
        app.audio.set_skip_silence(app.skip_silence);
        app.set_eq();
        app.audio.set_stereo(app.stereo);
        // The entry starts the copy that wrote it: point it at this one, in case it moved.
        if app.autostart != crate::autostart::Start::Off
            && crate::autostart::supported()
            && let Err(e) = crate::autostart::set(true)
        {
            log::warn!("open when signing in: {e:#}");
            app.autostart_error = Some(crate::tr!("settings-autostart-failed", error = format!("{e:#}")));
        }
        // The saved repeat goes out now, not on the first frame: a widget can ask as soon
        // as the name appears.
        if let Some(m) = &mut app.media {
            m.set_enabled(app.media_controls);
            m.sync_modes(app.queue.shuffled(), app.queue.repeat);
        }
        app
    }

    // ---------------------------------------------------------------- navigation

    fn go(&mut self, page: Page) {
        // Not the one the Spotify import makes for a song.
        if let Page::Search(q) = &page
            && !self.logged_in
            && self.xfer.signed_out_query.as_ref() != Some(q)
        {
            remember_search(&mut self.recent_searches, q);
        }
        // An episode's show stands where a song's artist does; it opens as the playlist it is.
        let page = match page {
            Page::Artist(id) if crate::ytm::list_id(&id) != id => Page::Playlist(id),
            p => p,
        };
        self.np_open = false;
        // Settings opens over the page, which stays where it is.
        if page == Page::Settings {
            self.settings_open = true;
            self.settings_query.clear();
            return;
        }
        self.settings_open = false;
        self.scroll_to_song = None;
        if matches!(page, Page::Search(_)) {
            self.search_all = None;
        }
        if page == self.page {
            // Clicking the page you're on refreshes it. Not Home, which only the refresh
            // button reloads, unless a visit would load it.
            if page != Page::Home || self.home_due() {
                self.refresh();
            }
            return;
        }
        let prev = std::mem::replace(&mut self.page, page);
        self.back.push(prev);
        self.forward.clear();
        self.reload_listen_again();
        self.page_loaded();
    }

    /// In full screen, back leaves it, as Esc does.
    fn nav_back(&mut self, ctx: &egui::Context) {
        if self.fullscreen {
            self.set_fullscreen(ctx, false);
        } else if self.np_open {
            self.np_open = false;
        } else if self.settings_open {
            self.settings_open = false;
        } else if self.search_all_shown().is_some() {
            self.show_search_all(None);
        } else if let Some(p) = self.back.pop() {
            self.forward.push(std::mem::replace(&mut self.page, p));
            self.page_loaded();
        }
    }

    fn nav_forward(&mut self) {
        if let Some(p) = self.forward.pop() {
            self.back.push(std::mem::replace(&mut self.page, p));
            self.page_loaded();
        }
    }

    /// Reload the current page's data in place: no page transition, the page stays as
    /// it is until the new data arrives. Unlike a visit, it also reloads a list kept from
    /// the last few minutes and the search already shown.
    fn refresh(&mut self) {
        let liked_out = matches!(self.page, Page::Library(LibTab::Songs | LibTab::Saved)) && !self.logged_in;
        if let Some(id) = self.page_list().filter(|_| !liked_out).map(str::to_owned)
            && let Some(s) = self.lists.load(&id, matches!(self.page, Page::Album(_)), false)
        {
            self.start_load(s);
        }
        // The search tab shown; one not in yet is asked for by the page's load.
        if let Page::Search(q) = &self.page {
            match self.scope_for(q) {
                Scope::Everywhere if self.search.as_ref().is_some_and(|s| &s.query == q) => self.backend.request(self.search_req(q)),
                Scope::Everywhere => {}
                scope if self.scoped.iter().any(|r| &r.query == q && r.scope == scope) => self.backend.request(Req::SearchIn { query: q.clone(), scope }),
                _ => {}
            }
        }
        if self.page == Page::Home {
            self.home_stale = true;
        }
        self.reload_listen_again();
        let changed = self.page_changed;
        self.page_loaded();
        self.page_changed = changed;
    }

    fn listen_again_loaded(&self, params: &Option<String>) -> bool {
        self.listen_again.as_ref().is_some_and(|l| &l.params == params)
    }

    /// Listen again opened anew or refreshed: asked for again, with the list it had shown
    /// until it's here. One not loaded yet is asked for by the page's load.
    fn reload_listen_again(&mut self) {
        if let Page::ListenAgain(params) = self.page.clone()
            && self.logged_in
            && self.listen_again_loaded(&params)
        {
            let req = self.listen_again_req(params);
            self.backend.request(req);
        }
    }

    fn listen_again_req(&mut self, params: Option<String>) -> Req {
        self.listen_again_asked = self.next_load();
        Req::ListenAgain(params, self.listen_again_asked)
    }

    pub(super) fn upload_albums_req(&mut self) -> Req {
        self.upload_albums_asked = self.next_load();
        Req::UploadAlbums(self.upload_albums_asked)
    }

    pub(super) fn upload_artists_req(&mut self) -> Req {
        self.upload_artists_asked = self.next_load();
        Req::UploadArtists(self.upload_artists_asked)
    }

    pub(super) fn sync_saved_all(&mut self) {
        if self.library_source != LibrarySource::All {
            return;
        }
        let (Some(saved), Some(uploads)) = (self.lists.get(LIBRARY_SONGS).map(|o| o.c.tracks.as_slice()), self.uploads.as_deref()) else {
            self.saved_all = None;
            return;
        };
        if uploads.is_empty() {
            self.saved_all = None;
            return;
        }
        let keys = (find::list_key(saved), find::list_key(uploads));
        if self.saved_all.as_ref().is_some_and(|c| (c.saved, c.uploads) == keys) {
            return;
        }
        let mut tracks = Vec::with_capacity(saved.len() + uploads.len());
        tracks.extend_from_slice(saved);
        tracks.extend_from_slice(uploads);
        self.saved_all = Some(SavedAllCache { saved: keys.0, uploads: keys.1, tracks });
    }

    pub(super) fn remap_saved_selection(&mut self, old: Option<&[Track]>) {
        let Some(old) = old else { return };
        self.sync_saved_all();
        if let Some(new) = pages::saved_tracks_slice(self) {
            let new = new.to_vec();
            self.selection.remap(old, &new);
        }
    }

    pub(super) fn on_library_source_changed(&mut self) {
        self.load_failed = false;
        self.offline = false;
        if !self.logged_in {
            self.loading = false;
            return;
        }
        match self.page {
            Page::Library(LibTab::Saved) => {
                if self.library_source == LibrarySource::Uploads {
                    if self.uploads.is_none() {
                        self.page_load = self.next_load();
                        self.loading = true;
                        self.backend.request_load(Req::Uploads, self.page_load);
                    } else {
                        self.loading = false;
                    }
                } else if self.opened(LIBRARY_SONGS).is_none() {
                    self.page_load = self.next_load();
                    if !self.lists.loading(LIBRARY_SONGS) {
                        self.visit_list(LIBRARY_SONGS, false);
                    }
                    self.loading = true;
                } else {
                    self.loading = false;
                }
            }
            Page::Library(LibTab::Albums) => {
                if self.library_source == LibrarySource::Uploads {
                    if self.upload_albums.is_none() {
                        self.page_load = self.next_load();
                        let req = self.upload_albums_req();
                        self.loading = true;
                        self.backend.request_load(req, self.page_load);
                    } else {
                        self.loading = false;
                    }
                } else if self.library.is_none() {
                    self.page_load = self.next_load();
                    self.loading = true;
                    self.library_requested = std::time::Instant::now();
                    self.backend.request_load(Req::Library, self.page_load);
                } else {
                    self.loading = false;
                }
            }
            Page::Library(LibTab::Artists) => {
                if self.library_source == LibrarySource::Uploads {
                    if self.upload_artists.is_none() {
                        self.page_load = self.next_load();
                        let req = self.upload_artists_req();
                        self.loading = true;
                        self.backend.request_load(req, self.page_load);
                    } else {
                        self.loading = false;
                    }
                } else if self.library.is_none() {
                    self.page_load = self.next_load();
                    self.loading = true;
                    self.library_requested = std::time::Instant::now();
                    self.backend.request_load(Req::Library, self.page_load);
                } else {
                    self.loading = false;
                }
            }
            _ => {}
        }
    }

    /// Whether a visit to Home asks for it.
    fn home_due(&self) -> bool {
        home_due(self.home_loading, self.home_stale, self.home.as_ref().map(|h| h.shelves.len()))
    }

    /// The search box holds the query of the search page you're on, and is empty elsewhere.
    fn reset_search(&mut self) {
        self.search_text = match &self.page {
            Page::Search(q) => q.clone(),
            _ => String::new(),
        };
        self.suggestions = Default::default();
        self.suggest_sel = None;
    }

    /// Start the page transition and (re)load the page's data. A page refreshes on each
    /// visit (things change outside the app: likes, other devices, new releases), showing
    /// the cached copy meanwhile. Home doesn't: its feed stays until it's refreshed, and a
    /// visit asks for it only when it's due (`home_stale`).
    fn page_loaded(&mut self) {
        self.offline_play_pending = None;
        self.page_changed = -1.0; // stamped with the frame time on the next pass
        // Its marker was over the page that went.
        self.autoscroll.cancel();
        // A page asked for afresh checks whether it's back soon again.
        self.online_check = None;
        self.online_wait = ONLINE_WAIT_FIRST;
        self.reset_search();
        // A page still looked up from a link isn't the newest place to go any more.
        self.link_pending.take_if(|l| matches!(l, Link::Resolve(_) | Link::SongArtist { .. } | Link::Elsewhere(_)));
        self.settings_query.clear();
        self.xfer.page_shown(&self.page);
        if let Some(id) = self.page_list().map(str::to_owned) {
            self.lists.move_to_front(&id);
        }
        let req = match &self.page.clone() {
            Page::Home if self.home_due() => {
                self.home_loading = true;
                self.home_mood = false;
                Some(Req::Home(None, self.home_videos))
            }
            Page::Explore => Some(Req::Explore(self.preferred_artist_ids(), self.charts_country.clone())),
            // Explore's own list: asked for only when opened without it (a restart, a link).
            Page::NewReleases if self.explore.is_none() => Some(Req::Explore(self.preferred_artist_ids(), self.charts_country.clone())),
            Page::Mood(p) if self.mood.as_ref().is_none_or(|m| &m.params != p) => Some(Req::Mood(p.clone())),
            Page::Search(q) if self.search.as_ref().is_none_or(|s| &s.query != q) => Some(self.search_req(q)),
            Page::Album(id) | Page::Playlist(id) => {
                self.visit_list(id, matches!(self.page, Page::Album(_)));
                None
            }
            Page::Artist(id) => Some(Req::Artist(id.clone())),
            Page::Library(LibTab::History) if self.logged_in => Some(Req::History),
            // Going back to it keeps the pages loaded so far (see `reload_listen_again`).
            Page::ListenAgain(params) if self.logged_in && !self.listen_again_loaded(params) => Some(self.listen_again_req(params.clone())),
            Page::Library(LibTab::Uploads) if self.logged_in => Some(Req::Uploads),
            Page::Library(LibTab::Songs) => {
                if self.logged_in {
                    self.visit_list(LIKED_MUSIC, false);
                }
                None
            }
            Page::Library(LibTab::Saved) => {
                if self.logged_in {
                    self.visit_list(LIBRARY_SONGS, false);
                    if self.library_source == LibrarySource::Uploads && self.uploads.is_none() {
                        Some(Req::Uploads)
                    } else {
                        let load = self.next_load();
                        self.backend.request_load(Req::Uploads, load);
                        None
                    }
                } else {
                    None
                }
            }
            // On this computer: no request, and the files are read again on each visit.
            Page::Library(LibTab::Downloads) => {
                self.read_downloads();
                self.all_downloaded.clear();
                None
            }
            Page::Library(LibTab::Cached) => {
                self.backend.list_kept_songs();
                None
            }
            Page::Library(LibTab::Recognized) => None,
            Page::Library(_) if self.logged_in => Some(Req::Library),
            _ => None,
        };
        // The spinner is only for a page with nothing to show yet.
        let cached = match &self.page {
            Page::Home => self.home.is_some(),
            // Not another country's charts than the one picked.
            Page::Explore => self.explore.as_ref().is_some_and(|e| e.asked == self.charts_country),
            Page::NewReleases => self.explore.is_some(),
            Page::Mood(p) => self.mood.as_ref().is_some_and(|m| &m.params == p),
            Page::Album(id) | Page::Playlist(id) => self.opened(id).is_some(),
            Page::Artist(id) => self.artist.as_ref().is_some_and(|a| &a.id == id),
            Page::Library(LibTab::History) => self.history.is_some(),
            Page::ListenAgain(params) => self.listen_again_loaded(params),
            Page::Library(LibTab::Uploads) => self.uploads.is_some(),
            Page::Library(LibTab::Songs) => self.opened(LIKED_MUSIC).is_some(),
            Page::Library(LibTab::Saved) if self.library_source == LibrarySource::Uploads => self.uploads.is_some(),
            Page::Library(LibTab::Saved) => self.opened(LIBRARY_SONGS).is_some(),
            Page::Library(LibTab::Downloads | LibTab::Cached | LibTab::Recognized) => true,
            Page::Library(LibTab::Albums) if self.library_source == LibrarySource::Uploads => self.upload_albums.is_some(),
            Page::Library(LibTab::Artists) if self.library_source == LibrarySource::Uploads => self.upload_artists.is_some(),
            Page::Library(_) => self.library.is_some(),
            _ => false,
        };
        let coming = self.page_list().filter(|_| !(self.page == Page::Library(LibTab::Saved) && self.library_source == LibrarySource::Uploads)).is_some_and(|id| self.lists.loading(id));
        self.loading = (req.is_some() || coming) && !cached;
        self.load_failed = false;
        self.offline = false;
        // Its requests carry this load, so only their failure fails the page. An album's or
        // playlist's says so with its own load number (`Resp::CollectionMore`).
        self.page_load = self.next_load();
        match req {
            Some(Req::Home(params, _)) => self.request_home(params),
            Some(Req::Library) => {
                let upload_only = match self.page {
                    Page::Library(LibTab::Albums) => self.library_source == LibrarySource::Uploads && self.upload_albums.is_none(),
                    Page::Library(LibTab::Artists) => self.library_source == LibrarySource::Uploads && self.upload_artists.is_none(),
                    _ => false,
                };
                self.library_requested = std::time::Instant::now();
                if upload_only {
                    let load = self.next_load();
                    self.backend.request_load(Req::Library, load);
                } else {
                    self.backend.request_load(Req::Library, self.page_load);
                }
                if self.page == Page::Library(LibTab::Albums) {
                    let req = self.upload_albums_req();
                    let load = if self.library_source == LibrarySource::Uploads && self.upload_albums.is_none() { self.page_load } else { self.next_load() };
                    self.backend.request_load(req, load);
                } else if self.page == Page::Library(LibTab::Artists) {
                    let req = self.upload_artists_req();
                    let load = if self.library_source == LibrarySource::Uploads && self.upload_artists.is_none() { self.page_load } else { self.next_load() };
                    self.backend.request_load(req, load);
                }
            }
            Some(r) => self.backend.request_load(r, self.page_load),
            None => {}
        }
        // The Library or Uploads tab of a search: only asked for once it's picked.
        if let Page::Search(q) = &self.page {
            let q = q.clone();
            self.scoped.retain(|r| r.query == q);
            let scope = self.scope_for(&q);
            if scope != Scope::Everywhere && !self.scoped.iter().any(|r| r.scope == scope) {
                self.loading = true;
                self.backend.request_load(Req::SearchIn { query: q, scope }, self.page_load);
            }
        }
    }

    fn next_load(&mut self) -> u64 {
        self.loads += 1;
        self.loads
    }

    /// Ask for Home (`params`: a mood chip's): Home waits for this one now.
    pub(super) fn request_home(&mut self, params: Option<String>) {
        self.home_stale = true;
        self.home_load = self.next_load();
        self.backend.request_load(Req::Home(params, self.home_videos), self.home_load);
    }

    /// The History tab is near its end.
    pub(super) fn request_history_more(&mut self) {
        if let Some(token) = self.history.as_mut().and_then(|h| h.pages.ask()) {
            self.ask_history(token);
        }
    }

    fn ask_history(&mut self, token: String) {
        if self.history_asked.insert(token.clone()) {
            self.backend.request(Req::HistoryMore(token));
        }
    }

    /// Every frame: a queue started from the history gets older songs as it runs low, not the
    /// whole history at once.
    fn sync_history_queue(&mut self) {
        if let Some((load, pages)) = &mut self.history_queue
            && self.queue.runs_low(HISTORY_LIST, *load, HISTORY_AHEAD, &self.hiding)
            && let Some(token) = pages.ask()
        {
            self.ask_history(token);
        }
    }

    /// The Show all open on the search page shown.
    fn search_all_shown(&self) -> Option<crate::backend::SearchSection> {
        match (&self.page, &self.search_all) {
            // Not once the tab it was opened on is gone (signed out), or its videos are hidden.
            (Page::Search(q), Some((on, scope, section)))
                if on == q && *scope == self.scope_for(q) && !(*section == crate::backend::SearchSection::Videos && self.hide_search_videos) =>
            {
                Some(*section)
            }
            _ => None,
        }
    }

    /// Open a Show all on the search page shown, or close it, as a page of its own arrives.
    fn show_search_all(&mut self, section: Option<crate::backend::SearchSection>) {
        self.search_all = match (&self.page, section) {
            (Page::Search(q), Some(section)) => {
                // Like going to a page: what was ahead of it isn't any more.
                self.forward.clear();
                Some((q.clone(), self.scope_for(q), section))
            }
            _ => None,
        };
        self.page_changed = -1.0;
    }

    /// The request for a search of everything: the Spotify import's own query goes signed out.
    fn search_req(&self, q: &str) -> Req {
        if self.xfer.signed_out_query.as_deref() == Some(q) { Req::SearchSignedOut(q.to_owned()) } else { Req::Search(q.to_owned()) }
    }

    /// The search tab shown for the search `q`: the one picked on it, while signed in.
    fn scope_for(&self, q: &str) -> Scope {
        match &self.search_scope {
            (on, scope) if on == q && self.logged_in => *scope,
            _ => Scope::Everywhere,
        }
    }

    /// The album or playlist the page shows (the Library's liked songs are Liked Music).
    fn page_list(&self) -> Option<&str> {
        match &self.page {
            Page::Album(id) | Page::Playlist(id) => Some(id),
            Page::Library(LibTab::Songs) => Some(LIKED_MUSIC),
            Page::Library(LibTab::Saved) => Some(LIBRARY_SONGS),
            _ => None,
        }
    }

    /// Where the "From file" accent colour is read from.
    fn accent_file(&self) -> std::path::PathBuf {
        self.backend.data_dir().join("accent.txt")
    }

    /// Where "From file" reads the rest of the colours from (and the accent, if it's there).
    fn theme_file(&self) -> std::path::PathBuf {
        self.backend.data_dir().join("theme.conf")
    }

    /// The theme file's colours, while "From file" is picked.
    fn file_theme(&self) -> theme::FileTheme {
        if self.accent_source == AccentSource::File { theme::file_theme(&self.theme_file()) } else { theme::FileTheme::default() }
    }

    /// The accent before `accent_color` deepens it for light pages.
    fn base_accent(&self) -> Color32 {
        match self.accent_source {
            AccentSource::Custom(c) => c,
            AccentSource::System => theme::system_accent().unwrap_or_else(|| self.look().accent(self.cover_accent())),
            AccentSource::File => (self.file_theme().accent).or_else(|| theme::file_accent(&self.accent_file())).unwrap_or_else(|| self.look().accent(self.cover_accent())),
            AccentSource::Theme => self.look().accent(self.cover_accent()),
        }
    }

    /// The cover's accent, fading from the last cover's with the background.
    fn cover_accent(&self) -> Color32 {
        theme::lerp_color(self.accent_from, self.accent, self.art_blend)
    }

    fn accent_color(&self) -> Color32 {
        let c = self.base_accent();
        // A pale cover colour would barely show on light pages: deepen it.
        if theme::light() { theme::deepen(c, theme::bg(), 3.0) } else { c }
    }

    /// Whether pages draw light: Settings › Appearance › Mode, in any theme.
    fn light_pages(&self, ctx: &egui::Context) -> bool {
        // A theme file's background says which it is.
        if let Some(light) = theme::file_light() {
            return light;
        }
        self.appearance.is_light(ctx)
    }

    /// The active theme. Synced once per frame (`sync_look`), so this is a plain index, not a search.
    fn look(&self) -> &'static crate::preset::Preset {
        crate::preset::active()
    }

    /// The theme as Now playing draws it: with the look picked there over it.
    fn np_look(&self) -> &'static crate::preset::Preset {
        self.np_look_shown.over(self.look())
    }

    fn sync_look(&self) {
        if crate::preset::active().id != self.theme_id {
            crate::preset::set_active(&self.theme_id);
        }
    }

    /// Height of the bottom player area (a floating bar leaves a margin around it).
    /// Back to the cover after a video had the background.
    fn restore_art(&mut self) {
        if self.look().background.video_backdrop
            && let Some(art) = self.cover_colours().cloned()
            && let Some(bg) = &self.bg
        {
            self.art_brightness = art.brightness;
            bg.set_live(art);
        }
    }

    /// The colours of the cover on screen: the animated cover's while it's up, else the
    /// still cover's (when it's the song playing's).
    fn cover_colours(&self) -> Option<&crate::art::Art> {
        let id = self.current_id()?;
        self.cover_clip
            .as_ref()
            .filter(|c| c.id == id && c.showing())
            .and(self.clip_art.as_ref())
            .filter(|(clip, _)| clip == id)
            .map(|(_, art)| art)
            .or_else(|| self.track_art.as_ref().filter(|_| self.art_key.as_deref() == Some(id)))
    }

    /// The accent and background to [`Self::cover_colours`], crossfading there.
    fn show_cover_colours(&mut self, now: f64) {
        let Some(art) = self.cover_colours().cloned() else { return };
        // From what shows now: a fade still under way hands over from its middle.
        let blend = self.art_blend_at(now);
        self.accent_from = theme::lerp_color(self.accent_from, self.accent, blend);
        self.accent = art.accent;
        self.art_prev.hand_over(self.art_brightness, blend);
        self.art_brightness = art.brightness;
        if let Some(bg) = &self.bg {
            bg.set_art(art, blend);
        }
        self.art_changed = now;
        self.art_blend = 0.0;
    }

    /// How far the background is through its crossfade to the latest art, 0..1 eased.
    fn art_blend_at(&self, now: f64) -> f32 {
        let b = &self.look().background;
        theme::ease_in_out(((now - self.art_changed - b.crossfade_delay as f64) / b.crossfade_secs.max(0.05) as f64) as f32)
    }

    /// The animated cover stops (Now playing closed, the window hidden): the colours go
    /// back to the still cover's if they were its.
    fn drop_cover_clip(&mut self, now: f64) {
        if self.cover_clip.take().is_some_and(|c| c.showing() && self.clip_art.as_ref().is_some_and(|(id, _)| *id == c.id)) {
            self.show_cover_colours(now);
        }
    }

    fn bar_height(&self) -> f32 {
        let c = &self.look().chrome;
        if c.player_bar == crate::preset::PlayerBar::Floating { c.bar_height + c.bar_margin[1] } else { c.bar_height }
    }

    /// How far the player bar has left the window, 0 to 1: faded out with Now playing's controls,
    /// or slid away on the lyrics.
    fn bar_gone(&self) -> f32 {
        let faded = if self.np_controls <= 0.02 { 1.0 } else { 1.0 - self.np_controls };
        self.bar_away.max(faded)
    }

    /// What now playing leaves the player bar at its bottom.
    fn np_bar_height(&self) -> f32 {
        // Fading out with the other controls it leaves its place empty: nothing moves for it.
        if self.fullscreen { 0.0 } else { self.bar_height() * (1.0 - self.bar_away) }
    }

    pub(super) fn open_manual_lyrics_dialog(&mut self) {
        let Some(track) = self.playing_track().cloned() else { return };
        let secs = track
            .duration
            .or_else(|| self.audio.status.duration().map(|d| d.as_secs() as u32).filter(|&s| s > 0));
        let duration = secs.map(fmt_time).unwrap_or_default();
        // A day at most: no song is longer, and it keeps the milliseconds in range.
        let track_duration_ms = secs.map_or(0, |s| s.min(86_400) as i32 * 1000);
        self.dialog = Some(Dialog::ManualLyrics(dialogs::ManualLyrics {
            video_id: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist_line(),
            album: track.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            duration,
            track_duration_ms,
            searching: false,
            generation: 0,
            results: None,
            import_error: None,
            picked_import: std::sync::Arc::default(),
        }));
    }

    fn toast(&mut self, msg: impl Into<String>) {
        let msg = without_urls(msg.into());
        if !self.pending_unlikes().is_empty() {
            self.toast_after_unlike = Some(msg);
            return;
        }
        self.settle();
        self.toast_after_unlike = None;
        self.toast = Some((msg, -1.0));
    }

    /// A toast with an Open folder button that opens `dir`.
    fn toast_folder(&mut self, msg: impl Into<String>, dir: std::path::PathBuf) {
        let msg = msg.into();
        self.toast_folder = Some((without_urls(msg.clone()), dir));
        self.toast(msg);
    }

    /// The folder the toast up now opens, if it has an Open folder button.
    fn shown_folder(&self) -> Option<&std::path::PathBuf> {
        let (msg, _) = self.toast.as_ref()?;
        self.toast_folder.as_ref().filter(|(m, _)| m == msg).map(|(_, dir)| dir)
    }

    /// How long the toast stays before it fades: long enough to reach its Undo or Open
    /// folder, if it has one.
    fn toast_hold(&self) -> f32 {
        let secs = self.look().app.toast_look.secs.max(1.5);
        if self.undo.is_some() || self.shown_folder().is_some() { secs.max(7.0) } else { secs }
    }

    /// Settings › Storage's Clear cache, once asked. An update that's downloading or
    /// waiting to install keeps its files.
    /// Settings › Storage › Keep played songs on disk, as set now, to the backend; a smaller
    /// size is trimmed to at once.
    pub(super) fn apply_audio_cache(&mut self) {
        self.backend.set_audio_cache(if self.audio_cache { crate::audio_cache::cap_bytes(self.audio_cache_gb) } else { 0 });
    }

    fn clear_cache(&mut self, ctx: &egui::Context) {
        use crate::update::State;
        let keep_updates = self.updater.as_ref().is_some_and(|u| matches!(u.state(), State::Downloading { .. } | State::Ready { .. }));
        self.storage.clear(ctx, self.backend.data_dir(), keep_updates);
    }


}



/// Seconds on a clock that keeps going while the window is hidden. egui's
/// (`ctx.input(|i| i.time)`) stands still then, as only `logic` runs: this one is for what
/// must run out unseen (a toast's Undo, the switch to the mini player).
pub(super) fn clock() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

fn window_refocused(was_focused: &mut bool, focused: bool) -> bool {
    let previous = std::mem::replace(was_focused, focused);
    focused && !previous
}

#[derive(Clone, Copy)]
struct FocusChange {
    lost: bool,
    regained: bool,
    pointer_over: bool,
    now: f64,
}

#[derive(Clone, Copy)]
struct WindowAvailability {
    busy: bool,
    hidden: bool,
    fullscreen: bool,
}

const FOCUS_MINI_RESTORE_DELAY: f64 = 0.05;
/// How long focus stays away before the window turns into the mini player. A window
/// restored from minimized still reports the focus it lost then, for a frame or two.
const FOCUS_MINI_SWITCH_DELAY: f64 = 0.1;
/// A switch whose frame comes this much later waited behind a minimized window, where no
/// frames run, so the focus it saw is out of date: wait again.
const FOCUS_MINI_STALE: f64 = 0.5;

/// System file pickers open: they take focus from the window like another app would,
/// but the window should stay as it is behind them.
static PICKERS_OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Runs a system file picker, which blocks until it's closed (call it off the UI thread).
/// `None`: nothing picked.
pub(crate) fn picking<T>(pick: impl FnOnce() -> Option<T>) -> Option<T> {
    if crate::open::blocked() { None } else { while_picking(pick) }
}

/// `pick`, counted as an open picker for as long as it runs.
fn while_picking<T>(pick: impl FnOnce() -> T) -> T {
    PICKERS_OPEN.fetch_add(1, Ordering::Relaxed);
    let picked = pick();
    PICKERS_OPEN.fetch_sub(1, Ordering::Relaxed);
    picked
}

fn auto_mini_allowed(
    enabled: bool,
    google_sign_in: bool,
    spotify_sign_in: bool,
    tray_interacting: bool,
    picker_open: bool,
) -> bool {
    enabled && !google_sign_in && !spotify_sign_in && !tray_interacting && !picker_open
}

fn focus_mini_request(
    enabled: bool,
    active: &mut bool,
    interacted: &mut bool,
    restore_at: &mut Option<f64>,
    switch_at: &mut Option<f64>,
    window: WindowAvailability,
    change: FocusChange,
) -> Option<bool> {
    if change.lost {
        *restore_at = None;
        *interacted = false;
        *switch_at = Some(change.now + FOCUS_MINI_SWITCH_DELAY);
    }
    if change.regained {
        *switch_at = None;
    }
    if let Some(at) = *switch_at {
        if !enabled || *active || window.busy || window.hidden || window.fullscreen {
            *switch_at = None;
        } else if change.now >= at + FOCUS_MINI_STALE {
            *switch_at = Some(change.now + FOCUS_MINI_SWITCH_DELAY);
        } else if change.now >= at {
            *switch_at = None;
            *active = true;
            return Some(true);
        }
    }
    if !*active {
        *restore_at = None;
        return None;
    }
    if change.regained {
        *restore_at = (!change.pointer_over).then_some(change.now + FOCUS_MINI_RESTORE_DELAY);
    }
    if restore_at.is_some_and(|at| change.now >= at) {
        *restore_at = None;
        if change.pointer_over {
            return None;
        }
        let keep_mini = std::mem::take(interacted);
        if !keep_mini {
            *active = false;
            return Some(false);
        }
    }
    None
}

impl eframe::App for App {
    /// With a window material, nothing under the pages but what they paint.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.mini.pill_showing() || crate::backdrop::active() != crate::backdrop::Backdrop::None {
            return [0.0; 4];
        }
        // Opaque: a see-through window (made for the pill) mustn't show the desktop here.
        let [r, g, b, _] = Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32();
        [r, g, b, 1.0]
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        pace::frame(ctx);
        // Before anything is timed this frame: toasts and the recognize window expire here.
        theme::set_anim_speed(ctx, self.anim_speed);
        theme::set_rubber_band(ctx, self.rubber_band);
        if theme::set_always_show_scrollbars(self.always_show_scrollbars) && self.chrome_applied.is_some() {
            self.chrome_applied = Some(String::new());
        }
        self.lyric_view.release_hidden(ctx.cumulative_pass_nr());
        self.mini.release_hidden(ctx.cumulative_pass_nr());
        let now = ctx.input(|i| i.time);
        let wall = clock();
        let focused = ctx.input(|i| i.focused);
        let pointer_over = self.mini.clicks_activate() && ctx.input(|i| i.pointer.hover_pos()).is_some();
        let lost_focus = self.was_focused && !focused;
        let refocused = window_refocused(&mut self.was_focused, focused);
        let hidden = self.in_tray || ctx.input(|i| i.viewport().minimized == Some(true));
        let tray_interacting = crate::tray::interacting()
            || (self.tray.is_some() && ctx.input(|i| i.viewport().close_requested()));
        let auto_mini = auto_mini_allowed(
            self.auto_mini_on_focus_loss,
            self.signing_in.load(Ordering::Relaxed),
            self.transfer.signing_in.load(Ordering::Relaxed),
            tray_interacting,
            PICKERS_OPEN.load(Ordering::Relaxed) > 0,
        );
        if let Some(on) = focus_mini_request(
            auto_mini,
            &mut self.focus_mini_active,
            &mut self.focus_mini_interacted,
            &mut self.focus_mini_restore_at,
            &mut self.focus_mini_switch_at,
            WindowAvailability {
                busy: self.mini.busy(),
                hidden,
                fullscreen: self.fullscreen,
            },
            FocusChange { lost: lost_focus, regained: refocused, pointer_over, now: wall },
        ) {
            self.mini.request(on);
        }
        for at in [self.focus_mini_restore_at, self.focus_mini_switch_at].into_iter().flatten() {
            ctx.request_repaint_after(Duration::from_secs_f64((at - wall).max(0.0)));
        }
        if tray_interacting && self.focus_mini_active {
            self.focus_mini_interacted = true;
        }
        if refocused && self.ratings.refresh_if_stale(now) {
            // Refresh Liked Music too. Its entries stand in for individual rating reads.
            self.request_liked(false);
        }
        self.sync_look();
        self.pump(ctx, now);
        self.sync_history_queue();
        self.sync_sleep();
        self.sync_staged();
        // A sorted playlist that loads again in a while, for its new order.
        if let Some(t) = self.sorting.values().filter_map(lists::SortWait::due).reduce(f64::min) {
            ctx.request_repaint_after(Duration::from_secs_f64((t - now).max(0.0)));
        }
        self.skip_segments(ctx);
        self.keep_looping(ctx);
        hotkeys::poll(self, ctx, frame);
        // System media controls and taskbar buttons follow the player however it changed.
        let playing = self.playing() || self.buffering;
        let live = self.is_live();
        if let Some(m) = &mut self.media {
            // Play and pause from the OS skip the frame while they'd do what `toggle` does.
            m.set_direct(self.queue.index.is_some() && self.resume_at.is_none() && !self.jam.guest());
            // Not for a song shown without loading, while the last one may still be stopping.
            if self.resume_at.is_none() {
                m.sync_length(self.audio.status.stream_duration(self.generation), live);
            }
            // A song not loaded yet is at its start point; the player may still be stopping.
            let at = if self.phones.on() { None } else { self.resume_at };
            let pos = (!live).then(|| at.unwrap_or_else(|| self.audio.status.position()));
            m.sync(playing, self.buffering, pos);
            if let Some(wait) = m.sync_volume(self.audio.volume()) {
                ctx.request_repaint_after(wait);
            }
            m.sync_modes(self.queue.shuffled(), self.queue.repeat);
        }
        // No sleep while playing, and the screen stays on for a video on show: this song's
        // (picture in picture keeps the last one's player for a song after it), or for
        // any song with Settings › Playback › Keep the screen on while music plays.
        let video = self.shown_video().is_some_and(|t| {
            self.video.as_ref().is_some_and(|(id, p, _)| *id == t.id && p.as_ref().is_some_and(|p| !p.failed()))
        });
        if let Some(a) = &mut self.awake {
            // This computer may sleep while a phone plays.
            a.set(crate::awake::Keep::of(playing && !self.phones.on(), video, self.keep_screen_on));
        }
        self.request_lyric_extras();
        // Upload: files from the picker, or dropped onto the window.
        let mut files = self.picked_uploads.lock().unwrap().take().unwrap_or_default();
        files.extend(ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_owned()).filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>()));
        if !files.is_empty() {
            self.upload_files(files);
        }
        self.settings_file_picked(ctx, frame);
        self.poll_move_downloads(ctx, frame);
        self.themes_poll();
        transfer::poll(self, ctx, now);
        let wayland = integrations::is_wayland(frame);
        // Opened again, or a link, before a launch at sign-in has hidden itself: it stays out.
        if crate::deeplink::take_show() {
            self.start_hidden = None;
            self.bring_back(ctx, wayland);
        }
        for link in crate::deeplink::take() {
            // Opened with a link (a song, a playlist, a Jam invite): that's what's wanted,
            // not last session's song, even while the link is still being looked up.
            self.resume_on_open_pending = false;
            self.start_hidden = None;
            self.bring_back(ctx, wayland);
            self.actions.push(Action::OpenLink(link, false));
        }
        for a in std::mem::take(&mut self.actions) {
            self.apply(a);
        }
        if std::mem::take(&mut self.resume_on_open_pending) {
            self.resume_on_open();
        }
        jam::tick(self);
        self.poll_offline_play();
        self.seek_wheel_rest(ctx, now);
        jam::dev_script(self, ctx, now);
        self.dev_skip(ctx, now);
        if self.page_changed < 0.0 {
            self.page_changed = now;
        }
        // Dev hook: YTM_FAKE_FULLSCREEN=<secs> lays out as full screen from then on, without touching the window.
        if let Some(t) = dev_var("YTM_FAKE_FULLSCREEN").and_then(|v| v.parse::<f64>().ok()) {
            self.fullscreen = now >= t;
        }
        // Dev hook: YTM_NP_TOGGLE_AT=<secs>[,<secs>…] clicks the Lyrics chip at those times.
        if let Some(v) = dev_var("YTM_NP_TOGGLE_AT") {
            let times: Vec<f64> = v.split(',').filter_map(|t| t.parse().ok()).collect();
            let id = egui::Id::unique("dev-np-toggles");
            let done: usize = ctx.data(|d| d.get_temp(id)).unwrap_or(0);
            if let Some(&t) = times.get(done) {
                if now >= t {
                    ctx.data_mut(|d| d.insert_temp(id, done + 1));
                    self.np_tab = if self.np_tab == NpTab::Lyrics { NpTab::Art } else { NpTab::Lyrics };
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(t - now));
                }
            }
        }
        fit_window_to_monitor(ctx);
        // Dev hook: YTM_MINI=<secs>[,<secs>…] switches between the mini player and the
        // full window at those times (YTM_MINI=1: the mini player after a second).
        if let Some(v) = dev_var("YTM_MINI") {
            let times: Vec<f64> = v.split(',').filter_map(|t| t.parse().ok()).collect();
            let id = egui::Id::unique("dev-mini");
            let done: usize = ctx.data(|d| d.get_temp(id)).unwrap_or(0);
            if let Some(&t) = times.get(done) {
                if now >= t {
                    ctx.data_mut(|d| d.insert_temp(id, done + 1));
                    self.mini.request(done.is_multiple_of(2));
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64((t - now).min(0.2)));
                }
            }
        }
        if let Some(on) = self.mini.take_request() {
            self.set_mini(ctx, on, now);
        }
        self.mini.tick(ctx, now, self.fullscreen);
        // Not over the sign-in window, which is another process's, or a system file picker:
        // both are ordinary windows.
        let signing_in = self.signing_in.load(Ordering::Relaxed) || self.transfer.signing_in.load(Ordering::Relaxed);
        let picking = PICKERS_OPEN.load(Ordering::Relaxed) > 0;
        self.mini.sync_full_level(ctx, self.window_on_top && !signing_in && !picking, self.in_tray);
        self.mini.snap_after_swipe(ctx, frame, now);
        #[cfg(target_os = "macos")]
        self.mini.sync_spaces(frame);
        #[cfg(windows)]
        self.mini.sync_spaces(ctx, frame);
        self.tray_window(ctx, frame);
        crate::tray::finish_interaction();
        #[cfg(target_os = "macos")]
        self.mini.sync_click_activation(ctx, frame);
        #[cfg(target_os = "macos")]
        self.mac_window(ctx);
        self.sync_title(ctx);
        let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        // Only the full window: the mini player is small and kept in sight, and switching
        // to or from it changes the window under the check. One about to turn into it (focus
        // went to a window that may cover it) waits for that.
        let shown = !self.in_tray && !minimized && !self.mini.busy() && self.focus_mini_switch_at.is_none();
        if refocused {
            self.occlusion.recheck();
        }
        self.occlusion.poll(ctx, frame, shown);
        self.occluded = shown && ctx.input(|i| i.viewport().occluded == Some(true));
        self.window_hidden = self.in_tray || minimized || self.occluded;
        self.save_hidden(ctx, frame);
        self.trim_hidden(ctx);
        comments::sweep_gifs();
        self.ask_lyrics(ctx);
        self.sync_spectrum();
        // Nothing takes a video's frames now, while its decoder would go on working in bursts.
        if self.window_hidden || self.mini.busy() {
            self.drop_cover_clip(now);
        }
        // Picture in picture goes on with the video, on the way there and back included.
        if self.window_hidden || (self.mini.busy() && !mini::video_active()) {
            // On its own: it outlasts the video while it fades out.
            self.glow = None;
            if self.video.take().is_some() {
                self.video_frame = None;
                self.restore_art();
            }
        } else if self.mini.busy() && self.shown_video().is_none() {
            // Come to a song in there: nothing draws the light, so it wouldn't fade out.
            self.glow = None;
        }
        self.sync_remote(ctx);
        self.sync_phones(ctx);
        self.save_phones(ctx, frame);
        self.sync_speaker_search(ctx);
        self.sync_song_sound();
        self.sync_tempo();
        self.sync_discord(ctx);
        self.sync_song_notification(ctx);
        self.sync_scrobbles();
        self.sync_history();
        self.sync_server_queue(refocused, now);
        self.tick_updates(ctx, now);
        self.tick_themes(ctx, now);
        let np = widgets::NowPlaying {
            song: self.playing_song(),
            // Autoplay moved on from it, say: its play button starts it again.
            source: self.queue_source.clone().filter(|_| !self.queue.plays_elsewhere()),
            playing: self.playing() || self.buffering,
        };
        ctx.data_mut(|d| d.insert_temp(widgets::NowPlaying::id(), np));
        // Toasts go by `clock`: an Undo's time runs out with the window hidden too.
        let hold = f64::from(self.toast_hold()) + theme::secs(0.4);
        let toast_hovered = !self.window_hidden && shell::toast_hovered(ctx);
        if let Some((_, t)) = &mut self.toast {
            if *t < 0.0 {
                *t = wall;
            } else if toast_hovered && wall - *t > 0.25 {
                // The toast stays available while its Undo is under the pointer.
                *t = wall - 0.25;
            } else if wall - *t > hold {
                self.toast = None;
            }
        }
        if self.toast.is_none() {
            self.settle();
            if let Some(msg) = self.toast_after_unlike.take() {
                self.toast = Some((msg, wall));
                ctx.request_repaint();
            }
        } else if self.undo.is_some()
            && let Some((_, t)) = &self.toast
        {
            // Woken for it to run out when nothing else draws (hidden, say).
            ctx.request_repaint_after(Duration::from_secs_f64((t + hold - wall).max(0.0) + 0.01));
        }
        recognize::tick(self, ctx);
        if self.page != Page::Recap || self.mini.busy() {
            recap::leave(self);
        }
        hook_preview::tick(self, ctx);
        self.request_waveform();
        // Frame pacing: idle costs nothing. While a song plays, the now-playing view and a
        // page with something moving (the playing row's bars, a drifting background) run at
        // ~30 fps so the seekbar glides; a still page at 10. The synced lyrics ask for 60 while they
        // animate (the karaoke sweep must be smooth), or the screen's rate with "Lyrics at
        // the screen's refresh rate" on. Paused draws nothing; buffering and the tray poll
        // at 4 fps. Each egui frame re-lays-out the UI, so frame rate is the main CPU cost.
        // With "High refresh rate" on, whatever plays runs at the screen's rate instead.
        let playing = self.playing();
        // Not with nothing to show (a jam's empty room): it would be opening forever.
        let np_shown = self.np_open && self.current().is_some();
        // Here, not where the microphone is drawn: that isn't there in every frame.
        sing::settle_download(self, ctx, np_shown);
        let np_progress = theme::anim_bool_timed(
            ctx,
            "np-open",
            np_shown,
            self.look().app.np_open_secs,
        )
        .min(1.0);
        let np_transition = (np_shown && np_progress < 1.0) || (!np_shown && np_progress > 0.0);
        self.quick_frames = false;
        if self.window_hidden {
            // In the tray, minimized or covered: nothing to draw, only the player
            // bookkeeping. The audio thread's events wake it; what goes by the clock asks
            // for its own time (here, or where it's kept: trim, A-B loop, SponsorBlock).
            if let Some(wait) = self.hidden_wait(playing) {
                ctx.request_repaint_after(wait);
            }
        } else if np_transition || playing {
            let still = !np_transition && !self.np_open && !self.mini.busy() && !widgets::equalizer_shown(ctx) && !shell::browse_moves(self);
            let gap = pace::playback_gap(self.high_refresh, still);
            self.quick_frames = playing && gap < pace::STILL_GAP;
            pace::repaint_after(ctx, gap);
        } else if self.buffering {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Linux: links asked for this frame are opened with the session's own environment (see `open`).
        let _links = crate::open::DrainLinks(ctx.clone());
        self.shortcuts(&ctx);
        // Full screen is now playing's: whatever closes it (L, a link to a page, the queue
        // emptied under it) leaves full screen too, or the window would stay full screen
        // with nothing in it (#239).
        if self.fullscreen && !(self.np_open && self.current().is_some()) && dev_var("YTM_FAKE_FULLSCREEN").is_none() {
            self.set_fullscreen(&ctx, false);
        }
        self.rating_settings.share_unlike_settings(&ctx, self.backend.api().epoch());
        widgets::set_double_click_to_play(&ctx, self.double_click_to_play);
        crate::shader::set_glass_on(self.glass_on);
        let now = ctx.input(|i| i.time);
        self.sync_ratings(&ctx, now);
        self.sync_heart_likes(&ctx, now);
        recognize::popout(self, &ctx);
        // In the tray, or minimized: nothing would be seen, so nothing is drawn. eframe skips
        // a minimized window itself, but not one hidden in the tray (it can't tell on Windows
        // or X11), and would otherwise draw the whole window, background and glass included,
        // for every frame the player asks for. The player's bookkeeping is all in `logic`.
        if self.window_hidden {
            if self.trim == Trim::Paint {
                // This frame is painted for it: the textures go now, not when the window's back.
                if let Some(gl) = frame.gl() {
                    crate::shader::shrink_glass(gl);
                }
                self.trim = Trim::Page;
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            return;
        }
        self.sync_spectrum();
        let screen = ctx.content_rect();

        self.sync_look();
        self.art_blend = self.art_blend_at(now);
        if self.art_blend < 1.0 {
            // The crossfade to new art (and its accent) finishes even while paused.
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        let look = self.look();
        // A spring's overshoot isn't for this: it would say "covered" before it is.
        let np = theme::anim_bool_timed(&ctx, "np-open", self.np_open && self.current().is_some(), look.app.np_open_secs).min(1.0);
        // The pages keep their mode while now playing slides over them. Now playing is dark;
        // once it's most of the way up, so are the player bar and what opens over it.
        theme::set_file_theme(&ctx, self.file_theme());
        let light = self.light_pages(&ctx) && !self.fullscreen;
        let bar_light = light && np < 0.5;
        theme::set_mode(&ctx, light);
        // The mini player, or nothing but the background while the window changes size.
        let layout = self.mini.layout(&ctx);
        // Only the player bar shows the window's material once the pages are covered.
        crate::backdrop::follow(crate::backdrop::shows() && !self.mini.pill_showing(), light && (np < 1.0 || layout != mini::Layout::Full));
        #[cfg(target_os = "linux")]
        theme::sync_window_theme(&ctx, self.light_pages(&ctx));
        // The installed fonts arrived: the theme's can be loaded now. Not the first frame,
        // which is applying anyway and adds a texture loader.
        if self.chrome_applied.is_some() && theme::fonts_became_ready() {
            self.chrome_applied = Some(String::new());
        }
        // With the lyrics look picked from another theme, whose font may be another too. By
        // where each is kept, not by id: an installed theme replaced by a newer version of
        // itself keeps its id, and is another theme to apply.
        let chrome = format!("{:p}|{:p}", look, self.lyric_prefs.style(look));
        if self.chrome_applied.as_deref() != Some(chrome.as_str()) {
            if self.chrome_applied.is_none() {
                ctx.add_texture_loader(Arc::new(crate::images::Textures::default()));
            }
            theme::apply_chrome(&ctx, look, self.lyric_prefs.style(look));
            self.chrome_applied = Some(chrome);
        }
        let accent = self.accent_color();
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("accent"), accent));
        // The file can change with nothing else going on here.
        if self.accent_source == AccentSource::File {
            ctx.request_repaint_after(Duration::from_secs(2));
        }
        // Song menus, the mini player's too, offer Ctrl+click to add to it.
        widgets::set_quick_add(&ctx, self.quick_add_target().map(|(_, title)| title));
        // Before the mini player's early returns: its card's menu copies links too.
        if let Some(url) = self.share_pending.take() { ctx.copy_text(url); }
        let app_style = &look.app;
        // Once now playing has slid all the way up it hides everything but the player
        // bar, so the pages and the full-screen background under it aren't drawn.
        let covered = !self.fullscreen && np >= 1.0;
        titlebar::set_fullscreen(&ctx, self.fullscreen);
        titlebar::set_classic(&ctx, self.classic_titlebar);
        titlebar::sync(&ctx, layout == mini::Layout::Full);
        dev::dev_memory(&ctx, now);
        dev::dev_probe(&ctx);
        if layout == mini::Layout::Mini && mini::video_active() {
            mini::video_pip(self, ui, now);
            // Any shape: by every edge and corner, unlike the strip.
            titlebar::resize_edges(&ctx);
            shell::toast(self, &ctx);
            self.mini.fade_in(&ctx, now, Color32::BLACK);
            dev_screenshot(&ctx, now);
            self.autoscroll.after_frame(&ctx);
            return;
        }
        if layout == mini::Layout::Mini && mini::pill_active() {
            mini::pill(self, ui, frame, now);
            dev_screenshot(&ctx, now);
            self.autoscroll.after_frame(&ctx);
            return;
        }
        if layout != mini::Layout::Full {
            shell::background(self, ui, screen, now);
            if layout == mini::Layout::Mini {
                mini::strip(self, ui, now);
                titlebar::resize_sides(&ctx);
                // "Sign in to like songs" and such: shown here too, not timed out unseen.
                shell::toast(self, &ctx);
                self.mini.fade_in(&ctx, now, shell::base_color(self));
            }
            dev_screenshot(&ctx, now);
            // The mini player's middle clicks too.
            self.autoscroll.after_frame(&ctx);
            return;
        }
        // Now playing all the way up paints over all of it, under the player bar too.
        if np >= 1.0 {
            // Not drawn, but now playing's own backdrop runs on the same clock.
            shell::background_clock(self, now);
        } else {
            shell::background(self, ui, screen, now);
        }
        // Song menus everywhere (now playing's too) offer Hide or Unhide by it.
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("hidden-tracks"), Arc::clone(&self.hiding)));
        // The snapshots are consumed by page widgets. Keep their allocations while the
        // page is covered, then publish the latest state as soon as it is drawn again.
        if !self.fullscreen && np < 1.0 {
            let progress_matches = self.download_progress_snapshot.len()
                == self.download_runs.iter().filter(|r| !r.title.is_empty()).count()
                && self.download_progress_snapshot.iter().zip(self.download_runs.iter().filter(|r| !r.title.is_empty()))
                    .all(|((key, done), run)| key == &run.key && *done == run.done as f32 / run.total.max(1) as f32);
            if !progress_matches {
                self.download_progress_snapshot = Arc::new(self.download_runs.iter().filter(|r| !r.title.is_empty())
                    .map(|r| (r.key.clone(), r.done as f32 / r.total.max(1) as f32)).collect());
            }
            let kept_matches = if self.logged_in {
                self.kept_downloaded_snapshot.len() == self.kept_downloaded.len() + usize::from(self.download_liked)
                    && self.kept_downloaded_snapshot.iter().take(self.kept_downloaded.len()).eq(self.kept_downloaded.iter())
                    && (!self.download_liked || self.kept_downloaded_snapshot.last().is_some_and(|id| id == lists::LIKED_MUSIC))
            } else {
                self.kept_downloaded_snapshot.is_empty()
            };
            if !kept_matches {
                self.kept_downloaded_snapshot = Arc::new(if self.logged_in {
                    self.kept_downloaded.iter().cloned().chain(self.download_liked.then(|| lists::LIKED_MUSIC.to_owned())).collect()
                } else { Vec::new() });
            }
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::unique("download-progress"), Arc::clone(&self.download_progress_snapshot));
                d.insert_temp(egui::Id::unique("kept-downloaded"), Arc::clone(&self.kept_downloaded_snapshot));
            });
        }
        if !self.fullscreen && !covered {
            // The top of the window, down to the search box's row: what's on it comes after.
            titlebar::drag_area_over_search(ui, egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), titlebar::HEIGHT)), "main");
        }
        let mut floating_slot = None;
        // What of the queue drawer is below the Settings sheet's region.
        let mut queue_foot = None;
        // While now playing is up or on its way, it's one sheet over the whole window, the
        // part under the player bar included. The bar then goes on a layer of its own, kept
        // just above it, so the sheet slides up behind the bar instead of over it.
        let over_np = (!self.fullscreen && np > 0.001).then(|| {
            let bar = nowplaying::bar_layer();
            ctx.set_sublayer(nowplaying::layer(), bar);
            bar
        });
        np_controls::rest(self, &ctx, now);
        np_controls::settle_look(self, &ctx, now);
        nowplaying::tuck_bar(self, &ctx, now);
        // Sinking a little as it fades, and out of the window once it's gone: a tap where a
        // button was only brings it back.
        let faded = if self.np_controls <= 0.02 { self.bar_height() } else { 12.0 * (1.0 - self.np_controls) };
        let tucked = egui::vec2(0.0, (self.bar_height() * self.bar_away).max(faded));
        // The sidebar goes down beside a floating bar: the bar's panel comes after it then.
        let beside_bar = app_style.sidebar_full_height && look.chrome.player_bar == crate::preset::PlayerBar::Floating && !self.fullscreen && !covered;
        // What of the sidebar is below the Settings sheet's region.
        let mut side_foot = None;
        if !self.fullscreen && !beside_bar {
            let pages = theme::set_mode(&ctx, bar_light);
            let floating = look.chrome.player_bar == crate::preset::PlayerBar::Floating;
            let bar_alpha = app_style.bar_alpha.clamp(0.0, 1.0);
            let frame = if floating {
                let [x, y] = look.chrome.bar_margin;
                egui::Frame::new().inner_margin(egui::Margin { left: x as i8, right: x as i8, top: 0, bottom: y as i8 })
            } else {
                let fill = match look.chrome.bar_np_alpha.filter(|_| self.np_open) {
                    Some(a) => theme::shade(a),
                    None => shell::bar_fill(shell::flat_bar_color(self), look, bar_alpha),
                };
                let mut f = egui::Frame::new().fill(fill);
                if (app_style.bar_border || look.chrome.bar_border_alpha.is_some()) && (look.chrome.bar_np_border || !self.np_open) && !look.chrome.bar_edge_top {
                    f = f.stroke(egui::Stroke::new(1.0, theme::glass(look.chrome.bar_border_alpha.unwrap_or(0.1))));
                }
                f
            };
            egui::Panel::bottom("player").resizable(false)
                .exact_size(self.bar_height())
                // Over now playing its fill goes on the bar's own layer, with the rest of it.
                .frame(if over_np.is_some() && !floating { egui::Frame::new() } else { frame })
                .show_separator_line(false)
                .show(ui, |ui| {
                    if bar_light != light {
                        ui.style_mut().visuals = ctx.global_style().visuals.clone();
                    }
                    if floating {
                        // Drawn over the page once that's down, for it to frost.
                        floating_slot = Some(ui.max_rect());
                        return;
                    }
                    match over_np {
                        Some(layer) => {
                            let r = ui.max_rect().translate(tucked);
                            let mut bar = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(r));
                            bar.multiply_opacity(self.np_controls);
                            bar.painter().add(frame.paint(r));
                            bar_layer_state(&ctx, layer, r);
                            shell::player_bar(self, &mut bar, now)
                        }
                        None => shell::player_bar(self, ui, now),
                    }
                });
            theme::set_mode(&ctx, pages);
        }
        self.queue_float = None;
        if self.fullscreen || covered {
            shell::sidebar_resize_settle(self, &ctx);
        }
        if !self.fullscreen && !covered {
            use crate::preset::SidebarStyle;
            let side_alpha = app_style.sidebar_alpha.clamp(0.0, 1.0);
            // Clear over the top of a page, filling in as it scrolls.
            let side_alpha = if app_style.nav_item.scroll_fill { side_alpha * (self.page_scrolled / 40.0).clamp(0.0, 1.0) } else { side_alpha };
            // The logo's row is 32 points tall.
            // On macOS the window controls and sidebar toggle occupy the row above it.
            let below = if cfg!(target_os = "macos") { titlebar::HEIGHT as i8 } else { 0 };
            let side_margin = egui::Margin { left: 14, right: 14, top: titlebar::top_margin(16, 32.0) + below, bottom: 16 };
            let border = egui::Stroke::new(if app_style.sidebar_border > 0.0 { 1.0 } else { 0.0 }, theme::glass(app_style.sidebar_border));
            let side_frame = match app_style.sidebar {
                SidebarStyle::Glass => egui::Frame::new().fill(theme::panel(side_alpha)).inner_margin(side_margin),
                SidebarStyle::Transparent => egui::Frame::new().inner_margin(side_margin),
                SidebarStyle::Solid => egui::Frame::new().fill(look.solid()).stroke(border).inner_margin(side_margin),
                SidebarStyle::Floating => egui::Frame::new()
                    .fill(theme::panel(side_alpha.max(0.3)))
                    .stroke(egui::Stroke::new(1.0, theme::glass_panel(0.08)))
                    .corner_radius(egui::CornerRadius::same(theme::panel_radius().max(12)))
                    .outer_margin(egui::Margin { left: 10, right: 4, top: 10 + below, bottom: 10 })
                    .inner_margin(egui::Margin::symmetric(12, 14)),
            };
            // As wide as it's drawn: the rail's width once collapsed.
            let full_side = shell::sidebar_w(self, &ctx);
            let collapse = shell::sidebar_collapse(self, &ctx);
            let side_w = full_side - (full_side - shell::rail_w(self)) * collapse;
            let side = egui::Panel::left("nav").resizable(false)
                .exact_size(side_w)
                .frame(side_frame)
                .show_separator_line(false)
                .show(ui, |ui| {
                    if let (Some([a, px]), Some(bg)) = (app_style.nav_item.cover_tint.filter(|_| !light && !self.flat_bg), self.bg.as_ref()) {
                        // The cover's blur showing through the top of the sidebar, fading out.
                        let r = ui.max_rect().expand2(egui::vec2(14.0, 0.0));
                        let band = egui::Rect::from_min_size(egui::pos2(r.left(), screen.top()), egui::vec2(r.width(), px));
                        let b = &look.background;
                        bg.paint(&ui.painter().with_clip_rect(band), screen, crate::shader::Params { time: 0.0, blend: self.art_blend, intensity: 0.0, saturation: b.saturation, dim: a, dim_prev: a, scale: b.scale, contrast: 1.0, dither: b.dither, rotate: 0.0, alpha: 1.0 });
                        shell::vgradient(ui.painter(), band, Color32::TRANSPARENT, shell::base_color(self));
                    }
                    shell::sidebar(self, ui)
                });
            // Once it's all the way open, and Now Playing isn't over it: its edge drags.
            if collapse < 0.01 && !shell::is_rail(self) && (np == 0.0 || shell::sidebar_resizing(&ctx)) {
                shell::sidebar_resize_handle(self, &ctx, side.response.rect - side_frame.outer_margin);
            } else {
                shell::sidebar_resize_settle(self, &ctx);
            }
            let q = theme::anim_bool(&ctx, "queue-drawer", self.queue_open && !self.np_open, 0.25).min(1.0);
            if q > 0.01 && screen.width() < 1000.0 {
                // No room to give it without crushing the page: it floats over that instead,
                // no wider than its default, since it has no edge to drag narrower here.
                let w = shell::queue_w(self, (screen.width() - 40.0).min(shell::QUEUE_W.1));
                let r = egui::Rect::from_min_size(egui::pos2(screen.right() - w * q, screen.top()), egui::vec2(w, screen.height() - self.bar_height()));
                self.queue_float = Some(r);
                // Read before the drawer draws: a click closes its menus as they're drawn. The first
                // sees one the sidebar already closed that way, the second one yet to draw.
                let covered = ctx.any_popup_open() || egui::Popup::is_any_open(&ctx) || ctx.memory(|m| m.top_modal_layer()).is_some();
                egui::Area::new(queue_float_layer().id).order(egui::Order::Middle).constrain(false).fixed_pos(r.min).show(&ctx, |ui| {
                    ui.allocate_rect(r, egui::Sense::click_and_drag());
                    ui.painter().rect_filled(r, 0.0, theme::panel(0.94));
                    // Its top is still the window's top: the window moves by it, around the heading.
                    titlebar::drag_area(ui, egui::Rect::from_min_size(r.min, egui::vec2(r.width(), titlebar::HEIGHT)), "queue-float");
                    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(egui::vec2(14.0, 16.0))));
                    inner.set_clip_rect(r);
                    shell::queue_drawer(self, &mut inner);
                });
                // A click on the page closes it; the player bar, menus and dialogs don't.
                let clicked = ctx.input(|i| i.pointer.primary_clicked().then(|| i.pointer.interact_pos()).flatten());
                if !covered && clicked.is_some_and(|p| p.y < r.bottom() && ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background)) {
                    self.queue_open = false;
                }
            } else if q > 0.01 {
                // As wide as it was dragged, leaving the page room beside it.
                let room = screen.width() - side_w - shell::QUEUE_PAGE_MIN;
                let w = shell::queue_w(self, room);
                let panel = egui::Panel::right("queue").resizable(false)
                    .exact_size(w * q)
                    .frame(egui::Frame::new().fill(theme::panel(0.42)).inner_margin(egui::Margin::symmetric(14, 16)))
                    .show_separator_line(false)
                    .show(ui, |ui| shell::queue_drawer(self, ui));
                // Once it's all the way out: the left edge drags.
                if q >= 1.0 {
                    shell::queue_resize_handle(self, &ctx, panel.response.rect, room);
                }
                if beside_bar {
                    queue_foot = Some(panel.response.rect.with_min_y(screen.bottom() - self.bar_height()));
                }
            }
            // After Up next, so a full-height drawer reaches the window's bottom beside the
            // floating player bar instead of stopping above it (#1217).
            if beside_bar {
                let [x, y] = look.chrome.bar_margin;
                let r = egui::Panel::bottom("player").resizable(false)
                    .exact_size(self.bar_height())
                    .frame(egui::Frame::new().inner_margin(egui::Margin { left: x as i8, right: x as i8, top: 0, bottom: y as i8 }))
                    .show_separator_line(false)
                    .show(ui, |ui| ui.max_rect())
                    .inner;
                // Now playing covers the sidebar: as it opens, the bar goes where it is without one.
                let slot = r.with_min_x(r.left() - side.response.rect.width());
                floating_slot = Some(shell::floating_rect_beside(look, slot, r.left()).lerp_towards(&shell::floating_rect(look, slot), np));
                side_foot = Some(side.response.rect.with_min_y(screen.bottom() - self.bar_height()));
            }
            let sheet = app_style.sheet.map_or((Color32::TRANSPARENT, 0), |[a, r]| (theme::glass(a), r as u8));
            let _content = egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(sheet.0).corner_radius(egui::CornerRadius { nw: sheet.1, ne: 0, sw: 0, se: 0 }).inner_margin(egui::Margin { left: 28, right: 0, top: titlebar::top_margin(14, 42.0), bottom: 0 }))
                .show(ui, |ui| {
                    let glass = crate::shader::glass_ready() && !light;
                    let under_top = glass && app_style.glass.top_bar.is_some();
                    let under_bar = glass && app_style.glass.bar.is_some() && floating_slot.is_some();
                    // The page is one place in either arrangement, so where it's scrolled to (and
                    // the rest of what it remembers) stays when a theme switches between them.
                    let page_id = egui::Id::unique("main-page");
                    if !under_top && !under_bar {
                        self.page_insets = [0.0, 0.0];
                        let back = shell::top_bar(self, ui);
                        ui.add_space(6.0);
                        ui.scope_builder(egui::UiBuilder::new().scope_id(page_id), |ui| pages::page(self, ui, now));
                        return back;
                    }
                    // The page first, running under the glass, then what's over it.
                    let panel = ui.max_rect();
                    let row_h = app_style.search_look.height.max(42.0) + 6.0;
                    let top = if under_top { screen.top() } else { panel.top() + row_h };
                    let bottom = if under_bar { screen.bottom() } else { panel.bottom() };
                    let page_rect = egui::Rect::from_min_max(egui::pos2(panel.left(), top), egui::pos2(panel.right(), bottom));
                    self.page_insets = [if under_top { panel.top() + row_h - screen.top() } else { 0.0 }, if under_bar { self.bar_height() } else { 0.0 }];
                    let mut page_ui = ui.new_child(egui::UiBuilder::new().scope_id(page_id).max_rect(page_rect));
                    // Clipped at the panel's own left edge, not the page's: a cover's shadow
                    // spreads into the margin there, as it does without the glass.
                    page_ui.set_clip_rect(page_rect.with_min_x(ui.clip_rect().left()));
                    pages::page(self, &mut page_ui, now);
                    if under_top {
                        // Dragging the window still works over what's scrolled up there.
                        titlebar::drag_area_over_search(ui, egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), titlebar::HEIGHT)), "main-over");
                    }
                    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(panel));
                    row.set_clip_rect(egui::Rect::from_min_max(screen.min, panel.max));
                    shell::top_bar(self, &mut row)
                });
            #[cfg(target_os = "macos")]
            {
                let open_right = side.response.rect.left() + full_side - f32::from(side_frame.outer_margin.right);
                let r = titlebar::sidebar_button_rect(&ctx, open_right, _content.inner, collapse);
                shell::macos_sidebar_button(self, ui, r);
            }
        }
        if let Some(r) = floating_slot.map(|r| r.translate(tucked)) {
            let mut builder = egui::UiBuilder::new().max_rect(r);
            if let Some(layer) = over_np {
                builder = builder.layer_id(layer);
                bar_layer_state(&ctx, layer, shell::floating_rect(self.look(), r));
            }
            let mut bar = ui.new_child(builder);
            bar.set_clip_rect(screen);
            bar.multiply_opacity(self.np_controls);
            let pages = theme::set_mode(&ctx, bar_light);
            if bar_light != light {
                bar.style_mut().visuals = ctx.global_style().visuals.clone();
            }
            shell::floating_bar(self, &mut bar, r, now);
            theme::set_mode(&ctx, pages);
        }
        // Settings, over the pages; the player bar below it stays in reach. Now playing
        // opening over it closes it.
        if self.np_open {
            self.settings_open = false;
        }
        let under_bar = if self.fullscreen { 0.0 } else { self.bar_height() };
        pages::settings_sheet(self, &ctx, screen.with_max_y(screen.bottom() - under_bar));
        // A click on the sidebar closes it all the way down, beside the bar too.
        if let Some(r) = side_foot.filter(|_| self.settings_open) {
            let area = egui::Area::new(egui::Id::unique("settings-side-foot")).order(egui::Order::Middle).fixed_pos(r.min).constrain(false);
            ctx.move_to_top(area.layer());
            if area.show(&ctx, |ui| ui.allocate_rect(r, egui::Sense::click()).clicked()).inner {
                self.settings_open = false;
            }
        }
        // And a click on the drawer beside the bar closes Settings too.
        if let Some(r) = queue_foot.filter(|_| self.settings_open) {
            let area = egui::Area::new(egui::Id::unique("settings-queue-foot")).order(egui::Order::Middle).fixed_pos(r.min).constrain(false);
            ctx.move_to_top(area.layer());
            if area.show(&ctx, |ui| ui.allocate_rect(r, egui::Sense::click()).clicked()).inner {
                self.settings_open = false;
            }
        }
        if np > 0.001 {
            theme::set_mode(&ctx, false);
            nowplaying::overlay(self, &ctx, now);
        } else {
            nowplaying::note_beside_room(self, &ctx);
            self.glow = None;
            if self.cover_clip.is_some() || self.video.is_some() {
                // Now playing's closed, and its own cleanup only runs while it's drawn.
                self.drop_cover_clip(now);
                self.video = None;
                self.video_frame = None;
                self.restore_art();
            }
        }
        theme::set_mode(&ctx, bar_light);
        self.draw_dialog(&ctx);
        recap::overlays(self, &ctx);
        self.draw_move_downloads(&ctx, frame);
        palette::show(self, &ctx);
        hotkeys::capture_dialog(self, &ctx);
        notes::card(self, &ctx);
        notes::dialog(self, &ctx);
        shell::suggestions(self, &ctx);
        recognize::inline(self, &ctx);
        shell::toast(self, &ctx);

        // Full screen may have come or gone this frame, and the buttons go with it.
        titlebar::set_fullscreen(&ctx, self.fullscreen);
        titlebar::window_buttons(&ctx);
        titlebar::resize_edges(&ctx);
        // Back from the mini player.
        self.mini.fade_in(&ctx, now, shell::base_color(self));

        if dev_var("YTM_THEME_TOUR").is_some() {
            self.theme_tour(&ctx, now);
        } else {
            dev_screenshot(&ctx, now);
        }
        // Whether anything took the autoscroll's nudge, and its marker over everything.
        self.autoscroll.after_frame(&ctx);
        // Last, so it wins over whatever pointer a hover asked for.
        pointer_hide::after_frame(&ctx, self.fullscreen, self.dialog.is_some(), self.autoscroll.active(), now);
        // The pointer goes with Now playing's controls.
        if self.np_controls <= 0.02 && ctx.input(|i| i.pointer.hover_pos().is_some()) {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        // Next frame's root starts from the pages' mode.
        theme::set_mode(&ctx, light);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.zoom = ctx.zoom_factor();
        dev::dev_script(ctx, raw);
        if self.focus_mini_active
            && self.mini.clicks_activate()
            && raw.events.iter().any(|e| matches!(e, egui::Event::PointerButton { pressed: true, .. }))
        {
            self.focus_mini_interacted = true;
        }
        row_drag::note_pointer(ctx, &raw.events);
        pointer_hide::note_input(ctx, &raw.events);
        // Dev hook: YTM_LOG_WHEEL=1 logs the wheel events the window sends.
        if dev_var("YTM_LOG_WHEEL").is_some() {
            for e in raw.events.iter().filter(|e| matches!(e, egui::Event::MouseWheel { .. })) {
                log::info!("wheel t={:.3} {e:?}", raw.time.unwrap_or(0.0));
            }
        }
        // A two-finger swipe over the mini player owns the gesture before the playback controls.
        self.mini.swipe_input(ctx, raw);
        // Ahead of smooth scrolling: the wheel over a cover sets the volume, and over a seek
        // bar seeks, rather than scrolls. Not while autoscroll is on, which drops the wheel.
        let bars = std::mem::take(&mut self.seek_wheel.drawn);
        if !self.autoscroll.active() {
            self.volume_by_wheel(ctx, &mut raw.events, raw.time.unwrap_or(0.0), &bars);
            self.seek_by_wheel(ctx, &mut raw.events, raw.time.unwrap_or(0.0));
        }
        let viewport_h = raw.screen_rect.map_or(800.0, |r| r.height());
        self.wheel.smooth = self.smooth_scroll;
        if self.wheel.filter(&mut raw.events, raw.time.unwrap_or(0.0), raw.predicted_dt, viewport_h) {
            ctx.request_repaint();
        }
        // After the wheel's glide, whose moves it leaves alone; its own go straight to egui.
        self.autoscroll.smooth = self.smooth_scroll;
        if self.autoscroll.filter(&mut raw.events, raw.time, raw.predicted_dt) {
            ctx.request_repaint();
        }
        // A wheel turned meanwhile is dropped, and doesn't glide on once it's over.
        if self.autoscroll.active() {
            self.wheel.stop();
        }
        self.autoscroll.tell(ctx);
        frame_pace(raw, std::mem::take(&mut self.full_rate_frame), self.high_refresh);
    }

    /// egui's memory is ~200 KB of scroll offsets and text cursors, written every 30 s
    /// and parsed at every launch. Nothing needs it back but the zoom, saved in `save`.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    /// Hidden, the app saves by itself (`save_hidden`). eframe would also write a made-up
    /// window size (in the tray or minimized) that `save` puts back, rewriting the file
    /// every time with nothing changed. Closing still saves.
    fn auto_save_interval(&self) -> Duration {
        if self.window_hidden { Duration::MAX } else { AUTO_SAVE }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let stamp = self.phones_stamp();
        if stamp > 0 {
            storage.set_string(crate::aerilink::STAMP, stamp.to_string());
        }
        self.save_to(storage);
        self.last_saved = std::time::Instant::now();
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.settle_now();
        self.listening.quit();
        self.phones.quit(self.backend.data_dir());
        if let (Some(bg), Some(gl)) = (&self.bg, gl) {
            bg.destroy(gl);
            crate::shader::destroy_glass(gl);
        }
        // A downloaded update installs as the app closes (and relaunches it when the
        // user asked to restart).
        let update_ready = self.updater.as_ref().is_some_and(|u| matches!(u.state(), crate::update::State::Ready { .. }));
        if let Some(u) = &self.updater
            && (self.restart_for_update || self.auto_update || (self.restart_app && update_ready))
        {
            u.install(self.restart_for_update || self.restart_app);
        }
        if self.restart_app && !update_ready {
            relaunch();
        }
    }
}

/// How often what the app keeps is saved.
const AUTO_SAVE: Duration = Duration::from_secs(30);

impl App {
    /// Saves while the window is hidden. eframe saves only on frames it draws, none of
    /// which run then, so something changed meanwhile (from the tray, media keys, a remote)
    /// would wait for the window to come back. Saved here instead, a while after the
    /// frame that may have changed it: frames run hidden only when something happens.
    /// The file is written only when something in it changed.
    fn save_hidden(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.window_hidden {
            return;
        }
        let left = AUTO_SAVE.saturating_sub(self.last_saved.elapsed());
        if !left.is_zero() {
            ctx.request_repaint_after(left);
            return;
        }
        let Some(storage) = frame.storage_mut() else { return };
        eframe::App::save(self, storage);
        storage.flush();
        // Playing, the place in the song moves on with no frame to save it: come back
        // for it in a while. Paused, nothing changes until something wakes a frame.
        if self.playing() {
            ctx.request_repaint_after(AUTO_SAVE);
        }
    }

    /// Everything the app keeps between runs, written to `storage`.
    fn save_to(&mut self, storage: &mut dyn eframe::Storage) {
        // Where eframe reads it back from, before it sizes the window: the saved size is
        // in points at this zoom. Everything else in egui's memory starts fresh.
        storage.set_string("egui", format!("(options:(zoom_factor:{:?}))", self.zoom));
        if std::env::var_os("YTM_MUTE").is_none() {
            storage.set_string("volume", self.audio.own_volume().to_string());
        }
        let repeat = match self.queue.repeat {
            Repeat::Off => "off",
            Repeat::All => "all",
            Repeat::One => "one",
        };
        storage.set_string("repeat", repeat.into());
        let b = |v: bool| if v { "1" } else { "0" }.to_owned();
        storage.set_string("autoplay", b(self.autoplay));
        storage.set_string("double_click_to_play", b(self.double_click_to_play));
        storage.set_string("queue_up_next", b(self.queue_up_next));
        storage.set_string("keep_queued_on_play", b(self.keep_queued_on_play));
        storage.set_string("hide_disconnected_outputs", b(self.hide_disconnected_outputs));
        storage.set_string("smart_shuffle", b(self.smart_shuffle));
        storage.set_string("shuffle_mode", self.shuffle_mode.key().to_owned());
        storage.set_string("smart_shuffle_enabled", b(self.smart_shuffle_enabled));
        storage.set_string("smart_shuffle_every", self.smart_shuffle_every.to_string());
        storage.set_string("shuffle_unplayed_albums", b(self.shuffle_unplayed_albums));
        storage.set_string("jam_name", self.jam.name.clone());
        let cache = self.logged_in.then(|| AccountCache {
            name: self.account_name.clone(),
            avatar: self.account_avatar.clone(),
            playlists: self.library.as_ref().map(|l| l.playlists.clone()).or_else(|| self.sidebar_cache.clone()).unwrap_or_default(),
        });
        storage.set_string("account_cache", cache.and_then(|c| serde_json::to_string(&c).ok()).unwrap_or_default());
        storage.set_string("recent_searches", serde_json::to_string(&self.recent_searches).unwrap_or_default());
        storage.set_string("normalize", self.normalize.key().to_owned());
        storage.set_string("log_volume", b(self.log_volume));
        storage.set_string("volume_step", self.volume_step.to_string());
        storage.set_string("pause_fade", b(self.pause_fade));
        storage.set_string("skip_silence", b(self.skip_silence));
        storage.set_string("pick_up_queue", b(self.pick_up_queue));
        storage.set_string("resume_on_open", b(self.resume_on_open));
        storage.set_string("keep_screen_on", b(self.keep_screen_on));
        storage.set_string("high_quality", b(self.high_quality));
        storage.set_string("backup_stream", b(self.backup_stream));
        storage.set_string("music_premium", b(self.music_premium));
        storage.set_string("audio_cache", b(self.audio_cache));
        storage.set_string("listening_history", b(self.listening_on));
        storage.set_string("audio_cache_gb", self.audio_cache_gb.to_string());
        storage.set_string("local_network", b(self.local_network));
        storage.set_string("play_songs", b(self.play_songs));
        storage.set_string("show_video", b(self.show_video));
        storage.set_string("video_quality", self.video_quality.to_string());
        storage.set_string("video_fill", b(self.video_fill));
        storage.set_string("ambient_light", b(self.ambient_light));
        storage.set_string("animated_covers", b(self.animated_covers));
        storage.set_string("hide_search_videos", b(self.hide_search_videos));
        storage.set_string("home_videos", b(self.home_videos));
        storage.set_string("home_video_widescreen", b(self.home_video_widescreen));
        storage.set_string("hide_explicit", b(self.hide_explicit));
        storage.set_string("playlist_suggestions", b(self.playlist_suggestions));
        self.rating_settings.save(storage);
        storage.set_string("list_sorts", serde_json::to_string(&self.find.sorts).unwrap_or_default());
        storage.set_string("pinned_playlists", serde_json::to_string(&self.pinned).unwrap_or_default());
        storage.set_string("hidden_playlists", serde_json::to_string(&self.hidden).unwrap_or_default());
        storage.set_string("last_add_playlist", self.last_add_playlist.id().unwrap_or_default().to_owned());
        storage.set_string("podcasts", b(self.show_podcasts));
        storage.set_string("comments", b(self.show_comments));
        storage.set_string("restricted_mode", b(self.restricted_mode));
        storage.set_string("content_language", self.locale.hl.to_owned());
        storage.set_string("content_country", self.locale.gl.to_owned());
        storage.set_string("download_dir", crate::downloads::saved_folder());
        storage.set_string("download_default", crate::downloads::default_name().to_owned());
        storage.set_string(move_downloads::ASKED_KEY, b(self.move_downloads.answered()));
        storage.set_string("download_folder_per_list", b(crate::downloads::per_list()));
        storage.set_string("download_folder_per_artist", b(crate::downloads::per_artist()));
        storage.set_string("download_lyrics", crate::downloads::file_lyrics().key().to_owned());
        storage.set_string("download_format", crate::downloads::format().key().to_owned());
        storage.set_string("download_opus_only", b(crate::downloads::opus_only()));
        storage.set_string("download_opus_as_ogg", b(crate::downloads::opus_as_ogg()));
        storage.set_string("sources_downloads", b(crate::sources::downloads()));
        storage.set_string("output_device", self.destination.key());
        storage.set_string("output_device_name", self.destination_name.clone());
        let (pa, pa_name) = self.pinned_a.clone().unzip();
        storage.set_string("pinned_a", pa.map(|d| d.key()).unwrap_or_default());
        storage.set_string("pinned_a_name", pa_name.unwrap_or_default());
        let (pb, pb_name) = self.pinned_b.clone().unzip();
        storage.set_string("pinned_b", pb.map(|d| d.key()).unwrap_or_default());
        storage.set_string("pinned_b_name", pb_name.unwrap_or_default());
        storage.set_string("language", self.language.clone().unwrap_or_default());
        storage.set_string("auto_update", b(self.auto_update));
        storage.set_string("update_channel", if self.update_nightly { "nightly" } else { "stable" }.to_owned());
        // eframe has just saved the window's geometry. Minimized or in the tray that's
        // 0×0 at -32000, which would reopen as a speck: keep the last real one instead.
        // Covered by other windows, it's where it is.
        if self.window_hidden && !self.occluded {
            if let Some(w) = &self.good_window {
                storage.set_string("window", w.clone());
            }
        } else {
            if let Some(area) = crate::fullscreen::work_area() {
                keep_maximized_on(storage, area);
            }
            self.good_window = storage.get_string("window");
        }
        // In the mini player, the full window's place is the one to reopen at.
        self.mini.save(storage);
        if let Some(w) = self.mini.full_window() {
            storage.set_string("window", w.clone());
            self.good_window = Some(w);
        }
        storage.set_string("close_to_tray", b(self.close_to_tray));
        storage.set_string("auto_mini_on_focus_loss", b(self.auto_mini_on_focus_loss));
        storage.set_string("autostart", self.autostart.key().to_owned());
        storage.set_string("tray_click_plays", b(self.tray_click_plays));
        storage.set_string("window_on_top", b(self.window_on_top));
        storage.set_string("mini_x11", b(self.mini_x11));
        storage.set_string("song_notifications", b(self.song_notifications));
        storage.set_string("media_controls", b(self.media_controls));
        let start = START_PAGES.iter().find(|(.., p)| *p == self.start_page).map_or("home", |(k, ..)| k);
        storage.set_string("start_page", start.to_owned());
        storage.set_string("sidebar_collapsed", b(self.sidebar_collapsed));
        storage.set_string("youtube_links", b(self.youtube_links));
        storage.set_string("hidden_home_sections", serde_json::to_string(&self.hidden_home).unwrap_or_default());
        let [songs, titles, artists] = self.hiding.saved();
        storage.set_string("hidden_tracks", songs);
        storage.set_string("hidden_song_titles", titles);
        storage.set_string("hidden_artists", artists);
        // Pretend versions (dev hook) mustn't decide the real "what's new".
        if std::env::var_os("YTM_UPDATE_AS").is_none() {
            storage.set_string("last_version", crate::update::current_version());
        }
        if let Some(v) = &self.update_seen {
            storage.set_string("update_seen", v.clone());
        }
        storage.set_string("theme_updates_seen", self.themes.updates.seen_text());
        if let Some(at) = self.themes.new_seen {
            storage.set_string("new_themes_seen", at.to_string());
        }
        storage.set_string("discord_enabled", b(self.discord_enabled));
        storage.set_string("discord", serde_json::to_string(&self.discord_prefs).unwrap_or_default());
        storage.set_string("remote_enabled", b(self.remote_enabled));
        storage.set_string("remote_playlists_enabled", b(self.remote_playlists_enabled));
        storage.set_string("link_enabled", b(self.link_enabled));
        storage.set_string("default_theme", b(false));
        if dev_var("YTM_APPEARANCE").is_none() {
            storage.set_string("appearance", self.appearance.key().to_owned());
            storage.set_string("custom_accent", self.accent_source.key());
        }
        if std::env::var_os("YTM_THEME").is_none() {
            storage.set_string("theme", self.theme_id.clone());
        }
        if dev_var("YTM_FONT").is_none() {
            storage.set_string("font", theme::font_choice());
        }
        storage.set_string("lyric_font", theme::lyric_font_choice());
        storage.set_string("accent_controls", b(self.accent_controls));
        storage.set_string("anim_bg", b(self.anim_bg));
        // The drawer comes back the way the app was left, like its width does.
        storage.set_string("queue_open", b(self.queue_open));
        storage.set_string("queue_width", format!("{:.0}", self.queue_w));
        storage.set_string("bg_speed", format!("{:.2}", self.bg_speed));
        storage.set_string("bg_brightness", format!("{:.2}", self.bg_brightness));
        storage.set_string("anim_speed", shell::save_anim_speed(self.anim_speed));
        storage.set_string("flat_bg", b(self.flat_bg));
        if let Some(c) = self.flat_color {
            storage.set_string("flat_color", format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()));
        }
        storage.set_string("glass_on", b(self.glass_on));
        storage.set_string("classic_titlebar", b(self.classic_titlebar));
        storage.set_string("np_queue_beside", b(self.np_queue_beside));
        storage.set_string("np_playlist", b(self.np_playlist));
        storage.set_string("lyrics_hide_bar", b(self.lyrics_hide_bar));
        storage.set_string("np_look", self.np_look.key().to_owned());
        storage.set_string("np_rest", b(self.np_rest));
        storage.set_string("lyrics_hide_title", b(self.lyrics_hide_title));
        storage.set_string("reactive_bg", b(self.reactive_bg));
        storage.set_string("visualizer", b(self.visualizer));
        storage.set_string("dim_bright", b(self.dim_bright));
        storage.set_string("high_refresh", b(self.high_refresh));
        storage.set_string("smooth_scroll", b(self.smooth_scroll));
        storage.set_string("always_show_scrollbars", b(self.always_show_scrollbars));
        storage.set_string("compact_collection_actions", b(self.compact_collection_actions));
        storage.set_string("rubber_band", b(self.rubber_band));
        storage.set_string("seek_knob_always", b(self.seek_knob_always));
        storage.set_string("waveform_seek_bar", b(self.waveform_seek_bar));
        storage.set_string("quality_badge", b(self.quality_badge));
        storage.set_string("centered_search_bar", b(self.centered_search_bar));
        storage.set_string("artist_column", b(self.artist_column));
        storage.set_string("playlist_track_numbers", b(self.playlist_track_numbers));
        storage.set_string("hide_covers", b(self.hide_covers));
        storage.set_string("time_left", b(self.time_left));
        storage.set_string("sponsorblock", b(self.sponsorblock));
        storage.set_string("download_liked", b(self.download_liked));
        storage.set_string("keep_downloaded_playlists", b(self.keep_downloaded_playlists));
        storage.set_string("kept_cleanup", b(crate::downloads::cleanup()));
        storage.set_string("kept_downloaded", serde_json::to_string(&self.kept_downloaded).unwrap_or_default());
        storage.set_string("gapless", b(self.gapless));
        storage.set_string("crossfade", b(self.crossfade));
        storage.set_string("crossfade_secs", self.crossfade_secs.to_string());
        storage.set_string("crossfade_style", self.crossfade_style.key().to_owned());
        storage.set_string("crossfade_skips", b(self.crossfade_skips));
        // Not a remembered song's, when one is playing.
        let usual = self.usual_sound();
        storage.set_string("eq", b(usual.eq.on));
        storage.set_string("eq_gains", usual.eq.gains.map(|g| g.to_string()).join(","));
        storage.set_string("eq_no_clip", b(self.eq_no_clip));
        storage.set_string("crossfeed", self.stereo.crossfeed.key().to_owned());
        storage.set_string("mono", b(self.stereo.mono));
        storage.set_string("balance", self.stereo.balance.to_string());
        storage.set_string("tempo", b(self.tempo_on));
        storage.set_string("podcast_speed", self.podcast_speed().to_string());
        storage.set_string("keep_pitch", b(usual.tempo.keep_pitch));
        storage.set_string("reverb_room", usual.tempo.room.key().to_owned());
        storage.set_string("sing_level", self.sing_level.to_string());
        storage.set_string("sing_on", b(crate::sing::on()));
        storage.set_string("sing_model", crate::sing::current_model().id.to_owned());
        storage.set_string("show_roman", b(self.show_roman));
        storage.set_string("roman_only", b(self.roman_only));
        storage.set_string("show_trans", b(self.show_trans));
        storage.set_string("quick_lyric_scroll", b(self.quick_lyric_scroll));
        storage.set_string("lyrics_full_rate", b(self.lyrics_full_rate));
        // Background test runs mustn't change the listener's sources or per-song picks.
        if std::env::var_os("YTM_BACKGROUND").is_none() || std::env::var_os("YTM_SAVE_SESSION").is_some() {
            self.lyric_prefs.save(storage);
        }
        // Lyrics turned off with Up next beside them leave Up next: they stay off too.
        storage.set_string("np_art", b(self.np_tab == NpTab::Art || (self.np_queue_beside && self.np_tab == NpTab::UpNext)));
        // Background test runs leave the user's real "last song" alone unless asked, and
        // where long tracks were left.
        let test_run = std::env::var_os("YTM_BACKGROUND").is_some() && std::env::var_os("YTM_SAVE_SESSION").is_none();
        if let Some(s) = self.session_json().filter(|_| !test_run) {
            storage.set_string(SESSION_KEY, s);
        }
        if !test_run {
            self.song_sound.save();
            self.note_where_left();
            storage.set_string("resume_points", serde_json::to_string(&self.resume).unwrap_or_default());
            storage.set_string("playlist_left_at", serde_json::to_string(&self.left_lists).unwrap_or_default());
        }
        for (k, v) in self.imported.iter().flatten() {
            storage.set_string(k, v.clone());
        }
    }
}

const SESSION_KEY: &str = "session";

/// The heights offered for music videos. Decoding is on the CPU: 720p is easy, 1080p takes
/// about three times as much.
const VIDEO_QUALITIES: [u32; 4] = [1080, 720, 480, 360];

/// The pointer moving wakes a frame per event, up to the monitor's rate, and each of those
/// asks for more: frames wait for 60 fps unless the listener is doing something that wants
/// every frame (clicking, typing, scrolling, moving or resizing the window), or the lyrics
/// run at the screen's rate, or "High refresh rate" is on.
fn frame_pace(raw: &egui::RawInput, full_rate: bool, high_refresh: bool) {
    use egui::Event as E;
    struct State {
        last: Option<std::time::Instant>,
        geometry: Option<(Option<egui::Rect>, Option<egui::Rect>)>,
    }
    static STATE: std::sync::Mutex<State> = std::sync::Mutex::new(State { last: None, geometry: None });
    let mut state = STATE.lock().unwrap();
    let geometry = (raw.screen_rect, raw.viewport().outer_rect);
    let geometry_changed = state.geometry.replace(geometry).is_some_and(|g| g != geometry);
    let acting = full_rate
        || geometry_changed
        || mini::moving()
        || raw.events.iter().any(|e| matches!(e, E::PointerButton { .. } | E::MouseWheel { .. } | E::Key { .. } | E::Text(_) | E::Ime(_) | E::Zoom(_) | E::Touch { .. }));
    if let Some(wait) = state.last.and_then(|l| pace::hold(high_refresh, acting, l.elapsed())) {
        std::thread::sleep(wait);
    }
    state.last = Some(std::time::Instant::now());
}

/// Start this exe again once this process has saved and exited.
fn relaunch() {
    let Ok(exe) = std::env::current_exe() else { return };
    log::info!("restarting");
    crate::update::start_after_exit(&exe);
}

/// The last unfiltered Home feed, shown at launch until the new one arrives.
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct HomeCache {
    pub logged_in: bool,
    /// The Song info language and country it came in (older caches: English, US).
    #[serde(default = "english")]
    pub hl: String,
    #[serde(default = "us")]
    pub gl: String,
    #[serde(default)]
    pub videos: bool,
    pub chips: Vec<crate::model::Chip>,
    pub shelves: Vec<crate::model::Shelf>,
}

fn english() -> String {
    crate::locale::ENGLISH.hl.to_owned()
}

fn us() -> String {
    crate::locale::ENGLISH.gl.to_owned()
}

impl HomeCache {
    fn load(dir: &std::path::Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(dir.join(HOME_CACHE)).ok()?).ok()
    }

    /// Writes it (`None` removes it) off the UI thread. A write started later always wins,
    /// and a half-written file is never left behind.
    pub(super) fn store(dir: &std::path::Path, cache: Option<Self>) {
        let dir = dir.to_owned();
        Self::in_turn(move || Self::write(&dir, cache));
    }

    /// Takes an item marked Not interested out of the saved Home, whichever Home is shown:
    /// a mood's isn't the one saved. One left with no shelves is removed.
    pub(super) fn take_out(dir: &std::path::Path, target: &Target) {
        let (dir, gone) = (dir.to_owned(), HashSet::from([crate::ytm::target_key(target)]));
        Self::in_turn(move || {
            if let Some(mut cache) = Self::load(&dir) {
                playback::strip_not_interested(&mut cache.shelves, &gone);
                Self::write(&dir, Some(cache).filter(|c| !c.shelves.is_empty()));
            }
        });
    }

    /// Runs `work` on a thread of its own once the one started before it is done, so what
    /// changes the saved Home sees the last write.
    fn in_turn(work: impl FnOnce() + Send + 'static) {
        static LAST: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let before = last.take();
        *last = Some(std::thread::spawn(move || {
            if let Some(before) = before {
                let _ = before.join();
            }
            work();
        }));
    }

    fn write(dir: &std::path::Path, cache: Option<Self>) {
        let path = dir.join(HOME_CACHE);
        match cache.and_then(|c| serde_json::to_vec(&c).ok()) {
            Some(json) => {
                let tmp = path.with_extension("json.tmp");
                let _ = std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, &path));
            }
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

#[cfg(test)]
mod home_cache_tests {
    use super::HomeCache;
    use crate::model::{Card, Chip, Shelf, ShelfKind, Target};

    /// The saved Home once every change asked for so far is made.
    fn saved(dir: &std::path::Path) -> Option<HomeCache> {
        let (done, wait) = std::sync::mpsc::channel();
        HomeCache::in_turn(move || done.send(()).unwrap());
        wait.recv().unwrap();
        HomeCache::load(dir)
    }

    /// The saved Home changes by itself, so a mood's feed on show is neither needed nor saved.
    #[test]
    fn not_interested_goes_from_the_saved_home() {
        let dir = std::env::temp_dir().join(format!("ytm-home-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let playlist = |id: &str| Target::Playlist(id.into());
        let shelf = |title: &str, ids: &[&str]| {
            let cards = ids.iter().map(|id| Card { title: (*id).into(), subtitle: String::new(), thumbs: vec![], target: playlist(id), round: false, links: vec![], album: None }).collect();
            Shelf { title: title.into(), strapline: None, strap_thumb: None, own: false, speed_dial: false, more: None, not_interested: Default::default(), kind: ShelfKind::Cards(cards) }
        };
        let chips = vec![Chip { title: "Relax".into(), params: Some("p".into()), selected: false }];
        let home = HomeCache { logged_in: true, hl: "ja".into(), gl: "JP".into(), videos: true, chips: chips.clone(), shelves: vec![shelf("Mixes", &["a", "b"]), shelf("Only a", &["a"])] };
        // Asked for right after a write: it's that write's Home it changes.
        HomeCache::store(&dir, Some(home));
        HomeCache::take_out(&dir, &playlist("a"));
        let c = saved(&dir).unwrap();
        assert_eq!(c.shelves, [shelf("Mixes", &["b"])]);
        // Still the feed it was, in the language and with the settings it came in.
        assert_eq!((c.logged_in, c.hl.as_str(), c.gl.as_str(), c.videos, c.chips), (true, "ja", "JP", true, chips));

        HomeCache::take_out(&dir, &playlist("b"));
        assert!(saved(&dir).is_none());
        assert!(!dir.join(super::HOME_CACHE).exists(), "an empty Home stayed");
        // Nothing saved (signed out meanwhile): nothing comes back.
        HomeCache::take_out(&dir, &playlist("b"));
        assert!(saved(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

const HOME_CACHE: &str = "home.json";

/// What the sidebar and the account button show, kept for the next launch.
#[derive(serde::Serialize, serde::Deserialize)]
struct AccountCache {
    name: Option<String>,
    avatar: Option<String>,
    playlists: Vec<Card>,
}

/// What's saved between launches so the player picks up where it left off.
#[derive(serde::Serialize, serde::Deserialize)]
struct Session {
    queue: Vec<Track>,
    index: usize,
    position_ms: u64,
    duration_ms: u64,
    #[serde(default)]
    listened_at: u64,
    /// The song version that was playing for the current music video (or the music video
    /// for the current song): the position is its.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    playing_as: Option<Track>,
    /// Shuffled: the order to go back to, so shuffle is still on after a restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unshuffled: Option<Vec<String>>,
    /// Shuffled: the songs Smart shuffle mixed in, which shuffle going off takes out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    mixed: Vec<String>,
    /// Songs the user explicitly queued (`Entry::queued`), kept across restarts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    queued: Vec<String>,
    /// Places in `queue` of the songs a radio added (`Entry::radio`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    radio: Vec<usize>,
    /// Songs that joined after the queue started (autoplay's, or added).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    joined: Vec<String>,
    /// Started from a hidden artist's own page or album (`Queue::hidden_asked`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    hidden_asked: bool,
    /// The list the queue was started from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    list: Option<queue::QueueList>,
    /// Title of that list, so "Playing from" still has a name before it's opened again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_title: Option<String>,
}

/// When the sleep timer pauses: at a moment (the audio thread pauses then, see
/// `AudioCmd::SleepAt`), or once the song playing ends, holding the next one at its start.
#[derive(Clone, Copy, PartialEq)]
enum Sleep {
    At(std::time::Instant),
    SongEnd,
}

/// The song version playing in place of the music video `listed`, in play `generation`;
/// or the music video playing in place of the song `listed`, picked on its switch.
struct PlayingAs {
    generation: u64,
    listed: String,
    song: Track,
}

/// The Song/Video switch's choice for the play of `listed`: the music video, or its song
/// version. Kept apart from the "Show music videos" setting, which is the default for a
/// new play.
struct VideoChoice {
    listed: String,
    video: bool,
}

/// The next track staged into the audio engine for gapless handoff behind `after`.
struct StagedNext {
    after: u64,
    generation: u64,
    repeat_one: bool,
    want_song: bool,
    /// Staged as its music video (`song`), for a remembered Video pick.
    want_video: bool,
    track: Track,
    song: Option<Track>,
    /// Its own, kept up to date until it plays (`sync_staged`).
    speed: Arc<crate::audio::tempo::Speed>,
}

/// A restored window size can exceed the monitor (e.g. saved after maximizing),
/// leaving the player bar partly off-screen. Once at startup, maximize instead.
fn fit_window_to_monitor(ctx: &egui::Context) {
    let done = egui::Id::unique("fit-window-checked");
    if ctx.data(|d| d.get_temp::<bool>(done).unwrap_or(false)) {
        return;
    }
    if std::env::var_os("YTM_BACKGROUND").is_some() {
        // eframe re-applies the saved (often maximized) window state regardless of the
        // builder, so push the test window off-screen here, before it's ever shown.
        ctx.data_mut(|d| d.insert_temp(done, true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(-4000.0, 0.0)));
        // YTM_SIZE=WxH tests other window sizes (e.g. the narrow layout).
        let size = std::env::var("YTM_SIZE").ok().and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some(egui::vec2(w.parse().ok()?, h.parse().ok()?))
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size.unwrap_or(egui::vec2(1920.0, 1057.0))));
        return;
    }
    let (outer, monitor, maximized) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size, i.viewport().maximized));
    let (Some(outer), Some(monitor)) = (outer, monitor) else { return };
    ctx.data_mut(|d| d.insert_temp(done, true));
    // A saved size below the minimum (closed while minimized saves a tiny one, which
    // eframe restores as-is) would open a window too small to see: start over centred.
    let min = egui::Vec2::from(crate::MIN_SIZE);
    if maximized != Some(true) && (outer.width() < min.x || outer.height() < min.y) {
        // On its own monitor, which on a second one doesn't start at the desktop's (0, 0).
        // Only Windows says where that is; elsewhere the monitor's size from there.
        let ppp = ctx.pixels_per_point();
        let area = crate::fullscreen::work_area()
            .map_or(egui::Rect::from_min_size(egui::Pos2::ZERO, monitor), |r| egui::Rect::from_min_max(r.min / ppp, r.max / ppp));
        let Some(size) = reset_size(area, min) else {
            // Even the minimum doesn't fit this monitor (a small one, zoomed in): grown, it
            // would reach onto the next one. Still tiny and on it, it's maximized there.
            log::info!("window {outer:?} is below the minimum size, which doesn't fit {area:?}; maximizing");
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            return;
        };
        log::info!("window {outer:?} is below the minimum size; resetting to {size:?} in {area:?}");
        // Moved first: grown where it was, it could reach onto the next monitor and take
        // that one's scale before the move (in points) is converted.
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(centered_in(area, size)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        return;
    }
    if maximized != Some(true) && too_big(outer.size(), monitor) {
        log::info!("window {outer:?} exceeds monitor {monitor:?}; maximizing");
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
    }
}

/// The size a too-small window starts over at on a monitor's work `area`, or `None` when
/// even the `min`imum doesn't fit there.
fn reset_size(area: egui::Rect, min: egui::Vec2) -> Option<egui::Vec2> {
    let size = egui::Vec2::from(crate::DEFAULT_SIZE).min(area.size() * 0.9).max(min);
    (size.x <= area.width() && size.y <= area.height()).then_some(size)
}

/// The corner of a window of `size` in the middle of `area` (a monitor's, placed on the
/// whole desktop), kept inside it from the top left.
fn centered_in(area: egui::Rect, size: egui::Vec2) -> egui::Pos2 {
    (area.center() - size / 2.0).max(area.min)
}

/// eframe's saved window geometry ("window"), to move its normal place.
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedWindow {
    normal_geometry: SavedGeometry,
    fullscreen: bool,
    maximized: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedGeometry {
    outer_position_pixels: Option<egui::Pos2>,
    scale_factor: f32,
    inner_size_points: egui::Vec2,
}

impl SavedWindow {
    /// Its normal place in physical pixels. None in full screen, which is on a monitor
    /// of its own.
    fn place(&self, zoom: f32) -> Option<egui::Rect> {
        let g = &self.normal_geometry;
        let pos = g.outer_position_pixels.filter(|_| !self.fullscreen)?;
        Some(egui::Rect::from_min_size(pos, g.inner_size_points * g.scale_factor * zoom))
    }
}

/// Before the first frame: a window eframe opened on another monitor than its saved place is
/// on goes back there. eframe counts the saved size at each monitor's own scale when it looks
/// for the one the window was on, so a TV at 300% beside it can win (#1580). Nothing where
/// that monitor is gone, or where the app can't ask (not Windows).
pub fn open_on_own_monitor(storage: Option<&dyn eframe::Storage>, zoom: f32) {
    let Some(w) = storage.and_then(|s| eframe::get_value::<SavedWindow>(s, "window")) else { return };
    let Some(place) = w.place(zoom) else { return };
    let (Some(area), Some(here)) = (crate::fullscreen::work_area_at(place), crate::fullscreen::work_area()) else { return };
    if area != here {
        log::info!("window opened on {here:?}, but its place {place:?} is on {area:?}; moving it there");
        crate::fullscreen::move_to_monitor(area, place, w.normal_geometry.inner_size_points * zoom, w.maximized);
    }
}

/// eframe notes a window's normal place only when it saves, and keeps that one while the
/// window is maximized. One maximized on another monitor before a save noted it there
/// (dragged onto that monitor's top edge, or moved with Win+Shift+arrow) was saved with
/// its place on the monitor it left, so it reopened maximized on that one (#702). Its
/// normal place goes to the middle of the work `area` (pixels) it's maximized on instead.
fn keep_maximized_on(storage: &mut dyn eframe::Storage, area: egui::Rect) {
    let Some(mut w) = eframe::get_value::<SavedWindow>(storage, "window") else { return };
    let g = &mut w.normal_geometry;
    let Some(pos) = g.outer_position_pixels else { return };
    let size = g.inner_size_points * g.scale_factor;
    if w.maximized && !area.contains(egui::Rect::from_min_size(pos, size).center()) {
        g.outer_position_pixels = Some(centered_in(area, size).round());
        eframe::set_value(storage, "window", &w);
    }
}

/// Whether a window of `size` can't fit on a monitor of `monitor` size. Sizes only: the
/// window's position is on the whole desktop, so a window on a monitor other than the
/// one at its origin (0, 0) isn't off-screen. (eframe pulls a saved one back onto a
/// monitor on Windows and drops an off-screen one on a Mac; on X11 that's the window manager's.)
fn too_big(size: egui::Vec2, monitor: egui::Vec2) -> bool {
    // A little slack for the invisible resize borders Windows adds around the frame.
    size.x > monitor.x + 24.0 || size.y > monitor.y + 24.0
}

/// The art the background fades out from, as the covers in it: one, or after skips in the
/// middle of fades, a mix of several, each with its share and brightness. The background
/// hands its pictures over the same way ([`crate::shader::Background::set_art`]).
#[derive(Clone, Debug, Default)]
struct FadingArt {
    parts: Vec<(f32, f32)>,
}

impl FadingArt {
    /// Covers mixed in at most: beyond, the two with the least share (long faded,
    /// nearly) become one.
    const MAX_PARTS: usize = 6;

    /// New art comes in with the fade from this to `cur` (its brightness) at `blend`: what
    /// fades out now is what shows, their mix.
    fn hand_over(&mut self, cur: f32, blend: f32) {
        let t = blend.clamp(0.0, 1.0);
        for part in &mut self.parts {
            part.0 *= 1.0 - t;
        }
        self.parts.push((t, cur));
        self.parts.retain(|&(share, _)| share > 1e-4);
        while self.parts.len() > Self::MAX_PARTS {
            self.parts.sort_by(|a, b| b.0.total_cmp(&a.0));
            let (a, b) = (self.parts.pop().unwrap_or_default(), self.parts.pop().unwrap_or_default());
            let share = a.0 + b.0;
            self.parts.push((share, (a.0 * a.1 + b.0 * b.1) / share));
        }
    }

    /// How dark to draw it when a cover of brightness `b` is drawn at `dim_for(b)`: each
    /// cover's own dimming, in its share. The background mixes the pictures in the light
    /// each gave (see `Shown::hand_over` in the shader), so drawn at this every spot shows
    /// as it did. A single brightness for the mix would dim it for their average, and a
    /// bright cover going dark, skipped halfway, would brighten at once.
    fn dim(&self, dim_for: impl Fn(f32) -> f32) -> f32 {
        let share: f32 = self.parts.iter().map(|&(s, _)| s).sum();
        if share > 1e-4 { self.parts.iter().map(|&(s, b)| s * dim_for(b)).sum::<f32>() / share } else { dim_for(0.0) }
    }
}

#[cfg(test)]
mod art_handover_tests {
    use super::FadingArt;

    /// A readable-style dimming: a bright cover dimmed much more than a dark one.
    fn dim_for(b: f32) -> f32 {
        crate::art::readable_dim(b)
    }

    /// A finished fade hands over the current art; a fade not yet begun, the previous one.
    #[test]
    fn hands_over_what_shows() {
        let mut f = FadingArt::default();
        f.hand_over(0.9, 1.0);
        assert!((f.dim(dim_for) - dim_for(0.9)).abs() < 1e-6);
        f.hand_over(0.1, 0.0);
        assert!((f.dim(dim_for) - dim_for(0.9)).abs() < 1e-6);
    }

    /// Bright going dark, skipped halfway: the mix fading out next is dimmed as the two
    /// were, each in its share; one averaged brightness would dim it over a tenth off.
    #[test]
    fn skip_mid_fade_keeps_each_dim() {
        let (bright, dark, t) = (0.9, 0.1, 0.5);
        let mut f = FadingArt::default();
        f.hand_over(bright, 1.0);
        let on_screen = (1.0 - t) * f.dim(dim_for) + t * dim_for(dark);
        f.hand_over(dark, t);
        assert!((f.dim(dim_for) - on_screen).abs() < 1e-6);
        let averaged = dim_for((1.0 - t) * bright + t * dark);
        assert!((averaged - on_screen).abs() > 0.1 * on_screen, "{averaged} vs {on_screen}");
    }

    /// Skips in quick succession: each hand-over keeps the dimming of the one before (to
    /// within a hair once the faintest covers have to be merged), and the mix stays small.
    #[test]
    fn rapid_skips_stay_continuous() {
        let mut f = FadingArt::default();
        f.hand_over(0.9, 1.0);
        for (i, cur) in [0.1, 0.8, 0.05, 0.7, 0.3, 0.95].into_iter().enumerate() {
            let t = 0.2 + 0.1 * i as f32;
            let on_screen = (1.0 - t) * f.dim(dim_for) + t * dim_for(cur);
            f.hand_over(cur, t);
            let tolerance = if i + 2 > FadingArt::MAX_PARTS { 0.01 * on_screen } else { 1e-5 };
            assert!((f.dim(dim_for) - on_screen).abs() < tolerance, "skip {i}");
            assert!(f.parts.len() <= FadingArt::MAX_PARTS);
            let share: f32 = f.parts.iter().map(|&(s, _)| s).sum();
            assert!((share - 1.0).abs() < 1e-4);
        }
    }
}

/// Whether this is the installed or the portable app, or the .deb, the .rpm, the Arch
/// package or a Flatpak (which only say a new version is out): updates only apply there.
/// It can't change while running, and the check touches the disk, so it runs once.
fn updatable() -> bool {
    static UPDATABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *UPDATABLE.get_or_init(|| crate::update::installed() || crate::update::portable_dir().is_some() || crate::update::packaged())
}

pub fn fmt_time(secs: u32) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// The time still to go ("-0:51"), with `left` and a length to count down from. Whole
/// seconds of both, so the time so far and the time left add up to the length; never
/// past it.
fn fmt_left(pos: f32, total: f32, left: bool) -> Option<String> {
    // At the end it's none, though the length was rounded up past it.
    (left && total > 0.0).then(|| format!("-{}", fmt_time(if pos >= total { 0 } else { whole_length(total).saturating_sub(pos as u32) })))
}

/// A stream's length in whole seconds, rounded as the song's listed length is: cut short,
/// 369.6 s read 6:09 beside the 6:10 in its row.
fn whole_length(total: f32) -> u32 {
    total.round() as u32
}

/// The right end of a time split along a seek bar: the song's length, or with `left` the
/// time still to go ("0:36 ... -0:51").
pub fn fmt_end(pos: f32, total: f32, left: bool) -> String {
    fmt_left(pos, total, left).unwrap_or_else(|| fmt_time(whole_length(total)))
}

/// A running time as one label: "0:36 / 1:27", or with `left` the time still to go of
/// the length ("-0:51 / 1:27"), so one side runs and the other stays put either way.
pub fn fmt_running(pos: f32, total: f32, left: bool) -> String {
    format!("{} / {}", fmt_left(pos, total, left).unwrap_or_else(|| fmt_time(pos as u32)), fmt_time(whole_length(total)))
}

/// While a page says YouTube Music can't be reached, the first check whether it can be
/// again, seconds after it said so, and the longest wait between checks (#366).
const ONLINE_WAIT_FIRST: f64 = 5.0;
const ONLINE_WAIT_MOST: f64 = 60.0;

/// What to say when YouTube Music can't be reached (`Resp::Offline`). `on_downloads`: the
/// page is Library › Downloads, which it needn't point to. Through a proxy, that's the
/// likelier cause, and where to look.
fn offline_text(on_downloads: bool) -> &'static str {
    if crate::proxy::in_use() {
        crate::tr!("backend-offline-proxy")
    } else if crate::proxy::dns_active() {
        crate::tr!("backend-offline-dns")
    } else if on_downloads {
        crate::tr!("backend-offline-in-downloads")
    } else {
        crate::tr!("backend-offline")
    }
}

/// The toast for a request that couldn't reach YouTube Music, if it needs one. `browsing`:
/// it only loaded a page or list to show. Downloads shows none of those, so a load for
/// elsewhere (Home at launch, a page left meanwhile) says nothing over the songs that play.
fn offline_toast(on_downloads: bool, browsing: bool) -> Option<&'static str> {
    (!(on_downloads && browsing)).then(|| offline_text(on_downloads))
}

/// `msg` without the request URLs reqwest's errors name ("… for url (https://…)"), which
/// tell a listener nothing and run a toast across the window (#361), and name the song a
/// lyrics search was for, which the log leaves out too (`main.rs`).
pub fn without_urls(mut msg: String) -> String {
    const AT: &str = " for url (";
    while let Some(start) = msg.find(AT) {
        // Up to the bracket that closes it.
        let open = start + AT.len() - 1;
        let mut depth = 0;
        let end = msg[open..].char_indices().find_map(|(i, c)| {
            depth += match c {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            (depth == 0).then_some(open + i + 1)
        });
        let Some(end) = end else { break };
        msg.replace_range(start..end, "");
    }
    msg
}

#[cfg(test)]
mod artist_column_tests {
    #[test]
    fn the_artist_column_is_off_unless_turned_on() {
        // Never set (a new install, or one from before the setting), and turned off.
        assert!(!super::artist_column(None));
        assert!(!super::artist_column(Some("0")));
        assert!(!super::artist_column(Some("")));
        assert!(super::artist_column(Some("1")));
    }

    #[test]
    fn the_artist_column_is_saved_and_goes_in_a_settings_file() {
        let src = include_str!("mod.rs");
        assert!(src.contains(concat!("storage.set_string(\"artist_column\"", ", b(self.artist_column));")));
        assert!(super::settings_file::KEYS.contains(&"artist_column"));
        let text = super::settings_file::export(|k| (k == "artist_column").then(|| "1".to_owned()));
        let back = super::settings_file::parse(&text).unwrap();
        assert_eq!(back.get("artist_column").map(String::as_str), Some("1"));
        assert!(super::artist_column(back.get("artist_column").map(String::as_str)));
    }
}

#[cfg(test)]
mod toast_tests {
    #[test]
    fn downloads_is_quiet_about_pages_that_could_not_load() {
        use super::offline_toast;
        // Home or the library, loading behind Downloads: nothing on it waits for them.
        assert_eq!(offline_toast(true, true), None);
        // Something done from there (a like, a save) still says it didn't work.
        assert!(offline_toast(true, false).is_some());
        // Anywhere else, both say so.
        assert!(offline_toast(false, true).is_some());
        assert!(offline_toast(false, false).is_some());
    }

    #[test]
    fn toasts_leave_request_urls_out() {
        let msg = "Home failed: error sending request for url (https://music.youtube.com/youtubei/v1/browse?prettyPrint=false)";
        assert_eq!(super::without_urls(msg.into()), "Home failed: error sending request");
        // Every one, and what's around them stays.
        let chain = "HTTP status server error (500 Internal Server Error) for url (https://a.example/x?q=(1)): retried for url (http://b.example/)";
        assert_eq!(super::without_urls(chain.into()), "HTTP status server error (500 Internal Server Error): retried");
        for kept in ["Couldn't play “Song”: no data for 20 s", "Added to (my) playlist", "a for url (unclosed"] {
            assert_eq!(super::without_urls(kept.into()), kept);
        }
    }
}

#[cfg(test)]
mod time_tests {
    use super::{fmt_end, fmt_running, fmt_time, saved_theme};

    #[test]
    fn the_saved_theme_goes_by_the_id_it_has_now() {
        let saved = |theme: &'static str| move |k: &str| (k == "theme").then(|| theme.to_owned());
        assert_eq!(saved_theme(None, &|_| None), "aeri");
        assert_eq!(saved_theme(None, &saved("ytm-rs")), "aeri");
        assert_eq!(saved_theme(None, &saved("lucid")), "lucid");
        assert_eq!(saved_theme(Some("ytm-rs".into()), &saved("lucid")), "aeri");
        assert_eq!(saved_theme(None, &|k| (k == "default_theme").then(|| "1".to_owned())), "classic");
    }

    #[test]
    fn a_theme_that_no_longer_comes_with_the_app_stays_the_saved_one() {
        // Drawn as the app's own till it's back, without that being what's saved next.
        let id = saved_theme(None, &|k| (k == "theme").then(|| "lucid".to_owned()));
        assert!(crate::preset::is_retired(&id) && crate::preset::find(&id).is_none());
        assert_eq!((crate::preset::get(&id).id.as_str(), id.as_str()), ("aeri", "lucid"));
    }

    #[test]
    fn hours_are_shown_from_sixty_minutes_up() {
        assert_eq!(fmt_time(0), "0:00");
        assert_eq!(fmt_time(3599), "59:59");
        assert_eq!(fmt_time(3600), "1:00:00");
        assert_eq!(fmt_time(3725), "1:02:05");
        assert_eq!(fmt_time(5160), "1:26:00");
        assert_eq!(fmt_time(36_000), "10:00:00");
        assert_eq!(fmt_running(3665.0, 5160.0, false), "1:01:05 / 1:26:00");
        assert_eq!(fmt_running(3665.0, 5160.0, true), "-24:55 / 1:26:00");
    }

    #[test]
    fn the_time_left_adds_up_to_the_length() {
        // 87.9 s is 1:28, as a song's listed length rounds it: 0:36 gone, 0:52 to go.
        assert_eq!(fmt_end(36.7, 87.9, false), "1:28");
        assert_eq!(fmt_end(36.7, 87.9, true), "-0:52");
        assert_eq!(fmt_end(0.0, 369.6, false), "6:10");
        assert_eq!(fmt_end(0.0, 3725.0, true), "-1:02:05");
        // At the very end, and a position a hair past it.
        assert_eq!(fmt_end(87.9, 87.9, true), "-0:00");
        assert_eq!(fmt_end(90.0, 87.9, true), "-0:00");
        // A known length under a second is still one, with its time left.
        assert_eq!(fmt_end(0.2, 0.9, true), "-0:01");
        // No length (a live stream, or not known yet): nothing negative.
        assert_eq!(fmt_end(12.0, 0.0, true), "0:00");
        assert_eq!(fmt_end(f32::NAN, f32::NAN, true), "0:00");
    }

    #[test]
    fn one_label_counts_down_its_left_side() {
        assert_eq!(fmt_running(193.4, 236.2, false), "3:13 / 3:56");
        assert_eq!(fmt_running(193.4, 236.2, true), "-0:43 / 3:56");
        assert_eq!(fmt_running(240.0, 236.2, true), "-0:00 / 3:56");
        // No length: the time so far, as before.
        assert_eq!(fmt_running(12.0, 0.0, true), "0:12 / 0:00");
    }
}

/// Whether a visit to Home asks for its feed: not while one is on its way, and otherwise
/// only when it's stale or there's none to show (`shelves`: how many the one kept has).
fn home_due(loading: bool, stale: bool, shelves: Option<usize>) -> bool {
    !loading && (stale || shelves.is_none_or(|n| n == 0))
}

#[cfg(test)]
mod home_due_tests {
    use super::home_due;

    #[test]
    fn a_visit_asks_for_home_only_when_it_is_due() {
        // Loaded: a visit shows the feed as it is.
        assert!(!home_due(false, false, Some(8)));
        // Stale (the last request failed, or something changed it): asked for again.
        assert!(home_due(false, true, Some(8)));
        // One on its way is waited for, stale or not.
        assert!(!home_due(true, true, Some(8)));
        assert!(!home_due(true, true, None));
        // Nothing to show: asked for.
        assert!(home_due(false, false, None));
        assert!(home_due(false, false, Some(0)));
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[test]
    fn sessions_saved_before_song_versions_still_load() {
        let old = r#"{"queue":[{"id":"a","title":"A","artists":[],"album":null,"duration":null,"thumbs":[],"track_nr":null,"plays":null}],"index":0,"position_ms":5000,"duration_ms":0}"#;
        let s: Session = serde_json::from_str(old).unwrap();
        assert!(!s.queue[0].music_video && !s.queue[0].explicit && s.playing_as.is_none() && s.radio.is_empty());
        // A song (or a session without a song version) saves as before, so an older
        // version, or a jam guest on one, reads it too.
        let saved = serde_json::to_string(&s).unwrap();
        assert!(!saved.contains("music_video") && !saved.contains("explicit") && !saved.contains("playing_as") && !saved.contains("source_title") && !saved.contains("radio"), "{saved}");
        let video = Track { music_video: true, explicit: true, ..s.queue[0].clone() };
        let back: Track = serde_json::from_str(&serde_json::to_string(&video).unwrap()).unwrap();
        assert!(back.music_video && back.explicit);
        // A song standing in for a liked video keeps that video across launches.
        assert!(!saved.contains("stands_for"), "{saved}");
        let stand_in = Track { stands_for: Some("u6Pr452s_2s".into()), ..s.queue[0].clone() };
        let back: Track = serde_json::from_str(&serde_json::to_string(&stand_in).unwrap()).unwrap();
        assert_eq!(back.stands_for.as_deref(), Some("u6Pr452s_2s"));
    }

    /// Autoplay's songs are still autoplay's after a restart: songs added go ahead of them, and
    /// a mix takes them out, but not the same song added by hand.
    #[test]
    fn a_restart_keeps_which_songs_a_radio_added() {
        let track = |id: &str| Track { id: id.into(), title: id.into(), explicit: id.starts_with("explicit"), ..Default::default() };
        let ids = |q: &queue::Queue| q.entries.iter().map(|e| e.track.id.clone()).collect::<Vec<_>>();
        // More songs before the current one than are saved, so places in the queue and in what's saved differ.
        let mut songs: Vec<Track> = (0..80).map(|i| track(&format!("s{i}"))).collect();
        songs.extend([track("explicit"), track("now")]);
        let mut q = queue::Queue::new(Repeat::Off);
        assert!(q.replace(songs, 81, None));
        q.add_radio("now", vec![track("r1"), track("explicit2"), track("r2"), track("r3")]);
        q.enqueue(track("r2"));

        let (queue, index) = q.saved().unwrap();
        let session = Session { queue, index, queued: q.saved_queued(), radio: q.saved_radio(), ..serde_json::from_str(r#"{"queue":[],"index":0,"position_ms":0,"duration_ms":0}"#).unwrap() };
        let s: Session = serde_json::from_str(&serde_json::to_string(&session).unwrap()).unwrap();

        // Explicit songs were hidden since: they go, and the marks stay on their songs.
        let mut back = queue::Queue::new(Repeat::Off);
        back.hide_explicit = true;
        back.adopt(queue::with_radio(s.queue, &s.radio), s.index, None);
        back.restore_queued(s.queued);
        assert_eq!(back.current().unwrap().id, "now");
        let to_come = |q: &queue::Queue| ids(q).split_off(q.index.unwrap() + 1);
        assert_eq!(to_come(&back), ["r2", "r1", "r2", "r3"]);
        // Only the one added by hand is kept when something else plays.
        let copies: Vec<_> = back.entries.iter().filter(|e| e.track.id == "r2").map(|e| (e.queued, e.radio)).collect();
        assert_eq!(copies, [(true, false), (false, true)]);
        assert_eq!(back.queued_to_come().len(), 1);
        back.enqueue(track("x"));
        assert_eq!(to_come(&back), ["r2", "x", "r1", "r2", "r3"]);
        back.take_mix(None, "now", &[track("m1")]);
        back.add_radio("now", vec![track("m1")]);
        assert_eq!(to_come(&back), ["r2", "x", "m1"]);
        // A place past the end names nothing.
        assert!(queue::with_radio(vec![track("a")], &[1, 9]).iter().all(|e| !e.radio));
    }
}

#[cfg(test)]
mod window_tests {
    use super::{SavedWindow, centered_in, keep_maximized_on, reset_size, too_big};
    use eframe::Storage as _;
    use egui::{Rect, pos2, vec2};

    /// Settings as eframe keeps them: strings by key.
    #[derive(Default)]
    struct Strings(std::collections::HashMap<String, String>);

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
    fn a_maximized_window_reopens_on_the_monitor_it_was_maximized_on() {
        // #702's: a main monitor at 125%, and a second one right of it. eframe saved the
        // window maximized on the second with its normal place still on the main one.
        let main = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1032.0));
        let second = Rect::from_min_max(pos2(1920.0, 0.0), pos2(3840.0, 1032.0));
        let saved = |maximized: bool| {
            format!("(normal_geometry:(outer_position_pixels:Some((x:160.0,y:160.0)),scale_factor:1.25,inner_size_points:(x:1200.0,y:780.0)),fullscreen:false,maximized:{maximized})")
        };
        let mut s = Strings::default();
        s.set_string("window", saved(true));
        keep_maximized_on(&mut s, second);
        let moved = "(normal_geometry:(outer_position_pixels:Some((x:2130.0,y:29.0)),scale_factor:1.25,inner_size_points:(x:1200.0,y:780.0)),fullscreen:false,maximized:true)";
        assert_eq!(s.get_string("window").as_deref(), Some(moved));
        // There now, it stays.
        keep_maximized_on(&mut s, second);
        assert_eq!(s.get_string("window").as_deref(), Some(moved));
        // Maximized on the monitor its place is on, or not maximized: as eframe saved it.
        for (window, area) in [(saved(true), main), (saved(false), second)] {
            s.set_string("window", window.clone());
            keep_maximized_on(&mut s, area);
            assert_eq!(s.get_string("window"), Some(window));
        }
    }

    #[test]
    fn a_saved_place_is_in_pixels_at_its_own_scale_and_zoom() {
        let saved = |pos: &str, fullscreen: bool| {
            let mut s = Strings::default();
            s.set_string("window", format!("(normal_geometry:(outer_position_pixels:{pos},scale_factor:1.5,inner_size_points:(x:1200.0,y:780.0)),fullscreen:{fullscreen},maximized:false)"));
            eframe::get_value::<SavedWindow>(&s, "window").unwrap()
        };
        let at = "Some((x:-19.0,y:36.0))";
        assert_eq!(saved(at, false).place(1.0), Some(Rect::from_min_size(pos2(-19.0, 36.0), vec2(1800.0, 1170.0))));
        assert_eq!(saved(at, false).place(2.0).map(|r| r.size()), Some(vec2(3600.0, 2340.0)));
        assert_eq!(saved(at, true).place(1.0), None);
        assert_eq!(saved("None", false).place(1.0), None);
    }

    #[test]
    fn a_window_reset_at_start_stays_on_its_own_monitor() {
        let size = vec2(1200.0, 780.0);
        // The main monitor.
        assert_eq!(centered_in(Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1040.0)), size), pos2(360.0, 130.0));
        // A second one left of it, at negative x.
        assert_eq!(centered_in(Rect::from_min_size(pos2(-2560.0, 0.0), vec2(2560.0, 1400.0)), size), pos2(-1880.0, 310.0));
        // Right of it.
        assert_eq!(centered_in(Rect::from_min_size(pos2(1920.0, 0.0), vec2(2560.0, 1400.0)), size), pos2(2600.0, 310.0));
        // Stacked above it, and below.
        assert_eq!(centered_in(Rect::from_min_size(pos2(0.0, -1440.0), vec2(2560.0, 1400.0)), size), pos2(680.0, -1130.0));
        assert_eq!(centered_in(Rect::from_min_size(pos2(0.0, 1080.0), vec2(1920.0, 1040.0)), size), pos2(360.0, 1210.0));
        // A monitor smaller than the window: its corner stays on that monitor.
        assert_eq!(centered_in(Rect::from_min_size(pos2(-1024.0, 0.0), vec2(1024.0, 728.0)), size), pos2(-1024.0, 0.0));
    }

    #[test]
    fn a_window_reset_fits_its_monitor_or_maximizes() {
        let min = vec2(760.0, 480.0);
        assert_eq!(reset_size(Rect::from_min_size(pos2(2560.0, 192.0), vec2(1920.0, 1032.0)), min), Some(vec2(1200.0, 780.0)));
        // A small monitor: the minimum, which still fits.
        assert_eq!(reset_size(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 560.0)), min), Some(vec2(760.0, 504.0)));
        // A 720x1280 portrait one at 200%: 360 points wide, so not even the minimum fits.
        assert_eq!(reset_size(Rect::from_min_size(pos2(-360.0, 150.0), vec2(360.0, 620.0)), min), None);
    }

    #[test]
    fn only_a_window_larger_than_its_monitor_is_maximized_at_start() {
        let monitor = vec2(1920.0, 1080.0);
        // A floating window, wherever it is on the desktop (#99: on a second monitor it was
        // taken for off-screen, so the app opened maximized and saved itself that way).
        assert!(!too_big(vec2(1216.0, 819.0), monitor));
        // Within the slack, or a pixel past the screen's edge (quit in video full screen).
        assert!(!too_big(vec2(1935.0, 1090.0), monitor));
        assert!(!too_big(vec2(1920.0, 1081.0), monitor));
        // Saved on a bigger monitor.
        assert!(too_big(vec2(2576.0, 1408.0), monitor));
        assert!(too_big(vec2(1200.0, 1200.0), monitor));
    }
}

#[cfg(test)]
mod eq_tests {
    use super::parse_gains;

    #[test]
    fn stored_gains_read_back_or_fall_back_to_flat() {
        let g = [1.5, -2.25, 0.0, 12.0, -12.0, 0.1, 0.0, 3.0, 0.0, -0.5];
        assert_eq!(parse_gains(&g.map(|g| g.to_string()).join(",")), Some(g));
        assert_eq!(parse_gains("40,-40,0,0,0,0,0,0,0,0").map(|g| (g[0], g[1])), Some((12.0, -12.0)));
        for bad in ["", "0,0,0,0,0,0,0,0,0", "0,0,0,0,0,0,0,0,0,0,0", "NaN,0,0,0,0,0,0,0,0,0", "inf,0,0,0,0,0,0,0,0,0", "x,0,0,0,0,0,0,0,0,0"] {
            assert_eq!(parse_gains(bad), None, "{bad}");
        }
    }
}

#[cfg(test)]
mod start_page_tests {
    use super::*;

    #[test]
    fn opens_on_the_picked_page_or_home_when_it_cant_show() {
        for (key, page) in START_PAGES {
            assert_eq!(start_choice(key), page, "{key}");
        }
        assert_eq!(start_choice(""), Page::Home);
        assert_eq!(start_choice("nowhere"), Page::Home);
        let lib = |t| Page::Library(t);
        assert_eq!(start_page(&lib(LibTab::Playlists), true, false, false), lib(LibTab::Playlists));
        assert_eq!(start_page(&lib(LibTab::Playlists), false, false, false), Page::Home);
        assert_eq!(start_page(&lib(LibTab::Downloads), false, false, false), lib(LibTab::Downloads));
        assert_eq!(start_page(&lib(LibTab::Recognized), false, false, false), lib(LibTab::Recognized));
        assert_eq!(start_page(&Page::Explore, false, false, false), Page::Explore);
        assert_eq!(start_page(&lib(LibTab::Podcasts), true, false, false), Page::Home);
        assert_eq!(start_page(&lib(LibTab::Podcasts), true, true, false), lib(LibTab::Podcasts));
        // On this computer, so signed out too, but only while songs are kept.
        assert_eq!(start_page(&lib(LibTab::Cached), false, false, true), lib(LibTab::Cached));
        assert_eq!(start_page(&lib(LibTab::Cached), true, true, false), Page::Home);
    }
}

#[cfg(test)]
mod focus_mini_tests {
    use super::{FocusChange, WindowAvailability, auto_mini_allowed, focus_mini_request};

    const SHOWN: WindowAvailability = WindowAvailability { busy: false, hidden: false, fullscreen: false };
    const MINI: WindowAvailability = WindowAvailability { busy: true, hidden: false, fullscreen: false };

    /// The focus state, a frame at a time.
    #[derive(Default)]
    struct Focus {
        active: bool,
        interacted: bool,
        restore_at: Option<f64>,
        switch_at: Option<f64>,
    }

    impl Focus {
        fn frame(&mut self, enabled: bool, window: WindowAvailability, lost: bool, regained: bool, now: f64) -> Option<bool> {
            self.frame_over(enabled, window, lost, regained, false, now)
        }

        fn frame_over(
            &mut self,
            enabled: bool,
            window: WindowAvailability,
            lost: bool,
            regained: bool,
            pointer_over: bool,
            now: f64,
        ) -> Option<bool> {
            focus_mini_request(
                enabled,
                &mut self.active,
                &mut self.interacted,
                &mut self.restore_at,
                &mut self.switch_at,
                window,
                FocusChange { lost, regained, pointer_over, now },
            )
        }
    }

    #[test]
    fn sign_in_windows_suppress_auto_mini_until_all_are_closed() {
        for (enabled, google, spotify, allowed) in [
            (true, false, false, true),
            (true, true, false, false),
            (true, false, true, false),
            (true, true, true, false),
            (false, false, false, false),
        ] {
            let enabled = auto_mini_allowed(enabled, google, spotify, false, false);
            let mut f = Focus::default();
            assert_eq!(f.frame(enabled, SHOWN, true, false, 0.0), None);
            assert_eq!(f.frame(enabled, SHOWN, false, false, 0.1), allowed.then_some(true));
            assert_eq!(f.active, allowed);
        }
    }

    #[test]
    fn switches_only_when_enabled_and_restores_on_activation() {
        let mut f = Focus::default();
        assert_eq!(f.frame(true, SHOWN, true, false, 0.0), None);
        assert_eq!(f.frame(true, SHOWN, false, false, 0.05), None);
        assert_eq!(f.frame(true, SHOWN, false, false, 0.1), Some(true));
        assert!(f.active);
        assert_eq!(f.frame(true, MINI, false, true, 1.0), None);
        assert_eq!(f.frame(true, MINI, false, false, 1.05), Some(false));
        assert!(!f.active);
    }

    #[test]
    fn restoring_a_minimized_window_does_not_flash_the_mini_player() {
        // No frames run while minimized: the first one after restoring still sees the focus
        // lost back then, and the next one sees it come back.
        let mut f = Focus::default();
        assert_eq!(f.frame(true, SHOWN, true, false, 10.0), None);
        assert_eq!(f.frame(true, SHOWN, false, true, 10.02), None);
        assert_eq!(f.frame(true, SHOWN, false, false, 10.5), None);
        assert!(!f.active);
    }

    #[test]
    fn a_switch_that_waited_behind_a_minimized_window_waits_again() {
        let mut f = Focus::default();
        assert_eq!(f.frame(true, SHOWN, true, false, 0.0), None);
        // Minimized right after; the next frame comes on restoring, with focus coming back.
        assert_eq!(f.frame(true, SHOWN, false, false, 5.0), None);
        assert_eq!(f.frame(true, SHOWN, false, true, 5.02), None);
        assert!(!f.active);
        // Restored without focus: it still switches, a moment later.
        let mut f = Focus::default();
        assert_eq!(f.frame(true, SHOWN, true, false, 0.0), None);
        assert_eq!(f.frame(true, SHOWN, false, false, 5.0), None);
        assert_eq!(f.frame(true, SHOWN, false, false, 5.1), Some(true));
    }

    #[test]
    fn minimizing_cancels_a_pending_switch() {
        let mut f = Focus::default();
        assert_eq!(f.frame(true, SHOWN, true, false, 0.0), None);
        let hidden = WindowAvailability { busy: false, hidden: true, fullscreen: false };
        assert_eq!(f.frame(true, hidden, false, false, 0.05), None);
        assert_eq!(f.frame(true, SHOWN, false, false, 0.2), None);
        assert!(!f.active);
    }

    #[test]
    fn clicking_the_mini_player_keeps_it_open() {
        let mut f = Focus { active: true, ..Focus::default() };
        assert_eq!(f.frame(true, MINI, false, true, 1.0), None);
        f.interacted = true;
        assert_eq!(f.frame(true, MINI, false, false, 1.05), None);
        assert!(f.active);
        assert!(!f.interacted);
    }

    #[test]
    fn a_focus_that_follows_the_pointer_keeps_it_mini() {
        let mut f = Focus { active: true, ..Focus::default() };
        assert_eq!(f.frame_over(true, MINI, false, true, true, 1.0), None);
        assert_eq!(f.frame_over(true, MINI, false, false, true, 1.05), None);
        assert!(f.active);
        let mut f = Focus { active: true, ..Focus::default() };
        assert_eq!(f.frame_over(true, MINI, false, true, false, 1.0), None);
        assert_eq!(f.frame_over(true, MINI, false, false, false, 1.05), Some(false));
        assert!(!f.active);
    }

    #[test]
    fn a_pointer_that_arrives_after_the_focus_still_keeps_it_mini() {
        let mut f = Focus { active: true, ..Focus::default() };
        assert_eq!(f.frame_over(true, MINI, false, true, false, 1.0), None);
        assert_eq!(f.frame_over(true, MINI, false, false, true, 1.05), None);
        assert_eq!(f.frame_over(true, MINI, false, false, true, 1.1), None);
        assert!(f.active);
    }

    #[test]
    fn tray_interaction_suppresses_auto_mini() {
        assert!(!auto_mini_allowed(true, false, false, true, false));
        assert!(auto_mini_allowed(true, false, false, false, false));
    }

    #[test]
    fn an_open_file_picker_suppresses_auto_mini() {
        assert!(!auto_mini_allowed(true, false, false, false, true));
        let open = || super::PICKERS_OPEN.load(std::sync::atomic::Ordering::Relaxed) > 0;
        assert!(super::while_picking(open));
        assert!(!open());
        // A test never opens a real one.
        assert_eq!(super::picking(|| -> Option<()> { panic!("opened") }), None);
    }

    #[test]
    fn unavailable_full_windows_do_not_switch() {
        for (busy, hidden, fullscreen) in [(true, false, false), (false, true, false), (false, false, true)] {
            let window = WindowAvailability { busy, hidden, fullscreen };
            let mut f = Focus::default();
            assert_eq!(f.frame(true, window, true, false, 0.0), None);
            assert_eq!(f.frame(true, window, false, false, 0.1), None);
            assert!(!f.active);
        }
        let mut f = Focus::default();
        assert_eq!(f.frame(false, SHOWN, true, false, 0.0), None);
        assert_eq!(f.frame(false, SHOWN, false, false, 0.1), None);
    }
}

/// The player bar's own layer, over now playing, takes the pointer over `rect` from the
/// sheet under it. A layer that isn't an `Area` needs telling where it is, every frame.
fn bar_layer_state(ctx: &egui::Context, layer: egui::LayerId, rect: egui::Rect) {
    ctx.memory_mut(|m| m.areas_mut().set_state(layer, egui::AreaState { pivot_pos: Some(rect.min), size: Some(rect.size()), interactable: true, ..Default::default() }));
}

#[cfg(test)]
mod pin_tests {
    use super::{distinct_pins, pinned};
    use crate::destination::Destination;

    #[test]
    fn the_same_card_saved_in_both_pins_keeps_only_the_first() {
        let a = pinned(Some("wasapi:a".into()), Some("Desk".into()));
        let b = pinned(Some("wasapi:b".into()), Some("Headset".into()));
        assert_eq!(distinct_pins(a.clone(), b.clone()), (a.clone(), b.clone()));
        // Saved twice, even under another name: the second goes.
        let again = pinned(Some("wasapi:a".into()), Some("Desk (2)".into()));
        assert_eq!(distinct_pins(a.clone(), again.clone()), (a.clone(), None));
        assert_eq!(distinct_pins(None, again.clone()), (None, again));
        assert_eq!(distinct_pins(a.clone(), None), (a, None));
        // An empty id is nothing pinned.
        assert_eq!(pinned(Some(String::new()), Some("Desk".into())), None);
        assert_eq!(pinned(Some("wasapi:a".into()), None), Some((Destination::Local(Some("wasapi:a".into())), String::new())));
    }
}

#[cfg(test)]
mod selection_remap_tests {
    use super::{LibTab, Page, Selection};
    use crate::model::Track;

    fn tracks(ids: &[&str]) -> Vec<Track> {
        ids.iter().map(|id| Track { id: (*id).into(), ..Track::default() }).collect()
    }

    #[test]
    fn remap_keeps_picks_on_the_same_tracks_when_prefix_grows_or_rows_shift() {
        let old = tracks(&["l1", "u1", "u2"]);
        let mut sel = Selection::default();
        sel.pick(&Page::Library(LibTab::Saved), 1, false, None);
        assert_eq!(sel.rows.iter().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(sel.anchor, Some(1));

        // Library continuation inserts l2 before uploads: u1 moves from 1 to 2.
        let grown = tracks(&["l1", "l2", "u1", "u2"]);
        sel.remap(&old, &grown);
        assert_eq!(sel.rows.iter().copied().collect::<Vec<_>>(), [2]);
        assert_eq!(sel.anchor, Some(2));

        // New upload prepended, and u1 removed: selection drops u1 instead of hitting another track.
        let without_u1 = tracks(&["l1", "l2", "u_new", "u2"]);
        sel.remap(&grown, &without_u1);
        assert!(sel.rows.is_empty());
        assert_eq!(sel.anchor, None);
    }
}
