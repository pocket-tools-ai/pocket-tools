import { f7 } from 'framework7-svelte';

/** How the editor begins: `fresh` for a tool made from nothing, `suggest`
 * for a tool someone else made, whose edit goes to its author, `request` for
 * a change request its author tries. */
export interface EditorOpening {
	fresh?: boolean;
	suggest?: boolean;
	request?: boolean;
}

export function showEditor(
	editorId: string,
	name: string,
	opening: EditorOpening = {},
) {
	// Framework7 reads a query's spaces back from %20, not from the + that
	// URLSearchParams writes.
	const flags = Object.entries(opening)
		.filter(([, on]) => on)
		.map(([flag]) => `&${flag}=1`)
		.join('');
	const query = `name=${encodeURIComponent(name)}${flags}`;
	f7.views.main.router.navigate(`/editor/${editorId}/?${query}`);
}
