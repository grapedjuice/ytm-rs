mod drop;
mod library_ui;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::model::Track;

use super::App;

type OpenResult = Vec<anyhow::Result<Track>>;

pub(super) struct State {
    library: library_ui::LibraryUi,
    opened: Arc<Mutex<Option<OpenResult>>>,
    picking: bool,
    pub history: Vec<Track>,
    history_generation: u64,
    pub lyrics_generation: Option<u64>,
}

impl State {
    pub fn new(history: Vec<Track>, dir: &Path) -> Self {
        Self {
            library: library_ui::LibraryUi::new(dir), history,
            opened: Default::default(), picking: false, history_generation: 0, lyrics_generation: None,
        }
    }
}

fn read(files: Vec<PathBuf>, dir: &Path) -> OpenResult {
    files.iter().filter(|p| crate::local::is_flac(p)).map(|p| crate::local::read_with_cover(p, dir)).collect()
}

impl App {
    pub(super) fn pick_local(&mut self, ctx: &egui::Context) {
        if self.local.picking {
            return;
        }
        self.local.picking = true;
        let (opened, ctx, dir) = (self.local.opened.clone(), ctx.clone(), self.backend.data_dir().to_owned());
        std::thread::spawn(move || {
            let files = rfd::FileDialog::new()
                .set_title(crate::tr!("local-open-files"))
                .add_filter(crate::tr!("local-flac-files"), &["flac"])
                .pick_files();
            *opened.lock().unwrap() = Some(files.map(|paths| read(paths, &dir)).unwrap_or_default());
            ctx.request_repaint();
        });
    }

    pub(super) fn dev_local_files(&self, paths: &str) {
        *self.local.opened.lock().unwrap() = Some(read(paths.split('|').map(PathBuf::from).collect(), self.backend.data_dir()));
    }

    pub(super) fn poll_local(&mut self, ctx: &egui::Context) {
        library_ui::poll(self, ctx);
        let result = self.local.opened.lock().unwrap().take();
        if let Some(result) = result {
            self.local.picking = false;
            let opened: Vec<Track> = result.iter().filter_map(|item| item.as_ref().ok()).cloned().collect();
            if !opened.is_empty() {
                self.local.library.import_opened(opened);
                ctx.request_repaint();
            }
            self.open_local_results(result);
        }
        if self.local.history_generation != self.generation
            && self.audio.status.started(self.generation)
            && let Some(track) = self.current().filter(|t| t.is_local()).cloned()
        {
            self.local.history_generation = self.generation;
            self.local.history.retain(|t| t.id != track.id);
            self.local.history.insert(0, track);
            self.local.history.truncate(100);
        }
        if self.np_open && self.np_tab == super::NpTab::Lyrics && self.local.lyrics_generation != Some(self.generation)
            && let Some(track) = self.playing_track().filter(|t| t.is_local()).cloned()
        {
            self.local.lyrics_generation = Some(self.generation);
            self.backend.request(crate::backend::Req::Lyrics(track));
        }
    }

    fn open_local_results(&mut self, result: OpenResult) {
        let mut tracks = Vec::new();
        for item in result {
            match item {
                Ok(track) => tracks.push(track),
                Err(e) => {
                    log::warn!("open local: {e}");
                    self.toast(e.to_string());
                }
            }
        }
        if !tracks.is_empty() {
            if self.jam.guest() {
                self.toast(crate::tr!("local-queue-unavailable"));
            } else {
                self.queue_source = None;
                self.play_list(tracks, 0);
            }
        }
    }
}

pub(super) fn page(app: &mut App, ui: &mut egui::Ui, now: f64) {
    library_ui::page(app, ui, now);
}
