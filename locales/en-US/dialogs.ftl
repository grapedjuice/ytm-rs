### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Clear cache?
dialog-cache-freed-size = This frees up { $size }.
dialog-cache-frees-space = This frees up space.
dialog-delete-playlist-title = Delete playlist?
dialog-delete-playlist = Delete playlist
dialog-delete-upload-title = Delete upload?
dialog-delete-upload = Delete upload
dialog-name = Name
dialog-my-playlist = My playlist
dialog-search-playlists = Search your playlists
dialog-private-desc = Private · only you can see it
dialog-playlist-name = Playlist name
dialog-description = Description
dialog-optional-description = Add an optional description
dialog-visibility = Visibility
dialog-private = Private
dialog-unlisted = Unlisted
dialog-public = Public
dialog-visibility-prompt = Unchanged. Pick one to change who can see it.
dialog-turn-off = Turn off
dialog-stop-collaboration = Turn off collaboration?
dialog-stop-collaboration-desc = Collaborators will be removed from the playlist. Songs they added stay.
dialog-collaboration-allow = Collaborators can add songs.
dialog-collaboration-allow-private = Collaborators can add songs. Makes this private playlist unlisted.
dialog-new-collaborators = Allow new collaborators
dialog-new-collaborators-desc = Turn off to stop new people joining with the link.
dialog-copy-invite = Copy invite link
dialog-invite-copied = Invite link copied. Whoever opens it can add songs.
dialog-invite-instructions = Send the link to the people you want to add. They join from YouTube Music.
dialog-invites-off = New collaborators can't join. Turn on Allow new collaborators for an invite link.
dialog-collaborators = Collaborators
dialog-no-collaborators = No one has joined yet.
dialog-no-credits = YouTube Music has no credits for this one. Only songs have them, not videos.
dialog-credits-failed = Couldn't load the credits.
dialog-delete-playlist-body = “{ $title }” will be removed from your YouTube Music library. This can't be undone.
dialog-delete-upload-body = “{ $title }” is deleted from your YouTube Music uploads. This can't be undone.
dialog-download-count = Download ({ $count })
dialog-edit-playlist = Edit playlist
dialog-picture = Picture
dialog-change-picture = Change picture
dialog-remove-picture = Remove
dialog-download-body = Tracks left to download: { $count }. Downloads run in the background and start with the current track.
dialog-download-collection-body = Tracks left to download from “{ $title }”: { $count }. Downloads run in the background and start with the current track.
dialog-add-duplicates-title = Already in the playlist
dialog-add-duplicates-some = Some of these songs are already in “{ $title }”. Add them anyway?
dialog-add-duplicates-body =
    { $count ->
        [one] “{ $songs }” is already in “{ $title }”. Add it anyway?
       *[other] { $more ->
            [0] These { $count } songs are already in “{ $title }”: { $songs }. Add them anyway?
           *[other] These { $count } songs are already in “{ $title }”: { $songs } and { $more } more. Add them anyway?
        }
    }
dialog-add-anyway = Add anyway
dialog-skip-duplicates = Skip duplicates
dialog-add-by-link = Add by link
dialog-add-playlist-by-link = Add playlist by link
dialog-link = Link
dialog-link-placeholder = YouTube, Spotify, Apple Music, Deezer, SoundCloud, Tidal, or Bandcamp link
dialog-add-music-link-placeholder = Song, playlist, or album link from YouTube, Spotify, Apple Music, Deezer…
dialog-add-music-link-desc = Paste a song, playlist, or album link from YouTube, YouTube Music, Spotify, Apple Music, Deezer, SoundCloud, Tidal, or Bandcamp to add its tracks to “{ $title }”.
dialog-add-playlist-link-desc = Paste any playlist, mix, or album link from YouTube, YouTube Music, Spotify, Apple Music, Deezer, SoundCloud, Tidal, or Bandcamp.
dialog-external-imported = Imported { $count } tracks from “{ $title }”
dialog-import-signed-out-hint = Works without signing in (saved locally in the sidebar). Sign in to save imported playlists to your YouTube Music account.
dialog-save-account-prompt-title = Save to your YouTube Music account?
dialog-save-account-prompt-body = “{ $title }” is saved locally in your sidebar. Sign in to save imported playlists to your YouTube Music account.
dialog-save-account-prompt-body-generic = Imported playlists are saved locally in your sidebar. Sign in to save them to your YouTube Music account.
dialog-save-account-prompt-action = Go to Account
dialog-save-account-prompt-dismiss = Not now
dialog-save-to-library = Also save to your YouTube Music library
dialog-save-to-sidebar = Save to sidebar
dialog-remove-from-sidebar = Remove from sidebar
dialog-added-to-sidebar = Saved to sidebar
dialog-removed-from-sidebar = Removed from sidebar
dialog-import-reading = Reading playlist from { $platform }…
dialog-import-matching = Matching songs… { $done } / { $total }
dialog-import-saving = Saving playlist…
dialog-import-wait = Please wait…
dialog-add-action = Add
