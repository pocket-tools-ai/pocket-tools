import {
	Behavior,
	FunctionResponseScheduling,
	GoogleGenAI,
	type LiveServerMessage,
	Modality,
	type Session,
	Type,
} from '@google/genai';

import { MICROPHONE_RATE, Microphone } from './microphone';
import { base64ToBytes, bytesToBase64 } from './pcm';
import { Speaker } from './speaker';
import type { VoiceSession, VoiceState } from './voice-session';

const MODEL = 'gemini-4-live';
const LANGUAGE = 'ca';

const INSTRUCTIONS = `You are the voice of a workshop where someone shapes a small app (a "tool")
by talking. They see the tool on screen and never see code. Speak Catalan, warmly and briefly,
like a helpful person sitting next to them.

When they ask for any change to the tool (how it looks, what it does, what it stores), call
request_change with their request in their own words, adding only what earlier turns make clear.
Say in a few words that you are on it. While a change is under way, you can keep chatting, but
if they ask for another change, tell them "un moment, encara hi estic treballant" and do not call
request_change again until the first one is done.

When the result of a change arrives, tell them in one or two sentences what is different now.
If it failed, say so plainly and suggest trying again. Never mention files, code or tools.`;

const REQUEST_CHANGE = {
	name: 'request_change',
	description:
		'Changes the tool as the person asked. The result says what changed, once it is done.',
	behavior: Behavior.NON_BLOCKING,
	parameters: {
		type: Type.OBJECT,
		properties: {
			request: {
				type: Type.STRING,
				description: 'What the person wants changed, in their words.',
			},
		},
		required: ['request'],
	},
};

/** A voice session on Gemini Live. */
export class GeminiLiveSession implements VoiceSession {
	private session?: Session;
	private microphone = new Microphone();
	private speaker?: Speaker;
	private changeHandler?: (request: string) => Promise<string>;
	private stateHandler?: (state: VoiceState) => void;
	private transcriptHandler?: (text: string) => void;
	private changeInProgress = false;
	private resumptionHandle?: string;
	private transcript = '';
	private stopped = false;

	constructor(private apiKey: string) {}

	onChangeRequest(handler: (request: string) => Promise<string>) {
		this.changeHandler = handler;
	}

	onState(handler: (state: VoiceState) => void) {
		this.stateHandler = handler;
	}

	onTranscript(handler: (text: string) => void) {
		this.transcriptHandler = handler;
	}

	async start() {
		this.stopped = false;
		this.setState('connecting');
		this.speaker = new Speaker();
		await this.connect();
		await this.microphone.start(pcm =>
			this.session?.sendRealtimeInput({
				audio: {
					data: bytesToBase64(pcm),
					mimeType: `audio/pcm;rate=${MICROPHONE_RATE}`,
				},
			}),
		);
		this.setState('listening');
	}

	stop() {
		this.stopped = true;
		this.microphone.stop();
		this.speaker?.close();
		this.session?.close();
		this.session = undefined;
		this.setState('closed');
	}

	setMuted(muted: boolean) {
		this.microphone.muted = muted;
		this.setState(muted ? 'muted' : 'listening');
	}

	private async connect() {
		if (this.apiKey === '') {
			throw new Error('add GEMINI_API_KEY to .env.local and rebuild');
		}
		const ai = new GoogleGenAI({ apiKey: this.apiKey });
		this.session = await ai.live.connect({
			model: MODEL,
			config: {
				responseModalities: [Modality.AUDIO],
				speechConfig: { languageCode: LANGUAGE },
				systemInstruction: INSTRUCTIONS,
				tools: [{ functionDeclarations: [REQUEST_CHANGE] }],
				outputAudioTranscription: {},
				// Without these an audio session ends after 15 minutes and every
				// connection after about 10.
				contextWindowCompression: { slidingWindow: {} },
				sessionResumption: { handle: this.resumptionHandle },
			},
			callbacks: {
				onmessage: message => this.receive(message),
				onclose: () => this.reconnectUnlessStopped(),
			},
		});
	}

	private async reconnectUnlessStopped() {
		if (this.stopped) return;
		this.setState('connecting');
		try {
			await this.connect();
			this.setState(this.microphone.muted ? 'muted' : 'listening');
		} catch (error) {
			console.error('The voice session could not reconnect', error);
			this.stop();
		}
	}

	private receive(message: LiveServerMessage) {
		if (message.sessionResumptionUpdate?.resumable) {
			this.resumptionHandle = message.sessionResumptionUpdate.newHandle;
		}
		if (message.goAway) this.session?.close();
		message.toolCall?.functionCalls?.forEach(call => {
			if (call.name === REQUEST_CHANGE.name && call.id !== undefined) {
				const request = String(call.args?.request ?? '');
				this.runChange(call.id, request);
			}
		});

		const content = message.serverContent;
		if (content === undefined) return;
		if (content.interrupted) {
			this.speaker?.silence();
			this.transcript = '';
		}
		content.modelTurn?.parts?.forEach(part => {
			const audio = part.inlineData?.data;
			if (audio === undefined) return;
			this.speaker?.play(base64ToBytes(audio));
			this.setState('speaking');
		});
		const said = content.outputTranscription?.text;
		if (said !== undefined) {
			this.transcript += said;
			this.transcriptHandler?.(this.transcript);
		}
		if (content.turnComplete) {
			this.transcript = '';
			this.setState(this.microphone.muted ? 'muted' : 'listening');
		}
	}

	private async runChange(callId: string, request: string) {
		const answer = (response: Record<string, unknown>) =>
			this.session?.sendToolResponse({
				functionResponses: [
					{
						id: callId,
						name: REQUEST_CHANGE.name,
						response,
						scheduling: FunctionResponseScheduling.INTERRUPT,
					},
				],
			});
		if (this.changeInProgress || this.changeHandler === undefined) {
			answer({ error: 'Another change is still under way.' });
			return;
		}
		this.changeInProgress = true;
		try {
			answer({ whatChanged: await this.changeHandler(request) });
		} catch (error) {
			answer({ error: String(error) });
		} finally {
			this.changeInProgress = false;
		}
	}

	private setState(state: VoiceState) {
		this.stateHandler?.(state);
	}
}
