// Takes a screenshot of each screen of the app, for working on its looks:
// `just screenshots <folder>`.
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { App } from './setup/app.ts';
import {
	agreeToInstall,
	linkTo,
	toolWindow,
	untilToolShown,
} from './setup/flows.ts';
import { startMailbox } from './setup/mailbox.ts';

const out = path.resolve(process.argv[2] ?? 'screenshots');
await mkdir(out, { recursive: true });
const dir = await mkdtemp(path.join(tmpdir(), 'eines-shots-'));
const device = path.join(dir, 'device');
await mkdir(device);
const mailbox = await startMailbox(dir);
const settle = () => new Promise(resolve => setTimeout(resolve, 800));

let app = await App.launch(device, mailbox.url);
const shot = async (name: string) => {
	await settle();
	await app.browser.saveScreenshot(path.join(out, `${name}.png`));
};
// Framework7 follows the system's dark mode, whichever it is where this runs.
const shotInBothModes = async (name: string) => {
	for (const mode of ['light', 'dark']) {
		await app.browser.execute(
			dark => document.documentElement.classList.toggle('dark', dark),
			mode === 'dark',
		);
		await shot(`${name}-${mode}`);
	}
};
try {
	await app.page('launcher-empty');
	await shot('3-launcher-empty');
	await app.browser.$('[data-testid="launcher-make"]').click();
	await shot('4-make-dialog');
	await app.quit();

	for (const tool of ['shopping-list', 'secret-lists']) {
		app = await App.launch(device, mailbox.url, [await linkTo(mailbox, tool)]);
		if (tool === 'shopping-list') await shot('5-install-dialog');
		await agreeToInstall(app);
		await untilToolShown(app, 60_000);
		if (tool === 'shopping-list') {
			await app.browser.switchToWindow((await toolWindow(app))!);
			await shot('6-tool');
		}
		await app.quit();
	}
	app = await App.launch(device, mailbox.url);
	await app.page('launcher-page');
	await shot('7-launcher');
	const tile = await app.$('tool-tile');
	await app.browser.execute(
		tile =>
			tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		tile,
	);
	await shot('8-tool-actions');
	await app.$('tool-menu-share').click();
	await app.$('copyable-text').waitForDisplayed();
	await shot('9-share-dialog');
	await app.quit();

	// The tool editor opens only where there is an agent gateway; this one
	// answers nothing, so the editor's voice stays off.
	process.env.AGENT_GATEWAY_URL ??= 'http://127.0.0.1:9';
	app = await App.launch(device, mailbox.url);
	await app.page('launcher-page');
	await shotInBothModes('7-launcher');
	await app.browser.execute(
		tile =>
			tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		await app.$('tool-tile'),
	);
	await app.$('tool-menu-edit').click();
	await app.page('tool-editor-page');
	await shotInBothModes('10-tool-editor');
} finally {
	await app.quit();
	mailbox.stop();
}
console.log(`Screenshots are in ${out}`);
