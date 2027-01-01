/* global window, Blob, atob, btoa, console, setTimeout, DOMException, URLSearchParams */
// The only way out of a tool's sandbox: every call is a message to the app
// that hosts the tool, and every answer is a message back.
const pendingCalls = new Map();
const membersChangedHandlers = new Set();
const ephemeralHandlers = new Set();
const newOperationsHandlers = new Set();
const liveQueries = new Set();
const READ_ONCE = Symbol('read once');
let lastId = 0;

window.addEventListener('message', event => {
	if (event.source !== window.parent) return;
	const message = event.data;
	if (message.kind === 'result') settleCall(message);
	if (message.kind === 'membersChanged') {
		tellLiveQueries({ kind: 'members', topicId: message.topicId });
		for (const handler of membersChangedHandlers)
			handler({ topicId: message.topicId });
	}
	if (message.kind === 'newOperations') {
		tellLiveQueries({ kind: 'topic', topicId: message.grown.topicId });
		for (const handler of newOperationsHandlers) handler(message.grown);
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
 * nobody writes: `me()` resolves with `null`, and a call that would write,
 * such as `createOperation`, offers the app and then rejects. A tool may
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
 * with it, and again each time something it read changes and it returns
 * something else. It gives back a function that stops it. Nothing runs until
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
		liveQueries.delete(live);
		live.stop();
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
	#isStopped = false;

	constructor(name, input, onOutput, onError) {
		this.#name = name;
		this.#input = input;
		this.#onOutput = onOutput;
		this.#onError = onError;
	}

	stop() {
		this.#isStopped = true;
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
		let answer;
		let failure;
		try {
			answer = await call('query', this.#name, this.#input);
		} catch (error) {
			failure = error;
		}
		this.#isRunning = false;
		if (this.#isStopped) return;
		this.#reads = answer?.reads ?? null;
		if (answer) this.#tellIfNew(answer.output);
		else callTool(this.#onError, failure);
		// The tool may have stopped it, just now.
		if (this.#isStopped) return;
		if (this.#changedMeanwhile.some(changed => this.#hasRead(changed)))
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

/**
 * Resolves with the id of the topic of this type and key, the same on every
 * device that has the tool, and subscribes to it. The empty key is the one topic of
 * that type the whole tool shares; other keys make more, for example one per
 * game, or one per item (`topic('comments', itemHash)`).
 */
export const topic = (topicType, key = '') => call('topic', topicType, key);

/** Resolves with `{ kind: "open", id, topicType, key }` or `{ kind: "space", id, topicType }` for every topic this device is subscribed to. */
export const listTopics = () => call('listTopics');

/**
 * Publishes an operation. To be about other operations (a reply, an edit, a
 * vote), put their hashes in the payload: its rules can then look them up with
 * `ctx.get`, which always answers an operation. A device that gets it before
 * what it names holds it until that arrives and is judged; naming one that
 * was refused, or one written under later rules, refuses it, and one of
 * another topic is never answered. Every reason is listed under "When an
 * operation is refused" in the tool editor's instructions. To carry pictures or
 * files, store each with `storeBlob` and name their hashes in `blobs`: they
 * travel with the operation, and its rules see them as `op.blobs`. In a
 * private topic, each must have been stored for it:
 * `storeBlob(bytes, mime, { topic: topicId })`. Rejects if the tool's rules
 * refuse it, or name an operation this device does not have.
 *
 * The rules see `{ author, type, payload, blobs, rules }`, of this operation
 * and of those `ctx.get` answers: no `hash` and no `timestamp`, which signing
 * adds after the rules are asked. A rule that needs a time reads it from the
 * payload.
 */
export const createOperation = (
	topicId,
	opType,
	payload,
	{ blobs = [] } = {},
) => call('createOperation', topicId, opType, payload, { blobs });

/**
 * Keeps bytes on this device (a `Uint8Array`, an `ArrayBuffer`, a `Blob`, or
 * text in base64, as another tool's function gives them),
 * `mime` saying what they are, such as 'image/jpeg', and resolves with
 * their hash. They are kept while the tool is open, until an operation
 * names them in its `blobs`: from then on they last as long as it does, and
 * reach everyone who gets it. A blob may weigh 50 MB.
 *
 * `topic` is the id of the topic whose operation will name them. A private
 * topic needs it: the bytes are encrypted for its members before they are
 * kept, and only an operation in that topic can name them.
 */
export async function storeBlob(bytes, mime = '', { topic } = {}) {
	if (bytes instanceof Blob) bytes = await bytes.arrayBuffer();
	const base64 =
		typeof bytes === 'string' ? bytes : toBase64(new Uint8Array(bytes));
	return call('storeBlob', base64, mime, { topic });
}

function toBase64(bytes) {
	let binary = '';
	for (let at = 0; at < bytes.length; at += 0x8000) {
		binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
	}
	return btoa(binary);
}

/**
 * Calls the function that `external-functions/<name>.json` defines on one of
 * the person's other tools, and resolves with what it returns. The app
 * asks the person which may answer the first time, over the tool, so this can
 * take as long as they do. What answers is what that tool has on this device
 * now: call again for what changes. Rejects if the tool that answers fails,
 * and if none does: no tool can, or the person lets none. With the id of a
 * tool in `tool`, only that one is asked about and may answer.
 */
export const callOne = (name, input = {}, { tool } = {}) =>
	call('callOne', name, input, { tool });

/**
 * Calls it on every one of the person's other tools that can answer and that
 * they let, and resolves with `{ tool: { id, name }, output }[]`, with `error`
 * in place of `output` for one that failed, and empty if none answers. Only
 * for what reads: what writes is called with `callOne`.
 */
export const callAll = (name, input = {}) => call('callAll', name, input);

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
 * Resolves with the id of the person using the tool: the `author` of the
 * operations they write, and their `member` id in private topics. Their name
 * and photo come from the function `identity` of another of their tools, once
 * they allow it (`callOne`); a tool that shows them keeps its own copy. `null`
 * for someone only looking (`readOnly`): there, a call that would write
 * offers the app, then rejects.
 */
export const me = () => call('me');

/**
 * Resolves with the id of the tool this one was cloned from, for `callOne` to
 * ask it for what it has. Only on the device of whoever cloned it, while it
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
 * Resolves with every log of the topic and how many operations each holds:
 * `{ logId, author, length }[]`. A log is one run of an author's valid
 * operations, oldest first, and is named by its `logId`: an author may have
 * more than one in a topic.
 */
export const allLogsForTopic = topicId => call('allLogsForTopic', topicId);

/**
 * Resolves with the log's operations at positions `start` up to, not
 * including, `end`, counting from 0:
 * `{ hash, author, timestamp, type, payload, blobs, rules, logId, position }`.
 * Keeping them by `position` makes reading a range twice harmless.
 *
 * `rules` is how to tell data written before the tool's rules changed from
 * today's. Nothing already written is ever rewritten: each operation stays
 * as its author signed it, valid by the rules it was written
 * under, and `rules` is the hash of those rules. The earlier ones are the
 * folder names in this tool's own `history/`, which the app fills in each
 * time a version changes the rules: `if (op.rules === '<that hash>')` it has
 * the old shape. Often the data says enough by itself
 * (`op.payload.quantity ?? 1`). The same goes for what `ctx.get` answers
 * inside the rules.
 */
export const getLog = (topicId, logId, start, end) =>
	call('getLog', topicId, logId, start, end);

/**
 * Resolves with the log's operations whose `timestamp` is `startTimestamp`
 * or later and before `endTimestamp`, in the log's order. Leave either out
 * (`null`) for no limit on that side. Timestamps are in microseconds, as
 * each operation's own, and are what its author's device said: a clock that
 * is wrong puts an operation at the wrong time.
 */
export const getLogByTimestamp = (
	topicId,
	logId,
	startTimestamp = null,
	endTimestamp = null,
) => call('getLogByTimestamp', topicId, logId, startTimestamp, endTimestamp);

/**
 * Calls `onNew` with `{ topicId, logId, author, length }` each time a log
 * has new operations, in any topic this device is subscribed to: `length` is
 * how many it holds now, and `getLog` reads those not read yet. A `length`
 * no greater than what was read says nothing new. Returns a function that
 * stops listening.
 */
export function onNewOperations(onNew) {
	newOperationsHandlers.add(onNew);
	return () => newOperationsHandlers.delete(onNew);
}

/**
 * Follows everything in a topic. Calls `onLogs(logs, ops)` once it has read
 * them, and again after each change: `logs` is `{ logId, author, ops }[]`,
 * each with every operation of that log, oldest first, in no order between
 * logs; `ops` is every operation of the topic in an order that is the same
 * on every device, by `timestamp`, then by `hash`. Returns a function that
 * stops it.
 *
 * To read only part of a topic, use `allLogsForTopic`, `getLog`,
 * `getLogByTimestamp` and `onNewOperations`, which this is made of.
 */
export function topicLogs(topicId, onLogs) {
	const logs = new Map();
	let following = true;
	let readAll = false;

	const callOnLogsWithAllRead = () => {
		if (!following || !readAll) return;
		const all = [...logs.values()].map(log => ({ ...log, ops: [...log.ops] }));
		const inOrder = all
			.flatMap(log => log.ops)
			.sort(
				(a, b) => a.timestamp - b.timestamp || a.hash.localeCompare(b.hash),
			);
		callTool(onLogs, all, inOrder);
	};

	async function read({ logId, author, length }) {
		if (!logs.has(logId)) logs.set(logId, { logId, author, ops: [] });
		const { ops } = logs.get(logId);
		if (length <= ops.length) return;
		for (const op of await getLog(topicId, logId, ops.length, length)) {
			ops[op.position] = op;
		}
		callOnLogsWithAllRead();
	}

	// Listening before the first read, so nothing written in between is missed.
	const stopListening = onNewOperations(grown => {
		if (grown.topicId === topicId) read(grown).catch(console.error);
	});
	allLogsForTopic(topicId)
		.then(all => Promise.all(all.map(read)))
		.then(() => {
			readAll = true;
			callOnLogsWithAllRead();
		})
		.catch(console.error);

	return () => {
		following = false;
		stopListening();
	};
}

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

/**
 * Starts a private topic of this type (one with `"private": true`) and
 * resolves with its id. Only its members can read or write it, and this
 * device is its first, able to add others. Share the id so others can call
 * `joinSpace(topicType, topicId)` and wait to be added.
 */
export const createSpace = topicType => call('createSpace', topicType);

/**
 * Subscribes to the private topic with this id, someone else started, and resolves
 * with the id. It stays empty until someone in it adds this device.
 */
export const joinSpace = (topicType, topicId) =>
	call('joinSpace', topicType, topicId);

/**
 * Resolves with this device's key bundle: what a member of a private topic
 * needs to add it. How it gets to them is up to the tool, for example in an
 * operation in a public topic.
 */
export const myKeyBundle = () => call('myKeyBundle');

/**
 * Adds whoever the key bundle belongs to into the private topic, and resolves
 * with their member id. `access` is 'read', 'write' or 'manage' (may add and
 * remove others).
 */
export const addMember = (topicId, keyBundle, access = 'write') =>
	call('addMember', topicId, keyBundle, access);

/** Removes a member: what is written from then on is out of their reach. */
export const removeMember = (topicId, member) =>
	call('removeMember', topicId, member);

/**
 * Resolves with `{ member, access }[]`: who is in the private topic now. It
 * is empty until this device is in it.
 */
export const getMembers = topicId => call('getMembers', topicId);

/**
 * Calls `onChanged` with `{ topicId }` each time the members of a private
 * topic change: `getMembers` then says who they are. Returns a function
 * that stops listening.
 */
export function onMembersChanged(onChanged) {
	membersChangedHandlers.add(onChanged);
	return () => membersChangedHandlers.delete(onChanged);
}

/**
 * Follows who is in a private topic. Calls `onMembers` with
 * `{ member, access }[]` once it has read them, and again after each change.
 * Returns a function that stops it.
 */
export function topicMembers(topicId, onMembers) {
	let following = true;
	let lastAsked = 0;

	async function read() {
		const asked = ++lastAsked;
		const members = await getMembers(topicId);
		// Two reads may answer out of order: only the newest counts.
		if (following && asked === lastAsked) onMembers(members);
	}

	const stopListening = onMembersChanged(changed => {
		if (changed.topicId === topicId) read().catch(console.error);
	});
	read().catch(console.error);

	return () => {
		following = false;
		stopListening();
	};
}
