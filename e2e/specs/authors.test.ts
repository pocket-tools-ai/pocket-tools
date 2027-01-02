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
	renameInEditor,
	untilIdle,
} from '../setup/editor.ts';
import {
	dialog,
	goBack,
	leaveTool,
	sharedLink,
	toolAction,
	toolText,
} from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { toolFile, ui } from '../setup/tool-files.ts';

describe('a tool with several authors, from asking to be one to merging what two publish at once', () => {
	const devices = temporaryDevices(needsScriptedModel);
	const { step } = devices;
	let marta: App;
	let joan: App;

	simulateCodingModel(asked =>
		asked.includes('Saluda en català')
			? {
					edit: {
						path: ui('index.html'),
						old: '<p>A shopping list',
						new: '<p>Una llista de la compra',
					},
					said: 'Ara saluda en català.',
				}
			: "D'acord.",
	);

	const tileName = async (app: App) =>
		(await app.$('tool-tile').$('.name').getText()).trim();

	async function relaunch(person: string) {
		const again = await devices.launch(person);
		await again.untilPage('launcher-page');
		return again;
	}

	/** The app looks for what is new only for a moment each time it is shown. */
	async function untilHeard(
		app: App,
		hasArrived: () => Promise<boolean>,
		timeoutMsg: string,
	) {
		await app.browser.waitUntil(
			async () => {
				await app.browser.execute(() => {
					document.dispatchEvent(new Event('visibilitychange'));
				});
				return hasArrived();
			},
			{ timeout: SYNC_TIMEOUT, timeoutMsg },
		);
	}

	const showsAuthors = async (app: App, count: number) =>
		(await app.browser.$$('[data-testid="authors-author"]').length) === count;

	step('someone gets a tool from whoever made it', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('shopping-list', devices.dir),
		);
		await leaveTool(marta);
		await marta.untilPage('launcher-page');
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		await leaveTool(joan);
		await joan.untilPage('launcher-page');
	});

	step('he asks to be an author, by his name', async () => {
		await toolAction(joan, 'authors');
		await joan.untilPage('authors-page');
		await joan.browser.waitUntil(() => showsAuthors(joan, 1), {
			timeoutMsg: 'the authors never showed',
		});
		await joan.browser.$('[data-testid="authors-ask"] .item-link').click();
		await dialog(joan).waitForDisplayed();
		assert.match(await dialog(joan).getText(), /joan/);
		await dialog(joan).$$('.dialog-button')[1].click();
		await joan.$('authors-waiting').waitForDisplayed();
	});

	step('she is notified, and accepts him among the authors', async () => {
		const badge = () => marta.$('home-notifications-badge');
		await untilHeard(
			marta,
			() => badge().isExisting(),
			'his request never arrived',
		);
		await marta.browser.waitUntil(
			async () =>
				(await devices.desktop('marta')).shown.some(({ body }) =>
					body.startsWith('joan '),
				),
			{ timeoutMsg: 'her desktop never told of his request' },
		);
		await marta.$('home-tab-notifications').click();
		await marta.untilPage('notifications-tab');
		const request = marta.$('notifications-author-request');
		await request.waitForDisplayed();
		assert.match(await request.getText(), /joan/);
		await request.$('.item-link').click();
		await marta.untilPage('authors-page');
		await marta.$('author-request-accept').click();
		await marta.$('author-request').waitForExist({ reverse: true });
		await goBack(marta);
		await marta.$('notifications-empty').waitForDisplayed();
		await marta.$('home-tab-tools').click();
		await marta.untilPage('tools-tab');
	});

	step('he sees both of them are authors now', async () => {
		await untilHeard(
			joan,
			() => showsAuthors(joan, 2),
			'he never heard that he was accepted',
		);
		await joan.$('authors-leave').waitForDisplayed();
		await goBack(joan);
		await joan.untilPage('launcher-page');
	});

	step('each publishes a version without having the other one', async () => {
		// Never both at once: on one computer they reach each other without the
		// relay.
		await devices.quit('marta');
		await openEditorAtHome(joan, () => toolAction(joan, 'edit'));
		await ask(joan, 'Saluda en català', 'Ara saluda en català.');
		await finishEditing(joan, 'editor-hand-in');
		await joan.untilPage('launcher-page');
		await joan.browser.waitUntil(
			async () => /Una llista de la compra/.test(await toolText(joan)),
			{ timeoutMsg: 'his edit was never published' },
		);
		await devices.quit('joan');

		marta = await devices.launchOffline('marta');
		await marta.untilPage('launcher-page');
		await openEditorAtHome(marta, () => toolAction(marta, 'edit'));
		await renameInEditor(marta, 'Compra de la setmana');
		await finishEditing(marta, 'editor-hand-in');
		await marta.untilPage('launcher-page');
		await marta.browser.waitUntil(
			async () => (await tileName(marta)) === 'Compra de la setmana',
			{ timeoutMsg: 'her edit was never published' },
		);
	});

	step('both are told there are two versions to merge', async () => {
		marta = await relaunch('marta');
		joan = await relaunch('joan');
		for (const app of [marta, joan])
			await untilHeard(
				app,
				() => app.$('tool-tile-to-merge').isExisting(),
				'an author was never told of the other version',
			);
		// Each one goes on with theirs.
		assert.equal(await tileName(marta), 'Compra de la setmana');
	});

	step('tapping it opens the editor on both, and one merges them', async () => {
		await openEditorAtHome(marta, () => marta.$('tool-tile').click());
		await untilIdle(marta);
		await finishEditing(marta, 'editor-hand-in');
		await marta.untilPage('launcher-page');
		await marta.$('tool-tile-to-merge').waitForExist({ reverse: true });
		assert.equal(await tileName(marta), 'Compra de la setmana');
		assert.match(await toolText(marta), /Una llista de la compra/);
	});

	step('the other one gets what both had', async () => {
		await untilHeard(
			joan,
			async () => !(await joan.$('tool-tile-to-merge').isExisting()),
			'the merged version never arrived',
		);
		await joan.browser.waitUntil(
			async () => {
				assert.match(await toolText(joan), /Una llista de la compra/);
				return (await tileName(joan)) === 'Compra de la setmana';
			},
			{ timeout: SYNC_TIMEOUT, timeoutMsg: 'he never moved to it' },
		);
	});
});
