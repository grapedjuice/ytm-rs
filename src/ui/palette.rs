//! The command palette (Ctrl+K, Cmd+K on macOS): pages, settings, playlists and actions,
//! found by typing a few letters of them.

use egui::{Align2, Key, Modifiers, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};

use crate::model::{Target, Thumb, Track};
use crate::theme::{self, icon};

use super::pages::SettingsTab;
use super::{Action, App, LibTab, Page, Repeat, START_PAGES, jam, notes, start_page, widgets};

/// How many commands run lately rank higher.
const RECENT: usize = 8;

#[derive(Default)]
pub(super) struct Palette {
    open: bool,
    query: String,
    selected: usize,
    /// Just opened: the list starts from its top.
    fresh: bool,
    /// Up, Down, Enter and Esc this frame, taken before anything else sees them.
    keys: (bool, bool, bool, bool, bool),
    /// The commands run lately, most recent first: for this run of the app only.
    recent: Vec<Command>,
    cache: Option<Matches>,
}

/// Compare the actual commands and labels: a playlist can change without the
/// query changing, and Enter must always run the command shown on screen.
struct Matches {
    entries: Vec<Entry>,
    query: String,
    recent: Vec<Command>,
    ranked: Vec<Entry>,
}

fn id() -> egui::Id {
    egui::Id::unique("command-palette")
}

#[derive(Clone, PartialEq)]
enum Command {
    Go(Page),
    NowPlaying,
    /// A Settings category, or a section of it by its title.
    Setting(SettingsTab, &'static str),
    Open(Target),
    Search(String),
    Act(Act),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    TogglePlay,
    Next,
    Prev,
    Shuffle,
    Repeat,
    Like,
    Lyrics,
    Queue,
    Mini,
    FullScreen,
    Jam,
    NewPlaylist,
    Recognize,
    // The playing song's, as its menu has them: for whatever plays when it runs.
    AddToPlaylist,
    /// Or Remove dislike.
    Dislike,
    Artist,
    Album,
    CopyLink,
    SongInfo,
    /// Or delete the download.
    Download,
    Radio,
}

impl Act {
    /// Changes what plays or what's saved: run by Enter only when typed as it's called.
    fn changes_things(self) -> bool {
        !matches!(
            self,
            Self::Lyrics | Self::Queue | Self::Mini | Self::FullScreen | Self::NewPlaylist | Self::AddToPlaylist | Self::Artist | Self::Album | Self::CopyLink | Self::SongInfo
        )
    }
}

/// The playing song's file, as its menu tells them apart.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SongFile {
    None,
    /// Kept under its own id: it can be deleted.
    Own,
    /// A music video's song version's: shown in its folder, but not deleted from here.
    Other,
}

impl SongFile {
    fn of(t: &Track) -> Self {
        match crate::downloads::path(&t.id) {
            Some(_) => Self::Own,
            None if crate::downloads::file_for(t).is_some() => Self::Other,
            None => Self::None,
        }
    }
}

/// What the song menu offers for `t` that the palette has too, in the menu's order: the
/// ratings and playlists signed in only, and the rest as the song has what they need.
fn song_acts(t: &Track, logged_in: bool, disliked: bool, file: SongFile) -> Vec<(Act, &'static str, char)> {
    let mut out = Vec::new();
    if logged_in {
        out.push((Act::Dislike, if disliked { crate::tr!("ui-remove-dislike") } else { crate::tr!("ui-dislike-song") }, icon::THUMBS_DOWN));
        out.push((Act::AddToPlaylist, crate::tr!("ui-add-playlist"), icon::LIST_PLUS));
    }
    out.push((Act::CopyLink, crate::tr!("ui-copy-link"), icon::LINK));
    match file {
        SongFile::None => out.push((Act::Download, crate::tr!("settings-download"), icon::DOWNLOAD)),
        SongFile::Own => out.push((Act::Download, crate::tr!("widget-delete-download"), icon::TRASH_2)),
        SongFile::Other => {}
    }
    out.push((Act::Radio, crate::tr!("player-start-radio"), icon::RADIO));
    if widgets::go_to_album(t, None).is_some() {
        out.push((Act::Album, crate::tr!("player-go-to-album"), icon::DISC_3));
    }
    if t.first_artist_id().is_some() {
        out.push((Act::Artist, crate::tr!("player-go-to-artist"), icon::USER));
    }
    if crate::jam::is_video_id(&t.id) {
        out.push((Act::SongInfo, crate::tr!("ui-song-info"), icon::MUSIC));
    }
    out
}

/// What `act` does for `t`, as the song is when it runs: the same action its menu item
/// gives. None for an act that isn't the song's, or one the song can't do (any more).
fn song_action(act: Act, t: Track, logged_in: bool, disliked: bool, file: SongFile) -> Option<Action> {
    Some(match act {
        // Each one's own handler tells signed out apart too; this keeps to what's listed.
        Act::AddToPlaylist if logged_in => Action::AddToPlaylist(vec![t]),
        Act::Dislike if logged_in && disliked => Action::RemoveDislike(t.id),
        Act::Dislike if logged_in => Action::Dislike(t),
        Act::CopyLink => Action::Share(Target::Song(t)),
        Act::Download => match file {
            SongFile::None => Action::Download(t),
            SongFile::Own => Action::DeleteDownload(t),
            SongFile::Other => return None,
        },
        Act::Radio => Action::Radio(t),
        Act::Album => Action::Open(Target::Album(widgets::go_to_album(&t, None)?)),
        Act::Artist => Action::Open(Target::Artist(t.first_artist_id()?.to_owned())),
        Act::SongInfo if crate::jam::is_video_id(&t.id) => Action::SongInfo(t),
        _ => return None,
    })
}

/// Listed in this order when nothing ranks one above another.
#[derive(Clone, Copy, PartialEq)]
enum Group {
    Pages,
    Settings,
    Playlists,
    Actions,
    Search,
}

impl Group {
    fn label(self) -> &'static str {
        match self {
            Self::Pages => crate::tr!("palette-pages"),
            Self::Settings => crate::tr!("settings-title"),
            Self::Playlists => crate::tr!("nav-playlists"),
            Self::Actions => crate::tr!("palette-actions"),
            Self::Search => crate::tr!("settings-search"),
        }
    }
}

#[derive(Clone, PartialEq)]
struct Entry {
    cmd: Command,
    group: Group,
    label: String,
    /// Dim beside it: its shortcut, or the category a setting is in.
    detail: &'static str,
    glyph: char,
    /// A playlist's cover, shown instead of the glyph.
    cover: Vec<Thumb>,
}

/// Settings' categories and sections, by their titles. One named as its category opens
/// that; any other is looked for with Settings' own search.
/// As Settings titles them, in this run's language: a search for one finds it there.
fn sections() -> [(&'static str, SettingsTab); 36] {
    use SettingsTab::*;
    let mut all = [("", General); 36];
    // Each category as itself, then the sections that aren't named as theirs.
    for (slot, tab) in all.iter_mut().zip(SettingsTab::ALL) {
        *slot = (tab.label(), tab);
    }
    all[SettingsTab::ALL.len()..].copy_from_slice(&[
        (tr!("settings-section-text"), Appearance),
        (tr!("settings-section-layout"), Appearance),
        (tr!("settings-background"), Appearance),
        (tr!("settings-section-motion"), Appearance),
        (tr!("settings-app-icon"), Appearance),
        ("Discord", Connections),
        (tr!("settings-section-between-songs"), Playback),
        (tr!("settings-section-translation"), Lyrics),
        (tr!("settings-playback-speed"), Playback),
        (tr!("settings-lyrics-timing"), Lyrics),
        (tr!("settings-lyrics-sources"), Lyrics),
        (tr!("settings-content"), Content),
        (tr!("settings-song-ratings"), Content),
        (tr!("settings-colours"), Themes),
        (crate::tr!("transfer-import"), Connections),
        (tr!("settings-window"), General),
        (crate::tr!("extra-system-shortcuts"), Shortcuts),
        (tr!("settings-network"), Advanced),
        (tr!("settings-storage"), Downloads),
        (tr!("settings-updates"), About),
    ]);
    all
}

impl Palette {
    pub(super) fn is_open(&self) -> bool {
        self.open
    }
}

/// Ctrl+K opens and closes it. Taken before any text box sees it: there, it would delete
/// to the end of the line (Cmd+K on macOS leaves Ctrl+K to do that). Its own keys are
/// taken here too, at the start of the frame: else the page under it would see Esc, and
/// the text box would move its cursor or give up its focus.
pub(super) fn shortcut(app: &mut App, ctx: &egui::Context) {
    let p = &mut app.palette;
    // The mini player has no room for it, and a dialog or the release notes come first.
    let other_modal = ctx.memory(|m| m.top_modal_layer()).is_some_and(|l| l.id != id());
    if app.mini.busy() || app.dialog.is_some() || !app.download_confirmations.is_empty() || other_modal {
        p.open = false;
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
        p.open = !p.open;
        p.query.clear();
        p.selected = 0;
        p.fresh = true;
    }
    p.keys = if p.open {
        ctx.input_mut(|i| {
            let enter_started = i.events.iter().any(|event| {
                matches!(event, egui::Event::Key { key: Key::Enter, pressed: true, repeat: false, modifiers: Modifiers::NONE, .. })
            });
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            (key(Key::ArrowUp), key(Key::ArrowDown), key(Key::Enter), key(Key::Escape), enter_started)
        })
    } else {
        Default::default()
    };
}

/// Everything it offers right now.
fn entries(app: &App) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut add = |group, cmd, label: &str, detail, glyph| out.push(Entry { cmd, group, label: label.to_owned(), detail, glyph, cover: Vec::new() });
    for (_, page) in START_PAGES {
        // Not the account's Library signed out, nor Podcasts hidden.
        if start_page(&page, app.logged_in, app.show_podcasts) == page {
            let glyph = match page {
                Page::Home => icon::HOUSE,
                Page::Explore => icon::COMPASS,
                Page::Library(LibTab::Downloads) => icon::DOWNLOAD,
                _ => icon::LIBRARY,
            };
            let label = super::start_page_label(&page);
            add(Group::Pages, Command::Go(page), &label, "", glyph);
        }
    }
    add(Group::Pages, Command::Go(Page::Jam), crate::tr!("nav-listen-together"), "", icon::USERS);
    add(Group::Pages, Command::Go(Page::Recap), crate::tr!("nav-recap"), "", icon::CHART);
    add(Group::Pages, Command::Go(Page::Transfer), crate::tr!("transfer-title"), "", icon::UPLOAD);
    add(Group::Pages, Command::Go(Page::Settings), crate::tr!("settings-title"), "", icon::SETTINGS);
    let song = app.current().is_some();
    if song {
        add(Group::Pages, Command::NowPlaying, crate::tr!("ui-now-playing"), "N", icon::MUSIC);
    }
    for (name, tab) in sections() {
        add(Group::Settings, Command::Setting(tab, name), name, if name == tab.label() { "" } else { tab.label() }, icon::SETTINGS);
    }
    let cards = app.library.as_ref().map(|l| l.playlists.as_slice()).or(app.sidebar_cache.as_deref()).unwrap_or_default();
    // Pinned first, as in the sidebar.
    let lists: Vec<_> = super::collections::pinned_first(&app.pinned, cards, 0..cards.len()).into_iter().map(|i| &cards[i]).filter(|c| !matches!(c.target, Target::Song(_))).collect();
    for c in &lists {
        add(Group::Playlists, Command::Open(c.target.clone()), &c.title, "", icon::LIST_MUSIC);
    }
    let act = |a| Command::Act(a);
    if song {
        let playing = app.playing();
        add(Group::Actions, act(Act::TogglePlay), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") }, crate::tr!("settings-space"), if playing { icon::PAUSE } else { icon::PLAY });
        add(Group::Actions, act(Act::Next), crate::tr!("player-next-song"), "Ctrl + →", icon::SKIP_FORWARD);
        add(Group::Actions, act(Act::Prev), crate::tr!("player-previous-song"), "Ctrl + ←", icon::SKIP_BACK);
        add(Group::Actions, act(Act::Shuffle), if app.queue.shuffled() { crate::tr!("player-shuffle-off") } else { crate::tr!("player-shuffle-on") }, "", icon::SHUFFLE);
        add(Group::Actions, act(Act::Like), if app.heard_liked() { crate::tr!("ui-unlike") } else { crate::tr!("ui-like-song") }, "+", icon::HEART);
        add(Group::Actions, act(Act::Lyrics), crate::tr!("settings-lyrics-and-now-playing"), "L", icon::MIC_VOCAL);
        let (label, glyph) = if app.fullscreen { (crate::tr!("player-exit-full-screen"), icon::SHRINK) } else { (crate::tr!("player-full-screen"), icon::EXPAND) };
        add(Group::Actions, act(Act::FullScreen), label, "F", glyph);
        // What's heard, as the player bar's song menu has it: a song version standing in
        // for a music video.
        if let Some(t) = app.playing_track() {
            let disliked = app.heard_disliked();
            for (a, label, glyph) in song_acts(t, app.logged_in, disliked, SongFile::of(t)) {
                add(Group::Actions, act(a), label, "", glyph);
            }
        }
    }
    // What it turns repeat to.
    let (label, glyph) = match app.queue.repeat.next() {
        Repeat::Off => (crate::tr!("player-repeat-off"), icon::REPEAT),
        Repeat::All => (crate::tr!("player-repeat-all"), icon::REPEAT),
        Repeat::One => (crate::tr!("player-repeat-one"), icon::REPEAT_1),
    };
    add(Group::Actions, act(Act::Repeat), label, "", glyph);
    add(Group::Actions, act(Act::Queue), if app.queue_shown() { crate::tr!("player-hide-queue") } else { crate::tr!("player-show-queue") }, "Q", icon::LIST_MUSIC);
    add(Group::Actions, act(Act::Mini), crate::tr!("settings-mini-player"), "Ctrl + M", icon::PICTURE_IN_PICTURE);
    let jam = match (app.jam.active(), app.jam.is_host()) {
        (false, _) => crate::tr!("jam-start"),
        (true, true) => crate::tr!("jam-end"),
        (true, false) => crate::tr!("jam-leave"),
    };
    add(Group::Actions, act(Act::Jam), jam, "", icon::USERS);
    add(Group::Actions, act(Act::Recognize), crate::tr!("recognize-song"), crate::tr!("recognize-experimental"), icon::HEADPHONES);
    if app.logged_in {
        add(Group::Actions, act(Act::NewPlaylist), crate::tr!("ui-new-playlist"), "", icon::LIST_PLUS);
    }
    // The playlists' covers, as in the sidebar.
    for (e, c) in out.iter_mut().filter(|e| e.group == Group::Playlists).zip(lists) {
        e.cover = c.thumbs.clone();
    }
    out
}

/// How a query is found in an entry, loosest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// Its letters in order, spread through the words: as likely the name of a song.
    Spread,
    /// One of its words mistyped.
    Typo,
    /// As typed: the whole of it, its start, a part of it, or its words' first letters.
    Close,
}

/// How well `query` matches `text`, ignoring case and accents: each of its words is in
/// `text`, mistyped in it, or has its letters in it in order, not always together. A closer
/// fit is better, then a higher score; letters starting a word, and ones together, count
/// for more. `None` is no match.
fn fuzzy_score(query: &str, text: &str) -> Option<(Fit, i32)> {
    let text: Vec<char> = folded(text).chars().collect();
    let words: Vec<Vec<char>> = folded(query).split_whitespace().map(|w| w.chars().collect()).collect();
    words.iter().enumerate().try_fold((Fit::Close, 0), |(fit, sum), (i, word)| {
        // A word typed again is there again: "next next" isn't Next song.
        let again = words[..i].iter().filter(|w| *w == word).count();
        let close = again < occurrences(&text, word) || again == 0 && initials(word, &text);
        let score = word_score(word, &text);
        let (this, score) = match score {
            Some(score) if close => (Fit::Close, score),
            // Nor is a typo of one it has once already: "setings setings" isn't Settings.
            _ if again > 0 => (Fit::Spread, score?),
            _ => match typo_score(word, &text) {
                Some(typo) => (Fit::Typo, typo),
                None => (Fit::Spread, score?),
            },
        };
        Some((fit.min(this), sum + score))
    })
}

/// How many times `word` is in `text`, each letter counted once: "ana" is in "Banana" once.
fn occurrences(text: &[char], word: &[char]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i + word.len() <= text.len() {
        if text[i..i + word.len()] == *word {
            n += 1;
            i += word.len();
        } else {
            i += 1;
        }
    }
    n
}

/// Whether `word` is the first letters of words in `text`, in order: "np" for "Now playing".
fn initials(word: &[char], text: &[char]) -> bool {
    let mut starts = text.iter().enumerate().filter(|&(i, c)| c.is_alphanumeric() && (i == 0 || !text[i - 1].is_alphanumeric()));
    word.len() > 1 && word.iter().all(|c| starts.any(|(_, s)| s == c))
}

/// Lower case, and without the accents people don't type: "Björk" is searched for as "bjork".
/// The marks go as in Find in list; `fold` takes the letters that have none to drop (ø, ł).
fn folded(text: &str) -> String {
    super::find::fold(text).chars().map(fold).collect()
}

/// The plain letter `c` stands for.
fn fold(c: char) -> char {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì'..='ï' | 'ī' | 'į' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ō' | 'ő' | 'ơ' | 'ø' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' => 's',
        'ß' => 's',
        'ť' | 'ţ' => 't',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'ư' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

/// The best of the matches of `word` that start at each place its first letter is.
fn word_score(word: &[char], text: &[char]) -> Option<i32> {
    let starts = text.iter().enumerate().filter(|(_, c)| **c == word[0]).map(|(i, _)| i);
    starts
        .filter_map(|start| {
            // The whole text starting with it counts for more than a later word doing so.
            let (mut score, mut at, mut last): (i32, usize, Option<usize>) =
                (if start == 0 { 12 } else { 0 }, start, None);
            for &c in word {
                let i = at + text[at..].iter().position(|&t| t == c)?;
                score += 1;
                if i == 0 || !text[i - 1].is_alphanumeric() {
                    score += 8;
                }
                match last {
                    Some(l) if l + 1 == i => score += 6,
                    // Letters spread out lose to the same letters together: as fzf, a gap costs
                    // more the longer it is, and little enough that a word start still wins.
                    Some(l) => {
                        let gap = i - l - 1;
                        score -= gap.min(4) as i32;
                    }
                    None => {}
                }
                (last, at) = (Some(i), i + 1);
            }
            Some(score)
        })
        .max()
}

/// A word of `text` mistyped, in a word long enough that it isn't a guess: two letters next
/// to each other swapped from four letters on ("paly" for "play"), and from five, a letter
/// typed for another, one too many or one too few ("setings"). A short word one letter off
/// is more likely a word of its own: "muse" isn't "mute", nor "luke" "like".
fn typo_score(word: &[char], text: &[char]) -> Option<i32> {
    if word.len() < 4 {
        return None;
    }
    let mut words = text.split(|c| !c.is_alphanumeric());
    words.find(|w| swapped(word, w) || (w.len().min(word.len()) >= 5 && one_edit(word, w))).map(|_| 2 * word.len() as i32)
}

/// Whether `w` is `word` with two letters next to each other swapped.
fn swapped(word: &[char], w: &[char]) -> bool {
    if word.len() != w.len() {
        return false;
    }
    let off: Vec<usize> = (0..word.len()).filter(|&i| word[i] != w[i]).collect();
    matches!(off[..], [a, b] if b == a + 1 && word[a] == w[b] && word[b] == w[a])
}

/// Whether `a` and `b` differ by one letter: one for another, or one more or fewer.
fn one_edit(a: &[char], b: &[char]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let same = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    match long.len() - short.len() {
        0 => same < short.len() && short[same + 1..] == long[same + 1..],
        1 => short[same..] == long[same + 1..],
        _ => false,
    }
}

/// The entries that match `query`, best first and kept together by group, the groups in
/// the order of their best entries. Commands run lately rank higher. Second, apart, the
/// ones less likely meant than a search: letters spread through them, or a typo for what
/// changes what plays or what's saved.
fn rank(entries: Vec<Entry>, query: &str, recent: &[Command]) -> (Vec<Entry>, Vec<Entry>) {
    let typed = folded(query.trim());
    let mut scored: Vec<(Fit, i32, Entry)> = entries
        .into_iter()
        .filter_map(|e| {
            let (fit, mut score) = fuzzy_score(query, &format!("{} {}", e.label, e.detail))?;
            // Typed in full, or from its first letter: what it is before what merely holds it.
            // (fzf doubles the first letter, VS Code gives a typed-out label its own tier.)
            let label = folded(&e.label);
            if !typed.is_empty() && label.starts_with(&typed) {
                score += if label == typed { 40 } else { 20 };
            }
            let lately = recent.iter().position(|c| *c == e.cmd).map_or(0, |i| 2 * (RECENT - i) as i32);
            Some((fit, score + lately, e))
        })
        .collect();
    // Stable: a tie keeps the order they're listed in.
    scored.sort_by_key(|&(fit, score, _)| (std::cmp::Reverse(fit), -score));
    let (sure, unsure) = scored.into_iter().partition(|(fit, _, e)| match fit {
        Fit::Close => true,
        Fit::Typo => !matches!(e.cmd, Command::Act(a) if a.changes_things()),
        Fit::Spread => false,
    });
    (grouped(sure), grouped(unsure))
}

/// Kept together by group, the groups in the order of their best entries.
fn grouped(mut scored: Vec<(Fit, i32, Entry)>) -> Vec<Entry> {
    let mut groups = Vec::new();
    for (.., e) in &scored {
        if !groups.contains(&e.group) {
            groups.push(e.group);
        }
    }
    scored.sort_by_key(|(.., e)| groups.iter().position(|g| *g == e.group));
    scored.into_iter().map(|(.., e)| e).collect()
}

/// What it lists for `query`: searching for it comes after what it surely means, and before
/// what it may only look like. Enter searches for "nxet" or "muse", and Down picks Next song
/// or Music videos.
fn results(entries: Vec<Entry>, query: &str, recent: &[Command]) -> Vec<Entry> {
    let (mut list, unsure) = rank(entries, query, recent);
    let query = query.trim();
    if !query.is_empty() {
        let label = tr!("palette-search-for", query = query);
        list.push(Entry { cmd: Command::Search(query.to_owned()), group: Group::Search, label, detail: "", glyph: icon::SEARCH, cover: Vec::new() });
    }
    list.extend(unsure);
    list
}

fn matches_for<'a>(cache: &'a mut Option<Matches>, entries: Vec<Entry>, query: &str, recent: &[Command]) -> &'a [Entry] {
    if let Some(m) = cache && m.entries == entries {
        if m.query != query || m.recent != recent {
            m.ranked = results(entries, query, recent);
            query.clone_into(&mut m.query);
            recent.clone_into(&mut m.recent);
        }
    } else {
        let ranked = results(entries.clone(), query, recent);
        *cache = Some(Matches { entries, query: query.to_owned(), recent: recent.to_vec(), ranked });
    }
    &cache.as_ref().unwrap().ranked
}

pub(super) fn show(app: &mut App, ctx: &egui::Context) {
    if !app.palette.open {
        app.palette.cache = None;
        return;
    }
    let all = entries(app);
    let protect_unlike = app.heard_liked() && app.rating_settings.confirm_unlike;
    let playing_id = app.playing_id().unwrap_or_default().to_owned();
    let unlike_target = egui::Id::unique((app.playing_id(), app.generation));
    let palette_frost = app
        .look()
        .app
        .glass
        .dialog
        .map_or([8.0, 1.62, 1.05], |[b, s, c]| [b.min(8.0), s.max(1.72), c]);
    let p = &mut app.palette;
    let (up, down, enter, esc, enter_started) = std::mem::take(&mut p.keys);
    let screen = ctx.content_rect();
    let frosted = crate::shader::glass_ready();
    let palette_radius: u8 = 24;
    let pop = notes::popover_open(ctx, id());
    let pop_clamped = pop.clamp(0.0, 1.0);
    let drop_y = (1.0 - pop) * -14.0;
    let area = egui::Modal::default_area(id()).anchor(Align2::CENTER_TOP, vec2(0.0, (screen.height() * 0.12).max(24.0) + drop_y));
    if let Some(last) = ctx.memory(|m| m.area_rect(id())) {
        let layer = egui::LayerId::new(egui::Order::Foreground, id());
        let c = last.center().to_vec2();
        let scale = (0.93 + 0.07 * pop).clamp(0.90, 1.05);
        ctx.set_transform_layer(
            layer,
            egui::emath::TSTransform::from_translation(c)
                * egui::emath::TSTransform::from_scaling(scale)
                * egui::emath::TSTransform::from_translation(-c),
        );
    }
    let modal = egui::Modal::new(id()).area(area).frame(egui::Frame::NONE).backdrop_color(theme::shade((if frosted { 0.12 } else { 0.42 }) * pop_clamped)).show(ctx, |ui| {
        ui.multiply_opacity(pop_clamped);
        if let Some(last) = ctx.memory(|m| m.area_rect(id()))
            && frosted
        {
            crate::shader::frost(ui.painter(), last, crate::shader::Frost { look: palette_frost, radius: palette_radius as f32, opacity: pop_clamped, fade: 0.0 });
        }
        let surface = if frosted {
            let fill = if theme::light() {
                theme::with_alpha(egui::Color32::from_rgb(248, 248, 252), 0.80)
            } else {
                theme::with_alpha(egui::Color32::from_rgb(12, 11, 18), 0.74)
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::NONE)
                .corner_radius(egui::CornerRadius::same(palette_radius))
                .shadow(egui::epaint::Shadow { offset: [0, 18], blur: 56, spread: 0, color: theme::shade(if theme::light() { 0.14 } else { 0.34 }) })
        } else {
            notes::surface()
        };
        let frame_resp = surface.show(ui, |ui| {
        ui.set_width(560.0_f32.min(screen.width() - 32.0));
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
        widgets::icon_at(ui, pos2(rect.left() + 24.0, rect.center().y), icon::SEARCH, 17.0, theme::text_dim());
        let inner = Rect::from_min_max(pos2(rect.left() + 46.0, rect.top()), pos2(rect.right() - 18.0, rect.bottom()));
        let edit = ui.put(
            inner,
            egui::TextEdit::singleline(&mut p.query)
                .hint_text(RichText::new(crate::tr!("palette-search")).color(theme::text_faint()))
                .font(theme::regular(16.0))
                .frame(egui::Frame::NONE)
                .align(Align2::LEFT_CENTER)
                .desired_width(inner.width()),
        );
        // The one text box while it's open: Ctrl+F's search box doesn't keep it. Only
        // when it's lost, as asking breaks off typing with an IME.
        if !edit.has_focus() {
            edit.request_focus();
        }
        // From the top on opening and as the query changes.
        let top = std::mem::take(&mut p.fresh) || edit.changed();
        if top {
            p.selected = 0;
        }
        // Ranked after the text box takes this frame's typing: Enter runs what's shown.
        let list = matches_for(&mut p.cache, all, &p.query, &p.recent);
        let n = list.len();
        p.selected = p.selected.min(n.saturating_sub(1));
        if n > 0 && down {
            p.selected = (p.selected + 1) % n;
        }
        if n > 0 && up {
            p.selected = (p.selected + n - 1) % n;
        }
        let mut run = enter.then_some(p.selected).filter(|_| n > 0);
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(line, 0.0, theme::glass(0.05));
        let mut chosen = None;
        // Never empty: a blank query lists everything, any other searches for itself too.
        egui::Frame::new().inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
            // Its full height asked for, then shrunk to the list: else it could only shrink, as
            // the modal offers just the room it took the frame before.
            let max = (screen.height() * 0.6).min(420.0);
            let mut scroll = egui::ScrollArea::vertical().max_height(max).min_scrolled_height(max).auto_shrink([false, true]);
            if top {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            scroll.show(ui, |ui| {
                let mut group = None;
                for (i, e) in list.iter().enumerate() {
                    if group != Some(e.group) {
                        group = Some(e.group);
                        heading(ui, e.group.label());
                    }
                    let like = e.cmd == Command::Act(Act::Like);
                    let unlike = protect_unlike && like;
                    if unlike && run == Some(i) {
                        run = None;
                    }
                    let selected = i == p.selected;
                    let (resp, activate, hint) = row(ui, e, selected, unlike.then_some(unlike_target), selected.then_some(enter_started));
                    if like {
                        super::ratings::likes_tip(&resp, &playing_id, None, hint);
                    }
                    if i == p.selected {
                        chosen = Some(resp.id);
                        if up || down {
                            resp.scroll_to_me(None);
                        }
                    }
                    // Hovering picks a row only when the pointer moves: not when the
                    // list scrolls under it from the keys.
                    if resp.hovered() && moved {
                        p.selected = i;
                    }
                    if activate {
                        run = Some(i);
                    }
                }
            });
        });
        (edit.id, chosen, run.and_then(|i| list.get(i).map(|e| e.cmd.clone())))
        });
        if frosted {
            theme::liquid_sheen_rect(ui.painter(), frame_resp.response.rect, palette_radius as f32, !theme::light(), 0.45);
        }
        frame_resp.inner
    });
    // Screen readers hear the row picked with the arrows, while the text box keeps the focus.
    let (edit, chosen, run) = modal.inner;
    ctx.accesskit_node_builder(edit, |node| {
        node.set_label(crate::tr!("palette-title"));
        if let Some(row) = chosen {
            node.set_active_descendant(row.accesskit_id());
        }
    });
    if esc || modal.backdrop_response.clicked() {
        app.palette.open = false;
    }
    let Some(cmd) = run else { return };
    let p = &mut app.palette;
    p.open = false;
    if !matches!(cmd, Command::Search(_)) {
        p.recent.retain(|c| *c != cmd);
        p.recent.insert(0, cmd.clone());
        p.recent.truncate(RECENT);
    }
    run_command(app, ctx, cmd);
    ctx.request_repaint();
}

fn heading(ui: &mut Ui, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().text(pos2(rect.left() + 10.0, rect.bottom() - 7.0), Align2::LEFT_BOTTOM, crate::i18n::upper(label), theme::semibold(11.0), theme::text_faint());
}

/// Its response, whether it was picked, and whether "hold to remove" shows over it.
fn row(ui: &mut Ui, e: &Entry, selected: bool, unlike: Option<egui::Id>, enter_pressed: Option<bool>) -> (egui::Response, bool, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let name = [e.label.as_str(), e.detail, e.group.label()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &name));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return (resp, false, false);
    }
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.1);
    if s > 0.0 {
        ui.painter().rect_filled(rect, theme::corner(8.0), theme::glass(0.10 * s));
    }
    let mid = rect.center().y;
    let at = pos2(rect.left() + 20.0, mid);
    let gesture = unlike.map(|target| super::ratings::like_gesture(ui, &resp, target, true, enter_pressed));
    if let Some(gesture) = &gesture {
        let color = theme::lerp_color(theme::text_dim(), theme::text(), s);
        super::ratings::unlike_heart(ui, at, 16.0, 1.0, color, color, gesture.progress);
        if gesture.hint {
            super::ratings::unlike_hint(ui, &resp);
        }
    } else if e.cover.is_empty() {
        widgets::icon_at(ui, at, e.glyph, 16.0, theme::lerp_color(theme::text_dim(), theme::text(), s));
    } else {
        // The sidebar's corners, scaled to this smaller cover.
        widgets::paint_cover(ui, Rect::from_center_size(at, Vec2::splat(26.0)), &e.cover, theme::thumb_radius() * 26.0 / 36.0, 1.0);
    }
    let detail_w = if e.detail.is_empty() {
        0.0
    } else {
        ui.painter().text(pos2(rect.right() - 12.0, mid), Align2::RIGHT_CENTER, e.detail, theme::regular(12.5), theme::text_faint()).width() + 16.0
    };
    let x = rect.left() + 42.0;
    let g = widgets::galley(ui, &e.label, theme::regular(14.0), theme::text(), rect.right() - 12.0 - detail_w - x);
    let pos = pos2(x, mid - g.size().y / 2.0);
    widgets::galley_tipped(ui, pos, g, theme::text(), &e.label);
    let hint = gesture.as_ref().is_some_and(|gesture| gesture.hint);
    let activated = gesture.map_or_else(|| resp.clicked(), |gesture| gesture.activate);
    (resp, activated, hint)
}

/// Does what it says, the way its button or key does.
fn run_command(app: &mut App, ctx: &egui::Context, cmd: Command) {
    // Full screen covers the pages: out of it first, as Esc would.
    let to_page = matches!(cmd, Command::Go(_) | Command::Setting(..) | Command::Open(_) | Command::Search(_) | Command::Act(Act::Album | Act::Artist))
        || (cmd == Command::Act(Act::Jam) && !app.jam.active());
    if to_page && app.fullscreen {
        app.set_fullscreen(ctx, false);
    }
    match cmd {
        Command::Go(page) => app.actions.push(Action::Go(page)),
        Command::NowPlaying => app.actions.push(Action::OpenNowPlaying(true)),
        Command::Setting(tab, name) => {
            // Going there clears Settings' search, so this comes after.
            app.go(Page::Settings);
            app.settings_tab = tab;
            app.settings_page = true;
            if name != tab.label() {
                app.settings_query = name.to_owned();
            }
        }
        Command::Open(target) => app.actions.push(Action::Open(target)),
        Command::Search(q) => app.actions.push(match crate::link::parse(&q) {
            Some(link) => Action::OpenLink(link, false),
            None => Action::Go(Page::Search(q)),
        }),
        Command::Act(a) => match a {
            Act::TogglePlay => app.actions.push(Action::TogglePlay),
            Act::Next => app.next(),
            Act::Prev => app.prev(),
            Act::Shuffle => app.toggle_shuffle(),
            Act::Repeat => app.queue.repeat = app.queue.repeat.next(),
            Act::Like => {
                if let Some(action) = app.heard_like_action(!app.heard_liked()) {
                    app.actions.push(action);
                }
            }
            Act::Lyrics => app.toggle_lyrics(),
            Act::Queue => app.toggle_queue(),
            Act::Mini => app.actions.push(Action::Mini(!app.mini.target())),
            Act::FullScreen => {
                app.set_np_open(true);
                app.toggle_fullscreen(ctx);
            }
            Act::Jam if app.jam.active() => jam::leave(app),
            Act::Jam => {
                jam::start(app);
                // Its code and link are there, to share.
                app.actions.push(Action::Go(Page::Jam));
            }
            Act::NewPlaylist => app.actions.push(Action::NewPlaylist(Vec::new())),
            Act::Recognize => super::recognize::start(app),
            Act::AddToPlaylist | Act::Dislike | Act::Artist | Act::Album | Act::CopyLink | Act::SongInfo | Act::Download | Act::Radio => {
                // The song playing now: another may have started since the palette opened.
                let Some(t) = app.playing_track().cloned() else { return };
                let disliked = app.heard_disliked();
                let file = SongFile::of(&t);
                if let Some(action) = song_action(a, t, app.logged_in, disliked, file) {
                    app.actions.push(action);
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(group: Group, label: &str) -> Entry {
        Entry { cmd: Command::Search(label.to_owned()), group, label: label.to_owned(), detail: "", glyph: icon::PLAY, cover: Vec::new() }
    }

    fn labels(list: &[Entry]) -> Vec<&str> {
        list.iter().map(|e| e.label.as_str()).collect()
    }

    #[test]
    fn sections_are_in_settings() {
        // A renamed section would else turn into a plain search for its old name.
        let code = [include_str!("pages.rs"), include_str!("hotkeys.rs"), include_str!("transfer.rs"), include_str!("presence.rs")]
            .concat()
            .replace("crate::", "");
        // A section's title, written out or by its message's id.
        let titled = |name: &str| {
            code.contains(&format!("(ui, \"{name}\""))
                || code.match_indices("(ui, tr!(\"").any(|(i, _)| {
                    let rest = &code[i + 10..];
                    let id = &rest[..rest.find('"').unwrap_or(0)];
                    crate::i18n::text(Box::leak(id.to_owned().into_boxed_str())) == name
                })
        };
        // Every tab is listed as itself, so running it opens the tab.
        for tab in SettingsTab::ALL {
            assert!(sections().iter().any(|&(name, t)| t == tab && name == tab.label()), "{:?} isn't listed as its own tab", tab.label());
        }
        for (name, tab) in sections().into_iter().filter(|(name, tab)| *name != tab.label()) {
            assert!(titled(name), "no section titled {name:?} in {:?}", tab.label());
        }
    }

    #[test]
    fn matches_letters_in_order() {
        assert!(fuzzy_score("nxt", "Next song").is_some());
        assert!(fuzzy_score("NEXT", "next song").is_some());
        assert_eq!(fuzzy_score("txn", "Next song"), None, "out of order");
        assert_eq!(fuzzy_score("nexts", "Next"), None, "a letter too many");
        assert_eq!(fuzzy_score("", "anything"), Some((Fit::Close, 0)), "nothing typed matches everything");
    }

    #[test]
    fn every_word_in_any_order() {
        assert!(fuzzy_score("song next", "Next song").is_some());
        assert_eq!(fuzzy_score("next radio", "Next song"), None);
    }

    #[test]
    fn word_starts_and_runs_count_more() {
        assert!(fuzzy_score("pl", "Playlists") > fuzzy_score("pl", "Apple"), "a word's start over its middle");
        assert!(fuzzy_score("mu", "Music") > fuzzy_score("mu", "Mini player menu"), "together over apart");
        assert!(fuzzy_score("lib", "Library") > fuzzy_score("lib", "Public library"), "the start of it all over a later word");
        // From the best place, not the first one the letter is at.
        assert_eq!(fuzzy_score("pla", "Apple Playlist"), fuzzy_score("pla", "x Playlist"));
    }

    #[test]
    fn groups_go_by_their_best_match() {
        let list = vec![entry(Group::Pages, "Library › Liked songs"), entry(Group::Settings, "Lyrics"), entry(Group::Actions, "Like this song"), entry(Group::Pages, "Home")];
        assert_eq!(labels(&rank(list, "like", &[]).0), ["Like this song", "Library › Liked songs"]);
    }

    #[test]
    fn ties_keep_the_listed_order() {
        let list = vec![entry(Group::Pages, "Home"), entry(Group::Pages, "Explore"), entry(Group::Actions, "Play"), entry(Group::Pages, "Settings")];
        assert_eq!(labels(&rank(list, "", &[]).0), ["Home", "Explore", "Settings", "Play"]);
    }

    #[test]
    fn recent_ones_rank_higher() {
        let list = || vec![entry(Group::Pages, "Home"), entry(Group::Pages, "Explore"), entry(Group::Actions, "Play"), entry(Group::Actions, "Pause")];
        let recent = [Command::Search("Pause".into()), Command::Search("Explore".into())];
        assert_eq!(labels(&rank(list(), "", &recent).0), ["Pause", "Play", "Explore", "Home"]);
        // A better match still beats one run lately.
        assert_eq!(labels(&rank(list(), "pla", &recent).0)[0], "Play");
    }

    #[test]
    fn the_same_query_follows_recent_commands_and_renamed_entries() {
        let list = |name| vec![entry(Group::Pages, name), entry(Group::Actions, "Pause")];
        let mut cache = None;
        let recent = [Command::Search("Pause".into())];
        assert_eq!(labels(matches_for(&mut cache, list("Home"), "", &[])), ["Home", "Pause"]);
        assert_eq!(labels(matches_for(&mut cache, list("Home"), "", &recent)), ["Pause", "Home"]);
        assert_eq!(labels(matches_for(&mut cache, list("Home"), "ho", &recent))[0], "Home");
        assert_eq!(labels(matches_for(&mut cache, list("House"), "ho", &recent))[0], "House");
    }

    #[test]
    fn a_replacement_playlist_with_the_same_name_runs_its_own_command() {
        let list = |id: &str| {
            let mut e = entry(Group::Playlists, "Morning");
            e.cmd = Command::Open(Target::Playlist(id.to_owned()));
            vec![e]
        };
        let mut cache = None;
        for id in ["old", "old", "new"] {
            let found = matches_for(&mut cache, list(id), "morning", &[]);
            assert!(found[0].cmd == Command::Open(Target::Playlist(id.to_owned())));
        }
    }

    #[test]
    fn accents_are_not_typed() {
        assert!(fuzzy_score("creme brulee", "Crème brûlée").is_some());
        assert!(fuzzy_score("bjork", "Björk").is_some());
        assert!(fuzzy_score("motley crue", "Mötley Crüe").is_some());
        // The marks go as in Find in list, so a language's own letters need no listing: a
        // word of the label's spelling and length is found, not just one that happens to be
        // one key off.
        assert_eq!(folded("Việt Nam"), folded("Viet Nam"));
        assert!(fuzzy_score("viet", "Việt Nam").is_some());
    }

    fn fit(query: &str, text: &str) -> Option<Fit> {
        fuzzy_score(query, text).map(|(fit, _)| fit)
    }

    #[test]
    fn typos_in_long_enough_words() {
        // Two next to each other swapped, from four letters on.
        for (typed, text) in [("paly", "Play"), ("nxet", "Next song"), ("soudn", "Sound"), ("settigns", "Settings"), ("lryics", "Lyrics")] {
            assert_eq!(fit(typed, text), Some(Fit::Typo), "{typed} for {text}");
        }
        // A letter for another, too many or too few, from five.
        for (typed, text) in [("setings", "Settings"), ("lyrcs", "Lyrics"), ("shufle", "Shuffle on"), ("thmes", "Themes"), ("equalizr", "Equalizer")] {
            assert_eq!(fit(typed, text), Some(Fit::Typo), "{typed} for {text}");
        }
        // A short word one letter off is a word of its own.
        for (typed, text) in [("nexz", "Next song"), ("muse", "Mute"), ("luke", "Like song"), ("lake", "Like song"), ("plai", "Play"), ("nextt", "Next song")] {
            assert_eq!(fit(typed, text), None, "{typed} for {text}");
        }
        assert_eq!(fit("plai", "Stay"), None);
    }

    #[test]
    fn as_typed_fits_closer_than_a_typo() {
        assert_eq!(fit("next", "Next song"), Some(Fit::Close));
        assert_eq!(fit("song", "Next song"), Some(Fit::Close), "a word of it");
        assert_eq!(fit("np", "Now playing"), Some(Fit::Close), "its words' first letters");
        assert_eq!(fit("cafe", "Café Tacvba"), Some(Fit::Close), "without the accent");
        assert_eq!(fit("nxt", "Next song"), Some(Fit::Spread), "letters spread out");
        assert_eq!(fit("ana ana", "Banana"), Some(Fit::Spread), "one letter for two words");
        assert_eq!(fit("lryics", "Lyrics timing"), Some(Fit::Typo), "a typo over letters spread out");
        assert!(fuzzy_score("next", "Next song") > fuzzy_score("nxet", "Next song"));
    }

    fn action(label: &str, act: Act) -> Entry {
        Entry { cmd: Command::Act(act), ..entry(Group::Actions, label) }
    }

    #[test]
    fn a_typo_searches_before_it_plays() {
        let list = || {
            vec![
                entry(Group::Settings, "Sound"),
                entry(Group::Settings, "Music videos"),
                entry(Group::Pages, "Settings"),
                action("Play", Act::TogglePlay),
                action("Next song", Act::Next),
                action("Show queue", Act::Queue),
            ]
        };
        let first_two = |query| labels(&results(list(), query, &[])).into_iter().take(2).map(str::to_owned).collect::<Vec<_>>();
        // Typed as it's called, Enter runs it.
        assert_eq!(first_two("next")[0], "Next song");
        // A typo for a page or a setting still goes there.
        assert_eq!(first_two("soudn"), ["Sound", "Search for “soudn”"]);
        assert_eq!(first_two("setings")[0], "Settings");
        // One for what changes the music searches first, with the action right below.
        assert_eq!(first_two("paly"), ["Search for “paly”", "Play"]);
        assert_eq!(first_two("nxet"), ["Search for “nxet”", "Next song"]);
        assert_eq!(first_two("nxt"), ["Search for “nxt”", "Next song"]);
        // Showing the queue changes nothing.
        assert_eq!(first_two("qeueu")[0], "Search for “qeueu”", "two swaps is no match");
        assert_eq!(first_two("shwo")[0], "Show queue");
        assert_eq!(first_two("nexz"), ["Search for “nexz”"]);
        assert_eq!(first_two("next next"), ["Search for “next next”", "Next song"], "one Next for two");
        assert_eq!(first_two("setings setings")[0], "Search for “setings setings”", "one typo for two");
        // Letters spread out are as likely a song's name: "Muse", not Music videos.
        assert_eq!(first_two("muse"), ["Search for “muse”", "Music videos"]);
    }

    #[test]
    fn typed_in_full_it_comes_first() {
        let list = vec![entry(Group::Pages, "Playlists"), entry(Group::Actions, "Play")];
        assert_eq!(labels(&rank(list, "play", &[]).0)[0], "Play");
    }

    fn song(id: &str, album: Option<&str>, artist: Option<&str>) -> Track {
        let link = |name: &str, id: Option<&str>| crate::model::Link { name: name.into(), id: id.map(Into::into) };
        Track {
            id: id.into(),
            title: "Song".into(),
            artists: vec![link("Feat.", None), link("Artist", artist)],
            album: album.map(|id| link("Album", Some(id))),
            ..Default::default()
        }
    }

    fn acts(t: &Track, logged_in: bool, disliked: bool, file: SongFile) -> Vec<Act> {
        song_acts(t, logged_in, disliked, file).into_iter().map(|(a, ..)| a).collect()
    }

    fn act_label(t: &Track, logged_in: bool, disliked: bool, file: SongFile, act: Act) -> Option<&'static str> {
        song_acts(t, logged_in, disliked, file).into_iter().find(|(a, ..)| *a == act).map(|(_, label, _)| label)
    }

    #[test]
    fn a_song_with_everything_has_every_action_in_its_menus_order() {
        let t = song("dQw4w9WgXcQ", Some("MPREb_album"), Some("UCartist"));
        use Act::*;
        assert_eq!(acts(&t, true, false, SongFile::None), [Dislike, AddToPlaylist, CopyLink, Download, Radio, Album, Artist, SongInfo]);
    }

    #[test]
    fn rating_and_playlists_are_for_signed_in_only() {
        let t = song("dQw4w9WgXcQ", Some("MPREb_album"), Some("UCartist"));
        let signed_out = acts(&t, false, false, SongFile::None);
        assert!(!signed_out.contains(&Act::Dislike) && !signed_out.contains(&Act::AddToPlaylist), "listed signed out");
        assert!(signed_out.contains(&Act::CopyLink) && signed_out.contains(&Act::Radio) && signed_out.contains(&Act::Download));
        // And run signed out (signed out since it opened), they do nothing.
        assert!(song_action(Act::Dislike, t.clone(), false, false, SongFile::None).is_none());
        assert!(song_action(Act::Dislike, t.clone(), false, true, SongFile::None).is_none());
        assert!(song_action(Act::AddToPlaylist, t, false, false, SongFile::None).is_none());
    }

    #[test]
    fn dislike_turns_to_remove_dislike() {
        let t = song("dQw4w9WgXcQ", None, None);
        assert_eq!(act_label(&t, true, false, SongFile::None, Act::Dislike), Some("Dislike song"));
        assert_eq!(act_label(&t, true, true, SongFile::None, Act::Dislike), Some("Remove dislike"));
        assert!(matches!(song_action(Act::Dislike, t.clone(), true, false, SongFile::None), Some(Action::Dislike(s)) if s.id == t.id));
        assert!(matches!(song_action(Act::Dislike, t.clone(), true, true, SongFile::None), Some(Action::RemoveDislike(id)) if id == t.id));
    }

    #[test]
    fn download_turns_to_delete_and_a_song_versions_file_has_neither() {
        let t = song("dQw4w9WgXcQ", None, None);
        assert_eq!(act_label(&t, false, false, SongFile::None, Act::Download), Some("Download"));
        assert_eq!(act_label(&t, false, false, SongFile::Own, Act::Download), Some("Delete from downloads folder"));
        assert_eq!(act_label(&t, false, false, SongFile::Other, Act::Download), None);
        assert!(matches!(song_action(Act::Download, t.clone(), false, false, SongFile::None), Some(Action::Download(s)) if s.id == t.id));
        assert!(matches!(song_action(Act::Download, t.clone(), false, false, SongFile::Own), Some(Action::DeleteDownload(s)) if s.id == t.id));
        // Its music video's: kept under the song version's id, so not deleted from here.
        assert!(song_action(Act::Download, t, false, false, SongFile::Other).is_none());
    }

    #[test]
    fn album_and_artist_only_with_somewhere_to_go() {
        let none = song("dQw4w9WgXcQ", None, None);
        let listed = acts(&none, true, false, SongFile::None);
        assert!(!listed.contains(&Act::Album) && !listed.contains(&Act::Artist));
        assert!(song_action(Act::Album, none.clone(), true, false, SongFile::None).is_none());
        assert!(song_action(Act::Artist, none, true, false, SongFile::None).is_none());
        // An album named with no id to open has none either.
        let mut nameless = song("dQw4w9WgXcQ", None, None);
        nameless.album = Some(crate::model::Link { name: "Album".into(), id: None });
        assert!(!acts(&nameless, true, false, SongFile::None).contains(&Act::Album));
        // The first artist with a page, as the menu goes.
        let t = song("dQw4w9WgXcQ", Some("MPREb_album"), Some("UCartist"));
        assert!(matches!(song_action(Act::Album, t.clone(), true, false, SongFile::None), Some(Action::Open(Target::Album(id))) if id == "MPREb_album"));
        assert!(matches!(song_action(Act::Artist, t, true, false, SongFile::None), Some(Action::Open(Target::Artist(id))) if id == "UCartist"));
    }

    #[test]
    fn song_info_only_for_a_youtube_song() {
        // An upload's or an episode's id isn't one of a video.
        for id in ["t_upload_entity_id", "episode-of-a-feed"] {
            let t = song(id, None, None);
            assert!(!acts(&t, true, false, SongFile::None).contains(&Act::SongInfo), "{id}");
            assert!(song_action(Act::SongInfo, t, true, false, SongFile::None).is_none(), "{id}");
        }
        let t = song("dQw4w9WgXcQ", None, None);
        assert!(matches!(song_action(Act::SongInfo, t, true, false, SongFile::None), Some(Action::SongInfo(s)) if s.id == "dQw4w9WgXcQ"));
    }

    #[test]
    fn the_rest_do_what_their_menu_items_do() {
        let t = song("dQw4w9WgXcQ", None, None);
        let run = |act| song_action(act, t.clone(), true, false, SongFile::None);
        assert!(matches!(run(Act::AddToPlaylist), Some(Action::AddToPlaylist(v)) if v.len() == 1 && v[0].id == t.id));
        assert!(matches!(run(Act::CopyLink), Some(Action::Share(Target::Song(s))) if s.id == t.id));
        assert!(matches!(run(Act::Radio), Some(Action::Radio(s)) if s.id == t.id));
        // Not the song's: run elsewhere.
        for act in [Act::TogglePlay, Act::Next, Act::Like, Act::Lyrics, Act::NewPlaylist, Act::Recognize] {
            assert!(run(act).is_none());
        }
    }

    #[test]
    fn what_changes_things_needs_typing_out() {
        for a in [Act::Dislike, Act::Download, Act::Radio] {
            assert!(a.changes_things());
        }
        for a in [Act::AddToPlaylist, Act::Artist, Act::Album, Act::CopyLink, Act::SongInfo] {
            assert!(!a.changes_things());
        }
        let list = || {
            let t = song("dQw4w9WgXcQ", Some("MPREb_album"), Some("UCartist"));
            song_acts(&t, true, false, SongFile::Own).into_iter().map(|(a, label, _)| action(label, a)).collect::<Vec<_>>()
        };
        let first = |query| labels(&results(list(), query, &[])).first().map(|s| (*s).to_owned());
        assert_eq!(first("dislike").as_deref(), Some("Dislike song"));
        assert_eq!(first("radio").as_deref(), Some("Start radio"));
        // A typo for one searches first; for one that only shows something, Enter goes there.
        assert_eq!(first("dislkie").as_deref(), Some("Search for “dislkie”"));
        assert_eq!(first("raido").as_deref(), Some("Search for “raido”"));
        assert_eq!(first("artsit").as_deref(), Some("Go to artist"));
        assert_eq!(first("albmu").as_deref(), Some("Go to album"));
    }

    #[test]
    fn each_song_action_has_its_own_label() {
        let t = song("dQw4w9WgXcQ", Some("MPREb_album"), Some("UCartist"));
        for (disliked, file) in [(false, SongFile::None), (true, SongFile::Own)] {
            let list = song_acts(&t, true, disliked, file);
            let mut names: Vec<_> = list.iter().map(|(_, label, _)| *label).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), list.len(), "{names:?}");
        }
    }

    #[test]
    fn word_starts_typed_together() {
        assert!(fuzzy_score("np", "Now playing").is_some());
        assert!(fuzzy_score("ls", "Liked songs").is_some());
        // The starts typed together beat the same letters scattered through the words.
        assert!(fuzzy_score("np", "Now playing") > fuzzy_score("pn", "Now playing"));
        assert_eq!(fuzzy_score("npz", "Now playing"), None, "a letter it doesn't have");
    }
}
