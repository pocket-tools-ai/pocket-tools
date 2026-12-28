import { invoke } from '@tauri-apps/api/core';
import { f7 } from 'framework7-svelte';

import { type CrashOutsideRust, commands } from './bindings';
import { toast } from './dialogs';
import { isCommandError, messageOf } from './errors';
import { m } from './paraglide/messages.js';

/** `queued`: it waits on the device for a connection. */
type SendOutcome = 'sent' | 'queued';

interface ReportedError {
	name: string;
	message: string;
	stack?: string;
}

/** Every other kind is the app's answer, not a fault of ours. */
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

/** Whoever closes the question with no answer is asked again the next time. */
export async function offerToReportLastCrash() {
	if (!(await commands.canSendErrorReports())) return;
	const panicked = await invoke<boolean>(
		'plugin:sentry-reporting|pending_crash_report',
	);
	const crash = await commands.lastCrashOutsideRust();
	if (!panicked && !crash) return;
	askToSend(m.crash_report_title(), m.crash_report_dont_send(), {
		send: async () => {
			const outcomes: SendOutcome[] = [];
			if (panicked)
				outcomes.push(
					await invoke('plugin:sentry-reporting|send_pending_crash_report'),
				);
			if (crash) outcomes.push(await sendCrashOutsideRust(crash));
			return outcomes.includes('queued') ? 'queued' : 'sent';
		},
		dontSend: async () => {
			await invoke('plugin:sentry-reporting|discard_pending_crash_report');
			await commands.forgetCrashOutsideRust();
		},
	});
}

async function sendCrashOutsideRust(crash: CrashOutsideRust) {
	const outcome = await invoke<SendOutcome>(
		'plugin:sentry-reporting|send_error_report',
		{ message: 'The app closed', error: crash },
	);
	await commands.forgetCrashOutsideRust();
	return outcome;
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
	f7.dialog
		.create({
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
		})
		.open();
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

/** What the person wrote from the help page, with the app's log: what
 * happened before is mostly what we need to understand it. */
export function sendFeedback(message: string): Promise<SendOutcome> {
	return invoke('plugin:sentry-reporting|send_feedback', {
		feedback: {
			reason: 'feedback',
			message,
			screenshots: [],
			includeLogs: true,
		},
	});
}
