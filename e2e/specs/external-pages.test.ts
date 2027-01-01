import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	answerInToolWindow,
	goBack,
	inToolFrame,
	inToolWindow,
	leaveTool,
	openTool,
	toolAction,
	untilToolText,
} from '../setup/gestures.ts';
import { simulateInternet } from '../setup/internet.ts';
import { toolFile } from '../setup/tool-files.ts';

const SONG = { url: '/pages/song?start=3&loop=1', width: 320, height: 180 };
const ANOTHER = { url: '/pages/another', width: 320, height: 180 };

describe('a tool that shows a page of another domain in an iframe', () => {
	const { received, pagesAsked, pagesShown } = simulateInternet();
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const tap = (button: string) =>
		inToolFrame(marta, () => marta.browser.$(`#${button}`).click());

	const untilAnswered = (expected: RegExp) =>
		untilToolText(
			marta,
			'#answer',
			text => expected.test(text),
			`it never said ${expected}`,
		);

	const untilShown = async (expected: object[]) => {
		await marta.browser.waitUntil(
			async () => pagesShown.length >= expected.length,
			{
				timeout: 20_000,
				timeoutMsg: `the iframe showed only ${JSON.stringify(pagesShown)}, of ${JSON.stringify(pagesAsked)} asked for`,
			},
		);
		assert.deepEqual(pagesShown, expected);
	};

	step('can show none of a domain it does not list', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('framing', devices.dir),
		);
		await tap('unlisted');
		await untilAnswered(/^refused: .*externalDomains/);
		assert.deepEqual(pagesAsked, []);
	});

	step('shows none the tool took back while they decided', async () => {
		await tap('abandon');
		await untilAnswered(/^taken back$/);
		await answerInToolWindow(marta, 'permission-allow-once');
		// By the time this is answered, the page would have been asked for.
		await tap('request');
		await untilAnswered(/^from videos\.example\.org$/);
		assert.deepEqual(pagesAsked, []);
		await leaveTool(marta);
		await openTool(marta);
	});

	step('loads it in the iframe once the person lets it', async () => {
		await tap('song');
		await inToolWindow(marta, async () => {
			const question = marta.browser.$('.dialog.modal-in');
			await question.waitForDisplayed();
			assert.match(
				await question.getText(),
				/Veure els vídeos de les cançons\s*videos\.example\.org/,
			);
		});
		assert.deepEqual(pagesAsked, [], 'it loaded before they said anything');
		await answerInToolWindow(marta, 'permission-allow');
		await untilShown([SONG]);
	});

	step('shows another in the same iframe without asking again', async () => {
		await tap('another');
		await untilShown([SONG, ANOTHER]);
	});

	step('sends requests to the same domain without asking again', async () => {
		await tap('request');
		await untilAnswered(/^from videos\.example\.org$/);
		assert.equal(received.length, 2);
	});

	step('remembers what they said once the tool is closed', async () => {
		await leaveTool(marta);
		await openTool(marta);
		await tap('song');
		await untilShown([SONG, ANOTHER, SONG]);
	});

	step('shows none once they take it back in its permissions', async () => {
		await leaveTool(marta);
		await toolAction(marta, 'permissions');
		await marta.untilPage('tool-permissions-page');
		const videos = marta.browser.$(
			'//*[@data-testid="tool-permissions-external-domain"]//*[contains(@class, "toggle")][.//input]',
		);
		assert.equal(await videos.$('input').isSelected(), true);
		await videos.click();
		await marta.browser.waitUntil(
			async () => !(await videos.$('input').isSelected()),
		);
		await goBack(marta);
		await marta.untilPage('launcher-page');
		await openTool(marta);
		const askedBefore = pagesAsked.length;
		await tap('song');
		await untilAnswered(/^refused: .*does not let/);
		assert.equal(pagesAsked.length, askedBefore);
	});
});
