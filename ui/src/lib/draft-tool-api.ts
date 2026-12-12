import { invoke } from '@tauri-apps/api/core';

import type { ToolApi, ToolLog, ToolMember } from './backend';

/** Answers the calls of a tool on show in the tool editor from the editor's
 * stand-in backend: a copy of the tool's data that nothing leaves. */
export class DraftToolApi implements ToolApi {
	/** Each watched topic's readers. Only this tool's calls write to the
	 * stand-in backend, so after each one the topic it names is read again. */
	private readers = new Map<string, Set<() => void>>();

	constructor(private editorId: string) {}

	async call(method: string, args: unknown[]): Promise<unknown> {
		const answer = await invoke('editor_call', {
			editorId: this.editorId,
			method,
			args,
		});
		const topic = args[0];
		if (typeof topic === 'string') {
			this.readers.get(topic)?.forEach(read => read());
		}
		return answer;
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

	/** Reads what the topic holds now and again after each call to it. */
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
		const readers = this.readers.get(topic) ?? new Set();
		this.readers.set(topic, readers);
		readers.add(read);
		read();
		return () => {
			stopped = true;
			readers.delete(read);
		};
	}
}
