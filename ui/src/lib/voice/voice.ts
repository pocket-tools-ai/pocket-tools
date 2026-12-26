// The voice of the tool editor. The editor knows only this: a voice listens
// and talks, and may ask for the things below. ElevenLabs' Eleven Realtime,
// in the files next to this one, does it.
import type { GatewaySession } from '../gateway';
import { startElevenRealtime } from './eleven-realtime';

/** What a voice model may ask of the tool editor. They resolve with what to
 * tell the person, and reject with why it could not be done. The talk goes
 * on while a change or a question runs. */
export interface VoiceCalls {
	/** Always an edit of the tool. */
	requestChange(request: string): Promise<string>;
	/** Never an edit: an answer about the tool as it is. */
	askQuestion(question: string): Promise<string>;
	/** Gives the tool another name, at once, without the coding model. */
	nameTool(name: string): Promise<string>;
	/** Stops the change or the question that runs, if one does. */
	stopRequest(): void;
}

export interface VoiceOptions {
	/** Who the voice is and how it behaves. */
	instructions: string;
	/** Said to the model as the session starts, for it to speak first. */
	opening: string;
	/** One an earlier talk began and did not see the end of: this one tells
	 * the person how it ends. */
	requestUnderWay?: Promise<string>;
	/** The language the person is likeliest to speak, such as `ca-ES`. */
	language: string;
	calls: VoiceCalls;
	/** What the model is saying, as text: all of its turn so far, and
	 * whether this is the first of a turn; and whether it is telling how a
	 * change or a question ended. */
	onSaid(text: string, newTurn: boolean, aboutRequest: boolean): void;
	/** What the person said in a turn, once it ends. */
	onHeard(text: string): void;
	onSpeaking(speaking: boolean): void;
	/** The session ended without `close` being called: a `GatewayRefused`
	 * if the gateway ended it. */
	onClosed(ended: Error): void;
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
	session: GatewaySession,
	options: VoiceOptions,
) => Promise<Voice>;

let start: StartVoice = startElevenRealtime;

/** For the end-to-end tests, which have no voice model to talk to. */
export function simulateVoice(simulated: StartVoice) {
	start = simulated;
}

/** Starts talking: resolves once the model listens. Rejects as `onClosed`
 * hears a talk end. */
export function startVoice(
	session: GatewaySession,
	options: VoiceOptions,
): Promise<Voice> {
	return start(session, options);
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
- The tool is new and still empty, and "${toolName}" only holds the place of a name. As soon as they say what tool they want, think of a working name for it, one to three words in their language, and call name_tool with it, without asking. Then tell them in one short sentence, such as "De moment li dic «Llista de la compra».".
- Then call request_change with everything they said, complete, in their own words. Only if you truly cannot tell what tool they mean, ask one short question first; never ask about what a sensible default settles.
- Before it builds a new tool, the editor answers with a plan of it. Tell them the plan in a few short sentences, all of it, and ask whether to make it so. Pass what they answer to request_change, complete: their yes, or what they want different, and the editor answers with the plan changed until they say yes. Only then does it build the tool.`;
	return `You are the voice of the tool editor in Eines de Butxaca, an app where people make small tools ("eines") for their phone by talking. The person is looking at their tool "${toolName}" and tells you how they want it.

- Speak the person's language. Begin in Catalan, and switch if they speak another. Be brief and warm: one or two short sentences at a time.
- You cannot see the tool or change it yourself. These functions do:
  - request_change, whenever they want anything about the tool to be different. Pass everything they asked for, complete, in their own words and language. Say a few words before you call it, such as "D'acord, ho canvio.": it takes a while.
  - ask_question, whenever they ask what the tool has or how it works now. Say a few words before you call it too, such as "Ara t'ho miro.".
  - stop_request, whenever they want the change or the question under way stopped. Nothing of a stopped change stays.
  - name_tool, whenever they want the tool called something else, as in "call it X". It is instant. Pass the name they said; keep names short.
- request_change and ask_question only begin: a message in parentheses tells you later how each ended. Do not wait for it or guess it. Meanwhile go on talking with them, about anything they bring up on the tool.
- Only one of them runs at a time. If they ask for something else to be different or known meanwhile, say you will do it next, and call for all of it together once you are told that the one under way ended.
- When you are told how one ended, tell them in one short sentence. If it was stopped, just say so. If it failed, say it could not be done and offer to try again.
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
