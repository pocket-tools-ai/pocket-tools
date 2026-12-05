import { invoke } from '@tauri-apps/api/core';

import type { Profile, ToolApi, ToolLog, ToolOp } from './backend';
import { subscribeAppended, subscribeReplaced } from './subscriptions';

interface Topic {
	ref: string;
	topicType: string;
	key: string;
}

/** Answers a tool's calls from the node, where its data is stored. */
export class TauriToolApi implements ToolApi {
	constructor(
		private toolId: string,
		private readProfile: () => Profile | undefined,
	) {}

	async call(method: string, args: unknown[]): Promise<unknown> {
		const toolId = this.toolId;
		if (method === 'profile') return this.readProfile();
		if (method === 'listTopics') return this.currentTopics();
		if (method === 'topic') {
			const [topicType, key] = args;
			const topic = await invoke<Topic>('open_topic', {
				toolId,
				topicType,
				key,
			});
			return topic.ref;
		}
		if (method === 'createOperation') {
			const [topic, opType, payload, refs] = args;
			return invoke<string>('create_operation', {
				toolId,
				topic,
				opType,
				payload,
				refs,
			});
		}
		throw new Error(`The tool API has no method ${method}`);
	}

	subscribeLogs(ref: string, onLogs: (logs: ToolLog[]) => void) {
		const toolId = this.toolId;
		const opsByAuthor = new Map<string, ToolOp[]>();
		const closeLogs: (() => void)[] = [];
		const sendLogs = () =>
			onLogs([...opsByAuthor].map(([author, ops]) => ({ author, ops })));

		const followAuthor = (author: string) => {
			opsByAuthor.set(author, []);
			closeLogs.push(
				subscribeAppended<ToolOp>(
					'subscribe_to_log',
					{ toolId, topic: ref, author },
					ops => {
						opsByAuthor.set(author, ops);
						sendLogs();
					},
				),
			);
		};

		const closeAuthors = subscribeReplaced<string[]>(
			'subscribe_to_authors',
			{ toolId, topic: ref },
			authors => {
				authors
					.filter(author => !opsByAuthor.has(author))
					.forEach(followAuthor);
				sendLogs();
			},
		);

		return () => {
			closeAuthors();
			closeLogs.forEach(close => close());
		};
	}

	private currentTopics(): Promise<Topic[]> {
		return new Promise(resolve => {
			const close = subscribeReplaced<Topic[]>(
				'subscribe_to_topics',
				{ toolId: this.toolId },
				topics => {
					resolve(topics);
					// The first message may arrive before `close` is assigned.
					queueMicrotask(() => close());
				},
			);
		});
	}
}
