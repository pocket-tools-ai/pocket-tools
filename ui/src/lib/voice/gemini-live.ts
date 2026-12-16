// Gemini's Live API as the tool editor's voice: one WebSocket through the
// agent gateway, the microphone going up as 16 kHz PCM, the model's voice
// coming down as 24 kHz PCM, and the editor's calls declared as functions.
// https://ai.google.dev/api/live
import type { VoiceSession } from '../bindings';
import {
	MICROPHONE_RATE,
	type Microphone,
	Speaker,
	openMicrophone,
} from './audio';
import { nativeSound } from './native-sound';
import { fromBase64, fromPcm16, toBase64 } from './pcm';
import type { Voice, VoiceOptions } from './voice';

/** The rate the model talks at unless it says another. */
const VOICE_RATE = 24000;
/** What the agent gateway closes a talk with when nobody is signed in, and
 * when no plan pays for it. */
const WHY_REFUSED: Record<number, string> = {
	4401: 'signed-out',
	4402: 'unpaid',
};

/** As much of a WebSocket as this needs, so a test can stand in for it. */
export interface LiveSocket {
	binaryType: string;
	onopen: ((event: unknown) => void) | null;
	onmessage: ((event: { data: unknown }) => void) | null;
	onclose: ((event: { code?: number; reason?: string }) => void) | null;
	send(data: string): void;
	close(): void;
}

/** The phone's sound, so a test can stand in for it. */
export interface LiveSound {
	/** Whether what the microphone hears comes without the echo of what the
	 * speaker plays. Where it does not, the model's own voice must not cut
	 * off what it is saying, and the person can't talk over it. */
	cancelsEcho: boolean;
	openMicrophone(onChunk: (pcm16: Uint8Array) => void): Promise<Microphone>;
	speaker(onSpeaking: (speaking: boolean) => void): {
		play(samples: Float32Array<ArrayBuffer>, rate: number): void;
		hush(): void;
		wake(): void;
		close(): void;
		level(): number;
	};
}

export interface LiveParts {
	socket(url: string): LiveSocket;
	sound: LiveSound;
}

const webviewSound = (cancelsEcho: boolean): LiveSound => ({
	cancelsEcho,
	openMicrophone,
	speaker: onSpeaking => new Speaker(onSpeaking),
});

/** The sound to talk with on the device `userAgent` names. A phone's
 * webview cancels the echo of what it plays. WebKitGTK, on Linux, cancels
 * none, so there the app plays and hears through its own sound, which
 * does. Other computers' webviews are not known to. */
export function soundFor(userAgent: string): LiveSound {
	if (/Android|iPhone|iPad/.test(userAgent)) return webviewSound(true);
	if (/Linux/.test(userAgent)) return nativeSound;
	return webviewSound(false);
}

const thisPhone: LiveParts = {
	socket: url => new WebSocket(url) as unknown as LiveSocket,
	sound: soundFor(globalThis.navigator?.userAgent ?? ''),
};

/** Opens a socket to the Live API through the agent gateway, which is told
 * whose talk it is first and then the talk's `setup`, as it is once the
 * socket opens. Which model talks is the gateway's to say. */
function openThroughGateway(
	parts: LiveParts,
	session: VoiceSession,
	setup: () => object,
): LiveSocket {
	const socket = parts.socket(session.url);
	socket.binaryType = 'arraybuffer';
	socket.onopen = () => {
		socket.send(JSON.stringify({ session: session.session }));
		socket.send(JSON.stringify({ setup: setup() }));
	};
	return socket;
}

/** Why a socket closed, as the editor knows it: one word for a talk the
 * gateway refused. */
function whyClosed(event: { code?: number; reason?: string }): string {
	return (
		WHY_REFUSED[event.code ?? 0] ||
		event.reason ||
		`the voice session closed (${event.code ?? '?'})`
	);
}

const text = (description: string) => ({ type: 'STRING', description });

const FUNCTIONS = [
	{
		name: 'request_change',
		description:
			'Changes the tool the person is looking at. It always edits the tool, takes from a few seconds to a minute, and answers with a sentence on what changed.',
		parameters: {
			type: 'OBJECT',
			properties: {
				request: text(
					'Everything the person asked to be different, complete, in their own words and language.',
				),
			},
			required: ['request'],
		},
	},
	{
		name: 'ask_question',
		description:
			'Answers a question about the tool as it is now: what it has, how it works, where something is. It never changes the tool.',
		parameters: {
			type: 'OBJECT',
			properties: {
				question: text(
					"The person's question, in their own words and language.",
				),
			},
			required: ['question'],
		},
	},
	{
		name: 'name_tool',
		description:
			'Gives the tool another name, at once, and answers with the name it now has. It changes nothing else.',
		parameters: {
			type: 'OBJECT',
			properties: {
				name: text(
					"The tool's new name: one to three words, in the person's language.",
				),
			},
			required: ['name'],
		},
	},
];

interface FunctionCall {
	id: string;
	name: string;
	args?: Record<string, unknown>;
}

export interface ServerMessage {
	setupComplete?: object;
	serverContent?: {
		modelTurn?: {
			parts?: { inlineData?: { mimeType?: string; data?: string } }[];
		};
		interrupted?: boolean;
		turnComplete?: boolean;
		outputTranscription?: { text?: string };
		inputTranscription?: { text?: string };
		/** What the person seems to be saying now, before it is sure. */
		interimInputTranscription?: { text?: string };
	};
	toolCall?: { functionCalls?: FunctionCall[] };
	toolCallCancellation?: { ids?: string[] };
	/** The socket closes soon. */
	goAway?: { timeLeft?: string };
	sessionResumptionUpdate?: { newHandle?: string; resumable?: boolean };
}

export function parse(data: unknown): ServerMessage | undefined {
	try {
		// The Live API sends its JSON in binary frames.
		const json =
			typeof data === 'string'
				? data
				: new TextDecoder().decode(data as ArrayBuffer);
		return JSON.parse(json) as ServerMessage;
	} catch {
		return undefined;
	}
}

/** The rate in a type such as `audio/pcm;rate=24000`. */
function rateOf(mimeType: string | undefined) {
	const rate = Number(mimeType?.match(/rate=(\d+)/)?.[1]);
	return rate > 0 ? rate : VOICE_RATE;
}

/** Starts a session through the agent gateway. Resolves once the model
 * listens to the microphone; rejects if the session or the microphone
 * can't be had.
 *
 * One socket lasts about ten minutes. Before it ends the Live API says so,
 * and the talk moves to a new socket that resumes it where it was, with the
 * microphone and the speaker as they are: the editor never hears of it
 * unless the talk can't be resumed. */
export function startGeminiLive(
	session: VoiceSession,
	options: VoiceOptions,
	parts: LiveParts = thisPhone,
): Promise<Voice> {
	return new Promise((resolve, reject) => {
		let socket: LiveSocket;
		const speaker = parts.sound.speaker(options.onSpeaking);
		let microphone: Microphone | undefined;
		let started = false;
		let over = false;
		let listening = true;
		// What the model says in its turn so far, and whether that turn ended.
		let said = '';
		let turnEnded = true;
		// What the person surely said in their turn so far, and whether the
		// model answered it.
		let heard = '';
		let answered = true;
		// Calls the model gave up on: their answers are not sent.
		const cancelled = new Set<string>();
		// Calls being answered: the Live API gives no handle to resume by
		// while one is.
		const answering = new Set<string>();
		/** What resumes the talk on a new socket, as of the last moment it
		 * could be. */
		let handle: string | undefined;
		/** The Live API said this socket ends soon. */
		let ending = false;
		/** A new socket was opened to resume on, and is not set up yet. */
		let resuming = false;

		const send = (message: object) => {
			if (!over && !resuming) socket.send(JSON.stringify(message));
		};

		const end = () => {
			over = true;
			microphone?.stop();
			speaker.close();
		};

		const voice: Voice = {
			setListening(wanted) {
				speaker.wake();
				if (listening && !wanted)
					send({ realtimeInput: { audioStreamEnd: true } });
				listening = wanted;
			},
			levels() {
				return {
					person: listening ? (microphone?.level() ?? 0) : 0,
					model: speaker.level(),
				};
			},
			close() {
				if (over) return;
				end();
				socket.close();
			},
		};

		async function answer(call: FunctionCall) {
			let response: { result: string } | { error: string };
			answering.add(call.id);
			try {
				const asked = (name: string) => String(call.args?.[name] ?? '');
				if (call.name === 'request_change') {
					response = {
						result: await options.calls.requestChange(asked('request')),
					};
				} else if (call.name === 'ask_question') {
					response = {
						result: await options.calls.askQuestion(asked('question')),
					};
				} else if (call.name === 'name_tool') {
					response = { result: await options.calls.nameTool(asked('name')) };
				} else {
					response = { error: `There is no function ${call.name}` };
				}
			} catch (error) {
				response = {
					error: error instanceof Error ? error.message : String(error),
				};
			} finally {
				answering.delete(call.id);
			}
			if (!cancelled.delete(call.id)) {
				send({
					toolResponse: {
						functionResponses: [{ id: call.id, name: call.name, response }],
					},
				});
			}
			if (ending && answering.size === 0) resume();
		}

		async function listen() {
			try {
				const opened = await parts.sound.openMicrophone(chunk => {
					if (!listening) return;
					send({
						realtimeInput: {
							audio: {
								data: toBase64(chunk),
								mimeType: `audio/pcm;rate=${MICROPHONE_RATE}`,
							},
						},
					});
				});
				if (over) return opened.stop();
				microphone = opened;
				started = true;
				if (options.opening) send({ realtimeInput: { text: options.opening } });
				resolve(voice);
			} catch (error) {
				voice.close();
				reject(error);
			}
		}

		/** Moves the talk to a new socket, where it goes on from `handle`.
		 * What was being answered on the old one is not heard on the new. */
		function resume() {
			const old = socket;
			old.onclose = null;
			old.onmessage = null;
			old.close();
			answering.forEach(id => cancelled.add(id));
			ending = false;
			resuming = true;
			connect();
		}

		function onMessage(message: ServerMessage) {
			if (message.setupComplete) {
				if (resuming) resuming = false;
				else listen();
			}
			const resumable = message.sessionResumptionUpdate;
			if (resumable?.resumable && resumable.newHandle) {
				handle = resumable.newHandle;
			}
			if (message.goAway && !ending) {
				ending = true;
				if (answering.size === 0) resume();
			}
			const content = message.serverContent;
			if (content?.interrupted) speaker.hush();
			for (const part of content?.modelTurn?.parts ?? []) {
				const sound = part.inlineData;
				if (sound?.data) {
					speaker.play(
						fromPcm16(fromBase64(sound.data)),
						rateOf(sound.mimeType),
					);
				}
			}
			const heardPiece = content?.inputTranscription?.text;
			const guess = content?.interimInputTranscription?.text;
			if (heardPiece || guess) {
				const newTurn = answered;
				if (newTurn) heard = '';
				answered = false;
				// A sure piece takes the place of what was guessed of it.
				if (heardPiece) heard += heardPiece;
				const guessed = heardPiece ? '' : (guess ?? '');
				options.onHeard(heard + guessed, newTurn);
			}
			const piece = content?.outputTranscription?.text;
			if (piece) {
				const newTurn = turnEnded;
				said = newTurn ? piece : said + piece;
				turnEnded = false;
				answered = true;
				options.onSaid(said, newTurn);
			}
			if (content?.turnComplete) {
				turnEnded = true;
				answered = true;
			}
			for (const call of message.toolCall?.functionCalls ?? []) answer(call);
			const givenUp = message.toolCallCancellation?.ids ?? [];
			givenUp.forEach(id => cancelled.add(id));
			if (givenUp.length > 0) options.calls.stop();
		}

		function connect() {
			const opened = openThroughGateway(parts, session, () => ({
				generationConfig: { responseModalities: ['AUDIO'] },
				systemInstruction: { parts: [{ text: options.instructions }] },
				tools: [{ functionDeclarations: FUNCTIONS }],
				outputAudioTranscription: {},
				realtimeInputConfig: parts.sound.cancelsEcho
					? {}
					: { activityHandling: 'NO_INTERRUPTION' },
				inputAudioTranscription: { languageCodes: [options.language] },
				// Past fifteen minutes of sound a talk is cut short, unless
				// its oldest turns are let go.
				contextWindowCompression: { slidingWindow: {} },
				sessionResumption: resuming && handle ? { handle } : {},
			}));
			socket = opened;

			opened.onmessage = ({ data }) => {
				const message = parse(data);
				if (message && !over) onMessage(message);
			};

			opened.onclose = event => {
				if (over) return;
				const why = whyClosed(event);
				// A talk that was going is resumed, once: a new socket that
				// closes before it is set up has failed.
				const resumable =
					started && handle && !resuming && !WHY_REFUSED[event.code ?? 0];
				if (resumable) return resume();
				end();
				if (started) options.onClosed(why);
				else reject(new Error(why));
			};
		}

		connect();
	});
}
