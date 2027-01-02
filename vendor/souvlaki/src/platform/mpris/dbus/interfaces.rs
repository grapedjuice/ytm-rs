use std::{
    convert::TryFrom,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use dbus::arg::Variant;
use dbus::{MethodErr, Path};
use dbus_crossroads::{Crossroads, IfaceBuilder};

use crate::{LoopStatus, MediaControlEvent, MediaPosition, PlaylistId, SeekDirection};

use super::controls::{create_metadata_dict, playlist_path, MetadataDict, ServiceState, PLAYLIST_ORDERINGS};

pub type Signal<A> = Box<dyn Fn(&Path, &A) -> dbus::Message + Send + Sync + 'static>;

/// The signal messages the service loop emits.
pub struct Signals {
    pub seeked: Signal<(i64,)>,
    pub track_list_replaced: Signal<(Vec<Path<'static>>, Path<'static>)>,
    pub track_metadata_changed: Signal<(Path<'static>, MetadataDict)>,
    pub playlist_changed: Signal<((Path<'static>, String, String),)>,
}

pub fn register_methods<F>(
    state: &Arc<Mutex<ServiceState>>,
    event_handler: &Arc<Mutex<F>>,
    friendly_name: String,
    desktop_entry: Option<String>,
) -> (Crossroads, Signals)
where
    F: Fn(MediaControlEvent) + Send + 'static,
{
    let mut cr = Crossroads::new();
    let mut seeked = None;
    let mut track_list_replaced = None;
    let mut track_metadata_changed = None;
    let mut playlist_changed = None;
    let app_interface = cr.register("org.mpris.MediaPlayer2", {
        let event_handler = event_handler.clone();

        move |b| {
            b.property("Identity")
                .get(move |_, _| Ok(friendly_name.clone()));
            // ytm-rs: which app this is, for GNOME to bring up when its media controls
            // are clicked (it asks for Raise only without one, which Wayland won't allow).
            if let Some(desktop_entry) = desktop_entry {
                b.property("DesktopEntry")
                    .get(move |_, _| Ok(desktop_entry.clone()));
            }

            register_method(b, &event_handler, "Raise", MediaControlEvent::Raise);
            register_method(b, &event_handler, "Quit", MediaControlEvent::Quit);

            // TODO: allow user to set these properties
            b.property("CanQuit")
                .get(|_, _| Ok(true))
                .emits_changed_true();
            b.property("CanRaise")
                .get(|_, _| Ok(true))
                .emits_changed_true();
            b.property("HasTrackList")
                .get(|_, _| Ok(true))
                .emits_changed_true();
            b.property("SupportedUriSchemes")
                .get(move |_, _| Ok(&[] as &[String]))
                .emits_changed_true();
            b.property("SupportedMimeTypes")
                .get(move |_, _| Ok(&[] as &[String]))
                .emits_changed_true();
        }
    });

    let player_interface = cr.register("org.mpris.MediaPlayer2.Player", |b| {
        register_method(b, event_handler, "Next", MediaControlEvent::Next);
        register_method(b, event_handler, "Previous", MediaControlEvent::Previous);
        register_method(b, event_handler, "Pause", MediaControlEvent::Pause);
        register_method(b, event_handler, "PlayPause", MediaControlEvent::Toggle);
        register_method(b, event_handler, "Stop", MediaControlEvent::Stop);
        register_method(b, event_handler, "Play", MediaControlEvent::Play);

        b.method("Seek", ("Offset",), (), {
            let event_handler = event_handler.clone();

            move |_, _, (offset,): (i64,)| {
                let abs_offset = offset.unsigned_abs();
                let direction = if offset > 0 {
                    SeekDirection::Forward
                } else {
                    SeekDirection::Backward
                };

                (event_handler.lock().unwrap())(MediaControlEvent::SeekBy(
                    direction,
                    Duration::from_micros(abs_offset),
                ));
                // ytm-rs: no `Seeked` here, empty and before the app has moved: it comes
                // with the new position once the app has (see `SeekedSignal`).
                Ok(())
            }
        });

        b.method("SetPosition", ("TrackId", "Position"), (), {
            let state = state.clone();
            let event_handler = event_handler.clone();

            move |_, _, (track_id, position): (Path, i64)| {
                let state = state.lock().unwrap();

                // A SetPosition naming any track other than the current one is ignored as stale.
                let Some(current) = state.metadata_track.map(ServiceState::track_path) else {
                    return Ok(());
                };
                if current != track_id {
                    return Ok(());
                }

                if let Some(duration) = state.metadata.duration {
                    // If the Position argument is greater than the track length, do nothing.
                    if position > duration {
                        return Ok(());
                    }
                }

                // If the Position argument is less than 0, do nothing.
                if let Ok(position) = u64::try_from(position) {
                    let position = Duration::from_micros(position);

                    (event_handler.lock().unwrap())(MediaControlEvent::SetPosition(MediaPosition(
                        position,
                    )));
                }
                Ok(())
            }
        });

        b.method("OpenUri", ("Uri",), (), {
            let event_handler = event_handler.clone();

            move |_, _, (uri,): (String,)| {
                (event_handler.lock().unwrap())(MediaControlEvent::OpenUri(uri));
                Ok(())
            }
        });

        seeked = Some(b.signal::<(i64,), _>("Seeked", ("Position",)).msg_fn());

        b.property("PlaybackStatus")
            .get({
                let state = state.clone();
                move |_, _| {
                    let state = state.lock().unwrap();
                    Ok(state.get_playback_status().to_string())
                }
            })
            .emits_changed_true();

        b.property("Rate").get(|_, _| Ok(1.0)).emits_changed_true();

        b.property("Metadata")
            .get({
                let state = state.clone();
                move |_, _| {
                    let state = state.lock().unwrap();
                    Ok(create_metadata_dict(&state.metadata, state.metadata_track))
                }
            })
            .emits_changed_true();

        b.property("Volume")
            .get({
                let state = state.clone();
                move |_, _| {
                    let state = state.lock().unwrap();
                    Ok(state.volume)
                }
            })
            // ytm-rs: a set volume reads back at once, not once the app sends it back, so
            // steps from the last one (a volume key's) all count (#1385).
            .set({
                let state = state.clone();
                let event_handler = event_handler.clone();
                move |_, _, volume: f64| {
                    if !volume.is_finite() {
                        return Ok(None);
                    }
                    let volume = volume.clamp(0.0, 1.0);
                    state.lock().unwrap().volume = volume;
                    (event_handler.lock().unwrap())(MediaControlEvent::SetVolume(volume));
                    Ok(Some(volume))
                }
            })
            .emits_changed_true();

        // ytm-rs: shuffle and repeat, for media widgets that show and set them (Noctalia's,
        // KDE's). A set only asks the app, which may say no (a jam guest can't shuffle):
        // the new value goes out once the app sends it back, never just because it was
        // asked for.
        b.property("Shuffle")
            .get({
                let state = state.clone();
                move |_, _| Ok(state.lock().unwrap().shuffle)
            })
            .set({
                let event_handler = event_handler.clone();
                move |_, _, shuffle: bool| {
                    (event_handler.lock().unwrap())(MediaControlEvent::SetShuffle(shuffle));
                    Ok(None)
                }
            })
            .emits_changed_true();

        b.property("LoopStatus")
            .get({
                let state = state.clone();
                move |_, _| Ok(state.lock().unwrap().loop_status.as_str().to_string())
            })
            .set({
                let event_handler = event_handler.clone();
                move |_, _, name: String| {
                    let status = LoopStatus::from_name(&name).ok_or_else(|| MethodErr::invalid_arg(&name))?;
                    (event_handler.lock().unwrap())(MediaControlEvent::SetLoopStatus(status));
                    Ok(None)
                }
            })
            .emits_changed_true();

        // ytm-rs: advance `Position` while playing so MPRIS consumers see live progress (#735).
        b.property("Position").get({
            let state = state.clone();
            move |_, _| {
                let state = state.lock().unwrap();
                Ok(state.position_micros_at(Instant::now()))
            }
        });

        b.property("MinimumRate")
            .get(|_, _| Ok(1.0))
            .emits_changed_true();
        b.property("MaximumRate")
            .get(|_, _| Ok(1.0))
            .emits_changed_true();

        b.property("CanGoNext")
            .get(|_, _| Ok(true))
            .emits_changed_true();
        b.property("CanGoPrevious")
            .get(|_, _| Ok(true))
            .emits_changed_true();
        b.property("CanPlay")
            .get(|_, _| Ok(true))
            .emits_changed_true();
        b.property("CanPause")
            .get(|_, _| Ok(true))
            .emits_changed_true();
        b.property("CanSeek")
            .get(|_, _| Ok(true))
            .emits_changed_true();
        b.property("CanControl")
            .get(|_, _| Ok(true))
            .emits_changed_true();
    });

    let track_list_interface = cr.register("org.mpris.MediaPlayer2.TrackList", |b| {
        b.method("GetTracksMetadata", ("TrackIds",), ("Metadata",), {
            let state = state.clone();
            move |_, _, (track_ids,): (Vec<Path<'static>>,)| {
                let state = state.lock().unwrap();
                let metadata: Vec<MetadataDict> = track_ids
                    .iter()
                    .map(|path| match state.track_id_for_path(path).and_then(|id| state.track(id)) {
                        Some(track) => ServiceState::track_metadata(track),
                        None => {
                            let mut dict = MetadataDict::new();
                            dict.insert("mpris:trackid".to_owned(), Variant(Box::new(path.clone())));
                            dict
                        }
                    })
                    .collect();
                Ok((metadata,))
            }
        });

        b.method("AddTrack", ("Uri", "AfterTrack", "SetAsCurrent"), (), {
            move |_, _, _: (String, Path<'static>, bool)| Ok(())
        });

        b.method("RemoveTrack", ("TrackId",), (), move |_, _, _: (Path<'static>,)| Ok(()));

        b.method("GoTo", ("TrackId",), (), {
            let state = state.clone();
            let event_handler = event_handler.clone();
            move |_, _, (track_id,): (Path<'static>,)| {
                let id = state.lock().unwrap().track_id_for_path(&track_id);
                if let Some(id) = id {
                    (event_handler.lock().unwrap())(MediaControlEvent::GoTo(id));
                }
                Ok(())
            }
        });

        b.property("Tracks")
            .get({
                let state = state.clone();
                move |_, _| {
                    let state = state.lock().unwrap();
                    Ok(state
                        .track_ids()
                        .into_iter()
                        .map(ServiceState::track_path)
                        .collect::<Vec<Path<'static>>>())
                }
            })
            .emits_changed_invalidates();

        b.property("CanEditTracks")
            .get(|_, _| Ok(false))
            .emits_changed_const();

        track_list_replaced = Some(
            b.signal::<(Vec<Path<'static>>, Path<'static>), _>("TrackListReplaced", ("Tracks", "CurrentTrack"))
                .msg_fn(),
        );
        let _ = b.signal::<(MetadataDict, Path<'static>), _>("TrackAdded", ("Metadata", "AfterTrack"));
        let _ = b.signal::<(Path<'static>,), _>("TrackRemoved", ("TrackId",));
        track_metadata_changed = Some(
            b.signal::<(Path<'static>, MetadataDict), _>("TrackMetadataChanged", ("TrackId", "Metadata"))
                .msg_fn(),
        );
    });

    let playlists_interface = cr.register("org.mpris.MediaPlayer2.Playlists", |b| {
        b.method("GetPlaylists", ("Index", "MaxCount", "Order", "ReverseOrder"), ("Playlists",), {
            let state = state.clone();
            move |_, _, (index, max_count, order, reverse): (u32, u32, String, bool)| {
                let state = state.lock().unwrap();
                Ok((state.playlists_page(index, max_count, &order, reverse),))
            }
        });

        b.method("ActivatePlaylist", ("PlaylistId",), (), {
            let state = state.clone();
            let event_handler = event_handler.clone();
            move |_, _, (playlist_id,): (Path<'static>,)| {
                let id = state
                    .lock()
                    .unwrap()
                    .playlists
                    .iter()
                    .find(|playlist| playlist_path(&playlist.id) == playlist_id)
                    .map(|playlist| playlist.id.clone());
                if let Some(id) = id {
                    (event_handler.lock().unwrap())(MediaControlEvent::ActivatePlaylist(PlaylistId(id)));
                }
                Ok(())
            }
        });

        b.property("PlaylistCount")
            .get({
                let state = state.clone();
                move |_, _| Ok(state.lock().unwrap().playlist_count())
            })
            .emits_changed_true();

        b.property("Orderings")
            .get(|_, _| {
                let orderings: Vec<String> = PLAYLIST_ORDERINGS.iter().map(|ordering| (*ordering).to_owned()).collect();
                Ok(orderings)
            })
            .emits_changed_const();

        b.property("ActivePlaylist")
            .get({
                let state = state.clone();
                move |_, _| Ok(state.lock().unwrap().active_playlist_value())
            })
            .emits_changed_true();

        playlist_changed = Some(
            b.signal::<((Path<'static>, String, String),), _>("PlaylistChanged", ("Playlist",))
                .msg_fn(),
        );
    });

    cr.insert(
        "/org/mpris/MediaPlayer2",
        &[app_interface, player_interface, track_list_interface, playlists_interface],
        (),
    );

    let signals = Signals {
        seeked: seeked.expect("the Player interface registers Seeked"),
        track_list_replaced: track_list_replaced.expect("the TrackList interface registers TrackListReplaced"),
        track_metadata_changed: track_metadata_changed.expect("the TrackList interface registers TrackMetadataChanged"),
        playlist_changed: playlist_changed.expect("the Playlists interface registers PlaylistChanged"),
    };

    (cr, signals)
}

fn register_method<F>(
    b: &mut IfaceBuilder<()>,
    event_handler: &Arc<Mutex<F>>,
    name: &'static str,
    event: MediaControlEvent,
) where
    F: Fn(MediaControlEvent) + Send + 'static,
{
    let event_handler = event_handler.clone();

    b.method(name, (), (), move |_, _, _: ()| {
        (event_handler.lock().unwrap())(event.clone());
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::convert::TryFrom;

    use dbus::arg::RefArg;
    use dbus::message::MessageType;
    use dbus_crossroads::Crossroads;

    use super::super::controls::{OwnedMetadata, OwnedTrack};
    use super::*;
    use crate::{MediaPlayback, TrackListId};

    fn metadata(duration: Option<Duration>) -> OwnedMetadata {
        OwnedMetadata { duration: duration.map(|d| i64::try_from(d.as_micros()).unwrap()), ..Default::default() }
    }

    fn track(id: u64) -> OwnedTrack {
        OwnedTrack { id: TrackListId(id), metadata: OwnedMetadata::default() }
    }

    struct Service {
        state: Arc<Mutex<ServiceState>>,
        events: Arc<Mutex<Vec<MediaControlEvent>>>,
        crossroads: Crossroads,
    }

    impl Service {
        fn new(current: Option<TrackListId>, duration: Option<Duration>) -> Self {
            let mut state = ServiceState {
                metadata: OwnedMetadata::default(),
                metadata_dict: create_metadata_dict(&OwnedMetadata::default(), None),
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
            };
            state.set_metadata(metadata(duration), current);
            let state = Arc::new(Mutex::new(state));
            let events: Arc<Mutex<Vec<MediaControlEvent>>> = Arc::new(Mutex::new(Vec::new()));
            let sink = events.clone();
            let handler = Arc::new(Mutex::new(move |event: MediaControlEvent| {
                sink.lock().unwrap().push(event);
            }));
            let (crossroads, _signals) = register_methods(&state, &handler, "Aeri".to_owned(), None);
            Self { state, events, crossroads }
        }

        fn publish_current(&self, current: Option<TrackListId>, duration: Option<Duration>) {
            self.state.lock().unwrap().set_metadata(metadata(duration), current);
        }

        fn published_track_path(&mut self) -> Path<'static> {
            let mut message = dbus::Message::call_with_args(
                "org.mpris.MediaPlayer2",
                "/org/mpris/MediaPlayer2",
                "org.freedesktop.DBus.Properties",
                "Get",
                ("org.mpris.MediaPlayer2.Player", "Metadata"),
            );
            message.set_serial(1);
            let sent: RefCell<Vec<dbus::Message>> = RefCell::new(Vec::new());
            self.crossroads.handle_message(message, &sent).unwrap();
            let replies = sent.into_inner();
            assert_eq!(replies.len(), 1, "Properties.Get sends no other message");
            assert_eq!(replies[0].msg_type(), MessageType::MethodReturn, "Properties.Get returns the metadata");
            let metadata: Variant<HashMap<String, Variant<Box<dyn RefArg>>>> = replies[0].read1().unwrap();
            let path = metadata
                .0
                .get("mpris:trackid")
                .and_then(|value| value.0.as_str())
                .expect("the Player publishes mpris:trackid")
                .to_owned();
            Path::from(path)
        }

        fn call(&mut self, track_id: Path<'static>, position: i64) -> Vec<MediaControlEvent> {
            self.events.lock().unwrap().clear();
            let mut message = dbus::Message::call_with_args(
                "org.mpris.MediaPlayer2",
                "/org/mpris/MediaPlayer2",
                "org.mpris.MediaPlayer2.Player",
                "SetPosition",
                (track_id, position),
            );
            message.set_serial(1);
            let sent: RefCell<Vec<dbus::Message>> = RefCell::new(Vec::new());
            self.crossroads.handle_message(message, &sent).unwrap();
            let replies = sent.into_inner();
            assert_eq!(replies.len(), 1, "SetPosition sends no other message");
            assert_eq!(replies[0].msg_type(), MessageType::MethodReturn, "SetPosition returns without an error");
            self.events.lock().unwrap().clone()
        }
    }

    #[test]
    fn set_position_accepts_only_the_current_track_id() {
        let current = TrackListId(7);
        let other = TrackListId(8);
        let mut service = Service::new(Some(current), Some(Duration::from_micros(1_000)));
        let published = service.published_track_path();
        assert_eq!(published, ServiceState::track_path(current));

        let events = service.call(published.clone(), 250);
        assert_eq!(events, vec![MediaControlEvent::SetPosition(MediaPosition(Duration::from_micros(250)))]);

        // Every other spelling or identity is stale, whether or not it names a listed row.
        for stale in [
            ServiceState::track_path(other),
            Path::from("/app/aeri/track/t07"),
            Path::from("/app/aeri/track/t7x"),
            Path::from("/org/mpris/MediaPlayer2/TrackList/t7"),
            Path::from("/org/mpris/MediaPlayer2/TrackList/NoTrack"),
            Path::from("/"),
        ] {
            let events = service.call(stale.clone(), 250);
            assert!(events.is_empty(), "a SetPosition naming {} must be ignored", stale);
        }
        // Stale calls leave the current id accepted.
        let events = service.call(published.clone(), 300);
        assert_eq!(events, vec![MediaControlEvent::SetPosition(MediaPosition(Duration::from_micros(300)))]);

        // Another row in the published track list is not the current track.
        service
            .state
            .lock()
            .unwrap()
            .replace_track_list(vec![track(7), track(8)], Some(current));
        let events = service.call(ServiceState::track_path(other), 250);
        assert!(events.is_empty(), "a listed but not current track id is stale");
        let events = service.call(published.clone(), 250);
        assert_eq!(events, vec![MediaControlEvent::SetPosition(MediaPosition(Duration::from_micros(250)))]);

        // After the current row advances, the earlier id is stale and the new one is current.
        service.publish_current(Some(other), Some(Duration::from_micros(1_000)));
        let next = service.published_track_path();
        assert_eq!(next, ServiceState::track_path(other));
        let events = service.call(published, 250);
        assert!(events.is_empty(), "the previous current track id is stale");
        let events = service.call(next, 250);
        assert_eq!(events, vec![MediaControlEvent::SetPosition(MediaPosition(Duration::from_micros(250)))]);

        // With no current row, nothing matches, not even the placeholder metadata publishes.
        let mut no_current = Service::new(None, Some(Duration::from_micros(1_000)));
        let placeholder = no_current.published_track_path();
        let events = no_current.call(placeholder, 250);
        assert!(events.is_empty(), "no track is current, so the placeholder track id is stale");
        let events = no_current.call(ServiceState::track_path(current), 250);
        assert!(events.is_empty(), "no track is current, so every track id is stale");
    }

    #[test]
    fn set_position_accepts_only_a_valid_position_for_the_current_track() {
        let current = TrackListId(7);
        let mut service = Service::new(Some(current), Some(Duration::from_micros(1_000)));
        let path = service.published_track_path();
        for (position, accepted) in [(-1i64, false), (0, true), (500, true), (1_000, true), (1_001, false)] {
            let events = service.call(path.clone(), position);
            if accepted {
                let micros = u64::try_from(position).unwrap();
                assert_eq!(
                    events,
                    vec![MediaControlEvent::SetPosition(MediaPosition(Duration::from_micros(micros)))],
                    "SetPosition({position})"
                );
            } else {
                assert!(events.is_empty(), "SetPosition({}) must be ignored", position);
            }
        }

        let mut unbounded = Service::new(Some(current), None);
        let events = unbounded.call(path, 10_000_000);
        assert_eq!(events, vec![MediaControlEvent::SetPosition(MediaPosition(Duration::from_micros(10_000_000)))]);
    }
}
