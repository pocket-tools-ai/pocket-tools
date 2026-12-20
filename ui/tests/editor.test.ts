// The tool editor's conversation and its coding agent's loop, against a
// stand-in for the agent gateway that speaks the Messages API's stream, and
// an app the test stands in for: what is said as a request runs, ends, is
// stopped, or is refused for want of a plan; that a change is done only
// once it passes the check; and what the model is sent.
import type { UIMessage } from '@tanstack/ai';
import assert from 'node:assert/strict';
import { type ServerResponse, createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after, beforeEach, test } from 'node:test';

import { type Asked, type JsonValue, commands } from '../src/lib/bindings.ts';
import { Access } from '../src/lib/editor/access.svelte.ts';
import {
	MAX_TURNS,
	forTheModel,
	stepOf,
} from '../src/lib/editor/coding-agent.ts';
import { Conversation } from '../src/lib/editor/conversation.svelte.ts';
import { m } from '../src/lib/paraglide/messages.js';
import { queryClient } from '../src/lib/queries/client.ts';
import { editorQueries } from '../src/lib/queries/editor.ts';

/** What the stand-in model does with one call. */
type Answer =
	| { says: string }
	| { asks: string; input: object }
	/** Searches the web, as the provider does within the call, then says. */
	| { searches: string; says: string }
	| { refuses: number }
	/** Begins to answer, and never goes on. */
	| 'holds';

interface Call {
	body: any;
	hungUp: boolean;
}

const gateway = {
	answers: [] as Answer[],
	calls: [] as Call[],
	/** Called with each call, before it is answered. */
	until: Promise.resolve(),
};

function event(res: ServerResponse, type: string, data: object) {
	res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`);
}

function streamed(
	res: ServerResponse,
	answer: Exclude<Answer, 'holds' | { refuses: number }>,
) {
	res.writeHead(200, { 'content-type': 'text/event-stream' });
	event(res, 'message_start', {
		message: {
			id: 'msg',
			type: 'message',
			role: 'assistant',
			content: [],
			stop_reason: null,
			usage: { input_tokens: 10, output_tokens: 1 },
		},
	});
	if ('searches' in answer) {
		const id = `srvtoolu_${gateway.calls.length}`;
		const searching = { type: 'server_tool_use', id, name: 'web_search' };
		event(res, 'content_block_start', {
			index: 0,
			content_block: { ...searching, input: {} },
		});
		event(res, 'content_block_delta', {
			index: 0,
			delta: {
				type: 'input_json_delta',
				partial_json: JSON.stringify({ query: answer.searches }),
			},
		});
		event(res, 'content_block_stop', { index: 0 });
		event(res, 'content_block_start', {
			index: 1,
			content_block: {
				type: 'web_search_tool_result',
				tool_use_id: id,
				content: [
					{
						type: 'web_search_result',
						url: 'https://framework7.io/docs/list-view',
						title: 'List View',
						encrypted_content: 'abc',
						page_age: null,
					},
				],
			},
		});
		event(res, 'content_block_stop', { index: 1 });
		event(res, 'content_block_start', {
			index: 2,
			content_block: { type: 'text', text: '' },
		});
		event(res, 'content_block_delta', {
			index: 2,
			delta: { type: 'text_delta', text: answer.says },
		});
		event(res, 'content_block_stop', { index: 2 });
		event(res, 'message_delta', {
			delta: { stop_reason: 'end_turn' },
			usage: { output_tokens: 5, server_tool_use: { web_search_requests: 1 } },
		});
		event(res, 'message_stop', {});
		return res.end();
	}
	const tool = 'asks' in answer;
	const block = tool
		? {
				type: 'tool_use',
				id: `toolu_${gateway.calls.length}`,
				name: answer.asks,
				input: {},
			}
		: { type: 'text', text: '' };
	const delta = tool
		? { type: 'input_json_delta', partial_json: JSON.stringify(answer.input) }
		: { type: 'text_delta', text: answer.says };
	event(res, 'content_block_start', { index: 0, content_block: block });
	event(res, 'content_block_delta', { index: 0, delta });
	event(res, 'content_block_stop', { index: 0 });
	const stop_reason = tool ? 'tool_use' : 'end_turn';
	event(res, 'message_delta', {
		delta: { stop_reason },
		usage: { output_tokens: 5 },
	});
	event(res, 'message_stop', {});
	res.end();
}

const server = createServer(async (req, res) => {
	let raw = '';
	for await (const chunk of req) raw += chunk;
	const call: Call = { body: JSON.parse(raw), hungUp: false };
	gateway.calls.push(call);
	res.on('close', () => (call.hungUp = !res.writableFinished));
	await gateway.until;
	const answer = gateway.answers.shift() ?? { says: 'Fet.' };
	if (answer === 'holds') {
		res.writeHead(200, { 'content-type': 'text/event-stream' });
		return event(res, 'ping', {});
	}
	if ('refuses' in answer) {
		res.writeHead(answer.refuses, { 'content-type': 'application/json' });
		return res.end(JSON.stringify({ error: 'no' }));
	}
	streamed(res, answer);
});
await new Promise<void>(done => server.listen(0, '127.0.0.1', done));
const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
after(() => {
	server.closeAllConnections();
	server.close();
});

/** Who is signed in, as the app's store keeps it. */
let session: string | null;
// The app's own plugins, as far as the interface calls them here: the store
// that keeps the session.
Object.assign(globalThis, {
	window: {
		__TAURI_INTERNALS__: {
			invoke: async (command: string, args: { value?: string }) => {
				if (command === 'plugin:store|get') return [session, session !== null];
				if (command === 'plugin:store|set') session = args.value ?? null;
				if (command === 'plugin:store|delete') session = null;
				return 1;
			},
		},
	},
});

/** What the app was asked to do on the attempt, in order. */
let done: string[];
/** What the app's check says of each change the model says it finished. */
let failing: (string | null)[];
let kept: JsonValue | null;
/** Holds the app's edits until the test lets them go. */
let editing: Promise<void>;

beforeEach(() => {
	gateway.answers = [];
	gateway.calls = [];
	gateway.until = Promise.resolve();
	done = [];
	failing = [];
	kept = null;
	editing = Promise.resolve();
	session = 'maria';
	commands.gatewayUrl = async () => url;
	commands.attemptBegin = async (_, asked: Asked) => {
		done.push(`begin ${asked.kind}`);
		const inShort =
			'request' in asked
				? `Change request: ${asked.request}`
				: 'question' in asked
					? `Question: ${asked.question}`
					: asked.kind;
		const opening = `${inShort}\n\nThe tool's files now:\n- index.html (13 bytes)`;
		const begun = { instructions: 'You change a tool.', opening, inShort };
		return { value: begun, changed: [] };
	};
	commands.attemptReadFile = async (_, path) => {
		done.push(`read ${path}`);
		return '<h1>Hola</h1>';
	};
	commands.attemptEditFile = async (_, path) => {
		done.push(`edit ${path}`);
		await editing;
		return null;
	};
	commands.attemptListFiles = async () => '- index.html (13 bytes)';
	commands.attemptIsUnchecked = async () => true;
	commands.attemptFailingCheck = async () => {
		done.push('check');
		return failing.shift() ?? null;
	};
	commands.attemptCommit = async () => {
		done.push('commit');
		return { value: { changed: true }, changed: [] };
	};
	commands.attemptAbort = async () => {
		done.push('abort');
		return { value: null, changed: [] };
	};
	commands.conversation = async () => kept;
	commands.keepConversation = async (_, conversation) => {
		kept = conversation;
		return null;
	};
});

function anEditor() {
	const access = new Access();
	return { access, conversation: new Conversation('e1', access) };
}

const said = (conversation: Conversation) =>
	conversation.lines.map(({ from, text, awaiting }) => [from, text, awaiting]);

/** Once everything that was answered has been taken in. */
const settled = () => new Promise(resolve => setTimeout(resolve, 20));

async function until(what: string, holds: () => boolean) {
	for (let tries = 0; tries < 200; tries++) {
		if (holds()) return;
		await settled();
	}
	assert.fail(`never: ${what}`);
}

/** The messages a call to the model was sent, as role and text. */
const sent = (call: Call) =>
	call.body.messages.map((message: any) => [
		message.role,
		(Array.isArray(message.content)
			? message.content
			: [{ type: 'text', text: message.content }]
		)
			.map((block: any) => block.text ?? block.type)
			.join(' | '),
	]);

test('what is typed waits for its answer in the conversation, and nothing else is sent meanwhile', async () => {
	const { conversation } = anEditor();
	let answer!: () => void;
	gateway.until = new Promise(resolve => (answer = resolve));
	gateway.answers = [{ says: 'Fet.' }];
	conversation.typed = ' Una llista ';
	assert.ok(conversation.send());

	assert.equal(conversation.typed, '');
	assert.equal(conversation.running, 'change');
	assert.deepEqual(said(conversation), [
		['person', 'Una llista', undefined],
		['agent', m.editor_changing(), 'change'],
	]);
	conversation.typed = 'i una altra';
	assert.ok(!conversation.send());
	await assert.rejects(conversation.ask('question', 'què té?'));

	await until('the model is called', () => gateway.calls.length === 1);
	answer();
	await until('it is answered', () => conversation.running === undefined);

	assert.deepEqual(said(conversation), [
		['person', 'Una llista', undefined],
		['agent', 'Fet.', undefined],
	]);
	assert.deepEqual(done, ['begin change', 'check', 'commit']);
	const call = gateway.calls[0];
	assert.equal(call.body.stream, true);
	assert.deepEqual(sent(call), [
		[
			'user',
			"Change request: Una llista\n\nThe tool's files now:\n- index.html (13 bytes)",
		],
	]);
});

test('a change is not done until what it changed passes the check', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'Fet.' }, { says: 'Ara sí.' }];
	failing = [
		'The check does not pass, so the person cannot see this change yet.',
	];

	const answered = await conversation.ask('change', 'cal més d\x27una lletra');

	assert.equal(answered, 'Ara sí.');
	assert.deepEqual(done, ['begin change', 'check', 'check', 'commit']);
	const told = sent(gateway.calls[1]);
	assert.deepEqual(told.at(-2), ['assistant', 'Fet.']);
	assert.deepEqual(told.at(-1), [
		'user',
		'The check does not pass, so the person cannot see this change yet.',
	]);
	assert.deepEqual(said(conversation), [['agent', 'Ara sí.', undefined]]);
});

test('what the model asks for is done on the attempt, and shows while it is', async () => {
	const { conversation } = anEditor();
	let edited!: () => void;
	editing = new Promise(resolve => (edited = resolve));
	gateway.answers = [
		{
			asks: 'edit_file',
			input: { path: 'index.html', old: 'Hola', new: 'Llista' },
		},
		{ says: 'El títol ara diu Llista.' },
	];

	const asking = conversation.ask('change', 'que digui Llista');
	await until('the edit is under way', () => done.includes('edit index.html'));

	assert.deepEqual(said(conversation), [
		['agent', m.editor_step_editing({ path: 'index.html' }), 'change'],
	]);
	edited();
	assert.equal(await asking, 'El títol ara diu Llista.');
	// What the tool did is the next thing the model reads.
	const results = gateway.calls[1].body.messages.at(-1).content;
	assert.equal(results[0].type, 'tool_result');
	assert.equal(results[0].content, 'done');
	assert.deepEqual(
		gateway.calls[0].body.tools.map((tool: any) => tool.name),
		[
			'list_files',
			'read_file',
			'web_search',
			'web_fetch',
			'start_from_template',
			'write_file',
			'edit_file',
			'delete_file',
			'check',
		],
	);
});

test('a question is offered only the tools that read, and the web', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'Diu Hola.' }];

	assert.equal(await conversation.ask('question', 'què diu?'), 'Diu Hola.');

	assert.deepEqual(
		gateway.calls[0].body.tools.map((tool: any) => tool.name),
		['list_files', 'read_file', 'web_search', 'web_fetch'],
	);
	// The provider runs those: the gateway says in which version.
	assert.deepEqual(
		gateway.calls[0].body.tools
			.slice(2)
			.map(({ name, type }: any) => ({ name, type })),
		[
			{ name: 'web_search', type: 'web_search_20250305' },
			{ name: 'web_fetch', type: 'web_fetch_20250910' },
		],
	);
});

test('what the model found on the web stays in the conversation, and the app runs none of it', async () => {
	const { conversation } = anEditor();
	gateway.answers = [
		{ searches: 'framework7 list view', says: 'Ara és una llista.' },
		{ says: 'Fet.' },
	];

	assert.equal(
		await conversation.ask('change', 'fes-ho una llista'),
		'Ara és una llista.',
	);
	// The search was the model's whole turn: nothing of the app's was asked.
	assert.deepEqual(done, ['begin change', 'check', 'commit']);
	await conversation.ask('change', 'amb títol');

	// The next change reads the search and what it found as they were.
	const answered = gateway.calls[1].body.messages.find(
		(message: any) =>
			message.role === 'assistant' &&
			Array.isArray(message.content) &&
			message.content.some((block: any) => block.type === 'server_tool_use'),
	);
	assert.ok(answered, JSON.stringify(gateway.calls[1].body.messages));
	const [searched, found] = answered.content;
	assert.equal(searched.type, 'server_tool_use');
	assert.equal(searched.name, 'web_search');
	assert.deepEqual(searched.input, { query: 'framework7 list view' });
	assert.equal(found.type, 'web_search_tool_result');
	assert.equal(found.tool_use_id, searched.id);
	assert.equal(found.content[0].url, 'https://framework7.io/docs/list-view');
	const answeredByTheApp = gateway.calls[1].body.messages.flatMap(
		(message: any) =>
			Array.isArray(message.content)
				? message.content.filter((block: any) => block.type === 'tool_result')
				: [],
	);
	assert.deepEqual(answeredByTheApp, []);
});

test('searching and reading the web say what they are at', () => {
	assert.equal(
		stepOf('web_search', { query: 'framework7 list view' }),
		m.editor_step_searching({ query: 'framework7 list view' }),
	);
	assert.equal(
		stepOf('web_fetch', { url: 'https://framework7.io/docs/list-view' }),
		m.editor_step_fetching({ site: 'framework7.io' }),
	);
	assert.equal(
		stepOf('web_fetch', { url: 'not a url' }),
		m.editor_step_fetching({ site: 'not a url' }),
	);
});

test('a stopped change hangs up on the model, says so, and whoever asked is told nothing changed', async () => {
	const { conversation } = anEditor();
	gateway.answers = ['holds'];

	const asked = conversation.ask('change', 'verd');
	await until('the model is called', () => gateway.calls.length === 1);
	conversation.stop();

	await assert.rejects(asked, /The person stopped it/);
	assert.deepEqual(said(conversation), [
		['agent', m.editor_stopped(), undefined],
	]);
	assert.equal(conversation.running, undefined);
	assert.ok(done.includes('abort'));
	assert.ok(!done.includes('commit'));
	await until('the gateway is hung up on', () => gateway.calls[0].hungUp);
	// The next request knows nothing of it.
	gateway.answers = [{ says: 'Diu Hola.' }];
	await conversation.ask('question', 'què diu?');
	assert.deepEqual(sent(gateway.calls[1]), [
		[
			'user',
			"Question: què diu?\n\nThe tool's files now:\n- index.html (13 bytes)",
		],
	]);
});

test('a change that never finishes is dropped after so many turns', async () => {
	const { conversation } = anEditor();
	gateway.answers = Array.from({ length: MAX_TURNS + 5 }, () => ({
		asks: 'list_files',
		input: {},
	}));

	await assert.rejects(
		conversation.ask('change', 'trenca-ho'),
		/too many steps/,
	);

	assert.equal(gateway.calls.length, MAX_TURNS);
	assert.ok(done.includes('abort'));
	assert.ok(!done.includes('commit'));
});

test('what was typed without a plan is back in the text box while the plan is offered', async () => {
	const { conversation, access } = anEditor();
	gateway.answers = [{ refuses: 402 }];
	conversation.typed = 'Una llista';
	assert.ok(conversation.send());

	await until('the plan is offered', () => access.offering === 'plan');
	await until(
		'the request is taken back',
		() => conversation.typed === 'Una llista',
	);

	assert.deepEqual(said(conversation), []);
	// Nothing is asked again.
	assert.equal(gateway.calls.length, 1);
	assert.ok(done.includes('abort'));
});

test('whoever was refused hears whether what was missing is there, once the offer is answered', async () => {
	const { conversation, access } = anEditor();
	const granted = conversation.refused('unpaid');
	const again = conversation.refused('unpaid');
	await settled();

	await access.offered(false);

	assert.equal(access.offering, undefined);
	assert.deepEqual([await granted, await again], [false, false]);
});

test('a question gets what came before in short, a change gets it whole', async () => {
	const { conversation } = anEditor();
	gateway.answers = [
		{ asks: 'read_file', input: { path: 'index.html' } },
		{ says: 'El títol ara diu Llista.' },
		{ says: 'Diu Llista.' },
		{ says: 'Res a canviar.' },
	];

	await conversation.ask('change', 'que el títol digui Llista');
	await conversation.ask('question', 'i ara què diu?');
	await conversation.ask('change', 'deixa-ho així');

	// The person sees each answer, whatever the model was sent.
	assert.deepEqual(said(conversation), [
		['agent', 'El títol ara diu Llista.', undefined],
		['agent', 'Diu Llista.', undefined],
		['agent', 'Res a canviar.', undefined],
	]);
	assert.deepEqual(sent(gateway.calls[2]), [
		['user', 'Change request: que el títol digui Llista'],
		['assistant', 'El títol ara diu Llista.'],
		[
			'user',
			"Question: i ara què diu?\n\nThe tool's files now:\n- index.html (13 bytes)",
		],
	]);
	const toChange = gateway.calls[3].body.messages;
	assert.ok(
		toChange.some((message: any) =>
			message.content.some?.((block: any) => block.type === 'tool_use'),
		),
	);
	assert.equal(toChange.length, 7);
});

test('the oldest requests shrink to what was asked and answered past the budget', () => {
	const opening = (
		id: string,
		inShort: string,
		answered?: string,
	): UIMessage => ({
		id,
		role: 'user',
		parts: [{ type: 'text', content: `${inShort} and every file` }],
		metadata: {
			opening: {
				asked: 'change',
				inShort,
				ended: answered ? { answered } : undefined,
			},
		},
	});
	const answer = (id: string, text: string): UIMessage => ({
		id,
		role: 'assistant',
		parts: [{ type: 'text', content: text }],
	});
	const messages = [
		opening('1', 'Change request: a', 'A fet.'),
		answer('1a', 'x'.repeat(300)),
		answer('1b', 'A fet.'),
		opening('2', 'Change request: b'),
		answer('2a', 'never answered'),
		opening('3', 'Change request: c', 'C fet.'),
		answer('3a', 'C fet.'),
		opening('4', 'Change request: d'),
	];

	const shaped = forTheModel(messages, 200);

	assert.deepEqual(
		shaped.map(message =>
			message.parts.map(part => (part as any).content).join(),
		),
		[
			'Change request: a',
			'A fet.',
			'Change request: c and every file',
			'C fet.',
			'Change request: d and every file',
		],
	);
});

test('only the request being answered keeps what the model thought', () => {
	const opening = (id: string, ended: boolean): UIMessage => ({
		id,
		role: 'user',
		parts: [{ type: 'text', content: `Change request: ${id}` }],
		metadata: {
			opening: {
				asked: 'change',
				inShort: `Change request: ${id}`,
				ended: ended ? { answered: 'Fet.' } : undefined,
			},
		},
	});
	const thoughtAndSaid = (id: string): UIMessage => ({
		id,
		role: 'assistant',
		parts: [
			{ type: 'thinking', content: 'pensant', signature: 'signed' },
			{ type: 'text', content: 'Fet.' },
		] as UIMessage['parts'],
	});
	const messages = [
		opening('a', true),
		thoughtAndSaid('a1'),
		opening('b', false),
		thoughtAndSaid('b1'),
	];

	const shaped = forTheModel(messages);

	assert.deepEqual(
		shaped.map(message => message.parts.map(part => part.type)),
		[['text'], ['text'], ['text'], ['thinking', 'text']],
	);
});

test('the conversation is kept with the draft, and comes back with it', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'Fet.' }];
	conversation.say('agent', 'Quina eina fem avui?');
	await conversation.ask('change', 'una llista', 'una llista');
	await until('it is kept', () => kept !== null);

	const again = anEditor().conversation;
	await until('it comes back', () => again.lines.length === 3);

	assert.deepEqual(said(again), [
		['agent', 'Quina eina fem avui?', undefined],
		['person', 'una llista', undefined],
		['agent', 'Fet.', undefined],
	]);
});

test('a change request whose introduction is refused, and stays so, is introduced no further', async () => {
	const { conversation, access } = anEditor();
	gateway.answers = [{ refuses: 401 }];

	const introducing = conversation.introduceRequest();
	await until('sign-in is offered', () => access.offering === 'sign-in');
	assert.equal(conversation.running, 'introduction');
	await access.offered(false);
	await introducing;

	assert.deepEqual(
		done.filter(step => step.startsWith('begin')),
		['begin description'],
	);
	assert.deepEqual(said(conversation), []);
	assert.equal(conversation.running, undefined);
});

test('a step of the introduction refused until someone signs in runs again once they have, and what it could not bring over is said', async () => {
	const { conversation, access } = anEditor();
	queryClient.setQueryData(editorQueries.draft('e1').queryKey, {
		name: 'Compra',
		mode: 'tryingRequest',
		changed: true,
		blank: false,
		files: 'hash',
		conflicts: ['index.html'],
	});
	gateway.answers = [
		{ refuses: 401 },
		{ says: 'Canvia el nom.' },
		{ says: 'No he pogut.' },
	];
	commands.attemptCommit = async () => {
		done.push('commit');
		return { value: { changed: false }, changed: [] };
	};

	const introducing = conversation.introduceRequest();
	await until('sign-in is offered', () => access.offering === 'sign-in');
	await access.offered(true);
	await introducing;

	assert.deepEqual(said(conversation), [
		['agent', 'Canvia el nom.', undefined],
		['agent', 'No he pogut.', undefined],
		['agent', m.editor_request_left_out({ files: 'index.html' }), undefined],
	]);
});
