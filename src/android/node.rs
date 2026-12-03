//! Android: no bundled Node.js downloader (yt-dlp is desktop-only).

use std::path::{Path, PathBuf};

pub fn installed(_http: &reqwest::Client, _data_dir: &Path) -> Option<PathBuf> {
    None
}

pub fn fetch_later(_http: &reqwest::Client, _data_dir: &Path) {}
