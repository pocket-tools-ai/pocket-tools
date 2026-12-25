import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { inTool, leaveTool, untilToolShown } from '../setup/gestures.ts';

describe('who the person is, asked before anything else', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const nameOnAccountPage = async () =>
		marta.$('account-identity').$('.item-title').getText();

	step('she says it once, and it is not among her tools', async () => {
		// Launching the first time introduces her.
		marta = await devices.launch('marta');
		await marta.page('launcher-empty');
		marta = await devices.launch('marta');
		await marta.page('launcher-empty');
	});

	step('her account page has her name, which opens to change it', async () => {
		await marta.$('launcher-account').click();
		await marta.page('account-page');
		assert.equal(await nameOnAccountPage(), 'marta');

		await marta.$('account-identity').$('.item-link').click();
		await untilToolShown(marta);
		await inTool(marta, async () => {
			await marta.browser.$('#name').waitForDisplayed();
			await marta.browser.$('#name').setValue('Marta Puig');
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
				const input = document.querySelector<HTMLInputElement>('#photo-file')!;
				input.files = chosen.files;
				input.dispatchEvent(new Event('change', { bubbles: true }));
			});
			await marta.browser.$('#photo img').waitForDisplayed();
			await marta.browser.$('#save:not(.disabled)').click();
			await marta.browser.$('.toast.modal-in').waitForDisplayed();
		});
		await leaveTool(marta);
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
});
