import { f7 } from 'framework7-svelte';

import { backend } from './backend';

/** In a window of its own on a desktop; as a page of this one on a phone. */
export async function showTool(toolId: string) {
	if (await backend.tools.showWindow(toolId)) return;
	f7.views.main.router.navigate(`/tool/${toolId}/`);
}
