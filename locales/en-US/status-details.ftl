### App interface.

status-upload-complete = Upload complete ({ $count }). YouTube Music may take a minute to process the tracks.
status-upload-failed = Upload failed: { $details }
status-upload-partial = Uploaded: { $count }. Failed: { $details }
status-upload-duplicate = { $name } (already in your uploads)
status-waiting-transfer = Waiting for the transfer to finish adding to Liked Music…
status-liking-progress = Adding likes: { $done } of { $total }…
status-unliking-progress = Removing likes: { $done } of { $total }…
status-playlist-created = Playlist created
status-new-playlist-tracks = Tracks added to new playlist: { $count }
status-playlist-added = Added to playlist
status-added-playlists =
    { $count ->
        [one] Added to playlist
       *[other] Added to { $count } playlists
    }
status-removed-playlists =
    { $count ->
        [one] Removed from playlist
       *[other] Removed from { $count } playlists
    }
status-saved-to = Saved to { $playlist }
status-playlist-updated = Playlist updated
status-playlists-updated = Playlists updated
status-picture-unreadable = Couldn't read that picture. Try a JPEG, PNG or WebP.
status-playlist-sorted = Playlist sorted
status-playlist-sort-failed = Couldn't sort the playlist
status-playlist-move-failed = YouTube Music didn't take that move
status-library-saved = Saved to library
status-library-removed = Removed from library
status-speed-dial-pinned = Pinned to Listen again
status-speed-dial-unpinned = Unpinned from Listen again
status-not-interested = Removed from Home
status-artist-hidden = { $name } is hidden. Bring them back in Settings › Content & ratings.
status-hidden-from-sidebar = Hidden from the sidebar. Show it again from its menu in Library › Playlists.
status-unsubscribed = Unsubscribed
status-subscribe-failed = Couldn't subscribe
status-unsubscribe-failed = Couldn't unsubscribe
status-like-success = Likes added: { $count }
status-like-refused = YouTube Music didn't accept the change. Try again in a while.
status-refused-count = YouTube Music refused: { $count }
status-removed-liked = Removed from liked songs
status-download-batch = Downloading tracks: { $count }
status-download-collection = Downloading from “{ $title }”: { $count }
status-download-stopped = Stopped downloading{ $name }: { $songs } saved
status-download-already = Downloaded already
status-download-name-already = “{ $title }” is downloaded already
status-download-done = Downloaded{ $name }: { $songs }
status-download-already-count = { $count } already there
status-download-fail-count = { $count } couldn't be downloaded ({ $details })
status-play-premium = “{ $title }” needs YouTube Music Premium
status-play-sign-in = Sign in to play “{ $title }”
status-age-restricted = it's age-restricted
status-upload-premium = uploaded songs need YouTube Music Premium in this app for now
status-songs = { $count ->
    [one] { $count } song
   *[other] { $count } songs
}
status-episodes = { $count ->
    [one] { $count } episode
   *[other] { $count } episodes
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } play
   *[other] { $shown } plays
}
status-subscribers = { $count ->
    [one] { $shown } subscriber
   *[other] { $shown } subscribers
}
status-monthly-audience = { $count ->
    [one] { $shown } monthly listener
   *[other] { $shown } monthly listeners
}
status-download-quoted-title = “{ $title }”
discord-view-artist = View artist
discord-view-album = View album
status-kept-downloaded = Kept downloaded: songs added to this playlist are downloaded too
status-not-kept-downloaded = No longer kept downloaded. Songs downloaded already stay
status-kept-cleaned-up = { $count ->
    [one] Deleted 1 song that left a kept playlist
   *[other] Deleted { $count } songs that left kept playlists
}
status-resumed-at = Picking up where you left off, at { $time }
status-settings-exported = Settings exported
status-settings-export-failed = Couldn't export the settings: { $error }
status-settings-imported = Settings imported. Restarting…
status-settings-not-a-settings-file = That isn't a settings file from this app, or it's damaged. Nothing was changed.
status-settings-from-newer-app = Those settings are from a newer version of the app. Update it first. Nothing was changed.
status-settings-file-empty = That settings file has no settings in it. Nothing was changed.
status-settings-file-unreadable = Couldn't read that file. Nothing was changed.
status-settings-bad-value = That settings file has a value the app can't use for “{ $setting }”. Nothing was changed.
# The downloads moved from the folder by the app's old name to the one by its new name, Aeri.
status-downloads-moved = Your music is now in the Aeri folder
status-downloads-moved-but = { $count ->
    [one] 1 file couldn't be moved and is still in the old folder
   *[other] { $count } files couldn't be moved and are still in the old folder
}
status-downloads-not-moved = Your music couldn't be moved. It's still in the old folder.
