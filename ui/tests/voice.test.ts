// The voice module's part that is not sound: how it talks to Gemini's Live
// API, with a socket and a microphone that the test stands in for.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
	type LiveParts,
	type LiveSocket,
	startGeminiLive,
} from '../src/lib/voice/gemini-live.ts';
import {
	downsample,
	fromBase64,
	fromPcm16,
	toBase64,
	toPcm16,
} from '../src/lib/voice/pcm.ts';
import type { VoiceOptions } from '../src/lib/voice/voice.ts';

const SESSION = {
	url: 'wss://gateway.example/voice/live',
	session: 'the-session',
};

/** Everything the module did to the phone and said to the model. */
class Phone {
	url = '';
	sent: any[] = [];
	closed = false;
	socket!: LiveSocket;
	hear: (pcm16: Uint8Array) => void = () => {};
	microphoneStopped = false;
	played: { samples: number; rate: number }[] = [];
	hushed = 0;
	denyMicrophone = false;
	cancelsEcho = true;

	parts: LiveParts = {
		socket: url => {
			this.url = url;
			this.socket = {
				binaryType: '',
				onopen: null,
				onmessage: null,
				onclose: null,
				send: data => this.sent.push(JSON.parse(data)),
				close: () => (this.closed = true),
			};
			return this.socket;
		},
		sound: {
			openMicrophone: async onChunk => {
				if (this.denyMicrophone) throw new Error('no microphone');
				this.hear = onChunk;
				return {
					stop: () => (this.microphoneStopped = true),
					cancelsEcho: this.cancelsEcho,
				};
			},
			speaker: onSpeaking => ({
				play: (samples, rate) => {
					this.played.push({ samples: samples.length, rate });
					onSpeaking(true);
				},
				hush: () => {
					this.hushed++;
					onSpeaking(false);
				},
				wake: () => {},
				close: () => {},
			}),
		},
	};

	/** The model says something, in the binary frames it really uses. */
	receive(message: object) {
		const data = new TextEncoder().encode(JSON.stringify(message)).buffer;
		this.socket.onmessage?.({ data });
	}
}

/** What the editor did when the voice asked. */
function editor(overrides: Partial<VoiceOptions['calls']> = {}) {
	const heard = {
		changes: [] as string[],
		questions: [] as string[],
		said: [] as string[],
		stops: 0,
		closed: [] as string[],
	};
	const options: VoiceOptions = {
		instructions: 'You are the voice of the tool editor.',
		opening: '(Greet the person.)',
		calls: {
			requestChange: async request => {
				heard.changes.push(request);
				return 'El títol ara és verd.';
			},
			askQuestion: async question => {
				heard.questions.push(question);
				return 'Diu Hola.';
			},
			stop: () => heard.stops++,
			...overrides,
		},
		onSaid: text => heard.said.push(text),
		onSpeaking: () => {},
		onClosed: why => heard.closed.push(why),
	};
	return { heard, options };
}

/** Lets what was started by a message run to its end. */
const settle = () => new Promise(resolve => setTimeout(resolve, 0));

async function started(phone: Phone, options: VoiceOptions) {
	const starting = startGeminiLive(SESSION, options, phone.parts);
	phone.socket.onopen?.({});
	phone.receive({ setupComplete: {} });
	return starting;
}

test('sound goes back and forth as 16-bit samples in base64', () => {
	const samples = new Float32Array([0, 0.5, -0.5, 1, -1, 2]);
	const back = fromPcm16(fromBase64(toBase64(toPcm16(samples))));
	const expected = [0, 0.5, -0.5, 1, -1, 1];
	back.forEach((sample, i) =>
		assert.ok(Math.abs(sample - expected[i]) < 0.001),
	);

	const halved = downsample(new Float32Array([1, 3, 5, 7]), 32000, 16000);
	assert.deepEqual([...halved], [2, 6]);
	const untouched = new Float32Array([1, 2]);
	assert.equal(downsample(untouched, 16000, 16000), untouched);
});

test('a microphone that hears the speakers stays quiet while the model talks', async () => {
	const phone = new Phone();
	phone.cancelsEcho = false;
	const { options } = editor();
	await started(phone, options);
	const audioSent = () =>
		phone.sent.filter(message => message.realtimeInput?.audio).length;

	phone.hear(new Uint8Array([1, 2]));
	assert.equal(audioSent(), 1);

	phone.receive({
		serverContent: {
			modelTurn: {
				parts: [
					{ inlineData: { mimeType: 'audio/pcm;rate=24000', data: 'AAA=' } },
				],
			},
		},
	});
	phone.hear(new Uint8Array([1, 2]));
	assert.equal(audioSent(), 1, 'nothing while the model talks');

	phone.receive({ serverContent: { interrupted: true } });
	phone.hear(new Uint8Array([1, 2]));
	assert.equal(audioSent(), 1, 'nor right after');
	await new Promise(resolve => setTimeout(resolve, 350));
	phone.hear(new Uint8Array([1, 2]));
	assert.equal(audioSent(), 2);
});

test('a session starts with who is signed in, the instructions and the two calls', async () => {
	const phone = new Phone();
	const { options } = editor();

	const voice = await started(phone, options);

	assert.equal(phone.url, 'wss://gateway.example/voice/live');
	// The gateway hears whose talk it is first, and says which model talks.
	assert.deepEqual(phone.sent.shift(), { session: 'the-session' });
	const { setup } = phone.sent[0];
	assert.equal(setup.model, undefined);
	assert.deepEqual(setup.generationConfig.responseModalities, ['AUDIO']);
	assert.equal(setup.systemInstruction.parts[0].text, options.instructions);
	const functions = setup.tools[0].functionDeclarations;
	assert.deepEqual(
		functions.map((declared: { name: string }) => declared.name),
		['request_change', 'ask_question'],
	);
	// Once it listens it is told to greet, and then hears the microphone.
	assert.deepEqual(phone.sent[1], {
		realtimeInput: { text: '(Greet the person.)' },
	});
	phone.hear(new Uint8Array([1, 2, 3, 4]));
	assert.deepEqual(phone.sent[2], {
		realtimeInput: {
			audio: { data: 'AQIDBA==', mimeType: 'audio/pcm;rate=16000' },
		},
	});

	// Not listening: what the microphone hears stays on the phone.
	voice.setListening(false);
	phone.hear(new Uint8Array([5, 6]));
	assert.deepEqual(phone.sent.slice(3), [
		{ realtimeInput: { audioStreamEnd: true } },
	]);
	voice.setListening(true);
	phone.hear(new Uint8Array([5, 6]));
	assert.equal(phone.sent.length, 5);

	voice.close();
	assert.ok(phone.closed && phone.microphoneStopped);
});

test("the model's calls reach the editor and are answered", async () => {
	const phone = new Phone();
	const { heard, options } = editor({
		askQuestion: async () => {
			throw new Error('the tool editor is busy');
		},
	});
	await started(phone, options);
	phone.sent.length = 0;

	phone.receive({
		toolCall: {
			functionCalls: [
				{ id: 'a', name: 'request_change', args: { request: 'títol verd' } },
				{ id: 'b', name: 'ask_question', args: { question: 'què diu?' } },
				{ id: 'c', name: 'delete_everything' },
			],
		},
	});
	await settle();

	assert.deepEqual(heard.changes, ['títol verd']);
	const answers = Object.fromEntries(
		phone.sent.map(({ toolResponse }) => {
			const [answer] = toolResponse.functionResponses;
			return [answer.id, answer];
		}),
	);
	assert.deepEqual(answers.a, {
		id: 'a',
		name: 'request_change',
		response: { result: 'El títol ara és verd.' },
	});
	assert.deepEqual(answers.b.response, { error: 'the tool editor is busy' });
	assert.match(answers.c.response.error, /no function delete_everything/);
});

test('a call the model gave up on is stopped and not answered', async () => {
	const phone = new Phone();
	let finish = (_answer: string) => {};
	const { heard, options } = editor({
		askQuestion: () => new Promise(resolve => (finish = resolve)),
	});
	await started(phone, options);
	phone.sent.length = 0;

	phone.receive({
		toolCall: { functionCalls: [{ id: 'a', name: 'ask_question', args: {} }] },
	});
	phone.receive({ toolCallCancellation: { ids: ['a'] } });
	finish('Diu Hola.');
	await settle();

	assert.equal(heard.stops, 1);
	assert.deepEqual(phone.sent, []);
});

test('what the model says is played and shown, and hushed when talked over', async () => {
	const phone = new Phone();
	const { heard, options } = editor();
	await started(phone, options);
	const sound = toBase64(toPcm16(new Float32Array(480)));
	const says = (text: string) => ({
		serverContent: {
			modelTurn: {
				parts: [
					{ inlineData: { mimeType: 'audio/pcm;rate=24000', data: sound } },
				],
			},
			outputTranscription: { text },
		},
	});

	phone.receive(says("D'acord, "));
	phone.receive(says('ho canvio.'));
	phone.receive({ serverContent: { turnComplete: true } });
	phone.receive(says('Fet.'));
	phone.receive({ serverContent: { interrupted: true } });

	assert.deepEqual(phone.played, [
		{ samples: 480, rate: 24000 },
		{ samples: 480, rate: 24000 },
		{ samples: 480, rate: 24000 },
	]);
	// Each turn's text grows as it is said; the next turn starts over.
	assert.deepEqual(heard.said, ["D'acord, ", "D'acord, ho canvio.", 'Fet.']);
	assert.equal(phone.hushed, 1);
});

test('a session that cannot start says why, and one that ends tells the editor', async () => {
	const refused = new Phone();
	const starting = startGeminiLive(SESSION, editor().options, refused.parts);
	refused.socket.onclose?.({ code: 1011, reason: 'no model' });
	await assert.rejects(starting, /no model/);

	// Nobody signed in, or no plan pays for it: the editor knows each by
	// one word.
	for (const [code, word] of [
		[4401, 'signed-out'],
		[4402, 'unpaid'],
	] as const) {
		const turnedAway = new Phone();
		const starting = startGeminiLive(
			SESSION,
			editor().options,
			turnedAway.parts,
		);
		turnedAway.socket.onclose?.({ code, reason: 'no' });
		await assert.rejects(starting, { message: word });
	}

	const mute = new Phone();
	mute.denyMicrophone = true;
	await assert.rejects(started(mute, editor().options), /no microphone/);
	assert.ok(mute.closed);

	const phone = new Phone();
	const { heard, options } = editor();
	await started(phone, options);
	phone.socket.onclose?.({ code: 1000 });
	assert.deepEqual(heard.closed, ['the voice session closed (1000)']);
	assert.ok(phone.microphoneStopped);

	const usedUp = new Phone();
	const paying = editor();
	await started(usedUp, paying.options);
	usedUp.socket.onclose?.({ code: 4402, reason: 'the credits are used up' });
	assert.deepEqual(paying.heard.closed, ['unpaid']);
});
