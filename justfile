# start the app with its dev tools
mod dev 'scripts/dev.just'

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
