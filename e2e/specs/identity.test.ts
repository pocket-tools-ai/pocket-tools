import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	agreeToInstall,
	goBack,
	inToolFrame,
	inToolWindow,
	untilToolShown,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('who the person is, asked before anything else', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const nameOnAccountPage = async () =>
		marta.$('account-identity').$('.item-title').getText();

	step('she says it once, and its tool is not among hers', async () => {
		// Launching the first time introduces her.
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
	});

	step('her account page has her name, which opens to change it', async () => {
		await marta.$('launcher-account').click();
		await marta.untilPage('account-page');
		assert.equal(await nameOnAccountPage(), 'marta');

		await marta.$('account-identity').$('.item-link').click();
		await marta.untilPage('identity-page');
		await marta.browser
			.$('.page-current input[name="name"]')
			.setValue('Marta Puig');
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
				'[data-testid="identity-photo-file"]',
			)!;
			input.files = chosen.files;
			input.dispatchEvent(new Event('change', { bubbles: true }));
		});
		await marta.$('identity-avatar').waitForDisplayed();
		await marta.$('identity-save').click();
		await marta.untilPage('account-page');
	});

	step('the app shows the new name and her picture at once', async () => {
		await marta.browser.waitUntil(
			async () => (await nameOnAccountPage()) === 'Marta Puig',
			{ timeoutMsg: 'the account page kept the old name' },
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
		await untilNoPageIsComingIn();
		await marta.$('account-identity').$('.item-link').click();
		await marta.untilPage('identity-page');
		await marta.$('identity-avatar').waitForDisplayed();
		await marta.browser.$('.page-current input[name="name"]').setValue('Marta');
		await marta.$('identity-save').click();
		await marta.untilPage('account-page');
		await marta.browser.waitUntil(
			async () => (await nameOnAccountPage()) === 'Marta',
			{ timeoutMsg: 'the account page kept the old name' },
		);
		await marta.$('avatar').waitForDisplayed();
	});

	// Framework7 follows no link while a page is still coming in.
	const untilNoPageIsComingIn = () =>
		marta.browser
			.$('[class*="router-transition"]')
			.waitForExist({ reverse: true });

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

	step('a tool she lets see it is told on her account page', async () => {
		await marta.browser.execute(
			file => void window.appForTests.openToolFile(file),
			toolFile('greeting', devices.dir),
		);
		await agreeToInstall(marta);
		await untilToolShown(marta, 30_000);
		await inToolFrame(marta, () => marta.browser.$('#greet').click());
		await inToolWindow(marta, async () => {
			await marta.$('bridged-call-allow').waitForClickable();
			await marta.$('bridged-call-allow').click();
			await marta.browser.$('.dialog.modal-in').waitForExist({ reverse: true });
		});
		await untilGreeted('Hola, Marta');

		// The account page reads again who asked when it opens.
		await goBack(marta);
		await marta.untilPage('launcher-page');
		await marta.$('launcher-account').click();
		await marta.untilPage('account-page');
		await untilNoPageIsComingIn();
		await marta.$('account-identity-permissions').$('.item-link').click();
		await marta.untilPage('identity-permissions-page');
		assert.match(await marta.$('identity-seen-by').getText(), /Salutació/);
	});

	step('where she stops it from seeing it, and lets it again', async () => {
		const maySeeIt = marta.$('identity-seen-by').$('.toggle');
		await maySeeIt.click();
		await untilGreeted('Hola');
		await maySeeIt.click();
		await untilGreeted('Hola, Marta');
	});
});
