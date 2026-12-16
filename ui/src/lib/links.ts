import { getCurrent, onOpenUrl } from '@tauri-apps/plugin-deep-link';
import { f7 } from 'framework7-svelte';

import { backend } from './backend';
import { events } from './bindings';
import { withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { showTool } from './show-tool';

/** Gets the tool a link or a tool file points to, shows it, and installs it
 * if the person agrees; one installed before just opens. */
export async function installFrom(url: string) {
	const checked = await withPreloader(m.link_opening(), m.link_failed(), () =>
		backend.tools.check(url),
	);
	if (!checked) return;
	if (checked.kind === 'alreadyInstalled') {
		await showTool(checked.toolId);
		return;
	}
	const { pendingId, name, icon, iconType } = checked;
	const iconUrl = URL.createObjectURL(
		new Blob([new Uint8Array(icon)], { type: iconType }),
	);
	let installing = false;
	f7.dialog
		.create({
			title: m.install_title(),
			cssClass: 'install-dialog',
			content: `<div class="install-dialog-tool"><img src="${iconUrl}" alt="" /><strong>${escapeHtml(name)}</strong></div>`,
			buttons: [
				{ text: m.cancel() },
				{
					text: m.install_accept(),
					strong: true,
					onClick: () => {
						installing = true;
						backend.tools.install(pendingId).then(showTool).catch(failed);
					},
				},
			],
			// Cancel, back, or anything else that closes it: what was
			// fetched for it goes, unless it is being installed.
			on: {
				closed: () => {
					URL.revokeObjectURL(iconUrl);
					if (!installing) backend.tools.cancelInstall(pendingId);
				},
			},
		})
		.open();
}

function failed(error: unknown) {
	const message = error instanceof Error ? error.message : String(error);
	f7.dialog.alert(escapeHtml(message), m.link_failed());
}

/** Installs the tools shared as links or files: those the app started with,
 * and any that arrive while it runs. */
export async function installSharedTools() {
	const installOpenedFiles = async () =>
		(await backend.tools.takeOpenedFiles()).forEach(installFrom);
	await events.toolFilesOpened.listen(installOpenedFiles);
	await installOpenedFiles();
	(await getCurrent())?.forEach(installFrom);
	await onOpenUrl(links => links.forEach(installFrom));
}
