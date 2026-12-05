/* global window */
// The only way out of a tool's sandbox: every call is a message to the app
// that hosts the tool, and every answer is a message back.
const pendingCalls = new Map();
const logListeners = new Map();
let lastId = 0;

window.addEventListener('message', event => {
	if (event.source !== window.parent) return;
	const message = event.data;
	if (message.kind === 'result') settleCall(message);
	if (message.kind === 'logs') logListeners.get(message.subscription)?.(message.logs);
});

function settleCall({ id, error, value }) {
	const call = pendingCalls.get(id);
	pendingCalls.delete(id);
	if (error === undefined) call?.resolve(value);
	else call?.reject(new Error(error));
}

function send(message) {
	window.parent.postMessage({ eines: true, ...message }, '*');
}

function call(method, ...args) {
	return new Promise((resolve, reject) => {
		const id = ++lastId;
		pendingCalls.set(id, { resolve, reject });
		send({ kind: 'call', id, method, args });
	});
}

/**
 * Resolves with the ref of the topic of this type and key, the same on every
 * device that has the tool, and follows it. The empty key is the one topic of
 * that type the whole tool shares; other keys make more, for example one per
 * game, or one per item (`topic('comments', itemHash)`).
 */
export const topic = (topicType, key = '') => call('topic', topicType, key);

/** Resolves with `{ ref, topicType, key }` for every topic this device follows. */
export const listTopics = () => call('listTopics');

/**
 * Publishes an operation. `refs` are hashes of the operations this one is
 * about (a reply, an edit). Rejects if the tool's rules refuse it.
 */
export const createOperation = (ref, opType, payload, refs = []) =>
	call('createOperation', ref, opType, payload, refs);

/** Resolves with `{ name, avatarBlobHash }` of the person using the tool. */
export const profile = () => call('profile');

/** A URL the tool can show a blob with, for example as an `<img>` source. */
export const blobUrl = blobHash => `./__eines/blobs/${blobHash}`;

/**
 * Calls `onLogs` with the topic's logs, now and after each change. There is
 * one log per author: `{ author, ops }[]`, each with that author's valid
 * operations, oldest first: `{ hash, author, timestamp, type, payload, deps }`.
 * Returns a function that stops listening.
 */
export function subscribeLogs(ref, onLogs) {
	const subscription = ++lastId;
	logListeners.set(subscription, onLogs);
	send({ kind: 'subscribe', subscription, ref });
	return () => {
		logListeners.delete(subscription);
		send({ kind: 'unsubscribe', subscription });
	};
}
