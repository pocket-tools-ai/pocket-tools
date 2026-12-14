import { f7 } from 'framework7-svelte';

import { escapeHtml } from './html';

/** Says `text` over everything while `work` runs. If it fails, the person
 * is told why under `failedTitle`, and it gives `undefined`. */
export async function withPreloader<T>(
	text: string,
	failedTitle: string,
	work: () => Promise<T>,
): Promise<T | undefined> {
	const preloader = f7.dialog.preloader(text);
	try {
		return await work();
	} catch (error) {
		const message = error instanceof Error ? error.message : String(error);
		f7.dialog.alert(escapeHtml(message), failedTitle);
		return undefined;
	} finally {
		preloader.close();
	}
}

/** Runs `work` with nothing over the screen, for what is over at once. If
 * it fails, the person is told why under `failedTitle`, and it gives
 * `undefined`. */
export async function orTellWhy<T>(
	failedTitle: string,
	work: () => Promise<T>,
): Promise<T | undefined> {
	try {
		return await work();
	} catch (error) {
		const message = error instanceof Error ? error.message : String(error);
		f7.dialog.alert(escapeHtml(message), failedTitle);
		return undefined;
	}
}

export function toast(text: string, closeTimeout = 2000) {
	f7.toast.show({ text, closeTimeout });
}
