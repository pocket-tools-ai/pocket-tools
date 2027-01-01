import type { EditorNews } from './agent';
import { startRealtimeVoice } from './realtime-voice';

export type { Line } from './agent';

/** They resolve with what to tell the person, and reject with why it could not
 * be done. */
export interface VoiceCalls {
	requestChange(
		request: string,
		onAnnounced: (whatItWillDo: string) => void,
	): Promise<string>;
	askQuestion(question: string): Promise<string>;
	nameTool(name: string): Promise<string>;
	stopRequest(): void;
	pauseTalk(): void;
}

export interface VoiceOptions {
	/** What the editor tells the agent as the talk begins: `talkOpening`. */
	opening: string;
	/** Otherwise the agent knows the opening, and says nothing to it. */
	answersOpening: boolean;
	hidesAnswerToOpening?: boolean;
	/** Not even how a request ended is said before the person has talked. */
	silentUntilPersonTalks?: boolean;
	/** One an earlier talk began: this one tells the person how it ends. */
	requestUnderWay?: Promise<string>;
	/** What the editor had to tell an earlier talk that dropped first. */
	untoldByEarlierTalk?: EditorNews[];
	calls: VoiceCalls;
	/** Each of the model's turns, once said. */
	onSaid(text: string, newTurn: boolean): void;
	onHeard(text: string): void;
	onSpeaking(speaking: boolean): void;
	/** Not called after `close`. */
	onClosed(ended: Error, untold: EditorNews[]): void;
}

export interface Voice {
	/** Paused, it is silent at once and hears nothing, and what it was saying is
	 * not taken up again. Unpaused, it says nothing of what the editor tells it
	 * until the person has talked. It starts unpaused. */
	setPaused(paused: boolean): void;
	/** From 0 to 1. Both are 0 while paused. */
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
