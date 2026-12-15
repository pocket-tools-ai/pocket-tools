import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import type { EphemeralMessage, NewOperations } from './backend';

/** Whose calls these are: those of an open tool, answered from its
 * network; of the draft on show in a tool editor, answered from the
 * editor's stand-in backend; or of the page a tool editor's check renders,
 * answered from a copy of it on the files rendered. */
export type ToolApiTarget =
	{ tool: string } | { editor: string } | { render: string };

/** What the app answers when a tool in its sandbox calls the tool API.
 * Which calls there are is the app's to know: they go through as made. */
export class ToolApi {
	constructor(private target: ToolApiTarget) {}

	call(method: string, args: unknown[]): Promise<unknown> {
		return invoke('tool_call', { target: this.target, method, args });
	}

	/** Calls `onNew` each time a log of the tool's, in any topic, has new
	 * operations, and returns a function that stops it. */
	onNewOperations(onNew: (grown: NewOperations) => void) {
		return this.heard<NewOperations>('new-operations', onNew);
	}

	/** Calls `onChanged` with the id of each private topic of the tool's
	 * whose members change, and returns a function that stops it. */
	onMembersChanged(onChanged: (topicId: string) => void) {
		return this.heard<{ topicId: string }>('members-changed', changed =>
			onChanged(changed.topicId),
		);
	}

	/** What the app says under `event` about this target, and nobody else's. */
	private heard<T>(event: string, onHeard: (said: T) => void) {
		const mine = JSON.stringify(this.target);
		const stopListening = listen<T & { target: ToolApiTarget }>(
			event,
			({ payload: { target, ...said } }) => {
				if (JSON.stringify(target) === mine) onHeard(said as unknown as T);
			},
		);
		return () => {
			stopListening.then(stop => stop()).catch(() => {});
		};
	}

	/** Calls `onMessage` with each short-lived message the tool receives, in
	 * any topic, and returns a function that stops it. */
	onEphemeral(onMessage: (message: EphemeralMessage) => void) {
		// Nobody else is in the tool editor to send anything.
		if (!('tool' in this.target)) return () => {};
		const toolId = this.target.tool;
		const stopListening = listen<{ toolId: string; message: EphemeralMessage }>(
			'ephemeral-message',
			({ payload }) => {
				if (payload.toolId === toolId) onMessage(payload.message);
			},
		);
		return () => {
			stopListening.then(stop => stop()).catch(() => {});
		};
	}
}
