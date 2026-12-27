{ pkgs, server }:

pkgs.dockerTools.streamLayeredImage {
  name = "tool-viewer";
  tag = "latest";
  contents = [ pkgs.cacert ];
  extraCommands = ''
    mkdir -p data
    cp -r ${./well-known} well-known
  '';
  config = {
    Entrypoint = [ "${server}/bin/tool-viewer" ];
    Env = [
      # iroh verifies its relays against the system's certificates.
      "SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt"
      "DATA_DIR=/data"
      "WELL_KNOWN_DIR=/well-known"
    ];
    # Links the package to the repository on GitHub.
    Labels."org.opencontainers.image.source" = "https://github.com/pocket-tools-ai/pocket-tools";
  };
}
