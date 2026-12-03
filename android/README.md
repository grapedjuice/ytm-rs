# The Android project

The same egui app, built as `libytm_rs.so` and run by a `NativeActivity`. The Java side
(`app/src/main/java/io/github/lukitazr/ytmrs/`) is small and uses platform APIs only
(minSdk 33, no AndroidX):

| Class | Does |
|---|---|
| `MainActivity` | Runs the Rust app; Back sends it to the background (the player keeps going) |
| `Bridge` | JNI calls both ways (Rust side: `src/android/`) |
| `LoginActivity` | Google sign-in in a WebView; hands the youtube.com cookies to Rust |
| `Turnstile` | The lyrics API's Cloudflare check, in a hidden WebView (shown only if it asks for a tap) |
| `TextInput` | The on-screen keyboard for egui's text fields |
| `Player` | MediaSession (lock screen, headset), audio focus, unplugged headphones, wake/Wi-Fi locks |
| `PlaybackService` | Foreground service while music plays, and the media notification |

On the Rust side `src/lib.rs` (Android only; empty on desktop) declares the same modules
as `main.rs`, with Android versions of the desktop-only ones in `src/android/`. The phone
layout is `src/ui/mobile.rs`. While the app has no window (screen off), a thread runs
`App::tick` so the queue keeps moving.

## Credits

- **[grapedjuice/ytm-rs](https://github.com/grapedjuice/ytm-rs)** by [grapedjuice](https://github.com/grapedjuice) and contributors — the native Rust YouTube Music client.
- **[gabialonso/ytm-rs-android](https://github.com/gabialonso/ytm-rs-android)** by [gabialonso](https://github.com/gabialonso) — original Android port architecture (NativeActivity/JNI bridge, Java playback service & MediaSession, WebView login & Turnstile, touch-first phone layout, and Android performance optimizations).

## Build

Needs the NDK, `cargo-ndk`, JDK 17 and `LIBCLANG_PATH` pointing at the NDK's
`toolchains/llvm/prebuilt/<host>/lib` (rquickjs generates its bindings for Android).

```sh
android/build.sh                   # debug APK (arm64 phone + x86_64 emulator)
android/build.sh release           # optimized; slow to build (fat LTO)
android/build.sh debug --install   # and adb install it
android/build.sh both --install    # build and install debug + release side-by-side
```

Debug builds use `io.github.lukitazr.ytmrs.debug` (`ytm-rs Debug`, `-debug` version suffix)
while release builds use `io.github.lukitazr.ytmrs` (`ytm-rs`), so both can stay installed
side-by-side on the same device with isolated data directories.

The APK lands in `android/app/build/outputs/apk/<profile>/`. With more than one device
connected, set `ANDROID_SERIAL` for `--install`.

## Releases

The app's version is `version.properties`; releases are tagged `android-v<versionName>`.
Release builds are signed with the key `keystore.properties` names (`storeFile`,
`storePassword`, `keyAlias`, `keyPassword`; not in git), or with the debug key without it.

## Limits

- Swiping the app away from Recents ends it, music included: winit can make only one
  event loop per process, so the Rust side can't start over without a new process.
- Desktop-only features are omitted on Android: themes beyond the default, music videos,
  uploads and downloads, Spotify import, Discord Rich Presence, AirPlay/Chromecast
  casting, global keyboard shortcuts, mini player, and auto-update.
