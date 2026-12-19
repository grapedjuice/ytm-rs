//! AppKit calls back on interaction, including launches before egui has a window.
use std::ffi::{CStr, CString, c_char};
use std::sync::{Mutex, OnceLock};

use crate::{backend::Backend, model::Track};

static CONTEXT: OnceLock<egui::Context> = OnceLock::new();
pub enum Command {
    Listen { cold_launch: bool },
    OpenSong(String),
}

static COMMANDS: Mutex<Vec<Command>> = Mutex::new(Vec::new());

unsafe extern "C" {
    fn recognition_install(callback: extern "C" fn(*const c_char));
    fn recognition_menu(path: *const c_char, title: *const c_char, empty: *const c_char, history: *const c_char);
    fn recognition_set_menu_visible(visible: bool);
    fn recognition_remember(id: *const c_char, title: *const c_char, artist: *const c_char);
    fn recognition_notify(id: *const c_char, title: *const c_char, artist: *const c_char, art: *const u8, len: usize);
}

fn string(value: &str) -> CString {
    CString::new(value.replace('\0', "")).unwrap()
}

extern "C" fn command(id: *const c_char) {
    // The bridge passes either NULL (start recognition) or a borrowed UTF-8 track ID.
    let command = if id.is_null() {
        Command::Listen { cold_launch: CONTEXT.get().is_none() }
    } else {
        Command::OpenSong(unsafe { CStr::from_ptr(id) }.to_string_lossy().into_owned())
    };
    COMMANDS.lock().unwrap().push(command);
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

pub fn install() {
    unsafe { recognition_install(command) };
}

pub fn set_context(ctx: egui::Context) {
    let _ = CONTEXT.set(ctx);
}

pub fn menu(dir: &std::path::Path) {
    let path = string(&dir.join("recognized-songs.json").to_string_lossy());
    unsafe {
        recognition_menu(path.as_ptr(), string(tr!("recognize-song")).as_ptr(), string(tr!("recognize-history-empty")).as_ptr(), string(tr!("recognize-history")).as_ptr());
    }
}

pub fn set_menu_visible(visible: bool) {
    unsafe { recognition_set_menu_visible(visible) };
}

pub fn take() -> Vec<Command> {
    std::mem::take(&mut *COMMANDS.lock().unwrap())
}

pub fn matched(backend: &Backend, track: &Track, notify: bool) {
    let (id, title, artist) = (string(&track.id), string(&track.title), string(&track.artist_line()));
    unsafe { recognition_remember(id.as_ptr(), title.as_ptr(), artist.as_ptr()) };
    if notify {
        let url = crate::backend::art_url(track);
        let http = backend.http();
        backend.spawn(async move {
            let art = async {
                let response = http.get(url?).timeout(std::time::Duration::from_secs(5)).send().await.ok()?.error_for_status().ok()?;
                response.bytes().await.ok()
            }.await.unwrap_or_default();
            unsafe { recognition_notify(id.as_ptr(), title.as_ptr(), artist.as_ptr(), art.as_ptr(), art.len()) };
        });
    }
}
