set working-directory := '..'

# start an app instance, the local Supabase, a local agent gateway and a local tool viewer (a second instance from mprocs)
[default]
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    supabase_env=$(just supabase _local-env)
    eval "$supabase_env"
    echo "SUPABASE_URL=$SUPABASE_URL"
    # A free port keeps concurrent `just dev` runs in different folders apart.
    export AGENT_GATEWAY_PORT=$(pnpm --silent exec get-port)
    export AGENT_GATEWAY_URL="http://127.0.0.1:$AGENT_GATEWAY_PORT"
    echo "AGENT_GATEWAY_URL=$AGENT_GATEWAY_URL"
    # The app's links point at this viewer too.
    export VIEWER_PORT=$(pnpm --silent exec get-port)
    export VIEWER_URL="http://127.0.0.1:$VIEWER_PORT"
    echo "VIEWER_URL=$VIEWER_URL"
    pnpm exec mprocs

# start a tauri instance with its own Vite dev server on a free port, so several
# instances can run side by side without colliding. Vite refuses a second dev
# server for the same project even on another port, unless --bypass-lock.
tauri:
    #!/usr/bin/env bash
    set -euo pipefail
    export UI_PORT=$(pnpm --silent exec get-port)
    # WebDriver on a free port too, to drive and inspect this instance.
    export TAURI_WEBDRIVER_PORT=$(pnpm --silent exec get-port)
    echo "TAURI_WEBDRIVER_PORT=$TAURI_WEBDRIVER_PORT"
    pnpm tauri dev --features webdriver --config "{\"build\":{\"devUrl\":\"http://localhost:$UI_PORT\",\"beforeDevCommand\":\"pnpm dev --bypass-lock\"}}"

# the agent gateway alone, on AGENT_GATEWAY_PORT (3002 if unset): the tool editor's models, with the keys in .env.local, charging nobody
agent-gateway:
    #!/usr/bin/env bash
    set -euo pipefail
    # just loads .env.local only when ENV=local, and without its keys the
    # tool editor has no voice and no coding model.
    if [ -f .env.local ]; then set -a; . ./.env.local; set +a; fi
    # Into a file too, for whoever follows it from outside the terminal.
    mkdir -p .dbs/dev
    exec > >(tee -a .dbs/dev/agent-gateway.log) 2>&1
    exec cargo run -p agent-gateway -- --free --addr 127.0.0.1:${AGENT_GATEWAY_PORT:-3002}

# the tool editor's voice agent, written to ElevenLabs with the key in .env.local: updated when ELEVENLABS_AGENT_ID names it, made otherwise
voice-agent:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f .env.local ]; then set -a; . ./.env.local; set +a; fi
    exec node scripts/voice-agent.mts

# the tool viewer alone, on VIEWER_PORT (3000 if unset), against the local Supabase; the app's links point at it under `just dev`
viewer:
    #!/usr/bin/env bash
    set -euo pipefail
    # From mprocs, `just dev` has already started Supabase.
    if [ -z "${SUPABASE_URL:-}" ]; then
        supabase_env=$(just supabase _local-env)
        eval "$supabase_env"
    fi
    port=${VIEWER_PORT:-3000}
    echo "VIEWER_URL=http://127.0.0.1:$port"
    exec cargo run -p tool-viewer -- --addr 127.0.0.1:$port \
        --public-url http://127.0.0.1:$port --data-dir .dbs/dev/viewer

# remove every dev instance's data and everything the local Supabase holds; the next `just dev` starts from nothing
clean:
    #!/usr/bin/env bash
    set -euo pipefail
    # Only what dev instances keep: the app's own folders are the installed
    # app's too.
    rm -rf .dbs/dev
    # A reset keeps the stored blobs' files; dropping the volumes does not.
    supabase --workdir supabase-engine stop --no-backup
