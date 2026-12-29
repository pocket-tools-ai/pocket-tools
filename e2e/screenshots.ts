// Run by `just screenshots <folder>`.
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { App } from './setup/app.ts';
import { startScript } from './setup/coding-model.ts';
import { Desktop } from './setup/desktop.ts';
import { endTalk, simulateVoice, typedBox } from './setup/editor.ts';
import {
	agreeToInstall,
	chooseToShare,
	fillInIdentity,
	openToolMenu,
	toolAction,
	toolMenuItem,
	toolWindow,
	untilToolShown,
} from './setup/gestures.ts';
import { relayFromEnvironment } from './setup/relay.ts';
import { toolFile } from './setup/tool-files.ts';

const root = path.resolve(process.argv[2] ?? 'screenshots');
const dir = await mkdtemp(path.join(tmpdir(), 'eines-shots-'));
const relay = relayFromEnvironment();
const desktop = await Desktop.start(dir);
// A change to green keeps running.
const script = startScript(asked =>
	asked.includes('verd') ? undefined : 'He fet el títol més gran i en negreta.',
);
process.env.CODING_MODEL_SCRIPT = script.name;
const settle = () => new Promise(resolve => setTimeout(resolve, 800));

/** On a device of its own: the look is kept on the device. */
async function screensIn(theme: 'md' | 'ios') {
	const out = path.join(root, theme);
	await mkdir(out, { recursive: true });
	const device = path.join(dir, theme);
	await mkdir(device);

	let app = await App.launch(device, relay, desktop);
	await app.untilPage('welcome-page');
	await app.browser.saveScreenshot(path.join(out, '1-welcome.png'));
	await fillInIdentity(app, 'Marta');
	await app.untilPage('launcher-empty');
	await app.browser.execute(theme => window.appForTests.setTheme(theme), theme);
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
	// Framework7 follows the system's dark mode, whichever it is here.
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
		await simulateVoice(app, { said: 'Hola! Quina eina fem avui?' });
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
		await app.$('share-empty').waitForClickable();
		await shot('9-share-question');
		await chooseToShare(app, 'with-data');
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

const untilAnswers = (app: App, count: number) =>
	app.browser.waitUntil(() =>
		app.browser.execute(
			count =>
				document.querySelectorAll('[data-testid="editor-agent-line"]').length >=
				count,
			count,
		),
	);

try {
	await screensIn('md');
	await screensIn('ios');
} finally {
	script.stop();
	desktop.stop();
}
console.log(`Screenshots are in ${root}`);
