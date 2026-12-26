import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	inToolFrame,
	leaveTool,
	openTool,
	inToolWindow,
	toolAction,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('a tool that wants the microphone', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const listen = () => inToolFrame(marta, () => marta.browser.$('#listen').click());

	async function untilHeard(expected: RegExp) {
		await inToolFrame(marta, () =>
			marta.browser.waitUntil(
				async () => expected.test(await marta.browser.$('#heard').getText()),
				{ timeout: 20_000, timeoutMsg: `it never said ${expected}` },
			),
		);
	}

	async function answer(button: string) {
		await inToolWindow(marta, async () => {
			await marta.$(button).waitForClickable();
			await marta.$(button).click();
			await marta.browser.$('.dialog.modal-in').waitForExist({ reverse: true });
		});
	}

	// A computer that runs the tests may have no microphone: being let is
	// getting as far as finding that out.
	const LET = /^(live|NotFoundError)/;
	const REFUSED = /^NotAllowedError/;

	step('gets none if it does not ask through the app', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('listening', devices.dir),
		);
		await inToolFrame(marta, () => marta.browser.$('#sneak').click());
		await untilHeard(REFUSED);
	});

	step('gets it this time, and is asked about again once closed', async () => {
		await listen();
		await answer('microphone-allow-once');
		await untilHeard(LET);
		await leaveTool(marta);
		await openTool(marta);
		await listen();
		await answer('microphone-refuse');
		await untilHeard(REFUSED);
	});

	step('asks no more once refused, until the person changes it', async () => {
		await listen();
		await untilHeard(REFUSED);
		await leaveTool(marta);
		await toolAction(marta, 'manage');
		await marta.page('tool-manage-page');
		const letIt = marta.browser.$(
			'[data-testid="tool-manage-microphone"] .toggle',
		);
		assert.equal(await letIt.$('input').isSelected(), false);
		await letIt.click();
		await marta.browser.waitUntil(() => letIt.$('input').isSelected());
		await marta.browser.$('.page-current .navbar .back').click();
		await marta.page('launcher-page');
		await openTool(marta);
		await listen();
		await untilHeard(LET);
	});
});
