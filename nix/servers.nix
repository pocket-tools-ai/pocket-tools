# Every crate with an image.nix is a server: `nix build .#<crate>-image`
# streams its Docker image, which `just droplet deploy <crate>` runs.
{ inputs, ... }:

{
  perSystem =
    { lib, system, ... }:
    let
      pkgs = import inputs.nixpkgs {
        inherit system;
        overlays = [ (import inputs.rust-overlay) ];
      };
      # The app's Rust, without the phone and wasm targets its toolchain file
      # also downloads.
      rustVersion = (lib.importTOML ../rust-toolchain.toml).toolchain.channel;
      rust = pkgs.rust-bin.stable.${rustVersion}.minimal;
      rustPlatform = pkgs.makeRustPlatform {
        cargo = rust;
        rustc = rust;
      };
      # Cargo reads every workspace member's manifest and finds its targets
      # even to build one crate; src-tauri/gen alone is gigabytes of Android
      # builds.
      src = lib.fileset.toSource {
        root = ../.;
        fileset = lib.fileset.unions [
          ../Cargo.toml
          ../Cargo.lock
          ../crates
          ../supabase/crates
          ../src-tauri/Cargo.toml
          ../src-tauri/build.rs
          ../src-tauri/src
          ../toolkit/api.js
          ../toolkit/error-reporter.js
          ../toolkit/fetch.js
        ];
      };
      buildServer =
        crate:
        rustPlatform.buildRustPackage {
          pname = crate;
          version = "0.1.0";
          inherit src;
          cargoLock = {
            lockFile = ../Cargo.lock;
            # Pinned revisions in Cargo.lock: no hash to keep in step by hand.
            allowBuiltinFetchGit = true;
          };
          cargoBuildFlags = [
            "-p"
            crate
          ];
          # `just check` runs them; here they'd build the whole workspace.
          doCheck = false;
        };
      servers = lib.filter (crate: builtins.pathExists ../crates/${crate}/image.nix) (
        lib.attrNames (lib.filterAttrs (_: type: type == "directory") (builtins.readDir ../crates))
      );
    in
    {
      packages = lib.listToAttrs (
        map (crate: {
          name = "${crate}-image";
          value = import ../crates/${crate}/image.nix {
            inherit pkgs;
            server = buildServer crate;
          };
        }) servers
      );
    };
}
