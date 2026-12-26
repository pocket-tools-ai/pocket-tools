import { f7 } from 'framework7-svelte';

import { type OpenedEditor, commands } from './bindings';
import { alertOnFailure } from './dialogs';
import { m } from './paraglide/messages.js';
import { mutate, queryClient } from './queries/client';
import { editorQueries } from './queries/editor';

/** What the editor asks the coding agent by itself as it opens. */
export interface FirstRequest {
	text: string;
	onAnswered?: () => void;
}

/** Once the draft is known: the editor shows it as it is from the start. */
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

/** As editing always does: the author's fix is the tool's next version,
 * anyone else's goes to the author. */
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
