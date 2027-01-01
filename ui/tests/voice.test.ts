import type { RealtimeMessage } from '@tanstack/ai/client';
import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
	type EditorNews,
	changeAnnounced,
	newsToSay,
	talkOpening,
} from '../src/lib/voice/agent.ts';
import {
	AgentTurns,
	EditorMessages,
	VoiceSilencer,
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
	const done = { names: [] as string[], stops: 0, pauses: 0 };
	const calls: VoiceCalls = {
		requestChange: () => changeAnswer,
		askQuestion: async () => 'Diu Hola.',
		nameTool: async name => {
			done.names.push(name);
			return `The tool is now called "${name}".`;
		},
		stopRequest: () => done.stops++,
		pauseTalk: () => done.pauses++,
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
		news => told.push(newsToSay([news])),
	);
	await waitForPromises();

	assert.match(answer, /has begun/);
	assert.equal(told.length, 1);
	assert.match(told[0], /^\(Not the person but the editor:/);
	assert.match(told[0], /El títol ara és verd\./);
});

test('what a change will do is read out as it begins, and is not told as done', async () => {
	const told: string[] = [];
	const { calls } = editorCalls(new Promise(() => {}));
	calls.requestChange = (_, onAnnounced) => {
		onAnnounced('El títol serà verd.');
		return new Promise(() => {});
	};

	await answerToolCall('request_change', { request: 'verd' }, calls, news =>
		told.push(newsToSay([news])),
	);

	assert.equal(told.length, 1);
	assert.match(told[0], /not done yet.*«El títol serà verd\.»/);
	assert.match(told[0], /whole and word for word/);
});

test('the whole answer to a change or a question is read out word for word', async () => {
	const answer =
		'Faré una llista. Hi podràs marcar el que ja tens. El faig així?';
	for (const [name, input] of [
		['request_change', { request: 'una llista' }],
		['ask_question', { question: 'què fa?' }],
	] as const) {
		const told: string[] = [];
		const { calls } = editorCalls(Promise.resolve(answer));
		calls.askQuestion = async () => answer;

		await answerToolCall(name, input, calls, news =>
			told.push(newsToSay([news])),
		);
		await waitForPromises();

		assert.ok(told[0].includes(`«${answer}»`));
		assert.match(told[0], /whole and word for word/);
		assert.doesNotMatch(told[0], /short sentence|say only/);
	}
});

test('a change that fails is told as not done', async () => {
	const told: string[] = [];
	const { calls } = editorCalls(Promise.reject(new Error('no ha compilat')));

	await answerToolCall('request_change', { request: 'verd' }, calls, news =>
		told.push(newsToSay([news])),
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
		start: 'greet',
	});
	const openTool = talkOpening({
		toolName: 'Compra',
		isBlank: false,
		before: [{ from: 'person', text: 'Afegeix categories' }],
		start: 'greet',
	});
	const laterTalk = talkOpening({
		toolName: 'Compra',
		isBlank: false,
		before: [],
		start: 'wait',
	});

	assert.match(newTool, /new and still empty/);
	assert.match(newTool, /Hola! Quina eina fem avui\?/);
	assert.match(openTool, /Person: Afegeix categories/);
	assert.match(openTool, /Greet them/);
	assert.match(laterTalk, /Say nothing until they speak/);
});

test('a change request opened is read to them, and then the voice waits', () => {
	const whatItDoes = 'Hi posa una paperera a cada planta.';
	const opening = talkOpening({
		toolName: 'Plantes',
		isBlank: false,
		before: [
			{ from: 'person', text: 'Fes-ho verd' },
			{ from: 'agent', text: whatItDoes },
		],
		start: { readAloud: { whatItDoes } },
	});

	assert.match(opening, /«Hi posa una paperera a cada planta\.»/);
	assert.match(opening, /Read that out to them now, whole and word for word/);
	assert.match(opening, /say nothing more until they speak/);
	assert.doesNotMatch(opening, /Fes-ho verd|Greet|Never speak of it/);
	assert.doesNotMatch(opening, /could not bring over/);
});

test('what of a change request could not be brought over is read as that, after what it does', () => {
	const opening = talkOpening({
		toolName: 'Plantes',
		isBlank: false,
		before: [],
		start: {
			readAloud: {
				whatItDoes: 'Hi posa una paperera.',
				leftOut: "No s'ha pogut portar index.html.",
			},
		},
	});

	assert.match(
		opening,
		/word for word.*could not bring over of it: «No s'ha pogut portar index\.html\.»/,
	);
});

test('the plan to repair a broken tool is read aloud, and what they answer to it is passed on', () => {
	const opening = talkOpening({
		toolName: 'Compra',
		isBlank: false,
		before: [{ from: 'agent', text: 'Ha deixat de funcionar.' }],
		start: { readRepairPlan: "L'arreglo?" },
	});

	assert.match(opening, /«L'arreglo\?»/);
	assert.match(opening, /whole and word for word/);
	assert.match(
		opening,
		/request_change, complete: their yes, or what they want/,
	);
	assert.doesNotMatch(opening, /Ha deixat de funcionar|proposed/);
});

test('a silence the person kept is not shown as their line', () => {
	const silence = message('user', { type: 'audio', transcript: '...' });

	assert.equal(lineToShow(silence), undefined);
});

function agentLines() {
	const lines: string[] = [];
	const turns = new AgentTurns((text, newTurn) => {
		if (newTurn) lines.push(text);
		else lines[lines.length - 1] = text;
	});
	return { lines, turns };
}

test('a turn of the agent shows as its voice is heard, and then as it was written', () => {
	const { lines, turns } = agentLines();

	turns.spokenSoFar("D'acord,");
	assert.deepEqual(lines, ["D'acord,"]);
	turns.spokenSoFar("D'acord, ho");
	turns.written("[calm] D'acord, ho canvio.");
	turns.spokenSoFar(null);
	turns.spokenSoFar('Ja');
	turns.written('Ja està.');

	assert.deepEqual(lines, ["D'acord, ho canvio.", 'Ja està.']);
});

test('a turn whose voice came without its words shows once written', () => {
	const { lines, turns } = agentLines();

	turns.written('Fet.');
	turns.written('I ara?');

	assert.deepEqual(lines, ['Fet.', 'I ara?']);
});

test('the turn that retells how a request ended is not shown, while it is heard either', () => {
	const { lines, turns } = agentLines();

	turns.hidesNextTurn = true;
	turns.spokenSoFar('El títol');
	turns.written('El títol ara és verd.');
	turns.spokenSoFar('Què');
	turns.written('Què més?');

	assert.deepEqual(lines, ['Què més?']);
});

test('a turn spoken over, or with no words but voice tags, is not grown by the next one', () => {
	const { lines, turns } = agentLines();

	turns.startTurn();
	turns.spokenSoFar('Doncs');
	// The person spoke over it: it is never written.
	turns.startTurn();
	turns.startTurn();
	turns.hidesNextTurn = true;
	turns.spokenSoFar('[laughs]');
	turns.startTurn();
	turns.spokenSoFar('Digues');
	turns.written('Digues.');

	assert.deepEqual(lines, ['Doncs', 'Digues.']);
});

const news = (whatHappened: string): EditorNews => ({
	whatHappened,
	whatToSay: 'Say it.',
});
const say = (...happened: string[]) => newsToSay(happened.map(news));

function editorMessages() {
	const said: string[] = [];
	const letKnow: string[] = [];
	const messages = new EditorMessages(
		text => said.push(text),
		text => letKnow.push(text),
	);
	return { messages, said, letKnow };
}

test('what the editor tells the agent waits until it has been quiet for a moment', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const { messages, said: sent } = editorMessages();

	messages.tell(news('ara'));
	assert.deepEqual(sent, [say('ara')]);

	messages.agentSpeaks(true);
	messages.tell(news('plan'));
	messages.tell(news('i més'));
	messages.agentSpeaks(false);
	t.mock.timers.tick(100);
	// Its voice paused and went on.
	messages.agentSpeaks(true);
	t.mock.timers.tick(1000);
	assert.deepEqual(sent, [say('ara')]);

	messages.agentSpeaks(false);
	t.mock.timers.tick(1000);
	assert.deepEqual(sent, [say('ara'), say('plan', 'i més')]);
});

test('what a change would do is not said once it ended first', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const { messages, said: sent } = editorMessages();

	messages.agentSpeaks(true);
	messages.tell(changeAnnounced('El títol serà verd.'));
	messages.tell(news('aturat'));
	messages.agentSpeaks(false);
	t.mock.timers.tick(1000);

	assert.deepEqual(sent, [say('aturat')]);
});

test('what was waiting to be told is dropped with the talk', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const { messages, said: sent } = editorMessages();

	messages.agentSpeaks(true);
	messages.tell(news('plan'));
	messages.agentSpeaks(false);
	messages.dropWaiting();
	// Told at once, with no wait left over from the talk.
	messages.tell(news('ara'));
	assert.deepEqual(sent, [say('ara')]);
	t.mock.timers.tick(1000);

	assert.deepEqual(sent, [say('ara')]);
});

test('what the editor tells the agent waits for the person to be quiet too', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const { messages, said: sent } = editorMessages();

	messages.agentSpeaks(true);
	messages.tell(news('plan'));
	messages.agentSpeaks(false);
	t.mock.timers.tick(300);
	messages.personSpeaks(true);
	t.mock.timers.tick(1000);
	assert.deepEqual(sent, []);

	messages.personSpeaks(false);
	t.mock.timers.tick(400);
	assert.deepEqual(sent, []);
	t.mock.timers.tick(100);
	assert.deepEqual(sent, [say('plan')]);
});

test('what a dropped talk had still to tell is taken for the next one', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const { messages, said: sent } = editorMessages();

	messages.agentSpeaks(true);
	messages.tell(news('plan'));
	messages.tell(news('i més'));
	assert.deepEqual(messages.takeWaiting(), [news('plan'), news('i més')]);
	messages.agentSpeaks(false);
	t.mock.timers.tick(1000);

	assert.deepEqual(sent, []);
});

test('while the talk is paused the agent is let know what happened, and says nothing of it, then or later', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const { messages, said, letKnow } = editorMessages();

	messages.agentSpeaks(true);
	messages.tell(news('plan'));
	messages.setPaused(true);
	messages.agentSpeaks(false);
	messages.tell(news('canvi'));
	t.mock.timers.tick(1000);
	messages.setPaused(false);
	t.mock.timers.tick(1000);

	assert.deepEqual(said, []);
	assert.equal(letKnow.length, 2);
	assert.match(letKnow[0], /plan.*Say nothing of it/);
	assert.doesNotMatch(letKnow.join(), /Say it\./);
});

test('once the talk goes on nothing is said until the person has talked', () => {
	const { messages, said, letKnow } = editorMessages();

	messages.setPaused(true);
	messages.setPaused(false);
	messages.tell(news('canvi'));
	assert.deepEqual(said, []);
	assert.equal(letKnow.length, 1);

	messages.personTalked();
	messages.tell(news('ara'));
	assert.deepEqual(said, [say('ara')]);
});

test('a talk that the person starts again says nothing of what an earlier one had to tell', () => {
	const { messages, said, letKnow } = editorMessages();

	messages.staySilentUntilPersonTalks();
	messages.tell(news('plan'));

	assert.deepEqual(said, []);
	assert.match(letKnow[0], /plan.*Say nothing of it/);
});

test('a voice paused mid-turn is silent at once, and that turn is not taken up again', () => {
	const volumes: number[] = [];
	const silencer = new VoiceSilencer(volume => volumes.push(volume));

	silencer.pause();
	assert.deepEqual(volumes, [0]);
	// It answers what it heard just before the pause.
	silencer.turnBegins();
	silencer.goOn(true);
	assert.deepEqual(volumes, [0]);
	silencer.turnBegins();
	assert.deepEqual(volumes, [0, 1]);
});

test('a voice paused while silent is heard as soon as the talk goes on', () => {
	const volumes: number[] = [];
	const silencer = new VoiceSilencer(volume => volumes.push(volume));

	silencer.pause();
	silencer.goOn(false);

	assert.deepEqual(volumes, [0, 1]);
});

test('the person asking to wait pauses the talk, and stops nothing', async () => {
	const { calls, done } = editorCalls(Promise.resolve(''));

	await answerToolCall('pause_talk', {}, calls, () => {});

	assert.equal(done.pauses, 1);
	assert.equal(done.stops, 0);
});
