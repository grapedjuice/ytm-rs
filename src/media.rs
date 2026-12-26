//! OS media integration (Windows SMTC / MPRIS / macOS Now Playing) via souvlaki,
//! plus the previous / play-pause / next buttons on the Windows taskbar thumbnail.

#[cfg(windows)]
mod thumbbar;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use souvlaki::{LoopStatus, MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, Playlist, SeekDirection, TrackListId};

use crate::model::{Card, Target};
use crate::ui::Repeat;
use crate::ui::{Entry, EntryId};

/// How far a seek from the OS without an amount of its own goes (fast forward and rewind).
const SEEK_STEP: Duration = Duration::from_secs(10);

/// How far the position may wander while playing from where the OS has it before it's
/// sent again.
const DRIFT: Duration = Duration::from_secs(1);

/// How long the volume has to stay put before it's reported, so a slider drag, here or
/// in the OS's own, sends only where it ends: otherwise the OS's slider would jump back
/// to a value from mid-drag.
const VOLUME_SETTLE: Duration = Duration::from_millis(500);

/// Linux and the BSDs, where souvlaki goes through MPRIS.
pub const MPRIS: bool = cfg!(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))));

/// Play and pause from the OS's media controls go straight to the player, the way psst,
/// spotify-player and festival handle souvlaki's events, rather than waiting for a frame
/// of the window: one that's covered or in the tray can be held back for up to a second
/// (Xwayland under GNOME, #144). Only while the plain player is what they'd reach anyway.
#[derive(Clone)]
pub struct Direct {
    audio: crate::audio::AudioHandle,
    open: Arc<AtomicBool>,
}

impl Direct {
    pub fn new(audio: crate::audio::AudioHandle) -> Self {
        Self { audio, open: Arc::new(AtomicBool::new(false)) }
    }

    /// Whether play and pause are only the player's now: something is queued and loaded,
    /// and this isn't a guest's end of a jam (whose host plays). Kept up by the UI.
    pub fn set_open(&self, open: bool) {
        self.open.store(open, Ordering::Relaxed);
    }

    /// Handles `ev` if it's play or pause and those are the player's: whether it did.
    fn handle(&self, ev: &MediaControlEvent) -> bool {
        use crate::audio::AudioCmd;
        if !self.open.load(Ordering::Relaxed) {
            return false;
        }
        let cmd = match ev {
            MediaControlEvent::Pause | MediaControlEvent::Stop => AudioCmd::Pause,
            MediaControlEvent::Play => AudioCmd::Resume,
            MediaControlEvent::Toggle if self.audio.status.playing.load(Ordering::Relaxed) => AudioCmd::Pause,
            MediaControlEvent::Toggle => AudioCmd::Resume,
            _ => return false,
        };
        log::debug!("media controls: {ev:?} straight to the player");
        self.audio.send(cmd);
        true
    }
}

pub struct Media {
    /// None while Settings › Window › Media controls is off, or where the OS has none.
    controls: Option<MediaControls>,
    hwnd: Option<*mut std::ffi::c_void>,
    tx: Sender<MediaControlEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
    direct: Direct,
    /// What was last sent, so the per-frame sync only reports changes.
    sent: Option<Sent>,
    /// New metadata went out, which the position has to follow.
    resend: bool,
    /// The play state last shown on the taskbar buttons.
    playing: Option<bool>,
    /// The app's volume, and since when (only MPRIS shows it).
    volume: Option<(f32, Instant)>,
    /// The volume last reported.
    reported: Option<f32>,
    /// The song the OS was last told about.
    track: Option<Track>,
    /// Shuffle and repeat as the OS was last told them (only MPRIS shows them).
    shuffle: Option<bool>,
    repeat: Option<LoopStatus>,
    /// The queue rows last published as the OS's track list, while MPRIS is attached.
    track_list: Option<Vec<PublishedEntry>>,
    /// When its songs were last gone through one by one, and whether they went without covers.
    track_list_seen: (Instant, bool),
    /// The current row last told to the OS's track list.
    track_list_current: Option<EntryId>,
    /// The playlists last published to the OS, while MPRIS is attached.
    playlists: Option<Vec<PublishedPlaylist>>,
    /// The active playlist last told to the OS.
    active_playlist: Option<PublishedPlaylist>,
    #[cfg(windows)]
    thumbbar: Option<Box<std::cell::RefCell<Option<thumbbar::ThumbBar>>>>,
}

impl Media {
    /// The taskbar buttons go in at once; the OS's media controls wait for `set_enabled`.
    pub fn new(
        hwnd: Option<*mut std::ffi::c_void>,
        tx: Sender<MediaControlEvent>,
        direct: Direct,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        #[cfg(windows)]
        let thumbbar = hwnd.and_then(|h| thumbbar::ThumbBar::install(h, tx.clone(), wake.clone()));
        Self {
            controls: None,
            hwnd,
            tx,
            wake,
            direct,
            sent: None,
            resend: false,
            playing: None,
            volume: None,
            reported: None,
            track: None,
            shuffle: None,
            repeat: None,
            track_list: None,
            track_list_seen: (Instant::now(), false),
            track_list_current: None,
            playlists: None,
            active_playlist: None,
            #[cfg(windows)]
            thumbbar,
        }
    }

    /// Settings › Window › Media controls. Off takes the app out of the OS's media controls
    /// (on Windows the overlay beside the volume, which media keys bring up), and the
    /// keyboard's play and pause keys stop reaching it. On puts it back with what's playing.
    pub fn set_enabled(&mut self, on: bool) {
        if on == self.controls.is_some() {
            return;
        }
        if let Some(mut controls) = self.controls.take() {
            // Dropped, they'd stay in the OS's controls (Windows) with the last song showing.
            let _ = controls.set_playback(MediaPlayback::Stopped);
            if let Err(e) = controls.detach() {
                log::warn!("media controls detach failed: {e:?}");
            }
            return;
        }
        self.controls = self.attach();
        // Everything goes out again on the next sync.
        self.sent = None;
        self.reported = None;
        self.shuffle = None;
        self.repeat = None;
        self.track_list = None;
        self.track_list_current = None;
        self.playlists = None;
        self.active_playlist = None;
        self.show();
    }

    fn attach(&self) -> Option<MediaControls> {
        let config = PlatformConfig { display_name: "Aeri", dbus_name: "ytm_rs", desktop_entry: Some("ytm-rs"), hwnd: self.hwnd };
        let mut controls = MediaControls::new(config).map_err(|e| log::warn!("media controls unavailable: {e:?}")).ok()?;
        let (tx, wake, direct) = (self.tx.clone(), self.wake.clone(), self.direct.clone());
        controls
            .attach(move |ev| {
                // Either way the window catches up, to show the new state.
                if !direct.handle(&ev) {
                    let _ = tx.send(ev);
                }
                wake();
            })
            .map_err(|e| log::warn!("media controls attach failed: {e:?}"))
            .ok()?;
        Some(controls)
    }

    /// See `Direct::set_open`.
    pub fn set_direct(&self, open: bool) {
        self.direct.set_open(open);
    }

    pub fn set_track(&mut self, title: &str, artist: &str, album: Option<&str>, cover: Option<&str>, secs: Option<u32>, id: Option<EntryId>) {
        self.track = Some(Track {
            track_id: id.map(|id| TrackListId(id.get())),
            title: title.into(),
            artist: artist.into(),
            album: album.map(Into::into),
            cover: cover.map(Into::into),
            listed: secs.is_some(),
            len: secs.map(|s| Duration::from_secs(s as u64)),
        });
        self.show();
    }

    /// The song's cover as a local file, once downloaded (where the OS can't fetch it).
    pub fn set_cover(&mut self, file: &str) {
        if let Some(t) = &mut self.track {
            t.cover = Some(file.into());
            self.show();
        }
    }

    /// The stream's length for the song, for one listed without a length. A length the
    /// player only falls back to (a music video's, standing in) isn't the song's.
    pub fn sync_length(&mut self, len: Option<Duration>) {
        if let Some(t) = &mut self.track
            && takes_length(t.listed, t.len, len)
        {
            t.len = len;
            self.show();
        }
    }

    fn show(&mut self) {
        if let Some(t) = &self.track
            && let Some(controls) = &mut self.controls
        {
            let _ = controls.set_metadata(MediaMetadata {
                track_id: t.track_id,
                title: Some(&t.title),
                artist: Some(&t.artist),
                album: t.album.as_deref(),
                cover_url: t.cover.as_deref(),
                duration: t.len,
            });
        }
        // Windows puts back the position it had before and macOS drops it: send it again.
        self.resend = true;
    }

    /// A song starts playing at `at`.
    pub fn start(&mut self, at: Duration) {
        self.send(true, at, Instant::now());
    }

    /// Called every frame with the player's state, so pausing or seeking from anywhere (a
    /// headset, the Windows media flyout, a song ending, a SponsorBlock skip) reaches the
    /// OS and the taskbar. The OS moves the position on by itself while playing, so it's
    /// only sent again when that goes wrong. `loading`: a song is starting, and the
    /// player's position is still the last one's.
    pub fn sync(&mut self, playing: bool, loading: bool, pos: Duration) {
        let now = Instant::now();
        // MPRIS widgets count on from the last position by themselves, so a jump goes out
        // with `Seeked`.
        #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
        let jumped = jumped(self.sent.as_ref(), loading, pos, now);
        if let Some(pos) = due(self.sent.as_ref(), self.resend, playing, loading, pos, now) {
            self.send(playing, pos, now);
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if jumped && let Some(controls) = &mut self.controls {
                let _ = controls.seeked(pos);
            }
        }
    }

    fn send(&mut self, playing: bool, pos: Duration, now: Instant) {
        self.resend = false;
        self.sent = Some(Sent { playing, pos, at: now });
        let progress = Some(MediaPosition(pos));
        if let Some(controls) = &mut self.controls {
            let _ = controls.set_playback(if playing { MediaPlayback::Playing { progress } } else { MediaPlayback::Paused { progress } });
        }
        if self.playing == Some(playing) {
            return;
        }
        self.playing = Some(playing);
        #[cfg(windows)]
        if let Some(bar) = self.thumbbar.as_ref().and_then(|c| c.try_borrow_mut().ok()).as_mut().and_then(|b| b.as_mut()) {
            bar.set_playing(playing);
        }
    }

    /// The app's volume (the slider's 0–1), where the OS shows it: only MPRIS does. Gives
    /// how soon to call again while a change settles.
    pub fn sync_volume(&mut self, volume: f32) -> Option<Duration> {
        if !MPRIS {
            return None;
        }
        let now = Instant::now();
        let since = match self.volume {
            Some((v, at)) if v == volume => at,
            _ => self.volume.insert((volume, now)).1,
        };
        let wait = volume_wait(self.reported, volume, since, now)?;
        if !wait.is_zero() {
            return Some(wait);
        }
        self.reported = Some(volume);
        #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
        if let Some(controls) = &mut self.controls {
            let _ = controls.set_volume(volume as f64);
        }
        None
    }

    /// The app's shuffle and repeat, where the OS shows them: only MPRIS does. Each goes
    /// out when it changes.
    pub fn sync_modes(&mut self, shuffle: bool, repeat: Repeat) {
        if !MPRIS {
            return;
        }
        let repeat = loop_status(repeat);
        if self.shuffle.replace(shuffle) != Some(shuffle) {
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if let Some(controls) = &mut self.controls {
                let _ = controls.set_shuffle(shuffle);
            }
        }
        if self.repeat.replace(repeat) != Some(repeat) {
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if let Some(controls) = &mut self.controls {
                let _ = controls.set_loop_status(repeat);
            }
        }
    }

    /// The play queue, where MPRIS shows it as the track list. The queue is compared
    /// with what was last sent, so a frame without a change sends nothing: its rows on
    /// every frame, what's in them (a title that came later) once a second.
    pub fn sync_queue(&mut self, entries: &[Entry], current: Option<EntryId>) {
        if !MPRIS {
            return;
        }
        if self.controls.is_none() {
            self.track_list = None;
            self.track_list_current = None;
            return;
        }
        let (seen, bare) = self.track_list_seen;
        let closely = seen.elapsed() >= Duration::from_secs(1);
        let now_bare = !covers_by_url();
        if closely || bare != now_bare {
            self.track_list_seen = (Instant::now(), now_bare);
        }
        let list_changed = bare != now_bare
            || !self.track_list.as_ref().is_some_and(|published| {
                published.len() == entries.len()
                    && published.iter().zip(entries).all(|(published, entry)| published.id == entry.id && (!closely || published.track == entry.track))
            });
        let current_changed = self.track_list_current != current;
        if !list_changed && !current_changed {
            return;
        }

        self.track_list_current = current;

        if list_changed {
            self.publish_track_list(entries);
        } else {
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if let Some(controls) = &mut self.controls {
                let _ = controls.set_track_list_current(current.map(|id| TrackListId(id.get())));
            }
        }
    }

    fn publish_track_list(&mut self, entries: &[Entry]) {
        #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
        {
            let artists: Vec<String> = entries.iter().map(|entry| entry.track.artist_line()).collect();
            let covers: Vec<Option<String>> = entries.iter().map(|entry| crate::backend::art_url(&entry.track).filter(|_| covers_by_url())).collect();
            let listed: Vec<souvlaki::TrackListEntry> = entries
                .iter()
                .zip(artists.iter().zip(covers.iter()))
                .map(|(entry, (artist, cover))| {
                    souvlaki::TrackListEntry::new(
                        TrackListId(entry.id.get()),
                        MediaMetadata {
                            track_id: None,
                            title: Some(entry.track.title.as_str()),
                            artist: Some(artist.as_str()),
                            album: entry.track.album.as_ref().map(|album| album.name.as_str()),
                            cover_url: cover.as_deref(),
                            duration: entry.track.duration.map(|secs| Duration::from_secs(secs as u64)),
                        },
                    )
                })
                .collect();

            if let Some(controls) = &mut self.controls {
                let _ = controls.set_track_list(&listed, self.track_list_current.map(|id| TrackListId(id.get())));
            }
        }

        self.track_list = Some(entries.iter().map(|entry| PublishedEntry { id: entry.id, track: entry.track.clone() }).collect());
    }

    /// The playlists and active playlist, where MPRIS publishes them, without those in
    /// `hidden`. A frame without a change sends nothing.
    pub fn sync_playlists(&mut self, cards: &[Card], hidden: &[String], active: Option<Playlist<'_>>) {
        if !MPRIS {
            return;
        }
        if self.controls.is_none() {
            self.playlists = None;
            self.active_playlist = None;
            return;
        }
        let active = active.map(|playlist| Playlist { icon: playlist.icon.filter(|_| covers_by_url()), ..playlist });
        let list_changed = self.playlists.as_ref().is_none_or(|published| {
            listed_playlists(cards, hidden).count() != published.len()
                || published.iter().zip(listed_playlists(cards, hidden)).any(|(published, listed)| {
                    published.id != listed.id || published.name != listed.name || published.icon.as_deref() != listed.icon
                })
        });
        let active_changed = match (&self.active_playlist, &active) {
            (None, None) => false,
            (Some(published), Some(active)) => {
                published.id != active.id || published.name != active.name || published.icon.as_deref() != active.icon
            }
            _ => true,
        };
        if !list_changed && !active_changed {
            return;
        }

        if list_changed {
            let listed: Vec<Playlist> = listed_playlists(cards, hidden).collect();
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if let Some(controls) = &mut self.controls {
                let _ = controls.set_playlists(&listed);
            }
            self.playlists = Some(listed.iter().map(PublishedPlaylist::from).collect());
        }
        if active_changed {
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if let Some(controls) = &mut self.controls {
                let _ = controls.set_active_playlist(active.as_ref());
            }
            self.active_playlist = active.as_ref().map(PublishedPlaylist::from);
        }
    }

    /// The OS asked for shuffle: it goes out again on the next sync, changed or not, so a
    /// widget that showed it before the app said no (a jam guest) goes back to what the
    /// app has.
    pub fn resend_shuffle(&mut self) {
        self.shuffle = None;
    }

    /// As `resend_shuffle`, for repeat.
    pub fn resend_repeat(&mut self) {
        self.repeat = None;
    }
}

/// The app's repeat as MPRIS has it: Repeat all repeats the queue, MPRIS's "playlist".
pub fn loop_status(repeat: Repeat) -> LoopStatus {
    match repeat {
        Repeat::Off => LoopStatus::None,
        Repeat::One => LoopStatus::Track,
        Repeat::All => LoopStatus::Playlist,
    }
}

/// The app's repeat for one the OS asked for.
pub fn repeat_from_os(status: LoopStatus) -> Repeat {
    match status {
        LoopStatus::None => Repeat::Off,
        LoopStatus::Track => Repeat::One,
        LoopStatus::Playlist => Repeat::All,
    }
}

/// The song as the OS was told it.
struct Track {
    track_id: Option<TrackListId>,
    title: String,
    artist: String,
    album: Option<String>,
    cover: Option<String>,
    /// The song came with a length, which the OS keeps: the player's can still be the
    /// last song's or a music video's when its stream doesn't say.
    listed: bool,
    len: Option<Duration>,
}

/// One published queue row, as its later snapshot is compared.
struct PublishedEntry {
    id: EntryId,
    track: crate::model::Track,
}

/// One published playlist, as its later snapshot is compared.
struct PublishedPlaylist {
    id: String,
    name: String,
    icon: Option<String>,
}

impl From<&Playlist<'_>> for PublishedPlaylist {
    fn from(playlist: &Playlist<'_>) -> Self {
        Self { id: playlist.id.to_owned(), name: playlist.name.to_owned(), icon: playlist.icon.map(str::to_owned) }
    }
}

/// Whether the OS may have the addresses of the queue's and the playlists' covers. It
/// fetches them itself, past a proxy set in the app (as in `App::show_in_media`).
fn covers_by_url() -> bool {
    !crate::covers::hidden() && matches!(crate::proxy::active(), crate::proxy::Setting::System) && !crate::proxy::dns_active()
}

/// The playlists among `cards`, as the Playlists interface lists them: those in `hidden`
/// are out of sight in the app too.
fn listed_playlists<'a>(cards: &'a [Card], hidden: &'a [String]) -> impl Iterator<Item = Playlist<'a>> {
    let by_url = covers_by_url();
    cards.iter().filter_map(move |card| match &card.target {
        Target::Playlist(id) if hidden.contains(id) => None,
        Target::Playlist(id) => Some(Playlist { id: id.as_str(), name: card.title.as_str(), icon: card.icon_url().filter(|_| by_url) }),
        Target::Album(_) | Target::Artist(_) | Target::Song(_) => None,
    })
}

/// Whether the OS is to take the stream's `len` for a song: only one not `listed` with a
/// length, and when it differs (to the second) from what the OS has.
fn takes_length(listed: bool, shown: Option<Duration>, len: Option<Duration>) -> bool {
    !listed && len.is_some_and(|l| shown.is_none_or(|s| s.as_secs() != l.as_secs()))
}

/// What the OS was told: playing or paused, at `pos`, at `at`.
struct Sent {
    playing: bool,
    pos: Duration,
    at: Instant,
}

impl Sent {
    /// Where the OS has the position by `now`: it counts on while playing.
    fn shown(&self, now: Instant) -> Duration {
        if self.playing { self.pos + now.saturating_duration_since(self.at) } else { self.pos }
    }
}

/// The position to send, if the OS needs telling. `resend`: new metadata went out.
fn due(sent: Option<&Sent>, resend: bool, playing: bool, loading: bool, pos: Duration, now: Instant) -> Option<Duration> {
    // Until the song plays, the OS keeps the position `start` gave it.
    let pos = match sent {
        Some(s) if loading => s.shown(now),
        _ => pos,
    };
    (resend || stale(sent, playing, pos, now)).then_some(pos)
}

/// Whether the OS needs telling: nothing sent yet, play or pause, or a position away
/// from where the OS has it by now (a seek, a stall). Paused, any move is a seek.
fn stale(sent: Option<&Sent>, playing: bool, pos: Duration, now: Instant) -> bool {
    sent.is_none_or(|s| {
        let slack = if s.playing { DRIFT } else { Duration::ZERO };
        s.playing != playing || pos.abs_diff(s.shown(now)) > slack
    })
}

/// Whether `pos` is away from where the song would be by now (a seek, a skip, a stall, a
/// song slow to start), not the song going on: what MPRIS's `Seeked` is for. Not while
/// a song is loading, when the player's position is still the last one's.
#[cfg(any(test, all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android")))))]
fn jumped(sent: Option<&Sent>, loading: bool, pos: Duration, now: Instant) -> bool {
    !loading && sent.is_some_and(|s| pos.abs_diff(s.shown(now)) > DRIFT)
}

/// How long until `volume`, unchanged `since`, is to be reported (zero: now). `None` if
/// the OS has it already.
fn volume_wait(reported: Option<f32>, volume: f32, since: Instant, now: Instant) -> Option<Duration> {
    (reported != Some(volume)).then(|| VOLUME_SETTLE.saturating_sub(now.saturating_duration_since(since)))
}

/// Where a seek from the OS lands: at a position, or by an amount from `pos`, kept
/// within the song's `len`. `None` for other events.
pub fn seek_target(ev: &MediaControlEvent, pos: Duration, len: Duration) -> Option<Duration> {
    let by = |dir, step| match dir {
        SeekDirection::Forward => pos.saturating_add(step),
        SeekDirection::Backward => pos.saturating_sub(step),
    };
    let to = match *ev {
        MediaControlEvent::SetPosition(MediaPosition(at)) => at,
        MediaControlEvent::Seek(dir) => by(dir, SEEK_STEP),
        MediaControlEvent::SeekBy(dir, step) => by(dir, step),
        _ => return None,
    };
    Some(to.min(len))
}

/// The slider's volume for one the OS asked for, which can be anything.
pub fn volume_from_os(v: f64) -> Option<f32> {
    v.is_finite().then(|| v.clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    #[test]
    fn seeks_land_within_the_song() {
        let to = |ev, pos| seek_target(&ev, s(pos), s(200));
        assert_eq!(to(MediaControlEvent::SetPosition(MediaPosition(s(42))), 100), Some(s(42)));
        assert_eq!(to(MediaControlEvent::SetPosition(MediaPosition(s(500))), 100), Some(s(200)));
        assert_eq!(to(MediaControlEvent::Seek(SeekDirection::Forward), 100), Some(s(110)));
        assert_eq!(to(MediaControlEvent::Seek(SeekDirection::Backward), 5), Some(s(0)));
        assert_eq!(to(MediaControlEvent::SeekBy(SeekDirection::Forward, s(30)), 195), Some(s(200)));
        assert_eq!(to(MediaControlEvent::SeekBy(SeekDirection::Backward, s(30)), 100), Some(s(70)));
        assert_eq!(to(MediaControlEvent::Next, 100), None);
    }

    #[test]
    fn repeat_maps_both_ways_onto_mpris_loop_status() {
        for (repeat, status) in [(Repeat::Off, LoopStatus::None), (Repeat::One, LoopStatus::Track), (Repeat::All, LoopStatus::Playlist)] {
            assert!(loop_status(repeat) == status);
            assert!(repeat_from_os(status) == repeat);
        }
        // The names on the bus, and nothing else.
        for status in [LoopStatus::None, LoopStatus::Track, LoopStatus::Playlist] {
            assert_eq!(LoopStatus::from_name(status.as_str()), Some(status));
        }
        assert_eq!(LoopStatus::from_name("track"), None);
        assert_eq!(LoopStatus::from_name(""), None);
    }

    #[test]
    fn volume_is_reported_once_it_settles() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert_eq!(volume_wait(None, 0.5, t, t), Some(ms(500)));
        assert_eq!(volume_wait(Some(0.4), 0.5, t, t + ms(200)), Some(ms(300)));
        assert_eq!(volume_wait(Some(0.4), 0.5, t, t + s(1)), Some(Duration::ZERO));
        assert_eq!(volume_wait(Some(0.5), 0.5, t, t), None);
    }

    #[test]
    fn the_streams_length_fills_in_for_a_song_listed_without_one() {
        let ms = Duration::from_millis;
        assert!(takes_length(false, None, Some(ms(160_400))));
        assert!(takes_length(false, Some(s(158)), Some(ms(160_400))));
        assert!(!takes_length(false, Some(s(160)), Some(ms(160_400))));
        assert!(!takes_length(false, None, None));
        // A listed length stays, whatever the stream says.
        assert!(!takes_length(true, Some(s(181)), Some(s(300))));
    }

    #[test]
    fn a_loading_song_keeps_its_start_and_new_metadata_resends() {
        let t = Instant::now();
        let started = Sent { playing: true, pos: s(0), at: t };
        // Loading, the player still has the last song's 3:00: the OS keeps the start.
        assert_eq!(due(Some(&started), false, true, true, s(180), t + s(2)), None);
        // New metadata mid-load: the start point again, not the last song's position.
        assert_eq!(due(Some(&started), true, true, true, s(180), t + s(2)), Some(s(2)));
        // Playing, it goes by the player.
        assert_eq!(due(Some(&started), true, true, false, s(1), t + s(2)), Some(s(1)));
        assert_eq!(due(None, false, false, false, s(30), t), Some(s(30)));
    }

    #[test]
    fn os_volume_is_kept_to_the_slider() {
        assert_eq!(volume_from_os(0.5), Some(0.5));
        assert_eq!(volume_from_os(1.7), Some(1.0));
        assert_eq!(volume_from_os(-0.2), Some(0.0));
        assert_eq!(volume_from_os(f64::NAN), None);
    }

    #[test]
    fn position_is_sent_only_when_the_os_has_it_wrong() {
        let t = Instant::now();
        let playing = Sent { playing: true, pos: s(10), at: t };
        let paused = Sent { playing: false, pos: s(10), at: t };
        assert!(stale(None, true, s(0), t));
        // Playing on as the OS expects, or near enough.
        assert!(!stale(Some(&playing), true, s(15), t + s(5)));
        assert!(!stale(Some(&playing), true, Duration::from_millis(14_500), t + s(5)));
        // A seek, or a stall the OS kept counting through.
        assert!(stale(Some(&playing), true, s(60), t + s(5)));
        assert!(stale(Some(&playing), true, s(10), t + s(5)));
        // Paused stays put until it's moved, however little.
        assert!(!stale(Some(&paused), false, s(10), t + s(60)));
        assert!(stale(Some(&paused), false, s(30), t + s(60)));
        assert!(stale(Some(&paused), false, s(11), t));
        assert!(stale(Some(&paused), false, Duration::from_millis(9_500), t));
        // Play and pause always go.
        assert!(stale(Some(&paused), true, s(10), t));
        assert!(stale(Some(&playing), false, s(10), t));
    }

    #[test]
    fn only_a_jump_in_the_position_is_seeked() {
        let t = Instant::now();
        let playing = Sent { playing: true, pos: s(10), at: t };
        let paused = Sent { playing: false, pos: s(10), at: t };
        // The song going on, or near enough, and play or pause where it was.
        assert!(!jumped(Some(&playing), false, s(15), t + s(5)));
        assert!(!jumped(Some(&playing), false, Duration::from_millis(15_500), t + s(5)));
        assert!(!jumped(Some(&paused), false, s(10), t + s(60)));
        assert!(!jumped(Some(&playing), false, s(12), t + s(2)));
        // A seek either way, short ones too, a stall, a seek while paused.
        assert!(jumped(Some(&playing), false, s(13), t + s(1)));
        assert!(jumped(Some(&playing), false, s(5), t + s(1)));
        assert!(jumped(Some(&playing), false, s(10), t + s(5)));
        assert!(jumped(Some(&paused), false, s(30), t + s(60)));
        // Not while a song loads, nor before anything was sent.
        assert!(!jumped(Some(&playing), true, s(0), t + s(1)));
        assert!(!jumped(None, false, s(30), t));
    }
}
