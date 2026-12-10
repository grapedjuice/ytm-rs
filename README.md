<div align="center">
  <img src="assets/icon/icon.png" alt="ytm-rs app icon" width="96">
  <h1>ytm-rs</h1>
  <p><strong>YouTube Music in a fast, native desktop app.</strong></p>
  <p>Built in Rust with egui and rodio. No Electron, no browser-based player, and around 130 MB of memory while playing.</p>

  <p>
    <a href="https://github.com/grapedjuice/ytm-rs/releases/latest"><img src="https://img.shields.io/github/v/release/grapedjuice/ytm-rs?style=flat-square&color=ff4e45" alt="Latest release"></a>
    <a href="https://github.com/grapedjuice/ytm-rs/releases"><img src="https://img.shields.io/github/downloads/grapedjuice/ytm-rs/total?style=flat-square&color=ff4e45" alt="Downloads"></a>
    <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-333?style=flat-square" alt="Platforms">
    <a href="LICENSE"><img src="https://img.shields.io/github/license/grapedjuice/ytm-rs?style=flat-square&color=333" alt="License: GPL-3.0"></a>
    <a href="https://ko-fi.com/grapedjuice"><img src="https://img.shields.io/badge/Ko--fi-support-ff4e45?style=flat-square&logo=kofi&logoColor=white" alt="Support on Ko-fi"></a>
    <a href="https://discord.gg/wj9ycNgHV6"><img src="https://img.shields.io/badge/Discord-join-5865f2?style=flat-square&logo=discord&logoColor=white" alt="Join the Discord"></a>
  </p>

  <p>
    <a href="https://grapedjuice.github.io/ytm-rs/">Website</a> ·
    <a href="https://github.com/grapedjuice/ytm-rs/releases/latest">Download</a> ·
    <a href="#features">Features</a> ·
    <a href="#installation">Installation</a> ·
    <a href="#building-from-source">Build from source</a> ·
    <a href="https://github.com/grapedjuice/ytm-rs/discussions">Discussions</a> ·
    <a href="https://discord.gg/wj9ycNgHV6">Discord</a>
  </p>
</div>

<p align="center">
  <img src="docs/readme/v2/hero.jpg" alt="ytm-rs playing Espresso by Sabrina Carpenter with synced lyrics in the Apple Music theme, in front of the Home page, with the mini player floating over both" width="100%">
</p>

## Why ytm-rs

Most YouTube Music desktop apps are the website running in a hidden browser. ytm-rs draws everything itself, so it starts quickly, stays light and leaves your memory for everything else.

| | ytm-rs | YouTube Music in Chrome | Pear Desktop |
| --- | --- | --- | --- |
| Memory with a song playing | **~130 MB** | 496 MB | 638 MB |
| Windows download | **11 MB** | – | 107 MB |
| Installed size | **36 MB** | – | 397 MB |
| Runs a web browser inside | No | Yes | Yes |

<sub>Memory with a song playing on the same Windows 11 PC: ytm-rs 0.3.0, Chrome 155 with one tab and Pear Desktop 3.12.0. Sizes: ytm-rs 0.3.0 and Pear Desktop 3.12.0.</sub>

## Table of contents

- [Why ytm-rs](#why-ytm-rs)
- [Features](#features)
- [Screenshots](#screenshots)
- [Installation](#installation)
- [Usage](#usage)
- [Building from source](#building-from-source)
- [Notes](#notes)
- [Contributing](#contributing)
- [License](#license)
- [Acknowledgements](#acknowledgements)
- [Star History](#star-history)

## Features

**Listening**
- **Your music feed:** Listen again, Quick picks, your mixes (My Supermix, Discover Mix and more) and mood filters, refreshed each time you open a page.
- **Explore and search:** new releases, charts, and search across songs, albums, artists and playlists.
- **Your library:** liked songs, saved albums and playlists, history and uploads. Upload your own songs from the Uploads tab or by dropping files on the window. Edit your own playlists, with a picture of your own as the cover. Turn on podcasts to see shows and episodes too.
- **Song lists:** drag songs to reorder the queue and your own playlists, or drop them on a playlist in the sidebar to add them. A find box narrows any list to the songs that match.
- **Playback:** queue, song radio, shuffle and Smart shuffle (songs like the one playing mixed in), repeat, autoplay, gapless playback, and crossfade that starts where a song's music ends, with the next track prefetched for instant skips. A-B repeat from a seek bar's right-click menu, a sleep timer, Skip silence at the end of a song, and the screen can stay on while music plays.
- **Sound:** volume normalization, a 10-band equalizer with presets, playback speed that keeps the pitch (or lets it go with the speed, like a record), and transpose.
- **Play on:** this computer's speakers or headphones, or AirPlay speakers on your network.
- **Sound quality:** songs play in Opus at about 256 kbps with YouTube Premium, the best stream YouTube offers, and Opus at about 130 kbps without it.
- **Songs, not music videos:** an official music video plays as its album recording, without the intros and skits, or switch to the video itself in Now playing.
- **Skip non-music parts:** jumps over talking, skits and sponsor breaks in music videos, as marked by SponsorBlock.
- **Recognize song** (experimental): the headphones button in the search box finds the song playing in another app.
- **Explicit songs:** marked with an E. Turn on Hide explicit songs to leave them out of lists, search, the queue and autoplay, and optionally use YouTube's Restricted Mode as well.
- **Downloads:** save any song as a tagged `.m4a` (AAC) or `.opus` file with cover art: YouTube's own audio, not re-encoded, at the best quality your account gets, with its lyrics inside (timed as LRC where the source has them). Albums and playlists can each go in their own folder, and a playlist kept downloaded downloads the songs added to it later too. Saved songs are marked in lists, listed in Library › Downloads and play offline.

**Lyrics and looks**
- **Karaoke lyrics:** word-by-word lyrics drawn the way the Better Lyrics extension draws them, from every Better Lyrics source, with automatic fallback, romanization, translations and per-song timing offsets.
- **Animated background:** the album art drifts and pulses with the music behind everything. Go full-screen, or hide the lyrics to see just the artwork. A visualizer can move along the bottom of Now playing.
- **30 themes:** 27 rebuilt from the [Better Lyrics community themes](https://github.com/better-lyrics/themes), such as Apple Music, Spicy, Spinning Record, reCover and Material 3, plus the app's own ytm-rs and Classic looks and Fluent, in the style of Windows 11. Each one restyles the whole app, in light or dark mode, with real frosted glass where the theme has it. Use any bundled or installed font.
- **Your colours:** the accent can follow the theme or your system, or be any colour you pick. A `theme.conf` file can set every colour in the app, for tools like wallust and pywal to write. Zoom makes everything bigger or smaller.

**Together and across services**
- **Listen together:** start a jam, share the code or link, and up to 16 people hear the same song at the same moment. The host decides whether guests can add songs or control playback.
- **Transfer from Spotify:** bring playlists and Liked Songs over to YouTube Music in the background. ytm-rs asks you when it isn't sure about a match and picks up where it left off if interrupted.
- **Last.fm, ListenBrainz and Discord:** scrobbling and Rich Presence.

**Desktop**
- System media controls with a seekable timeline, taskbar thumbnail buttons, close to tray (Wayland too) with a setting for a click on the tray icon to play or pause (Windows and macOS), opening when you sign in (in a window, minimized or in the tray), song notifications while the window is in the background, a choice of page to open on, a collapsible sidebar and screen-reader-accessible controls.
- The app draws its own title bar on Windows, so the window is one surface, and on Linux desktops that draw none. On Windows 11, Mica or Acrylic can show behind the window.
- **Your language:** the interface comes in 21 languages, and song titles, shelves and charts can follow your language and country.
- **Touch screens:** swipe to scroll pages and lyrics, and swipe the player bar up to open Now playing.
- **Mini player:** shrink the window to a small strip with the song and controls (Ctrl+M), or try the experimental pill that sits in a corner and opens on hover.
  Turn on Settings › Mini player › Swipe to a corner, then swipe diagonally with two fingers over the mini player to send it to a screen corner. Swipe straight across to stay on the same row, or up and down to stay on the same side.
  On Wayland, turn on Settings › Mini player › Keep on top on Wayland for corner swipes and pinning (it opens through XWayland).
- **System-wide media shortcuts:** play/pause, next, previous, volume and Recognize song work while another app is in front or the window is in the tray. Change them in Settings › Keyboard shortcuts.
- **Network:** your system's proxy or one of your own (HTTP, HTTPS or SOCKS5), and, signed in, a Backup stream for when YouTube stops songs on a VPN, both in Settings › Advanced.
- Automatic updates in the background for both the installed and portable versions, with release notes when an update is ready. Pick the Nightly channel for builds of the newest changes.

## Screenshots

<p align="center">
  <img src="docs/readme/v2/themes-grid.jpg" alt="Six of the 30 themes in Now playing: ytm-rs, Apple Music, Material 3, Spicy, Spinning Record and reCover, each with synced lyrics" width="100%">
</p>

<p align="center">
  <img src="docs/readme/v2/features.jpg" alt="Light mode on the Home page, Listen together, the 10-band equalizer, the mini player, and the Last.fm and Discord connections in Settings" width="100%">
</p>

## Installation

Downloads for every platform are on the [latest release](https://github.com/grapedjuice/ytm-rs/releases/latest). Once installed, ytm-rs keeps itself up to date; you can turn this off, or switch to nightly builds, in **Settings › About › Updates**.

Update checks use GitHub's API, which allows 60 requests an hour without a token, shared by everyone on your IP address. Behind a busy VPN, proxy or shared network, that can run out. If Settings says GitHub is limiting update checks, create a [personal access token](https://github.com/settings/personal-access-tokens/new) (it needs no permissions; public repositories only) and set it as the `YTM_GITHUB_TOKEN` environment variable. ytm-rs sends it only to `api.github.com`.

ytm-rs collects nothing about you; see [Privacy](PRIVACY.md) for every service it talks to and why.

<details open>
<summary><b>Windows</b></summary>

Download `ytm-rs-setup-<version>.exe` and run it. Most PCs (Intel or AMD) need this one. The `-arm64` files are only for Windows on ARM PCs, such as Snapdragon laptops, and won't run on any other PC. It installs for the current user without administrator access, and adds a Start menu shortcut and an uninstall entry in Windows Settings.

</details>

<details>
<summary><b>macOS</b></summary>

Download `ytm-rs-setup-<version>-macos-aarch64.dmg` (Apple silicon) or `-macos-x86_64.dmg` (Intel), open it, and drag **ytm-rs** to Applications. Requires macOS 11 or later.

The app isn't notarized, so macOS blocks it the first time you open it. To allow it:

- **macOS 15 or later:** open the app once and close the warning. Then go to **System Settings → Privacy & Security**, scroll down to **Security**, click **Open Anyway** next to the message about ytm-rs, and confirm with your password.
- **macOS 14 or earlier:** right-click the app and pick **Open**.

Or, on any version, run:
```sh
xattr -dr com.apple.quarantine /Applications/ytm-rs.app
```

Sign-ins are kept in your login Keychain. Jam links don't open the app on macOS yet; type the code on the **Listen together** page instead.

</details>

<details>
<summary><b>Linux</b></summary>

```sh
curl -fsSL https://raw.githubusercontent.com/grapedjuice/ytm-rs/main/linux/install.sh | sh
```

This installs ytm-rs for your user (no root) in `~/.local/lib/ytm-rs`, with a `ytm-rs` command and an app menu entry. If WebKitGTK, other required libraries or desktop-file-utils (which lets the browser open jam links in the app) are missing, it installs them too (that step asks for your password). You can also download `ytm-rs-<version>-linux-x86_64.tar.gz`, extract it and run `./install.sh`.

On Debian, Ubuntu and their derivatives you can instead download `ytm-rs_<version>_amd64.deb` and open it, or run `sudo apt install ./ytm-rs_<version>_amd64.deb`. It doesn't update itself: when a new version is out, the app says so and links to the new `.deb`, which installs over the old one. To uninstall it, run `sudo apt remove ytm-rs`.

On Arch Linux and its derivatives you can instead download `ytm-rs-<version>-1-x86_64.pkg.tar.zst` and run `sudo pacman -U ./ytm-rs-<version>-1-x86_64.pkg.tar.zst`, which also installs the libraries it needs. It doesn't update itself either: when a new version is out, the app says so and links to the new package, which installs over the old one the same way. To uninstall it, run `sudo pacman -R ytm-rs`.

On Fedora, openSUSE and their derivatives you can instead download `ytm-rs-<version>-1.x86_64.rpm` and run `sudo dnf install ./ytm-rs-<version>-1.x86_64.rpm` (on openSUSE, `sudo zypper install --allow-unsigned-rpm ./ytm-rs-<version>-1.x86_64.rpm`), which also installs the libraries it needs. It doesn't update itself either: when a new version is out, the app says so and links to the new `.rpm`, which installs over the old one the same way (on openSUSE, add `--oldpackage` to go back to an older version, such as the stable release after a nightly). To uninstall it, run `sudo rpm -e ytm-rs`. On Fedora Atomic (Silverblue, Kinoite, Bazzite...), use the installer above instead.

On other x86-64 distributions with glibc 2.35 or newer (Ubuntu 22.04's) you can also download `ytm-rs-<version>-linux-x86_64.AppImage`, make it executable (`chmod +x`) and run it. It uses your system's libraries, so it needs GTK 3, WebKitGTK 4.1, GStreamer's good plugins (`gst-plugins-good` on Arch; without them sign-in freezes at Google's captcha) and the other libraries the installer would put in, and FUSE to start. It updates itself like the installed app: a new version downloads in the background and takes the AppImage file's place when the app closes, or at once with Restart to update. Where it can't replace the file (one that isn't yours, or in a folder you can't write to), it only says a new version is out and links to the new AppImage.

Sign-ins are kept in your keyring (GNOME Keyring or KWallet). To uninstall, run `~/.local/lib/ytm-rs/install.sh --uninstall`.

</details>

<details>
<summary><b>Portable</b></summary>

Every platform has a portable download that keeps its settings in a `data` folder beside the app and updates itself in place.

| Platform | File | How to run |
| --- | --- | --- |
| Windows | `ytm-rs-portable-<version>.zip`, or `-arm64.zip` only on a Windows on ARM PC | Unzip anywhere and run `ytm-rs.exe`. It stays portable while `portable.txt` is beside it. |
| macOS | `ytm-rs-portable-<version>-macos-aarch64.zip` or `-macos-x86_64.zip` | Unzip, run `xattr -dr com.apple.quarantine` on the folder, then open `ytm-rs.app`. Without that step macOS runs it from a read-only copy and it uses the normal data location. |
| Linux | `ytm-rs-portable-<version>-linux-x86_64.tar.gz` | Extract anywhere and run `./ytm-rs`. Like the AppImage, it needs GTK 3, WebKitGTK 4.1 and GStreamer's good plugins from your system. |

Sign-ins are still kept by the system (Credential Manager, Keychain or your keyring), so on another computer you sign in again. Opening jam links needs the installed app; in the portable one, type the code on the **Listen together** page.

</details>

## Usage

| To… | Do this |
| --- | --- |
| **Sign in** | **Settings › Account › Sign in with Google.** Unlocks your feed, library, likes and history. Browsing and search work without it. If your account has more than one YouTube channel, pick one there too. |
| **Listen together** | Click **Listen together** in the sidebar, start a jam and share the code or link. Songs guests add play next, marked with who added them, up to 5 waiting per guest. |
| **Transfer from Spotify** | **Settings › Connections › Transfer from Spotify**, then sign in to Spotify to pick a playlist or Liked Songs, or paste a public playlist link without signing in. Matches ytm-rs isn't sure about come to you for review before it creates a private playlist. |
| **Upload music** | **Library › Uploads › Upload music**, or drop MP3, M4A, FLAC, OGG or WMA files on the window. Title, artist, album and cover come from the file's tags. |
| **Download songs** | Open a song's menu and click **Download**. Files go to `Music\ytm-rs`; change this, the lyrics saved in the file and per-album or per-playlist folders in **Settings › Downloads**. |
| **Scrobble to Last.fm** | **Settings › Connections**, click **Connect** next to Last.fm, then allow ytm-rs in your browser. Songs scrobble after half their length or four minutes. |
| **Send listens to ListenBrainz** | Copy your user token from [listenbrainz.org/settings](https://listenbrainz.org/settings/), then in **Settings › Connections** paste it under ListenBrainz and click **Connect**. For another ListenBrainz-compatible server, also enter its API address under **Server**. Songs count after half their length or four minutes. |
| **Change the theme** | **Settings › Themes**, click a theme card. Mode switches between light and dark, and Accent colour sets the highlight colour. |
| **Shape the sound** | **Settings › Equalizer** has the equalizer, **Settings › Sound** volume normalization and where the music plays, and **Settings › Playback** crossfade, gapless playback and the speed. |
| **Tune the lyrics** | **Settings › Lyrics** sets the source order, translation language and timing offsets. |

## Building from source

You need the [Rust toolchain](https://rustup.rs/).

```sh
git clone https://github.com/grapedjuice/ytm-rs.git
cd ytm-rs
```

<details open>
<summary><b>Windows</b></summary>

Install the MSVC C++ build tools, then:

```powershell
cargo build --release
```

The app is at `target\release\ytm-rs.exe`.

</details>

<details>
<summary><b>Linux</b> (Debian/Ubuntu package names)</summary>

```sh
sudo apt install build-essential pkg-config perl libasound2-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev libdbus-1-dev
cargo build --release
```

The app is at `target/release/ytm-rs`.

</details>

<details>
<summary><b>macOS</b></summary>

Install the Xcode command line tools (`xcode-select --install`), then build and wrap it in an app bundle:

```sh
cargo build --release
sh macos/bundle.sh target/release/ytm-rs "$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)" target/release
```

The app is at `target/release/ytm-rs.app`.

</details>

Last.fm needs `YTM_LASTFM_API_KEY` and `YTM_LASTFM_API_SECRET` set at build time; without them it's off. Get a key at [last.fm/api](https://www.last.fm/api/account/create).

### Listen together relay

The relay in `server/` is a separate Cloudflare Worker, also in Rust ([workers-rs](https://github.com/cloudflare/workers-rs)). You don't need it to build or run the app, which connects to the hosted relay. To run it locally, start `npx wrangler dev --local` in `server/` and launch the app with `YTM_JAM_SERVER=ws://127.0.0.1:8787`.

## Notes

- The interface and audio playback are native. Google and Spotify sign-in open temporary system webview windows (WebView2 on Windows).
- Lyrics come from the providers Better Lyrics uses (Better Lyrics, Unison, LRCLib and others), so availability depends on the track. Translations come from the lyrics when included, otherwise from Unison or Google Translate; machine translations and romanization can be rough.
- The first song after launch can take about 5 seconds to start while the app prepares YouTube's player. After that, songs start instantly.
- Premium-only and age-restricted songs play through your signed-in account. With YouTube Premium they play natively; without it, age-restricted songs fall back to `yt-dlp`, which uses Node.js. If Node.js isn't installed, ytm-rs downloads it once (about 35 MB) the first time it's needed.
- No audio goes through the Listen together relay. It only passes along what's playing and where; every listener streams the song from YouTube Music themselves.
- Themes are native translations of CSS themes, so some details differ from the originals. Fonts that can't be redistributed (SF Pro, Spotify's) are replaced with the closest open fonts.
- ytm-rs is an unofficial client. Changes to YouTube Music or third-party services can affect playback, sign-in or lyrics.

## Contributing

Found a bug or have an idea? [Open an issue](https://github.com/grapedjuice/ytm-rs/issues). Questions, or a setup to show off? Head to [Discussions](https://github.com/grapedjuice/ytm-rs/discussions), or chat with us on [Discord](https://discord.gg/wj9ycNgHV6). Pull requests are welcome: see [Contributing to ytm-rs](CONTRIBUTING.md) for how. So are translations: see [Translating ytm-rs](TRANSLATING.md).

## License

ytm-rs is licensed under [GPL-3.0](LICENSE).

## Acknowledgements

- [egui](https://github.com/emilk/egui) for the interface, [rodio](https://github.com/RustAudio/rodio) and Symphonia for audio.
- Browsing, search and your library come straight from YouTube Music's own web API, the one music.youtube.com uses.
- Signed-in stream URLs are decoded with yt-dlp's [EJS](https://github.com/yt-dlp/ejs) solver running in QuickJS.
- Listen together runs on a small relay built with [workers-rs](https://github.com/cloudflare/workers-rs) on Cloudflare Durable Objects.
- The animated background is based on Kawarp from [Better Lyrics](https://github.com/better-lyrics), and the theme presets are adapted from the Better Lyrics theme store, with credit to each theme's creators.
- Recognize song fingerprints audio with code from [SongRec](https://github.com/marin-m/SongRec) (GPL-3.0).
- Fonts: Inter, DM Sans, Google Sans Flex, Figtree and Instrument Sans (SIL OFL 1.1). Icons: Lucide.

## Star History

<a href="https://www.star-history.com/?repos=grapedjuice%2Fytm-rs&type=date&legend=bottom-right">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=grapedjuice/ytm-rs&type=date&theme=dark&legend=bottom-right" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=grapedjuice/ytm-rs&type=date&legend=bottom-right" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=grapedjuice/ytm-rs&type=date&legend=bottom-right" />
 </picture>
</a>

## Contributors

Thanks to everyone who has sent code, features and fixes to ytm-rs.

<!-- contributors:start -->
<p>
  <a href="https://github.com/grapedjuice"><img src="https://github.com/grapedjuice.png?size=96" width="48" height="48" alt="grapedjuice" title="grapedjuice" /></a>
  <a href="https://github.com/Sukooo"><img src="https://github.com/Sukooo.png?size=96" width="48" height="48" alt="Sukooo" title="Sukooo" /></a>
  <a href="https://github.com/Ninso112"><img src="https://github.com/Ninso112.png?size=96" width="48" height="48" alt="Ninso112" title="Ninso112" /></a>
  <a href="https://github.com/Pelotrio"><img src="https://github.com/Pelotrio.png?size=96" width="48" height="48" alt="Pelotrio" title="Pelotrio" /></a>
  <a href="https://github.com/Juanpalai"><img src="https://github.com/Juanpalai.png?size=96" width="48" height="48" alt="Juanpalai" title="Juanpalai" /></a>
  <a href="https://github.com/smolpupperino"><img src="https://github.com/smolpupperino.png?size=96" width="48" height="48" alt="smolpupperino" title="smolpupperino" /></a>
  <a href="https://github.com/DaJokni"><img src="https://github.com/DaJokni.png?size=96" width="48" height="48" alt="DaJokni" title="DaJokni" /></a>
  <a href="https://github.com/iNguyenQuocDoan"><img src="https://github.com/iNguyenQuocDoan.png?size=96" width="48" height="48" alt="iNguyenQuocDoan" title="iNguyenQuocDoan" /></a>
  <a href="https://github.com/vaultboee"><img src="https://github.com/vaultboee.png?size=96" width="48" height="48" alt="vaultboee" title="vaultboee" /></a>
  <a href="https://github.com/anwarulislam"><img src="https://github.com/anwarulislam.png?size=96" width="48" height="48" alt="anwarulislam" title="anwarulislam" /></a>
  <a href="https://github.com/Giuseppe-Compagnone"><img src="https://github.com/Giuseppe-Compagnone.png?size=96" width="48" height="48" alt="Giuseppe-Compagnone" title="Giuseppe-Compagnone" /></a>
  <a href="https://github.com/JoaoMarcosSampaio"><img src="https://github.com/JoaoMarcosSampaio.png?size=96" width="48" height="48" alt="JoaoMarcosSampaio" title="JoaoMarcosSampaio" /></a>
  <a href="https://github.com/lacioris"><img src="https://github.com/lacioris.png?size=96" width="48" height="48" alt="lacioris" title="lacioris" /></a>
  <a href="https://github.com/LoserDenji"><img src="https://github.com/LoserDenji.png?size=96" width="48" height="48" alt="LoserDenji" title="LoserDenji" /></a>
  <a href="https://github.com/Genesfi"><img src="https://github.com/Genesfi.png?size=96" width="48" height="48" alt="Genesfi" title="Genesfi" /></a>
  <a href="https://github.com/Twil3akine"><img src="https://github.com/Twil3akine.png?size=96" width="48" height="48" alt="Twil3akine" title="Twil3akine" /></a>
  <a href="https://github.com/BouwerDev"><img src="https://github.com/BouwerDev.png?size=96" width="48" height="48" alt="BouwerDev" title="BouwerDev" /></a>
  <a href="https://github.com/Caffa"><img src="https://github.com/Caffa.png?size=96" width="48" height="48" alt="Caffa" title="Caffa" /></a>
  <a href="https://github.com/cwrau"><img src="https://github.com/cwrau.png?size=96" width="48" height="48" alt="cwrau" title="cwrau" /></a>
  <a href="https://github.com/eliau2005"><img src="https://github.com/eliau2005.png?size=96" width="48" height="48" alt="eliau2005" title="eliau2005" /></a>
  <a href="https://github.com/niyoko"><img src="https://github.com/niyoko.png?size=96" width="48" height="48" alt="niyoko" title="niyoko" /></a>
  <a href="https://github.com/PTKDrake"><img src="https://github.com/PTKDrake.png?size=96" width="48" height="48" alt="PTKDrake" title="PTKDrake" /></a>
  <a href="https://github.com/akrameh"><img src="https://github.com/akrameh.png?size=96" width="48" height="48" alt="akrameh" title="akrameh" /></a>
  <a href="https://github.com/alfa-reza"><img src="https://github.com/alfa-reza.png?size=96" width="48" height="48" alt="alfa-reza" title="alfa-reza" /></a>
  <a href="https://github.com/almarzn"><img src="https://github.com/almarzn.png?size=96" width="48" height="48" alt="almarzn" title="almarzn" /></a>
  <a href="https://github.com/Azilone"><img src="https://github.com/Azilone.png?size=96" width="48" height="48" alt="Azilone" title="Azilone" /></a>
  <a href="https://github.com/cramangako"><img src="https://github.com/cramangako.png?size=96" width="48" height="48" alt="cramangako" title="cramangako" /></a>
  <a href="https://github.com/eldezaki"><img src="https://github.com/eldezaki.png?size=96" width="48" height="48" alt="eldezaki" title="eldezaki" /></a>
  <a href="https://github.com/faisalalsalm"><img src="https://github.com/faisalalsalm.png?size=96" width="48" height="48" alt="faisalalsalm" title="faisalalsalm" /></a>
  <a href="https://github.com/jasdeep-dhillon"><img src="https://github.com/jasdeep-dhillon.png?size=96" width="48" height="48" alt="jasdeep-dhillon" title="jasdeep-dhillon" /></a>
  <a href="https://github.com/keiko233"><img src="https://github.com/keiko233.png?size=96" width="48" height="48" alt="keiko233" title="keiko233" /></a>
  <a href="https://github.com/Mohamed-Moslem-Allouch"><img src="https://github.com/Mohamed-Moslem-Allouch.png?size=96" width="48" height="48" alt="Mohamed-Moslem-Allouch" title="Mohamed-Moslem-Allouch" /></a>
  <a href="https://github.com/munitkala"><img src="https://github.com/munitkala.png?size=96" width="48" height="48" alt="munitkala" title="munitkala" /></a>
  <a href="https://github.com/NamekujiLSDs"><img src="https://github.com/NamekujiLSDs.png?size=96" width="48" height="48" alt="NamekujiLSDs" title="NamekujiLSDs" /></a>
  <a href="https://github.com/PaoloLucas"><img src="https://github.com/PaoloLucas.png?size=96" width="48" height="48" alt="PaoloLucas" title="PaoloLucas" /></a>
  <a href="https://github.com/sensor0x0"><img src="https://github.com/sensor0x0.png?size=96" width="48" height="48" alt="sensor0x0" title="sensor0x0" /></a>
  <a href="https://github.com/weizhuangzhe0817"><img src="https://github.com/weizhuangzhe0817.png?size=96" width="48" height="48" alt="weizhuangzhe0817" title="weizhuangzhe0817" /></a>
  <a href="https://github.com/Adiker"><img src="https://github.com/Adiker.png?size=96" width="48" height="48" alt="Adiker" title="Adiker" /></a>
  <a href="https://github.com/Agfiras"><img src="https://github.com/Agfiras.png?size=96" width="48" height="48" alt="Agfiras" title="Agfiras" /></a>
  <a href="https://github.com/Axel2222"><img src="https://github.com/Axel2222.png?size=96" width="48" height="48" alt="Axel2222" title="Axel2222" /></a>
  <a href="https://github.com/badwatt"><img src="https://github.com/badwatt.png?size=96" width="48" height="48" alt="badwatt" title="badwatt" /></a>
  <a href="https://github.com/Biki-dev"><img src="https://github.com/Biki-dev.png?size=96" width="48" height="48" alt="Biki-dev" title="Biki-dev" /></a>
  <a href="https://github.com/apps/dependabot"><img src="https://avatars.githubusercontent.com/in/29110?v=4" width="48" height="48" alt="dependabot[bot]" title="dependabot[bot]" /></a>
  <a href="https://github.com/faruktinaz"><img src="https://github.com/faruktinaz.png?size=96" width="48" height="48" alt="faruktinaz" title="faruktinaz" /></a>
  <a href="https://github.com/fmajestic"><img src="https://github.com/fmajestic.png?size=96" width="48" height="48" alt="fmajestic" title="fmajestic" /></a>
  <a href="https://github.com/IQDevloper"><img src="https://github.com/IQDevloper.png?size=96" width="48" height="48" alt="IQDevloper" title="IQDevloper" /></a>
  <a href="https://github.com/ItzDerock"><img src="https://github.com/ItzDerock.png?size=96" width="48" height="48" alt="ItzDerock" title="ItzDerock" /></a>
  <a href="https://github.com/JTZ-2002"><img src="https://github.com/JTZ-2002.png?size=96" width="48" height="48" alt="JTZ-2002" title="JTZ-2002" /></a>
  <a href="https://github.com/kevdevrev"><img src="https://github.com/kevdevrev.png?size=96" width="48" height="48" alt="kevdevrev" title="kevdevrev" /></a>
  <a href="https://github.com/lneeraj97"><img src="https://github.com/lneeraj97.png?size=96" width="48" height="48" alt="lneeraj97" title="lneeraj97" /></a>
  <a href="https://github.com/Martoxdlol"><img src="https://github.com/Martoxdlol.png?size=96" width="48" height="48" alt="Martoxdlol" title="Martoxdlol" /></a>
  <a href="https://github.com/mkasjanowicz"><img src="https://github.com/mkasjanowicz.png?size=96" width="48" height="48" alt="mkasjanowicz" title="mkasjanowicz" /></a>
  <a href="https://github.com/Nick-800"><img src="https://github.com/Nick-800.png?size=96" width="48" height="48" alt="Nick-800" title="Nick-800" /></a>
  <a href="https://github.com/nxfu"><img src="https://github.com/nxfu.png?size=96" width="48" height="48" alt="nxfu" title="nxfu" /></a>
  <a href="https://github.com/patel-vansh"><img src="https://github.com/patel-vansh.png?size=96" width="48" height="48" alt="patel-vansh" title="patel-vansh" /></a>
  <a href="https://github.com/pragyancreates"><img src="https://github.com/pragyancreates.png?size=96" width="48" height="48" alt="pragyancreates" title="pragyancreates" /></a>
  <a href="https://github.com/re1sub"><img src="https://github.com/re1sub.png?size=96" width="48" height="48" alt="re1sub" title="re1sub" /></a>
  <a href="https://github.com/TemiusIII"><img src="https://github.com/TemiusIII.png?size=96" width="48" height="48" alt="TemiusIII" title="TemiusIII" /></a>
  <a href="https://github.com/TheBlackMini"><img src="https://github.com/TheBlackMini.png?size=96" width="48" height="48" alt="TheBlackMini" title="TheBlackMini" /></a>
  <a href="https://github.com/TheDragoNax"><img src="https://github.com/TheDragoNax.png?size=96" width="48" height="48" alt="TheDragoNax" title="TheDragoNax" /></a>
  <a href="https://github.com/Vanthys"><img src="https://github.com/Vanthys.png?size=96" width="48" height="48" alt="Vanthys" title="Vanthys" /></a>
  <a href="https://github.com/vipu18"><img src="https://github.com/vipu18.png?size=96" width="48" height="48" alt="vipu18" title="vipu18" /></a>
  <a href="https://github.com/vktt"><img src="https://github.com/vktt.png?size=96" width="48" height="48" alt="vktt" title="vktt" /></a>
  <a href="https://github.com/vshlapakov"><img src="https://github.com/vshlapakov.png?size=96" width="48" height="48" alt="vshlapakov" title="vshlapakov" /></a>
  <a href="https://github.com/will-laidon"><img src="https://github.com/will-laidon.png?size=96" width="48" height="48" alt="will-laidon" title="will-laidon" /></a>
  <a href="https://github.com/xJesusJJ"><img src="https://github.com/xJesusJJ.png?size=96" width="48" height="48" alt="xJesusJJ" title="xJesusJJ" /></a>
  <a href="https://github.com/YanaJeferson"><img src="https://github.com/YanaJeferson.png?size=96" width="48" height="48" alt="YanaJeferson" title="YanaJeferson" /></a>
  <a href="https://github.com/Yashbhu"><img src="https://github.com/Yashbhu.png?size=96" width="48" height="48" alt="Yashbhu" title="Yashbhu" /></a>
</p>
<!-- contributors:end -->

See everyone on the [contributors page](https://github.com/grapedjuice/ytm-rs/graphs/contributors).
