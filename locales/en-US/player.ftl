### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Show time remaining
player-time-show-length = { $time }. Show song length
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explicit
# Shown in place of the song length or progress bar while a live stream is playing.
player-live = LIVE

# From the interface-wide catalog (#228).
player-full-screen = Full screen
player-exit-full-screen = Exit full screen
player-pip = Picture in picture
player-with-shortcut = { $action } ({ $key })
player-fit-video = Fit to screen
player-fill-video = Fill the screen
player-comments = Comments
# A song's heart button's tooltip: how many people like the song on YouTube, "Likes · 69.7K". { $shown } is the count written short.
player-likes = Likes · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Most replayed
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Most replayed · { $time }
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
player-bass-amount = Bass +{ $percent }%
# Ready-made sounds in the speed button's card, named as such versions of songs are online.
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
# In the speed button's tooltip, under what's set, while the song playing has a sound of its own.
player-sound-saved = Saved for this song
# A switch: the song playing always plays with the speed, effects and equalizer it has now.
player-remember-song = Remember for this song
player-playing-playlist = Playing from playlist
player-playing-album = Playing from album
player-playing-artist = Playing from artist
player-playing-podcast = Playing from podcast
player-playing-library = Playing from library
player-playing-search = Playing from search
player-playing-radio = Playing from radio
player-playing-from = Playing from
player-reshuffle = Reshuffle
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
player-notch-volume = { $percent }%
player-notch-volume-hint = Scroll to adjust volume
player-notch-keep-open = Keep card open
player-sleep-off = Off
player-sleep-minutes = { $minutes } min
player-sleep-song-end = End of song
player-search-lyrics = Search lyrics…
player-reset-lyrics = Reset to automatic lyrics

# How Now playing shows the song
np-look-theme = Cover
np-look-record = Record
np-look-poster = Poster
np-look-words = Just lyrics
np-look-previous = Previous look
np-look-next = Next look

# Sing: turns the singer down so you can sing along
sing = Sing
sing-tip = Sing along: turn the singer down
sing-unavailable = Sing isn't available for podcasts, live streams, or tracks without a known length
sing-intro = Sing turns the singer down so you can sing along, to any song.
sing-download = It needs a one-time download of { $size }.
sing-local = It runs on this computer: nothing is sent anywhere.
sing-off-idle = Nothing runs while it's off.
sing-install = Download
sing-downloading = Downloading { $done } of { $total }
sing-cancel = Cancel
sing-install-failed = The download didn't finish: { $error }
sing-damaged = Some of Sing's files were damaged. Download them again to repair them.
sing-turn-on = Turn on
sing-turn-off = Turn off
sing-reset = Reset
sing-vocals = Vocals
sing-preparing = Getting the vocals ready…
sing-full = Full vocals: nothing is running.
sing-failed = Sing stopped: { $error }
sing-on-cpu = Sing failed on the graphics card, so it runs on the CPU. That's slower and takes more memory.
sing-try-gpu = Try the graphics card again
sing-out-of-step = The vocals didn't line up with this song, so it plays as it is.
sing-jam = Only you hear this, not the others in the jam.
sing-model = Which vocals
sing-model-all = All vocals
sing-model-lead = Lead vocal only
sing-model-all-desc = Takes out every voice, backing vocals too.
sing-model-lead-desc = Keeps backing vocals and harmonies. A doubled or layered lead voice can stay in.
