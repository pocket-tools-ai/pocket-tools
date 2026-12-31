import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { CallTargets } from '../src/lib/bindings.ts';
import {
	type PermissionsNeeded,
	decideOneByOne,
} from '../src/lib/bridged-call-decisions.ts';
import type { PermissionAnswer } from '../src/lib/permission-dialog.ts';

type Decided = 'granted' | 'denied' | null;

async function decide(
	callTargets: CallTargets,
	tools: Record<string, Decided>,
	says: Record<string, PermissionAnswer | null>,
	targetsToCall: string[] = [],
) {
	const asked: string[] = [];
	const needed = {
		kind: 'permissions',
		callTargets,
		targetsToCall,
		permissions: {
			targets: Object.entries(tools).map(([toolId, permission]) => ({
				toolId,
				permission,
			})),
		},
	} as unknown as PermissionsNeeded;
	const answers = await decideOneByOne(needed, async toolId => {
		asked.push(toolId);
		return says[toolId];
	});
	return { asked, ...answers };
}

test('each tool is asked about, and each has its answer', async () => {
	assert.deepEqual(
		await decide('all', { a: null, b: null }, { a: 'always', b: 'refused' }),
		{
			asked: ['a', 'b'],
			kept: { granted: ['a'], denied: ['b'], preferred: undefined },
			targetsForNow: null,
			isLeft: false,
		},
	);
});

test('a new tool is asked about alone, and refusing it leaves the others', async () => {
	const { asked, kept } = await decide(
		'all',
		{ a: 'granted', b: 'denied', c: null },
		{ c: 'refused' },
		['a'],
	);
	assert.deepEqual(asked, ['c']);
	assert.deepEqual(kept, {
		granted: ['a'],
		denied: ['c'],
		preferred: undefined,
	});
});

test('one allowed only this time answers with those allowed already', async () => {
	const { kept, targetsForNow } = await decide(
		'all',
		{ a: 'granted', b: null },
		{ b: 'once' },
		['a'],
	);
	assert.equal(kept, null);
	assert.deepEqual(targetsForNow, ['a', 'b']);
});

test('when one is to answer, the first allowed is the one', async () => {
	const { asked, kept } = await decide(
		'one',
		{ a: null, b: null, c: null },
		{ a: 'refused', b: 'always' },
	);
	assert.deepEqual(asked, ['a', 'b']);
	assert.deepEqual(kept, {
		granted: ['b'],
		denied: ['a', 'c'],
		preferred: 'b',
	});
});

test('when one is to answer and several may, they are asked about', async () => {
	const { asked, kept } = await decide(
		'one',
		{ a: 'granted', b: 'granted', c: 'denied' },
		{ a: 'always' },
	);
	assert.deepEqual(asked, ['a']);
	assert.deepEqual(kept, {
		granted: ['a', 'b'],
		denied: [],
		preferred: 'a',
	});
});

test('leaving keeps what was said before', async () => {
	const { asked, kept, isLeft } = await decide(
		'all',
		{ a: null, b: null, c: null },
		{ a: 'always', b: null },
	);
	assert.deepEqual(asked, ['a', 'b']);
	assert.deepEqual(kept?.granted, ['a']);
	assert.equal(isLeft, true);
});

test('a call to one tool alone asks about it and leaves the others', async () => {
	const tools: Record<string, Decided> = { a: 'granted', b: null, c: null };
	assert.deepEqual(await decide({ only: 'c' }, tools, { c: 'refused' }), {
		asked: ['c'],
		kept: { granted: ['a'], denied: ['c'], preferred: undefined },
		targetsForNow: null,
		isLeft: false,
	});
	const { asked, targetsForNow } = await decide({ only: 'c' }, tools, {
		c: 'once',
	});
	assert.deepEqual([asked, targetsForNow], [['c'], ['c']]);
});
