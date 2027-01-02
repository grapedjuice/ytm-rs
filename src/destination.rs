//! Where the music plays, "Play on": one of this computer's sound cards, or speakers on the
//! network. Those come in kinds (`Kind`), each its own way of playing (Sonos is to come). A
//! device found several ways (a Sonos speaker answers AirPlay too) is one `Receiver` with
//! several `ways`, known by its MAC address, or where it is if it doesn't give that.
//!
//! A network destination is a group of speakers played on together, one kind of them
//! only: their own system keeps them in step, which nothing could across systems. For now
//! a group is always one speaker.

use std::net::IpAddr;
use std::time::Duration;

use crate::{airplay, chromecast, dlna};

/// A system network speakers play by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    AirPlay,
    Chromecast,
    Dlna,
}

impl Kind {
    /// Most wanted first: a speaker found several ways plays the first of them it has.
    pub const ALL: [Self; 3] = [Self::AirPlay, Self::Chromecast, Self::Dlna];

    fn key(self) -> &'static str {
        match self {
            Self::AirPlay => "airplay",
            Self::Chromecast => "chromecast",
            Self::Dlna => "dlna",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Its name, which isn't translated.
    pub fn label(self) -> &'static str {
        match self {
            Self::AirPlay => "AirPlay",
            Self::Chromecast => "Chromecast",
            Self::Dlna => "DLNA",
        }
    }

    pub fn icon(self) -> char {
        match self {
            Self::AirPlay => crate::theme::icon::AIRPLAY,
            Self::Chromecast | Self::Dlna => crate::theme::icon::CAST,
        }
    }

    /// The rate a speaker of this kind takes the music at.
    pub fn rate(self) -> rodio::SampleRate {
        std::num::NonZero::new(match self {
            Self::AirPlay => airplay::RATE,
            Self::Chromecast => chromecast::RATE,
            Self::Dlna => dlna::RATE,
        })
        .unwrap()
    }

    /// How long after it's sent a speaker of this kind plays the music.
    pub fn latency(self) -> Duration {
        match self {
            Self::AirPlay => airplay::LATENCY,
            Self::Chromecast => chromecast::LATENCY,
            Self::Dlna => dlna::LATENCY,
        }
    }
}

/// Where the music plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// A sound card, by cpal's id; `None`, Windows' default (whichever that is now).
    Local(Option<String>),
    /// Speakers on the network (`Receiver::id`s), played on together the `kind` way.
    Remote { kind: Kind, members: Vec<String> },
}

impl Default for Destination {
    fn default() -> Self {
        Self::Local(None)
    }
}

impl Destination {
    /// From what `key` saved, and an AirPlay speaker's `airplay::PREFIX` and mDNS name,
    /// as saved before "Play on".
    pub fn parse(saved: &str) -> Self {
        if saved.is_empty() {
            return Self::default();
        }
        if let Some((kind, members)) = saved.strip_prefix("remote:").and_then(|r| r.split_once(':'))
            && let Some(kind) = Kind::from_key(kind)
        {
            let members: Vec<String> = members.split(',').filter(|m| !m.is_empty()).map(str::to_owned).collect();
            return if members.is_empty() { Self::default() } else { Self::Remote { kind, members } };
        }
        if let Some(name) = saved.strip_prefix(airplay::PREFIX) {
            return Self::Remote { kind: Kind::AirPlay, members: vec![airplay::device_id(name)] };
        }
        // A kind this version doesn't know, saved by a newer one: not a sound card.
        if saved.starts_with("remote:") {
            return Self::default();
        }
        Self::Local(Some(saved.to_owned()))
    }

    /// What to save, for `parse`. A sound card saves as it always has: nothing for Windows'
    /// default, and cpal's id (never "remote:" or "airplay:" anything) for one picked.
    pub fn key(&self) -> String {
        match self {
            Self::Local(None) => String::new(),
            Self::Local(Some(id)) => id.clone(),
            Self::Remote { kind, members } => format!("remote:{}:{}", kind.key(), members.join(",")),
        }
    }

    pub fn kind(&self) -> Option<Kind> {
        match self {
            Self::Local(_) => None,
            Self::Remote { kind, .. } => Some(*kind),
        }
    }

    pub fn is_remote(&self) -> bool {
        self.kind().is_some()
    }

    /// Whether `id` (a sound card's, or one of a `Receiver`'s) is in it.
    pub fn has(&self, id: &str) -> bool {
        match self {
            Self::Local(card) => card.as_deref() == Some(id),
            Self::Remote { members, .. } => members.iter().any(|m| m == id),
        }
    }

    /// Plays on this one network speaker alone, the best way it has.
    pub fn speaker(r: &Receiver) -> Self {
        Self::Remote { kind: r.best(), members: vec![r.id.clone()] }
    }
}

/// One way of playing on a network speaker.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    AirPlay(airplay::Speaker),
    Chromecast(chromecast::Speaker),
    Dlna(dlna::Speaker),
}

impl Way {
    pub fn kind(&self) -> Kind {
        match self {
            Self::AirPlay(_) => Kind::AirPlay,
            Self::Chromecast(_) => Kind::Chromecast,
            Self::Dlna(_) => Kind::Dlna,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::AirPlay(s) => &s.id,
            Self::Chromecast(s) => &s.id,
            Self::Dlna(s) => &s.id,
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::AirPlay(s) => &s.name,
            Self::Chromecast(s) => &s.name,
            Self::Dlna(s) => &s.name,
        }
    }

    fn ip(&self) -> IpAddr {
        match self {
            Self::AirPlay(s) => s.ip(),
            Self::Chromecast(s) => s.ip(),
            Self::Dlna(s) => s.ip(),
        }
    }
}

/// A speaker on the network.
#[derive(Clone, Debug, PartialEq)]
pub struct Receiver {
    /// Its MAC address (`airplay::device_id`), the same whichever way it's found.
    pub id: String,
    pub name: String,
    /// How it can be played on: at least one way, in `Kind::ALL`'s order.
    pub ways: Vec<Way>,
}

impl Receiver {
    fn way(&self, kind: Kind) -> Option<&Way> {
        self.ways.iter().find(|w| w.kind() == kind)
    }

    /// The way it plays best, alone.
    pub fn best(&self) -> Kind {
        self.ways.first().map_or(Kind::AirPlay, Way::kind)
    }

    /// Its id, and what else it goes by: it may have been picked while it was only found
    /// another way.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.id.as_str()).chain(self.ways.iter().map(Way::id))
    }
}

/// The kind to play `members` together by: the most wanted one they all have.
pub fn shared_kind(members: &[Receiver]) -> Option<Kind> {
    Kind::ALL.into_iter().find(|&k| all_have(members, k))
}

/// Whether `members` (at least one) can all be played the `kind` way.
pub fn all_have(members: &[Receiver], kind: Kind) -> bool {
    !members.is_empty() && members.iter().all(|r| r.way(kind).is_some())
}

/// Settings › Find speakers on your network. Off, nothing listens on the network, so the
/// firewall never asks; the speakers found are forgotten.
pub fn set_allowed(on: bool) {
    airplay::set_allowed(on);
    chromecast::set_allowed(on);
    dlna::set_allowed(on);
}

/// Starts looking for speakers, if that's allowed: they come and go in `receivers()`.
pub fn discover() {
    airplay::discover();
    chromecast::discover();
    dlna::discover();
}

/// Stops looking for speakers, forgetting the ones found, until `discover` again: for
/// when nothing needs them (the music plays here and the "Play on" menu is closed).
pub fn stop_looking() {
    airplay::stop();
    chromecast::stop();
    dlna::stop();
}

/// The app quits, and the speakers playing stop. AirPlay ones do by themselves, with nothing
/// sent to them any more.
pub fn quit() {
    dlna::quit();
}

/// The speakers on the network, by name: each device once, however many ways it's found.
pub fn receivers() -> Vec<Receiver> {
    let airplay = airplay::speakers().into_iter().map(Way::AirPlay);
    let chromecast = chromecast::speakers().into_iter().map(Way::Chromecast);
    listed(airplay.chain(chromecast).chain(dlna::speakers().into_iter().map(Way::Dlna)))
}

/// `ways` by the device they play on.
fn listed(ways: impl IntoIterator<Item = Way>) -> Vec<Receiver> {
    let mut all: Vec<Receiver> = Vec::new();
    for way in ways {
        // A DLNA speaker's id isn't a MAC address, so it's told by where it is: the one at a
        // device found another way is that device.
        let there = |r: &Receiver| way.kind() == Kind::Dlna && r.way(Kind::Dlna).is_none() && r.ways.iter().any(|w| w.ip() == way.ip());
        match all.iter_mut().find(|r| r.id == way.id() || there(r)) {
            Some(r) => r.ways.push(way),
            None => all.push(Receiver { id: way.id().to_owned(), name: way.name().to_owned(), ways: vec![way] }),
        }
    }
    for r in &mut all {
        r.ways.sort_by_key(|w| Kind::ALL.iter().position(|&k| k == w.kind()));
    }
    all.sort_by_key(|r| r.name.to_lowercase());
    all
}

/// The speakers of `members` that are on the network, if all are.
pub fn find_all(members: &[String]) -> Option<Vec<Receiver>> {
    let all = receivers();
    members.iter().map(|m| all.iter().find(|r| r.ids().any(|id| id == m)).cloned()).collect()
}

/// A network destination connected to, ready to play.
pub enum Session {
    AirPlay(Box<airplay::Session>),
    Chromecast(Box<chromecast::Session>),
    Dlna(Box<dlna::Session>),
}

impl Session {
    /// Connects to `members` the `kind` way, which takes a while (seconds, for an AirPlay 2
    /// speaker's clock): not on the audio thread.
    pub fn connect(kind: Kind, members: &[Receiver]) -> anyhow::Result<Self> {
        match kind {
            // One speaker: grouping AirPlay speakers isn't offered yet.
            Kind::AirPlay => {
                let Some(Way::AirPlay(speaker)) = members.iter().find_map(|r| r.way(kind)) else { anyhow::bail!("no AirPlay speaker") };
                airplay::Session::connect(speaker).map(Box::new).map(Self::AirPlay)
            }
            // A group or stereo pair made in Google Home is one speaker here.
            Kind::Chromecast => {
                let Some(Way::Chromecast(speaker)) = members.iter().find_map(|r| r.way(kind)) else { anyhow::bail!("no Chromecast speaker") };
                chromecast::Session::connect(speaker).map(Box::new).map(Self::Chromecast)
            }
            Kind::Dlna => {
                let Some(Way::Dlna(speaker)) = members.iter().find_map(|r| r.way(kind)) else { anyhow::bail!("no DLNA speaker") };
                dlna::Session::connect(speaker).map(Box::new).map(Self::Dlna)
            }
        }
    }

    /// The speaker's own volume when connected to, 0 to 1, if it said.
    pub fn volume(&self) -> Option<f32> {
        match self {
            Self::AirPlay(s) => s.volume(),
            Self::Chromecast(s) => s.volume(),
            Self::Dlna(s) => s.volume(),
        }
    }

    /// Plays `source` until the returned `Stream` is dropped; `lost` is called once if
    /// the speaker goes away.
    pub fn play<S>(self, source: S, has_track: bool, lost: impl Fn() + Send + 'static) -> anyhow::Result<Stream>
    where
        S: rodio::Source + Send + 'static,
    {
        match self {
            Self::AirPlay(s) => s.play(source, lost).map(Stream::AirPlay),
            Self::Chromecast(s) => s.play(source, has_track, lost).map(Stream::Chromecast),
            Self::Dlna(s) => s.play(source, has_track, lost).map(Stream::Dlna),
        }
    }
}

/// Why connecting to or playing on a network speaker failed, for people.
pub fn describe(kind: Kind, e: &anyhow::Error) -> String {
    match kind {
        Kind::AirPlay => airplay::describe(e),
        Kind::Chromecast => chromecast::describe(e),
        Kind::Dlna => dlna::describe(e),
    }
}

/// Speakers playing. Dropping it stops the music there and lets them go.
pub enum Stream {
    AirPlay(airplay::Stream),
    Chromecast(chromecast::Stream),
    Dlna(dlna::Stream),
}

impl Stream {
    /// Drops what the speakers have buffered, so what's next is heard now.
    pub fn flush(&self) {
        match self {
            Self::AirPlay(s) => s.flush(),
            Self::Chromecast(s) => s.flush(),
            Self::Dlna(s) => s.flush(),
        }
    }

    /// Whether they come for the music themselves, a stream at a time: a flush is a new one,
    /// and nothing takes the mixer's samples till they fetch it.
    pub fn fetches(&self) -> bool {
        !matches!(self, Self::AirPlay(_))
    }

    /// On ones that `fetches`, cuts off the song they play, for silence till `track_ready`.
    pub fn wait_for_track(&self) {
        match self {
            Self::AirPlay(_) => {}
            Self::Chromecast(s) => s.wait_for_track(),
            Self::Dlna(s) => s.wait_for_track(),
        }
    }

    /// The next song is in the mixer.
    pub fn track_ready(&self) {
        match self {
            Self::AirPlay(_) => {}
            Self::Chromecast(s) => s.track_ready(),
            Self::Dlna(s) => s.track_ready(),
        }
    }

    /// Whether they pause themselves, keeping what they have (AirPlay 2, and DLNA speakers
    /// that can): playing again picks up where they stopped, with no flush.
    pub fn pauses(&self) -> bool {
        match self {
            Self::AirPlay(s) => s.pauses(),
            // A flush starts it over, as quick as a pause of its own would be.
            Self::Chromecast(_) => false,
            Self::Dlna(s) => s.pauses(),
        }
    }

    pub fn pause(&self) {
        match self {
            Self::AirPlay(s) => s.pause(),
            Self::Chromecast(_) => {}
            Self::Dlna(s) => s.pause(),
        }
    }

    pub fn resume(&self) {
        match self {
            Self::AirPlay(s) => s.resume(),
            Self::Chromecast(_) => {}
            Self::Dlna(s) => s.resume(),
        }
    }

    /// Sets the speakers' own volume, 0 to 1.
    pub fn set_volume(&self, v: f32) {
        match self {
            Self::AirPlay(s) => s.set_volume(v),
            Self::Chromecast(s) => s.set_volume(v),
            Self::Dlna(s) => s.set_volume(v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_saved_before_play_on_still_reads() {
        assert_eq!(Destination::parse(""), Destination::Local(None));
        let card = "{0.0.0.00000000}.{5f3c3a1e-1f1e-4b8f-9d4e-1a2b3c4d5e6f}";
        assert_eq!(Destination::parse(card), Destination::Local(Some(card.into())));
        assert_eq!(
            Destination::parse("airplay:5CAAFD0A1B2C@Living Room._raop._tcp.local."),
            Destination::Remote { kind: Kind::AirPlay, members: vec!["5caafd0a1b2c".into()] }
        );
    }

    #[test]
    fn a_destination_saves_and_reads_back() {
        let all = [
            Destination::Local(None),
            Destination::Local(Some("wasapi:{abc}".into())),
            Destination::Remote { kind: Kind::AirPlay, members: vec!["5caafd0a1b2c".into()] },
            Destination::Remote { kind: Kind::AirPlay, members: vec!["5caafd0a1b2c".into(), "a1b2c3d4e5f6".into()] },
        ];
        for d in all {
            assert_eq!(Destination::parse(&d.key()), d, "{:?}", d.key());
        }
        // A sound card saves as it always did, so nothing changes for anyone on one.
        assert_eq!(Destination::Local(None).key(), "");
        assert_eq!(Destination::Local(Some("wasapi:{abc}".into())).key(), "wasapi:{abc}");
        // Something unreadable plays on the default.
        assert_eq!(Destination::parse("remote:airplay:"), Destination::Local(None));
        // A kind from a newer version isn't taken for a sound card.
        assert_eq!(Destination::parse("remote:sonos:rincon_5caafd0a1b2c"), Destination::Local(None));
        for kind in Kind::ALL {
            let picked = Destination::Remote { kind, members: vec!["0123456789abcdef0123456789abcdef".into()] };
            assert_eq!(Destination::parse(&picked.key()), picked);
        }
    }

    #[test]
    fn a_device_found_several_ways_is_listed_once() {
        let airplay = Way::AirPlay(airplay::Speaker::fake("5caafd0a1b2c", "Kitchen", [10, 0, 0, 5]));
        let dlna = |id: &str, name: &str, ip| Way::Dlna(dlna::Speaker::fake(id, name, ip));
        let found = listed([
            airplay.clone(),
            Way::Chromecast(chromecast::Speaker::fake("c1", "Den", [10, 0, 0, 6])),
            // A DLNA speaker's id says nothing of the others': it's the one at the same address.
            dlna("d1", "Kitchen (DLNA)", [10, 0, 0, 5]),
            dlna("d2", "bedroom", [10, 0, 0, 7]),
        ]);
        let names: Vec<_> = found.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["bedroom", "Den", "Kitchen"]);
        let kitchen = &found[2];
        assert_eq!(kitchen.ways, [airplay, dlna("d1", "Kitchen (DLNA)", [10, 0, 0, 5])]);
        assert_eq!((kitchen.id.as_str(), kitchen.best()), ("5caafd0a1b2c", Kind::AirPlay));
        // Picked as a DLNA speaker, before the other way it plays was found, it's still that.
        assert!(kitchen.ids().any(|id| id == "d1"));
        assert_eq!((found[0].id.as_str(), found[0].best()), ("d2", Kind::Dlna));
        // Several on one computer are several.
        assert_eq!(listed([dlna("d3", "One", [10, 0, 0, 8]), dlna("d4", "Two", [10, 0, 0, 8])]).len(), 2);
    }
}
