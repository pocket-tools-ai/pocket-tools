import assert from 'node:assert/strict';
import { describe } from 'node:test';

import { type App, untilRouterSettled } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	answerInToolWindow,
	inToolFrame,
	installToolFile,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('who the person is, asked before anything else', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const nameInSettings = async () => marta.$('profile-name').getText();

	step('she says it once, and its tool is not among hers', async () => {
		// Launching the first time introduces her.
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
	});

	step(
		'her settings have her name and picture, which she changes by tapping them',
		async () => {
			await marta.$('home-tab-settings').click();
			await marta.untilPage('settings-tab');
			assert.equal(await nameInSettings(), 'marta');

			await renameTo('Marta Puig');
			// A picture, as if she had chosen it.
			await marta.browser.execute(async () => {
				const canvas = document.createElement('canvas');
				canvas.width = 80;
				canvas.height = 40;
				canvas.getContext('2d')!.fillRect(0, 0, 80, 40);
				const blob = await new Promise<Blob>(resolve =>
					canvas.toBlob(blob => resolve(blob!)),
				);
				const chosen = new DataTransfer();
				chosen.items.add(new File([blob], 'me.png', { type: 'image/png' }));
				const input = document.querySelector<HTMLInputElement>(
					'.page-current [data-testid="identity-photo-file"]',
				)!;
				input.files = chosen.files;
				input.dispatchEvent(new Event('change', { bubbles: true }));
			});
		},
	);

	step('the app shows the new name and her picture at once', async () => {
		await marta.browser.waitUntil(
			async () => (await nameInSettings()) === 'Marta Puig',
			{ timeoutMsg: 'the settings kept the old name' },
		);
		await marta.browser.waitUntil(
			() =>
				marta.browser.execute(() => {
					const picture = document.querySelector<HTMLImageElement>(
						'.page-current [data-testid="avatar"]',
					);
					return picture?.naturalWidth === 512;
				}),
			{ timeoutMsg: 'her picture never showed' },
		);
	});

	step('changing only her name keeps her picture', async () => {
		await renameTo('Marta');
		await marta.browser.waitUntil(
			async () => (await nameInSettings()) === 'Marta',
			{ timeoutMsg: 'the settings kept the old name' },
		);
		await marta.$('avatar').waitForDisplayed();
	});

	async function renameTo(name: string) {
		await untilRouterSettled(marta.browser);
		await marta.$('profile-name').click();
		await marta.untilPage('profile-name-page');
		await marta.browser.$('.page-current input[name="name"]').setValue(name);
		await marta.$('profile-name-save').click();
		await marta.untilPage('settings-tab');
	}

	async function untilGreeted(expected: string) {
		await inToolFrame(marta, async () => {
			await marta.browser.waitUntil(
				async () => {
					await marta.browser.$('#greet').click();
					await marta.browser.pause(300);
					return (await marta.browser.$('#answered').getText()) === expected;
				},
				{ timeout: 20_000, timeoutMsg: `it never said ${expected}` },
			);
		});
	}

	step('a tool she lets see it is told in her permissions', async () => {
		await installToolFile(marta, toolFile('greeting', devices.dir));
		await inToolFrame(marta, () => marta.browser.$('#greet').click());
		await answerInToolWindow(marta, 'permission-allow');
		await untilGreeted('Hola, Marta');

		// The permissions read again who asked when they open.
		await marta.$('home-tab-tools').click();
		await marta.untilPage('launcher-page');
		await marta.$('home-tab-settings').click();
		await marta.untilPage('settings-tab');
		await untilRouterSettled(marta.browser);
		await marta.$('settings-permissions').$('.item-link').click();
		await marta.untilPage('permissions-page');
		await untilRouterSettled(marta.browser);
		const caller = marta.browser.$('.page-current .block-title');
		assert.match(await caller.getText(), /Salutació/);
		await marta.$('permissions-call').$('.item-link').click();
		await marta.untilPage('bridged-call-page');
	});

	step('where she stops it from seeing it, and lets it again', async () => {
		const maySeeIt = marta.$('bridged-call-target').$('.toggle');
		await maySeeIt.click();
		await untilGreeted('Hola');
		await maySeeIt.click();
		await untilGreeted('Hola, Marta');
	});
});
