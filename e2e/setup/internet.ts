import { type Server, createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after, before } from 'node:test';

export interface ReceivedHttpRequest {
	domain: string;
	method: string;
	url: string;
	contentType?: string;
	authorization?: string;
	body: string;
}

const HOME_PAGE = '<link rel="icon" href="/icon.svg" />';
const ICON =
	'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><rect width="1" height="1" fill="tomato" /></svg>';

/** A server of this test's stands for every domain that the tools of the apps
 * it launches send HTTP requests to: the apps inherit its environment. */
export function simulateInternet() {
	const received: ReceivedHttpRequest[] = [];
	let server: Server;
	before(async () => {
		server = createServer(async (request, response) => {
			const chunks: Buffer[] = [];
			for await (const chunk of request) chunks.push(chunk);
			const domain = String(request.headers['x-domain']);
			// What the app asks for by itself, for the question.
			if (request.url === '/') return response.end(HOME_PAGE);
			if (request.url === '/icon.svg') return response.end(ICON);
			received.push({
				domain,
				method: request.method!,
				url: request.url!,
				contentType: request.headers['content-type'],
				authorization: request.headers.authorization,
				body: Buffer.concat(chunks).toString(),
			});
			response.statusCode = request.method === 'POST' ? 201 : 200;
			response.end(`from ${domain}`);
		});
		await new Promise<void>(resolve =>
			server.listen(0, '127.0.0.1', () => resolve()),
		);
		const { port } = server.address() as AddressInfo;
		process.env.HTTP_REQUESTS_TEST_SERVER = `127.0.0.1:${port}`;
	});
	after(() => {
		server.close();
		server.closeAllConnections();
	});
	return received;
}
