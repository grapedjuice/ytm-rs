# Android TV preview

This is an ARM32 (`armeabi-v7a`) Android TV port of [ytm-rs](https://github.com/grapedjuice/ytm-rs), developed on the `tv-preview` branch. It targets Android 8 or newer and a 1280 × 720 layout, and has been checked on a Croma SWTV-22AE-FHD (SW7_TG, Android 11).

## Current build

[Croma preview 4](https://github.com/Shvxnsh/ytm-rs-Android-TV/releases/tag/android-tv-0.4.1-croma-preview.4) is the latest release. It packages the ARM32 APK from successful [Build 18](https://github.com/Shvxnsh/ytm-rs-Android-TV/actions/runs/47832015541), built at commit [`2208544`](https://github.com/Shvxnsh/ytm-rs-Android-TV/commit/2208544ba7f203c4a8d01a2a55bced06b3b47db5). The release includes a SHA-256 checksum. The original Actions artifact is also available for 30 days.

Build 18 uses the workflow's temporary test signing key. Android will reject an in-place update if the installed copy was signed with another key; uninstall the old `org.ytmrs.android` package before installing this APK. This preview does not include the private release signing key.

## What changed

- Android TV now uses a static artwork tint in Now Playing and skips the full-bleed artwork shader and animated cover decoding.
- Lyrics keeps timing and word highlighting, while TV mode skips expensive blur, glow, and shadow effects.
- The Settings pane has explicit D-pad focus lanes. Back closes Settings first; sliders have a separate adjustment mode.
- Non-scrolling artist and album labels remain readable without taking D-pad focus.
- Hindi lyrics can use the device's Devanagari system font when available.

## TV remote controls

- Use the left rail for Home, Explore, Search, Library, Lyrics, Now Playing, and Settings. Lyrics and Now Playing appear when a track is available.
- In Settings, Right enters the controls pane; Up and Down move through controls. From the first control, Left returns to the category list.
- On a slider, Select enters adjustment mode, Left and Right change the value, and Select or Back exits adjustment mode.
- Back exits Settings before leaving the app.
- Artist and album text in the player bar does not receive D-pad focus.

## Screenshots

These real Croma captures document the Home screen, lyric typography, and Settings focus. They were taken on earlier previews (Builds 13–17); the Build 18 performance changes have not had a fresh device screenshot pass.

| Home | Lyrics | Settings focus |
| --- | --- | --- |
| ![Home screen](android-tv/screenshots/home.webp) | ![Lyrics screen](android-tv/screenshots/lyrics.webp) | ![Settings screen with focused theme tile](android-tv/screenshots/settings-focus.webp) |

## Verification and limits

- Build 18's GitHub Actions run succeeded, producing the ARM32 APK and validating its package, signature, and Android TV manifest requirements.
- Earlier Croma checks confirmed launch, Home navigation, playlist activation, Settings navigation, and D-pad focus behavior. The Settings check used Build 15; lyric and Hindi font checks used earlier previews; non-focusable artist/album text was checked on Build 17.
- A short graphics trace on Build 13 measured about 8 frames per second before the lyric-effects reduction and about 52 afterward. That was one song/device sample, not a guarantee. Build 18 adds more TV performance changes, but no Build 18 frame-time trace or final Croma interaction pass was completed.
- Preview 4 is still an experimental pre-release, not a stable signed update. It carries Build 18's successful CI artifact and the changes listed above; the latest APK still needs a fresh Croma device pass before its on-TV behavior can be confirmed.

This remains an experimental sideloaded preview. Streaming providers can present an access or security check that must be completed on the device; the app cannot guarantee playback until that flow is cleared.
