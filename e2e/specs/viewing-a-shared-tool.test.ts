import assert from 'node:assert/strict';
import path from 'node:path';
import { after, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	inToolFrame,
	inToolWindow,
	installToolFile,
	leaveTool,
	openTool,
	webLink,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { addItem, topicId } from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';
import { Viewer, inViewedTool, phoneBrowser } from '../setup/viewer.ts';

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
	let joan: App;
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
		await installToolFile(marta, toolFile('viewable-list', devices.dir));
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
		// WebKit hands storage over between windows a moment later.
		await marta.browser.waitUntil(
			async () => new URL((link = await webLink(marta))).hash !== '',
			{ timeoutMsg: 'the shared link never said where in the tool it was' },
		);
		const shared = new URL(link);
		assert.equal(shared.host, 'eina.einesdebutxaca.cat');
		assert.match(shared.pathname, /^\/[A-Za-z0-9_-]{22}$/);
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
		assert.match(address.pathname, /^\/[A-Za-z0-9_-]{22}$/);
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

	step('a link to the web opens in a tab of its own', async () => {
		const [viewerTab] = await browser.getWindowHandles();
		await inViewedTool(browser, () => browser.$('#recipe').click());
		await browser.waitUntil(
			async () => (await browser.getWindowHandles()).length === 2,
			{ timeoutMsg: 'the link never opened' },
		);
		const tabs = await browser.getWindowHandles();
		await browser.switchToWindow(tabs.find(tab => tab !== viewerTab)!);
		await browser.closeWindow();
		await browser.switchToWindow(viewerTab);
		await inViewedTool(browser, () =>
			untilListed(browser, ['pomes', 'peres', 'llet']),
		);
	});

	step('writing offers the app, and then fails', async () => {
		await inViewedTool(browser, () => browser.$('#add').click());
		const dialog = browser.$('[data-testid="needs-app-dialog"]');
		await dialog.waitForDisplayed();
		const getApp = dialog.$('a.get-app');
		assert.equal(
			await getApp.getAttribute('href'),
			'https://pockettools.ai/download/',
		);
		await browser.$('[data-testid="needs-app-close"]').click();
		await dialog.waitForDisplayed({ reverse: true });
		await inViewedTool(browser, async () => {
			await browser.waitUntil(
				async () =>
					(await browser.$('#error').getText()).includes(
						'This needs the Pocket Tools app',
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

	step('on Android, the store is told which tool the app is for', async () => {
		const android = await phoneBrowser({ saysItIsAndroid: true });
		try {
			await android.url(viewer.urlFor(link));
			await android
				.$('[data-testid="tool-frame"]')
				.waitForDisplayed({ timeout: SYNC_TIMEOUT });
			await inViewedTool(android, async () => {
				await android
					.$('#item-title=pomes')
					.waitForDisplayed({ timeout: SYNC_TIMEOUT });
				await android.$('#back').click();
				await android.$('#add').click();
			});
			const getApp = android.$('[data-testid="needs-app-dialog"] a.get-app');
			await getApp.waitForDisplayed();
			// Where it leads is settled as it is tapped: here it goes nowhere.
			await android.execute(() =>
				document.addEventListener('click', event => event.preventDefault()),
			);
			await getApp.click();
			const store = new URL((await getApp.getAttribute('href'))!);
			assert.equal(store.host, 'play.google.com');
			assert.equal(store.searchParams.get('id'), 'ai.pockettools.pockettools');
			const referrer = new URLSearchParams(store.searchParams.get('referrer')!);
			assert.equal(
				referrer.get('invite'),
				new URL(link).pathname.split('/')[1],
			);
			assert.equal(referrer.get('route'), null);
		} finally {
			await android.deleteSession().catch(() => {});
		}
	});

	step(
		'the link opens the app where it is installed, at the same place',
		async () => {
			joan = await devices.launchToInstall(
				'joan',
				`einesdebutxaca://install?invite=${new URL(link).pathname.split('/')[1]}&route=${encodeURIComponent('/item/pomes/')}`,
			);
			await inToolFrame(joan, () =>
				joan.browser
					.$('#item-title=pomes')
					.waitForDisplayed({ timeout: SYNC_TIMEOUT }),
			);
		},
	);

	step(
		'a link to another place of a tool already open goes there',
		async () => {
			await joan.browser.execute(() =>
				window.appForTests.showToolAt('/item/peres/'),
			);
			await inToolWindow(joan, async () => {
				await joan.browser.waitUntil(
					() => joan.browser.execute(() => location.search.includes('peres')),
					{ timeoutMsg: 'the open window stayed where it was' },
				);
				await joan.$('tool-frame').waitForDisplayed();
			});
			await inToolFrame(joan, () =>
				joan.browser
					.$('#item-title=peres')
					.waitForDisplayed({ timeout: SYNC_TIMEOUT }),
			);
		},
	);
});
