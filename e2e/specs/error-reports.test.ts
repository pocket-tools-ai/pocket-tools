import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { simulateSentry } from '../setup/sentry.ts';

/** As the reporting plugin keeps a panic for the next start to offer. */
async function leaveCrashReport(device: string) {
	const held = path.join(device, 'error-reports', 'sentry-outbox', 'held');
	await mkdir(held, { recursive: true });
	const id = '0123456789abcdef0123456789abcdef';
	const event = JSON.stringify({ event_id: id, message: 'it panicked' });
	const envelope = [
		JSON.stringify({ event_id: id }),
		JSON.stringify({ type: 'event', length: event.length }),
		event,
		'',
	].join('\n');
	const at = String(Date.now()).padStart(13, '0');
	await writeFile(path.join(held, `${at}-${id}.envelope`), envelope);
}

describe('reporting what went wrong', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	const { received } = simulateSentry();
	let marta: App;

	const dialogGone = () =>
		marta.browser.$('.dialog.modal-in').waitForExist({ reverse: true });

	step('a failure the app tells of can be reported', async () => {
		marta = await devices.launch('marta');
		await marta.page('launcher-page');
		await marta.browser.execute(() => {
			void window.toolApiForTests.openToolFile(
				'file:///gone/La meva dieta.tool',
			);
		});
		await marta.$('failure-report').waitForDisplayed();
		await marta.$('failure-report').click();
		await marta.$('error-report-send').waitForDisplayed();
		assert.equal(received.length, 0, 'it was sent before they said so');
	});

	step('it is sent once they agree, without the name of the tool', async () => {
		await marta.$('error-report-send').click();
		await marta.browser.waitUntil(() => received.length === 1);
		assert.match(received[0], /CommandError/);
		assert.doesNotMatch(received[0], /La meva dieta/);
		await dialogGone();
	});

	step('a crash is offered the next time, and only sent if so', async () => {
		await marta.quit();
		await leaveCrashReport(path.join(devices.dir, 'marta'));
		marta = await devices.launch('marta');
		await marta.$('error-report-dont-send').waitForDisplayed();
		await marta.$('error-report-dont-send').click();
		await dialogGone();
		assert.equal(received.length, 1);
	});

	step('one they refused to send is not offered again', async () => {
		marta = await devices.launch('marta');
		await marta.page('launcher-page');
		await marta.browser.pause(2000);
		assert.ok(!(await marta.$('error-report-send').isExisting()));
	});

	step('a crash they agree to send is sent', async () => {
		await marta.quit();
		await leaveCrashReport(path.join(devices.dir, 'marta'));
		marta = await devices.launch('marta');
		await marta.$('error-report-send').waitForDisplayed();
		await marta.$('error-report-send').click();
		await marta.browser.waitUntil(() => received.length === 2);
		assert.match(received[1], /it panicked/);
	});
});
