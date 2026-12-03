//! The Android build: a cdylib whose `android_main` NativeActivity starts.
//!
//! Desktop builds keep using `main.rs` untouched (this file is empty there), so merging
//! upstream stays simple. The module list mirrors `main.rs`; modules that only make
//! sense on a desktop are swapped for the Android versions in `src/android/`.
//!
//! Based on the Android port architecture from gabialonso/ytm-rs-android, updated for
//! grapedjuice/ytm-rs v0.4.1+.
#![cfg(target_os = "android")]
// Desktop-only helpers in the shared modules go unused here.
#![allow(dead_code, unused_imports)]

/// Android's allocator (scudo) is hardened and slow at the many small allocations each
/// egui frame makes: with the synced lyrics on screen, a third of the UI thread went to
/// it, mostly to its locks.
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

// First: its tr! is used everywhere after.
#[macro_use]
mod i18n;

mod android;

mod art;
mod audio;
mod backend;
mod bidi;
mod cache;
mod canvas;
mod destination;
mod hls;
mod images;
mod innertube;
mod jsc;
mod link;
mod listenbrainz;
mod locale;
mod lyrics;
mod m4a;
mod model;
mod opus;
mod preset;
mod recognize;
mod remote;
mod scrobble_store;
mod stream;
mod theme;
mod ui;
mod vault;
mod webmusic;
mod ytm;
mod ytmapi;

// Kept as is: they build on Android and their desktop-only parts are already behind
// `cfg` or only run when a setting asks for them.
mod appicon;
mod autostart;
mod awake;
mod backdrop;
mod deeplink;
mod discord;
mod downloads;
mod fullscreen;
mod jam;
mod lastfm;
mod notify;
mod proxy;
mod renderer;
mod rtss;
mod shader;
mod sponsorblock;
mod transfer;
mod translate;
mod update;
mod ytdlp;

// Replaced on Android.
#[path = "android/airplay.rs"]
mod airplay;
#[path = "android/chromecast.rs"]
mod chromecast;
#[path = "android/login.rs"]
mod login;
#[path = "android/media.rs"]
mod media;
#[path = "android/node.rs"]
mod node;
#[path = "android/tray.rs"]
mod tray;
#[path = "android/turnstile.rs"]
mod turnstile;
#[path = "android/video.rs"]
mod video;

/// Window size on first launch, and the smallest it may be (points). A phone has a
/// fixed window; these only feed the desktop code paths that still read them.
pub const DEFAULT_SIZE: [f32; 2] = [400.0, 800.0];
pub const MIN_SIZE: [f32; 2] = [320.0, 480.0];

pub fn wayland_session() -> bool {
    false
}

pub fn wayland_window() -> bool {
    false
}

/// Milliseconds since 1970, by the system clock (0 should it be set before then).
pub fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Seconds since 1970, by the system clock.
pub fn unix_secs() -> u64 {
    unix_ms() / 1000
}

pub fn data_dir() -> std::path::PathBuf {
    android::data_dir()
}

pub use android::android_main;
