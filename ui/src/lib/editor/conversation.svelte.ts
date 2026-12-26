// Everything the person and the tool editor say to each other, typed or
// spoken, and the one request to the coding agent that runs meanwhile.
// It is one TanStack AI chat, kept with the draft: what the coding model
// was sent and answered, and the lines that are only for the person, which
// the model never sees. The coding agent's loop runs here; what its tools
// do, the app does on the request's attempt.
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
import { type GatewayRefusalReason, refusedOf } from '../gateway';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { mutate, queryClient } from '../queries/client';
import { editorQueries } from '../queries/editor';
import { shownPath } from '../tool-files';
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

export type Request = 'change' | 'question';
export type { Work };

export interface ConversationLine extends Line {
	id: string;
	/** What it says is being done now. */
	isWorking?: boolean;
}

/** What a request rejects with when the gateway refused it: the person was
 * told, and offered what was missing; `granted` says whether it is there
 * once they answered. */
export class RequestRefused extends Error {
	granted: Promise<boolean>;

	constructor(granted: Promise<boolean>) {
		super('It needs signing in, or a plan. The person was told.');
		this.granted = granted;
	}
}

const STOPPED = 'The person stopped it. Nothing changed.';
const TOO_MANY_STEPS = 'the change took too many steps and was dropped';
/** A line the person sees and the model never does. */
const SHOWN_ONLY_ACTIVITY = 'editor.said';

interface ShownOnlyLine {
	from: Line['from'];
	text: string;
}

type Outcome =
	| { answered: string; changed: boolean }
	| { ended: Exclude<RequestEnd, { answered: string }> }
	| { refused: Promise<boolean> };

/** A request on its way to the coding model, before the message it opens
 * with is there: its lines show at once. */
interface Asking {
	id: string;
	asked: AgentRequest['kind'];
	typed?: string;
}

const shownOnlyLineOf = (message: UIMessage): ShownOnlyLine | undefined => {
	const part = message.parts[0];
	return message.role === 'activity' &&
		part?.type === 'activity' &&
		part.activityType === SHOWN_ONLY_ACTIVITY
		? (part.content as ShownOnlyLine)
		: undefined;
};

/** What the person sees of the request that runs, until it answers: the
 * last tool it was at, or what the request is. Never what the model says:
 * its answer would show here before it is one. */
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

/** Kept with the draft in the app, for as long as it is: the latest of it,
 * as the chat changes, one write at a time. */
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
	/** Nothing queues behind it. */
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

	/** Within a component, which the conversation is shown in. */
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
		messages.forEach((message, at) => {
			const said = shownOnlyLineOf(message);
			if (said) return lines.push({ id: message.id, ...said });
			const opening = requestInfoOf(message);
			if (!opening) return;
			if (opening.typed)
				lines.push({
					id: `${message.id}-typed`,
					from: 'person',
					text: opening.typed,
				});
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

	/** Gives the line's id, to replace its text later. */
	addLineOnlyForPerson(from: Line['from'], text: string): string {
		const id = `said-${crypto.randomUUID()}`;
		const said: UIMessage = {
			id,
			role: 'activity',
			parts: [
				{
					type: 'activity',
					activityType: SHOWN_ONLY_ACTIVITY,
					content: { from, text },
				},
			],
		};
		this.chat.setMessages([...this.chat.messages, said]);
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

	/** The request the opening `id` opened ended so. */
	private markRequestEnded(id: string, ended: RequestEnd) {
		this.chat.setMessages(
			this.chat.messages.map(message => {
				const opening = requestInfoOf(message);
				if (message.id !== id || !opening) return message;
				return {
					...message,
					metadata: { ...message.metadata, opening: { ...opening, ended } },
				};
			}),
		);
	}

	/** Takes back the request `id` opened, and everything after it. */
	private removeRequest(id: string) {
		const messages = this.chat.messages;
		const at = messages.findIndex(message => message.id === id);
		if (at >= 0) this.chat.setMessages(messages.slice(0, at));
	}

	/** The gateway refused a call: what is missing is offered, or the person
	 * is told their plan's credits are used up. Resolves with whether what
	 * was missing is there, once the person answered. */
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

	/** One run of the coding agent's loop, on the request the conversation
	 * ends with, as whoever is signed in now: it ends when the model answers
	 * without asking for a tool, or has taken the turns the request has
	 * left. */
	private async *modelRun(
		signal: AbortSignal | undefined,
		input: { threadId: string; runId: string },
	) {
		// stop() aborts `signal`; chat() only stops its fetch and its tools
		// on an AbortController of its own.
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

	/** The last thing the model said within the request `id` opened. */
	private answerTo(id: string): string {
		const messages = this.chat.messages;
		const after = messages.slice(
			messages.findIndex(message => message.id === id) + 1,
		);
		const answer = after.filter(message => message.role === 'assistant').at(-1);
		return (answer && textOf(answer)) || NOTHING_SAID;
	}

	/** Has the coding agent do what is `asked`, until its model answers in
	 * words, and a change until what it changed passes the check too. Its
	 * attempt's files then become the draft's; otherwise nothing of it
	 * stays. Resolves with what the model answered, and whether the draft
	 * changed. */
	private async run(asked: AgentRequest, typed?: string) {
		const id = `asked-${crypto.randomUUID()}`;
		this.stopping = false;
		this.turnsLeft = MAX_TURNS;
		this.asking = { id, asked: asked.kind, typed };
		const began = performance.now();
		const outcome = await this.runToItsEnd(id, asked, typed).catch(
			(error): Outcome => ({
				ended: this.stopping ? { stopped: true } : { failed: messageOf(error) },
			}),
		);
		console.info(
			`A ${asked.kind} took ${Math.round(performance.now() - began)} ms and ${MAX_TURNS - this.turnsLeft} turns: ${Object.keys(outcome)[0]}`,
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
		asked: AgentRequest,
		typed?: string,
	): Promise<Outcome> {
		const { editorId, chat } = this;
		const stopped: Outcome = { ended: { stopped: true } };
		const begun = await mutate(commands.attemptBegin(editorId, asked));
		if (this.stopping) return stopped;
		this.instructions = begun.instructions;
		const opening: RequestInfo = { asked: asked.kind, typed };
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
				const refused = refusedOf(error);
				return refused
					? { refused: this.handleGatewayRefusal(refused) }
					: { ended: { failed: failureReason(error) } };
			}
			if (this.turnsLeft <= 0) return { ended: { failed: TOO_MANY_STEPS } };
			// It says it is done. It is, once what it changed passes.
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

	/** Both of the voice model's calls, and what is typed, end up here.
	 * Resolves with what to tell the person, and rejects with why it could
	 * not be done, as the voice model is told either. */
	async ask(request: Request, asked: string, typed?: string): Promise<string> {
		if (this.running)
			throw new Error('Another request is under way: ask once it is over.');
		return this.whileRunning(request, async () => {
			const { answered } = await this.run(
				request === 'change'
					? { kind: 'change', request: asked }
					: { kind: 'question', question: asked },
				typed,
			);
			return answered;
		});
	}

	/** Asks for what is typed, as a change. Says whether there was anything
	 * to send. */
	sendTyped(): boolean {
		const asked = this.typed.trim();
		if (!asked || this.running) return false;
		this.typed = '';
		this.ask('change', asked, asked).catch(error => {
			// What was refused is still there to send once what was missing
			// is there.
			if (error instanceof RequestRefused) this.typed = asked;
		});
		return true;
	}

	/** Stops the request that runs, if one does: nothing of it stays. */
	stop() {
		if (!this.running) return;
		this.stopping = true;
		this.chat.stop();
		mutate(commands.attemptAbort(this.editorId)).catch(() => {});
	}

	/** A change request opens with the coding agent saying what it does, from
	 * its files, and then bringing over what it and the newest version both
	 * changed. */
	async introduceChangeRequest() {
		await this.whileRunning('introduction', async () => {
			if (
				(await this.askRetryingOnceGranted({ kind: 'description' })) ===
				'refused'
			)
				return;
			const draft = await queryClient.query(editorQueries.draft(this.editorId));
			if (draft.conflicts.length === 0) return;
			const resolved = await this.askRetryingOnceGranted({
				kind: 'resolution',
			});
			if (resolved === 'refused') return;
			if (resolved === 'failed') this.removeLastRequest();
			if (resolved === 'failed' || !resolved.changed) {
				const files = draft.conflicts.map(shownPath).join(', ');
				this.addLineOnlyForPerson(
					'agent',
					m.editor_request_left_out({ files }),
				);
			}
		});
	}

	/** Takes back the last request, which came to nothing. */
	private removeLastRequest() {
		const last = this.chat.messages
			.filter(message => requestInfoOf(message))
			.at(-1);
		if (last) this.removeRequest(last.id);
	}

	/** Asked again once what the gateway refused it for, such as signing
	 * in, is there. Says whether it was answered. */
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

	/** One step of what the editor asks by itself as it opens. A step the
	 * gateway refused runs again once what was missing is there; `refused`
	 * if it stays missing, and the rest would be refused too. */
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
