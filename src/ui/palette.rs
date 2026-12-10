//! The command palette (Ctrl+K, Cmd+K on macOS): pages, settings, playlists and actions,
//! found by typing a few letters of them.

use egui::{Align2, Key, Modifiers, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};

use crate::model::{Target, Thumb};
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
    /// What's been run from it, kept from one run of the app to the next.
    pub(super) usage: Usage,
}

/// The commands run from it, most recent first: one entry per command, its key and how many
/// times it's been run. Saved with the other settings as `palette_usage`.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Usage {
    #[serde(default)]
    used: Vec<(String, u32)>,
}

impl Usage {
    /// How many it keeps: the handful that rank higher, and older ones for how often they ran.
    const KEPT: usize = 32;

    /// How much higher the command of its own key ranks above an equal match. Lately as it was
    /// when only this run counted (16 down to 2); how often adds up to 12 more, so one run over
    /// and over keeps its place above the ones run once.
    fn score(&self, key: &str) -> i32 {
        let Some(i) = self.used.iter().take(RECENT).position(|(k, _)| k == key) else { return 0 };
        2 * (RECENT - i) as i32 + 3 * self.count(key).min(4) as i32
    }

    fn count(&self, key: &str) -> u32 {
        self.used.iter().find(|(k, _)| k == key).map_or(0, |(_, c)| *c)
    }

    /// One more time, and first in line.
    fn record(&mut self, key: &str) {
        if key.is_empty() {
            return;
        }
        let count = self.count(key).saturating_add(1);
        self.used.retain(|(k, _)| k != key);
        self.used.insert(0, (key.to_owned(), count));
        self.used.truncate(Self::KEPT);
    }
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

#[derive(Clone, Copy, PartialEq)]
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

struct Entry {
    /// Its name in `palette_usage`, the same across runs and languages; empty for a search.
    key: String,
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
fn sections() -> [(&'static str, SettingsTab); 30] {
    use SettingsTab::*;
    let mut all = [("", Account); 30];
    // Each category as itself, then the sections that aren't named as theirs.
    for (slot, tab) in all.iter_mut().zip(SettingsTab::ALL) {
        *slot = (tab.label(), tab);
    }
    all[18..].copy_from_slice(&[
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
        (tr!("settings-storage"), Advanced),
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
    let mut add = |group, cmd, key: String, label: &str, detail, glyph| out.push(Entry { key, cmd, group, label: label.to_owned(), detail, glyph, cover: Vec::new() });
    for (_, page) in START_PAGES {
        // Not the account's Library signed out, nor Podcasts hidden.
        if start_page(&page, app.logged_in, app.show_podcasts) == page {
            let glyph = match page {
                Page::Home => icon::HOUSE,
                Page::Explore => icon::COMPASS,
                Page::Library(LibTab::Downloads) => icon::DOWNLOAD,
                _ => icon::LIBRARY,
            };
            let key = page_key(&page);
            let label = super::start_page_label(&page);
            add(Group::Pages, Command::Go(page), key, &label, "", glyph);
        }
    }
    add(Group::Pages, Command::Go(Page::Jam), page_key(&Page::Jam), crate::tr!("nav-listen-together"), "", icon::USERS);
    add(Group::Pages, Command::Go(Page::Transfer), page_key(&Page::Transfer), crate::tr!("transfer-title"), "", icon::UPLOAD);
    add(Group::Pages, Command::Go(Page::Settings), page_key(&Page::Settings), crate::tr!("settings-title"), "", icon::SETTINGS);
    let song = app.current().is_some();
    if song {
        add(Group::Pages, Command::NowPlaying, "now-playing".to_owned(), crate::tr!("ui-now-playing"), "", icon::MUSIC);
    }
    for (i, (name, tab)) in sections().into_iter().enumerate() {
        // By its place in the list rather than its title: the same in every language.
        let key = format!("setting:{i}");
        add(Group::Settings, Command::Setting(tab, name), key, name, if name == tab.label() { "" } else { tab.label() }, icon::SETTINGS);
    }
    let cards = app.library.as_ref().map(|l| l.playlists.as_slice()).or(app.sidebar_cache.as_deref()).unwrap_or_default();
    // Pinned first, as in the sidebar.
    let lists: Vec<_> = super::collections::pinned_first(&app.pinned, cards, 0..cards.len()).into_iter().map(|i| &cards[i]).filter(|c| !matches!(c.target, Target::Song(_))).collect();
    for c in &lists {
        let key = target_key(&c.target);
        add(Group::Playlists, Command::Open(c.target.clone()), key, &c.title, "", icon::LIST_MUSIC);
    }
    let act = |a| Command::Act(a);
    if song {
        let playing = app.playing();
        add(Group::Actions, act(Act::TogglePlay), "act:play-pause".to_owned(), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") }, crate::tr!("settings-space"), if playing { icon::PAUSE } else { icon::PLAY });
        add(Group::Actions, act(Act::Next), "act:next".to_owned(), crate::tr!("player-next-song"), "Ctrl + →", icon::SKIP_FORWARD);
        add(Group::Actions, act(Act::Prev), "act:prev".to_owned(), crate::tr!("player-previous-song"), "Ctrl + ←", icon::SKIP_BACK);
        add(Group::Actions, act(Act::Shuffle), "act:shuffle".to_owned(), if app.queue.shuffled() { crate::tr!("player-shuffle-off") } else { crate::tr!("player-shuffle-on") }, "", icon::SHUFFLE);
        add(Group::Actions, act(Act::Like), "act:like".to_owned(), if app.heard_liked() { crate::tr!("ui-unlike") } else { crate::tr!("ui-like-song") }, "+", icon::HEART);
        add(Group::Actions, act(Act::Lyrics), "act:lyrics".to_owned(), crate::tr!("settings-lyrics-and-now-playing"), "L", icon::MIC_VOCAL);
        let (label, glyph) = if app.fullscreen { (crate::tr!("player-exit-full-screen"), icon::SHRINK) } else { (crate::tr!("player-full-screen"), icon::EXPAND) };
        add(Group::Actions, act(Act::FullScreen), "act:full-screen".to_owned(), label, "F", glyph);
    }
    // What it turns repeat to.
    let (label, glyph) = match app.queue.repeat.next() {
        Repeat::Off => (crate::tr!("player-repeat-off"), icon::REPEAT),
        Repeat::All => (crate::tr!("player-repeat-all"), icon::REPEAT),
        Repeat::One => (crate::tr!("player-repeat-one"), icon::REPEAT_1),
    };
    add(Group::Actions, act(Act::Repeat), "act:repeat".to_owned(), label, "", glyph);
    add(Group::Actions, act(Act::Queue), "act:queue".to_owned(), if app.queue_shown() { crate::tr!("player-hide-queue") } else { crate::tr!("player-show-queue") }, "Q", icon::LIST_MUSIC);
    add(Group::Actions, act(Act::Mini), "act:mini".to_owned(), crate::tr!("settings-mini-player"), "Ctrl + M", icon::PICTURE_IN_PICTURE);
    let jam = match (app.jam.active(), app.jam.is_host()) {
        (false, _) => crate::tr!("jam-start"),
        (true, true) => crate::tr!("jam-end"),
        (true, false) => crate::tr!("jam-leave"),
    };
    add(Group::Actions, act(Act::Jam), "act:jam".to_owned(), jam, "", icon::USERS);
    add(Group::Actions, act(Act::Recognize), "act:recognize".to_owned(), crate::tr!("recognize-song"), crate::tr!("recognize-experimental"), icon::HEADPHONES);
    if app.logged_in {
        add(Group::Actions, act(Act::NewPlaylist), "act:new-playlist".to_owned(), crate::tr!("ui-new-playlist"), "", icon::LIST_PLUS);
    }
    // The playlists' covers, as in the sidebar.
    for (e, c) in out.iter_mut().filter(|e| e.group == Group::Playlists).zip(lists) {
        e.cover = c.thumbs.clone();
    }
    out
}

/// A page's name in `palette_usage`: the same across runs, and languages.
fn page_key(page: &Page) -> String {
    match page {
        Page::Home => "home".to_owned(),
        Page::Explore => "explore".to_owned(),
        Page::Mood(id) => format!("mood:{id}"),
        Page::Library(tab) => format!("library:{tab:?}"),
        Page::Search(q) => format!("search:{q}"),
        Page::Album(id) => format!("album:{id}"),
        Page::Playlist(id) => format!("playlist:{id}"),
        Page::Artist(id) => format!("artist:{id}"),
        Page::Settings => "settings".to_owned(),
        Page::Transfer => "transfer".to_owned(),
        Page::Jam => "jam".to_owned(),
    }
}

/// A card's name in `palette_usage`.
fn target_key(target: &Target) -> String {
    match target {
        Target::Playlist(id) => format!("playlist:{id}"),
        Target::Album(id) => format!("album:{id}"),
        Target::Artist(id) => format!("artist:{id}"),
        Target::Song(track) => format!("song:{}", track.id),
    }
}

/// How well `query` matches `text`, ignoring case: each of its words has its letters in
/// `text` in order, not always together. Higher is better; letters starting a word, and
/// ones together, count for more. `None` is no match.
fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    query.to_lowercase().split_whitespace().try_fold(0, |sum, word| Some(sum + word_score(&word.chars().collect::<Vec<_>>(), &text)?))
}

/// The best of the matches of `word` that start at each place its first letter is.
fn word_score(word: &[char], text: &[char]) -> Option<i32> {
    let starts = text.iter().enumerate().filter(|(_, c)| **c == word[0]).map(|(i, _)| i);
    starts
        .filter_map(|start| {
            let (mut score, mut at, mut last) = (if start == 0 { 4 } else { 0 }, start, None);
            for &c in word {
                let i = at + text[at..].iter().position(|&t| t == c)?;
                score += 1;
                if i == 0 || !text[i - 1].is_alphanumeric() {
                    score += 8;
                }
                if last.is_some_and(|l| l + 1 == i) {
                    score += 6;
                }
                (last, at) = (Some(i), i + 1);
            }
            Some(score)
        })
        .max()
}

/// The entries that match `query`, best first and kept together by group, the groups in
/// the order of their best entries. What's been run from it lately, and how often, ranks higher.
fn rank(entries: Vec<Entry>, query: &str, usage: &Usage) -> Vec<Entry> {
    let mut scored: Vec<(i32, Entry)> = entries
        .into_iter()
        .filter_map(|e| {
            let score = fuzzy_score(query, &format!("{} {}", e.label, e.detail))?;
            Some((score + usage.score(&e.key), e))
        })
        .collect();
    // Stable: a tie keeps the order they're listed in.
    scored.sort_by_key(|(score, _)| -score);
    let mut groups = Vec::new();
    for (_, e) in &scored {
        if !groups.contains(&e.group) {
            groups.push(e.group);
        }
    }
    scored.sort_by_key(|(_, e)| groups.iter().position(|g| *g == e.group));
    scored.into_iter().map(|(_, e)| e).collect()
}

/// What it lists for `query`, with searching for it last.
fn results(entries: Vec<Entry>, query: &str, usage: &Usage) -> Vec<Entry> {
    let mut list = rank(entries, query, usage);
    let query = query.trim();
    if !query.is_empty() {
        let label = tr!("palette-search-for", query = query);
        list.push(Entry { key: String::new(), cmd: Command::Search(query.to_owned()), group: Group::Search, label, detail: "", glyph: icon::SEARCH, cover: Vec::new() });
    }
    list
}

pub(super) fn show(app: &mut App, ctx: &egui::Context) {
    if !app.palette.open {
        return;
    }
    let all = entries(app);
    let protect_unlike = app.heard_liked() && app.rating_settings.confirm_unlike;
    let unlike_target = egui::Id::unique((app.playing_id(), app.generation));
    let p = &mut app.palette;
    let (up, down, enter, esc, enter_started) = std::mem::take(&mut p.keys);
    let screen = ctx.content_rect();
    widgets::modal_extras(ctx, id());
    let area = egui::Modal::default_area(id()).anchor(Align2::CENTER_TOP, vec2(0.0, (screen.height() * 0.12).max(24.0)));
    let modal = egui::Modal::new(id()).area(area).frame(notes::surface()).backdrop_color(theme::shade(0.45)).show(ctx, |ui| {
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
        let list = results(all, &p.query, &p.usage);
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
        ui.painter().rect_filled(line, 0.0, theme::glass(0.08));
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
                    let unlike = protect_unlike && e.cmd == Command::Act(Act::Like);
                    if unlike && run == Some(i) {
                        run = None;
                    }
                    let selected = i == p.selected;
                    let (resp, activate) = row(ui, e, selected, unlike.then_some(unlike_target), selected.then_some(enter_started));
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
        (edit.id, chosen, run.and_then(|i| list.into_iter().nth(i)))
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
    let Some(entry) = run else { return };
    let p = &mut app.palette;
    p.open = false;
    if !matches!(entry.cmd, Command::Search(_)) {
        p.usage.record(&entry.key);
    }
    run_command(app, ctx, entry.cmd);
    ctx.request_repaint();
}

fn heading(ui: &mut Ui, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().text(pos2(rect.left() + 10.0, rect.bottom() - 7.0), Align2::LEFT_BOTTOM, label.to_uppercase(), theme::semibold(11.0), theme::text_faint());
}

fn row(ui: &mut Ui, e: &Entry, selected: bool, unlike: Option<egui::Id>, enter_pressed: Option<bool>) -> (egui::Response, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let name = [e.label.as_str(), e.detail, e.group.label()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &name));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return (resp, false);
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
    let activated = gesture.map_or_else(|| resp.clicked(), |gesture| gesture.activate);
    (resp, activated)
}

/// Does what it says, the way its button or key does.
fn run_command(app: &mut App, ctx: &egui::Context, cmd: Command) {
    // Full screen covers the pages: out of it first, as Esc would.
    let to_page = matches!(cmd, Command::Go(_) | Command::Setting(..) | Command::Open(_) | Command::Search(_))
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
                app.np_open = true;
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
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(group: Group, label: &str) -> Entry {
        Entry { key: String::new(), cmd: Command::Search(label.to_owned()), group, label: label.to_owned(), detail: "", glyph: icon::PLAY, cover: Vec::new() }
    }

    fn keyed(group: Group, label: &str, key: &str) -> Entry {
        Entry { key: key.to_owned(), ..entry(group, label) }
    }

    fn labels(list: &[Entry]) -> Vec<&str> {
        list.iter().map(|e| e.label.as_str()).collect()
    }

    #[test]
    fn sections_are_in_settings() {
        // A renamed section would else turn into a plain search for its old name.
        let code = [include_str!("pages.rs"), include_str!("hotkeys.rs"), include_str!("transfer.rs")]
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
        assert_eq!(fuzzy_score("", "anything"), Some(0), "nothing typed matches everything");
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
        assert_eq!(labels(&rank(list, "like", &Usage::default())), ["Like this song", "Library › Liked songs"]);
    }

    #[test]
    fn ties_keep_the_listed_order() {
        let list = vec![entry(Group::Pages, "Home"), entry(Group::Pages, "Explore"), entry(Group::Actions, "Play"), entry(Group::Pages, "Settings")];
        assert_eq!(labels(&rank(list, "", &Usage::default())), ["Home", "Explore", "Settings", "Play"]);
    }

    #[test]
    fn recent_ones_rank_higher() {
        let list = || vec![keyed(Group::Pages, "Home", "h"), keyed(Group::Pages, "Explore", "e"), keyed(Group::Actions, "Play", "p"), keyed(Group::Actions, "Pause", "s")];
        let mut usage = Usage::default();
        // Most recent last written: Pause ran after Explore.
        usage.record("e");
        usage.record("s");
        assert_eq!(labels(&rank(list(), "", &usage)), ["Pause", "Play", "Explore", "Home"]);
        // A better match still beats one run lately.
        assert_eq!(labels(&rank(list(), "pla", &usage))[0], "Play");
    }

    #[test]
    fn what_ran_before_survives_a_restart() {
        let mut usage = Usage::default();
        usage.record("page:home");
        usage.record("page:home");
        usage.record("act:play");
        let kept: Usage = serde_json::from_str(&serde_json::to_string(&usage).unwrap()).unwrap();
        assert_eq!(kept.count("page:home"), 2);
        assert!(kept.score("page:home") > kept.score("act:play"), "run twice over run once");
    }

    #[test]
    fn one_run_over_and_over_beats_one_run_lately() {
        let mut usage = Usage::default();
        for _ in 0..5 {
            usage.record("act:pause");
        }
        usage.record("act:play");
        assert!(usage.score("act:pause") > usage.score("act:play"), "five times over once");
        // And only what it keeps counts, so the file stays small.
        for i in 0..Usage::KEPT * 2 {
            usage.record(&format!("act:{i}"));
        }
        assert_eq!(usage.used.len(), Usage::KEPT);
    }

    #[test]
    fn only_what_it_can_name_is_kept() {
        // A search isn't a command to offer again: nothing to remember it by.
        let mut usage = Usage::default();
        usage.record("");
        assert!(usage.used.is_empty());
    }
}
