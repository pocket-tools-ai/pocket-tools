import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import {
	needsScriptedModel,
	simulateCodingModel,
} from '../setup/coding-model.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { endTalk, simulateVoice, typedBox } from '../setup/editor.ts';

describe('the tool editor, talked and typed to', () => {
	const { launch, step } = temporaryDevices(needsScriptedModel);
	let app: App;

	// Matched whole: the editor's instructions say "verdict".
	simulateCodingModel(asked =>
		asked.includes('Fes el fons verd')
			? undefined
			: 'De moment no he canviat res.',
	);

	const lines = () =>
		app.browser.execute(() =>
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
		app.browser.waitUntil(
			async () => JSON.stringify(await lines()) === JSON.stringify(expected),
			{
				timeoutMsg: `the conversation never was ${JSON.stringify(expected)}`,
			},
		);

	step('a new tool starts in a live talk, asking which tool', async () => {
		app = await launch('marta');
		await app.untilPage('launcher-empty');
		await simulateVoice(app, { said: 'Hola! Quina eina fem avui?' });
		await app.$('launcher-make').click();
		await app.untilPage('tool-editor-page');
		await app.$('editor-end-talk').waitForDisplayed();
		await untilLines([['agent', 'Hola! Quina eina fem avui?']]);
	});

	step('ending the talk leaves the text box, and what was said', async () => {
		await endTalk(app);
		// The voice bar fades out while the text box fades in.
		await app.$('editor-end-talk').waitForExist({ reverse: true });
		await untilLines([['agent', 'Hola! Quina eina fem avui?']]);
	});

	step('the text box takes what is typed', async () => {
		await typedBox(app).setValue('Una llista de la compra amb preus');
	});

	step('what is sent is answered in the same conversation', async () => {
		await app.$('editor-send').click();
		await untilLines([
			['agent', 'Hola! Quina eina fem avui?'],
			['person', 'Una llista de la compra amb preus'],
			['agent', 'De moment no he canviat res.'],
		]);
		assert.equal(await typedBox(app).getValue(), '');
	});

	step('a change asked for by voice runs until it is stopped', async () => {
		await simulateVoice(app, {
			heard: 'Fes el fons verd',
			requested: 'Fes el fons verd',
		});
		await app.$('editor-talk').click();
		// The text bar has a stop of its own, there until it has faded out.
		await typedBox(app).waitForExist({ reverse: true });
		await app.$('editor-stop').waitForDisplayed();
		await app.$('editor-pause').click();
		await app.$('editor-go-on').waitForDisplayed();
		// The change goes on while the talk is paused.
		assert.ok(await app.$('editor-stop').isDisplayed());
		await app.$('editor-go-on').click();
		await app.$('editor-pause').waitForDisplayed();
		await app.$('editor-stop').click();
		await app.$('editor-stop').waitForDisplayed({ reverse: true });
		await untilLines([
			['agent', 'Hola! Quina eina fem avui?'],
			['person', 'Una llista de la compra amb preus'],
			['agent', 'De moment no he canviat res.'],
			['person', 'Fes el fons verd'],
			['agent', 'Aturat. No ha canviat res.'],
		]);
	});
});
