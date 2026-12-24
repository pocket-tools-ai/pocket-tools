import type { UnlistenFn } from '@tauri-apps/api/event';

import {
	type EphemeralMessage,
	type NewOperations,
	type Target,
	type Value,
	commands,
	events,
} from './bindings';

function stopping(listening: Promise<UnlistenFn>) {
	return () => {
		listening.then(stop => stop()).catch(() => {});
	};
}

/** What the app answers when a tool in its sandbox calls the tool API.
 * Which calls there are is the app's to know: they go through as made, to
 * this tool or to the person's others. */
export class ToolApi {
	private target: Target;

	constructor(target: Target) {
		this.target = target;
	}

	call(method: string, args: unknown[]): Promise<unknown> {
		// Whatever a tool passes crossed into this window as a message, so
		// it is JSON already.
		const [name, input] = args as Value[];
		if (method === 'callOne')
			return commands.callOneTool(this.target, String(name), input ?? {});
		if (method === 'callAll')
			return commands.callAllTools(this.target, String(name), input ?? {});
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
