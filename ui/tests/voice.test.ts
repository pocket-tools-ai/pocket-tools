import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';

import { refusalReasonOf } from '../src/lib/gateway.ts';
import {
	type LiveParts,
	type LiveSocket,
	type ModelEvent,
	startElevenRealtime,
	withoutVoiceTags,
} from '../src/lib/voice/eleven-realtime.ts';
import { loudnessOfPcm16, nativeSound } from '../src/lib/voice/native-sound.ts';
import {
	downsample,
	fromBase64,
	fromPcm16,
	toBase64,
	toPcm16,
} from '../src/lib/voice/pcm.ts';
import { soundFor } from '../src/lib/voice/sound.ts';
import type { Voice, VoiceOptions } from '../src/lib/voice/voice.ts';

const SESSION = {
	url: 'https://gateway.example',
	session: 'the-session',
};

class Phone {
	url = '';
	sent: any[] = [];
	closed = false;
	socket!: LiveSocket;
	hear: (pcm16: Uint8Array) => void = () => {};
	microphoneStopped = false;
	played: { samples: number; rate: number }[] = [];
	hushed = 0;
	speaking: (now: boolean) => void = () => {};
	denyMicrophone = false;
	loudness = { microphone: 0, speaker: 0 };

	parts: LiveParts = {
		socket: url => {
			this.url = url;
			this.socket = {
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
			speaker: onSpeaking => {
				this.speaking = onSpeaking;
				return {
					play: (samples, rate) =>
						this.played.push({ samples: samples.length, rate }),
					hush: () => this.hushed++,
					wake: () => {},
					close: () => {},
					level: () => this.loudness.speaker,
				};
			},
		},
	};

	receive(event: ModelEvent) {
		this.socket.onmessage?.({ data: JSON.stringify(event) });
	}

	sentOf(type: string) {
		return this.sent.filter(event => event.type === type);
	}
}

function editor(overrides: Partial<VoiceOptions['calls']> = {}) {
	const heard = {
		changes: [] as string[],
		questions: [] as string[],
		names: [] as string[],
		stops: 0,
		said: [] as string[],
		heardSaid: [] as string[],
		turnsBegun: [] as string[],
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
			stopRequest: () => heard.stops++,
			...overrides,
		},
		onSaid: (text, newTurn) => {
			heard.said.push(text);
			if (newTurn) heard.turnsBegun.push(text);
		},
		onHeard: (text, isAboveAnswer) => {
			heard.heardSaid.push(text);
			const at = isAboveAnswer
				? heard.turnsBegun.length - 1
				: heard.turnsBegun.length;
			heard.turnsBegun.splice(at, 0, text);
		},
		onSpeaking: () => {},
		onClosed: ended =>
			heard.closed.push(refusalReasonOf(ended) ?? ended.message),
	};
	return { heard, options };
}

const settle = () => new Promise(resolve => setTimeout(resolve, 0));

/** Their timers would keep the test's process waiting. */
const talks: Voice[] = [];
afterEach(() => talks.splice(0).forEach(talk => talk.close()));

async function started(phone: Phone, options: VoiceOptions) {
	const starting = startElevenRealtime(SESSION, options, phone.parts);
	phone.socket.onopen?.({});
	phone.receive({ type: 'session.updated' });
	const voice = await starting;
	talks.push(voice);
	return voice;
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
	assert.deepEqual(phone.sent.shift(), { session: 'the-session' });
	const { type, session } = phone.sent.shift();
	assert.equal(type, 'session.update');
	assert.equal(session.model, undefined);
	assert.equal(session.instructions, options.instructions);
	assert.deepEqual(session.audio.input.format, {
		type: 'audio/pcm',
		rate: 24000,
	});
	assert.deepEqual(session.audio.input.transcription, { language: 'ca' });
	assert.deepEqual(
		session.tools.map((declared: { name: string }) => declared.name),
		['request_change', 'ask_question', 'name_tool', 'stop_request'],
	);
	const [greeting, goOn] = phone.sent.splice(0, 2);
	assert.equal(greeting.item.content[0].text, '(Greet the person.)');
	assert.deepEqual(goOn, { type: 'response.create' });
	phone.hear(new Uint8Array([1, 2, 3, 4]));
	assert.deepEqual(phone.sent, [
		{ type: 'input_audio_buffer.append', audio: 'AQIDBA==' },
	]);

	voice.close();
	assert.ok(phone.closed && phone.microphoneStopped);
});

function modelHears(phone: Phone) {
	phone.sent.length = 0;
	phone.hear(new Uint8Array([1, 2]));
	const [appended] = phone.sentOf('input_audio_buffer.append');
	return [...fromBase64(appended.audio)];
}

test('not listened to, the person is silent for the model rather than gone', async () => {
	const phone = new Phone();
	const { options } = editor();
	const voice = await started(phone, options);

	voice.setListening(false);
	assert.deepEqual(modelHears(phone), [0, 0]);
	voice.setListening(true);
	assert.deepEqual(modelHears(phone), [1, 2]);
});

test('the model hears its own voice only where the sound cancels the echo', async () => {
	for (const cancelsEcho of [false, true]) {
		const phone = new Phone();
		phone.parts.sound.cancelsEcho = cancelsEcho;
		await started(phone, editor().options);

		phone.speaking(true);
		assert.deepEqual(modelHears(phone), cancelsEcho ? [1, 2] : [0, 0]);
		phone.speaking(false);
		assert.deepEqual(modelHears(phone), [1, 2]);
	}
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

const calls = (
	call_id: string,
	name: string,
	args: object = {},
): ModelEvent => ({
	type: 'response.function_call_arguments.done',
	call_id,
	name,
	arguments: JSON.stringify(args),
});

const told = (phone: Phone) =>
	phone
		.sentOf('conversation.item.create')
		.filter(({ item }) => item.type === 'message')
		.map(({ item }) => item.content[0].text);

const timesAskedToSpeak = (phone: Phone) =>
	phone.sentOf('response.create').length;

async function talkWithASlowChange() {
	const phone = new Phone();
	let finish = (_answer: string) => {};
	const { heard, options } = editor({
		requestChange: () => new Promise(resolve => (finish = resolve)),
	});
	const voice = await started(phone, options);
	phone.receive({ type: 'response.created', response: { id: 'greeting' } });
	phone.receive({ type: 'response.done' });
	phone.sent.length = 0;
	return {
		phone,
		heard,
		voice,
		finish: async (answer: string) => {
			finish(answer);
			await settle();
		},
	};
}

test("the model's calls reach the editor and are answered at once", async () => {
	const { phone, heard } = await talkWithASlowChange();

	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	phone.receive(calls('a', 'request_change', { request: 'títol verd' }));
	phone.receive(calls('b', 'ask_question', { question: 'què diu?' }));
	phone.receive(calls('c', 'delete_everything'));
	phone.receive(calls('d', 'name_tool', { name: 'Compra' }));
	phone.receive(calls('e', 'stop_request'));
	await settle();

	assert.deepEqual(heard.questions, ['què diu?']);
	assert.deepEqual(heard.names, ['Compra']);
	assert.equal(heard.stops, 1);
	const answers = Object.fromEntries(
		phone
			.sentOf('conversation.item.create')
			.filter(({ item }) => item.type === 'function_call_output')
			.map(({ item }) => [item.call_id, JSON.parse(item.output)]),
	);
	assert.match(answers.a.result, /has begun/);
	assert.match(answers.b.result, /has begun/);
	assert.match(answers.c.error, /no function delete_everything/);
	assert.deepEqual(answers.d, { result: 'Compra' });
	assert.match(answers.e.result, /Stopped/);

	assert.equal(timesAskedToSpeak(phone), 0);
	phone.receive({ type: 'response.done' });
	assert.equal(timesAskedToSpeak(phone), 1);
});

test('the talk goes on while a change runs, and then the model says how it ended', async () => {
	const { phone, heard, finish } = await talkWithASlowChange();
	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	for (const event of says('r1', "D'acord.")) phone.receive(event);
	phone.receive(calls('a', 'request_change', { request: 'verd' }));
	phone.receive({ type: 'response.done' });
	await settle();

	assert.equal(timesAskedToSpeak(phone), 0);
	assert.deepEqual(modelHears(phone), [1, 2]);
	// The person talks meanwhile, and is answered.
	phone.receive({ type: 'input_audio_buffer.speech_started' });
	phone.receive(personSaid('Ja està?'));
	phone.receive({ type: 'input_audio_buffer.speech_stopped' });
	phone.receive({ type: 'response.created', response: { id: 'r2' } });
	for (const event of says('r2', 'Encara hi treballo.')) phone.receive(event);
	phone.receive({ type: 'response.done' });
	assert.deepEqual(heard.said, ["D'acord.", 'Encara hi treballo.']);

	await finish('El títol ja és verd.');
	assert.match(told(phone)[0], /change you asked for ended: El títol ja és/);
	assert.equal(timesAskedToSpeak(phone), 1);
	phone.receive({ type: 'response.created', response: { id: 'r3' } });
	for (const event of says('r3', 'Ja és verd.')) phone.receive(event);
	phone.receive({ type: 'response.done' });
	// All it says is shown, also how a change ended.
	assert.deepEqual(heard.said, [
		"D'acord.",
		'Encara hi treballo.',
		'Ja és verd.',
	]);
	assert.equal(timesAskedToSpeak(phone), 1);
});

test('a change that ends while someone talks interrupts nobody', async () => {
	const modelTalks = await talkWithASlowChange();
	modelTalks.phone.receive(calls('a', 'request_change', { request: 'verd' }));
	modelTalks.phone.receive({
		type: 'response.created',
		response: { id: 'r2' },
	});
	await modelTalks.finish('Fet.');
	assert.equal(timesAskedToSpeak(modelTalks.phone), 0);
	modelTalks.phone.receive({ type: 'response.done' });
	assert.equal(timesAskedToSpeak(modelTalks.phone), 1);

	const personTalks = await talkWithASlowChange();
	personTalks.phone.receive(calls('a', 'request_change', { request: 'verd' }));
	personTalks.phone.receive({ type: 'input_audio_buffer.speech_started' });
	await personTalks.finish('Fet.');
	personTalks.phone.receive({
		type: 'response.created',
		response: { id: 'r2' },
	});
	personTalks.phone.receive({ type: 'response.done' });
	assert.equal(told(personTalks.phone).length, 1);
	assert.equal(timesAskedToSpeak(personTalks.phone), 0);
});

test('a cough the model does not answer holds nothing back for long', async t => {
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const phone = new Phone();
	const { options } = editor();
	const starting = startElevenRealtime(SESSION, options, phone.parts);
	phone.receive({ type: 'session.updated' });
	await starting;
	phone.receive({ type: 'response.created', response: { id: 'greeting' } });
	phone.receive({ type: 'response.done' });
	phone.sent.length = 0;

	phone.receive({ type: 'input_audio_buffer.speech_started' });
	phone.receive(calls('a', 'name_tool', { name: 'Compra' }));
	for (let i = 0; i < 10; i++) await Promise.resolve();
	phone.receive({ type: 'input_audio_buffer.speech_stopped' });
	assert.equal(timesAskedToSpeak(phone), 0);
	t.mock.timers.tick(2000);
	assert.equal(timesAskedToSpeak(phone), 1);
});

const says = (response_id: string, delta: string): ModelEvent[] => [
	{
		type: 'response.output_audio.delta',
		response_id,
		delta: toBase64(toPcm16(new Float32Array(480))),
	},
	{ type: 'response.output_audio_transcript.delta', response_id, delta },
];

test('what the model says is played and shown, and hushed when talked over', async () => {
	const phone = new Phone();
	const { heard, options } = editor();
	await started(phone, options);
	const receive = (events: ModelEvent[]) =>
		events.forEach(event => phone.receive(event));

	receive([{ type: 'response.created', response: { id: 'r1' } }]);
	receive(says('r1', "[cheerful] D'acord, "));
	receive(says('r1', 'ho canvio.'));
	receive([
		{ type: 'response.done' },
		{ type: 'response.created', response: { id: 'r2' } },
	]);
	receive(says('r2', 'Fet.'));
	receive([{ type: 'input_audio_buffer.speech_started' }]);
	// What was on its way when the person began to talk.
	receive(says('r2', ' Vols res més?'));

	assert.deepEqual(phone.played, [
		{ samples: 480, rate: 24000 },
		{ samples: 480, rate: 24000 },
		{ samples: 480, rate: 24000 },
	]);
	assert.deepEqual(heard.said, ["D'acord, ", "D'acord, ho canvio.", 'Fet.']);
	assert.deepEqual(heard.turnsBegun, ["D'acord, ", 'Fet.']);
	assert.equal(phone.hushed, 1);
});

test('the tags the model directs its voice with are not shown, whole or half written', () => {
	assert.equal(withoutVoiceTags('[laughs] Hola'), 'Hola');
	assert.equal(withoutVoiceTags('Hola [warm tone] Maria'), 'Hola Maria');
	assert.equal(withoutVoiceTags('Hola [war'), 'Hola');
	assert.equal(withoutVoiceTags('Hola ['), 'Hola');
	assert.equal(withoutVoiceTags('La nota [1] i [Nom]'), 'La nota [1] i [Nom]');
});

test('a session that cannot start says why, and one that ends tells the editor', async () => {
	const refused = new Phone();
	const starting = startElevenRealtime(
		SESSION,
		editor().options,
		refused.parts,
	);
	refused.socket.onclose?.({ code: 1011, reason: 'no model' });
	await assert.rejects(starting, /no model/);

	for (const [code, refused] of [
		[4401, 'signedOut'],
		[4402, 'unpaid'],
	] as const) {
		const turnedAway = new Phone();
		const starting = startElevenRealtime(
			SESSION,
			editor().options,
			turnedAway.parts,
		);
		turnedAway.socket.onclose?.({ code, reason: 'no' });
		await assert.rejects(starting, error => refusalReasonOf(error) === refused);
	}

	const misunderstood = new Phone();
	const beginning = startElevenRealtime(
		SESSION,
		editor().options,
		misunderstood.parts,
	);
	misunderstood.receive({ type: 'error', error: { message: 'no such model' } });
	await assert.rejects(beginning, /no such model/);
	assert.ok(misunderstood.closed);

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

test('what the person said is shown a turn at a time', async () => {
	const phone = new Phone();
	const { heard, options } = editor();
	await started(phone, options);
	const hears = (transcript: string): ModelEvent => ({
		type: 'conversation.item.input_audio_transcription.completed',
		transcript,
	});

	phone.receive(hears('Vull una llista '));
	phone.receive(hears(' '));
	phone.receive(hears('Més gran'));

	assert.deepEqual(heard.heardSaid, ['Vull una llista', 'Més gran']);
	assert.deepEqual(heard.turnsBegun, ['Vull una llista', 'Més gran']);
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

const personSaid = (transcript: string): ModelEvent => ({
	type: 'conversation.item.input_audio_transcription.completed',
	transcript,
});

test('what the person said is shown above the answer that came before its text', async () => {
	const { phone, heard } = await talkWithASlowChange();
	phone.receive({ type: 'input_audio_buffer.speech_started' });
	phone.receive({ type: 'input_audio_buffer.speech_stopped' });
	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	for (const event of says('r1', "D'acord.")) phone.receive(event);
	// Shown as it is said, before the person's words come as text.
	assert.deepEqual(heard.turnsBegun, ["D'acord."]);
	assert.equal(phone.played.length, 1);

	phone.receive(personSaid('Fes-ho verd'));

	assert.deepEqual(heard.turnsBegun, ['Fes-ho verd', "D'acord."]);
});

test('an answer to what never came as text is shown as it is said', async () => {
	const { phone, heard } = await talkWithASlowChange();
	phone.receive({ type: 'input_audio_buffer.speech_started' });
	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	for (const event of says('r1', 'Digues.')) phone.receive(event);

	assert.deepEqual(heard.said, ['Digues.']);
});

test('asked to speak in vain, it is asked again, a few times', async t => {
	const { phone, finish } = await talkWithASlowChange();
	phone.receive(calls('a', 'request_change', { request: 'verd' }));
	t.mock.timers.enable({ apis: ['setTimeout'] });
	const finishing = finish('Fet.');
	t.mock.timers.tick(0);
	await Promise.resolve();
	t.mock.timers.tick(0);
	await finishing;
	assert.equal(timesAskedToSpeak(phone), 1);

	for (let i = 0; i < 6; i++) t.mock.timers.tick(5000);

	assert.equal(timesAskedToSpeak(phone), 3);
});

test('a change begun without a word is spoken of', async () => {
	const { phone } = await talkWithASlowChange();
	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	phone.receive(calls('a', 'request_change', { request: 'verd' }));
	await settle();
	phone.receive({ type: 'response.done' });
	assert.equal(timesAskedToSpeak(phone), 1);
});

test('a stopped change is spoken of once', async () => {
	const phone = new Phone();
	let stop = () => {};
	const { options } = editor({
		requestChange: () =>
			new Promise((_, reject) => (stop = () => reject(new Error('Stopped.')))),
		stopRequest: () => stop(),
	});
	await started(phone, options);
	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	for (const event of says('r1', "D'acord.")) phone.receive(event);
	phone.receive(calls('a', 'request_change', { request: 'verd' }));
	phone.receive({ type: 'response.done' });
	phone.sent.length = 0;

	phone.receive({ type: 'response.created', response: { id: 'r2' } });
	phone.receive(calls('b', 'stop_request'));
	await settle();
	phone.receive({ type: 'response.done' });
	phone.receive({ type: 'response.created', response: { id: 'r3' } });
	phone.receive({ type: 'response.done' });

	assert.equal(timesAskedToSpeak(phone), 1);
});

test('a change an earlier talk began is spoken of in the next', async () => {
	const phone = new Phone();
	let finish = (_answer: string) => {};
	const { options } = editor();
	options.opening = '';
	options.requestUnderWay = new Promise(resolve => (finish = resolve));
	await started(phone, options);
	assert.match(told(phone)[0], /still under way/);
	assert.equal(timesAskedToSpeak(phone), 0);

	finish('El títol ja és verd.');
	await settle();

	assert.match(told(phone)[1], /ended: El títol ja és verd/);
	assert.equal(timesAskedToSpeak(phone), 1);
});

test("ElevenLabs' own answer to a result is not heard after the model said what it did", async () => {
	const { phone, heard } = await talkWithASlowChange();
	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	for (const event of says('r1', 'De moment li dic «Compra».')) {
		phone.receive(event);
	}
	phone.receive(calls('a', 'name_tool', { name: 'Compra' }));
	phone.receive(calls('b', 'request_change', { request: 'una llista' }));
	phone.receive({ type: 'response.done' });
	await settle();
	const playedBefore = phone.played.length;

	// Unasked, it answers the results by saying it all again.
	phone.receive({ type: 'response.created', response: { id: 'r2' } });
	for (const event of says('r2', 'De moment li dic «Compra».')) {
		phone.receive(event);
	}
	phone.receive({ type: 'response.done' });

	assert.deepEqual(heard.said, ['De moment li dic «Compra».']);
	assert.equal(phone.played.length, playedBefore);
	assert.equal(phone.sentOf('response.cancel').length, 1);
	// Nor is it asked to say what it said already.
	assert.equal(timesAskedToSpeak(phone), 0);
});

test('a name given without a word is spoken of', async () => {
	const { phone } = await talkWithASlowChange();
	phone.receive({ type: 'response.created', response: { id: 'r1' } });
	phone.receive(calls('a', 'name_tool', { name: 'Compra' }));
	phone.receive({ type: 'response.done' });
	await settle();

	assert.equal(timesAskedToSpeak(phone), 1);
	assert.equal(phone.sentOf('response.cancel').length, 0);
});

test('how a request ended is told as the editor, not as the person', async () => {
	const { phone, finish } = await talkWithASlowChange();
	phone.receive(calls('a', 'request_change', { request: 'verd' }));
	await finish('Fet.');

	assert.match(told(phone)[0], /^\(Not the person: the editor tells you/);
});
