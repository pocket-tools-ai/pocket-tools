import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import {
	answerInToolWindow,
	dialog,
	inToolFrame,
	installToolFile,
	leaveTool,
	toolAction,
	untilToolShown,
	untilToolText,
} from '../setup/gestures.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('a clone', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;

	const untilText = (selector: string, expected: string) =>
		untilToolText(
			marta,
			selector,
			text => text === expected,
			`${selector} never said ${expected}`,
		);

	async function openClone() {
		await marta.browser
			.$('//*[@data-testid="tool-tile"][contains(., "La còpia")]')
			.click();
		await untilToolShown(marta);
	}

	step('is made of a tool that has something', async () => {
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-empty');
		await installToolFile(marta, toolFile('importing-list', devices.dir));
		await untilText('#cloned-from', 'cap');
		await inToolFrame(marta, () => marta.browser.$('#add').click());
		await untilText('#items', 'Hi ha: pa');
		await leaveTool(marta);
		await toolAction(marta, 'clone');
		await dialog(marta).waitForDisplayed();
		await dialog(marta).$('input').setValue('La còpia');
		await dialog(marta).$$('.dialog-button')[1].click();
	});

	step('imports it from the original once the person lets it', async () => {
		await openClone();
		await untilText('#cloned-from', 'una altra');
		await answerInToolWindow(marta, 'permission-allow');
		await untilText('#items', 'Hi ha: pa');
	});

	step('imports nothing the next time it opens', async () => {
		await leaveTool(marta);
		await openClone();
		await untilText('#cloned-from', 'cap');
		await untilText('#items', 'Hi ha: pa');
	});
});
