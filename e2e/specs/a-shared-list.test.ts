import { describe } from 'node:test';

import { type App, UI_TIMEOUT, untilRouterSettled } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { inToolFrame, sharedLink } from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { sharedListFile } from '../setup/tool-files.ts';

// The other specs call the tool API. This one touches the tool's screen.
for (let round = 1; round <= 20; round += 1)
describe(`a shared list, used by two people ${round} ${process.env.PART}`, () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let joan: App;

	async function untilShown(
		app: App,
		selector: string,
		expected: (text: string) => boolean,
		timeout = UI_TIMEOUT,
	) {
		await inToolFrame(app, () =>
			app.browser.waitUntil(
				async () => {
					const found = app.browser.$(selector);
					return (await found.isExisting()) && expected(await found.getText());
				},
				{ timeout, timeoutMsg: `the tool never showed it in ${selector}` },
			),
		);
	}

	step('it installs and opens on an empty list', async () => {
		marta = await devices.launchToInstall('marta', sharedListFile(devices.dir));
		await untilShown(marta, '#empty', text => text.includes('buida'));
	});

	step('what is typed in its form shows in the list', async () => {
		await inToolFrame(marta, async () => {
			await marta.browser.$('#add-button').click();
			const text = marta.browser.$('#item-popup.modal-in #item-text');
			await text.waitForDisplayed();
			await text.setValue('pomes');
			await marta.browser.$('#item-save').click();
		});
		await untilShown(marta, '#items', text => text.includes('pomes'));
		await untilShown(marta, '#items', text =>
			text.includes('Ho has afegit tu'),
		);
	});

	step('someone else with the tool sees it', async () => {
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		await untilShown(
			joan,
			'#items',
			text => text.includes('pomes'),
			SYNC_TIMEOUT,
		);
	});

	step(
		'a comment written on its own page reaches the list of the other',
		async () => {
			await inToolFrame(joan, async () => {
				await joan.browser.$('#items .comments-link').click();
				await joan.browser.$('#add-comment').waitForDisplayed();
				await untilRouterSettled(joan.browser);
				await joan.browser.$('#add-comment').click();
				const comment = joan.browser.$('.dialog.modal-in input.dialog-input');
				await comment.waitForDisplayed();
				await comment.setValue('que siguin madures');
				await joan.browser.$$('.dialog.modal-in .dialog-button')[1].click();
			});
			await untilShown(joan, '#comments', text =>
				text.includes('que siguin madures'),
			).catch(async error => {
				await inToolFrame(joan, async () => {
					const state = await joan.browser.execute(() => ({
						dialogs: [...document.querySelectorAll('.dialog')].map(d => d.className + ' ' + d.textContent + ' ' + (d.querySelector('input')?.value ?? '')),
						toasts: [...document.querySelectorAll('.toast')].map(d => d.className + ' ' + d.textContent),
						comments: [...document.querySelectorAll('#comments')].map(d => d.textContent),
						pages: [...document.querySelectorAll('.page')].map(d => d.className + ' ' + d.dataset.name),
						trace: (window as any).__trace.slice(-60),
					}));
					console.log('LOST COMMENT ' + JSON.stringify(state, null, 1));
				});
				throw error;
			});
			// The count is a topic of its own, found while the list shows.
			await untilShown(
				marta,
				'#items .badge',
				text => text.trim() === '1',
				SYNC_TIMEOUT,
			);
		},
	);

	step('ticking it shows for both', async () => {
		await inToolFrame(marta, () =>
			marta.browser.$('#items .item-checkbox .icon-checkbox').click(),
		);
		await inToolFrame(joan, async () => {
			await joan.browser.$('.page-current .link.back').click();
			await joan.browser.$('#items').waitForDisplayed();
			await joan.browser.waitUntil(
				() => joan.browser.$('#items input[type="checkbox"]').isSelected(),
				{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the tick never arrived' },
			);
		});
	});
});
