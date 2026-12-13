// The voice module's part that is not sound: how it talks to Gemini's Live
// API, and dictates through it, with a socket and a microphone that the
// test stands in for.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
	LAST_WORDS_MS,
	startGeminiDictation,
} from '../src/lib/voice/gemini-dictation.ts';
import {
	type LiveParts,
	type LiveSocket,
	soundFor,
	startGeminiLive,
} from '../src/lib/voice/gemini-live.ts';
import { loudnessOfPcm16, nativeSound } from '../src/lib/voice/native-sound.ts';
import {
	downsample,
	fromBase64,
	fromPcm16,
	toBase64,
	toPcm16,
} from '../src/lib/voice/pcm.ts';
import type { DictationOptions, VoiceOptions } from '../src/lib/voice/voice.ts';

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
	loudness = { microphone: 0, speaker: 0 };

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
			cancelsEcho: false,
			openMicrophone: async onChunk => {
				if (this.denyMicrophone) throw new Error('no microphone');
				this.hear = onChunk;
				return {
					stop: () => (this.microphoneStopped = true),
					level: () => this.loudness.microphone,
				};
			},
			speaker: () => ({
				play: (samples, rate) =>
					this.played.push({ samples: samples.length, rate }),
				hush: () => this.hushed++,
				wake: () => {},
				close: () => {},
				level: () => this.loudness.speaker,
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
		names: [] as string[],
		said: [] as string[],
		heardSaid: [] as string[],
		/** What began a turn, of either of them. */
		turnsBegun: [] as string[],
		stops: 0,
		closed: [] as string[],
	};
	const options: VoiceOptions = {
		instructions: 'You are the voice of the tool editor.',
		opening: '(Greet the person.)',
		language: 'ca-ES',
		calls: {
			requestChange: async request => {
				heard.changes.push(request);
				return 'El títol ara és verd.';
			},
			askQuestion: async question => {
				heard.questions.push(question);
				return 'Diu Hola.';
			},
			nameTool: async name => {
				heard.names.push(name);
				return name;
			},
			stop: () => heard.stops++,
			...overrides,
		},
		onSaid: (text, newTurn) => {
			heard.said.push(text);
			if (newTurn) heard.turnsBegun.push(text);
		},
		onHeard: (text, newTurn) => {
			heard.heardSaid.push(text);
			if (newTurn) heard.turnsBegun.push(text);
		},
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

test('a session starts with who is signed in, the instructions and the calls', async () => {
	const phone = new Phone();
	const { options } = editor();

	const voice = await started(phone, options);

	assert.equal(phone.url, 'wss://gateway.example/voice/live');
	// The gateway hears whose talk it is first, and says which model talks.
	assert.deepEqual(phone.sent.shift(), { session: 'the-session' });
	const { setup } = phone.sent[0];
	assert.equal(setup.model, undefined);
	assert.deepEqual(setup.generationConfig.responseModalities, ['AUDIO']);
	// This sound cancels no echo: what the microphone hears of the model's
	// voice must not cut it off.
	assert.deepEqual(setup.realtimeInputConfig, {
		activityHandling: 'NO_INTERRUPTION',
	});
	assert.equal(setup.systemInstruction.parts[0].text, options.instructions);
	const functions = setup.tools[0].functionDeclarations;
	assert.deepEqual(
		functions.map((declared: { name: string }) => declared.name),
		['request_change', 'ask_question', 'name_tool'],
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

test('where the sound cancels its echo, the person can talk over the model', async () => {
	const phone = new Phone();
	phone.parts.sound.cancelsEcho = true;
	const { options } = editor();

	await started(phone, options);

	assert.deepEqual(phone.sent[1].setup.realtimeInputConfig, {});
});

test('Linux talks through the app’s own sound, a phone and other computers through the webview', () => {
	const linux =
		'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko)';
	const android =
		'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36';
	const iphone =
		'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148';
	const mac =
		'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)';
	const windows =
		'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36 Edg/131.0';

	assert.equal(soundFor(linux), nativeSound);
	assert.ok(nativeSound.cancelsEcho);
	for (const phone of [android, iphone]) {
		assert.notEqual(soundFor(phone), nativeSound);
		assert.ok(soundFor(phone).cancelsEcho);
	}
	for (const computer of [mac, windows]) {
		assert.notEqual(soundFor(computer), nativeSound);
		assert.ok(!soundFor(computer).cancelsEcho);
	}
});

test('how loud the app’s own microphone is, from its 16-bit samples', () => {
	assert.equal(loudnessOfPcm16(new Uint8Array()), 0);
	assert.equal(loudnessOfPcm16(toPcm16(new Float32Array(160))), 0);
	assert.equal(loudnessOfPcm16(toPcm16(new Float32Array(160).fill(0.5))), 1);
	const quiet = loudnessOfPcm16(toPcm16(new Float32Array(160).fill(0.05)));
	assert.ok(Math.abs(quiet - 0.3) < 0.001, `${quiet}`);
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
				{ id: 'd', name: 'name_tool', args: { name: 'Compra' } },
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
	assert.deepEqual(heard.names, ['Compra']);
	assert.deepEqual(answers.d.response, { result: 'Compra' });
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
	assert.deepEqual(heard.turnsBegun, ["D'acord, ", 'Fet.']);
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

test('what the person says is shown as it is heard, a turn at a time', async () => {
	const phone = new Phone();
	const { heard, options } = editor();
	await started(phone, options);
	const { setup } = phone.sent[1];
	assert.deepEqual(setup.inputAudioTranscription, {
		languageCodes: ['ca-ES'],
	});
	const hears = (text: string) => ({
		serverContent: { inputTranscription: { text } },
	});
	const guesses = (text: string) => ({
		serverContent: { interimInputTranscription: { text } },
	});

	phone.receive(guesses('Vull'));
	phone.receive(guesses('Vull un'));
	phone.receive(hears('Vull una '));
	phone.receive(guesses('lista'));
	phone.receive(hears('llista'));
	phone.receive({
		serverContent: { outputTranscription: { text: 'Molt bé.' } },
	});
	phone.receive({ serverContent: { turnComplete: true } });
	phone.receive(hears('Més gran'));

	// What seems to be said shows at once, and gives way to what surely was.
	assert.deepEqual(heard.heardSaid, [
		'Vull',
		'Vull un',
		'Vull una ',
		'Vull una lista',
		'Vull una llista',
		'Més gran',
	]);
	assert.deepEqual(heard.said, ['Molt bé.']);
	// Each of them begins a turn of their own, for the conversation to show
	// as a line of its own.
	assert.deepEqual(heard.turnsBegun, ['Vull', 'Molt bé.', 'Més gran']);
});

test('how loud each of them is, the person only while listened to', async () => {
	const phone = new Phone();
	const { options } = editor();
	const voice = await started(phone, options);
	phone.loudness = { microphone: 0.6, speaker: 0.3 };

	assert.deepEqual(voice.levels(), { person: 0.6, model: 0.3 });
	voice.setListening(false);
	assert.deepEqual(voice.levels(), { person: 0, model: 0.3 });
});

test('before its socket ends, a talk moves to a new one and goes on where it was', async () => {
	const phone = new Phone();
	const { heard, options } = editor();
	await started(phone, options);
	const first = phone.socket;
	assert.deepEqual(phone.sent[1].setup.contextWindowCompression, {
		slidingWindow: {},
	});
	assert.deepEqual(phone.sent[1].setup.sessionResumption, {});
	phone.receive({
		sessionResumptionUpdate: { newHandle: 'h1', resumable: true },
	});
	// Mid-call there is no handle to resume by.
	phone.receive({ sessionResumptionUpdate: { resumable: false } });
	phone.sent.length = 0;

	phone.receive({ goAway: { timeLeft: '10s' } });

	assert.notEqual(phone.socket, first);
	assert.ok(phone.closed);
	phone.socket.onopen?.({});
	assert.deepEqual(phone.sent[0], { session: 'the-session' });
	assert.deepEqual(phone.sent[1].setup.sessionResumption, { handle: 'h1' });
	// The microphone stays open, and is heard again once the new socket is
	// set up. Nobody is greeted again.
	phone.hear(new Uint8Array([1, 2]));
	assert.equal(phone.sent.length, 2);
	phone.receive({ setupComplete: {} });
	phone.hear(new Uint8Array([1, 2]));
	assert.deepEqual(Object.keys(phone.sent[2].realtimeInput), ['audio']);
	assert.equal(phone.sent.length, 3);
	assert.ok(!phone.microphoneStopped);
	assert.deepEqual(heard.closed, []);
});

test('a talk moves only once what is being answered was answered', async () => {
	const phone = new Phone();
	let finish = (_answer: string) => {};
	const { options } = editor({
		requestChange: () => new Promise(resolve => (finish = resolve)),
	});
	await started(phone, options);
	const first = phone.socket;
	phone.receive({
		sessionResumptionUpdate: { newHandle: 'h1', resumable: true },
	});
	phone.receive({
		toolCall: {
			functionCalls: [
				{ id: 'a', name: 'request_change', args: { request: 'verd' } },
			],
		},
	});

	phone.receive({ goAway: { timeLeft: '10s' } });
	assert.equal(phone.socket, first);
	finish('Ja és verd.');
	await settle();

	assert.ok(phone.sent.some(message => message.toolResponse));
	assert.notEqual(phone.socket, first);
});

test('a talk that cannot be resumed tells the editor it closed', async () => {
	const phone = new Phone();
	const { heard, options } = editor();
	await started(phone, options);
	phone.receive({
		sessionResumptionUpdate: { newHandle: 'h1', resumable: true },
	});
	const first = phone.socket;

	first.onclose?.({ code: 1011, reason: 'the connection broke' });
	assert.notEqual(phone.socket, first);
	assert.deepEqual(heard.closed, []);
	phone.socket.onclose?.({ code: 1011, reason: 'no model' });

	assert.deepEqual(heard.closed, ['no model']);
	assert.ok(phone.microphoneStopped);
});

/** What dictation told the editor. */
function dictating() {
	const told = { heard: [] as string[], closed: [] as string[] };
	const options: DictationOptions = {
		language: 'ca-ES',
		onHeard: text => told.heard.push(text),
		onClosed: why => told.closed.push(why),
	};
	return { told, options };
}

async function dictationStarted(phone: Phone, options: DictationOptions) {
	const starting = startGeminiDictation(SESSION, options, phone.parts);
	phone.socket.onopen?.({});
	phone.receive({ setupComplete: {} });
	return starting;
}

test('dictation writes down what the person says, and the model is never let answer', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const phone = new Phone();
	const { told, options } = dictating();

	const dictation = await dictationStarted(phone, options);

	// Through the gateway like any talk, so it is paid for like one.
	assert.equal(phone.url, 'wss://gateway.example/voice/live');
	assert.deepEqual(phone.sent[0], { session: 'the-session' });
	const { setup } = phone.sent[1];
	assert.equal(setup.tools, undefined);
	assert.deepEqual(setup.inputAudioTranscription, {
		languageCodes: ['ca-ES'],
	});
	// The person's turn lasts until they are done: no pause ends it.
	assert.deepEqual(setup.realtimeInputConfig, {
		automaticActivityDetection: { disabled: true },
	});
	assert.deepEqual(phone.sent[2], { realtimeInput: { activityStart: {} } });
	phone.hear(new Uint8Array([1, 2, 3, 4]));
	assert.deepEqual(Object.keys(phone.sent[3].realtimeInput), ['audio']);

	const guesses = (text: string) => ({
		serverContent: { interimInputTranscription: { text } },
	});
	const hears = (text: string) => ({
		serverContent: { inputTranscription: { text } },
	});
	phone.receive(guesses('Afegeix'));
	phone.receive(hears('Afegeix '));
	phone.receive(guesses('un botó'));
	assert.deepEqual(told.heard, ['Afegeix', 'Afegeix', 'Afegeix un botó']);

	phone.sent.length = 0;
	const finishing = dictation.finish();
	assert.ok(phone.microphoneStopped);
	assert.deepEqual(phone.sent, [{ realtimeInput: { activityEnd: {} } }]);
	phone.hear(new Uint8Array([5, 6]));
	assert.equal(phone.sent.length, 1);
	// The last words come after the person stops; each piece waits again.
	t.mock.timers.tick(LAST_WORDS_MS - 1);
	phone.receive(hears('un botó'));
	t.mock.timers.tick(LAST_WORDS_MS - 1);
	assert.ok(!phone.closed);
	t.mock.timers.tick(1);

	assert.equal(await finishing, 'Afegeix un botó');
	assert.ok(phone.closed);
	assert.deepEqual(told.closed, []);
});

test('dictation that cannot start says why, and one cut short tells the editor', async () => {
	const turnedAway = new Phone();
	const starting = startGeminiDictation(
		SESSION,
		dictating().options,
		turnedAway.parts,
	);
	turnedAway.socket.onclose?.({ code: 4402, reason: 'no' });
	await assert.rejects(starting, { message: 'unpaid' });

	const mute = new Phone();
	mute.denyMicrophone = true;
	await assert.rejects(
		dictationStarted(mute, dictating().options),
		/no microphone/,
	);
	assert.ok(mute.closed);

	const phone = new Phone();
	const { told, options } = dictating();
	await dictationStarted(phone, options);
	phone.socket.onclose?.({ code: 4402, reason: 'the credits are used up' });
	assert.deepEqual(told.closed, ['unpaid']);
	assert.ok(phone.microphoneStopped);

	const cancelled = new Phone();
	const quiet = dictating();
	const dictation = await dictationStarted(cancelled, quiet.options);
	dictation.cancel();
	assert.ok(cancelled.closed && cancelled.microphoneStopped);
	assert.deepEqual(quiet.told.closed, []);
});
