// The text of a document, that several people write at once. Loro merges what
// each one does; here it is saved and sent. Nothing here knows of the page.
import { get, mutate, onEphemeral, query, readOnly, sendEphemeral } from './__api.js';
import { fromBase64, isBase64, toBase64 } from './base64.js';
import { makeTextBe } from './differences.js';
import { sayItWasNotSaved } from './lib/screens.js';
import { followSavedChanges } from './saved-changes.js';
import loadLoro, { Cursor, LoroDoc, UndoManager } from './lib/loro/index.js';

const SAVE_AFTER = 1000;
const SEND_AFTER = 150;
const SUM_UP_AFTER = 15_000;
const TRY_AGAIN_AFTER = 5000;
const CHANGES_BETWEEN_SNAPSHOTS = 100;
// So that what is pasted fits in the operations and messages it is split into, as `schema.json` limits them.
const MOST_EDITS_IN_A_CHANGE = 5000;
const LONGEST_MESSAGE = 3000;
const LONGEST_SUM_UP = 50_000;
const LONGEST_BEGINNING = 200;

// Cut in the middle of an emoji, it could not be written.
const startOf = (text, length) => text.slice(0, length).replace(/[\ud800-\udbff]$/, '');

let loroIsLoaded;

async function newDoc() {
	await (loroIsLoaded ??= loadLoro());
	const doc = new LoroDoc();
	doc.configTextStyle({ bold: { expand: 'after' }, italic: { expand: 'after' }, line: { expand: 'none' } });
	return doc;
}

/** The text, as `toDelta` gives it, that these updates in base64 add up to. */
export async function textFromUpdates(updates) {
	const doc = await newDoc();
	doc.importBatchDetailed(updates.map(fromBase64));
	return doc.getText('body').toDelta();
}

// Only one person's: everybody else's is in their logs already.
const editsOf = (doc, peer, from, to) => toBase64(doc.export({ mode: 'updates-in-range', spans: [{ id: { peer, counter: from }, len: to - from }] }));

const summedUp = (doc, text) => ({ text: startOf(text, LONGEST_SUM_UP), edits: doc.opCount(), beginning: startOf(text.trim(), LONGEST_BEGINNING) });

/** What those updates add up to, as if one person had just written it: as `mutations/bring-in/` takes it. */
export async function textWrittenAgain(updates) {
	const written = await textFromUpdates(updates);
	const doc = await newDoc();
	const text = doc.getText('body');
	if (written.length > 0) makeTextBe(text, written, 0);
	doc.commit();
	const all = doc.version().get(doc.peerIdStr) ?? 0;
	const parts = [];
	for (let from = 0; from < all; from += MOST_EDITS_IN_A_CHANGE) parts.push(editsOf(doc, doc.peerIdStr, from, Math.min(all, from + MOST_EDITS_IN_A_CHANGE)));
	return { updates: parts, ...summedUp(doc, text.toString()) };
}

export async function openSharedText(documentHash) {
	const doc = await newDoc();
	const topicId = await get(query('topic-of', { document: documentHash }));
	const text = doc.getText('body');

	// ---- Reading ----

	let changesSinceSnapshot = 0;
	// What arrives waits here until whoever shows the text takes it: in the middle
	// of a word that a keyboard is composing, the page cannot change.
	let arrived = [];
	let tellItArrived = () => {};
	// What someone wrote that is not Loro's stays out, and the rest goes in. What
	// comes before something it needs waits inside Loro.
	function takeWhatArrived() {
		doc.importBatchDetailed(arrived);
		arrived = [];
	}
	function arrive(updates) {
		arrived.push(...updates);
		tellItArrived();
	}

	const stopReading = await followSavedChanges(documentHash, doc, ({ updates, hasSnapshot }) => {
		changesSinceSnapshot = hasSnapshot ? 0 : changesSinceSnapshot + updates.length;
		arrive(updates);
	});
	// Nobody is composing anything yet.
	takeWhatArrived();

	// ---- Saving ----

	const me = doc.peerIdStr;
	const myEdits = () => doc.version().get(me) ?? 0;
	const myEditsBetween = (from, to) => editsOf(doc, me, from, to);

	let savedEdits = 0;
	let saving = null;
	let saveTimer = null;
	let itWasSaid = false;

	async function saveChanges() {
		while (savedEdits < myEdits()) {
			const upTo = Math.min(myEdits(), savedEdits + MOST_EDITS_IN_A_CHANGE);
			try {
				await mutate('save-change', { document: documentHash, update: myEditsBetween(savedEdits, upTo) });
			} catch (error) {
				// Once: it is tried again until it is saved, even with the document closed.
				if (!itWasSaid) sayItWasNotSaved(error);
				itWasSaid = true;
				saveIn(TRY_AGAIN_AFTER);
				return false;
			}
			savedEdits = upTo;
		}
		itWasSaid = false;
		return true;
	}

	function save() {
		clearTimeout(saveTimer);
		saveTimer = null;
		return (saving ??= saveChanges().finally(() => (saving = null)));
	}

	function saveIn(delay) {
		saveTimer ??= setTimeout(save, delay);
	}

	// ---- What it all adds up to, for who does not open it ----

	let isSummedUp = true;
	let sumUpTimer;

	async function sumUp() {
		clearTimeout(sumUpTimer);
		if (isSummedUp) return;
		isSummedUp = true;
		try {
			if (!(await save())) throw new Error('what was written is not saved yet');
			const needsSnapshot = changesSinceSnapshot >= CHANGES_BETWEEN_SNAPSHOTS;
			await mutate('sum-up', { document: documentHash, ...summedUp(doc, text.toString()), ...(needsSnapshot && { snapshot: doc.export({ mode: 'snapshot' }) }) });
		} catch (error) {
			// What the person wrote is saved, or it was said that it is not.
			console.warn(error);
			sumUpLater();
		}
	}

	function sumUpLater() {
		isSummedUp = false;
		clearTimeout(sumUpTimer);
		sumUpTimer = setTimeout(sumUp, SUM_UP_AFTER);
	}

	// ---- What is being typed, before it is saved ----

	let sentEdits = 0;
	let sendTimer = null;
	let myCaret = null;

	// One that is lost, or too long to send, arrives with what is saved.
	function send() {
		sendTimer = null;
		const update = myEdits() > sentEdits ? myEditsBetween(sentEdits, myEdits()) : '';
		sentEdits = myEdits();
		sendEphemeral(topicId, 'typing', {
			...(update && update.length <= LONGEST_MESSAGE && { update }),
			...(myCaret !== null && { caret: myCaret }),
		}).catch(console.warn);
	}
	function sendSoon() {
		if (!readOnly) sendTimer ??= setTimeout(send, SEND_AFTER);
	}

	// ---- Changing ----

	// Which letter it goes after, for that is what stays when others write around it.
	const cursorAt = position => (position > 0 ? text.getCursor(position - 1, 1) : undefined);
	function positionOf(cursor) {
		if (!cursor) return 0;
		const { offset, side } = doc.getCursorPos(cursor);
		// Its letter was deleted: where it was.
		if (side !== 1) return offset;
		return offset + String.fromCodePoint(text.toString().codePointAt(offset) ?? 0).length;
	}

	// No rule checks what a message says: `null` for one that is no place in this text.
	function positionOfOther(caret) {
		try {
			return Math.min(positionOf(caret ? Cursor.decode(fromBase64(caret)) : undefined), text.length);
		} catch {
			return null;
		}
	}

	let cursorNow;
	let cursorOfWhatWasUndone;
	const undoing = new UndoManager(doc, {
		mergeInterval: 500,
		onPush: () => ({ value: null, cursors: cursorNow ? [cursorNow] : [] }),
		onPop: (_isUndo, { cursors }) => (cursorOfWhatWasUndone = cursors[0]),
	});

	function changed() {
		doc.commit();
		saveIn(SAVE_AFTER);
		sumUpLater();
		sendSoon();
	}

	return {
		toDelta: () => text.toDelta(),
		cursorAt,
		positionOf,

		makeItBe(delta, caretPosition) {
			if (!makeTextBe(text, delta, caretPosition)) return;
			cursorNow = cursorAt(Math.min(caretPosition, text.length));
			changed();
		},

		insert(position, length, inserted, attributes) {
			if (length > 0) text.delete(position, length);
			text.insert(position, inserted);
			cursorNow = cursorAt(position + inserted.length);
			changed();
		},

		/** Only what this person did, whatever the others wrote since. Returns the cursor to go back to. */
		undo() {
			undoing.undo();
			changed();
			return cursorOfWhatWasUndone;
		},
		redo() {
			undoing.redo();
			changed();
			return cursorOfWhatWasUndone;
		},
		canUndo: () => undoing.canUndo(),
		canRedo: () => undoing.canRedo(),

		/** `onArrived` says that others wrote something, which goes in the text with `takeWhatArrived`. */
		whenOthersWrite(onArrived) {
			tellItArrived = onArrived;
			if (arrived.length > 0) onArrived();
		},
		takeWhatArrived,

		/** Where this person is writing, for the others to see, or `null`. */
		showMyCaret(position) {
			const caret = position === null ? null : toBase64(cursorAt(position)?.encode() ?? []);
			if (caret === myCaret) return;
			myCaret = caret;
			sendSoon();
		},
		showMyCaretAgain() {
			if (myCaret !== null) sendSoon();
		},
		/** `onTyping(person, positionNow)` for each of the others, without the second once they stop. */
		whenOthersType(onTyping) {
			return onEphemeral(topicId, ({ author, payload: { update, caret } }) => {
				if (update && isBase64(update)) arrive([fromBase64(update)]);
				onTyping(author, caret === undefined ? null : () => positionOfOther(caret));
			});
		},

		saveNow: () => (save(), sumUp()),
		/** What is not saved yet still will be. */
		close() {
			stopReading();
			myCaret = null;
			if (!readOnly) send();
			this.saveNow();
		},
	};
}
