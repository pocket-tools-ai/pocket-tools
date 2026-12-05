set working-directory := '..'

# start one app instance
[default]
dev:
    pnpm exec mprocs

# start a tauri instance with its own Vite dev server on a free port, so several
# instances can run side by side without colliding.
tauri:
    #!/usr/bin/env bash
    set -euo pipefail
    export UI_PORT=$(pnpm --silent exec get-port)
    pnpm tauri dev --config "{\"build\":{\"devUrl\":\"http://localhost:$UI_PORT\"}}"

# only the UI, in a browser, against the mock backend
ui:
    pnpm -F ui dev
