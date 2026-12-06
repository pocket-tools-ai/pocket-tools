import type { Signal } from 'signalium';

export type Template = 'app' | 'game' | 'page';

export const TEMPLATES: Template[] = ['app', 'game', 'page'];

export interface Profile {
	name: string;
	avatarBlobHash?: string;
}

export interface InstalledTool {
	id: string;
	name: string;
}

export interface ToolDraft {
	template: Template;
	name: string;
	purpose: string;
}

export interface ToolOp {
	hash: string;
	author: string;
	timestamp: number;
	type: string;
	payload: unknown;
	deps: string[];
}

/** Everything one author published in a topic, oldest first. */
export interface ToolLog {
	author: string;
	ops: ToolOp[];
}

/** Someone in a private topic, and what they may do there. */
export interface ToolMember {
	member: string;
	access: string;
}

/** What the app answers when a tool in its sandbox calls the tool API. */
export interface ToolApi {
	call(method: string, args: unknown[]): Promise<unknown>;
	subscribeLogs(topicId: string, onLogs: (logs: ToolLog[]) => void): () => void;
	subscribeMembers(
		topicId: string,
		onMembers: (members: ToolMember[]) => void,
	): () => void;
}

export interface Backend {
	profile: Signal<Profile | undefined>;
	tools: Signal<InstalledTool[]>;
	saveProfile(profile: Profile): Promise<void>;
	createTool(draft: ToolDraft): Promise<InstalledTool>;
	deleteTool(toolId: string): Promise<void>;
	/** Resolves with a link anyone can open to get the tool. */
	shareTool(toolId: string): Promise<string>;
	/** Installs the tool a shared link points to. */
	openLink(link: string): Promise<InstalledTool>;
	/** Resolves with the hash the blob can be shown and shared by. */
	putBlob(bytes: Uint8Array): Promise<string>;
	blobUrl(blobHash: string): string;
	toolUrl(toolId: string, path: string): string;
	/** Starts the tool's network, which runs until `closeTool`. */
	openTool(toolId: string): Promise<void>;
	closeTool(toolId: string): Promise<void>;
	/**
	 * `preview` is the obrador: its data is made up, stays in memory and never
	 * reaches the tool's real topics.
	 */
	toolApi(toolId: string, preview: boolean): ToolApi;
	/** Resolves with what the coding agent says it changed. */
	requestChange(toolId: string, request: string): Promise<string>;
	/** Later change requests start without memory of the earlier ones. */
	endEditingSession(toolId: string): Promise<void>;
}
