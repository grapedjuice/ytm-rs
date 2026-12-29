//! The Recap page: what was played over a period, from the listening history on this
//! computer (`crate::recap` adds it up). The story and the share cards are `recap_share`.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::Receiver;
use egui::{Align2, Color32, Rect, Sense, Ui, pos2, vec2};

use super::recap_cards::{self as cards, Format, Look};
use super::recap_share::{self as share, Job, Story};
use super::pages::Rows;
use super::widgets::{self, chip, icon_at, pill};
use super::{Action, App, Page};
use crate::i18n::grouped;
use crate::model::{Card, Target, Thumb, Track};
use crate::recap::{Grain, Loader, Period, Request, Scope, Stats};
use crate::theme::{self, icon};

/// How often the page reads the history again while it's open: plays come in as they end.
const FRESH: Duration = Duration::from_secs(30);

pub struct Recap {
    loader: Loader,
    pub(super) period: Period,
    scope: Scope,
    /// The songs always heard to the end, in the top songs' place.
    through: bool,
    pub(super) story: Option<Story>,
    /// The story plays the top song.
    pub(super) story_sound: bool,
    pub(super) studio: bool,
    pub(super) format: Format,
    pub(super) look: Look,
    pub(super) ambient: Ambient,
    /// The covers' colors, for the story and the share cards.
    pub(super) tints: cards::Tints,
    /// Covers whose colors are being worked out, off the UI thread.
    pub(super) tinting: Option<Receiver<(String, Color32)>>,
    pub(super) job: Option<Job>,
    /// The period and scope on show, and since when: the bars rise as they change.
    since: Option<(Period, Scope, f64)>,
}

impl Recap {
    pub fn new(data_dir: &std::path::Path) -> Self {
        Self {
            loader: Loader::new(data_dir),
            period: Period::Month,
            scope: Scope::Account,
            through: false,
            story: None,
            story_sound: true,
            studio: false,
            format: Format::Discord,
            look: Look::Cover,
            ambient: Ambient::default(),
            tints: cards::Tints::new(),
            tinting: None,
            job: None,
            since: None,
        }
    }

    pub(super) fn stats(&self) -> Option<Arc<Stats>> {
        self.loader.stats.clone()
    }

    /// The listening history was cleared.
    pub(super) fn forget(&mut self) {
        self.loader.forget();
        self.story = None;
        self.studio = false;
    }
}

/// The lead cover's color.
#[derive(Default)]
pub struct Ambient {
    url: Option<String>,
    rx: Option<Receiver<Option<Color32>>>,
    /// Known, or not to be had.
    done: bool,
    pub accent: Option<Color32>,
}

impl Ambient {
    fn update(&mut self, ctx: &egui::Context, url: Option<&str>) {
        if self.url.as_deref() != url {
            // The last color stays until the new one is known, or the page would flash gray.
            *self = Self { url: url.map(str::to_owned), accent: self.accent.filter(|_| url.is_some()), ..Self::default() };
        }
        let Some(url) = url else { return };
        if self.rx.is_none() && !self.done {
            match ctx.try_load_bytes(&cover_url(url)) {
                Ok(egui::load::BytesPoll::Ready { bytes, .. }) => {
                    let (tx, rx) = crossbeam_channel::bounded(1);
                    let bytes: Arc<[u8]> = Arc::from(&*bytes);
                    let ctx = ctx.clone();
                    let spawned = std::thread::Builder::new().name("recap-art".into()).spawn(move || {
                        let _ = tx.send(crate::art::process(&bytes).ok().map(|a| a.accent));
                        ctx.request_repaint();
                    });
                    if spawned.is_ok() {
                        self.rx = Some(rx);
                    } else {
                        self.fail();
                    }
                }
                Ok(egui::load::BytesPoll::Pending { .. }) => {}
                Err(_) => self.fail(),
            }
        }
        if let Some(rx) = &self.rx
            && let Ok(accent) = rx.try_recv()
        {
            self.rx = None;
            self.done = true;
            self.accent = accent;
        }
    }

    fn fail(&mut self) {
        self.done = true;
        self.accent = None;
    }
}

/// The size covers are fetched at for the cards: sharp on the biggest, and the same
/// address on the page and in a PNG, so it's fetched once.
pub(super) fn cover_url(url: &str) -> String {
    crate::model::sized(url, 1200)
}

/// What the page is to show now.
fn wanted(app: &App) -> Request {
    let scope = app.recap.scope;
    let account = if scope == Scope::Account { app.backend.history_account() } else { None };
    Request { period: app.recap.period, scope, account, hidden: app.hiding.artists.keys().cloned().collect() }
}

/// The account's songs heard more than once here, most played first. None while they're read.
pub(super) fn most_played(app: &mut App, ctx: &egui::Context) -> Option<Vec<Track>> {
    let req = Request { period: Period::All, scope: Scope::Account, account: app.backend.history_account(), hidden: app.hiding.artists.keys().cloned().collect() };
    let loader = &mut app.recap.loader;
    loader.update(ctx, req.clone(), FRESH);
    let read = loader.stats.as_ref().filter(|_| loader.shown.as_ref() == Some(&req));
    match read {
        Some(s) => Some(s.top_songs.iter().filter(|s| s.tally.counted > 1).map(|s| s.song.track()).collect()),
        None => loader.error.is_some().then(Vec::new),
    }
}

/// The song an open story plays, its sound on or off: the top one. None for a hidden song.
pub(super) fn story_song(app: &App) -> Option<Track> {
    app.recap.story.as_ref().filter(|_| story_sounds(app.jam.active(), app.phone_plays(), app.hide_explicit))?;
    Some(app.recap.stats()?.top_songs.first()?.song.track()).filter(|t| !app.hiding.hides(t))
}

/// Whether a story plays a song at all: not in a jam, nor while a phone plays the music, which
/// it would play over. The history doesn't say which songs are explicit: with those hidden, none
/// plays by itself.
fn story_sounds(jam: bool, on_phone: bool, hide_explicit: bool) -> bool {
    !jam && !on_phone && !hide_explicit
}

/// The songs a list on the page shows, and plays.
fn listed(songs: &[crate::recap::SongStat]) -> Vec<Track> {
    songs.iter().take(10).map(|t| t.song.track()).collect()
}

/// Closes the story. With no queue, its song plays on in the player, the other top songs after
/// it. Otherwise just its sound ends: the queue stays as it was, and a song it paused comes back.
pub(super) fn close_story(app: &mut App) {
    let song = story_song(app);
    app.recap.story = None;
    let (Some(song), Some(stats)) = (song, app.recap.stats()) else { return };
    let Some(at) = super::hook_preview::hand_over(app, &song) else { return };
    app.queue_source = None;
    app.queue_list = None;
    app.played_search = None;
    app.played_radio = None;
    // A radio still on its way was for a queue that's gone.
    app.radio_pending = None;
    app.play_list_carrying(listed(&stats.top_songs), at);
}

/// The story and the studio are over the page: gone with it.
pub(super) fn leave(app: &mut App) {
    close_story(app);
    app.recap.studio = false;
}

/// Ask for the stats on show, and take in any that came.
pub(super) fn refresh(app: &mut App, ctx: &egui::Context) {
    let req = wanted(app);
    app.recap.loader.update(ctx, req, FRESH);
    let lead = app.recap.loader.stats.as_ref().filter(|_| !crate::covers::hidden()).and_then(|s| cards::lead_art(s).map(str::to_owned));
    app.recap.ambient.update(ctx, lead.as_deref());
}

fn period_label(p: Period) -> &'static str {
    match p {
        Period::Week => tr!("recap-7-days"),
        Period::Month => tr!("recap-30-days"),
        Period::Year => tr!("recap-this-year"),
        Period::All => tr!("recap-all-time"),
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    refresh(app, ui.ctx());
    let stats = app.recap.stats();
    let accent = tint(app.accent_color(), app.recap.ambient.accent);

    header(app, ui, stats.as_deref());
    // The stats for something else than asked: shown faded until the new ones come.
    let current = app.recap.loader.shown.as_ref() == Some(&wanted(app));
    let Some(s) = stats else {
        if let Some(e) = &app.recap.loader.error {
            message(ui, tr!("recap-error"), Some(e));
        } else {
            ui.add_space(80.0);
            super::widgets::loader(ui);
        }
        return;
    };
    ui.set_opacity(egui::lerp(0.45..=1.0, theme::anim_bool(ui.ctx(), "recap-current", current, 0.25)));
    if !current {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    if s.is_empty() {
        empty(app, ui, &s);
        return;
    }
    overview(app, ui, &s, accent);
}

/// The page's accent, or while that has no color to speak of (white and gray themes and
/// covers), the most played album's: a map in shades of gray says little.
fn tint(accent: Color32, lead: Option<Color32>) -> Color32 {
    let chroma = |c: Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b());
    match lead {
        Some(c) if chroma(accent) < 40 && chroma(c) >= 40 => if theme::light() { theme::deepen(c, theme::bg(), 3.0) } else { c },
        _ => accent,
    }
}

fn header(app: &mut App, ui: &mut Ui, s: Option<&Stats>) {
    ui.add_space(14.0);
    // Beside the title while there's room, else on a line of their own.
    let beside = ui.available_width() > 640.0;
    let periods = |ui: &mut Ui, app: &mut App, order: &mut dyn Iterator<Item = Period>| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for p in order {
            if chip(ui, period_label(p), app.recap.period == p).clicked() {
                app.recap.period = p;
            }
        }
    };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr!("nav-recap")).font(theme::bold(34.0)).color(theme::text()));
        if beside {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| periods(ui, app, &mut Period::ALL.into_iter().rev()));
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if let Some(s) = s.filter(|s| !s.is_empty()) {
            ui.label(egui::RichText::new(cards::date_range(s.first_day, s.last_day)).font(theme::regular(14.0)).color(theme::text_dim()));
            ui.label(egui::RichText::new("  ·  ").font(theme::regular(14.0)).color(theme::text_faint()));
        }
        scope_menu(app, ui);
        if app.recap.loader.loading() {
            ui.add_space(10.0);
            ui.add(egui::Spinner::new().size(12.0).color(theme::text_faint()));
        }
    });
    if !beside {
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| periods(ui, app, &mut Period::ALL.into_iter()));
    }
}

/// Whose plays are counted, as quiet text that opens the choice.
fn scope_menu(app: &mut App, ui: &mut Ui) {
    let label = |s: Scope| match s {
        Scope::Account => tr!("recap-this-account"),
        Scope::Computer => tr!("recap-this-computer"),
    };
    let now = label(app.recap.scope);
    let g = widgets::galley(ui, now, theme::regular(14.0), Color32::PLACEHOLDER, 300.0);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(20.0, 0.0), Sense::click());
    let resp = widgets::named(resp, now).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let color = theme::lerp_color(theme::text_dim(), theme::text(), h);
    ui.painter().galley(rect.min, g, color);
    icon_at(ui, pos2(rect.right() - 8.0, rect.center().y + 1.0), icon::CHEVRON_DOWN, 13.0, color);
    widgets::focus_ring(ui, &resp, rect.expand(3.0), 6.0);
    widgets::menu_popup(&resp).show(|ui| {
        widgets::menu_body(ui, 200.0);
        for s in [Scope::Account, Scope::Computer] {
            if widgets::menu_choice(ui, label(s), app.recap.scope == s) {
                app.recap.scope = s;
            }
        }
    });
}

fn message(ui: &mut Ui, title: &str, body: Option<&str>) {
    ui.add_space(60.0);
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(title).font(theme::bold(22.0)).color(theme::text()));
        if let Some(b) = body {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(b).font(theme::regular(14.0)).color(theme::text_dim()));
        }
    });
}

fn empty(app: &mut App, ui: &mut Ui, s: &Stats) {
    ui.add_space(48.0);
    let w = ui.available_width().min(560.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 150.0), Sense::hover());
        // An empty sleeve and record, waiting.
        let c = rect.center();
        let sleeve = Rect::from_center_size(c - vec2(34.0, 0.0), vec2(120.0, 120.0));
        // Only the part out of the sleeve: both are see-through.
        let out = ui.painter().with_clip_rect(rect.with_min_x(sleeve.right()));
        out.circle_filled(c + vec2(30.0, 0.0), 56.0, theme::glass(0.12));
        out.circle_stroke(c + vec2(30.0, 0.0), 40.0, egui::Stroke::new(1.0, theme::glass(0.10)));
        out.circle_filled(c + vec2(30.0, 0.0), 14.0, theme::glass(0.20));
        ui.painter().rect_filled(sleeve, 14.0, theme::glass_panel(0.16));
        icon_at(ui, sleeve.center(), icon::MUSIC, 40.0, theme::text_faint());
        ui.add_space(18.0);
        let title = match s.period {
            Period::All => tr!("recap-empty-all"),
            _ => tr!("recap-empty"),
        };
        ui.label(egui::RichText::new(title).font(theme::bold(22.0)).color(theme::text()));
        ui.add_space(8.0);
        ui.add(egui::Label::new(egui::RichText::new(tr!("recap-empty-desc")).font(theme::regular(14.5)).color(theme::text_dim())).wrap());
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            let wide = super::widgets::pill_width(ui, tr!("recap-empty-go"), Some(icon::HOUSE))
                + if s.period != Period::All { super::widgets::pill_width(ui, tr!("recap-all-time"), None) + 10.0 } else { 0.0 };
            ui.add_space(((ui.available_width() - wide) / 2.0).max(0.0));
            if pill(ui, tr!("recap-empty-go"), Some(icon::HOUSE), true).clicked() {
                app.actions.push(Action::Go(Page::Home));
            }
            if s.period != Period::All {
                ui.add_space(10.0);
                if pill(ui, tr!("recap-all-time"), None, false).clicked() {
                    app.recap.period = Period::All;
                }
            }
        });
    });
}

// ------------------------------------------------------------------ overview

/// Between two sections of the page.
const SECTION: f32 = 52.0;

fn overview(app: &mut App, ui: &mut Ui, s: &Stats, accent: Color32) {
    let mut acts = Vec::new();
    let w = ui.available_width();
    let now = ui.input(|i| i.time);
    let shown = app.recap.loader.shown.as_ref().map_or((s.period, app.recap.scope), |r| (r.period, r.scope));
    if app.recap.since.is_none_or(|(p, sc, _)| (p, sc) != shown) {
        app.recap.since = Some((shown.0, shown.1, now));
    }
    let age = app.recap.since.map_or(f64::INFINITY, |x| now - x.2);
    ui.add_space(34.0);
    let top = lead_cards(s);
    if w >= 900.0 {
        let left = (w * 0.36).clamp(330.0, 480.0);
        let gap = 48.0;
        let m = Mosaic::fit(w - left - gap, top.len());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            column(ui, left, |ui| statement(app, ui, s, m.big));
            column(ui, w - left - gap, |ui| albums(ui, &top, &m, &app.liked, &mut acts));
        });
    } else {
        statement(app, ui, s, 0.0);
        ui.add_space(36.0);
        albums(ui, &top, &Mosaic::fit(w, top.len()), &app.liked, &mut acts);
    }
    ui.add_space(SECTION);
    timeline(ui, s, age, &mut acts);
    ui.add_space(SECTION);
    artists(app, ui, s, &mut acts);
    ui.add_space(SECTION);
    let rows = Rows::new(app, ui.input(|i| i.time));
    let through = &mut app.recap.through;
    let liked = &app.liked;
    if w >= 900.0 {
        // The rows end in room of their own, for their menu button.
        let gap = 36.0;
        let left = ((w - gap) * 0.58).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let h = column(ui, left, |ui| songs(ui, s, through, &rows, liked, &mut acts));
            column(ui, w - left - gap, |ui| habits(ui, s, accent, h));
        });
    } else {
        songs(ui, s, through, &rows, liked, &mut acts);
        ui.add_space(SECTION);
        habits(ui, s, accent, 0.0);
    }
    ui.add_space(24.0);
    app.actions.extend(acts);
}

/// How tall it came out.
fn column(ui: &mut Ui, w: f32, add: impl FnOnce(&mut Ui)) -> f32 {
    let r = ui.vertical(|ui| {
        ui.set_width(w);
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui);
    });
    r.response.rect.height()
}

fn heading(ui: &mut Ui, title: &str) {
    ui.label(egui::RichText::new(title).font(theme::bold(20.0)).color(theme::text()));
    ui.add_space(14.0);
}

/// The time heard as large as it fits, and what it was, in words. Its buttons end at
/// `tall`, where the big cover beside it does.
fn statement(app: &mut App, ui: &mut Ui, s: &Stats, tall: f32) {
    let w = ui.available_width();
    let top = ui.cursor().top();
    // Every gap here is spelled out, so what's left of `tall` comes out exact.
    ui.spacing_mut().item_spacing.y = 0.0;
    let time = match cards::hours(s.total.heard_ms) {
        0 => tr!("recap-minutes", n = s.total.heard_ms / 60_000),
        _ => cards::hours_long(s.total.heard_ms),
    };
    let big = |size: f32| theme::weighted(crate::preset::Weight::ExtraBold, size);
    let at = if tall > 0.0 { 124.0 } else { 100.0 };
    let wide = ui.painter().layout_no_wrap(time.clone(), big(at), Color32::PLACEHOLDER).size().x;
    let g = ui.painter().layout_no_wrap(time, big((at * w / wide.max(1.0)).clamp(36.0, at).floor()), theme::text());
    // Placed by its ink: at this size the font's own room around the figures would put them
    // visibly below the covers' top edge and right of the text under them.
    let ink = g.mesh_bounds;
    let (r, _) = ui.allocate_exact_size(vec2(w, ink.height()), Sense::hover());
    ui.painter().galley(r.min - ink.min.to_vec2(), g, theme::text());
    ui.add_space(26.0);

    let artist = s.top_artists.first().map(|a| a.name.as_str());
    // Named only while no other song has as many plays.
    let song = s.top_songs.first().filter(|t| t.tally.counted >= 2 && s.top_songs.get(1).is_none_or(|n| n.tally.counted < t.tally.counted));
    let mut line = match artist {
        Some(a) => tr!("recap-led-by", artist = a),
        None => tr!("recap-of-music").to_owned(),
    };
    if let Some(t) = song {
        line.push(' ');
        line.push_str(&tr!("recap-most-played", song = t.song.title.as_str(), plays = t.tally.counted, shown = grouped(t.tally.counted.into())));
    }
    let names: Vec<&str> = artist.into_iter().chain(song.map(|t| t.song.title.as_str())).collect();
    let g = sentence(ui, &line, &names, w);
    let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y), Sense::hover());
    ui.painter().galley(r.min, g, theme::text_dim());

    let a_day = tr!("recap-a-day", time = cards::hm(s.daily_average_ms()));
    let days = tr!("recap-active-days", active = s.active_days, days = s.days());
    let counts = format!("{} · {}", cards::plays(s.total.counted), tr!("recap-songs", n = s.songs, shown = grouped(s.songs as u64)));
    let lines = match compared(s) {
        Some(c) => [format!("{a_day}, {c}"), format!("{counts} · {days}")],
        None => [format!("{a_day} · {days}"), counts],
    };
    let lines = lines.map(|l| widgets::galley_wrapped(ui, &l, theme::regular(14.5), theme::text_dim(), w, 3));
    const LINE_GAP: f32 = 12.0;
    const PILL: f32 = 38.0;
    const PILL_GAP: f32 = 28.0;
    let facts = lines.iter().map(|g| g.size().y).sum::<f32>() + LINE_GAP + PILL_GAP + PILL;
    // What's left of the big cover's height goes above the figures, so they and the buttons
    // sit at its foot. Far more than usual (a short sentence beside a huge cover) would
    // tear the two apart.
    ui.add_space((tall - (ui.cursor().top() - top) - facts).clamp(26.0, 130.0));
    for (i, g) in lines.into_iter().enumerate() {
        if i > 0 {
            ui.add_space(LINE_GAP);
        }
        let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y), Sense::hover());
        ui.painter().galley(r.min, g, theme::text_dim());
    }
    ui.add_space(PILL_GAP);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        if pill(ui, tr!("recap-play-story"), Some(icon::SPARKLES), true).clicked() {
            app.recap.story = Some(Story::new(ui.input(|i| i.time)));
        }
        if pill(ui, tr!("recap-share-card"), Some(icon::UPLOAD), false).clicked() {
            app.recap.studio = true;
        }
    });
}

/// `line` wrapped at `w`, the `names` in it brighter than the rest.
fn sentence(ui: &Ui, line: &str, names: &[&str], w: f32) -> Arc<egui::Galley> {
    let font = theme::regular(22.0);
    if crate::bidi::has_rtl(line) {
        return widgets::galley_wrapped(ui, line, font, theme::text(), w, 6);
    }
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = w;
    job.wrap.max_rows = 6;
    let plain = egui::TextFormat::simple(font.clone(), theme::text_dim());
    let bright = egui::TextFormat::simple(theme::semibold(font.size), theme::text());
    let mut rest = line;
    for name in names.iter().filter(|n| !n.is_empty()) {
        if let Some((a, b)) = rest.split_once(name) {
            job.append(a, 0.0, plain.clone());
            job.append(name, 0.0, bright.clone());
            rest = b;
        }
    }
    job.append(rest, 0.0, plain);
    ui.fonts_mut(|f| f.layout_job(job))
}

/// "12% more than the 30 days before". None when there's nothing to compare with, or so
/// little that the figure would say more about it than about now.
fn compared(s: &Stats) -> Option<String> {
    let before = s.before_ms.filter(|b| *b >= 3_600_000)?;
    let change = s.total.heard_ms as f64 / before as f64 - 1.0;
    let period = cards::period_word(s.period);
    let share = tr!("recap-percent", n = (change.abs() * 100.0).round() as u32);
    match change {
        c if c > 3.0 => None,
        // "Twice" says at a glance what "104% more" has to be worked out from.
        c if c >= 0.9 => Some(tr!("recap-times-as-much", times = (c + 1.0).round() as u32, period = period)),
        c if c >= 0.01 => Some(tr!("recap-more-than", share = share, period = period)),
        c if c <= -0.01 => Some(tr!("recap-less-than", share = share, period = period)),
        _ => Some(tr!("recap-same-as", period = period)),
    }
}

fn thumbs(url: Option<&str>) -> Vec<Thumb> {
    url.iter().map(|u| Thumb { url: (*u).to_owned(), width: 544, height: 544 }).collect()
}

/// The albums played most, for the cards at the top. Too few albums (singles, mostly), and
/// it's songs.
fn lead_cards(s: &Stats) -> Vec<Card> {
    let mut top: Vec<Card> = s
        .top_albums
        .iter()
        .filter_map(|a| Some((a, a.id.clone()?)))
        .take(17)
        .enumerate()
        .map(|(i, (a, id))| Card {
            title: a.name.clone(),
            subtitle: if i == 0 { tr!("recap-album-by", artist = a.artist.as_str(), plays = cards::plays(a.tally.counted)) } else { a.artist.clone() },
            thumbs: thumbs(a.art.as_deref()),
            target: Target::Album(id),
            round: false,
            links: Vec::new(),
            album: None,
        })
        .collect();
    if top.len() < 3 {
        top = s
            .top_songs
            .iter()
            .take(17)
            .map(|t| Card {
                title: t.song.title.clone(),
                subtitle: format!("{} · {}", t.song.artist_names(), cards::plays(t.tally.counted)),
                thumbs: thumbs(t.song.art.as_deref()),
                target: Target::Song(t.song.track()),
                round: false,
                links: Vec::new(),
                album: None,
            })
            .collect();
    }
    top
}

/// One big card, as tall as the two rows of small ones after it.
struct Mosaic {
    big: f32,
    side: f32,
    /// Small ones in a row.
    n: usize,
}

impl Mosaic {
    const GAP: f32 = 16.0;
    /// Between the two rows: a long name's second line comes close to the row below.
    const ROW_GAP: f32 = 26.0;
    const BIG_GAP: f32 = 20.0;
    /// What a card's text takes under its picture.
    const TEXT: f32 = 58.0;

    /// The most small ones that fill the width `w` with the big one, of `cards` in all.
    fn fit(w: f32, cards: usize) -> Self {
        let small = |n: usize| (w - Self::BIG_GAP - Self::TEXT - Self::ROW_GAP - Self::GAP * (n as f32 - 1.0)) / (n as f32 + 2.0);
        // Past four in a row they only get smaller and busier, so more come in once four
        // have grown as large as they get.
        let fits = (1..=8).rev().find(|n| small(*n) >= if *n > 4 { 150.0 } else { 120.0 }).unwrap_or(1);
        let n = fits.min(cards.saturating_sub(1).div_ceil(2));
        if n == 0 {
            return Self { big: w.min(360.0), side: 0.0, n };
        }
        let side = small(n).clamp(60.0, 176.0).floor();
        Self { big: 2.0 * side + Self::TEXT + Self::ROW_GAP, side, n }
    }
}

fn albums(ui: &mut Ui, top: &[Card], m: &Mosaic, liked: &HashSet<String>, acts: &mut Vec<Action>) {
    let Some((first, rest)) = top.split_first() else { return };
    let is_liked = |c: &Card| matches!(&c.target, Target::Song(t) if liked.contains(&t.id));
    let Mosaic { big, side, n } = *m;
    if n == 0 {
        widgets::card(ui, first, big, is_liked(first), None, acts);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = Mosaic::BIG_GAP;
        ui.push_id("first", |ui| widgets::card(ui, first, big, is_liked(first), None, acts));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(Mosaic::GAP, Mosaic::ROW_GAP);
            // By rows: second to fifth above sixth to ninth, as they're read.
            for (row, cards) in rest[..rest.len().min(2 * n)].chunks(n).enumerate() {
                ui.horizontal_top(|ui| {
                    for (i, c) in cards.iter().enumerate() {
                        ui.push_id((row, i), |ui| widgets::card(ui, c, side, is_liked(c), None, acts));
                    }
                });
            }
        });
    });
}

/// The lines behind the bars: up to three, at round times.
fn grid_step(max_ms: u64) -> u64 {
    const MIN: u64 = 60_000;
    [5, 10, 15, 30, 60, 120, 180, 300, 600, 1200, 1800, 3000, 6000, 12_000, 30_000].into_iter().map(|m| m * MIN).find(|s| max_ms / s <= 3).unwrap_or(max_ms.max(1))
}

/// Time heard on each day (or week, or month), its bar cut from the cover played most then.
/// They rise from the first to the last, `age` seconds since the period came up.
fn timeline(ui: &mut Ui, s: &Stats, age: f64, acts: &mut Vec<Action>) {
    heading(ui, match s.grain {
        Grain::Day => tr!("recap-by-day"),
        Grain::Week => tr!("recap-by-week"),
        Grain::Month => tr!("recap-by-month"),
    });
    const TOP: f32 = 22.0;
    const AXIS: f32 = 26.0;
    const SCALE: f32 = 40.0;
    let n = s.ribbon.len().max(1);
    let max = s.ribbon.iter().map(|b| b.heard_ms).max().unwrap_or(0).max(1);
    let (all, resp) = ui.allocate_exact_size(vec2(ui.available_width(), TOP + 180.0 + AXIS), Sense::click());
    let plot = Rect::from_min_max(all.min + vec2(0.0, TOP), all.max - vec2(SCALE, AXIS));
    let step = plot.width() / n as f32;
    let bar = if step > 12.0 { step - 4.0 } else { (step * 0.75).max(1.5) };
    let y_of = |ms: u64| plot.bottom() - ms as f32 / max as f32 * plot.height();
    let hover = resp.hover_pos().filter(|p| p.x >= plot.left() && p.x < plot.right()).map(|p| (((p.x - plot.left()) / step) as usize).min(n - 1));

    const RISE: f64 = 0.55;
    const SWEEP: f64 = 0.35;
    let risen = |i: usize| {
        if theme::anim_off() {
            return 1.0;
        }
        let from = SWEEP * i as f64 / n as f64;
        theme::ease_out(((age / theme::secs(1.0) - from) / RISE) as f32)
    };
    if risen(n - 1) < 1.0 {
        ui.ctx().request_repaint();
    }

    let p = ui.painter();
    let every = grid_step(max);
    for k in 0..=max / every {
        let (ms, y) = (k * every, y_of(k * every));
        p.line_segment([pos2(all.left(), y), pos2(all.right(), y)], egui::Stroke::new(1.0, theme::glass(if k == 0 { 0.14 } else { 0.07 })));
        if k > 0 {
            let label = if ms.is_multiple_of(3_600_000) { tr!("recap-card-hours-short", hours = cards::hours(ms)) } else { tr!("recap-minutes-short", m = ms / 60_000) };
            p.text(pos2(all.right(), y - 3.0), Align2::RIGHT_BOTTOM, label, theme::regular(11.5), theme::text_dim());
        }
    }

    if let Some(i) = hover {
        let slot = Rect::from_min_max(pos2(plot.left() + step * i as f32, all.top()), pos2(plot.left() + step * (i + 1) as f32, plot.bottom()));
        p.rect_filled(slot, 4.0_f32.min(step / 4.0), theme::glass(0.06));
    }
    let radius = (bar * 0.12).max(1.0).min(theme::card_radius().min(8.0));
    let clip = ui.clip_rect();
    let best = s.ribbon.iter().position(|b| b.heard_ms == max);
    let mut labelled = f32::NEG_INFINITY;
    for (i, b) in s.ribbon.iter().enumerate() {
        let x = plot.left() + step * i as f32 + (step - bar) / 2.0;
        let mid = x + bar / 2.0;
        let on = theme::anim_bool(ui.ctx(), resp.id.with(("dim", i)), hover.is_some_and(|h| h != i), 0.12);
        let full = 1.0 - 0.62 * on;
        if b.heard_ms > 0 {
            let up = risen(i);
            let tall = (plot.bottom() - y_of(b.heard_ms)).max(3.0) * up;
            let r = Rect::from_min_max(pos2(x, plot.bottom() - tall), pos2(x + bar, plot.bottom()));
            // Round at the top only: it stands on the line.
            ui.set_clip_rect(clip.intersect(r.expand(1.0).with_max_y(plot.bottom())));
            let r = r.with_max_y(plot.bottom() + radius);
            // Under it while it loads, and for a song without a cover.
            ui.painter().rect_filled(r, radius, theme::glass(0.16 * full));
            if let Some(art) = s.leads.get(i).and_then(Option::as_ref).and_then(|l| l.art.as_deref()) {
                widgets::paint_cover_slice(ui, art, r, radius, 400, Color32::WHITE.gamma_multiply(full));
            }
            // A cover the color of the page would leave its bar without an edge.
            if bar >= 6.0 {
                ui.painter().rect_stroke(r, radius, egui::Stroke::new(1.0, theme::glass(if hover == Some(i) { 0.35 } else { 0.14 * full })), egui::StrokeKind::Inside);
            }
            ui.set_clip_rect(clip);
            if hover == Some(i) || (hover.is_none() && best == Some(i)) {
                let g = widgets::galley(ui, &cards::hm(b.heard_ms), theme::semibold(12.5), theme::text(), 120.0);
                let gx = (mid - g.size().x / 2.0).clamp(plot.left(), (plot.right() - g.size().x).max(plot.left()));
                ui.painter().galley_with_override_text_color(pos2(gx, r.top() - g.size().y - 4.0), g, theme::with_alpha(theme::text(), up));
            }
        }
        if let Some(label) = axis_label(s, i) {
            let g = widgets::galley(ui, &label, theme::regular(11.5), theme::text_dim(), 80.0);
            // A month's name starts where it does, a day's is under it.
            let gx = if s.grain == Grain::Week { x } else { (mid - g.size().x / 2.0).max(plot.left()) };
            if gx >= labelled + 14.0 && gx + g.size().x <= all.right() {
                labelled = gx + g.size().x;
                ui.painter().galley(pos2(gx, plot.bottom() + 9.0), g, theme::text_dim());
            }
        }
    }

    let Some(i) = hover else { return };
    let b = s.ribbon[i];
    let lead = s.leads.get(i).and_then(Option::as_ref);
    let album = lead.and_then(|l| l.album_id.clone());
    let resp = if album.is_some() { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    if resp.clicked()
        && let Some(id) = album
    {
        acts.push(Action::Go(Page::Album(id)));
    }
    // Beside the bar, not on it.
    let mut slot = resp.clone();
    slot.rect = Rect::from_x_y_ranges(plot.left() + step * i as f32..=plot.left() + step * (i + 1) as f32, plot.y_range());
    slot.interact_rect = slot.rect;
    let mut tip = chart_tip(ui, &slot);
    tip.popup = tip.popup.align(egui::RectAlign::RIGHT).align_alternatives(&[egui::RectAlign::LEFT]);
    tip.show(|ui| {
        let when = if b.start == b.end { format!("{}, {}", weekday_name(crate::recap::weekday(b.start)), cards::date(b.start)) } else { cards::date_range(b.start, b.end) };
        // Clear of the tooltip's own round corners.
        egui::Frame::NONE.inner_margin(4.0).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if let Some(art) = lead.and_then(|l| l.art.as_deref()) {
                let (r, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                widgets::paint_cover_slice(ui, art, r, theme::thumb_radius(), 400, Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut line = |text: &str, font, color| {
                    let g = widgets::galley(ui, text, font, color, 260.0);
                    let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                    ui.painter().galley(r.min, g, color);
                };
                line(&when, theme::regular(12.5), theme::text_dim());
                line(&if b.heard_ms == 0 { tr!("recap-nothing").to_owned() } else { cards::hm(b.heard_ms) }, theme::bold(15.0), theme::text());
                if let Some(l) = lead {
                    let what = if l.artist.is_empty() { l.name.clone() } else { format!("{} · {}", l.name, l.artist) };
                    line(&tr!("recap-mostly", name = what), theme::regular(12.5), theme::text_dim());
                }
            });
        }));
    });
}

/// What to write under bar `i`: every day's name over a week, the date over more, the
/// month where one starts.
fn axis_label(s: &Stats, i: usize) -> Option<String> {
    let b = s.ribbon.get(i)?;
    let (y, m, d) = crate::recap::civil_from_days(b.end);
    match s.grain {
        Grain::Day if s.ribbon.len() <= 7 => Some(weekday_short(crate::recap::weekday(b.start)).to_owned()),
        Grain::Day => i.is_multiple_of(3).then(|| cards::date(b.start)),
        Grain::Week => (d <= (b.end - b.start + 1) as u32).then(|| cards::month(m).to_owned()),
        Grain::Month if m == 1 || i == 0 => Some(format!("{} {y}", cards::month(m))),
        Grain::Month => Some(cards::month(m).to_owned()),
    }
}

/// The artists played most, each as large as its share of the plays.
fn artists(app: &mut App, ui: &mut Ui, s: &Stats, acts: &mut Vec<Action>) {
    const GAP: f32 = 24.0;
    let top: Vec<_> = s.top_artists.iter().filter_map(|a| Some((a, a.id.clone()?))).take(8).collect();
    let Some(most) = top.first().map(|a| a.0.tally.counted.max(1)) else { return };
    heading(ui, tr!("recap-top-artists"));
    let w = ui.available_width();
    // By area: twice the plays is twice the picture, down to where a name no longer fits.
    let size = |a: &crate::recap::ArtistStat, first: f32| (first * (a.tally.counted as f32 / most as f32).sqrt()).max(first * 0.62).max(100.0).floor();
    let total = |n: usize, first: f32| top[..n].iter().map(|a| size(a.0, first)).sum::<f32>() + GAP * (n as f32 - 1.0);
    // A wide page gets larger pictures before wider gaps.
    let limit = (w * 0.14).clamp(188.0, 240.0) as i32;
    let largest = |n: usize| (100..=limit).rev().step_by(4).map(|d| d as f32).find(|d| total(n, *d) <= w);
    let Some((n, first)) = (1..=top.len()).rev().find_map(|n| largest(n).filter(|d| *d >= 140.0 || n <= 3).map(|d| (n, d))) else { return };
    // What's left over goes between them, so the row ends where the page does. A few artists
    // stay together instead.
    let widest = if n >= 6 { f32::INFINITY } else { 56.0 };
    let gap = if n > 1 { (GAP + (w - total(n, first)) / (n as f32 - 1.0)).min(widest) } else { GAP };
    ui.allocate_ui_with_layout(vec2(w, first + 58.0), egui::Layout::left_to_right(egui::Align::BOTTOM), |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (a, id) in &top[..n] {
            // Not while covers are hidden: it's asked for once they show again.
            if !crate::covers::hidden() && !app.artist_pics.contains_key(id) {
                app.artist_pics.insert(id.clone(), None);
                app.backend.request(crate::backend::Req::ArtistPicture { id: id.clone(), name: a.name.clone() });
            }
            // Until their photo comes, and without one, their most played song's cover.
            let photo = app.artist_pics.get(id).and_then(Option::as_ref).map(|b| crate::model::sized(&b.url, 480));
            let c = Card {
                title: a.name.clone(),
                subtitle: cards::plays(a.tally.counted),
                thumbs: thumbs(photo.as_deref().or(a.art.as_deref())),
                target: Target::Artist(id.clone()),
                round: true,
                links: Vec::new(),
                album: None,
            };
            ui.push_id(id, |ui| widgets::card(ui, &c, size(a, first), false, None, acts));
        }
    });
}

/// One of two lists a heading switches between: its name, bright while it's the one shown.
fn switch(ui: &mut Ui, label: &str, on: bool) -> egui::Response {
    let g = widgets::galley(ui, label, theme::bold(20.0), Color32::PLACEHOLDER, ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::click());
    let resp = widgets::named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), on || resp.hovered(), 0.15);
    ui.painter().galley(rect.min, g, theme::lerp_color(theme::text_dim(), theme::text(), h));
    let line = theme::anim_bool(ui.ctx(), resp.id.with("on"), on, 0.2);
    if line > 0.0 {
        let half = rect.width() / 2.0 * line.min(1.0);
        ui.painter().rect_filled(Rect::from_x_y_ranges(rect.center().x - half..=rect.center().x + half, rect.bottom() + 3.0..=rect.bottom() + 5.0), 1.0, theme::text());
    }
    widgets::focus_ring(ui, &resp, rect.expand(4.0), 6.0);
    resp
}

/// Songs in the app's own rows, so they show what's playing, preview their hook with Alt
/// held and have the usual menu, each with its count of plays here. A click plays the
/// list from it.
fn songs(ui: &mut Ui, s: &Stats, through: &mut bool, rows: &Rows, liked: &HashSet<String>, acts: &mut Vec<Action>) {
    // No song to show there in this period, no way there: the choice stays for the others.
    let through_here = !s.heard_through.is_empty();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        if !through_here {
            ui.label(egui::RichText::new(tr!("recap-top-songs")).font(theme::bold(20.0)).color(theme::text()));
            return;
        }
        if switch(ui, tr!("recap-top-songs"), !*through).clicked() {
            *through = false;
        }
        let tip = tr!("recap-heard-through-note", plays = crate::recap::THROUGH_PLAYS);
        if switch(ui, tr!("recap-heard-through"), *through).on_hover_text(tip).clicked() {
            *through = true;
        }
    });
    ui.add_space(14.0);
    let list = if *through && through_here { &s.heard_through } else { &s.top_songs };
    const RANK: f32 = 30.0;
    let tracks = listed(list);
    let dur_w = widgets::list_dur_w(&tracks);
    let row_h = crate::preset::active().app.row_look.height;
    for (i, (t, song)) in tracks.iter().zip(list).enumerate() {
        ui.push_id((*through, i), |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (r, _) = ui.allocate_exact_size(vec2(RANK, row_h), Sense::hover());
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, (i + 1).to_string(), theme::semibold(14.0), if i < 3 { theme::text() } else { theme::text_dim() });
                ui.vertical(|ui| {
                    let plays = Some(u64::from(song.tally.counted));
                    let o = widgets::RowOpts { plays_col: true, plays, dur_w, ..rows.opts(liked, t, None, true) };
                    let resp = widgets::track_row(ui, t, &o, acts);
                    if widgets::row_activated(ui, &resp, rows.transfer_pick) {
                        acts.push(rows.play(Action::Play(tracks.clone(), i)));
                    }
                });
            });
        });
    }
}

/// When you listen, and how: down to `tall`, where the songs beside it end, the facts as
/// far apart as their rows so the two columns share their lines.
fn habits(ui: &mut Ui, s: &Stats, accent: Color32, tall: f32) {
    let top = ui.cursor().top();
    heading(ui, tr!("recap-when"));
    let mut facts: Vec<(&str, String, Option<String>)> = Vec::new();
    if let Some(h) = s.peak_window() {
        facts.push((tr!("recap-peak-hours"), tr!("recap-date-range", from = cards::hour(h), to = cards::hour(h + 3)), None));
    }
    if let Some((day, ms)) = s.busiest_day() {
        facts.push((tr!("recap-biggest-day"), format!("{} · {}", cards::date_year(day), cards::hm(ms)), None));
    }
    if s.longest.days > 0 {
        facts.push((tr!("recap-longest-streak"), tr!("recap-days", n = s.longest.days), Some(tr!("recap-longest-streak-tip", n = s.current))));
    }
    facts.push((tr!("recap-finish-rate"), cards::pct(s.finish_rate()), Some(tr!("recap-finish-rate-tip").to_owned())));
    facts.push((tr!("recap-skip-rate"), cards::pct(s.skip_rate()), Some(tr!("recap-skip-rate-tip").to_owned())));
    let total: u32 = s.sources.iter().map(|x| x.1).sum();
    let share = |n: u32| cards::pct(n as f32 / total.max(1) as f32);
    if let Some((from, n)) = s.sources.first() {
        let every: Vec<String> = s.sources.iter().map(|(from, n)| format!("{}: {}", cards::source_name(*from), share(*n))).collect();
        facts.push((tr!("recap-started-from"), format!("{} · {}", cards::source_name(*from), share(*n)), Some(every.join("\n"))));
    }
    let row = crate::preset::active().app.row_look.height + ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let n = facts.len() as f32;
    let left = |ui: &Ui| tall - (ui.cursor().top() - top);
    heatmap(ui, s, accent, left(ui) - row * n - 32.0);
    ui.add_space((left(ui) - row * n).clamp(20.0, 48.0));
    let h = (left(ui) / n).clamp(44.0, 72.0);
    for (label, value, tip) in facts {
        fact(ui, h, label, &value, tip);
    }
}

/// A figure and what it is, on a line of its own under a hairline.
fn fact(ui: &mut Ui, h: f32, label: &str, value: &str, tip: Option<String>) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    ui.painter().line_segment([r.left_top(), r.right_top()], egui::Stroke::new(1.0, theme::glass(0.08)));
    // Brighter under the pointer where there's more to read.
    let on = theme::anim_bool(ui.ctx(), resp.id.with("h"), tip.is_some() && resp.hovered(), 0.12);
    let color = theme::lerp_color(theme::text_dim(), theme::text(), on);
    let v = widgets::galley(ui, value, theme::semibold(14.5), theme::text(), r.width() * 0.62);
    let at = pos2(r.right() - v.size().x, r.center().y - v.size().y / 2.0);
    let l = widgets::galley(ui, label, theme::regular(14.5), Color32::PLACEHOLDER, at.x - r.left() - 12.0);
    ui.painter().galley(pos2(r.left(), r.center().y - l.size().y / 2.0), l, color);
    ui.painter().galley(at, v, theme::text());
    if let Some(t) = tip {
        resp.on_hover_text(t);
    }
}

fn weekday_name(d: usize) -> &'static str {
    match d {
        0 => tr!("recap-monday"),
        1 => tr!("recap-tuesday"),
        2 => tr!("recap-wednesday"),
        3 => tr!("recap-thursday"),
        4 => tr!("recap-friday"),
        5 => tr!("recap-saturday"),
        _ => tr!("recap-sunday"),
    }
}

fn weekday_short(d: usize) -> &'static str {
    match d {
        0 => tr!("recap-mon"),
        1 => tr!("recap-tue"),
        2 => tr!("recap-wed"),
        3 => tr!("recap-thu"),
        4 => tr!("recap-fri"),
        5 => tr!("recap-sat"),
        _ => tr!("recap-sun"),
    }
}

/// A tooltip that doesn't wait for the pointer to rest, so sweeping across a chart reads
/// all of it. Not while the page scrolls by under the pointer.
fn chart_tip<'a>(ui: &Ui, slot: &egui::Response) -> egui::containers::Tooltip<'a> {
    const REST: f32 = 0.2;
    let since = ui.input(|i| i.time_since_last_scroll());
    if since < REST {
        ui.ctx().request_repaint_after_secs(REST - since);
    }
    let mut tip = egui::containers::Tooltip::for_widget(slot).gap(8.0);
    tip.popup = tip.popup.open(since >= REST);
    tip
}

/// Time heard by weekday and hour, in the time where each play was heard. Its squares get a
/// little taller to fill `room`.
fn heatmap(ui: &mut Ui, s: &Stats, accent: Color32, room: f32) {
    const GAP: f32 = 3.0;
    const HOURS: f32 = 20.0;
    let w = ui.available_width();
    let names: Vec<_> = (0..7).map(|d| widgets::galley(ui, weekday_short(d), theme::regular(11.5), Color32::PLACEHOLDER, 60.0)).collect();
    let days = names.iter().map(|g| g.size().x).fold(0.0, f32::max).ceil() + 12.0;
    let cell = (w - days + GAP) / 24.0 - GAP;
    let square = cell.clamp(14.0, 22.0);
    let ch = ((room - HOURS) / 7.0 - GAP).clamp(square, square * 1.2).round();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, (ch + GAP) * 7.0 + HOURS), Sense::hover());
    let max = s.heat_max().max(1);
    let origin = rect.min + vec2(days, 0.0);
    let hover = resp.hover_pos().and_then(|p| {
        let (cx, cy) = ((p.x - origin.x) / (cell + GAP), (p.y - origin.y) / (ch + GAP));
        (cx >= 0.0 && cy >= 0.0 && cx < 24.0 && cy < 7.0).then_some((cy as usize, cx as usize))
    });
    let p = ui.painter();
    // An accent can be all but white: full strength, a busy hour would outshine the page.
    let most = accent.gamma_multiply(0.75);
    for (d, row) in s.heat.iter().enumerate() {
        let y = origin.y + d as f32 * (ch + GAP);
        let name = &names[d];
        let color = if hover.is_some_and(|h| h.0 == d) { theme::text() } else { theme::text_dim() };
        p.galley(pos2(rect.left(), y + (ch - name.size().y) / 2.0), name.clone(), color);
        for (h, c) in row.iter().enumerate() {
            let r = Rect::from_min_size(pos2(origin.x + h as f32 * (cell + GAP), y), vec2(cell, ch));
            let t = (c.heard_ms as f32 / max as f32).sqrt();
            let color = if c.heard_ms == 0 { theme::glass(0.05) } else { theme::lerp_color(accent.gamma_multiply(0.12), most, t) };
            p.rect_filled(r, 3.0, color);
            if hover == Some((d, h)) {
                p.rect_stroke(r.expand(1.5), 4.0, egui::Stroke::new(1.5, theme::text()), egui::StrokeKind::Outside);
            }
        }
    }
    for h in [0, 6, 12, 18] {
        p.text(pos2(origin.x + h as f32 * (cell + GAP), rect.bottom() - 7.0), Align2::LEFT_CENTER, cards::hour(h), theme::regular(11.5), theme::text_dim());
    }
    p.text(pos2(rect.right(), rect.bottom() - 7.0), Align2::RIGHT_CENTER, cards::hour(24), theme::regular(11.5), theme::text_dim());
    if let Some((d, h)) = hover {
        let c = s.heat[d][h];
        let heard = match (c.heard_ms, c.plays) {
            (0, _) => tr!("recap-nothing").to_owned(),
            // Songs skipped early: time heard, and no play.
            (ms, 0) => cards::hm(ms),
            (ms, n) => format!("{} · {}", cards::plays(n), cards::hm(ms)),
        };
        let tip = format!("{}\n{heard}", tr!("recap-heat-tip", day = weekday_name(d), from = cards::hour(h), to = cards::hour(h + 1)));
        let mut slot = resp;
        slot.rect = Rect::from_min_size(origin + vec2(h as f32 * (cell + GAP), d as f32 * (ch + GAP)), vec2(cell, ch));
        slot.interact_rect = slot.rect;
        let mut over = chart_tip(ui, &slot);
        over.popup = over.popup.align(egui::RectAlign::TOP).align_alternatives(&[egui::RectAlign::TOP_END, egui::RectAlign::BOTTOM]);
        over.show(|ui| egui::Frame::NONE.inner_margin(4.0).show(ui, |ui| ui.add(egui::Label::new(tip).extend())));
    }
}

/// The story and the share card studio, over everything, while open.
pub fn overlays(app: &mut App, ctx: &egui::Context) {
    if app.recap.story.is_none() && !app.recap.studio && app.recap.job.is_none() {
        return;
    }
    refresh(app, ctx);
    share::tick(app, ctx);
    if app.recap.story.is_some() {
        share::story(app, ctx);
    } else if app.recap.studio {
        share::studio(app, ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::story_sounds;

    #[test]
    fn a_story_is_silent_while_a_phone_plays() {
        assert!(story_sounds(false, false, false));
        assert!(!story_sounds(false, true, false));
        assert!(!story_sounds(true, false, false) && !story_sounds(false, false, true));
    }
}
