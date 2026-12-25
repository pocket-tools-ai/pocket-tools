import { type ServerResponse, createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after, before } from 'node:test';

export interface Gateway {
	/** Where the app finds it. */
	url: string;
	stop(): void;
}

/** What whoever comes with a session has: `renews` in milliseconds since
 * the epoch, none without a plan. */
export interface Credits {
	left: number;
	renews: number | null;
}

/** What the simulated gateway does for a request: answers in words, after replacing
 * `old` with `new` in the draft's file at `path` if it is given an edit. */
export type Answer = string | { edit: FileEdit; said: string };

export interface FileEdit {
	path: string;
	old: string;
	new: string;
}

function event(response: ServerResponse, type: string, data: object) {
	const said = JSON.stringify({ type, ...data });
	response.write(`event: ${type}\ndata: ${said}\n\n`);
}

/** One block of an answer, streamed as the Messages API streams it. */
function streamed(
	response: ServerResponse,
	block: { type: 'text'; text: string } | { type: 'tool_use'; input: FileEdit },
) {
	response.writeHead(200, { 'content-type': 'text/event-stream' });
	event(response, 'message_start', {
		message: {
			id: 'simulated',
			type: 'message',
			role: 'assistant',
			content: [],
			stop_reason: null,
			usage: { input_tokens: 1, output_tokens: 1 },
		},
	});
	const [began, delta] =
		block.type === 'text'
			? [
					{ type: 'text', text: '' },
					{ type: 'text_delta', text: block.text },
				]
			: [
					{
						type: 'tool_use',
						id: 'simulated-edit',
						name: 'edit_file',
						input: {},
					},
					{
						type: 'input_json_delta',
						partial_json: JSON.stringify(block.input),
					},
				];
	event(response, 'content_block_start', { index: 0, content_block: began });
	event(response, 'content_block_delta', { index: 0, delta });
	event(response, 'content_block_stop', { index: 0 });
	const stop_reason = block.type === 'text' ? 'end_turn' : 'tool_use';
	event(response, 'message_delta', {
		delta: { stop_reason },
		usage: { output_tokens: 1 },
	});
	event(response, 'message_stop', {});
	response.end();
}

/** A simulated agent gateway. Its coding model answers at the
 * Messages API's own path, streaming: each request with what `answer` gives
 * for it, or never, for a change that keeps running, when `answer` gives
 * nothing. An answer with an edit first asks the editor to make it, as the
 * real model does with `edit_file`, and answers in words once the editor
 * says it is done. Whoever comes with a session has `credits` left; anyone
 * else is signed out. */
export async function startGateway(
	answer: (asked: string) => Answer | undefined,
	{ credits = { left: 40, renews: null } }: { credits?: Credits } = {},
): Promise<Gateway> {
	const server = createServer((request, response) => {
		if (request.url === '/credits') {
			response.setHeader('content-type', 'application/json');
			if (!request.headers.authorization) {
				response.statusCode = 401;
				return response.end(JSON.stringify({ error: 'sign in first' }));
			}
			return response.end(JSON.stringify(credits));
		}
		let body = '';
		request.on('data', chunk => (body += chunk));
		request.on('end', () => {
			const answered = answer(body);
			if (answered === undefined) return;
			const edited = body.includes('"tool_result"');
			streamed(
				response,
				typeof answered === 'string'
					? { type: 'text', text: answered }
					: edited
						? { type: 'text', text: answered.said }
						: { type: 'tool_use', input: answered.edit },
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

/** For the spec being described: the app finds the simulated one as its agent
 * gateway from the spec's start to its end. */
export function simulateGateway(
	answer: (asked: string) => Answer | undefined,
	options?: { credits?: Credits },
) {
	let gateway: Gateway | undefined;
	before(async () => {
		gateway = await startGateway(answer, options);
		process.env.AGENT_GATEWAY_URL = gateway.url;
	});
	after(() => gateway?.stop());
}
