import { f7 } from 'framework7-svelte';

import { canReport, offerToReport } from './error-reports';
import { messageOf } from './errors';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';

export async function alertFailure(failedTitle: string, error: unknown) {
	const reportable = await canReport(error).catch(() => false);
	f7.dialog
		.create({
			title: failedTitle,
			text: escapeHtml(messageOf(error)),
			destroyOnClose: true,
			buttons: [
				...(reportable
					? [
							{
								text: m.error_report_send(),
								onClick: () => offerToReport(failedTitle, error),
							},
						]
					: []),
				{ text: m.ok(), strong: true },
			],
		})
		.open();
}

export async function alertOnFailure<T>(
	failedTitle: string,
	work: () => Promise<T>,
): Promise<T | undefined> {
	try {
		return await work();
	} catch (error) {
		void alertFailure(failedTitle, error);
		return undefined;
	}
}

export async function doneOrAlert(
	failedTitle: string,
	work: () => Promise<unknown>,
): Promise<boolean> {
	const done = await alertOnFailure(failedTitle, async () => {
		await work();
		return true;
	});
	return done ?? false;
}

interface OpenDialog {
	on(event: 'closed', handler: () => void): unknown;
	close(): unknown;
}

/** Leaves once. A dialog also closes with no answer, by Android's back button,
 * and `close()` takes away one still waiting for another to close. */
export function closedWith(
	dialog: OpenDialog,
	signal: AbortSignal,
	leave: () => void,
) {
	const close = () => {
		dialog.close();
		leaveOnce();
	};
	let hasLeft = false;
	const leaveOnce = () => {
		if (hasLeft) return;
		hasLeft = true;
		signal.removeEventListener('abort', close);
		leave();
	};
	dialog.on('closed', leaveOnce);
	signal.addEventListener('abort', close);
}

export async function whilePreloading<T>(
	text: string,
	work: () => Promise<T>,
): Promise<T> {
	const preloader = f7.dialog.preloader(text);
	try {
		return await work();
	} finally {
		preloader.close();
	}
}

export function withPreloader<T>(
	text: string,
	failedTitle: string,
	work: () => Promise<T>,
): Promise<T | undefined> {
	return whilePreloading(text, () => alertOnFailure(failedTitle, work));
}

export function toast(text: string, closeTimeout = 2000) {
	f7.toast.show({ text, closeTimeout });
}
