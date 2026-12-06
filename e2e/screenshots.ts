// Takes a screenshot of each screen of the app, for working on its looks:
// `just screenshots <folder>`.
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { App } from './setup/app.ts';
import { agreeToInstall, serveFixtures, setUpProfile } from './setup/flows.ts';
import { startMailbox } from './setup/mailbox.ts';

const out = path.resolve(process.argv[2] ?? 'screenshots');
await mkdir(out, { recursive: true });
const dir = await mkdtemp(path.join(tmpdir(), 'eines-shots-'));
const device = path.join(dir, 'device');
await mkdir(device);
const mailbox = await startMailbox(dir);
const fixtures = await serveFixtures();
const settle = () => new Promise(resolve => setTimeout(resolve, 800));

let app = await App.launch(device, mailbox.url);
const shot = async (name: string) => {
	await settle();
	await app.browser.saveScreenshot(path.join(out, `${name}.png`));
};
try {
	await app.page('profile-page');
	await shot('1-profile');
	await app.browser.$('#profile-name').setValue('Marta');
	await shot('2-profile-filled');
	await setUpProfile(app, 'Marta');
	await shot('3-launcher-empty');
	await app.browser.$('[data-testid="launcher-add"] a').click();
	await shot('4-add-dialog');
	await app.quit();

	for (const tool of ['shopping-list', 'secret-lists']) {
		app = await App.launch(device, mailbox.url, [fixtures.linkTo(tool)]);
		if (tool === 'shopping-list') await shot('5-install-dialog');
		await agreeToInstall(app);
		await app.page('tool-page', 60_000);
		if (tool === 'shopping-list') await shot('6-tool');
		await app.quit();
	}
	app = await App.launch(device, mailbox.url);
	await app.page('launcher-page');
	await shot('7-launcher');
	const tile = await app.$('tool-tile');
	await app.browser.execute(
		tile => tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		tile,
	);
	await shot('8-tool-actions');
} finally {
	await app.quit();
	mailbox.stop();
	fixtures.stop();
}
console.log(`Screenshots are in ${out}`);
