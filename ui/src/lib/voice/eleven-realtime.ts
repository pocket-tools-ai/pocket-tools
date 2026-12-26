// ElevenLabs' Eleven Realtime as the tool editor's voice: one WebSocket
// through the agent gateway, the microphone going up as 16 kHz PCM, the
// model's voice coming down as 24 kHz PCM, and the editor's calls declared
// as functions. It speaks the protocol of OpenAI's Realtime API.
// https://elevenlabs.io/docs/eleven-agents/guides/openai-realtime-compatibility
import { messageOf } from '../errors';
import { GatewayRefused, type GatewaySession } from '../gateway';
import { MICROPHONE_RATE, type Microphone } from './audio';
import { fromBase64, fromPcm16, toBase64 } from './pcm';
import { type LiveSound, soundFor } from './sound';
import type { Voice, VoiceOptions } from './voice';

/** The rate the model always talks at. */
const VOICE_RATE = 24000;
/** A talk the agent gateway refused closes with this more than the HTTP
 * status it refuses a call with. */
const REFUSAL_CLOSE_CODES_START = 4000;

/** As much of a WebSocket as this needs, so a test can stand in for it. */
export interface LiveSocket {
	onopen: ((event: unknown) => void) | null;
	onmessage: ((event: { data: unknown }) => void) | null;
	onclose: ((event: { code?: number; reason?: string }) => void) | null;
	send(data: string): void;
	close(): void;
}

export interface LiveParts {
	socket(url: string): LiveSocket;
	sound: LiveSound;
}

const thisDevice: LiveParts = {
	socket: url => new WebSocket(url) as unknown as LiveSocket,
	sound: soundFor(globalThis.navigator?.userAgent ?? ''),
};

function whyClosed({ code = 0, reason }: { code?: number; reason?: string }) {
	const why = reason || `the voice session closed (${code || '?'})`;
	return code >= REFUSAL_CLOSE_CODES_START
		? new GatewayRefused(code - REFUSAL_CLOSE_CODES_START, why)
		: new Error(why);
}

function functionOfOneText(
	name: string,
	description: string,
	argument: string,
	argumentDescription: string,
) {
	return {
		type: 'function',
		name,
		description,
		parameters: {
			type: 'object',
			properties: {
				[argument]: { type: 'string', description: argumentDescription },
			},
			required: [argument],
		},
	};
}

const FUNCTIONS = [
	functionOfOneText(
		'request_change',
		'Changes the tool the person is looking at. It always edits the tool, takes from a few seconds to a minute, and answers with a sentence on what changed.',
		'request',
		'Everything the person asked to be different, complete, in their own words and language.',
	),
	functionOfOneText(
		'ask_question',
		'Answers a question about the tool as it is now: what it has, how it works, where something is. It never changes the tool.',
		'question',
		"The person's question, in their own words and language.",
	),
	functionOfOneText(
		'name_tool',
		'Gives the tool another name, at once, and answers with the name it now has. It changes nothing else.',
		'name',
		"The tool's new name: one to three words, in the person's language.",
	),
];

/** What the talk is like. Which model talks, with which voice and for how
 * long at most, is the gateway's to say. */
function sessionUpdate({ instructions, language }: VoiceOptions) {
	return {
		type: 'session.update',
		session: {
			type: 'realtime',
			instructions,
			output_modalities: ['audio'],
			audio: {
				input: {
					format: { type: 'audio/pcm', rate: MICROPHONE_RATE },
					turn_detection: {
						type: 'semantic_vad',
						create_response: true,
						interrupt_response: true,
					},
					// The language alone, `ca` of `ca-ES`. The model also answers in
					// it: without one, in English.
					transcription: { language: language.split('-')[0] },
				},
				output: { format: { type: 'audio/pcm' } },
			},
			tools: FUNCTIONS,
			tool_choice: 'auto',
		},
	};
}

/** The events of the model's this listens to. */
export type ModelEvent =
	| { type: 'session.updated' }
	| { type: 'error'; error?: { message?: string } }
	| { type: 'input_audio_buffer.speech_started' }
	| {
			type: 'conversation.item.input_audio_transcription.completed';
			transcript?: string;
	  }
	| { type: 'response.created'; response?: { id?: string } }
	| {
			type: 'response.output_audio.delta';
			response_id?: string;
			delta: string;
	  }
	| {
			type: 'response.output_audio_transcript.delta';
			response_id?: string;
			delta: string;
	  }
	| ({ type: 'response.function_call_arguments.done' } & FunctionCall)
	| { type: 'response.done' };

interface FunctionCall {
	call_id: string;
	name: string;
	/** As JSON. */
	arguments?: string;
}

function parseEvent(data: unknown): ModelEvent | undefined {
	try {
		return JSON.parse(data as string) as ModelEvent;
	} catch {
		return undefined;
	}
}

/** What the model says, without the tags it directs its voice with, such as
 * `[cheerful]`, nor one it has only begun to write. */
export function withoutVoiceTags(transcript: string): string {
	return transcript
		.replace(/\s*\[\p{Ll}[\p{L} '’-]*(\]|$)/gu, '')
		.replace(/\s*\[$/, '')
		.trimStart();
}

/** Starts a talk through the agent gateway. Resolves once the model listens
 * to the microphone; rejects if the talk or the microphone can't be had. */
export function startElevenRealtime(
	{ url, session }: GatewaySession,
	options: VoiceOptions,
	parts: LiveParts = thisDevice,
): Promise<Voice> {
	return new Promise((resolve, reject) => {
		const socket = parts.socket(`${url.replace(/^http/, 'ws')}/voice/live`);
		let microphone: Microphone | undefined;
		let started = false;
		let over = false;
		let listening = true;
		let speaking = false;
		/** The response under way, and what it said so far. */
		let responding = false;
		let responseId: string | undefined;
		let said = '';
		/** The response the person talked over: what still comes of it is
		 * neither played nor shown. */
		let hushedResponseId: string | undefined;
		// Calls not answered yet. The model gives up on them if it begins to
		// answer something else, so meanwhile it hears nothing.
		const unansweredCalls = new Set<string>();
		/** Calls were answered, and the model was not asked to go on yet. */
		let answersToSay = false;

		const speaker = parts.sound.speaker(now => {
			speaking = now;
			options.onSpeaking(now);
		});

		const send = (event: object) => {
			if (!over) socket.send(JSON.stringify(event));
		};

		const isHeard = () =>
			listening &&
			unansweredCalls.size === 0 &&
			(parts.sound.cancelsEcho || !speaking);

		const end = () => {
			over = true;
			microphone?.stop();
			speaker.close();
		};

		const voice: Voice = {
			setListening(wanted) {
				speaker.wake();
				listening = wanted;
			},
			levels() {
				return {
					person: isHeard() ? (microphone?.level() ?? 0) : 0,
					model: speaker.level(),
				};
			},
			close() {
				if (over) return;
				end();
				socket.close();
			},
		};

		/** The model takes one response at a time: what the calls answered is
		 * said once the response that made them is over. */
		function sayAnswersOnceFree() {
			if (!answersToSay || responding || unansweredCalls.size > 0) return;
			answersToSay = false;
			send({ type: 'response.create' });
		}

		function run({ name, arguments: json }: FunctionCall): Promise<string> {
			const given = JSON.parse(json || '{}') as Record<string, unknown>;
			const text = (argument: string) => String(given[argument] ?? '');
			switch (name) {
				case 'request_change':
					return options.calls.requestChange(text('request'));
				case 'ask_question':
					return options.calls.askQuestion(text('question'));
				case 'name_tool':
					return options.calls.nameTool(text('name'));
				default:
					throw new Error(`There is no function ${name}`);
			}
		}

		async function answer(call: FunctionCall) {
			unansweredCalls.add(call.call_id);
			// What the person was half saying would be answered before the call.
			send({ type: 'input_audio_buffer.clear' });
			let output: { result: string } | { error: string };
			try {
				output = { result: await run(call) };
			} catch (error) {
				output = { error: messageOf(error) };
			}
			send({
				type: 'conversation.item.create',
				item: {
					type: 'function_call_output',
					call_id: call.call_id,
					output: JSON.stringify(output),
				},
			});
			unansweredCalls.delete(call.call_id);
			answersToSay = true;
			sayAnswersOnceFree();
		}

		async function listen() {
			try {
				const opened = await parts.sound.openMicrophone(chunk => {
					// Not heard, the person is silent rather than gone: the model
					// tells the end of a turn by the silence after it, and hangs up
					// on whoever sends nothing for a minute.
					const heard = isHeard() ? chunk : new Uint8Array(chunk.length);
					send({ type: 'input_audio_buffer.append', audio: toBase64(heard) });
				});
				if (over) return opened.stop();
				microphone = opened;
				started = true;
				if (options.opening) {
					send({
						type: 'conversation.item.create',
						item: {
							type: 'message',
							role: 'user',
							content: [{ type: 'input_text', text: options.opening }],
						},
					});
					send({ type: 'response.create' });
				}
				resolve(voice);
			} catch (error) {
				voice.close();
				reject(error);
			}
		}

		function onEvent(event: ModelEvent) {
			switch (event.type) {
				case 'session.updated':
					if (!started) listen();
					break;
				case 'error': {
					const why = event.error?.message ?? 'the voice model failed';
					if (started) {
						console.warn('The voice model did not take something:', why);
						break;
					}
					voice.close();
					reject(new Error(why));
					break;
				}
				case 'input_audio_buffer.speech_started':
					hushedResponseId = responseId;
					speaker.hush();
					break;
				case 'conversation.item.input_audio_transcription.completed':
					if (event.transcript?.trim()) {
						options.onHeard(event.transcript.trim(), true);
					}
					break;
				case 'response.created':
					responding = true;
					responseId = event.response?.id;
					said = '';
					break;
				case 'response.output_audio.delta':
					if (isHushed(event)) break;
					speaker.play(fromPcm16(fromBase64(event.delta)), VOICE_RATE);
					break;
				case 'response.output_audio_transcript.delta': {
					if (isHushed(event)) break;
					const before = withoutVoiceTags(said);
					said += event.delta;
					const now = withoutVoiceTags(said);
					if (now !== before) options.onSaid(now, before === '');
					break;
				}
				case 'response.function_call_arguments.done':
					answer(event);
					break;
				case 'response.done':
					responding = false;
					sayAnswersOnceFree();
					break;
			}
		}

		const isHushed = (event: { response_id?: string }) =>
			event.response_id !== undefined && event.response_id === hushedResponseId;

		socket.onopen = () => {
			// The gateway hears whose talk it is first.
			send({ session });
			send(sessionUpdate(options));
		};
		socket.onmessage = ({ data }) => {
			const event = parseEvent(data);
			if (event && !over) onEvent(event);
		};
		socket.onclose = event => {
			if (over) return;
			end();
			const ended = whyClosed(event);
			if (started) options.onClosed(ended);
			else reject(ended);
		};
	});
}
