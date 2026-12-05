set working-directory := '..'

# Dash Chat's mailbox server, at the revision our mailbox crates come from.
mailbox-server := "github:dash-chat/dash-chat/55e68971a5df88a335a971408e82e39ec43f7f04#mailbox-server"
# The network shared bundles travel on (src-tauri/src/sharing.rs).
bundles-network-id := "bb59802d31b3aaec13add17a681c165f6d9d28293a9f71a186010dc1acb07d4c"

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

# run the end-to-end tests against an e2e build, under a virtual display
e2e *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    E2E_BUILD=1 pnpm tauri build --debug --no-bundle --features e2e-tests
    export MAILBOX_SERVER="$(nix build --no-link --print-out-paths {{ mailbox-server }})/bin/mailbox-server"
    cd e2e
    nix shell nixpkgs#xvfb-run nixpkgs#zip -c xvfb-run -a -s "-screen 0 420x820x24" pnpm test {{ ARGS }}
