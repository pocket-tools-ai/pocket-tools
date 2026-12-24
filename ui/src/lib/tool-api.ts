import type { UnlistenFn } from '@tauri-apps/api/event';

import {
	type CallOrigin,
	type EphemeralMessage,
	type NewOperations,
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
 * Which calls there are is the app's to know: they go through as made. */
export class ToolApi {
	private origin: CallOrigin;

	constructor(origin: CallOrigin) {
		this.origin = origin;
	}

	call(method: string, args: unknown[]): Promise<unknown> {
		// Whatever a tool passes crossed into this window as a message, so
		// it is JSON already.
		return commands.toolCall(this.origin, method, args as Value[]);
	}

	/** Calls `onNew` each time a log of the tool's, in any topic, has new
	 * operations, and returns a function that stops it. */
	onNewOperations(onNew: (grown: NewOperations) => void) {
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
