use dbus::arg::{RefArg, Variant};
use dbus::blocking::Connection;
use dbus::channel::{MatchingReceiver, Sender};
use dbus::ffidisp::stdintf::org_freedesktop_dbus::PropertiesPropertiesChanged;
use dbus::message::SignalArgs;
use dbus::Path;
use std::collections::HashMap;
use std::convert::{From, TryFrom, TryInto};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::super::Error;
use crate::{
    LoopStatus, MediaControlEvent, MediaMetadata, MediaPlayback, Playlist, PlatformConfig, TrackListEntry, TrackListId,
};

/// The metadata map MPRIS carries: a mapping from metadata attribute names to values.
pub type MetadataDict = HashMap<String, Variant<Box<dyn RefArg>>>;

/// A handle to OS media controls.
pub struct MediaControls {
    thread: Option<ServiceThreadHandle>,
    dbus_name: String,
    friendly_name: String,
    desktop_entry: Option<String>,
}

struct ServiceThreadHandle {
    event_channel: mpsc::Sender<InternalEvent>,
    thread: JoinHandle<Result<(), Error>>,
}

#[derive(Clone, PartialEq, Debug)]
enum InternalEvent {
    ChangeMetadata(OwnedMetadata, Option<TrackListId>),
    ChangePlayback(MediaPlayback, Instant),
    ChangeVolume(f64),
    ChangeShuffle(bool),
    ChangeLoopStatus(LoopStatus),
    ChangeTrackList(Vec<OwnedTrack>, Option<TrackListId>),
    ChangeCurrentTrack(Option<TrackListId>),
    ChangePlaylists(Vec<OwnedPlaylist>),
    ChangeActivePlaylist(Option<OwnedPlaylist>),
    Seeked(Duration),
    Kill,
}

/// What the object path of an entry of the queue starts with; its id follows.
const TRACK_PATH: &str = "/app/aeri/track/t";

/// The track id a track list reports when no listed row is current.
const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

#[derive(Debug)]
pub struct ServiceState {
    pub metadata: OwnedMetadata,
    pub metadata_dict: MetadataDict,
    /// The current item's identity in the track list, where it has one.
    pub metadata_track: Option<TrackListId>,
    pub playback_status: MediaPlayback,
    // ytm-rs: when `playback_status` was recorded, so MPRIS `Position` advances while
    // playing instead of staying frozen at the last `set_playback` (#735).
    pub playback_at: Instant,
    pub volume: f64,
    pub shuffle: bool,
    pub loop_status: LoopStatus,
    pub tracks: Vec<OwnedTrack>,
    pub current_track: Option<TrackListId>,
    pub playlists: Vec<OwnedPlaylist>,
    pub active_playlist: Option<OwnedPlaylist>,
}

/// One entry of the service's track list.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnedTrack {
    pub id: TrackListId,
    pub metadata: OwnedMetadata,
}

/// What a track-list snapshot changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackListDiff {
    /// The ordered list of identities changed: a row joined, left or moved.
    pub list_changed: bool,
    /// The rows still in the list whose metadata changed.
    pub metadata_changed: Vec<TrackListId>,
}

/// The playlist orderings the service offers.
pub const PLAYLIST_ORDERINGS: [&str; 2] = ["Alphabetical", "User"];

/// One playlist as the service holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedPlaylist {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
}

impl OwnedPlaylist {
    /// The `(Id, Name, Icon)` tuple MPRIS publishes.
    pub fn tuple(&self) -> (Path<'static>, String, String) {
        (playlist_path(&self.id), self.name.clone(), self.icon.clone().unwrap_or_default())
    }
}

/// What a playlist snapshot changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaylistDiff {
    /// Whether the published playlist sequence changed: its count, ids or order.
    /// Clients have no other property through which the list is announced.
    pub count_changed: bool,
    /// The playlists still present whose name or icon changed.
    pub changed: Vec<OwnedPlaylist>,
}

/// The object path of the playlist with `id`.
pub fn playlist_path(id: &str) -> Path<'static> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(id.len() * 2);
    for byte in id.bytes() {
        hex.push(HEX[(byte >> 4) as usize] as char);
        hex.push(HEX[(byte & 0x0f) as usize] as char);
    }
    Path::from(format!("/org/mpris/MediaPlayer2/Playlists/p{hex}"))
}

impl From<&Playlist<'_>> for OwnedPlaylist {
    fn from(playlist: &Playlist<'_>) -> Self {
        Self { id: playlist.id.to_owned(), name: playlist.name.to_owned(), icon: playlist.icon.map(str::to_owned) }
    }
}

impl ServiceState {
    pub fn set_metadata(&mut self, metadata: OwnedMetadata, track_id: Option<TrackListId>) {
        self.metadata_dict = create_metadata_dict(&metadata, track_id);
        self.metadata = metadata;
        self.metadata_track = track_id;
    }

    pub fn get_playback_status(&self) -> &'static str {
        match self.playback_status {
            MediaPlayback::Playing { .. } => "Playing",
            MediaPlayback::Paused { .. } => "Paused",
            MediaPlayback::Stopped => "Stopped",
        }
    }

    // ytm-rs: compute the current playback position at `now`, advancing while playing
    // (clamped to `mpris:length` per the MPRIS spec) and staying fixed while paused (#735).
    pub fn position_at(&self, now: Instant) -> Duration {
        match self.playback_status {
            MediaPlayback::Playing {
                progress: Some(progress),
            } => {
                let pos = progress
                    .0
                    .saturating_add(now.saturating_duration_since(self.playback_at));
                match self.metadata.duration.and_then(|d| u64::try_from(d).ok()) {
                    Some(len) => pos.min(Duration::from_micros(len)),
                    None => pos,
                }
            }
            MediaPlayback::Paused {
                progress: Some(progress),
            } => progress.0,
            MediaPlayback::Playing { progress: None }
            | MediaPlayback::Paused { progress: None }
            | MediaPlayback::Stopped => Duration::ZERO,
        }
    }

    pub fn position_micros_at(&self, now: Instant) -> i64 {
        self.position_at(now)
            .as_micros()
            .try_into()
            .unwrap_or(i64::MAX)
    }

    /// The service's copy of a track-list snapshot, and the change it made.
    pub fn replace_track_list(&mut self, tracks: Vec<OwnedTrack>, current: Option<TrackListId>) -> TrackListDiff {
        let old_ids: Vec<TrackListId> = self.tracks.iter().map(|track| track.id).collect();
        let new_ids: Vec<TrackListId> = tracks.iter().map(|track| track.id).collect();
        let old: HashMap<TrackListId, &OwnedMetadata> = self.tracks.iter().map(|track| (track.id, &track.metadata)).collect();
        let metadata_changed = tracks
            .iter()
            .filter(|track| matches!(old.get(&track.id), Some(metadata) if **metadata != track.metadata))
            .map(|track| track.id)
            .collect();
        let list_changed = old_ids != new_ids;

        self.tracks = tracks;
        self.set_current_track(current);

        TrackListDiff { list_changed, metadata_changed }
    }

    /// The current track-list entry, without changing the list.
    pub fn set_current_track(&mut self, current: Option<TrackListId>) {
        self.current_track = current;
    }

    /// Every track-list identity, in the list's order.
    pub fn track_ids(&self) -> Vec<TrackListId> {
        self.tracks.iter().map(|track| track.id).collect()
    }

    /// The service's entry for `id`.
    pub fn track(&self, id: TrackListId) -> Option<&OwnedTrack> {
        self.tracks.iter().find(|track| track.id == id)
    }

    /// The identity whose object path is `path`, when that path is one of the list's.
    pub fn track_id_for_path(&self, path: &Path) -> Option<TrackListId> {
        let id = path.strip_prefix(TRACK_PATH)?.parse().ok()?;
        self.track(TrackListId(id)).map(|track| track.id)
    }

    /// The object path of `id` in the track list.
    pub fn track_path(id: TrackListId) -> Path<'static> {
        Path::from(format!("{TRACK_PATH}{}", id.0))
    }

    /// The current entry's path, or `NoTrack` when no listed entry is current.
    pub fn current_track_path(&self) -> Path<'static> {
        self.current_track
            .filter(|id| self.track(*id).is_some())
            .map_or_else(|| Path::from(NO_TRACK), Self::track_path)
    }

    /// The metadata of `track` as the track list publishes it.
    pub fn track_metadata(track: &OwnedTrack) -> MetadataDict {
        create_metadata_dict(&track.metadata, Some(track.id))
    }

    /// The service's copy of a playlist snapshot, and the change it made.
    pub fn replace_playlists(&mut self, playlists: Vec<OwnedPlaylist>) -> PlaylistDiff {
        let count_changed = !self
            .playlists
            .iter()
            .map(|playlist| &playlist.id)
            .eq(playlists.iter().map(|playlist| &playlist.id));
        let old: HashMap<&str, &OwnedPlaylist> = self.playlists.iter().map(|playlist| (playlist.id.as_str(), playlist)).collect();
        let changed = playlists
            .iter()
            .filter(|playlist| {
                matches!(old.get(playlist.id.as_str()), Some(old) if old.name != playlist.name || old.icon != playlist.icon)
            })
            .cloned()
            .collect();

        self.playlists = playlists;
        PlaylistDiff { count_changed, changed }
    }

    /// The active playlist, without replacing the list.
    pub fn set_active_playlist(&mut self, active: Option<OwnedPlaylist>) {
        self.active_playlist = active;
    }

    /// How many playlists are published.
    pub fn playlist_count(&self) -> u32 {
        u32::try_from(self.playlists.len()).unwrap_or(u32::MAX)
    }

    /// The playlists in `order`, reversed when asked, from `index` for at most
    /// `max_count` entries.
    pub fn playlists_page(&self, index: u32, max_count: u32, order: &str, reverse: bool) -> Vec<(Path<'static>, String, String)> {
        let mut ordered: Vec<&OwnedPlaylist> = self.playlists.iter().collect();
        if order == "Alphabetical" {
            ordered.sort_by_key(|playlist| playlist.name.to_lowercase());
        }
        if reverse {
            ordered.reverse();
        }
        ordered
            .into_iter()
            .skip(index as usize)
            .take(max_count as usize)
            .map(OwnedPlaylist::tuple)
            .collect()
    }

    /// The `ActivePlaylist` value: validity and the `(Id, Name, Icon)` tuple.
    pub fn active_playlist_value(&self) -> (bool, (Path<'static>, String, String)) {
        match &self.active_playlist {
            Some(playlist) => (true, playlist.tuple()),
            None => (false, (Path::default(), String::new(), String::new())),
        }
    }
}

enum TrackListOutput {
    Replaced { tracks: Vec<Path<'static>>, current: Path<'static> },
    MetadataChanged(Path<'static>, MetadataDict),
}

pub fn create_metadata_dict(metadata: &OwnedMetadata, track_id: Option<TrackListId>) -> MetadataDict {
    let mut dict = HashMap::<String, Variant<Box<dyn RefArg>>>::new();

    let mut insert = |k: &str, v| dict.insert(k.to_string(), Variant(v));

    let OwnedMetadata {
        ref title,
        ref album,
        ref artist,
        ref cover_url,
        ref duration,
    } = metadata;

    let path = track_id.map_or_else(Path::default, ServiceState::track_path);

    // MPRIS
    insert("mpris:trackid", Box::new(path));

    if let Some(length) = duration {
        insert("mpris:length", Box::new(*length));
    }
    if let Some(cover_url) = cover_url {
        insert("mpris:artUrl", Box::new(cover_url.clone()));
    }

    // Xesam
    if let Some(title) = title {
        insert("xesam:title", Box::new(title.clone()));
    }
    if let Some(artist) = artist {
        insert("xesam:artist", Box::new(vec![artist.clone()]));
    }
    if let Some(album) = album {
        insert("xesam:album", Box::new(album.clone()));
    }

    dict
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct OwnedMetadata {
    pub title: Option<String>,
    pub album: Option<String>,
    pub artist: Option<String>,
    pub cover_url: Option<String>,
    pub duration: Option<i64>,
}

impl From<&MediaMetadata<'_>> for OwnedMetadata {
    fn from(other: &MediaMetadata) -> Self {
        OwnedMetadata {
            title: other.title.map(|s| s.to_string()),
            artist: other.artist.map(|s| s.to_string()),
            album: other.album.map(|s| s.to_string()),
            cover_url: other.cover_url.map(|s| s.to_string()),
            // TODO: This should probably not have an unwrap
            duration: other.duration.map(|d| d.as_micros().try_into().unwrap()),
        }
    }
}

impl From<MediaMetadata<'_>> for OwnedMetadata {
    fn from(other: MediaMetadata) -> Self {
        Self::from(&other)
    }
}

impl MediaControls {
    /// Create media controls with the specified config.
    pub fn new(config: PlatformConfig) -> Result<Self, Error> {
        let PlatformConfig {
            dbus_name,
            display_name,
            desktop_entry,
            ..
        } = config;

        Ok(Self {
            thread: None,
            dbus_name: dbus_name.to_string(),
            friendly_name: display_name.to_string(),
            desktop_entry: desktop_entry.map(str::to_string),
        })
    }

    /// Attach the media control events to a handler.
    pub fn attach<F>(&mut self, event_handler: F) -> Result<(), Error>
    where
        F: Fn(MediaControlEvent) + Send + 'static,
    {
        self.detach()?;

        let dbus_name = self.dbus_name.clone();
        let friendly_name = self.friendly_name.clone();
        let desktop_entry = self.desktop_entry.clone();
        let (event_channel, rx) = mpsc::channel();

        // Check if the connection can be created BEFORE spawning the new thread
        let conn = Connection::new_session()?;
        let name = format!("org.mpris.MediaPlayer2.{}", dbus_name);
        conn.request_name(name, false, true, false)?;

        self.thread = Some(ServiceThreadHandle {
            event_channel,
            thread: thread::spawn(move || run_service(conn, friendly_name, desktop_entry, event_handler, rx)),
        });
        Ok(())
    }

    /// Detach the event handler.
    pub fn detach(&mut self) -> Result<(), Error> {
        if let Some(ServiceThreadHandle {
            event_channel,
            thread,
        }) = self.thread.take()
        {
            // We don't care about the result of this event, since we immedieately
            // check if the thread has panicked on the next line.
            event_channel.send(InternalEvent::Kill).ok();
            // One error in case the thread panics, and the other one in case the
            // thread has returned an error.
            thread.join().map_err(|_| Error::ThreadPanicked)??;
        }
        Ok(())
    }

    /// Set the current playback status.
    pub fn set_playback(&mut self, playback: MediaPlayback) -> Result<(), Error> {
        self.send_internal_event(InternalEvent::ChangePlayback(playback, Instant::now()))
    }

    /// Set the metadata of the currently playing media item.
    pub fn set_metadata(&mut self, metadata: MediaMetadata) -> Result<(), Error> {
        let track_id = metadata.track_id;
        self.send_internal_event(InternalEvent::ChangeMetadata(metadata.into(), track_id))
    }

    /// Set the track list and which of its entries is current.
    pub fn set_track_list(&mut self, entries: &[TrackListEntry<'_>], current: Option<TrackListId>) -> Result<(), Error> {
        let tracks = entries
            .iter()
            .map(|entry| OwnedTrack { id: entry.id(), metadata: entry.metadata().into() })
            .collect();

        self.send_internal_event(InternalEvent::ChangeTrackList(tracks, current))
    }

    /// Set which track-list entry is current, without replacing the list.
    pub fn set_track_list_current(&mut self, current: Option<TrackListId>) -> Result<(), Error> {
        self.send_internal_event(InternalEvent::ChangeCurrentTrack(current))
    }

    /// Set the playlists the Playlists interface publishes.
    pub fn set_playlists(&mut self, playlists: &[Playlist<'_>]) -> Result<(), Error> {
        let playlists = playlists.iter().map(OwnedPlaylist::from).collect();
        self.send_internal_event(InternalEvent::ChangePlaylists(playlists))
    }

    /// Set the playlist the Playlists interface reports as active.
    pub fn set_active_playlist(&mut self, active: Option<&Playlist<'_>>) -> Result<(), Error> {
        self.send_internal_event(InternalEvent::ChangeActivePlaylist(active.map(OwnedPlaylist::from)))
    }

    /// Set the volume level (0.0-1.0) (Only available on MPRIS)
    pub fn set_volume(&mut self, volume: f64) -> Result<(), Error> {
        self.send_internal_event(InternalEvent::ChangeVolume(volume))
    }

    /// ytm-rs: whether shuffle is on (MPRIS's `Shuffle`). (Only available on MPRIS)
    pub fn set_shuffle(&mut self, shuffle: bool) -> Result<(), Error> {
        self.send_internal_event(InternalEvent::ChangeShuffle(shuffle))
    }

    /// ytm-rs: what repeats (MPRIS's `LoopStatus`). (Only available on MPRIS)
    pub fn set_loop_status(&mut self, loop_status: LoopStatus) -> Result<(), Error> {
        self.send_internal_event(InternalEvent::ChangeLoopStatus(loop_status))
    }

    /// ytm-rs: the position jumped (a seek, a skip, a stall), for MPRIS's `Seeked`. Media
    /// widgets count on from the last position they had, so they'd stay wrong without
    /// it. Send it after `set_playback` with the new position. (Only available on MPRIS)
    pub fn seeked(&mut self, position: Duration) -> Result<(), Error> {
        self.send_internal_event(InternalEvent::Seeked(position))
    }

    fn send_internal_event(&mut self, event: InternalEvent) -> Result<(), Error> {
        let thread = &self.thread.as_ref().ok_or(Error::ThreadNotRunning)?;
        thread
            .event_channel
            .send(event)
            .map_err(|_| Error::ThreadPanicked)
    }
}

fn run_service<F>(
    conn: Connection,
    friendly_name: String,
    desktop_entry: Option<String>,
    event_handler: F,
    event_channel: mpsc::Receiver<InternalEvent>,
) -> Result<(), Error>
where
    F: Fn(MediaControlEvent) + Send + 'static,
{
    let state = Arc::new(Mutex::new(ServiceState {
        metadata: Default::default(),
        metadata_dict: create_metadata_dict(&Default::default(), None),
        metadata_track: None,
        playback_status: MediaPlayback::Stopped,
        playback_at: Instant::now(),
        volume: 1.0,
        shuffle: false,
        loop_status: LoopStatus::None,
        tracks: Vec::new(),
        current_track: None,
        playlists: Vec::new(),
        active_playlist: None,
    }));
    let event_handler = Arc::new(Mutex::new(event_handler));

    let (mut cr, signals) = super::interfaces::register_methods(&state, &event_handler, friendly_name, desktop_entry);

    conn.start_receive(
        dbus::message::MatchRule::new_method_call(),
        Box::new(move |msg, conn| {
            cr.handle_message(msg, conn).unwrap();
            true
        }),
    );

    // ytm-rs: this loop used to take one change, then wait up to a second for a method
    // call, so the OS heard about changes once a second, and a song change (several of
    // them) seconds late (#144). Now method calls are answered as they come, and all the
    // changes waiting go out together.
    loop {
        while conn.process(Duration::ZERO)? {}
        let first = match event_channel.recv_timeout(Duration::from_millis(20)) {
            Ok(event) => event,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };

        let mut changed_properties = HashMap::new();
        let mut seeked = None;
        let mut track_list_updates = Vec::new();
        let mut playlist_properties: HashMap<String, Variant<Box<dyn RefArg>>> = HashMap::new();
        let mut playlist_changed = Vec::new();

        for event in std::iter::once(first).chain(event_channel.try_iter()) {
            let mut state = state.lock().unwrap();
            match event {
                InternalEvent::Kill => return Ok(()),
                InternalEvent::ChangeMetadata(metadata, track_id) => {
                    state.set_metadata(metadata, track_id);
                    changed_properties.insert(
                        "Metadata".to_owned(),
                        Variant(state.metadata_dict.box_clone()),
                    );
                }
                InternalEvent::ChangePlayback(playback, at) => {
                    state.playback_status = playback;
                    state.playback_at = at;
                    changed_properties.insert(
                        "PlaybackStatus".to_owned(),
                        Variant(Box::new(state.get_playback_status().to_string())),
                    );
                }
                InternalEvent::ChangeVolume(volume) => {
                    state.volume = volume;
                    changed_properties.insert("Volume".to_owned(), Variant(Box::new(volume)));
                }
                // ytm-rs: shuffle and repeat, which media widgets can also set (see
                // interfaces.rs), go out as they change like the rest.
                InternalEvent::ChangeShuffle(shuffle) => {
                    state.shuffle = shuffle;
                    changed_properties.insert("Shuffle".to_owned(), Variant(Box::new(shuffle)));
                }
                InternalEvent::ChangeLoopStatus(loop_status) => {
                    state.loop_status = loop_status;
                    changed_properties.insert(
                        "LoopStatus".to_owned(),
                        Variant(Box::new(loop_status.as_str().to_string())),
                    );
                }
                InternalEvent::ChangeTrackList(tracks, current) => {
                    let diff = state.replace_track_list(tracks, current);
                    for id in diff.metadata_changed {
                        if let Some(track) = state.track(id) {
                            track_list_updates.push(TrackListOutput::MetadataChanged(
                                ServiceState::track_path(id),
                                ServiceState::track_metadata(track),
                            ));
                        }
                    }
                    if diff.list_changed {
                        track_list_updates.push(TrackListOutput::Replaced {
                            tracks: state.track_ids().into_iter().map(ServiceState::track_path).collect(),
                            current: state.current_track_path(),
                        });
                    }
                }
                InternalEvent::ChangeCurrentTrack(current) => state.set_current_track(current),
                InternalEvent::ChangePlaylists(playlists) => {
                    let diff = state.replace_playlists(playlists);
                    if diff.count_changed {
                        playlist_properties.insert(
                            "PlaylistCount".to_owned(),
                            Variant(Box::new(state.playlist_count())),
                        );
                    }
                    playlist_changed.extend(diff.changed.into_iter().map(|playlist| playlist.tuple()));
                }
                InternalEvent::ChangeActivePlaylist(active) => {
                    if state.active_playlist != active {
                        state.set_active_playlist(active);
                        playlist_properties.insert(
                            "ActivePlaylist".to_owned(),
                            Variant(Box::new(state.active_playlist_value())),
                        );
                    }
                }
                InternalEvent::Seeked(position) => seeked = Some(position),
            }
        }

        let path = Path::new("/org/mpris/MediaPlayer2").unwrap();
        // ytm-rs: nothing but a `Seeked` in this batch: no empty PropertiesChanged.
        if !changed_properties.is_empty() {
            let properties_changed = PropertiesPropertiesChanged {
                interface_name: "org.mpris.MediaPlayer2.Player".to_owned(),
                changed_properties,
                invalidated_properties: Vec::new(),
            };
            conn.send(properties_changed.to_emit_message(&path)).ok();
        }
        for update in track_list_updates {
            match update {
                TrackListOutput::Replaced { tracks, current } => {
                    let properties_changed = PropertiesPropertiesChanged {
                        interface_name: "org.mpris.MediaPlayer2.TrackList".to_owned(),
                        changed_properties: HashMap::new(),
                        invalidated_properties: vec!["Tracks".to_owned()],
                    };
                    conn.send(properties_changed.to_emit_message(&path)).ok();
                    conn.send((signals.track_list_replaced)(&path, &(tracks, current))).ok();
                }
                TrackListOutput::MetadataChanged(id, metadata) => {
                    conn.send((signals.track_metadata_changed)(&path, &(id, metadata))).ok();
                }
            }
        }
        if !playlist_properties.is_empty() {
            let properties_changed = PropertiesPropertiesChanged {
                interface_name: "org.mpris.MediaPlayer2.Playlists".to_owned(),
                changed_properties: playlist_properties,
                invalidated_properties: Vec::new(),
            };
            conn.send(properties_changed.to_emit_message(&path)).ok();
        }
        for playlist in playlist_changed {
            conn.send((signals.playlist_changed)(&path, &(playlist,))).ok();
        }
        // ytm-rs: after the new position, so a widget that reads Position on `Seeked` gets
        // it. In microseconds, as MPRIS has it.
        if let Some(position) = seeked {
            let micros: i64 = position.as_micros().try_into().unwrap_or(i64::MAX);
            conn.send((signals.seeked)(&path, &(micros,))).ok();
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MediaPosition;

    fn state_with(
        playback_status: MediaPlayback,
        playback_at: Instant,
        duration: Option<Duration>,
    ) -> ServiceState {
        let metadata = OwnedMetadata {
            duration: duration.map(|d| d.as_micros().try_into().unwrap()),
            ..Default::default()
        };
        ServiceState {
            metadata_dict: create_metadata_dict(&metadata, None),
            metadata,
            metadata_track: None,
            playback_status,
            playback_at,
            volume: 1.0,
            shuffle: false,
            loop_status: LoopStatus::None,
            tracks: Vec::new(),
            current_track: None,
            playlists: Vec::new(),
            active_playlist: None,
        }
    }

    fn track(id: u64, title: &str) -> OwnedTrack {
        OwnedTrack {
            id: TrackListId(id),
            metadata: OwnedMetadata { title: Some(title.to_owned()), ..Default::default() },
        }
    }

    fn playlist(id: &str, name: &str, icon: Option<&str>) -> OwnedPlaylist {
        OwnedPlaylist { id: id.to_owned(), name: name.to_owned(), icon: icon.map(str::to_owned) }
    }

    #[test]
    fn playing_advances_with_elapsed_time() {
        let t = Instant::now();
        let state = state_with(
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_secs(10))),
            },
            t,
            Some(Duration::from_secs(180)),
        );
        assert_eq!(
            state.position_at(t + Duration::from_millis(2_500)),
            Duration::from_millis(12_500)
        );
        assert_eq!(
            state.position_micros_at(t + Duration::from_millis(2_500)),
            12_500_000
        );
    }

    #[test]
    fn playing_clamps_to_metadata_duration_when_set() {
        let t = Instant::now();
        let bounded = state_with(
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_secs(175))),
            },
            t,
            Some(Duration::from_secs(180)),
        );
        assert_eq!(
            bounded.position_at(t + Duration::from_secs(20)),
            Duration::from_secs(180)
        );

        let unbounded = state_with(
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_secs(175))),
            },
            t,
            None,
        );
        assert_eq!(
            unbounded.position_at(t + Duration::from_secs(20)),
            Duration::from_secs(195)
        );
    }

    #[test]
    fn paused_stays_fixed_as_time_passes() {
        let t = Instant::now();
        let state = state_with(
            MediaPlayback::Paused {
                progress: Some(MediaPosition(Duration::from_secs(42))),
            },
            t,
            Some(Duration::from_secs(180)),
        );
        assert_eq!(
            state.position_at(t + Duration::from_secs(30)),
            Duration::from_secs(42)
        );
    }

    #[test]
    fn stopped_or_no_progress_returns_zero() {
        let t = Instant::now();
        for playback in [
            MediaPlayback::Stopped,
            MediaPlayback::Playing { progress: None },
            MediaPlayback::Paused { progress: None },
        ] {
            let state = state_with(playback, t, Some(Duration::from_secs(180)));
            assert_eq!(state.position_at(t + Duration::from_secs(10)), Duration::ZERO);
            assert_eq!(state.position_micros_at(t + Duration::from_secs(10)), 0);
        }
    }

    #[test]
    fn now_before_playback_at_saturates_to_base_progress() {
        let t = Instant::now();
        let later = t + Duration::from_secs(5);
        let state = state_with(
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_secs(10))),
            },
            later,
            Some(Duration::from_secs(180)),
        );
        assert_eq!(state.position_at(t), Duration::from_secs(10));
    }

    #[test]
    fn track_paths_carry_their_identity() {
        assert_eq!(
            &*ServiceState::track_path(TrackListId(42)),
            "/app/aeri/track/t42"
        );
    }

    #[test]
    fn a_track_lists_its_own_id_in_metadata() {
        let track = track(7, "A song");
        let dict = ServiceState::track_metadata(&track);
        assert_eq!(
            dict.get("mpris:trackid").and_then(|value| value.0.as_str()),
            Some("/app/aeri/track/t7")
        );
    }

    #[test]
    fn a_track_is_looked_up_by_its_path() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        state.replace_track_list(vec![track(1, "A"), track(2, "B")], None);

        assert_eq!(state.track_id_for_path(&ServiceState::track_path(TrackListId(2))), Some(TrackListId(2)));
        assert_eq!(state.track_id_for_path(&ServiceState::track_path(TrackListId(3))), None);
        assert_eq!(state.track_id_for_path(&Path::from("/app/aeri/track/t1x")), None);
        assert_eq!(state.track_id_for_path(&Path::from("/org/mpris/MediaPlayer2/TrackList/t2")), None);
    }

    #[test]
    fn a_list_change_is_reported_as_a_replacement() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        state.replace_track_list(vec![track(1, "A"), track(2, "B")], Some(TrackListId(1)));

        let diff = state.replace_track_list(vec![track(2, "B"), track(1, "A")], Some(TrackListId(1)));
        assert!(diff.list_changed);
        assert!(diff.metadata_changed.is_empty());
        assert_eq!(state.track_ids(), vec![TrackListId(2), TrackListId(1)]);
    }

    #[test]
    fn a_metadata_change_is_reported_for_its_row_only() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        state.replace_track_list(vec![track(1, "A"), track(2, "B")], Some(TrackListId(1)));

        let diff = state.replace_track_list(vec![track(1, "A"), track(2, "B renamed")], Some(TrackListId(1)));
        assert!(!diff.list_changed);
        assert_eq!(diff.metadata_changed, vec![TrackListId(2)]);
    }

    #[test]
    fn a_removed_row_is_not_a_metadata_change() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        state.replace_track_list(vec![track(1, "A"), track(2, "B")], Some(TrackListId(1)));

        let diff = state.replace_track_list(vec![track(1, "A")], Some(TrackListId(1)));
        assert!(diff.list_changed);
        assert!(diff.metadata_changed.is_empty());
    }

    #[test]
    fn a_current_row_change_is_not_a_track_list_change() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        let tracks = vec![track(1, "A"), track(2, "B")];
        state.replace_track_list(tracks.clone(), Some(TrackListId(1)));

        let diff = state.replace_track_list(tracks, Some(TrackListId(2)));
        assert!(!diff.list_changed);
        assert!(diff.metadata_changed.is_empty());
        assert_eq!(state.current_track_path(), ServiceState::track_path(TrackListId(2)));
    }

    #[test]
    fn the_current_path_is_no_track_when_the_current_row_is_not_listed() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        state.replace_track_list(vec![track(1, "A")], Some(TrackListId(2)));

        assert_eq!(&*state.current_track_path(), "/org/mpris/MediaPlayer2/TrackList/NoTrack");
    }

    #[test]
    fn playlist_paths_encode_their_identity() {
        assert_eq!(
            &*playlist_path("PL-1"),
            "/org/mpris/MediaPlayer2/Playlists/p504c2d31"
        );
        assert_ne!(playlist_path("PL-1"), playlist_path("PL-2"));
    }

    #[test]
    fn playlists_keep_the_requested_order_and_page() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        assert!(PLAYLIST_ORDERINGS.contains(&"User"));
        state.replace_playlists(vec![playlist("PLb", "Beta", None), playlist("PLa", "Alpha", None), playlist("PLc", "Charlie", None)]);
        let names = |page: Vec<(Path<'static>, String, String)>| page.into_iter().map(|(_, name, _)| name).collect::<Vec<_>>();

        assert_eq!(names(state.playlists_page(0, 10, "User", false)), ["Beta", "Alpha", "Charlie"]);
        assert_eq!(names(state.playlists_page(0, 10, "Alphabetical", false)), ["Alpha", "Beta", "Charlie"]);
        assert_eq!(names(state.playlists_page(0, 10, "Alphabetical", true)), ["Charlie", "Beta", "Alpha"]);
        assert_eq!(names(state.playlists_page(1, 1, "Alphabetical", false)), ["Beta"]);
        assert!(state.playlists_page(0, 10, "Unknown", false).len() == 3);
    }

    #[test]
    fn a_playlist_change_reports_count_and_changed_metadata() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        let first = state.replace_playlists(vec![playlist("PLa", "Alpha", None), playlist("PLb", "Beta", None)]);
        assert!(first.count_changed);
        assert!(first.changed.is_empty());

        let same = state.replace_playlists(vec![playlist("PLa", "Alpha", None), playlist("PLb", "Beta", None)]);
        assert!(!same.count_changed);
        assert!(same.changed.is_empty());

        let renamed = state.replace_playlists(vec![playlist("PLa", "Alpha", None), playlist("PLb", "Beta renamed", Some("icon"))]);
        assert!(!renamed.count_changed);
        assert_eq!(renamed.changed, vec![playlist("PLb", "Beta renamed", Some("icon"))]);

        let removed = state.replace_playlists(vec![playlist("PLa", "Alpha", None)]);
        assert!(removed.count_changed);
        assert!(removed.changed.is_empty());
    }

    #[test]
    fn a_playlist_list_change_is_reported_even_when_the_count_is_unchanged() {
        let snapshots: Vec<Vec<OwnedPlaylist>> = vec![
            Vec::new(),
            vec![playlist("A", "Alpha", None)],
            vec![playlist("A", "Alpha", None), playlist("B", "Beta", None)],
            vec![playlist("B", "Beta", None), playlist("A", "Alpha", None)],
            vec![playlist("A", "Same", None), playlist("B", "Same", None)],
            vec![playlist("B", "Same", None), playlist("A", "Same", None)],
            vec![playlist("A", "Alpha", None), playlist("C", "Gamma", None)],
            vec![playlist("C", "Gamma", None), playlist("B", "Beta", None)],
            vec![playlist("A", "Alpha renamed", None), playlist("B", "Beta", None)],
            vec![playlist("B", "Beta renamed", None), playlist("A", "Alpha", None)],
            vec![playlist("A", "Alpha", Some("icon")), playlist("B", "Beta", None)],
            vec![playlist("A", "Alpha", Some("other icon")), playlist("B", "Beta", None)],
            vec![playlist("A", "Alpha", Some("icon")), playlist("B", "Beta", Some("icon"))],
            vec![playlist("A", "Alpha renamed", Some("icon")), playlist("B", "Beta", None)],
            vec![playlist("B", "Beta renamed", None)],
            vec![playlist("A", "Alpha", None), playlist("B", "Beta", None), playlist("C", "Gamma", None)],
            vec![
                playlist("A", "Alpha", None),
                playlist("B", "Beta", None),
                playlist("C", "Gamma", None),
                playlist("D", "Delta", None),
            ],
            vec![
                playlist("B", "Beta", None),
                playlist("A", "Alpha", None),
                playlist("D", "Delta", None),
                playlist("C", "Gamma", None),
            ],
            vec![
                playlist("B", "Beta renamed", None),
                playlist("A", "Alpha", None),
                playlist("C", "Gamma", Some("icon")),
                playlist("E", "Epsilon", None),
            ],
        ];
        let ids = |playlists: &[OwnedPlaylist]| playlists.iter().map(|playlist| playlist.id.clone()).collect::<Vec<_>>();
        let tuples = |playlists: &[OwnedPlaylist]| playlists.iter().map(OwnedPlaylist::tuple).collect::<Vec<_>>();
        let page = |state: &ServiceState| state.playlists_page(0, u32::MAX, "User", false);

        for before in &snapshots {
            for after in &snapshots {
                let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
                state.replace_playlists(before.clone());
                let diff = state.replace_playlists(after.clone());

                let list_changed = ids(before) != ids(after);
                let changed: Vec<OwnedPlaylist> = after
                    .iter()
                    .filter(|playlist| {
                        before
                            .iter()
                            .any(|old| old.id == playlist.id && (old.name != playlist.name || old.icon != playlist.icon))
                    })
                    .cloned()
                    .collect();

                let context = format!("{before:?} -> {after:?}");
                assert_eq!(diff.count_changed, list_changed, "{context}");
                assert_eq!(diff.changed, changed, "{context}");
                assert_eq!(page(&state), tuples(after), "{context}");
                assert_eq!(state.playlist_count() as usize, after.len(), "{context}");

                let mut client = tuples(before);
                if diff.count_changed {
                    client = page(&state);
                }
                for playlist in &diff.changed {
                    if let Some(slot) = client.iter_mut().find(|entry| entry.0 == playlist_path(&playlist.id)) {
                        *slot = playlist.tuple();
                    }
                }
                assert_eq!(client, page(&state), "{context}: a client waiting for playlist signals stays stale");
            }
        }
    }

    #[test]
    fn an_active_playlist_is_valid_only_while_one_is_set() {
        let mut state = state_with(MediaPlayback::Stopped, Instant::now(), None);
        assert!(!state.active_playlist_value().0);

        state.set_active_playlist(Some(playlist("PLa", "Alpha", Some("icon"))));
        assert_eq!(state.active_playlist_value(), (true, (playlist_path("PLa"), "Alpha".to_owned(), "icon".to_owned())));

        state.set_active_playlist(None);
        assert!(!state.active_playlist_value().0);
    }
}
