import { f7 } from 'framework7-svelte';

import { backend } from './backend';

/** In a window of its own on a desktop; as a page of this one on a phone,
 * at `route` inside the tool if given. */
export async function showTool(toolId: string, route?: string) {
	if (await backend.tools.showWindow(toolId)) return;
	const at = route ? `?route=${encodeURIComponent(route)}` : '';
	f7.views.main.router.navigate(`/tool/${toolId}/${at}`);
}
