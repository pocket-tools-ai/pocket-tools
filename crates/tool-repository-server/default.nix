{ inputs, self, ... }:

{
  perSystem = { pkgs, system, ... }:
    let
      overlays = [ (import inputs.rust-overlay) ];
      craneLibPkgs = import inputs.nixpkgs { inherit system overlays; };
      rust = craneLibPkgs.rust-bin.fromRustupToolchainFile "${self}/rust-toolchain.toml";
      craneLib = (inputs.crane.mkLib craneLibPkgs).overrideToolchain rust;
      src = craneLib.cleanCargoSource (craneLib.path self.outPath);

      cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      pname = cargoToml.package.name;
      version = cargoToml.package.version;

      commonArgs = {
        inherit src version pname;
        doCheck = false;
        buildInputs = [ pkgs.openssl ];
        nativeBuildInputs = [ pkgs.pkg-config pkgs.perl ];
        cargoExtraArgs = "-p tool-repository-server";
      };

      cargoArtifacts = craneLib.buildDepsOnly commonArgs;
    in
    {
      packages.tool-repository-server =
        craneLib.buildPackage (commonArgs // { inherit cargoArtifacts; });
    };
}
