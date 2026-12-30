import {
	type AllowedForNow,
	type CallOrigin,
	type DecisionNeeded,
	type EphemeralMessage,
	type GrownLog,
	type HttpRequestDomainToDecide,
	type UndecidedCall,
	type Value,
	commands,
	events,
} from './bindings';

/** Each resolves with whether the person decided, or said yes; permissions,
 * also with what they allowed only this time. */
export interface BridgedCallDecisions {
	decidePermissions(
		needed: Extract<DecisionNeeded, { kind: 'permissions' }>,
		toolClosed: AbortSignal,
	): Promise<boolean | AllowedForNow>;
	confirmChange(
		needed: Extract<DecisionNeeded, { kind: 'confirmation' }>,
		toolClosed: AbortSignal,
	): Promise<boolean>;
}

/** As whoever made the tool says it. */
export interface DomainWithPurpose {
	domain: string;
	purpose: string;
}

export interface HttpRequestDecisions {
	/** Those in neither are left undecided: they are not asked about again until
	 * the tool is reopened. */
	decideHttpRequestDomains(
		toolName: string,
		domains: DomainWithPurpose[],
		toolClosed: AbortSignal,
	): Promise<{ kept: string[]; allowedForNow: string[] }>;
}

/** Requests with no longer than this between them are asked about at once. */
const HTTP_REQUESTS_AT_ONCE_MS = 100;

// One call asks at a time: what the person says to one may settle the next.
let lastTurn: Promise<unknown> = Promise.resolve();

function inTurn<T>(work: () => Promise<T>): Promise<T> {
	const turn = lastTurn.then(work);
	lastTurn = turn.catch(() => {});
	return turn;
}

export type ToolEvent =
	| { kind: 'newOperations'; grown: GrownLog }
	| { kind: 'membersChanged'; topicId: string }
	| { kind: 'ephemeral'; message: EphemeralMessage };

/** Which methods there are is the app's to know: they go through as made. */
export class ToolApi {
	private origin: CallOrigin;
	private bridgedCallDialogs?: BridgedCallDecisions;
	/** Closed without deciding: not asked again until the tool is reopened. */
	private leftUndecided: UndecidedCall[] = [];
	private allowedForNow: AllowedForNow[] = [];
	private httpRequestDialogs?: HttpRequestDecisions;
	private httpRequestDomainsAllowedForNow: string[] = [];
	/** Since the tool was opened. */
	private answeredHttpRequestDomains = new Map<
		string,
		'decided' | 'leftUndecided'
	>();
	private httpRequestDomainsToAskAbout = new Map<string, DomainWithPurpose>();
	private lastHttpRequestToAskAbout = 0;
	private nextHttpRequestQuestion?: Promise<void>;
	private toolClosed: AbortSignal;

	constructor(
		origin: CallOrigin,
		bridgedCallDialogs?: BridgedCallDecisions,
		toolClosed: AbortSignal = new AbortController().signal,
		httpRequestDialogs?: HttpRequestDecisions,
	) {
		this.httpRequestDialogs = httpRequestDialogs;
		this.origin = origin;
		this.bridgedCallDialogs = bridgedCallDialogs;
		this.toolClosed = toolClosed;
	}

	/** A call that needs a decision did nothing yet, so it can be made again,
	 * unless the tool abandoned it while the person decided. */
	async call(
		method: string,
		args: unknown[],
		abandoned?: AbortSignal,
	): Promise<unknown> {
		const answer = await this.callApp(method, args, null);
		if (answer.httpRequestDomainToDecide) {
			await this.decideHttpRequestDomain(answer.httpRequestDomainToDecide);
			abandoned?.throwIfAborted();
			return this.call(method, args, abandoned);
		}
		if (!answer.decisionNeeded) return answer.value;
		return inTurn(() => this.callDeciding(method, args));
	}

	private callApp(
		method: string,
		args: unknown[],
		confirmedTarget: string | null,
	) {
		return commands.toolCall(
			this.origin,
			method,
			// It crossed into this window as a message, so it is JSON already.
			args as Value[],
			this.leftUndecided,
			this.allowedForNow,
			confirmedTarget,
			this.httpRequestDomainsAllowedForNow,
		);
	}

	/** Rejects if it is left undecided. */
	private async decideHttpRequestDomain({
		toolName,
		domain,
		purpose,
	}: HttpRequestDomainToDecide) {
		// Else they said it while the app was still answering this call.
		if (!this.answeredHttpRequestDomains.has(domain)) {
			this.httpRequestDomainsToAskAbout.set(domain, { domain, purpose });
			this.lastHttpRequestToAskAbout = Date.now();
			this.nextHttpRequestQuestion ??= inTurn(() =>
				this.askAboutHttpRequestDomains(toolName),
			);
			await this.nextHttpRequestQuestion;
		}
		if (this.answeredHttpRequestDomains.get(domain) !== 'decided')
			throw new Error(`the person did not let the tool connect to ${domain}`);
	}

	private async untilNoMoreHttpRequestsCome() {
		for (;;) {
			const waited = Date.now() - this.lastHttpRequestToAskAbout;
			if (waited >= HTTP_REQUESTS_AT_ONCE_MS) return;
			await new Promise(resolve =>
				setTimeout(resolve, HTTP_REQUESTS_AT_ONCE_MS - waited),
			);
		}
	}

	private async askAboutHttpRequestDomains(toolName: string) {
		await this.untilNoMoreHttpRequestsCome();
		// What is asked for from here on waits for the next question.
		this.nextHttpRequestQuestion = undefined;
		const domains = [...this.httpRequestDomainsToAskAbout.values()].filter(
			({ domain }) => !this.answeredHttpRequestDomains.has(domain),
		);
		this.httpRequestDomainsToAskAbout.clear();
		if (domains.length === 0) return;
		if (this.toolClosed.aborted) throw new Error('the tool was closed');
		if (!this.httpRequestDialogs)
			throw new Error('nobody is here to decide where it may connect');
		const { kept, allowedForNow } =
			await this.httpRequestDialogs.decideHttpRequestDomains(
				toolName,
				domains,
				this.toolClosed,
			);
		this.httpRequestDomainsAllowedForNow.push(...allowedForNow);
		const decided = [...kept, ...allowedForNow];
		for (const { domain } of domains)
			this.answeredHttpRequestDomains.set(
				domain,
				decided.includes(domain) ? 'decided' : 'leftUndecided',
			);
	}

	private async callDeciding(method: string, args: unknown[]) {
		let confirmedTarget: string | null = null;
		for (;;) {
			if (this.toolClosed.aborted) throw new Error('the tool was closed');
			const answer = await this.callApp(method, args, confirmedTarget);
			const needed = answer.decisionNeeded;
			if (!needed) return answer.value;
			if (!this.bridgedCallDialogs) {
				throw new Error('nobody is here to decide which tools may answer');
			}
			// It may have closed while the app looked.
			if (this.toolClosed.aborted) continue;
			if (needed.kind === 'confirmation') {
				if (
					!(await this.bridgedCallDialogs.confirmChange(
						needed,
						this.toolClosed,
					))
				) {
					throw new Error('the person did not allow it');
				}
				confirmedTarget = needed.target;
			} else {
				const decided = await this.bridgedCallDialogs.decidePermissions(
					needed,
					this.toolClosed,
				);
				if (typeof decided === 'object') {
					this.allowedForNow.push(decided);
					continue;
				}
				if (decided) continue;
				const { caller, functionHash } = needed.permissions;
				const { callTargets } = needed;
				this.leftUndecided.push({ caller, functionHash, callTargets });
			}
		}
	}

	onEvent(tell: (event: ToolEvent) => void) {
		const isMine = (origin: CallOrigin) =>
			JSON.stringify(origin) === JSON.stringify(this.origin);
		const listening = [
			events.newOperations.listen(({ payload: { origin, ...grown } }) => {
				if (isMine(origin)) tell({ kind: 'newOperations', grown });
			}),
			events.membersChanged.listen(({ payload: { origin, topicId } }) => {
				if (isMine(origin)) tell({ kind: 'membersChanged', topicId });
			}),
			events.ephemeralMessage.listen(({ payload: { origin, message } }) => {
				if (isMine(origin)) tell({ kind: 'ephemeral', message });
			}),
		];
		return () => {
			for (const one of listening) one.then(stop => stop()).catch(() => {});
		};
	}
}
