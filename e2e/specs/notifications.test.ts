import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { sharedLink } from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { addItem, topicId, untilItemTexts } from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';

describe("a tool's notifications, on the desktop of whoever didn't write", () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let joan: App;
	let list: string;

	/** What the desktop of the person's device was asked to show. */
	async function bodies(person: string): Promise<string[]> {
		return (await devices.desktop(person)).shown.map(shown => shown.body);
	}

	async function untilShown(app: App, person: string, body: string) {
		await app.browser.waitUntil(
			async () => (await bodies(person)).includes(body),
			{
				timeout: SYNC_TIMEOUT,
				timeoutMsg: `${person}'s desktop never showed "${body}"`,
			},
		);
	}

	step('two people share a tool that tells of what is added', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('notifying-list', devices.dir),
		);
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		list = await topicId(marta, 'items');
		// The fixture's page follows no topic of its own: as the tool would.
		await topicId(joan, 'items');
		// Someone with the tool in front of them is told nothing; its node
		// runs only while it is open, so Joan leaves it open behind.
		await joan.focusLauncher();
	});

	step("what one adds shows on the other's desktop", async () => {
		await addItem(marta, list, 'llet');
		await untilShown(joan, 'joan', 'llet');
		const shown = (await devices.desktop('joan')).shown.find(
			shown => shown.body === 'llet',
		);
		assert.equal(
			shown?.summary,
			'Compra',
			"titled as the tool's notification says",
		);
	});

	step('nobody is told of what they wrote themselves', async () => {
		assert.deepEqual(await bodies('marta'), []);
	});

	step('each operation shows once, however it arrives', async () => {
		// Peers and the relay both bring "llet": once "ous", added after,
		// shows, "llet" has come every way it was going to.
		await addItem(marta, list, 'ous');
		await untilShown(joan, 'joan', 'ous');
		await untilItemTexts(marta, list, ['llet', 'ous']);
		assert.deepEqual((await bodies('joan')).sort(), ['llet', 'ous']);
	});

	step(
		'with the tool in front, only what opens elsewhere in it shows',
		async () => {
			await joan.focusTool('Compra avisadora');
			// Bread opens the tool's start, where Joan is; cheese a page of its
			// own. Once cheese shows, bread has come too.
			await addItem(marta, list, 'pa');
			await addItem(marta, list, 'formatge');
			await untilShown(joan, 'joan', 'formatge');
			await untilItemTexts(joan, list, ['formatge', 'llet', 'ous', 'pa']);
			assert.deepEqual((await bodies('joan')).sort(), [
				'formatge',
				'llet',
				'ous',
			]);
		},
	);
});
