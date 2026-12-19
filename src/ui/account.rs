//! The Google and Spotify sign-in windows, and uploading songs to the account.

#[cfg(target_os = "android")]
use crate::android::rfd;
use std::sync::atomic::Ordering;

use crate::backend::Req;

use super::App;

impl App {
    /// Open the system file picker for songs to upload; it runs on its own thread.
    pub(super) fn pick_uploads(&self, ctx: &egui::Context) {
        let (slot, ctx) = (self.picked_uploads.clone(), ctx.clone());
        std::thread::spawn(move || {
            let files = super::picking(|| rfd::FileDialog::new().set_title(crate::tr!("nav-upload-music")).add_filter("Audio", UPLOAD_EXTS).pick_files());
            if let Some(files) = files {
                *slot.lock().unwrap() = Some(files);
                ctx.request_repaint();
            }
        });
    }

    /// Open the system file picker for a playlist's new picture; it runs on its own thread,
    /// which also makes the picture a cover, for Edit playlist to show and send. Marked
    /// with the playlist it's for, so it never lands in another one's dialog.
    pub(super) fn pick_cover(&self, ctx: &egui::Context, playlist: String) {
        let (slot, ctx) = (self.picked_cover.clone(), ctx.clone());
        std::thread::spawn(move || {
            let file = super::picking(|| rfd::FileDialog::new().set_title(crate::tr!("dialog-change-picture")).add_filter("Images", &["jpg", "jpeg", "png", "webp"]).pick_file());
            if let Some(file) = file {
                *slot.lock().unwrap() = Some((playlist, std::fs::read(file).map_err(Into::into).and_then(|b| crate::art::playlist_cover(&b))));
                ctx.request_repaint();
            }
        });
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
}

/// File types YouTube Music accepts for upload.
const UPLOAD_EXTS: &[&str] = &["mp3", "m4a", "flac", "ogg", "wma"];

/// Expandable "Sign in with cookies" input shared by Google account settings and
/// Spotify transfer settings. Returns `true` when the user submits a non-empty value.
pub(super) fn cookie_paste_box(
    ui: &mut egui::Ui,
    text: &mut String,
    instructions: &str,
    hint: &str,
    url: &str,
    busy: bool,
) -> bool {
    use egui::{RichText, Sense, vec2};

    super::widgets::note(ui, instructions, crate::theme::regular(12.5), crate::theme::text_dim());
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    ui.painter().rect_filled(rect, crate::theme::corner(10.0), crate::theme::glass(0.08));
    let inner = rect.shrink2(vec2(12.0, 4.0));
    let edit = ui.put(
        inner,
        egui::TextEdit::singleline(text)
            .password(true)
            .hint_text(RichText::new(hint).color(crate::theme::text_faint()))
            .font(crate::theme::regular(13.5))
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    );
    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let can_submit = !busy && !text.trim().is_empty();
    ui.add_space(8.0);
    let mut submit = false;
    ui.horizontal(|ui| {
        if super::widgets::pill(ui, crate::tr!("settings-open-in-browser"), Some(crate::theme::icon::LINK), false).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        ui.add_space(8.0);
        if ui.add_enabled_ui(can_submit, |ui| super::widgets::pill(ui, crate::tr!("settings-sign-in"), None, true)).inner.clicked() {
            submit = true;
        }
    });
    submit || (enter && can_submit)
}

/// The Cookie header as pasted from browser DevTools, without an optional `Cookie:` prefix
/// or outer quotes. Cookies hold no spaces, and the one-line paste box turns line breaks
/// into spaces, so a header copied over several lines is put back together at each space:
/// with `; ` where a new cookie (`name=…`) starts, and as is where it broke inside one.
pub(super) fn normalize_cookie_header(raw: &str) -> String {
    let mut header = unquote(raw.trim());
    if let Some((name, rest)) = header.split_once(':')
        && name.trim().eq_ignore_ascii_case("cookie")
    {
        header = unquote(rest.trim());
    }
    let mut out = String::new();
    for part in header.split(char::is_whitespace).filter(|p| !p.is_empty()) {
        let new_cookie = part.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        });
        if new_cookie && !out.is_empty() && !out.ends_with(';') {
            out.push(';');
        }
        if out.ends_with(';') {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// `s` without a pair of outer quotes (a lone quote stays).
fn unquote(s: &str) -> &str {
    s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).map_or(s, str::trim)
}

/// Accept either a raw `sp_dc` value or a `sp_dc=...` / full `Cookie:` header snippet.
pub(super) fn normalize_spotify_sp_dc(raw: &str) -> String {
    let header = normalize_cookie_header(raw);
    if let Some(val) = header
        .split(';')
        .find_map(|part| part.trim().strip_prefix("sp_dc="))
    {
        return val.trim().to_owned();
    }
    header
}

#[cfg(test)]
mod tests {
    use super::{normalize_cookie_header, normalize_spotify_sp_dc};

    #[test]
    fn cookie_header_strips_optional_header_prefix() {
        assert_eq!(normalize_cookie_header("  SAPISID=abc; SID=xyz  "), "SAPISID=abc; SID=xyz");
        assert_eq!(normalize_cookie_header("Cookie: SAPISID=abc; SID=xyz"), "SAPISID=abc; SID=xyz");
        assert_eq!(normalize_cookie_header("cookie:  SAPISID=abc "), "SAPISID=abc");
    }

    #[test]
    fn cookie_header_pasted_over_several_lines_is_joined() {
        assert_eq!(normalize_cookie_header("SAPISID=abc\nSID=def"), "SAPISID=abc; SID=def");
        // As the one-line paste box hands it over: line breaks turned into spaces.
        assert_eq!(normalize_cookie_header("SAPISID=abc SID=def"), "SAPISID=abc; SID=def");
        assert_eq!(normalize_cookie_header("SAPISID=ab cd;  SID=def ; X=1"), "SAPISID=abcd; SID=def; X=1");
        assert_eq!(normalize_cookie_header("SAPISID=abc;\r\nSID=def;\n__Secure-1PAPISID=ghi"), "SAPISID=abc; SID=def; __Secure-1PAPISID=ghi");
        assert_eq!(normalize_cookie_header("Cookie:\n  SAPISID=abc\n\n  SID=def\n"), "SAPISID=abc; SID=def");
        // A line break inside a value or before a `;` joins as is.
        assert_eq!(normalize_cookie_header("SAPISID=ab\ncd; SID=def"), "SAPISID=abcd; SID=def");
        assert_eq!(normalize_cookie_header("SAPISID=abc\n; SID=def"), "SAPISID=abc; SID=def");
    }

    #[test]
    fn cookie_header_drops_only_a_pair_of_outer_quotes() {
        assert_eq!(normalize_cookie_header("\"SAPISID=abc; SID=def\""), "SAPISID=abc; SID=def");
        assert_eq!(normalize_cookie_header("Cookie: \"SAPISID=abc\""), "SAPISID=abc");
        assert_eq!(normalize_cookie_header("SAPISID=abc; X=\"q\""), "SAPISID=abc; X=\"q\"");
        assert_eq!(normalize_cookie_header("X=\"q"), "X=\"q");
    }

    #[test]
    fn spotify_sp_dc_accepts_raw_value_or_cookie_header() {
        assert_eq!(normalize_spotify_sp_dc("  aqc123  "), "aqc123");
        assert_eq!(normalize_spotify_sp_dc("sp_dc=aqc123"), "aqc123");
        assert_eq!(normalize_spotify_sp_dc("Cookie: sp_t=foo; sp_dc=aqc123; sp_landing=bar"), "aqc123");
    }
}
