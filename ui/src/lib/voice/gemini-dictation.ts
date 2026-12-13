// Dictation through Gemini's Live API: a talk of its own through the agent
// gateway, paid for as any, in which only what the person says is wanted,
// as text. The model is never let take its turn while they talk, and what
// it says after is never played.
// https://ai.google.dev/api/live
import { MICROPHONE_RATE, type Microphone } from './audio';
import {
	type LiveParts,
	type LiveSocket,
	openThroughGateway,
	parse,
	thisPhone,
	whyClosed,
} from './gemini-live';
import { toBase64 } from './pcm';
import type { Dictation, DictationOptions, VoiceSession } from './voice';

/** How long the last of the person's words may take to come as text once
 * they stopped: each piece that comes waits this long again. */
export const LAST_WORDS_MS = 1200;

const INSTRUCTIONS =
	'The person is dictating a message to write down. Only their words are wanted, as text. Never answer them and never speak: say nothing at all.';

/** Starts listening for dictation. Resolves once the microphone is heard;
 * rejects if the talk or the microphone can't be had, with `signed-out` or
 * `unpaid` when the gateway refuses it. */
export function startGeminiDictation(
	session: VoiceSession,
	options: DictationOptions,
	parts: LiveParts = thisPhone,
): Promise<Dictation> {
	return new Promise((resolve, reject) => {
		let microphone: Microphone | undefined;
		let started = false;
		let over = false;
		// Once the person is done: hands over what was heard.
		let handOver: (() => void) | undefined;
		let lastWords: ReturnType<typeof setTimeout> | undefined;
		let heard = '';
		let guessed = '';

		const written = () => (heard + guessed).trim();
		const socket: LiveSocket = openThroughGateway(parts, session, () => ({
			generationConfig: { responseModalities: ['AUDIO'] },
			systemInstruction: { parts: [{ text: INSTRUCTIONS }] },
			inputAudioTranscription: { languageCodes: [options.language] },
			// The person's turn lasts until they say they are done, however
			// long they pause: the model never answers in the middle.
			realtimeInputConfig: { automaticActivityDetection: { disabled: true } },
		}));
		const send = (message: object) => {
			if (!over) socket.send(JSON.stringify(message));
		};

		function end() {
			over = true;
			clearTimeout(lastWords);
			microphone?.stop();
			socket.close();
			handOver?.();
		}

		function waitForLastWords() {
			clearTimeout(lastWords);
			lastWords = setTimeout(end, LAST_WORDS_MS);
		}

		const dictation: Dictation = {
			level: () => (handOver || over ? 0 : (microphone?.level() ?? 0)),
			finish() {
				return new Promise(done => {
					if (over) return done(written());
					if (!handOver) {
						microphone?.stop();
						send({ realtimeInput: { activityEnd: {} } });
						waitForLastWords();
					}
					const before = handOver;
					handOver = () => {
						before?.();
						done(written());
					};
				});
			},
			cancel() {
				if (!over) end();
			},
		};

		async function listen() {
			try {
				const opened = await parts.sound.openMicrophone(chunk => {
					if (handOver) return;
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
				send({ realtimeInput: { activityStart: {} } });
				resolve(dictation);
			} catch (error) {
				end();
				reject(error);
			}
		}

		socket.onmessage = ({ data }) => {
			const message = parse(data);
			if (!message || over) return;
			if (message.setupComplete) listen();
			const content = message.serverContent;
			const heardPiece = content?.inputTranscription?.text;
			const guess = content?.interimInputTranscription?.text;
			if (!heardPiece && !guess) return;
			// A sure piece takes the place of what was guessed of it.
			if (heardPiece) heard += heardPiece;
			guessed = heardPiece ? '' : (guess ?? '');
			options.onHeard(written());
			if (handOver) waitForLastWords();
		};

		socket.onclose = event => {
			if (over) return;
			const why = whyClosed(event);
			const finishing = handOver !== undefined;
			end();
			if (!started) reject(new Error(why));
			else if (!finishing) options.onClosed(why);
		};
	});
}
