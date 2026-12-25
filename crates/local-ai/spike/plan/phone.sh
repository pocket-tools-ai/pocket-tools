#!/usr/bin/env bash
# phone.sh <serial> <shell command run in the phone's folder>: one run on a
# phone, holding dash-chat's claim on it meanwhile.
ADB=/nix/store/qalfgcmwsd2mmj652qk6ysajv20h2yzg-android-tools-35.0.2/bin/adb
S=$1; shift; C=/tmp/dash-chat-e2e/claims/$S
until { [ ! -f $C ] || ! kill -0 "$(cat $C)" 2>/dev/null; }; do sleep 10; done
rm -f $C; (set -o noclobber; echo $$ > $C) 2>/dev/null || exit 1
trap "rm -f $C" EXIT
$ADB -s $S shell "cd /data/local/tmp/localai && $*"
