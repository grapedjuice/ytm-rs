//! Playlist identities and descriptors for the media controls' MPRIS Playlists
//! interface.

/// A playlist as the Playlists interface shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Playlist<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub icon: Option<&'a str>,
}

/// The identity of a playlist, carried by [`crate::MediaControlEvent::ActivatePlaylist`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlaylistId(pub String);
