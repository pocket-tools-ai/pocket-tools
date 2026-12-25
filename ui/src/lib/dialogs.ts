import { f7 } from 'framework7-svelte';

import { canReport, offerToReport } from './error-reports';
import { messageOf } from './errors';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';

/** Tells the person why something failed, and lets them report it if it is
 * for us to fix. */
export async function alertFailure(failedTitle: string, error: unknown) {
	const reportable = await canReport(error).catch(() => false);
	const dialog = f7.dialog.create({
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
	});
	if (reportable)
		dialog.el.querySelector('button')!.dataset.testid = 'failure-report';
	dialog.open();
}

/** Runs `work`. If it fails, the person is told why under `failedTitle`,
 * and it gives `undefined`. */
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

interface OpenDialog {
	on(event: 'closed', handler: () => void): unknown;
	close(): unknown;
}

/** Calls `leave` once: when the dialog closes, which Android's back button
 * does with no answer, or when what this returns is called, which also takes
 * away one that still waits for another dialog to close. */
export function callOnceClosed(
	dialog: OpenDialog,
	leave: () => void,
): () => void {
	let hasLeft = false;
	const leaveOnce = () => {
		if (!hasLeft) leave();
		hasLeft = true;
	};
	dialog.on('closed', leaveOnce);
	return () => {
		// Once closed there is nothing left of it.
		if (hasLeft) return;
		dialog.close();
		leaveOnce();
	};
}

/** As `alertOnFailure`, saying `text` over everything while `work` runs: for
 * what takes long enough to be waited for. */
export async function withPreloader<T>(
	text: string,
	failedTitle: string,
	work: () => Promise<T>,
): Promise<T | undefined> {
	const preloader = f7.dialog.preloader(text);
	try {
		return await alertOnFailure(failedTitle, work);
	} finally {
		preloader.close();
	}
}

export function toast(text: string, closeTimeout = 2000) {
	f7.toast.show({ text, closeTimeout });
}
