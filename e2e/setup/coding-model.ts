import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';

export interface CodingModel {
	/** Where the app finds it, as its agent gateway. */
	url: string;
	stop(): void;
}

/** A stand-in for the agent gateway's coding model: it answers each request
 * with what `answer` gives for it, in words and without editing anything,
 * or never, for a change that keeps running, when `answer` gives nothing. */
export async function startCodingModel(
	answer: (asked: string) => string | undefined,
): Promise<CodingModel> {
	const server = createServer((request, response) => {
		let body = '';
		request.on('data', chunk => (body += chunk));
		request.on('end', () => {
			const said = answer(body);
			if (said === undefined) return;
			response.setHeader('content-type', 'application/json');
			response.end(
				JSON.stringify({
					content: [{ type: 'text', text: said }],
					stop_reason: 'end_turn',
				}),
			);
		});
	});
	await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve));
	const { port } = server.address() as AddressInfo;
	return {
		url: `http://127.0.0.1:${port}`,
		stop: () => {
			server.closeAllConnections();
			server.close();
		},
	};
}
