import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	agreeToInstall,
	dialog,
	leaveTool,
	openTool,
	sharedLink,
	toolAction,
	untilToolShown,
} from '../setup/gestures.ts';
import { addItem, topicRef, untilTexts } from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('a tool, from its link to everyone using it', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let joan: App;

	/** As a person opens a tool file while the app runs. */
	async function openToolFile(app: App, file: string) {
		await app.browser.execute(
			opened => void window.toolApiForTests.openToolFile(opened),
			file,
		);
	}

	step('a new person gets an empty launcher', async () => {
		marta = await devices.launch('marta');
		await marta.page('launcher-empty');
	});

	step('adds a tool from its file', async () => {
		await openToolFile(marta, toolFile('shopping-list', devices.dir));
		await agreeToInstall(marta);
		await untilToolShown(marta, 30_000);
		await leaveTool(marta);
		await marta.page('launcher-page');
		assert.equal((await marta.$('tool-tile').getText()).trim(), 'Compra');
	});

	step('keeps what is added in the tool', async () => {
		await openTool(marta);
		await addItem(marta, await topicRef(marta, 'items'), 'pomes');
		await untilTexts(marta, await topicRef(marta, 'items'), ['pomes'], 10_000);
		await leaveTool(marta);
		await marta.page('launcher-page');
	});

	step('someone else opening the same link sees what is in it', async () => {
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		await untilTexts(joan, await topicRef(joan, 'items'), ['pomes']);
	});

	step('what one adds reaches the other', async () => {
		await openTool(marta);
		await addItem(joan, await topicRef(joan, 'items'), 'pa');
		await untilTexts(marta, await topicRef(marta, 'items'), ['pa', 'pomes']);
	});

	step('everything is still there after reopening the app', async () => {
		marta = await devices.launch('marta');
		await marta.page('launcher-page');
		assert.equal((await marta.$('tool-tile').getText()).trim(), 'Compra');
		await openTool(marta);
		await untilTexts(
			marta,
			await topicRef(marta, 'items'),
			['pa', 'pomes'],
			10_000,
		);
		await leaveTool(marta);
		await marta.page('launcher-page');
	});

	step(
		'a file of something that is not a working tool is refused',
		async () => {
			await openToolFile(marta, toolFile('broken-list', devices.dir));
			// The "getting the tool" dialog is still fading out when the refusal opens.
			await marta.browser.waitUntil(
				() =>
					marta.browser.execute(() =>
						[
							...document.querySelectorAll('.dialog.modal-in .dialog-text'),
						].some(text => text.textContent?.includes('not a tool that works')),
					),
				{ timeout: 15_000, timeoutMsg: 'the link was never refused' },
			);
			await marta.browser
				.$('.dialog.modal-in:not(.modal-out) .dialog-button')
				.click();
			assert.equal(
				(await marta.browser.$$('[data-testid="tool-tile"]')).length,
				1,
			);
		},
	);

	step('a deleted tool stays deleted', async () => {
		await toolAction(marta, 'delete');
		await dialog(marta).$$('.dialog-button')[1].click();
		await marta.page('launcher-empty');
		marta = await devices.launch('marta');
		await marta.page('launcher-empty');
	});

	step('a tool file opened with the app is installed', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('shopping-list', devices.dir),
		);
		await leaveTool(marta);
		await marta.page('launcher-page');
		assert.equal((await marta.$('tool-tile').getText()).trim(), 'Compra');
	});
});
