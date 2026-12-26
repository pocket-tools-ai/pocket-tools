import { environmentManager } from '@tanstack/query-core';
import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

import { call } from '../../identity/functions/identity/index.js';
import { type Identity, commands } from '../src/lib/bindings.ts';
import { queryClient } from '../src/lib/queries/client.ts';
import {
	identityQuery,
	saveIdentity,
	untilIdentityIsFilledIn,
} from '../src/lib/queries/identity.ts';

const nobodyYet: Identity = {
	name: '',
	avatarJpegBase64: null,
};

const readIdentityAgain = () =>
	queryClient.invalidateQueries({
		queryKey: identityQuery().queryKey,
		refetchType: 'all',
	});

async function waitingFirstScreen() {
	commands.identity = async () => nobodyYet;
	await queryClient.query(identityQuery());
	const waiting = { isOver: false };
	void untilIdentityIsFilledIn().then(() => (waiting.isOver = true));
	return waiting;
}

// Outside a browser, what nothing shows is never forgotten.
environmentManager.setIsServer(() => false);

afterEach(() => queryClient.clear());

test('the first screen waits for a name, however long the person takes', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const waiting = await waitingFirstScreen();

	t.mock.timers.tick(24 * 60 * 60 * 1000);
	await readIdentityAgain();
	assert.equal(waiting.isOver, false);

	commands.saveIdentity = async identity => {
		commands.identity = async () => identity;
		return null;
	};
	const saving = saveIdentity({ name: 'Marta' });
	t.mock.timers.tick(1);
	await saving;
	assert.equal(waiting.isOver, true);
});

test('nobody is left on the first screen if who they are can not be read', async () => {
	const waiting = await waitingFirstScreen();
	commands.identity = async () => {
		throw new Error('the disk failed');
	};
	await readIdentityAgain();
	await new Promise(resolve => setTimeout(resolve));
	assert.equal(waiting.isOver, true);
});

test('the name is told though the picture is not on the device', () => {
	const ctx = {
		me: () => 'marta',
		listTopics: () => [{ kind: 'space', id: 's', topicType: 'identity' }],
		allLogsForTopic: () => [{ logId: 'l', author: 'marta', length: 1 }],
		getLog: () => [{ payload: { name: 'Marta' }, blobs: ['picture'] }],
		readBlob: () => {
			throw new Error('blob picture is not on this device');
		},
	};
	assert.deepEqual(call({}, ctx), { name: 'Marta' });
});
