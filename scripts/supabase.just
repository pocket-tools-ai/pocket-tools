# Starts the local Supabase, the relay for `just dev` and `just e2e`, unless
# it runs already (it keeps running, shared by every worktree), and prints
# the exports that reach it.
_supabase-env:
    #!/usr/bin/env bash
    set -euo pipefail
    supabase start >&2
    eval "$(supabase status -o env 2>/dev/null)"
    echo "export SUPABASE_URL=$API_URL SUPABASE_KEY=$PUBLISHABLE_KEY SUPABASE_SECRET_KEY=$SECRET_KEY SUPABASE_DB_URL=$DB_URL"
