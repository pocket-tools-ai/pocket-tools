import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const TOOL_API = readFileSync(
	new URL('../../toolkit/api.js', import.meta.url),
	'utf8',
);

interface Call {
	method: string;
	args: unknown[];
}
type Answer = (call: Call) => unknown;

interface ToolApi {
	query(name: string, input?: unknown): Promise<unknown>;
	mutate(name: string, input?: unknown): Promise<unknown>;
	liveQuery(
		name: string,
		input: unknown,
		onOutput: (output: unknown) => void,
		onError?: (error: Error) => void,
	): () => void;
}

const ITEMS = { kind: 'topic', topicId: 'items' };

/** The API as a tool's page has it, with `answer` for the app. */
function toolPage(answer: Answer, search = '') {
	const calls: Call[] = [];
	let hear: (event: unknown) => void = () => {};
	const parent = {
		postMessage: async (message: Call & { id: number }) => {
			const { id, method, args } = message;
			calls.push({ method, args });
			try {
				const value = await answer({ method, args });
				tell({ kind: 'result', id, value });
			} catch (error) {
				tell({ kind: 'result', id, error: (error as Error).message });
			}
		},
	};
	const tell = (data: unknown) => hear({ source: parent, data });
	const window = {
		parent,
		navigator: {},
		location: { search },
		addEventListener: (_: string, heard: typeof hear) => (hear = heard),
	};
	const exported = TOOL_API.replaceAll(
		/^export (async function|function|const) (\w+)/gm,
		(_, kind, name) => `${kind} ${name}`,
	);
	const api = new Function(
		'window',
		`${exported}\nreturn { query, mutate, liveQuery };`,
	)(window) as ToolApi;
	return {
		api,
		calls,
		itemsGrew: () =>
			tell({ kind: 'newOperations', grown: { topicId: 'items' } }),
		gamesGrew: () =>
			tell({ kind: 'newOperations', grown: { topicId: 'games' } }),
	};
}

const settled = () => new Promise(resolve => setTimeout(resolve, 5));

test('a query gives what it returns, and not what it read', async () => {
	const { api, calls } = toolPage(() => ({ output: ['pa'], reads: [ITEMS] }));
	assert.deepEqual(await api.query('list', { done: false }), ['pa']);
	assert.deepEqual(calls, [
		{ method: 'query', args: ['list', { done: false }] },
	]);
});

test('a mutation takes the files out of its input', async () => {
	const { api, calls } = toolPage(() => 'added');
	const photo = new Blob(['hola'], { type: 'image/png' });
	const added = await api.mutate('add', {
		text: 'pa',
		photos: [photo],
		bytes: new Uint8Array([104, 105]),
		left: undefined,
	});
	assert.equal(added, 'added');
	assert.deepEqual(calls[0].args, [
		'add',
		{ text: 'pa', photos: [{ $file: 0 }], bytes: { $file: 1 } },
		[
			{ bytes: btoa('hola'), mime: 'image/png' },
			{ bytes: btoa('hi'), mime: '' },
		],
	]);
});

test('someone only looking sends no files', async () => {
	const { api, calls } = toolPage(() => null, '?readOnly=1');
	await api.mutate('add', { photo: new Blob(['hola']) });
	assert.deepEqual(calls[0].args, ['add', { photo: { $file: 0 } }, []]);
});

test('a live query tells only what is new, until it is stopped', async () => {
	let items = ['pa'];
	const page = toolPage(() => ({ output: [...items], reads: [ITEMS] }));
	const shown: unknown[] = [];
	const stop = page.api.liveQuery('list', {}, output => shown.push(output));
	await settled();
	page.itemsGrew();
	await settled();
	assert.equal(page.calls.length, 2, 'it ran again');
	assert.deepEqual(shown, [['pa']], 'and gave the same');

	page.gamesGrew();
	await settled();
	assert.equal(page.calls.length, 2, 'it never read the games');

	items = ['pa', 'llet'];
	page.itemsGrew();
	await settled();
	assert.deepEqual(shown, [['pa'], ['pa', 'llet']]);

	stop();
	page.itemsGrew();
	await settled();
	assert.equal(page.calls.length, 3);
});

test('what changes while it runs has it run once more', async () => {
	const waiting: (() => void)[] = [];
	const page = toolPage(
		() =>
			new Promise(resolve =>
				waiting.push(() =>
					resolve({ output: page.calls.length, reads: [ITEMS] }),
				),
			),
	);
	const shown: unknown[] = [];
	page.api.liveQuery('list', {}, output => shown.push(output));
	page.itemsGrew();
	page.itemsGrew();
	waiting.shift()!();
	await settled();
	assert.equal(page.calls.length, 2);
	waiting.shift()!();
	await settled();
	assert.equal(page.calls.length, 2);
	assert.deepEqual(shown, [1, 2]);
});

test('one that fails is told, and tried again once anything changes', async () => {
	let fails = true;
	const page = toolPage(() => {
		if (fails) throw new Error('not here yet');
		return { output: 'here', reads: [] };
	});
	const errors: string[] = [];
	const shown: unknown[] = [];
	page.api.liveQuery(
		'list',
		{},
		output => shown.push(output),
		error => errors.push(error.message),
	);
	await settled();
	fails = false;
	page.gamesGrew();
	await settled();
	assert.deepEqual([errors, shown], [['not here yet'], ['here']]);
});

test('a mutation has what lists the topics run again', async () => {
	const page = toolPage(({ method }) =>
		method === 'mutate'
			? null
			: { output: page.calls.length, reads: [{ kind: 'listOfTopics' }] },
	);
	const shown: unknown[] = [];
	page.api.liveQuery('games', {}, output => shown.push(output));
	await settled();
	await page.api.mutate('start-game');
	await settled();
	assert.deepEqual(shown, [1, 3]);
});
