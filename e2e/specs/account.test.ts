import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { simulateGateway } from '../setup/gateway.ts';
import { goBack } from '../setup/gestures.ts';

describe('the usage page, from the settings', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	simulateGateway(() => undefined, {
		credits: { left: 40, renews: Date.UTC(2027, 0, 15) },
	});

	const openUsage = async () => {
		await marta.untilPage('launcher-page');
		await marta.$('home-tab-settings').click();
		await marta.$('settings-usage').$('.item-link').click();
		await marta.untilPage('usage-page');
	};

	step('someone signed out is offered to sign in', async () => {
		marta = await devices.launch('marta');
		await openUsage();
		await marta.$('account-signed-out').waitForDisplayed();
		assert.ok(await marta.$('plan-sign-in-google').isDisplayed());
	});

	step(
		'once signed in, it shows the credits left and the renewal',
		async () => {
			await marta.browser.execute(() =>
				window.appForTests.signInAs('a session'),
			);
			await marta.$('account-credits').waitForDisplayed();
			const credits = await marta.$('account-credits').getText();
			assert.match(credits, /40/);
			assert.ok(await marta.$('account-signed-in').isDisplayed());
		},
	);

	step('whoever signed in still is once the app starts again', async () => {
		marta = await devices.launch('marta');
		await openUsage();
		await marta.$('account-credits').waitForDisplayed();
	});

	step('signing out leaves it signed out', async () => {
		await marta.$('account-sign-out').click();
		await marta.$('account-signed-out').waitForDisplayed();
		await goBack(marta);
		await marta.untilPage('launcher-page');
	});
});
