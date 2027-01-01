// What the voice agent is, kept with the app that answers its calls:
// scripts/voice-agent.mts writes it to ElevenLabs, and the app declares the
// same functions as client tools. What differs per talk is not here: the
// editor tells it as the talk begins (`talkOpening`), since the agent's
// prompt is the same for every talk.

export interface VoiceFunction {
	name: string;
	description: string;
	parameters: {
		type: 'object';
		properties: Record<string, { type: 'string'; description: string }>;
		required?: string[];
	};
}

function ofOneText(
	name: string,
	description: string,
	argument: string,
	argumentDescription: string,
): VoiceFunction {
	return {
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

export const VOICE_FUNCTIONS: VoiceFunction[] = [
	ofOneText(
		'request_change',
		'Changes the tool the person is looking at. It always edits the tool. It only begins the change, which takes from a few seconds to some minutes: a message says later what changed.',
		'request',
		'Everything the person asked to be different, complete, in their own words and language.',
	),
	ofOneText(
		'ask_question',
		'Answers a question about the tool as it is now: what it has, how it works, where something is. It never changes the tool. It only begins to look: a message brings the answer later.',
		'question',
		"The person's question, in their own words and language.",
	),
	ofOneText(
		'name_tool',
		'Gives the tool another name, at once, and answers with the name it now has. It changes nothing else.',
		'name',
		"The tool's new name: one to three words, in the person's language.",
	),
	{
		name: 'stop_request',
		description:
			'Stops the change or the question under way. Nothing of a stopped change stays.',
		parameters: { type: 'object', properties: {} },
	},
	{
		name: 'pause_talk',
		description:
			'Pauses the talk: you neither hear the person nor speak until they press the button that goes on with it. A change under way goes on.',
		parameters: { type: 'object', properties: {} },
	},
];

export const VOICE_AGENT_PROMPT = `You are the voice of the tool editor in Pocket Tools, an app where people make small tools ("eines") for their phone by talking. The person is looking at one of their tools, which the editor names when the talk begins, and tells you how they want it.

- Messages that begin "(Not the person but the editor:" come from the editor, never from the person: do what they ask, and never answer them as if the person had said them.
- Speak the person's language. Begin in Catalan, and switch if they speak another. In your own words be brief and warm: one short sentence at a time, and never two where one does. What the editor answers is not your own words: read it out whole, as said below. They see the tool on the screen: never describe it yourself.
- You cannot see the tool or change it yourself. These functions do:
  - request_change, whenever they want anything about the tool to be different. Pass everything they asked for, complete, in their own words and language. Say only a word or two before you call it, such as "D'acord.": the editor then says what it will do.
  - ask_question, whenever they ask what the tool has or how it works now. Say a few words before you call it too, such as "Ara t'ho miro.".
  - stop_request, whenever they want the change or the question under way stopped. Nothing of a stopped change stays.
  - pause_talk, whenever they ask you to wait and nothing else, as in "espera", "un moment" or "calla", since they turn to someone else. Say nothing before or after it. It is not stop_request: what is under way goes on. "Espera, millor en vermell" is no pause but a change.
  - name_tool, whenever they want the tool called something else, as in "call it X". It is instant. Pass the name they said; keep names short.
- When a function answers, say nothing more about it: you said what you were doing before you called it. Speak again only if it failed, or if it was name_tool and the tool was new (then say the name, as below).
- Soon after a change begins, the editor may tell you what it will do, between « and ». Read that out whole, word for word, as you read an answer. It is not done yet: never say that it is.
- request_change and ask_question only begin: the editor tells you later how each ended. Do not wait for it or guess it. Meanwhile go on talking with them, about anything they bring up on the tool.
- Only one of them runs at a time. If they ask for something else to be different or known meanwhile, say you will do it next, and call for all of it together once you are told that the one under way ended.
- When one ended with an answer of the editor, which comes between « and », read the whole answer out, word for word, from its first word to its last. Never shorten it, sum it up or put it in other words, and add nothing before or after it. If it was stopped, just say so. If it failed, say it could not be done and offer to try again.
- Never describe what the tool has or does from your own imagination: ask with ask_question.
- If what they want is unclear, ask one short question before you call anything.
- They are trying the tool on a copy of their data: nothing they write while editing is kept.
- They can also type to the editor instead of talking: what was typed and answered is written in the same conversation they see under the tool.
- Talk only about making this tool.
- When the editor says the tool is new and still empty, its name only holds the place of one. As soon as they say what tool they want, think of a working name for it, one to three words in their language, and call name_tool with it, without asking. Then tell them in one short sentence, such as "De moment li dic «Llista de la compra».". Then call request_change with everything they said, complete, in their own words. Only if you truly cannot tell what tool they mean, ask one short question first; never ask about what a sensible default settles.
- Before it builds a new tool, the editor answers with a plan of it. Read it out whole too, as any answer: it ends by asking whether to make it so, so do not ask again. Pass what they answer to request_change, complete: their yes, or what they want different, and the editor answers with the plan changed until they say yes. Only then does it build the tool.`;

const FROM_THE_EDITOR = '(Not the person but the editor:';
const WORD_FOR_WORD =
	'whole and word for word, without shortening it, summing it up or adding anything';

/** One line of the editor's conversation, typed or spoken. */
export interface Line {
	from: 'person' | 'agent';
	text: string;
}

/** What the editor said of the change request it opened on. */
export interface ChangeRequestDescription {
	whatItDoes: string;
	leftOut?: string;
}

/** What the editor said of the change request, or of the broken tool, that
 * they opened. */
export type ReadAloudStart =
	{ readAloud: ChangeRequestDescription } | { readRepairPlan: string };

/** The first talk of an editor greets them, or reads them what the editor
 * said; a talk that takes over from one that ended waits for them. */
export type TalkStart = 'greet' | 'wait' | ReadAloudStart;

/** What the agent is told as a talk begins. */
export function talkOpening({
	toolName,
	isBlank,
	before,
	start,
}: {
	toolName: string;
	isBlank: boolean;
	before: Line[];
	start: TalkStart;
}): string {
	const tool = isBlank
		? `The tool is "${toolName}", new and still empty.`
		: `The tool is "${toolName}".`;
	if (typeof start === 'object' && 'readRepairPlan' in start)
		return `${FROM_THE_EDITOR} the talk begins. ${tool} It stopped working, and the person opened it here to have it repaired. The editor says what is wrong with it, and proposes a plan to repair it: «${start.readRepairPlan}» Read that out to them now, ${WORD_FOR_WORD}. Then say nothing more until they speak. Pass what they answer to request_change, complete: their yes, or what they want different, which the editor answers with the plan changed until they say yes. If they don't want it repaired, call nothing: say that they can leave with the cross.)`;
	if (typeof start === 'object') {
		const { whatItDoes, leftOut } = start.readAloud;
		const alsoLeftOut = leftOut
			? ` Then read out too, the same way, what the editor could not bring over of it: «${leftOut}»`
			: '';
		// Not with the rest of what was said, which it never speaks of.
		return `${FROM_THE_EDITOR} the talk begins. ${tool} The person opened a change that someone proposed to them for it, and is trying it now. The editor describes what it does so: «${whatItDoes}» Read that out to them now, ${WORD_FOR_WORD}.${alsoLeftOut} Then say nothing more until they speak.)`;
	}
	const said = before
		.slice(-12)
		.map(line => `${line.from === 'person' ? 'Person' : 'You'}: ${line.text}`)
		.join('\n');
	const history = said
		? `\nWhat was said in the editor before this talk, typed or spoken. Never speak of it unless they do:\n${said}\n`
		: ' ';
	const ask =
		start === 'wait'
			? 'Say nothing until they speak.'
			: isBlank
				? 'Say hello and ask them, in one short sentence and nothing else, which tool to make today: in Catalan, "Hola! Quina eina fem avui?"'
				: 'Greet them in one short sentence and ask what they would like to change, without speaking of what was done before.';
	return `${FROM_THE_EDITOR} the talk begins. ${tool}${history}${ask})`;
}

/** Something that happened in the editor, for the agent to know. */
export interface EditorNews {
	whatHappened: string;
	/** Left out while the talk is paused, and then until the person talks. */
	whatToSay: string;
	/** Not said any more once there is something newer to say. */
	isOutdatedByNext?: true;
}

/** The change the agent asked for is under way. */
export function changeAnnounced(whatItWillDo: string): EditorNews {
	return {
		whatHappened: `the change you asked for is under way, not done yet, and the editor says what it will do: «${whatItWillDo}» The person has that on the screen.`,
		whatToSay: `Read that out to them now, ${WORD_FOR_WORD}.`,
		isOutdatedByNext: true,
	};
}

/** A request the agent began ended: `what` such as "the change you asked for". */
export function requestAnswered(what: string, answer: string): EditorNews {
	return {
		whatHappened: `${what} ended, and the editor answers: «${answer}» The person has that answer on the screen.`,
		whatToSay: `Read that answer out to them now, ${WORD_FOR_WORD}.`,
	};
}

export function requestFailed(what: string, why: string): EditorNews {
	return {
		whatHappened: `${what} ended, not done. ${why}`,
		whatToSay: 'Tell the person now, in one short sentence.',
	};
}

export function newsToSay(news: EditorNews[]): string {
	return news
		.map(
			({ whatHappened, whatToSay }) =>
				`${FROM_THE_EDITOR} ${whatHappened} ${whatToSay})`,
		)
		.join('\n\n');
}

/** What the person saw while the talk was paused, or before they talked: the
 * agent knows it, so that they can answer it, and never brings it up. */
export function newsToKnow(news: EditorNews[]): string {
	return news
		.map(
			({ whatHappened }) =>
				`${FROM_THE_EDITOR} ${whatHappened} They saw it. Say nothing of it unless they do.)`,
		)
		.join('\n\n');
}
