import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { findBrokenTool } from './queries/tools';
import { openEditor } from './show-editor';

/** Only a desktop gives a tool a window of its own. A broken one opens in the
 * editor. */
export async function showTool(toolId: string, route?: string) {
	if (await findBrokenTool(toolId)) return openEditor(toolId);
	if (await commands.showToolWindow(toolId, route ?? null)) return;
	const at = route ? `?route=${encodeURIComponent(route)}` : '';
	f7.views.main.router.navigate(`/tool/${toolId}/${at}`);
}
