{ self, ... }:

{
  perSystem = { pkgs, self', lib, ... }:
    let
      appVersion = (builtins.fromJSON
        (builtins.readFile "${self}/src-tauri/tauri.conf.json")).version;
      name = "tool-repository-server";
    in
    {
      # A minimal image: the server binary and CA certs, no shell. Its state
      # lives in /var/lib/tool-repository-server: bind-mount a host directory
      # onto it (docker run -v /data:/var/lib/tool-repository-server ...).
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
              "--data-dir"
              "/var/lib/${name}"
              "--iroh-port"
              "11204"
            ];
            Env = [ "SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt" ];
            ExposedPorts = {
              "80/tcp" = { };
              "11204/udp" = { };
            };
            Volumes = { "/var/lib/${name}" = { }; };
            Labels = {
              "org.opencontainers.image.source" =
                "https://github.com/einesdebutxaca/einesdebutxaca";
            };
          };
        };
      };
    };
}
