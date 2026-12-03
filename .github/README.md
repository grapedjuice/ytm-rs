<div align="center">
  <img src="../assets/icon/icon.png" alt="ytm-rs icon" width="96">
  <h1>ytm-rs for Android</h1>
  <p><strong>An up-to-date unofficial Android port of <a href="https://github.com/grapedjuice/ytm-rs">ytm-rs</a>, built on the latest upstream codebase with the Android port architecture from <a href="https://github.com/gabialonso/ytm-rs-android">gabialonso/ytm-rs-android</a>.</strong></p>
  <p>The same native Rust app and egui interface, adapted to a phone held upright.</p>

  <p>
    <a href="https://github.com/lukitazr/ytm-rs-android/actions/workflows/android.yml"><img src="https://img.shields.io/github/actions/workflow/status/lukitazr/ytm-rs-android/android.yml?branch=android&style=flat-square&label=Android%20APK" alt="Android APK build"></a>
    <img src="https://img.shields.io/badge/Android-13%2B%20%C2%B7%20arm64-333?style=flat-square" alt="Android 13+, arm64">
    <a href="../LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-333?style=flat-square" alt="License: GPL-3.0"></a>
  </p>
</div>

> [!IMPORTANT]
> This is an unofficial fork, not affiliated with **ytm-rs** or with Google. Please report
> Android-specific issues here rather than to upstream **ytm-rs**. For the desktop app
> (Windows, macOS, Linux), go to **[grapedjuice/ytm-rs](https://github.com/grapedjuice/ytm-rs)**.

## Credits & Attribution

This repository combines the work of two projects under the **GPL-3.0** license:

- **[grapedjuice/ytm-rs](https://github.com/grapedjuice/ytm-rs)** by **[grapedjuice](https://github.com/grapedjuice)** and all [contributors](https://github.com/grapedjuice/ytm-rs/graphs/contributors) — the entire native Rust YouTube Music client (playback engine, Innertube/YTM API, synced karaoke lyrics, equalizer, localization, UI, and everything not Android-specific).
- **[gabialonso/ytm-rs-android](https://github.com/gabialonso/ytm-rs-android)** by **[gabialonso](https://github.com/gabialonso)** — the original Android port architecture (`NativeActivity` + JNI bridge, Java `PlaybackService`/`MediaSession`/`LoginActivity`/`Turnstile`/`TextInput`, touch-first phone layout in `src/ui/mobile.rs`, and Android battery/memory/GPU optimizations).

This fork brings `gabialonso/ytm-rs-android`'s architecture (originally based on `ytm-rs` `v0.2.34`) forward onto the latest `grapedjuice/ytm-rs` (`v0.4.1+`), integrating 480+ upstream commits.

## What works

Everything from the latest **ytm-rs** adapted for Android:

- **Browse & library:** Home feed, Explore, search (with scoped search), library (playlists, saved songs, liked songs, albums, artists, podcasts, history), artists, and albums.
- **Background playback:** Plays with the screen off via a foreground `PlaybackService`, with lock-screen, notification, and headset/Bluetooth media controls (`MediaSession`), audio focus, unplugged-headphones handling, and wake/Wi-Fi locks.
- **Sound & playback (new from upstream v0.4.1+):** 10-band equalizer with presets, volume normalization, gapless playback, crossfade, playback speed & pitch/transpose, sleep timer, shuffle, and repeat.
- **Now playing & synced lyrics:** Full-screen Now playing, Up next queue, Related tracks, Comments, and synced karaoke lyrics (syllable/word/line synced) with Better Lyrics Turnstile verification and customizable fonts/lyrics settings.
- **Multi-language UI:** Full localization support from upstream `locales/`.
- **Touch-first phone layout:** Bottom navigation tabs + mini player, full-screen Now playing with swipe gestures, system Back button support, and safe-area inset handling (status bar, cutout, keyboard).

Desktop-only features left out on purpose on Android: themes beyond the default look, music videos and animated covers (CPU H.264 decoding), local uploads and downloads, Spotify import, Discord Rich Presence, AirPlay/Chromecast casting, global keyboard shortcuts, mini player window, and desktop auto-update.

## Install

Download an `.apk` from [Releases](https://github.com/lukitazr/ytm-rs-android/releases) or from the latest successful [Android APK workflow run](https://github.com/lukitazr/ytm-rs-android/actions/workflows/android.yml), and install it on your phone.

- Requires **Android 13 (API 33) or newer** on a 64-bit ARM device (`arm64-v8a`).
- Sign in with your Google account directly inside the app; your session stays locally in the app's private storage.

## Versions

The Android app tracks its own version in [`android/version.properties`](../android/version.properties), released as tags `android-vX.Y.Z`. The upstream `ytm-rs` version it is built on is in [`Cargo.toml`](../Cargo.toml) and shown in **Settings › About**.

## Building from source

You need:
- Rust with the `aarch64-linux-android` target (`rustup target add aarch64-linux-android`)
- [cargo-ndk](https://github.com/bbqsrc/cargo-ndk)
- JDK 17
- Android SDK + NDK (with `ANDROID_HOME` and `LIBCLANG_PATH` pointing to the NDK's `toolchains/llvm/prebuilt/<host>/lib`, required by `rquickjs` bindgen)

Then run:

```sh
ABIS=arm64-v8a android/build.sh release    # optimized (fat LTO, android profile)
adb install -r android/app/build/outputs/apk/release/app-release.apk
```

`android/build.sh debug --install` builds faster and installs on a connected device (default debug ABIs: `arm64-v8a` and `x86_64`). Release builds are signed with `android/keystore.properties` if present, or with the debug key otherwise.

## How this fork is organized

- **`android`** (default branch): the Android port on top of the latest upstream `ytm-rs`.
- **`main`**: mirrors `grapedjuice/ytm-rs`'s `main`, keeping future upstream merges clean.
- Android-specific code lives in [`src/android/`](../src/android/) (JNI bridge, playback/media/login/turnstile/text bridges, and stubs for desktop-only modules), [`src/lib.rs`](../src/lib.rs), [`src/ui/mobile.rs`](../src/ui/mobile.rs) (phone layout), and [`android/`](../android/) (Gradle project and Java side). Shared files only carry small conditional hooks.

## License

Like **ytm-rs** and **gabialonso/ytm-rs-android**, this project is licensed under the **[GNU General Public License v3.0](../LICENSE)**.
