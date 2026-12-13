/* global window, Blob, btoa */
// The only way out of a tool's sandbox: every call is a message to the app
// that hosts the tool, and every answer is a message back.
const pendingCalls = new Map();
const listeners = new Map();
const ephemeralHandlers = new Set();
let lastId = 0;

window.addEventListener('message', event => {
	if (event.source !== window.parent) return;
	const message = event.data;
	if (message.kind === 'result') settleCall(message);
	if (message.kind === 'update')
		listeners.get(message.subscription)?.(message.value);
	if (message.kind === 'ephemeral') {
		for (const { topicId, handler } of ephemeralHandlers) {
			if (topicId === message.message.topicId) handler(message.message);
		}
	}
});

function settleCall({ id, error, value }) {
	const call = pendingCalls.get(id);
	pendingCalls.delete(id);
	if (error === undefined) call?.resolve(value);
	else call?.reject(new Error(error));
}

function send(message) {
	window.parent.postMessage({ toolApi: true, ...message }, '*');
}

function call(method, ...args) {
	return new Promise((resolve, reject) => {
		const id = ++lastId;
		pendingCalls.set(id, { resolve, reject });
		send({ kind: 'call', id, method, args });
	});
}

/**
 * Resolves with the id of the topic of this type and key, the same on every
 * device that has the tool, and subscribes to it. The empty key is the one topic of
 * that type the whole tool shares; other keys make more, for example one per
 * game, or one per item (`topic('comments', itemHash)`).
 */
export const topic = (topicType, key = '') => call('topic', topicType, key);

/** Resolves with `{ id, topicType, key }` for every topic this device is subscribed to. */
export const listTopics = () => call('listTopics');

/**
 * Publishes an operation. To be about other operations (a reply, an edit, a
 * vote), put their hashes in the payload: its rules can then look them up with
 * `ctx.get`, since everything this device had seen is in its causal past.
 * To carry pictures or files, store each with `storeBlob` and name their
 * hashes in `blobs`: they travel with the operation, and its rules see them
 * as `op.blobs`. Rejects if the tool's rules refuse it.
 */
export const createOperation = (
	topicId,
	opType,
	payload,
	{ blobs = [] } = {},
) => call('createOperation', topicId, opType, payload, { blobs });

/**
 * Keeps bytes on this device (a `Uint8Array`, an `ArrayBuffer` or a `Blob`),
 * `mime` saying what they are, such as 'image/jpeg', and resolves with
 * their hash. They are kept only for a while, until an operation names them
 * in its `blobs`: from then on they last as long as it does, and reach
 * everyone who gets it. A blob may weigh 16 MB.
 */
export async function storeBlob(bytes, mime = '') {
	if (bytes instanceof Blob) bytes = await bytes.arrayBuffer();
	return call('storeBlob', toBase64(new Uint8Array(bytes)), mime);
}

function toBase64(bytes) {
	let binary = '';
	for (let at = 0; at < bytes.length; at += 0x8000) {
		binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
	}
	return btoa(binary);
}

/**
 * Resolves with the id of the person using the tool: the `author` of the
 * operations they write, and their `member` id in private topics. The app
 * keeps no names or photos; a tool that shows them keeps its own.
 */
export const me = () => call('me');

/**
 * A URL the tool can show a blob with, for example as an `<img>` source:
 * one it stored, or one an operation names, once it is on this device. One
 * that has not arrived yet is not found, and arrives a moment later.
 */
export const blobUrl = blobHash => `./__blobs/${blobHash}`;

/**
 * Calls `onLogs` with the topic's logs, now and after each change. There is
 * one log per author: `{ author, ops }[]`, each with that author's valid
 * operations, oldest first: `{ hash, author, timestamp, type, payload, blobs, rules }`.
 * Returns a function that stops listening.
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
export const subscribeLogs = (topicId, onLogs) =>
	listen('logs', topicId, onLogs);

/**
 * Sends a short-lived message to everyone who has the tool open on the topic
 * right now, such as a move while both play, or "typing…". It is never
 * stored and does not reach anyone later: what must last is an operation.
 * `messageType` needs `topics/<topicType>/ephemeral/<messageType>/schema.json`,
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

function listen(what, topicId, onValue) {
	const subscription = ++lastId;
	listeners.set(subscription, onValue);
	send({ kind: 'subscribe', what, subscription, topicId });
	return () => {
		listeners.delete(subscription);
		send({ kind: 'unsubscribe', subscription });
	};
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
 * Calls `onMembers` with `{ member, access }[]`, who is in the private topic,
 * now and after each change. It is empty until this device is in it. Returns a
 * function that stops listening.
 */
export const subscribeMembers = (topicId, onMembers) =>
	listen('members', topicId, onMembers);
