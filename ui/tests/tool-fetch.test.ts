import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const FETCH = readFileSync(
	new URL('../../toolkit/fetch.js', import.meta.url),
	'utf8',
);

interface Sent {
	url: string;
	method: string;
	headers: [string, string][];
	body: Uint8Array | null;
}

/** `fetch` as a tool's page has it, with `answer` for the app. */
function toolFetch(answer: (sent: Sent) => object | Promise<object>) {
	const filesFetched: unknown[] = [];
	const window = {
		Request,
		document: { baseURI: 'http://tool.songs.localhost/index.html' },
		fetch: async (input: unknown) => {
			filesFetched.push(input);
			return new Response('a file');
		},
	};
	const loadToolApi = async () => ({
		sendHttpRequest: async (sent: Sent) => ({
			url: sent.url,
			status: 200,
			statusText: 'OK',
			headers: [],
			body: new Uint8Array(),
			...(await answer(sent)),
		}),
	});
	new Function(
		'window',
		'location',
		'loadToolApi',
		FETCH.replace('import(toolApi)', 'loadToolApi()'),
	)(
		window,
		{
			origin: 'http://tool.songs.localhost',
			href: 'http://tool.songs.localhost/index.html',
		},
		loadToolApi,
	);
	return { fetch: window.fetch as unknown as typeof fetch, filesFetched };
}

test("the tool's own files are not the app's to fetch", async () => {
	const { fetch, filesFetched } = toolFetch(() => assert.fail('it was sent'));
	assert.equal(await (await fetch('./words.json')).text(), 'a file');
	await fetch('data:text/plain,hola');
	assert.equal(filesFetched.length, 2);
});

test('a request is sent as it was made, however it was made', async () => {
	const sent: Sent[] = [];
	const { fetch } = toolFetch(request => {
		sent.push(request);
		return {};
	});
	const url = 'https://lrclib.net/api';
	await fetch(url, null as unknown as undefined);
	await fetch(new URL(url), {
		method: 'POST',
		headers: { cookie: 'a=b' },
		body: new URLSearchParams({ q: 'cançó' }),
	});
	await fetch(new Request(url, { method: 'PUT', body: 'hola' }));
	const [plain, form, asRequest] = sent;
	assert.deepEqual([plain.method, plain.body], ['GET', null]);
	assert.deepEqual(new Map(form.headers).get('cookie'), 'a=b');
	assert.match(new Map(form.headers).get('content-type')!, /urlencoded/);
	const text = (bytes: Uint8Array | null) => new TextDecoder().decode(bytes!);
	assert.equal(text(form.body), 'q=can%C3%A7%C3%B3');
	assert.deepEqual([asRequest.method, text(asRequest.body)], ['PUT', 'hola']);
});

test('the response is one of the browser', async () => {
	const { fetch } = toolFetch(({ url }) =>
		url.endsWith('/gone')
			? { status: 204, body: new Uint8Array() }
			: {
					url: 'https://lrclib.net/moved',
					status: 404,
					headers: [['content-type', 'application/json']],
					body: new TextEncoder().encode('{"a":1}'),
				},
	);
	const response = await fetch('https://lrclib.net/');
	assert.ok(response instanceof Response);
	assert.deepEqual(
		[response.ok, response.status, response.url, response.redirected],
		[false, 404, 'https://lrclib.net/moved', true],
	);
	assert.deepEqual(await response.json(), { a: 1 });
	assert.equal((await fetch('https://lrclib.net/gone')).status, 204);
});

test('what fails is a TypeError that says where the tool called it', async () => {
	const { fetch } = toolFetch(() => Promise.reject(new Error('no way')));
	async function searchLyrics() {
		await fetch('https://lrclib.net/');
	}
	await assert.rejects(searchLyrics(), (error: Error) => {
		assert.ok(error instanceof TypeError);
		assert.equal(error.message, 'no way');
		assert.match(error.stack!, /searchLyrics/);
		return true;
	});
});
