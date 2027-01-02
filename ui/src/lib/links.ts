import { f7 } from 'framework7-svelte';

import {
	type AuthorToShow,
	type OpenRequest,
	type ToolToInstallCheck,
	commands,
	events,
} from './bindings';
import { showChangeRequest } from './change-request-to-show.svelte';
import { alertOnFailure, whilePreloading } from './dialogs';
import { messageOf } from './errors';
import { escapeHtml } from './html';
import {
	openRequestsAreKnown,
	whileUnderWay,
} from './open-requests-under-way.svelte';
import { m } from './paraglide/messages.js';
import { getLocale } from './paraglide/runtime.js';
import { mutate } from './queries/client';
import { jpegUrl } from './queries/identity';
import { openEditorToFix } from './show-editor';
import { showTool } from './show-tool';
import { showAuthors } from './tool-actions';

const MOST_AVATARS = 3;

export function installFromLink(link: string) {
	return alertOnFailure(m.link_failed(), () => offerToolOfLink(link));
}

/** `file` is a URL the system handed over, or a path. */
export function installFromFile(file: string) {
	return alertOnFailure(m.link_failed(), () =>
		offerToInstall(() => commands.checkToolFile(file)),
	);
}

function offerToolOfLink(link: string) {
	return offerToInstall(() => commands.checkToolLink(link));
}

/** They were told that it would be waiting here, and have no link at hand. */
async function offerToolTheAppWasInstalledFor(link: string) {
	let isWanted = true;
	while (isWanted) {
		try {
			await offerToolOfLink(link);
			break;
		} catch (error) {
			isWanted = await askWhetherToTryAgain(error);
		}
	}
	await commands.forgetToolTheAppWasInstalledFor();
}

function askWhetherToTryAgain(error: unknown) {
	return new Promise<boolean>(answered => {
		let triesAgain = false;
		f7.dialog
			.create({
				title: m.link_failed(),
				text: escapeHtml(messageOf(error)),
				destroyOnClose: true,
				buttons: [
					{ text: m.plan_not_now() },
					{
						text: m.account_try_again(),
						strong: true,
						onClick: () => (triesAgain = true),
					},
				],
				on: { closed: () => answered(triesAgain) },
			})
			.open();
	});
}

/** Settles once the person answered, and what they agreed to is installed: the
 * same link opened again then shows the tool. Rejects if it could not be. */
async function offerToInstall(check: () => Promise<ToolToInstallCheck>) {
	const checked = await whilePreloading(m.link_opening(), check);
	if (checked.kind === 'alreadyInstalled') {
		await showTool(checked.toolId, checked.route ?? undefined);
		return;
	}
	if (checked.kind === 'linkLeadsNowhere') {
		f7.dialog.alert(m.link_leads_nowhere(), m.link_failed());
		return;
	}
	const { pendingId, name, icon, startsEmpty, authors, route } = checked;
	const iconUrl = URL.createObjectURL(
		new Blob([new Uint8Array(icon)], { type: 'image/svg+xml' }),
	);
	let installing: Promise<void> | undefined;
	return new Promise<void>(answered => {
		f7.dialog
			.create({
				title: startsEmpty ? m.install_title() : m.join_title(),
				cssClass: 'install-dialog',
				content: `<div class="install-dialog-tool"><img src="${iconUrl}" alt="" /><strong>${escapeHtml(name)}</strong>${authorsHtml(authors)}${startsEmpty ? `<p>${escapeHtml(m.install_explanation())}</p>` : ''}</div>`,
				buttons: [
					{ text: m.cancel() },
					{
						text: startsEmpty ? m.install_accept() : m.join_accept(),
						strong: true,
						onClick: () => {
							installing = mutate(commands.install(pendingId)).then(toolId =>
								showTool(toolId, route ?? undefined),
							);
							// Told once the dialog has closed, which may be later.
							installing.catch(() => {});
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

/** Who made what they are about to add, as far as it is known. */
function authorsHtml(authors: AuthorToShow[]) {
	if (authors.length === 0) return '';
	const avatars = authors
		.map(({ avatarJpeg }) => jpegUrl(avatarJpeg))
		.filter(url => !!url)
		.slice(0, MOST_AVATARS)
		.map(url => `<img src="${url}" alt="" />`);
	const names = new Intl.ListFormat(getLocale()).format(
		authors.map(({ name }) => name),
	);
	return `<div class="install-dialog-authors" data-testid="install-authors"><span class="avatars">${avatars.join('')}</span><span>${escapeHtml(m.install_made_by({ names }))}</span></div>`;
}

async function handleOpenRequest(opened: OpenRequest) {
	switch (opened.kind) {
		case 'toolLink':
			return void (await installFromLink(opened.link));
		case 'toolTheAppWasInstalledFor':
			return offerToolTheAppWasInstalledFor(opened.link);
		case 'toolFile':
			return void (await installFromFile(opened.file));
		case 'notification':
			return showTool(opened.toolId, opened.route ?? undefined);
		case 'authorRequestNotification':
			return showAuthors(opened.toolId);
		case 'changeRequestNotification':
			return showChangeRequest(opened.toolId, opened.changeRequest);
		case 'toolToFix':
			await openEditorToFix(opened.toolId, { text: opened.request });
	}
}

// One after another, or the page shown last would be a matter of chance.
let following = Promise.resolve();

function handlePendingOpenRequests() {
	following = following.then(() =>
		whileUnderWay(async () => {
			for (const opened of await commands.takeOpenRequests()) {
				// Each is handed out once: one that fails must not take the rest.
				await handleOpenRequest(opened).catch(error =>
					console.error('Could not handle what opened the app', error),
				);
			}
		}),
	);
}

export async function handleOpenRequests() {
	try {
		await events.openRequestArrived.listen(handlePendingOpenRequests);
	} catch (error) {
		openRequestsAreKnown();
		throw error;
	}
	handlePendingOpenRequests();
}
