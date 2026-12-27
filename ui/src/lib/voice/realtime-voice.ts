// The editor's voice on TanStack AI's realtime client: which provider talks
// is the adapter's, and the token for a talk the agent gateway's.
import { toolDefinition } from '@tanstack/ai';
import { RealtimeClient } from '@tanstack/ai-client';
import { elevenlabsRealtime } from '@tanstack/ai-elevenlabs';
import type { RealtimeMessage } from '@tanstack/ai/client';

import { messageOf } from '../errors';
import { voiceTalkToken } from '../gateway';
import { expectMicrophoneRequest } from '../microphone';
import { type Line, VOICE_FUNCTIONS, requestEnded } from './agent';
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
	tellAgent: (text: string) => void,
): string {
	const tell = (how: string) => tellAgent(requestEnded(what, how));
	request.then(tell, error => tell(`not done. ${messageOf(error)}`));
	return 'It has begun. You told them already: say nothing more now. The editor will tell you how it ended.';
}

/** What the agent is answered when it calls one of `VOICE_FUNCTIONS`. */
export async function answerToolCall(
	name: string,
	input: Record<string, unknown>,
	calls: VoiceCalls,
	tellAgent: (text: string) => void,
): Promise<string> {
	const text = (argument: string) => String(input[argument] ?? '');
	switch (name) {
		case 'request_change':
			return startRequest(
				'the change you asked for',
				calls.requestChange(text('request')),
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
	private lastHeard = '';

	constructor(onSaid: (text: string, newTurn: boolean) => void) {
		this.onSaid = onSaid;
	}

	heard(spokenSoFar: string | null) {
		if (!spokenSoFar || spokenSoFar === this.lastHeard) return;
		this.lastHeard = spokenSoFar;
		this.show(spokenSoFar);
	}

	written(said: string) {
		this.show(said);
		this.isTurnUnderWay = false;
		this.isTurnShown = false;
		this.lastHeard = '';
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

/** What the editor tells the agent waits until the agent is quiet: told while
 * it speaks, ElevenLabs cuts it off mid-sentence. */
export class EditorMessages {
	private send: (text: string) => void;
	private waiting: string[] = [];
	private isAgentSpeaking = false;
	private quietTimer?: ReturnType<typeof setTimeout>;

	constructor(send: (text: string) => void) {
		this.send = send;
	}

	tell(text: string) {
		this.waiting.push(text);
		if (!this.isAgentSpeaking && !this.quietTimer) this.sendWaiting();
	}

	agentSpeaks(speaking: boolean) {
		this.isAgentSpeaking = speaking;
		clearTimeout(this.quietTimer);
		this.quietTimer = undefined;
		// Its voice pauses when the next words are late, and goes on.
		if (!speaking)
			this.quietTimer = setTimeout(() => {
				this.quietTimer = undefined;
				this.sendWaiting();
			}, QUIET_BEFORE_TELLING_MS);
	}

	forget() {
		clearTimeout(this.quietTimer);
		this.quietTimer = undefined;
		this.waiting = [];
	}

	private sendWaiting() {
		if (this.waiting.length === 0) return;
		const text = this.waiting.join('\n\n');
		this.waiting = [];
		this.send(text);
	}
}

const QUIET_BEFORE_TELLING_MS = 500;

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

export async function startRealtimeVoice(
	options: VoiceOptions,
): Promise<Voice> {
	let isClosedByUs = false;
	let isPersonListening = true;
	let isAgentSpeaking = false;
	// The talk begins listening.
	let isMicrophoneOn = true;
	const switchMicrophone = () => {
		const on =
			isPersonListening && !(microphoneHearsSpeakers && isAgentSpeaking);
		if (on === isMicrophoneOn) return;
		isMicrophoneOn = on;
		if (on) client.startListening();
		else client.stopListening();
	};

	const agentTurns = new AgentTurns(options.onSaid);
	const editorMessages = new EditorMessages(text => {
		agentTurns.hidesNextTurn = true;
		client.sendText(text);
	});
	const tellHowItEnded = (text: string) => editorMessages.tell(text);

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

	const client = new RealtimeClient({
		adapter: elevenlabsRealtime(),
		getToken: voiceTalkToken,
		tools,
		onMessage: message => {
			const line = lineToShow(message);
			if (!line) return;
			if (line.from === 'person') {
				// What it says next answers them.
				agentTurns.hidesNextTurn = false;
				options.onHeard(line.text);
			} else agentTurns.written(line.text);
		},
		onModeChange: mode => {
			// The microphone stopped, by the person or while the agent speaks: it
			// says nothing of the agent.
			if (mode === 'idle') return;
			isAgentSpeaking = mode === 'speaking';
			options.onSpeaking(isAgentSpeaking);
			editorMessages.agentSpeaks(isAgentSpeaking);
			switchMicrophone();
		},
		onDisconnect: () => {
			editorMessages.forget();
			if (!isClosedByUs) options.onClosed(new Error('the talk ended'));
		},
	});
	client.onStateChange(state =>
		agentTurns.heard(state.pendingAssistantTranscript),
	);

	// The app lets the webview have the microphone only when it expects it.
	await expectMicrophoneRequest();
	try {
		await client.connect();
	} catch (error) {
		client.destroy();
		throw error;
	}
	agentTurns.hidesNextTurn = options.openingIsRetold ?? false;
	client.sendText(options.opening);
	if (options.requestUnderWay)
		startRequest(
			'what was under way before this talk',
			options.requestUnderWay,
			tellHowItEnded,
		);

	return {
		setListening(wanted) {
			isPersonListening = wanted;
			switchMicrophone();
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
			editorMessages.forget();
			void client.disconnect().finally(() => client.destroy());
		},
	};
}
