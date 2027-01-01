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

interface Query {
	subscribe(onOutput: (output: unknown) => void): () => void;
}
interface ToolApi {
	query(
		name: string,
		input?: unknown,
		options?: { onError?: (error: Error) => void },
	): Query;
	get(query: Query): Promise<unknown>;
	mutate(name: string, input?: unknown): Promise<unknown>;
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
		`${exported}\nreturn { query, get, mutate };`,
	)(window) as ToolApi;
	return {
		api,
		calls,
		itemsGrew: () =>
			tell({ kind: 'newOperations', grown: { topicId: 'items' } }),
		/** What the query that ran last read in another tool changed. */
		outdated: () => {
			const followedAs = calls.findLast(({ method }) => method === 'query')!
				.args[2];
			tell({ kind: 'queryOutdated', followedAs });
		},
		gamesGrew: () =>
			tell({ kind: 'newOperations', grown: { topicId: 'games' } }),
	};
}

const settled = () => new Promise(resolve => setTimeout(resolve, 5));

test('a query read once gives what it returns, and is not followed', async () => {
	const page = toolPage(() => ({ output: ['pa'], reads: [ITEMS] }));
	const { api, calls } = page;
	const list = api.query('list', { done: false });
	await settled();
	assert.deepEqual(calls, [], 'nobody asked for it yet');
	assert.deepEqual(await api.get(list), ['pa']);
	page.itemsGrew();
	await settled();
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

test('whoever subscribes hears only what is new, until they unsubscribe', async () => {
	let items = ['pa'];
	const page = toolPage(() => ({ output: [...items], reads: [ITEMS] }));
	const shown: unknown[] = [];
	const list = page.api.query('list');
	const unsubscribe = list.subscribe(output => shown.push(output));
	await settled();
	page.itemsGrew();
	await settled();
	assert.equal(
		page.calls.filter(({ method }) => method === 'query').length,
		2,
		'it ran again',
	);
	assert.deepEqual(shown, [['pa']], 'and gave the same');

	page.gamesGrew();
	await settled();
	assert.equal(
		page.calls.filter(({ method }) => method === 'query').length,
		2,
		'it never read the games',
	);

	items = ['pa', 'llet'];
	page.itemsGrew();
	await settled();
	assert.deepEqual(shown, [['pa'], ['pa', 'llet']]);

	unsubscribe();
	page.itemsGrew();
	await settled();
	assert.equal(page.calls.filter(({ method }) => method === 'query').length, 3);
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
	page.api.query('list').subscribe(output => shown.push(output));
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
	page.api
		.query('list', {}, { onError: error => errors.push(error.message) })
		.subscribe(output => shown.push(output));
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
	page.api.query('games').subscribe(output => shown.push(output));
	await settled();
	await page.api.mutate('start-game');
	await settled();
	assert.deepEqual(shown, [1, 3]);
});

test('one that fails when read once rejects', async () => {
	const { api } = toolPage(() => {
		throw new Error('not here yet');
	});
	await assert.rejects(api.get(api.query('list')), /not here yet/);
});

test('a query is followed in other tools until nobody subscribes to it', async () => {
	let meals = ['arròs'];
	const page = toolPage(() => ({ output: [...meals], reads: [] }));
	const shown: unknown[] = [];
	const unsubscribe = page.api
		.query('meals')
		.subscribe(output => shown.push(output));
	page.api.query('others').subscribe(() => {});
	await settled();
	const ranAs = page.calls.map(({ args }) => args[2]);
	assert.equal(new Set(ranAs).size, 2, 'each goes by a name of its own');

	page.calls.pop();
	meals = ['sopa'];
	page.outdated();
	await settled();
	assert.deepEqual(shown, [['arròs'], ['sopa']]);

	unsubscribe();
	unsubscribe();
	await settled();
	assert.deepEqual(
		page.calls.filter(({ method }) => method === 'unfollowQuery'),
		[{ method: 'unfollowQuery', args: [ranAs[0]] }],
	);
	page.outdated();
	await settled();
	assert.equal(shown.length, 2);
});

test('a query stopped before it answers is unfollowed once it does', async () => {
	let answer = () => {};
	const page = toolPage(({ method }) =>
		method === 'query'
			? new Promise(
					resolve => (answer = () => resolve({ output: 1, reads: [] })),
				)
			: null,
	);
	page.api.query('meals').subscribe(() => assert.fail('it was stopped'))();
	await settled();
	assert.equal(page.calls.length, 1);
	answer();
	await settled();
	assert.equal(page.calls[1].method, 'unfollowQuery');
});
