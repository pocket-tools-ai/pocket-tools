/* global window, Blob, atob, btoa, console, setTimeout, DOMException, URLSearchParams */
// The only way out of a tool's sandbox: every call is a message to the app
// that hosts the tool, and every answer is a message back.
const pendingCalls = new Map();
const ephemeralHandlers = new Set();
const liveQueries = new Set();
const READ_ONCE = Symbol('read once');
let lastId = 0;
// Another page may show the same tool.
const pageId = Math.random().toString(36).slice(2);
let liveQueriesCount = 0;
const trace = (window.__trace = []);
const note = (...what) => trace.push([Math.round(window.performance.now()), ...what].join(' ').slice(0, 260));

window.addEventListener('message', event => {
	if (event.source !== window.parent) return;
	const message = event.data;
	note('IN', JSON.stringify(message));
	if (message.kind === 'result') settleCall(message);
	if (message.kind === 'membersChanged') {
		tellLiveQueries({ kind: 'members', topicId: message.topicId });
	}
	if (message.kind === 'queryOutdated') {
		for (const live of liveQueries) live.hearOutdated(message.followedAs);
	}
	if (message.kind === 'newOperations') {
		tellLiveQueries({ kind: 'topic', topicId: message.grown.topicId });
	}
	if (message.kind === 'ephemeral') {
		for (const { topicId, handler } of ephemeralHandlers) {
			if (topicId === message.message.topicId) handler(message.message);
		}
	}
});

function settleCall({ id, error, value }) {
	const call = pendingCalls.get(id);
	pendingCalls.delete(id);
	if (!call) return;
	if (error === undefined) call.resolve(value);
	else call.reject(callFailure(call, error));
}

// Its message is the app's, as it always was: tools may compare it. Its
// stack says which call failed, and where in the tool it was made, not where
// its answer arrived, which is the same for every call.
function callFailure({ method, calledFrom }, error) {
	const toolStackLines = String(calledFrom.stack ?? '')
		.split('\n')
		.filter(
			line =>
				line.trim() && line.trim() !== 'Error' && !line.includes('__api.js'),
		);
	const failure = new Error(error);
	failure.stack = [`Error: ${method} failed: ${error}`, ...toolStackLines].join(
		'\n',
	);
	return failure;
}

function send(message) {
	window.parent.postMessage({ toolApi: true, ...message }, '*');
}

function call(method, ...args) {
	return sendAndAwaitResult(method, { kind: 'call', method, args });
}

function sendAndAwaitResult(method, message, abandoned) {
	const calledFrom = new Error();
	return new Promise((resolve, reject) => {
		const id = ++lastId;
		pendingCalls.set(id, { resolve, reject, method, calledFrom });
		note('OUT', id, JSON.stringify(message));
		send({ ...message, id });
		abandoned?.addEventListener('abort', () => send({ kind: 'abandon', id }), {
			once: true,
		});
	});
}

const notAllowedError = message => new DOMException(message, 'NotAllowedError');

// The browser doesn't ask the person which tool may listen: the app does, and
// refuses every request it was not told to expect.
function askTheAppBeforeTheMicrophone(devices) {
	const getUserMedia = devices.getUserMedia.bind(devices);
	devices.getUserMedia = async constraints => {
		if (constraints?.audio) await askAppToExpectMicrophoneRequest();
		return getUserMedia(constraints);
	};
}

async function askAppToExpectMicrophoneRequest() {
	if (readOnly) {
		offerApp();
		throw notAllowedError('only the app has a microphone for a tool');
	}
	const asked = sendAndAwaitResult('getUserMedia', { kind: 'microphone' });
	await asked.catch(error => {
		throw notAllowedError(error.message);
	});
}

// There is none where the page is not secure.
if (window.navigator.mediaDevices)
	askTheAppBeforeTheMicrophone(window.navigator.mediaDevices);

/**
 * Tells whoever shows the tool where in it the person is now, such as
 * `/item/abc/`, each time that changes. A link to the tool then opens there,
 * where the tool finds it as `route` in its address:
 * `new URLSearchParams(location.search).get('route')`.
 */
export function showingRoute(route) {
	send({ kind: 'route', route: String(route) });
}

/**
 * Offers the person a link to one thing in the tool, such as an event of a
 * calendar: it opens the tool at `route` (`/event/abc/`), as
 * `showingRoute` says, and `title` says what it is (`Dinner on Friday`).
 * Resolves once it is offered: the person chooses whether and how to send it.
 */
export const share = ({ route, title } = {}) =>
	sendAndAwaitResult('share', {
		kind: 'share',
		route: route == null ? null : String(route),
		title: title == null ? null : String(title),
	});

/**
 * Whether the tool is only being looked at: opened from its link on the
 * web, by someone without the app. Everything reads as in the app, but
 * nobody writes: in a query `ctx.me()` is `null`, and `mutate` offers the app
 * and then rejects. A tool may
 * hide or change what writes when this is true; one that keeps it shows
 * whoever taps it how to get the app.
 */
export const readOnly =
	new URLSearchParams(window.location.search).get('readOnly') === '1';

/**
 * Offers the app to someone only looking (`readOnly`), as a call that would
 * write does: says what the app is for and where to get it. Nothing happens
 * in the app itself.
 */
export function offerApp() {
	send({ kind: 'offerApp' });
}

/**
 * What the tool's own `queries/<name>/index.js` returns for `input`, as a
 * store with Svelte's contract: `subscribe(onOutput)` calls `onOutput(output)`
 * with it, and again each time something it read changes, in this tool or in
 * another, and it returns something else. It gives back a function that stops it. Nothing runs until
 * someone subscribes, and nothing is given until it has run. What fails goes
 * to `onError`, and it goes on following.
 *
 * `await get(query(name, input))` is for reading it only once.
 */
export function query(name, input = {}, { onError = console.error } = {}) {
	return {
		subscribe: onOutput => followQuery(name, input, onOutput, onError),
		[READ_ONCE]: async () => (await call('query', name, input)).output,
	};
}

/** Reads a query once: resolves with its output, or rejects if it fails. */
export const get = aQuery => aQuery[READ_ONCE]();

/**
 * Runs the tool's own `mutations/<name>/index.js` and resolves with what it returns,
 * once all it wrote is published. Rejects if it throws or the tool's rules
 * refuse what it writes: then nothing was published. `input` is JSON, and can
 * have files (`Blob`, `File`, `Uint8Array`) anywhere in it: the mutation keeps them with
 * `ctx.storeBlob(input.photo, { topic })`.
 */
export async function mutate(name, input = {}) {
	const files = [];
	const withStandIns = replaceFiles(input, files);
	try {
		// Someone only looking is offered the app: no need to send the files.
		const sent = readOnly ? [] : await Promise.all(files.map(readFile));
		return await call('mutate', name, withStandIns, sent);
	} finally {
		// Also when it fails: a topic it started stays.
		tellLiveQueries({ kind: 'listOfTopics' });
	}
}

function replaceFiles(value, files) {
	if (value instanceof ArrayBuffer || ArrayBuffer.isView(value))
		value = new Blob([value]);
	if (value instanceof Blob) return { $file: files.push(value) - 1 };
	if (Array.isArray(value)) return value.map(item => replaceFiles(item, files));
	if (value === null || typeof value !== 'object') return value;
	// As JSON would: a date, for one, says itself how it is written.
	if (typeof value.toJSON === 'function') return value.toJSON();
	return Object.fromEntries(
		Object.entries(value)
			.filter(([, field]) => field !== undefined)
			.map(([name, field]) => [name, replaceFiles(field, files)]),
	);
}

const readFile = async file => ({
	bytes: toBase64(new Uint8Array(await file.arrayBuffer())),
	mime: file.type,
});

function followQuery(name, input, onOutput, onError = console.error) {
	const live = new LiveQuery(name, input, onOutput, onError);
	liveQueries.add(live);
	live.run();
	return () => {
		if (liveQueries.delete(live)) live.stop();
	};
}

function tellLiveQueries(changed) {
	for (const live of liveQueries) live.hear(changed);
}

class LiveQuery {
	#name;
	#input;
	#onOutput;
	#onError;
	// `null` until it has run well: then whatever changes may matter.
	#reads = null;
	#lastOutput;
	#isRunning = false;
	#changedMeanwhile = [];
	#isOutdated = false;
	#isStopped = false;
	// What the app calls it by when it says that something changed elsewhere.
	#followedAs = `${pageId}-${++liveQueriesCount}`;

	constructor(name, input, onOutput, onError) {
		this.#name = name;
		this.#input = input;
		this.#onOutput = onOutput;
		this.#onError = onError;
	}

	stop() {
		this.#isStopped = true;
		// Else once it answers: the app may not follow it yet.
		if (!this.#isRunning) this.#unfollow();
	}

	#unfollow() {
		call('unfollowQuery', this.#followedAs).catch(console.error);
	}

	hearOutdated(followedAs) {
		if (followedAs !== this.#followedAs) return;
		if (this.#isRunning) this.#isOutdated = true;
		else this.run();
	}

	hear(changed) {
		// What it reads this time is known once it answers.
		if (this.#isRunning) this.#changedMeanwhile.push(changed);
		else if (this.#hasRead(changed)) this.run();
	}

	#hasRead({ kind, topicId }) {
		return (
			this.#reads === null ||
			this.#reads.some(read => read.kind === kind && read.topicId === topicId)
		);
	}

	async run() {
		this.#isRunning = true;
		this.#changedMeanwhile = [];
		this.#isOutdated = false;
		let answer;
		let failure;
		try {
			answer = await call('query', this.#name, this.#input, this.#followedAs);
		} catch (error) {
			failure = error;
		}
		this.#isRunning = false;
		if (this.#isStopped) {
			this.#unfollow();
			return;
		}
		this.#reads = answer?.reads ?? null;
		if (answer) this.#tellIfNew(answer.output);
		else callTool(this.#onError, failure);
		// The tool may have stopped it, just now.
		if (this.#isStopped) return;
		if (
			this.#isOutdated ||
			this.#changedMeanwhile.some(changed => this.#hasRead(changed))
		)
			this.run();
	}

	#tellIfNew(output) {
		const asJson = JSON.stringify(output);
		if (asJson === this.#lastOutput) return;
		this.#lastOutput = asJson;
		callTool(this.#onOutput, output);
	}
}

// What fails in the tool is not a read that failed: it comes out as uncaught,
// for the app to see.
function callTool(handler, ...args) {
	try {
		handler(...args);
	} catch (error) {
		setTimeout(() => {
			throw error;
		});
	}
}

function toBase64(bytes) {
	let binary = '';
	for (let at = 0; at < bytes.length; at += 0x8000) {
		binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
	}
	return btoa(binary);
}

/** For `outside-links.js` alone: a tool has links, or calls `window.open`. */
export const openOutsideLink = url =>
	sendAndAwaitResult('openOutsideLink', { kind: 'outsideLink', url });

/** For `fetch.js` alone: a tool calls `fetch`. */
export async function sendHttpRequest({ body, ...request }, abandoned) {
	const args = [{ ...request, body: body && toBase64(body) }];
	const answer = await sendAndAwaitResult(
		'httpRequest',
		{ kind: 'call', method: 'httpRequest', args },
		abandoned,
	);
	return { ...answer, body: fromBase64(answer.body) };
}

/** For `external-pages.js` alone: a tool writes an `<iframe>`. Resolves with
 * the address, in the tool's folder, that shows the page. */
export const openExternalPage = async url =>
	`./__external-pages/${await call('openExternalPage', url)}`;

function fromBase64(base64) {
	const binary = atob(base64);
	const bytes = new Uint8Array(binary.length);
	for (let at = 0; at < binary.length; at += 1)
		bytes[at] = binary.charCodeAt(at);
	return bytes;
}

/**
 * Resolves with the id of the tool this one was cloned from, for a query to
 * ask it for what it has (`ctx.queryTool`). Only on the device of whoever cloned it, while it
 * has the original: for anyone else, a tool that is no clone and one in the
 * tool editor, `null`.
 */
export const clonedFrom = () => call('clonedFrom');

// From `texts.js`, which the page loads before any code of its own.
const toolTexts = window.toolTexts ?? { language: null, messages: {} };

/**
 * The language the tool is shown in, such as `ca`: the first of the person's
 * that it has, or else the one it was made in. For what the browser words by
 * itself, as `new Intl.DateTimeFormat(language)`, so that all the tool is in
 * the same one. `undefined`, which there means the device's own, in a tool
 * whose manifest has no `language`.
 */
export const language = toolTexts.language ?? undefined;

const has = (object, key) => Object.prototype.hasOwnProperty.call(object, key);

/**
 * The message `key` of `translations/<language>.json`, with each `{name}` in
 * it replaced by that of `values`. One with plural forms goes by
 * `values.count`: `translate('songs', { count: 3 })`. Values are shown as they
 * are given: a date or an amount comes already worded in `language`. It is
 * text, not markup.
 */
export function translate(key, values = {}) {
	const message = has(toolTexts.messages, key)
		? toolTexts.messages[key]
		: undefined;
	if (message === undefined)
		throw new Error(`translations/ has no message ${key}`);
	const text =
		typeof message === 'string' ? message : pluralForm(key, message, values);
	return text.replace(/\{(\w+)\}/g, (placeholder, name) =>
		has(values, name) ? String(values[name]) : placeholder,
	);
}

function pluralForm(key, forms, { count }) {
	if (count === undefined)
		throw new Error(`the message ${key} has plural forms, so it needs a count`);
	const form = new Intl.PluralRules(language).select(Number(count));
	return forms[form] ?? forms.other;
}

/** The tool's `manifest.json`, `{ name, icon }`, which is not among the files
 * a page can load: what it is called, in `language`, for wherever it shows its
 * own name. */
export const manifest = async () => ({
	...(await call('manifest')),
	...(toolTexts.name === undefined ? {} : { name: toolTexts.name }),
});

/**
 * A URL the tool can show a blob with, for example as an `<img>` source:
 * one it stored, or one an operation names, once it is on this device. One
 * that has not arrived yet is not found, and arrives a moment later.
 */
export const blobUrl = blobHash => `./__blobs/${blobHash}`;

/**
 * Sends a short-lived message to everyone who has the tool open on the topic
 * right now, such as a move while both play, or "typing…". It is never
 * stored and does not reach anyone later: what must last is an operation.
 * `messageType` needs `rules/topics/<topicType>/ephemeral/<messageType>/schema.json`,
 * and the payload must fit it. In a private topic, only members who may write
 * can send. Rejects if it is refused, or weighs more than 4 KB as JSON.
 */
export const sendEphemeral = (topicId, messageType, payload) =>
	call('sendEphemeral', topicId, messageType, payload);

/**
 * Calls `onMessage` with each short-lived message that arrives on the topic
 * while the tool is open: `{ topicId, author, timestamp, type, payload }`,
 * already checked against its type's schema. Messages this device sent do
 * not come back. Returns a function that stops listening.
 */
export function onEphemeral(topicId, onMessage) {
	const entry = { topicId, handler: onMessage };
	ephemeralHandlers.add(entry);
	return () => ephemeralHandlers.delete(entry);
}
