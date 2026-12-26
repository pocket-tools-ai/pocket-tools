import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { type Answer, simulateGateway } from '../setup/gateway.ts';
import { inToolFrame, inToolWindow, leaveTool } from '../setup/gestures.ts';
import { toolFile, ui } from '../setup/tool-files.ts';

/** The coding agent breaks it another way the first time, so there is
 * something to fix again. */
const BROKEN_ANEW = 'anotherMissingFunction();';

describe('a tool that goes wrong while someone uses it', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let lastAsked = '';

	simulateGateway((asked): Answer => {
		lastAsked = asked;
		const isBrokenAnew = asked.includes('variable: anotherMissingFunction');
		return {
			edit: isBrokenAnew
				? { path: ui('app.js'), old: BROKEN_ANEW, new: '' }
				: { path: ui('app.js'), old: 'missingFunction();', new: BROKEN_ANEW },
			said: isBrokenAnew ? 'Ara sí.' : 'Arreglat.',
		};
	});

	const bar = () => marta.browser.$('.page-current [data-testid="fix-it-bar"]');

	async function saveTheFix(said: string) {
		await marta.untilPage('tool-editor-page');
		await marta.browser.waitUntil(
			async () =>
				(await marta.$('editor-conversation').getText()).includes(said),
			{ timeoutMsg: `the coding agent never said ${said}` },
		);
		// Nothing to talk over it, and the text box to go on from.
		await marta.browser.$('#editor-typed').waitForDisplayed();
		await marta.$('editor-hand-in').waitForClickable();
		await marta.$('editor-hand-in').click();
		await marta.browser.$('.dialog.modal-in').waitForDisplayed();
		await marta.browser.execute(() =>
			[
				...document.querySelectorAll<HTMLElement>(
					'.dialog.modal-in .dialog-button',
				),
			]
				.at(-1)!
				.click(),
		);
	}

	step(
		'says so in its own window, and is fixed from the launcher',
		async () => {
			marta = await devices.launchToInstall(
				'marta',
				toolFile('failing', devices.dir),
			);
			await inToolWindow(marta, async () =>
				assert.equal(await bar().isExisting(), false),
			);
			await inToolFrame(marta, () => marta.browser.$('#fail').click());
			await inToolWindow(marta, async () => {
				await marta.$('fix-it').waitForClickable();
				await marta.$('fix-it').click();
				await bar().waitForExist({ reverse: true });
			});
			await saveTheFix('Arreglat.');
			assert.match(lastAsked, /missingFunction/);
			assert.match(lastAsked, /ui\/app\.js:2/);
			assert.doesNotMatch(lastAsked, /index\.html\?/);
		},
	);

	step(
		'its window shows the new version, and what is wrong with it',
		async () => {
			// It loads again by itself, maybe just as it is tapped.
			const failing = () =>
				inToolFrame(marta, async () => {
					await marta.browser.$('#fail').click();
					return marta.browser.execute(async () =>
						(await (await fetch('./app.js')).text()).includes('another'),
					);
				}).catch(() => false);
			await marta.browser.waitUntil(failing, {
				timeoutMsg: 'the new version never came',
			});
			await marta.browser.waitUntil(
				async () => {
					await failing();
					return inToolWindow(marta, () => bar().isExisting());
				},
				{ timeoutMsg: 'the new version never went wrong' },
			);
			await leaveTool(marta);
		},
	);

	step(
		'in the one window of a phone, it shows fixed on coming back',
		async () => {
			const { browser } = marta;
			await marta.untilPage('launcher-page');
			await browser.execute(async () => {
				const { invoke } = (
					window as unknown as {
						__TAURI_INTERNALS__: {
							invoke(
								command: string,
							): Promise<{ id: string; isIdentityTool: boolean }[]>;
						};
					}
				).__TAURI_INTERNALS__;
				const tools = await invoke('installed_tools');
				const { id } = tools.find(tool => !tool.isIdentityTool)!;
				const view = document.querySelector('.view-main') as unknown as {
					f7View: { router: { navigate(to: string): void } };
				};
				view.f7View.router.navigate(`/tool/${id}/`);
			});
			await marta.untilPage('tool-page');
			const fail = async () => {
				await browser.switchFrame(
					browser.$('.page-current [data-testid="tool-frame"]'),
				);
				await browser.$('#fail').click();
				await browser.switchFrame(null);
			};
			await fail();
			await marta.$('fix-it').waitForClickable();
			await marta.$('fix-it').click();
			await saveTheFix('Ara sí.');
			assert.match(lastAsked, /anotherMissingFunction/);
			await marta.untilPage('tool-page');
			await browser.waitUntil(
				() =>
					browser.execute(
						async () =>
							!(await window.appForTests.toolFile('app.js')).includes('issing'),
					),
				{ timeoutMsg: 'the fix was never saved' },
			);
			await browser.pause(1000);
			await fail();
			await browser.pause(500);
			assert.equal(await bar().isExisting(), false);
		},
	);
});
