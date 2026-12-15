// The game itself lives in topic('game', key), which this rule cannot see:
// the schema checks the key's shape, and the lobby shows only keys whose
// game has started.
export function validate() {
	return true;
}
