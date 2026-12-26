import {
	type AllowedForNow,
	type CallOrigin,
	type DecisionNeeded,
	type EphemeralMessage,
	type GrownLog,
	type UndecidedCall,
	type Value,
	commands,
	events,
} from './bindings';

/** The person, for what only they can decide of a tool's calls to others.
 * Each resolves with whether they did, or said yes; permissions, also with
 * what they allowed only this time. */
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

// One call asks at a time: what the person says to one may settle the next.
let lastTurn: Promise<unknown> = Promise.resolve();

function inTurn<T>(work: () => Promise<T>): Promise<T> {
	const turn = lastTurn.then(work);
	lastTurn = turn.catch(() => {});
	return turn;
}

/** What the tool hears of without asking, as it is sent to its page. */
export type ToolEvent =
	| { kind: 'newOperations'; grown: GrownLog }
	| { kind: 'membersChanged'; topicId: string }
	| { kind: 'ephemeral'; message: EphemeralMessage };

/** What the app answers when a tool in its sandbox calls the tool API.
 * Which calls there are is the app's to know: they go through as made. */
export class ToolApi {
	private origin: CallOrigin;
	private bridgedCallDialogs?: BridgedCallDecisions;
	/** What the person closed without deciding: not asked again until the
	 * tool is opened again. */
	private leftUndecided: UndecidedCall[] = [];
	/** What the person allowed only this time: until the tool is opened again. */
	private allowedForNow: AllowedForNow[] = [];
	/** From then on it asks nothing more, and what waited for the person is not
	 * done. */
	private toolClosed: AbortSignal;

	/** Without `bridgedCallDialogs`, a call that needs one to decide fails. */
	constructor(
		origin: CallOrigin,
		bridgedCallDialogs?: BridgedCallDecisions,
		toolClosed: AbortSignal = new AbortController().signal,
	) {
		this.origin = origin;
		this.bridgedCallDialogs = bridgedCallDialogs;
		this.toolClosed = toolClosed;
	}

	/** A call the person has to decide something of does nothing and says
	 * so: it is made again once they have. */
	async call(method: string, args: unknown[]): Promise<unknown> {
		const answer = await this.callApp(method, args, null);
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
			// Whatever a tool passes crossed into this window as a message, so
			// it is JSON already.
			args as Value[],
			this.leftUndecided,
			this.allowedForNow,
			confirmedTarget,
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

	/** Gives what stops it. */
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
