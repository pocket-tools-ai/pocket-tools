import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { simulateVoice } from '../setup/editor.ts';
import {
	installToolFile,
	leaveTool,
	openTool,
	openToolMenu,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('what the app explains the first time', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	step('with no tools, it says where to create one', async () => {
		// Launching the first time goes through the welcome.
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		await marta.browser.execute(() => window.appForTests.forgetFirstSteps());
		await marta.$('launcher-first-tool-hint').waitForDisplayed();
	});

	step('the editor says what it is before it begins to listen', async () => {
		await simulateVoice(marta, { said: 'Ja t’escolto.' });
		await marta.$('launcher-make').click();
		await marta.untilPage('tool-editor-page');
		const tour = marta.$('editor-tour');
		await tour.waitForDisplayed();
		assert.doesNotMatch(
			await marta.$('editor-conversation').getText(),
			/Ja t’escolto/,
		);
		// The greeting, and one for each of the four buttons.
		for (let stop = 1; stop <= 5; stop++) {
			await marta.browser.waitUntil(
				async () => (await tour.getText()).includes(`${stop}/5`),
				{ timeoutMsg: `the tour never came to its stop ${stop}` },
			);
			await marta.$('editor-tour-next').click();
		}
		await tour.waitForExist({ reverse: true });
		await marta.browser.waitUntil(
			async () =>
				(await marta.$('editor-conversation').getText()).includes(
					'Ja t’escolto',
				),
			{ timeoutMsg: 'the talk never began' },
		);
		await marta.$('editor-quit').click();
		await marta.untilPage('launcher-page');
		assert.equal(await marta.$('launcher-first-tool-hint').isExisting(), false);
	});

	step(
		'a tool someone sent opens by itself, and then says what it does',
		async () => {
			await installToolFile(marta, toolFile('shopping-list', devices.dir));
			await leaveTool(marta);
			await marta.$('tool-hint').waitForDisplayed();
			assert.equal(
				await marta.$('launcher-first-tool-hint').isExisting(),
				false,
			);
		},
	);

	step('the first tool says what it does, just once', async () => {
		await marta.browser.execute(() => window.appForTests.forgetFirstSteps());
		await marta.$('tool-hint').waitForDisplayed();
		await openTool(marta);
		await leaveTool(marta);
		await marta.$('tool-hint').waitForExist({ reverse: true });

		await marta.browser.execute(() => window.appForTests.forgetFirstSteps());
		await marta.$('tool-hint').waitForDisplayed();
		await openToolMenu(marta);
		await marta.$('tool-hint').waitForExist({ reverse: true });
		await marta.browser.execute(() => window.appForTests.pressBack());
		await marta.browser
			.$('.tool-menu.modal-in')
			.waitForExist({ reverse: true });
	});

	step('back closes what is explained, and not the app', async () => {
		await marta.browser.execute(() => window.appForTests.forgetFirstSteps());
		await marta.$('tool-hint').waitForDisplayed();
		await marta.browser.execute(() => window.appForTests.pressBack());
		await marta.$('tool-hint').waitForExist({ reverse: true });
		await marta.untilPage('launcher-page');
	});
});
