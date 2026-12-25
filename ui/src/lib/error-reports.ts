import { invoke } from '@tauri-apps/api/core';
import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { toast } from './dialogs';
import { isCommandError, messageOf } from './errors';
import { m } from './paraglide/messages.js';

// The app's side of `tauri-plugin-sentry-reporting`: nothing leaves the
// device until the person presses Send, and the app says it is sent only once
// Sentry has it.

/** Whether Sentry has the report, or it waits on the device for a
 * connection. */
type SendOutcome = 'sent' | 'queued';

/** The parts of an error Sentry names and groups it by. */
interface ReportedError {
	name: string;
	message: string;
	stack?: string;
}

/** Whether we could do something about it: not when the app refused what it
 * was asked, which is its answer. */
export function isWorthReporting(error: unknown): boolean {
	return !isCommandError(error) || error.kind === 'failed';
}

export function reportedError(error: unknown): ReportedError {
	if (error instanceof Error) {
		const { name, message, stack } = error;
		return { name, message, stack };
	}
	const name = isCommandError(error) ? 'CommandError' : 'Error';
	return { name, message: messageOf(error) };
}

/** The person was told of `error` under `failedTitle`: they can report it
 * from there, in a build whose reports go somewhere. */
export async function canReport(error: unknown): Promise<boolean> {
	return isWorthReporting(error) && (await commands.canSendErrorReports());
}

export function offerToReport(failedTitle: string, error: unknown) {
	askToSend(m.error_report_title(), m.cancel(), {
		send: () =>
			invoke('plugin:sentry-reporting|send_error_report', {
				message: failedTitle,
				error: reportedError(error),
			}),
	});
}

/** If the app broke the last time it ran, the person says whether to send
 * what is known of it. One who closes the question with no answer is asked
 * again the next time. */
export async function offerToReportLastCrash() {
	if (!(await commands.canSendErrorReports())) return;
	if (!(await invoke('plugin:sentry-reporting|pending_crash_report'))) return;
	askToSend(m.crash_report_title(), m.crash_report_dont_send(), {
		send: () => invoke('plugin:sentry-reporting|send_pending_crash_report'),
		dontSend: () =>
			invoke('plugin:sentry-reporting|discard_pending_crash_report'),
	});
}

interface Answers {
	send: () => Promise<SendOutcome>;
	dontSend?: () => Promise<void>;
}

function askToSend(
	title: string,
	dontSendText: string,
	{ send, dontSend }: Answers,
) {
	const dialog = f7.dialog.create({
		title,
		text: m.error_report_explanation(),
		destroyOnClose: true,
		buttons: [
			{
				text: dontSendText,
				onClick: () => {
					dontSend?.().catch(error =>
						console.error('Could not discard the report', error),
					);
				},
			},
			{
				text: m.editor_send(),
				strong: true,
				onClick: () => void sendAndTell(send),
			},
		],
	});
	const [refuse, agree] = dialog.el.querySelectorAll('button');
	refuse.dataset.testid = 'error-report-dont-send';
	agree.dataset.testid = 'error-report-send';
	dialog.open();
}

async function sendAndTell(send: () => Promise<SendOutcome>) {
	try {
		const outcome = await send();
		toast(outcome === 'sent' ? m.error_report_sent() : m.error_report_queued());
	} catch (error) {
		console.error('Could not send the report', error);
		toast(m.error_report_failed());
	}
}
