import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	agreeToInstall,
	dialog,
	inToolFrame,
	inToolWindow,
	leaveTool,
	openManagePage,
	untilToolShown,
} from '../setup/gestures.ts';
import { type FixtureTool, toolFile } from '../setup/tool-files.ts';

describe('a tool that calls another', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	async function install(name: FixtureTool) {
		await marta.browser.execute(
			opened => void window.appForTests.openToolFile(opened),
			toolFile(name, devices.dir),
		);
		await agreeToInstall(marta);
		await untilToolShown(marta, 30_000);
	}

	async function tap(button: string) {
		await inToolFrame(marta, () => marta.browser.$(button).click());
	}

	async function untilAnswered(expected: string) {
		await inToolFrame(marta, () =>
			marta.browser.waitUntil(
				async () => (await marta.browser.$('#answered').getText()) === expected,
				{ timeout: 20_000, timeoutMsg: `it never answered ${expected}` },
			),
		);
	}

	async function allow() {
		await inToolWindow(marta, async () => {
			await marta.$('bridged-call-allow').waitForClickable();
			await marta.$('bridged-call-allow').click();
			await marta.browser.$('.dialog.modal-in').waitForExist({ reverse: true });
		});
	}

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

	const listSwitch = () =>
		marta.browser.$('[data-testid="bridged-call-target"] .toggle');

	async function touchListSwitch() {
		await listSwitch().click();
		await marta.browser.waitUntil(
			async () =>
				!(await listSwitch().getAttribute('class'))?.includes('disabled'),
			{ timeoutMsg: 'the permission was never saved' },
		);
	}

	step('no longer reads it once the person takes that back', async () => {
		await openManagePage(marta, 'Receptes');
		await marta.untilPage('tool-manage-page');
		await marta.browser
			.$('[data-testid="tool-manage-bridged-call"] .item-link')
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
