import type { RealtimeMessage } from '@tanstack/ai/client';
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { talkOpening } from '../src/lib/voice/agent.ts';
import {
	EditorMessages,
	answerToolCall,
	lineToShow,
	removeVoiceTags,
} from '../src/lib/voice/realtime-voice.ts';
import type { VoiceCalls } from '../src/lib/voice/voice.ts';

const waitForPromises = () => new Promise(resolve => setTimeout(resolve, 0));

function message(
	role: 'user' | 'assistant',
	part: RealtimeMessage['parts'][number],
): RealtimeMessage {
	return { id: 'id', role, timestamp: 0, parts: [part] };
}

function editorCalls(changeAnswer: Promise<string>) {
	const done = { names: [] as string[], stops: 0 };
	const calls: VoiceCalls = {
		requestChange: () => changeAnswer,
		askQuestion: async () => 'Diu Hola.',
		nameTool: async name => {
			done.names.push(name);
			return `The tool is now called "${name}".`;
		},
		stopRequest: () => done.stops++,
	};
	return { calls, done };
}

test('the voice tags are removed from what the agent says', () => {
	assert.equal(
		removeVoiceTags('[happy] Ja està. [calm] Vols més?'),
		'Ja està. Vols més?',
	);
});

test('the agent says a line, and the person a line', () => {
	const said = message('assistant', {
		type: 'audio',
		transcript: "[cheerful] D'acord.",
	});
	const heard = message('user', { type: 'audio', transcript: 'Fes-ho verd' });

	assert.deepEqual(lineToShow(said), { from: 'agent', text: "D'acord." });
	assert.deepEqual(lineToShow(heard), { from: 'person', text: 'Fes-ho verd' });
});

test('what the editor tells the agent is not shown', () => {
	const told = message('user', {
		type: 'text',
		content: '(Not the person but the editor: …)',
	});

	assert.equal(lineToShow(told), undefined);
});

test('a change starts at once, and the agent hears how it ended', async () => {
	const told: string[] = [];
	const { calls } = editorCalls(Promise.resolve('El títol ara és verd.'));

	const answer = await answerToolCall(
		'request_change',
		{ request: 'verd' },
		calls,
		text => told.push(text),
	);
	await waitForPromises();

	assert.match(answer, /has begun/);
	assert.equal(told.length, 1);
	assert.match(told[0], /^\(Not the person but the editor:/);
	assert.match(told[0], /El títol ara és verd\./);
});

test('a change that fails is told as not done', async () => {
	const told: string[] = [];
	const { calls } = editorCalls(Promise.reject(new Error('no ha compilat')));

	await answerToolCall('request_change', { request: 'verd' }, calls, text =>
		told.push(text),
	);
	await waitForPromises();

	assert.match(told[0], /not done\. no ha compilat/);
});

test('a name is given at once, and a stop reaches the editor', async () => {
	const { calls, done } = editorCalls(Promise.resolve(''));

	const named = await answerToolCall(
		'name_tool',
		{ name: 'Llista' },
		calls,
		() => {},
	);
	await answerToolCall('stop_request', {}, calls, () => {});

	assert.match(named, /now called "Llista"/);
	assert.deepEqual(done.names, ['Llista']);
	assert.equal(done.stops, 1);
});

test('a new tool is asked for, an open one greeted, and a later talk waits', () => {
	const newTool = talkOpening({
		toolName: 'Eina nova',
		isBlank: true,
		before: [],
		speaksFirst: true,
	});
	const openTool = talkOpening({
		toolName: 'Compra',
		isBlank: false,
		before: [{ from: 'person', text: 'Afegeix categories' }],
		speaksFirst: true,
	});
	const laterTalk = talkOpening({
		toolName: 'Compra',
		isBlank: false,
		before: [],
		speaksFirst: false,
	});

	assert.match(newTool, /new and still empty/);
	assert.match(newTool, /Quina eina fem avui\?/);
	assert.match(openTool, /Person: Afegeix categories/);
	assert.match(openTool, /Greet them/);
	assert.match(laterTalk, /Say nothing until they speak/);
});

test('a silence the person kept is not shown as their line', () => {
	const silence = message('user', { type: 'audio', transcript: '...' });

	assert.equal(lineToShow(silence), undefined);
});

test('what the editor tells the agent waits until it has been quiet for a moment', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const sent: string[] = [];
	const messages = new EditorMessages(text => sent.push(text));

	messages.tell('ara');
	assert.deepEqual(sent, ['ara']);

	messages.agentSpeaks(true);
	messages.tell('plan');
	messages.tell('i més');
	messages.agentSpeaks(false);
	t.mock.timers.tick(100);
	// Its voice paused and went on.
	messages.agentSpeaks(true);
	t.mock.timers.tick(1000);
	assert.deepEqual(sent, ['ara']);

	messages.agentSpeaks(false);
	t.mock.timers.tick(1000);
	assert.deepEqual(sent, ['ara', 'plan\n\ni més']);
});

test('what was waiting to be told is dropped with the talk', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const sent: string[] = [];
	const messages = new EditorMessages(text => sent.push(text));

	messages.agentSpeaks(true);
	messages.tell('plan');
	messages.forget();
	messages.agentSpeaks(false);
	t.mock.timers.tick(1000);

	assert.deepEqual(sent, []);
});
