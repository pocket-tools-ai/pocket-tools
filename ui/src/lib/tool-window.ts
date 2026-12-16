// A tool's own window, on a desktop, is this app opened on that tool.
export const toolOfThisWindow =
	new URLSearchParams(location.search).get('tool') ?? undefined;
