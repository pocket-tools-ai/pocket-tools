import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { simulateBrowserOfTheSystem } from '../setup/browser-of-the-system.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	answerInToolWindow,
	goBack,
	inToolFrame,
	inToolWindow,
	leaveTool,
	openTool,
	tapInToolAsAPerson,
	toolAction,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('a tool with links to the web', () => {
	const opened = simulateBrowserOfTheSystem();
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const SONG = 'https://www.youtube.com/watch?v=abc';
	const LYRICS = 'https://lyrics.example.com/song';

	const tap = async (link: 'song' | 'lyrics') => {
		// One link a second opens at most, and a dialog may still be fading out.
		await marta.browser.pause(1000);
		await tapInToolAsAPerson(marta, 'Cançoner', `#${link}`);
	};

	const untilOpened = (expected: string[]) =>
		marta.browser.waitUntil(
			async () => JSON.stringify(opened()) === JSON.stringify(expected),
			{ timeoutMsg: `the system was never given ${expected.join(', ')}` },
		);

	step('opens none that the tool taps by itself', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('linking', devices.dir),
		);
		await inToolFrame(marta, () => marta.browser.$('#song').click());
		await marta.browser.pause(1000);
		await inToolWindow(marta, async () => {
			assert.equal(await marta.$('permission-reason').isExisting(), false);
		});
		assert.deepEqual(opened(), []);
	});

	step('asks about each until the person says always', async () => {
		await tap('song');
		await inToolWindow(marta, async () => {
			await marta.$('permission-reason').waitForDisplayed();
			assert.equal(
				await marta.$('permission-reason').getText(),
				'www.youtube.com',
			);
		});
		assert.deepEqual(opened(), []);
		await answerInToolWindow(marta, 'permission-allow-once');
		await untilOpened([SONG]);

		await tap('lyrics');
		await answerInToolWindow(marta, 'permission-allow');
		await untilOpened([SONG, LYRICS]);
		await tap('song');
		await untilOpened([SONG, LYRICS, SONG]);
	});

	step('the tool stays where it was', () =>
		inToolFrame(marta, async () => {
			assert.equal(await marta.browser.$('#song').isDisplayed(), true);
		}),
	);

	step('opens none once the person takes it back', async () => {
		await leaveTool(marta);
		await toolAction(marta, 'permissions');
		await marta.untilPage('tool-permissions-page');
		const letIt = marta.browser.$(
			'[data-testid="tool-permissions-outside-links"] .toggle',
		);
		assert.equal(await letIt.$('input').isSelected(), true);
		await letIt.click();
		await marta.browser.waitUntil(
			async () => !(await letIt.$('input').isSelected()),
		);
		await goBack(marta);
		await marta.untilPage('launcher-page');
		await openTool(marta);
		await tap('song');
		await inToolWindow(marta, () =>
			marta.browser.$('.toast.modal-in').waitForDisplayed(),
		);
		assert.deepEqual(opened(), [SONG, LYRICS, SONG]);
	});
});
