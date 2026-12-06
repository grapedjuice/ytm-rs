### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Clear cache?
dialog-cache-freed-size = This frees up { $size }.
dialog-cache-frees-space = This frees up space.
dialog-delete-playlist-title = Delete playlist?
dialog-delete-playlist = Delete playlist
dialog-delete-upload-title = Delete upload?
dialog-delete-upload = Delete upload
dialog-remove-download-title = Remove download?
dialog-remove-download = Remove download
dialog-remove-download-changed = This changed since you opened it.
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
dialog-remove-download-body = { $count ->
    [0] “{ $title }” leaves Downloads. Its songs are all in other downloaded albums or playlists, so their files stay.
    [one] “{ $title }” leaves Downloads, and 1 song's file is deleted from this computer, even if you also downloaded it on its own. Songs also in another downloaded album or playlist stay.
   *[other] “{ $title }” leaves Downloads, and { $count } songs' files are deleted from this computer, including any you also downloaded on their own. Songs also in another downloaded album or playlist stay.
}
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
