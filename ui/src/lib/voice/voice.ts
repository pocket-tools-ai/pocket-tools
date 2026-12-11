// The voice of the tool editor, whoever provides it. The editor knows only
// this: a voice listens and talks, and may ask for the two things below.
// Each provider is a file next to this one.
import { startGeminiLive } from './gemini-live';

/** What a voice model may ask of the tool editor. Both resolve with what to
 * tell the person, and reject with why it could not be done. */
export interface VoiceCalls {
	/** Always an edit of the tool. */
	requestChange(request: string): Promise<string>;
	/** Never an edit: an answer about the tool as it is. */
	askQuestion(question: string): Promise<string>;
	/** The model gave up on what it asked for: the person talked over it. */
	stop(): void;
}

export interface VoiceOptions {
	/** Who the voice is and how it behaves. */
	instructions: string;
	/** Said to the model as the session starts, for it to speak first. */
	opening: string;
	calls: VoiceCalls;
	/** What the model is saying, as text: all of its turn so far. */
	onSaid(text: string): void;
	onSpeaking(speaking: boolean): void;
	/** The session ended without `close` being called. `signed-out` if
	 * nobody is signed in any more; `unpaid` if no plan pays for it, or the
	 * plan's credits ran out. */
	onClosed(why: string): void;
}

export interface Voice {
	/** Whether the microphone is listened to. It starts listened to. */
	setListening(listening: boolean): void;
	close(): void;
}

/** What it takes to talk to a voice model: whose protocol it speaks, the
 * agent gateway's socket the talk goes through, and the session of whoever
 * is signed in. */
export interface VoiceSession {
	provider: string;
	url: string;
	session: string | null;
}

const providers: Record<
	string,
	(session: VoiceSession, options: VoiceOptions) => Promise<Voice>
> = {
	'gemini-live': startGeminiLive,
};

/** Starts talking: resolves once the model listens. Rejects with
 * `signed-out` or `unpaid` as `onClosed` hears them. */
export function startVoice(
	session: VoiceSession,
	options: VoiceOptions,
): Promise<Voice> {
	const start = providers[session.provider];
	if (!start) {
		return Promise.reject(
			new Error(`This app cannot talk to ${session.provider}`),
		);
	}
	return start(session, options);
}

/** What the voice model is told. `fresh` for a tool that is still blank. */
export function voiceInstructions(toolName: string, fresh: boolean): string {
	return `You are the voice of the tool editor in Eines de Butxaca, an app where people make small tools for their phone by talking. The person is looking at their tool "${toolName}" and tells you how they want it.

- Speak the person's language. Begin in Catalan, and switch if they speak another. Be brief and warm: one or two short sentences at a time.
- You cannot see the tool or change it yourself. Two functions do:
  - request_change, whenever they want anything about the tool to be different. Pass everything they asked for, complete, in their own words and language. Say a few words before you call it, such as "D'acord, ho canvio.": it takes a while, and they cannot talk to you until it is done.
  - ask_question, whenever they ask what the tool has or how it works now.
- When a function answers, tell them what it said in one short sentence. If it was stopped, just say so. If it failed, say it could not be done and offer to try again.
- Never describe what the tool has or does from your own imagination: ask with ask_question.
- If what they want is unclear, ask one short question before you call anything.
- They are trying the tool on a copy of their data: nothing they write while editing is kept.
- Talk only about making this tool.${fresh ? '\n- The tool is new and still empty.' : ''}`;
}

/** What the model hears first, so that it speaks first. */
export function voiceOpening(fresh: boolean): string {
	return fresh
		? '(The person has just opened the tool editor on a new, empty tool. Greet them in one short sentence and ask what they want the tool to do.)'
		: '(The person has just opened the tool editor. Greet them in one short sentence and ask what they would like to change.)';
}
