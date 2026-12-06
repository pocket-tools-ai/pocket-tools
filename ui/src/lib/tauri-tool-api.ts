import { invoke } from '@tauri-apps/api/core';

import type { Profile, ToolApi, ToolLog, ToolMember, ToolOp } from './backend';
import { subscribe } from './subscriptions';

interface Topic {
	id: string;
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
			return topic.id;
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
		if (method === 'createSpace') {
			const [topicType] = args;
			const topic = await invoke<Topic>('create_space', { toolId, topicType });
			return topic.id;
		}
		if (method === 'joinSpace') {
			const [topicType, topic] = args;
			const joined = await invoke<Topic>('join_space', {
				toolId,
				topicType,
				topic,
			});
			return joined.id;
		}
		if (method === 'myKeyBundle')
			return invoke<string>('key_bundle', { toolId });
		if (method === 'addMember') {
			const [topic, keyBundle, access] = args;
			return invoke<string>('add_member', { toolId, topic, keyBundle, access });
		}
		if (method === 'removeMember') {
			const [topic, member] = args;
			return invoke('remove_member', { toolId, topic, member });
		}
		throw new Error(`The tool API has no method ${method}`);
	}

	subscribeMembers(
		topicId: string,
		onMembers: (members: ToolMember[]) => void,
	) {
		return subscribe<ToolMember[]>(
			'subscribe_to_members',
			{ toolId: this.toolId, topic: topicId },
			onMembers,
		);
	}

	subscribeLogs(topicId: string, onLogs: (logs: ToolLog[]) => void) {
		const opsByAuthor = new Map<string, ToolOp[]>();
		return subscribe<ToolLog[]>(
			'subscribe_to_logs',
			{ toolId: this.toolId, topic: topicId },
			added => {
				for (const { author, ops } of added) {
					opsByAuthor.set(author, [...(opsByAuthor.get(author) ?? []), ...ops]);
				}
				onLogs([...opsByAuthor].map(([author, ops]) => ({ author, ops })));
			},
		);
	}

	private currentTopics(): Promise<Topic[]> {
		return new Promise(resolve => {
			const close = subscribe<Topic[]>(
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
