### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Playback
settings-lyrics = Lyrics
settings-appearance = Appearance
settings-connections = Connections
settings-account = Account
settings-general = General
settings-keyboard-shortcuts = Keyboard shortcuts
settings-about = About
settings-content-and-ratings = Content & ratings
settings-advanced = Advanced
# The headings the categories are grouped under, down the side.
settings-group-listening = Listening
settings-group-look = Look
settings-group-accounts = Accounts
settings-group-app = App
settings-group-more = More
# The headings inside a category: Appearance has the first three, Playback and Lyrics one each.
settings-section-text = Text and size
settings-section-layout = Layout
settings-section-motion = Motion
settings-section-between-songs = Between songs
settings-section-translation = Translation and romanization
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Search results
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Content
settings-colours = Colors
settings-no-match = No settings match "{ $query }"
settings-title = Settings
settings-search-box = Search settings
settings-clear = Clear
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Restart to apply

## Account

settings-signed-in-desc = Signed in with Google. Your home feed, library and likes come from this account. Saved encrypted in Windows Credential Manager.
settings-signed-in-desc-system = Signed in with Google. Your home feed, library and likes come from this account. Saved in the system's keyring, or, if it can't be used, in a file only you can read.
settings-sign-out = Sign out
settings-channel = Channel
settings-channel-desc = Your Google account and each YouTube channel it manages have their own library, likes, history and recommendations.
settings-not-signed-in = Not signed in
settings-not-signed-in-desc = Sign in to get your home feed, library and likes.
settings-sign-in-with-google = Sign in with Google
settings-sign-in-finish = Finish signing in in the window that opened.
settings-sign-in-with-cookies = Sign in with cookies
settings-sign-in-with-cookies-desc = Paste the Cookie header from youtube.com or music.youtube.com in your browser.
settings-paste-cookies = Paste cookies
settings-open-in-browser = Open in browser
settings-cookie-instructions = Sign in at youtube.com or music.youtube.com in a private browser window and open the developer tools (F12, or ⌥⌘I on a Mac). Under Network, reload the page, click any request and copy its Cookie header. Then close the private window without signing out, so the browser stops using that sign-in.
settings-cookie-hint = Cookie header (SAPISID=…; SID=…)
settings-sign-in = Sign in
settings-no-channel = { $name } (No channel)
settings-another-channel = Another channel
settings-channel-not-during-transfer = Not while a transfer runs
settings-switching = Switching…
settings-music-premium = My account has YouTube Music Premium
settings-music-premium-desc = Turn on if songs are slow to start while signed in with Music Premium. They start through the faster built-in player, and if YouTube refuses one, it plays the usual way.

## Playback

settings-autoplay = Autoplay
settings-autoplay-desc = Keep playing similar songs when the queue ends.
settings-autoplay-from = Autoplay from
settings-autoplay-from-desc = Radio plays songs in the same style. Related adds one song at a time from "You might also like", so the music varies more.
settings-pick-up-queue = Pick up the queue from other devices
settings-pick-up-queue-desc = When nothing is playing here, bring in the queue you last played on your phone or elsewhere, paused. Needs Premium.
settings-resume-on-open = Resume playback when the app opens
settings-resume-on-open-desc = Play the last song on from where you left it, also when the app starts in the tray at sign-in.
settings-shuffle-mode = Shuffle mode
settings-shuffle-mode-desc = Balanced spreads artists and albums evenly across the queue. True random uses a plain random shuffle with no artist spacing.
settings-shuffle-mode-balanced = Balanced
settings-shuffle-mode-random = True random
settings-shuffle-unplayed-albums = Shuffle only unplayed album tracks
settings-shuffle-unplayed-albums-desc = When you turn on shuffle during an album, only tracks that haven't started playing in this queue are shuffled next.
settings-smart-shuffle = Smart shuffle
settings-smart-shuffle-desc = Allow cycling shuffle to Smart shuffle, mixing in songs like the one playing at a set interval. Turning this off removes mixed recommendations and keeps shuffle controls 2-state.
settings-shuffle-off = Shuffle off
settings-shuffle-tip-off = Shuffle off (click to shuffle)
settings-shuffle-tip-off-menu = Click to shuffle · Right-click for options
settings-shuffle-tip-on = Shuffle on (click to turn off)
settings-shuffle-tip-on-smart = Shuffle on (click for Smart shuffle)
settings-shuffle-tip-smart = Smart shuffle on (click to turn off)
settings-smart-shuffle-interval = Smart shuffle interval
settings-smart-shuffle-interval-desc = Number of queue songs to play before mixing in a recommended track (default: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } song
       *[other] { $count } songs
    }
settings-gapless-playback = Gapless playback
settings-gapless-playback-desc = Play consecutive songs without a pause between them, for albums and live sets that run together.
settings-crossfade-songs = Crossfade songs
settings-crossfade-songs-desc = Blend the end of each song into the start of the next.
settings-crossfade-length = Crossfade length
settings-crossfade-style = Crossfade style
settings-crossfade-style-desc = Blend at a steady rate, ease into and out of the fade, or switch the bass near the middle.
settings-crossfade-linear = Linear
settings-crossfade-smooth = Smooth
settings-crossfade-bass-swap = Bass swap
settings-crossfade-when-skipping = Crossfade when skipping
settings-crossfade-when-skipping-desc = Also fade into the next song when you skip ahead. Going back or picking a song still switches right away.
settings-skip-silence = Skip silence at the end
settings-skip-silence-desc = When a song goes quiet for a few seconds in its second half, go on to the next one. Skips long silent endings and the hidden tracks after them.
settings-keep-screen-on = Keep the screen on while music plays
settings-keep-screen-on-desc = While a song plays, the app asks the system to keep the display on, as it does for a music video. Either way, music asks the computer not to go to sleep.
settings-double-click-play = Double-click to play songs
settings-double-click-play-desc = A single click highlights a song row without entering selection mode; double-click (or click the cover's play icon) to play. Ctrl-click, Shift-click, or Select still pick rows.
settings-queue-up-next = Add to queue plays next
settings-queue-up-next-desc = Place tracks added to the queue ahead of remaining playlist and autoplay songs, in the order you add them. When this is off, they go before the first autoplay song to come, or at the end if there are none.
settings-keep-queued-on-play = Keep queued songs when playing something else
settings-keep-queued-on-play-desc = Keep tracks added with Play next or Add to queue ahead of the new playlist, album, or song instead of clearing them.
settings-hide-disconnected-outputs = Hide unavailable audio outputs
settings-hide-disconnected-outputs-desc = Hide disconnected HDMI and DisplayPort audio outputs that have no monitor plugged in.
settings-hide-explicit-songs = Hide explicit songs
settings-hide-explicit-songs-desc = Leave songs marked E out of lists, search, the queue and autoplay. Ones already playing finish.
settings-hidden-artists = Hidden artists
settings-hidden-artists-none = No artists are hidden. To hide one, use Hide artist on their page or in a song's menu.
settings-hidden-songs = Hidden songs
settings-hidden-songs-none = No songs are hidden. To hide one, use Hide song in its menu.
settings-personal-search = Personalized search results
settings-personal-search-desc = YouTube Music orders songs, videos and the top result for your account. Off, they come as they do signed out, which often finds exact titles better.
settings-playlist-suggestions = Suggested songs in playlists
settings-playlist-suggestions-desc = Under your own playlists, songs YouTube Music suggests for them, each with a button to add it.
settings-show-podcasts = Show podcasts
settings-show-podcasts-desc = Podcast shows and episodes: a Podcasts filter on Home, in search results, and the ones you've saved in your library.
settings-show-comments = Show comments
settings-show-comments-desc = A Comments tab in now playing, beside Up next and Lyrics: what people say about the song, Top or Newest, with replies. Signed in, you can comment, reply and like too.
settings-use-youtubes-restricted-mode = Use YouTube's Restricted Mode
settings-use-youtubes-restricted-mode-desc = Stricter: YouTube also leaves out whatever else it finds mature, not just explicit songs. Applies to pages loaded from now on.

## Song ratings

settings-song-ratings = Song ratings
settings-ratings-player-button = Dislike button in the player
settings-ratings-player-button-desc = Show the thumbs-down button beside the heart.
settings-ratings-list-icons = Rating icons in song lists
settings-ratings-list-icons-desc = Show ratings beside the duration. Hover over an unrated song to reveal its Like button.
settings-ratings-dim-disliked = Dim disliked songs
settings-ratings-dim-disliked-desc = Show disliked songs in muted colors in song lists.
settings-ratings-skip-disliked = Dislike skips to the next track
settings-ratings-skip-disliked-desc = Advance after YouTube Music confirms the dislike. Guests in Listen together follow the host’s playback.
settings-ratings-dislike-notices = Dislike notifications
settings-ratings-dislike-notices-desc = Show a message when a dislike is saved or removed.
settings-ratings-unlike-notices = Like removal notifications
settings-ratings-unlike-notices-desc = Show an Undo button before sending the removal to YouTube Music.
settings-ratings-safe-likes = Safe liked songs
settings-ratings-safe-likes-desc = Hold the like button to remove a like.
settings-ratings-hold-to-remove = Hold to remove like

## Sound

settings-sound = Sound
settings-volume-normalization = Volume normalization
settings-logarithmic-volume = Logarithmic volume
settings-logarithmic-volume-desc = Space the volume slider out the way ears hear loudness, so quiet levels aren't squeezed into its first few pixels.
settings-volume-step = Volume step
settings-volume-step-desc = How far a notch of the mouse wheel, or Volume up / down, moves the volume.
settings-fade-when-pausing = Fade when pausing
settings-fade-when-pausing-desc = Turn the music down when you pause, and back up when you play again, over a fifth of a second. Off, it stops and starts right away.
settings-high-quality-audio = High quality audio
settings-high-quality-audio-desc = 256 kbps instead of 128 kbps, for accounts with YouTube Premium. Applies from the next song.
settings-output-device = Play on
settings-output-device-desc = Where the music plays: this computer's speakers or headphones, or a speaker on your network (with Find speakers on your network on). One picked that isn't there leaves it to Windows' default until it's back.
settings-output-device-desc-system = Where the music plays: this computer's speakers or headphones, or a speaker on your network (with Find speakers on your network on). One picked that isn't there leaves it to the system's default until it's back.
settings-pinned-devices = Pinned devices
settings-pinned-devices-desc = Pins two sound cards; the keyboard shortcut switches playback between them. Set the shortcut in Settings > Keyboard shortcuts.
settings-pin-a = Pin A
settings-pin-b = Pin B
settings-pin-none = Nothing pinned
settings-this-computer = This computer
settings-on-your-network = On your network
settings-playing-on = Playing on { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Play on: { $name }
settings-connecting-to = Connecting to { $name }…
settings-couldnt-play-on = Couldn't play on { $name }: playing on this computer
settings-windows-default = Windows default
settings-system-default = System default
settings-not-connected = { $name } (not connected)
settings-normalization-off-desc = Songs play as loud as they were made. Normal brings them all to the same level, Loud to the same, higher one, and Quiet to the same, lower one.
settings-normalization-loud-desc = Songs play at the same, higher level, 3 dB above Normal: loud ones turned down less, and quiet ones up by as much as 6 dB.
settings-normalization-normal-desc = Songs play at the same level: loud ones turned down, as on YouTube Music, and quiet ones up by as much as 6 dB.
settings-normalization-quiet-desc = Songs play at the same, lower level: loud ones turned down further, so quiet ones rarely need turning up.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = This song: no loudness figure from YouTube, so it plays as it is.
settings-normalization-song-level = This song: already at the level.
settings-normalization-song-up = This song: turned up { $db } dB.
settings-normalization-song-down = This song: turned down { $db } dB.
settings-headphone-crossfeed = Headphone crossfeed
settings-headphone-crossfeed-desc = Let each ear hear a little of the other side's bass, as from speakers in front of you, so songs panned hard to one side are easier on the ears over headphones.
settings-mono-audio = Mono audio
settings-mono-audio-desc = Play both channels in each ear: for one earbud, or hearing in one ear.
settings-balance = Balance
settings-balance-desc = Move the sound toward the left or right ear. It stays as loud overall: the side it moves toward gets louder as the other gets quieter.
settings-centre = Center

## Equalizer

settings-equalizer = Equalizer
settings-equalizer-desc = Shape the sound from deep bass to treble. Only what you hear changes: not downloads, or what others in a jam hear.
settings-eq-active-output = Active output
settings-eq-output-identity-unavailable = Output identity unavailable.
settings-eq-output-profile = Profile for this output: { $profile }
settings-eq-song-profile = Remembered song EQ
settings-eq-profile-to-edit = Profile to edit
settings-eq-global-profile = Global fallback
settings-eq-use-global = Use the global profile
settings-eq-profile-limit = The maximum number of device profiles has been reached.
settings-eq-profile-active = { $profile } (active output)
settings-eq-profile-unavailable = { $device } (not connected)
settings-eq-song-override = This song's remembered equalizer is overriding the device profile.
settings-preset = Preset
settings-custom = Custom
settings-equalizer-preset = Equalizer preset
# The equalizer's presets.
settings-eq-flat = Flat
settings-eq-bass-boost = Bass boost
settings-eq-treble-boost = Treble boost
settings-eq-vocal = Vocal
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Electronic
settings-eq-acoustic = Acoustic
settings-eq-classical = Classical
settings-eq-late-night = Late night
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = Equalizer bands bass mids treble frequency
settings-prevent-clipping = Prevent clipping
settings-prevent-clipping-desc = Turn everything down by as much as the bands boost, so loud songs are less likely to crackle.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Speed and effects
settings-playback-speed-desc = Play songs faster or slower, in another key, with reverb or more bass, also from a button in the player bar. Lyrics stay in time. Back to normal each time Aeri starts, except for songs you had it remember.
settings-speed = Speed
settings-podcast-speed = Podcast speed
settings-podcast-speed-desc = Podcast episodes play at this speed instead, and it stays set when Aeri starts again. The player bar's speed changes it while an episode plays.
settings-keep-pitch = Keep the pitch
settings-keep-pitch-desc = Faster or slower without sounding higher or lower. Off, the pitch changes with the speed, like a record.
settings-transpose = Transpose
settings-transpose-desc = Higher or lower by semitones, at the same speed. 12 is an octave.
settings-reverb = Reverb
settings-reverb-desc = Songs sound as if played in a room or a hall. Only you hear it: downloads don't get it.
settings-reverb-room-size = Room size
settings-reverb-room = Room
settings-reverb-hall = Hall
settings-reverb-big-hall = Big hall
settings-bass-desc = Lifts the lows, on top of the equalizer. Only you hear it: downloads don't get it.
settings-playback-speed-jam-note = Back to normal while you're in a jam, so everyone hears the same song.
settings-playback-speed-phone-note = Your phone is playing, at its own speed and without these effects. They're back when the music plays on this computer.

## Remembered songs: those with an equalizer, speed and effects of their own.

settings-remembered-songs = Remembered songs
# In a song's list of settings, after its speed: { $preset } is an equalizer preset, "Custom" or "Off".
settings-remembered-eq = Equalizer: { $preset }
settings-remembered-forget = Forget
settings-remembered-forget-all = Forget all
settings-remembered-count =
    { $count ->
        [one] { $count } song
       *[other] { $count } songs
    }

## Sources: audio sources the listener adds themselves, asked for a song before YouTube Music. Aeri comes with none.

settings-sources = Sources
settings-sources-empty = Add an audio source of your own, and songs play from it when it has them. Aeri doesn't provide any sources.
settings-sources-note = Asked in this order, before YouTube Music. Changes apply from the next song.
settings-sources-downloads = Download from sources
settings-sources-downloads-desc = Songs you download come from your sources when they have them. The original file is kept unless downloads are set to MP3. Lossless files can be ten times the size or more, including songs downloaded automatically.
settings-source-address = Source address
settings-source-add = Add
settings-source-kept-note = The address is kept in Windows Credential Manager, or, if it can't be used, in a file only you can read.
settings-source-kept-note-system = The address is kept in the system's keyring, or, if it can't be used, in a file only you can read.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = Added { $name } ({ $host }).
# Under the source address, when it can't be added.
settings-source-bad-address = That isn't an address a source can have.
settings-source-insecure = Use an https:// address. Plain http:// only works on this computer or your home network.
settings-source-unreachable = Couldn't connect to that address. It may be down, or blocked by your network or internet provider.
settings-source-not-a-source = That address didn't answer as a source does.
settings-source-no-search = That source can't look up songs, so it can't be used.
settings-source-declined = This source doesn't accept requests from Aeri.
settings-source-already-added = That source is already in your list.
settings-source-save-failed = Couldn't save your sources: { $error }
# Under a source in the list, when its Test found that it works.
settings-source-answered = This source answered.

## Music videos

settings-music-videos = Music videos
settings-songs-not-videos = Play songs, not music videos
settings-songs-not-videos-desc = An official music video plays as its song, the album recording, when YouTube Music has one: no intros, skits or video-only edits. Lists still show what they hold.
settings-show-music-videos = Show music videos
settings-show-music-videos-desc = Music videos play as moving video, with their own sound and no lyrics. Turned off while songs play in their place, songs have no Song and Video switch in Now playing; music videos keep theirs.
settings-video-quality = Video quality
settings-video-quality-desc = Music videos play this sharp, or as close below it as the video comes. 1080p takes about three times the work of 720p, which a slower computer may not keep up with.
settings-ambient-light = Ambient light
settings-ambient-light-desc = Now playing glows with the video's colors around it.
settings-animated-covers = Animated covers
settings-animated-covers-desc = Some albums' covers move in Now playing, where Apple Music has a clip for them. Finding them sends each song's title and artist to Apple Music.
settings-hide-videos-in-search = Hide videos in search
settings-hide-videos-in-search-desc = Only songs, albums, artists and playlists in search results.
settings-home-music-videos = Show music videos on Home
settings-home-music-videos-desc = Include music video shelves and videos in your Home feed instead of hiding them.
settings-widescreen-home-videos = Widescreen thumbnails on Home
settings-widescreen-home-videos-desc = Show music videos on Home in 16:9 widescreen instead of cropping them into squares.
settings-skip-non-music-parts = Skip non-music parts
settings-skip-non-music-parts-desc = Jump over talking, skits and sponsor breaks in music videos, as marked by the SponsorBlock community. Album songs don't have any.

## Lyrics

settings-romanization = Romanization
settings-romanization-desc = Japanese, Korean, Chinese, Cyrillic and other scripts in Latin letters. Timed with the lyrics when the source has it.
settings-skip-romanization = Don't romanize these languages
settings-skip-romanization-desc = Keep the original script for these languages, even when the lyrics source doesn't name one. Translation still works.
settings-roman-only = Romanized lyrics only
settings-roman-only-desc = Show the romanization in place of each line. Keep the original where no romanization is available.
settings-translation = Translation
settings-translation-desc = Translated by Unison, or Google when it can't. Lyrics that ship their own translation use it.
settings-translate-into = Translate into
settings-translate-fallback = Fallback translation language
settings-translate-fallback-desc = Used when the song's lyrics are already in the main translation language.
settings-translate-fallback-none = None
settings-skip-translation = Don't translate these languages
settings-skip-translation-desc = Keep the original lyrics in these languages. Romanization still works.
settings-lyrics-look = Lyrics style
settings-lyrics-look-desc = Another installed theme's lyrics, while the rest of the app keeps yours.
settings-text-size = Text size
settings-text-size-desc = Make the lyrics larger or smaller. Works on top of the theme's own size.
settings-larger = Larger
settings-smaller = Smaller
settings-line-weight = Line weight
settings-line-weight-desc = How bold the lyrics are, in place of the theme's own.
settings-theme-default = Theme default
settings-lyrics-font = Lyrics font
settings-lyrics-font-desc = For the lyric lines only. Romanization and translation keep the app's font.
settings-lyrics-font-app = App's font
settings-weight-light = Light
settings-weight-regular = Regular
settings-weight-medium = Medium
settings-weight-semibold = Semibold
settings-weight-bold = Bold
settings-weight-extra-bold = Extra bold
settings-translation-size = Translation size
settings-translation-size-desc = Make translated and romanized lines larger or smaller next to the lyrics. 100% is the theme's own.
settings-quick-line-changes = Quick line changes
settings-quick-line-changes-desc = The next line snaps into place quickly, the Better Lyrics way. Off, each theme moves its lines at its own pace.
settings-lyrics-full-frame-rate = Lyrics at the screen's refresh rate
settings-lyrics-full-frame-rate-desc = Synced lyrics animate as fast as your screen refreshes, such as 144 fps on a 144 Hz monitor, instead of 60. Smoother on fast screens, for more CPU and graphics work.

## Lyrics timing

settings-lyrics-timing = Lyrics timing
settings-timing-offset = Timing offset
settings-timing-offset-desc = Shift all lyrics later (+) or earlier (−).
settings-word-synced-trim = Word-synced trim
settings-word-synced-trim-desc = Extra shift for syllable and word-synced lyrics.
settings-line-synced-trim = Line-synced trim
settings-line-synced-trim-desc = Extra shift for line-synced lyrics.
settings-later = Later
settings-earlier = Earlier

## Lyrics sources

settings-netease-source-desc = Finds the song on NetEase Cloud Music by its title, artist and length. Strong on Chinese songs, and often has a Chinese translation and romanization.
settings-lyrics-sources = Lyrics sources
settings-lyrics-sources-note = Tried in this order. Switch one off to skip it; the ⋯ menu in Now playing picks a different one for a single song.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) and KuGou (Legato) only work in official Aeri releases. The other sources work here too.
settings-lower = Lower
settings-higher = Higher

## Appearance

settings-mode-desc-windows = Light or dark pages, in any theme. System follows Windows' app mode. Now playing stays dark, over the album art.
settings-mode-desc = Light or dark pages, in any theme. System follows your system's setting. Now playing stays dark, over the album art.
settings-mode = Mode
settings-accent-desc-file = Follows the colors in theme.conf: the accent, the text and, if you like, the background. Save the file and the app follows in a couple of seconds. wallust or pywal can write it too.
settings-accent-desc-windows = The theme's color, your Windows accent color, a color file, or one you pick.
settings-accent-desc = The theme's color, a color file, or one you pick.
settings-accent-colour = Accent color
settings-edit-file = Edit file
settings-custom-accent-colour = Custom accent color
settings-accent-coloured-controls = Accent-colored controls
settings-accent-coloured-controls-desc = The play button and volume slider in the accent color, like the progress line.
settings-always-show-seek-knob = Always show the seek knob
settings-always-show-seek-knob-desc = The knob on the progress line stays up, not only when you point at it, in themes that have one.
settings-waveform-seek-bar = Waveform seek bar
settings-waveform-seek-bar-desc = See how loud the song is all along, over the progress line in Now playing, and elsewhere when you point at the line. It appears once the song has downloaded.
settings-quality-badge = Quality beside the song name
settings-quality-badge-desc = Show the audio quality pill next to the song title instead of Now playing's header.
settings-centered-search-bar = Centered search bar
settings-centered-search-bar-desc = Put the search box in the middle of the top bar, instead of beside the navigation buttons.
settings-artist-column = Artist column in song lists
settings-artist-column-desc = Show artists in their own column on wide song lists instead of under the title.
settings-playlist-track-numbers = Track numbers in playlists
settings-playlist-track-numbers-desc = Show each song's position number to the left of its cover in playlists.
settings-hide-covers = Hide cover art
settings-hide-covers-desc = Leave every cover as its neutral tile and fetch none, so the backdrop and accent colors come from the theme instead of the song.
settings-animated-background = Animated background
settings-animated-background-desc = The album art slowly drifts behind everything, in themes whose background moves.
settings-background-speed = Background speed
settings-background-speed-desc = How fast the background drifts, in themes whose background moves. 100% is the theme's own.
settings-faster = Faster
settings-slower = Slower
settings-background-brightness = Background brightness
settings-background-brightness-desc = Make the album art behind Now playing and the pages brighter or darker. 100% is the theme's own.
settings-brighter = Brighter
settings-darker = Darker
settings-animation-speed = Animation speed
settings-animation-speed-desc = How fast pages, menus and panels move and fade in. Lyrics keep time with the song. 100% is the theme's own.
settings-high-refresh = High refresh rate
settings-high-refresh-desc = Playback and animations run as fast as your screen refreshes, such as 120 fps. Uses more power while the window is visible.
settings-smooth-scrolling = Smooth scrolling
settings-smooth-scrolling-desc = A mouse wheel's notches glide. Off, each one scrolls at once. Touchpads scroll the same either way.
settings-always-show-scrollbars = Always show scrollbars
settings-always-show-scrollbars-desc = Show scrollbars even in themes that hide them.
settings-compact-collection-actions = Compact playlist header actions
settings-compact-collection-actions-desc = Use icon buttons for Library and Download, move Select and Radio into the overflow menu, and put the find box and Sort on a row of their own above the songs.
settings-rubber-band-scrolling = Rubber band scrolling
settings-rubber-band-scrolling-desc = A page pulls past its top or bottom and springs back. Off, it stops at its ends.
settings-flat-background = Flat background
settings-flat-background-desc = One color behind the pages and Now playing, with no album art and no gradient.
settings-flat-background-colour = Background color
settings-frosted-glass = Frosted glass
settings-frosted-glass-desc = Menus and floating bars blur what's behind them, in themes that use it. Off, they're a little more solid.
settings-np-playlist = Playlist link in Now playing
settings-np-playlist-desc = When Up next is hidden, show the playlist in the header. Click its name to find the current song.
settings-up-next-beside-lyrics = Up next beside lyrics
settings-up-next-beside-lyrics-desc = In Now playing, the Lyrics and Queue buttons (and L and Q) can be on together, with the queue in a column beside the lyrics. Needs a wide window, and a theme that shows the cover beside the lyrics.
settings-np-look = Now playing look
settings-np-look-desc = How Now playing shows the song. The dots under the cover change it too.
settings-np-rest = Fade out the controls
settings-np-rest-desc = In Now playing, the buttons, the player bar and the mouse pointer fade away while music plays and nothing moves. Move the mouse to bring them back.
settings-lyrics-hide-bar = Hide the player bar in lyrics
settings-lyrics-hide-bar-desc = In Now playing, the bar slides away while lyrics show. Point at the bottom of the window to bring it back.
settings-lyrics-hide-title = Hide the title and artist in lyrics
settings-lyrics-hide-title-desc = In Now playing, the cover stands on its own while lyrics show.
settings-classic-title-bar = Classic title bar
settings-classic-title-bar-desc = Square window buttons along the top right, instead of in a notch. Now playing's buttons and the account button sit beside them.
settings-pulse-with-the-music = Pulse with the music
settings-pulse-with-the-music-desc = The background swells with the beat, in themes whose background moves.
settings-visualizer = Visualizer
settings-visualizer-desc = Bars along the bottom of Now playing move with the music, in the accent color.
settings-dim-bright-covers = Dim bright covers
settings-dim-bright-covers-desc = Darkens the background when the album art is bright, so the lyrics and titles over it stay easy to read. Dark covers are left as they are.
settings-font = Font
settings-font-desc = For the whole app and the lyrics. Any font installed on this PC works, e.g. one made for your language.
settings-themes = Themes
settings-themes-included-note = Each theme restyles the background, lyrics, cover, player bar and the rest of the app, and every setting above works in all of them. Aeri comes with these two, and you can install more below.
settings-zoom = Zoom
settings-zoom-desc = Makes everything bigger or smaller. Ctrl + plus and Ctrl + minus do the same, and Ctrl + 0 goes back to 100%.
settings-zoom-desc-mac = Makes everything bigger or smaller. Cmd + plus and Cmd + minus do the same, and Cmd + 0 goes back to 100%.
settings-window-material-desc = Windows 11's material behind the pages, in place of the theme's background.
settings-window-material-desc-needs-opengl = Windows 11's material behind the pages. Needs OpenGL, not Vulkan.
settings-window-material = Window material
settings-window-material-restart-desc = The window gets its new material from the next start.
settings-themes-font = Theme's font
settings-installed-on-this-pc = Installed on this PC
settings-looking-for-fonts = Looking for fonts…

## Mini player

settings-pill-mini-player-desc = Experimental. A small pill that shows its controls when you point at it. Double-click it for the full window.
settings-pill-mini-player-desc-needs-opengl = Experimental. A small pill that shows its controls when you point at it. Needs OpenGL, not Vulkan.
settings-mini-player = Mini player
settings-auto-mini-player = Switch to mini player when unfocused
settings-auto-mini-player-desc = When you switch to another app, the window becomes the mini player. Coming back to Aeri brings back the full window; clicking the mini player keeps it.
settings-pill-mini-player = Pill mini player
settings-mini-autohide = Auto-hide controls
settings-mini-scroll-action = Scroll action
settings-mini-scroll-action-desc = What scrolling over the mini player does.
settings-mini-scroll-volume = Volume
settings-mini-scroll-seek = Seek track
settings-mini-swipe = Swipe to a corner
settings-mini-autohide-desc = In lyrics mode, the top bar and player controls slide away, leaving only the lyrics. They come back while you point at the mini player.
settings-mini-next-line = Show the next lyric line
settings-mini-next-line-desc = Show the next line below the current one in a dimmer color when both lines fit.
settings-mini-translation = Show lyric translations
settings-mini-translation-desc = When translation is on in Lyrics, show the translation below each line on the card or in its place on the pill.
settings-mini-pill-extended = Keep the pill extended in lyrics mode
settings-mini-pill-extended-desc = The mini player stays at its hovered width while lyrics are showing, giving the line more room. Pointing at it still shows the controls.
settings-mini-pill-snap = Snap into place after a drag
settings-mini-pill-snap-desc = A pill you drop near a corner of the screen, or near the middle of its top or bottom edge, slides into that spot. Dropped anywhere else, it stays where you put it.
settings-mini-cover-bg = Cover art background
settings-mini-cover-bg-desc = The song's cover art fills the mini player card, dimmed behind the lyrics and controls.
settings-mini-cover-blur = Cover blur index
settings-mini-cover-opacity = Cover opacity
settings-mini-pill-opacity = Pill opacity
settings-mini-pill-opacity-desc = How solid the pill's background is, and the card's without cover art. The text, cover and buttons stay solid.
settings-mini-scale = Mini player scale
settings-mini-scale-desc = Size of the mini player's text, artwork and controls, independent of the main window's zoom. Ctrl + plus / minus / 0 also adjusts it while the mini player is open.
settings-keep-on-top = Keep on top
settings-keep-on-top-desc = The mini player stays above other windows.
settings-mini-all-spaces = Show on all desktops
settings-mini-all-spaces-desc = Turn this off to keep the pinned mini player on one desktop.
settings-mini-over-fullscreen = Show over full screen apps
settings-mini-over-fullscreen-desc = The pinned mini player also stays above apps in full screen.
settings-pill-mini-player-restart-desc = The mini player changes style from the next start.
settings-keep-on-top-wayland = Keep on top on Wayland
settings-keep-on-top-wayland-desc = Wayland doesn't let apps keep their window above others, so the app opens through XWayland instead. Touchpad scrolling doesn't coast there, and text can look softer with fractional scaling.
settings-keep-on-top-wayland-restart-desc = The window changes from the next start.

## App icon

settings-app-icon-note-linux = Changes the icon in the app menu, on the window and in the tray
settings-app-icon-note = Changes the icon on the window, taskbar, tray and Start menu
settings-app-icon-note-desktop = The desktop shortcut was installed for all users, so it keeps the icon it was installed with
settings-app-icon = App icon
settings-preview = Preview
settings-preview-desc = How it looks on the taskbar and in the tray.
settings-app-icon-named = App icon: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Classic
settings-app-icon-smile-ring = Smile ring
settings-app-icon-rust-gear = Rust gear
settings-app-icon-waveform = Waveform
settings-app-icon-record = Record
settings-app-icon-lit-line = Lit line
settings-app-icon-duet = Duet
settings-app-icon-warp = Warp

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Let a Stream Deck plugin or another app on this computer control playback and show the lyrics.
settings-stream-deck-playlists = Manage playlists
settings-stream-deck-playlists-desc = Let a Stream Deck plugin or other controller list your playlists and add songs to them.
# The heading above Aeri Link, the direct connection with Aeri on a phone. The phone's own help calls it by this name.
settings-link-phone = Aeri on your phone
# A name, like the app's own.
settings-link = Aeri Link
settings-link-desc = Play on this computer or a phone you pair, control either from the other and keep both in sync, on your home network.
settings-link-pair = Pair a phone
settings-link-pair-desc = Get a code to type on the phone. Both need to be on the same network.
settings-link-show-code = Show code
# A notice once a phone typed the code. { $name } is the phone's name.
settings-link-paired = Paired with { $name }.
# Under a paired phone's name: it's connected at this moment, or when it last was.
settings-link-here-now = Connected now
settings-link-here-moment = Last here a moment ago
settings-link-here-minutes =
    { $count ->
        [one] Last here { $count } minute ago
       *[other] Last here { $count } minutes ago
    }
settings-link-here-hours =
    { $count ->
        [one] Last here { $count } hour ago
       *[other] Last here { $count } hours ago
    }
settings-link-here-days =
    { $count ->
        [one] Last here { $count } day ago
       *[other] Last here { $count } days ago
    }
# The button beside a paired phone's name: it has to be paired again to connect after this.
settings-link-forget = Forget
# A notice after that, when it couldn't be saved. { $name } is the phone's name.
settings-link-not-forgotten = Couldn't forget { $name } for good, so it will be back the next time Aeri starts.
# The heading above the paired phones in the "Play on" menu, where a click moves the music to one.
settings-link-your-phone = Your phone
# There, under the name of a phone that isn't connected. "It" is the phone.
settings-link-open-there = Open Aeri on it to connect
# There, under the name of the phone that plays, while the connection to it is lost.
settings-link-reconnecting = Reconnecting…
# The player bar's "Play on" button then. { $name } is the phone's name.
settings-link-reconnecting-to = Reconnecting to { $name }…
# A notice when the phone { $name } didn't take over the music: it plays on here.
settings-link-not-moved = Couldn't move the music to { $name }
# A notice when the music, which plays on the phone { $name }, didn't come back to this computer.
settings-link-not-back = Couldn't bring the music back from { $name }
# A notice when a song that's a file on this computer was to play on the phone { $name }.
settings-link-cant-play = { $name } can't play files from this computer
# In place of its title, a song that only exists on the phone { $name }, which plays it.
settings-link-their-song = A song on { $name }
# The sources are the ones added under Playback › Sources. { $name } is the phone's name.
settings-link-share-sources = Share my sources with { $name }
settings-link-share-sources-desc = Sends your sources' addresses, with any key in them, to { $name } over the encrypted connection.
# After the line above, for sources whose address is of this computer itself.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } source on this computer itself is left out.
       *[other] { $count } sources on this computer itself are left out.
    }
# A notice when sources arrived from the phone { $name }.
settings-link-sources-added =
    { $count ->
        [one] Added { $count } source from { $name }. It's on, but not used for downloads.
       *[other] Added { $count } sources from { $name }. They're on, but not used for downloads.
    }
# { $name } is the phone's name.
settings-link-share-plays = Share my listening history with { $name }
settings-link-share-plays-desc = Sends the plays of your history to { $name }, and takes its own in, over the encrypted connection. It's off until you turn it on, here and on { $name }, because a history joined with another one is hard to take apart again.
# The button that sends what has changed here and asks for what has changed there, in everything the phones keep the same.
settings-link-sync = Sync now
settings-link-sync-desc = Send the phones what has changed here, and ask for what has changed there, now rather than as it happens.
# A notice when that was done.
settings-link-sync-done = Everything that syncs was looked through, and the phones told.
# The notice instead, when no phone is connected to tell.
settings-link-sync-none = No phone is connected, so nothing was synced. Open Aeri on your phone, on the same network.
settings-lastfm-connected = Scrobbling what you play to { $name }'s profile.
settings-lastfm-allow = Allow Aeri on the Last.fm page that opened in your browser.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm wasn't allowed in time
settings-lastfm-desc = Scrobble what you play to your Last.fm profile.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm isn't available in this build of Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm signed you out. Connect it again in Settings to keep scrobbling.
settings-disconnect = Disconnect
settings-connect = Connect
settings-listenbrainz-connected = Sending what you play to { $name }'s profile.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Sending what you play to { $name }'s profile on { $server }.
settings-listenbrainz-desc = Send what you play to your ListenBrainz profile.
settings-user-token = User token
settings-listenbrainz-token-hint = Paste your ListenBrainz user token
settings-listenbrainz-token-link = Get your token on listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = paste your user token first
settings-listenbrainz-token-refused = ListenBrainz didn't accept that token
settings-listenbrainz-server = Server
settings-listenbrainz-server-hint = Leave empty for ListenBrainz, or paste another server's API address
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = the server should be a web address, such as https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = that server address doesn't answer like the ListenBrainz API

## Language

# { $language } is the system's language, in its own name.
settings-language-system = System ({ $language })
settings-language = Language
settings-language-desc = The app's own words. Song titles, names and YouTube Music's shelves come in the Song info language below.
settings-language-restart-desc = The app changes language from the next start.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Song info
settings-song-info-language = Song info language
settings-song-info-language-desc = The language song titles, artist and album names and YouTube Music's shelves come in, where YouTube Music has them in it.
settings-song-info-country = Song info country
settings-song-info-country-desc = The country charts and recommendations are for.

## Sharing: what Copy link and Share hand out.

settings-sharing = Sharing
settings-youtube-links = Copy as YouTube links
settings-youtube-links-desc = Copied and shared links point at youtube.com instead of music.youtube.com.
settings-hidden-home = Hidden on Home
settings-hidden-home-none = Nothing is hidden. To hide a section on Home, use the ⋮ next to its title.
settings-hidden-home-show = Show

## Window

settings-window = Window
settings-window-on-top = Keep the window on top
settings-window-on-top-desc = The full window stays above other windows. The mini player has its own setting.
settings-open-on = Open on
settings-open-on-desc = The page the app starts on. The Library's own tabs need you signed in, except Downloads; signed out, the app opens on Home.
settings-home = Home
settings-close-to-tray-desc-linux = Keeps an icon in the tray. Clicking × hides the window there and keeps the music playing. Click the icon to show or hide it, or use its menu to show, hide or quit. On some desktops, such as GNOME, a click opens the menu. The mouse wheel over the icon changes the volume, where the desktop passes it on. Clicking the song in the system's media controls brings it back too, and Ctrl+Q quits.
settings-close-to-tray-desc-macos = Keeps an icon in the menu bar. Clicking × hides the window there and keeps the music playing. Click the icon to show or hide it, or right-click it to hide, show or quit. Scrolling over the icon changes the volume.
settings-close-to-tray-desc = Keeps an icon in the tray. Clicking × hides the window there and keeps the music playing. Click the icon to show or hide it, or right-click it to hide, show or quit.
settings-close-to-tray = Close to tray
settings-autostart = Open when you sign in
settings-autostart-desc = Starts the app when you sign in to your computer. In the tray turns on Close to tray as well.
settings-autostart-off = Off
settings-autostart-window = In a window
settings-autostart-minimized = Minimized
settings-autostart-tray = In the tray
settings-autostart-failed = Couldn't change what starts with your computer: { $error }
settings-tray-click-plays = Click the tray icon to play or pause
settings-tray-click-plays-desc = A click on the icon plays or pauses, a moment later, instead of showing or hiding the window. A double-click shows or hides it, as does a click with nothing to play.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = This desktop has no tray to put the icon in. On GNOME, the AppIndicator extension adds one.
settings-song-notifications-desc = When a new song starts while the window is minimized, in the tray or behind other windows, show its title, artist and cover in a notification.
settings-song-notifications-unavailable = Needs the installed app: Windows only shows notifications from apps in the Start menu.
settings-song-notifications = Song notifications
settings-media-controls = Media controls
settings-media-controls-desc = Shows the song in the system's media controls, such as the overlay Windows shows for the media and volume keys. When off, the keyboard's media keys no longer reach the app.
settings-close-to-tray-restart-desc = On Wayland the window can only hide in the tray and come back after a restart. Until then × minimizes it.
settings-title-bar = Title bar
settings-title-bar-desc = Who draws the window's title bar and buttons. Automatic uses Aeri's where the desktop draws none (GNOME on Wayland).
settings-title-bar-restart-desc = The title bar changes from the next start.
settings-collapse-sidebar = Collapse sidebar
settings-collapse-sidebar-desc = Show only icons in the sidebar, for narrow windows. The menu button at its top does the same.
settings-draw-with = Draw with { $api }
settings-renderer-restart-desc = The app draws with the new renderer from the next start.
settings-disable-rtss = Disable RTSS overlay
settings-disable-rtss-desc = Ask RivaTuner Statistics Server not to show its FPS and hardware overlay over this window.
settings-settings-file = Settings file
settings-settings-file-desc = Save your preferences to a file, or bring them in from one, e.g. on another computer. Your sign-in and account aren't in it, nor this computer's window, audio device and download folder. Importing restarts the app.
settings-export-settings = Export…
settings-import-settings = Import…
settings-export-settings-title = Export settings
settings-import-settings-title = Import settings
settings-rtss-restart-desc = The RTSS overlay setting takes effect from the next start.

## Downloads

settings-downloads = Downloads
settings-downloads-note = Download songs from their menu, or whole albums and playlists from their page. They're saved at the best quality your account gets, tagged with their cover art, and play from the file, even offline.
settings-download-folder = Download folder
settings-change = Change
settings-open = Open
settings-download-liked = Download liked songs
settings-download-liked-desc = Songs you like are downloaded right away. When this is switched on, and each time the app starts, the liked songs not downloaded yet are too. Signed in only; about 4 MB a song.
settings-keep-downloaded-playlists = Keep downloaded playlists synced
settings-keep-downloaded-playlists-desc = Downloading a playlist also turns on Keep downloaded, so songs added to it later are downloaded too. Signed in only.
settings-kept-cleanup = Delete songs that leave kept playlists
settings-kept-cleanup-desc = Deletes a song's file when it leaves a playlist kept downloaded, or is unliked with Download liked songs on. Songs you downloaded yourself or another kept playlist has stay, as do songs downloaded before this was on.
settings-folder-per-list = Put albums and playlists in their own folder
settings-folder-per-list-desc = Downloading an album or playlist from its page or menu saves its songs in a folder named after it. Songs downloaded already stay where they are.
settings-folder-per-artist = Put albums in a folder for their artist
settings-folder-per-artist-desc = With the setting above on, an album's folder goes inside one named after its artist. Albums with no one artist on every song, and playlists, stay in the downloads folder. Albums downloaded already stay where they are.
settings-file-lyrics = Lyrics in the file
settings-file-lyrics-desc = Downloaded songs carry the lyrics you see for them, for other music players. Timed lyrics are saved as LRC.
settings-file-lyrics-synced = Timed
settings-file-lyrics-plain = Words only
settings-file-lyrics-off = None
settings-file-format = File format
settings-file-format-desc = For songs downloaded from now on. AAC plays almost everywhere. Opus sounds a little better at the same size, but some players and devices don't play it.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (converted)
settings-file-format-mp3-desc = For songs downloaded from now on. MP3 plays on every player and device, but it's converted from YouTube's stream, so it sounds a little worse than AAC or Opus and the files are larger.
settings-no-opus = When a song has no Opus
settings-no-opus-desc = A few songs only come as AAC.
settings-no-opus-aac = Save it as AAC
settings-no-opus-skip = Skip it
settings-opus-as-ogg = Save Opus downloads as .ogg
settings-opus-as-ogg-desc = Use the .ogg file extension instead of .opus for better compatibility with other players. No conversion happens; audio, cover art, metadata, and lyrics stay identical.
settings-opus-as-ogg-prompt = Rename { $count } existing .opus file(s) to .ogg too?
settings-opus-as-ogg-rename = Rename now
settings-opus-as-ogg-keep = Keep as .opus
settings-opus-as-ogg-renamed = Renamed { $count } .opus file(s) to .ogg.

## Network

settings-network = Network
settings-backup-stream = Backup stream when songs stop
settings-backup-stream-desc = Signed in, when YouTube stops a song with a bot check (this can happen on a VPN), play it from a stream that comes with the video. Uses more data.
settings-local-network = Find speakers on your network
settings-local-network-desc = Look for AirPlay, Chromecast and DLNA speakers (many TVs and smart monitors are one) on your network, so the music can play on them. Your firewall may ask once to let the app through.
settings-local-network-hint = Your firewall may ask to let the app through
settings-airplay-searching = Looking for speakers…
settings-speakers-searching-more = Looking for more…
settings-speakers-none = No speakers found
settings-backup-stream-prompt-title = Playback stopped
settings-backup-stream-prompt-body = YouTube stopped this song with a bot check, which can happen on a VPN. A backup stream can play it instead. It comes with the video, so it uses more data.
settings-backup-stream-prompt-enable = Turn on and retry
settings-backup-stream-prompt-settings = Settings
settings-backup-stream-prompt-dismiss = Not now
settings-proxy = Proxy
settings-proxy-use-system = Use Windows settings
settings-proxy-use-system-system = Use system settings
settings-proxy-off = No proxy
settings-proxy-desc = Send everything Aeri fetches through a proxy: songs, lyrics, sign-in and Listen together.
settings-proxy-windows-uses = Windows is set to use { $proxy }.
settings-proxy-windows-none = Windows isn't set to use a proxy, so Aeri connects directly.
settings-proxy-environment-sets = The environment sets { $proxy }.
settings-proxy-environment-none = No HTTPS_PROXY or ALL_PROXY is set, so Aeri connects directly.
settings-windows-proxy = Windows proxy
settings-system-proxy = System proxy
settings-proxy-address = Proxy address
settings-address = Address
settings-saved = Saved
settings-save = Save
settings-proxy-password-note = A password in the address is kept in Windows Credential Manager.
settings-proxy-password-note-system = A password in the address is kept in the system's keyring, or, if it can't be used, in a file only you can read.
settings-checking = Checking…
settings-proxy-test-desc = Checks that YouTube Music answers through this setting.
settings-test-connection = Test connection
settings-test = Test
settings-test-working = Working: YouTube Music answered in { $ms } ms.
settings-test-failed = Didn't connect: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = that isn't a proxy address, like http://127.0.0.1:8080
settings-proxy-scheme = use an http:// or socks5:// address
settings-proxy-no-host = the address needs a host
settings-proxy-no-port = the address needs a port, like :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = nothing is answering at { $address }. Is the proxy running?
settings-proxy-timed-out = the proxy didn't answer in time.
settings-proxy-sign-in-refused = the proxy didn't accept the username or password.
settings-proxy-not-found = couldn't find that proxy's address.
settings-proxy-restart-desc = The new proxy setting is used from the next start.
settings-dns = DNS over HTTPS
settings-dns-desc = Look up server addresses over HTTPS instead of the system DNS. Ignored when a proxy is active.
settings-dns-desc-macos = Look up server addresses over HTTPS instead of the system DNS. Ignored when a proxy is active; sign-in windows still use the system DNS on macOS.
settings-dns-system = Use system DNS
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = DNS-over-HTTPS URL
settings-dns-custom-note = Any RFC 8484 DNS-over-HTTPS server address (https://).
# Under the DNS URL, when it isn't a valid DoH address.
settings-dns-not-an-address = that isn't a DNS-over-HTTPS URL, like https://1.1.1.1/dns-query
settings-dns-scheme = use an https:// address
settings-dns-no-host = the address needs a host
settings-dns-restart-desc = The new DNS setting is used from the next start.

## Storage

settings-cache-cleared = Cache cleared: { $size } freed
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Less than 1 MB
settings-storage = Storage
settings-clearing = Clearing…
settings-measuring = Measuring…
settings-cache = Cache
settings-clear-cache = Clear cache
settings-audio-cache = Keep played songs on disk
settings-audio-cache-desc = Songs you play are kept in the cache, so playing one again doesn't download it again. Downloads still come first. Turned off, the songs kept stay until you clear the cache.
settings-audio-cache-limit = Space for played songs
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } of { $limit } used
settings-audio-cache-folder = Played songs folder
settings-audio-cache-folder-desc = Where songs you play are kept on disk. Inside a folder you pick, a folder named aeri_audio_cache is kept. Changing it moves the songs already kept to the new folder.
settings-audio-cache-folder-reset = Reset to default
settings-history = Keep listening history
settings-history-desc = Notes what you play and how much of it you hear, for your listening stats. It stays on this computer unless you share it with a phone over Aeri Link. Turned off, nothing new is noted.
settings-history-data = Listening history
settings-clear-history = Clear history
settings-export-history = Export history
settings-history-cleared = Listening history cleared
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] Exported { $count } play
   *[other] Exported { $count } plays
}

## Keyboard shortcuts

settings-play-pause = Play / pause
settings-space = Space
settings-next-previous-song = Next / previous song
settings-ctrl = Ctrl
settings-cmd = Cmd
settings-volume-up-down = Volume up / down
settings-shortcut-seek = Back / forward 5 seconds in the song
settings-shortcut-jump = Jump to 0%, 10% … 90% of the song
settings-shortcut-now-playing = Open / close now playing
settings-shortcut-device = Switch between the two pinned output devices
settings-shortcut-like = Like the song playing, or remove its like
settings-shortcut-shuffle = Shuffle / Smart shuffle / off
settings-shortcut-command-palette = Command palette: pages, settings, playlists and actions
settings-shortcut-open-settings = Open Settings
settings-shortcut-toggle-window = Show or hide the window
settings-other-keyboard-shortcuts = Other in-app keyboard shortcuts
settings-search = Search
settings-shortcut-find-in-list = Find in a song list
settings-shift = Shift
settings-lyrics-and-now-playing = Lyrics and now playing
settings-shortcut-queue = Show / hide the queue
settings-shortcut-full-screen = Full screen in now playing: the lyrics, or a video
settings-shortcut-video-fill = A full screen video: fill the screen, or fit it
settings-mini-player-on-off = Mini player on / off
settings-back-forward = Back / forward
settings-alt = Alt
settings-option = Option
settings-shortcut-back-forward-mouse = Back / forward with the mouse
settings-side-buttons = Side buttons
settings-refresh-the-page = Refresh the page
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Zoom in / out
settings-shortcut-zoom-reset = Zoom back to 100%
settings-shortcut-leave = Leave full screen, now playing or selecting
settings-shortcut-undo = Undo what the last message offers to undo
settings-shortcut-quit = Quit, even with Close to tray on
settings-esc = Esc

## Updates

settings-updates = Updates
settings-updates-dev-build = Updates only work in the installed or portable app (this is a development build).
settings-checking-for-updates = Checking for updates…
settings-up-to-date = You're on the latest version ({ $version }).
settings-update-downloading = Downloading { $version }… { $percent }%
settings-update-ready = Version { $version } is ready. It installs when you close Aeri.
settings-update-available = Version { $version } is out. { $step }
settings-update-failed = Couldn't check for updates: { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub is limiting update checks from your network. Try again in { $minutes } minute.
   *[other] GitHub is limiting update checks from your network. Try again in { $minutes } minutes.
}
settings-version = Version { $version }.
settings-automatic-updates-desc-packaged = Check for new versions and tell you when one is out.
settings-automatic-updates-desc = Download new versions in the background and install them when you close the app.
settings-automatic-updates = Automatic updates
settings-update-channel = Update channel
settings-nightly = Nightly
settings-stable = Stable
settings-status = Status
settings-restart-to-update = Restart to update
settings-download = Download
settings-check-now = Check now
settings-another-copy = Another copy
settings-another-copy-desc = Aeri is also installed from { $kind }. To remove that copy, run { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = the .deb
settings-another-copy-arch = the Arch package
settings-another-copy-rpm = the .rpm
settings-whats-new = What's new
settings-whats-new-in = What's new in { $version }

## About

settings-about-tagline = A fast, native YouTube Music client.
settings-copy = Copy
settings-copy-version-tip = Double-click to copy the version
settings-version-copied = Version copied
settings-log-files = Log files
settings-log-files-desc = This run's aeri.log and the last run's aeri.prev.log, to attach to a bug report.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou and Better Lyrics TTML
settings-about-themes-credit = Made by the community, many adapted from the Better Lyrics theme store; each card credits its creators
settings-background = Background
settings-about-background-credit = A port of Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Fonts and icons
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] { $shown } download and counting
   *[other] { $shown } downloads and counting
}
settings-counting-downloads = Counting downloads…

settings-sing-desc = Sing's download: { $size }
settings-sing-none = Not downloaded
settings-sing-remove = Remove
settings-sing-removed = Removed Sing's download
settings-sing-remove-failed = Couldn't remove all of Sing's download: { $error }
