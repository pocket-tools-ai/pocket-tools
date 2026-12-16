import { f7 } from 'framework7-svelte';

import { messageOf } from './errors';
import { escapeHtml } from './html';

/** Runs `work`. If it fails, the person is told why under `failedTitle`,
 * and it gives `undefined`. */
export async function orTellWhy<T>(
	failedTitle: string,
	work: () => Promise<T>,
): Promise<T | undefined> {
	try {
		return await work();
	} catch (error) {
		const message = messageOf(error);
		f7.dialog.alert(escapeHtml(message), failedTitle);
		return undefined;
	}
}

/** As `orTellWhy`, saying `text` over everything while `work` runs: for
 * what takes long enough to be waited for. */
export async function withPreloader<T>(
	text: string,
	failedTitle: string,
	work: () => Promise<T>,
): Promise<T | undefined> {
	const preloader = f7.dialog.preloader(text);
	try {
		return await orTellWhy(failedTitle, work);
	} finally {
		preloader.close();
	}
}

export function toast(text: string, closeTimeout = 2000) {
	f7.toast.show({ text, closeTimeout });
}
