import assert from 'node:assert/strict';
import path from 'node:path';
import { after, describe } from 'node:test';

import { type App, UI_TIMEOUT } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { webLink } from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { templateFile } from '../setup/tool-files.ts';
import { Viewer, inViewedTool, phoneBrowser } from '../setup/viewer.ts';

/** The link, or a failure once sharing takes longer than anyone would wait
 * in front of "Sharing the tool…". The relay itself gives up after 60 s. */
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

// As in `just dev`: a tool made from the app template, its link open in the
// viewer, and the app opened again, so the tool's node opens to share it.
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

	step('someone shares a tool made from the app template', async () => {
		marta = await devices.launchToInstall(
			'marta',
			templateFile('app', devices.dir),
		);
		link = await sharedInTime(marta);
	});

	step('a browser shows it from the viewer', async () => {
		viewer = await Viewer.start(
			path.join(devices.dir, 'viewer'),
			devices.relay,
		);
		browser = await phoneBrowser();
		await browser.url(viewer.here(link));
		await browser
			.$('[data-testid="tool-frame"]')
			.waitForDisplayed({ timeout: SYNC_TIMEOUT });
		// Only looking, it says so along the bottom, as the app's bars look,
		// and tapping that offers the app.
		await inViewedTool(browser, async () => {
			const bar = browser.$('#read-only.toolbar-bottom');
			await bar.waitForDisplayed({ timeout: SYNC_TIMEOUT });
			assert.match(await bar.getText(), /Només de lectura/);
			await bar.$('a').click();
		});
		const offer = browser.$('[data-testid="needs-app-dialog"]');
		await offer.waitForDisplayed();
		await browser.$('[data-testid="needs-app-close"]').click();
		await offer.waitForDisplayed({ reverse: true });
	});

	step('after reopening the app, sharing it again is quick', async () => {
		marta = await devices.launch('marta');
		await marta.page('launcher-page');
		await sharedInTime(marta);
	});
});
