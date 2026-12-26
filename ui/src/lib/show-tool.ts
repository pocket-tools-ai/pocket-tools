import { f7 } from 'framework7-svelte';

import { commands } from './bindings';

/** Only a desktop gives a tool a window of its own. */
export async function showTool(toolId: string, route?: string) {
	if (await commands.showToolWindow(toolId, route ?? null)) return;
	const at = route ? `?route=${encodeURIComponent(route)}` : '';
	f7.views.main.router.navigate(`/tool/${toolId}/${at}`);
}
