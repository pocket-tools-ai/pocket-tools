import {
	type AllowedForNow,
	type CallOrigin,
	type DecisionNeeded,
	type EphemeralMessage,
	type GrownLog,
	type SitesToDecide,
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

export interface SiteDecisions {
	/** Those left undecided are not asked about again until the tool is
	 * reopened. */
	decideSites(
		needed: SitesToDecide,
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
	| { kind: 'ephemeral'; message: EphemeralMessage };

/** Which methods there are is the app's to know: they go through as made. */
export class ToolApi {
	private origin: CallOrigin;
	private bridgedCallDialogs?: BridgedCallDecisions;
	/** Closed without deciding: not asked again until the tool is reopened. */
	private leftUndecided: UndecidedCall[] = [];
	private allowedForNow: AllowedForNow[] = [];
	private siteDialogs?: SiteDecisions;
	private sitesAllowedForNow: string[] = [];
	private sitesLeftUndecided: string[] = [];
	private timesSitesWereDecided = 0;
	private toolClosed: AbortSignal;

	constructor(
		origin: CallOrigin,
		bridgedCallDialogs?: BridgedCallDecisions,
		toolClosed: AbortSignal = new AbortController().signal,
		siteDialogs?: SiteDecisions,
	) {
		this.siteDialogs = siteDialogs;
		this.origin = origin;
		this.bridgedCallDialogs = bridgedCallDialogs;
		this.toolClosed = toolClosed;
	}

	/** A call that needs a decision did nothing yet, so it can be made again. */
	async call(method: string, args: unknown[]): Promise<unknown> {
		const timesDecided = this.timesSitesWereDecided;
		const answer = await this.callApp(method, args, null);
		if (answer.sitesToDecide) {
			await this.decideSites(answer.sitesToDecide, timesDecided);
			return this.call(method, args);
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
			this.sitesAllowedForNow,
		);
	}

	/** Rejects if the tool may not read from them for now. A site may take long
	 * to answer, so only the asking waits its turn, not the call. */
	private decideSites(needed: SitesToDecide, timesDecidedBefore: number) {
		return inTurn(async () => {
			if (this.toolClosed.aborted) throw new Error('the tool was closed');
			// What they said to another call may have settled this one.
			if (this.timesSitesWereDecided !== timesDecidedBefore) return;
			if (!this.siteDialogs)
				throw new Error('nobody is here to decide which sites it may read');
			const areLeft = needed.sites.every(site =>
				this.sitesLeftUndecided.includes(site),
			);
			const decided = areLeft
				? 'leftUndecided'
				: await this.siteDialogs.decideSites(needed, this.toolClosed);
			if (decided === 'leftUndecided') {
				this.sitesLeftUndecided.push(...needed.sites);
				throw new Error('the person does not let the tool read from there');
			}
			if (decided === 'allowedForNow')
				this.sitesAllowedForNow.push(...needed.sites);
			this.timesSitesWereDecided += 1;
		});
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
