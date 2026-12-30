import assert from 'node:assert/strict';
import path from 'node:path';
import { after, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	agreeToInstall,
	asAppLink,
	dialog,
	installToolFile,
	leaveTool,
	paste,
	showInvite,
	shownInviteLink,
	untilToolShown,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { addItem, topicId, untilItemTexts } from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';
import { Viewer, phoneBrowser } from '../setup/viewer.ts';

describe('an invite link that its author resets', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let viewer: Viewer;
	let browser: WebdriverIO.Browser;
	let oldLink: string;
	let newLink: string;
	let items: string;

	after(async () => {
		await browser?.deleteSession().catch(() => {});
		viewer?.stop();
	});

	step('someone invites to a tool of theirs', async () => {
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		await installToolFile(marta, toolFile('shopping-list', devices.dir));
		items = await topicId(marta, 'items');
		await addItem(marta, items, 'pomes');
		await leaveTool(marta);
		oldLink = await showInvite(marta);
	});

	step('a browser shows the tool', async () => {
		viewer = await Viewer.start(
			path.join(devices.dir, 'viewer'),
			devices.relay,
		);
		browser = await phoneBrowser();
		await browser.url(viewer.urlFor(oldLink));
		await browser
			.$('[data-testid="tool-frame"]')
			.waitForDisplayed({ timeout: SYNC_TIMEOUT });
	});

	step('they reset the link, and have another', async () => {
		await marta.browser.$('[data-testid="invite-reset"] .item-link').click();
		await dialog(marta).waitForDisplayed();
		await dialog(marta).$$('.dialog-button')[1].click();
		await marta.browser.waitUntil(
			async () => (newLink = await shownInviteLink(marta)) !== oldLink,
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the link never changed' },
		);
	});

	step('the browser shows the tool no more', async () => {
		const status = browser.$('[data-testid="viewer-status"]');
		await browser.waitUntil(
			async () => /doesn’t work|no funciona/.test(await status.getText()),
			{ timeout: 20_000, timeoutMsg: 'the page went on showing the tool' },
		);
		assert.equal(
			await browser.$('[data-testid="tool-frame"]').isDisplayed(),
			false,
		);
	});

	step(
		'the old link lets nobody in, and the new one, pasted, does',
		async () => {
			const joan = await devices.launch('joan', [asAppLink(oldLink)]);
			await joan.browser.waitUntil(
				async () =>
					(await dialog(joan).isExisting()) &&
					/no funciona/.test(await dialog(joan).getText()),
				{
					timeout: SYNC_TIMEOUT,
					timeoutMsg: 'the old link still led somewhere',
				},
			);
			await dialog(joan).$('.dialog-button').click();
			await dialog(joan).waitForExist({ reverse: true });
			await joan.untilPage('launcher-page');
			await paste(joan, newLink);
			await agreeToInstall(joan, SYNC_TIMEOUT);
			await untilToolShown(joan, SYNC_TIMEOUT);
			assert.equal(await topicId(joan, 'items'), items);
			await untilItemTexts(joan, items, ['pomes']);
		},
	);
});
