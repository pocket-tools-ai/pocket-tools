set working-directory := '..'

# Dash Chat's mailbox server, at the revision our mailbox crates come from.
mailbox-server := "github:dash-chat/dash-chat/55e68971a5df88a335a971408e82e39ec43f7f04#mailbox-server"
# The network shared bundles travel on (src-tauri/src/sharing.rs).
bundles-network-id := "dc4319c19987f3db278ee98e93875802eff7ba7fa74ff12b01424cb793bdfe82"

# start an app instance and a local mailbox server (a second instance from mprocs)
[default]
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    # A free port keeps concurrent `just dev` runs in different folders apart.
    export MAILBOX_PORT=$(pnpm --silent exec get-port)
    export MAILBOX_URL="http://127.0.0.1:$MAILBOX_PORT"
    echo "MAILBOX_URL=$MAILBOX_URL"
    pnpm exec mprocs

# start a tauri instance with its own Vite dev server on a free port, so several
# instances can run side by side without colliding.
tauri:
    #!/usr/bin/env bash
    set -euo pipefail
    export UI_PORT=$(pnpm --silent exec get-port)
    pnpm tauri dev --config "{\"build\":{\"devUrl\":\"http://localhost:$UI_PORT\"}}"

# the mailbox server alone, on MAILBOX_PORT (3000 if unset)
mailbox:
    mkdir -p .dbs/dev
    nix run {{ mailbox-server }} -- --db-path .dbs/dev/mailbox.redb --addr 127.0.0.1:${MAILBOX_PORT:-3000} --network-id {{ bundles-network-id }}

# remove every instance's data and the mailbox's
clean:
    rm -rf .dbs/dev
