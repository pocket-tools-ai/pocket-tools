import { f7 } from 'framework7-svelte';

import {
	type ChangeRequestInfo,
	type RequestState,
	commands,
} from './bindings';
import { doneOrAlert, toast, withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate } from './queries/client';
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

/** In a line: what whoever asked says it does, or else the files it touches. */
export function whatItDoes(request: ChangeRequestInfo) {
	const facts = [];
	if (request.changesRules) facts.push(m.change_request_changes_rules());
	if (request.isBehindMain) facts.push(m.change_request_behind_main());
	if (request.summary) facts.push(request.summary);
	else if (request.changedFiles)
		facts.push(request.changedFiles.map(shownPath).join(', '));
	return facts.join(' · ');
}

type ShownRequestState = Exclude<RequestState, 'withdrawn'>;

/** Of one from `myChangeRequests`, which leaves out those withdrawn. */
export function myRequestStateLabel(request: ChangeRequestInfo) {
	const state = request.state as ShownRequestState;
	return {
		waiting: m.tool_my_request_waiting,
		accepted: m.tool_my_request_accepted,
		declined: m.tool_my_request_declined,
	}[state]();
}

/** Asked first: the author no longer sees it, and it can't be sent again. */
export function withdrawChangeRequest(
	tool: { id: string; name: string },
	request: ChangeRequestInfo,
) {
	f7.dialog.confirm(
		m.change_request_withdraw_confirm(),
		escapeHtml(tool.name),
		async () => {
			const withdrawn = await doneOrAlert(
				m.change_request_withdraw_failed(),
				() => mutate(commands.withdrawChangeRequest(tool.id, request.hash)),
			);
			if (withdrawn) toast(m.change_request_withdrawn());
		},
	);
}
