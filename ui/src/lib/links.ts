import { listen } from '@tauri-apps/api/event';
import { getCurrent, onOpenUrl } from '@tauri-apps/plugin-deep-link';
import { f7 } from 'framework7-svelte';

import { type InstalledTool, type Prepared, backend } from './backend';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';

/** Gets the tool a link or a tool file points to, shows it, and installs it
 * if the person agrees; one installed before just opens. */
export async function installFrom(url: string) {
	const checking = f7.dialog.preloader(m.link_opening());
	let prepared: Prepared;
	try {
		prepared = await backend.prepareInstall(url);
	} catch (error) {
		failed(error);
		return;
	} finally {
		checking.close();
	}
	if (prepared.kind === 'alreadyInstalled') {
		openTool(prepared.tool);
		return;
	}
	const { pendingId, name, icon, iconType } = prepared;
	const iconUrl = URL.createObjectURL(
		new Blob([new Uint8Array(icon)], { type: iconType }),
	);
	f7.dialog
		.create({
			title: m.install_title(),
			cssClass: 'install-dialog',
			content: `<div class="install-dialog-tool"><img src="${iconUrl}" alt="" /><strong>${escapeHtml(name)}</strong></div>`,
			buttons: [
				{ text: m.cancel(), onClick: () => backend.cancelInstall(pendingId) },
				{
					text: m.install_accept(),
					strong: true,
					onClick: () => backend.install(pendingId).then(openTool, failed),
				},
			],
			on: { closed: () => URL.revokeObjectURL(iconUrl) },
		})
		.open();
}

function openTool(tool: InstalledTool) {
	f7.views.main.router.navigate(`/tool/${tool.id}/`);
}

function failed(error: unknown) {
	const message = error instanceof Error ? error.message : String(error);
	f7.dialog.alert(escapeHtml(message), m.link_failed());
}

/** Installs the tools shared as links or files: those the app started with,
 * and any that arrive while it runs. */
export async function installSharedTools() {
	const installOpenedFiles = async () =>
		(await backend.takeOpenedFiles()).forEach(installFrom);
	await listen('tool-files-opened', installOpenedFiles);
	await installOpenedFiles();
	(await getCurrent())?.forEach(installFrom);
	await onOpenUrl(links => links.forEach(installFrom));
}
