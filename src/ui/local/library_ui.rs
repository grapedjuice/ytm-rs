use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};

use crate::local::library::{Library, Progress};
use crate::model::Track;
use crate::theme::icon;
use super::super::{Action, App, pages, widgets};

enum Job {
    Rescan,
    AddFolder(PathBuf),
    Locate(String, PathBuf),
    LocateFolder(PathBuf, PathBuf),
    Drop { files: Vec<PathBuf>, folders: Vec<PathBuf> },
    /// Songs already read, from Open files.
    Import(Vec<Track>),
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Sort {
    #[default]
    Title,
    Artist,
    Album,
    Added,
}

impl Sort {
    const ALL: [Self; 4] = [Self::Title, Self::Artist, Self::Album, Self::Added];

    fn label(self) -> &'static str {
        match self {
            Self::Title => tr!("local-sort-title"),
            Self::Artist => tr!("local-sort-artist"),
            Self::Album => tr!("local-sort-album"),
            Self::Added => tr!("local-sort-added"),
        }
    }
}

type Replacements = Vec<(String, Track)>;
type ResultSlot<T> = Arc<Mutex<Option<T>>>;
type ScanResult = anyhow::Result<(Library, Replacements)>;

struct Scan {
    progress: Arc<Progress>,
    result: ResultSlot<ScanResult>,
    opened: ResultSlot<super::OpenResult>,
}

pub(super) struct LibraryUi {
    library: Library,
    load_failed: bool,
    startup: bool,
    selected: ResultSlot<Option<Job>>,
    picking: bool,
    scan: Option<Scan>,
    drops: VecDeque<Job>,
    query: String,
    sort: Sort,
    order: Option<Vec<String>>,
}

impl LibraryUi {
    pub fn new(dir: &Path) -> Self {
        let loaded = Library::load(dir);
        let load_failed = loaded.is_err();
        if let Err(e) = &loaded {
            log::warn!("could not open the local library index: {e}");
        }
        Self {
            library: loaded.unwrap_or_default(), load_failed, startup: true,
            selected: Default::default(), picking: false, scan: None,
            drops: VecDeque::new(),
            query: String::new(), sort: Sort::Title, order: None,
        }
    }

    fn busy(&self) -> bool {
        self.load_failed || self.scan.is_some() || self.picking
    }

    pub(super) fn import_drop(&mut self, files: Vec<PathBuf>, folders: Vec<PathBuf>) -> bool {
        if self.load_failed { return false; }
        if !files.is_empty() || !folders.is_empty() {
            self.drops.push_back(Job::Drop { files, folders });
        }
        true
    }

    /// Files picked with Open files join the library, as files dropped on its page do.
    /// Queued like a drop: a scan already running works on its own copy and would
    /// overwrite an import made beside it.
    pub(super) fn import_opened(&mut self, tracks: Vec<Track>) {
        if !self.load_failed && !tracks.is_empty() {
            self.drops.push_back(Job::Import(tracks));
        }
    }

    fn pick(&mut self, ctx: &egui::Context, choose: impl FnOnce() -> Option<Job> + Send + 'static) {
        if self.busy() { return; }
        self.picking = true;
        let (slot, ctx) = (self.selected.clone(), ctx.clone());
        std::thread::spawn(move || {
            *slot.lock().unwrap() = Some(choose());
            ctx.request_repaint();
        });
    }

    fn scan(&mut self, ctx: &egui::Context, dir: &Path, job: Job) {
        if self.busy() { return; }
        let progress = Arc::new(Progress::default());
        let result: ResultSlot<_> = Default::default();
        let opened: ResultSlot<_> = Default::default();
        self.scan = Some(Scan { progress: progress.clone(), result: result.clone(), opened: opened.clone() });
        let (ctx, dir, mut library) = (ctx.clone(), dir.to_owned(), self.library.clone());
        std::thread::spawn(move || {
            let scanned = (|| {
                let replacements = match job {
                    Job::Rescan => Vec::new(),
                    Job::AddFolder(path) => {
                        library.add_folder(&path)?;
                        Vec::new()
                    }
                    Job::Locate(id, path) => vec![(id.clone(), library.locate(&id, &path, &dir)?)],
                    Job::LocateFolder(old, path) => library.move_folder(&old, &path)?,
                    Job::Drop { files, folders } => {
                        let mut imported = super::read(files, &dir);
                        for track in imported.iter().filter_map(|item| item.as_ref().ok()) {
                            library.import(track.clone());
                        }
                        for folder in folders {
                            if let Err(e) = library.add_folder(&folder) { imported.push(Err(e)); }
                        }
                        *opened.lock().unwrap() = Some(imported);
                        ctx.request_repaint();
                        Vec::new()
                    }
                    Job::Import(tracks) => {
                        for track in tracks {
                            library.import(track);
                        }
                        Vec::new()
                    }
                };
                library.scan(&dir, &progress);
                Ok((library, replacements))
            })();
            *result.lock().unwrap() = Some(scanned);
            ctx.request_repaint();
        });
    }

    fn replace(&mut self, library: Library, dir: &Path) -> bool {
        if let Err(e) = library.save(dir) {
            log::warn!("could not save the local library index: {e}");
            return false;
        }
        self.library = library;
        self.order = None;
        true
    }

    fn ordering(&mut self) {
        if self.order.is_some() { return; }
        let filter = self.query.to_lowercase();
        let words: Vec<&str> = filter.split_whitespace().collect();
        let mut rows = Vec::new();
        for (id, song) in &self.library.songs {
            let t = &song.track;
            let title = t.title.to_lowercase();
            let artist = t.artist_line().to_lowercase();
            let album = t.album.as_ref().map_or_else(String::new, |a| a.name.to_lowercase());
            if !words.iter().all(|w| title.contains(w) || artist.contains(w) || album.contains(w)) {
                continue;
            }
            rows.push((id, title, artist, album, song.added));
        }
        rows.sort_by(|a, b| {
            let primary = match self.sort {
                Sort::Title => a.1.cmp(&b.1),
                Sort::Artist => a.2.cmp(&b.2),
                Sort::Album => a.3.cmp(&b.3),
                Sort::Added => b.4.cmp(&a.4),
            };
            primary.then_with(|| a.1.cmp(&b.1)).then_with(|| a.0.cmp(b.0))
        });
        self.order = Some(rows.into_iter().map(|(id, ..)| id.clone()).collect());
    }
}

pub(super) fn poll(app: &mut App, ctx: &egui::Context) {
    let imported = app.local.library.scan.as_ref().and_then(|scan| scan.opened.lock().unwrap().take());
    if let Some(imported) = imported { app.open_local_results(imported); }
    let lib = &mut app.local.library;
    let dir = app.backend.data_dir().to_owned();
    if std::mem::take(&mut lib.startup) {
        if let Some(folder) = super::super::dev_var("YTM_LOCAL_FOLDER").filter(|p| !p.is_empty()) {
            lib.scan(ctx, &dir, Job::AddFolder(folder.into()));
        } else if !lib.library.folders.is_empty() || !lib.library.songs.is_empty() {
            lib.scan(ctx, &dir, Job::Rescan);
        }
    }
    let selected = lib.selected.lock().unwrap().take();
    if let Some(job) = selected {
        lib.picking = false;
        if let Some(job) = job {
            lib.scan(ctx, &dir, job);
        }
    }
    if !lib.busy() && let Some(batch) = lib.drops.pop_front() {
        lib.scan(ctx, &dir, batch);
    }
    let result = lib.scan.as_ref().and_then(|scan| scan.result.lock().unwrap().take());
    let Some(result) = result else { return };
    let finished = lib.scan.take().unwrap();
    if finished.progress.canceled.load(Relaxed) { return; }
    let imported = finished.opened.lock().unwrap().take();
    match result {
        Ok((library, replacements)) => {
            let scanned = finished.progress.visited.load(Relaxed);
            let reused = finished.progress.reused.load(Relaxed);
            log::info!("local library: scanned {scanned} files, reused {reused}");
            if lib.replace(library, &dir) {
                for (id, track) in replacements {
                    let updated = app.local.library.library.songs.get(&track.id).map_or(track, |s| s.track.clone());
                    for entry in &mut app.queue.entries {
                        if entry.track.id == id { entry.track = updated.clone(); }
                    }
                    for t in &mut app.local.history {
                        if t.id == id { *t = updated.clone(); }
                    }
                }
            } else {
                app.toast(tr!("local-library-save-error"));
            }
        }
        Err(e) => app.toast(e.to_string()),
    }
    if let Some(imported) = imported { app.open_local_results(imported); }
}

enum RowAction {
    Play(String),
    Remove(String),
    Locate(String),
}

pub(super) fn page(app: &mut App, ui: &mut egui::Ui, now: f64) {
    let dir = app.backend.data_dir().to_owned();
    let rows = pages::Rows::new(app, now);
    let mut open = false;
    let lib = &mut app.local.library;
    ui.horizontal_wrapped(|ui| {
        open = widgets::pill(ui, tr!("local-open-files"), Some(icon::FOLDER_OPEN), true).clicked();
        ui.add_enabled_ui(!lib.busy(), |ui| {
            if widgets::pill(ui, tr!("local-add-folder"), None, false).clicked() {
                lib.pick(ui.ctx(), || rfd::FileDialog::new().set_title(tr!("local-add-folder")).pick_folder().map(Job::AddFolder));
            }
            // Before a folder or a song is added there's nothing to scan.
            let scannable = !lib.library.folders.is_empty() || !lib.library.songs.is_empty();
            ui.add_enabled_ui(scannable, |ui| {
                if widgets::pill(ui, tr!("local-rescan"), None, false).clicked() {
                    lib.scan(ui.ctx(), &dir, Job::Rescan);
                }
            });
            if !lib.library.folders.is_empty() {
                ui.menu_button(tr!("local-locate-folder"), |ui| {
                    for folder in lib.library.folders.clone() {
                        if ui.button(crate::local::plain(&folder).to_string_lossy()).clicked() {
                            ui.close();
                            lib.pick(ui.ctx(), || rfd::FileDialog::new().set_title(tr!("local-locate-folder")).pick_folder().map(|new| Job::LocateFolder(folder, new)));
                        }
                    }
                });
            }
        });
    });
    if lib.load_failed {
        ui.label(tr!("local-library-load-error"));
    }
    if let Some(scan) = &lib.scan {
        let count = scan.progress.visited.load(Relaxed);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tr!("local-scanning", count = count));
            if ui.button(tr!("ui-cancel")).clicked() {
                scan.progress.canceled.store(true, Relaxed);
            }
        });
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    ui.horizontal(|ui| {
        let edited = ui.add(egui::TextEdit::singleline(&mut lib.query).hint_text(tr!("local-filter"))).changed();
        let sort = lib.sort;
        egui::ComboBox::from_id_salt("local-sort").selected_text(sort.label()).show_ui(ui, |ui| {
            for s in Sort::ALL {
                ui.selectable_value(&mut lib.sort, s, s.label());
            }
        });
        if edited || lib.sort != sort { lib.order = None; }
    });
    lib.ordering();
    let order = lib.order.as_deref().unwrap_or_default();
    if order.is_empty() && lib.scan.is_none() && !lib.load_failed {
        let hint = if lib.library.songs.is_empty() { tr!("local-empty") } else { tr!("local-no-match") };
        ui.add_space(20.0);
        ui.label(egui::RichText::new(hint).color(crate::theme::text_dim()));
    }
    let mut action = None;
    widgets::visible_rows(ui, order.len(), |ui, i| {
        let id = &order[i];
        let song = &lib.library.songs[id];
        let track = &song.track;
        let mut opts = rows.opts(&app.liked, track, None, true);
        if song.missing { opts.added = Some(tr!("local-file-missing").to_owned()); }
        let row = widgets::track_row_with_menu(ui, track, &opts, &mut app.actions, |ui, actions| {
            widgets::menu_body(ui, crate::preset::active().app.menu_look.min_px);
            if widgets::menu_action(ui, Some(icon::PLAY), tr!("ui-play")) {
                action = Some(RowAction::Play(id.clone()));
            }
            widgets::song_actions(ui, track, None, false, None, actions);
            if !lib.busy() {
                if song.missing && widgets::menu_action(ui, None, tr!("local-locate")) {
                    action = Some(RowAction::Locate(id.clone()));
                }
                if widgets::menu_action(ui, None, tr!("ui-remove-library")) {
                    action = Some(RowAction::Remove(id.clone()));
                }
            }
        });
        if row.clicked() { action = Some(RowAction::Play(id.clone())); }
    });
    match action {
        Some(RowAction::Play(id)) => {
            let tracks = order.iter().map(|id| lib.library.songs[id].track.clone()).collect();
            if let Some(index) = order.iter().position(|key| *key == id) {
                app.actions.push(Action::PlayFound(tracks, index));
            }
        }
        Some(RowAction::Locate(id)) => lib.pick(ui.ctx(), move || {
            rfd::FileDialog::new().set_title(tr!("local-locate")).add_filter(tr!("local-flac-files"), &["flac"])
                .pick_file().map(|path| Job::Locate(id, path))
        }),
        Some(RowAction::Remove(id)) => {
            let mut changed = lib.library.clone();
            changed.remove(&id);
            if !lib.replace(changed, &dir) { app.toast(tr!("local-library-save-error")); }
        }
        None => {}
    }
    if open { app.pick_local(ui.ctx()); }
}
