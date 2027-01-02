//! Track-list identities and entries for the media controls' MPRIS track list.

use crate::MediaMetadata;

/// A stable identity for one entry of the track list.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TrackListId(pub u64);

/// One entry of the track list: its identity and what it plays.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackListEntry<'a> {
    id: TrackListId,
    metadata: MediaMetadata<'a>,
}

impl<'a> TrackListEntry<'a> {
    /// `metadata` describes the entry `id`; its `track_id` is that same identity.
    pub fn new(id: TrackListId, mut metadata: MediaMetadata<'a>) -> Self {
        metadata.track_id = Some(id);

        Self { id, metadata }
    }

    /// The entry's identity in the track list.
    pub fn id(&self) -> TrackListId {
        self.id
    }

    /// The entry's metadata, whose `track_id` is [`Self::id`].
    pub fn metadata(&self) -> &MediaMetadata<'a> {
        &self.metadata
    }
}
