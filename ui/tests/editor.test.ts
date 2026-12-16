// The tool editor's conversation, with an app that the test stands in for:
// what is said as a request runs, ends, is stopped, or is refused for want
// of a plan.
import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import { backend } from '../src/lib/backend.ts';
import type { Change } from '../src/lib/bindings.ts';
import { Access } from '../src/lib/editor/access.ts';
import { Conversation } from '../src/lib/editor/conversation.ts';
import { Draft } from '../src/lib/editor/draft.ts';
import { m } from '../src/lib/paraglide/messages.js';

/** What the app answers the next change with, once the test says so. */
let change: PromiseWithResolvers<Change>;

beforeEach(() => {
	change = Promise.withResolvers();
	backend.editor.requestChange = () => change.promise;
});

function editing() {
	const access = new Access();
	const draft = new Draft({ editorId: 'e1', name: 'Compra', mode: 'creating' });
	return { access, draft, conversation: new Conversation(draft, access) };
}

const said = (conversation: Conversation) =>
	conversation.lines.value.map(({ from, text, awaiting }) => [
		from,
		text,
		awaiting,
	]);

/** Once everything that was answered has been taken in. */
const settled = () => new Promise(resolve => setTimeout(resolve));

async function send(conversation: Conversation, typed: string) {
	conversation.typed.value = typed;
	assert.ok(conversation.send());
	await settled();
}

test('what is typed waits for its answer in the conversation, and nothing else is sent meanwhile', async () => {
	const { conversation, draft } = editing();
	conversation.typed.value = ' Una llista ';
	assert.ok(conversation.send());

	assert.equal(conversation.typed.value, '');
	assert.equal(conversation.running.value, 'change');
	assert.deepEqual(said(conversation), [
		['person', 'Una llista', undefined],
		['agent', m.editor_changing(), 'change'],
	]);
	conversation.typed.value = 'i una altra';
	assert.ok(!conversation.send());
	await assert.rejects(conversation.ask('question', 'què té?'));

	change.resolve({ said: 'Fet.', changed: true, name: 'Llista' });
	await settled();

	assert.equal(conversation.running.value, undefined);
	assert.deepEqual(said(conversation), [
		['person', 'Una llista', undefined],
		['agent', 'Fet.', undefined],
	]);
	assert.equal(draft.name.value, 'Llista');
	assert.ok(draft.changed);
	assert.ok(!draft.begins);
});

test('a change that changed nothing leaves a new tool blank', async () => {
	const { conversation, draft } = editing();
	change.resolve({ said: 'No he canviat res.', changed: false, name: '' });
	await send(conversation, 'res');

	assert.ok(draft.begins);
	assert.ok(!draft.changed);
	assert.equal(draft.name.value, 'Compra');
});

test('a stopped change says so, and whoever asked is told nothing changed', async () => {
	const { conversation } = editing();
	const asked = conversation.ask('change', 'verd');
	change.reject('stopped');

	await assert.rejects(asked, /The person stopped it/);
	assert.deepEqual(said(conversation), [
		['agent', m.editor_stopped(), undefined],
	]);
	assert.equal(conversation.running.value, undefined);
});

test('what was typed without a plan is back in the text box while the plan is offered', async () => {
	const { conversation, access } = editing();
	change.reject('unpaid');
	await send(conversation, 'Una llista');

	assert.equal(access.offering.value, 'plan');
	assert.deepEqual(said(conversation), []);
	assert.equal(conversation.typed.value, 'Una llista');
});

test('whoever was refused hears whether what was missing is there, once the offer is answered', async () => {
	const { conversation, access } = editing();
	const granted = conversation.refused('unpaid');
	const again = conversation.refused('unpaid');
	assert.equal(conversation.refused('stopped'), undefined);
	await settled();

	await access.offered(false);

	assert.equal(access.offering.value, undefined);
	assert.deepEqual([await granted, await again], [false, false]);
});

test('a change request whose introduction is refused, and stays so, is introduced no further', async () => {
	const { conversation, access } = editing();
	const steps: string[] = [];
	backend.editor.describeChangeRequest = async () => {
		steps.push('describe');
		throw 'signed-out';
	};
	backend.editor.resolveConflicts = async () => {
		steps.push('resolve');
		return { change: null, leftOut: [] };
	};

	const introducing = conversation.introduceRequest();
	await settled();
	assert.equal(conversation.running.value, 'introduction');
	assert.equal(access.offering.value, 'sign-in');
	await access.offered(false);
	await introducing;

	assert.deepEqual(steps, ['describe']);
	assert.deepEqual(said(conversation), []);
	assert.equal(conversation.running.value, undefined);
});

test('a step of the introduction refused until someone signs in runs again once they have', async () => {
	const { conversation, access } = editing();
	let signedIn = false;
	backend.editor.describeChangeRequest = async () => {
		if (!signedIn) throw 'signed-out';
		return 'Canvia el nom.';
	};
	backend.editor.resolveConflicts = async () => ({ change: null, leftOut: [] });

	const introducing = conversation.introduceRequest();
	await settled();
	signedIn = true;
	await access.offered(true);
	await introducing;

	assert.deepEqual(said(conversation), [
		['agent', 'Canvia el nom.', undefined],
	]);
});
