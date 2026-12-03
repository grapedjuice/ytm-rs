//! Android: no AirPlay casting (the phone routes audio itself).

use std::time::Duration;

pub const PREFIX: &str = "airplay:";
pub const RATE: u32 = 44_100;
pub const LATENCY: Duration = Duration::from_secs(2);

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

pub fn device_id(fullname: &str) -> String {
    fullname.split('@').next().unwrap_or(fullname).to_ascii_lowercase()
}

pub fn describe(e: &anyhow::Error) -> String {
    format!("{e:#}")
}

pub struct Session;

impl Session {
    pub fn connect(_speaker: &Speaker) -> anyhow::Result<Self> {
        anyhow::bail!("AirPlay is not available on Android")
    }

    pub fn volume(&self) -> Option<f32> {
        None
    }

    pub fn play<S>(self, _source: S, _lost: impl Fn() + Send + 'static) -> anyhow::Result<Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        anyhow::bail!("AirPlay is not available on Android")
    }
}

pub struct Stream;

impl Stream {
    pub fn flush(&self) {}

    pub fn pauses(&self) -> bool {
        false
    }

    pub fn pause(&self) {}

    pub fn resume(&self) {}

    pub fn set_volume(&self, _v: f32) {}
}
