import assert from 'node:assert/strict';
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, describe, it } from 'node:test';

import { App } from '../setup/app.ts';
import {
	addItem,
	dialog,
	openTool,
	setUpProfile,
	toolAction,
	topicRef,
	untilTexts,
} from '../setup/flows.ts';
import { type Mailbox, startMailbox } from '../setup/mailbox.ts';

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
		await addItem(app, await topicRef(app, 'items'), 'pomes');
		await untilTexts(app, await topicRef(app, 'items'), ['pomes'], 10_000);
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
		await untilTexts(joan, await topicRef(joan, 'items'), ['pomes']);
	});

	step('what one adds reaches the other', async () => {
		await openTool(marta!);
		await addItem(joan!, await topicRef(joan!, 'items'), 'pa');
		await untilTexts(marta!, await topicRef(marta!, 'items'), ['pa', 'pomes']);
	});

	step('everything is still there after reopening the app', async () => {
		await marta!.quit();
		marta = await App.launch(martasDevice, mailbox.url);
		await marta.page('launcher-page');
		assert.equal((await marta.$('tool-tile').getText()).trim(), 'Compra');
		await openTool(marta);
		await untilTexts(
			marta,
			await topicRef(marta, 'items'),
			['pa', 'pomes'],
			10_000,
		);
		await marta.$('tool-leave').click();
		await marta.page('launcher-page');
	});

	step('a link to a tool the mailbox no longer has says so', async () => {
		await joan!.quit();
		const gone = '0'.repeat(64);
		joan = await App.launch(joansDevice, mailbox.url, [
			`einesdebutxaca://tool/${gone}`,
		]);
		const text = dialog(joan).$('.dialog-text');
		await text.waitForDisplayed({ timeout: 15_000 });
		assert.match(await text.getText(), /expired/);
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
