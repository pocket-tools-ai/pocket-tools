import { describe } from 'node:test';

import { type App, UI_TIMEOUT } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { inTool, sharedLink } from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { templateFile } from '../setup/tool-files.ts';

// The other specs call the tool API from outside a tool that shows nothing.
// This one touches the screen of the tool a new one starts as.
describe('the app template, used by two people', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let joan: App;

	/** Waits until what `selector` finds in the tool reads as `expected`. */
	async function untilShown(
		app: App,
		selector: string,
		expected: (text: string) => boolean,
		timeout = UI_TIMEOUT,
	) {
		await inTool(app, () =>
			app.browser.waitUntil(
				async () => {
					const found = app.browser.$(selector);
					return (await found.isExisting()) && expected(await found.getText());
				},
				{ timeout, timeoutMsg: `the tool never showed it in ${selector}` },
			),
		);
	}

	/** Framework7's router ignores taps until a move between pages ends. */
	async function untilSettled(app: App) {
		await app.browser.waitUntil(
			() =>
				app.browser.execute(
					() => !document.querySelector('[class*="router-transition"]'),
				),
			{ timeoutMsg: 'the tool never stopped moving between pages' },
		);
	}

	step('it installs and opens on an empty list', async () => {
		marta = await devices.launchToInstall(
			'marta',
			templateFile('app', devices.dir),
		);
		await untilShown(marta, '#empty', text => text.includes('buida'));
	});

	step('what is typed in its form shows in the list', async () => {
		await inTool(marta, async () => {
			await marta.browser.$('#add-button').click();
			const text = marta.browser.$('#item-popup.modal-in #item-text');
			await text.waitForDisplayed();
			await text.setValue('pomes');
			await marta.browser.$('#item-save').click();
		});
		await untilShown(marta, '#items', text => text.includes('pomes'));
		await untilShown(marta, '#items', text => text.includes('Ho has afegit tu'));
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

	step('a comment written on its own page reaches the list of the other', async () => {
		await inTool(joan, async () => {
			await joan.browser.$('#items .comments-link').click();
			await joan.browser.$('#add-comment').waitForDisplayed();
			await untilSettled(joan);
			await joan.browser.$('#add-comment').click();
			const comment = joan.browser.$('.dialog.modal-in input.dialog-input');
			await comment.waitForDisplayed();
			await comment.setValue('que siguin madures');
			await joan.browser.$$('.dialog.modal-in .dialog-button')[1].click();
		});
		await untilShown(joan, '#comments', text =>
			text.includes('que siguin madures'),
		);
		// The count is a topic of its own, found while the list shows.
		await untilShown(
			marta,
			'#items .badge',
			text => text.trim() === '1',
			SYNC_TIMEOUT,
		);
	});

	step('ticking it shows for both', async () => {
		await inTool(marta, () =>
			marta.browser.$('#items .item-checkbox .icon-checkbox').click(),
		);
		await inTool(joan, async () => {
			await joan.browser.$('.page-current .link.back').click();
			await joan.browser.$('#items').waitForDisplayed();
			await joan.browser.waitUntil(
				() => joan.browser.$('#items input[type="checkbox"]').isSelected(),
				{ timeout: SYNC_TIMEOUT, timeoutMsg: 'the tick never arrived' },
			);
		});
	});
});
