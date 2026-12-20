// Where in each tool the person last was, as the tool said: sharing a tool
// shares a link that opens there. Kept in the app's storage, which every
// window of the app shares: on a desktop, a tool has a window of its own,
// and the launcher's shares it.

const key = (toolId: string) => `tool-route:${toolId}`;

/** The tool says where in it the person is now. */
export function rememberRoute(toolId: string, route: string) {
	try {
		localStorage.setItem(key(toolId), route);
	} catch {
		// Where storage is refused, links open at the tool's start.
	}
}

/** Where in the tool the person last was, if the tool said. */
export function lastRoute(toolId: string): string | null {
	try {
		return localStorage.getItem(key(toolId));
	} catch {
		return null;
	}
}
