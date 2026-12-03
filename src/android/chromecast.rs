//! Android: no Chromecast casting (avoids native-tls / OpenSSL cross-build).

use std::time::Duration;

pub const RATE: u32 = 44_100;
pub const LATENCY: Duration = Duration::from_millis(8_400);

#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub name: String,
}

pub fn set_allowed(_on: bool) {}

pub fn discover() {}

pub fn speakers() -> Vec<Speaker> {
    Vec::new()
}

pub fn describe(e: &anyhow::Error) -> String {
    format!("{e:#}")
}

pub struct Session;

impl Session {
    pub fn connect(_speaker: &Speaker) -> anyhow::Result<Self> {
        anyhow::bail!("Chromecast is not available on Android")
    }

    pub fn volume(&self) -> Option<f32> {
        None
    }

    pub fn play<S>(self, _source: S, _has_track: bool, _lost: impl Fn() + Send + 'static) -> anyhow::Result<Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        anyhow::bail!("Chromecast is not available on Android")
    }
}

pub struct Stream;

impl Stream {
    pub fn flush(&self) {}

    pub fn wait_for_track(&self) {}

    pub fn track_ready(&self) {}

    pub fn set_volume(&self, _v: f32) {}
}
