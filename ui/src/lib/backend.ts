import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { signal } from 'signalium';

import { MockToolApi } from './mock-tool-api';
import { subscribe } from './subscriptions';
import { TauriToolApi } from './tauri-tool-api';

interface Personal {
	profile: Profile | null;
	tools: InstalledTool[];
}

const TOOL_SCHEME = 'tool';
const BLOBS_SCHEME = 'blobs';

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

export class Backend {
	profile = signal<Profile | undefined>(undefined);
	tools = signal<InstalledTool[]>([]);
	private toolApis = new Map<string, ToolApi>();

	/** Resolves once the personal space has been read, which the first
	 * screen depends on; it then stays in sync with it. */
	static async start(): Promise<Backend> {
		const backend = new Backend();
		await new Promise<void>(resolve => {
			subscribe<Personal>('subscribe_to_personal', {}, personal => {
				backend.profile.value = personal.profile ?? undefined;
				backend.tools.value = personal.tools;
				resolve();
			});
		});
		return backend;
	}

	async saveProfile(profile: Profile) {
		await invoke('save_profile', { profile });
	}

	createTool(draft: ToolDraft) {
		return invoke<InstalledTool>('create_tool', { draft });
	}

	async deleteTool(toolId: string) {
		await invoke('delete_tool', { toolId });
		this.toolApis.delete(`${toolId}:true`);
		this.toolApis.delete(`${toolId}:false`);
	}

	/** Resolves with the hash the blob can be shown and shared by. */
	putBlob(bytes: Uint8Array) {
		return invoke<string>('put_blob', { bytes: [...bytes] });
	}

	blobUrl(blobHash: string) {
		return convertFileSrc(blobHash, BLOBS_SCHEME);
	}

	/** Resolves with a link anyone can open to get the tool. */
	shareTool(toolId: string) {
		return invoke<string>('share_tool', { toolId });
	}

	/** Installs the tool a shared link points to. */
	openLink(link: string) {
		return invoke<InstalledTool>('open_link', { link });
	}

	/** Starts the tool's network, which runs until `closeTool`. */
	openTool(toolId: string) {
		return invoke<void>('open_tool', { toolId });
	}

	closeTool(toolId: string) {
		return invoke<void>('close_tool', { toolId });
	}

	toolUrl(toolId: string, path: string) {
		// convertFileSrc would encode the slashes of a path, so it only gives
		// the platform's way of writing the scheme's root.
		return `${convertFileSrc('', TOOL_SCHEME)}${toolId}/${path}`;
	}

	/**
	 * `preview` is the obrador: its data is made up, stays in memory and never
	 * reaches the tool's real topics.
	 */
	toolApi(toolId: string, preview: boolean) {
		const key = `${toolId}:${preview}`;
		const existing = this.toolApis.get(key);
		if (existing !== undefined) return existing;
		const readProfile = () => this.profile.value;
		const created = preview
			? new MockToolApi(readProfile)
			: new TauriToolApi(toolId, readProfile);
		this.toolApis.set(key, created);
		return created;
	}

	/** Resolves with what the coding agent says it changed. */
	requestChange(toolId: string, request: string) {
		return invoke<string>('request_change', { toolId, request });
	}

	/** Later change requests start without memory of the earlier ones. */
	endEditingSession(toolId: string) {
		return invoke<void>('end_editing_session', { toolId });
	}
}

export let backend: Backend;

export async function startBackend() {
	backend = await Backend.start();
}
