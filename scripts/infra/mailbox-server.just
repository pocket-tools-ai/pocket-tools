set working-directory := '../..'

import '../mailbox.just'

image := "ghcr.io/einesdebutxaca/mailbox-server"

# Dash Chat's flake names the image after its own registry and version: it is
# loaded as that, then named after ours and the app's version.
#
# build Dash Chat's mailbox server docker image with nix, at the revision our mailbox crates come from, and load it into docker (e.g. just infra mailbox-server build)
build:
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(jq -r .version src-tauri/tauri.conf.json)
    script=$(nix build {{ mailbox-server-docker }} --print-out-paths --no-link)
    loaded=$("$script" | docker load | sed -n 's/^Loaded image: //p')
    docker tag "$loaded" {{image}}:$version
    echo "$loaded is now {{image}}:$version"

# push the image to the github container registry (requires docker login ghcr.io) (e.g. just infra mailbox-server push 0.1.0)
push version:
    docker push {{image}}:{{version}}

# create a droplet that runs the mailbox server behind caddy (e.g. ENV=production just infra mailbox-server create-droplet 0.1.0)
create-droplet version region='ams3' size='s-1vcpu-2gb':
    #!/usr/bin/env bash
    set -euo pipefail
    just infra _require-no-droplet "mailbox-server-{{replace(version, '.', '-')}}"
    if ! docker manifest inspect {{image}}:{{version}} > /dev/null; then
        echo "{{image}}:{{version}} is not in the registry (run: just infra mailbox-server build && just infra mailbox-server push {{version}})" >&2
        exit 1
    fi
    domain="${MAILBOX_DOMAIN:?Set ENV=production}"
    project="${DROPLET_PROJECT:?Set ENV=production}"
    project_id=$(doctl projects list --format ID,Name --no-header | grep " $project$" | cut -d' ' -f1)
    ssh_keys=$(doctl compute ssh-key list --format ID --no-header | paste -sd,)
    doctl compute droplet create "mailbox-server-{{replace(version, '.', '-')}}" \
        --image ubuntu-24-04-x64 \
        --region {{region}} \
        --size {{size}} \
        --project-id "$project_id" \
        --ssh-keys "$ssh_keys" \
        --user-data "#cloud-config
    packages:
      - docker.io
    runcmd:
      - mkdir -p /data /caddy
      - docker network create eines
      - docker run -d --name mailbox-server --restart unless-stopped --ulimit nofile=65536:65536 --network eines -v /data:/var/lib/mailbox-server {{image}}:{{version}}
      - docker run -d --name caddy --restart unless-stopped --network eines -p 80:80 -p 443:443 -v /caddy:/data caddy:2 caddy reverse-proxy --from $domain --to mailbox-server:80" \
        --wait \
        --format Name,PublicIPv4,Region

# check that the environment's mailbox server answers its health route (e.g. ENV=production just infra mailbox-server check)
check:
    #!/usr/bin/env bash
    set -euo pipefail
    url="${MAILBOX_URL:?Set ENV=production}"
    curl --fail --silent --show-error --max-time 10 "$url/health" | jq --exit-status '.status == "ok"' > /dev/null
    echo "ok: mailbox server answers at $url"

# build, publish and start the mailbox server for the current app version, point its domain at it and wait for https (e.g. ENV=production just infra mailbox-server deploy)
deploy:
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(jq -r .version src-tauri/tauri.conf.json)
    domain="${MAILBOX_DOMAIN:?Set ENV=production}"
    if ! docker manifest inspect {{image}}:$version > /dev/null; then
        just infra mailbox-server build
        just infra mailbox-server push $version
    fi
    just infra mailbox-server create-droplet $version
    ip=$(just infra ip mailbox-server-${version//./-})
    just infra point-domain "$domain" "$ip"
    just infra await-https "$domain" "$ip"
    just infra mailbox-server check
