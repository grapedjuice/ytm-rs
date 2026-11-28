//! The Google and Spotify sign-in windows, and uploading songs to the account.

use std::sync::atomic::Ordering;

use crate::backend::Req;

use super::App;

#[cfg(feature = "desktop")]
static TV_NOTICE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

impl App {
    /// Open the system file picker for songs to upload; it runs on its own thread.
    #[cfg(feature = "desktop")]
    pub(super) fn pick_uploads(&mut self, ctx: &egui::Context) {
        let (slot, ctx) = (self.picked_uploads.clone(), ctx.clone());
        std::thread::spawn(move || {
            let files = rfd::FileDialog::new().set_title(crate::tr!("nav-upload-music")).add_filter("Audio", UPLOAD_EXTS).pick_files();
            if let Some(files) = files {
                *slot.lock().unwrap() = Some(files);
                ctx.request_repaint();
            }
        });
    }

    /// Open the system file picker for a playlist's new picture; it runs on its own thread,
    /// which also makes the picture a cover, for Edit playlist to show and send. Marked
    /// with the playlist it's for, so it never lands in another one's dialog.
    #[cfg(feature = "desktop")]
    pub(super) fn pick_cover(&self, ctx: &egui::Context, playlist: String) {
        let (slot, ctx) = (self.picked_cover.clone(), ctx.clone());
        std::thread::spawn(move || {
            let file = rfd::FileDialog::new().set_title(crate::tr!("dialog-change-picture")).add_filter("Images", &["jpg", "jpeg", "png", "webp"]).pick_file();
            if let Some(file) = file {
                *slot.lock().unwrap() = Some((playlist, std::fs::read(file).map_err(Into::into).and_then(|b| crate::art::playlist_cover(&b))));
                ctx.request_repaint();
            }
        });
    }

    #[cfg(not(feature = "desktop"))]
    pub(super) fn pick_cover(&self, _ctx: &egui::Context, _playlist: String) {}

    #[cfg(not(feature = "desktop"))]
    pub(super) fn pick_uploads(&mut self, _ctx: &egui::Context) {
        self.toast(crate::tr!("status-upload-browser"));
    }

    pub(super) fn upload_files(&mut self, files: Vec<std::path::PathBuf>) {
        let (ok, skipped): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| {
            f.extension().and_then(|e| e.to_str()).is_some_and(|e| UPLOAD_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        });
        if !self.logged_in {
            self.toast(crate::tr!("status-sign-in-upload"));
        } else if ok.is_empty() {
            if !skipped.is_empty() {
                self.toast(crate::tr!("status-upload-formats"));
            }
        } else {
            self.toast(crate::tr!("status-uploading", count = ok.len()));
            self.backend.request(Req::Upload(ok));
        }
    }

    pub(super) fn start_spotify_sign_in(&self, ctx: &egui::Context) {
        let xfer = self.transfer.clone();
        if xfer.signing_in.swap(true, Ordering::Relaxed) {
            return;
        }
        let (backend, ctx) = (self.backend.clone(), ctx.clone());
        crate::login::spawn(crate::login::Site::Spotify, xfer.spotify_profile(), move |outcome| {
            match outcome {
                crate::login::Outcome::Cookie(c) => xfer.set_cookie(Some(c), &backend),
                crate::login::Outcome::Cancelled => {}
                crate::login::Outcome::Failed(e) => backend.report_error(crate::tr!("login-spotify-failed", error = e.as_str())),
            }
            xfer.signing_in.store(false, Ordering::Relaxed);
            ctx.request_repaint();
        });
    }

    pub(super) fn start_sign_in(&self, ctx: &egui::Context) {
        if self.signing_in.swap(true, Ordering::Relaxed) {
            return;
        }
        let (backend, busy, ctx) = (self.backend.clone(), self.signing_in.clone(), ctx.clone());
        crate::login::spawn(crate::login::Site::Google, self.backend.login_profile(), move |outcome| {
            match outcome {
                crate::login::Outcome::Cookie(c) => backend.request(Req::SetCookie(c)),
                crate::login::Outcome::Cancelled => {}
                crate::login::Outcome::Failed(e) => backend.report_error(crate::tr!("login-failed", error = e.as_str())),
            }
            busy.store(false, Ordering::Relaxed);
            ctx.request_repaint();
        });
    }

    #[cfg(feature = "desktop")]
    pub(super) fn start_tv_sign_in(&self, ctx: &egui::Context, site: crate::login::Site, addr: String) {
        if self.tv_signing_in.swap(true, Ordering::Relaxed) {
            return;
        }
        let (backend, busy, ctx) = (self.backend.clone(), self.tv_signing_in.clone(), ctx.clone());
        let data_dir = backend.data_dir().to_path_buf();
        crate::login::spawn_for_tv(site, addr, data_dir, move |res| {
            match res {
                Ok(true) => *TV_NOTICE.lock().unwrap() = Some(crate::tr!("status-tv-signed-in").to_owned()),
                Ok(false) => {}
                Err(e) => backend.report_error(crate::tr!("status-tv-sign-in-failed", error = e)),
            }
            busy.store(false, Ordering::Relaxed);
            ctx.request_repaint();
        });
    }

    pub(super) fn poll_tv_notice(&mut self) {
        #[cfg(feature = "desktop")]
        if let Some(msg) = TV_NOTICE.lock().unwrap().take() {
            self.toast(msg);
        }
    }
}

/// File types YouTube Music accepts for upload.
const UPLOAD_EXTS: &[&str] = &["mp3", "m4a", "flac", "ogg", "wma"];
