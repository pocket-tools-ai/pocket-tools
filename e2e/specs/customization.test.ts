import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import {
	needsScriptedModel,
	simulateCodingModel,
} from '../setup/coding-model.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	ask,
	finishEditing,
	openEditorAtHome,
	simulateVoice,
	untilIdle,
} from '../setup/editor.ts';
import {
	dialog,
	goBack,
	leaveTool,
	sharedLink,
	toolAction,
	toolText,
	untilToolShown,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { toolFile, ui } from '../setup/tool-files.ts';

const MERGED = 'Hi són els dos canvis.';

describe("someone else's tool customized, as its author's versions come", () => {
	const devices = temporaryDevices(needsScriptedModel);
	const { step } = devices;
	let marta: App;
	let joan: App;

	const page = ui('index.html');
	simulateCodingModel(asked => {
		// Joan's agent merges his change onto the version Marta made since.
		if (asked.includes('the person changed this tool for themselves'))
			return {
				edit: {
					path: page,
					old: '<p>La compra de casa',
					new: '<p>La meva compra de casa',
				},
				said: MERGED,
			};
		if (asked.includes('Digues que és meva'))
			return {
				edit: {
					path: page,
					old: '<p>A shopping list',
					new: '<p>La meva compra',
				},
				said: 'Ara diu que és teva.',
			};
		if (asked.includes('Digues que és de casa'))
			return {
				edit: {
					path: page,
					old: '<p>A shopping list',
					new: '<p>La compra de casa',
				},
				said: 'Ara diu que és de casa.',
			};
		return "D'acord.";
	});

	/** What Joan's manage page says of his customization, if he has one. */
	async function joansCustomization() {
		await toolAction(joan, 'manage');
		await joan.untilPage('tool-manage-page');
		const customization = joan.$('tool-manage-customization');
		const state = (await customization.isExisting())
			? await customization.getAttribute('data-state')
			: undefined;
		await goBack(joan);
		await joan.untilPage('launcher-page');
		return state;
	}

	const hasBadge = (app: App) => app.$('tool-tile-diverged').isExisting();

	step('someone has a tool its author shared', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('shopping-list', devices.dir),
		);
		await leaveTool(marta);
		await marta.untilPage('launcher-page');
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		await leaveTool(joan);
		await joan.untilPage('launcher-page');
		assert.equal(await joansCustomization(), undefined);
	});

	step('he changes it just for himself, and has it at once', async () => {
		await openEditorAtHome(joan, () => toolAction(joan, 'edit'));
		await ask(joan, 'Digues que és meva', 'Ara diu que és teva.');
		await finishEditing(joan, 'editor-hand-in', 'Només per a mi');
		await joan.untilPage('launcher-page');
		await joan.browser.waitUntil(
			async () => (await toolText(joan)).includes('La meva compra'),
			{ timeoutMsg: 'his customization never showed' },
		);
		assert.equal(await joansCustomization(), 'applied');
		assert.match(await toolText(marta), /A shopping list/);
	});

	step(
		'the author changes the same, and her version runs for him with a badge',
		async () => {
			await openEditorAtHome(marta, () => toolAction(marta, 'edit'));
			await ask(marta, 'Digues que és de casa', 'Ara diu que és de casa.');
			await finishEditing(marta, 'editor-hand-in');
			await marta.untilPage('launcher-page');
			// Opening the tool is what takes the new version. Once it diverged, a
			// tap opens the editor instead, so this stops at the first that shows it,
			// or at the badge, if it diverged just after the tool was left.
			await joan.browser.waitUntil(
				async () =>
					(await hasBadge(joan)) ||
					(await toolText(joan)).includes('La compra de casa'),
				{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the new version never came' },
			);
			// A tap that came as it diverged opens the editor to merge: left as it is.
			// Quitting asks first only once the merge changed the draft.
			const editor = '.page-current[data-testid="tool-editor-page"]';
			const launcher =
				'.page-current[data-testid="launcher-page"], .page-current [data-testid="launcher-page"]';
			if (await joan.browser.$(editor).isExisting()) {
				await untilIdle(joan);
				await joan.$('editor-quit').click();
				await joan.browser.waitUntil(
					async () =>
						(await dialog(joan).isDisplayed()) ||
						(await joan.browser.$(launcher).isExisting()),
					{ timeoutMsg: 'quitting the merge did nothing' },
				);
				if (await dialog(joan).isDisplayed())
					await dialog(joan).$$('.dialog-button')[1].click();
				await joan.untilPage('launcher-page');
			}
			await joan.$('tool-tile-diverged').waitForExist();
			const running = await joan.browser.execute(() =>
				window.appForTests.toolFile('index.html'),
			);
			assert.match(running, /La compra de casa/);
			assert.equal(await joansCustomization(), 'diverged');
		},
	);

	step(
		'opening it again merges the two in the editor, and then shows it',
		async () => {
			await simulateVoice(joan, { said: 'Hola! Què hi vols canviar?' });
			await joan.$('tool-tile').click();
			await joan.untilPage('tool-editor-page');
			await joan.browser.waitUntil(
				async () =>
					(await joan.$('editor-conversation').getText()).includes(MERGED),
				{ timeoutMsg: 'the two were never merged' },
			);
			await untilIdle(joan);
			await finishEditing(joan, 'editor-hand-in');
			await untilToolShown(joan);
			await leaveTool(joan);
			await joan.untilPage('launcher-page');
			assert.match(await toolText(joan), /La meva compra de casa/);
			assert.ok(!(await hasBadge(joan)));
			assert.equal(await joansCustomization(), 'applied');
		},
	);

	step("he goes back to the author's version", async () => {
		await toolAction(joan, 'manage');
		await joan.untilPage('tool-manage-page');
		await joan.browser
			.$('[data-testid="tool-manage-remove-customization"] .item-link')
			.click();
		await dialog(joan).$$('.dialog-button')[1].click();
		await joan.$('tool-manage-customization').waitForExist({ reverse: true });
		await goBack(joan);
		await joan.untilPage('launcher-page');
		const text = await toolText(joan);
		assert.match(text, /La compra de casa/);
		assert.doesNotMatch(text, /La meva/);
	});
});
