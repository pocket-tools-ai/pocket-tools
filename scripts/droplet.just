set working-directory := '..'

# A server is a crate with an image.nix (its Docker image) and a deploy.env
# (its domain, port and settings). Each one runs on its own Droplet,
# `<server>-<ENV>`, behind Caddy.

registry := "ghcr.io/pocket-tools-ai"

# list the servers there are
servers:
    @for image in crates/*/image.nix; do basename "$(dirname "$image")"; done

# create a server's Droplet, unless it exists, and deploy it (e.g. ENV=production just droplet up tool-viewer)
up SERVER: (create SERVER) (deploy SERVER)

# create a server's Droplet with Docker, unless it exists (DROPLET_REGION, fra1 if unset; DROPLET_SIZE, s-1vcpu-1gb if unset)
create SERVER: _env
    #!/usr/bin/env bash
    set -euo pipefail
    . crates/{{ SERVER }}/deploy.env
    name="{{ SERVER }}-$ENV"
    if doctl compute droplet get "$name" >/dev/null 2>&1; then
        echo "$name exists"
    else
        keys=$(doctl compute ssh-key list --format ID --no-header | paste -sd, -)
        if [ -z "$keys" ]; then
            echo "DigitalOcean has none of your SSH keys: doctl compute ssh-key import <name> --public-key-file ~/.ssh/id_ed25519.pub" >&2
            exit 1
        fi
        doctl compute droplet create "$name" --wait \
            --image ubuntu-24-04-x64 \
            --region "${DROPLET_REGION:-fra1}" \
            --size "${DROPLET_SIZE:-s-1vcpu-1gb}" \
            --ssh-keys "$keys" \
            --user-data-file scripts/droplet-init.yaml
    fi
    ip=$(just droplet _ip {{ SERVER }})
    # sshd comes up a little after the Droplet says it is active.
    for _ in $(seq 30); do
        ssh -o StrictHostKeyChecking=accept-new -o ConnectTimeout=5 "root@$ip" true 2>/dev/null && break
        sleep 5
    done
    ssh "root@$ip" cloud-init status --wait >/dev/null
    echo "$name is at $ip: point $DOMAIN ${REDIRECTED_DOMAINS:-} at it (A records) for Caddy to get their certificates"

# build a server's image, push it to the GitHub registry and run it on its Droplet
deploy SERVER: _env
    #!/usr/bin/env bash
    set -euo pipefail
    . crates/{{ SERVER }}/deploy.env
    # The secret settings, never committed.
    if [ -f ".env.$ENV.local" ]; then set -a; . "./.env.$ENV.local"; set +a; fi
    ip=$(just droplet _ip {{ SERVER }})
    tag=$(git rev-parse --short HEAD)
    git diff --quiet HEAD || tag="$tag-dirty"
    image="{{ registry }}/{{ SERVER }}:$tag"

    stream=$(nix build ".#{{ SERVER }}-image" --no-link --print-out-paths)
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    "$stream" > "$tmp/image.tar"
    skopeo copy --dest-creds "$(gh api user -q .login):$(gh auth token)" \
        "docker-archive:$tmp/image.tar" "docker://$image"

    for setting in $SETTINGS; do
        # An empty one is left out, as if unset.
        if [ -n "${!setting:-}" ]; then printf '%s=%s\n' "$setting" "${!setting}"; fi
    done > "$tmp/server.env"
    # Both on the host's network: with a published port, Docker hands IPv6
    # visitors over from its own address, and the servers' per-address
    # limits would count them all as one.
    cat > "$tmp/compose.yaml" <<EOF
    services:
      server:
        image: $image
        network_mode: host
        restart: unless-stopped
        env_file: server.env
        environment:
          ADDR: 127.0.0.1:$PORT
        volumes:
          - data:/data
      caddy:
        image: caddy:2.11.9
        network_mode: host
        restart: unless-stopped
        volumes:
          - ./Caddyfile:/etc/caddy/Caddyfile:ro
          - caddy-data:/data
          - caddy-config:/config
    volumes:
      data:
      caddy-data:
      caddy-config:
    EOF
    # Caddy gets the certificate itself and sets X-Forwarded-For to the
    # visitor alone, dropping whatever a visitor sent.
    {
        printf '%s {\n\tencode\n\treverse_proxy 127.0.0.1:%s\n}\n' "$DOMAIN" "$PORT"
        for redirected in ${REDIRECTED_DOMAINS:-}; do
            printf '%s {\n\thandle /.well-known/* {\n\t\treverse_proxy 127.0.0.1:%s\n\t}\n\thandle {\n\t\tredir https://%s{uri} permanent\n\t}\n}\n' \
                "$redirected" "$PORT" "$DOMAIN"
        done
    } > "$tmp/Caddyfile"

    dir="/opt/{{ SERVER }}"
    ssh "root@$ip" "mkdir -p $dir && umask 077 && cat > $dir/server.env" < "$tmp/server.env"
    scp -q "$tmp/compose.yaml" "$tmp/Caddyfile" "root@$ip:$dir/"
    # The repository is private, and so are its images.
    if [ -n "${GHCR_PULL_TOKEN:-}" ]; then
        echo "$GHCR_PULL_TOKEN" | ssh "root@$ip" docker login ghcr.io -u token --password-stdin >/dev/null
    fi
    ssh "root@$ip" "cd $dir && docker compose pull -q && docker compose up -d && docker image prune -af >/dev/null"
    echo "{{ SERVER }} $tag runs at https://$DOMAIN"

_ip SERVER: _env
    @doctl compute droplet get "{{ SERVER }}-$ENV" --format PublicIPv4 --no-header

_env:
    #!/usr/bin/env bash
    if [ -z "${ENV:-}" ]; then
        echo "Say which backend: ENV=production (its settings are .env.production and .env.production.local)" >&2
        exit 1
    fi
