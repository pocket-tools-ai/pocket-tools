import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';

export interface CodingModel {
	/** Where the app finds it, as its agent gateway. */
	url: string;
	stop(): void;
}

/** What the stand-in does for a request: answers in words, after replacing
 * `old` with `new` in the draft's file at `path` if it is given an edit. */
export type Answer = string | { edit: FileEdit; said: string };

export interface FileEdit {
	path: string;
	old: string;
	new: string;
}

/** A stand-in for the agent gateway's coding model: it answers each request
 * with what `answer` gives for it, or never, for a change that keeps
 * running, when `answer` gives nothing. An answer with an edit first asks the
 * editor to make it, as the real model does with `edit_file`, and answers in
 * words once the editor says it is done. */
export async function startCodingModel(
	answer: (asked: string) => Answer | undefined,
): Promise<CodingModel> {
	const server = createServer((request, response) => {
		let body = '';
		request.on('data', chunk => (body += chunk));
		request.on('end', () => {
			const answered = answer(body);
			if (answered === undefined) return;
			const edited = body.includes('"tool_result"');
			const content =
				typeof answered === 'string'
					? [{ type: 'text', text: answered }]
					: edited
						? [{ type: 'text', text: answered.said }]
						: [
								{
									type: 'tool_use',
									id: 'stand-in-edit',
									name: 'edit_file',
									input: answered.edit,
								},
							];
			response.setHeader('content-type', 'application/json');
			response.end(
				JSON.stringify({
					content,
					stop_reason: content[0].type === 'tool_use' ? 'tool_use' : 'end_turn',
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
