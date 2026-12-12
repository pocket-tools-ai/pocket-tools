set working-directory := '..'

import 'mailbox.just'

# start an app instance, a local mailbox server and a local agent gateway (a second instance from mprocs)
[default]
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    # A free port keeps concurrent `just dev` runs in different folders apart.
    export MAILBOX_PORT=$(pnpm --silent exec get-port)
    export MAILBOX_URL="http://127.0.0.1:$MAILBOX_PORT"
    echo "MAILBOX_URL=$MAILBOX_URL"
    export AGENT_GATEWAY_PORT=$(pnpm --silent exec get-port)
    export AGENT_GATEWAY_URL="http://127.0.0.1:$AGENT_GATEWAY_PORT"
    echo "AGENT_GATEWAY_URL=$AGENT_GATEWAY_URL"
    pnpm exec mprocs

# start a tauri instance with its own Vite dev server on a free port, so several
# instances can run side by side without colliding. Vite refuses a second dev
# server for the same project even on another port, unless --bypass-lock.
tauri:
    #!/usr/bin/env bash
    set -euo pipefail
    export UI_PORT=$(pnpm --silent exec get-port)
    pnpm tauri dev --config "{\"build\":{\"devUrl\":\"http://localhost:$UI_PORT\",\"beforeDevCommand\":\"pnpm dev --bypass-lock\"}}"

# the mailbox server alone, on MAILBOX_PORT (3000 if unset)
mailbox:
    mkdir -p .dbs/dev
    nix run {{ mailbox-server }} -- --db-path .dbs/dev/mailbox.redb --addr 127.0.0.1:${MAILBOX_PORT:-3000}

# the agent gateway alone, on AGENT_GATEWAY_PORT (3002 if unset): the tool editor's models, with the keys in .env.local, charging nobody
agent-gateway:
    #!/usr/bin/env bash
    set -euo pipefail
    # just loads .env.local only when ENV=local, and without its keys the
    # tool editor has no voice and no coding model.
    if [ -f .env.local ]; then set -a; . ./.env.local; set +a; fi
    exec cargo run -p agent-gateway -- --free --addr 127.0.0.1:${AGENT_GATEWAY_PORT:-3002}

# remove every instance's data and the mailbox's
clean:
    rm -rf .dbs/dev
