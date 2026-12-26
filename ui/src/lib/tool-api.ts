import type { UnlistenFn } from '@tauri-apps/api/event';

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

function stopping(listening: Promise<UnlistenFn>) {
	return () => {
		listening.then(stop => stop()).catch(() => {});
	};
}

/** The person, for what only they can decide of a tool's calls to others.
 * Each resolves with whether they did, or said yes; permissions, also with
 * what they allowed only this time. */
export interface BridgedCallDecisions {
	decidePermissions(
		needed: Extract<DecisionNeeded, { kind: 'permissions' }>,
	): Promise<boolean | AllowedForNow>;
	confirmChange(
		needed: Extract<DecisionNeeded, { kind: 'confirmation' }>,
	): Promise<boolean>;
}

// One call asks at a time: what the person says to one may settle the next.
let lastTurn: Promise<unknown> = Promise.resolve();

function inTurn<T>(work: () => Promise<T>): Promise<T> {
	const turn = lastTurn.then(work);
	lastTurn = turn.catch(() => {});
	return turn;
}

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
	private hasLeft = false;

	/** Without `bridgedCallDialogs`, a call that needs one to decide fails. */
	constructor(origin: CallOrigin, bridgedCallDialogs?: BridgedCallDecisions) {
		this.origin = origin;
		this.bridgedCallDialogs = bridgedCallDialogs;
	}

	/** For when the tool is no longer on screen: it asks nothing more, and
	 * what waited for the person is not done. */
	leave() {
		this.hasLeft = true;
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
			if (this.hasLeft) throw new Error('the tool was closed');
			const answer = await this.callApp(method, args, confirmedTarget);
			const needed = answer.decisionNeeded;
			if (!needed) return answer.value;
			if (!this.bridgedCallDialogs) {
				throw new Error('nobody is here to decide which tools may answer');
			}
			// It may have closed while the app looked.
			if (this.hasLeft) continue;
			if (needed.kind === 'confirmation') {
				if (!(await this.bridgedCallDialogs.confirmChange(needed))) {
					throw new Error('the person did not allow it');
				}
				confirmedTarget = needed.target;
			} else {
				const decided = await this.bridgedCallDialogs.decidePermissions(needed);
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

	/** Calls `onNew` each time a log of the tool's, in any topic, has new
	 * operations, and returns a function that stops it. */
	onNewOperations(onNew: (grown: GrownLog) => void) {
		return stopping(
			events.newOperations.listen(({ payload: { origin, ...grown } }) => {
				if (this.isMine(origin)) onNew(grown);
			}),
		);
	}

	/** Calls `onChanged` with the id of each private topic of the tool's
	 * whose members change, and returns a function that stops it. */
	onMembersChanged(onChanged: (topicId: string) => void) {
		return stopping(
			events.membersChanged.listen(({ payload: { origin, topicId } }) => {
				if (this.isMine(origin)) onChanged(topicId);
			}),
		);
	}

	private isMine(origin: CallOrigin) {
		return JSON.stringify(origin) === JSON.stringify(this.origin);
	}

	/** Calls `onMessage` with each short-lived message the tool receives, in
	 * any topic, and returns a function that stops it. */
	onEphemeral(onMessage: (message: EphemeralMessage) => void) {
		return stopping(
			events.ephemeralMessage.listen(({ payload }) => {
				if (this.isMine(payload.origin)) onMessage(payload.message);
			}),
		);
	}
}
