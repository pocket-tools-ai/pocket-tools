{
  description = "Eines de Butxaca development flake";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.05";
    rust-overlay.url = "github:oxalica/rust-overlay";
    flake-parts.url = "github:hercules-ci/flake-parts";
  };

  outputs =
    inputs:
    inputs.flake-parts.lib.mkFlake { inherit inputs; } {
      imports = [
        ./nix/android.nix
        ./nix/servers.nix
      ];

      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
        "x86_64-darwin"
      ];

      perSystem =
        { lib, system, self', ... }:
        let
          overlays = [ (import inputs.rust-overlay) ];
          pkgs = import inputs.nixpkgs { inherit system overlays; };
          nodeVersion = lib.versions.major (lib.strings.trim (builtins.readFile ./.node-version));
          rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          # The same compiler without the phones' targets and the editor's
          # help, which CI has no use for and would unpack on every run.
          rustForCi =
            pkgs.rust-bin.stable.${(lib.importTOML ./rust-toolchain.toml).toolchain.channel}.minimal.override {
              extensions = [ "rustfmt" "clippy" ];
              # The relay's checks are WebAssembly.
              targets = [ "wasm32-unknown-unknown" ];
            };
          # Compiled crates are cached by the hash of what went into them, so
          # every worktree reuses the dependencies another one compiled. Not a
          # shared target folder: cargo would take one worktree's build of our
          # own crates as up to date in another.
          compilerCache = {
            RUSTC_WRAPPER = "${pkgs.sccache}/bin/sccache";
            SCCACHE_CACHE_SIZE = "40G";
          };
          hostBuildEnvHook = lib.optionalString pkgs.stdenv.isLinux ''
            # The Tauri CLI from npm is a prebuilt binary that dlopens liblzma.
            export LD_LIBRARY_PATH="${pkgs.xz.out}/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
            export GIO_EXTRA_MODULES="${pkgs.glib-networking}/lib/gio/modules"
            # GLib finds compiled GSettings schemas only through XDG_DATA_DIRS; nix's
            # GSETTINGS_SCHEMAS_PATH is folded into it by wrappers at install time,
            # which a dev shell never runs.
            export XDG_DATA_DIRS="$GSETTINGS_SCHEMAS_PATH''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
          '';
          # `packages` with what building and testing everything but Android takes.
          devShell = packages: pkgs.mkShell (compilerCache // {
            packages = packages ++ [
              pkgs.just
              pkgs."nodejs_${nodeVersion}"
              pkgs.pnpm
              pkgs.cargo-nextest
              pkgs.sccache
              pkgs.supabase-cli
              pkgs.jq
              pkgs.pkg-config
              # openssl-sys is built from source and its configure step is a perl script.
              pkgs.perl
            ]
            ++ lib.optionals pkgs.stdenv.isLinux [
              pkgs.cmake
              # webrtc-audio-processing-sys generates its bindings with bindgen.
              pkgs.rustPlatform.bindgenHook
              pkgs.gsettings-desktop-schemas
              pkgs.shared-mime-info
            ]
            ++ lib.optionals pkgs.stdenv.isDarwin [ pkgs.libiconv ];
            buildInputs = [
              pkgs.openssl
            ]
            ++ lib.optionals pkgs.stdenv.isLinux (
              with pkgs;
              [
                webkitgtk_4_1
                gtk3
                libsoup_3
                glib
                gdk-pixbuf
                librsvg
                dbus
                # The tool editor's voice plays and hears through ALSA, which PipeWire
                # serves, and cancels its own echo with WebRTC's audio processing.
                alsa-lib
                webrtc-audio-processing
                # The webview hears and plays sound through GStreamer, which finds
                # plugins only on GST_PLUGIN_SYSTEM_PATH_1_0: gstreamer's setup hook
                # sets it from these. Without them the microphone has 0 devices.
                gst_all_1.gstreamer
                gst_all_1.gst-plugins-base
                gst_all_1.gst-plugins-good
                pipewire
              ]
            );
            shellHook = hostBuildEnvHook;
          });
        in
        {
          devShells.default = devShell [
            rust
            pkgs.mprocs
            # Servers: their Droplets, and their images into the GitHub registry.
            pkgs.doctl
            pkgs.skopeo
          ];

          # Links with mold: the tests are some forty binaries.
          devShells.ci = devShell [ rustForCi pkgs.mold ];

          devShells.androidDev = pkgs.mkShell (compilerCache // {
            packages = [
              rust
              pkgs."nodejs_${nodeVersion}"
              pkgs.pnpm
              pkgs.jdk
              pkgs.cmake
              pkgs.perl
            ];
            inputsFrom = [ self'.devShells.androidSdk ];
            shellHook = hostBuildEnvHook + ''
              # The nix shell exports PKG_CONFIG, which the pkg-config crate
              # takes as "prepared for cross-compilation": build scripts would
              # then link this computer's libraries into the Android targets.
              export PKG_CONFIG_ALLOW_CROSS=0
            '';
          });
        };
    };
}
