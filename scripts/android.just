set working-directory := '..'

# --host makes Tauri serve the dev URL on the LAN IP so the phone reaches Vite
# and its hot reload. Supabase and the agent gateway of `just dev` listen on
# this computer only: adb reverse lets the phone reach them at the same address.
#
# run the app on a connected phone, reloading as the code changes
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    supabase="${SUPABASE_URL:-}"
    for port in "${supabase##*:}" "${AGENT_GATEWAY_PORT:-}"; do
        if [ -n "$port" ]; then
            nix develop git+file:.#androidDev --command adb reverse "tcp:$port" "tcp:$port"
        fi
    done
    nix develop git+file:.#androidDev --command pnpm tauri android dev --host

# create the android project in src-tauri/gen/android, once
init:
    nix develop git+file:.#androidDev --command pnpm tauri android init

# build and install a debug build for a connected arm64 phone
build-install:
    nix develop git+file:.#androidDev --command bash -c "pnpm tauri android build --debug --apk -t aarch64"
    nix develop git+file:.#androidDev --command bash -c "adb install src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk"

# uninstall the app from the connected phone
uninstall:
    nix develop git+file:.#androidDev --command adb uninstall ai.pockettools.pockettools

# show the logs of the app running on a connected phone
logcat:
    nix develop git+file:.#androidDev --command bash -c 'adb logcat | grep -F "$(adb shell ps | grep ai.pockettools.pockettools | tr -s " " " " | cut -d" " -f2)"'
