set working-directory := '..'

# apply supabase-engine/supabase/migrations to the Supabase project linked with `supabase link`, then deploy the store-operations and store-blob functions (e.g. ENV=production just supabase deploy)
deploy: build-store-operations
    supabase --workdir supabase-engine db push
    supabase --workdir supabase-engine functions deploy store-operations
    supabase --workdir supabase-engine functions deploy store-blob

# deploy the agent-gateway function to the linked project: `just supabase deploy` first, for its tables, and its secrets set (docs/agent-gateway.md)
deploy-agent-gateway:
    supabase --workdir supabase-engine functions deploy agent-gateway

# test the agent-gateway function against the local Supabase, with Google, Apple, the stores and the models simulated
test-agent-gateway:
    #!/usr/bin/env bash
    set -euo pipefail
    supabase_env=$(just supabase _local-env)
    eval "$supabase_env"
    export SUPABASE_SERVICE_ROLE_KEY=$SUPABASE_SECRET_KEY SUPABASE_ANON_KEY=$SUPABASE_KEY
    # The root package.json is the app's, not these functions'.
    export DENO_NO_PACKAGE_JSON=1
    nix shell --inputs-from . nixpkgs#deno -c deno test --allow-net --allow-env supabase-engine/tests/agent-gateway

# build the relay's checks (supabase-engine/crates/relay-verifier) into the WebAssembly the store-operations and store-blob functions load
build-store-operations:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -p relay-verifier --target wasm32-unknown-unknown --profile relay-verifier >&2
    target="${CARGO_TARGET_DIR:-$PWD/target}"
    cp "$target/wasm32-unknown-unknown/relay-verifier/relay_verifier.wasm" supabase-engine/supabase/functions/_shared/verify.wasm

# Starts the local Supabase, the relay for `just dev` and `just e2e`, unless
# it runs already (it keeps running, shared by every worktree), brings its
# database up to supabase-engine/supabase/migrations, and prints the exports that reach it.
# SUPABASE_EXCLUDE names services to leave out, with commas between them.
_local-env: build-store-operations
    #!/usr/bin/env bash
    set -euo pipefail
    # The local functions server's settings: the agent gateway free for
    # everybody, with the model keys in .env.local. It reads them as it starts.
    settings=supabase-engine/supabase/functions/.env
    wanted=$(
        echo "FREE_FOR_EVERYBODY=true"
        echo "PLAN_WEEKLY_CREDITS=${PLAN_WEEKLY_CREDITS:-1000000}"
        if [ -f .env.local ]; then
            grep -E '^(ANTHROPIC_API_KEY|ELEVENLABS_API_KEY|ELEVENLABS_AGENT_ID)=' .env.local || true
        fi
    )
    # The functions server reads them, and which functions there are, only as
    # its container is made: a running stack is made again to take a change.
    if [ "$wanted" != "$(cat "$settings" 2>/dev/null)" ]; then
        printf '%s\n' "$wanted" > "$settings"
        supabase --workdir supabase-engine stop >&2 || true
    fi
    supabase --workdir supabase-engine start ${SUPABASE_EXCLUDE:+--exclude "$SUPABASE_EXCLUDE"} >&2
    # A stack started before the store-operations function existed runs no
    # edge runtime, and `supabase start` leaves a running stack as it is.
    if [ "$(docker container inspect -f '{{{{.State.Running}}' supabase_edge_runtime_einesdebutxaca 2>/dev/null)" != "true" ]; then
        supabase --workdir supabase-engine stop >&2
        supabase --workdir supabase-engine start ${SUPABASE_EXCLUDE:+--exclude "$SUPABASE_EXCLUDE"} >&2
    fi
    supabase --workdir supabase-engine migration up --local >&2
    eval "$(supabase --workdir supabase-engine status -o env 2>/dev/null)"
    echo "export SUPABASE_URL=$API_URL SUPABASE_KEY=$PUBLISHABLE_KEY SUPABASE_SECRET_KEY=$SECRET_KEY SUPABASE_DB_URL=$DB_URL"
