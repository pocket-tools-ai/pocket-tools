// A tool's own window, on a desktop, is this app opened on that tool.
export const toolOfThisWindow =
	new URLSearchParams(location.search).get('tool') ?? undefined;

/** Where inside the tool its window opened, if a link pointed there. */
export const routeOfThisWindow =
	new URLSearchParams(location.search).get('route') ?? undefined;
