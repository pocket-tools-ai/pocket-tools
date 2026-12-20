{ pkgs, server }:

pkgs.dockerTools.streamLayeredImage {
  name = "agent-gateway";
  tag = "latest";
  contents = [ pkgs.cacert ];
  config = {
    Entrypoint = [ "${server}/bin/agent-gateway" ];
    Env = [ "SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt" ];
  };
}
