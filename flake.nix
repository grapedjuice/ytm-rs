{
  description = "Native YouTube Music client";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      # The dev shell builds the source, which cross-compiles on both Linux
      # arches. The packaged app wraps the prebuilt release binary, which the
      # Release workflow publishes for x86_64 Linux only (a single
      # ytm-rs-<version>-linux-x86_64 tarball), so it's offered on x86_64 only.
      devSystems = [ "x86_64-linux" "aarch64-linux" ];
      releaseSystems = [ "x86_64-linux" ];

      # The prebuilt Linux binary the flake wraps. .github/workflows/update-flake.yml
      # bumps these to the newest release automatically.
      version = "0.4.0";
      tarballSha256 = "2bd7fbee6d5267715f1e169b54d3a0b62712761d6c12cfa2e6b66cd1fa427fab";

      forSystems = systems: fn: nixpkgs.lib.genAttrs systems (system: fn system);
      pkgs = system: nixpkgs.legacyPackages.${system};
    in
    {
      packages = forSystems releaseSystems (system: {
        # The prebuilt release binary, wrapped with its GTK/WebKit runtime.
        ytm-rs = (pkgs system).callPackage ./linux/release.nix {
          version = version;
          sha256 = tarballSha256;
        };
        default = self.packages.${system}.ytm-rs;
      });
      apps = forSystems releaseSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/ytm-rs";
        };
      });
      devShells = forSystems devSystems (system: {
        default = (pkgs system).mkShell {
          packages = with (pkgs system); [
            stdenv
            rustc
            cargo
            cargo-auditable
            clippy
            pkg-config
            wrapGAppsHook3

            webkitgtk_4_1
            gtk3
            cairo
            gdk-pixbuf
            libsoup_3
            glib
            openssl
            dbus
            alsa-lib
          ];
          # The shell's OpenSSL, not the copy other Linux builds compile in (Cargo.toml).
          OPENSSL_NO_VENDOR = "1";
          LD_LIBRARY_PATH = (pkgs system).lib.makeLibraryPath (
            with (pkgs system);
            [
              wayland
              libxkbcommon
              vulkan-loader
              libGL
              libayatana-appindicator
              libx11
              libxcursor
              libxrandr
            ]
          );
        };
      });
    };
}
