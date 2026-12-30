import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	answerInToolWindow,
	dialog,
	inToolFrame,
	inToolWindow,
	installToolFile,
	leaveTool,
	openPermissionsPage,
	untilToolShown,
	untilToolText,
} from '../setup/gestures.ts';
import { type FixtureTool, toolFile } from '../setup/tool-files.ts';

describe('a tool that calls another', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const install = (name: FixtureTool) =>
		installToolFile(marta, toolFile(name, devices.dir));

	async function tap(button: string) {
		await inToolFrame(marta, () => marta.browser.$(button).click());
	}

	const untilAnswered = (expected: string) =>
		untilToolText(
			marta,
			'#answered',
			text => text === expected,
			`it never answered ${expected}`,
		);

	const allow = () => answerInToolWindow(marta, 'permission-allow');

	step('has a list, and recipes that call it', async () => {
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		await install('answering-list');
		await leaveTool(marta);
		await install('asking-recipes');
	});

	step('adds to the list once the person lets it', async () => {
		await tap('#add');
		await allow();
		await untilAnswered('Fet');
	});

	step('reads the list once the person lets it', async () => {
		await tap('#read');
		await allow();
		await untilAnswered('pa');
	});

	step('asks no more', async () => {
		await tap('#add');
		await untilAnswered('Fet');
		await tap('#read');
		await untilAnswered('pa, pa');
	});

	step('asks about a new tool alone, with its name and icon', async () => {
		await leaveTool(marta);
		await install('answering-pantry');
		await leaveTool(marta);
		await marta.browser
			.$('//*[@data-testid="tool-tile"][contains(., "Receptes")]')
			.click();
		await untilToolShown(marta);
		await tap('#read');
		await inToolWindow(marta, async () => {
			const reason = marta.$('permission-reason');
			await reason.waitForDisplayed();
			assert.match(await reason.getText(), /Què hi ha a la llista\s*Rebost/);
			assert.equal(await reason.$('img').isExisting(), true);
		});
		await answerInToolWindow(marta, 'permission-refuse');
		await untilAnswered('pa, pa');
	});

	const listSwitch = () =>
		marta.browser.$(
			'//*[@data-testid="bridged-call-target"][contains(., "Compra")]//*[contains(@class, "toggle")][.//input]',
		);

	async function touchListSwitch() {
		await listSwitch().click();
		await marta.browser.waitUntil(
			async () =>
				!(await listSwitch().getAttribute('class'))?.includes('disabled'),
			{ timeoutMsg: 'the permission was never saved' },
		);
	}

	step('no longer reads it once the person takes that back', async () => {
		await openPermissionsPage(marta, 'Receptes');
		await marta.untilPage('tool-permissions-page');
		await marta.browser
			.$('[data-testid="tool-permissions-bridged-call"] .item-link')
			.click();
		await marta.untilPage('bridged-call-page');
		await touchListSwitch();
		await tap('#read');
		await untilAnswered('');
	});

	step('reads it again once they let it', async () => {
		await touchListSwitch();
		await tap('#read');
		await untilAnswered('pa, pa');
	});

	step('says it still may when taking that back is not saved', async () => {
		await marta.browser.execute(() =>
			window.appForTests.failToSavePermissions(),
		);
		await listSwitch().click();
		await dialog(marta).waitForDisplayed();
		await dialog(marta).$('.dialog-button').click();
		assert.equal(await listSwitch().$('input').isSelected(), true);
	});
});
