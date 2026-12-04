use std::path::PathBuf;

use super::super::{App, LibTab, Page};

#[derive(Debug, PartialEq, Eq)]
enum Route {
    Upload(Vec<PathBuf>),
    Library { files: Vec<PathBuf>, folders: Vec<PathBuf> },
}

fn route(local: bool, paths: Vec<PathBuf>) -> Route {
    if !local {
        return Route::Upload(paths);
    }
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for path in paths {
        if path.is_dir() {
            folders.push(path);
        } else if crate::local::is_flac(&path) {
            files.push(path);
        }
    }
    Route::Library { files, folders }
}

impl App {
    pub(in crate::ui) fn dev_local_drop(&mut self, paths: &str) {
        self.route_drop(true, paths.split('|').map(PathBuf::from).collect());
    }

    pub(in crate::ui) fn dropped_files(&mut self, ctx: &egui::Context) {
        let local = self.page == Page::Library(LibTab::Local) && !self.np_open && !self.settings_open;
        let (hovered, paths) = ctx.input(|i| {
            let paths = i.raw.dropped_files.iter().map(|file| file.path().to_owned())
                .filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>();
            (!i.raw.hovered_files.is_empty(), paths)
        });
        if hovered {
            let title = if local { crate::tr!("local-drop-overlay") } else { crate::tr!("local-upload-overlay") };
            egui::Area::new(egui::Id::unique("file-drop-hint"))
                .order(egui::Order::Foreground)
                .interactable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).inner_margin(20).show(ui, |ui| { ui.strong(title); });
                });
        }
        if !paths.is_empty() {
            self.route_drop(local, paths);
        }
    }

    fn route_drop(&mut self, local: bool, paths: Vec<PathBuf>) {
        match route(local, paths) {
            Route::Upload(files) => self.upload_files(files),
            Route::Library { files, folders } => {
                if !self.local.library.import_drop(files, folders) {
                    self.toast(crate::tr!("local-library-load-error"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_only_imports_flac_and_folders_on_the_local_page() {
        let flac = PathBuf::from("first.FLAC");
        let another = PathBuf::from("second.flac");
        let mp3 = PathBuf::from("other.mp3");
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/testdata");
        let batch = vec![flac.clone(), folder.clone(), mp3, another.clone()];
        assert_eq!(route(false, batch.clone()), Route::Upload(batch.clone()));
        assert_eq!(route(true, batch), Route::Library { files: vec![flac, another], folders: vec![folder] });
    }
}
