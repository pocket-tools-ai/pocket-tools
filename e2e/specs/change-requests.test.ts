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
	endTalk,
	finishEditing,
	openEditorAtHome,
	simulateVoice,
	untilIdle,
} from '../setup/editor.ts';
import {
	goBack,
	leaveTool,
	sharedLink,
	toolAction,
	toolText,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { toolFile, ui } from '../setup/tool-files.ts';

const DESCRIBED = "Canvia el nom de l'eina i la salutació.";
const TITLED = 'Salutació en català';
const SUMMED_UP = 'Saluda en català, amb un altre nom.';

describe('a change someone asks the author for, from editing to everyone having it', () => {
	const devices = temporaryDevices(needsScriptedModel);
	const { step } = devices;
	/** The author: the first to install it. */
	let marta: App;
	let joan: App;

	simulateCodingModel(asked => {
		if (asked.includes('is about to propose what they changed'))
			return `${TITLED}\n\n${SUMMED_UP}`;
		if (asked.includes('asks you, its author, to take in a change'))
			return DESCRIBED;
		if (asked.includes('Saluda en català'))
			return {
				edit: {
					path: ui('index.html'),
					old: '<p>A shopping list',
					new: '<p>Una llista de la compra',
				},
				said: 'Ara saluda en català.',
			};
		if (asked.includes('Afegeix un peu'))
			return {
				edit: {
					path: ui('index.html'),
					old: '</body>',
					new: '<footer>Fet a casa</footer></body>',
				},
				said: 'Hi he posat un peu.',
			};
		return "D'acord.";
	});

	const relaunch = async (person: string) => {
		const again = await devices.launch(person);
		await again.untilPage('launcher-page');
		return again;
	};

	/** The app looks for change requests only for a moment each time it is shown. */
	const comeBack = (app: App) =>
		app.browser.execute(() => {
			document.dispatchEvent(new Event('visibilitychange'));
		});

	// The name alone: a change request's badge is on the same tile.
	const tileName = async (app: App) =>
		(await app.$('tool-tile').$('.name').getText()).trim();

	// The requests are a tab of Home, beside the tools.
	async function showTools(app: App) {
		await app.$('home-tab-tools').click();
		await app.untilPage('tools-tab');
	}

	// An item is tapped on its link, and opens the request's sheet.
	async function showRequest(app: App) {
		await app.browser.$('[data-testid="requests-request"] .item-link').click();
		const sheet = app.$('change-request-sheet');
		await sheet.waitForDisplayed();
		return sheet;
	}

	async function reviewRequest(app: App) {
		const sheet = await showRequest(app);
		await sheet.$('[data-testid="change-request-sheet-action"]').click();
	}

	/** In a talk: nothing else renames it in the editor. */
	async function rename(app: App, name: string) {
		await simulateVoice(app, { named: name });
		await app.$('editor-talk').click();
		await app.browser.waitUntil(
			async () =>
				(await app.browser.execute(() => window.appForTests.lastNamed())) ===
				name,
			{ timeoutMsg: `the tool was never called ${name}` },
		);
		await endTalk(app);
	}

	async function suggest(edit: (app: App) => Promise<void>) {
		await openEditorAtHome(joan, () => toolAction(joan, 'edit'));
		await edit(joan);
		await finishEditing(joan, 'editor-hand-in', 'Proposa el canvi');
		await joan.untilPage('launcher-page');
	}

	async function martaOpensChangeRequests() {
		marta = await relaunch('marta');
		await marta.browser.waitUntil(
			async () => {
				await comeBack(marta);
				return (
					(await marta.$('home-requests-badge').isExisting()) &&
					(await marta.$('home-requests-badge').getText()).trim() === '1'
				);
			},
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the request never arrived' },
		);
		await marta.$('home-tab-requests').click();
		await marta.untilPage('requests-tab');
	}

	async function joansRequestState() {
		await comeBack(joan);
		await toolAction(joan, 'manage');
		await joan.untilPage('tool-manage-page');
		const state = await joan
			.$('tool-manage-my-request')
			.getAttribute('data-state');
		await goBack(joan);
		await joan.untilPage('launcher-page');
		return state;
	}

	// What he proposes runs for him at once, as his customization.
	async function joanHasCustomization() {
		await toolAction(joan, 'manage');
		await joan.untilPage('tool-manage-page');
		const has = await joan.$('tool-manage-customization').isExisting();
		await goBack(joan);
		await joan.untilPage('launcher-page');
		return has;
	}

	step('the author installs a tool, which makes it theirs', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('shopping-list', devices.dir),
		);
		await leaveTool(marta);
		await marta.untilPage('launcher-page');
	});

	step('someone else installs it from the author', async () => {
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		await leaveTool(joan);
		await joan.untilPage('launcher-page');
	});

	step(
		'his edit runs for him at once, and is proposed to the author',
		async () => {
			await suggest(async app => {
				await rename(app, 'Compra de la setmana');
				await ask(app, 'Saluda en català', 'Ara saluda en català.');
			});
			// It is handed in once the editor is gone, the request first.
			await joan.browser.waitUntil(
				async () => (await tileName(joan)) === 'Compra de la setmana',
				{ timeoutMsg: 'his edit never ran for him' },
			);
			assert.equal(await joansRequestState(), 'waiting');
			assert.ok(await joanHasCustomization());
		},
	);

	step(
		'the author hears of it, and finds it among the changes proposed to her tools',
		async () => {
			await martaOpensChangeRequests();
			const requests = await marta.browser.$$(
				'[data-testid="requests-request"]',
			);
			assert.equal(requests.length, 1);
			// Named in the words its sender's agent wrote as it was sent.
			await marta.browser.waitUntil(
				async () => (await requests[0].getText()).includes(TITLED),
				{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the change never arrived' },
			);
			assert.ok(!(await requests[0].getText()).includes(SUMMED_UP));
		},
	);

	step(
		"tapping it shows what it does, and reviewing it shows the change in the editor, as the author's agent describes it",
		async () => {
			const sheet = await showRequest(marta);
			assert.match(await sheet.getText(), new RegExp(SUMMED_UP));
			await openEditorAtHome(marta, () =>
				sheet.$('[data-testid="change-request-sheet-action"]').click(),
			);
			await marta.browser.waitUntil(
				async () =>
					(await marta.$('editor-conversation').getText()).includes(DESCRIBED),
				{ timeoutMsg: 'the change request was never described' },
			);
		},
	);

	step('accepting it publishes it, and the tab has nothing left', async () => {
		await untilIdle(marta);
		await finishEditing(marta, 'editor-accept');
		await marta.untilPage('requests-tab');
		await marta.$('requests-empty').waitForDisplayed();
		await showTools(marta);
		// The tools are read again apart from the requests, maybe after them.
		await marta.browser.waitUntil(
			async () => (await tileName(marta)) === 'Compra de la setmana',
			{ timeoutMsg: 'the accepted name never showed' },
		);
		assert.ok(!(await marta.$('home-requests-badge').isExisting()));
	});

	step('the person who asked gets it', async () => {
		joan = await relaunch('joan');
		await joan.browser.waitUntil(
			async () => (await joansRequestState()) === 'accepted',
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the acceptance never came' },
		);
		// Opening the tool takes the new version, which has all of his
		// customization: then there is none.
		await joan.browser.waitUntil(
			async () => {
				await toolText(joan);
				return !(await joanHasCustomization());
			},
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the new version never came' },
		);
		assert.match(await toolText(joan), /Una llista de la compra/);
		assert.equal(await tileName(joan), 'Compra de la setmana');
	});

	step(
		'a request made before the author changed the tool keeps their change',
		async () => {
			await suggest(app => ask(app, 'Afegeix un peu', 'Hi he posat un peu.'));
			await openEditorAtHome(marta, () => toolAction(marta, 'edit'));
			await rename(marta, 'Compra i sopar');
			await finishEditing(marta, 'editor-hand-in');
			await marta.untilPage('launcher-page');
			// She must not be relaunched while it publishes.
			await marta.browser.waitUntil(
				async () => (await tileName(marta)) === 'Compra i sopar',
				{ timeoutMsg: 'her edit was never published' },
			);

			await martaOpensChangeRequests();
			const request = marta.$('requests-request');
			assert.equal(await request.getAttribute('data-behind-main'), 'true');
			await openEditorAtHome(marta, () => reviewRequest(marta));
			await untilIdle(marta);
			await finishEditing(marta, 'editor-accept');
			await marta.untilPage('requests-tab');
			await showTools(marta);

			assert.equal(await tileName(marta), 'Compra i sopar');
			const text = await toolText(marta);
			assert.match(text, /Una llista de la compra/);
			assert.match(text, /Fet a casa/);
		},
	);

	step(
		'declining closes it, and the person who asked sees so and keeps it',
		async () => {
			await suggest(app => rename(app, 'Res'));
			await martaOpensChangeRequests();
			await openEditorAtHome(marta, () => reviewRequest(marta));
			await untilIdle(marta);
			await finishEditing(marta, 'editor-decline');
			await marta.untilPage('requests-tab');
			await marta.$('requests-empty').waitForDisplayed();

			joan = await relaunch('joan');
			await joan.browser.waitUntil(
				async () => (await joansRequestState()) === 'declined',
				{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the decline never came' },
			);
			assert.equal(await tileName(joan), 'Res');
		},
	);
});
