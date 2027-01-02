{
  description = "Aeri, a native YouTube Music client";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

    # The newest stable release and nightly. The release workflow moves the
    # `stable` and `nightly` branches to each new release or nightly. flake.lock
    # records the commit each branch was at; `nix flake update` moves to the
    # newest.
    aeri-stable = {
      url = "github:grapedjuice/aeri/stable";
      flake = false;
    };
    aeri-nightly = {
      url = "github:grapedjuice/aeri/nightly";
      flake = false;
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      aeri-stable,
      aeri-nightly,
    }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      forAllSystems = fn: nixpkgs.lib.genAttrs supportedSystems (system: fn system);
      pkgs = system: nixpkgs.legacyPackages.${system};
      packageOf = system: src: (pkgs system).callPackage "${src}/linux/package.nix" { };
    in
    {
      packages = forAllSystems (system: {
        # Newest stable release, built from the stable branch.
        aeri = packageOf system aeri-stable;
        # The package's name before the app was renamed: the same as aeri,
        # with a warning to switch to aeri.
        ytm-rs = (pkgs system).lib.warn "ytm-rs is now aeri: use packages.${system}.aeri (or default) in the future" self.packages.${system}.aeri;
        # Newest nightly, built from the nightly branch.
        aeri-nightly = packageOf system aeri-nightly;
        # This checkout: main, or the commit the flake is at.
        aeri-edge = packageOf system ./.;
        default = self.packages.${system}.aeri;
      });
      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/ytm-rs";
        };
        aeri = {
          type = "app";
          program = "${self.packages.${system}.aeri}/bin/ytm-rs";
        };
        ytm-rs = (pkgs system).lib.warn "ytm-rs is now aeri: use apps.${system}.aeri (or default) in the future" self.apps.${system}.aeri;
        aeri-nightly = {
          type = "app";
          program = "${self.packages.${system}.aeri-nightly}/bin/ytm-rs";
        };
        aeri-edge = {
          type = "app";
          program = "${self.packages.${system}.aeri-edge}/bin/ytm-rs";
        };
      });
      devShells = forAllSystems (system: {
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
              libx11
              libxcursor
              libxrandr
            ]
          );
        };
      });
    };
}
