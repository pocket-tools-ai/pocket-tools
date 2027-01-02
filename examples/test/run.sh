#!/usr/bin/env bash
# Plays every example, or those named, in both looks: `test/run.sh pong`.
# Needs CHROME_BIN and CHROMEDRIVER.
cd "$(dirname "$0")/.."
export PORT=${PORT:-4190}
export SHOTS=$(mktemp -d)
node play/server.mjs > /dev/null &
trap "kill $!" EXIT
sleep 1
running=()
for tool in "${@:-$(node -p "JSON.parse(require('fs').readFileSync('index.json')).examples.map(e => e.folder).join(' ')")}"; do
	for name in $tool; do
		node "test/$name.mjs" ios & running+=($!)
		node "test/$name.mjs" md dark & running+=($!)
		node test/at-bad-moments.mjs "$name" md & running+=($!)
	done
done
failed=0
node test/definitions.mjs || failed=1
node test/bringing-in.mjs "$@" || failed=1
for pid in "${running[@]}"; do wait "$pid" || failed=1; done
echo "screenshots: $SHOTS"
exit $failed
