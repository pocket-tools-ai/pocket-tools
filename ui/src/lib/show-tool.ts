import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { alertOnFailure } from './dialogs';
import { m } from './paraglide/messages.js';
import { mutate } from './queries/client';
import { showEditor } from './show-editor';

/** A tool whose customization diverged opens in the editor first, to merge it.
 * Another of the person's devices may only have left it behind, which is
 * brought along here first, and runs. */
export async function showTool(toolId: string, route?: string) {
	const customization = await mutate(
		commands.bringCustomizationAlong(toolId),
	).catch(error => {
		console.warn(`Could not bring the customization of ${toolId} along`, error);
		return null;
	});
	if (customization === 'diverged')
		return showCustomizationMerge(toolId, { route });
	return showToolAsItRuns(toolId, route);
}

/** Only a desktop gives a tool a window of its own. */
export async function showToolAsItRuns(toolId: string, route?: string) {
	if (await commands.showToolWindow(toolId, route ?? null)) return;
	const at = route ? `?route=${encodeURIComponent(route)}` : '';
	f7.views.main.router.navigate(`/tool/${toolId}/${at}`);
}

/** If the editor can't open, the author's version shows: it is what runs.
 * `replacing` is the page the editor takes the place of, so leaving it goes
 * Home: the tool page already showing the tool, or its manage page. */
export async function showCustomizationMerge(
	toolId: string,
	{
		route,
		replacing,
	}: { route?: string; replacing?: 'toolPage' | 'managePage' } = {},
) {
	const opened = await alertOnFailure(m.editor_open_failed(), () =>
		commands.openEditor(toolId),
	);
	if (opened?.mode === 'mergingCustomization')
		return showEditor(opened, undefined, {
			replacingCurrentPage: replacing !== undefined,
			routeAfterMerge: route,
		});
	if (opened) await commands.discardEditing(opened.editorId).catch(() => {});
	// The page it would replace already shows the tool.
	if (replacing !== 'toolPage') return showToolAsItRuns(toolId, route);
}
