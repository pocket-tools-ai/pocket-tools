import { type Server, createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after, before } from 'node:test';
import { gunzipSync } from 'node:zlib';

/** For the spec being described: the app's reports go to a simulated Sentry,
 * which keeps what it is sent. */
export function simulateSentry() {
	const received: string[] = [];
	let server: Server;
	before(async () => {
		server = createServer((request, response) => {
			const chunks: Buffer[] = [];
			request.on('data', chunk => chunks.push(chunk));
			request.on('end', () => {
				received.push(gunzipSync(Buffer.concat(chunks)).toString());
				response.setHeader('content-type', 'application/json');
				response.end('{}');
			});
		});
		await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve));
		const { port } = server.address() as AddressInfo;
		process.env.SENTRY_DSN = `http://key@127.0.0.1:${port}/1`;
	});
	after(() => {
		delete process.env.SENTRY_DSN;
		server.closeAllConnections();
		server.close();
	});
	return { received };
}
