import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	answerInToolWindow,
	inToolFrame,
	leaveTool,
	openTool,
	toolAction,
	untilToolText,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('a tool that wants the microphone', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const listen = () =>
		inToolFrame(marta, () => marta.browser.$('#listen').click());

	const untilHeard = (expected: RegExp) =>
		untilToolText(
			marta,
			'#heard',
			text => expected.test(text),
			`it never said ${expected}`,
		);

	const LET = /^live/;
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
		await answerInToolWindow(marta, 'permission-allow-once');
		await untilHeard(LET);
		await leaveTool(marta);
		await openTool(marta);
		await listen();
		await answerInToolWindow(marta, 'permission-refuse');
		await untilHeard(REFUSED);
	});

	step('asks no more once refused, until the person changes it', async () => {
		await listen();
		await untilHeard(REFUSED);
		await leaveTool(marta);
		await toolAction(marta, 'manage');
		await marta.untilPage('tool-manage-page');
		const letIt = marta.browser.$(
			'[data-testid="tool-manage-microphone"] .toggle',
		);
		assert.equal(await letIt.$('input').isSelected(), false);
		await letIt.click();
		await marta.browser.waitUntil(() => letIt.$('input').isSelected());
		await marta.browser.$('.page-current .navbar .back').click();
		await marta.untilPage('launcher-page');
		await openTool(marta);
		await listen();
		await untilHeard(LET);
	});
});
