# Aeri for Android

The native Android target uses the desktop application's Rust entry point, egui
interface, playback engine, YouTube Music backend, themes and translations.
The player runs locally on the phone and follows Android's screen orientation.
In portrait, the bottom tabs open Home, Explore, Library, Listen Together and
Settings. Tap a song's artwork or title on the mini player to expand it. Drag
the timeline to seek. The expanded player has playback modes, lyrics, queue,
speed and song actions. Its upper menu includes related songs and comments.
Android Back steps out of the current view and backgrounds the app at the root.
Enable Auto-rotate to return to the desktop layout and zoom in landscape.

### Touch controls

On narrow displays a playlist or album shows the artwork above its title.
Swipe up over a song to scroll. Tap a row to play or tap the menu at the
right for song actions. When the current playlist or queue permits sorting by
hand, drag the three lines on the left. To reorder your own playlist, wait
for loading to finish and use the custom order with search and selection off.
The Android build enables Rust compiler optimizations for the application,
egui rendering, audio playback and the AAC, MP3 and FLAC decoders.

## Installation

Install the ARM64 APK on a 64-bit ARM phone running Android 8.0 or newer with
OpenGL ES 3.0. Android may ask you to allow installation from the browser or file
manager. Keep Play Protect enabled. This build uses a development signing key.

The package ID is app.aerimusic.android. Upgrades retain app data
when signed with the same key.

## Building the native APK

Use Linux x86-64, a JDK (17 or newer), Rust stable, Android SDK Platform 35,
Build Tools 35.0.0, NDK r27c, host libclang, GCC, Perl, Make, zip and binutils.
Set ANDROID_HOME and ANDROID_NDK_HOME to the SDK and NDK roots. Set
LIBCLANG_PATH to your host libclang library if bindgen cannot find it.
From the checkout run

    rustup target add aarch64-linux-android
    cd android/native
    ./build.sh aarch64

For an emulator use the x86_64-linux-android Rust target and ./build.sh x86_64.
Passing both architectures builds a universal APK. Use a checkout that preserves
the assets, locales and vendor symlinks. The build outputs
android/build/native/Aeri-Native.apk and generates android/build/debug.jks
if absent. Keep the key private for upgrades. The native build has its own Cargo
manifest and lockfile, leaving the desktop dependency set intact.

## Platform differences

- Aeri uses Android media controls, audio focus and a foreground playback
  service. The UI fits one content column in portrait and uses the desktop
  layout in landscape.
- Android system WebView is used for interactive account sign-in and lyrics
  verification. Streaming uses the Rust player. Google may decline embedded
  sign-in. Account cookies use the repository's file fallback in private
  app storage. Android backups are disabled. Signing out clears WebView cookies.
- Imports use the system document picker. Exports and downloads use the app's
  external Documents and Music directories. Back up files before uninstalling.
- Desktop tray, global shortcuts, separate floating windows, computer audio
  loopback, desktop auto-update and external helper programs such as Node,
  yt-dlp and the Sing worker are unavailable. Android omits the desktop mini player, app icon,
  Discord and global shortcut categories, window and renderer settings,
  desktop updates, desktop audio device selectors and loopback recognition.
  Some desktop-specific choices can still appear in shared menus. External
  service features depend on the provider, account and network.


## Touch regression tests

Run `cargo test --manifest-path android/touch-tests/Cargo.toml` on a desktop.
The tests use the Android input adapter and a headless egui playlist fixture.
They exercise taps, batched and continuous swipes, drag handles, screen rotation
and a long Spanish heading at several widths. The fixture does not test the
Android window manager, graphics driver, audio or online services.

## Phone controls

In Settings, swipe vertically over a horizontal slider to scroll. Drag
sideways to change its value. On Android 12 and later, select System as
the accent color to use the device palette. The playback notification
includes previous, play/pause and next actions on Android 8–12.

To check a build on a phone, start a long playlist, scroll over a song and
reverse direction before lifting your finger. Open Settings and repeat on
a slider, then try a horizontal adjustment. Interrupt a swipe by opening
the notification shade and check that the next swipe still scrolls. With
a song playing, try the media controls from the lock screen.
