import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { relayFromEnvironment } from '../setup/relay.ts';

/** The tests' gateway charges nobody: everybody shares one week of credits,
 * which nothing the tests ask the scripted model spends. */
async function creditsAtTheGateway(): Promise<number> {
	const { url } = relayFromEnvironment();
	const answer = await fetch(`${url}/functions/v1/agent-gateway/credits`);
	assert.ok(answer.ok, `the gateway answered ${answer.status}`);
	return (await answer.json()).left;
}

describe('the usage page, from the settings', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const openUsage = async () => {
		await marta.untilPage('launcher-page');
		await marta.$('home-tab-settings').click();
		await marta.$('settings-usage').$('.item-link').click();
		await marta.untilPage('usage-page');
	};

	/** A call that ends while the page is read spends what it cost. */
	async function assertShowsTheGatewaysCredits() {
		const before = await creditsAtTheGateway();
		await marta.$('account-credits').waitForDisplayed();
		const shown = await marta.$('account-credits').getText();
		const now = await creditsAtTheGateway();
		assert.ok(
			[before, now].some(left => shown.includes(String(left))),
			`${shown} is not the ${now} credits the gateway has left`,
		);
		assert.ok(await marta.$('account-signed-in').isDisplayed());
	}

	step(
		'with the gateway free, it shows the credits left and the renewal',
		async () => {
			marta = await devices.launch('marta');
			await openUsage();
			await assertShowsTheGatewaysCredits();
		},
	);

	step('it shows them again once the app starts again', async () => {
		marta = await devices.launch('marta');
		await openUsage();
		await assertShowsTheGatewaysCredits();
	});
});
