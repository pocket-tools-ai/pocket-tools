import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import type { EphemeralMessage, ToolLog, ToolMember, ToolOp } from './backend';
import { subscribe } from './subscriptions';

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

	/** Calls `onLogs` with every author's log in the topic, now and after
	 * each change, and returns a function that stops it. */
	subscribeLogs(topicId: string, onLogs: (logs: ToolLog[]) => void) {
		const opsByAuthor = new Map<string, ToolOp[]>();
		return subscribe<ToolLog[]>(
			'subscribe_to_logs',
			{ target: this.target, topic: topicId },
			added => {
				for (const { author, ops } of added) {
					opsByAuthor.set(author, [...(opsByAuthor.get(author) ?? []), ...ops]);
				}
				onLogs([...opsByAuthor].map(([author, ops]) => ({ author, ops })));
			},
		);
	}

	subscribeMembers(
		topicId: string,
		onMembers: (members: ToolMember[]) => void,
	) {
		return subscribe<ToolMember[]>(
			'subscribe_to_members',
			{ target: this.target, topic: topicId },
			onMembers,
		);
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
