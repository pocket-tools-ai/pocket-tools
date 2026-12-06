import type { Profile, ToolApi, ToolLog, ToolMember, ToolOp } from './backend';

interface MockTopic {
	topicType: string;
	key: string;
	ops: ToolOp[];
	listeners: Set<(logs: ToolLog[]) => void>;
	members: ToolMember[];
	memberListeners: Set<(members: ToolMember[]) => void>;
}

const MOCK_AUTHOR = 'me';

function logsOf(topic: MockTopic): ToolLog[] {
	return topic.ops.length === 0
		? []
		: [{ author: MOCK_AUTHOR, ops: topic.ops }];
}

/**
 * Keeps a tool's topics in memory and accepts every operation: it checks
 * neither schemas nor validate functions. Private topics are kept the same
 * way, and anyone added is only listed.
 */
export class MockToolApi implements ToolApi {
	private topics = new Map<string, MockTopic>();

	constructor(private readProfile: () => Profile | undefined) {}

	async call(method: string, args: unknown[]): Promise<unknown> {
		if (method === 'topic') {
			const [topicType, key] = args as [string, string];
			return this.topic(topicType, key);
		}
		if (method === 'listTopics') return this.listTopics();
		if (method === 'profile') return this.readProfile();
		if (method === 'createOperation') {
			const [topicId, opType, payload, refs] = args as [
				string,
				string,
				unknown,
				string[],
			];
			return this.createOperation(topicId, opType, payload, refs);
		}
		if (method === 'createSpace') {
			const [topicType] = args as [string];
			const topicId = this.topic(topicType, crypto.randomUUID());
			this.setMembers(topicId, [{ member: MOCK_AUTHOR, access: 'manage' }]);
			return topicId;
		}
		if (method === 'joinSpace') {
			const [, topicId] = args as [string, string];
			this.subscribed(topicId);
			return topicId;
		}
		if (method === 'myKeyBundle') return `${MOCK_AUTHOR}-key-bundle`;
		if (method === 'addMember') {
			const [topicId, keyBundle, access] = args as [string, string, string];
			const member = keyBundle.replace(/-key-bundle$/, '');
			const others = this.subscribed(topicId).members.filter(
				known => known.member !== member,
			);
			this.setMembers(topicId, [...others, { member, access }]);
			return member;
		}
		if (method === 'removeMember') {
			const [topicId, member] = args as [string, string];
			const topic = this.subscribed(topicId);
			this.setMembers(
				topicId,
				topic.members.filter(known => known.member !== member),
			);
			return undefined;
		}
		throw new Error(`The tool API has no method ${method}`);
	}

	subscribeMembers(
		topicId: string,
		onMembers: (members: ToolMember[]) => void,
	) {
		const topic = this.subscribed(topicId);
		topic.memberListeners.add(onMembers);
		onMembers(topic.members);
		return () => topic.memberListeners.delete(onMembers);
	}

	private setMembers(topicId: string, members: ToolMember[]) {
		const topic = this.subscribed(topicId);
		topic.members = members;
		topic.memberListeners.forEach(listener => listener(members));
	}

	subscribeLogs(topicId: string, onLogs: (logs: ToolLog[]) => void) {
		const topic = this.subscribed(topicId);
		topic.listeners.add(onLogs);
		onLogs(logsOf(topic));
		return () => topic.listeners.delete(onLogs);
	}

	private topic(topicType: string, key: string) {
		const topicId = JSON.stringify([topicType, key]);
		if (!this.topics.has(topicId)) {
			this.topics.set(topicId, {
				topicType,
				key,
				ops: [],
				listeners: new Set(),
				members: [],
				memberListeners: new Set(),
			});
		}
		return topicId;
	}

	private listTopics() {
		return [...this.topics].map(([topicId, topic]) => ({
			id: topicId,
			topicType: topic.topicType,
			key: topic.key,
		}));
	}

	private createOperation(
		topicId: string,
		opType: string,
		payload: unknown,
		refs: string[],
	) {
		const topic = this.subscribed(topicId);
		const heads = topic.ops.slice(-1).map(op => op.hash);
		const op: ToolOp = {
			hash: crypto.randomUUID(),
			author: MOCK_AUTHOR,
			timestamp: Date.now(),
			type: opType,
			payload,
			deps: [...new Set([...refs, ...heads])],
		};
		topic.ops = [...topic.ops, op];
		topic.listeners.forEach(onLogs => onLogs(logsOf(topic)));
		return op.hash;
	}

	private subscribed(topicId: string): MockTopic {
		const topic = this.topics.get(topicId);
		if (topic === undefined) throw new Error(`There is no topic ${topicId}`);
		return topic;
	}
}
