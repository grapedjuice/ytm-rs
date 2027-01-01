//! Themes from outside the app: installed from where they're shared (a link, or a card in
//! Settings › Themes) or from a file, and removed again.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::theme_updates::{Updates, may_ask_unasked};
use super::{App, Dialog};
use crate::preset::{self, InstallError};
use crate::themes_site::{self, Card, FetchError, Page, Sort, Version};

/// A list in Settings is asked for again after this long, while it's on show; sooner
/// when the last answer was none.
const LIST_FOR: Duration = Duration::from_secs(10 * 60);
const LIST_RETRY: Duration = Duration::from_secs(60);
/// A larger file isn't a list kept from the last run (`list_file`).
const LIST_FILE_MAX: u64 = 256 * 1024;
/// In milliseconds, as the site's dates are.
const DAY: u64 = 24 * 60 * 60 * 1000;

/// How long until a list is asked for again: `asked` is how long ago it last was (never,
/// if `None`) and `failed` whether that got no answer. Zero when it's due.
fn due_in(asked: Option<Duration>, failed: bool) -> Duration {
    let every = if failed { LIST_RETRY } else { LIST_FOR };
    asked.map_or(Duration::ZERO, |ago| every.saturating_sub(ago))
}

/// One of the site's lists, as it's known here.
#[derive(Default)]
struct List {
    /// As last heard, in this run or (`read`) before it.
    cards: Vec<Card>,
    read: bool,
    /// When its first page was asked for, whether the answer is still to come, and whether
    /// the last one was none.
    asked: Option<Instant>,
    loading: bool,
    failed: bool,
    /// How many of its pages are in `cards`, whether the site has another, and whether that
    /// one was asked for.
    pages: usize,
    more: bool,
    more_loading: bool,
    /// The pass it was last on show in.
    shown: u64,
}

impl List {
    /// The answer about a page of it, `None` for none. Whether its themes changed.
    /// The first page again, with more of them here, goes before what the others brought:
    /// nothing the listener loaded is lost, and a theme on two of them is listed once.
    fn heard(&mut self, page: usize, answer: Option<Page>) -> bool {
        if page == 0 {
            (self.loading, self.failed) = (false, answer.is_none());
        } else {
            self.more_loading = false;
        }
        let Some(got) = answer else { return false };
        self.read = true;
        let before = std::mem::take(&mut self.cards);
        let (first, rest) = match page {
            0 if self.pages > 1 => (got.cards, before.as_slice()),
            0 => (got.cards, &[][..]),
            _ => (before.clone(), got.cards.as_slice()),
        };
        self.cards = first;
        for card in rest {
            if !self.cards.iter().any(|c| c.slug == card.slug) {
                self.cards.push(card.clone());
            }
        }
        // Whether there's another is for the last page here to say.
        if page + 1 >= self.pages {
            (self.pages, self.more) = (page + 1, got.more);
        }
        self.cards != before
    }

    /// It's on show in this `pass`. Whether its first page may be asked for again: not while
    /// it stays there with more pages loaded, as new themes at its top would move the ones
    /// being looked at.
    fn on_show(&mut self, pass: u64) -> bool {
        let stays = std::mem::replace(&mut self.shown, pass) + 1 >= pass;
        !stays || self.pages <= 1
    }
}

/// When a theme came out, unless the site has it further ahead than a clock set wrong
/// explains.
fn out_since(card: &Card, now: u64) -> Option<u64> {
    card.published.filter(|at| *at <= now + DAY)
}

/// How many of `cards` came out after the newest one `seen`, or in the last week if none was
/// yet, but for the ones installed.
fn count_unseen(cards: &[Card], seen: Option<u64>, now: u64) -> usize {
    let since = seen.unwrap_or(now.saturating_sub(7 * DAY));
    cards.iter().filter(|c| out_since(c, now).is_some_and(|at| at > since) && !preset::is_installed(&c.slug)).count()
}

/// How long ago a theme came out, counted in days by the calendar here, `offset` minutes
/// ahead of UTC. A date still to come is today.
pub(super) fn age(published: u64, now: u64, offset: i32) -> String {
    let day = |at: u64| at.saturating_add_signed(i64::from(offset) * 60_000) / DAY;
    match day(now).saturating_sub(day(published)) {
        0 => crate::tr!("themes-age-today").to_owned(),
        1 => crate::tr!("themes-age-yesterday").to_owned(),
        days @ 2..7 => crate::tr!("themes-age-days", count = days),
        days @ 7..30 => crate::tr!("themes-age-weeks", count = days / 7),
        days @ 30..365 => crate::tr!("themes-age-months", count = days / 30),
        days => crate::tr!("themes-age-years", count = days / 365),
    }
}

/// What came back from a thread or the backend.
pub(super) enum Event {
    /// A theme's file from the site. `show`: it came by a link, so Settings opens on it.
    Downloaded { slug: String, file: Result<String, FetchError>, show: bool },
    /// A page of one of the site's lists.
    Listed { sort: Sort, page: usize, answer: Result<Page, FetchError> },
    /// A theme file picked in Settings.
    Picked(Result<String, Failure>),
    /// The version of every theme on the site.
    Versions(Vec<Version>),
    /// A newer version of an installed theme.
    Updated { slug: String, file: Result<String, FetchError> },
    /// A theme in use that came with the app before.
    Restored { slug: String, file: Result<String, FetchError> },
    /// The path of the picture of an installed theme, asked for on its own (`ask_picture`).
    Picture { slug: String, image: String },
}

pub(super) struct Themes {
    pub(super) tx: crossbeam_channel::Sender<Event>,
    rx: crossbeam_channel::Receiver<Event>,
    /// Being downloaded: asked for again meanwhile, a theme isn't fetched twice.
    installing: HashSet<String>,
    /// The site's lists, by `Sort`, and the one picked in Settings.
    lists: [List; 2],
    pub(super) tab: Sort,
    /// When the newest theme seen in the list of new ones came out, if any was.
    pub(super) new_seen: Option<u64>,
    /// Each installed theme's picture on the site, read once from beside its file.
    images: HashMap<String, Option<String>>,
    /// The themes whose picture was asked for on its own in this run, whatever the answer.
    pub(super) pictures_asked: HashSet<String>,
    /// The theme of a link still to be asked about, once nothing else is open.
    link: Option<String>,
    pub(super) updates: Updates,
}

impl Themes {
    pub(super) fn new(updates: Updates, new_seen: Option<u64>) -> Self {
        Self { updates, new_seen, ..Self::default() }
    }

    /// A link to the theme `slug` came, with `showing` open: the newest is the one asked
    /// about, after the one on screen. That one again changes nothing.
    fn ask_link(&mut self, slug: String, showing: Option<&Dialog>) {
        if !matches!(showing, Some(Dialog::ConfirmTheme(shown)) if *shown == slug) {
            self.link = Some(slug);
        }
    }

    /// Notes the picture of the theme `id`, if it's an installed one.
    fn note_picture(&mut self, dir: &Path, id: &str, image: &str) {
        if preset::is_installed(id) && noted_image(dir, id).as_deref() != Some(image) {
            note_image(dir, id, image);
            self.images.remove(id);
        }
    }

    /// Whether the picture of the installed theme `id`, looked for beside its file, is still to
    /// be asked for: none is noted, the theme is from the site by its `source`, and it wasn't
    /// asked for in this run.
    fn lacks_picture(&self, id: &str, source: &str) -> bool {
        matches!(self.images.get(id), Some(None)) && themes_site::version_of(source, id).is_some() && !self.pictures_asked.contains(id)
    }

    pub(super) fn link_waits(&self) -> bool {
        self.link.is_some()
    }

    /// The waiting link's question, unless something else is `open`.
    pub(super) fn next_question(&mut self, open: bool) -> Option<Dialog> {
        if open { None } else { self.link.take().map(Dialog::ConfirmTheme) }
    }
}

impl Default for Themes {
    fn default() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self { tx, rx, installing: HashSet::new(), lists: Default::default(), tab: Sort::default(), new_seen: None, images: HashMap::new(), pictures_asked: HashSet::new(), link: None, updates: Updates::default() }
    }
}

/// Why a theme wasn't installed, as it's told: one message each (`say`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Failure {
    Unreachable,
    NotFound,
    Newer,
    Invalid,
    Save,
    /// The site has no address yet, so there's nowhere to download from.
    NoSite,
}

impl From<FetchError> for Failure {
    fn from(e: FetchError) -> Self {
        match e {
            FetchError::Unreachable => Failure::Unreachable,
            FetchError::NotFound => Failure::NotFound,
            FetchError::TooLarge => Failure::Invalid,
            FetchError::NoSite => Failure::NoSite,
        }
    }
}

impl Failure {
    /// `None` for a built-in theme's id: that one is picked instead, which is no failure.
    pub(super) fn of(e: &InstallError) -> Option<Failure> {
        match e {
            InstallError::NewerFormat => Some(Failure::Newer),
            InstallError::TooLarge | InstallError::Invalid(_) => Some(Failure::Invalid),
            InstallError::Io(_) => Some(Failure::Save),
            InstallError::BuiltIn => None,
        }
    }

    pub(super) fn say(self) -> &'static str {
        match self {
            Failure::Unreachable => crate::tr!("themes-failed-unreachable"),
            Failure::NotFound => crate::tr!("themes-failed-not-found"),
            Failure::Newer => crate::tr!("themes-failed-newer"),
            Failure::Invalid => crate::tr!("themes-failed-invalid"),
            Failure::Save => crate::tr!("themes-failed-save"),
            Failure::NoSite => crate::tr!("themes-failed-no-site"),
        }
    }
}

/// The id a theme file gives itself, if it's a file with one.
pub(super) fn id_in(json: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Named {
        id: String,
    }
    serde_json::from_str::<Named>(json).ok().map(|n| n.id)
}

/// What a theme link asks before anything is downloaded or changed: its title, its text
/// and its button. `builtin` names the app's own theme of that id, `installed` the
/// installed one the download would replace.
fn link_question(slug: &str, builtin: Option<&str>, installed: Option<&str>) -> (&'static str, String, &'static str) {
    if let Some(name) = builtin {
        return (crate::tr!("dialog-theme-switch-title"), crate::tr!("dialog-theme-switch-body", name = name), crate::tr!("dialog-theme-switch"));
    }
    let mut body = crate::tr!("dialog-theme-link-body", id = slug);
    if let Some(name) = installed {
        body.push_str("\n\n");
        body.push_str(&crate::tr!("dialog-theme-link-replace", name = name));
    }
    (crate::tr!("dialog-theme-link-title"), body, crate::tr!("dialog-theme-link-install"))
}

/// The question for a link to the theme `slug`, by the themes here now.
pub(super) fn theme_link_question(slug: &str) -> (&'static str, String, &'static str) {
    let name = || preset::get(slug).name.as_str();
    link_question(slug, preset::is_builtin(slug).then(name), preset::is_installed(slug).then(name))
}

/// Where an installed theme's picture is noted: not `.json`, which is a theme's own file.
fn image_note(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.meta"))
}

/// The picture noted for an installed theme, if it's one of the site's.
fn noted_image(dir: &Path, id: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Note {
        image: String,
    }
    let note = image_note(dir, id);
    // A note is one short line: anything longer isn't one.
    if std::fs::metadata(&note).ok()?.len() > 1024 {
        return None;
    }
    let image = serde_json::from_str::<Note>(&std::fs::read_to_string(note).ok()?).ok()?.image;
    themes_site::valid_image(&image).then_some(image)
}

fn note_image(dir: &Path, id: &str, image: &str) {
    if let Err(e) = std::fs::write(image_note(dir, id), serde_json::json!({ "image": image }).to_string()) {
        log::warn!("theme {id}: its picture wasn't noted: {e}");
    }
}

/// Where the first page of a list is kept for the next run.
fn list_file(dir: &Path, sort: Sort) -> PathBuf {
    dir.join(match sort {
        Sort::Popular => "theme-gallery.json",
        Sort::New => "theme-gallery-new.json",
    })
}

/// The list as it was kept in `dir`, checked as the site's own answer is.
fn kept_list(dir: &Path, sort: Sort) -> Vec<Card> {
    let file = list_file(dir, sort);
    if std::fs::metadata(&file).map_or(true, |m| m.len() > LIST_FILE_MAX) {
        return Vec::new();
    }
    std::fs::read_to_string(file).map(|text| themes_site::cards(&text)).unwrap_or_default()
}

fn keep_list(dir: &Path, sort: Sort, cards: &[Card]) {
    if let Err(e) = crate::cache::write_atomic(&list_file(dir, sort), themes_site::cards_json(cards).as_bytes()) {
        log::warn!("themes: the list wasn't kept: {e}");
    }
}

/// A theme file picked from disk, read if it's no larger than a theme may be.
fn read_theme_file(path: &Path) -> Result<String, Failure> {
    let unread = |e: std::io::Error| {
        log::warn!("theme file {}: {e}", path.display());
        Failure::Invalid
    };
    if std::fs::metadata(path).map_err(unread)?.len() > preset::MAX_THEME_BYTES as u64 {
        log::warn!("theme file {}: too large", path.display());
        return Err(Failure::Invalid);
    }
    std::fs::read_to_string(path).map(|text| text.trim_start_matches('\u{feff}').to_owned()).map_err(unread)
}

impl App {
    pub(super) fn themes_dir(&self) -> PathBuf {
        preset::themes_dir(self.backend.data_dir())
    }

    /// Changes the theme, as a click on its card in Settings does.
    pub(super) fn set_theme(&mut self, id: &str) {
        let id = preset::current_id(id);
        if self.theme_id == id {
            return;
        }
        self.theme_id = id.to_owned();
        // The blur is baked into the art when it arrives: the same song needs it again.
        self.art_key = None;
        self.request_art();
    }

    /// Settings › Themes, for a theme that came by a link. Not over the full-screen player.
    fn show_themes(&mut self) {
        if self.fullscreen {
            return;
        }
        self.go(super::Page::Settings);
        self.settings_tab = super::pages::SettingsTab::Themes;
        self.settings_page = true;
    }

    /// Installs the shared theme `slug` and changes to it: downloaded again if it's here
    /// already, which is how a newer version of it arrives. A built-in theme's id only
    /// picks that theme. `show`: asked for by a link, not from Settings.
    pub(super) fn install_theme(&mut self, slug: String, show: bool) {
        if preset::is_builtin(&slug) {
            self.set_theme(&slug);
            self.toast(crate::tr!("themes-applied", name = preset::get(&slug).name.as_str()));
            if show {
                self.show_themes();
            }
            return;
        }
        // Nowhere to download it from: said, and nothing is asked.
        if themes_site::base().is_none() {
            self.toast(Failure::NoSite.say());
            return;
        }
        if !self.themes.installing.insert(slug.clone()) {
            return;
        }
        log::info!("themes: installing {slug}");
        let (tx, backend) = (self.themes.tx.clone(), self.backend.clone());
        self.backend.spawn(async move {
            let file = themes_site::download(&slug, false).await;
            let _ = tx.send(Event::Downloaded { slug, file, show });
            backend.wake();
        });
    }

    /// A theme by a link, from outside the app or pasted in search: asked about first, as it
    /// downloads a theme and changes to it. Whatever is open stays, and the question waits
    /// for it to close (`draw_dialog`). With nowhere to download from, that's said and
    /// nothing is asked.
    pub(super) fn ask_theme_link(&mut self, slug: String) {
        if !preset::is_builtin(&slug) && themes_site::base().is_none() {
            return self.install_theme(slug, true);
        }
        self.themes.ask_link(slug, self.dialog.as_ref());
    }

    /// Removes an installed theme; the app's own takes its place if it was in use.
    pub(super) fn remove_theme(&mut self, id: &str) {
        let name = preset::get(id).name.clone();
        let dir = self.themes_dir();
        if !preset::remove(&dir, id) {
            self.toast(crate::tr!("themes-remove-failed", name = name));
            return;
        }
        let _ = std::fs::remove_file(image_note(&dir, id));
        self.themes.images.remove(id);
        self.themes.pictures_asked.remove(id);
        self.themes.updates.installed_changed();
        if self.theme_id == id {
            self.set_theme(preset::DEFAULT_ID);
        }
        // Its lyrics too: left saved, one the app came with would be fetched again.
        if self.lyric_prefs.look.as_deref() == Some(id) {
            self.lyric_prefs.look = None;
        }
        self.toast(crate::tr!("themes-removed", name = name));
    }

    /// Settings › Themes › Import theme file: picked and read on its own thread.
    pub(super) fn pick_theme_file(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.themes.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().set_title(crate::tr!("themes-import")).add_filter("JSON", &["json"]);
            if let Some(path) = super::picking(|| dialog.pick_file()) {
                let _ = tx.send(Event::Picked(read_theme_file(&path)));
                ctx.request_repaint();
            }
        });
    }

    /// The theme `id` is here now, or is a newer version of itself. In use already, `set_theme`
    /// would see no change, but the cover's blur is baked into the art as the old look had it.
    pub(super) fn theme_replaced(&mut self, id: &str) {
        self.themes.images.remove(id);
        self.themes.updates.installed_changed();
        if self.theme_id == id {
            self.art_key = None;
            self.request_art();
        }
    }

    /// A theme file that arrived: installed and changed to, or said why not. `slug`: the
    /// id it was asked for by, which the file must be for.
    fn install_theme_file(&mut self, json: &str, slug: Option<&str>) -> bool {
        if slug.is_some_and(|slug| id_in(json).as_deref() != Some(slug)) {
            log::warn!("themes: the file for {} is not that theme's", slug.unwrap_or_default());
            self.toast(Failure::Invalid.say());
            return false;
        }
        let dir = self.themes_dir();
        match preset::install(&dir, json) {
            Ok(p) => {
                log::info!("themes: installed {}", p.id);
                // Its picture: from a list at once, or asked for if it's a theme from the site
                // that no list has. One noted before stays until there's an answer.
                if let Some(image) = self.themes.lists.iter().flat_map(|l| &l.cards).find(|c| c.slug == p.id).and_then(|c| c.image.clone()) {
                    note_image(&dir, &p.id, &image);
                } else if slug.is_some() || themes_site::version_of(&p.source, &p.id).is_some() {
                    self.ask_picture(&p.id);
                }
                self.theme_replaced(&p.id);
                self.set_theme(&p.id);
                self.toast(crate::tr!("themes-installed-toast", name = p.name.as_str()));
                true
            }
            Err(e) => {
                log::warn!("themes: not installed: {e:?}");
                match Failure::of(&e) {
                    Some(failure) => self.toast(failure.say()),
                    // A built-in theme's file: that theme is here already.
                    None => {
                        let id = id_in(json).unwrap_or_default();
                        self.set_theme(&id);
                        self.toast(crate::tr!("themes-already-included", name = preset::get(&id).name.as_str()));
                    }
                }
                false
            }
        }
    }

    /// Every frame: what the downloads and the file picker handed over.
    pub(super) fn themes_poll(&mut self) {
        while let Ok(event) = self.themes.rx.try_recv() {
            match event {
                Event::Downloaded { slug, file, show } => {
                    self.themes.installing.remove(&slug);
                    match file {
                        Ok(json) => {
                            if self.install_theme_file(&json, Some(&slug)) && show {
                                self.show_themes();
                            }
                        }
                        Err(e) => {
                            log::warn!("themes: {slug} not downloaded: {e:?}");
                            self.toast(Failure::from(e).say());
                        }
                    }
                }
                Event::Listed { sort, page, answer } => {
                    match &answer {
                        // The pictures of the installed ones among them, which may be newer.
                        Ok(got) => {
                            let dir = self.themes_dir();
                            for (c, image) in got.cards.iter().filter_map(|c| Some((c, c.image.as_deref()?))) {
                                self.themes.note_picture(&dir, &c.slug, image);
                            }
                        }
                        // What was listed before stays; with nothing, that's said.
                        Err(e) => {
                            log::warn!("themes: no list: {e:?}");
                            if page > 0 {
                                self.toast(Failure::from(*e).say());
                            }
                        }
                    }
                    let first = answer.as_ref().ok().filter(|_| page == 0).map(|got| got.cards.clone());
                    let changed = self.themes.lists[sort as usize].heard(page, answer.ok());
                    if let Some(cards) = first.filter(|_| changed) {
                        let dir = self.backend.data_dir().to_owned();
                        std::thread::spawn(move || keep_list(&dir, sort, &cards));
                    }
                }
                Event::Picked(Ok(json)) => {
                    self.install_theme_file(&json, None);
                }
                Event::Picked(Err(failure)) => self.toast(failure.say()),
                Event::Versions(versions) => self.theme_versions(&versions),
                Event::Updated { slug, file } => self.theme_updated(&slug, file),
                Event::Restored { slug, file } => self.theme_restored(&slug, file),
                Event::Picture { slug, image } => {
                    let dir = self.themes_dir();
                    self.themes.note_picture(&dir, &slug, &image);
                }
            }
        }
    }

    /// The themes of the list picked in Settings › Themes, while that's on show. Until there's
    /// an answer it's the list the last run kept. The new ones count as seen once they're
    /// shown; from the other list they're asked about too, for how many there are.
    pub(super) fn site_themes(&mut self, ctx: &egui::Context) -> Vec<Card> {
        let tab = self.themes.tab;
        if self.themes.lists[tab as usize].on_show(ctx.cumulative_pass_nr()) {
            self.ask_list(ctx, tab);
        }
        if tab != Sort::New {
            self.ask_list(ctx, Sort::New);
        }
        let cards = self.site_themes_known(tab);
        if tab == Sort::New {
            let now = crate::unix_ms();
            self.themes.new_seen = cards.iter().filter_map(|c| out_since(c, now)).max().max(self.themes.new_seen);
        }
        cards
    }

    /// Asks for the first page of a list the first time it's wanted, and again every so
    /// often, sooner after no answer.
    fn ask_list(&mut self, ctx: &egui::Context, sort: Sort) {
        let list = &mut self.themes.lists[sort as usize];
        if list.loading {
            return;
        }
        let due = due_in(list.asked.map(|at| at.elapsed()), list.failed);
        if due.is_zero() {
            (list.loading, list.asked) = (true, Some(Instant::now()));
            self.ask_page(sort, 0);
        } else {
            // Left open and idle, it still asks again when that's due.
            ctx.request_repaint_after(due + Duration::from_secs(1));
        }
    }

    fn ask_page(&self, sort: Sort, page: usize) {
        let (tx, backend) = (self.themes.tx.clone(), self.backend.clone());
        self.backend.spawn(async move {
            let _ = tx.send(Event::Listed { sort, page, answer: themes_site::list(sort, page).await });
            backend.wake();
        });
    }

    /// The themes of a list as last heard, without asking.
    pub(super) fn site_themes_known(&mut self, sort: Sort) -> Vec<Card> {
        let list = &mut self.themes.lists[sort as usize];
        if !std::mem::replace(&mut list.read, true) {
            list.cards = kept_list(self.backend.data_dir(), sort);
        }
        list.cards.clone()
    }

    /// How many new themes the listener hasn't seen yet.
    pub(super) fn new_themes_count(&mut self) -> usize {
        count_unseen(&self.site_themes_known(Sort::New), self.themes.new_seen, crate::unix_ms())
    }

    /// Whether an answer about the list picked may still come, rather than having been none.
    pub(super) fn site_themes_coming(&self) -> bool {
        let list = &self.themes.lists[self.themes.tab as usize];
        list.loading || !list.failed
    }

    /// Asks for the list picked again now.
    pub(super) fn retry_site_themes(&mut self) {
        self.themes.lists[self.themes.tab as usize].asked = None;
    }

    /// Whether the list picked goes on past what's here, and if so whether the rest is being
    /// asked for.
    pub(super) fn more_site_themes(&self) -> Option<bool> {
        let list = &self.themes.lists[self.themes.tab as usize];
        list.more.then_some(list.more_loading)
    }

    /// Asks for the next page of the list picked.
    pub(super) fn load_more_site_themes(&mut self) {
        let sort = self.themes.tab;
        let list = &mut self.themes.lists[sort as usize];
        if list.more && !std::mem::replace(&mut list.more_loading, true) {
            let page = list.pages;
            self.ask_page(sort, page);
        }
    }

    /// The address of an installed theme's picture, if one was noted for it. For a theme from
    /// the site without one it's asked for, once in a run.
    pub(super) fn theme_image(&mut self, id: &str) -> Option<String> {
        if !self.themes.images.contains_key(id) {
            let image = noted_image(&self.themes_dir(), id);
            self.themes.images.insert(id.to_owned(), image);
            if may_ask_unasked() && preset::find(id).is_some_and(|p| self.themes.lacks_picture(id, &p.source)) {
                self.ask_picture(id);
            }
        }
        self.themes.images[id].as_deref().and_then(themes_site::image_url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_failure_has_its_own_message() {
        let all = [Failure::Unreachable, Failure::NotFound, Failure::Newer, Failure::Invalid, Failure::Save, Failure::NoSite];
        let said: HashSet<&str> = all.iter().map(|f| f.say()).collect();
        assert_eq!(said.len(), all.len());
        assert!(said.iter().all(|s| !s.is_empty()));
    }

    #[test]
    fn a_theme_link_says_what_it_will_do() {
        let (title, body, button) = link_question("midnight-drive", None, None);
        assert!(body.contains("midnight-drive"), "{body}");
        assert!(!title.is_empty() && !button.is_empty());
        // One installed by that id: said that it goes, and which one.
        let (_, replacing, _) = link_question("midnight-drive", None, Some("Midnight Drive"));
        assert!(replacing.starts_with(&body) && replacing.contains("Midnight Drive"), "{replacing}");
        assert!(!body.contains("Midnight Drive"));
        // The app's own: only picked, nothing downloaded.
        let (switch_title, switch, switch_button) = link_question("classic", Some("Classic"), None);
        assert!(switch.contains("Classic"), "{switch}");
        assert_ne!((switch_title, switch_button), (title, button));
    }

    fn asked_about(dialog: Option<Dialog>) -> Option<String> {
        match dialog? {
            Dialog::ConfirmTheme(slug) => Some(slug),
            _ => None,
        }
    }

    #[test]
    fn a_theme_link_waits_for_what_is_open() {
        let mut themes = Themes::default();
        assert!(!themes.link_waits() && themes.next_question(false).is_none());
        // Nothing open: asked at once, and once.
        themes.ask_link("midnight-drive".into(), None);
        assert_eq!(asked_about(themes.next_question(false)).as_deref(), Some("midnight-drive"));
        assert!(!themes.link_waits() && themes.next_question(false).is_none());
        // Over a dialog: not until it's closed.
        let editing = Dialog::NewPlaylist { title: "Half typed".into(), tracks: Vec::new() };
        themes.ask_link("midnight-drive".into(), Some(&editing));
        assert!(themes.next_question(true).is_none() && themes.link_waits());
        assert_eq!(asked_about(themes.next_question(false)).as_deref(), Some("midnight-drive"));
    }

    #[test]
    fn the_newest_waiting_theme_link_is_asked_about() {
        let mut themes = Themes::default();
        let open = Dialog::Description { title: "t".into(), text: "x".into() };
        themes.ask_link("first".into(), Some(&open));
        themes.ask_link("second".into(), Some(&open));
        assert_eq!(asked_about(themes.next_question(false)).as_deref(), Some("second"));
        assert!(!themes.link_waits());
    }

    #[test]
    fn a_theme_link_waits_for_the_theme_question_showing() {
        let mut themes = Themes::default();
        let showing = Dialog::ConfirmTheme("first".into());
        // The one showing again: nothing more to ask.
        themes.ask_link("first".into(), Some(&showing));
        assert!(!themes.link_waits());
        // Another: after it, and the one showing again doesn't take its place.
        themes.ask_link("second".into(), Some(&showing));
        themes.ask_link("first".into(), Some(&showing));
        assert!(themes.next_question(true).is_none());
        assert_eq!(asked_about(themes.next_question(false)).as_deref(), Some("second"));
    }

    #[test]
    fn failures_by_what_went_wrong() {
        assert_eq!(Failure::from(FetchError::Unreachable), Failure::Unreachable);
        assert_eq!(Failure::from(FetchError::NotFound), Failure::NotFound);
        assert_eq!(Failure::from(FetchError::TooLarge), Failure::Invalid);
        assert_eq!(Failure::from(FetchError::NoSite), Failure::NoSite);
        assert_eq!(Failure::of(&InstallError::NewerFormat), Some(Failure::Newer));
        assert_eq!(Failure::of(&InstallError::TooLarge), Some(Failure::Invalid));
        assert_eq!(Failure::of(&InstallError::Invalid("id".into())), Some(Failure::Invalid));
        assert_eq!(Failure::of(&InstallError::Io("denied".into())), Some(Failure::Save));
        // Not a failure: the built-in theme of that id is picked.
        assert_eq!(Failure::of(&InstallError::BuiltIn), None);
    }

    #[test]
    fn a_list_is_asked_for_again_sooner_after_no_answer() {
        let secs = Duration::from_secs;
        // Never asked: now.
        assert_eq!(due_in(None, false), Duration::ZERO);
        assert_eq!(due_in(None, true), Duration::ZERO);
        // Answered: ten minutes on.
        assert_eq!(due_in(Some(secs(0)), false), LIST_FOR);
        assert_eq!(due_in(Some(secs(90)), false), secs(510));
        assert_eq!(due_in(Some(secs(600)), false), Duration::ZERO);
        // No answer: a minute on, not ten, and not at once.
        assert_eq!(due_in(Some(secs(0)), true), LIST_RETRY);
        assert_eq!(due_in(Some(secs(20)), true), secs(40));
        assert_eq!(due_in(Some(secs(90)), true), Duration::ZERO);
    }

    #[test]
    fn a_list_is_kept_for_the_next_run() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(kept_list(&dir, Sort::Popular).is_empty());
        let card = Card { slug: "midnight-drive".into(), name: "Midnight Drive".into(), owner: "Some One".into(), image: Some("/media/0123456789abcdef0123456789abcdef.webp".into()), downloads: 12, published: Some(1_798_515_650_948) };
        keep_list(&dir, Sort::Popular, std::slice::from_ref(&card));
        assert_eq!(kept_list(&dir, Sort::Popular), std::slice::from_ref(&card));
        // Each list in its own file.
        assert!(kept_list(&dir, Sort::New).is_empty());
        let newer = Card { slug: "newer".into(), ..card.clone() };
        keep_list(&dir, Sort::New, std::slice::from_ref(&newer));
        assert_eq!((kept_list(&dir, Sort::Popular), kept_list(&dir, Sort::New)), (vec![card.clone()], vec![newer]));
        // One kept before the dates were.
        let file = list_file(&dir, Sort::Popular);
        std::fs::write(&file, r#"{ "items": [{ "slug": "midnight-drive", "name": "Midnight Drive", "owner": { "name": "Some One" }, "image": "/media/0123456789abcdef0123456789abcdef.webp", "downloads": 12 }] }"#).unwrap();
        assert_eq!(kept_list(&dir, Sort::Popular), [Card { published: None, ..card }]);
        // Damaged, another version's, too large, or with a picture from elsewhere.
        for bad in ["", "{ \"items\": [{ \"slug\"", "[1, 2]", "{}", "\u{0}\u{0}"] {
            std::fs::write(&file, bad).unwrap();
            assert!(kept_list(&dir, Sort::Popular).is_empty(), "{bad}");
        }
        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert!(kept_list(&dir, Sort::Popular).is_empty());
        std::fs::write(&file, r#"{ "items": [{ "slug": "midnight-drive", "image": "https://evil.example/x.png" }, { "slug": "../x" }] }"#).unwrap();
        assert_eq!(kept_list(&dir, Sort::Popular).iter().map(|c| (c.slug.as_str(), c.image.is_none())).collect::<Vec<_>>(), [("midnight-drive", true)]);
        std::fs::write(&file, format!(r#"{{ "items": [{{ "slug": "midnight-drive" }}], "x": "{}" }}"#, "a".repeat(LIST_FILE_MAX as usize))).unwrap();
        assert!(kept_list(&dir, Sort::Popular).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn card(slug: &str, published: Option<u64>) -> Card {
        Card { slug: slug.into(), name: slug.into(), owner: String::new(), image: None, downloads: 1, published }
    }

    fn page(slugs: &[&str], more: bool) -> Option<Page> {
        Some(Page { cards: slugs.iter().map(|s| card(s, None)).collect(), more })
    }

    fn slugs(list: &List) -> Vec<&str> {
        list.cards.iter().map(|c| c.slug.as_str()).collect()
    }

    #[test]
    fn the_next_page_of_a_list_goes_after_the_last() {
        let mut list = List { loading: true, ..List::default() };
        assert!(list.heard(0, page(&["one", "two"], true)));
        assert_eq!((slugs(&list), list.pages, list.more, list.loading), (vec!["one", "two"], 1, true, false));
        // A theme that moved down a page since isn't there twice.
        list.more_loading = true;
        assert!(list.heard(1, page(&["two", "three"], true)));
        assert_eq!((slugs(&list), list.pages, list.more, list.more_loading), (vec!["one", "two", "three"], 2, true, false));
        // No answer: what's there stays, and it can be asked for again.
        list.more_loading = true;
        assert!(!list.heard(2, None));
        assert_eq!((slugs(&list), list.pages, list.more, list.more_loading), (vec!["one", "two", "three"], 2, true, false));
        assert!(!list.failed);
        // Nothing on it that isn't here, and then the last.
        assert!(!list.heard(2, page(&["one"], true)));
        assert!(list.more);
        assert!(list.heard(3, page(&["four"], false)));
        assert_eq!((slugs(&list), list.pages, list.more), (vec!["one", "two", "three", "four"], 4, false));
    }

    #[test]
    fn the_first_page_again_keeps_the_ones_after_it() {
        let mut list = List::default();
        list.heard(0, page(&["one", "two"], true));
        // On its own, it's the whole list.
        assert!(list.heard(0, page(&["new", "one"], true)));
        assert_eq!(slugs(&list), ["new", "one"]);
        assert!(!list.heard(0, page(&["new", "one"], true)));
        list.heard(1, page(&["two", "three"], false));
        assert!(list.heard(0, page(&["newer", "new"], true)));
        // The end stays the end.
        assert_eq!((slugs(&list), list.pages, list.more), (vec!["newer", "new", "one", "two", "three"], 2, false));
        assert!(!list.heard(0, None));
        assert_eq!((list.cards.len(), list.failed), (5, true));
    }

    #[test]
    fn a_list_with_more_pages_stays_put_while_it_is_on_show() {
        let mut list = List::default();
        assert!(list.on_show(10) && list.on_show(11));
        list.pages = 2;
        assert!(!list.on_show(12) && !list.on_show(13));
        // Away for a while, and back.
        assert!(list.on_show(20));
        assert!(!list.on_show(21));
    }

    #[test]
    fn new_themes_are_counted_until_they_are_seen() {
        let now = 1_798_515_650_948;
        let cards = [card("ahead", Some(now + DAY / 2)), card("today", Some(now)), card("days", Some(now - 6 * DAY)), card("weeks", Some(now - 8 * DAY)), card("undated", None), card("nonsense", Some(u64::MAX))];
        // Never looked: the last week's.
        assert_eq!(count_unseen(&cards, None, now), 3);
        assert_eq!(count_unseen(&cards, Some(now - 9 * DAY), now), 4);
        assert_eq!(count_unseen(&cards, Some(now - 6 * DAY), now), 2);
        assert_eq!(count_unseen(&cards, cards.iter().filter_map(|c| out_since(c, now)).max(), now), 0);
        assert_eq!(count_unseen(&[], None, now), 0);
        // One installed isn't news.
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-unseen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let id = "test-store-unseen";
        preset::install(&dir, &serde_json::json!({ "id": id, "name": "Unseen" }).to_string()).unwrap();
        assert_eq!(count_unseen(&[card(id, Some(now)), card("today", Some(now))], None, now), 1);
        assert!(preset::remove(&dir, id));
        assert_eq!(count_unseen(&[card(id, Some(now)), card("today", Some(now))], None, now), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_themes_age_is_in_days_then_weeks_months_and_years() {
        // Noon, UTC.
        let now = 20_000 * DAY + DAY / 2;
        let ago = |days: u64| age(now - days * DAY, now, 0);
        for (days, said) in [(0, "today"), (1, "yesterday"), (2, "2 days ago"), (6, "6 days ago"), (7, "1 week ago"), (13, "1 week ago"), (14, "2 weeks ago"), (29, "4 weeks ago"), (30, "1 month ago"), (60, "2 months ago"), (364, "12 months ago"), (365, "1 year ago"), (800, "2 years ago")] {
            assert_eq!(ago(days), said, "{days}");
        }
        // By the calendar, here: 13 hours ago was yesterday, but not 13 hours further east.
        let hour = DAY / 24;
        assert_eq!(age(now - 13 * hour, now, 0), "yesterday");
        assert_eq!(age(now - 11 * hour, now, 0), "today");
        assert_eq!(age(now - 13 * hour, now, 11 * 60), "today");
        assert_eq!(age(now - 11 * hour, now, -5 * 60), "yesterday");
        // A clock behind the site's, and nonsense.
        assert_eq!(age(now + 3 * DAY, now, 0), "today");
        assert_eq!(age(u64::MAX, now, 14 * 60), "today");
        assert_eq!(age(1, 0, -12 * 60), "today");
    }

    #[test]
    fn a_picture_is_noted_for_an_installed_theme() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (id, image) = ("test-store-picture", "/media/0123456789abcdef0123456789abcdef.webp");
        let mut themes = Themes::default();
        // Looked for before it came, and removed again before it does.
        themes.images.insert(id.into(), None);
        themes.note_picture(&dir, id, image);
        assert!(noted_image(&dir, id).is_none() && themes.images.contains_key(id));
        preset::install(&dir, &serde_json::json!({ "id": id, "name": "Picture" }).to_string()).unwrap();
        themes.note_picture(&dir, id, image);
        assert_eq!(noted_image(&dir, id).as_deref(), Some(image));
        assert!(!themes.images.contains_key(id));
        // A newer version's takes its place, and is looked for again.
        let newer = "/media/fedcba9876543210fedcba9876543210.jpg";
        themes.images.insert(id.into(), Some(image.into()));
        themes.note_picture(&dir, id, newer);
        assert_eq!(noted_image(&dir, id).as_deref(), Some(newer));
        assert!(!themes.images.contains_key(id));
        assert!(preset::remove(&dir, id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_picture_is_asked_for_once_and_only_of_the_site() {
        let (id, image) = ("midnight-drive", "/media/0123456789abcdef0123456789abcdef.webp");
        let site = "Aeri themes: https://themes.example/theme/midnight-drive v2";
        let mut themes = Themes::default();
        // Not looked for beside its file yet.
        assert!(!themes.lacks_picture(id, site));
        themes.images.insert(id.into(), Some(image.into()));
        assert!(!themes.lacks_picture(id, site));
        themes.images.insert(id.into(), None);
        assert!(themes.lacks_picture(id, site));
        // Not from the site, or another theme's page there.
        for source in ["", "Mine", "Aeri themes: https://themes.example/theme/other v2"] {
            assert!(!themes.lacks_picture(id, source), "{source}");
        }
        // Asked for already, with no answer or none to be had.
        themes.pictures_asked.insert(id.into());
        assert!(!themes.lacks_picture(id, site));
    }

    #[test]
    fn a_files_own_id() {
        assert_eq!(id_in(r##"{ "id": "midnight-drive", "name": "Midnight Drive", "accent": "#00aaff" }"##).as_deref(), Some("midnight-drive"));
        for bad in ["", "[]", "{}", r#"{ "id": 7 }"#, r#"{ "name": "x" }"#] {
            assert_eq!(id_in(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_pictures_note_is_kept_beside_the_theme_and_checked() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(noted_image(&dir, "midnight-drive"), None);
        note_image(&dir, "midnight-drive", "/media/0123456789abcdef0123456789abcdef.webp");
        assert_eq!(noted_image(&dir, "midnight-drive").as_deref(), Some("/media/0123456789abcdef0123456789abcdef.webp"));
        // Not a file the installed themes are read from.
        assert!(image_note(&dir, "midnight-drive").extension().is_some_and(|x| x != "json"));
        // One written by something else is no address to ask.
        for bad in [r#"{ "image": "https://evil.example/x.png" }"#, r#"{ "image": "/media/../x.png" }"#, "{}", "not json"] {
            std::fs::write(image_note(&dir, "midnight-drive"), bad).unwrap();
            assert_eq!(noted_image(&dir, "midnight-drive"), None, "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_theme_file_too_large_is_not_read() {
        let dir = std::env::temp_dir().join(format!("ytm-rs-theme-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (fine, large) = (dir.join("fine.json"), dir.join("large.json"));
        std::fs::write(&fine, "\u{feff}{ \"id\": \"abc\" }").unwrap();
        std::fs::write(&large, " ".repeat(preset::MAX_THEME_BYTES + 1)).unwrap();
        assert_eq!(read_theme_file(&fine).as_deref(), Ok("{ \"id\": \"abc\" }"));
        assert_eq!(read_theme_file(&large), Err(Failure::Invalid));
        assert_eq!(read_theme_file(&dir.join("none.json")), Err(Failure::Invalid));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
