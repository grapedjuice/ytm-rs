### App interface.

transfer-current-pick = Current pick

transfer-title = Transfer from Spotify
transfer-back-settings = Back to Settings
transfer-intro = Copy your Liked Songs or any playlist into YouTube Music. It runs in the background, so you can keep listening.
transfer-youtube-sign-in = Sign in to YouTube Music first
transfer-youtube-account = The songs go into your YouTube Music account.
transfer-go-settings = Go to Settings
transfer-pick-up = Pick up “{ $name }” where it stopped
transfer-discard = Discard
transfer-resume = Resume
transfer-empty-library = Your Spotify library has no playlists.
transfer-loading-library = Reading your Spotify library…
transfer-spotify-sign-in-desc = Sign in to Spotify to pick from your playlists and Liked Songs. Public playlists work without signing in: paste a link below.
transfer-paste-link = Or paste any playlist link
transfer-looking-up = Looking it up…
transfer-start = Start transfer
transfer-sign-in-liked = Sign in to Spotify to copy your Liked Songs.
transfer-estimate = Search time for { $count } tracks: about { $time }. You can keep listening.
transfer-listen-while-running = You can keep listening while it runs.
transfer-pick-playlist = Select playlists to copy, or paste a Spotify playlist link.
transfer-start-batch = Start { $count } transfers
transfer-batch-destination = Each playlist gets a separate private playlist. Spotify Liked Songs goes to YouTube Music Liked Music.
transfer-batch-sequence = Transfers run one at a time and pause when a match needs review.
transfer-batch-pending = { $count ->
    [one] 1 transfer queued
   *[other] { $count } transfers queued
    }
transfer-playlist = Playlist
# Spotify's list of the songs you liked, as it shows among your playlists.
transfer-liked-songs = Liked Songs
# The steps' headings, shown in capitals after their number.
transfer-step-what = What to copy
transfer-step-where = Where should they go?
transfer-step-new-playlist = New YouTube Music playlist
transfer-spotify-account = Spotify account
transfer-signed-in-plan = Signed in · works with Free and Premium
transfer-signed-in-as = Signed in as { $name }
transfer-credential-storage = The sign-in is saved encrypted in Windows Credential Manager.
transfer-credential-storage-system = The sign-in is saved in the system's keyring, or, if it can't be used, in a file only you can read.
transfer-checking-sign-in = Checking your sign-in…
transfer-private-sign-in = Needed for Liked Songs and private playlists. Public playlists work without it.
transfer-sign-in-spotify = Sign in to Spotify
transfer-sp-dc-desc = Paste the sp_dc cookie from open.spotify.com in your browser.
transfer-paste-sp-dc = Paste sp_dc cookie
transfer-sp-dc-instructions = Open open.spotify.com in your browser and open the developer tools (F12, or ⌥⌘I on a Mac). Under Application (Storage in Firefox) › Cookies, copy the sp_dc value.
transfer-sp-dc-hint = sp_dc cookie value
transfer-dest-liked = Add to your Liked Music
transfer-dest-liked-desc = Likes each song on YouTube Music, in Spotify's order. Songs you already like stay as they are.
transfer-dest-new = Make a new playlist
transfer-private-playlist = A private playlist with these songs.
transfer-name-hint = Same as on Spotify
transfer-reading-spotify = Reading from Spotify
transfer-reading-name = Reading { $name }
transfer-adding-liked = Adding to your Liked Music
transfer-creating-playlist = Creating the playlist
transfer-copying-name = Copying { $name }
transfer-review-ready = Every song's been searched. Look over the matches below, then check the ones that need a look.
transfer-progress-background = Keep listening or browse anywhere. This keeps running, and the sidebar shows its progress.
transfer-check-count = Check tracks ({ $count })
transfer-rate-limited = YouTube Music is limiting requests; carrying on in a moment
transfer-read-from-spotify = Read from Spotify
transfer-search-youtube = Search YouTube Music
transfer-check-doubtful = Check doubtful songs
transfer-create-playlist = Create playlist
transfer-matched = Matched
transfer-needs-review = Needs a look
transfer-not-found = Not found
transfer-not-found-yet = Not found yet
transfer-duplicates = Duplicates, added once
transfer-all = All
transfer-cancelled = Transfer canceled
transfer-searching = Searching…
transfer-skipped = Skipped
transfer-play-match = Play this match
transfer-no-result = No result
transfer-reviewed = Everything's checked
transfer-review-intro = These didn't match cleanly. Pick the right one, skip it, or keep the current pick. Click a cover to play it.
transfer-keep-rest = Keep current picks for the rest
transfer-all-songs = All songs
transfer-back-matches = Back to the full list of matches
transfer-find-yourself = Not in the list? Find it yourself
transfer-searching-versions = Finding other versions…
transfer-no-match = Nothing on YouTube Music looks like this song.
transfer-skip-song = Skip this song
transfer-skip-tip = Skipped songs are listed at the end
transfer-use-selected = Use selected
transfer-keep-current = Keep current pick
transfer-leave-out = Leave it out
transfer-pick-or-play = Click a song to use it. Click a cover to play it.
transfer-pick-song = Click a song to use it.
transfer-back = Back to transfer
transfer-another = Transfer another
transfer-open-liked = Open Liked Music
transfer-open-playlist = Open playlist
transfer-open-playlist-part = Open part { $part }
transfer-liked = Liked
transfer-added = Added
transfer-already-liked = Already liked
transfer-skipped-review = Skipped in review
transfer-not-on-youtube = Not on YouTube Music
transfer-copy-list = Copy list
transfer-list-copied = Copied the list
transfer-stopped = Transfer stopped
transfer-error = Something went wrong
transfer-start-over = Start over
transfer-import = Import
transfer-reading = Reading
transfer-paused = Paused
transfer-checking = Checking
transfer-review = Review
transfer-stopped-status = Stopped
transfer-short-title = Spotify transfer
transfer-sidebar-review-tip = Some songs need a look before they're added
transfer-failed-notice = The Spotify transfer stopped. Open it to try again
transfer-resume-progress = Searched { $done } of { $total } tracks. The search resumes where it stopped.
transfer-numbered-label = { $label } ({ $count })
transfer-from-spotify = { $name } from Spotify
transfer-progress-of = of { $count } · { $state }
transfer-remaining = about { $time } left
transfer-readding = Re-adding
transfer-readding-reason = Liking again: YouTube Music dropped these likes
# Beside the progress while it looks over Liked Music for likes YouTube Music dropped.
transfer-checking-liked = checking Liked Music
# In place of the progress, while likes or unlikes made in the app are still being sent.
transfer-waiting-for-likes = waiting for the likes being changed in the app to finish
transfer-adding = Adding
transfer-local-file = local file
transfer-on-spotify-index = On Spotify · { $current } of { $total }
transfer-pick-youtube-match = Pick the right one on YouTube Music
transfer-choosing-for = Choosing a match for
transfer-views = Views: { $count }
transfer-complete = Transfer complete
transfer-batch-complete = Batch transfer complete
transfer-finished-time = finished in { $time }
transfer-not-added = Not added
transfer-sidebar-status = Spotify transfer: { $status }
transfer-review-notice = Spotify transfer: tracks to review ({ $count })
transfer-complete-notice = Finished copying { $name } from Spotify
transfer-seconds = { $count } s
transfer-minutes = { $count } min
transfer-minutes-seconds = { $minutes } min { $seconds } s
transfer-private-playlists = Private playlists
transfer-progress-searching = Searched
transfer-reviewing-doubtful = checking the doubtful ones
transfer-review-picked = Picked
transfer-review-kept = Kept

## Why a transfer stopped, or a playlist link wasn't taken.

# { $error } is what went wrong, as the app or Spotify said it.
transfer-error-save-sign-in = Couldn't save the Spotify sign-in: { $error }
transfer-error-read-library = Couldn't read your Spotify library: { $error }
transfer-error-progress-saved = { $error }. Your progress is saved; try again to pick up where it stopped.
transfer-error-account-changed = Stopped: the YouTube Music account or channel changed
transfer-error-liked-signed-out = Sign in to Spotify to copy your Liked Songs
transfer-error-not-searched = { $count ->
    [one] { $count } song couldn't be searched (no connection, or YouTube Music is limiting requests)
   *[other] { $count } songs couldn't be searched (no connection, or YouTube Music is limiting requests)
}
transfer-error-none-found = None of the songs were found on YouTube Music
transfer-error-signed-out = YouTube Music signed you out; sign in again and try again
transfer-error-create = Creating the playlist failed
transfer-error-add = Adding songs to the playlist failed
transfer-error-read-liked = Reading your Liked Music failed
transfer-error-not-answering = Liking songs failed: YouTube Music stopped answering
transfer-error-like = Liking songs failed
transfer-error-not-spotify-link = That isn't an open.spotify.com link
transfer-error-not-playlist-link = That isn't a playlist link
transfer-error-not-spotify-playlist = That isn't a Spotify playlist link
transfer-error-playlist-not-found = Spotify couldn't find that playlist. If it's private, sign in to Spotify first
transfer-error-no-songs = That Spotify playlist has no songs
transfer-error-library-sign-in = Spotify didn't return your library; sign in to Spotify again
transfer-error-liked-sign-in = Spotify didn't return Liked Songs; sign in to Spotify again
transfer-error-expired = Your Spotify sign-in has expired. Sign in to Spotify again

## Playlists kept in sync with Spotify
sync-title = Synced playlists
sync-keep = Keep in sync
sync-keep-desc = Songs added on Spotify later are added here too.
sync-check-now = Check now
sync-open-playlist = Open the playlist
sync-stop = Stop syncing
sync-review = Review
sync-use-sign-in = Use this sign-in
sync-other-sign-in = Made with another YouTube Music sign-in
sync-checking = Checking Spotify…
sync-up-to-date = Up to date
sync-never-checked = not checked yet
sync-checked-now = checked just now
sync-checked-minutes = checked { $count } minutes ago
sync-checked-hours = { $count ->
    [one] checked 1 hour ago
   *[other] checked { $count } hours ago
}
sync-checked-days = { $count ->
    [one] checked yesterday
   *[other] checked { $count } days ago
}
sync-added = { $count ->
    [one] 1 song added
   *[other] { $count } songs added
}
sync-to-review = { $count ->
    [one] 1 new song needs a look
   *[other] { $count } new songs need a look
}
sync-nothing-to-review = No songs are waiting for a review
sync-error-other-account = This playlist was synced with another YouTube Music sign-in
sync-paused-sign-in = Paused · sign in to Spotify again
sync-unreadable = Can't be read: the Spotify playlist was deleted or made private
sync-playlist-gone = The YouTube Music playlist was deleted
sync-needs-you = Needs a look
sync-notice = { $count ->
    [one] Added 1 song to { $name }
   *[other] Added { $count } songs to { $name }
}
sync-auto = Check synced playlists
sync-auto-desc = Looks for new songs on Spotify while the app is open.
sync-auto-off = Off
sync-auto-start = When the app starts
sync-auto-hours = Every 6 hours
sync-remove = Remove songs removed on Spotify
sync-removed = { $count ->
    [one] 1 song removed
   *[other] { $count } songs removed
}
sync-notice-removed = { $count ->
    [one] Removed 1 song from { $name }
   *[other] Removed { $count } songs from { $name }
}
sync-error-empty = Spotify returned an empty playlist, so nothing was removed
sync-error-remove = Couldn't remove songs from the YouTube Music playlist
sync-tag = Synced from Spotify
