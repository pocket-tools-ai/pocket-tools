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

interface ToolCallSoFar {
	description: string;
	/** What the model said just before it. */
	words: string;
}

function toolCallsIn(messages: readonly UIMessage[]): ToolCallSoFar[] {
	const calls: ToolCallSoFar[] = [];
	for (const { role, parts } of messages) {
		if (role !== 'assistant') continue;
		let words = '';
		for (const part of parts) {
			if (part.type === 'text') words += part.content;
			if (part.type !== 'tool-call') continue;
			let input = part.input as Record<string, unknown> | undefined;
			try {
				input ??= JSON.parse(part.arguments);
			} catch {
				// Its arguments are still coming.
			}
			calls.push({
				description: describeToolCall(part.name, input ?? {}),
				words: words.trim(),
			});
			words = '';
		}
	}
	return calls;
}

/** What the model said it would do, before it did anything. */
const announcementIn = (
	asked: AgentRequest['kind'],
	calls: readonly ToolCallSoFar[],
) => (readsOnly(asked) ? '' : (calls[0]?.words ?? ''));

/** The model's own words, for as long as it goes on with the same kind of
 * step. Never those that no tool call follows yet: they may be its answer,
 * which would show before it is one. */
function progressOf(
	asked: AgentRequest['kind'],
	calls: readonly ToolCallSoFar[],
): string {
	const now = calls.at(-1)?.description;
	if (now === undefined) return readsOnly(asked) ? '' : m.editor_changing();
	const isSameStep = calls.map(({ description }) => description === now);
	const sameStep = calls.slice(isSameStep.lastIndexOf(false) + 1);
	return sameStep.filter(({ words }) => words).at(-1)?.words ?? now;
}

const typedLine = (id: string, text: string): ConversationLine => ({
	id: `${id}-typed`,
	from: 'person',
	text,
});

const workingLine = (
	id: string,
	asked: AgentRequest['kind'],
	calls: readonly ToolCallSoFar[],
): ConversationLine => ({
	id,
	from: 'agent',
	text: progressOf(asked, calls),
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
		const next = messages.findIndex(
			(message, index) => index > at && requestInfoOf(message),
		);
		const calls = toolCallsIn(
			messages.slice(at + 1, next < 0 ? undefined : next),
		);
		const announcement = announcementIn(opening.asked, calls);
		const begun: ConversationLine[] = [
			...(opening.typed ? [typedLine(id, opening.typed)] : []),
			...(announcement
				? [
						{
							id: `${id}-announced`,
							from: 'agent' as const,
							text: announcement,
						},
					]
				: []),
		];
		if (opening.answerLine) return begun;
		if (message === last && isRunning && !opening.ended)
			return [...begun, workingLine(id, opening.asked, calls)];
		// One left while it ran never ended.
		const text = endedText(opening.ended ?? { stopped: true });
		return [...begun, { id, from: 'agent', text }];
	});
	if (!asking) return lines;
	return [
		...lines,
		...(asking.typed ? [typedLine(asking.id, asking.typed)] : []),
		workingLine(asking.id, asking.asked, []),
	];
}
