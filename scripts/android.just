set working-directory := '..'

# --host makes Tauri serve the dev URL on the LAN IP so the phone reaches Vite
# and its hot reload. The mailbox of `just dev` listens on this computer only:
# adb reverse lets the phone reach it at the same address.
#
# run the app on a connected phone, reloading as the code changes
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "${MAILBOX_PORT:-}" ]; then
        nix develop git+file:.#androidDev --command adb reverse "tcp:$MAILBOX_PORT" "tcp:$MAILBOX_PORT"
    fi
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
    nix develop git+file:.#androidDev --command adb uninstall cat.einesdebutxaca.app

# show the logs of the app running on a connected phone
logcat:
    nix develop git+file:.#androidDev --command bash -c 'adb logcat | grep -F "$(adb shell ps | grep cat.einesdebutxaca.app | tr -s " " " " | cut -d" " -f2)"'
