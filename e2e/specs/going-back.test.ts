import assert from 'node:assert/strict';
import { after, before, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { type CodingModel, startCodingModel } from '../setup/coding-model.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	dialog,
	leaveTool,
	openToolMenu,
	toolAction,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

// The app listens to Android's back only on Android: the tests press it the
// way the app answers it there.
describe("Android's back, from wherever the person is", () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let model: CodingModel;
	let marta: App;

	before(async () => {
		model = await startCodingModel(() => "D'acord.");
		process.env.AGENT_GATEWAY_URL = model.url;
	});

	after(() => model?.stop());

	const pressBack = () =>
		marta.browser.execute(() => window.toolApiForTests.pressBack());

	const openModals = () =>
		marta.browser.execute(
			() => document.querySelectorAll('.modal-in:not(.toast)').length,
		);

	const untilNoModal = () =>
		marta.browser.waitUntil(async () => (await openModals()) === 0, {
			timeoutMsg: 'what was open over the page never closed',
		});

	step('a person has a tool', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('shopping-list', devices.dir),
		);
		await leaveTool(marta);
		await marta.page('launcher-page');
	});

	step("closes the tool's menu, and the launcher stays", async () => {
		await openToolMenu(marta);
		await marta.browser.$('.tool-menu.modal-in').waitForDisplayed();
		await pressBack();
		await untilNoModal();
		await marta.page('launcher-page');
	});

	step("leaves the tool's manage page for the launcher", async () => {
		await toolAction(marta, 'manage');
		await marta.page('tool-manage-page');
		await pressBack();
		await marta.page('launcher-page');
	});

	step(
		'closes a question asked on the manage page, which then stays',
		async () => {
			await toolAction(marta, 'manage');
			await marta.page('tool-manage-page');
			await marta.browser
				.$('[data-testid="tool-manage-delete"] .item-link')
				.click();
			await dialog(marta).waitForDisplayed();
			await pressBack();
			await untilNoModal();
			await marta.page('tool-manage-page');
			await pressBack();
			await marta.page('launcher-page');
			// Closing the question is not saying yes to it.
			assert.equal(
				(await marta.browser.$$('[data-testid="tool-tile"]')).length,
				1,
			);
		},
	);

	step('leaves the editor for the page it was opened from', async () => {
		await marta.browser.execute(() =>
			window.toolApiForTests.standInVoice({ said: 'Hola!' }),
		);
		await toolAction(marta, 'edit');
		await marta.page('tool-editor-page');
		await pressBack();
		await marta.page('launcher-page');
	});
});
