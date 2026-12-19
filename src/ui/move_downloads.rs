//! The question, once after the app was renamed, whether the downloads go to the folder by
//! its new name. No keeps the old folder for good; the app closed with it unanswered, or the
//! folder away, it's asked the next time.

use std::sync::mpsc::{Receiver, TryRecvError};

use crate::downloads::{Moved, Offer};
use crate::theme;

use super::dialogs::dialog_buttons_or;
use super::{App, BackupPrompt, notes, widgets};

/// Where it's kept that it was answered.
pub(super) const ASKED_KEY: &str = "download_move_asked";

pub(super) enum MoveDownloads {
    /// Whether there's anything to ask isn't known yet.
    Looking,
    Asking(&'static Offer),
    Moving(&'static Offer, Receiver<Moved>),
    /// Answered, now or before, or nothing to ask this time.
    Over { answered: bool },
}

impl MoveDownloads {
    pub(super) fn new(saved: Option<String>) -> Self {
        if saved.is_some_and(|v| v == "1") { Self::Over { answered: true } } else { Self::Looking }
    }

    pub(super) fn answered(&self) -> bool {
        matches!(self, Self::Over { answered: true })
    }

    /// Other dialogs wait while the files move.
    pub(super) fn moving(&self) -> bool {
        matches!(self, Self::Moving(..))
    }

    /// Still to be asked or answered: the card about the new version waits for it.
    pub(super) fn pending(&self) -> bool {
        !matches!(self, Self::Over { .. })
    }
}

fn id() -> egui::Id {
    egui::Id::unique("move-downloads")
}

impl App {
    /// Each frame, with the window hidden too: whether there's a question, and how a move went.
    pub(super) fn poll_move_downloads(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        match &self.move_downloads {
            MoveDownloads::Looking => match crate::downloads::move_offer() {
                // It's a matter of moments, and nothing else might draw by then.
                None => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
                Some(None) => self.move_downloads = MoveDownloads::Over { answered: false },
                Some(Some(offer)) => {
                    self.move_downloads = MoveDownloads::Asking(offer);
                    ctx.request_repaint();
                }
            },
            MoveDownloads::Moving(_, done) => {
                let moved = match done.try_recv() {
                    Ok(moved) => moved,
                    Err(TryRecvError::Empty) => return,
                    Err(TryRecvError::Disconnected) => Moved::Nothing,
                };
                self.all_downloaded.clear();
                self.toast(match moved {
                    Moved::All => crate::tr!("status-downloads-moved").to_owned(),
                    Moved::But(left) => crate::tr!("status-downloads-moved-but", count = left),
                    Moved::Nothing => crate::tr!("status-downloads-not-moved").to_owned(),
                });
                // With nothing moved it's asked again on the next start.
                self.answer_move_downloads(moved != Moved::Nothing, frame);
                ctx.request_repaint();
            }
            MoveDownloads::Asking(_) | MoveDownloads::Over { .. } => {}
        }
    }

    /// Over for this run, and saved now rather than with the next save.
    fn answer_move_downloads(&mut self, answered: bool, frame: &mut eframe::Frame) {
        self.move_downloads = MoveDownloads::Over { answered };
        if let Some(storage) = frame.storage_mut() {
            eframe::App::save(self, storage);
            storage.flush();
        }
    }

    /// Whether something else is asking, or being done, that the question waits for.
    fn move_downloads_waits(&self, ctx: &egui::Context) -> bool {
        self.dialog.is_some()
            || self.done_adds.waiting()
            || !self.download_confirmations.is_empty()
            || self.backup_prompt == BackupPrompt::Open
            || self.notes_dialog.is_some()
            || self.palette.is_open()
            || self.hotkeys.capturing()
            || self.signing_in.load(std::sync::atomic::Ordering::Relaxed)
            || egui::Popup::is_any_open(ctx)
            || ctx.memory(|m| m.top_modal_layer()).is_some_and(|l| l.id != id())
    }

    pub(super) fn draw_move_downloads(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let (offer, moving) = match &self.move_downloads {
            MoveDownloads::Asking(offer) => (*offer, false),
            MoveDownloads::Moving(offer, _) => (*offer, true),
            _ => return,
        };
        // Full screen and the mini player are left alone.
        if self.fullscreen || self.mini.busy() || (!moving && self.move_downloads_waits(ctx)) {
            return;
        }
        let accent = self.accent_color();
        widgets::modal_extras(ctx, id());
        let modal = egui::Modal::new(id()).frame(notes::surface()).backdrop_color(theme::shade(0.55)).show(ctx, |ui| {
            ui.set_width(460.0_f32.min(ctx.content_rect().width() - 48.0));
            egui::Frame::new().inner_margin(egui::Margin { left: 26, right: 26, top: 24, bottom: 22 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                widgets::note(ui, crate::tr!("dialog-move-downloads-title"), theme::bold(22.0), theme::text());
                ui.add_space(18.0);
                widgets::note(ui, crate::tr!("dialog-move-downloads-body"), theme::regular(14.0), theme::text_dim());
                for (label, path) in [(crate::tr!("dialog-move-downloads-from"), &offer.from), (crate::tr!("dialog-move-downloads-to"), &offer.to)] {
                    ui.add_space(12.0);
                    widgets::note(ui, label, theme::semibold(12.0), theme::text_dim());
                    ui.add_space(2.0);
                    let path = egui::RichText::new(path.display().to_string()).font(theme::regular(12.5)).color(theme::text_dim());
                    // Under its label, which is on the right in a right-to-left language.
                    let side = if crate::i18n::rtl() { egui::Align::Max } else { egui::Align::Min };
                    ui.with_layout(egui::Layout::top_down(side), |ui| ui.add(egui::Label::new(path).wrap().selectable(true)));
                }
                ui.add_space(22.0);
                if moving {
                    // As tall as the buttons it takes the place of, so the card stays as it is.
                    let row = if crate::i18n::rtl() { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 38.0), row, |ui| {
                        widgets::loader(ui);
                        ui.add_space(10.0);
                        ui.label(widgets::ui_text(crate::tr!("dialog-move-downloads-moving"), theme::regular(14.0), theme::text_dim()));
                    });
                    return (false, false);
                }
                let (yes, _, no) = dialog_buttons_or(ui, crate::tr!("dialog-move-downloads"), None, crate::tr!("dialog-move-downloads-keep"), true, accent);
                (yes, no)
            }).inner
        });
        if moving {
            return;
        }
        let (yes, no) = modal.inner;
        // Esc, but not a click outside, which needn't have been about this.
        let esc = modal.is_top_modal && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if yes {
            let (done, result) = std::sync::mpsc::channel();
            self.move_downloads = MoveDownloads::Moving(offer, result);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = done.send(crate::downloads::move_to_new_folder());
                ctx.request_repaint();
            });
        } else if no || esc {
            self.answer_move_downloads(true, frame);
            ctx.request_repaint();
        }
    }
}
