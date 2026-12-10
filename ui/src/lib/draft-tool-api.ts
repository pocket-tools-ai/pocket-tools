import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import type { ToolApi, ToolLog, ToolMember } from './backend';

/** Answers the calls of a tool on show in the tool editor from the editor's
 * stand-in backend: a copy of the tool's data that nothing leaves. */
export class DraftToolApi implements ToolApi {
	constructor(private editorId: string) {}

	call(method: string, args: unknown[]): Promise<unknown> {
		return invoke('editor_call', { editorId: this.editorId, method, args });
	}

	/** Nobody else is in the editor to send anything. */
	onEphemeral() {
		return () => {};
	}

	subscribeLogs(topicId: string, onLogs: (logs: ToolLog[]) => void) {
		return this.watch<ToolLog[]>('editor_logs', topicId, onLogs);
	}

	subscribeMembers(
		topicId: string,
		onMembers: (members: ToolMember[]) => void,
	) {
		return this.watch<ToolMember[]>('editor_members', topicId, onMembers);
	}

	/** Reads what the topic holds now and again after each change to it. */
	private watch<T>(
		command: string,
		topic: string,
		onValue: (value: T) => void,
	) {
		const editorId = this.editorId;
		let stopped = false;
		let latest = 0;
		const read = async () => {
			const asked = ++latest;
			try {
				const value = await invoke<T>(command, { editorId, topic });
				// A newer read may have been asked for meanwhile.
				if (!stopped && asked === latest) onValue(value);
			} catch (error) {
				console.error(`Could not read ${topic}`, error);
			}
		};
		const stopListening = listen<{ editorId: string; topic: string }>(
			'editor-data-changed',
			({ payload }) => {
				if (payload.editorId === editorId && payload.topic === topic) read();
			},
		);
		read();
		return () => {
			stopped = true;
			stopListening.then(stop => stop()).catch(() => {});
		};
	}
}
