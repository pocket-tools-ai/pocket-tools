set dotenv-filename := x'.env.${ENV:-}'

# start the app with its dev tools
mod dev 'scripts/dev.just'

# the relay: the local Supabase and deploying it
mod supabase 'supabase/supabase.just'

# create and deploy a server's Droplet (DigitalOcean)
mod droplet 'scripts/droplet.just'

# run and build the app on an android phone
mod android 'scripts/android.just'

# deploy the whole backend: Supabase as `just supabase deploy` does, then each server on its own Droplet, created if missing (e.g. ENV=production just deploy)
deploy: supabase::deploy
    #!/usr/bin/env bash
    set -euo pipefail
    for server in $(just droplet servers); do just droplet up "$server"; done

# Show available recipes.
_default:
    @just --list --list-submodules

# bundle the Framework7 the tool viewer's page uses (its core and the dialog) from the interface's, into crates/tool-viewer/page; again after upgrading Framework7
viewer-framework7:
    #!/usr/bin/env bash
    set -euo pipefail
    # The interface's own Framework7, so the viewer's dialog is the app's.
    export NODE_PATH="$PWD/ui/node_modules"
    from=crates/tool-viewer/framework7
    to=crates/tool-viewer/page
    nix run nixpkgs#esbuild -- "$from/framework7.js" --bundle --minify \
        --format=esm --legal-comments=none --outfile="$to/framework7.min.js"
    nix run nixpkgs#esbuild -- "$from/framework7.css" --bundle --minify \
        --legal-comments=none --outfile="$to/framework7.min.css"

# format both UI and rust files
format:
    cargo fmt
    pnpm -r --if-present format

# write ui/src/lib/bindings.ts from the app's commands, events and types; `just check` fails while it is stale
bindings:
    UPDATE_BINDINGS=1 cargo nextest run -p einesdebutxaca the_committed_bindings_are_the_generated_ones

# typecheck the UI and lint and test the rust workspace
check:
    cargo clippy --workspace --all-targets
    cargo nextest run --workspace
    pnpm -r --if-present check

# test the plugin that reads what the Play Store link carried, with Google's own library and a made-up Play Store: no phone takes part
test-install-referrer:
    #!/usr/bin/env bash
    set -euo pipefail
    # A copy: it builds into its own folder, and cargo's is everyone's.
    tauri=$(cargo metadata --format-version 1 --locked | node -e '
        const { packages } = JSON.parse(require("fs").readFileSync(0, "utf8"));
        const tauri = packages.find(({ name }) => name === "tauri");
        console.log(require("path").dirname(tauri.manifest_path));
    ')
    export TAURI_ANDROID_DIR="${CARGO_TARGET_DIR:-$PWD/target}/tauri-android"
    rm -rf "$TAURI_ANDROID_DIR"
    mkdir -p "$(dirname "$TAURI_ANDROID_DIR")"
    cp -r "$tauri/mobile/android" "$TAURI_ANDROID_DIR"
    chmod -R u+w "$TAURI_ANDROID_DIR"
    src-tauri/gen/android/gradlew -p crates/tauri-plugin-install-referrer/android :testDebugUnitTest

# run the end-to-end tests against an e2e build, under a virtual display, with a local Supabase of their own whose agent gateway reaches a scripted model (docs/agent-gateway.md#in-the-end-to-end-tests); `ENV=production just e2e` runs against the deployed servers instead those that can (docs/deploying.md#testing-what-is-deployed)
e2e *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    # Whoever shares this target folder must not build the app between this
    # build and the run that uses it.
    target="${CARGO_TARGET_DIR:-$PWD/target}"
    mkdir -p "$target"
    exec 9>"$target/e2e-build.lock"
    flock 9
    # Neither waits for the build. The tools are the flake's nixpkgs', which
    # the dev shell has most of already; Chrome is the browser of a phone
    # without the app.
    supabase_env=$(mktemp)
    if [ "${ENV:-}" = production ]; then
        : "${SUPABASE_URL:?is not in .env.production}" "${SUPABASE_KEY:?is not in .env.production}"
        true &
    else
        just supabase _e2e-env > "$supabase_env" 9>&- &
    fi
    supabase=$!
    tools=(xvfb-run zip postgresql chromium chromedriver dbus xdotool)
    tools=("${tools[@]/#/nixpkgs#}")
    nix shell --inputs-from . "${tools[@]}" -c true 9>&- &
    getting_tools=$!
    trap 'kill "$supabase" "$getting_tools" 2>/dev/null || true; rm -f "$supabase_env"' EXIT
    E2E_BUILD=1 pnpm tauri build --debug --no-bundle --features e2e-tests
    wait "$supabase"
    source "$supabase_env"
    if [ "${ENV:-}" != production ]; then
        # What a link opens in a browser without the app.
        cargo build -p tool-viewer
        # The relay's client against the functions in supabase/migrations, which
        # nothing else runs: its tests need a Supabase, so `just check` skips them.
        cargo nextest run -p supabase-relay --run-ignored ignored-only
        just supabase test-agent-gateway
    fi
    wait "$getting_tools"
    root=$PWD
    cd e2e
    nix shell --inputs-from "$root" "${tools[@]}" -c \
        bash -c 'CHROME_BIN=$(command -v chromium) CHROMEDRIVER=$(command -v chromedriver) xvfb-run -a -s "-screen 0 420x820x24" pnpm test "$@"' _ {{ ARGS }}

# screenshot every screen of an e2e build in each platform's look, to work on
# how the app looks
screenshots OUT="../target/screenshots":
    #!/usr/bin/env bash
    set -euo pipefail
    # Whoever shares this target folder must not build the app between this
    # build and the run that uses it.
    target="${CARGO_TARGET_DIR:-$PWD/target}"
    mkdir -p "$target"
    exec 9>"$target/e2e-build.lock"
    flock 9
    E2E_BUILD=1 pnpm tauri build --debug --no-bundle --features e2e-tests
    supabase_env=$(just supabase _e2e-env)
    eval "$supabase_env"
    cd e2e
    nix shell nixpkgs#xvfb-run nixpkgs#zip nixpkgs#dbus -c xvfb-run -a -s "-screen 0 420x820x24" node screenshots.ts {{ OUT }}
