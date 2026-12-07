# Android TV preview

The `tv-preview` branch is the Android TV port of ytm-rs. The preview targets
ARM32 (`armeabi-v7a`) and Android 8 or newer. Device checks use a Croma
SWTV-22AE-FHD with Android 11 and a 1280 × 720 surface.

## Install

Download the ARM32 APK from the [Build 17 on GitHub Actions](https://github.com/Shvxnsh/ytm-rs-Android-TV/actions/runs/47830224168).
Unzip the artifact before sideloading. Actions uses a temporary signing key
when the release key is unavailable. Android requires matching signatures
for in-place updates. The separately signed **ytm-rs TV Preview** has an
independent package ID and app data.

## TV controls

- Use the rail for Home, Explore, Search, Library, Lyrics, Now Playing, and
  Settings. Lyrics and Now Playing appear when a track is available.
- In Settings, use Right to enter the control pane. Use Up and Down to move
  through the list. Left returns to the categories from the leftmost control.
  On a slider, Select enters adjustment mode, Left and Right change the
  value, and Select or Back exits adjustment mode.
- The player bar keeps the main playback, Lyrics, and Queue controls. Artist and
  album text in the bar remains readable and does not take D-pad focus.
- TV Now Playing uses a static tint and artwork. Lyrics omits the layered blur
  and glow masks on TV to keep synchronized text and word highlighting
  responsive. On the Croma, a short graphics trace of **Tu Chahiye** measured
  roughly 8 frames per second before the change and 52 after it. This is a
  device and song sample, not a guaranteed rate for every theme.
- Android loads the system's Devanagari font when present for original Hindi
  lyrics. The theme still controls the layout and effects.
