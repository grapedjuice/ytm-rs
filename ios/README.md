# ytm-rs for iOS

This folder contains the iOS app bundle configuration, XcodeGen project specification, and Rust build scripts for **ytm-rs**.

## How it works
- **Display & GPU:** Uses `eframe` with `wgpu` on Apple Metal (`Metal` backend + Kawarp background shader).
- **Audio:** Streams and decodes natively via `rodio` / `symphonia` / `rusty-opus` with `AVAudioSessionCategoryPlayback` and background audio enabled (`UIBackgroundModes = ["audio"]`).
- **Network & TLS:** Uses `reqwest` and `tokio-tungstenite` backed by `rustls` + `webpki-roots`.
- **UI:** Responsive mobile layout with bottom navigation bar, compact mini-player, full-screen portrait Now Playing transport, and safe-area inset handling for Dynamic Island / notch / home indicator.
- **Sign-in (`WKWebView`):** Presents a modal `UINavigationController` + `WKWebView` sheet backed by an ephemeral `WKWebsiteDataStore::nonPersistentDataStore` and Mobile Safari `customUserAgent`. Observes redirects via `WKNavigationDelegate` and extracts session cookies (`SAPISID` / `sp_dc`, including `HttpOnly` cookies) from `WKHTTPCookieStore` once sign-in lands on YouTube Music or Spotify.

## Building

Run from the repository root (requires Xcode with the iPhoneOS SDK installed):

```sh
sh ios/build.sh
```

Outputs:
- `target/ios/sim/YT Music.app` (iOS Simulator `aarch64-apple-ios-sim`)
- `target/ios/device/YT Music.app` (iOS Device `aarch64-apple-ios`)
- `target/ios/ytm-rs_<version>_ios.ipa` (unsigned `.ipa` payload; sign with your Apple Developer team or AltStore/Sideloadly to install on a physical device)

## Installing on Simulator or Xcode

To boot and launch in the iOS Simulator:

```sh
xcrun simctl install booted "target/ios/sim/YT Music.app"
xcrun simctl launch booted io.github.grapedjuice.ytm-rs
```

To generate an Xcode project for signing and deploying to a device:

```sh
cd ios && xcodegen generate
```
