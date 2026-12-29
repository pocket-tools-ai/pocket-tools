set working-directory := '..'

# apply supabase/migrations to the Supabase project linked with `supabase link`, then deploy its functions; the agent gateway's secrets have to be set first (docs/agent-gateway.md#setting-it-up)
deploy: _agent-gateway-secrets-are-set build-store-operations
    supabase db push
    supabase functions deploy store-operations
    supabase functions deploy store-blob
    supabase functions deploy agent-gateway

_agent-gateway-secrets-are-set:
    #!/usr/bin/env bash
    set -euo pipefail
    secrets=$(supabase secrets list --output json)
    is_set() { grep -qE "\"name\": *\"$1\"" <<< "$secrets"; }
    missing=()
    for secret in PLAN_WEEKLY_CREDITS ANTHROPIC_API_KEY; do
        is_set "$secret" || missing+=("$secret")
    done
    is_set FREE_FOR_EVERYBODY || is_set SESSION_SECRET || missing+=("FREE_FOR_EVERYBODY or SESSION_SECRET")
    if [ ${#missing[@]} -gt 0 ]; then
        echo "Nothing was deployed: the agent gateway needs these secrets, set with \`supabase secrets set NAME=…\` (docs/agent-gateway.md#setting-it-up):" >&2
        printf '  %s\n' "${missing[@]}" >&2
        exit 1
    fi

# test the agent-gateway function against the tests' local Supabase, with Google, Apple, the stores and the models simulated
test-agent-gateway:
    #!/usr/bin/env bash
    set -euo pipefail
    supabase_env=$(just supabase _e2e-env)
    eval "$supabase_env"
    export SUPABASE_SERVICE_ROLE_KEY=$SUPABASE_SECRET_KEY SUPABASE_ANON_KEY=$SUPABASE_KEY
    # The root package.json is the app's, not these functions'.
    export DENO_NO_PACKAGE_JSON=1
    nix shell --inputs-from . nixpkgs#deno -c deno test --allow-net --allow-env supabase/tests/agent-gateway

# build the relay's checks (supabase/crates/relay-verifier) into the WebAssembly the store-operations and store-blob functions load
build-store-operations:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -p relay-verifier --target wasm32-unknown-unknown --profile relay-verifier >&2
    target="${CARGO_TARGET_DIR:-$PWD/target}"
    cp "$target/wasm32-unknown-unknown/relay-verifier/relay_verifier.wasm" supabase/functions/_shared/verify.wasm

# Starts the local Supabase that `just dev` uses, unless it runs already (it
# keeps running, shared by every worktree), and prints the exports that reach
# it. Its functions serve the agent gateway free for everybody, with the model
# keys in .env.local.
_local-env: build-store-operations
    #!/usr/bin/env bash
    set -euo pipefail
    settings=$(
        echo "FREE_FOR_EVERYBODY=true"
        echo "PLAN_WEEKLY_CREDITS=${PLAN_WEEKLY_CREDITS:-1000000}"
        if [ -f .env.local ]; then
            grep -E '^(ANTHROPIC_API_KEY|ELEVENLABS_API_KEY|ELEVENLABS_AGENT_ID)=' .env.local || true
        fi
    )
    just supabase _started . "$settings"

# Starts the tests' own local Supabase, unless it runs already, and prints the
# exports that reach it and the scripted model (supabase/tests/scripted-model).
# It is another project, with ports of its own, beside the one `just dev`
# uses: its functions need other settings, and making the functions server
# again to take them would make `just dev`'s again.
_e2e-env: build-store-operations
    #!/usr/bin/env bash
    set -euo pipefail
    # Outside any worktree: the containers keep serving the folder that made
    # them, and every worktree's tests share them.
    stack=${XDG_CACHE_HOME:-$HOME/.cache}/einesdebutxaca/e2e-supabase
    project=einesdebutxaca-e2e
    model=$project-scripted-model
    model_port=55330
    mkdir -p "$stack/supabase" "$stack/tests"
    # Another worktree's tests may be setting it up too.
    exec 8>"$stack/setting-up.lock"
    flock 8
    # Into the folders the containers mounted, never replacing them. The CLI's
    # own .temp would link the copy to the deployed project.
    rsync -a --delete --exclude /functions/.env --exclude /.temp --exclude /.branches \
        --exclude /crates --exclude /tests supabase/ "$stack/supabase/"
    sed -i -E -e "s/^project_id = .*/project_id = \"$project\"/" \
        -e 's/^((shadow_)?port = )54/\155/' -e 's/localhost:54/localhost:55/g' "$stack/supabase/config.toml"
    rsync -a --delete supabase/tests/ "$stack/tests/"
    settings=$(
        # Only a stack made again takes a change to it: this makes it so.
        echo "# config.toml $(sha256sum < "$stack/supabase/config.toml" | cut -c1-16)"
        echo "FREE_FOR_EVERYBODY=true"
        echo "PLAN_WEEKLY_CREDITS=1000000"
        echo "ANTHROPIC_API_KEY=scripted"
        echo "ANTHROPIC_API_URL=http://$model:9000"
        echo "ELEVENLABS_API_KEY=scripted"
        echo "ELEVENLABS_AGENT_ID=scripted"
        echo "ELEVENLABS_API_URL=http://$model:9000"
    )
    # Nobody looks into it.
    SUPABASE_EXCLUDE=studio,postgres-meta,mailpit,imgproxy,logflare,vector,supavisor \
        just supabase _started "$stack" "$settings"
    # The edge runtime's image runs it, and the functions reach it by name on
    # the stack's network: a rootless docker reaches no port of this computer's
    # loopback. Its label has `supabase stop` take it with the rest.
    image=$(docker container inspect -f '{{{{.Config.Image}}' "supabase_edge_runtime_$project")
    version=$( (echo "$image"; find "$stack/tests" -type f -print0 | sort -z | xargs -0 cat) | sha256sum | cut -c1-16)
    running=$(docker container inspect -f '{{{{.State.Running}} {{{{index .Config.Labels "scripted-model-version"}}' "$model" 2>/dev/null || true)
    if [ "$running" != "true $version" ]; then
        docker rm -f "$model" >/dev/null 2>&1 || true
        docker run -d --name "$model" --network "supabase_network_$project" \
            --label "com.supabase.cli.project=$project" --label "scripted-model-version=$version" \
            -p "127.0.0.1:$model_port:9000" -v "$stack/tests:$stack/tests:ro" \
            "$image" start --main-service "$stack/tests/scripted-model" -p 9000 >&2
    fi
    for _ in $(seq 100); do
        if curl -sf "http://127.0.0.1:$model_port/health" >/dev/null; then break; fi
        sleep 0.1
    done
    curl -sf "http://127.0.0.1:$model_port/health" >/dev/null
    # `supabase start` waits for the functions server, not for each function,
    # which boots at its first call: tests calling one all at once as it boots
    # can get a 502. Its answer to an empty call is a refusal, once it is up.
    eval "$(supabase --workdir "$stack" status -o env 2>/dev/null)"
    for folder in supabase/functions/[!_]*/; do
        function=$(basename "$folder")
        for _ in $(seq 60); do
            # Of the anon key, or the server refuses it without booting any.
            status=$(curl -s -m 10 -o /dev/null -w '%{http_code}' -X POST \
                -H "Authorization: Bearer ${ANON_KEY:-}" "$API_URL/functions/v1/$function" || true)
            if [[ "$status" == [234]* ]]; then break; fi
            sleep 0.5
        done
        if [[ "$status" != [234]* ]]; then
            echo "The function $function does not answer: $status" >&2
            exit 1
        fi
        echo "The function $function is up ($status)" >&2
    done
    echo "export SCRIPTED_MODEL_URL=http://127.0.0.1:$model_port"

# Starts the Supabase of WORKDIR, unless it runs already, with its functions
# server reading SETTINGS; brings its database up to its migrations, and prints
# the exports that reach it. SUPABASE_EXCLUDE names services to leave out, with
# commas between them.
_started $WORKDIR $SETTINGS:
    #!/usr/bin/env bash
    set -euo pipefail
    supabase=(supabase --workdir "$WORKDIR")
    start=("${supabase[@]}" start ${SUPABASE_EXCLUDE:+--exclude "$SUPABASE_EXCLUDE"})
    project=$(sed -n -E 's/^project_id = "(.*)"/\1/p' "$WORKDIR/supabase/config.toml")
    # The functions server reads them, and which functions there are, only as
    # its container is made: a running stack is made again to take a change.
    settings_file=$WORKDIR/supabase/functions/.env
    if [ "$SETTINGS" != "$(cat "$settings_file" 2>/dev/null)" ]; then
        printf '%s\n' "$SETTINGS" > "$settings_file"
        "${supabase[@]}" stop >&2 || true
    fi
    "${start[@]}" >&2
    # A stack started before the store-operations function existed runs no
    # edge runtime, and `supabase start` leaves a running stack as it is.
    if [ "$(docker container inspect -f '{{{{.State.Running}}' "supabase_edge_runtime_$project" 2>/dev/null)" != "true" ]; then
        "${supabase[@]}" stop >&2
        "${start[@]}" >&2
    fi
    "${supabase[@]}" migration up --local >&2
    eval "$("${supabase[@]}" status -o env 2>/dev/null)"
    echo "export SUPABASE_URL=$API_URL SUPABASE_KEY=$PUBLISHABLE_KEY SUPABASE_SECRET_KEY=$SECRET_KEY SUPABASE_DB_URL=$DB_URL"

