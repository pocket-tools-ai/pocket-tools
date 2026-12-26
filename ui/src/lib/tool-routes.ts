// In storage because every window of the app shares it: a tool's own window
// writes it, and the launcher's reads it to share the tool.

const key = (toolId: string) => `tool-route:${toolId}`;

export function rememberRoute(toolId: string, route: string) {
	try {
		localStorage.setItem(key(toolId), route);
	} catch {
		// Where storage is refused, links open at the tool's start.
	}
}

export function lastRoute(toolId: string): string | null {
	try {
		return localStorage.getItem(key(toolId));
	} catch {
		return null;
	}
}
