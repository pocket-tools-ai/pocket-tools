import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import {
	needsScriptedModel,
	simulateCodingModel,
} from '../setup/coding-model.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { simulateVoice } from '../setup/editor.ts';
import {
	dialog,
	leaveTool,
	openToolMenu,
	toolAction,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

// Pressed through the app, which listens to Android's back only on Android.
describe("Android's back, from wherever the person is", () => {
	const devices = temporaryDevices(needsScriptedModel);
	const { step } = devices;
	let marta: App;

	simulateCodingModel(() => "D'acord.");

	const pressBack = () =>
		marta.browser.execute(() => window.appForTests.pressBack());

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
		await marta.untilPage('launcher-page');
	});

	step("closes the tool's menu, and the launcher stays", async () => {
		await openToolMenu(marta);
		await marta.browser.$('.tool-menu.modal-in').waitForDisplayed();
		await pressBack();
		await untilNoModal();
		await marta.untilPage('launcher-page');
	});

	step("leaves the tool's manage page for the launcher", async () => {
		await toolAction(marta, 'manage');
		await marta.untilPage('tool-manage-page');
		await pressBack();
		await marta.untilPage('launcher-page');
	});

	step(
		'closes a question asked on the manage page, which then stays',
		async () => {
			await toolAction(marta, 'manage');
			await marta.untilPage('tool-manage-page');
			await marta.browser
				.$('[data-testid="tool-manage-delete"] .item-link')
				.click();
			await dialog(marta).waitForDisplayed();
			await pressBack();
			await untilNoModal();
			await marta.untilPage('tool-manage-page');
			await pressBack();
			await marta.untilPage('launcher-page');
			assert.equal(
				(await marta.browser.$$('[data-testid="tool-tile"]')).length,
				1,
			);
		},
	);

	step('goes to the launcher by itself once a tool is cloned', async () => {
		await toolAction(marta, 'manage');
		await marta.untilPage('tool-manage-page');
		await marta.$('tool-manage-clone').click();
		await dialog(marta).waitForDisplayed();
		await dialog(marta).$$('.dialog-button')[1].click();
		await marta.untilPage('launcher-page');
		await marta.browser.waitUntil(
			async () =>
				(await marta.browser.$$('[data-testid="tool-tile"]').length) === 2,
			{ timeoutMsg: 'the clone never showed in the launcher' },
		);
	});

	step('leaves the editor for the page it was opened from', async () => {
		await simulateVoice(marta, { said: 'Hola!' });
		await toolAction(marta, 'edit');
		await marta.untilPage('tool-editor-page');
		await pressBack();
		await marta.untilPage('launcher-page');
	});
});
