import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	agreeToInstall,
	inTool,
	leaveTool,
	overTool,
	untilToolShown,
} from '../setup/gestures.ts';
import { type FixtureTool, toolFile } from '../setup/tool-files.ts';

describe('a tool that calls another', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	async function install(name: FixtureTool) {
		await marta.browser.execute(
			opened => void window.toolApiForTests.openLink(opened),
			toolFile(name, devices.dir),
		);
		await agreeToInstall(marta);
		await untilToolShown(marta, 30_000);
	}

	async function tap(button: string) {
		await inTool(marta, () => marta.browser.$(button).click());
	}

	async function untilAnswered(expected: string) {
		await inTool(marta, () =>
			marta.browser.waitUntil(
				async () => (await marta.browser.$('#answered').getText()) === expected,
				{ timeout: 20_000, timeoutMsg: `it never answered ${expected}` },
			),
		);
	}

	async function allow() {
		await overTool(marta, async () => {
			await marta.$('bridged-call-allow').waitForClickable();
			await marta.$('bridged-call-allow').click();
			await marta.browser
				.$('.sheet-modal.modal-in')
				.waitForExist({ reverse: true });
		});
	}

	step('has a list, and recipes that call it', async () => {
		marta = await devices.launch('marta');
		await marta.page('launcher-empty');
		await install('answering-list');
		await leaveTool(marta);
		await install('asking-recipes');
	});

	step('adds to the list once the person lets it', async () => {
		await tap('#add');
		await allow();
		await untilAnswered('Compra');
	});

	step('reads the list once the person lets it', async () => {
		await tap('#read');
		await allow();
		await untilAnswered('pa');
	});

	step('asks no more', async () => {
		await tap('#add');
		await untilAnswered('Compra');
		await tap('#read');
		await untilAnswered('pa, pa');
	});
});
