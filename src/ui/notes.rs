//! Release notes: a small renderer for GitHub release bodies (headings, paragraphs,
//! bullets, **bold**, `code`, [links](…)), the dialog shown when an update is ready
//! (or to read a version's notes), and the card shown after updating.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Margin, Stroke, Ui, vec2};

use super::{App, widgets};
use crate::theme::{self, icon};

pub enum Block {
    Heading(String),
    Para(String),
    Bullet(String),
}

pub fn parse(md: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut para = String::new();
    let flush = |para: &mut String, out: &mut Vec<Block>| {
        if !para.trim().is_empty() {
            out.push(Block::Para(para.trim().to_owned()));
        }
        para.clear();
    };
    for line in md.lines() {
        let t = line.trim();
        if t.is_empty() {
            flush(&mut para, &mut out);
        } else if t.starts_with('#') {
            flush(&mut para, &mut out);
            out.push(Block::Heading(t.trim_start_matches('#').trim().to_owned()));
        } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            flush(&mut para, &mut out);
            out.push(Block::Bullet(b.trim().to_owned()));
        } else if let (true, Some(Block::Bullet(b))) = (para.is_empty(), out.last_mut()) {
            // A wrapped bullet continues on the next line.
            b.push(' ');
            b.push_str(t);
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(t);
        }
    }
    flush(&mut para, &mut out);
    out
}

/// An inline run of text: bold or not, and the address it opens when it's a link.
#[derive(Debug, PartialEq)]
struct Span {
    text: String,
    bold: bool,
    link: Option<String>,
}

/// A bare address in the text: `http(s)://` up to the next space, without the
/// sentence's closing punctuation.
fn bare_url(s: &str) -> Option<usize> {
    if !(s.starts_with("https://") || s.starts_with("http://")) {
        return None;
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    let url = s[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '\'', '"']);
    (url.len() > "https://".len()).then_some(url.len())
}

/// Inline spans. Links keep their text and their address; code loses its backticks.
fn spans(s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut push = |t: &str, bold: bool, link: Option<&str>| match out.last_mut() {
        Some(prev) if prev.bold == bold && prev.link.is_none() && link.is_none() => prev.text.push_str(t),
        _ => out.push(Span { text: t.to_owned(), bold, link: link.map(str::to_owned) }),
    };
    let mut rest = s;
    let mut bold = false;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("**") {
            bold = !bold;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('`') {
            let end = r.find('`').unwrap_or(r.len());
            push(&r[..end], bold, None);
            rest = r.get(end + 1..).unwrap_or("");
        } else if let Some(r) = rest.strip_prefix('[')
            && let Some(close) = r.find("](")
            && let Some(end) = r[close..].find(')')
        {
            let url = r[close + 2..close + end].trim();
            let link = (url.starts_with("https://") || url.starts_with("http://")).then_some(url);
            push(&r[..close], bold, link);
            rest = &r[close + end + 1..];
        } else if let Some(n) = bare_url(rest) {
            push(&rest[..n], bold, Some(&rest[..n]));
            rest = &rest[n..];
        } else {
            let next = rest
                .char_indices()
                .skip(1)
                .find(|&(i, c)| matches!(c, '*' | '`' | '[') || (c == 'h' && bare_url(&rest[i..]).is_some()))
                .map_or(rest.len(), |(i, _)| i);
            push(&rest[..next], bold, None);
            rest = &rest[next..];
        }
    }
    out
}

fn plain(s: &str) -> String {
    spans(s).into_iter().map(|s| s.text).collect()
}

fn link_color() -> Color32 {
    if theme::light() { Color32::from_rgb(0, 102, 204) } else { Color32::from_rgb(62, 166, 255) }
}

/// The laid-out text and its links, as char ranges into it.
fn job(text: &str, size: f32, color: Color32, width: f32) -> (LayoutJob, Vec<(std::ops::Range<usize>, String)>) {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut links = Vec::new();
    let mut at = 0;
    for s in spans(text) {
        let font = if s.bold { theme::semibold(size) } else { theme::regular(size) };
        let color = if s.link.is_some() { link_color() } else if s.bold { theme::text() } else { color };
        let n = s.text.chars().count();
        if let Some(url) = s.link {
            links.push((at..at + n, url));
        }
        at += n;
        job.append(&s.text, 0.0, TextFormat { font_id: font, color, line_height: Some(size * 1.5), ..Default::default() });
    }
    (job, links)
}

/// Lays out and paints the text at `pos` inside `rect`, and makes its links
/// clickable: a hand over one, an underline while hovered, and a click opens it.
fn rich_text(ui: &mut Ui, text: &str, size: f32, color: Color32, width: f32, rect: egui::Rect, pos: egui::Pos2) {
    let (job, links) = job(text, size, color, width);
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(pos, g.clone(), color);
    if links.is_empty() {
        return;
    }
    // Each link's boxes, one per row it covers.
    let mut boxes: Vec<(usize, egui::Rect)> = Vec::new();
    let mut idx = 0;
    for row in &g.rows {
        for glyph in &row.row.glyphs {
            if let Some(l) = links.iter().position(|(r, _)| r.contains(&idx)) {
                let r = glyph.logical_rect().translate(row.pos.to_vec2() + pos.to_vec2());
                match boxes.last_mut() {
                    Some((pl, b)) if *pl == l && (b.center().y - r.center().y).abs() < 1.0 => *b = b.union(r),
                    _ => boxes.push((l, r)),
                }
            }
            idx += 1;
        }
        idx += usize::from(row.ends_with_newline);
    }
    let id = ui.scope_id().with(("notes-links", rect.min.x as i32, rect.min.y as i32));
    let resp = ui.interact(rect, id, egui::Sense::click());
    let Some(p) = resp.hover_pos() else { return };
    let Some(&(l, _)) = boxes.iter().find(|(_, b)| b.contains(p)) else { return };
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    for (_, b) in boxes.iter().filter(|(bl, _)| *bl == l) {
        let y = b.center().y + size * 0.55;
        ui.painter().line_segment([egui::pos2(b.left(), y), egui::pos2(b.right(), y)], Stroke::new(1.0, link_color()));
    }
    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&links[l].1));
    }
}

/// The notes laid out like the release page: section headings, paragraphs, bullets.
pub fn show(ui: &mut Ui, blocks: &[Block], size: f32) {
    let width = ui.available_width();
    let body = body_color();
    for (i, b) in blocks.iter().enumerate() {
        match b {
            Block::Heading(t) => {
                if i > 0 {
                    ui.add_space(12.0);
                }
                let g = widgets::galley(ui, &plain(t), theme::semibold(size + 1.0), theme::text(), width);
                ui.label(g);
                ui.add_space(4.0);
            }
            Block::Para(t) => {
                let h = ui.fonts_mut(|f| f.layout_job(job(t, size, body, width).0)).size().y;
                let (rect, _) = ui.allocate_exact_size(vec2(width, h), egui::Sense::hover());
                rich_text(ui, t, size, body, width, rect, rect.min);
                ui.add_space(6.0);
            }
            Block::Bullet(t) => {
                let h = ui.fonts_mut(|f| f.layout_job(job(t, size, body, width - 18.0).0)).size().y;
                let (rect, _) = ui.allocate_exact_size(vec2(width, h), egui::Sense::hover());
                let dot = egui::pos2(rect.left() + 6.0, rect.top() + size * 0.75);
                ui.painter().circle_filled(dot, 2.2, body);
                rich_text(ui, t, size, body, width - 18.0, rect, rect.min + vec2(18.0, 0.0));
                ui.add_space(4.0);
            }
        }
    }
}

/// The card's short list: feature headings and bullets (first sentence), up to
/// three, plus how many more there are. A "Fixes" heading isn't an item itself.
pub fn summary(blocks: &[Block]) -> (Vec<String>, usize) {
    let mut items = Vec::new();
    for b in blocks {
        match b {
            Block::Heading(t) if !t.to_lowercase().starts_with("fix") => items.push(plain(t)),
            Block::Bullet(t) => {
                let t = plain(t);
                let first = t.find(". ").map_or(t.as_str(), |i| &t[..i]);
                items.push(first.trim_end_matches('.').to_owned());
            }
            _ => {}
        }
    }
    let more = items.len().saturating_sub(3);
    items.truncate(3);
    (items, more)
}

/// The notes' paragraphs and bullets.
fn body_color() -> Color32 {
    if theme::light() { theme::text() } else { Color32::from_gray(225) }
}

/// Lines between parts of the card.
fn rule_color() -> Color32 {
    if theme::light() { Color32::from_gray(222) } else { Color32::from_gray(44) }
}

/// Frost behind a modal, sheet, or dialog when the Liquid Glass shader is active.
#[allow(dead_code)]
pub fn frost_modal(painter: &egui::Painter, rect: egui::Rect, radius: f32) {
    if !crate::shader::glass_ready() {
        return;
    }
    let look = crate::preset::active()
        .app
        .glass
        .dialog
        .map_or([8.5, 1.62, 1.05], |[b, s, c]| [b.min(8.5), s.max(1.72), c]);
    crate::shader::frost(painter, rect, crate::shader::Frost { look, radius, opacity: 1.0, fade: 0.0 });
}

/// Underdamped popover spring (`0.0 -> 1.0`) that automatically resets whenever a modal
/// or dialog was closed for at least one frame, so every open feels buoyant and fresh.
pub(super) fn popover_open(ctx: &egui::Context, id: egui::Id) -> f32 {
    if theme::anim_off() {
        return 1.0;
    }
    let frame = ctx.cumulative_frame_nr();
    let frame_key = id.with("pop-frame");
    let state_key = id.with("pop-state");
    let last_frame = ctx.data(|d| d.get_temp::<u64>(frame_key));
    let reopened = last_frame.is_none_or(|prev| frame > prev.saturating_add(1));
    let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05) * theme::anim_speed();
    let cfg = theme::SpringConfig::popover();
    let (val, settled) = ctx.data_mut(|d| {
        d.insert_temp(frame_key, frame);
        let st = d.get_temp_mut_or_insert_with(state_key, || theme::SpringState::new(0.0, cfg));
        if reopened {
            *st = theme::SpringState::new(0.0, cfg);
        }
        st.config = cfg;
        let v = st.step(1.0, dt);
        (v, st.settled(1.0))
    });
    if !settled {
        ctx.request_repaint();
    }
    val
}

/// Apply pure crystal glass frost, subtle sheen, and `SpringConfig::popover()` scale/drop
/// animation to a modal/window layer without double-frosting through `widgets::modal_extras`.
pub(super) fn modal_glass(ctx: &egui::Context, id: egui::Id, look: [f32; 3], radius: f32) -> f32 {
    let pop = popover_open(ctx, id);
    let pop_clamped = pop.clamp(0.0, 1.0);
    let preset_look = &crate::preset::active().app;
    let Some(rect) = ctx.memory(|m| m.area_rect(id)) else {
        return pop_clamped;
    };
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let c = rect.center().to_vec2();
    let scale = (0.93 + 0.07 * pop).clamp(0.90, 1.06);
    let dy = (1.0 - pop) * -12.0;
    ctx.set_transform_layer(
        layer,
        egui::emath::TSTransform::from_translation(c + vec2(0.0, dy))
            * egui::emath::TSTransform::from_scaling(scale)
            * egui::emath::TSTransform::from_translation(-c),
    );
    if crate::shader::glass_ready() {
        let painter = ctx.layer_painter(layer);
        let resolved = preset_look
            .glass
            .dialog
            .map_or(look, |[b, s, k]| [b.min(look[0]), s.max(look[1]), k]);
        crate::shader::frost(&painter, rect, crate::shader::Frost { look: resolved, radius, opacity: pop_clamped, fade: 0.0 });
        theme::liquid_sheen_rect(&painter, rect, radius, !theme::light(), 0.28 * pop_clamped);
    }
    if preset_look.dialog_bottom_line {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("dialog-line")));
        p.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, theme::glass(preset_look.menu_border.max(0.2))));
    }
    pop_clamped
}

pub(super) fn surface() -> egui::Frame {
    let look = &crate::preset::active().app;
    let is_dark = !theme::light();
    let wanted = look.menu_look.dialog_alpha.unwrap_or(look.menu_look.alpha);
    let glass = crate::shader::glass_ready();
    let fill = if glass {
        let alpha = if is_dark {
            if wanted >= 0.85 { 0.10 } else { wanted.clamp(0.08, 0.14) }
        } else if wanted >= 0.85 {
            0.18
        } else {
            wanted.clamp(0.14, 0.24)
        };
        let base = if is_dark {
            crate::preset::colour(&look.menu_color).unwrap_or(Color32::from_rgb(26, 24, 34))
        } else {
            Color32::from_rgb(246, 248, 255)
        };
        theme::with_alpha(base, alpha)
    } else if theme::light() {
        theme::surface_fill()
    } else {
        let alpha = wanted.max(0.85);
        crate::preset::colour(&look.menu_color).map_or(Color32::from_gray(28), |c| theme::with_alpha(c, alpha))
    };
    let stroke = if look.dialog_bottom_line || glass {
        Stroke::NONE
    } else {
        Stroke::new(1.0, rule_color())
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(24))
        .shadow(egui::epaint::Shadow { offset: [0, 18], blur: 56, spread: 0, color: theme::shade(if is_dark { 0.34 } else { 0.14 }) })
}

fn hline(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, rule_color());
}

pub fn github_link(ui: &mut Ui) {
    ui.hyperlink_to(egui::RichText::new(crate::tr!("window-release-notes-github")).font(theme::regular(13.0)).color(link_color()), crate::update::RELEASES);
}

/// What the notes dialog shows: a downloaded update (with Restart), or a version's notes.
#[derive(Clone)]
pub struct NotesDialog {
    pub version: String,
    pub ready: bool,
}

pub fn dialog(app: &mut App, ctx: &egui::Context) {
    if app.move_downloads.moving() {
        return;
    }
    let Some(d) = app.notes_dialog.clone() else { return };
    let body = app.updater.as_ref().and_then(|u| u.notes(&d.version));
    // For a packaged copy, which can't install it itself: the new package to download,
    // except in a Flatpak, which Flatpak updates.
    let available = app.updater.as_ref().and_then(|u| match u.state() {
        crate::update::State::Available { version, url } if d.ready && version == d.version => Some(url),
        _ => None,
    });
    let deb_url = available.clone().filter(|_| !crate::update::flatpak());
    // Only while that version is still the one downloaded: a later check moves the
    // state on (an Available one to Checking), and Restart would then install nothing.
    let ready = app.updater.as_ref().is_some_and(|u| matches!(u.state(), crate::update::State::Ready { version, .. } if d.ready && version == d.version));
    let (mut close, mut restart, mut dismiss_update) = (false, false, false);
    let accent = app.accent_color();
    let modal_id = egui::Id::unique("release-notes");
    let pop = modal_glass(ctx, modal_id, [8.5, 1.62, 1.05], 24.0);
    let modal = egui::Modal::new(modal_id).frame(surface()).backdrop_color(theme::shade((if crate::shader::glass_ready() { 0.14 } else { 0.45 }) * pop)).show(ctx, |ui| {
        ui.multiply_opacity(pop);
        let w = 540.0_f32.min(ctx.content_rect().width() - 48.0);
        ui.set_width(w);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 24, bottom: 18 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::icon_at(ui, ui.cursor().min + vec2(8.0, 8.0), icon::SPARKLES, 15.0, accent);
                ui.add_space(22.0);
                let label = if available.is_some() { crate::tr!("window-update-available") } else if ready { crate::tr!("window-update-ready") } else { crate::tr!("settings-whats-new") };
                let mut j = LayoutJob::default();
                j.append(&crate::i18n::upper(label), 0.0, TextFormat { font_id: theme::semibold(12.0), color: theme::text_dim(), extra_letter_spacing: 1.0, ..Default::default() });
                ui.label(j);
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("Aeri {}", d.version)).font(theme::bold(26.0)).color(theme::text()));
            ui.add_space(6.0);
            let sub = if available.is_some() {
                crate::tr!("window-notes-status", version = crate::update::current_version(), step = crate::update::package_step())
            } else if ready {
                crate::tr!("window-installed-when-closed", version = d.version.as_str())
            } else if d.version == crate::update::current_version() {
                crate::tr!("window-current-version").to_owned()
            } else {
                // An update's dialog whose state a later check has moved on.
                crate::tr!("window-release-available", version = d.version.as_str())
            };
            ui.label(egui::RichText::new(sub).font(theme::regular(13.5)).color(theme::text_dim()));
        });
        hline(ui);
        let max_h = (ctx.content_rect().height() - 330.0).clamp(160.0, 460.0);
        egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 18, bottom: 18 }).show(ui, |ui| {
                match &body {
                    Some(md) => show(ui, &parse(md), 14.0),
                    None => {
                        ui.horizontal(|ui| {
                            widgets::loader(ui);
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(crate::tr!("window-loading-notes")).color(theme::text_dim()));
                        });
                    }
                }
                ui.add_space(8.0);
                github_link(ui);
            });
        });
        hline(ui);
        egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 16, bottom: 16 }).show(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if let Some(url) = &deb_url {
                    if widgets::pill(ui, crate::tr!("settings-download"), None, true).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        close = true;
                    }
                    if widgets::pill(ui, crate::tr!("window-later"), None, false).clicked() {
                        close = true;
                        dismiss_update = true;
                    }
                } else if available.is_some() {
                    if widgets::pill(ui, crate::tr!("ui-close"), None, true).clicked() {
                        close = true;
                        dismiss_update = true;
                    }
                } else if ready {
                    restart = widgets::pill(ui, crate::tr!("settings-restart-to-update"), None, true).clicked();
                    if widgets::pill(ui, crate::tr!("window-later"), None, false).clicked() {
                        close = true;
                        dismiss_update = true;
                    }
                } else {
                    close = widgets::pill(ui, crate::tr!("ui-close"), None, true).clicked();
                }
            });
        });
    });
    if dismiss_update {
        app.update_dismissed = Some(d.version.clone());
    }
    if close || modal.should_close() {
        app.notes_dialog = None;
        // A question may have waited for it.
        ctx.request_repaint();
    }
    if restart {
        app.notes_dialog = None;
        app.restart_to_update(ctx);
    }
}

/// "Updated to X" in the corner on the first launch of a new version.
pub fn card(app: &mut App, ctx: &egui::Context) {
    if app.move_downloads.pending() {
        return;
    }
    let Some(version) = app.whats_new.clone() else { return };
    let Some(md) = app.updater.as_ref().and_then(|u| u.notes(&version)) else { return };
    let (items, more) = summary(&parse(&md));
    if items.is_empty() {
        app.whats_new = None;
        return;
    }
    let screen = ctx.content_rect();
    let at = egui::pos2(screen.right() - 24.0, screen.bottom() - app.bar_height() - 20.0);
    let t = theme::anim_bool(ctx, "whats-new-in", true, 0.35);
    // A see-through dialog fill needs its frost here too.
    let card_id = egui::Id::unique("whats-new");
    let _pop = modal_glass(ctx, card_id, [8.5, 1.62, 1.05], 24.0);
    let (mut dismiss, mut all) = (false, false);
    egui::Area::new(card_id)
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(at + vec2(0.0, 16.0 * (1.0 - t)))
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            surface().inner_margin(Margin { left: 18, right: 12, top: 14, bottom: 16 }).show(ui, |ui| {
                ui.set_width(330.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(crate::tr!("window-updated", version = version.as_str())).font(theme::semibold(15.0)).color(theme::text()));
                        ui.add_space(3.0);
                        ui.label(egui::RichText::new(crate::tr!("window-what-changed")).font(theme::regular(13.0)).color(theme::text_dim()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        dismiss = widgets::icon_button(ui, icon::X, 16.0, crate::tr!("window-dismiss"), false).clicked();
                    });
                });
                ui.add_space(10.0);
                let mut lines: Vec<String> = items.clone();
                if more > 0 {
                    lines.push(crate::tr!("window-more-changes", count = more));
                }
                for (i, l) in lines.iter().enumerate() {
                    let faint = more > 0 && i == lines.len() - 1;
                    let color = if faint { theme::text_dim() } else { body_color() };
                    let mut j = LayoutJob::single_section(l.clone(), TextFormat { font_id: theme::regular(13.5), color, ..Default::default() });
                    j.wrap.max_width = 300.0;
                    j.wrap.max_rows = 1;
                    let g = ui.fonts_mut(|f| f.layout_job(j));
                    let (rect, _) = ui.allocate_exact_size(vec2(318.0, 22.0), egui::Sense::hover());
                    if !faint {
                        ui.painter().circle_filled(egui::pos2(rect.left() + 5.0, rect.center().y), 2.2, color);
                    }
                    ui.painter().galley(egui::pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, color);
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    all = widgets::pill(ui, crate::tr!("window-all-notes"), None, true).clicked();
                    dismiss |= widgets::pill(ui, crate::tr!("window-got-it"), None, false).clicked();
                });
            });
        });
    if all {
        app.notes_dialog = Some(NotesDialog { version: version.clone(), ready: false });
    }
    if all || dismiss {
        app.whats_new = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MD: &str = "## Uploads\n\nPick **files** or drop them.\n\n## Fixes\n\n- Mixes play again. They broke in 0.2.9.\n- Icons are `centred`\n  in their buttons.\n- See [the notes](https://example.com).\n";

    #[test]
    fn parses_release_markdown() {
        let b = parse(MD);
        assert!(matches!(&b[0], Block::Heading(t) if t == "Uploads"));
        assert!(matches!(&b[1], Block::Para(t) if t == "Pick **files** or drop them."));
        assert!(matches!(&b[4], Block::Bullet(t) if t == "Icons are `centred` in their buttons."));
        let sp = |t: &str, bold, link: Option<&str>| Span { text: t.into(), bold, link: link.map(Into::into) };
        assert_eq!(spans("Pick **files** now"), vec![sp("Pick ", false, None), sp("files", true, None), sp(" now", false, None)]);
        assert_eq!(plain("See [the notes](https://example.com)."), "See the notes.");
        assert_eq!(spans("See [the notes](https://example.com)."), vec![sp("See ", false, None), sp("the notes", false, Some("https://example.com")), sp(".", false, None)]);
        assert_eq!(
            spans("Join https://discord.gg/abc. Or http://x.io"),
            vec![sp("Join ", false, None), sp("https://discord.gg/abc", false, Some("https://discord.gg/abc")), sp(". Or ", false, None), sp("http://x.io", false, Some("http://x.io"))]
        );
        assert_eq!(spans("happy hours"), vec![sp("happy hours", false, None)]);
    }

    /// A click on a link in the notes, a written one or a bare address, opens it;
    /// a click on the text beside it doesn't.
    #[test]
    fn links_in_the_notes_open_when_clicked() {
        use egui::{Event, Modifiers, PointerButton, RawInput, Rect};
        let opened = |md: &str, dx: f32| {
            let ctx = egui::Context::default();
            let blocks = parse(md);
            let top = std::cell::Cell::new(egui::Pos2::ZERO);
            let frame = |events: Vec<Event>| {
                let raw = RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(500.0, 300.0))), events, ..Default::default() };
                let mut out = ctx.run_ui(raw, |ui| {
                    top.set(ui.next_widget_position());
                    show(ui, &blocks, 14.0);
                });
                out.textures_delta.clear();
                out.platform_output.commands.into_iter().find_map(|c| match c {
                    egui::OutputCommand::OpenUrl(u) => Some(u.url),
                    _ => None,
                })
            };
            frame(vec![]);
            let at = top.get() + vec2(dx, 10.0);
            let press = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            frame(vec![Event::PointerMoved(at)]);
            frame(vec![press(true)]);
            frame(vec![press(false)])
        };
        assert_eq!(opened("[Discord server](https://discord.gg/abc) is open", 10.0).as_deref(), Some("https://discord.gg/abc"));
        assert_eq!(opened("https://discord.gg/abc", 10.0).as_deref(), Some("https://discord.gg/abc"));
        assert_eq!(opened("- [Installer](https://example.com/a.exe) for Windows", 28.0).as_deref(), Some("https://example.com/a.exe"));
        assert_eq!(opened("Some words first, then [a link](https://example.com)", 10.0), None);
    }

    #[test]
    fn summary_takes_features_then_first_sentences() {
        let (items, more) = summary(&parse(MD));
        assert_eq!(items, vec!["Uploads", "Mixes play again", "Icons are centred in their buttons"]);
        assert_eq!(more, 1);
    }
}
