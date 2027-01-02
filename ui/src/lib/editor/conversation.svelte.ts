import { chat } from '@tanstack/ai';
import {
	type ChatClientPersistence,
	type ChatPersistedState,
	stream,
} from '@tanstack/ai-client';
import { createChat } from '@tanstack/ai-svelte';
import * as foregroundService from 'tauri-plugin-foreground-service-api';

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
import { untilAppHasNetworkAgain, watchForAppHidden } from './app-hidden';
import {
	MAX_TURNS,
	NOTHING_SAID,
	type RequestEnd,
	type RequestInfo,
	type Work,
	attemptTools,
	checkFailureMessage,
	codingModel,
	connectionBroke,
	failureReason,
	finalAnswerText,
	logToolDurations,
	messagesForModel,
	requestInfoOf,
	wasCutOff,
} from './coding-agent';
import {
	type Asking,
	conversationLinesFrom,
	shownOnlyMessage,
	withLineText,
	withRequestEnded,
	withoutRequest,
} from './conversation-lines';
import {
	NO_WORDING,
	type RequestWording,
	requestWordingOf,
} from './request-wording';

export type Request = 'change' | 'question';

export type Summarized = RequestWording | 'stopped';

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
const MAX_CONTINUATIONS_AFTER_CUT_OFFS = 3;
const CUT_OFF_PROMPT =
	'Your last answer was cut off before its end, and no tool it called ran. Go on from there in shorter answers: write a large file as a first part, and add the rest with edit_file.';

type ModelMessageToSend = Parameters<
	ReturnType<typeof createChat>['sendMessage']
>[0];

type Outcome =
	| { answered: string; changed: boolean }
	| { ended: Exclude<RequestEnd, { answered: string }> }
	| { refused: Promise<boolean> };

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
	private answerBegan = false;
	private stopping = false;
	private onAnnounced?: (whatItWillDo: string) => void;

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

	private currentLines() {
		const { isBusy, asking } = this;
		return conversationLinesFrom(this.chat.messages, {
			isRunning: isBusy,
			asking,
		});
	}

	addLineOnlyForPerson(from: Line['from'], text: string): string {
		const line = shownOnlyMessage(from, text);
		this.chat.setMessages([...this.chat.messages, line]);
		return line.id;
	}

	replaceLineText(id: string, text: string) {
		this.chat.setMessages(withLineText(this.chat.messages, id, text));
	}

	private markRequestEnded(id: string, ended: RequestEnd) {
		this.chat.setMessages(withRequestEnded(this.chat.messages, id, ended));
	}

	private removeRequest(id: string) {
		this.chat.setMessages(withoutRequest(this.chat.messages, id));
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
		let wordsSoFar = '';
		yield* chat({
			adapter: await codingModel(),
			messages,
			systemPrompts: [this.instructions],
			tools: attemptTools(this.editorId),
			// A check renders the attempt's files as they are when it runs:
			// a write asked for in the same turn must land first.
			toolExecution: 'sequential',
			agentLoopStrategy: ({ iterationCount }) => {
				this.turnsTaken = iterationCount;
				return iterationCount < turnsLeft;
			},
			middleware: [
				logToolDurations,
				{
					name: 'answer-began',
					onBeforeModelCall: () => {
						this.answerBegan = false;
					},
					onChunk: (_, { type }) => {
						if (type !== 'RUN_STARTED' && type !== 'RUN_ERROR')
							this.answerBegan = true;
					},
				},
				{
					name: 'announcement',
					onBeforeModelCall: () => {
						wordsSoFar = '';
					},
					onChunk: (_, chunk) => {
						if (chunk.type === 'TEXT_MESSAGE_CONTENT')
							wordsSoFar += chunk.delta;
						if (chunk.type === 'TOOL_CALL_START')
							this.firstToolCallBegins(wordsSoFar.trim());
					},
				},
			],
			abortController,
			threadId: input.threadId,
			runId: input.runId,
			debug: false,
		});
	}

	/** What it said before it is what it will do. */
	private firstToolCallBegins(announcement: string) {
		const tell = this.onAnnounced;
		this.onAnnounced = undefined;
		if (tell && announcement) tell(announcement);
	}

	private answerTo(id: string): string {
		const messages = this.chat.messages;
		const after = messages.slice(
			messages.findIndex(message => message.id === id) + 1,
		);
		return finalAnswerText(after, CUT_OFF_PROMPT) || NOTHING_SAID;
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

	/** Resolves once the model stopped, with what broke it if anything did. */
	private async sendToModel(message: ModelMessageToSend) {
		this.turnsTaken = 0;
		this.answerBegan = false;
		const appHidden = watchForAppHidden();
		const answered = this.chat.sendMessage(message);
		this.asking = undefined;
		await answered.finally(() => appHidden.stop());
		this.turnsLeft -= this.turnsTaken;
		return { error: this.chat.error, appWasHidden: appHidden.wasHidden() };
	}

	private async runToItsEnd(
		id: string,
		request: AgentRequest,
		typed?: string,
	): Promise<Outcome> {
		const { editorId } = this;
		const stopped: Outcome = { ended: { stopped: true } };
		const begun = await mutate(commands.attemptBegin(editorId, request));
		if (this.stopping) return stopped;
		this.instructions = begun.instructions;
		const opening: RequestInfo = { asked: request.kind, typed };
		let message: ModelMessageToSend = {
			id,
			content: begun.opening,
			metadata: { opening },
		};
		let continuationsLeft = MAX_CONTINUATIONS_AFTER_CUT_OFFS;
		let personLeftApp = false;
		for (;;) {
			const { error, appWasHidden } = await this.sendToModel(message);
			if (this.stopping) return stopped;
			if (appWasHidden) {
				personLeftApp = true;
				continuationsLeft = MAX_CONTINUATIONS_AFTER_CUT_OFFS;
			}
			const lostByLeaving = personLeftApp && error && connectionBroke(error);
			if (
				error &&
				continuationsLeft > 0 &&
				(lostByLeaving || wasCutOff(error, this.answerBegan))
			) {
				continuationsLeft--;
				if (lostByLeaving) await untilAppHasNetworkAgain();
				if (this.stopping) return stopped;
				message = CUT_OFF_PROMPT;
				continue;
			}
			if (error) {
				const refused = refusalReasonOf(error);
				return refused
					? { refused: this.handleGatewayRefusal(refused) }
					: { ended: { failed: failureReason(error) } };
			}
			if (this.turnsLeft <= 0) return { ended: { failed: TOO_MANY_STEPS } };
			const failingCheck = await checkFailureMessage(editorId);
			if (this.stopping) return stopped;
			if (!failingCheck) break;
			message = failingCheck;
		}
		const { changed } = await mutate(commands.attemptCommit(editorId));
		return { answered: this.answerTo(id), changed };
	}

	private async whileRunning<T>(work: Work, doing: () => Promise<T>) {
		this.running = work;
		const keptRunning = foregroundService
			.start({
				title: m.editor_keeps_running(),
				channelName: m.editor_keeps_running_channel(),
				icon: 'ic_notification',
			})
			.catch(error => console.warn('The app may stop if hidden', error));
		try {
			return await doing();
		} finally {
			this.running = undefined;
			this.onAnnounced = undefined;
			void keptRunning.then(foregroundService.stop).catch(console.warn);
		}
	}

	/** The voice model is told what this resolves with, or rejects with.
	 * `onAnnounced` hears what a change will do, if the model says it first. */
	async ask(
		kind: Request,
		text: string,
		{
			typed,
			onAnnounced,
		}: {
			typed?: string;
			onAnnounced?: (whatItWillDo: string) => void;
		} = {},
	): Promise<string> {
		if (this.running)
			throw new Error('Another request is under way: ask once it is over.');
		this.onAnnounced = onAnnounced;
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
		this.ask('change', asked, { typed: asked }).catch(error => {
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
			const whatItDoes =
				typeof described === 'object' && described.answered !== NOTHING_SAID
					? described.answered
					: undefined;
			const files = await this.resolveConflicts(described !== 'refused');
			const leftOut = files && m.editor_request_left_out({ files });
			if (leftOut) this.addLineOnlyForPerson('agent', leftOut);
			if (!whatItDoes) return;
			return leftOut ? { whatItDoes, leftOut } : { whatItDoes };
		});
	}

	/** Of two versions published at once, which the draft puts together. */
	async introduceMerge(): Promise<void> {
		this.addLineOnlyForPerson('agent', m.editor_merge_intro());
		return this.whileRunning('introduction', async () => {
			const files = await this.resolveConflicts(true);
			if (!files) return;
			this.addLineOnlyForPerson('agent', m.editor_merge_left_out({ files }));
		});
	}

	/** Gives the files that both changed and stayed as the person has them, if
	 * any: the model did not put them together. */
	private async resolveConflicts(
		mayAskModel: boolean,
	): Promise<string | undefined> {
		const draft = await queryClient.query(editorQueries.draft(this.editorId));
		if (draft.conflicts.length === 0) return;
		const resolved = mayAskModel
			? await this.askRetryingOnceGranted({ kind: 'resolution' })
			: 'refused';
		if (resolved === 'failed') this.removeLastRequest();
		if (typeof resolved === 'object' && resolved.changed) return;
		return draft.conflicts.map(shownPath).join(', ');
	}

	/** None if the model couldn't tell what is wrong with the broken tool, which
	 * the person is told. Nothing changes until they accept the plan. */
	async proposeRepairPlan(): Promise<string | undefined> {
		// What they typed first is answered with a plan too.
		if (this.running) return;
		this.addLineOnlyForPerson('agent', m.editor_broken());
		return this.whileRunning('introduction', async () => {
			const proposed = await this.askRetryingOnceGranted({
				kind: 'diagnosis',
				language: languageName(),
			});
			if (typeof proposed === 'object' && proposed.answered !== NOTHING_SAID)
				return proposed.answered;
			this.addLineOnlyForPerson('agent', m.editor_not_diagnosed());
			return undefined;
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
