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

            move |_, _, (_trackid, position): (Path, i64)| {
                let state = state.lock().unwrap();

                // According to the MPRIS specification:

                // TODO: If the TrackId argument is not the same as the current
                // trackid, the call is ignored as stale.
                // (Maybe it should be optional?)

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
