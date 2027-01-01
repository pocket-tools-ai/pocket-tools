// The editor's voice on TanStack AI's realtime client: which provider talks
// is the adapter's, and the token for a talk the agent gateway's.
import { toolDefinition } from '@tanstack/ai';
import { RealtimeClient } from '@tanstack/ai-client';
import {
	type ElevenLabsTalk,
	elevenlabsRealtime,
} from '@tanstack/ai-elevenlabs';
import type { RealtimeMessage } from '@tanstack/ai/client';

import { messageOf } from '../errors';
import { voiceTalkToken } from '../gateway';
import { expectMicrophoneRequest } from '../microphone';
import {
	type EditorNews,
	type Line,
	VOICE_FUNCTIONS,
	changeAnnounced,
	newsToKnow,
	newsToSay,
	requestAnswered,
	requestFailed,
} from './agent';
import type { Voice, VoiceCalls, VoiceOptions } from './voice';

/** What the model says, without the tags it directs its voice with, such as
 * `[cheerful]`. */
export function removeVoiceTags(said: string): string {
	return said
		.replace(/\s*\[\p{Ll}[\p{L} '’-]*\]/gu, '')
		.replace(/\s+/g, ' ')
		.trim();
}

/** A line of the conversation: what the agent said, or the person's words
 * as heard. What the editor told the agent comes as text, not audio, and is
 * none. */
export function lineToShow(message: RealtimeMessage): Line | undefined {
	const transcript = message.parts
		.map(part => (part.type === 'audio' ? (part.transcript ?? '') : ''))
		.join(' ')
		.trim();
	if (message.role === 'assistant') {
		const said = removeVoiceTags(transcript);
		return said ? { from: 'agent', text: said } : undefined;
	}
	// A silence they kept is told as a turn of its own, "...".
	const hasWords = /[\p{L}\p{N}]/u.test(transcript);
	return hasWords ? { from: 'person', text: transcript } : undefined;
}

/** A change or a question is answered at once, and the agent is told how it
 * ended when it does: `tellAgent` sends it. */
export function startRequest(
	what: string,
	request: Promise<string>,
	tellAgent: (news: EditorNews) => void,
): string {
	request.then(
		answer => tellAgent(requestAnswered(what, answer)),
		error => tellAgent(requestFailed(what, messageOf(error))),
	);
	return 'It has begun. You told them already: say nothing more now. The editor will tell you how it ended.';
}

/** What the agent is answered when it calls one of `VOICE_FUNCTIONS`. */
export async function answerToolCall(
	name: string,
	input: Record<string, unknown>,
	calls: VoiceCalls,
	tellAgent: (news: EditorNews) => void,
): Promise<string> {
	const text = (argument: string) => String(input[argument] ?? '');
	switch (name) {
		case 'request_change':
			return startRequest(
				'the change you asked for',
				calls.requestChange(text('request'), whatItWillDo =>
					tellAgent(changeAnnounced(whatItWillDo)),
				),
				tellAgent,
			);
		case 'ask_question':
			return startRequest(
				'the question you asked',
				calls.askQuestion(text('question')),
				tellAgent,
			);
		case 'name_tool':
			return calls.nameTool(text('name'));
		case 'stop_request':
			calls.stopRequest();
			return 'Stopped, if anything was under way.';
		case 'pause_talk':
			calls.pauseTalk();
			return 'Paused. Say nothing.';
		default:
			throw new Error(`There is no function ${name}`);
	}
}

/** Each of the agent's turns as one line: shown as soon as its voice is
 * heard, growing with it, and then as the model wrote it. ElevenLabs sends
 * the model's words only once it wrote them all, a second or more after the
 * voice began. */
export class AgentTurns {
	/** The next turn retells what the conversation shows already in the
	 * editor's own words, such as how a request ended: not twice. */
	hidesNextTurn = false;
	private onSaid: (text: string, newTurn: boolean) => void;
	private isTurnUnderWay = false;
	private isTurnHidden = false;
	private isTurnShown = false;
	private lastSpoken = '';

	constructor(onSaid: (text: string, newTurn: boolean) => void) {
		this.onSaid = onSaid;
	}

	/** As a response begins, and as the person speaks over one: also after a
	 * turn that was never written, or had no words but voice tags. */
	startTurn() {
		this.isTurnUnderWay = false;
		this.isTurnShown = false;
		this.lastSpoken = '';
	}

	spokenSoFar(spoken: string | null) {
		if (!spoken || spoken === this.lastSpoken) return;
		this.lastSpoken = spoken;
		this.show(spoken);
	}

	written(said: string) {
		this.show(said);
		this.startTurn();
	}

	private show(text: string) {
		if (!this.isTurnUnderWay) {
			this.isTurnUnderWay = true;
			this.isTurnHidden = this.hidesNextTurn;
			this.hidesNextTurn = false;
		}
		const said = removeVoiceTags(text);
		if (this.isTurnHidden || !said) return;
		this.onSaid(said, !this.isTurnShown);
		this.isTurnShown = true;
	}
}

/** What the editor tells the agent waits until both the agent and the person
 * have been quiet for a moment: told while the agent speaks, ElevenLabs cuts
 * it off mid-sentence; told as the person begins to speak, it answers the
 * editor over them. While the talk is paused, and from then until the person
 * talks, the agent is only let know. */
export class EditorMessages {
	private say: (text: string) => void;
	private letKnow: (text: string) => void;
	private waiting: EditorNews[] = [];
	private isPaused = false;
	private isSilentUntilPersonTalks = false;
	private isAgentSpeaking = false;
	private isPersonSpeaking = false;
	private quietTimer?: ReturnType<typeof setTimeout>;

	constructor(say: (text: string) => void, letKnow: (text: string) => void) {
		this.say = say;
		this.letKnow = letKnow;
	}

	tell(...news: EditorNews[]) {
		this.waiting = [...this.waiting, ...news].filter(
			({ isOutdatedByNext }, at, all) =>
				!isOutdatedByNext || at === all.length - 1,
		);
		if (this.isPaused || this.isSilentUntilPersonTalks) this.letKnowWaiting();
		else if (!this.isAnyoneSpeaking && !this.quietTimer) this.sendWaiting();
	}

	setPaused(paused: boolean) {
		this.isPaused = paused;
		if (paused) this.letKnowWaiting();
		else this.staySilentUntilPersonTalks();
	}

	staySilentUntilPersonTalks() {
		this.isSilentUntilPersonTalks = true;
		this.letKnowWaiting();
	}

	personTalked() {
		this.isSilentUntilPersonTalks = false;
	}

	agentSpeaks(speaking: boolean) {
		if (speaking === this.isAgentSpeaking) return;
		this.isAgentSpeaking = speaking;
		this.waitForQuiet();
	}

	personSpeaks(speaking: boolean) {
		if (speaking === this.isPersonSpeaking) return;
		this.isPersonSpeaking = speaking;
		this.waitForQuiet();
	}

	/** For the talk that begins again after this one dropped. */
	takeWaiting(): EditorNews[] {
		clearTimeout(this.quietTimer);
		this.quietTimer = undefined;
		const waiting = this.waiting;
		this.waiting = [];
		return waiting;
	}

	dropWaiting() {
		this.takeWaiting();
	}

	private get isAnyoneSpeaking() {
		return this.isAgentSpeaking || this.isPersonSpeaking;
	}

	private waitForQuiet() {
		clearTimeout(this.quietTimer);
		this.quietTimer = undefined;
		// A voice pauses between words, and the agent's when its next words are
		// late, and goes on.
		if (!this.isAnyoneSpeaking)
			this.quietTimer = setTimeout(() => {
				this.quietTimer = undefined;
				this.sendWaiting();
			}, QUIET_BEFORE_TELLING_MS);
	}

	private sendWaiting() {
		if (this.waiting.length === 0) return;
		this.say(newsToSay(this.takeWaiting()));
	}

	private letKnowWaiting() {
		if (this.waiting.length === 0) return;
		this.letKnow(newsToKnow(this.takeWaiting()));
	}
}

const QUIET_BEFORE_TELLING_MS = 500;

/** The voice goes silent as the talk is paused, and what it was saying then is
 * still sent, and played unheard: gone on with, only its next turn sounds. */
export class VoiceSilencer {
	private setVolume: (volume: 0 | 1) => void;
	private isPaused = false;
	isSilenced = false;

	constructor(setVolume: (volume: 0 | 1) => void) {
		this.setVolume = setVolume;
	}

	pause() {
		this.isPaused = true;
		this.setSilenced(true);
	}

	goOn(isMidTurn: boolean) {
		this.isPaused = false;
		if (!isMidTurn) this.setSilenced(false);
	}

	turnBegins() {
		if (!this.isPaused) this.setSilenced(false);
	}

	private setSilenced(silenced: boolean) {
		if (silenced === this.isSilenced) return;
		this.isSilenced = silenced;
		this.setVolume(silenced ? 0 : 1);
	}
}

// WebKitGTK, Linux's webview, puts what the speakers play into the microphone
// whatever `echoCancellation` asks, and the agent answered its own voice. There
// the microphone is off while the agent speaks: the person can't talk over it.
// The other webviews cancel the echo, and they can.
const microphoneHearsSpeakers = navigator.userAgent.includes('X11');

// ElevenLabs measures a level as the mean of the voice's spectrum, which
// speech keeps low: measured in the app, a person speaking reaches about 0.04
// and the agent about 0.3. Scaled so that speech reaches the top.
const PERSON_LEVEL_SCALE = 14;
const MODEL_LEVEL_SCALE = 2.5;
// Half of what speech reaches: a room's hum is not the person speaking.
const PERSON_SPEAKS_ABOVE = 0.02;
const VOICE_SOUNDS_ABOVE = 0.01;
const VOICE_HELD_BACK_AFTER_MS = 1500;
const SOUND_CHECK_INTERVAL_MS = 100;

/** ElevenLabs asks twice as a talk begins, the second time once it is connected,
 * which can take longer than the app waits for a request it expects. */
async function expectingEachMicrophoneRequest(work: () => Promise<void>) {
	const { mediaDevices } = navigator;
	const request = mediaDevices.getUserMedia.bind(mediaDevices);
	mediaDevices.getUserMedia = async constraints => {
		await expectMicrophoneRequest();
		return request(constraints);
	};
	try {
		await work();
	} finally {
		mediaDevices.getUserMedia = request;
	}
}

// Android's webview says of its permission only that it would ask.
const MICROPHONE_WORKED = 'microphone-worked';

async function askForMicrophone() {
	localStorage.removeItem(MICROPHONE_WORKED);
	const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
	for (const track of stream.getTracks()) track.stop();
	localStorage.setItem(MICROPHONE_WORKED, 'yes');
}

/** A talk that gets no microphone holds a place among those that can go on at
 * once: the gateway is asked for one before the microphone opens only where it
 * opened the last time. */
function requestTokenEarly() {
	if (!localStorage.getItem(MICROPHONE_WORKED)) return;
	const token = voiceTalkToken();
	// It is awaited only once the microphone is open, if it opens.
	token.catch(() => {});
	return token;
}

export async function startRealtimeVoice(
	options: VoiceOptions,
): Promise<Voice> {
	let isClosedByUs = false;
	let isPaused = false;
	let elevenLabsTalk: ElevenLabsTalk | undefined;
	// As ElevenLabs tells it, never from our own microphone starting or
	// stopping, which changes the client's mode too.
	let isVoiceSpeaking = false;
	let isVoiceHeard = false;
	let voiceLastSoundedAt = 0;
	// The talk begins listening.
	let isMicrophoneOn = true;
	const applyMicrophone = () => {
		const on = !isPaused && !(microphoneHearsSpeakers && isVoiceHeard);
		if (on === isMicrophoneOn) return;
		isMicrophoneOn = on;
		if (on) client.startListening();
		else client.stopListening();
	};
	const voiceIsHeard = (heard: boolean) => {
		if (heard === isVoiceHeard) return;
		isVoiceHeard = heard;
		options.onSpeaking(heard);
		editorMessages.agentSpeaks(heard);
		applyMicrophone();
	};
	const checkSound = () => {
		const audio = client.audio;
		const now = Date.now();
		if ((audio?.outputLevel ?? 0) > VOICE_SOUNDS_ABOVE)
			voiceLastSoundedAt = now;
		// A webview may hold the voice's sound back, and ElevenLabs then speaks
		// for ever: on Linux the microphone would stay off, and what the editor
		// tells it would wait for good.
		voiceIsHeard(
			isVoiceSpeaking &&
				!voiceSilencer.isSilenced &&
				now - voiceLastSoundedAt < VOICE_HELD_BACK_AFTER_MS,
		);
		editorMessages.personSpeaks(
			isMicrophoneOn && (audio?.inputLevel ?? 0) > PERSON_SPEAKS_ABOVE,
		);
	};
	let checkingSound: ReturnType<typeof setInterval> | undefined;

	const agentTurns = new AgentTurns(options.onSaid);
	const editorMessages = new EditorMessages(
		text => {
			agentTurns.hidesNextTurn = true;
			client.sendText(text);
		},
		text => elevenLabsTalk?.sendContextualUpdate(text),
	);
	const tellHowItEnded = (news: EditorNews) => editorMessages.tell(news);
	const voiceSilencer = new VoiceSilencer(volume =>
		elevenLabsTalk?.setVolume({ volume }),
	);

	const tools = VOICE_FUNCTIONS.map(fn =>
		toolDefinition({
			name: fn.name,
			description: fn.description,
			inputSchema: fn.parameters,
		}).client(input =>
			answerToolCall(
				fn.name,
				(input ?? {}) as Record<string, unknown>,
				options.calls,
				tellHowItEnded,
			).catch(error => `Error: ${messageOf(error)}`),
		),
	);

	let earlyToken = requestTokenEarly();
	const client = new RealtimeClient({
		adapter: elevenlabsRealtime({
			// ElevenLabs waits 3 seconds on Android, for it to change to the sound of
			// a call: measured on three phones, it has long before the voice begins.
			connectionDelay: { default: 0 },
			onVoiceSpeaking: speaking => {
				isVoiceSpeaking = speaking;
				if (speaking) voiceLastSoundedAt = Date.now();
				voiceIsHeard(speaking && !voiceSilencer.isSilenced);
			},
			onResponseBegins: () => {
				agentTurns.startTurn();
				voiceSilencer.turnBegins();
			},
			onTalkStarted: talk => (elevenLabsTalk = talk),
		}),
		getToken: () => {
			const token = earlyToken ?? voiceTalkToken();
			earlyToken = undefined;
			return token;
		},
		tools,
		onMessage: message => {
			const line = lineToShow(message);
			if (!line) return;
			if (line.from === 'person') {
				// What it says next answers them.
				agentTurns.hidesNextTurn = false;
				editorMessages.personTalked();
				options.onHeard(line.text);
			} else agentTurns.written(line.text);
		},
		onInterrupted: () => agentTurns.startTurn(),
		onDisconnect: () => {
			clearInterval(checkingSound);
			const untold = editorMessages.takeWaiting();
			if (!isClosedByUs) options.onClosed(new Error('the talk ended'), untold);
		},
	});
	client.onStateChange(state =>
		agentTurns.spokenSoFar(state.pendingAssistantTranscript),
	);

	try {
		await expectingEachMicrophoneRequest(async () => {
			await askForMicrophone();
			await client.connect();
		});
	} catch (error) {
		client.destroy();
		throw error;
	}
	checkingSound = setInterval(checkSound, SOUND_CHECK_INTERVAL_MS);
	agentTurns.hidesNextTurn = options.hidesAnswerToOpening ?? false;
	// ElevenLabs has the agent answer any text sent, also one that asks it to
	// say nothing.
	if (options.answersOpening) client.sendText(options.opening);
	else elevenLabsTalk?.sendContextualUpdate(options.opening);
	if (options.silentUntilPersonTalks)
		editorMessages.staySilentUntilPersonTalks();
	const untold = options.untoldByEarlierTalk ?? [];
	if (untold.length > 0) editorMessages.tell(...untold);
	if (options.requestUnderWay)
		startRequest(
			'what was under way before this talk',
			options.requestUnderWay,
			tellHowItEnded,
		);

	return {
		setPaused(paused) {
			if (paused === isPaused) return;
			isPaused = paused;
			if (paused) {
				voiceSilencer.pause();
				voiceIsHeard(false);
			} else voiceSilencer.goOn(isVoiceSpeaking);
			editorMessages.setPaused(paused);
			applyMicrophone();
		},
		levels() {
			const audio = client.audio;
			const person = isMicrophoneOn ? (audio?.inputLevel ?? 0) : 0;
			const model = audio?.outputLevel ?? 0;
			return {
				person: Math.min(1, person * PERSON_LEVEL_SCALE),
				model: Math.min(1, model * MODEL_LEVEL_SCALE),
			};
		},
		close() {
			if (isClosedByUs) return;
			isClosedByUs = true;
			editorMessages.dropWaiting();
			void client.disconnect().finally(() => client.destroy());
		},
	};
}
