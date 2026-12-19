//! The Recap page: what was played over a period, from the listening history on this
//! computer (`crate::recap` adds it up). The story and the share cards are `recap_share`.

use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::Receiver;
use egui::{Align2, Color32, Rect, Sense, TextureHandle, Ui, pos2, vec2};

use super::recap_cards::{self as cards, AMBER, Format, Look};
use super::recap_share::{self as share, Job, Story};
use super::widgets::{chip, icon_at, pill};
use super::{Action, App, Page};
use crate::recap::{Loader, Period, Request, Scope, Stats};
use crate::theme::{self, icon};

/// How often the page reads the history again while it's open: plays come in as they end.
const FRESH: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Overview,
    Telemetry,
}

pub struct Recap {
    loader: Loader,
    pub(super) period: Period,
    scope: Scope,
    view: View,
    pub(super) story: Option<Story>,
    pub(super) studio: bool,
    pub(super) format: Format,
    pub(super) look: Look,
    pub(super) ambient: Ambient,
    pub(super) job: Option<Job>,
}

impl Recap {
    pub fn new(data_dir: &std::path::Path) -> Self {
        Self {
            loader: Loader::new(data_dir),
            period: Period::Month,
            scope: Scope::Account,
            view: View::Overview,
            story: None,
            studio: false,
            format: Format::Discord,
            look: Look::Cover,
            ambient: Ambient::default(),
            job: None,
        }
    }

    pub(super) fn stats(&self) -> Option<Arc<Stats>> {
        self.loader.stats.clone()
    }
}

/// The lead cover's color and blurred picture, for the hero, the story and the cover look.
#[derive(Default)]
pub struct Ambient {
    url: Option<String>,
    rx: Option<Receiver<Option<crate::art::Art>>>,
    failed: bool,
    pub accent: Option<Color32>,
    /// `art::SIZE` square, RGBA: a PNG gets it too.
    pub rgba: Option<Arc<Vec<u8>>>,
    pub tex: Option<TextureHandle>,
}

impl Ambient {
    fn update(&mut self, ctx: &egui::Context, url: Option<&str>) {
        if self.url.as_deref() != url {
            *self = Self { url: url.map(str::to_owned), ..Self::default() };
        }
        let Some(url) = url else { return };
        if self.tex.is_none() && self.rx.is_none() && !self.failed {
            match ctx.try_load_bytes(&cover_url(url)) {
                Ok(egui::load::BytesPoll::Ready { bytes, .. }) => {
                    let (tx, rx) = crossbeam_channel::bounded(1);
                    let bytes: Arc<[u8]> = Arc::from(&*bytes);
                    let ctx = ctx.clone();
                    let spawned = std::thread::Builder::new().name("recap-art".into()).spawn(move || {
                        let _ = tx.send(crate::art::process(&bytes).ok());
                        ctx.request_repaint();
                    });
                    if spawned.is_ok() {
                        self.rx = Some(rx);
                    } else {
                        self.failed = true;
                    }
                }
                Ok(egui::load::BytesPoll::Pending { .. }) => {}
                Err(_) => self.failed = true,
            }
        }
        if let Some(rx) = &self.rx
            && let Ok(art) = rx.try_recv()
        {
            self.rx = None;
            match art {
                Some(art) => {
                    let side = crate::art::SIZE as usize;
                    let img = egui::ColorImage::from_rgba_unmultiplied([side, side], &art.rgba);
                    self.tex = Some(ctx.load_texture("recap-ambient", img, egui::TextureOptions::LINEAR));
                    self.accent = Some(art.accent);
                    self.rgba = Some(Arc::new(art.rgba));
                }
                None => self.failed = true,
            }
        }
    }
}

/// The size covers are fetched at for the cards: sharp on the biggest, and the same
/// address on the page and in a PNG, so it's fetched once.
pub(super) fn cover_url(url: &str) -> String {
    crate::model::sized(url, 1200)
}

/// Ask for the stats on show, and take in any that came.
pub(super) fn refresh(app: &mut App, ctx: &egui::Context) {
    let req = Request { period: app.recap.period, scope: app.recap.scope, account: app.backend.history_account() };
    app.recap.loader.want(ctx, req, FRESH);
    app.recap.loader.poll();
    let lead = app.recap.loader.stats.as_ref().and_then(|s| cards::lead_art(s).map(str::to_owned));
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
    let accent = app.accent_color();

    header(app, ui, stats.as_deref());
    // The stats for another period or scope than asked: shown faded until the new ones come.
    let current = app.recap.loader.shown.as_ref().is_some_and(|r| r.period == app.recap.period && r.scope == app.recap.scope);
    let Some(s) = stats else {
        if let Some(e) = &app.recap.loader.error {
            message(ui, tr!("recap-error"), Some(e));
        } else {
            ui.add_space(80.0);
            super::widgets::loader(ui);
        }
        return;
    };
    if !current {
        ui.set_opacity(0.55);
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    if s.is_empty() {
        empty(app, ui, &s);
        return;
    }
    match app.recap.view {
        View::Overview => overview(app, ui, &s, accent),
        View::Telemetry => telemetry(app, ui, &s, accent),
    }
}

fn header(app: &mut App, ui: &mut Ui, s: Option<&Stats>) {
    ui.add_space(14.0);
    let has = s.is_some_and(|s| !s.is_empty());
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr!("nav-recap")).font(theme::bold(34.0)).color(theme::text()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(has, |ui| {
                if pill(ui, tr!("recap-share-card"), Some(icon::UPLOAD), false).clicked() {
                    app.recap.studio = true;
                }
                ui.add_space(6.0);
                if pill(ui, tr!("recap-play-story"), Some(icon::SPARKLES), true).clicked() {
                    app.recap.story = Some(Story::new(ui.input(|i| i.time)));
                }
            });
        });
    });
    if let Some(s) = s {
        let line = if s.is_empty() { String::new() } else { cards::date_range(s.first_day, s.last_day) };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(line).font(theme::regular(13.5)).color(theme::text_dim()));
            if app.recap.loader.loading() {
                ui.add(egui::Spinner::new().size(12.0).color(theme::text_faint()));
            }
        });
    }
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for p in Period::ALL {
            if chip(ui, period_label(p), app.recap.period == p).clicked() {
                app.recap.period = p;
            }
        }
        ui.add_space(14.0);
        let (line, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
        ui.painter().rect_filled(line, 0.0, theme::glass(0.12));
        ui.add_space(14.0);
        for (scope, label) in [(Scope::Account, tr!("recap-this-account")), (Scope::Computer, tr!("recap-this-computer"))] {
            let r = chip(ui, label, app.recap.scope == scope);
            let r = if scope == Scope::Computer { r.on_hover_text(tr!("recap-this-computer-tip")) } else { r };
            if r.clicked() {
                app.recap.scope = scope;
            }
        }
    });
    if has {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            for (view, label) in [(View::Overview, tr!("recap-overview")), (View::Telemetry, tr!("recap-listening-stats"))] {
                if tab(ui, label, app.recap.view == view).clicked() {
                    app.recap.view = view;
                }
                ui.add_space(18.0);
            }
        });
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(line, 0.0, theme::glass(0.08));
    }
}

/// A sub-view's tab: its name, underlined while it's the one shown.
fn tab(ui: &mut Ui, label: &str, on: bool) -> egui::Response {
    let font = theme::semibold(15.0);
    let g = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x, 34.0), Sense::click());
    let resp = super::widgets::named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || on, 0.15);
    let color = theme::lerp_color(theme::text_dim(), theme::text(), h);
    ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0 - 2.0), g, color);
    if on {
        ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.5), rect.right_bottom()), 2.0, theme::text());
    }
    super::widgets::focus_ring(ui, &resp, rect.expand(4.0), 6.0);
    resp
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
        ui.painter().circle_filled(c + vec2(30.0, 0.0), 56.0, theme::glass(0.12));
        ui.painter().circle_stroke(c + vec2(30.0, 0.0), 40.0, egui::Stroke::new(1.0, theme::glass(0.10)));
        ui.painter().circle_filled(c + vec2(30.0, 0.0), 14.0, theme::glass(0.20));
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

fn overview(app: &mut App, ui: &mut Ui, s: &Stats, accent: Color32) {
    ui.add_space(22.0);
    hero(app, ui, s);
    let w = ui.available_width();
    let gap = 20.0;
    let two = w > 760.0;
    let col = if two { (w - gap) / 2.0 } else { w };
    ui.add_space(26.0);
    let mut acts = Vec::new();
    if two {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(col);
                on_repeat(ui, s, accent, &mut acts);
            });
            ui.vertical(|ui| {
                ui.set_width(col);
                heard_through(ui, s, accent, &mut acts);
            });
        });
    } else {
        on_repeat(ui, s, accent, &mut acts);
        ui.add_space(22.0);
        heard_through(ui, s, accent, &mut acts);
    }
    ui.add_space(26.0);
    sources(ui, s, accent);
    app.actions.extend(acts);
}

/// The hero: the #1 album's sleeve with its record peeking out, on its own colors, the
/// period's counts beside it and the listening ribbon under them.
fn hero(app: &mut App, ui: &mut Ui, s: &Stats) {
    let w = ui.available_width();
    let narrow = w < 640.0;
    let h = if narrow { 470.0 } else { 330.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    let radius = theme::panel_radius();
    let base = cards::mix(Color32::from_rgb(16, 14, 14), app.recap.ambient.accent.unwrap_or(AMBER), 0.22);
    p.rect_filled(rect, radius, base);
    if let Some(tex) = &app.recap.ambient.tex {
        p.add(egui::epaint::RectShape::filled(rect, radius, Color32::from_white_alpha(140)).with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.2), pos2(1.0, 0.8))));
        p.rect_filled(rect, radius, Color32::from_black_alpha(90));
    }
    let ink = Color32::from_rgb(247, 242, 235);
    let dim = ink.gamma_multiply(0.68);
    let glow = cards::mix(app.recap.ambient.accent.unwrap_or(AMBER), Color32::WHITE, 0.15);

    let pad = 28.0;
    let side = if narrow { 150.0 } else { 220.0 };
    let sleeve = Rect::from_min_size(rect.min + vec2(pad, pad), vec2(side, side));
    // The record, half out of its sleeve.
    let disc_c = pos2(sleeve.right() - side * 0.18, sleeve.center().y);
    let disc_r = side * 0.47;
    p.circle_filled(disc_c, disc_r, Color32::from_rgb(14, 13, 13));
    for k in 1..6 {
        p.circle_stroke(disc_c, disc_r * (0.42 + k as f32 * 0.1), egui::Stroke::new(1.0, Color32::from_white_alpha(14)));
    }
    p.circle_filled(disc_c, disc_r * 0.3, glow);
    p.circle_filled(disc_c, disc_r * 0.05, Color32::from_rgb(14, 13, 13));
    super::widgets::soft_shadow(ui, sleeve, 10.0, 26.0, 0.45);
    let album = s.top_albums.first();
    let lead = cards::lead_art(s);
    match lead {
        Some(url) => super::widgets::paint_remote(ui, &cover_url(url), sleeve, 10.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE),
        None => {
            p.rect_filled(sleeve, 10.0, Color32::from_white_alpha(30));
        }
    }

    let x = if narrow { rect.left() + pad } else { disc_c.x + disc_r + 34.0 };
    let top = if narrow { sleeve.bottom() + 24.0 } else { rect.top() + pad + 4.0 };
    let tw = rect.right() - pad - x;
    let kicker = tr!("recap-number-one-album", period = cards::period_title(s));
    let mut y = top;
    let k = super::widgets::text_at(ui, pos2(x, y), &kicker.to_uppercase(), theme::bold(11.5), glow, tw);
    y = k.bottom() + 6.0;
    let (title, by) = match album {
        Some(a) => (a.name.clone(), tr!("recap-album-by", artist = a.artist.as_str(), plays = a.tally.counted)),
        None => (s.top_artists.first().map(|a| a.name.clone()).unwrap_or_default(), String::new()),
    };
    let t = super::widgets::text_at(ui, pos2(x, y), &title, theme::bold(if narrow { 26.0 } else { 34.0 }), ink, tw);
    y = t.bottom() + 2.0;
    let b = super::widgets::text_at(ui, pos2(x, y), &by, theme::regular(14.5), dim, tw);
    y = b.bottom() + 22.0;

    let counts = [
        (crate::i18n::grouped(u64::from(s.total.counted)), tr!("recap-counted-plays")),
        (cards::hm(s.total.heard_ms), tr!("recap-hours-heard")),
        (crate::i18n::grouped(u64::from(s.songs_through)), tr!("recap-songs-through")),
    ];
    let cw = tw / 3.0;
    for (i, (v, l)) in counts.iter().enumerate() {
        let cx = x + cw * i as f32;
        let vr = super::widgets::text_at(ui, pos2(cx, y), v, theme::weighted(crate::preset::Weight::ExtraBold, if narrow { 22.0 } else { 28.0 }), ink, cw - 12.0);
        super::widgets::text_at(ui, pos2(cx, vr.bottom() + 2.0), l, theme::regular(12.5), dim, cw - 12.0);
    }
    let tip = tr!("recap-songs-through-tip");
    let through_r = Rect::from_min_size(pos2(x + cw * 2.0, y), vec2(cw, 50.0));
    ui.interact(through_r, ui.scope_id().with("recap-through-tip"), Sense::hover()).on_hover_text(tip);

    // The ribbon, along the bottom.
    let rib = Rect::from_min_max(pos2(x, rect.bottom() - pad - 70.0), pos2(rect.right() - pad, rect.bottom() - pad));
    ribbon(ui, rib, s, ink, glow);
}

/// The listening ribbon: a bar for each day (or week, or month) of the period, the
/// heard time on hover.
fn ribbon(ui: &mut Ui, r: Rect, s: &Stats, ink: Color32, accent: Color32) {
    let n = s.ribbon.len().max(1);
    let max = s.ribbon.iter().map(|b| b.heard_ms).max().unwrap_or(0).max(1);
    let step = r.width() / n as f32;
    let bar = (step * 0.7).clamp(1.5, 26.0);
    let resp = ui.interact(r, ui.scope_id().with("recap-ribbon"), Sense::hover());
    let hover = resp.hover_pos().map(|p| (((p.x - r.left()) / step) as usize).min(n - 1));
    let p = ui.painter();
    p.line_segment([r.left_bottom(), r.right_bottom()], egui::Stroke::new(1.0, ink.gamma_multiply(0.18)));
    for (i, b) in s.ribbon.iter().enumerate() {
        let hgt = if b.heard_ms == 0 { 2.0 } else { (b.heard_ms as f32 / max as f32 * r.height()).max(3.0) };
        let x = r.left() + step * i as f32 + (step - bar) / 2.0;
        let on = hover == Some(i);
        let color = if on { accent } else if b.heard_ms == 0 { ink.gamma_multiply(0.14) } else { ink.gamma_multiply(0.55) };
        p.rect_filled(Rect::from_min_max(pos2(x, r.bottom() - hgt), pos2(x + bar, r.bottom())), (bar / 2.0).min(3.0), color);
    }
    if let Some(i) = hover
        && let Some(b) = s.ribbon.get(i)
    {
        let when = if b.start == b.end { cards::date_year(b.start) } else { cards::date_range(b.start, b.end) };
        resp.on_hover_text_at_pointer(format!("{when}\n{}", cards::hm(b.heard_ms)));
    }
}

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::glass_panel(0.06))
        .stroke(egui::Stroke::new(1.0, theme::glass_panel(0.05)))
        .corner_radius(theme::panel_radius())
        .inner_margin(egui::Margin::same(18))
}

fn heading(ui: &mut Ui, title: &str, note: &str) {
    ui.label(egui::RichText::new(title).font(theme::bold(17.0)).color(theme::text()));
    if !note.is_empty() {
        ui.label(egui::RichText::new(note).font(theme::regular(12.5)).color(theme::text_dim()));
    }
    ui.add_space(10.0);
}

/// A song row: its rank, cover, title and artists, a bar for how much it was played, and
/// a value. Clicked, it plays the list from it.
fn song_row(ui: &mut Ui, rank: usize, song: &crate::recap::SongInfo, share: f32, value: &str, accent: Color32) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 50.0), Sense::click());
    let resp = super::widgets::named(resp, &song.title).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    if h > 0.0 {
        ui.painter().rect_filled(rect.expand2(vec2(8.0, 0.0)), 8.0, theme::glass(0.06 * h));
    }
    super::widgets::focus_ring(ui, &resp, rect, 8.0);
    let p = ui.painter();
    p.text(pos2(rect.left() + 12.0, rect.center().y), Align2::CENTER_CENTER, rank.to_string(), theme::semibold(13.0), if rank == 1 { accent } else { theme::text_faint() });
    let cover = Rect::from_min_size(pos2(rect.left() + 30.0, rect.top() + 5.0), vec2(40.0, 40.0));
    super::widgets::paint_song_cover(ui, cover, &song.track(), 6.0);
    if h > 0.0 {
        ui.painter().rect_filled(cover, 6.0, theme::shade(0.45 * h));
        icon_at(ui, cover.center(), icon::PLAY, 16.0, Color32::WHITE.gamma_multiply(h));
    }
    let vw = super::widgets::galley(ui, value, theme::semibold(12.5), Color32::PLACEHOLDER, 120.0).size().x;
    let x = cover.right() + 12.0;
    let bar_w = (w * 0.22).clamp(50.0, 140.0);
    let tw = rect.right() - vw - bar_w - 24.0 - x;
    super::widgets::text_at(ui, pos2(x, rect.top() + 7.0), &song.title, theme::semibold(14.0), theme::text(), tw);
    super::widgets::text_at(ui, pos2(x, rect.top() + 27.0), &song.artist_names(), theme::regular(12.5), theme::text_dim(), tw);
    let bar = Rect::from_min_size(pos2(rect.right() - vw - 14.0 - bar_w, rect.center().y - 3.0), vec2(bar_w, 6.0));
    let p = ui.painter();
    p.rect_filled(bar, 3.0, theme::glass(0.08));
    p.rect_filled(Rect::from_min_size(bar.min, vec2((bar_w * share.clamp(0.0, 1.0)).max(6.0), 6.0)), 3.0, accent.gamma_multiply(0.55 + 0.45 * share));
    p.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, value, theme::semibold(12.5), theme::text_dim());
    resp
}

fn on_repeat(ui: &mut Ui, s: &Stats, accent: Color32, acts: &mut Vec<Action>) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, tr!("recap-on-repeat"), tr!("recap-on-repeat-note"));
        let top: Vec<_> = s.top_songs.iter().take(5).collect();
        let max = top.first().map_or(1, |t| t.tally.counted.max(1));
        let tracks: Vec<_> = top.iter().map(|t| t.song.track()).collect();
        for (i, t) in top.iter().enumerate() {
            if song_row(ui, i + 1, &t.song, t.tally.counted as f32 / max as f32, &tr!("recap-plays", n = t.tally.counted), accent).clicked() {
                acts.push(Action::Play(tracks.clone(), i));
            }
        }
    });
}

fn heard_through(ui: &mut Ui, s: &Stats, accent: Color32, acts: &mut Vec<Action>) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, tr!("recap-heard-through"), &tr!("recap-heard-through-note", plays = crate::recap::THROUGH_PLAYS));
        if s.heard_through.is_empty() {
            ui.add_space(8.0);
            ui.add(egui::Label::new(egui::RichText::new(tr!("recap-heard-through-none")).font(theme::regular(13.5)).color(theme::text_dim())).wrap());
            ui.add_space(8.0);
            return;
        }
        let top: Vec<_> = s.heard_through.iter().take(5).collect();
        let max = top.first().map_or(1, |t| t.tally.done.max(1));
        let tracks: Vec<_> = top.iter().map(|t| t.song.track()).collect();
        for (i, t) in top.iter().enumerate() {
            if song_row(ui, i + 1, &t.song, t.tally.done as f32 / max as f32, &tr!("recap-times-through", n = t.tally.done), accent).clicked() {
                acts.push(Action::Play(tracks.clone(), i));
            }
        }
    });
}

/// Colors for the places plays started, from the accent outward.
fn source_color(i: usize, accent: Color32) -> Color32 {
    let hsva = egui::ecolor::Hsva::from(accent);
    let hue = (hsva.h + i as f32 * 0.13) % 1.0;
    let v = if theme::light() { 0.62 } else { 0.85 };
    egui::ecolor::Hsva::new(hue, hsva.s.clamp(0.35, 0.7), v - (i as f32 * 0.04), 1.0).into()
}

fn sources(ui: &mut Ui, s: &Stats, accent: Color32) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, tr!("recap-where-plays-started"), tr!("recap-where-plays-started-note"));
        let total: u32 = s.sources.iter().map(|x| x.1).sum();
        if total == 0 {
            return;
        }
        let w = ui.available_width();
        let (bar, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
        let hover = resp.hover_pos();
        let mut x = bar.left();
        let mut tip = None;
        let clip = ui.painter().with_clip_rect(bar);
        clip.rect_filled(bar, 9.0, theme::glass(0.06));
        // Rounded at the bar's two ends only: pieces drawn in a clip of the whole.
        let mut pieces = Vec::new();
        for (i, (src, n)) in s.sources.iter().enumerate() {
            let pw = w * *n as f32 / total as f32;
            let r = Rect::from_min_max(pos2(x, bar.top()), pos2(x + pw, bar.bottom()));
            pieces.push((r, source_color(i, accent)));
            if hover.is_some_and(|p| r.contains(p)) {
                tip = Some(format!("{}: {} ({})", cards::source_name(*src), tr!("recap-plays", n = *n), cards::pct(*n as f32 / total as f32)));
            }
            x += pw;
        }
        for (i, (r, c)) in pieces.iter().enumerate() {
            let cr = egui::CornerRadius {
                nw: if i == 0 { 9 } else { 0 },
                sw: if i == 0 { 9 } else { 0 },
                ne: if i + 1 == pieces.len() { 9 } else { 0 },
                se: if i + 1 == pieces.len() { 9 } else { 0 },
            };
            clip.rect_filled(*r, cr, *c);
        }
        if let Some(t) = tip {
            resp.on_hover_text_at_pointer(t);
        }
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(18.0, 8.0);
            for (i, (src, n)) in s.sources.iter().enumerate() {
                let label = format!("{}  {}", cards::source_name(*src), cards::pct(*n as f32 / total as f32));
                let g = super::widgets::galley(ui, &label, theme::regular(13.0), theme::text(), 400.0);
                let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 18.0), Sense::hover());
                ui.painter().circle_filled(pos2(r.left() + 5.0, r.center().y), 5.0, source_color(i, accent));
                ui.painter().galley(pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, theme::text());
            }
        });
    });
}

// ------------------------------------------------------------------ listening stats

fn telemetry(app: &mut App, ui: &mut Ui, s: &Stats, accent: Color32) {
    ui.add_space(22.0);
    readouts(ui, s, accent);
    ui.add_space(22.0);
    heatmap(ui, s, accent);
    ui.add_space(22.0);
    let mut acts = Vec::new();
    ledger(ui, s, accent, &mut acts);
    app.actions.extend(acts);
}

fn readouts(ui: &mut Ui, s: &Stats, accent: Color32) {
    let longest = if s.longest.days > 0 {
        let end = s.longest.start + i64::from(s.longest.days) - 1;
        cards::date_range(s.longest.start, end)
    } else {
        String::new()
    };
    let items = [
        (tr!("recap-hours-heard"), cards::hm(s.total.heard_ms), tr!("recap-a-day", time = cards::hm(s.daily_average_ms())), tr!("recap-hours-heard-tip").to_owned()),
        (tr!("recap-counted-plays"), crate::i18n::grouped(u64::from(s.total.counted)), tr!("recap-of-started", n = crate::i18n::grouped(u64::from(s.total.plays))), tr!("recap-counted-plays-tip").to_owned()),
        (tr!("recap-finish-rate"), cards::pct(s.finish_rate()), tr!("recap-finish-rate-sub", n = s.total.done), tr!("recap-finish-rate-tip").to_owned()),
        (tr!("recap-skip-rate"), cards::pct(s.skip_rate()), tr!("recap-skip-rate-sub", n = s.skipped), tr!("recap-skip-rate-tip").to_owned()),
        (tr!("recap-longest-streak"), tr!("recap-days", n = s.longest.days), longest, tr!("recap-longest-streak-tip", n = s.current)),
    ];
    let w = ui.available_width();
    let cols = if w > 900.0 { 5 } else if w > 560.0 { 3 } else { 2 };
    let gap = 12.0;
    let cw = (w - gap * (cols - 1) as f32) / cols as f32;
    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (label, value, sub, tip) in row {
                let (r, resp) = ui.allocate_exact_size(vec2(cw, 104.0), Sense::hover());
                ui.painter().rect_filled(r, theme::panel_radius(), theme::glass_panel(0.06));
                ui.painter().rect_stroke(r, theme::panel_radius(), egui::Stroke::new(1.0, theme::glass_panel(0.05)), egui::StrokeKind::Inside);
                let inner = r.shrink(16.0);
                super::widgets::text_at(ui, inner.min, &label.to_uppercase(), theme::bold(10.5), theme::text_faint(), inner.width());
                super::widgets::text_at(ui, pos2(inner.left(), inner.top() + 20.0), value, theme::weighted(crate::preset::Weight::ExtraBold, 27.0), theme::text(), inner.width());
                super::widgets::text_at(ui, pos2(inner.left(), inner.bottom() - 15.0), sub, theme::regular(12.0), theme::text_dim(), inner.width());
                ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() + 16.0, r.top()), vec2(22.0, 2.5)), 1.0, accent);
                resp.on_hover_text(tip.as_str());
            }
        });
        ui.add_space(gap);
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

/// Plays by weekday and hour, in the time where each was heard.
fn heatmap(ui: &mut Ui, s: &Stats, accent: Color32) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, tr!("recap-when"), tr!("recap-when-note"));
        let w = ui.available_width();
        let label_w = 44.0;
        let gap = 3.0;
        // Wide cells on a wide window: the grid spans the card, only the rows stay short.
        let cell = ((w - label_w) / 24.0 - gap).max(8.0);
        let ch = (cell * 0.78).clamp(12.0, 26.0);
        let grid_w = (cell + gap) * 24.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(label_w + grid_w, (ch + gap) * 7.0 + 22.0), Sense::hover());
        let max = s.heat_max().max(1);
        let origin = pos2(rect.left() + label_w, rect.top());
        let hover = resp.hover_pos().and_then(|p| {
            let (cx, cy) = ((p.x - origin.x) / (cell + gap), (p.y - origin.y) / (ch + gap));
            (cx >= 0.0 && cy >= 0.0 && cx < 24.0 && cy < 7.0).then_some((cy as usize, cx as usize))
        });
        let p = ui.painter();
        for (d, row) in s.heat.iter().enumerate() {
            let y = origin.y + d as f32 * (ch + gap);
            p.text(pos2(rect.left(), y + ch / 2.0), Align2::LEFT_CENTER, weekday_short(d), theme::regular(11.5), theme::text_dim());
            for (h, c) in row.iter().enumerate() {
                let r = Rect::from_min_size(pos2(origin.x + h as f32 * (cell + gap), y), vec2(cell, ch));
                let t = (c.heard_ms as f32 / max as f32).sqrt();
                let color = if c.heard_ms == 0 { theme::glass(0.05) } else { theme::lerp_color(accent.gamma_multiply(0.18), accent, t) };
                p.rect_filled(r, 3.0, color);
                if hover == Some((d, h)) {
                    p.rect_stroke(r.expand(1.5), 4.0, egui::Stroke::new(1.5, theme::text()), egui::StrokeKind::Outside);
                }
            }
        }
        for h in [0, 6, 12, 18] {
            p.text(pos2(origin.x + h as f32 * (cell + gap), rect.bottom() - 8.0), Align2::LEFT_CENTER, cards::hour(h), theme::regular(11.0), theme::text_faint());
        }
        if let Some((d, h)) = hover {
            let c = s.heat[d][h];
            let tip = tr!("recap-heat-tip", day = weekday_name(d), from = cards::hour(h), to = cards::hour(h + 1), plays = c.plays, time = cards::hm(c.heard_ms));
            resp.on_hover_text_at_pointer(tip);
        }
        if let Some(h) = s.peak_window() {
            ui.add_space(8.0);
            let line = tr!("recap-peak-window", from = cards::hour(h), to = cards::hour(h + 3), share = cards::pct(s.late_share()));
            ui.label(egui::RichText::new(line).font(theme::regular(13.0)).color(theme::text_dim()));
        }
        if let Some((day, ms)) = s.busiest_day() {
            let line = tr!("recap-busiest-day", day = cards::date_year(day), time = cards::hm(ms));
            ui.label(egui::RichText::new(line).font(theme::regular(13.0)).color(theme::text_dim()));
        }
    });
}

/// The top songs and artists side by side, ranked, with bars of their heard time.
fn ledger(ui: &mut Ui, s: &Stats, accent: Color32, acts: &mut Vec<Action>) {
    let w = ui.available_width();
    let two = w > 760.0;
    let gap = 20.0;
    let col = if two { (w - gap) / 2.0 } else { w };
    let songs = |ui: &mut Ui, acts: &mut Vec<Action>| {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            heading(ui, tr!("recap-top-songs"), tr!("recap-ranked-note"));
            let top: Vec<_> = s.top_songs.iter().take(10).collect();
            let max = top.first().map_or(1, |t| t.tally.heard_ms.max(1));
            let tracks: Vec<_> = top.iter().map(|t| t.song.track()).collect();
            for (i, t) in top.iter().enumerate() {
                let value = format!("{} · {}", tr!("recap-plays", n = t.tally.counted), cards::hm(t.tally.heard_ms));
                if song_row(ui, i + 1, &t.song, t.tally.heard_ms as f32 / max as f32, &value, accent).clicked() {
                    acts.push(Action::Play(tracks.clone(), i));
                }
            }
        });
    };
    let artists = |ui: &mut Ui, acts: &mut Vec<Action>| {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            heading(ui, tr!("recap-top-artists"), tr!("recap-ranked-note"));
            let top: Vec<_> = s.top_artists.iter().take(10).collect();
            let max = top.first().map_or(1, |a| a.tally.heard_ms.max(1));
            for (i, a) in top.iter().enumerate() {
                if artist_row(ui, i + 1, a, a.tally.heard_ms as f32 / max as f32, accent).clicked()
                    && let Some(id) = &a.id
                {
                    acts.push(Action::Go(Page::Artist(id.clone())));
                }
            }
        });
    };
    if two {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(col);
                songs(ui, acts);
            });
            ui.vertical(|ui| {
                ui.set_width(col);
                artists(ui, acts);
            });
        });
    } else {
        songs(ui, acts);
        ui.add_space(22.0);
        artists(ui, acts);
    }
}

fn artist_row(ui: &mut Ui, rank: usize, a: &crate::recap::ArtistStat, share: f32, accent: Color32) -> egui::Response {
    let w = ui.available_width();
    let sense = if a.id.is_some() { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 50.0), sense);
    let resp = super::widgets::named(resp, &a.name);
    let resp = if a.id.is_some() { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() && a.id.is_some(), 0.12);
    if h > 0.0 {
        ui.painter().rect_filled(rect.expand2(vec2(8.0, 0.0)), 8.0, theme::glass(0.06 * h));
    }
    super::widgets::focus_ring(ui, &resp, rect, 8.0);
    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::CENTER_CENTER, rank.to_string(), theme::semibold(13.0), if rank == 1 { accent } else { theme::text_faint() });
    let photo = Rect::from_min_size(pos2(rect.left() + 30.0, rect.top() + 5.0), vec2(40.0, 40.0));
    match &a.art {
        Some(url) => super::widgets::paint_remote(ui, url, photo, 20.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE),
        None => {
            ui.painter().circle_filled(photo.center(), 20.0, theme::glass(0.1));
            icon_at(ui, photo.center(), icon::USER, 18.0, theme::text_faint());
        }
    }
    let value = format!("{} · {}", cards::hm(a.tally.heard_ms), tr!("recap-songs", n = a.songs));
    let vw = super::widgets::galley(ui, &value, theme::semibold(12.5), Color32::PLACEHOLDER, 160.0).size().x;
    let x = photo.right() + 12.0;
    let bar_w = (w * 0.22).clamp(50.0, 140.0);
    let tw = rect.right() - vw - bar_w - 24.0 - x;
    super::widgets::text_at(ui, pos2(x, rect.top() + 7.0), &a.name, theme::semibold(14.0), theme::text(), tw);
    let sub = a.top_song.as_ref().map(|t| tr!("recap-artist-top-song", song = t.0.as_str())).unwrap_or_default();
    super::widgets::text_at(ui, pos2(x, rect.top() + 27.0), &sub, theme::regular(12.5), theme::text_dim(), tw);
    let bar = Rect::from_min_size(pos2(rect.right() - vw - 14.0 - bar_w, rect.center().y - 3.0), vec2(bar_w, 6.0));
    let p = ui.painter();
    p.rect_filled(bar, 3.0, theme::glass(0.08));
    p.rect_filled(Rect::from_min_size(bar.min, vec2((bar_w * share.clamp(0.0, 1.0)).max(6.0), 6.0)), 3.0, accent.gamma_multiply(0.55 + 0.45 * share));
    p.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, value, theme::semibold(12.5), theme::text_dim());
    resp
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
