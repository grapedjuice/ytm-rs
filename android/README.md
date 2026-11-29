# ytm-rs for Android

This folder contains the Android `NativeActivity` manifest, Java wrapper (`MainActivity.java`), and Rust `.apk` build/packaging scripts for **ytm-rs**.

## How it works
- **Display & GPU:** Uses `eframe` with `wgpu` (`Vulkan` with `GLES` fallback + Kawarp background shader) hosted inside `NativeActivity`.
- **Audio:** Streams and decodes natively via `rodio` / `cpal` (`AAudio`) / `symphonia` / `rusty-opus`.
- **Network & TLS:** Uses `reqwest` and `tokio-tungstenite` backed by `rustls` + `webpki-roots`.
- **UI:** Responsive mobile layout with bottom navigation bar, compact mini-player, portrait Now Playing transport, system Back handling, and edge-to-edge safe-area insets.

## Building

Run from the repository root (requires Android SDK + NDK r26+ and Java 17+):

```sh
sh android/build.sh
```

The signed APK is written to `target/android/ytm-rs_<version>_arm64.apk`.

## Installing on a device or emulator

```sh
adb install -r target/android/ytm-rs_*_arm64.apk
adb shell am start -n io.github.grapedjuice.ytmrs/.MainActivity
```
