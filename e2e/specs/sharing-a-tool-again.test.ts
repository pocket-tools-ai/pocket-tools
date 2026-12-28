import assert from 'node:assert/strict';
import path from 'node:path';
import { after, describe } from 'node:test';

import { type App, UI_TIMEOUT } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { webLink } from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { sharedListFile } from '../setup/tool-files.ts';
import { Viewer, inViewedTool, phoneBrowser } from '../setup/viewer.ts';

/** The relay gives up only after 60 s, longer than anyone would wait. */
async function sharedInTime(app: App): Promise<string> {
	let timer: NodeJS.Timeout | undefined;
	const tooLong = new Promise<never>((_, reject) => {
		timer = setTimeout(
			() => reject(new Error(`sharing took longer than ${UI_TIMEOUT} ms`)),
			UI_TIMEOUT,
		);
	});
	try {
		return await Promise.race([webLink(app), tooLong]);
	} finally {
		clearTimeout(timer);
	}
}

describe('a tool shared again after the app was reopened', () => {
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

	step('someone shares a shared list', async () => {
		marta = await devices.launchToInstall('marta', sharedListFile(devices.dir));
		link = await sharedInTime(marta);
	});

	step('a browser shows it from the viewer', async () => {
		viewer = await Viewer.start(
			path.join(devices.dir, 'viewer'),
			devices.relay,
		);
		browser = await phoneBrowser();
		await browser.url(viewer.urlFor(link));
		await browser
			.$('[data-testid="tool-frame"]')
			.waitForDisplayed({ timeout: SYNC_TIMEOUT });
		await browser.execute(() => {
			// Not in TypeScript's own types of the browser yet.
			const { navigation } = window as unknown as {
				navigation: EventTarget;
			};
			navigation.addEventListener('navigate', event => {
				const { destination } = event as Event & {
					destination: { url: string };
				};
				document.documentElement.dataset.navigatedTo = destination.url;
			});
		});
		await inViewedTool(browser, async () => {
			const bar = browser.$('#download-app.toolbar-bottom');
			await bar.waitForDisplayed({ timeout: SYNC_TIMEOUT });
			assert.match(await bar.getText(), /Descarrega-la ara/);
			await bar.$('a').click();
		});
		const offer = browser.$('[data-testid="needs-app-dialog"]');
		await offer.waitForDisplayed();
		const bundle = new URL(link).pathname.split('/')[1];
		const navigatedTo = await browser
			.$('html')
			.getAttribute('data-navigated-to');
		assert.ok(
			navigatedTo?.startsWith(`einesdebutxaca://install?tool=${bundle}`),
			`the bar led to ${navigatedTo}, not to the app`,
		);
		// As when the app opens over the browser.
		await browser.execute(() => {
			Object.defineProperty(document, 'visibilityState', {
				configurable: true,
				value: 'hidden',
			});
			document.dispatchEvent(new Event('visibilitychange'));
		});
		await offer.waitForDisplayed({ reverse: true });
	});

	step('after reopening the app, sharing it again is quick', async () => {
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-page');
		await sharedInTime(marta);
	});
});
