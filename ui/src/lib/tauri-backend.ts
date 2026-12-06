import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { signal } from 'signalium';

import type {
	Backend,
	InstalledTool,
	Profile,
	ToolApi,
	ToolDraft,
} from './backend';
import { MockToolApi } from './mock-tool-api';
import { subscribe } from './subscriptions';
import { TauriToolApi } from './tauri-tool-api';

interface Personal {
	profile: Profile | null;
	tools: InstalledTool[];
}

const TOOL_SCHEME = 'tool';
const BLOBS_SCHEME = 'blobs';

export class TauriBackend implements Backend {
	profile = signal<Profile | undefined>(undefined);
	tools = signal<InstalledTool[]>([]);
	private toolApis = new Map<string, ToolApi>();

	/** Resolves once the personal space has been read, which the first
	 * screen depends on; it then stays in sync with it. */
	static async start(): Promise<TauriBackend> {
		const backend = new TauriBackend();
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

	putBlob(bytes: Uint8Array) {
		return invoke<string>('put_blob', { bytes: [...bytes] });
	}

	blobUrl(blobHash: string) {
		return convertFileSrc(blobHash, BLOBS_SCHEME);
	}

	shareTool(toolId: string) {
		return invoke<string>('share_tool', { toolId });
	}

	openLink(link: string) {
		return invoke<InstalledTool>('open_link', { link });
	}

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

	requestChange(toolId: string, request: string) {
		return invoke<string>('request_change', { toolId, request });
	}

	endEditingSession(toolId: string) {
		return invoke<void>('end_editing_session', { toolId });
	}
}
