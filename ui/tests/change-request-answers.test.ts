import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { MyChangeRequest, RequestState } from '../src/lib/bindings.ts';
import {
	countUnseenAnswers,
	unseenAnswersByTool,
} from '../src/lib/change-request-answers.ts';

function sent(
	toolId: string,
	hash: string,
	state: RequestState,
	isAnswerSeen = false,
) {
	const request: MyChangeRequest = {
		hash,
		timestamp: 0,
		title: '',
		summary: '',
		state,
		changesRules: false,
		isBehindMain: false,
		changedFiles: null,
		isAnswerSeen,
	};
	return { tool: { id: toolId }, request };
}

const all = [
	sent('calendari', 'a', 'accepted'),
	sent('calendari', 'b', 'declined'),
	sent('calendari', 'c', 'accepted', true),
	sent('calendari', 'd', 'waiting'),
	sent('compra', 'e', 'declined'),
];

test('only answers not seen yet count', () => {
	assert.equal(countUnseenAnswers(all), 3);
	assert.equal(countUnseenAnswers([sent('compra', 'f', 'waiting')]), 0);
});

test('the answers not seen yet are marked seen tool by tool', () => {
	assert.deepEqual(
		unseenAnswersByTool(all),
		new Map([
			['calendari', ['a', 'b']],
			['compra', ['e']],
		]),
	);
});
