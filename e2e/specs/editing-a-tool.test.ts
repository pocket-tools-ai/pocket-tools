import assert from 'node:assert/strict';
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, describe, it } from 'node:test';

import { App } from '../setup/app.ts';
import { type CodingModel, startCodingModel } from '../setup/coding-model.ts';
import { type Relay, localRelay } from '../setup/relay.ts';

describe('the tool editor, talked and typed to', () => {
	let dir: string;
	let relay: Relay;
	let model: CodingModel;
	let app: App | undefined;

	before(async () => {
		dir = await mkdtemp(path.join(tmpdir(), 'eines-e2e-'));
		await mkdir(path.join(dir, 'device'));
		relay = localRelay();
		// A change asked for in green keeps running, for it to be stopped.
		model = await startCodingModel(asked =>
			asked.includes('verd') ? undefined : 'De moment no he canviat res.',
		);
		process.env.AGENT_GATEWAY_URL = model.url;
		console.log(`Logs and data are in ${dir}`);
	});

	let failed = false;

	/** Each step builds on the last, so after one fails the rest are skipped,
	 * and what the app showed is kept beside the logs. */
	function step(name: string, run: () => Promise<void>) {
		it(name, async t => {
			if (failed) return t.skip('an earlier step failed');
			try {
				await run();
			} catch (error) {
				failed = true;
				await app?.browser
					.saveScreenshot(path.join(dir, 'at-failure.png'))
					.catch(() => {});
				throw error;
			}
		});
	}

	after(async () => {
		await app?.quit();
		model?.stop();
	});

	const standInVoice = (said: {
		heard?: string;
		said?: string;
		requested?: string;
	}) =>
		app!.browser.execute(
			said => window.toolApiForTests.standInVoice(said),
			said,
		);

	/** The conversation's lines, each as who said it and what. */
	const lines = () =>
		app!.browser.execute(() =>
			[
				...document.querySelectorAll(
					'[data-testid="editor-conversation"] .message',
				),
			].map(line => [
				line.classList.contains('message-sent') ? 'person' : 'agent',
				line.querySelector('.message-text')?.textContent?.trim() ?? '',
			]),
		);

	const untilLines = (expected: string[][]) =>
		app!.browser.waitUntil(
			async () => JSON.stringify(await lines()) === JSON.stringify(expected),
			{
				timeoutMsg: `the conversation never was ${JSON.stringify(expected)}`,
			},
		);

	step('a new tool starts in a live talk, asking which tool', async () => {
		app = await App.launch(path.join(dir, 'device'), relay);
		await app.page('launcher-empty');
		await standInVoice({ said: 'Quina eina fem avui?' });
		await app.$('launcher-make').click();
		await app.page('tool-editor-page');
		await app.$('editor-end-talk').waitForDisplayed();
		await untilLines([['agent', 'Quina eina fem avui?']]);
	});

	step('ending the talk leaves the text box, and what was said', async () => {
		await app!.$('editor-end-talk').click();
		await app!.browser.$('#editor-typed').waitForDisplayed();
		// The voice bar fades out while the text box fades in.
		await app!.$('editor-end-talk').waitForExist({ reverse: true });
		await untilLines([['agent', 'Quina eina fem avui?']]);
	});

	step('the text box takes what is typed', async () => {
		await app!.browser
			.$('#editor-typed')
			.setValue('Una llista de la compra amb preus');
	});

	step('what is sent is answered in the same conversation', async () => {
		await app!.$('editor-send').click();
		await untilLines([
			['agent', 'Quina eina fem avui?'],
			['person', 'Una llista de la compra amb preus'],
			['agent', 'De moment no he canviat res.'],
		]);
		assert.equal(await app!.browser.$('#editor-typed').getValue(), '');
	});

	step('a change asked for by voice runs until it is stopped', async () => {
		await standInVoice({
			heard: 'Fes el fons verd',
			requested: 'Fes el fons verd',
		});
		await app!.$('editor-talk').click();
		// The text bar has a stop of its own, there until it has faded out.
		await app!.browser.$('#editor-typed').waitForExist({ reverse: true });
		// While it runs, the mic is what stops it.
		await app!.$('editor-stop').waitForDisplayed();
		await app!.$('editor-stop').click();
		await app!.$('editor-stop').waitForExist({ reverse: true });
		await untilLines([
			['agent', 'Quina eina fem avui?'],
			['person', 'Una llista de la compra amb preus'],
			['agent', 'De moment no he canviat res.'],
			['person', 'Fes el fons verd'],
			['agent', 'Aturat. No ha canviat res.'],
		]);
	});
});
