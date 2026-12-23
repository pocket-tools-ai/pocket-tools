// Rules cannot tell whether a start is the first in its topic: app.js plays
// the first one and ignores the rest.
export function validate() {
	return true;
}
