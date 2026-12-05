import assert from 'node:assert/strict';
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, describe, it } from 'node:test';

import { App } from '../setup/app.ts';
import { type Mailbox, startMailbox } from '../setup/mailbox.ts';

/** Syncing goes through the mailbox, which is polled. */
const SYNC_TIMEOUT = 60_000;

interface ToolApiForTests {
	toolIds(): string[];
	call(toolId: string, method: string, args: unknown[]): Promise<unknown>;
	logs(
		toolId: string,
		ref: string,
	): { ops: { type: string; payload: { text: string } }[] }[];
}

declare global {
	interface Window {
		toolApiForTests: ToolApiForTests;
	}
}

async function setUpProfile(app: App, name: string) {
	await app.browser.$('#profile-name').setValue(name);
	await app.$('profile-continue').click();
	await app.page('launcher-page');
}

/** What the long press (a right click on desktop) offers for the tool. */
async function toolAction(app: App, action: 'share' | 'edit' | 'delete') {
	// The WebDriver server's right click sends no contextmenu event, which is
	// what a right click opens the menu with.
	const tile = await app.$('tool-tile');
	await app.browser.execute(
		tile =>
			tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		tile,
	);
	await app.browser.$('.actions-modal.modal-in').waitForDisplayed();
	const buttons = await app.browser.$$(
		'.actions-modal.modal-in .actions-button',
	);
	const index = { share: 0, edit: 1, delete: 2 }[action];
	await buttons[index].click();
}

function dialog(app: App) {
	return app.browser.$('.dialog.modal-in');
}

async function items(app: App): Promise<string[]> {
	return app.browser.execute(async () => {
		const [toolId] = window.toolApiForTests.toolIds();
		const ref = (await window.toolApiForTests.call(toolId, 'topic', [
			'items',
			'',
		])) as string;
		return window.toolApiForTests
			.logs(toolId, ref)
			.flatMap(log => log.ops)
			.filter(op => op.type === 'add-item')
			.map(op => op.payload.text)
			.sort();
	});
}

async function untilItems(
	app: App,
	expected: string[],
	timeout = SYNC_TIMEOUT,
) {
	await app.browser.waitUntil(
		async () => JSON.stringify(await items(app)) === JSON.stringify(expected),
		{ timeout, timeoutMsg: `the tool never showed ${expected.join(', ')}` },
	);
}

async function addItem(app: App, text: string) {
	await app.browser.execute(async text => {
		const [toolId] = window.toolApiForTests.toolIds();
		const ref = await window.toolApiForTests.call(toolId, 'topic', [
			'items',
			'',
		]);
		await window.toolApiForTests.call(toolId, 'createOperation', [
			ref,
			'add-item',
			{ text },
			[],
		]);
	}, text);
}

async function openTool(app: App) {
	await app.$('tool-tile').click();
	await app.page('tool-page');
}

describe('a tool, from creating it to sharing it', () => {
	let dir: string;
	let martasDevice: string;
	let joansDevice: string;
	let mailbox: Mailbox;
	let marta: App | undefined;
	let joan: App | undefined;
	let link: string;

	before(async () => {
		dir = await mkdtemp(path.join(tmpdir(), 'eines-e2e-'));
		martasDevice = path.join(dir, 'marta');
		joansDevice = path.join(dir, 'joan');
		await mkdir(martasDevice);
		await mkdir(joansDevice);
		mailbox = await startMailbox(dir);
		console.log(`Logs and data are in ${dir}`);
	});

	let failed = false;

	/** Each step builds on the last, so after one fails the rest are skipped,
	 * and what each app showed is kept beside the logs. */
	function step(name: string, run: () => Promise<void>) {
		it(name, async t => {
			if (failed) return t.skip('an earlier step failed');
			try {
				await run();
			} catch (error) {
				failed = true;
				for (const [who, app] of [
					['marta', marta],
					['joan', joan],
				] as const) {
					await app?.browser
						.saveScreenshot(path.join(dir, `${who}-at-failure.png`))
						.catch(() => {});
				}
				throw error;
			}
		});
	}

	after(async () => {
		await marta?.quit();
		await joan?.quit();
		mailbox?.stop();
	});

	step('a new person names themselves and gets an empty launcher', async () => {
		marta = await App.launch(martasDevice, mailbox.url);
		await marta.page('profile-page');
		await setUpProfile(marta, 'Marta');
		await marta.$('launcher-empty').waitForDisplayed();
	});

	step('creates a tool from a template', async () => {
		const app = marta!;
		// The test id sits on the Fab's wrapper; a tap lands on its link.
		await app.browser.$('[data-testid="launcher-create"] a').click();
		await app.page('create-page');
		await app.$('create-template-app').click();
		await app.browser.$('#create-name').setValue('Compra');
		await app.$('create-next').click();
		await app.browser.$('#create-purpose').setValue('La llista de la compra');
		await app.$('create-submit').click();
		// This build has no coding model, so the tool stays the template.
		await app.page('obrador-page');
		await app.$('obrador-leave').click();
		await app.page('launcher-page');
		assert.equal((await app.$('tool-tile').getText()).trim(), 'Compra');
	});

	step('keeps what is added in the tool', async () => {
		const app = marta!;
		await openTool(app);
		await addItem(app, 'pomes');
		await untilItems(app, ['pomes'], 10_000);
		await app.$('tool-leave').click();
		await app.page('launcher-page');
	});

	step('shares the tool as a link', async () => {
		const app = marta!;
		await toolAction(app, 'share');
		const text = dialog(app).$('.dialog-text');
		await text.waitForDisplayed({ timeout: 30_000 });
		link = await text.getText();
		assert.match(link, /^https:\/\/einesdebutxaca\.cat\/t\/[0-9a-f]{64}$/);
		await dialog(app).$('.dialog-button').click();
	});

	step('whoever opens the link gets the tool and what is in it', async () => {
		joan = await App.launch(joansDevice, mailbox.url);
		await setUpProfile(joan, 'Joan');
		await joan.quit();
		// As the system passes a link it hands to the app.
		const hash = link.split('/').at(-1);
		joan = await App.launch(joansDevice, mailbox.url, [
			`einesdebutxaca://tool/${hash}`,
		]);
		await joan.page('tool-page', 60_000);
		await untilItems(joan, ['pomes']);
	});

	step('what one adds reaches the other', async () => {
		await openTool(marta!);
		await addItem(joan!, 'pa');
		await untilItems(marta!, ['pa', 'pomes']);
	});

	step('everything is still there after reopening the app', async () => {
		await marta!.quit();
		marta = await App.launch(martasDevice, mailbox.url);
		await marta.page('launcher-page');
		assert.equal((await marta.$('tool-tile').getText()).trim(), 'Compra');
		await openTool(marta);
		await untilItems(marta, ['pa', 'pomes'], 10_000);
		await marta.$('tool-leave').click();
		await marta.page('launcher-page');
	});

	step('a deleted tool stays deleted', async () => {
		await toolAction(marta!, 'delete');
		await dialog(marta!).$$('.dialog-button')[1].click();
		await marta!.$('launcher-empty').waitForDisplayed();
		await marta!.quit();
		marta = await App.launch(martasDevice, mailbox.url);
		await marta.$('launcher-empty').waitForDisplayed();
	});
});
