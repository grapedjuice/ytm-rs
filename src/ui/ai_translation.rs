//! The opt-in provider and API-key form in Settings › Lyrics.

use egui::Ui;

use super::pages::setting_row;
use super::widgets::pill;
use super::dialogs::password_field;
use super::{App, text_field};
use crate::backend::Backend;
use crate::translate::{AiConfig, AiDetails, AiProvider};

pub(super) struct Form {
    active: Option<AiDetails>,
    edit: Option<AiDetails>,
    key: String,
    error: bool,
}

impl Form {
    pub fn new(backend: &Backend) -> Self {
        Self { active: backend.ai_translation_details(), edit: None, key: String::new(), error: false }
    }
}

pub(super) fn settings(app: &mut App, ui: &mut Ui) {
    let form = &mut app.ai_translation;
    let mut disable = false;
    let provider = form.active.as_ref().map(|details| details.provider.label());
    let desc = provider.map_or_else(|| tr!("settings-ai-lyrics-desc").to_owned(), |provider| tr!("settings-ai-lyrics-active", provider = provider));
    setting_row(ui, tr!("settings-ai-lyrics"), Some(&desc), |ui| {
        if pill(ui, tr!("settings-ai-configure"), None, form.edit.is_some()).clicked() {
            form.edit = Some(form.active.clone().unwrap_or_default());
            form.key.clear();
            form.error = false;
        }
        if form.active.is_some() && pill(ui, tr!("settings-disconnect"), None, false).clicked() {
            disable = true;
        }
    });
    let mut save = None;
    let mut cancel = false;
    if let Some(details) = &mut form.edit {
        ui.label(tr!("settings-ai-send-lyrics"));
        setting_row(ui, tr!("settings-ai-provider"), None, |ui| {
            egui::ComboBox::from_id_salt("ai-lyric-provider").selected_text(details.provider.label()).show_ui(ui, |ui| {
                for provider in AiProvider::ALL {
                    if ui.selectable_value(&mut details.provider, provider, provider.label()).changed() {
                        details.model.clear();
                        details.endpoint.clear();
                        form.key.clear();
                    }
                }
            });
        });
        text_field(ui, tr!("settings-ai-model"), &mut details.model, false, tr!("settings-ai-model-hint"));
        if details.provider == AiProvider::Compatible {
            text_field(ui, tr!("settings-ai-endpoint"), &mut details.endpoint, false, "https://example.com/v1/chat/completions");
        }
        password_field(ui, tr!("settings-ai-api-key"), &mut form.key, tr!("settings-ai-api-key-hint"));
        ui.horizontal(|ui| {
            let config = AiConfig::new(details, &form.key);
            ui.add_enabled_ui(config.is_some(), |ui| {
                if pill(ui, tr!("settings-ai-enable"), None, true).clicked() {
                    save = config;
                }
            });
            cancel = pill(ui, tr!("ui-cancel"), None, false).clicked();
        });
    }
    if cancel {
        form.edit = None;
        form.key.clear();
        form.error = false;
    }
    if disable || save.is_some() {
        match app.backend.set_ai_translation(save) {
            Ok(()) => {
                form.active = app.backend.ai_translation_details();
                form.edit = None;
                form.key.clear();
                form.error = false;
                app.extras_asked = None;
                app.lyrics_extras = None;
            }
            Err(err) => {
                log::warn!("couldn't save the AI lyric provider: {err:#}");
                form.error = true;
            }
        }
    }
    if form.error {
        ui.label(tr!("settings-ai-save-error"));
    }
}
