import { f7 } from 'framework7-svelte';

import {
	type OpenRequest,
	type ToolToInstallCheck,
	commands,
	events,
} from './bindings';
import { showChangeRequest } from './change-request-to-show.svelte';
import { alertFailure, withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate } from './queries/client';
import { openEditorToFix } from './show-editor';
import { showTool } from './show-tool';

export function installFromLink(link: string) {
	return offerToInstall(() => commands.checkToolLink(link));
}

/** `file` is a URL the system handed over, or a path. */
export function installFromFile(file: string) {
	return offerToInstall(() => commands.checkToolFile(file));
}

/** Settles once the person answered, and what they agreed to is installed: the
 * same link opened again then shows the tool. */
async function offerToInstall(check: () => Promise<ToolToInstallCheck>) {
	const checked = await withPreloader(m.link_opening(), m.link_failed(), check);
	if (!checked) return;
	if (checked.kind === 'alreadyInstalled') {
		await showTool(checked.toolId, checked.route ?? undefined);
		return;
	}
	const { pendingId, name, icon, startsEmpty, route } = checked;
	const iconUrl = URL.createObjectURL(
		new Blob([new Uint8Array(icon)], { type: 'image/svg+xml' }),
	);
	let installing: Promise<void> | undefined;
	return new Promise<void>(answered => {
		f7.dialog
			.create({
				title: startsEmpty ? m.install_title() : m.join_title(),
				cssClass: 'install-dialog',
				content: `<div class="install-dialog-tool"><img src="${iconUrl}" alt="" /><strong>${escapeHtml(name)}</strong><p>${escapeHtml(startsEmpty ? m.install_explanation() : m.join_explanation())}</p></div>`,
				buttons: [
					{ text: m.cancel() },
					{
						text: startsEmpty ? m.install_accept() : m.join_accept(),
						strong: true,
						onClick: () => {
							installing = mutate(commands.install(pendingId))
								.then(toolId => showTool(toolId, route ?? undefined))
								.catch(failed);
						},
					},
				],
				// However it closes, what was fetched goes unless it is being installed.
				on: {
					closed: () => {
						URL.revokeObjectURL(iconUrl);
						if (!installing) commands.cancelInstall(pendingId);
						answered(installing);
					},
				},
			})
			.open();
	});
}

function failed(error: unknown) {
	void alertFailure(m.link_failed(), error);
}

async function handleOpenRequest(opened: OpenRequest) {
	switch (opened.kind) {
		case 'toolLink':
			return installFromLink(opened.link);
		case 'toolFile':
			return installFromFile(opened.file);
		case 'notification':
			return showTool(opened.toolId, opened.route ?? undefined);
		case 'changeRequestNotification':
			return showChangeRequest(opened.toolId, opened.changeRequest);
		case 'toolToFix':
			await openEditorToFix(opened.toolId, { text: opened.request });
	}
}

// One after another, or the page shown last would be a matter of chance.
let following = Promise.resolve();

function handlePendingOpenRequests() {
	following = following.then(async () => {
		for (const opened of await commands.takeOpenRequests()) {
			// Each is handed out once: one that fails must not take the rest.
			await handleOpenRequest(opened).catch(error =>
				console.error('Could not handle what opened the app', error),
			);
		}
	});
}

export async function handleOpenRequests() {
	await events.openRequestArrived.listen(handlePendingOpenRequests);
	handlePendingOpenRequests();
}
