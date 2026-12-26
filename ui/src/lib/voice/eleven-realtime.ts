// It speaks the protocol of OpenAI's Realtime API:
// https://elevenlabs.io/docs/eleven-agents/guides/openai-realtime-compatibility
import { messageOf } from '../errors';
import { GatewayRefused, type GatewaySession } from '../gateway';
import { MICROPHONE_RATE, type Microphone } from './audio';
import { fromBase64, fromPcm16, toBase64 } from './pcm';
import { type LiveSound, soundFor } from './sound';
import type { Voice, VoiceOptions } from './voice';

const VOICE_RATE = 24000;
/** The gateway closes a refused talk with this more than the HTTP status. */
const REFUSAL_CLOSE_CODES_START = 4000;
/** What it took for speech and was not, such as a cough, it never answers. */
const ANSWER_TO_SPEECH_TIMEOUT_MS = 2000;
/** ElevenLabs now and then lets a request to speak go without a word. */
const BEGINNING_TO_SPEAK_TIMEOUT_MS = 5000;
const MOST_TIMES_ASKED_IN_VAIN = 3;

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
		'Changes the tool the person is looking at. It always edits the tool. It only begins the change, which takes from a few seconds to some minutes: a message says later what changed.',
		'request',
		'Everything the person asked to be different, complete, in their own words and language.',
	),
	functionOfOneText(
		'ask_question',
		'Answers a question about the tool as it is now: what it has, how it works, where something is. It never changes the tool. It only begins to look: a message brings the answer later.',
		'question',
		"The person's question, in their own words and language.",
	),
	functionOfOneText(
		'name_tool',
		'Gives the tool another name, at once, and answers with the name it now has. It changes nothing else.',
		'name',
		"The tool's new name: one to three words, in the person's language.",
	),
	{
		type: 'function',
		name: 'stop_request',
		description:
			'Stops the change or the question under way. Nothing of a stopped change stays.',
		parameters: { type: 'object', properties: {} },
	},
];

/** The gateway chooses the model, its voice and how long it may talk. */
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
					// The language alone, `ca` of `ca-ES`. Without it the model answers in
					// English.
					transcription: { language: language.split('-')[0] },
				},
				output: { format: { type: 'audio/pcm' } },
			},
			tools: FUNCTIONS,
			tool_choice: 'auto',
		},
	};
}

export type ModelEvent =
	| { type: 'session.updated' }
	| { type: 'error'; error?: { message?: string } }
	| { type: 'input_audio_buffer.speech_started' }
	| { type: 'input_audio_buffer.speech_stopped' }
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

/** The model directs its voice with tags such as `[cheerful]`. The last one may
 * be half written. */
export function withoutVoiceTags(transcript: string): string {
	return transcript
		.replace(/\s*\[\p{Ll}[\p{L} '’-]*(\]|$)/gu, '')
		.replace(/\s*\[$/, '')
		.trimStart();
}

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
		let responding = false;
		let responseId: string | undefined;
		let said = '';
		let shown = '';
		let isTranscriptDue = false;
		/** What the person said comes as text after the answer to it began to
		 * show, mostly: it goes above that answer. */
		let isAnswerShownBeforeHeard = false;
		/** The response under way began a change or a question. */
		let hasBegunRequest = false;
		/** The response under way called a function. */
		let hasCalled = false;
		/** ElevenLabs answers a function's result with a response of its own,
		 * unasked: after one that already said what it did, that one only says
		 * it again, and is cancelled. */
		let isFollowUpUnwanted = false;
		let requestsUnderWay = 0;
		let hushedResponseId: string | undefined;
		/** They are talking, or about to be answered. */
		let personsTurn = false;
		let personsTurnTimeout: ReturnType<typeof setTimeout> | undefined;
		/** What it was told and did not speak of yet. */
		let unspoken: 'nothing' | 'answer' | 'ended request' = 'nothing';
		let askedToSpeakOf: 'answer' | 'ended request' | undefined;
		let askedToSpeakTimeout: ReturnType<typeof setTimeout> | undefined;
		let timesAskedInVain = 0;

		const speaker = parts.sound.speaker(now => {
			speaking = now;
			options.onSpeaking(now);
		});

		const send = (event: object) => {
			if (!over) socket.send(JSON.stringify(event));
		};

		const isHeard = () => listening && (parts.sound.cancelsEcho || !speaking);

		const end = () => {
			over = true;
			clearTimeout(personsTurnTimeout);
			clearTimeout(askedToSpeakTimeout);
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

		function speakOnceFree() {
			if (unspoken === 'nothing') return;
			if (responding || askedToSpeakOf || personsTurn) return;
			send({ type: 'response.create' });
			isFollowUpUnwanted = false;
			askedToSpeakOf = unspoken;
			unspoken = 'nothing';
			askedToSpeakTimeout = setTimeout(() => {
				takeBackAskingToSpeak();
				if (++timesAskedInVain < MOST_TIMES_ASKED_IN_VAIN) speakOnceFree();
			}, BEGINNING_TO_SPEAK_TIMEOUT_MS);
		}

		function takeBackAskingToSpeak() {
			clearTimeout(askedToSpeakTimeout);
			if (askedToSpeakOf && unspoken === 'nothing') unspoken = askedToSpeakOf;
			askedToSpeakOf = undefined;
		}

		// As it is said, also before what the person said comes as text.
		function showWhatItSaid() {
			const now = withoutVoiceTags(said);
			if (now === shown) return;
			if (shown === '' && isTranscriptDue) isAnswerShownBeforeHeard = true;
			options.onSaid(now, shown === '');
			shown = now;
		}

		function tellModel(text: string) {
			send({
				type: 'conversation.item.create',
				item: {
					type: 'message',
					role: 'user',
					content: [{ type: 'input_text', text }],
				},
			});
		}

		/** Answered at once: the model gives up on a call still open when the person
		 * says something else. */
		function beginRequest(what: string, request: Promise<string>): string {
			requestsUnderWay++;
			const ended = (how: string) => {
				requestsUnderWay--;
				// Plainly not the person: told as they are, it answered as if they
				// had proposed it.
				tellModel(
					`(Not the person: the editor tells you that ${what.toLowerCase()} ended: ${how})`,
				);
				unspoken = 'ended request';
				speakOnceFree();
			};
			request.then(ended, error => ended(`not done. ${messageOf(error)}`));
			return 'It has begun. A message will say how it ended.';
		}

		async function runFunction({ name, arguments: json }: FunctionCall) {
			const given = JSON.parse(json || '{}') as Record<string, unknown>;
			const text = (argument: string) => String(given[argument] ?? '');
			switch (name) {
				case 'request_change':
					return beginRequest(
						'The change you asked for',
						options.calls.requestChange(text('request')),
					);
				case 'ask_question':
					return beginRequest(
						'The question you asked',
						options.calls.askQuestion(text('question')),
					);
				case 'name_tool':
					return options.calls.nameTool(text('name'));
				case 'stop_request':
					options.calls.stopRequest();
					return 'Stopped, if anything was under way.';
				default:
					throw new Error(`There is no function ${name}`);
			}
		}

		const isRequest = ({ name }: FunctionCall) =>
			name === 'request_change' || name === 'ask_question';

		/** `hasSaidIt`: the response that called it said what it was doing. */
		async function answerCall(call: FunctionCall, hasSaidIt: boolean) {
			let output: { result: string } | { error: string };
			try {
				output = { result: await runFunction(call) };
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
			const isToldLater =
				isRequest(call) ||
				(call.name === 'stop_request' && requestsUnderWay > 0);
			if (isToldLater && 'result' in output) return;
			if (hasSaidIt && 'result' in output) return;
			if (unspoken === 'nothing') unspoken = 'answer';
			speakOnceFree();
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
					tellModel(options.opening);
					unspoken = 'answer';
					speakOnceFree();
				}
				if (options.requestUnderWay) {
					tellModel(
						'(What the person asked for before you began is still under way. A message will say how it ended.)',
					);
					beginRequest('What was under way', options.requestUnderWay);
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
					isTranscriptDue = true;
					isFollowUpUnwanted = false;
					isAnswerShownBeforeHeard = false;
					hushedResponseId = responseId;
					speaker.hush();
					clearTimeout(personsTurnTimeout);
					personsTurn = true;
					takeBackAskingToSpeak();
					break;
				case 'input_audio_buffer.speech_stopped':
					clearTimeout(personsTurnTimeout);
					personsTurnTimeout = setTimeout(() => {
						personsTurn = false;
						speakOnceFree();
					}, ANSWER_TO_SPEECH_TIMEOUT_MS);
					break;
				case 'conversation.item.input_audio_transcription.completed':
					if (event.transcript?.trim()) {
						options.onHeard(event.transcript.trim(), isAnswerShownBeforeHeard);
					}
					isTranscriptDue = false;
					isAnswerShownBeforeHeard = false;
					break;
				case 'response.created':
					if (isFollowUpUnwanted && !askedToSpeakOf && !personsTurn) {
						// Neither played nor shown, and stopped.
						hushedResponseId = event.response?.id;
						send({ type: 'response.cancel' });
						responding = true;
						hasCalled = false;
						hasBegunRequest = false;
						break;
					}
					// Answering the person, it speaks of what it was told too.
					if (!askedToSpeakOf) unspoken = 'nothing';
					clearTimeout(askedToSpeakTimeout);
					askedToSpeakOf = undefined;
					timesAskedInVain = 0;
					responding = true;
					hasBegunRequest = false;
					hasCalled = false;
					clearTimeout(personsTurnTimeout);
					personsTurn = false;
					responseId = event.response?.id;
					said = '';
					shown = '';
					break;
				case 'response.output_audio.delta':
					if (isHushed(event)) break;
					speaker.play(fromPcm16(fromBase64(event.delta)), VOICE_RATE);
					break;
				case 'response.output_audio_transcript.delta':
					if (isHushed(event)) break;
					said += event.delta;
					showWhatItSaid();
					break;
				case 'response.function_call_arguments.done':
					if (isRequest(event)) hasBegunRequest = true;
					hasCalled = true;
					answerCall(event, withoutVoiceTags(said) !== '');
					break;
				case 'response.done':
					responding = false;
					if (hasCalled && withoutVoiceTags(said)) isFollowUpUnwanted = true;
					// It should say so as it begins one, and did not.
					if (hasBegunRequest && !said && unspoken === 'nothing')
						unspoken = 'answer';
					speakOnceFree();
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
