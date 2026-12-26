// A question is left once, however it goes: closed, dismissed, or both.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { closedWith } from '../src/lib/dialogs.ts';

function dialogOnScreen() {
	const closed: (() => void)[] = [];
	const dialog = {
		timesClosed: 0,
		on: (_event: 'closed', handler: () => void) => closed.push(handler),
		close: () => (dialog.timesClosed += 1),
	};
	const finishClosing = () => closed.forEach(handler => handler());
	return { dialog, finishClosing };
}

test('a dialog that closes with no answer is left', () => {
	const { dialog, finishClosing } = dialogOnScreen();
	let left = 0;
	const toolClosed = new AbortController();
	closedWith(dialog, toolClosed.signal, () => (left += 1));
	finishClosing();
	assert.equal(left, 1);
	// Nothing is left of it to close.
	toolClosed.abort();
	assert.equal(dialog.timesClosed, 0);
	assert.equal(left, 1);
});

test('one dismissed is closed, also before it shows, and left once', () => {
	const { dialog, finishClosing } = dialogOnScreen();
	let left = 0;
	const toolClosed = new AbortController();
	closedWith(dialog, toolClosed.signal, () => (left += 1));
	toolClosed.abort();
	assert.equal(dialog.timesClosed, 1);
	assert.equal(left, 1);
	finishClosing();
	assert.equal(left, 1);
});
