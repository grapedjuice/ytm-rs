//! Songs remembered with a sound of their own: the speed, the transpose, the reverb and the
//! equalizer they were saved with, put in when one plays and taken out again after it.
//!
//! What the sliders show is always what's heard. While a remembered song plays that's its
//! own sound, and changing it changes the song's; the usual sound waits aside meanwhile
//! (and is what the settings save), and comes back with the next song that has none.

use std::path::{Path, PathBuf};

use crate::audio::eq::{Gains, MAX_DB};
use crate::audio::eq_profiles::Editing;
use crate::audio::reverb::RoomSize;
use crate::audio::tempo::{MAX_SEMITONES, MAX_SPEED, MIN_SPEED, Speed, lowest_semitones};
use crate::model::Track;

use super::App;
use super::undo::Undo;

/// How many songs are remembered; the one saved longest ago goes first.
const KEPT: usize = 2000;

/// The equalizer: whether it's on, and its bands (dB).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Eq {
    pub on: bool,
    pub gains: Gains,
}

/// What the speed button's card sets.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tempo {
    pub speed: f32,
    pub keep_pitch: bool,
    pub transpose: i32,
    pub reverb: u8,
    #[serde(with = "room")]
    pub room: RoomSize,
    #[serde(default)]
    pub bass: u8,
    /// The pitch goes with the speed whatever `keep_pitch` says, which is the listener's
    /// setting: put in by a `Vibe` that needs it to sound right.
    #[serde(default)]
    pub pitch_follows: bool,
}

impl Default for Tempo {
    fn default() -> Self {
        Self { speed: 1.0, keep_pitch: true, transpose: 0, reverb: 0, room: RoomSize::default(), bass: 0, pitch_follows: false }
    }
}

impl Tempo {
    /// What's heard of it: nothing when it isn't `in_use` (switched off, or in a jam, where everyone
    /// hears the same song). It's kept all the same. Fast with the pitch kept, the transpose
    /// can only go so low.
    pub fn heard(self, in_use: bool) -> Self {
        if in_use {
            Self { transpose: self.transpose.max(lowest_semitones(self.speed, self.keeps_pitch())), ..self }
        } else {
            self.normal()
        }
    }

    /// With nothing changed. The room and "Keep the pitch" are tastes, and stay.
    pub fn normal(self) -> Self {
        Self { speed: 1.0, transpose: 0, reverb: 0, bass: 0, pitch_follows: false, ..self }
    }

    pub fn keeps_pitch(&self) -> bool {
        self.keep_pitch && !self.pitch_follows
    }

    /// Puts its speed and pitch in for the song that plays at `speed`.
    pub fn put_in(&self, speed: &Speed) {
        speed.set(self.speed);
        speed.set_keep_pitch(self.keeps_pitch());
        speed.set_pitch(self.transpose);
    }
}

/// A ready-made sound, picked in the speed button's card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Vibe {
    Slowed,
    Daycore,
    Nightcore,
    SpedUp,
}

impl Vibe {
    pub const ALL: [Self; 4] = [Self::Slowed, Self::Daycore, Self::Nightcore, Self::SpedUp];

    pub fn label(self) -> &'static str {
        match self {
            Self::Slowed => crate::tr!("player-vibe-slowed"),
            Self::Daycore => crate::tr!("player-vibe-daycore"),
            Self::Nightcore => crate::tr!("player-vibe-nightcore"),
            Self::SpedUp => crate::tr!("player-vibe-sped-up"),
        }
    }

    /// `now` with this put in.
    pub fn tempo(self, now: Tempo) -> Tempo {
        let now = now.normal();
        match self {
            Self::Slowed => Tempo { speed: 0.85, pitch_follows: true, reverb: 55, room: RoomSize::Hall, bass: 30, ..now },
            Self::Daycore => Tempo { speed: 0.75, pitch_follows: true, reverb: 65, room: RoomSize::BigHall, bass: 20, ..now },
            Self::Nightcore => Tempo { speed: 1.25, pitch_follows: true, bass: 10, ..now },
            Self::SpedUp => Tempo { speed: 1.15, reverb: 10, room: RoomSize::Room, bass: 15, ..now },
        }
    }
}

/// The room by its key, as the settings save it.
mod room {
    use super::RoomSize;

    pub fn serialize<S: serde::Serializer>(room: &RoomSize, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(room.key())
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<RoomSize, D::Error> {
        <String as serde::Deserialize>::deserialize(d).map(|key| RoomSize::from_key(&key))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sound {
    pub eq: Eq,
    pub tempo: Tempo,
}

/// A remembered song.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    id: String,
    /// For the list in Settings.
    pub title: String,
    pub artist: String,
    pub eq: Eq,
    /// None when it was saved with the speed and effects out of use (switched off, or in a
    /// jam): it plays with the usual ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tempo: Option<Tempo>,
}

impl Saved {
    /// As read from the file, which may have been edited: within what the sliders allow.
    fn within_limits(mut self) -> Self {
        let within = |v: f32, lo: f32, hi: f32, or: f32| if v.is_finite() { v.clamp(lo, hi) } else { or };
        self.eq.gains = self.eq.gains.map(|g| within(g, -MAX_DB, MAX_DB, 0.0));
        if let Some(t) = &mut self.tempo {
            t.speed = within(t.speed, MIN_SPEED, MAX_SPEED, 1.0);
            t.transpose = t.transpose.clamp(-MAX_SEMITONES, MAX_SEMITONES);
            t.reverb = t.reverb.min(100);
            t.bass = t.bass.min(100);
        }
        self
    }

    fn sound(&self, usual: Sound) -> Sound {
        Sound { eq: self.eq, tempo: self.tempo.unwrap_or(usual.tempo) }
    }
}

/// The remembered songs, the one saved longest ago first, and the file they're kept in.
#[derive(Default)]
struct Store {
    file: PathBuf,
    songs: Vec<Saved>,
    changed: bool,
    /// The file is there but couldn't be read (another program had it open, say): it's read
    /// before it's written, so the songs in it aren't lost.
    unread: bool,
}

impl Store {
    fn load(data_dir: &Path) -> Self {
        let mut store = Self { file: data_dir.join("song_sounds.json"), unread: true, ..Self::default() };
        if let Err(e) = store.read() {
            log::warn!("remembered songs not read: {e}");
        }
        store
    }

    /// The file's songs go before those remembered since.
    fn read(&mut self) -> std::io::Result<()> {
        let songs = match std::fs::read(&self.file) {
            Ok(bytes) => match serde_json::from_slice::<Vec<serde_json::Value>>(&bytes) {
                Ok(songs) => songs,
                Err(e) => {
                    // Kept aside: the next save would overwrite it.
                    log::warn!("remembered songs unreadable, starting with none: {e}");
                    std::fs::rename(&self.file, self.file.with_extension("json.bad"))?;
                    Vec::new()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        self.unread = false;
        // One that doesn't read costs only itself.
        let songs = songs.into_iter().filter_map(|s| serde_json::from_value::<Saved>(s).ok()).map(Saved::within_limits);
        let since = std::mem::take(&mut self.songs);
        self.songs = songs.filter(|s| since.iter().all(|n| n.id != s.id)).collect();
        self.songs.extend(since);
        self.keep_to_limit();
        Ok(())
    }

    /// The ones saved longest ago go.
    fn keep_to_limit(&mut self) {
        let over = self.songs.len().saturating_sub(KEPT);
        self.songs.drain(..over);
    }

    /// Writes the file if anything changed since; none is left once no song is remembered.
    fn save(&mut self) {
        if !self.changed {
            return;
        }
        if self.unread
            && let Err(e) = self.read()
        {
            log::warn!("remembered songs not saved, as the file can't be read: {e}");
            return;
        }
        let written = if self.songs.is_empty() {
            std::fs::remove_file(&self.file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        } else {
            serde_json::to_vec(&self.songs).map_err(std::io::Error::from).and_then(|json| crate::cache::write_atomic(&self.file, &json))
        };
        match written {
            Ok(()) => self.changed = false,
            // Tried again with the next save.
            Err(e) => log::warn!("remembered songs not saved: {e}"),
        }
    }

    /// The first of `ids` that's remembered.
    fn find(&self, ids: &[&str]) -> Option<&Saved> {
        ids.iter().find_map(|id| self.songs.iter().find(|s| s.id == *id))
    }

    fn add(&mut self, song: Saved) {
        self.songs.retain(|s| s.id != song.id);
        self.songs.push(song);
        self.keep_to_limit();
        self.changed = true;
    }

    /// Forgets song `id`: what it was, and its place, to put back.
    fn remove(&mut self, id: &str) -> Option<(usize, Saved)> {
        let at = self.songs.iter().position(|s| s.id == id)?;
        self.changed = true;
        Some((at, self.songs.remove(at)))
    }

    /// Songs forgotten come back where they were, but for one remembered anew since.
    fn put_back(&mut self, songs: Vec<(usize, Saved)>) {
        for (at, song) in songs {
            if self.songs.iter().all(|s| s.id != song.id) {
                self.songs.insert(at.min(self.songs.len()), song);
                self.changed = true;
            }
        }
        self.keep_to_limit();
    }
}

/// The remembered songs, and which one's sound is in now.
pub struct SongSound {
    store: Store,
    /// The song playing, as listed.
    song: Option<String>,
    /// The sound the song playing came in to.
    came_in: Sound,
    /// The remembered song whose sound is in, and the usual sound, waiting aside.
    own: Option<(String, Sound)>,
    /// The play (its generation) crossfaded into: until it starts, the one before it still
    /// plays, with its own sound.
    pub(super) crossfading_into: Option<u64>,
    /// Another song came on, and the engine hasn't been told its equalizer and reverb yet.
    pub(super) starting: bool,
    /// The equalizer was swapped, and the engine hasn't been told yet.
    pub(super) eq_due: bool,
    /// The usual sound, in or waiting aside, is podcast episodes' (#1143): they have a usual
    /// speed of their own.
    episodes: bool,
    /// The usual speed of the other kind: songs' while it's episodes', episodes' otherwise.
    away_speed: f32,
    /// `Tempo::pitch_follows` of that speed: a song's `Vibe` leaves an episode's voices alone.
    away_follows: bool,
}

impl Default for SongSound {
    fn default() -> Self {
        Self { store: Store::default(), song: None, came_in: Sound::default(), own: None, crossfading_into: None, starting: false, eq_due: false, episodes: false, away_speed: 1.0, away_follows: false }
    }
}

impl SongSound {
    pub fn load(data_dir: &Path, podcast_speed: f32) -> Self {
        Self { store: Store::load(data_dir), away_speed: podcast_speed, ..Self::default() }
    }

    /// The song playing has a sound of its own.
    pub fn is_own(&self) -> bool {
        self.own.is_some()
    }

    /// The usual sound, with `live` the one in now: what the settings save.
    pub fn usual(&self, live: Sound) -> Sound {
        self.own.as_ref().map_or(live, |(_, usual)| *usual)
    }

    /// The remembered songs, the last one saved first.
    pub fn songs(&self) -> impl ExactSizeIterator<Item = &Saved> {
        self.store.songs.iter().rev()
    }

    pub fn save(&mut self) {
        self.store.save();
    }

    /// A device's usual equalizer changes underneath a remembered song without replacing
    /// the song's own equalizer.
    fn set_usual_eq(&mut self, eq: Eq) -> bool {
        self.came_in.eq = eq;
        if let Some((_, usual)) = &mut self.own {
            usual.eq = eq;
            false
        } else {
            true
        }
    }

    /// Every frame: `live` is the sound in now, `ids` the song playing, as listed and as the
    /// version standing in for it, and `episode` whether it's a podcast episode. Notes a change
    /// to a remembered song's sound, and swaps sounds when the song changed (or was remembered
    /// or forgotten), or from a song to an episode or back: the one to put in, if any.
    fn sync(&mut self, ids: &[&str], episode: bool, live: Sound) -> Option<Sound> {
        // First, as the last change may have come just before the song did.
        self.note(live);
        let mut now = live;
        let next = self.store.find(ids);
        if self.own.as_ref().map(|(id, _)| id) != next.map(|s| &s.id) || episode != self.episodes {
            let next = next.cloned();
            if let Some((_, usual)) = self.own.take() {
                now = usual;
            }
            if episode != self.episodes {
                std::mem::swap(&mut now.tempo.speed, &mut self.away_speed);
                std::mem::swap(&mut now.tempo.pitch_follows, &mut self.away_follows);
                self.episodes = episode;
                // The same id can change kind (listed without its show, then with it), which
                // `come_in` doesn't see: `remember` would bring back the other kind's speed.
                self.came_in.tempo.speed = now.tempo.speed;
                self.came_in.tempo.pitch_follows = now.tempo.pitch_follows;
            }
            // The song's usual sound, not the one put in for it.
            self.come_in(ids, now);
            if let Some(song) = next {
                let usual = now;
                now = song.sound(usual);
                self.own = Some((song.id, usual));
            }
        } else {
            self.come_in(ids, self.usual(live));
        }
        (now != live).then_some(now)
    }

    /// The sound a new song came in to.
    fn come_in(&mut self, ids: &[&str], usual: Sound) {
        let song = ids.first().copied();
        if self.song.as_deref() != song {
            self.song = song.map(str::to_owned);
            self.came_in = usual;
        }
    }

    /// The remembered song playing keeps what's changed while it plays.
    fn note(&mut self, live: Sound) {
        let Some((id, usual)) = &self.own else { return };
        let Some(song) = self.store.songs.iter_mut().find(|s| s.id == *id) else { return };
        let tempo = if song.tempo.is_some() || live.tempo != usual.tempo { Some(live.tempo) } else { None };
        if (song.eq, song.tempo) != (live.eq, tempo) {
            (song.eq, song.tempo) = (live.eq, tempo);
            self.store.changed = true;
        }
    }

    /// Remembers the song playing with the sound in now. What it was changed to while this
    /// song played was for this song: the next ones go on as before it. But for the speed and
    /// effects when they're out of use, which aren't remembered.
    fn remember(&mut self, song: Saved, live: Sound) {
        let tempo = if song.tempo.is_some() { self.came_in.tempo } else { live.tempo };
        self.own = Some((song.id.clone(), Sound { tempo, ..self.came_in }));
        self.store.add(song);
    }

    /// The sound another song (its `ids` and kind, as for `sync`) will play with.
    fn sound_for(&self, ids: &[&str], episode: bool, live: Sound) -> Sound {
        let mut usual = self.usual(live);
        if episode != self.episodes {
            usual.tempo.speed = self.away_speed;
            usual.tempo.pitch_follows = self.away_follows;
        }
        self.store.find(ids).map_or(usual, |s| s.sound(usual))
    }

    /// Settings › Podcast speed.
    fn podcast_speed(&self, live: Sound) -> f32 {
        if self.episodes { self.usual(live).tempo.speed } else { self.away_speed }
    }

    /// Sets it where it's kept: true when it's the speed heard now too, for the caller to set.
    fn set_podcast_speed(&mut self, speed: f32) -> bool {
        if !self.episodes {
            self.away_speed = speed;
            return false;
        }
        // For every episode, not just this one: remembering this one brings the usual back.
        self.came_in.tempo.speed = speed;
        let Some((id, usual)) = &mut self.own else { return true };
        usual.tempo.speed = speed;
        // Remembered without a speed of its own, it plays at this one.
        self.store.find(&[id.as_str()]).is_some_and(|s| s.tempo.is_none())
    }

    /// The songs' usual speed, while it waits aside for an episode at the podcast speed.
    pub(super) fn songs_speed_aside(&mut self) -> Option<&mut f32> {
        (self.episodes && self.own.is_none()).then_some(&mut self.away_speed)
    }
}

impl App {
    /// The sound the listener has set, as it's shown.
    pub(super) fn sound(&self) -> Sound {
        Sound {
            eq: Eq { on: self.eq_on, gains: self.eq_gains },
            tempo: Tempo {
                speed: self.speed,
                keep_pitch: self.keep_pitch,
                transpose: self.transpose,
                reverb: self.reverb,
                room: self.reverb_room,
                bass: self.bass,
                pitch_follows: self.pitch_follows,
            },
        }
    }

    pub(super) fn set_tempo(&mut self, tempo: Tempo) {
        (self.speed, self.keep_pitch, self.transpose) = (tempo.speed, tempo.keep_pitch, tempo.transpose);
        (self.reverb, self.reverb_room) = (tempo.reverb, tempo.room);
        (self.bass, self.pitch_follows) = (tempo.bass, tempo.pitch_follows);
    }

    /// The sound of songs without one of their own.
    pub(super) fn usual_sound(&self) -> Sound {
        self.song_sound.usual(self.sound())
    }

    /// A new global equalizer, from a paired phone. It is heard unless this output has a
    /// profile of its own, and "Remember for this song" leaves it.
    pub(super) fn set_usual_eq(&mut self, eq: Eq) {
        let global = crate::audio::eq_profiles::Profile { on: eq.on, gains: eq.gains };
        self.eq_profiles.fallback = global;
        self.eq_came_in.fallback = global;
        self.apply_eq_profile();
        self.sync_output_eq_profiles();
    }

    fn sync_output_eq_profiles(&self) {
        let song = (self.song_sound.is_own() && !self.sound_waits()).then_some(
            crate::audio::eq_profiles::Profile { on: self.eq_on, gains: self.eq_gains },
        );
        self.audio.set_eq_profiles(&self.eq_profiles, song);
    }

    /// The global equalizer, the only one paired phones share.
    pub(super) fn shared_eq(&self) -> Eq {
        Eq { on: self.eq_profiles.fallback.on, gains: self.eq_profiles.fallback.gains }
    }

    /// Puts in the output's profile, under a remembered song's equalizer if one plays.
    fn apply_eq_profile(&mut self) {
        let profile = self.eq_profiles.resolve(self.active_eq_device.as_deref());
        let eq = Eq { on: profile.on, gains: profile.gains };
        if self.song_sound.set_usual_eq(eq) && (self.eq_on, self.eq_gains) != (eq.on, eq.gains) {
            (self.eq_on, self.eq_gains) = (eq.on, eq.gains);
            self.song_sound.eq_due = true;
        }
    }

    pub(super) fn sync_active_eq_profile(&mut self) {
        let active = self.audio.status.active_output();
        if active == self.active_eq_device {
            return;
        }
        self.active_eq_device = active;
        self.eq_output_due = true;
        // The editor moves to the new output with the sound.
        self.eq_profile_pick = None;
        self.apply_eq_profile();
    }

    pub(super) fn editing_eq(&self) -> Editing {
        self.eq_profiles.editing(self.eq_profile_pick.as_deref(), self.active_eq_device.as_deref(), self.song_sound.is_own())
    }

    pub(super) fn edited_eq_profile(&self) -> crate::audio::eq_profiles::Profile {
        match self.editing_eq() {
            Editing::Song => crate::audio::eq_profiles::Profile { on: self.eq_on, gains: self.eq_gains },
            Editing::Global => self.eq_profiles.fallback,
            Editing::Device(id) => self.eq_profiles.resolve(Some(&id)),
        }
    }

    pub(super) fn set_edited_eq_profile(&mut self, profile: crate::audio::eq_profiles::Profile) {
        let editing = self.editing_eq();
        if let Editing::Device(id) = &editing
            && !self.eq_profiles.can_set_device(id)
        {
            self.toast(crate::tr!("settings-eq-profile-limit"));
            return;
        }
        if !self.song_sound.is_own() {
            match &editing {
                Editing::Global
                    if self.eq_profiles.applied_device(self.active_eq_device.as_deref()).is_some() =>
                {
                    self.eq_came_in.fallback = self.eq_profiles.fallback;
                    self.eq_song_changed_global = false;
                }
                Editing::Device(id) if self.active_eq_device.as_deref() != Some(id) => {
                    self.eq_came_in.restore_device(&self.eq_profiles, id);
                    self.eq_song_changed_devices.remove(id);
                }
                _ => {}
            }
        }
        match &editing {
            Editing::Global
                if !self.song_sound.is_own()
                    && self.eq_profiles.applied_device(self.active_eq_device.as_deref()).is_none() =>
            {
                self.eq_song_changed_global = true;
            }
            Editing::Device(id)
                if !self.song_sound.is_own() && self.active_eq_device.as_deref() == Some(id) =>
            {
                self.eq_song_changed_devices.insert(id.clone());
            }
            _ => {}
        }
        match editing {
            Editing::Song => {
                (self.eq_on, self.eq_gains) = (profile.on, profile.gains);
                self.set_eq();
                self.sync_output_eq_profiles();
                return;
            }
            Editing::Global => self.eq_profiles.fallback = profile,
            Editing::Device(id) => {
                let name = self.eq_profile_devices.iter().find(|device| device.id == id).map(|device| device.name.clone());
                let name = name.or_else(|| {
                    (self.destination.is_remote() && self.destination.key().as_str() == id.as_str())
                        .then(|| super::pages::destination_label(self))
                });
                self.eq_profiles.set_device_named(id, profile, name.as_deref());
            }
        }
        self.apply_eq_profile();
        self.sync_output_eq_profiles();
    }

    /// Back to the global profile for output `id`.
    pub(super) fn remove_eq_profile(&mut self, id: &str) {
        self.eq_profiles.remove_device(id);
        self.eq_came_in.remove_device(id);
        self.eq_song_changed_devices.remove(id);
        self.eq_profile_pick = None;
        self.apply_eq_profile();
        self.sync_output_eq_profiles();
    }

    /// Every frame, before the sound goes to the engine: the song playing's own sound goes
    /// in, or the usual one comes back.
    pub(super) fn sync_song_sound(&mut self) {
        let live = self.sound();
        // Out of the way of the ids, which borrow from the rest.
        let mut songs = std::mem::take(&mut self.song_sound);
        let came_in = songs.song.clone();
        let episode = self.heard_song().is_some_and(crate::ytm::is_episode);
        let sound = match (self.current_id(), self.playing_as()) {
            (Some(id), Some(stand_in)) => songs.sync(&[id, &stand_in.id], episode, live),
            (Some(id), None) => songs.sync(&[id], episode, live),
            (None, _) => songs.sync(&[], episode, live),
        };
        if songs.song != came_in {
            self.eq_came_in = self.eq_profiles.clone();
            self.eq_song_changed_devices.clear();
            self.eq_song_changed_global = false;
        }
        self.song_sound = songs;
        let Some(Sound { eq, tempo }) = sound else {
            self.sync_output_eq_profiles();
            return;
        };
        self.set_tempo(tempo);
        if eq != live.eq {
            (self.eq_on, self.eq_gains) = (eq.on, eq.gains);
            self.song_sound.eq_due = true;
        }
        self.sync_output_eq_profiles();
    }

    /// Whether the equalizer and reverb of the song before are still wanted: it plays on until
    /// the one it crossfades into has started. (They're for all that plays; the speed and pitch
    /// are each song's own.)
    pub(super) fn sound_waits(&self) -> bool {
        // One that can't be played never does, and the one before plays on to its end.
        self.song_sound.crossfading_into == Some(self.generation) && !self.audio.status.started(self.generation)
    }

    /// Speed and effects are switched on, and not left out as in a jam.
    pub(super) fn tempo_in_use(&self) -> bool {
        self.tempo_on && !self.jam.active()
    }

    /// What the staged `song` will be heard at.
    pub(super) fn staged_tempo(&self, song: &Track, stand_in: Option<&Track>) -> Tempo {
        let episode = crate::ytm::is_episode(stand_in.filter(|t| !t.has_video()).unwrap_or(song));
        let ids = [song.id.as_str(), stand_in.map_or(song.id.as_str(), |t| t.id.as_str())];
        self.song_sound.sound_for(&ids, episode, self.sound()).tempo.heard(self.tempo_in_use())
    }

    /// The speed podcast episodes play at, unless one has its own (#1143).
    pub(super) fn podcast_speed(&self) -> f32 {
        self.song_sound.podcast_speed(self.sound())
    }

    pub(super) fn set_podcast_speed(&mut self, speed: f32) {
        if self.song_sound.set_podcast_speed(speed) {
            self.speed = speed;
        }
    }

    /// "Remember for this song" switched on or off, for the song playing.
    pub(super) fn set_song_remembered(&mut self, on: bool) {
        if !on {
            // Both, if a video and the song it plays as were each remembered: with one left,
            // the switch would stay on.
            let playing = [self.current_id(), self.playing_as().map(|s| s.id.as_str())];
            let ids: Vec<_> = self.song_sound.store.songs.iter().filter(|s| playing.contains(&Some(s.id.as_str()))).map(|s| s.id.clone()).collect();
            self.forget_songs(&ids);
            return;
        }
        let Some(track) = self.current() else { return };
        let live = self.sound();
        let Sound { eq, tempo } = live;
        let tempo = self.tempo_in_use().then_some(tempo);
        let song = Saved { id: track.id.clone(), title: track.title.clone(), artist: track.artist_line(), eq, tempo };
        self.eq_profiles.restore_song_changes(
            &self.eq_came_in,
            &std::mem::take(&mut self.eq_song_changed_devices),
            std::mem::take(&mut self.eq_song_changed_global),
        );
        let usual = self.eq_profiles.resolve(self.active_eq_device.as_deref());
        self.song_sound.set_usual_eq(Eq { on: usual.on, gains: usual.gains });
        self.song_sound.remember(song, live);
        self.eq_profile_pick = None;
        self.sync_output_eq_profiles();
    }

    /// Forgets songs `ids`, in the order they're kept, with an Undo. One playing goes back to the usual sound.
    fn forget_songs(&mut self, ids: &[String]) {
        // From the last, so each one's place is right once those before it are back.
        let mut gone: Vec<_> = ids.iter().rev().filter_map(|id| self.song_sound.store.remove(id)).collect();
        gone.reverse();
        if !gone.is_empty() {
            let count = gone.len();
            self.toast_undo(crate::tr!("status-song-sound-forgotten", count = count), Undo::SongSound(gone));
        }
    }

    pub(super) fn forget_song(&mut self, song: &Saved) {
        self.forget_songs(std::slice::from_ref(&song.id));
    }

    pub(super) fn forget_all_songs(&mut self) {
        let ids: Vec<_> = self.song_sound.store.songs.iter().map(|s| s.id.clone()).collect();
        self.forget_songs(&ids);
    }

    pub(super) fn songs_put_back(&mut self, songs: Vec<(usize, Saved)>) {
        self.song_sound.store.put_back(songs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_speed(speed: f32) -> Sound {
        Sound { tempo: Tempo { speed, ..Tempo::default() }, ..Sound::default() }
    }

    fn saved(id: &str, sound: Sound) -> Saved {
        Saved { id: id.to_owned(), title: format!("Song {id}"), artist: "Someone".to_owned(), eq: sound.eq, tempo: Some(sound.tempo) }
    }

    /// A ready-made sound takes the pitch along without switching "Keep the pitch" off, and
    /// going back to normal leaves that and the room as the listener has them.
    #[test]
    fn a_vibe_leaves_the_listeners_settings_alone() {
        let listener = Tempo { transpose: 3, reverb: 20, room: RoomSize::BigHall, ..Tempo::default() };
        let slowed = Vibe::Slowed.tempo(listener);
        assert!(slowed.keep_pitch && !slowed.keeps_pitch());
        assert_eq!((slowed.speed, slowed.transpose), (0.85, 0));
        let nightcore = Vibe::Nightcore.tempo(listener);
        assert_eq!((nightcore.reverb, nightcore.room), (0, RoomSize::BigHall));
        assert_eq!(nightcore.normal(), Tempo { room: RoomSize::BigHall, ..Tempo::default() });
        // The one picked shows as picked, and only that one.
        for v in Vibe::ALL {
            let now = v.tempo(listener);
            assert!(Vibe::ALL.into_iter().all(|other| (other.tempo(now) == now) == (other == v)));
        }
    }

    /// Songs remembered before the bass boost still read.
    #[test]
    fn a_song_saved_without_bass_reads() {
        let old = r#"{"speed":1.25,"keep_pitch":false,"transpose":2,"reverb":40,"room":"hall"}"#;
        let want = Tempo { speed: 1.25, keep_pitch: false, transpose: 2, reverb: 40, room: RoomSize::Hall, ..Tempo::default() };
        assert_eq!(serde_json::from_str::<Tempo>(old).unwrap(), want);
    }

    /// A player with songs, as `App` drives it: the sound in, and the song playing.
    #[derive(Default)]
    struct Player {
        songs: SongSound,
        live: Sound,
        playing: Vec<&'static str>,
        episode: bool,
    }

    impl Player {
        fn play(&mut self, ids: &[&'static str]) {
            (self.playing, self.episode) = (ids.to_vec(), false);
            self.frame();
        }

        fn play_episode(&mut self, ids: &[&'static str]) {
            (self.playing, self.episode) = (ids.to_vec(), true);
            self.frame();
        }

        fn frame(&mut self) {
            if let Some(s) = self.songs.sync(&self.playing, self.episode, self.live) {
                self.live = s;
            }
        }

        fn remember(&mut self) {
            self.songs.remember(saved(self.playing[0], self.live), self.live);
            self.frame();
        }

        fn usual(&self) -> Sound {
            self.songs.usual(self.live)
        }

        /// Moved in Settings.
        fn set_podcast_speed(&mut self, speed: f32) {
            if self.songs.set_podcast_speed(speed) {
                self.live.tempo.speed = speed;
            }
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ytm-song-sound-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn each_song_plays_with_its_own_sound_and_the_rest_with_the_usual_one() {
        let mut p = Player::default();
        let bass = Eq { on: true, gains: [6.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] };
        p.songs.store.add(saved("a", at_speed(1.25)));
        p.songs.store.add(saved("b", Sound { eq: bass, ..Sound::default() }));
        p.play(&["plain"]);
        assert_eq!(p.live, Sound::default());
        p.play(&["a"]);
        assert_eq!(p.live, at_speed(1.25));
        assert_eq!(p.usual(), Sound::default(), "the settings save the usual one meanwhile");
        p.play(&["b"]);
        assert_eq!(p.live, Sound { eq: bass, ..Sound::default() }, "none of the last song's is left");
        p.play(&["plain"]);
        assert_eq!(p.live, Sound::default());
        assert!(!p.songs.is_own());
    }

    #[test]
    fn a_device_profile_change_waits_under_a_remembered_song() {
        let device = Eq { on: true, gains: [2.0; 10] };
        let song = Eq { on: true, gains: [-3.0; 10] };
        let mut sounds = SongSound::default();
        sounds.store.add(saved("own", Sound { eq: song, ..Sound::default() }));

        let live = sounds.sync(&["own"], false, Sound { eq: device, ..Sound::default() }).unwrap();
        assert_eq!(live.eq, song);
        assert!(!sounds.set_usual_eq(Eq { on: true, gains: [6.0; 10] }));
        assert_eq!(live.eq, song, "the song's saved EQ remains in use");
        assert_eq!(sounds.usual(live).eq.gains, [6.0; 10]);
        let next = sounds.sync(&["next"], false, live).unwrap();
        assert_eq!(next.eq.gains, [6.0; 10], "the new device profile is used for the next song");
    }

    #[test]
    fn a_remembered_song_comes_back_with_its_sound_at_launch() {
        let mut p = Player::default();
        p.songs.store.add(saved("a", at_speed(0.8)));
        p.live = Sound { eq: Eq { on: true, ..Eq::default() }, ..Sound::default() };
        let usual = p.live;
        p.play(&["a"]);
        assert_eq!((p.live, p.usual()), (at_speed(0.8), usual));
        p.play(&[]);
        assert_eq!(p.live, usual, "nothing playing: the usual one");
    }

    #[test]
    fn changes_while_a_remembered_song_plays_are_its_own() {
        let mut p = Player::default();
        p.play(&["a"]);
        p.remember();
        p.live = at_speed(1.5);
        // The song changes before another frame has seen it.
        p.play(&["plain"]);
        assert_eq!(p.live, Sound::default());
        p.play(&["a"]);
        assert_eq!(p.live, at_speed(1.5));
    }

    #[test]
    fn changes_while_another_song_plays_are_the_usual_sound() {
        let mut p = Player::default();
        p.songs.store.add(saved("a", at_speed(1.25)));
        p.play(&["plain"]);
        p.live = at_speed(0.9);
        p.play(&["a"]);
        assert_eq!((p.live, p.usual()), (at_speed(1.25), at_speed(0.9)));
        p.play(&["other"]);
        assert_eq!(p.live, at_speed(0.9));
    }

    #[test]
    fn what_a_song_was_set_to_before_it_was_remembered_stays_with_it() {
        let mut p = Player { live: at_speed(1.1), ..Player::default() };
        p.play(&["a"]);
        p.live = at_speed(1.5);
        p.frame();
        p.remember();
        assert_eq!((p.live, p.usual()), (at_speed(1.5), at_speed(1.1)));
        p.play(&["plain"]);
        assert_eq!(p.live, at_speed(1.1));
    }

    #[test]
    fn forgetting_a_song_brings_the_usual_sound_back_and_undo_its_own() {
        let mut p = Player::default();
        p.play(&["a"]);
        p.live = at_speed(1.5);
        p.remember();
        let gone = p.songs.store.remove("a").unwrap();
        p.frame();
        assert_eq!(p.live, Sound::default());
        assert!(!p.songs.is_own());
        p.songs.store.put_back(vec![gone]);
        p.frame();
        assert_eq!((p.live, p.usual()), (at_speed(1.5), Sound::default()));
    }

    #[test]
    fn a_jam_plays_a_remembered_song_at_the_normal_speed_and_leaves_it_as_saved() {
        let mut p = Player::default();
        let own = Sound { eq: Eq { on: true, ..Eq::default() }, tempo: Tempo { transpose: 2, reverb: 40, ..at_speed(1.25).tempo } };
        p.songs.store.add(saved("a", own));
        p.play(&["a"]);
        assert_eq!(p.live.tempo.heard(false), Tempo::default());
        assert!(p.live.eq.on, "only this listener hears the equalizer");
        p.frame();
        assert_eq!(p.songs.store.songs[0].tempo, Some(own.tempo));
        assert_eq!(p.live.tempo.heard(true), own.tempo, "and back after it");
    }

    #[test]
    fn a_song_is_known_by_the_version_standing_in_for_it_too() {
        let mut p = Player::default();
        p.songs.store.add(saved("song", at_speed(1.25)));
        p.play(&["video"]);
        assert_eq!(p.live, Sound::default());
        p.play(&["video", "song"]);
        assert_eq!(p.live, at_speed(1.25));
        // Its own goes first.
        p.songs.store.add(saved("video", at_speed(0.75)));
        p.frame();
        assert_eq!((p.live, p.usual()), (at_speed(0.75), Sound::default()));
    }

    #[test]
    fn a_song_saved_without_the_speed_plays_at_the_usual_one_until_its_changed() {
        let mut p = Player { live: at_speed(1.2), ..Player::default() };
        p.songs.store.add(Saved { tempo: None, ..saved("a", Sound { eq: Eq { on: true, ..Eq::default() }, ..Sound::default() }) });
        p.play(&["a"]);
        assert_eq!((p.live.tempo, p.live.eq.on), (at_speed(1.2).tempo, true));
        p.frame();
        assert_eq!(p.songs.store.songs[0].tempo, None);
        p.live.tempo.speed = 1.4;
        p.frame();
        assert_eq!(p.songs.store.songs[0].tempo, Some(at_speed(1.4).tempo));
        assert_eq!(p.usual().tempo, at_speed(1.2).tempo);
    }

    #[test]
    fn a_song_staged_behind_another_gets_its_own_sound() {
        let mut p = Player::default();
        p.songs.store.add(saved("fast", at_speed(1.25)));
        let reverb = Sound { tempo: Tempo { reverb: 40, ..Tempo::default() }, eq: Eq { on: true, ..Eq::default() } };
        p.songs.store.add(saved("reverb", reverb));
        p.play(&["plain"]);
        p.live = at_speed(0.9);
        p.frame();
        assert_eq!(p.songs.sound_for(&["other"], false, p.live), at_speed(0.9));
        assert_eq!(p.songs.sound_for(&["reverb"], false, p.live), reverb);
        assert_eq!(p.songs.sound_for(&["video", "fast"], false, p.live), at_speed(1.25));
        p.play(&["fast"]);
        assert_eq!(p.songs.sound_for(&["other"], false, p.live), at_speed(0.9), "back to the usual speed");
        p.live.tempo.speed = 1.5;
        p.frame();
        assert_eq!(p.songs.sound_for(&["fast"], false, p.live), at_speed(1.5), "on repeat, as it is now");
        assert_eq!(p.songs.sound_for(&["other"], false, p.live), at_speed(0.9));
    }

    #[test]
    fn episodes_play_at_the_podcast_speed_and_songs_at_the_usual_one() {
        let mut p = Player { songs: SongSound { away_speed: 1.5, ..SongSound::default() }, ..Player::default() };
        p.play(&["song"]);
        assert_eq!(p.live, Sound::default());
        assert_eq!(p.songs.sound_for(&["next"], true, p.live), at_speed(1.5), "an episode staged next");
        p.play_episode(&["ep"]);
        assert_eq!(p.live, at_speed(1.5));
        assert_eq!(p.songs.sound_for(&["next"], false, p.live), Sound::default(), "a song staged next");
        // Changed while an episode plays, it's the podcast speed.
        p.live.tempo.speed = 1.75;
        p.play(&["song"]);
        assert_eq!((p.live, p.songs.podcast_speed(p.live)), (Sound::default(), 1.75));
        // One remembered plays at its own, and the podcast speed waits aside.
        p.songs.store.add(saved("slow", at_speed(0.8)));
        p.play_episode(&["slow"]);
        assert_eq!((p.live, p.songs.podcast_speed(p.live)), (at_speed(0.8), 1.75));
        assert!(!p.songs.set_podcast_speed(2.0));
        p.play_episode(&["ep"]);
        assert_eq!(p.live, at_speed(2.0));
        assert!(p.songs.set_podcast_speed(1.25), "the speed heard now, which the caller sets");
        p.play(&["song"]);
        assert!(!p.songs.set_podcast_speed(1.1));
        p.play_episode(&["ep"]);
        assert_eq!(p.live, at_speed(1.1));
    }

    /// Nightcore picked for songs, and episodes sped up with the pitch kept.
    #[test]
    fn a_songs_vibe_leaves_an_episodes_pitch_alone() {
        let mut p = Player { songs: SongSound { away_speed: 1.5, ..SongSound::default() }, ..Player::default() };
        p.play(&["song"]);
        p.live.tempo = Vibe::Nightcore.tempo(p.live.tempo);
        let nightcore = p.live.tempo;
        assert!(!nightcore.keeps_pitch());
        assert!(p.songs.sound_for(&["ep"], true, p.live).tempo.keeps_pitch(), "an episode staged next");
        p.play_episode(&["ep"]);
        assert!(p.live.tempo.keeps_pitch());
        assert_eq!(p.live.tempo.speed, 1.5);
        assert_eq!(p.songs.sound_for(&["next"], false, p.live).tempo, nightcore, "a song staged next");
        p.play(&["next"]);
        assert_eq!(p.live.tempo, nightcore);
    }

    #[test]
    fn a_podcast_speed_set_in_settings_stays_when_the_episode_is_remembered() {
        let mut p = Player::default();
        p.play_episode(&["ep"]);
        p.set_podcast_speed(1.5);
        p.remember();
        assert_eq!((p.live, p.usual()), (at_speed(1.5), at_speed(1.5)));
        // Changed while it's remembered: it keeps its own, until it's forgotten.
        p.set_podcast_speed(1.75);
        p.frame();
        assert_eq!((p.live, p.usual()), (at_speed(1.5), at_speed(1.75)));
        p.songs.store.remove("ep");
        p.frame();
        assert_eq!(p.live, at_speed(1.75));
        p.remember();
        assert_eq!(p.usual(), at_speed(1.75));
        p.play_episode(&["next"]);
        assert_eq!(p.live, at_speed(1.75));
        // From the player bar it's this episode's, as a song's is.
        p.live = at_speed(2.0);
        p.remember();
        assert_eq!((p.live, p.usual()), (at_speed(2.0), at_speed(1.75)));
        p.play(&["song"]);
        assert_eq!(p.live, Sound::default());
    }

    /// The same id, listed without its show and then with it: a saved session's episode,
    /// played again from its show's page.
    #[test]
    fn a_song_that_turns_out_an_episode_leaves_the_podcast_speed_when_remembered() {
        let mut p = Player { songs: SongSound { away_speed: 1.5, ..SongSound::default() }, live: at_speed(1.1), ..Player::default() };
        p.play(&["ep"]);
        p.live.tempo.reverb = 40;
        p.play_episode(&["ep"]);
        assert_eq!(p.live.tempo, Tempo { reverb: 40, ..at_speed(1.5).tempo });
        p.remember();
        // Only the speed goes by the kind: the reverb set meanwhile was for this one.
        assert_eq!((p.usual(), p.songs.podcast_speed(p.live)), (at_speed(1.5), 1.5));
        p.play(&["song"]);
        assert_eq!((p.live, p.songs.podcast_speed(p.live)), (at_speed(1.1), 1.5));
    }

    #[test]
    fn an_episode_that_turns_out_a_song_leaves_the_songs_speed_when_remembered() {
        let mut p = Player { songs: SongSound { away_speed: 1.5, ..SongSound::default() }, live: at_speed(1.1), ..Player::default() };
        p.play_episode(&["a"]);
        assert_eq!(p.live, at_speed(1.5));
        p.play(&["a"]);
        assert_eq!(p.live, at_speed(1.1));
        p.remember();
        assert_eq!((p.usual(), p.songs.podcast_speed(p.live)), (at_speed(1.1), 1.5));
        p.play(&["song"]);
        assert_eq!((p.live, p.songs.podcast_speed(p.live)), (at_speed(1.1), 1.5));
    }

    #[test]
    fn an_episode_saved_without_the_speed_follows_the_podcast_speed() {
        let mut p = Player::default();
        p.songs.store.add(Saved { tempo: None, ..saved("ep", Sound { eq: Eq { on: true, ..Eq::default() }, ..Sound::default() }) });
        p.play_episode(&["ep"]);
        p.set_podcast_speed(1.5);
        p.frame();
        assert_eq!((p.live.tempo, p.live.eq.on), (at_speed(1.5).tempo, true));
        assert_eq!(p.songs.store.songs[0].tempo, None, "still at the usual speed, not pinned to the old one");
        p.play_episode(&["next"]);
        assert_eq!(p.live, at_speed(1.5));
    }

    #[test]
    fn the_songs_speed_can_be_set_while_an_episode_plays() {
        let mut p = Player { live: at_speed(1.1), ..Player::default() };
        p.play(&["song"]);
        assert_eq!(p.songs.songs_speed_aside(), None, "it's the speed heard");
        p.play_episode(&["ep"]);
        let aside = p.songs.songs_speed_aside().unwrap();
        assert_eq!(*aside, 1.1);
        *aside = 1.2;
        p.frame();
        assert_eq!(p.live, Sound::default(), "the episode plays on as it was");
        p.remember();
        assert_eq!(p.songs.songs_speed_aside(), None, "the speed heard is this episode's own");
        p.play(&["song"]);
        assert_eq!(p.live, at_speed(1.2));
    }

    #[test]
    fn a_speed_out_of_use_isnt_remembered() {
        let mut p = Player::default();
        p.play(&["a"]);
        p.live = at_speed(1.5);
        p.frame();
        // Speed and effects switched off, then remembered for its equalizer.
        p.songs.remember(Saved { tempo: None, ..saved("a", p.live) }, p.live);
        p.frame();
        assert_eq!(p.songs.store.find(&["a"]).unwrap().tempo, None);
        assert_eq!(p.songs.usual(p.live), at_speed(1.5));
    }

    /// A file that can't be read for now is left as it is, and its songs come back.
    #[test]
    fn songs_in_a_file_that_didnt_read_arent_lost() {
        let dir = std::env::temp_dir().join(format!("ytm-song-sounds-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // A folder in its place can't be read as a file.
        let file = dir.join("song_sounds.json");
        std::fs::create_dir_all(&file).unwrap();
        let mut store = Store::load(&dir);
        store.add(saved("new", at_speed(1.5)));
        store.save();
        assert!(store.changed && file.is_dir());
        std::fs::remove_dir(&file).unwrap();
        std::fs::write(&file, serde_json::to_vec(&[saved("old", at_speed(0.8)), saved("new", at_speed(0.9))]).unwrap()).unwrap();
        store.save();
        let songs = Store::load(&dir).songs;
        assert_eq!(songs, [saved("old", at_speed(0.8)), saved("new", at_speed(1.5))]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn songs_put_back_keep_to_the_limit() {
        let mut store = Store::default();
        (0..KEPT).for_each(|i| store.add(saved(&i.to_string(), at_speed(1.5))));
        let gone = std::mem::take(&mut store.songs).into_iter().enumerate().collect();
        store.add(saved("new", at_speed(0.8)));
        store.put_back(gone);
        assert_eq!(store.songs.len(), KEPT);
        assert!(store.find(&["new"]).is_some());
    }

    #[test]
    fn whats_heard_is_what_the_engine_can_do() {
        let low = Tempo { speed: 1.5, transpose: -12, reverb: 40, ..Tempo::default() };
        assert_eq!(low.heard(true), Tempo { transpose: -5, ..low });
        assert_eq!(Tempo { keep_pitch: false, ..low }.heard(true).transpose, -12);
        let (speed, normal) = (Speed::default(), Speed::default());
        low.heard(true).put_in(&speed);
        assert_eq!((speed.get(), speed.keeps_pitch(), speed.pitch()), (1.5, true, crate::audio::tempo::pitch_ratio(-5)));
        // Switched off, or in a jam.
        low.heard(false).put_in(&speed);
        assert_eq!((speed.get(), speed.pitch()), (normal.get(), normal.pitch()));
        assert_eq!(low.heard(false).reverb, 0);
    }

    #[test]
    fn the_file_keeps_them_and_goes_with_the_last_one() {
        let dir = temp_dir("file");
        let mut store = Store::load(&dir);
        assert!(store.songs.is_empty());
        store.save();
        assert!(!store.file.exists(), "nothing to keep, no file");
        let hall = Sound { tempo: Tempo { reverb: 40, room: RoomSize::BigHall, transpose: -2, ..Tempo::default() }, ..at_speed(1.0) };
        store.add(saved("a", hall));
        store.add(Saved { tempo: None, ..saved("b", Sound::default()) });
        store.save();
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["song_sounds.json"], "no spare left beside it");
        let mut back = Store::load(&dir);
        assert_eq!(back.songs, store.songs);
        back.remove("a");
        back.remove("b");
        back.save();
        assert!(!back.file.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_broken_file_is_kept_aside_and_a_broken_song_costs_only_itself() {
        let dir = temp_dir("broken");
        let file = dir.join("song_sounds.json");
        std::fs::write(&file, b"[{\"id\":").unwrap();
        assert!(Store::load(&dir).songs.is_empty());
        assert!(!file.exists() && dir.join("song_sounds.json.bad").exists());
        let mut wild = serde_json::to_value(saved("a", at_speed(9.0))).unwrap();
        wild["eq"]["gains"][0] = 99.into();
        wild["tempo"]["room"] = "cave".into();
        std::fs::write(&file, serde_json::to_vec(&serde_json::json!([{ "id": "b" }, 7, wild])).unwrap()).unwrap();
        let songs = Store::load(&dir).songs;
        assert_eq!(songs.len(), 1);
        assert_eq!((songs[0].tempo.unwrap().speed, songs[0].tempo.unwrap().room, songs[0].eq.gains[0]), (MAX_SPEED, RoomSize::Room, MAX_DB));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_save_that_fails_is_tried_again() {
        let dir = temp_dir("fails");
        // A folder where the file goes: the write can't replace it.
        std::fs::create_dir_all(dir.join("song_sounds.json").join("in the way")).unwrap();
        let mut store = Store { file: dir.join("song_sounds.json"), ..Store::default() };
        store.add(saved("a", at_speed(1.25)));
        store.save();
        assert!(store.changed);
        std::fs::remove_dir_all(dir.join("song_sounds.json")).unwrap();
        store.save();
        assert!(!store.changed);
        assert_eq!(Store::load(&dir).songs, store.songs);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_songs_saved_longest_ago_go_first_and_undo_keeps_the_order() {
        let mut store = Store::default();
        for i in 0..KEPT + 2 {
            store.add(saved(&i.to_string(), Sound::default()));
        }
        assert_eq!((store.songs.len(), store.songs[0].id.as_str()), (KEPT, "2"));
        store.songs.truncate(3);
        let before = store.songs.clone();
        let mut gone: Vec<_> = ["4", "2"].iter().filter_map(|id| store.remove(id)).collect();
        gone.reverse();
        store.put_back(gone);
        assert_eq!(store.songs, before);
    }
}
