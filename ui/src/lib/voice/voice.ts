// The voice of the tool editor. The editor knows only this: a voice listens
// and talks, and may ask for the things below; and dictation writes down
// what the person says. Gemini Live, in the files next to this one, does
// both.
import { startGeminiDictation } from './gemini-dictation';
import { startGeminiLive } from './gemini-live';

/** What a voice model may ask of the tool editor. Both resolve with what to
 * tell the person, and reject with why it could not be done. */
export interface VoiceCalls {
	/** Always an edit of the tool. */
	requestChange(request: string): Promise<string>;
	/** Never an edit: an answer about the tool as it is. */
	askQuestion(question: string): Promise<string>;
	/** Gives the tool another name, at once, without the coding model. */
	nameTool(name: string): Promise<string>;
	/** The model gave up on what it asked for: the person talked over it. */
	stop(): void;
}

export interface VoiceOptions {
	/** Who the voice is and how it behaves. */
	instructions: string;
	/** Said to the model as the session starts, for it to speak first. */
	opening: string;
	/** The language the person is likeliest to speak, such as `ca-ES`: a
	 * hint for hearing them. */
	language: string;
	calls: VoiceCalls;
	/** What the model is saying, as text: all of its turn so far, and
	 * whether this is the first of a turn. */
	onSaid(text: string, newTurn: boolean): void;
	/** What the person is saying, as text: all of their turn so far, and
	 * whether this is the first of a turn. */
	onHeard(text: string, newTurn: boolean): void;
	onSpeaking(speaking: boolean): void;
	/** The session ended without `close` being called. `signed-out` if
	 * nobody is signed in any more; `unpaid` if no plan pays for it, or the
	 * plan's credits ran out. */
	onClosed(why: string): void;
}

export interface Voice {
	/** Whether the microphone is listened to. It starts listened to. */
	setListening(listening: boolean): void;
	/** How loud the person and the model are now, from 0 to 1. The person
	 * counts only while the model is sent what they say. */
	levels(): { person: number; model: number };
	close(): void;
}

type StartVoice = (
	session: VoiceSession,
	options: VoiceOptions,
) => Promise<Voice>;

let start: StartVoice = startGeminiLive;

/** For the end-to-end tests, which have no voice model to talk to. */
export function standInVoice(standIn: StartVoice) {
	start = standIn;
}

/** What it takes to talk to the voice model: the agent gateway's socket the
 * talk goes through, and the session of whoever is signed in. */
export interface VoiceSession {
	url: string;
	session: string | null;
}

/** Starts talking: resolves once the model listens. Rejects with
 * `signed-out` or `unpaid` as `onClosed` hears them. */
export function startVoice(
	session: VoiceSession,
	options: VoiceOptions,
): Promise<Voice> {
	return start(session, options);
}

export interface DictationOptions {
	/** The language the person is likeliest to speak, such as `ca-ES`. */
	language: string;
	/** All they said so far, as text. */
	onHeard(text: string): void;
	/** It ended before they were done: `signed-out`, `unpaid`, or why. */
	onClosed(why: string): void;
}

export interface Dictation {
	/** How loud the person is now, from 0 to 1. */
	level(): number;
	/** Stops listening, and resolves with all they said once the last of it
	 * is written out. */
	finish(): Promise<string>;
	cancel(): void;
}

type StartDictation = (
	session: VoiceSession,
	options: DictationOptions,
) => Promise<Dictation>;

let dictate: StartDictation = startGeminiDictation;

/** For the end-to-end tests, which have no voice model to talk to. */
export function standInDictation(standIn: StartDictation) {
	dictate = standIn;
}

/** Starts writing down what the person says: resolves once they are
 * listened to. Rejects with `signed-out` or `unpaid` as a voice does. */
export function startDictation(
	session: VoiceSession,
	options: DictationOptions,
): Promise<Dictation> {
	return dictate(session, options);
}

/** One line of the editor's conversation, typed or spoken. */
export interface Line {
	from: 'person' | 'agent';
	text: string;
}

/** What the voice model is told. `fresh` for a tool that is still blank,
 * whose name only holds its place. `before` is what the person and the
 * editor said to each other before this talk began. */
export function voiceInstructions(
	toolName: string,
	fresh: boolean,
	before: Line[] = [],
): string {
	const said = before
		.slice(-12)
		.map(
			line => `${line.from === 'person' ? 'Person' : 'Editor'}: ${line.text}`,
		)
		.join('\n');
	const history = said
		? `\n\nWhat was said in the editor before you began, typed or spoken. Do not repeat it:\n${said}`
		: '';
	const blank = `
- The tool is new and still empty, and "${toolName}" only holds the place of a name. As soon as they say what tool they want, think of a working name for it, one to three words in their language, and call name_tool with it, without asking. Then tell them in one short sentence, such as "De moment li dic «Llista de la compra».", and call request_change with what they asked for.`;
	return `You are the voice of the tool editor in Eines de Butxaca, an app where people make small tools ("eines") for their phone by talking. The person is looking at their tool "${toolName}" and tells you how they want it.

- Speak the person's language. Begin in Catalan, and switch if they speak another. Be brief and warm: one or two short sentences at a time.
- You cannot see the tool or change it yourself. Three functions do:
  - request_change, whenever they want anything about the tool to be different. Pass everything they asked for, complete, in their own words and language. Say a few words before you call it, such as "D'acord, ho canvio.": it takes a while, and they cannot talk to you until it is done.
  - ask_question, whenever they ask what the tool has or how it works now.
  - name_tool, whenever they want the tool called something else, as in "call it X". It is instant. Pass the name they said; keep names short.
- When a function answers, tell them what it said in one short sentence. If it was stopped, just say so. If it failed, say it could not be done and offer to try again.
- Never describe what the tool has or does from your own imagination: ask with ask_question.
- If what they want is unclear, ask one short question before you call anything.
- They are trying the tool on a copy of their data: nothing they write while editing is kept.
- They can also type to the editor instead of talking: what was typed and answered is written in the same conversation they see under the tool.
- Talk only about making this tool.${fresh ? blank : ''}${history}`;
}

/** What the model hears first, so that it speaks first. */
export function voiceOpening(fresh: boolean): string {
	return fresh
		? '(The person has just opened the tool editor to make a new tool. Ask them, in one short sentence and nothing else, which tool to make today: in Catalan, "Quina eina fem avui?")'
		: '(The person has just started talking to you in the tool editor. Greet them in one short sentence and ask what they would like to change.)';
}
