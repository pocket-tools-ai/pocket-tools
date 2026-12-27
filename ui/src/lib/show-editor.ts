import { f7 } from 'framework7-svelte';

import { type OpenedEditor, commands } from './bindings';
import { alertOnFailure } from './dialogs';
import { m } from './paraglide/messages.js';
import { mutate, queryClient } from './queries/client';
import { editorQueries } from './queries/editor';

export interface FirstRequest {
	text: string;
	onAnswered?: () => void;
}

/** The draft is read first, so the editor shows it from the start.
 * `replacingCurrentPage` leaves the page under it as the way back.
 * `routeAfterMerge` is where the tool opens once a merge is saved. */
export async function showEditor(
	opened: OpenedEditor,
	firstRequest?: FirstRequest,
	{
		replacingCurrentPage = false,
		routeAfterMerge,
	}: { replacingCurrentPage?: boolean; routeAfterMerge?: string } = {},
) {
	await queryClient.query(editorQueries.draft(opened.editorId)).catch(error => {
		console.error('Could not read the draft', error);
	});
	f7.views.main.router.navigate(`/editor/${opened.editorId}/`, {
		props: { opened, firstRequest, routeAfterMerge },
		reloadCurrent: replacingCurrentPage,
	});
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
