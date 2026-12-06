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
			const [ref, opType, payload, refs] = args as [
				string,
				string,
				unknown,
				string[],
			];
			return this.createOperation(ref, opType, payload, refs);
		}
		if (method === 'createSpace') {
			const [topicType] = args as [string];
			const ref = this.topic(topicType, crypto.randomUUID());
			this.setMembers(ref, [{ member: MOCK_AUTHOR, access: 'manage' }]);
			return ref;
		}
		if (method === 'joinSpace') {
			const [, ref] = args as [string, string];
			this.followed(ref);
			return ref;
		}
		if (method === 'myKeyBundle') return `${MOCK_AUTHOR}-key-bundle`;
		if (method === 'addMember') {
			const [ref, keyBundle, access] = args as [string, string, string];
			const member = keyBundle.replace(/-key-bundle$/, '');
			const others = this.followed(ref).members.filter(
				known => known.member !== member,
			);
			this.setMembers(ref, [...others, { member, access }]);
			return member;
		}
		if (method === 'removeMember') {
			const [ref, member] = args as [string, string];
			const topic = this.followed(ref);
			this.setMembers(
				ref,
				topic.members.filter(known => known.member !== member),
			);
			return undefined;
		}
		throw new Error(`The tool API has no method ${method}`);
	}

	subscribeMembers(ref: string, onMembers: (members: ToolMember[]) => void) {
		const topic = this.followed(ref);
		topic.memberListeners.add(onMembers);
		onMembers(topic.members);
		return () => topic.memberListeners.delete(onMembers);
	}

	private setMembers(ref: string, members: ToolMember[]) {
		const topic = this.followed(ref);
		topic.members = members;
		topic.memberListeners.forEach(listener => listener(members));
	}

	subscribeLogs(ref: string, onLogs: (logs: ToolLog[]) => void) {
		const topic = this.followed(ref);
		topic.listeners.add(onLogs);
		onLogs(logsOf(topic));
		return () => topic.listeners.delete(onLogs);
	}

	private topic(topicType: string, key: string) {
		const ref = JSON.stringify([topicType, key]);
		if (!this.topics.has(ref)) {
			this.topics.set(ref, {
				topicType,
				key,
				ops: [],
				listeners: new Set(),
				members: [],
				memberListeners: new Set(),
			});
		}
		return ref;
	}

	private listTopics() {
		return [...this.topics].map(([ref, topic]) => ({
			ref,
			topicType: topic.topicType,
			key: topic.key,
		}));
	}

	private createOperation(
		ref: string,
		opType: string,
		payload: unknown,
		refs: string[],
	) {
		const topic = this.followed(ref);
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

	private followed(ref: string): MockTopic {
		const topic = this.topics.get(ref);
		if (topic === undefined) throw new Error(`There is no topic ${ref}`);
		return topic;
	}
}
