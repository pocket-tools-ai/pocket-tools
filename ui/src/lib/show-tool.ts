import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { alertOnFailure } from './dialogs';
import { m } from './paraglide/messages.js';
import { queryClient } from './queries/client';
import { toolQueries } from './queries/tools';
import { showEditor } from './show-editor';

/** A tool whose customization diverged opens in the editor first, to merge it. */
export async function showTool(toolId: string, route?: string) {
	const installed = await queryClient
		.query(toolQueries.installed())
		.catch(() => []);
	const tool = installed.find(({ id }) => id === toolId);
	if (tool?.customization === 'diverged') return showCustomizationMerge(toolId);
	return showToolAsItRuns(toolId, route);
}

/** Only a desktop gives a tool a window of its own. */
export async function showToolAsItRuns(toolId: string, route?: string) {
	if (await commands.showToolWindow(toolId, route ?? null)) return;
	const at = route ? `?route=${encodeURIComponent(route)}` : '';
	f7.views.main.router.navigate(`/tool/${toolId}/${at}`);
}

/** If the editor can't open, the author's version shows: it is what runs.
 * `replacingCurrentPage` is for a tool page already showing the tool. */
export async function showCustomizationMerge(
	toolId: string,
	{ replacingCurrentPage = false } = {},
) {
	const opened = await alertOnFailure(m.editor_open_failed(), () =>
		commands.openEditor(toolId),
	);
	if (opened?.mode === 'mergingCustomization')
		return showEditor(opened, undefined, { replacingCurrentPage });
	if (opened) await commands.discardEditing(opened.editorId).catch(() => {});
	// The page it would replace already shows the tool.
	if (!replacingCurrentPage) return showToolAsItRuns(toolId);
}
