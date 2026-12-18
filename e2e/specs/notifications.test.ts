import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { leaveTool, sharedLink } from '../setup/gestures.ts';
import { SYNC_TIMEOUT } from '../setup/relay.ts';
import { addItem, topicRef, untilTexts } from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';

type Shown = {
	toolId: string;
	notification: { title: string; body: string; route?: string };
};

describe("a tool's notifications, as others write", () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let joan: App;
	let list: string;

	/** What the person's app has shown as notifications, as an e2e build
	 * writes it beside the device's data. */
	async function shown(person: string): Promise<Shown[]> {
		const file = path.join(devices.dir, person, 'notifications-shown.jsonl');
		const lines = await readFile(file, 'utf8').catch(() => '');
		return lines
			.split('\n')
			.filter(line => line)
			.map(line => JSON.parse(line) as Shown);
	}

	async function untilShown(person: string, body: string) {
		await (person === 'marta' ? marta : joan).browser.waitUntil(
			async () =>
				(await shown(person)).some(shown => shown.notification.body === body),
			{
				timeout: SYNC_TIMEOUT,
				timeoutMsg: `${person} was never told of "${body}"`,
			},
		);
	}

	step('two people share a tool that tells of what is added', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('notifying-list', devices.dir),
		);
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
		list = await topicRef(marta, 'items');
		// Someone with the tool in front of them is told nothing.
		await leaveTool(joan);
	});

	step('what one adds shows on the other device, at once', async () => {
		await addItem(marta, list, 'llet');
		await untilShown('joan', 'llet');
		const [told] = await shown('joan');
		assert.equal(told.notification.title, 'Compra');
		assert.equal(
			told.notification.route,
			'/llista',
			'opens where the tool says',
		);
	});

	step('nobody is told of what they wrote themselves', async () => {
		assert.deepEqual(await shown('marta'), []);
	});

	step('each operation shows once, however it arrives', async () => {
		// Peers and the relay both bring "llet"; once "ous", added after,
		// shows, "llet" has come every way it was going to.
		await addItem(marta, list, 'ous');
		await untilShown('joan', 'ous');
		await untilTexts(marta, list, ['llet', 'ous']);
		const bodies = (await shown('joan')).map(shown => shown.notification.body);
		assert.deepEqual(bodies.sort(), ['llet', 'ous']);
	});
});
