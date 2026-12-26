import assert from 'node:assert/strict';
import path from 'node:path';
import { after, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	agreeToInstall,
	inToolFrame,
	leaveTool,
	openTool,
	untilToolShown,
	webLink,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { addItem, topicId } from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';
import { Viewer, inViewedTool, phoneBrowser } from '../setup/viewer.ts';

/** What the tool shows in its list, in its order. */
async function listed(browser: WebdriverIO.Browser): Promise<string[]> {
	return browser.execute(() =>
		[...document.querySelectorAll('#items .item')].map(
			item => item.textContent ?? '',
		),
	);
}

async function untilListed(
	browser: WebdriverIO.Browser,
	expected: string[],
	timeout = SYNC_TIMEOUT,
) {
	await browser.waitUntil(
		async () =>
			JSON.stringify((await listed(browser)).sort()) ===
			JSON.stringify([...expected].sort()),
		{ timeout, timeoutMsg: `the tool never listed ${expected.join(', ')}` },
	);
}

describe('a shared tool, opened from its link without the app', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let viewer: Viewer;
	let browser: WebdriverIO.Browser;
	let link: string;

	after(async () => {
		await browser?.deleteSession().catch(() => {});
		viewer?.stop();
	});

	step('someone shares a tool from where they are in it', async () => {
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		await marta.browser.execute(
			file => void window.appForTests.openToolFile(file),
			toolFile('viewable-list', devices.dir),
		);
		await agreeToInstall(marta);
		await untilToolShown(marta, 30_000);
		const items = await topicId(marta, 'items');
		await addItem(marta, items, 'pomes');
		await addItem(marta, items, 'peres');
		await inToolFrame(marta, async () => {
			await untilListed(marta.browser, ['pomes', 'peres'], 10_000);
			const pomes = await marta.browser.$('button.item=pomes');
			await pomes.click();
			await marta.browser.$('#item-title=pomes').waitForDisplayed();
		});
		await leaveTool(marta);
		// The tool's window kept where it was in storage the launcher's window
		// shares, which WebKit hands over between them a moment later.
		await marta.browser.waitUntil(
			async () => new URL((link = await webLink(marta))).hash !== '',
			{ timeoutMsg: 'the shared link never said where in the tool it was' },
		);
		const shared = new URL(link);
		assert.equal(shared.host, 'eina.einesdebutxaca.cat');
		assert.match(shared.pathname, /^\/[A-Za-z0-9_-]{43}$/);
		assert.equal(shared.hash, '#/item/pomes/');
	});

	step('a browser opens the link where it was shared', async () => {
		viewer = await Viewer.start(
			path.join(devices.dir, 'viewer'),
			devices.relay,
		);
		browser = await phoneBrowser();
		await browser.url(viewer.urlFor(link));
		await browser
			.$('[data-testid="tool-frame"]')
			.waitForDisplayed({ timeout: SYNC_TIMEOUT });
		assert.equal(await browser.getTitle(), 'Compra');
		await inViewedTool(browser, async () => {
			await browser
				.$('#item-title=pomes')
				.waitForDisplayed({ timeout: SYNC_TIMEOUT });
		});
	});

	step('it shows what is in the tool, and the address follows', async () => {
		await inViewedTool(browser, async () => {
			await browser.$('#back').click();
			await untilListed(browser, ['pomes', 'peres']);
		});
		const address = new URL(await browser.getUrl());
		assert.match(address.pathname, /^\/[A-Za-z0-9_-]{43}$/);
		assert.equal(address.hash, '');
	});

	step('what is written in the app arrives as it is written', async () => {
		await openTool(marta);
		await addItem(marta, await topicId(marta, 'items'), 'llet');
		await inViewedTool(browser, () =>
			untilListed(browser, ['pomes', 'peres', 'llet']),
		);
		await leaveTool(marta);
	});

	step('writing offers the app, and then fails', async () => {
		await inViewedTool(browser, () => browser.$('#add').click());
		const dialog = browser.$('[data-testid="needs-app-dialog"]');
		await dialog.waitForDisplayed();
		const getApp = dialog.$('a.get-app');
		assert.equal(
			await getApp.getAttribute('href'),
			'https://einesdebutxaca.cat',
		);
		await browser.$('[data-testid="needs-app-close"]').click();
		await dialog.waitForDisplayed({ reverse: true });
		await inViewedTool(browser, async () => {
			await browser.waitUntil(
				async () =>
					(await browser.$('#error').getText()).includes(
						'This needs the Eines de Butxaca app',
					),
				{ timeoutMsg: 'the tool never heard its write failed' },
			);
			assert.deepEqual((await listed(browser)).sort(), [
				'llet',
				'peres',
				'pomes',
			]);
		});
	});

	step(
		'the link opens the app where it is installed, at the same place',
		async () => {
			// As a phone with the app hands it the link: at the item it points to.
			const joan = await devices.launchToInstall(
				'joan',
				`einesdebutxaca://install?tool=${new URL(link).pathname.split('/')[1]}&route=${encodeURIComponent('/item/pomes/')}`,
			);
			await inToolFrame(joan, () =>
				joan.browser
					.$('#item-title=pomes')
					.waitForDisplayed({ timeout: SYNC_TIMEOUT }),
			);
		},
	);
});
