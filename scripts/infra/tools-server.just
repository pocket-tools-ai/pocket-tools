set working-directory := '../..'

image := "ghcr.io/einesdebutxaca/tools-server"

# build the tools server's docker image with nix and load it into docker (e.g. just infra tools-server build)
build:
    #!/usr/bin/env bash
    set -euo pipefail
    script=$(nix build .#tools-server-docker --print-out-paths --no-link)
    "$script" | docker load

# push the image to the github container registry (requires docker login ghcr.io) (e.g. just infra tools-server push 0.1.0)
push version:
    docker push {{image}}:{{version}}

# create a droplet that runs the tools server behind caddy (e.g. ENV=production just infra tools-server create-droplet 0.1.0)
create-droplet version region='ams3' size='s-1vcpu-1gb':
    #!/usr/bin/env bash
    set -euo pipefail
    just infra _require-no-droplet "tools-server-{{replace(version, '.', '-')}}"
    if ! docker manifest inspect {{image}}:{{version}} > /dev/null; then
        echo "{{image}}:{{version}} is not in the registry (run: just infra tools-server build && just infra tools-server push {{version}})" >&2
        exit 1
    fi
    domain="${TOOLS_SERVER_DOMAIN:?Set ENV=production}"
    mailbox_url="${MAILBOX_URL:?Set ENV=production}"
    project="${DROPLET_PROJECT:?Set ENV=production}"
    project_id=$(doctl projects list --format ID,Name --no-header | grep " $project$" | cut -d' ' -f1)
    ssh_keys=$(doctl compute ssh-key list --format ID --no-header | paste -sd,)
    doctl compute droplet create "tools-server-{{replace(version, '.', '-')}}" \
        --image ubuntu-24-04-x64 \
        --region {{region}} \
        --size {{size}} \
        --project-id "$project_id" \
        --ssh-keys "$ssh_keys" \
        --user-data "#cloud-config
    packages:
      - docker.io
    runcmd:
      - mkdir -p /caddy
      - docker network create eines
      - docker run -d --name tools-server --restart unless-stopped --ulimit nofile=65536:65536 --network eines {{image}}:{{version}} --mailbox-url $mailbox_url
      - docker run -d --name caddy --restart unless-stopped --network eines -p 80:80 -p 443:443 -v /caddy:/data caddy:2 caddy reverse-proxy --from $domain --to tools-server:80" \
        --wait \
        --format Name,PublicIPv4,Region

# check that the environment's tools server answers its health route (e.g. ENV=production just infra tools-server check)
check:
    #!/usr/bin/env bash
    set -euo pipefail
    url="${TOOLS_SERVER_URL:?Set ENV=production}"
    curl --fail --silent --show-error --max-time 10 "$url/health" | jq --exit-status '.status == "ok"' > /dev/null
    echo "ok: tools server answers at $url"

# build, publish and start the tools server for the current app version, point its domain at it and wait for https (e.g. ENV=production just infra tools-server deploy)
deploy:
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(jq -r .version src-tauri/tauri.conf.json)
    domain="${TOOLS_SERVER_DOMAIN:?Set ENV=production}"
    if ! docker manifest inspect {{image}}:$version > /dev/null; then
        just infra tools-server build
        just infra tools-server push $version
    fi
    just infra tools-server create-droplet $version
    ip=$(just infra ip tools-server-${version//./-})
    just infra point-domain "$domain" "$ip"
    just infra await-https "$domain" "$ip"
    just infra tools-server check
