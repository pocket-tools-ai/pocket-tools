import type { UnlistenFn } from '@tauri-apps/api/event';

import {
	type EphemeralMessage,
	type NewOperations,
	type Target,
	type Value,
	commands,
	events,
} from './bindings';
import { OtherTools, type Person } from './connections';

function stopping(listening: Promise<UnlistenFn>) {
	return () => {
		listening.then(stop => stop()).catch(() => {});
	};
}

/** What the app answers when a tool in its sandbox calls the tool API.
 * Which calls there are is the app's to know: they go through as made, but
 * for those the person may have something to say about first. */
export class ToolApi {
	private target: Target;
	private otherTools: OtherTools;

	/** `person` is who decides what the tool may ask of others; without one
	 * it asks only those chosen already. */
	constructor(target: Target, person?: Person) {
		this.target = target;
		this.otherTools = new OtherTools(target, person);
	}

	call(method: string, args: unknown[]): Promise<unknown> {
		// Whatever a tool passes crossed into this window as a message, so
		// it is JSON already.
		if (method === 'callOne' || method === 'callAll') {
			const howMany = method === 'callOne' ? 'one' : 'all';
			const [name, input] = args as Value[];
			return this.otherTools.call(howMany, String(name), input ?? {});
		}
		return commands.toolCall(this.target, method, args as Value[]);
	}

	/** Calls `onNew` each time a log of the tool's, in any topic, has new
	 * operations, and returns a function that stops it. */
	onNewOperations(onNew: (grown: NewOperations) => void) {
		return stopping(
			events.newOperations.listen(({ payload: { target, ...grown } }) => {
				if (this.isMine(target)) onNew(grown);
			}),
		);
	}

	/** Calls `onChanged` with the id of each private topic of the tool's
	 * whose members change, and returns a function that stops it. */
	onMembersChanged(onChanged: (topicId: string) => void) {
		return stopping(
			events.membersChanged.listen(({ payload: { target, topicId } }) => {
				if (this.isMine(target)) onChanged(topicId);
			}),
		);
	}

	private isMine(target: Target) {
		return JSON.stringify(target) === JSON.stringify(this.target);
	}

	/** Calls `onMessage` with each short-lived message the tool receives, in
	 * any topic, and returns a function that stops it. */
	onEphemeral(onMessage: (message: EphemeralMessage) => void) {
		return stopping(
			events.ephemeralMessage.listen(({ payload }) => {
				if (this.isMine(payload.target)) onMessage(payload.message);
			}),
		);
	}
}
