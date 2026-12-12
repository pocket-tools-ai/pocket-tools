set dotenv-filename := x'.env.${ENV:-}'

import 'scripts/mailbox.just'

# start the app with its dev tools
mod dev 'scripts/dev.just'

# run and build the app on an android phone
mod android 'scripts/android.just'

# build, publish and run the mailbox server on a digital ocean droplet
mod infra 'scripts/infra.just'

# Show available recipes.
_default:
    @just --list --list-submodules

# format both UI and rust files
format:
    cargo fmt
    pnpm -r --if-present format

# typecheck the UI and lint and test the rust workspace
check:
    cargo clippy --workspace --all-targets
    cargo nextest run --workspace
    pnpm -r --if-present check

# run the end-to-end tests against an e2e build, under a virtual display
e2e *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    # Whoever shares this target folder must not build the app between this
    # build and the run that uses it.
    target="${CARGO_TARGET_DIR:-$PWD/target}"
    mkdir -p "$target"
    exec 9>"$target/e2e-build.lock"
    flock 9
    E2E_BUILD=1 pnpm tauri build --debug --no-bundle --features e2e-tests
    export MAILBOX_SERVER="$(nix build --no-link --print-out-paths {{ mailbox-server }})/bin/mailbox-server"
    cd e2e
    nix shell nixpkgs#xvfb-run nixpkgs#zip -c xvfb-run -a -s "-screen 0 420x820x24" pnpm test {{ ARGS }}

# screenshot every screen of an e2e build, to work on how the app looks; THEME
# is `ios` or `md` to see that platform's look
screenshots OUT="../target/screenshots" THEME="auto":
    #!/usr/bin/env bash
    set -euo pipefail
    # Whoever shares this target folder must not build the app between this
    # build and the run that uses it.
    target="${CARGO_TARGET_DIR:-$PWD/target}"
    mkdir -p "$target"
    exec 9>"$target/e2e-build.lock"
    flock 9
    UI_THEME={{ THEME }} E2E_BUILD=1 pnpm tauri build --debug --no-bundle --features e2e-tests
    export MAILBOX_SERVER="$(nix build --no-link --print-out-paths {{ mailbox-server }})/bin/mailbox-server"
    cd e2e
    nix shell nixpkgs#xvfb-run nixpkgs#zip -c xvfb-run -a -s "-screen 0 420x820x24" node screenshots.ts {{ OUT }}
