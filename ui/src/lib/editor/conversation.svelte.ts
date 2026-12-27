import {
	type UIMessage,
	chat,
	combineStrategies,
	untilFinishReason,
} from '@tanstack/ai';
import {
	type ChatClientPersistence,
	type ChatPersistedState,
	stream,
} from '@tanstack/ai-client';
import { createChat } from '@tanstack/ai-svelte';

import { type AgentRequest, type Value, commands } from '../bindings';
import { messageOf } from '../errors';
import { type GatewayRefusalReason, refusalReasonOf } from '../gateway';
import { languageName } from '../locale';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { mutate, queryClient } from '../queries/client';
import { editorQueries } from '../queries/editor';
import { shownPath } from '../tool-files';
import type { ChangeRequestDescription } from '../voice/agent';
import type { Line } from '../voice/voice';
import type { GatewayAccess } from './access.svelte';
import {
	MAX_TURNS,
	NOTHING_SAID,
	type RequestEnd,
	type RequestInfo,
	type Work,
	attemptTools,
	checkFailureMessage,
	codingModel,
	describeToolCall,
	failureReason,
	messagesForModel,
	readsOnly,
	requestInfoOf,
	textOf,
} from './coding-agent';
import {
	NO_WORDING,
	type RequestWording,
	requestWordingOf,
} from './request-wording';

export type Request = 'change' | 'question';

export type Summarized = RequestWording | 'stopped';

export interface ConversationLine extends Line {
	id: string;
	isWorking?: boolean;
}

/** The person was already told. `granted` resolves once they answered the offer
 * of what was missing. */
export class RequestRefused extends Error {
	granted: Promise<boolean>;

	constructor(granted: Promise<boolean>) {
		super('It needs signing in, or a plan. The person was told.');
		this.granted = granted;
	}
}

const STOPPED = 'The person stopped it. Nothing changed.';
const TOO_MANY_STEPS = 'the change took too many steps and was dropped';
/** The model never sees these lines. */
const SHOWN_ONLY_ACTIVITY = 'editor.said';

interface ShownOnlyLine {
	from: Line['from'];
	text: string;
}

type Outcome =
	| { answered: string; changed: boolean }
	| { ended: Exclude<RequestEnd, { answered: string }> }
	| { refused: Promise<boolean> };

interface Asking {
	id: string;
	asked: AgentRequest['kind'];
	typed?: string;
}

const shownOnlyMessage = (
	id: string,
	from: Line['from'],
	text: string,
): UIMessage => ({
	id,
	role: 'activity',
	parts: [
		{
			type: 'activity',
			activityType: SHOWN_ONLY_ACTIVITY,
			content: { from, text },
		},
	],
});

const shownOnlyLineOf = (message: UIMessage): ShownOnlyLine | undefined => {
	const part = message.parts[0];
	return message.role === 'activity' &&
		part?.type === 'activity' &&
		part.activityType === SHOWN_ONLY_ACTIVITY
		? (part.content as ShownOnlyLine)
		: undefined;
};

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

function endedText(ended: RequestEnd): string {
	if ('answered' in ended) return ended.answered;
	if ('stopped' in ended) return m.editor_stopped();
	return m.editor_failed({ why: ended.failed });
}

/** One write at a time, always of the latest. */
function draftPersistence(editorId: string): ChatClientPersistence {
	let latest: ChatPersistedState | null | undefined;
	let writing: Promise<void> | undefined;
	const write = async () => {
		while (latest !== undefined) {
			const state = latest;
			latest = undefined;
			await commands
				.keepConversation(editorId, state as unknown as Value)
				.catch(error => console.warn('The conversation was not kept', error));
		}
		writing = undefined;
	};
	const keep = (state: ChatPersistedState | null) => {
		latest = state;
		writing ??= write();
	};
	return {
		getItem: async () =>
			(await commands.conversation(
				editorId,
			)) as unknown as ChatPersistedState | null,
		setItem: (_, state) => keep(state),
		removeItem: () => keep(null),
	};
}

export class Conversation {
	running = $state<Work>();
	isBusy = $derived(this.running !== undefined);
	isChanging = $derived(this.running === 'change');
	typed = $state('');
	readonly chat: ReturnType<typeof createChat>;
	lines = $derived(this.currentLines());
	private asking = $state<Asking>();
	private editorId: string;
	private access: GatewayAccess;
	private instructions = '';
	private turnsLeft = 0;
	private turnsTaken = 0;
	private stopping = false;

	/** Within a component, for the chat to end with it. */
	constructor(editorId: string, access: GatewayAccess) {
		this.editorId = editorId;
		this.access = access;
		this.chat = createChat({
			threadId: editorId,
			connection: stream((_messages, _data, signal, input) =>
				this.modelRun(signal, input),
			),
			persistence: draftPersistence(editorId),
		});
	}

	private currentLines(): ConversationLine[] {
		const messages = this.chat.messages;
		const lines: ConversationLine[] = [];
		const last = messages.filter(message => requestInfoOf(message)).at(-1);
		// An answer is shown as its request, which waited for it.
		const requestOfAnswer = new Map(
			messages.flatMap(message => {
				const answerLine = requestInfoOf(message)?.answerLine;
				return answerLine ? [[answerLine, message.id] as const] : [];
			}),
		);
		messages.forEach((message, at) => {
			const said = shownOnlyLineOf(message);
			const id = requestOfAnswer.get(message.id) ?? message.id;
			if (said) return lines.push({ id, ...said });
			const opening = requestInfoOf(message);
			if (!opening) return;
			if (opening.typed)
				lines.push({
					id: `${message.id}-typed`,
					from: 'person',
					text: opening.typed,
				});
			if (opening.answerLine) return;
			if (opening.ended)
				return lines.push({
					id: message.id,
					from: 'agent',
					text: endedText(opening.ended),
				});
			// One left while it ran never ended.
			if (message !== last || !this.running)
				return lines.push({
					id: message.id,
					from: 'agent',
					text: m.editor_stopped(),
				});
			const after = messages.slice(at + 1);
			const text = progressOf(opening.asked, after);
			lines.push({ id: message.id, from: 'agent', text, isWorking: true });
		});
		const asking = this.asking;
		if (asking) {
			if (asking.typed)
				lines.push({
					id: `${asking.id}-typed`,
					from: 'person',
					text: asking.typed,
				});
			const text = progressOf(asking.asked, []);
			lines.push({ id: asking.id, from: 'agent', text, isWorking: true });
		}
		return lines;
	}

	addLineOnlyForPerson(from: Line['from'], text: string): string {
		const id = `said-${crypto.randomUUID()}`;
		this.chat.setMessages([
			...this.chat.messages,
			shownOnlyMessage(id, from, text),
		]);
		return id;
	}

	replaceLineText(id: string, text: string) {
		this.chat.setMessages(
			this.chat.messages.map(message => {
				const said = shownOnlyLineOf(message);
				if (message.id !== id || !said) return message;
				const content = { ...said, text };
				return {
					...message,
					parts: [
						{ type: 'activity', activityType: SHOWN_ONLY_ACTIVITY, content },
					],
				};
			}),
		);
	}

	/** Its answer goes last, where it came, after what was said meanwhile. */
	private markRequestEnded(id: string, ended: RequestEnd) {
		const answerLine = `said-${crypto.randomUUID()}`;
		const answer = shownOnlyMessage(answerLine, 'agent', endedText(ended));
		const marked = this.chat.messages.map(message => {
			const opening = requestInfoOf(message);
			if (message.id !== id || !opening) return message;
			return {
				...message,
				metadata: {
					...message.metadata,
					opening: { ...opening, ended, answerLine },
				},
			};
		});
		this.chat.setMessages([...marked, answer]);
	}

	/** With everything after it. */
	private removeRequest(id: string) {
		const messages = this.chat.messages;
		const at = messages.findIndex(message => message.id === id);
		if (at >= 0) this.chat.setMessages(messages.slice(0, at));
	}

	/** Resolves with whether what was missing is there, once the person
	 * answered. */
	handleGatewayRefusal(refused: GatewayRefusalReason): Promise<boolean> {
		return this.access.offerMissingAccess(refused).then(refusal => {
			if ('granted' in refusal) return refusal.granted;
			const { renews } = refusal.usedUp;
			this.addLineOnlyForPerson(
				'agent',
				renews
					? m.plan_used_up_until({
							renews: renews.toLocaleDateString(getLocale()),
						})
					: m.plan_used_up(),
			);
			return false;
		});
	}

	private async *modelRun(
		signal: AbortSignal | undefined,
		input: { threadId: string; runId: string },
	) {
		// stop() aborts `signal`, but chat() stops its fetch and its tools only on a
		// controller of its own.
		const abortController = new AbortController();
		if (signal?.aborted) abortController.abort();
		signal?.addEventListener('abort', () => abortController.abort(), {
			once: true,
		});
		const messages = messagesForModel(this.chat.messages);
		const turnsLeft = this.turnsLeft;
		yield* chat({
			adapter: await codingModel(),
			messages,
			systemPrompts: [this.instructions],
			tools: attemptTools(this.editorId),
			// A check renders the attempt's files as they are when it runs:
			// a write asked for in the same turn must land first.
			toolExecution: 'sequential',
			agentLoopStrategy: combineStrategies([
				({ iterationCount }) => {
					this.turnsTaken = iterationCount;
					return iterationCount < turnsLeft;
				},
				untilFinishReason(['length']),
			]),
			abortController,
			threadId: input.threadId,
			runId: input.runId,
			debug: false,
		});
	}

	private answerTo(id: string): string {
		const messages = this.chat.messages;
		const after = messages.slice(
			messages.findIndex(message => message.id === id) + 1,
		);
		const answer = after.filter(message => message.role === 'assistant').at(-1);
		return (answer && textOf(answer)) || NOTHING_SAID;
	}

	private async run(request: AgentRequest, typed?: string) {
		const id = `asked-${crypto.randomUUID()}`;
		this.stopping = false;
		this.turnsLeft = MAX_TURNS;
		this.asking = { id, asked: request.kind, typed };
		const began = performance.now();
		const outcome = await this.runToItsEnd(id, request, typed).catch(
			(error): Outcome => ({
				ended: this.stopping ? { stopped: true } : { failed: messageOf(error) },
			}),
		);
		console.info(
			`A ${request.kind} took ${Math.round(performance.now() - began)} ms and ${MAX_TURNS - this.turnsLeft} turns: ${Object.keys(outcome)[0]}`,
		);
		this.asking = undefined;
		if ('answered' in outcome) {
			this.markRequestEnded(id, { answered: outcome.answered });
			return outcome;
		}
		await mutate(commands.attemptAbort(this.editorId)).catch(() => {});
		if ('refused' in outcome) {
			this.removeRequest(id);
			throw new RequestRefused(outcome.refused);
		}
		this.markRequestEnded(id, outcome.ended);
		throw new Error(
			'stopped' in outcome.ended ? STOPPED : outcome.ended.failed,
		);
	}

	private async runToItsEnd(
		id: string,
		request: AgentRequest,
		typed?: string,
	): Promise<Outcome> {
		const { editorId, chat } = this;
		const stopped: Outcome = { ended: { stopped: true } };
		const begun = await mutate(commands.attemptBegin(editorId, request));
		if (this.stopping) return stopped;
		this.instructions = begun.instructions;
		const opening: RequestInfo = { asked: request.kind, typed };
		let sending = chat.sendMessage({
			id,
			content: begun.opening,
			metadata: { opening },
		});
		this.asking = undefined;
		for (;;) {
			this.turnsTaken = 0;
			await sending;
			this.turnsLeft -= this.turnsTaken;
			if (this.stopping) return stopped;
			const error = chat.error;
			if (error) {
				const refused = refusalReasonOf(error);
				return refused
					? { refused: this.handleGatewayRefusal(refused) }
					: { ended: { failed: failureReason(error) } };
			}
			if (this.turnsLeft <= 0) return { ended: { failed: TOO_MANY_STEPS } };
			const failing = await checkFailureMessage(editorId);
			if (this.stopping) return stopped;
			if (!failing) break;
			sending = chat.sendMessage(failing);
		}
		const { changed } = await mutate(commands.attemptCommit(editorId));
		return { answered: this.answerTo(id), changed };
	}

	private async whileRunning<T>(work: Work, doing: () => Promise<T>) {
		this.running = work;
		try {
			return await doing();
		} finally {
			this.running = undefined;
		}
	}

	/** The voice model is told what this resolves with, or rejects with. */
	async ask(kind: Request, text: string, typed?: string): Promise<string> {
		if (this.running)
			throw new Error('Another request is under way: ask once it is over.');
		return this.whileRunning(kind, async () => {
			const { answered } = await this.run(
				kind === 'change'
					? { kind: 'change', request: text }
					: { kind: 'question', question: text },
				typed,
			);
			return answered;
		});
	}

	/** Says whether there was anything to send. */
	sendTyped(): boolean {
		const asked = this.typed.trim();
		if (!asked || this.running) return false;
		this.typed = '';
		this.ask('change', asked, asked).catch(error => {
			// Still there to send once what was missing is there.
			if (error instanceof RequestRefused) this.typed = asked;
		});
		return true;
	}

	stop() {
		if (!this.running) return;
		this.stopping = true;
		this.chat.stop();
		mutate(commands.attemptAbort(this.editorId)).catch(() => {});
	}

	/** None if the model couldn't say what the change does: what it couldn't
	 * bring over is only shown then. */
	async describeChangeRequest(): Promise<ChangeRequestDescription | undefined> {
		return this.whileRunning('introduction', async () => {
			const described = await this.askRetryingOnceGranted({
				kind: 'description',
				language: languageName(),
			});
			if (described === 'refused') return;
			const whatItDoes =
				typeof described === 'object' && described.answered !== NOTHING_SAID
					? described.answered
					: undefined;
			let leftOut: string | undefined;
			const description = (): ChangeRequestDescription | undefined => {
				if (!whatItDoes) return;
				return leftOut ? { whatItDoes, leftOut } : { whatItDoes };
			};
			const draft = await queryClient.query(editorQueries.draft(this.editorId));
			if (draft.conflicts.length > 0) {
				const resolved = await this.askRetryingOnceGranted({
					kind: 'resolution',
				});
				if (resolved === 'refused') return description();
				if (resolved === 'failed') this.removeLastRequest();
				if (resolved === 'failed' || !resolved.changed) {
					const files = draft.conflicts.map(shownPath).join(', ');
					leftOut = m.editor_request_left_out({ files });
					this.addLineOnlyForPerson('agent', leftOut);
				}
			}
			return description();
		});
	}

	/** `refused` if the gateway refused it and what was missing stays so. */
	async mergeCustomization(): Promise<'merged' | 'failed' | 'refused'> {
		return this.whileRunning('introduction', async () => {
			const merged = await this.askRetryingOnceGranted({
				kind: 'customizationMerge',
				language: languageName(),
			});
			if (merged === 'refused') return 'refused';
			if (merged === 'failed') {
				this.removeLastRequest();
				this.addLineOnlyForPerson('agent', m.editor_merge_failed());
				return 'failed';
			}
			return 'merged';
		});
	}

	/** What the person changed, named and told for the author it goes to as a
	 * change request. Empty when it couldn't be written, or the model said
	 * nothing: the request goes without. `stopped` if the person stopped it:
	 * then nothing is handed in. */
	async summarizeForAuthor(): Promise<Summarized> {
		return this.whileRunning('summary', async () => {
			const outcome = await this.askRetryingOnceGranted({
				kind: 'summary',
				language: languageName(),
			});
			if (outcome === 'failed' && this.stopping) return 'stopped';
			if (typeof outcome !== 'object' || outcome.answered === NOTHING_SAID)
				return NO_WORDING;
			return requestWordingOf(outcome.answered);
		});
	}

	private removeLastRequest() {
		const last = this.chat.messages
			.filter(message => requestInfoOf(message))
			.at(-1);
		if (last) this.removeRequest(last.id);
	}

	async askFirstRequest(request: string): Promise<boolean> {
		return this.whileRunning('change', async () => {
			const outcome = await this.askRetryingOnceGranted({
				kind: 'change',
				request,
			});
			if (outcome === 'refused')
				this.addLineOnlyForPerson('agent', m.editor_fix_not_asked());
			return typeof outcome === 'object';
		});
	}

	/** `refused` if what was missing stays so: the rest would be refused too. */
	private async askRetryingOnceGranted(asked: AgentRequest) {
		for (;;) {
			try {
				return await this.run(asked);
			} catch (error) {
				if (!(error instanceof RequestRefused)) return 'failed';
				if (!(await error.granted)) return 'refused';
			}
		}
	}
}
