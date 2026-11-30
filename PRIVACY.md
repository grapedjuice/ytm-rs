# Privacy

ytm-rs has no accounts of its own and collects nothing about you. It only talks to the services below, and only for the features that need them:

- **YouTube Music and Google** (`music.youtube.com`, `youtube.com`, `youtubei.googleapis.com`, `googlevideo.com`, `googleusercontent.com`, `accounts.google.com`) for browsing, playback, likes, playlists, uploads and sign-in. Your sign-in cookie stays on your PC, in Credential Manager, Keychain or your keyring.
- **Better Lyrics** (`lyrics.api.dacubeking.com`, `unison.betterlyrics.org`) receives the song's YouTube ID, title, artist, album and length to find synced lyrics, and the lyric lines when you turn on translation or romanization.
- **Google Translate** (`translate.googleapis.com`, `clients5.google.com`) receives lyric lines that Better Lyrics couldn't translate or romanize.
- **AI lyrics translation**, only when you enable it in **Settings › Lyrics**, sends ordered lyric lines, language codes, and the model you select to your chosen provider. The request goes to Gemini (`generativelanguage.googleapis.com`), Claude (`api.anthropic.com`), OpenRouter (`openrouter.ai`), Grok (`api.x.ai`), DeepSeek (`api.deepseek.com`), or the HTTPS endpoint you configure. Your API key authenticates requests to that provider and is saved using the app's credential storage. The provider's own data handling applies.
- **SponsorBlock** (`sponsor.ajay.app`) receives the first four characters of a hash of the video's ID, to find non-music parts of music videos to skip. It never sees which video is playing.
- **Last.fm** (`ws.audioscrobbler.com`), only after you connect your Last.fm account, receives the songs you play (title, artist, album and when you played them).
- **ListenBrainz** (`api.listenbrainz.org`), only after you connect your ListenBrainz account, receives the songs you play (title, artist, album, length, YouTube Music link and when you played them).
- **Spotify** (`spotify.com`), only when you use **Transfer from Spotify**, to read the playlists you pick. Your Spotify sign-in stays on your PC. The transfer also downloads a public file from `code.thetadev.de` that it needs to read from Spotify.
- **Listen together** relay (`ytm-rs-jam.grapedjuice.workers.dev`, run on Cloudflare), only while you're in a room, receives the room code, the name you show in the room, the queue and the play state. No audio and no account details go through it. Room data is deleted when the room ends. The relay counts rooms and how many people are in each, with no names.
- **Shazam** (`amp.shazam.com`, run by Apple), only when you use **Recognize song** (experimental), receives a fingerprint of up to 12 seconds of what your computer is playing (the peaks of its sound, which can't be played back), with a random ID and a fixed placeholder location, not yours. The recording itself never leaves your computer. What Shazam names is then looked up on YouTube Music in a signed-out search, and opened as a search in the app, which is signed in like any other search you make.
- **GitHub** (`github.com`, `api.github.com`) to check for and download app updates (you can turn this off in **Settings › About › Updates**), and to download `yt-dlp` when an age-restricted song is played on an account without Premium.
- **Discord**, through the Discord app on your PC, when **Show what I'm playing on Discord** is on.
- **AirPlay speakers on your local network**, only when **Settings › Playback › Find speakers on your network** is on: the app looks for them (mDNS), and the one you pick in Play on receives the music you play, the app's name and your PC's network address. Nothing leaves your local network.

The app itself sends no analytics, telemetry or crash reports.
