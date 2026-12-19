//! The Recap's story (four slides, full screen) and its share card studio, and the
//! pictures both save: drawn with the same code as on screen, at full size, off the UI thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use egui::{Align2, Color32, Key, Modifiers, Rect, Sense, Ui, pos2, vec2};

use super::recap::cover_url;
use super::recap_cards::{self as cards, Canvas, Covers, Export, Format, Layout, Look, Palette, Picture};
use super::widgets::{icon_at, pill};
use super::{App, notes};
use crate::recap::Stats;
use crate::theme::{self, icon};

/// How long a picture waits for covers still loading before it's made without them.
const COVER_WAIT: Duration = Duration::from_secs(4);
const SLIDE_FADE: f64 = 0.28;

pub struct Story {
    pub index: usize,
    since: f64,
}

impl Story {
    pub fn new(now: f64) -> Self {
        Self { index: 0, since: now }
    }

    fn go(&mut self, index: usize, now: f64) {
        if index != self.index && index < cards::SLIDES {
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
    ambient: Option<(Vec<u8>, usize)>,
    urls: Vec<String>,
    started: Instant,
    rx: Option<Receiver<Done>>,
}

impl Job {
    pub fn what(&self) -> Picture {
        self.what
    }
}

fn story_palette(app: &App) -> Palette {
    cards::palette(Look::Cover, app.recap.ambient.accent)
}

fn card_palette(app: &App) -> Palette {
    cards::palette(app.recap.look, app.recap.ambient.accent)
}

fn start(app: &mut App, what: Picture, dest: Dest) {
    if app.recap.job.is_some() {
        return;
    }
    let Some(stats) = app.recap.stats() else { return };
    let pal = match what {
        Picture::Card(_) => card_palette(app),
        Picture::Slide(_) => story_palette(app),
    };
    let side = crate::art::SIZE as usize;
    let ambient = app.recap.ambient.rgba.as_ref().filter(|_| pal.wash).map(|rgba| (rgba.to_vec(), side));
    let urls = cards::urls(&stats);
    app.recap.job = Some(Job { what, dest, stats, pal, ambient, urls, started: Instant::now(), rx: None });
}

/// Moves the picture being made along, and says how it went once it's done.
pub fn tick(app: &mut App, ctx: &egui::Context) {
    let Some(job) = &mut app.recap.job else { return };
    if job.rx.is_none() {
        let mut covers = Vec::new();
        let mut waiting = false;
        for url in &job.urls {
            match ctx.try_load_bytes(&cover_url(url)) {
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
            ambient: job.ambient.take(),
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
    let path = match dest {
        Dest::Clipboard => None,
        Dest::Pictures => match pictures_dir() {
            Some(dir) => Some(unique(&dir, name)),
            None => return Done::Failed(tr!("recap-no-pictures-folder").to_owned()),
        },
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
    let Some(path) = path else {
        let size = [img.width() as usize, img.height() as usize];
        return Done::Copied(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()));
    };
    let saved = cards::png(&img).and_then(|bytes| {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, bytes)?;
        Ok(())
    });
    match saved {
        Ok(()) => Done::Saved(path),
        Err(e) => Done::Failed(e.to_string()),
    }
}

/// Where Save PNG puts pictures: Pictures, else Downloads, else home.
fn pictures_dir() -> Option<PathBuf> {
    let dirs = directories::UserDirs::new()?;
    dirs.picture_dir().or(dirs.download_dir()).map(Path::to_path_buf).or_else(|| Some(dirs.home_dir().to_path_buf()))
}

/// `name` in `dir`, or "name (2).png" and on if that's taken: saving again never
/// overwrites a picture already shared.
fn unique(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "png"));
    (2..10_000).map(|n| dir.join(format!("{stem} ({n}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// A canvas drawing on the window: the window's fonts, the covers from its image cache.
fn screen_canvas<'a>(ctx: &'a egui::Context, origin: egui::Pos2, scale: f32, ambient: Option<egui::TextureId>) -> Canvas<'a> {
    let layout: Layout = Box::new(move |job| ctx.fonts_mut(|f| f.layout_job(job)));
    let covers: Covers = Box::new(move |url| match egui::Image::new(cover_url(url)).load_for_size(ctx, vec2(1200.0, 1200.0)) {
        Ok(egui::load::TexturePoll::Ready { texture }) => Some((texture.id, texture.size)),
        Ok(egui::load::TexturePoll::Pending { .. }) => {
            ctx.request_repaint_after(Duration::from_millis(100));
            None
        }
        Err(_) => None,
    });
    Canvas::new(origin, scale, layout, covers, ambient)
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
    let pal = story_palette(app);
    let ambient = app.recap.ambient.tex.as_ref().map(|t| t.id());
    let busy = app.recap.job.is_some();
    let Some(story) = app.recap.story.as_mut() else { return };
    let (left, right) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowLeft), i.consume_key(Modifiers::NONE, Key::ArrowRight)));
    if left && story.index > 0 {
        story.go(story.index - 1, now);
    }
    if right {
        story.go(story.index + 1, now);
    }
    let index = story.index;
    let fade = ((now - story.since) / SLIDE_FADE).clamp(0.0, 1.0) as f32;
    if fade < 1.0 {
        ctx.request_repaint();
    }

    let mut go_to = None;
    let mut close = false;
    let mut save = false;
    let modal = egui::Modal::new(egui::Id::unique("recap-story")).frame(egui::Frame::NONE).backdrop_color(Color32::from_black_alpha(235)).show(ctx, |ui| {
        let screen = ctx.content_rect();
        let (full, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
        let p = ui.painter();
        // The cover, blurred over the whole screen, under a dark veil.
        p.rect_filled(full, 0.0, pal.bg2);
        if let Some(id) = ambient {
            let aspect = full.width() / full.height().max(1.0);
            let uv = if aspect > 1.0 {
                let h = 1.0 / aspect;
                Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
            } else {
                Rect::from_min_max(pos2(0.5 - aspect / 2.0, 0.0), pos2(0.5 + aspect / 2.0, 1.0))
            };
            p.add(egui::epaint::RectShape::filled(full, 0.0, Color32::from_white_alpha(120)).with_texture(id, uv));
            p.rect_filled(full, 0.0, Color32::from_black_alpha(150));
        }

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
        let mut c = screen_canvas(ctx, slide.min, w / cards::SLIDE.0 as f32, ambient);
        cards::slide(&mut c, index, &s, &pal);
        let mut painter = ui.painter_at(slide);
        painter.set_opacity(0.25 + 0.75 * theme::ease_out(fade));
        painter.extend(c.shapes);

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

        // Under the slide: its name, and saving it.
        let row_y = slide.bottom() + 38.0;
        ui.painter().text(pos2(slide.left(), row_y), Align2::LEFT_CENTER, format!("{} / {}  ·  {}", index + 1, cards::SLIDES, cards::slide_name(index)), theme::semibold(13.0), Color32::from_white_alpha(200));
        let label = if busy { tr!("recap-saving") } else { tr!("recap-save-slide") };
        let pw = super::widgets::pill_width(ui, label, Some(icon::DOWNLOAD));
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
    let pal = card_palette(app);
    let ambient = app.recap.ambient.tex.as_ref().map(|t| t.id());
    let busy = app.recap.job.as_ref().map(Job::what);
    let screen = ctx.content_rect();
    let width = (screen.width() - 48.0).clamp(320.0, 1180.0);
    let height = (screen.height() - 48.0).clamp(320.0, 760.0);
    let narrow = width < 760.0;
    let mut close = false;
    let mut dest = None;
    let modal = egui::Modal::new(egui::Id::unique("recap-studio")).frame(notes::surface()).backdrop_color(theme::shade(0.6)).show(ctx, |ui| {
        ui.set_width(width);
        ui.set_height(height);
        let outer = ui.max_rect();
        let side_w = if narrow { width } else { 320.0 };
        let preview = if narrow {
            Rect::from_min_size(outer.min, vec2(width, height * 0.45))
        } else {
            Rect::from_min_size(outer.min, vec2(width - side_w, height))
        };
        let side = if narrow {
            Rect::from_min_max(pos2(outer.left(), preview.bottom()), outer.max)
        } else {
            Rect::from_min_max(pos2(preview.right(), outer.top()), outer.max)
        };

        // The preview, the card as it will look, fit into its half of the studio.
        let p = ui.painter_at(preview);
        p.rect_filled(preview, egui::CornerRadius { nw: theme::panel_radius(), sw: if narrow { 0 } else { theme::panel_radius() }, ne: if narrow { theme::panel_radius() } else { 0 }, se: 0 }, theme::shade(0.18));
        let (cw, ch) = app.recap.format.size();
        let room = preview.shrink(32.0);
        let scale = (room.width() / cw as f32).min(room.height() / ch as f32).max(0.01);
        let card = Rect::from_center_size(room.center(), vec2(cw as f32 * scale, ch as f32 * scale));
        super::widgets::soft_shadow(ui, card, 10.0, 30.0, 0.5);
        let mut c = screen_canvas(ctx, card.min, scale, ambient);
        cards::card(&mut c, app.recap.format, &s, &pal);
        ui.painter_at(card).extend(c.shapes);
        let (w_px, h_px) = app.recap.format.size();
        ui.painter_at(preview).text(pos2(preview.center().x, preview.bottom() - 14.0), Align2::CENTER_CENTER, format!("{w_px} × {h_px} PNG"), theme::regular(11.5), theme::text_faint());

        let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side.shrink2(vec2(22.0, 20.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut side_ui;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr!("recap-share-card")).font(theme::bold(20.0)).color(theme::text()));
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
            ui.label(egui::RichText::new(cards::period_title(&s)).font(theme::regular(13.0)).color(theme::text_dim()));
            ui.add_space(12.0);
            small_label(ui, tr!("recap-format"));
            for f in Format::ALL {
                if format_row(ui, f, app.recap.format == f).clicked() {
                    app.recap.format = f;
                }
            }
            ui.add_space(12.0);
            small_label(ui, tr!("recap-look"));
            // Two a row, wide enough for their whole names.
            let sw = ((ui.available_width() - 8.0) / 2.0).floor();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for look in Look::ALL {
                    let lp = cards::palette(look, app.recap.ambient.accent);
                    if look_swatch(ui, look, &lp, app.recap.look == look, sw).clicked() {
                        app.recap.look = look;
                    }
                }
            });
            ui.add_space(16.0);
            let this = Picture::Card(app.recap.format);
            let working = busy == Some(this);
            ui.add_enabled_ui(busy.is_none(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    if pill(ui, tr!("recap-copy-png"), Some(icon::COPY), true).clicked() {
                        dest = Some(Dest::Clipboard);
                    }
                    if pill(ui, tr!("recap-save-png"), Some(icon::DOWNLOAD), false).clicked() {
                        dest = Some(Dest::Pictures);
                    }
                    if pill(ui, tr!("recap-save-as"), Some(icon::FOLDER_OPEN), false).clicked() {
                        dest = Some(Dest::Pick);
                    }
                });
            });
            ui.add_space(6.0);
            let note = if working { tr!("recap-making") } else { tr!("recap-save-note") };
            ui.add(egui::Label::new(egui::RichText::new(note).font(theme::regular(12.0)).color(theme::text_faint())).wrap());
        });
    });
    if modal.should_close() {
        close = true;
    }
    if let Some(d) = dest {
        start(app, Picture::Card(app.recap.format), d);
    }
    if close {
        app.recap.studio = false;
    }
}

fn small_label(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text.to_uppercase()).font(theme::bold(10.5)).color(theme::text_faint()));
}

/// A format to pick: its name, and its shape and size under it.
fn format_row(ui: &mut Ui, f: Format, on: bool) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 46.0), Sense::click());
    let resp = super::widgets::named(resp, f.name()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    let fill = if on { theme::glass(0.10) } else { theme::glass(0.05 * h) };
    p.rect_filled(rect, 10.0, fill);
    if on {
        p.rect_stroke(rect, 10.0, egui::Stroke::new(1.5, theme::text().gamma_multiply(0.7)), egui::StrokeKind::Inside);
    }
    // Its shape, small.
    let (fw, fh) = f.size();
    let box_side = 26.0;
    let k = box_side / fw.max(fh) as f32;
    let shape = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(fw as f32 * k, fh as f32 * k));
    p.rect_stroke(shape, 3.0, egui::Stroke::new(1.3, if on { theme::text() } else { theme::text_dim() }), egui::StrokeKind::Inside);
    p.text(pos2(rect.left() + 48.0, rect.top() + 14.0), Align2::LEFT_CENTER, f.name(), theme::semibold(14.0), theme::text());
    p.text(pos2(rect.left() + 48.0, rect.top() + 32.0), Align2::LEFT_CENTER, format!("{}  ·  {fw} × {fh}", f.ratio()), theme::regular(12.0), theme::text_dim());
    super::widgets::focus_ring(ui, &resp, rect, 10.0);
    resp
}

/// A look to pick: a little card in its colors, its name under it.
fn look_swatch(ui: &mut Ui, look: Look, pal: &Palette, on: bool, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 70.0), Sense::click());
    let resp = super::widgets::named(resp, look.name()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let sw = Rect::from_min_size(rect.min, vec2(width, 44.0));
    p.rect_filled(sw, 9.0, pal.bg);
    p.rect_filled(Rect::from_min_size(sw.min + vec2(8.0, 10.0), vec2(28.0, 5.0)), 2.0, pal.ink);
    p.rect_filled(Rect::from_min_size(sw.min + vec2(8.0, 20.0), vec2(18.0, 4.0)), 2.0, pal.dim);
    p.circle_filled(pos2(sw.right() - 14.0, sw.bottom() - 13.0), 7.0, pal.accent);
    let ring = if on { theme::text() } else { theme::glass(0.16) };
    p.rect_stroke(sw, 9.0, egui::Stroke::new(if on { 2.0 } else { 1.0 }, ring), egui::StrokeKind::Outside);
    let g = super::widgets::galley(ui, look.name(), theme::regular(12.0), theme::text_dim(), width);
    ui.painter().galley(pos2(rect.left() + 2.0, sw.bottom() + 6.0), g, theme::text_dim());
    super::widgets::focus_ring(ui, &resp, sw, 9.0);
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
        assert_eq!(unique(&dir, name), dir.join(name));
        std::fs::write(dir.join(name), b"x").unwrap();
        assert_eq!(unique(&dir, name), dir.join("aeri-30-days-discord (2).png"));
        std::fs::write(dir.join("aeri-30-days-discord (2).png"), b"x").unwrap();
        assert_eq!(unique(&dir, name), dir.join("aeri-30-days-discord (3).png"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
