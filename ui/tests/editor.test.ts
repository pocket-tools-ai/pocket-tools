import type { UIMessage } from '@tanstack/ai';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { type ServerResponse, createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { after, beforeEach, test } from 'node:test';

import {
	type AgentRequest,
	type Value,
	commands,
} from '../src/lib/bindings.ts';
import { GatewayAccess } from '../src/lib/editor/access.svelte.ts';
import {
	MAX_TURNS,
	describeToolCall,
	messagesForModel,
} from '../src/lib/editor/coding-agent.ts';
import { Conversation } from '../src/lib/editor/conversation.svelte.ts';
import { m } from '../src/lib/paraglide/messages.js';
import { getLocale } from '../src/lib/paraglide/runtime.js';
import { queryClient } from '../src/lib/queries/client.ts';
import { editorQueries } from '../src/lib/queries/editor.ts';

/** `stalls` if it never ends. */
type Answer =
	| ({
			thinks?: string;
			/** Before it calls anything. */
			saysFirst?: string;
			stalls?: true;
			/** The block it is cut in, before its last delta. */
			cutInBlock?: number;
			cutOff?:
				'by length' | 'midway' | 'by a broken connection' | 'by a full context';
	  } & (
			| { says: string }
			| { asks: string; input: object }
			| { searches: string; says: string }
	  ))
	| { refuses: number }
	/** Begins to answer, and never goes on. */
	| 'holds';

interface Call {
	body: any;
	hungUp: boolean;
	/** As the provider keeps them for the next call to send back. */
	returned: object[];
}

const gateway = {
	answers: [] as Answer[],
	calls: [] as Call[],
	credits: { left: 0, renews: null as number | null },
	until: Promise.resolve(),
};

function event(res: ServerResponse, type: string, data: object) {
	res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`);
}

interface Streamed {
	start: object;
	deltas: object[];
	whole: object;
}

function blocksOf(
	answer: Exclude<Answer, 'holds' | { refuses: number }>,
	call: number,
): Streamed[] {
	const blocks: Streamed[] = [];
	if (answer.thinks) {
		const signature = `signed-${call}`;
		blocks.push({
			start: { type: 'thinking', thinking: '', signature: '' },
			deltas: [
				{ type: 'thinking_delta', thinking: answer.thinks },
				{ type: 'signature_delta', signature },
			],
			whole: { type: 'thinking', thinking: answer.thinks, signature },
		});
	}
	if (answer.saysFirst)
		blocks.push({
			start: { type: 'text', text: '' },
			deltas: [{ type: 'text_delta', text: answer.saysFirst }],
			whole: { type: 'text', text: answer.saysFirst },
		});
	if ('searches' in answer) {
		const id = `srvtoolu_${call}`;
		const input = { query: answer.searches };
		const searching = { type: 'server_tool_use', id, name: 'web_search' };
		blocks.push({
			start: { ...searching, input: {} },
			deltas: [
				{ type: 'input_json_delta', partial_json: JSON.stringify(input) },
			],
			whole: { ...searching, input },
		});
		const found = {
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
		};
		blocks.push({ start: found, deltas: [], whole: found });
	}
	if ('asks' in answer) {
		const asking = { type: 'tool_use', id: `toolu_${call}`, name: answer.asks };
		blocks.push({
			start: { ...asking, input: {} },
			deltas: [
				{
					type: 'input_json_delta',
					partial_json: JSON.stringify(answer.input),
				},
			],
			whole: { ...asking, input: answer.input },
		});
	} else {
		blocks.push({
			start: { type: 'text', text: '' },
			deltas: [{ type: 'text_delta', text: answer.says }],
			whole: { type: 'text', text: answer.says },
		});
	}
	return blocks;
}

function streamed(
	res: ServerResponse,
	call: Call,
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
	const blocks = blocksOf(answer, gateway.calls.length);
	const { cutInBlock = Infinity } = answer;
	blocks.slice(0, cutInBlock + 1).forEach(({ start, deltas }, index) => {
		const isCut = index === cutInBlock;
		event(res, 'content_block_start', { index, content_block: start });
		for (const delta of isCut ? deltas.slice(0, -1) : deltas)
			event(res, 'content_block_delta', { index, delta });
		if (!isCut) event(res, 'content_block_stop', { index });
	});
	call.returned = blocks.map(({ whole }) => whole);
	if (answer.stalls) return;
	if (answer.cutOff === 'midway') return void res.end();
	if (answer.cutOff === 'by a broken connection')
		return void setTimeout(() => res.destroy(), 50);
	const searched = 'searches' in answer;
	event(res, 'message_delta', {
		delta: {
			stop_reason: answer.cutOff
				? answer.cutOff === 'by a full context'
					? 'model_context_window_exceeded'
					: 'max_tokens'
				: 'asks' in answer
					? 'tool_use'
					: 'end_turn',
		},
		usage: {
			output_tokens: 5,
			...(searched && { server_tool_use: { web_search_requests: 1 } }),
		},
	});
	event(res, 'message_stop', {});
	res.end();
}

const server = createServer(async (req, res) => {
	if (req.url === '/credits') return res.end(JSON.stringify(gateway.credits));
	let raw = '';
	for await (const chunk of req) raw += chunk;
	const call: Call = { body: JSON.parse(raw), hungUp: false, returned: [] };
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
	streamed(res, call, answer);
});
await new Promise<void>(done => server.listen(0, '127.0.0.1', done));
const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
after(() => {
	server.closeAllConnections();
	server.close();
});

const app = Object.assign(new EventTarget(), {
	visibilityState: 'visible',
});
const setAppHidden = (hidden: boolean) => {
	app.visibilityState = hidden ? 'hidden' : 'visible';
	app.dispatchEvent(new Event('visibilitychange'));
};

let session: string | null;
Object.assign(globalThis, {
	document: app,
	window: {
		__TAURI_INTERNALS__: {
			invoke: async (command: string, args: { value?: string }) => {
				if (command.startsWith('plugin:foreground-service|'))
					foregroundServiceCalls.push(command.split('|')[1]);
				if (command === 'plugin:store|get') return [session, session !== null];
				if (command === 'plugin:store|set') session = args.value ?? null;
				if (command === 'plugin:store|delete') session = null;
				return 1;
			},
		},
	},
});

let foregroundServiceCalls: string[];
let done: string[];
let failing: (string | null)[];
let kept: Value | null;
let editing: Promise<void>;

beforeEach(() => {
	gateway.answers = [];
	gateway.calls = [];
	gateway.credits = { left: 0, renews: null };
	gateway.until = Promise.resolve();
	done = [];
	failing = [];
	kept = null;
	editing = Promise.resolve();
	session = 'maria';
	app.visibilityState = 'visible';
	foregroundServiceCalls = [];
	commands.gatewayUrl = async () => url;
	commands.attemptBegin = async (_, asked: AgentRequest) => {
		done.push(`begin ${asked.kind}`);
		const request =
			'request' in asked
				? `Change request: ${asked.request}`
				: 'question' in asked
					? `Question: ${asked.question}`
					: asked.kind;
		const opening = `${request}\n\nThe tool's files now:\n- index.html (13 bytes)`;
		const begun = { instructions: 'You change a tool.', opening };
		return { value: begun, changed: [] };
	};
	commands.attemptReadFile = async (_, _tool, path) => {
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
	const access = new GatewayAccess();
	return { access, conversation: new Conversation('e1', access) };
}

const said = (conversation: Conversation) =>
	conversation.lines.map(({ from, text, isWorking }) => [
		from,
		text,
		isWorking ?? false,
	]);

const settled = () => new Promise(resolve => setTimeout(resolve, 20));

async function until(what: string, holds: () => boolean) {
	for (let tries = 0; tries < 200; tries++) {
		if (holds()) return;
		await settled();
	}
	assert.fail(`never: ${what}`);
}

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
	assert.ok(conversation.sendTyped());

	assert.equal(conversation.typed, '');
	assert.equal(conversation.running, 'change');
	assert.deepEqual(said(conversation), [
		['person', 'Una llista', false],
		['agent', m.editor_changing(), true],
	]);
	conversation.typed = 'i una altra';
	assert.ok(!conversation.sendTyped());
	await assert.rejects(conversation.ask('question', 'què té?'));

	await until('the model is called', () => gateway.calls.length === 1);
	answer();
	await until('it is answered', () => conversation.running === undefined);

	assert.deepEqual(said(conversation), [
		['person', 'Una llista', false],
		['agent', 'Fet.', false],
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
	assert.deepEqual(said(conversation), [['agent', 'Ara sí.', false]]);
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
		['agent', m.editor_step_writing(), true],
	]);
	edited();
	assert.equal(await asking, 'El títol ara diu Llista.');
	const results = gateway.calls[1].body.messages.at(-1).content;
	assert.equal(results[0].type, 'tool_result');
	assert.equal(results[0].content, 'done');
	assert.deepEqual(
		gateway.calls[0].body.tools.map((tool: any) => tool.name),
		[
			'list_tools',
			'list_files',
			'read_file',
			'web_search',
			'web_fetch',
			'list_repository_files',
			'read_repository_file',
			'copy_from_repository',
			'write_file',
			'edit_file',
			'delete_file',
			'try_query_or_mutation',
			'check',
		],
	);
});

test('a write that names another tool is refused, and changes nothing', async () => {
	const { conversation } = anEditor();
	gateway.answers = [
		{
			asks: 'edit_file',
			input: { path: 'index.html', old: 'Hola', new: 'Llista', tool: 't2' },
		},
		{ says: 'No puc canviar aquella eina.' },
	];

	await conversation.ask('change', 'que la Compra digui Llista');

	assert.ok(!done.includes('edit index.html'));
	const result = gateway.calls[1].body.messages.at(-1).content[0];
	assert.equal(result.type, 'tool_result');
	assert.equal(result.is_error, true);
	const writing = gateway.calls[0].body.tools.filter(({ name }: any) =>
		[
			'write_file',
			'edit_file',
			'delete_file',
			'try_query_or_mutation',
		].includes(name),
	);
	assert.equal(writing.length, 4);
	for (const tool of writing)
		assert.equal(tool.input_schema.additionalProperties, false);
});

test('every writing tool refuses another tool, does nothing, and tells the model why', async () => {
	const inputs = {
		write_file: { path: 'index.html', contents: 'Hola' },
		edit_file: { path: 'index.html', old: 'Hola', new: 'Llista' },
		delete_file: { path: 'index.html' },
		try_query_or_mutation: { folder: 'queries/f', input: {} },
	};
	for (const [asks, input] of Object.entries(inputs)) {
		const { conversation } = anEditor();
		gateway.calls = [];
		done = [];
		gateway.answers = [
			{ asks, input: { ...input, tool: 't2' } },
			{ says: 'No puc.' },
		];

		await conversation.ask('change', 'canvia la Compra');

		assert.match(
			JSON.stringify(gateway.calls[1].body.messages.at(-1)),
			/Only the tool being edited can be changed/,
			asks,
		);
		assert.deepEqual(done, ['begin change', 'check', 'commit'], asks);
	}
});

// The app refuses on a question's attempt whatever would change the tool.
test('a question is offered the same tools as a change, the web among them', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'Diu Hola.' }, { says: 'Fet.' }];

	assert.equal(await conversation.ask('question', 'què diu?'), 'Diu Hola.');
	await conversation.ask('change', 'que digui Llista');

	assert.deepEqual(
		gateway.calls[0].body.tools.map((tool: any) => tool.name),
		[
			'list_tools',
			'list_files',
			'read_file',
			'web_search',
			'web_fetch',
			'list_repository_files',
			'read_repository_file',
			'copy_from_repository',
			'write_file',
			'edit_file',
			'delete_file',
			'try_query_or_mutation',
			'check',
		],
	);
	assert.deepEqual(gateway.calls[1].body.tools, gateway.calls[0].body.tools);
	assert.deepEqual(
		gateway.calls[0].body.tools
			.filter(({ name }: any) => name.startsWith('web_'))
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
	assert.deepEqual(done, ['begin change', 'check', 'commit']);
	await conversation.ask('change', 'amb títol');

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
		describeToolCall('web_search', { query: 'framework7 list view' }),
		m.editor_step_searching({ query: 'framework7 list view' }),
	);
	assert.equal(
		describeToolCall('web_fetch', {
			url: 'https://framework7.io/docs/list-view',
		}),
		m.editor_step_fetching({ site: 'framework7.io' }),
	);
	assert.equal(
		describeToolCall('web_fetch', { url: 'not a url' }),
		m.editor_step_fetching({ site: 'not a url' }),
	);
});

test('a change says what it will do before anything else, and then the part it is at', async () => {
	const { conversation } = anEditor();
	const announced: string[] = [];
	const shown: unknown[] = [];
	commands.attemptReadFile = async () => {
		shown.push(said(conversation));
		return '<h1>Hola</h1>';
	};
	commands.attemptEditFile = async () => {
		shown.push(said(conversation));
		return null;
	};
	const edit = { path: 'index.html', old: 'Hola', new: 'Llista' };
	gateway.answers = [
		{
			saysFirst: 'El títol dirà Llista.',
			asks: 'read_file',
			input: { path: 'index.html' },
		},
		{ asks: 'edit_file', input: edit },
		{ saysFirst: 'Faig el títol…', asks: 'edit_file', input: edit },
		{ asks: 'edit_file', input: edit },
		{ asks: 'read_file', input: { path: 'index.html' } },
		{ says: 'El títol ara diu Llista.' },
	];

	const answered = await conversation.ask('change', 'que digui Llista', {
		onAnnounced: whatItWillDo => announced.push(whatItWillDo),
	});

	assert.equal(answered, 'El títol ara diu Llista.');
	assert.deepEqual(announced, ['El títol dirà Llista.']);
	const announcement = ['agent', 'El títol dirà Llista.', false];
	assert.deepEqual(
		shown,
		[
			'El títol dirà Llista.',
			m.editor_step_writing(),
			'Faig el títol…',
			'Faig el títol…',
			m.editor_step_reading(),
		].map(doing => [announcement, ['agent', doing, true]]),
	);
	await conversation.ask('question', 'què diu?');
	assert.deepEqual(said(conversation), [
		announcement,
		['agent', 'El títol ara diu Llista.', false],
		['agent', 'Fet.', false],
	]);
});

test('a change that acts before it says anything announces nothing', async () => {
	const { conversation } = anEditor();
	const announced: string[] = [];
	gateway.answers = [
		{ asks: 'list_files', input: {} },
		{ saysFirst: 'Ho comprovo…', asks: 'list_files', input: {} },
		{ says: 'Fet.' },
	];

	await conversation.ask('change', 'verd', {
		onAnnounced: whatItWillDo => announced.push(whatItWillDo),
	});

	assert.deepEqual(announced, []);
	assert.deepEqual(said(conversation), [['agent', 'Fet.', false]]);
});

test('what it said before it searched the web is not part of its answer', async () => {
	const { conversation } = anEditor();
	gateway.answers = [
		{ saysFirst: 'Serà una llista.', searches: 'list view', says: 'Ja ho és.' },
	];

	assert.equal(await conversation.ask('change', 'una llista'), 'Ja ho és.');
	assert.deepEqual(said(conversation), [
		['agent', 'Serà una llista.', false],
		['agent', 'Ja ho és.', false],
	]);
});

test('no step names a file', () => {
	for (const name of ['read_file', 'write_file', 'edit_file', 'delete_file'])
		assert.doesNotMatch(describeToolCall(name, { path: 'ui/app.js' }), /app/);
});

test('what the model writes is not shown while the request runs', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'El títol ara diu Llista.', stalls: true }];

	const asked = conversation.ask('change', 'que digui Llista');
	await until('the model is called', () => gateway.calls.length === 1);
	await settled();

	assert.deepEqual(said(conversation), [['agent', m.editor_changing(), true]]);
	conversation.stop();
	await assert.rejects(asked);
});

test('a stopped change hangs up on the model, says so, and whoever asked is told nothing changed', async () => {
	const { conversation } = anEditor();
	gateway.answers = ['holds'];

	const asked = conversation.ask('change', 'verd');
	await until('the model is called', () => gateway.calls.length === 1);
	conversation.stop();

	await assert.rejects(asked, /The person stopped it/);
	assert.deepEqual(said(conversation), [['agent', m.editor_stopped(), false]]);
	assert.equal(conversation.running, undefined);
	assert.ok(done.includes('abort'));
	assert.ok(!done.includes('commit'));
	await until('the gateway is hung up on', () => gateway.calls[0].hungUp);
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

test('an answer cut off goes on from the last tool that ran, and what was done stays', async () => {
	for (const cutOff of [
		'by length',
		'midway',
		'by a broken connection',
	] as const) {
		const { conversation } = anEditor();
		gateway.calls = [];
		done = [];
		const input = { path: 'index.html', old: 'Hola', new: 'Adéu' };
		gateway.answers = [
			{ asks: 'read_file', input: { path: 'index.html' } },
			{ asks: 'edit_file', input, cutOff },
			{ asks: 'edit_file', input },
			{ says: 'Fet.' },
		];

		assert.equal(await conversation.ask('change', 'digues adéu'), 'Fet.');

		assert.deepEqual(done, [
			'begin change',
			'read index.html',
			'edit index.html',
			'check',
			'commit',
		]);
		const goingOn = sent(gateway.calls[2]);
		assert.match(goingOn.at(-1)[1], /tool_result.*cut off before its end/);
		assert.ok(!JSON.stringify(gateway.calls[2].body.messages).includes('Adéu'));
	}
});

test('what is kept of an answer cut off anywhere is what the provider takes back', async () => {
	const edit = { path: 'index.html', old: 'Hola', new: 'Adéu' };
	const cut = [
		{ thinks: 'Hmm', says: 'Ara', cutInBlock: 0 },
		{ thinks: 'Hmm', says: 'Ara', cutInBlock: 1 },
		{ thinks: 'Hmm', says: 'Ara' },
		{ thinks: 'Hmm', asks: 'edit_file', input: edit, cutInBlock: 1 },
		{ thinks: 'Hmm', asks: 'edit_file', input: edit },
		{ searches: 'list view', says: 'Ara', cutInBlock: 0 },
		{ searches: 'list view', says: 'Ara', cutInBlock: 1 },
		{ searches: 'list view', says: 'Ara', cutInBlock: 2 },
	];
	for (const cutOff of ['midway', 'by length'] as const) {
		for (const answer of cut) {
			const { conversation } = anEditor();
			gateway.calls = [];
			gateway.answers = [
				{ asks: 'read_file', input: { path: 'index.html' } },
				{ ...answer, cutOff },
				{ says: 'Fet.' },
			];

			const said = await conversation.ask('change', 'digues adéu');
			assert.match(said, /^(Ara )?Fet\.$/);

			const blocks: any[] = gateway.calls[2].body.messages.flatMap(
				({ content }: any) => (typeof content === 'string' ? [] : content),
			);
			const which = JSON.stringify({ cutOff, ...answer, blocks });
			const answered = new Set(blocks.map(block => block.tool_use_id));
			for (const block of blocks) {
				if (block.type.endsWith('tool_use'))
					assert.ok(answered.has(block.id), which);
				if (block.type === 'thinking') assert.ok(block.signature, which);
				if (block.type === 'text') assert.ok(block.text, which);
			}
		}
	}
});

test('an answer cut off in its words is shown whole once it goes on', async () => {
	const { conversation } = anEditor();
	gateway.answers = [
		{ says: 'La llista té', cutOff: 'by length' },
		{ says: 'tres coses.\n\n', cutOff: 'by length' },
		{ says: 'Cap repetida.' },
	];

	const answer = await conversation.ask('question', 'què hi ha?');

	assert.equal(answer, 'La llista té tres coses.\n\nCap repetida.');
});

test('the app may reach the gateway of the production Supabase project', () => {
	const root = new URL('../../', import.meta.url);
	const read = (path: string) => readFileSync(new URL(path, root), 'utf8');
	const project = read('.env.production').match(/^SUPABASE_URL=(.+)$/m)![1];

	assert.ok(
		read('src-tauri/capabilities/gateway.json').includes(
			`"${project}/functions/v1/agent-gateway/*"`,
		),
	);
});

test('a change whose every answer is cut off is dropped', async () => {
	const { conversation } = anEditor();
	gateway.answers = Array.from({ length: 9 }, () => ({
		says: 'Fa',
		cutOff: 'midway' as const,
	}));

	await assert.rejects(conversation.ask('change', 'trenca-ho'));

	assert.equal(gateway.calls.length, 4);
	assert.ok(done.includes('abort'));
});

test('what would only fail again is not asked again', async () => {
	const full = anEditor();
	gateway.answers = [{ says: 'Fa', cutOff: 'by a full context' }];
	await assert.rejects(full.conversation.ask('change', 'trenca-ho'));
	assert.equal(gateway.calls.length, 1);

	const offline = anEditor();
	let tried = 0;
	commands.gatewayUrl = async () => {
		tried++;
		return 'http://127.0.0.1:9';
	};
	await assert.rejects(offline.conversation.ask('change', 'trenca-ho'));
	assert.equal(tried, 1);
});

test('a change whose connection is lost while the app is hidden goes on once the app is back', async () => {
	const { conversation } = anEditor();
	gateway.answers = [
		{ asks: 'edit_file', input: { path: 'a', old: 'b', new: 'c' } },
		{ says: 'Ara', stalls: true },
		{ says: 'Fet.' },
	];
	const asked = conversation.ask('change', 'fes-ho');
	await until('it answers again', () => gateway.calls.length === 2);
	await settled();

	setAppHidden(true);
	let tried = 0;
	commands.gatewayUrl = async () => {
		tried++;
		return app.visibilityState === 'hidden' ? 'http://127.0.0.1:9' : url;
	};
	server.closeAllConnections();
	await new Promise(resolve => setTimeout(resolve, 300));
	assert.equal(tried, 0);
	assert.ok(conversation.isChanging);

	setAppHidden(false);
	await asked;

	assert.equal(gateway.calls.length, 3);
	assert.deepEqual(done, ['begin change', 'edit a', 'check', 'commit']);
	await until('the app may stop', () => foregroundServiceCalls.length === 2);
	assert.deepEqual(foregroundServiceCalls, ['start', 'stop']);
});

test('a change goes on also if the network is not back as soon as the app', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'Ara', stalls: true }, { says: 'Fet.' }];
	const asked = conversation.ask('change', 'fes-ho');
	await until('it answers', () => gateway.calls.length === 1);
	await settled();

	setAppHidden(true);
	let tried = 0;
	commands.gatewayUrl = async () =>
		++tried === 1 ? 'http://127.0.0.1:9' : url;
	server.closeAllConnections();
	setAppHidden(false);
	await asked;

	assert.equal(tried, 2);
	assert.ok(done.includes('commit'));
});

test('what was typed without a plan is back in the text box while the plan is offered', async () => {
	const { conversation, access } = anEditor();
	gateway.answers = [{ refuses: 402 }];
	conversation.typed = 'Una llista';
	assert.ok(conversation.sendTyped());

	await until('the plan is offered', () => access.offering === 'plan');
	await until(
		'the request is taken back',
		() => conversation.typed === 'Una llista',
	);

	assert.deepEqual(said(conversation), []);
	assert.equal(gateway.calls.length, 1);
	assert.ok(done.includes('abort'));
});

test('whoever has more credits coming is told when, and offered no plan', async () => {
	const { conversation, access } = anEditor();
	const renews = Date.UTC(2027, 0, 4, 12);
	gateway.credits = { left: 0, renews };

	assert.equal(await conversation.handleGatewayRefusal('unpaid'), false);

	assert.equal(access.offering, undefined);
	const day = new Date(renews).toLocaleDateString(getLocale());
	assert.deepEqual(said(conversation), [
		['agent', m.plan_used_up_until({ renews: day }), false],
	]);
});

test('whoever was refused hears whether what was missing is there, once the offer is answered', async () => {
	const { conversation, access } = anEditor();
	const granted = conversation.handleGatewayRefusal('unpaid');
	const again = conversation.handleGatewayRefusal('unpaid');
	await settled();

	await access.closeOffer(false);

	assert.equal(access.offering, undefined);
	assert.deepEqual([await granted, await again], [false, false]);
});

test('every request gets what came before whole, questions too', async () => {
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

	assert.deepEqual(said(conversation), [
		['agent', 'El títol ara diu Llista.', false],
		['agent', 'Diu Llista.', false],
		['agent', 'Res a canviar.', false],
	]);
	const toAsk = gateway.calls[2].body.messages;
	assert.deepEqual(sent(gateway.calls[2]).slice(0, 1), [
		[
			'user',
			"Change request: que el títol digui Llista\n\nThe tool's files now:\n- index.html (13 bytes)",
		],
	]);
	assert.ok(
		toAsk.some((message: any) =>
			message.content.some?.((block: any) => block.type === 'tool_use'),
		),
	);
	assert.deepEqual(sent(gateway.calls[2]).at(-1), [
		'user',
		"Question: i ara què diu?\n\nThe tool's files now:\n- index.html (13 bytes)",
	]);
	assert.equal(gateway.calls[3].body.messages.length, toAsk.length + 2);
});

test('a request that was stopped or failed is not sent again, and every answered one is, whole', () => {
	const opening = (
		id: string,
		asked: string,
		answered?: string,
	): UIMessage => ({
		id,
		role: 'user',
		parts: [{ type: 'text', content: `${asked} and every file` }],
		metadata: {
			opening: {
				asked: 'change',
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

	const shaped = messagesForModel(messages);

	assert.deepEqual(
		shaped.map(message => message.id),
		['1', '1a', '1b', '3', '3a', '4'],
	);
});

/** Without where it asks the provider to cache, which is no part of what it
 * says. */
function asSaid(value: any): any {
	if (Array.isArray(value)) return value.map(asSaid);
	if (value === null || typeof value !== 'object') return value;
	const { cache_control: _, ...rest } = value;
	if (typeof rest.content === 'string' && 'role' in rest)
		rest.content = [{ type: 'text', text: rest.content }];
	return Object.fromEntries(
		Object.entries(rest).map(([key, inside]) => [key, asSaid(inside)]),
	);
}

// The model's thinking, and the prompt cache, hold only for a conversation
// sent again as it was.
test('each call to the model is the one before it, with its answer and what is new', async () => {
	const { conversation } = anEditor();
	gateway.answers = [
		{ thinks: 'Ho busco.', searches: 'framework7 list', says: 'Diu Hola.' },
		{
			thinks: 'Ho llegeixo.',
			asks: 'read_file',
			input: { path: 'index.html' },
		},
		{
			thinks: 'Ho canvio.',
			asks: 'edit_file',
			input: { path: 'index.html', old: 'Hola', new: 'Llista' },
		},
		{ thinks: 'Fet.', says: 'Fet.' },
		{ thinks: 'Ara passa.', says: 'Ara sí.' },
		{ thinks: 'Ho miro.', says: 'Diu Llista.' },
	];
	failing = [
		null,
		'The check does not pass, so the person cannot see this change yet.',
	];

	await conversation.ask('question', 'què diu?');
	await conversation.ask('change', 'que digui Llista');
	await conversation.ask('question', 'i ara?');

	assert.equal(gateway.calls.length, 6);
	gateway.calls.slice(1).forEach((call, at) => {
		const before = gateway.calls[at];
		assert.deepEqual(call.body.system, before.body.system, `call ${at + 1}`);
		assert.deepEqual(call.body.tools, before.body.tools, `call ${at + 1}`);
		const sentBefore = [
			...asSaid(before.body.messages),
			{ role: 'assistant', content: before.returned },
		];
		assert.deepEqual(
			asSaid(call.body.messages).slice(0, sentBefore.length),
			sentBefore,
			`call ${at + 1} begins with call ${at} and its answer`,
		);
	});
});

test('the conversation is kept with the draft, and comes back with it', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'Fet.' }];
	conversation.addLineOnlyForPerson('agent', 'Hola! Quina eina fem avui?');
	await conversation.ask('change', 'una llista', { typed: 'una llista' });
	await until('it is kept', () => kept !== null);

	const again = anEditor().conversation;
	await until('it comes back', () => again.lines.length === 3);

	assert.deepEqual(said(again), [
		['agent', 'Hola! Quina eina fem avui?', false],
		['person', 'una llista', false],
		['agent', 'Fet.', false],
	]);
});

const setDraftConflicts = (conflicts: string[]) =>
	queryClient.setQueryData(editorQueries.draft('e1').queryKey, {
		name: 'Compra',
		mode: 'tryingRequest',
		changed: true,
		blank: false,
		broken: false,
		filesHash: 'hash',
		conflicts,
	});

test('a change request whose introduction is refused, and stays so, is introduced no further', async () => {
	const { conversation, access } = anEditor();
	setDraftConflicts([]);
	gateway.answers = [{ refuses: 401 }];

	const introducing = conversation.describeChangeRequest();
	await until('sign-in is offered', () => access.offering === 'sign-in');
	assert.equal(conversation.running, 'introduction');
	await access.closeOffer(false);

	assert.equal(await introducing, undefined);
	assert.deepEqual(
		done.filter(step => step.startsWith('begin')),
		['begin description'],
	);
	assert.deepEqual(said(conversation), []);
	assert.equal(conversation.running, undefined);
});

test('a change request the gateway refuses to introduce still says which files it could not bring over', async () => {
	const { conversation, access } = anEditor();
	setDraftConflicts(['index.html']);
	gateway.answers = [{ refuses: 401 }];

	const introducing = conversation.describeChangeRequest();
	await until('sign-in is offered', () => access.offering === 'sign-in');
	await access.closeOffer(false);
	assert.equal(await introducing, undefined);

	assert.equal(gateway.calls.length, 1);
	assert.deepEqual(said(conversation), [
		['agent', m.editor_request_left_out({ files: 'index.html' }), false],
	]);
});

test('a step of the introduction refused until someone signs in runs again once they have, and what it could not bring over is said, also to the voice', async () => {
	const { conversation, access } = anEditor();
	setDraftConflicts(['index.html']);
	gateway.answers = [
		{ refuses: 401 },
		{ says: 'Canvia el nom.' },
		{ says: 'No he pogut.' },
	];
	commands.attemptCommit = async () => {
		done.push('commit');
		return { value: { changed: false }, changed: [] };
	};

	const introducing = conversation.describeChangeRequest();
	await until('sign-in is offered', () => access.offering === 'sign-in');
	await access.closeOffer(true);
	const leftOut = m.editor_request_left_out({ files: 'index.html' });

	assert.deepEqual(await introducing, {
		whatItDoes: 'Canvia el nom.',
		leftOut,
	});
	assert.deepEqual(said(conversation), [
		['agent', 'Canvia el nom.', false],
		['agent', 'No he pogut.', false],
		['agent', leftOut, false],
	]);
});

test('a change request the model could not describe is not read aloud, even if something could not be brought over', async () => {
	const { conversation } = anEditor();
	setDraftConflicts(['index.html']);
	gateway.answers = [{ refuses: 500 }, { says: 'No he pogut.' }];
	commands.attemptCommit = async () => {
		done.push('commit');
		return { value: { changed: false }, changed: [] };
	};
	const leftOut = m.editor_request_left_out({ files: 'index.html' });

	assert.equal(await conversation.describeChangeRequest(), undefined);
	assert.deepEqual(said(conversation).at(-1), ['agent', leftOut, false]);
});

test('of a broken tool a plan is proposed, which changes as asked and is carried out once accepted', async () => {
	const { conversation } = anEditor();
	const plan = "1. Canvio com demana les cançons. L'acceptes?";
	const changedPlan = '1. Ho trec. Acceptes el pla?';
	gateway.answers = [
		{ says: plan },
		{ says: changedPlan },
		{ says: 'Ja torna a funcionar.' },
	];

	const proposing = conversation.proposeRepairPlan();
	assert.equal(await proposing, plan);
	await conversation.ask('change', 'Treu-ho', { typed: 'Treu-ho' });
	await conversation.ask('change', 'Sí', { typed: 'Sí' });

	assert.deepEqual(
		done.filter(step => step.startsWith('begin')),
		['begin diagnosis', 'begin change', 'begin change'],
	);
	assert.deepEqual(said(conversation), [
		['agent', m.editor_broken(), false],
		['agent', plan, false],
		['person', 'Treu-ho', false],
		['agent', changedPlan, false],
		['person', 'Sí', false],
		['agent', 'Ja torna a funcionar.', false],
	]);
	// So that a mere yes says enough.
	assert.match(
		JSON.stringify(gateway.calls[2].body.messages),
		/Ho trec\. Acceptes el pla\?/,
	);
});

test('what is typed before a broken tool is looked at is not dropped for it', async () => {
	const { conversation } = anEditor();
	gateway.answers = [{ says: 'Un pla.' }];

	const asked = conversation.ask('change', 'Arregla-la', {
		typed: 'Arregla-la',
	});
	assert.equal(await conversation.proposeRepairPlan(), undefined);
	assert.equal(await asked, 'Un pla.');

	assert.deepEqual(
		done.filter(step => step.startsWith('begin')),
		['begin change'],
	);
	assert.deepEqual(said(conversation), [
		['person', 'Arregla-la', false],
		['agent', 'Un pla.', false],
	]);
});

test('a broken tool that nobody could look at is looked at again when asked', async () => {
	const { conversation, access } = anEditor();
	gateway.answers = [{ refuses: 401 }, { says: 'Un pla.' }];

	const proposing = conversation.proposeRepairPlan();
	await until('sign-in is offered', () => access.offering === 'sign-in');
	await access.closeOffer(false);
	assert.equal(await proposing, undefined);

	await conversation.ask('change', 'Torna-hi', { typed: 'Torna-hi' });
	assert.deepEqual(said(conversation), [
		['agent', m.editor_broken(), false],
		['agent', m.editor_not_diagnosed(), false],
		['person', 'Torna-hi', false],
		['agent', 'Un pla.', false],
	]);
});

test('a summary the person stops hands nothing in', async () => {
	const { conversation } = anEditor();
	gateway.answers = ['holds'];

	const summarizing = conversation.summarizeForAuthor();
	await until('the model is called', () => gateway.calls.length === 1);
	conversation.stop();

	assert.equal(await summarizing, 'stopped');
});

test('a summary that fails, or says nothing, is sent as none', async () => {
	const { conversation } = anEditor();
	const none = { title: '', summary: '' };
	gateway.answers = [{ refuses: 500 }];
	assert.deepEqual(await conversation.summarizeForAuthor(), none);

	gateway.answers = [{ says: '' }];
	assert.deepEqual(await conversation.summarizeForAuthor(), none);

	gateway.answers = [{ says: 'Llista\n\nDiu Llista.' }];
	assert.deepEqual(await conversation.summarizeForAuthor(), {
		title: 'Llista',
		summary: 'Diu Llista.',
	});
});
