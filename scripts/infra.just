set working-directory := '..'

image := "ghcr.io/einesdebutxaca/tool-repository-server"

# a short ttl, so that clients follow the domain to a replacement droplet within a minute
a_record_ttl_seconds := '60'

# build the tool repository server's docker image with nix and load it into docker (e.g. just infra build)
build:
    #!/usr/bin/env bash
    set -euo pipefail
    script=$(nix build .#tool-repository-server-docker --print-out-paths --no-link)
    "$script" | docker load

# push the image to the github container registry (requires docker login ghcr.io) (e.g. just infra push 0.1.0)
push version:
    docker push {{image}}:{{version}}

# create a droplet that runs the tool repository server behind caddy (e.g. ENV=production just infra create-droplet 0.1.0)
create-droplet version region='ams3' size='s-1vcpu-1gb': (_require-no-droplet "tool-repository-server-" + replace(version, '.', '-'))
    #!/usr/bin/env bash
    set -euo pipefail
    if ! docker manifest inspect {{image}}:{{version}} > /dev/null; then
        echo "{{image}}:{{version}} is not in the registry (run: just infra build && just infra push {{version}})" >&2
        exit 1
    fi
    domain="${TOOL_REPOSITORY_DOMAIN:?Set ENV=production}"
    project="${DROPLET_PROJECT:?Set ENV=production}"
    project_id=$(doctl projects list --format ID,Name --no-header | grep " $project$" | cut -d' ' -f1)
    ssh_keys=$(doctl compute ssh-key list --format ID --no-header | paste -sd,)
    # iroh's udp port is published directly: phones connect to it, not through caddy
    doctl compute droplet create "tool-repository-server-{{replace(version, '.', '-')}}" \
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
      - docker run -d --name tool-repository-server --restart unless-stopped --ulimit nofile=65536:65536 --network eines -p 11204:11204/udp -v /data:/var/lib/tool-repository-server {{image}}:{{version}} --client-ip rightmost-forwarded-for
      - docker run -d --name caddy --restart unless-stopped --network eines -p 80:80 -p 443:443 -v /caddy:/data caddy:2 caddy reverse-proxy --from $domain --to tool-repository-server:80" \
        --wait \
        --format Name,PublicIPv4,Region

_require-no-droplet name:
    #!/usr/bin/env bash
    set -euo pipefail
    if doctl compute droplet list --format Name --no-header | grep -qx "{{name}}"; then
        echo "droplet {{name}} already exists" >&2
        exit 1
    fi

# print the public ip of a droplet (e.g. just infra ip tool-repository-server-0-1-0)
ip name:
    @doctl compute droplet list --format Name,PublicIPv4 --no-header | awk -v name="{{name}}" '$1 == name { print $2 }'

# point a domain at an ip: creates or repoints the A record when digital ocean hosts the domain's zone, otherwise prints the record to set by hand
point-domain domain ip:
    #!/usr/bin/env bash
    set -euo pipefail
    domain="{{domain}}"
    zone=$(doctl compute domain list --format Domain --no-header | awk -v domain="$domain" 'substr(domain, length(domain) - length($1)) == "." $1' | head -n 1)
    if [ -z "$zone" ]; then
        echo "digital ocean does not host the zone of $domain: set its A record to {{ip}} by hand"
        exit 0
    fi
    record_name="${domain%.$zone}"
    record_id=$(doctl compute domain records list "$zone" --format ID,Type,Name --no-header | awk -v name="$record_name" '$2 == "A" && $3 == name { print $1 }')
    if [ -n "$record_id" ]; then
        doctl compute domain records update "$zone" --record-id "$record_id" --record-data {{ip}} --record-ttl {{a_record_ttl_seconds}}
    else
        doctl compute domain records create "$zone" --record-type A --record-name "$record_name" --record-data {{ip}} --record-ttl {{a_record_ttl_seconds}}
    fi

# wait until a domain serves https with a valid certificate, restarting caddy on its droplet once if it does not get there on its own
await-https domain ip:
    #!/usr/bin/env bash
    set -euo pipefail
    serves_https_within_5_minutes() {
        for _ in $(seq 30); do
            if curl --silent --output /dev/null --max-time 10 --resolve "{{domain}}:443:{{ip}}" "https://{{domain}}/health"; then
                return 0
            fi
            sleep 10
        done
        return 1
    }
    echo "waiting for https://{{domain}}"
    if serves_https_within_5_minutes; then
        exit 0
    fi
    # caddy backs off for minutes after a failed certificate request, and each restart spends one of let's encrypt's 5 failed validations per hour
    echo "restarting caddy on {{ip}}"
    ssh -o StrictHostKeyChecking=accept-new "root@{{ip}}" docker restart caddy
    if ! serves_https_within_5_minutes; then
        echo "https://{{domain}} still has no valid certificate: check that it resolves to {{ip}} and read 'docker logs caddy' on the droplet" >&2
        exit 1
    fi

# check that the environment's tool repository answers its health route and print its iroh endpoint id (e.g. ENV=production just infra check)
check:
    #!/usr/bin/env bash
    set -euo pipefail
    url="${TOOL_REPOSITORY_URL:?Set ENV=production}"
    curl --fail --silent --show-error --max-time 10 "$url/health" | jq --exit-status '.status == "ok"' > /dev/null
    echo "ok: tool repository answers at $url, iroh endpoint $(curl --fail --silent --max-time 10 "$url/node" | jq -r .endpointId)"

# build, publish and start the tool repository for the current app version, point its domain at it and wait for https (e.g. ENV=production just infra deploy)
deploy:
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(jq -r .version src-tauri/tauri.conf.json)
    if ! docker manifest inspect {{image}}:$version > /dev/null; then
        just infra build
        just infra push $version
    fi
    just infra create-droplet $version
    ip=$(just infra ip tool-repository-server-${version//./-})
    just infra point-domain "$TOOL_REPOSITORY_DOMAIN" "$ip"
    just infra await-https "$TOOL_REPOSITORY_DOMAIN" "$ip"
    just infra check
