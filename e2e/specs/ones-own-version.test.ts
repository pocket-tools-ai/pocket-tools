import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	ask,
	finishEditing,
	openEditorAtHome,
	untilIdle,
} from '../setup/editor.ts';
import { standInGateway } from '../setup/gateway.ts';
import {
	dialog,
	goBack,
	leaveTool,
	sharedLink,
	toolAction,
	toolText,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { toolFile } from '../setup/tool-files.ts';

describe("someone else's tool with changes of one's own", () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let joan: App;

	const page = 'view/ui/index.html';
	standInGateway(asked => {
		// Joan's agent brings his change onto the version Marta made since.
		if (asked.includes('the person has this tool with changes of their own'))
			return {
				edit: {
					path: page,
					old: '<p>La compra de casa',
					new: '<p>La meva compra de casa',
				},
				said: 'Hi són els dos canvis.',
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

	/** What Joan's manage page says of his own version, if he has one. */
	async function joansOwn() {
		await toolAction(joan, 'manage');
		await joan.page('tool-manage-page');
		const own = joan.$('tool-manage-own');
		const state = (await own.isExisting())
			? await own.getAttribute('data-state')
			: undefined;
		await goBack(joan);
		await joan.page('launcher-page');
		return state;
	}

	step('someone has a tool its author shared', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('shopping-list', devices.dir),
		);
		await leaveTool(marta);
		await marta.page('launcher-page');
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		await leaveTool(joan);
		await joan.page('launcher-page');
		assert.equal(await joansOwn(), undefined);
	});

	step('he changes it just for himself, and has it at once', async () => {
		await openEditorAtHome(joan, () => toolAction(joan, 'edit'));
		await ask(joan, 'Digues que és meva', 'Ara diu que és teva.');
		await finishEditing(joan, 'editor-done', 'Només per a mi');
		await joan.page('launcher-page');
		await joan.browser.waitUntil(
			async () => (await toolText(joan)).includes('La meva compra'),
			{ timeoutMsg: 'his own version never showed' },
		);
		assert.equal(await joansOwn(), 'used');
		assert.match(await toolText(marta), /A shopping list/);
	});

	step('the author changes the same, and his goes on meanwhile', async () => {
		await openEditorAtHome(marta, () => toolAction(marta, 'edit'));
		await ask(marta, 'Digues que és de casa', 'Ara diu que és de casa.');
		await finishEditing(marta, 'editor-done');
		await marta.page('launcher-page');
		await joan.browser.waitUntil(
			async () => {
				// Opening the tool is what takes the new version.
				assert.match(await toolText(joan), /La meva compra/);
				return (await joansOwn()) === 'toCombine';
			},
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the new version never came' },
		);
	});

	step('the coding agent puts both together', async () => {
		await openEditorAtHome(joan, () => toolAction(joan, 'edit'));
		await joan.browser.waitUntil(
			async () =>
				(await joan.$('editor-conversation').getText()).includes(
					'Hi són els dos canvis.',
				),
			{ timeoutMsg: 'the two were never put together' },
		);
		await untilIdle(joan);
		await finishEditing(joan, 'editor-done');
		await joan.page('launcher-page');
		await joan.browser.waitUntil(
			async () => (await toolText(joan)).includes('La meva compra de casa'),
			{ timeoutMsg: 'both together never showed' },
		);
		assert.equal(await joansOwn(), 'used');
	});

	step("he goes back to the author's", async () => {
		await toolAction(joan, 'manage');
		await joan.page('tool-manage-page');
		await joan.browser
			.$('[data-testid="tool-manage-official"] .item-link')
			.click();
		await dialog(joan).$$('.dialog-button')[1].click();
		await joan.$('tool-manage-own').waitForExist({ reverse: true });
		await goBack(joan);
		await joan.page('launcher-page');
		const text = await toolText(joan);
		assert.match(text, /La compra de casa/);
		assert.doesNotMatch(text, /La meva/);
	});
});
