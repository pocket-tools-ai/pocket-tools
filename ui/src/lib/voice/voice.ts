import { startRealtimeVoice } from './realtime-voice';

export type { Line } from './agent';

/** They resolve with what to tell the person, and reject with why it could not
 * be done. */
export interface VoiceCalls {
	requestChange(request: string): Promise<string>;
	askQuestion(question: string): Promise<string>;
	nameTool(name: string): Promise<string>;
	stopRequest(): void;
}

export interface VoiceOptions {
	/** What the editor tells the agent as the talk begins: `talkOpening`. */
	opening: string;
	hidesAnswerToOpening?: boolean;
	/** One an earlier talk began: this one tells the person how it ends. */
	requestUnderWay?: Promise<string>;
	/** What the editor had to tell an earlier talk that dropped first. */
	untoldByEarlierTalk?: string[];
	calls: VoiceCalls;
	/** Each of the model's turns, once said. */
	onSaid(text: string, newTurn: boolean): void;
	onHeard(text: string): void;
	onSpeaking(speaking: boolean): void;
	/** Not called after `close`. */
	onClosed(ended: Error, untold: string[]): void;
}

export interface Voice {
	/** It starts listening. */
	setListening(listening: boolean): void;
	/** From 0 to 1. The person's is 0 while muted. */
	levels(): { person: number; model: number };
	close(): void;
}

type StartVoice = (options: VoiceOptions) => Promise<Voice>;

let start: StartVoice = options => startRealtimeVoice(options);

/** For the end-to-end tests, which have no voice model to talk to. */
export function simulateVoice(simulated: StartVoice) {
	start = simulated;
}

/** Rejects with a `GatewayRefused` when the gateway won't give a talk. */
export function startVoice(options: VoiceOptions): Promise<Voice> {
	return start(options);
}
