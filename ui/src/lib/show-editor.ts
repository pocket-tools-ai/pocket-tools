import { f7 } from 'framework7-svelte';

import { type OpenedEditor, commands } from './bindings';
import { alertOnFailure, withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate, queryClient } from './queries/client';
import { editorQueries } from './queries/editor';
import { findBrokenTool, toolQueries } from './queries/tools';

export interface FirstRequest {
	text: string;
	onAnswered?: () => void;
}

/** The draft is read first, so the editor shows it from the start. */
export async function showEditor(
	opened: OpenedEditor,
	firstRequest?: FirstRequest,
) {
	await queryClient.query(editorQueries.draft(opened.editorId)).catch(error => {
		console.error('Could not read the draft', error);
	});
	f7.views.main.router.navigate(`/editor/${opened.editorId}/`, {
		props: { opened, firstRequest },
	});
}

let isOpening = false;

/** A broken tool opens here too, on what is wrong with it. */
export async function openEditor(toolId: string) {
	// A broken tool takes a moment to open, and may be tapped again meanwhile.
	if (isOpening) return;
	isOpening = true;
	try {
		if ((await findBrokenTool(toolId))?.canBeRepaired === false) {
			f7.dialog.alert(m.tool_beyond_repair(), m.tool_beyond_repair_title());
			return;
		}
		const opened = await alertOnFailure(m.editor_open_failed(), () =>
			commands.openEditor(toolId),
		);
		if (opened) await showEditor(opened);
	} finally {
		isOpening = false;
	}
}

/** What someone proposes may be made from the other of the two. */
export async function hasToMergeFirst(toolId: string): Promise<boolean> {
	const tools = await queryClient.query(toolQueries.installed());
	const tool = tools.find(({ id }) => id === toolId);
	if (!tool?.hasVersionsToMerge) return false;
	f7.dialog.confirm(m.tool_merge_first(), escapeHtml(tool.name), () =>
		openMerge(toolId),
	);
	return true;
}

/** On both the versions that two of its authors published at once. False if it
 * could not be opened, once the person has been told. */
export async function openMerge(toolId: string): Promise<boolean> {
	const opened = await withPreloader(
		m.tool_merge_opening(),
		m.tool_merge_open_failed(),
		() => commands.openMerge(toolId),
	);
	if (opened) await showEditor(opened);
	return !!opened;
}

export async function openEditorToFix(
	toolId: string,
	request: FirstRequest,
	isStillWanted = () => true,
) {
	const opened = await alertOnFailure(m.editor_open_failed(), () =>
		commands.openEditor(toolId),
	);
	if (!opened) return;
	if (isStillWanted()) return showEditor(opened, request);
	await mutate(commands.discardEditing(opened.editorId));
}
