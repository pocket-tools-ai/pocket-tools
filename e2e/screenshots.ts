// Takes a screenshot of each screen of the app, for working on its looks:
// `just screenshots <folder>`.
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { App } from './setup/app.ts';
import { Desktop } from './setup/desktop.ts';
import { endTalk, simulateVoice, typedBox } from './setup/editor.ts';
import { startGateway } from './setup/gateway.ts';
import {
	agreeToInstall,
	fillInIdentity,
	openToolMenu,
	toolAction,
	toolMenuItem,
	toolWindow,
	untilToolShown,
} from './setup/gestures.ts';
import { localRelay } from './setup/relay.ts';
import { toolFile } from './setup/tool-files.ts';

const root = path.resolve(process.argv[2] ?? 'screenshots');
const dir = await mkdtemp(path.join(tmpdir(), 'eines-shots-'));
const relay = localRelay();
// Where the app shows notifications, for every device here.
const desktop = await Desktop.start(dir);
// The tool editor opens only where there is an agent gateway. This one's
// coding model answers in words, and keeps a change to green running.
const gateway = await startGateway(asked =>
	asked.includes('verd') ? undefined : 'He fet el títol més gran i en negreta.',
);
process.env.AGENT_GATEWAY_URL = gateway.url;
const settle = () => new Promise(resolve => setTimeout(resolve, 800));

/** Every screen in one platform's look, into `<root>/<theme>`, from a device
 * of its own: the look is kept on the device, and chosen before anything
 * else happens on it. */
async function screensIn(theme: 'md' | 'ios') {
	const out = path.join(root, theme);
	await mkdir(out, { recursive: true });
	const device = path.join(dir, theme);
	await mkdir(device);

	let app = await App.launch(device, relay, desktop);
	await fillInIdentity(app, 'Marta');
	await app.untilPage('launcher-empty');
	await app.browser.execute(theme => window.appForTests.setTheme(theme), theme);
	// Framework7 marks the page with the look it started in.
	await app.browser.waitUntil(() =>
		app.browser.execute(
			theme => document.documentElement.classList.contains(theme),
			theme,
		),
	);
	await app.untilPage('launcher-empty');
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
		await shot('3-launcher-empty');
		await simulateVoice(app, { said: 'Quina eina fem avui?' });
		await app.$('launcher-make').click();
		await app.untilPage('tool-editor-page');
		await untilAnswers(app, 1);
		await shotInBothModes('4-new-tool-editor');
		await app.quit();

		for (const tool of ['shopping-list', 'secret-lists'] as const) {
			app = await App.launch(device, relay, desktop, [toolFile(tool, dir)]);
			if (tool === 'shopping-list') await shot('5-install-dialog');
			await agreeToInstall(app);
			await untilToolShown(app, 60_000);
			if (tool === 'shopping-list') {
				await app.browser.switchToWindow((await toolWindow(app))!);
				await shot('6-tool');
			}
			await app.quit();
		}
		app = await App.launch(device, relay, desktop);
		await app.untilPage('launcher-page');
		await shot('7-launcher');
		await openToolMenu(app);
		await shot('8-tool-actions');
		await toolMenuItem(app, 'share').click();
		await app.$('copyable-qr').waitForDisplayed();
		await shot('9-share-dialog');
		await app.quit();

		app = await App.launch(device, relay, desktop);
		await app.untilPage('launcher-page');
		await shotInBothModes('7-launcher');
		await simulateVoice(app, { said: 'Hola! Què hi vols canviar?' });
		await toolAction(app, 'edit');
		await app.untilPage('tool-editor-page');
		await untilAnswers(app, 1);
		await endTalk(app);
		await typedBox(app).setValue('Fes el títol més gran');
		await app.$('editor-send').click();
		await untilAnswers(app, 2);
		await shotInBothModes('10-tool-editor');

		await simulateVoice(app, {
			heard: 'I posa-hi un botó per buidar la llista',
			said: "D'acord. Hi poso un botó a sota de tot.",
		});
		await app.$('editor-talk').click();
		await untilAnswers(app, 3);
		await shotInBothModes('11-tool-editor-talking');

		await endTalk(app);
		await simulateVoice(app, {
			heard: 'Fes el fons verd',
			requested: 'Fes el fons verd',
		});
		await app.$('editor-talk').click();
		await app.$('editor-working').waitForDisplayed();
		await shotInBothModes('12-tool-editor-changing');
		await app.$('editor-stop').click();
	} finally {
		await app.quit();
	}
}

/** Waits for the editor's conversation to have this many answers. */
const untilAnswers = (app: App, count: number) =>
	app.browser.waitUntil(() =>
		app.browser.execute(
			count =>
				document.querySelectorAll(
					'[data-testid="editor-agent-line"]:not(.awaiting)',
				).length >= count,
			count,
		),
	);

try {
	await screensIn('md');
	await screensIn('ios');
} finally {
	gateway.stop();
	desktop.stop();
}
console.log(`Screenshots are in ${root}`);
