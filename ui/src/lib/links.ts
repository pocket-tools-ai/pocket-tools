import { getCurrent, onOpenUrl } from '@tauri-apps/plugin-deep-link';
import { f7 } from 'framework7-svelte';

import { backend } from './backend';
import { m } from './paraglide/messages.js';

/** Installs the tool the link points to, once the app has checked it, and
 * opens it. */
export async function installFromLink(link: string) {
	const opening = f7.dialog.preloader(m.link_opening());
	try {
		const tool = await backend.openLink(link);
		f7.views.main.router.navigate(`/tool/${tool.id}/`);
	} catch (error) {
		f7.dialog.alert(
			error instanceof Error ? error.message : String(error),
			m.link_failed(),
		);
	} finally {
		opening.close();
	}
}

/** Opens the tools shared links point to: the one the app started with, and
 * any that arrive while it runs. */
export async function followSharedLinks() {
	(await getCurrent())?.forEach(installFromLink);
	await onOpenUrl(links => links.forEach(installFromLink));
}
