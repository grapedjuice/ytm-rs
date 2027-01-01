{
  description = "Aeri, a native YouTube Music client";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      forAllSystems = fn: nixpkgs.lib.genAttrs supportedSystems (system: fn system);
      pkgs = system: nixpkgs.legacyPackages.${system};

      # The newest stable release and nightly. The release workflow sets these
      # to the commit of each new release and nightly; `nix flake update` (or
      # the new rev in flake.lock) picks the change up.
      release = { version = "0.5.2"; rev = "fefcf5bfb673fc21d9ac8fe77799a9d099ecaa76"; };
      nightly = { version = "0.5.3-nightly.20270101"; rev = "f2cb2d82bc9d008d255721ee92d3b4eb3d9e130d"; };

      # Fetched by rev, so no hash to keep: the commit pins the tree.
      sourceOf = channel: builtins.fetchGit {
        url = "https://github.com/grapedjuice/aeri";
        inherit (channel) rev;
      };
      packageOf = system: src: (pkgs system).callPackage "${src}/linux/package.nix" { };
    in
    {
      packages = forAllSystems (system: {
        # Newest stable release.
        aeri = packageOf system (sourceOf release);
        # Newest nightly.
        aeri-nightly = packageOf system (sourceOf nightly);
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
