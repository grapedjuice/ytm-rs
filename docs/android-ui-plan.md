# ytm-rs Android Rewrite & Multi-Device UI Plan (Option B)

This document defines the engineering architecture and UI rewrite plan for **ytm-rs on Android**, built as a **single universal APK** (`com.ytmrs.android`) shared across three distinct device experiences:

1. **Android Phone** (Compact Portrait, `< 600dp` width — touch-first mobile redesign)
2. **Android TV** (`UI_MODE_TYPE_TELEVISION` — 10-foot D-pad & Leanback experience)
3. **Android Car Box / Aftermarket Head Unit** (`>= 600dp` wide landscape touch — preserves the current desktop `ytm-rs` layout with driving-safe ergonomics, plus Android Auto projection support)

Unlike the desktop app's 30-theme preset engine, the Android rewrite intentionally drops theme-preset switching and builds a **single cohesive native Jetpack Compose design system** modeled directly on the signature `ytm-rs` look and feel ([assets/themes/presets/ytm-rs.json](../assets/themes/presets/ytm-rs.json) & [src/theme.rs](../src/theme.rs)): dark translucent glass over the animated Kawarp album-art backdrop, dynamic sleeve-derived accent colors, Inter typography, and word-by-word karaoke lyrics.

---

## 1. System Architecture (`ytm-core` → UniFFI → Kotlin/Compose + Media3)

### 1.1 Workspace Structure

```text
ytm-rs/
├── crates/
│   ├── Cargo.toml                 # Standalone Android/core workspace
│   ├── ytm-core/                  # Pure-Rust engine (no egui, no native-tls, no desktop bins)
│   └── ytm-android-ffi/           # UniFFI cdylib (libytm_android_ffi.so) + uniffi-bindgen
├── android/                       # Gradle/Kotlin Jetpack Compose + Compose TV + Media3 app
│   ├── build-rust.ps1             # cargo-ndk + uniffi-bindgen Kotlin binding generator
│   └── app/src/main/
│       ├── java/com/ytmrs/android/
│       │   ├── core/              # CoreRepository, UniFFI wrappers, 60fps clock bridge
│       │   ├── media/             # PlaybackService (MediaLibraryService), AudioFocus, Android Auto
│       │   ├── auth/              # WebView login Activity, TV QR/LAN cookie handoff, Keystore
│       │   └── ui/
│       │       ├── theme/         # YtmTokens, Inter font family, glass modifiers, Kawarp shader
│       │       ├── components/    # Shared cards, track rows, karaoke renderer, queue, dialogs
│       │       ├── screens/       # Shared Home, Explore, Search, Library, Album/Artist, Settings, Jam
│       │       ├── phone/         # Phone adaptive shell (BottomNav, swipe MiniPlayer,Pager NP)
│       │       ├── tv/            # TV adaptive shell (tv-material NavigationDrawer, D-pad, 10ft NP)
│       │       └── car/           # Car Box shell (ytm-rs desktop layout + ultra-wide rail)
│       └── jniLibs/               # arm64-v8a, armeabi-v7a, x86_64 .so outputs
└── src/                           # Existing desktop egui app (untouched during initial phases)
```

### 1.2 Desktop Module Migration Map (`src/*.rs` → `crates/ytm-core`)

Inspection of `src/` shows that the core business logic is already cleanly separated from `egui`:

| Desktop Module(s) | Migration Target | Changes Needed for `ytm-core` |
| :--- | :--- | :--- |
| `innertube.rs`, `ytm.rs`, `ytmapi.rs`, `webmusic.rs` | `ytm-core::api` | Replace `reqwest` `default-tls` with `rustls-tls` (`webpki-roots` / `rustls-platform-verifier`). |
| `jsc.rs` + `assets/ejs/*.js` | `ytm-core::jsc` | Keep as-is (`rquickjs` compiles via NDK Clang); solves `sig` and `n` challenges in-process. |
| `stream.rs`, `hls.rs`, `hls/transport.rs` | `ytm-core::stream` | Keep as-is; provides progressive byte-range prefetch and HLS fallback. |
| `audio.rs`, `audio/{eq,limiter,reverb,stereo,tempo,spectrum}.rs` | `ytm-core::audio` | Keep pure-Rust DSP + `rodio`/`symphonia`/`rusty-opus`; gate desktop device enumeration workarounds (`alsa`, `wasapi`). |
| `lyrics.rs`, `lyrics_cache.rs`, `translate.rs` | `ytm-core::lyrics` | Keep as-is; returns structured word/syllable/line/plain timings for the Compose karaoke renderer. |
| `jam.rs` | `ytm-core::jam` | Switch `tokio-tungstenite` from `native-tls` to `rustls-tls-webpki-roots`. |
| `sponsorblock.rs`, `lastfm.rs`, `listenbrainz.rs`, `scrobble_store.rs` | `ytm-core::integrations` | Replace `open::that` / `Command::new("open")` with a Kotlin URL-launcher callback over UniFFI. |
| `downloads.rs`, `m4a.rs`, `opus.rs`, `cache.rs` | `ytm-core::storage` | Remove `rfd` and `directories::UserDirs`; write into app-private `filesDir` and trigger Kotlin `MediaStore` export callback when user wants public Music folder visibility. |
| `model.rs`, `link.rs`, `bidi.rs` | `ytm-core::model` | Remove `egui::Rect` helper (`square_uv` returns `[f32; 4]` normalized UV rect instead). |
| `art.rs` | `ytm-core::art` | Return `ArtPayload { rgba64x64: Vec<u8>, accent_argb: u32, brightness: f32 }` instead of `egui::Color32` / `ColorImage`. |
| `vault.rs` | `ytm-core::vault` | Drop `keyring`; store encrypted/private secrets in `filesDir` or delegate encryption to Kotlin `EncryptedSharedPreferences` / Android Keystore. |
| `chromecast.rs`, `airplay/*` | `ytm-core::cast` | Switch `chromecast.rs` from `native-tls` to `rustls` (or defer casting to Phase 6; Android also supports system Cast/MediaRouter). |
| `login.rs`, `turnstile.rs` | Replaced in Kotlin | Replaced by `WebView` + `CookieManager` (desktop child-process `tao`/`wry` cannot run on Android). |
| `ytdlp.rs`, `node.rs` | Dropped on Android | Android API 29+ SELinux enforces `noexec` on app data directories; rely exclusively on in-process `jsc.rs` + InnerTube clients (`visionOS` / `ANDROID_VR` / `webmusic`). |
| `tray.rs`, `hotkeys.rs`, `souvlaki` (`media.rs`), `update.rs`, `autostart.rs`, `rtss.rs`, `backdrop.rs`, `discord.rs` | Dropped / Replaced in Kotlin | Replaced by Android `MediaLibraryService`, `MediaSession`, `AudioFocus`, and Android Intent deep links. |
| `video.rs` (`openh264`), `shader.rs`, `theme.rs`, `preset.rs`, `ui/*` | Replaced in Kotlin | Music videos use Android `ExoPlayer` (`MediaCodec` hardware decode) instead of CPU `openh264`; UI/shaders move to Jetpack Compose + AGSL. |

### 1.3 UniFFI API Surface Design

To keep JNI overhead negligible (especially for 60fps progress bars, audio-reactive background pulses, and word-level karaoke lyrics), split the FFI into **three patterns**:

1. **Command / Query Methods (Async via `uniffi::export(async_runtime = "tokio")`)**:
   - `fetch_home(mood_params: Option<String>) -> HomeFeed`
   - `fetch_home_more(token: String) -> HomeFeedPage`
   - `fetch_explore() -> ExploreFeed`
   - `search(query: String, scope: SearchScope) -> SearchResults`
   - `suggest(query: String) -> Vec<SearchSuggestion>`
   - `fetch_collection(id: String, kind: CollectionKind) -> CollectionDetail`
   - `fetch_artist(id: String) -> ArtistDetail`
   - `fetch_library() -> LibrarySnapshot`
   - `fetch_lyrics(track: Track) -> LyricsSet`
   - `play_track(track: Track, queue_context: QueueContext)` / `queue_action(cmd: QueueCmd)`
   - `set_eq(preset_or_bands)` / `set_playback_params(speed, pitch, normalize, crossfade)`
   - `set_cookies(site: AuthSite, cookie_header: String)` / `sign_out(site: AuthSite)`

2. **Push Event Listener (`#[uniffi::export(callback_interface)]`)**:
   - `CoreEventListener::on_event(event: CoreEvent)` for discrete state transitions: `TrackChanged`, `QueueUpdated`, `ArtUpdated(ArtPayload)`, `LyricsReady`, `DownloadProgress`, `JamStateChanged`, `AuthExpired`, `ToastError(String)`.

3. **Lock-Free High-Frequency Playback Clock Poll**:
   - `playback_snapshot() -> PlaybackSnapshot { generation: u64, playing: bool, position_ms: u64, duration_ms: u64, audio_level: f32, buffered_ms: u64 }`
   - Called on a `withFrameNanos` / `LaunchedEffect` 30–60fps loop only while Now Playing / Karaoke Lyrics is visible (15–30fps or event-driven when browsing), reading atomics directly from `AudioStatus` with zero heap allocations on the audio thread.

### 1.4 Audio Engine & Background Playback (`MediaLibraryService`)

- **Recommended Audio Pipeline (Preserves Full `ytm-rs` DSP):**
  - Keep `ytm-core`'s `rodio` + `cpal` (Oboe/AAudio backend on Android) + pure-Rust DSP chain (`eq`, `limiter`, `reverb`, `stereo`, `tempo`, `rubato` pitch/speed, LUFS normalization, gapless `QueueNext`, and music-end crossfade).
  - Wrap `CoreEngine`'s audio state inside an AndroidX Media3 `SimpleBasePlayer` hosted by `PlaybackService : MediaLibraryService` (`android:foregroundServiceType="mediaPlayback"`).
  - **Why `SimpleBasePlayer`:** Android OS, lock screen, Bluetooth AVRCP, Android TV system media bar, Car steering wheel `KEYCODE_MEDIA_*`, and **Android Auto** all see a genuine Media3 `MediaSession`, while the actual audio bytes, EQ, crossfade, and gapless playback continue running in Rust Oboe.
  - **Fallback option if device Oboe quirks occur:** Expose resolved googlevideo/HLS stream URLs + headers from `ytm-core` so an optional Settings toggle ("Use system MediaCodec/ExoPlayer") can route audio through `ExoPlayer` for problematic aftermarket head units.
- **AudioFocus & Interruption Handling:**
  - Request `AUDIOFOCUS_GAIN` (`USAGE_MEDIA`, `CONTENT_TYPE_MUSIC`).
  - On `AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK` (Google Maps / Waze turn-by-turn navigation in a car): smoothly ramp Rust `AudioHandle` duck multiplier to `0.25x` and restore on regain.
  - On `AUDIOFOCUS_LOSS_TRANSIENT` (phone call / voice assistant): pause and remember `resume_after_focus`.
  - Register `AudioManager.ACTION_AUDIO_BECOMING_NOISY` receiver to pause immediately when headphones unplug or car Bluetooth disconnects, and wire `cpal` stream-disconnect error callback to `AudioCmd::DeviceLost` so Oboe reopens on route switches.
- **Android Auto Media Tree:**
  - `PlaybackService.onGetLibraryRoot` / `onGetChildren` queries `ytm-core` synchronously/async for `Home`, `Liked Songs`, `Playlists`, and `Downloads`, exposing native browse/play/search to standard Android Auto dashboards when plugged in from a phone.

### 1.5 Sign-In & Secure Storage

- **Phone & Car Box Login (`WebViewLoginActivity`):**
  - Uses `android.webkit.WebView` with User-Agent sanitized (removing the `; wv)` WebView token so Google Sign-In does not reject with `disallowed_useragent`).
  - Polls `CookieManager.getInstance().getCookie("https://music.youtube.com")` on page loads until `SAPISID` appears (mirroring `src/login.rs`), extracts the full cookie header, clears temporary WebView session if desired, and stores it via Android Keystore-backed `EncryptedSharedPreferences` (plus pushes to `ytm-core::set_cookies`).
  - Same pattern supports Spotify transfer (`sp_dc` cookie) and Turnstile challenges when `YTM_LYRICS_DIRECT` is enabled.
- **Android TV Login (Remote-Friendly):**
  - Typing Google credentials + 2FA with a TV D-pad is painful. Provide two options on TV:
    1. **Phone Companion Handoff (Primary):** Start a tiny loopback/LAN HTTPS or one-time PIN pairing page (`http://<tv-ip>:<port>`) shown as a **QR code** on the TV screen; user signs in or pastes/transfers session from their phone browser, or scans a QR from `ytm-rs` mobile.
    2. **Fallback WebView:** Open `WebViewLoginActivity` with D-pad/virtual cursor navigation for standalone TV boxes without a phone nearby.

---

## 2. Shared `ytm-rs` Visual Design System (Theme-Engine-Free)

All 3 device shells share one fixed design language derived from `assets/themes/presets/ytm-rs.json` and `src/theme.rs`:

### 2.1 Visual Tokens

| Token | Value | Usage |
| :--- | :--- | :--- |
| `Bg` | `#0C0A0E` | Root surface under animated Kawarp backdrop |
| `SurfacePanel` | `#16121C` @ 78% | Cards, queue drawer, bottom sheets, dialogs |
| `SurfaceGlassBar` | `#18141E` @ 55% | Floating player bar & bottom nav (`bar_alpha = 0.55`) |
| `SurfaceGlassSidebar` | `#14101A` @ 45% | Left glass sidebar / TV drawer |
| `TextPrimary` | `#F2F0F5` | Song titles, headers, active nav items |
| `TextDim` | `#B2ACBA` | Artists, subtitles, secondary actions |
| `TextFaint` | `#827C8C` | Durations, counts, hints, placeholders |
| `Accent` | Dynamic from `ArtPayload.accent_argb` (fallback `#FF3048`) | Play buttons, active nav indicator, seek progress, TV focus border |
| `Typography` | Bundled `Inter` (`Light`, `Regular`, `Medium`, `SemiBold`, `ExtraBold`) | Scales per form factor (1x Phone/Car, 1.25x TV 10-foot) |
| `Shapes` | Cover `12dp`, Card `8dp`, Thumb `5dp`, Panel `14dp`, PlayerBar `18dp`, SearchPill `21dp` | Identical across all targets |
| `Glass Effect` | API 31+: subtle `Modifier.blur` / `RenderEffect` over backdrop + 1dp `#FFFFFF14` hairline border; API 26–30: higher-opacity tinted scrim | Keeps frosted glass feel without tanking low-end TV/Car GPUs |

### 2.2 Kawarp Animated Background (`KawarpBackdrop.kt`)

Port of `src/shader.rs` (`VERTEX` + `FRAGMENT` Kawarp pipeline):
- **Input:** `64×64` pre-blurred/tinted RGBA textures from `ytm-core::art` (previous track `tex_b` and current track `tex_a`, crossfading via `u_blend` over `crossfade_secs`).
- **API 33+ (`RuntimeShader` / AGSL):** Run the exact 2-octave simplex noise domain-warp + vignette + contrast + dither fragment shader on a full-bleed `Canvas`, driven by `bg_time` (advances only while playing, optionally audio-reactive via `PlaybackSnapshot.audio_level`).
- **API 26–32 Fallback:** Smoothly crossfade two scaled/slowly-drifting `ImageBitmap`s of the `64×64` blurred art (`FilterQuality.Low` bilinear upsample gives free GPU smoothing) under a radial vignette & `0.30` dark scrim (`np_dim = 0.85` in Now Playing, dimmer `0.45` behind browse pages).
- **Power/Performance Guard:** Pause animation clock when app is backgrounded or paused; provide a "Reduce background motion" toggle in Settings for very low-end TV sticks or older car boxes.

### 2.3 Karaoke Lyrics Renderer (`KaraokeLyricsView.kt`)

Native Jetpack Compose port of `src/ui/karaoke.rs` (Better Lyrics engine):
- **Clock & Offsets:** Advance display time by `RICHSYNC_OFFSET = 150ms` (word/syllable-synced) or `LINE_OFFSET = 115ms` (line-synced), plus user per-song timing offset.
- **Word-Level Sweep:** Each word group renders a dim base layer (`TextPrimary @ 38%`) and a lit overlay clipped/masked with an animated horizontal linear gradient (`SWIPE_LEAD = 0.1`, `SWIPE_DURATION = 1.6x`, soft edge 10% of word width) plus subtle upward float (`letter_wave`) on active syllables.
- **Active Line Dynamics:** Lines animate scale `0.95f -> 1.0f` over `166ms` (`EASE_OUT`) when active, fade lit words back to dim over `500ms` after leaving, and display subtle text shadow/glow (`#FFFFFF66` / accent tint) on the active line.
- **Smooth Scroll & Interaction:** Auto-scroll via `LazyListState` using `CubicBezierEasing(0.86f, 0f, 0.2f, 1f)` (`750ms`) targeting `0.5s` ahead of current line; manual scroll pauses auto-scroll for `25s` (with a "Sync to current line" pill), and tapping (or D-pad clicking) any line seeks playback directly to `line.start_ms`.
- **Extras:** Render optional romanization and translation sub-lines directly beneath each lyric line, plus instrumental break dots (`...`) and source switcher (`BLyrics`, `Unison`, `LRCLib`, `YouTube`).

### 2.4 Shared Screen Inventory

Every device target renders the same logical feature set backed by shared `ViewModel`s:
- **Home** (mood filter chips, quick picks, Listen Again, mixes, infinite-scroll shelves)
- **Explore** (new releases, charts, moods & genres grid)
- **Search** (instant suggestions, scoped tabs: Top / Songs / Videos / Albums / Artists / Playlists / Library / Uploads)
- **Library** (Playlists, Saved Songs, Liked Music, Albums, Artists, Podcasts, History, Uploads, Offline Downloads)
- **Album / Playlist Detail** (hero header, Play / Shuffle / Download / Save actions, track list with filter/find)
- **Artist Detail** (banner, Play / Radio / Subscribe, Top Songs, Albums, Singles, Related Artists)
- **Now Playing** (Cover/Video toggle, transport + A-B loop/sleep timer, Karaoke Lyrics, Up Next Queue, Related, Comments)
- **Listen Together (Jam)** (create/join 6-char room code, member list, host control toggles)
- **Settings** (Account, Playback/Crossfade/Gapless, 10-band Equalizer, Downloads, Lyrics preferences, Connections: Last.fm / ListenBrainz / Spotify Transfer, About)

---

## 3. Device Type 1 — Android Phone (Compact Portrait, `< 600dp`)

Desktop `ytm-rs` enforces `MIN_SIZE = 760×480` with a `200–300dp` permanent sidebar, which does not fit `360–412dp` portrait phone screens. The phone UI replaces the desktop chrome completely while keeping the exact dark-glass visual identity:

### 3.1 Navigation & Chrome
- **Edge-to-Edge Insets:** Content scrolls cleanly behind transparent status & gesture navigation bars using `WindowInsets.safeDrawing` padding.
- **Glass Bottom Navigation Bar:** 4 top-level destinations (`Home`, `Explore`, `Library`, `Search`), `64dp` height + bottom nav inset, `#18141E` @ 70% translucent fill with top hairline divider.
- **Compact Top Bar:** Contextual title + Account avatar / Cast / Jam quick icon (Search lives in its own dedicated tab with auto-focused pill input and keyboard IME action `ImeAction.Search`, freeing horizontal header space).

### 3.2 Floating Swipe-Up Mini Player
- Docked `8dp` above the Bottom Navigation Bar (`62dp` height, `16dp` corner radius, `#18141E` @ 75% glass + thin `2dp` bottom progress line in dynamic `Accent`).
- **Gestures:**
  - **Tap or Swipe Up** (`> 40dp` vertical drag) → expands smoothly into the full-screen Now Playing sheet.
  - **Horizontal Swipe** on track title/cover → `Next` / `Previous` track with spring preview.
  - **Quick Actions:** Cover thumb (`44dp`), single-line title + artist marquee, Like toggle, Play/Pause button (`48dp` hit target).

### 3.3 Full-Screen Now Playing Sheet
- Modal full-screen sheet (`AnimatedVisibility` / anchored draggable `0f..1f` matching `bar_swipe.rs` swipe-down to dismiss).
- **3-Page Horizontal Pager** with compact top pill indicator (`Player` · `Lyrics` · `Up Next`):
  1. **Player Page:** Large square album art (`12dp` radius, soft glow shadow) or Video surface toggle, track title + artist link + Like/Dislike/Menu row, seekbar with timestamps & A-B loop markers, oversized Play/Pause (`64dp` circle) + Prev/Next + Shuffle/Repeat, and bottom utility bar (10-Band EQ sheet, Speed/Transpose sheet, Sleep Timer, Lyrics button, Queue button).
  2. **Karaoke Lyrics Page:** Full-height `KaraokeLyricsView` centered vertically with floating bottom mini-controls (Play/Pause + seek scrubber) and top-right source/romanization/offset chip.
  3. **Queue & Related Page:** Tabs for `Up Next` (drag-to-reorder handle + swipe-to-remove + Autoplay toggle) and `Related` (similar songs/albums/artists).

### 3.4 Touch-First Lists & Context Menus
- **Track Rows:** Minimum `60dp` row height, `48dp` cover thumb (`5dp` radius), `48dp` trailing `⋮` overflow button. Long-press anywhere on a card or row triggers haptic feedback and opens a **Material 3 `ModalBottomSheet`** (Play Next, Add to Queue, Radio, Add to Playlist, Download, Go to Album/Artist, Share) instead of desktop right-click menus.
- **Shelves & Grids:** Horizontal `LazyRow` shelves (`148dp` square cards) on Home; 2-column responsive `LazyVerticalGrid` on Explore/Library/Search-All.
- **Pull-to-Refresh:** Standard `PullToRefreshBox` on Home, Library, and Playlists.

---

## 4. Device Type 2 — Android TV (`UI_MODE_TYPE_TELEVISION`)

Built using **`androidx.tv:tv-material`** (`1.0.0`) styled with `ytm-rs`'s dark Kawarp glass palette, designed strictly for **D-pad remote navigation** at 10-foot viewing distance.

### 4.1 Screen Framing & Navigation Shell
- **Overscan Safe Padding:** Root container reserves `48dp` horizontal and `27dp` vertical margins (~5% of 1080p) so no text or focus ring is clipped on older TVs.
- **Collapsible Left `NavigationDrawer` (`tv-material`):**
  - Collapsed state: `72dp` translucent glass rail showing icons (`Search`, `Home`, `Explore`, `Library`, `Jam`, `Settings`, `Account`).
  - Expanded state (automatically opens when D-pad moves `Left` from page content): `236dp` glass drawer with labels—visually echoing desktop `ytm-rs`'s sidebar.
  - Persistent **Mini Now Playing Pill** anchored at the bottom-right or top-right when a track is playing (selectable via D-pad to jump straight into Full-Screen TV Now Playing).

### 4.2 D-Pad Focus Visuals & Keymap
- **Focus Ring & Elevation:** Every focusable card, chip, button, and track row uses `tv-material`'s `Surface` with:
  - `2.5dp` glowing border in dynamic `Accent` (or `#F2F0F5` on neutral controls)
  - `1.06x` scale animation on cards (`1.02x` on full-width rows) + subtle `12dp` shadow elevation
  - High-contrast text shift to `100%` `#F2F0F5` when focused.
- **Focus Memory (`focusRestorer`):** Returning (`Back`) from an Album/Artist page or vertical scroll restores focus to the exact shelf item the user came from, rather than resetting to the top-left of Home.
- **Remote Key Handling (`onPreviewKeyEvent`):**
  - `DPAD_UP/DOWN/LEFT/RIGHT`: Spatial traversal across shelves/rows; `LEFT` from column 0 opens the `NavigationDrawer`.
  - `DPAD_CENTER` / `ENTER`: Primary action (Play track / Open card); **Long-press `DPAD_CENTER`** or `KEYCODE_MENU` opens a focused TV side-sheet context menu (Add to Queue, Radio, Like, Go to Artist).
  - `MEDIA_PLAY_PAUSE`, `MEDIA_NEXT`, `MEDIA_PREVIOUS`, `MEDIA_STOP`: Routed globally to `PlaybackService` / `MediaSession` regardless of which screen is focused.
  - `BACK`: Closes overlay/drawer/Now Playing first; only exits app from top-level Home (with optional "Press Back again to exit" toast while music plays).

### 4.3 10-Foot Browsing & TV Now Playing / Karaoke Mode
- **Browse Shelves:** Horizontal `LazyRow` with `180dp` cards (`8dp` radius) and pivot scrolling; chip filters (`All`, `Relax`, `Energize`, `Focus`, etc.) sit at top as focusable pills.
- **Detail Pages (Album / Playlist / Artist):** Left-hand sticky hero column (`320dp` cover + Play / Shuffle / Save / Radio buttons) + right-hand scrollable track list (`56dp` tall focusable rows with inline track number, explicit badge, duration).
- **TV Now Playing / Karaoke Screen (`FLAG_KEEP_SCREEN_ON` active):**
  - **Left 40%:** Large `280–340dp` album cover (or embedded Video surface), `28sp` bold title, `18sp` artist, seek bar (D-pad Left/Right scrubs ±10s when focused), and large focusable transport row (`Prev`, `Play/Pause`, `Next`, `Like`, `Shuffle`, `Repeat`, `Queue/Lyrics toggle`).
  - **Right 60%:** Large 10-foot **Word-by-Word Karaoke Lyrics** (`28–34sp` active line, `22–26sp` upcoming lines) centered in the pane so lyrics are effortlessly readable across a living room; toggles cleanly to `Up Next` queue via remote button.
- **TV Sign-In Screen:** Displays a scannable **QR code + local LAN URL** (`http://<tv-ip>:port`) for instant Google cookie handoff from a phone, alongside an optional "Sign in on TV with remote" WebView fallback.

---

## 5. Device Type 3 — Android Car Box / Head Unit (`>= 600dp` Wide Landscape Touch)

Aftermarket Android Car Boxes (CarPlay AI Boxes) and Android head units run standard Android in fixed landscape on wide or ultra-wide displays (`1024×600`, `1280×720`, `1280×480`, `1920×720`, `1920×1080`). Per user requirements, **this target keeps the current `ytm-rs` desktop UI layout structure**, enhanced for touch safety and car screen proportions:

### 5.1 Preserved `ytm-rs` Layout + Ultra-Wide Adaptation
- **Left Glass Sidebar:**
  - Standard landscape (`widthDp >= 840 && heightDp >= 520`): `216dp` expanded glass sidebar with `Search`, `Home`, `Explore`, `Library` tabs, `Listen together`, `Settings`, and collapse toggle—mirroring [src/ui/shell.rs](../src/ui/shell.rs).
  - **Ultra-wide short displays** (`heightDp < 520`, e.g., `1280×480` or `1920×720` split/dash screens): Automatically defaults the sidebar to a **`72dp` icon rail** (still expandable via toggle) and hides redundant vertical spacers so shelves + player bar fit comfortably without clipping.
- **Top Bar:** Rounded `21dp` pill search bar + Back/Forward navigation arrows + Refresh + Account avatar + optional high-contrast/day-mode quick toggle.
- **Floating Glass Bottom Player Bar:**
  - `84dp` height (`72dp` on ultra-wide short screens), `18dp` corner radius, `12dp` outer margin, `#18141E` @ 65% glass fill.
  - Oversized driving-safe hit targets (`>= 52–56dp` touch boxes for `Prev`, `Play/Pause`, `Next`, `Like`, `Queue`, `Now Playing`), wide `24dp`-tall seekbar hit area, and clear `16sp`/`14sp` song & artist text.
- **Side-by-Side Now Playing Overlay:**
  - Slides up above the player bar exactly like [src/ui/nowplaying.rs](../src/ui/nowplaying.rs): left column shows album art + title/artist + transport/like controls; right column shows synced Karaoke Lyrics or Up Next queue.

### 5.2 Car-Specific Ergonomics & System Integration
- **Steering-Wheel & Head-Unit Hardware Keys:** `KEYCODE_MEDIA_NEXT`, `KEYCODE_MEDIA_PREVIOUS`, `KEYCODE_MEDIA_PLAY_PAUSE`, `KEYCODE_MEDIA_PLAY`, `KEYCODE_MEDIA_PAUSE` route directly through `MediaSession` even when Maps/Waze is in the foreground.
- **Navigation Ducking & Auto-Resume:** `AudioFocus` ducks music smoothly during GPS voice guidance; optional Settings toggle **"Resume playback when car starts"** restarts the last queue on launch if desired.
- **Daylight Glare Readability:** Optional **"Car high-contrast glass"** toggle raises card/bar opacity from `0.55` to `0.82` and slightly boosts dim text contrast so song rows stay legible in direct sunlight.
- **Touch Safety:** Replaces hover-only desktop affordances (like hover play buttons on cards or right-click menus) with tap-to-play and large `48dp+` `⋮` action buttons / bottom-sheet menus.
- **Android Auto Projection Bonus:** When the same APK runs on a phone connected to a car's stock head unit, `PlaybackService` (`MediaLibraryService` + `automotive_app_desc.xml`) exposes `Home`, `Liked Songs`, `Playlists`, `Downloads`, and playback controls natively in Android Auto.

---

## 6. Phased Delivery & Verification Plan

| Phase | Deliverables | Verification Gate |
| :--- | :--- | :--- |
| **Phase 1: Core Extraction (`ytm-core`)** | Port `innertube`, `ytm`, `ytmapi`, `webmusic`, `jsc`, `stream`, `hls`, `lyrics`, `model`, `art`, `jam` into `crates/ytm-core`; expose async UniFFI API & clock snapshot in `ytm-android-ffi`. | `cargo test` passes on host; `cargo ndk` builds `arm64-v8a` / `armeabi-v7a` / `x86_64` `.so` libraries; Kotlin integration test fetches Home feed & resolves a stream URL. |
| **Phase 2: Audio Service & Auth** | Wire `rodio`/Oboe (`ytm-core::audio`) to Media3 `SimpleBasePlayer` in `PlaybackService` (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`), `AudioFocus`, noisy-disconnect handling, `WebViewLoginActivity` + `EncryptedSharedPreferences`. | Screen-off background playback continues >15 min; Maps-style transient ducking works; Bluetooth AVRCP + notification controls update metadata/seek; Google login persists across restarts. |
| **Phase 3: Shared Design System & Car Box UI** | Implement `YtmTokens`, `KawarpBackdrop` (AGSL + fallback), `KaraokeLyricsView`, shared screen ViewModels, and the Car Box wide-landscape shell preserving `ytm-rs` layout. | `android run` verified on landscape tablet/car emulator (`1280×720` and `1280×480` ultra-wide) via `android screen` visual checks. |
| **Phase 4: Android Phone UI** | Implement `PhoneScaffold` (BottomNav, swipe MiniPlayer, 3-pager Now Playing, `ModalBottomSheet` menus, 2-col grids, edge-to-edge insets) + Android Auto `MediaLibraryService` browse tree. | Verified on portrait Phone AVD (`1080×2400`) across swipe gestures, IME search, rotation, and background playback. |
| **Phase 5: Android TV UI** | Implement `TvScaffold` (`tv-material` collapsible `NavigationDrawer`, accent focus rings, `focusRestorer`, overscan margins, 10ft Karaoke Now Playing, QR/LAN login pairing). | Verified on Android TV AVD (`1920×1080`) using D-pad-only navigation (`DPAD_*`, `CENTER`, `BACK`, `MEDIA_*`) and `android screen` inspection. |
| **Phase 6: Downloads, Video & Release** | Offline downloads (`MediaStore` export + offline playback), `ExoPlayer` music-video toggle, EQ/Tempo/Sleep Timer sheets, release signing, APK size/ABI split tuning. | Release APK tested on physical Phone, Android TV box, and Car Android Box; `assembleRelease` passes cleanly. |

### Verification AVD Matrix (`android emulator` + `android screen`)

1. **Phone Portrait:** Pixel-class AVD (`1080×2400`, `420dpi`, API 35) — validates bottom nav, swipe mini-player, soft keyboard, background `MediaSession`.
2. **Android TV 1080p:** Android TV AVD (`1920×1080`, `xhdpi`, `leanback`, API 34/35) — validates `LEANBACK_LAUNCHER` banner, D-pad focus rings, overscan padding, 10-foot karaoke.
3. **Car Box Ultra-Wide & Standard:** Landscape tablet/car AVDs (`1280×480` and `1280×720`, `mdpi`/`hdpi`, API 33) — validates `ytm-rs` desktop-faithful layout, ultra-wide icon rail fallback, and large touch hitboxes.
