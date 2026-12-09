### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Show time remaining
player-time-show-length = { $time }. Show song length
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explicit

# From the interface-wide catalog (#228).
player-full-screen = Full screen
player-exit-full-screen = Exit full screen
player-pip = Picture in picture
player-with-shortcut = { $action } ({ $key })
player-fit-video = Fit to screen
player-fill-video = Fill the screen
player-comments = Comments
player-related = Related
player-loading-related = Loading related…
player-no-related = Nothing related for this song
player-related-load-failed = Couldn't load related music
player-no-lyrics = No lyrics for this song
player-video-lyrics = Lyrics are timed to the song: switch to Song
player-loading-lyrics = Loading lyrics…
player-resume-autoscroll = Resume autoscroll
player-lyrics-unsynced = These lyrics aren't synced
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Copy line
player-copy-lyrics = Copy lyrics
player-lyric-line-copied = Line copied
player-lyrics-copied = Lyrics copied
player-sync-syllable = Syllable synced
player-sync-word = Word synced
player-sync-line = Line synced
player-sync-none = Not synced
player-lyrics-source = Lyrics source
player-only-lyrics-source = Lyrics source · only one found
player-lyrics-source-name = Lyrics source: { $name }
player-lyrics-original-retimed = Timed from the original
player-lyrics-from-unison = Lyrics from Unison
player-lyrics-submitted-by = submitted by { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Written by { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Written by { $names } & { $last }
player-timing = Timing
player-lyrics-later = Lyrics later (+0.1 s)
player-lyrics-earlier = Lyrics earlier (−0.1 s)
player-timing-reset = This song's lyrics timing. Double-click to reset.
player-translation-language = Translation · { $language }
player-nothing-playing = Nothing playing
player-full-window = Full window
player-more = More
player-less = Less
player-volume-level = Volume { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones =
    { $count ->
        [one] { $pitch } semitone
       *[other] { $pitch } semitones
    }
player-reverb-amount = Reverb { $percent }%
player-playing-playlist = Playing from playlist
player-playing-album = Playing from album
player-playing-artist = Playing from artist
player-playing-podcast = Playing from podcast
player-shuffle-on = Shuffle on
player-shuffle-off = Shuffle off
player-repeat-off = Repeat off
player-repeat-all = Repeat all
player-repeat-one = Repeat this song
player-hide-queue = Hide queue
player-show-queue = Show queue
player-play-item = Play { $title }
player-pause-item = Pause { $title }
player-next-song = Next song
player-previous-song = Previous song
player-added-by = Added by { $name }
player-play-next = Play next
player-start-radio = Start radio
player-go-to-album = Go to album
player-go-to-artist = Go to artist
player-sleep-timer = Sleep timer
player-sleep-off = Off
player-sleep-minutes = { $minutes } min
player-sleep-song-end = End of song
player-true-51-badge-tip = True 5.1 surround audio available
player-surround-true-51-tip = 5.1 surround · True 5.1 (6 channels)
player-surround-upmix-tip = 5.1 surround · Stereo → { $mode }
player-surround-stereo-output-tip = 5.1 surround · Output device is stereo
player-surround-status-true-51 = True 5.1 (6 discrete channels)
player-surround-status-upmix = Stereo source · { $mode }
player-surround-status-stereo-device = Output device is stereo (2 channels)
player-surround-status-ready = Auto-detects true 5.1; upmixes stereo
player-surround-turn-off = Turn off 5.1 surround
player-surround-detected-title = 5.1 speakers detected
player-surround-detected-body = Your audio setup supports 5.1 surround sound. Enable it to enjoy fuller audio across all your speakers?
player-surround-detected-enable = Enable 5.1
player-surround-detected-dismiss = Not now
player-surround-enabled-toast = 5.1 surround sound enabled
