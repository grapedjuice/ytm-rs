### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Clear cache?
dialog-cache-freed-size = This frees up { $size }.
dialog-clear-history-title = Clear listening history?
dialog-clear-history-body = Every play noted on this computer is deleted, for every account. This can't be undone.
dialog-clear-recognized-title = Clear recognized songs?
dialog-clear-recognized-body = The list of songs you recognized is deleted from this computer. This can't be undone.
dialog-clear-recognized = Clear recognized songs
dialog-cache-frees-space = This frees up space.
dialog-delete-playlist-title = Delete playlist?
dialog-delete-playlist = Delete playlist
dialog-delete-upload-title = Delete upload?
dialog-delete-upload = Delete upload
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Add this source?
dialog-add-source = Add source
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Install this theme?
dialog-theme-link-body = Aeri will download the theme { $id } from the theme gallery and switch to it.
# { $name }: the installed theme's name.
dialog-theme-link-replace = It replaces your installed theme { $name }, which has the same ID.
dialog-theme-link-install = Install theme
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Switch theme?
dialog-theme-switch-body = Switch to the built-in theme { $name }?
dialog-theme-switch = Switch
# After a launch, when installed themes have a newer version. { $name }: the theme's name.
dialog-theme-update-title = Update { $name }?
dialog-theme-update-body = A new version of this theme is out. Your settings stay as they are.
# { $text }: what the theme's creator wrote about the new version.
dialog-theme-update-changelog = What's new: { $text }
dialog-theme-updates-title = Theme updates
dialog-theme-update = Update
dialog-theme-update-all = Update all
dialog-theme-updates-later = Not now
# In place of a theme's Update button.
dialog-theme-updating = Updating…
dialog-theme-updated = Updated
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) will be sent the title and artist of the songs you play and the ones up next, and of the ones you download if you switch on Download from sources, and can see your IP address, or your proxy's if you use one. Aeri doesn't provide or check sources. Only add ones you trust and have the right to use.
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
dialog-lyrics-title = Search lyrics
dialog-lyrics-field-title = Title
dialog-lyrics-hint-title = Song title
dialog-lyrics-field-artist = Artist
dialog-lyrics-hint-artist = Artist name
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Optional
dialog-lyrics-field-duration = Duration
dialog-lyrics-hint-duration = e.g. 3:45
dialog-lyrics-search = Search
dialog-lyrics-import = Import file…
dialog-lyrics-searching = Searching…
dialog-lyrics-no-results = No lyrics found. Try adjusting the title or artist, or import a file.
dialog-lyrics-import-empty = That file doesn't contain any usable lyrics.
dialog-lyrics-import-failed = Couldn't read file: { $error }
dialog-lyrics-import-too-large = That file is too large for lyrics (over { $limit } MB).
dialog-lyrics-import-not-utf8 = That file isn't UTF-8 or UTF-16 text, so it can't be read as lyrics.
dialog-lyrics-search-failed = Couldn't reach the lyrics services. Check your connection and try again.
dialog-lyrics-file-filter = Lyrics
lyrics-source-local-file = Local file
dialog-lyrics-lines =
    { $count ->
        [one] { $count } line
       *[other] { $count } lines
    }

dialog-export-playlist = Export playlist
dialog-export-csv = Save as CSV…
dialog-export-json = Save as JSON…
dialog-export-extension = Use the .{ $extension } file extension for this format.
# Asked once, on the first start since the app was renamed. ytm-rs is its old name, Aeri its new one.
dialog-move-downloads-title = ytm-rs is now Aeri
dialog-move-downloads-body = Your downloaded music is in the old folder. Move it to the new one?
# Each before the folder's path, on a line of its own.
dialog-move-downloads-from = Old folder
dialog-move-downloads-to = New folder
dialog-move-downloads = Move to Aeri
dialog-move-downloads-keep = Keep the old folder
dialog-move-downloads-moving = Moving your music…
# The code to pair a phone by, from Settings › Connections › Aeri on your phone.
dialog-pair-phone-title = Pair a phone
dialog-pair-phone-body = On your phone, open Settings › Computer and type this code. It works for two minutes.
# { $time } counts down, such as "1:45".
dialog-pair-phone-left = { $time } left
dialog-pair-phone-out = That code has run out.
dialog-pair-phone-new = New code
# { $address } is where the phone reaches this computer, such as "192.168.1.20", or several of them, separated by commas.
dialog-pair-phone-address =
    { $count ->
        [one] If your phone doesn't list this computer, type this address there: { $address }
       *[other] If your phone doesn't list this computer, type one of these addresses there: { $address }
    }
# Below that, on Linux. { $port } is a number, such as 26541.
dialog-pair-phone-firewall = If your phone can't connect, this computer's firewall may be blocking it. Allow TCP port { $port } from your network.
