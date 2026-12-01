{ lib,
  stdenvNoCC,
  fetchurl,
  makeWrapper,

  webkitgtk_4_1,
  gtk3,
  cairo,
  gdk-pixbuf,
  libsoup_3,
  glib,
  openssl,
  alsa-lib,
  dbus,
  gcc-unwrapped,
  libx11,
  libxcursor,
  libxrandr,
  libxkbcommon,
  wayland,
  vulkan-loader,
  libGL,
  libayatana-appindicator,

  # Passed in from flake.nix: the release tag's version and the tarball's sha256.
  # .github/workflows/update-flake.yml keeps them in sync with the newest release.
  version,
  sha256,
}:

# Wrap the prebuilt Linux binary from a GitHub release. The binary is built on
# Ubuntu and loads the system's GTK/WebKit/OpenSSL/etc. at run time, so it needs
# none of those to build — but it does need them present. This places the binary
# (plus its .desktop entry and icon) in the Nix store and, at launch, points its
# LD_LIBRARY_PATH at Nix's copies.
let
  repo = "grapedjuice/ytm-rs";

  # The libraries the binary loads. Some are only resolved transitively at run
  # time (wayland, vulkan-loader, X11, the ayatana tray), so they're listed even
  # though they may not show up as direct NEEDED entries.
  runtimeLibs = [
    webkitgtk_4_1 # libwebkit2gtk-4.1 and libjavascriptcoregtk-4.1
    gtk3
    cairo
    gdk-pixbuf
    libsoup_3
    glib # libglib-2.0, libgio-2.0, libgobject-2.0
    openssl # libssl.so.3, libcrypto.so.3
    alsa-lib
    dbus
    libx11
    libxcursor
    libxrandr
    libxkbcommon
    wayland
    vulkan-loader
    libGL
    libayatana-appindicator
    # The binary's C++ runtime: libstdc++.so.6 and libgcc_s.so.1.
    gcc-unwrapped.lib
  ];
in
stdenvNoCC.mkDerivation {
  pname = "ytm-rs";
  inherit version;

  nativeBuildInputs = [ makeWrapper ];

  src = fetchurl {
    url = "https://github.com/${repo}/releases/download/v${version}/ytm-rs-${version}-linux-x86_64.tar.gz";
    inherit sha256;
  };

  # A binary, not source: nothing to patch.
  #

  installPhase = ''
    # The tarball extracts to an inner ytm-rs-<version>-linux-x86_64/ directory,
    # present in the build's working directory.
    base="ytm-rs-${version}-linux-x86_64"
    if [ ! -f "$base/ytm-rs" ]; then base="."; fi

    install -Dm755 "$base/ytm-rs" $out/bin/ytm-rs

    # Menu entry and icon.
    install -Dm644 "$base/ytm-rs.desktop" $out/share/applications/ytm-rs.desktop
    install -Dm644 "$base/ytm-rs.png" $out/share/icons/hicolor/256x256/apps/ytm-rs.png

    # Load Nix's copies of the libraries instead of the system's.
    wrapProgram $out/bin/ytm-rs \
      --prefix LD_LIBRARY_PATH : "${lib.makeLibraryPath runtimeLibs}"
  '';

  meta = {
    description = "Native YouTube Music client (prebuilt release binary)";
    homepage = "https://github.com/${repo}";
    license = lib.licenses.gpl3Only;
    mainProgram = "ytm-rs";
    platforms = [ "x86_64-linux" ];
  };
}
