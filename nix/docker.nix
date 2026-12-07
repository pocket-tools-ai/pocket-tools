{ self, ... }:

{
  perSystem = { pkgs, self', lib, ... }:
    let
      appVersion = (builtins.fromJSON
        (builtins.readFile "${self}/src-tauri/tauri.conf.json")).version;
      name = "tool-repository-server";
    in
    {
      # A minimal image: the server binary and CA certs, no shell. It keeps no
      # state: tools that pass go to the mailbox given with --mailbox-url.
      packages = lib.optionalAttrs pkgs.stdenv.isLinux {
        tool-repository-server-docker = pkgs.dockerTools.streamLayeredImage {
          name = "ghcr.io/einesdebutxaca/${name}";
          tag = appVersion;
          config = {
            # Entrypoint (not Cmd) so deploy-time args can be appended.
            Entrypoint = [
              "${self'.packages.tool-repository-server}/bin/${name}"
              "--addr"
              "0.0.0.0:80"
            ];
            Env = [ "SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt" ];
            ExposedPorts = {
              "80/tcp" = { };
            };
            Labels = {
              "org.opencontainers.image.source" =
                "https://github.com/einesdebutxaca/einesdebutxaca";
            };
          };
        };
      };
    };
}
