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

describe('a tool that sends HTTP requests', () => {
	const received = simulateInternet();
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

	step(
		'can send none by itself, nor to a domain it does not list',
		async () => {
			marta = await devices.launchToInstall(
				'marta',
				toolFile('connecting', devices.dir),
			);
			await tap('ownFile');
			await untilAnswered(/^200 "meu"$/);
			await tap('sneak');
			await untilAnswered(/^failed: blocked/);
			await tap('unlisted');
			await untilAnswered(/^failed: .*httpRequestDomains/);
			assert.deepEqual(received, []);
		},
	);

	step('never sends one it gave up on while the person decided', async () => {
		await tap('abandon');
		await untilAnswered(/^failed/);
		await answerInToolWindow(marta, 'permission-allow-once');
		await leaveTool(marta);
		await openTool(marta);
		assert.deepEqual(received, []);
	});

	step(
		'sends a POST once the person lets it, as the tool made it',
		async () => {
			await tap('publish');
			await inToolWindow(marta, async () => {
				const question = marta.browser.$('.dialog.modal-in');
				await question.waitForDisplayed();
				assert.match(await question.getText(), /songs\.example\.net/);
				const icon = question.$('img');
				await marta.browser.waitUntil(
					async () =>
						(await icon.getAttribute('src'))?.startsWith(
							'data:image/svg+xml;base64,',
						),
					{ timeoutMsg: "it never showed the domain's own icon" },
				);
			});
			assert.deepEqual(received, [], 'it was sent before they said anything');
			await answerInToolWindow(marta, 'permission-allow');
			await untilAnswered(/^201 from songs\.example\.net$/);
			assert.deepEqual(received, [
				{
					domain: 'songs.example.net',
					method: 'POST',
					url: '/songs?lang=ca',
					contentType: 'application/json',
					authorization: 'Bearer meva',
					body: '{"title":"Cançó"}',
				},
			]);
		},
	);

	step('asks for each domain, one after another, saying what for', async () => {
		await tap('search');
		// Either may be asked about first, and the next question comes at once.
		const questions: string[] = [];
		await inToolWindow(marta, async () => {
			const isNew = async () => {
				const question = marta.browser.$('.dialog.modal-in');
				if (!(await question.isExisting())) return false;
				const text = await question.getText();
				if (!text.includes('example') || questions.includes(text)) return false;
				questions.push(text);
				return true;
			};
			while (questions.length < 2) {
				await marta.browser.waitUntil(isNew, {
					timeoutMsg: `it only asked ${questions.length} times`,
				});
				const button = questions.at(-1)!.includes('lyrics')
					? 'permission-refuse'
					: 'permission-allow';
				const answer = marta.browser.$(
					`.dialog.modal-in [data-testid="${button}"]`,
				);
				await answer.waitForClickable();
				await answer.click();
			}
		});
		const [chords, lyrics] = questions.toSorted();
		assert.match(chords, /Trobar els acords\s*chords\.example\.org/);
		assert.match(lyrics, /Trobar la lletra\s*lyrics\.example\.com/);
		await untilAnswered(/^200 from chords\.example\.org \| refused$/);
	});

	step('remembers what they said once the tool is closed', async () => {
		await leaveTool(marta);
		await openTool(marta);
		await tap('publish');
		await untilAnswered(/^201 from songs\.example\.net$/);
		await tap('search');
		await untilAnswered(/^200 from chords\.example\.org \| refused$/);
		assert.ok(received.every(({ domain }) => domain !== 'lyrics.example.com'));
	});

	step('connects where they let it later, in its permissions', async () => {
		await leaveTool(marta);
		await toolAction(marta, 'permissions');
		await marta.untilPage('tool-permissions-page');
		const lyrics = marta.browser.$(
			'//*[@data-testid="tool-permissions-http-request-domain"][contains(., "lyrics.example.com")]//*[contains(@class, "toggle")][.//input]',
		);
		assert.equal(await lyrics.$('input').isSelected(), false);
		await lyrics.click();
		await marta.browser.waitUntil(() => lyrics.$('input').isSelected());
		await goBack(marta);
		await marta.untilPage('launcher-page');
		await openTool(marta);
		await tap('search');
		await untilAnswered(
			/^200 from chords\.example\.org \| 200 from lyrics\.example\.com$/,
		);
	});
});
