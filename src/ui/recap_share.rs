//! The Recap's story (four slides, full screen) and its share card studio, and the
//! pictures both save: drawn with the same code as on screen, at full size, off the UI thread.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use egui::{Align2, Color32, Key, Modifiers, Rect, Sense, Ui, pos2, vec2};

use super::recap::cover_url;
use super::recap_cards::{self as cards, Canvas, Cover, Covers, Export, Format, Layout, Look, Palette, Picture};
use super::widgets::{icon_at, pill, pill_at_least, pill_width};
use super::{App, notes};
use crate::recap::Stats;
use crate::theme::{self, icon};

/// How long a picture waits for covers still loading before it's made without them.
const COVER_WAIT: Duration = Duration::from_secs(4);
/// How long a slide's things take to come in, and the color around it to follow.
const ENTRANCE: f64 = 1.6;
const TURN: f64 = 0.45;

pub struct Story {
    pub index: usize,
    /// The slide before, for the color around the slides to come from.
    from: usize,
    since: f64,
}

impl Story {
    pub fn new(now: f64) -> Self {
        Self { index: 0, from: 0, since: now }
    }

    fn go(&mut self, index: usize, now: f64) {
        if index != self.index && index < cards::SLIDES {
            self.from = self.index;
            self.index = index;
            self.since = now;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dest {
    Clipboard,
    Pictures,
    Pick,
}

enum Done {
    Copied(egui::ColorImage),
    Saved(PathBuf),
    Cancelled,
    Failed(String),
}

/// A picture being made: first its covers are fetched (here, through the app's own image
/// cache), then a thread draws it and copies or saves it.
pub struct Job {
    what: Picture,
    dest: Dest,
    stats: Arc<Stats>,
    pal: Palette,
    tints: cards::Tints,
    urls: Vec<String>,
    started: Instant,
    rx: Option<Receiver<Done>>,
}

impl Job {
    pub fn what(&self) -> Picture {
        self.what
    }
}

/// A cover's color is taken from a small copy of it.
const TINT_SIDE: u32 = 120;

/// Learn the covers' colors while a picture is on screen, on another thread as they come
/// in, and what the pictures wear then. With covers hidden, their colors are too.
fn tint(app: &mut App, ctx: &egui::Context, s: &Stats) -> Option<Color32> {
    let recap = &mut app.recap;
    if crate::covers::hidden() {
        recap.tints.clear();
        recap.tinting = None;
        return None;
    }
    while let Some(rx) = &recap.tinting {
        match rx.try_recv() {
            Ok((url, color)) => {
                recap.tints.insert(url, color);
            }
            Err(crossbeam_channel::TryRecvError::Empty) => break,
            // Through its covers.
            Err(crossbeam_channel::TryRecvError::Disconnected) => recap.tinting = None,
        }
    }
    if recap.tinting.is_none() {
        let mut ready = Vec::new();
        for url in cards::tinted(s) {
            if recap.tints.contains_key(&url) {
                continue;
            }
            match ctx.try_load_bytes(&crate::model::sized(&url, TINT_SIDE)) {
                Ok(egui::load::BytesPoll::Ready { bytes, .. }) => ready.push((url, bytes)),
                Ok(_) => ctx.request_repaint_after(Duration::from_millis(50)),
                Err(_) => {}
            }
        }
        if !ready.is_empty() {
            let (tx, rx) = crossbeam_channel::unbounded();
            let ctx = ctx.clone();
            let spawned = std::thread::Builder::new().name("recap-tint".into()).spawn(move || {
                for (url, bytes) in ready {
                    // One that can't be read isn't tried again.
                    let color = crate::art::process(&bytes).map_or(cards::AMBER, |a| a.accent);
                    if tx.send((url, color)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
                drop(tx);
                ctx.request_repaint();
            });
            recap.tinting = spawned.is_ok().then_some(rx);
        }
    }
    cards::lead_tint(s, &recap.tints)
}

/// The address a saved picture's `i`th cover is fetched from: the first few are drawn big.
fn export_url(i: usize, url: &str) -> String {
    if i < 8 { cover_url(url) } else { crate::model::sized(url, 544) }
}

fn start(app: &mut App, what: Picture, dest: Dest) {
    if app.recap.job.is_some() {
        return;
    }
    let Some(stats) = app.recap.stats() else { return };
    let look = match what {
        Picture::Card(_) => app.recap.look,
        Picture::Slide(_) => Look::Cover,
    };
    let tints = app.recap.tints.clone();
    let pal = cards::palette(look, cards::lead_tint(&stats, &tints));
    let urls = cards::urls(&stats);
    app.recap.job = Some(Job { what, dest, stats, pal, tints, urls, started: Instant::now(), rx: None });
}

/// Moves the picture being made along, and says how it went once it's done.
pub fn tick(app: &mut App, ctx: &egui::Context) {
    let Some(job) = &mut app.recap.job else { return };
    if job.rx.is_none() {
        let mut covers = Vec::new();
        let mut waiting = false;
        for (i, url) in job.urls.iter().enumerate() {
            match ctx.try_load_bytes(&export_url(i, url)) {
                Ok(egui::load::BytesPoll::Ready { bytes, .. }) => covers.push((url.clone(), Arc::<[u8]>::from(&*bytes))),
                Ok(egui::load::BytesPoll::Pending { .. }) => waiting = true,
                // A cover that won't load gets the made-up one.
                Err(_) => {}
            }
        }
        if waiting && job.started.elapsed() < COVER_WAIT {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let export = Export {
            fonts: ctx.fonts(|f| f.definitions().clone()),
            covers,
            tints: std::mem::take(&mut job.tints),
            stats: job.stats.clone(),
            pal: job.pal,
            what: job.what,
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        let (dest, name, ctx2) = (job.dest, cards::file_name(&job.stats, job.what), ctx.clone());
        let spawned = std::thread::Builder::new().name("recap-picture".into()).spawn(move || {
            let _ = tx.send(make(&export, dest, &name));
            ctx2.request_repaint();
        });
        match spawned {
            Ok(_) => job.rx = Some(rx),
            Err(e) => {
                app.recap.job = None;
                app.toast(tr!("recap-save-failed", error = e.to_string()));
            }
        }
        return;
    }
    let Some(done) = job.rx.as_ref().and_then(|rx| rx.try_recv().ok()) else { return };
    app.recap.job = None;
    match done {
        Done::Copied(img) => {
            ctx.copy_image(img);
            app.toast(tr!("recap-copied"));
        }
        Done::Saved(path) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let msg = tr!("recap-saved", name = name);
            match path.parent() {
                Some(dir) => app.toast_folder(msg, dir.to_path_buf()),
                None => app.toast(msg),
            }
        }
        Done::Cancelled => {}
        Done::Failed(e) => app.toast(tr!("recap-save-failed", error = e)),
    }
}

/// Draws the picture and takes it where it's going. On its own thread.
fn make(e: &Export, dest: Dest, name: &str) -> Done {
    let picked = match dest {
        Dest::Clipboard | Dest::Pictures => None,
        Dest::Pick => {
            let mut dialog = rfd::FileDialog::new().set_title(tr!("recap-save-as")).add_filter("PNG", &["png"]).set_file_name(name);
            if let Some(dir) = pictures_dir() {
                dialog = dialog.set_directory(dir);
            }
            match crate::ui::picking(|| dialog.save_file()) {
                Some(p) => Some(p),
                None => return Done::Cancelled,
            }
        }
    };
    let img = cards::render(e);
    if dest == Dest::Clipboard {
        let size = [img.width() as usize, img.height() as usize];
        return Done::Copied(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()));
    }
    let saved = cards::png(&img).and_then(|bytes| match (picked, pictures_dir()) {
        (Some(path), _) => {
            std::fs::write(&path, bytes)?;
            Ok(path)
        }
        (None, Some(dir)) => Ok(save_new(&dir, name, &bytes)?),
        (None, None) => anyhow::bail!(tr!("recap-no-pictures-folder")),
    });
    match saved {
        Ok(path) => Done::Saved(path),
        Err(e) => Done::Failed(e.to_string()),
    }
}

/// Where Save PNG puts pictures: Pictures, else Downloads, else home.
fn pictures_dir() -> Option<PathBuf> {
    let dirs = directories::UserDirs::new()?;
    dirs.picture_dir().or(dirs.download_dir()).map(Path::to_path_buf).or_else(|| Some(dirs.home_dir().to_path_buf()))
}

/// Saves to `name` in `dir`, or "name (2).png" and on if that's taken: saving again never
/// overwrites a picture already shared, even one that appeared just now.
fn save_new(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "png"));
    for n in 1..10_000 {
        let path = dir.join(if n == 1 { name.to_owned() } else { format!("{stem} ({n}).{ext}") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// A canvas drawing on the window: the window's fonts, the covers from its image cache.
fn screen_canvas<'a>(ctx: &'a egui::Context, origin: egui::Pos2, scale: f32, tints: &'a cards::Tints) -> Canvas<'a> {
    let layout: Layout = Box::new(move |job| ctx.fonts_mut(|f| f.layout_job(job)));
    let covers: Covers = Box::new(move |url, side| {
        let side = side * ctx.pixels_per_point();
        let near = [120, 300, 544].into_iter().find(|&s| s as f32 >= side).map_or_else(|| cover_url(url), |s| crate::model::sized(url, s));
        match egui::Image::new(near).load_for_size(ctx, vec2(1200.0, 1200.0)) {
            Ok(egui::load::TexturePoll::Ready { texture }) => Cover::Here(texture.id, texture.size),
            Ok(egui::load::TexturePoll::Pending { .. }) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                Cover::Coming
            }
            Err(_) => Cover::Missing,
        }
    });
    Canvas::new(origin, scale, layout, covers, tints)
}

/// A round button with an icon, for the story's controls on its dark backdrop.
fn round(ui: &mut Ui, center: egui::Pos2, glyph: char, label: &str, enabled: bool) -> bool {
    let rect = Rect::from_center_size(center, vec2(44.0, 44.0));
    let resp = ui.interact(rect, ui.scope_id().with(("recap-round", label)), if enabled { Sense::click() } else { Sense::hover() });
    let resp = super::widgets::named(resp, label);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let a = if enabled { 1.0 } else { 0.35 };
    ui.painter().circle_filled(center, 22.0, Color32::from_white_alpha((28.0 + 30.0 * h) as u8).gamma_multiply(a));
    icon_at(ui, center, glyph, 20.0, Color32::WHITE.gamma_multiply(a));
    super::widgets::focus_ring(ui, &resp, rect, 22.0);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

pub fn story(app: &mut App, ctx: &egui::Context) {
    let Some(s) = app.recap.stats().filter(|s| !s.is_empty()) else {
        app.recap.story = None;
        return;
    };
    let now = ctx.input(|i| i.time);
    let lead = tint(app, ctx, &s);
    let pal = cards::palette(Look::Cover, lead);
    let busy = app.recap.job.is_some();
    let tints = &app.recap.tints;
    let Some(story) = app.recap.story.as_mut() else { return };
    let (left, right) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowLeft), i.consume_key(Modifiers::NONE, Key::ArrowRight)));
    if left && story.index > 0 {
        story.go(story.index - 1, now);
    }
    if right {
        story.go(story.index + 1, now);
    }
    let index = story.index;
    // In the slide's own seconds: the listener's animation speed runs them faster.
    let age = if theme::anim_off() { f64::INFINITY } else { (now - story.since) / theme::secs(1.0) };
    if age < ENTRANCE {
        ctx.request_repaint();
    }
    let around = |i| cards::surround(i, &s, &pal, tints);
    let around = cards::mix(around(story.from), around(index), theme::ease_out((age / TURN) as f32));

    let mut go_to = None;
    let mut close = false;
    let mut save = false;
    let song = s.top_songs.first().filter(|_| !app.jam.active()).map(|t| &t.song);
    let heard = app.audio.status.previewing.load(Ordering::Relaxed);
    let mut sound = app.recap.story_sound;
    let modal = egui::Modal::new(egui::Id::unique("recap-story")).frame(egui::Frame::NONE).backdrop_color(Color32::from_black_alpha(235)).show(ctx, |ui| {
        let screen = ctx.content_rect();
        let (full, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
        ui.painter().rect_filled(full, 0.0, around);

        // The slide, as tall as fits above the buttons. Its own progress bar is drawn in
        // it (saved slides keep it), so there's none above it.
        let top_pad = 24.0;
        let bottom_pad = 78.0;
        let side_pad = 90.0;
        let ratio = cards::SLIDE.0 as f32 / cards::SLIDE.1 as f32;
        let mut h = (full.height() - top_pad - bottom_pad).max(200.0);
        let mut w = h * ratio;
        if w > full.width() - side_pad * 2.0 {
            w = (full.width() - side_pad * 2.0).max(160.0);
            h = w / ratio;
        }
        let slide = Rect::from_min_size(pos2(full.center().x - w / 2.0, full.top() + top_pad + ((full.height() - top_pad - bottom_pad) - h).max(0.0) / 2.0), vec2(w, h));

        super::widgets::soft_shadow(ui, slide, 18.0, 40.0, 0.6);
        let mut c = screen_canvas(ctx, slide.min, w / cards::SLIDE.0 as f32, tints).aged(age as f32);
        cards::slide(&mut c, index, &s, &pal);
        ui.painter_at(slide).extend(c.shapes);

        // Clicking a slide's left third goes back, the rest goes on.
        let zone = ui.interact(slide, ui.scope_id().with("recap-story-slide"), Sense::click());
        if zone.clicked()
            && let Some(pos) = zone.interact_pointer_pos()
        {
            if pos.x < slide.left() + slide.width() / 3.0 {
                if index > 0 {
                    go_to = Some(index - 1);
                }
            } else if index + 1 < cards::SLIDES {
                go_to = Some(index + 1);
            }
        }

        let mid = slide.center().y;
        if round(ui, pos2(slide.left() - 46.0, mid), icon::CHEVRON_LEFT, tr!("recap-story-back"), index > 0) {
            go_to = Some(index - 1);
        }
        if round(ui, pos2(slide.right() + 46.0, mid), icon::CHEVRON_RIGHT, tr!("recap-story-next"), index + 1 < cards::SLIDES) {
            go_to = Some(index + 1);
        }
        if round(ui, pos2(full.right() - 40.0, full.top() + 40.0), icon::X, tr!("recap-story-close"), true) {
            close = true;
        }
        // The top song plays meanwhile: its name, where there's room, and its sound's switch.
        if let Some(song) = song {
            let at = pos2(full.right() - 94.0, full.top() + 40.0);
            let (glyph, label) = if sound { (icon::VOLUME_2, tr!("ui-mute")) } else { (icon::VOLUME_X, tr!("ui-unmute")) };
            if round(ui, at, glyph, label, true) {
                sound = !sound;
            }
            let shown = theme::anim_bool(ui.ctx(), ui.scope_id().with("recap-story-song"), sound && heard, 0.3);
            let room = (at.x - 34.0 - (slide.right() + 24.0)).min(280.0);
            if shown > 0.0 && room >= 90.0 {
                let artist = song.artist_names();
                let title = super::widgets::galley(ui, &song.title, theme::semibold(14.0), Color32::WHITE.gamma_multiply(shown), room);
                let artist = super::widgets::galley(ui, &artist, theme::regular(12.5), Color32::from_white_alpha(180).gamma_multiply(shown), room);
                let top = at.y - (title.size().y + artist.size().y + 1.0) / 2.0;
                let right = at.x - 34.0;
                ui.painter().galley(pos2(right - title.size().x, top), title.clone(), Color32::WHITE);
                ui.painter().galley(pos2(right - artist.size().x, top + title.size().y + 1.0), artist, Color32::WHITE);
            }
        }

        // Under the slide: its name, and saving it.
        let row_y = slide.bottom() + 38.0;
        ui.painter().text(pos2(slide.left(), row_y), Align2::LEFT_CENTER, format!("{} / {}  ·  {}", index + 1, cards::SLIDES, cards::slide_name(index)), theme::semibold(13.0), Color32::from_white_alpha(200));
        let label = if busy { tr!("recap-saving") } else { tr!("recap-save-slide") };
        let pw = pill_width(ui, label, Some(icon::DOWNLOAD));
        let pill_rect = Rect::from_min_size(pos2(slide.right() - pw, row_y - 18.0), vec2(pw, 36.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pill_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.add_enabled_ui(!busy, |ui| {
            if pill(ui, label, Some(icon::DOWNLOAD), true).clicked() {
                save = true;
            }
        });
    });
    if modal.should_close() {
        close = true;
    }
    if let Some(story) = app.recap.story.as_mut()
        && let Some(i) = go_to
    {
        story.go(i, now);
    }
    app.recap.story_sound = sound;
    if save {
        start(app, Picture::Slide(index), Dest::Pictures);
    }
    if close {
        app.recap.story = None;
    }
}

pub fn studio(app: &mut App, ctx: &egui::Context) {
    let Some(s) = app.recap.stats().filter(|s| !s.is_empty()) else {
        app.recap.studio = false;
        return;
    };
    let lead = tint(app, ctx, &s);
    let pal = cards::palette(app.recap.look, lead);
    let busy = app.recap.job.as_ref().map(Job::what);
    let screen = ctx.content_rect();
    let width = (screen.width() - 48.0).clamp(320.0, 1280.0);
    let height = (screen.height() - 48.0).clamp(320.0, 820.0);
    let narrow = width < 760.0;
    let mut close = false;
    let mut dest = None;
    let mut format = app.recap.format;
    let mut look = app.recap.look;
    let tints = &app.recap.tints;
    // A card drawn over a rect, whatever its size there.
    let draw = |ui: &Ui, rect: Rect, f: Format, pal: &Palette| {
        let mut c = screen_canvas(ui.ctx(), rect.min, rect.width() / f.size().0 as f32, tints);
        cards::card(&mut c, f, &s, pal);
        ui.painter_at(rect).extend(c.shapes);
    };
    let modal = egui::Modal::new(egui::Id::unique("recap-studio")).frame(notes::surface()).backdrop_color(theme::shade(0.6)).show(ctx, |ui| {
        ui.set_width(width);
        ui.set_height(height);
        let outer = ui.max_rect();
        let stage = Rect::from_min_size(outer.min, if narrow { vec2(width, (height - UNDER).max(height * 0.5)) } else { vec2(width - SIDE, height) });
        let side = Rect::from_min_max(if narrow { stage.left_bottom() } else { stage.right_top() }, outer.max);

        // The stage, in the look's own color: the card as it will be, and the others under it.
        let r = theme::panel_radius();
        ui.painter().rect_filled(stage, egui::CornerRadius { nw: r, sw: if narrow { 0 } else { r }, ne: if narrow { r } else { 0 }, se: 0 }, pal.bg2);
        let strip_h = strip(ui, stage, &pal, &draw, &mut format);
        let pad = if narrow { 16.0 } else { 36.0 };
        let room = Rect::from_min_max(stage.min, pos2(stage.right(), stage.bottom() - strip_h)).shrink(pad);
        let card = fitted(room, format);
        super::widgets::soft_shadow(ui, card, 4.0, 34.0, 0.45);
        draw(ui, card, format, &pal);

        let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side.shrink2(vec2(22.0, 20.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut side_ui;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr!("recap-share-card")).font(theme::bold(22.0)).color(theme::text()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    let resp = super::widgets::named(resp, tr!("recap-story-close"));
                    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                    ui.painter().circle_filled(r.center(), 15.0, theme::glass(0.04 + 0.08 * h));
                    icon_at(ui, r.center(), icon::X, 16.0, theme::text_dim());
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        close = true;
                    }
                });
            });
            let (w_px, h_px) = format.size();
            ui.label(egui::RichText::new(format!("{}  ·  {w_px} × {h_px}", cards::period_title(&s))).font(theme::regular(13.0)).color(theme::text_dim()));
            ui.add_space(16.0);

            ui.label(egui::RichText::new(tr!("recap-look")).font(theme::semibold(14.0)).color(theme::text()));
            // The card itself in each look: two a row, or all four in a short panel with the width.
            let a_row = if narrow && width >= 480.0 { 4 } else { 2 };
            let tall = ((ui.available_height() - ACTIONS - 14.0) / 2.0 - ui.spacing().item_spacing.y).clamp(110.0, 172.0);
            let tall = if a_row == 4 { 110.0 } else { tall };
            let tile = vec2(((ui.available_width() - 10.0 * (a_row - 1) as f32) / a_row as f32).floor(), tall.floor());
            for row in Look::ALL.chunks(a_row) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for &l in row {
                        if look_tile(ui, l, format, &cards::palette(l, lead), &draw, look == l, tile).clicked() {
                            look = l;
                        }
                    }
                });
            }

            // Making the picture, at the foot of the panel when there's room above it.
            ui.add_space((ui.available_height() - ACTIONS).max(14.0));
            let full = ui.available_width();
            ui.add_enabled_ui(busy.is_none(), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                if pill_at_least(ui, tr!("recap-copy-png"), Some(icon::COPY), true, full).clicked() {
                    dest = Some(Dest::Clipboard);
                }
                let two = [(tr!("recap-save-png"), icon::DOWNLOAD, Dest::Pictures), (tr!("recap-save-as"), icon::FOLDER_OPEN, Dest::Pick)];
                let half = ((full - 8.0) / 2.0).floor();
                // Side by side unless a label is too long for its half.
                let each = if two.iter().all(|t| pill_width(ui, t.0, Some(t.1)) <= half) { half } else { full };
                ui.horizontal_wrapped(|ui| {
                    for (label, glyph, to) in two {
                        if pill_at_least(ui, label, Some(glyph), false, each).clicked() {
                            dest = Some(to);
                        }
                    }
                });
            });
            let note = if busy == Some(Picture::Card(format)) { tr!("recap-making") } else { tr!("recap-save-note") };
            ui.add(egui::Label::new(egui::RichText::new(note).font(theme::regular(12.0)).color(theme::text_faint())).wrap());
        });
    });
    if modal.should_close() {
        close = true;
    }
    app.recap.format = format;
    app.recap.look = look;
    if let Some(d) = dest {
        start(app, Picture::Card(format), d);
    }
    if close {
        app.recap.studio = false;
    }
}

/// The studio's panel beside the stage, and its buttons' height with the note under them.
const SIDE: f32 = 324.0;
const ACTIONS: f32 = 126.0;
/// The panel's height when it sits under the stage instead.
const UNDER: f32 = 388.0;

/// The biggest a card of this format gets in `room`, in its middle.
fn fitted(room: Rect, f: Format) -> Rect {
    let (w, h) = f.size();
    let size = vec2(w as f32, h as f32);
    let scale = (room.width() / size.x).min(room.height() / size.y).max(0.01);
    Rect::from_center_size(room.center(), size * scale)
}

/// Every format at one height along the stage's foot, to pick from. Returns how much of
/// the stage it takes.
fn strip(ui: &Ui, stage: Rect, pal: &Palette, draw: &impl Fn(&Ui, Rect, Format, &Palette), on: &mut Format) -> f32 {
    const LABEL: f32 = 26.0;
    let ratio = |f: Format| f.size().0 as f32 / f.size().1 as f32;
    let gap = if stage.width() < 560.0 { 10.0 } else { 20.0 };
    let room = stage.width() - 32.0 - gap * (Format::ALL.len() - 1) as f32;
    let h = (room / Format::ALL.map(ratio).iter().sum::<f32>()).min(84.0);
    let total = Format::ALL.map(|f| ratio(f) * h).iter().sum::<f32>() + gap * (Format::ALL.len() - 1) as f32;
    let mut x = stage.center().x - total / 2.0;
    let top = stage.bottom() - LABEL - 14.0 - h;
    for f in Format::ALL {
        let r = Rect::from_min_size(pos2(x, top), vec2(ratio(f) * h, h));
        let resp = ui.interact(r.with_max_y(r.bottom() + LABEL), ui.scope_id().with(("recap-format", f)), Sense::click());
        let resp = super::widgets::named(resp, f.name()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let hover = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        let picked = theme::anim_bool(ui.ctx(), resp.id.with("on"), *on == f, 0.16);
        // The card and the stage can be the same color, so each stands on an edge of its own.
        ui.painter().rect_filled(r.expand(1.0), 0.0, pal.ink.gamma_multiply(0.16));
        draw(ui, r, f, pal);
        let ring = picked.max(0.35 * hover);
        if ring > 0.0 {
            ui.painter().rect_stroke(r.expand(4.0), 0.0, egui::Stroke::new(2.0, pal.ink.gamma_multiply(ring)), egui::StrokeKind::Outside);
        }
        let color = pal.ink.gamma_multiply(0.66 + 0.34 * picked.max(hover));
        let font = if *on == f { theme::semibold(12.0) } else { theme::regular(12.0) };
        let g = super::widgets::galley(ui, f.name(), font, color, r.width() + gap - 4.0);
        ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.bottom() + 11.0), g, color);
        super::widgets::focus_ring(ui, &resp, r.expand(4.0), 0.0);
        if resp.clicked() {
            *on = f;
        }
        x += r.width() + gap;
    }
    h + LABEL + 14.0
}

/// A look to pick: the card in it, its name under it.
fn look_tile(ui: &mut Ui, look: Look, f: Format, pal: &Palette, draw: &impl Fn(&Ui, Rect, Format, &Palette), on: bool, size: egui::Vec2) -> egui::Response {
    const RADIUS: f32 = 10.0;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = super::widgets::named(resp, look.name()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let tile = rect.with_max_y(rect.bottom() - 26.0).shrink(2.0);
    let hover = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().rect_filled(tile, RADIUS, pal.bg2);
    draw(ui, fitted(tile.shrink(10.0), f), f, pal);
    let (w, ring) = if on { (2.0, theme::text()) } else { (1.0, theme::glass(0.14 + 0.3 * hover)) };
    ui.painter().rect_stroke(tile, RADIUS, egui::Stroke::new(w, ring), egui::StrokeKind::Outside);
    let color = if on { theme::text() } else { theme::text_dim() };
    let g = super::widgets::galley(ui, look.name(), if on { theme::semibold(12.5) } else { theme::regular(12.5) }, color, size.x);
    ui.painter().galley(pos2(tile.left() + 1.0, tile.bottom() + 6.0), g, color);
    super::widgets::focus_ring(ui, &resp, tile, RADIUS);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_name_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("recap-unique-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = "aeri-30-days-discord.png";
        assert_eq!(save_new(&dir, name, b"a").unwrap(), dir.join(name));
        assert_eq!(save_new(&dir, name, b"b").unwrap(), dir.join("aeri-30-days-discord (2).png"));
        assert_eq!(save_new(&dir, name, b"c").unwrap(), dir.join("aeri-30-days-discord (3).png"));
        assert_eq!(std::fs::read(dir.join(name)).unwrap(), b"a");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
