//! Dialogs: new and edited playlists, collaborators, confirmations, and their parts.

use std::collections::{HashSet, VecDeque};

use egui::{Color32, Ui};

use crate::backend::{CoverChange, Req};
use crate::model::{Target, Track};
use crate::theme;
use crate::ytm::Duplicates;

use super::{Action, App, Dialog, NewCover, Page, BackupPrompt, SongCredits, notes, pages, widgets};

/// State for the manual lyrics search and local file import dialog.
pub(super) struct ManualLyrics {
    pub(super) video_id: String,
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) album: String,
    pub(super) duration: String,
    pub(super) track_duration_ms: i32,
    pub(super) searching: bool,
    pub(super) generation: u64,
    pub(super) results: Option<Result<crate::lyrics::LyricsSet, String>>,
    pub(super) import_error: Option<String>,
    /// The import picker, reading the file and parsing it run on their own thread; this is
    /// where it hands back the lyrics, or why it couldn't.
    pub(super) picked_import: std::sync::Arc<std::sync::Mutex<Option<Result<crate::lyrics::Lyrics, String>>>>,
}

/// The most a lyrics file may be: a `.lrc` is a few KiB, and the picker shouldn't read
/// something huge into memory because it was pointed at the wrong file.
const IMPORT_LIMIT: u64 = 2 * 1024 * 1024;

/// Read a picked lyrics file off the UI thread: its size, its encoding (UTF-8 with or
/// without a BOM, or UTF-16 by its BOM), and a message that says which part went wrong.
fn read_import_file(path: &std::path::Path) -> Result<String, String> {
    use std::io::Read;
    let io = |e: std::io::Error| crate::tr!("dialog-lyrics-import-failed", error = e.to_string());
    // Read no more than one byte past the limit, whatever size the file says it is (it can
    // grow while it's read, or be something that has no size).
    let mut bytes = Vec::new();
    std::fs::File::open(path).and_then(|f| f.take(IMPORT_LIMIT + 1).read_to_end(&mut bytes)).map_err(io)?;
    if bytes.len() as u64 > IMPORT_LIMIT {
        return Err(crate::tr!("dialog-lyrics-import-too-large", limit = (IMPORT_LIMIT / 1024 / 1024).to_string()));
    }
    let not_text = || crate::tr!("dialog-lyrics-import-not-utf8").to_owned();
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true).ok_or_else(not_text);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false).ok_or_else(not_text);
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| not_text())
}

/// A UTF-16 file's text, little or big endian, by its BOM. None when it isn't whole
/// UTF-16: an odd byte left over, or a half of a pair on its own.
fn utf16(bytes: &[u8], le: bool) -> Option<String> {
    let (units, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    let units: Vec<u16> = units.iter().map(|c| if le { u16::from_le_bytes(*c) } else { u16::from_be_bytes(*c) }).collect();
    String::from_utf16(&units).ok()
}

/// A picked lyrics file read and parsed (off the UI thread), for a song `song_ms` long.
fn import_lyrics(path: &std::path::Path, song_ms: i32) -> Result<crate::lyrics::Lyrics, String> {
    let text = read_import_file(path)?;
    crate::lyrics::from_local_file(&text, song_ms).ok_or_else(|| crate::tr!("dialog-lyrics-import-empty").to_owned())
}

/// A large download asked about before it starts, even while another dialog is open.
pub(super) struct DownloadConfirmation {
    pub target: Option<Target>,
    pub title: String,
    pub tracks: Vec<Track>,
    pub count: usize,
    pub kept: bool,
    /// A manual request also waiting for this answer, independently of Keep downloaded.
    pub manual: bool,
}

impl DownloadConfirmation {
    fn kept_id(&self) -> Option<&str> {
        match &self.target {
            Some(Target::Playlist(id)) if self.kept => Some(id),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct DownloadConfirmations(VecDeque<DownloadConfirmation>);

impl DownloadConfirmations {
    pub(super) fn push(&mut self, prompt: DownloadConfirmation) {
        if matches!(prompt.target, Some(Target::Playlist(_)))
            && let Some(queued) = self.0.iter_mut().find(|p| p.target == prompt.target)
        {
            // A manual download covers the whole playlist; a kept check can be for new songs only.
            if !queued.manual && prompt.manual {
                *queued = DownloadConfirmation { kept: queued.kept || prompt.kept, ..prompt };
            } else {
                queued.kept |= prompt.kept;
            }
        } else {
            self.0.push_back(prompt);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn contains_kept(&self, id: &str) -> bool {
        self.0.iter().any(|p| p.kept_id() == Some(id))
    }

    pub(super) fn cancel_kept(&mut self, id: &str) {
        self.0.retain_mut(|p| {
            if p.kept_id() == Some(id) {
                p.kept = false;
            }
            p.kept || p.manual
        });
    }

    pub(super) fn clear_kept(&mut self) {
        self.0.retain_mut(|p| {
            p.kept = false;
            p.manual
        });
    }

    fn ask(&mut self, show: impl FnOnce(&DownloadConfirmation) -> Option<bool>) -> Option<(DownloadConfirmation, bool)> {
        let accepted = show(self.0.front()?)?;
        self.0.pop_front().map(|prompt| (prompt, accepted))
    }
}

impl App {
    /// Whether something is open, or waiting to be answered, that a question nobody here
    /// asked for (a theme link's, or about moving the downloads) must not cover or close.
    /// Modals drawn elsewhere count by their layer, which the caller looks at.
    pub(super) fn something_open(&self, ctx: &egui::Context) -> bool {
        self.dialog.is_some()
            || self.done_adds.waiting()
            || !self.download_confirmations.is_empty()
            || self.backup_prompt == BackupPrompt::Open
            || self.notes_dialog.is_some()
            || self.palette.is_open()
            || self.hotkeys.capturing()
            || egui::Popup::is_any_open(ctx)
    }

    pub(super) fn draw_dialog(&mut self, ctx: &egui::Context) {
        if self.move_downloads.moving() {
            return;
        }
        // Done added to playlists that had some of the songs: their questions, one by one,
        // once nothing else is open.
        if self.dialog.is_none() && !self.mini.busy() {
            self.dialog = self.done_adds.next_question();
        }
        // Then a theme link's.
        if self.themes.link_waits() {
            let open = self.something_open(ctx) || self.mini.busy() || ctx.memory(|m| m.top_modal_layer()).is_some();
            if let Some(question) = self.themes.next_question(open) {
                self.dialog = Some(question);
            }
        }
        // Then the one about themes with an update.
        if self.themes.updates.waits() {
            let open = self.something_open(ctx) || self.mini.busy() || ctx.memory(|m| m.top_modal_layer()).is_some();
            if let Some(question) = self.themes.updates.next_question(open) {
                self.dialog = Some(question);
            }
        }
        if self.dialog.is_none() {
            if !self.download_confirmations.is_empty() {
                self.draw_download_confirmation(ctx);
            } else if self.backup_prompt == BackupPrompt::Open {
                if self.backup_stream {
                    self.backup_prompt = BackupPrompt::Hidden;
                    ctx.request_repaint();
                } else {
                    self.backup_stream_dialog(ctx);
                }
            }
            return;
        }
        self.draw_active_dialog(ctx);
        // What waited for it is next, the window about an update of the app too.
        if self.dialog.is_none() {
            ctx.request_repaint();
        }
    }

    /// The code a phone pairs by, and how long it's good for. False once it's closed, or a
    /// phone has used it.
    fn pair_phone_dialog(&mut self, ctx: &egui::Context) -> bool {
        use crate::aerilink::CodeNow;
        use egui::vec2;
        let Some(code) = self.phones.code() else { return false };
        let reached_at = self.phones.reached_at();
        let accent = self.accent_color();
        let id = egui::Id::unique("pair-phone");
        let pop = notes::modal_glass(ctx, id, [2.5, 1.72, 1.05], 24.0);
        let modal = egui::Modal::new(id).frame(notes::surface()).backdrop_color(theme::shade((if crate::shader::glass_ready() { 0.14 } else { 0.45 }) * pop)).show(ctx, |ui| {
            ui.multiply_opacity(pop);
            ui.set_width(440.0_f32.min(ctx.content_rect().width() - 48.0));
            egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.label(egui::RichText::new(crate::tr!("dialog-pair-phone-title")).font(theme::bold(22.0)).color(theme::text()));
                ui.add_space(18.0);
                ui.add(egui::Label::new(egui::RichText::new(crate::tr!("dialog-pair-phone-body")).font(theme::regular(14.0)).color(theme::text_dim())).wrap());
                ui.add_space(18.0);
                // As tall with a code as without, so the card stays as it is when its time is up.
                let room = vec2(ui.available_width(), 88.0);
                ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Center), |ui| {
                    ui.set_min_height(room.y);
                    match &code {
                        CodeNow::Good { digits, left } => {
                            let (a, b) = digits.split_at(digits.len() / 2);
                            ui.label(egui::RichText::new(format!("{a} {b}")).font(theme::bold(44.0)).color(theme::text()));
                            ui.add_space(8.0);
                            let left = super::fmt_time(left.as_secs_f32().ceil() as u32);
                            ui.label(egui::RichText::new(crate::tr!("dialog-pair-phone-left", time = left.as_str())).font(theme::regular(13.0)).color(theme::text_dim()));
                        }
                        CodeNow::Out => {
                            ui.add_space(32.0);
                            ui.label(egui::RichText::new(crate::tr!("dialog-pair-phone-out")).font(theme::regular(14.0)).color(theme::text()));
                        }
                    }
                });
                if !reached_at.is_empty() {
                    ui.add_space(14.0);
                    let line = crate::tr!("dialog-pair-phone-address", count = reached_at.len(), address = reached_at.join(", "));
                    ui.vertical_centered(|ui| ui.add(egui::Label::new(egui::RichText::new(line).font(theme::regular(12.0)).color(theme::text_faint())).wrap()));
                }
                ui.add_space(18.0);
                if code == CodeNow::Out {
                    let (again, _, cancel) = dialog_buttons(ui, crate::tr!("dialog-pair-phone-new"), None, true, accent);
                    return (again, cancel);
                }
                let row = vec2(ui.available_width(), 38.0);
                let cancel = ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| widgets::pill(ui, crate::tr!("ui-cancel"), None, false).clicked());
                (false, cancel.inner)
            }).inner
        });
        let (again, cancel) = modal.inner;
        if again {
            self.phones.new_code();
        }
        // The time left counts down.
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        !cancel && !dismissed(&modal)
    }

    fn draw_active_dialog(&mut self, ctx: &egui::Context) {
        if let Some(Dialog::ConfirmClearCache) = &self.dialog {
            let body = match self.storage.known() {
                Some(n) => crate::tr!("dialog-cache-freed-size", size = crate::cache::size_text(n)),
                None => crate::tr!("dialog-cache-frees-space").to_owned(),
            };
            match confirm(ctx, crate::tr!("dialog-clear-cache-title"), &body, crate::tr!("settings-clear"), crate::tr!("settings-clear-cache")) {
                Some(true) => {
                    self.clear_cache(ctx);
                    self.dialog = None;
                }
                Some(false) => self.dialog = None,
                None => {}
            }
            return;
        }
        if let Some(Dialog::ConfirmClearHistory) = &self.dialog {
            match confirm(ctx, crate::tr!("dialog-clear-history-title"), crate::tr!("dialog-clear-history-body"), crate::tr!("settings-clear"), crate::tr!("settings-clear-history")) {
                Some(true) => {
                    self.listening.clear();
                    self.dialog = None;
                }
                Some(false) => self.dialog = None,
                None => {}
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::PairPhone)) {
            if !self.pair_phone_dialog(ctx) {
                self.dialog = None;
            }
            return;
        }
        if let Some(Dialog::ConfirmSource(source)) = &self.dialog {
            let body = crate::tr!("dialog-add-source-body", name = source.name.as_str(), host = source.host());
            match question(ctx, crate::tr!("dialog-add-source-title"), &body, crate::tr!("dialog-add-source"), self.accent_color()) {
                Some(true) => {
                    if let Some(Dialog::ConfirmSource(source)) = self.dialog.take() {
                        super::pages::add_source(self, source);
                    }
                }
                // Not added: the address isn't left in the field to be added by mistake.
                Some(false) => {
                    self.dialog = None;
                    self.source_url.clear();
                }
                None => {}
            }
            return;
        }
        if let Some(Dialog::ConfirmTheme(slug)) = &self.dialog {
            let (title, body, button) = super::theme_store::theme_link_question(slug);
            match question(ctx, title, &body, button, self.accent_color()) {
                Some(true) => {
                    if let Some(Dialog::ConfirmTheme(slug)) = self.dialog.take() {
                        self.install_theme(slug, true);
                    }
                }
                Some(false) => self.dialog = None,
                None => {}
            }
            return;
        }
        if let Some(Dialog::ConfirmDelete { id, title }) = &self.dialog {
            let (id, title) = (id.clone(), title.clone());
            let body = crate::tr!("dialog-delete-playlist-body", title = title.as_str());
            match confirm(ctx, crate::tr!("dialog-delete-playlist-title"), &body, crate::tr!("ui-delete"), crate::tr!("dialog-delete-playlist")) {
                Some(true) => {
                    self.dialog = None;
                    self.delete_soon(id);
                }
                Some(false) => self.dialog = None,
                None => {}
            }
            return;
        }
        if let Some(Dialog::ConfirmDeleteUpload { entity, title }) = &self.dialog {
            let (entity, title) = (entity.clone(), title.clone());
            let body = crate::tr!("dialog-delete-upload-body", title = title.as_str());
            match confirm(ctx, crate::tr!("dialog-delete-upload-title"), &body, crate::tr!("ui-delete"), crate::tr!("dialog-delete-upload")) {
                Some(true) => {
                    self.dialog = None;
                    self.backend.request(Req::DeleteUpload { entity, title });
                }
                Some(false) => self.dialog = None,
                None => {}
            }
            return;
        }
        if let Some(Dialog::AlbumCover(cover)) = &mut self.dialog {
            if cover.show(ctx) {
                self.dialog = None;
            }
            return;
        }
        let Some(mut dialog) = self.dialog.take() else { return };
        let accent = self.accent_color();
        // The lyrics search is a fixed-size window rather than a modal: its body changes
        // height as results arrive, and a modal sized from its content once clips whatever
        // grows past that. A window keeps the room the same, so the list can fill it.
        if let Dialog::ManualLyrics(d) = &mut dialog {
            // It's for the song that was playing when it opened: another song playing now
            // closes it, so nothing found or imported lands on the wrong song.
            let song_changed = self.playing_id() != Some(d.video_id.as_str());
            let (mut body_done, mut closed) = (false, false);
            // Not drawn once another song plays, so nothing is searched or saved for it.
            if !song_changed {
                let mut open = true;
                let size = egui::vec2(440.0_f32.min(ctx.content_rect().width() - 48.0), (ctx.content_rect().height() - 120.0).clamp(360.0, 620.0));
                let win_id = egui::Id::unique(("lyrics-search-window", d.video_id.as_str()));
                let glass = crate::shader::glass_ready();
                let is_dark = !theme::light();
                let pop = notes::popover_open(ctx, win_id);
                let pop_clamped = pop.clamp(0.0, 1.0);
                if let Some(rect) = ctx.memory(|m| m.area_rect(win_id)) {
                    let layer = egui::LayerId::new(egui::Order::Foreground, win_id);
                    let c = rect.center().to_vec2();
                    let scale = (0.93 + 0.07 * pop).clamp(0.90, 1.06);
                    let dy = (1.0 - pop) * -12.0;
                    ctx.set_transform_layer(
                        layer,
                        egui::emath::TSTransform::from_translation(c + egui::vec2(0.0, dy))
                            * egui::emath::TSTransform::from_scaling(scale)
                            * egui::emath::TSTransform::from_translation(-c),
                    );
                    if glass {
                        let look = crate::preset::active()
                            .app
                            .glass
                            .dialog
                            .map_or([2.5, 1.72, 1.05], |[b, s, k]| [b.min(2.5), s.max(1.72), k]);
                        crate::shader::frost(&ctx.layer_painter(layer), rect, crate::shader::Frost { look, radius: 24.0, opacity: pop_clamped, fade: 0.0 });
                    }
                }
                let window = manual_lyrics_window(&d.video_id, size, &mut open).show(ctx, |ui| {
                    ui.multiply_opacity(pop_clamped);
                    if glass {
                        theme::liquid_sheen_rect(ui.painter(), ui.max_rect(), 24.0, is_dark, 0.30 * pop_clamped);
                    }
                    egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 6, bottom: 18 }).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        // The window sizes to what it holds: a set height, so the
                        // results list below the buttons has the rest of it.
                        ui.set_height(size.y - 24.0);
                        body_done = self.manual_lyrics_dialog(ui, d, accent);
                    });
                });
                closed = window.is_none() || !open || ctx.input(|i| i.key_pressed(egui::Key::Escape));
            }
            if lyrics_search_stays(song_changed, body_done, closed) {
                self.dialog = Some(dialog);
            }
            return;
        }
        let mut done = false;
        let updates;
        let heading = match &dialog {
            Dialog::PickPlaylist { .. } => crate::tr!("ui-add-playlist"),
            Dialog::NewPlaylist { .. } => crate::tr!("ui-new-playlist"),
            Dialog::EditPlaylist { .. } => crate::tr!("dialog-edit-playlist"),
            Dialog::ConfirmDelete { .. } => crate::tr!("dialog-delete-playlist"),
            Dialog::ConfirmDeleteUpload { .. } => crate::tr!("dialog-delete-upload"),
            Dialog::ConfirmClearCache => crate::tr!("settings-clear-cache"),
            Dialog::ConfirmClearHistory => crate::tr!("settings-clear-history"),
            Dialog::PairPhone => crate::tr!("dialog-pair-phone-title"),
            Dialog::ConfirmSource(_) => crate::tr!("dialog-add-source"),
            Dialog::ConfirmTheme(_) => crate::tr!("dialog-theme-link-title"),
            Dialog::ConfirmAddDuplicates { .. } => crate::tr!("dialog-add-duplicates-title"),
            Dialog::Collaborate { .. } => crate::tr!("ui-collaborate"),
            Dialog::SongInfo { .. } => crate::tr!("ui-song-info"),
            Dialog::Description { title, .. } => title.as_str(),
            Dialog::ThemeUpdates(asked) => {
                updates = super::theme_updates::updates_heading(asked);
                updates.as_str()
            }
            Dialog::ManualLyrics(_) => crate::tr!("dialog-lyrics-title"),
            Dialog::AlbumCover(_) => crate::tr!("ui-preview-album-cover"),
        }.to_owned();
        // A distinct area id per dialog kind. egui keeps an area's previous size when its
        // content shrinks, so a small dialog opened after a big one (the duplicates
        // question after "Add to playlist") would otherwise get the stale, taller rect
        // and draw with a large empty gap below its buttons. Song info's height goes with
        // its song's credits, so each song gets its own.
        let modal_id = egui::Id::unique((
            "playlist-dialog",
            match &dialog {
                Dialog::SongInfo { track, .. } => track.id.as_str(),
                Dialog::Description { text, .. } => text.as_str(),
                Dialog::ManualLyrics(d) => d.video_id.as_str(),
                _ => "",
            },
            match &dialog {
                Dialog::PickPlaylist { .. } => 0,
                Dialog::NewPlaylist { .. } => 1,
                Dialog::EditPlaylist { .. } => 2,
                Dialog::ConfirmAddDuplicates { .. } => 3,
                Dialog::Collaborate { .. } => 5,
                Dialog::SongInfo { .. } => 7,
                Dialog::Description { .. } => 8,
                Dialog::ManualLyrics(_) => 9,
                Dialog::ThemeUpdates(_) => 10,
                Dialog::ConfirmDelete { .. } | Dialog::ConfirmDeleteUpload { .. } | Dialog::ConfirmClearCache | Dialog::ConfirmClearHistory | Dialog::PairPhone | Dialog::ConfirmSource(_) | Dialog::ConfirmTheme(_) | Dialog::AlbumCover(_) => 6,
            },
        ));
        // The same modal card as "Delete playlist?" and the update dialog.
        let pop = notes::modal_glass(ctx, modal_id, [2.5, 1.72, 1.05], 24.0);
        let modal = egui::Modal::new(modal_id).frame(notes::surface()).backdrop_color(theme::shade((if crate::shader::glass_ready() { 0.14 } else { 0.45 }) * pop)).show(ctx, |ui| {
            ui.multiply_opacity(pop);
            ui.set_width(440.0_f32.min(ctx.content_rect().width() - 48.0));
            egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                ui.label(egui::RichText::new(heading).font(theme::bold(22.0)).color(theme::text()));
                ui.add_space(18.0);
                match &mut dialog {
                    Dialog::PickPlaylist { tracks, query, ticks } => {
                        if dialog_row(ui, None, Some(theme::icon::LIST_PLUS), crate::tr!("ui-new-playlist"), None) {
                            self.actions.push(Action::NewPlaylist(tracks.clone()));
                            done = true;
                        }
                        ui.add_space(6.0);
                        pages::divider(ui);
                        ui.add_space(6.0);
                        let changed = search_field(ui, query, 38.0);
                        let cards = self.playlists_to_add_to(query);
                        ui.add_space(6.0);
                        // A press that started before YouTube said which have the song was
                        // on a box that wasn't ticked yet: its release doesn't untick.
                        let down = ui.input(|i| i.pointer.any_down());
                        if ticks.known == Membership::Asking {
                            ticks.held = down;
                        }
                        // As tall as the list, up to 340 and leaving room for the rest of the
                        // dialog in a short window: the modal's last size caps the room the
                        // list gets, so without a floor it stays one row high after a search.
                        let tall = (ctx.content_rect().height() - 300.0).clamp(120.0, 340.0);
                        let mut list = egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).auto_shrink([false, true]);
                        if changed { list = list.vertical_scroll_offset(0.0); }
                        list.show(ui, |ui| {
                            for card in &cards {
                                if let Target::Playlist(id) = &card.target {
                                    // Keyed by playlist, so a row the list shifts under a press
                                    // isn't clicked in its place.
                                    let tick = ticks.tick(id);
                                    if ui.push_id(id, |ui| dialog_row(ui, Some(&card.thumbs), None, &card.title, Some(tick))).inner {
                                        ticks.toggle(id);
                                    }
                                }
                            }
                        });
                        ticks.held &= down;
                        if cards.is_empty() && !query.trim().is_empty() {
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new(crate::tr!("nav-no-results")).font(theme::regular(14.0)).color(theme::text_dim()));
                        }
                        ui.add_space(18.0);
                        let (ok, _, cancel) = dialog_buttons(ui, crate::tr!("ui-done"), None, true, accent);
                        if ok {
                            let (added, removed) = ticks.diff();
                            self.commit_playlist_picks(tracks, added, removed);
                            done = true;
                        }
                        done |= cancel;
                    }
                    Dialog::NewPlaylist { title, tracks } => {
                        let name = text_field(ui, crate::tr!("dialog-name"), title, false, crate::tr!("dialog-my-playlist"));
                        if ui.memory(|m| m.focused().is_none()) { name.request_focus(); }
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(crate::tr!("dialog-private-desc")).font(theme::regular(12.5)).color(theme::text_faint()));
                        ui.add_space(24.0);
                        let enter = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let (ok, _, cancel) = dialog_buttons(ui, crate::tr!("ui-create"), None, !title.trim().is_empty(), accent);
                        if (ok || enter) && !title.trim().is_empty() {
                            self.backend.request(Req::CreatePlaylist { title: title.trim().to_owned(), video_ids: tracks.iter().map(|t| t.id.clone()).collect() });
                            done = true;
                        }
                        done |= cancel;
                    }
                    Dialog::EditPlaylist { id, title, description, privacy, thumbs, cover } => {
                        let picked = {
                            let mut slot = self.picked_cover.lock().unwrap();
                            if slot.as_ref().is_some_and(|(of, _)| of == id) { slot.take().map(|(_, r)| r) } else { None }
                        };
                        match picked {
                            Some(Ok(jpeg)) => {
                                let uri = format!("bytes://playlist-cover-{}.jpg", PICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
                                if let Some(NewCover::Picked(old, _)) = cover.replace(NewCover::Picked(uri, jpeg.into())) { ui.ctx().forget_image(&old); }
                            }
                            Some(Err(e)) => {
                                log::warn!("playlist picture: {e:#}");
                                self.toast(crate::tr!("status-picture-unreadable"));
                            }
                            None => {}
                        }
                        match cover_picker(ui, thumbs, cover.as_ref()) {
                            Some(CoverPick::Change) => self.pick_cover(ui.ctx(), id.clone()),
                            Some(CoverPick::Remove) => {
                                if let Some(NewCover::Picked(old, _)) = cover.replace(NewCover::Removed) { ui.ctx().forget_image(&old); }
                            }
                            None => {}
                        }
                        ui.add_space(16.0);
                        text_field(ui, crate::tr!("dialog-name"), title, false, crate::tr!("dialog-playlist-name"));
                        ui.add_space(16.0);
                        text_field(ui, crate::tr!("dialog-description"), description, true, crate::tr!("dialog-optional-description"));
                        ui.add_space(16.0);
                        field_label(ui, crate::tr!("dialog-visibility"));
                        privacy_picker(ui, privacy);
                        ui.add_space(26.0);
                        let (ok, _, cancel) = dialog_buttons(ui, crate::tr!("settings-save"), None, !title.trim().is_empty(), accent);
                        if ok {
                            let cover = cover.as_ref().map(|c| match c {
                                NewCover::Picked(_, jpeg) => CoverChange::Set(jpeg.to_vec()),
                                NewCover::Removed => CoverChange::Remove,
                            });
                            self.backend.request(Req::EditPlaylist { id: id.clone(), title: title.trim().to_owned(), description: description.clone(), privacy: privacy.clone(), cover });
                            done = true;
                        }
                        done |= cancel;
                    }
                    Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates } => {
                        let body = duplicates_body(playlist_title, duplicates);
                        ui.add(egui::Label::new(egui::RichText::new(body).font(theme::regular(14.0)).color(theme::text_dim())).wrap().selectable(true));
                        ui.add_space(22.0);
                        // Of several songs, adding just the new ones is the likely answer.
                        let (add, skip, cancel) = if tracks.len() > 1 {
                            let (skip, add, cancel) = dialog_buttons(ui, crate::tr!("dialog-skip-duplicates"), Some(crate::tr!("dialog-add-anyway")), true, accent);
                            (add, skip, cancel)
                        } else {
                            dialog_buttons(ui, crate::tr!("dialog-add-anyway"), None, true, accent)
                        };
                        if add || skip {
                            let how = if add { Duplicates::Add } else { Duplicates::Skip };
                            self.add_to_playlist(playlist_id.clone(), tracks, how, false);
                        }
                        done = add || skip || cancel;
                    }
                    Dialog::Collaborate { info, busy, confirm_off, .. } => done = self.collaborate_dialog(ui, info, busy, confirm_off, accent),
                    Dialog::SongInfo { track, uploaded, credits } => {
                        let audio = self.stream_info_for(&track.id);
                        done = song_info_dialog(ui, track, *uploaded, credits, audio.as_ref());
                    }
                    Dialog::Description { text, .. } => done = description_dialog(ui, text),
                    Dialog::ThemeUpdates(asked) => done = self.theme_updates_dialog(ui, asked, accent),
                    Dialog::ManualLyrics(_) | Dialog::ConfirmDelete { .. } | Dialog::ConfirmDeleteUpload { .. } | Dialog::ConfirmClearCache | Dialog::ConfirmClearHistory | Dialog::PairPhone | Dialog::ConfirmSource(_) | Dialog::ConfirmTheme(_) | Dialog::AlbumCover(_) => unreachable!("drawn on their own, above"),
                }
            });
        });
        let dismissed = dismissed(&modal);
        if !done && !dismissed {
            self.dialog = Some(dialog);
        } else if let Dialog::ThemeUpdates(asked) = &dialog {
            self.themes.updates.saw(asked);
        } else if let Dialog::EditPlaylist { cover: Some(NewCover::Picked(uri, _)), .. } = &dialog {
            ctx.forget_image(uri);
        }
    }

    fn manual_lyrics_dialog(&mut self, ui: &mut Ui, d: &mut ManualLyrics, accent: Color32) -> bool {
        let r_title = text_field(ui, crate::tr!("dialog-lyrics-field-title"), &mut d.title, false, crate::tr!("dialog-lyrics-hint-title"));
        ui.add_space(12.0);
        let r_artist = text_field(ui, crate::tr!("dialog-lyrics-field-artist"), &mut d.artist, false, crate::tr!("dialog-lyrics-hint-artist"));
        ui.add_space(12.0);
        let total_w = ui.available_width();
        let gap = 12.0;
        let dur_w = 112.0_f32.min((total_w - gap) * 0.35);
        let alb_w = (total_w - gap - dur_w).max(120.0);
        let (mut r_album, mut r_dur) = (None, None);
        // Top-aligned, so both fields' labels and boxes line up.
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(egui::vec2(alb_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                r_album = Some(text_field(ui, crate::tr!("dialog-lyrics-field-album"), &mut d.album, false, crate::tr!("dialog-lyrics-hint-album")));
            });
            ui.allocate_ui_with_layout(egui::vec2(dur_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                r_dur = Some(text_field(ui, crate::tr!("dialog-lyrics-field-duration"), &mut d.duration, false, crate::tr!("dialog-lyrics-hint-duration")));
            });
        });
        let enter = [Some(&r_title), Some(&r_artist), r_album.as_ref(), r_dur.as_ref()]
            .into_iter()
            .flatten()
            .any(|r| r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        ui.add_space(16.0);
        let can_search = !d.searching && !d.title.trim().is_empty();
        let (search_clicked, import_clicked, cancel) = dialog_buttons(
            ui,
            crate::tr!("dialog-lyrics-search"),
            Some(crate::tr!("dialog-lyrics-import")),
            can_search,
            accent,
        );
        if cancel {
            return true;
        }
        if can_search && (search_clicked || enter) {
            self.manual_lyrics_gen += 1;
            d.generation = self.manual_lyrics_gen;
            d.searching = true;
            d.import_error = None;
            d.results = None;
            let album = d.album.trim();
            let album = (!album.is_empty()).then(|| album.to_owned());
            let duration = crate::lyrics::parse_duration_input(&d.duration);
            self.backend.request(Req::ManualLyricsSearch {
                video_id: d.video_id.clone(),
                title: d.title.trim().to_owned(),
                artist: d.artist.trim().to_owned(),
                album,
                duration,
                generation: d.generation,
            });
        }
        if import_clicked {
            d.import_error = None;
            let (slot, ctx, song_ms) = (d.picked_import.clone(), ui.ctx().clone(), d.track_duration_ms);
            std::thread::spawn(move || {
                let path = super::picking(|| {
                    rfd::FileDialog::new()
                        .set_title(crate::tr!("dialog-lyrics-import"))
                        .add_filter(crate::tr!("dialog-lyrics-file-filter"), &["lrc", "txt"])
                        .pick_file()
                });
                if let Some(path) = path {
                    *slot.lock().unwrap() = Some(import_lyrics(&path, song_ms));
                    ctx.request_repaint();
                }
            });
        }
        if let Some(picked) = d.picked_import.lock().unwrap().take() {
            match picked {
                Ok(lyrics) => {
                    let edit = self.lyric_edits.begin(&d.video_id);
                    self.backend.request(Req::SaveCustomLyrics { video_id: d.video_id.clone(), lyrics, edit });
                    return true;
                }
                Err(msg) => d.import_error = Some(msg),
            }
        }
        ui.add_space(14.0);
        pages::divider(ui);
        ui.add_space(10.0);
        // A slice of the dialog that is always there, whatever it holds: the modal is sized
        // from its content once, so a region that only appears with results makes the dialog
        // grow while it's open and egui clips the grown part away rather than resizing.
        let tall = ui.available_height().max(120.0);
        let mut chosen = None;
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), tall), egui::Layout::top_down(egui::Align::Min), |ui| {
            if let Some(err) = &d.import_error {
                ui.add(egui::Label::new(egui::RichText::new(err).font(theme::regular(13.0)).color(theme::RED)).wrap());
            }
            if d.searching {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    widgets::loader(ui);
                    ui.label(egui::RichText::new(crate::tr!("dialog-lyrics-searching")).font(theme::regular(13.5)).color(theme::text_dim()));
                });
            } else if let Some(res) = &d.results {
                match res {
                    Err(e) => {
                        ui.add(egui::Label::new(egui::RichText::new(e).font(theme::regular(13.0)).color(theme::RED)).wrap());
                    }
                    Ok(set) if set.sources.is_empty() => {
                        ui.add(egui::Label::new(egui::RichText::new(crate::tr!("dialog-lyrics-no-results")).font(theme::regular(13.5)).color(theme::text_dim())).wrap());
                    }
                    Ok(set) => {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            for (idx, l) in set.sources.iter().enumerate() {
                                if lyrics_result_row(ui, idx, l) {
                                    chosen = Some(l.clone());
                                }
                            }
                        });
                    }
                }
            }
        });
        if let Some(lyrics) = chosen {
            let edit = self.lyric_edits.begin(&d.video_id);
            self.backend.request(Req::SaveCustomLyrics { video_id: d.video_id.clone(), lyrics, edit });
            return true;
        }
        false
    }

    fn draw_download_confirmation(&mut self, ctx: &egui::Context) {
        let accent = self.accent_color();
        let Some((prompt, accepted)) = self.download_confirmations.ask(|prompt| download_confirmation(ctx, prompt, accent)) else { return };
        let DownloadConfirmation { target, title, tracks, kept, .. } = prompt;
        if let (true, Some(Target::Playlist(id))) = (kept, &target) {
            if accepted {
                self.request_kept_download(id, title, tracks, true);
            } else {
                self.keep_downloaded(id, false);
            }
        } else if accepted {
            self.backend.request(Req::DownloadMany { target, title, tracks: Some(tracks), confirmed: true, kept: None });
        }
        ctx.request_repaint();
    }

    fn backup_stream_dialog(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("backup-stream-dialog");
        let pop = notes::modal_glass(ctx, id, [2.5, 1.72, 1.05], 24.0);
        let modal = egui::Modal::new(id).frame(notes::surface()).backdrop_color(theme::shade((if crate::shader::glass_ready() { 0.14 } else { 0.45 }) * pop)).show(ctx, |ui| {
            ui.multiply_opacity(pop);
            ui.set_width(400.0_f32.min(ctx.content_rect().width() - 48.0));
            egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
                ui.label(egui::RichText::new(tr!("settings-backup-stream-prompt-title")).font(theme::bold(22.0)).color(theme::text()));
                ui.add_space(10.0);
                let body = tr!("settings-backup-stream-prompt-body");
                ui.add(egui::Label::new(egui::RichText::new(body).font(theme::regular(14.0)).color(theme::text_dim())).wrap().selectable(true));
                ui.add_space(22.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let enable = widgets::pill(ui, tr!("settings-backup-stream-prompt-enable"), None, true).clicked();
                    let open = widgets::pill(ui, tr!("settings-backup-stream-prompt-settings"), None, false).clicked();
                    let dismiss = widgets::pill(ui, tr!("settings-backup-stream-prompt-dismiss"), None, false).clicked();
                    (enable, open, dismiss)
                }).inner
            }).inner
        });
        let (enable, open, dismiss) = modal.inner;
        let pressed_outside = modal.is_top_modal && ctx.input(|input| {
            input.events.iter().any(|event| {
                matches!(event, egui::Event::PointerButton { pos, pressed: true, .. } if !modal.response.rect.contains(*pos))
            })
        });
        if enable || open || dismiss || pressed_outside || modal.should_close() {
            self.backup_prompt = BackupPrompt::Dismissed;
        }
        if enable {
            self.backup_stream = true;
            self.backend.set_backup_stream(true);
            // The song waits where it stopped: reopen it there, now on the backup stream.
            if let Some(at) = self.resume_at {
                self.play_current_at(at, false);
            }
        }
        if open {
            self.settings_query.clear();
            self.settings_tab = pages::SettingsTab::Advanced;
            self.settings_page = true;
            self.reveal_backup_setting = true;
            self.go(Page::Settings);
        }
    }

    /// The Collaborate dialog's body: the two switches, the invite link and who has
    /// joined. True once it's closed.
    fn collaborate_dialog(&mut self, ui: &mut Ui, info: &mut Option<crate::ytm::Collaboration>, busy: &mut bool, confirm_off: &mut bool, accent: Color32) -> bool {
        use crate::ytm::CollabChange;
        let Some(c) = info.clone() else {
            ui.label(egui::RichText::new(crate::tr!("ui-loading")).font(theme::regular(14.0)).color(theme::text_dim()));
            ui.add_space(24.0);
            return done_button(ui);
        };
        let mut change = None;
        if *confirm_off {
            ui.label(egui::RichText::new(crate::tr!("dialog-stop-collaboration")).font(theme::semibold(15.0)).color(theme::text()));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(crate::tr!("dialog-stop-collaboration-desc")).font(theme::regular(13.0)).color(theme::text_dim()));
            ui.add_space(24.0);
            let (ok, _, cancel) = dialog_buttons(ui, crate::tr!("dialog-turn-off"), None, !*busy, accent);
            if ok {
                change = Some(CollabChange::Collaborate(false));
            }
            if ok || cancel {
                *confirm_off = false;
            }
        } else {
            ui.add_enabled_ui(!*busy, |ui| {
                let desc = if c.private && !c.on { crate::tr!("dialog-collaboration-allow-private") } else { crate::tr!("dialog-collaboration-allow") };
                pages::setting_row(ui, crate::tr!("ui-collaborate"), Some(desc), |ui| {
                    let mut on = c.on;
                    if pages::toggle(ui, &mut on, crate::tr!("ui-collaborate")).changed() {
                        if on { change = Some(CollabChange::Collaborate(true)) } else { *confirm_off = true }
                    }
                });
                if c.on {
                    pages::setting_row(ui, crate::tr!("dialog-new-collaborators"), Some(crate::tr!("dialog-new-collaborators-desc")), |ui| {
                        let mut on = c.allow_new;
                        if pages::toggle(ui, &mut on, crate::tr!("dialog-new-collaborators")).changed() {
                            change = Some(CollabChange::AllowNew(on));
                        }
                    });
                }
            });
            if c.on {
                ui.add_space(10.0);
                if let Some(link) = c.invite_link.as_deref().filter(|_| c.allow_new) {
                    if widgets::pill(ui, crate::tr!("dialog-copy-invite"), Some(theme::icon::LINK), true).clicked() {
                        ui.ctx().copy_text(link.to_owned());
                        self.toast(crate::tr!("dialog-invite-copied"));
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(crate::tr!("dialog-invite-instructions")).font(theme::regular(12.5)).color(theme::text_faint()));
                } else {
                    ui.label(egui::RichText::new(crate::tr!("dialog-invites-off")).font(theme::regular(12.5)).color(theme::text_faint()));
                }
                ui.add_space(16.0);
                field_label(ui, crate::tr!("dialog-collaborators"));
                if c.collaborators.is_empty() {
                    ui.label(egui::RichText::new(crate::tr!("dialog-no-collaborators")).font(theme::regular(13.5)).color(theme::text_dim()));
                }
                for name in &c.collaborators {
                    ui.add(egui::Label::new(egui::RichText::new(name).font(theme::regular(14.0)).color(theme::text())).selectable(true));
                    ui.add_space(4.0);
                }
            }
            ui.add_space(24.0);
            // Each switch applies right away, so there's nothing to cancel.
            if done_button(ui) {
                return true;
            }
        }
        if let Some(change) = change {
            *busy = true;
            self.backend.request(Req::SetCollaboration { info: c, change });
        }
        false
    }
}

fn field_label(ui: &mut Ui, label: &str) {
    ui.label(egui::RichText::new(label).font(theme::semibold(13.0)).color(theme::text_dim()));
    ui.add_space(8.0);
}

/// Pictures picked for Edit playlist so far: each gets an image URI of its own, so the
/// one shown is never a picture picked before it.
static PICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A button under Edit playlist's picture.
enum CoverPick {
    Change,
    Remove,
}

/// Edit playlist's picture: the cover now, the one picked to replace it, or none once
/// it's to be removed; and the buttons to pick one or remove it.
fn cover_picker(ui: &mut Ui, thumbs: &[crate::model::Thumb], change: Option<&NewCover>) -> Option<CoverPick> {
    use egui::{Sense, pos2, vec2};
    field_label(ui, crate::tr!("dialog-picture"));
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 88.0), Sense::hover());
    let art = egui::Rect::from_min_size(row.min, vec2(88.0, 88.0));
    match change {
        Some(NewCover::Picked(uri, jpeg)) => {
            egui::Image::from_bytes(uri.clone(), egui::load::Bytes::Shared(jpeg.clone())).corner_radius(theme::corner(8.0)).paint_at(ui, art);
        }
        // YouTube Music picks its own once Save is done; until then, no picture.
        Some(NewCover::Removed) => widgets::paint_cover(ui, art, &[], 8.0, 1.0),
        None => widgets::paint_cover(ui, art, thumbs, 8.0, 1.0),
    }
    let buttons = egui::Rect::from_min_max(pos2(art.right() + 18.0, row.top()), row.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 8.0;
    let mut pick = None;
    if widgets::pill(&mut child, crate::tr!("dialog-change-picture"), Some(theme::icon::UPLOAD), false).clicked() {
        pick = Some(CoverPick::Change);
    }
    if !matches!(change, Some(NewCover::Removed)) && widgets::pill(&mut child, crate::tr!("dialog-remove-picture"), None, false).clicked() {
        pick = Some(CoverPick::Remove);
    }
    pick
}

/// The playlist picker's search box, focused as it opens so typing narrows the list at once.
/// Whether the query changed.
pub(super) fn search_field(ui: &mut Ui, query: &mut String, height: f32) -> bool {
    use egui::{Sense, pos2, vec2};
    let (rect, hover_resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let is_dark = !theme::light();
    let focus_id = ui.scope_id().with("dialog-search-focus");
    let prev_focus = ui.ctx().data(|d| d.get_temp::<bool>(focus_id).unwrap_or(false));
    let focus_t = theme::spring_bool(ui.ctx(), focus_id.with("s"), prev_focus, theme::SpringConfig::snappy()).clamp(0.0, 1.0);
    let hover_t = theme::spring_bool(ui.ctx(), focus_id.with("h"), hover_resp.hovered(), theme::SpringConfig::snappy()).clamp(0.0, 1.0);
    theme::paint_glass_capsule(ui.painter(), rect, height / 2.0, if is_dark { 0.10 } else { 0.08 }, hover_t, focus_t, is_dark);
    widgets::icon_at(ui, pos2(rect.left() + 18.0, rect.center().y), theme::icon::SEARCH, 15.0, theme::text_dim());
    let inner = egui::Rect::from_min_max(pos2(rect.left() + 34.0, rect.top() + 3.0), pos2(rect.right() - 12.0, rect.bottom() - 3.0));
    let edit = ui.put(
        inner,
        egui::TextEdit::singleline(query)
            .hint_text(egui::RichText::new(crate::tr!("dialog-search-playlists")).color(theme::text_faint()))
            .font(theme::regular(14.0))
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    );
    if ui.memory(|m| m.focused().is_none()) {
        edit.request_focus();
    }
    ui.ctx().data_mut(|d| d.insert_temp(focus_id, edit.has_focus()));
    edit.changed()
}

/// A labelled text box on a Liquid Glass capsule fill, with inner sheen and focus rim glow.
pub(super) fn text_field(ui: &mut Ui, label: &str, text: &mut String, multiline: bool, hint: &str) -> egui::Response {
    use egui::{Sense, vec2};
    field_label(ui, label);
    let (rect, hover_resp) = ui.allocate_exact_size(vec2(ui.available_width(), if multiline { 96.0 } else { 42.0 }), Sense::hover());
    let is_dark = !theme::light();
    let focus_id = ui.scope_id().with(("text-field-focus", label));
    let prev_focus = ui.ctx().data(|d| d.get_temp::<bool>(focus_id).unwrap_or(false));
    let focus_t = theme::spring_bool(ui.ctx(), focus_id.with("f"), prev_focus, theme::SpringConfig::snappy()).clamp(0.0, 1.0);
    let hover_t = theme::spring_bool(ui.ctx(), focus_id.with("h"), hover_resp.hovered(), theme::SpringConfig::snappy()).clamp(0.0, 1.0);
    let r = theme::corner(if multiline { 12.0 } else { 11.0 });
    theme::paint_glass_capsule(ui.painter(), rect, r, if is_dark { 0.09 } else { 0.07 }, hover_t, focus_t, is_dark);
    if focus_t > 0.01 {
        let accent = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
        ui.painter().rect_stroke(rect, r, egui::Stroke::new(1.25, theme::with_alpha(accent, 0.55 * focus_t)), egui::StrokeKind::Inside);
    }
    let inner = rect.shrink2(vec2(14.0, if multiline { 10.0 } else { 4.0 }));
    let edit = if multiline { egui::TextEdit::multiline(text).desired_rows(4) } else { egui::TextEdit::singleline(text).align(egui::Align2::LEFT_CENTER) };
    let resp = ui.put(
        inner,
        edit.hint_text(egui::RichText::new(hint).color(theme::text_faint())).font(theme::regular(14.0)).frame(egui::Frame::NONE).desired_width(inner.width()),
    );
    ui.ctx().data_mut(|d| d.insert_temp(focus_id, resp.has_focus()));
    resp
}

/// Private / Unlisted / Public as one frosted Liquid Glass segmented control with a smoothly
/// sliding floating glass lens pill; nothing picked keeps the current setting.
fn privacy_picker(ui: &mut Ui, privacy: &mut Option<String>) {
    use egui::{Sense, vec2};
    let is_dark = !theme::light();
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let track_r = theme::corner(12.0);
    theme::paint_glass_capsule(ui.painter(), track, track_r, if is_dark { 0.06 } else { 0.05 }, 0.0, 0.0, is_dark);
    let options = [("PRIVATE", crate::tr!("dialog-private")), ("UNLISTED", crate::tr!("dialog-unlisted")), ("PUBLIC", crate::tr!("dialog-public"))];
    let w = (track.width() - 6.0) / options.len() as f32;
    let selected_idx = options.iter().position(|(v, _)| privacy.as_deref() == Some(*v));
    let lens_id = ui.scope_id().with("privacy-lens");
    let vis_t = theme::spring_bool(ui.ctx(), lens_id.with("vis"), selected_idx.is_some(), theme::SpringConfig::snappy()).clamp(0.0, 1.0);
    let target_idx = selected_idx.map_or_else(|| ui.ctx().data(|d| d.get_temp::<f32>(lens_id.with("last")).unwrap_or(0.0)), |i| i as f32);
    if selected_idx.is_some() {
        ui.ctx().data_mut(|d| d.insert_temp(lens_id.with("last"), target_idx));
    }
    let dt = ui.ctx().input(|i| i.unstable_dt).clamp(0.0, 0.05) * theme::anim_speed();
    let (slide_pos, slide_vel, slide_settled) = if theme::anim_off() {
        (target_idx, 0.0, true)
    } else {
        ui.ctx().data_mut(|d| {
            let st = d.get_temp_mut_or_insert_with(lens_id.with("spring"), || theme::SpringState::new(target_idx, theme::SpringConfig::jelly()));
            st.config = theme::SpringConfig::jelly();
            let v = st.step(target_idx, dt);
            (v, st.velocity(), st.settled(target_idx))
        })
    };
    if !slide_settled {
        ui.ctx().request_repaint();
    }
    if vis_t > 0.01 {
        let clamped_idx = slide_pos.clamp(-0.18, (options.len() - 1) as f32 + 0.18);
        let stretch = (slide_vel.abs() * 0.025).min(0.16);
        let lens_w = w * (1.0 + stretch);
        let lens_h = (track.height() - 6.0) / (1.0 + stretch * 0.5).max(1.0);
        let lens_cx = track.left() + 3.0 + w * (clamped_idx + 0.5);
        let lens = egui::Rect::from_center_size(egui::pos2(lens_cx, track.center().y), vec2(lens_w, lens_h));
        let lens_r = theme::corner(9.0);
        let fill = if is_dark {
            Color32::from_white_alpha((0.14 * vis_t * 255.0) as u8)
        } else {
            Color32::from_white_alpha((0.72 * vis_t * 255.0) as u8)
        };
        ui.painter().rect_filled(lens.translate(vec2(0.0, 1.5)), lens_r, theme::shade((if is_dark { 0.24 } else { 0.10 }) * vis_t));
        ui.painter().rect_filled(lens, lens_r, fill);
        ui.painter().rect_stroke(lens, lens_r, egui::Stroke::new(1.0, theme::with_alpha(theme::glass_rim_stroke(is_dark, true).color, vis_t)), egui::StrokeKind::Inside);
        theme::liquid_sheen_rect(ui.painter(), lens, lens_r, is_dark, 0.9 * vis_t);
    }
    for (i, (value, label)) in options.into_iter().enumerate() {
        let r = egui::Rect::from_min_size(track.min + vec2(3.0 + w * i as f32, 3.0), vec2(w, track.height() - 6.0));
        let resp = widgets::named(ui.interact(r, ui.scope_id().with(("privacy", value)), Sense::click()), label).on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = selected_idx == Some(i);
        let s = theme::spring_bool(ui.ctx(), resp.id.with("s"), on, theme::SpringConfig::snappy()).clamp(0.0, 1.0);
        let h = theme::spring_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), theme::SpringConfig::snappy()).clamp(0.0, 1.0);
        if !on && h > 0.01 {
            ui.painter().rect_filled(r, theme::corner(9.0), theme::glass(0.06 * h));
        }
        let color = theme::lerp_color(theme::with_alpha(theme::text(), 0.68 + 0.32 * h), theme::text(), s);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, theme::semibold(13.0), color);
        if resp.clicked() {
            *privacy = if on { None } else { Some(value.to_owned()) };
        }
    }
    if privacy.is_none() {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(crate::tr!("dialog-visibility-prompt")).font(theme::regular(12.5)).color(theme::text_faint()));
    }
}

/// Which songs `playlist` has already, by title: the first three, and how many more.
/// None named: YouTube Music only said some are.
pub(super) fn duplicates_body(playlist: &str, duplicates: &[String]) -> String {
    if duplicates.is_empty() {
        return crate::tr!("dialog-add-duplicates-some", title = playlist);
    }
    let shown = duplicates.len().min(3);
    let songs = duplicates[..shown].join(", ");
    crate::tr!("dialog-add-duplicates-body", title = playlist, songs = songs.as_str(), count = duplicates.len(), more = duplicates.len() - shown)
}

/// The "Search lyrics" window, kept on `Order::Foreground` like `egui::Modal` so the
/// seek bar's `Order::Middle` overlays (waveform, heatmap, knob) stay behind it.
fn manual_lyrics_window<'open>(video_id: &str, size: egui::Vec2, open: &'open mut bool) -> egui::Window<'open> {
    let frame = notes::surface().inner_margin(egui::Margin { left: 6, right: 6, top: 8, bottom: 6 });
    egui::Window::new(crate::tr!("dialog-lyrics-title"))
        .id(egui::Id::unique(("lyrics-search-window", video_id)))
        .order(egui::Order::Foreground)
        .frame(frame)
        .fixed_size(size)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .open(open)
}

/// Cancel, an optional middle pill and a primary button, right-aligned:
/// (primary clicked, middle clicked, cancel clicked).
/// Whether the lyrics search stays open: not once another song plays, its body is done
/// (a result picked, Cancel) or the window was closed, whichever the others say.
fn lyrics_search_stays(song_changed: bool, body_done: bool, closed: bool) -> bool {
    !(song_changed || body_done || closed)
}

fn dialog_buttons(ui: &mut Ui, primary: &str, middle: Option<&str>, enabled: bool, accent: Color32) -> (bool, bool, bool) {
    dialog_buttons_or(ui, primary, middle, crate::tr!("ui-cancel"), enabled, accent)
}

/// `dialog_buttons`, with what its Cancel says.
pub(super) fn dialog_buttons_or(ui: &mut Ui, primary: &str, middle: Option<&str>, other: &str, enabled: bool, accent: Color32) -> (bool, bool, bool) {
    use egui::{Sense, vec2};
    let (mut ok, mut middle_clicked, mut cancel) = (false, false, false);
    // Just the buttons' height: in a window with room below, a layout given all of it
    // would center the row in that room.
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let fg = theme::on_fill(accent);
        let g = ui.painter().layout_no_wrap(primary.to_owned(), theme::semibold(14.0), fg);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 38.0), if enabled { Sense::click() } else { Sense::hover() });
        let resp = widgets::named(resp, primary);
        let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.15);
        let fill = theme::lerp_color(accent, Color32::WHITE, 0.12 * h);
        ui.painter().rect_filled(rect, 19.0, theme::with_alpha(fill, if enabled { 1.0 } else { 0.35 }));
        ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, theme::with_alpha(fg, if enabled { 1.0 } else { 0.6 }));
        ok = resp.clicked();
        if let Some(pill) = middle {
            middle_clicked = widgets::pill(ui, pill, None, false).clicked();
        }
        cancel = widgets::pill(ui, other, None, false).clicked();
    });
    (ok, middle_clicked, cancel)
}

/// One manual-search lyrics result card: provider, sync badge, line count, and a short preview.
fn lyrics_result_row(ui: &mut Ui, idx: usize, lyrics: &crate::lyrics::Lyrics) -> bool {
    use egui::{Sense, pos2, vec2};
    let preview: Vec<&str> = lyrics
        .lines
        .iter()
        .filter(|l| !l.instrumental && !l.text.trim().is_empty())
        .take(2)
        .map(|l| l.text.trim())
        .collect();
    let count = lyrics.lines.iter().filter(|l| !l.instrumental && !l.text.trim().is_empty()).count();
    let h = if preview.is_empty() { 40.0 } else if preview.len() == 1 { 56.0 } else { 72.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let resp = widgets::named(resp, lyrics.provider.name()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = theme::spring_bool(ui.ctx(), ui.scope_id().with(("lyrics-res", idx)), resp.hovered(), theme::SpringConfig::snappy()).clamp(0.0, 1.0);
    let r = theme::corner(10.0);
    ui.painter().rect_filled(rect, r, theme::glass(0.06 + 0.06 * hover));
    if hover > 0.02 {
        ui.painter().rect_stroke(rect, r, egui::Stroke::new(1.0, theme::with_alpha(theme::glass_rim_stroke(!theme::light(), true).color, 0.7 * hover)), egui::StrokeKind::Inside);
        theme::liquid_sheen_rect(ui.painter(), rect, r, !theme::light(), 0.45 * hover);
    }
    let pad = 12.0;
    let top_y = rect.top() + 18.0;
    let name_g = widgets::galley(ui, lyrics.provider.name(), theme::semibold(13.5), theme::text(), rect.width() * 0.55);
    let name_w = name_g.size().x;
    ui.painter().galley(pos2(rect.left() + pad, top_y - name_g.size().y / 2.0), name_g, theme::text());
    let sync = lyrics.provider.sync();
    let dot_x = rect.left() + pad + name_w + 10.0;
    ui.painter().circle_filled(pos2(dot_x, top_y), 3.0, super::nowplaying::sync_color(sync));
    let meta = format!("{} · {}", super::nowplaying::sync_label(sync), crate::tr!("dialog-lyrics-lines", count = count));
    let meta_x = dot_x + 8.0;
    let meta_w = (rect.right() - pad - meta_x).max(0.0);
    let meta_g = widgets::galley(ui, &meta, theme::regular(12.0), theme::text_dim(), meta_w);
    ui.painter().galley(pos2(meta_x, top_y - meta_g.size().y / 2.0), meta_g, theme::text_dim());
    let text_w = (rect.width() - pad * 2.0).max(0.0);
    for (i, line) in preview.iter().enumerate() {
        let g = widgets::galley(ui, line, theme::regular(12.5), theme::text_faint(), text_w);
        ui.painter().galley(pos2(rect.left() + pad, rect.top() + 32.0 + i as f32 * 16.0), g, theme::text_faint());
    }
    resp.clicked()
}

/// Song info: the song, its length, its upload date (when known), the audio playing (when
/// it's this song), then each credited role with its names, one per line.
fn song_info_dialog(ui: &mut Ui, track: &Track, uploaded: Option<i64>, credits: &SongCredits, audio: Option<&crate::quality::StreamInfo>) -> bool {
    // All of it is read-only, so it can be selected and copied: names are hard to type.
    ui.style_mut().interaction.selectable_labels = true;
    let line = |ui: &mut Ui, text: &str, font: egui::FontId, color: Color32| {
        ui.add(egui::Label::new(egui::RichText::new(text).font(font).color(color)).wrap());
    };
    line(ui, &track.title, theme::semibold(15.0), theme::text());
    ui.add_space(2.0);
    line(ui, &track.artist_line(), theme::regular(13.0), theme::text_dim());
    ui.add_space(18.0);
    if let Some(d) = track.duration {
        field_label(ui, crate::tr!("ui-duration"));
        line(ui, &super::fmt_time(d), theme::regular(14.0), theme::text());
        ui.add_space(14.0);
    }
    if let Some(day) = uploaded {
        field_label(ui, crate::tr!("ui-upload-date"));
        line(ui, &super::recap_cards::date_year(day), theme::regular(14.0), theme::text());
        ui.add_space(14.0);
    }
    if let Some(audio) = audio {
        field_label(ui, crate::tr!("ui-audio-quality"));
        if let Some(details) = audio.full() {
            line(ui, &details, theme::regular(14.0), theme::text());
            ui.add_space(2.0);
        }
        line(ui, &audio.origin_label(), theme::regular(12.5), theme::text_dim());
        ui.add_space(14.0);
    }
    match credits {
        SongCredits::None => {}
        SongCredits::Loading => line(ui, crate::tr!("ui-loading"), theme::regular(14.0), theme::text_dim()),
        SongCredits::Failed => line(ui, crate::tr!("dialog-credits-failed"), theme::regular(14.0), theme::text_dim()),
        SongCredits::Loaded(credits) if credits.is_empty() => line(ui, crate::tr!("dialog-no-credits"), theme::regular(14.0), theme::text_dim()),
        SongCredits::Loaded(credits) => {
            egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                for (i, c) in credits.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(14.0);
                    }
                    field_label(ui, &c.role);
                    for name in &c.names {
                        line(ui, name, theme::regular(14.0), theme::text());
                        ui.add_space(4.0);
                    }
                }
            });
        }
    }
    ui.add_space(24.0);
    done_button(ui)
}

/// A description in full, selectable so it can be copied, scrolling when it's long.
fn description_dialog(ui: &mut Ui, text: &str) -> bool {
    let tall = (ui.ctx().content_rect().height() - 260.0).clamp(120.0, 420.0);
    egui::ScrollArea::vertical().max_height(tall).auto_shrink([false, true]).show(ui, |ui| {
        let (body, credit) = widgets::split_credit(text);
        ui.add(egui::Label::new(egui::RichText::new(body).font(theme::regular(14.0)).color(theme::text_dim())).wrap().selectable(true));
        widgets::credit_line(ui, &credit);
    });
    ui.add_space(22.0);
    done_button(ui)
}

/// A lone right-aligned Done for a dialog whose changes apply as they're made.
fn done_button(ui: &mut Ui) -> bool {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| widgets::pill(ui, crate::tr!("ui-done"), None, true).clicked()).inner
}

/// Which playlists the Add to playlist dialog ticks: what YouTube Music says already
/// has the song (`initial`; until it answers, the one the app knows of, if any), and what's
/// currently ticked in the dialog (`on`). Changes stay local until Done commits the diff.
pub(super) struct Ticks {
    initial: HashSet<String>,
    pub on: HashSet<String>,
    known: Membership,
    /// The pointer went down while YouTube was being asked, and hasn't come up.
    held: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Membership {
    /// YouTube Music is being asked which playlists have the song.
    Asking,
    /// `initial` is every playlist that has the song: unticking one removes it on Done.
    Known,
    /// `on` is only the ones ticked here (several songs, or YouTube Music didn't say).
    AddOnly,
}

/// A playlist row's box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tick {
    Off,
    On,
    /// Not known yet.
    Unknown,
}

impl Ticks {
    pub fn new(known: Membership) -> Self {
        Ticks { initial: HashSet::new(), on: HashSet::new(), known, held: false }
    }

    /// One song's, YouTube Music being asked which playlists have it. `has`: one that does.
    pub fn asking(has: Option<String>) -> Self {
        let initial = HashSet::from_iter(has);
        Ticks { on: initial.clone(), initial, known: Membership::Asking, held: false }
    }

    /// Playlist `id` has the song after all (an untick undone or refused): ticked again.
    /// Only where unticks take songs out, one song's, YouTube having said which have it.
    pub fn put_back(&mut self, id: &str) {
        if self.known == Membership::Known {
            self.initial.insert(id.to_owned());
            self.on.insert(id.to_owned());
        }
    }

    /// Playlist `id` doesn't have the song after all (an earlier add failed).
    pub fn take_out(&mut self, id: &str) {
        self.initial.remove(id);
        self.on.remove(id);
    }

    /// YouTube Music's answer: the playlists that have the song, or `None` if it didn't
    /// say. Ones ticked meanwhile stay, and so does the one known to have it, or its untick.
    pub fn answered(&mut self, ids: Option<HashSet<String>>) {
        if self.known != Membership::Asking {
            return;
        }
        match ids {
            Some(ids) => {
                self.on.extend(ids.difference(&self.initial).cloned());
                self.initial.extend(ids);
                self.known = Membership::Known;
            }
            None => self.known = Membership::AddOnly,
        }
    }

    fn toggle(&mut self, id: &str) {
        match self.tick(id) {
            Tick::Off | Tick::Unknown => {
                self.on.insert(id.to_owned());
            }
            Tick::On if self.held => {}
            Tick::On => {
                self.on.remove(id);
            }
        }
    }

    fn tick(&self, id: &str) -> Tick {
        match (self.on.contains(id), self.known) {
            (true, _) => Tick::On,
            (false, Membership::Asking) => Tick::Unknown,
            (false, _) => Tick::Off,
        }
    }

    /// Playlists newly ticked and newly unticked since the dialog opened.
    fn diff(&self) -> (Vec<String>, Vec<String>) {
        let mut added: Vec<String> = self.on.difference(&self.initial).cloned().collect();
        let mut removed: Vec<String> = self.initial.difference(&self.on).cloned().collect();
        added.sort();
        removed.sort();
        (added, removed)
    }
}

/// What the Add to playlist dialog's Done sent: the adds its toast already told of, and
/// the playlists that had some of the songs already, asked about one after another.
#[derive(Default)]
pub(super) struct DoneAdds {
    /// Each add sent, by playlist and songs, until YouTube Music answers it.
    quiet: Vec<(String, Vec<String>)>,
    /// Duplicates questions waiting for the one showing to be answered.
    questions: VecDeque<Dialog>,
}

impl DoneAdds {
    pub fn sent(&mut self, id: &str, tracks: &[Track]) {
        self.quiet.push((id.to_owned(), tracks.iter().map(|t| t.id.clone()).collect()));
    }

    /// YouTube Music answered an add of `video_ids` to playlist `id` that Done sent: whether
    /// it's still waited for (not after signing in as someone else).
    pub fn answered(&mut self, id: &str, video_ids: &[String]) -> bool {
        let Some(i) = self.quiet.iter().position(|(p, v)| p == id && v == video_ids) else { return false };
        self.quiet.remove(i);
        true
    }

    pub fn ask_later(&mut self, question: Dialog) {
        self.questions.push_back(question);
    }

    pub fn waiting(&self) -> bool {
        !self.questions.is_empty()
    }

    pub fn next_question(&mut self) -> Option<Dialog> {
        self.questions.pop_front()
    }
}

/// Signed in or out: picks made and questions asked about the last account's playlists
/// go, so none is sent as this one.
pub(super) fn forget_account(dialog: &mut Option<Dialog>, done_adds: &mut DoneAdds) {
    if matches!(dialog, Some(Dialog::PickPlaylist { .. } | Dialog::ConfirmAddDuplicates { .. })) {
        *dialog = None;
    }
    *done_adds = DoneAdds::default();
}

/// A playlist (or "New playlist") row in the Add to playlist dialog, with its box
/// (`tick`) for a playlist.
fn dialog_row(ui: &mut Ui, thumbs: Option<&[crate::model::Thumb]>, glyph: Option<char>, label: &str, tick: Option<Tick>) -> bool {
    use egui::{Sense, pos2, vec2};
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let resp = widgets::named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::spring_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), theme::SpringConfig::snappy()).clamp(0.0, 1.0);
    if h > 0.01 {
        ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08 * h));
        theme::liquid_sheen_rect(ui.painter(), rect, theme::corner(10.0), !theme::light(), 0.35 * h);
    }
    let art = egui::Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(40.0, 40.0));
    match (thumbs, glyph) {
        (Some(t), _) => widgets::paint_cover(ui, art, t, theme::corner(6.0), 1.0),
        (None, Some(g)) => {
            ui.painter().rect_filled(art, theme::corner(6.0), theme::glass_panel(0.1));
            widgets::icon_at(ui, art.center(), g, 18.0, theme::text());
        }
        _ => {}
    }
    let x = art.right() + 14.0;
    let right = match tick {
        Some(tick) => {
            let on = theme::anim_bool(ui.ctx(), resp.id.with("on"), tick == Tick::On, 0.15);
            let b = egui::Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), vec2(20.0, 20.0));
            // Faint while YouTube Music is asked which have the song.
            let a = if tick == Tick::Unknown { 0.4 } else { 1.0 };
            let edge = theme::with_alpha(theme::text_dim(), a * (1.0 - on));
            ui.painter().rect_stroke(b, 6.0, egui::Stroke::new(1.5, edge), egui::StrokeKind::Inside);
            if on > 0.0 {
                ui.painter().rect_filled(b, 6.0, theme::with_alpha(theme::text(), on));
                widgets::icon_at(ui, b.center(), theme::icon::CHECK, 14.0, theme::with_alpha(theme::on_text(), on));
            }
            b.left() - 12.0
        }
        None => rect.right() - 10.0,
    };
    widgets::text_at(ui, pos2(x, rect.center().y - 9.0), label, theme::semibold(14.0), theme::text(), right - x);
    resp.clicked()
}

fn download_confirmation(ctx: &egui::Context, prompt: &DownloadConfirmation, accent: Color32) -> Option<bool> {
    let DownloadConfirmation { target, title, count, .. } = prompt;
    let body = if target.is_some() {
        crate::tr!("dialog-download-collection-body", title = title.as_str(), count = *count)
    } else {
        crate::tr!("dialog-download-body", count = *count)
    };
    let id = egui::Id::unique("confirm-download");
    let pop = notes::modal_glass(ctx, id, [2.5, 1.72, 1.05], 24.0);
    let modal = egui::Modal::new(id).frame(notes::surface()).backdrop_color(theme::shade((if crate::shader::glass_ready() { 0.14 } else { 0.45 }) * pop)).show(ctx, |ui| {
        ui.multiply_opacity(pop);
        ui.set_width(440.0_f32.min(ctx.content_rect().width() - 48.0));
        egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            ui.label(egui::RichText::new(crate::tr!("settings-download")).font(theme::bold(22.0)).color(theme::text()));
            ui.add_space(18.0);
            ui.add(egui::Label::new(egui::RichText::new(body).font(theme::regular(14.0)).color(theme::text_dim())).wrap().selectable(true));
            ui.add_space(22.0);
            let (ok, _, cancel) = dialog_buttons(ui, &crate::tr!("dialog-download-count", count = *count), None, true, accent);
            (ok, cancel)
        }).inner
    });
    let (ok, cancel) = modal.inner;
    if ok {
        Some(true)
    } else if cancel || modal.should_close() {
        Some(false)
    } else {
        None
    }
}

/// A question that isn't about deleting anything, as a modal card with its answer in the
/// accent: Some(true) yes, Some(false) cancel, None still open.
fn question(ctx: &egui::Context, heading: &str, body: &str, label: &str, accent: Color32) -> Option<bool> {
    let id = egui::Id::unique("confirm-question");
    let pop = notes::modal_glass(ctx, id, [2.5, 1.72, 1.05], 24.0);
    let modal = egui::Modal::new(id).frame(notes::surface()).backdrop_color(theme::shade((if crate::shader::glass_ready() { 0.14 } else { 0.45 }) * pop)).show(ctx, |ui| {
        ui.multiply_opacity(pop);
        ui.set_width(440.0_f32.min(ctx.content_rect().width() - 48.0));
        egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            ui.label(egui::RichText::new(heading).font(theme::bold(22.0)).color(theme::text()));
            ui.add_space(18.0);
            ui.add(egui::Label::new(egui::RichText::new(body).font(theme::regular(14.0)).color(theme::text_dim())).wrap().selectable(true));
            ui.add_space(22.0);
            let (ok, _, cancel) = dialog_buttons(ui, label, None, true, accent);
            (ok, cancel)
        }).inner
    });
    let (ok, cancel) = modal.inner;
    if ok {
        Some(true)
    } else if cancel || modal.should_close() {
        Some(false)
    } else {
        None
    }
}

/// Whether `modal` was closed without an answer. Escape is for the one on top only: under
/// another, it stays.
fn dismissed<T>(modal: &egui::ModalResponse<T>) -> bool {
    modal.should_close() || modal.is_top_modal && modal.response.ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

/// A question like "Delete playlist?" as a modal card, its answer in red: Some(true)
/// yes, Some(false) cancel, None still open. `name` is the button's, for screen readers.
fn confirm(ctx: &egui::Context, heading: &str, body: &str, label: &str, name: &str) -> Option<bool> {
    let mut answer = None;
    let modal_id = egui::Id::unique("confirm-delete");
    let pop = notes::modal_glass(ctx, modal_id, [2.5, 1.72, 1.05], 24.0);
    let modal = egui::Modal::new(modal_id).frame(notes::surface()).backdrop_color(theme::shade((if crate::shader::glass_ready() { 0.14 } else { 0.45 }) * pop)).show(ctx, |ui| {
        ui.multiply_opacity(pop);
        ui.set_width(400.0_f32.min(ctx.content_rect().width() - 48.0));
        egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            ui.label(egui::RichText::new(heading).font(theme::bold(22.0)).color(theme::text()));
            ui.add_space(10.0);
            ui.add(egui::Label::new(egui::RichText::new(body).font(theme::regular(14.0)).color(theme::text_dim())).wrap().selectable(true));
            ui.add_space(22.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                // Destructive action in red, white text.
                let g = ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(14.0), Color32::WHITE);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(g.size().x + 40.0, 38.0), egui::Sense::click());
                let resp = widgets::named(resp, name).on_hover_cursor(egui::CursorIcon::PointingHand);
                let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
                ui.painter().rect_filled(rect, 19.0, theme::lerp_color(Color32::from_rgb(214, 40, 57), Color32::from_rgb(236, 56, 72), h));
                ui.painter().galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
                if resp.clicked() {
                    answer = Some(true);
                }
                if widgets::pill(ui, crate::tr!("ui-cancel"), None, false).clicked() {
                    answer = Some(false);
                }
            });
        });
    });
    if answer.is_none() && (modal.should_close() || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        answer = Some(false);
    }
    answer
}

pub(super) struct AlbumCover {
    thumbs: Vec<crate::model::Thumb>,
    /// When the page behind was asked for, and when the preview first showed.
    asked_at: Option<f64>,
    opened_at: Option<f64>,
    closing_at: Option<f64>,
    /// Set once the page behind is taken, which is a frame after it's asked for.
    taken: std::sync::Arc<std::sync::atomic::AtomicBool>,
    backdrop: Backdrop,
}

/// The page behind the preview, in gray.
enum Backdrop {
    /// On its way, made gray off the UI thread.
    Coming(std::sync::mpsc::Receiver<egui::ColorImage>),
    /// Shown, fading in from `since`, at the window's size then (in pixels).
    Shown { texture: egui::TextureHandle, since: f64, size: [usize; 2] },
    /// None to show: it didn't come, it would have the preview in it, or the window changed
    /// size since. The live page is dimmed instead.
    Live,
}

impl AlbumCover {
    pub(super) fn new(thumbs: Vec<crate::model::Thumb>) -> Self {
        Self { thumbs, asked_at: None, opened_at: None, closing_at: None, taken: Default::default(), backdrop: Backdrop::Live }
    }

    /// Draws the preview; true once it's closed.
    fn show(&mut self, ctx: &egui::Context) -> bool {
        use std::sync::atomic::Ordering;
        let now = ctx.input(|i| i.time);
        let Some(asked_at) = self.asked_at else {
            let (send, image) = std::sync::mpsc::channel();
            let (wake, taken) = (ctx.clone(), self.taken.clone());
            // The page as drawn, album art and all. The integration takes it while painting
            // the next frame, so until then the preview isn't drawn, or it would be in it.
            ctx.request_screenshot(move |frame| {
                taken.store(true, Ordering::Relaxed);
                std::thread::spawn(move || {
                    let mut gray = std::sync::Arc::unwrap_or_clone(frame);
                    for pixel in &mut gray.pixels {
                        let [r, g, b, _] = pixel.to_srgba_unmultiplied();
                        let luma = (54 * u32::from(r) + 183 * u32::from(g) + 19 * u32::from(b)) / 256;
                        *pixel = Color32::from_gray(luma as u8);
                    }
                    if send.send(gray).is_ok() {
                        wake.request_repaint();
                    }
                });
            });
            self.asked_at = Some(now);
            self.backdrop = Backdrop::Coming(image);
            return false;
        };
        let opened_at = match self.opened_at {
            Some(at) => at,
            // A frame or two; past a tenth of a second the preview opens over the live page.
            None if !self.taken.load(Ordering::Relaxed) && now - asked_at < 0.1 => {
                ctx.request_repaint();
                return ctx.input(|i| i.key_pressed(egui::Key::Escape));
            }
            None => {
                if !self.taken.load(Ordering::Relaxed) {
                    self.backdrop = Backdrop::Live;
                }
                *self.opened_at.insert(now)
            }
        };
        if let Backdrop::Coming(image) = &self.backdrop {
            match image.try_recv() {
                Ok(image) => {
                    let size = image.size;
                    let texture = ctx.load_texture("album-cover-backdrop", image, egui::TextureOptions::LINEAR);
                    self.backdrop = Backdrop::Shown { texture, since: now, size };
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.backdrop = Backdrop::Live,
            }
        }
        // Stretched to a resized window it would no longer line up with the page.
        if let Backdrop::Shown { size, .. } = &self.backdrop {
            let window = (ctx.viewport_rect().size() * ctx.pixels_per_point()).round();
            if (window.x - size[0] as f32).abs() > 1.0 || (window.y - size[1] as f32).abs() > 1.0 {
                self.backdrop = Backdrop::Live;
            }
        }
        let backdrop = match &self.backdrop {
            Backdrop::Shown { texture, since, .. } => {
                let seen = if theme::anim_off() { 1.0 } else { theme::ease_out(((now - since) / theme::secs(0.2)) as f32) };
                if seen < 1.0 {
                    ctx.request_repaint();
                }
                Some((texture, seen))
            }
            Backdrop::Coming(_) | Backdrop::Live => None,
        };
        draw_album_cover(ctx, &self.thumbs, now, opened_at, &mut self.closing_at, backdrop)
    }
}

/// `background`: the gray page behind, and how far it has faded in over the live one.
fn draw_album_cover(ctx: &egui::Context, thumbs: &[crate::model::Thumb], now: f64, opened_at: f64, closing_at: &mut Option<f64>, background: Option<(&egui::TextureHandle, f32)>) -> bool {
    use egui::{Rect, Sense, Vec2, vec2};

    let id = egui::Id::unique("album-cover-preview");
    let screen = ctx.content_rect();
    let side = (screen.width() - 72.0).min(screen.height() - 108.0).clamp(32.0, 800.0);
    let animations = !theme::anim_off();
    let elapsed = now - opened_at;
    let progress = if animations { theme::ease_out((elapsed / theme::secs(0.32)) as f32) } else { 1.0 };
    let backdrop_in = if animations {
        theme::ease_in_out(((closing_at.unwrap_or(now) - opened_at) / theme::secs(0.48)) as f32)
    } else {
        1.0
    };
    let backdrop_out = closing_at.map_or(0.0, |closed| theme::ease_in_out(((now - closed) / theme::secs(0.28)) as f32));
    if closing_at.is_some() && (!animations || backdrop_out >= 1.0) {
        return true;
    }
    if closing_at.is_some() || progress < 1.0 || backdrop_in < 1.0 {
        ctx.request_repaint();
    }
    let backdrop_opacity = backdrop_in * (1.0 - backdrop_out);
    let modal = egui::Modal::new(id)
        .frame(egui::Frame::NONE)
        .backdrop_color(Color32::from_black_alpha((60.0 * backdrop_opacity * (1.0 - background.map_or(0.0, |(_, seen)| seen))) as u8))
        .show(ctx, |ui| {
            if let Some((texture, seen)) = background {
                ctx.layer_painter(ui.layer_id()).with_clip_rect(screen).image(
                    texture.id(),
                    ctx.viewport_rect(),
                    Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    Color32::from_gray(205).gamma_multiply(backdrop_opacity * seen),
                );
            }
            if closing_at.is_some() {
                return false;
            }
            ui.set_opacity(progress);
            ui.set_width(side);
            let (slot, hover) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            let art = Rect::from_center_size(slot.center(), slot.size() * egui::lerp(0.68..=1.0, progress));
            let pointer = hover.hover_pos().filter(|pos| art.contains(*pos));
            let normal = pointer.map_or(Vec2::ZERO, |pos| (pos - art.center()) / (side * 0.5));
            let tilt = if !animations {
                Vec2::ZERO
            } else {
                let time = theme::secs(0.14) as f32;
                vec2(
                    ctx.animate_value_with_time(id.with("tilt-x"), normal.x, time),
                    ctx.animate_value_with_time(id.with("tilt-y"), normal.y, time),
                ) * progress * 0.16
            };
            // Rounded like the album page's cover, scaled up with it.
            let radius = (theme::card_radius() + 2.0) * art.width() / 232.0;
            widgets::paint_preview_cover(ui, art, thumbs, side, radius, tilt);
            ui.add_space(14.0);
            ui.vertical_centered(|ui| widgets::default_chip(ui, crate::tr!("ui-close"), true).clicked()).inner
        });
    if closing_at.is_none() && (modal.inner || modal.should_close()) {
        if !animations {
            return true;
        }
        *closing_at = Some(now);
        ctx.request_repaint();
    }
    false
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Dialog, DoneAdds, DownloadConfirmation, DownloadConfirmations, IMPORT_LIMIT, Membership, Target, Tick, Ticks, Track, forget_account, lyrics_search_stays, read_import_file};

    /// Another song playing closes the lyrics search, even when its body (drawn or not)
    /// has nothing to say.
    #[test]
    fn a_song_change_closes_the_lyrics_search() {
        assert!(lyrics_search_stays(false, false, false));
        assert!(!lyrics_search_stays(true, false, false));
        assert!(!lyrics_search_stays(false, true, false));
        assert!(!lyrics_search_stays(false, false, true));
    }

    /// The lyrics search window sits on `Order::Foreground` (like `egui::Modal`), so the
    /// seek bar's `Order::Middle` waveform/knob overlays stay behind it even when moved to
    /// the top of their order.
    #[test]
    fn lyrics_search_window_stays_above_middle_overlays() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
        let mut open = true;
        let mut window_layer = None;
        let mut window_rect = None;
        for _ in 0..2 {
            let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                let window = super::manual_lyrics_window("song-1", egui::vec2(440.0, 480.0), &mut open)
                    .show(ui.ctx(), |ui| ui.label("results"))
                    .expect("lyrics search window is open");
                window_layer = Some(window.response.layer_id);
                window_rect = Some(window.response.rect);
                let overlay = egui::Area::new(egui::Id::unique("seek-knob-hit"))
                    .order(egui::Order::Middle)
                    .fixed_pos(egui::Pos2::ZERO)
                    .show(ui.ctx(), |ui| ui.allocate_exact_size(screen.size(), egui::Sense::hover()));
                ui.ctx().move_to_top(overlay.response.layer_id);
            });
            out.textures_delta.clear();
        }
        let layer = window_layer.unwrap();
        assert_eq!(layer.order, egui::Order::Foreground);
        assert!(layer.order > egui::Order::Middle);
        assert_eq!(ctx.layer_id_at(window_rect.unwrap().center()), Some(layer));
    }

    fn songs(ids: &[&str]) -> Vec<Track> {
        ids.iter().map(|id| Track { id: (*id).to_owned(), ..Default::default() }).collect()
    }

    fn question(playlist: &str) -> Dialog {
        Dialog::ConfirmAddDuplicates { playlist_id: playlist.into(), playlist_title: playlist.into(), tracks: songs(&["a", "b"]), duplicates: Vec::new() }
    }

    fn asked_about(dialog: Option<Dialog>) -> Option<String> {
        match dialog {
            Some(Dialog::ConfirmAddDuplicates { playlist_id, .. }) => Some(playlist_id),
            _ => None,
        }
    }

    #[test]
    fn only_dones_own_adds_go_without_their_toast() {
        let mut adds = DoneAdds::default();
        let picked = songs(&["a", "b"]);
        let ids: Vec<String> = picked.iter().map(|t| t.id.clone()).collect();
        adds.sent("PL1", &picked);
        adds.sent("PL2", &picked);
        // Another add to the same playlist, answered first, isn't Done's.
        assert!(!adds.answered("PL1", &["c".to_owned()]));
        assert!(adds.answered("PL1", &ids));
        assert!(!adds.answered("PL1", &ids));
        assert!(adds.answered("PL2", &ids));
    }

    #[test]
    fn done_asks_about_duplicates_in_every_playlist_in_turn() {
        // Done added the same songs to three playlists; each already had some of them. The
        // first question shows, and the others wait for it.
        let mut adds = DoneAdds::default();
        adds.ask_later(question("PL2"));
        adds.ask_later(question("PL3"));
        assert_eq!(asked_about(adds.next_question()).as_deref(), Some("PL2"));
        assert_eq!(asked_about(adds.next_question()).as_deref(), Some("PL3"));
        assert!(adds.next_question().is_none());
    }

    #[test]
    fn switching_accounts_forgets_picks_and_questions() {
        for open in [
            Dialog::PickPlaylist { tracks: songs(&["a"]), query: String::new(), ticks: Ticks::new(Membership::AddOnly) },
            question("PL1"),
        ] {
            let mut dialog = Some(open);
            let mut adds = DoneAdds::default();
            adds.sent("PL1", &songs(&["a"]));
            adds.ask_later(question("PL2"));
            forget_account(&mut dialog, &mut adds);
            assert!(dialog.is_none());
            assert!(!adds.answered("PL1", &["a".to_owned()]));
            assert!(adds.next_question().is_none());
        }
        // A dialog not about its playlists stays.
        let mut dialog = Some(Dialog::Description { title: "t".into(), text: "x".into() });
        forget_account(&mut dialog, &mut DoneAdds::default());
        assert!(dialog.is_some());
    }

    /// Escape closes one dialog at a time: the one under another isn't answered with it,
    /// whichever of the two was opened first.
    #[test]
    fn escape_is_for_the_dialog_on_top() {
        for order in [["a", "b"], ["b", "a"]] {
            let ctx = egui::Context::default();
            let mut open = order.to_vec();
            let mut frame = |escape: bool| {
                let key = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
                let input = egui::RawInput { events: escape.then_some(key).into_iter().collect(), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    open.retain(|id| !super::dismissed(&egui::Modal::new(egui::Id::unique(*id)).show(ui.ctx(), |ui| ui.label("modal"))));
                });
                out.textures_delta.clear();
                open.clone()
            };
            frame(false);
            assert_eq!(frame(false), order);
            assert_eq!(frame(true), order[..1]);
            assert_eq!(frame(false), order[..1]);
            assert!(frame(true).is_empty());
        }
    }

    #[test]
    fn ticks_diff_tracks_added_and_removed_when_known() {
        let mut ticks = Ticks::new(Membership::Asking);
        ticks.answered(Some(HashSet::from(["PL1".into(), "PL2".into()])));
        assert_eq!(ticks.diff(), (vec![], vec![]));

        // Untick PL1, tick PL3, and toggle PL4 on then back off.
        ticks.toggle("PL1");
        ticks.toggle("PL3");
        ticks.toggle("PL4");
        ticks.toggle("PL4");
        assert_eq!(ticks.diff(), (vec!["PL3".to_owned()], vec!["PL1".to_owned()]));

        // Re-ticking PL1 cancels its removal.
        ticks.toggle("PL1");
        assert_eq!(ticks.diff(), (vec!["PL3".to_owned()], vec![]));
    }

    #[test]
    fn ticks_add_only_allows_unticking_before_done() {
        let mut ticks = Ticks::new(Membership::AddOnly);
        assert_eq!(ticks.tick("PL1"), Tick::Off);
        ticks.toggle("PL1");
        ticks.toggle("PL2");
        assert_eq!(ticks.tick("PL1"), Tick::On);
        ticks.toggle("PL1");
        assert_eq!(ticks.tick("PL1"), Tick::Off);
        assert_eq!(ticks.diff(), (vec!["PL2".to_owned()], vec![]));
    }

    #[test]
    fn ticks_asking_preserves_early_clicks_after_answer() {
        let mut ticks = Ticks::new(Membership::Asking);
        assert_eq!(ticks.tick("PL1"), Tick::Unknown);
        // Click PL1 (already on YouTube) and PL2 (new) before the answer arrives.
        ticks.toggle("PL1");
        ticks.toggle("PL2");
        ticks.held = true;
        ticks.answered(Some(HashSet::from(["PL1".into(), "PL3".into()])));
        // A press held across the answer doesn't untick PL3.
        ticks.toggle("PL3");
        assert_eq!(ticks.tick("PL3"), Tick::On);
        ticks.held = false;
        assert_eq!(ticks.diff(), (vec!["PL2".to_owned()], vec![]));
    }

    #[test]
    fn a_playlist_known_to_have_the_song_is_ticked_before_the_answer() {
        let has = || Ticks::asking(Some("PL1".into()));
        // The answer lags the add, lists it, or never comes: Done adds it no second time.
        for ids in [Some(HashSet::new()), Some(HashSet::from(["PL1".into()])), None] {
            let mut ticks = has();
            assert_eq!(ticks.tick("PL1"), Tick::On);
            assert_eq!(ticks.diff(), (vec![], vec![]));
            ticks.answered(ids.clone());
            assert_eq!(ticks.tick("PL1"), Tick::On);
            assert_eq!(ticks.diff(), (vec![], vec![]));
            ticks.toggle("PL1");
            assert_eq!(ticks.diff(), (vec![], vec!["PL1".to_owned()]));

            // Unticked before the answer, it stays that way.
            let mut ticks = has();
            ticks.toggle("PL1");
            ticks.answered(ids);
            assert_eq!(ticks.diff(), (vec![], vec!["PL1".to_owned()]));
        }
    }

    fn playlist(id: &str, kept: bool, count: usize) -> DownloadConfirmation {
        DownloadConfirmation { target: Some(Target::Playlist(id.into())), title: id.into(), tracks: Vec::new(), count, kept, manual: !kept }
    }

    #[test]
    fn two_kept_download_confirmations_are_answered_in_order() {
        let mut confirmations = DownloadConfirmations::default();
        confirmations.push(playlist("A", true, 101));
        confirmations.push(playlist("B", true, 102));
        confirmations.push(playlist("A", true, 101));
        assert!(confirmations.contains_kept("A") && confirmations.contains_kept("B"));
        assert!(confirmations.ask(|prompt| {
            assert_eq!(prompt.kept_id(), Some("A"));
            None
        }).is_none());

        for id in ["A", "B"] {
            let (prompt, accepted) = confirmations.ask(|prompt| {
                assert_eq!(prompt.kept_id(), Some(id));
                Some(true)
            }).unwrap();
            assert!(accepted);
            assert_eq!(prompt.kept_id(), Some(id));
            assert!(!confirmations.contains_kept(id));
        }
        assert!(confirmations.is_empty());
    }

    #[test]
    fn cancelling_a_queued_kept_download_preserves_the_other_prompts() {
        let mut confirmations = DownloadConfirmations::default();
        confirmations.push(playlist("A", true, 101));
        confirmations.push(playlist("B", true, 102));
        confirmations.push(playlist("C", true, 103));
        confirmations.push(playlist("A", false, 104));
        confirmations.push(playlist("C", false, 105));
        confirmations.cancel_kept("B");
        confirmations.cancel_kept("C");

        let (first, accepted) = confirmations.ask(|_| Some(false)).unwrap();
        assert!(!accepted);
        assert_eq!(first.kept_id(), Some("A"));
        assert_eq!(first.count, 104);
        let (next, accepted) = confirmations.ask(|_| Some(true)).unwrap();
        assert!(accepted);
        assert_eq!(next.title, "C");
        assert_eq!(next.count, 105);
        assert_eq!(next.kept_id(), None);
        assert!(confirmations.is_empty());
    }

    fn temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("ytm-rs-import-{name}"));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn import_reads_utf8_and_utf16_and_says_what_it_cannot_read() {
        let utf8 = temp("utf8.lrc", "[00:01.00]Xin chào\n[00:05.00]Thế giới\n".as_bytes());
        assert_eq!(read_import_file(&utf8).unwrap(), "[00:01.00]Xin chào\n[00:05.00]Thế giới\n");

        // A UTF-8 BOM is stripped, not left on the first line.
        let bom = temp("bom.lrc", b"\xEF\xBB\xBF[00:01.00]one\n");
        assert_eq!(read_import_file(&bom).unwrap(), "[00:01.00]one\n");

        // UTF-16, both byte orders, by its BOM.
        let mut le = vec![0xFF, 0xFE];
        le.extend("[00:01.00]một\n".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(read_import_file(&temp("le.lrc", &le)).unwrap(), "[00:01.00]một\n");
        let mut be = vec![0xFE, 0xFF];
        be.extend("[00:01.00]một\n".encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(read_import_file(&temp("be.lrc", &be)).unwrap(), "[00:01.00]một\n");

        // Something that isn't text at all says so, instead of a raw UTF-8 error.
        let bad = temp("bad.lrc", &[0xFF, 0x00, 0xC3, 0x28]);
        assert_eq!(read_import_file(&bad).unwrap_err(), crate::tr!("dialog-lyrics-import-not-utf8"));

        // UTF-16 that isn't whole (an odd byte over, or half a surrogate pair) says so too,
        // instead of reading as replacement characters.
        let mut odd = le.clone();
        odd.push(b'a');
        assert_eq!(read_import_file(&temp("odd.lrc", &odd)).unwrap_err(), crate::tr!("dialog-lyrics-import-not-utf8"));
        let lone = [0xFF, 0xFE, 0x00, 0xD8, b'a', 0x00];
        assert_eq!(read_import_file(&temp("lone.lrc", &lone)).unwrap_err(), crate::tr!("dialog-lyrics-import-not-utf8"));

        // A file past the limit is refused, and one right at it is read.
        let big = temp("big.lrc", &vec![b'a'; IMPORT_LIMIT as usize + 1]);
        assert!(read_import_file(&big).unwrap_err().contains("2 MB"));
        let full = temp("full.lrc", &vec![b'a'; IMPORT_LIMIT as usize]);
        assert_eq!(read_import_file(&full).unwrap().len(), IMPORT_LIMIT as usize);

        // Parsed with the file: one with no usable lines says so.
        let blank = temp("blank.lrc", b" \n\t\n");
        assert_eq!(super::import_lyrics(&blank, 60_000).unwrap_err(), crate::tr!("dialog-lyrics-import-empty"));
        assert_eq!(super::import_lyrics(&utf8, 60_000).unwrap().lines.len(), 2);

        for p in [utf8, bom, bad, big, full, blank, temp("odd.lrc", b""), temp("lone.lrc", b"")] {
            let _ = std::fs::remove_file(p);
        }
    }
}
