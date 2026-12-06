import assert from 'node:assert/strict';
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, describe, it } from 'node:test';

import { App } from '../setup/app.ts';
import {
	type FixtureServer,
	addItem,
	agreeToInstall,
	dialog,
	openTool,
	serveFixtures,
	setUpProfile,
	toolAction,
	toolFile,
	topicRef,
	untilTexts,
} from '../setup/flows.ts';
import { type Mailbox, startMailbox } from '../setup/mailbox.ts';

describe('a tool, from its link to everyone using it', () => {
	let dir: string;
	let martasDevice: string;
	let joansDevice: string;
	let mailbox: Mailbox;
	let fixtures: FixtureServer;
	let marta: App | undefined;
	let joan: App | undefined;

	before(async () => {
		dir = await mkdtemp(path.join(tmpdir(), 'eines-e2e-'));
		martasDevice = path.join(dir, 'marta');
		joansDevice = path.join(dir, 'joan');
		await mkdir(martasDevice);
		await mkdir(joansDevice);
		mailbox = await startMailbox(dir);
		fixtures = await serveFixtures();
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
		fixtures?.stop();
	});

	/** As a person adds a tool on a desktop: + and the link from its QR code. */
	async function addByLink(app: App, link: string) {
		// The test id sits on the Fab's wrapper; a tap lands on its link.
		await app.browser.$('[data-testid="launcher-add"] a').click();
		// Earlier dialogs may still be fading out.
		const open = '.dialog.modal-in:not(.modal-out)';
		const input = app.browser.$(`${open} input`);
		await input.waitForDisplayed();
		await input.setValue(link);
		await app.browser.$$(`${open} .dialog-button`)[1].click();
	}

	step('a new person names themselves and gets an empty launcher', async () => {
		marta = await App.launch(martasDevice, mailbox.url);
		await marta.page('profile-page');
		await setUpProfile(marta, 'Marta');
		await marta.page('launcher-empty');
	});

	step('adds a tool from its link', async () => {
		await addByLink(marta!, fixtures.linkTo('shopping-list'));
		await agreeToInstall(marta!);
		await marta!.page('tool-page', 30_000);
		await marta!.$('tool-leave').click();
		await marta!.page('launcher-page');
		assert.equal((await marta!.$('tool-tile').getText()).trim(), 'Compra');
	});

	step('keeps what is added in the tool', async () => {
		await openTool(marta!);
		await addItem(marta!, await topicRef(marta!, 'items'), 'pomes');
		await untilTexts(
			marta!,
			await topicRef(marta!, 'items'),
			['pomes'],
			10_000,
		);
		await marta!.$('tool-leave').click();
		await marta!.page('launcher-page');
	});

	step('someone else opening the same link sees what is in it', async () => {
		joan = await App.launch(joansDevice, mailbox.url);
		await setUpProfile(joan, 'Joan');
		await joan.quit();
		// As the system passes a link it hands to the app.
		joan = await App.launch(joansDevice, mailbox.url, [
			fixtures.linkTo('shopping-list'),
		]);
		await agreeToInstall(joan);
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

	step(
		'a link to something that is not a working tool is refused',
		async () => {
			await addByLink(marta!, fixtures.linkTo('broken-list'));
			// The paste dialog is still fading out when the refusal opens.
			await marta!.browser.waitUntil(
				() =>
					marta!.browser.execute(() =>
						[
							...document.querySelectorAll('.dialog.modal-in .dialog-text'),
						].some(text => text.textContent?.includes('not a working tool')),
					),
				{ timeout: 15_000, timeoutMsg: 'the link was never refused' },
			);
			await marta!.browser
				.$('.dialog.modal-in:not(.modal-out) .dialog-button')
				.click();
			assert.equal(
				(await marta!.browser.$$('[data-testid="tool-tile"]')).length,
				1,
			);
		},
	);

	step('a deleted tool stays deleted', async () => {
		await toolAction(marta!, 'delete');
		await dialog(marta!).$$('.dialog-button')[1].click();
		await marta!.page('launcher-empty');
		await marta!.quit();
		marta = await App.launch(martasDevice, mailbox.url);
		await marta.page('launcher-empty');
	});

	step('a tool file opened with the app is installed', async () => {
		await marta!.quit();
		// As the system passes a file it opens with the app.
		marta = await App.launch(martasDevice, mailbox.url, [
			toolFile('shopping-list', dir),
		]);
		await agreeToInstall(marta);
		await marta.page('tool-page', 30_000);
		await marta.$('tool-leave').click();
		await marta.page('launcher-page');
		assert.equal((await marta.$('tool-tile').getText()).trim(), 'Compra');
	});
});
