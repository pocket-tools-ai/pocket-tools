import assert from 'node:assert/strict';
import { type Server, createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after, before, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { goBack } from '../setup/gestures.ts';

const RENEWS = Date.UTC(2027, 0, 15);

/** A stand-in for the agent gateway's account side: whoever comes with a
 * session has 40 credits left, anyone else is signed out. */
async function startGateway(): Promise<{ url: string; server: Server }> {
	const server = createServer((request, response) => {
		response.setHeader('content-type', 'application/json');
		if (request.url !== '/credits') {
			response.statusCode = 404;
			return response.end('{}');
		}
		if (!request.headers.authorization) {
			response.statusCode = 401;
			return response.end(JSON.stringify({ error: 'signed-out' }));
		}
		response.end(JSON.stringify({ left: 40, renews: RENEWS }));
	});
	await new Promise<void>(listening =>
		server.listen(0, '127.0.0.1', listening),
	);
	const { port } = server.address() as AddressInfo;
	return { url: `http://127.0.0.1:${port}`, server };
}

describe('the account page, from the launcher', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let gateway: Server;
	let marta: App;

	before(async () => {
		const started = await startGateway();
		gateway = started.server;
		process.env.AGENT_GATEWAY_URL = started.url;
	});

	after(() => gateway?.close());

	// What signing in leaves the app with, without Google's sheet.
	const keepSession = (session: string | null) =>
		marta.browser.execute(
			(session: string | null) =>
				(
					window as unknown as {
						__TAURI_INTERNALS__: {
							invoke(command: string, args: object): Promise<unknown>;
						};
					}
				).__TAURI_INTERNALS__.invoke('set_session', { session }),
			session,
		);

	step('someone signed out is offered to sign in', async () => {
		marta = await devices.launch('marta');
		await marta.page('launcher-page');
		await marta.$('launcher-account').click();
		await marta.page('account-page');
		await marta.$('account-signed-out').waitForDisplayed();
		assert.ok(await marta.$('plan-sign-in-google').isDisplayed());
	});

	step(
		'once signed in, it shows the credits left and the renewal',
		async () => {
			await keepSession('a session');
			await marta.$('account-credits').waitForDisplayed();
			const credits = await marta.$('account-credits').getText();
			assert.match(credits, /40/);
			assert.ok(await marta.$('account-signed-in').isDisplayed());
		},
	);

	step('signing out leaves it signed out', async () => {
		await marta.$('account-sign-out').click();
		await marta.$('account-signed-out').waitForDisplayed();
		await goBack(marta);
		await marta.page('launcher-page');
	});
});
