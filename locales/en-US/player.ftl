### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Show time remaining
player-time-show-length = { $time }. Show song length
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explicit

# Codec, bitrate in kilobits per second, and decoder/output rates in kilohertz.
player-audio-details = Audio details
player-audio-opus = Opus
player-audio-aac-lc = AAC-LC
player-audio-mp3 = MP3
player-audio-unknown = Unknown
player-audio-codec-bitrate = { $codec } · ~{ $rate } kbps
player-audio-frequency = { $rate } kHz
player-audio-resampled = { $from } → { $to }
player-audio-resampled-through = { $from } → { $mixer } → { $to }
player-audio-channels = { $channels ->
    [one] { $channels } channel
   *[other] { $channels } channels
    }
player-audio-average-bitrate = { $rate } kbps (average)
player-audio-estimated-bitrate = ~{ $rate } kbps (estimated)
player-audio-detail-codec = Codec: { $codec }
player-audio-detail-itag = Itag: { $itag }
player-audio-detail-drc = YouTube DRC is active
player-audio-detail-bitrate = Bitrate: { $bitrate }
player-audio-detail-decoded = Decoded: { $rate } · { $channels }
player-audio-detail-output = Output: { $rate }
player-audio-detail-source = Source: { $source }
player-audio-detail-fallback = Fallback: { $reason }
player-audio-download = Downloaded file
player-audio-rss = RSS podcast
player-audio-hls = YouTube HLS
player-audio-ytdlp = YouTube backup
player-audio-youtube = YouTube
player-audio-fallback-file = The file stream stopped working. Switched to HLS.
player-audio-fallback-bot = YouTube requested a verification. Used the backup stream.
player-audio-fallback-premium = High quality requires YouTube Premium.
player-audio-fallback-premium-check = Couldn't check YouTube Premium.
player-audio-fallback-pending = High quality was still getting ready.
player-audio-fallback-deferred = Started at standard quality after recent tracks only offered standard quality.
player-audio-fallback-timeout = Timed out preparing high quality.
player-audio-fallback-solver = Couldn't prepare high quality.
player-audio-fallback-web = YouTube couldn't open the high-quality stream.
player-audio-fallback-decode = The high-quality Opus stream couldn't be decoded. Playing the next format.
player-audio-fallback-unavailable = YouTube didn't offer 256 kbps for this song.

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

player-audio-flac = FLAC
player-audio-lossless-label = { $codec } · { $depth }-bit / { $rate }
player-audio-local = Local file
player-audio-detail-depth = Bit depth: { $depth }-bit
player-audio-detail-resampling = Resample: { $rate }
player-audio-local-resampled = { $from } → { $to } kHz
player-audio-local-resampled-through = { $from } → { $mixer } → { $to } kHz
player-audio-detail-headroom = Headroom: { $gain }
player-audio-detail-replaygain = Loudness metadata: ReplayGain
