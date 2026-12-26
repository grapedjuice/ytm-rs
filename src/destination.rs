//! Where the music plays, "Play on": one of this computer's sound cards, or speakers on the
//! network. Those come in kinds (`Kind`), each its own way of playing: AirPlay, Chromecast
//! and Sonos. A device found several ways (a Sonos speaker answers AirPlay too) is one
//! `Receiver` with several `ways`, known by its MAC address.
//!
//! A network destination is a group of speakers played on together, one kind of them
//! only: their own system keeps them in step, which nothing could across systems. For now
//! a group is always one speaker.

use std::time::Duration;

use crate::{airplay, chromecast, pull, sonos};

/// A system network speakers play by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    AirPlay,
    Chromecast,
    Sonos,
}

impl Kind {
    /// Most wanted first: a speaker found several ways plays the first of them it has. A
    /// Sonos speaker with AirPlay plays that, which starts and stops sooner.
    pub const ALL: [Self; 3] = [Self::AirPlay, Self::Chromecast, Self::Sonos];

    fn key(self) -> &'static str {
        match self {
            Self::AirPlay => "airplay",
            Self::Chromecast => "chromecast",
            Self::Sonos => "sonos",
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
            Self::Sonos => "Sonos",
        }
    }

    pub fn icon(self) -> char {
        match self {
            Self::AirPlay => crate::theme::icon::AIRPLAY,
            Self::Chromecast => crate::theme::icon::CAST,
            Self::Sonos => crate::theme::icon::SPEAKER,
        }
    }

    /// How long after it's sent a speaker of this kind plays the music.
    pub fn latency(self) -> Duration {
        match self {
            Self::AirPlay => airplay::LATENCY,
            Self::Chromecast | Self::Sonos => pull::LATENCY,
        }
    }

    /// Whether its speakers fetch the stream (see `pull`), a burst ahead of what they play.
    pub fn pulls(self) -> bool {
        matches!(self, Self::Chromecast | Self::Sonos)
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

    /// Whether `id` (a sound card's, or a `Receiver`'s) is in it.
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

    /// With `r` added to the speakers playing, or taken out of them, as Shift-clicking it
    /// in "Play on" does: only speakers that play together (Sonos ones) group, and the one
    /// left alone plays its best way. A Sonos speaker picked that's off the network for a
    /// while stays picked. `None` when that can't be: `r` doesn't group with what's picked
    /// (a click picks it alone then), or it's the last one picked.
    pub fn toggled(&self, r: &Receiver, found: &[Receiver]) -> Option<Self> {
        let Self::Remote { kind, members } = self else { return None };
        let mut members = members.clone();
        match members.iter().position(|m| *m == r.id) {
            Some(i) => {
                members.remove(i);
            }
            None => members.push(r.id.clone()),
        }
        let known: Vec<&Receiver> = members.iter().filter_map(|m| found.iter().find(|f| &f.id == m)).collect();
        // Only a Sonos pick is known to group with one that's away.
        if members.is_empty() || (known.len() < members.len() && *kind != Kind::Sonos) {
            return None;
        }
        match (members.len(), known.as_slice()) {
            (1, [one]) => Some(Self::speaker(one)),
            (1, _) => Some(Self::Remote { kind: *kind, members }),
            _ => known.iter().all(|k| k.way(Kind::Sonos).is_some()).then_some(Self::Remote { kind: Kind::Sonos, members }),
        }
    }
}

/// One way of playing on a network speaker.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    AirPlay(airplay::Speaker),
    Chromecast(chromecast::Speaker),
    Sonos(sonos::Speaker),
}

impl Way {
    pub fn kind(&self) -> Kind {
        match self {
            Self::AirPlay(_) => Kind::AirPlay,
            Self::Chromecast(_) => Kind::Chromecast,
            Self::Sonos(_) => Kind::Sonos,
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
    sonos::set_allowed(on);
}

/// Starts looking for speakers, if that's allowed: they come and go in `receivers()`.
pub fn discover() {
    airplay::discover();
    chromecast::discover();
    sonos::discover();
}

/// Stops looking for speakers, forgetting the ones found, until `discover` again: for
/// when nothing needs them (the music plays here and the "Play on" menu is closed).
pub fn stop_looking() {
    airplay::stop();
    chromecast::stop();
    sonos::stop();
}

/// The speakers on the network, by name: each device once, however many ways it's found.
pub fn receivers() -> Vec<Receiver> {
    let mut all: Vec<Receiver> = Vec::new();
    let found = airplay::speakers()
        .into_iter()
        .map(|s| (s.id.clone(), s.name.clone(), Way::AirPlay(s)))
        .chain(chromecast::speakers().into_iter().map(|s| (s.id.clone(), s.name.clone(), Way::Chromecast(s))))
        .chain(sonos::speakers().into_iter().map(|s| (s.id.clone(), s.name.clone(), Way::Sonos(s))));
    for (id, name, way) in found {
        match all.iter_mut().find(|r| r.id == id) {
            Some(r) => r.ways.push(way),
            None => all.push(Receiver { id, name, ways: vec![way] }),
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
    members.iter().map(|m| all.iter().find(|r| &r.id == m).cloned()).collect()
}

/// A network destination connected to, ready to play.
pub enum Session {
    AirPlay(Box<airplay::Session>),
    Chromecast(Box<chromecast::Session>),
    Sonos(Box<sonos::Session>),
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
            // A stereo pair or a home theater set is one speaker here; speakers picked
            // together join the first one's group.
            Kind::Sonos => {
                let speakers: Vec<sonos::Speaker> = members.iter().filter_map(|r| match r.way(kind) { Some(Way::Sonos(s)) => Some(s.clone()), _ => None }).collect();
                let Some((leader, others)) = speakers.split_first() else { anyhow::bail!("no Sonos speaker") };
                sonos::Session::connect(leader, others).map(Box::new).map(Self::Sonos)
            }
        }
    }

    /// The speaker's own volume when connected to, 0 to 1, if it said.
    pub fn volume(&self) -> Option<f32> {
        match self {
            Self::AirPlay(s) => s.volume(),
            Self::Chromecast(s) => s.volume(),
            Self::Sonos(s) => s.volume(),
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
            Self::Chromecast(s) => s.play(source, has_track, lost).map(|s| Stream::Pulled(Kind::Chromecast, s)),
            Self::Sonos(s) => s.play(source, has_track, lost).map(|s| Stream::Pulled(Kind::Sonos, s)),
        }
    }
}

/// Why connecting to or playing on a network speaker failed, for people.
pub fn describe(kind: Kind, e: &anyhow::Error) -> String {
    match kind {
        Kind::AirPlay => airplay::describe(e),
        Kind::Chromecast => chromecast::describe(e),
        Kind::Sonos => sonos::describe(e),
    }
}

/// Speakers playing. Dropping it stops the music there and lets them go.
pub enum Stream {
    AirPlay(airplay::Stream),
    /// Speakers that fetch the stream (`Kind::pulls`).
    Pulled(Kind, pull::Stream),
}

impl Stream {
    /// The stream speakers fetch, if they do: a cut stops it till the next track is ready.
    pub fn pulled(&self) -> Option<&pull::Stream> {
        match self {
            Self::Pulled(_, s) => Some(s),
            Self::AirPlay(_) => None,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Self::AirPlay(_) => Kind::AirPlay,
            Self::Pulled(kind, _) => *kind,
        }
    }

    /// Drops what the speakers have buffered, so what's next is heard now.
    pub fn flush(&self) {
        match self {
            Self::AirPlay(s) => s.flush(),
            Self::Pulled(_, s) => s.flush(),
        }
    }

    /// Whether they pause themselves, keeping what they have (AirPlay 2): playing again
    /// picks up where they stopped, with no flush.
    pub fn pauses(&self) -> bool {
        match self {
            Self::AirPlay(s) => s.pauses(),
            // A flush starts it over, as quick as a pause of its own would be.
            Self::Pulled(..) => false,
        }
    }

    pub fn pause(&self) {
        match self {
            Self::AirPlay(s) => s.pause(),
            Self::Pulled(..) => {}
        }
    }

    pub fn resume(&self) {
        match self {
            Self::AirPlay(s) => s.resume(),
            Self::Pulled(..) => {}
        }
    }

    /// Sets the speakers' own volume, 0 to 1.
    pub fn set_volume(&self, v: f32) {
        match self {
            Self::AirPlay(s) => s.set_volume(v),
            Self::Pulled(_, s) => s.set_volume(v),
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
    fn shift_clicking_groups_sonos_speakers_only() {
        let sonos = |id: &str, ip| Receiver { id: id.into(), name: id.into(), ways: vec![Way::Sonos(sonos::test_speaker(id, ip))] };
        let (beam, kitchen, office) = (sonos("38420bf47e38", [10, 0, 0, 1]), sonos("949f3e84cc04", [10, 0, 0, 2]), sonos("a1b2c3d4e5f6", [10, 0, 0, 3]));
        let other = Receiver { id: "0123456789ab".into(), name: "TV".into(), ways: vec![] };
        let found = [beam.clone(), kitchen.clone(), office.clone(), other.clone()];
        let alone = Destination::speaker(&beam);
        let both = alone.toggled(&kitchen, &found).unwrap();
        assert_eq!(both, Destination::Remote { kind: Kind::Sonos, members: vec![beam.id.clone(), kitchen.id.clone()] });
        let three = both.toggled(&office, &found).unwrap();
        // Out again, the one left plays alone.
        assert_eq!(three.toggled(&office, &found), Some(both.clone()));
        assert_eq!(both.toggled(&beam, &found), Some(Destination::speaker(&kitchen)));
        // The last one stays; one that doesn't group isn't added; nothing groups with a sound card.
        assert_eq!(alone.toggled(&beam, &found), None);
        assert_eq!(both.toggled(&other, &found), None);
        assert_eq!(Destination::Local(None).toggled(&beam, &found), None);
        // One that's away for a while stays in the group.
        let away = [beam.clone(), office.clone()];
        assert_eq!(both.toggled(&office, &away), Some(Destination::Remote { kind: Kind::Sonos, members: vec![beam.id.clone(), kitchen.id.clone(), office.id.clone()] }));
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
        assert_eq!(Destination::parse("remote:bluetooth:5caafd0a1b2c"), Destination::Local(None));
        let pair = Destination::Remote { kind: Kind::Chromecast, members: vec!["0123456789abcdef0123456789abcdef".into()] };
        assert_eq!(Destination::parse(&pair.key()), pair);
        let sonos = Destination::Remote { kind: Kind::Sonos, members: vec!["5caafd0a1b2c".into()] };
        assert_eq!(sonos.key(), "remote:sonos:5caafd0a1b2c");
        assert_eq!(Destination::parse(&sonos.key()), sonos);
    }
}
