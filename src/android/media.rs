//! Android media integration: a `MediaSession` in the Java `PlaybackService` (lock
//! screen, notification, headset and Bluetooth buttons). The service also keeps the
//! process in the foreground so audio goes on with the screen off.
//!
//! Rust sends the song and the play state; the buttons come back through
//! `Bridge.onMediaCommand` as [`MediaControlEvent`]s, the same events souvlaki gives
//! the desktop builds.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use jni::JNIEnv;
use jni::objects::{JClass, JValueOwned};
use jni::sys::{jint, jlong};

use crate::android::{call, jstr};
use crate::ui::Repeat;

/// souvlaki's loop status type, so shared code can match on it the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopStatus {
    None,
    Track,
    Playlist,
}

/// souvlaki's position type, so shared code can match on it the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaPosition(pub Duration);

/// The events shared UI code matches on (Android sends Play..SetPosition).
#[derive(Clone, Debug, PartialEq)]
pub enum MediaControlEvent {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    Raise,
    Quit,
    SetShuffle(bool),
    SetLoopStatus(LoopStatus),
    SetVolume(f64),
    SetPosition(MediaPosition),
}

pub struct Direct;

impl Direct {
    pub fn new(_audio: crate::audio::AudioHandle) -> Self {
        Self
    }

    pub fn set_open(&self, _open: bool) {}
}

type Handler = (Sender<MediaControlEvent>, Arc<dyn Fn() + Send + Sync>);
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

static STATUS: OnceLock<Arc<crate::audio::AudioStatus>> = OnceLock::new();

/// The player's position, which the lock screen's progress bar follows.
pub fn set_status(status: Arc<crate::audio::AudioStatus>) {
    let _ = STATUS.set(status);
}

struct TrackMeta {
    title: String,
    artist: String,
    album: Option<String>,
    cover: Option<String>,
    listed: bool,
    len: Option<Duration>,
}

pub struct Media {
    track: Option<TrackMeta>,
    /// The state last sent, the position then, and when: Java extrapolates from it,
    /// so only changes and jumps (a seek, a new song) need sending.
    sent: Option<(bool, bool, Duration, Instant)>,
}

impl Media {
    pub fn new(_hwnd: Option<*mut std::ffi::c_void>, tx: Sender<MediaControlEvent>, _direct: Direct, wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        *HANDLER.lock().unwrap() = Some((tx, Arc::new(wake)));
        Some(Self { track: None, sent: None })
    }

    pub fn set_direct(&self, _open: bool) {}

    pub fn set_track(&mut self, title: &str, artist: &str, album: Option<&str>, cover: Option<&str>, secs: Option<u32>) {
        self.track = Some(TrackMeta {
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: album.map(ToOwned::to_owned),
            cover: cover.map(ToOwned::to_owned),
            listed: secs.is_some(),
            len: secs.map(|s| Duration::from_secs(s as u64)),
        });
        self.push_track();
    }

    pub fn set_cover(&mut self, file: &str) {
        if let Some(t) = &mut self.track {
            t.cover = Some(file.to_owned());
            self.push_track();
        }
    }

    pub fn sync_length(&mut self, len: Option<Duration>) {
        if let Some(t) = &mut self.track
            && !t.listed
            && len.is_some_and(|l| t.len.is_none_or(|s| s.as_secs() != l.as_secs()))
        {
            t.len = len;
            self.push_track();
        }
    }

    fn push_track(&self) {
        let Some(t) = &self.track else { return };
        let (title, artist) = (t.title.clone(), t.artist.clone());
        let album = t.album.clone().unwrap_or_default();
        let cover = t.cover.clone().unwrap_or_default();
        let ms = t.len.map_or(-1, |d| d.as_millis() as i64);
        call("setTrack", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V", |env| {
            Ok(vec![jstr(env, &title)?, jstr(env, &artist)?, jstr(env, &album)?, jstr(env, &cover)?, JValueOwned::Long(ms)])
        });
    }

    pub fn start(&mut self, at: Duration) {
        self.sent = Some((true, false, at, Instant::now()));
        call("setState", "(ZZJ)V", |_| Ok(vec![JValueOwned::Bool(1), JValueOwned::Bool(0), JValueOwned::Long(at.as_millis() as i64)]));
    }

    /// Called every frame (and every background tick); only changes reach Java.
    pub fn sync(&mut self, playing: bool, loading: bool, pos: Duration) {
        let moving = playing && !loading && STATUS.get().is_some_and(|s| s.playing.load(Ordering::Relaxed));
        if let Some((was_playing, was_moving, at, when)) = self.sent {
            let expected = if was_moving { at + when.elapsed() } else { at };
            let drift = pos.abs_diff(expected);
            if was_playing == playing && was_moving == moving && (loading || drift < Duration::from_millis(1500)) {
                return;
            }
        }
        self.sent = Some((playing, moving, pos, Instant::now()));
        call("setState", "(ZZJ)V", |_| Ok(vec![JValueOwned::Bool(playing as u8), JValueOwned::Bool(moving as u8), JValueOwned::Long(pos.as_millis() as i64)]));
    }

    pub fn sync_volume(&mut self, _volume: f32) -> Option<Duration> {
        None
    }

    pub fn sync_modes(&mut self, _shuffle: bool, _repeat: Repeat) {}

    pub fn resend_shuffle(&mut self) {}

    pub fn resend_repeat(&mut self) {}
}

pub fn repeat_from_os(status: LoopStatus) -> Repeat {
    match status {
        LoopStatus::None => Repeat::Off,
        LoopStatus::Track => Repeat::One,
        LoopStatus::Playlist => Repeat::All,
    }
}

pub fn seek_target(ev: &MediaControlEvent, _pos: Duration, len: Duration) -> Option<Duration> {
    match *ev {
        MediaControlEvent::SetPosition(MediaPosition(at)) => Some(at.min(len)),
        _ => None,
    }
}

pub fn volume_from_os(v: f64) -> Option<f32> {
    v.is_finite().then(|| v.clamp(0.0, 1.0) as f32)
}

/// `Bridge.onMediaCommand(cmd, arg)`: a button on the lock screen, notification or a headset.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_lukitazr_ytmrs_Bridge_onMediaCommand(_env: JNIEnv, _class: JClass, cmd: jint, arg: jlong) {
    let ev = match cmd {
        0 => MediaControlEvent::Play,
        1 => MediaControlEvent::Pause,
        2 => MediaControlEvent::Toggle,
        3 => MediaControlEvent::Next,
        4 => MediaControlEvent::Previous,
        5 => MediaControlEvent::Stop,
        6 => MediaControlEvent::SetPosition(MediaPosition(Duration::from_millis(arg.max(0) as u64))),
        _ => return,
    };
    if let Some((tx, wake)) = HANDLER.lock().unwrap().as_ref() {
        let _ = tx.send(ev);
        wake();
    }
}
