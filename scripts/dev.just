set working-directory := '..'

import 'mailbox.just'

# start an app instance, a local mailbox server and a local tool repository (a second instance from mprocs)
[default]
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    # A free port keeps concurrent `just dev` runs in different folders apart.
    export MAILBOX_PORT=$(pnpm --silent exec get-port)
    export MAILBOX_URL="http://127.0.0.1:$MAILBOX_PORT"
    echo "MAILBOX_URL=$MAILBOX_URL"
    export TOOL_REPOSITORY_PORT=$(pnpm --silent exec get-port)
    export TOOL_REPOSITORY_IROH_PORT=$(pnpm --silent exec get-port)
    export TOOL_REPOSITORY_URL="http://127.0.0.1:$TOOL_REPOSITORY_PORT"
    echo "TOOL_REPOSITORY_URL=$TOOL_REPOSITORY_URL"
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

# the tool repository server alone, on TOOL_REPOSITORY_PORT (3001 if unset)
tool-repository:
    mkdir -p .dbs/dev
    cargo run -p tool-repository-server -- --data-dir .dbs/dev/tool-repository --addr 127.0.0.1:${TOOL_REPOSITORY_PORT:-3001} --iroh-port ${TOOL_REPOSITORY_IROH_PORT:-11204}

# remove every instance's data and the mailbox's
clean:
    rm -rf .dbs/dev
