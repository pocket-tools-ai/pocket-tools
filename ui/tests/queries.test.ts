// What the interface reads of the app's data is read again as the app says
// it changed: what a command changed, before the command resolves.
import { QueryObserver } from '@tanstack/query-core';
import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

import { type ShownDraft, commands } from '../src/lib/bindings.ts';
import { mutate, queryClient } from '../src/lib/queries/client.ts';
import { editorQueries } from '../src/lib/queries/editor.ts';
import { keys } from '../src/lib/queries/keys.ts';

afterEach(() => queryClient.clear());

test('what a command changed is read again, where it is on screen, before the command resolves', async () => {
	let reads = 0;
	commands.draft = async (): Promise<ShownDraft> => ({
		name: `Compra ${++reads}`,
		mode: 'creating',
		changed: true,
		blank: false,
		files: 'f',
	});
	const onScreen = new QueryObserver(queryClient, editorQueries.draft('e1'));
	const stopShowing = onScreen.subscribe(() => {});
	await onScreen.refetch();

	const kept = await mutate(
		Promise.resolve({
			value: 'Llista',
			changed: [{ kind: 'draft' as const, editorId: 'e1' }],
		}),
	);

	assert.equal(kept, 'Llista');
	assert.equal(onScreen.getCurrentResult().data?.name, `Compra ${reads}`);
	assert.ok(reads >= 2);
	stopShowing();
});

test('what changed a tool as a whole has everything about it read again, and nothing about any other', async () => {
	const about = [
		keys.toolChangeRequests('a'),
		keys.bridgedCallPermissions('a'),
		keys.toolChangeRequests('b'),
	];
	for (const key of about) queryClient.setQueryData(key, []);

	await mutate(
		Promise.resolve({
			value: null,
			changed: [{ kind: 'tool' as const, toolId: 'a' }],
		}),
	);

	assert.deepEqual(
		about.map(key => queryClient.getQueryState(key)?.isInvalidated),
		[true, true, false],
	);
});

test('what changes during its first read is read again once that ends', async () => {
	let state = 'waiting';
	let finishFirstRead = () => {};
	const firstReadFinishes = new Promise<void>(
		resolve => (finishFirstRead = resolve),
	);
	const onScreen = new QueryObserver(queryClient, {
		queryKey: keys.myNewestChangeRequest('a'),
		queryFn: async () => {
			const read = state;
			await firstReadFinishes;
			return read;
		},
	});
	const stopShowing = onScreen.subscribe(() => {});

	state = 'declined';
	const changed = mutate(
		Promise.resolve({
			value: null,
			changed: [{ kind: 'toolChangeRequests' as const, toolId: 'a' }],
		}),
	);
	await new Promise(resolve => setTimeout(resolve));
	finishFirstRead();
	await changed;

	assert.equal(onScreen.getCurrentResult().data, 'declined');
	stopShowing();
});
