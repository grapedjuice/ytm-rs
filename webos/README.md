# ytm-rs for LG webOS TV

This folder contains the native LG webOS TV (`"type": "native"`) configuration and `.ipk` packaging scripts for **ytm-rs**.

## How it works
- **Display & GPU:** Dynamically loads the TV's pre-installed `libSDL2-2.0.so.0` and OpenGL ES 2.0/3.0 (`egui_glow` + Kawarp background shader).
- **Audio:** Streams and decodes natively via `rodio` / `symphonia` / `rusty-opus` through ALSA/PulseAudio.
- **TV Remote & Magic Remote:**
  - Magic Remote pointer and scroll wheel map directly to the UI.
  - D-Pad arrows and OK navigate focusable controls.
  - TV **Back** button closes Now Playing / dialogs / modals or navigates back in page history.
  - TV **Play / Pause / Stop / Rewind / Fast Forward / Channel Next / Prev** buttons control playback.
- **Sign-in on TV:** Clicking **Sign in with Google** (or **Sign in to Spotify**) opens a temporary local web page on your TV (`http://<tv-ip>:26541/`) so you can sign in from your phone or computer on the same Wi-Fi.

## Building the `.ipk`

Run the helper script from the repository root:

```sh
sh webos/build.sh
```

Or cross-compile manually and package:

```sh
cargo build --release --target armv7-unknown-linux-gnueabi --no-default-features --features webos
sh webos/ipk.sh target/armv7-unknown-linux-gnueabi/release/ytm-rs "$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)" target/webos
```

The package is written to `target/webos/com.grapedjuice.ytmrs_<version>_arm.ipk`.

## Installing on your TV

Requires **Developer Mode** (LG Content Store Developer Mode app) or **webOS Homebrew Channel** (`webosbrew`):

```sh
ares-install --device <your-tv-name> target/webos/com.grapedjuice.ytmrs_*.ipk
ares-launch --device <your-tv-name> com.grapedjuice.ytmrs
```

You can also install the `.ipk` file through **webOS Dev Manager**'s GUI installer.
