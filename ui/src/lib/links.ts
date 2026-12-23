import { f7 } from 'framework7-svelte';

import { type Opened, commands, events } from './bindings';
import { withPreloader } from './dialogs';
import { messageOf } from './errors';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate } from './queries/client';
import { showTool } from './show-tool';

/** Gets the tool a link or a tool file points to, shows it, and installs it
 * if the person agrees; one installed before just opens. Either opens where
 * in the tool the link points. */
export async function installFrom(url: string) {
	const checked = await withPreloader(m.link_opening(), m.link_failed(), () =>
		commands.checkTool(url),
	);
	if (!checked) return;
	if (checked.kind === 'alreadyInstalled') {
		await showTool(checked.toolId, checked.route ?? undefined);
		return;
	}
	const { pendingId, isNobodys, icon, route } = checked;
	const name = checked.name || m.editor_new_tool_name();
	const iconUrl = URL.createObjectURL(
		new Blob([new Uint8Array(icon)], { type: 'image/svg+xml' }),
	);
	// Nobody's yet, it is this person's to name.
	const named = isNobodys
		? `<input type="text" class="dialog-input" maxlength="80" aria-label="${escapeHtml(m.install_name())}" value="${escapeHtml(name)}" />`
		: `<strong>${escapeHtml(name)}</strong>`;
	let installing = false;
	const dialog = f7.dialog.create({
		title: m.install_title(),
		cssClass: 'install-dialog',
		content: `<div class="install-dialog-tool"><img src="${iconUrl}" alt="" />${named}</div>`,
		buttons: [
			{ text: m.cancel() },
			{
				text: m.install_accept(),
				strong: true,
				onClick: () => {
					installing = true;
					const typed = dialog.$el.find('input').val();
					const called = isNobodys ? String(typed).trim() || name : null;
					mutate(commands.install(pendingId, called))
						.then(toolId => showTool(toolId, route ?? undefined))
						.catch(failed);
				},
			},
		],
		// Cancel, back, or anything else that closes it: what was
		// fetched for it goes, unless it is being installed.
		on: {
			closed: () => {
				URL.revokeObjectURL(iconUrl);
				if (!installing) commands.cancelInstall(pendingId);
			},
		},
	});
	dialog.open();
}

function failed(error: unknown) {
	const message = messageOf(error);
	f7.dialog.alert(escapeHtml(message), m.link_failed());
}

async function follow(opened: Opened) {
	if (opened.kind === 'tool') await installFrom(opened.url);
	else await showTool(opened.toolId, opened.route ?? undefined);
}

// One after another, so two takes don't interleave and leave the person
// on whichever came last by chance.
let following = Promise.resolve();

function followWhatWaits() {
	following = following.then(async () => {
		for (const opened of await commands.takeOpened()) {
			// Each is handed out once: one that fails must not take the rest.
			await follow(opened).catch(error =>
				console.error('Could not follow what opened the app', error),
			);
		}
	});
}

/** Follows what the system opens the app with: a tool's file or link, to
 * install or open, and a tool's notification that was tapped. What it
 * started with, and whatever comes while it runs. */
export async function followWhatOpensTheApp() {
	await events.appOpened.listen(followWhatWaits);
	followWhatWaits();
}
