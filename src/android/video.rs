//! Android: no music videos or animated covers (CPU H.264 decoding costs too much
//! battery). A player fails at once, so the cover art stays. Keeps the small MP4 box
//! parsing helpers shared with `m4a.rs`.

use std::sync::Arc;

use crate::audio::AudioStatus;
use crate::innertube::VideoStream;

pub(crate) fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

pub(crate) fn be64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The complete boxes in `b`: type, contents.
pub(crate) fn boxes(b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let size = be32(b, at)? as usize;
        let body = b.get(at + 8..at + size).filter(|_| size >= 8)?;
        let kind = &b[at + 4..at + 8];
        at += size;
        Some((kind, body))
    })
}

/// The first box along `path`.
pub(crate) fn find<'a>(b: &'a [u8], path: &[&str]) -> Option<&'a [u8]> {
    let (head, rest) = path.split_first()?;
    let body = boxes(b).find(|(kind, _)| *kind == head.as_bytes())?.1;
    if rest.is_empty() { Some(body) } else { find(body, rest) }
}

pub struct Frame {
    pub pts: f64,
    pub image: egui::ColorImage,
}

pub const GLOW_SIZE: [usize; 2] = [32, 18];

pub fn glow_colors(_frame: &egui::ColorImage) -> Vec<[f32; 3]> {
    vec![[0.0; 3]; GLOW_SIZE[0] * GLOW_SIZE[1]]
}

pub fn content_uv(_frame: &egui::ColorImage) -> Option<egui::Rect> {
    None
}

pub struct Player;

impl Player {
    pub fn start(_stream: VideoStream, _http: reqwest::Client, _status: Arc<AudioStatus>) -> Self {
        Self
    }

    pub fn height(&self) -> u32 {
        0
    }

    pub fn take_due(&self) -> Option<Frame> {
        None
    }

    pub fn failed(&self) -> bool {
        true
    }
}

pub struct Loop;

impl Loop {
    pub fn start(_url: String, _http: reqwest::Client, _side: u32) -> Self {
        Self
    }

    pub fn take_due(&mut self, _now: f64, _playing: bool) -> Option<Frame> {
        None
    }

    pub fn failed(&self) -> bool {
        true
    }
}
