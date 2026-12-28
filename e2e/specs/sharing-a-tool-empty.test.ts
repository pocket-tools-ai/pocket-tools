import assert from 'node:assert/strict';
import path from 'node:path';
import { after, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	asAppLink,
	chooseToShare,
	installToolFile,
	leaveTool,
	toolAction,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { addItem, topicId, untilItemTexts } from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';
import { Viewer, phoneBrowser } from '../setup/viewer.ts';

describe('a tool shared without what is in it', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let viewer: Viewer;
	let browser: WebdriverIO.Browser;
	let link: string;
	let martasItems: string;

	after(async () => {
		await browser?.deleteSession().catch(() => {});
		viewer?.stop();
	});

	step('someone with things in a tool shares only the tool', async () => {
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		await installToolFile(marta, toolFile('shopping-list', devices.dir));
		martasItems = await topicId(marta, 'items');
		await addItem(marta, martasItems, 'pomes');
		await leaveTool(marta);
		await toolAction(marta, 'share');
		await chooseToShare(marta, 'empty');
		link = await marta.$('copyable-text').getText();
	});

	step('a browser says whose it will be, and offers the app', async () => {
		viewer = await Viewer.start(
			path.join(devices.dir, 'viewer'),
			devices.relay,
		);
		browser = await phoneBrowser();
		await browser.url(viewer.urlFor(link));
		const page = browser.$('[data-testid="empty-tool"]');
		await page.waitForDisplayed({ timeout: SYNC_TIMEOUT });
		assert.equal(await page.$('h1').getText(), 'Compra');
		const getApp = page.$('a');
		assert.equal(
			await getApp.getAttribute('href'),
			'https://pockettools.ai/download/',
		);
		await getApp.click();
		await browser.waitUntil(
			async () => (await browser.getWindowHandles()).length === 2,
			{ timeoutMsg: 'the link to get the app never opened' },
		);
	});

	step('whoever opens it in the app gets their own, empty', async () => {
		const joan = await devices.launchToInstall('joan', asAppLink(link));
		const joansItems = await topicId(joan, 'items');
		assert.notEqual(joansItems, martasItems);
		await untilItemTexts(joan, joansItems, []);
	});
});
