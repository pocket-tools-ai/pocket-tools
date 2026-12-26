import { type ChangeRequestInfo, commands } from './bindings';
import { withPreloader } from './dialogs';
import { m } from './paraglide/messages.js';
import { showEditor } from './show-editor';
import { shownPath } from './tool-files';

/** Opens the request in the tool editor, on the newest version. */
export async function tryOutChangeRequest(
	toolId: string,
	request: ChangeRequestInfo,
) {
	const opened = await withPreloader(
		m.change_request_opening(),
		m.change_request_open_failed(),
		() => commands.openChangeRequest(toolId, request.hash),
	);
	if (opened) showEditor(opened);
}

export function whenSent(request: ChangeRequestInfo) {
	// Operations are timed in microseconds.
	return new Date(request.timestamp / 1000).toLocaleString(undefined, {
		dateStyle: 'medium',
		timeStyle: 'short',
	});
}

/** What it touches, in a line. */
export function whatItChanges(request: ChangeRequestInfo) {
	const facts = [];
	if (request.changesRules) facts.push(m.change_request_changes_rules());
	if (request.isBehindMain) facts.push(m.change_request_behind_main());
	if (request.changedFiles)
		facts.push(request.changedFiles.map(shownPath).join(', '));
	return facts.join(' · ');
}
