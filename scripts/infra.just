set working-directory := '..'

# build, publish and run the tools server
mod tools-server 'infra/tools-server.just'

# build, publish and run the mailbox server
mod mailbox-server 'infra/mailbox-server.just'

# a short ttl, so that clients follow the domain to a replacement droplet within a minute
a_record_ttl_seconds := '60'

# The mailbox first: the tools server hands it the tools that pass.
#
# build, publish and start the mailbox and tools servers for the current app version, point their domains at them and wait until both serve https (e.g. ENV=production just infra deploy-all)
deploy-all:
    just infra mailbox-server deploy
    just infra tools-server deploy

# check that the environment's mailbox and tools servers answer their health routes (e.g. ENV=production just infra check)
check:
    just infra mailbox-server check
    just infra tools-server check

_require-no-droplet name:
    #!/usr/bin/env bash
    set -euo pipefail
    if doctl compute droplet list --format Name --no-header | grep -qx "{{name}}"; then
        echo "droplet {{name}} already exists" >&2
        exit 1
    fi

# print the public ip of a droplet (e.g. just infra ip tools-server-0-1-0)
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
