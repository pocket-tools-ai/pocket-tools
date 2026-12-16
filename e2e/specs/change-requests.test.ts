import assert from 'node:assert/strict';
import { after, before, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { type CodingModel, startCodingModel } from '../setup/coding-model.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	dialog,
	goBack,
	leaveTool,
	openTool,
	sharedLink,
	toolAction,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { toolFile } from '../setup/tool-files.ts';

/** What the stand-in coding agent tells the author a change request does. */
const DESCRIBED = "Canvia el nom de l'eina i la salutació.";

describe('a change someone asks the author for, from editing to everyone having it', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let model: CodingModel;
	/** The tool's author: the first to install it. */
	let marta: App;
	let joan: App;

	before(async () => {
		model = await startCodingModel(asked => {
			// The author's coding agent says what a request does, from its files.
			if (asked.includes('asks you, its author, to take in a change'))
				return DESCRIBED;
			if (asked.includes('Saluda en català'))
				return {
					edit: {
						path: 'index.html',
						old: '<p>A shopping list',
						new: '<p>Una llista de la compra',
					},
					said: 'Ara saluda en català.',
				};
			if (asked.includes('Afegeix un peu'))
				return {
					edit: {
						path: 'index.html',
						old: '</body>',
						new: '<footer>Fet a casa</footer></body>',
					},
					said: 'Hi he posat un peu.',
				};
			return "D'acord.";
		});
		process.env.AGENT_GATEWAY_URL = model.url;
	});

	after(() => model?.stop());

	const relaunch = async (person: string) => {
		const again = await devices.launch(person);
		await again.page('launcher-page');
		return again;
	};

	// The name alone: a change request's badge is on the same tile.
	const tileName = async (app: App) =>
		(await app.$('tool-tile').$('.name').getText()).trim();

	/** The page of the app's only tool, as the version it runs has it. */
	async function toolText(app: App): Promise<string> {
		// Opening it moves it to the newest version that arrived.
		await openTool(app);
		await leaveTool(app);
		return app.browser.execute(() =>
			window.toolApiForTests.toolFile('index.html'),
		);
	}

	// An item is tapped on its link, as a menu item is.
	const tapRequest = (app: App) =>
		app.browser.$('[data-testid="change-request"] .item-link').click();

	/** Opens the editor by `opening` it, which starts a live talk, and ends
	 * the talk to type. */
	async function openEditorAtHome(app: App, opening: () => Promise<void>) {
		await app.browser.execute(
			said => window.toolApiForTests.standInVoice(said),
			{ said: 'Hola! Què hi vols canviar?' },
		);
		await opening();
		await app.page('tool-editor-page');
		await app.$('editor-end-talk').click();
		await typed(app).waitForDisplayed();
	}

	// Framework7's own text box, which takes an id and no test id.
	const typed = (app: App) => app.browser.$('#editor-typed');

	/** Until the editor waits on nothing: a change request opens with the
	 * coding agent introducing it, and the buttons that end editing wait
	 * for that. */
	async function untilIdle(app: App) {
		await app.browser.waitUntil(
			() =>
				app.browser.execute(
					() =>
						!document.querySelector('.page-current .message.awaiting') &&
						!document.querySelector(
							'.page-current [data-testid^="editor-"][aria-disabled="true"]',
						),
				),
			{ timeoutMsg: 'the editor never stopped working' },
		);
	}

	/** Says the tool is called `name`, in a talk, as nothing else renames it
	 * in the editor, and goes back to typing. */
	async function rename(app: App, name: string) {
		await app.browser.execute(
			named => window.toolApiForTests.standInVoice({ named }),
			name,
		);
		await app.$('editor-talk').click();
		await app.browser.waitUntil(
			async () =>
				(await app.browser.execute(() =>
					window.toolApiForTests.lastNamed(),
				)) === name,
			{ timeoutMsg: `the tool was never called ${name}` },
		);
		await app.$('editor-end-talk').click();
		await typed(app).waitForDisplayed();
	}

	/** Taps the bottom right button that ends editing, and says yes to it. */
	async function finishEditing(app: App, testId: string) {
		await app.$(testId).click();
		await dialog(app).$$('.dialog-button')[1].click();
	}

	/** Types a change and waits for the editor to answer it, and to be done
	 * with it. */
	async function ask(app: App, change: string, answer: string) {
		await typed(app).setValue(change);
		await app.$('editor-send').click();
		await app.browser.waitUntil(
			async () =>
				(await app.$('editor-conversation').getText()).includes(answer),
			{ timeoutMsg: `the editor never answered ${answer}` },
		);
		// The answer shows while what it changed is still being checked.
		await untilIdle(app);
	}

	/** Joan edits the tool and sends what he did to the author. */
	async function suggest(edit: (app: App) => Promise<void>) {
		await openEditorAtHome(joan, () => toolAction(joan, 'edit'));
		await edit(joan);
		assert.equal(
			await joan.$('editor-done').getAttribute('aria-label'),
			'Proposa el canvi',
		);
		await finishEditing(joan, 'editor-done');
		await joan.page('launcher-page');
	}

	/** Marta's app starts, hears of the request on its own, and she opens
	 * the tool's change requests page from its menu. */
	async function martaOpensChangeRequests() {
		marta = await relaunch('marta');
		await marta.browser.waitUntil(
			async () =>
				(await marta.$('tool-tile-badge').isExisting()) &&
				(await marta.$('tool-tile-badge').getText()).trim() === '1',
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the request never arrived' },
		);
		await toolAction(marta, 'manage');
		await marta.page('tool-manage-page');
	}

	/** What the tool's manage page says of the suggestion Joan made. */
	async function joansRequestState() {
		await toolAction(joan, 'manage');
		await joan.page('tool-manage-page');
		const state = await joan
			.$('tool-manage-my-request')
			.getAttribute('data-state');
		await goBack(joan);
		await joan.page('launcher-page');
		return state;
	}

	step('the author installs a tool, which makes it theirs', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('shopping-list', devices.dir),
		);
		await leaveTool(marta);
		await marta.page('launcher-page');
	});

	step('someone else installs it from the author', async () => {
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		await leaveTool(joan);
		await joan.page('launcher-page');
	});

	step(
		'his edit is suggested to the author, and changes nothing for him yet',
		async () => {
			await suggest(async app => {
				await rename(app, 'Compra de la setmana');
				await ask(app, 'Saluda en català', 'Ara saluda en català.');
			});
			assert.equal(await tileName(joan), 'Compra');
			assert.equal(await joansRequestState(), 'waiting');
		},
	);

	step(
		'the author hears of it, and finds it on the change requests page',
		async () => {
			await martaOpensChangeRequests();
			const requests = await marta.browser.$$('[data-testid="change-request"]');
			assert.equal(requests.length, 1);
			// What it touches, once it is here, never what whoever asked says of it.
			await marta.browser.waitUntil(
				async () => /index\.html/.test(await requests[0].getText()),
				{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the change never arrived' },
			);
			const item = await requests[0].getText();
			assert.match(item, /manifest\.json/);
			assert.doesNotMatch(item, /Ara saluda en català/);
		},
	);

	step(
		"opening it shows the change in the editor, as the author's agent describes it",
		async () => {
			await openEditorAtHome(marta, () => tapRequest(marta));
			await marta.browser.waitUntil(
				async () =>
					(await marta.$('editor-conversation').getText()).includes(DESCRIBED),
				{ timeoutMsg: 'the change request was never described' },
			);
		},
	);

	step('accepting it publishes it, and the page has nothing left', async () => {
		await untilIdle(marta);
		await finishEditing(marta, 'editor-accept');
		await marta.page('tool-manage-page');
		await marta.$('change-requests-empty').waitForDisplayed();
		await goBack(marta);
		await marta.page('launcher-page');
		assert.equal(await tileName(marta), 'Compra de la setmana');
		assert.ok(!(await marta.$('tool-tile-badge').isExisting()));
	});

	step('the person who asked gets it', async () => {
		joan = await relaunch('joan');
		await joan.browser.waitUntil(
			async () => (await joansRequestState()) === 'accepted',
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the acceptance never came' },
		);
		await joan.browser.waitUntil(
			async () => (await toolText(joan)).includes('Una llista de la compra'),
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the new version never came' },
		);
		assert.equal(await tileName(joan), 'Compra de la setmana');
	});

	step(
		'a request made before the author changed the tool keeps their change',
		async () => {
			await suggest(app => ask(app, 'Afegeix un peu', 'Hi he posat un peu.'));
			// Meanwhile the author changes the tool herself.
			await openEditorAtHome(marta, () => toolAction(marta, 'edit'));
			await rename(marta, 'Compra i sopar');
			await finishEditing(marta, 'editor-done');
			await marta.page('launcher-page');
			// Published once the tile says so: she is not to be relaunched
			// while it publishes.
			await marta.browser.waitUntil(
				async () => (await tileName(marta)) === 'Compra i sopar',
				{ timeoutMsg: 'her edit was never published' },
			);

			await martaOpensChangeRequests();
			const request = marta.$('change-request');
			assert.equal(await request.getAttribute('data-outdated'), 'true');
			await openEditorAtHome(marta, () => tapRequest(marta));
			await untilIdle(marta);
			// The draft is the request on the newest version: her name stays, as
			// the tile says once it is accepted.
			await finishEditing(marta, 'editor-accept');
			await marta.page('tool-manage-page');
			await goBack(marta);
			await marta.page('launcher-page');

			assert.equal(await tileName(marta), 'Compra i sopar');
			const text = await toolText(marta);
			assert.match(text, /Una llista de la compra/);
			assert.match(text, /Fet a casa/);
		},
	);

	step('declining closes it, and the person who asked sees so', async () => {
		await suggest(app => rename(app, 'Res'));
		await martaOpensChangeRequests();
		await openEditorAtHome(marta, () => tapRequest(marta));
		await untilIdle(marta);
		await marta.$('editor-decline').click();
		await marta.page('tool-manage-page');
		await marta.$('change-requests-empty').waitForDisplayed();

		joan = await relaunch('joan');
		await joan.browser.waitUntil(
			async () => (await joansRequestState()) === 'declined',
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the decline never came' },
		);
		assert.notEqual(await tileName(joan), 'Res');
	});
});
