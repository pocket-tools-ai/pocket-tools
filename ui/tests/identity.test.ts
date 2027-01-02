import { environmentManager } from '@tanstack/query-core';
import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

import { query } from '../../identity/queries/identity/index.js';
import { type AvatarChange, commands } from '../src/lib/bindings.ts';
import { queryClient } from '../src/lib/queries/client.ts';
import {
	identityQueries,
	saveIdentity,
	untilIdentityIsFilledIn,
} from '../src/lib/queries/identity.ts';

const readIdentityAgain = () =>
	queryClient.invalidateQueries({
		queryKey: identityQueries.name().queryKey,
		refetchType: 'all',
	});

async function waitingFirstScreen() {
	commands.identityName = async () => '';
	await queryClient.query(identityQueries.name());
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

	commands.saveIdentity = async name => {
		commands.identityName = async () => name;
		return null;
	};
	const saving = saveIdentity({ name: 'Marta' });
	t.mock.timers.tick(1);
	await saving;
	assert.equal(waiting.isOver, true);
});

test('nobody is left on the first screen if who they are can not be read', async () => {
	const waiting = await waitingFirstScreen();
	commands.identityName = async () => {
		throw new Error('the disk failed');
	};
	await readIdentityAgain();
	await new Promise(resolve => setTimeout(resolve));
	assert.equal(waiting.isOver, true);
});

test('a picture is lost only if the person takes it away', async () => {
	const saved: AvatarChange[] = [];
	commands.saveIdentity = async (_name, avatar) => {
		saved.push(avatar);
		return null;
	};
	await saveIdentity({ name: 'Marta' });
	await saveIdentity({ name: 'Marta', chosenAvatarUrl: null });
	const chosenAvatarUrl = 'data:image/jpeg;base64,AAAA';
	await saveIdentity({ name: 'Marta', chosenAvatarUrl });
	assert.deepEqual(saved, [
		{ kind: 'leftAsItWas' },
		{ kind: 'removed' },
		{ kind: 'replaced', jpegBase64: 'AAAA' },
	]);
});

test('the name is told though the picture is not on the device', () => {
	const ctx = {
		me: () => 'marta',
		listTopics: () => [{ kind: 'group', id: 's', topicType: 'identity' }],
		allLogsForTopic: () => [{ logId: 'l', author: 'marta', length: 1 }],
		getLog: () => [{ payload: { name: 'Marta' }, blobs: ['picture'] }],
		readBlob: () => {
			throw new Error('blob picture is not on this device');
		},
	};
	assert.deepEqual(query({}, ctx), { name: 'Marta' });
});
