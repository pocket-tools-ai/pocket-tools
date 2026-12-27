import type { UIMessage } from '@tanstack/ai';

import type { AgentRequest } from '../bindings';
import { m } from '../paraglide/messages.js';
import type { Line } from '../voice/voice';
import {
	type RequestEnd,
	describeToolCall,
	readsOnly,
	requestInfoOf,
} from './coding-agent';

export interface ConversationLine extends Line {
	id: string;
	isWorking?: boolean;
}

/** A request the chat does not hold yet: its attempt is being begun. */
export interface Asking {
	id: string;
	asked: AgentRequest['kind'];
	typed?: string;
}

/** The model never sees these lines. */
const SHOWN_ONLY_ACTIVITY = 'editor.said';

const shownOnlyPart = (from: Line['from'], text: string) => ({
	type: 'activity' as const,
	activityType: SHOWN_ONLY_ACTIVITY,
	content: { from, text },
});

export const shownOnlyMessage = (
	from: Line['from'],
	text: string,
): UIMessage => ({
	id: `said-${crypto.randomUUID()}`,
	role: 'activity',
	parts: [shownOnlyPart(from, text)],
});

const shownOnlyLineOf = (
	message: UIMessage,
): Pick<Line, 'from' | 'text'> | undefined => {
	const part = message.parts[0];
	return message.role === 'activity' &&
		part?.type === 'activity' &&
		part.activityType === SHOWN_ONLY_ACTIVITY
		? (part.content as Pick<Line, 'from' | 'text'>)
		: undefined;
};

export const withLineText = (
	messages: readonly UIMessage[],
	id: string,
	text: string,
): UIMessage[] =>
	messages.map(message => {
		const said = shownOnlyLineOf(message);
		return message.id === id && said
			? { ...message, parts: [shownOnlyPart(said.from, text)] }
			: message;
	});

/** Its answer goes last, where it came, after what was said meanwhile. */
export function withRequestEnded(
	messages: readonly UIMessage[],
	id: string,
	ended: RequestEnd,
): UIMessage[] {
	const answer = shownOnlyMessage('agent', endedText(ended));
	const marked = messages.map(message => {
		const opening = requestInfoOf(message);
		if (message.id !== id || !opening) return message;
		return {
			...message,
			metadata: {
				...message.metadata,
				opening: { ...opening, ended, answerLine: answer.id },
			},
		};
	});
	return [...marked, answer];
}

/** Everything after it goes too. */
export function withoutRequest(
	messages: readonly UIMessage[],
	id: string,
): UIMessage[] {
	const at = messages.findIndex(message => message.id === id);
	return at < 0 ? [...messages] : messages.slice(0, at);
}

function endedText(ended: RequestEnd): string {
	if ('answered' in ended) return ended.answered;
	if ('stopped' in ended) return m.editor_stopped();
	return m.editor_failed({ why: ended.failed });
}

/** Never what the model says: its answer would show before it is one. */
function progressOf(asked: AgentRequest['kind'], after: UIMessage[]) {
	const part = after
		.filter(message => message.role === 'assistant')
		.flatMap(message => message.parts)
		.filter(part => part.type === 'tool-call')
		.at(-1);
	if (part?.type === 'tool-call') {
		let input = part.input as Record<string, unknown> | undefined;
		try {
			input ??= JSON.parse(part.arguments);
		} catch {
			// Its arguments are still coming.
		}
		return describeToolCall(part.name, input ?? {});
	}
	return readsOnly(asked) ? '' : m.editor_changing();
}

const typedLine = (id: string, text: string): ConversationLine => ({
	id: `${id}-typed`,
	from: 'person',
	text,
});

const workingLine = (
	id: string,
	asked: AgentRequest['kind'],
	after: UIMessage[],
): ConversationLine => ({
	id,
	from: 'agent',
	text: progressOf(asked, after),
	isWorking: true,
});

export function conversationLinesFrom(
	messages: readonly UIMessage[],
	{ isRunning, asking }: { isRunning: boolean; asking?: Asking },
): ConversationLine[] {
	const last = messages.filter(message => requestInfoOf(message)).at(-1);
	// An answer is shown as its request, which waited for it.
	const requestOfAnswer = new Map(
		messages.flatMap(message => {
			const answerLine = requestInfoOf(message)?.answerLine;
			return answerLine ? [[answerLine, message.id] as const] : [];
		}),
	);
	const lines = messages.flatMap((message, at): ConversationLine[] => {
		const { id } = message;
		const said = shownOnlyLineOf(message);
		if (said) return [{ id: requestOfAnswer.get(id) ?? id, ...said }];
		const opening = requestInfoOf(message);
		if (!opening) return [];
		const typed = opening.typed ? [typedLine(id, opening.typed)] : [];
		if (opening.answerLine) return typed;
		if (message === last && isRunning && !opening.ended)
			return [...typed, workingLine(id, opening.asked, messages.slice(at + 1))];
		// One left while it ran never ended.
		const text = endedText(opening.ended ?? { stopped: true });
		return [...typed, { id, from: 'agent', text }];
	});
	if (!asking) return lines;
	return [
		...lines,
		...(asking.typed ? [typedLine(asking.id, asking.typed)] : []),
		workingLine(asking.id, asking.asked, []),
	];
}
