import {
	type AllowedForNow,
	type CallOrigin,
	type ConfirmedChange,
	type DecisionNeeded,
	type EphemeralMessage,
	type ExternalDomainToDecide,
	type GrownLog,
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

export interface ExternalDomainDecisions {
	/** One left undecided is not asked about again until the tool is reopened. */
	decideExternalDomain(
		needed: ExternalDomainToDecide,
		toolClosed: AbortSignal,
	): Promise<'decided' | 'allowedForNow' | 'leftUndecided'>;
}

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
	| { kind: 'queryOutdated'; followedAs: string }
	| { kind: 'ephemeral'; message: EphemeralMessage };

/** Which methods there are is the app's to know: they go through as made. */
export class ToolApi {
	private origin: CallOrigin;
	private bridgedCallDialogs?: BridgedCallDecisions;
	/** Closed without deciding: not asked again until the tool is reopened. */
	private leftUndecided: UndecidedCall[] = [];
	private allowedForNow: AllowedForNow[] = [];
	private externalDomainDialogs?: ExternalDomainDecisions;
	private externalDomainsAllowedForNow: string[] = [];
	/** Since the tool was opened. */
	private answeredExternalDomains = new Map<
		string,
		'decided' | 'allowedForNow' | 'leftUndecided'
	>();
	private toolClosed: AbortSignal;

	constructor(
		origin: CallOrigin,
		bridgedCallDialogs?: BridgedCallDecisions,
		toolClosed: AbortSignal = new AbortController().signal,
		externalDomainDialogs?: ExternalDomainDecisions,
	) {
		this.externalDomainDialogs = externalDomainDialogs;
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
		const answer = await this.callApp(method, args, []);
		if (answer.externalDomainToDecide) {
			await this.decideExternalDomain(answer.externalDomainToDecide);
			abandoned?.throwIfAborted();
			return this.call(method, args, abandoned);
		}
		if (!answer.decisionNeeded) return answer.value;
		return inTurn(() => this.callDeciding(method, args));
	}

	private callApp(
		method: string,
		args: unknown[],
		confirmed: ConfirmedChange[],
	) {
		return commands.toolCall(
			this.origin,
			method,
			// It crossed into this window as a message, so it is JSON already.
			args as Value[],
			{
				leftUndecided: this.leftUndecided,
				allowedForNow: this.allowedForNow,
				confirmed,
			},
			this.externalDomainsAllowedForNow,
		);
	}

	/** Rejects if it is left undecided. Only the asking waits its turn: the
	 * request may take long. */
	private decideExternalDomain(needed: ExternalDomainToDecide) {
		return inTurn(async () => {
			const { domain } = needed;
			// Else what they said to another request settles this one.
			if (!this.answeredExternalDomains.has(domain)) {
				if (this.toolClosed.aborted) throw new Error('the tool was closed');
				if (!this.externalDomainDialogs)
					throw new Error('nobody is here to decide where it may connect');
				const answer = await this.externalDomainDialogs.decideExternalDomain(
					needed,
					this.toolClosed,
				);
				this.answeredExternalDomains.set(domain, answer);
				if (answer === 'allowedForNow')
					this.externalDomainsAllowedForNow.push(domain);
			}
			if (this.answeredExternalDomains.get(domain) === 'leftUndecided')
				throw new Error(`the person did not let the tool connect to ${domain}`);
		});
	}

	private async callDeciding(method: string, args: unknown[]) {
		const confirmed: ConfirmedChange[] = [];
		for (;;) {
			if (this.toolClosed.aborted) throw new Error('the tool was closed');
			const answer = await this.callApp(method, args, confirmed);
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
				confirmed.push(needed.change);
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
				const { caller, definitionHash } = needed.permissions;
				const { callTargets } = needed;
				this.leftUndecided.push({ caller, definitionHash, callTargets });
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
			events.queryOutdated.listen(({ payload: { origin, followedAs } }) => {
				if (isMine(origin)) tell({ kind: 'queryOutdated', followedAs });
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
