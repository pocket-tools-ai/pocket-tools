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

/** Without a title, whoever asked could not say what it does: the files say
 * something, once they have arrived. */
export function titleOrChangedFiles(request: ChangeRequestInfo) {
	if (request.title) return request.title;
	return request.changedFiles?.map(shownPath).join(', ') ?? '';
}

export function requestFlags(request: ChangeRequestInfo) {
	const flags = [];
	if (request.changesRules) flags.push(m.change_request_changes_rules());
	if (request.isBehindMain) flags.push(m.change_request_behind_main());
	return flags;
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

/** Asked first: the author no longer sees it, and it can't be sent again.
 * Gives whether it was withdrawn. */
export function withdrawChangeRequest(
	tool: { id: string; name: string },
	request: ChangeRequestInfo,
): Promise<boolean> {
	return new Promise(resolve =>
		f7.dialog.confirm(
			m.change_request_withdraw_confirm(),
			escapeHtml(tool.name),
			async () => {
				const withdrawn = await doneOrAlert(
					m.change_request_withdraw_failed(),
					() => mutate(commands.withdrawChangeRequest(tool.id, request.hash)),
				);
				if (withdrawn) toast(m.change_request_withdrawn());
				resolve(Boolean(withdrawn));
			},
			() => resolve(false),
		),
	);
}

/** A word or two for the tag beside one the person sent. */
export function myRequestStateTag(request: ChangeRequestInfo) {
	const state = request.state as ShownRequestState;
	return {
		waiting: m.change_request_tag_waiting,
		accepted: m.change_request_tag_accepted,
		declined: m.change_request_tag_declined,
	}[state]();
}

/** One already answered, out of the person's list on all their devices. */
export async function dismissChangeRequest(
	tool: { id: string },
	request: ChangeRequestInfo,
) {
	await mutate(commands.dismissChangeRequest(tool.id, request.hash));
}

/** On all the person's devices, so none of them tells of these again. */
export async function markAnswersSeen(byTool: Map<string, string[]>) {
	await Promise.all(
		[...byTool].map(([toolId, hashes]) =>
			mutate(commands.markChangeRequestAnswersSeen(toolId, hashes)),
		),
	);
}
